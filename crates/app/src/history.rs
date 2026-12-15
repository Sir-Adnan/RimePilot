//! Bounded history. Paths use real sample times on a 1000 by 100 grid.
use crate::{Cursor, Trace};
use std::{
    collections::VecDeque,
    fmt::Write,
    time::{Duration, Instant},
};
use windows::Win32::System::SystemInformation::GetLocalTime;

struct Point {
    when: Instant,
    label: [u8; 8],
    values: [i32; 2],
}

#[derive(Default)]
pub struct History {
    points: VecDeque<Point>,
    pinned: Option<Instant>,
    hover: Option<f32>,
    stamp: Option<([u8; 8], slint::SharedString)>,
}

// Keep wall-clock labels inline. Time deltas still use Instant, even
// across changes to the local clock. Only a selected label reaches Slint.
fn timestamp(hour: u16, minute: u16, second: u16) -> [u8; 8] {
    let digits = |n: u16| [b'0' + (n / 10) as u8, b'0' + (n % 10) as u8];
    let [a, b] = digits(hour);
    let [c, d] = digits(minute);
    let [e, f] = digits(second);
    [a, b, b':', c, d, b':', e, f]
}

// Clamp the shared tangent on each side of a sample. Each cubic then stays
// between its measured endpoints, including sudden spikes and flat sections.
fn tangent(before: f32, after: f32) -> f32 {
    if before * after <= 0. {
        0.
    } else {
        before.signum() * before.abs().min(after.abs())
    }
}

impl History {
    /// Compact, display-only handoff. Instant has no cross-process epoch.
    pub fn export(&self, now: Instant) -> Vec<(u64, &str, [i32; 2])> {
        self.points
            .iter()
            .map(|p| {
                (
                    now.duration_since(p.when).as_millis() as u64,
                    std::str::from_utf8(&p.label).expect("ASCII time"),
                    p.values,
                )
            })
            .collect()
    }

    pub fn restore(&mut self, data: &serde_json::Value, elapsed: u64, max: i32) {
        let Some(rows) = data.as_array().filter(|v| v.len() <= 301) else { return };
        let now = Instant::now();
        let mut prior = History::default();
        for row in rows {
            let Some([age, label, values]) = row.as_array().map(Vec::as_slice) else { return };
            let (Some(age), Some(label)) = (age.as_u64(), label.as_str()) else { return };
            let Some([first, second]) = values.as_array().map(Vec::as_slice) else { return };
            let number = |v: &serde_json::Value| v.as_i64().and_then(|n| i32::try_from(n).ok());
            let [Some(first), Some(second)] = [number(first), number(second)] else { return };
            let values = [first, second];
            let ms = elapsed.saturating_add(age);
            if ms > 300_000 {
                continue;
            }
            let Some(when) = now.checked_sub(Duration::from_millis(ms)) else { continue };
            if label.len() != 8
                || !label
                    .bytes()
                    .enumerate()
                    .all(|(i, c)| if matches!(i, 2 | 5) { c == b':' } else { c.is_ascii_digit() })
                || !values.iter().all(|v| (-1..=max).contains(v))
                || prior.points.back().is_some_and(|p| p.when > when)
            {
                return;
            }
            if self.points.front().is_none_or(|p| when < p.when) {
                prior.push(Point { when, label: label.as_bytes().try_into().expect("validated time"), values });
            }
        }
        for point in self.points.drain(..) {
            prior.push(point);
        }
        *self = prior;
    }

    pub fn append(&mut self, cpu: i32, ram: i32) {
        let time = unsafe { GetLocalTime() };
        self.push(Point {
            when: Instant::now(),
            label: timestamp(time.wHour, time.wMinute, time.wSecond),
            values: [cpu, ram],
        });
    }

    fn push(&mut self, p: Point) {
        while self.points.len() >= 301
            || self.points.front().is_some_and(|old| p.when.duration_since(old.when) > Duration::from_secs(300))
        {
            self.points.pop_front();
        }
        self.points.push_back(p);
    }

