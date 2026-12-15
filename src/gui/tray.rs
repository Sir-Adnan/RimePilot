//! Native notification icon and context menu shared by all window modes.
use super::{
    size_u32, wide, App, AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, SetForegroundWindow, TrackPopupMenu,
    IDM_BALANCED, IDM_ECO, IDM_EXIT, IDM_HIDE, IDM_MINI, IDM_SHOW, IDM_TURBO, IDM_TURBO_BUTTON, MF_CHECKED,
    MF_SEPARATOR, MF_STRING, MF_UNCHECKED, POINT, TITLE, TPM_RIGHTBUTTON, WM_APP_TRAY,
};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_NONE, NIIF_NOSOUND, NIM_ADD, NOTIFYICONDATAW,
    NOTIFY_ICON_MESSAGE,
};

#[derive(Default)]
pub(super) struct TrayState {
    pub ready: bool,
    pub hint_shown: bool,
}
impl App {
    pub(super) unsafe fn tray_click(&mut self, event: u32) {
        match event {
            super::WM_LBUTTONUP | super::WM_LBUTTONDBLCLK => self.show(),
            super::WM_RBUTTONUP | super::WM_CONTEXTMENU => self.tray_menu(),
            _ => {}
        }
    }
    pub(super) unsafe fn restore_tray(&mut self) {
        self.add_tray();
        if !self.tray_state.ready && !super::IsWindowVisible(self.hwnd).as_bool() {
            self.show();
        }
    }
    pub(super) unsafe fn add_tray(&mut self) {
        self.tray_state.ready = self.tray(NIM_ADD, None);
    }
    fn tray_label(&self) -> String {
        let fa = self.prefs["lang"] == "fa";
        let status = match self.ctl.state["mode"].as_str() {
            Some("turbo") => ("Turbo", "توربو"),
            Some("eco") => ("Eco", "اقتصادی"),
            Some("balanced") => ("Balanced", "متعادل"),
            Some(_) => ("Manual", "دستی"),
            None if self.access == super::Access::Inspection => ("Read only", "فقط خواندنی"),
            None => ("Controls locked", "کنترل قفل است"),
        };
        format!("{TITLE} · {}", if fa { status.1 } else { status.0 })
    }
    /// Add, update or remove the tray icon (`msg`), optionally with a balloon message.
    pub(super) unsafe fn tray(&self, msg: NOTIFY_ICON_MESSAGE, balloon: Option<&str>) -> bool {
        let mut nid = NOTIFYICONDATAW {
            cbSize: size_u32::<NOTIFYICONDATAW>(),
            hWnd: self.hwnd,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: WM_APP_TRAY,
            hIcon: self.icon_small,
            ..Default::default()
        };
        let tip: Vec<u16> = self.tray_label().encode_utf16().collect();
        nid.szTip[..tip.len()].copy_from_slice(&tip);
        if let Some(text) = balloon {
            nid.uFlags |= NIF_INFO;
            // szInfo holds 256 units including the terminating zero.
            let info: Vec<u16> = text.encode_utf16().take(255).collect();
            nid.szInfo[..info.len()].copy_from_slice(&info);
            nid.szInfoTitle[..tip.len()].copy_from_slice(&tip);
            nid.dwInfoFlags = NIIF_NONE | NIIF_NOSOUND;
        }
        Shell_NotifyIconW(msg, &raw const nid).as_bool()
    }

    /// Right-click menu of the tray icon; the choice arrives as `WM_COMMAND` with an IDM_* id.
    pub(super) unsafe fn tray_menu(&mut self) {
        let Ok(menu) = CreatePopupMenu() else { return };
        let check = |on: bool| if on { MF_CHECKED } else { MF_UNCHECKED };
        let s = &self.ctl.settings;
        let lang = |en: &str, fa: &str| wide(if self.prefs["lang"] == "fa" { fa } else { en });
        let _ = AppendMenuW(menu, MF_STRING, IDM_SHOW, &lang("Open dashboard", "نمایش داشبورد"));
        if super::IsWindowVisible(self.hwnd).as_bool() {
            let _ = AppendMenuW(menu, MF_STRING, IDM_HIDE, &lang("Hide to tray", "انتقال به کنار ساعت"));
        }
        if self.ctl.live() {
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            if self.view.is_some() {
                let _ = AppendMenuW(menu, MF_STRING, IDM_MINI, &lang("Quick panel", "پنل سریع"));
            }
            let _ = AppendMenuW(menu, MF_STRING | check(s.turbo), IDM_TURBO, &lang("Turbo", "توربو"));
            let _ = AppendMenuW(menu, MF_STRING | check(s.balanced), IDM_BALANCED, &lang("Balanced", "متعادل"));
            let _ = AppendMenuW(menu, MF_STRING | check(s.eco), IDM_ECO, &lang("Eco", "اقتصادی"));
            if self.ctl.caps.turbo_flag {
                let _ = AppendMenuW(
                    menu,
                    MF_STRING | check(s.turbo_button),
                    IDM_TURBO_BUTTON,
                    &lang("Watch Turbo button", "پیگیری کلید توربو"),
                );
            }
        }
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        let _ = AppendMenuW(menu, MF_STRING, IDM_EXIT, &lang("Exit", "خروج"));
        let mut pt = POINT::default();
        let _ = GetCursorPos(&raw mut pt);
        // Required so the menu closes when clicking elsewhere.
        let _ = SetForegroundWindow(self.hwnd);
        let _ = TrackPopupMenu(menu, TPM_RIGHTBUTTON, pt.x, pt.y, None, self.hwnd, None);
        let _ = DestroyMenu(menu);
    }
}
