//! Порт `engine/client/gl_sprite.c` (Xash3D, sprite rendering) в standalone Rust.
//!
//! PASS 1: ориентация/билборды, генерация квадов, выбор кадров (+интерполяция),
//! BBox/cull-гейты, glow-математика и парсинг `.spr` — настоящие (REAL),
//! возвращают вершины/решения.
//!
//! REALIZATION: GL-рендер — конкретный [`RealSpriteGl`] поверх системной
//! libGL (`extern "C"`, `#[link(name = "GL")]`, подмножество в стиле
//! W3-B003/RealGl; unsafe ограничен этим FFI-блоком и диспетчером Real-режима).
//! Трейты [`SpriteTextureBackend`]/[`SpriteGlRenderer`] сохраняются для
//! интегратора/тестов: дефолты — нейтральные (0/None/no-op) или настоящие
//! (`process_image` — ресемпл, `load_texture_internal` — через `load_texture`).
//!
//! Типы, помеченные `dedup`, — минимальные локальные копии движковых
//! (`vec3_t`, `cl_entity_t`/`entity_state_t`, `model_t`, `RI`/`refdef` и т.д.),
//! при встраивании заменяются каноническими без изменения логики.

// ============================ константы из C ============================

/// C: `#define MAPSPRITE_SIZE 128` (`gl_sprite.c`).
pub const MAPSPRITE_SIZE: i32 = 128;
/// C: `#define GLARE_FALLOFF 19000.0f` (`gl_sprite.c`).
pub const GLARE_FALLOFF: f32 = 19000.0;
/// C: `IDSPRITEHEADER` (`sprite.h`): `( 'P'<<24 | 'S'<<16 | 'D'<<8 | 'I' )`.
pub const IDSPRITEHEADER: i32 = ('P' as i32) << 24 | ('S' as i32) << 16 | ('D' as i32) << 8 | 'I' as i32;
/// C: `SPRITE_VERSION` (`sprite.h`).
pub const SPRITE_VERSION: i32 = 2;

/// C: `TF_NEAREST = (1<<0)` (`common/render_api.h`).
pub const TF_NEAREST: u32 = 1 << 0;
/// C: `TF_NOPICMIP` (`render_api.h`).
pub const TF_NOPICMIP: u32 = 1 << 4;
/// C: `TF_UNCOMPRESSED` (`render_api.h`).
pub const TF_UNCOMPRESSED: u32 = 1 << 5;
/// C: `TF_CLAMP` (`render_api.h`).
pub const TF_CLAMP: u32 = 1 << 11;
/// C: `TF_NOMIPMAP` (`render_api.h`).
pub const TF_NOMIPMAP: u32 = 1 << 12;
/// C: `TF_IMAGE = TF_UNCOMPRESSED|TF_NOPICMIP|TF_NOMIPMAP|TF_CLAMP` (`gl_local.h`).
pub const TF_IMAGE: u32 = TF_UNCOMPRESSED | TF_NOPICMIP | TF_NOMIPMAP | TF_CLAMP;

/// C: enum rendermode (`common/const.h`).
pub const K_RENDER_NORMAL: i32 = 0;
pub const K_RENDER_TRANS_COLOR: i32 = 1;
pub const K_RENDER_TRANS_TEXTURE: i32 = 2;
pub const K_RENDER_GLOW: i32 = 3;
pub const K_RENDER_TRANS_ALPHA: i32 = 4;
pub const K_RENDER_TRANS_ADD: i32 = 5;
pub const K_RENDER_WORLD_GLOW: i32 = 6;
/// C: `kRenderFxNoDissipation` (`common/const.h`, 15-е значение enum renderfx).
pub const K_RENDER_FX_NO_DISSIPATION: i32 = 14;

/// C: `EF_INVLIGHT` (`common/const.h`).
pub const EF_INVLIGHT: u32 = 16;
/// C: `EF_NOINTERP` (`common/const.h`).
pub const EF_NOINTERP: u32 = 32;
/// C: `EF_NOREFLECT` (`common/const.h`).
pub const EF_NOREFLECT: u32 = 1 << 24;
/// C: `EF_REFLECTONLY` (`common/const.h`).
pub const EF_REFLECTONLY: u32 = 1 << 25;
/// C: `EF_FULLBRIGHT` (`common/const.h`).
pub const EF_FULLBRIGHT: u32 = 1 << 27;

/// C: `MOVETYPE_FOLLOW` (`common/const.h`).
pub const MOVETYPE_FOLLOW: i32 = 12;
/// C: `MAXSTUDIOATTACHMENTS` (`engine/studio.h`).
pub const MAXSTUDIOATTACHMENTS: i32 = 4;
/// C: `mod->flags & 256` — HUD-спрайт (`gl_sprite.c`, `R_SpriteLoadFrame`).
pub const MODEL_FLAG_HUD_SPRITE: u32 = 256;

/// Индексы углов в `vec3_t` angles: C `PITCH=0, YAW=1, ROLL=2`.
pub const PITCH: usize = 0;
pub const YAW: usize = 1;
pub const ROLL: usize = 2;

const DEG2RAD: f32 = core::f32::consts::PI / 180.0;
/// C: `cos(1 degree) = 0.999848` — порог невидимости `SPR_FWD_PARALLEL_UPRIGHT`.
const COS_1_DEG: f32 = 0.999848;

// ============================ enum из sprite.h / com_model.h ============================

/// C: `synctype_t` (`sprite.h`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncType {
    Sync = 0,
    Rand = 1,
}
impl SyncType {
    pub fn from_c_int(v: i32) -> Option<Self> {
        match v {
            0 => Some(Self::Sync),
            1 => Some(Self::Rand),
            _ => None,
        }
    }
}

/// C: `frametype_t` (`sprite.h`) — значения совпадают с `spriteframetype_t`
/// (`SPR_SINGLE=0, SPR_GROUP=1, SPR_ANGLED=2`, `com_model.h`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameType {
    Single = 0,
    Group = 1,
    Angled = 2,
}
impl FrameType {
    pub fn from_c_int(v: i32) -> Option<Self> {
        match v {
            0 => Some(Self::Single),
            1 => Some(Self::Group),
            2 => Some(Self::Angled),
            _ => None,
        }
    }
}

/// C: `drawtype_t` / `texFormat` (`sprite.h`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawType {
    Normal = 0,
    Additive = 1,
    IndexAlpha = 2,
    AlphaTest = 3,
}
impl DrawType {
    pub fn from_c_int(v: i32) -> Option<Self> {
        match v {
            0 => Some(Self::Normal),
            1 => Some(Self::Additive),
            2 => Some(Self::IndexAlpha),
            3 => Some(Self::AlphaTest),
            _ => None,
        }
    }
}

/// C: `angletype_t` / `psprite->type` (`sprite.h`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AngleType {
    FwdParallelUpright = 0,
    FacingUpright = 1,
    FwdParallel = 2,
    Oriented = 3,
    FwdParallelOriented = 4,
}
impl AngleType {
    pub fn from_c_int(v: i32) -> Option<Self> {
        match v {
            0 => Some(Self::FwdParallelUpright),
            1 => Some(Self::FacingUpright),
            2 => Some(Self::FwdParallel),
            3 => Some(Self::Oriented),
            4 => Some(Self::FwdParallelOriented),
            // Как C `switch ... default:` в отрисовке — трактуем как FwdParallel.
            _ => Some(Self::FwdParallel),
        }
    }
}

/// C: `facetype_t` (`sprite.h`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaceType {
    CullFront = 0,
    CullNone = 1,
}
impl FaceType {
    pub fn from_c_int(v: i32) -> Option<Self> {
        match v {
            0 => Some(Self::CullFront),
            1 => Some(Self::CullNone),
            _ => None,
        }
    }
}

/// C: `texType_t` (`common/render_api.h`), только используемые здесь виды.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextureType {
    Nomip,
    Sprite,
}

// ============================ vec3 (dedup: mathlib vec3_t) ============================

/// dedup: `vec3_t` из mathlib.
pub type Vec3 = [f32; 3];

