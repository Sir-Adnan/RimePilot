//! Temporary display modes, scoped to the same active laptop panel.
use rimepilot_hardware::wmi::panel::Panel;
use windows::{
    core::PCWSTR,
    Win32::{
        Graphics::Gdi::{
            ChangeDisplaySettingsExW, EnumDisplayDevicesW, EnumDisplaySettingsW, CDS_TEST, CDS_TYPE, DEVMODEW,
            DISPLAY_DEVICEW, DISPLAY_DEVICE_ACTIVE, DISPLAY_DEVICE_MIRRORING_DRIVER, DISPLAY_DEVICE_REMOTE,
            DISP_CHANGE_SUCCESSFUL, DM_DISPLAYFREQUENCY, ENUM_CURRENT_SETTINGS, ENUM_DISPLAY_SETTINGS_MODE,
        },
        UI::WindowsAndMessaging::{GetSystemMetrics, SM_REMOTESESSION},
    },
};

#[derive(PartialEq, Eq)]
pub(super) struct Identity {
    instance: String,
    device: [u16; 32],
    layout: (u32, u32, u32, u32, u32),
}

fn single(parent: PCWSTR) -> Option<DISPLAY_DEVICEW> {
    let mut found = None;
    for i in 0..32 {
        let mut d = DISPLAY_DEVICEW { cb: size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
        if !unsafe { EnumDisplayDevicesW(parent, i, &raw mut d, 0) }.as_bool() {
            return found;
        }
        if d.StateFlags.contains(DISPLAY_DEVICE_ACTIVE) {
            if found.is_some() || (d.StateFlags & (DISPLAY_DEVICE_MIRRORING_DRIVER | DISPLAY_DEVICE_REMOTE)).0 != 0 {
                return None;
            }
            found = Some(d);
        }
    }
    None
}

fn mode(device: &[u16; 32], id: ENUM_DISPLAY_SETTINGS_MODE) -> Option<DEVMODEW> {
    let mut m = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
    unsafe { EnumDisplaySettingsW(PCWSTR(device.as_ptr()), id, &raw mut m) }.as_bool().then_some(m)
}

fn layout(m: &DEVMODEW) -> (u32, u32, u32, u32, u32) {
    // These are the display (not printer) members of DEVMODE.
    unsafe {
        (
            m.dmPelsWidth,
            m.dmPelsHeight,
            m.dmBitsPerPel,
            m.Anonymous1.Anonymous2.dmDisplayOrientation.0,
            m.Anonymous2.dmDisplayFlags,
        )
    }
}

pub(super) struct Screen {
    panel: Panel,
    pub identity: Identity,
}

impl Screen {
    pub fn open() -> Option<Self> {
        if unsafe { GetSystemMetrics(SM_REMOTESESSION) } != 0 {
            return None;
        }
        let device = single(PCWSTR::null())?.DeviceName;
        let monitor = single(PCWSTR(device.as_ptr()))?;
        let panel = Panel::open().ok()?;
        let instance = panel.identity();
        let id = String::from_utf16_lossy(&monitor.DeviceID);
        if !id.split('\\').nth(1)?.eq_ignore_ascii_case(instance.split('\\').nth(1)?) {
            return None;
        }
        let layout = layout(&mode(&device, ENUM_CURRENT_SETTINGS)?);
        Some(Self { panel, identity: Identity { instance, device, layout } })
    }

    pub fn light(&self) -> Option<(u8, Vec<u8>)> {
        self.panel.brightness().ok()
    }

    pub fn set_light(&self, from: u8, to: u8) -> bool {
        self.panel.change(from, to).is_ok()
    }

    pub fn hz(&self) -> Option<u32> {
        let m = mode(&self.identity.device, ENUM_CURRENT_SETTINGS)?;
        (layout(&m) == self.identity.layout && m.dmDisplayFrequency > 1).then_some(m.dmDisplayFrequency)
    }

    fn supports(&self, hz: u32) -> bool {
        for i in 0..1024 {
            let Some(m) = mode(&self.identity.device, ENUM_DISPLAY_SETTINGS_MODE(i)) else { return false };
            if m.dmDisplayFrequency == hz && layout(&m) == self.identity.layout {
                return true;
            }
        }
        false
    }

    pub fn set_hz(&self, from: u32, to: u32) -> bool {
        if !self.supports(to) || !self.supports(from) || self.hz() != Some(from) {
            return false;
        }
        let device = PCWSTR(self.identity.device.as_ptr());
        let request = DEVMODEW {
            dmSize: size_of::<DEVMODEW>() as u16,
            dmDisplayFrequency: to,
            dmFields: DM_DISPLAYFREQUENCY,
            ..Default::default()
        };
        let change = |flags| unsafe {
            ChangeDisplaySettingsExW(device, Some(&raw const request), None, flags, None) == DISP_CHANGE_SUCCESSFUL
        };
        change(CDS_TEST) && self.hz() == Some(from) && change(CDS_TYPE(0))
    }
}

#[test]
#[ignore = "reads local display capabilities without a mode test or write"]
fn panel_inventory() {
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.ok().unwrap();
    if let Some(screen) = Screen::open() {
        println!(
            "Embedded panel: {:?} Hz, 60Hz={}, brightness={:?}",
            screen.hz(),
            screen.supports(60),
            screen.light().map(|(v, levels)| (v, levels.len()))
        );
    } else {
        println!("No unique embedded panel");
    }
    unsafe { CoUninitialize() };
}
