//! Порт `engine/client/cl_view.c` (Xash3D): настройка refdef на кадр,
//! овервью (setup/cmds/merge/script), r_showtextures-навигация и
//! оркестрация RenderView/PreRender/PostRender.
//!
//! Боббинг и затухание punchangle в этом файле НЕ считаются: punchangle
//! только копируется в refdef (predicted или frame), а сам bob/punch —
//! в клиентской DLL (`pfnCalcRefdef`, вызывается через [`ViewHost`]).
//!
//! Типы `RefParams`/`RefOverview`/`UserCmd`, константы IN_*/FL_* и
//! `v_calc_fov`/`v_adjust_fov` (канонично — `common/ref_params.h`,
//! `common/const.h`, `engine/client/gl_rmath.c`) помечены `dedup`:
//! здесь минимальные локальные копии для автономного крейта.

/// dedup: `FL_ONGROUND` (common/const.h:32)
pub const FL_ONGROUND: u32 = 1 << 9;
/// dedup: биты usercmd (common/const.h:659-670)
pub const IN_ATTACK: u32 = 1 << 0;
pub const IN_JUMP: u32 = 1 << 1;
pub const IN_DUCK: u32 = 1 << 2;
pub const IN_FORWARD: u32 = 1 << 3;
pub const IN_BACK: u32 = 1 << 4;
pub const IN_LEFT: u32 = 1 << 7;
pub const IN_RIGHT: u32 = 1 << 8;
pub const IN_MOVELEFT: u32 = 1 << 9;
pub const IN_MOVERIGHT: u32 = 1 << 10;
pub const IN_ATTACK2: u32 = 1 << 11;
/// dedup: `ET_NORMAL` (common/entity_types.h:19)
pub const ET_NORMAL: i32 = 0;

pub type Vec3 = [f32; 3];

/// C-макрос `bound(low,num,high)` = `boundmin(boundmax(num,high),low)`
/// с тернарными семантиками (важно для NaN: boundmax(NaN,h)=h).
pub fn bound_f32(low: f32, num: f32, high: f32) -> f32 {
    let boundmax = if num < high { num } else { high };
    if boundmax >= low { boundmax } else { low }
}

/// C `max(a,b)` = `a > b ? a : b` (common/port.h:113).
pub fn max_f32_c(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}

const DEG2RAD: f32 = core::f32::consts::PI / 180.0;
const RAD2DEG: f32 = 180.0 / core::f32::consts::PI;

/// dedup: `V_CalcFov` (engine/client/gl_rmath.c:28). При плохом FOV
/// сбрасывает `*fov_x` в 90 (сообщение об ошибке — на стороне хоста).
pub fn v_calc_fov(fov_x: &mut f32, width: f32, height: f32) -> f32 {
    if *fov_x < 1.0 || *fov_x > 170.0 {
        *fov_x = 90.0;
    }
    let x = width / ((*fov_x * DEG2RAD) * 0.5).tan();
    let half_fov_y = (height / x).atan();
    half_fov_y * RAD2DEG * 2.0
}

/// dedup: `V_AdjustFov` (engine/client/gl_rmath.c:50, lock_x=false).
/// Ветка lock_x считается в f64, как C-выражение с double-константами.
pub fn v_adjust_fov(fov_x: &mut f32, fov_y: &mut f32, width: f32, height: f32, lock_x: bool) {
    if width * 3.0 == 4.0 * height || width * 4.0 == height * 5.0 {
        return; // 4:3 или 5:4
    }
    if lock_x {
        let (w, h, y) = (width as f64, height as f64, *fov_y as f64);
        *fov_y = (2.0 * ((w * 3.0) / (h * 4.0) * (y * core::f64::consts::PI / 360.0 * 0.5).tan()).atan() * 360.0 / core::f64::consts::PI) as f32;
        return;
    }
    let mut y = v_calc_fov(fov_x, 640.0, 480.0);
    let x = *fov_x;
    *fov_x = v_calc_fov(&mut y, height, width);
    if *fov_x < x {
        *fov_x = x;
    } else {
        *fov_y = y;
    }
}

