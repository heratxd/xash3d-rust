//! Интеграционные тесты порта cl_video.c на фейковых Host/Avi/FS.

use std::collections::HashMap;
use w3_b002::*;

// ---------- фейки ----------

#[derive(Debug, Default)]
struct FakeHost {
    gamma: f32,
    log: Vec<String>,
    inserted: Vec<String>,
    draws: Vec<(f32, f32, f32, f32, i32, i32, Option<Vec<u8>>, bool)>,
    warns: Vec<String>,
    errors: Vec<String>,
    ui_visible: bool,
    gl_init: bool,
    real_frametime: f32,
    developer: i32,
    sv_active: bool,
    nointro: bool,
    width: f32,
    height: f32,
    key_dest: i32,
    menu: bool,
}
impl FakeHost {
    fn new() -> Self {
        FakeHost {
            gamma: 1.0,
            gl_init: true,
            width: 640.0,
            height: 480.0,
            ..Default::default()
        }
    }
}
impl CinematicHost for FakeHost {
    fn vid_gamma(&self) -> f32 {
        self.gamma
    }
    fn stop_all_sounds(&mut self) {
        self.log.push("stop_all_sounds".into());
    }
    fn start_streaming(&mut self) {
        self.log.push("start_streaming".into());
    }
    fn stop_streaming(&mut self) {
        self.log.push("stop_streaming".into());
    }
    fn insert_text(&mut self, text: &str) {
        self.inserted.push(text.to_string());
    }
    fn set_active_menu(&mut self, active: bool) {
        self.menu = active;
        self.log.push(format!("menu={}", active));
    }
    fn ui_is_visible(&self) -> bool {
        self.ui_visible
    }
    fn gl_initialized(&self) -> bool {
        self.gl_init
    }
    fn set_key_dest(&mut self, dest: i32) {
        self.key_dest = dest;
    }
    fn real_frametime(&self) -> f32 {
        self.real_frametime
    }
    fn scr_width(&self) -> f32 {
        self.width
    }
    fn scr_height(&self) -> f32 {
        self.height
    }
    fn draw_stretch_raw(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        cols: i32,
        rows: i32,
        data: Option<&[u8]>,
        dirty: bool,
    ) {
        self.draws
            .push((x, y, w, h, cols, rows, data.map(|d| d.to_vec()), dirty));
    }
    fn check_parm(&self, name: &str) -> bool {
        self.nointro && name == "-nointro"
    }
    fn developer(&self) -> i32 {
        self.developer
    }
    fn sv_active(&self) -> bool {
        self.sv_active
    }
    fn msg_dev_warn(&mut self, text: &str) {
        self.warns.push(text.to_string());
    }
    fn msg_dev_error(&mut self, text: &str) {
        self.errors.push(text.to_string());
    }
}

#[derive(Debug)]
struct FakeAvi {
    active: bool,
    info: Option<(i64, i64, f32)>,
    audio: bool,
    audio_loop_start: i32,
    frame_number: i64,
    frame: Vec<u8>,
    audio_chunk_ret: i64,
    log: Vec<String>,
    closed: Vec<Option<MovieSlot>>,
    opened: Vec<(Option<MovieSlot>, Option<String>, bool, bool, bool)>,
    audio_offsets: Vec<i64>,
}
impl Default for FakeAvi {
    fn default() -> Self {
        FakeAvi {
            active: false,
            info: None,
            audio: false,
            audio_loop_start: 0,
            frame_number: 0,
            frame: vec![9, 8, 7],
            audio_chunk_ret: 0,
            log: Vec::new(),
            closed: Vec::new(),
            opened: Vec::new(),
            audio_offsets: Vec::new(),
        }
    }
}
impl AviCodec for FakeAvi {
    fn avi_initialize(&mut self) -> bool {
        self.log.push("initialize".into());
        true
    }
    fn avi_shutdown(&mut self) {
        self.log.push("shutdown".into());
    }
    fn avi_get_state(&mut self, num: i32) -> MovieSlot {
        num as MovieSlot
    }
    fn avi_open_video(
        &mut self,
        slot: Option<MovieSlot>,
        filename: Option<&str>,
        load_audio: bool,
        ignore_hwgamma: bool,
        quiet: bool,
    ) {
        self.opened.push((
            slot,
            filename.map(|s| s.to_string()),
            load_audio,
            ignore_hwgamma,
            quiet,
        ));
    }
    fn avi_close_video(&mut self, slot: Option<MovieSlot>) {
        self.closed.push(slot);
    }
    fn avi_is_active(&mut self, _slot: Option<MovieSlot>) -> bool {
        self.active
    }
    fn avi_get_video_info(&mut self, _slot: Option<MovieSlot>) -> Option<(i64, i64, f32)> {
        self.info
    }
    fn avi_get_audio_info(&mut self, _slot: Option<MovieSlot>, snd_info: &mut WavData) -> bool {
        if self.audio {
            snd_info.loop_start = self.audio_loop_start;
        }
        self.audio
    }
    fn avi_get_video_frame_number(&mut self, _slot: Option<MovieSlot>, _time: f32) -> i64 {
        self.frame_number
    }
    fn avi_get_video_frame(&mut self, _slot: Option<MovieSlot>, _frame: i64) -> Option<Vec<u8>> {
        Some(self.frame.clone())
    }
    fn avi_get_audio_chunk(
        &mut self,
        _slot: Option<MovieSlot>,
        _audiodata: &mut [u8],
        offset: i64,
        _length: i64,
    ) -> i64 {
        self.audio_offsets.push(offset);
        self.audio_chunk_ret
    }
}

