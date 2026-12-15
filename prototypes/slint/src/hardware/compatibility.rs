//! Read-only facts. Nothing here participates in selecting a hardware session.
use super::{ComponentHandle, Dashboard, Device, Provider, Value};
use crate::Feature;
use slint::ModelRc;
use windows::{
    Devices::Power::Battery,
    Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED},
};

fn estimate(full: i32, design: i32) -> Option<i32> {
    if !(1..=1_000_000).contains(&design) || !(1..=1_000_000).contains(&full) || full > design * 2 {
        return None;
    }
    Some((full * 100 + design / 2) / design)
}
fn capacities() -> Option<(i32, i32)> {
    let report = Battery::AggregateBattery().ok()?.GetReport().ok()?;
    let full = report.FullChargeCapacityInMilliwattHours().ok()?.Value().ok()?;
    let design = report.DesignCapacityInMilliwattHours().ok()?.Value().ok()?;
    estimate(full, design).map(|_| (full, design))
}
pub(super) fn attach(ui: &Dashboard) {
    let weak = ui.as_weak();
    ui.on_read_health(move || {
        let Some(ui) = weak.upgrade() else { return };
        if ui.get_health_busy() {
            return;
        }
        ui.set_health_busy(true);
        let target = ui.as_weak();
        if std::thread::Builder::new()
            .name("battery-report".into())
            .spawn(move || {
                let pair = if unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_ok() {
                    let pair = capacities();
                    unsafe {
                        RoUninitialize();
                    }
                    pair
                } else {
                    None
                };
                let _ = target.upgrade_in_event_loop(move |ui| {
                    ui.set_health_busy(false);
                    let (full, design) = pair.unwrap_or_default();
                    ui.set_health(estimate(full, design).unwrap_or(-1));
                    ui.set_capacity_pair(
                        if design > 0 {
                            format!("{:.1} / {:.1} Wh", full as f32 / 1000., design as f32 / 1000.)
                        } else {
                            String::new()
                        }
                        .into(),
                    );
                });
            })
            .is_err()
        {
            ui.set_health_busy(false);
            ui.set_health(-1);
        }
    });
}

fn features(c: &Value, asus: bool, fa: bool, live: bool) -> Vec<Feature> {
    let t = |a, b| if fa { b } else { a };
    let mut list = Vec::new();
    let mut push = |title: &str, detected: Option<bool>, read: bool| {
        let label = match detected {
            None => t("Unverified", "تأیید نشده"),
            Some(false) => t("Unavailable", "در دسترس نیست"),
            Some(true) if live && !read => t("Supported", "پشتیبانی می‌شود"),
            Some(true) => t("Detected", "شناسایی شد"),
        };
        list.push(Feature { title: title.into(), status: label.into(), found: detected == Some(true) });
    };
    if asus {
        push("ASUS System Control Interface", c["asusInterface"].as_bool(), true);
    }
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
        push(name, if !live && matches!(key, "balanced" | "eco" | "turbo") { None } else { c[key].as_bool() }, false);
    }
    push(t("Keyboard zones", "ناحیه‌های نور"), c["zones"].as_u64().map(|n| n > 0), false);
    push(t("Battery charge limit", "محدودیت شارژ"), None, false);
    list
}

pub(super) fn populate(ui: &Dashboard, device: &Device, caps: &Value, probe: &str, live: bool) {
    let list = features(caps, device.provider == Provider::AsusInventory, ui.get_fa(), live);
    ui.set_features(ModelRc::from(list.as_slice()));
    let report = device.report(caps, probe);
    ui.set_profile_key(device.profile_id().or(report["series"].as_str()).unwrap_or("Windows").into());
    ui.set_report(format!("{report:#}").into());
}

#[test]
fn capacities_distinguish_health_from_charge() {
    assert_eq!(estimate(45000, 60000), Some(75));
    assert_eq!(estimate(60500, 60000), Some(101));
    for (a, b) in [(0, 0), (-1, 50000), (10000, 0), (i32::MAX, 50000), (50000, 1)] {
        assert_eq!(estimate(a, b), None);
    }
}
#[test]
fn inventory_does_not_infer_controls() {
    let list = features(&serde_json::json!({"asusInterface":true,"turbo":true}), true, false, false);
    assert_eq!(list.iter().filter(|v| v.found).count(), 1);
    assert_eq!(list[0].status, "Detected");
    assert!(!list.iter().any(|v| v.status == "Supported"));
}
