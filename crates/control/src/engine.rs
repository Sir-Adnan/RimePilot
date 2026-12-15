//! Serialise edits, shortcuts and automatic profiles against confirmed helper state.
use super::{display, hotkeys::Hotkeys, rules, supported, Client, Event, SyncSender, PROFILES};
use rimepilot_hardware::profiles::{Priority, Target};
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
    history: super::Decisions,
    config: rules::Config,
    matched: i32,
    token: u64,
    _watch: Option<mpsc::Sender<()>>,
    _activity: Option<mpsc::Sender<()>>,
    latest: Option<(std::time::Instant, super::activity::Reading)>,
    panel: Option<display::Worker>,
    policy: display::Policy,
    panel_status: [&'static str; 2],
}

fn activity_view(data: super::activity::Reading) -> Value {
    let r = data.report;
    json!({"kind":data.kind,"gpu":data.gpu,"mib":data.memory_mib,
        "seconds":r.seconds,"light":r.light,"heavy":r.heavy,"drain":r.drain,
        "lightSeconds":r.light_seconds,"heavySeconds":r.heavy_seconds,
        "fast":r.fast,"pace":r.pace})
}

impl Automatic {
    fn snapshot_activity(&mut self) -> Option<Value> {
        let (at, data) = self.latest?;
        // UI-only grace for the 6s battery cadence. Never replay GPU
        // input to the controller. An expired view must not suppress
        // an identical fresh sample after the renderer reconnects.
        let ttl = u64::from(data.report.pace.clamp(3, 6)) + 2;
        if at.elapsed() > std::time::Duration::from_secs(ttl) {
            self.latest = None;
            return None;
        }
        Some(activity_view(data))
    }

    fn target(&self) -> Option<Target> {
        self.config.target(self.matched)
    }
}

fn pending(auto: Option<&Automatic>, state: &Value) -> Option<Value> {
    let target = auto.and_then(Automatic::target);
    // Only a confirmed match ending can request a short cooling tail. Turning
    // AutoPilot off always releases, even while the service is cooling down.
    if state["afterGame"] == true && auto.is_none() {
        return Some(Value::Null);
    }
    if target.is_none()
        && auto.is_some_and(|a| a.matched == -1)
        && matches!(state["game"].as_str(), Some("balanced" | "eco"))
    {
        return Some(json!("after-game"));
    }
    let threshold =
        auto.filter(|_| matches!(target, Some(Target::Balanced | Target::Adaptive))).map_or(0, |a| a.config.threshold);
    let priority = auto.filter(|_| target == Some(Target::Adaptive)).map_or(Priority::Normal, |a| a.config.priority);
    if target.map(Target::name) == state["game"].as_str()
        && u64::from(priority as u8) == state["priority"].as_u64().unwrap_or(0)
        && u64::from(threshold) == state["guard"].as_u64().unwrap_or(0)
    {
        return None;
    }
    if priority != Priority::Normal {
        return Some(json!(["adaptive", threshold, priority as u8]));
    }
    Some(if threshold == 0 { json!(target.map(Target::name)) } else { json!([target.map(Target::name), threshold]) })
}