#[derive(Debug, Default)]
struct FakeFs {
    files: HashMap<String, Vec<u8>>,
    disk: HashMap<String, String>,
    write_ok: bool,
    written: Vec<(String, String)>,
}
impl ByteSource for FakeFs {
    fn file_exists(&self, path: &str) -> bool {
        self.files.contains_key(path)
    }
    fn load_file(&self, path: &str) -> Option<Vec<u8>> {
        self.files.get(path).cloned()
    }
    fn disk_path(&self, path: &str) -> Option<String> {
        self.disk.get(path).cloned()
    }
    fn write_text_file(&mut self, path: &str, contents: &str) -> bool {
        self.written.push((path.to_string(), contents.to_string()));
        if self.write_ok {
            self.files
                .insert(path.to_string(), contents.as_bytes().to_vec());
        }
        self.write_ok
    }
}

fn cls_with(movies: &[&str], movienum: i32, demonum: i32) -> ClsState {
    let mut cls = ClsState::default();
    cls.movies = std::array::from_fn(|i| movies.get(i).map(|s| s.to_string()).unwrap_or_default());
    cls.movienum = movienum;
    cls.demonum = demonum;
    cls
}

// ---------- gamma ----------

#[test]
fn gamma_identity_clamp_and_curve() {
    let mut t = [0u8; 256];
    rebuild_gamma_table(&mut t, 1.0);
    assert_eq!(t[0], 0);
    assert_eq!(t[128], 128);
    assert_eq!(t[255], 255);

    // vid_gamma вне [0.5, 2.3] обрезан bound'ом
    let mut hi = [0u8; 256];
    rebuild_gamma_table(&mut hi, 10.0);
    let mut g23 = [0u8; 256];
    rebuild_gamma_table(&mut g23, 2.3);
    assert_eq!(hi, g23);
    assert_eq!(hi[255], 255);

    let mut lo = [0u8; 256];
    rebuild_gamma_table(&mut lo, 0.0);
    let mut g05 = [0u8; 256];
    rebuild_gamma_table(&mut g05, 0.5);
    assert_eq!(lo, g05);

    // g=2: (128/255)^2*255 = 64.25 -> 64 (усечение)
    let mut t2 = [0u8; 256];
    rebuild_gamma_table(&mut t2, 2.0);
    assert_eq!(t2[128], 64);
}

// ---------- NextMovie / playlist ----------

#[test]
fn next_movie_minus_one_and_empty() {
    let mut p = CinematicPlayer::default();
    let mut host = FakeHost::new();
    let mut avi = FakeAvi::default();

    let mut cls = cls_with(&["media/valve.avi"], -1, -1);
    assert!(!p.scr_next_movie(&mut cls, &mut host, &mut avi));
    assert_eq!(cls.movienum, -1);
    assert!(host.log.contains(&"stop_all_sounds".to_string())); // безусловно

    let mut cls = cls_with(&[""], 0, -1);
    assert!(!p.scr_next_movie(&mut cls, &mut host, &mut avi));
    assert_eq!(cls.movienum, -1);
    assert!(host.inserted.is_empty());
}

