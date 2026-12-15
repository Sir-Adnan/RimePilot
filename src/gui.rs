//! Win32 window, embedded dashboard, classic fallback and tray icon.
//! Both UIs run at normal privilege and use the same high-level session client.

mod remote;
use remote::Snapshot;
use serde_json::{json, Value};
mod conflicts;
mod dashboard;
mod inspection;
mod resources;
mod tray;
mod window;
use crate::device::{Device, Provider};
pub use inspection::inspect;
mod view;
use crate::broker::Client;
use crate::controller::Capabilities;
use crate::protocol::{
    format_sensor, is_predator_key, kb_timeout_label, next_gpu_mode, running_gpu_mode, usb_charge_label, FanGroup,
    FanMode, GpuMode, GpuOc, KbEffect, Rgb, Sensor, KB_BRIGHTNESS_STEP, KB_MAX_BRIGHTNESS, KB_MAX_SPEED, KB_TIMEOUTS,
    KB_ZONES, SCAN_LAUNCH_APP1, SCAN_PREDATOR_KEY, USB_CHARGE_FLOORS, VK_LAUNCH_APP1, VK_PREDATOR_KEY,
};
use crate::settings;
use crate::system::{display_adapter_ids, hidden_command, pending_gpu_mode, size_u32};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{
    GetLastError, COLORREF, ERROR_ALREADY_EXISTS, HWND, LPARAM, LRESULT, POINT, RECT, TRUE, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    CreateBitmap, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontIndirectW, CreateFontW, CreateSolidBrush,
    DeleteDC, DeleteObject, DrawEdge, DrawFocusRect, DrawTextW, FillRect, GetDC, GetSysColor, GetSysColorBrush,
    InflateRect, InvalidateRect, ReleaseDC, SelectObject, SetBkMode, SetTextColor, ANTIALIASED_QUALITY, BF_ADJUST,
    BF_RECT, CLIP_DEFAULT_PRECIS, COLOR_BTNFACE, COLOR_GRAYTEXT, DEFAULT_CHARSET, DT_CENTER, DT_SINGLELINE, DT_VCENTER,
    EDGE_RAISED, EDGE_SUNKEN, FW_HEAVY, HDC, HFONT, OUT_DEFAULT_PRECIS, TRANSPARENT,
};

use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{AttachThreadInput, CreateMutexW, GetCurrentThreadId};
use windows::Win32::UI::Controls::Dialogs::{ChooseColorW, CC_FULLOPEN, CC_RGBINIT, CHOOSECOLORW};
use windows::Win32::UI::Controls::{
    InitCommonControlsEx, DRAWITEMSTRUCT, ICC_BAR_CLASSES, ICC_STANDARD_CLASSES, INITCOMMONCONTROLSEX, ODS_DISABLED,
    ODS_FOCUS, ODS_SELECTED,
};
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::Input::{
    GetRawInputData, RegisterRawInputDevices, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER, RIDEV_INPUTSINK,
    RID_INPUT, RIM_TYPEKEYBOARD,
};
use windows::Win32::UI::Shell::{NIM_DELETE, NIM_MODIFY};
use windows::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRectEx, AllowSetForegroundWindow, AppendMenuW, BringWindowToTop, CreateIconIndirect, CreatePopupMenu,
    CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu, DestroyWindow, DispatchMessageW, FindWindowW,
    GetCursorPos, GetDlgCtrlID, GetDlgItem, GetForegroundWindow, GetMessageW, GetWindowLongPtrW, GetWindowTextW,
    GetWindowThreadProcessId, IsDialogMessageW, IsIconic, IsWindowVisible, KillTimer, LoadCursorW, MessageBoxW,
    PostMessageW, PostQuitMessage, RegisterClassExW, RegisterWindowMessageW, SendMessageW, SetForegroundWindow,
    SetTimer, SetWindowLongPtrW, SetWindowTextW, ShowWindow, SwitchToThisWindow, SystemParametersInfoW, TrackPopupMenu,
    TranslateMessage, ASFW_ANY, CW_USEDEFAULT, GWLP_USERDATA, HICON, HMENU, ICONINFO, IDC_ARROW, IDNO, IDYES,
    MB_DEFBUTTON2, MB_ICONERROR, MB_ICONQUESTION, MB_OK, MB_YESNOCANCEL, MF_CHECKED, MF_SEPARATOR, MF_STRING,
    MF_UNCHECKED, MSG, NONCLIENTMETRICSW, RI_KEY_BREAK, RI_KEY_E0, SC_MAXIMIZE, SC_MINIMIZE, SIZE_MINIMIZED,
    SPI_GETNONCLIENTMETRICS, SW_HIDE, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, TPM_RIGHTBUTTON, WINDOW_EX_STYLE,
    WINDOW_STYLE, WM_APP, WM_APPCOMMAND, WM_CLOSE, WM_COMMAND, WM_CONTEXTMENU, WM_CTLCOLORSTATIC, WM_DESTROY,
    WM_DRAWITEM, WM_ENDSESSION, WM_GETMINMAXINFO, WM_HSCROLL, WM_INPUT, WM_LBUTTONDBLCLK, WM_LBUTTONUP,
    WM_POWERBROADCAST, WM_RBUTTONUP, WM_SETFONT, WM_SIZE, WM_SYSCOMMAND, WM_TIMER, WM_USER, WNDCLASSEXW, WS_CAPTION,
    WS_CHILD, WS_GROUP, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};

/// Window class; a second instance finds the running one by it.
const CLASS: PCWSTR = w!("RustyPredator.Main");
const INSPECT_CLASS: PCWSTR = w!("RimePilot.Inspection");
const TITLE: &str = "RimePilot";

// Control ids. Each fan group's row uses the same ids offset by `group index * FAN_ID_STRIDE`.
const FAN_ID_STRIDE: i32 = 10;
const ID_FAN_RADIO: i32 = 100; // + group*stride + mode index (0..3)
const ID_FAN_TRACK: i32 = 103; // + group*stride
const ID_FAN_PCT: i32 = 104; // + group*stride
const ID_FAN_TRACK_GPU: i32 = ID_FAN_TRACK + fan_row(FanGroup::Gpu);
const ID_TURBO: i32 = 120;
const ID_GPU_OC: i32 = 121;
const ID_LCD: i32 = 122;
const ID_ECO: i32 = 123;
const ID_GPU_MODE: i32 = 124;
const ID_GPU_MODE_NOTE: i32 = 125;
const ID_COOLBOOST: i32 = 126;
const ID_BALANCED: i32 = 127;
const ID_WIN_KEY: i32 = 128;
const ID_BOOT: i32 = 129;
const ID_KB_EFFECT: i32 = 130;
const ID_KB_DIR: i32 = 131;
const ID_KB_BRIGHT: i32 = 132;
const ID_KB_SPEED: i32 = 133;
const ID_KB_TIMEOUT: i32 = 134;
const ID_USB_CHARGE: i32 = 135;
const ID_ZONE: i32 = 140; // + zone
const ID_KB_COLOR: i32 = 144;
const ID_SENSOR: i32 = 150; // + index in Sensor::ALL
const ID_STATUS: i32 = 160;
const ID_ENABLE: i32 = 161;
// Tray menu items.
const IDM_HIDE: usize = 207;
const IDM_MINI: usize = 206;
const IDM_SHOW: usize = 200;
const IDM_TURBO: usize = 201;
const IDM_EXIT: usize = 202;
const IDM_TURBO_BUTTON: usize = 203;
const IDM_ECO: usize = 204;
const IDM_BALANCED: usize = 205;

/// Tray icon callback (mouse message in the low word of lParam).
const WM_APP_MONITOR: u32 = WM_APP + 6;
const WM_APP_UI: u32 = WM_APP + 5;
const WM_APP_TRAY: u32 = WM_APP + 1;
const WM_APP_BROKER: u32 = WM_APP + 2;
/// Sent by a second instance started without `--toggle`: show the window.
const WM_APP_SHOW: u32 = WM_APP + 3;
/// Sent by `--toggle` (PredatorSense button launcher) to a running instance.
const WM_APP_TOGGLE: u32 = WM_APP + 4;
const TIMER_SENSORS: usize = 1;
const SENSOR_PERIOD_MS: u32 = 2000;
/// A `--toggle` this soon after a raw-input press of the PredatorSense button is the launcher's
/// echo of that press (Explorer takes up to ~1 s to start it).
const TOGGLE_ECHO_MS: u64 = 2500;

