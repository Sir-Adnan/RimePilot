//! Optional foreground gaming session. The hardware bridge never handles frame events.
use rimepilot_gaming as capture;
mod hud;
mod stats;

mod visibility;
use crate::{Dashboard, Gaming, Play};
pub use capture::serve;
use capture::{Worker, APPROVAL, CANCELLED, DENIED, FAILED, READY, WAIT};
use slint::{ComponentHandle, Model};
use std::{cell::RefCell, rc::Rc};
pub use visibility::obscured;

pub(crate) fn in_foreground(name: &str) -> bool {
    let (_, pid) = hud::focus();
    pid > 4 && hud::matches(pid, name)
}

#[derive(Default)]
pub struct Session {
    pid: u32,
    worker: Option<Worker>,
    hud: Option<hud::Hud>,
    stats: Option<stats::Stats>,
    since: i64,
    paused_sample: crate::metrics::Sampler,
    tick: u32,
    retiring: Vec<std::thread::JoinHandle<()>>,
}
impl Session {
    fn stop(&mut self, ui: &Dashboard) {
        let p = ui.global::<Play>();
        if self.pid != 0 {
            if let Some(stats) = &self.stats {
                p.set_report(stats.report());
            }
        }
        self.hud = None;
        self.pid = 0;
        self.since = 0;
        self.retiring.retain(|t| !t.is_finished());
        if let Some(thread) = self.worker.take().and_then(Worker::retire) {
            self.retiring.push(thread);
        }
        self.paused_sample = Default::default();
        p.set_status(0);
        p.set_tracking(false);
        p.set_hud_error(false);
    }
    fn start(&mut self, ui: &Dashboard, admin: bool) {
        self.worker = Worker::spawn(self.pid, admin);
        ui.global::<Play>().set_status(if self.worker.is_none() {
            FAILED
        } else if admin {
            APPROVAL
        } else {
            WAIT
        });
    }
    fn tick(&mut self, ui: &Dashboard) {
        let p = ui.global::<Play>();
        let g = ui.global::<Gaming>();
        if !p.get_enabled() || g.get_mode() == 0 {
            self.stop(ui);
            p.set_enabled(false);
            return;
        }
        let Some(rule) = usize::try_from(g.get_matched()).ok().and_then(|i| g.get_rules().row_data(i)) else {
            if self.pid != 0 {
                self.stop(ui);
            }
            return;
        };
        if self.stats.as_ref().is_some_and(|s| s.game != rule.name.as_str()) && self.pid != 0 {
            self.stop(ui);
        }
        let (window, pid) = hud::focus();
        if pid != self.pid && pid > 4 && hud::matches(pid, rule.name.as_str()) {
            self.stop(ui);
            self.pid = pid;
            self.stats = Some(stats::Stats::new(rule.name.to_string()));
            self.start(ui, false);
        }
        if self.pid == 0 {
            return;
        }
        let active = pid == self.pid;
        let entering = active && self.since == 0;
        if entering {
            self.since = capture::now();
        }
        if !active {
            if self.since != 0 {
                if let Some(stats) = &self.stats {
                    p.set_report(stats.report());
                }
                self.paused_sample = Default::default();
            }
            self.since = 0;
        }
        let mut frames = vec![];
        if let Some(worker) = &self.worker {
            match worker.tick(self.since) {
                Ok(None) => (),
                Ok(Some(batch)) => {
                    p.set_status(READY);
                    if !entering && active {
                        frames = batch;
                    }
                }
                Err(code) => {
                    p.set_status(code);
                    self.worker = None;
                }
            }
        }
        p.set_tracking(active);
        if !active {
            if let Some(hud) = &mut self.hud {
                hud.hide();
            }
            return;
        }
        self.tick = self.tick.wrapping_add(1);
        let data = if ui.get_paused() {
            if entering || self.tick.is_multiple_of(2) {
                ui.invoke_poll_device();
            }
            self.paused_sample.read().into()
        } else if ui.get_game_covered() {
            ui.get_game_sample()
        } else {
            ui.get_data()
        };
        let heat = if ui.get_game_covered() { ui.get_game_heat() } else { ui.get_heat() };
        let sys = [data.cpu, data.ram, heat.cpu, heat.gpu];
        let stats = self.stats.as_mut().unwrap();
        stats.sample(&frames, sys);
        if ui.get_page() == 2 && !ui.get_paused() && !ui.get_game_covered() && p.get_open() {
            p.set_report(stats.report());
        }
        if p.get_layout() == 0 {
            self.hud = None;
            return;
        }
        let compact = p.get_layout() == 1;
        let mut values = stats.hud_values(compact);
        let strip = if compact { [0; stats::STRIP] } else { stats.strip() };
        if matches!(p.get_status(), DENIED | CANCELLED) {
            values[0] = "LOCK".into();
        }
        if self.hud.is_none() {
            self.hud = hud::Hud::new().ok();
        }
        let ok = self.hud.as_mut().is_some_and(|hud| hud.show(window, p.get_corner(), compact, values, strip).is_ok());
        p.set_hud_error(!ok);
        if !ok {
            self.hud = None;
        }
    }
    pub fn shutdown(&mut self) {
        self.hud = None;
        if let Some(thread) = self.worker.take().and_then(Worker::retire) {
            self.retiring.push(thread);
        }
        for thread in self.retiring.drain(..) {
            let _ = thread.join();
        }
    }
}

