//! A separate desktop worker keeps display driver calls off the control loop.
mod native;
use native::Screen;
use std::{
    sync::mpsc::{self, Receiver, SyncSender},
    time::{Duration, Instant},
};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};

#[derive(Default)]
pub struct Policy {
    since: Option<Instant>,
    last: Option<Instant>,
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Plan {
    #[default]
    Waiting,
    Protected,
    Save(u8),
}

impl Plan {
    /// A sustained drain can deepen only an already eligible brightness plan.
    /// Other opt-ins only inspect whether the plan is Save, never its amount.
    pub fn with_drain(self, fast: bool) -> Self {
        match self {
            Self::Save(step) if fast => Self::Save(step.max(20)),
            plan => plan,
        }
    }
}

impl Policy {
    pub fn sample(&mut self, power: (Option<bool>, Option<u8>), protected: bool, idle: bool, now: Instant) -> Plan {
        if self.last.is_none_or(|t| now.saturating_duration_since(t) > Duration::from_secs(8)) {
            self.since = None;
        }
        self.last = Some(now);
        if protected || !matches!(power, (Some(false), Some(0..=100))) {
            self.since = None;
            return if protected { Plan::Protected } else { Plan::Waiting };
        }
        if now.saturating_duration_since(*self.since.get_or_insert(now)) < Duration::from_secs(15) {
            return Plan::Waiting;
        }
        Plan::Save(if idle {
            25
        } else if power.1.is_some_and(|n| n <= 20) {
            20
        } else {
            10
        })
    }
}

// Each feature retains its own baseline. An external edit surrenders ownership
// for the rest of this AutoPilot session, including at shutdown.
#[derive(Default)]
struct Override<T> {
    owned: Option<(T, T)>,
    paused: bool,
    failed: bool,
}

impl<T: Copy + Eq> Override<T> {
    fn update(
        &mut self,
        current: impl Fn() -> Option<T>,
        target: Option<impl FnOnce(T) -> T>,
        change: impl Fn(T, T) -> bool,
    ) -> &'static str {
        if self.paused {
            return "manual";
        }
        if self.owned.is_none() && self.failed {
            return "unavailable";
        }
        if self.owned.is_none() && target.is_none() {
            return "waiting";
        }
        let Some(now) = current() else { return "unavailable" };
        let (base, expected) = self.owned.unwrap_or((now, now));
        if now != expected {
            self.owned = None;
            self.paused = true;
            return "manual";
        }
        let wanted = target.map_or(base, |f| f(base));
        if wanted != now {
            let ok = change(now, wanted);
            let mut actual = current();
            if ok && actual == Some(now) {
                // Some WMI providers commit one display frame after returning.
                std::thread::sleep(Duration::from_millis(100));
                actual = current();
            }
            if actual != Some(wanted) {
                // A successful, delayed write may still need undoing on exit.
                if ok && wanted != base && (actual.is_none() || actual == Some(now)) {
                    self.owned = Some((base, wanted));
                }
                self.failed = true;
                return "unavailable";
            }
        }
        self.owned = (wanted != base).then_some((base, wanted));
        if self.owned.is_some() {
            "active"
        } else {
            "unchanged"
        }
    }
}

fn dim(base: u8, step: u8, levels: &[u8]) -> u8 {
    let low = base.saturating_sub(step).max(35);
    levels.iter().copied().filter(|&v| v >= low && v < base).min().unwrap_or(base)
}

#[derive(Default)]
struct Session {
    identity: Option<native::Identity>,
    light: Override<u8>,
    rate: Override<u32>,
}

impl Session {
    fn active(&self) -> bool {
        self.light.owned.is_some() || self.rate.owned.is_some()
    }
    fn apply(&mut self, mask: u8, plan: Plan) -> [&'static str; 2] {
        let mut result = [if plan == Plan::Protected { "protected" } else { "waiting" }; 2];
        let step = match plan {
            Plan::Save(n) if matches!(rimepilot_hardware::system::reported_power(), (Some(false), Some(_))) => Some(n),
            _ => None,
        };
        if !self.active() && step.is_none() {
            if self.light.paused {
                result[0] = "manual";
            }
            if self.rate.paused {
                result[1] = "manual";
            }
            return result;
        }
        let Some(screen) = Screen::open() else { return ["unavailable"; 2] };
        if self.identity.as_ref().is_some_and(|id| *id != screen.identity) {
            return ["unavailable"; 2];
        }
        if mask & 2 != 0 {
            result[1] = self.rate.update(
                || screen.hz(),
                step.map(|_| |hz| if hz > 75 { 60 } else { hz }),
                |from, to| screen.set_hz(from, to),
            );
        }
        if mask & 1 != 0 {
            result[0] = if let Some((value, levels)) = screen.light() {
                let initial = std::cell::Cell::new(Some(value));
                self.light.update(
                    || initial.take().or_else(|| screen.light().map(|r| r.0)),
                    step.map(|step| move |base| dim(base, step, &levels)),
                    |from, to| screen.set_light(from, to),
                )
            } else {
                "unavailable"
            };
        }
        if step.is_none() {
            for item in &mut result {
                if matches!(*item, "unchanged" | "waiting") {
                    *item = if plan == Plan::Protected { "protected" } else { "waiting" };
                }
            }
        }
        self.identity = Some(screen.identity);
        result
    }
}

pub(crate) struct Worker {
    tx: Option<SyncSender<(Instant, Plan)>>,
    done: Receiver<()>,
}

