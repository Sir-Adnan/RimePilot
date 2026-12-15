#![cfg_attr(not(test), windows_subsystem = "windows")]
//! Native Windows client. Only headless helper roles accept elevation.
mod airflow;
mod backdrop;
mod battery;
mod button;
use rimepilot_control as control;
mod editors;
mod finder;
mod hardware;
#[cfg(test)]
mod page_tests;
mod pages;
mod plot;
mod reminder;
mod ribbon_gl;
use rimepilot_hardware::{broker, wmi};
use session::{commands, flag, Settings, PARKED};
use slint::ComponentHandle;
use std::{cell::Cell, process::ExitCode};

mod desktop;
mod host;
mod login;
mod session;
mod studio;
mod tray;
mod updates;
use std::{cell::RefCell, rc::Rc};

mod diagnostics;
mod history;
mod pacing;
use rimepilot_monitoring as metrics;
mod play;
mod thermal;
slint::include_modules!();

#[derive(Default)]
struct Monitor {
    load: history::History,
    heat: history::History,
    sampler: metrics::Sampler,
}

impl From<metrics::Reading> for Reading {
    fn from(sample: metrics::Reading) -> Self {
        Self {
            cpu: sample.cpu,
            ram: sample.ram,
            capacity: sample.capacity.into(),
            battery: sample.battery,
            ac: sample.ac,
            charging: sample.charging,
        }
    }
}

impl Monitor {
    fn checkpoint(&self, preview: bool) -> serde_json::Value {
        let now = std::time::Instant::now();
        let tick = unsafe { windows::Win32::System::SystemInformation::GetTickCount64() };
        serde_json::json!({"tick":tick,"charts":[self.load.export(now), self.heat.export(now)], "preview":preview})
    }

    fn restore(&mut self, packet: &serde_json::Value) {
        let tick = unsafe { windows::Win32::System::SystemInformation::GetTickCount64() };
        let Some(elapsed) = packet["tick"].as_u64().and_then(|t| tick.checked_sub(t)).filter(|n| *n <= 300_000) else {
            return;
        };
        self.load.restore(&packet["charts"][0], elapsed, 100);
        self.heat.restore(&packet["charts"][1], elapsed, 125);
    }

    fn selected(&mut self, ui: &Dashboard) -> &mut history::History {
        if ui.get_thermal() {
            &mut self.heat
        } else {
            &mut self.load
        }
    }
    fn refresh(&mut self, ui: &Dashboard, advance: bool) {
        let history = self.selected(ui);
        let maximum = if ui.get_thermal() { 125 } else { 100 };
        let span = history.extent(ui.get_plot_span());
        ui.set_previous_extent(ui.get_extent());
        ui.set_extent(span);
        ui.set_cpu(history.trace(0, span, maximum));
        ui.set_ram(history.trace(1, span, maximum));
        ui.set_cursor(history.cursor(span));
        ui.set_stride(if advance { history.movement(span) } else { 0. });
        if advance {
            ui.set_sequence(ui.get_sequence().wrapping_add(1));
        }
    }
    fn set_covered(ui: &Dashboard, covered: bool) {
        if ui.get_game_covered() == covered {
            return;
        }
        if covered {
            ui.set_game_heat(ui.get_heat());
        }
        ui.set_game_covered(covered);
        if !covered {
            thermal::publish(ui, ui.get_game_heat());
        }
    }
    fn sample(&mut self, ui: &Dashboard) {
        if ui.get_game_covered() {
            let (cpu, ram) = self.sampler.load_only();
            self.load.append(cpu, ram);
            ui.set_game_sample(Reading { cpu, ram, battery: -1, ac: -1, ..Default::default() });
            return;
        }
        let reading = Reading::from(self.sampler.read());
        self.load.append(reading.cpu, reading.ram);
        if reading != ui.get_data() {
            ui.set_data(reading);
        }
        ui.invoke_battery_tick();
        if ui.get_page() == 0 && !ui.get_thermal() && !ui.get_covered() {
            self.refresh(ui, true);
        }
    }
}

fn connect(ui: &Dashboard) -> Rc<RefCell<Monitor>> {
    // Both dashboard fans and the cooling map share one texture. Decode
    // lazily so other windows and non-Smooth modes never allocate it.
    let fan = std::cell::OnceCell::new();
    ui.global::<Motion>().on_impeller(move || {
        fan.get_or_init(|| {
            let bytes = include_bytes!(concat!(env!("OUT_DIR"), "/impeller.rgba"));
            let pixels = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(bytes.as_slice(), 384, 384);
            slint::Image::from_rgba8_premultiplied(pixels)
        })
        .clone()
    });
    ui.global::<Finder>().on_search(finder::search);
    ui.global::<Motion>()
        .on_stroke(|line, area, w, h, dpi, span, max, tone| plot::stroke((line, area), w, h, dpi, span, max, tone));
    ui.global::<Motion>().on_ribbon(airflow::ribbon);
    ui.global::<Motion>().on_duty_ring(thermal::duty_ring());
    ui.on_font_license(|| {
        concat!(
            "Ario\nCopyright 2026 The Ario Project Authors (https://github.com/MohamadDarvishi/Ario)\n",
            include_str!("../../../assets/fonts/Ario-OFL.txt"),
            "\n\nChakra Petch\n",
            include_str!("../../../assets/fonts/OFL.txt")
        )
        .into()
    });
    let monitor = Rc::new(RefCell::new(Monitor::default()));
    let weak = ui.as_weak();
    let state = monitor.clone();
    // Warm up the normal dashboard before the synthetic covered interval.
    let cover_after =
        (flag("--benchmark") && flag("--inspect") && flag("--simulate-cover")).then(std::time::Instant::now);
    ui.on_sample(move || {
        if let Some(ui) = weak.upgrade() {
            let simulated = cover_after.is_some_and(|t| t.elapsed().as_secs() >= 2);
            Monitor::set_covered(&ui, !ui.get_quick() && (simulated || play::obscured(&ui)));
            state.borrow_mut().sample(&ui);
        }
    });

    let weak = ui.as_weak();
    let state = monitor.clone();
    ui.on_record_heat(move || {
        if let Some(ui) = weak.upgrade().filter(|ui| !ui.get_paused()) {
            let heat = if ui.get_game_covered() { ui.get_game_heat() } else { ui.get_heat() };
            let mut monitor = state.borrow_mut();
            monitor.heat.append(heat.cpu, heat.gpu);
            if ui.get_thermal() && ui.get_page() == 0 && !ui.get_covered() && !ui.get_game_covered() {
                monitor.refresh(&ui, true);
            }
        }
    });
    let weak = ui.as_weak();
    ui.on_range(move |seconds| {
        if let Some(ui) = weak.upgrade() {
            ui.set_span(seconds);
            publish(&ui);
            ui.invoke_navigate(ui.get_page());
        }
    });

    let weak = ui.as_weak();
    let state = monitor.clone();
    ui.on_inspect(move |x, pin| {
        if let Some(ui) = weak.upgrade() {
            let cursor = state.borrow_mut().selected(&ui).inspect(x, pin, ui.get_extent());
            if cursor != ui.get_cursor() {
                ui.set_cursor(cursor);
            }
        }
    });

    let weak = ui.as_weak();
    let state = monitor.clone();
    ui.on_step(move |direction| {
        if let Some(ui) = weak.upgrade() {
            ui.set_cursor(state.borrow_mut().selected(&ui).step(direction, ui.get_extent()));
        }
    });

    let weak = ui.as_weak();
    let state = monitor.clone();
    ui.on_refresh_chart(move || {
        if let Some(ui) = weak.upgrade() {
            state.borrow_mut().refresh(&ui, false);
        }
    });
    let weak = ui.as_weak();
    let state = monitor.clone();
    ui.on_reset_history(move || {
        if let Some(ui) = weak.upgrade() {
            *state.borrow_mut() = Monitor::default();
            ui.invoke_refresh_chart();
            if !ui.get_paused() {
                ui.invoke_sample();
            }
        }
    });
    let weak = ui.as_weak();
    ui.on_pause(move |paused| {
        if let Some(ui) = weak.upgrade() {
            if ui.get_paused() == paused {
                return;
            }
            ui.set_paused(paused);
            if paused {
                Monitor::set_covered(&ui, false);
                ui.invoke_reset_history();
            } else {
                ui.invoke_sample();
                ui.invoke_poll_device();
            }
        }
    });
    monitor
}

