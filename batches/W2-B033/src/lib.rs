//! Порт `engine/client/vid_common.c` (+ декларации из `gl_vidnt.h` /
//! `gl_local.h` / `crtlib.h`) в standalone Rust.
//!
//! Реально (pure): таблица видеорежимов, парсинг gamma/vid-конфига
//! (спецификации cvar из `GL_InitCommands`), выбор режима по размеру,
//! командная строка `-width/-height/-fullscreen/-windowed`, логика
//! `R_CheckVBO`, форматирование `R_RenderInfo_f`, сброс GL-состояния,
//! маппинг GL-ошибок, оркестрация `R_Init`/`R_Shutdown`/`VID_CheckChanges`
//! поверх трейтов хоста.
//!
//! Платформа (SDL/GL/Win32): только трейты (`GlPlatform`, `CvarHost`,
//! `RInitPlatform`, `VidCheckPlatform`, `ShutdownPlatform`,
//! `GlErrorPlatform`, `DpiPlatform`) — реализация у интегратора.
//! Около 350 function-pointer объявлений `pgl*` из исходника НЕ портированы
//! как данные: это чистые декларации OpenGL 1.1+, доступ к ним — через
//! трейты выше (см. SUMMARY.md).

#![allow(non_camel_case_types)]
#![allow(dead_code)]

/// integrator: dedup with types.rs — C: `typedef enum { false, true } qboolean;`
pub type qboolean = bool;
/// integrator: dedup with types.rs — C: `typedef unsigned char byte;`
pub type byte = u8;
/// integrator: dedup with gl headers — C: `typedef int GLint;`
pub type Glint = i32;
/// integrator: dedup with gl headers — C: `typedef unsigned int GLuint;`
pub type Gluint = u32;
/// integrator: dedup with gl headers — C: `typedef unsigned char GLboolean;`
pub type Glboolean = u8;

// =====================================================================
// Константы из gl_vidnt.h
// =====================================================================

/// C: `#define VID_NOMODE -2.0f` (значение cvar `vid_mode` как float)
pub const VID_NOMODE_F: f32 = -2.0;
/// C: `VID_NOMODE` как int
pub const VID_NOMODE: i32 = -2;
/// C: `#define VID_AUTOMODE "-1"` (default-строка cvar `vid_mode`)
pub const VID_AUTOMODE: &str = "-1";
/// C: `VID_AUTOMODE` как int
pub const VID_AUTOMODE_I: i32 = -1;
/// C: `#define VID_DEFAULTMODE 2.0f` -> индекс режима 2 ("960 x 720")
pub const VID_DEFAULTMODE: usize = 2;
/// C: `VID_DEFAULTMODE 2.0f`
pub const VID_DEFAULTMODE_F: f32 = 2.0;
/// C: `#define DISP_CHANGE_BADDUALVIEW -6`
pub const DISP_CHANGE_BADDUALVIEW: i32 = -6;
/// C: `#define WINDOW_NAME "Xash Window"`
pub const WINDOW_NAME: &str = "Xash Window";

// =====================================================================
// CVAR-флаги (crtlib.h, BIT(n) = 1<<n)
// =====================================================================

/// C: `CVAR_ARCHIVE = BIT(0)`
pub const CVAR_ARCHIVE: u32 = 1 << 0;
/// C: `CVAR_RENDERINFO = BIT(12)` (opengl.cfg)
pub const CVAR_RENDERINFO: u32 = 1 << 12;
/// C: `CVAR_CHEAT = BIT(13)`
pub const CVAR_CHEAT: u32 = 1 << 13;
/// C: `CVAR_READ_ONLY = BIT(16)`
pub const CVAR_READ_ONLY: u32 = 1 << 16;
/// C: `CVAR_GLCONFIG = BIT(19)` (opengl.cfg)
pub const CVAR_GLCONFIG: u32 = 1 << 19;

// =====================================================================
// Таблица видеорежимов (vidmode[] в vid_common.c, порядок сохранён)
// =====================================================================

/// C: `typedef struct vidmode_s { const char *desc; int width; int height; qboolean wideScreen; } vidmode_t;`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VidMode {
    pub desc: &'static str,
    pub width: i32,
    pub height: i32,
    pub wide_screen: bool,
}

macro_rules! m {
    ($d:expr, $w:expr, $h:expr, $wide:expr) => {
        VidMode { desc: $d, width: $w, height: $h, wide_screen: $wide }
    };
}

/// C: `vidmode_t vidmode[]` — 25 записей (10 обычных + 15 wide).
pub const VIDMODES: [VidMode; 25] = [
    m!("640 x 480", 640, 480, false),
    m!("800 x 600", 800, 600, false),
    m!("960 x 720", 960, 720, false),
    m!("1024 x 768", 1024, 768, false),
    m!("1152 x 864", 1152, 864, false),
    m!("1280 x 800", 1280, 800, false),
    m!("1280 x 960", 1280, 960, false),
    m!("1280 x 1024", 1280, 1024, false),
    m!("1600 x 1200", 1600, 1200, false),
    m!("2048 x 1536", 2048, 1536, false),
    m!("800 x 480 (wide)", 800, 480, true),
    m!("856 x 480 (wide)", 856, 480, true),
    m!("960 x 540 (wide)", 960, 540, true),
    m!("1024 x 576 (wide)", 1024, 576, true),
    m!("1024 x 600 (wide)", 1024, 600, true),
    m!("1280 x 720 (wide)", 1280, 720, true),
    m!("1360 x 768 (wide)", 1360, 768, true),
    m!("1366 x 768 (wide)", 1366, 768, true),
    m!("1440 x 900 (wide)", 1440, 900, true),
    m!("1680 x 1050 (wide)", 1680, 1050, true),
    m!("1920 x 1080 (wide)", 1920, 1080, true),
    m!("1920 x 1200 (wide)", 1920, 1200, true),
    m!("2560 x 1440 (wide)", 2560, 1440, true),
    m!("2560 x 1600 (wide)", 2560, 1600, true),
    m!("1600 x 900 (wide)", 1600, 900, true),
];

/// C: `int num_vidmodes = sizeof(vidmode)/sizeof(vidmode[0]);`
pub const NUM_VIDMODES: usize = VIDMODES.len();

pub fn num_vidmodes() -> usize {
    NUM_VIDMODES
}

/// C: `VID_GetModeString(int)` — `NULL` вне диапазона.
pub fn vid_get_mode_string(vid_mode: i32) -> Option<&'static str> {
    if vid_mode >= 0 && (vid_mode as usize) < NUM_VIDMODES {
        Some(VIDMODES[vid_mode as usize].desc)
    } else {
        None
    }
}

/// Режим по индексу (`usize`), `None` вне диапазона.
pub fn vid_mode_at(index: usize) -> Option<&'static VidMode> {
    VIDMODES.get(index)
}

/// C: поиск в `R_DescribeVIDMode` — первый режим с точными width/height.
pub fn describe_vid_mode(width: i32, height: i32) -> Option<usize> {
    VIDMODES.iter().position(|m| m.width == width && m.height == height)
}

/// Pure-ядро `R_DescribeVIDMode`: (found, значение для cvar `vid_mode` float).
/// C при not-found делает `Cvar_SetFloat("vid_mode", VID_NOMODE)`.
pub fn describe_vid_mode_cvar(width: i32, height: i32) -> (bool, f32) {
    match describe_vid_mode(width, height) {
        Some(i) => (true, i as f32),
        None => (false, VID_NOMODE_F),
    }
}

/// `wideScreen` для индекса `vid_mode`; `None` вне диапазона.
/// ВАЖНО (расхождение с C): в `R_SaveVideoMode` условие `<= num_vidmodes`
/// при `vid_mode == 25` читало бы за границей массива. Здесь безопасно
/// `None`, значение не меняется.
pub fn wide_screen_for_vid_mode(vid_mode: i32) -> Option<bool> {
    if vid_mode >= 0 {
        VIDMODES.get(vid_mode as usize).map(|m| m.wide_screen)
    } else {
        None
    }
}

// =====================================================================
// GL-расширения: enum GL_EXTCOUNT из gl_local.h (37 значений, 0..36)
// =====================================================================

pub const EXT_OPENGL_110: usize = 0;
pub const EXT_WGL_SWAPCONTROL: usize = 1;
pub const EXT_WGL_PROCADDRESS: usize = 2;
pub const EXT_HARDWARE_GAMMA_CONTROL: usize = 3;
pub const EXT_ARB_VERTEX_BUFFER_OBJECT: usize = 4;
pub const EXT_ENV_COMBINE: usize = 5;
pub const EXT_ARB_MULTITEXTURE: usize = 6;
pub const EXT_TEXTURECUBEMAP: usize = 7;
pub const EXT_DOT3_ARB: usize = 8;
pub const EXT_ANISOTROPY: usize = 9;
pub const EXT_TEXTURE_LODBIAS: usize = 10;
pub const EXT_OCCLUSION_QUERIES: usize = 11;
pub const EXT_TEXTURE_COMPRESSION: usize = 12;
pub const EXT_SHADER_GLSL100: usize = 13;
pub const EXT_SGIS_MIPMAPS: usize = 14;
pub const EXT_DRAW_RANGEELEMENTS: usize = 15;
pub const EXT_LOCKARRAYS: usize = 16;
pub const EXT_TEXTURE_3D: usize = 17;
pub const EXT_CLAMPTOEDGE: usize = 18;
pub const EXT_BLEND_MINMAX: usize = 19;
pub const EXT_STENCILTWOSIDE: usize = 20;
pub const EXT_BLEND_SUBTRACT: usize = 21;
pub const EXT_SHADER_OBJECTS: usize = 22;
pub const EXT_VERTEX_SHADER: usize = 23;
pub const EXT_FRAGMENT_SHADER: usize = 24;
pub const EXT_POINTPARAMETERS: usize = 25;
pub const EXT_SEPARATESTENCIL: usize = 26;
pub const EXT_ARB_TEXTURE_NPOT: usize = 27;
pub const EXT_CUSTOM_VERTEX_ARRAY: usize = 28;
pub const EXT_TEXTURE_ENV_ADD: usize = 29;
pub const EXT_CLAMP_TEXBORDER: usize = 30;
pub const EXT_ARB_TEXTURE_FLOAT: usize = 31;
pub const EXT_ARB_DEPTH_FLOAT: usize = 32;
pub const EXT_ARB_SEAMLESS_CUBEMAP: usize = 33;
pub const EXT_DEPTH_TEXTURE: usize = 34;
pub const EXT_DEBUG_OUTPUT: usize = 35;
pub const EXT_SHADOW: usize = 36;
/// C: `GL_EXTCOUNT` (must be last)
pub const GL_EXTCOUNT: usize = 37;

