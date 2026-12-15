//! Entirely synthetic. Never open WMI, the registry, settings.ini or a power plan.
use super::*;
use crate::{
    controller::{mock::Mock, EcoLimiter},
    protocol::{FanMode, Method::*, Sensor},
    settings::Settings,
};
use std::{cell::Cell, rc::Rc};

const AC: (bool, Option<u8>) = (true, Some(90));

#[test]
fn keyboard_idle_timeout_is_temporary_and_requires_verified_battery_and_adaptive() {
    let (mut s, _) = session(0);
    let now = Instant::now();
    let battery = (Some(false), Some(55));
    s.start(None, (false, Some(55)));
    s.save_settings = |_| panic!("temporary idle timer must not persist");
    s.light_hint(true, battery, now);
    assert_eq!(s.ctl.current_timeout().unwrap(), (100, 120));
    s.reply("game", &json!("adaptive"));
    for power in [(None, Some(55)), (Some(false), None), (Some(true), Some(55))] {
        s.light_hint(true, power, now);
        assert_eq!(s.ctl.current_timeout().unwrap().1, 120);
    }
    s.light_hint(true, battery, now);
    assert_eq!(s.ctl.current_timeout().unwrap(), (100, 30));
    assert_eq!(s.ctl.settings.kb_timeout, 120);
    s.power_at(false, (false, Some(55)), now + Duration::from_secs(13));
    assert_eq!(s.ctl.current_timeout().unwrap().1, 120);
    s.light_hint(true, battery, now);
    s.reply("game", &json!("balanced"));
    assert_eq!(s.ctl.current_timeout().unwrap().1, 120);
    s.reply("game", &json!("adaptive"));
    s.light_hint(true, battery, now);
    s.end("released");
    assert_eq!(s.ctl.current_timeout().unwrap().1, 120);
}

#[test]
fn auto_light_preserves_hardware_keys_and_stops_after_external_timeout_edit() {
    let (mut s, _) = session(0);
    s.start(None, (false, Some(55)));
    s.reply("game", &json!("adaptive"));
    let now = Instant::now();
    s.light_hint(true, (Some(false), Some(55)), now);
    assert_eq!(s.light.status(), "active");
    // Hardware hotkey changed brightness to 50% while the timer was ours.
    s.ctl.hw.replies.borrow_mut().insert((ApgeGetFunction, crate::protocol::KB_TIMEOUT_GET), 0x1e32_0008_0000);
    s.power_at(false, AC, now);
    assert_eq!(s.ctl.current_timeout().unwrap(), (50, 120));
    s.power_at(false, (false, Some(55)), now);
    s.light_hint(true, (Some(false), Some(55)), now);
    s.ctl.hw.replies.borrow_mut().insert((ApgeGetFunction, crate::protocol::KB_TIMEOUT_GET), 0x3c32_0008_0000);
    s.light_hint(false, (Some(false), Some(55)), now);
    assert_eq!(s.light.status(), "manual");
    s.light_hint(true, (Some(false), Some(55)), now);
    assert_eq!(s.ctl.current_timeout().unwrap(), (50, 60));
}

#[test]
fn manual_keyboard_change_wins_over_renewal_and_restore() {
    let (mut s, _) = session(0);
    let now = Instant::now();
    let battery = (Some(false), Some(55));
    s.start(None, (false, Some(55)));
    s.reply("game", &json!("adaptive"));
    s.light_hint(true, battery, now);
    assert_eq!(s.ctl.current_timeout().unwrap().1, 30);
    assert_eq!(s.reply("timeout", &json!(60))["ok"], "timeout");
    s.light_hint(true, battery, now);
    assert_eq!(s.light.status(), "manual");
    s.reply("game", &Value::Null);
    assert_eq!(s.ctl.current_timeout().unwrap().1, 60);
}

fn session(pending: u32) -> (Session<Mock>, Rc<Cell<u32>>) {
    let hw = Mock::pt515();
    let ctl = Controller::new(hw, Capabilities::default(), Settings::default());
    let record = Rc::new(Cell::new(pending));
    let log = record.clone();
    let recovery = Recovery::new(pending, move |flags| {
        log.set(flags);
        Ok(())
    })
    .unwrap();
    let mut s = Session::new(ctl, recovery);
    s.ctl.caps = Capabilities::detect(&s.ctl.hw);
    s.save_settings = |_| Ok(());
    (s, record)
}

fn balanced() -> Settings {
    Settings { balanced: true, turbo_button: false, ..Default::default() }
}

fn temp(s: &Session<Mock>, sensor: Sensor, degrees: u64) {
    s.ctl.hw.replies.borrow_mut().insert((GetGamingSysInfo, sensor.input()), degrees << 8);
}

#[test]
fn sign_in_starts_only_auto_without_saving_or_replaying_other_hardware_settings() {
    for power in [AC, (false, Some(12))] {
        let (mut s, record) = session(0);
        s.save_settings = |_| panic!("sign-in must not replace the saved profile");
        let prefs = Settings {
            turbo: true,
            gpu_oc: crate::protocol::GpuOc::Faster,
            fan_mode: [FanMode::Custom; 2],
            restore_kb_lighting: true,
            ..balanced()
        };
        s.ctl.hw.take();
        s.start_automatic(prefs.clone(), Some(prefs), Startup::AutoAlways, power);
        assert!(s.ended.is_none());
        assert_eq!(s.ctl.settings.fan_mode, [FanMode::Auto; 2]);
        assert_eq!(s.ctl.settings.gpu_oc, crate::protocol::GpuOc::Normal);
        assert!(!s.ctl.settings.turbo && !s.ctl.settings.balanced && !s.ctl.settings.restore_kb_lighting);
        assert!(s
            .ctl
            .hw
            .sets()
            .iter()
            .all(|(m, _)| matches!(m, SetGamingFanBehavior | SetGamingLed | SetGamingMiscSetting)));
        assert_eq!(record.get(), 0);
    }
}

#[test]
fn last_ac_restores_only_stock_presets_and_keeps_recovery_armed() {
    for eco in [true, false] {
        let (mut s, record) = session(0);
        let prefs = Settings {
            eco,
            balanced: !eco,
            gpu_oc: crate::protocol::GpuOc::Faster,
            fan_mode: [FanMode::Custom; 2],
            ..balanced()
        };
        s.save_settings = |_| panic!("never rewrite settings during startup or resume");
        s.start_automatic(Settings::default(), Some(prefs), Startup::LastAc, AC);
        for resumed in [false, true] {
            s.power(resumed, AC);
            assert!(s.ended.is_none());
            assert_eq!(s.ctl.settings.eco, eco);
            assert_eq!(s.ctl.settings.balanced, !eco);
            assert_eq!(s.ctl.settings.gpu_oc, crate::protocol::GpuOc::Normal);
            assert_eq!(s.ctl.settings.fan_mode, [FanMode::Auto; 2]);
            assert!(!s.ctl.settings.restore_kb_lighting);
            assert_eq!(record.get(), if eco { FANS | ECO } else { FANS });
        }
        drop(s);
        assert_eq!(record.get(), 0);
    }
}

