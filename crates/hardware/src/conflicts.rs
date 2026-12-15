//! Local process snapshots. Only known utility labels and matched rule indices leave the scanner.
use crate::system::size_u32;
use windows::{
    core::Owned,
    Win32::{
        Foundation::ERROR_NO_MORE_FILES,
        System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
        },
    },
};

fn utility(exe: &str) -> Option<&'static str> {
    [
        ("PSSvc.exe", "PredatorSense"),
        ("PredatorSense.exe", "PredatorSense"),
        ("NitroSense.exe", "NitroSense"),
        ("AcerSense.exe", "AcerSense"),
        ("CareCenter.exe", "Acer Care Center"),
        ("FanControl.exe", "FanControl"),
        ("predator-lite.exe", "Rusty Predator"),
    ]
    .into_iter()
    .find_map(|(name, label)| name.eq_ignore_ascii_case(exe).then_some(label))
}

/// List known utilities without returning other process names.
///
/// # Errors
/// Returns a Windows error when the process list cannot be read.
pub fn active_tools() -> windows::core::Result<Vec<&'static str>> {
    let mut hits = Vec::new();
    scan(|_, exe| {
        if let Some(tool) = utility(exe) {
            if !hits.contains(&tool) {
                hits.push(tool);
            }
        }
    })?;
    Ok(hits)
}

/// Return the foreground match, then the current match, then the first running rule.
///
/// # Errors
/// Returns a Windows error on incomplete snapshots so callers can release temporary settings.
pub fn running_game(names: &[String], current: Option<usize>) -> windows::core::Result<Option<usize>> {
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    let mut foreground = 0;
    unsafe {
        GetWindowThreadProcessId(GetForegroundWindow(), Some(&raw mut foreground));
    }
    let mut best = None;
    scan(|pid, exe| {
        if let Some(i) = names.iter().position(|name| name.eq_ignore_ascii_case(exe)) {
            let priority = (pid != foreground, Some(i) != current, i);
            best = Some(best.map_or(priority, |prev| priority.min(prev)));
        }
    })?;
    Ok(best.map(|(_, _, i)| i))
}

// One scratch buffer per snapshot. Each UTF-16 code unit takes at most
// three UTF-8 bytes, including pairs that take four bytes together.
fn decode_name<'a>(wide: &[u16], scratch: &'a mut [u8]) -> Option<&'a str> {
    let mut end = 0;
    for ch in char::decode_utf16(wide.iter().copied().take_while(|&c| c != 0)) {
        let ch = ch.ok()?;
        end += ch.encode_utf8(scratch.get_mut(end..end + ch.len_utf8())?).len();
    }
    std::str::from_utf8(&scratch[..end]).ok()
}

fn scan(mut visit: impl FnMut(u32, &str)) -> windows::core::Result<()> {
    unsafe {
        let snapshot = Owned::new(CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)?);
        let mut entry = PROCESSENTRY32W { dwSize: size_u32::<PROCESSENTRY32W>(), ..Default::default() };
        Process32FirstW(*snapshot, &raw mut entry)?;
        let mut scratch = [0; 260 * 3];
        loop {
            if let Some(name) = decode_name(&entry.szExeFile, &mut scratch) {
                visit(entry.th32ProcessID, name);
            }
            if let Err(e) = Process32NextW(*snapshot, &raw mut entry) {
                if e.code() != ERROR_NO_MORE_FILES.to_hresult() {
                    return Err(e);
                }
                break;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn snapshot_names_reuse_storage_without_truncating_or_aliasing() {
        let mut scratch = [0; 780];
        for name in ["بازی 🎮.exe", "A.exe", &"界".repeat(260)] {
            let wide: Vec<_> = name.encode_utf16().chain([0, 0xd800]).collect();
            assert_eq!(decode_name(&wide, &mut scratch), Some(name));
        }
        assert!(decode_name(&[65, 0xd800, 0], &mut scratch).is_none());
        assert!(decode_name(&[0xffff], &mut scratch[..2]).is_none());
    }
    #[test]
    fn utility_hints_use_exact_case_insensitive_names() {
        assert_eq!(utility("PSSVC.EXE"), Some("PredatorSense"));
        assert_eq!(utility("FanControl.exe"), Some("FanControl"));
        assert_eq!(utility("UnknownFanControl.exe"), None);
        assert_eq!(utility("RimePilot.exe"), None);
        assert_eq!(utility("PSSvc.exe.tmp"), None);
    }
}