/// C: `MAX_TEXTURE_UNITS = 32`
pub const MAX_TEXTURE_UNITS: usize = 32;
/// C: `MAX_IMAGES = 256` (client.h)
pub const MAX_IMAGES: usize = 256;

// =====================================================================
// glconfig_t / glstate_t / glwstate_t (gl_local.h)
// Поля и порядок как в C; C-строковые указатели -> String.
// =====================================================================

#[derive(Debug, Clone, PartialEq)]
pub struct GlConfig {
    pub renderer_string: String,
    pub vendor_string: String,
    pub version_string: String,
    pub extensions_string: String,
    /// C: `byte extension[GL_EXTCOUNT]` (GL_TRUE/GL_FALSE)
    pub extension: [u8; GL_EXTCOUNT],
    pub max_texture_units: i32,
    pub max_texture_coords: i32,
    pub max_teximage_units: i32,
    pub max_texture_units_cached: i32,
    pub max_2d_texture_size: Glint,
    pub max_2d_rectangle_size: Glint,
    pub max_3d_texture_size: Glint,
    pub max_cubemap_size: Glint,
    pub tex_rectangle: Glint,
    pub max_texture_anisotropy: f32,
    pub max_texture_lodbias: f32,
    pub max_vertex_uniforms: Glint,
    pub max_vertex_attribs: Glint,
    pub color_bits: i32,
    pub alpha_bits: i32,
    pub depth_bits: i32,
    pub stencil_bits: i32,
    pub msaasamples: i32,
    pub software_gamma_update: bool,
    pub prev_mode: i32,
    pub prev_height: i32,
    pub prev_width: i32,
}

impl Default for GlConfig {
    fn default() -> Self {
        GlConfig {
            renderer_string: String::new(),
            vendor_string: String::new(),
            version_string: String::new(),
            extensions_string: String::new(),
            extension: [0; GL_EXTCOUNT],
            max_texture_units: 0,
            max_texture_coords: 0,
            max_teximage_units: 0,
            max_texture_units_cached: 0,
            max_2d_texture_size: 0,
            max_2d_rectangle_size: 0,
            max_3d_texture_size: 0,
            max_cubemap_size: 0,
            tex_rectangle: 0,
            max_texture_anisotropy: 0.0,
            max_texture_lodbias: 0.0,
            max_vertex_uniforms: 0,
            max_vertex_attribs: 0,
            color_bits: 0,
            alpha_bits: 0,
            depth_bits: 0,
            stencil_bits: 0,
            msaasamples: 0,
            software_gamma_update: false,
            prev_mode: 0,
            prev_height: 0,
            prev_width: 0,
        }
    }
}

impl GlConfig {
    /// C: `GL_SetExtension(r_ext, enable)` — `true` если индекс валиден.
    /// (C при невалидном индексе только `MsgDev(D_ERROR,...)`.)
    pub fn set_extension(&mut self, r_ext: i32, enable: bool) -> bool {
        if r_ext >= 0 && (r_ext as usize) < GL_EXTCOUNT {
            self.extension[r_ext as usize] = if enable { 1 } else { 0 };
            true
        } else {
            false
        }
    }
    /// C: `GL_Support(r_ext)` — `false` при невалидном индексе.
    pub fn support(&self, r_ext: i32) -> bool {
        if r_ext >= 0 && (r_ext as usize) < GL_EXTCOUNT {
            self.extension[r_ext as usize] != 0
        } else {
            false
        }
    }
}

/// C: `GL_SetExtension` (свободная форма)
pub fn gl_set_extension(config: &mut GlConfig, r_ext: i32, enable: bool) -> bool {
    config.set_extension(r_ext, enable)
}
/// C: `GL_Support` (свободная форма)
pub fn gl_support(config: &GlConfig, r_ext: i32) -> bool {
    config.support(r_ext)
}

#[derive(Debug, Clone, PartialEq)]
pub struct GlState {
    pub width: i32,
    pub height: i32,
    pub full_screen: bool,
    pub wide_screen: bool,
    pub active_tmu: i32,
    pub current_textures: [Glint; MAX_TEXTURE_UNITS],
    pub current_texture_targets: [Gluint; MAX_TEXTURE_UNITS],
    pub tex_identity_matrix: [bool; MAX_TEXTURE_UNITS],
    /// 0 - disabled, OR 1 - S, OR 2 - T, OR 4 - R
    pub gen_st_enabled: [Glint; MAX_TEXTURE_UNITS],
    /// 0 - disabled, 1 - enabled, 2 - cubemap
    pub tex_coord_array_mode: [Glint; MAX_TEXTURE_UNITS],
    pub face_cull: i32,
    pub front_face: i32,
    pub draw_trans: bool,
    pub stencil_enabled: bool,
    pub in_2d_mode: bool,
}

impl Default for GlState {
    fn default() -> Self {
        GlState {
            width: 0,
            height: 0,
            full_screen: false,
            wide_screen: false,
            active_tmu: 0,
            current_textures: [0; MAX_TEXTURE_UNITS],
            current_texture_targets: [0; MAX_TEXTURE_UNITS],
            tex_identity_matrix: [false; MAX_TEXTURE_UNITS],
            gen_st_enabled: [0; MAX_TEXTURE_UNITS],
            tex_coord_array_mode: [0; MAX_TEXTURE_UNITS],
            face_cull: 0,
            front_face: 0,
            draw_trans: false,
            stencil_enabled: false,
            in_2d_mode: false,
        }
    }
}

impl GlState {
    /// C: `GL_SetDefaultTexState`
    pub fn set_default_tex_state(&mut self) {
        self.current_textures = [-1; MAX_TEXTURE_UNITS];
        self.tex_coord_array_mode = [0; MAX_TEXTURE_UNITS];
        self.gen_st_enabled = [0; MAX_TEXTURE_UNITS];
        for i in 0..MAX_TEXTURE_UNITS {
            self.current_texture_targets[i] = GL_NONE;
            self.tex_identity_matrix[i] = true;
        }
    }
}

/// C: `GL_SetDefaultState` (`Q_memset(&glState,0,...)` + tex state +
/// `glConfig.max_texture_units_cached = -1`).
pub fn gl_set_default_state(state: &mut GlState, config: &mut GlConfig) {
    *state = GlState::default();
    state.set_default_tex_state();
    config.max_texture_units_cached = -1;
}

/// C: `glwstate_t`. Контекст SDL — `usize` (0 = null).
/// integrator: dedup — `SDL_GLContext`/`void*` context заменить реальным типом платформы.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlwState {
    /// integrator: dedup with SDL/platform — C: `SDL_GLContext context` / `void *context`
    pub context: usize,
    pub desktop_bits_pixel: i32,
    pub desktop_width: i32,
    pub desktop_height: i32,
    pub software: bool,
    pub initialized: bool,
    pub extended: bool,
    pub safe: i32,
}

impl Default for GlwState {
    fn default() -> Self {
        GlwState { context: 0, desktop_bits_pixel: 0, desktop_width: 0, desktop_height: 0, software: false, initialized: false, extended: false, safe: 0 }
    }
}

// =====================================================================
// R_SaveVideoMode — pure-ядро (cvar-вызовы возвращает как данные)
// =====================================================================

