//! Single session per dashboard. Only the broker process owns a writable controller.
mod pipe;
mod session;
use crate::device::{Device, Provider};
use serde_json::{json, Value};
use std::{
    io,
    sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender},
    time::Duration,
};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};

use windows::{
    core::{w, Owned},
    Win32::{
        Foundation::{GetLastError, ERROR_ALREADY_EXISTS},
        System::Threading::CreateMutexW,
    },
};

/// Fail closed if Windows cannot supply the token information.
#[must_use]
pub fn standard_user() -> bool {
    matches!(pipe::elevated(), Ok(false))
}

/// Entry point for the headless process. Never open a window in this process.
#[must_use]
pub fn hardware(pid: u32) -> i32 {
    if !matches!(pipe::elevated(), Ok(true)) || Device::detect().provider != Provider::Triton515 {
        return 1;
    }
    // Exclude overlapping sessions during reconnect or shutdown.
    let Ok(lock) = (unsafe { CreateMutexW(None, false, w!("Global\\RimePilot.Hardware.v1")) }) else { return 1 };
    let _lock = unsafe { Owned::new(lock) };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        return 1;
    }
    let Ok((file, _peer)) = pipe::connect(pid) else { return 1 };
    i32::from(session::serve(file).is_err())
}

pub(crate) struct Client {
    tx: SyncSender<Value>,
    pub replies: Receiver<Result<Value, String>>,
}
impl Client {
    pub fn open(wake: impl Fn() + Send + 'static) -> Self {
        let (tx, commands) = mpsc::sync_channel(16);
        let (out, replies) = mpsc::sync_channel(16);
        std::thread::spawn(move || {
            let run = || -> io::Result<()> {
                unsafe {
                    CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
                }
                let file = pipe::launch()?;
                let mut command = json!(["start", 1]);
                loop {
                    pipe::send(&file, &command)?;
                    let data = pipe::receive(&file)?;
                    if let Some(reason) = data["denied"].as_str() {
                        return Err(io::Error::other(reason.to_owned()));
                    }
                    if !data.is_null() {
                        if out.try_send(Ok(data)).is_err() {
                            return Err(io::Error::other("Dashboard unavailable"));
                        }
                        wake();
                    }
                    command = match commands.recv_timeout(Duration::from_secs(2)) {
                        Ok(value) => value,
                        Err(RecvTimeoutError::Timeout) => json!(["heartbeat", null]),
                        Err(RecvTimeoutError::Disconnected) => return Ok(()),
                    };
                }
            };
            if let Err(e) = run() {
                let reason = if e.raw_os_error() == Some(1223) { "cancelled".to_owned() } else { e.to_string() };
                let _ = out.send(Err(reason));
                wake();
            }
        });
        Self { tx, replies }
    }
    pub fn send(&self, key: &str, arg: &Value) -> bool {
        self.tx.try_send(json!([key, arg])).is_ok()
    }
}
