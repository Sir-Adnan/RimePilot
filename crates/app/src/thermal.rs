//! Read-only display data. Never feeds the fan controller or device eligibility.
use crate::{Dashboard, Heat};
use rimepilot_hardware::protocol::{MAX_FAN_RPM, VALID_TEMP_C};
use serde_json::Value;
use slint::{ComponentHandle, ModelRc, SharedString};
use std::{
    sync::mpsc::{sync_channel, SyncSender},
    time::{Duration, Instant},
};
use windows::Wdk::Graphics::Direct3D::{
    D3DKMTCloseAdapter, D3DKMTEnumAdapters2, D3DKMTQueryAdapterInfo, D3DKMT_ADAPTERINFO, D3DKMT_ADAPTER_PERFDATA,
    D3DKMT_CLOSEADAPTER, D3DKMT_ENUMADAPTERS2, D3DKMT_QUERYADAPTERINFO, KMTQAITYPE_ADAPTERPERFDATA,
};

/// Match the 72 animated duty marks exactly, in a normalized 1000-unit square.
pub fn duty_ring() -> impl Fn(i32) -> SharedString {
    use std::fmt::Write;
    let mut path = String::with_capacity(2400);
    let mut ends = [0; 73];
    for i in 0..72 {
        let (x, y) = (i as f32 * std::f32::consts::TAU / 72.).sin_cos();
        for (command, radius) in [('M', 482.), ('L', 448.)] {
            write!(path, "{command}{:.2} {:.2}", 500. + x * radius, 500. - y * radius).unwrap();
        }
        ends[i + 1] = path.len();
    }
    let full = SharedString::from(path.as_str());
    move |ticks| match ticks {
        ..=0 => SharedString::default(),
        72.. => full.clone(),
        n => SharedString::from(&full[..ends[n as usize]]),
    }
}

#[test]
fn duty_paths_share_the_same_tick_geometry() {
    let path = duty_ring();
    let full = path(72);
    for n in -1..=73 {
        let p = path(n);
        assert!(full.starts_with(p.as_str()));
        assert_eq!(p.matches('M').count(), n.clamp(0, 72) as usize);
        assert_eq!(p.matches('L').count(), n.clamp(0, 72) as usize);
    }
}

fn degrees(tenths: u32) -> Option<i32> {
    (10..=1250).contains(&tenths).then(|| ((tenths + 5) / 10) as i32)
}

// WDDM reports tenths of a degree. Use the highest valid reading when multiple
// display adapters report. Release every handle opened by enumeration.
fn windows_gpu() -> Option<i32> {
    let mut list = [D3DKMT_ADAPTERINFO::default(); 16];
    let mut request = D3DKMT_ENUMADAPTERS2 { NumAdapters: list.len() as u32, pAdapters: list.as_mut_ptr() };
    // SAFETY: list and request remain writable for the duration of the synchronous call.
    if unsafe { D3DKMTEnumAdapters2(&mut request) }.is_err() {
        return None;
    }
    let mut highest = None;
    for adapter in list.iter().take(request.NumAdapters as usize) {
        let mut data = D3DKMT_ADAPTER_PERFDATA::default();
        let h = adapter.hAdapter;
        let mut query = D3DKMT_QUERYADAPTERINFO {
            hAdapter: h,
            Type: KMTQAITYPE_ADAPTERPERFDATA,
            pPrivateDriverData: (&raw mut data).cast(),
            PrivateDriverDataSize: size_of_val(&data) as u32,
        };
        // SAFETY: query points at a correctly sized output, and h belongs to this iteration.
        unsafe {
            let result = D3DKMTQueryAdapterInfo(&mut query);
            let _ = D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: h });
            if result.is_ok() {
                highest = highest.max(degrees(data.Temperature));
            }
        }
    }
    highest
}

pub struct Sensors {
    acer: [i32; 6],
    duty: [i32; 3],
    gpu: i32,
    source: Option<Instant>,
    gpu_sample: Option<Instant>,
    tx: Option<SyncSender<()>>,
    pending: bool,
    discard_pending: bool,
}
impl Default for Sensors {
    fn default() -> Self {
        Self {
            duty: [-1; 3],
            acer: [-1; 6],
            gpu: -1,
            source: None,
            gpu_sample: None,
            tx: None,
            pending: false,
            discard_pending: false,
        }
    }
}
/// Vendor samples only. Keep the Windows display fallback out of hardware validation.
pub(crate) fn vendor_values(packet: &Value) -> [Option<u16>; 6] {
    std::array::from_fn(|i| {
        packet["samples"][i].as_u64().and_then(|v| u16::try_from(v).ok()).filter(|v| {
            if i < 3 {
                VALID_TEMP_C.contains(v)
            } else {
                *v <= MAX_FAN_RPM
            }
        })
    })
}

impl Sensors {
    /// Complete Acer readings only, without the display-only Windows GPU fallback.
    pub fn pair(&self) -> Option<[u16; 2]> {
        Some([self.acer[0].try_into().ok()?, self.acer[1].try_into().ok()?])
    }