#[test]
fn custom_or_ambiguous_preset_stays_auto() {
    let curve = crate::fan_curve::FanCurve::parse("55:20,95:100").unwrap();
    for saved in [
        None,
        Some(Settings::default()),
        Some(Settings { turbo: true, ..balanced() }),
        Some(Settings { eco: true, ..balanced() }),
        Some(Settings { balanced_curve: curve.clone(), ..balanced() }),
        Some(Settings { eco: true, eco_curve: curve, ..Settings::default() }),
        Some(Settings { eco: true, eco_gpu_mhz: 0, ..Settings::default() }),
    ] {
        let s = automatic(balanced(), saved, Startup::LastAc);
        assert!(!s.turbo && !s.eco && !s.balanced);
    }
}

#[test]
fn service_stop_drops_queued_edits_and_releases_owned_fans() {
    let (mut s, record) = session(0);
    s.start(Some(balanced()), AC);
    let (tx, rx) = mpsc::sync_channel(1);
    let (out, answers) = mpsc::sync_channel(1);
    tx.send(Input::Request(json!(["mode", "turbo"]))).unwrap();
    let active = Cell::new(true);
    run_loop(&mut s, &rx, &out, Duration::from_secs(1), || active.replace(false)).unwrap();
    assert!(answers.try_recv().is_err());
    assert!(!s.ctl.settings.turbo);
    assert_eq!(record.get(), FANS);
    drop(s);
    assert_eq!(record.get(), 0);
}

#[test]
fn preset_after_auto_keeps_saved_lighting_off_the_device() {
    let (mut s, _) = session(0);
    let mut prefs = balanced();
    prefs.kb.effect = crate::protocol::KbEffect::Wave;
    s.start_automatic(Settings::default(), Some(prefs), Startup::AutoAc, AC);
    s.save_settings = |settings| {
        assert!(settings.restore_kb_lighting);
        assert_eq!(settings.kb.effect, crate::protocol::KbEffect::Wave);
        Ok(())
    };
    assert_eq!(s.reply("mode", &json!("balanced"))["ok"], "mode");
    assert!(!s.ctl.settings.restore_kb_lighting);
    s.ctl.hw.take();
    s.power(true, AC);
    assert!(!s.ctl.hw.sets().iter().any(|(m, _)| matches!(m, SetGamingRgbKb)));
}

#[test]
fn menu_probe_reads_sensors_only_without_consuming_an_edit() {
    let (mut s, record) = session(0);
    s.start(Some(balanced()), AC);
    s.reply("start", &Value::Null);
    s.ctl.hw.take();
    let packet = s.reply("peek", &Value::Null);
    assert_eq!(packet["peek"]["samples"].as_array().unwrap().len(), 6);
    assert_eq!(packet.as_object().unwrap().len(), 1);
    assert!(s.ctl.hw.take().iter().all(|(m, _)| *m == GetGamingSysInfo));
    assert_eq!(record.get(), FANS);
    s.changed = true;
    assert_eq!(s.reply("peek", &Value::Null)["state"]["mode"], "balanced");
}

#[test]
fn explicit_release_confirms_all_fans_and_never_resaves() {
    let (mut s, record) = session(0);
    s.start(Some(balanced()), AC);
    let prefs = s.ctl.settings.clone();
    s.ctl.hw.take();
    assert_eq!(record.get(), FANS);
    s.save_settings = |_| panic!("cleanup must leave saved preferences intact");
    assert_eq!(s.reply("release", &Value::Null)["ended"], "released");
    assert_eq!(record.get(), 0);
    let calls = s.ctl.hw.take();
    let last = calls.iter().rposition(|(m, _)| *m == SetGamingFanBehavior).unwrap();
    assert_eq!(&calls[last + 1..], &[(GetGamingFanBehavior, 1), (GetGamingFanBehavior, 8), (GetGamingFanBehavior, 16)]);
    assert_eq!(s.ctl.settings, prefs);
    assert_eq!(s.reply("mode", &json!("turbo"))["ended"], "released");
    s.button();
    s.tick();
    s.power(true, AC);
    assert_eq!(s.ctl.hw.take(), []);
}

#[test]
fn lost_client_malformed_packet_and_missed_heartbeats_run_cleanup() {
    for input in
        [Some(Input::Disconnected), Some(Input::Request(json!(["start", 1]))), Some(Input::Request(json!([]))), None]
    {
        let (mut s, record) = session(0);
        s.start(Some(balanced()), AC);
        let (tx, rx) = mpsc::sync_channel(1);
        let (out, _answers) = mpsc::sync_channel(1);
        if let Some(packet) = input {
            tx.send(packet).unwrap();
        }
        run_loop(&mut s, &rx, &out, Duration::ZERO, || true).unwrap();
        assert_eq!(record.get(), FANS);
        drop(s);
        assert_eq!(record.get(), 0);
    }
}

#[test]
fn manual_fans_and_external_turbo_are_not_owned_on_exit() {
    let (mut s, record) = session(0);
    s.start(
        Some(Settings { fan_mode: [FanMode::Max, FanMode::Custom], turbo_button: false, ..Default::default() }),
        AC,
    );
    assert_eq!(record.get(), 0);
    s.ctl.hw.take();
    s.end("released");
    assert_eq!(s.ctl.hw.take(), []);

    let (mut s, record) = session(0);
    s.ctl.hw.replies.borrow_mut().insert((GetGamingMiscSetting, 1), 0x100);
    s.start(None, AC);
    assert_eq!(record.get(), EVENTS);
    s.ctl.hw.take();
    s.end("released");
    assert!(s.ctl.hw.take().iter().all(|(m, _)| *m == ApgeSetFunction));
}

#[test]
fn switching_to_manual_relinquishes_the_curve() {
    let (mut s, record) = session(0);
    s.start(Some(balanced()), AC);
    assert_eq!(s.reply("fan", &json!([0, "max"]))["ok"], "fan");
    assert_eq!(record.get(), 0);
    s.ctl.hw.take();
    s.end("released");
    assert_eq!(s.ctl.hw.take(), []);
}

