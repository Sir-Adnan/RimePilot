//! Bridge between the disposable renderer and the shared read-only worker / hardware client.
use crate::{
    pages::{current, Intent, View},
    session::flag,
    Dashboard, WorkspaceData,
};
use rimepilot_hardware::{
    broker::{session_notice, Client},
    device::{Device, Provider},
    inspection, protocol, settings, system,
};
use serde_json::{json, Value};
use slint::{ComponentHandle, ModelRc};
use std::{cell::RefCell, rc::Rc, sync::mpsc};
pub(crate) mod access;
mod automation;
mod compatibility;

pub(crate) fn eligible(provider: Provider, inspection: bool, probe: &str) -> bool {
    !inspection && provider == Provider::Triton515 && matches!(probe, "stream" | "permission" | "unavailable" | "lost")
}

fn probe_text(probe: &str, fa: bool) -> &'static str {
    let (en, fa_text) = match probe {
        "observing" => ("Sensor access active · Read only", "دسترسی حسگر فعال است · فقط خواندنی"),
        "sampling" => ("Checking temperatures and three fans…", "در حال بررسی دما و سه فن…"),
        "readings-ok" => ("CPU, GPU and 3 fans · 3 valid samples", "پردازنده، گرافیک و سه فن · ۳ نمونهٔ معتبر"),
        "incomplete" => {
            ("Missing temperature or fan reading · Check device", "دادهٔ دما یا فن ناقص است · دستگاه را بررسی کنید")
        }
        "live" => ("Hardware session connected", "ارتباط با سخت‌افزار برقرار است"),
        "checking" => ("Checking device capabilities…", "در حال بررسی قابلیت‌های دستگاه…"),
        "stream" => ("Reading sensors without administrator access", "پایش حسگرها بدون دسترسی مدیر"),
        "inventory" => ("Inventory only · No verified control profile", "فقط شناسایی · بدون پروفایل کنترل تأییدشده"),
        "slow" => ("Sensor request timed out", "زمان انتظار حسگرها تمام شد"),
        "lost" => ("Sensor signal lost", "ارتباط با حسگرها قطع شد"),
        "mismatch" => ("Unexpected sensor layout · Control locked", "چیدمان ناسازگار حسگرها · کنترل قفل شد"),
        "unavailable" => ("Device inventory unavailable", "اطلاعات سخت‌افزار در دسترس نیست"),
        "permission" => {
            ("Windows requires approval to read Acer sensors.", "خواندن حسگرهای ایسر به تأیید ویندوز نیاز دارد.")
        }
        _ => ("Windows monitoring · No verified adapter", "پایش ویندوز · بدون رابط تأییدشده"),
    };
    if fa {
        fa_text
    } else {
        en
    }
}

fn game_path(device: &Device) -> Option<std::path::PathBuf> {
    Some(settings::profile_dir(device)?.join("slint-games.json"))
}
pub(crate) fn valid_game(name: &str, mode: &str) -> bool {
    !name.trim().is_empty()
        && name.chars().count() <= 48
        && !name.chars().any(char::is_control)
        && matches!(mode, "balanced" | "eco" | "turbo")
}
fn load_games(device: &Device) -> Option<Vec<(String, String)>> {
    if device.provider != Provider::Triton515 {
        return None;
    }
    let mut path = game_path(device)?;
    if !path.try_exists().ok()? {
        path = settings::path()?.with_file_name("slint-games.json");
    }
    if std::fs::metadata(&path).ok()?.len() > 16384 {
        return None;
    }
    let games: Vec<(String, String)> = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    (games.len() <= 32 && games.iter().all(|(n, m)| valid_game(n, m))).then_some(games)
}

// Read-only sessions are intentionally local and can never switch roles.
enum Connection {
    Sensors(Client),
    Control { checking: bool },
}

impl Connection {
    fn checking(&self) -> bool {
        match self {
            Self::Sensors(client) => client.checking(),
            Self::Control { checking } => *checking,
        }
    }

