use w2_b026::*;

fn close(a: f32, b: f32, eps: f32) {
    assert!((a - b).abs() <= eps, "{a} != {b} (eps {eps})");
}

#[derive(Default)]
struct Recorder {
    log: Vec<String>,
    next_views: Vec<i32>,
    ortho: Vec<([f32; 2], [f32; 2])>,
    debug_lines: Vec<String>,
    frames: Vec<bool>,
    menu_time: Vec<f32>,
}

impl ViewHost for Recorder {
    fn model_handle(&mut self, idx: i32) -> i32 {
        idx * 10
    }
    fn add_dirty_point(&mut self, x: i32, y: i32) {
        self.log.push(format!("dirty:{x},{y}"));
    }
    fn set_ortho_bounds(&mut self, mins: [f32; 2], maxs: [f32; 2]) {
        self.ortho.push((mins, maxs));
        self.log.push("ortho".into());
    }
    fn overview_debug(&mut self, text: &str) {
        self.debug_lines.push(text.to_string());
    }
    fn set_2d_mode(&mut self, on: bool) {
        self.log.push(format!("2d:{on}"));
    }
    fn inc_framecount(&mut self) {
        self.log.push("framecount++".into());
    }
    fn client_calc_refdef(&mut self, rd: &mut RefParams) {
        rd.next_view = if self.next_views.is_empty() { 0 } else { self.next_views.remove(0) };
        self.log.push("calc".into());
    }
    fn render_frame(&mut self, rd: &RefParams, draw_world: bool) {
        self.log.push(format!("render:{draw_world}:only={}", rd.only_client_draw));
    }
    fn draw_debug_triangles(&mut self) {
        self.log.push("sv_debug_tri".into());
    }
    fn clear_scene(&mut self) {
        self.log.push("clear".into());
    }
    fn add_entities(&mut self) {
        self.log.push("addent".into());
    }
    fn begin_frame(&mut self, draw: bool) {
        self.frames.push(draw);
        self.log.push(format!("begin:{draw}"));
    }
    fn end_frame(&mut self) {
        self.log.push("end".into());
    }
    fn msg_dev_loading_timeout(&mut self) {
        self.log.push("timeout_msg".into());
    }
    fn tile_clear(&mut self) { self.log.push("tile_clear".into()); }
    fn draw_hud_active(&mut self) { self.log.push("hud_active".into()); }
    fn vgui_paint(&mut self) { self.log.push("vgui".into()); }
    fn touch_draw(&mut self) { self.log.push("touch".into()); }
    fn rspeeds(&mut self) { self.log.push("rspeeds".into()); }
    fn netspeeds(&mut self) { self.log.push("netspeeds".into()); }
    fn draw_fps(&mut self) { self.log.push("fps".into()); }
    fn strobe_draw_debug_info(&mut self) { self.log.push("strobe".into()); }
    fn draw_pos(&mut self) { self.log.push("pos".into()); }
    fn draw_ortho_triangles(&mut self) { self.log.push("ortho_tri".into()); }
    fn draw_demo_recording(&mut self) { self.log.push("demo_rec".into()); }
    fn show_textures(&mut self) { self.log.push("showtex".into()); }
    fn draw_hud_changelevel(&mut self) { self.log.push("hud_chlvl".into()); }
    fn draw_console(&mut self) { self.log.push("console".into()); }
    fn ui_update_menu(&mut self, t: f32) { self.menu_time.push(t); self.log.push("ui_menu".into()); }
    fn draw_net_graph(&mut self) { self.log.push("netgraph".into()); }
    fn draw_version(&mut self) { self.log.push("version".into()); }
    fn draw_debug(&mut self) { self.log.push("debug_last".into()); }
    fn extra_update(&mut self) { self.log.push("s_extra".into()); }
    fn make_screenshot(&mut self) { self.log.push("screenshot".into()); }
}