/// Результат pure-части `R_SaveVideoMode`.
#[derive(Debug, Clone, PartialEq)]
pub struct SaveVideoMode {
    pub width: i32,
    pub height: i32,
    /// `Some` если `vid_mode` в диапазоне (C: `0 <= vid_mode <= num`, здесь
    /// безопасно `< num`); иначе wideScreen не трогается.
    pub wide_screen: Option<bool>,
    /// C: `Cvar_FullSet("width"/"height", ..., CVAR_READ_ONLY|CVAR_RENDERINFO)`
    pub cvar_sets: [(&'static str, i32, u32); 2],
}

/// C: `R_SaveVideoMode(w, h)`.
pub fn r_save_video_mode(state: &mut GlState, vid_mode: i32, w: i32, h: i32) -> SaveVideoMode {
    state.width = w;
    state.height = h;
    let wide = wide_screen_for_vid_mode(vid_mode);
    if let Some(ws) = wide {
        state.wide_screen = ws;
    }
    SaveVideoMode {
        width: w,
        height: h,
        wide_screen: wide,
        cvar_sets: [
            ("width", w, CVAR_READ_ONLY | CVAR_RENDERINFO),
            ("height", h, CVAR_READ_ONLY | CVAR_RENDERINFO),
        ],
    }
}

// =====================================================================
// Командная строка: GetCommandLineIntegerValue / Set*FromCommandLine
// args — host.argv (args[0] = программа, Sys_CheckParm ищет с индекса 1).
// =====================================================================

/// C: `Q_atoi` — ведущие пробелы, знак, числовой префикс; нет цифр -> 0.
pub fn q_atoi(s: &str) -> i32 {
    let b = s.as_bytes();
    let mut i = 0usize;
    while i < b.len() && b[i].is_ascii_whitespace() {
        i += 1;
    }
    let mut neg = false;
    if i < b.len() && (b[i] == b'-' || b[i] == b'+') {
        neg = b[i] == b'-';
        i += 1;
    }
    let mut val: i64 = 0;
    let mut any = false;
    while i < b.len() && b[i].is_ascii_digit() {
        val = val.saturating_mul(10).saturating_add((b[i] - b'0') as i64);
        any = true;
        i += 1;
    }
    if !any {
        return 0;
    }
    let v = if neg { -val } else { val };
    v.clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

/// C: `Sys_CheckParm(argName) != 0` (первое вхождение с индекса >= 1).
pub fn has_parm(args: &[&str], name: &str) -> bool {
    command_line_index(args, name).is_some()
}

fn command_line_index(args: &[&str], name: &str) -> Option<usize> {
    args.iter().enumerate().skip(1).find(|(_, a)| **a == name).map(|(i, _)| i)
}

/// C: `GetCommandLineIntegerValue(argName)`:
/// нет аргумента / индекс < 1 / нет следующего значения -> 0.
pub fn get_command_line_integer_value(args: &[&str], arg_name: &str) -> i32 {
    let Some(idx) = command_line_index(args, arg_name) else { return 0 };
    if idx < 1 || idx + 1 >= args.len() {
        return 0;
    }
    q_atoi(args[idx + 1])
}

/// Pure-результат разбора видео-параметров командной строки.
/// `resize: Some(_)` в C дополнительно означает `vid_mode = VID_NOMODE`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct VideoCmdline {
    pub resize: Option<(i32, i32)>,
    pub fullscreen: Option<bool>,
}

/// C: `SetWidthAndHeightFromCommandLine` + `SetFullscreenModeFromCommandLine`.
/// На мобильной платформе fullscreen-часть — no-op (C: `#ifndef XASH_MOBILE_PLATFORM`).
pub fn parse_video_command_line(args: &[&str], mobile: bool) -> VideoCmdline {
    let width = get_command_line_integer_value(args, "-width");
    let height = get_command_line_integer_value(args, "-height");
    let resize = if width >= 1 && height >= 1 { Some((width, height)) } else { None };
    let fullscreen = if mobile {
        None
    } else if has_parm(args, "-fullscreen") {
        Some(true)
    } else if has_parm(args, "-windowed") {
        Some(false)
    } else {
        None
    };
    VideoCmdline { resize, fullscreen }
}

/// Значение, которое `SetWidthAndHeightFromCommandLine` ставит в `vid_mode`
/// при заданном resize (C: `Cvar_SetFloat("vid_mode", VID_NOMODE)`).
pub const CMDLINE_RESIZE_VID_MODE: f32 = VID_NOMODE_F;

// =====================================================================
// R_CheckVBO — pure-ядро выбора default-ов
// =====================================================================

/// Выбранные в `R_CheckVBO` default-ы и флаги.
#[derive(Debug, Clone, PartialEq)]
pub struct VboDefaults {
    pub disable: bool,
    /// default для `r_vbo` и `r_bump`
    pub vbo_default: &'static str,
    /// флаги `r_vbo` (0 при disable, иначе CVAR_ARCHIVE)
    pub r_vbo_flags: u32,
    /// default для `r_vbo_dlightmode`
    pub dlightmode_default: &'static str,
}

/// C: `R_CheckVBO` (часть до `Cvar_Get`).
/// `Q_stristr` в C регистронезависим — поиск "VideoCore IV"/"vc4" likewise.
pub fn check_vbo_defaults(max_texture_units: i32, renderer: &str, mobile: bool) -> VboDefaults {
    let mut disable = false;
    let mut dlightmode = "1";
    if max_texture_units < 3 {
        disable = true;
    }
    if mobile {
        let r = renderer.to_ascii_lowercase();
        if r.contains("videocore iv") || r.contains("vc4") {
            disable = true;
        }
        dlightmode = "0";
    }
    let (vbo_default, r_vbo_flags) = if disable { ("0", 0) } else { ("1", CVAR_ARCHIVE) };
    VboDefaults { disable, vbo_default, r_vbo_flags, dlightmode_default: dlightmode }
}

/// C: `if (r_vbo->integer && host.developer > 3) r_vbo->flags |= CVAR_ARCHIVE;`
pub fn vbo_needs_archive_after(r_vbo_integer: i32, developer: i32) -> bool {
    r_vbo_integer != 0 && developer > 3
}

// =====================================================================
// Спецификации cvar из GL_InitCommands (имя, default, флаги, описание)
// =====================================================================

/// C: `Cvar_Get(name, default, flags, description)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CvarSpec {
    pub name: &'static str,
    pub default: &'static str,
    pub flags: u32,
    pub description: &'static str,
}

const fn spec(name: &'static str, default: &'static str, flags: u32, description: &'static str) -> CvarSpec {
    CvarSpec { name, default, flags, description }
}

/// Cvar-ы `GL_InitCommands` ДО `gl_swapInterval->modified = true`
/// (включая legacy `gl_polyoffset`).
pub const GL_CVAR_SPECS_PRE: &[CvarSpec] = &[
    spec("@renderinfo", "0", CVAR_READ_ONLY, "use ->modified value only"),
    spec("r_speeds", "0", CVAR_ARCHIVE, "shows renderer speeds"),
    spec("r_fullbright", "0", CVAR_CHEAT, "disable lightmaps, get fullbright for entities"),
    spec("r_norefresh", "0", 0, "disable 3D rendering (use with caution)"),
    spec("r_lighting_extended", "1", CVAR_ARCHIVE, "allow to get lighting from world and bmodels"),
    spec("r_lighting_modulate", "0.6", CVAR_ARCHIVE, "lightstyles modulate scale"),
    spec("r_lighting_ambient", "0.3", CVAR_ARCHIVE, "map ambient lighting scale"),
    spec("r_adjust_fov", "1", CVAR_ARCHIVE, "making FOV adjustment for wide-screens"),
    spec("r_novis", "0", 0, "ignore vis information (perfomance test)"),
    spec("r_nocull", "0", 0, "ignore frustrum culling (perfomance test)"),
    spec("r_faceplanecull", "1", 0, "ignore face plane culling (perfomance test)"),
    spec("r_detailtextures", "1", CVAR_ARCHIVE, "enable detail textures support, use \"2\" for auto-generate mapname_detail.txt"),
    spec("r_lockpvs", "0", CVAR_CHEAT, "lockpvs area at current point (pvs test)"),
    spec("r_lockcull", "0", CVAR_CHEAT, "lock frustrum area at current point (cull test)"),
    spec("r_dynamic", "1", CVAR_ARCHIVE, "allow dynamic lighting (dlights, lightstyles)"),
    spec("r_lightmap", "0", CVAR_CHEAT, "lightmap debugging tool"),
    spec("r_fastsky", "0", CVAR_ARCHIVE, "enable algorhytm fo fast sky rendering (for old machines)"),
    spec("r_drawentities", "1", CVAR_CHEAT | CVAR_ARCHIVE, "render entities"),
    spec("r_flaresize", "200", CVAR_ARCHIVE, "set flares size"),
    spec("hand", "0", CVAR_ARCHIVE, "viewmodel handedness"),
    spec("r_decals", "4096", 0, "sets the maximum number of decals"),
    spec("r_xpos", "130", CVAR_GLCONFIG, "window position by horizontal"),
    spec("r_ypos", "48", CVAR_GLCONFIG, "window position by vertical"),
    spec("r_underwater_distortion", "0.4", CVAR_ARCHIVE, "underwater distortion speed"),
    spec("mp_decals", "300", CVAR_ARCHIVE, "sets the maximum number of decals in multiplayer"),
    spec("gl_picmip", "0", CVAR_GLCONFIG, "reduces resolution of textures by powers of 2"),
    spec("gl_skymip", "0", CVAR_GLCONFIG, "reduces resolution of skybox textures by powers of 2"),
    spec("gl_allow_software", "0", CVAR_ARCHIVE, "allow OpenGL software emulation"),
    spec("gl_alphabits", "8", CVAR_GLCONFIG, "pixelformat alpha bits (0 - auto)"),
    spec("gl_texturemode", "GL_LINEAR_MIPMAP_LINEAR", CVAR_ARCHIVE, "texture filter"),
    spec("gl_max_size", "512", CVAR_ARCHIVE, "no effect in Xash3D just a legacy"),
    spec("gl_stencilbits", "8", CVAR_GLCONFIG, "pixelformat stencil bits (0 - auto)"),
    spec("gl_check_errors", "1", CVAR_ARCHIVE, "ignore video engine errors"),
    spec("gl_swapInterval", "0", CVAR_ARCHIVE, "time beetween frames (in msec)"),
    spec("gl_extensions", "1", CVAR_GLCONFIG, "allow gl_extensions"),
    spec("gl_detailscale", "4.0", CVAR_ARCHIVE, "default scale applies while auto-generate list of detail textures"),
    spec("gl_anisotropy", "2.0", CVAR_ARCHIVE, "textures anisotropic filter"),
    spec("gl_texture_lodbias", "0.0", CVAR_ARCHIVE, "LOD bias for mipmapped textures"),
    spec("gl_compress_textures", "0", CVAR_GLCONFIG, "compress textures to safe video memory"),
    spec("gl_luminance_textures", "0", CVAR_GLCONFIG, "force all textures to luminance"),
    spec("gl_msaa", "0", CVAR_GLCONFIG, "MSAA samples. Use with caution, engine may fail with some values"),
    spec("gl_compensate_gamma_screenshots", "0", CVAR_ARCHIVE, "allow to apply gamma value for screenshots and snapshots"),
    spec("gl_keeptjunctions", "1", CVAR_ARCHIVE, "disable to reduce vertexes count but removing tjuncs causes blinking pixels"),
    spec("gl_allow_static", "0", CVAR_ARCHIVE, "force to drawing non-moveable brushes as part of world (save FPS)"),
    spec("gl_allow_mirrors", "1", CVAR_ARCHIVE, "allow to draw mirror surfaces(deprecated, may be removed from future builds)"),
    spec("r_showtextures", "0", CVAR_CHEAT, "show all uploaded textures (type values from 1 to 13)"),
    spec("gl_finish", "0", CVAR_ARCHIVE, "use glFinish instead of glFlush"),
    spec("gl_nosort", "0", CVAR_ARCHIVE, "disable sorting of translucent surfaces"),
    spec("gl_clear", "0", CVAR_ARCHIVE, "clearing screen after each frame"),
    spec("gl_test", "0", 0, "engine developer cvar for quick testing new features"),
    spec("gl_wireframe", "0", 0, "show wireframe overlay"),
    spec("dev_overview", "0", 0, "show level overview"),
    spec("gl_overbright", "0", CVAR_ARCHIVE, "Overbright mode (0-2)"),
    spec("gl_overbright_studio", "0", CVAR_ARCHIVE, "Overbright for studiomodels"),
    spec("gl_polyoffset", "-0.1", 0, "polygon offset for decals"),
];

/// Видео-cvar-ы `GL_InitCommands` ПОСЛЕ `gl_swapInterval->modified = true`.
pub const GL_CVAR_SPECS_VID: &[CvarSpec] = &[
    spec("gamma", "1.0", CVAR_ARCHIVE, "gamma amount"),
    spec("texgamma", "2.2", 0, "texgamma amount (default Half-Life artwork gamma)"),
    spec("vid_mode", VID_AUTOMODE, CVAR_RENDERINFO, "display resolution mode"),
    spec("fullscreen", "0", CVAR_RENDERINFO, "set in 1 to enable fullscreen mode"),
    spec("vid_displayfrequency", "0", CVAR_RENDERINFO, "fullscreen refresh rate"),
    spec("vid_highdpi", "1", CVAR_RENDERINFO, "Enable High-DPI mode"),
];

/// C: `Cmd_AddCommand` в `GL_InitCommands` — (имя, описание).
pub const GL_INIT_COMMANDS: &[(&str, &str)] = &[
    ("r_info", "display renderer info"),
    ("texturelist", "display loaded textures list"),
];

/// Все спецификации `GL_InitCommands` (PRE + VID), поиск по имени.
pub fn cvar_spec(name: &str) -> Option<&'static CvarSpec> {
    GL_CVAR_SPECS_PRE.iter().chain(GL_CVAR_SPECS_VID.iter()).find(|s| s.name == name)
}

pub fn cvar_spec_count() -> usize {
    GL_CVAR_SPECS_PRE.len() + GL_CVAR_SPECS_VID.len()
}