#[test]
fn app_turbo_release_resets_flag_gpu_and_fans() {
    let (mut s, record) = session(0);
    s.start(Some(Settings { turbo: true, ..Default::default() }), AC);
    assert_eq!(record.get(), EVENTS | TURBO | FANS);
    s.end("released");
    assert_eq!(record.get(), 0);
    assert!(s.ctl.fans_on_auto());
    let replies = s.ctl.hw.replies.borrow();
    assert_eq!(replies[&(GetGamingMiscSetting, 1)], 0);
    assert_eq!(replies[&(GetGamingMiscSetting, 5)], 0);
    assert_eq!(replies[&(GetGamingLed, 1)], 0);
}

#[test]
fn interrupted_session_only_releases_pending_work() {
    let (mut s, record) = session(FANS);
    s.ctl.hw.replies.borrow_mut().insert((GetGamingFanBehavior, 16), 0x3_0000);
    s.start(Some(Settings { turbo: true, ..Default::default() }), AC);
    assert_eq!(s.reply("start", &Value::Null), json!({"ended":"recovered"}));
    assert_eq!(record.get(), 0);
    assert!(s.ctl.fans_on_auto());
    assert_eq!(s.ctl.hw.sets().len(), 1);
    assert!(!s.saved);
}

#[test]
fn false_success_on_third_fan_keeps_recovery_pending() {
    let (mut s, record) = session(FANS | EVENTS);
    s.ctl.hw.replies.borrow_mut().insert((GetGamingFanBehavior, 16), 0x3_0000);
    *s.ctl.hw.ignore_fans.borrow_mut() = true;
    s.start(None, AC);
    assert_eq!(s.ended, Some("recovery-pending"));
    assert_eq!(record.get(), FANS);
    assert_eq!(s.ctl.hw.sets().iter().filter(|(m, _)| *m == SetGamingFanBehavior).count(), 2);
}

#[test]
fn unreadable_or_unwritable_journal_blocks_restore() {
    assert!(Recovery::new(0x10, |_| Ok(())).is_err());
    let (mut s, _) = session(0);
    s.recovery = Recovery::new(0, |_| Err(io::ErrorKind::PermissionDenied.into())).unwrap();
    s.start(Some(balanced()), AC);
    assert_eq!(s.ended, Some("recovery-storage"));
    assert_eq!(s.ctl.hw.sets(), []);
}

#[test]
fn partial_restore_failure_returns_to_auto_without_applying_other_settings() {
    let (mut s, record) = session(0);
    *s.ctl.hw.fail.borrow_mut() = Some((SetGamingFanSpeed, 2));
    s.start(Some(balanced()), AC);
    assert_eq!(s.ended, Some("recovery-stopped"));
    assert_eq!(record.get(), 0);
    assert!(s.ctl.fans_on_auto());
    assert!(s.ctl.hw.byte_calls.borrow().is_empty());
}

#[test]
fn failed_speed_update_abandons_curve_and_recovers() {
    let (mut s, record) = session(0);
    s.start(Some(balanced()), AC);
    *s.ctl.hw.fail.borrow_mut() = Some((SetGamingFanSpeed, 2));
    temp(&s, Sensor::CpuTemp, 100);
    s.tick();
    assert_eq!(s.ended, Some("recovery-stopped"));
    assert!(s.ctl.fans_on_auto());
    assert_eq!(record.get(), 0);
}

#[test]
fn missing_wmi_cannot_report_success() {
    let (mut s, record) = session(0);
    s.start(Some(balanced()), AC);
    *s.ctl.hw.wmi_down.borrow_mut() = true;
    s.tick();
    assert_eq!(s.ended, Some("recovery-pending"));
    assert_eq!(record.get(), FANS);
}

#[test]
fn flapping_temperatures_stay_in_auto_until_two_good_samples() {
    let (mut s, record) = session(0);
    s.start(Some(balanced()), AC);
    for value in [255, 50, 0, 50] {
        temp(&s, Sensor::GpuTemp, value);
        s.tick();
        assert!(s.ctl.fans_on_auto());
        assert_eq!(s.ended, None);
    }
    s.tick();
    assert!(!s.ctl.curve_fell_back_to_auto);
    assert_eq!(s.ctl.tracks[1].temp(), Some(50.0));
    assert_eq!(record.get(), FANS);
}

#[test]
fn resume_rebuilds_tracks_instead_of_replaying_the_old_speed() {
    let (mut s, _) = session(0);
    s.start(Some(balanced()), AC);
    temp(&s, Sensor::CpuTemp, 99);
    s.power(true, AC);
    assert_eq!(s.ended, None);
    assert_eq!(s.ctl.tracks[0].pct(), 100);
    temp(&s, Sensor::GpuTemp, 255);
    s.power(true, AC);
    assert!(s.ctl.fans_on_auto());
}

#[test]
fn resume_refuses_to_write_through_changed_fan_mask() {
    let (mut s, record) = session(0);
    s.start(Some(balanced()), AC);
    s.ctl.hw.take();
    s.ctl.hw.replies.borrow_mut().insert((GetGamingFanBehavior, 16), 0);
    s.power(true, AC);
    assert_eq!(s.ended, Some("recovery-layout"));
    assert_eq!(s.ctl.hw.sets(), []);
    drop(s);
    assert_eq!(record.get(), FANS);
}

#[test]
fn low_battery_prevents_saved_turbo_and_failed_power_change_stops_session() {
    let (mut s, _) = session(0);
    s.start(Some(Settings { turbo: true, ..Default::default() }), (true, Some(35)));
    assert!(!s.ctl.settings.turbo);
    assert!(!s.ctl.power.allowed());
    let (mut s, record) = session(0);
    s.start(Some(Settings { turbo: true, ..Default::default() }), AC);
    *s.ctl.hw.fail.borrow_mut() = Some((SetGamingLed, 2));
    s.power(false, (false, Some(95)));
    assert!(s.ctl.fans_on_auto());
    assert_eq!(s.ended, Some("recovery-pending"));
    assert_eq!(record.get(), TURBO);
}

struct RefuseRelease;
impl EcoLimiter for RefuseRelease {
    fn set_eco(&mut self, on: bool, _: u16) -> Result<Option<String>, Error> {
        if on {
            Ok(None)
        } else {
            Err(Error::Os("simulated failure".into()))
        }
    }
}

