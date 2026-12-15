//! Translate the vendor-neutral dashboard contract into Acer controller operations.
//! No window handles, scheduling, persistence, command lines or raw firmware calls here.
use crate::{
    controller::{Backend, Controller, Error},
    fan_curve::FanCurve,
    protocol::{Direction, FanGroup, FanMode, GpuOc, KbEffect, Rgb, Sensor, KB_BRIGHTNESS_STEP},
};
use serde_json::{json, Value};

fn mode<B: Backend>(ctl: &Controller<B>) -> &'static str {
    let s = &ctl.settings;
    if s.turbo {
        "turbo"
    } else if s.eco {
        "eco"
    } else if s.balanced {
        "balanced"
    } else {
        "manual"
    }
}

pub(crate) fn capabilities<B: Backend>(ctl: &Controller<B>) -> Value {
    let c = &ctl.caps;
    json!({
        "slots":c.fan_slots,"led":c.turbo_led,"fans": FanGroup::ALL.map(|g|c.has_group(g)),
        "sensors": Sensor::ALL.map(|x|c.sensors.contains(&x)),
        "zones":c.zones,"effects":c.kb_effects, "timeout":c.kb_timeout,
        "boost":c.coolboost,"watch":c.turbo_flag,"lcd":c.lcd_overdrive,"boot":c.boot_animation,
        "usb":c.usb_charge,"win":c.win_key,"oc":c.gpu_oc,"mux":c.gpu_mode,
        "balanced":c.fan_slots!=0,"turbo":c.turbo_led||c.gpu_oc||c.fan_slots!=0,"eco":true
    })
}

pub(crate) fn compatible(c: &crate::controller::Capabilities) -> bool {
    c.fan_slots == 0b1_1001 && c.sensors.contains(&Sensor::CpuTemp) && c.sensors.contains(&Sensor::GpuTemp)
}
pub(crate) fn sensor_values<B: Backend>(ctl: &Controller<B>) -> [Option<u16>; 6] {
    let mut samples = [None; 6];
    for (s, value) in ctl.read_sensors() {
        if let Some(i) = Sensor::ALL.iter().position(|&k| k == s) {
            samples[i] = value;
        }
    }
    samples
}

pub(crate) fn readings<B: Backend>(ctl: &Controller<B>) -> Value {
    let samples = sensor_values(ctl);
    let duty = [Sensor::CpuFan, Sensor::GpuFan, Sensor::Fan3].map(|s| ctl.read_fan_duty(s));
    json!({"samples":samples,"duty":duty})
}

pub(crate) fn state<B: Backend>(ctl: &Controller<B>) -> Value {
    let s = &ctl.settings;
    json!({
      "effective":FanGroup::ALL.map(|g|ctl.effective_fan_mode(g).as_str()),"mode":mode(ctl),"fan":s.fan_mode.map(FanMode::as_str),"pct":s.fan_pct,
      "target":FanGroup::ALL.map(|g|ctl.effective_fan_pct(g)),
      "fallback":ctl.active_curve().is_some()&&ctl.curve_fell_back_to_auto,
      "oc":ctl.effective_gpu_oc() as u8, "cap":s.eco_gpu_mhz,
      "lcd":s.lcd_overdrive,"boost":s.coolboost,"watch":s.turbo_button,
      "win":s.win_key,"usb":s.usb_charge,"boot":s.boot_animation,"timeout":s.kb_timeout,
      "effect":s.kb.effect as u8,"direction":s.kb.direction as u8,"speed":s.kb.speed.max(1),
      "brightness":s.kb.brightness,"color":s.kb.color.to_hex(),"zones":s.zones.map(Rgb::to_hex),
      "balanced":s.balanced_curve.points(),"eco":s.eco_curve.points()
    })
}

const BAD: Error = Error::Range("Dashboard command");
fn number(v: &Value) -> Result<u8, Error> {
    v.as_u64().and_then(|n| u8::try_from(n).ok()).ok_or(BAD)
}
fn color(v: &Value) -> Result<Rgb, Error> {
    v.as_str().and_then(Rgb::parse_hex).ok_or(BAD)
}
fn group(v: &Value) -> Result<FanGroup, Error> {
    FanGroup::ALL.get(usize::from(number(v)?)).copied().ok_or(BAD)
}

