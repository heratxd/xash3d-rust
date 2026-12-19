use w2_b024::*;

// Мок хоста: ScrHost не имеет дефолтных тел, мок реализует все 57 методов.
#[derive(Default)]
struct Mock {
    log: Vec<String>,
    now: f64,
    framecount_host: i32,
    font_width: i32,
    tex_counter: i32,
    crc: Option<u32>,
    charset_exists: bool,
    font_bytes: Option<Vec<u8>>,
    palette_pics: Vec<Option<Vec<u8>>>,
    screenshot_ok: bool,
    ui_ok: bool,
    developer: i32,
    host_state: HostState,
    pre_render_ok: bool,
    rspeeds: Option<String>,
    pose: PlayerPose,
    draw_len: (i32, i32),
}
impl Mock {
    fn new() -> Self {
        Self {
            now: 0.5,
            framecount_host: 100,
            font_width: 100,
            crc: Some(0xdeadbeef),
            ui_ok: true,
            host_state: HostState::Frame,
            pre_render_ok: true,
            draw_len: (40, 16),
            ..Default::default()
        }
    }
}
impl ScrHost for Mock {
    fn now(&mut self) -> f64 { self.now }
    fn realtime(&mut self) -> f64 { self.log.push("realtime".into()); 42.5 }
    fn host_framecount(&mut self) -> i32 { self.framecount_host }
    fn servercount(&mut self) -> i32 { 7 }
    fn draw_string(&mut self, x: i32, y: i32, text: &str, color: Rgba) {
        self.log.push(format!("str@{x},{y} {text:?} {:?}", color));
    }
    fn draw_string_len(&mut self, text: Option<&str>) -> (i32, i32) {
        self.log.push(format!("len({text:?})"));
        self.draw_len
    }
    fn draw_tile_clear(&mut self, r: TileRect) { self.log.push(format!("tile{r:?}")); }
    fn draw_stretch_pic(&mut self, x: f32, y: f32, w: f32, h: f32, s1: f32, t1: f32, s2: f32, t2: f32, tex: i32) {
        self.log.push(format!("stretch {x} {y} {w} {h} {s1} {t1} {s2} {t2} tex={tex}"));
    }
    fn set_render_normal(&mut self) { self.log.push("render_normal".into()); }
    fn draw_hud(&mut self, s: HudState) { self.log.push(format!("hud{s:?}")); }
    fn draw_cinematic(&mut self) { self.log.push("cinematic".into()); }
    fn rspeeds_message(&mut self) -> Option<String> { self.rspeeds.clone() }
    fn memprint(&mut self, v: u64) -> String { format!("<{v}>") }
    fn clear_notify(&mut self) { self.log.push("clear_notify".into()); }
    fn pre_render(&mut self) -> bool { self.log.push("pre_render".into()); self.pre_render_ok }
    fn render_view(&mut self) { self.log.push("render_view".into()); }
    fn post_render(&mut self) { self.log.push("post_render".into()); }
    fn host_error(&mut self, msg: &str) { self.log.push(format!("HOST_ERROR {msg}")); }
    fn screenshot(&mut self, name: &str, kind: ShotKind) -> bool {
        self.log.push(format!("shot {name} {kind:?}"));
        self.screenshot_ok
    }
    fn cubemap_shot(&mut self, name: &str, vs: i32, org: Option<[f32; 3]>, sky: bool) -> bool {
        self.log.push(format!("cube {name} vs={vs} org={org:?} sky={sky}"));
        self.screenshot_ok
    }
    fn load_texture(&mut self, name: &str, flags: u32) -> i32 {
        self.tex_counter += 1;
        self.log.push(format!("tex#{name} flags={flags}"));
        self.tex_counter
    }
    fn texture_width(&mut self, _tex: i32) -> i32 { self.font_width }
    fn load_sprite(&mut self, name: &str) -> i32 { self.log.push(format!("sprite#{name}")); 99 }
    fn crc32_file(&mut self, path: &str) -> Option<u32> { self.log.push(format!("crc#{path}")); self.crc }
    fn file_exists(&mut self, path: &str) -> bool { self.log.push(format!("exists#{path}")); self.charset_exists }
    fn cvar_string(&mut self, name: &str) -> String { format!("{name}_val") }
    fn load_file(&mut self, path: &str) -> Option<Vec<u8>> { self.log.push(format!("file#{path}")); self.font_bytes.clone() }
    fn load_image(&mut self, name: &str) -> Option<Vec<u8>> {
        self.log.push(format!("img#{name}"));
        if name.ends_with(".lmp") { self.palette_pics.first().cloned().flatten() }
        else { self.palette_pics.get(1).cloned().flatten() }
    }
    fn load_internal_image(&mut self, name: &str, size: usize) -> Option<Vec<u8>> {
        self.log.push(format!("img#{name}#{size}"));
        self.palette_pics.get(2).cloned().flatten()
    }
    fn local_player(&mut self) -> PlayerPose { self.pose }
    fn stop_all_sounds(&mut self) { self.log.push("stop_sounds".into()); }
    fn add_text(&mut self, text: &str) { self.log.push(format!("add_text {text:?}")); }
    fn msg_dev(&mut self, level: MsgLevel, text: &str) { self.log.push(format!("msg{level:?} {text:?}")); }
    fn register_cvar(&mut self, def: &CvarDef) { self.log.push(format!("cvar#{}", def.name)); }
    fn add_command(&mut self, name: &str, _help: &str) { self.log.push(format!("cmd#{name}")); }
    fn remove_command(&mut self, name: &str) { self.log.push(format!("rm_cmd#{name}")); }
    fn set_cvar_float(&mut self, name: &str, v: f32) { self.log.push(format!("setcvar#{name}={v}")); }
    fn reset_library_error(&mut self) { self.log.push("reset_lib_err".into()); }
    fn library_error(&mut self) -> String { "boom".into() }
    fn host_state(&mut self) -> HostState { self.host_state }
    fn ui_load_progs(&mut self) -> bool { self.log.push("ui_load".into()); self.ui_ok }
    fn ui_unload_progs(&mut self) -> bool { self.log.push("ui_unload".into()); true }
    fn set_active_menu(&mut self, a: bool) { self.log.push(format!("menu={a}")); }
    fn developer_level(&mut self) -> i32 { self.developer }
    fn set_developer_level(&mut self, v: i32) { self.developer = v; self.log.push(format!("dev={v}")); }
    fn check_parm(&mut self, p: &str) -> bool { self.log.push(format!("parm#{p}")); false }
    fn sys_warn(&mut self, text: &str) { self.log.push(format!("warn {text:?}")); }
    fn init_cinematic(&mut self) { self.log.push("init_cine".into()); }
    fn init_netgraph(&mut self) { self.log.push("init_netgraph".into()); }
    fn rebuild_gamma_table(&mut self) { self.log.push("gamma".into()); }
    fn vgui_startup(&mut self, w: i32, h: i32) { self.log.push(format!("vgui {w}x{h}")); }
    fn menu_globals_present(&mut self) -> bool { true }
    fn menu_loaded(&mut self) -> bool { true }
    fn game_loaded(&mut self) -> bool { false }
    fn menu_vid_init(&mut self) { self.log.push("menu_vidinit".into()); }
    fn game_vid_init(&mut self) { self.log.push("game_vidinit".into()); }
    fn con_vid_init(&mut self) { self.log.push("con_vidinit".into()); }
}

