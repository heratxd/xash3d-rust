use std::collections::HashMap;
use w2_b065::*;

#[derive(Default)]
struct Fake {
    args: Vec<String>,
    msgs: Vec<String>,
    dev: Vec<(i32, String)>,
    warns: Vec<String>,
    cvars: HashMap<String, i32>,
    cvar_strings: HashMap<String, String>,
    modified: HashMap<String, bool>,
    fullsets: Vec<(String, String, bool)>,
    registered: Vec<(String, String)>,
    removed: Vec<String>,
    cbuf_add: Vec<String>,
    cbuf_insert: Vec<String>,
    exec_count: i32,
    host_errors: Vec<String>,
    new_games: Vec<String>,
    end_games: Vec<String>,
    disconnected: bool,
    in_menu: bool,
    plaques: Vec<bool>,
    state: Option<ServerState>,
    background: bool,
    changelevel: bool,
    loadgame_flag: bool,
    name: String,
    hostflags_v: i32,
    net_frame: i32,
    maxcl: i32,
    has_cl: bool,
    svs_init: bool,
    current: Option<usize>,
    clients_v: Vec<SvClientInfo>,
    realtime_v: f64,
    dedicated: bool,
    stuffcmds: bool,
    finalmsg: String,
    heartbeat: Option<f64>,
    redirect_t: bool,
    redirect_lines: i32,
    gamefolder: String,
    basedir: String,
    sp: String,
    mp: String,
    startmap_v: String,
    trainmap_v: String,
    map_flags: i32,
    client_prints: Vec<(usize, i32, String)>,
    stufftext: Vec<String>,
    dropped: Vec<usize>,
    lastmessages: Vec<(usize, f64)>,
    oob: Vec<(usize, String)>,
    logs: Vec<String>,
    active: bool,
    net_configs: Vec<(bool, bool)>,
    calls: Vec<&'static str>,
    spawn_ok: bool,
    spawns: Vec<String>,
    level_inits: Vec<String>,
    changes: Vec<(bool, String, String)>,
    saves: Vec<String>,
    loads: Vec<String>,
    latest_save: Option<String>,
    deletes: Vec<String>,
    search_result: Option<Vec<String>>,
    search_patterns: Vec<String>,
    files: Vec<(String, String)>,
    write_ok: bool,
    num_ent: i32,
    max_ent: i32,
    edicts_v: Vec<EdictInfo>,
    precache_v: PrecacheLists,
    reslist_v: Vec<ResourceEntry>,
    cached: bool,
    updated: i32,
    final_messages: Vec<(String, bool)>,
    serverinfo: String,
    localinfo: String,
}

fn base() -> Fake {
    Fake {
        state: Some(ServerState::Active),
        background: false,
        name: "c1a0".into(),
        net_frame: 100,
        maxcl: 4,
        has_cl: true,
        svs_init: true,
        realtime_v: 100.0,
        dedicated: false,
        stuffcmds: true,
        gamefolder: "valve".into(),
        basedir: "/games/valve".into(),
        sp: "info_player_start".into(),
        mp: "info_player_deathmatch".into(),
        startmap_v: "c0a0".into(),
        trainmap_v: "training".into(),
        map_flags: MAP_IS_EXIST | MAP_HAS_SPAWNPOINT | MAP_HAS_LANDMARK,
        spawn_ok: true,
        active: true,
        write_ok: true,
        num_ent: 3,
        max_ent: 1024,
        ..Default::default()
    }
}

fn cl(name: &str) -> SvClientInfo {
    SvClientInfo {
        state: ClientState::Spawned,
        name: name.into(),
        messagelevel: PRINT_LOW,
        userid: 1,
        frags: 2,
        ping: 12.0,
        lastmessage: 90.0,
        address: "1.2.3.4".into(),
        qport: 27005,
        userinfo: "\\name\\x\\model\\gordon".into(),
        ..Default::default()
    }
}

impl CmdEngine for Fake {
    fn argc(&self) -> i32 { self.args.len() as i32 }
    fn argv(&self, i: i32) -> String {
        if i < 0 { return String::new(); }
        self.args.get(i as usize).cloned().unwrap_or_default()
    }
    fn args(&self) -> String { self.args.get(1..).map(|a| a.join(" ")).unwrap_or_default() }
    fn msg(&mut self, t: &str) { self.msgs.push(t.to_owned()); }
    fn msg_dev(&mut self, l: i32, t: &str) { self.dev.push((l, t.to_owned())); }
    fn cvar_int(&self, n: &str) -> i32 { *self.cvars.get(n).unwrap_or(&0) }
    fn cvar_string(&self, n: &str) -> String { self.cvar_strings.get(n).cloned().unwrap_or_default() }
    fn cvar_modified(&self, n: &str) -> bool { *self.modified.get(n).unwrap_or(&false) }
    fn cvar_full_set(&mut self, n: &str, v: &str, latch: bool) { self.fullsets.push((n.into(), v.into(), latch)); }
    fn register(&mut self, n: &str, d: &str) { self.registered.push((n.into(), d.into())); }
    fn remove_command(&mut self, n: &str) { self.removed.push(n.into()); }
}

