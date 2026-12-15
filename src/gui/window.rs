//! Window geometry and visibility are independent of the hardware session.
use super::{scale_px, size_u32, App, HWND, LPARAM, RECT, SENSOR_PERIOD_MS, TIMER_SENSORS};
use serde_json::{json, Value};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowLongPtrW, GetWindowPlacement, IsIconic, IsWindowVisible, IsZoomed, KillTimer, SetTimer, SetWindowLongPtrW,
    SetWindowPlacement, SetWindowPos, ShowWindow, GWL_STYLE, HWND_NOTOPMOST, HWND_TOPMOST, MINMAXINFO, SC_RESTORE,
    SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SW_HIDE, SW_RESTORE, SW_SHOW,
    SW_SHOWMAXIMIZED, WINDOWPLACEMENT, WPF_RESTORETOMAXIMIZED,
};

const DEFAULT: (i32, i32) = (1100, 835);
const MIN: (i32, i32) = (400, 390);
const PANEL: (i32, i32) = (410, 276);

fn layout_path() -> Option<std::path::PathBuf> {
    super::settings::path().map(|p| p.with_file_name("window.json"))
}

fn dimensions(data: &Value) -> (i32, i32) {
    let dimension = |k: &str, default: i32| {
        data[k].as_i64().and_then(|n| i32::try_from(n).ok()).filter(|v| (1..=32768).contains(v)).unwrap_or(default)
    };
    (dimension("width", DEFAULT.0).max(MIN.0), dimension("height", DEFAULT.1).max(MIN.1))
}

unsafe fn work_area(hwnd: HWND) -> Option<RECT> {
    let mut monitor = MONITORINFO { cbSize: size_u32::<MONITORINFO>(), ..Default::default() };
    GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &raw mut monitor)
        .as_bool()
        .then_some(monitor.rcWork)
}
fn centered(work: RECT, size: (i32, i32), scale: f32) -> RECT {
    let w = work.right - work.left;
    let h = work.bottom - work.top;
    let width = scale_px(size.0, scale).min((w - 24).max(1));
    let height = scale_px(size.1, scale).min((h - 24).max(1));
    let left = work.left + (w - width) / 2;
    let top = work.top + (h - height) / 2;
    RECT { left, top, right: left + width, bottom: top + height }
}