#[test]
fn eco_failure_does_not_prevent_verified_fan_release() {
    let (mut s, record) = session(0);
    s.ctl.limiter = Box::new(RefuseRelease);
    s.start(Some(Settings { eco: true, ..Default::default() }), AC);
    s.end("released");
    assert!(s.ctl.fans_on_auto());
    assert_eq!(s.ended, Some("recovery-pending"));
    assert_eq!(record.get(), ECO);
}

#[test]
fn terminal_outcomes_have_english_and_persian_guidance() {
    for reason in [
        "released",
        "recovered",
        "recovery-stopped",
        "recovery-pending",
        "recovery-storage",
        "recovery-layout",
        "lost-control",
        "fan-unconfirmed",
        "fan-rpm",
        "turbo-unconfirmed",
    ] {
        let en = crate::broker::session_notice(reason, false).unwrap();
        let fa = crate::broker::session_notice(reason, true).unwrap();
        assert!(en.is_ascii() || en.contains('·'));
        assert!(fa.chars().any(|c| ('\u{0600}'..='\u{06ff}').contains(&c)));
    }
}

#[test]
fn no_turbo_without_a_recoverable_gpu_and_flag() {
    let (mut s, record) = session(0);
    s.ctl.caps.gpu_oc = false;
    s.start(Some(Settings { turbo: true, ..Default::default() }), AC);
    let caps = s.reply("start", &Value::Null);
    assert_eq!(caps["caps"]["turbo"], false);
    assert_eq!(caps["caps"]["watch"], false);
    assert!(!s.ctl.settings.turbo);
    assert!(s.reply("mode", &json!("turbo"))["error"].is_string());
    assert_eq!(record.get(), 0);
}

#[test]
fn recovery_does_not_repeat_a_successful_step_or_a_clean_idle_tick() {
    let (mut s, _) = session(0);
    let writes = Rc::new(Cell::new(0));
    let counter = writes.clone();
    s.recovery = Recovery::new(0, move |_| {
        counter.set(counter.get() + 1);
        Ok(())
    })
    .unwrap();
    s.start(Some(balanced()), AC);
    s.ctl.hw.take();
    for _ in 0..100 {
        s.tick();
        s.power(false, AC);
    }
    assert_eq!(writes.get(), 1);
    assert!(!s.ctl.hw.calls.borrow().iter().any(|(m, _)| *m == GetGamingFanBehavior));
    assert_eq!(s.ctl.hw.sets(), []);
    s.end("released");
    assert_eq!(writes.get(), 2);
}

#[test]
fn interrupted_fallback_requires_two_samples_after_resume() {
    let (mut s, _) = session(0);
    s.start(Some(balanced()), AC);
    temp(&s, Sensor::CpuTemp, 0);
    s.tick();
    temp(&s, Sensor::CpuTemp, 75);
    s.tick();
    s.power(true, AC);
    s.tick();
    assert!(s.ctl.fans_on_auto());
    s.tick();
    assert!(!s.ctl.fans_on_auto());
}

#[test]
fn invalid_command_cannot_claim_manual_fans() {
    let (mut s, record) = session(0);
    s.start(Some(Settings { fan_mode: [FanMode::Max; 2], turbo_button: false, ..Default::default() }), AC);
    s.ctl.hw.take();
    assert!(s.reply("fan", &json!([8, "auto"]))["error"].is_string());
    assert!(s.reply("release", &json!(1))["error"].is_string());
    assert_eq!(record.get(), 0);
    assert_eq!(s.ended, None);
    s.end("released");
    assert_eq!(s.ctl.hw.sets(), []);
}

#[test]
fn explicit_auto_requires_a_real_readback_before_success() {
    let (mut s, record) = session(0);
    s.start(Some(balanced()), AC);
    *s.ctl.hw.ignore_fans.borrow_mut() = true;
    s.save_settings = |_| panic!("never save an unconfirmed Auto selection");
    assert_eq!(s.reply("mode", &json!("auto"))["ended"], "recovery-pending");
    assert_eq!(record.get(), FANS);
}

#[test]
fn ignored_manual_and_profile_changes_cannot_report_success_or_save() {
    for (key, arg) in [
        ("fan", json!([0, "max"])),
        ("fan", json!([1, "custom"])),
        ("mode", json!("balanced")),
        ("mode", json!("eco")),
        ("mode", json!("turbo")),
        ("game", json!("balanced")),
    ] {
        let (mut s, record) = session(0);
        s.start(Some(Settings { turbo_button: false, ..Default::default() }), AC);
        *s.ctl.hw.ignore_fans.borrow_mut() = true;
        s.save_settings = |_| panic!("unconfirmed profile saved");
        assert_eq!(s.reply(key, &arg), json!({"ended":"fan-unconfirmed"}), "{arg}");
        assert!(s.ctl.fans_on_auto());
        assert_eq!(record.get(), 0);
    }
}

#[test]
fn third_slot_must_match_even_when_first_gpu_slot_is_correct() {
    let (mut s, record) = session(0);
    s.start(Some(balanced()), AC);
    s.ctl.hw.replies.borrow_mut().insert((GetGamingFanBehavior, 16), 0x1_0000);
    assert_eq!(s.reply("mode", &json!("balanced"))["ended"], "fan-unconfirmed");
    assert!(s.ctl.fans_on_auto());
    assert_eq!(record.get(), 0);
}

#[test]
fn absent_third_slot_suspends_writes_and_preserves_journal() {
    let (mut s, record) = session(0);
    s.start(Some(balanced()), AC);
    s.ctl.hw.replies.borrow_mut().insert((GetGamingFanBehavior, 16), 0);
    s.ctl.hw.take();
    s.commit_profile();
    assert_eq!(s.ended, Some("recovery-layout"));
    assert_eq!(s.ctl.hw.sets(), []);
    assert_eq!(record.get(), FANS);
}

#[test]
fn missing_slot_during_release_never_reuses_the_original_mask() {
    let (mut s, record) = session(0);
    s.start(Some(balanced()), AC);
    s.ctl.hw.replies.borrow_mut().insert((GetGamingFanBehavior, 16), 0);
    s.ctl.hw.take();
    assert_eq!(s.reply("release", &Value::Null), json!({"ended":"recovery-pending"}));
    assert_eq!(s.ctl.hw.sets(), []);
    assert_eq!(record.get(), FANS);
}

