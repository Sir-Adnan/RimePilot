//! Resident, standard-user control engine. No window handle or Slint event loop.
//! Only the service or an approved portable helper owns hardware writes.
pub mod activity;
mod decisions;
pub use decisions::Decisions;
mod display;
pub use display::{Plan as DisplayPlan, Policy as DisplayPolicy};
mod engine;
pub mod foreground;
mod hotkeys;
pub mod rules;

use engine::{Engine, Transport};
use rimepilot_hardware::broker::{Access, Client, Startup};
use serde_json::{json, Value};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::{self, Receiver, SyncSender},
    Arc, OnceLock,
};

pub const PROFILES: [&str; 4] = ["auto", "eco", "balanced", "turbo"];

pub fn supported(caps: &Value, mode: &str) -> bool {
    match mode {
        "auto" => caps["fans"][0] == true && caps["fans"][1] == true,
        "manual" => true,
        _ => caps[mode] == true,
    }
}

/// A single, short-lived view for the native tray menu.
pub struct TrayView {
    pub readings: Value,
    pub presets: [bool; 3],
}

type Peek = Box<dyn FnOnce(TrayView) + Send>;

enum Event {
    Peek(Peek),
    Preset(usize),
    Connect(Access),
    Request(Value),
    Park,
    Snapshot,
    Resume,
    Wake,
    Match(u64, i32),
    Activity(u64, activity::Reading),
    Panel(u64, [&'static str; 2]),
    Shortcut(u32, usize),
    End,
}

fn access(value: &Value) -> Option<Access> {
    let [key, arg] = value.as_array()?.as_slice() else { return None };
    match (key.as_str()?, arg) {
        ("open", Value::String(route)) if route == "service" => Some(Access::Service),
        ("open", Value::String(route)) if route == "portable" => Some(Access::Portable),
        ("open", Value::String(route)) if route == "auto" => Some(Access::Auto),
        _ => None,
    }
}

// No worker, timer, process scan or elevated client until an approved request
// arrives from a managed dashboard or a verified sign-in registration.
pub struct Endpoint {
    deliver: Arc<dyn Fn(Value) -> bool + Send + Sync>,
    closed: Arc<AtomicBool>,
    events: OnceLock<SyncSender<Event>>,
    finished: OnceLock<std::sync::Mutex<Receiver<()>>>,
}

impl Endpoint {
    pub fn new(deliver: impl Fn(Value) -> bool + Send + Sync + 'static) -> Self {
        Self { deliver: Arc::new(deliver), closed: Arc::default(), events: OnceLock::new(), finished: OnceLock::new() }
    }

    // One writer (the dashboard reader). Resume and shutdown can race with it.
    pub fn request(&self, value: Value) -> bool {
        let event = match access(&value) {
            Some(route) => Event::Connect(route),
            None if value[0] == "open" => return false,
            None => Event::Request(value),
        };
        self.enqueue(event)
    }

    // Only the resident host can initiate an opted-in sign-in. Renderer
    // packets can never choose this route or its power policy.
    pub fn sign_in(&self, policy: Startup) -> bool {
        self.events.get().is_none() && self.enqueue(Event::Connect(Access::SignIn(policy)))
    }

    fn enqueue(&self, event: Event) -> bool {
        if self.closed.load(Ordering::Acquire) {
            return false;
        }
        if self.events.get().is_none() {
            if !matches!(event, Event::Connect(_)) {
                return false;
            }
            let (tx, rx) = mpsc::sync_channel(32);

            let closed = self.closed.clone();
            if self.events.set(tx.clone()).is_err() {
                return false;
            }
            let deliver = self.deliver.clone();
            let (done, finished) = mpsc::channel();
            let _ = self.finished.set(std::sync::Mutex::new(finished));
            if std::thread::Builder::new()
                .name("control-session".into())
                .spawn(move || {
                    run(
                        tx,
                        rx,
                        closed,
                        |value| deliver(value),
                        |wake, approval, route| {
                            Client::open(
                                route,
                                move || {
                                    let _ = wake.try_send(Event::Wake);
                                },
                                move || !approval.load(Ordering::Acquire),
                            )
                        },
                    );
                    let _ = done.send(());
                })
                .is_err()
            {
                return false;
            }
        }
        self.events.get().is_some_and(|tx| tx.send(event).is_ok())
    }

    pub fn resume(&self) {
        if let Some(tx) = self.events.get() {
            let _ = tx.try_send(Event::Resume);
        }
    }

    /// Ask an existing worker for a fresh view. Never starts the helper.
    pub fn snapshot(&self) -> bool {
        self.try_active(Event::Snapshot)
    }

    /// Best effort only. A saturated queue leaves normal delivery enabled
    /// and the host still discards any in-flight dashboard packets.
    pub fn park_renderer(&self) {
        self.try_active(Event::Park);
    }

    fn try_active(&self, event: Event) -> bool {
        !self.closed.load(Ordering::Acquire) && self.events.get().is_some_and(|tx| tx.try_send(event).is_ok())
    }

    /// Only an existing worker can fulfill a menu request. A slow sensor
    /// must never hold up the shell or fill the helper queue.
    pub fn peek(&self, ready: impl FnOnce() + Send + 'static) -> Option<Receiver<TrayView>> {
        let (tx, rx) = mpsc::sync_channel(1);
        self.try_active(Event::Peek(Box::new(move |view| {
            if tx.try_send(view).is_ok() {
                ready();
            }
        })))
        .then_some(rx)
    }

    pub fn preset(&self, index: usize) -> bool {
        index < 3 && self.try_active(Event::Preset(index))
    }

    pub fn close(&self) {
        self.closed.store(true, Ordering::Release);
        if let Some(tx) = self.events.get() {
            let _ = tx.try_send(Event::End);
        }
    }
}

impl Drop for Endpoint {
    fn drop(&mut self) {
        self.close();
        // Keep the desktop process alive while owned panel changes unwind.
        if let Some(Ok(rx)) = self.finished.get_mut().map(std::sync::Mutex::get_mut) {
            let _ = rx.recv_timeout(std::time::Duration::from_millis(2300));
        }
    }
}

fn run<T: Transport>(
    tx: SyncSender<Event>,
    rx: Receiver<Event>,
    closed: Arc<AtomicBool>,
    mut deliver: impl FnMut(Value) -> bool,
    mut connect: impl FnMut(SyncSender<Event>, Arc<AtomicBool>, Access) -> T,
) {
    let mut engine = None;
    let mut serial = 0u64;
    while let Ok(event) = rx.recv() {
        if closed.load(Ordering::Acquire) || matches!(event, Event::End) {
            break;
        }
        if let Event::Connect(route) = event {
            if engine.is_some() {
                break;
            }
            let client = connect(tx.clone(), closed.clone(), route);
            engine = Some(Engine::new(client, tx.clone()));
            continue;
        }
        let Some(active) = &mut engine else {
            if matches!(event, Event::Snapshot) && !deliver(json!({"ended":"lost-control"})) {
                break;
            }
            continue;
        };
        // Always drain replies. If notifications coalesce when the queue is
        // full, any queued event also observes the completed transaction.
        if let Err(reason) = active.advance(event, &mut serial, &mut deliver) {
            engine = None;
            if !deliver(json!({"ended": reason})) {
                break;
            }
        }
    }
}
