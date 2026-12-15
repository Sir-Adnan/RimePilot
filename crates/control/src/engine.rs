//! Serialise edits, shortcuts and automatic profiles against confirmed helper state.
use super::{hotkeys::Hotkeys, rules, supported, Client, Event, SyncSender, PROFILES};
use rimepilot_hardware::profiles::Target;
use serde_json::{json, Value};
use std::sync::mpsc::{self, TryRecvError};

type Result<T> = std::result::Result<T, String>;

pub(super) trait Transport {
    fn send(&self, key: &str, arg: &Value) -> bool;
    fn receive(&self) -> Result<Option<Value>>;
    fn checking(&self) -> bool;
}
impl Transport for Client {
    fn send(&self, key: &str, arg: &Value) -> bool {
        Client::send(self, key, arg)
    }
    fn receive(&self) -> Result<Option<Value>> {
        match self.replies.try_recv() {
            Ok(reply) => reply.map(Some),
            Err(TryRecvError::Empty) => Ok(None),
            Err(TryRecvError::Disconnected) => Err("helper-unavailable".into()),
        }
    }
    fn checking(&self) -> bool {
        Client::checking(self)
    }
}

struct Automatic {
    config: rules::Config,
    matched: i32,
    token: u64,
    _watch: Option<mpsc::Sender<()>>,
}

impl Automatic {
    fn target(&self) -> Option<Target> {
        self.config.target(self.matched)
    }
}

fn pending(auto: Option<&Automatic>, state: &Value) -> Option<Value> {
    let target = auto.and_then(Automatic::target);
    let threshold = auto.filter(|_| target == Some(Target::Balanced)).map_or(0, |a| a.config.threshold);
    if target.map(Target::name) == state["game"].as_str()
        && u64::from(threshold) == state["guard"].as_u64().unwrap_or(0)
    {
        return None;
    }
    Some(if threshold == 0 { json!(target.map(Target::name)) } else { json!(["balanced", threshold]) })
}

pub(super) struct Engine<T> {
    client: T,
    peek: Option<super::Peek>,
    events: SyncSender<Event>,
    checked: bool,
    state: Value,
    caps: Value,
    busy: bool,
    hold: bool,
    automatic: Option<Automatic>,
    keys: Option<Hotkeys>,
}

impl<T: Transport> Engine<T> {
    pub(super) fn new(client: T, events: SyncSender<Event>) -> Self {
        Self {
            client,
            peek: None,
            events,
            checked: false,
            state: Value::Null,
            caps: Value::Null,
            busy: false,
            hold: false,
            automatic: None,
            keys: None,
        }
    }

    fn send(&self, key: &str, arg: &Value) -> Result<()> {
        self.client.send(key, arg).then_some(()).ok_or_else(|| "helper-unavailable".into())
    }

    fn edit(&mut self, key: &str, arg: &Value) -> Result<()> {
        self.send(key, arg)?;
        self.busy = true;
        Ok(())
    }

    fn set_rules(&mut self, arg: &Value, serial: &mut u64) -> bool {
        if arg.is_null() {
            self.automatic = None;
            return true;
        }
        let Some([raw, index]) = arg.as_array().map(Vec::as_slice) else { return false };
        let Some(config) = raw.as_str().and_then(rules::Config::parse) else { return false };
        let Some(matched) = index.as_i64().and_then(|v| i32::try_from(v).ok()) else { return false };
        if self.state["mode"] == "turbo"
            || self.automatic.is_some()
            || !(-2..config.games.len() as i32).contains(&matched)
            || (config.games.is_empty() && !config.battery)
        {
            return false;
        }
        *serial = serial.wrapping_add(1);
        let token = *serial;
        let watch = if config.games.is_empty() {
            None
        } else {
            let tx = self.events.clone();
            let Some(watch) = rules::watch(&config.games, matched, move |n| tx.send(Event::Match(token, n)).is_ok())
            else {
                return false;
            };
            Some(watch)
        };
        self.automatic = Some(Automatic { config, matched, token, _watch: watch });
        true
    }

    fn request(&mut self, request: Value, serial: &mut u64) -> Result<Option<Value>> {
        let Some([Value::String(key), arg]) = request.as_array().map(Vec::as_slice) else {
            return Err("helper-unavailable".into());
        };
        match key.as_str() {
            "hold" if arg.is_boolean() => self.hold = arg == true,
            _ if !self.state.is_object() => return Err("helper-unavailable".into()),
            "sample" if arg.is_null() => self.send(key, arg)?,
            "keys" if arg.is_boolean() => {
                if arg == false {
                    self.keys = None;
                } else if self.keys.is_none() {
                    let tx = self.events.clone();
                    self.keys = Hotkeys::register(move |id, n| tx.send(Event::Shortcut(id, n)).is_ok());
                }
                return Ok(Some(json!({"keys":self.keys.is_some(), "unavailable":arg == true && self.keys.is_none()})));
            }
            "rules" => {
                if !self.set_rules(arg, serial) {
                    return Ok(Some(json!({"paused":2})));
                }
            }
            "mode" | "fan" | "pct" | "smart" | "boost" | "curve" | "oc" | "mux" | "lcd" | "effect" | "brightness"
            | "speed" | "direction" | "color" | "palette" | "zone" | "win" | "boot" | "watch" | "timeout" | "usb"
            | "release" => {
                if self.busy {
                    return Ok(Some(json!({"rejected":true})));
                }
                self.edit(key, arg)?;
            }
            _ => return Err("helper-unavailable".into()),
        }
        Ok(None)
    }

