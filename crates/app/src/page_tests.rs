use crate::{
    hardware::{eligible, valid_game},
    pages::{Intent, View},
};
use rimepilot_hardware::device::Provider;
use serde_json::{json, Value};

/// Check the actual vector masks used by the dashboard without requiring a
/// framebuffer readback. The desktop test checks the Windows state mapping.
#[test]
fn battery_icons_have_distinct_antialiased_silhouettes() {
    let masks = [
        include_bytes!("../../../assets/icons/PowerPlug.svg").as_slice(),
        include_bytes!("../../../assets/icons/Charge.svg").as_slice(),
        include_bytes!("../../../assets/icons/Battery.svg").as_slice(),
    ]
    .map(|svg| {
        let image = slint::Image::load_from_svg_data(svg).unwrap().to_rgba8().unwrap();
        let mask: Vec<_> = image.as_slice().iter().map(|pixel| pixel.a).collect();
        assert!(mask.contains(&0) && mask.contains(&255));
        assert!(mask.iter().any(|a| (1..255).contains(a)));
        mask
    });
    for (i, j) in [(0, 1), (1, 2), (0, 2)] {
        assert_eq!(masks[i].len(), masks[j].len());
        assert!(masks[i].iter().zip(&masks[j]).filter(|(a, b)| a != b).count() > masks[i].len() / 10);
    }
}

#[test]
fn exact_model_and_explicit_control_required() {
    for provider in [Provider::Windows, Provider::AsusInventory, Provider::AcerProbe, Provider::Triton515] {
        for status in ["stream", "permission", "lost", "unavailable", "mismatch", "checking", "slow"] {
            assert!(!eligible(provider, true, status));
            assert_eq!(
                eligible(provider, false, status),
                provider == Provider::Triton515 && matches!(status, "stream" | "permission" | "lost" | "unavailable")
            );
        }
    }
}
#[test]
fn read_only_has_no_commands_even_with_detected_features() {
    let caps = json!({"slots":25,"fans":[true,true],"zones":15,"oc":true,"boost":true,"effects":true,"win":true,"timeout":true,"mux":true,"turbo":true});
    for fa in [false, true] {
        let view = View {
            fa,
            caps: &caps,
            state: &json!({"mode":"manual","effect":0}),
            live: false,
            motion: 0,
            long: false,
            close_tray: false,
            minimize_tray: false,
            remember: true,
            login: -1,
            predator: -1,
            update: &crate::updates::State::Disabled,
            games: &[],
        };
        for i in 0..=4 {
            let page = view.page(i);
            assert_eq!(page.entries.len(), page.actions.len());
            assert!(page.actions.iter().flatten().next().is_none());
        }
        assert!(view.page(5).actions.iter().flatten().all(|i| matches!(
            i,
            Intent::CloseTray
                | Intent::MinimizeTray
                | Intent::Reset
                | Intent::Remember
                | Intent::Motion
                | Intent::Range
                | Intent::Language
        )));
    }
}
#[test]
fn capability_masks_limit_which_controls_are_exposed() {
    let caps = json!({"slots":25,"fans":[false,true],"zones":5,"effects":true,"win":true,"eco":true});
    let state = json!({"mode":"manual","fan":["custom","custom"],"pct":[25,55],"effect":0,"zones":["#ffffff","#123456","#445566","#112233"]});
    let view = View {
        fa: false,
        caps: &caps,
        state: &state,
        live: true,
        motion: 0,
        long: false,
        close_tray: false,
        minimize_tray: false,
        remember: true,
        login: -1,
        predator: -1,
        update: &crate::updates::State::Disabled,
        games: &[],
    };
    let actions = |n| view.page(n).actions.into_iter().flatten().collect::<Vec<_>>();
    assert_eq!(actions(0), vec![Intent::Send("mode", json!("eco"))]);
    assert!(actions(1).contains(&Intent::Send("fan", json!([1, "auto"]))));
    assert!(!actions(1).contains(&Intent::Send("fan", json!([0, "auto"]))));
    assert!(actions(1).contains(&Intent::Field("pct", json!(1))));
    assert!(!actions(2).contains(&Intent::Send("mode", json!("turbo"))));
    assert!(!actions(2).contains(&Intent::Send("mode", json!("eco"))));
    for z in 0..4 {
        assert_eq!(actions(3).contains(&Intent::Field("zone", json!(z))), z == 0 || z == 2);
    }
    assert_eq!(actions(4), vec![Intent::Send("win", json!(false)), Intent::Send("win", json!(true))]);
}
#[test]
fn user_fields_are_validated_before_transmission() {
    let resolve = |key, text| Intent::Field(key, Value::Null).resolve(text);
    for (k, v) in [
        ("pct", "101"),
        ("speed", "0"),
        ("speed", "10"),
        ("color", "#0r1234"),
        ("curve", "40:10,89:98"),
        ("unexpected", "test"),
    ] {
        assert!(resolve(k, v).is_none());
    }
    assert_eq!(resolve("color", "ff004f"), Some(Intent::Send("color", json!("#FF004F"))));
    assert!(valid_game("مسابقه", "balanced"));
    assert!(!valid_game("  ", "eco"));
    assert!(!valid_game("x", "unknown"));
}

#[test]
fn overview_profiles_match_acknowledged_fan_state() {
    use crate::pages::{current, supported, PROFILES};
    let caps = json!({"fans":[true,true],"balanced":true,"turbo":true,"eco":true});
    assert!(PROFILES.iter().all(|name| supported(&caps, name)));
    assert!(!supported(&json!({"fans":[true,false]}), "auto"));
    for (mode, fan, expected) in [
        ("manual", "max", "manual"),
        ("manual", "auto", "auto"),
        ("eco", "auto", "eco"),
        ("balanced", "auto", "balanced"),
        ("turbo", "auto", "turbo"),
    ] {
        assert_eq!(current(&json!({"mode":mode,"fan":["auto",fan]})), expected);
    }
}