impl ServerHost for Fake {
    fn server_state(&self) -> ServerState { self.state.unwrap_or_default() }
    fn server_background(&self) -> bool { self.background }
    fn set_server_background(&mut self, b: bool) { self.background = b; self.calls.push("bg"); }
    fn set_server_changelevel(&mut self, c: bool) { self.changelevel = c; }
    fn set_server_loadgame(&mut self, c: bool) { self.loadgame_flag = c; }
    fn server_name(&self) -> String { self.name.clone() }
    fn hostflags(&self) -> i32 { self.hostflags_v }
    fn set_hostflags(&mut self, f: i32) { self.hostflags_v = f; }
    fn net_framenum(&self) -> i32 { self.net_frame }
    fn maxclients(&self) -> i32 { self.maxcl }
    fn has_clients(&self) -> bool { self.has_cl }
    fn svs_initialized(&self) -> bool { self.svs_init }
    fn set_current_player(&mut self, c: Option<usize>) { self.current = c; }
    fn current_player(&self) -> Option<SvClientInfo> { self.current.and_then(|i| self.clients_v.get(i).cloned()) }
    fn clients(&self) -> Vec<SvClientInfo> { self.clients_v.clone() }
    fn find_client_by_userid(&self, id: i32) -> Option<usize> { self.clients_v.iter().position(|c| c.state != ClientState::Free && c.userid == id) }
    fn find_client_by_name(&self, n: &str) -> Option<usize> { self.clients_v.iter().position(|c| c.state != ClientState::Free && c.name == n) }
    fn realtime(&self) -> f64 { self.realtime_v }
    fn is_dedicated(&self) -> bool { self.dedicated }
    fn stuffcmds_run(&self) -> bool { self.stuffcmds }
    fn set_finalmsg(&mut self, t: &str) { self.finalmsg = t.into(); }
    fn set_last_heartbeat_deadline(&mut self, w: f64) { self.heartbeat = Some(w); }
    fn redirect_target(&self) -> bool { self.redirect_t }
    fn set_redirect_lines(&mut self, l: i32) { self.redirect_lines = l; }
    fn game_folder(&self) -> String { self.gamefolder.clone() }
    fn game_base_dir(&self) -> String { self.basedir.clone() }
    fn sp_entity(&self) -> String { self.sp.clone() }
    fn mp_entity(&self) -> String { self.mp.clone() }
    fn startmap(&self) -> String { self.startmap_v.clone() }
    fn trainmap(&self) -> String { self.trainmap_v.clone() }
    fn map_is_valid(&self, _m: &str, _s: &str, _l: &str) -> i32 { self.map_flags }
    fn cbuf_add(&mut self, t: &str) { self.cbuf_add.push(t.into()); }
    fn cbuf_insert(&mut self, t: &str) { self.cbuf_insert.push(t.into()); }
    fn cbuf_execute(&mut self) { self.exec_count += 1; }
    fn host_error(&mut self, t: &str) { self.host_errors.push(t.into()); }
    fn host_new_game(&mut self, m: &str) { self.new_games.push(m.into()); }
    fn host_end_game(&mut self, m: &str) { self.end_games.push(m.into()); }
    fn cl_disconnect(&mut self) { self.disconnected = true; }
    fn cl_is_in_menu(&self) -> bool { self.in_menu }
    fn sys_warn(&mut self, t: &str) { self.warns.push(t.into()); }
    fn begin_loading_plaque(&mut self, b: bool) { self.plaques.push(b); }
    fn client_write_print(&mut self, c: usize, l: i32, t: &str) { self.client_prints.push((c, l, t.into())); }
    fn broadcast_stufftext(&mut self, t: &str) { self.stufftext.push(t.into()); }
    fn drop_client(&mut self, c: usize) { self.dropped.push(c); }
    fn client_id_string(&self, c: usize) -> String { format!("STEAM_{}", self.clients_v.get(c).map(|x| x.userid).unwrap_or(0)) }
    fn set_client_lastmessage(&mut self, c: usize, w: f64) { self.lastmessages.push((c, w)); }
    fn out_of_band_print(&mut self, c: usize, t: &str) { self.oob.push((c, t.into())); }
    fn log_printf(&mut self, t: &str) { self.logs.push(t.into()); }
    fn active_server(&self) -> bool { self.active }
    fn net_config(&mut self, m: bool, l: bool) { self.net_configs.push((m, l)); }
    fn deactivate_server(&mut self) { self.calls.push("deactivate"); }
    fn activate_server(&mut self) { self.calls.push("activate"); }
    fn shutdown(&mut self, _q: bool) { self.calls.push("shutdown"); }
    fn shutdown_server(&mut self) { self.calls.push("host_shutdown"); }
    fn clear_save_dir(&mut self) { self.calls.push("clear_save"); }
    fn spawn_server(&mut self, m: &str) -> bool { self.spawns.push(m.into()); self.spawn_ok }
    fn level_init(&mut self, m: &str) { self.level_inits.push(m.into()); }
    fn change_level(&mut self, lm: bool, m: &str, l: &str) { self.changes.push((lm, m.into(), l.into())); }
    fn save_game(&mut self, n: &str) { self.saves.push(n.into()); }
    fn load_game(&mut self, n: &str) { self.loads.push(n.into()); }
    fn inactivate_clients(&mut self) { self.calls.push("inactivate"); }
    fn get_latest_save(&self) -> Option<String> { self.latest_save.clone() }
    fn write_entity_patch(&mut self, m: &str) { self.calls.push("entpatch"); let _ = m; }
    fn final_message(&mut self, m: &str, r: bool) { self.final_messages.push((m.into(), r)); }
    fn fs_delete(&mut self, p: &str) { self.deletes.push(p.into()); }
    // fs_search needs &mut in Fake to record pattern; ServerHost takes &self — use interior via field clone trick: patterns recorded in tests via msgs? Simpler: we can't push; store through UnsafeCell not worth. Ignore recording.
    fn fs_search(&self, _p: &str) -> Option<Vec<String>> { self.search_result.clone() }
    fn write_text_file(&mut self, n: &str, c: &str) -> bool { if self.write_ok { self.files.push((n.into(), c.into())); } self.write_ok }
    fn number_of_entities(&self) -> i32 { self.num_ent }
    fn max_entities(&self) -> i32 { self.max_ent }
    fn edicts(&self) -> Vec<EdictInfo> { self.edicts_v.clone() }
    fn precache_lists(&self) -> PrecacheLists { self.precache_v.clone() }
    fn resource_list(&self) -> Vec<ResourceEntry> { self.reslist_v.clone() }
    fn resourcelist_cached(&self) -> bool { self.cached }
    fn update_resource_list(&mut self) { self.updated += 1; self.cached = true; }
    fn serverinfo_string(&self) -> String { self.serverinfo.clone() }
    fn localinfo_string(&self) -> String { self.localinfo.clone() }
    fn set_localinfo_string(&mut self, v: String) { self.localinfo = v; }
}

