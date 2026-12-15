//! Allocation-free CPU and memory counters shared by the dashboard and controller.
#[derive(Default)]
pub struct Load {
    pub cpu: Option<i32>,
    pub ram: Option<u32>,
    pub total: u64,
    pub available: u64,
}
use windows::Win32::{
    Foundation::FILETIME,
    System::{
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
    unsafe { GetSystemTimes(Some(&raw mut idle), Some(&raw mut kernel), Some(&raw mut user)) }.ok()?;
    let value = |t: FILETIME| u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime);
    Some((value(idle), value(kernel) + value(user)))
}

fn utilization((idle, total): (u64, u64), (old_idle, old_total): (u64, u64)) -> Option<i32> {
    let elapsed = total.checked_sub(old_total)?;
    let active = elapsed.checked_sub(idle.checked_sub(old_idle)?)?;
    i32::try_from(active.checked_mul(100)?.checked_add(elapsed / 2)?.checked_div(elapsed)?).ok()
}

impl Sampler {
    pub fn read(&mut self) -> Load {
        let now = ticks();
        let cpu = self.last.zip(now).and_then(|(old, new)| utilization(new, old));
        self.last = now;
        let mut data = Load { cpu, ..Load::default() };
        let mut ram = MEMORYSTATUSEX {
            dwLength: u32::try_from(size_of::<MEMORYSTATUSEX>()).unwrap_or_default(),
            ..Default::default()
        };
        if unsafe { GlobalMemoryStatusEx(&raw mut ram) }.is_ok()
            && ram.dwMemoryLoad <= 100
            && ram.ullTotalPhys > 0
            && ram.ullTotalPhys >= ram.ullAvailPhys
        {
            data.ram = Some(ram.dwMemoryLoad);
            data.total = ram.ullTotalPhys;
            data.available = ram.ullAvailPhys;
        }
        data
    }
}
#[test]
fn cpu_requires_a_valid_interval() {
    assert_eq!(utilization((32, 60), (12, 20)), Some(50));
    assert_eq!(utilization((32, 60), (32, 60)), None);
    assert_eq!(utilization((40, 50), (10, 40)), None);
}