fn active_state() -> ScreenState {
    let mut s = ScreenState::new();
    s.state = ConnState::Active;
    s
}

#[test]
fn fps_timing_first_second_and_spf() {
    let mut c = FpsCalc::default();
    // t=0.5: framerate = 0 frames / 0.5s = 0 -> None как C (calc == 0)
    assert!(c.tick(0.5, 1, 100).is_none());
    assert_eq!(c.framecount, 1);
    assert_eq!(c.nexttime, 1.0);
    // кадры каждые 0.1с до t=1.0: framecount на момент пересчёта = 5 (0.5..0.9)
    for t in [0.6, 0.7, 0.8, 0.9] {
        assert!(c.tick(t, 1, 100).is_none(), "t={t}");
    }
    let f = c.tick(1.0, 1, 100).expect("framerate 5/0.5=10");
    assert_eq!(f.curfps, Some(10));
    assert_eq!(f.text, "  10 fps");
    assert_eq!(f.color, Rgba::WHITE);
    // spf-ветка: framerate 0.5, newtime < nexttime -> без пересчёта
    let mut c2 = FpsCalc { nexttime: 100.0, framerate: 0.5, ..Default::default() };
    let f2 = c2.tick(50.0, 1, 100).unwrap();
    assert_eq!(f2.spf, Some(2)); // (1/0.5 + 0.5) as i32 = 2
    assert_eq!(f2.text, "   2 spf");
    assert_eq!(f2.color, Rgba::RED);
}

#[test]
fn fps_modes_min_max_avg() {
    let mut c = FpsCalc { nexttime: 100.0, framerate: 60.4, avgrate: 50.0, minfps: 9999, maxfps: 0, ..Default::default() };
    let f = c.tick(50.0, 3, 100).unwrap();
    assert_eq!(f.curfps, Some(60));
    assert_eq!(c.minfps, 60);
    assert_eq!(c.maxfps, 60);
    // avgrate += (60.4-50)/100
    assert!((c.avgrate - 50.104).abs() < 1e-9);
    assert_eq!(f.text, "fps: ^1  60 min, ^3  60 cur, ^2  60 max | ^350.10 avg");
    let f2 = c.tick(50.0, 2, 100).unwrap();
    assert_eq!(f2.text, "fps: ^1  60 min, ^3  60 cur, ^2  60 max");
    let f1 = c.tick(50.0, 99, 100).unwrap(); // default-ветка
    assert_eq!(f1.text, "  60 fps");
}

#[test]
fn fps_draw_gates_do_not_tick() {
    let mut s = active_state();
    s.cvars.showfps = 1;
    s.cvars.width = 640;
    s.scrshot_action = ScrShot::Plaque; // не Normal/Snapshot/Inactive
    let mut h = Mock::new();
    assert!(draw_fps(&mut s, &mut h).is_none());
    assert_eq!(s.fps.framecount, 0);
    s.scrshot_action = ScrShot::Normal;
    s.background = true;
    assert!(draw_fps(&mut s, &mut h).is_none());
    assert_eq!(s.fps.framecount, 0);
}

#[test]
fn fps_draw_position_right_edge() {
    let mut s = active_state();
    s.cvars.showfps = 1;
    s.cvars.width = 640;
    s.fps = FpsCalc { nexttime: 100.0, framerate: 60.0, ..Default::default() };
    let mut h = Mock::new(); // draw_len offset=40
    let f = draw_fps(&mut s, &mut h).unwrap();
    assert_eq!(f.text, "  60 fps");
    // x = 640 - 40 - 2 = 598, y=4
    assert!(h.log.iter().any(|l| l.starts_with("str@598,4")), "{:?}", h.log);
}

#[test]
fn size_up_down_clamp() {
    assert_eq!(size_up(115.0), 120.0);
    assert_eq!(size_up(120.0), 120.0);
    assert_eq!(size_up(30.0), 40.0);
    assert_eq!(size_down(35.0), 30.0);
    assert_eq!(size_down(120.0), 110.0);
    let mut s = ScreenState::new();
    let mut h = Mock::new();
    assert_eq!(size_up_f(&mut s, &mut h), 120.0); // 120+10 -> clamp 120
    s.cvars.viewsize = 40.0;
    assert_eq!(size_down_f(&mut s, &mut h), 30.0);
    assert_eq!(s.cvars.viewsize, 30.0);
}

