use crate::{reminder, session, Dashboard};
use rimepilot_hardware::{charge::Request, device::Device};
use slint::ComponentHandle;
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc,
};

fn allowed(action: i32, state: &str, ac: i32, percent: i32) -> Option<Request> {
    match (action, state) {
        (0, _) => Some(Request::Check),
        (1, "default") if ac == 1 && percent >= 0 => Some(Request::Limit),
        (2, "limited") if ac == 1 && percent >= 0 => Some(Request::Restore),
        _ => None,
    }
}

pub(super) fn bind(ui: &Dashboard, device: &Device, inspect: bool) {
    ui.set_inspecting(inspect);
    let candidate = device.charge_readable() && !inspect;
    let writable = device.charge_candidate() && !inspect;
    ui.set_limit_writable(writable);
    ui.set_candidate(candidate);
    ui.set_limit(if candidate { "unchecked" } else { "unavailable" }.into());
    if inspect {
        return;
    }
    let reminder = std::env::args()
        .find_map(|s| s.strip_prefix("--reminder=")?.parse::<i32>().ok())
        .filter(|v| (0..4).contains(v))
        .unwrap_or(0);
    ui.set_reminder(reminder);
    let weak = ui.as_weak();
    ui.on_set_reminder(move |index| {
        let Some(ui) = weak.upgrade() else { return };
        if ui.get_care_open() && !ui.get_alert_pending() && (0..4).contains(&index) && (index == 0 || ui.get_can_hide())
        {
            ui.set_alert_pending(true);
            ui.set_alert_error(false);
            session::notify(reminder::CODES.start as u16 + index as u16);
        }
    });
    if !candidate {
        return;
    }
    let generation = Arc::new(AtomicU64::default());
    let invalidate = generation.clone();
    ui.on_cancel_limit(move || {
        invalidate.fetch_add(1, Ordering::SeqCst);
    });
    let weak = ui.as_weak();
    ui.on_charge_limit(move |action| {
        let Some(ui) = weak.upgrade() else { return };
        if !ui.get_care_open() || ui.get_limit_busy() || ui.get_paused() || ui.get_quick() || !ui.window().is_visible()
        {
            return;
        }
        let data = ui.get_data();
        let Some(req) = allowed(action, &ui.get_limit(), data.ac, data.battery) else { return };
        if !writable && req != Request::Check {
            return;
        }
        ui.set_limit_busy(true);
        ui.set_limit("checking".into());
        let target = ui.as_weak();
        let live = generation.clone();
        let token = live.load(Ordering::SeqCst);
        if std::thread::Builder::new()
            .name("battery-approval".into())
            .spawn(move || {
                use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
                let result = if unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok() {
                    let status = req.request(|| live.load(Ordering::SeqCst) == token);
                    unsafe {
                        CoUninitialize();
                    }
                    match status {
                        Ok(v) => match v.as_str() {
                            Some(
                                s @ ("default" | "limited" | "blocked" | "unsupported" | "unconfirmed" | "calibration"),
                            ) => s.to_owned(),
                            _ => "failed".into(),
                        },
                        Err(e) if e.to_string() == "cancelled" => "cancelled".into(),
                        Err(_) if req != Request::Check => "unconfirmed".into(),
                        Err(_) => "failed".into(),
                    }
                } else {
                    "failed".into()
                };
                let _ = target.upgrade_in_event_loop(move |ui| {
                    ui.set_limit_busy(false);
                    ui.set_limit(
                        if live.load(Ordering::SeqCst) == token { result.as_str() } else { "unchecked" }.into(),
                    );
                    if ui.get_page() == 4 {
                        ui.invoke_navigate(4);
                    }
                });
            })
            .is_err()
        {
            ui.set_limit_busy(false);
            ui.set_limit("failed".into());
        }
    });
}

#[test]
fn no_blind_changes_or_unplugged_writes() {
    assert_eq!(allowed(0, "unchecked", 0, -1), Some(Request::Check));
    assert_eq!(allowed(1, "default", 1, 22), Some(Request::Limit));
    assert_eq!(allowed(2, "limited", 1, 22), Some(Request::Restore));
    for n in [1, 2, 3, 80, 100] {
        assert!(allowed(n, "unchecked", 1, 80).is_none());
        assert!(allowed(n, "unconfirmed", 1, 80).is_none());
        assert!(allowed(n, "default", 0, 20).is_none());
        assert!(allowed(n, "limited", 1, -1).is_none());
    }
}
