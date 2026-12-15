//! These fixtures drive the same host state machine without starting a UI,
//! requesting Windows approval, or accessing the laptop controller.
use super::*;
use std::cell::RefCell;
use std::collections::VecDeque;

#[derive(Default)]
struct Fake {
    commands: RefCell<Vec<Value>>,
    replies: RefCell<VecDeque<Result<Value>>>,
}

impl Transport for Fake {
    fn send(&self, key: &str, arg: &Value) -> bool {
        self.commands.borrow_mut().push(json!([key, arg]));
        true
    }
    fn receive(&self) -> Result<Option<Value>> {
        self.replies.borrow_mut().pop_front().transpose()
    }
    fn checking(&self) -> bool {
        true
    }
}

fn run(engine: &mut Engine<Fake>, event: Event) -> Vec<Value> {
    let mut replies = Vec::new();
    engine
        .advance(event, &mut 10, &mut |packet| {
            replies.push(packet);
            true
        })
        .unwrap();
    replies
}

fn live() -> Engine<Fake> {
    let (tx, _) = mpsc::sync_channel(2);
    let mut engine = Engine::new(Fake::default(), tx);
    let ready = json!({"caps":{"balanced":true},"state":{"mode":"manual"}});
    let mut packet = ready.clone();
    packet["ini"] = json!("internal");
    engine.client.replies.borrow_mut().push_back(Ok(packet));
    assert_eq!(run(&mut engine, Event::Wake), [json!({"checking":true}), ready]);
    engine
}

fn automatic() -> Automatic {
    Automatic {
        config: rules::Config {
            battery: true,
            threshold: 85,
            games: vec![("Private.exe".into(), "balanced".into()), ("Second.exe".into(), "eco".into())],
        },
        matched: -1,
        token: 71,
        _watch: None,
    }
}

#[test]
fn matched_rules_have_priority_and_never_forward_executable_names() {
    let mut a = automatic();
    let standby = json!({"game":"standby","guard":0});
    assert_eq!(pending(Some(&a), &Value::Null), Some(json!("standby")));
    assert_eq!(pending(Some(&a), &standby), None);
    a.matched = 0;
    assert_eq!(pending(Some(&a), &standby), Some(json!(["balanced", 85])));
    let hot = json!({"game":"balanced","mode":"eco","guard":85,"reason":"thermal"});
    assert_eq!(pending(Some(&a), &hot), None);
    a.matched = 1;
    assert_eq!(pending(Some(&a), &hot), Some(json!("eco")));
    a.matched = -2;
    assert_eq!(pending(Some(&a), &hot), Some(json!("standby")));
    a.config.battery = false;
    assert_eq!(pending(Some(&a), &hot), Some(Value::Null));
    a.matched = 0;
    a.config.threshold = 0;
    assert_eq!(pending(Some(&a), &hot), Some(json!("balanced")));
    assert_eq!(pending(None, &hot), Some(Value::Null));
    assert_eq!(pending(None, &Value::Null), None);
}

#[test]
fn headless_match_resume_and_override_need_no_samples_or_window() {
    let mut e = live();
    e.automatic = Some(automatic());
    run(&mut e, Event::Request(json!(["hold", true])));
    assert!(run(&mut e, Event::Match(70, 1)).is_empty());
    assert_eq!(run(&mut e, Event::Match(71, 0)), [json!({"matched":0})]);
    assert!(e.client.commands.borrow().is_empty());
    run(&mut e, Event::Request(json!(["hold", false])));
    run(&mut e, Event::Resume);
    for _ in 0..100 {
        run(&mut e, Event::Wake);
    }
    assert_eq!(*e.client.commands.borrow(), [json!(["game", ["balanced", 85]]), json!(["power", true])]);
    e.client
        .replies
        .borrow_mut()
        .push_back(Ok(json!({"ok":"game","state":{"mode":"balanced","game":"balanced","guard":85}})));
    run(&mut e, Event::Request(json!(["mode", "eco"])));
    e.client.replies.borrow_mut().push_back(Ok(json!({"ok":"mode","state":{"mode":"eco","game":null}})));
    assert_eq!(run(&mut e, Event::Wake)[0]["paused"], 1);
    assert!(e.automatic.is_none());
    assert!(run(&mut e, Event::Match(71, 1)).is_empty());
    assert_eq!(e.client.commands.borrow().len(), 3);
}