    /// Grow the chart with the observed interval until it reaches the user's limit.
    /// Keep four equal, whole-second axis divisions, rounding up to include the oldest point.
    pub fn extent(&self, limit: i32) -> i32 {
        let elapsed = self
            .points
            .front()
            .zip(self.points.back())
            .map_or(0., |(a, b)| b.when.duration_since(a.when).as_secs_f32());
        ((elapsed.ceil() as i32 + 3) / 4 * 4).clamp(4, limit)
    }

    fn samples(&self, seconds: i32) -> impl Iterator<Item = (f32, &Point)> {
        let end = self.points.back().map(|p| p.when);
        self.points.iter().filter_map(move |p| {
            let x = 1.0 - end?.duration_since(p.when).as_secs_f32() / seconds as f32;
            (x >= 0.).then_some((x, p))
        })
    }

    pub fn movement(&self, seconds: i32) -> f32 {
        let mut it = self.points.iter().rev();
        match (it.next(), it.next()) {
            (Some(a), Some(b)) => a.when.duration_since(b.when).as_secs_f32() / seconds as f32,
            _ => 0.,
        }
    }

    pub fn trace(&self, channel: usize, seconds: i32, maximum: i32) -> Trace {
        // Most samples emit one cubic, shared by the stroke and fill.
        let capacity = self.points.len().min(seconds as usize + 1) * 44;
        let mut line = String::with_capacity(capacity);
        let mut area = String::with_capacity(capacity + 24);
        let mut previous: Option<(f32, i32, Instant)> = None;
        let mut slope = None;
        // Values are integral and bounded (percent or degrees Celsius).
        // A fixed histogram gives an exact nearest-rank P95 without sorting.
        let mut bins = [0u16; 126];
        let mut high = -1;
        let mut tail = None;
        let (mut total, mut count) = (0, 0);
        let (mut early_sum, mut early_count) = (0, 0);
        let mut samples = self.samples(seconds).peekable();
        while let Some((fraction, p)) = samples.next() {
            tail = None;
            let value = p.values[channel];
            let x = fraction * 1000.;
            let y = maximum - value;
            if let Some((px, py, t)) = previous {
                if value < 0 || x <= px || p.when.duration_since(t) > Duration::from_secs(4) {
                    write!(area, "L{px:.2} {maximum}Z").unwrap();
                    previous = None;
                    slope = None;
                } else {
                    let dx = (x - px) / 3.;
                    let secant = (y - py) as f32 / (x - px);
                    let left = slope.unwrap_or(secant);
                    let right = samples
                        .peek()
                        .filter(|(nx, next)| {
                            next.values[channel] >= 0
                                && nx * 1000. > x
                                && next.when.duration_since(p.when) <= Duration::from_secs(4)
                        })
                        .map_or(secant, |(nx, next)| {
                            tangent(secant, (value - next.values[channel]) as f32 / (nx * 1000. - x))
                        });
                    // End-point motion uses the same cubic as the visible stroke.
                    tail = Some(((maximum - py) as f32, (maximum - py) as f32 - dx * left, value as f32 + dx * right));
                    slope = Some(right);
                    let offset = line.len();
                    if py == y {
                        // A plateau has zero tangents. Collapse adjacent flat
                        // segments visually, keeping every timestamp for inspection.
                        if !samples.peek().is_some_and(|(nx, next)| {
                            next.values[channel] == value
                                && nx * 1000. > x
                                && next.when.duration_since(p.when) <= Duration::from_secs(4)
                        }) {
                            write!(line, "H{x:.2}").unwrap();
                        }
                    } else {
                        write!(
                            line,
                            "C{:.2} {:.2} {:.2} {:.2} {x:.2} {y}",
                            px + dx,
                            py as f32 + dx * left,
                            x - dx,
                            y as f32 - dx * right
                        )
                        .unwrap();
                    }
                    area.push_str(&line[offset..]);
                }
            }
            if value < 0 {
                continue;
            }
            if previous.is_none() {
                write!(line, "M{x:.2} {y}").unwrap();
                write!(area, "M{x:.2} {maximum}L{x:.2} {y}").unwrap();
            }
            previous = Some((x, y, p.when));
            total += value;
            count += 1;
            if fraction < 0.5 {
                early_sum += value;
                early_count += 1;
            }
            bins[value as usize] += 1;
            high = high.max(value);
        }
        if let Some((x, _, _)) = previous {
            write!(area, "L{x:.2} {maximum}Z").unwrap();
        }
        let mut rank = (count * 95 + 99) / 100;
        let mut percentile = -1;
        let mut low = -1;
        for (i, &n) in bins.iter().enumerate().filter(|(_, n)| **n > 0) {
            if low < 0 {
                low = i as i32;
            }
            rank -= i32::from(n);
            if rank <= 0 {
                percentile = i as i32;
                break;
            }
        }
        let average = |sum: i32, n: i32| (sum + n / 2).checked_div(n).unwrap_or(-1);
        Trace {
            early: average(early_sum, early_count),
            recent: average(total - early_sum, count - early_count),
            low,
            percentile,
            count,
            line: line.into(),
            area: area.into(),
            connected: tail.is_some(),
            start: tail.unwrap_or_default().0,
            first: tail.unwrap_or_default().1,
            second: tail.unwrap_or_default().2,
            peak: high,
            mean: average(total, count),
        }
    }