#[test]
fn compute_frame_view_defaults() {
    let input = FrameViewInput::default();
    let rd = compute_frame_view(&input, &FrameViewState::default());
    // viewsize=120 (полный экран): viewport = [0, 0, w, h]
    assert_eq!(rd.viewport, [0, 0, 640, 480]);
    assert_eq!(rd.fov_x, input.fov);
    // fov_y из аспекта 640x480 при fov_x=90: 2*atan(480/640) = 73.7398
    close(rd.fov_y, 73.7398, 0.01);
    assert!(rd.simorg.iter().all(|v| v.is_finite()));
    assert!(rd.vieworg.iter().all(|v| v.is_finite()));
    assert!(rd.viewangles.iter().all(|v| v.is_finite()));
    assert_eq!(rd.viewsize, 120.0);
    close(rd.time, 0.0, 1e-6);
    close(rd.frametime, 0.0, 1e-6);
}

#[test]
fn compute_frame_view_applies_state_and_host() {
    let input = FrameViewInput {
        realtime: 1.5,
        frametime: 0.016,
        fov: 200.0, // bound(10, .., 150) как cl_view.c:89
        scr_width: 800,
        scr_height: 600,
    };
    let state = FrameViewState {
        origin: [10.0, 20.0, 30.0],
        angles: [0.0, 90.0, 0.0],
        view_ofs: [0.0, 0.0, 28.0],
        velocity: [1.0, 0.0, 0.0],
        punchangle: [2.0, 0.0, 0.0],
        viewsize: 100, // sb_lines=48: высота клиппится в 600-48
    };
    let rd = compute_frame_view(&input, &state);
    assert_eq!(rd.fov_x, 150.0);
    assert_eq!(rd.viewport, [0, 0, 800, 552]);
    assert_eq!(rd.simorg, [10.0, 20.0, 30.0]);
    assert_eq!(rd.viewheight, [0.0, 0.0, 28.0]);
    assert_eq!(rd.simvel, [1.0, 0.0, 0.0]);
    assert_eq!(rd.punchangle, [2.0, 0.0, 0.0]);
    assert_eq!(rd.vieworg, [10.0, 20.0, 58.0]); // origin + view_ofs
    assert_eq!(rd.viewangles, [2.0, 90.0, 0.0]); // angles + punchangle
    assert_eq!(rd.viewsize, 100.0);
    close(rd.time, 1.5, 1e-6);
    close(rd.frametime, 0.016, 1e-6);

    // путь через ViewHost::frame_view_state
    struct Host;
    impl ViewHost for Host {
        fn frame_view_state(&self) -> FrameViewState {
            FrameViewState { origin: [5.0, 6.0, 7.0], ..FrameViewState::default() }
        }
    }
    let rd2 = compute_frame_view_from_host(&FrameViewInput::default(), &Host);
    assert_eq!(rd2.simorg, [5.0, 6.0, 7.0]);
    assert_eq!(rd2.viewport, [0, 0, 640, 480]);

    // нейтральный дефолт трейта — нули + viewsize 120
    struct Neutral;
    impl ViewHost for Neutral {}
    assert_eq!(Neutral.frame_view_state(), FrameViewState::default());
}

fn setup_input() -> SetupRefDefInput {
    SetupRefDefInput {
        wave_height: 2.5,
        predicted_viewmodel: 7,
        playernum: 3,
        health: 87,
        max_entities: 512,
        maxclients: 32,
        time: 12.5,
        frametime: 0.016,
        viewsize_cvar: 100,
        scr_fov: 90.0,
        scr_width: 800,
        scr_height: 600,
        ..Default::default()
    }
}

#[test]
fn viewport_viewsize_100_clamps_to_statusbar() {
    let mut ctx = ViewCtx::new(setup_input());
    let mut h = Recorder::default();
    ctx.setup_ref_def(&mut h);
    // size=100, sb=48: 800x600 -> h min(600, 600-48)=552, y=(600-48-552)/2=0
    assert_eq!(ctx.rd.viewport, [0, 0, 800, 552]);
    assert_eq!(h.log, ["dirty:0,0", "dirty:799,599"]);
}

