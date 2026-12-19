use w2_b019::*;

// -- constants / tables -----------------------------------------------------
#[test]
fn constants_match_source() {
    assert_eq!(MAX_TOTAL_CMDS, 16);
    assert_eq!(MIN_CMD_RATE, 10.0);
    assert_eq!(MAX_CMD_BUFFER, 4000);
    assert_eq!(CONNECTION_PROBLEM_TIME, 15.0);
    assert_eq!(MAX_BACKUP_COMMANDS, 16);
    assert_eq!(MAX_HEARTBEAT, -99999.0);
    assert_eq!(port_baked(), 27015);
    assert_eq!(ConnState::Connected.as_i32(), 3);
    assert_eq!(ConnState::from_i32(5), ConnState::Cinematic);
    assert_eq!(ConnState::from_i32(99), ConnState::Uninitialized);
    assert!(ConnState::Connected < ConnState::Active);
    assert!(ConnState::Disconnected < ConnState::Connecting);
}
fn port_baked() -> u16 { PORT_SERVER }

#[test]
fn registration_tables_complete() {
    assert_eq!(CLIENT_CVARS.len(), 50);
    assert_eq!(CLIENT_COMMANDS.len(), 48);
    // cl_interp is registered as ex_interp, cl_crosshair as crosshair
    assert!(CLIENT_CVARS.iter().any(|c| c.name == "ex_interp" && c.default == "0.01"));
    assert!(CLIENT_CVARS.iter().any(|c| c.name == "crosshair" && c.default == "1"));
    let ur = CLIENT_CVARS.iter().find(|c| c.name == "cl_updaterate").unwrap();
    assert_eq!(ur.flags, CVAR_USERINFO | CVAR_ARCHIVE);
    let trace = CLIENT_CVARS.iter().find(|c| c.name == "cl_trace_events").unwrap();
    assert_eq!(trace.flags, CVAR_ARCHIVE | CVAR_CHEAT);
    // "packet" is commented out in C and must not be registered
    assert!(!CLIENT_COMMANDS.iter().any(|c| c.name == "packet"));
    assert!(CLIENT_COMMANDS.iter().any(|c| c.name == "connect" && c.has_local_handler));
    assert!(CLIENT_COMMANDS.iter().any(|c| c.name == "noclip" && !c.has_local_handler));
    assert_eq!(DECLARED_GLOBAL_CVARS.len(), 41);
    assert!(DECLARED_GLOBAL_CVARS.contains(&"cl_lw"));
}

// -- predicates --------------------------------------------------------------
#[test]
fn predicates() {
    let mut cls = ClientStatic::default();
    cls.state = ConnState::Active;
    cls.key_dest = KeyDest::Game;
    assert!(cl_active(&cls));
    assert!(cl_is_in_game(&cls, false, 1));
    assert!(cl_is_in_game(&cls, true, 1)); // dedicated always
    assert!(cl_is_in_game(&cls, false, 8)); // multiplayer always
    cls.key_dest = KeyDest::Menu;
    assert!(cl_is_in_menu(&cls));
    assert!(!cl_is_in_game(&cls, false, 1));
    cls.key_dest = KeyDest::Console;
    assert!(cl_is_in_console(&cls));
    cls.envshot_disable_vis = true;
    assert!(cl_disable_visibility(&cls));
    cls.demoplayback = true;
    cls.demonum = 2;
    assert!(cl_is_playback_demo(&cls));
    assert!(cl_is_background_demo(&cls));
    cls.demonum = -1;
    assert!(!cl_is_background_demo(&cls));
    let mut cl = Client::default();
    cl.intermission = true;
    assert!(cl_is_intermission(&cl));
    cl.background = true;
    cls.demoplayback = false;
    assert!(cl_is_background_map(&cl, &cls));
    cls.demoplayback = true;
    assert!(!cl_is_background_map(&cl, &cls));
}

// -- lerp --------------------------------------------------------------------
#[test]
fn lerp_point_cases() {
    // equal mtimes -> 1.0, time snapped to mtime[0]
    let mut m = [5.0, 5.0]; let mut t = 1.0;
    assert_eq!(lerp_point(&mut m, &mut t, false), 1.0);
    assert_eq!(t, 5.0);
    // sv_active -> 1.0 regardless
    let mut m = [6.0, 5.0]; let mut t = 5.0;
    assert_eq!(lerp_point(&mut m, &mut t, true), 1.0);
    assert_eq!(t, 6.0);
    // dropped packet: f>0.1 clamped, mtime[1] pulled back to mtime[0]-0.1
    let mut m = [10.0, 0.0]; let mut t = 9.95;
    let f = lerp_point(&mut m, &mut t, false);
    assert!((m[1] - 9.9).abs() < 1e-9);
    assert!((f - 0.5).abs() < 1e-6);
    // frac<0 small (>-0.01) -> 0, time unchanged; frac<-0.01 -> time=mtime[1]
    let mut m = [1.1, 1.0]; let mut t = 0.9995;
    assert_eq!(lerp_point(&mut m, &mut t, false), 0.0);
    assert_eq!(t, 0.9995);
    let mut m = [1.1, 1.0]; let mut t = 0.98;
    assert_eq!(lerp_point(&mut m, &mut t, false), 0.0);
    assert_eq!(t, 1.0);
    // frac>1 small (<1.01) -> 1, time unchanged; frac>1.01 -> time=mtime[0]
    let mut m = [1.1, 1.0]; let mut t = 1.1005;
    assert_eq!(lerp_point(&mut m, &mut t, false), 1.0);
    assert_eq!(t, 1.1005);
    let mut m = [1.1, 1.0]; let mut t = 1.2;
    assert_eq!(lerp_point(&mut m, &mut t, false), 1.0);
    assert_eq!(t, 1.1);
}

