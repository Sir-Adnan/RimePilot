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

use windows::Win32::{
    Foundation::FILETIME,
    System::{
        Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS},
        SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX},
        Threading::GetSystemTimes,
    },
};

#[derive(Default)]
pub struct Sampler {
    last: Option<(u64, u64)>,
}

fn ticks() -> Option<(u64, u64)> {
    let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
    unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.ok()?;
    let value = |t: FILETIME| u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime);
    Some((value(idle), value(kernel) + value(user)))
}

fn utilization((idle, total): (u64, u64), (old_idle, old_total): (u64, u64)) -> Option<i32> {
    let elapsed = total.checked_sub(old_total)?;
    let active = elapsed.checked_sub(idle.checked_sub(old_idle)?)?;
    Some(active.checked_mul(100)?.checked_add(elapsed / 2)?.checked_div(elapsed)? as i32)
}

impl Sampler {
    pub fn read(&mut self) -> Reading {
        let now = ticks();
        let cpu = self.last.zip(now).and_then(|(old, new)| utilization(new, old));
        self.last = now;
        let mut data = Reading { cpu: cpu.unwrap_or(-1), ram: -1, battery: -1, ac: -1, ..Default::default() };
        let mut ram = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        if unsafe { GlobalMemoryStatusEx(&mut ram) }.is_ok()
            && ram.dwMemoryLoad <= 100
            && ram.ullTotalPhys > 0
            && ram.ullTotalPhys >= ram.ullAvailPhys
        {
            data.ram = ram.dwMemoryLoad as i32;
            let gib = (1_u64 << 30) as f64;
            data.capacity = format!(
                "{:.1} / {:.1} GiB",
                (ram.ullTotalPhys - ram.ullAvailPhys) as f64 / gib,
                ram.ullTotalPhys as f64 / gib
            );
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

#[test]
fn cpu_requires_a_valid_interval() {
    assert_eq!(utilization((32, 60), (12, 20)), Some(50));
    assert_eq!(utilization((32, 60), (32, 60)), None);
    assert_eq!(utilization((40, 50), (10, 40)), None);
}
