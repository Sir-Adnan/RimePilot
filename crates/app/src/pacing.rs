//! Bounded, opt-in telemetry for the isolated motion benchmark. Slint's
//! rendering callbacks bracket CPU-side submission, before presentation.
use crate::{Dashboard, Motion};
use slint::{ComponentHandle, LogicalPosition, RenderingState};
use std::time::{Duration, Instant};

const LIMIT: usize = 32768;

// Inject only pointer motion into the isolated dashboard. Windows can post
// WM_MOUSELEAVE as soon as an external sweep enters a window that is not
// under the physical pointer. The local replay bypasses this source of noise.
fn position(t: f32, fa: bool) -> LogicalPosition {
    let across = 0.5 + 0.5 * (4.1 * t).sin();
    let x = 76. + 910. * across;
    let (x, y) = match t as u32 % 4 {
        0 => (90. + 335. * across, 196.),
        1 => (x, 326. + 34. * (6. * t).cos()),
        2 => (x, 610.),
        _ => (x, 134. + 24. * (6. * t).sin()),
    };
    LogicalPosition::new(if fa { 1060. - x } else { x }, y)
}

pub fn replay(ui: &Dashboard) -> slint::Timer {
    let timer = slint::Timer::default();
    let weak = ui.as_weak();
    let start = Instant::now();
    let seen = std::cell::Cell::new(0u8);
    timer.start(slint::TimerMode::Repeated, Duration::from_millis(4), move || {
        let Some(ui) = weak.upgrade() else { return };
        let t = start.elapsed().as_secs_f32();
        let position = position(t, ui.get_fa());
        ui.window().dispatch_event(slint::platform::WindowEvent::PointerMoved { position });
        // Confirm actual responses in the UI, not just timer ticks.
        if t >= 2. && seen.get() != 3 {
            let wave = ui.global::<Motion>().get_wave();
            let bits = u8::from(wave.phase > 25.) | (u8::from(ui.get_cursor().active) << 1);
            let observed = seen.get() | bits;
            if observed == 3 {
                eprintln!("replay: profiles and chart");
            }
            seen.set(observed);
        }
    });
    timer
}

pub struct Probe {
    start: Option<Instant>,
    before: Option<Instant>,
    last: Option<Instant>,
    intervals: Vec<u32>,
    render: Vec<u32>,
    between: Vec<u32>,
}

fn micros(d: Duration) -> u32 {
    d.as_micros().min(u128::from(u32::MAX)) as u32
}

impl Probe {
    pub fn new() -> Self {
        Self {
            start: None,
            before: None,
            last: None,
            intervals: Vec::with_capacity(LIMIT),
            render: Vec::with_capacity(LIMIT),
            between: Vec::with_capacity(LIMIT),
        }
    }

    pub fn record(&mut self, state: &RenderingState) {
        match state {
            RenderingState::BeforeRendering => self.before = Some(Instant::now()),
            RenderingState::AfterRendering => self.finish(Instant::now()),
            RenderingState::RenderingTeardown => {
                if !self.intervals.is_empty() {
                    report("interval", &mut self.intervals);
                    report("render", &mut self.render);
                    report("between", &mut self.between);
                    let (mad, long) = variation(&mut self.intervals);
                    eprintln!("variation_us {mad} {long}");
                }
                self.start = None;
                self.before = None;
                self.last = None;
                self.intervals.clear();
                self.render.clear();
                self.between.clear();
            }
            _ => (),
        }
    }

    fn finish(&mut self, now: Instant) {
        let Some(before) = self.before.take() else {
            self.last = None;
            return;
        };
        if now.duration_since(*self.start.get_or_insert(now)) < Duration::from_secs(2) || self.intervals.len() >= LIMIT
        {
            return;
        }
        if let Some(last) = self.last.replace(now) {
            self.intervals.push(micros(now.duration_since(last)));
            self.render.push(micros(now.duration_since(before)));
            self.between.push(micros(before.duration_since(last)));
        }
    }
}

// Keep the same order statistics as 0.3.2 for direct comparison.
fn report(name: &str, values: &mut [u32]) {
    values.sort_unstable();
    let n = values.len();
    eprintln!(
        "{name}_us {n} {} {} {} {} {}",
        values[n / 2],
        values[n * 95 / 100],
        values[n * 99 / 100],
        values[n - 1],
        values.iter().map(|&v| u64::from(v)).sum::<u64>()
    );
}

// Input is sorted. Use the observed cadence so the same probe can describe
// different displays. Long gaps may include intentional idle time.
fn variation(sorted: &mut [u32]) -> (u32, usize) {
    let median = sorted[sorted.len() / 2];
    let long = sorted.iter().filter(|&&v| u64::from(v) * 2 > u64::from(median) * 3).count();
    for v in sorted.iter_mut() {
        *v = v.abs_diff(median);
    }
    sorted.sort_unstable();
    (sorted[sorted.len() / 2], long)
}

#[test]
fn replay_mirrors_the_default_dashboard_and_stays_inside() {
    for i in 0..8000 {
        let t = i as f32 * 0.004;
        let p = position(t, false);
        assert!((76.0..=986.).contains(&p.x) && (110.0..=610.).contains(&p.y));
        assert_eq!(position(t, true), LogicalPosition::new(1060. - p.x, p.y));
    }
}

#[test]
fn warmup_and_interrupted_frames_do_not_contaminate_the_intervals() {
    let mut probe = Probe::new();
    let start = Instant::now();
    for ms in [0, 1999, 2000, 2007, 2021] {
        probe.before = Some(start + Duration::from_millis(ms));
        probe.finish(start + Duration::from_millis(ms + 2));
    }
    probe.finish(start + Duration::from_secs(3));
    probe.before = Some(start + Duration::from_secs(4));
    probe.finish(start + Duration::from_secs(4));
    assert_eq!(probe.intervals, [7000, 14000]);
    assert_eq!(probe.render, [2000, 2000]);
    assert_eq!(probe.between, [5000, 12000]);
}

#[test]
fn variation_uses_strict_threshold_and_resists_an_outlier() {
    assert_eq!(variation(&mut [5990, 6000, 6000, 9000, u32::MAX]), (10, 1));
    assert_eq!(variation(&mut [6944]), (0, 0));
}