// Raw control styles / messages (kept as plain integers to avoid newtype juggling; the
// trailing `_` keeps them apart from the windows crate's typed constants of the same name).
const BS_AUTOCHECKBOX_: u32 = 0x3;
const BS_GROUPBOX_: u32 = 0x7;
const BS_AUTORADIOBUTTON_: u32 = 0x9;
const BS_OWNERDRAW_: u32 = 0xB;
const BS_PUSHLIKE_: u32 = 0x1000;
const SS_CENTERIMAGE_: u32 = 0x200;
const SS_ENDELLIPSIS_: u32 = 0x4000;
const CBS_DROPDOWNLIST_: u32 = 0x3;
const TBS_AUTOTICKS_: u32 = 0x1;
const TBS_NOTICKS_: u32 = 0x10;
const TBM_GETPOS_: u32 = WM_USER;
const TBM_SETPOS_: u32 = WM_USER + 5;
const TBM_SETRANGE_: u32 = WM_USER + 6;
const TBM_SETTICFREQ_: u32 = WM_USER + 20;
const TBM_SETPAGESIZE_: u32 = WM_USER + 21;
const TB_THUMBTRACK_: u32 = 5;
const CB_ADDSTRING_: u32 = 0x143;
const CB_GETCURSEL_: u32 = 0x147;
const CB_SETCURSEL_: u32 = 0x14E;
const CBN_SELCHANGE_: u32 = 1;
const BM_GETCHECK_: u32 = 0xF0;
const BM_SETCHECK_: u32 = 0xF1;
const BN_CLICKED_: u32 = 0;
const PBT_APMPOWERSTATUSCHANGE_: usize = 0xA;
const APPCOMMAND_LAUNCH_APP1_: u32 = 17;
const PBT_APMRESUMEAUTOMATIC_: usize = 0x12;

/// Fan modes in radio-button order.
const FAN_MODES: [FanMode; 3] = [FanMode::Auto, FanMode::Max, FanMode::Custom];

#[derive(PartialEq, Eq, Clone, Copy)]
enum Access {
    Inspection,
    Eligible,
}

impl Access {
    fn for_launch(mode: StartMode, provider: Provider) -> Self {
        if mode == StartMode::Inspect || provider != Provider::Triton515 {
            Self::Inspection
        } else {
            Self::Eligible
        }
    }
}

/// Everything the window procedure works with.
struct App {
    view: Option<view::View>,
    prefs: serde_json::Value,
    device: Device,
    access: Access,
    monitor: crate::inspection::Monitor,
    resources: resources::Resources,
    start_maximized: bool,
    tray_state: tray::TrayState,
    ctl: Snapshot,
    client: Option<Client>,
    restart_after_mux: Option<GpuMode>,
    hwnd: HWND,
    font: HFONT,
    icon: HICON,
    icon_small: HICON,
    /// System DPI / 96: layout coordinates are in 96-DPI pixels.
    scale: f32,
    /// `sync` is updating the controls: ignore the notifications that causes.
    syncing: bool,
    /// Message id Explorer broadcasts when it restarts (the tray icon must be re-added).
    taskbar_created: u32,
    /// The color dialog's custom colors, kept for the session.
    custom_colors: [COLORREF; 16],
    /// Text shown per sensor label, to skip redundant redraws.
    sensor_text: Vec<String>,
    /// PredatorSense button currently held (ignore auto-repeat).
    predator_key_held: bool,
    /// When the button was last handled from raw input; the `--toggle` request Explorer sends
    /// for the same press (remapped key) arrives later and must not toggle again.
    predator_key_pressed_at: Option<std::time::Instant>,
    /// Opt-in diagnostics: `%APPDATA%\RustyPredator\debug` exists -> events go to debug.log.
    debug: Option<(std::fs::File, std::time::Instant)>,
    /// GPU mode in use since boot, and the one the firmware will use from the next start (the
    /// running one unless it was switched since Windows started; `None` without a GPU mode switch).
    gpu_mode_running: GpuMode,
    gpu_mode_next: Option<GpuMode>,
}

/// UTF-16 string for Win32 calls.
fn wide(s: &str) -> HSTRING {
    HSTRING::from(s)
}

/// `SendMessageW` with plain integers.
unsafe fn send(h: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    SendMessageW(h, msg, Some(WPARAM(wp)), Some(LPARAM(lp))).0
}

/// The child control with this id.
unsafe fn item(parent: HWND, id: i32) -> HWND {
    GetDlgItem(Some(parent), id).unwrap_or_default()
}

/// Low 16 bits of a message parameter (Win32 `LOWORD`).
#[allow(clippy::cast_possible_truncation, reason = "keeping the low 16 bits is the point")]
const fn loword(v: usize) -> u16 {
    v as u16
}

/// Bits 16..32 of a message parameter (Win32 `HIWORD`).
#[allow(clippy::cast_possible_truncation, reason = "keeping 16 bits is the point")]
const fn hiword(v: usize) -> u16 {
    (v >> 16) as u16
}

/// Control id of item `index` in a row of controls whose ids start at `base` (sensor labels,
/// zone buttons).
#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap, reason = "rows hold fewer than 16 controls")]
const fn row_id(base: i32, index: usize) -> i32 {
    base + index as i32
}

/// Position of control `id` in the row of `len` controls starting at `base`, if it is in it.
fn row_index(id: i32, base: i32, len: usize) -> Option<usize> {
    usize::try_from(id - base).ok().filter(|&i| i < len)
}

/// Id offset of fan group `g`'s row of controls: its ids are `ID_FAN_*` plus this.
#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap, reason = "there are two fan groups")]
const fn fan_row(g: FanGroup) -> i32 {
    g.index() as i32 * FAN_ID_STRIDE
}

/// The fan group and mode of a fan mode radio button; `None` for any other control.
fn fan_radio(id: i32) -> Option<(FanGroup, FanMode)> {
    let offset = id - ID_FAN_RADIO;
    let group = FanGroup::ALL.get(usize::try_from(offset / FAN_ID_STRIDE).ok()?)?;
    let mode = FAN_MODES.get(usize::try_from(offset % FAN_ID_STRIDE).ok()?)?;
    Some((*group, *mode))
}

/// `v` layout pixels (96 DPI) in device pixels at display `scale`.
#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation, reason = "layout sizes are far below 2^23")]
fn scale_px(v: i32, scale: f32) -> i32 {
    (v as f32 * scale).round() as i32
}

/// `debug.log` next to the settings, only when a file named `debug` exists there.
fn open_debug_log() -> Option<(std::fs::File, std::time::Instant)> {
    let dir = settings::path()?.parent()?.to_path_buf();
    if !dir.join("debug").exists() {
        return None;
    }
    let open = || std::fs::OpenOptions::new().create(true).append(true).open(dir.join("debug.log"));
    let f = crate::system::as_plain_user(open).ok()?;
    Some((f, std::time::Instant::now()))
}

/// Restart Windows in a few seconds (GPU mode changes need it).
fn restart_windows() -> std::io::Result<()> {
    hidden_command("shutdown.exe").args(["/r", "/t", "5", "/c", "RimePilot: switching the GPU mode"]).spawn().map(drop)
}

impl App {
    /// 96-DPI layout pixels -> device pixels.
    fn px(&self, v: i32) -> i32 {
        scale_px(v, self.scale)
    }

