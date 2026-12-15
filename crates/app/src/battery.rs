//! Normal-user battery reports and opt-in, single-purpose charge requests.
mod history;
mod limit;
use crate::{BatteryStats, Dashboard};
use rimepilot_hardware::device::Device;
use slint::{ComponentHandle, Model, ModelRc};
use std::{
    cell::RefCell,
    path::PathBuf,
    rc::Rc,
    time::{Duration, Instant},
};
use windows::{
    Devices::Power::Battery,
    Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED},
};

#[derive(Default, Debug)]
struct Report {
    full: Option<i32>,
    design: Option<i32>,
    remaining: Option<i32>,
    rate: Option<i32>,
}

fn estimate(full: i32, design: i32) -> Option<i32> {
    if !(1..=1_000_000).contains(&design) || !(1..=1_000_000).contains(&full) || full > design * 2 {
        return None;
    }
    Some((full * 100 + design / 2) / design)
}

// A cached IBatteryStatics can outlive the last COM apartment after the
// reading thread exits. Keep the factory and its objects in this worker.
fn aggregate() -> windows::core::Result<Battery> {
    use windows::core::{factory, Interface, Type};
    use windows::Devices::Power::IBatteryStatics;
    let api = factory::<Battery, IBatteryStatics>()?;
    let mut result = std::ptr::null_mut();
    // SAFETY: this is the typed IBatteryStatics getter. On success it transfers
    // one owned IBattery reference, consumed exactly once by from_abi.
    unsafe {
        (api.vtable().AggregateBattery)(api.as_raw(), &raw mut result).ok()?;
        Battery::from_abi(result)
    }
}

impl Report {
    fn read() -> Self {
        if unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_err() {
            return Self::default();
        }
        let result = aggregate()
            .and_then(|b| b.GetReport())
            .map(|r| Self {
                full: r.FullChargeCapacityInMilliwattHours().and_then(|v| v.Value()).ok(),
                design: r.DesignCapacityInMilliwattHours().and_then(|v| v.Value()).ok(),
                remaining: r.RemainingCapacityInMilliwattHours().and_then(|v| v.Value()).ok(),
                rate: r.ChargeRateInMilliwatts().and_then(|v| v.Value()).ok(),
            })
            .unwrap_or_default();
        unsafe {
            RoUninitialize();
        }
        result
    }
    fn stats(&self) -> BatteryStats {
        let full = self.full.filter(|v| (1..=1_000_000).contains(v));
        let design = self.design.filter(|v| (1..=1_000_000).contains(v));
        let remaining = self.remaining.filter(|v| (0..=1_000_000).contains(v));
        let rate = self.rate.filter(|v| (-1_000_000..=1_000_000).contains(v));
        let health = full.zip(design).and_then(|(f, d)| estimate(f, d)).unwrap_or(-1);
        let wh = |n: Option<i32>| n.map(|v| format!("{:.1} Wh", v as f64 / 1000.)).unwrap_or_else(|| "—".into()).into();
        BatteryStats {
            health,
            mismatch: remaining.zip(full).is_some_and(|(r, f)| r > f),
            full: wh(full),
            design: wh(design),
            remaining: wh(remaining),
            rate: rate.map(|mw| format!("{:.2} W", mw.abs() as f64 / 1000.)).unwrap_or_else(|| "—".into()).into(),
            direction: rate.map_or(2, i32::signum),
        }
    }
}

#[derive(Default)]
struct State {
    charge: history::Charge,
    source: Option<(i32, bool, bool)>,
    last: Option<Instant>,
    epoch: u64,
}

fn publish(ui: &Dashboard, stats: BatteryStats) {
    ui.set_health(stats.health);
    ui.set_stats(stats);
}

