//! Порт `xash3d/engine/client/gl_backend.c` (773 строки) — OpenGL backend:
//! state-cache текстурных юнитов, матрица/tmu/texgen/cull/render-mode,
//! `r_speeds`-сообщения и скриншоты (`VID_ScreenShot`/`VID_CubemapShot`/
//! `R_ShowTextures`).
//!
//! GL-вызовов в state-логике нет: она ходит только через trait [`GlBackend`]:
//! вся логика состояния/переходов — настоящая, а сами `pgl*`-операции
//! вынесены в локальный trait [`GlBackend`] (методы зеркалят C-вызовы
//! `pgl*`), у которого по умолчанию нейтральные тела (no-op / `false` / `0`).
//! Поверх trait'а есть
//! [`RecordingGl`] — записывающий бэкенд: каждое GL-действие пишется в
//! [`GlCommand`], поэтому state-переходы тестируются без GPU; и [`RealGl`] —
//! настоящий OpenGL через FFI в libGL (`#[link(name = "GL")]`, без внешних
//! крейтов), реализующий все методы trait'а. Контекст GL крейт НЕ создаёт —
//! его делает интегратор, RealGl только вызывает в текущий контекст.
//!
//! Всё вне-ГЛ окружение (`R_Set2DMode`, файловая система, `Image_Process`,
//! вывод текста, таблица текстур, cvar-запись) — trait [`BackendHost`]
//! (тоже с нейтральными телами по умолчанию) + записывающий [`RecordingHost`].
//!
//! Минимальные типы, помеченные `dedup` (интегратору смержить с главными):
//! [`GlEnum`]/[`GlInt`], [`GlState`]/`glstate_t`, [`GlConfig`]/`glconfig_t`,
//! [`RefSpeeds`]/`ref_speeds_t`, [`CMatrix4x4`], [`Envmap`], [`RgbData`],
//! [`TextureInfo`], [`CvarI32`]-аналог — поля-скаляры на [`Backend`].

#![allow(non_camel_case_types, non_snake_case)]

use std::collections::HashSet;

// ---- базовые GL-типы (dedup) ----
/// dedup: C `GLenum`.
pub type GlEnum = u32;
/// dedup: C `GLint`.
pub type GlInt = i32;
/// dedup: C `qboolean` (здесь — `bool`).
pub type Qbool = bool;
/// dedup: C `cmatrix4x4`/`matrix4x4` — `float[4][4]`.
pub type CMatrix4x4 = [[f32; 4]; 4];

// ---- константы оригинала (dedup) ----
pub const MAX_TEXTURE_UNITS: usize = 32;
pub const MAX_TEXTURES: i32 = 4096;
pub const MAX_STRING: usize = 256;
/// dedup: C `MAX_SYSPATH = PATH_MAX` (Linux).
pub const MAX_SYSPATH: usize = 4096;
pub const XASH_TEXTURE0: GlInt = 0;
/// C: `RP_ENVVIEW = BIT(1)`.
pub const RP_ENVVIEW: i32 = 1 << 1;

// GL enum'ы, реально используемые в gl_backend.c (gl_export.h).
pub const GL_NONE: GlEnum = 0;
pub const GL_ONE: GlEnum = 0x1;
pub const GL_QUADS: GlEnum = 0x0007;
pub const GL_SRC_ALPHA: GlEnum = 0x0302;
pub const GL_ONE_MINUS_SRC_ALPHA: GlEnum = 0x0303;
pub const GL_CCW: GlEnum = 0x0901;
pub const GL_CW: GlEnum = 0x0900;
pub const GL_ALPHA_TEST: GlEnum = 0x0BC0;
pub const GL_BLEND: GlEnum = 0x0BE2;
pub const GL_CULL_FACE: GlEnum = 0x0B44;
pub const GL_TEXTURE_GEN_S: GlEnum = 0x0C60;
pub const GL_TEXTURE_GEN_T: GlEnum = 0x0C61;
pub const GL_TEXTURE_GEN_R: GlEnum = 0x0C62;
pub const GL_TEXTURE_GEN_Q: GlEnum = 0x0C63;
pub const GL_PACK_ALIGNMENT: GlEnum = 0x0D05;
pub const GL_UNSIGNED_BYTE: GlEnum = 0x1401;
pub const GL_TEXTURE: GlEnum = 0x1702;
pub const GL_RGB: GlEnum = 0x1907;
pub const GL_RGBA: GlEnum = 0x1908;
pub const GL_S: GlEnum = 0x2000;
pub const GL_T: GlEnum = 0x2001;
pub const GL_R: GlEnum = 0x2002;
pub const GL_Q: GlEnum = 0x2003;
pub const GL_MODULATE: GlEnum = 0x2100;
pub const GL_TEXTURE_ENV_MODE: GlEnum = 0x2200;
pub const GL_TEXTURE_ENV: GlEnum = 0x2300;
pub const GL_TEXTURE_GEN_MODE: GlEnum = 0x2500;
pub const GL_COLOR_BUFFER_BIT: GlEnum = 0x0000_4000;
pub const GL_TEXTURE_COORD_ARRAY: GlEnum = 0x8078;
pub const GL_TEXTURE0_ARB: GlEnum = 0x84C0;
pub const GL_TEXTURE_CUBE_MAP_ARB: GlEnum = 0x8513;
pub const GL_TEXTURE0_SGIS: GlEnum = 0x835E;
pub const GL_TEXTURE_COMPARE_MODE_ARB: GlEnum = 0x884C;
pub const GL_COMPARE_R_TO_TEXTURE_ARB: GlEnum = 0x884E;

// kRender* (const.h).
pub const K_RENDER_NORMAL: i32 = 0;
pub const K_RENDER_TRANS_COLOR: i32 = 1;
pub const K_RENDER_TRANS_TEXTURE: i32 = 2;
pub const K_RENDER_GLOW: i32 = 3;
pub const K_RENDER_TRANS_ALPHA: i32 = 4;
pub const K_RENDER_TRANS_ADD: i32 = 5;
pub const K_RENDER_WORLD_GLOW: i32 = 6;

// image flags (common.h, imgFlags_t).
pub const IMAGE_CUBEMAP: u32 = 1 << 0;
pub const IMAGE_HAS_ALPHA: u32 = 1 << 1;
pub const IMAGE_HAS_COLOR: u32 = 1 << 2;
pub const IMAGE_SKYBOX: u32 = 1 << 5;
pub const IMAGE_FLIP_X: u32 = 1 << 16;
pub const IMAGE_FLIP_Y: u32 = 1 << 17;
pub const IMAGE_RESAMPLE: u32 = 1 << 20;
pub const IMAGE_QUANTIZE: u32 = 1 << 25;

// pixel formats (common.h, pixformat_t) — только значения/bpp для шотов.
pub const PF_UNKNOWN: u32 = 0;
pub const PF_INDEXED_24: u32 = 1;
pub const PF_INDEXED_32: u32 = 2;
pub const PF_RGBA_32: u32 = 3;
pub const PF_BGRA_32: u32 = 4;
pub const PF_RGB_24: u32 = 5;
pub const PF_BGR_24: u32 = 6;
pub const PF_DXT1: u32 = 7;
pub const PF_DXT3: u32 = 8;
pub const PF_DXT5: u32 = 9;

/// dedup: `PFDesc[type].bpp` для реально используемых форматов.
pub const fn pix_format_bpp(pix_type: u32) -> usize {
    match pix_type {
        PF_RGBA_32 | PF_BGRA_32 => 4,
        PF_RGB_24 | PF_BGR_24 => 3,
        _ => 0,
    }
}

// screenshot types (client.h).
pub const VID_SCREENSHOT: i32 = 0;
pub const VID_LEVELSHOT: i32 = 1;
pub const VID_MINISHOT: i32 = 2;
pub const VID_MAPSHOT: i32 = 3;
pub const VID_SNAPSHOT: i32 = 4;

// texture flags (render_api.h, texFlags_t) — только используемые здесь.
pub const TF_DEPTHMAP: u32 = 1 << 7;
pub const TF_TEXTURE_RECTANGLE: u32 = 1 << 22;
pub const TF_NOCOMPARE: u32 = 1 << 27;

// ---- минимальные типы состояния (dedup) ----

/// dedup: C `glstate_t` (gl_local.h). Порядок/поля как в C.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GlState {
    pub width: i32,
    pub height: i32,
    pub full_screen: bool,
    pub wide_screen: bool,
    pub active_tmu: i32,
    pub current_textures: [i32; MAX_TEXTURE_UNITS],
    pub current_texture_targets: [GlEnum; MAX_TEXTURE_UNITS],
    pub tex_identity_matrix: [bool; MAX_TEXTURE_UNITS],
    /// 0 — выкл, OR 1-S/2-T/4-R/8-Q.
    pub gen_st_enabled: [i32; MAX_TEXTURE_UNITS],
    /// 0 — выкл, 1 — texture-coord-array, 2 — cubemap.
    pub tex_coord_array_mode: [i32; MAX_TEXTURE_UNITS],
    pub face_cull: i32,
    pub front_face: i32,
    pub draw_trans: bool,
    pub stencil_enabled: bool,
    pub in_2d_mode: bool,
}
pub type glstate_t = GlState;

/// dedup: C `glconfig_t` — только поля, читаемые gl_backend.c.
/// `GL_Support(...)` и не-NULL `pgl*`-указатели моделируются bool-флагами
/// (compile-time `#ifdef XASH_NANOGL`/`XASH_BLEND_ES_WORKAROUND` — runtime).
#[derive(Debug, Clone, PartialEq)]
pub struct GlConfig {
    pub max_texture_units: i32,
    pub max_texture_coords: i32,
    pub max_teximage_units: i32,
    /// -1 — не посчитан (сентинл `GL_MaxTextureUnits`).
    pub max_texture_units_cached: i32,
    pub support_glsl100: bool,
    pub support_multitexture: bool,
    pub has_active_texture_arb: bool,
    pub has_select_texture_sgis: bool,
    pub has_multi_tex_coord2f: bool,
    pub has_mtex_coord2f_sgis: bool,
    pub blend_es_workaround: bool,
}
impl Default for GlConfig {
    fn default() -> Self {
        Self {
            max_texture_units: 0,
            max_texture_coords: 0,
            max_teximage_units: 0,
            max_texture_units_cached: -1,
            support_glsl100: false,
            support_multitexture: false,
            has_active_texture_arb: false,
            has_select_texture_sgis: false,
            has_multi_tex_coord2f: false,
            has_mtex_coord2f_sgis: false,
            blend_es_workaround: false,
        }
    }
}
pub type glconfig_t = GlConfig;

/// dedup: C `ref_speeds_t` (`r_stats`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RefSpeeds {
    pub c_world_polys: u32,
    pub c_brush_polys: u32,
    pub c_studio_polys: u32,
    pub c_sprite_polys: u32,
    pub c_world_leafs: u32,
    pub c_view_beams_count: u32,
    pub c_active_tents_count: u32,
    pub c_studio_models_drawn: u32,
    pub c_sprite_models_drawn: u32,
    pub c_particle_count: u32,
    pub c_mirror_passes: u32,
    pub c_client_ents: u32,
}
pub type ref_speeds_t = RefSpeeds;

/// dedup: C `envmap_t`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Envmap {
    pub angles: [f32; 3],
    pub flags: u32,
}
pub type envmap_t = Envmap;

/// C: `r_skyBoxInfo[6]`.
pub const R_SKY_BOX_INFO: [Envmap; 6] = [
    Envmap { angles: [0.0, 270.0, 180.0], flags: IMAGE_FLIP_X },
    Envmap { angles: [0.0, 90.0, 180.0], flags: IMAGE_FLIP_X },
    Envmap { angles: [-90.0, 0.0, 180.0], flags: IMAGE_FLIP_X },
    Envmap { angles: [90.0, 0.0, 180.0], flags: IMAGE_FLIP_X },
    Envmap { angles: [0.0, 0.0, 180.0], flags: IMAGE_FLIP_X },
    Envmap { angles: [0.0, 180.0, 180.0], flags: IMAGE_FLIP_X },
];
/// C: `r_envMapInfo[6]`.
pub const R_ENV_MAP_INFO: [Envmap; 6] = [
    Envmap { angles: [0.0, 0.0, 90.0], flags: 0 },
    Envmap { angles: [0.0, 180.0, -90.0], flags: 0 },
    Envmap { angles: [0.0, 90.0, 0.0], flags: 0 },
    Envmap { angles: [0.0, 270.0, 180.0], flags: 0 },
    Envmap { angles: [-90.0, 180.0, -90.0], flags: 0 },
    Envmap { angles: [90.0, 0.0, 90.0], flags: 0 },
];