#[test]
fn helpers() {
    assert_eq!(q_atoi("  -42abc"), -42);
    assert_eq!(q_atoi("+7"), 7);
    assert_eq!(q_atoi("abc"), 0);
    assert!(q_isdigit("3x"));
    assert!(!q_isdigit("-3"));
    assert!(!q_isdigit(""));
    assert_eq!(fs_file_base("save/quick.sav"), "quick");
    assert_eq!(fs_file_base("quick"), "quick");
    assert_eq!(fs_file_extension("maps/c1a0.bsp"), "bsp");
    assert_eq!(fs_file_extension("maps/c1a0"), "");
    assert!(q_stristr("Maps/C1A0", "c1a"));
}

#[test]
fn info_helpers() {
    let s = "\\name\\Gordon\\model\\gordon\\rate\\25000";
    assert_eq!(info_value_for_key(s, "model"), "gordon");
    assert_eq!(info_value_for_key(s, "nope"), "");
    let mut f = base();
    info_print(&mut f, s);
    let joined = f.msgs.join("");
    assert!(joined.contains("name"), "{}", joined);
    assert!(joined.contains("Gordon\n"));
    // set / remove / clear
    let mut s2 = "\\a\\1".to_owned();
    assert!(info_set_value_for_key(&mut s2, "b", "2", 4096).is_ok());
    assert_eq!(s2, "\\a\\1\\b\\2");
    assert!(info_set_value_for_key(&mut s2, "a", "", 4096).is_ok());
    assert_eq!(s2, "\\b\\2");
    assert!(info_set_value_for_key(&mut s2, "*star", "x", 4096).is_err());
    assert!(info_set_value_for_key(&mut s2, "k;", "x", 4096).is_err());
}

#[test]
fn client_and_broadcast_printf() {
    let mut f = base();
    let mut a = cl("alice"); a.messagelevel = PRINT_HIGH;
    let mut bot = cl("bot"); bot.fakeclient = true;
    let mut dead = cl("late"); dead.state = ClientState::Connected;
    f.clients_v = vec![a, bot, dead];
    sv_client_printf(&mut f, 0, PRINT_MEDIUM, "low\n"); // below level
    sv_client_printf(&mut f, 1, PRINT_HIGH, "bot\n"); // fake
    sv_client_printf(&mut f, 0, PRINT_HIGH, "hi\n");
    assert_eq!(f.client_prints.len(), 1);
    sv_broadcast_printf(&mut f, PRINT_HIGH, "all\n");
    assert_eq!(f.client_prints.len(), 2);
    assert_eq!(f.client_prints[1].0, 0);
    assert!(f.msgs.is_empty()); // not dedicated: no echo
    // dead state: no-op
    f.state = Some(ServerState::Dead);
    sv_broadcast_printf(&mut f, PRINT_HIGH, "x\n");
    sv_broadcast_command(&mut f, "stuff\n");
    assert_eq!(f.client_prints.len(), 2);
    assert!(f.stufftext.is_empty());
    // dedicated echo
    f.state = Some(ServerState::Active); f.dedicated = true;
    sv_broadcast_printf(&mut f, PRINT_HIGH, "echo\n");
    assert!(f.msgs.contains(&"echo\n".to_string()));
}

