use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use w2_b014::*;

#[derive(Default)]
struct Fake {
    args: Vec<String>,
    msgs: Vec<String>,
    dev_msgs: Vec<String>,
    registered: Vec<(String, String)>,
    cvars_i: HashMap<String, i32>,
    cvars_f: HashMap<String, f32>,
    conn: ConnState,
    mapname: String,
    cdtracks: Vec<String>,
    played: Vec<String>,
    bg: Vec<(String, Option<String>)>,
    pauses: Vec<bool>,
    stops: u32,
    existing: HashSet<String>,
    times: HashMap<String, u64>,
    deleted: Vec<String>,
    direct: Vec<bool>,
    sky: Vec<String>,
    clock: Vec<f64>,
    clock_calls: Cell<usize>,
    begins: Vec<bool>,
    renders: Vec<([f32; 3], bool)>,
    ends: u32,
    widescreen: bool,
    world: Option<String>,
}

impl Fake {
    fn new(args: &[&str]) -> Self {
        let mut f = Fake::default();
        f.args = args.iter().map(|s| s.to_string()).collect();
        f.mapname = "de_dust2".to_string();
        // заняты треки 1,4,7,... (i%3==0) — 11 непустых из 32
        f.cdtracks = (0..MAX_CDTRACKS)
            .map(|i| if i % 3 == 0 { format!("track{}", i + 1) } else { String::new() })
            .collect();
        f
    }
    fn joined(&self) -> String {
        self.msgs.concat()
    }
}

impl CmdEngine for Fake {
    fn argc(&self) -> i32 {
        self.args.len() as i32
    }
    fn argv(&self, index: i32) -> String {
        if index < 0 {
            return String::new();
        }
        self.args.get(index as usize).cloned().unwrap_or_default()
    }
    fn msg(&mut self, text: &str) {
        self.msgs.push(text.to_string());
    }
    fn msg_dev_error(&mut self, text: &str) {
        self.dev_msgs.push(text.to_string());
    }
    fn cvar_int(&self, name: &str) -> i32 {
        *self.cvars_i.get(name).unwrap_or(&0)
    }
    fn cvar_float(&self, name: &str) -> f32 {
        *self.cvars_f.get(name).unwrap_or(&0.0)
    }
    fn register(&mut self, name: &str, description: &str) {
        self.registered.push((name.to_string(), description.to_string()));
    }
}

impl ClientHost for Fake {
    fn conn_state(&self) -> ConnState {
        self.conn
    }
    fn mapname(&self) -> &str {
        &self.mapname
    }
    fn cdtracks(&self) -> &[String] {
        &self.cdtracks
    }
    fn play_cinematic(&mut self, path: &str) {
        self.played.push(path.to_string());
    }
    fn start_background_track(&mut self, track: &str, loop_track: Option<&str>) {
        self.bg.push((track.to_string(), loop_track.map(|s| s.to_string())));
    }
    fn stream_set_pause(&mut self, paused: bool) {
        self.pauses.push(paused);
    }
    fn stop_background_track(&mut self) {
        self.stops += 1;
    }
    fn file_exists(&self, path: &str, _use_game: bool) -> bool {
        self.existing.contains(path)
    }
    fn file_time(&self, path: &str, _use_game: bool) -> u64 {
        *self.times.get(path).unwrap_or(&FILETIME_NOT_FOUND)
    }
    fn delete_file(&mut self, path: &str) {
        self.deleted.push(path.to_string());
    }
    fn allow_direct_paths(&mut self, allow: bool) {
        self.direct.push(allow);
    }
    fn setup_sky(&mut self, shadername: &str) {
        self.sky.push(shadername.to_string());
    }
    fn double_time(&self) -> f64 {
        let idx = self.clock_calls.get();
        self.clock_calls.set(idx + 1);
        self.clock.get(idx).copied().unwrap_or(0.0)
    }
    fn begin_frame(&mut self, flip: bool) {
        self.begins.push(flip);
    }
    fn render_frame(&mut self, viewangles: [f32; 3], hud: bool) {
        self.renders.push((viewangles, hud));
    }
    fn end_frame(&mut self) {
        self.ends += 1;
    }
    fn wide_screen(&self) -> bool {
        self.widescreen
    }
    fn worldmodel_name(&self) -> Option<&str> {
        self.world.as_deref()
    }
}

fn st() -> ClientCmdState {
    ClientCmdState { envshot_vieworg: Some([1.0, 2.0, 3.0]), envshot_viewsize: 7, ..Default::default() }
}