/// dedup: минимальная копия `ref_params_t` (common/ref_params.h:19),
/// только поля, которые трогает cl_view.c.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RefParams {
    pub vieworg: Vec3,
    pub viewangles: Vec3,
    pub frametime: f32,
    pub time: f32,
    pub paused: i32,
    pub spectator: i32,
    pub onground: i32,
    pub waterlevel: i32,
    pub simvel: Vec3,
    pub simorg: Vec3,
    pub viewheight: Vec3,
    pub health: i32,
    pub viewsize: f32,
    pub punchangle: Vec3,
    pub maxclients: i32,
    pub playernum: i32,
    pub max_entities: i32,
    pub demoplayback: i32,
    pub hardware: i32,
    pub smoothing: i32,
    pub viewport: [i32; 4],
    pub next_view: i32,
    pub only_client_draw: i32,
    pub fov_x: f32,
    pub fov_y: f32,
}

/// dedup: минимальная копия `ref_overview_t` (common/ref_params.h:76).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RefOverview {
    pub origin: Vec3,
    pub rotated: bool,
    pub x_left: f32,
    pub x_right: f32,
    pub x_top: f32,
    pub x_bottom: f32,
    pub z_far: f32,
    pub z_near: f32,
    pub fl_zoom: f32,
}

/// dedup: минимальный `usercmd_t` (поля, читаемые cl_view.c).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct UserCmd {
    pub buttons: u32,
    pub upmove: f32,
}

/// dedup: `cl_predicted_data_t` (engine/client/client.h:117) — минимально.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PredictedState {
    pub origin: Vec3,
    pub viewofs: Vec3,
    pub velocity: Vec3,
    pub punchangle: Vec3,
    pub onground: i32,
    pub waterlevel: i32,
}

/// dedup: `cl.frame.client` — минимально.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FrameClient {
    pub origin: Vec3,
    pub view_ofs: Vec3,
    pub velocity: Vec3,
    pub punchangle: Vec3,
    pub flags: u32,
    pub waterlevel: i32,
}

/// Минимальная view-сущность (`clgame.viewent` + её curstate).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ViewEnt {
    pub scale: f32,
    pub modelindex: i32,
    pub model: i32,
    pub number: i32,
    pub entity_type: i32,
    pub index: i32,
}

/// Границы мира (`world` в gl_local) для V_SetupOverviewState.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct WorldBounds {
    pub mins: Vec3,
    pub maxs: Vec3,
    pub size: Vec3,
}

/// Все скаляры/векторы, которые V_SetupRefDef читает из глобалок движка.
/// `scr_fov` — `cl.scr_fov`, мутируется clamp'ом как в C.
#[derive(Debug, Clone, PartialEq)]
pub struct SetupRefDefInput {
    pub wave_height: f32,
    pub predicted_viewmodel: i32,
    pub playernum: i32,
    pub health: i32,
    pub max_entities: i32,
    pub maxclients: i32,
    pub time: f32,
    pub frametime: f32,
    pub demoplayback: bool,
    pub viewsize_cvar: i32,
    pub spectator: bool,
    pub scr_fov: f32,
    pub scr_width: i32,
    pub scr_height: i32,
    pub wide_screen: bool,
    pub adjust_fov_cvar: i32,
    pub is_predicted: bool,
    pub predicted: PredictedState,
    pub frame: FrameClient,
}

impl Default for SetupRefDefInput {
    fn default() -> Self {
        Self {
            wave_height: 0.0,
            predicted_viewmodel: 0,
            playernum: 0,
            health: 0,
            max_entities: 0,
            maxclients: 0,
            time: 0.0,
            frametime: 0.0,
            demoplayback: false,
            viewsize_cvar: 100,
            spectator: false,
            scr_fov: 90.0,
            scr_width: 0,
            scr_height: 0,
            wide_screen: false,
            adjust_fov_cvar: 0,
            is_predicted: false,
            predicted: PredictedState::default(),
            frame: FrameClient::default(),
        }
    }
}