#[test]
fn set_player_paths() {
    let mut f = base();
    f.has_cl = false; f.args = vec!["x".into(), "1".into()];
    assert!(!sv_set_player(&mut f));
    assert!(f.msgs[0].contains("No server running"));
    // singleplayer shortcut
    let mut f = base(); f.maxcl = 1; f.clients_v = vec![cl("a")]; f.args = vec!["x".into()];
    assert!(sv_set_player(&mut f)); assert_eq!(f.current, Some(0));
    // numeric bad slot
    let mut f = base(); f.clients_v = vec![cl("a"), cl("b"), cl("c"), cl("d")]; f.args = vec!["x".into(), "9".into()];
    assert!(!sv_set_player(&mut f)); assert!(f.msgs[0].contains("Bad client slot: 9"));
    // numeric inactive
    let mut f = base(); let mut c = cl("b"); c.state = ClientState::Free; f.clients_v = vec![cl("a"), c]; f.args = vec!["x".into(), "-1".into()];
    // -1 is out of range, not inactive
    assert!(!sv_set_player(&mut f));
    let mut f = base(); let mut c = cl("b"); c.state = ClientState::Free; f.clients_v = vec![cl("a"), c]; f.args = vec!["x".into(), "1".into()];
    assert!(!sv_set_player(&mut f)); assert!(f.msgs[0].contains("is not active"));
    // by name
    let mut f = base(); f.clients_v = vec![cl("a"), cl("bob")]; f.args = vec!["x".into(), "bob".into()];
    assert!(sv_set_player(&mut f)); assert_eq!(f.current, Some(1));
    // not found resets
    let mut f = base(); f.clients_v = vec![cl("a")]; f.args = vec!["x".into(), "zz".into()]; f.current = Some(0);
    assert!(!sv_set_player(&mut f)); assert_eq!(f.current, None);
    assert!(f.msgs[0].contains("is not on the server"));
}

#[test]
fn map_cmd_paths() {
    // usage
    let mut f = base(); f.args = vec!["map".into()]; let mut st = SvCmdsState::default();
    sv_map_f(&mut f, &mut st); assert!(f.msgs[0].contains("Usage: map"));
    // ds hacks
    let mut f = base(); f.cvars.insert("host_xashds_hacks".into(), 1); f.args = vec!["map".into(), "c2".into()];
    let mut st = SvCmdsState::default(); sv_map_f(&mut f, &mut st);
    assert!(f.disconnected); assert_eq!(f.cbuf_insert[0], "wait;rcon map c2\n"); assert_eq!(f.cbuf_add[0], "wait;connect 127.0.0.1\n");
    // mapinit guard
    let mut f = base(); f.args = vec!["map".into(), "c2".into()]; let mut st = SvCmdsState { mapinit: true, ..Default::default() };
    sv_map_f(&mut f, &mut st); assert_eq!(f.host_errors.len(), 1); assert!(f.spawns.is_empty());
    // invalid version in menu -> warn
    let mut f = base(); f.args = vec!["map".into(), "bad".into()]; f.map_flags = MAP_INVALID_VERSION; f.in_menu = true;
    let mut st = SvCmdsState::default(); sv_map_f(&mut f, &mut st);
    assert!(f.warns[0].contains("invalid or not supported")); assert!(f.spawns.is_empty());
    // success
    let mut f = base(); f.args = vec!["map".into(), "c1a1".into()]; let mut st = SvCmdsState::default();
    sv_map_f(&mut f, &mut st);
    assert_eq!(f.spawns, vec!["c1a1"]); assert_eq!(f.level_inits, vec!["c1a1"]);
    assert!(f.calls.contains(&"clear_save")); assert!(f.calls.contains(&"deactivate")); assert!(f.calls.contains(&"activate"));
    assert!(f.calls.iter().position(|c| *c == "clear_save") < f.calls.iter().position(|c| *c == "deactivate"));
    assert_eq!(f.net_configs, vec![(true, true)]); // maxcl=4 > 1
    // spawn fail
    let mut f = base(); f.args = vec!["map".into(), "c1a1".into()]; f.spawn_ok = false; let mut st = SvCmdsState::default();
    sv_map_f(&mut f, &mut st); assert!(f.msgs.contains(&"Could not spawn server!\n".to_string())); assert!(f.level_inits.is_empty());
}

#[test]
fn maps_listing() {
    let mut f = base(); f.args = vec!["maps".into()];
    sv_maps_f(&mut f); assert!(f.msgs[0].contains("Usage:  maps"));
    let mut f = base(); f.args = vec!["maps".into(), "c1".into()]; f.search_result = None;
    sv_maps_f(&mut f); assert!(f.msgs[0].contains("No related map found"));
    let mut f = base(); f.args = vec!["maps".into(), "c1".into()];
    f.search_result = Some(vec!["maps/c1a0.bsp".into(), "maps/c2a0.bsp".into(), "maps/c1a1.txt".into()]);
    sv_maps_f(&mut f);
    let j = f.msgs.join("");
    assert!(j.contains("c1a0.bsp")); assert!(!j.contains("c2a0")); assert!(!j.contains("c1a1.txt"));
    // C печатает numfilenames = 3 (все), не число показанных
    assert!(j.contains("Maps listed: 3"), "{}", j);
    assert!(j.contains("/games/valve/maps"));
}

