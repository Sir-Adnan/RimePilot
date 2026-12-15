//! Derive a page and its exact set of available actions from the same snapshot.
use crate::Entry;
use rimepilot_hardware::{fan_curve::FanCurve, protocol::Rgb};
use serde_json::{json, Value};
use slint::{ModelRc, SharedString};

#[derive(Clone, Debug, PartialEq)]
pub enum Intent {
    Send(&'static str, Value),
    Field(&'static str, Value),
    Language,
    Motion,
    Range,
    Reset,
    Login,
    Predator,
    Update,
    Remember,
    CloseTray,
    MinimizeTray,
    AddGame,
    DeleteGame(usize),
}

impl Intent {
    pub fn resolve(self, text: &str) -> Option<Self> {
        let Self::Field(key, index) = self else { return Some(self) };
        let text = text.trim();
        let arg = match key {
            "curve" => json!([index, FanCurve::parse(text)?.to_string()]),
            "pct" => json!([index, text.parse::<u8>().ok().filter(|n| *n <= 100)?]),
            "speed" => json!(text.parse::<u8>().ok().filter(|n| (1..=9).contains(n))?),
            "palette" => {
                let codes: Vec<_> = text
                    .split_whitespace()
                    .map(|s| Rgb::parse_hex(s).map(|color| color.to_hex()))
                    .collect::<Option<_>>()?;
                if codes.len() != 4 {
                    return None;
                }
                json!(codes)
            }
            "zone" => json!([index, Rgb::parse_hex(text)?.to_hex()]),
            "color" => json!(Rgb::parse_hex(text)?.to_hex()),
            _ => return None,
        };
        Some(Self::Send(key, arg))
    }
}

#[derive(Default)]
pub struct Page {
    pub entries: Vec<Entry>,
    pub actions: Vec<Vec<Intent>>,
}
impl Page {
    fn row(&mut self, title: &str, detail: &str, value: &str, active: bool) {
        self.entries.push(Entry {
            title: title.into(),
            detail: detail.into(),
            value: value.into(),
            enabled: active,
            selected: -1,
            ..Default::default()
        });
        self.actions.push(vec![]);
    }
    fn options(&mut self, title: &str, detail: &str, choices: &[&str], selected: i32, actions: Vec<Intent>) {
        assert_eq!(choices.len(), actions.len());
        self.row(title, detail, "", true);
        let last = self.entries.last_mut().unwrap();
        last.options = ModelRc::from(choices.iter().map(|s| SharedString::from(*s)).collect::<Vec<_>>().as_slice());
        last.selected = selected;
        *self.actions.last_mut().unwrap() = actions;
    }
    fn field(&mut self, title: &str, detail: &str, button: &str, value: &str, intent: Intent) {
        let color = matches!(intent, Intent::Field("zone" | "color" | "palette", _));
        self.options(title, detail, &[button], -1, vec![intent]);
        let row = self.entries.last_mut().unwrap();
        row.editable = true;
        row.field = value.into();
        row.tinted = color;
    }
    fn select(
        &mut self,
        key: &'static str,
        title: &str,
        detail: &str,
        choices: &[&str],
        values: &[Value],
        current: &Value,
    ) {
        let selected = values.iter().position(|v| v == current).map_or(-1, |n| n as i32);
        self.options(title, detail, choices, selected, values.iter().map(|n| Intent::Send(key, n.clone())).collect())
    }
}

pub struct View<'a> {
    pub fa: bool,
    pub caps: &'a Value,
    pub state: &'a Value,
    pub live: bool,
    pub motion: i32,
    pub long: bool,
    pub close_tray: bool,
    pub minimize_tray: bool,
    pub remember: bool,
    pub login: i32,
    pub predator: i32,
    pub update: &'a crate::updates::State,
    pub games: &'a [(String, String)],
}
pub use crate::control::{supported, PROFILES};

pub fn current(state: &Value) -> &str {
    match state["mode"].as_str().unwrap_or_default() {
        "manual" if state["fan"][0] == "auto" && state["fan"][1] == "auto" => "auto",
        mode => mode,
    }
}

impl View<'_> {
    pub fn page(&self, page: i32) -> Page {
        let mut p = Page::default();
        let t = |en, fa| if self.fa { fa } else { en };
        let c = self.caps;
        let s = self.state;
        let on = t("On", "روشن");
        let off = t("Off", "خاموش");
        let apply = t("Apply", "اعمال");
        let balanced = t("Balanced", "متعادل");
        let eco = t("Eco", "اقتصادی");
        let turbo = t("Turbo", "توربو");
        let status = |p: &mut Page, title: &str, cap: &Value| {
            let value = match cap {
                Value::Bool(true) => t("Detected", "شناسایی شد"),
                Value::Bool(false) => t("Unavailable", "در دسترس نیست"),
                _ => t("Unverified", "تأیید نشده"),
            };
            p.row(title, "", value, cap == true);
        };
        let toggle = |p: &mut Page, key: &'static str, title: &str| {
            if self.live && c[key] == true {
                p.select(key, title, "", &[off, on], &[json!(false), json!(true)], &s[key]);
            } else {
                status(p, title, &c[key]);
            }
        };
        match page {
            0 if self.live => {
                for mode in PROFILES {
                    let enabled = supported(c, mode);
                    p.row(mode, "", "", enabled);
                    if enabled {
                        p.actions.last_mut().unwrap().push(Intent::Send("mode", json!(mode)));
                    }
                }
            }
            1 => {
                for (i, title) in [t("CPU fan", "فن پردازنده"), t("GPU fans", "فن‌های گرافیک")].iter().enumerate()
                {
                    if !self.live || c["fans"][i] != true {
                        status(&mut p, title, &c["fans"][i]);
                        continue;
                    }
                    let active = if s["mode"] == "manual" { &s["fan"][i] } else { &Value::Null };
                    let opts = ["auto", "max", "custom"];
                    let selected = opts.iter().position(|name| active == *name).map_or(-1, |v| v as i32);
                    let detail = if s["mode"] == "manual" {
                        ""
                    } else {
                        t(
                            "Selecting a fan mode exits the performance profile.",
                            "انتخاب حالت فن، پروفایل عملکرد را غیرفعال می‌کند.",
                        )
                    };
                    p.options(
                        title,
                        detail,
                        &[t("Auto", "خودکار"), t("Max", "حداکثر"), t("Custom", "دستی")],
                        selected,
                        opts.map(|v| Intent::Send("fan", json!([i, v]))).to_vec(),
                    );
                    if active == "custom" {
                        p.field(
                            t("Fan duty", "توان فن"),
                            "0 – 100 %",
                            apply,
                            &s["pct"][i].to_string(),
                            Intent::Field("pct", json!(i)),
                        );
                    }
                }
                if self.live && c["balanced"] == true {
                    p.select(
                        "smart",
                        t("Smart Cooling", "خنک‌سازی هوشمند"),
                        t(
                            "Faster response to heat spikes in Balanced and Eco · This session",
                            "واکنش سریع‌تر به افزایش دما در متعادل و اقتصادی · این نشست",
                        ),
                        &[off, on],
                        &[json!(false), json!(true)],
                        &s["smart"],
                    );
                } else {
                    p.row(
                        t("Smart Cooling", "خنک‌سازی هوشمند"),
                        t("Available in Balanced and Eco", "در حالت متعادل و اقتصادی"),
                        t("Control required", "نیازمند کنترل"),
                        false,
                    );
                }
                toggle(&mut p, "boost", "CoolBoost");
                if self.live && c["slots"].as_u64().unwrap_or(0) > 0 {
                    for (key, name) in [("balanced", balanced), ("eco", eco)] {
                        let points = s[key]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .map(|n| format!("{}:{}", n[0], n[1]))
                            .collect::<Vec<_>>()
                            .join(",");
                        p.field(
                            &format!("{}  ·  {name}", t("Fan curve", "منحنی فن")),
                            t(
                                "°C:duty %   ·   40–95 °C, finish at 100%",
                                "دما و درصد فن  ·  ۴۰ تا ۹۵ درجه، پایان در ۱۰۰٪",
                            ),
                            apply,
                            &points,
                            Intent::Field("curve", json!(key)),
                        );
                        p.entries.last_mut().unwrap().curve =
                            if key == "balanced" { FanCurve::balanced_default() } else { FanCurve::eco_default() }
                                .to_string()
                                .into();
                    }
                } else {
                    p.row(
                        t("Balanced · Curve preview", "متعادل · پیش‌نمایش منحنی"),
                        t(
                            "Drag a point or use arrow keys. Preview only.",
                            "نقاط را بکشید یا از کلیدهای جهت استفاده کنید. فقط پیش‌نمایش است.",
                        ),
                        "",
                        false,
                    );
                    let example = p.entries.last_mut().unwrap();
                    example.curve = FanCurve::balanced_default().to_string().into();
                    example.field = example.curve.clone();
                    p.entries.rotate_right(1);
                    p.actions.rotate_right(1);
                }
                if s["fallback"] == true {
                    p.row(t("Sensor fallback", "قطع حسگر"), "", "Auto", true);
                }
            }
            2 => {
                let names = [t("Auto", "خودکار"), eco, balanced, turbo, t("Manual", "دستی")];
                let keys = ["auto", "eco", "balanced", "turbo", "manual"];
                if self.live {
                    let modes: Vec<_> = keys.iter().enumerate().filter(|(_, key)| supported(c, key)).collect();
                    p.select(
                        "mode",
                        t("Power profile", "حالت عملکرد"),
                        t("Turbo requires AC power and adequate charge.", "توربو به اتصال برق و شارژ کافی نیاز دارد."),
                        &modes.iter().map(|(i, _)| names[*i]).collect::<Vec<_>>(),
                        &modes.iter().map(|(_, k)| json!(k)).collect::<Vec<_>>(),
                        &json!(current(s)),
                    );
                } else {
                    p.row(
                        t("Power profiles", "حالت‌های عملکرد"),
                        t("Auto   /   Eco   /   Balanced   /   Turbo", "خودکار   /   اقتصادی   /   متعادل   /   توربو"),
                        t("Control required", "نیازمند کنترل"),
                        false,
                    );
                }
                let oc = t("GPU overclock", "اورکلاک گرافیک");
                if self.live && c["oc"] == true {
                    p.select(
                        "oc",
                        oc,
                        t("Turbo also enables the Turbo profile.", "توربو، پروفایل توربو را هم فعال می‌کند."),
                        &[t("Normal", "عادی"), t("Faster", "سریع‌تر"), turbo],
                        &[json!(0), json!(1), json!(2)],
                        &s["oc"],
                    );
                } else {
                    status(&mut p, oc, &c["oc"]);
                }
                let mux = t("GPU mode", "حالت گرافیک");
                if self.live && c["mux"] == true {
                    p.select(
                        "mux",
                        mux,
                        t("Restart manually to apply.", "پس از راه‌اندازی مجدد اعمال می‌شود."),
                        &[t("Hybrid", "ترکیبی"), t("Discrete", "مجزا")],
                        &[json!(1), json!(2)],
                        &s["mux"],
                    );
                } else {
                    status(&mut p, mux, &c["mux"]);
                }
                toggle(&mut p, "lcd", t("LCD overdrive", "پاسخ سریع نمایشگر"));
                if self.live {
                    let cap = s["cap"].as_u64().unwrap_or(0);
                    p.row(
                        t("Eco GPU limit", "سقف فرکانس اقتصادی"),
                        "",
                        &if cap > 0 { format!("{cap} MHz") } else { off.to_owned() },
                        true,
                    );
                    if self.games.len() < 32 && ["balanced", "eco", "turbo"].contains(&s["mode"].as_str().unwrap_or(""))
                    {
                        p.field(
                            t("Save game profile", "ذخیرهٔ پروفایل بازی"),
                            t(
                                "Game name · saves the active profile for manual selection",
                                "نام بازی · ذخیرهٔ حالت فعال برای انتخاب دستی",
                            ),
                            t("Save", "ذخیره"),
                            "",
                            Intent::AddGame,
                        );
                    }
                    for (i, (name, mode)) in self.games.iter().enumerate() {
                        if c[mode] == true {
                            p.options(
                                name,
                                "",
                                &[mode, t("Delete", "حذف")],
                                -1,
                                vec![Intent::Send("mode", json!(mode)), Intent::DeleteGame(i)],
                            );
                        }
                    }
                }
            }
            3 => {
                let effect = t("Effect", "افکت");
                if self.live && c["effects"] == true {
                    let n = s["effect"].as_u64();
                    p.select(
                        "effect",
                        effect,
                        "",
                        &[
                            t("Static", "ثابت"),
                            t("Breath", "تنفس"),
                            t("Neon", "نئون"),
                            t("Wave", "موج"),
                            t("Shift", "تغییر"),
                            t("Zoom", "زوم"),
                        ],
                        &[0, 1, 2, 3, 4, 5].map(|i| json!(i)),
                        &s["effect"],
                    );
                    p.select(
                        "brightness",
                        t("Brightness", "روشنایی"),
                        "",
                        &["0%", "25%", "50%", "75%", "100%"],
                        &[0, 25, 50, 75, 100].map(|i| json!(i)),
                        &s["brightness"],
                    );
                    if n != Some(0) {
                        p.field(
                            t("Speed", "سرعت"),
                            "1 – 9",
                            apply,
                            &s["speed"].to_string(),
                            Intent::Field("speed", Value::Null),
                        );
                    }
                    if matches!(n, Some(3 | 5)) {
                        p.select(
                            "direction",
                            t("Direction", "جهت"),
                            "",
                            &[t("Right to left", "راست به چپ"), t("Left to right", "چپ به راست")],
                            &[json!(1), json!(2)],
                            &s["direction"],
                        );
                    }
                    if matches!(n, Some(1 | 2 | 5)) {
                        p.field(
                            t("Effect color", "رنگ افکت"),
                            "#RRGGBB",
                            apply,
                            s["color"].as_str().unwrap_or_default(),
                            Intent::Field("color", Value::Null),
                        );
                    }
                } else {
                    status(&mut p, effect, &c["effects"]);
                }
                if self.live
                    && c["effects"] == true
                    && s["effect"] == 0
                    && c["zones"].as_u64().is_some_and(|mask| mask & 15 != 0)
                {
                    p.field("RGB Studio", "", apply, "", Intent::Field("palette", Value::Null));
                }
                if !self.live || s["effect"] == 0 || c["effects"] != true {
                    for i in 0..4 {
                        let zone = format!("{} {}", t("Keyboard zone", "ناحیهٔ صفحه‌کلید"), i + 1);
                        let cap = c["zones"].as_u64().map(|bits| bits & (1 << i) != 0);
                        if self.live && cap == Some(true) {
                            p.field(
                                &zone,
                                "#RRGGBB",
                                apply,
                                s["zones"][i].as_str().unwrap_or_default(),
                                Intent::Field("zone", json!(i)),
                            );
                        } else {
                            status(&mut p, &zone, &json!(cap));
                        }
                    }
                }
            }
            4 => {
                for (key, title) in [
                    ("win", t("Windows key", "کلید ویندوز")),
                    ("boot", t("Boot animation and sound", "صدا و تصویر راه‌اندازی")),
                    ("watch", t("Watch Turbo button", "پیگیری کلید توربو")),
                ] {
                    toggle(&mut p, key, title);
                }
                for (key, title, options, values) in [
                    ("timeout", t("Backlight timeout", "خاموشی نور"), [off, "30 s", "60 s", "120 s"], [0, 30, 60, 120]),
                    (
                        "usb",
                        t("USB charging when off", "شارژ USB در خاموشی"),
                        [off, "10%", "20%", "30%"],
                        [0, 10, 20, 30],
                    ),
                ] {
                    if self.live && c[key] == true {
                        p.select(key, title, "", &options, &values.map(|n| json!(n)), &s[key]);
                    } else {
                        status(&mut p, title, &c[key]);
                    }
                }
            }
            5 => {
                p.options(
                    t("Motion", "جلوه‌های حرکتی"),
                    t("Full effects, short transitions or no motion", "جلوه‌های کامل، حرکت کوتاه یا بدون حرکت"),
                    &[t("Smooth", "روان"), t("Standard", "استاندارد"), t("Lite", "سبک")],
                    self.motion,
                    vec![Intent::Motion; 3],
                );
                p.options(t("Language", "زبان"), "", &["English", "فارسی"], self.fa as i32, vec![Intent::Language; 2]);
                p.options(
                    t("Chart history", "بازهٔ نمودار"),
                    "",
                    &["1 min", "5 min"],
                    self.long as i32,
                    vec![Intent::Range; 2],
                );
                p.options(
                    t("Close to tray", "بستن در کنار ساعت"),
                    t("Keep active control when closing the window", "با بستن پنجره، کنترل فعال بماند"),
                    &[off, on],
                    self.close_tray as i32,
                    vec![Intent::CloseTray; 2],
                );
                p.options(
                    t("Minimize to tray", "کمینه‌سازی در کنار ساعت"),
                    t("Free dashboard memory when tracking is off", "آزادسازی حافظه در صورت خاموش بودن پایش بازی"),
                    &[off, on],
                    self.minimize_tray as i32,
                    vec![Intent::MinimizeTray; 2],
                );
                p.options(
                    t("Remember window", "حفظ پنجره"),
                    t("Restore size, position and maximized state", "بازیابی اندازه، مکان و وضعیت بزرگ‌نمایی"),
                    &[off, on],
                    self.remember as i32,
                    vec![Intent::Remember; 2],
                );
                p.options(
                    t("Window size", "اندازهٔ پنجره"),
                    t("Center the dashboard on this display", "قرار دادن داشبورد در مرکز نمایشگر"),
                    &[t("Reset", "بازنشانی")],
                    -1,
                    vec![Intent::Reset],
                );
                if self.predator >= 0 {
                    p.options(
                        t("PredatorSense key", "کلید PredatorSense"),
                        t("Show or hide while running · PT515-51", "نمایش یا پنهان‌سازی هنگام اجرا · PT515-51"),
                        &[off, on],
                        self.predator,
                        vec![Intent::Predator; 2],
                    );
                }
                let title = t("Start at sign-in", "اجرا هنگام ورود به ویندوز");
                if self.login >= 0 {
                    p.options(
                        title,
                        match self.login {
                            4 => t("Last preset on AC · Control access", "آخرین حالت با شارژر · مدیریت دسترسی"),
                            2 => t("Auto on AC · Control access", "خودکار با شارژر · مدیریت دسترسی"),
                            3 => t("Auto on AC and battery · Control access", "خودکار با برق و باتری · مدیریت دسترسی"),
                            _ => t("Tray only · Current Windows user", "فقط کنار ساعت · حساب فعلی ویندوز"),
                        },
                        &[off, on],
                        self.login.min(1),
                        vec![Intent::Login; 2],
                    );
                } else {
                    p.row(
                        title,
                        t(
                            "Open normally and check for other installations",
                            "برنامه را عادی باز کنید و نصب‌های دیگر را بررسی کنید",
                        ),
                        t("Unavailable", "غیرفعال"),
                        false,
                    );
                }
                if self.update.enabled() {
                    let (detail, button) = self.update.labels(self.fa);
                    let title = format!("RimePilot  {}", env!("CARGO_PKG_VERSION"));
                    if let Some(label) = button {
                        p.options(&title, &detail, &[label], -1, vec![Intent::Update]);
                    } else {
                        p.row(&title, &detail, "", false);
                    }
                }
            }
            _ => {}
        }
        p
    }
}
