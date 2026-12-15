//! User-session PDH query. All raw identifiers stay in this worker.
use windows::{
    core::{w, Owned, PCWSTR},
    Win32::System::Performance::*,
};

#[derive(Default, Clone, Copy, Debug)]
pub(super) struct Graphics {
    pub busy: Option<u8>,
    pub render: Option<u8>,
    pub foreground_3d: u8,
    pub foreground_render: u8,
    pub decode: u8,
    pub memory_mib: Option<i32>,
}

#[derive(Default)]
struct Engines {
    // Adapter LUID, physical adapter and engine number. Aggregate processes
    // on the same engine before comparing different engines.
    totals: Vec<((u64, u32, u32), f64)>,
    foreground: f64,
    focused_render: f64,
    video: f64,
    render: f64,
}

fn percent(value: f64) -> u8 {
    value.round().clamp(0., 100.) as u8
}

impl Engines {
    fn add(&mut self, name: &str, value: f64, focus: u32) -> Option<()> {
        let (pid, engine) = name.strip_prefix("pid_")?.split_once("_luid_")?;
        let pid = pid.parse::<u32>().ok()?;
        let (luid, engine) = engine.split_once("_phys_")?;
        let (high, low) = luid.split_once('_')?;
        let hex = |s: &str| u32::from_str_radix(s.strip_prefix("0x")?, 16).ok();
        let id = u64::from(hex(high)?) << 32 | u64::from(hex(low)?);
        let (phys, engine) = engine.split_once("_eng_")?;
        let (index, kind) = engine.split_once("_engtype_")?;
        let key = (id, phys.parse().ok()?, index.parse().ok()?);
        let total = if let Some((_, total)) = self.totals.iter_mut().find(|(k, _)| *k == key) {
            *total += value;
            *total
        } else {
            self.totals.push((key, value));
            value
        };
        if kind.starts_with("videodecode") {
            self.video = self.video.max(total);
        } else if kind == "3d" || kind.starts_with("compute") || kind.starts_with("graphics") {
            self.render = self.render.max(total);
            if pid == focus && focus > 4 {
                self.focused_render = self.focused_render.max(value);
                if kind == "3d" {
                    self.foreground = self.foreground.max(value);
                }
            }
        }
        Some(())
    }

    fn finish(&self) -> Graphics {
        let busy = self.totals.iter().map(|(_, v)| *v).reduce(f64::max).map(percent);
        Graphics {
            busy,
            render: busy.map(|_| percent(self.render)),
            foreground_3d: percent(self.foreground),
            foreground_render: percent(self.focused_render),
            decode: percent(self.video),
            memory_mib: None,
        }
    }
}

type Item = PDH_FMT_COUNTERVALUE_ITEM_W;

pub(super) struct Counters {
    query: Owned<PDH_HQUERY>,
    engine: PDH_HCOUNTER,
    memory: PDH_HCOUNTER,
    buffer: Vec<Item>,
    engines: Engines,
}

impl Counters {
    pub fn open() -> Option<Self> {
        let mut query = PDH_HQUERY::default();
        // PDH owns both counters until the query handle is closed.
        unsafe {
            if PdhOpenQueryW(PCWSTR::null(), 0, &raw mut query) != 0 {
                return None;
            }
            let query = Owned::new(query);
            let add = |path: PCWSTR| {
                let mut counter = PDH_HCOUNTER::default();
                if PdhAddEnglishCounterW(*query, path, 0, &raw mut counter) == 0 {
                    counter
                } else {
                    PDH_HCOUNTER::default()
                }
            };
            let engine = add(w!(r"\GPU Engine(*)\Utilization Percentage"));
            let memory = add(w!(r"\GPU Adapter Memory(*)\Dedicated Usage"));
            if engine.is_invalid() && memory.is_invalid() {
                return None;
            }
            PdhCollectQueryData(*query);
            Some(Self { query, engine, memory, buffer: Vec::new(), engines: Engines::default() })
        }
    }

