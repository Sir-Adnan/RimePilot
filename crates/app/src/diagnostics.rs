//! Command-line reports share the same device gates as the desktop.
use rimepilot_hardware::{
    device::{Device, Provider},
    status_report, wmi,
};
use std::process::ExitCode;
pub(crate) mod validation;
pub fn identify() -> ExitCode {
    println!("{}", Device::detect().info(true));
    ExitCode::SUCCESS
}
/// `--status`: write the report; exit code 0 on success, 1 if WMI or the write failed.
pub fn status(out: Option<&std::ffi::OsString>) -> ExitCode {
    let device = Device::detect();
    let header = format!("{}\n", device.info(true));
    let text = if matches!(device.provider, Provider::Windows | Provider::AsusInventory) {
        header
    } else {
        match wmi::Wmi::connect() {
            Ok(w) => header + &status_report::report(w).0,
            Err(e) => format!("error: {e}\n{header}"),
        }
    };
    let ok = if let Some(path) = out {
        std::fs::write(path, &text).is_ok()
    } else {
        use std::io::Write;
        std::io::stdout().write_all(text.as_bytes()).is_ok()
    };
    ExitCode::from(u8::from(!ok || text.starts_with("error")))
}