    /// Create a child control at a 96-DPI position, with the dialog font.
    #[allow(clippy::too_many_arguments, reason = "mirrors CreateWindowExW: class, text, style, rectangle, id")]
    unsafe fn child(&self, class: PCWSTR, text: &str, style: u32, x: i32, y: i32, w: i32, h: i32, id: i32) -> HWND {
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class,
            &wide(text),
            WINDOW_STYLE(style) | WS_CHILD | WS_VISIBLE,
            self.px(x),
            self.px(y),
            self.px(w),
            self.px(h),
            Some(self.hwnd),
            Some(HMENU(id as isize as *mut _)),
            None,
            None,
        )
        .unwrap_or_default();
        send(hwnd, WM_SETFONT, self.font.0 as usize, 0);
        hwnd
    }

    /// One-line static text (id -1 when it is never updated).
    unsafe fn label(&self, text: &str, x: i32, y: i32, w: i32, id: i32) -> HWND {
        self.child(w!("STATIC"), text, SS_CENTERIMAGE_ | SS_ENDELLIPSIS_, x, y, w, 24, id)
    }

    /// Group box frame around a section.
    unsafe fn group(&self, text: &str, x: i32, y: i32, w: i32, h: i32) {
        self.child(w!("BUTTON"), text, BS_GROUPBOX_, x, y, w, h, -1);
    }

    /// Horizontal slider over `min..=max`; page steps of 10 on wide ranges, else 1.
    #[allow(clippy::too_many_arguments, reason = "rectangle, id, range and tick style of one slider")]
    unsafe fn trackbar(&self, x: i32, y: i32, w: i32, id: i32, min: u8, max: u8, ticks: bool) -> HWND {
        let style = WS_TABSTOP.0 | if ticks { TBS_AUTOTICKS_ } else { TBS_NOTICKS_ };
        let h = self.child(w!("msctls_trackbar32"), "", style, x, y, w, 28, id);
        send(h, TBM_SETRANGE_, 1, (isize::from(max) << 16) | isize::from(min));
        send(h, TBM_SETTICFREQ_, 10, 0);
        send(h, TBM_SETPAGESIZE_, 0, if max > 20 { 10 } else { 1 });
        h
    }

    /// Drop-down list with `items` (the height includes the open list).
    unsafe fn combo(&self, x: i32, y: i32, w: i32, id: i32, items: &[&str]) -> HWND {
        let combo = self.child(w!("COMBOBOX"), "", CBS_DROPDOWNLIST_ | WS_TABSTOP.0 | WS_VSCROLL.0, x, y, w, 200, id);
        for item in items {
            let text = wide(item);
            send(combo, CB_ADDSTRING_, 0, text.as_ptr() as isize);
        }
        combo
    }

    /// Check box / radio button `id` is checked.
    unsafe fn is_checked(&self, id: i32) -> bool {
        send(item(self.hwnd, id), BM_GETCHECK_, 0, 0) == 1
    }

    unsafe fn set_checked(&self, id: i32, on: bool) {
        send(item(self.hwnd, id), BM_SETCHECK_, usize::from(on), 0);
    }

    /// Selected index of combo box `id` (negative when nothing is selected).
    unsafe fn combo_sel(&self, id: i32) -> isize {
        send(item(self.hwnd, id), CB_GETCURSEL_, 0, 0)
    }

    /// Select index `sel` of combo box `id` (`usize::MAX` clears the selection).
    unsafe fn set_combo_sel(&self, id: i32, sel: usize) {
        send(item(self.hwnd, id), CB_SETCURSEL_, sel, 0);
    }

    /// Show `msg` as a tray balloon when the window is hidden (no other feedback then).
    unsafe fn notify_if_hidden(&self, msg: &str) {
        if !IsWindowVisible(self.hwnd).as_bool() {
            self.tray(NIM_MODIFY, Some(msg));
        }
    }

    unsafe fn build_locked(&self) {
        self.child(
            w!("STATIC"),
            "Hardware is locked. Enabling control will restore saved settings.",
            0,
            20,
            20,
            422,
            54,
            ID_STATUS,
        );
        self.child(w!("BUTTON"), "Enable hardware control", WS_TABSTOP.0, 20, 85, 240, 36, ID_ENABLE);
    }

    /// Create every control, one group box at a time. Controls for features this machine lacks are
    /// disabled or hidden.
    unsafe fn build(&mut self) {
        let caps = self.ctl.caps.clone();
        self.build_monitoring(&caps);
        self.build_fans(&caps);
        self.build_performance(&caps);
        self.build_keyboard(&caps);
        self.build_system(&caps);
        self.child(w!("STATIC"), "", SS_CENTERIMAGE_ | SS_ENDELLIPSIS_, 12, 544, 436, 22, ID_STATUS);
    }

    /// One label per sensor; sensors that don't answer are hidden.
    unsafe fn build_monitoring(&mut self, caps: &Capabilities) {
        self.group("Monitoring", 8, 6, 444, 82);
        for (i, s) in (0..).zip(Sensor::ALL.iter()) {
            let x = 20 + (i % 3) * 145;
            let y = 26 + (i / 3) * 26;
            let h = self.label(&format_sensor(*s, None, None), x, y, 140, ID_SENSOR + i);
            if !caps.sensors.contains(s) {
                let _ = ShowWindow(h, SW_HIDE);
            }
        }
    }

    /// Auto / Max / Custom and a speed slider per fan group, and CoolBoost.
    unsafe fn build_fans(&mut self, caps: &Capabilities) {
        let tab = WS_TABSTOP.0;
        self.group("Fans", 8, 94, 444, 118);
        for (row, g) in (0..).zip(FanGroup::ALL) {
            let base = fan_row(g);
            let y = 114 + row * 32;
            let present = caps.has_group(g);
            self.label(g.label(), 20, y, 40, -1);
            // One radio button per `FAN_MODES` entry: (text, x, width).
            let radios = [("Auto", 62, 56), ("Max", 120, 50), ("Custom", 172, 66)];
            for (i, (text, x, width)) in (0..).zip(radios) {
                let style = BS_AUTORADIOBUTTON_ | tab | if i == 0 { WS_GROUP.0 } else { 0 };
                let h = self.child(w!("BUTTON"), text, style, x, y, width, 24, ID_FAN_RADIO + base + i);
                let _ = EnableWindow(h, present);
            }
            let track = self.trackbar(240, y - 2, 168, ID_FAN_TRACK + base, 0, 100, true);
            let _ = EnableWindow(track, present);
            self.label("", 410, y, 38, ID_FAN_PCT + base);
        }

        let h = self.child(
            w!("BUTTON"),
            "CoolBoost (stronger Auto fan curve)",
            BS_AUTOCHECKBOX_ | tab,
            20,
            178,
            300,
            24,
            ID_COOLBOOST,
        );
        let _ = EnableWindow(h, caps.coolboost);
    }

    /// The three modes, GPU overclock, LCD overdrive and GPU mode.
    unsafe fn build_performance(&mut self, caps: &Capabilities) {
        let tab = WS_TABSTOP.0;
        self.group("Performance", 8, 218, 444, 92);
        let h = self.child(
            w!("BUTTON"),
            "Turbo",
            BS_AUTOCHECKBOX_ | BS_PUSHLIKE_ | tab | WS_GROUP.0,
            20,
            238,
            58,
            28,
            ID_TURBO,
        );
        let _ = EnableWindow(h, caps.turbo_led || caps.gpu_oc || caps.fan_slots != 0);
        let h =
            self.child(w!("BUTTON"), "Balanced", BS_AUTOCHECKBOX_ | BS_PUSHLIKE_ | tab, 82, 238, 68, 28, ID_BALANCED);
        let _ = EnableWindow(h, caps.fan_slots != 0);
        // Eco is always enabled: its CPU/GPU limits work on any machine, its fan part follows the
        // detected fans.
        self.child(w!("BUTTON"), "Eco", BS_AUTOCHECKBOX_ | BS_PUSHLIKE_ | tab, 154, 238, 50, 28, ID_ECO);
        self.label("GPU OC", 210, 240, 46, -1);
        let h = self.combo(258, 239, 84, ID_GPU_OC, &GpuOc::ALL.map(GpuOc::label));
        let _ = EnableWindow(h, caps.gpu_oc);
        let h = self.child(w!("BUTTON"), "LCD overdrive", BS_AUTOCHECKBOX_ | tab, 348, 240, 100, 24, ID_LCD);
        let _ = EnableWindow(h, caps.lcd_overdrive);
        self.label("GPU mode", 20, 276, 62, -1);
        let h = self.combo(84, 275, 150, ID_GPU_MODE, &[GpuMode::Hybrid.label(), GpuMode::Discrete.label()]);
        let _ = EnableWindow(h, caps.gpu_mode);
        self.label("", 244, 276, 204, ID_GPU_MODE_NOTE);
    }

    /// Lighting effect and its options, zone colors, Win key and backlight timeout.
    unsafe fn build_keyboard(&mut self, caps: &Capabilities) {
        let tab = WS_TABSTOP.0;
        self.group("Keyboard", 8, 316, 444, 164);
        self.label("Effect", 20, 336, 46, -1);
        self.combo(68, 336, 110, ID_KB_EFFECT, &KbEffect::ALL.map(KbEffect::label));
        self.label("Direction", 194, 336, 60, -1);
        self.combo(256, 336, 130, ID_KB_DIR, &["Right to left", "Left to right"]);
        self.label("Brightness", 20, 370, 66, -1);
        self.trackbar(88, 368, 140, ID_KB_BRIGHT, 0, KB_MAX_BRIGHTNESS / KB_BRIGHTNESS_STEP, true);
        self.label("Speed", 240, 370, 40, -1);
        self.trackbar(282, 368, 150, ID_KB_SPEED, 1, KB_MAX_SPEED, true);
        for (z, column) in (0..KB_ZONES).zip(0..) {
            let h = self.child(
                w!("BUTTON"),
                &format!("Zone {}", z + 1),
                BS_OWNERDRAW_ | tab,
                20 + column * 76,
                406,
                70,
                30,
                ID_ZONE + column,
            );
            if !caps.has_zone(z) {
                let _ = ShowWindow(h, SW_HIDE);
            }
        }
        self.child(w!("BUTTON"), "Effect color", BS_OWNERDRAW_ | tab, 324, 406, 116, 30, ID_KB_COLOR);
        if !caps.kb_effects {
            for id in [ID_KB_EFFECT, ID_KB_DIR, ID_KB_BRIGHT, ID_KB_SPEED, ID_KB_COLOR] {
                let _ = EnableWindow(item(self.hwnd, id), false);
            }
        }
        let h = self.child(w!("BUTTON"), "Win key", BS_AUTOCHECKBOX_ | tab, 20, 446, 70, 24, ID_WIN_KEY);
        let _ = EnableWindow(h, caps.win_key);
        self.label("Backlight off when idle", 110, 446, 140, -1);
        let h =
            self.combo(252, 446, 90, ID_KB_TIMEOUT, &KB_TIMEOUTS.map(kb_timeout_label).each_ref().map(String::as_str));
        let _ = EnableWindow(h, caps.kb_timeout);
    }

    /// Boot animation and USB charging when off.
    unsafe fn build_system(&mut self, caps: &Capabilities) {
        let tab = WS_TABSTOP.0;
        self.group("System", 8, 486, 444, 52);
        let h = self.child(w!("BUTTON"), "Boot animation and sound", BS_AUTOCHECKBOX_ | tab, 20, 506, 190, 24, ID_BOOT);
        let _ = EnableWindow(h, caps.boot_animation);
        self.label("USB charging when off", 218, 506, 130, -1);
        let h = self.combo(
            350,
            506,
            94,
            ID_USB_CHARGE,
            &USB_CHARGE_FLOORS.map(usb_charge_label).each_ref().map(String::as_str),
        );
        let _ = EnableWindow(h, caps.usb_charge);
    }

    /// Reflect controller state in the controls without triggering handlers.
    unsafe fn sync(&mut self) {
        if self.view.is_some() {
            self.sync_ui();
            return;
        }
        self.syncing = true;
        let s = self.ctl.settings.clone();
        for g in FanGroup::ALL {
            let base = fan_row(g);
            let mode = self.ctl.effective_fan_mode(g);
            for (i, m) in (0..).zip(FAN_MODES) {
                self.set_checked(ID_FAN_RADIO + base + i, m == mode);
            }
            // The slider shows the user's own speed, also while a curve drives the fans.
            let pct = s.fan_pct[g.index()];
            send(item(self.hwnd, ID_FAN_TRACK + base), TBM_SETPOS_, 1, pct as isize);
            let _ = SetWindowTextW(item(self.hwnd, ID_FAN_PCT + base), &wide(&format!("{pct}%")));
        }
        self.set_checked(ID_TURBO, s.turbo);
        self.set_checked(ID_ECO, s.eco);
        self.set_checked(ID_BALANCED, s.balanced);

        self.set_combo_sel(ID_GPU_OC, self.ctl.effective_gpu_oc() as usize);
        self.set_checked(ID_LCD, s.lcd_overdrive);
        self.set_checked(ID_COOLBOOST, s.coolboost);
        self.set_checked(ID_WIN_KEY, s.win_key);
        self.set_checked(ID_BOOT, s.boot_animation);
        // A value the combo box does not offer shows as no selection.
        let timeout = KB_TIMEOUTS.iter().position(|&t| t == s.kb_timeout).unwrap_or(usize::MAX);
        self.set_combo_sel(ID_KB_TIMEOUT, timeout);
        let usb = USB_CHARGE_FLOORS.iter().position(|&f| f == s.usb_charge).unwrap_or(usize::MAX);
        self.set_combo_sel(ID_USB_CHARGE, usb);
        let gpu_mode = match self.gpu_mode_next {
            Some(GpuMode::Hybrid) => 0,
            Some(GpuMode::Discrete) => 1,
            None => usize::MAX,
        };
        self.set_combo_sel(ID_GPU_MODE, gpu_mode);
        let note = match self.gpu_mode_next {
            _ if !self.ctl.caps.gpu_mode => "Not available on this model".to_string(),
            Some(next) if next != self.gpu_mode_running => format!("Restart to switch to {}", next.label()),
            _ => format!("Running: {}", self.gpu_mode_running.label()),
        };
        let _ = SetWindowTextW(item(self.hwnd, ID_GPU_MODE_NOTE), &wide(&note));
        self.set_combo_sel(ID_KB_EFFECT, s.kb.effect as usize);
        // Directions are 1-based.
        self.set_combo_sel(ID_KB_DIR, s.kb.direction as usize - 1);
        // The brightness slider counts steps of KB_BRIGHTNESS_STEP (rounded to the nearest).
        let brightness_step = (s.kb.brightness + KB_BRIGHTNESS_STEP / 2) / KB_BRIGHTNESS_STEP;
        send(item(self.hwnd, ID_KB_BRIGHT), TBM_SETPOS_, 1, brightness_step as isize);
        send(item(self.hwnd, ID_KB_SPEED), TBM_SETPOS_, 1, s.kb.speed.max(1) as isize);
        if self.ctl.caps.kb_effects {
            let effect = s.kb.effect;
            let _ = EnableWindow(item(self.hwnd, ID_KB_DIR), effect.uses_direction());
            let _ = EnableWindow(item(self.hwnd, ID_KB_SPEED), effect != KbEffect::Static);
            let _ = EnableWindow(item(self.hwnd, ID_KB_COLOR), effect.uses_color());
            for z in 0..KB_ZONES {
                let _ = EnableWindow(item(self.hwnd, row_id(ID_ZONE, z)), effect == KbEffect::Static);
            }
        }
        for id in (ID_ZONE..row_id(ID_ZONE, KB_ZONES)).chain([ID_KB_COLOR]) {
            let _ = InvalidateRect(Some(item(self.hwnd, id)), None, true);
        }
        self.syncing = false;
    }

    unsafe fn set_status(&self, text: &str) {
        if self.view.is_some() {
            self.send_ui(&serde_json::json!({"status":text}));
            return;
        }
        let _ = SetWindowTextW(item(self.hwnd, ID_STATUS), &wide(text));
    }

    unsafe fn refresh_sensors(&mut self) {
        if !IsWindowVisible(self.hwnd).as_bool() || IsIconic(self.hwnd).as_bool() {
            return;
        }
        if self.view.as_ref().is_some_and(|v| v.ready) {
            let packet = self.resources.sample();
            self.send_ui(&packet);
            if self.can_monitor() {
                if let Some(packet) = self.poll_monitor() {
                    self.send_ui(&packet);
                }
            }
        }
        if self.ctl.live() {
            self.request("sample", &Value::Null);
        }
    }
    unsafe fn on_power_event(&mut self, event: usize) {
        let resume = event == PBT_APMRESUMEAUTOMATIC_;
        if self.ctl.live() && (event == PBT_APMPOWERSTATUSCHANGE_ || resume) {
            self.request("power", &json!(resume));
        }
        if resume {
            self.pause_monitor();
            self.refresh_sensors();
        }
    }
    unsafe fn close_window(&mut self) {
        if self.prefs["closeTray"] == false || !self.tray_state.ready {
            let _ = DestroyWindow(self.hwnd);
        } else {
            self.hide();
        }
    }
    fn pause_monitor(&mut self) {
        self.resources = resources::Resources::default();
        self.monitor.reset();
    }
    /// Windows only lets the foreground thread hand out focus; borrow its input queue briefly.
    unsafe fn bring_to_front(&self) {
        let fg = GetForegroundWindow();
        let me = GetCurrentThreadId();
        let other = if fg.is_invalid() { 0 } else { GetWindowThreadProcessId(fg, None) };
        let attached = other != 0 && other != me && AttachThreadInput(me, other, true).as_bool();
        let _ = BringWindowToTop(self.hwnd);
        let _ = SetForegroundWindow(self.hwnd);
        if attached {
            let _ = AttachThreadInput(me, other, false);
        }
        if GetForegroundWindow() != self.hwnd {
            SwitchToThisWindow(self.hwnd, true);
        }
    }

    /// Append a line to debug.log, if diagnostics are on.
    fn debug_log(&mut self, msg: &str) {
        use std::io::Write;
        if let Some((f, t0)) = &mut self.debug {
            let _ = writeln!(f, "{:9.3}s  {msg}", t0.elapsed().as_secs_f64());
        }
    }

    /// PredatorSense button: bring the window up, or hide it if it is already in front.
    unsafe fn toggle_window_from_button(&mut self) {
        let visible = IsWindowVisible(self.hwnd).as_bool();
        let iconic = IsIconic(self.hwnd).as_bool();
        let fg = GetForegroundWindow();
        let front = visible && !iconic && fg == self.hwnd;
        self.debug_log(&format!(
            "predator_key: visible={visible} iconic={iconic} foreground={:?} ours={:?} -> {}",
            fg.0,
            self.hwnd.0,
            if front { "hide" } else { "show" }
        ));
        if front {
            self.hide();
        } else {
            self.show();
        }
    }

    /// `WM_INPUT`: react to the PredatorSense button's key-down (once per press).
    unsafe fn on_raw_input(&mut self, lp: LPARAM) {
        let mut ri = RAWINPUT::default();
        let mut size = size_u32::<RAWINPUT>();
        let header_size = size_u32::<RAWINPUTHEADER>();
        let n = GetRawInputData(
            HRAWINPUT(lp.0 as *mut _),
            RID_INPUT,
            Some((&raw mut ri).cast()),
            &raw mut size,
            header_size,
        );
        if n == u32::MAX || ri.header.dwType != RIM_TYPEKEYBOARD.0 {
            return;
        }
        let k = ri.data.keyboard;
        // Log anything that looks like the button (original or remapped codes, see is_predator_key).
        let maybe_button = matches!(k.VKey, VK_PREDATOR_KEY | VK_LAUNCH_APP1)
            || matches!(k.MakeCode, SCAN_PREDATOR_KEY | SCAN_LAUNCH_APP1);
        if self.debug.is_some() && maybe_button {
            let line = format!(
                "raw input: make={:#04x} flags={:#x} vkey={:#04x} message={:#x} device={:?} held={}",
                k.MakeCode, k.Flags, k.VKey, k.Message, ri.header.hDevice.0, self.predator_key_held
            );
            self.debug_log(&line);
        }
        if !is_predator_key(k.MakeCode, u32::from(k.Flags) & RI_KEY_E0 != 0, k.VKey) {
            return;
        }
        let down = u32::from(k.Flags) & RI_KEY_BREAK == 0;
        if down && !self.predator_key_held {
            self.predator_key_pressed_at = Some(std::time::Instant::now());
            self.toggle_window_from_button();
        }
        self.predator_key_held = down;
    }

    unsafe fn toggle_mode(&self, mode: &str) {
        let next = if self.ctl.state["mode"] == mode { "manual" } else { mode };
        self.request("mode", &json!(next));
    }
    /// GPU mode (MUX) from the combo box: confirm, write, optionally restart.
    unsafe fn change_gpu_mode(&mut self) {
        let m = if self.combo_sel(ID_GPU_MODE) == 0 { GpuMode::Hybrid } else { GpuMode::Discrete };
        self.confirm_gpu_mode(m);
    }

    unsafe fn confirm_gpu_mode(&mut self, m: GpuMode) {
        if Some(m) == self.gpu_mode_next {
            self.sync();
            return;
        }
        let detail = match m {
            GpuMode::Hybrid => {
                "The Intel GPU drives the screen and the NVIDIA GPU works on demand: \
                 longer battery life, slightly lower game performance."
            }
            GpuMode::Discrete => {
                "The NVIDIA GPU drives the screen directly: best game performance, shorter battery life."
            }
        };
        let text = format!(
            "Switch the GPU mode to {}?\n\n{detail}\n\nThe change takes effect after a restart.\n\n\
             Yes: switch and restart now (save your work first)\n\
             No: switch, restart later\n\
             Cancel: keep the current mode",
            m.label()
        );
        let text = if self.view.is_none() || self.prefs["lang"] != "fa" {
            text
        } else {
            let label = if m == GpuMode::Hybrid { "ترکیبی" } else { "مجزا" };
            format!("تغییر گرافیک به حالت {label}؟\nتغییر با راه‌اندازی مجدد اعمال می‌شود.\nبله — ذخیره و راه‌اندازی مجدد ویندوز پس از ۵ ثانیه. ابتدا کارهایتان را ذخیره کنید.\nخیر — ذخیره و راه‌اندازی در فرصت بعدی\nلغو — بدون تغییر")
        };
        let answer =
            MessageBoxW(Some(self.hwnd), &wide(&text), &wide(TITLE), MB_YESNOCANCEL | MB_ICONQUESTION | MB_DEFBUTTON2);
        if answer != IDYES && answer != IDNO {
            self.sync();
            return;
        }
        if self.request("mux", &json!(m as u8)) {
            self.restart_after_mux = (answer == IDYES).then_some(m);
        }
    }
    /// The color dialog, starting at `initial`; `None` when cancelled.
    unsafe fn pick_color(&mut self, initial: Rgb) -> Option<Rgb> {
        let mut cc = CHOOSECOLORW {
            lStructSize: size_u32::<CHOOSECOLORW>(),
            hwndOwner: self.hwnd,
            rgbResult: COLORREF(initial.colorref()),
            lpCustColors: self.custom_colors.as_mut_ptr(),
            Flags: CC_RGBINIT | CC_FULLOPEN,
            ..Default::default()
        };
        ChooseColorW(&raw mut cc).as_bool().then(|| Rgb::from_colorref(cc.rgbResult.0))
    }

    /// `WM_COMMAND` from a control: dispatch on the control id and notification code.
    unsafe fn on_command(&mut self, id: i32, code: u32) {
        if self.syncing {
            return;
        }
        if id == ID_ENABLE && code == BN_CLICKED_ {
            self.enable();
            return;
        }
        if !self.ctl.live() {
            return;
        }
        if let Some((g, m)) = fan_radio(id).filter(|_| code == BN_CLICKED_) {
            if self.ctl.effective_fan_mode(g) != m {
                self.request("fan", &json!([g.index(), m.as_str()]));
            }
            return;
        }
        if let Some(z) = row_index(id, ID_ZONE, KB_ZONES).filter(|_| code == BN_CLICKED_) {
            if let Some(c) = self.pick_color(self.ctl.settings.zones[z]) {
                self.request("zone", &json!([z, c.to_hex()]));
            }
            return;
        }
        match (id, code) {
            (ID_TURBO, BN_CLICKED_) => self.toggle_mode("turbo"),
            (ID_ECO, BN_CLICKED_) => self.toggle_mode("eco"),
            (ID_BALANCED, BN_CLICKED_) => self.toggle_mode("balanced"),
            (ID_GPU_MODE, CBN_SELCHANGE_) => self.change_gpu_mode(),
            (ID_KB_COLOR, BN_CLICKED_) => {
                if let Some(c) = self.pick_color(self.ctl.settings.kb.color) {
                    self.request("color", &json!(c.to_hex()));
                }
            }
            (_, BN_CLICKED_) => {
                let key = match id {
                    ID_COOLBOOST => "boost",
                    ID_LCD => "lcd",
                    ID_WIN_KEY => "win",
                    ID_BOOT => "boot",
                    _ => return,
                };
                self.request(key, &json!(self.is_checked(id)));
            }
            (_, CBN_SELCHANGE_) => {
                let Ok(i) = usize::try_from(self.combo_sel(id)) else { return };
                let (key, value) = match id {
                    ID_GPU_OC => ("oc", Some(i)),
                    ID_USB_CHARGE => ("usb", USB_CHARGE_FLOORS.get(i).copied().map(usize::from)),
                    ID_KB_TIMEOUT => ("timeout", KB_TIMEOUTS.get(i).copied().map(usize::from)),
                    ID_KB_EFFECT => ("effect", Some(i)),
                    ID_KB_DIR => ("direction", Some(i + 1)),
                    _ => return,
                };
                if let Some(v) = value {
                    self.request(key, &json!(v));
                }
            }
            _ => {}
        }
    }
    unsafe fn on_hscroll(&mut self, ctrl: HWND, code: u32) {
        if self.syncing || !self.ctl.live() {
            return;
        }
        let id = GetDlgCtrlID(ctrl);
        let pos = u8::try_from(send(ctrl, TBM_GETPOS_, 0, 0)).unwrap_or(0);
        if id == ID_FAN_TRACK || id == ID_FAN_TRACK_GPU {
            let _ = SetWindowTextW(item(self.hwnd, ID_FAN_PCT + id - ID_FAN_TRACK), &wide(&format!("{pos}%")));
        }
        if code == TB_THUMBTRACK_ {
            return;
        }
        match id {
            ID_FAN_TRACK | ID_FAN_TRACK_GPU => {
                let group = usize::from(id == ID_FAN_TRACK_GPU);
                self.request("pct", &json!([group, pos]));
            }
            ID_KB_BRIGHT => {
                self.request("brightness", &json!(pos.saturating_mul(KB_BRIGHTNESS_STEP)));
            }
            ID_KB_SPEED => {
                self.request("speed", &json!(pos));
            }
            _ => {}
        }
    }

    /// `WM_DRAWITEM`: paint a zone / effect color button as a swatch of its color, with the
    /// label in black or white, whichever reads better.
    unsafe fn draw_swatch(&self, dis: &DRAWITEMSTRUCT) {
        let zone = i32::try_from(dis.CtlID).ok().and_then(|id| row_index(id, ID_ZONE, KB_ZONES));
        let color = match zone {
            Some(z) => self.ctl.settings.zones[z],
            None => self.ctl.settings.kb.color,
        };
        let disabled = dis.itemState.0 & ODS_DISABLED.0 != 0;
        let mut rc = dis.rcItem;
        let edge = if dis.itemState.0 & ODS_SELECTED.0 != 0 { EDGE_SUNKEN } else { EDGE_RAISED };
        let _ = DrawEdge(dis.hDC, &raw mut rc, edge, BF_RECT | BF_ADJUST);
        let fill = if disabled { GetSysColor(COLOR_BTNFACE) } else { color.colorref() };
        let brush = CreateSolidBrush(COLORREF(fill));
        FillRect(dis.hDC, &raw const rc, brush);
        let _ = DeleteObject(brush.into());
        // Perceived brightness (Rec. 601 weights, x1000); above ~55 % black text reads better.
        let luma = u32::from(color.r) * 299 + u32::from(color.g) * 587 + u32::from(color.b) * 114;
        let text_color = if disabled {
            GetSysColor(COLOR_GRAYTEXT)
        } else if luma > 140_000 {
            0
        } else {
            WHITE
        };
        SetTextColor(dis.hDC, COLORREF(text_color));
        SetBkMode(dis.hDC, TRANSPARENT);
        let mut text = [0u16; 32];
        let len = usize::try_from(GetWindowTextW(dis.hwndItem, &mut text)).unwrap_or(0);
        let mut text_rc = rc;
        DrawTextW(dis.hDC, &mut text[..len], &raw mut text_rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        if dis.itemState.0 & ODS_FOCUS.0 != 0 {
            let _ = InflateRect(&raw mut rc, -2, -2);
            let _ = DrawFocusRect(dis.hDC, &raw const rc);
        }
    }
}

