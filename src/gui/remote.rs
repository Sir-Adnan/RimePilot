//! Presentation-side state. Both windows consume snapshots and submit intents.
//! No WMI handles or elevated filesystem/registry operations live here.
use super::{
    format_sensor, item, next_gpu_mode, pending_gpu_mode, restart_windows, row_id, settings, wide, App, Capabilities,
    Client, DestroyWindow, FanGroup, FanMode, GpuMode, GpuOc, IsIconic, IsWindowVisible, PostMessageW, Sensor,
    SetWindowTextW, HWND, ID_ENABLE, ID_SENSOR, ID_STATUS, LPARAM, WM_APP_BROKER, WPARAM,
};
use serde_json::{json, Value};

#[derive(Default)]
pub(super) struct Snapshot {
    pub settings: settings::Settings,
    pub caps: Capabilities,
    pub state: Value,
    features: Value,
}

fn decode_features(c: &Value) -> Capabilities {
    let yes = |key: &str| c[key] == true;
    Capabilities {
        fan_slots: c["slots"].as_u64().and_then(|n| u32::try_from(n).ok()).unwrap_or_default(),
        sensors: Sensor::ALL
            .into_iter()
            .zip(c["sensors"].as_array().into_iter().flatten())
            .filter_map(|(s, v)| (v == true).then_some(s))
            .collect(),
        zones: c["zones"].as_u64().and_then(|n| u8::try_from(n).ok()).unwrap_or_default(),
        turbo_led: yes("led"),
        turbo_flag: yes("watch"),
        gpu_oc: yes("oc"),
        gpu_mode: yes("mux"),
        kb_effects: yes("effects"),
        kb_timeout: yes("timeout"),
        lcd_overdrive: yes("lcd"),
        coolboost: yes("boost"),
        boot_animation: yes("boot"),
        usb_charge: yes("usb"),
        win_key: yes("win"),
        ..Default::default()
    }
}

impl Snapshot {
    pub fn live(&self) -> bool {
        self.features.is_object()
    }
    pub fn effective_fan_mode(&self, g: FanGroup) -> FanMode {
        self.state["effective"][g.index()].as_str().and_then(FanMode::parse).unwrap_or(FanMode::Auto)
    }
    pub fn effective_gpu_oc(&self) -> GpuOc {
        self.state["oc"].as_u64().and_then(|n| u8::try_from(n).ok()).and_then(GpuOc::from_u8).unwrap_or(GpuOc::Normal)
    }
}