#[test]
fn map_background_and_defaults() {
    let mut f = base(); f.args = vec!["map_background".into()]; sv_map_background_f(&mut f);
    assert!(f.msgs[0].contains("Usage: map_background"));
    let mut f = base(); f.args = vec!["map_background".into(), "bg".into()]; // active && !background -> refuse
    sv_map_background_f(&mut f); assert!(f.msgs[0].contains("while game is active"));
    let mut f = base(); f.background = true; f.args = vec!["map_background".into(), "bg".into()];
    sv_map_background_f(&mut f);
    assert!(f.background); assert_eq!(f.spawns, vec!["bg"]);
    assert_eq!(f.fullsets.len(), 4); assert_eq!(f.fullsets[3], ("maxplayers".into(), "1".into(), true));
    assert_eq!(f.net_configs, vec![(false, false)]);
    // startdefaultmap without cvar
    let mut f = base(); f.args = vec!["startdefaultmap".into()]; let mut st = SvCmdsState::default();
    sv_start_default_map_f(&mut f, &mut st);
    assert!(f.msgs[0].contains("defaultmap")); assert!(st.startingdefmap);
    // with cvar
    let mut f = base(); f.args = vec!["startdefaultmap".into()]; f.cvar_strings.insert("defaultmap".into(), "c9".into());
    let mut st = SvCmdsState::default(); sv_start_default_map_f(&mut f, &mut st);
    assert!(f.cbuf_add.iter().any(|s| s == "map c9\n"));
    // newgame/hazardcourse/endgame/killgame
    let mut f = base(); f.args = vec!["newgame".into()]; sv_new_game_f(&mut f); assert_eq!(f.new_games, vec!["c0a0"]);
    let mut f = base(); f.args = vec!["hazardcourse".into(), "x".into()]; sv_hazard_course_f(&mut f); assert!(f.msgs[0].contains("Usage: hazardcourse"));
    let mut f = base(); f.args = vec!["endgame".into(), "bye".into()]; sv_end_game_f(&mut f); assert_eq!(f.end_games, vec!["bye"]);
    let mut f = base(); f.args = vec!["killgame".into()]; sv_kill_game_f(&mut f); assert_eq!(f.end_games, vec!["The End"]);
}

#[test]
fn save_load_paths() {
    let mut f = base(); f.args = vec!["save".into()]; sv_save_f(&mut f); assert_eq!(f.saves, vec!["new"]);
    let mut f = base(); f.args = vec!["save".into(), "mysave".into()]; sv_save_f(&mut f); assert_eq!(f.saves, vec!["mysave"]);
    // ds hacks: argc=1 -> rcon save \n (C bug с Argv(1)=="")
    let mut f = base(); f.args = vec!["save".into()]; f.cvars.insert("host_xashds_hacks".into(), 1); sv_save_f(&mut f);
    assert_eq!(f.cbuf_insert, vec!["rcon save \n"]); assert!(f.saves.is_empty());
    let mut f = base(); f.args = vec!["save".into(), "a".into(), "b".into()]; sv_save_f(&mut f); assert!(f.msgs[0].contains("Usage: save"));
    // load dedicated ordering
    let mut f = base(); f.dedicated = true; f.args = vec!["load".into(), "q".into()]; sv_load_f(&mut f);
    assert_eq!(f.loads, vec!["q"]); assert_eq!(f.calls, vec!["inactivate", "deactivate", "activate"]);
    let mut f = base(); f.args = vec!["loadquick".into()]; sv_quick_load_f(&mut f); assert_eq!(f.cbuf_add, vec!["echo Quick Loading...; wait; load quick"]);
    let mut f = base(); f.args = vec!["savequick".into()]; sv_quick_save_f(&mut f); assert_eq!(f.cbuf_add, vec!["echo Quick Saving...; wait; save quick"]);
    let mut f = base(); f.args = vec!["killsave".into(), "q".into()]; sv_delete_save_f(&mut f);
    assert_eq!(f.deletes, vec!["save/q.sav", "save/q.bmp"]);
    let mut f = base(); f.args = vec!["autosave".into()]; sv_auto_save_f(&mut f); assert_eq!(f.saves, vec!["autosave"]);
    let mut f = base(); f.args = vec!["autosave".into(), "x".into()]; sv_auto_save_f(&mut f); assert!(f.msgs[0].contains("Usage: autosave"));
}