#[test]
fn q_atoi_and_names() {
    assert_eq!(q_atoi("0"), 0);
    assert_eq!(q_atoi("3abc"), 3);
    assert_eq!(q_atoi(" -12x"), -12);
    assert_eq!(q_atoi("+7"), 7);
    assert_eq!(q_atoi("abc"), 0);
    assert_eq!(q_atoi(""), 0);
    let mut s = String::new();
    cl_screenshot_get_name(42, "de_dust2", &mut s);
    assert_eq!(s, "scrshots/de_dust2_shot0042.bmp");
    cl_screenshot_get_name(-1, "m", &mut s);
    assert_eq!(s, "scrshots/m/!error.bmp");
    cl_screenshot_get_name(10000, "m", &mut s);
    assert_eq!(s, "scrshots/m/!error.bmp");
    cl_screenshot_get_name(9999, "m", &mut s);
    assert_eq!(s, "scrshots/m_shot9999.bmp");
}

#[test]
fn snapshot_get_name_ok_and_error() {
    let mut f2 = Fake::new(&["snapshot"]);
    let mut s2 = String::new();
    assert!(cl_snapshot_get_name(&mut f2, 5, "m", &mut s2));
    assert_eq!(s2, "m_0005.bmp");
    assert!(!cl_snapshot_get_name(&mut f2, 10000, "m", &mut s2));
    assert_eq!(s2, "m_0005.bmp"); // не тронут при ошибке
    assert_eq!(f2.dev_msgs, vec!["unable to write snapshot\n".to_string()]);
    assert_eq!(f2.direct, vec![false]);
}

#[test]
fn play_video() {
    let mut f = Fake::new(&["movie"]);
    cl_play_video_f(&mut f);
    assert_eq!(f.joined(), "movie <moviename> [full]\n");
    assert!(f.played.is_empty());

    let mut f = Fake::new(&["movie", "intro"]);
    cl_play_video_f(&mut f);
    assert_eq!(f.played, vec!["media/intro.avi".to_string()]);

    let mut f = Fake::new(&["movie", "seq/path.avi", "full"]);
    cl_play_video_f(&mut f);
    assert_eq!(f.played, vec!["seq/path.avi".to_string()]);

    let mut f = Fake::new(&["movie", "intro"]);
    f.conn = ConnState::Active;
    cl_play_video_f(&mut f);
    assert!(f.played.is_empty());
    assert_eq!(f.joined(), "Can't play movie while connected to a server.\nPlease disconnect first.\n");
}

#[test]
fn cd_track_play_loop_pause_stop() {
    let mut cd = CdTrackState::default();
    let mut f = Fake::new(&["cd", "play", "1"]);
    cl_play_cd_track_f(&mut f, &mut cd);
    assert_eq!(f.bg, vec![("track1".to_string(), None)]);
    assert_eq!((cd.track, cd.paused, cd.looped), (1, false, false));

    let mut f = Fake::new(&["cd", "loop", "99"]); // bound -> 32, cdtracks[31] пуст
    cl_play_cd_track_f(&mut f, &mut cd);
    assert_eq!(f.bg, vec![(String::new(), Some(String::new()))]);
    assert_eq!((cd.track, cd.looped), (32, true));

    let mut f = Fake::new(&["cd", "PLAY", "0"]); // bound -> 1, case-insensitive
    cl_play_cd_track_f(&mut f, &mut cd);
    assert_eq!(cd.track, 1);
    assert!(!cd.looped);

    let mut f = Fake::new(&["cd", "pause"]);
    cl_play_cd_track_f(&mut f, &mut cd);
    assert_eq!(f.pauses, vec![true]);
    assert!(cd.paused);

    let mut f = Fake::new(&["cd", "resume"]);
    cl_play_cd_track_f(&mut f, &mut cd);
    assert_eq!(f.pauses, vec![false]);
    assert!(!cd.paused);

    let mut f = Fake::new(&["cd", "stop"]);
    cl_play_cd_track_f(&mut f, &mut cd);
    assert_eq!(f.stops, 1);
    assert_eq!(cd.track, 0);
}