// -- packet loss -------------------------------------------------------------
#[test]
fn packet_loss_recalc_gate_and_math() {
    let mut frames = [-1.0f64; 128];
    frames[0] = 1.0; frames[1] = 1.0;
    let mut recalc = 10.0;
    // too early: None, recalc untouched
    assert_eq!(compute_packet_loss(&frames, 5, 16, 9.0, &mut recalc), None);
    assert_eq!(recalc, 10.0);
    // at recalc time: window seq=5, backup=16 -> i in -10..=5 (16 slots)
    // slots (i & 15): -10&15=6,... only idx 0,1 received => 2 ok, 14 lost? compute:
    // masked indexes cycle 6..15,0..5: idx0,1 ok => lost=14/16=87.5
    let v = compute_packet_loss(&frames, 5, 16, 10.0, &mut recalc).unwrap();
    assert_eq!(recalc, 11.0);
    assert!((v - 87.5).abs() < 1e-6);
    // all received
    let frames2 = [1.0f64; 128];
    let mut r2 = 0.0;
    assert_eq!(compute_packet_loss(&frames2, 3, 16, 1.0, &mut r2), Some(0.0));
}

// -- frame lerp --------------------------------------------------------------
#[test]
fn frame_lerp_guard_and_index() {
    let mut cls = ClientStatic::default();
    cls.state = ConnState::Active;
    cls.netchan.outgoing_sequence = 33;
    let mut cl = Client::default();
    cl.frame_valid = true; cl.validsequence = 7; cl.lerp_frac = 0.25;
    assert!(apply_frame_lerp(&cls, &mut cl, 16));
    assert_eq!(cl.commands_frame_lerp[(33 - 1) & 15], 0.25);
    cl.frame_valid = false;
    assert!(!apply_frame_lerp(&cls, &mut cl, 16));
    cls.state = ConnState::Connected;
    cl.frame_valid = true;
    assert!(!apply_frame_lerp(&cls, &mut cl, 16));
    assert_eq!(frame_lerp_index(0, 128), 127);
}

// -- updaterate / drift / interp --------------------------------------------
#[test]
fn updaterate_clamp() {
    assert_eq!(clamp_updaterate(5.0), Some(10.0));
    assert_eq!(clamp_updaterate(200.0), Some(102.0));
    assert_eq!(clamp_updaterate(60.0), None);
    assert_eq!(clamp_updaterate(10.0), None);
    assert_eq!(clamp_updaterate(102.0), None);
}

#[test]
fn drift_moves_toward_target_bounded_by_frametime() {
    let mut d = DriftInterp::default(); // 0.1
    // frametime 1.0 -> maxmove 0.05/sec-frame; target 0.2: +0.05 -> 0.15
    assert_eq!(d.drift(0.2, 1.0), 100); // bound() caps at 100
    assert!((d.amount - 0.15).abs() < 1e-6);
    // small frametime: maxmove 0.0005
    let mut d2 = DriftInterp::default();
    d2.drift(0.01, 0.01);
    assert!((d2.amount - 0.0995).abs() < 1e-6);
    // equal target: no move, returns msec
    let mut d3 = DriftInterp { amount: 0.05 };
    assert_eq!(d3.drift(0.05, 1.0), 50);
}

#[test]
fn compute_interp_forcing() {
    // updaterate 60 -> interp_min = 1/60 = 0.016667; interp 0.001 forced up
    let mut d = DriftInterp::default();
    let p = compute_client_interp(60.0, 0.001, &mut d, 0.016);
    assert_eq!(p.forced_ex_interp, Some(1.0f32 / 60.0));
    // interp 0.5 > 0.2+0.001 forced down
    let mut d = DriftInterp::default();
    let p = compute_client_interp(60.0, 0.5, &mut d, 0.016);
    assert_eq!(p.forced_ex_interp, Some(0.2));
    // inside band: no forcing
    let mut d = DriftInterp::default();
    let p = compute_client_interp(60.0, 0.05, &mut d, 0.016);
    assert_eq!(p.forced_ex_interp, None);
    assert!(p.lerp_msec >= 0 && p.lerp_msec <= 100);
}

