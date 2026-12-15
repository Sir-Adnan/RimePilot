//! Confirm in Slint. Never enter a nested Win32 message loop in a renderer callback.
use super::{active, Bridge, Client, ComponentHandle, Dashboard, Rc, RefCell, Value};
use rimepilot_hardware::conflicts;

const CONTROL: i32 = 1;
const SENSORS: i32 = 2;
const RELEASE: i32 = 3;
pub(super) const MUX: i32 = 4;

impl Bridge {
    pub(super) fn submit(&mut self, ui: &Dashboard, key: &str, arg: &Value) {
        if self.busy || !self.live() || (!active(ui) && !matches!(key, "game" | "mode")) {
            return;
        }
        if self.client.as_ref().is_some_and(|c| c.send(key, arg)) {
            self.busy = true;
            ui.set_notice(if ui.get_fa() { "در حال اعمال…" } else { "Applying…" }.into());
            self.render(ui);
        } else {
            ui.set_notice(if ui.get_fa() { "ارتباط مشغول است" } else { "Hardware session busy" }.into());
        }
    }

    fn begin(&mut self, ui: &Dashboard, read_only: bool) {
        if !self.can_enable() || (read_only && self.probe == "stream") {
            return;
        }
        self.monitor.reset();
        self.outcome.clear();
        ui.set_turbo_ready(false);
        self.caps = Value::Null;
        self.state = Value::Null;
        self.sensors.packet(ui, &Value::Null);
        self.automation.interrupt(ui);
        let weak = ui.as_weak();
        let wake = move || {
            let _ = weak.upgrade_in_event_loop(|ui| ui.invoke_receive());
        };
        self.client = Some(if read_only { Client::observe(wake) } else { Client::open(wake) });
        ui.set_notice("".into());
        self.render(ui);
    }

    fn end_observation(&mut self, ui: &Dashboard) {
        self.client = None;
        self.sampling = false;
        self.discard_sample = false;
        self.probe.clear();
        self.caps = Value::Null;
        self.monitor.reset();
        self.sensors.packet(ui, &Value::Null);
        self.automation.interrupt(ui);
        self.poll(ui);
        self.render(ui);
    }
}

fn scan(ui: &Dashboard) {
    ui.set_scanning(true);
    ui.set_competing("".into());
    let weak = ui.as_weak();
    if std::thread::Builder::new()
        .name("control-check".into())
        .spawn(move || {
            let names = conflicts::active_tools().map(|list| list.join(", ")).unwrap_or_else(|_| "?".into());
            let _ = weak.upgrade_in_event_loop(move |ui| {
                ui.set_competing(names.into());
                ui.set_scanning(false);
            });
        })
        .is_err()
    {
        ui.set_competing("?".into());
        ui.set_scanning(false);
    }
}

pub(super) fn bind(ui: &Dashboard, bridge: &Rc<RefCell<Bridge>>) {
    let weak = ui.as_weak();
    ui.on_connect_device(move || {
        if let Some(ui) = weak.upgrade().filter(|ui| ui.get_access() == 0 && ui.get_workspace().can_enable) {
            ui.set_access(CONTROL);
            if !ui.get_scanning() {
                scan(&ui);
            }
        }
    });
    let weak = ui.as_weak();
    let state = bridge.clone();
    ui.on_read_device(move || {
        if let Some(ui) = weak.upgrade().filter(|ui| ui.get_access() == 0) {
            let mut b = state.borrow_mut();
            if b.probe == "observing" {
                b.end_observation(&ui);
            } else if ui.get_workspace().can_read {
                ui.set_access(SENSORS);
            }
        }
    });
    let weak = ui.as_weak();
    ui.on_release_device(move || {
        if let Some(ui) = weak.upgrade().filter(|ui| ui.get_access() == 0 && ui.get_workspace().live) {
            ui.set_access(RELEASE);
        }
    });
    let weak = ui.as_weak();
    let state = bridge.clone();
    ui.on_confirm_access(move || {
        let Some(ui) = weak.upgrade().filter(active) else { return };
        let action = ui.get_access();
        if action == CONTROL && ui.get_scanning() {
            return;
        }
        ui.set_access(0);
        let mut b = state.borrow_mut();
        match action {
            CONTROL | SENSORS => b.begin(&ui, action == SENSORS),
            RELEASE => b.submit(&ui, "release", &Value::Null),
            MUX => {
                if let Some(mode) = b.proposed_mux.take().filter(|_| b.caps["mux"] == true) {
                    b.submit(&ui, "mux", &mode);
                }
            }
            _ => {}
        }
    });
}
