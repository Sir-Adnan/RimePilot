//! Session switches are never persisted or armed by a file import.
use super::{active, save_error, Bridge, Dashboard};
use crate::{control::rules, GameRule, Gaming, SessionStats};
use rimepilot_hardware::{
    controller::PowerGate,
    device::Device,
    profiles::{self, Policy, Priority, Target},
    settings, system,
};
use serde_json::{json, Value};
use slint::{ComponentHandle, ModelRc};
use std::{cell::RefCell, path::PathBuf, rc::Rc, sync::mpsc, time::Instant};

impl From<crate::control::activity::Report> for SessionStats {
    fn from(r: crate::control::activity::Report) -> Self {
        Self {
            seconds: r.seconds.min(i32::MAX as u32) as i32,
            light: i32::from(r.light),
            heavy: i32::from(r.heavy),
            light_seconds: r.light_seconds.min(i32::MAX as u32) as i32,
            heavy_seconds: r.heavy_seconds.min(i32::MAX as u32) as i32,
            drain: r.drain.map_or(-1, i32::from),
            fast: r.fast,
            pace: i32::from(r.pace),
        }
    }
}

#[derive(Default)]
pub(super) struct Automation {
    config: rules::Config,
    preview: Policy,
    history: crate::control::Decisions,
    display: crate::control::DisplayPolicy,
    gate: PowerGate,
    path: Option<PathBuf>,
    damaged: bool,
    watcher: Option<mpsc::Sender<()>>,
    activity: Option<mpsc::Sender<()>>,
    graphics: Option<(Instant, profiles::Graphics)>,
    generation: i32,
    mode: i32,
    matched: i32,
}
impl Automation {
    pub fn load(device: &Device, inspect: bool) -> Self {
        let path = if inspect { None } else { settings::profile_dir(device).map(|p| p.join("game-rules.json")) };
        let rules = path.as_deref().and_then(rules::load);
        Self {
            damaged: path.is_some() && rules.is_none(),
            path,
            config: Self::with_defaults(rules.unwrap_or_default()),
            matched: -1,
            ..Default::default()
        }
    }
    // With no game rules, keep the adaptive policy available.
    // Never rewrite old files on load or arm automation implicitly.
    fn with_defaults(mut config: rules::Config) -> rules::Config {
        if config.games.is_empty() {
            config.battery = true;
        }
        config
    }
    fn publish(&self, ui: &Dashboard) {
        let g = ui.global::<Gaming>();
        let rows: Vec<_> = self
            .config
            .games
            .iter()
            .map(|(name, mode)| GameRule { name: name.as_str().into(), eco: mode == "eco" })
            .collect();
        g.set_rules(ModelRc::from(rows.as_slice()));
        g.set_portable(serde_json::to_string(&self.config.games).unwrap_or_default().into());
        g.set_battery(self.config.battery);
        g.set_threshold(i32::from(self.config.threshold));
        g.set_priority(self.config.priority as i32);
        g.set_display_mask(i32::from(self.config.display));
        g.set_local(self.path.is_none());
        g.set_damaged(self.damaged);
    }
    fn edit(&mut self, ui: &Dashboard, index: i32, text: &str, eco: bool) -> bool {
        if self.mode != 0 || self.damaged {
            return false;
        }
        let mut next = self.config.games.clone();
        match index {
            -2 => {
                let Some(parsed) = rules::decode(text) else {
                    super::invalid(ui);
                    return false;
                };
                next = parsed;
            }
            -1 => next.push((text.trim().into(), if eco { "eco" } else { "balanced" }.into())),
            i if (i as usize) < next.len() => {
                if text == "toggle" {
                    next[i as usize].1 = if next[i as usize].1 == "eco" { "balanced" } else { "eco" }.into();
                } else {
                    next.remove(i as usize);
                }
            }
            _ => return false,
        }
        if rules::decode(&json!(next).to_string()).is_none() {
            ui.set_notice(
                if ui.get_fa() {
                    "نام فایل exe باید معتبر و یکتا باشد (حداکثر ۳۲ قانون)"
                } else {
                    "Use a unique .exe filename, up to 32 rules."
                }
                .into(),
            );
            return false;
        }
        self.store(ui, rules::Config { games: next, ..self.config })
    }
    fn store(&mut self, ui: &Dashboard, next: rules::Config) -> bool {
        let next = Self::with_defaults(next);
        if self.config == next {
            return true;
        }
        if self.path.as_deref().is_some_and(|p| rules::save(p, &next).is_none()) {
            save_error(ui);
            return false;
        }
        self.config = next;
        if self.path.is_some() {
            ui.set_confirmations(ui.get_confirmations().wrapping_add(1));
        }
        self.publish(ui);
        ui.set_notice("".into());
        true
    }
    pub fn stop(&mut self, ui: &Dashboard) {
        ui.global::<Gaming>().set_keys(false);
        self.watch(ui, 0);
    }
    fn watch(&mut self, ui: &Dashboard, mode: i32) {
        let g = ui.global::<Gaming>();
        g.set_pause_reason(0);
        self.preview = Policy::default();
        self.preview.set_priority(self.config.priority);
        self.history = Default::default();
        g.set_decisions(Default::default());
        self.display = Default::default();
        self.gate.update(false, None);
        g.set_reason("".into());
        g.set_brightness_state("".into());
        g.set_refresh_state("".into());
        g.set_keyboard_state("".into());
        g.set_cooling("".into());
        g.set_after_game(false);
        self.graphics = None;
        self.activity = None;
        g.set_stats(Default::default());
        g.set_activity("".into());
        g.set_gpu(-1);
        g.set_vram(-1);
        if self.mode == 0 || mode == 0 {
            self.matched = -1;
        }
        self.generation = self.generation.wrapping_add(1);
        let token = self.generation;
        self.watcher = None;
        if mode == 1 && !self.config.games.is_empty() {
            let weak = ui.as_weak();
            self.watcher = rules::watch(&self.config.games, self.matched, move |index| {
                weak.upgrade_in_event_loop(move |ui| {
                    ui.global::<Gaming>().invoke_result(token, index);
                })
                .is_ok()
            });
        }
        self.mode = if mode == 2 || self.watcher.is_some() || (self.config.games.is_empty() && self.config.battery) {
            mode
        } else {
            0
        };
        if self.mode == 0 {
            ui.global::<crate::Play>().invoke_action(0);
        }
        g.set_mode(self.mode);
        g.set_matched(self.matched);
        if self.mode == 1 {
            let weak = ui.as_weak();
            self.activity = crate::control::activity::watch(move |sample| {
                weak.upgrade_in_event_loop(move |ui| {
                    ui.global::<Gaming>().invoke_measured(
                        token,
                        sample.kind.into(),
                        sample.gpu.map_or(-1, i32::from),
                        sample.memory_mib.unwrap_or(-1),
                        sample.render.map_or(-1, i32::from),
                        sample.video,
                        sample.protected,
                        sample.report.into(),
                    );
                })
                .is_ok()
            });
        }
        self.preview_power(ui);
        if self.mode != mode {
            ui.set_notice(if ui.get_fa() { "شروع تشخیص ممکن نشد" } else { "Could not start detection" }.into());
        }
    }

