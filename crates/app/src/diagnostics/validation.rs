//! Read-only field check. Exercise the same monitor and sensor pipe as the dashboard.
use crate::thermal::vendor_values;
use rimepilot_hardware::{
    broker::Client,
    conflicts,
    device::{Device, Provider},
    inspection::Monitor,
};
use serde_json::{json, Value};
use std::{
    io::Write,
    process::ExitCode,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

const COUNT: u8 = 3;

#[derive(Default)]
pub(crate) struct Checks(u8);

impl Checks {
    pub(crate) fn update(&mut self, values: &[Option<u16>; 6]) -> &'static str {
        // System temperature is optional. A stationary fan can report a real zero.
        if [0, 1, 3, 4, 5].into_iter().any(|i| values[i].is_none()) {
            self.0 = 0;
            return "incomplete";
        }
        self.0 = (self.0 + 1).min(COUNT);
        if self.0 == COUNT {
            "readings-ok"
        } else {
            "sampling"
        }
    }
}

fn standard_reader(provider: Provider) -> impl FnMut() -> Result<Value, &'static str> {
    let mut monitor = Monitor::default();
    let (wake, ready) = mpsc::sync_channel(1);
    move || {
        let signal = wake.clone();
        if let Some(packet) = monitor.poll(provider, move || signal.try_send(()).is_ok()) {
            if packet["probe"] != "checking" {
                return Ok(packet);
            }
        }
        ready.recv_timeout(Duration::from_secs(7)).map_err(|_| "timeout")?;
        monitor.receive().ok_or("unavailable")
    }
}

/// One standard-user request at most. Keep samples and raw firmware strings local.
pub(crate) fn compatibility() -> ExitCode {
    let device = Device::detect();
    let packet = match device.provider {
        Provider::Windows => Value::Null,
        provider => standard_reader(provider)()
            .unwrap_or_else(|reason| json!({"probe": if reason == "timeout" { "slow" } else { "unavailable" }})),
    };
    let report = device.report(&packet["features"], packet["probe"].as_str().unwrap_or_default());
    if writeln!(std::io::stdout().lock(), "{report:#}").is_ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn sensor_reader() -> impl FnMut() -> Result<Value, &'static str> {
    let client = Client::observe(|| {});
    let mut first = true;
    move || {
        let initial = std::mem::take(&mut first);
        if !initial && !client.send("sample", &Value::Null) {
            return Err("disconnected");
        }
        let wait = Duration::from_secs(if initial { 150 } else { 22 });
        let packet = client
            .replies
            .recv_timeout(wait)
            .map_err(|e| match e {
                mpsc::RecvTimeoutError::Disconnected => "disconnected",
                mpsc::RecvTimeoutError::Timeout => "timeout",
            })?
            .map_err(|reason| match reason.as_str() {
                "cancelled" => "cancelled",
                "layout" => "mismatch",
                "sensor-denied" => "sensor-denied",
                "helper-timeout" => "timeout",
                _ => "helper-unavailable",
            })?;
        if initial && packet["probe"] != "observing" {
            return Err("unexpected-reply");
        }
        Ok(packet)
    }
}

fn collect(report: &mut Value, mut read: impl FnMut() -> Result<Value, &'static str>, delay: Duration) -> &'static str {
    let mut checks = Checks::default();
    let mut status = "incomplete";
    let start = Instant::now();
    for index in 0..COUNT {
        if index != 0 {
            thread::sleep(delay);
        }
        let packet = match read() {
            Ok(packet) => packet,
            Err(error) => return error,
        };
        match packet["probe"].as_str() {
            Some("stream" | "observing") | None => {}
            Some("permission") => return "permission",
            Some("slow") => return "timeout",
            Some("lost") => return "lost",
            Some("mismatch") => return "mismatch",
            _ => return "unavailable",
        }
        if index == 0 {
            // Both reader paths already require compatible() before streaming.
            let Some(slots) = packet["features"]["slots"].as_u64() else { return "missing-layout" };
            report["fanSlotMask"] = json!(slots);
        }
        let values = vendor_values(&packet);
        status = checks.update(&values);
        let sample = json!({"elapsedMs":start.elapsed().as_millis(), "cpuC":values[0], "gpuC":values[1],
            "systemC":values[2], "fanRpm":&values[3..]});
        report["samples"].as_array_mut().unwrap().push(sample);
    }
    if status == "readings-ok" {
        status
    } else {
        "incomplete"
    }
}

pub(crate) fn run(approved_reader: bool) -> ExitCode {
    let device = Device::detect();
    let mut report = json!({
        "schema":1,"version":env!("CARGO_PKG_VERSION"),"profile":device.profile_id(),
        "readOnly":true,"writesTested":false,"reader":if approved_reader {"sensors"} else {"standard"},
        "knownUtilities":conflicts::active_tools().ok(), "samples":[]
    });
    let delay = Duration::from_secs(2);
    let status = if device.provider != Provider::Triton515 {
        "inventory-only"
    } else if approved_reader {
        collect(&mut report, sensor_reader(), delay)
    } else {
        collect(&mut report, standard_reader(device.provider), delay)
    };
    report["status"] = json!(status);
    if writeln!(std::io::stdout().lock(), "{report:#}").is_err() {
        return ExitCode::FAILURE;
    }
    if status == "readings-ok" {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reading() -> Value {
        json!({"features":{"slots":25}, "samples":[61,49,null,0,1900,2300],"state":"PRIVATE"})
    }

    #[test]
    fn report_projects_only_readings_and_requires_three_complete_samples() {
        let mut report = json!({"samples":[]});
        assert_eq!(collect(&mut report, || Ok(reading()), Duration::ZERO), "readings-ok");
        assert_eq!(report["samples"][2]["fanRpm"], json!([0, 1900, 2300]));
        assert!(!report.to_string().contains("PRIVATE"));
        for (i, bad) in [(0, 0), (1, 255), (3, 12001), (4, -1), (5, 65535)] {
            let mut first = reading();
            first["samples"][i] = json!(bad);
            let mut report = json!({"samples":[]});
            assert_eq!(
                collect(&mut report, || Ok(std::mem::replace(&mut first, reading())), Duration::ZERO),
                "incomplete"
            );
        }
    }

    #[test]
    fn interrupted_checks_stop_immediately_and_never_report_success() {
        for reason in ["permission", "mismatch", "lost", "unavailable"] {
            let mut report = json!({"samples":[]});
            assert_eq!(collect(&mut report, || Ok(json!({"probe":reason})), Duration::ZERO), reason);
            assert_eq!(report["samples"], json!([]));
        }
        let mut report = json!({"samples":[]});
        assert_eq!(collect(&mut report, || Err("cancelled"), Duration::ZERO), "cancelled");
    }
}
