//! Short-lived firmware timeout. The normal settings and RGB payload stay intact.
use crate::controller::{Backend, Controller};
use std::time::{Duration, Instant};

#[derive(Default)]
pub(super) struct IdleLight {
    owned: Option<(u8, Instant)>,
    paused: bool,
    failed: bool,
    unchanged: bool,
}

impl IdleLight {
    pub fn status(&self) -> &'static str {
        if self.failed {
            "unavailable"
        } else if self.paused {
            "manual"
        } else if self.owned.is_some() {
            "active"
        } else if self.unchanged {
            "unchanged"
        } else {
            "waiting"
        }
    }

    pub fn expired(&self, now: Instant) -> bool {
        self.owned.is_some_and(|(_, at)| now.saturating_duration_since(at) > Duration::from_secs(12))
    }

    pub fn pause<B: Backend>(&mut self, ctl: &Controller<B>) {
        self.release(ctl);
        self.paused = true;
    }

    pub fn release<B: Backend>(&mut self, ctl: &Controller<B>) {
        self.unchanged = false;
        if let Some((old, _)) = self.owned.take() {
            match ctl.temporary_timeout(30, old) {
                Ok(true) => {}
                Ok(false) => self.paused = true,
                Err(_) => self.failed = true,
            }
        }
    }

    pub fn renew<B: Backend>(&mut self, ctl: &Controller<B>, now: Instant) {
        if self.failed || self.paused || self.unchanged {
            return;
        }
        if let Some((_, last)) = self.owned.as_mut() {
            *last = now;
            return;
        }
        let Ok((_, old)) = ctl.current_timeout() else {
            self.failed = true;
            return;
        };
        if old == 30 {
            self.unchanged = true;
            return;
        }
        match ctl.temporary_timeout(old, 30) {
            Ok(true) => self.owned = Some((old, now)),
            Ok(false) => self.paused = true,
            Err(_) => {
                // Readback may have failed after the write. Only undo our exact value.
                self.failed = true;
                let _ = ctl.temporary_timeout(30, old);
            }
        }
    }
}