pub fn attach(ui: &Dashboard) -> Rc<RefCell<Session>> {
    let inner = Rc::new(RefCell::new(Session::default()));
    let p = ui.global::<Play>();
    let inspect = crate::flag("--inspect") || crate::flag("--benchmark") || !crate::flag("--managed");
    p.set_can_request(!inspect);
    let weak = ui.as_weak();
    let state = inner.clone();
    p.on_tick(move || {
        if let Some(ui) = weak.upgrade() {
            state.borrow_mut().tick(&ui);
        }
    });
    let weak = ui.as_weak();
    let state = inner.clone();
    p.on_refresh(move || {
        if let Some(ui) = weak.upgrade() {
            let s = state.borrow();
            ui.global::<Play>().set_report(s.stats.as_ref().map(stats::Stats::report).unwrap_or_default());
        }
    });
    let state = inner.clone();
    p.on_copy_data(move || state.borrow().stats.as_ref().map(|s| s.csv().into()).unwrap_or_default());
    let weak = ui.as_weak();
    let state = inner.clone();
    p.on_action(move |action| {
        let Some(ui) = weak.upgrade() else { return };
        let p = ui.global::<Play>();
        let mut s = state.borrow_mut();
        match action {
            0 => {
                s.stop(&ui);
                p.set_enabled(false);
            }
            1 if ui.global::<Gaming>().get_mode() > 0 && ui.global::<Gaming>().get_rules().row_count() > 0 => {
                p.set_enabled(true);
            }
            2 if !inspect
                && p.get_enabled()
                && s.pid > 4
                && matches!(p.get_status(), DENIED | CANCELLED | FAILED)
                && s.stats.as_ref().is_some_and(|stats| hud::matches(s.pid, &stats.game))
                && ui.get_access() == 0
                && ui.get_page() == 2
                && p.get_open()
                && !ui.get_paused()
                && ui.window().is_visible() =>
            {
                s.start(&ui, true);
            }
            3 if !p.get_enabled() => {
                s.stats = None;
                p.set_report(Default::default());
            }
            4 => s.stop(&ui),
            _ => (),
        }
        if let Some(stats) = &s.stats {
            p.set_report(stats.report());
        }
    });
    inner
}

#[cfg(test)]
pub fn sample_report() -> crate::FrameReport {
    let mut stats = stats::Stats::new("Test.exe".into());
    for i in 0..65 {
        stats.sample(&[10000, 16000, 60000], [i, 50, 62, -1]);
    }
    stats.report()
}
