use gamegg_core::model::{Avatar, C2S, S2C, Stroke};
use gamegg_core::{EngineOutput, RoomEngine};

fn parse_out(s: &str) -> EngineOutput {
    serde_json::from_str(s).expect("valid EngineOutput JSON")
}

fn parse_s2c(s: &str) -> S2C {
    serde_json::from_str(s).expect("valid S2C JSON")
}

fn hello_create(name: &str) -> String {
    serde_json::to_string(&C2S::Hello {
        name: name.into(),
        avatar: Avatar::default(),
        code: None,
        create: true,
        resume: None,
    })
    .unwrap()
}

fn hello_join(name: &str, code: &str) -> String {
    serde_json::to_string(&C2S::Hello {
        name: name.into(),
        avatar: Avatar::default(),
        code: Some(code.into()),
        create: false,
        resume: None,
    })
    .unwrap()
}

fn hello_resume(token: &str) -> String {
    serde_json::to_string(&C2S::Hello {
        name: String::new(),
        avatar: Avatar::default(),
        code: None,
        create: false,
        resume: Some(token.into()),
    })
    .unwrap()
}

#[test]
fn test_join_resume_and_state_roundtrip() {
    let mut now = 1_700_000_000_000i64;
    let mut eng = RoomEngine::new("ABCD", now as f64);

    // Host creates room on conn 1
    let out1 = parse_out(&eng.handle_c2s(1, &hello_create("Alice"), now as f64));
    assert!(!out1.should_delete);
    assert_eq!(out1.messages.len(), 2);
    let token_alice = match parse_s2c(&out1.messages[0].json) {
        S2C::Welcome { you, token, code, .. } => {
            assert_eq!(you, 0);
            assert_eq!(code, "ABCD");
            token
        }
        other => panic!("expected Welcome, got {:?}", other),
    };

    // Bob joins on conn 2
    now += 100;
    let out2 = parse_out(&eng.handle_c2s(2, &hello_join("Bob", "ABCD"), now as f64));
    assert_eq!(out2.messages.len(), 3); // Welcome to Bob + Snapshot to Alice + Snapshot to Bob
    let token_bob = match parse_s2c(&out2.messages[0].json) {
        S2C::Welcome { you, token, .. } => {
            assert_eq!(you, 1);
            token
        }
        other => panic!("expected Welcome, got {:?}", other),
    };
    assert!(!token_bob.is_empty());

    // Duplicate name rejected
    let dup = parse_out(&eng.handle_c2s(3, &hello_join("alice", "ABCD"), now as f64));
    assert!(matches!(parse_s2c(&dup.messages[0].json), S2C::Error { .. }));

    // Export and import state
    let exported = eng.export_state();
    let mut eng2 = RoomEngine::import_state(&exported).expect("import_state succeeds");

    // Alice disconnects on conn 1, stays seated across long idle, then resumes on conn 10
    now += 500;
    let dc = parse_out(&eng2.on_disconnect(1, now as f64));
    assert!(dc.next_alarm_ms.is_none()); // no disconnect timeout alarm
    assert!(!dc.should_delete); // Bob is still connected

    now += 120_000;
    eng2.tick(now as f64);

    now += 1000;
    let res = parse_out(&eng2.handle_c2s(10, &hello_resume(&token_alice), now as f64));
    assert!(matches!(
        parse_s2c(&res.messages[0].json),
        S2C::Welcome { you: 0, .. }
    ));

    // Verify snapshot_for works directly
    let snap_s2c = parse_s2c(&eng2.snapshot_for(0, now as f64));
    match snap_s2c {
        S2C::Snapshot { snap } => {
            assert_eq!(snap.code, "ABCD");
            assert_eq!(snap.players.len(), 2);
            assert!(snap.players[0].connected);
            assert_eq!(snap.phase_ends_at_ms, None);
        }
        other => panic!("expected Snapshot, got {:?}", other),
    }
}

