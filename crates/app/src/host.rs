//! The resident process owns the tray and writable control session. Only
//! the dashboard child initializes Slint or creates a graphics context.
mod resident;
use crate::{
    session,
    session::{commands, flag, Settings, PARKED},
    tray::{Event, Mailbox, Tray, EXIT, FINISHED, HIDE, OPTIONS, QUICK, REQUEST, SHOW, TOGGLE},
};
use resident::{Resident, Status};
use std::{
    io::{self, BufReader, Read, Write},
    process::{Command, Stdio},
    sync::{mpsc, Arc},
};

struct Renderer {
    pipe: mpsc::SyncSender<Vec<u8>>,
    control: Arc<Resident>,
    finished: mpsc::Receiver<(i32, bool)>,
    hiding: bool,
    reopen: Option<usize>,
}

impl Renderer {
    fn launch(
        mail: Mailbox,
        prefs: Settings,
        tray_ready: bool,
        quick: bool,
        key: Option<bool>,
        reminder: u8,
        suspended: Option<Arc<Resident>>,
    ) -> io::Result<Self> {
        let benchmark = flag("--benchmark");
        let mut cmd = Command::new(std::env::current_exe()?);
        cmd.args(["--dashboard", "--managed"]).stdin(Stdio::piped()).stdout(Stdio::piped());
        cmd.arg(format!("--theme={}", prefs.theme));
        cmd.arg(format!("--reminder={reminder}"));
        for (enabled, arg) in [
            (quick, "--quick"),
            (suspended.is_some(), "--reattach"),
            (key == Some(true), "--predator-key"),
            (prefs.fa, "--fa"),
            (prefs.close_tray, "--close-tray"),
            (prefs.minimize_tray, "--minimize-tray"),
            (flag("--inspect") || benchmark, "--inspect"),
            (benchmark, "--benchmark"),
            (benchmark && flag("--simulate-cover"), "--simulate-cover"),
            (prefs.motion == 2, "--light"),
            (prefs.motion == 1, "--standard"),
            (prefs.long, "--5m"),
            (flag("--skia"), "--skia"),
            (flag("--cpu-wave"), "--cpu-wave"),
            (tray_ready, "--tray-ready"),
        ] {
            if enabled {
                cmd.arg(arg);
            }
        }
        let mut child = cmd.spawn()?;
        let mut input = child.stdin.take().unwrap();
        let output = child.stdout.take().unwrap();
        let (pipe, writer) = mpsc::sync_channel::<Vec<u8>>(32);
        let control = if let Some(resident) = suspended {
            if !resident.reattach(pipe.clone()) {
                resident.endpoint.close();
                let _ = pipe.try_send(vec![b'q']);
            }
            resident
        } else {
            Arc::new(Resident::new(mail, pipe.clone()))
        };
        let resident = control.clone();
        let shutdown = pipe.clone();
        let (done, finished) = mpsc::channel();
        // Never block the tray message pump or the control loop on a renderer.
        std::thread::spawn(move || {
            for frame in writer {
                if input.write_all(&frame).is_err() {
                    break;
                }
            }
        });
        if benchmark {
            println!("{}", child.id());
        }
        // A blocked reader exists only while the UI is alive. Reap it before notifying the tray.
        std::thread::spawn(move || {
            let mut reader = BufReader::new(output);
            let mut bytes = [0u8; 2];
            let mut detach = false;
            while reader.read_exact(&mut bytes).is_ok() {
                let code = u16::from_le_bytes(bytes);
                // Only the last message of a verified renderer may transfer
                // ownership. EOF, extra bytes and a crash revoke approval.
                if code == session::DETACH && key.is_some() {
                    detach = session::read_frame(&mut reader).is_ok_and(|value| resident.park(value))
                        && matches!(reader.read(&mut bytes), Ok(0));
                    break;
                }
                if code == session::CONTROL {
                    if key.is_none()
                        || !session::read_frame(&mut reader).is_ok_and(|value| resident.endpoint.request(value))
                    {
                        resident.endpoint.close();
                        let _ = shutdown.send(vec![b'q']);
                        break;
                    }
                } else {
                    mail.post(OPTIONS, code.into());
                }
            }
            if !detach {
                resident.endpoint.close();
            }
            drop(shutdown);
            let code = child.wait().ok().and_then(|s| s.code()).unwrap_or(-1);
            let keep = detach && code == i32::from(PARKED);
            if !keep {
                resident.endpoint.close();
            }
            let _ = done.send((code, keep));
            mail.post(FINISHED, 0);
        });
        Ok(Self { pipe, control, finished, hiding: false, reopen: None })
    }