pub fn attach(ui: &Dashboard, device: &Device, inspect: bool) {
    limit::bind(ui, device, inspect);
    let path = if inspect {
        None
    } else {
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .map(|p| p.join("RimePilot").join(device.profile_id().unwrap_or("windows")).join("battery-health-v1.json"))
    };
    publish(ui, Report::default().stats());
    let state = Rc::new(RefCell::new(State::default()));
    let shared = state.clone();
    let weak = ui.as_weak();
    ui.on_read_health(move || {
        let Some(ui) = weak.upgrade() else { return };
        if ui.get_health_busy() || ui.get_paused() || ui.get_game_covered() {
            return;
        }
        let epoch = shared.borrow().epoch;
        shared.borrow_mut().last = Some(Instant::now());
        ui.set_health_busy(true);
        let path = path.clone();

        let done = ui.as_weak();
        if std::thread::Builder::new()
            .name("battery-report".into())
            .spawn(move || {
                let report = Report::read();
                let health = report.full.zip(report.design).and_then(|(f, d)| estimate(f, d)).unwrap_or(-1);
                let (days, saved) = history::health(path.as_deref(), history::minute() / 1440, health);
                let _ = done.upgrade_in_event_loop(move |ui| {
                    ui.set_health_busy(false);
                    if ui.get_battery_epoch() != epoch as i32 {
                        return;
                    }
                    publish(&ui, report.stats());
                    ui.set_daily(ModelRc::from(days.as_slice()));
                    ui.set_storage_error(!saved);
                });
            })
            .is_err()
        {
            ui.set_health_busy(false);
            publish(&ui, Report::default().stats());
        }
    });
    let shared = state.clone();
    let weak = ui.as_weak();
    ui.on_battery_tick(move || {
        let Some(ui) = weak.upgrade() else { return };
        let sample = ui.get_data();
        let mut s = shared.borrow_mut();
        let now = history::minute();
        let changed = s.charge.record(now, sample.battery);
        let source = (sample.ac, sample.charging, sample.battery >= 0);
        if s.source != Some(source) {
            s.source = Some(source);
            s.epoch += 1;
            ui.set_battery_epoch(s.epoch as i32);
            s.last = None;
            publish(&ui, Report::default().stats());
        }
        let open = ui.get_care_open() && !ui.get_quick();
        if !open && ui.get_levels().row_count() != 0 {
            ui.set_levels(ModelRc::default());
        }
        if open && (changed || ui.get_levels().row_count() == 0) {
            ui.set_levels(ModelRc::from(s.charge.points(now).as_slice()));
        }
        let refresh = (open || ui.get_page() == 4)
            && s.last.is_none_or(|t| t.elapsed() >= Duration::from_secs(if open { 15 } else { 120 }));
        drop(s);
        if refresh {
            ui.invoke_read_health();
        }
    });
    let weak = ui.as_weak();
    ui.on_reset_battery(move || {
        if let Some(ui) = weak.upgrade() {
            let mut s = state.borrow_mut();
            s.epoch += 1;
            s.last = None;
            s.source = None;
            ui.set_battery_epoch(s.epoch as i32);
            publish(&ui, Report::default().stats());
            if ui.get_candidate() {
                ui.invoke_cancel_limit();
                ui.set_limit("unchecked".into());
                if ui.get_page() == 4 {
                    ui.invoke_navigate(4);
                }
            }
        }
    });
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
fn partial_report_preserves_real_zero_and_signed_power() {
    let mut report = Report { full: Some(45000), design: None, remaining: Some(0), rate: Some(-13250) };
    let stats = report.stats();
    assert_eq!((stats.direction, stats.health), (-1, -1));
    assert_eq!(stats.rate, "13.25 W");
    assert_eq!(stats.remaining, "0.0 Wh");
    report.rate = Some(0);
    report.remaining = Some(80000);
    assert_eq!(report.stats().remaining, "80.0 Wh");
    assert!(report.stats().mismatch);
    report.remaining = Some(-1);
    assert_eq!(report.stats().remaining, "—");
    assert!(!report.stats().mismatch);
    assert_eq!(report.stats().direction, 0);
    report.rate = Some(i32::MIN);
    assert_eq!(report.stats().direction, 2);
}

#[test]
#[ignore = "reads the Windows aggregate battery, with no writes or elevation"]
fn windows_report() {
    for _ in 0..3 {
        let report = std::thread::spawn(Report::read).join().unwrap();
        println!("{report:?}, health={}", report.stats().health);
    }
}
