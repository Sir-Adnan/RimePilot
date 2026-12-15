//! Single session per dashboard. Only the broker process owns a writable controller.
mod pipe;
pub use pipe::FrameChannel;
mod recovery;
mod session;
use crate::device::{Device, Provider};
use serde_json::{json, Value};
use std::{
    io,
    sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Duration,
};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};

use windows::{
    core::{w, Owned},
    Win32::{
        Foundation::{GetLastError, ERROR_ALREADY_EXISTS},
        System::Threading::CreateMutexW,
    },
};

/// Fail closed if Windows cannot supply the token information.
#[must_use]
pub fn standard_user() -> bool {
    matches!(pipe::elevated(), Ok(false))
}

/// Entry point for the headless process. Never open a window in this process.
#[must_use]
pub fn hardware(pid: u32) -> i32 {
    run(pid, false)
}

/// Elevated, read-only role. It cannot upgrade to a writable session.
#[must_use]
pub fn sensors(pid: u32) -> i32 {
    run(pid, true)
}

fn run(pid: u32, read_only: bool) -> i32 {
    if !matches!(pipe::elevated(), Ok(true)) || Device::detect().provider != Provider::Triton515 {
        return 1;
    }
    // Exclude overlapping sessions during reconnect or shutdown.
    let Ok(lock) = (unsafe { CreateMutexW(None, false, w!("Global\\RimePilot.Hardware.v1")) }) else { return 1 };
    let _lock = unsafe { Owned::new(lock) };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        return 1;
    }
    let Ok((file, _peer)) = pipe::connect(pid) else { return 1 };
    if read_only {
        i32::from(session::observe(file).is_err())
    } else {
        i32::from(session::serve(file).is_err())
    }
}

/// Presentation shared by the Windows and Slint clients. A lost pipe by itself
/// never establishes that cleanup succeeded.
#[must_use]
pub fn session_notice(reason: &str, fa: bool) -> Option<&'static str> {
    let (en, persian) = match reason {
        "cancelled" => ("Windows approval cancelled · Monitoring only", "تأیید ویندوز لغو شد · فقط پایش"),
        "helper-unavailable" => (
            "Close other RimePilot sessions and approve with the same Windows account.",
            "جلسه‌های دیگر رایم‌پایلوت را ببندید و با همان حساب ویندوز تأیید کنید.",
        ),
        "helper-timeout" => (
            "Hardware timed out · Check fans and power before retrying.",
            "مهلت پاسخ تمام شد · پیش از تلاش دوباره فن‌ها و برق را بررسی کنید.",
        ),
        "sensor-denied" => (
            "Acer sensors unavailable · Check the device driver.",
            "حسگرهای ایسر در دسترس نیستند · درایور دستگاه را بررسی کنید.",
        ),
        "profile-storage" => (
            "Cannot read the device profile · Check the settings folder.",
            "خواندن پروفایل ممکن نیست · پوشهٔ تنظیمات را بررسی کنید.",
        ),
        "released" => ("Control ended · Monitoring only", "کنترل پایان یافت · فقط پایش"),
        "recovered" => (
            "Interrupted session cleaned up · Enable control again to apply saved settings",
            "بازیابی انجام شد · برای اعمال تنظیمات ذخیره‌شده دوباره کنترل را فعال کنید",
        ),
        "recovery-stopped" => (
            "Device error · Control stopped after cleanup. Check temperatures.",
            "خطای دستگاه · کنترل پس از بازیابی متوقف شد. دما را بررسی کنید.",
        ),
        "recovery-pending" => (
            "Recovery incomplete · Check fans and power settings before retrying",
            "بازیابی کامل نشد · پیش از تلاش دوباره فن‌ها و تنظیمات برق را بررسی کنید",
        ),
        "recovery-layout" => (
            "Fan layout changed · Recovery paused. Check the device.",
            "چیدمان فن تغییر کرد · بازیابی متوقف شد. دستگاه را بررسی کنید.",
        ),
        "recovery-storage" => {
            ("Recovery record unavailable · Control locked", "ثبت وضعیت بازیابی ممکن نشد · کنترل قفل است")
        }
        "lost-control" => (
            "Control connection lost · Fan and power settings unconfirmed",
            "ارتباط کنترل قطع شد · وضعیت فن و تنظیمات برق تأیید نشده است",
        ),
        _ => return None,
    };
    Some(if fa { persian } else { en })
}

pub struct Client {
    checking: Arc<AtomicBool>,
    tx: SyncSender<Value>,
    pub replies: Receiver<Result<Value, String>>,
}
impl Client {
    #[must_use]
    pub fn open(wake: impl Fn() + Send + 'static) -> Self {
        Self::launch(false, wake)
    }
    #[must_use]
    pub fn observe(wake: impl Fn() + Send + 'static) -> Self {
        Self::launch(true, wake)
    }
    fn launch(read_only: bool, wake: impl Fn() + Send + 'static) -> Self {
        let (tx, commands) = mpsc::sync_channel(16);
        let (out, replies) = mpsc::sync_channel(16);
        let checking = Arc::new(AtomicBool::new(false));
        let connected = checking.clone();
        std::thread::spawn(move || {
            let run = || -> io::Result<()> {
                unsafe {
                    CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
                }
                let file = pipe::launch(read_only)?;
                connected.store(true, Ordering::Release);
                wake();
                if !read_only {
                    pipe::send(&file, &json!(["prepare", 1]))?;
                    let check = pipe::reply(&file, Duration::from_secs(20))?;
                    if check != json!({"verified":true}) {
                        return Err(io::Error::other(
                            check["denied"].as_str().unwrap_or("helper-unavailable").to_owned(),
                        ));
                    }
                }
                // A dashboard closed during UAC or validation cannot activate a profile.
                if !matches!(commands.try_recv(), Err(mpsc::TryRecvError::Empty)) {
                    return Ok(());
                }
                let mut command = if read_only { json!(["observe", 1]) } else { json!(["start", 1]) };
                loop {
                    pipe::send(&file, &command)?;
                    let data = pipe::reply(&file, Duration::from_secs(20))?;
                    if let Some(reason) = data["ended"].as_str().or(data["denied"].as_str()) {
                        return Err(io::Error::other(reason.to_owned()));
                    }
                    if !data.is_null() {
                        if out.try_send(Ok(data)).is_err() {
                            return Err(io::Error::other("Dashboard unavailable"));
                        }
                        wake();
                    }
                    command = match commands.recv_timeout(Duration::from_secs(2)) {
                        Ok(value) => value,
                        Err(RecvTimeoutError::Timeout) => json!(["heartbeat", null]),
                        Err(RecvTimeoutError::Disconnected) => return Ok(()),
                    };
                }
            };
            if let Err(e) = run() {
                let reason = if e.raw_os_error() == Some(1223) { "cancelled".to_owned() } else { e.to_string() };
                let _ = out.send(Err(reason));
                wake();
            }
        });
        Self { checking, tx, replies }
    }
    #[must_use]
    pub fn checking(&self) -> bool {
        self.checking.load(Ordering::Acquire)
    }
    #[must_use]
    pub fn send(&self, key: &str, arg: &Value) -> bool {
        self.tx.try_send(json!([key, arg])).is_ok()
    }
}
