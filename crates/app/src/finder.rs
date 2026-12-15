//! Local navigation only. No shell, device requests or global keyboard hook.
use crate::CommandItem;
use slint::{ModelRc, SharedString};

const ITEMS: &[(&str, &str, &str, &str)] = &[
    ("overview", "Overview", "نمای کلی", "dashboard home خانه"),
    ("analysis", "Live analysis", "تحلیل زنده", "charts zoom cpu ram memory نمودار مصرف حافظه"),
    ("heat", "Temperature history", "تاریخچهٔ دما", "thermal gpu cpu نمودار"),
    ("cooling", "Cooling", "خنک‌کننده", "fan rpm curve فن منحنی"),
    (
        "performance",
        "Performance · AutoPilot",
        "عملکرد و اتوپایلوت",
        "smart profiles rules games automation thermal guard خودکار قانون بازی دما پروفایل هوشمند",
    ),
    ("overlay", "Game monitor", "پایش بازی", "overlay fps frame time فریم"),
    ("lighting", "Keyboard lighting", "نورپردازی صفحه‌کلید", "rgb studio رنگ کیبورد"),
    (
        "system",
        "Device compatibility",
        "سازگاری دستگاه",
        "system device report driver Acer ASUS ROG TUF Nitro Predator Helios سیستم گزارش مدل درایور ایسر ایسوس",
    ),
    ("battery", "Smart Battery Care", "مراقبت از باتری", "health charge wear power reminder سلامت شارژ ظرفیت یادآور"),
    ("settings", "Settings", "تنظیمات", "appearance preferences startup ظاهر"),
    ("themes", "Theme Studio", "طراحی تم", "colors font رنگ فونت"),
    ("layout", "Dashboard layout", "چیدمان داشبورد", "widgets customize کارت"),
    ("gallery", "Gallery & Mica", "گالری و میکا", "themes presets تم"),
    ("quick", "Quick panel", "پنل سریع", "mini compact کوچک"),
    ("guide", "Quick start", "راهنمای شروع", "help welcome راهنما"),
    ("about", "About RimePilot", "دربارهٔ رایم‌پایلوت", "licenses slint مجوز"),
];

fn normalize(s: &str) -> String {
    s.to_lowercase().replace('ي', "ی").replace('ك', "ک").replace('\u{200c}', "")
}

pub fn search(query: SharedString, fa: bool) -> ModelRc<CommandItem> {
    let query = normalize(query.trim());
    let mut rows = Vec::new();
    for &(id, en, ir, tags) in ITEMS {
        let terms = normalize(&format!("{en} {ir} {tags}"));
        if query.split_whitespace().all(|term| terms.contains(term)) {
            rows.push(CommandItem { action: id.into(), title: if fa { ir } else { en }.into() });
        }
    }
    ModelRc::from(rows.as_slice())
}

#[test]
fn search_in_either_language_prefers_only_matching_actions() {
    use slint::Model;
    for (q, id) in [
        ("gPu TEMP", "heat"),
        ("خنككننده", "cooling"),
        ("FPS", "overlay"),
        ("autopilot", "performance"),
        ("اتوپایلوت", "performance"),
        ("نورپردازي", "lighting"),
        ("battery health", "battery"),
        ("شارژ", "battery"),
        ("ASUS driver", "system"),
        ("مدل ایسر", "system"),
    ] {
        let matches = search(q.into(), false);
        assert_eq!(matches.row_count(), 1);
        assert_eq!(matches.row_data(0).unwrap().action, id);
    }
    assert_eq!(search("  ".into(), true).row_count(), ITEMS.len());
    assert_eq!(search("cmd.exe".into(), false).row_count(), 0);
}
