use super::{App, PostMessageW, HWND, LPARAM, WM_APP_MONITOR, WPARAM};

#[must_use]
pub fn inspect() -> i32 {
    super::run(super::StartMode::Inspect)
}

impl App {
    pub(super) unsafe fn poll_monitor(&mut self) -> Option<serde_json::Value> {
        let raw = self.hwnd.0 as isize;
        self.monitor.poll(self.device.provider, move || {
            PostMessageW(Some(HWND(raw as *mut _)), WM_APP_MONITOR, WPARAM(0), LPARAM(0)).is_ok()
        })
    }
    pub(super) unsafe fn monitor_reply(&mut self) {
        let packet = self.monitor.receive();
        if self.can_monitor() {
            if let Some(packet) = packet {
                self.send_ui(&packet);
            }
        }
    }
    pub(super) unsafe fn can_monitor(&self) -> bool {
        self.client.is_none()
            && !self.ctl.live()
            && self.view.as_ref().is_some_and(|v| v.ready)
            && super::IsWindowVisible(self.hwnd).as_bool()
            && !super::IsIconic(self.hwnd).as_bool()
    }
}