    fn sample(&self) -> bool {
        match self {
            Self::Sensors(client) => client.send("sample", &Value::Null),
            Self::Control { .. } => crate::session::request("sample", &Value::Null),
        }
    }
}

struct Bridge {
    device: Device,
    inspect: bool,
    monitor: inspection::Monitor,
    sensors: crate::thermal::Sensors,
    checks: crate::diagnostics::validation::Checks,
    sensor_status: &'static str,
    client: Option<Connection>,
    inbox: mpsc::Receiver<Value>,
    charts: Rc<RefCell<crate::Monitor>>,
    preview_on_return: bool,
    state: Value,
    caps: Value,
    probe: String,
    outcome: String,
    busy: bool,
    sampling: bool,
    discard_sample: bool,
    mux: Option<u8>,
    proposed_mux: Option<Value>,
    actions: Vec<Vec<Intent>>,
    update: crate::updates::State,
    games: Vec<(String, String)>,
    automation: automation::Automation,
}

impl Bridge {
    fn live(&self) -> bool {
        matches!(self.client, Some(Connection::Control { .. })) && self.caps.is_object() && self.state.is_object()
    }
    fn can_enable(&self) -> bool {
        self.client.is_none() && eligible(self.device.provider, self.inspect, &self.probe)
    }
    fn render(&mut self, ui: &Dashboard) {
        ui.set_control_busy(self.busy);
        let fa = ui.get_fa();
        let t = |en, fa_text| if fa { fa_text } else { en };
        let live = self.live();
        let page = ui.get_page();
        let pending = !live && self.client.is_some() && self.probe != "observing";
        let checking = pending && self.client.as_ref().is_some_and(Connection::checking);
        let view = View {
            fa,
            caps: &self.caps,
            state: &self.state,
            live,
            motion: ui.get_quality(),
            long: ui.get_span() == 300,
            close_tray: ui.get_close_tray(),
            minimize_tray: ui.get_minimize_tray(),
            remember: ui.get_remember(),
            login: ui.get_login(),
            predator: ui.get_predator(),
            update: &self.update,
            games: &self.games,
        }
        .page(page);
        self.actions = view.actions;
        let info = self.device.info(!live);
        let heading = match page {
            1 => t("Cooling", "خنک‌کننده"),
            2 => t("Performance", "عملکرد"),
            3 => t("Keyboard lighting", "نورپردازی صفحه‌کلید"),
            4 => t("Device compatibility", "سازگاری دستگاه"),
            5 => t("Settings", "تنظیمات"),
            _ => "",
        };
        let note = if pending {
            if self.probe == "reattach" {
                t("Restoring the active session…", "در حال اتصال به نشست فعال…")
            } else if checking {
                t("Checking sensors and device profile…", "در حال بررسی حسگرها و پروفایل دستگاه…")
            } else if matches!(self.client, Some(Connection::Control { .. })) && ui.get_service_status() != "portable" {
                t("Connecting to Windows service…", "در حال اتصال به سرویس ویندوز…")
            } else {
                t("Approve the Windows prompt to continue.", "برای ادامه درخواست ویندوز را تأیید کنید.")
            }
        } else if page == 5 {
            t("Choose a palette and adjust dashboard behavior.", "رنگ‌ها و رفتار داشبورد را انتخاب کنید.")
        } else if live {
            t("Active profile", "پروفایل فعال")
        } else if self.probe == "observing" {
            t("End sensor access before enabling control.", "برای فعال کردن کنترل، دسترسی حسگر را پایان دهید.")
        } else if page == 4 && self.device.provider != Provider::Triton515 {
            match self.device.provider {
                Provider::AsusInventory
                    if self.caps["asusInterface"] == false || self.caps["asusDriverOk"] == false =>
                {
                    t(
                        "Check ASUS System Control Interface in Device Manager, then scan again.",
                        "رابط ASUS را در مدیریت دستگاه ویندوز بررسی و دوباره اسکن کنید.",
                    )
                }
                Provider::AsusInventory => t(
                    "Windows monitoring is available. ASUS firmware controls are not verified.",
                    "پایش ویندوز فعال است. کنترل سخت‌افزار ایسوس هنوز تأیید نشده است.",
                ),
                Provider::AcerProbe => t(
                    "Acer inventory is read only. Check Battery Care for charge options.",
                    "اطلاعات ایسر فقط خواندنی است. گزینه‌های شارژ را در مراقبت از باتری ببینید.",
                ),
                _ => t(
                    "Windows monitoring is available. Review the report to request model support.",
                    "پایش ویندوز فعال است. برای درخواست پشتیبانی مدل، گزارش را بررسی کنید.",
                ),
            }
        } else if self.inspect {
            t("Inspection mode keeps hardware changes disabled.", "در حالت بررسی، تغییر سخت‌افزار غیرفعال است.")
        } else if self.can_enable() && self.probe == "permission" {
            t(
                "Choose Read sensors to check temperatures without applying settings.",
                "برای بررسی دما بدون اعمال تنظیمات، خواندن حسگرها را انتخاب کنید.",
            )
        } else if self.can_enable() {
            t(
                "Enable control to review access and apply settings.",
                "برای بررسی دسترسی و اعمال تنظیمات، کنترل را فعال کنید.",
            )
        } else {
            t(
                "Control requires a verified device and sensor layout.",
                "کنترل به تأیید مدل دستگاه و چیدمان حسگرها نیاز دارد.",
            )
        };
        let note = if live && page != 5 {
            let profile = match current(&self.state) {
                "auto" => t("Default", "پیش‌فرض"),
                "balanced" => t("Balanced", "متعادل"),
                "eco" => t("Eco", "اقتصادی"),
                "turbo" => t("Turbo", "توربو"),
                _ => t("Manual", "دستی"),
            };
            format!("{note}  ·  {profile}")
        } else {
            note.to_string()
        };
        let bios =
            info["bios"].as_str().filter(|s| !s.is_empty()).map_or(String::new(), |s| format!("   ·   BIOS {s}"));
        if page == 4 {
            compatibility::populate(ui, &self.device, &self.caps, &self.probe, live);
        }
        ui.set_workspace(WorkspaceData {
            smart_cooling: live && self.state["smart"] == true,
            independent_cooling: live && self.state["independent"] == true && self.state["fallback"] != true,
            via_service: live && self.caps["service"] == true,
            profile: current(&self.state).into(),
            fallback: self.state["fallback"] == true,
            lighting: crate::editors::lighting(&self.state, &self.actions),
            heading: heading.into(),
            note: note.clone().into(),
            provider: info["provider"].as_str().unwrap_or_default().into(),
            bios: bios.into(),
            probe: if pending {
                note.clone().into()
            } else {
                session_notice(&self.outcome, fa)
                    .unwrap_or_else(|| {
                        if self.state["fallback"] == true {
                            t(
                                "Fans on Auto · Waiting for stable temperatures",
                                "فن‌ها روی خودکار · در انتظار دمای پایدار",
                            )
                        } else if self.probe == "observing" {
                            probe_text(self.sensor_status, fa)
                        } else if self.probe == "permission" && self.device.provider == Provider::AcerProbe {
                            t("Acer access denied · Windows monitoring only", "دسترسی ایسر رد شد · فقط پایش ویندوز")
                        } else {
                            probe_text(&self.probe, fa)
                        }
                    })
                    .into()
            },
            live,
            pending,
            checking: checking || (pending && matches!(self.client, Some(Connection::Control { .. }))),
            observing: self.probe == "observing",
            can_read: self.can_enable() && self.probe != "stream",
            can_enable: self.can_enable(),
            retry: self.client.is_none()
                && matches!(
                    self.probe.as_str(),
                    "permission" | "lost" | "mismatch" | "unavailable" | "slow" | "inventory"
                ),
            busy: self.busy && page != 5,
            entries: ModelRc::from(view.entries.as_slice()),
        });
    }
    fn inventory(&mut self, ui: &Dashboard, packet: &Value) {
        let probe = packet["probe"].as_str().unwrap_or_default();
        let changed = probe != self.probe || (packet["features"].is_object() && self.caps != packet["features"]);
        self.probe = probe.into();
        if probe == "observing" {
            self.outcome.clear();
            self.checks = Default::default();
            self.sensor_status = self.checks.update(&crate::thermal::vendor_values(packet));
        }
        if changed && packet["features"].is_object() {
            self.caps = packet["features"].clone();
        }
        self.sensors.packet(ui, packet);
        self.automation.temperatures(ui, self.sensors.pair());
        if changed {
            self.render(ui);
        }
    }
    fn poll(&mut self, ui: &Dashboard) {
        if ui.get_paused() && !ui.global::<crate::Play>().get_tracking() {
            return;
        }
        self.sensors.poll(ui);
        if self.sensors.pair().is_none() && ui.global::<crate::Gaming>().get_peak() > 0 {
            self.automation.temperatures(ui, None);
        }
        self.automation.preview_power(ui);
        if let Some(client) = &self.client {
            if (self.live() || self.probe == "observing") && !self.sampling {
                self.sampling = client.sample();
            }
        } else {
            let weak = ui.as_weak();
            if let Some(packet) = self
                .monitor
                .poll(self.device.provider, move || weak.upgrade_in_event_loop(|ui| ui.invoke_receive()).is_ok())
            {
                self.inventory(ui, &packet);
            }
        }
    }
    fn next_reply(&self) -> Option<Result<Value, String>> {
        match self.client.as_ref()? {
            Connection::Sensors(client) => client.replies.try_recv().ok(),
            Connection::Control { .. } => {
                let packet = self.inbox.try_recv().ok()?;
                Some(if let Some(reason) = packet["ended"].as_str() { Err(reason.to_owned()) } else { Ok(packet) })
            }
        }
    }
    fn reply(&mut self, ui: &Dashboard) {
        if ui.get_workspace().pending && self.client.as_ref().is_some_and(Connection::checking) {
            self.render(ui);
        }
        if let Some(packet) = self.monitor.receive() {
            if self.client.is_none() {
                self.inventory(ui, &packet);
            }
        }
        while let Some(result) = self.next_reply() {
            let fa = ui.get_fa();
            let mut packet = match result {
                Err(reason) => {
                    let lost = self.live() || self.probe == "reattach";
                    ui.set_access(0);
                    self.proposed_mux = None;
                    if lost && matches!(reason.as_str(), "helper-timeout" | "helper-unavailable") {
                        self.outcome = "lost-control".into();
                    } else if session_notice(&reason, fa).is_some() {
                        self.outcome.clone_from(&reason);
                    } else if lost {
                        self.outcome = "lost-control".into();
                    } else {
                        self.outcome = "helper-unavailable".into();
                    }
                    ui.set_turbo_ready(false);
                    self.automation.stop(ui);
                    self.automation.interrupt(ui);
                    self.client = None;
                    self.state = Value::Null;
                    self.caps = Value::Null;
                    self.busy = false;
                    self.sampling = false;
                    self.discard_sample = false;
                    self.mux = None;
                    self.probe = "unavailable".into();
                    self.sensors.packet(ui, &Value::Null);
                    ui.set_notice(match reason.as_str() {
                        "cancelled" => {
                            if fa { "درخواست دسترسی لغو شد" } else { "Approval cancelled" }.into()
                        }
                        "layout" => {
                            self.outcome.clear();
                            self.probe = "mismatch".into();
                            probe_text("mismatch", fa).into()
                        }
                        _ => session_notice(&self.outcome, fa).unwrap_or(&reason).into(),
                    });
                    self.render(ui);
                    if !ui.window().is_visible() {
                        let _ = ui.as_weak().upgrade_in_event_loop(|ui| {
                            let _ = crate::backdrop::show(&ui);
                            ui.invoke_pause(false);
                        });
                    }
                    break;
                }
                Ok(p) => p,
            };
            if packet["charts"].is_array() && self.probe == "reattach" {
                self.charts.borrow_mut().restore(&packet);
                self.preview_on_return = packet["preview"] == true;
                ui.invoke_refresh_chart();
                continue;
            }
            if packet["snapshot"] == true {
                self.busy = packet["busy"] == true;
                self.automation.restore(ui, &packet, std::mem::take(&mut self.preview_on_return));
            }
            if packet["checking"] == true {
                if let Some(Connection::Control { checking }) = &mut self.client {
                    *checking = true;
                    self.render(ui);
                }
                continue;
            }
            if packet["applying"] == true || packet["rejected"] == true {
                self.busy = true;
                if packet["rejected"] == true {
                    ui.set_notice(if fa { "ارتباط مشغول است" } else { "Hardware session busy" }.into());
                }
                self.render(ui);
                continue;
            }
            self.automation.observe(ui, &packet);
            if packet["samples"].is_array() && std::mem::take(&mut self.discard_sample) {
                // A command acknowledgement can share this packet. Preserve its state.
                self.sampling = false;
                packet["samples"] = Value::Null;
                packet["allowed"] = Value::Null;
                if packet["probe"] == "observing" {
                    continue;
                }
            }
            if packet["probe"] == "observing" {
                self.sampling = false;
                self.inventory(ui, &packet);
                continue;
            }
            let first = packet["caps"].is_object();
            if first {
                self.caps = packet["caps"].take();
                self.probe = "live".into();
                self.outcome.clear();
                if self.caps["mux"] == true {
                    self.mux = Some(protocol::next_gpu_mode(
                        protocol::running_gpu_mode(&system::display_adapter_ids()),
                        system::pending_gpu_mode(),
                    ) as u8);
                }
            }
            if packet["ok"] == "mux" {
                self.mux = packet["mux"].as_u64().and_then(|v| v.try_into().ok());
            }
            if let Some(allowed) = packet["allowed"].as_bool() {
                ui.set_turbo_ready(allowed);
            }
            if packet["samples"].is_array() {
                self.sampling = false;
                self.sensors.packet(ui, &packet);
                self.automation.temperatures(ui, self.sensors.pair());
                if self.probe == "observing" {
                    let status = self.checks.update(&crate::thermal::vendor_values(&packet));
                    if self.sensor_status != status {
                        self.sensor_status = status;
                        self.render(ui);
                    }
                }
            }
            if packet["ok"].is_string() || packet["error"].is_string() {
                self.busy = false;
            }
            if let Some(status) = packet["error"].as_str().or(packet["note"].as_str()).or(packet["status"].as_str()) {
                ui.set_notice(status.into());
            } else if packet["ok"] == "game" || packet["ok"] == "smart" {
                ui.set_notice(if fa { "تنظیمات این نشست اعمال شد" } else { "Session updated" }.into());
            } else if packet["ok"].is_string() {
                ui.set_confirmations(ui.get_confirmations().wrapping_add(1));
                ui.set_notice(if fa { "تغییرات ذخیره شد" } else { "Changes saved" }.into());
            }
            if packet["state"].is_object() {
                let mut next = packet["state"].take();
                next["mux"] = json!(self.mux);
                // Curve targets can change every tick. Preserve any unsaved field and plot drafts.
                next.as_object_mut().unwrap().remove("target");
                let refresh = first || self.state != next || packet["ok"].is_string() || packet["error"].is_string();
                self.state = next;
                if refresh {
                    self.render(ui);
                }
            }
            if first {
                self.poll(ui);
            }
        }
    }
    fn update_games(&mut self, ui: &Dashboard, action: Intent, text: &str) {
        let mut games = self.games.clone();
        match action {
            Intent::DeleteGame(i) if i < games.len() => {
                games.remove(i);
            }
            Intent::AddGame if games.len() < 32 => {
                let mode = self.state["mode"].as_str().unwrap_or_default();
                if !valid_game(text.trim(), mode) {
                    invalid(ui);
                    return;
                }
                games.push((text.trim().to_owned(), mode.to_owned()));
            }
            _ => return,
        }
        let result = (|| -> Option<()> {
            let path = game_path(&self.device)?;
            std::fs::create_dir_all(path.parent()?).ok()?;
            let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
            std::fs::write(&tmp, serde_json::to_vec(&games).ok()?).ok()?;
            std::fs::rename(tmp, path).ok()
        })();
        if result.is_some() {
            self.games = games;
            self.render(ui);
        } else {
            save_error(ui);
        }
    }
}

