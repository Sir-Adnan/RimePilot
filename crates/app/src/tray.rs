//! Message-only work on a hidden top-level window (Explorer broadcasts TaskbarCreated).
use windows::{
    core::{w, Result, PCWSTR},
    Win32::{
        Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::{Shell::*, WindowsAndMessaging::*},
    },
};

const ICON: u32 = WM_APP + 1;
pub const REQUEST: u32 = WM_APP + 2;
pub const FINISHED: u32 = WM_APP + 3;
pub const OPTIONS: u32 = WM_APP + 4;
pub const SHOW: usize = 1;
pub const HIDE: usize = 2;
pub const EXIT: usize = 3;
pub const QUICK: usize = 4;
pub const TOGGLE: usize = 5;

const NORMAL: PCWSTR = w!("RimePilot.Slint.Resident");
const TITLE: PCWSTR = w!("RimePilot Tray");

pub struct Instance(windows::Win32::Foundation::HANDLE);
impl Drop for Instance {
    fn drop(&mut self) {
        unsafe {
            let _ = windows::Win32::Foundation::CloseHandle(self.0);
        }
    }
}

pub fn acquire(request: usize, hidden: bool) -> Result<Option<Instance>> {
    use windows::Win32::{
        Foundation::{GetLastError, ERROR_ALREADY_EXISTS},
        System::Threading::CreateMutexW,
    };
    unsafe {
        let handle = CreateMutexW(None, false, w!("Local\\RimePilot.Slint.Resident"))?;
        let exists = GetLastError() == ERROR_ALREADY_EXISTS;
        let instance = Instance(handle);
        if !exists {
            return Ok(Some(instance));
        }
        if hidden {
            return Ok(None);
        }
        // Two launches may race between mutex creation and CreateWindowExW.
        for _ in 0..40 {
            if let Ok(hwnd) = FindWindowW(NORMAL, TITLE) {
                PostMessageW(Some(hwnd), REQUEST, WPARAM(request), LPARAM(0))?;
                return Ok(None);
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
    }
    Err(windows::core::Error::from(windows::Win32::Foundation::E_FAIL))
}

#[derive(Clone, Copy)]
pub struct Mailbox(isize);

impl Mailbox {
    pub fn post(self, message: u32, value: usize) {
        // Background readers can only post scalar data. No Rust pointers cross threads.
        unsafe {
            let _ = PostMessageW(Some(HWND(self.0 as _)), message, WPARAM(value), LPARAM(0));
        }
    }
}

pub struct Tray {
    hwnd: HWND,
    icon: HICON,
}

// TrackPopupMenu can dispatch messages reentrantly. Queue lifecycle events until it returns.
thread_local! {
    static PENDING: std::cell::RefCell<std::collections::VecDeque<Event>> = const {
        std::cell::RefCell::new(std::collections::VecDeque::new())
    };
}
fn taskbar_created() -> u32 {
    static ID: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *ID.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) })
}

unsafe extern "system" fn procedure(hwnd: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if message == WM_INPUT {
        if let Some(down) = crate::button::button_edge(lp) {
            PENDING.with_borrow_mut(|events| events.push_back(Event::Button(down)));
        }
        return DefWindowProcW(hwnd, message, wp, lp);
    }
    let event = match message {
        WM_POWERBROADCAST if wp.0 == 0x12 => Event::Resume,
        WM_POWERBROADCAST if wp.0 == PBT_POWERSETTINGCHANGE as usize || wp.0 == PBT_APMPOWERSTATUSCHANGE as usize => {
            Event::Power
        }
        WM_CLOSE => Event::Command(EXIT),
        WM_ENDSESSION if wp.0 != 0 => Event::Command(EXIT),
        REQUEST => Event::Command(wp.0),
        FINISHED => Event::Closed(wp.0),
        OPTIONS => Event::Preferences(wp.0),
        ICON => match lp.0 as u32 {
            WM_LBUTTONUP | WM_LBUTTONDBLCLK => Event::Command(SHOW),
            WM_RBUTTONUP | WM_CONTEXTMENU => Event::Menu,
            _ => return LRESULT(0),
        },
        m if m >= 0xc000 && m == taskbar_created() => Event::Restart,
        _ => return DefWindowProcW(hwnd, message, wp, lp),
    };
    PENDING.with_borrow_mut(|events| events.push_back(event));
    // A synchronous message can run inside GetMessage without returning to the pump.
    let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
    LRESULT(0)
}

pub enum Event {
    Power,
    Button(bool),
    Command(usize),
    Closed(usize),
    Preferences(usize),
    Resume,
    Restart,
    Menu,
}

