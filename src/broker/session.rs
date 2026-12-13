//! All mutations, power checks, hardware events and curve deadlines live here.
//! The pipe thread cannot block the cooling loop, even if the client stops reading.
use super::pipe;
use crate::{
    controller::{Backend, Capabilities, Controller, Error, TurboButton},
    device::acer::{apply, capabilities, state},
    eco_limits::WindowsEcoLimiter,
    protocol::{decode_event, GpuMode, HwEvent, Sensor},
    settings,
    system::{power_status, remember_pending_gpu_mode},
    wmi::{EventStream, Wmi},
};
use serde_json::{json, Value};
use std::{
    fs::File,
    io,
    sync::mpsc::{self, RecvTimeoutError},
    time::{Duration, Instant},
};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

/// Build the controller and put the saved settings back on the hardware. Returns it, whether a
/// settings file existed, and the start-up status line.
fn start_controller(wmi: Wmi, caps: Capabilities) -> (Controller<Wmi>, bool, String) {
    let saved = crate::system::as_plain_user(|| Ok(settings::load())).ok().flatten();
    let has_saved_settings = saved.is_some();
    let mut ctl = Controller::new(wmi, caps, settings::Settings::default());
    ctl.read_power = Some(power_status);
    ctl.limiter = Box::new(WindowsEcoLimiter);
    let (ac, pct) = power_status();
    ctl.power.update(ac, pct);
    ctl.settings = match saved {
        Some(mut s) => {
            // Saved Turbo does not come back on battery.
            if !ctl.power.allowed() {
                s.turbo = false;
            }
            s
        }
        // No settings yet: show what the firmware has, change nothing.
        None => ctl.read_state(),
    };
    ctl.prime_mode_curve();
    // Boot animation and LCD overdrive may have been changed in BIOS setup, USB charging in
    // Acer Care Center: show what the firmware holds (and remember it) instead of
    // overwriting it with the saved value.
    if has_saved_settings && ctl.sync_firmware_owned() {
        let _ = settings::save(&ctl.settings);
    }
    let restore_err = if has_saved_settings { ctl.restore().err() } else { None };
    // Re-apply Eco's OS limits, or clean up after a crash that left them on.
    let limits_note = match ctl.sync_limits() {
        Ok(n) => n,
        Err(e) => Some(e.to_string()),
    };

    let status = match restore_err {
        Some(e) => format!("Could not restore settings: {e}"),
        None if has_saved_settings => "Settings restored".into(),
        None => "Ready".into(),
    };
    let status = match limits_note {
        Some(n) => format!("{status} ({n})"),
        None => status,
    };
    (ctl, has_saved_settings, status)
}

fn compatible(c: &Capabilities) -> bool {
    c.fan_slots == 0b1_1001 && c.sensors.contains(&Sensor::CpuTemp) && c.sensors.contains(&Sensor::GpuTemp)
}
fn sample<B: Backend>(ctl: &Controller<B>) -> Value {
    let mut samples = [None; 6];
    let mut duty = [None; 3];
    for (s, value) in ctl.read_sensors() {
        if let Some(i) = Sensor::ALL.iter().position(|&k| k == s) {
            samples[i] = value;
            if i >= 3 {
                duty[i - 3] = ctl.read_fan_duty(s);
            }
        }
    }
    let (ac, battery) = power_status();
    let mut gate = ctl.power;
    gate.update(ac, battery);
    json!({"samples":samples,"duty":duty,"battery":battery,"ac":ac,"allowed":gate.allowed()})
}
fn change<B: Backend>(ctl: &mut Controller<B>, key: &str, arg: &Value) -> Result<Option<String>, Error> {
    if key == "mux" {
        let m = arg
            .as_u64()
            .and_then(|v| u8::try_from(v).ok())
            .and_then(GpuMode::from_u8)
            .ok_or(Error::Range("GPU mode"))?;
        ctl.set_gpu_mode(m)?;
        return Ok(remember_pending_gpu_mode(m as u8).err().map(|e| e.to_string()));
    }
    apply(ctl, key, arg)
}