#[test]
fn viewport_viewsize_80_letterbox_offsets() {
    let mut inp = setup_input();
    inp.viewsize_cvar = 80;
    let mut ctx = ViewCtx::new(inp);
    ctx.setup_ref_def(&mut Recorder::default());
    // size=80: 640x480, x=(800-640)/2=80, y=(600-48-480)/2=36
    assert_eq!(ctx.rd.viewport, [80, 36, 640, 480]);
}

#[test]
fn viewport_viewsize_120_no_statusbar_size_capped_100() {
    let mut inp = setup_input();
    inp.viewsize_cvar = 120;
    let mut ctx = ViewCtx::new(inp);
    ctx.setup_ref_def(&mut Recorder::default());
    assert_eq!(ctx.rd.viewport, [0, 0, 800, 600]);
    let mut inp = setup_input();
    inp.viewsize_cvar = 110;
    let mut ctx = ViewCtx::new(inp);
    ctx.setup_ref_def(&mut Recorder::default());
    // sb=24: h=min(600,576)=576, y=(600-24-576)/2=0
    assert_eq!(ctx.rd.viewport, [0, 0, 800, 576]);
}

#[test]
fn setup_copies_scalars_and_viewent() {
    let mut ctx = ViewCtx::new(setup_input());
    ctx.setup_ref_def(&mut Recorder::default());
    assert_eq!(ctx.viewent.scale, 2.5);
    assert_eq!(ctx.viewent.modelindex, 7);
    assert_eq!(ctx.viewent.model, 70); // Recorder: idx*10
    assert_eq!(ctx.viewent.number, 4);
    assert_eq!(ctx.viewent.entity_type, ET_NORMAL);
    assert_eq!(ctx.viewent.index, 4);
    assert_eq!(ctx.rd.health, 87);
    assert_eq!(ctx.rd.playernum, 3);
    assert_eq!(ctx.rd.max_entities, 512);
    assert_eq!(ctx.rd.maxclients, 32);
    close(ctx.rd.time, 12.5, 1e-6);
    close(ctx.rd.frametime, 0.016, 1e-6);
    assert_eq!(ctx.rd.smoothing, 0);
    assert_eq!(ctx.rd.hardware, 1);
    assert_eq!(ctx.rd.only_client_draw, 0);
    assert_eq!(ctx.rd.next_view, 0);
}

#[test]
fn punchangle_predicted_branch_copied_verbatim() {
    let mut inp = setup_input();
    inp.is_predicted = true;
    inp.predicted = PredictedState {
        origin: [1.0, 2.0, 3.0],
        viewofs: [0.0, 0.0, 28.0],
        velocity: [100.0, -50.0, 0.0],
        punchangle: [-2.5, 1.25, 0.5],
        onground: 3,
        waterlevel: 2,
    };
    inp.frame.punchangle = [9.0, 9.0, 9.0];
    let mut ctx = ViewCtx::new(inp);
    ctx.setup_ref_def(&mut Recorder::default());
    assert_eq!(ctx.rd.punchangle, [-2.5, 1.25, 0.5]);
    assert_eq!(ctx.rd.simorg, [1.0, 2.0, 3.0]);
    assert_eq!(ctx.rd.simvel, [100.0, -50.0, 0.0]);
    assert_eq!(ctx.rd.viewheight, [0.0, 0.0, 28.0]);
    assert_eq!(ctx.rd.onground, 1); // 3 != -1
    assert_eq!(ctx.rd.waterlevel, 2);

    // predicted.onground == -1 (airborne sentinel) -> 0
    let mut inp = setup_input();
    inp.is_predicted = true;
    inp.predicted.onground = -1;
    let mut ctx = ViewCtx::new(inp);
    ctx.setup_ref_def(&mut Recorder::default());
    assert_eq!(ctx.rd.onground, 0);
}

