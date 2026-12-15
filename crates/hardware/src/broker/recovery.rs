//! Session ownership for the verified PT515-51. The persistent value contains
//! only cleanup obligations. It cannot describe arbitrary firmware operations.
use crate::{
    controller::{Backend, Controller},
    settings::Settings,
    system,
};
use std::io;

pub(super) const FANS: u32 = 1;
pub(super) const ECO: u32 = 2;
pub(super) const TURBO: u32 = 4;
pub(super) const EVENTS: u32 = 8;
const ALL: u32 = FANS | ECO | TURBO | EVENTS;

pub(super) fn profile(s: &Settings) -> u32 {
    if s.turbo {
        FANS | TURBO
    } else if s.eco {
        FANS | ECO
    } else if s.balanced {
        FANS
    } else {
        0
    }
}

pub(super) struct Recovery {
    pending: u32,
    store: Box<dyn FnMut(u32) -> io::Result<()>>,
}

impl Recovery {
    pub fn load() -> io::Result<Self> {
        Self::new(system::load_recovery()?, system::save_recovery)
    }

    pub fn new(pending: u32, store: impl FnMut(u32) -> io::Result<()> + 'static) -> io::Result<Self> {
        if pending & !ALL != 0 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(Self { pending, store: Box::new(store) })
    }

    pub fn owns(&self, flags: u32) -> bool {
        self.pending & flags != 0
    }

    pub fn pending(&self) -> u32 {
        self.pending
    }

    pub fn interrupted(&self) -> bool {
        self.pending != 0
    }

    fn replace(&mut self, next: u32) -> io::Result<()> {
        if self.pending != next {
            (self.store)(next)?;
            self.pending = next;
        }
        Ok(())
    }

    /// Keep the previous obligations until the transition has completed.
    pub fn arm(&mut self, flags: u32) -> io::Result<()> {
        self.replace(self.pending | flags)
    }

    pub fn disarm(&mut self, flags: u32) -> io::Result<()> {
        self.replace(self.pending & !flags)
    }

    pub fn committed(&mut self, settings: &Settings) -> io::Result<()> {
        self.replace((self.pending & EVENTS) | profile(settings))
    }

    /// Disarm successful steps independently. A later attempt repeats only
    /// outstanding work. Never serialize the recovery targets as user settings.
    pub fn release<B: Backend>(&mut self, ctl: &mut Controller<B>) -> bool {
        for _ in 0..2 {
            let mut left = self.pending;
            if self.owns(TURBO) && ctl.recover_turbo() {
                left &= !TURBO;
            }
            if self.owns(FANS) && ctl.recover_fans() {
                left &= !FANS;
            }
            if self.owns(EVENTS) && ctl.set_turbo_events(false).is_ok() {
                left &= !EVENTS;
            }
            if self.owns(ECO) && matches!(ctl.limiter.set_eco(false, ctl.settings.eco_gpu_mhz), Ok(None)) {
                left &= !ECO;
            }
            if self.replace(left).is_err() {
                return false;
            }
            if left == 0 {
                return true;
            }
        }
        false
    }
}