/// Хост cvar/команд (C: `Cvar_Get`, `Cvar_FullSet`-modified, `Cbuf_*`, `Cmd_*`).
/// integrator: dedup — реализация на настоящем cvar-реестре движка.
pub trait CvarHost {
    fn cbuf_add_text(&mut self, text: &str);
    fn cbuf_execute(&mut self);
    fn cvar_get(&mut self, spec: &CvarSpec);
    fn cvar_set_modified(&mut self, name: &str);
    fn cmd_add(&mut self, name: &str, description: &str);
    fn cmd_remove(&mut self, name: &str);
}

/// C: `GL_InitCommands` — порядок: `vidlatch`, PRE-спецификации,
/// `gl_swapInterval->modified = true`, VID-спецификации, команды.
pub fn gl_init_commands<H: CvarHost>(host: &mut H) {
    host.cbuf_add_text("vidlatch\n");
    host.cbuf_execute();
    for s in GL_CVAR_SPECS_PRE {
        host.cvar_get(s);
    }
    host.cvar_set_modified("gl_swapInterval");
    for s in GL_CVAR_SPECS_VID {
        host.cvar_get(s);
    }
    for (name, desc) in GL_INIT_COMMANDS {
        host.cmd_add(name, desc);
    }
}

/// C: `GL_RemoveCommands`.
pub fn gl_remove_commands<H: CvarHost>(host: &mut H) {
    host.cmd_remove("r_info");
    host.cmd_remove("texturelist");
}

// =====================================================================
// R_RenderInfo_f — pure-форматирование по GlConfig + входным значениям
// =====================================================================

pub struct RenderInfoInputs<'a> {
    pub developer: i32,
    pub scr_width: i32,
    pub scr_height: i32,
    pub picmip: i32,
    pub skymip: i32,
    pub texturemode: &'a str,
    pub swap_interval: i32,
}

/// C: `R_RenderInfo_f` (строки и условные блоки — как в оригинале;
/// `GAMMA: software` захардкожено в C).
pub fn render_info_text(config: &GlConfig, input: &RenderInfoInputs) -> String {
    let mut out = String::new();
    out.push('\n');
    out.push_str(&format!("GL_VENDOR: {}\n", config.vendor_string));
    out.push_str(&format!("GL_RENDERER: {}\n", config.renderer_string));
    out.push_str(&format!("GL_VERSION: {}\n", config.version_string));
    if input.developer >= 4 {
        out.push_str(&format!("GL_EXTENSIONS: {}\n", config.extensions_string));
    }
    out.push_str(&format!("GL_MAX_TEXTURE_SIZE: {}\n", config.max_2d_texture_size));
    if config.support(EXT_ARB_MULTITEXTURE as i32) {
        out.push_str(&format!("GL_MAX_TEXTURE_UNITS_ARB: {}\n", config.max_texture_units));
    }
    if config.support(EXT_TEXTURECUBEMAP as i32) {
        out.push_str(&format!("GL_MAX_CUBE_MAP_TEXTURE_SIZE_ARB: {}\n", config.max_cubemap_size));
    }
    if config.support(EXT_ANISOTROPY as i32) {
        out.push_str(&format!("GL_MAX_TEXTURE_MAX_ANISOTROPY_EXT: {:.1}\n", config.max_texture_anisotropy));
    }
    if config.support(EXT_TEXTURE_LODBIAS as i32) {
        // C: %f — шесть знаков после точки
        out.push_str(&format!("GL_MAX_TEXTURE_LODBIAS: {:.6}\n", config.max_texture_lodbias));
    }
    if config.tex_rectangle != 0 {
        out.push_str(&format!("GL_MAX_RECTANGLE_TEXTURE_SIZE_NV: {}\n", config.max_2d_rectangle_size));
    }
    if config.support(EXT_SHADER_GLSL100 as i32) {
        out.push_str(&format!("GL_MAX_TEXTURE_COORDS_ARB: {}\n", config.max_texture_coords));
        out.push_str(&format!("GL_MAX_TEXTURE_IMAGE_UNITS_ARB: {}\n", config.max_teximage_units));
        out.push_str(&format!("GL_MAX_VERTEX_UNIFORM_COMPONENTS_ARB: {}\n", config.max_vertex_uniforms));
        out.push_str(&format!("GL_MAX_VERTEX_ATTRIBS_ARB: {}\n", config.max_vertex_attribs));
    }
    out.push('\n');
    out.push_str(&format!("MODE: {} x {}\n", input.scr_width, input.scr_height));
    out.push_str("GAMMA: software\n");
    out.push('\n');
    out.push_str(&format!("PICMIP: {}\n", input.picmip));
    out.push_str(&format!("SKYMIP: {}\n", input.skymip));
    out.push_str(&format!("TEXTUREMODE: {}\n", input.texturemode));
    out.push_str(&format!("VERTICAL SYNC: {}\n", if input.swap_interval != 0 { "enabled" } else { "disabled" }));
    out.push_str(&format!(
        "Color {} bits, Alpha {} bits, Depth {} bits, Stencil {} bits\n",
        config.color_bits, config.alpha_bits, config.depth_bits, config.stencil_bits
    ));
    out.push_str(&format!("MSAA samples: {}\n", config.msaasamples));
    out
}

// =====================================================================
// GL-ошибки: GL_CheckForErrors_
// =====================================================================

/// C: `GL_NO_ERROR`
pub const GL_NO_ERROR: Gluint = 0;
pub const GL_INVALID_ENUM: Gluint = 0x0500;
pub const GL_INVALID_VALUE: Gluint = 0x0501;
pub const GL_INVALID_OPERATION: Gluint = 0x0502;
pub const GL_STACK_OVERFLOW: Gluint = 0x0503;
pub const GL_STACK_UNDERFLOW: Gluint = 0x0504;
pub const GL_OUT_OF_MEMORY: Gluint = 0x0505;

/// Имя ошибки из switch в `GL_CheckForErrors_`; `None` для `GL_NO_ERROR`
/// (C в этом случае выходит раньше), неизвестный код -> "UNKNOWN ERROR".
pub fn gl_error_name(err: Gluint) -> Option<&'static str> {
    match err {
        GL_NO_ERROR => None,
        GL_STACK_OVERFLOW => Some("GL_STACK_OVERFLOW"),
        GL_STACK_UNDERFLOW => Some("GL_STACK_UNDERFLOW"),
        GL_INVALID_ENUM => Some("GL_INVALID_ENUM"),
        GL_INVALID_VALUE => Some("GL_INVALID_VALUE"),
        GL_INVALID_OPERATION => Some("GL_INVALID_OPERATION"),
        GL_OUT_OF_MEMORY => Some("GL_OUT_OF_MEMORY"),
        _ => Some("UNKNOWN ERROR"),
    }
}

/// Платформа для `GL_CheckForErrors_` (`pglGetError` + `Host_Error`).
/// integrator: dedup — `host_error` в движке не возвращает управление.
pub trait GlErrorPlatform {
    fn gl_get_error(&mut self) -> Gluint;
    fn host_error(&mut self, message: &str);
}

/// C: `GL_CheckForErrors_(filename, fileline)`; `enabled` = `gl_check_errors->integer != 0`.
pub fn gl_check_for_errors<P: GlErrorPlatform>(p: &mut P, enabled: bool, filename: &str, fileline: i32) {
    if !enabled {
        return;
    }
    let err = p.gl_get_error();
    let Some(name) = gl_error_name(err) else { return };
    p.host_error(&format!("GL_CheckForErrors: {} (called at {}:{})\n", name, filename, fileline));
}

// =====================================================================
// GL_SetDefaults — последовательность GL-вызовов через трейт платформы
// =====================================================================

pub const GL_FALSE: Glboolean = 0;
pub const GL_TRUE: Glboolean = 1;
pub const GL_NONE: Gluint = 0;
pub const GL_DEPTH_TEST: Gluint = 0x0B71;
pub const GL_CULL_FACE: Gluint = 0x0B44;
pub const GL_SCISSOR_TEST: Gluint = 0x0C11;
pub const GL_STENCIL_TEST: Gluint = 0x0B90;
pub const GL_MULTISAMPLE: Gluint = 0x809D;
pub const GL_BLEND: Gluint = 0x0BE2;
pub const GL_TEXTURE_2D: Gluint = 0x0DE1;
pub const GL_ALPHA_TEST: Gluint = 0x0BC0;
pub const GL_POLYGON_OFFSET_FILL: Gluint = 0x8037;
pub const GL_LEQUAL: Gluint = 0x0203;
pub const GL_EQUAL: Gluint = 0x0202;
pub const GL_GREATER: Gluint = 0x0204;
pub const GL_KEEP: Gluint = 0x1E00;
pub const GL_INCR: Gluint = 0x1E02;
pub const GL_FRONT_AND_BACK: Gluint = 0x0404;
pub const GL_FILL: Gluint = 0x1B02;
pub const GL_TEXTURE_ENV: Gluint = 0x2300;
pub const GL_TEXTURE_ENV_MODE: Gluint = 0x2200;
pub const GL_MODULATE: Gluint = 0x2100;
pub const GL_FLAT: Gluint = 0x1D00;
pub const GL_TEXTURE_MIN_FILTER: Gluint = 0x2801;
pub const GL_TEXTURE_MAG_FILTER: Gluint = 0x2800;
pub const GL_TEXTURE_WRAP_S: Gluint = 0x2802;
pub const GL_TEXTURE_WRAP_T: Gluint = 0x2803;
pub const GL_LINEAR_MIPMAP_LINEAR: Gluint = 0x2703;
pub const GL_LINEAR: Gluint = 0x2601;
pub const GL_REPEAT: Gluint = 0x2901;

/// Платформа GL для `GL_SetDefaults` (все вызовы `pgl*`/`GL_*` оттуда).
/// integrator: dedup — подставить реальные pgl*-указатели движка.
pub trait GlPlatform {
    fn finish(&mut self);
    fn clear_color(&mut self, r: f32, g: f32, b: f32, a: f32);
    fn enable(&mut self, cap: Gluint);
    fn disable(&mut self, cap: Gluint);
    fn depth_func(&mut self, func: Gluint);
    fn depth_mask(&mut self, flag: Glboolean);
    fn color4f(&mut self, r: f32, g: f32, b: f32, a: f32);
    fn stencil_mask(&mut self, mask: Gluint);
    fn stencil_func(&mut self, func: Gluint, refr: Glint, mask: Gluint);
    fn stencil_op(&mut self, fail: Gluint, zfail: Gluint, zpass: Gluint);
    fn polygon_mode(&mut self, face: Gluint, mode: Gluint);
    fn polygon_offset(&mut self, factor: f32, units: f32);
    /// C: `GL_SelectTexture(unit)`
    fn select_texture(&mut self, unit: i32);
    fn tex_envi(&mut self, target: Gluint, pname: Gluint, param: Glint);
    fn alpha_func(&mut self, func: Gluint, refr: f32);
    fn shade_model(&mut self, mode: Gluint);
    fn point_size(&mut self, size: f32);
    fn line_width(&mut self, width: f32);
    /// C: `GL_Cull(0)`
    fn cull(&mut self, mode: Gluint);
    /// C: `GL_FrontFace(0)`
    fn front_face(&mut self, mode: Gluint);
    /// C: `R_SetTextureParameters()`
    fn set_texture_parameters(&mut self);
    fn tex_parameteri(&mut self, target: Gluint, pname: Gluint, param: Glint);
}