    pub fn inspect(&mut self, fraction: f32, click: bool, seconds: i32) -> Cursor {
        self.hover = (fraction >= 0.).then_some(fraction);
        if click {
            let closest = self.closest(seconds).map(|(_, p)| p.when);
            self.pinned = if self.pinned == closest { None } else { closest };
        }
        self.cursor(seconds)
    }

    pub fn step(&mut self, direction: i32, seconds: i32) -> Cursor {
        let at = self.pinned.or_else(|| self.closest(seconds).map(|(_, p)| p.when));
        let next = match at {
            None => self.points.back().map(|p| p.when),
            Some(t) if direction < 0 => self.samples(seconds).map(|(_, p)| p.when).take_while(|&v| v < t).last(),
            Some(t) => self.samples(seconds).map(|(_, p)| p.when).find(|&v| v > t),
        };
        self.pinned = next.or(at);
        self.cursor(seconds)
    }

    fn closest(&self, seconds: i32) -> Option<(f32, &Point)> {
        let x = self.hover?;
        let end = self.points.back()?.when;
        let fraction = |p: &Point| 1. - end.duration_since(p.when).as_secs_f32() / seconds as f32;
        // A high-rate mouse should only compare the two neighbours. Keep
        // the earlier sample on ties and never select outside the zoom.
        let right = self.points.partition_point(|p| fraction(p) < x);
        self.points
            .range(right.saturating_sub(1)..(right + 1).min(self.points.len()))
            .map(|p| (fraction(p), p))
            .filter(|(at, _)| *at >= 0.)
            .min_by(|a, b| (a.0 - x).abs().total_cmp(&(b.0 - x).abs()))
    }