#[test]
fn punchangle_frame_branch_and_demoplayback_fallback() {
    let mut inp = setup_input();
    inp.frame = FrameClient {
        origin: [4.0, 5.0, 6.0],
        view_ofs: [0.0, 0.0, 17.0],
        velocity: [1.0, 2.0, 3.0],
        punchangle: [3.0, -1.0, 0.25],
        flags: FL_ONGROUND | (1 << 3),
        waterlevel: 1,
    };
    inp.predicted.punchangle = [8.0, 8.0, 8.0];
    let mut ctx = ViewCtx::new(inp);
    ctx.setup_ref_def(&mut Recorder::default());
    assert_eq!(ctx.rd.punchangle, [3.0, -1.0, 0.25]);
    assert_eq!(ctx.rd.onground, 1);
    assert_eq!(ctx.rd.waterlevel, 1);

    // demoplayback запрещает predicted-ветку даже при is_predicted
    let mut inp = setup_input();
    inp.is_predicted = true;
    inp.demoplayback = true;
    inp.frame.flags = 0;
    inp.frame.punchangle = [7.0, 0.0, 0.0];
    inp.predicted.punchangle = [8.0, 0.0, 0.0];
    let mut ctx = ViewCtx::new(inp);
    ctx.setup_ref_def(&mut Recorder::default());
    assert_eq!(ctx.rd.punchangle, [7.0, 0.0, 0.0]);
    assert_eq!(ctx.rd.onground, 0);
    assert_eq!(ctx.rd.demoplayback, 1);
}

#[test]
fn fov_bound_and_calc() {
    // bound(10, x, 150) на входе setup_ref_def
    for (given, want) in [(5.0f32, 10.0f32), (200.0, 150.0), (90.0, 90.0)] {
        let mut inp = setup_input();
        inp.scr_fov = given;
        let mut ctx = ViewCtx::new(inp);
        ctx.setup_ref_def(&mut Recorder::default());
        close(ctx.setup.scr_fov, want, 1e-6);
    }
    // C-семантика bound при NaN: -> high
    assert_eq!(bound_f32(10.0, f32::NAN, 150.0), 150.0);

    // V_CalcFov(90, 800x600) = 2*atan(600/800 in tan-half terms) = 73.7398
    let mut fx = 90.0;
    close(v_calc_fov(&mut fx, 800.0, 600.0), 73.7398, 1e-3);
    // плохой fov сбрасывается в 90 до расчёта
    let mut fx = 200.0;
    close(v_calc_fov(&mut fx, 800.0, 600.0), 73.7398, 1e-3);
    close(fx, 90.0, 1e-6);
    let mut fx = 0.5;
    let _ = v_calc_fov(&mut fx, 640.0, 480.0);
    close(fx, 90.0, 1e-6);
}

#[test]
fn widescreen_adjust_fov_unlock() {
    // через setup: viewport 800x552 (viewsize 100), fov 90
    let mut inp = setup_input();
    inp.wide_screen = true;
    inp.adjust_fov_cvar = 1;
    let mut ctx = ViewCtx::new(inp);
    ctx.setup_ref_def(&mut Recorder::default());
    // fov_y для 800x552 = 2*atan(552/800)=69.2; adjust:
    // y=73.74 (640x480), новый fov_x=calc(&y,552,800):
    // 552/tan(36.87°)=736, 2*atan(800/736)=94.77 (>90) -> fov_y=y
    close(ctx.rd.fov_y, 73.7398, 1e-3);
    assert!(ctx.rd.fov_x > 90.0, "fov_x={}", ctx.rd.fov_x);
    close(ctx.rd.fov_x, 94.77, 0.05);

    // без cvar — adjust не вызывается
    let mut inp = setup_input();
    inp.wide_screen = true;
    let mut ctx = ViewCtx::new(inp);
    ctx.setup_ref_def(&mut Recorder::default());
    close(ctx.rd.fov_y, 69.2114, 0.01);

    // прямая проверка: 4:3 — no-op; 16:9 расширяет fov_x
    let (mut fx, mut fy) = (90.0f32, 70.0f32);
    v_adjust_fov(&mut fx, &mut fy, 640.0, 480.0, false);
    assert_eq!((fx, fy), (90.0, 70.0));
    let (mut fx, mut fy) = (90.0f32, 73.7398f32);
    v_adjust_fov(&mut fx, &mut fy, 1280.0, 720.0, false);
    close(fx, 106.26, 0.05);
    close(fy, 73.7398, 1e-3);
}