/// C: `GL_SetDefaults`. `msaa_enabled` соответствует `#ifdef GL_MULTISAMPLE`
/// + `gl_msaa->integer`; `max_texture_units` — `GL_MaxTextureUnits()`.
pub fn gl_set_defaults<P: GlPlatform>(gl: &mut P, stencil_enabled: bool, msaa_enabled: bool, max_texture_units: i32) {
    gl.finish();
    gl.clear_color(0.5, 0.5, 0.5, 1.0);
    if msaa_enabled {
        gl.enable(GL_MULTISAMPLE);
    }
    gl.disable(GL_DEPTH_TEST);
    gl.disable(GL_CULL_FACE);
    gl.disable(GL_SCISSOR_TEST);
    gl.depth_func(GL_LEQUAL);
    gl.depth_mask(GL_FALSE);
    gl.color4f(1.0, 1.0, 1.0, 1.0);
    if stencil_enabled {
        gl.disable(GL_STENCIL_TEST);
        gl.stencil_mask(u32::MAX); // C: (GLuint)~0
        gl.stencil_func(GL_EQUAL, 0, u32::MAX);
        gl.stencil_op(GL_KEEP, GL_INCR, GL_INCR);
    }
    gl.polygon_mode(GL_FRONT_AND_BACK, GL_FILL);
    gl.polygon_offset(-1.0, -2.0);
    // properly disable multitexturing at startup
    let mut i = MAX_TEXTURE_UNITS as i32 - 1;
    while i > 0 {
        if i < max_texture_units {
            gl.select_texture(i);
            gl.tex_envi(GL_TEXTURE_ENV, GL_TEXTURE_ENV_MODE, GL_MODULATE as Glint);
            gl.disable(GL_BLEND);
            gl.disable(GL_TEXTURE_2D);
        }
        i -= 1;
    }
    gl.select_texture(0);
    gl.disable(GL_BLEND);
    gl.disable(GL_ALPHA_TEST);
    gl.disable(GL_POLYGON_OFFSET_FILL);
    gl.alpha_func(GL_GREATER, 0.0);
    gl.enable(GL_TEXTURE_2D);
    gl.shade_model(GL_FLAT);
    gl.point_size(1.2);
    gl.line_width(1.2);
    gl.cull(0);
    gl.front_face(0);
    gl.set_texture_parameters();
    gl.tex_parameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR_MIPMAP_LINEAR as Glint);
    gl.tex_parameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR as Glint);
    gl.tex_parameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_REPEAT as Glint);
    gl.tex_parameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_REPEAT as Glint);
}

// =====================================================================
// Win_SetDPIAwareness (только WIN32 в C) — типы + логика fallback-а
// =====================================================================

/// C: `enum _XASH_DPI_AWARENESS`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum XashDpiAwareness {
    Unaware = 0,
    SystemDpiAware = 1,
    PerMonitorDpiAware = 2,
}

/// Исход одной попытки выставить DPI-awareness (HRESULT/load/procas).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DpiOutcome {
    Success,
    InvalidArg,
    AccessDenied,
    ProcMissing,
    LibMissing,
    Failed,
}

/// WIN32-платформа для `Win_SetDpiAwareness`.
/// integrator: dedup — LoadLibrary/GetProcAddress/FreeLibrary на Windows.
pub trait DpiPlatform {
    /// Попытка через shcore.dll `SetProcessDpiAwareness(SYSTEM_DPI_AWARE)`.
    fn via_shcore(&mut self) -> DpiOutcome;
    /// Попытка через user32.dll `SetProcessDPIAware()`.
    fn via_user32(&mut self) -> DpiOutcome;
    fn log(&mut self, message: &str);
}

/// C: `Win_SetDPIAwareness` — shcore, при неудаче fallback на user32.
/// Возвращает `true`, если хоть одна попытка успешна.
pub fn win_set_dpi_awareness<P: DpiPlatform>(p: &mut P) -> bool {
    let mut success = false;
    match p.via_shcore() {
        DpiOutcome::Success => {
            p.log("SetDPIAwareness: Success\n");
            success = true;
        }
        DpiOutcome::InvalidArg => p.log("SetDPIAwareness: Invalid argument\n"),
        DpiOutcome::AccessDenied => p.log("SetDPIAwareness: Access Denied\n"),
        DpiOutcome::ProcMissing => p.log("SetDPIAwareness: Can't get SetProcessDpiAwareness\n"),
        DpiOutcome::LibMissing => p.log("SetDPIAwareness: Can't load shcore.dll\n"),
        DpiOutcome::Failed => {}
    }
    if !success {
        p.log("SetDPIAwareness: Trying SetProcessDPIAware...\n");
        match p.via_user32() {
            DpiOutcome::Success => {
                p.log("SetDPIAwareness: Success\n");
                success = true;
            }
            DpiOutcome::ProcMissing => p.log("SetDPIAwareness: Can't get SetProcessDPIAware\n"),
            DpiOutcome::LibMissing => p.log("SetDPIAwareness: Can't load user32.dll\n"),
            _ => p.log("SetDPIAwareness: fail\n"),
        }
    }
    success
}

// =====================================================================
// R_Init / R_Shutdown / VID_CheckChanges — оркестрация поверх трейтов
// =====================================================================

/// Платформа инициализации рендера (C: шаги `R_Init` вне этого файла).
/// integrator: dedup — методы на реальные подсистемы/SDL.
pub trait RInitPlatform {
    fn exec_opengl_cfg(&mut self);
    fn apply_video_cmdline(&mut self, cmdline: VideoCmdline);
    fn set_default_state(&mut self);
    /// C: только `#ifdef WIN32` — здесь `windows`-параметр `r_init`.
    fn set_dpi_awareness(&mut self);
    fn init_open_gl(&mut self) -> bool;
    fn free_open_gl(&mut self);
    fn fallback_to_dedicated(&mut self);
    fn clear_renderinfo_modified(&mut self);
    fn alloc_temp_pool(&mut self);
    fn init_extensions(&mut self);
    fn set_defaults(&mut self);
    fn check_vbo(&mut self);
    fn init_images(&mut self);
    fn sprite_init(&mut self);
    fn studio_init(&mut self);
    fn strobe_init(&mut self);
    fn clear_decals(&mut self);
    fn clear_scene(&mut self);
    fn scr_init(&mut self);
}

/// C: `R_Init`. `windows` — наличие WIN32-блока DPI в сборке.
pub fn r_init<P>(p: &mut P, glw: &GlwState, args: &[&str], mobile: bool, windows: bool) -> bool
where
    P: RInitPlatform + CvarHost,
{
    if glw.initialized {
        return true;
    }
    p.exec_opengl_cfg();
    gl_init_commands(p);
    let cmdline = parse_video_command_line(args, mobile);
    p.apply_video_cmdline(cmdline);
    p.set_default_state();
    if windows {
        p.set_dpi_awareness();
    }
    if !p.init_open_gl() {
        gl_remove_commands(p);
        p.free_open_gl();
        p.fallback_to_dedicated();
        return false;
    }
    p.clear_renderinfo_modified();
    p.alloc_temp_pool();
    p.init_extensions();
    p.set_defaults();
    p.check_vbo();
    p.init_images();
    p.sprite_init();
    p.studio_init();
    p.strobe_init();
    p.clear_decals();
    p.clear_scene();
    p.scr_init();
    true
}

/// Платформа shutdown (`R_Shutdown`).
pub trait ShutdownPlatform {
    fn unload_sprite(&mut self, index: usize);
    fn shutdown_images(&mut self);
    fn free_temp_pool(&mut self);
    fn free_open_gl(&mut self);
}

/// C: `R_Shutdown`. `sprite_present[i]` — `clgame.sprites[i].name[0] != 0`;
/// цикл в C идёт с 1 до `MAX_IMAGES` (256), здесь — по переданному срезу,
/// вызывающий обязан обнулить срез после (C: `Q_memset(clgame.sprites,0,...)`).
pub fn r_shutdown<P>(p: &mut P, glw: &GlwState, sprite_present: &[bool])
where
    P: ShutdownPlatform + CvarHost,
{
    if !glw.initialized {
        return;
    }
    for i in 1..sprite_present.len() {
        if sprite_present[i] {
            p.unload_sprite(i);
        }
    }
    gl_remove_commands(p);
    p.shutdown_images();
    p.free_temp_pool();
    p.free_open_gl();
}

/// Платформа `VID_CheckChanges`.
pub trait VidCheckPlatform {
    fn scr_init(&mut self);
    fn allow_levelshots_modified(&mut self) -> bool;
    fn free_loading_bar(&mut self);
    fn register_textures(&mut self);
    fn clear_allow_levelshots_modified(&mut self);
    fn renderinfo_modified(&mut self) -> bool;
    fn vid_set_mode(&mut self) -> bool;
    fn warn_failed_init(&mut self);
    fn fallback_to_dedicated(&mut self);
    fn clear_renderinfo_modified(&mut self);
    fn scr_vid_init(&mut self);
}