#[test]
fn test_mafia_and_bots_ticking() {
    let mut now = 1_700_000_000_000i64;
    let mut eng = RoomEngine::new("MAFA", now as f64);
    eng.handle_c2s(1, &hello_create("Host"), now as f64);

    // Add 4 bots -> 5 players total
    for _ in 0..4 {
        eng.handle_c2s(1, &serde_json::to_string(&C2S::AddBot).unwrap(), now as f64);
    }

    // Start Mafia
    let start_out = parse_out(&eng.handle_c2s(
        1,
        &serde_json::to_string(&C2S::Start { override_ready: true }).unwrap(),
        now as f64,
    ));
    assert!(start_out.next_alarm_ms.is_some());

    let snap = match parse_s2c(&eng.snapshot_for(0, now as f64)) {
        S2C::Snapshot { snap } => snap,
        _ => panic!("expected snapshot"),
    };
    assert_eq!(snap.in_game.as_deref(), Some("mafia"));
    assert!(snap.phase_ends_at_ms.is_some());
    let mv = snap.mafia.expect("mafia view");
    assert_eq!(mv.phase, "night");

    // Advance through bot alarms during Night until Discussion starts
    let mut reached_discussion = false;
    for _ in 0..20 {
        let Some(alarm) = eng.next_alarm_ms() else { break };
        now = (alarm as i64).max(now + 1);
        eng.tick(now as f64);
        if let S2C::Snapshot { snap } = parse_s2c(&eng.snapshot_for(0, now as f64)) {
            if let Some(m) = snap.mafia {
                if m.phase == "discussion" {
                    reached_discussion = true;
                    break;
                }
            }
        }
    }
    assert!(reached_discussion, "Mafia should transition from night to discussion");

    // Host skips discussion -> voting
    let skip_out = parse_out(&eng.handle_c2s(
        1,
        &serde_json::to_string(&C2S::SkipDiscussion).unwrap(),
        now as f64,
    ));
    assert!(skip_out.next_alarm_ms.is_some());
    if let S2C::Snapshot { snap } = parse_s2c(&eng.snapshot_for(0, now as f64)) {
        assert_eq!(snap.mafia.unwrap().phase, "voting");
    }
}

#[test]
fn test_draw_and_guess_flow() {
    let mut now = 1_700_000_000_000i64;
    let mut eng = RoomEngine::new("DRAW", now as f64);
    eng.handle_c2s(1, &hello_create("Alice"), now as f64);
    eng.handle_c2s(2, &hello_join("Bob", "DRAW"), now as f64);
    eng.handle_c2s(
        1,
        &serde_json::to_string(&C2S::SetMode { mode: "draw".into() }).unwrap(),
        now as f64,
    );
    eng.handle_c2s(
        1,
        &serde_json::to_string(&C2S::Start { override_ready: true }).unwrap(),
        now as f64,
    );

    let snap = match parse_s2c(&eng.snapshot_for(0, now as f64)) {
        S2C::Snapshot { snap } => snap,
        _ => panic!("expected snapshot"),
    };
    let dv = snap.draw.expect("draw view");
    assert_eq!(dv.phase, "choosing");
    let drawer_id = dv.drawer.expect("drawer id");
    let drawer_conn = if drawer_id == 0 { 1 } else { 2 };
    let guesser_conn = if drawer_id == 0 { 2 } else { 1 };

    // Drawer chooses word 0
    now += 1000;
    eng.handle_c2s(
        drawer_conn,
        &serde_json::to_string(&C2S::ChooseWord { index: 0 }).unwrap(),
        now as f64,
    );

    let drawer_snap = match parse_s2c(&eng.snapshot_for(drawer_id, now as f64)) {
        S2C::Snapshot { snap } => snap.draw.unwrap(),
        _ => panic!("expected snapshot"),
    };
    assert_eq!(drawer_snap.phase, "drawing");
    let word = drawer_snap.word.expect("drawer sees word");

    // Drawer adds a stroke
    now += 500;
    eng.handle_c2s(
        drawer_conn,
        &serde_json::to_string(&C2S::Stroke {
            stroke: Stroke {
                c: 0,
                sz: 1,
                erase: false,
                pts: vec![[0.1, 0.1], [0.5, 0.5]],
                ..Default::default()
            },
        })
        .unwrap(),
        now as f64,
    );

    // Guesser guesses the word -> everyone guessed -> round_end
    now += 500;
    eng.handle_c2s(
        guesser_conn,
        &serde_json::to_string(&C2S::Chat { text: word }).unwrap(),
        now as f64,
    );
    let end_snap = match parse_s2c(&eng.snapshot_for(drawer_id, now as f64)) {
        S2C::Snapshot { snap } => snap.draw.unwrap(),
        _ => panic!("expected snapshot"),
    };
    assert_eq!(end_snap.phase, "round_end");
    assert!(end_snap.scores.iter().any(|(_, s)| *s > 0));
}