fn publish(ui: &Dashboard) {
    if flag("--managed") {
        Settings {
            fa: ui.get_fa(),
            motion: ui.get_quality() as u8,
            long: ui.get_span() == 300,
            theme: ui.get_theme() as u8,
            close_tray: ui.get_close_tray(),
            minimize_tray: ui.get_minimize_tray(),
        }
        .publish();
    }
}

fn bind_preferences(ui: &Dashboard) {
    let guide_path = rimepilot_hardware::settings::path()
        .filter(|_| flag("--managed") && !flag("--benchmark") && !flag("--inspect"))
        .map(|p| p.with_file_name("slint-welcome-v1"));
    ui.set_welcome(false);
    let weak = ui.as_weak();
    ui.on_park_preference(move || {
        if let Some(ui) = weak.upgrade() {
            ui.set_minimize_tray(!ui.get_minimize_tray());
            publish(&ui);
            ui.invoke_navigate(ui.get_page());
        }
    });
    let weak = ui.as_weak();
    ui.on_dismiss_guide(move |page| {
        let Some(ui) = weak.upgrade() else { return };
        ui.set_welcome(false);
        if matches!(page, 0 | 4) {
            ui.invoke_navigate(page);
        }
        if let Some(path) = &guide_path {
            if std::fs::create_dir_all(path.parent().unwrap()).and_then(|_| std::fs::write(path, b"1")).is_err() {
                hardware::save_error(&ui);
            }
        }
    });
    let weak = ui.as_weak();
    ui.on_palette(move |n| {
        if let Some(ui) = weak.upgrade().filter(|_| (0..7).contains(&n)) {
            studio::preset(&ui, n);
        }
    });
    let weak = ui.as_weak();
    ui.on_language(move || {
        if let Some(ui) = weak.upgrade() {
            ui.set_fa(!ui.get_fa());
            ui.invoke_navigate(ui.get_page());
            publish(&ui);
        }
    });
    let weak = ui.as_weak();
    ui.on_motion(move |quality| {
        if let Some(ui) = weak.upgrade() {
            if !(0..=2).contains(&quality) {
                return;
            }
            ui.set_quality(quality);
            ui.invoke_navigate(ui.get_page());
            publish(&ui);
        }
    });
}

fn quit() {
    let _ = slint::quit_event_loop();
}

// Once after OpenGL setup, let Windows decommit unused LFH caches. Don't
// evict live pages or touch the working set during a transition.
fn release_startup_scratch(ui: &Dashboard) {
    use windows::Win32::System::{
        Memory::{HeapOptimizeResources, HeapSetInformation},
        SystemServices::{HEAP_OPTIMIZE_RESOURCES_CURRENT_VERSION, HEAP_OPTIMIZE_RESOURCES_INFORMATION},
    };
    let weak = ui.as_weak();
    slint::Timer::single_shot(std::time::Duration::from_millis(1800), move || {
        if weak.upgrade().is_some_and(|ui| !ui.window().has_active_animations()) {
            let options =
                HEAP_OPTIMIZE_RESOURCES_INFORMATION { Version: HEAP_OPTIMIZE_RESOURCES_CURRENT_VERSION, Flags: 0 };
            // SAFETY: options has the exact size and layout expected by this
            // operation. A null handle limits it to this process's LFH heaps.
            unsafe {
                let _ = HeapSetInformation(
                    None,
                    HeapOptimizeResources,
                    Some((&raw const options).cast()),
                    size_of_val(&options),
                );
            }
        }
    });
}