impl App {
    pub(super) unsafe fn enable(&mut self) {
        if self.access == super::Access::Inspection
            || self.device.provider != super::Provider::Triton515
            || self.client.is_some()
            || !IsWindowVisible(self.hwnd).as_bool()
            || IsIconic(self.hwnd).as_bool()
        {
            return;
        }
        if !self.confirm_exclusive_control() {
            return;
        }
        self.monitor.reset();
        let raw = self.hwnd.0 as isize;
        self.client = Some(Client::open(move || {
            let _ = PostMessageW(Some(HWND(raw as *mut _)), WM_APP_BROKER, WPARAM(0), LPARAM(0));
        }));
        if self.view.is_none() {
            self.set_status("Waiting for Windows approval and firmware checks…");
        } else {
            self.present(None);
        }
    }
    pub(super) unsafe fn request(&self, key: &str, value: &Value) -> bool {
        if !self.ctl.live() {
            return false;
        }
        if self.client.as_ref().is_some_and(|c| c.send(key, value)) {
            return true;
        }
        self.set_status("Hardware session busy. Try again.");
        false
    }
    pub(super) unsafe fn present(&mut self, error: Option<&str>) {
        let live = self.ctl.live();
        let mut device = self.device.info(!live);
        device["canEnable"] = json!(!live && self.access == super::Access::Eligible);
        device["pending"] = json!(!live && self.client.is_some());
        device["error"] = json!(error);
        let visible = IsWindowVisible(self.hwnd).as_bool() && !IsIconic(self.hwnd).as_bool();
        let mut packet = json!({"device":device,"prefs":self.prefs,"visible":visible});
        if live {
            packet["state"] = self.ctl.state.clone();
            packet["caps"] = self.ctl.features.clone();
        } else {
            let (ac, battery) = crate::system::reported_power();
            packet["state"] = json!({});
            packet["caps"] = json!({});
            packet["samples"] = json!([]);
            packet["duty"] = json!([]);
            packet["ac"] = json!(ac);
            packet["battery"] = json!(battery);
        }
        self.send_ui(&packet);
        if visible {
            self.refresh_sensors();
        }
    }
    unsafe fn disconnected(&mut self, reason: &str) {
        let active = self.ctl.live();
        let fa = self.prefs["lang"] == "fa";
        let reason = crate::broker::session_notice(reason, fa)
            .or_else(|| if active { crate::broker::session_notice("lost-control", fa) } else { None })
            .unwrap_or(reason);
        self.client = None;
        self.restart_after_mux = None;
        self.ctl = Snapshot::default();
        self.tray(super::NIM_MODIFY, None);
        if self.view.is_some() {
            self.mini(false);
            self.present(Some(reason));
        } else if active {
            super::error_box(reason);
            let _ = DestroyWindow(self.hwnd);
        } else {
            self.set_status(reason);
        }
        if active {
            self.notify_if_hidden(reason);
        }
    }
    pub(super) unsafe fn reply(&mut self) {
        let Some(client) = &self.client else { return };
        let Ok(result) = client.replies.try_recv() else { return };
        let mut data = match result {
            Ok(d) => d,
            Err(reason) => return self.disconnected(&reason),
        };
        let first = data["caps"].is_object();
        if first {
            self.ctl.features = data["caps"].take();
            self.ctl.caps = decode_features(&self.ctl.features);
            if self.ctl.caps.gpu_mode {
                self.gpu_mode_next = Some(next_gpu_mode(self.gpu_mode_running, pending_gpu_mode()));
            }
            if self.view.is_none() {
                let _ = DestroyWindow(item(self.hwnd, ID_ENABLE));
                let _ = DestroyWindow(item(self.hwnd, ID_STATUS));
                self.build();
            }
        }
        if data["ok"] == "mux" {
            self.gpu_mode_next = data["mux"].as_u64().and_then(|n| u8::try_from(n).ok()).and_then(GpuMode::from_u8);
            if let Some(mode) = self.restart_after_mux.take().filter(|&m| Some(m) == self.gpu_mode_next) {
                if let Err(e) = restart_windows() {
                    self.set_status(&format!("{} selected. Restart manually ({e}).", mode.label()));
                }
            }
        } else if !data["error"].is_null() {
            self.restart_after_mux = None;
        }
        if let Some(ini) = data["ini"].as_str() {
            let previous_mode = self.ctl.state["mode"].clone();
            self.ctl.settings = settings::parse(ini);
            self.ctl.state = data["state"].take();
            if first || self.ctl.state["mode"] != previous_mode {
                self.tray(super::NIM_MODIFY, None);
            }
            self.ctl.state["mux"] = json!(self.gpu_mode_next.map(|m| m as u8));
            self.ctl.state["running"] = json!(self.gpu_mode_running as u8);
            if first && IsWindowVisible(self.hwnd).as_bool() && !IsIconic(self.hwnd).as_bool() {
                super::SetTimer(Some(self.hwnd), super::TIMER_SENSORS, super::SENSOR_PERIOD_MS, None);
            }
            if first && self.view.is_some() {
                self.present(None);
            } else {
                self.sync();
            }
            if first && self.view.is_none() {
                self.refresh_sensors();
            }
        }
        if data["samples"].is_array() {
            if self.view.is_some() {
                self.send_ui(&json!({"samples":data["samples"],"duty":data["duty"],"ac":data["ac"],"allowed":data["allowed"],"battery":data["battery"]}));
            } else {
                self.update_labels(&data);
            }
        }
        if let Some(status) = data["status"].as_str() {
            self.set_status(status);
            if !first {
                self.notify_if_hidden(status);
            }
        }
        if data["error"].is_string() || data["ok"].is_string() {
            if self.view.is_some() {
                self.send_ui(&json!({"ok":data["ok"],"error":data["error"],"note":data["note"]}));
            } else {
                self.set_status(data["error"].as_str().or(data["note"].as_str()).unwrap_or("Changes saved"));
            }
        }
    }
    unsafe fn update_labels(&mut self, data: &Value) {
        for (i, s) in Sensor::ALL.into_iter().enumerate() {
            let v = data["samples"][i].as_u64().and_then(|n| u16::try_from(n).ok());
            let duty = i.checked_sub(3).and_then(|j| data["duty"][j].as_u64()).and_then(|n| u8::try_from(n).ok());
            let text = format_sensor(s, v, duty);
            if self.sensor_text[i] != text {
                let _ = SetWindowTextW(item(self.hwnd, row_id(ID_SENSOR, i)), &wide(&text));
                self.sensor_text[i] = text;
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        controller::{mock::Mock, Controller},
        device::acer::{capabilities, state},
    };
    #[test]
    fn classic_receives_the_same_features_as_dashboard() {
        let hw = Mock::pt515();
        let caps = Capabilities::detect(&hw);
        let c = Controller::new(hw, caps, settings::Settings::default());
        let features = capabilities(&c);
        let view = Snapshot {
            caps: decode_features(&features),
            settings: settings::parse(&settings::serialize(&c.settings)),
            features,
            state: state(&c),
        };
        assert!(view.live());
        assert_eq!(view.caps.fan_slots, c.caps.fan_slots);
        assert_eq!(view.caps.sensors, c.caps.sensors);
        assert_eq!(view.settings, c.settings);
        assert_eq!(view.effective_gpu_oc(), c.effective_gpu_oc());
        for g in FanGroup::ALL {
            assert_eq!(view.effective_fan_mode(g), c.effective_fan_mode(g));
        }
    }
}
