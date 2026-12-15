//! A single control session can outlive several dashboard processes.
//! Only the inherited pipe reader can surrender a dashboard connection.
use crate::{
    control::Endpoint,
    session,
    tray::{Mailbox, STATUS},
};
use rimepilot_hardware::profiles::Decision;
use serde_json::{json, Value};
use std::sync::{mpsc::SyncSender, Arc, Mutex};

type Pipe = SyncSender<Vec<u8>>;

#[derive(Default, Debug, Copy, Clone, PartialEq, Eq)]
pub(super) enum Status {
    #[default]
    Idle,
    Starting,
    Skipped,
    Profile(&'static str),
    Pilot(Decision),
    Cooling,
    Fallback,
    Lost,
}

impl Status {
    fn from_state(state: &Value) -> Self {
        if state["fallback"] == true {
            return Self::Fallback;
        }
        if state["afterGame"] == true && state["reason"] == "standby" {
            return Self::Cooling;
        }
        if let Some(decision) = state["reason"].as_str().and_then(Decision::parse) {
            return Self::Pilot(decision);
        }
        Self::Profile(match crate::pages::current(state) {
            "auto" => "Auto",
            "eco" => "Eco",
            "balanced" => "Balanced",
            "turbo" => "Turbo",
            _ => "Manual",
        })
    }

    pub fn label(self, fa: bool) -> &'static str {
        match (self, fa) {
            (Self::Cooling, true) => "اتوپایلوت · خنک‌سازی پس از بازی",
            (Self::Cooling, false) => "AutoPilot · Post-game cooling",
            (Self::Pilot(decision), _) => pilot_label(decision, fa),
            (Self::Idle, _) => "",
            (Self::Starting, true) => "در حال بررسی کنترل خودکار",
            (Self::Starting, false) => "Checking automatic control",
            (Self::Skipped, true) => "فقط پایش · کنترل خودکار شروع نشد",
            (Self::Skipped, false) => "Monitoring · Automatic control skipped",
            (Self::Lost, true) => "کنترل متوقف شد · وضعیت دستگاه را بررسی کنید",
            (Self::Lost, false) => "Control stopped · Check device",
            (Self::Fallback, true) => "فن خودکار · در انتظار دمای پایدار",
            (Self::Fallback, false) => "Fans on Auto · Waiting for stable readings",
            (Self::Profile("Auto"), true) => "کنترل فعال · پیش‌فرض",
            (Self::Profile("Eco"), true) => "کنترل فعال · اقتصادی",
            (Self::Profile("Balanced"), true) => "کنترل فعال · متعادل",
            (Self::Profile("Turbo"), true) => "کنترل فعال · توربو",
            (Self::Profile(_), true) => "کنترل فعال · دستی",
            (Self::Profile("Auto"), false) => "Control active · Default",
            (Self::Profile("Eco"), false) => "Control active · Eco",
            (Self::Profile("Balanced"), false) => "Control active · Balanced",
            (Self::Profile("Turbo"), false) => "Control active · Turbo",
            (Self::Profile(_), false) => "Control active · Manual",
        }
    }
}

fn pilot_label(decision: Decision, fa: bool) -> &'static str {
    let (en, persian) = match decision {
        Decision::Reserve => ("AutoPilot · Eco · Charge falling on AC", "اتوپایلوت · اقتصادی · افت شارژ با برق"),
        Decision::Light => ("AutoPilot · Eco · Light load", "اتوپایلوت · اقتصادی · بار سبک"),
        Decision::Workload => ("AutoPilot · Balanced · Sustained load", "اتوپایلوت · متعادل · بار مداوم"),
        Decision::Thermal => ("AutoPilot · Eco · Thermal guard", "اتوپایلوت · اقتصادی · کنترل دما"),
        Decision::Power => ("AutoPilot · Eco · Power limit", "اتوپایلوت · اقتصادی · محدودیت برق"),
        Decision::Reconnecting => ("AutoPilot · Eco · Checking AC", "اتوپایلوت · اقتصادی · بررسی برق"),
        Decision::Game => ("AutoPilot · Balanced · Game rule", "اتوپایلوت · متعادل · قانون بازی"),
        Decision::Economy => ("AutoPilot · Eco · Game rule", "اتوپایلوت · اقتصادی · قانون بازی"),
        Decision::Standby => ("AutoPilot · Base profile", "اتوپایلوت · پروفایل اصلی"),
    };
    if fa {
        persian
    } else {
        en
    }
}

#[derive(Default)]
struct Route {
    pipe: Option<Pipe>,
    waiting: bool,
    status: Status,
    ended: Option<String>,
    paused: Option<i64>,
    warning: Option<String>,
    charts: Option<Vec<u8>>,
    readings: Option<(std::time::Instant, [Option<u16>; 6])>,
}