#[test]
fn test_telephone_with_bot() {
    let mut now = 1_700_000_000_000i64;
    let mut eng = RoomEngine::new("PHNE", now as f64);
    eng.handle_c2s(1, &hello_create("Alice"), now as f64);
    eng.handle_c2s(1, &serde_json::to_string(&C2S::AddBot).unwrap(), now as f64);
    eng.handle_c2s(
        1,
        &serde_json::to_string(&C2S::SetMode { mode: "phone".into() }).unwrap(),
        now as f64,
    );
    eng.handle_c2s(
        1,
        &serde_json::to_string(&C2S::Start { override_ready: true }).unwrap(),
        now as f64,
    );

    // Step 0: prompt
    eng.handle_c2s(
        1,
        &serde_json::to_string(&C2S::PhoneText { text: "A cat on a rocket".into() }).unwrap(),
        now as f64,
    );
    // Tick until bot submits -> moves to draw
    for _ in 0..5 {
        if let Some(alarm) = eng.next_alarm_ms() {
            now = (alarm as i64).max(now + 1);
            eng.tick(now as f64);
        }
        if let S2C::Snapshot { snap } = parse_s2c(&eng.snapshot_for(0, now as f64)) {
            if snap.phone.as_ref().map(|p| p.phase.as_str()) == Some("draw") {
                break;
            }
        }
    }
    let snap = match parse_s2c(&eng.snapshot_for(0, now as f64)) {
        S2C::Snapshot { snap } => snap.phone.unwrap(),
        _ => panic!("expected snapshot"),
    };
    assert_eq!(snap.phase, "draw");

    // Step 1: draw
    eng.handle_c2s(
        1,
        &serde_json::to_string(&C2S::Stroke {
            stroke: Stroke {
                c: 1,
                sz: 2,
                erase: false,
                pts: vec![[0.2, 0.2], [0.8, 0.8]],
                ..Default::default()
            },
        })
        .unwrap(),
        now as f64,
    );
    eng.handle_c2s(1, &serde_json::to_string(&C2S::PhoneDone).unwrap(), now as f64);
    for _ in 0..5 {
        if let Some(alarm) = eng.next_alarm_ms() {
            now = (alarm as i64).max(now + 1);
            eng.tick(now as f64);
        }
        if let S2C::Snapshot { snap } = parse_s2c(&eng.snapshot_for(0, now as f64)) {
            if snap.phone.as_ref().map(|p| p.phase.as_str()) == Some("describe") {
                break;
            }
        }
    }
    let snap2 = match parse_s2c(&eng.snapshot_for(0, now as f64)) {
        S2C::Snapshot { snap } => snap.phone.unwrap(),
        _ => panic!("expected snapshot"),
    };
    assert_eq!(snap2.phase, "describe");

    // Host can finish after reveal when all rounds complete
    // Advance remaining steps by ticking alarms
    for _ in 0..20 {
        if let Some(alarm) = eng.next_alarm_ms() {
            now = (alarm as i64).max(now + 1);
            eng.tick(now as f64);
        } else {
            break;
        }
    }
    let snap3 = match parse_s2c(&eng.snapshot_for(0, now as f64)) {
        S2C::Snapshot { snap } => snap.phone.unwrap(),
        _ => panic!("expected snapshot"),
    };
    assert_eq!(snap3.phase, "reveal");

    eng.handle_c2s(
        1,
        &serde_json::to_string(&C2S::RevealFinish).unwrap(),
        now as f64,
    );
    let snap4 = match parse_s2c(&eng.snapshot_for(0, now as f64)) {
        S2C::Snapshot { snap } => snap.phone.unwrap(),
        _ => panic!("expected snapshot"),
    };
    assert_eq!(snap4.phase, "ended");
}