/// Per-frame вход runtime view API ([`compute_frame_view`]).
/// `realtime` -> `cl.time` -> `refdef.time` (cl_view.c:56; в C
/// `ref_params_t::time` — `float`, здесь `f64` под хост-таймер W2-B019,
/// при передаче в [`RefParams`] кастится `as f32` как C-сторона),
/// `frametime` -> `host.frametime` -> `refdef.frametime` (cl_view.c:57),
/// `fov` -> cvar `scr_fov` (`cl.scr_fov`, bound 10..150 в cl_view.c:89),
/// `scr_width`/`scr_height` -> cvars `scr_width`/`scr_height`
/// (cl_view.c:78-79).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameViewInput {
    pub realtime: f64,
    pub frametime: f64,
    pub fov: f32,
    pub scr_width: i32,
    pub scr_height: i32,
}

impl Default for FrameViewInput {
    fn default() -> Self {
        Self { realtime: 0.0, frametime: 0.0, fov: 90.0, scr_width: 640, scr_height: 480 }
    }
}

/// Состояние вида на кадр (runtime view API): источники `V_SetupRefDef`.
/// `origin` -> `cl.frame.client.origin` (-> `refdef.simorg`, cl_view.c:111;
/// нейтральный wrapper идёт frame-веткой, predicted — через
/// [`SetupRefDefInput`]), `view_ofs` -> `refdef.viewheight` (cl_view.c:112),
/// `velocity` -> `refdef.simvel` (cl_view.c:113), `punchangle` ->
/// `refdef.punchangle` (cl_view.c:114), `viewsize` -> cvar
/// `scr_viewsize->integer` (-> `refdef.viewsize`, viewport; cl_view.c:61,76).
/// `angles` — клиентские view angles: в C их ставит `pfnCalcRefdef`,
/// здесь копируются в `refdef.viewangles` (+ punchangle, см. [`compute_frame_view`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameViewState {
    pub origin: Vec3,
    pub angles: Vec3,
    pub view_ofs: Vec3,
    pub velocity: Vec3,
    pub punchangle: Vec3,
    /// `scr_viewsize->integer`; по умолчанию 120 = полный экран
    /// (в C: `sb_lines = 0`, `size = min(viewsize, 100) = 100`).
    pub viewsize: i32,
}

impl Default for FrameViewState {
    fn default() -> Self {
        Self {
            origin: [0.0; 3],
            angles: [0.0; 3],
            view_ofs: [0.0; 3],
            velocity: [0.0; 3],
            punchangle: [0.0; 3],
            viewsize: 120,
        }
    }
}

fn finite_or_zero(v: f32) -> f32 {
    if v.is_finite() { v } else { 0.0 }
}

fn finite_vec3(v: Vec3) -> Vec3 {
    [finite_or_zero(v[0]), finite_or_zero(v[1]), finite_or_zero(v[2])]
}

/// dedup: `connstate_t`/`scrshot_t` — только используемые ветки.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScrshotAction {
    Inactive,
    Normal,
    Snapshot,
    Plaque,
    Savegame,
    Demoshot,
    Envshot,
    Skyshot,
    Mapshot,
}

/// dedup: `hoststate_t` (engine/common/common.h) — используемые ветки.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostState {
    Frame,
    NoFocus,
    Sleep,
    Other,
}

