//! Read-only ASUS adapter. Windows `PnP` presence is a diagnostic hint only.
use serde_json::{json, Value};
use windows::{
    core::BSTR,
    Win32::System::Wmi::{WBEM_FLAG_FORWARD_ONLY, WBEM_FLAG_RETURN_IMMEDIATELY},
};

#[derive(Clone, Copy)]
enum Interface {
    Absent,
    Present(Option<u32>),
}

fn interface() -> Option<Interface> {
    let svc = crate::wmi::connect_ns(r"ROOT\CIMV2").ok()?;
    // Do not request device IDs or enumerate unrelated devices.
    let query = "SELECT ConfigManagerErrorCode FROM Win32_PnPEntity WHERE Name LIKE 'ASUS System Control Interface%' AND Present = TRUE";
    unsafe {
        let items = svc
            .ExecQuery(
                &BSTR::from("WQL"),
                &BSTR::from(query),
                WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
                None,
            )
            .ok()?;
        // Ask for two so duplicate instances cannot produce a misleading health result.
        let mut objects = [None, None];
        let mut count = 0;
        let result = items.Next(3000, &mut objects, &raw mut count);
        match (result, count) {
            (windows::Win32::Foundation::S_FALSE, 0) => Some(Interface::Absent),
            (windows::Win32::Foundation::S_FALSE, 1) => {
                Some(Interface::Present(objects[0].as_ref().and_then(crate::wmi::configuration_error)))
            }
            (windows::Win32::Foundation::S_OK, 2) => Some(Interface::Present(None)),
            _ => None,
        }
    }
}

fn packet(interface: Option<Interface>) -> Value {
    let Some(interface) = interface else { return json!({"probe":"unavailable","features":{}}) };
    let (present, healthy) = match interface {
        Interface::Absent => (false, None),
        Interface::Present(code) => (true, code.map(|n| n == 0)),
    };
    json!({"probe":"inventory","features":{"asusInterface":present,"asusDriverOk":healthy}})
}
pub(crate) fn inventory() -> Value {
    packet(interface())
}

#[test]
fn presence_never_implies_telemetry_or_controls() {
    assert_eq!(packet(None)["probe"], "unavailable");
    for (instance, present, healthy) in [
        (Interface::Absent, false, None),
        (Interface::Present(None), true, None),
        (Interface::Present(Some(0)), true, Some(true)),
        (Interface::Present(Some(22)), true, Some(false)),
    ] {
        let data = packet(Some(instance));
        assert_eq!(data["features"]["asusInterface"], present);
        assert_eq!(data["features"]["asusDriverOk"], json!(healthy));
        assert_eq!(data["features"].as_object().unwrap().len(), 2);
        assert_eq!(data["probe"], "inventory");
        assert!(data.get("samples").is_none());
    }
}
