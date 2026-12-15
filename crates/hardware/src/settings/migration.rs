//! Upgrade only named data files. The tray never reads a hardware profile.
use super::{fs, io, load_profile, parse, read_file, store, Path, Settings};
use std::io::{Read, Write};
use std::os::windows::ffi::OsStrExt;
use windows::{core::PCWSTR, Win32::Storage::FileSystem::MoveFileW};

const PREVIOUS: &str = "RustyPredator";
const SHARED: &[&str] = &[
    "slint-v1.bin",
    "slint-v2.bin",
    "slint-studio-v1.txt",
    "slint-window-v1.txt",
    "slint-window-inspect-v1.txt",
    "slint-welcome-v1",
    "pt515-51-key-v1",
    "slint-games.json",
];

/// Run in the standard-user tray before loading preferences.
///
/// # Errors
/// A failed copy leaves the migration incomplete. Retry on the next launch.
pub fn migrate_preferences() -> io::Result<()> {
    let base = std::env::var_os("APPDATA").ok_or(io::ErrorKind::NotFound)?;
    preferences(Path::new(&base))
}

fn preferences(base: &Path) -> io::Result<()> {
    let old = base.join(PREVIOUS);
    let new = base.join("RimePilot");
    let done = new.join(".preferences-v1");
    if done.try_exists()? || !old.try_exists()? {
        return Ok(());
    }
    for file in SHARED {
        copy_missing(&old.join(file), &new.join(file))?;
    }
    for model in crate::device::profile_ids() {
        for file in ["slint-games.json", "game-rules.json"] {
            let path = Path::new("profiles").join(model).join(file);
            copy_missing(&old.join(&path), &new.join(&path))?;
        }
    }
    store(&done, "1")
}

fn copy_missing(from: &Path, to: &Path) -> io::Result<()> {
    if to.try_exists()? || !from.try_exists()? {
        return Ok(());
    }
    let mut bytes = Vec::new();
    fs::File::open(from)?.take(65537).read_to_end(&mut bytes)?;
    if bytes.len() > 65536 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    fs::create_dir_all(to.parent().ok_or(io::ErrorKind::NotFound)?)?;
    let tmp = to.with_extension(format!("{}.import", std::process::id()));
    let mut file = fs::File::create_new(&tmp)?;
    let result = (|| {
        file.write_all(&bytes)?;
        file.sync_all()?;
        drop(file);
        // Windows MoveFileW never replaces a concurrently saved preference.
        let wide = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
        let source = wide(&tmp);
        let target = wide(to);
        unsafe { MoveFileW(PCWSTR(source.as_ptr()), PCWSTR(target.as_ptr())) }?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

// Only the approved helper reaches here, under restricted rights and the hardware mutex.
pub(super) fn hardware(base: &Path, target: &Path) -> io::Result<Option<Settings>> {
    let marker = target.with_extension("imported");
    if let Some(text) = read_file(target)? {
        if !marker.try_exists()? {
            store(&marker, "1")?;
        }
        return Ok(Some(parse(&text)));
    }
    if marker.try_exists()? {
        return Ok(None);
    }
    let previous = base.join(PREVIOUS);
    let model = previous.join("profiles").join(crate::device::TRITON).join("settings.ini");
    if model.try_exists()? {
        return load_profile(target, &model);
    }
    if model.with_extension("imported").try_exists()? {
        store(&marker, "1")?;
        return Ok(None);
    }
    for source in [previous, base.join("PredatorLite")] {
        let path = source.join("settings.ini");
        if path.try_exists()? {
            return load_profile(target, &path);
        }
    }
    store(&marker, "1")?;
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(name: &str) -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!("rp-migration-{name}-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        root
    }
    #[test]
    fn imports_known_preferences_once_without_replacing_local_choices() {
        let base = fixture("prefs");
        let old = base.join(PREVIOUS);
        let new = base.join("RimePilot");
        let rules = "profiles/asus-ga402rj/game-rules.json";
        store(&old.join(rules), "[]").unwrap();
        store(&old.join("slint-window-v1.txt"), "old").unwrap();
        store(&new.join("slint-window-v1.txt"), "new").unwrap();
        store(&old.join("unknown.exe"), "ignored").unwrap();
        store(&old.join("settings.ini"), "eco=1").unwrap();
        fs::write(old.join("slint-v2.bin"), [255, 0]).unwrap();
        preferences(&base).unwrap();
        assert_eq!(fs::read(new.join("slint-v2.bin")).unwrap(), [255, 0]);
        assert_eq!(fs::read_to_string(new.join("slint-window-v1.txt")).unwrap(), "new");
        assert!(!new.join("settings.ini").exists() && !new.join("unknown.exe").exists());
        fs::remove_file(new.join(rules)).unwrap();
        preferences(&base).unwrap();
        assert!(!new.join(rules).exists() && old.join(rules).exists());
        fs::remove_dir_all(base).unwrap();
    }
    #[test]
    fn failed_import_retries_without_partial_output() {
        let base = fixture("retry");
        let path = base.join(PREVIOUS).join("slint-studio-v1.txt");
        store(&path, &"a".repeat(65537)).unwrap();
        assert!(preferences(&base).is_err());
        let target = base.join("RimePilot/slint-studio-v1.txt");
        assert!(!target.exists());
        store(&path, "ok").unwrap();
        preferences(&base).unwrap();
        assert_eq!(fs::read_to_string(target).unwrap(), "ok");
        fs::remove_dir_all(base).unwrap();
    }
    #[test]
    fn exact_profile_wins_and_deletion_markers_survive_upgrade() {
        let base = fixture("model");
        let old = base.join(PREVIOUS);
        let model = "profiles/acer-pt515-51/settings.ini";
        let target = base.join("RimePilot").join(model);
        store(&old.join("settings.ini"), "turbo=1").unwrap();
        store(&old.join(model), "eco=1").unwrap();
        let imported = hardware(&base, &target).unwrap().unwrap();
        assert!(imported.eco && !imported.turbo);
        assert!(old.join(model).exists());
        fs::remove_file(&target).unwrap();
        assert!(hardware(&base, &target).unwrap().is_none());
        fs::remove_file(target.with_extension("imported")).unwrap();
        fs::remove_file(old.join(model)).unwrap();
        store(&old.join(model).with_extension("imported"), "1").unwrap();
        assert!(hardware(&base, &target).unwrap().is_none());
        fs::remove_dir_all(base).unwrap();
    }
}
