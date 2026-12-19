//! Порт `xash3d/engine/client/cl_cmds.c` — client console commands.
//!
//! Глобалы движка (`cls`/`cl`/`clgame`/`glState`, `Cmd_*`, `Msg`, cvar, FS,
//! audio, render) вынесены в трейты [`CmdEngine`]/[`ClientHost`] и структуру
//! [`ClientCmdState`]. Один объект движка реализует оба трейта (`E: CmdEngine + ClientHost`),
//! вся логика обработчиков — реальная, поверх трейтов.
//! Типы, дублирующие заголовки движка, помечены `dedup`.

/// dedup: `MAX_CDTRACKS` (client.h).
pub const MAX_CDTRACKS: usize = 32;
/// dedup: `(size_t)-1` — FS_FileTime для отсутствующего файла.
pub const FILETIME_NOT_FOUND: u64 = u64::MAX;

/// dedup: `connstate_t` (client.h).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ConnState {
    #[default]
    Uninitialized,
    Disconnected,
    Connecting,
    Connected,
    Active, // ca_active
    Cinematic,
}

/// dedup: `scrshot_t` (client.h).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ScrShotAction {
    #[default]
    Inactive, // scrshot_inactive
    Normal,   // scrshot_normal
    Snapshot, // scrshot_snapshot
    Plaque,   // scrshot_plaque
    SaveGame, // scrshot_savegame
    DemoShot, // scrshot_demoshot
    EnvShot,  // scrshot_envshot
    SkyShot,  // scrshot_skyshot
    MapShot,  // scrshot_mapshot
}

/// dedup: минимальное подмножество `cls`/`cl.refdef` (client.h), нужное этому файлу.
#[derive(Debug, Clone, Default)]
pub struct ClientCmdState {
    pub shotname: String,
    pub scrshot_action: ScrShotAction,
    pub scrshot_request: ScrShotAction,
    pub envshot_vieworg: Option<[f32; 3]>, // NULL = нет кастомного вью
    pub envshot_viewsize: i32,
    pub demoplayback: bool,
    pub demorecording: bool,
    pub demonum: i32,
    pub demoname: String,
    pub vieworg: [f32; 3],    // cl.refdef.vieworg
    pub viewangles: [f32; 3], // cl.refdef.viewangles
}

/// Статическое состояние `CL_PlayCDTrack_f` (function-local static в C).
#[derive(Debug, Clone, Copy)]
pub struct CdTrackState {
    pub track: i32,
    pub paused: bool,
    pub looped: bool,
    pub enabled: bool,
}
impl Default for CdTrackState {
    fn default() -> Self {
        CdTrackState { track: 0, paused: false, looped: false, enabled: true }
    }
}

/// Консольный движок: доступ к аргументам, сообщения, cvar, регистрация команд.
pub trait CmdEngine {
    fn argc(&self) -> i32;
    /// `Cmd_Argv`: вне диапазона — пустая строка.
    fn argv(&self, index: i32) -> String;
    fn msg(&mut self, text: &str);
    /// `MsgDev(D_ERROR, ...)`.
    fn msg_dev_error(&mut self, text: &str);
    fn cvar_int(&self, name: &str) -> i32;
    /// `Cvar_VariableValue`.
    fn cvar_float(&self, name: &str) -> f32;
    /// `Cmd_AddCommand(name, ..., description)`.
    fn register(&mut self, name: &str, description: &str);
}

