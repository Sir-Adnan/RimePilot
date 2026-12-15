//! Optional PT515-51 tray shortcut. No hook, key logging or firmware access.
use rimepilot_hardware::protocol::is_predator_key;
use std::time::{Duration, Instant};
use windows::Win32::{
    Foundation::{HWND, LPARAM},
    UI::{
        Input::*,
        WindowsAndMessaging::{RI_KEY_BREAK, RI_KEY_E0},
    },
};

pub fn register(hwnd: HWND, enable: bool) -> windows::core::Result<()> {
    let keyboard = RAWINPUTDEVICE {
        usUsagePage: 1,
        usUsage: 6,
        dwFlags: if enable { RIDEV_INPUTSINK } else { RIDEV_REMOVE },
        hwndTarget: if enable { hwnd } else { HWND::default() },
    };
    unsafe { RegisterRawInputDevices(&[keyboard], size_of::<RAWINPUTDEVICE>() as u32) }
}

// Consume the opaque WM_INPUT handle synchronously, before DefWindowProc.
// Only a matching button edge can leave this function.
pub fn button_edge(lp: LPARAM) -> Option<bool> {
    let mut raw = RAWINPUT::default();
    let mut bytes = size_of::<RAWINPUT>() as u32;
    let n = unsafe {
        GetRawInputData(
            HRAWINPUT(lp.0 as _),
            RID_INPUT,
            Some((&raw mut raw).cast()),
            &mut bytes,
            size_of::<RAWINPUTHEADER>() as u32,
        )
    };
    if n == u32::MAX
        || (n as usize) < size_of::<RAWINPUTHEADER>() + size_of::<RAWKEYBOARD>()
        || raw.header.dwType != RIM_TYPEKEYBOARD.0
    {
        return None;
    }
    let key = unsafe { raw.data.keyboard };
    let flags = u32::from(key.Flags);
    is_predator_key(key.MakeCode, flags & RI_KEY_E0 != 0, key.VKey).then_some(flags & RI_KEY_BREAK == 0)
}

#[derive(Default)]
pub struct Button {
    held: bool,
    pressed: Option<Instant>,
}

impl Button {
    pub fn edge(&mut self, down: bool, now: Instant) -> bool {
        let pressed = down && !self.held;
        self.held = down;
        if pressed {
            self.pressed = Some(now);
        }
        pressed
    }
    pub fn echo(&self, now: Instant) -> bool {
        self.pressed.is_some_and(|last| now.saturating_duration_since(last) < Duration::from_millis(2500))
    }
}

#[test]
fn suppresses_repeat_and_external_launcher_echo_only() {
    let mut button = Button::default();
    let t = Instant::now();
    assert!(!button.echo(t));
    assert!(button.edge(true, t));
    assert!(!button.edge(true, t));
    assert!(!button.edge(false, t));
    assert!(button.echo(t + Duration::from_secs(1)));
    assert!(!button.echo(t + Duration::from_millis(2500)));
    assert!(button.edge(true, t + Duration::from_millis(150)));
}

// Separate from appearance preferences. Inspection launches also publish those.
pub const ENABLE: u16 = u16::MAX - 2;
pub const DISABLE: u16 = u16::MAX - 3;
fn preference() -> Option<std::path::PathBuf> {
    rimepilot_hardware::settings::path().map(|p| p.with_file_name("pt515-51-key-v1"))
}
pub fn saved() -> bool {
    preference()
        .is_some_and(|p| std::fs::metadata(&p).is_ok_and(|m| m.len() == 1) && std::fs::read(p).is_ok_and(|b| b == [1]))
}
pub fn save(on: bool) -> bool {
    let Some(path) = preference() else {
        return false;
    };
    std::fs::create_dir_all(path.parent().unwrap()).and_then(|_| std::fs::write(path, [u8::from(on)])).is_ok()
}
pub fn change(active: &mut bool, want: bool, register: impl Fn(bool) -> bool, persist: impl Fn(bool) -> bool) -> bool {
    let previous = *active;
    if previous != want && !register(want) {
        return false;
    }
    *active = want;
    if persist(want) {
        return true;
    }
    if previous != want && register(previous) {
        *active = previous;
    }
    false
}

#[test]
fn failed_registration_or_save_keeps_previous_listener() {
    let mut key = false;
    assert!(!change(&mut key, true, |_| false, |_| panic!()));
    assert!(!key);
    assert!(!change(&mut key, true, |_| true, |_| false));
    assert!(!key);
    assert!(change(&mut key, true, |on| on, |on| on));
    assert!(key);
    assert!(change(&mut key, false, |on| !on, |on| !on));
    assert!(!key);
}
