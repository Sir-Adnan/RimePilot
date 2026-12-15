//! At most one charge sample per minute and one local health sample per UTC day.
//! Unknown slots stay empty, including after sleep or a clock adjustment.
use crate::BatteryPoint;
use std::{
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

pub fn minute() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() / 60
}

#[derive(Default)]
pub struct Charge(Vec<(u64, i32)>);
impl Charge {
    pub fn record(&mut self, now: u64, value: i32) -> bool {
        if let Some((t, last)) = self.0.last_mut() {
            if *t == now {
                let changed = *last != value;
                *last = value;
                return changed;
            }
            if *t > now {
                self.0.clear();
            }
        }
        self.0.retain(|(t, _)| *t < now && now - *t < 60);
        self.0.push((now, value));
        true
    }
    pub fn points(&self, now: u64) -> Vec<BatteryPoint> {
        slots(&self.0, now, 60)
    }
}

fn slots(data: &[(u64, i32)], now: u64, count: usize) -> Vec<BatteryPoint> {
    let mut result = vec![BatteryPoint { value: -1 }; count];
    for &(t, value) in data {
        if let Some(age) = now.checked_sub(t).filter(|a| *a < count as u64) {
            result[count - 1 - age as usize].value = value;
        }
    }
    result
}

pub fn health(path: Option<&Path>, today: u64, value: i32) -> (Vec<BatteryPoint>, bool) {
    let mut days = Vec::new();
    if let Some(path) = path {
        if std::fs::metadata(path).is_ok_and(|m| m.len() <= 2048) {
            days = std::fs::read(path)
                .ok()
                .and_then(|b| serde_json::from_slice::<Vec<(u64, i32)>>(&b).ok())
                .unwrap_or_default();
            if days.len() > 30 || days.windows(2).any(|w| w[0].0 >= w[1].0) {
                days.clear();
            }
            days.retain(|&(d, h)| d <= today && today - d < 30 && (0..=200).contains(&h));
        }
    }
    let mut saved = true;
    if value >= 0 && days.last().is_none_or(|v| v.0 != today) {
        days.push((today, value));
        if let Some(path) = path {
            saved = path.parent().is_some_and(|dir| {
                std::fs::create_dir_all(dir).and_then(|_| std::fs::write(path, serde_json::to_vec(&days)?)).is_ok()
            });
        }
    }
    (slots(&days, today, 30), saved)
}

#[test]
fn charge_window_has_gaps_without_replaying_old_data() {
    let mut c = Charge::default();
    for i in 0..=65 {
        c.record(i, 20);
    }
    assert_eq!(c.0.len(), 60);
    assert!(!c.record(65, 20));
    assert!(c.record(65, 19));
    c.record(67, 18);
    let points = c.points(67);
    assert_eq!((points[57].value, points[58].value, points[59].value), (19, -1, 18));
    c.record(10, 21);
    assert_eq!(c.0, [(10, 21)]);
}

#[test]
fn daily_history_is_bounded_and_inspect_has_no_disk_access() {
    let p = std::env::temp_dir().join(format!("rimepilot-days-{}-{}.json", std::process::id(), minute()));
    let file = Some(p.as_path());
    for day in 100..140 {
        assert!(health(file, day, 93).1);
    }
    assert_eq!(health(file, 139, 92).0[29].value, 93);
    assert_eq!(health(None, 139, 92).0[28].value, -1);
    let data = health(file, 142, -1).0;
    assert_eq!(data.iter().filter(|v| v.value >= 0).count(), 27);
    std::fs::write(&p, "[[142,5000]]").unwrap();
    assert!(health(file, 142, -1).0.iter().all(|v| v.value == -1));
    std::fs::remove_file(p).unwrap();
}
