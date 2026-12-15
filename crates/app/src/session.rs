//! Non-elevated, validated preferences shared by the tray and dashboard.
use std::io::{self, Read, Write};

pub const PARKED: u8 = 63;
pub const RESIDENT: u16 = u16::MAX;
pub const RESUMED: u16 = u16::MAX - 1;
pub const CONTROL: u16 = u16::MAX - 2;
pub const DETACH: u16 = u16::MAX - 3;
pub const REPLY: u8 = 0xfe;

// Keep the existing scalar protocol for window commands and preferences. Only
// inherited pipes carry these bounded frames, never tray window messages.
const FRAME_LIMIT: usize = 32768;
pub fn frame(tag: &[u8], data: &serde_json::Value) -> io::Result<Vec<u8>> {
    let mut bytes = tag.to_vec();
    bytes.extend([0, 0]);
    serde_json::to_writer(&mut bytes, data)?;
    let len = bytes.len() - tag.len() - 2;
    if len > FRAME_LIMIT {
        return Err(io::ErrorKind::InvalidData.into());
    }
    bytes[tag.len()..tag.len() + 2].copy_from_slice(&(len as u16).to_le_bytes());
    Ok(bytes)
}

pub fn read_frame(input: &mut impl Read) -> io::Result<serde_json::Value> {
    let mut size = [0; 2];
    input.read_exact(&mut size)?;
    let len = usize::from(u16::from_le_bytes(size));
    if !(1..=FRAME_LIMIT).contains(&len) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut bytes = vec![0; len];
    input.read_exact(&mut bytes)?;
    Ok(serde_json::from_slice(&bytes)?)
}

pub fn request(key: &str, arg: &serde_json::Value) -> bool {
    send_frame(CONTROL, &serde_json::json!([key, arg]))
}

pub fn send_frame(tag: u16, data: &serde_json::Value) -> bool {
    let Ok(bytes) = frame(&tag.to_le_bytes(), data) else { return false };
    let mut out = io::stdout().lock();
    out.write_all(&bytes).and_then(|_| out.flush()).is_ok()
}

pub fn notify(code: u16) {
    let mut out = io::stdout().lock();
    let _ = out.write_all(&code.to_le_bytes()).and_then(|_| out.flush());
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    pub fa: bool,
    pub motion: u8,
    pub long: bool,
    pub theme: u8,
    pub close_tray: bool,
    pub minimize_tray: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self { fa: false, motion: 0, long: false, theme: 6, close_tray: false, minimize_tray: false }
    }
}

impl Settings {
    pub fn parse() -> Self {
        let saved = if flag("--managed") || flag("--benchmark") || flag("--dashboard") {
            Self::default()
        } else {
            Self::load().unwrap_or_else(|| Self { fa: crate::login::setup_farsi(), ..Self::default() })
        };
        let theme = std::env::args_os()
            .find_map(|arg| arg.to_str()?.strip_prefix("--theme=")?.parse::<u8>().ok())
            .filter(|n| *n < 7)
            .unwrap_or(saved.theme);
        Self {
            fa: flag("--fa") || saved.fa,
            motion: if flag("--light") {
                2
            } else if flag("--standard") {
                1
            } else if flag("--smooth") {
                0
            } else {
                saved.motion
            },
            long: flag("--5m") || saved.long,
            theme,
            close_tray: flag("--close-tray") || saved.close_tray,
            minimize_tray: flag("--minimize-tray") || saved.minimize_tray,
        }
    }

    fn load() -> Option<Self> {
        let path = Self::path()?;
        if let Ok(bytes) = std::fs::read(&path) {
            return Self::decode(u16::from_le_bytes(bytes.try_into().ok()?).into());
        }
        let legacy = std::fs::read(path.with_file_name("slint-v1.bin")).ok()?;
        let [flags] = legacy[..] else { return None };
        Self::decode(flags.into())
    }

    fn path() -> Option<std::path::PathBuf> {
        rimepilot_hardware::settings::path().map(|p| p.with_file_name("slint-v2.bin"))
    }

