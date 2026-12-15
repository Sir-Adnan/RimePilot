//! Native, short-lived, keyboard-accessible popup. No graphics event loop or polling.
use super::*;
use windows::{
    core::HSTRING,
    Win32::{Graphics::Gdi::*, UI::HiDpi::GetDpiForWindow},
};

macro_rules! mask {
    ($name:literal) => {
        include_bytes!(concat!(env!("OUT_DIR"), "/", $name, ".alpha"))
    };
}

const FIRST: usize = 101;
const INK: u32 = 0x64748b;
const IRIS: u32 = 0x7863cf;
const JADE: u32 = 0x17886c;

#[derive(Default)]
pub struct Summary {
    pub pending: Option<std::sync::mpsc::Receiver<crate::control::TrayView>>,
    pub readings: Option<[Option<u16>; 6]>,
    pub presets: [bool; 3],
    pub selected: Option<usize>,
}

// TrackPopupMenu runs a nested message pump. Keep the menu handle on
// its owner thread and deliver the actual response over a private channel.
struct LiveMenu {
    menu: HMENU,
    pending: std::sync::mpsc::Receiver<crate::control::TrayView>,
    selected: Option<usize>,
    presets: [bool; 3],
}

thread_local! {
    static LIVE: std::cell::RefCell<Option<LiveMenu>> = const { std::cell::RefCell::new(None) };
}

pub(super) fn refresh() {
    // Drop the RefCell borrow before any potentially reentrant User32 call.
    let update = LIVE.with_borrow_mut(|slot| {
        let active = slot.as_mut()?;
        let view = active.pending.try_recv().ok()?;
        active.presets = view.presets;
        Some((active.menu, active.selected, view))
    });
    let Some((menu, selected, view)) = update else { return };
    let [cpu, gpu, sys, f1, f2, f3] = crate::thermal::vendor_values(&view.readings);
    let lines = [reading("CPU", cpu, f1), reading("GPU", gpu, f2), reading("SYS", sys, f3).replace('\t', "\tFan 3   ")];
    unsafe {
        // Find this process's menu window before modifying the strings so
        // the original item geometry is still available for the redraw.
        let mut rect = windows::Win32::Foundation::RECT::default();
        let window = GetMenuItemRect(None, menu, 1, &mut rect)
            .ok()
            .map(|()| WindowFromPoint(POINT { x: rect.left + 6, y: rect.top + 6 }));
        for (i, line) in lines.into_iter().enumerate() {
            let mut text: Vec<_> = line.encode_utf16().chain([0]).collect();
            let info = MENUITEMINFOW {
                cbSize: size_of::<MENUITEMINFOW>() as u32,
                fMask: MIIM_STRING,
                dwTypeData: windows::core::PWSTR(text.as_mut_ptr()),
                ..Default::default()
            };
            let _ = SetMenuItemInfoW(menu, 11 + i as u32, false, &info);
            if view.presets[i] && Some(i) != selected {
                let _ = EnableMenuItem(menu, (FIRST + i) as u32, MF_BYCOMMAND | MF_ENABLED);
            }
        }
        if let Some(hwnd) = window {
            if GetWindowThreadProcessId(hwnd, None) == windows::Win32::System::Threading::GetCurrentThreadId() {
                let _ = InvalidateRect(Some(hwnd), None, true);
                let _ = UpdateWindow(hwnd);
            }
        }
    }
}

struct Popup {
    menu: HMENU,
    icons: Vec<HBITMAP>,
    size: usize,
}

impl Drop for Popup {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyMenu(self.menu);
            for bitmap in self.icons.drain(..) {
                let _ = DeleteObject(bitmap.into());
            }
        }
    }
}

