//! Dashboard placement belongs to the standard-user window, never to the hardware profile.
use crate::{session::flag, Dashboard};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use slint::{ComponentHandle, PhysicalPosition, PhysicalSize};
use std::{cell::Cell, fs, path::PathBuf, time::Duration};
use windows::Win32::{
    Foundation::{HWND, LPARAM, POINT, RECT, WPARAM},
    Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST},
    UI::{
        HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI},
        WindowsAndMessaging::*,
    },
};

pub fn handle(ui: &Dashboard) -> Option<HWND> {
    let h = ui.window().window_handle();
    let RawWindowHandle::Win32(w) = h.window_handle().ok()?.as_raw() else { return None };
    Some(HWND(w.hwnd.get() as _))
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Placement {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    maximized: bool,
}

impl Placement {
    fn parse(text: &str) -> Option<Self> {
        let mut words = text.split_whitespace();
        let mut number = || words.next()?.parse::<i32>().ok();
        let (x, y, w, h, m) = (number()?, number()?, number()?, number()?, number()?);
        (words.next().is_none()
            && (-131072..=131072).contains(&x)
            && (-131072..=131072).contains(&y)
            && (820..=32768).contains(&w)
            && (580..=32768).contains(&h)
            && matches!(m, 0 | 1))
        .then_some(Self { x, y, w, h, maximized: m == 1 })
    }

    fn capture(ui: &Dashboard) -> Option<Self> {
        let hwnd = handle(ui)?;
        let mut wp = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        let mut monitor = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        // WINDOWPLACEMENT uses workspace coordinates even when minimized.
        unsafe {
            GetWindowPlacement(hwnd, &mut wp).ok()?;
            GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut monitor).ok().ok()?;
        }
        let r = wp.rcNormalPosition;
        let scale = ui.window().scale_factor();
        Some(Self {
            x: r.left + monitor.rcWork.left - monitor.rcMonitor.left,
            y: r.top + monitor.rcWork.top - monitor.rcMonitor.top,
            w: (((r.right - r.left) as f32 / scale).round() as i32).max(820),
            h: (((r.bottom - r.top) as f32 / scale).round() as i32).max(580),
            maximized: wp.showCmd == SW_SHOWMAXIMIZED.0 as u32
                || (wp.flags & WPF_RESTORETOMAXIMIZED) != WINDOWPLACEMENT_FLAGS(0),
        })
    }
}

fn path() -> Option<PathBuf> {
    if !flag("--managed") || flag("--benchmark") || cfg!(test) {
        return None;
    }
    rimepilot_hardware::settings::path().map(|p| {
        p.with_file_name(if flag("--inspect") { "slint-window-inspect-v1.txt" } else { "slint-window-v1.txt" })
    })
}

pub fn save(ui: &Dashboard) {
    if ui.get_quick() || !ui.window().is_visible() {
        return;
    }
    let Some(file) = path() else { return };
    let text = if !ui.get_remember() {
        "off".to_string()
    } else if let Some(p) = Placement::capture(ui) {
        format!("{} {} {} {} {}", p.x, p.y, p.w, p.h, i32::from(p.maximized))
    } else {
        return;
    };
    if fs::metadata(&file).is_ok_and(|m| m.len() <= 96) && fs::read_to_string(&file).ok().as_deref() == Some(&text) {
        return;
    }
    let tmp = file.with_extension(format!("{}.tmp", std::process::id()));
    if fs::create_dir_all(file.parent().unwrap())
        .and_then(|_| fs::write(&tmp, text))
        .and_then(|_| fs::rename(tmp, file))
        .is_err()
    {
        crate::hardware::save_error(ui);
    }
}

fn fit(work: RECT, scale: f32, saved: Option<Placement>, quick: bool) -> (PhysicalPosition, PhysicalSize) {
    let (w, h) = if quick { (404, 280) } else { saved.map_or((1060, 700), |p| (p.w, p.h)) };
    let px = |v: i32| (v as f32 * scale).round() as i32;
    let width = px(w).min(work.right - work.left).max(1);
    let height = px(h).min(work.bottom - work.top).max(1);
    let right = (work.right - width).max(work.left);
    let bottom = (work.bottom - height).max(work.top);
    let (x, y) = if quick {
        (right - px(16), bottom - px(16))
    } else {
        saved.map_or(((work.left + right) / 2, (work.top + bottom) / 2), |p| (p.x, p.y))
    };
    (
        PhysicalPosition::new(x.clamp(work.left, right), y.clamp(work.top, bottom)),
        PhysicalSize::new(width as u32, height as u32),
    )
}

fn apply(ui: &Dashboard, saved: Option<Placement>) {
    // winit may defer HWND creation until after the event loop starts.
    // In that case set the initial window attributes against the primary display.
    let hwnd = handle(ui);
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let mut scale = ui.window().scale_factor();
    unsafe {
        let display = match saved {
            Some(p) => MonitorFromPoint(POINT { x: p.x, y: p.y }, MONITOR_DEFAULTTONEAREST),
            None => match hwnd {
                Some(window) => MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST),
                None => MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTONEAREST),
            },
        };
        if !GetMonitorInfoW(display, &mut info).as_bool() {
            return;
        }
        let (mut x, mut y) = (0, 0);
        if GetDpiForMonitor(display, MDT_EFFECTIVE_DPI, &mut x, &mut y).is_ok() && x > 0 {
            scale = x as f32 / 96.;
        }
    }
    let (pos, size) = fit(info.rcWork, scale, saved, ui.get_quick());
    ui.window().set_position(pos);
    ui.window().set_size(size);
    if saved.is_some_and(|p| p.maximized) && !ui.get_quick() {
        ui.window().set_maximized(true);
    }
}

