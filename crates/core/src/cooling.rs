//! Small, allocation-free, per-sensor state machines. No I/O or wall clock.
use std::time::{Duration, Instant};

#[derive(Default, Clone, Copy, Debug, Eq, PartialEq)]
pub enum Response {
    #[default]
    Normal,
    Rising,
    Sustained,
    Holding,
}

#[derive(Default, Clone, Copy)]
pub struct Trend {
    last: Option<(Instant, u16)>,
    slope: f32,
    prior_slope: f32,
    hot: u8,
    hold: u8,
    pub response: Response,
}

impl Trend {
    /// Project at most two seconds ahead, using the lower of two positive
    /// slopes for fast rises or three for gradual warming. Never substitute
    /// the forecast for actual measurements in a power or thermal guard.
    pub fn observe(&mut self, now: Instant, temp: u16) -> Option<f32> {
        let mut rate = 0.;
        let mut small_dip = false;
        if let Some((at, previous)) = self.last {
            let dt = now.saturating_duration_since(at);
            if dt < Duration::from_secs(1) {
                return None;
            }
            if dt > Duration::from_secs(5) {
                *self = Self::default();
            } else {
                // A short dip near a steep section of the fan curve can cause
                // repeated down/up commands. Confirm a fall before easing off.
                small_dip = temp >= 70 && self.slope >= 0. && (1..=3).contains(&previous.saturating_sub(temp));
                rate = (f32::from(temp) - f32::from(previous)) / dt.as_secs_f32();
            }
        }
        self.last = Some((now, temp));
        let sustained_rate = rate.min(self.slope);
        let gradual = sustained_rate.min(self.prior_slope);
        let steepest = rate.max(self.slope).max(self.prior_slope);
        self.prior_slope = self.slope;
        self.slope = rate;
        self.hot = if temp >= 80 { self.hot.saturating_add(1) } else { 0 };
        let forecast = if temp >= 60 && sustained_rate >= 1.0 {
            sustained_rate
        } else if temp >= 68 && gradual >= 0.45 && steepest <= 2. * gradual {
            gradual
        } else {
            0.
        };
        if forecast > 0. {
            self.response = Response::Rising;
            self.hold = 2;
            return Some(f32::from(temp) + (2. * forecast).min(4.));
        }
        if small_dip {
            self.hold = self.hold.saturating_sub(1);
            self.response = Response::Holding;
            return (self.hot >= 3).then_some(f32::from(temp));
        }
        if self.hot >= 3 {
            self.response = Response::Sustained;
            self.hold = 2;
            return Some(f32::from(temp));
        }
        self.response = if self.hold > 0 {
            self.hold -= 1;
            Response::Holding
        } else {
            Response::Normal
        };
        None
    }
}

#[derive(Default, Clone, Copy)]
pub struct Tachometer {
    last: Option<Instant>,
    zeros: u8,
}

impl Tachometer {
    /// Sample only after spin-up, then at most every four seconds. Unsupported
    /// and implausible readings never count as evidence of zero rotation.
    pub fn stalled(&mut self, now: Instant, duty: u8, read: impl FnOnce() -> Option<u16>) -> bool {
        if duty < 35 {
            *self = Self::default();
            return false;
        }
        let dt = now.saturating_duration_since(*self.last.get_or_insert(now));
        if dt < Duration::from_secs(4) {
            return false;
        }
        self.last = Some(now);
        if dt > Duration::from_secs(8) {
            self.zeros = 0;
            return false;
        }
        self.zeros = if read() == Some(0) { self.zeros.saturating_add(1) } else { 0 };
        self.zeros >= 3
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forecast_needs_a_timed_rise_and_expires_after_two_frames() {
        let at = Instant::now();
        let mut t = Trend::default();
        for (sec, temp, expected) in [
            (0, 45, None),
            (2, 72, None),
            (4, 48, None),
            (6, 60, None),
            (8, 73, Some(77.)),
            (10, 70, None),
            (12, 69, None),
            (14, 68, None),
        ] {
            assert_eq!(t.observe(at + Duration::from_secs(sec), temp), expected);
            if sec == 10 || sec == 12 {
                assert_eq!(t.response, Response::Holding);
            }
        }
        assert_eq!(t.response, Response::Normal);
    }

    #[test]
    fn slow_rise_gaps_and_duplicates_are_not_a_forecast() {
        let at = Instant::now();
        let mut t = Trend::default();
        for (sec, temp) in [(0, 55), (2, 59), (5, 61), (7, 70), (7, 75), (14, 80), (16, 81)] {
            assert_eq!(t.observe(at + Duration::from_secs(sec), temp), None);
        }
        assert_eq!(t.observe(at + Duration::from_secs(18), 81), Some(81.));
        assert_eq!(t.response, Response::Sustained);
    }

    #[test]
    fn gradual_warming_needs_three_continuous_increases() {
        let at = Instant::now();
        let mut t = Trend::default();
        for (sec, temp) in [(0, 65), (2, 66), (4, 67), (6, 67), (8, 68), (10, 69)] {
            assert_eq!(t.observe(at + Duration::from_secs(sec), temp), None);
        }
        assert_eq!(t.observe(at + Duration::from_secs(12), 70), Some(71.));
        assert_eq!(t.response, Response::Rising);
        assert_eq!(t.observe(at + Duration::from_secs(20), 75), None);
        assert_eq!(t.response, Response::Normal);
    }

    #[test]
    fn brief_dips_prevent_chatter_without_delaying_a_hotter_request() {
        use crate::fan_curve::{FanCurve, FanResponse, FanTrack};
        let eco = FanCurve::eco_default();
        let balanced = FanCurve::balanced_default();
        let mut track = FanTrack::default();
        let mut trend = Trend::default();
        let at = Instant::now();
        let mut step = |sec, temp| {
            let floor = trend.observe(at + Duration::from_secs(sec), temp);
            track.control(
                FanResponse::independent(&eco, &balanced),
                f32::from(temp),
                false,
                floor,
                trend.response == Response::Holding,
            )
        };
        for (i, t) in [88, 88, 88, 86, 88, 86, 88, 86].into_iter().enumerate() {
            assert_eq!(step(i as u64 * 2, t), 74);
        }
        assert!(step(16, 84) < 74);
        assert_eq!(step(18, 90), 100);
    }

    #[test]
    fn zero_rpm_requires_continuous_demand_and_three_fresh_confirmations() {
        let mut t = Tachometer::default();
        let at = Instant::now();
        let mut check = |sec, duty, rpm| t.stalled(at + Duration::from_secs(sec), duty, || rpm);
        for (sec, rpm) in [(0, Some(0)), (4, Some(0)), (8, None), (12, Some(0)), (16, Some(800)), (20, Some(0))] {
            assert!(!check(sec, 45, rpm));
        }
        assert!(!check(24, 10, Some(0)));
        for sec in [26, 30, 34, 46, 50, 54] {
            assert!(!check(sec, 50, Some(0)));
        }
        assert!(check(58, 50, Some(0)));
    }
}