    fn target(&self) -> Option<Target> {
        self.config.target(self.matched)
    }

    pub(super) fn preview_power(&mut self, ui: &Dashboard) {
        if self.mode != 1 {
            return;
        }
        let (ac, pct) = system::power_status();
        self.gate.update(ac, pct);
        self.preview.observe_power(self.gate.allowed(), pct, self.target() == Some(Target::Adaptive), Instant::now());
        self.show_preview(ui);
    }

    pub(super) fn temperatures(&mut self, ui: &Dashboard, pair: Option<[u16; 2]>) {
        ui.global::<Gaming>().set_peak(pair.map_or(-1, |[c, g]| i32::from(c.max(g))));
        if self.mode == 1 && matches!(self.target(), Some(Target::Balanced | Target::Adaptive)) {
            let now = Instant::now();
            self.preview.temperatures(self.config.threshold, pair, now);
            if self.target() == Some(Target::Adaptive) {
                let load = if ui.get_game_covered() { ui.get_game_sample() } else { ui.get_data() };
                let gpu = self.graphics.filter(|(at, _)| at.elapsed() <= std::time::Duration::from_secs(5));
                self.preview.workload(load.cpu, load.ram, pair, gpu.map(|(_, g)| g), now);
            }
            self.show_preview(ui);
        }
    }