/// Сервисы клиента/движка, используемые обработчиками.
pub trait ClientHost {
    fn conn_state(&self) -> ConnState;
    fn mapname(&self) -> &str;
    /// `clgame.cdtracks[0..MAX_CDTRACKS]`; пустая строка = трек не задан.
    fn cdtracks(&self) -> &[String];
    fn play_cinematic(&mut self, path: &str);
    /// `S_StartBackgroundTrack(track, loop_track, 0)`.
    fn start_background_track(&mut self, track: &str, loop_track: Option<&str>);
    fn stream_set_pause(&mut self, paused: bool);
    fn stop_background_track(&mut self);
    fn file_exists(&self, path: &str, use_game: bool) -> bool;
    /// `FS_FileTime`; отсутствующий файл — [`FILETIME_NOT_FOUND`].
    fn file_time(&self, path: &str, use_game: bool) -> u64;
    fn delete_file(&mut self, path: &str);
    fn allow_direct_paths(&mut self, allow: bool);
    fn setup_sky(&mut self, shadername: &str);
    fn double_time(&self) -> f64;
    fn begin_frame(&mut self, flip: bool);
    /// `R_RenderFrame(&cl.refdef, hud)` — refdef передаётся значениями углов.
    fn render_frame(&mut self, viewangles: [f32; 3], hud: bool);
    fn end_frame(&mut self);
    fn wide_screen(&self) -> bool;
    /// `cl.worldmodel->name`: `None` = модели/имени нет.
    fn worldmodel_name(&self) -> Option<&str>;
}

/// Команды файла при регистрации (cl_main.c / cl_scrn.c, дословно).
pub const COMMANDS: &[(&str, &str)] = &[
    ("cd", "play cd-track (not real cd-player of course)"),
    ("mp3", "mp3 command"),
    ("killdemo", "delete a specified demo file and demoshot"),
    ("movie", "play a movie"),
    ("screenshot", "takes a screenshot of the next rendered frame"),
    ("snapshot", "takes a snapshot of the next rendered frame"),
    ("envshot", "takes a six-sides cubemap shot with specified name"),
    ("skyshot", "takes a six-sides envmap (skybox) shot with specified name"),
    ("levelshot", "same as \"screenshot\", used to create plaque images"),
    ("saveshot", "used to create save previews with LoadGame menu"),
    ("demoshot", "used to create demo previews with PlayDemo menu"),
    ("timerefresh", "turn quickly and print rendering statistcs"),
    ("skyname", "set new skybox by basename"),
    ("viewpos", "prints current player origin"),
];

/// Регистрация всех команд этого файла в движке.
pub fn register_all<E: CmdEngine>(e: &mut E) {
    for &(name, desc) in COMMANDS {
        e.register(name, desc);
    }
}

