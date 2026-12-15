//! Local activity hints. Never send executable names, process IDs or window titles.
mod counters;
mod insights;
use counters::{Counters, Graphics};
pub use insights::Report;
use std::{
    sync::mpsc,
    time::{Duration, Instant},
};
use windows::Win32::{
    Foundation::{HWND, RECT},
    Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONULL},
    System::SystemInformation::GetTickCount,
    UI::{
        Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO},
        WindowsAndMessaging::GetWindowRect,
    },
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reading {
    pub kind: &'static str,
    pub gpu: Option<u8>,
    pub memory_mib: Option<i32>,
    pub render: Option<u8>,
    pub video: bool,
    pub protected: bool,
    pub report: Report,
}

impl Reading {
    // Protection and engine load are still evaluated on every sample.
    pub(crate) fn same_view(self, other: Self) -> bool {
        self.kind == other.kind
            && self.gpu == other.gpu
            && self.memory_mib == other.memory_mib
            && self.report == other.report
    }
}

fn fullscreen(hwnd: HWND) -> bool {
    let mut monitor = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let mut rect = RECT::default();
    unsafe {
        let display = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONULL);
        !display.is_invalid()
            && GetMonitorInfoW(display, &raw mut monitor).as_bool()
            && GetWindowRect(hwnd, &raw mut rect).is_ok()
            && rect == monitor.rcMonitor
    }
}

fn idle() -> bool {
    let mut last = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    unsafe { GetLastInputInfo(&raw mut last).as_bool() && GetTickCount().wrapping_sub(last.dwTime) >= 90_000 }
}

fn media_player(name: &str) -> bool {
    matches!(
        name,
        "vlc.exe"
            | "mpv.exe"
            | "microsoft.media.player.exe"
            | "mpc-hc64.exe"
            | "potplayermini64.exe"
            | "wmplayer.exe"
            | "mpc-be64.exe"
    )
}

fn classify(name: &str, full: bool, away: bool, cpu: Option<i32>, g: Graphics) -> &'static str {
    let busy_cpu = cpu.is_some_and(|v| v >= 60);
    let busy_gpu = g.render.is_some_and(|v| v >= 55);
    let browser = matches!(
        name,
        "chrome.exe"
            | "msedge.exe"
            | "firefox.exe"
            | "opera.exe"
            | "brave.exe"
            | "vivaldi.exe"
            | "zen.exe"
            | "waterfox.exe"
    );
    let editor = matches!(
        name,
        "code.exe"
            | "devenv.exe"
            | "idea64.exe"
            | "rider64.exe"
            | "pycharm64.exe"
            | "cursor.exe"
            | "rustrover64.exe"
            | "clion64.exe"
            | "webstorm64.exe"
            | "studio64.exe"
            | "zed.exe"
    );
    let compiler = matches!(
        name,
        "rustc.exe"
            | "cl.exe"
            | "clang.exe"
            | "msbuild.exe"
            | "cargo.exe"
            | "javac.exe"
            | "ninja.exe"
            | "clang-cl.exe"
            | "g++.exe"
    );
    let player = media_player(name);
    let creative = matches!(
        name,
        "blender.exe"
            | "premierepro.exe"
            | "adobe premiere pro.exe"
            | "afterfx.exe"
            | "resolve.exe"
            | "cinema 4d.exe"
            | "maya.exe"
            | "3dsmax.exe"
            | "houdini.exe"
            | "unrealeditor.exe"
    );
    if creative && g.foreground_render >= 35 {
        "render"
    } else if g.decode >= 3 && (browser || player || !busy_gpu) {
        "video"
    } else if full
        && g.foreground_3d >= 35
        && !browser
        && !editor
        && !player
        && !creative
        && !matches!(name, "" | "explorer.exe" | "rimepilot.exe" | "obs64.exe" | "dwm.exe" | "steamwebhelper.exe")
    {
        "game"
    } else if away && (busy_gpu || busy_cpu) {
        "background"
    } else if away && cpu.is_some_and(|v| v <= 10) && g.busy.is_some_and(|v| v < 10) {
        "idle"
    } else if (compiler && cpu.is_some_and(|n| n >= 20)) || (editor && busy_cpu && !busy_gpu) {
        "build"
    } else if busy_cpu && busy_gpu {
        "mixed"
    } else if busy_gpu {
        "graphics"
    } else if busy_cpu {
        "cpu"
    } else if editor {
        "code"
    } else if browser {
        "web"
    } else {
        "everyday"
    }
}

#[derive(Default)]
struct Stable {
    current: &'static str,
    candidate: &'static str,
    last: Option<Instant>,
}