#[test]
fn changelevel_paths() {
    // success classic
    let mut f = base(); f.args = vec!["changelevel".into(), "c2".into()]; sv_change_level_f(&mut f);
    assert_eq!(f.changes, vec![(false, "c2".into(), "".into())]);
    assert_eq!(f.plaques, vec![false]);
    // not exist
    let mut f = base(); f.args = vec!["changelevel".into(), "x".into()]; f.map_flags = 0; sv_change_level_f(&mut f);
    assert!(f.msgs[0].contains("doesn't exist")); assert!(f.changes.is_empty());
    // landmark missing + validate -> c:=2 classic
    let mut f = base(); f.args = vec!["changelevel".into(), "c2".into(), "lm".into()];
    f.map_flags = MAP_IS_EXIST | MAP_HAS_SPAWNPOINT; f.cvars.insert("sv_validate_changelevel".into(), 1);
    sv_change_level_f(&mut f);
    assert_eq!(f.changes, vec![(false, "c2".into(), "".into())]);
    assert!(f.dev.iter().any(|(_, t)| t.contains("classic Quake")));
    // landmark missing without validate -> HL-style with landmark anyway
    let mut f = base(); f.args = vec!["changelevel".into(), "c2".into(), "lm".into()];
    f.map_flags = MAP_IS_EXIST | MAP_HAS_SPAWNPOINT;
    sv_change_level_f(&mut f);
    assert_eq!(f.changes, vec![(true, "c2".into(), "lm".into())]);
    // same map with landmark -> ignored
    let mut f = base(); f.args = vec!["changelevel".into(), "C1A0".into(), "lm".into()]; sv_change_level_f(&mut f);
    assert!(f.changes.is_empty()); assert!(f.dev.iter().any(|(_, t)| t.contains("same map")));
    // background -> map cbuf only
    let mut f = base(); f.background = true; f.args = vec!["changelevel".into(), "c2".into()]; sv_change_level_f(&mut f);
    assert_eq!(f.cbuf_add, vec!["map c2\n"]); assert!(f.changes.is_empty());
    // changelevel2: same-map check only with landmark; no ss_active gate
    let mut f = base(); f.state = Some(ServerState::Dead); f.args = vec!["changelevel2".into(), "c2".into()]; sv_change_level2_f(&mut f);
    assert_eq!(f.changes, vec![(true, "c2".into(), "".into())]);
    // infinite loop guard (validate, framenum<30)
    let mut f = base(); f.net_frame = 5; f.cvars.insert("sv_validate_changelevel".into(), 1); f.args = vec!["changelevel".into(), "c2".into()];
    sv_change_level_f(&mut f); assert!(f.changes.is_empty()); assert!(f.dev.iter().any(|(_, t)| t.contains("infinite changelevel")));
}

#[test]
fn restart_reload() {
    let mut f = base(); f.args = vec!["restart".into()]; sv_restart_f(&mut f); assert_eq!(f.cbuf_add, vec!["map c1a0\n"]);
    let mut f = base(); f.background = true; f.args = vec!["restart".into()]; sv_restart_f(&mut f); assert_eq!(f.cbuf_add, vec!["map_background c1a0\n"]);
    let mut f = base(); f.state = Some(ServerState::Dead); f.args = vec!["restart".into()]; sv_restart_f(&mut f); assert!(f.cbuf_add.is_empty());
    let mut f = base(); f.args = vec!["reload".into()]; f.latest_save = Some("save/quick.sav".into()); sv_reload_f(&mut f);
    assert_eq!(f.cbuf_add, vec!["load quick\n"]);
    let mut f = base(); f.args = vec!["reload".into()]; sv_reload_f(&mut f); assert_eq!(f.cbuf_add, vec!["newgame\n"]);
}

#[test]
fn kick_paths() {
    let mut f = base(); f.active = false; f.args = vec!["kick".into(), "1".into()]; sv_kick_f(&mut f);
    assert!(f.msgs[0].contains("Can't kick when not running"));
    let mut f = base(); f.args = vec!["kick".into()]; sv_kick_f(&mut f); assert!(f.msgs[0].contains("Usage: kick"));
    // by #id with reason + useragent
    let mut f = base(); f.args = vec!["kick".into(), "#2".into(), "cheat".into()]; f.active = true;
    let mut victim = cl("victim"); victim.userid = 2; victim.useragent = "xash/1".into();
    f.clients_v = vec![cl("a"), victim];
    sv_kick_f(&mut f);
    assert_eq!(f.dropped, vec![1]);
    assert!(f.client_prints.iter().any(|(_, l, t)| *l == PRINT_HIGH && t.contains("cheat")));
    assert!(f.logs.iter().any(|t| t.contains("was kicked by \"Console\" (message \"cheat\")")));
    assert_eq!(f.oob.len(), 1); assert!(f.oob[0].1.contains("Kicked with message"));
    assert_eq!(f.lastmessages, vec![(1, 100.0)]);
    // by name, no reason, no useragent -> no oob
    let mut f = base(); f.args = vec!["kick".into(), "victim".into()];
    let mut victim = cl("victim"); victim.userid = 7; f.clients_v = vec![victim];
    sv_kick_f(&mut f);
    assert_eq!(f.dropped, vec![0]); assert!(f.oob.is_empty());
    assert!(f.logs[0].contains("was kicked by \"Console\"\n"));
    // local cannot be kicked
    let mut f = base(); f.args = vec!["kick".into(), "me".into()];
    let mut me = cl("me"); me.is_loopback = true; f.clients_v = vec![me];
    sv_kick_f(&mut f); assert!(f.msgs[0].contains("local player cannot be kicked")); assert!(f.dropped.is_empty());
    // not found
    let mut f = base(); f.args = vec!["kick".into(), "ghost".into()]; f.clients_v = vec![cl("a")];
    sv_kick_f(&mut f); assert!(f.msgs[0].contains("not on the server"));
}