fn bitmap(size: usize, mask: &[u8], rgb: u32) -> Option<HBITMAP> {
    let offset: usize = [16, 20, 24, 32].into_iter().take_while(|&n| n < size).map(|n| n * n).sum();
    let alpha = mask.get(offset..offset + size * size)?;
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: size as i32,
            biHeight: -(size as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits = std::ptr::null_mut();
    // Top-down 32-bit DIB. Each aligned row is exactly width * 4 bytes.
    unsafe {
        let handle = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
        if bits.is_null() {
            let _ = DeleteObject(handle.into());
            return None;
        }
        let pixels = std::slice::from_raw_parts_mut(bits.cast::<u32>(), alpha.len());
        for (dst, &a) in pixels.iter_mut().zip(alpha) {
            let a = u32::from(a);
            let premul = |shift: u32| (((rgb >> shift) & 255) * a / 255) << shift;
            *dst = (a << 24) | premul(16) | premul(8) | premul(0);
        }
        Some(handle)
    }
}

fn reading(name: &str, temp: Option<u16>, rpm: Option<u16>) -> String {
    let fmt = |n: Option<u16>, unit: &str| n.map_or_else(|| "—".into(), |v| format!("{v}{unit}"));
    format!("\u{200e}{name}   {}\t\u{200e}{}", fmt(temp, "°C"), fmt(rpm, " RPM"))
}

impl Popup {
    fn line(&mut self, id: usize, text: &str, mask: &[u8], rgb: u32, enabled: bool) -> Result<()> {
        let flags = if enabled { MF_STRING } else { MF_STRING | MF_GRAYED };
        unsafe {
            AppendMenuW(self.menu, flags, id, &HSTRING::from(text))?;
            if let Some(icon) = bitmap(self.size, mask, rgb) {
                self.icons.push(icon);
                let info = MENUITEMINFOW {
                    cbSize: size_of::<MENUITEMINFOW>() as u32,
                    fMask: MIIM_BITMAP,
                    hbmpItem: icon,
                    ..Default::default()
                };
                let _ = SetMenuItemInfoW(self.menu, id as u32, false, &info);
            }
        }
        Ok(())
    }

    fn divider(&self) -> Result<()> {
        unsafe { AppendMenuW(self.menu, MF_SEPARATOR, 0, None) }
    }

    fn build(dpi: u32, fa: bool, open: bool, status: &str, summary: &Summary) -> Result<Self> {
        let mut popup = Self {
            menu: unsafe { CreatePopupMenu()? },
            icons: Vec::new(),
            size: match dpi {
                ..=108 => 16,
                109..=132 => 20,
                133..=168 => 24,
                _ => 32,
            },
        };
        let t = |en: &'static str, persian: &'static str| if fa { persian } else { en };
        let title = if status.is_empty() {
            t("RimePilot  ·  Monitoring", "رایم‌پایلوت  ·  پایش")
        } else {
            status
        };
        popup.line(10, title, mask!("Pulse"), IRIS, false)?;
        if summary.pending.is_some() {
            // Reserve room for three readings. Nothing moves under the pointer.
            popup.line(11, "CPU   … °C\t… RPM", mask!("Cpu"), IRIS, false)?;
            popup.line(12, "GPU   … °C\t… RPM", mask!("Gpu"), JADE, false)?;
            popup.line(13, "SYS   … °C\tFan 3   … RPM       ", mask!("Fan"), INK, false)?;
        } else if let Some([cpu, gpu, system, fan1, fan2, fan3]) = summary.readings {
            popup.line(11, &reading("CPU", cpu, fan1), mask!("Cpu"), IRIS, false)?;
            popup.line(12, &reading("GPU", gpu, fan2), mask!("Gpu"), JADE, false)?;
            if fan3.is_some() || system.is_some() {
                let row = reading("SYS", system, fan3).replace('\t', "\tFan 3   ");
                popup.line(13, &row, mask!("Fan"), INK, false)?;
            }
        }
        if !open && (summary.pending.is_some() || summary.presets.contains(&true)) {
            popup.divider()?;
            for (i, (name, glyph, color)) in [
                (t("Default", "پیش‌فرض"), mask!("Auto"), IRIS),
                (t("Eco", "اقتصادی"), mask!("Eco"), JADE),
                (t("Balanced", "متعادل"), mask!("Balance"), 0xb16b30),
            ]
            .into_iter()
            .enumerate()
            {
                let active = Some(i) == summary.selected;
                popup.line(
                    FIRST + i,
                    name,
                    if active { mask!("Check") } else { glyph },
                    color,
                    summary.presets[i] && !active,
                )?;
            }
        }
        popup.divider()?;
        popup.line(SHOW, t("Open dashboard", "نمایش داشبورد"), mask!("Grid"), IRIS, true)?;
        popup.line(QUICK, t("Quick panel", "پنل سریع"), mask!("Gauge"), INK, true)?;
        if open {
            popup.line(HIDE, t("Hide to tray", "انتقال به کنار ساعت"), mask!("Tray"), INK, true)?;
        }
        popup.divider()?;
        popup.line(EXIT, t("Exit", "خروج"), mask!("X"), INK, true)?;
        unsafe {
            let _ = SetMenuDefaultItem(popup.menu, SHOW as u32, 0);
        }
        Ok(popup)
    }
}

impl Tray {
    pub fn menu(&self, fa: bool, open: bool, status: &str, summary: Summary) -> Result<Event> {
        unsafe {
            let popup = Popup::build(GetDpiForWindow(self.hwnd), fa, open, status, &summary)?;
            let mut pos = POINT::default();
            GetCursorPos(&mut pos)?;
            let _ = SetForegroundWindow(self.hwnd);
            let mut flags = TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY;
            if fa {
                flags |= TPM_LAYOUTRTL;
            }
            if let Some(pending) = summary.pending {
                LIVE.set(Some(LiveMenu { menu: popup.menu, pending, selected: summary.selected, presets: [false; 3] }));
            }
            let choice = TrackPopupMenu(popup.menu, flags, pos.x, pos.y, None, self.hwnd, None).0 as usize;
            let presets = LIVE.take().map_or(summary.presets, |s| s.presets);
            let _ = PostMessageW(Some(self.hwnd), WM_NULL, WPARAM(0), LPARAM(0));
            // REQUEST messages only produce Command. Only a native menu
            // result can select a preset, and queued lifecycle events win.
            if let Some(index) = choice.checked_sub(FIRST) {
                if !open
                    && presets.get(index) == Some(&true)
                    && summary.selected != Some(index)
                    && PENDING.with_borrow(|q| q.is_empty())
                {
                    return Ok(Event::Preset(index));
                }
            }
            Ok(Event::Command(choice))
        }
    }
}

#[test]
#[ignore = "opens a disposable native popup and simulates a delayed sensor response"]
fn menu_refreshes_after_a_slow_read() {
    let tray = Tray::create(true).unwrap();
    let mail = tray.mailbox();
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    let summary = Summary { pending: Some(rx), selected: Some(0), ..Default::default() };
    let worker = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(300));
        tx.send(crate::control::TrayView {
            readings: serde_json::json!({"samples":[66,57,51,3000,3500,3100]}),
            presets: [true; 3],
        })
        .unwrap();
        mail.post(READINGS, 0);
        std::thread::sleep(std::time::Duration::from_millis(600));
        mail.post(WM_CANCELMODE, 0);
    });
    let popup = Popup::build(120, false, false, "Control active · Default", &summary).unwrap();
    LIVE.set(Some(LiveMenu {
        menu: popup.menu,
        pending: summary.pending.unwrap(),
        selected: Some(0),
        presets: [false; 3],
    }));
    unsafe {
        let _ = SetForegroundWindow(tray.hwnd);
        let _ = TrackPopupMenu(popup.menu, TPM_RETURNCMD | TPM_NONOTIFY, 120, 100, None, tray.hwnd, None);
        worker.join().unwrap();
        assert_eq!(LIVE.take().unwrap().presets, [true; 3]);
        let mut text = [0u16; 80];
        let len = GetMenuStringW(popup.menu, 11, Some(&mut text), MF_BYCOMMAND);
        assert!(String::from_utf16_lossy(&text[..len as usize]).contains("3000 RPM"));
        assert_ne!(GetMenuState(popup.menu, FIRST as u32, MF_BYCOMMAND) & MF_GRAYED.0, 0);
        assert_eq!(GetMenuState(popup.menu, FIRST as u32 + 1, MF_BYCOMMAND) & MF_GRAYED.0, 0);
    }
}

#[test]
fn popup_lifetime_and_localized_actions() {
    let summary = Summary {
        pending: None,
        readings: Some([Some(63), None, None, Some(0), None, Some(2431)]),
        presets: [true; 3],
        selected: Some(1),
    };
    assert!(reading("CPU", None, Some(0)).ends_with("—\t\u{200e}0 RPM"));
    for fa in [false, true] {
        for dpi in [96, 120, 144, 192] {
            for open in [true, false] {
                let p = Popup::build(dpi, fa, open, "", &summary).unwrap();
                assert_eq!(p.icons.len(), if open { 8 } else { 10 });
                unsafe {
                    assert_eq!(GetMenuItemCount(Some(p.menu)), if open { 10 } else { 13 });
                    assert_eq!(GetMenuState(p.menu, FIRST as u32, MF_BYCOMMAND) == u32::MAX, open);
                    if !open {
                        assert_ne!(GetMenuState(p.menu, FIRST as u32 + 1, MF_BYCOMMAND) & MF_GRAYED.0, 0);
                    }
                }
            }
        }
    }
}
