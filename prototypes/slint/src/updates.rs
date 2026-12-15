//! Manual stable releases. Nothing on startup, no execution of network content.
use crate::Dashboard;
use slint::ComponentHandle;
use std::{
    io::Write,
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver},
};
use windows::{
    core::{w, HSTRING, PCWSTR},
    Security::Cryptography::{Core::HashAlgorithmProvider, CryptographicBuffer},
    Win32::{
        Networking::WinHttp::*,
        System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED},
    },
};

const LIMIT: usize = 96 * 1024 * 1024;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Clone, Debug)]
pub struct Asset {
    tag: String,
    name: String,
    size: usize,
    digest: String,
}

fn version(text: &str) -> Option<[u16; 3]> {
    let mut parts = text.split('.');
    let mut out = [0; 3];
    for n in &mut out {
        let s = parts.next()?;
        *n = s.parse().ok()?;
        if n.to_string() != s {
            return None;
        }
    }
    parts.next().is_none().then_some(out)
}

fn release(bytes: &[u8], current: &str) -> Result<Option<Asset>> {
    let item: serde_json::Value = serde_json::from_slice(bytes)?;
    if item["draft"] != false || item["prerelease"] != false {
        return Err("Not stable".into());
    }
    let tag = item["tag_name"].as_str().ok_or("Tag")?;
    let number = tag.strip_prefix('v').ok_or("Prefix")?;
    if version(number).ok_or("Version")? <= version(current).ok_or("Local version")? {
        return Ok(None);
    }
    let name = format!("RimePilot-{number}-x64.msi");
    let mut matches = item["assets"].as_array().ok_or("Assets")?.iter().filter(|v| v["name"] == name);
    let asset = matches.next().ok_or("Missing")?;
    let size = asset["size"].as_u64().ok_or("Size")?;
    let digest = asset["digest"].as_str().and_then(|s| s.strip_prefix("sha256:")).ok_or("Hash")?;
    if matches.next().is_some()
        || asset["state"] != "uploaded"
        || !(1..=LIMIT as u64).contains(&size)
        || digest.len() != 64
        || !digest.bytes().all(|c| c.is_ascii_hexdigit())
    {
        return Err("Invalid asset".into());
    }
    Ok(Some(Asset { tag: tag.into(), name, size: size as usize, digest: digest.into() }))
}