#[test]
fn status_and_consays() {
    let mut f = base(); f.has_cl = false; f.args = vec!["status".into()]; sv_status_f(&mut f);
    assert!(f.msgs[0].contains("No server running"));
    let mut f = base(); f.args = vec!["status".into()];
    let mut a = cl("alice"); a.userid = 3; a.ping = 12345.0; // clamped 9999
    let mut b = cl("bob"); b.state = ClientState::Connected; b.userid = 4;
    let mut c = cl("botty"); c.fakeclient = true; c.userid = 5;
    let mut d = cl("localone"); d.is_loopback = true; d.userid = 6;
    let mut e = cl("zomb"); e.state = ClientState::Zombie; e.userid = 7;
    let mut free = cl("free"); free.state = ClientState::Free;
    f.clients_v = vec![a, b, c, d, e, free];
    f.maxcl = 6;
    sv_status_f(&mut f);
    let j = f.msgs.join("");
    assert!(j.contains("map: c1a0\n"));
    assert!(j.contains("9999")); // ping clamp
    assert!(j.contains("Connect")); assert!(j.contains("Bot")); assert!(j.contains("Local")); assert!(j.contains("Zombie"));
    assert!(!j.contains("free"));
    // consay: quote strip + spawned only
    let mut f = base(); f.args = vec!["say".into(), "\"hello world\"".into()];
    let mut a = cl("a"); a.state = ClientState::Spawned;
    let mut b = cl("b"); b.state = ClientState::Connected;
    f.clients_v = vec![a, b];
    sv_con_say_f(&mut f);
    assert_eq!(f.client_prints.len(), 1);
    assert_eq!(f.client_prints[0].2, "console: hello world\n");
    assert_eq!(f.client_prints[0].1, PRINT_CHAT);
}

#[test]
fn info_and_misc_cmds() {
    // heartbeat
    let mut f = base(); f.args = vec!["heartbeat".into()]; sv_heartbeat_f(&mut f); assert_eq!(f.heartbeat, Some(-99999.0));
    // serverinfo
    let mut f = base(); f.args = vec!["serverinfo".into()]; f.serverinfo = "\\sv\\1".into(); sv_server_info_f(&mut f);
    assert!(f.msgs[0].contains("Server info settings")); assert!(f.msgs.join("").contains("sv"));
    // localinfo get/set/star
    let mut f = base(); f.localinfo = "\\motd\\hi".into(); f.args = vec!["localinfo".into(), "motd".into()]; sv_local_info_f(&mut f);
    assert!(f.msgs[0].contains("motd: hi"));
    let mut f = base(); f.localinfo = "\\motd\\hi".into(); f.args = vec!["localinfo".into(), "zz".into()]; sv_local_info_f(&mut f);
    assert!(f.msgs[0].contains("Key not exists"));
    let mut f = base(); f.args = vec!["localinfo".into(), "*pw".into(), "x".into()]; sv_local_info_f(&mut f);
    assert!(f.msgs[0].contains("Star variables"));
    let mut f = base(); f.args = vec!["localinfo".into(), "k".into(), "v".into()]; sv_local_info_f(&mut f);
    assert_eq!(f.localinfo, "\\k\\v");
    let mut f = base(); f.args = vec!["localinfo".into(), "a".into(), "b".into(), "c".into()]; sv_local_info_f(&mut f);
    assert!(f.msgs[0].contains("Usage: localinfo"));
    // clientinfo via set_player numeric
    let mut f = base(); f.maxcl = 2; f.clients_v = vec![cl("a"), cl("b")]; f.args = vec!["clientinfo".into(), "1".into()];
    sv_client_info_f(&mut f);
    let j = f.msgs.join(""); assert!(j.contains("userinfo\n--------\n")); assert!(j.contains("model"));
    // clientuseragent
    let mut f = base(); f.maxcl = 2; let mut u = cl("b"); u.useragent = "\\ua\\xash".into(); f.clients_v = vec![cl("a"), u];
    f.args = vec!["clientuseragent".into(), "1".into()]; sv_client_user_agent_f(&mut f);
    let j = f.msgs.join(""); assert!(j.contains("useragent\n---------\n")); assert!(j.contains("ua"));
    // killserver
    let mut f = base(); f.svs_init = false; f.args = vec!["killserver".into()]; sv_kill_server_f(&mut f); assert!(f.calls.is_empty());
    let mut f = base(); f.args = vec!["killserver".into()]; sv_kill_server_f(&mut f);
    assert_eq!(f.finalmsg, "Server was killed"); assert_eq!(f.net_configs, vec![(false, false)]);
    // playersonly
    let mut f = base(); f.args = vec!["playersonly".into()]; sv_players_only_f(&mut f); assert_eq!(f.hostflags_v, 0);
    let mut f = base(); f.cvars.insert("sv_cheats".into(), 1); f.clients_v = vec![cl("a")]; f.args = vec!["playersonly".into()];
    sv_players_only_f(&mut f);
    assert_eq!(f.hostflags_v, SVF_PLAYERSONLY);
    assert!(f.client_prints.iter().any(|(_, l, t)| *l == D_INFO && t.contains("Freeze")));
    sv_players_only_f(&mut f);
    assert_eq!(f.hostflags_v, 0);
    assert!(f.client_prints.iter().any(|(_, _, t)| t.contains("Resume")));
    // sendreconnect
    let mut f = base(); f.args = vec!["sendreconnect".into()]; sv_send_reconnect_f(&mut f);
    assert_eq!(f.final_messages, vec![("Reconnect by console request!\n".into(), true)]);
    let mut f = base(); f.args = vec!["sendreconnect".into(), "come back".into()]; sv_send_reconnect_f(&mut f);
    assert_eq!(f.final_messages[0].0, "come back");
    // redirect
    let mut f = base(); f.args = vec!["redirect".into()]; rcon_redirect_f(&mut f); assert!(f.msgs[0].contains("only valid from rcon"));
    let mut f = base(); f.redirect_t = true; f.args = vec!["redirect".into(), "42".into()]; rcon_redirect_f(&mut f);
    assert_eq!(f.redirect_lines, 42); assert!(f.msgs[0].contains("next 42 lines"));
    let mut f = base(); f.redirect_t = true; f.args = vec!["redirect".into()]; rcon_redirect_f(&mut f); assert_eq!(f.redirect_lines, 2000);
    // entpatch
    let mut f = base(); f.args = vec!["entpatch".into()]; sv_ent_patch_f(&mut f); assert!(f.calls.contains(&"entpatch"));
    let mut f = base(); f.state = Some(ServerState::Dead); f.args = vec!["entpatch".into()]; sv_ent_patch_f(&mut f);
    assert!(f.msgs[0].contains("Usage: entpatch"));
}