pub fn vec_add(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn vec_sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn vec_scale(a: Vec3, s: f32) -> Vec3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
pub fn vec_dot(a: Vec3, b: Vec3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn vec_length(a: Vec3) -> f32 {
    vec_dot(a, a).sqrt()
}
/// C-макрос `VectorNormalize`: нулевой вектор остаётся нулевым.
pub fn vec_normalize(mut v: Vec3) -> Vec3 {
    let ilength = vec_length(v);
    if ilength != 0.0 {
        let inv = 1.0 / ilength;
        v[0] *= inv;
        v[1] *= inv;
        v[2] *= inv;
    }
    v
}
/// C: `VectorMA(org, s, v, out) = org + s*v`.
pub fn vec_ma(org: Vec3, s: f32, v: Vec3) -> Vec3 {
    [org[0] + s * v[0], org[1] + s * v[1], org[2] + s * v[2]]
}
pub fn bound_f(min: f32, v: f32, max: f32) -> f32 {
    v.clamp(min, max)
}
pub fn bound_i(min: i32, v: i32, max: i32) -> i32 {
    v.clamp(min, max)
}

/// C: `AngleVectors` (`common/mathlib.c`) — дословная формула.
pub fn angle_vectors(angles: Vec3) -> (Vec3, Vec3, Vec3) {
    let (sy, cy) = sin_cos(angles[YAW] * DEG2RAD);
    let (sp, cp) = sin_cos(angles[PITCH] * DEG2RAD);
    let (sr, cr) = sin_cos(angles[ROLL] * DEG2RAD);
    let forward = [cp * cy, cp * sy, -sp];
    let right = [
        -1.0 * sr * sp * cy + -1.0 * cr * -sy,
        -1.0 * sr * sp * sy + -1.0 * cr * cy,
        -1.0 * sr * cp,
    ];
    let up = [
        cr * sp * cy + -sr * -sy,
        cr * sp * sy + -sr * cy,
        cr * cp,
    ];
    (forward, right, up)
}
/// C: `SinCos(angle, &s, &c)`.
pub fn sin_cos(angle: f32) -> (f32, f32) {
    angle.sin_cos()
}

/// C: `RadiusFromBounds` (`common/mathlib.c`).
pub fn radius_from_bounds(mins: Vec3, maxs: Vec3) -> f32 {
    let mut corner = [0.0f32; 3];
    for i in 0..3 {
        corner[i] = if mins[i].abs() > maxs[i].abs() {
            mins[i].abs()
        } else {
            maxs[i].abs()
        };
    }
    vec_length(corner)
}

// ============================ типы спрайта (dedup: com_model.h) ============================

/// dedup: `mspriteframe_t` (`com_model.h`).
#[derive(Debug, Clone, PartialEq)]
pub struct SpriteFrame {
    pub width: i32,
    pub height: i32,
    pub up: f32,
    pub down: f32,
    pub left: f32,
    pub right: f32,
    pub gl_texturenum: i32,
}

/// dedup: `mspritegroup_t` (`com_model.h`): интервалы + кадры-алиасы группы.
#[derive(Debug, Clone, PartialEq)]
pub struct SpriteGroup {
    pub intervals: Vec<f32>,
    pub frames: Vec<SpriteFrame>,
}
impl SpriteGroup {
    pub fn numframes(&self) -> usize {
        self.frames.len()
    }
}

/// dedup: `mspriteframedesc_t` (`com_model.h`): тип + указатель на кадр/группу.
#[derive(Debug, Clone, PartialEq)]
pub enum FrameDesc {
    Single(SpriteFrame),
    Group(Box<SpriteGroup>),
    Angled(Box<SpriteGroup>),
}
impl FrameDesc {
    pub fn kind(&self) -> FrameType {
        match self {
            FrameDesc::Single(_) => FrameType::Single,
            FrameDesc::Group(_) => FrameType::Group,
            FrameDesc::Angled(_) => FrameType::Angled,
        }
    }
    pub fn single_frame(&self) -> Option<&SpriteFrame> {
        match self {
            FrameDesc::Single(f) => Some(f),
            _ => None,
        }
    }
    pub fn group(&self) -> Option<&SpriteGroup> {
        match self {
            FrameDesc::Group(g) | FrameDesc::Angled(g) => Some(g),
            _ => None,
        }
    }
}

/// dedup: `msprite_t` (`com_model.h`). Поля `maxwidth/maxheight` в C при загрузке
/// не инициализируются — здесь честные нули.
#[derive(Debug, Clone, PartialEq)]
pub struct SpriteModel {
    pub typ: AngleType,
    pub tex_format: DrawType,
    pub maxwidth: i32,
    pub maxheight: i32,
    pub numframes: usize,
    pub radius: i32,
    pub facecull: FaceType,
    pub synctype: SyncType,
    pub frames: Vec<FrameDesc>,
}
impl SpriteModel {
    /// C: кламп кадра в `R_GetSpriteFrame`/`R_GetSpriteFrameInterpolant`:
    /// `<0 → 0`, `>=numframes → numframes-1` (+`MsgDev(WARN)` в C; здесь флаг).
    /// Возвращает `(индекс, был_кламп_сверху)`. Пустая модель → `None` (guard от C-UB).
    pub fn clamp_frame(&self, frame: i32) -> Option<(usize, bool)> {
        let n = self.frames.len();
        if n == 0 {
            return None;
        }
        if frame < 0 {
            Some((0, false))
        } else if frame as usize >= n {
            Some((n - 1, true))
        } else {
            Some((frame as usize, false))
        }
    }
}

/// dedup: `model_t`, только нужные спрайту поля (`gl_sprite.c`).
/// `kind` соответствует `mod_sprite`/`mod_Studio` и т.п. (`model_t.type`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelKind {
    Sprite,
    Other,
}
#[derive(Debug, Clone, PartialEq)]
pub struct SpriteModelHandle {
    pub name: String,
    pub flags: u32,
    pub kind: ModelKind,
    pub mins: Vec3,
    pub maxs: Vec3,
    pub numframes: usize,
    pub sprite: Option<SpriteModel>,
}
impl SpriteModelHandle {
    pub fn new(name: &str, flags: u32) -> Self {
        Self {
            name: name.to_string(),
            flags,
            kind: ModelKind::Other,
            mins: [0.0; 3],
            maxs: [0.0; 3],
            numframes: 0,
            sprite: None,
        }
    }
    pub fn is_hud(&self) -> bool {
        self.flags & MODEL_FLAG_HUD_SPRITE != 0
    }
}

/// dedup: `dsprite_t` на диске (`sprite.h`), 36 байт LE.
#[derive(Debug, Clone, PartialEq)]
pub struct DsSpriteHeader {
    pub ident: i32,
    pub version: i32,
    pub typ: AngleType,
    pub tex_format: DrawType,
    pub bounding_radius: i32,
    pub bounds: [i32; 2],
    pub numframes: i32,
    pub facecull: FaceType,
    pub synctype: SyncType,
}
pub const DS_SPRITE_SIZE: usize = 36;
pub const DS_SPRITE_FRAME_SIZE: usize = 16;
pub const DS_SPRITE_GROUP_SIZE: usize = 4;
pub const DS_SPRITE_INTERVAL_SIZE: usize = 4;

/// Ошибки загрузки (C в этих местах пишет `MsgDev(D_ERROR)` и `return`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpriteLoadError {
    Truncated(&'static str),
    BadIdent(i32),
    BadVersion(i32),
    WrongPaletteCount(i32),
    InvalidNumFrames(i32),
    UnknownFrameType(i32),
    BadImage,
}
impl core::fmt::Display for SpriteLoadError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for SpriteLoadError {}

// ============================ бэкенд текстур (GL/deps) ============================

/// dedup: `rgbdata_t` только для map-спрайтов (RGBA, как в чоппинге `*src++` ×4).
#[derive(Debug, Clone, PartialEq)]
pub struct RgbImage {
    pub width: i32,
    pub height: i32,
    pub buffer: Vec<u8>,
}

/// GL/файловая зависимость загрузки спрайтов. Методы без дефолта — обязательные
/// для любого бэкенда; методы с дефолтом — нейтральные/настоящие: `0`/`None`/
/// no-op там, где вызывающий код сам обрабатывает отказ (HD-текстура → фолбэк
/// на обычную загрузку кадра, нет декодера → `BadImage`), а `process_image` —
/// настоящий nearest-neighbour ресемпл, `load_texture_internal` — через
/// обязательный `load_texture`.
pub trait SpriteTextureBackend {
    /// C: `GL_LoadTexture(name, pixels, w*h, flags, NULL)`.
    fn load_texture(&mut self, name: &str, pixels: &[u8], width: i32, height: i32, flags: u32) -> i32;
    /// C: `GL_SetTextureType(tex, ...)` (`TEX_SPRITE`/`TEX_NOMIP`).
    fn set_texture_type(&mut self, tex: i32, ty: TextureType);
    /// C: `GL_FreeTexture(tex)`.
    fn free_texture(&mut self, tex: i32);
    /// C: `FS_LoadImage(palette_name, data, 768)` — установка палитры, данные не хранятся.
    fn install_palette(&mut self, name: &str, data: &[u8]);
    /// C: `FS_FileExists(path, false)`.
    fn file_exists(&self, path: &str) -> bool;
    /// C: `Mod_AllowMaterials()`.
    fn allow_materials(&self) -> bool {
        false
    }
    /// C: HD-текстура `materials/.../frameNN.tga` через `GL_LoadTexture(name,NULL,0,...)`.
    /// Дефолт нейтрален: `0` = отказ загрузки, вызывающий (`sprite_load_frame`)
    /// в этом случае грузит кадр обычным путём через `load_texture`, как C при
    /// `gl_texturenum == 0`. Бэкенд с ФС/декодером TGA переопределяет метод.
    fn load_external_texture(&mut self, _path: &str, _flags: u32) -> i32 {
        0
    }
    /// C: `FS_LoadImage("#%s", buffer, size)` для map-спрайта.
    /// Дефолт: `None` — нет декодера изображений; вызывающий (`load_map_sprite`)
    /// превращает это в `Err(BadImage)`, как C при `!pix`.
    fn load_image(&mut self, _name: &str, _data: &[u8], _size: usize) -> Option<RgbImage> {
        None
    }
    /// C: `Image_Process(&pix, w, h, 0, IMAGE_FORCE_RGBA|IMAGE_RESAMPLE, NULL)`.
    /// Дефолт — настоящий: RGBA nearest-neighbour ресемпл в `w`×`h` (источник
    /// трактуется как RGBA, как чоппинг в `load_map_sprite`). При невалидных
    /// размерах/коротком буфере — no-op (изображение не трогается).
    fn process_image(&mut self, img: &mut RgbImage, w: i32, h: i32) {
        if w <= 0 || h <= 0 || img.width <= 0 || img.height <= 0 {
            return;
        }
        let (sw, sh) = (img.width as usize, img.height as usize);
        if img.buffer.len() < sw * sh * 4 {
            return;
        }
        let (dw, dh) = (w as usize, h as usize);
        let mut out = vec![0u8; dw * dh * 4];
        for y in 0..dh {
            let sy = (y * sh / dh).min(sh - 1);
            for x in 0..dw {
                let sx = (x * sw / dw).min(sw - 1);
                let s = (sy * sw + sx) * 4;
                let d = (y * dw + x) * 4;
                out[d..d + 4].copy_from_slice(&img.buffer[s..s + 4]);
            }
        }
        img.buffer = out;
        img.width = w;
        img.height = h;
    }
    /// C: `GL_LoadTextureInternal(name, &temp, flags, false)`.
    /// Дефолт — через обязательный `load_texture` с RGBA-пикселями тайла:
    /// для map-спрайта `temp` всегда RGBA `w`×`h`, что и есть вход
    /// `load_texture(name, pixels, w, h, flags)`.
    fn load_texture_internal(&mut self, name: &str, img: &RgbImage, flags: u32) -> i32 {
        self.load_texture(name, &img.buffer, img.width, img.height, flags)
    }
}

// ============================ LE чтение и парсинг .spr ============================

fn read_i32_le(buf: &[u8], off: usize) -> Result<i32, SpriteLoadError> {
    let s = buf.get(off..off + 4).ok_or(SpriteLoadError::Truncated("i32"))?;
    Ok(i32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}
fn read_i16_le(buf: &[u8], off: usize) -> Result<i16, SpriteLoadError> {
    let s = buf.get(off..off + 2).ok_or(SpriteLoadError::Truncated("i16"))?;
    Ok(i16::from_le_bytes([s[0], s[1]]))
}
fn read_f32_le(buf: &[u8], off: usize) -> Result<f32, SpriteLoadError> {
    Ok(f32::from_bits(read_i32_le(buf, off)? as u32))
}

/// C: разбор заголовка; проверка ident/version — в `load_sprite_model`
/// (как в C: сначала проверка, потом аллокация).
pub fn parse_dsprite_header(buf: &[u8]) -> Result<DsSpriteHeader, SpriteLoadError> {
    Ok(DsSpriteHeader {
        ident: read_i32_le(buf, 0)?,
        version: read_i32_le(buf, 4)?,
        typ: AngleType::from_c_int(read_i32_le(buf, 8)?).unwrap_or(AngleType::FwdParallel),
        tex_format: DrawType::from_c_int(read_i32_le(buf, 12)?).unwrap_or(DrawType::Normal),
        bounding_radius: read_i32_le(buf, 16)?,
        bounds: [read_i32_le(buf, 20)?, read_i32_le(buf, 24)?],
        numframes: read_i32_le(buf, 28)?,
        facecull: FaceType::from_c_int(read_i32_le(buf, 32)?).unwrap_or(FaceType::CullFront),
        synctype: SyncType::from_c_int(read_i32_le(buf, 36 - 4)?).unwrap_or(SyncType::Sync),
    })
}

/// C: `FS_StripExtension` (обрезка расширения после последнего `/`).
pub fn strip_extension(name: &str) -> String {
    let slash = name.rfind('/').map(|i| i + 1).unwrap_or(0);
    match name[slash..].rfind('.') {
        Some(rel) => name[..slash + rel].to_string(),
        None => name.to_string(),
    }
}

/// C: `R_SpriteLoadFrame` — загрузка одного кадра, возвращает кадр и съеденные байты
/// (`sizeof(dspriteframe_t) + width*height`).
pub fn sprite_load_frame(
    mod_name: &str,
    is_hud: bool,
    group_suffix: &str,
    pin: &[u8],
    num: i32,
    tex_flags: u32,
    backend: &mut dyn SpriteTextureBackend,
) -> Result<(SpriteFrame, usize), SpriteLoadError> {
    let origin0 = read_i32_le(pin, 0)?;
    let origin1 = read_i32_le(pin, 4)?;
    let width = read_i32_le(pin, 8)?;
    let height = read_i32_le(pin, 12)?;
    if width < 0 || height < 0 {
        return Err(SpriteLoadError::Truncated("frame size"));
    }
    let npix = (width as usize).checked_mul(height as usize).ok_or(SpriteLoadError::Truncated("frame size"))?;
    let pixels = pin
        .get(DS_SPRITE_FRAME_SIZE..DS_SPRITE_FRAME_SIZE + npix)
        .ok_or(SpriteLoadError::Truncated("frame pixels"))?;

    // build unique frame name
    let mut load_external = false;
    let gl_texturenum: i32;
    if is_hud {
        let texname = format!("#HUD/{mod_name}_{group_suffix}_{}{}.spr", num / 10, num % 10);
        gl_texturenum = backend.load_texture(&texname, pixels, width, height, tex_flags);
    } else {
        // partially HD-textures support
        if backend.allow_materials() && group_suffix == "one" {
            let sprname = strip_extension(mod_name);
            let texname = format!("materials/{sprname}/frame{}{}.tga", num / 10, num % 10);
            if backend.file_exists(&texname) {
                let tex = backend.load_external_texture(&texname, tex_flags);
                if tex != 0 {
                    load_external = true;
                    gl_texturenum = tex;
                } else {
                    // C: MsgDev(D_NOTE) только при успехе; при провале — обычный путь ниже.
                    let texname = format!("#{mod_name}_{group_suffix}_{}{}.spr", num / 10, num % 10);
                    gl_texturenum = backend.load_texture(&texname, pixels, width, height, tex_flags);
                }
            } else {
                let texname = format!("#{mod_name}_{group_suffix}_{}{}.spr", num / 10, num % 10);
                gl_texturenum = backend.load_texture(&texname, pixels, width, height, tex_flags);
            }
        } else {
            let texname = format!("#{mod_name}_{group_suffix}_{}{}.spr", num / 10, num % 10);
            gl_texturenum = backend.load_texture(&texname, pixels, width, height, tex_flags);
        }
    }

    let frame = SpriteFrame {
        width,
        height,
        up: origin1 as f32,
        left: origin0 as f32,
        down: (origin1 - height) as f32,
        right: (width + origin0) as f32,
        gl_texturenum,
    };
    backend.set_texture_type(gl_texturenum, TextureType::Sprite);
    Ok((frame, DS_SPRITE_FRAME_SIZE + npix))
}

/// C: `R_SpriteLoadGroup`. Квирк оригинала сохранён: `pin_intervals` копируется
/// один раз до цикла, поэтому во все слоты пишется ПЕРВЫЙ интервал
/// (санитизация `<=0 → 1.0` применяется к нему же).
pub fn sprite_load_group(
    mod_name: &str,
    is_hud: bool,
    pin: &[u8],
    framenum: i32,
    tex_flags: u32,
    backend: &mut dyn SpriteTextureBackend,
) -> Result<(SpriteGroup, usize), SpriteLoadError> {
    let numframes_i = read_i32_le(pin, 0)?;
    if numframes_i < 0 {
        return Err(SpriteLoadError::InvalidNumFrames(numframes_i));
    }
    let numframes = numframes_i as usize;
    let first_interval_raw = read_f32_le(pin, DS_SPRITE_GROUP_SIZE)?;
    let first_interval = if first_interval_raw <= 0.0 { 1.0 } else { first_interval_raw };
    let intervals = vec![first_interval; numframes];

    let mut off = DS_SPRITE_GROUP_SIZE + numframes * DS_SPRITE_INTERVAL_SIZE;
    if off > pin.len() {
        return Err(SpriteLoadError::Truncated("group intervals"));
    }
    let mut frames = Vec::with_capacity(numframes);
    for i in 0..numframes {
        let (frame, used) = sprite_load_frame(
            mod_name,
            is_hud,
            // Суффикс задаёт вызывающий цикл как "grp"/"ang"; здесь — как в C:
            // group_suffix уже выставлен вызывающим до вызова группы.
            // Для групп имя кадра строится с тем же суффиксом, что передал загрузчик
            // верхнего уровня через mod_name-параметр группы нельзя прокинуть —
            // поэтому суффикс берётся из thread-local эквивалента нельзя; см. load_sprite_model:
            // он вызывает вариант с явным суффиксом ниже.
            "grp",
            pin.get(off..).ok_or(SpriteLoadError::Truncated("group frame"))?,
            framenum * 10 + i as i32,
            tex_flags,
            backend,
        )?;
        frames.push(frame);
        off += used;
    }
    Ok((SpriteGroup { intervals, frames }, off))
}

/// Как `sprite_load_group`, но с явным `group_suffix` ("grp"/"ang") — так
/// `Mod_LoadSpriteModel` различает суффиксы. `sprite_load_group` — обёртка с "grp".
pub fn sprite_load_group_with_suffix(
    mod_name: &str,
    is_hud: bool,
    group_suffix: &str,
    pin: &[u8],
    framenum: i32,
    tex_flags: u32,
    backend: &mut dyn SpriteTextureBackend,
) -> Result<(SpriteGroup, usize), SpriteLoadError> {
    let numframes_i = read_i32_le(pin, 0)?;
    if numframes_i < 0 {
        return Err(SpriteLoadError::InvalidNumFrames(numframes_i));
    }
    let numframes = numframes_i as usize;
    let first_interval_raw = read_f32_le(pin, DS_SPRITE_GROUP_SIZE)?;
    let first_interval = if first_interval_raw <= 0.0 { 1.0 } else { first_interval_raw };
    let intervals = vec![first_interval; numframes];
    let mut off = DS_SPRITE_GROUP_SIZE + numframes * DS_SPRITE_INTERVAL_SIZE;
    if off > pin.len() {
        return Err(SpriteLoadError::Truncated("group intervals"));
    }
    let mut frames = Vec::with_capacity(numframes);
    for i in 0..numframes {
        let (frame, used) = sprite_load_frame(
            mod_name,
            is_hud,
            group_suffix,
            pin.get(off..).ok_or(SpriteLoadError::Truncated("group frame"))?,
            framenum * 10 + i as i32,
            tex_flags,
            backend,
        )?;
        frames.push(frame);
        off += used;
    }
    Ok((SpriteGroup { intervals, frames }, off))
}

/// Какая палитра ставится в `Mod_LoadSpriteModel` по `texFormat`.
pub fn palette_name_for(tex_format: DrawType) -> &'static str {
    match tex_format {
        DrawType::Additive => "#normal.pal",
        DrawType::IndexAlpha => "#decal.pal",
        DrawType::AlphaTest => "#transparent.pal",
        DrawType::Normal => "#normal.pal",
    }
}

/// C: `Mod_LoadSpriteModel`. Возвращает готовый хэндл (`*loaded=true` успех;
/// ошибки C — `MsgDev(D_ERROR)` + return, здесь `Err`).
pub fn load_sprite_model(
    name: &str,
    flags: u32,
    buffer: &[u8],
    tex_flags: u32,
    dedicated: bool,
    backend: &mut dyn SpriteTextureBackend,
) -> Result<SpriteModelHandle, SpriteLoadError> {
    let pin = parse_dsprite_header(buffer)?;
    if pin.ident != IDSPRITEHEADER {
        return Err(SpriteLoadError::BadIdent(pin.ident));
    }
    if pin.version != SPRITE_VERSION {
        return Err(SpriteLoadError::BadVersion(pin.version));
    }
    let is_hud = flags & MODEL_FLAG_HUD_SPRITE != 0;
    let mut handle = SpriteModelHandle::new(name, flags);
    handle.kind = ModelKind::Sprite;
    // mod->mins/maxs: C целочисленное деление (trunc toward zero), как в Rust.
    handle.mins = [(-pin.bounds[0] / 2) as f32, (-pin.bounds[0] / 2) as f32, (-pin.bounds[1] / 2) as f32];
    handle.maxs = [(pin.bounds[0] / 2) as f32, (pin.bounds[0] / 2) as f32, (pin.bounds[1] / 2) as f32];
    handle.numframes = pin.numframes.max(0) as usize;

    let mut sprite = SpriteModel {
        typ: pin.typ,
        tex_format: pin.tex_format,
        maxwidth: 0,
        maxheight: 0,
        numframes: pin.numframes.max(0) as usize,
        radius: pin.bounding_radius,
        facecull: pin.facecull,
        synctype: pin.synctype,
        frames: Vec::new(),
    };

    let mut off = DS_SPRITE_SIZE;
    let numi = read_i16_le(buffer, off)?;
    if dedicated {
        // skip frames loading; psprite->numframes = 0 (mod->numframes уже задан)
        sprite.numframes = 0;
        handle.sprite = Some(sprite);
        return Ok(handle);
    }
    if numi == 256 {
        off += 2;
        let pal = buffer
            .get(off..off + 768)
            .ok_or(SpriteLoadError::Truncated("palette"))?;
        backend.install_palette(palette_name_for(pin.tex_format), pal);
        off += 768;
    } else {
        return Err(SpriteLoadError::WrongPaletteCount(numi as i32));
    }
    if pin.numframes < 1 {
        return Err(SpriteLoadError::InvalidNumFrames(pin.numframes));
    }

    // C: group_suffix — глобальная строка, переставляемая на каждый кадр.
    let mut group_suffix = "";
    for i in 0..pin.numframes {
        let frametype = *buffer.get(off).ok_or(SpriteLoadError::Truncated("frame type"))? as i32;
        off += 4;
        let rest = buffer.get(off..).ok_or(SpriteLoadError::Truncated("frame"))?;
        match frametype {
            0 => {
                group_suffix = "one";
                let (frame, used) = sprite_load_frame(name, is_hud, group_suffix, rest, i, tex_flags, backend)?;
                sprite.frames.push(FrameDesc::Single(frame));
                off += used;
            }
            1 => {
                group_suffix = "grp";
                let (group, used) = sprite_load_group_with_suffix(name, is_hud, group_suffix, rest, i, tex_flags, backend)?;
                sprite.frames.push(FrameDesc::Group(Box::new(group)));
                off += used;
            }
            2 => {
                group_suffix = "ang";
                let (group, used) = sprite_load_group_with_suffix(name, is_hud, group_suffix, rest, i, tex_flags, backend)?;
                sprite.frames.push(FrameDesc::Angled(Box::new(group)));
                off += used;
            }
            // C: нет default — кадр остаётся неинициализированным. Guard вместо UB.
            other => return Err(SpriteLoadError::UnknownFrameType(other)),
        }
    }
    handle.sprite = Some(sprite);
    Ok(handle)
}

/// C: `Mod_LoadMapSprite` — битмап несколькими тайлами по `MAPSPRITE_SIZE`.
/// Реальный чоппинг RGBA; загрузка/ресемпл изображения — через бэкенд.
pub fn load_map_sprite(
    name: &str,
    buffer: &[u8],
    sprite_nearest: bool,
    backend: &mut dyn SpriteTextureBackend,
) -> Result<SpriteModelHandle, SpriteLoadError> {
    let mut tex_flags = TF_IMAGE;
    if sprite_nearest {
        tex_flags |= TF_NEAREST;
    }
    let texname = format!("#{name}");
    let mut pix = backend
        .load_image(&texname, buffer, buffer.len())
        .ok_or(SpriteLoadError::BadImage)?;

    // w/h: округление вниз до кратности MAPSPRITE_SIZE, минимум сам размер.
    let round_down = |v: i32| -> i32 {
        let mut x = if v % MAPSPRITE_SIZE != 0 { v - (v % MAPSPRITE_SIZE) } else { v };
        if x < MAPSPRITE_SIZE {
            x = MAPSPRITE_SIZE;
        }
        x
    };
    let mut w = round_down(pix.width);
    let mut h = round_down(pix.height);
    backend.process_image(&mut pix, w, h);

    w = MAPSPRITE_SIZE;
    h = MAPSPRITE_SIZE;
    if w > pix.width {
        w = pix.width;
    }
    if h > pix.height {
        h = pix.height;
    }
    if w <= 0 || h <= 0 || pix.width <= 0 || pix.height <= 0 {
        return Err(SpriteLoadError::BadImage);
    }
    let numframes = (pix.width as i64 * pix.height as i64 / (w as i64 * h as i64)).max(0) as usize;

    let mut handle = SpriteModelHandle::new(name, 0);
    handle.kind = ModelKind::Sprite;
    handle.mins = [(-w / 2) as f32, (-w / 2) as f32, (-h / 2) as f32];
    handle.maxs = [(w / 2) as f32, (w / 2) as f32, (h / 2) as f32];
    handle.numframes = numframes;

    let mut sprite = SpriteModel {
        typ: AngleType::FwdParallelOriented,
        tex_format: DrawType::AlphaTest,
        maxwidth: 0,
        maxheight: 0,
        numframes,
        radius: (((w >> 1) * (w >> 1)) + ((h >> 1) * (h >> 1))) as f32 as i32
            // C: (int)sqrt(...) — trunc; здесь пересчитано ниже точно.
            ,
        facecull: FaceType::CullFront,
        synctype: SyncType::Sync,
        frames: Vec::with_capacity(numframes),
    };
    sprite.radius = (((w >> 1).pow(2) + (h >> 1).pow(2)) as f32).sqrt() as i32;

    let bpp = 4usize; // C чоппит всегда по 4 канала, независимо от pix->type.
    let mut xl: i32 = 0;
    let mut yl: i32 = 0;
    for i in 0..numframes {
        let xh = xl + w;
        let yh = yl + h;
        let mut temp = vec![0u8; (w as usize) * (h as usize) * bpp];
        // cut block from source
        for y in yl..yh {
            let src_row = ((y * pix.width + xl) as usize) * bpp;
            let dst_row = ((y - yl) * w) as usize * bpp;
            let n = (w as usize) * bpp;
            let src = pix
                .buffer
                .get(src_row..src_row + n)
                .ok_or(SpriteLoadError::Truncated("map sprite crop"))?;
            temp[dst_row..dst_row + n].copy_from_slice(src);
        }
        let tname = format!("#MAP/{name}_{}{}.spr", i / 10, i % 10);
        let img = RgbImage { width: w, height: h, buffer: temp };
        let tex = backend.load_texture_internal(&tname, &img, tex_flags);
        backend.set_texture_type(tex, TextureType::Nomip);
        sprite.frames.push(FrameDesc::Single(SpriteFrame {
            width: w,
            height: h,
            up: (h >> 1) as f32,
            left: (-(w >> 1)) as f32,
            down: ((h >> 1) - h) as f32,
            right: (w + -(w >> 1)) as f32,
            gl_texturenum: tex,
        }));
        xl += w;
        if xl >= pix.width {
            xl = 0;
            yl += h;
        }
    }
    handle.sprite = Some(sprite);
    Ok(handle)
}

/// C: `Mod_UnloadSpriteModel` → `true`, если модель была спрайтом и выгружена.
/// Квирк C сохранён: в групповой ветке освобождается `frames[i]` (внешний
/// индекс), а не `frames[j]`; индекс защищён от выхода за границы группы.
pub fn unload_sprite_model(handle: &mut SpriteModelHandle, dedicated: bool, backend: &mut dyn SpriteTextureBackend) -> bool {
    if handle.kind != ModelKind::Sprite {
        return false;
    }
    let Some(sprite) = handle.sprite.take() else {
        return false; // already freed
    };
    if !dedicated {
        for (i, desc) in sprite.frames.iter().enumerate() {
            match desc.kind() {
                FrameType::Single => {
                    if let Some(f) = desc.single_frame() {
                        backend.free_texture(f.gl_texturenum);
                    }
                }
                _ => {
                    if let Some(group) = desc.group() {
                        if group.frames.is_empty() {
                            continue;
                        }
                        // C-баг: pspritegroup->frames[i] вместо frames[j].
                        let idx = i.min(group.frames.len() - 1);
                        for _j in 0..group.frames.len() {
                            backend.free_texture(group.frames[idx].gl_texturenum);
                        }
                    }
                }
            }
        }
    }
    // C: Mem_FreePool + Q_memset(mod, 0) — здесь чистим поля (имя/флаги оставляем).
    handle.kind = ModelKind::Other;
    handle.mins = [0.0; 3];
    handle.maxs = [0.0; 3];
    handle.numframes = 0;
    true
}

// ============================ выбор кадров ============================

/// C: `Q_rint` — округление к ближайшему целому по правилам текущей
/// floating-point округления (round-to-nearest-even).
pub fn q_rint(x: f32) -> f32 {
    x.round_ties_even()
}

/// C: `targettime = time - ((int)(time / fullinterval)) * fullinterval`.
/// Guard: `fullinterval <= 0` в C — деление на ноль (загрузчик гарантирует >0).
pub fn group_target_time(time: f32, fullinterval: f32) -> f32 {
    if fullinterval <= 0.0 {
        return 0.0;
    }
    time - ((time / fullinterval) as i32) as f32 * fullinterval
}

/// C: выбор кадра группы по времени (используется в `R_GetSpriteFrame`).
pub fn group_frame_index(intervals: &[f32], time: f32) -> Option<usize> {
    if intervals.is_empty() {
        return None;
    }
    let fullinterval = intervals[intervals.len() - 1];
    let targettime = group_target_time(time, fullinterval);
    let mut i = 0usize;
    while i + 1 < intervals.len() {
        if intervals[i] > targettime {
            break;
        }
        i += 1;
    }
    // C: цикл `for(i=0; i<numframes-1; i++) if(p[i]>target) break;` —
    // без break i==numframes-1; с break i — первый превышающий.
    Some(i)
}

/// C: `(int)(Q_rint((view_yaw - yaw + 45) / 360 * 8) - 4) & 7`.
pub fn angled_frame_index(view_yaw: f32, yaw: f32) -> usize {
    ((q_rint((view_yaw - yaw + 45.0) / 360.0 * 8.0) as i32) - 4 & 7) as usize
}

/// C: `R_GetSpriteFrame`. `time` — `cl.time` (группы в C берут именно его).
pub fn get_sprite_frame<'a>(
    sprite: &'a SpriteModel,
    frame: i32,
    entity_yaw: f32,
    view_yaw: f32,
    time: f32,
) -> Option<&'a SpriteFrame> {
    let (idx, _warned) = sprite.clamp_frame(frame)?;
    let desc = sprite.frames.get(idx)?;
    match desc.kind() {
        FrameType::Single => desc.single_frame(),
        FrameType::Group => {
            let group = desc.group()?;
            let gi = group_frame_index(&group.intervals, time)?;
            group.frames.get(gi)
        }
        FrameType::Angled => {
            let group = desc.group()?;
            let ai = angled_frame_index(view_yaw, entity_yaw);
            group.frames.get(ai).or_else(|| group.frames.first())
        }
    }
}