struct Handle(*mut std::ffi::c_void);
impl Handle {
    fn new(raw: *mut std::ffi::c_void) -> Result<Self> {
        if raw.is_null() {
            return Err(std::io::Error::last_os_error().into());
        }
        Ok(Self(raw))
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}

fn get(host: PCWSTR, path: &str, limit: usize, mut consume: impl FnMut(&[u8]) -> Result<()>) -> Result<usize> {
    // Synchronous WinHTTP handles are thread-local. The path is either fixed or
    // constructed from validated numbers. No URL from the API is followed directly.
    unsafe {
        let session = Handle::new(WinHttpOpen(w!("RimePilot"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0))?;
        WinHttpSetTimeouts(session.0, 5000, 8000, 10000, 15000)?;
        let conn = Handle::new(WinHttpConnect(session.0, host, 443, 0))?;
        let path = HSTRING::from(path);
        let req = Handle::new(WinHttpOpenRequest(
            conn.0,
            w!("GET"),
            &path,
            None,
            None,
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        WinHttpSetOption(
            Some(req.0),
            WINHTTP_OPTION_DISABLE_FEATURE,
            Some(&(WINHTTP_DISABLE_AUTHENTICATION | WINHTTP_DISABLE_COOKIES).to_le_bytes()),
        )?;
        WinHttpSetOption(
            Some(req.0),
            WINHTTP_OPTION_REDIRECT_POLICY,
            Some(&WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP.to_le_bytes()),
        )?;
        WinHttpSendRequest(req.0, None, None, 0, 0, 0)?;
        WinHttpReceiveResponse(req.0, std::ptr::null_mut())?;
        let mut status = 0u32;
        let mut length = 4;
        WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            None,
            Some((&raw mut status).cast()),
            &mut length,
            std::ptr::null_mut(),
        )?;
        if status != 200 {
            return Err("HTTP status".into());
        }
        let mut buf = vec![0u8; 65536];
        let mut total = 0;
        loop {
            let mut n = 0;
            WinHttpReadData(req.0, buf.as_mut_ptr().cast(), buf.len() as u32, &mut n)?;
            if n == 0 {
                return Ok(total);
            }
            total += n as usize;
            if total > limit {
                return Err("Too large".into());
            }
            consume(&buf[..n as usize])?;
        }
    }
}

fn check() -> Result<State> {
    let mut body = Vec::new();
    get(w!("api.github.com"), "/repos/Sir-Adnan/RimePilot/releases/latest", 512 * 1024, |b| {
        body.extend_from_slice(b);
        Ok(())
    })?;
    Ok(release(&body, env!("CARGO_PKG_VERSION"))?.map_or(State::Current, State::Available))
}

fn stage(
    dir: &Path,
    asset: &Asset,
    read: impl FnOnce(&mut dyn FnMut(&[u8]) -> Result<()>) -> Result<usize>,
) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    let tmp = dir.join(format!("{}.{}.part", asset.name, std::process::id()));
    let mut file = std::fs::File::create_new(&tmp)?;
    let result = (|| -> Result<()> {
        let provider = HashAlgorithmProvider::OpenAlgorithm(&HSTRING::from("SHA256"))?;
        let hash = provider.CreateHash()?;
        let size = read(&mut |b| {
            hash.Append(&CryptographicBuffer::CreateFromByteArray(b)?)?;
            file.write_all(b)?;
            Ok(())
        })?;
        let actual = CryptographicBuffer::EncodeToHexString(&hash.GetValueAndReset()?)?.to_string();
        if size != asset.size || !actual.eq_ignore_ascii_case(&asset.digest) {
            return Err("Digest mismatch".into());
        }
        file.sync_all()?;
        drop(file);
        std::fs::rename(&tmp, dir.join(&asset.name))?;
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(tmp);
    }
    result
}
fn download(asset: &Asset) -> Result<State> {
    let dir = PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("No local folder")?).join(r"RimePilot\Updates");
    let path = format!("/Sir-Adnan/RimePilot/releases/download/{}/{}", asset.tag, asset.name);
    unsafe { RoInitialize(RO_INIT_MULTITHREADED)? };
    let result = stage(&dir, asset, |write| get(w!("github.com"), &path, asset.size, write));
    unsafe { RoUninitialize() };
    result?;
    Ok(State::Ready(dir))
}

pub enum State {
    Disabled,
    Idle,
    Waiting(bool, Receiver<State>),
    Current,
    Available(Asset),
    Ready(PathBuf),
    Failed(bool),
}
impl State {
    pub fn enabled(&self) -> bool {
        !matches!(self, Self::Disabled)
    }
    pub fn labels(&self, fa: bool) -> (String, Option<&'static str>) {
        let t = |en, per| if fa { per } else { en };
        let check = Some(t("Check for updates", "بررسی نسخهٔ جدید"));
        let (detail, action) = match self {
            Self::Idle => (t("GitHub · Manual checks only", "گیت‌هاب · فقط به درخواست شما"), check),
            Self::Waiting(false, _) => (t("Checking GitHub…", "در حال بررسی گیت‌هاب…"), None),
            Self::Waiting(true, _) => (t("Downloading and verifying…", "دانلود و بررسی فایل…"), None),
            Self::Current => (t("Up to date", "نسخهٔ شما به‌روز است"), check),
            Self::Available(a) => {
                return (
                    format!("{}  {}  ·  {:.1} MiB", t("New release", "نسخه جدید"), a.tag, a.size as f64 / 1048576.),
                    Some(t("Download MSI", "دانلود MSI")),
                )
            }
            Self::Ready(_) => (
                t("SHA-256 verified · Exit before installing", "فایل تأیید شد · پیش از نصب خارج شوید"),
                Some(t("Open folder", "نمایش پوشه")),
            ),
            Self::Failed(true) => (t("Download or verification failed", "دانلود یا بررسی فایل ناموفق بود"), check),
            Self::Failed(false) => (t("Cannot verify latest release", "بررسی نسخه ممکن نشد"), check),
            Self::Disabled => ("", None),
        };
        (detail.into(), action)
    }
    pub fn start(&mut self, ui: &Dashboard) -> bool {
        let asset = match self {
            Self::Disabled | Self::Waiting(..) => return false,
            Self::Available(a) => Some(a.clone()),
            Self::Ready(path) => {
                use windows::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
                let dir = HSTRING::from(path.as_os_str());
                if !path.is_dir()
                    || unsafe { ShellExecuteW(None, w!("explore"), &dir, None, None, SW_SHOWNORMAL) }.0 as usize <= 32
                {
                    *self = Self::Failed(true);
                }
                return true;
            }
            _ => None,
        };
        let weak = ui.as_weak();
        let (tx, rx) = mpsc::channel();
        let downloading = asset.is_some();
        *self = Self::Waiting(downloading, rx);
        std::thread::spawn(move || {
            let result = asset.as_ref().map_or_else(check, download).unwrap_or(Self::Failed(downloading));
            if tx.send(result).is_ok() {
                let _ = weak.upgrade_in_event_loop(|ui| ui.invoke_update_done());
            }
        });
        true
    }
    pub fn finish(&mut self) {
        if let Self::Waiting(_, rx) = self {
            if let Ok(result) = rx.try_recv() {
                *self = result;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> serde_json::Value {
        serde_json::json!({"draft":false,"prerelease":false,"tag_name":"v0.3.10","assets":[{"name":"RimePilot-0.3.10-x64.msi","size":3,"state":"uploaded","digest":"sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"}]})
    }
    #[test]
    fn stable_unique_asset_only() {
        let parse = |v: &serde_json::Value| release(v.to_string().as_bytes(), "0.3.9");
        let v = fixture();
        assert!(parse(&v).unwrap().is_some());
        assert!(release(v.to_string().as_bytes(), "0.4.0").unwrap().is_none());
        for tag in ["v0.3.10-beta", "v0.3.10/", "v1.0", "0.3.10", "v00.3.10", "v0.3.65536"] {
            let mut v = fixture();
            v["tag_name"] = tag.into();
            assert!(parse(&v).is_err());
        }
        for key in ["draft", "prerelease"] {
            let mut v = fixture();
            v[key] = true.into();
            assert!(parse(&v).is_err());
        }
        for key in ["name", "size", "state", "digest"] {
            let mut v = fixture();
            v["assets"][0][key] = serde_json::Value::Null;
            assert!(parse(&v).is_err());
        }
        let mut v = fixture();
        let duplicate = v["assets"][0].clone();
        v["assets"].as_array_mut().unwrap().push(duplicate);
        assert!(parse(&v).is_err());
    }
    #[test]
    fn corrupt_download_never_replaces_valid_file() {
        unsafe { RoInitialize(RO_INIT_MULTITHREADED).unwrap() };
        let asset = release(fixture().to_string().as_bytes(), "0.3.1").unwrap().unwrap();
        let dir = std::env::temp_dir().join(format!("rp-update-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let send = |data: &[u8]| {
            stage(&dir, &asset, |put| {
                put(data)?;
                Ok(data.len())
            })
        };
        send(b"abc").unwrap();
        assert!(send(b"ab").is_err());
        assert!(send(b"xyz").is_err());
        let target = dir.join(asset.name);
        assert_eq!(std::fs::read(&target).unwrap(), b"abc");
        std::fs::remove_file(target).unwrap();
        std::fs::remove_dir(dir).unwrap();
        unsafe { RoUninitialize() };
    }
    #[test]
    #[ignore = "explicit network test against published stable release"]
    fn public_release() {
        if std::env::var_os("RIMEPILOT_CHECK_PUBLIC_RELEASE").is_none() {
            return;
        }
        assert!(matches!(check(), Ok(State::Current | State::Available(_))));
    }
}
