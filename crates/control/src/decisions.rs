//! Session-relative power decisions. No wall clock, process names or sensor log.
use rimepilot_hardware::profiles::Decision;
use serde_json::{json, Value};
use std::{collections::VecDeque, time::Instant};

const LIMIT: usize = 8;

pub struct Decisions {
    start: Instant,
    entries: VecDeque<(u64, &'static str)>,
}

impl Default for Decisions {
    fn default() -> Self {
        Self { start: Instant::now(), entries: VecDeque::new() }
    }
}

impl Decisions {
    /// None is a game-only session waiting for its next match.
    pub fn record(&mut self, reason: Option<&str>) -> bool {
        let decision = match reason {
            None => "waiting",
            Some("cooldown") => "cooldown",
            Some(raw) => match Decision::parse(raw) {
                Some(d) => d.reason(),
                None => return false,
            },
        };
        if self.entries.back().is_some_and(|&(_, last)| last == decision) {
            return false;
        }
        if self.entries.len() == LIMIT {
            self.entries.pop_front();
        }
        self.entries.push_back((self.start.elapsed().as_secs(), decision));
        true
    }

    pub fn snapshot(&self) -> Value {
        Value::Array(self.entries.iter().rev().map(|(at, d)| json!([at, d])).collect())
    }
}

#[test]
fn session_decisions_are_bounded_deduplicated_and_private() {
    let mut log = Decisions::default();
    assert!(!log.record(Some("private.exe")));
    for _ in 0..12 {
        for reason in [None, Some("power"), Some("thermal")] {
            assert!(log.record(reason));
            assert!(!log.record(reason));
        }
    }
    let rows = log.snapshot();
    assert_eq!(rows.as_array().unwrap().len(), LIMIT);
    assert_eq!(rows[0][1], "thermal");
    assert_eq!(rows[2][1], "waiting");
    assert!(!rows.to_string().contains("private"));
}
