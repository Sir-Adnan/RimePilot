//! Explicitly project fields. Never include a broker packet or raw device strings.
use super::Device;
use serde_json::{json, Value};
impl Device {
    /// Local compatibility report. Unknown models use a family hint only.
    #[must_use]
    pub fn report(&self, caps: &Value, probe: &str) -> Value {
        let mut features = json!({});
        for k in [
            "asusInterface",
            "oc",
            "led",
            "effects",
            "timeout",
            "boost",
            "watch",
            "lcd",
            "boot",
            "usb",
            "win",
            "mux",
            "eco",
            "turbo",
            "balanced",
        ] {
            if probe != "live" && matches!(k, "balanced" | "eco" | "turbo") {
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
        let status = match probe {
            "live" | "observing" | "checking" | "inventory" | "stream" | "slow" | "lost" | "unavailable"
            | "mismatch" => probe,
            _ => "windows",
        };
        json!({"schema":1,"version":env!("CARGO_PKG_VERSION"),"profile":self.profile_id(),"series":self.series,
               "probe":status,"features":features})
    }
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
