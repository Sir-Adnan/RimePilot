//! Demand-start, one approved desktop per service process. Never enumerate
//! sessions or accept a caller-provided image, command line or file name.
use crate::pipe;
use std::{
    ffi::OsString,
    fs::File,
    io,
    os::windows::{ffi::OsStringExt, io::AsRawHandle},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use windows::{
    core::{w, Owned, HSTRING, PCWSTR, PWSTR},
    Win32::{
        Foundation::{LocalFree, ERROR_SERVICE_DOES_NOT_EXIST, HANDLE, HLOCAL, WAIT_TIMEOUT},
        Security::{
            Authorization::ConvertSidToStringSidW, GetTokenInformation, TokenUser, TOKEN_DUPLICATE, TOKEN_IMPERSONATE,
            TOKEN_QUERY, TOKEN_USER,
        },
        System::{
            Com::CoTaskMemFree,
            Pipes::GetNamedPipeClientProcessId,
            RemoteDesktop::{ProcessIdToSessionId, WTSGetActiveConsoleSessionId},
            Services::*,
            Threading::{
                GetCurrentProcess, OpenProcess, OpenProcessToken, WaitForSingleObject,
                PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
            },
        },
        UI::Shell::{FOLDERID_ProgramFiles, FOLDERID_RoamingAppData, SHGetKnownFolderPath, KF_FLAG_DONT_VERIFY},
    },
};

pub const NAME: PCWSTR = w!("RimePilotControl");
const APP: &str = "RimePilot.exe";
const SERVICE: &str = "RimePilotService.exe";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status {
    Absent,
    OtherCopy,
    Ready,
    Busy,
    Unavailable,
}

fn allow(ok: bool) -> io::Result<()> {
    ok.then_some(()).ok_or_else(|| io::ErrorKind::PermissionDenied.into())
}

fn folder(user: Option<HANDLE>) -> io::Result<PathBuf> {
    let id = if user.is_some() { FOLDERID_RoamingAppData } else { FOLDERID_ProgramFiles };
    unsafe {
        let path = SHGetKnownFolderPath(&id, KF_FLAG_DONT_VERIFY, user)?;
        let result = PathBuf::from(OsString::from_wide(path.as_wide()));
        CoTaskMemFree(Some(path.0.cast()));
        allow(result.is_absolute())?;
        Ok(result)
    }
}

fn directory() -> io::Result<PathBuf> {
    let root = folder(None)?.join("RimePilot");
    for path in [&root, &root.join(APP), &root.join(SERVICE)] {
        let mut expected = OsString::from(r"\\?\");
        expected.push(path);
        allow(path.canonicalize()?.as_os_str() == expected)?;
    }
    Ok(root)
}

fn sid(token: HANDLE) -> io::Result<String> {
    let mut buffer = [0u64; 32];
    let mut len = 0;
    unsafe {
        GetTokenInformation(token, TokenUser, Some(buffer.as_mut_ptr().cast()), 256, &raw mut len)?;
        let user = buffer.as_ptr().cast::<TOKEN_USER>().read();
        let mut text = PWSTR::null();
        ConvertSidToStringSidW(user.User.Sid, &raw mut text)?;
        let result = text.to_string();
        let _ = LocalFree(Some(HLOCAL(text.0.cast())));
        result.map_err(io::Error::other)
    }
}

/// Distribution marker only. It never grants access to the installed service.
#[must_use]
pub fn portable() -> bool {
    let (Ok(exe), Ok(base)) = (std::env::current_exe(), folder(None)) else { return false };
    !exe.starts_with(base.join("RimePilot")) && exe.with_file_name("RimePilot.portable").is_file()
}

pub(crate) fn console(pid: u32) -> io::Result<u32> {
    let mut session = 0;
    unsafe {
        ProcessIdToSessionId(pid, &raw mut session)?;
        allow(session != 0 && session != u32::MAX && session == WTSGetActiveConsoleSessionId())?;
    }
    Ok(session)
}

fn open() -> windows::core::Result<Owned<SC_HANDLE>> {
    unsafe {
        let manager = Owned::new(OpenSCManagerW(None, None, SC_MANAGER_CONNECT)?);
        Ok(Owned::new(OpenServiceW(*manager, NAME, SERVICE_QUERY_STATUS | SERVICE_QUERY_CONFIG | SERVICE_START)?))
    }
}

fn query(handle: SC_HANDLE) -> io::Result<SERVICE_STATUS_PROCESS> {
    let mut data = SERVICE_STATUS_PROCESS::default();
    let mut len = 0;
    unsafe {
        let bytes = std::slice::from_raw_parts_mut((&raw mut data).cast(), size_of::<SERVICE_STATUS_PROCESS>());
        QueryServiceStatusEx(handle, SC_STATUS_PROCESS_INFO, Some(bytes), &raw mut len)?;
    }
    Ok(data)
}

fn restricted_privileges(mut list: &[u16]) -> bool {
    let mut notify = false;
    let mut impersonate = false;
    while let Some(end) = list.iter().position(|&word| word == 0) {
        let name = &list[..end];
        if name.is_empty() {
            return notify && impersonate;
        }
        if !notify && name.iter().copied().eq("SeChangeNotifyPrivilege".encode_utf16()) {
            notify = true;
        } else if !impersonate && name.iter().copied().eq("SeImpersonatePrivilege".encode_utf16()) {
            impersonate = true;
        } else {
            return false;
        }
        list = &list[end + 1..];
    }
    false
}

fn verify_privileges(handle: SC_HANDLE) -> io::Result<()> {
    // SCM returns a pointer into this aligned buffer. Bound the full MULTI_SZ
    // before inspecting it, including both terminating zeroes.
    let mut storage = [u64::MAX; 1024];
    let mut len = 0;
    unsafe {
        let raw = storage.as_mut_ptr();
        let bytes = std::slice::from_raw_parts_mut(raw.cast(), size_of_val(&storage));
        QueryServiceConfig2W(handle, SERVICE_CONFIG_REQUIRED_PRIVILEGES_INFO, Some(bytes), &raw mut len)?;
        let names = (*raw.cast::<SERVICE_REQUIRED_PRIVILEGES_INFOW>()).pmszRequiredPrivileges.0;
        let offset = (names as usize).wrapping_sub(raw as usize);
        allow(
            offset >= size_of::<SERVICE_REQUIRED_PRIVILEGES_INFOW>()
                && offset < size_of_val(&storage)
                && offset.is_multiple_of(2),
        )?;
        let words = std::slice::from_raw_parts(raw.cast::<u16>(), size_of_val(&storage) / 2);
        allow(restricted_privileges(&words[offset / 2..]))
    }
}

fn check(handle: SC_HANDLE) -> io::Result<Status> {
    let dir = directory()?;
    if std::env::current_exe()? != dir.join(APP) {
        return Ok(Status::OtherCopy);
    }
    console(std::process::id())?;
    let token = pipe::token(unsafe { GetCurrentProcess() })?;
    allow(!pipe::token_elevated(*token)?)?;
    verify_config(handle, &dir, &sid(*token)?)?;
    Ok(if query(handle)?.dwCurrentState == SERVICE_STOPPED { Status::Ready } else { Status::Busy })
}

// Both sides verify the same SCM registration before opening a session.
fn verify_config(handle: SC_HANDLE, dir: &Path, owner: &str) -> io::Result<()> {
    let expected = format!("\"{}\" --owner {owner}", dir.join(SERVICE).display());
    let mut buffer = [0u64; 1024];
    let mut len = 0;
    unsafe {
        let config = buffer.as_mut_ptr().cast::<QUERY_SERVICE_CONFIGW>();
        QueryServiceConfigW(handle, Some(config), 8192, &raw mut len)?;
        let c = &*config;
        allow(
            c.dwServiceType == SERVICE_WIN32_OWN_PROCESS
                && c.dwStartType == SERVICE_DEMAND_START
                && !c.lpBinaryPathName.is_null()
                && c.lpBinaryPathName.to_string().map_err(io::Error::other)? == expected
                && !c.lpServiceStartName.is_null()
                && c.lpServiceStartName.to_string().map_err(io::Error::other)? == "LocalSystem",
        )?;
    }
    verify_privileges(handle)
}

/// Only used on explicit status checks or while preparing confirmation.
pub fn status() -> Status {
    match open() {
        Ok(handle) => check(*handle).unwrap_or(Status::Unavailable),
        Err(e) if e.code() == ERROR_SERVICE_DOES_NOT_EXIST.to_hresult() => Status::Absent,
        Err(_) => Status::Unavailable,
    }
}

fn pinned(status: &SERVICE_STATUS_PROCESS, pipe_pid: u32) -> bool {
    status.dwCurrentState == SERVICE_RUNNING && pipe_pid != 0 && status.dwProcessId == pipe_pid
}

fn channel(pid: u32) -> String {
    format!(r"\\.\pipe\RimePilot-Control-v1-{pid}")
}

pub(crate) fn launch() -> io::Result<File> {
    let handle = open()?;
    allow(check(*handle)? == Status::Ready)?;
    let pid = std::process::id();
    let file = pipe::create_named(&channel(pid))?;
    let arg = HSTRING::from(pid.to_string());
    unsafe {
        StartServiceW(*handle, Some(&[PCWSTR(arg.as_ptr())]))?;
    }
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(12) {
        let status = query(*handle)?;
        match status.dwCurrentState {
            SERVICE_START_PENDING => (),
            SERVICE_RUNNING if status.dwProcessId != 0 => {
                let mut id = 0;
                if unsafe { GetNamedPipeClientProcessId(HANDLE(file.as_raw_handle()), &raw mut id) }.is_ok() && id != 0
                {
                    allow(pinned(&status, id) && pinned(&query(*handle)?, id))?;
                    return Ok(file);
                }
            }
            _ => break,
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    Err(io::ErrorKind::TimedOut.into())
}

/// Kept on the service controller thread. The peer handle pins the PID.
pub struct Desktop {
    peer: Owned<HANDLE>,
    token: Owned<HANDLE>,
    session: u32,
    data: PathBuf,
}

impl Desktop {
    pub fn connected(&self) -> bool {
        unsafe { self.session == WTSGetActiveConsoleSessionId() && WaitForSingleObject(*self.peer, 0) == WAIT_TIMEOUT }
    }
    pub fn user(&self) -> HANDLE {
        *self.token
    }
    pub fn app_data(&self) -> &Path {
        &self.data
    }
}

pub fn attach(pid: u32, owner: &str) -> io::Result<(File, Desktop)> {
    let dir = directory()?;
    allow(std::env::current_exe()? == dir.join(SERVICE))?;
    let me = pipe::token(unsafe { GetCurrentProcess() })?;
    allow(sid(*me)? == "S-1-5-18")?;
    let handle = open()?;
    verify_config(*handle, &dir, owner)?;
    allow(pinned(&query(*handle)?, std::process::id()))?;
    let peer = unsafe { Owned::new(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE, false, pid)?) };
    let session = console(pid)?;
    let image = PathBuf::from(OsString::from_wide(&pipe::image_path(*peer)?));
    allow(image == dir.join(APP))?;
    let mut token = Owned::default();
    unsafe {
        OpenProcessToken(*peer, TOKEN_QUERY | TOKEN_DUPLICATE | TOKEN_IMPERSONATE, &raw mut *token)?;
    }
    allow(!pipe::token_elevated(*token)? && sid(*token)? == owner)?;
    let file = pipe::verified_pipe(pid, &channel(pid), *peer)?;
    let data = folder(Some(*token))?;
    let desktop = Desktop { peer, token, session, data };
    allow(desktop.connected() && pinned(&query(*handle)?, std::process::id()))?;
    Ok((file, desktop))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn privileges_require_the_complete_expected_pair_only() {
        let valid = |s: &str| restricted_privileges(&s.encode_utf16().collect::<Vec<_>>());
        assert!(valid("SeImpersonatePrivilege\0SeChangeNotifyPrivilege\0\0"));
        assert!(valid("SeChangeNotifyPrivilege\0SeImpersonatePrivilege\0\0"));
        for bad in [
            "",
            "\0",
            "SeChangeNotifyPrivilege\0\0",
            "SeChangeNotifyPrivilege\0SeImpersonatePrivilege\0",
            "SeChangeNotifyPrivilege\0SeImpersonatePrivilege\0Extra\0\0",
        ] {
            assert!(!valid(bad));
        }
    }

    #[test]
    fn only_a_running_service_can_answer_for_its_process() {
        let mut status =
            SERVICE_STATUS_PROCESS { dwCurrentState: SERVICE_RUNNING, dwProcessId: 81, ..Default::default() };
        assert!(pinned(&status, 81));
        assert!(!pinned(&status, 0));
        assert!(!pinned(&status, 82));
        for state in [SERVICE_STOP_PENDING, SERVICE_STOPPED, SERVICE_START_PENDING] {
            status.dwCurrentState = state;
            assert!(!pinned(&status, 81));
        }
    }

    #[test]
    fn only_a_provisioned_pair_can_use_the_service() {
        assert_ne!(status(), Status::Ready);
        assert!(attach(std::process::id(), "S-1-5-18").is_err());
        assert_ne!(channel(4), channel(45));
        let token = pipe::token(unsafe { GetCurrentProcess() }).unwrap();
        assert!(sid(*token).unwrap().starts_with("S-1-"));
        assert!(folder(None).unwrap().is_absolute());
    }
}
