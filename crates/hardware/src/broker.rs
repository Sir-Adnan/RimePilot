//! Only this process owns the writable hardware controller.
use rimepilot_broker as pipe;
pub use rimepilot_broker::{session_notice, standard_user, Client};
mod recovery;
mod session;
use crate::device::{Device, Provider};
use windows::{
    core::{w, Owned},
    Win32::{
        Foundation::{GetLastError, ERROR_ALREADY_EXISTS},
        System::Threading::CreateMutexW,
    },
};

/// Entry point for the headless process. Never open a window in this process.
#[must_use]
pub fn hardware(pid: u32) -> i32 {
    run(pid, false)
}

/// Elevated, read-only role. It cannot upgrade to a writable session.
#[must_use]
pub fn sensors(pid: u32) -> i32 {
    run(pid, true)
}

fn run(pid: u32, read_only: bool) -> i32 {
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
    if read_only {
        i32::from(session::observe(file).is_err())
    } else {
        i32::from(session::serve(file).is_err())
    }
}
