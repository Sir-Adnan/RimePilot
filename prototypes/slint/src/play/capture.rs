//! Keep ETW startup, shutdown, Windows approval and IPC off the renderer thread.
use super::trace::{now, Trace};
use rusty_predator::broker::FrameChannel;
use serde_json::json;
use std::{
    io,
    sync::mpsc::{self, Receiver, SyncSender},
    time::Duration,
};
use windows::{
    core::Owned,
    Win32::{
        Foundation::{HANDLE, WAIT_TIMEOUT},
        System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE},
        UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId},
    },
};

pub const WAIT: i32 = 1;
pub const DENIED: i32 = 2;
pub const FAILED: i32 = 3;
pub const APPROVAL: i32 = 4;
pub const CANCELLED: i32 = 5;
pub const READY: i32 = 6;

fn foreground() -> u32 {
    let mut id = 0;
    unsafe {
        GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut id));
    }
    id
}
fn process(pid: u32) -> io::Result<Owned<HANDLE>> {
    Ok(unsafe { Owned::new(OpenProcess(PROCESS_SYNCHRONIZE, false, pid)?) })
}
fn running(game: HANDLE) -> bool {
    unsafe { WaitForSingleObject(game, 0) == WAIT_TIMEOUT }
}

pub fn serve(parent: u32) -> io::Result<()> {
    let pipe = FrameChannel::join(parent)?;
    let pid = pipe
        .read(Duration::from_secs(5))?
        .as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .filter(|n| *n > 4)
        .ok_or(io::ErrorKind::InvalidInput)?;
    let game = process(pid)?;
    let mut trace = Trace::start(pid)?;
    while running(*game) {
        let t = pipe.read(Duration::from_secs(6))?.as_i64().filter(|n| *n >= 0).ok_or(io::ErrorKind::InvalidInput)?;
        let frames = trace.read(if foreground() == pid { t } else { 0 })?;
        pipe.write(&json!(frames))?;
    }
    Ok(())
}

pub struct Worker {
    ask: SyncSender<i64>,
    results: Receiver<Result<Vec<u32>, i32>>,
    local: Option<std::thread::JoinHandle<()>>,
}
impl Worker {
    pub fn spawn(pid: u32, admin: bool) -> Option<Self> {
        let (ask, rx) = mpsc::sync_channel(1);
        let (tx, results) = mpsc::sync_channel(2);
        let thread = std::thread::Builder::new()
            .name("frame-source".into())
            .spawn(move || {
                if let Err(e) = run(pid, admin, rx, &tx) {
                    let code = if !admin && e.kind() == io::ErrorKind::PermissionDenied {
                        DENIED
                    } else if e.to_string() == "cancelled" {
                        CANCELLED
                    } else {
                        FAILED
                    };
                    let _ = tx.try_send(Err(code));
                }
            })
            .ok()?;
        Some(Self { ask, results, local: (!admin).then_some(thread) })
    }
    pub fn tick(&self, since: i64) -> Result<Option<Vec<u32>>, i32> {
        let data = match self.results.try_recv() {
            Ok(value) => Some(value?),
            Err(mpsc::TryRecvError::Disconnected) => return Err(FAILED),
            Err(_) => None,
        };
        let _ = self.ask.try_send(since);
        Ok(data)
    }
    pub fn retire(self) -> Option<std::thread::JoinHandle<()>> {
        drop(self.ask);
        self.local
    }
}
fn run(pid: u32, admin: bool, rx: Receiver<i64>, tx: &SyncSender<Result<Vec<u32>, i32>>) -> io::Result<()> {
    let game = process(pid)?;
    let pipe = if admin {
        use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        }
        let result = FrameChannel::request();
        unsafe {
            CoUninitialize();
        }
        Some(result?)
    } else {
        None
    };
    let mut local = if let Some(pipe) = &pipe {
        if !running(*game) || rx.try_recv().is_err_and(|e| e == mpsc::TryRecvError::Disconnected) {
            return Ok(());
        }
        pipe.write(&json!(pid))?;
        None
    } else {
        Some(Trace::start(pid)?)
    };
    while let Ok(since) = rx.recv_timeout(Duration::from_secs(6)) {
        if !running(*game) {
            break;
        }
        let since = if foreground() == pid && since <= now() { since } else { 0 };
        let batch = if let Some(trace) = &mut local {
            trace.read(since)?
        } else if let Some(pipe) = &pipe {
            pipe.write(&json!(since))?;
            let batch: Vec<u32> = serde_json::from_value(pipe.read(Duration::from_secs(4))?)?;
            if batch.len() > 1800 || batch.iter().any(|n| !(1..=2_000_000).contains(n)) {
                return Err(io::ErrorKind::InvalidData.into());
            }
            batch
        } else {
            break;
        };
        if tx.try_send(Ok(batch)).is_err() {
            break;
        }
    }
    Ok(())
}