#[test]
fn next_movie_advances_and_inserts_full() {
    let mut p = CinematicPlayer::default();
    let mut host = FakeHost::new();
    let mut avi = FakeAvi::default();
    // state не cinematic -> StopCinematic внутри ничего не закрывает
    let mut cls = cls_with(&["media/sierra.avi", "media/valve.avi"], 0, -1);
    assert!(p.scr_next_movie(&mut cls, &mut host, &mut avi));
    assert_eq!(host.inserted, vec!["movie media/sierra.avi full\n"]);
    assert_eq!(cls.movienum, 1);
    assert!(p.scr_next_movie(&mut cls, &mut host, &mut avi));
    assert_eq!(host.inserted[1], "movie media/valve.avi full\n");
    assert_eq!(cls.movienum, 2);
    // дальше пусто -> -1/false
    assert!(!p.scr_next_movie(&mut cls, &mut host, &mut avi));
    assert_eq!(cls.movienum, -1);
}

#[test]
fn create_startup_vids_content() {
    let mut fs = FakeFs {
        write_ok: true,
        ..Default::default()
    };
    scr_create_startup_vids(&mut fs);
    assert_eq!(fs.written.len(), 1);
    assert_eq!(fs.written[0].0, "media/StartupVids.txt");
    assert_eq!(fs.written[0].1, "media/sierra.avi\nmedia/valve.avi\n");
}

#[test]
fn check_startup_vids_gates() {
    // -nointro
    let mut p = CinematicPlayer::default();
    let mut host = FakeHost::new();
    host.nointro = true;
    let mut avi = FakeAvi::default();
    let mut fs = FakeFs::default();
    let mut cls = cls_with(&[], 3, -1);
    p.scr_check_startup_vids(&mut cls, &mut host, &mut avi, &mut fs);
    assert_eq!(cls.movienum, -1);
    assert!(fs.written.is_empty());

    // developer >= 2
    let mut host = FakeHost::new();
    host.developer = 2;
    let mut fs = FakeFs::default();
    let mut cls = cls_with(&[], 3, -1);
    p.scr_check_startup_vids(&mut cls, &mut host, &mut avi, &mut fs);
    assert_eq!(cls.movienum, -1);

    // demonum != -1
    let mut host = FakeHost::new();
    let mut fs = FakeFs::default();
    let mut cls = cls_with(&[], 3, 0);
    p.scr_check_startup_vids(&mut cls, &mut host, &mut avi, &mut fs);
    assert_eq!(cls.movienum, -1);
}

#[test]
fn check_startup_vids_creates_parses_and_starts() {
    let mut p = CinematicPlayer::default();
    let mut host = FakeHost::new();
    let mut avi = FakeAvi::default();
    // файла нет -> создаётся дефолтный, парсится, преимущество: movienum!= -1
    let mut fs = FakeFs {
        write_ok: true,
        ..Default::default()
    };
    let mut cls = cls_with(&[], 7, -1);
    p.scr_check_startup_vids(&mut cls, &mut host, &mut avi, &mut fs);
    assert_eq!(fs.written.len(), 1);
    assert_eq!(cls.movies[0], "media/sierra.avi");
    assert_eq!(cls.movies[1], "media/valve.avi");
    assert_eq!(host.inserted, vec!["movie media/sierra.avi full\n"]);
    assert_eq!(cls.movienum, 1);
}

#[test]
fn check_startup_vids_sv_active_and_load_fail_quirks() {
    let mut p = CinematicPlayer::default();
    let mut avi = FakeAvi::default();

    // SV активен -> else-ветка: movienum=-1, вставки нет (но парсинг был)
    let mut host = FakeHost::new();
    host.sv_active = true;
    let mut fs = FakeFs {
        write_ok: true,
        ..Default::default()
    };
    let mut cls = cls_with(&[], 7, -1);
    p.scr_check_startup_vids(&mut cls, &mut host, &mut avi, &mut fs);
    assert_eq!(cls.movies[0], "media/sierra.avi");
    assert_eq!(cls.movienum, -1);
    assert!(host.inserted.is_empty());

    // load_file упал (файл "есть", load в фейке тем же путём — эмулируем
    // отсутствующей записью при write_ok=false): Create не помог,
    // movienum НЕ тронут (квирк C раннего return)
    let mut host = FakeHost::new();
    let mut fs = FakeFs {
        write_ok: false,
        ..Default::default()
    };
    let mut cls = cls_with(&[], 3, -1);
    p.scr_check_startup_vids(&mut cls, &mut host, &mut avi, &mut fs);
    assert_eq!(cls.movienum, 3);
}

