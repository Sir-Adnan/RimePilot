//! One local pipe per session. The UI owns the server and pins the runas child PID.
//! The elevated client disallows impersonation and verifies the server before accepting input.
use crate::system::size_u32;
use serde_json::Value;
use std::{
    fs::{File, OpenOptions},
    io::{self, Read, Write},
    os::windows::{
        fs::OpenOptionsExt,
        io::{AsRawHandle, FromRawHandle},
    },
    time::{Duration, Instant},
};
use windows::{
    core::{w, Owned, HSTRING, PWSTR},
    Win32::{
        Foundation::{HANDLE, WAIT_TIMEOUT},
        Security::{
            EqualSid, GetTokenInformation, TokenElevation, TokenUser, TOKEN_ELEVATION, TOKEN_QUERY, TOKEN_USER,
        },
        Storage::FileSystem::{
            FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX, SECURITY_IDENTIFICATION, SECURITY_SQOS_PRESENT,
        },
        System::{
            Pipes::{
                CreateNamedPipeW, GetNamedPipeClientProcessId, GetNamedPipeServerProcessId, PIPE_REJECT_REMOTE_CLIENTS,
            },
            Threading::{
                GetCurrentProcess, GetProcessId, OpenProcess, OpenProcessToken, QueryFullProcessImageNameW,
                WaitForSingleObject, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
            },
        },
        UI::Shell::{ShellExecuteExW, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW},
    },
};
const LIMIT: usize = 16384;
fn name(pid: u32) -> String {
    format!(r"\\.\pipe\RimePilot-v1-{pid}")
}
fn token(process: HANDLE) -> io::Result<Owned<HANDLE>> {
    let mut t = Owned::default();
    unsafe {
        OpenProcessToken(process, TOKEN_QUERY, &raw mut *t)?;
    }
    Ok(t)
}
pub(super) fn elevated() -> io::Result<bool> {
    unsafe {
        let t = token(GetCurrentProcess())?;
        let mut info = TOKEN_ELEVATION::default();
        let mut len = 0;
        GetTokenInformation(
            *t,
            TokenElevation,
            Some((&raw mut info).cast()),
            size_u32::<TOKEN_ELEVATION>(),
            &raw mut len,
        )?;
        Ok(info.TokenIsElevated != 0)
    }
}

fn image_path(process: HANDLE) -> io::Result<Vec<u16>> {
    let mut path = vec![0; 32768];
    let mut len = 32768;
    unsafe {
        QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &raw mut len)?;
    }
    path.truncate(len as usize);
    Ok(path)
}
fn same_user_and_image(pid: u32) -> io::Result<Owned<HANDLE>> {
    unsafe {
        let peer = Owned::new(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE, false, pid)?);
        let me = GetCurrentProcess();
        if image_path(*peer)? != image_path(me)? {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let mut users = [[0u64; 32]; 2];
        for (buf, process) in users.iter_mut().zip([me, *peer]) {
            let t = token(process)?;
            let mut len = 0;
            GetTokenInformation(*t, TokenUser, Some(buf.as_mut_ptr().cast()), size_u32::<[u64; 32]>(), &raw mut len)?;
        }
        let [a, b] = users.each_ref().map(|buf| buf.as_ptr().cast::<TOKEN_USER>().read().User.Sid);
        EqualSid(a, b)?;
        Ok(peer)
    }
}

