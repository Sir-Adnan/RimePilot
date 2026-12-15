//! Read-only Windows counters for the monitor.
#[derive(Default)]
pub struct Reading {
    pub cpu: i32,
    pub ram: i32,
    pub capacity: String,
    pub ac: i32,
    pub battery: i32,
    pub charging: bool,
}
fn power_reading(ac: u8, flags: u8, percent: u8) -> (i32, i32) {
    let ac = if ac <= 1 { i32::from(ac) } else { -1 };
    let battery = if flags & 128 == 0 && percent <= 100 { i32::from(percent) } else { -1 };
    (ac, battery)
}

use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

#[derive(Default)]
pub struct Sampler(rimepilot_load::Sampler);

impl Sampler {
    // The HUD and covered-dashboard preview only consume these two numbers.
    // Keep the same CPU baseline when visibility changes.
    pub fn load_only(&mut self) -> (i32, i32) {
        let load = self.0.read();
        (load.cpu.unwrap_or(-1), load.ram.map_or(-1, |v| v as i32))
    }

    pub fn read(&mut self) -> Reading {
        let load = self.0.read();
        let mut data = Reading { cpu: load.cpu.unwrap_or(-1), ram: -1, battery: -1, ac: -1, ..Default::default() };
        if let Some(percent) = load.ram {
            data.ram = percent as i32;
            let gib = (1_u64 << 30) as f64;
            data.capacity =
                format!("{:.1} / {:.1} GiB", (load.total - load.available) as f64 / gib, load.total as f64 / gib);
        }
        let mut power = SYSTEM_POWER_STATUS::default();
        if unsafe { GetSystemPowerStatus(&mut power) }.is_ok() {
            (data.ac, data.battery) = power_reading(power.ACLineStatus, power.BatteryFlag, power.BatteryLifePercent);
            data.charging = data.ac == 1 && power.BatteryFlag & 0x88 == 8;
        }
        data
    }
}

#[test]
fn power_source_and_charge_are_independent() {
    for (input, expected) in [
        ((1, 8, 77), (1, 77)),
        ((0, 2, 15), (0, 15)),
        ((0, 4, 0), (0, 0)),
        ((255, 1, 100), (-1, 100)),
        ((1, 128, 0), (1, -1)),
        ((0, 1, 255), (0, -1)),
        ((255, 255, 50), (-1, -1)),
    ] {
        assert_eq!(power_reading(input.0, input.1, input.2), expected);
    }
}
