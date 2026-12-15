//! Standard-user vendor inventory and validated Acer telemetry. One outstanding request.
use crate::{
    controller::{Backend, Capabilities, Controller, Error},
    device::{
        acer::{capabilities, compatible, readings},
        Provider,
    },
    settings::Settings,
    wmi::Wmi,
};
use serde_json::{json, Value};
use std::{
    sync::mpsc::{self, Receiver, SyncSender},
    time::{Duration, Instant},
};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};

fn inventory<B: Backend>(ctl: &Controller<B>, provider: Provider) -> Value {
    if ctl.caps == Capabilities::default() {
        return unavailable();
    }
    let mut features = capabilities(ctl);
    // Software modes cannot be inferred from Get* responses.
    if let Some(data) = features.as_object_mut() {
        for name in ["eco", "turbo", "balanced"] {
            data.remove(name);
        }
    }
    let mut packet = json!({"features":features});
    if provider == Provider::Triton515 && compatible(&ctl.caps) {
        packet["probe"] = json!("stream");
    } else {
        packet["probe"] = json!(if provider == Provider::Triton515 { "mismatch" } else { "inventory" });
    }
    packet
}

fn unavailable() -> Value {
    json!({"probe":"unavailable","features":{},"samples":[],"duty":[]})
}

fn connection_error(error: &Error) -> Value {
    let mut packet = unavailable();
    if matches!(error, Error::Wmi(message) if matches!(message.split_whitespace().next(), Some("0x80041003" | "0x80070005")))
    {
        packet["probe"] = json!("permission");
    }
    packet
}

fn read<B: Backend>(ctl: &Controller<B>) -> Value {
    let mut packet = readings(ctl);
    let missing = packet["samples"].as_array().is_none_or(|a| a.iter().all(Value::is_null));
    packet["probe"] = json!(if missing { "lost" } else { "stream" });
    packet
}

struct Worker {
    request: SyncSender<()>,
    replies: Receiver<Value>,
}
impl Worker {
    fn start(provider: Provider, wake: impl Fn() -> bool + Send + 'static) -> std::io::Result<Self> {
        let (request, rx) = mpsc::sync_channel(1);
        let (tx, replies) = mpsc::sync_channel(1);
        std::thread::Builder::new().name("device-monitor".into()).spawn(move || {
            let publish = |reply| {
                if tx.send(reply).is_err() {
                    return false;
                }
                wake()
            };
            if unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_err() {
                if rx.recv().is_ok() {
                    publish(unavailable());
                }
                return;
            }
            if provider == Provider::AsusInventory {
                if rx.recv().is_ok() {
                    publish(crate::device::asus::inventory());
                }
                unsafe {
                    CoUninitialize();
                }
                return;
            }
            // All COM handles are created and dropped in this apartment.
            if rx.recv().is_ok() {
                match Wmi::connect() {
                    Ok(hw) => {
                        let caps = Capabilities::detect(&hw);
                        let ctl = Controller::new(hw, caps, Settings::default());
                        let mut first = inventory(&ctl, provider);
                        if first["probe"] == "stream" {
                            let mut values = read(&ctl);
                            values["features"] = first["features"].take();
                            first = values;
                        }
                        let mut packet = first;
                        loop {
                            let more = packet["probe"] == "stream";
                            if !publish(packet) || !more || rx.recv().is_err() {
                                break;
                            }
                            packet = read(&ctl);
                        }
                    }
                    Err(error) => {
                        publish(connection_error(&error));
                    }
                }
            }
            unsafe {
                CoUninitialize();
            }
        })?;
        Ok(Self { request, replies })
    }
}