    pub(super) fn interrupt(&mut self, ui: &Dashboard) {
        self.preview.interrupt();
        self.display = Default::default();
        self.graphics = None;
        ui.global::<Gaming>().set_activity("".into());
        ui.global::<Gaming>().set_gpu(-1);
        ui.global::<Gaming>().set_vram(-1);
        ui.global::<Gaming>().set_peak(-1);
        ui.global::<Gaming>().set_stats(Default::default());
    }

    fn show_preview(&mut self, ui: &Dashboard) {
        let reason = self.target().map(|t| self.preview.decision(t).reason());
        if self.history.record(reason) {
            ui.global::<Gaming>().set_reason(reason.unwrap_or("").into());
            Self::publish_decisions(ui, &self.history.snapshot());
        }
    }

    fn publish_decisions(ui: &Dashboard, rows: &Value) {
        let Some(rows) = rows.as_array() else { return };
        let items: Vec<_> = rows
            .iter()
            .take(8)
            .filter_map(|row| {
                let seconds = row[0].as_u64()?;
                let code = row[1].as_str()?;
                Some(crate::DecisionRow {
                    elapsed: format!("+{:02}:{:02}", seconds / 60, seconds % 60).into(),
                    code: code.into(),
                })
            })
            .collect();
        ui.global::<Gaming>().set_decisions(ModelRc::from(items.as_slice()));
    }

    // Only the read-only preview runs in the renderer. The host owns the
    // authoritative match, manual override and shortcuts during control.
    pub(super) fn restore(&mut self, ui: &Dashboard, packet: &Value, preview: bool) {
        if let Some(config) = packet["rules"].as_str().and_then(rules::Config::parse) {
            self.config = config;
            self.publish(ui);
            // Rebuild local presentation only. switch-mode would submit a
            // second request, replacing the host's debounced foreground match.
            self.watch(ui, 2);
        } else if (preview || packet["paused"].is_number()) && !self.damaged {
            self.watch(ui, i32::from(preview));
            ui.global::<Gaming>().set_pause_reason(packet["paused"].as_i64().unwrap_or_default() as i32);
        }
    }

    pub(super) fn observe(&mut self, ui: &Dashboard, packet: &Value) {
        let gaming = ui.global::<Gaming>();
        if let Some(keys) = packet["keys"].as_bool() {
            gaming.set_keys(keys);
            if packet["unavailable"] == true {
                ui.set_notice(
                    if ui.get_fa() {
                        "میان‌بر در دسترس نیست یا در برنامهٔ دیگری فعال است"
                    } else {
                        "Shortcuts unavailable or already in use."
                    }
                    .into(),
                );
            }
        }
        if self.mode != 2 {
            return;
        }
        if let Some(reason) = packet["paused"].as_i64() {
            // Keep detection only for an explicitly enabled game overlay.
            self.watch(ui, i32::from(ui.global::<crate::Play>().get_enabled()));
            gaming.set_pause_reason(reason as i32);
            return;
        }
        if let Some(rows) = packet.get("decisions") {
            Self::publish_decisions(ui, rows);
        }
        if let Some(n) = packet["matched"].as_i64() {
            self.matched = n as i32;
            gaming.set_matched(self.matched);
        }
        if let Some(panel) = packet["panel"].as_array().filter(|v| v.len() == 2) {
            gaming.set_brightness_state(panel[0].as_str().unwrap_or("unavailable").into());
            gaming.set_refresh_state(panel[1].as_str().unwrap_or("unavailable").into());
        }
        if packet["caps"].is_object() && packet["caps"]["idleLight"] != true {
            gaming.set_keyboard_state("unavailable".into());
        } else if let Some(status) = packet["state"]["idleLight"].as_str() {
            if gaming.get_keyboard_state() != "unavailable" {
                gaming.set_keyboard_state(status.into());
            }
        }
        if let Some(activity) = packet.get("activity") {
            let number = |key: &str| activity[key].as_i64().and_then(|v| i32::try_from(v).ok()).unwrap_or_default();
            gaming.set_stats(SessionStats {
                seconds: number("seconds"),
                light: number("light"),
                heavy: number("heavy"),
                light_seconds: number("lightSeconds"),
                heavy_seconds: number("heavySeconds"),
                drain: activity["drain"].as_u64().map_or(-1, |n| n as i32),
                fast: activity["fast"] == true,
                pace: number("pace"),
            });
            gaming.set_activity(activity["kind"].as_str().unwrap_or("").into());
            gaming.set_gpu(activity["gpu"].as_i64().unwrap_or(-1) as i32);
            gaming.set_vram(activity["mib"].as_i64().unwrap_or(-1) as i32);
        }
        if packet["state"].is_object() {
            gaming.set_reason(packet["state"]["reason"].as_str().unwrap_or("").into());
            gaming.set_cooling(packet["state"]["coolingReason"].as_str().unwrap_or("").into());
            gaming.set_after_game(packet["state"]["afterGame"] == true);
        }
    }
}