impl Route {
    fn deliver(&mut self, mut packet: Value) -> bool {
        if let Some(reason) = packet["ended"].as_str() {
            self.readings = None;
            self.ended = Some(reason.to_owned());
            self.status = if self.pipe.is_some() {
                Status::Idle
            } else if self.status == Status::Starting
                && matches!(reason, "service-unavailable" | "startup-skipped" | "layout" | "sensor-denied")
            {
                Status::Skipped
            } else {
                Status::Lost
            };
        } else if packet["state"].is_object() {
            self.status = Status::from_state(&packet["state"]);
            self.ended = None;
        }
        if self.pipe.is_some() && !self.waiting && packet["samples"].is_array() {
            self.readings = Some((std::time::Instant::now(), crate::thermal::vendor_values(&packet)));
        }
        // Discard display traffic while parked, including the last in-flight
        // sample. Only a snapshot or end-of-session may open a new stream.
        if self.pipe.is_none() || self.waiting {
            if let Some(reason) = packet["paused"].as_i64() {
                self.paused = Some(reason);
            }
            if let Some(message) = packet["error"].as_str().or(packet["status"].as_str()) {
                self.warning = Some(message.to_owned());
            }
            if packet["snapshot"] != true && !packet["ended"].is_string() {
                return true;
            }
        }
        let Some(pipe) = &self.pipe else { return true };
        if packet["snapshot"] == true {
            if let Some(reason) = self.paused.take() {
                packet["paused"] = json!(reason);
            }
            if let Some(message) = self.warning.take() {
                packet["status"] = json!(message);
            }
        }
        self.waiting = false;
        session::frame(&[session::REPLY], &packet).is_ok_and(|bytes| pipe.try_send(bytes).is_ok())
    }

    fn park(&mut self, data: Value) -> bool {
        if self.pipe.is_none() || self.waiting || !data["charts"].is_array() {
            return false;
        }
        if self.ended.is_some() {
            self.status = Status::Lost;
        } else if self.status == Status::Idle {
            return false;
        }
        self.charts = session::frame(&[session::REPLY], &data).ok();
        self.readings = None;
        self.pipe = None;
        true
    }

    fn bind(&mut self, pipe: Pipe) -> bool {
        self.pipe = Some(pipe.clone());
        if let Some(reason) = self.ended.take() {
            self.warning = None;
            self.paused = None;
            self.charts = None;
            return self.deliver(json!({"ended":reason}));
        }
        if let Some(charts) = self.charts.take() {
            if pipe.try_send(charts).is_err() {
                return false;
            }
        }
        self.waiting = self.status != Status::Starting;
        true
    }
}

pub(super) struct Resident {
    pub endpoint: Endpoint,
    route: Arc<Mutex<Route>>,
}

impl Resident {
    pub fn new(mail: Mailbox, pipe: Pipe) -> Self {
        Self::with_route(mail, Route { pipe: Some(pipe), ..Default::default() })
    }

    pub fn sign_in(mail: Mailbox, policy: rimepilot_hardware::broker::Startup) -> Self {
        let session = Self::with_route(mail, Route { status: Status::Starting, ..Default::default() });
        if !session.endpoint.sign_in(policy) {
            session.route.lock().unwrap().deliver(json!({"ended":"startup-skipped"}));
        }
        session
    }

    fn with_route(mail: Mailbox, initial: Route) -> Self {
        let route = Arc::new(Mutex::new(initial));
        let out = route.clone();
        let endpoint = Endpoint::new(move |packet| {
            let Ok(mut route) = out.lock() else { return false };
            let old = route.status;
            let ok = route.deliver(packet);
            if old != route.status {
                mail.post(STATUS, 0);
            }
            ok
        });
        Self { endpoint, route }
    }

    pub fn status(&self) -> Status {
        self.route.lock().map_or(Status::Lost, |r| r.status)
    }

    pub fn menu(&self, parked: bool, mail: Mailbox) -> crate::tray::Summary {
        use crate::tray::Summary;
        let status = self.status();
        if !matches!(status, Status::Profile(_) | Status::Pilot(_) | Status::Cooling | Status::Fallback) {
            return Summary::default();
        }
        if !parked {
            let recent = self
                .route
                .lock()
                .ok()
                .and_then(|r| r.readings)
                .filter(|(at, _)| at.elapsed().as_secs() < 4)
                .map(|(_, sample)| sample);
            return Summary { readings: recent, ..Default::default() };
        }
        let pending = self.endpoint.peek(move || mail.post(crate::tray::READINGS, 0));
        let selected = match self.status() {
            Status::Profile("Auto") => Some(0),
            Status::Profile("Eco") => Some(1),
            Status::Profile("Balanced") => Some(2),
            Status::Profile(_) | Status::Pilot(_) | Status::Cooling | Status::Fallback => None,
            _ => return Summary::default(),
        };
        Summary { pending, selected, ..Default::default() }
    }

    pub fn park(&self, data: Value) -> bool {
        self.route.lock().is_ok_and(|mut route| {
            if !route.park(data) {
                return false;
            }
            // Order this hint before a subsequent bind queues its snapshot.
            self.endpoint.park_renderer();
            true
        })
    }