#[test]
fn check_startup_vids_max_warning_and_comment_tokens() {
    let mut p = CinematicPlayer::default();
    let mut host = FakeHost::new();
    host.sv_active = true; // чтобы не дёргать NextMovie
    let mut avi = FakeAvi::default();
    let body = "// comment\nm0.avi m1.avi\nm2.avi\nm3.avi m4.avi m5.avi\nm6.avi m7.avi m8.avi\n";
    let mut fs = FakeFs::default();
    fs.files
        .insert(STARTUP_VIDS_PATH.into(), body.as_bytes().to_vec());
    let mut cls = cls_with(&[], -1, -1);
    p.scr_check_startup_vids(&mut cls, &mut host, &mut avi, &mut fs);
    for i in 0..8 {
        assert_eq!(cls.movies[i], format!("m{}.avi", i));
    }
    assert_eq!(host.warns.len(), 1);
    assert_eq!(
        host.warns[0],
        "Host_StartMovies: max 8 movies in StartupVids\n"
    );
}

// ---------- Run / Draw ----------

#[test]
fn run_cinematic_gates_time_and_finish() {
    let mut p = CinematicPlayer::default();
    let mut host = FakeHost::new();
    host.real_frametime = 0.5;
    let mut avi = FakeAvi {
        active: true,
        frame_number: 42,
        ..Default::default()
    };
    let mut cls = cls_with(&["media/valve.avi"], 0, -1);

    // не cinematic — noop
    p.scr_run_cinematic(&mut cls, &mut host, &mut avi);
    assert_eq!(p.cin_time, 0.0);

    cls.state = ConnState::Cinematic;
    p.video_duration = 10.0;
    p.scr_run_cinematic(&mut cls, &mut host, &mut avi);
    assert_eq!(p.cin_time, 0.5);
    assert_eq!(p.cin_frame, 42);

    // неактивный кодек — noop (время не идёт)
    avi.active = false;
    p.scr_run_cinematic(&mut cls, &mut host, &mut avi);
    assert_eq!(p.cin_time, 0.5);
    avi.active = true;

    // финиш: cin_time > duration + 0.1 -> NextMovie (insert valve, стоп)
    p.video_duration = 0.55;
    p.scr_run_cinematic(&mut cls, &mut host, &mut avi);
    assert_eq!(host.inserted, vec!["movie media/valve.avi full\n"]);
    assert_eq!(cls.state, ConnState::Disconnected); // StopCinematic внутри NextMovie
}

#[test]
fn run_cinematic_ui_visible_branch() {
    let mut p = CinematicPlayer::default();
    let mut host = FakeHost::new();
    host.ui_visible = true;
    let mut avi = FakeAvi {
        active: true,
        ..Default::default()
    };
    let mut cls = cls_with(&["media/valve.avi"], 2, -1);
    cls.state = ConnState::Cinematic;
    cls.serveradr.port = 1234;
    p.cin_time = 3.0;
    p.scr_run_cinematic(&mut cls, &mut host, &mut avi);
    assert_eq!(avi.closed.len(), 1);
    assert_eq!(cls.state, ConnState::Disconnected);
    assert_eq!(cls.serveradr, NetAdr::default());
    assert_eq!(host.key_dest, KEY_MENU);
    assert!(host.log.contains(&"stop_streaming".to_string()));
    assert_eq!(cls.movienum, -1);
    assert_eq!(p.cin_time, 0.0);
}

#[test]
fn draw_cinematic_redraw_only_on_frame_change() {
    let mut p = CinematicPlayer::default();
    p.xres = 320;
    p.yres = 240;
    p.cin_time = 1.0;
    let mut host = FakeHost::new();
    let mut avi = FakeAvi::default();

    assert!(p.scr_draw_cinematic(&mut host, &mut avi));
    assert_eq!(host.draws.len(), 1);
    let d = &host.draws[0];
    assert_eq!((d.2, d.3, d.4, d.5), (640.0, 480.0, 320, 240));
    assert_eq!(d.6, Some(vec![9, 8, 7]));
    assert!(d.7); // dirty

    // тот же кадр: data=None, dirty=false, но true возвращается
    assert!(p.scr_draw_cinematic(&mut host, &mut avi));
    let d = &host.draws[1];
    assert_eq!(d.6, None);
    assert!(!d.7);

    // cin_time==0 / gl не инициализирован — false без отрисовки
    p.cin_time = 0.0;
    assert!(!p.scr_draw_cinematic(&mut host, &mut avi));
    p.cin_time = 1.0;
    host.gl_init = false;
    assert!(!p.scr_draw_cinematic(&mut host, &mut avi));
}

// ---------- Play / Stop / audio ----------