#[test]
fn pos_format_speed_and_vector() {
    // скорость = |(3,4,0)| = 5
    let m1 = format_pos_text([1.0, 2.0, 3.0], [10.0, 20.0, 30.0], [3.0, 4.0, 0.0], 1);
    assert_eq!(m1, "pos: 1.00 2.00 3.00\nang: 10.00 20.00 30.00\nvel: 5.00");
    let m2 = format_pos_text([1.0, 2.0, 3.0], [10.0, 20.0, 30.0], [3.0, 4.0, 0.0], 2);
    assert!(m2.ends_with("vel: 3.00 4.00 0.00"), "{m2}");
    assert!((vector_length([3.0, 4.0, 0.0]) - 5.0).abs() < 1e-6);
}

#[test]
fn pos_draw_center() {
    let mut s = active_state();
    s.cvars.showpos = 1;
    s.cvars.width = 641; // целочисленное деление: 320
    s.velocity = [0.0; 3];
    let mut h = Mock::new();
    h.pose = PlayerPose { origin: [1.0, 0.0, 0.0], angles: [0.0; 3] };
    assert!(draw_pos(&s, &mut h));
    assert!(h.log.iter().any(|l| l.starts_with("str@320,4")), "{:?}", h.log);
}

fn stats() -> NetChanStats {
    NetChanStats {
        mtime: 125.7,
        compress: false,
        total_received: 1000,
        total_received_uncompressed: 2000,
        total_sended: 300,
        total_sended_uncompressed: 400,
        netsplit_total_received: 50,
        netsplit_total_received_uncompressed: 200,
    }
}

#[test]
fn netspeeds_format_modes() {
    let mut mp = |v: u64| format!("<{v}>");
    // 125.7с -> 02:05 ; ratio 50/200 = 0.25
    let m1 = format_net_speeds(1, &stats(), &mut mp).unwrap();
    assert_eq!(
        m1,
        "Game Time: 02:05\nTotal received from server:\nUncompressed <2000>\nSplit <50>/<200>(0.250000)\n"
    );
    let mut c = stats();
    c.compress = true;
    let m1c = format_net_speeds(1, &c, &mut mp).unwrap();
    assert!(m1c.contains(" Huffman <1000>\nUncompressed <2000>\nSplit <50>\n"), "{m1c}");
    let m2 = format_net_speeds(2, &stats(), &mut mp).unwrap();
    assert_eq!(m2, "Game Time: 02:05\nTotal sended to server:\nUncompressed <400>\n");
    let m2c = format_net_speeds(2, &c, &mut mp).unwrap();
    assert!(m2c.contains("Huffman <300>\nUncompressed <400>\n"), "{m2c}");
    assert!(format_net_speeds(3, &stats(), &mut mp).is_none());
    assert!(format_net_speeds(0, &stats(), &mut mp).is_none());
}

#[test]
fn draw_lines_trailing_empty() {
    let lines: Vec<&str> = split_draw_lines("a\nb\n").collect();
    assert_eq!(lines, ["a", "b", ""]);
    let lines: Vec<&str> = split_draw_lines("a\nb").collect();
    assert_eq!(lines, ["a", "b"]);
}

#[test]
fn rspeeds_position_and_gate() {
    let mut s = active_state();
    s.cvars.width = 800;
    let mut h = Mock::new();
    h.rspeeds = Some("l1\nl2\n".into());
    assert!(rspeeds(&s, &mut h));
    // x=800-340=460, y=64, вторая строка +16 (высота мока)
    assert!(h.log.iter().any(|l| l.starts_with("str@460,64")), "{:?}", h.log);
    assert!(h.log.iter().any(|l| l.starts_with("str@460,80")), "{:?}", h.log);
    h.rspeeds = None;
    assert!(!rspeeds(&s, &mut h));
}

#[test]
fn screenshot_plan_mapping_and_viewsize() {
    assert_eq!(plan_screenshot(ScrShot::Normal, 0, 256), (ShotPlan::Shot(ShotKind::Screenshot), 256));
    assert_eq!(plan_screenshot(ScrShot::Snapshot, 0, 256).0, ShotPlan::Shot(ShotKind::Snapshot));
    assert_eq!(plan_screenshot(ScrShot::Plaque, 0, 256).0, ShotPlan::Shot(ShotKind::Levelshot));
    assert_eq!(plan_screenshot(ScrShot::Savegame, 0, 256).0, ShotPlan::Shot(ShotKind::Minishot));
    assert_eq!(plan_screenshot(ScrShot::Demoshot, 0, 256).0, ShotPlan::Shot(ShotKind::Minishot));
    assert_eq!(plan_screenshot(ScrShot::Mapshot, 0, 256).0, ShotPlan::Shot(ShotKind::Mapshot));
    assert_eq!(plan_screenshot(ScrShot::Envshot, 0, 256).0, ShotPlan::Cubemap { skyshot: false });
    assert_eq!(plan_screenshot(ScrShot::Skyshot, 0, 256).0, ShotPlan::Cubemap { skyshot: true });
    assert_eq!(plan_screenshot(ScrShot::Inactive, 0, 256).0, ShotPlan::Inactive);
    // override > 0 выигрывает у cvar; 0 и отрицательное — нет
    assert_eq!(plan_screenshot(ScrShot::Envshot, 128, 256).1, 128);
    assert_eq!(plan_screenshot(ScrShot::Envshot, -5, 256).1, 256);
}