fn world_example() -> WorldBounds {
    WorldBounds {
        mins: [-500.0, -250.0, -10.0],
        maxs: [500.0, 250.0, 190.0],
        size: [1000.0, 500.0, 200.0],
    }
}

#[test]
fn overview_setup_rotated() {
    let mut ctx = ViewCtx::new(setup_input());
    ctx.gl_width = 800;
    ctx.gl_height = 600;
    ctx.setup_overview_state(&world_example());
    let ov = &ctx.overview;
    assert!(ov.rotated); // sizeY(500) <= sizeX(1000)
    // mapAspect=size[0]/size[1]=1000/500=2 > screen 1.333 -> aspect=2
    // flZoom=(8192/size[rotated=1]=500)/2=8.192
    close(ov.fl_zoom, 8.192, 1e-4);
    close(ov.z_near, 190.0, 1e-6);
    close(ov.z_far, -10.0, 1e-6);
    assert_eq!(ov.origin, [0.0, 0.0, 90.0]);
}

#[test]
fn overview_setup_not_rotated_screen_aspect_wins() {
    let mut ctx = ViewCtx::new(setup_input());
    ctx.gl_width = 1600;
    ctx.gl_height = 900; // 1.777...
    ctx.setup_overview_state(&WorldBounds {
        mins: [-200.0, -400.0, 0.0],
        maxs: [200.0, 400.0, 100.0],
        size: [400.0, 800.0, 100.0],
    });
    let ov = &ctx.overview;
    assert!(!ov.rotated);
    // mapAspect=size[1]/size[0]=2 > 1.777 -> 2; zoom=(8192/400)/2=10.24
    close(ov.fl_zoom, 10.24, 1e-4);
    assert_eq!(ov.origin, [0.0, 0.0, 50.0]);
}

#[test]
fn overview_cmds_rotated_positive_zoom() {
    let mut ctx = ViewCtx::new(setup_input());
    ctx.overview_enabled = 1;
    ctx.overview = RefOverview { rotated: true, fl_zoom: 2.0, ..Default::default() };
    ctx.process_overview_cmds(&UserCmd {
        buttons: IN_FORWARD | IN_RIGHT | IN_JUMP,
        upmove: 0.5,
    });
    let ov = &ctx.overview;
    close(ov.z_near, 1.0, 1e-6);
    close(ov.z_far, 1.0, 1e-6);
    close(ov.origin[1], -1.0, 1e-6); // origin[rotated=1] -= sign
    close(ov.origin[0], -1.0, 1e-6); // rotated: right -> origin[0] -= sign

    ctx.process_overview_cmds(&UserCmd { buttons: IN_ATTACK, upmove: 0.0 });
    close(ctx.overview.fl_zoom, 2.01, 1e-5);
    ctx.process_overview_cmds(&UserCmd { buttons: IN_ATTACK2, upmove: -1.0 });
    close(ctx.overview.fl_zoom, 2.0, 1e-5);
    close(ctx.overview.z_near, 0.0, 1e-6);
}

