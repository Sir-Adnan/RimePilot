//! A falling battery on eligible AC can indicate demand beyond the adapter.
//! This is a temporary Adaptive power decision, never a firmware charge limit.
use std::time::{Duration, Instant};

#[derive(Default, Clone, Copy)]
pub(super) struct Reserve {
    peak: Option<(u8, Instant)>,
    pending: Option<Instant>,
    low: Option<(u8, Instant)>,
    last: Option<Instant>,
}

impl Reserve {
    pub(super) fn active(&self) -> bool {
        self.low.is_some()
    }

    /// Report a transition so old load evidence cannot immediately undo Eco.
    pub(super) fn update(&mut self, percent: Option<u8>, now: Instant) -> bool {
        let gap = self.last.is_none_or(|last| now.saturating_duration_since(last) > Duration::from_secs(5));
        self.last = Some(now);
        if gap || percent.is_none_or(|v| v > 100) {
            self.peak = None;
            self.pending = None;
            if let Some((_, since)) = self.low.as_mut() {
                *since = now;
            }
        }
        let Some(level) = percent.filter(|&v| v <= 100) else { return false };
        if let Some((low, since)) = self.low {
            if level < low {
                self.low = Some((level, now));
            } else if level >= low + 2 || now.saturating_duration_since(since) >= Duration::from_secs(300) {
                self.low = None;
                self.peak = Some((level, now));
                return true;
            }
            return false;
        }
        let (high, at) = *self.peak.get_or_insert((level, now));
        if level >= high || now.saturating_duration_since(at) > Duration::from_secs(600) {
            self.peak = Some((level, now));
            self.pending = None;
        } else if level >= 80 || high - level < 3 {
            self.pending = None;
        } else if now.saturating_duration_since(*self.pending.get_or_insert(now)) >= Duration::from_secs(30) {
            self.low = Some((level, now));
            self.pending = None;
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Decision, Policy, Target};
    use super::*;

    #[test]
    fn brief_dips_missing_samples_and_high_charge_do_not_limit_power() {
        for (high, low, missing) in [(88, 84, false), (60, 58, false), (60, 55, true)] {
            let mut r = Reserve::default();
            let now = Instant::now();
            for t in 0..=50 {
                let v = if t < 2 { high } else { low };
                assert!(!r.update((!missing || t != 25).then_some(v), now + Duration::from_secs(t)));
            }
            assert!(!r.active());
        }
    }

    #[test]
    fn recovery_requires_real_time_and_resets_on_a_new_low() {
        let mut r = Reserve::default();
        let now = Instant::now();
        for t in 0..=360 {
            let value = match t {
                0 => 65,
                1..=59 => 62,
                _ => 61,
            };
            assert_eq!(r.update(Some(value), now + Duration::from_secs(t)), matches!(t, 31 | 360));
            assert_eq!(r.active(), (31..360).contains(&t));
        }
    }

    #[test]
    fn reserve_only_affects_adaptive_and_yields_to_heat_and_power() {
        let now = Instant::now();
        let mut policy = Policy::default();
        for t in 0..=32 {
            policy.observe_power(true, Some(if t == 0 { 70 } else { 67 }), true, now + Duration::from_secs(t));
        }
        assert_eq!(policy.decision(Target::Adaptive), Decision::Reserve);
        assert_eq!(policy.decision(Target::Balanced), Decision::Game);
        let mut recovered = policy;
        recovered.observe_power(true, Some(69), true, now + Duration::from_secs(33));
        assert_eq!(recovered.decision(Target::Adaptive), Decision::Standby);
        for t in 33..36 {
            policy.temperatures(85, Some([85, 45]), now + Duration::from_secs(t));
        }
        assert_eq!(policy.decision(Target::Adaptive), Decision::Thermal);
        policy.clear_heat();
        policy.observe_power(false, Some(66), true, now + Duration::from_secs(36));
        assert_eq!(policy.decision(Target::Adaptive), Decision::Power);
    }
}