#[test]
fn make_screenshot_cleanup_and_inactive_noop() {
    let mut s = active_state();
    let mut h = Mock::new();
    h.screenshot_ok = true;
    s.scrshot_action = ScrShot::Normal;
    s.shotname = "shot.jpg".into();
    s.envshot_viewsize = 5;
    s.envshot_disable_vis = true;
    assert!(make_screenshot(&mut s, &mut h));
    assert_eq!(s.scrshot_action, ScrShot::Inactive);
    assert_eq!(s.envshot_viewsize, 0);
    assert!(!s.envshot_disable_vis);
    assert!(s.shotname.is_empty());
    assert!(s.envshot_vieworg.is_none());
    assert!(h.log.iter().any(|l| l.contains("Write shot.jpg")), "{:?}", h.log);
    // Inactive: ранний return БЕЗ очистки
    let mut s2 = active_state();
    s2.scrshot_action = ScrShot::Inactive;
    s2.shotname = "keep.jpg".into();
    s2.envshot_viewsize = 77;
    assert!(!make_screenshot(&mut s2, &mut h));
    assert_eq!(s2.shotname, "keep.jpg");
    assert_eq!(s2.envshot_viewsize, 77);
}

#[test]
fn make_screenshot_snapshot_silent_and_failure_msg() {
    let mut s = active_state();
    s.scrshot_action = ScrShot::Snapshot;
    s.shotname = "snap.jpg".into();
    let mut h = Mock::new();
    h.screenshot_ok = true;
    assert!(make_screenshot(&mut s, &mut h));
    assert!(!h.log.iter().any(|l| l.contains("Write snap")), "{:?}", h.log);
    // провал cubemap
    let mut s2 = active_state();
    s2.scrshot_action = ScrShot::Skyshot;
    s2.shotname = "sky.jpg".into();
    s2.envshot_vieworg = Some([1.0, 2.0, 3.0]);
    let mut h2 = Mock::new();
    h2.screenshot_ok = false;
    assert!(!make_screenshot(&mut s2, &mut h2));
    assert!(h2.log.iter().any(|l| l.contains("cube sky.jpg vs=256 org=Some([1.0, 2.0, 3.0]) sky=true")), "{:?}", h2.log);
    assert!(h2.log.iter().any(|l| l.contains("Unable to write sky.jpg")), "{:?}", h2.log);
    assert!(s2.envshot_vieworg.is_none());
}

#[test]
fn dirty_points_and_screen() {
    let mut r = DirtyRect::default();
    assert_eq!(r, DirtyRect { x1: 0, y1: 0, x2: 0, y2: 0 }); // zero-init статиков
    r.add_point(10, 5);
    r.add_point(-3, 20);
    assert_eq!(r, DirtyRect { x1: -3, y1: 0, x2: 10, y2: 20 });
    assert_eq!(r.width_inclusive(), 14);
    let mut s = ScreenState::new();
    s.cvars.width = 800;
    s.cvars.height = 600;
    dirty_screen(&mut s);
    assert_eq!(s.dirty, DirtyRect { x1: 0, y1: 0, x2: 799, y2: 599 });
    assert_eq!(DirtyRect::EMPTY_SENTINEL, DirtyRect { x1: 9999, y1: 9999, x2: -9999, y2: -9999 });
    assert!(!DirtyRect::EMPTY_SENTINEL.is_disturbed());
}

#[test]
fn tile_clear_rects_all_sides() {
    // вьюпорт (100,100,200,200): left=100 right=299 top=100 bottom=299
    let clear = DirtyRect { x1: 0, y1: 0, x2: 399, y2: 399 };
    let rects = tile_clear_rects(clear, [100, 100, 200, 200]);
    assert_eq!(
        rects,
        [
            TileRect { x: 0, y: 0, w: 400, h: 100 },     // сверху: i=top-1=99, h=99-0+1
            TileRect { x: 0, y: 300, w: 400, h: 100 },   // снизу: i=bottom+1=300
            TileRect { x: 0, y: 100, w: 100, h: 200 },   // слева после y-мутаций
            TileRect { x: 300, y: 100, w: 100, h: 200 }, // справа
        ]
    );
    // полностью внутри вьюпорта — ничего
    assert!(tile_clear_rects(DirtyRect { x1: 150, y1: 150, x2: 200, y2: 200 }, [100, 100, 200, 200]).is_empty());
    // полностью выше: одна полоса высотой clear, как в C (i = y2 < top-1)
    let above = tile_clear_rects(DirtyRect { x1: 150, y1: 0, x2: 200, y2: 50 }, [100, 100, 200, 200]);
    assert_eq!(above, [TileRect { x: 150, y: 0, w: 51, h: 51 }]);
    // пустой
    assert!(tile_clear_rects(DirtyRect::EMPTY_SENTINEL, [0, 0, 640, 480]).is_empty());
}

#[test]
fn tile_clear_wrapper_rotation_and_fullscreen() {
    let mut s = ScreenState::new();
    s.viewport = [0, 0, 640, 480];
    s.cvars.viewsize = 60.0;
    s.dirty = DirtyRect { x1: 10, y1: 10, x2: 20, y2: 20 };
    s.old_dirty[0] = DirtyRect { x1: 5, y1: 5, x2: 30, y2: 30 };
    s.old_dirty[1] = DirtyRect { x1: 700, y1: 700, x2: 800, y2: 800 };
    let mut h = Mock::new();
    let rects = tile_clear(&mut s, &mut h);
    // union выходит за правый/нижний край вьюпорта (639/479)
    assert_eq!(rects.len(), 2);
    assert_eq!(s.old_dirty[1], DirtyRect { x1: 5, y1: 5, x2: 30, y2: 30 });
    assert_eq!(s.old_dirty[0], DirtyRect { x1: 10, y1: 10, x2: 20, y2: 20 });
    assert_eq!(s.dirty, DirtyRect::EMPTY_SENTINEL);
    // viewsize >= 120: ранний выход без ротации
    let mut s2 = ScreenState::new();
    s2.cvars.viewsize = 120.0;
    s2.dirty = DirtyRect { x1: 1, y1: 1, x2: 2, y2: 2 };
    let r2 = tile_clear(&mut s2, &mut h);
    assert!(r2.is_empty());
    assert_eq!(s2.dirty.x1, 1);
}