pub(super) struct Engine<T> {
    client: T,
    peek: Option<super::Peek>,
    events: SyncSender<Event>,
    checked: bool,
    parked: bool,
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
            parked: false,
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
            || (config.battery && config.priority != Priority::Normal && self.caps["priority"] != true)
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
        let tx = self.events.clone();
        let activity = super::activity::watch(move |data| {
            !matches!(tx.try_send(Event::Activity(token, data)), Err(mpsc::TrySendError::Disconnected(_)))
        });
        let tx = self.events.clone();
        let panel = display::Worker::start(if config.battery { config.display } else { 0 }, move |status| {
            let _ = tx.try_send(Event::Panel(token, status));
        });
        let panel_status = [if panel.is_some() && activity.is_some() { "waiting" } else { "unavailable" }; 2];
        self.automatic = Some(Automatic {
            history: Default::default(),
            config,
            matched,
            token,
            _watch: watch,
            _activity: activity,
            latest: None,
            panel,
            policy: display::Policy::default(),
            panel_status,
        });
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
            if let Some(auto) = &mut self.automatic {
                let reason = if self.state["reason"] == "standby" && self.state["afterGame"] == true {
                    Some("cooldown")
                } else {
                    self.state["reason"].as_str()
                };
                if (reason.is_some() || auto.target().is_none()) && auto.history.record(reason) && !self.parked {
                    packet["decisions"] = auto.history.snapshot();
                }
            }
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
            Event::Park => self.parked = true,
            Event::Snapshot => {
                // Never replay an edit, a write acknowledgement or stale telemetry.
                // The new renderer requests fresh sensor and power data separately.
                if !self.state.is_object() || self.hold {
                    return Err("lost-control".into());
                }
                self.parked = false;
                let mut view = json!({
                    "snapshot":true, "caps":self.caps, "state":self.state,
                    "busy":self.busy, "keys":self.keys.is_some(),
                });
                if let Some(auto) = &mut self.automatic {
                    view["decisions"] = auto.history.snapshot();
                    view["rules"] = json!(rules::encode(&auto.config));
                    view["panel"] = json!(auto.panel_status);
                    view["matched"] = json!(auto.matched);
                    if let Some(activity) = auto.snapshot_activity() {
                        view["activity"] = activity;
                    }
                }
                publish(view)?;
            }
            Event::Request(value) => {
                if let Some(packet) = self.request(value, serial)? {
                    publish(packet)?;
                }
            }
            Event::Resume if self.state.is_object() => {
                if let Some(auto) = &mut self.automatic {
                    auto.latest = None;
                    auto.policy = display::Policy::default();
                    if let Some(panel) = &auto.panel {
                        panel.update(display::Plan::Waiting);
                    }
                    if !self.parked {
                        publish(json!({"activity":{}}))?;
                    }
                }
                self.send("power", &json!(true))?;
            }
            Event::Panel(token, status) => {
                if let Some(auto) = self.automatic.as_mut().filter(|a| a.token == token) {
                    auto.panel_status = status;
                    if !self.parked {
                        publish(json!({"panel":status}))?;
                    }
                }
            }
            Event::Activity(token, data) => {
                if let Some(auto) = self.automatic.as_mut().filter(|a| a.token == token) {
                    let changed = !self.parked && auto.latest.is_none_or(|(_, previous)| !previous.same_view(data));
                    auto.latest = Some((std::time::Instant::now(), data));
                    if changed {
                        publish(json!({"activity":activity_view(data)}))?;
                    }
                    if auto.config.display != 0 && auto.config.battery {
                        let protected = data.protected
                            || data.video
                            || matches!(data.kind, "" | "game" | "video")
                            || auto.matched != -1
                            || self.hold
                            || self.state["game"] != "adaptive";
                        let plan = auto
                            .policy
                            .sample(
                                rimepilot_hardware::system::reported_power(),
                                protected,
                                data.kind == "idle",
                                std::time::Instant::now(),
                            )
                            .with_drain(data.report.fast);
                        if let Some(panel) = &auto.panel {
                            panel.update(plan);
                        }
                        if auto.config.display & 4 != 0
                            && self.caps["idleLight"] == true
                            && !self.busy
                            && self.state["game"] == "adaptive"
                        {
                            let save = matches!(plan, display::Plan::Save(_));
                            if (save
                                && !matches!(
                                    self.state["idleLight"].as_str(),
                                    Some("manual" | "unavailable" | "unchanged")
                                ))
                                || self.state["idleLight"] == "active"
                            {
                                self.client
                                    .send("idleLight", &json!(save))
                                    .then_some(())
                                    .ok_or("helper-unavailable")?;
                            }
                        }
                    }
                    if auto.target() == Some(Target::Adaptive)
                        && self.caps["graphics"] == true
                        && self.state["game"] == "adaptive"
                        && !matches!(self.state["reason"].as_str(), Some("power" | "reserve"))
                        && !self.busy
                    {
                        self.send("graphics", &json!([data.gpu, data.render, data.video]))?;
                    }
                }
            }
            Event::Match(token, n) => {
                if let Some(auto) = self.automatic.as_mut().filter(|a| a.token == token && a.matched != n) {
                    auto.matched = n;
                    auto.policy = display::Policy::default();
                    if let Some(panel) = &auto.panel {
                        panel.update(display::Plan::Protected);
                    }
                    if !self.parked {
                        publish(json!({"matched": n}))?;
                    }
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
