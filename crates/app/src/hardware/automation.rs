//! Session switches are never persisted or armed by a file import.
use super::{active, save_error, Bridge, Dashboard};
use crate::{control::rules, GameRule, Gaming};
use rimepilot_hardware::{
    controller::PowerGate,
    device::Device,
    profiles::{self, Policy, Target},
    settings, system,
};
use serde_json::{json, Value};
use slint::{ComponentHandle, ModelRc};
use std::{cell::RefCell, path::PathBuf, rc::Rc, sync::mpsc, time::Instant};

#[derive(Default)]
pub(super) struct Automation {
    config: rules::Config,
    preview: Policy,
    gate: PowerGate,
    path: Option<PathBuf>,
    damaged: bool,
    watcher: Option<mpsc::Sender<()>>,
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
            config: rules.unwrap_or_default(),
            matched: -1,
            ..Default::default()
        }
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
        self.gate.update(false, None);
        g.set_reason("".into());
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
        self.preview.power(self.gate.allowed(), Instant::now());
        self.show_preview(ui);
    }

    pub(super) fn temperatures(&mut self, ui: &Dashboard, pair: Option<[u16; 2]>) {
        ui.global::<Gaming>().set_peak(pair.map_or(-1, |[c, g]| i32::from(c.max(g))));
        if self.mode == 1 && self.target() == Some(Target::Balanced) {
            self.preview.temperatures(self.config.threshold, pair, Instant::now());
            self.show_preview(ui);
        }
    }

    pub(super) fn interrupt(&mut self, ui: &Dashboard) {
        self.preview.interrupt();
        ui.global::<Gaming>().set_peak(-1);
    }

    fn show_preview(&self, ui: &Dashboard) {
        let reason = self.target().map_or("", |t| self.preview.decision(t).reason());
        ui.global::<Gaming>().set_reason(reason.into());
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
            self.watch(ui, 1);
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
            self.watch(ui, 1);
            gaming.set_pause_reason(reason as i32);
            return;
        }
        if let Some(n) = packet["matched"].as_i64() {
            self.matched = n as i32;
            gaming.set_matched(self.matched);
        }
        if packet["state"].is_object() {
            gaming.set_reason(packet["state"]["reason"].as_str().unwrap_or("").into());
        }
    }
}

pub(super) fn bind(ui: &Dashboard, bridge: &Rc<RefCell<Bridge>>) {
    let g = ui.global::<Gaming>();
    bridge.borrow().automation.publish(ui);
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
        let games = b.automation.config.games.clone();
        b.automation.store(&ui, rules::Config { games, battery, threshold });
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
            || (mode == 2 && (!b.live() || b.state["mode"] == "turbo"))
        {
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
            b.automation.preview.clear_heat();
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