    pub fn save(self) -> io::Result<()> {
        let path = Self::path().ok_or(io::ErrorKind::NotFound)?;
        std::fs::create_dir_all(path.parent().unwrap())?;
        std::fs::write(path, self.flags().to_le_bytes())
    }

    pub fn decode(flags: usize) -> Option<Self> {
        (flags < 512 && flags & 258 != 258 && (flags & 63) < 56).then_some(Self {
            fa: flags & 1 != 0,
            motion: if flags & 2 != 0 {
                2
            } else if flags & 256 != 0 {
                1
            } else {
                0
            },
            long: flags & 4 != 0,
            theme: ((flags >> 3) & 7) as u8,
            close_tray: flags & 64 != 0,
            minimize_tray: flags & 128 != 0,
        })
    }

    fn flags(self) -> u16 {
        self.fa as u16
            | u16::from(self.motion == 2) << 1
            | u16::from(self.motion == 1) << 8
            | (self.long as u16) << 2
            | u16::from(self.theme) << 3
            | (self.close_tray as u16) << 6
            | (self.minimize_tray as u16) << 7
    }

    pub fn publish(self) {
        notify(self.flags());
    }
}

pub fn flag(name: &str) -> bool {
    std::env::args_os().any(|arg| arg == name)
}

// An inherited pipe, never a socket or a command interpreter. EOF closes the child.
pub fn commands(mut handle: impl FnMut(u8) -> bool + Send + 'static) {
    listen(move |code, data| data.is_none() && handle(code));
}

pub fn listen(mut handle: impl FnMut(u8, Option<serde_json::Value>) -> bool + Send + 'static) {
    std::thread::spawn(move || {
        let mut input = io::stdin().lock();
        let mut code = [0];
        while input.read_exact(&mut code).is_ok() {
            let data = if code[0] == REPLY {
                let Ok(value) = read_frame(&mut input) else { break };
                Some(value)
            } else {
                None
            };
            if !handle(code[0], data) {
                return;
            }
        }
        handle(b'q', None);
    });
}

#[test]
fn preferences_round_trip_without_accepting_unrelated_messages() {
    assert_eq!(Settings::default().flags(), 48);
    for flags in (0..512).filter(|v| v & 63 < 56 && v & 258 != 258) {
        assert_eq!(Settings::decode(flags).unwrap().flags() as usize, flags);
    }
    assert_eq!(Settings::decode(2).unwrap().motion, 2);
    assert!(Settings::decode(258).is_none());
    assert!(Settings::decode(RESIDENT as usize).is_none());
    assert!(Settings::decode(PARKED as usize).is_none());
}

#[test]
fn control_frames_coexist_with_preferences_and_window_commands() {
    use serde_json::json;
    assert!(Settings::decode(CONTROL.into()).is_none());
    let request = json!(["rules", ["بازی.exe", 0]]);
    let response = json!({"state":{"game":"eco"}});
    let mut buffer = frame(&CONTROL.to_le_bytes(), &request).unwrap();
    buffer.extend(RESIDENT.to_le_bytes());
    buffer.extend(frame(&[REPLY], &response).unwrap());
    buffer.push(b'q');
    let mut input = buffer.as_slice();
    let mut tag = [0; 2];
    input.read_exact(&mut tag).unwrap();
    assert_eq!(u16::from_le_bytes(tag), CONTROL);
    assert_eq!(read_frame(&mut input).unwrap(), request);
    input.read_exact(&mut tag).unwrap();
    assert_eq!(u16::from_le_bytes(tag), RESIDENT);
    assert_eq!(input[0], REPLY);
    input = &input[1..];
    assert_eq!(read_frame(&mut input).unwrap(), response);
    assert_eq!(input, b"q");
}

#[test]
fn invalid_or_truncated_frames_fail_closed() {
    for mut bytes in [&[0, 0][..], &[255, 255], &[1, 0, 255], &[3, 0, b'[', b']'], &[2]] {
        assert!(read_frame(&mut bytes).is_err());
    }
    assert!(frame(&[REPLY], &serde_json::Value::String("x".repeat(FRAME_LIMIT))).is_err());
}