// -- create cmd fragments ----------------------------------------------------
#[test]
fn cmd_msec_and_dump() {
    assert_eq!(clamp_cmd_msec(0.016), 16);
    assert_eq!(clamp_cmd_msec(0.3), 100); // >250 -> 100
    assert_eq!(clamp_cmd_msec(0.25), 250);
    assert_eq!(clamp_cmd_msec(0.0), 1);
    assert_eq!(clamp_cmd_msec(-1.0), 1);
    let mut m = 0;
    for expect in [true, true, true, true, true, true, true, true, true, true, false, false] {
        assert_eq!(move_message_is_dumped(&mut m), expect);
    }
    assert!(create_cmd_active(ConnState::Active, false, false));
    assert!(!create_cmd_active(ConnState::Active, true, false));
    assert!(!create_cmd_active(ConnState::Active, false, true));
    assert!(!create_cmd_active(ConnState::Connected, false, false));
    assert_eq!(light_level(90, 60, 30), 60);
    assert_eq!(light_level(1, 2, 2), 1);
}

#[test]
fn write_usercmd_bounds() {
    assert!(write_usercmd_ranges_ok(-1, 0));
    assert!(write_usercmd_ranges_ok(127, 127));
    assert!(!write_usercmd_ranges_ok(128, 0));
    assert!(!write_usercmd_ranges_ok(-2, 0));
    assert!(!write_usercmd_ranges_ok(0, -1));
}

// -- write packet decision ---------------------------------------------------
fn base_inputs() -> WritePacketInputs {
    WritePacketInputs {
        demoplayback: false, state: ConnState::Active, cmdbackup_int: 10,
        maxclients: 32, is_local_address: false, host_limitlocal: false,
        realtime: 100.0, nextcmdtime: 50.0, can_packet: true,
        force_send_usercmd: false, outgoing_sequence: 20,
        incoming_acknowledged: 18, last_received: 99.0, update_backup: 128,
        nodelta: false, lastoutgoingcommand: 15, cmdrate_int: 30,
        cmdrate_value: 30.0,
    }
}

#[test]
fn write_packet_skip_states() {
    for st in [ConnState::Disconnected, ConnState::Connecting, ConnState::Cinematic] {
        let mut i = base_inputs(); i.state = st;
        assert_eq!(decide_write_packet(&i), WritePacketDecision::Skip);
    }
    let mut i = base_inputs(); i.demoplayback = true;
    assert_eq!(decide_write_packet(&i), WritePacketDecision::Skip);
}

#[test]
fn write_packet_send_math() {
    let i = base_inputs();
    match decide_write_packet(&i) {
        WritePacketDecision::Send { numbackup, newcmds, numcmds, nextcmdtime, lastoutgoingcommand, .. } => {
            assert_eq!(numbackup, 10);
            assert_eq!(newcmds, 5); // 20-15
            assert_eq!(numcmds, 15);
            assert!((nextcmdtime - (100.0 + 1.0 / 30.0)).abs() < 1e-5);
            assert_eq!(lastoutgoingcommand, 20);
        }
        other => panic!("expected Send, got {other:?}"),
    }
    // cmdbackup clamped to MAX_BACKUP_COMMANDS
    let mut i = base_inputs(); i.cmdbackup_int = 999;
    match decide_write_packet(&i) {
        WritePacketDecision::Send { numbackup, .. } => assert_eq!(numbackup, 16),
        o => panic!("{o:?}"),
    }
    // connected: numbackup=0 and newcmds=0
    let mut i = base_inputs(); i.state = ConnState::Connected;
    match decide_write_packet(&i) {
        WritePacketDecision::Send { numbackup, newcmds, .. } => {
            assert_eq!(numbackup, 0); assert_eq!(newcmds, 0);
        }
        o => panic!("{o:?}"),
    }
    // first packet: lastoutgoing==-1 -> newcmds=0
    let mut i = base_inputs(); i.lastoutgoingcommand = -1; i.outgoing_sequence = 42;
    match decide_write_packet(&i) {
        WritePacketDecision::Send { newcmds, .. } => assert_eq!(newcmds, 0),
        o => panic!("{o:?}"),
    }
    // newcmds clamped to MAX_TOTAL_CMDS
    let mut i = base_inputs(); i.outgoing_sequence = 1000; i.lastoutgoingcommand = 0;
    match decide_write_packet(&i) {
        WritePacketDecision::Send { newcmds, .. } => assert_eq!(newcmds, 16),
        o => panic!("{o:?}"),
    }
}