pub(super) fn bind(ui: &Dashboard, bridge: &Rc<RefCell<Bridge>>) {
    let g = ui.global::<Gaming>();
    g.on_delay(|index, light| {
        let (work, quiet) = Priority::parse(index as u64).unwrap_or_default().windows();
        if light {
            quiet as i32
        } else {
            work as i32
        }
    });
    bridge.borrow().automation.publish(ui);
    let weak = ui.as_weak();
    let b = bridge.clone();
    g.on_measured(move |generation, name, gpu, mib, render, video, protected, stats| {
        let Some(ui) = weak.upgrade() else { return };
        let mut b = b.borrow_mut();
        if b.automation.mode != 1 || b.automation.generation != generation {
            return;
        }
        b.automation.graphics = profiles::Graphics::parse(&json!([gpu, render, video])).map(|v| (Instant::now(), v));
        let gaming = ui.global::<Gaming>();
        if b.automation.config.display != 0 && b.automation.config.battery {
            let protect =
                protected || video || matches!(name.as_str(), "" | "game" | "video") || b.automation.matched != -1;
            let plan = b
                .automation
                .display
                .sample(system::reported_power(), protect, name == "idle", Instant::now())
                .with_drain(stats.fast);
            let state = match plan {
                crate::control::DisplayPlan::Save(_) => "suggest",
                crate::control::DisplayPlan::Protected => "protected",
                crate::control::DisplayPlan::Waiting => "waiting",
            };
            gaming.set_brightness_state(state.into());
            gaming.set_refresh_state(state.into());
            gaming.set_keyboard_state(state.into());
        }
        gaming.set_stats(stats);
        gaming.set_activity(name);
        gaming.set_gpu(gpu);
        gaming.set_vram(mib);
    });
    let weak = ui.as_weak();
    let b = bridge.clone();
    g.on_edit(move |index, text, eco| {
        let Some(ui) = weak.upgrade().filter(active) else {
            return false;
        };
        if ui.get_access() != 0 {
            return false;
        }
        let mut b = b.borrow_mut();
        !b.busy && b.automation.edit(&ui, index, &text, eco)
    });
    let weak = ui.as_weak();
    let b = bridge.clone();
    g.on_configure(move |battery, threshold| {
        let Some(ui) = weak.upgrade().filter(active) else {
            return;
        };
        let Ok(threshold) = u8::try_from(threshold) else {
            return;
        };
        let mut b = b.borrow_mut();
        if ui.get_access() != 0
            || b.busy
            || b.automation.mode != 0
            || b.automation.damaged
            || !profiles::valid_threshold(threshold)
        {
            return;
        }
        let next = rules::Config { battery, threshold, ..b.automation.config.clone() };
        b.automation.store(&ui, next);
    });
    let weak = ui.as_weak();
    let b = bridge.clone();
    g.on_prefer(move |index| {
        let Some(ui) = weak.upgrade().filter(active) else { return };
        let Some(priority) = Priority::parse(index as u64) else { return };
        let mut b = b.borrow_mut();
        if ui.get_access() != 0
            || b.busy
            || b.automation.mode != 0
            || b.automation.damaged
            || !b.automation.config.battery
        {
            return;
        }
        let next = rules::Config { priority, ..b.automation.config.clone() };
        b.automation.store(&ui, next);
    });
    let weak = ui.as_weak();
    let b = bridge.clone();
    g.on_toggle_display(move |index| {
        let Some(ui) = weak.upgrade().filter(active) else { return };
        let mut b = b.borrow_mut();
        if ui.get_access() != 0 || b.busy || b.automation.mode != 0 || b.automation.damaged || !(0..=2).contains(&index)
        {
            return;
        }
        let mut next = b.automation.config.clone();
        let bit = 1u8 << index;
        if !next.battery && next.display & bit == 0 {
            return;
        }
        next.display ^= bit;
        b.automation.store(&ui, next);
    });
    let weak = ui.as_weak();
    let b = bridge.clone();
    g.on_switch_mode(move |mode| {
        let Some(ui) = weak.upgrade().filter(active) else {
            return;
        };
        let mut b = b.borrow_mut();
        if ui.get_access() != 0
            || b.busy
            || !(0..=2).contains(&mode)
            || (mode != 0
                && (b.automation.damaged || (b.automation.config.games.is_empty() && !b.automation.config.battery)))
            || (mode == 2
                && (!b.live() || b.state["mode"] == "turbo" || b.caps["eco"] != true || b.caps["balanced"] != true))
        {
            return;
        }
        if mode == 2
            && b.automation.config.battery
            && b.automation.config.priority != Priority::Normal
            && b.caps["priority"] != true
        {
            ui.set_notice(
                if ui.get_fa() {
                    "اولویت عادی را انتخاب کنید یا سرویس را به‌روز کنید"
                } else {
                    "Choose Standard priority or update the control service"
                }
                .into(),
            );
            return;
        }
        if b.automation.mode == mode {
            return;
        }
        if mode == 2 || b.automation.mode == 2 {
            let config = if mode == 2 {
                let Some(raw) = rules::encode(&b.automation.config) else {
                    super::invalid(&ui);
                    return;
                };
                json!([raw, b.automation.matched])
            } else {
                Value::Null
            };
            if !crate::session::request("rules", &config) {
                ui.set_notice(if ui.get_fa() { "ارتباط قطع شد" } else { "Connection lost" }.into());
                return;
            }
        }
        b.automation.watch(&ui, mode);
        if mode == 2 && b.caps["idleLight"] != true {
            ui.global::<Gaming>().set_keyboard_state("unavailable".into());
        }
    });
    let weak = ui.as_weak();
    let b = bridge.clone();
    g.on_result(move |generation, index| {
        let Some(ui) = weak.upgrade() else {
            return;
        };
        let mut b = b.borrow_mut();
        if b.automation.generation != generation || b.automation.mode == 0 {
            return;
        }
        let old = b.automation.target();
        b.automation.matched = index;
        if b.automation.target() != old {
            b.automation.preview.reset_load();
            if !matches!(old, Some(Target::Balanced | Target::Adaptive))
                || !matches!(b.automation.target(), Some(Target::Balanced | Target::Adaptive))
            {
                b.automation.preview.clear_heat();
            }
        }
        b.automation.preview_power(&ui);
        ui.global::<Gaming>().set_matched(index);
    });
    let weak = ui.as_weak();
    let b = bridge.clone();
    g.on_toggle_keys(move || {
        let Some(ui) = weak.upgrade().filter(active) else {
            return;
        };
        if ui.get_access() == 0 && b.borrow().live() {
            let _ = crate::session::request("keys", &Value::Bool(!ui.global::<Gaming>().get_keys()));
        }
    });
}