pub(crate) fn apply<B: Backend>(ctl: &mut Controller<B>, key: &str, v: &Value) -> Result<Option<String>, Error> {
    let flag = || v.as_bool().ok_or(BAD);
    match key {
        "mode" => match v.as_str().ok_or(BAD)? {
            name if name == mode(ctl) => {}
            "auto" => ctl.set_auto_fans()?,
            "eco" => return ctl.set_eco(true),
            "turbo" => ctl.set_turbo(true)?,
            "balanced" => ctl.set_balanced(true)?,
            "manual" if ctl.settings.turbo => ctl.set_turbo(false)?,
            "manual" if ctl.settings.eco => return ctl.set_eco(false),
            "manual" => ctl.set_balanced(false)?,
            _ => return Err(BAD),
        },
        "fan" => ctl.set_fan_mode(group(&v[0])?, v[1].as_str().and_then(FanMode::parse).ok_or(BAD)?)?,
        "pct" => {
            let g = group(&v[0])?;
            if !ctl.caps.has_group(g) || mode(ctl) != "manual" || ctl.settings.fan_mode[g.index()] != FanMode::Custom {
                return Err(BAD);
            }
            ctl.set_fan_pct(g, number(&v[1])?)?;
        }
        "curve" if ctl.caps.fan_slots != 0 => {
            let curve = v[1].as_str().and_then(FanCurve::parse).ok_or(BAD)?;
            // Active tracks consume the new points on the next normal tick, retaining ramp limits.
            match v[0].as_str() {
                Some("eco") => ctl.settings.eco_curve = curve,
                Some("balanced") => ctl.settings.balanced_curve = curve,
                _ => return Err(BAD),
            }
        }
        "oc" => ctl.set_gpu_oc(GpuOc::from_u8(number(v)?).ok_or(BAD)?)?,
        "lcd" => ctl.set_lcd_overdrive(flag()?)?,
        "boost" => ctl.set_coolboost(flag()?)?,
        "win" => ctl.set_win_key(flag()?)?,
        "boot" => ctl.set_boot_animation(flag()?)?,
        "usb" => ctl.set_usb_charge(number(v)?)?,
        "timeout" => ctl.set_kb_timeout(number(v)?)?,
        "watch" if ctl.caps.turbo_flag => ctl.settings.turbo_button = flag()?,
        "palette" => {
            let [left, mid_left, mid_right, right] = v.as_array().ok_or(BAD)?.as_slice() else {
                return Err(BAD);
            };
            ctl.set_palette([color(left)?, color(mid_left)?, color(mid_right)?, color(right)?])?;
        }
        "zone" => ctl.set_zone_color(usize::from(number(&v[0])?), color(&v[1])?)?,
        "brightness" | "effect" | "direction" | "speed" | "color" => {
            let mut kb = ctl.settings.kb;
            match key {
                "brightness" if number(v)? % KB_BRIGHTNESS_STEP == 0 => kb.brightness = number(v)?,
                "effect" => kb.effect = KbEffect::from_u8(number(v)?).ok_or(BAD)?,
                "direction" => {
                    kb.direction = match number(v)? {
                        1 => Direction::RightToLeft,
                        2 => Direction::LeftToRight,
                        _ => return Err(BAD),
                    }
                }
                "speed" if number(v)? > 0 => kb.speed = number(v)?,
                "color" => kb.color = color(v)?,
                _ => return Err(BAD),
            }
            ctl.set_kb(kb)?;
        }
        _ => return Err(BAD),
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controller::{mock::Mock, Capabilities};
    use crate::settings;
    fn sample() -> Controller<Mock> {
        let hw = Mock::pt515();
        let caps = Capabilities::detect(&hw);
        Controller::new(hw, caps, settings::Settings::default())
    }
    #[test]
    fn invalid_commands_do_not_write() {
        let mut c = sample();
        let before = state(&c);
        for (key, v) in [
            ("fan", json!([2, "max"])),
            ("pct", json!([0, 88])),
            ("oc", json!(256)),
            ("curve", json!(["eco", "55:20,90:90"])),
            ("speed", json!(0)),
            ("direction", json!(4)),
            ("zone", json!([200, "#abcdff"])),
            ("palette", json!(["#ff0000"])),
            ("palette", json!(["#000000", "#111111", "#aaaaaa", "nope"])),
            ("brightness", json!(45)),
            ("boot", json!("false")),
            ("shell", json!(1)),
        ] {
            assert!(apply(&mut c, key, &v).is_err());
        }
        assert_eq!(before, state(&c));
        assert_eq!(c.hw.sets().len(), 0);
    }
    #[test]
    fn palette_honors_zone_mask_and_restores_settings_on_failure() {
        use crate::protocol::Method::SetGamingRgbKb;
        let mut c = sample();
        c.caps.zones = 5;
        let old = c.settings.zones;
        let input = json!(["#ff0000", "#00ff00", "#0000ff", "#ffffff"]);
        *c.hw.fail.borrow_mut() = Some((SetGamingRgbKb, 1));
        assert!(apply(&mut c, "palette", &input).is_err());
        assert_eq!(c.settings.zones, old);
        *c.hw.fail.borrow_mut() = None;
        c.hw.take();
        apply(&mut c, "palette", &input).unwrap();
        assert_eq!(c.settings.zones, [Rgb::new(255, 0, 0), old[1], Rgb::new(0, 0, 255), old[3]]);
        assert_eq!(c.hw.sets().iter().filter(|(m, _)| *m == SetGamingRgbKb).count(), 2);
        apply(&mut c, "effect", &json!(1)).unwrap();
        assert!(apply(&mut c, "palette", &input).is_err());
    }
    #[test]
    fn auto_leaves_profiles_and_sets_both_groups_together() {
        use crate::protocol::Method::SetGamingFanBehavior;
        let mut c = sample();
        for profile in ["balanced", "eco", "turbo"] {
            c.power.update(true, Some(90));
            c.set_fan_mode(FanGroup::Cpu, FanMode::Custom).unwrap();
            c.set_fan_mode(FanGroup::Gpu, FanMode::Max).unwrap();
            apply(&mut c, "mode", &json!(profile)).unwrap();
            let previous = state(&c);
            *c.hw.fail.borrow_mut() = Some((SetGamingFanBehavior, 2));
            assert!(apply(&mut c, "mode", &json!("auto")).is_err());
            assert_eq!(state(&c), previous);
            *c.hw.fail.borrow_mut() = None;
            c.hw.take();
            apply(&mut c, "mode", &json!("auto")).unwrap();
            assert_eq!(mode(&c), "manual");
            assert_eq!(state(&c)["effective"], json!(["auto", "auto"]));
            assert_eq!(c.hw.sets().iter().filter(|(m, _)| *m == SetGamingFanBehavior).count(), 1);
            c.hw.take();
            apply(&mut c, "mode", &json!("auto")).unwrap();
            assert_eq!(c.hw.sets().len(), 0);
        }
    }
    #[test]
    fn dashboard_uses_controller_and_validated_curves() {
        let mut c = sample();
        apply(&mut c, "curve", &json!(["balanced", "50:20,90:100"])).unwrap();
        assert_eq!(state(&c)["balanced"], json!([[50, 20], [90, 100]]));
        apply(&mut c, "mode", &json!("balanced")).unwrap();
        assert_eq!(mode(&c), "balanced");
        apply(&mut c, "fan", &json!([0, "custom"])).unwrap();
        assert_eq!(mode(&c), "manual");
        apply(&mut c, "pct", &json!([0, 52])).unwrap();
        assert_eq!(c.settings.fan_pct[0], 52);
        c.power.update(false, Some(90));
        assert_eq!(apply(&mut c, "mode", &json!("turbo")), Err(Error::NeedsAc));
        assert_eq!(mode(&c), "manual");
    }
}