/// dedup: `Q_atoi` (crtlib.c, обёртка над `atoi`).
pub fn q_atoi(s: &str) -> i32 {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() && (b[i] as char).is_whitespace() {
        i += 1;
    }
    let mut neg = false;
    if i < b.len() && (b[i] == b'-' || b[i] == b'+') {
        neg = b[i] == b'-';
        i += 1;
    }
    let mut v: i64 = 0;
    while i < b.len() && b[i].is_ascii_digit() {
        v = v * 10 + (b[i] - b'0') as i64;
        i += 1;
    }
    if neg {
        v = -v;
    }
    v.clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

/// dedup: `bound(min, val, max)` (crtlib).
pub fn bound_i32(min: i32, val: i32, max: i32) -> i32 {
    val.clamp(min, max)
}

// ---------------------------------------------------------------- handlers

/// `CL_PlayVideo_f` — `movie <moviename> [full]`
pub fn cl_play_video_f<E: CmdEngine + ClientHost>(e: &mut E) {
    if e.argc() != 2 && e.argc() != 3 {
        e.msg("movie <moviename> [full]\n");
        return;
    }
    if e.conn_state() == ConnState::Active {
        e.msg("Can't play movie while connected to a server.\nPlease disconnect first.\n");
        return;
    }
    match e.argc() {
        2 => {
            let path = format!("media/{}.avi", e.argv(1));
            e.play_cinematic(&path);
        }
        _ => {
            // 3: sequenced cinematics used this — путь как есть
            let path = e.argv(1);
            e.play_cinematic(&path);
        }
    }
}

/// `CL_PlayCDTrack_f` — эмуляция audio-cd. Статика — в параметре `cd`.
pub fn cl_play_cd_track_f<E: CmdEngine + ClientHost>(e: &mut E, cd: &mut CdTrackState) {
    if e.argc() < 2 {
        return;
    }
    let command = e.argv(1);
    if !cd.enabled && !command.eq_ignore_ascii_case("on") {
        return; // CD-player is disabled
    }
    if command.eq_ignore_ascii_case("play") {
        let track = bound_i32(1, q_atoi(&e.argv(2)), MAX_CDTRACKS as i32);
        let name = e.cdtracks().get((track - 1) as usize).cloned().unwrap_or_default();
        e.start_background_track(&name, None);
        cd.track = track;
        cd.paused = false;
        cd.looped = false;
    } else if command.eq_ignore_ascii_case("loop") {
        let track = bound_i32(1, q_atoi(&e.argv(2)), MAX_CDTRACKS as i32);
        let name = e.cdtracks().get((track - 1) as usize).cloned().unwrap_or_default();
        e.start_background_track(&name, Some(&name));
        cd.track = track;
        cd.paused = false;
        cd.looped = true;
    } else if command.eq_ignore_ascii_case("pause") {
        e.stream_set_pause(true);
        cd.paused = true;
    } else if command.eq_ignore_ascii_case("resume") {
        e.stream_set_pause(false);
        cd.paused = false;
    } else if command.eq_ignore_ascii_case("stop") {
        e.stop_background_track();
        cd.paused = false;
        cd.looped = false;
        cd.track = 0;
    } else if command.eq_ignore_ascii_case("on") {
        cd.enabled = true;
    } else if command.eq_ignore_ascii_case("off") {
        cd.enabled = false;
    } else if command.eq_ignore_ascii_case("info") {
        let max_track = e.cdtracks().iter().filter(|t| !t.is_empty()).count();
        e.msg(&format!("{} tracks\n", max_track));
        if cd.track != 0 {
            if cd.paused {
                e.msg(&format!("Paused {} track {}\n", if cd.looped { "looping" } else { "playing" }, cd.track));
            } else {
                e.msg(&format!("Currently {} track {}\n", if cd.looped { "looping" } else { "playing" }, cd.track));
            }
        }
        let vol = e.cvar_float("MP3Volume");
        e.msg(&format!("Volume is {:.6}\n", vol));
    } else {
        e.msg(&format!("cd: unknown command {}\n", command));
    }
}

/// `CL_MP3Command_f` — `mp3 play|playfile|loop|loopfile|stop <track>`
pub fn cl_mp3_command_f<E: CmdEngine + ClientHost>(e: &mut E) {
    if e.argc() < 2 {
        return;
    }
    let command = e.argv(1);
    let track = e.argv(2);
    if command.eq_ignore_ascii_case("play") || command.eq_ignore_ascii_case("playfile") {
        e.start_background_track(&track, None);
    } else if command.eq_ignore_ascii_case("loop") || command.eq_ignore_ascii_case("loopfile") {
        e.start_background_track(&track, Some(&track));
    } else if command.eq_ignore_ascii_case("stop") {
        e.stop_background_track();
    }
    // неизвестная подкоманда — молча (как в C)
}

/// `CL_ScreenshotGetName`
pub fn cl_screenshot_get_name(lastnum: i32, mapname: &str, filename: &mut String) {
    if lastnum < 0 || lastnum > 9999 {
        *filename = format!("scrshots/{}/!error.bmp", mapname);
        return;
    }
    *filename = format!("scrshots/{}_shot{:04}.bmp", mapname, lastnum);
}

/// `CL_SnapshotGetName`: при ошибке `filename` не трогается.
pub fn cl_snapshot_get_name<E: CmdEngine + ClientHost>(e: &mut E, lastnum: i32, mapname: &str, filename: &mut String) -> bool {
    if lastnum < 0 || lastnum > 9999 {
        e.msg_dev_error("unable to write snapshot\n");
        e.allow_direct_paths(false);
        false
    } else {
        *filename = format!("{}_{:04}.bmp", mapname, lastnum);
        true
    }
}

/// `CL_ScreenShot_f` — обычный скриншот.
pub fn cl_screen_shot_f<E: CmdEngine + ClientHost>(e: &mut E, state: &mut ClientCmdState) {
    if e.cvar_int("gl_overview") == 1 {
        let mapname = e.mapname().to_owned();
        state.shotname = format!("overviews/{}.bmp", mapname);
        state.scrshot_action = ScrShotAction::MapShot;
    } else {
        let mapname = e.mapname().to_owned();
        let mut checkname = String::new();
        for i in 0..9999 {
            cl_screenshot_get_name(i, &mapname, &mut checkname);
            if !e.file_exists(&checkname, false) {
                break;
            }
        }
        state.shotname = checkname;
        state.scrshot_action = ScrShotAction::Normal;
    }
    state.envshot_vieworg = None;
    state.envshot_viewsize = 0;
}

/// `CL_SnapShot_f` — скриншот в корень (direct paths).
pub fn cl_snap_shot_f<E: CmdEngine + ClientHost>(e: &mut E, state: &mut ClientCmdState) {
    if e.cvar_int("gl_overview") == 1 {
        let mapname = e.mapname().to_owned();
        state.shotname = format!("overviews/{}.bmp", mapname);
        state.scrshot_action = ScrShotAction::MapShot;
    } else {
        let mapname = e.mapname().to_owned();
        e.allow_direct_paths(true);
        let mut checkname = String::new();
        for i in 0..9999 {
            if !cl_snapshot_get_name(e, i, &mapname, &mut checkname) {
                return; // no namespace
            }
            if !e.file_exists(&checkname, false) {
                break;
            }
        }
        e.allow_direct_paths(false);
        state.shotname = checkname;
        state.scrshot_action = ScrShotAction::Snapshot;
    }
    state.envshot_vieworg = None;
    state.envshot_viewsize = 0;
}

/// `CL_EnvShot_f` — `envshot <shotname>`
pub fn cl_env_shot_f<E: CmdEngine>(e: &mut E, state: &mut ClientCmdState) {
    if e.argc() < 2 {
        e.msg("Usage: envshot <shotname>\n");
        return;
    }
    state.shotname = format!("gfx/env/{}", e.argv(1));
    state.scrshot_action = ScrShotAction::EnvShot;
    state.envshot_vieworg = None;
    state.envshot_viewsize = 0;
}

/// `CL_SkyShot_f` — `skyshot <shotname>`
pub fn cl_sky_shot_f<E: CmdEngine>(e: &mut E, state: &mut ClientCmdState) {
    if e.argc() < 2 {
        e.msg("Usage: skyshot <shotname>\n");
        return;
    }
    state.shotname = format!("gfx/env/{}", e.argv(1));
    state.scrshot_action = ScrShotAction::SkyShot;
    state.envshot_vieworg = None;
    state.envshot_viewsize = 0;
}

/// `CL_LevelShot_f` — splash logo while map is loading. Командой не пользуется.
pub fn cl_level_shot_f<H: ClientHost>(e: &mut H, state: &mut ClientCmdState) {
    if state.scrshot_request != ScrShotAction::Plaque {
        return;
    }
    state.scrshot_request = ScrShotAction::Inactive;
    let (ft1, ft2);
    if state.demoplayback && state.demonum != -1 {
        let aspect = if e.wide_screen() { "16x9" } else { "4x3" };
        state.shotname = format!("levelshots/{}_{}.bmp", state.demoname, aspect);
        let filename = format!("demos/{}.dem", state.demoname);
        let shot = state.shotname.clone();
        ft1 = e.file_time(&filename, false);
        ft2 = e.file_time(&shot, true);
    } else if let Some(world_name) = e.worldmodel_name().map(|s| s.to_owned()) {
        let aspect = if e.wide_screen() { "16x9" } else { "4x3" };
        let mapname = e.mapname().to_owned();
        state.shotname = format!("levelshots/{}_{}.bmp", mapname, aspect);
        let shot = state.shotname.clone();
        ft1 = e.file_time(&world_name, false);
        ft2 = e.file_time(&shot, true);
    } else {
        ft1 = 0;
        ft2 = 0;
    }
    // missing levelshot or level newer than levelshot
    state.scrshot_action = if ft2 == FILETIME_NOT_FOUND || ft1 > ft2 {
        ScrShotAction::Plaque
    } else {
        ScrShotAction::Inactive
    };
}

/// `CL_SaveShot_f` — `saveshot <savename>`
pub fn cl_save_shot_f<E: CmdEngine>(e: &mut E, state: &mut ClientCmdState) {
    if e.argc() < 2 {
        e.msg("Usage: saveshot <savename>\n");
        return;
    }
    state.shotname = format!("save/{}.bmp", e.argv(1));
    state.scrshot_action = ScrShotAction::SaveGame;
}

/// `CL_DemoShot_f` — `demoshot <demoname>`
pub fn cl_demo_shot_f<E: CmdEngine>(e: &mut E, state: &mut ClientCmdState) {
    if e.argc() < 2 {
        e.msg("Usage: demoshot <demoname>\n");
        return;
    }
    state.shotname = format!("demos/{}.bmp", e.argv(1));
    state.scrshot_action = ScrShotAction::DemoShot;
}

/// `CL_DeleteDemo_f` — `killdemo <name>`
pub fn cl_delete_demo_f<E: CmdEngine + ClientHost>(e: &mut E, state: &ClientCmdState) {
    if e.argc() != 2 {
        e.msg("Usage: killdemo <name>\n");
        return;
    }
    let name = e.argv(1);
    if state.demorecording && state.demoname.eq_ignore_ascii_case(&name) {
        e.msg(&format!("Can't delete {} - recording\n", name));
        return;
    }
    e.delete_file(&format!("demos/{}.dem", name));
    e.delete_file(&format!("demos/{}.bmp", name));
}

/// `CL_SetSky_f` — `skyname <shadername>`
pub fn cl_set_sky_f<E: CmdEngine + ClientHost>(e: &mut E) {
    if e.argc() < 2 {
        e.msg("Usage: skyname <shadername>\n");
        return;
    }
    let name = e.argv(1);
    e.setup_sky(&name);
}

/// `SCR_TimeRefresh_f` — `timerefresh [noflip]`
pub fn scr_time_refresh_f<E: CmdEngine + ClientHost>(e: &mut E, state: &mut ClientCmdState) {
    if e.conn_state() != ConnState::Active {
        return;
    }
    let start = e.double_time();
    if e.argc() == 2 {
        // run without page flipping
        e.begin_frame(false);
        for i in 0..128 {
            state.viewangles[1] = i as f32 / 128.0 * 360.0;
            let va = state.viewangles;
            e.render_frame(va, true);
        }
        e.end_frame();
    } else {
        for i in 0..128 {
            state.viewangles[1] = i as f32 / 128.0 * 360.0;
            let va = state.viewangles;
            e.begin_frame(true);
            e.render_frame(va, true);
            e.end_frame();
        }
    }
    let stop = e.double_time();
    let time = stop - start;
    e.msg(&format!("{:.6} seconds ({:.6} fps)\n", time, 128.0 / time));
}

/// `SCR_Viewpos_f` — `viewpos`
pub fn scr_viewpos_f<E: CmdEngine>(e: &mut E, state: &ClientCmdState) {
    let o = state.vieworg;
    e.msg(&format!("org ( {} {} {} )\n", o[0], o[1], o[2]));
    let a = state.viewangles;
    e.msg(&format!("ang ( {} {} {} )\n", a[0], a[1], a[2]));
}