#[test]
fn turbo_gpu_readback_accepts_the_firmware_prefix_but_checks_the_level() {
    let (mut s, record) = session(0);
    s.start(Some(Settings { turbo: true, turbo_button: false, ..Default::default() }), AC);
    s.ctl.hw.replies.borrow_mut().insert((GetGamingMiscSetting, 5), 0x2200);
    s.commit_profile();
    assert_eq!(s.ended, None);
    s.ctl.hw.replies.borrow_mut().insert((GetGamingMiscSetting, 5), 0x2000);
    s.commit_profile();
    assert_eq!(s.ended, Some("turbo-unconfirmed"));
    assert!(s.ctl.fans_on_auto());
    assert_eq!(record.get(), 0);
}

#[test]
fn no_custom_curve_after_ignored_restart() {
    let (mut s, record) = session(0);
    s.start(Some(balanced()), AC);
    temp(&s, Sensor::GpuTemp, 255);
    s.tick();
    *s.ctl.hw.ignore_fans.borrow_mut() = true;
    temp(&s, Sensor::GpuTemp, 68);
    s.tick();
    s.tick();
    assert_eq!(s.ended, Some("fan-unconfirmed"));
    assert_eq!(record.get(), 0);
}

#[test]
fn ignored_turbo_flag_or_led_cannot_commit() {
    for method in [SetGamingMiscSetting, SetGamingLed] {
        let (mut s, record) = session(0);
        s.start(Some(Settings { turbo_button: false, ..Default::default() }), AC);
        *s.ctl.hw.fail.borrow_mut() = Some((method, 0));
        s.save_settings = |_| panic!("unconfirmed Turbo saved");
        assert_eq!(s.reply("mode", &json!("turbo")), json!({"ended":"turbo-unconfirmed"}));
        assert_eq!(record.get(), 0);
        assert!(s.ctl.fans_on_auto());
    }
}

#[test]
fn journal_clear_failure_never_reports_a_clean_exit() {
    let (mut s, _) = session(0);
    s.recovery =
        Recovery::new(0, |flags| if flags == 0 { Err(io::ErrorKind::PermissionDenied.into()) } else { Ok(()) })
            .unwrap();
    s.start(Some(balanced()), AC);
    s.end("released");
    assert!(s.ctl.fans_on_auto());
    assert_eq!(s.ended, Some("recovery-pending"));
    assert_eq!(s.recovery.pending(), FANS);
}

#[test]
fn failed_reply_still_releases_on_drop() {
    let (mut s, record) = session(0);
    s.start(Some(balanced()), AC);
    let (tx, rx) = mpsc::sync_channel(1);
    let (out, answers) = mpsc::sync_channel(1);
    drop(answers);
    tx.send(Input::Request(json!(["heartbeat", null]))).unwrap();
    assert!(run_loop(&mut s, &rx, &out, Duration::from_secs(1), || true).is_err());
    drop(s);
    assert_eq!(record.get(), 0);
}

#[test]
fn game_modes_are_temporary_power_aware_and_do_not_leak_into_preferences() {
    let (mut s, record) = session(0);
    let prefs = Settings { fan_mode: [FanMode::Max, FanMode::Custom], turbo_button: false, ..Default::default() };
    s.start(Some(prefs), AC);
    let prefs = s.ctl.settings.clone(); // after synchronizing firmware-owned fields
    s.save_settings = |_| panic!("game changes must not save");
    assert_eq!(s.reply("game", &json!("balanced"))["state"]["mode"], "balanced");
    s.power(false, (false, Some(90)));
    assert!(s.ctl.settings.eco);
    s.power(false, AC);
    assert!(s.ctl.settings.eco);
    s.power_at(false, AC, Instant::now() + Duration::from_secs(5));
    assert!(s.ctl.settings.balanced);
    assert_eq!(s.reply("game", &json!("eco"))["state"]["game"], "eco");
    s.save_settings = |saved| {
        assert!(!saved.eco && !saved.balanced);
        Ok(())
    };
    assert_eq!(s.reply("watch", &json!(false))["ok"], "watch");
    assert_eq!(s.reply("game", &Value::Null)["state"]["mode"], "manual");
    assert_eq!(s.ctl.settings, prefs);
    assert_eq!(record.get(), 0);
}

#[test]
fn manual_wins_and_game_cannot_request_or_override_turbo() {
    let (mut s, _) = session(0);
    s.start(Some(balanced()), AC);
    for value in [json!("turbo"), json!("manual"), json!(false)] {
        assert!(s.reply("game", &value)["error"].is_string());
    }
    s.reply("game", &json!("eco"));
    assert!(s.reply("mode", &json!("turbo"))["state"]["game"].is_null());
    assert!(s.reply("game", &json!("eco"))["error"].is_string());
    assert_eq!(s.reply("game", &Value::Null)["state"]["mode"], "turbo");
}

#[test]
fn smart_response_keeps_recovery_and_fallback() {
    let (mut s, record) = session(0);
    s.start(Some(balanced()), AC);
    s.save_settings = |_| panic!("session option must not save");
    assert!(s.reply("smart", &json!(1))["error"].is_string());
    assert_eq!(s.reply("smart", &json!(true))["state"]["smart"], true);
    temp(&s, Sensor::CpuTemp, 0);
    s.tick();
    assert!(s.ctl.fans_on_auto());
    s.end("released");
    assert_eq!(record.get(), 0);
}

#[test]
fn game_power_transition_cannot_bypass_sensor_recovery() {
    let (mut s, _) = session(0);
    s.start(Some(balanced()), AC);
    s.reply("game", &json!("balanced"));
    temp(&s, Sensor::CpuTemp, 0);
    s.tick();
    temp(&s, Sensor::CpuTemp, 75);
    temp(&s, Sensor::GpuTemp, 65);
    s.power(false, (false, Some(90)));
    assert!(s.ctl.settings.eco && s.ctl.fans_on_auto());
    s.tick();
    assert!(s.ctl.fans_on_auto());
    s.tick();
    assert!(!s.ctl.fans_on_auto());
}

#[test]
fn graphics_telemetry_is_bounded_temporary_and_cannot_override_an_explicit_rule() {
    let (mut s, _) = session(0);
    s.start(Some(balanced()), AC);
    let valid = json!([90, 80, false]);
    s.reply("graphics", &valid);
    assert!(s.graphics.is_none());
    s.reply("game", &json!("adaptive"));
    for bad in
        [json!([95, 96, false]), json!([101, 50, false]), json!([80, 60, 1]), json!([80, 60, false, 1]), Value::Null]
    {
        s.reply("graphics", &valid);
        assert!(s.graphics.is_some());
        s.reply("graphics", &bad);
        assert!(s.graphics.is_none());
    }
    s.reply("graphics", &valid);
    let at = Instant::now();
    for t in (0..=12).step_by(2) {
        s.evaluate(at + Duration::from_secs(t), Some([60, 55]), 12, 42);
    }
    assert_eq!(s.game.unwrap().decision(), Decision::Standby);
    s.reply("game", &json!("eco"));
    s.reply("graphics", &valid);
    assert!(s.graphics.is_none() && s.ctl.settings.eco);
}