#[derive(Default)]
pub struct Monitor {
    worker: Option<Worker>,
    sent: Option<Instant>,
    stopped: bool,
    discard: bool,
}
impl Monitor {
    // Keep an outstanding worker until it replies. A hung driver cannot create a growing
    // queue or one blocked thread per retry. Never join it on the window thread.
    pub fn reset(&mut self) {
        if self.sent.is_some() {
            self.discard = true;
        } else {
            *self = Self::default();
        }
    }
    pub fn poll(&mut self, provider: Provider, wake: impl Fn() -> bool + Send + 'static) -> Option<Value> {
        if provider == Provider::Windows {
            return None;
        }
        if let Some(when) = self.sent {
            if when.elapsed() >= Duration::from_secs(6) && !self.stopped {
                self.stopped = true;
                return Some(json!({"probe":"slow","features":{},"samples":[],"duty":[]}));
            }
            return None;
        }
        if self.stopped {
            return None;
        }
        let first = self.worker.is_none();
        if first {
            self.worker = Worker::start(provider, wake).ok();
        }
        if self.worker.as_ref().is_some_and(|w| w.request.try_send(()).is_ok()) {
            self.sent = Some(Instant::now());
            first.then(|| json!({"probe":"checking","features":{},"samples":[],"duty":[]}))
        } else {
            self.stopped = true;
            Some(unavailable())
        }
    }
    pub fn receive(&mut self) -> Option<Value> {
        let packet = self.worker.as_ref()?.replies.try_recv().ok()?;
        let sent = self.sent.take()?;
        if self.discard {
            *self = Self::default();
            return None;
        }
        if self.stopped || sent.elapsed() >= Duration::from_secs(6) {
            self.stopped = true;
            return Some(unavailable());
        }
        self.stopped = packet["probe"] != "stream";
        Some(packet)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controller::mock::Mock;
    fn sample() -> Controller<Mock> {
        let hw = Mock::pt515();
        let caps = Capabilities::detect(&hw);
        Controller::new(hw, caps, Settings::default())
    }
    #[test]
    fn permission_is_distinct_from_missing_driver_without_leaking_os_text() {
        for code in ["0x80041003", "0x80070005"] {
            let packet = connection_error(&Error::Wmi(format!("{code} PRIVATE")));
            assert_eq!(packet["probe"], "permission");
            assert!(!packet.to_string().contains("PRIVATE"));
        }
        assert_eq!(connection_error(&Error::Wmi("0x80041010".into()))["probe"], "unavailable");
    }
    #[test]
    fn only_matched_layout_streams() {
        let mut ctl = sample();
        let report = inventory(&ctl, Provider::Triton515);
        assert_eq!(report["probe"], "stream");
        assert!(report["features"].get("eco").is_none());
        assert_eq!(inventory(&ctl, Provider::AcerProbe)["probe"], "inventory");
        assert_eq!(read(&ctl)["samples"], json!([77, 59, 62, 2960, 4274, 4062]));
        assert_eq!(read(&ctl)["duty"], json!([38, 19, 18]));
        ctl.caps.fan_slots = 1;
        assert_eq!(inventory(&ctl, Provider::Triton515)["probe"], "mismatch");
        *ctl.hw.wmi_down.borrow_mut() = true;
        assert_eq!(read(&ctl)["probe"], "lost");
        assert!(read(&ctl)["samples"][0].is_null());
        assert_eq!(ctl.hw.sets().len(), 0);
        assert!(ctl.hw.byte_calls.borrow().is_empty());
    }
    #[test]
    fn no_vendor_worker_for_windows() {
        let mut monitor = Monitor::default();
        assert!(monitor.poll(Provider::Windows, || true).is_none());
        assert!(monitor.worker.is_none());
    }
    #[test]
    fn timeout_and_cancel_drop_late_results_without_restarting() {
        let (request, _rx) = mpsc::sync_channel(1);
        let (tx, replies) = mpsc::sync_channel(1);
        let mut monitor = Monitor {
            worker: Some(Worker { request, replies }),
            sent: Instant::now().checked_sub(Duration::from_secs(7)),
            ..Default::default()
        };
        let poll = |m: &mut Monitor| m.poll(Provider::Triton515, || true);
        assert_eq!(poll(&mut monitor).unwrap()["probe"], "slow");
        assert!(poll(&mut monitor).is_none());
        monitor.reset();
        assert!(poll(&mut monitor).is_none());
        tx.send(json!({"probe":"stream"})).unwrap();
        assert!(monitor.receive().is_none());
        assert!(monitor.worker.is_none());
    }
}
