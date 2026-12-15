//! The resident process owns the tray. All graphics and sampling belong to its disposable child.
use crate::{
    session::{commands, flag, Settings, PARKED},
    tray::{Event, Mailbox, Tray, EXIT, FINISHED, HIDE, OPTIONS, QUICK, REQUEST, SHOW, TOGGLE},
};
use std::{
    io::{self, BufReader, Read, Write},
    process::{ChildStdin, Command, Stdio},
};

struct Renderer {
    pipe: ChildStdin,
    hiding: bool,
    reopen: Option<usize>,
}

impl Renderer {
    fn launch(
        mail: Mailbox,
        prefs: Settings,
        tray_ready: bool,
        benchmark: bool,
        quick: bool,
        key: bool,
        reminder: u8,
    ) -> io::Result<Self> {
        let mut cmd = Command::new(std::env::current_exe()?);
        cmd.args(["--dashboard", "--managed"]).stdin(Stdio::piped()).stdout(Stdio::piped());
        cmd.arg(format!("--theme={}", prefs.theme));
        cmd.arg(format!("--reminder={reminder}"));
        for (enabled, arg) in [
            (quick, "--quick"),
            (key, "--predator-key"),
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
        let pipe = child.stdin.take().unwrap();
        let output = child.stdout.take().unwrap();
        if benchmark {
            println!("{}", child.id());
        }
        // A blocked reader exists only while the UI is alive. Reap it before notifying the tray.
        std::thread::spawn(move || {
            let mut reader = BufReader::new(output);
            let mut bytes = [0u8; 2];
            while reader.read_exact(&mut bytes).is_ok() {
                mail.post(OPTIONS, u16::from_le_bytes(bytes).into());
            }
            let code = child.wait().ok().and_then(|s| s.code()).unwrap_or(-1);
            mail.post(FINISHED, code as usize);
        });
        Ok(Self { pipe, hiding: false, reopen: None })
    }

    fn send(&mut self, byte: u8) {
        // A broken pipe means the waiter will report process exit.
        let _ = self.pipe.write_all(&[byte]);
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
    if !isolated && rimepilot_hardware::settings::migrate_preferences().is_err() {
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
    let mut ready = tray.register();
    let mut alert = crate::reminder::Alert::default();
    if !isolated {
        alert.load(&tray);
    }
    let mut prefs = Settings::parse();
    let bench = flag("--benchmark");
    let mut child: Option<Renderer> = None;
    let mut exiting = false;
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
    let supported = !isolated && rimepilot_hardware::device::Device::detect().profile_id() == Some("acer-pt515-51");
    let mut key = supported && (flag("--predator-key") || crate::button::saved()) && tray.button(true).is_ok();
    let mut button = crate::button::Button::default();
    loop {
        let event = match tray.next(prefs.fa, child.is_some()) {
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
            Event::Command(action @ (SHOW | QUICK | TOGGLE)) if !exiting => match child.as_mut() {
                Some(renderer) if renderer.hiding => renderer.reopen = Some(action),
                Some(renderer) => renderer.send(match action {
                    QUICK => b'p',
                    TOGGLE => b't',
                    _ => b's',
                }),
                None => child = Some(Renderer::launch(mail, prefs, ready, bench, action == QUICK, key, alert.index())?),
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
            Event::Closed(code) => {
                let Some(renderer) = child.take() else { continue };
                if exiting || code == 0 {
                    break;
                }
                if code != PARKED as usize {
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
                    renderer.send(b'r');
                }
            }
            Event::Restart => {
                ready = tray.register();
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