#[test]
fn sustained_ac_drain_preserves_cooling_and_releases_without_saving() {
    let (mut s, record) = session(0);
    s.start(Some(Settings { turbo_button: false, balanced: true, ..Default::default() }), AC);
    s.save_settings = |_| panic!("temporary reserve persisted");
    s.reply("game", &json!("adaptive"));
    let now = Instant::now();
    for t in 0..=35 {
        let level = if t < 5 { 68 } else { 65 };
        s.power_at(false, (true, Some(level)), now + Duration::from_secs(t));
        assert_eq!(s.ctl.settings.eco, t == 35);
    }
    assert_eq!(s.reply("heartbeat", &Value::Null)["state"]["reason"], "reserve");
    assert!(s.ctl.independent_cooling && !s.ctl.settings.turbo);
    assert_eq!(record.get(), FANS | ECO);
    s.power_at(false, (true, Some(67)), now + Duration::from_secs(36));
    assert!(s.ctl.settings.balanced && !s.ctl.settings.eco);
    assert_eq!(s.reply("heartbeat", &Value::Null)["state"]["reason"], "standby");
    s.reply("game", &Value::Null);
    assert!(!s.ctl.independent_cooling);
}

#[test]
fn priority_requires_adaptive_and_never_overrides_guard() {
    let (mut s, _) = session(0);
    s.start(Some(Settings { turbo_button: false, ..Default::default() }), AC);
    for bad in
        [json!(["balanced", 85, 1]), json!(["adaptive", 0, 99]), json!(["adaptive", 70, 1]), json!(["eco", 0, 2])]
    {
        assert!(s.reply("game", &bad)["error"].is_string());
        assert!(s.game.is_none());
    }
    assert_eq!(s.reply("game", &json!(["adaptive", 85, 2]))["state"]["priority"], 2);
    let start = Instant::now();
    for t in 0..=3 {
        s.evaluate(start + Duration::from_secs(t * 2), Some([62, 58]), 78, 42);
    }
    assert!(s.ctl.settings.balanced);
    for t in 4..=6 {
        s.evaluate(start + Duration::from_secs(t * 2), Some([88, 58]), 78, 42);
    }
    assert!(s.ctl.settings.eco);
    assert_eq!(s.reply("game", &json!(["balanced", 85]))["state"]["priority"], 0);
    assert!(s.ctl.settings.eco);
}

#[test]
fn adaptive_session_uses_existing_profiles_and_releases_overrides() {
    let (mut s, record) = session(0);
    s.start(Some(Settings { turbo_button: false, ..Default::default() }), AC);
    s.save_settings = |_| panic!("temporary choice persisted");
    let at = Instant::now();
    assert_eq!(s.reply("game", &json!(["adaptive", 85]))["state"]["reason"], "standby");
    for i in 0..=5 {
        s.evaluate(at + Duration::from_secs(i * 2), Some([66, 62]), 74, 48);
    }
    assert!(s.ctl.settings.balanced);
    assert_eq!(s.reply("heartbeat", &Value::Null)["state"]["reason"], "workload");
    for i in 6..9 {
        s.evaluate(at + Duration::from_secs(i * 2), Some([65, 87]), 74, 48);
    }
    assert!(s.ctl.independent_cooling && s.ctl.settings.eco);
    assert_eq!(record.get(), FANS | ECO);
    s.reply("game", &Value::Null);
    assert!(!s.ctl.settings.turbo && !s.ctl.settings.balanced && !s.ctl.settings.eco);
    assert!(!s.ctl.independent_cooling);
    assert_eq!(record.get(), 0);
}

#[test]
fn standby_handles_battery_without_a_game_and_restores_the_original_manual_profile() {
    let (mut s, record) = session(0);
    s.start(Some(Settings { turbo_button: false, ..Default::default() }), AC);
    s.save_settings = |_| panic!("never persist temporary changes");
    s.ctl.hw.take();
    assert_eq!(s.reply("game", &json!("standby"))["state"]["reason"], "standby");
    assert_eq!(s.ctl.hw.sets().len(), 0);
    s.power(false, (true, Some(29)));
    assert_eq!(s.reply("heartbeat", &Value::Null)["state"]["reason"], "power");
    assert!(s.ctl.settings.eco);
    assert_eq!(record.get(), FANS | ECO);
    s.reply("game", &json!(["balanced", 85]));
    assert!(s.ctl.settings.eco);
    s.reply("game", &json!("standby"));
    s.power(false, (true, Some(39)));
    let t = Instant::now();
    s.power_at(false, AC, t);
    assert_eq!(s.reply("heartbeat", &Value::Null)["state"]["reason"], "reconnecting");
    s.power_at(true, AC, t + Duration::from_secs(9));
    assert!(s.ctl.settings.eco);
    s.power_at(false, AC, t + Duration::from_secs(14));
    assert_eq!(s.reply("heartbeat", &Value::Null)["state"]["mode"], "manual");
    assert_eq!(record.get(), 0);
    s.save_settings = |saved| {
        assert!(saved.balanced && !saved.eco);
        Ok(())
    };
    s.reply("mode", &json!("balanced"));
    s.power(false, (false, None));
    assert!(s.game.is_none() && s.ctl.settings.balanced);
}

#[test]
fn thermal_eco_keeps_independent_fans_and_releases_only_after_sustained_cooling() {
    let (mut s, record) = session(0);
    s.start(Some(balanced()), AC);
    s.save_settings = |_| panic!("temporary mode persisted");
    let at = Instant::now();
    s.reply("game", &json!(["balanced", 85]));
    temp(&s, Sensor::GpuTemp, 91);
    for i in 0..3 {
        s.tick_at(at + Duration::from_secs(i * 2));
    }
    let report = s.reply("heartbeat", &Value::Null);
    assert_eq!(report["state"]["reason"], "thermal");
    assert_eq!(report["state"]["mode"], "eco");
    assert_eq!(report["state"]["independent"], true);
    assert_eq!(s.ctl.tracks[1].pct(), 100);
    assert_eq!(record.get(), FANS | ECO);
    temp(&s, Sensor::GpuTemp, 0);
    s.tick_at(at + Duration::from_secs(6));
    assert!(s.ctl.fans_on_auto() && s.ctl.settings.eco);
    s.power(true, AC);
    temp(&s, Sensor::GpuTemp, 70);
    for i in 4..13 {
        s.tick_at(at + Duration::from_secs(i * 2));
        assert!(s.ctl.settings.eco);
    }
    s.tick_at(at + Duration::from_secs(26));
    assert_eq!(s.reply("heartbeat", &Value::Null)["state"]["reason"], "balanced");
    assert!(s.ctl.independent_cooling && s.ctl.settings.balanced);
    assert_eq!(record.get(), FANS);
}