pub fn initialize(ui: &Dashboard, saved: Option<Placement>) {
    let quick = ui.get_quick();
    let saved = saved.filter(|_| !quick);
    // Set initial dimensions before show. Windows can override them on the
    // first show, so check the real window once after it is created.
    apply(ui, saved.map(|p| Placement { maximized: false, ..p }));
    let weak = ui.as_weak();
    slint::Timer::single_shot(Duration::from_millis(90), move || {
        let Some(ui) = weak.upgrade() else { return };
        if ui.get_quick() != quick || ui.window().is_minimized() || !ui.window().is_visible() {
            return;
        }
        if quick || saved.is_some_and(|p| Placement::capture(&ui) != Some(p)) {
            apply(&ui, saved);
        }
        crate::backdrop::refresh(&ui);
    });
}

fn resize(ui: &Dashboard, saved: Option<Placement>) {
    // Let winit apply the new constraints before requesting the normal size.
    let weak = ui.as_weak();
    slint::Timer::single_shot(Duration::ZERO, move || {
        if let Some(ui) = weak.upgrade() {
            apply(&ui, saved);
        }
    });
}

pub fn bind(ui: &Dashboard) -> Option<Placement> {
    let text = path()
        .filter(|p| fs::metadata(p).is_ok_and(|m| m.len() <= 96))
        .and_then(|p| fs::read_to_string(p).ok())
        .unwrap_or_default();
    ui.set_remember(text != "off");
    ui.set_login(crate::login::registration(None).map_or(-1, i32::from));
    let saved = Placement::parse(&text);
    let normal = Cell::new(saved);
    let previous = Cell::new(0);
    if flag("--quick") {
        ui.set_welcome(false);
        ui.set_quick(true);
    }
    let weak = ui.as_weak();
    // Ask Windows to minimize the actual frameless window. Updating the Slint
    // property alone can be overwritten by winit's next visibility check.
    ui.on_minimize_window(move || {
        let Some(ui) = weak.upgrade() else { return };
        if let Some(hwnd) = handle(&ui) {
            // Queue the command so WM_SIZE cannot re-enter the pointer handler.
            if unsafe { PostMessageW(Some(hwnd), WM_SYSCOMMAND, WPARAM(SC_MINIMIZE as usize), LPARAM(0)) }.is_ok() {
                return;
            }
        }
        ui.window().set_minimized(true);
    });
    let weak = ui.as_weak();
    ui.on_panel(move |quick| {
        let Some(ui) = weak.upgrade() else { return };
        if ui.get_quick() == quick || (quick && (ui.get_covered() || ui.get_motion_open())) {
            return;
        }
        if quick {
            normal.set(Placement::capture(&ui));
            save(&ui);
            previous.set(ui.get_page());
            ui.window().set_maximized(false);
            ui.set_quick(true);
            ui.invoke_navigate(0);
        } else {
            ui.set_quick(false);
            ui.invoke_navigate(previous.get());
        }
        resize(&ui, if quick { None } else { normal.get() });
    });
    let weak = ui.as_weak();
    ui.on_reset_window(move || {
        if let Some(ui) = weak.upgrade() {
            ui.window().set_maximized(false);
            resize(&ui, None);
        }
    });
    saved
}

#[test]
fn rejects_broken_layouts_and_fits_detached_displays() {
    for s in ["off", "1 2 3 4 0", "0 0 820 580 2", "0 0 820 580 1 x", "-999999 0 820 580 1"] {
        assert_eq!(Placement::parse(s), None);
    }
    let area = RECT { left: -1600, top: 40, right: 0, bottom: 1000 };
    let p = Placement::parse("3999 -400 900 600 1").unwrap();
    assert!(p.maximized);
    assert_eq!(fit(area, 1.25, Some(p), false), (PhysicalPosition::new(-1125, 40), PhysicalSize::new(1125, 750)));
    assert_eq!(fit(area, 1.25, None, true), (PhysicalPosition::new(-525, 630), PhysicalSize::new(505, 350)));
}

// Rendering intervals before presentation, only in the isolated benchmark.
// Keep timings in memory during the run, then emit one line on teardown.
pub fn measure_pacing() -> impl FnMut(slint::RenderingState) {
    use slint::RenderingState;
    use std::time::Instant;
    let mut previous = None;
    let mut intervals = Vec::<u32>::with_capacity(32768);
    let mut start = None;
    move |state| match state {
        RenderingState::AfterRendering => {
            let now = Instant::now();
            let elapsed = now.duration_since(*start.get_or_insert(now));
            if elapsed >= Duration::from_secs(2) && intervals.len() < 32768 {
                if let Some(last) = previous.replace(now) {
                    intervals.push(now.duration_since(last).as_micros() as u32);
                }
            }
        }
        RenderingState::RenderingTeardown if !intervals.is_empty() => {
            intervals.sort_unstable();
            let n = intervals.len();
            eprintln!(
                "interval_us {n} {} {} {} {} {}",
                intervals[n / 2],
                intervals[n * 95 / 100],
                intervals[n * 99 / 100],
                intervals[n - 1],
                intervals.iter().map(|&v| u64::from(v)).sum::<u64>()
            );
        }
        _ => (),
    }
}