/// White as a COLORREF (0x00BBGGRR).
const WHITE: u32 = 0x00FF_FFFF;
/// Icon background, as COLORREF (0x00BBGGRR): near-black.
const ICON_BACKGROUND: u32 = 0x0020_1C1A;

/// Draw the app icon (a cyan "R" on near-black) at `size` x `size` pixels; no icon resource
/// is needed.
unsafe fn make_icon(size: i32) -> HICON {
    let screen = GetDC(None);
    let dc = CreateCompatibleDC(Some(screen));
    let color = CreateCompatibleBitmap(screen, size, size);
    // All-zero AND mask (rows padded to 16 bits): every pixel opaque.
    let mask_bits = vec![0u8; usize::try_from(((size + 15) / 16) * 2 * size).unwrap_or(0)];
    let mask = CreateBitmap(size, size, 1, 1, Some(mask_bits.as_ptr().cast()));
    let old = SelectObject(dc, color.into());
    let rc = RECT { left: 0, top: 0, right: size, bottom: size };
    let bg = CreateSolidBrush(COLORREF(ICON_BACKGROUND));
    FillRect(dc, &raw const rc, bg);
    let _ = DeleteObject(bg.into());
    let font = CreateFontW(
        -(size * 9 / 10),
        0,
        0,
        0,
        FW_HEAVY.0.cast_signed(),
        0,
        0,
        0,
        DEFAULT_CHARSET,
        OUT_DEFAULT_PRECIS,
        CLIP_DEFAULT_PRECIS,
        ANTIALIASED_QUALITY,
        0,
        w!("Segoe UI"),
    );
    let old_font = SelectObject(dc, font.into());
    SetBkMode(dc, TRANSPARENT);
    SetTextColor(dc, COLORREF(Rgb::ACER_CYAN.colorref()));
    let mut text: Vec<u16> = "R".encode_utf16().collect();
    let mut text_rc = rc;
    DrawTextW(dc, &mut text, &raw mut text_rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
    SelectObject(dc, old_font);
    let _ = DeleteObject(font.into());
    SelectObject(dc, old);
    let info = ICONINFO { fIcon: TRUE, xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: color };
    let icon = CreateIconIndirect(&raw const info).unwrap_or_default();
    let _ = DeleteObject(color.into());
    let _ = DeleteObject(mask.into());
    let _ = DeleteDC(dc);
    ReleaseDC(None, screen);
    icon
}

impl App {
    unsafe fn dispatch_command(&mut self, wp: WPARAM, lp: LPARAM) {
        let id = loword(wp.0);
        // lParam 0: from a menu (the tray menu), not a control.
        if lp.0 == 0 {
            self.on_menu_command(usize::from(id));
        } else {
            self.on_command(i32::from(id), u32::from(hiword(wp.0)));
        }
    }

    /// A tray menu item was chosen.
    unsafe fn on_menu_command(&mut self, id: usize) {
        match id {
            IDM_SHOW => {
                self.show();
                self.mini(false);
            }
            IDM_HIDE => self.hide(),
            IDM_MINI if self.ctl.live() => {
                self.show();
                self.mini(true);
            }
            IDM_TURBO => self.toggle_mode("turbo"),
            IDM_ECO => self.toggle_mode("eco"),
            IDM_BALANCED => self.toggle_mode("balanced"),
            IDM_TURBO_BUTTON => {
                self.request("watch", &json!(!self.ctl.settings.turbo_button));
            }
            IDM_EXIT => {
                let _ = DestroyWindow(self.hwnd);
            }
            _ => {}
        }
    }

    /// `WM_SIZE`: stop polling the sensors while minimized, resume when restored.
    unsafe fn on_size(&mut self, kind: usize) {
        if kind == SIZE_MINIMIZED as usize && self.tray_state.ready && self.prefs["minimizeTray"] == true {
            self.hide();
            return;
        }
        if let Some(v) = &self.view {
            v.resize(self.hwnd);
            self.sync_caption();
            let show = kind != SIZE_MINIMIZED as usize && IsWindowVisible(self.hwnd).as_bool();
            v.visible(show);
            if show {
                SetTimer(Some(self.hwnd), TIMER_SENSORS, SENSOR_PERIOD_MS, None);
            } else {
                self.pause_monitor();
                let _ = KillTimer(Some(self.hwnd), TIMER_SENSORS);
            }
            return;
        }
        if kind == SIZE_MINIMIZED as usize {
            let _ = KillTimer(Some(self.hwnd), TIMER_SENSORS);
        } else if self.ctl.live() && IsWindowVisible(self.hwnd).as_bool() {
            self.refresh_sensors();
            SetTimer(Some(self.hwnd), TIMER_SENSORS, SENSOR_PERIOD_MS, None);
        }
    }

    /// `--toggle` from the PredatorSense button's launcher. Ignored when raw input already
    /// handled the same press (Explorer takes up to ~1 s to start the launcher).
    unsafe fn on_toggle_request(&mut self) {
        let echo_window = std::time::Duration::from_millis(TOGGLE_ECHO_MS);
        let dup = self.predator_key_pressed_at.is_some_and(|t| t.elapsed() < echo_window);
        let since = self.predator_key_pressed_at.map(|t| t.elapsed().as_millis());
        self.debug_log(&format!("WM_APP_TOGGLE (launcher): ms since last raw press={since:?} duplicate={dup}"));
        if !dup {
            self.toggle_window_from_button();
        }
    }

    /// The window is closing for good (Exit): remove the tray icon and timers, and leave no fan
    /// curve unguarded (fans back to Auto, Eco's limits removed).
    unsafe fn on_destroy(&mut self) {
        self.save_window();
        self.tray(NIM_DELETE, None);
        let _ = KillTimer(Some(self.hwnd), TIMER_SENSORS);
        self.client = None;
    }
}

/// The `App` stored in the window, once `run` has set it (messages before that, and after
/// shutdown, get default handling).
unsafe fn app<'a>(hwnd: HWND) -> Option<&'a mut App> {
    (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut App).as_mut()
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let Some(a) = app(hwnd) else { return DefWindowProcW(hwnd, msg, wp, lp) };
    match msg {
        WM_APP_UI => {
            a.command();
            LRESULT(0)
        }
        WM_COMMAND if a.view.is_some() && lp.0 != 0 => LRESULT(0),
        WM_COMMAND => {
            a.dispatch_command(wp, lp);
            LRESULT(0)
        }
        WM_HSCROLL | WM_DRAWITEM if a.view.is_some() => LRESULT(0),
        WM_HSCROLL => {
            a.on_hscroll(HWND(lp.0 as *mut _), u32::from(loword(wp.0)));
            LRESULT(0)
        }
        WM_DRAWITEM => {
            a.draw_swatch(&*(lp.0 as *const DRAWITEMSTRUCT));
            LRESULT(1)
        }
        WM_TIMER if wp.0 == TIMER_SENSORS => {
            a.refresh_sensors();
            LRESULT(0)
        }
        WM_APP_MONITOR => {
            a.monitor_reply();
            LRESULT(0)
        }
        WM_APP_BROKER => {
            a.reply();
            LRESULT(0)
        }
        WM_GETMINMAXINFO if lp.0 != 0 => {
            a.limit_size(lp);
            LRESULT(0)
        }
        WM_SYSCOMMAND
            if wp.0 & 0xfff0 == SC_MINIMIZE as usize && a.tray_state.ready && a.prefs["minimizeTray"] == true =>
        {
            a.hide();
            LRESULT(0)
        }
        WM_SYSCOMMAND if wp.0 & 0xfff0 == SC_MAXIMIZE as usize && a.is_mini() => {
            a.mini(false);
            LRESULT(0)
        }
        WM_SIZE => {
            a.on_size(wp.0);
            LRESULT(0)
        }
        WM_CLOSE => {
            a.close_window();
            LRESULT(0)
        }
        WM_APP_TRAY => {
            a.tray_click(u32::from(loword(lp.0.cast_unsigned())));
            LRESULT(0)
        }
        WM_APP_SHOW => {
            a.debug_log("WM_APP_SHOW (second instance)");
            a.show();
            LRESULT(0)
        }
        WM_APP_TOGGLE => {
            a.on_toggle_request();
            LRESULT(0)
        }
        // The remapped button reaches us through raw input (any window in front, elevated ones
        // too). When our window is in front it also arrives as an app command: swallow it so it
        // neither toggles twice nor makes Explorer start another instance.
        WM_APPCOMMAND if u32::from(hiword(lp.0.cast_unsigned()) & 0x0FFF) == APPCOMMAND_LAUNCH_APP1_ => {
            a.debug_log("WM_APPCOMMAND launch-app1 (swallowed)");
            LRESULT(1)
        }
        WM_INPUT => {
            a.on_raw_input(lp);
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_POWERBROADCAST => {
            a.on_power_event(wp.0);
            LRESULT(1)
        }
        WM_CTLCOLORSTATIC => {
            // Keep labels on the window background color.
            SetBkMode(HDC(wp.0 as *mut _), TRANSPARENT);
            LRESULT(GetSysColorBrush(COLOR_BTNFACE).0 as isize)
        }
        // Sign-out and shutdown end the process without WM_DESTROY: release the modes now.
        WM_ENDSESSION if wp.0 != 0 => {
            a.on_destroy();
            LRESULT(0)
        }
        WM_DESTROY => {
            a.on_destroy();
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ if msg == a.taskbar_created && msg != 0 => {
            // Explorer restarted: the tray icon is gone, add it again.
            a.restore_tray();
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

fn can_display() -> bool {
    if crate::broker::standard_user() {
        return true;
    }
    unsafe {
        error_box("Start RimePilot normally from Explorer, without Run as administrator.");
    }
    false
}

unsafe fn error_box(text: &str) {
    MessageBoxW(None, &wide(text), &wide(TITLE), MB_ICONERROR | MB_OK);
}

/// Another instance is already running: ask it to show (or, for `--toggle`, show or hide) its
/// window.
unsafe fn signal_running_instance(mode: StartMode) {
    if mode == StartMode::Hidden {
        return;
    }
    if let Ok(h) = FindWindowW(mode.class(), None) {
        // Let the running instance take focus from whoever has it now.
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        let msg = if mode == StartMode::Toggle { WM_APP_TOGGLE } else { WM_APP_SHOW };
        let _ = PostMessageW(Some(h), msg, WPARAM(0), LPARAM(0));
    }
}

/// How the app was started (see main.rs for the command line).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum StartMode {
    /// An independent read-only viewer, even on a matched machine.
    Inspect,
    /// Open the window.
    Window,
    /// Force the classic Win32 controls.
    Classic,
    /// `--hidden`: start in the tray only.
    Hidden,
    /// `--toggle`: started by the PredatorSense button (via the remapped key). A running instance
    /// shows or hides its window; otherwise this instance starts with the window open.
    Toggle,
}

impl StartMode {
    fn class(self) -> PCWSTR {
        if self == Self::Inspect {
            INSPECT_CLASS
        } else {
            CLASS
        }
    }
}

/// Register the window class and create the (still hidden) main window, sized for the layout
/// at the system DPI. Returns the window and the DPI scale.
unsafe fn create_main_window(icon: HICON, icon_small: HICON, class: PCWSTR) -> Option<(HWND, f32)> {
    let hinst = GetModuleHandleW(None).unwrap_or_default();
    let wc = WNDCLASSEXW {
        cbSize: size_u32::<WNDCLASSEXW>(),
        lpfnWndProc: Some(wndproc),
        hInstance: hinst.into(),
        hIcon: icon,
        hIconSm: icon_small,
        hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
        hbrBackground: GetSysColorBrush(COLOR_BTNFACE),
        lpszClassName: class,
        ..Default::default()
    };
    RegisterClassExW(&raw const wc);

    let dpi = u16::try_from(GetDpiForSystem()).unwrap_or(96).max(96);
    let scale = f32::from(dpi) / 96.0;
    let style = WS_OVERLAPPED
        | WS_CAPTION
        | WS_SYSMENU
        | WS_MINIMIZEBOX
        | WS_MAXIMIZEBOX
        | windows::Win32::UI::WindowsAndMessaging::WS_THICKFRAME;
    // Client area 460 x 572 at 96 DPI (the layout in `build`).
    let mut rc = RECT { left: 0, top: 0, right: scale_px(460, scale), bottom: scale_px(572, scale) };
    let _ = AdjustWindowRectEx(&raw mut rc, style, false, WINDOW_EX_STYLE(0));
    let hwnd = CreateWindowExW(
        WINDOW_EX_STYLE(0),
        class,
        &wide(TITLE),
        style,
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        rc.right - rc.left,
        rc.bottom - rc.top,
        None,
        None,
        Some(hinst.into()),
        None,
    )
    .ok()?;
    Some((hwnd, scale))
}

/// The system's message-box font, used for all controls.
unsafe fn message_font() -> HFONT {
    let mut ncm = NONCLIENTMETRICSW { cbSize: size_u32::<NONCLIENTMETRICSW>(), ..Default::default() };
    let ncm_ptr = Some((&raw mut ncm).cast());
    let _ = SystemParametersInfoW(SPI_GETNONCLIENTMETRICS, ncm.cbSize, ncm_ptr, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
    CreateFontIndirectW(&raw const ncm.lfMessageFont)
}

/// Dispatch messages until the window is destroyed (`PostQuitMessage`). `IsDialogMessageW`
/// gives the controls Tab-key navigation.
unsafe fn message_loop(hwnd: HWND, classic: bool) {
    let mut msg = MSG::default();
    while GetMessageW(&raw mut msg, None, 0, 0).as_bool() {
        if !classic || !IsDialogMessageW(hwnd, &raw const msg).as_bool() {
            let _ = TranslateMessage(&raw const msg);
            DispatchMessageW(&raw const msg);
        }
    }
}

unsafe fn create_app(
    (hwnd, scale): (HWND, f32),
    (icon, icon_small): (HICON, HICON),
    device: Device,
    access: Access,
    view: Option<view::View>,
    prefs: Value,
) -> Box<App> {
    let classic = view.is_none();
    let start_maximized = !classic && window::initial_layout(hwnd, scale, &prefs);
    Box::new(App {
        view,
        device,
        prefs,
        access,
        monitor: crate::inspection::Monitor::default(),
        resources: resources::Resources::default(),
        start_maximized,
        tray_state: tray::TrayState::default(),
        ctl: Snapshot::default(),
        client: None,
        restart_after_mux: None,
        hwnd,
        font: message_font(),
        icon,
        icon_small,
        scale,
        syncing: false,

        taskbar_created: RegisterWindowMessageW(w!("TaskbarCreated")),
        custom_colors: [COLORREF(WHITE); 16],
        sensor_text: vec![String::new(); Sensor::ALL.len()],
        predator_key_held: false,
        predator_key_pressed_at: None,
        debug: open_debug_log(),
        gpu_mode_running: running_gpu_mode(&display_adapter_ids()),
        gpu_mode_next: None,
    })
}
#[cfg(test)]
mod desktop_tests;

/// Run the app until Exit; returns the process exit code. Only one instance runs: a second
/// one just signals the first and exits.
#[must_use]
pub fn run(mode: StartMode) -> i32 {
    if !can_display() {
        return 1;
    }
    unsafe {
        let name = if mode == StartMode::Inspect {
            w!("Local\\RimePilot.Inspection")
        } else {
            w!("Local\\RustyPredator.Instance")
        };
        let Ok(_mutex) = CreateMutexW(None, true, name) else {
            return 1;
        };
        if GetLastError() == ERROR_ALREADY_EXISTS {
            signal_running_instance(mode);
            return 0;
        }
        let device = Device::detect();
        let access = Access::for_launch(mode, device.provider);
        if access == Access::Eligible {
            settings::migrate_old_folder();
        }

        let _ = InitCommonControlsEx(&INITCOMMONCONTROLSEX {
            dwSize: size_u32::<INITCOMMONCONTROLSEX>(),
            dwICC: ICC_BAR_CLASSES | ICC_STANDARD_CLASSES,
        });
        let icon = make_icon(32);
        let icon_small = make_icon(16);
        let Some((hwnd, scale)) = create_main_window(icon, icon_small, mode.class()) else {
            error_box("Could not create the main window.");
            return 1;
        };

        let view =
            if mode == StartMode::Classic && access == Access::Eligible { None } else { view::View::create(hwnd).ok() };
        let classic = view.is_none();
        if access == Access::Inspection && classic {
            error_box(&format!("Read only · فقط خواندنی\n{}", device.info(true)));
            return 1;
        }
        let app = Box::into_raw(create_app(
            (hwnd, scale),
            (icon, icon_small),
            device,
            access,
            view,
            dashboard::preferences(),
        ));
        let a = &mut *app;
        if classic {
            a.build_locked();
        }
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, app as isize);
        a.add_tray();
        if !classic {
            let _ = PostMessageW(Some(hwnd), WM_APP_UI, WPARAM(0), LPARAM(0));
        }
        // Keyboard raw input (also when in the background) for the PredatorSense button.
        // HID usage page 1 (generic desktop), usage 6 (keyboard).
        let kbd = RAWINPUTDEVICE { usUsagePage: 0x01, usUsage: 0x06, dwFlags: RIDEV_INPUTSINK, hwndTarget: hwnd };
        if a.access == Access::Eligible && RegisterRawInputDevices(&[kbd], size_u32::<RAWINPUTDEVICE>()).is_err() {
            a.set_status("PredatorSense button unavailable (raw input registration failed)");
        }
        if mode == StartMode::Hidden && a.tray_state.ready {
            if let Some(v) = &a.view {
                v.visible(false);
            }
        } else {
            a.show();
        }

        message_loop(hwnd, classic);

        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        let a = Box::from_raw(app);
        let _ = DeleteObject(a.font.into());
        let _ = DestroyIcon(a.icon);
        let _ = DestroyIcon(a.icon_small);
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn inspection_cannot_offer_control_even_with_an_exact_profile() {
        for provider in [Provider::Windows, Provider::AsusInventory, Provider::AcerProbe, Provider::Triton515] {
            assert!(Access::for_launch(StartMode::Inspect, provider) == Access::Inspection);
            for mode in [StartMode::Hidden, StartMode::Classic, StartMode::Window, StartMode::Toggle] {
                assert_eq!(Access::for_launch(mode, provider) == Access::Eligible, provider == Provider::Triton515);
            }
        }
    }

    /// Every control id `build` creates.
    fn control_ids() -> Vec<i32> {
        let mut ids = Vec::new();
        for g in FanGroup::ALL {
            let base = fan_row(g);
            ids.extend((0..FAN_MODES.len()).map(|i| row_id(ID_FAN_RADIO + base, i)));
            ids.extend([ID_FAN_TRACK + base, ID_FAN_PCT + base]);
        }
        ids.extend([
            ID_TURBO,
            ID_GPU_OC,
            ID_LCD,
            ID_ECO,
            ID_GPU_MODE,
            ID_GPU_MODE_NOTE,
            ID_COOLBOOST,
            ID_BALANCED,
            ID_WIN_KEY,
            ID_BOOT,
            ID_KB_EFFECT,
            ID_KB_DIR,
            ID_KB_BRIGHT,
            ID_KB_SPEED,
            ID_KB_TIMEOUT,
            ID_USB_CHARGE,
            ID_KB_COLOR,
            ID_STATUS,
            ID_ENABLE,
        ]);
        ids.extend((0..KB_ZONES).map(|z| row_id(ID_ZONE, z)));
        ids.extend((0..Sensor::ALL.len()).map(|i| row_id(ID_SENSOR, i)));
        ids
    }

    #[test]
    fn control_ids_are_unique_and_positive() {
        let ids = control_ids();
        let unique: HashSet<_> = ids.iter().collect();
        assert_eq!(unique.len(), ids.len(), "{ids:?}");
        assert!(ids.iter().all(|&id| id > 0));
    }

    #[test]
    fn id_ranges_do_not_overlap() {
        const {
            assert!(ID_FAN_PCT - ID_FAN_RADIO < FAN_ID_STRIDE);
            assert!(ID_FAN_RADIO + fan_row(FanGroup::Gpu) + FAN_ID_STRIDE <= ID_TURBO);
            assert!(row_id(ID_ZONE, KB_ZONES) <= ID_KB_COLOR);
            assert!(row_id(ID_SENSOR, Sensor::ALL.len()) <= ID_STATUS);
            assert!(row_id(ID_FAN_RADIO, FAN_MODES.len()) <= ID_FAN_TRACK);
        }
    }

    #[test]
    fn fan_radio_decodes_every_radio_and_nothing_else() {
        for g in FanGroup::ALL {
            for (i, m) in (0..).zip(FAN_MODES) {
                assert_eq!(fan_radio(ID_FAN_RADIO + fan_row(g) + i), Some((g, m)));
            }
            // The slider and its label are not radio buttons.
            assert_eq!(fan_radio(ID_FAN_TRACK + fan_row(g)), None);
            assert_eq!(fan_radio(ID_FAN_PCT + fan_row(g)), None);
        }
        for id in [ID_FAN_RADIO - 1, ID_FAN_RADIO - FAN_ID_STRIDE, ID_TURBO, ID_ZONE, -1, 0] {
            assert_eq!(fan_radio(id), None, "{id}");
        }
        assert_eq!(FAN_MODES.map(FanMode::as_str), ["auto", "max", "custom"]);
    }

    #[test]
    fn menu_message_and_timer_ids_are_distinct() {
        let menu = [IDM_HIDE, IDM_MINI, IDM_SHOW, IDM_TURBO, IDM_EXIT, IDM_TURBO_BUTTON, IDM_ECO, IDM_BALANCED];
        assert_eq!(menu.iter().collect::<HashSet<_>>().len(), menu.len());
        // 0 is the separator's id.
        assert!(!menu.contains(&0));
        let messages = [WM_APP_MONITOR, WM_APP_UI, WM_APP_TRAY, WM_APP_BROKER, WM_APP_SHOW, WM_APP_TOGGLE];
        assert_eq!(messages.iter().collect::<HashSet<_>>().len(), messages.len());
        assert!(messages.iter().all(|&m| (WM_APP..0xC000).contains(&m)));
    }

    #[test]
    fn tray_texts_fit_the_notify_icon_buffers() {
        let nid = windows::Win32::UI::Shell::NOTIFYICONDATAW::default();
        let title = TITLE.encode_utf16().count();
        assert!(title < nid.szTip.len());
        assert!(title < nid.szInfoTitle.len());
        // `tray` keeps 255 units of a balloon text plus the terminating zero.
        assert_eq!(nid.szInfo.len(), 256);
    }

    #[test]
    fn wide_round_trips() {
        assert_eq!(wide(TITLE).to_string(), TITLE);
        assert!(wide("").is_empty());
        assert_eq!(wide("CPU: 77 °C").to_string(), "CPU: 77 °C");
        assert_eq!(wide("\u{1F600}").len(), 2);
        assert_eq!(wide("a\0b").len(), 3);
    }
}