/// dedup: подмножество `cl_entity_t.latched` (prevblending/prevanimtime).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LatchedState {
    pub prevblending: [i32; 2],
    pub prevanimtime: f32,
}
impl Default for LatchedState {
    fn default() -> Self {
        Self { prevblending: [0, 0], prevanimtime: 0.0 }
    }
}

/// dedup: подмножество `cl_entity_t` + `entity_state_t`, используемое спрайтами.
#[derive(Debug, Clone, PartialEq)]
pub struct SpriteEntityState {
    pub origin: Vec3,
    pub angles: Vec3,
    pub frame: f32,
    pub framerate: f32,
    pub scale: f32,
    pub renderamt: i32,
    pub rendercolor: [u8; 3],
    pub rendermode: i32,
    pub renderfx: i32,
    pub effects: u32,
    pub aiment: i32,
    pub movetype: i32,
    pub body: i32,
}
impl Default for SpriteEntityState {
    fn default() -> Self {
        Self {
            origin: [0.0; 3],
            angles: [0.0; 3],
            frame: 0.0,
            framerate: 0.0,
            scale: 1.0,
            renderamt: 255,
            rendercolor: [255, 255, 255],
            rendermode: K_RENDER_NORMAL,
            renderfx: 0,
            effects: 0,
            aiment: 0,
            movetype: 0,
            body: 0,
        }
    }
}

/// Вход интерполяции: `r_sprite_lerping`, `RI.refdef.time/viewangles[YAW]`.
#[derive(Debug, Clone, Copy)]
pub struct InterpContext {
    pub lerping_enabled: bool,
    pub time: f32,
    pub view_yaw: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct InterpResult<'a> {
    pub old_frame: &'a SpriteFrame,
    pub cur_frame: &'a SpriteFrame,
    pub lerp_frac: f32,
}

fn desc_is_kind(sprite: &SpriteModel, idx: i32, kind: FrameType) -> bool {
    if idx < 0 || idx as usize >= sprite.frames.len() {
        return false;
    }
    sprite.frames[idx as usize].kind() == kind
}

/// C: `R_GetSpriteFrameInterpolant` — дословная логика трёх веток
/// (включая каскад сброса `lerpFrac` в Single/Angled и `j=i` без интерполяции
/// в Group). Единственные отклонения — guards против C-UB при отрицательных
/// индексах/пустых группах.
pub fn get_sprite_frame_interpolant<'a>(
    sprite: &'a SpriteModel,
    ent: &SpriteEntityState,
    latched: &mut LatchedState,
    ctx: &InterpContext,
) -> Option<InterpResult<'a>> {
    let mut frame_i = ent.frame as i32;
    let mut lerp_frac: f32 = 1.0;
    let do_interp = ctx.lerping_enabled && (ent.effects & EF_NOINTERP) == 0;

    let (frame_idx, _warned) = sprite.clamp_frame(frame_i)?;
    frame_i = frame_idx as i32;
    let desc = sprite.frames.get(frame_idx)?;

    match desc.kind() {
        FrameType::Single => {
            if do_interp {
                if latched.prevblending[0] >= sprite.frames.len() as i32
                    || latched.prevblending[0] < 0
                    || !desc_is_kind(sprite, latched.prevblending[0], FrameType::Single)
                {
                    latched.prevblending = [frame_i, frame_i];
                    latched.prevanimtime = ctx.time;
                    lerp_frac = 1.0;
                }
                if latched.prevanimtime < ctx.time {
                    if frame_i != latched.prevblending[1] {
                        latched.prevblending[0] = latched.prevblending[1];
                        latched.prevblending[1] = frame_i;
                        latched.prevanimtime = ctx.time;
                        lerp_frac = 0.0;
                    } else {
                        lerp_frac = (ctx.time - latched.prevanimtime) * 10.0;
                    }
                } else {
                    latched.prevblending = [frame_i, frame_i];
                    latched.prevanimtime = ctx.time;
                    lerp_frac = 0.0;
                }
            } else {
                latched.prevblending = [frame_i, frame_i];
                lerp_frac = 1.0;
            }
            if latched.prevblending[0] >= sprite.frames.len() as i32 || latched.prevblending[0] < 0 {
                latched.prevblending = [frame_i, frame_i];
                latched.prevanimtime = ctx.time;
                lerp_frac = 0.0;
            }
            let old = sprite.frames[latched.prevblending[0] as usize].single_frame()?;
            let cur = desc.single_frame()?;
            Some(InterpResult { old_frame: old, cur_frame: cur, lerp_frac })
        }
        FrameType::Group => {
            let group = desc.group()?;
            let intervals = &group.intervals;
            if intervals.is_empty() || group.frames.is_empty() {
                return None;
            }
            let numframes = intervals.len();
            let fullinterval = intervals[numframes - 1];
            // C: pintervals[1]-pintervals[0] (OOB при numframes==1 — guard).
            let mut jinterval = if numframes >= 2 {
                intervals[1] - intervals[0]
            } else {
                fullinterval
            };
            let targettime = group_target_time(ctx.time, fullinterval);
            let mut jtime: f32 = 0.0;
            let mut i: usize = 0;
            let mut j: usize = numframes - 1;
            while i < numframes - 1 {
                if intervals[i] > targettime {
                    break;
                }
                j = i;
                jinterval = intervals[i] - jtime;
                jtime = intervals[i];
                i += 1;
            }
            if i >= group.frames.len() {
                i = group.frames.len() - 1;
            }
            if j >= group.frames.len() {
                j = group.frames.len() - 1;
            }
            if do_interp {
                lerp_frac = if jinterval != 0.0 {
                    (targettime - jtime) / jinterval
                } else {
                    0.0 // guard деления на ноль (C: LordHavoc-комментарий про замер)
                };
            } else {
                j = i;
            }
            Some(InterpResult {
                old_frame: &group.frames[j],
                cur_frame: &group.frames[i],
                lerp_frac,
            })
        }
        FrameType::Angled => {
            let yaw = ent.angles[YAW];
            let angleframe = angled_frame_index(ctx.view_yaw, yaw);
            if do_interp {
                if latched.prevblending[0] >= sprite.frames.len() as i32
                    || latched.prevblending[0] < 0
                    || !desc_is_kind(sprite, latched.prevblending[0], FrameType::Angled)
                {
                    latched.prevblending = [frame_i, frame_i];
                    latched.prevanimtime = ctx.time;
                    lerp_frac = 1.0;
                }
                if latched.prevanimtime < ctx.time {
                    if frame_i != latched.prevblending[1] {
                        latched.prevblending[0] = latched.prevblending[1];
                        latched.prevblending[1] = frame_i;
                        latched.prevanimtime = ctx.time;
                        lerp_frac = 0.0;
                    } else {
                        lerp_frac = (ctx.time - latched.prevanimtime) * ent.framerate;
                    }
                } else {
                    latched.prevblending = [frame_i, frame_i];
                    latched.prevanimtime = ctx.time;
                    lerp_frac = 0.0;
                }
            } else {
                latched.prevblending = [frame_i, frame_i];
                lerp_frac = 1.0;
            }
            // C: старый кадр берётся из группы prevblending[0] тем же angleframe.
            let old_idx = latched.prevblending[0];
            let old_desc = if desc_is_kind(sprite, old_idx, FrameType::Angled) {
                &sprite.frames[old_idx as usize]
            } else {
                desc // guard: в C prevblending[0] тут обязан быть Angled
            };
            let old_group = old_desc.group()?;
            let cur_group = desc.group()?;
            let old_frame = old_group
                .frames
                .get(angleframe)
                .or_else(|| old_group.frames.first())?;
            let cur_frame = cur_group
                .frames
                .get(angleframe)
                .or_else(|| cur_group.frames.first())?;
            Some(InterpResult { old_frame, cur_frame, lerp_frac })
        }
    }
}

// ============================ BBox / cull ============================

/// Результат `R_SpriteComputeBBox` (`sprite_mins/sprite_maxs/sprite_radius` в C — статики).
#[derive(Debug, Clone, PartialEq)]
pub struct SpriteBBox {
    pub corners: [Vec3; 8],
    pub mins: Vec3,
    pub maxs: Vec3,
    pub radius: f32,
}

/// C: `R_SpriteComputeBBox`. Порядок углов дословный: бит `i&1/2/4` выбирает mins.
/// `scale<=0 → 1.0` как в C (`if scale > 0`).
pub fn sprite_compute_bbox(mins: Vec3, maxs: Vec3, ent_scale: f32) -> SpriteBBox {
    let mut corners = [[0.0f32; 3]; 8];
    for i in 0..8 {
        corners[i] = [
            if i & 1 != 0 { mins[0] } else { maxs[0] },
            if i & 2 != 0 { mins[1] } else { maxs[1] },
            if i & 4 != 0 { mins[2] } else { maxs[2] },
        ];
    }
    let scale = if ent_scale > 0.0 { ent_scale } else { 1.0 };
    SpriteBBox {
        corners,
        mins,
        maxs,
        radius: radius_from_bounds(mins, maxs) * scale,
    }
}

/// C: `R_CullSpriteModel`. `cull_model` — `R_CullModel` (dedup-колбэк движка).
pub fn cull_sprite_model(
    handle: &SpriteModelHandle,
    ent_scale: f32,
    is_viewent: bool,
    lefthand: i32,
    origin: Vec3,
    cull_model: &dyn Fn(Vec3, Vec3, Vec3, f32) -> bool,
) -> bool {
    if handle.sprite.is_none() {
        return true; // !e->model->cache.data
    }
    if is_viewent && lefthand >= 2 {
        return true;
    }
    let bbox = sprite_compute_bbox(handle.mins, handle.maxs, ent_scale);
    cull_model(origin, bbox.mins, bbox.maxs, bbox.radius)
}

// ============================ glow ============================

/// Контекст glow-расчётов (`RI.vieworg`, `RP_NORMALPASS`, `r_flaresize`).
pub struct GlowContext<'a> {
    pub view_org: Vec3,
    pub normal_pass: bool,
    /// `CL_TraceLine(...).fraction`.
    pub trace_fraction: &'a dyn Fn(Vec3, Vec3) -> f32,
    pub flare_size: f32,
}