struct Session {
    ctl: Controller<Wmi>,
    saved: bool,
    poll_button: bool,
    status: Option<String>,
    changed: bool,
}
impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.ctl.set_turbo_events(false);
        self.ctl.release_modes_on_exit();
    }
}
impl Session {
    fn watch(&mut self) {
        let want = self.ctl.caps.turbo_flag && self.ctl.settings.turbo_button;
        self.poll_button = self.ctl.set_turbo_events(want).is_err() && want;
    }
    fn save(&mut self) -> bool {
        self.saved = true;
        settings::save(&self.ctl.settings).is_ok()
    }
    fn button(&mut self) {
        if !self.ctl.settings.turbo_button {
            return;
        }
        self.status = Some(match self.ctl.poll_turbo_button() {
            Ok(TurboButton::Unchanged) => return,
            Ok(TurboButton::On) => "Turbo on (button)".into(),
            Ok(TurboButton::Off) => "Turbo off (button)".into(),
            Ok(TurboButton::RefusedOnBattery) => Error::NeedsAc.to_string(),
            Err(e) => {
                self.status = Some(e.to_string());
                return;
            }
        });
        if !self.save() {
            self.status = Some("Could not save changes".into());
        }
    }
    fn power(&mut self, resumed: bool) {
        let (ac, pct) = power_status();
        match self.ctl.on_power(ac, pct) {
            Ok(Some(note)) => self.status = Some(note.into()),
            Err(e) => self.status = Some(e.to_string()),
            Ok(None) => {}
        }
        if resumed {
            if self.saved {
                if self.ctl.sync_firmware_owned() {
                    self.save();
                }
                if let Err(e) = self.ctl.restore() {
                    self.status = Some(e.to_string());
                }
                if self.ctl.settings.eco {
                    if let Err(e) = self.ctl.sync_limits() {
                        self.status = Some(e.to_string());
                    }
                }
            }
            self.watch();
        }
    }
    fn reply(&mut self, key: &str, arg: &Value) -> Value {
        let mut out = json!({});
        match key {
            "start" => out["caps"] = capabilities(&self.ctl),
            "heartbeat" | "sample" => {
                if key == "sample" {
                    out = sample(&self.ctl);
                }
                if self.status.is_none() && !self.changed {
                    return if key == "sample" { out } else { Value::Null };
                }
            }
            "power" => self.power(arg == true),
            _ => match change(&mut self.ctl, key, arg) {
                Ok(note) => {
                    if key == "watch" {
                        self.watch();
                    }
                    if key == "mux" || self.save() {
                        out["ok"] = json!(key);
                        out["note"] = json!(note);
                        if key == "mux" {
                            out["mux"] = arg.clone();
                        }
                    } else {
                        out["error"] = json!("save");
                    }
                }
                Err(e) => out["error"] = json!(e.to_string()),
            },
        }
        self.changed = false;
        out["status"] = json!(self.status.take());
        out["state"] = state(&self.ctl);
        out["ini"] = json!(settings::serialize(&self.ctl.settings));
        out
    }
}