/// dedup: C `rgbdata_t` — минимум для шотов (без palette-декодеров).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RgbData {
    pub width: u16,
    pub height: u16,
    pub depth: u16,
    pub pix_type: u32,
    pub flags: u32,
    pub encode: u16,
    pub num_mips: u8,
    pub palette: Option<Vec<u8>>,
    pub buffer: Vec<u8>,
    pub fog_params: [u8; 4],
    pub size: usize,
}
impl RgbData {
    pub fn new(width: u16, height: u16, pix_type: u32, flags: u32) -> Self {
        let size = width as usize * height as usize * pix_format_bpp(pix_type);
        Self {
            width,
            height,
            depth: 0,
            pix_type,
            flags,
            encode: 0,
            num_mips: 0,
            palette: None,
            buffer: vec![0; size],
            fog_params: [0; 4],
            size,
        }
    }
}
pub type rgbdata_t = RgbData;

/// dedup: C `gltexture_t` — только поля, читаемые `R_ShowTextures`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TextureInfo {
    pub name: String,
    pub width: u16,
    pub height: u16,
    pub target: GlEnum,
    pub texnum: u32,
    pub flags: u32,
}

// ---- чистые хелперы (dedup) ----

/// dedup: C `bound(min, val, max)` (mathlib).
pub fn bound_f32(min: f32, val: f32, max: f32) -> f32 {
    val.clamp(min, max)
}

/// dedup: транспонирование `Matrix4x4_ToArrayFloatGL` (gl_rmath.c) — реальная логика.
pub fn matrix4x4_to_array_float_gl(src: &CMatrix4x4, out: &mut [f32; 16]) {
    out[0] = src[0][0];
    out[1] = src[1][0];
    out[2] = src[2][0];
    out[3] = src[3][0];
    out[4] = src[0][1];
    out[5] = src[1][1];
    out[6] = src[2][1];
    out[7] = src[3][1];
    out[8] = src[0][2];
    out[9] = src[1][2];
    out[10] = src[2][2];
    out[11] = src[3][2];
    out[12] = src[0][3];
    out[13] = src[1][3];
    out[14] = src[2][3];
    out[15] = src[3][3];
}

/// dedup: таблица `VID_ImageAdjustGamma` — реальная логика.
/// `g = 1/bound(0.5, vid_gamma, 2.3)`; при `g == 1.0` — тождественная.
pub fn gamma_table(vid_gamma: f32) -> [u8; 256] {
    let g = 1.0f32 / bound_f32(0.5, vid_gamma, 2.3);
    let mut table = [0u8; 256];
    for (i, slot) in table.iter_mut().enumerate() {
        *slot = if g == 1.0 {
            i as u8
        } else {
            bound_f32(0.0, 255.0 * ((i as f32 + 0.5) / 255.5).powf(g) + 0.5, 255.0) as u8
        };
    }
    table
}

/// dedup: `Q_strncpy(dst, src, size)` — копирует до `size-1` байт (+NUL в C).
fn q_strncpy(dst: &mut String, src: &str, size: usize) {
    if size == 0 {
        return;
    }
    let cap = size - 1;
    let mut end = src.len().min(cap);
    while end > 0 && !src.is_char_boundary(end) {
        end -= 1;
    }
    dst.clear();
    dst.push_str(&src[..end]);
}

/// dedup: `FS_StripExtension` (filesystem.c) — byte-faithful версия.
pub fn fs_strip_extension(path: &str) -> String {
    let bytes = path.as_bytes();
    let mut length = bytes.len();
    if length > 0 {
        length -= 1;
        while length > 0 && bytes[length] != b'.' {
            length -= 1;
            if matches!(bytes[length], b'/' | b'\\' | b':') {
                return path.to_string();
            }
        }
        if length > 0 {
            return path[..length].to_string();
        }
    }
    path.to_string()
}

/// dedup: `FS_DefaultExtension` — дописать расширение, если его нет.
pub fn fs_default_extension(path: &str, extension: &str) -> String {
    let bytes = path.as_bytes();
    let mut idx = bytes.len().saturating_sub(1);
    loop {
        if path.is_empty() {
            break;
        }
        if bytes[idx] == b'/' || bytes[idx] == b'\\' {
            break;
        }
        if bytes[idx] == b'.' {
            return path.to_string();
        }
        if idx == 0 {
            break;
        }
        idx -= 1;
    }
    format!("{path}{extension}")
}

/// dedup: `FS_FileBase` — имя без пути и расширения.
pub fn fs_file_base(path: &str) -> String {
    if path.is_empty() {
        return String::new();
    }
    let bytes = path.as_bytes();
    let mut end = bytes.len() - 1;
    while end > 0 && bytes[end] != b'.' && bytes[end] != b'/' && bytes[end] != b'\\' {
        end -= 1;
    }
    if bytes[end] != b'.' {
        end = bytes.len() - 1;
    } else {
        end -= 1;
    }
    let mut start = bytes.len() - 1;
    while start > 0 && bytes[start] != b'/' && bytes[start] != b'\\' {
        start -= 1;
    }
    // start указывает на разделитель (или 0); C копирует с start+1.
    let begin = if bytes[start] == b'/' || bytes[start] == b'\\' {
        start + 1
    } else {
        0
    };
    if begin > end || begin >= path.len() {
        return String::new();
    }
    path[begin..=end].to_string()
}

// ---- trait GL-операций (зеркало pgl* из gl_backend.c) ----

/// Одна записанная GL-команда [`RecordingGl`].
#[derive(Debug, Clone, PartialEq)]
pub enum GlCommand {
    MatrixMode(GlEnum),
    LoadMatrixf([f32; 16]),
    LoadIdentity,
    ActiveTextureARB(GlEnum),
    ClientActiveTextureARB(GlEnum),
    SelectTextureSGIS(GlEnum),
    MultiTexCoord2f(GlEnum, f32, f32),
    MTexCoord2fSGIS(GlEnum, f32, f32),
    Enable(GlEnum),
    Disable(GlEnum),
    TexGeni(GlEnum, GlEnum, GlInt),
    EnableClientState(GlEnum),
    DisableClientState(GlEnum),
    CullFace(GlEnum),
    FrontFace(GlEnum),
    TexEnvi(GlEnum, GlEnum, GlInt),
    BlendFunc(GlEnum, GlEnum),
    PixelStorei(GlEnum, GlInt),
    ReadPixels(i32, i32, i32, i32, GlEnum, GlEnum, usize),
    Clear(GlEnum),
    Finish,
    TexParameteri(GlEnum, GlEnum, GlInt),
    TexCoord2f(f32, f32),
    Vertex2f(f32, f32),
    Begin(GlEnum),
    End,
    Color4f(f32, f32, f32, f32),
}

/// Локальный trait реальных GL-операций: методы = `pgl*`-вызовы C-файла.
/// По умолчанию — нейтральные тела: void-методы — no-op, `is_texture` —
/// `false` (реальный GL даёт [`RealGl`], для тестов — [`RecordingGl`]).
pub trait GlBackend {
    fn matrix_mode(&mut self, _mode: GlEnum) {}
    fn load_matrixf(&mut self, _m: &[f32; 16]) {}
    fn load_identity(&mut self) {}
    fn active_texture_arb(&mut self, _tex: GlEnum) {}
    fn client_active_texture_arb(&mut self, _tex: GlEnum) {}
    fn select_texture_sgis(&mut self, _tex: GlEnum) {}
    fn multi_tex_coord2f(&mut self, _tex: GlEnum, _s: f32, _t: f32) {}
    fn mtex_coord2f_sgis(&mut self, _tex: GlEnum, _s: f32, _t: f32) {}
    fn enable(&mut self, _cap: GlEnum) {}
    fn disable(&mut self, _cap: GlEnum) {}
    fn tex_geni(&mut self, _coord: GlEnum, _pname: GlEnum, _param: GlInt) {}
    fn enable_client_state(&mut self, _cap: GlEnum) {}
    fn disable_client_state(&mut self, _cap: GlEnum) {}
    fn cull_face(&mut self, _mode: GlEnum) {}
    fn front_face(&mut self, _mode: GlEnum) {}
    fn tex_envi(&mut self, _target: GlEnum, _pname: GlEnum, _param: GlInt) {}
    fn blend_func(&mut self, _src: GlEnum, _dst: GlEnum) {}
    fn pixel_storei(&mut self, _pname: GlEnum, _param: GlInt) {}
    fn read_pixels(&mut self, _x: i32, _y: i32, _w: i32, _h: i32, _fmt: GlEnum, _ty: GlEnum, _pixels: &mut [u8]) {}
    fn clear(&mut self, _mask: GlEnum) {}
    fn finish(&mut self) {}
    fn tex_parameteri(&mut self, _target: GlEnum, _pname: GlEnum, _param: GlInt) {}
    fn tex_coord2f(&mut self, _s: f32, _t: f32) {}
    fn vertex2f(&mut self, _x: f32, _y: f32) {}
    fn begin(&mut self, _mode: GlEnum) {}
    fn end(&mut self) {}
    fn color4f(&mut self, _r: f32, _g: f32, _b: f32, _a: f32) {}
    fn is_texture(&mut self, _tex: u32) -> bool {
        false
    }
}

/// Записывающий GL-бэкенд: реальные state-переходы вызывающего кода ведут
/// к реальным записям [`GlCommand`]; `read_pixels` оставляет буфер нулей.
#[derive(Debug, Default)]
pub struct RecordingGl {
    pub commands: Vec<GlCommand>,
    pub existing_textures: HashSet<u32>,
}
impl RecordingGl {
    pub fn null() -> Self {
        Self::default()
    }
    pub fn count(&self, pred: impl Fn(&GlCommand) -> bool) -> usize {
        self.commands.iter().filter(|c| pred(c)).count()
    }
    pub fn has(&self, cmd: &GlCommand) -> bool {
        self.commands.contains(cmd)
    }
}
impl GlBackend for RecordingGl {
    fn matrix_mode(&mut self, mode: GlEnum) {
        self.commands.push(GlCommand::MatrixMode(mode));
    }
    fn load_matrixf(&mut self, m: &[f32; 16]) {
        self.commands.push(GlCommand::LoadMatrixf(*m));
    }
    fn load_identity(&mut self) {
        self.commands.push(GlCommand::LoadIdentity);
    }
    fn active_texture_arb(&mut self, tex: GlEnum) {
        self.commands.push(GlCommand::ActiveTextureARB(tex));
    }
    fn client_active_texture_arb(&mut self, tex: GlEnum) {
        self.commands.push(GlCommand::ClientActiveTextureARB(tex));
    }
    fn select_texture_sgis(&mut self, tex: GlEnum) {
        self.commands.push(GlCommand::SelectTextureSGIS(tex));
    }
    fn multi_tex_coord2f(&mut self, tex: GlEnum, s: f32, t: f32) {
        self.commands.push(GlCommand::MultiTexCoord2f(tex, s, t));
    }
    fn mtex_coord2f_sgis(&mut self, tex: GlEnum, s: f32, t: f32) {
        self.commands.push(GlCommand::MTexCoord2fSGIS(tex, s, t));
    }
    fn enable(&mut self, cap: GlEnum) {
        self.commands.push(GlCommand::Enable(cap));
    }
    fn disable(&mut self, cap: GlEnum) {
        self.commands.push(GlCommand::Disable(cap));
    }
    fn tex_geni(&mut self, coord: GlEnum, pname: GlEnum, param: GlInt) {
        self.commands.push(GlCommand::TexGeni(coord, pname, param));
    }
    fn enable_client_state(&mut self, cap: GlEnum) {
        self.commands.push(GlCommand::EnableClientState(cap));
    }
    fn disable_client_state(&mut self, cap: GlEnum) {
        self.commands.push(GlCommand::DisableClientState(cap));
    }
    fn cull_face(&mut self, mode: GlEnum) {
        self.commands.push(GlCommand::CullFace(mode));
    }
    fn front_face(&mut self, mode: GlEnum) {
        self.commands.push(GlCommand::FrontFace(mode));
    }
    fn tex_envi(&mut self, target: GlEnum, pname: GlEnum, param: GlInt) {
        self.commands.push(GlCommand::TexEnvi(target, pname, param));
    }
    fn blend_func(&mut self, src: GlEnum, dst: GlEnum) {
        self.commands.push(GlCommand::BlendFunc(src, dst));
    }
    fn pixel_storei(&mut self, pname: GlEnum, param: GlInt) {
        self.commands.push(GlCommand::PixelStorei(pname, param));
    }
    fn read_pixels(&mut self, x: i32, y: i32, w: i32, h: i32, fmt: GlEnum, ty: GlEnum, pixels: &mut [u8]) {
        self.commands.push(GlCommand::ReadPixels(x, y, w, h, fmt, ty, pixels.len()));
    }
    fn clear(&mut self, mask: GlEnum) {
        self.commands.push(GlCommand::Clear(mask));
    }
    fn finish(&mut self) {
        self.commands.push(GlCommand::Finish);
    }
    fn tex_parameteri(&mut self, target: GlEnum, pname: GlEnum, param: GlInt) {
        self.commands.push(GlCommand::TexParameteri(target, pname, param));
    }
    fn tex_coord2f(&mut self, s: f32, t: f32) {
        self.commands.push(GlCommand::TexCoord2f(s, t));
    }
    fn vertex2f(&mut self, x: f32, y: f32) {
        self.commands.push(GlCommand::Vertex2f(x, y));
    }
    fn begin(&mut self, mode: GlEnum) {
        self.commands.push(GlCommand::Begin(mode));
    }
    fn end(&mut self) {
        self.commands.push(GlCommand::End);
    }
    fn color4f(&mut self, r: f32, g: f32, b: f32, a: f32) {
        self.commands.push(GlCommand::Color4f(r, g, b, a));
    }
    fn is_texture(&mut self, tex: u32) -> bool {
        self.existing_textures.contains(&tex)
    }
}