#[test]
fn play_cinematic_packfile_and_inactive_paths() {
    let mut p = CinematicPlayer::default();
    let mut host = FakeHost::new();
    let mut avi = FakeAvi::default();
    let mut fs = FakeFs::default();
    // файл в виртуальной ФС есть, дискового пути нет -> ошибка пака
    fs.files.insert("media/valve.avi".into(), b"x".to_vec());
    let mut cls = ClsState::default();
    assert!(!p.scr_play_cinematic(&mut cls, &mut host, &mut avi, &fs, "media/valve.avi"));
    assert_eq!(host.errors.len(), 1);
    assert!(host.errors[0].contains("media/valve.avi"));
    assert!(avi.opened.is_empty()); // до open не дошли

    // open прошёл, кодек неактивен -> close + false
    fs.disk
        .insert("media/valve.avi".into(), "/game/media/valve.avi".into());
    assert!(!p.scr_play_cinematic(&mut cls, &mut host, &mut avi, &fs, "media/valve.avi"));
    assert_eq!(avi.opened.len(), 1);
    assert_eq!(avi.opened[0].1.as_deref(), Some("/game/media/valve.avi"));
    assert_eq!(
        (avi.opened[0].2, avi.opened[0].3, avi.opened[0].4),
        (true, true, false)
    );
    assert_eq!(avi.closed.len(), 1);

    // активен, но нет VideoInfo -> close + false
    avi.active = true;
    assert!(!p.scr_play_cinematic(&mut cls, &mut host, &mut avi, &fs, "media/valve.avi"));
    assert_eq!(avi.closed.len(), 2);
    assert_ne!(cls.state, ConnState::Cinematic);
}

#[test]
fn play_cinematic_success_with_and_without_audio() {
    let mut p = CinematicPlayer::default();
    let mut host = FakeHost::new();
    host.gamma = 1.0;
    let mut avi = FakeAvi {
        active: true,
        info: Some((640, 480, 12.5)),
        audio: true,
        audio_loop_start: 100,
        ..Default::default()
    };
    let mut fs = FakeFs::default();
    fs.disk
        .insert("media/valve.avi".into(), "/game/media/valve.avi".into());
    let mut cls = ClsState::default();
    p.cin_time = 9.0;
    assert!(p.scr_play_cinematic(&mut cls, &mut host, &mut avi, &fs, "media/valve.avi"));
    assert_eq!((p.xres, p.yres, p.video_duration), (640, 480, 12.5));
    assert_eq!(p.cin_audio.loop_start, 100);
    assert_eq!(cls.state, ConnState::Cinematic);
    assert_eq!(p.cin_time, 0.0);
    assert!(!host.menu);
    assert_eq!(p.gamma_table[200], 200); // gamma=1 после Rebuild
                                         // порядок: stop_all_sounds -> start_streaming -> menu off
    let pos = |s: &str| host.log.iter().position(|x| x == s).unwrap();
    assert!(pos("stop_all_sounds") < pos("start_streaming"));
    assert!(pos("start_streaming") < pos("menu=false"));

    // без аудио: стриминг не стартует
    let mut p = CinematicPlayer::default();
    let mut host = FakeHost::new();
    let mut avi = FakeAvi {
        active: true,
        info: Some((320, 240, 1.0)),
        audio: false,
        ..Default::default()
    };
    let mut cls = ClsState::default();
    assert!(p.scr_play_cinematic(&mut cls, &mut host, &mut avi, &fs, "media/valve.avi"));
    assert!(!host.log.contains(&"start_streaming".to_string()));
}

#[test]
fn audio_chunk_advances_loop_start_and_movie_info() {
    let mut p = CinematicPlayer::default();
    p.cin_audio.loop_start = 100;
    let mut avi = FakeAvi {
        active: true,
        audio_chunk_ret: 30,
        ..Default::default()
    };
    let mut buf = [0u8; 64];
    assert_eq!(p.scr_get_audio_chunk(&mut avi, &mut buf), 30);
    assert_eq!(p.cin_audio.loop_start, 130);
    assert_eq!(avi.audio_offsets, vec![100]); // читали именно с loop_start

    assert!(p.scr_get_movie_info(&mut avi).is_some());
    avi.active = false;
    assert!(p.scr_get_movie_info(&mut avi).is_none());
}