    pub fn reattach(&self, pipe: Pipe) -> bool {
        let Ok(mut route) = self.route.lock() else { return false };
        if !route.bind(pipe) {
            return false;
        }
        if route.waiting && !self.endpoint.snapshot() {
            self.endpoint.close();
            return route.deliver(json!({"ended":"lost-control"}));
        }
        true
    }

    pub fn resume(&self) {
        if let Ok(mut route) = self.route.lock() {
            route.charts = None;
            route.readings = None;
        }
        self.endpoint.resume();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::{sync_channel, Receiver};

    fn frame(rx: &Receiver<Vec<u8>>) -> Value {
        let bytes = rx.try_recv().unwrap();
        assert_eq!(bytes[0], session::REPLY);
        session::read_frame(&mut &bytes[1..]).unwrap()
    }

    fn live() -> Route {
        let (pipe, rx) = sync_channel(2);
        let mut r = Route { pipe: Some(pipe), ..Default::default() };
        let packet = json!({"caps":{},"state":{"mode":"balanced"}});
        assert!(r.deliver(packet.clone()));
        assert_eq!(frame(&rx), packet);
        assert!(r.park(json!({"charts":[[],[]]})));
        assert!(rx.recv().is_err());
        r
    }

    #[test]
    fn opening_during_sign_in_waits_for_the_original_reply() {
        let mut r = Route { status: Status::Starting, ..Default::default() };
        let (pipe, rx) = sync_channel(2);
        assert!(r.bind(pipe));
        assert!(!r.waiting);
        let reply = json!({"caps":{"service":true},"state":{"mode":"auto"}});
        assert!(r.deliver(reply.clone()));
        assert_eq!(frame(&rx), reply);
        let mut skipped = Route { status: Status::Starting, ..Default::default() };
        assert!(skipped.deliver(json!({"ended":"startup-skipped"})));
        assert_eq!(skipped.status, Status::Skipped);
        let (pipe, rx) = sync_channel(1);
        assert!(skipped.bind(pipe));
        assert_eq!(frame(&rx)["ended"], "startup-skipped");
    }

    #[test]
    fn confirmed_pilot_reason_reaches_tray_without_masking_fan_fallback() {
        let mut r = live();
        assert!(r.deliver(json!({"state":{"mode":"eco","reason":"thermal"}})));
        assert_eq!(r.status.label(false), "AutoPilot · Eco · Thermal guard");
        assert!(r.status.label(true).contains("دما"));
        assert!(r.deliver(json!({"state":{"mode":"eco","reason":"thermal","fallback":true}})));
        assert_eq!(r.status, Status::Fallback);
        assert!(r.deliver(json!({"state":{"mode":"eco","reason":"standby","afterGame":true}})));
        assert_eq!(r.status, Status::Cooling);
        assert!(r.deliver(json!({"state":{"mode":"eco","reason":null}})));
        assert_eq!(r.status, Status::Profile("Eco"));
    }

    #[test]
    fn idle_or_pending_cannot_park() {
        let (tx, _) = sync_channel(1);
        let mut r = Route { pipe: Some(tx), ..Default::default() };
        assert!(!r.park(json!({"charts":[[],[]]})));
        r.status = Status::Profile("Auto");
        r.waiting = true;
        assert!(!r.park(json!({"charts":[[],[]]})));
        r.waiting = false;
        assert!(!r.park(json!(null)));
    }

    #[test]
    fn parked_session_drops_telemetry_and_replays_only_one_snapshot() {
        let mut r = live();
        for _ in 0..50 {
            assert_eq!(r.status, Status::Profile("Balanced"));
            for _ in 0..200 {
                assert!(r.deliver(json!({"samples":[73,64]})));
            }
            assert!(r.deliver(json!({"state":{"mode":"eco","fallback":true},"paused":1})));
            assert_eq!(r.status, Status::Fallback);
            let (tx, rx) = sync_channel(2);
            assert!(r.bind(tx));
            assert!(r.deliver(json!({"ok":"mode","state":{"mode":"eco"}})));
            assert!(r.deliver(json!({"snapshot":true,"state":{"mode":"balanced"}})));
            assert_eq!(frame(&rx), json!({"charts":[[],[]]}));
            assert_eq!(frame(&rx), json!({"snapshot":true,"state":{"mode":"balanced"},"paused":1}));
            assert!(!r.waiting);
            assert!(r.park(json!({"charts":[[],[]]})));
            assert!(rx.recv().is_err());
        }
    }

    #[test]
    fn parked_failure_is_reported_instead_of_reattaching_or_relaunching() {
        let mut r = live();
        let failure = json!({"ended":"recovery-pending"});
        assert!(r.deliver(failure.clone()));
        assert_eq!(r.status, Status::Lost);
        let (pipe, rx) = sync_channel(1);
        assert!(r.bind(pipe));
        assert_eq!(frame(&rx), failure);
        assert!(!r.waiting);
        assert_eq!(r.status, Status::Idle);
        assert!(r.charts.is_none());
    }
}
