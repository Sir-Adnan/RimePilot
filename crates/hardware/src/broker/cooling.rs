//! Bounded cooling after a matched game and low-frequency tachometer checks.
use crate::controller::{Backend, Controller};
use crate::protocol::Sensor;
use rimepilot_core::cooling::Tachometer;
use std::time::{Duration, Instant};

#[derive(Clone, Copy)]
pub(super) struct Cooldown {
    until: Instant,
    last: Option<Instant>,
    cool: u8,
}

impl Cooldown {
    pub(super) fn begin<B: Backend>(ctl: &Controller<B>, now: Instant) -> Option<Self> {
        let hot = ctl.sample.pair.is_some_and(|pair| pair.into_iter().any(|t| t >= 70))
            || ctl.tracks.iter().any(|track| track.temp().is_some_and(|t| t >= 70.));
        (hot && !ctl.curve_fell_back_to_auto && ctl.active_curve().is_some()).then_some(Self {
            until: now + Duration::from_secs(30),
            last: None,
            cool: 0,
        })
    }

    pub(super) fn finished(&mut self, now: Instant, pair: Option<[u16; 2]>) -> bool {
        if now >= self.until {
            return true;
        }
        if let Some(last) = self.last {
            let gap = now.saturating_duration_since(last);
            if gap < Duration::from_secs(1) {
                return false;
            }
            if gap > Duration::from_secs(5) {
                self.cool = 0;
            }
        }
        self.last = Some(now);
        self.cool = if pair.is_some_and(|[cpu, gpu]| cpu.max(gpu) <= 65) { self.cool + 1 } else { 0 };
        self.cool >= 3
    }
}

#[derive(Default)]
pub(super) struct FanChecks([Tachometer; 3]);

impl FanChecks {
    pub(super) fn stalled<B: Backend>(&mut self, ctl: &Controller<B>, now: Instant) -> bool {
        if !ctl.independent_cooling || ctl.active_curve().is_none() || ctl.curve_fell_back_to_auto {
            *self = Self::default();
            return false;
        }
        let [cpu, gpu] = ctl.tracks.map(|track| track.pct());
        let fans = [(Sensor::CpuFan, cpu), (Sensor::GpuFan, gpu), (Sensor::Fan3, gpu)];
        self.0.iter_mut().zip(fans).any(|(check, (sensor, duty))| check.stalled(now, duty, || ctl.rpm(sensor)))
    }
}