/// Зависимости рендера/движка. Реальная реализация — TODO при интеграции
/// с рендером; все методы по умолчанию no-op, кроме FOV (честный порт
/// из gl_rmath.c) и `model_handle` (по умолчанию возвращает index).
pub trait ViewHost {
    fn calc_fov(&mut self, fov_x: &mut f32, width: f32, height: f32) -> f32 {
        v_calc_fov(fov_x, width, height)
    }
    fn adjust_fov(&mut self, fov_x: &mut f32, fov_y: &mut f32, w: f32, h: f32, lock_x: bool) {
        v_adjust_fov(fov_x, fov_y, w, h, lock_x)
    }
    fn model_handle(&mut self, modelindex: i32) -> i32 {
        modelindex
    }
    fn add_dirty_point(&mut self, _x: i32, _y: i32) {}
    fn set_ortho_bounds(&mut self, _mins: [f32; 2], _maxs: [f32; 2]) {}
    fn overview_debug(&mut self, _text: &str) {}
    fn set_2d_mode(&mut self, _on: bool) {}
    fn inc_framecount(&mut self) {}
    /// Клиентская DLL: `pfnCalcRefdef` (там живут bob/punch/decay).
    fn client_calc_refdef(&mut self, _rd: &mut RefParams) {}
    fn render_frame(&mut self, _rd: &RefParams, _draw_world: bool) {}
    fn draw_debug_triangles(&mut self) {}
    fn clear_scene(&mut self) {}
    fn add_entities(&mut self) {}
    fn begin_frame(&mut self, _draw: bool) {}
    fn end_frame(&mut self) {}
    fn msg_dev_loading_timeout(&mut self) {}
    // V_PostRender draw calls (порядок — в post_render)
    fn tile_clear(&mut self) {}
    fn draw_hud_active(&mut self) {}
    fn vgui_paint(&mut self) {}
    fn touch_draw(&mut self) {}
    fn rspeeds(&mut self) {}
    fn netspeeds(&mut self) {}
    fn draw_fps(&mut self) {}
    fn strobe_draw_debug_info(&mut self) {}
    fn draw_pos(&mut self) {}
    fn draw_ortho_triangles(&mut self) {}
    fn draw_demo_recording(&mut self) {}
    fn show_textures(&mut self) {}
    fn draw_hud_changelevel(&mut self) {}
    fn draw_console(&mut self) {}
    fn ui_update_menu(&mut self, _realtime: f32) {}
    fn draw_net_graph(&mut self) {}
    fn draw_version(&mut self) {}
    fn draw_debug(&mut self) {}
    fn extra_update(&mut self) {}
    fn make_screenshot(&mut self) {}
    /// Runtime view API: состояние вида на кадр для [`compute_frame_view`].
    /// Нейтральный дефолт — нули + `viewsize = 120` (полный экран);
    /// `RealClientHost` (W2-B019) переопределяет на свои origin/angles/
    /// view_ofs/velocity/punchangle/viewsize.
    fn frame_view_state(&self) -> FrameViewState {
        FrameViewState::default()
    }
}

/// Файловая зависимость V_WriteOverviewScript (`FS_Open("w")`+printf).
pub trait OverviewFs {
    /// Записать файл целиком; false = не удалось открыть (C: тихий return).
    fn write_file(&mut self, path: &str, contents: &str) -> bool;
}

#[derive(Debug, Clone, Default)]
pub struct ViewCtx {
    pub rd: RefParams,
    pub viewent: ViewEnt,
    pub overview: RefOverview,
    pub setup: SetupRefDefInput,
    /// `gl_overview->integer`
    pub overview_enabled: i32,
    /// `glState.width/height` (для overview-aspect)
    pub gl_width: i32,
    pub gl_height: i32,
    /// static oldbuttons из V_ProcessShowTexturesCmds
    pub show_textures_oldbuttons: u32,
}

impl ViewCtx {
    pub fn new(setup: SetupRefDefInput) -> Self {
        Self { setup, ..Default::default() }
    }

