//! Session transport, helper launch and non-blocking client.
mod pipe;
pub mod service;
pub use pipe::{connect, connect_portable, elevated, receive, send, BatteryRequest, FrameChannel};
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

/// Fail closed if Windows cannot supply the token information.
#[must_use]
pub fn standard_user() -> bool {
    matches!(pipe::elevated(), Ok(false))
}

/// Dashboard session messages. A lost pipe by itself
/// never establishes that cleanup succeeded.
#[must_use]
pub fn session_notice(reason: &str, fa: bool) -> Option<&'static str> {
    let (en, persian) = match reason {
        "cancelled" => ("Windows approval cancelled · Monitoring only", "تأیید ویندوز لغو شد · فقط پایش"),
        "service-unavailable" => (
            "Service unavailable · Check Control access in Settings.",
            "سرویس در دسترس نیست · مدیریت دسترسی را در تنظیمات بررسی کنید.",
        ),
        "startup-skipped" => (
            "Automatic control skipped · Check power, other utilities and recovery.",
            "کنترل خودکار شروع نشد · برق، ابزارهای دیگر و وضعیت بازیابی را بررسی کنید.",
        ),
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
        "fan-rpm" => (
            "Repeated zero RPM · Control ended. Check the fans and temperatures.",
            "دور فن چند بار صفر بود · کنترل پایان یافت. فن‌ها و دما را بررسی کنید.",
        ),
        "fan-unconfirmed" => (
            "Fan mode not confirmed · Returned to Auto. Check all three fans.",
            "حالت فن تأیید نشد · بازگشت به خودکار انجام شد. هر سه فن را بررسی کنید.",
        ),
        "turbo-unconfirmed" => (
            "Turbo state not confirmed · Control ended after cleanup.",
            "وضعیت توربو تأیید نشد · کنترل پس از بازیابی پایان یافت.",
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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Startup {
    AutoAc,
    AutoAlways,
    LastAc,
}

impl Startup {
    #[must_use]
    pub fn ac_only(self) -> bool {
        self != Self::AutoAlways
    }

    #[must_use]
    pub fn handshake(self) -> Value {
        match self {
            Self::LastAc => json!(["sign-in", "last-ac"]),
            _ => json!(["sign-in", self.ac_only()]),
        }
    }

    #[must_use]
    pub fn parse(command: &Value) -> Option<Self> {
        [Self::AutoAc, Self::AutoAlways, Self::LastAc].into_iter().find(|mode| mode.handshake() == *command)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Access {
    Service,
    Portable,
    Auto,
    SignIn(Startup),
}

pub struct Client {
    checking: Arc<AtomicBool>,
    tx: SyncSender<Value>,
    pub replies: Receiver<Result<Value, String>>,
}
impl Client {
    #[must_use]
    pub fn open(
        access: Access,
        wake: impl Fn() + Send + 'static,
        approved: impl Fn() -> bool + Send + 'static,
    ) -> Self {
        Self::launch(Some(access), wake, approved)
    }
    #[must_use]
    pub fn observe(wake: impl Fn() + Send + 'static) -> Self {
        Self::launch(None, wake, || true)
    }
    fn launch(
        access: Option<Access>,
        wake: impl Fn() + Send + 'static,
        approved: impl Fn() -> bool + Send + 'static,
    ) -> Self {
        let (tx, commands) = mpsc::sync_channel(16);
        let (out, replies) = mpsc::sync_channel(16);
        let checking = Arc::new(AtomicBool::new(false));
        let connected = checking.clone();
        std::thread::spawn(move || {
            let run = || -> io::Result<()> {
                unsafe {
                    CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
                }
                if !approved() {
                    return Ok(());
                }
                let read_only = access.is_none();
                let portable =
                    access == Some(Access::Portable) || (access == Some(Access::Auto) && service::portable());
                let file = if portable {
                    pipe::launch_portable()?
                } else if !read_only {
                    service::launch().map_err(|_| io::Error::other("service-unavailable"))?
                } else {
                    pipe::launch_sensors()?
                };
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
                if !approved() || !matches!(commands.try_recv(), Err(mpsc::TryRecvError::Empty)) {
                    return Ok(());
                }
                let mut command = match access {
                    None => json!(["observe", 1]),
                    Some(Access::Service | Access::Portable) => json!(["start", 1]),
                    Some(Access::Auto) => json!(["sign-in", false]),
                    Some(Access::SignIn(policy)) => policy.handshake(),
                };
                loop {
                    if !approved() {
                        return Ok(());
                    }
                    pipe::send(&file, &command)?;
                    let mut data = pipe::reply(&file, Duration::from_secs(20))?;
                    if let Some(reason) = data["ended"].as_str().or(data["denied"].as_str()) {
                        return Err(io::Error::other(reason.to_owned()));
                    }
                    if !read_only && data["caps"].is_object() {
                        data["caps"]["service"] = json!(!portable);
                    }
                    if !data.is_null() {
                        if out.try_send(Ok(data)).is_err() {
                            return Err(io::Error::other("Session unavailable"));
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
