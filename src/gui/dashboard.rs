//! The dashboard can request controller operations, never raw firmware or OS commands.
use super::{settings, App, GpuMode, IsIconic, IsWindowVisible, Rgb};
#[cfg(test)]
use crate::device::acer::{apply, capabilities, state};

use serde_json::{json, Value};

fn valid_preferences(p: &Value) -> bool {
    matches!(p["lang"].as_str(), Some("fa" | "en"))
        && matches!(p["theme"].as_str(), Some("ice" | "forest" | "ember" | "violet" | "snow" | "carbon"))
        && ["closeTray", "minimizeTray", "rememberSize"].iter().all(|key| p.get(*key).is_none_or(Value::is_boolean))
        && p["motion"].is_boolean()
        && p["dynamic"].is_boolean()
        && p["accent"].as_str().is_some_and(|hex| hex.starts_with('#'))
        && p["accent"].as_str().and_then(Rgb::parse_hex).is_some()
        && p["games"].as_array().is_some_and(|games| {
            games.len() <= 32
                && games.iter().all(|g| {
                    g["name"].as_str().is_some_and(|s| !s.trim().is_empty() && s.chars().count() <= 48)
                        && matches!(g["mode"].as_str(), Some("eco" | "balanced" | "turbo"))
                })
        })
}
pub(super) fn preferences() -> Value {
    settings::path()
        .and_then(|p| std::fs::read(p.with_file_name("appearance.json")).ok())
        .filter(|b| b.len() <= 16384)
        .and_then(|b| serde_json::from_slice(&b).ok())
        .filter(valid_preferences)
        .unwrap_or_default()
}
pub(super) fn save_preferences(p: &Value) -> bool {
    let Some(path) = settings::path() else { return false };
    if !valid_preferences(p) {
        return false;
    }
    let path = path.with_file_name("appearance.json");
    (|| -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        std::fs::write(&tmp, p.to_string())?;
        std::fs::rename(tmp, path)
    })()
    .is_ok()
}

impl App {
    pub(super) unsafe fn send_ui(&self, data: &Value) {
        if let Some(view) = &self.view {
            view.send(data);
        }
    }
    pub(super) unsafe fn sync_ui(&self) {
        self.send_ui(&json!({"state":self.ctl.state}));
    }
    pub(super) unsafe fn command(&mut self) {
        let Some(view) = self.view.as_mut() else { return };
        let Ok(request) = view.inbox.try_recv() else { return };
        let Some(key) = request[0].as_str() else { return };
        let v = &request[1];
        if key == "ready" && !view.ready {
            self.install_caption();
            let Some(view) = self.view.as_mut() else {
                return;
            };
            view.ready = true;
            self.sync_caption();
            self.present(None);
            return;
        }
        if !view.ready || !IsWindowVisible(self.hwnd).as_bool() || IsIconic(self.hwnd).as_bool() {
            return;
        }
        match key {
            "prefs" => {
                if save_preferences(v) {
                    self.prefs = v.clone();
                    self.tray(super::NIM_MODIFY, None);
                } else {
                    self.send_ui(&json!({"error":"save"}));
                }
            }
            "frameColor" if view.custom_frame => {
                if let Some(color) = v.as_str().and_then(Rgb::parse_hex) {
                    self.frame_color(color);
                }
            }
            "tray" => self.hide(),
            "minimize" | "maximize" | "close" => self.caption_action(key),
            "resetWindow" if view.saved.is_none() => self.reset_window(),
            "exit" => {
                let _ = super::DestroyWindow(self.hwnd);
            }
            "retrySensors" if self.can_monitor() => {
                self.monitor.reset();
                self.refresh_sensors();
            }
            _ if self.access == super::Access::Inspection => {}
            "enable" if v == true => self.enable(),
            _ if !self.ctl.live() => {}
            "mini" => self.mini(v == true),
            "mux" => {
                if let Some(m) = v.as_u64().and_then(|n| u8::try_from(n).ok()).and_then(GpuMode::from_u8) {
                    self.confirm_gpu_mode(m);
                }
            }
            "mode" | "fan" | "pct" | "curve" | "oc" | "lcd" | "boost" | "win" | "boot" | "usb" | "timeout"
            | "watch" | "zone" | "brightness" | "effect" | "direction" | "speed" | "color" => {
                self.request(key, v);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controller::Controller;
    use crate::controller::{mock::Mock, Capabilities};
    fn sample() -> Controller<Mock> {
        let hw = Mock::pt515();
        let caps = Capabilities::detect(&hw);
        Controller::new(hw, caps, settings::Settings::default())
    }
    #[test]
    fn zones_are_a_mask_and_preferences_are_separate() {
        let mut c = sample();
        c.caps.zones = 0b0101;
        assert_eq!(capabilities(&c)["zones"], 5);
        assert!(apply(&mut c, "zone", &json!([1, "#ffffff"])).is_err());
        let mut p = json!({"lang":"fa","theme":"ice","accent":"#77ccff","motion":true,"dynamic":true,"games":[{"name":"بازی","mode":"eco"}]});
        assert!(valid_preferences(&p));
        p["minimizeTray"] = json!("wrong");
        assert!(!valid_preferences(&p));
        p["minimizeTray"] = json!(true);
        assert!(valid_preferences(&p));
        p["games"][0]["mode"] = json!("unknown");
        assert!(!valid_preferences(&p));
        assert_eq!(c.hw.sets().len(), 0);
    }

    #[test]
    #[ignore = "Requires a local WebView2 runtime and a desktop session"]
    fn embedded_dashboard_mounts_without_hardware() {
        use crate::gui::{create_main_window, view::View, HICON, WM_APP_UI};
        use windows::Win32::{
            System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED},
            UI::WindowsAndMessaging::{
                DestroyWindow, DispatchMessageW, GetMessageW, SetTimer, TranslateMessage, MSG, WM_TIMER,
            },
        };
        let c = sample();
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap();
            let (hwnd, _) = create_main_window(HICON::default(), HICON::default(), super::super::CLASS).unwrap();
            let mut view = View::create(hwnd).unwrap();
            let mut msg = MSG::default();
            SetTimer(Some(hwnd), 123, 12000, None);
            let mut mounted = false;
            while GetMessageW(&raw mut msg, None, 0, 0).0 > 0 {
                if msg.hwnd == hwnd && msg.message == WM_TIMER && msg.wParam.0 == 123 {
                    break;
                }
                if msg.hwnd == hwnd && msg.message == WM_APP_UI {
                    let message = view.inbox.try_recv().unwrap();
                    if message[0] == "ready" {
                        view.ready = true;
                        view.send(&json!({"caps":capabilities(&c),"state":state(&c),"test":true,
                            "device":{"model":"Test","readonly":false},"visible":false}));
                    } else {
                        assert_eq!(message, json!(["mounted", 2]));
                        mounted = true;
                        break;
                    }
                }
                let _ = TranslateMessage(&raw const msg);
                DispatchMessageW(&raw const msg);
            }
            drop(view);
            DestroyWindow(hwnd).unwrap();
            assert!(mounted, "Timed out waiting for dashboard");
        }
    }
}
