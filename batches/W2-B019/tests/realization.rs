//! REALIZATION (W2-B019): нейтральные дефолты трейта + реальные тела
//! connect/state-обёрток поверх recording-мока Rec.
use w2_b019::*;

#[derive(Default)]
struct Rec {
    calls: Vec<String>,
    msgs: Vec<String>,
    oob: Vec<(NetAddr, String)>,
    packets: Vec<(NetAddr, Vec<u8>)>,
    rcon_payloads: Vec<Vec<u8>>,
    stringcmds: Vec<String>,
    cvar_float_sets: Vec<(String, f32)>,
    set_userinfo: Vec<(&'static str, bool)>,
    userinfo_flags: Vec<(&'static str, bool)>,
    readonly: Vec<(&'static str, bool)>,
    modified_sets: Vec<bool>,
    masters_data: Vec<u8>,
    cvar_ints: Vec<(&'static str, i32)>,
    cvar_floats: Vec<(&'static str, f32)>,
    cvar_strings: Vec<(&'static str, &'static str)>,
    addrs: Vec<(&'static str, NetAddr)>,
    nb: Vec<(&'static str, i32, NetAddr)>,
    now: f64,
    sv: bool,
    dedicated: bool,
    server_running_flag: bool,
    masters_ok: bool,
    spawn: i32,
}
impl Rec {
    fn mark(&mut self, s: &str) { self.calls.push(s.to_string()); }
    fn idx(&self, s: &str) -> usize { self.calls.iter().position(|c| c == s).unwrap_or(usize::MAX) }
}
impl ClientHost for Rec {
    fn realtime(&self) -> f64 { self.now }
    fn frametime(&self) -> f64 { 0.016 }
    fn sv_active(&self) -> bool { self.sv }
    fn is_dedicated(&self) -> bool { self.dedicated }
    fn cvar_int(&self, n: &str) -> i32 { self.cvar_ints.iter().find(|(k, _)| *k == n).map(|(_, v)| *v).unwrap_or(0) }
    fn cvar_float(&self, n: &str) -> f32 { self.cvar_floats.iter().find(|(k, _)| *k == n).map(|(_, v)| *v).unwrap_or(0.0) }
    fn cvar_string(&self, n: &str) -> String {
        self.cvar_strings.iter().find(|(k, _)| *k == n).map(|(_, v)| v.to_string()).unwrap_or_default()
    }
    fn cvar_has_userinfo(&self, n: &str) -> bool {
        self.userinfo_flags.iter().find(|(k, _)| *k == n).map(|(_, v)| *v).unwrap_or(false)
    }
    fn set_cvar_userinfo(&mut self, n: &str, on: bool) {
        self.set_userinfo.push((Box::leak(n.to_string().into_boxed_str()) as &'static str, on));
    }
    fn set_cvar_read_only(&mut self, n: &str, _v: &str, ro: bool) {
        self.readonly.push((Box::leak(n.to_string().into_boxed_str()) as &'static str, ro));
    }
    fn set_userinfo_modified(&mut self, v: bool) { self.modified_sets.push(v); }
    fn userinfo_string(&self) -> String { "uinfo".to_string() }
    fn game_folder(&self) -> String { "valve".to_string() }
    fn app_version(&self) -> String { "1.0".to_string() }
    fn build_num(&self) -> i32 { 42 }
    fn build_os(&self) -> String { "linux".to_string() }
    fn build_arch(&self) -> String { "x86_64".to_string() }
    fn id_md5(&self) -> String { "deadbeef".to_string() }
    fn precache_spawn_count(&self) -> i32 { self.spawn }
    fn msg(&mut self, s: &str) { self.msgs.push(s.to_string()); }
    fn set_cvar_float(&mut self, n: &str, v: f32) { self.cvar_float_sets.push((n.to_string(), v)); }
    fn parse_address(&self, s: &str) -> Option<NetAddr> {
        self.addrs.iter().find(|(k, _)| *k == s).map(|(_, a)| *a)
    }
    fn parse_address_nb(&self, s: &str) -> (i32, NetAddr) {
        self.nb.iter().find(|(k, ..)| *k == s).map(|(_, c, a)| (*c, *a)).unwrap_or((0, NetAddr::default()))
    }
    fn net_config(&mut self, remote: bool, nat: bool) { self.mark(&format!("net_config:{remote}:{nat}")); }
    fn send_out_of_band(&mut self, adr: NetAddr, text: &str) {
        self.oob.push((adr, text.to_string()));
        self.mark("oob");
    }
    fn send_packet_bytes(&mut self, adr: NetAddr, data: &[u8]) {
        self.packets.push((adr, data.to_vec()));
        self.mark("send_packet");
    }
    fn send_rcon_payload(&mut self, payload: &[u8]) {
        self.rcon_payloads.push(payload.to_vec());
        self.mark("rcon_payload");
    }
    fn send_to_masters(&mut self, data: &[u8]) -> bool {
        self.masters_data = data.to_vec();
        self.mark("masters");
        self.masters_ok
    }
    fn server_running(&self) -> bool { self.server_running_flag }
    fn shutdown_local_server(&mut self) { self.mark("sv_shutdown"); }
    fn disconnect_engine(&mut self) { self.mark("disconnect"); }
    fn http_clear(&mut self) { self.mark("http_clear"); }
    fn stop_all_sounds(&mut self) { self.mark("stop_sounds"); }
    fn clear_netchan_engine(&mut self) { self.mark("clear_netchan"); }
    fn write_stringcmd_engine(&mut self, s: &str) {
        self.stringcmds.push(s.to_string());
        self.mark(&format!("stringcmd:{s}"));
    }
    fn startup_demo_header(&mut self) { self.mark("startup_demo_header"); }
    fn next_movie(&mut self) { self.mark("next_movie"); }
    fn predict_movement(&mut self) { self.mark("predict"); }
    fn set_cheat_state_engine(&mut self, on: bool) { self.mark(&format!("set_cheat:{on}")); }
    fn third_person_engine(&mut self) { self.mark("third_person"); }
    fn create_cmd_engine(&mut self) { self.mark("create_cmd"); }
    fn write_packet_bytes(&mut self) { self.mark("write_packet"); }
    fn read_net_message_engine(&mut self) { self.mark("read_net"); }
    fn clear_edicts(&mut self) { self.mark("clear_edicts"); }
    fn ui_set_active_menu(&mut self, _on: bool) { self.mark("menu"); }
    fn prep_sound_engine(&mut self) { self.mark("prep_sound"); }
    fn prep_video_engine(&mut self) { self.mark("prep_video"); }
    fn init_engine(&mut self) { self.mark("init_engine"); }
    fn shutdown_engine(&mut self) { self.mark("shutdown_engine"); }
    fn write_gl_video_config_engine(&mut self) { self.mark("write_gl_video"); }
    fn menu_frame_engine(&mut self, _: f64, _: f64, _: bool, _: bool) { self.mark("menu_frame"); }
    fn vgui_run_frame(&mut self) { self.mark("vgui"); }
    fn game_frame_engine(&mut self, _f: f64) { self.mark("game_frame"); }
    fn vid_check_changes(&mut self) { self.mark("vid"); }
    fn update_screen_engine(&mut self) { self.mark("update_screen"); }
    fn render_audio_engine(&mut self) { self.mark("render_audio"); }
    fn decay_lights_engine(&mut self) { self.mark("decay_lights"); }
    fn run_cinematic_engine(&mut self) { self.mark("run_cinematic"); }
    fn run_console_engine(&mut self) { self.mark("run_console"); }
}

fn ip(a: u8, b: u8, c: u8, d: u8, port: u16) -> NetAddr {
    NetAddr { ty: NA_IP, ip: [a, b, c, d], port }
}

struct Empty;
impl ClientHost for Empty {}

#[test]
fn neutral_defaults_do_not_panic_any_entrypoint() {
    let mut e = Empty;
    // trait defaults themselves
    assert_eq!(e.realtime(), 0.0);
    assert_eq!(e.frametime(), 0.0);
    assert!(!e.sv_active() && !e.is_dedicated() && !e.is_local_client());
    assert_eq!(e.cvar_int("x"), 0);
    assert_eq!(e.parse_address("x"), None);
    assert_eq!(e.parse_address_nb("x"), (0, NetAddr::default()));
    assert!(!e.send_to_masters(b"x"));
    assert!(!e.change_game_engine("valve", true));
    cl_send_connect_packet(&mut e);
    cl_rcon_f(&mut e, &[255, 255, 255, 255, b'x']);
    cl_local_servers_f(&mut e);
    cl_query_server_f(&mut e, &["queryserver"]);
    cl_query_server_f(&mut e, &["q", "bad"]);
    cl_packet_f(&mut e, &["packet"]);
    cl_packet_f(&mut e, &["packet", "bad", "hi"]);
    cl_read_packets(&mut e);
    cl_read_net_message(&mut e);
    cl_connectionless_packet(&mut e, "ping");

    let mut cls = ClientStatic::default();
    cls.state = ConnState::Connecting;
    cls.connect_time = -99999.0;
    cls.servername = "x".into();
    cl_check_for_resend(&mut e, &mut cls); // nb default = bad address
    assert_eq!(cls.state, ConnState::Disconnected);
    assert_eq!(cls.serveradr, NetAddr::default());

    let mut cl = Client::default();
    cl_connect_f(&mut e, &mut cls, &mut cl, &["connect", "srv:27015"]);
    assert_eq!(cls.state, ConnState::Connecting);
    assert_eq!(cls.servername, "srv:27015");
    assert_eq!(cls.connect_time, MAX_HEARTBEAT);

    cl_rcon_f_state(&mut e, &cls, None, "", &["status"], false);
    cl_rcon_f_state(&mut e, &cls, Some("pw"), "", &["status"], false);

    cls.state = ConnState::Connected;
    cls.demonum = 3;
    cl_reconnect_f(&mut e, &mut cls, &mut cl);
    assert_eq!(cls.demonum, -1);
    assert_eq!(cl.validsequence, 0);

    cl_precache_f(&mut e, &mut cl, 3, Some("1"));
    assert!(cl.audio_prepped && cl.video_prepped);

    cls.state = ConnState::Cinematic;
    cls.key_dest = KeyDest::Game;
    cl_escape_f(&mut e, &cls, false);

    let mut modified = true;
    host_client_begin(&mut e, &mut cls, &mut modified); // not initialized -> guard
    assert!(modified);

    cl.time = 1.0;
    cls.framecount = 0;
    host_client_frame(&mut e, &mut cls, &mut cl);
    assert_eq!(cls.framecount, 1);

    cls.initialized = true;
    cl_shutdown(&mut e, &mut cls, false);
    assert!(!cls.initialized);
}

#[test]
fn connect_packet_nonloopback_real() {
    let mut r = Rec {
        addrs: vec![("srv", ip(1, 2, 3, 4, 0))],
        cvar_ints: vec![
            ("net_qport", 1234), ("cl_enable_compress", 1), ("cl_enable_split", 1),
            ("cl_enable_splitcompress", 1), ("m_ignore", 0), ("touch_enable", 1),
            ("joy_enable", 1), ("joy_found", 0),
        ],
        ..Default::default()
    };
    let mut cls = ClientStatic::default();
    cls.servername = "srv".into();
    cls.challenge = 777;
    cls.connect_time = 5.0;
    cl_send_connect_packet_state(&mut r, &mut cls);
    assert_eq!(r.oob.len(), 1);
    let (adr, text) = &r.oob[0];
    assert_eq!(adr.port, PORT_SERVER);
    assert_eq!(adr.ip, [1, 2, 3, 4]);
    // huff|split = 3 (no splithuff when huff on); devices mouse|touch = 3
    assert_eq!(text, "connect 48 1234 777 \"uinfo\" 3 \\d\\3\\v\\1.0\\b\\42\\o\\linux\\a\\x86_64\\i\\deadbeef\n");
    assert_eq!(r.readonly, vec![("touch_enable", true), ("m_ignore", true), ("joy_enable", true)]);
    assert_eq!(r.modified_sets, vec![false]);
}

#[test]
fn connect_packet_loopback_unlocks_and_bad_clears_time() {
    let mut r = Rec {
        addrs: vec![("loopback", NetAddr::loopback())],
        cvar_ints: vec![("net_qport", 9)],
        ..Default::default()
    };
    let mut cls = ClientStatic::default();
    cls.servername = "loopback".into();
    cl_send_connect_packet_state(&mut r, &mut cls);
    assert_eq!(r.oob[0].1, "connect 48 9 0 \"uinfo\" 0 \n");
    assert!(r.readonly.iter().all(|(_, ro)| !*ro) && r.readonly.len() == 3);

    let mut r2 = Rec::default();
    let mut cls2 = ClientStatic::default();
    cls2.servername = "nope".into();
    cls2.connect_time = 12.0;
    cl_send_connect_packet_state(&mut r2, &mut cls2);
    assert_eq!(cls2.connect_time, 0.0);
    assert!(r2.oob.is_empty());
    assert!(r2.msgs.iter().any(|m| m.contains("bad server address")));
}

#[test]
fn check_for_resend_paths() {
    // getchallenge ok
    let mut r = Rec {
        now: 100.0,
        nb: vec![("srv", 1, ip(1, 2, 3, 4, 0))],
        ..Default::default()
    };
    let mut cls = ClientStatic::default();
    cls.state = ConnState::Connecting;
    cls.servername = "srv".into();
    cl_check_for_resend(&mut r, &mut cls);
    assert_eq!(cls.connect_time, 100.0);
    assert_eq!(cls.serveradr.port, PORT_SERVER);
    assert_eq!(cls.servername, "1.2.3.4:27015");
    assert_eq!(r.oob, vec![(ip(1, 2, 3, 4, PORT_SERVER), "getchallenge\n".to_string())]);
    assert!(r.msgs.iter().any(|m| m == "Connecting to 1.2.3.4:27015...\n"));

    // blocked -> MAX_HEARTBEAT, no send
    let mut r = Rec { now: 100.0, nb: vec![("srv", 2, ip(1, 2, 3, 4, 1))], ..Default::default() };
    let mut cls = ClientStatic::default();
    cls.state = ConnState::Connecting;
    cls.servername = "srv".into();
    cl_check_for_resend(&mut r, &mut cls);
    assert_eq!(cls.connect_time, MAX_HEARTBEAT);
    assert!(r.oob.is_empty());

    // bad -> disconnected + cleared adr
    let mut r = Rec { now: 100.0, nb: vec![("srv", 0, ip(1, 2, 3, 4, 1))], ..Default::default() };
    let mut cls = ClientStatic::default();
    cls.state = ConnState::Connecting;
    cls.servername = "srv".into();
    cls.serveradr = ip(9, 9, 9, 9, 1);
    cl_check_for_resend(&mut r, &mut cls);
    assert_eq!(cls.state, ConnState::Disconnected);
    assert_eq!(cls.serveradr, NetAddr::default());

    // not due -> untouched
    let mut r = Rec { now: 100.0, ..Default::default() };
    let mut cls = ClientStatic::default();
    cls.state = ConnState::Connecting;
    cls.connect_time = 99.0;
    cls.servername = "srv".into();
    cl_check_for_resend(&mut r, &mut cls);
    assert_eq!(cls.connect_time, 99.0);
    assert!(r.oob.is_empty());
}

#[test]
fn check_for_resend_loopback_and_internet() {
    let mut r = Rec {
        now: 7.0,
        sv: true,
        addrs: vec![("loopback", NetAddr::loopback())],
        ..Default::default()
    };
    let mut cls = ClientStatic::default();
    cls.state = ConnState::Disconnected;
    cl_check_for_resend(&mut r, &mut cls);
    assert_eq!(cls.state, ConnState::Connecting);
    assert_eq!(cls.servername, "loopback");
    assert_eq!(cls.connect_time, 7.0);
    assert!(r.oob[0].1.starts_with("connect 48 "));

    let mut r = Rec {
        masters_ok: true,
        cvar_strings: vec![("cl_nat", "1")],
        ..Default::default()
    };
    let mut cls = ClientStatic::default();
    cls.internetservers_wait = true;
    cl_check_for_resend(&mut r, &mut cls);
    assert!(cls.internetservers_wait && cls.internetservers_pending);
    assert!(r.masters_data.starts_with(MS_SCAN_REQUEST));
    let s = String::from_utf8_lossy(&r.masters_data).to_string();
    assert!(s.contains("\\nat\\1\\gamedir\\valve\\clver\\1.0"), "{s}");
    assert!(r.calls.iter().any(|c| c == "net_config:true:true"));
}

#[test]
fn connect_f_real() {
    let mut r = Rec {
        server_running_flag: true,
        cvar_ints: vec![("cl_maxpacket", 1400), ("cl_maxpayload", 0), ("cl_nat", 0)],
        userinfo_flags: vec![("cl_maxpayload", true)],
        ..Default::default()
    };
    let mut cls = ClientStatic::default();
    let mut cl = Client::default();
    cl_connect_f(&mut r, &mut cls, &mut cl, &["connect", "example.com:27015"]);
    assert_eq!(r.set_userinfo, vec![("cl_maxpacket", true), ("cl_maxpayload", false)]);
    assert_eq!(r.modified_sets, vec![true, true]);
    assert!(r.calls.iter().any(|c| c == "sv_shutdown"));
    assert!(r.calls.iter().any(|c| c == "net_config:true:true"));
    assert!(r.calls.iter().any(|c| c == "disconnect"));
    assert!(r.calls.iter().any(|c| c == "http_clear"));
    assert!(r.msgs.iter().any(|m| m == "server example.com:27015\n"));
    assert_eq!(cls.state, ConnState::Connecting);
    assert_eq!(cls.servername, "example.com:27015");
    assert_eq!(cls.connect_time, MAX_HEARTBEAT);

    let mut r2 = Rec::default();
    let mut cls2 = ClientStatic::default();
    cl_connect_f(&mut r2, &mut cls2, &mut cl, &["connect"]);
    assert!(r2.msgs.iter().any(|m| m.contains("Usage: connect")));
    assert_eq!(cls2.state, ConnState::Uninitialized);
}

#[test]
fn rcon_state_real() {
    // connected: destination is netchan.remote_address
    let mut r = Rec::default();
    let mut cls = ClientStatic::default();
    cls.state = ConnState::Active;
    cls.netchan.remote_address = ip(5, 6, 7, 8, 27015);
    cl_rcon_f_state(&mut r, &cls, Some("pw"), "", &["status"], false);
    assert_eq!(r.packets.len(), 1);
    assert_eq!(r.packets[0].0, ip(5, 6, 7, 8, 27015));
    assert_eq!(String::from_utf8_lossy(&r.packets[0].1[4..]), "rcon pw \"status\" ");

    // disconnected + empty rcon_address -> message, no send
    let mut r = Rec::default();
    let cls = ClientStatic::default();
    cl_rcon_f_state(&mut r, &cls, Some("pw"), "", &["status"], false);
    assert!(r.packets.is_empty());
    assert!(r.msgs.iter().any(|m| m.contains("You must either be connected")));

    // disconnected + rcon_address parsed, port defaulted; empty-pw hack args
    let mut r = Rec { addrs: vec![("adm", ip(9, 9, 9, 9, 0))], ..Default::default() };
    cl_rcon_f_state(&mut r, &cls, Some(""), "adm", &["pw2", "status"], false);
    assert_eq!(r.packets[0].0.port, PORT_SERVER);
    assert_eq!(String::from_utf8_lossy(&r.packets[0].1[4..]), "rcon pw2 \"status\" ");

    // no password cvar -> message
    let mut r = Rec::default();
    cl_rcon_f_state(&mut r, &cls, None, "adm", &["status"], false);
    assert!(r.msgs.iter().any(|m| m.contains("You must set 'rcon_password'")));
    assert!(r.packets.is_empty());
}

#[test]
fn local_query_packet_real() {
    let mut r = Rec { addrs: vec![("srv", ip(1, 1, 1, 1, 1234)), ("dst", ip(2, 2, 2, 2, 0))], ..Default::default() };
    cl_local_servers_f(&mut r);
    assert_eq!(r.oob[0].0.ty, NA_BROADCAST);
    assert_eq!(r.oob[0].0.port, PORT_SERVER);
    assert_eq!(r.oob[0].1, "info 48");

    cl_query_server_f(&mut r, &["queryserver", "srv"]);
    assert_eq!(r.oob.last().unwrap().1, "info 48");
    let n = r.oob.len();
    cl_query_server_f(&mut r, &["queryserver", "nope"]);
    assert_eq!(r.oob.len(), n);
    assert!(r.msgs.iter().any(|m| m == "Bad address\n"));

    cl_packet_f(&mut r, &["packet", "dst", "a\\nb"]);
    let (adr, data) = r.packets.last().unwrap();
    assert_eq!(adr.port, PORT_SERVER);
    assert_eq!(data, &vec![0xFF, 0xFF, 0xFF, 0xFF, b'a', b'\n', b'b']);

    cl_packet_f(&mut r, &["packet", "nope", "x"]);
    assert_eq!(r.msgs.iter().filter(|m| *m == "Bad address\n").count(), 2);
}

#[test]
fn reconnect_connected_side_effects_order_and_branches() {
    let mut r = Rec { now: 42.0, ..Default::default() };
    let mut cls = ClientStatic::default();
    cls.state = ConnState::Connected;
    cls.demonum = 3; cls.movienum = 4; cls.lastoutgoingcommand = 9;
    let mut cl = Client::default();
    cl.validsequence = 5; cl.delta_sequence = 2; cl.last_command_ack = 8;
    cl_reconnect_f(&mut r, &mut cls, &mut cl);
    assert!(r.idx("stop_sounds") < r.idx("clear_netchan"));
    assert!(r.idx("clear_netchan") < r.idx("stringcmd:new"));
    assert!(r.idx("stringcmd:new") < r.idx("startup_demo_header"));
    assert_eq!(r.stringcmds, vec!["new"]);
    assert_eq!(cls.demonum, -1);
    assert_eq!(cls.lastoutgoingcommand, -1);
    assert_eq!(cls.nextcmdtime, 42.0);
    assert_eq!(cl.validsequence, 0);
    assert_eq!(cl.delta_sequence, -1);
    assert_eq!(cl.last_command_ack, -1);

    // active -> disconnect seam + re-armed connect_time
    let mut r = Rec { now: 10.0, ..Default::default() };
    let mut cls = ClientStatic::default();
    cls.state = ConnState::Active;
    cls.servername = "srv".into();
    cl_reconnect_f(&mut r, &mut cls, &mut cl);
    assert!(r.calls.iter().any(|c| c == "disconnect"));
    assert!(r.calls.iter().any(|c| c == "stop_sounds"));
    assert_eq!(cls.state, ConnState::Connecting);
    assert_eq!(cls.connect_time, 8.5);
    assert!(r.msgs.iter().any(|m| m == "reconnecting...\n"));

    // disconnected -> nothing at all (C returns before S_StopAllSounds)
    let mut r = Rec::default();
    let mut cls = ClientStatic::default();
    cls.state = ConnState::Disconnected;
    cl_reconnect_f(&mut r, &mut cls, &mut cl);
    assert!(r.calls.is_empty());
}

#[test]
fn precache_and_escape_real() {
    let mut r = Rec { spawn: 5, ..Default::default() };
    let mut cl = Client::default();
    cl_precache_f(&mut r, &mut cl, 3, Some("1"));
    assert!(cl.audio_prepped && cl.video_prepped && cl.force_refdef);
    assert_eq!(r.cvar_float_sets, vec![("sv_cheats".to_string(), 1.0)]);
    assert!(r.calls.iter().any(|c| c == "set_cheat:false"));
    assert_eq!(r.stringcmds, vec!["begin 5\n"]);

    let mut r = Rec { spawn: 5, ..Default::default() };
    let mut cl = Client::default();
    cl_precache_f(&mut r, &mut cl, 2, None);
    assert_eq!(r.cvar_float_sets, vec![("sv_cheats".to_string(), 0.0)]);

    let mut r = Rec::default();
    let mut cls = ClientStatic::default();
    cls.state = ConnState::Cinematic;
    cls.key_dest = KeyDest::Game;
    cl_escape_f(&mut r, &cls, false);
    assert!(r.calls.iter().any(|c| c == "next_movie"));
    assert!(!r.calls.iter().any(|c| c == "menu"));
}

#[test]
fn read_packets_state_lerp_and_timeout_disconnect() {
    let mut r = Rec { now: 100.0, cvar_floats: vec![("cl_timeout", 60.0)], ..Default::default() };
    let mut cls = ClientStatic::default();
    cls.state = ConnState::Active;
    cls.netchan.remote_address = ip(3, 3, 3, 3, 27015);
    cls.netchan.last_received = 0.0;
    let mut cl = Client::default();
    cl.mtime = [1.1, 1.0];
    cl.time = 1.05;
    cl.timeoutcount = 5;
    cl_read_packets_state(&mut r, &cls, &mut cl, 16);
    assert!((cl.lerp_frac - 0.5).abs() < 1e-6);
    assert!((cl.lerp_back - 0.5).abs() < 1e-6);
    assert_eq!(cl.timeoutcount, 6);
    assert!(r.msgs.iter().any(|m| m.contains("timed out")));
    assert!(r.calls.iter().any(|c| c == "disconnect"));
    assert!(r.calls.iter().any(|c| c == "clear_edicts"));

    // local address: timeoutcount untouched, no disconnect
    let mut r = Rec { now: 100.0, cvar_floats: vec![("cl_timeout", 60.0)], ..Default::default() };
    let mut cls = ClientStatic::default();
    cls.state = ConnState::Active;
    cls.netchan.remote_address = NetAddr::loopback();
    let mut cl = Client::default();
    cl.timeoutcount = 5;
    cl_read_packets_state(&mut r, &cls, &mut cl, 16);
    assert_eq!(cl.timeoutcount, 5);
    assert!(!r.calls.iter().any(|c| c == "disconnect"));

    // preserved host-only API reaches read_net_message via the default seam chain
    let mut r = Rec::default();
    cl_read_packets(&mut r);
    assert!(r.calls.iter().any(|c| c == "read_net"));
}

#[test]
fn host_begin_frame_and_shutdown_real() {
    // begin guard: SV_Active required
    let mut r = Rec::default();
    let mut cls = ClientStatic::default();
    cls.initialized = true;
    let mut modified = true;
    host_client_begin(&mut r, &mut cls, &mut modified);
    assert!(modified && !r.calls.iter().any(|c| c == "predict"));
    r.sv = true;
    host_client_begin(&mut r, &mut cls, &mut modified);
    assert!(!modified);
    assert!(r.calls.iter().any(|c| c == "predict"));
    assert!(r.calls.iter().any(|c| c == "create_cmd"));

    // frame pipeline (initialized, active, not SV): prep both, send+predict
    let mut r = Rec { ..Default::default() };
    let mut cls = ClientStatic::default();
    cls.initialized = true;
    cls.state = ConnState::Active;
    let mut cl = Client::default();
    cl.mtime = [0.016, 0.016]; // lerp f==0 snaps time to mtime[0]
    host_client_frame(&mut r, &mut cls, &mut cl);
    assert_eq!(cl.time, 0.016);
    assert_eq!(cls.framecount, 1);
    assert!(cl.video_prepped && cl.audio_prepped && cl.force_refdef);
    assert!(r.idx("vgui") < r.idx("game_frame"));
    assert!(r.idx("game_frame") < r.idx("read_net"));
    assert!(r.idx("read_net") < r.idx("vid"));
    assert!(r.idx("predict") < r.idx("update_screen"));
    assert!(r.idx("update_screen") < r.idx("render_audio"));
    assert_eq!(r.calls.last().unwrap(), "run_console");

    // uninitialized: no game frame / prep / predict, screen+console still run
    let mut r = Rec::default();
    let mut cls = ClientStatic::default();
    let mut cl = Client::default();
    host_client_frame(&mut r, &mut cls, &mut cl);
    assert_eq!(cls.framecount, 1);
    assert!(!r.calls.iter().any(|c| c == "game_frame"));
    assert!(!r.calls.iter().any(|c| c == "predict"));
    assert!(r.calls.iter().any(|c| c == "update_screen"));
    assert!(r.calls.iter().any(|c| c == "run_console"));

    // shutdown: config only when initialized && !crashed
    let mut r = Rec::default();
    let mut cls = ClientStatic::default();
    cls.initialized = true;
    cl_shutdown(&mut r, &mut cls, false);
    assert_eq!(r.msgs[0], "CL_Shutdown()\n");
    assert!(r.calls.iter().any(|c| c == "write_gl_video"));
    assert!(r.calls.iter().any(|c| c == "shutdown_engine"));
    assert!(!cls.initialized);

    let mut r = Rec::default();
    let mut cls = ClientStatic::default();
    cls.initialized = true;
    cl_shutdown(&mut r, &mut cls, true);
    assert!(!r.calls.iter().any(|c| c == "write_gl_video"));
    assert!(r.calls.iter().any(|c| c == "shutdown_engine"));
    assert!(!cls.initialized);
}

#[test]
fn send_command_state_and_init_real() {
    let mut r = Rec { sv: true, addrs: vec![("loopback", NetAddr::loopback())], ..Default::default() };
    let mut cls = ClientStatic::default();
    cls.state = ConnState::Disconnected;
    let mut modified = true;
    cl_send_command_state(&mut r, &mut cls, &mut modified);
    assert!(!modified);
    assert_eq!(cls.state, ConnState::Connecting); // loopback auto-connect ran
    assert!(r.oob.iter().any(|(_, t)| t.starts_with("connect 48 ")));

    let mut r = Rec { dedicated: true, ..Default::default() };
    let mut cls = ClientStatic::default();
    let mut cl = Client::default();
    cl_init(&mut r, &mut cls, &mut cl);
    assert!(!cls.initialized);
    assert!(!r.calls.iter().any(|c| c == "init_engine"));

    let mut r = Rec::default();
    let mut cls = ClientStatic::default();
    let mut cl = Client::default();
    cl_init(&mut r, &mut cls, &mut cl);
    assert!(cls.initialized);
    assert_eq!(cls.state, ConnState::Disconnected); // via init_local
    assert_eq!(cl.maxclients, 1);
    assert_eq!(cls.demonum, -1);
}
