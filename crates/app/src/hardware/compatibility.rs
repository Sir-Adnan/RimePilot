//! Read-only facts. Nothing here participates in selecting a hardware session.
use super::{Dashboard, Device, Provider, Value};
use crate::{DeviceSummary, Feature};
use slint::ModelRc;
fn features(c: &Value, acer: bool, fa: bool, live: bool) -> Vec<Feature> {
    let t = |a, b| if fa { b } else { a };
    let mut list = Vec::new();
    let mut push = |title: &str, detected: Option<bool>, read: bool| {
        let label = match detected {
            None => t("Unverified", "تأیید نشده"),
            Some(false) => t("Unavailable", "در دسترس نیست"),
            Some(true) if live && !read => t("Supported", "پشتیبانی می‌شود"),
            Some(true) => t("Detected", "شناسایی شد"),
        };
        list.push(Feature {
            title: title.into(),
            status: label.into(),
            found: detected == Some(true),
            known: detected.is_some(),
        });
    };
    for (i, name) in
        [t("CPU sensor", "حسگر پردازنده"), t("GPU sensor", "حسگر گرافیک"), t("System sensor", "حسگر سیستم")]
            .into_iter()
            .enumerate()
    {
        push(name, c["sensors"][i].as_bool(), true);
    }
    push(t("CPU fan control", "کنترل فن پردازنده"), c["fans"][0].as_bool(), false);
    push(t("GPU fan control", "کنترل فن گرافیک"), c["fans"][1].as_bool(), false);
    for (key, name) in [
        ("boost", "CoolBoost"),
        ("balanced", t("Balanced", "متعادل")),
        ("eco", t("Eco", "اقتصادی")),
        ("turbo", t("Turbo", "توربو")),
        ("oc", t("GPU overclock", "اورکلاک گرافیک")),
        ("mux", t("GPU switching", "تغییر گرافیک")),
        ("effects", t("Lighting effects", "جلوه‌های نور")),
        ("lcd", t("LCD overdrive", "پاسخ سریع نمایشگر")),
    ] {
        if acer || !matches!(key, "boost" | "lcd") {
            push(
                name,
                if !live && matches!(key, "balanced" | "eco" | "turbo") { None } else { c[key].as_bool() },
                false,
            );
        }
    }
    push(t("Keyboard zones", "ناحیه‌های نور"), c["zones"].as_u64().map(|n| n > 0), false);

    list
}

fn overview(provider: Provider, caps: &Value, limit: &str, probe: &str, fa: bool, live: bool) -> Vec<Feature> {
    let t = |a, b| if fa { b } else { a };
    let mut list = Vec::new();
    let mut row = |title: &str, (label, found): (&str, bool)| {
        list.push(Feature { title: title.into(), status: label.into(), found, known: found });
    };
    let unknown = (t("Unverified", "تأیید نشده"), false);
    if provider == Provider::AsusInventory {
        let present = caps["asusInterface"].as_bool();
        row(
            "ASUS System Control Interface",
            match present {
                Some(true) => (t("Detected", "شناسایی شد"), true),
                Some(false) => (t("Not found", "پیدا نشد"), false),
                None => unknown,
            },
        );
        row(
            t("Windows driver status", "وضعیت درایور ویندوز"),
            match (present, caps["asusDriverOk"].as_bool()) {
                (Some(true), Some(true)) => (t("No error", "بدون خطا"), true),
                (Some(true), Some(false)) => (t("Check driver", "بررسی درایور"), false),
                _ => unknown,
            },
        );
    } else if provider != Provider::Windows {
        row(
            t("Acer interface", "رابط ایسر"),
            match probe {
                "permission" => (t("Access denied", "بدون دسترسی"), false),
                "mismatch" => (t("Layout mismatch", "چیدمان ناسازگار"), false),
                "inventory" | "live" | "observing" | "stream" => (t("Detected", "شناسایی شد"), true),
                "checking" => (t("Checking…", "در حال بررسی…"), false),
                "lost" | "slow" | "unavailable" => (t("Unavailable", "در دسترس نیست"), false),
                _ => unknown,
            },
        );
    }
    row(
        t("Fan and power control", "کنترل فن و توان"),
        match provider {
            Provider::Triton515 if live => (t("Active", "فعال"), true),
            Provider::Triton515 if probe == "mismatch" => (t("Locked", "قفل شده"), false),
            Provider::Triton515 => (t("Off", "غیرفعال"), false),
            _ => (t("Monitoring only", "فقط پایش"), false),
        },
    );
    row(
        t("Battery charge limit", "محدودیت شارژ"),
        match limit {
            "limited" => (t("80% active", "۸۰٪ فعال"), true),
            "default" => (t("Device default", "پیش‌فرض دستگاه"), true),
            "unavailable" | "unsupported" => (t("Unavailable", "در دسترس نیست"), false),
            "unchecked" => (t("Check in Care", "بررسی در باتری"), false),
            "checking" => (t("Checking…", "در حال بررسی…"), false),
            _ => unknown,
        },
    );
    list
}