#[test]
fn cd_track_off_on_info_unknown() {
    let mut cd = CdTrackState::default();
    let mut f = Fake::new(&["cd", "off"]);
    cl_play_cd_track_f(&mut f, &mut cd);
    assert!(!cd.enabled);

    let mut f = Fake::new(&["cd", "play", "1"]); // disabled: игнор
    cl_play_cd_track_f(&mut f, &mut cd);
    assert!(f.bg.is_empty() && f.msgs.is_empty());

    let mut f = Fake::new(&["cd", "pause"]); // disabled: игнор
    cl_play_cd_track_f(&mut f, &mut cd);
    assert!(f.pauses.is_empty());

    let mut f = Fake::new(&["cd", "ON"]); // единственный разрешённый
    cl_play_cd_track_f(&mut f, &mut cd);
    assert!(cd.enabled);

    let mut f = Fake::new(&["cd", "info"]);
    f.cvars_f.insert("MP3Volume".to_string(), 0.5);
    cl_play_cd_track_f(&mut f, &mut cd);
    assert_eq!(f.joined(), "11 tracks\nVolume is 0.500000\n"); // track==0: без playing-строки

    cd.track = 4;
    cd.paused = true;
    cd.looped = true;
    let mut f = Fake::new(&["cd", "info"]);
    f.cvars_f.insert("MP3Volume".to_string(), 0.5);
    cl_play_cd_track_f(&mut f, &mut cd);
    assert_eq!(f.joined(), "11 tracks\nPaused looping track 4\nVolume is 0.500000\n");

    let mut f = Fake::new(&["cd", "bogus"]);
    cl_play_cd_track_f(&mut f, &mut cd);
    assert_eq!(f.joined(), "cd: unknown command bogus\n");

    let mut f = Fake::new(&["cd"]); // argc<2 — тишина
    cl_play_cd_track_f(&mut f, &mut cd);
    assert!(f.msgs.is_empty());
}

#[test]
fn mp3_command() {
    for (sub, expect_loop) in [("play", false), ("playfile", false), ("loop", true), ("loopfile", true)] {
        let mut f = Fake::new(&["mp3", sub, "song.mp3"]);
        cl_mp3_command_f(&mut f);
        let lp = if expect_loop { Some("song.mp3".to_string()) } else { None };
        assert_eq!(f.bg, vec![("song.mp3".to_string(), lp)], "sub={sub}");
    }
    let mut f = Fake::new(&["mp3", "stop"]);
    cl_mp3_command_f(&mut f);
    assert_eq!(f.stops, 1);
    let mut f = Fake::new(&["mp3", "bogus", "x"]); // молча
    cl_mp3_command_f(&mut f);
    assert!(f.bg.is_empty() && f.stops == 0);
    let mut f = Fake::new(&["mp3"]);
    cl_mp3_command_f(&mut f);
    assert!(f.bg.is_empty());
}

#[test]
fn screenshot_normal_and_overview() {
    let mut s = st();
    let mut f = Fake::new(&["screenshot"]);
    f.existing.insert("scrshots/de_dust2_shot0000.bmp".to_string());
    f.existing.insert("scrshots/de_dust2_shot0001.bmp".to_string());
    cl_screen_shot_f(&mut f, &mut s);
    assert_eq!(s.shotname, "scrshots/de_dust2_shot0002.bmp");
    assert_eq!(s.scrshot_action, ScrShotAction::Normal);
    assert_eq!(s.envshot_vieworg, None);
    assert_eq!(s.envshot_viewsize, 0);

    let mut s = st();
    let mut f = Fake::new(&["screenshot"]);
    f.cvars_i.insert("gl_overview".to_string(), 1);
    cl_screen_shot_f(&mut f, &mut s);
    assert_eq!(s.shotname, "overviews/de_dust2.bmp");
    assert_eq!(s.scrshot_action, ScrShotAction::MapShot);
    assert_eq!(s.envshot_vieworg, None);
}

#[test]
fn snapshot_variants() {
    let mut s = st();
    let mut f = Fake::new(&["snapshot"]);
    f.existing.insert("de_dust2_0000.bmp".to_string());
    cl_snap_shot_f(&mut f, &mut s);
    assert_eq!(f.direct, vec![true, false]);
    assert_eq!(s.shotname, "de_dust2_0001.bmp");
    assert_eq!(s.scrshot_action, ScrShotAction::Snapshot);
    assert_eq!(s.envshot_viewsize, 0);

    let mut s = st();
    let mut f = Fake::new(&["snapshot"]);
    f.cvars_i.insert("gl_overview".to_string(), 1);
    cl_snap_shot_f(&mut f, &mut s);
    assert_eq!(s.shotname, "overviews/de_dust2.bmp");
    assert_eq!(s.scrshot_action, ScrShotAction::MapShot);
    assert!(f.direct.is_empty()); // overview-ветка direct paths не трогает
}