fn dashboard() -> Result<ExitCode, Box<dyn std::error::Error>> {
    let skia = flag("--skia");
    let name = if skia { "skia" } else { "femtovg" };
    let selector = slint::BackendSelector::new().backend_name("winit".into()).renderer_name(name.into());
    if skia { selector.require_d3d() } else { selector.require_opengl() }.select()?;
    // A blank surface of identical dimensions isolates backend setup from dashboard work.
    if flag("--benchmark") && flag("--render-probe") {
        slint::slint! {
            #[edition = "1.19"]
            export component Probe inherits Window {
                title: "RimePilot • Slint";
                no-frame: true;
                preferred-width: 1060px;
                preferred-height: 700px;
                background: #171721;
            }
        }
        let probe = Probe::new()?;
        probe.show()?;
        commands(|_| {
            quit();
            false
        });
        slint::run_event_loop_until_quit()?;
        return Ok(ExitCode::SUCCESS);
    }
    let ui = Dashboard::new()?;
    let probe = flag("--benchmark") && flag("--inspect") && flag("--motion-probe");
    if probe && flag("--fan-probe") {
        ui.set_fan_probe(true);
        eprintln!("fans: simulated RPM");
    }
    // The D3D renderer accepts a notifier but does not publish GL frame events.
    if !skia {
        ribbon_gl::attach(&ui, probe, !flag("--cpu-wave"));
    }
    let prefs = Settings::parse();
    ui.set_theme(prefs.theme.into());
    ui.set_close_tray(prefs.close_tray);
    ui.set_minimize_tray(prefs.minimize_tray);
    ui.set_version(env!("CARGO_PKG_VERSION").into());
    ui.set_renderer(if skia { "Skia".into() } else { "FemtoVG".into() });
    ui.set_fa(prefs.fa);
    ui.set_quality(prefs.motion.into());
    ui.set_span(if prefs.long { 300 } else { 60 });
    ui.set_can_hide(flag("--tray-ready"));
    let monitor = connect(&ui);
    studio::attach(&ui);
    editors::attach(&ui);
    let control = hardware::attach(&ui, monitor.clone());
    let playing = play::attach(&ui);
    bind_preferences(&ui);
    let saved = desktop::bind(&ui);
    hardware::access::first_run(&ui);
    let parked = Rc::new(Cell::new(false));
    let hide = parked.clone();
    let weak = ui.as_weak();
    ui.on_to_tray(move || {
        if let Some(ui) = weak.upgrade().filter(|ui| ui.get_can_hide()) {
            publish(&ui);
            desktop::save(&ui);
            if keep_renderer(&ui) {
                ui.invoke_pause(true);
                if ui.hide().is_err() {
                    ui.invoke_pause(false);
                }
                session::notify(session::RESIDENT);
                return;
            }
            hide.set(true);
            quit();
        }
    });
    let weak = ui.as_weak();
    ui.on_exit_app(move || {
        if let Some(ui) = weak.upgrade().filter(|ui| ui.get_close_tray() && ui.get_can_hide()) {
            ui.invoke_to_tray();
        } else {
            quit();
        }
    });
    let weak = ui.as_weak();
    ui.window().on_close_requested(move || {
        if let Some(ui) = weak.upgrade() {
            ui.invoke_exit_app();
        }
        slint::CloseRequestResponse::KeepWindowShown
    });
    ui.invoke_sample();
    ui.invoke_poll_device();
    desktop::initialize(&ui, saved);
    backdrop::show(&ui)?;
    let _replay = (probe && !skia && flag("--motion-replay")).then(|| pacing::replay(&ui));
    // Bound the reveal even when an accepted notifier never delivers a frame.
    let launch = ui.as_weak();
    slint::Timer::single_shot(std::time::Duration::from_millis(if skia { 90 } else { 1000 }), move || {
        if let Some(ui) = launch.upgrade().filter(|ui| !ui.get_launched()) {
            ui.set_launched(true);
        }
    });
    release_startup_scratch(&ui);
    if flag("--managed") {
        let weak = ui.as_weak();
        session::listen(move |code, packet| {
            if let Some(packet) = packet {
                return control.send(packet).is_ok() && weak.upgrade_in_event_loop(|ui| ui.invoke_receive()).is_ok();
            }
            weak.upgrade_in_event_loop(move |ui| match code {
                b'h' => ui.invoke_to_tray(),
                b's' | b'p' | b't' => {
                    if code == b't'
                        && ui.window().is_visible()
                        && desktop::handle(&ui).is_some_and(|hwnd| unsafe {
                            windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() == hwnd
                        })
                        && !ui.window().is_minimized()
                        && ui.get_can_hide()
                    {
                        ui.invoke_to_tray();
                        return;
                    }
                    ui.window().set_minimized(false);
                    let _ = backdrop::show(&ui);
                    ui.invoke_pause(false);
                    if code != b't' {
                        ui.invoke_panel(code == b'p');
                    }
                    if let Some(hwnd) = desktop::handle(&ui) {
                        unsafe {
                            let _ = windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow(hwnd);
                        }
                    }
                }
                b'r' => {
                    ui.invoke_resume_device();
                    if flag("--benchmark") {
                        session::notify(session::RESUMED);
                    }
                }
                b'!' => hardware::save_error(&ui),
                b'0'..=b'3' => {
                    ui.set_reminder(i32::from(code - b'0'));
                    ui.set_alert_pending(false);
                }
                b'?' => {
                    ui.set_alert_pending(false);
                    ui.set_alert_error(true);
                }
                b'K' | b'k' | b'X' => {
                    ui.set_predator(i32::from(code == b'K'));
                    if ui.get_page() == 5 {
                        ui.invoke_navigate(5);
                    }
                    if code == b'X' {
                        ui.set_notice(
                            if ui.get_fa() {
                                "تغییر وضعیت کلید ممکن نشد"
                            } else {
                                "Could not change the PredatorSense shortcut"
                            }
                            .into(),
                        );
                    }
                }
                b'+' | b'-' => {
                    ui.set_can_hide(code == b'+');
                    if code == b'-' && !ui.window().is_visible() {
                        let _ = backdrop::show(&ui);
                        ui.invoke_pause(false);
                    }
                }
                _ => quit(),
            })
            .is_ok()
                && code != b'q'
        });
    }
    let result = slint::run_event_loop_until_quit();
    playing.borrow_mut().shutdown();
    result?;
    desktop::save(&ui);
    ui.hide()?;
    // Must be the final message, after all fallible UI teardown. The host
    // also checks EOF and the actual process exit status before retaining it.
    if parked.get() && ui.get_workspace().live {
        let data = monitor.borrow().checkpoint(ui.global::<Gaming>().get_mode() == 1);
        if !session::send_frame(session::DETACH, &data) {
            return Err("Could not hand off the control session".into());
        }
    }
    Ok(if parked.get() { ExitCode::from(PARKED) } else { ExitCode::SUCCESS })
}

fn keep_renderer(ui: &Dashboard) -> bool {
    let workspace = ui.get_workspace();
    workspace.pending
        || ui.global::<Play>().get_enabled()
        || ui.get_limit_busy()
        || (workspace.live && (ui.get_access() != 0 || ui.get_control_busy()))
}

fn initialize_com() {
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    wmi::init_security();
}

fn main() -> Result<ExitCode, Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.iter().any(|a| rimepilot_hardware::charge::Request::parse(a).is_some()) {
        let [role, pid] = &args[..] else { return Ok(ExitCode::FAILURE) };
        let Some(request) = rimepilot_hardware::charge::Request::parse(role) else { return Ok(ExitCode::FAILURE) };
        let Some(pid) = pid.to_str().and_then(|s| s.parse().ok()) else { return Ok(ExitCode::FAILURE) };
        initialize_com();
        return Ok(ExitCode::from(u8::from(!rimepilot_hardware::charge::serve(request, pid))));
    }
    if args.iter().any(|a| a == "--hardware") {
        return Ok(ExitCode::FAILURE);
    }
    if args.iter().any(|a| a == "--sensors" || a == "--frames" || a == "--portable-control") {
        let [role, pid] = &args[..] else { return Ok(ExitCode::FAILURE) };
        if role != "--sensors" && role != "--frames" && role != "--portable-control" {
            return Ok(ExitCode::FAILURE);
        }
        let Some(pid) = pid.to_str().and_then(|s| s.parse().ok()) else { return Ok(ExitCode::FAILURE) };
        initialize_com();
        if role == "--frames" {
            return Ok(if play::serve(pid).is_ok() { ExitCode::SUCCESS } else { ExitCode::FAILURE });
        }
        let code = if role == "--portable-control" { broker::portable_control(pid) } else { broker::sensors(pid) };
        return Ok(ExitCode::from(code as u8));
    }
    if !broker::standard_user() {
        // A GUI-subsystem executable has no visible stderr when opened from Explorer.
        if !flag("--dashboard") && !flag("--benchmark") {
            use windows::{
                core::w,
                Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONINFORMATION, MB_OK, MB_SETFOREGROUND},
            };
            unsafe {
                MessageBoxW(None,w!("Open RimePilot normally. Select Enable full control in the dashboard. The portable edition asks for approval there.\n\nبرنامه را به‌صورت عادی باز کنید. برای دسترسی مدیر در نسخهٔ قابل‌حمل، فعال‌سازی کنترل کامل را در داشبورد انتخاب کنید."),w!("RimePilot"), MB_OK|MB_ICONINFORMATION|MB_SETFOREGROUND);
            }
        }
        return Ok(ExitCode::FAILURE);
    }
    if args.first().is_some_and(|a| a == "--validate-hardware") {
        let elevated_reads = match args.as_slice() {
            [_] => false,
            [_, option] if option == "--read-sensors" => true,
            _ => return Ok(ExitCode::FAILURE),
        };
        initialize_com();
        return Ok(diagnostics::validation::run(elevated_reads));
    }
    if args.first().is_some_and(|a| a == "--compatibility") {
        if args.len() != 1 {
            return Ok(ExitCode::FAILURE);
        }
        initialize_com();
        return Ok(diagnostics::validation::compatibility());
    }
    if args.first().is_some_and(|a| a == "--identify") {
        return Ok(diagnostics::identify());
    }
    if args.first().is_some_and(|a| a == "--status") {
        initialize_com();
        return Ok(diagnostics::status(args.get(1)));
    }
    if flag("--skia") && !cfg!(feature = "skia") {
        return Err("Skia renderer not built".into());
    }
    if flag("--dashboard") {
        initialize_com();
        return dashboard();
    }
    host::run()?;
    Ok(ExitCode::SUCCESS)
}