// ---- реальный OpenGL FFI (platform realization) ----
//
// Подмножество C API OpenGL 1.0–1.3 объявлено здесь вручную; линкуется
// системная libGL (`#[link(name = "GL")]`), внешних крейтов нет. Контекст
// крейт не создаёт и не требует: все вызовы идут в текущий контекст,
// который создал интегратор (glX/EGL/SDL). ARB-варианты
// Active/ClientActive/MultiTexCoord — с теми же сигнатурами в core GL 1.3
// (`glActiveTexture` и т.д.), поэтому мапятся напрямую. SGIS-функции
// (`glSelectTextureSGIS`/`glMTexCoord2fSGIS`) в libGL не экспортируются —
// в оригинале это `pgl*`-указатели из gl_dynamic.h (load_proc); здесь они
// резолвятся через dlsym из libGL.so.1 (хэндл dlopen("libGL.so.1",
// RTLD_NOW|RTLD_GLOBAL) кэшируется в OnceLock, символы — тоже), а при
// отсутствии (null) SGIS-методы RealGl — no-op, без паники (см. impl).

use std::ffi::{c_char, c_int, c_void};
use std::sync::OnceLock;

#[link(name = "GL")]
extern "C" {
    fn glMatrixMode(mode: GlEnum);
    fn glLoadMatrixf(m: *const f32);
    fn glLoadIdentity();
    fn glActiveTexture(tex: GlEnum);
    fn glClientActiveTexture(tex: GlEnum);
    fn glMultiTexCoord2f(tex: GlEnum, s: f32, t: f32);
    fn glEnable(cap: GlEnum);
    fn glDisable(cap: GlEnum);
    fn glTexGeni(coord: GlEnum, pname: GlEnum, param: GlInt);
    fn glEnableClientState(cap: GlEnum);
    fn glDisableClientState(cap: GlEnum);
    fn glCullFace(mode: GlEnum);
    fn glFrontFace(mode: GlEnum);
    fn glTexEnvi(target: GlEnum, pname: GlEnum, param: GlInt);
    fn glBlendFunc(src: GlEnum, dst: GlEnum);
    fn glPixelStorei(pname: GlEnum, param: GlInt);
    fn glReadPixels(x: GlInt, y: GlInt, w: GlInt, h: GlInt, format: GlEnum, ty: GlEnum, pixels: *mut c_void);
    fn glClear(mask: GlEnum);
    fn glFinish();
    fn glTexParameteri(target: GlEnum, pname: GlEnum, param: GlInt);
    fn glTexCoord2f(s: f32, t: f32);
    fn glVertex2f(x: f32, y: f32);
    fn glBegin(mode: GlEnum);
    fn glEnd();
    fn glColor4f(r: f32, g: f32, b: f32, a: f32);
    fn glIsTexture(tex: u32) -> u8; // GLboolean
    fn glGetError() -> GlEnum;
}