#[test]
fn write_packet_heldback_and_force_and_problem() {
    // multiplayer, realtime < nextcmdtime -> held back
    let mut i = base_inputs(); i.nextcmdtime = 200.0;
    match decide_write_packet(&i) {
        WritePacketDecision::HeldBack { .. } => {}
        o => panic!("expected HeldBack {o:?}"),
    }
    // singleplayer always sends
    let mut i = base_inputs(); i.nextcmdtime = 200.0; i.maxclients = 1;
    assert!(matches!(decide_write_packet(&i), WritePacketDecision::Send { .. }));
    // local address without limitlocal always sends
    let mut i = base_inputs(); i.nextcmdtime = 200.0; i.is_local_address = true;
    assert!(matches!(decide_write_packet(&i), WritePacketDecision::Send { .. }));
    // ...but limitlocal blocks it
    let mut i = base_inputs(); i.nextcmdtime = 200.0; i.is_local_address = true; i.host_limitlocal = true;
    assert!(matches!(decide_write_packet(&i), WritePacketDecision::HeldBack { .. }));
    // force_send overrides timing and is reported cleared
    let mut i = base_inputs(); i.nextcmdtime = 200.0; i.force_send_usercmd = true;
    match decide_write_packet(&i) {
        WritePacketDecision::Send { clear_force_send, .. } => assert!(clear_force_send),
        o => panic!("{o:?}"),
    }
    // connection problem: outgoing-ack >= mask(127) and stale > 15s
    let mut i = base_inputs();
    i.outgoing_sequence = 200; i.incoming_acknowledged = 0; i.last_received = 0.0;
    match decide_write_packet(&i) {
        WritePacketDecision::Send { connection_problem, invalidate_validsequence, .. } => {
            assert!(connection_problem); assert!(invalidate_validsequence);
        }
        o => panic!("{o:?}"),
    }
    // nodelta invalidates even without a problem
    let mut i = base_inputs(); i.nodelta = true;
    match decide_write_packet(&i) {
        WritePacketDecision::Send { connection_problem, invalidate_validsequence, .. } => {
            assert!(!connection_problem); assert!(invalidate_validsequence);
        }
        o => panic!("{o:?}"),
    }
    // cmdrate_int==0 -> nextcmdtime = realtime
    let mut i = base_inputs(); i.cmdrate_int = 0;
    match decide_write_packet(&i) {
        WritePacketDecision::Send { nextcmdtime, .. } => assert_eq!(nextcmdtime, 100.0),
        o => panic!("{o:?}"),
    }
}

#[test]
fn write_packet_cmd_numbers_order() {
    // outgoing=20, numcmds=3 -> i=2,1,0: (20-i)&15 = 18&15,19&15,20&15 = 2,3,4
    assert_eq!(write_packet_cmd_numbers(20, 3, 16), vec![2, 3, 4]);
}

// -- connect packet fragments ------------------------------------------------
#[test]
fn connect_extensions_and_devices() {
    assert_eq!(connect_extensions(0, 0, 0), 0);
    assert_eq!(connect_extensions(1, 0, 0), NET_EXT_HUFF);
    assert_eq!(connect_extensions(0, 1, 0), NET_EXT_SPLIT);
    assert_eq!(connect_extensions(1, 1, 1), NET_EXT_HUFF | NET_EXT_SPLIT); // no splithuff when huff on
    assert_eq!(connect_extensions(0, 1, 1), NET_EXT_SPLIT | NET_EXT_SPLITHUFF);
    assert_eq!(input_devices_bits(false, false, false, false), INPUT_DEVICE_MOUSE);
    assert_eq!(input_devices_bits(true, true, true, true), INPUT_DEVICE_TOUCH | INPUT_DEVICE_JOYSTICK);
    assert_eq!(input_devices_bits(false, true, true, false), INPUT_DEVICE_MOUSE | INPUT_DEVICE_TOUCH);
}

#[test]
fn resend_logic() {
    assert!(!resend_due(5.0, 0.0));
    assert!(resend_due(10.0, 0.0));
    assert!(resend_due(0.0, MAX_HEARTBEAT)); // immediate fire
    assert_eq!(classify_resend(0), ResendAction::BadAddress);
    assert_eq!(classify_resend(2), ResendAction::Blocked);
    assert_eq!(classify_resend(1), ResendAction::GetChallenge);
}

#[test]
fn maxpacket_flag_cases() {
    assert_eq!(maxpacket_userinfo_flag(1400, false), Some(true));
    assert_eq!(maxpacket_userinfo_flag(40000, true), Some(false));
    assert_eq!(maxpacket_userinfo_flag(99, true), Some(false));
    assert_eq!(maxpacket_userinfo_flag(50, false), None);
    assert_eq!(maxpacket_userinfo_flag(40000, false), None);
    assert!(connect_argc_ok(2));
    assert!(!connect_argc_ok(1));
}

