//! All mutations, power checks, hardware events and curve deadlines live here.
//! The pipe thread cannot block the cooling loop, even if the client stops reading.
use super::{
    cooling::{Cooldown, FanChecks},
    idle_light::IdleLight,
    pipe,
    recovery::{self, Recovery, ECO, EVENTS, FANS, TURBO},
    Startup,
};
use crate::{
    controller::{Backend, Capabilities, Controller, Error, TurboButton},
    device::acer::{apply, capabilities, compatible, readings, state},
    eco_limits::WindowsEcoLimiter,
    profiles::{valid_threshold, Decision, Graphics, Policy, Priority, Target},
    protocol::{decode_event, GpuMode, HwEvent},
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

fn sample<B: Backend>(ctl: &Controller<B>) -> Value {
    let mut out = readings(ctl);
    let (ac, battery) = power_status();
    let mut gate = ctl.power;
    gate.update(ac, battery);
    out["ac"] = json!(ac);
    out["battery"] = json!(battery);
    out["allowed"] = json!(gate.allowed());
    out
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

#[derive(Clone, Copy)]
struct Game {
    previous: &'static str,
    requested: Target,
    limit: u8,
    policy: Policy,
}

impl Game {
    fn parse(arg: &Value) -> Option<(Target, u8, Priority)> {
        if let Some(name) = arg.as_str() {
            return Some((Target::parse(name)?, 0, Priority::Normal));
        }
        let (mode, limit, priority) = match arg.as_array()?.as_slice() {
            [mode, limit] => (mode, limit, Priority::Normal),
            [mode, limit, value] if mode == "adaptive" => {
                let priority = Priority::parse(value.as_u64()?)?;
                if priority == Priority::Normal {
                    return None;
                }
                (mode, limit, priority)
            }
            _ => return None,
        };
        let limit = u8::try_from(limit.as_u64()?).ok()?;
        let target = Target::parse(mode.as_str()?)?;
        (matches!(target, Target::Balanced | Target::Adaptive)
            && (limit != 0 || priority != Priority::Normal)
            && valid_threshold(limit))
        .then_some((target, limit, priority))
    }
    fn decision(self) -> Decision {
        self.policy.decision(self.requested)
    }
}

struct Session<B: Backend> {
    ctl: Controller<B>,
    recovery: Recovery,
    game: Option<Game>,
    cooldown: Option<Cooldown>,
    fan_checks: FanChecks,
    load: rimepilot_load::Sampler,
    graphics: Option<(Instant, Graphics)>,
    light: IdleLight,
    save_settings: fn(&settings::Settings) -> io::Result<()>,
    saved: bool,
    // Preserve a previously saved effect across non-lighting edits after Auto.
    // It must never enter live settings or be applied on resume.
    saved_lighting: Option<(crate::protocol::KbBacklight, [crate::protocol::Rgb; crate::protocol::KB_ZONES])>,
    poll_button: bool,
    status: Option<String>,
    changed: bool,
    ended: Option<&'static str>,
}

impl<B: Backend> Drop for Session<B> {
    fn drop(&mut self) {
        // Includes EOF, malformed input, a failed reply and heartbeat expiry.
        if self.ended.is_none() {
            self.end("released");
        }
    }
}

impl<B: Backend> Session<B> {
    fn new(ctl: Controller<B>, recovery: Recovery) -> Self {
        Self {
            ctl,
            recovery,
            game: None,
            cooldown: None,
            fan_checks: FanChecks::default(),
            load: rimepilot_load::Sampler::default(),
            graphics: None,
            light: IdleLight::default(),
            save_settings: settings::save,
            saved: false,
            saved_lighting: None,
            status: None,
            changed: true,
            poll_button: false,
            ended: None,
        }
    }

    fn end(&mut self, reason: &'static str) {
        if self.ended.is_none() {
            self.light.release(&self.ctl);
            self.ended = Some(if self.recovery.release(&mut self.ctl) { reason } else { "recovery-pending" });
        }
    }

    fn arm(&mut self, flags: u32) -> bool {
        if self.recovery.arm(flags).is_err() {
            self.end("recovery-storage");
            return false;
        }
        true
    }

    fn verify_fans(&mut self) {
        match self.ctl.confirm_fans() {
            Ok(true) => {}
            Err(Error::NotPresent(_)) => self.ended = Some("recovery-layout"),
            _ => self.end("fan-unconfirmed"),
        }
    }

    fn commit_profile(&mut self) {
        if self.recovery.owns(FANS) {
            self.verify_fans();
            if self.ended.is_some() {
                return;
            }
        }
        if self.recovery.owns(TURBO) && !self.ctl.confirm_turbo() {
            self.end("turbo-unconfirmed");
        } else if self.recovery.committed(&self.ctl.settings).is_err() {
            self.end("recovery-storage");
        }
    }

    fn start(&mut self, saved: Option<settings::Settings>, power: (bool, Option<u8>)) {
        if self.recovery.interrupted() {
            // The first approved connection after a crash is cleanup only.
            self.end("recovered");
            return;
        }
        self.ctl.power.update(false, None);
        self.ctl.power.update(power.0, power.1);
        if let Some(mut settings) = saved {
            if !self.ctl.power.allowed() || !self.turbo_available() {
                settings.turbo = false;
            }
            self.ctl.settings = settings;
            self.saved = true;
            self.status = Some("Settings restored".into());
            self.restore();
        } else {
            self.ctl.settings = self.ctl.read_state();
            self.status = Some("Ready".into());
        }
        if self.ended.is_none() {
            self.watch();
        }
    }

    fn start_automatic(
        &mut self,
        current: settings::Settings,
        saved: Option<settings::Settings>,
        policy: Startup,
        power: (bool, Option<u8>),
    ) {
        self.ctl.power.update(false, None);
        self.ctl.power.update(power.0, power.1);
        self.saved_lighting = saved.as_ref().filter(|s| s.restore_kb_lighting).map(|s| (s.kb, s.zones));
        self.ctl.settings = automatic(current, saved, policy);
        self.apply_startup();
        if self.ended.is_none() {
            self.watch();
        }
    }

    // Sign-in never restores unrelated firmware preferences, even after sleep.
    fn apply_startup(&mut self) {
        use crate::controller::part;
        if !self.arm(FANS | TURBO | recovery::profile(&self.ctl.settings)) {
            return;
        }
        self.ctl.prime_mode_curve();
        if self.ctl.apply(part::FANS | part::TURBO | part::GPU).is_err() {
            self.end("recovery-stopped");
            return;
        }
        if !self.sync_eco() {
            return;
        }
        self.commit_profile();
    }

    fn sync_eco(&mut self) -> bool {
        if self.ctl.settings.eco {
            match self.ctl.sync_limits() {
                Ok(Some(note)) => self.status = Some(note),
                Ok(None) => {}
                Err(_) => {
                    self.end("recovery-stopped");
                    return false;
                }
            }
        }
        true
    }

    fn restore(&mut self) {
        // Restore also writes both fan groups for a saved manual profile.
        if !self.arm(FANS | recovery::profile(&self.ctl.settings)) {
            return;
        }
        // A resume notification cannot bypass an existing sensor outage.
        if self.ctl.curve_fell_back_to_auto {
            self.ctl.reset_curve_samples();
        } else {
            self.ctl.prime_mode_curve();
        }
        let changed = self.ctl.sync_firmware_owned();
        if self.ctl.restore().is_err() {
            self.end("recovery-stopped");
            return;
        }
        if !self.sync_eco() {
            return;
        }
        self.commit_profile();
        if self.ended.is_none() && changed && !self.save() {
            self.status = Some("Could not save changes".into());
        }
    }

    fn turbo_available(&self) -> bool {
        self.ctl.caps.turbo_flag && self.ctl.caps.gpu_oc
    }

    fn watch(&mut self) {
        let want = self.turbo_available() && self.ctl.settings.turbo_button;
        self.poll_button = false;
        if want {
            if !self.arm(EVENTS) {
                return;
            }
            if self.ctl.set_turbo_events(true).is_ok() {
                return;
            }
            self.poll_button = true;
        } else if self.recovery.owns(EVENTS) && self.ctl.set_turbo_events(false).is_err() {
            self.end("recovery-stopped");
            return;
        }
        if self.recovery.disarm(EVENTS).is_err() {
            self.end("recovery-storage");
        }
    }

    fn save(&mut self) -> bool {
        self.saved = true;
        let mut settings = self.ctl.settings.clone();
        if let Some(game) = self.game {
            // Saving e.g. lighting during a game must preserve the permanent mode.
            settings.eco = game.previous == "eco";
            settings.balanced = game.previous == "balanced";
        }
        if !settings.restore_kb_lighting {
            if let Some((kb, zones)) = self.saved_lighting {
                settings.kb = kb;
                settings.zones = zones;
                settings.restore_kb_lighting = true;
            }
        }
        (self.save_settings)(&settings).is_ok()
    }

    fn button(&mut self) {
        if self.ended.is_some() || !self.turbo_available() || !self.ctl.settings.turbo_button {
            return;
        }
        let on = match self.ctl.turbo_change() {
            Ok(Some(on)) => on,
            Ok(None) => return,
            Err(e) => {
                self.status = Some(e.to_string());
                return;
            }
        };
        if !self.arm(FANS | TURBO) {
            return;
        }
        self.status = Some(match self.ctl.complete_turbo_button(on) {
            Ok(TurboButton::Unchanged) => return,
            Ok(TurboButton::On) => "Turbo on (button)".into(),
            Ok(TurboButton::Off) => "Turbo off (button)".into(),
            Ok(TurboButton::RefusedOnBattery) => Error::NeedsAc.to_string(),
            Err(_) => {
                self.end("recovery-stopped");
                return;
            }
        });
        if self.ctl.settings.turbo {
            self.disarm_game();
        }
        self.commit_profile();
        if self.ended.is_none() && !self.save() {
            self.status = Some("Could not save changes".into());
        }
    }

    fn power(&mut self, resumed: bool, source: (bool, Option<u8>)) {
        self.power_at(resumed, source, Instant::now());
    }

    fn power_at(&mut self, resumed: bool, (ac, pct): (bool, Option<u8>), now: Instant) {
        if self.ended.is_some() {
            return;
        }
        if resumed {
            let detected = Capabilities::detect(&self.ctl.hw);
            if detected.fan_slots != self.ctl.caps.fan_slots {
                // A stale slot mask must never be used, even for cleanup.
                self.ended = Some("recovery-layout");
                return;
            }
            if !compatible(&detected) || detected != self.ctl.caps {
                self.end("recovery-stopped");
                return;
            }
        }
        if resumed || ac || pct.is_none() || self.light.expired(now) {
            self.release_light();
        }
        let turbo = self.ctl.settings.turbo;
        match self.ctl.on_power(ac, pct) {
            Ok(Some(note)) => self.status = Some(note.into()),
            Err(_) => {
                self.end("recovery-stopped");
                return;
            }
            Ok(None) => {}
        }
        if turbo && !self.ctl.settings.turbo {
            self.commit_profile();
            if self.ended.is_some() {
                return;
            }
            if self.saved && !self.save() {
                self.status = Some("Could not save changes".into());
            }
        }
        if resumed {
            self.graphics = None;
            self.fan_checks = FanChecks::default();
            self.finish_cooldown();
            if self.ended.is_some() {
                return;
            }
        }
        if let Some(game) = &mut self.game {
            let before = game.decision();
            if resumed {
                game.policy.interrupt();
                self.load = rimepilot_load::Sampler::default();
            }
            game.policy.observe_power(self.ctl.power.allowed(), pct, game.requested == Target::Adaptive, now);
            if before != game.decision() {
                self.apply_game();
            }
        }
        if resumed && self.ended.is_none() {
            self.changed = true;
            if self.saved {
                self.restore();
            } else if self.ctl.active_curve().is_some() {
                // Sign-in and first-run sessions can own a temporary AutoPilot
                // curve without saved settings. Discard all pre-sleep samples.
                self.apply_startup();
            }
            if self.ended.is_none() {
                self.watch();
            }
        }
    }

    fn tick(&mut self) {
        self.tick_at(Instant::now());
    }

    fn tick_at(&mut self, now: Instant) {
        if self.ended.is_some() {
            return;
        }
        let was_auto = self.ctl.curve_fell_back_to_auto;
        let signal = self.ctl.sample.signal();
        match self.ctl.tick_fans(now) {
            Ok(true) => {
                self.changed = true;
                if was_auto != self.ctl.curve_fell_back_to_auto {
                    self.verify_fans();
                }
            }
            Err(_) => self.end("recovery-stopped"),
            Ok(false) => {}
        }
        if self.ended.is_some() {
            return;
        }
        self.changed |= signal != self.ctl.sample.signal();
        if self.fan_checks.stalled(&self.ctl, now) {
            self.end("fan-rpm");
            return;
        }
        if self.cooldown.as_mut().is_some_and(|c| c.finished(now, self.ctl.sample.pair)) {
            self.finish_cooldown();
            if self.ended.is_some() {
                return;
            }
        }
        let Some(game) = self.game else { return };
        if game.requested == Target::Adaptive && self.ctl.power.allowed() {
            let load = self.load.read();
            self.evaluate(
                now,
                self.ctl.adaptive_pair(),
                load.cpu.unwrap_or(-1),
                load.ram.and_then(|v| i32::try_from(v).ok()).unwrap_or(-1),
            );
        } else if game.limit != 0 {
            self.evaluate(now, self.ctl.sample.pair, -1, -1);
        }
    }

    fn evaluate(&mut self, now: Instant, pair: Option<[u16; 2]>, cpu: i32, ram: i32) {
        let Some(game) = self.game.as_mut() else { return };
        let before = game.decision();
        game.policy.temperatures(game.limit, pair, now);
        if game.requested == Target::Adaptive {
            let gpu = self.graphics.filter(|(at, _)| now.saturating_duration_since(*at) <= Duration::from_secs(5));
            game.policy.workload(cpu, ram, pair, gpu.map(|(_, value)| value), now);
        }
        if before != game.decision() {
            self.apply_game();
        }
    }

    fn release_light(&mut self) {
        let prior = self.light.status();
        self.light.release(&self.ctl);
        self.changed |= prior != self.light.status();
    }

    fn light_hint(&mut self, enable: bool, power: (Option<bool>, Option<u8>), now: Instant) {
        if enable
            && matches!(power, (Some(false), Some(0..=100)))
            && self.ctl.caps.kb_timeout
            && self.game.is_some_and(|g| g.requested == Target::Adaptive)
        {
            let prior = self.light.status();
            self.light.renew(&self.ctl, now);
            self.changed |= prior != self.light.status();
        } else {
            self.release_light();
        }
    }

    fn disarm_game(&mut self) {
        self.release_light();
        self.light = IdleLight::default();
        self.game = None;
        self.graphics = None;
        self.cooldown = None;
        self.fan_checks = FanChecks::default();
        self.ctl.sample.trends = Default::default();
        self.ctl.independent_cooling = false;
    }

    fn release_game(&mut self) {
        if let Some(game) = self.game {
            self.disarm_game();
            self.switch_game(game.previous);
            self.changed = true;
        }
    }

    fn finish_cooldown(&mut self) {
        if self.cooldown.take().is_some() {
            if self.game.is_some_and(|game| game.requested == Target::Standby) {
                self.release_game();
            } else {
                self.apply_game();
            }
        }
    }

    fn apply_game(&mut self) {
        let Some(game) = self.game else { return };
        let decision = game.decision();
        self.ctl.independent_cooling = true;
        // Hold the curve during a hot exit. Power loss and thermal limits
        // still take precedence, and a manual choice always cancels the tail.
        if self.cooldown.is_none() || decision != Decision::Standby {
            self.switch_game(decision.mode().unwrap_or(game.previous));
        }
        if self.ctl.active_curve().is_none() {
            self.ctl.sample.trends = Default::default();
            self.fan_checks = FanChecks::default();
        }
        self.changed = true;
    }

    fn switch_game(&mut self, mode: &str) {
        let s = &self.ctl.settings;
        if s.eco == (mode == "eco") && s.balanced == (mode == "balanced") {
            return;
        }
        let flags = if mode == "eco" { FANS | ECO } else { FANS };
        if !self.arm(flags) {
            return;
        }
        match change(&mut self.ctl, "mode", &json!(mode)) {
            Ok(note) => {
                if note.is_some() {
                    self.status = note;
                }
                self.commit_profile();
            }
            Err(_) => self.end("recovery-stopped"),
        }
    }

    fn game_profile(&mut self, arg: &Value, out: &mut Value) {
        let leaving = self.game.is_some_and(|g| matches!(g.requested, Target::Eco | Target::Balanced));
        if arg.is_null() {
            self.release_game();
        } else if arg == "after-game" && leaving {
            self.cooldown = Cooldown::begin(&self.ctl, Instant::now());
            if self.cooldown.is_none() {
                self.release_game();
            } else if let Some(game) = self.game.as_mut() {
                game.requested = Target::Standby;
                game.limit = 0;
                game.policy.clear_heat();
                self.apply_game();
            }
        } else {
            let Some((requested, limit, priority)) = Game::parse(arg) else {
                out["error"] = json!("Invalid game profile");
                return;
            };
            let s = &self.ctl.settings;
            if s.turbo || !compatible(&self.ctl.caps) {
                out["error"] = json!("Game profile unavailable");
                return;
            }
            let previous = if s.eco {
                "eco"
            } else if s.balanced {
                "balanced"
            } else {
                "manual"
            };
            let mut policy = self.game.map(|g| g.policy).unwrap_or_default();
            if self.game.is_none_or(|g| g.requested != requested) {
                self.release_light();
                self.graphics = None;
                self.load = rimepilot_load::Sampler::default();
                policy.reset_load();
            }
            if self.game.is_some_and(|g| g.limit != limit) {
                policy.clear_heat();
            }
            let now = Instant::now();
            self.cooldown =
                if requested == Target::Adaptive && leaving { Cooldown::begin(&self.ctl, now) } else { None };
            policy.set_priority(priority);
            policy.power(self.ctl.power.allowed(), now);
            self.game = Some(Game { previous: self.game.map_or(previous, |g| g.previous), requested, limit, policy });
            self.apply_game();
        }
        out["ok"] = json!("game");
    }

    fn edit(&mut self, key: &str, arg: &Value, out: &mut Value) {
        if key == "timeout" && self.game.is_some() {
            self.light.pause(&self.ctl);
        }
        let flags = match key {
            "mode" if arg == "eco" => FANS | ECO,
            "mode" if arg == "turbo" => FANS | TURBO,
            "oc" if arg == 2 => FANS | TURBO,
            "mode" | "fan" | "pct" => FANS,
            "oc" if self.recovery.owns(FANS) => FANS,
            _ => 0,
        };
        if (flags & TURBO != 0 || key == "watch" && arg == true) && !self.turbo_available() {
            out["error"] = json!(Error::NotPresent("Turbo").to_string());
            return;
        }
        let prior = self.recovery.pending();
        if !self.arm(flags) {
            return;
        }
        let was_turbo = self.ctl.settings.turbo;
        match change(&mut self.ctl, key, arg) {
            Ok(note) => {
                if matches!(key, "mode" | "oc" | "fan" | "pct") {
                    self.disarm_game();
                }
                if flags != 0 {
                    self.commit_profile();
                }
                if key == "watch" {
                    self.watch();
                }
                if self.ended.is_some() {
                    return;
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
            Err(e) => {
                if was_turbo && !self.ctl.settings.turbo {
                    self.commit_profile();
                } else if flags != 0 {
                    if matches!(e, Error::Hw(..) | Error::Wmi(_) | Error::Os(_)) {
                        self.end("recovery-stopped");
                    } else if self.recovery.disarm(flags & !prior).is_err() {
                        self.end("recovery-storage");
                    }
                }
                out["error"] = json!(e.to_string());
            }
        }
    }

    fn reply(&mut self, key: &str, arg: &Value) -> Value {
        if let Some(reason) = self.ended {
            return json!({"ended":reason});
        }
        let mut out = json!({});
        match key {
            "start" => {
                let mut caps = capabilities(&self.ctl);
                caps["graphics"] = json!(true);
                caps["priority"] = json!(true);
                caps["idleLight"] = json!(self.ctl.caps.kb_timeout);
                caps["turbo"] = json!(self.turbo_available());
                caps["watch"] = json!(self.turbo_available());
                out["caps"] = caps;
            }
            "peek" if arg.is_null() => {
                // A parked dashboard has no ongoing subscription. Send only
                // temperatures and RPMs, and keep pending state changes intact.
                out["peek"] = json!({"samples":crate::device::acer::sensor_values(&self.ctl)});
                if self.status.is_none() && !self.changed {
                    return out;
                }
            }
            "heartbeat" | "sample" => {
                if key == "sample" {
                    out = sample(&self.ctl);
                }
                if self.status.is_none() && !self.changed {
                    return if key == "sample" { out } else { Value::Null };
                }
            }
            "power" => self.power(arg == true, power_status()),
            "idleLight" if arg.is_boolean() => {
                self.light_hint(arg == true, crate::system::reported_power(), Instant::now());
                if !self.changed {
                    return Value::Null;
                }
            }
            "graphics" => {
                if self.game.is_some_and(|g| g.requested == Target::Adaptive) {
                    self.graphics = Graphics::parse(arg).map(|value| (Instant::now(), value));
                }
                return Value::Null;
            }
            "game" => self.game_profile(arg, &mut out),
            "smart" if arg.is_boolean() && compatible(&self.ctl.caps) => {
                self.ctl.smart_cooling = arg == true;
                out["ok"] = json!("smart");
            }
            "release" if arg.is_null() => self.end("released"),
            _ => self.edit(key, arg, &mut out),
        }
        if let Some(reason) = self.ended {
            return json!({"ended":reason});
        }
        self.changed = false;
        out["status"] = json!(self.status.take());
        out["state"] = state(&self.ctl);
        let tail_only = self.cooldown.is_some() && self.game.is_some_and(|g| g.requested == Target::Standby);
        out["state"]["game"] = json!(self.game.filter(|_| !tail_only).map(|g| g.requested.name()));
        out["state"]["afterGame"] = json!(self.cooldown.is_some());
        out["state"]["coolingReason"] = json!(self.ctl.sample.signal());
        out["state"]["priority"] = json!(self.game.map_or(0, |g| g.policy.priority() as u8));
        out["state"]["guard"] = json!(self.game.map_or(0, |g| g.limit));
        out["state"]["reason"] = json!(self.game.map(|g| g.decision().reason()));
        out["state"]["independent"] = json!(
            self.ctl.independent_cooling && self.ctl.active_curve().is_some() && !self.ctl.curve_fell_back_to_auto
        );
        out["state"]["smart"] = json!(self.ctl.smart_cooling);
        out["state"]["idleLight"] = json!(self.light.status());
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
fn verify() -> Result<(Wmi, Capabilities), String> {
    let wmi = Wmi::connect().map_err(|_| "sensor-denied")?;
    let caps = Capabilities::detect(&wmi);
    if !compatible(&caps) {
        return Err("layout".into());
    }
    Ok((wmi, caps))
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Activation {
    Manual,
    SignIn(Startup),
}

fn sign_in_allowed(ac_only: bool, power: Option<bool>, pending: bool, clean: bool) -> bool {
    !pending && clean && power.is_some_and(|ac| ac || !ac_only)
}

// Start from the device's current state. Never import an unattended Turbo,
// custom fan curve, GPU boost or a previous keyboard effect.
fn automatic(
    mut current: settings::Settings,
    saved: Option<settings::Settings>,
    policy: Startup,
) -> settings::Settings {
    current.fan_mode = [crate::protocol::FanMode::Auto; 2];
    current.turbo = false;
    current.gpu_oc = crate::protocol::GpuOc::Normal;
    current.eco = false;
    current.balanced = false;
    current.restore_kb_lighting = false;
    if let Some(saved) = saved {
        // Only a stock preset may run unattended. The underlying manual
        // controls, lighting, and overclock are never part of that preset.
        if policy == Startup::LastAc && !saved.turbo && saved.eco != saved.balanced {
            let stock = settings::Settings::default();
            current.eco = saved.eco && saved.eco_curve == stock.eco_curve && saved.eco_gpu_mhz == stock.eco_gpu_mhz;
            current.balanced = saved.balanced && saved.balanced_curve == stock.balanced_curve;
        }
        current.turbo_button = saved.turbo_button;
        current.eco_curve = saved.eco_curve;
        current.eco_gpu_mhz = saved.eco_gpu_mhz;
        current.balanced_curve = saved.balanced_curve;
        current.fan_pct = saved.fan_pct;
    }
    current
}

fn open(
    wmi: Wmi,
    caps: Capabilities,
    activation: Activation,
    active: &impl Fn() -> bool,
) -> Result<Session<Wmi>, String> {
    let mut recovery = Recovery::load().map_err(|_| "recovery-storage")?;
    let legacy = !recovery.interrupted() && crate::eco_limits::legacy_plan_pending();
    if let Activation::SignIn(policy) = activation {
        if !sign_in_allowed(
            policy.ac_only(),
            crate::system::reported_power().0,
            legacy || recovery.interrupted(),
            crate::conflicts::active_tools().is_ok_and(|tools| tools.is_empty()),
        ) {
            return Err("startup-skipped".into());
        }
    }
    if legacy {
        recovery.arm(ECO).map_err(|_| "recovery-storage")?;
    }
    let mut ctl = Controller::new(wmi, caps, settings::Settings::default());
    ctl.read_power = Some(power_status);
    ctl.limiter = Box::new(WindowsEcoLimiter);
    let mut session = Session::new(ctl, recovery);
    if let Activation::SignIn(policy) = activation {
        let current = session.ctl.read_state();
        let saved = settings::load().map_err(|_| "profile-storage")?;
        let (Some(ac), pct) = crate::system::reported_power() else { return Err("startup-skipped".into()) };
        if !active() || (policy.ac_only() && !ac) {
            return Err("startup-skipped".into());
        }
        session.start_automatic(current, saved, policy, (ac, pct));
    } else {
        let saved =
            if session.recovery.interrupted() { None } else { settings::load().map_err(|_| "profile-storage")? };
        if !active() {
            return Err("lost-control".into());
        }
        session.start(saved, power_status());
    }
    Ok(session)
}
// This role never constructs Session, loads preferences or subscribes to events.
// It has its own handshake and accepts only two argument-free requests.
fn read_only_reply<B: Backend>(ctl: &Controller<B>, command: &Value) -> Option<Value> {
    if command == &json!(["sample", null]) {
        Some(readings(ctl))
    } else if command == &json!(["heartbeat", null]) {
        Some(Value::Null)
    } else {
        None
    }
}

// An accepted connection alone cannot restore settings. After a potentially
// slow probe the writable role needs a fresh acknowledgement from the UI.
fn negotiate<T>(
    rx: &mpsc::Receiver<Input>,
    out: &mpsc::SyncSender<Value>,
    read_only: bool,
    inspect: impl FnOnce() -> Result<T, String>,
) -> Option<(T, Activation)> {
    let request = || match rx.recv_timeout(Duration::from_secs(10)) {
        Ok(Input::Request(message)) => Some(message),
        _ => None,
    };
    let role = if read_only { "observe" } else { "prepare" };
    if request()? != json!([role, 1]) {
        return None;
    }
    let pair = match inspect() {
        Ok(value) => value,
        Err(reason) => {
            let _ = out.send(json!({"denied":reason}));
            let _ = rx.recv_timeout(Duration::from_secs(2));
            return None;
        }
    };
    let activation = if read_only {
        Activation::Manual
    } else {
        out.send(json!({"verified":true})).ok()?;
        let command = request()?;
        if command == json!(["start", 1]) {
            Activation::Manual
        } else {
            Activation::SignIn(Startup::parse(&command)?)
        }
    };
    Some((pair, activation))
}

pub(super) fn observe(file: File) -> io::Result<()> {
    let (tx, rx) = mpsc::sync_channel(1);
    let (out, answers) = mpsc::sync_channel(1);
    std::thread::spawn(move || {
        let _ = transport(&file, &tx, &answers);
    });
    let Some(((hw, caps), _)) = negotiate(&rx, &out, true, verify) else { return Ok(()) };
    let ctl = Controller::new(hw, caps, settings::Settings::default());
    let mut packet = readings(&ctl);
    packet["probe"] = json!("observing");
    packet["features"] = capabilities(&ctl);
    out.send(packet).map_err(io::Error::other)?;
    while let Ok(Input::Request(command)) = rx.recv_timeout(Duration::from_secs(15)) {
        let Some(reply) = read_only_reply(&ctl, &command) else { break };
        out.send(reply).map_err(io::Error::other)?;
    }
    Ok(())
}

pub(super) fn serve(file: File, active: impl Fn() -> bool) -> io::Result<()> {
    let (tx, rx) = mpsc::sync_channel(8);
    let (out, answers) = mpsc::sync_channel(1);
    let io_tx = tx.clone();
    std::thread::spawn(move || {
        let _ = transport(&file, &io_tx, &answers);
        let _ = io_tx.send(Input::Disconnected);
    });
    let Some(((hw, caps), activation)) = negotiate(&rx, &out, false, verify) else { return Ok(()) };
    if !active() {
        return Ok(());
    }
    let mut s = match open(hw, caps, activation, &active) {
        Ok(s) => s,
        Err(reason) => {
            let _ = out.send(json!({"denied":reason}));
            let _ = rx.recv_timeout(Duration::from_secs(2));
            return Ok(());
        }
    };
    out.send(s.reply("start", &Value::Null)).map_err(io::Error::other)?;
    if s.ended.is_none() {
        std::thread::spawn(move || listen(&tx));
    }
    run_loop(&mut s, &rx, &out, Duration::from_secs(1), active)
}

fn run_loop<B: Backend>(
    s: &mut Session<B>,
    rx: &mpsc::Receiver<Input>,
    out: &mpsc::SyncSender<Value>,
    interval: Duration,
    active: impl Fn() -> bool,
) -> io::Result<()> {
    let mut missed = 0;
    let start = Instant::now();
    let mut next = start + interval;
    let mut curve = start + Duration::from_secs(2);
    while active() {
        let now = Instant::now();
        if now >= next {
            // Count wakeups so time spent asleep does not expire the session.
            missed += 1;
            if missed >= 15 {
                break;
            }
            // The UI's resume message can arrive after this thread wakes.
            // Revalidate first if the timer itself observed a long scheduling gap.
            let gap = now.saturating_duration_since(next) >= Duration::from_secs(5);
            s.power(gap, power_status());
            if s.poll_button {
                s.button();
            }
            next = Instant::now() + interval;
        }
        if now >= curve {
            s.tick();
            curve = Instant::now() + Duration::from_secs(2);
        }
        let incoming = rx.recv_timeout(next.min(curve).saturating_duration_since(Instant::now()));
        if !active() {
            break;
        }
        match incoming {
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
    use crate::{controller::mock::Mock, protocol::Sensor};
    #[test]
    fn unattended_control_requires_known_power_no_conflict_and_no_recovery() {
        for ac_only in [true, false] {
            assert!(sign_in_allowed(ac_only, Some(true), false, true));
            assert_eq!(sign_in_allowed(ac_only, Some(false), false, true), !ac_only);
            assert!(!sign_in_allowed(ac_only, None, false, true));
            assert!(!sign_in_allowed(ac_only, Some(true), true, true));
            assert!(!sign_in_allowed(ac_only, Some(true), false, false));
        }
    }
    #[test]
    fn control_requires_a_connected_client_after_verification() {
        for next in [None, Some(json!(["observe", 1])), Some(json!(["mode", "turbo"])), Some(json!(["start", 1]))] {
            let (tx, rx) = mpsc::sync_channel(2);
            let (out, replies) = mpsc::sync_channel(1);
            tx.send(Input::Request(json!(["prepare", 1]))).unwrap();
            let expected = next == Some(json!(["start", 1]));
            if let Some(value) = next {
                tx.send(Input::Request(value)).unwrap();
            }
            drop(tx);
            assert_eq!(negotiate(&rx, &out, false, || Ok(42)).is_some(), expected);
            assert_eq!(replies.try_recv().unwrap(), json!({"verified":true}));
        }
    }
    #[test]
    fn automatic_activation_needs_an_explicit_power_policy() {
        for policy in
            [json!(false), json!(true), json!(null), json!(1), json!("auto"), json!("last-ac"), json!("turbo")]
        {
            let (tx, rx) = mpsc::sync_channel(2);
            let (out, _answers) = mpsc::sync_channel(1);
            tx.send(Input::Request(json!(["prepare", 1]))).unwrap();
            tx.send(Input::Request(json!(["sign-in", policy]))).unwrap();
            let activated = negotiate(&rx, &out, false, || Ok(42));
            let expected = match policy {
                Value::Bool(true) => Some(Startup::AutoAc),
                Value::Bool(false) => Some(Startup::AutoAlways),
                Value::String(s) if s == "last-ac" => Some(Startup::LastAc),
                _ => None,
            };
            assert_eq!(activated, expected.map(|mode| (42, Activation::SignIn(mode))));
        }
    }

    #[test]
    fn wrong_role_or_version_never_opens_wmi() {
        for (role, read_only) in [
            (json!(["observe", 1]), false),
            (json!(["start", 1]), false),
            (json!(["prepare", 2]), false),
            (json!(["prepare", 1]), true),
        ] {
            let (tx, rx) = mpsc::sync_channel(1);
            let (out, _) = mpsc::sync_channel(1);
            tx.send(Input::Request(role)).unwrap();
            assert!(negotiate::<()>(&rx, &out, read_only, || panic!("unexpected probe")).is_none());
        }
    }
    #[test]
    fn failed_probe_cannot_activate_a_profile() {
        let (tx, rx) = mpsc::sync_channel(2);
        let (out, replies) = mpsc::sync_channel(1);
        tx.send(Input::Request(json!(["prepare", 1]))).unwrap();
        tx.send(Input::Request(json!(["start", 1]))).unwrap();
        assert!(negotiate::<()>(&rx, &out, false, || Err("layout".into())).is_none());
        assert_eq!(replies.try_recv().unwrap(), json!({"denied":"layout"}));
    }
    #[test]
    fn sensor_role_rejects_all_changes() {
        let hw = Mock::pt515();
        let caps = Capabilities::detect(&hw);
        let ctl = Controller::new(hw, caps, settings::Settings::default());
        for request in [
            json!(["mode", "auto"]),
            json!(["mode", "turbo"]),
            json!(["sample", true]),
            json!(["power", true]),
            json!(["start", 1]),
            json!(["release", null]),
            json!(["game", "balanced"]),
            json!(["smart", true]),
            json!(["idleLight", true]),
            json!(["fan", [0, "max"]]),
        ] {
            assert!(read_only_reply(&ctl, &request).is_none());
        }
        assert!(read_only_reply(&ctl, &json!(["sample", null])).unwrap()["samples"].is_array());
        assert_eq!(read_only_reply(&ctl, &json!(["heartbeat", null])), Some(Value::Null));
        assert_eq!(ctl.hw.sets().len(), 0);
    }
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

#[cfg(test)]
#[path = "recovery_tests.rs"]
mod recovery_tests;