    fn send(&mut self, byte: u8) {
        // A broken pipe means the waiter will report process exit.
        if byte == b'q' {
            self.control.endpoint.close();
        }
        let _ = self.pipe.try_send(vec![byte]);
    }
}

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let isolated = flag("--benchmark") || flag("--inspect");
    let start = if flag("--quick") {
        QUICK
    } else if flag("--toggle") {
        TOGGLE
    } else {
        SHOW
    };
    let _instance = if isolated {
        None
    } else {
        let Some(instance) = crate::tray::acquire(start, flag("--hidden"))? else { return Ok(()) };
        Some(instance)
    };
    let migration_failed = !isolated && rimepilot_hardware::settings::migrate_preferences().is_err();
    if migration_failed {
        use windows::{
            core::w,
            Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONWARNING, MB_OK},
        };
        unsafe {
            MessageBoxW(None, w!("Some preferences could not be imported. Your previous files are intact. Check folder permissions and restart to retry.\n\nبرخی تنظیمات منتقل نشدند. فایل‌های قبلی محفوظ‌اند. دسترسی پوشه را بررسی و برنامه را دوباره اجرا کنید."), w!("RimePilot"), MB_OK | MB_ICONWARNING);
        }
    }
    let tray = Tray::create(isolated)?;
    let mail = tray.mailbox();
    // The benchmark host is driven through stdin and exits on EOF. It needs
    // the Win32 message pump but must not leave a shell icon per build path.
    let bench = flag("--benchmark");
    let mut ready = bench || tray.register();
    let mut alert = crate::reminder::Alert::default();
    if !isolated {
        alert.load(&tray);
    }
    let mut prefs = Settings::parse();
    let mut child: Option<Renderer> = None;
    let mut exiting = false;
    let mut suspended: Option<Arc<Resident>> = None;
    let mut shown = (Status::Idle, prefs.fa);
    if bench {
        commands(move |code| {
            let request = match code {
                b's' => SHOW,
                b'h' => HIDE,
                b'p' => QUICK,
                b't' => TOGGLE,
                _ => EXIT,
            };
            mail.post(REQUEST, request);
            request != EXIT
        });
    }
    if !flag("--hidden") || !ready {
        mail.post(REQUEST, start);
    } else if bench {
        println!("0");
    }
    let supported = !isolated && rimepilot_hardware::device::Device::detect().triton_controller();
    if supported && ready && !migration_failed {
        if let Some(policy) = crate::login::sign_in() {
            if !policy.ac_only() || rimepilot_hardware::system::power_status().0 {
                suspended = Some(Arc::new(Resident::sign_in(mail, policy)));
            }
        }
    }
    let mut key = supported && (flag("--predator-key") || crate::button::saved()) && tray.button(true).is_ok();
    let mut button = crate::button::Button::default();
    loop {
        let status =
            suspended.as_ref().or_else(|| child.as_ref().map(|r| &r.control)).map_or(Status::Idle, |c| c.status());
        let label = status.label(prefs.fa);
        if !bench && ready && shown != (status, prefs.fa) {
            tray.update_status(label);
            if !exiting && status == Status::Lost && shown.0 != Status::Lost {
                tray.alert(if prefs.fa {
                    "کنترل سخت‌افزار متوقف شد. برای بررسی وضعیت، داشبورد را باز کنید."
                } else {
                    "Hardware control stopped. Open the dashboard to check the device."
                });
            }
            shown = (status, prefs.fa);
        }
        let event = match tray.next() {
            Event::Menu if !exiting => {
                let current = suspended.as_ref().or_else(|| child.as_ref().map(|r| &r.control));
                let summary = current.map_or_else(Default::default, |c| c.menu(suspended.is_some(), mail));
                let title = current.map_or(status, |c| c.status()).label(prefs.fa);
                tray.menu(prefs.fa, child.is_some(), title, summary).unwrap_or(Event::Command(0))
            }
            Event::Button(down) => {
                if !key || !button.edge(down, std::time::Instant::now()) {
                    continue;
                }
                Event::Command(TOGGLE)
            }
            Event::Command(TOGGLE) if button.echo(std::time::Instant::now()) => continue,
            other => other,
        };
        match event {
            Event::Preset(index) if !exiting => {
                if let Some(session) = &suspended {
                    session.endpoint.preset(index);
                }
            }
            Event::Command(action @ (SHOW | QUICK | TOGGLE)) if !exiting => match child.as_mut() {
                Some(renderer) if renderer.hiding => renderer.reopen = Some(action),
                Some(renderer) => renderer.send(match action {
                    QUICK => b'p',
                    TOGGLE => b't',
                    _ => b's',
                }),
                None => {
                    child = Some(Renderer::launch(
                        mail,
                        prefs,
                        ready,
                        action == QUICK,
                        supported.then_some(key),
                        alert.index(),
                        suspended.take(),
                    )?)
                }
            },
            Event::Command(HIDE) if ready && !exiting => {
                if let Some(renderer) = child.as_mut() {
                    renderer.hiding = true;
                    renderer.send(b'h');
                }
            }
            Event::Command(EXIT) => {
                let Some(renderer) = child.as_mut() else { break };
                exiting = true;
                renderer.send(b'q');
            }
            Event::Preferences(v) if v == crate::session::RESIDENT as usize => {
                if let Some(renderer) = child.as_mut() {
                    renderer.hiding = false;
                    if let Some(action) = renderer.reopen.take() {
                        mail.post(REQUEST, action);
                    }
                }
            }
            Event::Preferences(v) if bench && v == crate::session::RESUMED as usize => {
                println!("-1");
            }
            Event::Preferences(v)
                if supported && matches!(v as u16, crate::button::ENABLE | crate::button::DISABLE) =>
            {
                let want = v == usize::from(crate::button::ENABLE);
                let changed = crate::button::change(&mut key, want, |on| tray.button(on).is_ok(), crate::button::save);
                button = Default::default();
                if let Some(renderer) = child.as_mut() {
                    renderer.send(if key {
                        b'K'
                    } else if changed {
                        b'k'
                    } else {
                        b'X'
                    });
                    if !changed && key {
                        renderer.send(b'!');
                    }
                }
            }
            Event::Preferences(v) if !isolated && crate::reminder::CODES.contains(&v) => {
                let index = (v - crate::reminder::CODES.start) as u8;
                let ok = alert.change(&tray, index, true);
                if let Some(renderer) = child.as_mut() {
                    renderer.send(if ok { b'0' + index } else { b'?' });
                }
            }
            Event::Power => alert.update(&tray, prefs.fa),
            Event::Preferences(flags) => {
                if let Some(settings) = Settings::decode(flags) {
                    if !bench && prefs != settings && settings.save().is_err() {
                        if let Some(r) = child.as_mut() {
                            r.send(b'!');
                        }
                    }
                    prefs = settings;
                }
            }
            Event::Closed => {
                // FINISHED only wakes the pump. The pipe reader owns the result.
                let Some((code, keep)) = child.as_ref().and_then(|r| r.finished.try_recv().ok()) else { continue };
                let Some(renderer) = child.take() else { continue };
                if keep && !exiting {
                    suspended = Some(renderer.control);
                }
                if exiting || code == 0 {
                    break;
                }
                if code != i32::from(PARKED) {
                    return Err(format!("Dashboard exited with code {code}").into());
                }
                if bench {
                    println!("0");
                }
                if !ready || renderer.reopen.is_some() {
                    mail.post(REQUEST, renderer.reopen.unwrap_or(SHOW));
                }
            }
            Event::Resume => {
                alert.update(&tray, prefs.fa);
                if let Some(renderer) = child.as_mut() {
                    renderer.control.resume();
                    renderer.send(b'r');
                } else if let Some(control) = &suspended {
                    control.resume();
                }
            }
            Event::Restart => {
                ready = bench || tray.register();
                shown = (Status::Idle, prefs.fa);
                if let Some(renderer) = child.as_mut() {
                    renderer.send(if ready { b'+' } else { b'-' });
                } else if !ready && !exiting {
                    mail.post(REQUEST, SHOW);
                }
            }
            _ => {}
        }
    }
    Ok(())
}