#[test]
fn plaque_gates() {
    // background=true рисует даже при allow=0, без HUD
    let mut s = active_state();
    s.background = true;
    let mut h = Mock::new();
    assert!(draw_plaque(&s, &mut h));
    assert!(h.log.iter().any(|l| l.starts_with("stretch 0 0 640 480")), "{:?}", h.log);
    assert!(!h.log.iter().any(|l| l.starts_with("hud")), "{:?}", h.log);
    // allow && !changelevel -> с HUD(Loading)
    let mut s2 = active_state();
    s2.cvars.allow_levelshots = 1;
    let mut h2 = Mock::new();
    assert!(draw_plaque(&s2, &mut h2));
    assert!(h2.log.iter().any(|l| l.starts_with("hudLoading")), "{:?}", h2.log);
    // changelevel без background — пропуск
    let mut s3 = active_state();
    s3.cvars.allow_levelshots = 1;
    s3.changelevel = true;
    let mut h3 = Mock::new();
    assert!(!draw_plaque(&s3, &mut h3));
    assert!(h3.log.is_empty());
    // levelshot-имя из cvar
    s2.cvars.levelshot_name = "mylevel.jpg".into();
    let mut h4 = Mock::new();
    draw_plaque(&s2, &mut h4);
    assert!(h4.log.iter().any(|l| l.contains("tex#mylevel.jpg")), "{:?}", h4.log);
}

#[test]
fn begin_loading_plaque_order_and_gates() {
    // успех: stop_sounds -> (update: pre_render...) -> realtime -> background выставлен после
    let mut s = active_state();
    s.state = ConnState::Connected;
    s.key_dest = KeyDest::Game; // zero-init C = key_console, для успеха нужна игра
    s.audio_prepped = true;
    let mut h = Mock::new();
    assert!(begin_loading_plaque(&mut s, &mut h, true));
    assert!(!s.audio_prepped);
    assert!(!s.draw_changelevel); // is_background=true
    assert_eq!(s.disable_screen, 42.5f32);
    assert_eq!(s.disable_servercount, 7);
    assert!(s.background);
    let pos = |needle: &str| h.log.iter().position(|l| l.contains(needle)).unwrap();
    assert!(pos("stop_sounds") < pos("pre_render"));
    assert!(pos("pre_render") < pos("realtime"));

    // disconnected: звук остановлен, но plaque не поднята
    let mut s2 = ScreenState::new();
    s2.state = ConnState::Disconnected;
    let mut h2 = Mock::new();
    assert!(!begin_loading_plaque(&mut s2, &mut h2, false));
    assert!(h2.log.iter().any(|l| l.contains("stop_sounds")));
    assert!(!h2.log.iter().any(|l| l.contains("pre_render")));

    // уже поднята (disable_screen != 0) — второй вызов no-op по плашке
    let mut s3 = active_state();
    s3.disable_screen = 1.0;
    let mut h3 = Mock::new();
    assert!(!begin_loading_plaque(&mut s3, &mut h3, false));
    assert!(!h3.log.iter().any(|l| l.contains("pre_render")));

    // key_console — пропуск
    let mut s4 = active_state();
    s4.key_dest = KeyDest::Console;
    let mut h4 = Mock::new();
    assert!(!begin_loading_plaque(&mut s4, &mut h4, false));
}

#[test]
fn end_loading_plaque_clears() {
    let mut s = active_state();
    s.disable_screen = 3.0;
    let mut h = Mock::new();
    end_loading_plaque(&mut s, &mut h);
    assert_eq!(s.disable_screen, 0.0);
    assert!(h.log.iter().any(|l| l.contains("clear_notify")));
}

#[test]
fn update_screen_routing() {
    assert_eq!(update_screen_route(ConnState::Disconnected), UpdateRoute::Nothing);
    assert_eq!(update_screen_route(ConnState::Connecting), UpdateRoute::Plaque);
    assert_eq!(update_screen_route(ConnState::Connected), UpdateRoute::Plaque);
    assert_eq!(update_screen_route(ConnState::Active), UpdateRoute::RenderView);
    assert_eq!(update_screen_route(ConnState::Cinematic), UpdateRoute::Cinematic);
    assert_eq!(update_screen_route(ConnState::Uninitialized), UpdateRoute::BadState);

    let mut s = ScreenState::new();
    s.state = ConnState::Uninitialized;
    let mut h = Mock::new();
    assert!(update_screen(&mut s, &mut h));
    assert!(h.log.iter().any(|l| l.contains("HOST_ERROR SCR_UpdateScreen: bad cls.state")), "{:?}", h.log);
    assert!(h.log.last().unwrap().contains("post_render"));

    // pre_render отказ -> без post_render
    let mut h2 = Mock::new();
    h2.pre_render_ok = false;
    let mut s2 = active_state();
    assert!(!update_screen(&mut s2, &mut h2));
    assert!(!h2.log.iter().any(|l| l.contains("post_render")));
}

#[test]
fn glyph_rects_math() {
    let glyphs = [
        CharInfo { startoffset: 250, charwidth: 12 },
        CharInfo { startoffset: -1, charwidth: 8 }, // (word)-1 = 65535
        CharInfo { startoffset: 0, charwidth: 0 },
    ];
    let out = build_glyph_rects(&glyphs, 100, 16);
    assert_eq!(out[0], (WRect { left: 50, right: 62, top: 2, bottom: 18 }, 12));
    assert_eq!(out[1].0.left, 35); // 65535 % 100
    assert_eq!(out[1].0.top, 655); // 65535 / 100
    assert_eq!(out[1].0.bottom, 671);
    assert!(build_glyph_rects(&glyphs, 0, 16).is_empty());
}

