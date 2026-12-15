//! Windows-wide readings, independent of the firmware connection.
use crate::system::{reported_power, size_u32};
use serde_json::{json, Value};
use windows::Win32::{
    Foundation::FILETIME,
    System::{
        SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX},
        Threading::GetSystemTimes,
    },
};

#[derive(Clone, Copy)]
struct Times {
    idle: u64,
    kernel: u64,
    user: u64,
}
impl Times {
    fn read() -> Option<Self> {
        let mut idle = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        unsafe { GetSystemTimes(Some(&raw mut idle), Some(&raw mut kernel), Some(&raw mut user)) }.ok()?;
        let ticks = |v: FILETIME| u64::from(v.dwHighDateTime) << 32 | u64::from(v.dwLowDateTime);
        Some(Self { idle: ticks(idle), kernel: ticks(kernel), user: ticks(user) })
    }
    fn usage(self, prev: Self) -> Option<u8> {
        // Windows includes idle time in the kernel counter.
        let total = self.kernel.checked_sub(prev.kernel)?.checked_add(self.user.checked_sub(prev.user)?)?;
        let busy = total.checked_sub(self.idle.checked_sub(prev.idle)?)?;
        let rounded = busy.checked_mul(100)?.checked_add(total / 2)?.checked_div(total)?;
        u8::try_from(rounded).ok()
    }
}

#[derive(Default)]
pub(super) struct Resources {
    last: Option<Times>,
}
impl Resources {
    pub fn sample(&mut self) -> Value {
        let current = Times::read();
        let cpu = current.zip(self.last).and_then(|(now, prev)| now.usage(prev));
        self.last = current;
        let mut m = MEMORYSTATUSEX { dwLength: size_u32::<MEMORYSTATUSEX>(), ..Default::default() };
        let memory = unsafe { GlobalMemoryStatusEx(&raw mut m) }.ok().and_then(|()| {
            let used = m.ullTotalPhys.checked_sub(m.ullAvailPhys)?;
            (m.ullTotalPhys > 0 && m.dwMemoryLoad <= 100).then(|| {
                json!({
                    "percent":m.dwMemoryLoad, "used":used >> 20, "total":m.ullTotalPhys >> 20
                })
            })
        });
        let (ac, battery) = reported_power();
        json!({"resources":{"cpu":cpu,"memory":memory,"ac":ac,"battery":battery}})
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deltas_include_idle_and_reject_invalid_intervals() {
        let old = Times { idle: 100, kernel: 200, user: 80 };
        let now = Times { idle: 130, kernel: 239, user: 91 };
        assert_eq!(now.usage(old), Some(40));
        assert_eq!(old.usage(now), None);
        assert_eq!(old.usage(old), None);
        assert_eq!(Times { idle: 151, ..now }.usage(old), None);
        assert_eq!(Times { idle: 150, ..now }.usage(old), Some(0));
        assert_eq!(Times { idle: 100, ..now }.usage(old), Some(100));
    }

    #[test]
    fn first_sample_has_no_invented_cpu_or_firmware_values() {
        let mut r = Resources::default();
        let packet = r.sample();
        assert!(packet["resources"]["cpu"].is_null());
        assert!(packet["resources"]["memory"]["total"].as_u64().is_some_and(|n| n > 0));
        assert!(packet.get("samples").is_none());
    }
}
