//! Optional current-user registration. Never change another installation's entry.
use crate::session::flag;
use rimepilot_hardware::broker::Startup;
use std::{os::windows::ffi::OsStrExt, path::Path};
use windows::{
    core::{w, PCWSTR},
    Win32::{Foundation::ERROR_FILE_NOT_FOUND, System::Registry::*},
};

const RUN: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const NAME: PCWSTR = w!("RimePilot.Slint");

// Keep control opt-in in the same Run value as tray startup. Disabling
// sign-in cannot leave a separate automatic-control preference behind.
const ARGS: [&str; 5] = ["", "--hidden", "--hidden --auto-ac", "--hidden --auto-control", "--hidden --last-ac"];
pub const LAST_MODE: i32 = ARGS.len() as i32 - 1;

fn command(path: &Path, mode: i32) -> Option<Vec<u16>> {
    if !path.is_absolute() {
        return None;
    }
    let mut value = vec![34];
    value.extend(path.as_os_str().encode_wide());
    if value[1..].iter().any(|c| matches!(c, 0 | 34)) {
        return None;
    }
    let args = ARGS.get(usize::try_from(mode).ok()?).filter(|args| !args.is_empty())?;
    value.extend(format!("\" {args}\0").encode_utf16());
    (value.len() <= 260).then_some(value)
}

pub fn setup_farsi() -> bool {
    if cfg!(test) || rimepilot_hardware::broker::service::portable() {
        return false;
    }
    let mut language = [0u16; 3];
    let mut bytes = size_of_val(&language) as u32;
    // The setup choice only supplies a default for users without saved preferences.
    unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!("Software\\RimePilot\\Setup"),
            w!("Language"),
            RRF_RT_REG_SZ,
            None,
            Some(language.as_mut_ptr().cast()),
            Some(&mut bytes),
        )
    }
    .is_ok()
        && language == [102, 97, 0]
}

fn allowed() -> bool {
    flag("--managed") && !flag("--benchmark") && !flag("--inspect") && !cfg!(test)
}

fn identify(path: &Path, data: &[u16]) -> Option<i32> {
    (1..=LAST_MODE).find(|&mode| command(path, mode).as_deref() == Some(data))
}

fn read(path: &Path) -> Option<i32> {
    let mut buf = [0u16; 260];
    let mut bytes = size_of_val(&buf) as u32;
    // SAFETY: the length is in bytes and includes room for the string terminator.
    let code = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, RUN, NAME, RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr().cast()), Some(&mut bytes))
    };
    if code == ERROR_FILE_NOT_FOUND {
        return Some(0);
    }
    code.ok().ok()?;
    if !bytes.is_multiple_of(2) {
        return None;
    }
    identify(path, buf.get(..bytes as usize / 2)?)
}

fn matches_launch(mode: i32, args: &[std::ffi::OsString]) -> Option<Startup> {
    let policy = match mode {
        2 => Startup::AutoAc,
        3 => Startup::AutoAlways,
        4 => Startup::LastAc,
        _ => return None,
    };
    args.iter().eq(ARGS[mode as usize].split_ascii_whitespace()).then_some(policy)
}

pub fn sign_in() -> Option<Startup> {
    if cfg!(test) || !(flag("--auto-ac") || flag("--auto-control") || flag("--last-ac")) {
        return None;
    }
    let path = std::env::current_exe().ok()?;
    matches_launch(read(&path)?, &std::env::args_os().skip(1).collect::<Vec<_>>())
}

pub fn registration(change: Option<i32>) -> Option<i32> {
    if !allowed() {
        return None;
    }
    let path = std::env::current_exe().ok()?;
    let enabled = read(&path)?;
    let Some(want) = change.filter(|v| *v != enabled) else { return Some(enabled) };
    // SAFETY: fixed key and value names. Only write the quoted path of this
    // running executable, with fixed arguments. No user-supplied command line.
    unsafe {
        if want != 0 {
            let value = command(&path, want)?;
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                RUN,
                NAME,
                REG_SZ.0,
                Some(value.as_ptr().cast()),
                size_of_val(value.as_slice()) as u32,
            )
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, NAME)
        }
    }
    .ok()
    .ok()?;
    read(&path).filter(|v| *v == want)
}

#[test]
fn login_is_quoted_limited_and_disabled_in_tests() {
    let value = command(Path::new(r"C:\Program Files\رایم\app.exe"), 1).unwrap();
    assert_eq!(String::from_utf16(&value).unwrap(), "\"C:\\Program Files\\رایم\\app.exe\" --hidden\0");
    assert!(command(Path::new("x.exe"), 1).is_none());
    assert!(command(Path::new("C:\\foo\".exe"), 1).is_none());
    assert!(command(Path::new(&format!("C:\\{}.exe", "x".repeat(256))), 1).is_none());
    assert_eq!(registration(Some(3)), None);
    assert_eq!(sign_in(), None);
}

#[test]
fn command_line_alone_never_opts_in_to_control() {
    let path = Path::new(r"C:\Program Files\RimePilot\RimePilot.exe");
    for mode in 1..=LAST_MODE {
        let v = command(path, mode).unwrap();
        assert_eq!(identify(path, &v), Some(mode));
        assert_eq!(identify(Path::new(r"D:\RimePilot.exe"), &v), None);
        let mut args: Vec<_> = ARGS[mode as usize].split_ascii_whitespace().map(std::ffi::OsString::from).collect();
        for other in 0..=LAST_MODE {
            assert_eq!(
                matches_launch(other, &args),
                if other == mode {
                    [None, None, Some(Startup::AutoAc), Some(Startup::AutoAlways), Some(Startup::LastAc)][mode as usize]
                } else {
                    None
                }
            );
        }
        args.push("--inspect".into());
        assert_eq!(matches_launch(mode, &args), None);
    }
}