// glibc >= 2.34: dlopen/dlsym живут в libc, отдельный -ldl не нужен
// (и libdl.so на этой системе вообще нет — только libdl.so.2).
extern "C" {
    fn dlopen(filename: *const c_char, flag: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}

const RTLD_NOW: c_int = 2;
const RTLD_GLOBAL: c_int = 0x00100;

/// Хэндл libGL.so.1: dlopen один раз на процесс, кэш в OnceLock
/// (хэндл намеренно не закрывается — живёт весь процесс, как pgl* в C).
/// usize — чтобы OnceLock был Send/Sync; null хранится как 0.
static LIBGL_HANDLE: OnceLock<usize> = OnceLock::new();

fn libgl_handle() -> *mut c_void {
    *LIBGL_HANDLE.get_or_init(|| unsafe {
        dlopen(
            b"libGL.so.1\0".as_ptr().cast(),
            RTLD_NOW | RTLD_GLOBAL,
        ) as usize
    }) as *mut c_void
}

/// Резолв символа из libGL.so.1 через dlopen/dlsym; `name` — NUL-terminated.
/// Возвращает null, если libGL/символ недоступны.
pub fn resolve_gl_symbol(name: &'static [u8]) -> *mut c_void {
    unsafe {
        let handle = libgl_handle();
        if handle.is_null() {
            return std::ptr::null_mut();
        }
        dlsym(handle, name.as_ptr().cast())
    }
}

type SelectTextureSgisFn = unsafe extern "C" fn(GlEnum);
type MTexCoord2fSgisFn = unsafe extern "C" fn(GlEnum, f32, f32);

static SELECT_TEXTURE_SGIS_FN: OnceLock<Option<SelectTextureSgisFn>> = OnceLock::new();
static MTEX_COORD2F_SGIS_FN: OnceLock<Option<MTexCoord2fSgisFn>> = OnceLock::new();

fn resolve_select_texture_sgis() -> Option<SelectTextureSgisFn> {
    *SELECT_TEXTURE_SGIS_FN.get_or_init(|| {
        let p = resolve_gl_symbol(b"glSelectTextureSGIS\0");
        if p.is_null() {
            None
        } else {
            Some(unsafe { std::mem::transmute::<*mut c_void, SelectTextureSgisFn>(p) })
        }
    })
}

fn resolve_mtex_coord2f_sgis() -> Option<MTexCoord2fSgisFn> {
    *MTEX_COORD2F_SGIS_FN.get_or_init(|| {
        let p = resolve_gl_symbol(b"glMTexCoord2fSGIS\0");
        if p.is_null() {
            None
        } else {
            Some(unsafe { std::mem::transmute::<*mut c_void, MTexCoord2fSgisFn>(p) })
        }
    })
}

/// Реальный GL-бэкенд поверх trait'а [`GlBackend`]: каждый метод — прямой
/// вызов соответствующего `gl*` в текущий контекст. SGIS-методы требуют
/// функций, которых нет в экспорте libGL: они резолвятся dlsym'ом из
/// libGL.so.1 (хэндл и сами указатели — OnceLock-кэш); если символ null,
/// SGIS-методы — no-op (panic'а нет), а доступность проверяется
/// `has_select_texture_sgis()`/`has_mtex_coord2f_sgis()` до выбора ветки пути.
#[derive(Debug)]
pub struct RealGl {
    select_texture_sgis: Option<SelectTextureSgisFn>,
    mtex_coord2f_sgis: Option<MTexCoord2fSgisFn>,
}

impl RealGl {
    pub fn new() -> Self {
        Self {
            select_texture_sgis: resolve_select_texture_sgis(),
            mtex_coord2f_sgis: resolve_mtex_coord2f_sgis(),
        }
    }
    pub fn has_select_texture_sgis(&self) -> bool {
        self.select_texture_sgis.is_some()
    }
    pub fn has_mtex_coord2f_sgis(&self) -> bool {
        self.mtex_coord2f_sgis.is_some()
    }
    /// SGIS-доступность целиком (для `GlConfig::has_select_texture_sgis` и т.п.).
    pub fn sgis_available(&self) -> bool {
        self.has_select_texture_sgis() && self.has_mtex_coord2f_sgis()
    }
    /// `glGetError()` текущего контекста (GL_NO_ERROR = 0 при успехе).
    pub fn get_error(&self) -> GlEnum {
        unsafe { glGetError() }
    }
}

impl Default for RealGl {
    fn default() -> Self {
        Self::new()
    }
}

impl GlBackend for RealGl {
    fn matrix_mode(&mut self, mode: GlEnum) {
        unsafe { glMatrixMode(mode) }
    }
    fn load_matrixf(&mut self, m: &[f32; 16]) {
        unsafe { glLoadMatrixf(m.as_ptr()) }
    }
    fn load_identity(&mut self) {
        unsafe { glLoadIdentity() }
    }
    fn active_texture_arb(&mut self, tex: GlEnum) {
        unsafe { glActiveTexture(tex) } // core GL 1.3 == ARB-вариант
    }
    fn client_active_texture_arb(&mut self, tex: GlEnum) {
        unsafe { glClientActiveTexture(tex) }
    }
    fn select_texture_sgis(&mut self, tex: GlEnum) {
        // NEEDS load_proc: если glSelectTextureSGIS отсутствует в libGL
        // (dlsym дал null), интегратору нужен load_proc —
        // glXGetProcAddress/SDL_GL_GetProcAddress, как pgl* в gl_dynamic.h.
        // До тех пор метод — no-op (аналог `false` для void-метода),
        // доступность — has_select_texture_sgis() = false; без паник.
        if let Some(f) = self.select_texture_sgis {
            unsafe { f(tex) }
        }
    }
    fn multi_tex_coord2f(&mut self, tex: GlEnum, s: f32, t: f32) {
        unsafe { glMultiTexCoord2f(tex, s, t) }
    }
    fn mtex_coord2f_sgis(&mut self, tex: GlEnum, s: f32, t: f32) {
        // NEEDS load_proc: если glMTexCoord2fSGIS отсутствует в libGL
        // (dlsym дал null), интегратору нужен load_proc —
        // glXGetProcAddress/SDL_GL_GetProcAddress, как pgl* в gl_dynamic.h.
        // До тех пор метод — no-op (аналог `false` для void-метода),
        // доступность — has_mtex_coord2f_sgis() = false; без паник.
        if let Some(f) = self.mtex_coord2f_sgis {
            unsafe { f(tex, s, t) }
        }
    }
    fn enable(&mut self, cap: GlEnum) {
        unsafe { glEnable(cap) }
    }
    fn disable(&mut self, cap: GlEnum) {
        unsafe { glDisable(cap) }
    }
    fn tex_geni(&mut self, coord: GlEnum, pname: GlEnum, param: GlInt) {
        unsafe { glTexGeni(coord, pname, param) }
    }
    fn enable_client_state(&mut self, cap: GlEnum) {
        unsafe { glEnableClientState(cap) }
    }
    fn disable_client_state(&mut self, cap: GlEnum) {
        unsafe { glDisableClientState(cap) }
    }
    fn cull_face(&mut self, mode: GlEnum) {
        unsafe { glCullFace(mode) }
    }
    fn front_face(&mut self, mode: GlEnum) {
        unsafe { glFrontFace(mode) }
    }
    fn tex_envi(&mut self, target: GlEnum, pname: GlEnum, param: GlInt) {
        unsafe { glTexEnvi(target, pname, param) }
    }
    fn blend_func(&mut self, src: GlEnum, dst: GlEnum) {
        unsafe { glBlendFunc(src, dst) }
    }
    fn pixel_storei(&mut self, pname: GlEnum, param: GlInt) {
        unsafe { glPixelStorei(pname, param) }
    }
    fn read_pixels(&mut self, x: i32, y: i32, w: i32, h: i32, fmt: GlEnum, ty: GlEnum, pixels: &mut [u8]) {
        unsafe { glReadPixels(x, y, w, h, fmt, ty, pixels.as_mut_ptr().cast()) }
    }
    fn clear(&mut self, mask: GlEnum) {
        unsafe { glClear(mask) }
    }
    fn finish(&mut self) {
        unsafe { glFinish() }
    }
    fn tex_parameteri(&mut self, target: GlEnum, pname: GlEnum, param: GlInt) {
        unsafe { glTexParameteri(target, pname, param) }
    }
    fn tex_coord2f(&mut self, s: f32, t: f32) {
        unsafe { glTexCoord2f(s, t) }
    }
    fn vertex2f(&mut self, x: f32, y: f32) {
        unsafe { glVertex2f(x, y) }
    }
    fn begin(&mut self, mode: GlEnum) {
        unsafe { glBegin(mode) }
    }
    fn end(&mut self) {
        unsafe { glEnd() }
    }
    fn color4f(&mut self, r: f32, g: f32, b: f32, a: f32) {
        unsafe { glColor4f(r, g, b, a) }
    }
    fn is_texture(&mut self, tex: u32) -> bool {
        unsafe { glIsTexture(tex) != 0 }
    }
}

// ---- trait вне-ГЛ окружения ----

/// Записанная вне-ГЛ команда [`RecordingHost`].
#[derive(Debug, Clone, PartialEq)]
pub enum HostCommand {
    MsgDevError(String),
    Set2DMode(bool),
    DrawCubemapView([f32; 3], [f32; 3], u32),
    WriteOverviewScript,
    AllowDirectPaths(bool),
    ImageProcess(u16, u16, f32, u32),
    SaveImage(String, u16, u16, u32, u32),
    BindTexture(i32, i32),
    CenterPrint(String, f32),
    DrawCenterPrint,
    DrawString(f32, f32, String, [u8; 4]),
    CvarSetFloat(String, f32),
}

/// Внешние (не-GL) зависимости gl_backend.c; по умолчанию нейтральные
/// тела: void-методы — no-op, bool-методы — `false`, высота строки — `0`,
/// текстура — `TextureInfo::default()`. Хук `R_SpeedsMessage` по умолчанию
/// `false` — тот же C `NULL`-хук = «нет хука» (реальный default).
pub trait BackendHost {
    fn speeds_message_hook(&mut self, _out: &mut String, _size: usize) -> bool {
        false
    }
    fn msg_dev_error(&mut self, _msg: String) {}
    fn set_2d_mode(&mut self, _two_d: bool) {}
    fn draw_cubemap_view(&mut self, _vieworg: [f32; 3], _angles: [f32; 3], _size: u32) {}
    fn write_overview_script(&mut self) {}
    fn fs_allow_direct_paths(&mut self, _allow: bool) {}
    fn image_process(&mut self, _shot: &mut RgbData, _w: i32, _h: i32, _gamma: f32, _flags: u32) -> bool {
        false
    }
    fn fs_save_image(&mut self, _filename: &str, _shot: &RgbData) -> bool {
        false
    }
    fn bind_texture(&mut self, _tmu: i32, _texnum: i32) {}
    fn center_print(&mut self, _msg: &str, _time: f32) {}
    fn draw_center_print(&mut self) {}
    fn draw_string(&mut self, _x: f32, _y: f32, _text: &str, _color: [u8; 4]) {}
    fn draw_string_len_height(&mut self) -> i32 {
        0
    }
    fn cvar_set_float(&mut self, _name: &str, _value: f32) {}
    fn texture(&mut self, _index: i32) -> TextureInfo {
        TextureInfo::default()
    }
}

/// Записывающий хост: команды в лог, сохраняемые картинки — с содержимым.
#[derive(Debug, Default)]
pub struct RecordingHost {
    pub commands: Vec<HostCommand>,
    pub textures: Vec<TextureInfo>,
    pub char_height: i32,
    pub save_image_result: bool,
    /// Хук `clgame.drawFuncs.R_SpeedsMessage`: результат и что он пишет в out.
    pub speeds_hook_result: bool,
    pub speeds_hook_text: String,
    pub saved_images: Vec<(String, RgbData)>,
}
impl RecordingHost {
    /// Хост с дефолтами «успех»: save=true, char_height=8.
    pub fn new() -> Self {
        Self { char_height: 8, save_image_result: true, ..Self::default() }
    }
}
impl BackendHost for RecordingHost {
    fn speeds_message_hook(&mut self, out: &mut String, size: usize) -> bool {
        if self.speeds_hook_result {
            q_strncpy(out, &self.speeds_hook_text.clone(), size);
        }
        self.speeds_hook_result
    }
    fn msg_dev_error(&mut self, msg: String) {
        self.commands.push(HostCommand::MsgDevError(msg));
    }
    fn set_2d_mode(&mut self, two_d: bool) {
        self.commands.push(HostCommand::Set2DMode(two_d));
    }
    fn draw_cubemap_view(&mut self, vieworg: [f32; 3], angles: [f32; 3], size: u32) {
        self.commands.push(HostCommand::DrawCubemapView(vieworg, angles, size));
    }
    fn write_overview_script(&mut self) {
        self.commands.push(HostCommand::WriteOverviewScript);
    }
    fn fs_allow_direct_paths(&mut self, allow: bool) {
        self.commands.push(HostCommand::AllowDirectPaths(allow));
    }
    fn image_process(&mut self, shot: &mut RgbData, w: i32, h: i32, gamma: f32, flags: u32) -> bool {
        self.commands.push(HostCommand::ImageProcess(
            shot.width,
            shot.height,
            gamma,
            flags,
        ));
        let _ = (w, h);
        true
    }
    fn fs_save_image(&mut self, filename: &str, shot: &RgbData) -> bool {
        self.commands.push(HostCommand::SaveImage(
            filename.to_string(),
            shot.width,
            shot.height,
            shot.pix_type,
            shot.flags,
        ));
        self.saved_images.push((filename.to_string(), shot.clone()));
        self.save_image_result
    }
    fn bind_texture(&mut self, tmu: i32, texnum: i32) {
        self.commands.push(HostCommand::BindTexture(tmu, texnum));
    }
    fn center_print(&mut self, msg: &str, time: f32) {
        self.commands.push(HostCommand::CenterPrint(msg.to_string(), time));
    }
    fn draw_center_print(&mut self) {
        self.commands.push(HostCommand::DrawCenterPrint);
    }
    fn draw_string(&mut self, x: f32, y: f32, text: &str, color: [u8; 4]) {
        self.commands.push(HostCommand::DrawString(x, y, text.to_string(), color));
    }
    fn draw_string_len_height(&mut self) -> i32 {
        self.char_height
    }
    fn cvar_set_float(&mut self, name: &str, value: f32) {
        self.commands.push(HostCommand::CvarSetFloat(name.to_string(), value));
    }
    fn texture(&mut self, index: i32) -> TextureInfo {
        self.textures.get(index as usize).cloned().unwrap_or_default()
    }
}

// ---- Backend: state + реальные переходы gl_backend.c ----

/// Backend-состояние: `glState`+`glConfig`+`r_stats`+cvar-скаляры
/// (`r_speeds`, `vid_gamma`, `gl_overview`, ...) глобалок оригинала.
pub struct Backend<G: GlBackend, H: BackendHost> {
    pub gl: G,
    pub host: H,
    pub state: GlState,
    pub config: GlConfig,
    pub stats: RefSpeeds,
    /// C: `r_speeds_msg[MAX_SYSPATH]`.
    pub speeds_msg: String,
    // cvar-скаляры (dedup: в C — convar_t*).
    pub r_speeds: i32,
    pub vid_gamma: f32,
    pub gl_compensate_gamma_screenshots: bool,
    pub gl_overview: i32,
    pub gl_showtextures: i32,
    // RI/cl-окружение (dedup).
    pub draw_world: bool,
    pub ref_params: i32,
    pub worldmodel_present: bool,
    pub vieworg: [f32; 3],
    /// C: `r_viewleaf - cl.worldmodel->leafs`.
    pub view_leaf_index: i64,
    pub num_solid_entities: i32,
    pub num_trans_entities: i32,
    pub num_child_entities: i32,
    pub num_static_entities: i32,
    /// C: `host.write_to_clipboard`.
    pub write_to_clipboard: bool,
    /// C: `static qboolean showHelp` в `R_ShowTextures`.
    pub show_help: bool,
}
impl<G: GlBackend, H: BackendHost> Backend<G, H> {
    pub fn new(gl: G, host: H) -> Self {
        Self {
            gl,
            host,
            state: GlState::default(),
            config: GlConfig::default(),
            stats: RefSpeeds::default(),
            speeds_msg: String::new(),
            r_speeds: 0,
            vid_gamma: 1.0,
            gl_compensate_gamma_screenshots: true,
            gl_overview: 0,
            gl_showtextures: 0,
            draw_world: false,
            ref_params: 0,
            worldmodel_present: false,
            vieworg: [0.0; 3],
            view_leaf_index: 0,
            num_solid_entities: 0,
            num_trans_entities: 0,
            num_child_entities: 0,
            num_static_entities: 0,
            write_to_clipboard: false,
            show_help: true,
        }
    }

    /// C: `r_numEntities` (макрос-сумма tr.*).
    pub fn num_entities(&self) -> i32 {
        self.num_solid_entities
            + self.num_trans_entities
            + self.num_child_entities
            + self.num_static_entities
    }
    /// C: `r_numStatics` = `r_stats.c_client_ents`.
    pub fn num_statics(&self) -> i32 {
        self.stats.c_client_ents as i32
    }

    fn active_idx(&self) -> usize {
        // В C activeTMU валиден по конструкции (GL_SelectTexture);
        // clamp — страховка вместо UB при мусорном состоянии.
        self.state.active_tmu.clamp(0, MAX_TEXTURE_UNITS as i32 - 1) as usize
    }
    fn min_tmu_idx(&self) -> usize {
        let tmu = self.config.max_texture_coords.min(self.state.active_tmu);
        tmu.clamp(0, MAX_TEXTURE_UNITS as i32 - 1) as usize
    }

    /// `R_Set2DMode` (внешний) + трекинг `glState.in2DMode`.
    pub fn set_2d_mode(&mut self, two_d: bool) {
        self.state.in_2d_mode = two_d;
        self.host.set_2d_mode(two_d);
    }

    fn set_speeds_msg(&mut self, text: &str) {
        q_strncpy(&mut self.speeds_msg, text, MAX_SYSPATH);
    }

    /// C: `R_SpeedsMessage` — порядок: хук игры → `r_speeds<=0` → null/size.
    pub fn speeds_message(&mut self, out: Option<&mut String>, size: usize) -> bool {
        // Хук пишется во временный буфер (C пишет прямо в out; при
        // r_speeds<=0 хук всё равно вызывался первым — сохраняем порядок).
        let mut hook_buf = String::new();
        if self.host.speeds_message_hook(&mut hook_buf, size) {
            if let Some(out) = out {
                *out = hook_buf;
            }
            return true;
        }
        if self.r_speeds <= 0 {
            return false;
        }
        let Some(out) = out else { return false };
        if size == 0 {
            return false;
        }
        q_strncpy(out, &self.speeds_msg.clone(), size);
        true
    }

    /// C: `GL_BackendStartFrame`.
    pub fn backend_start_frame(&mut self) {
        self.speeds_msg.clear();
        if !self.draw_world {
            self.set_2d_mode(false);
        }
    }

    /// C: `GL_BackendEndFrame` — формат `[1..6]` байт-в-байт (`%3i`),
    /// сброс `r_stats` в конце (только если не было раннего return).
    pub fn backend_end_frame(&mut self) {
        if !self.draw_world {
            self.set_2d_mode(true);
        }
        if self.r_speeds <= 0 || !self.draw_world {
            return;
        }
        let s = &self.stats;
        let text = match self.r_speeds {
            1 => format!(
                "{:3} wpoly, {:3} bpoly\n{:3} epoly, {:3} spoly",
                s.c_world_polys, s.c_brush_polys, s.c_studio_polys, s.c_sprite_polys
            ),
            2 => format!(
                "visible leafs:\n{:3} leafs\ncurrent leaf {:3}",
                s.c_world_leafs, self.view_leaf_index
            ),
            3 => format!(
                "{:3} studio models drawn\n{:3} sprites drawn",
                s.c_studio_models_drawn, s.c_sprite_models_drawn
            ),
            4 => format!(
                "{:3} static entities\n{:3} normal entities",
                self.num_statics(),
                self.num_entities() - self.num_statics()
            ),
            5 => format!(
                "{:3} tempents\n{:3} viewbeams\n{:3} particles",
                s.c_active_tents_count, s.c_view_beams_count, s.c_particle_count
            ),
            6 => format!("{:3} mirrors\n", s.c_mirror_passes),
            _ => String::new(),
        };
        if self.r_speeds >= 1 && self.r_speeds <= 6 {
            self.set_speeds_msg(&text);
        }
        self.stats = RefSpeeds::default();
    }

    /// C: `GL_LoadMatrix` (+ `Matrix4x4_ToArrayFloatGL`).
    pub fn load_matrix(&mut self, source: &CMatrix4x4) {
        let mut dest = [0f32; 16];
        matrix4x4_to_array_float_gl(source, &mut dest);
        self.gl.load_matrixf(&dest);
    }

    /// C: `GL_LoadTexMatrix`.
    pub fn load_tex_matrix(&mut self, m: &CMatrix4x4) {
        self.gl.matrix_mode(GL_TEXTURE);
        self.load_matrix(m);
        let idx = self.active_idx();
        self.state.tex_identity_matrix[idx] = false;
    }

    /// C: `GL_LoadTexMatrixExt`.
    pub fn load_tex_matrix_ext(&mut self, glmatrix: &[f32; 16]) {
        self.gl.matrix_mode(GL_TEXTURE);
        self.gl.load_matrixf(glmatrix);
        let idx = self.active_idx();
        self.state.tex_identity_matrix[idx] = false;
    }

    /// C: `GL_LoadIdentityTexMatrix` — кэш: повторный вызов no-op.
    pub fn load_identity_tex_matrix(&mut self) {
        let idx = self.active_idx();
        if self.state.tex_identity_matrix[idx] {
            return;
        }
        self.gl.matrix_mode(GL_TEXTURE);
        self.gl.load_identity();
        let idx = self.active_idx();
        self.state.tex_identity_matrix[idx] = true;
    }

    /// C: `GL_MaxTextureUnits` — кэш по сентинлу -1.
    pub fn max_texture_units(&mut self) -> i32 {
        if self.config.max_texture_units_cached == -1 {
            self.config.max_texture_units_cached = if self.config.support_glsl100 {
                self.config
                    .max_texture_coords
                    .max(self.config.max_teximage_units)
                    .min(MAX_TEXTURE_UNITS as i32)
            } else {
                self.config.max_texture_units
            };
        }
        self.config.max_texture_units_cached
    }

    /// C: `GL_SelectTexture`. Ошибки — `MsgDev(D_ERROR)` в хост.
    pub fn select_texture(&mut self, tmu: i32) {
        if !self.config.support_multitexture {
            return;
        }
        if tmu < 0 {
            return;
        }
        if tmu >= self.max_texture_units() {
            self.host
                .msg_dev_error(format!("GL_SelectTexture: bad tmu state {tmu}\n"));
            return;
        }
        if self.state.active_tmu == tmu {
            return;
        }
        self.state.active_tmu = tmu;
        if self.config.has_active_texture_arb {
            self.gl.active_texture_arb((tmu as GlEnum) + GL_TEXTURE0_ARB);
            if tmu < self.config.max_texture_coords {
                self.gl
                    .client_active_texture_arb((tmu as GlEnum) + GL_TEXTURE0_ARB);
            }
        } else if self.config.has_select_texture_sgis {
            self.gl.select_texture_sgis((tmu as GlEnum) + GL_TEXTURE0_SGIS);
        }
    }

    /// C: `GL_DisableAllTexGens` — S,T,R,Q в этом порядке.
    pub fn disable_all_tex_gens(&mut self) {
        self.tex_gen(GL_S, GL_NONE);
        self.tex_gen(GL_T, GL_NONE);
        self.tex_gen(GL_R, GL_NONE);
        self.tex_gen(GL_Q, GL_NONE);
    }

    /// C: `GL_CleanUpTextureUnits(int last)` — спуск от activeTMU до last.
    pub fn clean_up_texture_units(&mut self, last: i32) {
        let mut i = self.state.active_tmu;
        while i > last - 1 {
            let idx = i.clamp(0, MAX_TEXTURE_UNITS as i32 - 1) as usize;
            if self.state.current_texture_targets[idx] != GL_NONE {
                let target = self.state.current_texture_targets[idx];
                self.gl.disable(target);
                self.state.current_texture_targets[idx] = GL_NONE;
                self.state.current_textures[idx] = -1;
            }
            self.set_tex_coord_array_mode(GL_NONE);
            self.load_identity_tex_matrix();
            self.disable_all_tex_gens();
            self.select_texture(i - 1);
            i -= 1;
        }
    }

    /// C: `GL_MultiTexCoord2f`.
    pub fn multi_tex_coord2f(&mut self, texture: GlEnum, s: f32, t: f32) {
        if self.config.has_multi_tex_coord2f {
            self.gl.multi_tex_coord2f(texture + GL_TEXTURE0_ARB, s, t);
        } else if self.config.has_mtex_coord2f_sgis {
            self.gl.mtex_coord2f_sgis(texture + GL_TEXTURE0_SGIS, s, t);
        }
    }

    /// C: `GL_TextureTarget`.
    pub fn texture_target(&mut self, target: GlEnum) {
        if self.state.active_tmu < 0 || self.state.active_tmu >= self.max_texture_units() {
            self.host.msg_dev_error(format!(
                "GL_TextureTarget: bad tmu state {}\n",
                self.state.active_tmu
            ));
            return;
        }
        let idx = self.active_idx();
        if self.state.current_texture_targets[idx] != target {
            if self.state.current_texture_targets[idx] != GL_NONE {
                let old = self.state.current_texture_targets[idx];
                self.gl.disable(old);
            }
            self.state.current_texture_targets[idx] = target;
            if target != GL_NONE {
                let cur = self.state.current_texture_targets[idx];
                self.gl.enable(cur);
            }
        }
    }

    /// C: `GL_TexGen`.
    pub fn tex_gen(&mut self, coord: GlEnum, mode: GlEnum) {
        let idx = self.min_tmu_idx();
        let (bit, gen) = match coord {
            GL_S => (1, GL_TEXTURE_GEN_S),
            GL_T => (2, GL_TEXTURE_GEN_T),
            GL_R => (4, GL_TEXTURE_GEN_R),
            GL_Q => (8, GL_TEXTURE_GEN_Q),
            _ => return,
        };
        if mode != GL_NONE {
            if self.state.gen_st_enabled[idx] & bit == 0 {
                self.gl.enable(gen);
                self.state.gen_st_enabled[idx] |= bit;
            }
            self.gl.tex_geni(coord, GL_TEXTURE_GEN_MODE, mode as GlInt);
        } else if self.state.gen_st_enabled[idx] & bit != 0 {
            self.gl.disable(gen);
            self.state.gen_st_enabled[idx] &= !bit;
        }
    }

    /// C: `GL_SetTexCoordArrayMode` — биты 0/1/2 как в оригинале.
    pub fn set_tex_coord_array_mode(&mut self, mode: GlEnum) {
        let idx = self.min_tmu_idx();
        let cmode = self.state.tex_coord_array_mode[idx];
        let bit = if mode == GL_TEXTURE_COORD_ARRAY {
            1
        } else if mode == GL_TEXTURE_CUBE_MAP_ARB {
            2
        } else {
            0
        };
        if cmode != bit {
            if cmode == 1 {
                self.gl.disable_client_state(GL_TEXTURE_COORD_ARRAY);
            } else if cmode == 2 {
                self.gl.disable(GL_TEXTURE_CUBE_MAP_ARB);
            }
            if bit == 1 {
                self.gl.enable_client_state(GL_TEXTURE_COORD_ARRAY);
            } else if bit == 2 {
                self.gl.enable(GL_TEXTURE_CUBE_MAP_ARB);
            }
            self.state.tex_coord_array_mode[idx] = bit;
        }
    }

    /// C: `GL_Cull`.
    pub fn cull(&mut self, cull: GlEnum) {
        if cull == GL_NONE {
            self.gl.disable(GL_CULL_FACE);
            self.state.face_cull = 0;
            return;
        }
        self.gl.enable(GL_CULL_FACE);
        self.gl.cull_face(cull);
        self.state.face_cull = cull as i32;
    }

    /// C: `GL_FrontFace` — хранится сам `front`, в GL уходит CW/CCW.
    pub fn front_face(&mut self, front: GlEnum) {
        self.gl.front_face(if front != GL_NONE { GL_CW } else { GL_CCW });
        self.state.front_face = front as i32;
    }

    /// C: `GL_SetRenderMode(int)` — включая `default:` ветку Normal
    /// и compile-time workaround, смоделированный флагом конфига.
    pub fn set_render_mode(&mut self, mode: i32) {
        self.gl.tex_envi(GL_TEXTURE_ENV, GL_TEXTURE_ENV_MODE, GL_MODULATE as GlInt);
        match mode {
            K_RENDER_TRANS_COLOR | K_RENDER_TRANS_TEXTURE => {
                self.gl.enable(GL_BLEND);
                self.gl.disable(GL_ALPHA_TEST);
                self.gl.blend_func(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
            }
            K_RENDER_TRANS_ALPHA => {
                self.gl.disable(GL_BLEND);
                self.gl.enable(GL_ALPHA_TEST);
            }
            K_RENDER_GLOW | K_RENDER_TRANS_ADD => {
                self.gl.enable(GL_BLEND);
                self.gl.disable(GL_ALPHA_TEST);
                if self.config.blend_es_workaround {
                    self.gl.blend_func(GL_ONE, GL_ONE);
                } else {
                    self.gl.blend_func(GL_SRC_ALPHA, GL_ONE);
                }
            }
            _ => {
                self.gl.disable(GL_BLEND);
                self.gl.disable(GL_ALPHA_TEST);
            }
        }
    }

    /// C: `VID_ImageAdjustGamma` — RGB-тройки, `width*height` пикселей.
    pub fn image_adjust_gamma(&mut self, input: &mut [u8], width: u32, height: u32) {
        if !self.gl_compensate_gamma_screenshots {
            return;
        }
        let table = gamma_table(self.vid_gamma);
        let count = width as usize * height as usize;
        for px in input.chunks_exact_mut(3).take(count) {
            px[0] = table[px[0] as usize];
            px[1] = table[px[1] as usize];
            px[2] = table[px[2] as usize];
        }
    }

    /// C: `VID_ScreenShot` — захват кадра, ветки по `shot_type`,
    /// `Image_Process`/`FS_SaveImage` — хост; сбросы как в оригинале.
    pub fn screen_shot(&mut self, filename: &str, shot_type: i32) -> bool {
        let width0 = ((self.state.width + 3) & !3).max(0) as u32;
        let height0 = ((self.state.height + 3) & !3).max(0) as u32;
        let flags0 = IMAGE_HAS_COLOR | IMAGE_HAS_ALPHA;
        let mut shot = RgbData::new(width0 as u16, height0 as u16, PF_RGBA_32, flags0);

        self.gl.pixel_storei(GL_PACK_ALIGNMENT, 1);
        self.gl.read_pixels(
            0,
            0,
            width0 as i32,
            height0 as i32,
            GL_RGBA,
            GL_UNSIGNED_BYTE,
            &mut shot.buffer,
        );

        let mut flags = IMAGE_FLIP_Y;
        let mut width: i32 = 0;
        let mut height: i32 = 0;
        match shot_type {
            VID_SCREENSHOT => {
                if self.gl_overview == 0 {
                    self.image_adjust_gamma(&mut shot.buffer, width0, height0);
                }
            }
            VID_SNAPSHOT => {
                if self.gl_overview == 0 {
                    self.image_adjust_gamma(&mut shot.buffer, width0, height0);
                }
                self.host.fs_allow_direct_paths(true);
            }
            VID_LEVELSHOT => {
                flags |= IMAGE_RESAMPLE;
                height = 480;
                width = if self.state.wide_screen { 800 } else { 640 };
            }
            VID_MINISHOT => {
                flags |= IMAGE_RESAMPLE;
                height = 200;
                width = 320;
            }
            VID_MAPSHOT => {
                self.host.write_overview_script();
                flags |= IMAGE_RESAMPLE | IMAGE_QUANTIZE;
                height = 768;
                width = 1024;
            }
            _ => {}
        }

        let _ = self.host.image_process(&mut shot, width, height, 0.0, flags);
        let result = self.host.fs_save_image(filename, &shot);
        self.write_to_clipboard = false;
        self.host.fs_allow_direct_paths(false);
        result
    }

    /// C: `VID_CubemapShot` — 6 граней, pow2-проверка, `RP_ENVVIEW`,
    /// `.tga`-расширение на выходе.
    pub fn cubemap_shot(&mut self, base: &str, size: u32, vieworg: Option<&[f32; 3]>, skyshot: bool) -> bool {
        if !self.draw_world || !self.worldmodel_present {
            return false;
        }
        let mut i: u32 = 1;
        while i < size {
            match i.checked_shl(1) {
                Some(v) => i = v,
                None => break,
            }
        }
        if i != size {
            return false;
        }
        if size as i32 > self.state.width || size as i32 > self.state.height {
            return false;
        }

        self.ref_params |= RP_ENVVIEW;
        let vieworg = vieworg.copied().unwrap_or(self.vieworg);
        let side_len = size as usize * size as usize * 3;
        let mut buffer = vec![0u8; side_len * 6];

        for face in 0..6 {
            self.set_2d_mode(false);
            let info = if skyshot { R_SKY_BOX_INFO[face] } else { R_ENV_MAP_INFO[face] };
            self.host.draw_cubemap_view(vieworg, info.angles, size);

            let mut temp = vec![0u8; side_len];
            self.gl.read_pixels(0, 0, size as i32, size as i32, GL_RGB, GL_UNSIGNED_BYTE, &mut temp);
            let mut side = RgbData {
                flags: IMAGE_HAS_COLOR,
                width: size as u16,
                height: size as u16,
                pix_type: PF_RGB_24,
                size: side_len,
                buffer: temp,
                ..RgbData::default()
            };
            if info.flags != 0 {
                let _ = self.host.image_process(&mut side, 0, 0, 0.0, info.flags);
            }
            let n = side_len.min(side.buffer.len());
            buffer[face * side_len..face * side_len + n].copy_from_slice(&side.buffer[..n]);
        }

        self.ref_params &= !RP_ENVVIEW;
        let shot = RgbData {
            flags: IMAGE_HAS_COLOR | if skyshot { IMAGE_SKYBOX } else { IMAGE_CUBEMAP },
            width: size as u16,
            height: size as u16,
            pix_type: PF_RGB_24,
            size: side_len * 6,
            buffer,
            ..RgbData::default()
        };

        let mut basename = base.chars().take(MAX_STRING).collect::<String>();
        basename = fs_strip_extension(&basename);
        basename = fs_default_extension(&basename, ".tga");
        self.host.fs_save_image(&basename, &shot)
    }

    /// C: `R_ShowTextures` — paging (`goto rebuild_page`, не более 2 попыток),
    /// quad-вывод текстур страницы и подписи с обрезкой >18 → `..`.
    pub fn show_textures(&mut self) {
        if self.gl_showtextures == 0 {
            return;
        }
        if self.show_help {
            self.host.center_print("use '<-' and '->' keys to view all the textures", 0.25);
            self.show_help = false;
        }
        self.gl.clear(GL_COLOR_BUFFER_BIT);
        self.gl.finish();

        const BASE_W: i32 = 8;
        const BASE_H: i32 = 6;
        let total = BASE_W * BASE_H;
        let mut num_tries = 0;

        loop {
            let start = total * (self.gl_showtextures - 1);
            let end = (total * self.gl_showtextures).min(MAX_TEXTURES);
            let w = self.state.width as f32 / BASE_W as f32;
            let h = self.state.height as f32 / BASE_H as f32;
            let char_height = self.host.draw_string_len_height();

            // поиск начала страницы (C: for(i=j=0; ...; i++)).
            let mut i: i32 = 0;
            let mut j: i32 = 0;
            while i < MAX_TEXTURES {
                let image = self.host.texture(i);
                if j == start {
                    break;
                }
                if self.gl.is_texture(image.texnum) {
                    j += 1;
                }
                i += 1;
            }

            if i == MAX_TEXTURES && self.gl_showtextures != 1 {
                let page = (self.gl_showtextures - 1).max(1);
                self.gl_showtextures = page;
                self.host.cvar_set_float("r_showtextures", page as f32);
                num_tries += 1;
                if num_tries < 2 {
                    continue; // goto rebuild_page
                }
            }

            let color: [u8; 4] = [192, 192, 192, 255];
            let mut k: i32 = 0;
            while i < MAX_TEXTURES {
                if j == end {
                    break;
                }
                let image = self.host.texture(i);
                if !self.gl.is_texture(image.texnum) {
                    i += 1;
                    continue;
                }
                let x = (k % BASE_W) as f32 * w;
                let y = (k / BASE_W) as f32 * h;

                self.gl.color4f(1.0, 1.0, 1.0, 1.0);
                self.host.bind_texture(XASH_TEXTURE0, i);
                if image.flags & TF_DEPTHMAP != 0 && image.flags & TF_NOCOMPARE == 0 {
                    self.gl.tex_parameteri(image.target, GL_TEXTURE_COMPARE_MODE_ARB, GL_NONE as GlInt);
                }

                let rect = image.flags & TF_TEXTURE_RECTANGLE != 0;
                let (tw, th) = if rect {
                    (image.width as f32, image.height as f32)
                } else {
                    (1.0f32, 1.0f32)
                };
                self.gl.begin(GL_QUADS);
                self.gl.tex_coord2f(0.0, 0.0);
                self.gl.vertex2f(x, y);
                self.gl.tex_coord2f(tw, 0.0);
                self.gl.vertex2f(x + w, y);
                self.gl.tex_coord2f(tw, th);
                self.gl.vertex2f(x + w, y + h);
                self.gl.tex_coord2f(0.0, th);
                self.gl.vertex2f(x, y + h);
                self.gl.end();

                if image.flags & TF_DEPTHMAP != 0 && image.flags & TF_NOCOMPARE == 0 {
                    self.gl.tex_parameteri(
                        image.target,
                        GL_TEXTURE_COMPARE_MODE_ARB,
                        GL_COMPARE_R_TO_TEXTURE_ARB as GlInt,
                    );
                }

                let mut shortname = fs_file_base(&image.name);
                if shortname.len() > 18 {
                    let mut b = shortname.into_bytes();
                    b[16] = b'.';
                    b[17] = b'.';
                    b.truncate(18);
                    shortname = String::from_utf8_lossy(&b).into_owned();
                }
                self.host.draw_string(x + 1.0, y + h - char_height as f32, &shortname, color);
                j += 1;
                k += 1;
                i += 1;
            }
            break;
        }

        self.host.draw_center_print();
        self.gl.finish();
    }
}

impl<G: GlBackend + Default, H: BackendHost + Default> Default for Backend<G, H> {
    fn default() -> Self {
        Self::new(G::default(), H::default())
    }
}

/// Удобный алиас записывающего бэкенда для тестов/интегратора.
pub type RecordingBackend = Backend<RecordingGl, RecordingHost>;

#[cfg(test)]
mod tests {
    use super::*;

    fn backend() -> RecordingBackend {
        let mut b = Backend::new(RecordingGl::default(), RecordingHost::new());
        b.config.support_multitexture = true;
        b.config.has_active_texture_arb = true;
        b.config.has_multi_tex_coord2f = true;
        b.config.max_texture_units = 4;
        b.config.max_texture_coords = 4;
        b.config.max_teximage_units = 4;
        b
    }

    #[test]
    fn max_texture_units_cache_glsl_and_plain() {
        let mut b = backend();
        b.config.support_glsl100 = true;
        b.config.max_texture_coords = 8;
        b.config.max_teximage_units = 5;
        assert_eq!(b.max_texture_units(), 8);
        b.config.max_texture_coords = 99; // кэш уже посчитан
        assert_eq!(b.max_texture_units(), 8);

        let mut b2 = backend();
        assert_eq!(b2.max_texture_units(), 4);
    }

    #[test]
    fn select_texture_guards_and_commands() {
        let mut b = backend();
        b.select_texture(-1);
        assert_eq!(b.state.active_tmu, 0);
        b.select_texture(4); // >= max(4) -> D_ERROR
        assert!(b.host.commands.iter().any(|c| matches!(c, HostCommand::MsgDevError(m) if m.contains("bad tmu"))));
        b.select_texture(2);
        assert_eq!(b.state.active_tmu, 2);
        assert!(b.gl.has(&GlCommand::ActiveTextureARB(2 + GL_TEXTURE0_ARB)));
        assert!(b.gl.has(&GlCommand::ClientActiveTextureARB(2 + GL_TEXTURE0_ARB)));
        let n = b.gl.commands.len();
        b.select_texture(2); // тот же -> no-op
        assert_eq!(b.gl.commands.len(), n);
        b.config.support_multitexture = false;
        b.select_texture(1);
        assert_eq!(b.state.active_tmu, 2);
    }

    #[test]
    fn select_texture_sgis_fallback() {
        let mut b = backend();
        b.config.has_active_texture_arb = false;
        b.config.has_select_texture_sgis = true;
        b.select_texture(1);
        assert!(b.gl.has(&GlCommand::SelectTextureSGIS(1 + GL_TEXTURE0_SGIS)));
    }

    #[test]
    fn tex_matrix_identity_cache_and_transpose() {
        let mut b = backend();
        b.load_identity_tex_matrix();
        b.load_identity_tex_matrix(); // второй — no-op
        assert_eq!(b.gl.count(|c| matches!(c, GlCommand::LoadIdentity)), 1);
        assert!(b.state.tex_identity_matrix[0]);

        let mut m = [[0f32; 4]; 4];
        m[1][0] = 7.0;
        m[0][1] = 9.0;
        b.load_tex_matrix(&m);
        assert!(b.gl.has(&GlCommand::MatrixMode(GL_TEXTURE)));
        assert!(b.gl.commands.iter().any(|c| matches!(c, GlCommand::LoadMatrixf(a) if a[1] == 7.0 && a[4] == 9.0)));
        assert!(!b.state.tex_identity_matrix[0]);
    }

    #[test]
    fn texture_target_transitions() {
        let mut b = backend();
        b.texture_target(0x0DE1);
        assert_eq!(b.state.current_texture_targets[0], 0x0DE1);
        assert!(b.gl.has(&GlCommand::Enable(0x0DE1)));
        b.texture_target(0x0DE1); // тот же — no-op
        assert_eq!(b.gl.count(|c| matches!(c, GlCommand::Enable(_))), 1);
        b.texture_target(GL_NONE);
        assert!(b.gl.has(&GlCommand::Disable(0x0DE1)));
        assert_eq!(b.state.current_texture_targets[0], GL_NONE);
    }

    #[test]
    fn tex_gen_bits_and_disable_all() {
        let mut b = backend();
        b.tex_gen(GL_S, 0x2600);
        assert_eq!(b.state.gen_st_enabled[0], 1);
        assert!(b.gl.has(&GlCommand::Enable(GL_TEXTURE_GEN_S)));
        assert!(b.gl.has(&GlCommand::TexGeni(GL_S, GL_TEXTURE_GEN_MODE, 0x2600)));
        b.tex_gen(GL_S, 0x2601); // бит уже стоит — только TexGeni
        assert_eq!(b.gl.count(|c| matches!(c, GlCommand::Enable(GL_TEXTURE_GEN_S))), 1);
        b.tex_gen(0x9999, 1); // неизвестная coord — no-op
        b.disable_all_tex_gens();
        assert_eq!(b.state.gen_st_enabled[0] & 1, 0);
        assert!(b.gl.has(&GlCommand::Disable(GL_TEXTURE_GEN_S)));
    }

    #[test]
    fn tex_coord_array_mode_switching() {
        let mut b = backend();
        b.set_tex_coord_array_mode(GL_TEXTURE_COORD_ARRAY);
        assert_eq!(b.state.tex_coord_array_mode[0], 1);
        assert!(b.gl.has(&GlCommand::EnableClientState(GL_TEXTURE_COORD_ARRAY)));
        b.set_tex_coord_array_mode(GL_TEXTURE_CUBE_MAP_ARB);
        assert!(b.gl.has(&GlCommand::DisableClientState(GL_TEXTURE_COORD_ARRAY)));
        assert!(b.gl.has(&GlCommand::Enable(GL_TEXTURE_CUBE_MAP_ARB)));
        b.set_tex_coord_array_mode(GL_TEXTURE_CUBE_MAP_ARB); // no-op
        b.set_tex_coord_array_mode(GL_NONE);
        assert_eq!(b.state.tex_coord_array_mode[0], 0);
        assert!(b.gl.has(&GlCommand::Disable(GL_TEXTURE_CUBE_MAP_ARB)));
    }

    #[test]
    fn cleanup_texture_units_descends() {
        // C: for (i = activeTMU; i > (last - 1); i--) ... GL_SelectTexture(i - 1)
        // (render_api.h: "pass 0 for clear all the texture units"). При last=1
        // цикл идёт по i=2 и i=1: юниты 2 и 1 чистятся, активным остаётся 0;
        // юнит 0 не трогается (0 > 0 — false).
        let mut b = backend();
        b.state.active_tmu = 2;
        b.state.current_texture_targets[0] = 0x0DE2;
        b.state.current_texture_targets[2] = 0x0DE1;
        b.state.current_texture_targets[1] = 0x0DE1;
        b.state.current_textures[0] = 77;
        b.state.current_textures[1] = 55;
        b.state.current_textures[2] = 66;
        b.clean_up_texture_units(1);
        assert_eq!(b.state.active_tmu, 0);
        assert_eq!(b.state.current_texture_targets[2], GL_NONE);
        assert_eq!(b.state.current_textures[2], -1);
        assert_eq!(b.state.current_texture_targets[1], GL_NONE);
        assert_eq!(b.state.current_textures[1], -1);
        assert_eq!(b.state.current_texture_targets[0], 0x0DE2); // ниже last не трогаем
        assert_eq!(b.state.current_textures[0], 77);
        assert_eq!(b.gl.count(|c| matches!(c, GlCommand::Disable(0x0DE1))), 2);
    }

    #[test]
    fn cull_and_front_face() {
        let mut b = backend();
        b.cull(GL_NONE);
        assert_eq!(b.state.face_cull, 0);
        assert!(b.gl.has(&GlCommand::Disable(GL_CULL_FACE)));
        b.cull(GL_CW);
        assert_eq!(b.state.face_cull, GL_CW as i32);
        assert!(b.gl.has(&GlCommand::CullFace(GL_CW)));
        b.front_face(1);
        assert!(b.gl.has(&GlCommand::FrontFace(GL_CW)));
        assert_eq!(b.state.front_face, 1);
        b.front_face(0);
        assert!(b.gl.has(&GlCommand::FrontFace(GL_CCW)));
    }

    #[test]
    fn render_mode_matrix() {
        let mut b = backend();
        b.set_render_mode(K_RENDER_NORMAL);
        assert!(b.gl.has(&GlCommand::TexEnvi(GL_TEXTURE_ENV, GL_TEXTURE_ENV_MODE, GL_MODULATE as i32)));
        assert!(b.gl.has(&GlCommand::Disable(GL_BLEND)));
        b.set_render_mode(K_RENDER_TRANS_TEXTURE);
        assert!(b.gl.has(&GlCommand::BlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA)));
        b.set_render_mode(K_RENDER_TRANS_ALPHA);
        assert!(b.gl.has(&GlCommand::Enable(GL_ALPHA_TEST)));
        b.set_render_mode(K_RENDER_TRANS_ADD);
        assert!(b.gl.has(&GlCommand::BlendFunc(GL_SRC_ALPHA, GL_ONE)));
        b.set_render_mode(K_RENDER_WORLD_GLOW); // default-ветка как Normal
        assert!(b.gl.has(&GlCommand::Disable(GL_ALPHA_TEST)));
        b.config.blend_es_workaround = true;
        b.set_render_mode(K_RENDER_GLOW);
        assert!(b.gl.has(&GlCommand::BlendFunc(GL_ONE, GL_ONE)));
    }

    #[test]
    fn speeds_messages_and_reset() {
        let mut b = backend();
        b.draw_world = true;
        b.r_speeds = 1;
        b.stats.c_world_polys = 5;
        b.stats.c_brush_polys = 6;
        b.stats.c_studio_polys = 7;
        b.stats.c_sprite_polys = 8;
        b.backend_end_frame();
        assert_eq!(b.speeds_msg, "  5 wpoly,   6 bpoly\n  7 epoly,   8 spoly");
        assert_eq!(b.stats, RefSpeeds::default());

        let mut out = String::new();
        assert!(b.speeds_message(Some(&mut out), 4096));
        assert!(out.contains("wpoly"));

        b.r_speeds = 6;
        b.stats.c_mirror_passes = 2;
        b.backend_end_frame();
        assert_eq!(b.speeds_msg, "  2 mirrors\n");

        // r_speeds вне 1..6: memset всё равно happens, текст прежний пуст после start
        b.backend_start_frame();
        b.r_speeds = 9;
        b.stats.c_world_polys = 1;
        b.backend_end_frame();
        assert_eq!(b.speeds_msg, "");
        assert_eq!(b.stats.c_world_polys, 0);

        // draw_world=false: только 2D, stats не сбрасываются
        b.draw_world = false;
        b.r_speeds = 1;
        b.stats.c_world_polys = 3;
        b.backend_end_frame();
        assert_eq!(b.stats.c_world_polys, 3);
        assert!(b.host.commands.contains(&HostCommand::Set2DMode(true)));
    }

    #[test]
    fn speeds_message_order_and_hook() {
        let mut b = backend();
        b.r_speeds = 0;
        assert!(!b.speeds_message(Some(&mut String::new()), 4096));
        b.r_speeds = 1;
        assert!(!b.speeds_message(None, 4096));
        assert!(!b.speeds_message(Some(&mut String::new()), 0));
        b.host.speeds_hook_result = true;
        b.host.speeds_hook_text = "from game".into();
        b.r_speeds = 0; // хук раньше проверки r_speeds
        let mut out = String::new();
        assert!(b.speeds_message(Some(&mut out), 4096));
        assert_eq!(out, "from game");
    }

    #[test]
    fn gamma_table_identity_and_apply() {
        let t = gamma_table(1.0);
        assert_eq!(t[0], 0);
        assert_eq!(t[255], 255);
        let mut b = backend();
        b.gl_compensate_gamma_screenshots = false;
        let mut px = vec![10u8, 20, 30, 40];
        b.image_adjust_gamma(&mut px, 1, 1);
        assert_eq!(px, vec![10, 20, 30, 40]); // флаг выкл
        b.gl_compensate_gamma_screenshots = true;
        b.vid_gamma = 99.0; // bound -> 2.3, g=1/2.3: монотонно, белый остаётся
        b.image_adjust_gamma(&mut px, 1, 1);
        assert!(px[0] <= 254);
        assert_eq!(px[3], 40); // 4-й байт — не пиксель (stride 3, count=1)
    }

    #[test]
    fn screenshot_dims_per_type() {
        let mut b = backend();
        b.state.width = 102;
        b.state.height = 77;
        assert!(b.screen_shot("a.tga", VID_SCREENSHOT));
        let (name, shot) = &b.host.saved_images[0];
        assert_eq!(name, "a.tga");
        assert_eq!((shot.width, shot.height), (104, 80)); // (x+3)&~3
        assert_eq!(shot.size, 104 * 80 * 4);
        assert_eq!(shot.pix_type, PF_RGBA_32);
        assert!(b.gl.has(&GlCommand::PixelStorei(GL_PACK_ALIGNMENT, 1)));
        assert!(b.gl.has(&GlCommand::ReadPixels(0, 0, 104, 80, GL_RGBA, GL_UNSIGNED_BYTE, 104 * 80 * 4)));

        assert!(b.screen_shot("lvl.tga", VID_LEVELSHOT));
        let shot = &b.host.saved_images[1].1;
        // C: IMAGE_RESAMPLE — только аргумент-операция для Image_Process
        // (local `flags` в VID_ScreenShot); imagelib-img_utils.c Image_Process
        // ресайз/flip делает, но в r_shot->flags RESAMPLE/FLIP_Y не пишет:
        // финальные flags шота остаются IMAGE_HAS_COLOR|IMAGE_HAS_ALPHA.
        assert_eq!(shot.flags, IMAGE_HAS_COLOR | IMAGE_HAS_ALPHA);
        assert!(b.host.commands.contains(&HostCommand::ImageProcess(104, 80, 0.0, IMAGE_FLIP_Y | IMAGE_RESAMPLE)));

        assert!(b.screen_shot("mini.tga", VID_MINISHOT));
        assert!(b.screen_shot("map.tga", VID_MAPSHOT));
        assert!(b.host.commands.contains(&HostCommand::WriteOverviewScript));
        assert!(b.screen_shot("snap.tga", VID_SNAPSHOT));
        assert!(b.host.commands.contains(&HostCommand::AllowDirectPaths(true)));
        assert!(b.host.commands.contains(&HostCommand::AllowDirectPaths(false)));
    }

    #[test]
    fn cubemap_guards_and_happy_path() {
        let mut b = backend();
        b.state.width = 256;
        b.state.height = 256;
        b.draw_world = true;
        assert!(!b.cubemap_shot("sky", 64, None, true)); // worldmodel нет
        b.worldmodel_present = true;
        assert!(!b.cubemap_shot("sky", 48, None, true)); // не pow2
        assert!(!b.cubemap_shot("sky", 512, None, true)); // > кадра
        assert!(b.cubemap_shot("sky", 64, None, true));
        let (name, shot) = &b.host.saved_images[0];
        assert_eq!(name, "sky.tga");
        assert_eq!(shot.size, 64 * 64 * 3 * 6);
        assert_eq!(shot.flags, IMAGE_HAS_COLOR | IMAGE_SKYBOX);
        assert_eq!(b.gl.count(|c| matches!(c, GlCommand::ReadPixels(_, _, 64, 64, GL_RGB, _, _))), 6);
        assert_eq!(b.ref_params & RP_ENVVIEW, 0); // сброшен в конце
        // sky-таблица: Image_Process только где flags!=0 (все 6 — FLIP_X)
        assert_eq!(b.host.commands.iter().filter(|c| matches!(c, HostCommand::ImageProcess(_, _, _, IMAGE_FLIP_X))).count(), 6);
    }

    #[test]
    fn envmap_tables_match_c() {
        assert_eq!(R_SKY_BOX_INFO[2].angles, [-90.0, 0.0, 180.0]);
        assert!(R_SKY_BOX_INFO.iter().all(|e| e.flags == IMAGE_FLIP_X));
        assert_eq!(R_ENV_MAP_INFO[5].angles, [90.0, 0.0, 90.0]);
        assert!(R_ENV_MAP_INFO.iter().all(|e| e.flags == 0));
    }

    #[test]
    fn show_textures_paging_and_draw() {
        let mut b = backend();
        b.state.width = 800;
        b.state.height = 600;
        b.gl_showtextures = 1;
        for i in 0..3 {
            b.host.textures.push(TextureInfo {
                name: format!("textures/very_long_texture_name_{i}.tga"),
                width: 64,
                height: 64,
                target: 0x0DE1,
                texnum: 100 + i,
                flags: 0,
            });
            b.gl.existing_textures.insert(100 + i);
        }
        b.show_textures();
        let drawn = b.host.commands.iter().filter(|c| matches!(c, HostCommand::DrawString(..))).count();
        assert_eq!(drawn, 3);
        assert!(b.gl.has(&GlCommand::Clear(GL_COLOR_BUFFER_BIT)));
        assert_eq!(b.gl.count(|c| matches!(c, GlCommand::Finish)), 2);
        assert!(b.host.commands.iter().any(|c| matches!(c, HostCommand::CenterPrint(m, t) if m.contains("<-") && *t == 0.25)));
        assert!(!b.show_help); // static помощник показывается один раз
        // обрезка >18: ".." на позициях 16,17, длина 18
        let long = b.host.commands.iter().find_map(|c| match c {
            HostCommand::DrawString(_, _, s, _) if s.len() == 18 => Some(s.clone()),
            _ => None,
        });
        assert_eq!(long.as_deref(), Some("very_long_textur.."));

        // страница за пределами текстур: C сначала Cvar_SetFloat(max(1, v-1)),
        // потом ++numTries < 2 ? goto rebuild_page. Т.е. rewind делается ОБА раза:
        // 999 -> 998 (1-я попытка, goto) -> 997 (2-я, numTries=2, стоп, дальше
        // пустой draw-цикл при i == MAX_TEXTURES). Финал — 997, не 998.
        let mut b2 = backend();
        b2.gl_showtextures = 999;
        b2.state.width = 800;
        b2.state.height = 600;
        b2.show_textures();
        assert_eq!(b2.gl_showtextures, 997);
        let rewinds: Vec<&HostCommand> = b2
            .host
            .commands
            .iter()
            .filter(|c| matches!(c, HostCommand::CvarSetFloat(name, _) if name == "r_showtextures"))
            .collect();
        assert_eq!(
            rewinds,
            vec![
                &HostCommand::CvarSetFloat("r_showtextures".into(), 998.0),
                &HostCommand::CvarSetFloat("r_showtextures".into(), 997.0),
            ]
        );
        assert!(!b2.host.commands.iter().any(|c| matches!(c, HostCommand::DrawString(..))));
    }

    #[test]
    fn fs_helpers() {
        assert_eq!(fs_strip_extension("a/b/c.tga"), "a/b/c");
        assert_eq!(fs_strip_extension("a/b/c"), "a/b/c");
        assert_eq!(fs_default_extension("a/b/c", ".tga"), "a/b/c.tga");
        assert_eq!(fs_default_extension("a/b/c.png", ".tga"), "a/b/c.png");
        assert_eq!(fs_file_base("textures/foo/bar.tga"), "bar");
        assert_eq!(fs_file_base("bar"), "bar");
    }

    #[test]
    fn multi_tex_coord_paths() {
        let mut b = backend();
        b.multi_tex_coord2f(1, 0.5, 0.25);
        assert!(b.gl.has(&GlCommand::MultiTexCoord2f(1 + GL_TEXTURE0_ARB, 0.5, 0.25)));
        b.config.has_multi_tex_coord2f = false;
        b.config.has_mtex_coord2f_sgis = true;
        b.multi_tex_coord2f(2, 0.0, 0.0);
        assert!(b.gl.has(&GlCommand::MTexCoord2fSGIS(2 + GL_TEXTURE0_SGIS, 0.0, 0.0)));
    }

    #[test]
    fn real_gl_core_symbols_present_without_context() {
        // Smoke без GL-контекста: ни один gl-вызов не выполняется, проверяем
        // только линковку (адреса extern-fn) и dlsym-резолв в libGL.so.1.
        let linked: &[*const c_void] = &[
            glMatrixMode as *const c_void,
            glLoadMatrixf as *const c_void,
            glLoadIdentity as *const c_void,
            glActiveTexture as *const c_void,
            glClientActiveTexture as *const c_void,
            glMultiTexCoord2f as *const c_void,
            glEnable as *const c_void,
            glDisable as *const c_void,
            glTexGeni as *const c_void,
            glEnableClientState as *const c_void,
            glDisableClientState as *const c_void,
            glCullFace as *const c_void,
            glFrontFace as *const c_void,
            glTexEnvi as *const c_void,
            glBlendFunc as *const c_void,
            glPixelStorei as *const c_void,
            glReadPixels as *const c_void,
            glClear as *const c_void,
            glFinish as *const c_void,
            glTexParameteri as *const c_void,
            glTexCoord2f as *const c_void,
            glVertex2f as *const c_void,
            glBegin as *const c_void,
            glEnd as *const c_void,
            glColor4f as *const c_void,
            glIsTexture as *const c_void,
            glGetError as *const c_void,
        ];
        assert_eq!(linked.len(), 27);
        for p in linked {
            assert!(!p.is_null());
        }
        // dlsym: те же core-символы реально экспортирует libGL.so.1.
        for name in [
            &b"glMatrixMode\0"[..],
            &b"glLoadMatrixf\0"[..],
            &b"glLoadIdentity\0"[..],
            &b"glActiveTexture\0"[..],
            &b"glClientActiveTexture\0"[..],
            &b"glMultiTexCoord2f\0"[..],
            &b"glEnable\0"[..],
            &b"glDisable\0"[..],
            &b"glTexGeni\0"[..],
            &b"glEnableClientState\0"[..],
            &b"glDisableClientState\0"[..],
            &b"glCullFace\0"[..],
            &b"glFrontFace\0"[..],
            &b"glTexEnvi\0"[..],
            &b"glBlendFunc\0"[..],
            &b"glPixelStorei\0"[..],
            &b"glReadPixels\0"[..],
            &b"glClear\0"[..],
            &b"glFinish\0"[..],
            &b"glTexParameteri\0"[..],
            &b"glTexCoord2f\0"[..],
            &b"glVertex2f\0"[..],
            &b"glBegin\0"[..],
            &b"glEnd\0"[..],
            &b"glColor4f\0"[..],
            &b"glIsTexture\0"[..],
            &b"glGetError\0"[..],
        ] {
            assert!(!resolve_gl_symbol(name).is_null(), "libGL.so.1 не экспортирует {}", std::str::from_utf8(&name[..name.len() - 1]).unwrap());
        }
        // SGIS в libGL не экспортируется (нужен load_proc) — RealGl обязан
        // честно отразить отсутствие, а не падать при конструировании.
        let g = RealGl::new();
        assert_eq!(g.has_select_texture_sgis(), !resolve_gl_symbol(b"glSelectTextureSGIS\0").is_null());
        assert_eq!(g.has_mtex_coord2f_sgis(), !resolve_gl_symbol(b"glMTexCoord2fSGIS\0").is_null());
        assert_eq!(g.sgis_available(), g.has_select_texture_sgis() && g.has_mtex_coord2f_sgis());
    }

    #[test]
    fn state_ops_map_to_expected_gl_commands() {
        // Чистая проверка маппинга state -> GL-операции на RecordingGl:
        // та же последовательность вызовов, что RealGl отправит в libGL 1-в-1.
        let mut b = backend();
        b.select_texture(2);
        b.cull(GL_CW);
        b.front_face(1);
        b.texture_target(0x0DE1);
        b.set_render_mode(K_RENDER_TRANS_ADD);
        assert_eq!(
            b.gl.commands,
            vec![
                GlCommand::ActiveTextureARB(2 + GL_TEXTURE0_ARB),
                GlCommand::ClientActiveTextureARB(2 + GL_TEXTURE0_ARB),
                GlCommand::Enable(GL_CULL_FACE),
                GlCommand::CullFace(GL_CW),
                GlCommand::FrontFace(GL_CW),
                GlCommand::Enable(0x0DE1),
                GlCommand::TexEnvi(GL_TEXTURE_ENV, GL_TEXTURE_ENV_MODE, GL_MODULATE as i32),
                GlCommand::Enable(GL_BLEND),
                GlCommand::Disable(GL_ALPHA_TEST),
                GlCommand::BlendFunc(GL_SRC_ALPHA, GL_ONE),
            ]
        );
    }

    #[test]
    fn trait_defaults_are_neutral_noops() {
        struct NoopGl;
        impl GlBackend for NoopGl {}
        struct NoopHost;
        impl BackendHost for NoopHost {}

        let mut gl = NoopGl;
        gl.matrix_mode(GL_TEXTURE);
        gl.load_matrixf(&[0.0; 16]);
        gl.load_identity();
        gl.active_texture_arb(0);
        gl.client_active_texture_arb(0);
        gl.select_texture_sgis(0);
        gl.multi_tex_coord2f(0, 0.0, 0.0);
        gl.mtex_coord2f_sgis(0, 0.0, 0.0);
        gl.enable(GL_BLEND);
        gl.disable(GL_BLEND);
        gl.tex_geni(GL_S, GL_TEXTURE_GEN_MODE, 0);
        gl.enable_client_state(GL_TEXTURE_COORD_ARRAY);
        gl.disable_client_state(GL_TEXTURE_COORD_ARRAY);
        gl.cull_face(GL_CW);
        gl.front_face(GL_CW);
        gl.tex_envi(GL_TEXTURE_ENV, GL_TEXTURE_ENV_MODE, GL_MODULATE as GlInt);
        gl.blend_func(GL_SRC_ALPHA, GL_ONE);
        gl.pixel_storei(GL_PACK_ALIGNMENT, 1);
        let mut px = [0u8; 4];
        gl.read_pixels(0, 0, 1, 1, GL_RGBA, GL_UNSIGNED_BYTE, &mut px);
        gl.clear(GL_COLOR_BUFFER_BIT);
        gl.finish();
        gl.tex_parameteri(GL_TEXTURE, GL_TEXTURE_ENV_MODE, 0);
        gl.tex_coord2f(0.0, 0.0);
        gl.vertex2f(0.0, 0.0);
        gl.begin(GL_QUADS);
        gl.end();
        gl.color4f(0.0, 0.0, 0.0, 0.0);
        assert!(!gl.is_texture(123));

        let mut host = NoopHost;
        let mut out = String::new();
        assert!(!host.speeds_message_hook(&mut out, 16));
        host.msg_dev_error("x".into());
        host.set_2d_mode(true);
        host.draw_cubemap_view([0.0; 3], [0.0; 3], 64);
        host.write_overview_script();
        host.fs_allow_direct_paths(true);
        let mut shot = RgbData::default();
        assert!(!host.image_process(&mut shot, 0, 0, 0.0, 0));
        assert!(!host.fs_save_image("a.tga", &shot));
        host.bind_texture(0, 1);
        host.center_print("x", 0.0);
        host.draw_center_print();
        host.draw_string(0.0, 0.0, "x", [0; 4]);
        assert_eq!(host.draw_string_len_height(), 0);
        host.cvar_set_float("r_speeds", 0.0);
        assert_eq!(host.texture(0), TextureInfo::default());
    }

    #[test]
    fn real_gl_sgis_missing_is_noop_not_panic() {
        // Отсутствующий SGIS-символ (null из dlsym) — no-op, без паники.
        // Вызываем только ветку отсутствия: при наличии символа вызов
        // ушёл бы в GL без контекста, это не предмет теста.
        let mut g = RealGl::new();
        if !g.has_select_texture_sgis() {
            g.select_texture_sgis(GL_TEXTURE0_SGIS);
        }
        if !g.has_mtex_coord2f_sgis() {
            g.mtex_coord2f_sgis(GL_TEXTURE0_SGIS, 0.0, 0.0);
        }
        // Кэш OnceLock: повторный резолв того же хэндла/символов стабилен.
        assert_eq!(
            resolve_select_texture_sgis().map(|f| f as usize),
            resolve_select_texture_sgis().map(|f| f as usize)
        );
        assert_eq!(
            resolve_mtex_coord2f_sgis().map(|f| f as usize),
            resolve_mtex_coord2f_sgis().map(|f| f as usize)
        );
        assert_eq!(libgl_handle(), libgl_handle());
        assert!(!libgl_handle().is_null());
    }
}