unsafe fn center(hwnd: HWND, scale: f32, size: (i32, i32)) {
    if let Some(work) = work_area(hwnd) {
        let r = centered(work, size, scale);
        let _ =
            SetWindowPos(hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
    }
}

pub(super) unsafe fn initial_layout(hwnd: HWND, scale: f32, prefs: &Value) -> bool {
    let data: Value = layout_path()
        .filter(|_| prefs["rememberSize"] != false)
        .and_then(|path| std::fs::read(path).ok())
        .filter(|bytes| bytes.len() < 512)
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    center(hwnd, scale, dimensions(&data));
    data["maximized"] == true
}

unsafe fn placement(hwnd: HWND) -> Option<WINDOWPLACEMENT> {
    let mut p = WINDOWPLACEMENT { length: size_u32::<WINDOWPLACEMENT>(), ..Default::default() };
    GetWindowPlacement(hwnd, &raw mut p).ok().map(|()| p)
}

impl App {
    // Keep the resize frame and system menu. Older runtimes keep the native caption.
    pub(super) unsafe fn install_caption(&mut self) {
        if !self.view.as_ref().is_some_and(|v| v.custom_frame) {
            return;
        }
        let style = GetWindowLongPtrW(self.hwnd, GWL_STYLE);
        let mask = isize::try_from(super::WS_CAPTION.0).unwrap();
        if style & mask != 0 {
            SetWindowLongPtrW(self.hwnd, GWL_STYLE, style & !mask);
            let flags = SWP_FRAMECHANGED | SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOMOVE | SWP_NOSIZE;
            if SetWindowPos(self.hwnd, None, 0, 0, 0, 0, flags).is_err()
                || GetWindowLongPtrW(self.hwnd, GWL_STYLE) & mask != 0
            {
                SetWindowLongPtrW(self.hwnd, GWL_STYLE, style);
                let _ = SetWindowPos(self.hwnd, None, 0, 0, 0, 0, flags);
                if let Some(view) = &mut self.view {
                    view.custom_frame = false;
                }
            }
        }
    }
    pub(super) unsafe fn frame_color(&self, color: super::Rgb) {
        use windows::Win32::Graphics::Dwm::{
            DwmSetWindowAttribute, DWMWA_CAPTION_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE,
        };
        let dark = u32::from(color.r < 128);
        let tint = color.colorref();
        for (key, value) in [(DWMWA_USE_IMMERSIVE_DARK_MODE, dark), (DWMWA_CAPTION_COLOR, tint)] {
            let _ = DwmSetWindowAttribute(self.hwnd, key, (&raw const value).cast(), size_u32::<u32>());
        }
    }
    pub(super) unsafe fn sync_caption(&self) {
        self.send_ui(&json!({"frame":self.view.as_ref().is_some_and(|v|v.custom_frame),"maximized":IsZoomed(self.hwnd).as_bool()}));
    }
    pub(super) unsafe fn caption_action(&self, key: &str) {
        if !self.view.as_ref().is_some_and(|v| v.custom_frame) {
            return;
        }
        let command = match key {
            "minimize" => super::SC_MINIMIZE,
            "maximize" if IsZoomed(self.hwnd).as_bool() => SC_RESTORE,
            "maximize" => super::SC_MAXIMIZE,
            "close" => {
                let _ = super::PostMessageW(Some(self.hwnd), super::WM_CLOSE, super::WPARAM(0), LPARAM(0));
                return;
            }
            _ => return,
        };
        let _ = super::PostMessageW(Some(self.hwnd), super::WM_SYSCOMMAND, super::WPARAM(command as usize), LPARAM(0));
    }
    pub(super) fn is_mini(&self) -> bool {
        self.view.as_ref().is_some_and(|v| v.saved.is_some())
    }

    pub(super) unsafe fn limit_size(&self, lp: LPARAM) {
        let info = &mut *(lp.0 as *mut MINMAXINFO);
        let min = if self.is_mini() {
            (370, 240)
        } else if self.view.is_none() {
            (476, 611)
        } else {
            MIN
        };
        info.ptMinTrackSize.x = scale_px(min.0, self.scale);
        info.ptMinTrackSize.y = scale_px(min.1, self.scale);
    }

    pub(super) unsafe fn reset_window(&self) {
        let _ = ShowWindow(self.hwnd, SW_RESTORE);
        center(self.hwnd, self.scale, DEFAULT);
    }

    pub(super) unsafe fn save_window(&self) {
        let Some(view) = &self.view else { return };
        if self.prefs["rememberSize"] == false || self.start_maximized {
            return;
        }
        let Some(p) = view.saved.or_else(|| placement(self.hwnd)) else { return };
        let r = p.rcNormalPosition;
        let maximized = p.showCmd == SW_SHOWMAXIMIZED.0.cast_unsigned() || p.flags.contains(WPF_RESTORETOMAXIMIZED);
        let (width, height) =
            (scale_px(r.right - r.left, 1.0 / self.scale), scale_px(r.bottom - r.top, 1.0 / self.scale));
        let Some(path) = layout_path() else { return };
        let Some(dir) = path.parent() else { return };
        if width > 0 && height > 0 && std::fs::create_dir_all(dir).is_ok() {
            let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
            if std::fs::write(&tmp, json!({"width":width,"height":height,"maximized":maximized}).to_string()).is_ok() {
                let _ = std::fs::rename(tmp, path);
            }
        }
    }

    pub(super) unsafe fn mini(&mut self, enable: bool) {
        if self.is_mini() == enable || self.view.is_none() {
            return;
        }
        if enable {
            let (Some(p), Some(work)) = (placement(self.hwnd), work_area(self.hwnd)) else { return };
            self.view.as_mut().unwrap().saved = Some(p);
            self.send_ui(&json!({"mini":true}));
            if p.showCmd == SW_SHOWMAXIMIZED.0.cast_unsigned() {
                let _ = ShowWindow(self.hwnd, SW_RESTORE);
            }
            let w = scale_px(PANEL.0, self.scale);
            let h = scale_px(PANEL.1, self.scale);
            let _ = SetWindowPos(
                self.hwnd,
                Some(HWND_TOPMOST),
                (work.right - w - 20).max(work.left),
                (work.bottom - h - 20).max(work.top),
                w,
                h,
                SWP_NOACTIVATE,
            );
        } else if let Some(mut p) = self.view.as_mut().and_then(|v| v.saved.take()) {
            self.send_ui(&json!({"mini":false}));
            // A lost session must not bring a hidden dashboard to the foreground.
            if !IsWindowVisible(self.hwnd).as_bool() {
                self.start_maximized = p.showCmd == SW_SHOWMAXIMIZED.0.cast_unsigned();
                p.showCmd = SW_HIDE.0.cast_unsigned();
            }
            let _ = SetWindowPos(self.hwnd, Some(HWND_NOTOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            let _ = SetWindowPlacement(self.hwnd, &raw const p);
        }
    }

    pub(super) unsafe fn show(&mut self) {
        let how = if std::mem::take(&mut self.start_maximized) {
            SW_SHOWMAXIMIZED
        } else if IsIconic(self.hwnd).as_bool() {
            SW_RESTORE
        } else {
            SW_SHOW
        };
        let _ = ShowWindow(self.hwnd, how);
        if let Some(v) = &self.view {
            v.visible(true);
        }
        self.bring_to_front();
        self.refresh_sensors();
        if self.ctl.live() || self.view.is_some() {
            SetTimer(Some(self.hwnd), TIMER_SENSORS, SENSOR_PERIOD_MS, None);
        }
    }

    pub(super) unsafe fn hide(&mut self) {
        if !self.tray_state.ready {
            self.add_tray();
        }
        if !self.tray_state.ready {
            self.send_ui(&json!({"error":"tray"}));
            return;
        }
        if let Some(v) = &self.view {
            v.visible(false);
        }
        self.pause_monitor();
        let _ = KillTimer(Some(self.hwnd), TIMER_SENSORS);
        let _ = ShowWindow(self.hwnd, SW_HIDE);
        if !self.tray_state.hint_shown {
            self.tray_state.hint_shown = true;
            self.notify_if_hidden(if self.prefs["lang"] == "fa" {
                "برنامه در پس‌زمینه فعال است. برای خروج روی آیکون کنار ساعت راست‌کلیک کنید."
            } else {
                "Running in the background. Click the tray icon to reopen or right-click to exit."
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn geometry_fits_secondary_display_and_high_dpi() {
        let work = RECT { left: -1280, top: 0, right: 0, bottom: 720 };
        let r = centered(work, DEFAULT, 1.5);
        assert_eq!((r.left, r.top, r.right, r.bottom), (-1268, 12, -12, 708));
    }
    #[test]
    fn window_settings_are_bounded() {
        assert_eq!(dimensions(&json!({"width":1,"height":3})), MIN);
        assert_eq!(dimensions(&json!({"width":-7,"height":9_999_999})), DEFAULT);
        assert_eq!(dimensions(&Value::Null), DEFAULT);
        assert_eq!(dimensions(&json!({"width":820,"height":600})), (820, 600));
    }
}