impl Worker {
    pub fn start(mask: u8, report: impl Fn([&'static str; 2]) + Send + 'static) -> Option<Self> {
        if mask & 3 == 0 {
            return None;
        }
        let (tx, rx) = mpsc::sync_channel::<(Instant, Plan)>(4);
        let (end, done) = mpsc::channel();
        std::thread::Builder::new()
            .name("panel-policy".into())
            .spawn(move || {
                if unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_err() {
                    report(["unavailable"; 2]);
                    return;
                }
                let mut session = Session::default();
                let mut previous = None;
                let mut status = [""; 2];
                'worker: loop {
                    let mut message = match rx.recv_timeout(Duration::from_secs(12)) {
                        Ok(value) => value,
                        Err(mpsc::RecvTimeoutError::Timeout) => (Instant::now(), Plan::Waiting),
                        Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    };
                    // A slow driver must never replay queued savings after a
                    // newer game, resume, shutdown or release signal.
                    loop {
                        match rx.try_recv() {
                            Ok(newer) => message = newer,
                            Err(mpsc::TryRecvError::Empty) => break,
                            Err(mpsc::TryRecvError::Disconnected) => break 'worker,
                        }
                    }
                    let (now, mut plan) = message;
                    if now.elapsed() >= Duration::from_secs(7) {
                        plan = Plan::Waiting;
                    }
                    if previous.is_some_and(|(at, last)| {
                        last == plan && now.saturating_duration_since(at) < Duration::from_secs(15)
                    }) {
                        continue;
                    }
                    previous = Some((now, plan));
                    let next = session.apply(mask, plan);
                    if next != status {
                        report(next);
                        status = next;
                    }
                }
                if session.active() {
                    session.apply(mask, Plan::Waiting);
                }
                unsafe { CoUninitialize() };
                let _ = end.send(());
            })
            .ok()?;
        Some(Self { tx: Some(tx), done })
    }

    pub fn update(&self, plan: Plan) {
        if let Some(tx) = &self.tx {
            let _ = tx.try_send((Instant::now(), plan));
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.tx.take();
        let _ = self.done.recv_timeout(Duration::from_secs(2));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn failed_mode_change_does_not_retry_and_unknown_readback_keeps_restore() {
        let mut rate = Override::default();
        let current = Cell::new(Some(144u32));
        let target = Some(|_| 60);
        assert_eq!(rate.update(|| current.get(), target, |_, _| false), "unavailable");
        assert_eq!(rate.update(|| current.get(), target, |_, _| panic!()), "unavailable");
        let mut rate = Override::default();
        assert_eq!(
            rate.update(
                || current.get(),
                target,
                |_, _| {
                    current.set(None);
                    true
                }
            ),
            "unavailable"
        );
        current.set(Some(60));
        rate.update(
            || current.get(),
            None::<fn(u32) -> u32>,
            |from, to| {
                assert_eq!((from, to), (60, 144));
                current.set(Some(to));
                true
            },
        );
        assert!(rate.owned.is_none());
        assert_eq!(current.get(), Some(144));
    }

    #[test]
    fn rapid_drain_never_arms_an_ineligible_display_plan() {
        for plan in [Plan::Waiting, Plan::Protected, Plan::Save(25)] {
            assert_eq!(plan.with_drain(true), plan);
        }
        assert_eq!(Plan::Save(10).with_drain(true), Plan::Save(20));
        assert_eq!(Plan::Save(10).with_drain(false), Plan::Save(10));
    }

    #[test]
    fn games_movies_missing_power_and_sleep_break_the_delay() {
        let mut policy = Policy::default();
        let now = Instant::now();
        for (sec, ac, protected, level, idle, expected) in [
            (0, Some(false), false, 45, false, Plan::Waiting),
            (5, Some(false), false, 45, false, Plan::Waiting),
            (10, Some(false), false, 45, false, Plan::Waiting),
            (15, Some(false), false, 45, false, Plan::Save(10)),
            (20, Some(false), false, 20, false, Plan::Save(20)),
            (25, Some(false), false, 20, true, Plan::Save(25)),
            (40, Some(false), false, 20, true, Plan::Waiting),
            (45, Some(false), true, 20, false, Plan::Protected),
            (50, Some(false), false, 20, false, Plan::Waiting),
            (55, None, false, 20, false, Plan::Waiting),
            (60, Some(true), false, 20, false, Plan::Waiting),
        ] {
            assert_eq!(policy.sample((ac, Some(level)), protected, idle, now + Duration::from_secs(sec)), expected);
        }
        assert_eq!(dim(32, 25, &[20, 30, 40]), 32);
        assert_eq!(dim(48, 25, &[20, 30, 40, 48]), 40);
    }

    #[test]
    fn never_overwrite_a_manual_change_or_compound_the_reduction() {
        let mut state = Override::default();
        let value = Cell::new(90u8);
        let mut apply = |step: Option<u8>| {
            state.update(
                || Some(value.get()),
                step.map(|n| move |base| base - n),
                |_, target| {
                    value.set(target);
                    true
                },
            )
        };
        assert_eq!(apply(Some(10)), "active");
        apply(Some(25));
        assert_eq!(value.get(), 65);
        apply(None);
        assert_eq!(value.get(), 90);
        apply(Some(10));
        value.set(70);
        assert_eq!(apply(None), "manual");
        assert_eq!(apply(Some(10)), "manual");
        assert_eq!(value.get(), 70);
    }
}