    /// V_SetupRefDef (cl_view.c:36).
    pub fn setup_ref_def(&mut self, host: &mut dyn ViewHost) {
        let inp = &mut self.setup;
        self.viewent.scale = inp.wave_height;
        self.viewent.modelindex = inp.predicted_viewmodel;
        let modelindex = inp.predicted_viewmodel;
        self.viewent.model = host.model_handle(modelindex);
        self.viewent.number = inp.playernum + 1;
        self.viewent.entity_type = ET_NORMAL;
        self.viewent.index = inp.playernum + 1;

        let rd = &mut self.rd;
        rd.health = inp.health;
        rd.playernum = inp.playernum;
        rd.max_entities = inp.max_entities;
        rd.maxclients = inp.maxclients;
        rd.time = inp.time;
        rd.frametime = inp.frametime;
        rd.demoplayback = inp.demoplayback as i32;
        rd.smoothing = 0;
        rd.viewsize = inp.viewsize_cvar as f32;
        rd.only_client_draw = 0;
        rd.hardware = 1;
        rd.spectator = inp.spectator as i32;
        rd.next_view = 0;

        let (sw, sh) = (inp.scr_width, inp.scr_height);
        host.add_dirty_point(0, 0);
        host.add_dirty_point(sw - 1, sh - 1);

        let viewsize = inp.viewsize_cvar;
        let sb_lines: i32 = if viewsize >= 120 {
            0
        } else if viewsize >= 110 {
            24
        } else {
            48
        };
        let size = if viewsize < 100 { viewsize } else { 100 };
        rd.viewport[2] = sw * size / 100;
        rd.viewport[3] = sh * size / 100;
        if rd.viewport[3] > sh - sb_lines {
            rd.viewport[3] = sh - sb_lines;
        }
        if rd.viewport[3] > sh {
            rd.viewport[3] = sh;
        }
        rd.viewport[0] = (sw - rd.viewport[2]) / 2;
        rd.viewport[1] = (sh - sb_lines - rd.viewport[3]) / 2;

        inp.scr_fov = bound_f32(10.0, inp.scr_fov, 150.0);
        rd.fov_x = inp.scr_fov;
        rd.fov_y = host.calc_fov(&mut rd.fov_x, rd.viewport[2] as f32, rd.viewport[3] as f32);
        if inp.wide_screen && inp.adjust_fov_cvar != 0 {
            let (vp2, vp3) = (rd.viewport[2] as f32, rd.viewport[3] as f32);
            host.adjust_fov(&mut rd.fov_x, &mut rd.fov_y, vp2, vp3, false);
        }

        if inp.is_predicted && !inp.demoplayback {
            rd.simorg = inp.predicted.origin;
            rd.simvel = inp.predicted.velocity;
            rd.viewheight = inp.predicted.viewofs;
            rd.punchangle = inp.predicted.punchangle;
            rd.onground = (inp.predicted.onground != -1) as i32;
            rd.waterlevel = inp.predicted.waterlevel;
        } else {
            rd.simorg = inp.frame.origin;
            rd.viewheight = inp.frame.view_ofs;
            rd.simvel = inp.frame.velocity;
            rd.punchangle = inp.frame.punchangle;
            rd.onground = (inp.frame.flags & FL_ONGROUND != 0) as i32;
            rd.waterlevel = inp.frame.waterlevel;
        }
    }

    /// V_SetupOverviewState (cl_view.c:127).
    pub fn setup_overview_state(&mut self, world: &WorldBounds) {
        let ov = &mut self.overview;
        ov.rotated = world.size[1] <= world.size[0];
        let (rot, not_rot) = (ov.rotated as usize, (!ov.rotated) as usize);
        let map_aspect = world.size[not_rot] / world.size[rot];
        let screen_aspect = self.gl_width as f32 / self.gl_height as f32;
        let aspect = max_f32_c(map_aspect, screen_aspect);
        ov.z_near = world.maxs[2];
        ov.z_far = world.mins[2];
        ov.fl_zoom = (8192.0f32 / world.size[rot]) / aspect;
        // VectorAverage(mins, maxs, origin)
        ov.origin = [
            (world.mins[0] + world.maxs[0]) * 0.5,
            (world.mins[1] + world.maxs[1]) * 0.5,
            (world.mins[2] + world.maxs[2]) * 0.5,
        ];
    }

    /// Текст overview-скрипта (формат V_WriteOverviewScript, cl_view.c:164).
    pub fn overview_script_text(&self, mapname: &str) -> String {
        let ov = &self.overview;
        format!(
            "// overview description file for {mapname}.bsp\n\nglobal\n{{\n\tZOOM\t{:.2}\n\tORIGIN\t{:.0}\t{:.0}\t{:.0}\n\tROTATED\t{}\n}}\n\nlayer\n{{\n\tIMAGE\t\"overviews/{mapname}.bmp\"\n\tHEIGHT\t{:.0}\n}}\n",
            ov.fl_zoom,
            ov.origin[0],
            ov.origin[1],
            ov.z_far + 1.0,
            ov.rotated as i32,
            ov.z_far + 1.0,
        )
    }

    /// V_WriteOverviewScript (cl_view.c:153). False, если файл не открылся.
    pub fn write_overview_script(&self, mapname: &str, fs: &mut dyn OverviewFs) -> bool {
        let text = self.overview_script_text(mapname);
        fs.write_file(&format!("overviews/{mapname}.txt"), &text)
    }