// -- rcon --------------------------------------------------------------------
#[test]
fn rcon_builder() {
    assert!(build_rcon_message(None, &["x"], false).is_err());
    let m = build_rcon_message(Some("secret"), &["say", "hi there"], false).unwrap();
    assert_eq!(&m[..4], &[255, 255, 255, 255]);
    assert_eq!(String::from_utf8_lossy(&m[4..]), "rcon secret \"say\" \"hi there\" ");
    // empty password: first arg is password (C hack), rest are commands
    let m = build_rcon_message(Some(""), &["pw123", "status"], false).unwrap();
    assert_eq!(String::from_utf8_lossy(&m[4..]), "rcon pw123 \"status\" ");
    // escaping
    assert_eq!(com_escape_command("a\"b", false), "a\\\"b");
    assert_eq!(com_escape_command("a$b", true), "a$$b");
    assert_eq!(com_escape_command("a$b", false), "a$b");
    let m = build_rcon_message(Some("p"), &["say \"x\""], false).unwrap();
    assert_eq!(String::from_utf8_lossy(&m[4..]), "rcon p \"say \\\"x\\\"\" ");
}

// -- lost split / save config ------------------------------------------------
#[test]
fn lost_split_and_save_config() {
    let mut lost = 0;
    for _ in 0..7 {
        assert!(!warn_lost_split_packet(ConnState::Connected, false, &mut lost));
    }
    assert!(warn_lost_split_packet(ConnState::Connected, false, &mut lost));
    assert_eq!(lost, 8);
    // wrong state / local client: counter untouched
    let mut lost = 3;
    assert!(!warn_lost_split_packet(ConnState::Active, false, &mut lost));
    assert!(!warn_lost_split_packet(ConnState::Connected, true, &mut lost));
    assert_eq!(lost, 3);
    assert_eq!(try_save_config_action(ConnState::Disconnected), SaveConfigAction::WriteNow);
    assert_eq!(try_save_config_action(ConnState::Uninitialized), SaveConfigAction::WriteNow);
    assert_eq!(try_save_config_action(ConnState::Connecting), SaveConfigAction::Deferred);
}

// -- internet query / packet expansion ---------------------------------------
#[test]
fn internet_query_and_packet() {
    let q = build_internet_query("1", "valve", "1.0");
    assert!(q.starts_with(b"1\xFF0.0.0.0:0\0"));
    let s = String::from_utf8_lossy(&q[MS_SCAN_REQUEST.len()..]).to_string();
    assert_eq!(s, "\\nat\\1\\gamedir\\valve\\clver\\1.0");
    // expansion incl. \n escape and truncation guard
    assert_eq!(expand_packet_contents("a\\nb"), vec![0xFF, 0xFF, 0xFF, 0xFF, b'a', b'\n', b'b']);
    assert_eq!(expand_packet_contents("\\n"), vec![0xFF, 0xFF, 0xFF, 0xFF, b'\n']);
    // trailing backslash kept literal
    assert_eq!(expand_packet_contents("x\\"), vec![0xFF, 0xFF, 0xFF, 0xFF, b'x', b'\\']);
    let big = "a".repeat(5000);
    assert_eq!(expand_packet_contents(&big).len(), PACKET_SEND_MAX);
}

// -- netinfo matching ---------------------------------------------------------
#[test]
fn netinfo_matching() {
    let mut reqs = [
        NetRequestStub { context: 3, ty: 1, timeout: 100.0, timesend: 40.0, flags: 0, active: true },
        NetRequestStub { context: 3, ty: 1, timeout: 100.0, timesend: 40.0, flags: FNETAPI_MULTIPLE_RESPONSE, active: true },
    ];
    // first match wins, cleared (not multiple)
    match match_net_request(&mut reqs, 3, 1, 55.0) {
        NetInfoOutcome::Answered { ping, clear } => {
            assert_eq!(ping, 15.0); assert!(clear);
        }
        o => panic!("{o:?}"),
    }
    assert!(!reqs[0].active);
    // second slot is multiple-response: answered but kept
    match match_net_request(&mut reqs, 3, 1, 55.0) {
        NetInfoOutcome::Answered { clear, .. } => assert!(!clear),
        o => panic!("{o:?}"),
    }
    assert!(reqs[1].active);
    // expired: slot cleared, Expired outcome
    let mut reqs2 = [NetRequestStub { context: 1, ty: 2, timeout: 10.0, timesend: 0.0, flags: 0, active: true }];
    assert_eq!(match_net_request(&mut reqs2, 1, 2, 20.0), NetInfoOutcome::Expired);
    assert!(!reqs2[0].active);
    assert_eq!(match_net_request(&mut reqs2, 9, 9, 20.0), NetInfoOutcome::NotFound);
}

// -- precache counting --------------------------------------------------------
#[test]
fn precache_counts() {
    let names = ["world.bsp", "a.mdl", "b.mdl", "", "d.mdl"];
    assert_eq!(precache_count(&names), 2); // stops at first empty i+1
    assert_eq!(precache_step(25), 2);
    assert_eq!(precache_step(9), 0);
    assert!((precache_progress_step(5.0, 4) - 1.25).abs() < 1e-6);
    assert_eq!(precache_progress_step(5.0, 0), 0.0);
    assert_eq!(precache_count(&["only"]), 0);
}