pub fn save_error(ui: &Dashboard) {
    ui.set_notice(if ui.get_fa() { "ذخیرهٔ تنظیمات ممکن نشد" } else { "Could not save preferences" }.into());
}
fn invalid(ui: &Dashboard) {
    ui.set_notice(
        if ui.get_fa() {
            "مقدار واردشده معتبر نیست"
        } else {
            "Check the value and format before applying."
        }
        .into(),
    );
}
fn active(ui: &Dashboard) -> bool {
    ui.window().is_visible() && !ui.get_paused()
}

pub fn attach(ui: &Dashboard, charts: Rc<RefCell<crate::Monitor>>) -> mpsc::SyncSender<Value> {
    let (sender, inbox) = mpsc::sync_channel(32);
    let device = Device::detect();
    ui.set_triton_map(device.triton_controller());
    let info = device.info(true);
    ui.set_device(info["model"].as_str().filter(|s| !s.is_empty()).unwrap_or("Windows").into());
    let inspect = flag("--inspect") || flag("--benchmark") || !flag("--managed");
    crate::battery::attach(ui, &device, inspect);
    if !inspect && ui.get_triton_map() {
        ui.set_predator(i32::from(flag("--predator-key")));
    }
    let games = if inspect { vec![] } else { load_games(&device).unwrap_or_default() };
    let returning = !inspect && ui.get_triton_map() && flag("--reattach");
    let bridge = Rc::new(RefCell::new(Bridge {
        automation: automation::Automation::load(&device, inspect),
        device,
        inspect,
        monitor: Default::default(),
        sensors: Default::default(),
        checks: Default::default(),
        sensor_status: "observing",
        client: returning.then_some(Connection::Control { checking: true }),
        inbox,
        charts,
        preview_on_return: false,
        state: Value::Null,
        caps: Value::Null,
        probe: if returning { "reattach".into() } else { String::new() },
        outcome: String::new(),
        busy: false,
        sampling: false,
        discard_sample: false,
        mux: None,
        proposed_mux: None,
        actions: vec![],
        games,
        update: if inspect { crate::updates::State::Disabled } else { crate::updates::State::Idle },
    }));
    bridge.borrow_mut().sensors.packet(ui, &Value::Null);
    let weak = ui.as_weak();
    let state = bridge.clone();
    ui.on_display_gpu(move |value| {
        if let Some(ui) = weak.upgrade() {
            state.borrow_mut().sensors.receive(&ui, value);
        }
    });
    bridge.borrow_mut().render(ui);
    let weak = ui.as_weak();
    let state = bridge.clone();
    ui.on_receive(move || {
        if let Some(ui) = weak.upgrade() {
            state.borrow_mut().reply(&ui);
            // A hide during verification or a pending command becomes a
            // full park only after the helper has confirmed the result.
            if ui.get_paused() && !ui.window().is_visible() && ui.get_workspace().live && !crate::keep_renderer(&ui) {
                ui.invoke_to_tray();
            }
        }
    });
    let weak = ui.as_weak();
    let state = bridge.clone();
    ui.on_poll_device(move || {
        if let Some(ui) = weak.upgrade() {
            state.borrow_mut().poll(&ui);
        }
    });
    let weak = ui.as_weak();
    let state = bridge.clone();
    ui.on_resume_device(move || {
        if let Some(ui) = weak.upgrade() {
            ui.global::<crate::Play>().invoke_action(4);
            ui.invoke_reset_history();
            ui.invoke_reset_battery();
            ui.set_turbo_ready(false);
            let mut b = state.borrow_mut();
            b.sensors.invalidate(&ui);
            b.automation.interrupt(&ui);
            if b.probe == "observing" {
                b.checks = Default::default();
                b.sensor_status = "sampling";
                b.render(&ui);
            }
            b.discard_sample = b.sampling;
            if b.client.is_none() {
                b.monitor.reset();
            }
            b.poll(&ui);
        }
    });
    let weak = ui.as_weak();
    let state = bridge.clone();
    ui.on_navigate(move |page| {
        if let Some(ui) = weak.upgrade() {
            if (0..=5).contains(&page) {
                if page == 0 && ui.get_page() != 0 {
                    ui.invoke_refresh_chart();
                }
                if page == 4 && ui.get_page() != 4 {
                    ui.invoke_read_health();
                }
                ui.set_page(page);
                if page == 2 {
                    ui.global::<crate::Play>().invoke_refresh();
                }
                ui.set_notice("".into());
                state.borrow_mut().render(&ui);
            }
        }
    });
    let weak = ui.as_weak();
    let state = bridge.clone();
    ui.on_retry(move || {
        if let Some(ui) = weak.upgrade().filter(active) {
            let mut b = state.borrow_mut();
            if b.client.is_none() {
                b.monitor.reset();
                b.outcome.clear();
                ui.set_notice("".into());
                b.poll(&ui);
            }
        }
    });
    let weak = ui.as_weak();
    let state = bridge.clone();
    ui.on_update_done(move || {
        if let Some(ui) = weak.upgrade() {
            let mut b = state.borrow_mut();
            b.update.finish();
            if ui.get_page() == 5 {
                b.render(&ui);
            }
        }
    });
    access::bind(ui, &bridge);
    automation::bind(ui, &bridge);
    ui.on_hold_control(|hold| {
        let _ = crate::session::request("hold", &Value::Bool(hold));
    });
    let weak = ui.as_weak();
    ui.on_choose(move |row, n, text| {
        if let Some(ui) = weak.upgrade().filter(active) {
            if ui.get_access() != 0 {
                return;
            }
            let Some(intent) = bridge.borrow().actions.get(row as usize).and_then(|a| a.get(n as usize)).cloned()
            else {
                return;
            };
            let Some(action) = intent.resolve(&text) else {
                invalid(&ui);
                return;
            };
            match action {
                Intent::Language => {
                    if ui.get_fa() != (n == 1) {
                        ui.invoke_language();
                    }
                }
                Intent::Motion => {
                    if ui.get_quality() != n {
                        ui.invoke_motion(n);
                    }
                }
                Intent::Range => ui.invoke_range(if n == 1 { 300 } else { 60 }),
                Intent::CloseTray | Intent::MinimizeTray => {
                    if action == Intent::CloseTray {
                        ui.set_close_tray(n == 1);
                    } else {
                        ui.set_minimize_tray(n == 1);
                    }
                    crate::publish(&ui);
                    bridge.borrow_mut().render(&ui);
                }
                Intent::Predator => {
                    if !bridge.borrow().inspect && ui.get_triton_map() {
                        crate::session::notify(if n == 1 { crate::button::ENABLE } else { crate::button::DISABLE });
                    }
                }
                Intent::Update => {
                    if bridge.borrow_mut().update.start(&ui) {
                        bridge.borrow_mut().render(&ui);
                    }
                }
                Intent::Reset => ui.invoke_reset_window(),
                Intent::Remember | Intent::Login => {
                    ui.set_notice("".into());
                    if action == Intent::Remember {
                        ui.set_remember(n == 1);
                        crate::desktop::save(&ui);
                    } else if n == 1 && ui.get_login() >= 2 {
                        ui.invoke_manage_service();
                    } else if let Some(value) = crate::login::registration(Some(i32::from(n == 1))) {
                        ui.set_login(value);
                    } else {
                        save_error(&ui);
                    }
                    bridge.borrow_mut().render(&ui);
                }
                _ => {
                    if !bridge.borrow().live() || bridge.borrow().busy {
                        return;
                    }
                    let mut b = bridge.borrow_mut();
                    if let Intent::Send(key, arg) = action {
                        if key == "mux" {
                            b.proposed_mux = Some(arg);
                            ui.set_access(access::MUX);
                        } else {
                            b.submit(&ui, key, &arg);
                        }
                    } else {
                        b.update_games(&ui, action, &text);
                    }
                }
            }
        }
    });
    sender
}