    /// V_ProcessOverviewCmds (cl_view.c:184).
    pub fn process_overview_cmds(&mut self, cmd: &UserCmd) {
        if self.overview_enabled == 0 {
            return;
        }
        let ov = &mut self.overview;
        let sign: f32 = if ov.fl_zoom < 0.0 { -1.0 } else { 1.0 };

        if cmd.upmove > 0.0 {
            ov.z_near += 1.0;
        } else if cmd.upmove < 0.0 {
            ov.z_near -= 1.0;
        }
        if cmd.buttons & IN_JUMP != 0 {
            ov.z_far += 1.0;
        } else if cmd.buttons & IN_DUCK != 0 {
            ov.z_far -= 1.0;
        }
        let rot = ov.rotated;
        if cmd.buttons & IN_FORWARD != 0 {
            ov.origin[rot as usize] -= sign * 1.0;
        } else if cmd.buttons & IN_BACK != 0 {
            ov.origin[rot as usize] += sign * 1.0;
        }
        if rot {
            if cmd.buttons & (IN_RIGHT | IN_MOVERIGHT) != 0 {
                ov.origin[0] -= sign * 1.0;
            } else if cmd.buttons & (IN_LEFT | IN_MOVELEFT) != 0 {
                ov.origin[0] += sign * 1.0;
            }
        } else if cmd.buttons & (IN_RIGHT | IN_MOVERIGHT) != 0 {
            ov.origin[1] += sign * 1.0;
        } else if cmd.buttons & (IN_LEFT | IN_MOVELEFT) != 0 {
            ov.origin[1] -= sign * 1.0;
        }

        if cmd.buttons & IN_ATTACK != 0 {
            ov.fl_zoom += 0.01;
        } else if cmd.buttons & IN_ATTACK2 != 0 {
            ov.fl_zoom -= 0.01;
        }
        if ov.fl_zoom == 0.0 {
            ov.fl_zoom = 0.0001; // защита от деления на ноль
        }
    }

    /// V_MergeOverviewRefdef (cl_view.c:230).
    pub fn merge_overview_refdef(&mut self, host: &mut dyn ViewHost) {
        if self.overview_enabled == 0 {
            return;
        }
        let aspect = self.gl_width as f32 / self.gl_height as f32;
        let ov = &mut self.overview;
        let size_x = (8192.0f32 / ov.fl_zoom).abs();
        let size_y = (8192.0f32 / (ov.fl_zoom * aspect)).abs();
        ov.x_left = -(size_x / 2.0);
        ov.x_right = size_x / 2.0;
        ov.x_top = -(size_y / 2.0);
        ov.x_bottom = size_y / 2.0;

        if self.overview_enabled == 1 {
            host.overview_debug(&format!(
                " Overview: Zoom {:.2}, Map Origin ({:.2}, {:.2}, {:.2}), Z Min {:.2}, Z Max {:.2}, Rotated {}\n",
                ov.fl_zoom, ov.origin[0], ov.origin[1], ov.origin[2], ov.z_near, ov.z_far,
                ov.rotated as i32
            ));
        }

        let rd = &mut self.rd;
        rd.vieworg = ov.origin;
        rd.vieworg[2] = ov.z_far + ov.z_near;
        let mut mins = [rd.vieworg[0], rd.vieworg[1]];
        let mut maxs = mins;
        let (rot, not_rot) = (ov.rotated as usize, (!ov.rotated) as usize);
        mins[not_rot] += ov.x_left;
        maxs[not_rot] += ov.x_right;
        mins[rot] += ov.x_top;
        maxs[rot] += ov.x_bottom;

        rd.viewangles = [
            90.0,
            90.0,
            if ov.rotated {
                if ov.fl_zoom < 0.0 { 180.0 } else { 0.0 }
            } else if ov.fl_zoom < 0.0 {
                -90.0
            } else {
                90.0
            },
        ];
        host.set_ortho_bounds(mins, maxs);
    }