/// C: `R_GlowSightDistance` (`-1` = перекрыт стеной ближе 8 единиц).
pub fn glow_sight_distance(glow_origin: Vec3, ctx: &GlowContext) -> f32 {
    let glow_dist = vec_sub(glow_origin, ctx.view_org);
    let dist = vec_length(glow_dist);
    if ctx.normal_pass {
        let fraction = (ctx.trace_fraction)(ctx.view_org, glow_origin);
        if (1.0 - fraction) * dist > 8.0 {
            return -1.0;
        }
    }
    dist
}

/// C: `R_SpriteGlowBlend`. Возвращает brightness; `*pscale` — выходной масштаб
/// (для `kRenderFxNoDissipation` не трогается, как в C).
pub fn sprite_glow_blend(
    origin: Vec3,
    rendermode: i32,
    renderfx: i32,
    alpha: i32,
    pscale: &mut f32,
    ctx: &GlowContext,
) -> f32 {
    let dist = glow_sight_distance(origin, ctx);
    if dist <= 0.0 {
        return 0.0; // occluded
    }
    if renderfx == K_RENDER_FX_NO_DISSIPATION {
        return alpha as f32 * (1.0 / 255.0);
    }
    *pscale = 0.0; // variable sized glow
    let brightness = bound_f(0.01, GLARE_FALLOFF / (dist * dist), 1.0);
    if rendermode != K_RENDER_WORLD_GLOW {
        // make the glow fixed size in screen space, considering scale.
        // C: pscale только что обнулён, поэтому `if(*pscale==0) *pscale=1` — всегда.
        if *pscale == 0.0 {
            *pscale = 1.0;
        }
        *pscale *= dist * (1.0 / bound_f(100.0, ctx.flare_size, 300.0));
    }
    brightness
}

/// Контекст окклюзии (`RI.params`, viewport, `TriWorldToScreen`).
pub struct OcclusionContext<'a> {
    pub mirror_view: bool,
    pub viewport: [f32; 4],
    pub world_to_screen: &'a dyn Fn(Vec3) -> Vec3,
    pub glow: &'a GlowContext<'a>,
    pub is_viewent: bool,
    pub lefthand: i32,
    pub cull_model: &'a dyn Fn(Vec3, Vec3, Vec3, f32) -> bool,
}

/// C: `R_SpriteOccluded`. Мутирует `*alpha`/`*pscale` как C (`int *= float` — trunc).
pub fn sprite_occluded(
    ent: &SpriteEntityState,
    handle: &SpriteModelHandle,
    origin: Vec3,
    alpha: &mut i32,
    pscale: &mut f32,
    ctx: &OcclusionContext,
) -> bool {
    if ent.rendermode == K_RENDER_GLOW || ent.rendermode == K_RENDER_WORLD_GLOW {
        let mut blend: f32 = 1.0;
        if (ent.effects & EF_NOREFLECT) != 0 && ctx.mirror_view {
            return true;
        }
        if (ent.effects & EF_REFLECTONLY) != 0 && !ctx.mirror_view {
            return true;
        }
        let v = (ctx.world_to_screen)(origin);
        let vp = ctx.viewport;
        if v[0] < vp[0] || v[0] > vp[0] + vp[2] {
            return true; // do scissor
        }
        if v[1] < vp[1] || v[1] > vp[1] + vp[3] {
            return true; // do scissor
        }
        blend *= sprite_glow_blend(origin, ent.rendermode, ent.renderfx, *alpha, pscale, ctx.glow);
        *alpha = (*alpha as f32 * blend) as i32;
        if blend <= 0.01 {
            return true; // faded
        }
    } else if cull_sprite_model(handle, ent.scale, ctx.is_viewent, ctx.lefthand, origin, ctx.cull_model) {
        return true;
    }
    false
}

// ============================ ориентация / квады (REAL) ============================

/// dedup: `RI.vforward/vright/vup` + `RI.vieworg`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewBasis {
    pub forward: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    pub org: Vec3,
}
impl Default for ViewBasis {
    fn default() -> Self {
        Self {
            forward: [1.0, 0.0, 0.0],
            right: [0.0, -1.0, 0.0],
            up: [0.0, 0.0, 1.0],
            org: [0.0; 3],
        }
    }
}

/// C: автоматический roll для параллельных спрайтов в `R_DrawSpriteModel`.
pub fn effective_angle_type(typ: AngleType, roll: f32) -> AngleType {
    if roll != 0.0 && typ == AngleType::FwdParallel {
        AngleType::FwdParallelOriented
    } else {
        typ
    }
}

/// Результат ориентации: сдвинутый origin + оси квада.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpriteOrientation {
    pub origin: Vec3,
    pub right: Vec3,
    pub up: Vec3,
}

/// C: switch ориентации в `R_DrawSpriteModel`.
/// `None` — `SPR_FWD_PARALLEL_UPRIGHT` при почти вертикальном взгляде (C: `return`).
pub fn compute_sprite_orientation(
    typ: AngleType,
    ent_angles: Vec3,
    origin: Vec3,
    view: &ViewBasis,
) -> Option<SpriteOrientation> {
    match typ {
        AngleType::Oriented => {
            let (mut forward, right, up) = angle_vectors(ent_angles);
            forward = vec_scale(forward, 0.01); // to avoid z-fighting
            Some(SpriteOrientation {
                origin: vec_sub(origin, forward),
                right,
                up,
            })
        }
        AngleType::FacingUpright => {
            let right = vec_normalize([
                origin[1] - view.org[1],
                -(origin[0] - view.org[0]),
                0.0,
            ]);
            Some(SpriteOrientation { origin, right, up: [0.0, 0.0, 1.0] })
        }
        AngleType::FwdParallelUpright => {
            let dot = view.forward[2];
            if dot > COS_1_DEG || dot < -COS_1_DEG {
                return None; // invisible
            }
            let right = vec_normalize([view.forward[1], -view.forward[0], 0.0]);
            Some(SpriteOrientation { origin, right, up: [0.0, 0.0, 1.0] })
        }
        AngleType::FwdParallelOriented => {
            let angle = ent_angles[ROLL] * (core::f32::consts::PI * 2.0 / 360.0);
            let (sr, cr) = sin_cos(angle);
            let mut right = [0.0f32; 3];
            let mut up = [0.0f32; 3];
            for i in 0..3 {
                right[i] = view.right[i] * cr + view.up[i] * sr;
                up[i] = view.right[i] * -sr + view.up[i] * cr;
            }
            Some(SpriteOrientation { origin, right, up })
        }
        // SPR_FWD_PARALLEL / default
        _ => Some(SpriteOrientation { origin, right: view.right, up: view.up }),
    }
}

/// Одна вершина квада с UV (как `pglTexCoord2f` + `pglVertex3fv` в C).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpriteVertex {
    pub pos: Vec3,
    pub uv: [f32; 2],
}

/// Готовый квад спрайта: вершины (порядок как в C), текстура и цвет.
#[derive(Debug, Clone, PartialEq)]
pub struct SpriteQuad {
    pub vertices: [SpriteVertex; 4],
    pub texture: i32,
    pub color: [f32; 4],
    /// Вторая отрисовка белой текстурой с `color2` (`'lightmap'` в C).
    pub lightmap_pass: bool,
}

/// C: `R_DrawSpriteQuad` — настоящая геометрия:
/// порядок `(0,1) down/left, (0,0) up/left, (1,0) up/right, (1,1) down/right`.
/// Счётчик `r_stats.c_sprite_polys` в C — на стороне вызывающего.
pub fn sprite_quad(
    frame: &SpriteFrame,
    org: Vec3,
    v_right: Vec3,
    v_up: Vec3,
    scale: f32,
    color: [f32; 4],
    lightmap_pass: bool,
) -> SpriteQuad {
    let pt = |up_extent: f32, right_extent: f32| -> Vec3 {
        // VectorMA(org, up*scale, v_up, p); VectorMA(p, right*scale, v_right, p)
        let p = vec_ma(org, up_extent * scale, v_up);
        vec_ma(p, right_extent * scale, v_right)
    };
    SpriteQuad {
        vertices: [
            SpriteVertex { pos: pt(frame.down, frame.left), uv: [0.0, 1.0] },
            SpriteVertex { pos: pt(frame.up, frame.left), uv: [0.0, 0.0] },
            SpriteVertex { pos: pt(frame.up, frame.right), uv: [1.0, 0.0] },
            SpriteVertex { pos: pt(frame.down, frame.right), uv: [1.0, 1.0] },
        ],
        texture: frame.gl_texturenum,
        color,
        lightmap_pass,
    }
}

// ============================ отрисовка модели ============================

/// dedup: подмножество `cl_entity_t` родителя для movewith.
#[derive(Debug, Clone, PartialEq)]
pub struct ParentSpriteInfo {
    pub origin: Vec3,
    pub has_model: bool,
    pub is_studio: bool,
    pub attachments: Vec<Vec3>,
}

/// C: блок movewith в начале `R_DrawSpriteModel` (origin сущности или родителя,
/// studio-attachment по `bound(1, body, MAXSTUDIOATTACHMENTS)`).
pub fn resolve_sprite_origin(ent: &SpriteEntityState, parent: Option<&ParentSpriteInfo>) -> Vec3 {
    let mut origin = ent.origin;
    if ent.aiment > 0 && ent.movetype == MOVETYPE_FOLLOW {
        if let Some(parent) = parent {
            if parent.has_model {
                if parent.is_studio && ent.body > 0 {
                    let num = bound_i(1, ent.body, MAXSTUDIOATTACHMENTS);
                    let idx = (num - 1) as usize;
                    if let Some(att) = parent.attachments.get(idx) {
                        origin = *att;
                    } else {
                        origin = parent.origin; // guard: в C attachment[num-1] без проверки
                    }
                } else {
                    origin = parent.origin;
                }
            }
        }
    }
    origin
}

/// C: `R_SpriteHasLightmap`.
pub fn sprite_has_lightmap(
    lighting_enabled: bool,
    tex_format: DrawType,
    effects: u32,
    renderamt: i32,
    rendermode: i32,
) -> bool {
    if !lighting_enabled {
        return false;
    }
    if tex_format != DrawType::AlphaTest {
        return false;
    }
    if effects & EF_FULLBRIGHT != 0 {
        return false;
    }
    if renderamt <= 127 {
        return false;
    }
    match rendermode {
        K_RENDER_NORMAL | K_RENDER_TRANS_ALPHA | K_RENDER_TRANS_TEXTURE => true,
        _ => false,
    }
}

/// Смешивание/состояние GL — чистая часть switch'ей в `R_DrawSpriteModel`
/// (реальные `pgl*` вызовы — [`RealSpriteGl`] по этому плану).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlendMode {
    /// `GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA`
    SrcAlpha,
    /// `GL_SRC_ALPHA, GL_ONE` (+ `pglDisable(GL_FOG)`)
    Additive,
    /// blend выключен (`kRenderNormal` без `SPR_INDEXALPHA`)
    Disabled,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpriteGlPlan {
    pub blend: BlendMode,
    pub alpha_test_enabled: bool,
    pub fog_disabled: bool,
    pub depth_test_disabled: bool,
    pub face_cull_none: bool,
}

pub fn sprite_gl_plan(rendermode: i32, tex_format: DrawType, facecull: FaceType) -> SpriteGlPlan {
    let (blend, fog_disabled) = match rendermode {
        K_RENDER_TRANS_ALPHA | K_RENDER_TRANS_COLOR | K_RENDER_TRANS_TEXTURE => (BlendMode::SrcAlpha, false),
        K_RENDER_GLOW | K_RENDER_TRANS_ADD | K_RENDER_WORLD_GLOW => (BlendMode::Additive, true),
        // kRenderNormal / default
        _ => {
            if tex_format == DrawType::IndexAlpha {
                (BlendMode::SrcAlpha, false)
            } else {
                (BlendMode::Disabled, false)
            }
        }
    };
    SpriteGlPlan {
        blend,
        alpha_test_enabled: tex_format == DrawType::AlphaTest && rendermode != K_RENDER_TRANS_ADD,
        fog_disabled,
        depth_test_disabled: rendermode == K_RENDER_GLOW || rendermode == K_RENDER_WORLD_GLOW,
        face_cull_none: facecull == FaceType::CullNone,
    }
}

/// Контекст отрисовки (`RI`, провайдеры трейса/света/окклюзии).
pub struct SpriteDrawContext<'a> {
    /// `RI.params & RP_ENVVIEW` → ранний выход.
    pub env_view: bool,
    pub view: ViewBasis,
    /// `RI.refdef.time` (интерполяция) и `cl.time` для групп берутся тоже отсюда —
    /// в C это разные часы; для группы `R_GetSpriteFrame` вызывающий передаёт
    /// свой `time` через поле ниже.
    pub time: f32,
    /// Время для `R_GetSpriteFrame` групповой ветки (`cl.time` в C).
    pub cl_time: f32,
    pub view_yaw: f32,
    pub lerping_enabled: bool,
    pub lighting_enabled: bool,
    pub occlusion: &'a OcclusionContext<'a>,
    /// C: `R_LightForPoint(origin, &lightColor, invLight, ...) -> color24`.
    pub light_for_point: &'a dyn Fn(Vec3, bool) -> [u8; 3],
    /// C: `tr.whiteTexture`.
    pub white_texture: i32,
    pub parent: Option<&'a ParentSpriteInfo>,
}

/// Результат отрисовки: квады + план GL-состояния (исполняется через
/// [`emit_sprite_quads`] в [`SpriteGlRenderer`], напр. [`RealSpriteGl`]).
#[derive(Debug, Clone, PartialEq)]
pub struct SpriteDrawResult {
    pub quads: Vec<SpriteQuad>,
    pub gl_plan: SpriteGlPlan,
    pub origin: Vec3,
    /// Финальная альфа после glow-окклюзии (`*alpha` в C).
    pub alpha: i32,
    pub scale: f32,
    pub lerp_frac: f32,
    pub has_lightmap: bool,
    /// `SPR_FWD_PARALLEL_UPRIGHT` почти вертикально: C делает `return`
    /// (квадов нет, GL-состояние в C при этом не сбрасывается — квирк сохранён
    /// только в виде флага, вызовов GL здесь нет).
    pub invisible_upright: bool,
    /// C: `r_stats.c_sprite_models_drawn`.
    pub sprite_models_drawn: u32,
    /// C: `r_stats.c_sprite_polys` (включая lightmap-квад).
    pub sprite_polys: u32,
}

/// C: `R_DrawSpriteModel` (без GL: возвращает квады и план состояния).
/// `None` — env-view или окклюзия (C: `return` до `c_sprite_models_drawn++`).
pub fn draw_sprite_model(
    ent: &SpriteEntityState,
    handle: &SpriteModelHandle,
    latched: &mut LatchedState,
    ctx: &SpriteDrawContext,
) -> Option<SpriteDrawResult> {
    if ctx.env_view {
        return None;
    }
    let sprite = handle.sprite.as_ref()?;
    let origin0 = resolve_sprite_origin(ent, ctx.parent);

    let mut alpha = ent.renderamt;
    let mut scale = ent.scale;
    if sprite_occluded(ent, handle, origin0, &mut alpha, &mut scale, ctx.occlusion) {
        return None; // sprite culled
    }

    let gl_plan = sprite_gl_plan(ent.rendermode, sprite.tex_format, sprite.facecull);

    // all sprites can have color
    let color = [
        ent.rendercolor[0] as f32 * (1.0 / 255.0),
        ent.rendercolor[1] as f32 * (1.0 / 255.0),
        ent.rendercolor[2] as f32 * (1.0 / 255.0),
    ];

    let has_lightmap = sprite_has_lightmap(ctx.lighting_enabled, sprite.tex_format, ent.effects, ent.renderamt, ent.rendermode);
    let mut color2 = [0.0f32; 3];
    if has_lightmap {
        let inv_light = ent.effects & EF_INVLIGHT != 0;
        let lc = (ctx.light_for_point)(origin0, inv_light);
        color2 = [
            lc[0] as f32 * (1.0 / 255.0),
            lc[1] as f32 * (1.0 / 255.0),
            lc[2] as f32 * (1.0 / 255.0),
        ];
    }

    let mut lerp: f32 = 1.0;
    let (old_frame, frame): (&SpriteFrame, &SpriteFrame) =
        if ent.rendermode == K_RENDER_NORMAL || ent.rendermode == K_RENDER_TRANS_ALPHA {
            let f = get_sprite_frame(sprite, ent.frame as i32, ent.angles[YAW], ctx.view_yaw, ctx.cl_time)?;
            (f, f)
        } else {
            let ictx = InterpContext {
                lerping_enabled: ctx.lerping_enabled,
                time: ctx.time,
                view_yaw: ctx.view_yaw,
            };
            let r = get_sprite_frame_interpolant(sprite, ent, latched, &ictx)?;
            lerp = r.lerp_frac;
            (r.old_frame, r.cur_frame)
        };

    let typ = effective_angle_type(sprite.typ, ent.angles[ROLL]);
    let Some(orient) = compute_sprite_orientation(typ, ent.angles, origin0, &ctx.view) else {
        // C: return до любого квада (и до сброса GL-состояния).
        return Some(SpriteDrawResult {
            quads: Vec::new(),
            gl_plan,
            origin: origin0,
            alpha,
            scale,
            lerp_frac: lerp,
            has_lightmap,
            invisible_upright: true,
            sprite_models_drawn: 1,
            sprite_polys: 0,
        });
    };
    let origin = orient.origin;

    let fl_alpha = alpha as f32 * (1.0 / 255.0);
    let mut quads: Vec<SpriteQuad> = Vec::new();

    if core::ptr::eq(old_frame, frame) {
        quads.push(sprite_quad(
            frame,
            origin,
            orient.right,
            orient.up,
            scale,
            [color[0], color[1], color[2], fl_alpha],
            false,
        ));
    } else {
        lerp = bound_f(0.0, lerp, 1.0);
        let ilerp = 1.0 - lerp;
        if ilerp != 0.0 {
            quads.push(sprite_quad(
                old_frame,
                origin,
                orient.right,
                orient.up,
                scale,
                [color[0], color[1], color[2], fl_alpha * ilerp],
                false,
            ));
        }
        if lerp != 0.0 {
            quads.push(sprite_quad(
                frame,
                origin,
                orient.right,
                orient.up,
                scale,
                [color[0], color[1], color[2], fl_alpha * lerp],
                false,
            ));
        }
    }

    // draw the sprite 'lightmap' :-)
    if has_lightmap {
        let mut q = sprite_quad(
            frame,
            origin,
            orient.right,
            orient.up,
            scale,
            [color2[0], color2[1], color2[2], fl_alpha],
            true,
        );
        q.texture = ctx.white_texture;
        quads.push(q);
    }

    let sprite_polys = quads.len() as u32;
    Some(SpriteDrawResult {
        quads,
        gl_plan,
        origin,
        alpha,
        scale,
        lerp_frac: lerp,
        has_lightmap,
        invisible_upright: false,
        sprite_models_drawn: 1,
        sprite_polys,
    })
}

