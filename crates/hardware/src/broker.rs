//! Only this process owns the writable hardware controller.
use rimepilot_broker as pipe;
pub use rimepilot_broker::{service, session_notice, standard_user, Access, Client, Startup};
mod cooling;
mod idle_light;
mod recovery;
mod session;
use crate::device::Device;
use windows::{
    core::{w, Owned},
    Win32::{
        Foundation::{GetLastError, ERROR_ALREADY_EXISTS},
        System::Threading::CreateMutexW,
    },
};

/// The dashboard's only elevated sensor role is read-only.
#[must_use]
pub fn sensors(pid: u32) -> i32 {
    if !matches!(pipe::elevated(), Ok(true)) || !Device::detect().triton_controller() {
        return 1;
    }
    let Some(_lock) = exclusive() else { return 1 };
    let Ok((file, _peer)) = pipe::connect(pid) else { return 1 };
    i32::from(session::observe(file).is_err())
}

/// Portable sessions require a new, interactive same-account approval.
#[must_use]
pub fn portable_control(pid: u32) -> i32 {
    let Ok((file, _peer)) = pipe::connect_portable(pid) else { return 1 };
    if !Device::detect().triton_controller() {
        return 1;
    }
    let Some(_lock) = exclusive() else { return 1 };
    i32::from(session::serve(file, || true).is_err())
}

/// One SCM invocation owns exactly one hardware session.
#[must_use]
pub fn serve_desktop(pid: u32, owner: &str, stopping: impl Fn() -> bool) -> bool {
    if !Device::detect().triton_controller() {
        return false;
    }
    let Ok((file, desktop)) = service::attach(pid, owner) else { return false };
    let Some(_lock) = exclusive() else { return false };
    crate::system::with_desktop(desktop, || {
        session::serve(file, || !stopping() && crate::system::desktop_active()).is_ok()
    })
}

fn exclusive() -> Option<Owned<windows::Win32::Foundation::HANDLE>> {
    // Exclude overlapping sessions during reconnect or shutdown.
    let lock = unsafe { CreateMutexW(None, false, w!("Global\\RimePilot.Hardware.v1")) }.ok()?;
    let exists = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    let owned = unsafe { Owned::new(lock) };
    (!exists).then_some(owned)
}