#[test]
fn envsky_save_demo_shots() {
    let mut s = st();
    let mut f = Fake::new(&["envshot"]);
    cl_env_shot_f(&mut f, &mut s);
    assert_eq!(f.joined(), "Usage: envshot <shotname>\n");
    let mut f = Fake::new(&["envshot", "cube"]);
    cl_env_shot_f(&mut f, &mut s);
    assert_eq!((s.shotname.as_str(), s.scrshot_action), ("gfx/env/cube", ScrShotAction::EnvShot));
    assert_eq!(s.envshot_vieworg, None);

    let mut s = st();
    let mut f = Fake::new(&["skyshot", "sky1"]);
    cl_sky_shot_f(&mut f, &mut s);
    assert_eq!((s.shotname.as_str(), s.scrshot_action), ("gfx/env/sky1", ScrShotAction::SkyShot));
    let mut f = Fake::new(&["skyshot"]);
    cl_sky_shot_f(&mut f, &mut s);
    assert_eq!(f.joined(), "Usage: skyshot <shotname>\n");

    let mut s = st();
    let mut f = Fake::new(&["saveshot", "mysave"]);
    cl_save_shot_f(&mut f, &mut s);
    assert_eq!((s.shotname.as_str(), s.scrshot_action), ("save/mysave.bmp", ScrShotAction::SaveGame));
    let mut f = Fake::new(&["saveshot"]);
    cl_save_shot_f(&mut f, &mut s);
    assert_eq!(f.joined(), "Usage: saveshot <savename>\n");

    let mut s = st();
    let mut f = Fake::new(&["demoshot", "dm1"]);
    cl_demo_shot_f(&mut f, &mut s);
    assert_eq!((s.shotname.as_str(), s.scrshot_action), ("demos/dm1.bmp", ScrShotAction::DemoShot));
    let mut f = Fake::new(&["demoshot"]);
    cl_demo_shot_f(&mut f, &mut s);
    assert_eq!(f.joined(), "Usage: demoshot <demoname>\n");
}

#[test]
fn level_shot_matrix() {
    // не plaque-запрос — no-op
    let mut s = ClientCmdState::default();
    let mut f = Fake::new(&[]);
    cl_level_shot_f(&mut f, &mut s);
    assert_eq!(s.scrshot_action, ScrShotAction::Inactive);
    assert!(s.shotname.is_empty());

    // plaque + worldmodel, levelshot отсутствует (FILETIME_NOT_FOUND) -> Plaque
    let mut s = ClientCmdState { scrshot_request: ScrShotAction::Plaque, ..Default::default() };
    let mut f = Fake::new(&[]);
    f.world = Some("maps/de_dust2.bsp".to_string());
    cl_level_shot_f(&mut f, &mut s);
    assert_eq!(s.shotname, "levelshots/de_dust2_4x3.bmp");
    assert_eq!(s.scrshot_request, ScrShotAction::Inactive);
    assert_eq!(s.scrshot_action, ScrShotAction::Plaque);

    // plaque + worldmodel, levelshot новее bsp -> Inactive; widescreen 16x9
    let mut s = ClientCmdState { scrshot_request: ScrShotAction::Plaque, ..Default::default() };
    let mut f = Fake::new(&[]);
    f.world = Some("maps/de_dust2.bsp".to_string());
    f.widescreen = true;
    f.times.insert("maps/de_dust2.bsp".to_string(), 100);
    f.times.insert("levelshots/de_dust2_16x9.bmp".to_string(), 200);
    cl_level_shot_f(&mut f, &mut s);
    assert_eq!(s.shotname, "levelshots/de_dust2_16x9.bmp");
    assert_eq!(s.scrshot_action, ScrShotAction::Inactive);

    // plaque + demoplayback: bsp-ветка не используется, .dem старше -> Inactive при свежем шоте
    let mut s = ClientCmdState {
        scrshot_request: ScrShotAction::Plaque,
        demoplayback: true,
        demonum: 3,
        demoname: "match".to_string(),
        ..Default::default()
    };
    let mut f = Fake::new(&[]);
    f.times.insert("demos/match.dem".to_string(), 50);
    f.times.insert("levelshots/match_4x3.bmp".to_string(), 60);
    cl_level_shot_f(&mut f, &mut s);
    assert_eq!(s.shotname, "levelshots/match_4x3.bmp");
    assert_eq!(s.scrshot_action, ScrShotAction::Inactive);

    // plaque + ничего (нет демки, нет модели): ft1=ft2=0 -> Inactive
    let mut s = ClientCmdState { scrshot_request: ScrShotAction::Plaque, ..Default::default() };
    let mut f = Fake::new(&[]);
    cl_level_shot_f(&mut f, &mut s);
    assert_eq!(s.scrshot_action, ScrShotAction::Inactive);
    assert_eq!(s.scrshot_request, ScrShotAction::Inactive);
}

