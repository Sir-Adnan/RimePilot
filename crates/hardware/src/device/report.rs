//! Explicitly project fields. Never include a broker packet or raw device strings.
use super::Device;
use serde_json::{json, Value};
impl Device {
    /// Local compatibility report. Unknown models use a family hint only.
    #[must_use]
    pub fn report(&self, caps: &Value, probe: &str) -> Value {
        let features = match self.provider {
            super::Provider::Windows => json!({}),
            super::Provider::AsusInventory => asus_features(caps),
            super::Provider::Triton515 | super::Provider::AcerProbe => {
                acer_features(caps, probe == "live" && self.provider == super::Provider::Triton515)
            }
        };
        let status = match probe {
            "live" | "observing" | "checking" | "inventory" | "stream" | "slow" | "lost" | "unavailable"
            | "permission" | "mismatch" => probe,
            _ => "windows",
        };
        json!({"schema":1,"version":env!("CARGO_PKG_VERSION"),"profile":self.profile_id(),"series":self.series,"match":self.match_level(),
               "probe":status,"features":features})
    }
}
fn acer_features(caps: &Value, live: bool) -> Value {
    let mut features = json!({});
    for k in [
        "oc", "led", "effects", "timeout", "boost", "watch", "lcd", "boot", "usb", "win", "mux", "eco", "turbo",
        "balanced",
    ] {
        if !live && matches!(k, "balanced" | "eco" | "turbo") {
            continue;
        }
        if let Some(b) = caps[k].as_bool() {
            features[k] = json!(b);
        }
    }
    for (k, len) in [("sensors", 6), ("fans", 2)] {
        if let Some(arr) = caps[k].as_array().filter(|a| a.len() == len && a.iter().all(Value::is_boolean)) {
            features[k] = json!(arr);
        }
    }
    for (k, limit) in [("slots", u64::from(u32::MAX)), ("zones", 15)] {
        if let Some(n) = caps[k].as_u64().filter(|&n| n <= limit) {
            features[k] = json!(n);
        }
    }

    features
}

fn asus_features(caps: &Value) -> Value {
    let mut features = json!({});
    if let Some(present) = caps["asusInterface"].as_bool() {
        features["asusInterface"] = json!(present);
        if let Some(ok) = caps["asusDriverOk"].as_bool().filter(|_| present) {
            features["asusDriverOk"] = json!(ok);
        }
    }

    features
}

#[test]
fn report_filters_cross_vendor_and_ambiguous_evidence() {
    let asus = Device::resolve("ASUS".into(), "ROG Strix G614JV_G614JV".into(), "PRIVATE".into());
    let caps = json!({"asusInterface":true,"asusDriverOk":false,"slots":25,"fans":[true,true],"turbo":true,"serial":"PRIVATE"});
    let report = asus.report(&caps, "inventory");
    assert_eq!(report["match"], "exact");
    assert_eq!(report["features"], json!({"asusInterface":true,"asusDriverOk":false}));
    assert!(!report.to_string().contains("PRIVATE"));
    assert_eq!(asus_features(&json!({"asusDriverOk":true})), json!({}));
    let windows = Device::resolve("Other".into(), "ASUS".into(), String::new());
    assert_eq!(windows.report(&caps, "inventory")["features"], json!({}));
    assert_eq!(windows.match_level(), "unknown");
}

#[test]
fn excludes_identity_and_unexpected_packet_data() {
    let mut device = Device::resolve("Acer".into(), "Predator PT515-51 SECRET".into(), "SECRET".into());
    device.bios_version = "SECRET".into();
    let report = device.report(
        &json!({"turbo":true,"state":"SECRET","fans":[true,"SECRET"],"slots":25,"oc":"SECRET","boost":false,"zones":16}),
        "SECRET",
    );
    assert!(!report.to_string().contains("SECRET"));
    assert_eq!(report["features"], json!({"slots":25,"boost":false}));
    assert!(report["profile"].is_null());
}