#[test]
fn manual_eco_and_release_end_the_thermal_override() {
    for manual in [true, false] {
        let (mut s, _) = session(0);
        s.start(Some(balanced()), AC);
        s.reply("game", &json!(["balanced", 90]));
        temp(&s, Sensor::CpuTemp, 92);
        for i in 0..3 {
            s.tick_at(Instant::now() + Duration::from_secs(i * 2));
        }
        assert!(s.ctl.independent_cooling);
        if manual {
            s.reply("mode", &json!("eco"));
            assert_eq!(s.ctl.active_curve(), Some(&s.ctl.settings.eco_curve));
        } else {
            s.reply("game", &Value::Null);
            assert!(s.ctl.settings.balanced);
        }
        assert!(!s.ctl.independent_cooling && s.game.is_none());
    }
}

#[test]
fn sign_in_autopilot_rebuilds_cooling_from_fresh_temperatures_on_resume() {
    let (mut s, _) = session(0);
    s.start_automatic(Settings::default(), None, Startup::AutoAlways, AC);
    temp(&s, Sensor::CpuTemp, 52);
    temp(&s, Sensor::GpuTemp, 52);
    s.reply("game", &json!("eco"));
    assert_eq!(s.ctl.tracks.map(|t| t.pct()), [0, 0]);
    temp(&s, Sensor::GpuTemp, 85);
    s.power(true, AC);
    assert_eq!(s.ctl.tracks.map(|t| t.pct()), [0, 53]);
    temp(&s, Sensor::CpuTemp, 0);
    s.power(true, AC);
    let state = s.reply("heartbeat", &Value::Null);
    assert_eq!(state["state"]["independent"], false);
    assert!(s.ctl.fans_on_auto());
    assert!(!s.saved);
}

#[test]
fn unplug_and_reconnect_leave_fan_targets_and_history_untouched() {
    let (mut s, _) = session(0);
    temp(&s, Sensor::CpuTemp, 85);
    temp(&s, Sensor::GpuTemp, 55);
    s.start(Some(balanced()), AC);
    s.reply("game", &json!("balanced"));
    let at = Instant::now();
    s.tick_at(at);
    let before = s.ctl.tracks;
    assert_eq!(before.map(|t| t.pct()), [53, 0]);
    s.ctl.hw.take();
    s.power_at(false, (false, Some(75)), at);
    assert!(s.ctl.settings.eco);
    assert_eq!(s.ctl.tracks, before);
    s.power_at(false, AC, at + Duration::from_secs(1));
    s.power_at(false, AC, at + Duration::from_secs(7));
    assert!(s.ctl.settings.balanced);
    assert_eq!(s.ctl.tracks, before);
    assert!(!s.ctl.hw.sets().iter().any(|(m, _)| matches!(m, SetGamingFanSpeed | SetGamingFanBehavior)));
}

#[test]
fn ordinary_battery_use_responds_to_each_sensor_without_a_game_or_guard() {
    for (sensor, duties) in [(Sensor::CpuTemp, [100, 0]), (Sensor::GpuTemp, [0, 100])] {
        let (mut s, _) = session(0);
        temp(&s, Sensor::CpuTemp, 50);
        temp(&s, Sensor::GpuTemp, 50);
        s.start(Some(Settings::default()), (false, Some(68)));
        let state = s.reply("game", &json!("adaptive"));
        assert_eq!(state["state"]["independent"], true);
        assert_eq!(state["state"]["mode"], "eco");
        temp(&s, sensor, 90);
        s.tick();
        assert_eq!(s.ctl.tracks.map(|t| t.pct()), duties);
        assert!(!s.ctl.settings.turbo);
        temp(&s, sensor, 0);
        s.tick();
        assert_eq!(s.reply("heartbeat", &Value::Null)["state"]["independent"], false);
        assert!(s.ctl.fans_on_auto());
        temp(&s, sensor, 85);
        s.tick();
        assert!(s.ctl.fans_on_auto());
        s.tick();
        assert_eq!(s.reply("heartbeat", &Value::Null)["state"]["independent"], true);
        assert_eq!(s.ctl.tracks.map(|t| t.pct()), duties.map(|v| if v > 0 { 53 } else { 0 }));
    }
}

#[test]
fn eco_rule_uses_both_curves_and_manual_selection_restores_the_original_curve() {
    let (mut s, _) = session(0);
    temp(&s, Sensor::CpuTemp, 85);
    temp(&s, Sensor::GpuTemp, 90);
    s.start(Some(Settings::default()), AC);
    assert_eq!(s.reply("game", &json!("adaptive"))["state"]["independent"], false);
    assert_eq!(s.reply("game", &json!("eco"))["state"]["independent"], true);
    assert_eq!(s.ctl.tracks.map(|t| t.pct()), [53, 100]);
    assert_eq!(s.reply("mode", &json!("eco"))["state"]["independent"], false);
    s.tick();
    assert_eq!(s.ctl.tracks.map(|t| t.pct()), [43, 100]);
    s.tick();
    assert_eq!(s.ctl.tracks.map(|t| t.pct()), [35, 100]);
}

#[test]
fn predictive_ramp_only_raises_the_heating_group_and_holds_before_ramping_down() {
    for (sensor, signal, index) in [(Sensor::CpuTemp, "cpu-rise", 0), (Sensor::GpuTemp, "gpu-rise", 1)] {
        let (mut s, _) = session(0);
        temp(&s, Sensor::CpuTemp, 50);
        temp(&s, Sensor::GpuTemp, 50);
        s.start(Some(Settings::default()), (false, Some(60)));
        s.reply("game", &json!("adaptive"));
        let start = Instant::now();
        for (secs, value) in [(0, 50), (2, 64), (4, 76)] {
            temp(&s, sensor, value);
            s.tick_at(start + Duration::from_secs(secs));
        }
        let report = s.reply("heartbeat", &Value::Null);
        assert_eq!(report["state"]["coolingReason"], signal);
        assert_eq!(report["state"]["reason"], "power");
        assert_eq!(s.ctl.tracks[index].pct(), 32); // 80 °C projected, 76 measured
        assert_eq!(s.ctl.tracks[1 - index].pct(), 0);
        assert_eq!(s.ctl.sample.pair.unwrap()[index], 76);
        assert!(s.ctl.tracks[index].temp().unwrap() < 76.);
        temp(&s, sensor, 50);
        for secs in [6, 8] {
            s.tick_at(start + Duration::from_secs(secs));
            assert_eq!(s.ctl.tracks[index].pct(), 32);
        }
        s.tick_at(start + Duration::from_secs(10));
        assert_eq!(s.ctl.tracks[index].pct(), 22);
        assert_eq!(s.reply("mode", &json!("eco"))["state"]["coolingReason"], "");
    }
}

