#![cfg_attr(not(test), windows_subsystem = "windows")]

//! RimePilot: a small replacement for Acer PredatorSense.
//!
//! Usage:
//!   RimePilot                 open the window (and tray icon)
//!   RimePilot --inspect       view device compatibility without applying settings
//!   RimePilot --classic       use the classic window on a supported machine
//!   RimePilot --hidden        start in the tray only
//!   RimePilot --toggle        show/hide a running instance, or start with the window open
//!   RimePilot --identify      output device profile as JSON without WMI
//!   RimePilot --status [FILE] read-only hardware report to FILE or standard output.

use rusty_predator::gui::{self, StartMode};
use rusty_predator::{
    broker,
    device::{Device, Provider},
    status_report, wmi,
};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};

/// `--status`: write the report; exit code 0 on success, 1 if WMI or the write failed.
fn status_mode(out: Option<&str>) -> i32 {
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
    i32::from(!ok || text.starts_with("error"))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // Each process initializes its own COM apartment.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    wmi::init_security();
    let code = match args.first().map(String::as_str) {
        Some("--hardware") if args.len() == 2 => args[1].parse().map_or(2, broker::hardware),
        Some("--identify") => {
            println!("{}", Device::detect().info(true));
            0
        }
        Some("--status") => status_mode(args.get(1).map(String::as_str)),
        Some("--inspect") => gui::inspect(),
        Some("--classic") => gui::run(StartMode::Classic),
        Some("--hidden") => gui::run(StartMode::Hidden),
        Some("--toggle") => gui::run(StartMode::Toggle),
        None => gui::run(StartMode::Window),
        Some(_) => {
            eprintln!("usage: RimePilot [--identify | --inspect | --classic | --hidden | --toggle | --status [FILE]]");
            2
        }
    };
    std::process::exit(code);
}
