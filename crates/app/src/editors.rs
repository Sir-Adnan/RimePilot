//! Local drafts are always validated again on submission and by the broker.
use crate::{pages::Intent, Curve, Dashboard, Editors, Hsv, Knot, Lighting};
use rimepilot_hardware::{fan_curve::FanCurve, protocol::Rgb};
use serde_json::Value;
use slint::{Color, ComponentHandle, ModelRc};

fn hue(color: Color) -> Hsv {
    let v = color.to_hsva();
    Hsv { h: v.hue, s: v.saturation, v: v.value, valid: true }
}
fn parse_hex(text: &str) -> Hsv {
    Rgb::parse_hex(text.trim()).map(|rgb| hue(Color::from_rgb_u8(rgb.r, rgb.g, rgb.b))).unwrap_or_default()
}
pub fn lighting(state: &Value, actions: &[Vec<Intent>]) -> Lighting {
    let preview = !state.is_object();
    let effect = state["effect"].as_i64().unwrap_or(0) as i32;
    let mut palette = -1;
    let mut rows = [-1i32; 4];
    for (row, choices) in actions.iter().enumerate() {
        match choices.first() {
            Some(Intent::Field("palette", _)) if effect == 0 => palette = row as i32,
            Some(Intent::Field("zone", n)) if effect == 0 => {
                if let Some(slot) = n.as_u64().and_then(|i| rows.get_mut(i as usize)) {
                    *slot = row as i32;
                }
            }
            Some(Intent::Field("color", _)) if effect != 0 => rows[0] = row as i32,
            _ => {}
        }
    }
    let shades: [Color; 4] = std::array::from_fn(|i| {
        if preview {
            return Color::from_argb_encoded([0xff45d5e6, 0xff6694ff, 0xffa374ff, 0xffff6da2][i]);
        }
        let color = if effect == 0 { &state["zones"][i] } else { &state["color"] };
        let rgb = color.as_str().and_then(Rgb::parse_hex).unwrap_or(Rgb::new(125, 125, 125));
        Color::from_rgb_u8(rgb.r, rgb.g, rgb.b)
    });
    Lighting {
        palette,
        effect,
        brightness: if preview { 94 } else { state["brightness"].as_i64().unwrap_or(0) as i32 },
        reverse: state["direction"] == 1,
        speed: state["speed"].as_i64().unwrap_or(4) as i32,
        rows: ModelRc::from(rows.as_slice()),
        shades: ModelRc::from(shades.as_slice()),
    }
}

fn plot(curve: &FanCurve) -> Curve {
    let mut path = format!("M0 100 H{}", curve.start() - 40);
    let points: Vec<_> = curve
        .points()
        .iter()
        .map(|&(temp, duty)| {
            path.push_str(&format!(" L{} {}", temp - 40, 100 - duty));
            Knot { temp: temp.into(), duty: duty.into() }
        })
        .collect();
    path.push_str(" H55");
    Curve { points: ModelRc::from(points.as_slice()), text: curve.to_string().into(), path: path.into() }
}

fn adjust(curve: &FanCurve, index: usize, temp: i32, duty: i32) -> FanCurve {
    let mut points = curve.points().to_vec();
    if index >= points.len() {
        return curve.clone();
    }
    let (low, min) = if index == 0 { (39, 0) } else { points[index - 1] };
    let (high, max) = points.get(index + 1).copied().unwrap_or((96, 100));
    let temp = temp.clamp(i32::from(low) + 1, i32::from(high) - 1);
    let duty = if index + 1 == points.len() { 100 } else { duty.clamp(min.into(), max.into()) };
    points[index] = (temp as u8, duty as u8);
    let text = points.iter().map(|(t, d)| format!("{t}:{d}")).collect::<Vec<_>>().join(",");
    FanCurve::parse(&text).unwrap_or_else(|| curve.clone())
}

pub fn attach(ui: &Dashboard) {
    let editors = ui.global::<Editors>();
    editors.on_hue(hue);
    editors.on_hex(|color| Rgb::new(color.red(), color.green(), color.blue()).to_hex().into());
    editors.on_decode(|text| parse_hex(&text));
    editors.on_parse(|text| FanCurve::parse(&text).as_ref().map(plot).unwrap_or_default());
    editors.on_adjust(|text, index, temp, duty| {
        FanCurve::parse(&text).map(|c| plot(&adjust(&c, index as usize, temp, duty))).unwrap_or_default()
    });
}

#[test]
fn drag_clamps_both_axes_and_keeps_full_speed_at_the_end() {
    let c = FanCurve::parse("60:20,75:50,90:100").unwrap();
    assert_eq!(adjust(&c, 1, 100, -8).to_string(), "60:20,89:20,90:100");
    assert_eq!(adjust(&c, 2, 10, 0).to_string(), "60:20,75:50,76:100");
    assert_eq!(adjust(&c, 0, 20, 112).to_string(), "40:50,75:50,90:100");
    assert_eq!(adjust(&c, 42, 1, 2), c);
}

#[cfg(test)]
pub fn check_drag(ui: &Dashboard) {
    use slint::{
        platform::{PointerEventButton, WindowEvent},
        LogicalPosition,
    };
    let result = std::rc::Rc::new(std::cell::Cell::new((0, 0, 0)));
    let snapshot = result.clone();
    ui.global::<Editors>().on_adjust(move |text, index, temp, duty| {
        snapshot.set((index, temp, duty));
        let c = FanCurve::parse(&text).unwrap();
        plot(&adjust(&c, index as usize, temp, duty))
    });
    ui.set_fa(false);
    ui.invoke_navigate(1);
    slint::platform::update_timers_and_animations();
    let position = LogicalPosition::new(814., 313.);
    let button = PointerEventButton::Left;
    ui.window().dispatch_event(WindowEvent::PointerMoved { position });
    ui.window().dispatch_event(WindowEvent::PointerPressed { position, button });
    for i in 1..=11 {
        ui.window().dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(814. - i as f32 * 3., 313. - i as f32 * 2.),
        });
        slint::platform::update_timers_and_animations();
    }
    ui.window().dispatch_event(WindowEvent::PointerReleased { position: LogicalPosition::new(781., 291.), button });
    let (index, temp, duty) = result.get();
    assert!(index == 2 && (76..=78).contains(&temp) && (52..=59).contains(&duty), "drag ended at {:?}", result.get());
}

#[test]
fn color_roundtrip_and_zone_routing() {
    use serde_json::json;
    use slint::Model;
    for text in ["#ff0088", "c3ff03", "000000", "FFFFFF", "87cdef"] {
        let v = parse_hex(text);
        assert!(v.valid);
        let color = Color::from_hsva(v.h, v.s, v.v, 1.);
        assert_eq!(Rgb::parse_hex(text), Some(Rgb::new(color.red(), color.green(), color.blue())));
    }
    assert!(!parse_hex("#abc").valid);
    let actions = vec![vec![Intent::Field("zone", json!(2))], vec![Intent::Field("color", Value::Null)]];
    let preview = lighting(&Value::Null, &[]);
    assert_eq!(preview.rows.iter().collect::<Vec<_>>(), [-1; 4]);
    assert_eq!(lighting(&json!({"effect":0}), &actions).rows.iter().collect::<Vec<_>>(), [-1, -1, 0, -1]);
    assert_eq!(lighting(&json!({"effect":1}), &actions).rows.iter().collect::<Vec<_>>(), [1, -1, -1, -1]);
}