#[test]
fn test_pause_resume_leave_and_shape_strokes() {
    let mut now = 1_700_000_000_000i64;
    let mut eng = RoomEngine::new("SHAP", now as f64);
    eng.handle_c2s(1, &hello_create("Alice"), now as f64);
    eng.handle_c2s(2, &hello_join("Bob", "SHAP"), now as f64);
    eng.handle_c2s(
        1,
        &serde_json::to_string(&C2S::SetMode { mode: "draw".into() }).unwrap(),
        now as f64,
    );
    eng.handle_c2s(
        1,
        &serde_json::to_string(&C2S::Start { override_ready: true }).unwrap(),
        now as f64,
    );

    let drawer_id = match parse_s2c(&eng.snapshot_for(0, now as f64)) {
        S2C::Snapshot { snap } => snap.draw.unwrap().drawer.unwrap(),
        _ => panic!("expected snapshot"),
    };
    let drawer_conn = if drawer_id == 0 { 1 } else { 2 };

    // Choose word -> Drawing phase (80s)
    eng.handle_c2s(
        drawer_conn,
        &serde_json::to_string(&C2S::ChooseWord { index: 0 }).unwrap(),
        now as f64,
    );

    // Advance 5 seconds, then pause
    now += 5_000;
    let pause_out = parse_out(&eng.handle_c2s(
        1,
        &serde_json::to_string(&C2S::Pause { paused: true }).unwrap(),
        now as f64,
    ));
    assert!(pause_out.next_alarm_ms.is_none());
    let paused_snap = match parse_s2c(&eng.snapshot_for(0, now as f64)) {
        S2C::Snapshot { snap } => snap,
        _ => panic!("expected snapshot"),
    };
    assert_eq!(paused_snap.phase_ends_at_ms, None);
    let frozen_rem = paused_snap.draw.unwrap().remaining_ms;
    assert!(frozen_rem <= 75_000 && frozen_rem >= 74_000);

    // Tick 20 seconds while paused -> remaining_ms must not change
    now += 20_000;
    eng.tick(now as f64);
    let still_paused = match parse_s2c(&eng.snapshot_for(0, now as f64)) {
        S2C::Snapshot { snap } => snap,
        _ => panic!("expected snapshot"),
    };
    assert_eq!(still_paused.draw.unwrap().remaining_ms, frozen_rem);
    assert_eq!(still_paused.phase_ends_at_ms, None);

    // Resume -> phase_ends_at_ms recalculated from now + frozen_rem
    let resume_out = parse_out(&eng.handle_c2s(
        1,
        &serde_json::to_string(&C2S::Pause { paused: false }).unwrap(),
        now as f64,
    ));
    assert!(resume_out.next_alarm_ms.is_some());
    let resumed = match parse_s2c(&eng.snapshot_for(0, now as f64)) {
        S2C::Snapshot { snap } => snap,
        _ => panic!("expected snapshot"),
    };
    assert_eq!(resumed.phase_ends_at_ms, Some(now + frozen_rem));

    // Drawer sends a 36-point Circle shape stroke + 5-point Rect stroke
    let circle_pts: Vec<[f32; 2]> = (0..=36)
        .map(|i| {
            let a = (i as f32 / 36.0) * std::f32::consts::TAU;
            [0.5 + 0.2 * a.cos(), 0.5 + 0.2 * a.sin()]
        })
        .collect();
    eng.handle_c2s(
        drawer_conn,
        &serde_json::to_string(&C2S::Stroke {
            stroke: Stroke { c: 2, sz: 2, erase: false, pts: circle_pts, ..Default::default() },
        })
        .unwrap(),
        now as f64,
    );
    eng.handle_c2s(
        drawer_conn,
        &serde_json::to_string(&C2S::Stroke {
            stroke: Stroke {
                c: 4,
                sz: 1,
                erase: false,
                pts: vec![[0.1, 0.1], [0.4, 0.1], [0.4, 0.4], [0.1, 0.4], [0.1, 0.1]],
                ..Default::default()
            },
        })
        .unwrap(),
        now as f64,
    );
    let draw_snap = match parse_s2c(&eng.snapshot_for(0, now as f64)) {
        S2C::Snapshot { snap } => snap.draw.unwrap(),
        _ => panic!("expected snapshot"),
    };
    assert_eq!(draw_snap.strokes.len(), 2);
    assert_eq!(draw_snap.strokes[0].pts.len(), 37);
    assert_eq!(draw_snap.strokes[1].pts.len(), 5);

    // Bob leaves mid-game -> does NOT auto-pause, seat stays
    let leave_out = parse_out(&eng.handle_c2s(
        2,
        &serde_json::to_string(&C2S::Leave).unwrap(),
        now as f64,
    ));
    assert!(!leave_out.should_delete);
    let after_leave = match parse_s2c(&eng.snapshot_for(0, now as f64)) {
        S2C::Snapshot { snap } => snap,
        _ => panic!("expected snapshot"),
    };
    assert_eq!(after_leave.paused, None);
    assert!(!after_leave.players[1].connected);
}