fn make_font_bytes() -> Vec<u8> {
    let mut b = vec![0u8; QFONT_FILE_SIZE];
    b[0..4].copy_from_slice(&512i32.to_le_bytes());
    b[12..16].copy_from_slice(&16i32.to_le_bytes()); // rowheight
    // glyph 65 ('A'): startoffset=300, charwidth=10
    let off = 16 + 65 * 4;
    b[off..off + 2].copy_from_slice(&300i16.to_le_bytes());
    b[off + 2..off + 4].copy_from_slice(&10i16.to_le_bytes());
    b
}

#[test]
fn parse_qfont_roundtrip_and_short() {
    let q = parse_qfont(&make_font_bytes()).unwrap();
    assert_eq!(q.width, 512);
    assert_eq!(q.rowheight, 16);
    assert_eq!(q.glyphs.len(), 256);
    assert_eq!(q.glyphs[65], CharInfo { startoffset: 300, charwidth: 10 });
    assert!(parse_qfont(&vec![0u8; 100]).is_none());
    assert!(parse_qfont(&make_font_bytes()[..QFONT_FILE_SIZE - 1]).is_none());
}

#[test]
fn credits_font_path_selection() {
    // CRC дефолтного gfx.wad + файл чарсета есть -> creditsfont_<charset>.fnt
    let mut h = Mock::new();
    h.crc = Some(DEFAULT_GFX_WAD_CRC);
    h.charset_exists = true;
    assert_eq!(credits_font_path(&mut h), "creditsfont_con_charset_val.fnt");
    // чужой CRC -> дефолтный путь, чарсет не спрашиваем
    let mut h2 = Mock::new();
    h2.crc = Some(123);
    h2.charset_exists = true;
    assert_eq!(credits_font_path(&mut h2), "gfx/creditsfont.fnt");
    assert!(!h2.log.iter().any(|l| l.contains("exists")));
    // CRC не прочитался (None) -> тоже альтернативный путь
    let mut h3 = Mock::new();
    h3.crc = None;
    h3.charset_exists = false;
    assert_eq!(credits_font_path(&mut h3), "gfx/creditsfont.fnt");
}

#[test]
fn load_credits_font_fills_and_width_zero() {
    let mut s = ScreenState::new();
    let mut h = Mock::new();
    h.font_bytes = Some(make_font_bytes());
    assert!(load_credits_font(&mut s, &mut h));
    assert!(s.credits_font.valid);
    assert_eq!(s.credits_font.char_height, 16);
    assert_eq!(s.scr_info.i_char_height, 16);
    // fontWidth=100: offset 300 -> left=0, top=3
    assert_eq!(s.credits_font.font_rc[65], WRect { left: 0, right: 10, top: 3, bottom: 19 });
    assert_eq!(s.credits_font.char_widths[65], 10);
    assert_eq!(s.scr_info.char_widths[65], 10);
    // повторный вызов — уже valid, return false без загрузок
    let n = h.log.len();
    assert!(!load_credits_font(&mut s, &mut h));
    assert_eq!(h.log.len(), n);
    // fontWidth == 0 -> false, tex-id уже записан (как в C hFontTexture)
    let mut s2 = ScreenState::new();
    let mut h2 = Mock::new();
    h2.font_width = 0;
    h2.font_bytes = Some(make_font_bytes());
    assert!(!load_credits_font(&mut s2, &mut h2));
    assert!(!s2.credits_font.valid);
    assert_ne!(s2.credits_font.h_font_texture, 0);
}

#[test]
fn palette_install_and_fallback() {
    let mut bytes = vec![0u8; 1024];
    for i in 0..256 {
        bytes[i * 4] = i as u8;
        bytes[i * 4 + 1] = 255 - i as u8;
        bytes[i * 4 + 2] = 7;
    }
    let pal = palette_from_image(&bytes).unwrap();
    assert_eq!(pal[3], [3, 252, 7]);
    assert!(palette_from_image(&vec![0u8; 100]).is_none());

    // только .pal есть -> вторая попытка
    let mut s = ScreenState::new();
    let mut h = Mock::new();
    h.palette_pics = vec![None, Some(bytes.clone())];
    assert!(install_particle_palette(&mut s, &mut h));
    assert_eq!(s.palette[10], [10, 245, 7]);
    // ничего нет -> grayscale + ворнинг
    let mut s2 = ScreenState::new();
    let mut h2 = Mock::new();
    assert!(!install_particle_palette(&mut s2, &mut h2));
    assert_eq!(s2.palette[200], [200, 200, 200]);
    assert!(h2.log.iter().any(|l| l.contains("Force to grayscale")), "{:?}", h2.log);
    assert!(h2.log.iter().any(|l| l.contains("img##valve.pal#768") || l.contains("#valve.pal")), "{:?}", h2.log);
}

#[test]
fn register_textures_order_and_loading_bar_flag() {
    let mut s = ScreenState::new();
    let mut h = Mock::new();
    register_textures(&mut s, &mut h);
    assert_eq!(s.textures.fill_image, 1);
    assert_eq!(s.textures.h_chrome_sprite, 99);
    let names: Vec<&str> = h.log.iter().map(|l| l.as_str()).collect();
    let pos = |n: &str| names.iter().position(|l| l.contains(n)).unwrap();
    assert!(pos("*white") < pos("*particle"));
    assert!(pos("paused.lmp") < pos("lambda.lmp"));
    assert!(pos("lambda.lmp") < pos("backtile.lmp"));
    assert!(pos("backtile.lmp") < pos("shellchrome"));
    // allow_levelshots=0 -> lambda без TF_LUMINANCE; =1 -> c ним
    assert!(h.log.iter().any(|l| l.contains("lambda.lmp") && l.contains(&format!("flags={}", TF_IMAGE))));
    let mut s2 = ScreenState::new();
    s2.cvars.allow_levelshots = 1;
    let mut h2 = Mock::new();
    register_textures(&mut s2, &mut h2);
    assert!(h2.log.iter().any(|l| l.contains("lambda.lmp") && l.contains(&format!("flags={}", TF_IMAGE | TF_LUMINANCE))));
    // backtile без TF_CLAMP
    assert!(h2.log.iter().any(|l| l.contains("backtile.lmp") && l.contains(&format!("flags={}", TF_UNCOMPRESSED | TF_NOPICMIP | TF_NOMIPMAP))));
}

