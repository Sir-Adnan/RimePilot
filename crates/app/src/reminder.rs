//! Opt-in Windows power events. No polling timer or renderer needed in the tray.
use crate::tray::Tray;
use windows::{
    core::{Owned, Result},
    Win32::{
        Foundation::{HANDLE, HWND},
        System::{
            Power::{RegisterPowerSettingNotification, HPOWERNOTIFY},
            SystemServices::{GUID_ACDC_POWER_SOURCE, GUID_BATTERY_PERCENTAGE_REMAINING},
        },
        UI::WindowsAndMessaging::DEVICE_NOTIFY_WINDOW_HANDLE,
    },
};

pub const CODES: std::ops::Range<usize> = 1000..1004;
const TARGETS: [u8; 4] = [0, 60, 80, 90];
pub struct Watch {
    _power: Owned<HPOWERNOTIFY>,
    _level: Owned<HPOWERNOTIFY>,
}
impl Watch {
    pub fn new(hwnd: HWND) -> Result<Self> {
        let listen = |guid| unsafe {
            RegisterPowerSettingNotification(HANDLE(hwnd.0), guid, DEVICE_NOTIFY_WINDOW_HANDLE).map(|h| Owned::new(h))
        };
        Ok(Self { _power: listen(&GUID_ACDC_POWER_SOURCE)?, _level: listen(&GUID_BATTERY_PERCENTAGE_REMAINING)? })
    }
}

#[derive(Default)]
pub struct Alert {
    index: u8,
    watch: Option<Watch>,
    armed: bool,
}
fn path() -> Option<std::path::PathBuf> {
    Some(rimepilot_hardware::settings::path()?.with_file_name("battery-reminder-v1"))
}
impl Alert {
    pub fn index(&self) -> u8 {
        self.index
    }
    pub fn load(&mut self, tray: &Tray) {
        if let Some([i]) = path().and_then(|p| std::fs::read(p).ok()).as_deref() {
            self.change(tray, *i, false);
        }
    }
    pub fn change(&mut self, tray: &Tray, index: u8, save: bool) -> bool {
        if usize::from(index) >= TARGETS.len() {
            return false;
        }
        let watch = if index == 0 {
            None
        } else {
            let Ok(listener) = tray.watch_power() else { return false };
            Some(listener)
        };
        if save {
            let Some(file) = path() else { return false };
            if std::fs::create_dir_all(file.parent().unwrap()).and_then(|_| std::fs::write(file, [index])).is_err() {
                return false;
            }
        }
        self.index = index;
        self.watch = watch;
        self.armed = false;
        if index != 0 {
            self.crossing(rimepilot_hardware::system::power_status());
        }
        true
    }
    // Only a rising edge counts. Arming while already above the target stays silent.
    fn crossing(&mut self, (ac, percent): (bool, Option<u8>)) -> Option<u8> {
        let target = TARGETS[self.index as usize];
        let value = percent?;
        if value < target {
            self.armed = true;
        } else if ac && target > 0 && std::mem::take(&mut self.armed) {
            return Some(target);
        }
        None
    }
    pub fn update(&mut self, tray: &Tray, fa: bool) {
        if self.watch.is_some() {
            if let Some(target) = self.crossing(rimepilot_hardware::system::power_status()) {
                tray.remind(fa, target);
            }
        }
    }
}

#[test]
#[ignore = "requires a Windows desktop, no preferences or notifications"]
fn windows_power_listener_lifetime() {
    let tray = crate::tray::Tray::create(true).unwrap();
    let mut alert = Alert::default();
    for i in [2, 1, 3, 0] {
        assert!(alert.change(&tray, i, false));
        assert_eq!(alert.watch.is_some(), i != 0);
    }
}

#[test]
fn silent_above_target_then_once_each_crossing_on_ac() {
    let mut alert = Alert { index: 2, ..Default::default() };
    for (ac, level, expected) in [
        (true, Some(91), None),
        (false, Some(74), None),
        (true, None, None),
        (true, Some(82), Some(80)),
        (true, Some(82), None),
        (true, Some(79), None),
        (true, Some(80), Some(80)),
    ] {
        assert_eq!(alert.crossing((ac, level)), expected);
    }
    assert!(TARGETS.iter().enumerate().all(|(i, _)| crate::session::Settings::decode(CODES.start + i).is_none()));
}