    pub fn cursor(&mut self, seconds: i32) -> Cursor {
        let pinned = self.pinned.and_then(|when| {
            let at = self.points.binary_search_by_key(&when, |p| p.when).ok()?;
            let p = &self.points[at];
            let x = 1. - self.points.back()?.when.duration_since(when).as_secs_f32() / seconds as f32;
            (x >= 0.).then_some((x, p))
        });
        if pinned.is_none() {
            self.pinned = None;
        }
        let Some((x, p)) = pinned.or_else(|| self.closest(seconds)) else { return Cursor::default() };
        let (label, [cpu, ram]) = (p.label, p.values);
        let stamp = match &self.stamp {
            Some((key, stamp)) if key == &label => stamp.clone(),
            _ => {
                let stamp = slint::SharedString::from(std::str::from_utf8(&label).expect("ASCII time"));
                self.stamp = Some((label, stamp.clone()));
                stamp
            }
        };
        Cursor { active: true, pinned: pinned.is_some(), x, stamp, cpu, ram }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn timestamps_are_inline_until_selected_and_round_trip_without_clock_math() {
        assert_eq!(&timestamp(0, 9, 5), b"00:09:05");
        assert_eq!(&timestamp(23, 59, 59), b"23:59:59");
        let mut h = History::default();
        h.restore(&serde_json::json!([[1000, "23:59:59", [12, 55]], [0, "00:00:00", [13, 54]]]), 0, 100);
        assert!(h.stamp.is_none());
        assert_eq!(h.inspect(0.75, false, 4).stamp, "23:59:59");
        assert_eq!(h.inspect(1., false, 4).stamp, "00:00:00");
        assert_eq!(h.export(Instant::now())[0].1, "23:59:59");
        for invalid in [
            serde_json::json!([[0, "bad", [1, 2]]]),
            serde_json::json!([[0, "12:34:56", [1, 2, 3]]]),
            serde_json::json!([[0, "12:34:56", [4294967296_i64, 2]]]),
        ] {
            let mut bad = History::default();
            bad.restore(&invalid, 0, 100);
            assert!(bad.points.is_empty());
        }
    }
    #[test]
    fn handoff_preserves_labels_without_bridging_idle_time_or_stale_samples() {
        let mut old = History::default();
        old.append(55, -1);
        let rows = serde_json::json!(old.export(Instant::now()));
        let mut current = History::default();
        current.append(74, 54);
        current.restore(&rows, 12_000, 100);
        assert_eq!(current.points.front().unwrap().label, old.points[0].label);
        let trace = current.trace(0, 60, 100);
        assert_eq!(trace.count, 2);
        assert!(!trace.connected);
        assert_eq!(current.trace(1, 60, 100).count, 1);
        current.restore(&rows, 300_001, 100);
        current.restore(&serde_json::json!([[100, "12:00:00", [250, 0]]]), 100, 100);
        assert_eq!(current.points.len(), 2);
    }
    fn point(start: Instant, seconds: u64, cpu: i32) -> Point {
        Point {
            when: start + Duration::from_secs(seconds),
            values: [cpu, 52],
            label: timestamp(0, (seconds / 60 % 60) as u16, (seconds % 60) as u16),
        }
    }

    #[test]
    fn halves_split_at_elapsed_midpoint_without_filling_gaps() {
        let mut h = History::default();
        let start = Instant::now();
        for (t, v) in [(0, 99), (4, 10), (5, -1), (7, 20), (10, 60), (16, 100)] {
            h.push(point(start, t, v));
        }
        let full = h.trace(0, 12, 100);
        assert_eq!((full.early, full.recent), (15, 80));
        let short = h.trace(0, 4, 100);
        assert_eq!((short.early, short.recent), (-1, 100));
    }

    #[test]
    fn fast_lookup_matches_visible_nearest_sample_after_wrap_and_zoom() {
        let start = Instant::now();
        let mut h = History::default();
        for n in 0..530 {
            h.push(point(start + Duration::from_millis(n * 837), 0, (n % 100) as i32));
        }
        for span in [4, 12, 24, 60, 300] {
            for n in 0..=500 {
                let x = n as f32 / 500.;
                let (at, p) = h.samples(span).min_by(|a, b| (a.0 - x).abs().total_cmp(&(b.0 - x).abs())).unwrap();
                let expected = (at, p.values[0]);
                let got = h.inspect(x, false, span);
                assert_eq!((got.x, got.cpu), expected);
            }
        }
        assert!(h.inspect(0., true, 300).pinned);
        assert!(!h.cursor(12).pinned);
    }

    #[test]
    fn statistics_are_local_to_the_zoom_window_and_skip_missing_samples() {
        let start = Instant::now();
        let mut h = History::default();
        for t in 0..=21 {
            h.push(point(start, t, if t == 21 { -1 } else { t as i32 }));
        }
        let all = h.trace(0, 60, 100);
        assert_eq!((all.low, all.percentile, all.peak, all.count), (0, 19, 20, 21));
        let zoom = h.trace(0, 12, 100);
        assert_eq!((zoom.low, zoom.percentile, zoom.peak, zoom.count), (9, 20, 20, 12));
        let empty = History::default().trace(1, 12, 125);
        assert_eq!((empty.low, empty.percentile, empty.count), (-1, -1, 0));
    }

    #[test]
    fn multi_day_history_stays_bounded_at_high_sample_rates() {
        let mut h = History::default();
        let start = Instant::now();
        for i in 0..864_100 {
            h.push(Point { when: start + Duration::from_millis(i * 200), values: [42, 64], label: Default::default() });
        }
        assert_eq!(h.points.len(), 301);
        let flat = h.trace(0, 300, 100);
        assert_eq!(flat.line.matches('H').count(), 1);
        assert_eq!(flat.mean, 42);
        assert!(flat.connected);
        assert_eq!(h.inspect(0.9, false, 300).cpu, 42);
    }

    #[test]
    fn plateaus_keep_gaps_and_curves() {
        let start = Instant::now();
        let mut h = History::default();
        for (t, v) in [(0, 13), (1, 13), (2, 13), (3, 21), (4, 21), (10, 21), (11, 21)] {
            h.push(point(start, t, v));
        }
        let trace = h.trace(0, 60, 100);
        assert_eq!(trace.line.matches('H').count(), 3);
        assert_eq!(trace.line.matches('M').count(), 2);
        assert_eq!(trace.line.matches('C').count(), 1);
        assert_eq!(trace.area.matches('Z').count(), 2);
        assert_eq!(trace.mean, 18);
        assert_eq!(h.inspect(1. - 10. / 60., false, 60).stamp, "00:00:01");
    }

    #[test]
    fn tangents_do_not_overshoot_a_peak_or_plateau() {
        assert_eq!(tangent(-4., 3.), 0.);
        assert_eq!(tangent(3., 0.), 0.);
        assert_eq!(tangent(-2., -5.), -2.);
        assert_eq!(tangent(3., 8.), 3.);
    }

    #[test]
    fn arrow_keys_stay_inside_visible_samples() {
        let mut h = History::default();
        let start = Instant::now();
        for t in [0, 2, 4, 6] {
            h.push(point(start, t, t as i32));
        }
        assert_eq!(h.step(-1, 4).cpu, 6);
        assert_eq!(h.step(-1, 4).cpu, 4);
        assert_eq!(h.step(-1, 4).cpu, 2);
        assert_eq!(h.step(-1, 4).cpu, 2);
        assert_eq!(h.step(1, 4).cpu, 4);
    }

    #[test]
    fn chart_grows_until_the_selected_window_is_full() {
        let mut h = History::default();
        let start = Instant::now();
        assert_eq!(h.extent(60), 4);
        for (t, axis) in [(0, 4), (2, 4), (6, 8), (20, 20), (98, 100), (300, 300)] {
            h.push(point(start, t, 35));
            assert_eq!(h.extent(300), axis);
            assert_eq!(h.extent(60), axis.min(60));
        }
    }

    #[test]
    fn a_slightly_late_sample_keeps_the_first_pin() {
        let mut h = History::default();
        let start = Instant::now();
        h.push(point(start, 0, 12));
        h.inspect(1., true, 4);
        h.push(point(start + Duration::from_millis(18), 4, 16));
        assert!(h.cursor(h.extent(60)).pinned);
        assert_eq!(h.inspect(-1., true, 8), Cursor::default());
    }

    #[test]
    fn gaps_and_missing_samples_are_not_zeroes() {
        let mut h = History::default();
        let start = Instant::now();
        for (t, v) in [(0, -1), (2, 20), (4, 30), (20, 10), (22, -1), (24, 80)] {
            h.push(point(start, t, v));
        }
        let cpu = h.trace(0, 60, 100);
        assert_eq!((cpu.mean, cpu.peak), (35, 80));
        assert!(!cpu.connected);
        h.push(point(start, 26, 65));
        let next = h.trace(0, 60, 100);
        assert!(next.connected);
        assert_eq!((next.start, next.first, next.second), (80., 75., 70.));
        assert_eq!(cpu.line.matches('M').count(), 3);
        assert_eq!(cpu.area.matches('Z').count(), 3);
        assert_eq!(h.trace(1, 60, 100).mean, 52);
    }

    #[test]
    fn pin_tracks_the_same_sample_until_it_expires() {
        let mut h = History::default();
        let start = Instant::now();
        h.push(point(start, 0, 12));
        assert!(h.inspect(1., true, 60).pinned);
        h.push(point(start, 2, 34));
        assert_eq!(h.inspect(-1., false, 60).cpu, 12);
        assert!(h.cursor(60).x < 1.);
        for i in 2..=160 {
            h.push(point(start, i * 2, 40));
        }
        assert!(!h.cursor(60).active);
        assert_eq!(h.points.len(), 151);
        assert_eq!(h.samples(60).count(), 31);
        assert_eq!(h.inspect(0., false, 60).stamp, "00:04:20");
        assert!(h.inspect(0., true, 60).pinned);
        assert!(!h.inspect(0., true, 60).pinned);
    }
}