// -- connecting server / connectionless --------------------------------------
#[test]
fn from_connecting_and_classify() {
    let srv = NetAddr { ty: NA_IP, ip: [10, 0, 0, 1], port: 27015 };
    assert!(is_from_connecting_server(srv, srv));
    let other = NetAddr { ty: NA_IP, ip: [10, 0, 0, 2], port: 27015 };
    assert!(!is_from_connecting_server(srv, other));
    let local = NetAddr::loopback();
    assert!(is_from_connecting_server(srv, local));
    assert_eq!(classify_connectionless("client_connect"), ConnectionlessKind::ClientConnect);
    assert_eq!(classify_connectionless("f"), ConnectionlessKind::ServerListF);
    assert_eq!(classify_connectionless("challenge"), ConnectionlessKind::Challenge);
    assert_eq!(classify_connectionless("somethingelse"), ConnectionlessKind::UserHandler);
    assert!(updatemsg_prefer_store("anything"));
    assert!(!updatemsg_prefer_store("nostore"));
}

#[test]
fn client_connect_plan_cases() {
    // plain huff
    let p = client_connect_plan(NET_EXT_HUFF, 40000, 0);
    assert!(p.compress && !p.split && !p.force_maxpacket_1400);
    assert_eq!(p.effective_maxpacket, 0);
    // split with default maxpacket 40000 -> forced 1400, maxout 0 -> 1400
    let p = client_connect_plan(NET_EXT_SPLIT, 40000, 0);
    assert!(p.split && p.force_maxpacket_1400);
    assert_eq!(p.cl_maxpacket_effective, 1400);
    assert_eq!(p.effective_maxpacket, 1400);
    // split, sane maxpacket, explicit maxoutpacket wins
    let p = client_connect_plan(NET_EXT_SPLIT | NET_EXT_SPLITHUFF, 1200, 900);
    assert!(!p.force_maxpacket_1400 && p.splitcompress);
    assert_eq!(p.effective_maxpacket, 900);
    // split, sane maxpacket, maxoutpacket <100 -> falls back to cl_maxpacket
    let p = client_connect_plan(NET_EXT_SPLIT, 1200, 50);
    assert_eq!(p.effective_maxpacket, 1200);
}

// -- incoming classification / timeout ---------------------------------------
#[test]
fn incoming_classification() {
    assert_eq!(classify_incoming(Some(-1), 20, ConnState::Disconnected, false, false), IncomingAction::Connectionless);
    assert_eq!(classify_incoming(Some(7), 20, ConnState::Connecting, false, true), IncomingAction::SkipTooEarly);
    assert_eq!(classify_incoming(Some(7), 5, ConnState::Active, false, true), IncomingAction::Runt);
    assert_eq!(classify_incoming(Some(7), 20, ConnState::Active, false, false), IncomingAction::SkipForeign);
    assert_eq!(classify_incoming(Some(7), 20, ConnState::Active, true, false), IncomingAction::Sequenced);
    assert_eq!(classify_incoming(Some(7), 20, ConnState::Active, false, true), IncomingAction::Sequenced);
    assert!(is_netsplit_packet(NETSPLIT_MAGIC));
    assert!(!is_netsplit_packet(-1));
    // connectionless needs >=4 bytes
    assert_eq!(classify_incoming(Some(-1), 3, ConnState::Active, false, true), IncomingAction::Runt);
}

#[test]
fn timeout_counter_semantics() {
    let mut c = 0;
    // local: untouched
    assert_eq!(check_timeout(ConnState::Active, false, true, 100.0, 0.0, 60.0, &mut c), TimeoutAction::None);
    assert_eq!(c, 0);
    // in-state, not timed out: untouched (does NOT reset)
    c = 3;
    assert_eq!(check_timeout(ConnState::Active, false, false, 100.0, 99.0, 60.0, &mut c), TimeoutAction::None);
    assert_eq!(c, 3);
    // timed out frames increment; disconnect on 6th (>5)
    let mut c = 0;
    for _ in 0..5 {
        assert_eq!(check_timeout(ConnState::Active, false, false, 100.0, 0.0, 60.0, &mut c), TimeoutAction::None);
    }
    assert_eq!(check_timeout(ConnState::Active, false, false, 100.0, 0.0, 60.0, &mut c), TimeoutAction::Disconnect);
    // disconnected state resets
    let mut c = 4;
    assert_eq!(check_timeout(ConnState::Disconnected, false, false, 100.0, 0.0, 60.0, &mut c), TimeoutAction::ResetCount);
    assert_eq!(c, 0);
    // demoplayback resets too
    let mut c = 4;
    assert_eq!(check_timeout(ConnState::Active, true, false, 100.0, 0.0, 60.0, &mut c), TimeoutAction::ResetCount);
}

