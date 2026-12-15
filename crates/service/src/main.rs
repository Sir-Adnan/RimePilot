//! Single-use SCM process. No window, boot task, network listener or resident idle loop.
#![windows_subsystem = "windows"]
use rimepilot_broker::service::NAME;
use rimepilot_hardware::{broker, wmi};
use std::{
    ffi::c_void,
    process::ExitCode,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
};
use windows::{
    core::PWSTR,
    Win32::{
        Foundation::{ERROR_CALL_NOT_IMPLEMENTED, ERROR_SERVICE_SPECIFIC_ERROR},
        System::{
            Com::{CoInitializeEx, COINIT_MULTITHREADED},
            Services::*,
        },
    },
};

static STOP: AtomicBool = AtomicBool::new(false);
// Serialise final status with an incoming shutdown notification.
static REPORT: Mutex<Option<usize>> = Mutex::new(None);

fn status(state: SERVICE_STATUS_CURRENT_STATE, ok: bool) -> SERVICE_STATUS {
    SERVICE_STATUS {
        dwServiceType: SERVICE_WIN32_OWN_PROCESS,
        dwCurrentState: state,
        dwControlsAccepted: if state == SERVICE_RUNNING { SERVICE_ACCEPT_STOP | SERVICE_ACCEPT_SHUTDOWN } else { 0 },
        dwWaitHint: if state == SERVICE_STOP_PENDING { 30000 } else { 0 },
        dwCheckPoint: u32::from(state == SERVICE_STOP_PENDING),
        dwWin32ExitCode: if ok { 0 } else { ERROR_SERVICE_SPECIFIC_ERROR.0 },
        dwServiceSpecificExitCode: u32::from(!ok),
    }
}

unsafe extern "system" fn control(code: u32, _: u32, _: *mut c_void, _: *mut c_void) -> u32 {
    match code {
        SERVICE_CONTROL_STOP | SERVICE_CONTROL_SHUTDOWN => {
            let slot = REPORT.lock().unwrap();
            if let Some(raw) = *slot {
                if !STOP.swap(true, Ordering::AcqRel) {
                    let handle = SERVICE_STATUS_HANDLE(raw as *mut c_void);
                    let _ = SetServiceStatus(handle, &status(SERVICE_STOP_PENDING, true));
                }
            }
            0
        }
        SERVICE_CONTROL_INTERROGATE => 0,
        _ => ERROR_CALL_NOT_IMPLEMENTED.0,
    }
}

fn parse_pid(arg: &str) -> Option<u32> {
    let pid = arg.parse::<u32>().ok()?;
    (pid != 0 && arg == pid.to_string()).then_some(pid)
}

unsafe extern "system" fn start(argc: u32, argv: *mut PWSTR) {
    let Ok(handle) = RegisterServiceCtrlHandlerExW(NAME, Some(control), None) else { return };
    let pid = if argc == 2 && !argv.is_null() && !(*argv.add(1)).is_null() {
        (*argv.add(1)).to_string().ok().and_then(|v| parse_pid(&v))
    } else {
        None
    };
    let Some(pid) = pid else {
        let _ = SetServiceStatus(handle, &status(SERVICE_STOPPED, false));
        return;
    };
    {
        let mut slot = REPORT.lock().unwrap();
        if SetServiceStatus(handle, &status(SERVICE_RUNNING, true)).is_err() {
            return;
        }
        *slot = Some(handle.0 as usize);
    }
    let ok = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok() && {
        wmi::init_security();
        let owner = std::env::args().nth(2).unwrap_or_default();
        broker::serve_desktop(pid, &owner, || STOP.load(Ordering::Acquire))
    };
    let mut slot = REPORT.lock().unwrap();
    *slot = None;
    let _ = SetServiceStatus(handle, &status(SERVICE_STOPPED, ok));
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if !matches!(args.as_slice(), [flag, owner] if flag == "--owner" && !owner.is_empty()) {
        return ExitCode::FAILURE;
    }
    let table = [
        SERVICE_TABLE_ENTRYW { lpServiceName: PWSTR(NAME.0.cast_mut()), lpServiceProc: Some(start) },
        SERVICE_TABLE_ENTRYW::default(),
    ];
    ExitCode::from(u8::from(unsafe { StartServiceCtrlDispatcherW(table.as_ptr()) }.is_err()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_single_decimal_pid_is_a_start_argument() {
        assert_eq!(parse_pid("486"), Some(486));
        for arg in ["0", "-1", "1 2", "", "0005", "4294967296", "--hardware", "+2"] {
            assert_eq!(parse_pid(arg), None);
        }
    }
    #[test]
    fn shutdown_waits_for_cleanup_before_reporting_stopped() {
        assert_ne!(status(SERVICE_RUNNING, true).dwControlsAccepted & SERVICE_ACCEPT_SHUTDOWN, 0);
        let pending = status(SERVICE_STOP_PENDING, true);
        assert!(pending.dwWaitHint > 0);
        assert_eq!(pending.dwControlsAccepted, 0);
        assert_ne!(status(SERVICE_STOPPED, false).dwWin32ExitCode, 0);
    }
}
