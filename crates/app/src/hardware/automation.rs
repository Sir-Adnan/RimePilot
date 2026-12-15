//! Session switches are never persisted or armed by a file import.
use super::{active, hotkeys::Hotkeys, rules, save_error, Bridge, Dashboard};
use crate::{
    pages::{supported, PROFILES},
    GameRule, Gaming,
};
use rimepilot_hardware::{device::Device, settings};
use serde_json::{json, Value};
use slint::{ComponentHandle, ModelRc};
use std::{cell::RefCell, path::PathBuf, rc::Rc, sync::mpsc};

#[derive(Default)]
pub(super) struct Automation {
    rules: rules::Rules,
    path: Option<PathBuf>,
    damaged: bool,
    watcher: Option<mpsc::Sender<()>>,
    generation: i32,
    mode: i32,
    matched: i32,
    keys: Option<Hotkeys>,
}
impl Automation {
    pub fn load(device: &Device, inspect: bool) -> Self {
        let path = if inspect { None } else { settings::profile_dir(device).map(|p| p.join("game-rules.json")) };
        let rules = path.as_deref().and_then(rules::load);
        Self {
            damaged: path.is_some() && rules.is_none(),
            path,
            rules: rules.unwrap_or_default(),
            matched: -1,
            ..Default::default()
        }
    }
    fn publish(&self, ui: &Dashboard) {
        let g = ui.global::<Gaming>();
        let rows: Vec<_> =
            self.rules.iter().map(|(name, mode)| GameRule { name: name.as_str().into(), eco: mode == "eco" }).collect();
        g.set_rules(ModelRc::from(rows.as_slice()));
        g.set_portable(serde_json::to_string(&self.rules).unwrap_or_default().into());
        g.set_local(self.path.is_none());
        g.set_damaged(self.damaged);
    }
    fn edit(&mut self, ui: &Dashboard, index: i32, text: &str, eco: bool) -> bool {
        if self.mode != 0 || self.damaged {
            return false;
        }
        let mut next = self.rules.clone();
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
                next.remove(i as usize);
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
        if self.path.as_deref().is_some_and(|p| rules::save(p, &next).is_none()) {
            save_error(ui);
            return false;
        }
        self.rules = next;
        self.publish(ui);
        ui.set_notice("".into());
        true
    }
    pub fn stop(&mut self, ui: &Dashboard) {
        self.keys = None;
        ui.global::<Gaming>().set_keys(false);
        self.watch(ui, 0);
    }
    fn watch(&mut self, ui: &Dashboard, mode: i32) {
        self.generation = self.generation.wrapping_add(1);
        let token = self.generation;
        self.watcher = None;
        self.matched = -1;
        if mode != 0 && !self.rules.is_empty() {
            let weak = ui.as_weak();
            self.watcher = rules::watch(&self.rules, move |index| {
                weak.upgrade_in_event_loop(move |ui| {
                    ui.global::<Gaming>().invoke_result(token, index);
                })
                .is_ok()
            });
        }
        self.mode = if self.watcher.is_some() { mode } else { 0 };
        let g = ui.global::<Gaming>();
        if self.mode == 0 {
            ui.global::<crate::Play>().invoke_action(0);
        }
        g.set_mode(self.mode);
        g.set_matched(-1);
        if self.mode != mode {
            ui.set_notice(if ui.get_fa() { "شروع تشخیص ممکن نشد" } else { "Could not start detection" }.into());
        }
    }
}
impl Bridge {
    fn reconcile(&mut self, ui: &Dashboard) {
        if self.busy || !self.live() {
            return;
        }
        let a = &self.automation;
        let desired = if a.mode == 2 { a.rules.get(a.matched as usize).map(|(_, m)| m.as_str()) } else { None };
        if (desired.is_none() || ui.get_access() == 0) && desired != self.state["game"].as_str() {
            self.submit(ui, "game", &json!(desired));
        }
    }

    pub(super) fn observe_mode(&mut self, ui: &Dashboard, next: &Value, packet: &Value) {
        if self.automation.mode == 2
            && (next["mode"] == "turbo"
                || (self.state["game"].is_string() && next["game"].is_null() && packet["ok"] != "game")
                || matches!(packet["ok"].as_str(), Some("mode" | "oc" | "pct" | "fan"))
                || packet["error"].is_string())
        {
            self.automation.watch(ui, 1);
        }
        ui.global::<Gaming>().set_applied(next["game"].is_string());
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
        b.borrow_mut().automation.edit(&ui, index, &text, eco)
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
            || (mode == 2 && (!b.live() || b.state["mode"] == "turbo"))
        {
            return;
        }
        if b.automation.mode == mode {
            return;
        }
        b.automation.watch(&ui, mode);
        b.reconcile(&ui);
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
        b.automation.matched = index;
        ui.global::<Gaming>().set_matched(index);
        b.reconcile(&ui);
    });
    let weak = ui.as_weak();
    let b = bridge.clone();
    g.on_toggle_keys(move || {
        let Some(ui) = weak.upgrade().filter(active) else {
            return;
        };
        let mut b = b.borrow_mut();
        if ui.get_access() != 0 || !b.live() {
            return;
        }
        if b.automation.keys.take().is_none() {
            let weak = ui.as_weak();
            b.automation.keys = Hotkeys::register(move |id, n| {
                weak.upgrade_in_event_loop(move |ui| {
                    ui.global::<Gaming>().invoke_shortcut(id as i32, n as i32);
                })
                .is_ok()
            });
            if b.automation.keys.is_none() {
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
        ui.global::<Gaming>().set_keys(b.automation.keys.is_some());
    });
    let weak = ui.as_weak();
    let b = bridge.clone();
    g.on_shortcut(move |token, n| {
        let Some(ui) = weak.upgrade() else {
            return;
        };
        let mut b = b.borrow_mut();
        let Some(&mode) = PROFILES.get(n as usize) else {
            return;
        };
        if ui.get_access() == 0
            && b.live()
            && !b.busy
            && b.automation.keys.as_ref().is_some_and(|keys| keys.0 == token as u32)
            && supported(&b.caps, mode)
        {
            b.submit(&ui, "mode", &json!(mode));
        }
    });
}