#[test]
fn client_time_advance() {
    let mut cl = Client::default();
    cl.time = 10.0;
    advance_client_time(&mut cl, 0.5);
    assert_eq!(cl.oldtime, 10.0);
    assert_eq!(cl.time, 10.5);
}

// -- process file / precache / escape ----------------------------------------
#[test]
fn process_file_transitions() {
    let mut id = 0;
    assert_eq!(process_file_transition(&mut id, 3, ConnState::Connecting), ProcessFileAction::Advance);
    assert_eq!(id, 1);
    assert_eq!(process_file_transition(&mut id, 3, ConnState::Connecting), ProcessFileAction::Advance);
    assert_eq!(process_file_transition(&mut id, 3, ConnState::Connecting), ProcessFileAction::CompletedReset);
    assert_eq!(id, 0);
    // early-completed: ids untouched
    let mut id = 2;
    assert_eq!(process_file_transition(&mut id, 3, ConnState::Disconnected), ProcessFileAction::CompletedEarly);
    assert_eq!(id, 2);
}

#[test]
fn precache_and_escape() {
    assert_eq!(precache_sv_cheats(3, Some("1")), 1.0);
    assert_eq!(precache_sv_cheats(3, Some("0")), 0.0);
    assert_eq!(precache_sv_cheats(3, Some("7")), 1.0);
    assert_eq!(precache_sv_cheats(2, None), 0.0);
    assert_eq!(escape_action(KeyDest::Menu, false, ConnState::Active), EscapeAction::Nothing);
    assert_eq!(escape_action(KeyDest::Game, true, ConnState::Active), EscapeAction::Nothing);
    assert_eq!(escape_action(KeyDest::Game, false, ConnState::Cinematic), EscapeAction::NextMovie);
    assert_eq!(escape_action(KeyDest::Game, false, ConnState::Active), EscapeAction::OpenMenu);
}

// -- reconnect / disconnect ---------------------------------------------------
#[test]
fn reconnect_plans() {
    assert_eq!(reconnect_action(ConnState::Disconnected, true, 10.0), ReconnectAction::Nothing);
    assert_eq!(reconnect_action(ConnState::Connected, true, 10.0), ReconnectAction::ConnectedBranch);
    assert_eq!(reconnect_action(ConnState::Active, true, 10.0), ReconnectAction::DisconnectThenReconnect { connect_time: 8.5 });
    assert_eq!(reconnect_action(ConnState::Connecting, true, 10.0), ReconnectAction::ConnectingImmediate);
    assert_eq!(reconnect_action(ConnState::Active, false, 10.0), ReconnectAction::Nothing);

    let mut cls = ClientStatic::default();
    cls.state = ConnState::Connected;
    cls.demonum = 3; cls.movienum = 4; cls.lastoutgoingcommand = 9;
    let mut cl = Client::default();
    cl.validsequence = 5; cl.delta_sequence = 2; cl.last_command_ack = 8;
    apply_reconnect_connected(&mut cls, &mut cl, 42.0);
    assert_eq!(cls.state, ConnState::Connected);
    assert_eq!(cls.demonum, -1);
    assert_eq!(cls.lastoutgoingcommand, -1);
    assert_eq!(cls.nextcmdtime, 42.0);
    assert_eq!(cl.validsequence, 0);
    assert_eq!(cl.delta_sequence, -1);
    assert_eq!(cl.last_command_ack, -1);
}

#[test]
fn disconnect_and_clear_defaults() {
    let mut cls = ClientStatic::default();
    cls.state = ConnState::Active;
    cls.connect_time = 5.0;
    cls.servername = "srv".into();
    let mut cl = Client::default();
    assert!(apply_disconnect(&mut cls, &mut cl));
    assert_eq!(cls.state, ConnState::Disconnected);
    assert_eq!(cls.connect_time, 0.0);
    assert_eq!(cls.serveradr, NetAddr::default());
    assert!(!apply_disconnect(&mut cls, &mut cl)); // already disconnected

    let mut cl = Client::default();
    cl.maxclients = 32; cl.scr_fov = 70; cl.time = 9.0;
    cl.apply_clear_state_defaults();
    assert_eq!(cl.maxclients, 1);
    assert_eq!(cl.scr_fov, 90);
    assert_eq!(cl.time, 0.0);
    assert!(!should_client_begin(false, true));
    assert!(!should_client_begin(true, false));
    assert!(should_client_begin(true, true));
}

// -- atoi ---------------------------------------------------------------------
#[test]
fn atoi_c_cases() {
    assert_eq!(atoi_c("42"), 42);
    assert_eq!(atoi_c("  -17abc"), -17);
    assert_eq!(atoi_c("+9"), 9);
    assert_eq!(atoi_c("abc"), 0);
    assert_eq!(atoi_c(""), 0);
    assert_eq!(atoi_c("0x10"), 0);
}

