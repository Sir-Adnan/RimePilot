//! One local pipe per session. The requesting process owns the server and pins the runas child PID.
//! The elevated client disallows impersonation and verifies the server before accepting input.
const fn size_u32<T>() -> u32 {
    size_of::<T>() as u32
}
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
                CreateNamedPipeW, GetNamedPipeClientProcessId, GetNamedPipeServerProcessId, PeekNamedPipe,
                PIPE_REJECT_REMOTE_CLIENTS,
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
pub(crate) fn token(process: HANDLE) -> io::Result<Owned<HANDLE>> {
    let mut t = Owned::default();
    unsafe {
        OpenProcessToken(process, TOKEN_QUERY, &raw mut *t)?;
    }
    Ok(t)
}
pub fn elevated() -> io::Result<bool> {
    unsafe {
        let t = token(GetCurrentProcess())?;
        token_elevated(*t)
    }
}
pub(crate) fn token_elevated(t: HANDLE) -> io::Result<bool> {
    unsafe {
        let mut info = TOKEN_ELEVATION::default();
        let mut len = 0;
        GetTokenInformation(
            t,
            TokenElevation,
            Some((&raw mut info).cast()),
            size_u32::<TOKEN_ELEVATION>(),
            &raw mut len,
        )?;
        Ok(info.TokenIsElevated != 0)
    }
}

