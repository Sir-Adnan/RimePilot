//! Entirely synthetic. Never open WMI, the registry, settings.ini or a power plan.
use super::*;
use crate::{
    controller::{mock::Mock, EcoLimiter},
    protocol::{FanMode, Method::*, Sensor},
    settings::Settings,
};
use std::{cell::Cell, rc::Rc};

const AC: (bool, Option<u8>) = (true, Some(90));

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
        run_loop(&mut s, &rx, &out, Duration::ZERO).unwrap();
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
    assert!(run_loop(&mut s, &rx, &out, Duration::from_secs(1)).is_err());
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
fn thermal_eco_keeps_balanced_fans_and_releases_only_after_sustained_cooling() {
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
    assert_eq!(s.ctl.active_curve(), Some(&s.ctl.settings.balanced_curve));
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
    assert!(!s.ctl.thermal_eco && s.ctl.settings.balanced);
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
        assert!(s.ctl.thermal_eco);
        if manual {
            s.reply("mode", &json!("eco"));
            assert_eq!(s.ctl.active_curve(), Some(&s.ctl.settings.eco_curve));
        } else {
            s.reply("game", &Value::Null);
            assert!(s.ctl.settings.balanced);
        }
        assert!(!s.ctl.thermal_eco && s.game.is_none());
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