#[test]
fn vid_init_resets_and_sequence() {
    let mut s = ScreenState::new();
    s.game_draw_state = DrawState { generation: 5, dirty: true };
    s.menu_draw_state = DrawState { generation: 9, dirty: true };
    s.center_print = CenterPrint { lines: 3, total_height: 48 };
    s.cvars.width = 800;
    s.cvars.height = 600;
    let mut h = Mock::new();
    vid_init(&mut s, &mut h);
    assert_eq!(s.game_draw_state, DrawState::default());
    assert_eq!(s.menu_draw_state, DrawState::default());
    assert_eq!(s.center_print, CenterPrint::default());
    assert_eq!(s.menu_scr_size, Some((800, 600)));
    assert_eq!(s.load_sequence, 1);
    // menu_loaded=true -> menu_vid_init; game_loaded=false -> нет
    assert!(h.log.iter().any(|l| l.contains("menu_vidinit")));
    assert!(!h.log.iter().any(|l| l.contains("game_vidinit")));
    vid_init(&mut s, &mut h);
    assert_eq!(s.load_sequence, 2);
}

#[test]
fn make_levelshot_gate() {
    let mut s = ScreenState::new();
    s.scrshot_request = ScrShot::Plaque;
    let mut h = Mock::new();
    assert!(make_levelshot(&s, &mut h));
    assert!(h.log.iter().any(|l| l.contains("levelshot")));
    s.scrshot_request = ScrShot::Normal;
    assert!(!make_levelshot(&s, &mut h));
}

#[test]
fn init_shutdown_cycle() {
    let mut s = ScreenState::new();
    let mut h = Mock::new();
    h.font_bytes = Some(make_font_bytes());
    assert!(init(&mut s, &mut h));
    assert!(s.initialized);
    assert!(!init(&mut s, &mut h), "повторная инициализация — no-op");
    // cvar'ы и команды зарегистрированы
    assert_eq!(SCR_CVAR_DEFS.len(), 9);
    assert_eq!(SCR_COMMAND_DEFS.len(), 5);
    for (_, name, ..) in SCR_CVAR_DEFS.iter().map(|d| (0, d.name, 0)) {
        assert!(h.log.iter().any(|l| l.contains(&format!("cvar#{name}"))), "{name}");
    }
    assert!(h.log.iter().any(|l| l.contains("cmd#sizeup")));
    assert!(h.log.iter().any(|l| l.contains("menu=true")));
    // shutdown
    assert!(shutdown(&mut s, &mut h));
    assert!(!s.initialized);
    assert!(!s.credits_font.valid);
    assert!(h.log.iter().any(|l| l.contains("rm_cmd#timerefresh")));
    assert!(h.log.iter().any(|l| l.contains("menu=false")));
    assert!(!shutdown(&mut s, &mut h));
}

#[test]
fn init_menu_load_failure_sets_developer() {
    let mut s = ScreenState::new();
    let mut h = Mock::new();
    h.ui_ok = false;
    h.developer = 0;
    h.font_bytes = Some(make_font_bytes());
    assert!(init(&mut s, &mut h));
    assert_eq!(h.developer, 1);
    assert!(h.log.iter().any(|l| l.contains(r"can't initialize menu library:\nboom")), "{:?}", h.log);
}

#[test]
fn cvar_defs_exact() {
    let by_name = |n: &str| SCR_CVAR_DEFS.iter().find(|d| d.name == n).unwrap();
    assert_eq!(by_name("scr_centertime").default_value, "2.5");
    assert_eq!(by_name("viewsize").default_value, "120");
    assert!(by_name("viewsize").archive);
    assert!(by_name("allow_levelshots").archive);
    assert_eq!(by_name("v_dark").default_value, "0");
    assert_eq!(by_name("cl_levelshot_name").default_value, "*black");
    assert_eq!(SCR_COMMAND_DEFS[0].0, "timerefresh");
    assert_eq!(SCR_COMMAND_DEFS[4], ("sizedown", "screen size down to 10 points"));
    // дефолты снимка совпадают с регистрацией
    let c = Cvars::default();
    assert_eq!(c.center_time, 2.5);
    assert_eq!(c.envshot_size, 256);
    assert_eq!(c.levelshot_name, "*black");
}

#[test]
fn crc32_ieee_known_vectors() {
    assert_eq!(crc32_ieee(b""), 0);
    assert_eq!(crc32_ieee(b"123456789"), 0xCBF43926);
    assert_eq!(crc32_ieee(b"hello"), 0x3610A686);
    // через LocalScrHost: виртуальный файл
    let mut h = LocalScrHost::new();
    h.add_file("gfx.wad", b"123456789");
    assert_eq!(h.crc32_file("gfx.wad"), Some(0xCBF43926));
    assert!(h.file_exists("gfx.wad"));
    assert_eq!(h.crc32_file("nope/missing.bin"), None);
    assert!(!h.file_exists("nope/missing.bin"));
    assert_eq!(h.load_file("gfx.wad"), Some(b"123456789".to_vec()));
}

#[test]
fn memprint_pretify_exact() {
    assert_eq!(memprint(0), "0 bytes");
    assert_eq!(memprint(512), "512 bytes");
    assert_eq!(memprint(1024), "1,024 bytes"); // не > 1024, но запятая как в C
    assert_eq!(memprint(1025), "1.00 Kb");
    assert_eq!(memprint(2048), "2 Kb");
    assert_eq!(memprint(1536), "1.50 Kb");
    assert_eq!(memprint(1_234_567), "1.18 Mb");
    assert_eq!(memprint(1234 * 1024 * 1024), "1,234 Mb");
    assert_eq!(pretify_mem(1024.0, 2), "1,024 bytes");
    let mut h = LocalScrHost::new();
    assert_eq!(h.memprint(2048), "2 Kb");
}

