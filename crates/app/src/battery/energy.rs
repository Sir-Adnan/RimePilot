//! Bounded, session-only analysis of the same Windows reports as Battery Care.
use super::Report;
use crate::BatteryPoint;
use std::time::{Duration, Instant};

const SLOTS: usize = 40;

pub(super) struct Meter {
    readings: [Option<(Instant, i32)>; SLOTS],
    plugged: Option<(Instant, Instant)>,
}

impl Default for Meter {
    fn default() -> Self {
        Self { readings: [None; SLOTS], plugged: None }
    }
}

impl Meter {
    pub(super) fn source(&mut self, now: Instant, ac: i32, charge: i32) -> bool {
        if ac != 1 || !(0..=100).contains(&charge) {
            self.plugged = None;
            return false;
        }
        let (start, last) = self.plugged.get_or_insert((now, now));
        if now.saturating_duration_since(*last) > Duration::from_secs(5) {
            *start = now;
        }
        *last = now;
        charge >= 80 && now.saturating_duration_since(*start) >= Duration::from_secs(2700)
    }

    pub(super) fn clear(&mut self) {
        self.readings.fill(None);
    }

    pub(super) fn record(&mut self, now: Instant, report: &Report) {
        // Manual refresh may replace a sample, but cannot create a trend.
        let at = match self.readings[0] {
            Some((at, _)) if now.saturating_duration_since(at) < Duration::from_secs(15) => at,
            _ => {
                self.readings.rotate_right(1);
                now
            }
        };
        self.readings[0] = Some((at, report.rate_mw().unwrap_or(i32::MIN)));
    }

    pub(super) fn plot(&self, now: Instant) -> (Vec<BatteryPoint>, i32) {
        let mut slots = vec![BatteryPoint { value: -1 }; SLOTS];
        let mut max = 1000;
        for &(at, mw) in self.readings.iter().flatten() {
            let age = now.saturating_duration_since(at).as_secs() / 15;
            if age >= SLOTS as u64 {
                break;
            }
            if mw != i32::MIN {
                slots[SLOTS - 1 - age as usize].value = mw.abs();
                max = max.max(mw.abs());
            }
        }
        (slots, max)
    }

    /// Median of the last three discharge reports. A gap or a change in
    /// direction breaks continuity, even when the charger flag stays put.
    pub(super) fn forecast(&self, now: Instant, report: &Report) -> (i32, bool) {
        let mut rates = [0; 7];
        let mut previous = now;
        let mut count = 0;
        for &(at, mw) in self.readings.iter().flatten().take(rates.len()) {
            if !(-1_000_000..0).contains(&mw) || previous.saturating_duration_since(at) > Duration::from_secs(25) {
                break;
            }
            rates[count] = -mw;
            count += 1;
            previous = at;
        }
        if count < 3 {
            return (-1, false);
        }
        rates[..3].sort_unstable();
        let draw = rates[1];
        let elevated = count == rates.len() && {
            rates[3..].sort_unstable();
            let baseline = (rates[4] + rates[5]) / 2;
            rates[0] >= baseline + 5000 && rates[0] * 2 >= baseline * 3
        };
        let Some(remaining) = report.remaining_mwh() else { return (-1, elevated) };
        if report.full_mwh().is_some_and(|full| remaining > full) || remaining == 0 {
            return (-1, elevated);
        }
        let minutes = (remaining * 60 + draw / 2) / draw;
        (if minutes <= 2880 { minutes.max(1) } else { -1 }, elevated)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample(rate: i32) -> Report {
        Report { full: Some(60000), remaining: Some(30000), rate: Some(rate), ..Default::default() }
    }
    #[test]
    fn manual_refresh_spikes_and_gaps_cannot_manufacture_estimates() {
        let t = Instant::now();
        let mut m = Meter::default();
        for s in [0, 1, 3, 15, 16, 30, 58] {
            let now = t + Duration::from_secs(s);
            let report = sample(if s == 16 { -90000 } else { -15000 });
            m.record(now, &report);
            assert_eq!(m.forecast(now, &report), (if s == 30 { 120 } else { -1 }, false));
        }
        let (points, scale) = m.plot(t + Duration::from_secs(60));
        assert_eq!((points[39].value, points[38].value, points[37].value, scale), (15000, -1, 15000, 90000));
        assert!(m.plot(t + Duration::from_secs(700)).0.iter().all(|v| v.value == -1));
    }
    #[test]
    fn only_sustained_increase_flags_higher_draw() {
        let t = Instant::now();
        let mut m = Meter::default();
        for i in 0..7 {
            let now = t + Duration::from_secs(i * 15);
            let r = sample(if i < 4 { -10000 } else { -18000 });
            m.record(now, &r);
            assert_eq!(m.forecast(now, &r).1, i == 6);
            if i == 6 {
                assert_eq!(m.forecast(now, &r).0, 100);
                assert_eq!(m.forecast(now, &Report { remaining: Some(80000), ..r }).0, -1);
            }
        }
        for rate in [0, 3500, i32::MIN] {
            let now = t + Duration::from_secs(105);
            m.record(now, &sample(rate));
            assert_eq!(m.forecast(now, &sample(rate)), (-1, false));
        }
    }
    #[test]
    fn desk_hint_requires_continuous_observation() {
        let t = Instant::now();
        let mut m = Meter::default();
        for sec in (0..=2700).step_by(2) {
            assert_eq!(m.source(t + Duration::from_secs(sec), 1, 82), sec == 2700);
        }
        assert!(!m.source(t + Duration::from_secs(2701), 1, 75));
        assert!(!m.source(t + Duration::from_secs(2800), 1, 82));
        assert!(!m.source(t + Duration::from_secs(2801), 0, 90));
    }
}