// ============================ GL рендерер (RealGl-стиль) ============================

/// GL-исполнитель плана. Дефолтные реализации нейтральны (no-op): их может
/// переопределить любой бэкенд, а конкретный настоящий исполнитель —
/// [`RealSpriteGl`] поверх libGL — повторяет `pgl*`-вызовы оригинала
/// (`pglBegin(GL_QUADS)`, `pglTexCoord2f`, `pglVertex3fv`, blend/alpha/depth/
/// fog/cull состояния, финальный сброс цвета и `GL_REPLACE`) по [`SpriteGlPlan`].
pub trait SpriteGlRenderer {
    fn begin_sprite(&mut self, _plan: &SpriteGlPlan) {}
    fn draw_quad(&mut self, _quad: &SpriteQuad) {}
    fn finish_sprite(&mut self, _plan: &SpriteGlPlan) {}
}

/// Тип GLenum/enum-совместимых констант ниже.
pub type GlEnum = u32;

/// C/GL: `GL_QUADS` (`R_DrawSpriteQuad`).
pub const GL_QUADS: GlEnum = 0x0007;
pub const GL_ZERO: GlEnum = 0;
pub const GL_ONE: GlEnum = 1;
pub const GL_NONE: GlEnum = 0;
pub const GL_SRC_COLOR: GlEnum = 0x0300;
pub const GL_SRC_ALPHA: GlEnum = 0x0302;
pub const GL_ONE_MINUS_SRC_ALPHA: GlEnum = 0x0303;
pub const GL_FRONT: GlEnum = 0x0404;
/// C/GL: `GL_GREATER` (alpha-функция спрайтов с `SPR_ALPHTEST`).
pub const GL_GREATER: GlEnum = 0x0204;
pub const GL_GEQUAL: GlEnum = 0x0206;
pub const GL_EQUAL: GlEnum = 0x0202;
pub const GL_LEQUAL: GlEnum = 0x0203;
pub const GL_DEPTH_TEST: GlEnum = 0x0B71;
pub const GL_ALPHA_TEST: GlEnum = 0x0BC0;
pub const GL_BLEND: GlEnum = 0x0BE2;
pub const GL_FOG: GlEnum = 0x0BD6;
pub const GL_TEXTURE_ENV: GlEnum = 0x2400;
pub const GL_TEXTURE_ENV_MODE: GlEnum = 0x2200;
pub const GL_TEXTURE_2D: GlEnum = 0x0DE1;
pub const GL_MODULATE: GlEnum = 0x2100;
pub const GL_REPLACE: GlEnum = 0x1E01;

// Подмножество OpenGL 1.x для спрайтов, объявлено вручную; линкуется
// системная libGL, внешних крейтов нет. Контекст крейт НЕ создаёт и не
// требует: вызовы идут в текущий контекст интегратора (как pgl* в C).
#[link(name = "GL")]
extern "C" {
    fn glEnable(cap: GlEnum);
    fn glDisable(cap: GlEnum);
    fn glAlphaFunc(func: GlEnum, reference: f32);
    fn glBlendFunc(src: GlEnum, dst: GlEnum);
    fn glTexEnvi(target: GlEnum, pname: GlEnum, param: GlEnum);
    fn glColor4f(r: f32, g: f32, b: f32, a: f32);
    fn glColor4ub(r: u8, g: u8, b: u8, a: u8);
    fn glBegin(mode: GlEnum);
    fn glEnd();
    fn glTexCoord2f(s: f32, t: f32);
    fn glVertex3fv(vertices: *const f32);
    fn glBindTexture(target: GlEnum, texture: u32);
    fn glDepthFunc(func: GlEnum);
    fn glDepthMask(mask: u8); // GLboolean
    fn glCullFace(mode: GlEnum);
    fn glGetError() -> GlEnum;
}

/// Одна GL-команда, записанная [`RealSpriteGl`] (в обоих режимах — как
/// зеркальный лог; в Recording-режиме это всё, что происходит).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SpriteGlCommand {
    Enable(GlEnum),
    Disable(GlEnum),
    AlphaFunc(GlEnum, f32),
    BlendFunc(GlEnum, GlEnum),
    TexEnvi(GlEnum, GlEnum, GlEnum),
    Color4f(f32, f32, f32, f32),
    Color4ub(u8, u8, u8, u8),
    Begin(GlEnum),
    End,
    TexCoord2f(f32, f32),
    Vertex3fv([f32; 3]),
    BindTexture(GlEnum, u32),
    DepthFunc(GlEnum),
    DepthMask(bool),
    CullFace(GlEnum),
}

/// Real — вызовы уходят в libGL (нужен текущий GL-контекст интегратора);
/// Recording — только запись в `commands` (тесты без контекста).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpriteGlMode {
    Real,
    Recording,
}

/// Настоящий GL-исполнитель [`SpriteGlRenderer`] поверх libGL: `begin_sprite`
/// выставляет состояние по [`SpriteGlPlan`] точно как `R_DrawSpriteModel`
/// (alpha-test `GL_GREATER,0.0`; glow — depth off; blend по rendermode,
/// additive — fog off; `GL_MODULATE`; facecull-none — `GL_Cull(GL_NONE)`),
/// `draw_quad` повторяет `R_DrawSpriteQuad` (`GL_Bind`+цвет+
/// `pglBegin(GL_QUADS)`+4×(texcoord,vertex)+`pglEnd`, lightmap-пасс — со
/// своим blend-состоянием), `finish_sprite` — как финал C (cull-front,
/// depth/alpha/blend restore, `GL_LEQUAL`, `GL_REPLACE`, белый цвет, fog при
/// включённом у интегратора). Контекст не создаётся.
#[derive(Debug)]
pub struct RealSpriteGl {
    mode: SpriteGlMode,
    pub commands: Vec<SpriteGlCommand>,
    /// C: `glState.drawTrans` (lightmap `DepthMask` + финальный fog).
    pub draw_trans: bool,
    /// C: `RI.fogEnabled` (финальное `pglEnable(GL_FOG)` в `finish_sprite`).
    pub fog_enabled: bool,
    lightmap_active: bool,
}

impl Default for RealSpriteGl {
    fn default() -> Self {
        Self::new()
    }
}

impl RealSpriteGl {
    /// Real-режим: GL-вызовы идут в libGL текущий контекст интегратора.
    pub fn new() -> Self {
        Self {
            mode: SpriteGlMode::Real,
            commands: Vec::new(),
            draw_trans: false,
            fog_enabled: false,
            lightmap_active: false,
        }
    }

    /// Recording-режим: libGL не вызывается, команды только пишутся в `commands`.
    pub fn recording() -> Self {
        Self { mode: SpriteGlMode::Recording, ..Self::new() }
    }

    pub fn is_real(&self) -> bool {
        self.mode == SpriteGlMode::Real
    }

    /// `glGetError()` текущего контекста (GL_NO_ERROR = 0); в Recording — 0.
    pub fn get_error(&self) -> GlEnum {
        if self.is_real() {
            unsafe { glGetError() }
        } else {
            0
        }
    }

    fn dispatch(&mut self, cmd: SpriteGlCommand) {
        self.commands.push(cmd);
        if !self.is_real() {
            return;
        }
        unsafe {
            match cmd {
                SpriteGlCommand::Enable(c) => glEnable(c),
                SpriteGlCommand::Disable(c) => glDisable(c),
                SpriteGlCommand::AlphaFunc(f, r) => glAlphaFunc(f, r),
                SpriteGlCommand::BlendFunc(s, d) => glBlendFunc(s, d),
                SpriteGlCommand::TexEnvi(t, p, v) => glTexEnvi(t, p, v),
                SpriteGlCommand::Color4f(r, g, b, a) => glColor4f(r, g, b, a),
                SpriteGlCommand::Color4ub(r, g, b, a) => glColor4ub(r, g, b, a),
                SpriteGlCommand::Begin(m) => glBegin(m),
                SpriteGlCommand::End => glEnd(),
                SpriteGlCommand::TexCoord2f(s, t) => glTexCoord2f(s, t),
                SpriteGlCommand::Vertex3fv(v) => glVertex3fv(v.as_ptr()),
                SpriteGlCommand::BindTexture(t, tex) => glBindTexture(t, tex),
                SpriteGlCommand::DepthFunc(f) => glDepthFunc(f),
                SpriteGlCommand::DepthMask(m) => glDepthMask(m as u8),
                SpriteGlCommand::CullFace(m) => glCullFace(m),
            }
        }
    }
}

impl SpriteGlRenderer for RealSpriteGl {
    fn begin_sprite(&mut self, plan: &SpriteGlPlan) {
        // C: SPR_ALPHTEST && rendermode != kRenderTransAdd (уже свёрнуто в plan)
        if plan.alpha_test_enabled {
            self.dispatch(SpriteGlCommand::Enable(GL_ALPHA_TEST));
            self.dispatch(SpriteGlCommand::AlphaFunc(GL_GREATER, 0.0));
        }
        if plan.depth_test_disabled {
            self.dispatch(SpriteGlCommand::Disable(GL_DEPTH_TEST));
        }
        match plan.blend {
            BlendMode::SrcAlpha => {
                self.dispatch(SpriteGlCommand::Enable(GL_BLEND));
                self.dispatch(SpriteGlCommand::BlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA));
            }
            BlendMode::Additive => {
                self.dispatch(SpriteGlCommand::Disable(GL_FOG));
                self.dispatch(SpriteGlCommand::Enable(GL_BLEND));
                self.dispatch(SpriteGlCommand::BlendFunc(GL_SRC_ALPHA, GL_ONE));
            }
            BlendMode::Disabled => {
                self.dispatch(SpriteGlCommand::Disable(GL_BLEND));
            }
        }
        self.dispatch(SpriteGlCommand::TexEnvi(GL_TEXTURE_ENV, GL_TEXTURE_ENV_MODE, GL_MODULATE));
        if plan.face_cull_none {
            self.dispatch(SpriteGlCommand::CullFace(GL_NONE));
        }
        self.lightmap_active = false;
    }

    fn draw_quad(&mut self, quad: &SpriteQuad) {
        // C lightmap-пасс (один раз на спрайт): blend/depthfunc/alpha/blendfunc
        // + ранние DepthMask(true)/AlphaFunc(GEQUAL,0.5) при drawTrans.
        if quad.lightmap_pass && !self.lightmap_active {
            if self.draw_trans {
                self.dispatch(SpriteGlCommand::DepthMask(true));
            }
            self.dispatch(SpriteGlCommand::AlphaFunc(GL_GEQUAL, 0.5));
            self.dispatch(SpriteGlCommand::Enable(GL_BLEND));
            self.dispatch(SpriteGlCommand::DepthFunc(GL_EQUAL));
            self.dispatch(SpriteGlCommand::Disable(GL_ALPHA_TEST));
            self.dispatch(SpriteGlCommand::BlendFunc(GL_ZERO, GL_SRC_COLOR));
            self.dispatch(SpriteGlCommand::TexEnvi(GL_TEXTURE_ENV, GL_TEXTURE_ENV_MODE, GL_MODULATE));
            self.lightmap_active = true;
        }
        self.dispatch(SpriteGlCommand::Color4f(quad.color[0], quad.color[1], quad.color[2], quad.color[3]));
        // GL_Bind(XASH_TEXTURE0, tex): хэндлы < 0 (white=-77 в тестах) — 0.
        let tex = quad.texture.max(0) as u32;
        self.dispatch(SpriteGlCommand::BindTexture(GL_TEXTURE_2D, tex));
        self.dispatch(SpriteGlCommand::Begin(GL_QUADS));
        for v in &quad.vertices {
            self.dispatch(SpriteGlCommand::TexCoord2f(v.uv[0], v.uv[1]));
            self.dispatch(SpriteGlCommand::Vertex3fv(v.pos));
        }
        self.dispatch(SpriteGlCommand::End);
        if quad.lightmap_pass && self.draw_trans {
            self.dispatch(SpriteGlCommand::DepthMask(false));
        }
    }

    fn finish_sprite(&mut self, plan: &SpriteGlPlan) {
        if plan.face_cull_none {
            self.dispatch(SpriteGlCommand::CullFace(GL_FRONT));
        }
        if plan.depth_test_disabled {
            self.dispatch(SpriteGlCommand::Enable(GL_DEPTH_TEST));
        }
        if plan.alpha_test_enabled {
            self.dispatch(SpriteGlCommand::Disable(GL_ALPHA_TEST));
        }
        self.dispatch(SpriteGlCommand::Disable(GL_BLEND));
        self.dispatch(SpriteGlCommand::DepthFunc(GL_LEQUAL));
        self.dispatch(SpriteGlCommand::TexEnvi(GL_TEXTURE_ENV, GL_TEXTURE_ENV_MODE, GL_REPLACE));
        self.dispatch(SpriteGlCommand::Color4ub(255, 255, 255, 255));
        if self.fog_enabled && !self.draw_trans {
            self.dispatch(SpriteGlCommand::Enable(GL_FOG));
        }
        self.lightmap_active = false;
    }
}

/// Эмитт результата отрисовки в GL-рендерер.
pub fn emit_sprite_quads(result: &SpriteDrawResult, gl: &mut dyn SpriteGlRenderer) {
    gl.begin_sprite(&result.gl_plan);
    for q in &result.quads {
        gl.draw_quad(q);
    }
    gl.finish_sprite(&result.gl_plan);
}

// ============================ настройки (dedup: convar) ============================

/// dedup: `r_sprite_lerping` / `r_sprite_lighting` (`R_SpriteInit`, дефолты "1").
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpriteSettings {
    pub lerping: bool,
    pub lighting: bool,
}
impl Default for SpriteSettings {
    fn default() -> Self {
        Self { lerping: true, lighting: true }
    }
}

/// C: `R_SpriteInit` — здесь просто дефолты; регистрация конваров — NEEDS движка.
pub fn sprite_init() -> SpriteSettings {
    SpriteSettings::default()
}

