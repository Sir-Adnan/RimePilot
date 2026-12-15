//! Optional current-user registration. Never change another installation's entry.
use crate::session::flag;
use std::{os::windows::ffi::OsStrExt, path::Path};
use windows::{
    core::{w, PCWSTR},
    Win32::{Foundation::ERROR_FILE_NOT_FOUND, System::Registry::*},
};

const RUN: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const NAME: PCWSTR = w!("RimePilot.Slint");

fn command(path: &Path) -> Option<Vec<u16>> {
    if !path.is_absolute() {
        return None;
    }
    let mut value = vec![34];
    value.extend(path.as_os_str().encode_wide());
    if value[1..].iter().any(|c| matches!(c, 0 | 34)) {
        return None;
    }
    value.extend("\" --hidden\0".encode_utf16());
    (value.len() <= 260).then_some(value)
}

fn allowed() -> bool {
    flag("--managed") && !flag("--benchmark") && !flag("--inspect") && !cfg!(test)
}

fn read(expected: &[u16]) -> Option<bool> {
    let mut buf = [0u16; 260];
    let mut bytes = size_of_val(&buf) as u32;
    // SAFETY: the length is in bytes and includes room for the string terminator.
    let code = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, RUN, NAME, RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr().cast()), Some(&mut bytes))
    };
    if code == ERROR_FILE_NOT_FOUND {
        return Some(false);
    }
    code.ok().ok()?;
    (bytes as usize == size_of_val(expected) && buf[..expected.len()] == *expected).then_some(true)
}

pub fn registration(change: Option<bool>) -> Option<bool> {
    if !allowed() {
        return None;
    }
    let value = command(&std::env::current_exe().ok()?)?;
    let enabled = read(&value)?;
    let Some(want) = change.filter(|v| *v != enabled) else { return Some(enabled) };
    // SAFETY: fixed key and value names. Only write the quoted path of this
    // running executable, with a single constant argument. No user arguments.
    unsafe {
        if want {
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
    read(&value).filter(|v| *v == want)
}

#[test]
fn login_is_quoted_limited_and_disabled_in_tests() {
    let value = command(Path::new(r"C:\Program Files\رایم\app.exe")).unwrap();
    assert_eq!(String::from_utf16(&value).unwrap(), "\"C:\\Program Files\\رایم\\app.exe\" --hidden\0");
    assert!(command(Path::new("x.exe")).is_none());
    assert!(command(Path::new("C:\\foo\".exe")).is_none());
    assert!(command(Path::new(&format!("C:\\{}.exe", "x".repeat(256)))).is_none());
    assert_eq!(registration(Some(true)), None);
}