    // Keep at most one worker even if the driver is still answering a pre-sleep query.
    pub fn invalidate(&mut self, ui: &Dashboard) {
        *self = Self { tx: self.tx.take(), pending: self.pending, discard_pending: self.pending, ..Self::default() };
        self.display(ui);
    }
    pub fn packet(&mut self, ui: &Dashboard, packet: &Value) {
        self.acer = vendor_values(packet).map(|v| v.map_or(-1, i32::from));
        self.duty = std::array::from_fn(|i| packet["duty"][i].as_u64().filter(|n| *n <= 100).map_or(-1, |v| v as i32));
        self.source = Some(Instant::now());
        if self.acer[1] >= 0 {
            self.gpu = -1;
            self.gpu_sample = None;
        }
        self.display(ui);
        if self.acer[1] >= 0 {
            ui.invoke_record_heat();
        }
    }
    pub fn poll(&mut self, ui: &Dashboard) {
        if ui.get_paused() && !ui.global::<crate::Play>().get_tracking() {
            return;
        }
        if self.source.is_some_and(|when| when.elapsed() > Duration::from_secs(5)) {
            self.acer = [-1; 6];
            self.source = None;
            self.duty = [-1; 3];
            self.display(ui);
        }
        if self.gpu_sample.is_some_and(|when| when.elapsed() > Duration::from_secs(5)) {
            self.gpu_sample = None;
            self.gpu = -1;
            self.display(ui);
        }
        if self.acer[1] >= 0 || self.pending {
            return;
        }
        if self.tx.is_none() {
            let (tx, rx) = sync_channel(1);
            let weak = ui.as_weak();
            if std::thread::Builder::new()
                .name("display-temperature".into())
                .spawn(move || {
                    while rx.recv().is_ok() {
                        let value = windows_gpu().unwrap_or(-1);
                        if weak.upgrade_in_event_loop(move |ui| ui.invoke_display_gpu(value)).is_err() {
                            break;
                        }
                    }
                })
                .is_ok()
            {
                self.tx = Some(tx);
            }
        }
        self.pending = self.tx.as_ref().is_some_and(|tx| tx.try_send(()).is_ok());
    }
    pub fn receive(&mut self, ui: &Dashboard, value: i32) {
        self.pending = false;
        if std::mem::take(&mut self.discard_pending) {
            return;
        }
        if self.acer[1] < 0 && (!ui.get_paused() || ui.global::<crate::Play>().get_tracking()) {
            self.gpu = value;
            self.gpu_sample = Some(Instant::now());
            self.display(ui);
            ui.invoke_record_heat();
        }
    }
    fn display(&self, ui: &Dashboard) {
        let mut data = self.acer;
        let windows = data[1] < 0 && self.gpu >= 0;
        if windows {
            data[1] = self.gpu;
        }
        let heat = Heat {
            cpu_duty: self.duty[0],
            gpu_duty: self.duty[1],
            third_duty: self.duty[2],
            third: data[5],
            system: data[2],
            cpu: data[0],
            gpu: data[1],
            cpu_rpm: data[3],
            gpu_rpm: data[4],
            windows,
        };
        // Keep the HUD and history current without invalidating the hidden
        // dashboard or allocating formatted labels on every RPM change.
        if ui.get_game_covered() {
            ui.set_game_heat(heat);
            return;
        }
        publish(ui, heat);
    }
}

pub fn publish(ui: &Dashboard, heat: Heat) {
    let data = [heat.cpu, heat.gpu, heat.system, heat.cpu_rpm, heat.gpu_rpm, heat.third];
    // Preserve the timestamp and history sample even when the visible
    // values are unchanged. Only the sensor list needs formatted strings.
    let old = ui.get_heat();
    if heat == old {
        return;
    }
    if data != [old.cpu, old.gpu, old.system, old.cpu_rpm, old.gpu_rpm, old.third] {
        let values: [SharedString; 6] = std::array::from_fn(|i| {
            let v = data[i];
            if v < 0 {
                "—".into()
            } else {
                format!("{} {}", v, if i < 3 { "°C" } else { "RPM" }).into()
            }
        });
        ui.set_sensors(ModelRc::from(values.as_slice()));
    }
    ui.set_heat(heat);
}

#[test]
fn graphics_temperature_decodes_tenths_and_rejects_sentinels() {
    assert_eq!(degrees(635), Some(64));
    for t in [0, 1251, u32::MAX] {
        assert_eq!(degrees(t), None);
    }
}

#[cfg(test)]
pub fn check_late_reading(ui: &Dashboard) {
    let mut sensors = Sensors { pending: true, ..Default::default() };
    sensors.invalidate(ui);
    sensors.receive(ui, 74);
    assert_eq!(ui.get_heat().gpu, -1);
    sensors.receive(ui, 56);
    assert_eq!(ui.get_heat().gpu, 56);
}