// ============================ тесты ============================

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    fn approx(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }
    fn vappr(a: Vec3, b: Vec3) -> bool {
        approx(a[0], b[0]) && approx(a[1], b[1]) && approx(a[2], b[2])
    }

    fn frame(tex: i32, w: i32, h: i32, up: f32, down: f32, left: f32, right: f32) -> SpriteFrame {
        SpriteFrame { width: w, height: h, up, down, left, right, gl_texturenum: tex }
    }
    fn single_model(typ: AngleType, f: SpriteFrame) -> SpriteModel {
        SpriteModel {
            typ,
            tex_format: DrawType::Normal,
            maxwidth: 0,
            maxheight: 0,
            numframes: 1,
            radius: 0,
            facecull: FaceType::CullFront,
            synctype: SyncType::Sync,
            frames: vec![FrameDesc::Single(f)],
        }
    }
    fn group(frames: Vec<SpriteFrame>, intervals: Vec<f32>) -> SpriteGroup {
        SpriteGroup { intervals, frames }
    }

    #[test]
    fn quad_geometry_order_and_uv() {
        // C: (0,1) down/left, (0,0) up/left, (1,0) up/right, (1,1) down/right
        let f = frame(7, 10, 10, 10.0, -10.0, -5.0, 5.0);
        let q = sprite_quad(&f, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], 2.0, [1.0; 4], false);
        assert_eq!(q.texture, 7);
        assert!(vappr(q.vertices[0].pos, [-10.0, -20.0, 0.0]) && q.vertices[0].uv == [0.0, 1.0]);
        assert!(vappr(q.vertices[1].pos, [-10.0, 20.0, 0.0]) && q.vertices[1].uv == [0.0, 0.0]);
        assert!(vappr(q.vertices[2].pos, [10.0, 20.0, 0.0]) && q.vertices[2].uv == [1.0, 0.0]);
        assert!(vappr(q.vertices[3].pos, [10.0, -20.0, 0.0]) && q.vertices[3].uv == [1.0, 1.0]);
    }

    #[test]
    fn orientation_fwd_parallel_copies_view() {
        let view = ViewBasis { forward: [1.0, 0.0, 0.0], right: [0.0, 1.0, 0.0], up: [0.0, 0.0, 2.0], org: [9.0; 3] };
        let o = compute_sprite_orientation(AngleType::FwdParallel, [0.0; 3], [5.0, 6.0, 7.0], &view).unwrap();
        assert_eq!(o.right, view.right);
        assert_eq!(o.up, view.up);
        assert_eq!(o.origin, [5.0, 6.0, 7.0]);
    }

    #[test]
    fn orientation_oriented_shifts_back_along_forward() {
        // yaw=0,pitch=0 -> forward=+X; origin уходит на -0.01*forward.
        let view = ViewBasis::default();
        let o = compute_sprite_orientation(AngleType::Oriented, [0.0, 0.0, 0.0], [10.0, 0.0, 5.0], &view).unwrap();
        assert!(vappr(o.origin, [9.99, 0.0, 5.0]), "{:?}", o.origin);
        assert!(vappr(o.right, [0.0, -1.0, 0.0]) || vappr(o.right, [0.0, 1.0, 0.0]), "{:?}", o.right);
        assert!(approx(vappr(o.up, [0.0, 0.0, 1.0]) as i32 as f32, 1.0));
    }

    #[test]
    fn orientation_facing_upright() {
        // origin над камерой по Y -> right = normalize([dy, -dx, 0]) = [1,0,0]
        let view = ViewBasis { org: [0.0, 0.0, 0.0], ..Default::default() };
        let o = compute_sprite_orientation(AngleType::FacingUpright, [0.0; 3], [0.0, 10.0, 3.0], &view).unwrap();
        assert!(vappr(o.right, [1.0, 0.0, 0.0]), "{:?}", o.right);
        assert_eq!(o.up, [0.0, 0.0, 1.0]);
        // origin == vieworg по XY -> нулевой вектор остаётся нулевым (C-макрос).
        let o2 = compute_sprite_orientation(AngleType::FacingUpright, [0.0; 3], [0.0, 0.0, 9.0], &view).unwrap();
        assert_eq!(o2.right, [0.0, 0.0, 0.0]);
    }

    #[test]
    fn orientation_fwd_parallel_upright_invisible_near_vertical() {
        let mut view = ViewBasis::default();
        view.forward = [0.0, 0.0, 1.0]; // dot=1 > 0.999848
        assert!(compute_sprite_orientation(AngleType::FwdParallelUpright, [0.0; 3], [0.0; 3], &view).is_none());
        view.forward = [0.0, 1.0, 0.0]; // dot=0
        let o = compute_sprite_orientation(AngleType::FwdParallelUpright, [0.0; 3], [0.0; 3], &view).unwrap();
        // right=[vf1,-vf0,0]=[1,0,0]
        assert!(vappr(o.right, [1.0, 0.0, 0.0]));
        assert_eq!(o.up, [0.0, 0.0, 1.0]);
    }

    #[test]
    fn orientation_fwd_parallel_oriented_roll90() {
        let view = ViewBasis { forward: [1.0, 0.0, 0.0], right: [1.0, 0.0, 0.0], up: [0.0, 1.0, 0.0], org: [0.0; 3] };
        let o = compute_sprite_orientation(AngleType::FwdParallelOriented, [0.0, 0.0, 90.0], [0.0; 3], &view).unwrap();
        // right = vr*cos90 + vu*sin90 = vu ; up = -vr*sin90 + vu*cos90 = -vr
        assert!(vappr(o.right, [0.0, 1.0, 0.0]), "{:?}", o.right);
        assert!(vappr(o.up, [-1.0, 0.0, 0.0]), "{:?}", o.up);
    }

    #[test]
    fn roll_promotes_fwd_parallel_to_oriented() {
        assert_eq!(effective_angle_type(AngleType::FwdParallel, 0.0), AngleType::FwdParallel);
        assert_eq!(effective_angle_type(AngleType::FwdParallel, 5.0), AngleType::FwdParallelOriented);
        assert_eq!(effective_angle_type(AngleType::Oriented, 5.0), AngleType::Oriented);
    }

    #[test]
    fn angle_vectors_identity() {
        let (f, r, u) = angle_vectors([0.0, 0.0, 0.0]);
        assert!(vappr(f, [1.0, 0.0, 0.0]));
        // По формуле mathlib.c при нулевых углах right=[0,1,0]? cr=1,sr=0,sy=0,cy=1:
        // right=[-cr*-sy, -cr*cy, 0]=[0,-1,0]; up=[0,0,1].
        assert!(vappr(r, [0.0, -1.0, 0.0]), "{r:?}");
        assert!(vappr(u, [0.0, 0.0, 1.0]));
    }

    #[test]
    fn bbox_corner_pattern_and_radius_scale() {
        let b = sprite_compute_bbox([-2.0, -3.0, -4.0], [5.0, 6.0, 7.0], 2.0);
        // i=0: все maxs; i=1: x=mins; i=2: y=mins; i=4: z=mins; i=7: все mins.
        assert_eq!(b.corners[0], [5.0, 6.0, 7.0]);
        assert_eq!(b.corners[1], [-2.0, 6.0, 7.0]);
        assert_eq!(b.corners[2], [5.0, -3.0, 7.0]);
        assert_eq!(b.corners[4], [5.0, 6.0, -4.0]);
        assert_eq!(b.corners[7], [-2.0, -3.0, -4.0]);
        // corner=[5,6,7] len=sqrt(110), *2
        assert!(approx(b.radius, 110.0f32.sqrt() * 2.0));
        // scale<=0 -> 1
        let b2 = sprite_compute_bbox([-2.0, -3.0, -4.0], [5.0, 6.0, 7.0], 0.0);
        assert!(approx(b2.radius, 110.0f32.sqrt()));
    }

    #[test]
    fn has_lightmap_gates() {
        assert!(sprite_has_lightmap(true, DrawType::AlphaTest, 0, 128, K_RENDER_NORMAL));
        assert!(!sprite_has_lightmap(false, DrawType::AlphaTest, 0, 255, K_RENDER_NORMAL));
        assert!(!sprite_has_lightmap(true, DrawType::Normal, 0, 255, K_RENDER_NORMAL));
        assert!(!sprite_has_lightmap(true, DrawType::AlphaTest, EF_FULLBRIGHT, 255, K_RENDER_NORMAL));
        assert!(!sprite_has_lightmap(true, DrawType::AlphaTest, 0, 127, K_RENDER_NORMAL));
        assert!(!sprite_has_lightmap(true, DrawType::AlphaTest, 0, 255, K_RENDER_GLOW));
        assert!(sprite_has_lightmap(true, DrawType::AlphaTest, 0, 255, K_RENDER_TRANS_TEXTURE));
    }

    #[test]
    fn glow_blend_math_and_no_dissipation() {
        let trace0 = |_: Vec3, _: Vec3| 1.0f32;
        let ctx = GlowContext { view_org: [0.0; 3], normal_pass: true, trace_fraction: &trace0, flare_size: 200.0 };
        // dist=10: brightness=bound(19000/100)=1; pscale=1 * 10*(1/200)=0.05
        let mut pscale = 99.0f32;
        let b = sprite_glow_blend([10.0, 0.0, 0.0], K_RENDER_GLOW, 0, 255, &mut pscale, &ctx);
        assert!(approx(b, 1.0) && approx(pscale, 0.05), "{b} {pscale}");
        // WorldGlow: pscale остаётся 0
        let mut p2 = 99.0f32;
        let _ = sprite_glow_blend([10.0, 0.0, 0.0], K_RENDER_WORLD_GLOW, 0, 255, &mut p2, &ctx);
        assert!(approx(p2, 0.0));
        // NoDissipation: alpha/255, pscale не тронут
        let mut p3 = 7.0f32;
        let b3 = sprite_glow_blend([10.0, 0.0, 0.0], K_RENDER_GLOW, K_RENDER_FX_NO_DISSIPATION, 128, &mut p3, &ctx);
        assert!(approx(b3, 128.0 / 255.0) && approx(p3, 7.0));
        // перекрыто трейсом: fraction=0 -> (1-0)*10>8 -> -1 -> brightness 0
        let trace_hit = |_: Vec3, _: Vec3| 0.0f32;
        let ctx2 = GlowContext { normal_pass: true, trace_fraction: &trace_hit, ..GlowContext { view_org: [0.0; 3], normal_pass: true, trace_fraction: &trace0, flare_size: 200.0 } };
        let mut p4 = 1.0f32;
        assert_eq!(sprite_glow_blend([10.0, 0.0, 0.0], K_RENDER_GLOW, 0, 255, &mut p4, &ctx2), 0.0);
        // далеко: brightness=19000/1000000 -> bound low 0.01... 0.019 > 0.01
        let mut p5 = 0.0f32;
        let b5 = sprite_glow_blend([1000.0, 0.0, 0.0], K_RENDER_GLOW, 0, 255, &mut p5, &ctx);
        assert!(approx(b5, 0.019), "{b5}");
    }

    #[test]
    fn group_frame_selection_and_target_time() {
        // intervals как после групповой загрузки
        let iv = [1.0f32, 2.0, 3.0];
        assert_eq!(group_target_time(0.5, 3.0), 0.5);
        assert_eq!(group_target_time(3.5, 3.0), 0.5);
        assert_eq!(group_target_time(7.0, 3.0), 1.0);
        assert_eq!(group_frame_index(&iv, 0.5), Some(0));
        assert_eq!(group_frame_index(&iv, 1.5), Some(1));
        assert_eq!(group_frame_index(&iv, 2.99), Some(2));
        assert_eq!(group_frame_index(&iv, 3.0), Some(0)); // wrap: target 0, intervals[0]=1>0 break i=0
    }

    #[test]
    fn angled_index_wraps() {
        // view_yaw - yaw = 0 -> rint(45/360*8)=rint(1)=1 -> (1-4)&7 = 5
        assert_eq!(angled_frame_index(0.0, 0.0), 5);
        // diff=-45 -> rint(0)=0 -> (-4)&7=4
        assert_eq!(angled_frame_index(-45.0, 0.0), 4);
        // diff=180+45=225 ->225/360*8=5 -> (5-4)=1
        assert_eq!(angled_frame_index(180.0, 0.0), 1);
    }

    #[test]
    fn get_sprite_frame_single_group_angled() {
        let mut m = single_model(AngleType::FwdParallel, frame(1, 1, 1, 0.0, 0.0, 0.0, 0.0));
        m.frames = vec![
            FrameDesc::Single(frame(10, 1, 1, 0.0, 0.0, 0.0, 0.0)),
            FrameDesc::Group(Box::new(group(
                vec![frame(20, 1, 1, 0.0, 0.0, 0.0, 0.0), frame(21, 1, 1, 0.0, 0.0, 0.0, 0.0)],
                vec![1.0, 2.0],
            ))),
            FrameDesc::Angled(Box::new(group(
                (0..8).map(|i| frame(30 + i, 1, 1, 0.0, 0.0, 0.0, 0.0)).collect(),
                vec![1.0; 8],
            ))),
        ];
        assert_eq!(get_sprite_frame(&m, 0, 0.0, 0.0, 0.0).unwrap().gl_texturenum, 10);
        assert_eq!(get_sprite_frame(&m, 1, 0.0, 0.0, 0.5).unwrap().gl_texturenum, 20);
        assert_eq!(get_sprite_frame(&m, 1, 0.0, 0.0, 1.5).unwrap().gl_texturenum, 21);
        // angled diff 0 -> index5 -> tex35
        assert_eq!(get_sprite_frame(&m, 2, 0.0, 0.0, 0.0).unwrap().gl_texturenum, 35);
        // клампы
        assert_eq!(get_sprite_frame(&m, -3, 0.0, 0.0, 0.0).unwrap().gl_texturenum, 10);
        assert_eq!(get_sprite_frame(&m, 99, 0.0, 0.0, 0.0).unwrap().gl_texturenum, 35);
    }

    #[test]
    fn interpolant_single_latch_sequence() {
        let mut m = single_model(AngleType::FwdParallel, frame(1, 1, 1, 0.0, 0.0, 0.0, 0.0));
        m.frames = vec![
            FrameDesc::Single(frame(10, 1, 1, 0.0, 0.0, 0.0, 0.0)),
            FrameDesc::Single(frame(11, 1, 1, 0.0, 0.0, 0.0, 0.0)),
        ];
        let mut ent = SpriteEntityState { frame: 1.0, ..Default::default() };
        let mut latched = LatchedState { prevblending: [0, 1], prevanimtime: 1.0 };
        let ctx = InterpContext { lerping_enabled: true, time: 1.05, view_yaw: 0.0 };
        // frame == prevblending[1] -> lerp = (1.05-1.0)*10 = 0.5
        let r = get_sprite_frame_interpolant(&m, &ent, &mut latched, &ctx).unwrap();
        assert_eq!(r.old_frame.gl_texturenum, 10);
        assert_eq!(r.cur_frame.gl_texturenum, 11);
        assert!(approx(r.lerp_frac, 0.5), "{}", r.lerp_frac);
        // смена кадра -> сдвиг prev, lerp=0
        ent.frame = 0.0;
        let r2 = get_sprite_frame_interpolant(&m, &ent, &mut latched, &ctx).unwrap();
        assert_eq!(r2.old_frame.gl_texturenum, 11);
        assert_eq!(r2.cur_frame.gl_texturenum, 10);
        assert_eq!(r2.lerp_frac, 0.0);
        assert_eq!(latched.prevblending, [1, 0]);
        // без интерполяции -> prev=[frame,frame], lerp=1
        let ctx_off = InterpContext { lerping_enabled: false, ..ctx };
        let r3 = get_sprite_frame_interpolant(&m, &ent, &mut latched, &ctx_off).unwrap();
        assert_eq!(r3.lerp_frac, 1.0);
        assert_eq!(latched.prevblending, [0, 0]);
    }

    #[test]
    fn interpolant_group_lerp_and_no_interp() {
        let mut m = single_model(AngleType::FwdParallel, frame(1, 1, 1, 0.0, 0.0, 0.0, 0.0));
        m.frames = vec![FrameDesc::Group(Box::new(group(
            vec![frame(20, 1, 1, 0.0, 0.0, 0.0, 0.0), frame(21, 1, 1, 0.0, 0.0, 0.0, 0.0), frame(22, 1, 1, 0.0, 0.0, 0.0, 0.0)],
            vec![1.0, 2.0, 3.0],
        )))];
        let ent = SpriteEntityState { frame: 0.0, ..Default::default() };
        let mut latched = LatchedState::default();
        // time=0.5: target=0.5 < intervals[0]=1 -> break i=0, j=2 (wrap), jinterval=2-1=1
        // lerp=(0.5-0)/1=0.5, old=frames[2], cur=frames[0]
        let ctx = InterpContext { lerping_enabled: true, time: 0.5, view_yaw: 0.0 };
        let r = get_sprite_frame_interpolant(&m, &ent, &mut latched, &ctx).unwrap();
        assert_eq!(r.old_frame.gl_texturenum, 22);
        assert_eq!(r.cur_frame.gl_texturenum, 20);
        assert!(approx(r.lerp_frac, 0.5), "{}", r.lerp_frac);
        // без интерполяции: j=i
        let ctx_off = InterpContext { lerping_enabled: false, ..ctx };
        let r2 = get_sprite_frame_interpolant(&m, &ent, &mut latched, &ctx_off).unwrap();
        assert_eq!(r2.old_frame.gl_texturenum, 20);
        assert_eq!(r2.cur_frame.gl_texturenum, 20);
    }

    // ---- фейковый бэкенд загрузки ----

    #[derive(Default)]
    struct FakeBackend {
        names: Vec<String>,
        ext_names: Vec<String>,
        freed: Vec<i32>,
        palettes: Vec<String>,
        types: Vec<(i32, TextureType)>,
        next_tex: i32,
        allow_mat: bool,
        exists: Vec<String>,
        image: Option<RgbImage>,
        internal: Vec<(String, RgbImage, u32)>,
    }
    impl FakeBackend {
        fn new() -> Self {
            Self { next_tex: 100, ..Default::default() }
        }
    }
    impl SpriteTextureBackend for FakeBackend {
        fn load_texture(&mut self, name: &str, _pixels: &[u8], _w: i32, _h: i32, _flags: u32) -> i32 {
            self.names.push(name.to_string());
            self.next_tex += 1;
            self.next_tex
        }
        fn set_texture_type(&mut self, tex: i32, ty: TextureType) {
            self.types.push((tex, ty));
        }
        fn free_texture(&mut self, tex: i32) {
            self.freed.push(tex);
        }
        fn install_palette(&mut self, name: &str, data: &[u8]) {
            assert_eq!(data.len(), 768);
            self.palettes.push(name.to_string());
        }
        fn file_exists(&self, path: &str) -> bool {
            self.exists.iter().any(|p| p == path)
        }
        fn allow_materials(&self) -> bool {
            self.allow_mat
        }
        fn load_external_texture(&mut self, path: &str, _flags: u32) -> i32 {
            self.ext_names.push(path.to_string());
            555
        }
        fn load_image(&mut self, _name: &str, _data: &[u8], _size: usize) -> Option<RgbImage> {
            self.image.clone()
        }
        fn process_image(&mut self, img: &mut RgbImage, w: i32, h: i32) {
            img.width = w;
            img.height = h;
            img.buffer.resize((w * h * 4).max(0) as usize, 0);
        }
        fn load_texture_internal(&mut self, name: &str, img: &RgbImage, flags: u32) -> i32 {
            self.internal.push((name.to_string(), img.clone(), flags));
            900 + self.internal.len() as i32
        }
    }

    fn put_i32(buf: &mut [u8], off: usize, v: i32) {
        buf[off..off + 4].copy_from_slice(&v.to_le_bytes());
    }
    fn build_sprite(
        numframes: i32,
        tex_format: i32,
        frames_bytes: &[u8],
        palette_count: i16,
    ) -> Vec<u8> {
        let mut b = vec![0u8; DS_SPRITE_SIZE + 2 + 768];
        put_i32(&mut b, 0, IDSPRITEHEADER);
        put_i32(&mut b, 4, SPRITE_VERSION);
        put_i32(&mut b, 8, 2); // FwdParallel
        put_i32(&mut b, 12, tex_format);
        put_i32(&mut b, 16, 42); // radius
        put_i32(&mut b, 20, 17); // bounds0
        put_i32(&mut b, 24, 9); // bounds1
        put_i32(&mut b, 28, numframes);
        put_i32(&mut b, 32, 1); // facecull none
        put_i32(&mut b, 32, 1);
        // synctype at 32? header layout: 8:type? нет — см. parse: ident0 ver4 type8 tex12 rad16 bounds20,24 num28 face32 sync32-фикс ниже
        b[DS_SPRITE_SIZE] = (palette_count & 0xff) as u8;
        b[DS_SPRITE_SIZE + 1] = ((palette_count >> 8) & 0xff) as u8;
        b.extend_from_slice(frames_bytes);
        b
    }
    fn frame_bytes(origin: [i32; 2], w: i32, h: i32) -> Vec<u8> {
        let mut b = vec![0u8; 16 + (w * h) as usize];
        put_i32(&mut b, 0, origin[0]);
        put_i32(&mut b, 4, origin[1]);
        put_i32(&mut b, 8, w);
        put_i32(&mut b, 12, h);
        for i in 16..b.len() {
            b[i] = (i as u8) ^ 0x5a;
        }
        b
    }
    fn single_frame_blob(origin: [i32; 2], w: i32, h: i32) -> Vec<u8> {
        let mut b = vec![0u8; 4]; // frametype int = 0 FRAME_SINGLE
        b.extend_from_slice(&frame_bytes(origin, w, h));
        b
    }

    #[test]
    fn header_parse_and_bounds() {
        let b = build_sprite(1, 3, &[], 256);
        let h = parse_dsprite_header(&b).unwrap();
        assert_eq!(h.ident, IDSPRITEHEADER);
        assert_eq!(h.version, 2);
        assert_eq!(h.tex_format, DrawType::AlphaTest);
        assert_eq!(h.bounds, [17, 9]);
        assert_eq!(h.facecull, FaceType::CullNone);
    }

    #[test]
    fn load_sprite_model_single_frame() {
        let blob = build_sprite(1, 3, &single_frame_blob([-2, 3], 4, 2), 256);
        let mut be = FakeBackend::new();
        let handle = load_sprite_model("sprites/boom.spr", 0, &blob, TF_IMAGE, false, &mut be).unwrap();
        assert_eq!(handle.kind, ModelKind::Sprite);
        assert_eq!(handle.numframes, 1);
        // bounds: mins=-17/2=-8 (trunc), maxs=17/2=8; z: -9/2=-4, 9/2=4
        assert_eq!(handle.mins, [-8.0, -8.0, -4.0]);
        assert_eq!(handle.maxs, [8.0, 8.0, 4.0]);
        assert_eq!(be.palettes, vec!["#transparent.pal".to_string()]);
        assert_eq!(be.names, vec!["#sprites/boom.spr_one_00.spr".to_string()]);
        assert_eq!(be.types.len(), 1);
        assert_eq!(be.types[0].1, TextureType::Sprite);
        let sprite = handle.sprite.as_ref().unwrap();
        assert_eq!(sprite.typ, AngleType::FwdParallel);
        assert_eq!(sprite.tex_format, DrawType::AlphaTest);
        assert_eq!(sprite.radius, 42);
        assert_eq!(sprite.facecull, FaceType::CullNone);
        let f = sprite.frames[0].single_frame().unwrap();
        assert_eq!((f.width, f.height), (4, 2));
        assert_eq!((f.up, f.down, f.left, f.right), (3.0, 1.0, -2.0, 2.0));
    }

    #[test]
    fn load_sprite_frame_hud_and_hd() {
        let pins = frame_bytes([0, 0], 2, 2);
        let mut be = FakeBackend::new();
        let (f, used) = sprite_load_frame("hud/ammo", true, "one", &pins, 13, 0, &mut be).unwrap();
        assert_eq!(used, 16 + 4);
        assert_eq!(be.names[0], "#HUD/hud/ammo_one_13.spr");
        assert_eq!(f.gl_texturenum, 101);
        // HD путь: materials, suffix one, файл есть -> external tex 555
        let mut be2 = FakeBackend { allow_mat: true, exists: vec!["materials/sprites/boom/frame01.tga".to_string()], ..FakeBackend::new() };
        let (f2, _) = sprite_load_frame("sprites/boom.spr", false, "one", &pins, 1, 0, &mut be2).unwrap();
        assert_eq!(f2.gl_texturenum, 555);
        assert_eq!(be2.ext_names, vec!["materials/sprites/boom/frame01.tga".to_string()]);
    }

    #[test]
    fn load_group_intervals_quirk_first_wins() {
        // group: numframes=2, intervals [0.25, 9.0][квирк C: берётся первый],
        // затем 2 кадра номер framenum*10+i.
        let mut blob = vec![0u8; 4 + 8];
        put_i32(&mut blob, 0, 2);
        blob[4..8].copy_from_slice(&0.25f32.to_le_bytes());
        blob[8..12].copy_from_slice(&9.0f32.to_le_bytes());
        blob.extend_from_slice(&frame_bytes([0, 0], 1, 1));
        blob.extend_from_slice(&frame_bytes([1, 1], 1, 1));
        let mut be = FakeBackend::new();
        let (g, used) = sprite_load_group_with_suffix("s.spr", false, "grp", &blob, 2, 0, &mut be).unwrap();
        assert_eq!(g.intervals, vec![0.25, 0.25]); // QUIRK: первый интервал повторён
        assert_eq!(g.frames.len(), 2);
        assert_eq!(used, blob.len());
        assert_eq!(be.names[0], "#s.spr_grp_20.spr");
        assert_eq!(be.names[1], "#s.spr_grp_21.spr");
    }

    #[test]
    fn load_errors_and_dedicated_and_palette_counts() {
        let mut be = FakeBackend::new();
        let blob = build_sprite(1, 0, &single_frame_blob([0, 0], 1, 1), 256);
        let bad = { let mut b = blob.clone(); put_i32(&mut b, 0, 12345); b };
        assert_eq!(load_sprite_model("x.spr", 0, &bad, 0, false, &mut be), Err(SpriteLoadError::BadIdent(12345)));
        let bad2 = { let mut b = blob.clone(); put_i32(&mut b, 4, 99); b };
        assert_eq!(load_sprite_model("x.spr", 0, &bad2, 0, false, &mut be), Err(SpriteLoadError::BadVersion(99)));
        let bad3 = build_sprite(1, 0, &single_frame_blob([0, 0], 1, 1), 128);
        assert_eq!(load_sprite_model("x.spr", 0, &bad3, 0, false, &mut be), Err(SpriteLoadError::WrongPaletteCount(128)));
        // dedicated: кадров нет, numframes модели 0, но handle.numframes = заголовок
        let mut be2 = FakeBackend::new();
        let h = load_sprite_model("x.spr", 0, &blob, 0, true, &mut be2).unwrap();
        assert_eq!(h.numframes, 1);
        assert_eq!(h.sprite.as_ref().unwrap().numframes, 0);
        assert!(be2.names.is_empty() && be2.palettes.is_empty());
    }

    #[test]
    fn load_map_sprite_chops_tiles() {
        // 256x128 RGBA: 2 тайла 128x128. Пиксель (128,0) = красный маркер.
        let mut buf = vec![0u8; 256 * 128 * 4];
        let marker = (0 * 256 + 128) * 4;
        buf[marker] = 0xAB;
        let mut be = FakeBackend {
            image: Some(RgbImage { width: 256, height: 128, buffer: buf }),
            next_tex: 0,
            ..Default::default()
        };
        let h = load_map_sprite("overview", &[], false, &mut be).unwrap();
        assert_eq!(h.numframes, 2);
        assert_eq!(h.mins, [-64.0, -64.0, -64.0]);
        assert_eq!(h.maxs, [64.0, 64.0, 64.0]);
        let sprite = h.sprite.as_ref().unwrap();
        assert_eq!(sprite.typ, AngleType::FwdParallelOriented);
        assert_eq!(sprite.tex_format, DrawType::AlphaTest);
        // radius = trunc(sqrt(64^2+64^2)) = trunc(90.509) = 90
        assert_eq!(sprite.radius, 90);
        assert_eq!(be.internal.len(), 2);
        assert_eq!(be.internal[0].0, "#MAP/overview_00.spr");
        assert_eq!(be.internal[1].0, "#MAP/overview_01.spr");
        assert_eq!(be.internal[0].2, TF_IMAGE);
        // второй тайл начинается с источника (128,0)
        assert_eq!(be.internal[1].1.buffer[0], 0xAB);
        let f0 = sprite.frames[0].single_frame().unwrap();
        assert_eq!((f0.up, f0.down, f0.left, f0.right), (64.0, -64.0, -64.0, 64.0));
        assert!(be.types.iter().all(|&(_, t)| t == TextureType::Nomip));
    }

    #[test]
    fn unload_frees_and_group_quirk() {
        // группа из 2 кадров как кадр 0: C освобождает frames[i]=frames[0] дважды.
        let mut handle = SpriteModelHandle::new("g.spr", 0);
        handle.kind = ModelKind::Sprite;
        handle.sprite = Some(SpriteModel {
            typ: AngleType::FwdParallel,
            tex_format: DrawType::Normal,
            maxwidth: 0,
            maxheight: 0,
            numframes: 1,
            radius: 0,
            facecull: FaceType::CullFront,
            synctype: SyncType::Sync,
            frames: vec![FrameDesc::Group(Box::new(group(
                vec![frame(201, 1, 1, 0.0, 0.0, 0.0, 0.0), frame(202, 1, 1, 0.0, 0.0, 0.0, 0.0)],
                vec![1.0, 1.0],
            )))],
        });
        handle.numframes = 1;
        let mut be = FakeBackend::new();
        assert!(unload_sprite_model(&mut handle, false, &mut be));
        assert_eq!(be.freed, vec![201, 201]); // QUIRK: frames[i] вместо frames[j]
        assert!(handle.sprite.is_none());
        assert_eq!(handle.kind, ModelKind::Other);
        assert!(!unload_sprite_model(&mut handle, false, &mut be));
    }

    // ---- отрисовка ----

    struct DrawProbe<'a> {
        ctx: SpriteDrawContext<'a>,
    }

    fn make_ctx<'a>(
        view: ViewBasis,
        occlusion: &'a OcclusionContext<'a>,
        light: &'a dyn Fn(Vec3, bool) -> [u8; 3],
    ) -> SpriteDrawContext<'a> {
        SpriteDrawContext {
            env_view: false,
            view,
            time: 0.0,
            cl_time: 0.0,
            view_yaw: 0.0,
            lerping_enabled: true,
            lighting_enabled: true,
            occlusion,
            light_for_point: light,
            white_texture: -77,
            parent: None,
        }
    }

    #[test]
    fn draw_single_normal_quad_and_plan() {
        let trace = |_: Vec3, _: Vec3| 1.0f32;
        let glow = GlowContext { view_org: [0.0; 3], normal_pass: true, trace_fraction: &trace, flare_size: 200.0 };
        let w2s = |o: Vec3| o;
        let cull = |_: Vec3, _: Vec3, _: Vec3, _: f32| false;
        let occ = OcclusionContext { mirror_view: false, viewport: [0.0, 0.0, 800.0, 600.0], world_to_screen: &w2s, glow: &glow, is_viewent: false, lefthand: 0, cull_model: &cull };
        let light = |_: Vec3, _: bool| [255u8, 255, 255];
        let mut handle = SpriteModelHandle::new("s.spr", 0);
        handle.kind = ModelKind::Sprite;
        handle.sprite = Some(single_model(AngleType::FwdParallel, frame(7, 10, 10, 10.0, -10.0, -5.0, 5.0)));
        let view = ViewBasis { forward: [1.0, 0.0, 0.0], right: [1.0, 0.0, 0.0], up: [0.0, 1.0, 0.0], org: [0.0; 3] };
        let ctx = make_ctx(view, &occ, &light);
        let ent = SpriteEntityState { origin: [100.0, 0.0, 0.0], scale: 2.0, ..Default::default() };
        let mut latched = LatchedState::default();
        let r = draw_sprite_model(&ent, &handle, &mut latched, &ctx).unwrap();
        assert_eq!(r.quads.len(), 1);
        assert_eq!(r.sprite_polys, 1);
        assert_eq!(r.sprite_models_drawn, 1);
        assert_eq!(r.gl_plan.blend, BlendMode::Disabled);
        assert!(!r.gl_plan.alpha_test_enabled);
        assert!(approx(r.quads[0].color[3], 1.0));
        assert!(vappr(r.quads[0].vertices[0].pos, [90.0, -20.0, 0.0]), "{:?}", r.quads[0].vertices[0].pos);
        assert!(!r.has_lightmap);
    }

    #[test]
    fn draw_lerped_two_quads() {
        let trace = |_: Vec3, _: Vec3| 1.0f32;
        let glow = GlowContext { view_org: [0.0; 3], normal_pass: true, trace_fraction: &trace, flare_size: 200.0 };
        let w2s = |o: Vec3| o;
        let cull = |_: Vec3, _: Vec3, _: Vec3, _: f32| false;
        let occ = OcclusionContext { mirror_view: false, viewport: [0.0, 0.0, 800.0, 600.0], world_to_screen: &w2s, glow: &glow, is_viewent: false, lefthand: 0, cull_model: &cull };
        let light = |_: Vec3, _: bool| [255u8, 255, 255];
        let mut handle = SpriteModelHandle::new("s.spr", 0);
        handle.kind = ModelKind::Sprite;
        let mut m = single_model(AngleType::FwdParallel, frame(10, 1, 1, 1.0, -1.0, -1.0, 1.0));
        m.frames.push(FrameDesc::Single(frame(11, 1, 1, 1.0, -1.0, -1.0, 1.0)));
        handle.sprite = Some(m);
        let ctx = { let mut c = make_ctx(ViewBasis::default(), &occ, &light); c.time = 1.05; c };
        let ent = SpriteEntityState { frame: 1.0, rendermode: K_RENDER_TRANS_TEXTURE, ..Default::default() };
        let mut latched = LatchedState { prevblending: [0, 1], prevanimtime: 1.0 };
        let r = draw_sprite_model(&ent, &handle, &mut latched, &ctx).unwrap();
        assert_eq!(r.quads.len(), 2);
        assert_eq!(r.quads[0].texture, 10);
        assert_eq!(r.quads[1].texture, 11);
        assert!(approx(r.quads[0].color[3], 0.5) && approx(r.quads[1].color[3], 0.5), "{:?}", r.quads.iter().map(|q| q.color[3]).collect::<Vec<_>>());
        assert_eq!(r.gl_plan.blend, BlendMode::SrcAlpha);
    }

    #[test]
    fn draw_lightmap_pass_and_glow_plan() {
        let trace = |_: Vec3, _: Vec3| 1.0f32;
        let glow = GlowContext { view_org: [0.0; 3], normal_pass: true, trace_fraction: &trace, flare_size: 200.0 };
        let w2s = |o: Vec3| [400.0, 300.0, 0.0];
        let cull = |_: Vec3, _: Vec3, _: Vec3, _: f32| false;
        let occ = OcclusionContext { mirror_view: false, viewport: [0.0, 0.0, 800.0, 600.0], world_to_screen: &w2s, glow: &glow, is_viewent: false, lefthand: 0, cull_model: &cull };
        let seen_inv = RefCell::new(false);
        let light = |_: Vec3, inv: bool| { *seen_inv.borrow_mut() = inv; [128u8, 64, 32] };
        let mut handle = SpriteModelHandle::new("s.spr", 0);
        handle.kind = ModelKind::Sprite;
        let mut m = single_model(AngleType::FwdParallel, frame(7, 10, 10, 10.0, -10.0, -5.0, 5.0));
        m.tex_format = DrawType::AlphaTest;
        handle.sprite = Some(m);
        let ctx = make_ctx(ViewBasis::default(), &occ, &light);
        let ent = SpriteEntityState { renderamt: 255, rendermode: K_RENDER_NORMAL, effects: EF_INVLIGHT, ..Default::default() };
        let mut latched = LatchedState::default();
        let r = draw_sprite_model(&ent, &handle, &mut latched, &ctx).unwrap();
        assert!(r.has_lightmap);
        assert_eq!(r.quads.len(), 2);
        assert!(r.quads[1].lightmap_pass);
        assert_eq!(r.quads[1].texture, -77);
        assert!(approx(r.quads[1].color[0], 128.0 / 255.0));
        assert!(*seen_inv.borrow());
        assert!(r.gl_plan.alpha_test_enabled);
        // glow-рендермод: depth off + additive, fog off
        let gp = sprite_gl_plan(K_RENDER_GLOW, DrawType::Normal, FaceType::CullNone);
        assert_eq!(gp.blend, BlendMode::Additive);
        assert!(gp.depth_test_disabled && gp.fog_disabled && gp.face_cull_none);
    }

    #[test]
    fn draw_occluded_and_env_and_invisible_upright() {
        let trace = |_: Vec3, _: Vec3| 1.0f32;
        let glow = GlowContext { view_org: [0.0; 3], normal_pass: true, trace_fraction: &trace, flare_size: 200.0 };
        let w2s = |o: Vec3| o;
        let cull_yes = |_: Vec3, _: Vec3, _: Vec3, _: f32| true;
        let occ = OcclusionContext { mirror_view: false, viewport: [0.0, 0.0, 800.0, 600.0], world_to_screen: &w2s, glow: &glow, is_viewent: false, lefthand: 0, cull_model: &cull_yes };
        let light = |_: Vec3, _: bool| [255u8, 255, 255];
        let mut handle = SpriteModelHandle::new("s.spr", 0);
        handle.kind = ModelKind::Sprite;
        handle.sprite = Some(single_model(AngleType::FwdParallelUpright, frame(7, 1, 1, 1.0, -1.0, -1.0, 1.0)));
        let ent = SpriteEntityState::default();
        let mut latched = LatchedState::default();
        // cull -> None
        let ctx = make_ctx(ViewBasis::default(), &occ, &light);
        assert!(draw_sprite_model(&ent, &handle, &mut latched, &ctx).is_none());
        // env view -> None (даже без cull)
        let cull_no = |_: Vec3, _: Vec3, _: Vec3, _: f32| false;
        let occ2 = OcclusionContext { cull_model: &cull_no, ..OcclusionContext { mirror_view: false, viewport: [0.0, 0.0, 800.0, 600.0], world_to_screen: &w2s, glow: &glow, is_viewent: false, lefthand: 0, cull_model: &cull_yes } };
        let mut ctx2 = make_ctx(ViewBasis::default(), &occ2, &light);
        ctx2.env_view = true;
        assert!(draw_sprite_model(&ent, &handle, &mut latched, &ctx2).is_none());
        ctx2.env_view = false;
        ctx2.view.forward = [0.0, 0.0, 1.0]; // вертикально -> invisible_upright, квадов нет
        let r = draw_sprite_model(&ent, &handle, &mut latched, &ctx2).unwrap();
        assert!(r.invisible_upright && r.quads.is_empty() && r.sprite_models_drawn == 1);
    }

    #[test]
    fn occluded_glow_viewport_and_reflect_gates() {
        let trace = |_: Vec3, _: Vec3| 1.0f32;
        let glow = GlowContext { view_org: [0.0; 3], normal_pass: true, trace_fraction: &trace, flare_size: 200.0 };
        let w2s_out = |_: Vec3| [-5.0, 300.0, 0.0];
        let cull = |_: Vec3, _: Vec3, _: Vec3, _: f32| false;
        let occ = OcclusionContext { mirror_view: false, viewport: [0.0, 0.0, 800.0, 600.0], world_to_screen: &w2s_out, glow: &glow, is_viewent: false, lefthand: 0, cull_model: &cull };
        let mut handle = SpriteModelHandle::new("s.spr", 0);
        handle.kind = ModelKind::Sprite;
        handle.sprite = Some(single_model(AngleType::FwdParallel, frame(1, 1, 1, 0.0, 0.0, 0.0, 0.0)));
        let ent = SpriteEntityState { rendermode: K_RENDER_GLOW, ..Default::default() };
        let (mut alpha, mut pscale) = (255i32, 1.0f32);
        assert!(sprite_occluded(&ent, &handle, [10.0, 0.0, 0.0], &mut alpha, &mut pscale, &occ)); // вне viewport
        // EF_NOREFLECT в зеркале
        let w2s_in = |_: Vec3| [400.0, 300.0, 0.0];
        let occ_m = OcclusionContext { mirror_view: true, world_to_screen: &w2s_in, ..OcclusionContext { mirror_view: false, viewport: [0.0, 0.0, 800.0, 600.0], world_to_screen: &w2s_out, glow: &glow, is_viewent: false, lefthand: 0, cull_model: &cull } };
        let ent_r = SpriteEntityState { rendermode: K_RENDER_GLOW, effects: EF_NOREFLECT, ..Default::default() };
        assert!(sprite_occluded(&ent_r, &handle, [10.0, 0.0, 0.0], &mut alpha, &mut pscale, &occ_m));
        // внутри viewport, dist=10 -> не окклюдирован, alpha *= 1.0
        let occ_in = OcclusionContext { world_to_screen: &w2s_in, ..occ_m };
        let mut a2 = 200i32;
        let mut s2 = 1.0f32;
        assert!(!sprite_occluded(&ent, &handle, [10.0, 0.0, 0.0], &mut a2, &mut s2, &occ_in));
        assert_eq!(a2, 200);
    }

    #[test]
    fn movewith_origin_resolution() {
        let parent = ParentSpriteInfo {
            origin: [100.0, 0.0, 0.0],
            has_model: true,
            is_studio: true,
            attachments: vec![[1.0, 0.0, 0.0], [2.0, 0.0, 0.0], [3.0, 0.0, 0.0], [4.0, 0.0, 0.0]],
        };
        let mut ent = SpriteEntityState { origin: [9.0, 9.0, 9.0], aiment: 5, movetype: MOVETYPE_FOLLOW, body: 2, ..Default::default() };
        // studio + body=2 -> attachment[1]
        assert_eq!(resolve_sprite_origin(&ent, Some(&parent)), [2.0, 0.0, 0.0]);
        // body клампится к MAXSTUDIOATTACHMENTS=4 -> attachment[3]
        ent.body = 99;
        assert_eq!(resolve_sprite_origin(&ent, Some(&parent)), [4.0, 0.0, 0.0]);
        // не studio -> origin родителя
        let p2 = ParentSpriteInfo { is_studio: false, ..parent.clone() };
        ent.body = 2;
        assert_eq!(resolve_sprite_origin(&ent, Some(&p2)), [100.0, 0.0, 0.0]);
        // нет родителя / aiment==0 -> своя origin
        assert_eq!(resolve_sprite_origin(&ent, None), [9.0, 9.0, 9.0]);
        ent.aiment = 0;
        assert_eq!(resolve_sprite_origin(&ent, Some(&parent)), [9.0, 9.0, 9.0]);
    }

    #[test]
    fn emit_to_recording_renderer() {
        #[derive(Default)]
        struct Rec { begun: usize, quads: usize, finished: usize }
        impl SpriteGlRenderer for Rec {
            fn begin_sprite(&mut self, _p: &SpriteGlPlan) { self.begun += 1; }
            fn draw_quad(&mut self, _q: &SpriteQuad) { self.quads += 1; }
            fn finish_sprite(&mut self, _p: &SpriteGlPlan) { self.finished += 1; }
        }
        let q = sprite_quad(&frame(1, 1, 1, 1.0, -1.0, -1.0, 1.0), [0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], 1.0, [1.0; 4], false);
        let r = SpriteDrawResult {
            quads: vec![q],
            gl_plan: sprite_gl_plan(K_RENDER_NORMAL, DrawType::Normal, FaceType::CullFront),
            origin: [0.0; 3],
            alpha: 255,
            scale: 1.0,
            lerp_frac: 1.0,
            has_lightmap: false,
            invisible_upright: false,
            sprite_models_drawn: 1,
            sprite_polys: 1,
        };
        let mut rec = Rec::default();
        emit_sprite_quads(&r, &mut rec);
        assert_eq!((rec.begun, rec.quads, rec.finished), (1, 1, 1));
        // дефолты конваров R_SpriteInit
        let s = sprite_init();
        assert!(s.lerping && s.lighting);
    }

    #[test]
    fn trait_defaults_are_neutral_and_real_resample() {
        // Минимальный бэкенд: только обязательные методы трейта.
        struct MinimalBackend {
            loaded: Vec<(String, i32, i32, u32)>,
        }
        impl SpriteTextureBackend for MinimalBackend {
            fn load_texture(&mut self, name: &str, _pixels: &[u8], w: i32, h: i32, flags: u32) -> i32 {
                self.loaded.push((name.to_string(), w, h, flags));
                42
            }
            fn set_texture_type(&mut self, _tex: i32, _ty: TextureType) {}
            fn free_texture(&mut self, _tex: i32) {}
            fn install_palette(&mut self, _name: &str, _data: &[u8]) {}
            fn file_exists(&self, _path: &str) -> bool {
                false
            }
        }
        let mut be = MinimalBackend { loaded: Vec::new() };
        // Нейтральные дефолты: HD — отказ (вызывающий уйдёт в load_texture), нет декодера — None.
        assert_eq!(be.load_external_texture("materials/x/frame00.tga", 0), 0);
        assert!(be.load_image("#overview", b"junk", 4).is_none());
        // process_image по умолчанию — настоящий nearest-neighbour ресемпл.
        let mut img = RgbImage { width: 2, height: 1, buffer: vec![10, 20, 30, 40, 50, 60, 70, 80] };
        be.process_image(&mut img, 1, 1);
        assert_eq!((img.width, img.height), (1, 1));
        assert_eq!(img.buffer, vec![10, 20, 30, 40]); // левый пиксель
        let mut img2 = RgbImage { width: 1, height: 1, buffer: vec![1, 2, 3, 4] };
        be.process_image(&mut img2, 2, 2);
        assert_eq!(img2.buffer, vec![1, 2, 3, 4, 1, 2, 3, 4, 1, 2, 3, 4, 1, 2, 3, 4]);
        // Невалидный размер — no-op без паники и без изменения.
        be.process_image(&mut img2, 0, -3);
        assert_eq!((img2.width, img2.height), (2, 2));
        // load_texture_internal по умолчанию — через load_texture.
        let tile = RgbImage { width: 128, height: 128, buffer: vec![0u8; 128 * 128 * 4] };
        assert_eq!(be.load_texture_internal("#MAP/overview_00.spr", &tile, TF_IMAGE), 42);
        assert_eq!(be.loaded, vec![("#MAP/overview_00.spr".to_string(), 128, 128, TF_IMAGE)]);
        // Пустой SpriteGlRenderer (только дефолты трейта) — no-op, без паники.
        struct NoopRenderer;
        impl SpriteGlRenderer for NoopRenderer {}
        let q = sprite_quad(&frame(1, 1, 1, 1.0, -1.0, -1.0, 1.0), [0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], 1.0, [1.0; 4], false);
        let r = SpriteDrawResult {
            quads: vec![q],
            gl_plan: sprite_gl_plan(K_RENDER_NORMAL, DrawType::Normal, FaceType::CullFront),
            origin: [0.0; 3],
            alpha: 255,
            scale: 1.0,
            lerp_frac: 1.0,
            has_lightmap: false,
            invisible_upright: false,
            sprite_models_drawn: 1,
            sprite_polys: 1,
        };
        emit_sprite_quads(&r, &mut NoopRenderer);
    }

    #[test]
    fn real_sprite_gl_recording_exact_sequence() {
        // glow + AlphaTest + CullNone: alpha-test on, depth off, additive+fog off, cull none.
        let plan = sprite_gl_plan(K_RENDER_GLOW, DrawType::AlphaTest, FaceType::CullNone);
        assert_eq!(plan.blend, BlendMode::Additive);
        assert!(plan.alpha_test_enabled && plan.depth_test_disabled && plan.fog_disabled && plan.face_cull_none);
        let q = sprite_quad(&frame(7, 10, 10, 10.0, -10.0, -5.0, 5.0), [0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], 1.0, [1.0, 0.5, 0.25, 0.75], false);
        let r = SpriteDrawResult {
            quads: vec![q.clone()],
            gl_plan: plan,
            origin: [0.0; 3],
            alpha: 255,
            scale: 1.0,
            lerp_frac: 1.0,
            has_lightmap: false,
            invisible_upright: false,
            sprite_models_drawn: 1,
            sprite_polys: 1,
        };
        let mut gl = RealSpriteGl::recording();
        assert!(!gl.is_real());
        assert_eq!(gl.get_error(), 0);
        assert!(RealSpriteGl::new().is_real());
        emit_sprite_quads(&r, &mut gl);
        use SpriteGlCommand as C;
        let mut expected = vec![
            C::Enable(GL_ALPHA_TEST),
            C::AlphaFunc(GL_GREATER, 0.0),
            C::Disable(GL_DEPTH_TEST),
            C::Disable(GL_FOG),
            C::Enable(GL_BLEND),
            C::BlendFunc(GL_SRC_ALPHA, GL_ONE),
            C::TexEnvi(GL_TEXTURE_ENV, GL_TEXTURE_ENV_MODE, GL_MODULATE),
            C::CullFace(GL_NONE),
            C::Color4f(1.0, 0.5, 0.25, 0.75),
            C::BindTexture(GL_TEXTURE_2D, 7),
            C::Begin(GL_QUADS),
        ];
        for v in &q.vertices {
            expected.push(C::TexCoord2f(v.uv[0], v.uv[1]));
            expected.push(C::Vertex3fv(v.pos));
        }
        expected.extend([
            C::End,
            C::CullFace(GL_FRONT),
            C::Enable(GL_DEPTH_TEST),
            C::Disable(GL_ALPHA_TEST),
            C::Disable(GL_BLEND),
            C::DepthFunc(GL_LEQUAL),
            C::TexEnvi(GL_TEXTURE_ENV, GL_TEXTURE_ENV_MODE, GL_REPLACE),
            C::Color4ub(255, 255, 255, 255),
        ]);
        assert_eq!(gl.commands, expected);
    }

    #[test]
    fn real_sprite_gl_lightmap_pass_and_fog() {
        let plan = sprite_gl_plan(K_RENDER_NORMAL, DrawType::AlphaTest, FaceType::CullFront);
        assert_eq!(plan.blend, BlendMode::Disabled);
        assert!(plan.alpha_test_enabled);
        let q = sprite_quad(&frame(3, 1, 1, 1.0, -1.0, -1.0, 1.0), [0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], 1.0, [0.5, 0.25, 0.125, 1.0], true);
        let mk = |gl_plan: SpriteGlPlan, quad: SpriteQuad| SpriteDrawResult {
            quads: vec![quad],
            gl_plan,
            origin: [0.0; 3],
            alpha: 255,
            scale: 1.0,
            lerp_frac: 1.0,
            has_lightmap: true,
            invisible_upright: false,
            sprite_models_drawn: 1,
            sprite_polys: 1,
        };
        // drawTrans=true: DepthMask(true) до квада, DepthMask(false) после, fog не восстанавливается.
        let mut gl = RealSpriteGl::recording();
        gl.draw_trans = true;
        gl.fog_enabled = true;
        emit_sprite_quads(&mk(plan, q.clone()), &mut gl);
        let pos = |c: SpriteGlCommand| gl.commands.iter().position(|x| *x == c).expect("command present");
        let dm_true = pos(SpriteGlCommand::DepthMask(true));
        let begin = pos(SpriteGlCommand::Begin(GL_QUADS));
        let end = pos(SpriteGlCommand::End);
        let dm_false = pos(SpriteGlCommand::DepthMask(false));
        assert!(dm_true < begin && end < dm_false, "{dm_true} {begin} {end} {dm_false}");
        pos(SpriteGlCommand::AlphaFunc(GL_GEQUAL, 0.5));
        pos(SpriteGlCommand::DepthFunc(GL_EQUAL));
        pos(SpriteGlCommand::BlendFunc(GL_ZERO, GL_SRC_COLOR));
        pos(SpriteGlCommand::Disable(GL_BLEND));
        assert_eq!(gl.commands.last(), Some(&SpriteGlCommand::Color4ub(255, 255, 255, 255)));
        // drawTrans=false + fog_enabled: финальная команда — Enable(GL_FOG).
        let mut gl2 = RealSpriteGl::recording();
        gl2.fog_enabled = true;
        let qn = SpriteQuad { lightmap_pass: false, ..q };
        emit_sprite_quads(&mk(plan, qn), &mut gl2);
        assert_eq!(gl2.commands.last(), Some(&SpriteGlCommand::Enable(GL_FOG)));
        assert!(!gl2.commands.contains(&SpriteGlCommand::DepthMask(true)));
    }

    #[test]
    fn strip_extension_cases() {
        assert_eq!(strip_extension("sprites/boom.spr"), "sprites/boom");
        assert_eq!(strip_extension("sprites/boom"), "sprites/boom");
        assert_eq!(strip_extension("a.b/c"), "a.b/c");
    }
}
