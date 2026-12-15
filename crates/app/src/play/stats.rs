//! Cumulative session aggregates and a bounded strip of 60 foreground samples.
use crate::{FrameBar, FrameReport};
use slint::{ModelRc, SharedString};
use std::collections::VecDeque;

pub const STRIP: usize = 32;

#[derive(Default)]
struct Average {
    sum: u64,
    n: u64,
}
impl Average {
    fn push(&mut self, v: i32) {
        if v >= 0 {
            self.sum += v as u64;
            self.n += 1;
        }
    }
    fn value(&self) -> i32 {
        (self.sum + self.n / 2).checked_div(self.n).map_or(-1, |v| v as i32)
    }
}
#[derive(Default)]
struct Sample {
    us: u64,
    n: u64,
    system: [i32; 4],
}
impl Sample {
    fn fps(&self) -> String {
        if self.us == 0 {
            "—".into()
        } else {
            format!("{:.0}", 1e6 * self.n as f64 / self.us as f64)
        }
    }
    fn ms(&self) -> String {
        if self.n == 0 {
            "—".into()
        } else {
            format!("{:.1}", self.us as f64 / self.n as f64 / 1000.)
        }
    }
}
pub struct Stats {
    pub game: String,
    history: VecDeque<Sample>,
    cpu: Average,
    ram: Average,
    peak: [i32; 2],
    totals: Sample,
    histogram: Vec<u32>,
    slow: u64,
    ticks: u64,
}
impl Stats {
    pub fn new(game: String) -> Self {
        Self {
            game,
            history: VecDeque::with_capacity(60),
            cpu: Average::default(),
            ram: Average::default(),
            peak: [-1; 2],
            totals: Sample::default(),
            histogram: vec![0; 2001],
            slow: 0,
            ticks: 0,
        }
    }
    pub fn sample(&mut self, frames: &[u32], system: [i32; 4]) {
        let mut sample = Sample { system, ..Default::default() };
        for &us in frames {
            if !(1..=2_000_000).contains(&us) {
                continue;
            }
            let bin = &mut self.histogram[us.div_ceil(1000) as usize];
            *bin = bin.saturating_add(1);
            sample.us += u64::from(us);
            sample.n += 1;
            self.slow += u64::from(us > 33_333);
        }
        self.totals.us += sample.us;
        self.totals.n += sample.n;
        self.ticks += 1;
        self.cpu.push(system[0]);
        self.ram.push(system[1]);
        self.peak = [self.peak[0].max(system[2]), self.peak[1].max(system[3])];
        if self.history.len() == 60 {
            self.history.pop_front();
        }
        self.history.push_back(sample);
    }
    // A zero marks missing data. Valid intervals always have a visible bar.
    pub fn strip(&self) -> [u8; STRIP] {
        let mut strip = [0; STRIP];
        for (out, sample) in strip.iter_mut().rev().zip(self.history.iter().rev()) {
            if sample.n > 0 {
                let divisor = sample.n * 1000;
                *out = ((sample.us + divisor / 2) / divisor).clamp(1, 50) as u8;
            }
        }
        strip
    }

    pub fn hud_values(&self, compact: bool) -> [String; 6] {
        let Some(sample) = self.history.back() else { return Default::default() };
        let system = sample.system;
        let number = |i: usize| {
            if compact {
                String::new()
            } else if system[i] < 0 {
                "—".to_string()
            } else {
                format!("{}{}", system[i], if i < 2 { "%" } else { "" })
            }
        };
        [sample.fps(), sample.ms(), number(0), number(1), number(2), number(3)]
    }
    fn p99(&self) -> Option<usize> {
        if self.totals.n < 100 {
            return None;
        }
        let mut count = 0;
        self.histogram.iter().position(|v| {
            count += u64::from(*v);
            count * 100 >= self.totals.n * 99
        })
    }
    pub fn report(&self) -> FrameReport {
        let bars: Vec<_> = self
            .history
            .iter()
            .map(|s| FrameBar {
                fps: s.fps().into(),
                ms: s.ms().into(),
                cpu: s.system[0],
                ram: s.system[1],
                ct: s.system[2],
                gt: s.system[3],
                level: if s.n == 0 { 0. } else { (s.us as f32 / s.n as f32 / 50_000.).min(1.) },
            })
            .collect();
        let value = |s: String| SharedString::from(s);
        FrameReport {
            game: self.game.as_str().into(),
            fps: value(self.totals.fps()),
            ms: value(self.totals.ms()),
            p99: value(self.p99().map_or_else(|| "—".into(), |n| format!("≤{n}"))),
            slow: value(if self.totals.n == 0 { "—".into() } else { self.slow.to_string() }),
            count: value(self.totals.n.to_string()),
            cpu: self.cpu.value(),
            ram: self.ram.value(),
            ct: self.peak[0],
            gt: self.peak[1],
            bars: ModelRc::from(bars.as_slice()),
        }
    }
    pub fn csv(&self) -> String {
        use std::fmt::Write;
        let mut csv = String::from("sample,intervals,total_us,cpu_pct,ram_pct,cpu_c,gpu_c\r\n");
        for (i, s) in self.history.iter().enumerate() {
            let _ = write!(csv, "{},{},{}", self.ticks - self.history.len() as u64 + i as u64 + 1, s.n, s.us);
            for v in s.system {
                csv.push(',');
                if v >= 0 {
                    let _ = write!(csv, "{v}");
                }
            }
            csv.push_str("\r\n");
        }
        csv
    }
}
#[test]
fn strip_tracks_the_last_samples_in_order_with_holes_and_saturation() {
    let mut s = Stats::new("x".into());
    for _ in 0..40 {
        s.sample(&[8_333], [-1; 4]);
    }
    for batch in [&[400, 600][..], &[], &[16_667, 33_333], &[90_000]] {
        s.sample(batch, [-1; 4]);
    }
    let strip = s.strip();
    assert_eq!(&strip[..STRIP - 4], &[8; STRIP - 4]);
    assert_eq!(&strip[STRIP - 4..], &[1, 0, 25, 50]);
}

#[test]
fn weighted_averages_tail_and_bounded_history() {
    let mut s = Stats::new("x".into());
    s.sample(&[10000; 98], [10, 40, -1, 50]);
    assert!(s.p99().is_none());
    s.sample(&[40000, 80000, 0, u32::MAX], [30, 50, 73, -1]);
    let report = s.report();
    assert_eq!((&*report.fps, &*report.ms, &*report.slow, &*report.p99), ("91", "11.0", "2", "≤40"));
    assert_eq!((report.cpu, report.ram, report.ct, report.gt), (20, 45, 73, 50));
    for _ in 0..100 {
        s.sample(&[], [-1; 4]);
        assert_eq!(s.hud_values(false)[0], "—");
        assert!(s.hud_values(true)[2..].iter().all(String::is_empty));
    }
    assert_eq!(s.csv().lines().count(), 61);
    assert!(s.csv().ends_with("102,0,0,,,,\r\n"));
    assert_eq!(s.totals.n, 100);
}