#[test]
fn stop_cinematic_gate_and_effects() {
    let mut p = CinematicPlayer::default();
    let mut host = FakeHost::new();
    let mut avi = FakeAvi::default();
    let mut cls = cls_with(&["x.avi"], 5, -1);

    // не cinematic — ничего
    p.scr_stop_cinematic(&mut cls, &mut host, &mut avi);
    assert!(avi.closed.is_empty());
    assert_eq!(cls.movienum, 5);

    cls.state = ConnState::Cinematic;
    cls.serveradr.port = 777;
    p.cin_time = 2.0;
    p.scr_stop_cinematic(&mut cls, &mut host, &mut avi);
    assert_eq!(avi.closed.len(), 1);
    assert!(host.log.contains(&"stop_streaming".to_string()));
    assert_eq!(p.cin_time, 0.0);
    assert_eq!(cls.state, ConnState::Disconnected);
    assert_eq!(cls.serveradr, NetAdr::default());
    assert!(host.menu);
    assert_eq!(cls.movienum, 5); // StopCinematic movienum не трогает
}

// ---------- Init / Free ----------

#[test]
fn init_and_free_order_and_shadow_quirk() {
    let mut p = CinematicPlayer::default();
    let host = FakeHost::new();
    let mut avi = FakeAvi::default();

    p.scr_init_cinematic(&host, &mut avi);
    assert_eq!(avi.log, vec!["initialize"]);
    assert_eq!(p.cin_state, Some(CIN_MAIN as MovieSlot));

    scr_free_cinematic(&mut avi);
    // LOGO(1) закрыт первым, потом MAIN(0), потом shutdown
    assert_eq!(
        avi.closed,
        vec![Some(CIN_LOGO as MovieSlot), Some(CIN_MAIN as MovieSlot)]
    );
    assert_eq!(avi.log, vec!["initialize", "shutdown"]);
    // глобальный cin_state плеера не тронут Free (локальное затенение в C)
    assert_eq!(p.cin_state, Some(CIN_MAIN as MovieSlot));
}

// ---------- токенизатор (dedup COM_ParseFile) ----------

#[test]
fn com_parse_file_tokens_quoted_and_comments() {
    let toks = com_parse_file_tokens("  a.avi // trail\n\"b c.avi\" d");
    assert_eq!(toks, vec!["a.avi", "b c.avi", "d"]);
    assert!(com_parse_file_tokens("  // only comment\n").is_empty());
}

// ---------- нейтральный кодек (без источника/декодера) ----------

#[test]
fn neutral_codec_stays_inactive_and_neutral() {
    let mut codec = TodoAviCodec;
    assert!(!codec.avi_initialize()); // как -noavi / без USE_VFW
    assert_eq!(codec.avi_get_state(CIN_MAIN), CIN_MAIN as MovieSlot);
    assert_eq!(codec.avi_get_state(CIN_LOGO), CIN_LOGO as MovieSlot);
    assert_eq!(codec.avi_get_state(7), INVALID_MOVIE_SLOT);
    assert_eq!(codec.avi_get_state(-1), INVALID_MOVIE_SLOT);

    let slot = Some(codec.avi_get_state(CIN_MAIN));
    codec.avi_open_video(slot, Some("/game/media/valve.avi"), true, true, false);
    assert!(!codec.avi_is_active(slot));
    assert!(!codec.avi_is_active(None));
    assert!(!codec.avi_is_active(Some(INVALID_MOVIE_SLOT)));
    assert_eq!(codec.avi_get_video_info(slot), None);
    assert_eq!(codec.avi_get_video_frame_number(slot, 1.0), 0);
    assert_eq!(codec.avi_get_video_frame(slot, 0), None);

    // audio-info неуспешен и не трогает WavData вызывающего
    let mut info = WavData {
        rate: 77,
        ..Default::default()
    };
    assert!(!codec.avi_get_audio_info(slot, &mut info));
    assert_eq!(info.rate, 77);

    // аудиочанк: 0, буфер нетронут
    let mut buf = [0xEEu8; 8];
    assert_eq!(codec.avi_get_audio_chunk(slot, &mut buf, 0, 8), 0);
    assert_eq!(buf, [0xEE; 8]);

    codec.avi_close_video(slot);
    codec.avi_shutdown();
}

// ---------- адаптер поверх настоящего avikit (w2_b035) ----------

/// Источник байтов для адаптера: отдаёт заранее собранные байты на любой путь.
struct BytesSource(Vec<u8>);
impl w2_b035::AviFileSource for BytesSource {
    fn read_file(&self, _path: &str) -> Result<Vec<u8>, w2_b035::AviError> {
        Ok(self.0.clone())
    }
}

/// Декодер-«копировщик»: сырой чанк кадра в выходной буфер (тест декодера).
struct CopyDecoder;
impl w2_b035::VideoFrameDecoder for CopyDecoder {
    fn decode_frame(
        &self,
        src: &[u8],
        _wanted: &w2_b035::BitmapInfoHeader,
        out: &mut [u8],
    ) -> Result<(), w2_b035::AviError> {
        let n = src.len().min(out.len());
        out[..n].copy_from_slice(&src[..n]);
        Ok(())
    }
}