#[test]
fn session_options_validate_and_release_without_rearming() {
    let mut e = live();
    for arg in [json!(["bad", -1]), json!(["[]", -1]), json!([r#"[["bad.exe","turbo"]]"#, -1]), json!(["[]", 0])] {
        assert_eq!(run(&mut e, Event::Request(json!(["rules", arg]))), [json!({"paused":2})]);
        assert!(e.automatic.is_none());
    }
    let raw = rules::encode(&rules::Config { battery: true, ..Default::default() }).unwrap();
    run(&mut e, Event::Request(json!(["rules", [raw, -1]])));
    assert_eq!(*e.client.commands.borrow(), [json!(["game", "standby"])]);
    assert!(e.automatic.as_ref().unwrap()._watch.is_none());
    e.client.replies.borrow_mut().push_back(Ok(json!({"ok":"game","state":{"game":"standby"}})));
    run(&mut e, Event::Request(json!(["rules", null])));
    assert_eq!(e.client.commands.borrow()[1], json!(["game", null]));
    assert!(e.automatic.is_none());
}

#[test]
fn a_rejected_edit_does_not_displace_the_pending_one() {
    let mut e = live();
    run(&mut e, Event::Request(json!(["mode", "balanced"])));
    assert_eq!(run(&mut e, Event::Request(json!(["mode", "eco"]))), [json!({"rejected":true})]);
    run(&mut e, Event::Request(json!(["sample", null])));
    e.client.replies.borrow_mut().push_back(Ok(json!({"samples":[60,50]})));
    run(&mut e, Event::Wake);
    assert!(e.busy);
    assert_eq!(*e.client.commands.borrow(), [json!(["mode", "balanced"]), json!(["sample", null])]);
    e.client.replies.borrow_mut().push_back(Err("helper-timeout".into()));
    assert_eq!(e.advance(Event::Wake, &mut 1, &mut |_| true).unwrap_err(), "helper-timeout");
}

#[test]
fn tray_read_is_single_flight_and_cannot_replay_into_the_renderer() {
    let mut e = live();
    let (tx, rx) = mpsc::sync_channel(1);
    assert!(run(&mut e, Event::Peek(Box::new(|_| panic!("stale menu")))).is_empty());
    assert!(run(
        &mut e,
        Event::Peek(Box::new(move |view| {
            let _ = tx.try_send(view);
        }))
    )
    .is_empty());
    assert_eq!(*e.client.commands.borrow(), [json!(["peek", null])]);
    e.client.replies.borrow_mut().push_back(Ok(json!({"peek":{"samples":[67,58]}})));
    assert!(run(&mut e, Event::Wake).is_empty());
    let result = rx.try_recv().unwrap();
    assert_eq!(result.readings["samples"], json!([67, 58]));
    assert_eq!(result.presets, [false, false, true]);
    let (tx, rx) = mpsc::sync_channel(1);
    run(
        &mut e,
        Event::Peek(Box::new(move |view| {
            let _ = tx.try_send(view);
        })),
    );
    drop(rx);
    e.client.replies.borrow_mut().push_back(Ok(json!({"peek":{"samples":[67,58]},"state":{"mode":"eco"}})));
    let packet = run(&mut e, Event::Wake);
    assert_eq!(packet[0]["state"]["mode"], "eco");
    assert!(packet[0]["peek"].is_null());
    assert!(e.peek.is_none());
}

#[test]
fn tray_rechecks_every_selection_before_applying() {
    let mut e = live();
    e.caps["turbo"] = json!(true);
    for n in [0, 1, 3, usize::MAX] {
        assert!(run(&mut e, Event::Preset(n)).is_empty());
    }
    e.hold = true;
    run(&mut e, Event::Preset(2));
    e.hold = false;
    e.state["fallback"] = json!(true);
    run(&mut e, Event::Preset(2));
    e.state["fallback"] = json!(false);
    e.automatic = Some(automatic());
    e.state["game"] = json!("standby");
    run(&mut e, Event::Preset(2));
    e.automatic = None;
    e.state["game"] = Value::Null;
    assert!(e.client.commands.borrow().is_empty());
    assert_eq!(run(&mut e, Event::Preset(2)), [json!({"applying":true})]);
    assert!(run(&mut e, Event::Preset(2)).is_empty());
    assert_eq!(*e.client.commands.borrow(), [json!(["mode", "balanced"])]);
}

#[test]
fn never_forward_transport_or_unverified_commands_from_the_window() {
    for key in ["peek", "preset", "game", "prepare", "start", "heartbeat", "power", "observe", "open", "unknown"] {
        let mut e = live();
        assert!(e.request(json!([key, null]), &mut 0).is_err());
        assert!(e.client.commands.borrow().is_empty());
    }
    let mut e = live();
    e.state = Value::Null;
    assert!(e.request(json!(["mode", "balanced"]), &mut 0).is_err());
    assert!(e.observe(&mut json!({"state":{}})).is_err());
    assert!(e.client.commands.borrow().is_empty());
}

#[test]
fn idle_resume_or_closed_window_cannot_launch_a_client() {
    let endpoint = crate::Endpoint::new(|_| false);
    assert!(!endpoint.snapshot());
    assert!(endpoint.peek(|| panic!("no session")).is_none());
    assert!(!endpoint.preset(2));
    endpoint.resume();
    assert!(!endpoint.request(json!(["sample", null])));
    assert!(!endpoint.request(json!(["open", true])));
    for arg in [json!(null), json!("prompt"), json!("sign-in")] {
        assert!(!endpoint.request(json!(["open", arg])));
    }
    assert_eq!(crate::access(&json!(["open", "portable"])), Some(crate::Access::Portable));
    assert_eq!(crate::access(&json!(["open", "auto"])), Some(crate::Access::Auto));
    assert_eq!(crate::access(&json!(["open", "service"])), Some(crate::Access::Service));
    endpoint.close();
    assert!(!endpoint.request(json!(["open", null])));
    assert!(endpoint.events.get().is_none());
}

#[test]
fn snapshots_follow_latest_confirmed_state_without_replaying_writes() {
    let mut e = live();
    e.automatic = Some(automatic());
    run(&mut e, Event::Match(71, 0));
    let pending = run(&mut e, Event::Snapshot);
    assert_eq!(pending[0]["busy"], true);
    assert_eq!(pending[0]["state"]["mode"], "manual");
    let confirmed = json!({"mode":"eco","game":"balanced","guard":85,"reason":"thermal","smart":true});
    e.client.replies.borrow_mut().push_back(Ok(json!({
        "state":confirmed,"samples":[61,54],"ok":"game","ini":"private","allowed":true
    })));
    for _ in 0..50 {
        let packets = run(&mut e, Event::Snapshot);
        let view = packets.last().unwrap();
        assert_eq!(view["snapshot"], true);
        assert_eq!(view["busy"], false);
        assert_eq!(view["matched"], 0);
        assert_eq!(view["keys"], false);
        assert_eq!(view["caps"], e.caps);
        assert_eq!(view["state"], confirmed);
        assert_eq!(rules::Config::parse(view["rules"].as_str().unwrap()), Some(automatic().config));
        for key in ["ok", "allowed", "ini", "samples", "duty"] {
            assert!(view.get(key).is_none());
        }
    }
    assert_eq!(*e.client.commands.borrow(), [json!(["game", ["balanced", 85]])]);
}

#[test]
fn no_snapshot_from_a_pending_or_held_session() {
    for hold in [false, true] {
        let mut e = live();
        e.hold = hold;
        if !hold {
            e.state = Value::Null;
        }
        assert!(e.advance(Event::Snapshot, &mut 1, &mut |_| panic!("unexpected view")).is_err());
        assert!(e.client.commands.borrow().is_empty());
    }
}

#[test]
fn resident_loop_accepts_a_new_session_only_after_explicit_reapproval() {
    let (tx, rx) = mpsc::sync_channel(16);
    for event in [
        Event::Connect(crate::Access::SignIn(crate::Startup::AutoAc)),
        Event::Wake,
        Event::Connect(crate::Access::Service),
        Event::Request(json!(["sample", null])),
    ] {
        tx.send(event).unwrap();
    }
    tx.send(Event::End).unwrap();
    let mut connections = 0;
    let mut delivered = vec![];
    crate::run(
        tx,
        rx,
        Default::default(),
        |packet| {
            delivered.push(packet);
            true
        },
        |_, _, route| {
            assert_eq!(
                route,
                if connections == 0 { crate::Access::SignIn(crate::Startup::AutoAc) } else { crate::Access::Service }
            );
            connections += 1;
            let fake = Fake::default();
            fake.replies.borrow_mut().push_back(if connections == 1 {
                Err("cancelled".into())
            } else {
                Ok(json!({"caps":{},"state":{"mode":"manual"}}))
            });
            fake
        },
    );
    assert_eq!(connections, 2);
    assert_eq!(
        delivered,
        [
            json!({"checking":true}),
            json!({"ended":"cancelled"}),
            json!({"checking":true}),
            json!({"caps":{},"state":{"mode":"manual"}})
        ]
    );
}