impl Stable {
    fn update(&mut self, kind: &'static str, now: Instant) -> &'static str {
        if self.last.is_some_and(|t| now.saturating_duration_since(t) > Duration::from_secs(7)) {
            *self = Self::default();
        }
        self.last = Some(now);
        if self.candidate == kind {
            self.current = kind;
        }
        self.candidate = kind;
        self.current
    }
}

// This only sets the pace of optional activity hints. The controller keeps
// its independent power, thermal and fan checks at their original cadence.
fn interval((ac, percent): (Option<bool>, Option<u8>), stable: &str) -> u8 {
    let settled = matches!(stable, "idle" | "game" | "render" | "video");
    if ac == Some(true) {
        // Keep GPU hints fresh for the controller's five-second window.
        if settled {
            4
        } else {
            3
        }
    } else if settled || percent.is_some_and(|p| p <= 20) {
        6
    } else {
        4
    }
}

/// The query belongs to this single user-mode worker. Dropping the sender
/// cancels the wait and releases the query even if the renderer is parked.
pub fn watch(mut post: impl FnMut(Reading) -> bool + Send + 'static) -> Option<mpsc::Sender<()>> {
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("activity".into())
        .spawn(move || {
            let mut counters = Counters::open();
            let mut load = rimepilot_load::Sampler::default();
            let mut stable = Stable::default();
            load.read();
            let mut insights = insights::Insights::default();
            let mut pace = interval(rimepilot_hardware::system::reported_power(), "");
            loop {
                let delay = Duration::from_secs(u64::from(pace));
                if !matches!(rx.recv_timeout(delay), Err(mpsc::RecvTimeoutError::Timeout)) {
                    break;
                }
                let (window, pid) = crate::foreground::focus();
                let mut name = crate::foreground::basename(pid).unwrap_or_default();
                name.make_ascii_lowercase();
                let g = counters.as_mut().map(|c| c.read(pid)).unwrap_or_default();
                let full = fullscreen(window);
                let cpu = load.read().cpu;
                let kind = classify(&name, full, idle(), cpu, g);
                let now = Instant::now();
                let confirmed = stable.update(kind, now);
                let power = rimepilot_hardware::system::reported_power();
                pace = interval(power, if kind == confirmed { confirmed } else { "" });
                let report = insights.sample(now, cpu, power, pace);
                let sample = Reading {
                    kind: confirmed,
                    report,
                    gpu: g.busy,
                    memory_mib: g.memory_mib,
                    render: g.render,
                    video: g.decode >= 3,
                    protected: name.is_empty()
                        || full
                        || g.decode >= 3
                        || matches!(kind, "game" | "video")
                        || media_player(&name),
                };
                if !post(sample) {
                    break;
                }
            }
        })
        .ok()?;
    Some(tx)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn optional_activity_adapts_to_stable_load_and_maintains_deadlines() {
        assert_eq!(interval((Some(true), Some(15)), "idle"), 4);
        assert_eq!(interval((Some(true), None), "cpu"), 3);
        assert_eq!(interval((Some(false), None), "web"), 4);
        assert_eq!(interval((None, Some(20)), "cpu"), 6);
        for kind in ["game", "video", "render", "idle"] {
            assert_eq!(interval((Some(false), Some(80)), kind), 6);
            assert_eq!(interval((Some(true), Some(80)), kind), 4);
        }
    }
    #[test]
    fn creative_apps_need_foreground_work_and_do_not_masquerade_as_games() {
        let mut g = Graphics { busy: Some(80), render: Some(80), foreground_3d: 78, ..Default::default() };
        assert_eq!(classify("blender.exe", true, false, Some(30), g), "graphics");
        g.foreground_render = 78;
        assert_eq!(classify("blender.exe", true, false, Some(30), g), "render");
        assert_eq!(classify("resolve.exe", false, false, Some(34), g), "render");
        assert_eq!(classify("cargo.exe", false, false, Some(2), Graphics::default()), "everyday");
        assert_eq!(classify("potplayermini64.exe", true, false, Some(20), Graphics { decode: 5, ..g }), "video");
    }
    #[test]
    fn activity_hints_require_foreground_evidence_for_games() {
        let mut g = Graphics { busy: Some(80), render: Some(80), ..Default::default() };
        let check = |name, full, idle, g| classify(name, full, idle, Some(15), g);
        assert_eq!(check("app.exe", true, false, g), "graphics");
        assert_eq!(check("app.exe", false, true, g), "background");
        g.foreground_3d = 70;
        assert_eq!(check("app.exe", true, false, g), "game");
        assert_eq!(check("chrome.exe", true, false, g), "graphics");
        g.decode = 5;
        assert_eq!(check("chrome.exe", true, false, g), "video");
        assert_eq!(classify("code.exe", false, false, Some(71), Graphics::default()), "build");
        assert_eq!(check("code.exe", false, false, Graphics::default()), "code");
        assert_eq!(check("chrome.exe", false, false, Graphics::default()), "web");
        assert_eq!(classify("", false, true, Some(3), Graphics::default()), "everyday");
    }
    #[test]
    fn transient_focus_or_wake_does_not_confirm_a_game() {
        let mut t = Stable::default();
        let at = Instant::now();
        for (sec, activity, expected) in [
            (0, "game", ""),
            (3, "web", ""),
            (6, "web", "web"),
            (9, "game", "web"),
            (20, "game", ""),
            (23, "game", "game"),
        ] {
            assert_eq!(t.update(activity, at + Duration::from_secs(sec)), expected);
        }
    }
}