impl Tray {
    pub fn watch_power(&self) -> Result<crate::reminder::Watch> {
        crate::reminder::Watch::new(self.hwnd)
    }

    pub fn remind(&self, fa: bool, level: u8) {
        let mut entry = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: 1,
            uFlags: NIF_INFO,
            dwInfoFlags: NIIF_INFO | NIIF_RESPECT_QUIET_TIME,
            ..Default::default()
        };
        let body = if fa {
            format!("شارژ باتری به {level}٪ رسید. این یادآور شارژ را متوقف نمی‌کند.")
        } else {
            format!("Battery reached {level}%. Charging continues until you unplug or the device stops it.")
        };
        for (dst, src) in entry.szInfoTitle.iter_mut().zip("RimePilot".encode_utf16()) {
            *dst = src;
        }
        for (dst, src) in entry.szInfo.iter_mut().zip(body.encode_utf16()) {
            *dst = src;
        }
        unsafe {
            let _ = Shell_NotifyIconW(NIM_MODIFY, &entry);
        }
    }

    pub fn create(isolated: bool) -> Result<Self> {
        unsafe {
            let instance = HINSTANCE(GetModuleHandleW(None)?.0);
            let class = WNDCLASSW {
                hInstance: instance,
                lpszClassName: if isolated { w!("RimePilot.Slint.Tray") } else { NORMAL },
                lpfnWndProc: Some(procedure),
                ..Default::default()
            };
            if RegisterClassW(&class) == 0 {
                return Err(windows::core::Error::from_thread());
            }
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                class.lpszClassName,
                TITLE,
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(instance),
                None,
            )?;
            let icon = CreateIconFromResourceEx(
                include_bytes!(concat!(env!("OUT_DIR"), "/wing.png")),
                true,
                0x30000,
                32,
                32,
                LR_DEFAULTCOLOR,
            )?;
            Ok(Self { hwnd, icon })
        }
    }

    pub fn button(&self, enable: bool) -> Result<()> {
        crate::button::register(self.hwnd, enable)
    }

    pub fn mailbox(&self) -> Mailbox {
        Mailbox(self.hwnd.0 as _)
    }

    fn notify(&self, operation: NOTIFY_ICON_MESSAGE) -> bool {
        let mut entry = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: ICON,
            hIcon: self.icon,
            ..Default::default()
        };
        for (dst, src) in entry.szTip.iter_mut().zip("RimePilot".encode_utf16()) {
            *dst = src;
        }
        unsafe { Shell_NotifyIconW(operation, &entry).as_bool() }
    }

    pub fn register(&self) -> bool {
        self.notify(NIM_ADD) || self.notify(NIM_MODIFY)
    }

    fn menu(&self, fa: bool, open: bool) -> Result<usize> {
        let label = |en: PCWSTR, persian: PCWSTR| if fa { persian } else { en };
        unsafe {
            let menu = CreatePopupMenu()?;
            let _ = AppendMenuW(menu, MF_STRING, SHOW, label(w!("Open dashboard"), w!("نمایش داشبورد")));
            let _ = AppendMenuW(menu, MF_STRING, QUICK, label(w!("Quick panel"), w!("پنل سریع")));
            if open {
                let _ = AppendMenuW(menu, MF_STRING, HIDE, label(w!("Hide to tray"), w!("انتقال به کنار ساعت")));
            }
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            let _ = AppendMenuW(menu, MF_STRING, EXIT, label(w!("Exit"), w!("خروج")));
            let mut pos = POINT::default();
            let _ = GetCursorPos(&mut pos);
            let _ = SetForegroundWindow(self.hwnd);
            let choice = TrackPopupMenu(menu, TPM_RIGHTBUTTON | TPM_RETURNCMD, pos.x, pos.y, None, self.hwnd, None);
            let _ = DestroyMenu(menu);
            let _ = PostMessageW(Some(self.hwnd), WM_NULL, WPARAM(0), LPARAM(0));
            Ok(choice.0 as usize)
        }
    }

    pub fn next(&self, fa: bool, open: bool) -> Event {
        let mut msg = MSG::default();
        loop {
            if let Some(event) = PENDING.with_borrow_mut(|events| events.pop_front()) {
                return match event {
                    Event::Menu => Event::Command(self.menu(fa, open).unwrap_or(0)),
                    other => other,
                };
            }
            if unsafe { GetMessageW(&mut msg, None, 0, 0) }.0 <= 0 {
                return Event::Command(EXIT);
            }
            unsafe {
                DispatchMessageW(&msg);
            }
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        self.notify(NIM_DELETE);
        unsafe {
            let _ = DestroyWindow(self.hwnd);
            let _ = DestroyIcon(self.icon);
        }
    }
}