#[test]
fn edicts_and_dumps() {
    let mut f = base(); f.args = vec!["edicts_info".into()]; sv_edicts_info_f(&mut f);
    let j = f.msgs.join(""); assert!(j.contains("used edicts")); assert!(j.contains("1024"));
    let mut f = base(); f.state = Some(ServerState::Dead); f.args = vec!["edicts_info".into()]; sv_edicts_info_f(&mut f);
    assert!(f.msgs[0].contains("No server running"));
    // entity_info
    let mut f = base(); f.args = vec!["entity_info".into()];
    f.edicts_v = vec![
        EdictInfo { valid: true, origin: [1.6, 2.4, -3.4], classname: Some("worldspawn".into()), globalname: Some("g".into()), targetname: None, target: Some("t1".into()), model: Some("*1".into()) },
        EdictInfo { valid: false, ..Default::default() },
        EdictInfo { valid: true, origin: [0.0, 0.0, 0.0], ..Default::default() },
    ];
    sv_entity_info_f(&mut f);
    let j = f.msgs.join("");
    assert!(j.contains("origin: 2 2 -3"), "{}", j); // %.f = 0 decimals, rounding
    assert!(j.contains(", class: worldspawn")); assert!(j.contains(", global: g")); assert!(j.contains(", target: t1")); assert!(j.contains(", model: *1"));
    assert!(!j.contains(", name:"));
    // dumpprecache: skip index0, skip *models, stop at empty, sound prefix
    let mut f = base(); f.args = vec!["dumpprecache".into()];
    f.precache_v = PrecacheLists {
        models: vec!["".into(), "maps/c1.bsp".into(), "*5".into(), "sprites/x.spr".into(), "".into(), "NEVER".into()],
        sounds: vec!["".into(), "a.wav".into()],
        events: vec!["".into(), "ev1".into()],
        files: vec!["".into(), "file1.txt".into()],
    };
    sv_dump_precache_f(&mut f);
    assert_eq!(f.files.len(), 1);
    let content = &f.files[0].1;
    assert_eq!(content, "maps/c1.bsp\nsprites/x.spr\nsound/a.wav\nev1\nfile1.txt\n");
    assert!(f.msgs[0].contains("precache-dump.txt"));
    // write fail
    let mut f = base(); f.write_ok = false; f.args = vec!["dumpprecache".into()]; sv_dump_precache_f(&mut f);
    assert!(f.msgs[0].contains("Could not write"));
    // dumpreslist: updates when not cached; success msg bug preserved
    let mut f = base(); f.args = vec!["dumpreslist".into()]; f.cached = false;
    f.reslist_v = vec![
        ResourceEntry { is_sound: true, name: "a.wav".into() },
        ResourceEntry { is_sound: false, name: "m.bsp".into() },
    ];
    sv_dump_res_list_f(&mut f);
    assert_eq!(f.updated, 1);
    assert_eq!(f.files[0].1, "sound/a.wav\nm.bsp\n");
    assert!(f.msgs[0].contains("precache-dump.txt")); // C bug
}

#[test]
fn registration_tables() {
    let mut f = base(); f.dedicated = true; sv_init_operator_commands(&mut f);
    assert_eq!(f.registered.len(), 35); // 32 always + 3 dedicated
    assert_eq!(f.registered[0].0, "heartbeat");
    assert!(f.registered.iter().any(|(n, _)| n == "say"));
    assert!(f.registered.iter().any(|(n, _)| n == "startdefaultmap"));
    assert!(!f.registered.iter().any(|(n, _)| n == "map_background"));
    let mut f = base(); f.dedicated = false; sv_init_operator_commands(&mut f);
    assert_eq!(f.registered.len(), 33); // 32 always + map_background
    assert!(f.registered.iter().any(|(n, _)| n == "map_background"));
    // kill: dedicated 19+3=22, not dedicated 19+7=26; localinfo/maps НИКОГДА не снимаются (C quirk)
    let mut f = base(); f.dedicated = true; sv_kill_operator_commands(&mut f);
    assert_eq!(f.removed.len(), 22); assert!(!f.removed.contains(&"localinfo".to_string()));
    let mut f = base(); f.dedicated = false; sv_kill_operator_commands(&mut f);
    assert_eq!(f.removed.len(), 26);
    assert!(f.removed.contains(&"save".to_string()));
    assert!(!f.removed.contains(&"localinfo".to_string()));
    assert!(!f.removed.contains(&"maps".to_string()));
}