#[test]
#[ignore = "requires a Windows desktop and OpenGL"]
fn dashboard_pointer_and_navigation() {
    use slint::{platform::WindowEvent, LogicalPosition, LogicalSize};
    slint::BackendSelector::new()
        .backend_name("winit".into())
        .renderer_name("femtovg".into())
        .require_opengl()
        .select()
        .unwrap();
    let ui = Dashboard::new().unwrap();
    let monitor = connect(&ui);
    studio::attach(&ui);
    editors::attach(&ui);
    hardware::attach(&ui, monitor);
    let _playing = play::attach(&ui);
    ui.invoke_sample();
    ui.window().dispatch_event(WindowEvent::Resized { size: LogicalSize::new(1060., 700.) });
    assert!(ui.get_smooth());
    let seq = ui.get_sequence();
    let mut history = Monitor::default();
    let before = ui.get_data();
    let original = ui.get_heat();
    Monitor::set_covered(&ui, true);
    let mut hidden = thermal::Sensors::default();
    hidden.packet(&ui, &serde_json::json!({"samples":[66,59,48,3100,3400,2950],"duty":[35,41,32]}));
    assert_eq!(ui.get_game_heat().cpu_rpm, 3100);
    assert_eq!(ui.get_heat(), original);
    history.sample(&ui);
    assert_eq!(ui.get_sequence(), seq);
    assert_eq!(ui.get_data(), before);
    assert!(ui.get_game_sample().ram >= 0);
    assert!(ui.get_game_sample().capacity.is_empty());
    assert_eq!(ui.get_game_sample().ac, -1);
    Monitor::set_covered(&ui, false);
    assert_eq!(ui.get_heat().gpu_rpm, 3400);
    hidden.invalidate(&ui);
    history.sample(&ui);
    assert!(ui.get_sequence() > seq);
    assert!(!ui.get_data().capacity.is_empty());
    assert!(ui.invoke_font_license().contains("Chakra Petch"));
    assert!(!ui.get_cursor().active);
    for quality in [0, 1, 2] {
        ui.set_quality(quality);
        for (x, y, active) in [(255., 610., true), (285., 630., true), (300., 350., false), (890., 544., false)] {
            ui.window().dispatch_event(WindowEvent::PointerMoved { position: LogicalPosition::new(x, y) });
            slint::platform::update_timers_and_animations();
            assert_eq!(ui.get_cursor().active, active);
        }
    }
    ui.set_quality(2);
    for (fa, x) in [(false, 248.), (true, 808.)] {
        ui.set_fa(fa);
        ui.window().dispatch_event(WindowEvent::PointerMoved { position: LogicalPosition::new(x, 610.) });
        slint::platform::update_timers_and_animations();
        assert!(ui.get_cursor().active);
        assert!(!ui.get_cursor().pinned);
        ui.window().dispatch_event(WindowEvent::PointerMoved { position: LogicalPosition::new(12., 100.) });
        slint::platform::update_timers_and_animations();
        assert!(!ui.get_cursor().active);
        for page in 1..=5 {
            ui.invoke_navigate(page);
            slint::platform::update_timers_and_animations();
            assert_eq!(ui.get_page(), page);
            assert!(!ui.get_workspace().live && !ui.get_workspace().can_enable);
            assert!(!ui.get_workspace().heading.is_empty());
        }
        ui.invoke_navigate(0);
        slint::platform::update_timers_and_animations();
    }
    editors::check_drag(&ui);
    bind_preferences(&ui);
    ui.invoke_navigate(0);
    ui.set_can_hide(true);
    let parked = Rc::new(Cell::new(false));
    let selected = parked.clone();
    ui.on_to_tray(move || selected.set(true));
    let click = |x, y| {
        let position = LogicalPosition::new(x, y);
        let button = slint::platform::PointerEventButton::Left;
        for event in [
            WindowEvent::PointerMoved { position },
            WindowEvent::PointerPressed { position, button },
            WindowEvent::PointerReleased { position, button },
        ] {
            ui.window().dispatch_event(event);
            slint::platform::update_timers_and_animations();
        }
    };
    click(260., 610.);
    assert!(ui.get_cursor().pinned);
    click(260., 610.);
    assert!(!ui.get_cursor().pinned);
    use slint::platform::Key;
    let key = |text: slint::SharedString| {
        ui.window().dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        ui.window().dispatch_event(WindowEvent::KeyReleased { text });
        slint::platform::update_timers_and_animations();
    };
    let palette = || {
        ui.window().dispatch_event(WindowEvent::KeyPressed { text: Key::Control.into() });
        key("k".into());
        ui.window().dispatch_event(WindowEvent::KeyReleased { text: Key::Control.into() });
        slint::platform::update_timers_and_animations();
    };
    for (fa, x) in [(false, 875.), (true, 205.)] {
        ui.set_fa(fa);
        click(x, 600.);
        assert!(ui.get_care_open() && ui.get_covered());
        assert!(ui.get_inspecting() && !ui.get_candidate());
        assert_eq!(ui.get_battery_chart(), 0);
        for chart in [1, 2, 0] {
            let x = 213. + 116. * chart as f32;
            click(if fa { 1060. - x } else { x }, 354.);
            assert_eq!(ui.get_battery_chart(), chart);
        }
        ui.invoke_charge_limit(1);
        ui.invoke_set_reminder(2);
        assert!(!ui.get_limit_busy() && !ui.get_alert_pending());
        key(Key::Escape.into());
        assert!(!ui.get_care_open() && !ui.get_covered());
    }
    ui.set_fa(false);
    palette();
    assert!(ui.get_commands_open() && ui.get_covered());
    key(Key::DownArrow.into());
    key(Key::Return.into());
    assert!(ui.get_analysis() && !ui.get_commands_open());
    click(530., 143.);
    assert!(ui.get_compare_halves());
    for seconds in [24, 12, 12] {
        ui.window().dispatch_event(WindowEvent::PointerScrolled {
            position: LogicalPosition::new(521., 345.),
            delta_x: 0.,
            delta_y: 24.,
        });
        slint::platform::update_timers_and_animations();
        assert_eq!(ui.get_plot_span(), seconds);
        assert_eq!(ui.get_span(), 60);
    }
    click(540., 300.);
    assert!(ui.get_cursor().pinned);
    key(Key::Escape.into());
    assert!(!ui.get_cursor().pinned && ui.get_analysis());
    key(Key::Escape.into());
    assert!(!ui.get_analysis());
    click(695., 25.);
    assert!(ui.get_commands_open());
    for c in ["f", "p", "s"] {
        key(c.into());
    }
    key(Key::Return.into());
    assert_eq!(ui.get_page(), 2);
    assert!(ui.global::<Play>().get_open());
    ui.global::<Play>().set_open(false);
    ui.invoke_navigate(0);
    ui.set_access(1);
    slint::platform::update_timers_and_animations();
    palette();
    assert!(!ui.get_commands_open());
    ui.set_access(0);
    slint::platform::update_timers_and_animations();
    click(716., 26.);
    click(707., 112.);
    assert_eq!(ui.get_quality(), 1);
    ui.set_quality(2);
    let mut sensors = thermal::Sensors::default();
    sensors.packet(&ui, &serde_json::json!({"samples":[72,60,54,3001,4310,2900],"duty":[35,41,32]}));
    assert_eq!(ui.get_heat().cpu_duty, 35);
    assert_eq!(ui.get_heat().gpu_rpm, 4310);
    sensors.receive(&ui, 67);
    assert_eq!(ui.get_heat().gpu, 60);
    click(125., 457.);
    assert!(ui.get_expanded() && ui.get_thermal());
    assert_eq!(ui.get_cpu().peak, 72);
    click(636., 510.);
    assert_eq!(ui.get_span(), 300);
    sensors.packet(&ui, &serde_json::json!({"samples":[0,255,null,99999,null,null],"duty":[255,null,null]}));
    sensors.receive(&ui, 67);
    let heat = ui.get_heat();
    assert_eq!((heat.cpu, heat.gpu, heat.cpu_rpm, heat.cpu_duty, heat.windows), (-1, 67, -1, -1, true));
    click(625., 28.);
    assert_eq!(ui.get_page(), 5);
    click(600., 190.);
    assert_eq!(ui.get_theme(), 1);
    click(908., 263.);
    assert_eq!(ui.global::<Studio>().get_sheet(), 2);
    ui.global::<Studio>().set_sheet(0);
    slint::platform::update_timers_and_animations();
    click(835., 26.);
    assert!(ui.get_fa());
    click(905., 26.);
    assert!(parked.get());
    ui.invoke_navigate(0);
    ui.set_thermal(false);
    ui.invoke_sample();
    ui.invoke_inspect(1., true);
    assert!(ui.get_cursor().pinned);
    ui.set_turbo_ready(true);
    ui.invoke_resume_device();
    assert_eq!(ui.get_data().cpu, -1);
    assert_eq!(ui.get_heat().gpu, -1);
    assert!(!ui.get_turbo_ready() && !ui.get_cursor().active);
    assert!(!ui.get_workspace().live && !ui.get_workspace().can_enable);
    ui.invoke_pause(true);
    ui.invoke_resume_device();
    assert!(ui.get_paused());
    assert_eq!(ui.get_ram().peak, -1);
    ui.invoke_pause(false);
    assert_eq!(ui.get_data().cpu, -1);
    assert!(ui.get_ram().peak >= 0);
    thermal::check_late_reading(&ui);

    // Exercise the real Slint hit targets. Only the displayed eligibility is
    // simulated. The Rust bridge is unmanaged and cannot start either helper.
    for (fa, x, cancel) in [(false, 809., 528.), (true, 251., 532.)] {
        ui.set_fa(fa);
        let mut view = ui.get_workspace();
        view.can_enable = true;
        view.can_read = true;
        ui.set_workspace(view);
        click(x, 254.);
        assert_eq!(ui.get_access(), 1);
        ui.invoke_sample();
        assert!(ui.get_data().ram >= 0);
        click(cancel, 507.);
        assert_eq!(ui.get_access(), 0);
        click(if fa { 391. } else { 669. }, 254.);
        assert_eq!(ui.get_access(), 2);
        click(25., 370.);
        assert_eq!(ui.get_access(), 0);
        ui.invoke_navigate(4);
        slint::platform::update_timers_and_animations();
        click(if fa { 565. } else { 530. }, 255.);
        assert_eq!(ui.get_access(), 5);
        assert!(ui.get_report().contains("features"));
        click(18., 120.);
        assert_eq!(ui.get_access(), 0);
        assert_eq!(ui.get_support_tab(), 0);
        click(if fa { 370. } else { 690. }, 318.);
        assert_eq!(ui.get_support_tab(), 1);
        click(if fa { 160. } else { 900. }, 318.);
        assert_eq!(ui.get_support_tab(), 2);
        click(if fa { 160. } else { 900. }, 255.);
        assert!(ui.get_care_open());
        key(Key::Escape.into());
        assert!(!ui.get_care_open());
        ui.invoke_navigate(0);
        slint::platform::update_timers_and_animations();
        assert_eq!(ui.get_support_tab(), 0);
    }
    // Check release hit targets without constructing a client or prompting for UAC.
    let releases = Rc::new(Cell::new(0));
    let observed = releases.clone();
    ui.on_release_device(move || observed.set(observed.get() + 1));
    for (fa, x) in [(false, 809.), (true, 251.)] {
        ui.set_fa(fa);
        let mut view = ui.get_workspace();
        view.live = true;
        view.busy = true;
        ui.set_workspace(view.clone());
        click(x, 254.);
        let before = releases.get();
        view.busy = false;
        ui.set_workspace(view);
        click(x, 254.);
        assert_eq!(releases.get(), before + 1);
    }
    assert_eq!(releases.get(), 2);

    // Drive both directions of the startup selector without touching HKCU.
    let saved = Rc::new(Cell::new(-1));
    let observed = saved.clone();
    ui.on_save_login(move |mode| observed.set(mode));
    for fa in [false, true] {
        ui.set_login(0);
        ui.set_fa(fa);
        ui.invoke_navigate(5);
        slint::platform::update_timers_and_animations();
        click(if fa { 305. } else { 755. }, 100.);
        assert_eq!(ui.get_access(), 6);
        ui.set_service_status("ready".into());
        ui.set_scanning(false);
        slint::platform::update_timers_and_animations();
        saved.set(-1);
        click(530., 397.);
        assert_eq!(saved.get(), -1);
        click(if fa { 356. } else { 704. }, 540.);
        assert_eq!(saved.get(), 2);
        click(if fa { 420. } else { 640. }, 397.);
        click(if fa { 356. } else { 704. }, 540.);
        assert_eq!(saved.get(), 3);
        click(if fa { 310. } else { 750. }, 397.);
        click(if fa { 356. } else { 704. }, 540.);
        assert_eq!(saved.get(), 4);
        key(Key::Escape.into());
        assert_eq!(ui.get_access(), 0);
        ui.set_service_status("ready".into());
        ui.set_access(1);
        slint::platform::update_timers_and_animations();
        assert_eq!(ui.get_access(), 1);
        key(Key::Escape.into());
        assert_eq!(ui.get_access(), 0);
        ui.set_scanning(false);
    }
    // The first-run choice remains a draft until the primary action.
    let setup = Rc::new(Cell::new((-1, -1)));
    let chosen = setup.clone();
    ui.on_finish_setup(move |profile, mode| chosen.set((profile, mode)));
    for fa in [false, true] {
        ui.set_fa(fa);
        let mut view = ui.get_workspace();
        view.can_enable = true;
        ui.set_workspace(view);
        ui.set_competing("".into());
        ui.set_service_status("ready".into());
        ui.set_login(0);
        ui.set_access(7);
        slint::platform::update_timers_and_animations();
        click(if fa { 375. } else { 680. }, 567.);
        assert_eq!(setup.get(), (1, 0));
        click(if fa { 326. } else { 734. }, 444.);
        click(if fa { 348. } else { 712. }, 305.);
        assert_eq!(setup.get(), (1, 0));
        click(if fa { 375. } else { 680. }, 567.);
        assert_eq!(setup.get(), (2, 4));
        ui.set_access(0);
        // Force Slint to remove the conditional component before opening a fresh sheet.
        ui.window().dispatch_event(WindowEvent::PointerMoved { position: LogicalPosition::new(1., 1.) });
        slint::platform::update_timers_and_animations();
        ui.set_service_status("portable".into());
        ui.set_access(7);
        slint::platform::update_timers_and_animations();
        click(if fa { 326. } else { 734. }, 444.);
        click(if fa { 375. } else { 680. }, 567.);
        assert_eq!(setup.get(), (1, 0));
        ui.set_competing("Another utility".into());
        click(if fa { 375. } else { 680. }, 567.);
        assert_eq!(setup.get(), (0, 0));
        ui.set_service_status("ready".into());
        click(530., 444.);
        click(if fa { 375. } else { 680. }, 567.);
        assert_eq!(setup.get(), (0, 0));
        ui.set_access(0);
        // Force Slint to remove the conditional component before opening a fresh sheet.
        ui.window().dispatch_event(WindowEvent::PointerMoved { position: LogicalPosition::new(1., 1.) });
        slint::platform::update_timers_and_animations();
    }
    // Recheck the Rust-side inspection gate even if stale UI data offered a button.
    ui.show().unwrap();
    ui.invoke_navigate(0);
    for kind in [1, 2] {
        ui.set_scanning(false);
        ui.set_access(kind);
        ui.invoke_confirm_access();
        assert_eq!(ui.get_access(), 0);
        assert!(!ui.get_workspace().pending && !ui.get_workspace().live);
    }
    // Exercise the mirrored dashboard link and return without a hardware session.
    ui.set_triton_map(true);
    for fa in [false, true] {
        ui.set_fa(fa);
        slint::platform::update_timers_and_animations();
        click(if fa { 98. } else { 962. }, 198.);
        assert_eq!(ui.get_page(), 2);
        click(if fa { 222. } else { 838. }, 289.);
        assert_eq!(ui.get_page(), 0);
        // Exercise the confirmed cooling shortcut using presentation data only.
        let saved = ui.get_workspace();
        let mut mock = saved.clone();
        mock.live = true;
        mock.independent_cooling = true;
        mock.fallback = false;
        ui.set_workspace(mock);
        ui.global::<Gaming>().set_mode(2);
        ui.global::<Gaming>().set_cooling("gpu-rise".into());
        assert_eq!(ui.global::<Gaming>().invoke_fan_label(fa), if fa { "رشد دمای گرافیک" } else { "GPU heating up" });
        ui.global::<Gaming>().set_cooling("".into());
        ui.global::<Gaming>().set_after_game(true);
        assert_eq!(ui.global::<Gaming>().invoke_fan_label(fa), if fa { "پس از بازی" } else { "Post-game cooling" });
        slint::platform::update_timers_and_animations();
        click(if fa { 111. } else { 949. }, 139.);
        assert_eq!(ui.get_page(), 1);
        ui.global::<Gaming>().set_after_game(false);
        ui.global::<Gaming>().set_mode(0);
        ui.set_workspace(saved);
        ui.invoke_navigate(0);
    }
    ui.set_triton_map(false);
    ui.set_fa(false);
    ui.invoke_navigate(2);
    let games = ui.global::<Gaming>();
    assert!(games.get_local());
    assert_eq!(games.get_display_mask(), 0);
    assert_eq!(games.get_priority(), 0);
    assert_eq!(games.invoke_delay(1, true), 45);
    assert_eq!(games.invoke_delay(2, false), 6);
    for fa in [false, true] {
        ui.set_fa(fa);
        slint::platform::update_timers_and_animations();
        for (x, expected) in [(515., 1), (884., 2), (700., 0)] {
            click(if fa { 1060. - x } else { x }, 390.);
            assert_eq!(games.get_priority(), expected, "priority button, Persian={fa}");
        }
    }
    ui.set_fa(false);
    for n in [1, 2, 3, -1] {
        games.invoke_prefer(n);
    }
    assert_eq!(games.get_priority(), 2);
    for index in [0, 1, 2, -1, 3] {
        games.invoke_toggle_display(index);
    }
    assert_eq!(games.get_display_mask(), 7);
    // A fresh setup can preview AutoPilot without any game or setup step.
    assert!(games.get_battery());
    slint::platform::update_timers_and_animations();
    click(565., 289.);
    assert_eq!(games.get_mode(), 1);
    let saved_reason = games.get_reason();
    games.set_reason("thermal".into());
    assert_eq!(games.invoke_power_label("balanced".into(), false), "Eco");
    assert_eq!(games.invoke_power_label("balanced".into(), true), "اقتصادی");
    games.set_mode(2);
    assert_eq!(games.invoke_power_label("balanced".into(), false), "Balanced");
    assert_eq!(games.invoke_power_label("auto".into(), true), "پیش‌فرض");
    assert_eq!(games.invoke_power_label("manual".into(), false), "Manual");
    assert_eq!(games.invoke_outcome("unknown".into(), false), "Unknown");
    games.set_mode(1);
    games.set_reason(saved_reason);
    games.invoke_prefer(0);
    assert_eq!(games.get_priority(), 2);
    assert_eq!(slint::Model::row_count(&games.get_decisions()), 1);
    games.invoke_toggle_display(0);
    assert_eq!(games.get_display_mask(), 7);
    games.set_activity("render".into());
    assert_eq!(games.invoke_activity_title(false), "Creative workload");
    assert_eq!(games.invoke_activity_title(true), "پردازش سه‌بعدی");
    let stats: SessionStats = control::activity::Report {
        seconds: 420,
        light: 22,
        heavy: 41,
        light_seconds: 92,
        heavy_seconds: 172,
        pace: 6,
        drain: Some(36),
        fast: true,
    }
    .into();
    games.set_stats(stats);
    assert_eq!(games.get_stats().heavy_seconds, 172);
    assert_eq!(games.get_stats().drain, 36);
    games.set_activity("game".into());
    games.set_gpu(73);
    games.set_vram(3456);
    assert_eq!(games.invoke_activity_title(false), "Likely gaming");
    assert_eq!(games.invoke_activity_title(true), "احتمال اجرای بازی");
    slint::platform::update_timers_and_animations();
    assert!(matches!(games.get_reason().as_str(), "standby" | "power"));
    click(565., 289.);
    assert_eq!(games.get_mode(), 0);
    assert_eq!(games.get_stats().seconds, 0);
    assert!(!games.get_stats().fast);
    assert!(games.get_activity().is_empty() && games.get_gpu() == -1 && games.get_vram() == -1);
    games.invoke_configure(true, 86);
    assert!(games.get_battery() && games.get_threshold() == 0);
    games.invoke_configure(true, 85);
    assert_eq!(games.get_display_mask(), 7);
    assert!(games.get_battery() && games.get_threshold() == 85);
    games.invoke_switch_mode(1);
    assert_eq!(games.get_mode(), 1);
    assert!(matches!(games.get_reason().as_str(), "standby" | "power"));
    games.invoke_configure(false, 0);
    assert!(games.get_battery() && games.get_threshold() == 85);
    assert!(!games.invoke_edit(-1, "Game.exe".into(), false));
    games.invoke_switch_mode(0);
    assert!(games.get_reason().is_empty());
    assert_eq!(slint::Model::row_count(&games.get_decisions()), 0);
    games.invoke_configure(true, 90);
    assert!(games.invoke_edit(-1, "Mock.exe".into(), false));
    games.invoke_configure(false, 90);
    assert!(games.invoke_edit(0, "toggle".into(), false));
    assert_eq!(games.get_portable(), r#"[["Mock.exe","eco"]]"#);
    assert!(!games.invoke_edit(-1, "mock.EXE".into(), true));
    assert!(!games.invoke_edit(-2, r#"[["mock.exe","turbo"]]"#.into(), false));
    assert!(games.invoke_edit(-2, r#"[["another.exe","eco"]]"#.into(), false));
    assert_eq!(games.get_threshold(), 90);
    assert!(!games.get_battery());
    games.invoke_prefer(0);
    assert_eq!(games.get_priority(), 2);
    games.invoke_switch_mode(2);
    games.invoke_toggle_keys();
    assert_eq!(games.get_mode(), 0);
    assert!(!games.get_keys());
    games.invoke_switch_mode(1);
    assert_eq!(games.get_mode(), 1);
    let play = ui.global::<Play>();
    slint::platform::update_timers_and_animations();
    click(916., 104.);
    assert!(play.get_open());
    click(922., 194.);
    assert!(play.get_enabled() && !play.get_can_request());
    play.invoke_tick();
    assert!(!play.get_tracking());
    play.invoke_action(2);
    assert_eq!(play.get_status(), 0);
    click(949., 506.);
    assert_eq!(play.get_corner(), 3);
    play.set_report(play::sample_report());
    slint::platform::update_timers_and_animations();
    click(945., 344.);
    click(965., 301.);
    click(965., 301.);
    ui.set_fa(true);
    slint::platform::update_timers_and_animations();
    click(470., 460.);
    assert_eq!(play.get_layout(), 0);
    ui.set_fa(false);
    games.invoke_switch_mode(0);
    assert_eq!(games.get_mode(), 0);
    assert!(!play.get_enabled());
    play.set_open(false);

    // Verify the switch separately from the control transport. Turbo must
    // never be replaced by an automatic request.
    let requested = Rc::new(Cell::new(-1));
    let recorded = requested.clone();
    games.on_switch_mode(move |mode| recorded.set(mode));
    ui.window().dispatch_event(WindowEvent::Resized { size: LogicalSize::new(1060., 700.) });
    for fa in [false, true] {
        ui.invoke_navigate(0);
        ui.set_fa(fa);
        let x = if fa { 172. } else { 888. };
        let mut view = ui.get_workspace();
        view.live = true;
        view.pending = false;
        view.busy = false;
        view.profile = "turbo".into();
        ui.set_workspace(view.clone());
        requested.set(-1);
        click(x, 198.);
        assert_eq!(requested.get(), -1);
        view.profile = "auto".into();
        ui.set_workspace(view);
        click(x, 198.);
        assert_eq!(requested.get(), 2);
        games.set_mode(2);
        click(x, 198.);
        assert_eq!(requested.get(), 0);
        games.set_mode(0);
    }
    ui.set_fa(false);
    // Drive the real color picker with a local callback instead of a client.
    ui.invoke_navigate(3);
    let mut view = ui.get_workspace();
    view.live = true;
    view.lighting.palette = 9;
    view.lighting.rows = slint::ModelRc::from([5i32, 6, 7, 8].as_slice());
    ui.set_workspace(view);
    let picked = Rc::new(RefCell::new(None));
    let check = picked.clone();
    ui.on_choose(move |row, n, text| *check.borrow_mut() = Some((row, n, text.to_string())));
    slint::platform::update_timers_and_animations();
    click(620., 362.);
    click(841., 407.);
    click(902., 523.);
    assert_eq!(picked.take(), Some((6, 0, "#FF4958".into())));
    click(570., 460.);
    click(902., 523.);
    let (row, _, code) = picked.take().unwrap();
    assert_eq!(row, 6);
    assert_ne!(code, "#FF4958");
    click(916., 104.);
    click(480., 366.);
    click(899., 632.);
    assert_eq!(picked.take(), Some((9, 0, "#3AEFBA #32CAFF #6556FF #E084FF".into())));
    click(471., 411.);
    click(899., 632.);
    assert_eq!(picked.take(), Some((9, 0, "#E084FF #6556FF #32CAFF #3AEFBA".into())));
    click(755., 411.);
    click(899., 632.);
    let colors = picked.take().unwrap().2;
    let reds: Vec<_> = colors.split_whitespace().map(|s| u8::from_str_radix(&s[1..3], 16).unwrap()).collect();
    assert_eq!(reds.len(), 4);
    assert!(reds.windows(2).all(|pair| pair[0] > pair[1]));
    click(619., 411.);
    click(899., 632.);
    let solid = picked.take().unwrap().2;
    assert!(solid.split_whitespace().all(|s| s == &solid[..7]));
    ui.invoke_navigate(0);
    ui.set_quality(2);
    ui.set_expanded(false);
    ui.set_thermal(false);
    slint::platform::update_timers_and_animations();
    let studio = ui.global::<Studio>();
    click(945., 457.);
    assert_eq!(studio.get_sheet(), 1);
    let seq = ui.get_sequence();
    ui.invoke_sample();
    assert_eq!(ui.get_sequence(), seq);
    let start = LogicalPosition::new(295., 240.);
    let end = LogicalPosition::new(720., 240.);
    let button = slint::platform::PointerEventButton::Left;
    for event in [
        WindowEvent::PointerMoved { position: start },
        WindowEvent::PointerPressed { position: start, button },
        WindowEvent::PointerMoved { position: end },
        WindowEvent::PointerReleased { position: end, button },
    ] {
        ui.window().dispatch_event(event);
        slint::platform::update_timers_and_animations();
    }
    assert_eq!(studio.get_layout().order, 5);
    click(766., 425.);
    assert!(studio.get_layout().hide);
    click(623., 554.);
    assert_eq!(studio.get_sheet(), 0);
    assert_eq!(studio.get_deck(), Deck::default());
    ui.invoke_sample();
    assert!(ui.get_sequence() > seq);
    click(945., 457.);
    click(376., 305.);
    assert_eq!(studio.get_layout().order, 2);
    click(770., 480.);
    click(517., 143.);
    assert_eq!(studio.get_sheet(), 2);
    click(395., 264.);
    assert!(studio.get_draft().custom);
    click(254., 384.);
    assert_eq!(studio.get_draft().face, 0);
    click(555., 384.);
    assert_eq!(studio.get_draft().face, 3);
    let before = studio.get_draft();
    click(673., 342.);
    assert_eq!(studio.get_draft().second, before.accent);
    click(673., 342.);
    assert_eq!(studio.get_draft(), before);
    let confirmations = ui.get_confirmations();
    click(775., 554.);
    assert_eq!(ui.get_confirmations(), confirmations + 1);
    assert_eq!(studio.get_sheet(), 0);
    assert!(studio.get_look().custom);
    assert_eq!(studio.get_look().face, 3);
    assert_eq!(studio.get_deck().order, 2);
    assert!(ui.get_thermal() && ui.get_expanded());
    ui.set_fa(true);
    ui.window().dispatch_event(WindowEvent::Resized { size: LogicalSize::new(820., 580.) });
    slint::platform::update_timers_and_animations();
    studio.invoke_open(1);
    slint::platform::update_timers_and_animations();
    click(145., 130.);
    assert!(studio.get_layout().history && studio.get_layout().hide);
    slint::platform::update_timers_and_animations();
    click(648., 494.);
    assert_eq!(studio.get_layout(), Deck::default());
    click(168., 494.);
    assert_eq!(studio.get_deck(), Deck::default());
    assert!(!ui.get_expanded());

    studio.invoke_open(3);
    slint::platform::update_timers_and_animations();
    click(180., 192.);
    assert_eq!(studio.get_collection().one, studio.get_draft());
    click(145., 410.);
    assert!(studio.get_mica());
    click(318., 494.);
    assert!(!studio.get_saved().one.valid && !studio.get_mica());
    studio.invoke_open(3);
    slint::platform::update_timers_and_animations();
    click(180., 192.);
    click(168., 494.);
    assert_eq!(studio.get_saved().one, studio.get_look());
    ui.set_fa(false);
    ui.window().dispatch_event(WindowEvent::Resized { size: LogicalSize::new(1060., 700.) });
    ui.invoke_navigate(5);
    slint::platform::update_timers_and_animations();
    click(916., 104.);
    assert!(ui.get_welcome() && ui.get_covered());
    click(530., 390.);
    assert_eq!(ui.get_quality(), 1);
    click(530., 524.);
    assert!(ui.get_minimize_tray());
    click(760., 165.);
    assert!(ui.get_fa());
    click(396., 580.);
    assert!(!ui.get_welcome());
    assert_eq!(ui.get_page(), 0);
    ui.set_quality(2);
    ui.set_fa(false);
    let original_reading = ui.get_data();
    for (ac, battery, charging, en, fa) in [
        (1, 49, true, "Charging", "در حال شارژ"),
        (1, 100, true, "Charging", "در حال شارژ"),
        (1, 100, false, "Fully charged", "شارژ کامل"),
        (1, 80, false, "Plugged in", "متصل به برق"),
        (0, 15, false, "Low battery", "شارژ کم"),
        (0, 16, false, "On battery", "روی باتری"),
        (-1, -1, false, "Power unknown", "منبع نامشخص"),
    ] {
        ui.set_data(Reading { ac, battery, charging, ..original_reading.clone() });
        for (rtl, label) in [(true, fa), (false, en)] {
            ui.set_fa(rtl);
            assert_eq!(ui.get_power_label(), label);
        }
    }
    ui.set_data(original_reading);
    ui.set_triton_map(false);
    for rtl in [false, true] {
        ui.set_fa(rtl);
        slint::platform::update_timers_and_animations();
        assert!(ui.get_monitoring_only());
        let banner = |x| click(if rtl { 1060. - x } else { x }, 196.);
        banner(400.);
        assert!(ui.get_care_open());
        key(Key::Escape.into());
        banner(272.);
        assert!(ui.get_analysis());
        key(Key::Escape.into());
        banner(144.);
        assert_eq!(ui.get_page(), 4);
        ui.invoke_navigate(0);
        slint::platform::update_timers_and_animations();
    }
    ui.set_fa(false);
    ui.invoke_navigate(1);
    slint::platform::update_timers_and_animations();
    click(916., 104.);
    assert!(!ui.get_show_map());
    ui.set_triton_map(true);
    slint::platform::update_timers_and_animations();
    click(916., 104.);
    assert!(ui.get_show_map() && ui.get_covered());
    click(811., 172.);
    assert!(!ui.get_show_map());
    desktop::bind(&ui);
    assert_eq!(ui.get_login(), -1);
    ui.invoke_navigate(0);
    slint::platform::update_timers_and_animations();
    click(822., 457.);
    assert!(ui.get_quick() && ui.get_covered());
    let last = ui.get_sequence();
    ui.invoke_sample();
    assert_eq!(ui.get_sequence(), last);
    ui.window().dispatch_event(WindowEvent::Resized { size: LogicalSize::new(404., 280.) });
    slint::platform::update_timers_and_animations();
    assert!(ui.get_panel_pinned());
    click(297., 24.);
    assert!(!ui.get_panel_pinned());
    click(297., 24.);
    assert!(ui.get_panel_pinned());
    click(200., 222.);
    assert!(!ui.get_quick());
    ui.set_welcome(true);
    ui.invoke_panel(true);
    assert!(!ui.get_quick());
    ui.set_welcome(false);
    ui.set_fa(true);
    ui.invoke_navigate(5);
    ui.invoke_panel(true);
    assert_eq!(ui.get_page(), 0);
    assert!(ui.get_quick());
    ui.invoke_panel(false);
    assert_eq!(ui.get_page(), 5);
    let mut view = ui.get_workspace();
    view.live = true;
    ui.set_workspace(view.clone());
    assert!(!keep_renderer(&ui));
    ui.set_access(3);
    assert!(keep_renderer(&ui));
    ui.set_access(0);
    ui.set_control_busy(true);
    assert!(keep_renderer(&ui));
    ui.set_control_busy(false);
    play.set_enabled(true);
    assert!(keep_renderer(&ui));
    play.set_enabled(false);
    view.live = false;
    view.pending = true;
    ui.set_workspace(view);
    assert!(keep_renderer(&ui));
    ui.hide().unwrap();
}