fn sample_avi_bytes() -> Vec<u8> {
    use w2_b035::*;
    let main = MainAviHeader {
        micro_sec_per_frame: 40000,
        flags: AVIF_HASINDEX,
        total_frames: 50,
        streams: 2,
        width: 320,
        height: 240,
        ..Default::default()
    };
    let video = AviStreamWrite {
        header: AviStreamHeader {
            fcc_type: STREAMTYPE_VIDEO,
            fcc_handler: *b"MJPG",
            scale: 1,
            rate: 25,
            length: 50,
            rc_frame: Rect {
                left: 0,
                top: 0,
                right: 320,
                bottom: 240,
            },
            ..Default::default()
        },
        format: BitmapInfoHeader {
            size: 40,
            width: 320,
            height: 240,
            planes: 1,
            bit_count: 24,
            compression: *b"MJPG",
            ..Default::default()
        }
        .to_bytes()
        .to_vec(),
    };
    let audio = AviStreamWrite {
        header: AviStreamHeader {
            fcc_type: STREAMTYPE_AUDIO,
            scale: 1,
            rate: 44100,
            length: 352800,
            ..Default::default()
        },
        format: WaveFormatEx {
            format_tag: WAVE_FORMAT_PCM,
            channels: 2,
            samples_per_sec: 44100,
            avg_bytes_per_sec: 176400,
            block_align: 4,
            bits_per_sample: 16,
            cb_size: 0,
        }
        .to_bytes()
        .to_vec(),
    };
    let frame: [u8; 4] = [0xAA, 0xBB, 0xCC, 0xDD];
    let pcm: Vec<u8> = (0u8..16).collect();
    // 26 видеочанков: №0 и №25 — маркерные AA BB CC DD, остальные — заливка;
    // E2E-тест прогоняет Run на cin_time=1.0 -> кадр №25 (fps=25).
    let mut owned: Vec<(FourCc, Vec<u8>)> = Vec::new();
    for k in 0..26 {
        let data = if k == 0 || k == 25 {
            frame.to_vec()
        } else {
            vec![0x11; 4]
        };
        owned.push((*b"00db", data));
    }
    owned.push((*b"01wb", pcm));
    let chunks: Vec<(FourCc, &[u8])> = owned.iter().map(|(id, d)| (*id, d.as_slice())).collect();
    write_avi(&main, &[video, audio], &chunks, None)
}

#[test]
fn avikit_adapter_real_avi_lifecycle() {
    let mut codec = AviKitCodec::new(
        BytesSource(sample_avi_bytes()),
        CopyDecoder,
        w2_b035::IdentityAudioConverter,
    );
    assert!(codec.avi_initialize());
    let slot = codec.avi_get_state(CIN_MAIN);
    assert_eq!(slot, CIN_MAIN as MovieSlot);
    assert_eq!(codec.avi_get_state(9), INVALID_MOVIE_SLOT);
    let slot = Some(slot);

    // до открытия всё нейтрально
    assert!(!codec.avi_is_active(slot));
    assert_eq!(codec.avi_get_video_info(slot), None);
    assert_eq!(codec.avi_get_video_frame_number(slot, 1.0), 0);

    codec.avi_open_video(slot, Some("/game/media/valve.avi"), true, true, false);
    assert!(codec.avi_is_active(slot));
    // xres/yres из rcFrame, duration = frames/fps = 50/25
    assert_eq!(codec.avi_get_video_info(slot), Some((320, 240, 2.0)));
    assert_eq!(codec.avi_get_video_frame_number(slot, 1.0), 25);
    assert_eq!(codec.avi_get_video_frame_number(slot, 0.5), 12);

    // кадр через инжектированный декодер: буфер xres*yres*4, префикс — чанк
    let frame = codec.avi_get_video_frame(slot, 0).expect("frame decoded");
    assert_eq!(frame.len(), 320 * 240 * 4);
    assert_eq!(&frame[..4], &[0xAA, 0xBB, 0xCC, 0xDD]);

    // PCM-аудио: info + чанк напрямую из потока
    let mut info = WavData::default();
    assert!(codec.avi_get_audio_info(slot, &mut info));
    assert_eq!(
        (info.rate, info.width, info.channels, info.loop_start),
        (44100, 2, 2, 0)
    );
    assert_eq!(info.size, 44100 * 2 * 2);
    let mut buf = [0u8; 8];
    assert_eq!(codec.avi_get_audio_chunk(slot, &mut buf, 0, 8), 8);
    assert_eq!(buf, [0, 1, 2, 3, 4, 5, 6, 7]);
    assert_eq!(codec.avi_get_audio_chunk(slot, &mut buf, 8, 8), 8);
    assert_eq!(buf, [8, 9, 10, 11, 12, 13, 14, 15]);

    // закрытие: слот пуст, всё нейтрально
    codec.avi_close_video(slot);
    assert!(!codec.avi_is_active(slot));
    assert_eq!(codec.avi_get_video_info(slot), None);
    assert_eq!(codec.avi_get_video_frame_number(slot, 1.0), 0);
    assert_eq!(codec.avi_get_video_frame(slot, 0), None);
    let mut buf = [0xEEu8; 4];
    assert_eq!(codec.avi_get_audio_chunk(slot, &mut buf, 0, 4), 0);
    codec.avi_shutdown();
}