    /// V_ProcessShowTexturesCmds (cl_view.c:281).
    /// Возвращает последнее установленное значение cvar (Cvar_SetFloat
    /// вызывается последовательно: right может быть перезатёрт left'ом
    /// в том же кадре). `enabled` — `gl_showtextures->integer`.
    pub fn process_show_textures_cmds(&mut self, cmd: &UserCmd, enabled: i32, current: i32) -> Option<i32> {
        if enabled == 0 {
            return None;
        }
        let changed = self.show_textures_oldbuttons ^ cmd.buttons;
        let released = changed & !cmd.buttons;
        let mut value = current;
        let mut set = None;
        if released & (IN_RIGHT | IN_MOVERIGHT) != 0 {
            value += 1;
            set = Some(value);
        }
        if released & (IN_LEFT | IN_MOVELEFT) != 0 {
            value = i32::max(1, value - 1);
            set = Some(value);
        }
        self.show_textures_oldbuttons = cmd.buttons;
        set
    }

    /// V_CalcRefDef (cl_view.c:307): do-while по nextView.
    pub fn calc_ref_def(&mut self, host: &mut dyn ViewHost) {
        host.set_2d_mode(false);
        host.inc_framecount();
        loop {
            // pfnCalcRefdef может трогать поля rd напрямую.
            let mut rd = core::mem::take(&mut self.rd);
            host.client_calc_refdef(&mut rd);
            self.rd = rd;
            self.merge_overview_refdef(host);
            host.render_frame(&self.rd, true);
            self.rd.only_client_draw = 0;
            if self.rd.next_view == 0 {
                break;
            }
        }
        host.draw_debug_triangles();
        let vp = self.rd.viewport;
        host.add_dirty_point(vp[0], vp[1]);
        host.add_dirty_point(vp[0] + vp[2] - 1, vp[1] + vp[3] - 1);
    }

    /// V_RenderView (cl_view.c:335).
    pub fn render_view(&mut self, state: &mut RenderViewState, host: &mut dyn ViewHost) {
        if !state.video_prepped || (!state.ui_renderworld && state.ui_visible && !state.background) {
            return; // ещё грузится
        }
        if state.frame_valid && (state.force_refdef || self.rd.paused == 0) {
            state.force_refdef = false;
            host.clear_scene();
            host.add_entities();
            self.setup_ref_def(host);
        }
        self.calc_ref_def(host);
    }
}

/// Нейтральный хост для [`compute_frame_view`]: все методы — дефолты
/// трейта (честные `v_calc_fov`/`v_adjust_fov`, `model_handle` = identity).
struct NeutralViewHost;

impl ViewHost for NeutralViewHost {}

/// Per-frame view-setup (runtime view API): тонкая обёртка над
/// [`ViewCtx::setup_ref_def`] (`V_SetupRefDef`, cl_view.c:36). Маппинг:
/// `input.realtime`/`frametime` -> `refdef.time`/`frametime` (каст
/// `f64 as f32`, как C `float`), `input.fov` -> `scr_fov` (bound 10..150),
/// `scr_width`/`scr_height` -> cvars, `state.viewsize` -> `scr_viewsize`
/// (viewport по `sb_lines` 48/24/0 и `size=min(viewsize,100)`, cl_view.c:70-87),
/// `state.origin`/`view_ofs`/`velocity`/`punchangle` -> `simorg`/
/// `viewheight`/`simvel`/`punchangle` (frame-ветка, cl_view.c:111-116;
/// predicted-ветка остаётся за полным [`SetupRefDefInput`]). Не конечные
/// компоненты состояния заменяются на 0, не конечный `fov` — на 90 до clamp.
/// Дополнительно (runtime-производные, в C это ставит `pfnCalcRefdef`):
/// `vieworg = origin + view_ofs`, `viewangles = angles + punchangle`.
/// Возвращает существующий батчевый тип [`RefParams`].
pub fn compute_frame_view(input: &FrameViewInput, state: &FrameViewState) -> RefParams {
    let origin = finite_vec3(state.origin);
    let view_ofs = finite_vec3(state.view_ofs);
    let velocity = finite_vec3(state.velocity);
    let punchangle = finite_vec3(state.punchangle);
    let angles = finite_vec3(state.angles);
    let viewsize = state.viewsize.max(0);
    let setup = SetupRefDefInput {
        time: finite_or_zero(input.realtime as f32),
        frametime: finite_or_zero(input.frametime as f32),
        scr_fov: if input.fov.is_finite() { input.fov } else { 90.0 },
        scr_width: input.scr_width.max(0),
        scr_height: input.scr_height.max(0),
        viewsize_cvar: viewsize,
        frame: FrameClient {
            origin,
            view_ofs,
            velocity,
            punchangle,
            flags: 0,
            waterlevel: 0,
        },
        ..SetupRefDefInput::default()
    };
    let mut ctx = ViewCtx::new(setup);
    let mut host = NeutralViewHost;
    ctx.setup_ref_def(&mut host);
    let mut rd = ctx.rd;
    rd.vieworg = [origin[0] + view_ofs[0], origin[1] + view_ofs[1], origin[2] + view_ofs[2]];
    rd.viewangles = [angles[0] + punchangle[0], angles[1] + punchangle[1], angles[2] + punchangle[2]];
    rd
}

