use super::{wide, App, MessageBoxW, IDYES, MB_DEFBUTTON2, TITLE};
use crate::conflicts::active_tools;
use windows::Win32::UI::WindowsAndMessaging::{MB_ICONWARNING, MB_YESNO};
impl App {
    /// A filename match can be a false positive. Never stop a process or alter a service.
    pub(super) unsafe fn confirm_exclusive_control(&self) -> bool {
        let fa = self.prefs["lang"] == "fa";
        let warning = match active_tools() {
            Ok(names) if names.is_empty() => return true,
            Ok(names) => {
                let tools = names.join(", ");
                if fa {
                    format!("احتمال تداخل با {tools} وجود دارد. دو برنامه ممکن است هم‌زمان سرعت فن‌ها را تغییر دهند.")
                } else {
                    format!("{tools} may also control the fans. Two utilities can overwrite each other’s settings.")
                }
            }
            Err(_) if fa => "بررسی ابزارهای کنترل فن ممکن نشد.".into(),
            Err(_) => "Could not check for competing fan utilities.".into(),
        };
        let question = if fa {
            "ابتدا برنامه‌های دیگر کنترل فن را ببندید. با این حال ادامه می‌دهید؟"
        } else {
            "Close other fan utilities first. Continue anyway?"
        };
        MessageBoxW(
            Some(self.hwnd),
            &wide(&format!("{warning}\n\n{question}")),
            &wide(TITLE),
            MB_ICONWARNING | MB_YESNO | MB_DEFBUTTON2,
        ) == IDYES
    }
}