/// C: `VID_CheckChanges`.
pub fn vid_check_changes<P: VidCheckPlatform>(p: &mut P) {
    p.scr_init();
    if p.allow_levelshots_modified() {
        p.free_loading_bar();
        p.register_textures();
        p.clear_allow_levelshots_modified();
    }
    if p.renderinfo_modified() {
        if !p.vid_set_mode() {
            p.warn_failed_init();
            p.fallback_to_dedicated();
        } else {
            p.clear_renderinfo_modified();
            p.scr_vid_init();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ---------- mode table ----------
    #[test]
    fn mode_table_shape() {
        assert_eq!(NUM_VIDMODES, 25);
        assert_eq!(num_vidmodes(), 25);
        assert_eq!(VIDMODES.iter().filter(|m| m.wide_screen).count(), 15);
        assert_eq!(VIDMODES[0], VidMode { desc: "640 x 480", width: 640, height: 480, wide_screen: false });
        assert_eq!(VIDMODES[24].desc, "1600 x 900 (wide)");
        assert!(VIDMODES[24].wide_screen);
        // дефолтный режим
        assert_eq!(VID_DEFAULTMODE, 2);
        assert_eq!(VIDMODES[VID_DEFAULTMODE].width, 960);
        assert_eq!(VIDMODES[VID_DEFAULTMODE].height, 720);
    }

    #[test]
    fn mode_string_bounds() {
        assert_eq!(vid_get_mode_string(0), Some("640 x 480"));
        assert_eq!(vid_get_mode_string(24), Some("1600 x 900 (wide)"));
        assert_eq!(vid_get_mode_string(20), Some("1920 x 1080 (wide)"));
        assert_eq!(vid_get_mode_string(-1), None); // VID_AUTOMODE_I
        assert_eq!(vid_get_mode_string(-2), None); // VID_NOMODE
        assert_eq!(vid_get_mode_string(25), None);
        assert_eq!(vid_get_mode_string(1000), None);
        assert_eq!(VID_AUTOMODE, "-1");
        assert_eq!(VID_AUTOMODE_I, -1);
        assert_eq!(VID_NOMODE_F, -2.0);
    }

    #[test]
    fn describe_mode() {
        assert_eq!(describe_vid_mode(640, 480), Some(0));
        assert_eq!(describe_vid_mode(1920, 1080), Some(20));
        assert_eq!(describe_vid_mode(1600, 900), Some(24));
        assert_eq!(describe_vid_mode(1234, 777), None);
        assert_eq!(describe_vid_mode_cvar(1024, 768), (true, 3.0));
        assert_eq!(describe_vid_mode_cvar(1, 1), (false, VID_NOMODE_F));
        // первый совпадающий (1280x800 нормальная, не wide)
        assert_eq!(describe_vid_mode(1280, 800), Some(5));
    }

    #[test]
    fn save_video_mode_wide() {
        let mut st = GlState::default();
        st.wide_screen = true;
        let r = r_save_video_mode(&mut st, 0, 640, 480);
        assert_eq!(st.width, 640);
        assert!(!st.wide_screen);
        assert_eq!(r.wide_screen, Some(false));
        assert_eq!(r.cvar_sets[0], ("width", 640, CVAR_READ_ONLY | CVAR_RENDERINFO));
        assert_eq!(r.cvar_sets[1].1, 480);
        // wide режим
        let r = r_save_video_mode(&mut st, 20, 1920, 1080);
        assert!(st.wide_screen);
        assert_eq!(r.wide_screen, Some(true));
        // NOMODE/AUTO: wideScreen не трогается
        let r = r_save_video_mode(&mut st, VID_NOMODE, 800, 600);
        assert!(st.wide_screen);
        assert_eq!(r.wide_screen, None);
        // C-баг <= num_vidmodes: индекс 25 безопасно игнорируется
        let r = r_save_video_mode(&mut st, NUM_VIDMODES as i32, 800, 600);
        assert!(st.wide_screen);
        assert_eq!(r.wide_screen, None);
    }

    // ---------- atoi / cmdline ----------
    #[test]
    fn atoi_cases() {
        assert_eq!(q_atoi("800"), 800);
        assert_eq!(q_atoi("  -12x"), -12);
        assert_eq!(q_atoi("+42"), 42);
        assert_eq!(q_atoi("abc"), 0);
        assert_eq!(q_atoi(""), 0);
        assert_eq!(q_atoi("-"), 0);
        assert_eq!(q_atoi("0"), 0);
        assert_eq!(q_atoi("  1920"), 1920);
    }

    #[test]
    fn cmdline_width_height() {
        let args = ["prog", "-width", "1920", "-height", "1080"];
        assert_eq!(get_command_line_integer_value(&args, "-width"), 1920);
        assert_eq!(get_command_line_integer_value(&args, "-height"), 1080);
        assert_eq!(get_command_line_integer_value(&args, "-missing"), 0);
        assert_eq!(parse_video_command_line(&args, false).resize, Some((1920, 1080)));
        // нет следующего значения
        let args2 = ["prog", "-width"];
        assert_eq!(get_command_line_integer_value(&args2, "-width"), 0);
        assert_eq!(parse_video_command_line(&args2, false).resize, None);
        // один из размеров 0/отрицательный -> no-op
        let args3 = ["prog", "-width", "0", "-height", "600"];
        assert_eq!(parse_video_command_line(&args3, false).resize, None);
        let args4 = ["prog", "-width", "800", "-height", "-5"];
        assert_eq!(parse_video_command_line(&args4, false).resize, None);
        // мусор в числе
        let args5 = ["prog", "-width", "1024x", "-height", "768"];
        assert_eq!(parse_video_command_line(&args5, false).resize, Some((1024, 768)));
        // дубли: первое вхождение (Sys_CheckParm)
        let args6 = ["prog", "-width", "800", "-width", "1920", "-height", "600"];
        assert_eq!(get_command_line_integer_value(&args6, "-width"), 800);
        // аргумент в argv[0] не находится
        let args7 = ["-width", "800", "-height", "600"];
        assert_eq!(get_command_line_integer_value(&args7, "-width"), 0);
        assert!(!has_parm(&args7, "-width"));
    }

    #[test]
    fn cmdline_fullscreen() {
        let a = ["prog", "-fullscreen"];
        assert_eq!(parse_video_command_line(&a, false).fullscreen, Some(true));
        let b = ["prog", "-windowed"];
        assert_eq!(parse_video_command_line(&b, false).fullscreen, Some(false));
        // fullscreen имеет приоритет (if/else if в C)
        let c = ["prog", "-windowed", "-fullscreen"];
        assert_eq!(parse_video_command_line(&c, false).fullscreen, Some(true));
        // mobile: no-op
        assert_eq!(parse_video_command_line(&a, true).fullscreen, None);
        assert_eq!(parse_video_command_line(&a, true).resize, None);
        let d = ["prog"];
        assert_eq!(parse_video_command_line(&d, false), VideoCmdline::default());
    }

    // ---------- cvar specs ----------
    #[test]
    fn cvar_specs() {
        assert_eq!(GL_CVAR_SPECS_PRE.len(), 55);
        assert_eq!(GL_CVAR_SPECS_VID.len(), 6);
        assert_eq!(cvar_spec_count(), 61);
        let vm = cvar_spec("vid_mode").unwrap();
        assert_eq!(vm.default, VID_AUTOMODE);
        assert_eq!(vm.flags, CVAR_RENDERINFO);
        let g = cvar_spec("gamma").unwrap();
        assert_eq!(g.default, "1.0");
        assert_eq!(g.flags, CVAR_ARCHIVE);
        let tg = cvar_spec("texgamma").unwrap();
        assert_eq!(tg.default, "2.2");
        assert_eq!(tg.flags, 0);
        let fs = cvar_spec("fullscreen").unwrap();
        assert_eq!((fs.default, fs.flags), ("0", CVAR_RENDERINFO));
        let hd = cvar_spec("vid_highdpi").unwrap();
        assert_eq!(hd.default, "1");
        assert_eq!(cvar_spec("gl_texturemode").unwrap().default, "GL_LINEAR_MIPMAP_LINEAR");
        assert_eq!(cvar_spec("gl_anisotropy").unwrap().default, "2.0");
        assert_eq!(cvar_spec("r_flaresize").unwrap().default, "200");
        assert_eq!(cvar_spec("hand").unwrap().default, "0");
        assert_eq!(cvar_spec("gl_polyoffset").unwrap().default, "-0.1");
        assert_eq!(cvar_spec("@renderinfo").unwrap().flags, CVAR_READ_ONLY);
        assert_eq!(cvar_spec("r_drawentities").unwrap().flags, CVAR_CHEAT | CVAR_ARCHIVE);
        assert_eq!(cvar_spec("r_xpos").unwrap().flags, CVAR_GLCONFIG);
        assert!(cvar_spec("no_such_cvar").is_none());
        // все имена уникальны
        let mut names: Vec<&str> = GL_CVAR_SPECS_PRE.iter().chain(GL_CVAR_SPECS_VID.iter()).map(|s| s.name).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), 61);
    }

    struct MockHost {
        events: Vec<String>,
    }
    impl CvarHost for MockHost {
        fn cbuf_add_text(&mut self, t: &str) { self.events.push(format!("add_text:{t:?}")); }
        fn cbuf_execute(&mut self) { self.events.push("execute".into()); }
        fn cvar_get(&mut self, s: &CvarSpec) { self.events.push(format!("get:{}", s.name)); }
        fn cvar_set_modified(&mut self, n: &str) { self.events.push(format!("modified:{n}")); }
        fn cmd_add(&mut self, n: &str, _d: &str) { self.events.push(format!("cmd_add:{n}")); }
        fn cmd_remove(&mut self, n: &str) { self.events.push(format!("cmd_remove:{n}")); }
    }

    #[test]
    fn gl_init_commands_order() {
        let mut h = MockHost { events: vec![] };
        gl_init_commands(&mut h);
        assert_eq!(h.events[0], "add_text:\"vidlatch\\n\"");
        assert_eq!(h.events[1], "execute");
        assert_eq!(h.events[2], "get:@renderinfo");
        let mod_pos = h.events.iter().position(|e| e == "modified:gl_swapInterval").unwrap();
        let gamma_pos = h.events.iter().position(|e| e == "get:gamma").unwrap();
        let poly_pos = h.events.iter().position(|e| e == "get:gl_polyoffset").unwrap();
        assert!(poly_pos < mod_pos && mod_pos < gamma_pos);
        assert_eq!(h.events[h.events.len() - 2], "cmd_add:r_info");
        assert_eq!(h.events[h.events.len() - 1], "cmd_add:texturelist");
        // 2 (vidlatch+exec) + 55 + 1 modified + 6 + 2 commands
        assert_eq!(h.events.len(), 66);
        h.events.clear();
        gl_remove_commands(&mut h);
        assert_eq!(h.events, vec!["cmd_remove:r_info".to_string(), "cmd_remove:texturelist".to_string()]);
    }

    // ---------- extensions / state ----------
    #[test]
    fn extension_bounds() {
        let mut c = GlConfig::default();
        assert_eq!(GL_EXTCOUNT, 37);
        assert!(c.set_extension(EXT_ARB_MULTITEXTURE as i32, true));
        assert!(c.support(EXT_ARB_MULTITEXTURE as i32));
        assert!(c.set_extension(EXT_ARB_MULTITEXTURE as i32, false));
        assert!(!c.support(EXT_ARB_MULTITEXTURE as i32));
        assert!(c.set_extension(36, true));
        assert!(c.support(36));
        // вне диапазона: false и без изменений
        assert!(!c.set_extension(37, true));
        assert!(!c.set_extension(-1, true));
        assert!(!c.support(37));
        assert!(!c.support(-5));
        assert!(gl_set_extension(&mut c, 0, true) && gl_support(&c, 0));
    }

    #[test]
    fn default_state() {
        let mut st = GlState::default();
        st.width = 999;
        st.current_textures = [7; MAX_TEXTURE_UNITS];
        let mut cfg = GlConfig::default();
        cfg.max_texture_units_cached = 5;
        gl_set_default_state(&mut st, &mut cfg);
        assert_eq!(st.width, 0);
        assert!(st.current_textures.iter().all(|&t| t == -1));
        assert!(st.current_texture_targets.iter().all(|&t| t == GL_NONE));
        assert!(st.tex_identity_matrix.iter().all(|&b| b));
        assert!(st.gen_st_enabled.iter().all(|&t| t == 0));
        assert!(st.tex_coord_array_mode.iter().all(|&t| t == 0));
        assert_eq!(cfg.max_texture_units_cached, -1);
        assert_eq!(MAX_TEXTURE_UNITS, 32);
        assert_eq!(MAX_IMAGES, 256);
    }

    // ---------- VBO ----------
    #[test]
    fn vbo_defaults() {
        let d = check_vbo_defaults(4, "GeForce GTX", false);
        assert!(!d.disable);
        assert_eq!(d.vbo_default, "1");
        assert_eq!(d.r_vbo_flags, CVAR_ARCHIVE);
        assert_eq!(d.dlightmode_default, "1");
        // < 3 юнитов -> disable
        let d = check_vbo_defaults(2, "GeForce", false);
        assert!(d.disable);
        assert_eq!(d.vbo_default, "0");
        assert_eq!(d.r_vbo_flags, 0);
        assert_eq!(d.dlightmode_default, "1"); // не mobile
        // mobile + VideoCore IV (lowercase в строке, stristr регистронезависим)
        let d = check_vbo_defaults(8, "videocore iv hw", true);
        assert!(d.disable);
        assert_eq!(d.dlightmode_default, "0");
        let d = check_vbo_defaults(8, "VC4:", true);
        assert!(d.disable);
        // mobile без vc4: не disable, но dlightmode 0
        let d = check_vbo_defaults(8, "Adreno 640", true);
        assert!(!d.disable);
        assert_eq!(d.dlightmode_default, "0");
        assert_eq!(d.vbo_default, "1");
        // desktop: renderer не проверяется на vc4
        let d = check_vbo_defaults(8, "vc4", false);
        assert!(!d.disable);
        assert_eq!(d.dlightmode_default, "1");
        // needs_archive
        assert!(vbo_needs_archive_after(1, 4));
        assert!(!vbo_needs_archive_after(1, 3));
        assert!(!vbo_needs_archive_after(0, 9));
        assert!(vbo_needs_archive_after(-1, 4)); // C: integer != 0
    }

    // ---------- render info ----------
    #[test]
    fn render_info_text_cases() {
        let mut c = GlConfig::default();
        c.vendor_string = "NVIDIA".into();
        c.renderer_string = "GeForce".into();
        c.version_string = "4.6".into();
        c.extensions_string = "GL_ARB_texture".into();
        c.max_2d_texture_size = 16384;
        c.color_bits = 24; c.alpha_bits = 8; c.depth_bits = 24; c.stencil_bits = 8;
        c.msaasamples = 4;
        let inp = RenderInfoInputs { developer: 3, scr_width: 1920, scr_height: 1080, picmip: 1, skymip: 2, texturemode: "GL_LINEAR", swap_interval: 1 };
        let t = render_info_text(&c, &inp);
        assert!(t.starts_with("\nGL_VENDOR: NVIDIA\n"));
        assert!(!t.contains("GL_EXTENSIONS:")); // developer < 4
        assert!(!t.contains("GL_MAX_TEXTURE_UNITS_ARB"));
        assert!(t.contains("MODE: 1920 x 1080"));
        assert!(t.contains("GAMMA: software"));
        assert!(t.contains("PICMIP: 1"));
        assert!(t.contains("SKYMIP: 2"));
        assert!(t.contains("TEXTUREMODE: GL_LINEAR"));
        assert!(t.contains("VERTICAL SYNC: enabled"));
        assert!(t.contains("Color 24 bits, Alpha 8 bits, Depth 24 bits, Stencil 8 bits"));
        assert!(t.contains("MSAA samples: 4"));
        // developer >= 4 + расширения + GLSL-блок
        c.set_extension(EXT_ARB_MULTITEXTURE as i32, true);
        c.max_texture_units = 4;
        c.set_extension(EXT_ANISOTROPY as i32, true);
        c.max_texture_anisotropy = 16.0;
        c.set_extension(EXT_SHADER_GLSL100 as i32, true);
        c.max_texture_coords = 8;
        c.tex_rectangle = 8192;
        c.max_2d_rectangle_size = 8192;
        let inp2 = RenderInfoInputs { developer: 4, swap_interval: 0, ..RenderInfoInputs { developer: 0, scr_width: 0, scr_height: 0, picmip: 0, skymip: 0, texturemode: "", swap_interval: 0 } };
        let t2 = render_info_text(&c, &inp2);
        assert!(t2.contains("GL_EXTENSIONS: GL_ARB_texture"));
        assert!(t2.contains("GL_MAX_TEXTURE_UNITS_ARB: 4"));
        assert!(t2.contains("GL_MAX_TEXTURE_MAX_ANISOTROPY_EXT: 16.0"));
        assert!(t2.contains("GL_MAX_TEXTURE_COORDS_ARB: 8"));
        assert!(t2.contains("GL_MAX_RECTANGLE_TEXTURE_SIZE_NV: 8192"));
        assert!(t2.contains("VERTICAL SYNC: disabled"));
    }

    // ---------- GL errors ----------
    #[test]
    fn gl_error_names() {
        assert_eq!(gl_error_name(GL_NO_ERROR), None);
        assert_eq!(gl_error_name(GL_INVALID_ENUM), Some("GL_INVALID_ENUM"));
        assert_eq!(gl_error_name(GL_INVALID_VALUE), Some("GL_INVALID_VALUE"));
        assert_eq!(gl_error_name(GL_INVALID_OPERATION), Some("GL_INVALID_OPERATION"));
        assert_eq!(gl_error_name(GL_STACK_OVERFLOW), Some("GL_STACK_OVERFLOW"));
        assert_eq!(gl_error_name(GL_STACK_UNDERFLOW), Some("GL_STACK_UNDERFLOW"));
        assert_eq!(gl_error_name(GL_OUT_OF_MEMORY), Some("GL_OUT_OF_MEMORY"));
        assert_eq!(gl_error_name(0x9999), Some("UNKNOWN ERROR"));
    }

    struct MockErr { err: Gluint, msgs: Vec<String>, calls: usize }
    impl GlErrorPlatform for MockErr {
        fn gl_get_error(&mut self) -> Gluint { self.calls += 1; self.err }
        fn host_error(&mut self, m: &str) { self.msgs.push(m.to_string()); }
    }

    #[test]
    fn gl_check_for_errors_cases() {
        // disabled: даже не читает ошибку
        let mut m = MockErr { err: GL_INVALID_ENUM, msgs: vec![], calls: 0 };
        gl_check_for_errors(&mut m, false, "vid_common.c", 42);
        assert_eq!(m.calls, 0);
        assert!(m.msgs.is_empty());
        // no error
        let mut m = MockErr { err: GL_NO_ERROR, msgs: vec![], calls: 0 };
        gl_check_for_errors(&mut m, true, "f.c", 1);
        assert!(m.msgs.is_empty());
        // error
        let mut m = MockErr { err: GL_OUT_OF_MEMORY, msgs: vec![], calls: 0 };
        gl_check_for_errors(&mut m, true, "vid_common.c", 1170);
        assert_eq!(m.msgs, vec!["GL_CheckForErrors: GL_OUT_OF_MEMORY (called at vid_common.c:1170)\n".to_string()]);
    }

    // ---------- GL_SetDefaults ----------
    #[derive(Default)]
    struct MockGl { events: Vec<String> }
    impl GlPlatform for MockGl {
        fn finish(&mut self) { self.events.push("finish".into()); }
        fn clear_color(&mut self, r: f32, g: f32, b: f32, a: f32) { self.events.push(format!("clear_color:{r},{g},{b},{a}")); }
        fn enable(&mut self, cap: Gluint) { self.events.push(format!("enable:{cap:#x}")); }
        fn disable(&mut self, cap: Gluint) { self.events.push(format!("disable:{cap:#x}")); }
        fn depth_func(&mut self, f: Gluint) { self.events.push(format!("depth_func:{f:#x}")); }
        fn depth_mask(&mut self, f: Glboolean) { self.events.push(format!("depth_mask:{f}")); }
        fn color4f(&mut self, r: f32, g: f32, b: f32, a: f32) { self.events.push(format!("color4f:{r},{g},{b},{a}")); }
        fn stencil_mask(&mut self, m: Gluint) { self.events.push(format!("stencil_mask:{m:#x}")); }
        fn stencil_func(&mut self, f: Gluint, r: Glint, m: Gluint) { self.events.push(format!("stencil_func:{f:#x},{r},{m:#x}")); }
        fn stencil_op(&mut self, a: Gluint, b: Gluint, c: Gluint) { self.events.push(format!("stencil_op:{a:#x},{b:#x},{c:#x}")); }
        fn polygon_mode(&mut self, f: Gluint, m: Gluint) { self.events.push(format!("polygon_mode:{f:#x},{m:#x}")); }
        fn polygon_offset(&mut self, f: f32, u: f32) { self.events.push(format!("polygon_offset:{f},{u}")); }
        fn select_texture(&mut self, u: i32) { self.events.push(format!("select:{u}")); }
        fn tex_envi(&mut self, t: Gluint, p: Gluint, v: Glint) { self.events.push(format!("tex_envi:{t:#x},{p:#x},{v:#x}")); }
        fn alpha_func(&mut self, f: Gluint, r: f32) { self.events.push(format!("alpha_func:{f:#x},{r}")); }
        fn shade_model(&mut self, m: Gluint) { self.events.push(format!("shade_model:{m:#x}")); }
        fn point_size(&mut self, s: f32) { self.events.push(format!("point_size:{s}")); }
        fn line_width(&mut self, w: f32) { self.events.push(format!("line_width:{w}")); }
        fn cull(&mut self, m: Gluint) { self.events.push(format!("cull:{m}")); }
        fn front_face(&mut self, m: Gluint) { self.events.push(format!("front_face:{m}")); }
        fn set_texture_parameters(&mut self) { self.events.push("set_tex_params".into()); }
        fn tex_parameteri(&mut self, _t: Gluint, p: Gluint, v: Glint) { self.events.push(format!("tex_parami:{p:#x}={v:#x}")); }
    }

    #[test]
    fn set_defaults_sequence() {
        let mut gl = MockGl::default();
        gl_set_defaults(&mut gl, true, true, 2);
        let e = &gl.events;
        assert_eq!(e[0], "finish");
        assert!(e.contains(&"clear_color:0.5,0.5,0.5,1".to_string()));
        assert!(e.contains(&"enable:0x809d".to_string())); // MSAA
        assert!(e.contains(&"stencil_mask:0xffffffff".to_string()));
        assert!(e.contains(&"stencil_op:0x1e00,0x1e02,0x1e02".to_string()));
        // multitexture loop: units 1..MAX-1, пропускаются >= max(2): только unit 1
        let selects: Vec<&String> = e.iter().filter(|s| s.starts_with("select:")).collect();
        assert_eq!(selects, vec![&"select:1".to_string(), &"select:0".to_string()]);
        assert!(e.contains(&"point_size:1.2".to_string()));
        assert!(e.contains(&"line_width:1.2".to_string()));
        assert_eq!(e[e.len() - 1], format!("tex_parami:{GL_TEXTURE_WRAP_T:#x}={GL_REPEAT:#x}"));
        // без stencil/msaa
        let mut gl2 = MockGl::default();
        gl_set_defaults(&mut gl2, false, false, 32);
        assert!(!gl2.events.iter().any(|s| s.contains("stencil")));
        assert!(!gl2.events.iter().any(|s| s == "enable:0x809d"));
        // при max=32 loop идёт 31..1
        let selects2: Vec<&String> = gl2.events.iter().filter(|s| s.starts_with("select:")).collect();
        assert_eq!(selects2.len(), 32); // 31..=1 + 0
        assert_eq!(*selects2[0], "select:31".to_string());
    }

    // ---------- DPI ----------
    struct MockDpi { shcore: DpiOutcome, user32: DpiOutcome, logs: Vec<String>, user32_called: bool }
    impl DpiPlatform for MockDpi {
        fn via_shcore(&mut self) -> DpiOutcome { self.shcore }
        fn via_user32(&mut self) -> DpiOutcome { self.user32_called = true; self.user32 }
        fn log(&mut self, m: &str) { self.logs.push(m.to_string()); }
    }

    #[test]
    fn dpi_fallback() {
        let mut p = MockDpi { shcore: DpiOutcome::Success, user32: DpiOutcome::Failed, logs: vec![], user32_called: false };
        assert!(win_set_dpi_awareness(&mut p));
        assert!(!p.user32_called);
        assert_eq!(p.logs, vec!["SetDPIAwareness: Success\n".to_string()]);
        let mut p = MockDpi { shcore: DpiOutcome::InvalidArg, user32: DpiOutcome::Success, logs: vec![], user32_called: false };
        assert!(win_set_dpi_awareness(&mut p));
        assert!(p.user32_called);
        assert!(p.logs.iter().any(|m| m.contains("Invalid argument")));
        assert!(p.logs.iter().any(|m| m.contains("Trying SetProcessDPIAware")));
        let mut p = MockDpi { shcore: DpiOutcome::LibMissing, user32: DpiOutcome::LibMissing, logs: vec![], user32_called: false };
        assert!(!win_set_dpi_awareness(&mut p));
        assert!(p.logs.iter().any(|m| m.contains("Can't load shcore.dll")));
        assert!(p.logs.iter().any(|m| m.contains("Can't load user32.dll")));
        assert_eq!(XashDpiAwareness::SystemDpiAware as i32, 1);
    }

    // ---------- R_Init / VID_CheckChanges / R_Shutdown ----------
    #[derive(Default)]
    struct MockInit { events: Vec<String>, init_ok: bool }
    impl CvarHost for MockInit {
        fn cbuf_add_text(&mut self, _t: &str) {}
        fn cbuf_execute(&mut self) {}
        fn cvar_get(&mut self, _s: &CvarSpec) {}
        fn cvar_set_modified(&mut self, _n: &str) {}
        fn cmd_add(&mut self, _n: &str, _d: &str) {}
        fn cmd_remove(&mut self, n: &str) { self.events.push(format!("remove_cmd:{n}")); }
    }
    impl RInitPlatform for MockInit {
        fn exec_opengl_cfg(&mut self) { self.events.push("exec".into()); }
        fn apply_video_cmdline(&mut self, c: VideoCmdline) { self.events.push(format!("cmdline:{c:?}")); }
        fn set_default_state(&mut self) { self.events.push("default_state".into()); }
        fn set_dpi_awareness(&mut self) { self.events.push("dpi".into()); }
        fn init_open_gl(&mut self) -> bool { self.events.push("init_gl".into()); self.init_ok }
        fn free_open_gl(&mut self) { self.events.push("free_gl".into()); }
        fn fallback_to_dedicated(&mut self) { self.events.push("fallback".into()); }
        fn clear_renderinfo_modified(&mut self) { self.events.push("clear_renderinfo".into()); }
        fn alloc_temp_pool(&mut self) { self.events.push("alloc_pool".into()); }
        fn init_extensions(&mut self) { self.events.push("init_ext".into()); }
        fn set_defaults(&mut self) { self.events.push("set_defaults".into()); }
        fn check_vbo(&mut self) { self.events.push("check_vbo".into()); }
        fn init_images(&mut self) { self.events.push("init_images".into()); }
        fn sprite_init(&mut self) { self.events.push("sprite_init".into()); }
        fn studio_init(&mut self) { self.events.push("studio_init".into()); }
        fn strobe_init(&mut self) { self.events.push("strobe_init".into()); }
        fn clear_decals(&mut self) { self.events.push("clear_decals".into()); }
        fn clear_scene(&mut self) { self.events.push("clear_scene".into()); }
        fn scr_init(&mut self) { self.events.push("scr_init".into()); }
    }
    impl ShutdownPlatform for MockInit {
        fn unload_sprite(&mut self, i: usize) { self.events.push(format!("unload_sprite:{i}")); }
        fn shutdown_images(&mut self) { self.events.push("shutdown_images".into()); }
        fn free_temp_pool(&mut self) { self.events.push("free_pool".into()); }
        fn free_open_gl(&mut self) { self.events.push("free_gl".into()); }
    }

    #[test]
    fn r_init_paths() {
        // уже инициализировано: ранний true без вызовов
        let glw = GlwState { initialized: true, ..Default::default() };
        let mut m = MockInit::default();
        assert!(r_init(&mut m, &glw, &["p"], false, true));
        assert!(m.events.is_empty());
        // успех
        let glw = GlwState::default();
        let mut m = MockInit { init_ok: true, ..Default::default() };
        let args = ["p", "-width", "800", "-height", "600", "-fullscreen"];
        assert!(r_init(&mut m, &glw, &args, false, false));
        assert_eq!(m.events[0], "exec");
        assert!(m.events.iter().any(|e| e.contains("Some((800, 600))")));
        assert!(m.events.iter().any(|e| e.contains("fullscreen: Some(true)")));
        assert_eq!(m.events.last().unwrap(), "scr_init");
        assert!(!m.events.contains(&"dpi".to_string())); // windows=false
        assert!(!m.events.contains(&"fallback".to_string()));
        // провал init_open_gl: remove_commands + free + fallback, false
        let mut m = MockInit { init_ok: false, ..Default::default() };
        assert!(!r_init(&mut m, &glw, &["p"], false, true));
        assert!(m.events.contains(&"dpi".to_string()));
        let tail: Vec<&str> = m.events.iter().map(|s| s.as_str()).collect();
        let pos = |x: &str| tail.iter().position(|e| *e == x).unwrap();
        assert!(pos("remove_cmd:r_info") < pos("remove_cmd:texturelist"));
        assert!(pos("remove_cmd:texturelist") < pos("free_gl"));
        assert!(pos("free_gl") < pos("fallback"));
        assert!(!m.events.contains(&"scr_init".to_string()));
    }

    struct MockCheck { levelshots_mod: bool, renderinfo_mod: bool, set_mode_ok: bool, events: Vec<String> }
    impl VidCheckPlatform for MockCheck {
        fn scr_init(&mut self) { self.events.push("scr_init".into()); }
        fn allow_levelshots_modified(&mut self) -> bool { self.levelshots_mod }
        fn free_loading_bar(&mut self) { self.events.push("free_bar".into()); }
        fn register_textures(&mut self) { self.events.push("register_textures".into()); }
        fn clear_allow_levelshots_modified(&mut self) { self.events.push("clear_levelshots".into()); self.levelshots_mod = false; }
        fn renderinfo_modified(&mut self) -> bool { self.renderinfo_mod }
        fn vid_set_mode(&mut self) -> bool { self.events.push("set_mode".into()); self.set_mode_ok }
        fn warn_failed_init(&mut self) { self.events.push("warn".into()); }
        fn fallback_to_dedicated(&mut self) { self.events.push("fallback".into()); }
        fn clear_renderinfo_modified(&mut self) { self.events.push("clear_renderinfo".into()); }
        fn scr_vid_init(&mut self) { self.events.push("scr_vid_init".into()); }
    }

    #[test]
    fn vid_check_changes_paths() {
        // ничего не modified
        let mut m = MockCheck { levelshots_mod: false, renderinfo_mod: false, set_mode_ok: true, events: vec![] };
        vid_check_changes(&mut m);
        assert_eq!(m.events, vec!["scr_init".to_string()]);
        // levelshots + renderinfo ok
        let mut m = MockCheck { levelshots_mod: true, renderinfo_mod: true, set_mode_ok: true, events: vec![] };
        vid_check_changes(&mut m);
        assert_eq!(m.events, vec!["scr_init", "free_bar", "register_textures", "clear_levelshots", "set_mode", "clear_renderinfo", "scr_vid_init"]);
        assert!(!m.levelshots_mod);
        // set_mode fail -> warn + fallback (modified НЕ сбрасывается)
        let mut m = MockCheck { levelshots_mod: false, renderinfo_mod: true, set_mode_ok: false, events: vec![] };
        vid_check_changes(&mut m);
        assert_eq!(m.events, vec!["scr_init", "set_mode", "warn", "fallback"]);
    }

    #[test]
    fn r_shutdown_paths() {
        let glw = GlwState::default();
        let mut m = MockInit::default();
        r_shutdown(&mut m, &glw, &[true, true, true]);
        assert!(m.events.is_empty()); // не initialized
        let glw = GlwState { initialized: true, ..Default::default() };
        let mut m = MockInit::default();
        // индекс 0 пропускается (цикл с 1), пустые пропускаются
        r_shutdown(&mut m, &glw, &[true, false, true, false, true]);
        assert_eq!(m.events[0], "unload_sprite:2");
        assert_eq!(m.events[1], "unload_sprite:4");
        assert!(m.events.contains(&"shutdown_images".to_string()));
        assert!(m.events.contains(&"free_pool".to_string()));
        assert_eq!(m.events.last().unwrap(), "free_gl");
    }
}