#[test]
fn overview_cmds_negative_zoom_sign_and_zero_guard() {
    let mut ctx = ViewCtx::new(setup_input());
    ctx.overview_enabled = 1;
    ctx.overview = RefOverview { rotated: false, fl_zoom: -0.01, ..Default::default() };
    ctx.process_overview_cmds(&UserCmd { buttons: IN_FORWARD | IN_RIGHT, upmove: 0.0 });
    // sign=-1, not rotated: origin[0] -= -1 -> +1; origin[1] += -1 -> -1
    close(ctx.overview.origin[0], 1.0, 1e-6);
    close(ctx.overview.origin[1], -1.0, 1e-6);
    // zoom уходит ровно в 0 -> 0.0001
    ctx.process_overview_cmds(&UserCmd { buttons: IN_ATTACK, upmove: 0.0 });
    assert_eq!(ctx.overview.fl_zoom, 0.0001);

    // выключено — no-op
    let mut ctx2 = ViewCtx::new(setup_input());
    ctx2.overview = RefOverview { fl_zoom: 3.0, ..Default::default() };
    ctx2.process_overview_cmds(&UserCmd { buttons: IN_ATTACK | IN_JUMP, upmove: 1.0 });
    assert_eq!(ctx2.overview.fl_zoom, 3.0);
    assert_eq!(ctx2.overview.z_far, 0.0);
}

#[test]
fn overview_merge_numeric_and_angles_table() {
    // (rotated, zoom<0) -> viewangles[2]
    for (rotated, zoom, want_z) in [(true, 1.0f32, 0.0f32), (true, -1.0, 180.0), (false, 1.0, 90.0), (false, -1.0, -90.0)] {
        let mut ctx = ViewCtx::new(setup_input());
        ctx.overview_enabled = 1;
        ctx.gl_width = 800;
        ctx.gl_height = 600;
        ctx.overview = RefOverview {
            origin: [10.0, 20.0, 30.0],
            rotated,
            z_far: -10.0,
            z_near: 190.0,
            fl_zoom: zoom * 4.096,
            ..Default::default()
        };
        let mut h = Recorder::default();
        ctx.merge_overview_refdef(&mut h);
        assert_eq!(ctx.rd.viewangles, [90.0, 90.0, want_z], "rotated={rotated} zoom={zoom}");
        assert_eq!(ctx.rd.vieworg, [10.0, 20.0, 180.0]); // zFar+zNear=180
        assert_eq!(h.ortho.len(), 1);
        assert_eq!(h.debug_lines.len(), 1);
        if rotated && zoom > 0.0 {
            // size_x=8192/4.096=2000, size_y=8192/(4.096*4/3)=1500
            close(ctx.overview.x_left, -1000.0, 1e-3);
            close(ctx.overview.x_right, 1000.0, 1e-3);
            close(ctx.overview.x_top, -750.0, 1e-3);
            close(ctx.overview.x_bottom, 750.0, 1e-3);
            let (mins, maxs) = h.ortho[0];
            // mins[!rot=0]+=xLeft, maxs[!rot]+=xRight, mins[rot=1]+=xTop, maxs[rot]+=xBottom
            close(mins[0], -990.0, 1e-3);
            close(mins[1], -730.0, 1e-3);
            close(maxs[0], 1010.0, 1e-3);
            close(maxs[1], 770.0, 1e-3);
            assert!(h.debug_lines[0].contains("Zoom 4.10"), "{}", h.debug_lines[0]);
            assert!(h.debug_lines[0].contains("Rotated 1"), "{}", h.debug_lines[0]);
        }
    }
    // disabled -> no-op
    let mut ctx = ViewCtx::new(setup_input());
    let mut h = Recorder::default();
    ctx.merge_overview_refdef(&mut h);
    assert!(h.ortho.is_empty());
}