#[test]
fn gradual_heating_on_battery_is_local_to_the_heating_fan_group() {
    for (sensor, index) in [(Sensor::CpuTemp, 0), (Sensor::GpuTemp, 1)] {
        let (mut s, _) = session(0);
        temp(&s, Sensor::CpuTemp, 50);
        temp(&s, Sensor::GpuTemp, 50);
        s.start(Some(Settings::default()), (false, Some(66)));
        s.reply("game", &json!(["adaptive", 85]));
        let at = Instant::now();
        for (i, reading) in [72, 73, 74, 75].into_iter().enumerate() {
            temp(&s, sensor, reading);
            s.tick_at(at + Duration::from_secs(i as u64 * 2));
        }
        assert_eq!(s.ctl.tracks[index].pct(), 26);
        assert_eq!(s.ctl.tracks[1 - index].pct(), 0);
        assert_eq!(s.ctl.sample.pair.unwrap()[index], 75);
        assert_eq!(s.reply("heartbeat", &Value::Null)["state"]["reason"], "power");
    }
}

#[test]
fn forecasts_never_trip_thermal_guard_and_sensor_loss_clears_the_trend() {
    let (mut s, _) = session(0);
    temp(&s, Sensor::GpuTemp, 50);
    s.start(Some(balanced()), AC);
    s.reply("game", &json!(["balanced", 85]));
    let start = Instant::now();
    for (secs, value) in [(0, 62), (2, 72), (4, 82), (6, 85), (8, 86)] {
        temp(&s, Sensor::CpuTemp, value);
        s.tick_at(start + Duration::from_secs(secs));
        assert!(s.ctl.settings.balanced);
    }
    temp(&s, Sensor::GpuTemp, 0);
    s.tick_at(start + Duration::from_secs(10));
    let report = s.reply("heartbeat", &Value::Null);
    assert_eq!(report["state"]["coolingReason"], "");
    assert_eq!(report["state"]["fallback"], true);
    assert!(s.ctl.fans_on_auto());
}

#[test]
fn hot_game_exit_needs_three_cool_pairs_and_preserves_user_preferences() {
    for target in ["after-game", "adaptive"] {
        let (mut s, _) = session(0);
        temp(&s, Sensor::CpuTemp, 50);
        temp(&s, Sensor::GpuTemp, 85);
        s.start(Some(Settings::default()), AC);
        s.save_settings = |_| panic!("cooldown must not persist");
        assert!(s.reply("game", &json!("after-game"))["error"].is_string());
        s.reply("game", &json!("balanced"));
        let report = s.reply("game", &json!(target));
        assert_eq!(report["state"]["afterGame"], true);
        assert_eq!(report["state"]["mode"], "balanced");
        let at = Instant::now();
        for (secs, value) in [(2, 60), (4, 68), (6, 62), (8, 65)] {
            temp(&s, Sensor::GpuTemp, value);
            s.tick_at(at + Duration::from_secs(secs));
            assert!(s.cooldown.is_some());
        }
        s.tick_at(at + Duration::from_secs(10));
        assert!(s.cooldown.is_none());
        assert_eq!(s.reply("heartbeat", &Value::Null)["state"]["mode"], "manual");
        assert_eq!(s.game.is_some(), target == "adaptive");
    }
}

#[test]
fn cooldown_is_bounded_interruptible_and_respects_power_loss() {
    for action in ["exit", "expire", "resume", "manual", "relaunch"] {
        let (mut s, _) = session(0);
        temp(&s, Sensor::CpuTemp, 86);
        s.start(Some(Settings::default()), AC);
        s.reply("game", &json!("balanced"));
        s.reply("game", &json!("after-game"));
        s.power(false, (false, Some(60)));
        assert!(s.ctl.settings.eco && s.cooldown.is_some());
        match action {
            "exit" => {
                s.reply("game", &Value::Null);
            }
            "expire" => s.tick_at(Instant::now() + Duration::from_secs(31)),
            "resume" => s.power(true, AC),
            "manual" => {
                s.reply("mode", &json!("eco"));
            }
            _ => {
                s.reply("game", &json!("eco"));
            }
        }
        assert!(s.cooldown.is_none());
        assert_eq!(s.game.is_some(), action == "relaunch");
        assert_eq!(s.ctl.settings.eco, matches!(action, "relaunch" | "manual"));
    }
}

#[test]
fn persistent_zero_on_any_commanded_fan_releases_control_to_firmware() {
    for sensor in [Sensor::CpuFan, Sensor::GpuFan, Sensor::Fan3] {
        let (mut s, record) = session(0);
        temp(&s, Sensor::CpuTemp, 85);
        temp(&s, Sensor::GpuTemp, 85);
        s.start(Some(Settings::default()), AC);
        s.reply("game", &json!("eco"));
        temp(&s, sensor, 0);
        let start = Instant::now();
        for sec in (0..12).step_by(2) {
            s.tick_at(start + Duration::from_secs(sec));
            assert!(s.ended.is_none());
        }
        s.tick_at(start + Duration::from_secs(12));
        assert_eq!(s.ended, Some("fan-rpm"));
        assert!(s.ctl.fans_on_auto());
        assert_eq!(record.get(), 0);
    }
}

#[test]
fn reject_invalid_smart_rules_before_arming_any_write() {
    let (mut s, _) = session(0);
    s.start(Some(balanced()), AC);
    s.ctl.hw.take();
    for arg in [
        json!(["turbo", 85]),
        json!(["eco", 85]),
        json!(["balanced", 0]),
        json!(["balanced", 100]),
        json!(["balanced", 85, 0]),
        json!(["balanced", -1]),
        json!({"game":"eco"}),
    ] {
        assert!(s.reply("game", &arg)["error"].is_string());
    }
    assert!(s.game.is_none() && s.ctl.hw.sets().is_empty());
}