fn create(pid: u32) -> io::Result<File> {
    unsafe {
        let handle = CreateNamedPipeW(
            &HSTRING::from(name(pid)),
            PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_REJECT_REMOTE_CLIENTS,
            1,
            32768,
            32768,
            0,
            None,
        );
        if handle.is_invalid() {
            return Err(io::Error::last_os_error());
        }
        Ok(File::from_raw_handle(handle.0))
    }
}
fn accept(file: &File, child: HANDLE) -> io::Result<()> {
    let start = Instant::now();
    let expected = unsafe { GetProcessId(child) };
    while expected != 0
        && start.elapsed() < Duration::from_secs(12)
        && unsafe { WaitForSingleObject(child, 0) } == WAIT_TIMEOUT
    {
        let mut id = 0;
        if unsafe { GetNamedPipeClientProcessId(HANDLE(file.as_raw_handle()), &raw mut id) }.is_ok() && id != 0 {
            if id == expected {
                return Ok(());
            }
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    Err(io::Error::other("Hardware process unavailable. Check the account and start the app normally."))
}
pub(super) fn launch() -> io::Result<File> {
    let pid = std::process::id();
    let server = create(pid)?;
    let exe = HSTRING::from(std::env::current_exe()?.as_os_str());
    let args = HSTRING::from(format!("--hardware {pid}"));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_u32::<SHELLEXECUTEINFOW>(),
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        lpVerb: w!("runas"),
        lpFile: windows::core::PCWSTR(exe.as_ptr()),
        lpParameters: windows::core::PCWSTR(args.as_ptr()),
        ..Default::default()
    };
    unsafe {
        ShellExecuteExW(&raw mut info)?;
        let child = Owned::new(info.hProcess);
        accept(&server, *child)?;
    }
    Ok(server)
}
pub(super) fn connect(pid: u32) -> io::Result<(File, Owned<HANDLE>)> {
    let peer = same_user_and_image(pid)?;
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .security_qos_flags((SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION).0)
        .open(name(pid))?;
    let mut server = 0;
    unsafe {
        GetNamedPipeServerProcessId(HANDLE(file.as_raw_handle()), &raw mut server)?;
        if server != pid || WaitForSingleObject(*peer, 0) != WAIT_TIMEOUT {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
    }
    Ok((file, peer))
}
pub(super) fn send(mut stream: impl Write, data: &Value) -> io::Result<()> {
    let bytes = serde_json::to_vec(data)?;
    if bytes.len() > LIMIT {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    stream.write_all(&u32::try_from(bytes.len()).unwrap_or_default().to_le_bytes())?;
    stream.write_all(&bytes)
}
pub(super) fn receive(mut stream: impl Read) -> io::Result<Value> {
    let mut size = [0; 4];
    stream.read_exact(&mut size)?;
    let size = u32::from_le_bytes(size) as usize;
    if !(1..=LIMIT).contains(&size) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut data = vec![0; size];
    stream.read_exact(&mut data)?;
    Ok(serde_json::from_slice(&data)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn bounded_frames() {
        let mut data = vec![];
        let request = json!(["mode", "balanced"]);
        send(&mut data, &request).unwrap();
        assert_eq!(receive(&data[..]).unwrap(), request);
        assert!(send(Vec::new(), &json!("X".repeat(LIMIT))).is_err());
        assert!(receive(&[255; 4][..]).is_err());
        assert!(receive(&data[..6]).is_err());
        assert!(receive(&[1, 0, 0, 0, b'{'][..]).is_err());
    }
    #[test]
    fn local_pipe_checks_both_endpoints() {
        use std::process::Command;
        const ENV: &str = "RIMEPILOT_TEST_PARENT";
        if let Ok(parent) = std::env::var(ENV) {
            let (client, _peer) = connect(parent.parse().unwrap()).unwrap();
            assert_eq!(receive(&client).unwrap(), json!(["hello", 1]));
            send(&client, &json!(true)).unwrap();
            return;
        }
        let pid = std::process::id();
        let server = create(pid).unwrap();
        assert!(create(pid).is_err());
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "broker::pipe::tests::local_pipe_checks_both_endpoints"])
            .env(ENV, pid.to_string())
            .spawn()
            .unwrap();
        let handle = HANDLE(child.as_raw_handle());
        accept(&server, handle).unwrap();
        assert!(accept(&server, unsafe { GetCurrentProcess() }).is_err());
        send(&server, &json!(["hello", 1])).unwrap();
        assert_eq!(receive(&server).unwrap(), json!(true));
        assert!(child.wait().unwrap().success());
        assert!(receive(&server).is_err());
    }
}