/// [`compute_frame_view`] через [`ViewHost`]: состояние — из
/// [`ViewHost::frame_view_state`] хоста, вход — [`FrameViewInput`].
pub fn compute_frame_view_from_host<H: ViewHost>(input: &FrameViewInput, host: &H) -> RefParams {
    compute_frame_view(input, &host.frame_view_state())
}

/// Состояние для V_RenderView (поля `cl.*` / cvar ui_renderworld).
#[derive(Debug, Clone, Copy, Default)]
pub struct RenderViewState {
    pub video_prepped: bool,
    pub ui_renderworld: bool,
    pub ui_visible: bool,
    pub background: bool,
    pub frame_valid: bool,
    pub force_refdef: bool,
}

/// Состояние для V_PreRender (поля `host/cls/cl.*`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PreRenderState {
    pub glw_initialized: bool,
    pub host_state: HostState,
    pub force_draw_version: bool,
    pub force_draw_version_time: f32,
    pub realtime: f32,
    pub disable_screen: f32,
    pub timeout: f32,
    pub refdef_paused: bool,
}

impl Default for PreRenderState {
    fn default() -> Self {
        Self {
            glw_initialized: false,
            host_state: HostState::Frame,
            force_draw_version: false,
            force_draw_version_time: 0.0,
            realtime: 0.0,
            disable_screen: 0.0,
            timeout: 0.0,
            refdef_paused: false,
        }
    }
}

/// V_PreRender (cl_view.c:358).
pub fn pre_render(state: &mut PreRenderState, host: &mut dyn ViewHost) -> bool {
    if !state.glw_initialized {
        return false;
    }
    if state.host_state == HostState::NoFocus
        && !(state.force_draw_version && state.force_draw_version_time > state.realtime)
    {
        return false;
    }
    if state.host_state == HostState::Sleep {
        return false;
    }
    if state.disable_screen != 0.0 {
        if state.realtime - state.disable_screen > state.timeout {
            host.msg_dev_loading_timeout();
            state.disable_screen = 0.0;
        }
        return false;
    }
    host.begin_frame(!state.refdef_paused);
    true
}

/// Вход V_PostRender.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PostRenderInput {
    /// `cls.state == ca_active`
    pub active: bool,
    pub scrshot_action: ScrshotAction,
}

/// V_PostRender (cl_view.c:392). Порядок draw-вызовов сохранён 1:1;
/// Joy_DrawOnScreenKeyboard вырезан в C через `#if 0`.
pub fn post_render(input: &PostRenderInput, realtime: f32, host: &mut dyn ViewHost) {
    host.set_2d_mode(true);
    if input.active {
        host.tile_clear();
        host.draw_hud_active();
        host.vgui_paint();
    }
    let draw_2d = matches!(
        input.scrshot_action,
        ScrshotAction::Inactive | ScrshotAction::Normal | ScrshotAction::Snapshot
    );
    if draw_2d {
        host.touch_draw();
        host.rspeeds();
        host.netspeeds();
        host.draw_fps();
        host.strobe_draw_debug_info();
        host.draw_pos();
        host.draw_ortho_triangles();
        host.draw_demo_recording();
        host.show_textures();
        host.draw_hud_changelevel();
        host.draw_console();
        host.ui_update_menu(realtime);
        host.draw_net_graph();
        host.draw_version();
        host.draw_debug(); // must be last
        host.extra_update();
    }
    host.make_screenshot();
    host.end_frame();
}
