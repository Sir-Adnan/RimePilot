use windows::{
    core::{Owned, PWSTR},
    Win32::{
        Foundation::HWND,
        System::Threading::{
            OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
        },
        UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId},
    },
};
pub fn focus() -> (HWND, u32) {
    let mut pid = 0;
    unsafe {
        let window = GetForegroundWindow();
        GetWindowThreadProcessId(window, Some(&mut pid));
        (window, pid)
    }
}
pub fn matches(pid: u32, game: &str) -> bool {
    let mut path = [0u16; 2048];
    let mut size = path.len() as u32;
    unsafe {
        let Ok(raw) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return false;
        };
        let process = Owned::new(raw);
        if QueryFullProcessImageNameW(*process, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &mut size).is_err() {
            return false;
        }
    }
    String::from_utf16_lossy(&path[..size as usize]).rsplit('\\').next().is_some_and(|s| s.eq_ignore_ascii_case(game))
}
