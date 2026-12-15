//! Single-use charge policy. No saved writes, retries or calibration commands.
use crate::{conflicts, device::Device, system, wmi::Battery};
pub use rimepilot_broker::BatteryRequest as Request;
use serde_json::json;
use windows::{
    core::{w, Owned},
    Win32::{
        Foundation::{GetLastError, ERROR_ALREADY_EXISTS},
        System::Threading::CreateMutexW,
    },
};

type State = Result<bool, &'static str>;

fn decode((flags, result, values): (u8, [u8; 2], [u8; 5])) -> State {
    if flags & 1 == 0 {
        return Err("unsupported");
    }
    if result != [0; 2] || flags & !3 != 0 || values[0] > 1 {
        return Err("failed");
    }
    if values[1] != 0 {
        return Err("calibration");
    }
    Ok(values[0] == 1)
}

fn transact(
    request: Request,
    mut read: impl FnMut() -> State,
    ready: impl FnOnce() -> bool,
    write: impl FnOnce(bool) -> bool,
) -> State {
    let current = read()?;
    let target = match request {
        Request::Check => return Ok(current),
        Request::Limit => true,
        Request::Restore => false,
    };
    if current == target {
        return Ok(current);
    }
    if !ready() {
        return Err("blocked");
    }
    if !write(target) || read() != Ok(target) {
        return Err("unconfirmed");
    }
    Ok(target)
}

fn perform(request: Request) -> State {
    let lock = unsafe { CreateMutexW(None, false, w!("Global\\RimePilot.Charge.v1")) }.map_err(|_| "blocked")?;
    let _guard = unsafe { Owned::new(lock) };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        return Err("blocked");
    }
    let battery = Battery::open().map_err(|_| "failed")?;
    transact(
        request,
        || decode(battery.read().map_err(|_| "failed")?),
        || {
            matches!(system::reported_power(), (Some(true), Some(_)))
                && conflicts::active_tools().is_ok_and(|tools| tools.is_empty())
        },
        |on| battery.set(on).is_ok(),
    )
}

/// Exact device and pipe checks precede any vendor access.
#[must_use]
pub fn serve(request: Request, pid: u32) -> bool {
    let device = Device::detect();
    let allowed = match request {
        Request::Check => device.charge_readable(),
        Request::Limit | Request::Restore => device.charge_candidate(),
    };
    if !allowed {
        return false;
    }
    request
        .serve(pid, || {
            json!(match perform(request) {
                Ok(true) => "limited",
                Ok(false) => "default",
                Err(reason) => reason,
            })
        })
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn firmware_must_advertise_health_and_be_idle() {
        // PT515-51 V1.13, read-only status check.
        assert_eq!(decode((0, [1, 0], [0; 5])), Err("unsupported"));
        assert_eq!(decode((2, [0; 2], [0; 5])), Err("unsupported"));
        assert_eq!(decode((3, [0; 2], [1, 1, 0, 0, 0])), Err("calibration"));
        assert_eq!(decode((1, [1, 0], [1, 0, 0, 0, 0])), Err("failed"));
        assert_eq!(decode((1, [0; 2], [2, 0, 0, 0, 0])), Err("failed"));
        assert_eq!(decode((1, [0; 2], [1, 0, 0, 0, 0])), Ok(true));
        assert_eq!(decode((3, [0; 2], [0; 5])), Ok(false));
    }
    #[test]
    fn no_write_during_checks_conflicts_or_redundant_requests() {
        for req in [Request::Check, Request::Limit, Request::Restore] {
            assert!(transact(req, || Err("unsupported"), || panic!(), |_| panic!()).is_err());
            let on = req == Request::Limit;
            assert_eq!(transact(req, || Ok(on), || panic!(), |_| panic!()), Ok(on));
            if req != Request::Check {
                assert_eq!(transact(req, || Ok(!on), || false, |_| panic!()), Err("blocked"));
            }
        }
    }
    #[test]
    fn explicit_change_needs_confirmation_and_never_retries() {
        for (req, on) in [(Request::Limit, true), (Request::Restore, false)] {
            for (ack, after, expected) in [
                (false, Ok(on), Err("unconfirmed")),
                (true, Ok(!on), Err("unconfirmed")),
                (true, Err("failed"), Err("unconfirmed")),
                (true, Ok(on), Ok(on)),
            ] {
                let mut sequence = [Ok(!on), after].into_iter();
                assert_eq!(
                    transact(
                        req,
                        || sequence.next().unwrap(),
                        || true,
                        |v| {
                            assert_eq!(v, on);
                            ack
                        }
                    ),
                    expected
                );
            }
        }
    }
}