enum Input {
    Request(Value),
    Button,
    Disconnected,
}
fn transport(file: &File, tx: &mpsc::SyncSender<Input>, rx: &mpsc::Receiver<Value>) -> io::Result<()> {
    loop {
        let command = pipe::receive(file)?;
        tx.send(Input::Request(command)).map_err(io::Error::other)?;
        pipe::send(file, &rx.recv().map_err(io::Error::other)?)?;
    }
}
fn listen(tx: &mpsc::SyncSender<Input>) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    loop {
        if let Ok(events) = EventStream::open() {
            if tx.send(Input::Button).is_err() {
                return;
            }
            while let Ok(detail) = events.next() {
                if matches!(decode_event(&detail), Some(HwEvent::TurboKey)) && tx.send(Input::Button).is_err() {
                    return;
                }
            }
        }
        std::thread::sleep(Duration::from_secs(5));
    }
}
fn open() -> Result<Session, String> {
    let wmi = Wmi::connect().map_err(|e| e.to_string())?;
    let caps = Capabilities::detect(&wmi);
    if !compatible(&caps) {
        return Err("layout".into());
    }
    let (ctl, saved, status) = start_controller(wmi, caps);
    let mut session = Session { ctl, saved, status: Some(status), changed: true, poll_button: false };
    session.watch();
    Ok(session)
}
pub(super) fn serve(file: File) -> io::Result<()> {
    let (tx, rx) = mpsc::sync_channel(8);
    let (out, answers) = mpsc::sync_channel(1);
    let io_tx = tx.clone();
    std::thread::spawn(move || {
        let _ = transport(&file, &io_tx, &answers);
        let _ = io_tx.send(Input::Disconnected);
    });
    let Ok(Input::Request(hello)) = rx.recv_timeout(Duration::from_secs(10)) else { return Ok(()) };
    if hello != json!(["start", 1]) {
        return Ok(());
    }
    let mut s = match open() {
        Ok(s) => s,
        Err(reason) => {
            let _ = out.send(json!({"denied":reason}));
            let _ = rx.recv_timeout(Duration::from_secs(2));
            return Ok(());
        }
    };
    out.send(s.reply("start", &Value::Null)).map_err(io::Error::other)?;
    std::thread::spawn(move || listen(&tx));
    let mut missed = 0;
    let start = Instant::now();
    let mut next = start + Duration::from_secs(1);
    let mut curve = start + Duration::from_secs(2);
    loop {
        let now = Instant::now();
        if now >= next {
            // Count wakeups so time spent asleep does not expire the session.
            missed += 1;
            if missed >= 15 {
                break;
            }
            s.power(false);
            if s.poll_button {
                s.button();
            }
            next = now + Duration::from_secs(1);
        }
        if now >= curve {
            match s.ctl.curve_tick() {
                Ok(Some(_)) => s.changed = true,
                Err(e) => s.status = Some(e.to_string()),
                Ok(None) => {}
            }
            curve = now + Duration::from_secs(2);
        }
        match rx.recv_timeout(next.min(curve).saturating_duration_since(Instant::now())) {
            Ok(Input::Request(command)) => {
                let Some([Value::String(key), arg]) = command.as_array().map(Vec::as_slice) else { break };
                if key == "start" {
                    break;
                }
                missed = 0;
                out.send(s.reply(key, arg)).map_err(io::Error::other)?;
            }
            Ok(Input::Button) => s.button(),
            Err(RecvTimeoutError::Timeout) => {}
            _ => break,
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controller::mock::Mock;
    #[test]
    fn verify_layout_before_restore() {
        let hw = Mock::pt515();
        let mut caps = Capabilities::detect(&hw);
        assert!(compatible(&caps));
        for slots in [0, 1, 9, 31] {
            caps.fan_slots = slots;
            assert!(!compatible(&caps));
        }
        caps.fan_slots = 25;
        caps.sensors.retain(|s| *s != Sensor::GpuTemp);
        assert!(!compatible(&caps));
        assert_eq!(hw.sets().len(), 0);
    }
    #[test]
    fn reject_untrusted_requests() {
        let hw = Mock::pt515();
        let caps = Capabilities::detect(&hw);
        let mut ctl = Controller::new(hw, caps, settings::Settings::default());
        for key in ["shell", "start", "mux", "path", "wmi", "restore", "restart", "power", "prefs"] {
            assert!(change(&mut ctl, key, &json!(257)).is_err());
        }
        assert_eq!(ctl.hw.sets().len(), 0);
    }
}