#[test]
fn test_redo_stroke_and_no_disconnect_timeout() {
    let mut now = 1_700_000_000_000i64;
    let mut eng = RoomEngine::new("REDO", now as f64);
    eng.handle_c2s(1, &hello_create("Alice"), now as f64);
    eng.handle_c2s(2, &hello_join("Bob", "REDO"), now as f64);
    eng.handle_c2s(1, &serde_json::to_string(&C2S::SetMode { mode: "draw".into() }).unwrap(), now as f64);
    eng.handle_c2s(1, &serde_json::to_string(&C2S::Start { override_ready: true }).unwrap(), now as f64);

    let drawer_id = match parse_s2c(&eng.snapshot_for(0, now as f64)) {
        S2C::Snapshot { snap } => snap.draw.unwrap().drawer.unwrap(),
        _ => panic!("expected snapshot"),
    };
    let drawer_conn = if drawer_id == 0 { 1 } else { 2 };
    eng.handle_c2s(drawer_conn, &serde_json::to_string(&C2S::ChooseWord { index: 0 }).unwrap(), now as f64);

    // Draw two strokes, undo one, redo it, undo again, draw new stroke (clears redo)
    let s1 = Stroke { c: 0, sz: 1, erase: false, pts: vec![[0.1, 0.1], [0.2, 0.2]], ..Default::default() };
    let s2 = Stroke { c: 1, sz: 2, erase: false, pts: vec![[0.3, 0.3], [0.4, 0.4]], ..Default::default() };
    let s3 = Stroke { c: 2, sz: 1, erase: false, pts: vec![[0.5, 0.5], [0.6, 0.6]], ..Default::default() };
    eng.handle_c2s(drawer_conn, &serde_json::to_string(&C2S::Stroke { stroke: s1 }).unwrap(), now as f64);
    eng.handle_c2s(drawer_conn, &serde_json::to_string(&C2S::Stroke { stroke: s2.clone() }).unwrap(), now as f64);
    eng.handle_c2s(drawer_conn, &serde_json::to_string(&C2S::UndoStroke).unwrap(), now as f64);

    let after_undo = match parse_s2c(&eng.snapshot_for(drawer_id, now as f64)) {
        S2C::Snapshot { snap } => snap.draw.unwrap(),
        _ => panic!("expected snapshot"),
    };
    assert_eq!(after_undo.strokes.len(), 1);

    eng.handle_c2s(drawer_conn, &serde_json::to_string(&C2S::RedoStroke).unwrap(), now as f64);
    let after_redo = match parse_s2c(&eng.snapshot_for(drawer_id, now as f64)) {
        S2C::Snapshot { snap } => snap.draw.unwrap(),
        _ => panic!("expected snapshot"),
    };
    assert_eq!(after_redo.strokes.len(), 2);
    assert_eq!(after_redo.strokes[1], s2);

    // Undo then new stroke clears redo stack
    eng.handle_c2s(drawer_conn, &serde_json::to_string(&C2S::UndoStroke).unwrap(), now as f64);
    eng.handle_c2s(drawer_conn, &serde_json::to_string(&C2S::Stroke { stroke: s3.clone() }).unwrap(), now as f64);
    eng.handle_c2s(drawer_conn, &serde_json::to_string(&C2S::RedoStroke).unwrap(), now as f64);
    let after_clear_redo = match parse_s2c(&eng.snapshot_for(drawer_id, now as f64)) {
        S2C::Snapshot { snap } => snap.draw.unwrap(),
        _ => panic!("expected snapshot"),
    };
    assert_eq!(after_clear_redo.strokes.len(), 2);
    assert_eq!(after_clear_redo.strokes[1], s3);
}

