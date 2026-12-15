//! Time-weighted summaries from existing activity samples. No process log or extra poll.
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Report {
    pub seconds: u32,
    pub light: u8,
    pub heavy: u8,
    pub light_seconds: u32,
    pub heavy_seconds: u32,
    pub drain: Option<u16>,
    pub fast: bool,
    pub pace: u8,
}

#[derive(Default)]
pub(super) struct Insights {
    last: Option<Instant>,
    // CPU observations in milliseconds, grouped into light, typical and heavy.
    bands: [u64; 3],
    discharge: Discharge,
    report: Report,
}

// Allocate leftover units to the bands with the largest remainders. Assigning
// them all to Typical can show activity even if that band was never observed.
fn distribute(bands: [u64; 3], total: u64, units: u32) -> [u32; 3] {
    let scaled = bands.map(|v| u128::from(v) * u128::from(units));
    let mut shares = scaled.map(|v| (v / u128::from(total)) as u32);
    let mut remainder = scaled.map(|v| v % u128::from(total));
    for _ in shares.iter().sum::<u32>()..units {
        let i = (0..3).max_by_key(|&i| remainder[i]).unwrap();
        shares[i] += 1;
        remainder[i] = 0;
    }
    shares
}

impl Insights {
    pub(super) fn sample(
        &mut self,
        now: Instant,
        cpu: Option<i32>,
        power: (Option<bool>, Option<u8>),
        pace: u8,
    ) -> Report {
        let elapsed = self.last.replace(now).map(|at| now.saturating_duration_since(at));
        if let Some(dt) = elapsed.filter(|dt| *dt <= Duration::from_secs(8)) {
            let band = match cpu {
                Some(0..=10) => Some(0),
                Some(11..=59) => Some(1),
                Some(60..=100) => Some(2),
                _ => None,
            };
            if let Some(i) = band {
                self.bands[i] += dt.as_millis() as u64;
            }
        } else {
            self.discharge = Discharge::default();
        }
        let total = self.bands.iter().sum::<u64>();
        let seconds = (total / 1000).min(u64::from(u32::MAX)) as u32;
        // Publish the distribution once per 15 s of observed time.
        if seconds / 15 > self.report.seconds / 15 {
            self.report.seconds = seconds;
            let [light, _, heavy] = distribute(self.bands, total, 100);
            self.report.light = light as u8;
            self.report.heavy = heavy as u8;
            [self.report.light_seconds, _, self.report.heavy_seconds] = distribute(self.bands, total, seconds);
        }
        self.report.pace = pace;
        self.report.drain = self.discharge.sample(now, power);
        self.report.fast = self.discharge.fast;
        self.report
    }
}

// Windows provides whole percentages. Require multiple transitions across
// at least five minutes. Never interpolate through a meter reset or sleep.
#[derive(Default)]
struct Discharge {
    points: [Option<(Instant, u8)>; 11],
    previous: Option<u8>,
    fast: bool,
    rate: Option<u16>,
}

impl Discharge {
    fn sample(&mut self, now: Instant, power: (Option<bool>, Option<u8>)) -> Option<u16> {
        let (Some(false), Some(pct @ 0..=100)) = power else {
            *self = Self::default();
            return None;
        };
        if self.previous.is_some_and(|old| old < pct || old.saturating_sub(pct) > 1) {
            *self = Self::default();
        }
        self.previous = Some(pct);
        if self.points[0].is_some_and(|(at, _)| now.saturating_duration_since(at) < Duration::from_secs(60)) {
            return self.rate;
        }
        self.points.rotate_right(1);
        self.points[0] = Some((now, pct));
        let (at, start) = self.points.iter().flatten().last().copied()?;
        let duration = now.saturating_duration_since(at).as_secs();
        let drop = u64::from(start.saturating_sub(pct));
        if duration < 300 || drop < 2 {
            self.rate = None;
            self.fast = false;
        } else {
            let rate = ((drop * 3600 + duration / 2) / duration) as u16;
            self.rate = Some(rate);
            self.fast = if self.fast { rate > 18 } else { drop >= 3 && rate >= 30 };
        }
        self.rate
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rounded_totals_never_invent_a_band() {
        assert_eq!(distribute([5000, 0, 10000], 15000, 100), [33, 0, 67]);
        for a in 0..=30 {
            for b in 0..=30 - a {
                let bands = [a, b, 30 - a - b];
                for units in [15, 100, 751, u32::MAX] {
                    let parts = distribute(bands, 30, units);
                    assert_eq!(parts.iter().sum::<u32>(), units);
                    assert!((0..3).all(|i| bands[i] != 0 || parts[i] == 0));
                }
            }
        }
    }
    #[test]
    fn distribution_weights_time_and_skips_missing_or_suspended_periods() {
        let start = Instant::now();
        let mut stats = Insights::default();
        let mut r = Report::default();
        for (t, cpu) in [(0, 0), (6, 5), (9, 62), (12, 61), (15, -1), (60, 95), (63, 32)] {
            r = stats.sample(start + Duration::from_secs(t), Some(cpu), (Some(true), Some(91)), 3);
        }
        assert_eq!((r.seconds, r.light, r.heavy, r.drain), (15, 40, 40, None));
        assert_eq!((r.light_seconds, r.heavy_seconds), (6, 6));
        assert!(size_of::<Insights>() <= 512);
    }
    #[test]
    fn sustained_drain_requires_continuity_and_releases_without_a_new_drop() {
        let start = Instant::now();
        let mut stats = Insights::default();
        for sec in (0..=900).step_by(6) {
            let p = 80 - (sec / 96).min(3) as u8;
            let r = stats.sample(start + Duration::from_secs(sec), Some(20), (Some(false), Some(p)), 6);
            if sec < 300 {
                assert_eq!(r.drain, None);
            }
            if sec == 300 {
                assert_eq!((r.drain, r.fast), (Some(36), true));
            }
            if sec >= 600 {
                assert!(!r.fast);
            }
        }
    }
    #[test]
    fn gaps_bad_meters_and_power_changes_clear_the_rate() {
        for (delay, power) in [
            (10, (Some(false), Some(71))),
            (6, (Some(true), Some(71))),
            (6, (None, None)),
            (6, (Some(false), Some(80))),
            (6, (Some(false), Some(68))),
        ] {
            let start = Instant::now();
            let mut stats = Insights::default();
            for t in (0..=300).step_by(6) {
                stats.sample(start + Duration::from_secs(t), Some(60), (Some(false), Some(76 - (t / 60) as u8)), 6);
            }
            assert!(stats.report.fast);
            let r = stats.sample(start + Duration::from_secs(300 + delay), Some(60), power, 6);
            assert!(!r.fast && r.drain.is_none());
        }
    }
}