#[test]
fn overview_script_text_exact() {
    let mut ctx = ViewCtx::new(setup_input());
    ctx.overview = RefOverview {
        origin: [10.0, 20.0, 30.0],
        rotated: true,
        z_far: -10.0,
        fl_zoom: 4.096,
        ..Default::default()
    };
    let want = "// overview description file for de_dust2.bsp\n\nglobal\n{\n\tZOOM\t4.10\n\tORIGIN\t10\t20\t-9\n\tROTATED\t1\n}\n\nlayer\n{\n\tIMAGE\t\"overviews/de_dust2.bmp\"\n\tHEIGHT\t-9\n}\n";
    assert_eq!(ctx.overview_script_text("de_dust2"), want);

    struct Fs(bool, &'static str);
    impl OverviewFs for Fs {
        fn write_file(&mut self, path: &str, contents: &str) -> bool {
            assert_eq!(path, "overviews/de_dust2.txt");
            assert_eq!(contents, self.1);
            self.0
        }
    }
    assert!(ctx.write_overview_script("de_dust2", &mut Fs(true, want)));
    assert!(!ctx.write_overview_script("de_dust2", &mut Fs(false, want)));
}

#[test]
fn show_textures_edges() {
    let mut ctx = ViewCtx::new(setup_input());
    // disabled
    assert_eq!(ctx.process_show_textures_cmds(&UserCmd { buttons: IN_RIGHT, ..Default::default() }, 0, 5), None);
    // press (0 -> RIGHT): released пуст
    assert_eq!(ctx.process_show_textures_cmds(&UserCmd { buttons: IN_RIGHT, ..Default::default() }, 1, 5), None);
    // release: +1
    assert_eq!(ctx.process_show_textures_cmds(&UserCmd::default(), 1, 5), Some(6));
    // press LEFT, release LEFT: -1 с полом 1
    let _ = ctx.process_show_textures_cmds(&UserCmd { buttons: IN_LEFT, ..Default::default() }, 1, 1);
    assert_eq!(ctx.process_show_textures_cmds(&UserCmd::default(), 1, 1), Some(1));
    // оба отпущены в одном кадре: right ставит 6, left следом -> 5 (как C)
    let _ = ctx.process_show_textures_cmds(&UserCmd { buttons: IN_RIGHT | IN_LEFT, ..Default::default() }, 1, 5);
    assert_eq!(ctx.process_show_textures_cmds(&UserCmd::default(), 1, 5), Some(5));
}

#[test]
fn calc_refdef_loop_nextview() {
    let mut ctx = ViewCtx::new(setup_input());
    ctx.rd.viewport = [10, 20, 300, 200];
    ctx.rd.only_client_draw = 1;
    let mut h = Recorder::default();
    h.next_views = vec![1, 0];
    ctx.calc_ref_def(&mut h);
    assert_eq!(
        h.log,
        [
            "2d:false",
            "framecount++",
            "calc",
            "render:true:only=1", // onlyClientDraw сбрасывается ПОСЛЕ render
            "calc",
            "render:true:only=0",
            "sv_debug_tri",
            "dirty:10,20",
            "dirty:309,219",
        ]
    );
    assert_eq!(ctx.rd.only_client_draw, 0);
}

#[test]
fn render_view_guards_and_setup_branch() {
    // video не готов -> полный no-op
    let mut ctx = ViewCtx::new(setup_input());
    let mut st = RenderViewState::default();
    let mut h = Recorder::default();
    ctx.render_view(&mut st, &mut h);
    assert!(h.log.is_empty());

    // UI виден, renderworld выкл, не background -> no-op
    let mut st = RenderViewState { video_prepped: true, ui_visible: true, ..Default::default() };
    ctx.render_view(&mut st, &mut h);
    assert!(h.log.is_empty());

    // frame невалиден: setup пропускается, но calc всё равно идёт
    let mut st = RenderViewState { video_prepped: true, force_refdef: true, ..Default::default() };
    ctx.render_view(&mut st, &mut h);
    assert!(st.force_refdef); // сброс только внутри ветки setup
    assert!(h.log.contains(&"calc".to_string()));
    assert!(!h.log.contains(&"clear".to_string()));

    // валидный кадр + force_refdef: clear/add/setup, force сброшен
    let mut h = Recorder::default();
    let mut st = RenderViewState { video_prepped: true, frame_valid: true, force_refdef: true, ..Default::default() };
    ctx.rd.paused = 1; // paused не блокирует при force_refdef
    ctx.render_view(&mut st, &mut h);
    assert!(!st.force_refdef);
    assert_eq!(&h.log[..3], ["clear", "addent", "dirty:0,0"]);
}

fn pre_state() -> PreRenderState {
    PreRenderState {
        glw_initialized: true,
        host_state: HostState::Frame,
        force_draw_version: false,
        force_draw_version_time: 0.0,
        realtime: 100.0,
        disable_screen: 0.0,
        timeout: 10.0,
        refdef_paused: false,
    }
}

#[test]
fn pre_render_guards() {
    let mut h = Recorder::default();
    let mut s = pre_state();
    assert!(pre_render(&mut s, &mut h));
    assert_eq!(h.frames, [true]); // begin_frame(!paused)

    let mut s = PreRenderState { glw_initialized: false, ..pre_state() };
    assert!(!pre_render(&mut s, &mut h));

    let mut s = PreRenderState { host_state: HostState::NoFocus, ..pre_state() };
    assert!(!pre_render(&mut s, &mut h));
    // force_draw_version в будущем пробивает NoFocus
    let mut s = PreRenderState {
        host_state: HostState::NoFocus,
        force_draw_version: true,
        force_draw_version_time: 101.0,
        ..pre_state()
    };
    assert!(pre_render(&mut s, &mut h));
    // в прошлом — нет
    let mut s = PreRenderState {
        host_state: HostState::NoFocus,
        force_draw_version: true,
        force_draw_version_time: 99.0,
        ..pre_state()
    };
    assert!(!pre_render(&mut s, &mut h));

    let mut s = PreRenderState { host_state: HostState::Sleep, ..pre_state() };
    assert!(!pre_render(&mut s, &mut h));

    // loading plaque: не истёк — false, disable_screen цел; истёк — сброс + false
    let mut s = PreRenderState { disable_screen: 95.0, ..pre_state() };
    assert!(!pre_render(&mut s, &mut h));
    close(s.disable_screen, 95.0, 1e-6);
    let mut s = PreRenderState { disable_screen: 80.0, ..pre_state() };
    assert!(!pre_render(&mut s, &mut h));
    close(s.disable_screen, 0.0, 1e-6);
    assert!(h.log.contains(&"timeout_msg".to_string()));

    // paused -> begin_frame(false), но true
    let mut h = Recorder::default();
    let mut s = PreRenderState { refdef_paused: true, ..pre_state() };
    assert!(pre_render(&mut s, &mut h));
    assert_eq!(h.frames, [false]);
}

#[test]
fn post_render_order_active_normal() {
    let mut h = Recorder::default();
    post_render(&PostRenderInput { active: true, scrshot_action: ScrshotAction::Normal }, 42.0, &mut h);
    assert_eq!(
        h.log,
        [
            "2d:true", "tile_clear", "hud_active", "vgui", "touch", "rspeeds", "netspeeds",
            "fps", "strobe", "pos", "ortho_tri", "demo_rec", "showtex", "hud_chlvl",
            "console", "ui_menu", "netgraph", "version", "debug_last", "s_extra",
            "screenshot", "end",
        ]
    );
    assert_eq!(h.menu_time, [42.0]);
}

#[test]
fn post_render_plaque_skips_2d_but_screenshot_still() {
    let mut h = Recorder::default();
    post_render(&PostRenderInput { active: false, scrshot_action: ScrshotAction::Plaque }, 1.0, &mut h);
    assert_eq!(h.log, ["2d:true", "screenshot", "end"]);
    // snapshot — тоже draw_2d, но без active-блока
    let mut h = Recorder::default();
    post_render(&PostRenderInput { active: false, scrshot_action: ScrshotAction::Snapshot }, 1.0, &mut h);
    assert!(!h.log.contains(&"hud_active".to_string()));
    assert!(h.log.contains(&"touch".to_string()));
    // inactive тоже draw_2d
    let mut h = Recorder::default();
    post_render(&PostRenderInput { active: false, scrshot_action: ScrshotAction::Inactive }, 1.0, &mut h);
    assert!(h.log.contains(&"fps".to_string()));
}