#[test]
fn delete_demo_and_setsky() {
    let s = ClientCmdState { demorecording: true, demoname: "rec".to_string(), ..Default::default() };
    let mut f = Fake::new(&["killdemo", "REC"]); // Q_stricmp
    cl_delete_demo_f(&mut f, &s);
    assert_eq!(f.joined(), "Can't delete REC - recording\n");
    assert!(f.deleted.is_empty());

    let mut f = Fake::new(&["killdemo", "old"]);
    cl_delete_demo_f(&mut f, &s);
    assert_eq!(f.deleted, vec!["demos/old.dem".to_string(), "demos/old.bmp".to_string()]);

    let mut f = Fake::new(&["killdemo"]);
    cl_delete_demo_f(&mut f, &s);
    assert_eq!(f.joined(), "Usage: killdemo <name>\n");
    let mut f = Fake::new(&["killdemo", "a", "b"]);
    cl_delete_demo_f(&mut f, &s);
    assert_eq!(f.joined(), "Usage: killdemo <name>\n");

    let mut f = Fake::new(&["skyname", "desert"]);
    cl_set_sky_f(&mut f);
    assert_eq!(f.sky, vec!["desert".to_string()]);
    let mut f = Fake::new(&["skyname"]);
    cl_set_sky_f(&mut f);
    assert_eq!(f.joined(), "Usage: skyname <shadername>\n");
}

#[test]
fn time_refresh_variants() {
    // не active — no-op
    let mut s = ClientCmdState::default();
    let mut f = Fake::new(&["timerefresh"]);
    scr_time_refresh_f(&mut f, &mut s);
    assert!(f.renders.is_empty() && f.msgs.is_empty());

    // argc==2 (noflip): один Begin/End, 128 рендеров
    let mut s = ClientCmdState::default();
    let mut f = Fake::new(&["timerefresh", "noflip"]);
    f.conn = ConnState::Active;
    f.clock = vec![0.0, 2.0];
    scr_time_refresh_f(&mut f, &mut s);
    assert_eq!(f.begins, vec![false]);
    assert_eq!(f.ends, 1);
    assert_eq!(f.renders.len(), 128);
    assert_eq!(f.renders[0].0[1], 0.0);
    assert!((f.renders[127].0[1] - 127.0 / 128.0 * 360.0).abs() < 1e-4);
    assert!((s.viewangles[1] - 127.0 / 128.0 * 360.0).abs() < 1e-4);
    assert_eq!(f.joined(), "2.000000 seconds (64.000000 fps)\n");

    // без аргумента: Begin/Render/End на каждый кадр
    let mut s = ClientCmdState::default();
    let mut f = Fake::new(&["timerefresh"]);
    f.conn = ConnState::Active;
    f.clock = vec![10.0, 11.0];
    scr_time_refresh_f(&mut f, &mut s);
    assert_eq!(f.begins.len(), 128);
    assert!(f.begins.iter().all(|&b| b));
    assert_eq!(f.ends, 128);
    assert_eq!(f.joined(), "1.000000 seconds (128.000000 fps)\n");
}

#[test]
fn viewpos_and_register() {
    let s = ClientCmdState { vieworg: [1.5, -2.0, 3.25], viewangles: [0.0, 90.0, 0.0], ..Default::default() };
    let mut f = Fake::new(&["viewpos"]);
    scr_viewpos_f(&mut f, &s);
    assert_eq!(f.joined(), "org ( 1.5 -2 3.25 )\nang ( 0 90 0 )\n");

    let mut f = Fake::new(&[]);
    register_all(&mut f);
    assert_eq!(f.registered.len(), 14);
    let names: Vec<&str> = f.registered.iter().map(|r| r.0.as_str()).collect();
    for expect in ["cd", "mp3", "killdemo", "movie", "screenshot", "snapshot", "envshot", "skyshot", "levelshot", "saveshot", "demoshot", "timerefresh", "skyname", "viewpos"] {
        assert!(names.contains(&expect), "missing {expect}");
    }
    assert!(f.registered.iter().all(|r| !r.1.is_empty()));
    assert_eq!(COMMANDS.len(), 14);
}
