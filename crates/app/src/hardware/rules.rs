//! Local, opt-in rules. The hardware process never receives executable names.
use std::{fs, path::Path, sync::mpsc, time::Duration};

pub(super) type Rules = Vec<(String, String)>;

fn valid(name: &str, mode: &str) -> bool {
    name.len() <= 120
        && name.trim() == name
        && name.get(name.len().saturating_sub(4)..).is_some_and(|s| s.eq_ignore_ascii_case(".exe"))
        && name.len() > 4
        && !name.starts_with('.')
        && !name.chars().any(|c| c.is_control() || r#"\/:*?"<>|"#.contains(c))
        && matches!(mode, "balanced" | "eco")
}

pub(super) fn decode(raw: &str) -> Option<Rules> {
    if raw.len() > 16384 {
        return None;
    }
    let rules: Rules = serde_json::from_str(raw).ok()?;
    if rules.len() > 32
        || rules
            .iter()
            .enumerate()
            .any(|(i, (n, m))| !valid(n, m) || rules[..i].iter().any(|(other, _)| n.eq_ignore_ascii_case(other)))
    {
        return None;
    }
    Some(rules)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Config {
    pub games: Rules,
    pub battery: bool,
    pub threshold: u8,
}

impl Config {
    fn parse(raw: &str) -> Option<Self> {
        if raw.len() > 16384 {
            return None;
        }
        let v: serde_json::Value = serde_json::from_str(raw).ok()?;
        if v.is_array() {
            return Some(Self { games: decode(raw)?, ..Self::default() });
        }
        if v.as_object()?.len() != 4 || v["version"] != 2 {
            return None;
        }
        let threshold = u8::try_from(v["threshold"].as_u64()?).ok()?;
        if !rimepilot_hardware::profiles::valid_threshold(threshold) {
            return None;
        }
        Some(Self { games: decode(&v["games"].to_string())?, battery: v["battery"].as_bool()?, threshold })
    }
}

pub(super) fn load(path: &Path) -> Option<Config> {
    if !path.try_exists().ok()? {
        return Some(Config::default());
    }
    if fs::metadata(path).ok()?.len() > 16384 {
        return None;
    }
    Config::parse(&fs::read_to_string(path).ok()?)
}

pub(super) fn save(path: &Path, config: &Config) -> Option<()> {
    let raw = if !config.battery && config.threshold == 0 {
        serde_json::to_string(&config.games).ok()?
    } else {
        serde_json::json!({"version":2,"games":config.games,"threshold":config.threshold,"battery":config.battery})
            .to_string()
    };
    Config::parse(&raw)?;
    fs::create_dir_all(path.parent()?).ok()?;
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&tmp, raw).ok()?;
    fs::rename(tmp, path).ok()
}

#[derive(Default)]
struct Match {
    current: Option<usize>,
    last: Option<Option<usize>>,
}
impl Match {
    fn observe(&mut self, found: Option<usize>) -> Option<usize> {
        if self.last == Some(found) {
            self.current = found;
        }
        self.last = Some(found);
        self.current
    }
}

// An exact foreground match already has the highest priority. Only take
// another process snapshot on focus change, access failure or an uncertain match.
fn detect(names: &[String], current: Option<usize>) -> windows::core::Result<Option<usize>> {
    if let Some(name) = current.and_then(|i| names.get(i)) {
        if crate::play::in_foreground(name) {
            return Ok(current);
        }
    }
    rimepilot_hardware::conflicts::running_game(names, current)
}

// Dropping the sender stops the worker immediately between snapshots.
pub(super) fn watch(rules: &Rules, post: impl Fn(i32) -> bool + Send + 'static) -> Option<mpsc::Sender<()>> {
    let names: Vec<_> = rules.iter().map(|(n, _)| n.clone()).collect();
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("game-watch".into())
        .spawn(move || {
            let mut tracker = Match::default();
            loop {
                let code = match detect(&names, tracker.current) {
                    Ok(found) => tracker.observe(found).map_or(-1, |i| i as i32),
                    Err(_) => {
                        tracker = Match::default();
                        -2
                    }
                };
                if !post(code)
                    || !matches!(rx.recv_timeout(Duration::from_secs(3)), Err(mpsc::RecvTimeoutError::Timeout))
                {
                    break;
                }
            }
        })
        .ok()?;
    Some(tx)
}

#[test]
fn rules_require_exact_filenames_and_safe_profiles() {
    for s in [
        r#"[["a.exe","turbo"]]"#,
        r#"[["a.exe","eco"],["A.EXE","balanced"]]"#,
        r#"[["*.exe","eco"]]"#,
        r#"[["x/a.exe","eco"]]"#,
        r#"[[".exe","balanced"]]"#,
        "{}",
        "null",
    ] {
        assert!(decode(s).is_none());
    }
    assert!(decode(r#"[["Game X.EXE","balanced"],["بازی.exe","eco"]]"#).is_some());
    let too_many: Rules = (0..33).map(|i| (format!("game{i}.exe"), "eco".into())).collect();
    assert!(decode(&serde_json::to_string(&too_many).unwrap()).is_none());
}
#[test]
fn transient_launch_exit_and_focus_are_debounced() {
    let mut m = Match::default();
    assert_eq!(
        [1, 1, 2, 1, 2, 2, 0, 0].map(|i| m.observe((i != 0).then_some(i))),
        [None, Some(1), Some(1), Some(1), Some(1), Some(2), Some(2), None]
    );
}
#[test]
fn snapshot_matches_current_process_by_basename() {
    let exe = std::env::current_exe().unwrap();
    let name = exe.file_name().unwrap().to_str().unwrap().to_ascii_uppercase();
    assert_eq!(rimepilot_hardware::conflicts::running_game(&[format!("x{name}"), name], None).unwrap(), Some(1));
}

#[test]
fn disk_roundtrip_keeps_the_last_valid_rules() {
    let path = std::env::temp_dir().join(format!("rimepilot-rules-{}.json", std::process::id()));
    assert!(!path.exists());
    let mut rules = Config { games: vec![("Demo.exe".to_string(), "balanced".to_string())], ..Default::default() };
    save(&path, &rules).unwrap();
    assert_eq!(load(&path).unwrap(), rules);
    assert!(fs::read_to_string(&path).unwrap().starts_with('['));
    rules.battery = true;
    rules.threshold = 85;
    save(&path, &rules).unwrap();
    assert_eq!(load(&path).unwrap(), rules);
    for threshold in [1, 80, 100, 255] {
        assert!(save(&path, &Config { threshold, ..rules.clone() }).is_none());
    }
    assert!(save(&path, &Config { games: vec![("Demo.exe".to_string(), "turbo".to_string())], ..Default::default() })
        .is_none());
    for bad in [
        r#"{"version":2,"games":[],"battery":true,"threshold":85,"armed":true}"#,
        r#"{"version":2,"games":[],"battery":true,"threshold":346}"#,
        r#"{"version":3,"games":[],"battery":true,"threshold":85}"#,
    ] {
        assert!(Config::parse(bad).is_none());
    }
    assert_eq!(load(&path).unwrap(), rules);
    fs::remove_file(path).unwrap();
}

#[test]
fn worker_detects_the_test_program_after_two_snapshots() {
    let path = std::env::current_exe().unwrap();
    let exe = path.file_name().unwrap().to_str().unwrap();
    let (tx, rx) = mpsc::channel();
    let watch = watch(&vec![(exe.into(), "balanced".into())], move |id| tx.send(id).is_ok()).unwrap();
    assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), -1);
    assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), 0);
    drop(watch);
    assert_eq!(rx.recv_timeout(Duration::from_secs(2)), Err(mpsc::RecvTimeoutError::Disconnected));
}