pub(crate) fn image_path(process: HANDLE) -> io::Result<Vec<u16>> {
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
    create_named(&name(pid))
}
pub(crate) fn create_named(path: &str) -> io::Result<File> {
    unsafe {
        let handle = CreateNamedPipeW(
            &HSTRING::from(path),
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
    Err(io::Error::other("helper-unavailable"))
}
fn portable_channel(pid: u32) -> String {
    format!("{}-portable-control", name(pid))
}

pub(super) fn launch_portable() -> io::Result<File> {
    if elevated()? || !super::service::portable() {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    launch_role(create_named(&portable_channel(std::process::id()))?, "--portable-control")
}

pub fn connect_portable(pid: u32) -> io::Result<(File, Owned<HANDLE>)> {
    if !elevated()? || !super::service::portable() {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let peer = same_user_and_image(pid)?;
    if token_elevated(*token(*peer)?)? {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let session = super::service::console(pid)?;
    if super::service::console(std::process::id())? != session {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok((verified_pipe(pid, &portable_channel(pid), *peer)?, peer))
}

pub(super) fn launch_sensors() -> io::Result<File> {
    let pid = std::process::id();
    let server = create(pid)?;
    launch_role(server, "--sensors")
}
fn launch_role(server: File, role: &str) -> io::Result<File> {
    let pid = std::process::id();
    let exe = HSTRING::from(std::env::current_exe()?.as_os_str());
    let args = HSTRING::from(format!("{role} {pid}"));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_u32::<SHELLEXECUTEINFOW>(),
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        lpVerb: w!("runas"),
        lpFile: windows::core::PCWSTR(exe.as_ptr()),
        lpParameters: windows::core::PCWSTR(args.as_ptr()),
        ..Default::default()
    };
    unsafe {
        if let Err(error) = ShellExecuteExW(&raw mut info) {
            if error.code() == windows::Win32::Foundation::ERROR_CANCELLED.to_hresult() {
                return Err(io::Error::other("cancelled"));
            }
            return Err(io::Error::other("helper-unavailable"));
        }
        let child = Owned::new(info.hProcess);
        accept(&server, *child)?;
    }
    Ok(server)
}
pub fn connect(pid: u32) -> io::Result<(File, Owned<HANDLE>)> {
    connect_named(pid, &name(pid))
}
fn connect_named(pid: u32, path: &str) -> io::Result<(File, Owned<HANDLE>)> {
    let peer = same_user_and_image(pid)?;
    let file = verified_pipe(pid, path, *peer)?;
    Ok((file, peer))
}
pub(crate) fn verified_pipe(pid: u32, path: &str, peer: HANDLE) -> io::Result<File> {
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .security_qos_flags((SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION).0)
        .open(path)?;
    let mut server = 0;
    unsafe {
        GetNamedPipeServerProcessId(HANDLE(file.as_raw_handle()), &raw mut server)?;
        if server != pid || WaitForSingleObject(peer, 0) != WAIT_TIMEOUT {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
    }
    Ok(file)
}
pub fn send(mut stream: impl Write, data: &Value) -> io::Result<()> {
    let bytes = serde_json::to_vec(data)?;
    if bytes.len() > LIMIT {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    stream.write_all(&u32::try_from(bytes.len()).unwrap_or_default().to_le_bytes())?;
    stream.write_all(&bytes)
}
pub fn receive(mut stream: impl Read) -> io::Result<Value> {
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

// One reader, one request in flight. Wait for the complete frame before doing
// a blocking read, including when a helper stalls partway through its reply.
pub(super) fn reply(file: &File, timeout: Duration) -> io::Result<Value> {
    wait_for_frame(file, timeout, Duration::from_millis(20))
}
fn wait_for_frame(file: &File, timeout: Duration, interval: Duration) -> io::Result<Value> {
    let start = Instant::now();
    loop {
        let mut header = [0u8; 4];
        let (mut copied, mut available) = (0, 0);
        unsafe {
            PeekNamedPipe(
                HANDLE(file.as_raw_handle()),
                Some(header.as_mut_ptr().cast()),
                4,
                Some(&raw mut copied),
                Some(&raw mut available),
                None,
            )?;
        }
        if copied == 4 {
            let size = u32::from_le_bytes(header) as usize;
            if !(1..=LIMIT).contains(&size) {
                return Err(io::ErrorKind::InvalidData.into());
            }
            if available as usize >= size + 4 {
                return receive(file);
            }
        }
        if start.elapsed() >= timeout {
            return Err(io::Error::other("helper-timeout"));
        }
        std::thread::sleep(interval);
    }
}

/// One operation per Windows approval. A read-only child cannot become a writer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BatteryRequest {
    Check,
    Limit,
    Restore,
}

impl BatteryRequest {
    fn role(self) -> &'static str {
        match self {
            Self::Check => "--battery-check",
            Self::Limit => "--battery-80",
            Self::Restore => "--battery-default",
        }
    }

    pub fn parse(arg: &std::ffi::OsStr) -> Option<Self> {
        [Self::Check, Self::Limit, Self::Restore].into_iter().find(|r| arg == r.role())
    }

    pub fn request(self, active: impl FnOnce() -> bool) -> io::Result<Value> {
        if elevated()? {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let server = create_named(&format!("{}-battery", name(std::process::id())))?;
        let file = launch_role(server, self.role())?;
        if !active() {
            return Err(io::Error::other("cancelled"));
        }
        send(&file, &Value::from(self.role()))?;
        reply(&file, Duration::from_secs(15))
    }

    pub fn serve(self, pid: u32, execute: impl FnOnce() -> Value) -> io::Result<()> {
        if !elevated()? {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let (file, _peer) = connect_named(pid, &format!("{}-battery", name(pid)))?;
        if reply(&file, Duration::from_secs(5))? != self.role() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        send(&file, &execute())
    }
}

/// Independent, PID-pinned channel for the native frame reader. Never shares
/// a pipe or a command dispatcher with the hardware controller.
pub struct FrameChannel {
    stream: File,
    _peer: Option<Owned<HANDLE>>,
}
impl FrameChannel {
    /// Start the frame-only role following an explicit user request.
    ///
    /// # Errors
    /// Returns an error on elevation failure or a mismatched client.
    pub fn request() -> io::Result<Self> {
        if elevated()? {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let server = create_named(&format!("{}-frames", name(std::process::id())))?;
        Ok(Self { stream: launch_role(server, "--frames")?, _peer: None })
    }
    /// Connect only to a matching dashboard process.
    ///
    /// # Errors
    /// Returns an error on missing elevation or failed peer checks.
    pub fn join(pid: u32) -> io::Result<Self> {
        if !elevated()? {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let (stream, peer) = connect_named(pid, &format!("{}-frames", name(pid)))?;
        Ok(Self { stream, _peer: Some(peer) })
    }
    /// # Errors
    /// Rejects oversized or interrupted messages.
    pub fn write(&self, value: &Value) -> io::Result<()> {
        send(&self.stream, value)
    }
    /// # Errors
    /// Rejects malformed, stalled or disconnected peers.
    pub fn read(&self, timeout: Duration) -> io::Result<Value> {
        wait_for_frame(&self.stream, timeout, Duration::from_millis(80))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    static SERVER: std::sync::Mutex<()> = std::sync::Mutex::new(());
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
        let _lock = SERVER.lock().unwrap();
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
            .args(["--exact", "pipe::tests::local_pipe_checks_both_endpoints"])
            .env(ENV, pid.to_string())
            .spawn()
            .unwrap();
        let handle = HANDLE(child.as_raw_handle());
        accept(&server, handle).unwrap();
        assert!(accept(&server, unsafe { GetCurrentProcess() }).is_err());
        send(&server, &json!(["hello", 1])).unwrap();
        assert_eq!(reply(&server, Duration::from_secs(3)).unwrap(), json!(true));
        assert!(child.wait().unwrap().success());
        assert!(receive(&server).is_err());
    }
    #[test]
    fn stalled_and_partial_frames_have_one_deadline() {
        let _lock = SERVER.lock().unwrap();
        let pid = std::process::id();
        let server = create(pid).unwrap();
        let (mut client, _peer) = connect(pid).unwrap();
        for bytes in [&[][..], &[4, 0], &[0, 0, b't']] {
            client.write_all(bytes).unwrap();
            assert_eq!(reply(&server, Duration::ZERO).unwrap_err().to_string(), "helper-timeout");
        }
        client.write_all(b"rue").unwrap();
        assert_eq!(reply(&server, Duration::ZERO).unwrap(), json!(true));
    }
}