#[test]
fn test_disconnect_no_auto_pause_and_fill_hex_stroke() {
    let mut now = 1_700_000_000_000i64;
    let mut eng = RoomEngine::new("FILL", now as f64);
    eng.handle_c2s(1, &hello_create("Alice"), now as f64);
    eng.handle_c2s(2, &hello_join("Bob", "FILL"), now as f64);
    eng.handle_c2s(1, &serde_json::to_string(&C2S::SetMode { mode: "draw".into() }).unwrap(), now as f64);
    eng.handle_c2s(1, &serde_json::to_string(&C2S::Start { override_ready: true }).unwrap(), now as f64);

    let drawer_id = match parse_s2c(&eng.snapshot_for(0, now as f64)) {
        S2C::Snapshot { snap } => snap.draw.unwrap().drawer.unwrap(),
        _ => panic!("expected snapshot"),
    };
    let drawer_conn = if drawer_id == 0 { 1 } else { 2 };
    let other_conn = if drawer_conn == 1 { 2 } else { 1 };
    eng.handle_c2s(drawer_conn, &serde_json::to_string(&C2S::ChooseWord { index: 0 }).unwrap(), now as f64);

    // Other player disconnects -> game MUST NOT auto-pause
    now += 1000;
    let dc = parse_out(&eng.on_disconnect(other_conn, now as f64));
    assert!(dc.next_alarm_ms.is_some()); // phase timer still active!
    let snap = match parse_s2c(&eng.snapshot_for(drawer_id, now as f64)) {
        S2C::Snapshot { snap } => snap,
        _ => panic!("expected snapshot"),
    };
    assert_eq!(snap.paused, None);
    assert!(snap.phase_ends_at_ms.is_some());

    // Bucket fill + custom hex stroke roundtrip (including backwards-compatible JSON)
    let fill_json = r##"{"t":"stroke","stroke":{"c":11,"sz":1,"erase":false,"hex":"#FF00AA","fill":true,"pts":[[0.42,0.55]]}}"##;
    eng.handle_c2s(drawer_conn, fill_json, now as f64);
    let draw_snap = match parse_s2c(&eng.snapshot_for(drawer_id, now as f64)) {
        S2C::Snapshot { snap } => snap.draw.unwrap(),
        _ => panic!("expected snapshot"),
    };
    assert_eq!(draw_snap.strokes.len(), 1);
    assert_eq!(draw_snap.strokes[0].c, 11);
    assert_eq!(draw_snap.strokes[0].hex.as_deref(), Some("#FF00AA"));
    assert!(draw_snap.strokes[0].fill);
    assert_eq!(draw_snap.strokes[0].pts, vec![[0.42, 0.55]]);
}