// -- trait orchestration with recording mock ----------------------------------
#[derive(Default)]
struct Mock {
    cvars: Vec<String>,
    cmds: Vec<String>,
    msgs: Vec<String>,
    calls: Vec<&'static str>,
    now: f64,
}
impl ClientHost for Mock {
    fn realtime(&self) -> f64 { self.now }
    fn frametime(&self) -> f64 { 0.016 }
    fn sv_active(&self) -> bool { false }
    fn is_dedicated(&self) -> bool { false }
    fn is_local_client(&self) -> bool { false }
    fn register_cvar(&mut self, s: &CvarSpec) { self.cvars.push(s.name.to_string()); }
    fn register_command(&mut self, s: &CommandSpec) { self.cmds.push(s.name.to_string()); }
    fn msg(&mut self, s: &str) { self.msgs.push(s.to_string()); }
    fn set_cvar_float(&mut self, name: &str, v: f32) { self.msgs.push(format!("{name}={v}")); }
    fn stop_demo(&mut self) { self.calls.push("stop"); }
    fn send_disconnect_message(&mut self) { self.calls.push("disconnect-msg"); }
    fn sys_quit(&mut self) { self.calls.push("quit"); }
    fn clear_state_engine(&mut self) { self.calls.push("clear-state"); }
    fn change_game_engine(&mut self, _: &str, _: bool) -> bool { self.calls.push("change-game"); true }
    fn clear_edicts(&mut self) { self.calls.push("clear-edicts"); }
    fn cbuf_add_text(&mut self, s: &str) { self.msgs.push(s.to_string()); }
    fn ui_set_active_menu(&mut self, _: bool) { self.calls.push("menu"); }
    fn write_config_now(&mut self) { self.calls.push("writeconfig"); }
    fn create_cmd_engine(&mut self) { self.calls.push("create-cmd"); }
    fn write_packet_bytes(&mut self) { self.calls.push("write-packet"); }
    fn prep_sound_engine(&mut self) { self.calls.push("prep-sound"); }
    fn prep_video_engine(&mut self) { self.calls.push("prep-video"); }
}

#[test]
fn init_local_registers_tables() {
    let mut m = Mock::default();
    let mut cls = ClientStatic::default();
    init_local(&mut m, &mut cls);
    assert_eq!(cls.state, ConnState::Disconnected);
    assert_eq!(m.cvars.len(), CLIENT_CVARS.len());
    assert_eq!(m.cmds.len(), CLIENT_COMMANDS.len());
    assert_eq!(m.cvars[0], "cl_predict");
    assert_eq!(m.cmds[0], "noclip");
}

#[test]
fn quit_and_try_save_orchestration() {
    let mut m = Mock::default();
    cl_quit_f(&mut m);
    assert_eq!(m.calls, vec!["stop", "disconnect-msg", "quit"]);

    let mut cls = ClientStatic::default();
    cls.state = ConnState::Disconnected;
    cl_try_save_config_f(&mut m, &mut cls);
    assert_eq!(*m.calls.last().unwrap(), "writeconfig");
    cls.state = ConnState::Active;
    cl_try_save_config_f(&mut m, &mut cls);
    assert!(cls.need_save_config);
}

#[test]
fn disconnect_and_drop_orchestration() {
    let mut m = Mock::default();
    let mut cls = ClientStatic::default();
    cls.state = ConnState::Active;
    let mut cl = Client::default();
    cl.maxclients = 8;
    assert!(cl_disconnect(&mut m, &mut cls, &mut cl, "valve", false));
    assert_eq!(cls.state, ConnState::Disconnected);
    assert_eq!(cl.maxclients, 1);
    assert!(m.calls.contains(&"menu"));
    // second disconnect is a no-op in C
    let before = m.calls.len();
    assert!(!cl_disconnect(&mut m, &mut cls, &mut cl, "valve", false));
    assert_eq!(m.calls.len(), before);
    // developer > 2 skips the menu
    let mut m2 = Mock::default();
    let mut cls2 = ClientStatic::default();
    cls2.state = ConnState::Active;
    let mut cl2 = Client::default();
    assert!(cl_disconnect(&mut m2, &mut cls2, &mut cl2, "valve", true));
    assert!(!m2.calls.contains(&"menu"));
}

#[test]
fn userinfo_and_escape_orchestration() {
    let mut m = Mock::default();
    cl_userinfo_f(&mut m, "\\name\\bob");
    assert!(m.msgs.iter().any(|s| s.contains("Total 9 symbols")));
    let mut cls = ClientStatic::default();
    cls.key_dest = KeyDest::Game;
    cls.state = ConnState::Active;
    cl_escape_f(&mut m, &cls, false);
    assert!(m.calls.contains(&"menu"));
    cls.key_dest = KeyDest::Menu;
    let before = m.calls.len();
    cl_escape_f(&mut m, &cls, false);
    assert_eq!(m.calls.len(), before);
}
