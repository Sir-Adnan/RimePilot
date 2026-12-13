//! Compatibility viewer. No controller restoration, firmware setters, hotkeys or tray timers.
use super::{
    center_dashboard, create_main_window, dashboard, error_box, make_icon, view, Capabilities, Controller, DestroyIcon,
    DispatchMessageW, GetMessageW, IsWindow, ShowWindow, TranslateMessage, Wmi, MSG, SW_SHOWNORMAL, WM_APP_SHOW,
    WM_APP_TOGGLE, WM_APP_UI,
};
use crate::{
    device::{Device, Provider},
    settings::Settings,
    system::power_status,
};
use serde_json::{json, Value};

/// Open the independent read-only compatibility screen, including on verified machines.
#[must_use]
pub fn inspect() -> i32 {
    if !super::can_display() {
        return 1;
    }
    unsafe { show(&Device::detect()) }
}

fn probe(device: &Device) -> Value {
    let mut info = device.info(true);
    let mut caps = json!({});
    if device.provider != Provider::Windows {
        match Wmi::connect() {
            Ok(hw) => {
                let features = Capabilities::detect(&hw);
                if features == Capabilities::default() {
                    info["error"] = json!("No readable Acer features");
                } else {
                    caps = crate::device::acer::capabilities(&Controller::new(hw, features, Settings::default()));
                }
            }
            Err(e) => info["error"] = json!(e.to_string()),
        }
    }
    let (ac, battery) = power_status();
    json!({"device":info,"caps":caps,"prefs":dashboard::preferences(),"state":{},
        "visible":true,"ac":ac,"battery":battery,"allowed":false,"samples":[],"duty":[]})
}

pub(super) unsafe fn show(device: &Device) -> i32 {
    let data = probe(device);
    let icon = make_icon(32);
    let small = make_icon(16);
    let Some((hwnd, scale)) = create_main_window(icon, small) else { return 1 };
    let Ok(mut view) = view::View::create(hwnd) else {
        error_box(&format!("Read-only · فقط خواندنی\n{}", data["device"]));
        return 1;
    };
    center_dashboard(hwnd, scale);
    view.resize(hwnd);
    let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
    view.visible(true);
    let _ = super::PostMessageW(Some(hwnd), WM_APP_UI, super::WPARAM(0), super::LPARAM(0));
    let mut msg = MSG::default();
    while IsWindow(Some(hwnd)).as_bool() && GetMessageW(&raw mut msg, None, 0, 0).0 > 0 {
        match msg.message {
            WM_APP_UI if msg.hwnd == hwnd => {
                while let Ok(request) = view.inbox.try_recv() {
                    match request[0].as_str() {
                        Some("ready") => {
                            view.ready = true;
                            view.send(&data);
                        }
                        Some("prefs") if !dashboard::save_preferences(&request[1]) => {
                            view.send(&json!({"error":"save"}));
                        }
                        _ => {}
                    }
                }
            }
            WM_APP_SHOW | WM_APP_TOGGLE if msg.hwnd == hwnd => {
                let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
            }
            _ => {
                let _ = TranslateMessage(&raw const msg);
                DispatchMessageW(&raw const msg);
                if msg.hwnd == hwnd {
                    view.resize(hwnd);
                }
            }
        }
    }
    let _ = DestroyIcon(icon);
    let _ = DestroyIcon(small);
    0
}
