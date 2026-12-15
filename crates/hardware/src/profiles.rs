//! Pure session policy shared by read-only previews and verified control.
//! Callers supply the controller power gate and complete vendor sensor pairs.
use std::time::{Duration, Instant};
mod reserve;

/// Only affects how much continuous evidence adaptive AC decisions need.
/// The user cannot supply thresholds, temperatures, fan speeds or limits here.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Priority {
    #[default]
    Normal = 0,
    Efficiency = 1,
    Response = 2,
}

impl Priority {
    #[must_use]
    pub fn parse(n: u64) -> Option<Self> {
        match n {
            0 => Some(Self::Normal),
            1 => Some(Self::Efficiency),
            2 => Some(Self::Response),
            _ => None,
        }
    }

    #[must_use]
    pub fn windows(self) -> (u64, u64) {
        match self {
            Self::Normal => (10, 90),
            Self::Efficiency => (20, 45),
            Self::Response => (6, 150),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Target {
    Adaptive,
    Standby,
    Balanced,
    Eco,
}

impl Target {
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "adaptive" => Some(Self::Adaptive),
            "standby" => Some(Self::Standby),
            "balanced" => Some(Self::Balanced),
            "eco" => Some(Self::Eco),
            _ => None,
        }
    }

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Adaptive => "adaptive",
            Self::Standby => "standby",
            Self::Balanced => "balanced",
            Self::Eco => "eco",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Decision {
    Reserve,
    Workload,
    Light,
    Standby,
    Game,
    Economy,
    Power,
    Reconnecting,
    Thermal,
}

impl Decision {
    #[must_use]
    pub fn parse(reason: &str) -> Option<Self> {
        use Decision::{Economy, Game, Light, Power, Reconnecting, Reserve, Standby, Thermal, Workload};
        [Reserve, Workload, Light, Standby, Game, Economy, Power, Reconnecting, Thermal]
            .into_iter()
            .find(|d| d.reason() == reason)
    }

    #[must_use]
    pub fn reason(self) -> &'static str {
        match self {
            Self::Reserve => "reserve",
            Self::Workload => "workload",
            Self::Light => "light",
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
            Self::Game | Self::Workload => Some("balanced"),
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
    priority: Priority,
    reserve: reserve::Reserve,
    demand: Demand,
    power_blocked: bool,
    good_since: Option<Instant>,
    hot: bool,
    consecutive: u8,
    last: Option<Instant>,
}

/// Only aggregate percentages are accepted by the controller. Visual activity
/// labels, process identities and memory totals never drive hardware changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Graphics {
    pub busy: u8,
    pub render: u8,
    pub video: bool,
}

impl Graphics {
    #[must_use]
    pub fn parse(value: &serde_json::Value) -> Option<Self> {
        let [busy, render, video] = value.as_array()?.as_slice() else { return None };
        let busy = u8::try_from(busy.as_u64()?).ok()?;
        let render = u8::try_from(render.as_u64()?).ok()?;
        let video = video.as_bool()?;
        (render <= busy && busy <= 100).then_some(Self { busy, render, video })
    }
}

/// Only continuous evidence can temporarily replace the user's AC profile.
/// Memory pressure alone neither raises power nor indicates a game.
#[derive(Default, Clone, Copy)]
struct Demand {
    current: Option<Decision>,
    pending: Option<(Decision, Instant)>,
    last: Option<Instant>,
}

impl Demand {
    fn update(
        &mut self,
        priority: Priority,
        cpu: i32,
        ram: i32,
        pair: Option<[u16; 2]>,
        gpu: Option<Graphics>,
        now: Instant,
    ) {
        if let Some(last) = self.last {
            let gap = now.saturating_duration_since(last);
            if gap < Duration::from_secs(1) {
                return;
            }
            if gap > Duration::from_secs(5) {
                self.pending = None;
            }
        }
        self.last = Some(now);
        let Some([cpu_temp, gpu_temp]) = pair.filter(|p| p.iter().all(|t| crate::protocol::VALID_TEMP_C.contains(t)))
        else {
            self.pending = None;
            return;
        };
        if !(0..=100).contains(&cpu) || !(0..=100).contains(&ram) {
            self.pending = None;
            return;
        }
        let peak = cpu_temp.max(gpu_temp);
        // A hot GPU is a guard, not a measurement of GPU utilization.
        let graphics_work = gpu.is_some_and(|g| g.render >= 60);
        let quiet = gpu.is_some_and(|g| g.busy <= 15 && !g.video);
        let active = gpu.is_some_and(|g| g.busy >= 30 || g.video);
        let (work, light) = priority.windows();
        let (next, seconds) = if peak < 80 && (graphics_work || cpu >= 65 || (cpu >= 45 && ram >= 85)) {
            (Decision::Workload, work)
        } else if cpu <= 10 && ram < 85 && peak <= 58 && quiet {
            (Decision::Light, light)
        } else if (self.current == Some(Decision::Workload) && !active && cpu <= 35 && peak <= 68)
            || (self.current == Some(Decision::Light) && peak < 80 && (cpu >= 25 || active || gpu.is_none()))
        {
            (Decision::Standby, 20)
        } else {
            self.pending = None;
            return;
        };
        if self.current == Some(next) {
            self.pending = None;
        } else if let Some((_, start)) = self.pending.filter(|(candidate, _)| *candidate == next) {
            if now.saturating_duration_since(start) >= Duration::from_secs(seconds) {
                self.current = (next != Decision::Standby).then_some(next);
                self.pending = None;
            }
        } else {
            self.pending = Some((next, now));
        }
    }
}

impl Policy {
    pub fn set_priority(&mut self, priority: Priority) {
        if self.priority != priority {
            self.demand.pending = None;
            self.priority = priority;
        }
    }

    #[must_use]
    pub fn priority(&self) -> Priority {
        self.priority
    }

    /// Only use the established AC gate and the local Windows charge sample.
    pub fn observe_power(&mut self, allowed: bool, percent: Option<u8>, adaptive: bool, now: Instant) {
        self.power(allowed, now);
        if !adaptive || self.power_blocked {
            self.reserve = reserve::Reserve::default();
        } else if self.reserve.update(percent, now) {
            self.demand = Demand::default();
        }
    }

    /// Enter immediately. A bouncing adapter cannot reopen the gate on one AC sample.
    pub fn power(&mut self, allowed: bool, now: Instant) {
        if !allowed {
            self.reset_load();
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
        self.reset_load();
        self.good_since = None;
        self.consecutive = 0;
        self.last = None;
    }

    pub fn reset_load(&mut self) {
        self.demand = Demand::default();
        self.reserve = reserve::Reserve::default();
    }

    pub fn workload(&mut self, cpu: i32, ram: i32, pair: Option<[u16; 2]>, gpu: Option<Graphics>, now: Instant) {
        if !self.power_blocked && !self.hot && !self.reserve.active() {
            self.demand.update(self.priority, cpu, ram, pair, gpu, now);
        } else {
            self.demand.pending = None;
        }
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
            Target::Balanced | Target::Adaptive if self.hot => Decision::Thermal,
            _ if self.power_blocked && self.good_since.is_some() => Decision::Reconnecting,
            _ if self.power_blocked => Decision::Power,
            Target::Balanced => Decision::Game,
            Target::Standby => Decision::Standby,
            Target::Adaptive if self.reserve.active() => Decision::Reserve,
            Target::Adaptive => self.demand.current.unwrap_or(Decision::Standby),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn priority_only_adjusts_evidence_windows_on_ac() {
        for p in [Priority::Normal, Priority::Efficiency, Priority::Response] {
            let (work, light) = p.windows();
            for (seconds, cpu, expected) in [(work, 75, Decision::Workload), (light, 6, Decision::Light)] {
                let mut policy = Policy::default();
                policy.set_priority(p);
                let start = Instant::now();
                for t in 0..=seconds {
                    policy.workload(cpu, 48, Some([55, 54]), QUIET, start + Duration::from_secs(t));
                    assert_eq!(
                        policy.decision(Target::Adaptive),
                        if t == seconds { expected } else { Decision::Standby }
                    );
                }
                assert_eq!(policy.decision(Target::Balanced), Decision::Game);
                policy.power(false, start + Duration::from_secs(seconds));
                assert_eq!(policy.decision(Target::Adaptive), Decision::Power);
                for t in 1..=3 {
                    policy.temperatures(85, Some([55, 87]), start + Duration::from_secs(seconds + t));
                }
                assert_eq!(policy.decision(Target::Adaptive), Decision::Thermal);
            }
        }
    }

    const QUIET: Option<Graphics> = Some(Graphics { busy: 5, render: 3, video: false });
    #[test]
    fn extended_trace_preserves_power_and_thermal_priority_through_interruptions() {
        // Two-second controller ticks. Alternate CPU-only and GPU-only heat,
        // interrupt cooling, then bounce AC before resuming sustained demand.
        for priority in [Priority::Normal, Priority::Efficiency, Priority::Response] {
            let mut p = Policy::default();
            p.set_priority(priority);
            let start = Instant::now();
            for tick in 0..50_000 {
                let now = start + Duration::from_secs(tick * 2);
                let step = tick % 50;
                let pair = match step {
                    0..=2 if tick % 100 < 50 => Some([89, 55]),
                    0..=2 => Some([55, 89]),
                    7 => None,
                    _ => Some([63, 62]),
                };
                if step == 10 {
                    p.interrupt();
                }
                let ac = !matches!(step, 6 | 20 | 22);
                p.observe_power(ac, Some(85), true, now);
                p.temperatures(85, pair, now);
                p.workload(75, 61, pair, QUIET, now);
                let adaptive = p.decision(Target::Adaptive);
                let game = p.decision(Target::Balanced);
                assert_eq!(p.decision(Target::Eco), Decision::Economy);
                match step {
                    2..=18 => assert_eq!((adaptive, game), (Decision::Thermal, Decision::Thermal)),
                    20 | 22 => assert_eq!((adaptive, game), (Decision::Power, Decision::Power)),
                    // AC first returns on tick 23. At this two-second pace,
                    // tick 26 is the first sample after five continuous seconds.
                    21 | 23..=25 => assert_eq!((adaptive, game), (Decision::Reconnecting, Decision::Reconnecting)),
                    26.. => {
                        let expected = if (step - 26) * 2 >= priority.windows().0 {
                            Decision::Workload
                        } else {
                            Decision::Standby
                        };
                        assert_eq!((adaptive, game), (expected, Decision::Game));
                    }
                    _ => assert_eq!(game, Decision::Game),
                }
            }
        }
    }
    #[test]
    fn graphics_load_needs_sustained_demand_and_quiet_requires_evidence() {
        let start = Instant::now();
        for (gpu, expected) in [
            (None, Decision::Standby),
            (Some(Graphics { busy: 4, render: 0, video: true }), Decision::Standby),
            (Some(Graphics { busy: 90, render: 10, video: false }), Decision::Standby),
            (Some(Graphics { busy: 75, render: 73, video: false }), Decision::Workload),
            (QUIET, Decision::Light),
        ] {
            let mut policy = Policy::default();
            for t in (0..=96).step_by(2) {
                policy.workload(7, 42, Some([50, 48]), gpu, start + Duration::from_secs(t));
                if t < 10 {
                    assert_eq!(policy.decision(Target::Adaptive), Decision::Standby);
                }
            }
            assert_eq!(policy.decision(Target::Adaptive), expected);
            policy.power(false, start + Duration::from_secs(98));
            assert_eq!(policy.decision(Target::Adaptive), Decision::Power);
        }
    }
    #[test]
    fn demand_needs_continuous_load_and_usable_telemetry() {
        let mut p = Policy::default();
        let start = Instant::now();
        for t in (0..=100).step_by(2) {
            let pair = if t == 92 { None } else { Some([55, 50]) };
            p.workload(if t < 84 { 6 } else { 52 }, 93, pair, QUIET, start + Duration::from_secs(t));
            assert_eq!(p.decision(Target::Adaptive), Decision::Standby);
        }
        for t in (102..=104).step_by(2) {
            p.workload(52, 93, Some([55, 50]), QUIET, start + Duration::from_secs(t));
        }
        assert_eq!(p.decision(Target::Adaptive), Decision::Workload);
        p.interrupt();
        assert_eq!(p.decision(Target::Adaptive), Decision::Standby);
        for t in (106..=196).step_by(2) {
            p.workload(8, 40, Some([56, 50]), QUIET, start + Duration::from_secs(t));
        }
        assert_eq!(p.decision(Target::Adaptive), Decision::Light);
        for t in (198..=220).step_by(2) {
            p.workload(88, 88, Some([55, 81]), QUIET, start + Duration::from_secs(t));
        }
        assert_eq!(p.decision(Target::Adaptive), Decision::Light);
        p.power(false, start + Duration::from_secs(222));
        assert_eq!(p.decision(Target::Adaptive), Decision::Power);
        assert_eq!(p.decision(Target::Eco), Decision::Economy);
    }
    #[test]
    fn demand_holds_across_short_dips_but_never_counts_a_gap_as_work() {
        let mut p = Policy::default();
        let start = Instant::now();
        let mut at = |t, cpu| {
            p.workload(cpu, 40, Some([62, 60]), QUIET, start + Duration::from_secs(t));
            p.decision(Target::Adaptive)
        };
        for t in [0, 2, 4, 12, 14, 16, 18, 20] {
            assert_eq!(at(t, 72), Decision::Standby);
        }
        assert_eq!(at(22, 72), Decision::Workload);
        for t in (24..44).step_by(2) {
            assert_eq!(at(t, 30), Decision::Workload);
        }
        assert_eq!(at(44, 30), Decision::Standby);
    }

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