    fn rows(buffer: &mut Vec<Item>, counter: PDH_HCOUNTER, format: PDH_FMT, mut visit: impl FnMut(&Item)) {
        if counter.is_invalid() {
            return;
        }
        let (mut bytes, mut count) = (0, 0);
        // The API writes aligned items and their UTF-16 names into one buffer.
        // Consume the names synchronously before the next query can reuse it.
        unsafe {
            if PdhGetFormattedCounterArrayW(counter, format, &raw mut bytes, &raw mut count, None) != PDH_MORE_DATA
                || bytes == 0
                || bytes > 2 * 1024 * 1024
            {
                return;
            }
            let len = (bytes as usize).div_ceil(size_of::<Item>());
            if buffer.len() < len {
                buffer.resize(len, Item::default());
            }
            if PdhGetFormattedCounterArrayW(counter, format, &raw mut bytes, &raw mut count, Some(buffer.as_mut_ptr()))
                != 0
                || count as usize > len
            {
                return;
            }
            for row in &buffer[..count as usize] {
                if matches!(row.FmtValue.CStatus, PDH_CSTATUS_VALID_DATA | PDH_CSTATUS_NEW_DATA)
                    && !row.szName.is_null()
                {
                    visit(row);
                }
            }
        }
    }

    pub fn read(&mut self, focus: u32) -> Graphics {
        if unsafe { PdhCollectQueryData(*self.query) } != 0 {
            return Graphics::default();
        }
        self.engines.totals.clear();
        self.engines.foreground = 0.;
        self.engines.focused_render = 0.;
        self.engines.render = 0.;
        self.engines.video = 0.;
        Self::rows(&mut self.buffer, self.engine, PDH_FMT_DOUBLE, |row| {
            let value = unsafe { row.FmtValue.Anonymous.doubleValue };
            // Parse at least one valid row to distinguish idle from missing.
            // Subsequent zero rows cannot add load to any engine.
            if !value.is_finite() || value < 0. || (value == 0. && !self.engines.totals.is_empty()) {
                return;
            }
            let wide = unsafe { row.szName.as_wide() };
            let mut ascii = [0_u8; 192];
            if wide.len() > ascii.len() {
                return;
            }
            for (out, &code) in ascii.iter_mut().zip(wide) {
                if code > 127 {
                    return;
                }
                *out = (code as u8).to_ascii_lowercase();
            }
            if let Ok(name) = std::str::from_utf8(&ascii[..wide.len()]) {
                self.engines.add(name, value, focus);
            }
        });
        let mut data = self.engines.finish();
        let mut sum = None;
        Self::rows(&mut self.buffer, self.memory, PDH_FMT_LARGE, |row| {
            let bytes = unsafe { row.FmtValue.Anonymous.largeValue };
            if bytes >= 0 {
                sum = Some(sum.unwrap_or(0_i64).saturating_add(bytes));
            }
        });
        data.memory_mib = sum.and_then(|v| i32::try_from(v >> 20).ok());
        data
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engines_are_aggregated_per_adapter_and_video_is_separate() {
        let mut data = Engines::default();
        assert_eq!(data.finish().busy, None);
        for (pid, low, engine, value) in [
            (9, 1, "0_engtype_3d", 35.),
            (12, 1, "0_engtype_3d", 27.),
            (9, 2, "0_engtype_3d", 23.),
            (9, 2, "1_engtype_videodecode", 86.),
        ] {
            data.add(&format!("pid_{pid}_luid_0x0_0x{low}_phys_0_eng_{engine}"), value, 9).unwrap();
        }
        let g = data.finish();
        assert_eq!((g.busy, g.render, g.foreground_3d, g.decode), (Some(86), Some(62), 35, 86));
        data.add("pid_9_luid_0x0_0x2_phys_0_eng_2_engtype_compute_0", 78., 9).unwrap();
        let rendered = data.finish();
        assert_eq!((rendered.foreground_3d, rendered.foreground_render), (35, 78));
        assert!(data.add("unrecognized", 99., 0).is_none());
    }

    #[test]
    #[ignore = "read-only check on a Windows desktop with GPU performance counters"]
    fn live_gpu_counters() {
        let mut query = Counters::open().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(1500));
        let data = query.read(0);
        println!("{data:?}");
        assert!(data.busy.is_some() && data.memory_mib.is_some());
    }
}