    fn observe(&mut self, packet: &mut Value) -> Result<()> {
        if !self.state.is_object() {
            if !packet["caps"].is_object() || !packet["state"].is_object() {
                return Err("helper-unavailable".into());
            }
            self.caps = packet["caps"].clone();
        }
        if packet["ok"].is_string() || packet["error"].is_string() {
            self.busy = false;
        }
        // Settings serialization is internal to the helper. No renderer needs it.
        if let Some(fields) = packet.as_object_mut() {
            fields.remove("ini");
        }
        if packet["state"].is_object() {
            let failed = packet["error"].is_string();
            if self.automatic.is_some()
                && (failed
                    || packet["state"]["mode"] == "turbo"
                    || (self.state["game"].is_string() && packet["state"]["game"].is_null() && packet["ok"] != "game")
                    || matches!(packet["ok"].as_str(), Some("mode" | "oc" | "pct" | "fan")))
            {
                self.automatic = None;
                packet["paused"] = json!(if failed { 2 } else { 1 });
            }
            self.state = packet["state"].clone();
        }
        Ok(())
    }

    fn tray_presets(&self) -> [bool; 3] {
        let ready = self.state.is_object()
            && !self.busy
            && !self.hold
            && self.automatic.is_none()
            && !self.state["game"].is_string()
            && self.state["fallback"] != true;
        std::array::from_fn(|i| ready && supported(&self.caps, PROFILES[i]))
    }

    pub(super) fn advance(
        &mut self,
        event: Event,
        serial: &mut u64,
        deliver: &mut impl FnMut(Value) -> bool,
    ) -> Result<()> {
        let mut publish = |packet| deliver(packet).then_some(()).ok_or_else(|| "helper-unavailable".to_owned());
        if !self.checked && self.client.checking() {
            self.checked = true;
            publish(json!({"checking":true}))?;
        }
        while let Some(mut packet) = self.client.receive()? {
            self.observe(&mut packet)?;
            if let Some(readings) = packet.get_mut("peek").map(Value::take) {
                // Publish any simultaneous change before waking the native menu.
                if packet["state"].is_object() {
                    publish(packet)?;
                }
                if let Some(done) = self.peek.take() {
                    done(super::TrayView { readings, presets: self.tray_presets() });
                }
                continue;
            }
            publish(packet)?;
        }
        match event {
            Event::Peek(done) if self.state.is_object() => {
                // A quick reopen may join a read already in flight.
                if self.peek.replace(done).is_none() {
                    self.send("peek", &Value::Null)?;
                }
            }
            Event::Preset(n) => {
                if self.tray_presets().get(n) == Some(&true) {
                    self.edit("mode", &json!(PROFILES[n]))?;
                    publish(json!({"applying":true}))?;
                }
            }
            Event::Snapshot => {
                // Never replay an edit, a write acknowledgement or stale telemetry.
                // The new renderer requests fresh sensor and power data separately.
                if !self.state.is_object() || self.hold {
                    return Err("lost-control".into());
                }
                let mut view = json!({
                    "snapshot":true, "caps":self.caps, "state":self.state,
                    "busy":self.busy, "keys":self.keys.is_some(),
                });
                if let Some(auto) = &self.automatic {
                    view["rules"] = json!(rules::encode(&auto.config));
                    view["matched"] = json!(auto.matched);
                }
                publish(view)?;
            }
            Event::Request(value) => {
                if let Some(packet) = self.request(value, serial)? {
                    publish(packet)?;
                }
            }
            Event::Resume if self.state.is_object() => self.send("power", &json!(true))?,
            Event::Match(token, n) => {
                if let Some(auto) = self.automatic.as_mut().filter(|a| a.token == token && a.matched != n) {
                    auto.matched = n;
                    publish(json!({"matched": n}))?;
                }
            }
            Event::Shortcut(id, n) if !self.busy && !self.hold && self.keys.as_ref().is_some_and(|k| k.0 == id) => {
                if let Some(mode) = PROFILES.get(n).filter(|m| supported(&self.caps, m)) {
                    self.edit("mode", &json!(mode))?;
                    publish(json!({"applying":true}))?;
                }
            }
            _ => {}
        }
        if !self.busy && self.state.is_object() {
            if let Some(arg) = pending(self.automatic.as_ref(), &self.state).filter(|arg| !self.hold || arg.is_null()) {
                self.edit("game", &arg)?;
                publish(json!({"applying":true}))?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
