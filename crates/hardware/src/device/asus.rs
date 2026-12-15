//! Read-only ASUS adapter. Windows `PnP` presence is a diagnostic hint only.
use serde_json::{json, Value};
use windows::{
    core::BSTR,
    Win32::System::Wmi::{WBEM_FLAG_FORWARD_ONLY, WBEM_FLAG_RETURN_IMMEDIATELY},
};

fn interface_present() -> Option<bool> {
    let svc = crate::wmi::connect_ns(r"ROOT\CIMV2").ok()?;
    // Do not request device IDs or enumerate unrelated devices.
    let query = "SELECT Name FROM Win32_PnPEntity WHERE Name LIKE 'ASUS System Control Interface%' AND Present = TRUE";
    unsafe {
        let items = svc
            .ExecQuery(
                &BSTR::from("WQL"),
                &BSTR::from(query),
                WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
                None,
            )
            .ok()?;
        let mut objects = [None];
        let mut count = 0;
        let result = items.Next(3000, &mut objects, &raw mut count);
        match (result, count) {
            (windows::Win32::Foundation::S_OK, 1) => Some(true),
            (windows::Win32::Foundation::S_FALSE, 0) => Some(false),
            _ => None,
        }
    }
}

fn packet(present: Option<bool>) -> Value {
    json!({"probe":"inventory","features":{"asusInterface":present}})
}
pub(crate) fn inventory() -> Value {
    packet(interface_present())
}

#[test]
fn presence_never_implies_telemetry_or_controls() {
    for value in [Some(true), Some(false), None] {
        let data = packet(value);
        assert_eq!(data["features"]["asusInterface"], json!(value));
        assert_eq!(data["features"].as_object().unwrap().len(), 1);
        assert_eq!(data["probe"], "inventory");
        assert!(data.get("samples").is_none());
    }
}
