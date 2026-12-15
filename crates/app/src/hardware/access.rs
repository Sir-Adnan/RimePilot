//! Confirm in Slint. Never enter a nested Win32 message loop in a renderer callback.
use super::{active, Bridge, Client, ComponentHandle, Connection, Dashboard, Rc, RefCell, Value};
use rimepilot_hardware::{broker::service, conflicts};

const SETUP: i32 = 7;

fn ready(ui: &Dashboard) -> bool {
    matches!(ui.get_service_status().as_str(), "ready" | "portable")
}

fn marker() -> Option<std::path::PathBuf> {
    crate::hardware::settings::path()
        .map(|p| p.with_file_name(if service::portable() { "portable-setup-v1" } else { "desktop-setup-v1" }))
}

pub(crate) fn first_run(ui: &Dashboard) {
    if cfg!(test)
        || ui.get_inspecting()
        || ui.get_quick()
        || crate::session::flag("--reattach")
        || !marker().is_some_and(|p| !p.exists())
    {
        return;
    }
    ui.set_access(SETUP);
    scan(ui);
}

const MANAGE: i32 = 6;
const CONTROL: i32 = 1;
const SENSORS: i32 = 2;
const RELEASE: i32 = 3;
pub(super) const MUX: i32 = 4;

impl Bridge {
    pub(super) fn submit(&mut self, ui: &Dashboard, key: &str, arg: &Value) {
        if self.busy || !self.live() || !active(ui) {
            return;
        }
        if crate::session::request(key, arg) {
            self.busy = true;
            ui.set_notice(if ui.get_fa() { "در حال اعمال…" } else { "Applying…" }.into());
            self.render(ui);
        } else {
            ui.set_notice(if ui.get_fa() { "ارتباط مشغول است" } else { "Hardware session busy" }.into());
        }
    }

    fn begin(&mut self, ui: &Dashboard, read_only: bool, auto: bool) {
        if !self.can_enable() || (read_only && self.probe == "stream") || (!read_only && !ready(ui)) {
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
        self.client = if read_only {
            Some(Connection::Sensors(Client::observe(wake)))
        } else if crate::session::request(
            "open",
            &Value::from(if auto {
                "auto"
            } else if ui.get_service_status() == "portable" {
                "portable"
            } else {
                "service"
            }),
        ) {
            Some(Connection::Control { checking: false })
        } else {
            self.outcome = "helper-unavailable".into();
            None
        };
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
    if ui.get_scanning() {
        return;
    }
    let conflicts = matches!(ui.get_access(), CONTROL | SETUP);
    let inspect = ui.get_inspecting();
    let supported = ui.get_triton_map();

    if inspect || !supported {
        ui.set_service_status(if inspect { "inspect" } else { "unsupported" }.into());
        return;
    }
    ui.set_service_status("checking".into());
    ui.set_scanning(true);
    ui.set_competing("".into());
    let weak = ui.as_weak();
    if std::thread::Builder::new()
        .name("control-check".into())
        .spawn(move || {
            let names = if conflicts {
                conflicts::active_tools().map(|list| list.join(", ")).unwrap_or_else(|_| "?".into())
            } else {
                String::new()
            };
            let status = if service::portable() {
                "portable"
            } else {
                match service::status() {
                    service::Status::Ready => "ready",
                    service::Status::Busy => "busy",
                    service::Status::Absent => "absent",
                    service::Status::OtherCopy => "other",
                    service::Status::Unavailable => "blocked",
                }
            };
            let _ = weak.upgrade_in_event_loop(move |ui| {
                ui.set_service_status(status.into());
                if conflicts && !ready(&ui) && ui.get_access() == CONTROL {
                    ui.set_access(MANAGE);
                }
                ui.set_competing(names.into());
                ui.set_scanning(false);
            });
        })
        .is_err()
    {
        if ui.get_access() == CONTROL {
            ui.set_access(MANAGE);
        }
        ui.set_service_status("blocked".into());
        ui.set_competing("?".into());
        ui.set_scanning(false);
    }
}

pub(super) fn bind(ui: &Dashboard, bridge: &Rc<RefCell<Bridge>>) {
    let weak = ui.as_weak();
    let state = bridge.clone();
    ui.on_finish_setup(move |profile, mode| {
        let Some(ui) = weak.upgrade().filter(active) else { return };
        if ui.get_access() != SETUP || !(-1..=2).contains(&profile) {
            return;
        }
        if profile >= 0 {
            if ui.get_scanning()
                || (profile > 0 && (!ready(&ui) || !ui.get_competing().is_empty() || !state.borrow().can_enable()))
            {
                return;
            }
            if mode != ui.get_login() {
                if ui.get_login() < 0
                    || !(0..=crate::login::LAST_MODE).contains(&mode)
                    || (mode >= 2
                        && (ui.get_service_status() != "ready"
                            || !ui.get_competing().is_empty()
                            || !state.borrow().can_enable()))
                {
                    return;
                }
                let Some(value) = crate::login::registration(Some(mode)) else {
                    ui.set_login_failed(true);
                    return;
                };
                ui.set_login(value);
            }
        }
        let Some(path) = marker() else { return };
        if std::fs::create_dir_all(path.parent().unwrap()).and_then(|_| std::fs::write(path, b"1")).is_err() {
            ui.set_login_failed(true);
            return;
        }
        ui.set_login_failed(false);
        ui.set_access(0);
        if profile > 0 {
            state.borrow_mut().begin(&ui, false, profile == 1);
        } else {
            state.borrow_mut().render(&ui);
        }
    });
    let weak = ui.as_weak();
    let state = bridge.clone();
    ui.on_save_login(move |mode| {
        let Some(ui) = weak.upgrade().filter(active) else { return };
        if ui.get_access() != MANAGE
            || ui.get_scanning()
            || ui.get_login() < 0
            || !(0..=crate::login::LAST_MODE).contains(&mode)
            || (mode >= 2 && !(ui.get_service_status() == "ready" || ui.get_workspace().via_service))
        {
            return;
        }
        if let Some(value) = crate::login::registration(Some(mode)) {
            ui.set_login_failed(false);
            ui.set_login(value);
            ui.set_notice("".into());
            state.borrow_mut().render(&ui);
        } else {
            ui.set_login_failed(true);
        }
    });
    let weak = ui.as_weak();
    ui.on_manage_service(move || {
        if let Some(ui) = weak.upgrade().filter(|ui| matches!(ui.get_access(), 0 | MANAGE) && !ui.get_scanning()) {
            ui.set_login_failed(false);
            ui.set_access(MANAGE);
            scan(&ui);
        }
    });
    let weak = ui.as_weak();
    ui.on_connect_device(move || {
        if let Some(ui) =
            weak.upgrade().filter(|ui| ui.get_access() == 0 && !ui.get_scanning() && ui.get_workspace().can_enable)
        {
            ui.set_login_failed(false);
            ui.set_access(CONTROL);
            scan(&ui);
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
            CONTROL | SENSORS => b.begin(&ui, action == SENSORS, false),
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