#[test]
fn test_draw_bot_broadcasts_strokes_and_phone_incoming_preserved() {
    // 1. Draw bot drawer broadcasts strokes via EngineOutput on tick()
    let mut now = 1_700_000_000_000i64;
    let mut eng = RoomEngine::new("BOTD", now as f64);
    eng.handle_c2s(1, &hello_create("Alice"), now as f64);
    eng.handle_c2s(1, &serde_json::to_string(&C2S::AddBot).unwrap(), now as f64);
    eng.handle_c2s(1, &serde_json::to_string(&C2S::SetMode { mode: "draw".into() }).unwrap(), now as f64);
    eng.handle_c2s(1, &serde_json::to_string(&C2S::Start { override_ready: true }).unwrap(), now as f64);

    // If Alice happens to be drawer, choose word so turn 2 has bot as drawer; or advance to drawing with bot
    let mut bot_drew_broadcast = false;
    for _ in 0..40 {
        let snap = match parse_s2c(&eng.snapshot_for(0, now as f64)) {
            S2C::Snapshot { snap } => snap,
            _ => panic!("expected snapshot"),
        };
        if let Some(dv) = snap.draw {
            if dv.phase == "choosing" && dv.you_are_drawer {
                eng.handle_c2s(1, &serde_json::to_string(&C2S::ChooseWord { index: 0 }).unwrap(), now as f64);
            }
        }
        let Some(alarm) = eng.next_alarm_ms() else { break };
        now = (alarm as i64).max(now + 1);
        let out = parse_out(&eng.tick(now as f64));
        for m in &out.messages {
            if let S2C::Snapshot { snap } = parse_s2c(&m.json) {
                if let Some(dv) = snap.draw {
                    if dv.drawer == Some(1) && !dv.strokes.is_empty() {
                        bot_drew_broadcast = true;
                    }
                }
            }
        }
        if bot_drew_broadcast {
            break;
        }
    }
    assert!(bot_drew_broadcast, "Draw bot should broadcast strokes on tick()");

    // 2. Telephone incoming_for keeps prompt_text/received_drawing after submit
    let mut pnow = 1_700_000_000_000i64;
    let mut peng = RoomEngine::new("PHN2", pnow as f64);
    peng.handle_c2s(1, &hello_create("Alice"), pnow as f64);
    peng.handle_c2s(2, &hello_join("Bob", "PHN2"), pnow as f64);
    peng.handle_c2s(1, &serde_json::to_string(&C2S::SetMode { mode: "phone".into() }).unwrap(), pnow as f64);
    peng.handle_c2s(1, &serde_json::to_string(&C2S::Start { override_ready: true }).unwrap(), pnow as f64);

    // Step 0: both submit prompts -> Step 1 (draw)
    peng.handle_c2s(1, &serde_json::to_string(&C2S::PhoneText { text: "Alice prompt".into() }).unwrap(), pnow as f64);
    peng.handle_c2s(2, &serde_json::to_string(&C2S::PhoneText { text: "Bob prompt".into() }).unwrap(), pnow as f64);

    // Alice submits drawing first (Bob hasn't submitted yet) -> Alice must still see incoming prompt_text!
    peng.handle_c2s(1, &serde_json::to_string(&C2S::PhoneDone).unwrap(), pnow as f64);
    let alice_step1 = match parse_s2c(&peng.snapshot_for(0, pnow as f64)) {
        S2C::Snapshot { snap } => snap.phone.unwrap(),
        _ => panic!("expected snapshot"),
    };
    assert_eq!(alice_step1.phase, "draw");
    assert!(alice_step1.you_submitted);
    assert!(alice_step1.prompt_text.is_some(), "prompt_text should remain visible after PhoneDone");

    // Bob submits drawing -> Step 2 (describe)
    peng.handle_c2s(2, &serde_json::to_string(&C2S::PhoneDone).unwrap(), pnow as f64);
    // Alice submits description first -> Alice must still see received_drawing!
    peng.handle_c2s(1, &serde_json::to_string(&C2S::PhoneText { text: "A cool drawing".into() }).unwrap(), pnow as f64);
    let alice_step2 = match parse_s2c(&peng.snapshot_for(0, pnow as f64)) {
        S2C::Snapshot { snap } => snap.phone.unwrap(),
        _ => panic!("expected snapshot"),
    };
    assert_eq!(alice_step2.phase, "describe");
    assert!(alice_step2.you_submitted);
    assert!(alice_step2.received_drawing.is_some(), "received_drawing should remain visible after PhoneText");
}