#[test]
fn con_string_len_algorithm() {
    let w = [8i32; NUM_GLYPHS];
    assert_eq!(con_string_len(Some("abc"), &w, 16), (24, 16));
    assert_eq!(con_string_len(Some("a\nabcd"), &w, 16), (32, 16));
    assert_eq!(con_string_len(Some("^1ab"), &w, 16), (16, 16)); // color-строка ширину не даёт
    assert_eq!(con_string_len(Some("^1ab\n^2c"), &w, 16), (16, 16));
    assert_eq!(con_string_len(Some(""), &w, 16), (0, 16));
    assert_eq!(con_string_len(None, &w, 16), (0, 16));
    // переменные ширины, как charWidths настоящего шрифта
    let mut w2 = [0i32; NUM_GLYPHS];
    w2[b'A' as usize] = 10;
    w2[b'B' as usize] = 3;
    assert_eq!(con_string_len(Some("ABA"), &w2, 16), (23, 16));
}

#[test]
fn local_host_texture_and_sprite_cache() {
    let mut h = LocalScrHost::new();
    let t1 = h.load_texture("*white", TF_IMAGE);
    assert_eq!(t1, 1);
    assert_eq!(h.load_texture("*white", TF_IMAGE), t1); // кэш по имени
    let t2 = h.load_texture("*particle", TF_IMAGE);
    assert_eq!(t2, 2);
    assert_eq!(h.texture_width(t1), 0);
    assert_eq!(h.set_texture_width("*white", 320), t1);
    assert_eq!(h.texture_width(t1), 320);
    assert_eq!(h.texture_width(999), 0);
    assert_eq!(h.texture_info[&t1].flags, TF_IMAGE);
    let s1 = h.load_sprite("sprites/shellchrome.spr");
    assert_eq!(s1, 1);
    assert_eq!(h.load_sprite("sprites/shellchrome.spr"), s1);
}

#[test]
fn local_host_init_shutdown_and_cvar_semantics() {
    let mut s = ScreenState::new();
    let mut h = LocalScrHost::new();
    h.set_cvar("viewsize", "42"); // существующий cvar не затирается регистрацией
    assert!(init(&mut s, &mut h));
    assert_eq!(h.registered_cvars.len(), 9);
    assert_eq!(h.cvar_string("viewsize"), "42");
    assert_eq!(h.cvar_string("cl_levelshot_name"), "*black");
    assert!(h.commands.contains_key("sizeup"));
    assert!(h.active_menu);
    assert_eq!(h.gamma_rebuilds, 1);
    assert_eq!(h.vgui_starts, [(640, 480)]);
    assert_eq!(h.con_vid_init_calls, 1);
    // size_up пишет и снимок, и хост-cvar
    s.cvars.viewsize = 100.0;
    assert_eq!(size_up_f(&mut s, &mut h), 110.0);
    assert_eq!(h.cvar_string("viewsize"), "110");
    // shutdown снимает команды и меню, cvar'ы остаются
    assert!(shutdown(&mut s, &mut h));
    assert!(h.commands.is_empty());
    assert!(!h.active_menu);
    assert_eq!(h.ui_unload_calls, 1);
    assert_eq!(h.cvar_string("viewsize"), "110");
    // check_parm по args
    h.args.push("-toconsole".to_string());
    assert!(h.check_parm("-toconsole"));
    assert!(!h.check_parm("-nointro"));
}

#[test]
fn local_host_full_screen_flow() {
    // credits-шрифт из виртуальной FS: gfx.wad с чужим CRC -> дефолтный путь
    let mut s = ScreenState::new();
    let mut h = LocalScrHost::new();
    h.add_file("gfx.wad", b"not the default wad");
    h.add_file("gfx/creditsfont.fnt", make_font_bytes());
    h.set_texture_width("gfx/creditsfont.fnt", 100);
    assert!(load_credits_font(&mut s, &mut h));
    assert_eq!(s.scr_info.char_widths[65], 10);
    h.set_font_from_screen_info(&s.scr_info);
    assert_eq!(h.draw_string_len(Some("A")), (10, 16));
    // FPS-оверлей на LocalScrHost: ширина "  60 fps" = 8 симв * 8px
    let mut s2 = active_state();
    s2.cvars.showfps = 1;
    s2.fps = FpsCalc { nexttime: 100.0, framerate: 60.0, ..Default::default() };
    let mut h2 = LocalScrHost::new();
    let f = draw_fps(&mut s2, &mut h2).unwrap();
    assert_eq!(f.text, "  60 fps");
    assert_eq!(h2.drawn_strings.len(), 1);
    assert_eq!(h2.drawn_strings[0].x, 640 - 64 - 2);
    assert_eq!(h2.drawn_strings[0].y, 4);
    // скриншот записывается как запрос, сообщение — в журнал
    s2.scrshot_action = ScrShot::Normal;
    s2.shotname = "shot.jpg".into();
    assert!(make_screenshot(&mut s2, &mut h2));
    assert_eq!(h2.shots, [ShotCall::Shot { name: "shot.jpg".into(), kind: ShotKind::Screenshot }]);
    assert!(h2.messages.iter().any(|(l, t)| *l == MsgLevel::AiConsole && t.contains("Write shot.jpg")));
    // levelshot-гейт копит буфер команд
    s2.scrshot_request = ScrShot::Plaque;
    assert!(make_levelshot(&s2, &mut h2));
    assert_eq!(h2.command_buffer, "levelshot\n");
    // update_screen в Active -> render_view, счётчики растут
    assert!(update_screen(&mut s2, &mut h2));
    assert_eq!(h2.render_view_calls, 1);
    assert_eq!(h2.post_render_calls, 1);
}