#[test]
fn avikit_adapter_failures_stay_inactive() {
    // мусор вместо AVI
    let mut bad = AviKitCodec::new(
        BytesSource(b"not an avi at all".to_vec()),
        CopyDecoder,
        w2_b035::IdentityAudioConverter,
    );
    assert!(bad.avi_initialize());
    let slot = Some(bad.avi_get_state(CIN_MAIN));
    bad.avi_open_video(slot, Some("/game/media/valve.avi"), true, true, false);
    assert!(!bad.avi_is_active(slot));
    assert_eq!(bad.avi_get_video_info(slot), None);

    // filename=None (NULL fullpath в C)
    let mut codec = AviKitCodec::new(
        BytesSource(sample_avi_bytes()),
        CopyDecoder,
        w2_b035::IdentityAudioConverter,
    );
    assert!(codec.avi_initialize());
    let slot = Some(codec.avi_get_state(CIN_MAIN));
    codec.avi_open_video(slot, None, true, true, false);
    assert!(!codec.avi_is_active(slot));

    // нейтральный декодер: видео открывается, но кадр — None (Err дефолта трейта)
    let mut neutral = AviKitCodec::with_neutral_decode(BytesSource(sample_avi_bytes()));
    assert!(neutral.avi_initialize());
    let slot = Some(neutral.avi_get_state(CIN_MAIN));
    neutral.avi_open_video(slot, Some("/game/media/valve.avi"), true, true, false);
    assert!(neutral.avi_is_active(slot));
    assert_eq!(neutral.avi_get_video_frame(slot, 0), None);

    // неинициализированный кодек не открывает
    let mut off = AviKitCodec::with_neutral_decode(BytesSource(sample_avi_bytes()));
    let slot = Some(off.avi_get_state(CIN_MAIN));
    off.avi_open_video(slot, Some("/game/media/valve.avi"), true, true, false);
    assert!(!off.avi_is_active(slot));
}

#[test]
fn play_run_draw_cinematic_over_avikit_adapter() {
    let mut p = CinematicPlayer::default();
    let mut host = FakeHost::new();
    host.real_frametime = 1.0;
    let mut codec = AviKitCodec::new(
        BytesSource(sample_avi_bytes()),
        CopyDecoder,
        w2_b035::IdentityAudioConverter,
    );
    p.scr_init_cinematic(&host, &mut codec);
    assert_eq!(p.cin_state, Some(CIN_MAIN as MovieSlot));

    let mut fs = FakeFs::default();
    fs.disk
        .insert("media/valve.avi".into(), "/game/media/valve.avi".into());
    let mut cls = ClsState::default();
    assert!(p.scr_play_cinematic(&mut cls, &mut host, &mut codec, &fs, "media/valve.avi"));
    assert_eq!((p.xres, p.yres), (320, 240));
    assert_eq!(p.video_duration, 2.0);
    assert_eq!(cls.state, ConnState::Cinematic);

    // Run: cin_time += 1.0, ещё не финиш (<= duration+0.1) -> кадр №25 (fps)
    p.scr_run_cinematic(&mut cls, &mut host, &mut codec);
    assert_eq!(p.cin_time, 1.0);
    assert_eq!(p.cin_frame, 25);

    // Draw: кадр сменился -> настоящий декодер адаптера, dirty=true
    assert!(p.scr_draw_cinematic(&mut host, &mut codec));
    assert_eq!(host.draws.len(), 1);
    let data = host.draws[0].6.as_ref().expect("drawn frame");
    assert_eq!(data.len(), 320 * 240 * 4);
    assert_eq!(&data[..4], &[0xAA, 0xBB, 0xCC, 0xDD]);
    assert!(host.draws[0].7);
}