fn guidance(device: &Device, caps: &Value, probe: &str, fa: bool, live: bool) -> &'static str {
    let t = |a, b| if fa { b } else { a };
    if live && device.triton_controller() {
        return t(
            "Control is active. Hardware separates detected sensors from supported controls.",
            "کنترل فعال است. در بخش سخت‌افزار، حسگرهای شناسایی‌شده و کنترل‌های پشتیبانی‌شده را ببینید.",
        );
    }
    if device.provider == Provider::AsusInventory {
        match (caps["asusInterface"].as_bool(), caps["asusDriverOk"].as_bool()) {
            (Some(true), Some(false)) => {
                return t(
                    "Check ASUS System Control Interface in Device Manager, then scan again.",
                    "در مدیریت دستگاه‌های ویندوز، وضعیت رابط کنترلی ایسوس را بررسی و دوباره اسکن کنید.",
                )
            }
            (Some(false), _) => {
                return t(
                    "Check your model’s ASUS support page for the System Control Interface driver.",
                    "در صفحهٔ پشتیبانی مدل خود در سایت ایسوس، درایور رابط کنترلی را بررسی کنید.",
                )
            }
            _ => (),
        }
    }
    if device.triton_controller() {
        return match probe {
            "mismatch" => t(
                "Sensor layout differs from the verified model. Keep controls off and review the report.",
                "چیدمان حسگرها متفاوت است. کنترل را خاموش نگه دارید و گزارش را بررسی کنید.",
            ),
            "permission" => t(
                "Windows denied sensor access. Use Read sensors in Overview to request monitoring only.",
                "ویندوز دسترسی را رد کرد. برای پایش در نمای کلی، خواندن حسگرها را انتخاب کنید.",
            ),
            "observing" | "stream" => t(
                "Sensors are read-only. End monitoring before starting full control.",
                "حسگرها در حالت فقط خواندنی هستند. پیش از کنترل کامل، پایش حسگرها را پایان دهید.",
            ),
            _ => t(
                "View individual checks in Hardware. Start control from Overview after reviewing access.",
                "نتیجهٔ بررسی‌ها در بخش سخت‌افزار است. پس از بررسی دسترسی، کنترل را از نمای کلی فعال کنید.",
            ),
        };
    }
    if device.profile_id().is_some() {
        t(
            "Model recognized. Fan and power controls still need verification. Review the report to help add support.",
            "مدل شناسایی شد. کنترل فن و توان نیاز به تأیید دارد. برای کمک به افزودن پشتیبانی، گزارش را بررسی کنید.",
        )
    } else {
        t(
            "Include your model code separately when sharing the report. Leave out serial numbers.",
            "هنگام اشتراک گزارش، کد مدل را جداگانه بنویسید. شمارهٔ سریال را ارسال نکنید.",
        )
    }
}

pub(super) fn populate(ui: &Dashboard, device: &Device, caps: &Value, probe: &str, live: bool) {
    let fa = ui.get_fa();
    let report = device.report(caps, probe);
    let facts = &report["features"];
    let acer = matches!(device.provider, Provider::AcerProbe | Provider::Triton515);
    let hardware = features(facts, acer, fa, live);
    let mut overview = overview(device.provider, facts, &ui.get_limit(), probe, fa, live);
    if let Some(key) = device.profile_id() {
        overview.push(Feature {
            title: if fa { "شناسهٔ پروفایل" } else { "Profile ID" }.into(),
            status: key.into(),
            found: true,
            known: true,
        });
    }
    let group = |known, found| {
        let rows: Vec<_> = hardware.iter().filter(|v| v.known == known && v.found == found).cloned().collect();
        ModelRc::from(rows.as_slice())
    };
    ui.set_support(DeviceSummary {
        guidance: guidance(device, facts, probe, fa, live).into(),
        detected: group(true, true),
        unavailable: group(true, false),
        unverified: group(false, false),
        acer,
        model: device
            .profile_id()
            .and_then(|id| id.split_once('-'))
            .map(|(_, code)| code.to_ascii_uppercase())
            .unwrap_or_default()
            .into(),
        series: report["series"].as_str().unwrap_or("Windows").into(),
        identity: device.match_level().into(),
        overview: ModelRc::from(overview.as_slice()),
        hardware: ModelRc::from(hardware.as_slice()),
    });
    ui.set_report(format!("{report:#}").into());
}

#[test]
fn absent_and_unverified_are_separate_in_both_languages() {
    for fa in [false, true] {
        let rows = features(&serde_json::json!({"sensors":[true,false,null]}), true, fa, false);
        assert!(rows[0].known && rows[0].found);
        assert!(rows[1].known && !rows[1].found);
        assert!(!rows[2].known && !rows[2].found);
        assert_ne!(rows[1].status, rows[2].status);
    }
}

#[test]
fn inventory_does_not_infer_controls() {
    let caps = serde_json::json!({"asusInterface":true,"asusDriverOk":false,"turbo":true});
    let list = overview(Provider::AsusInventory, &caps, "unavailable", "inventory", false, false);
    assert_eq!(list.iter().filter(|v| v.found).count(), 1);
    assert_eq!(list[0].status, "Detected");
    assert_eq!(list[1].status, "Check driver");
    assert_eq!(list[2].status, "Monitoring only");
    assert!(!features(&caps, false, false, false).iter().any(|v| v.found || v.title == "CoolBoost"));
}

#[test]
fn permission_and_family_hints_never_claim_control() {
    for fa in [false, true] {
        let rows = overview(Provider::AcerProbe, &Value::Null, "unchecked", "permission", fa, false);
        assert!(rows.iter().all(|v| !v.found && !v.title.is_empty() && !v.status.is_empty()));
        let rows = overview(Provider::Triton515, &Value::Null, "unsupported", "live", fa, true);
        assert!(rows[1].found && !rows[2].found);
    }
}
