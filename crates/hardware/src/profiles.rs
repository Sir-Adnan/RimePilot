//! Pure session policy shared by read-only previews and verified control.
//! Callers supply the controller power gate and complete vendor sensor pairs.
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Target {
    Standby,
    Balanced,
    Eco,
}

impl Target {
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "standby" => Some(Self::Standby),
            "balanced" => Some(Self::Balanced),
            "eco" => Some(Self::Eco),
            _ => None,
        }
    }

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Standby => "standby",
            Self::Balanced => "balanced",
            Self::Eco => "eco",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Decision {
    Standby,
    Game,
    Economy,
    Power,
    Reconnecting,
    Thermal,
}

impl Decision {
    #[must_use]
    pub fn reason(self) -> &'static str {
        match self {
            Self::Standby => "standby",
            Self::Game => "balanced",
            Self::Economy => "eco",
            Self::Power => "power",
            Self::Reconnecting => "reconnecting",
            Self::Thermal => "thermal",
        }
    }

    #[must_use]
    pub fn mode(self) -> Option<&'static str> {
        match self {
            Self::Standby => None,
            Self::Game => Some("balanced"),
            _ => Some("eco"),
        }
    }
}

#[must_use]
pub fn valid_threshold(value: u8) -> bool {
    matches!(value, 0 | 85 | 90)
}

#[derive(Default, Clone, Copy)]
pub struct Policy {
    power_blocked: bool,
    good_since: Option<Instant>,
    hot: bool,
    consecutive: u8,
    last: Option<Instant>,
}

impl Policy {
    /// Enter immediately. A bouncing adapter cannot reopen the gate on one AC sample.
    pub fn power(&mut self, allowed: bool, now: Instant) {
        if !allowed {
            self.power_blocked = true;
            self.good_since = None;
        } else if self.power_blocked
            && now.duration_since(*self.good_since.get_or_insert(now)) >= Duration::from_secs(5)
        {
            self.power_blocked = false;
            self.good_since = None;
        }
    }

    /// Keep a latched guard across sleep and sensor loss. Never count the gap as cooling.
    pub fn interrupt(&mut self) {
        self.good_since = None;
        self.consecutive = 0;
        self.last = None;
    }

    pub fn temperatures(&mut self, limit: u8, pair: Option<[u16; 2]>, now: Instant) {
        if limit == 0 {
            self.clear_heat();
            return;
        }
        let Some([cpu, gpu]) = pair.filter(|pair| pair.iter().all(|v| crate::protocol::VALID_TEMP_C.contains(v)))
        else {
            self.last = None;
            self.consecutive = 0;
            return;
        };
        if let Some(last) = self.last {
            let age = now.duration_since(last);
            if age < Duration::from_secs(1) {
                return;
            }
            if age > Duration::from_secs(5) {
                self.consecutive = 0;
            }
        }
        self.last = Some(now);
        let peak = cpu.max(gpu);
        let limit = u16::from(limit);
        let qualifying = if self.hot { peak + 8 <= limit } else { peak >= limit };
        self.consecutive = if qualifying { self.consecutive + 1 } else { 0 };
        if self.consecutive >= if self.hot { 10 } else { 3 } {
            self.hot = !self.hot;
            self.consecutive = 0;
        }
    }

    pub fn clear_heat(&mut self) {
        self.hot = false;
        self.consecutive = 0;
        self.last = None;
    }

    #[must_use]
    pub fn decision(&self, target: Target) -> Decision {
        match target {
            Target::Eco => Decision::Economy,
            Target::Balanced if self.hot => Decision::Thermal,
            _ if self.power_blocked && self.good_since.is_some() => Decision::Reconnecting,
            _ if self.power_blocked => Decision::Power,
            Target::Balanced => Decision::Game,
            Target::Standby => Decision::Standby,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn short_heat_spikes_gaps_and_missing_sensors_do_not_switch_modes() {
        let mut p = Policy::default();
        let start = Instant::now();
        let mut at = |s, pair| {
            p.temperatures(90, pair, start + Duration::from_secs(s));
            p.decision(Target::Balanced)
        };
        for s in [0, 2, 10, 12] {
            assert_eq!(at(s, Some([90, 70])), Decision::Game);
        }
        assert_eq!(at(14, Some([91, 0])), Decision::Game);
        for s in [16, 18, 18] {
            assert_eq!(at(s, Some([70, 91])), Decision::Game);
        }
        assert_eq!(at(20, Some([70, 91])), Decision::Thermal);
        for s in 11..21 {
            assert_eq!(at(s * 2, Some([83, 80])), Decision::Thermal);
        }
        for s in 21..30 {
            assert_eq!(at(s * 2, Some([82, 80])), Decision::Thermal);
        }
        assert_eq!(at(60, None), Decision::Thermal);
        for s in 31..40 {
            assert_eq!(at(s * 2, Some([82, 80])), Decision::Thermal);
        }
        assert_eq!(at(80, Some([82, 80])), Decision::Game);
    }

    #[test]
    fn power_rebounds_need_five_uninterrupted_seconds() {
        let start = Instant::now();
        let mut p = Policy::default();
        for (s, allowed, expected) in [
            (0, true, Decision::Standby),
            (1, false, Decision::Power),
            (2, true, Decision::Reconnecting),
            (6, false, Decision::Power),
            (7, true, Decision::Reconnecting),
            (11, true, Decision::Reconnecting),
            (12, true, Decision::Standby),
        ] {
            p.power(allowed, start + Duration::from_secs(s));
            assert_eq!(p.decision(Target::Standby), expected);
            assert_eq!(p.decision(Target::Eco), Decision::Economy);
        }
    }
}
