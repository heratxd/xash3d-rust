//! Порт `xash3d/engine/client/gl_decals.c` (1296 строк) — декали на BSP:
//! пул `decal_t`, привязка к поверхностям, базис текстуры декали,
//! Sutherland–Hodgman клиппинг полигона поверхности в пространство
//! текстуры декали (реальная математика, вершины на выходе),
//! построение CPU-mesh декали, рекурсивный спуск по BSP-узлам,
//! сериализация в `decallist_t`.
//!
//! GL-вызовы (`GL_Bind`, `pgl*`, `R_AddDecalVBO` из `gl_rsurf.c`), текстуры
//! (`R_GetTextureParms`/`R_GetTexture`), сущности/модели
//! (`CL_GetEntityByIndex`/`Mod_Handle`/`cl.worldmodel`) вынесены в локальные
//! трейты [`DecalTextureHost`], [`DecalGlHost`], [`DecalWorldHost`].
//! Реализации: [`RealDecalGl`] — прямой FFI в libGL (стиль W3-B003 `RealGl`)
//! плюс [`DecalVboStaging`] (CPU-слоты пула VBO из `gl_rsurf.c`);
//! [`RegistryDecalTextureHost`]/[`RegistryDecalWorldHost`] — реестр-хосты
//! (интегратор заполняет из `gl_image.c`/клиента). Дефолты трейтов —
//! узкие швы без паник: текстуры → пусто, мир → `None`, GL → no-op
//! (пустой хост `Todo*` сохранён как легаси-имя пустого/неподключённого
//! хоста). Реальные структуры движка
//! (`msurface_t`, `mnode_t`, `mplane_t`, `mtexinfo_t`, `glpoly_t`/`glvert_t`,
//! `decal_t`, `decallist_t`, `model_t`) заменены минимальными типами -
//! все помечены `dedup` (при интеграции заменить общими).
//!
//! Сохранённые как есть особенности оригинала (см. SUMMARY.md):
//! - `R_ClipIntersect` для TOP/BOTTOM: `out[5] = one[5] + (two[4] - one[5])*t`
//!   (подставляется `two[4]` (v), а не `two[5]` (lmcoord u) — баг C-кода);
//! - `R_DecalIntersect`: `flArea = (vUnionMax[0]-vUnionMin[1])*(...)`
//!   (первый сомножитель с `Min[1]` вместо `Min[0]` — баг C-кода);
//! - строгие неравенства в `R_ClipInside` (вершины ровно на границе — outside);
//! - `VectorLerp` в C правит только xyz, `[3..6]` остаются выставленными вручную.
//!
//! Отличия от C (безопасность Rust): сырой связный список `pnext`/`psurface`
//! заменён индексами в пул/поверхности ([`DecalSystem`]); фиксированные буферы
//! `g_DecalClipVerts[32]` — `Vec` (переполнение в C было UB); `Host_Error`
//! при битой цепочке заменён тихим разрывом/пропуском; защиты от циклов в
//! цепочках (в C — бесконечный цикл); `R_ClearDecals` также сбрасывает
//! головы `surf->pdecals` (в C оставались висячие указатели).

use std::cmp::Ordering;

// ---- константы gl_decals.c -------------------------------------------------
pub const DECAL_OVERLAP_DISTANCE: f32 = 2.0;
pub const DECAL_DISTANCE: f32 = 4.0;
/// `MAX_DECALCLIPVERT` — размер статических буферов в C (в Rust — только константа).
pub const MAX_DECALCLIPVERT: usize = 32;
pub const DECAL_CACHEENTRY: usize = 256;
pub const DECAL_TRANSPARENT_THRESHOLD: u8 = 230;
/// Эмпирические константы минимизации перекрытий (gl_decals.c:29-33).
pub const MAX_OVERLAP_DECALS: i32 = 6;
pub const DECAL_OVERLAP_DIST: i32 = 8;
pub const MIN_DECAL_SCALE: f32 = 0.01;
pub const MAX_DECAL_SCALE: f32 = 16.0;

// ---- dedup: константы из общих заголовков движка ---------------------------
/// dedup: `MAX_RENDER_DECALS` из `protocol.h:117`.
pub const MAX_RENDER_DECALS: usize = 4096;
/// dedup: `MAX_TEXTURES` из `gl_local.h:36`.
pub const MAX_TEXTURES: i32 = 4096;
/// dedup: `VERTEXSIZE` из `com_model.h:33`.
pub const VERTEXSIZE: usize = 7;
/// dedup: `FDECAL_*` из `protocol.h:131-138`.
pub const FDECAL_PERMANENT: u8 = 0x01;
pub const FDECAL_USE_LANDMARK: u8 = 0x02;
pub const FDECAL_DONTSAVE: u8 = 0x04;
pub const FDECAL_USESAXIS: u8 = 0x20;
pub const FDECAL_STUDIO: u8 = 0x40;
pub const FDECAL_LOCAL_SPACE: u8 = 0x80;
/// dedup: `SURF_*` из `bspfile.h:46-54` (`BIT(n)`).
pub const SURF_PLANEBACK: i32 = 1 << 1;
pub const SURF_DRAWSKY: i32 = 1 << 2;
pub const SURF_DRAWTURB: i32 = 1 << 4;
pub const SURF_CONVEYOR: i32 = 1 << 6;
pub const SURF_TRANSPARENT: i32 = 1 << 8;
/// dedup: `MODEL_HAS_ORIGIN = BIT(1)` из `mod_local.h:47`.
pub const MODEL_HAS_ORIGIN: i32 = 1 << 1;
/// dedup: `TF_HAS_ALPHA = (1<<16)` из `render_api.h:117`.
pub const TF_HAS_ALPHA: i32 = 1 << 16;
/// dedup: rendermode enum из `const.h:703-712`.
pub const K_RENDER_NORMAL: i32 = 0;
pub const K_RENDER_TRANS_COLOR: i32 = 1;
pub const K_RENDER_TRANS_TEXTURE: i32 = 2;
pub const K_RENDER_GLOW: i32 = 3;
pub const K_RENDER_TRANS_ALPHA: i32 = 4;
pub const K_RENDER_TRANS_ADD: i32 = 5;

// ---- минимальные типы (dedup) ----------------------------------------------
pub type Vec2 = [f32; 2];
pub type Vec3 = [f32; 3];
pub type Vec4 = [f32; 4];
/// Вершина декали: `[x y z u v lm_u lm_v]` (`VERTEXSIZE` float в C).
pub type Vertex = [f32; VERTEXSIZE];

/// dedup: `mplane_t` (подмножество полей) из `com_model.h:47`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plane {
    pub normal: Vec3,
    pub dist: f32,
}
impl Default for Plane {
    fn default() -> Self {
        Self { normal: [0.0, 0.0, 1.0], dist: 0.0 }
    }
}

/// dedup: `texture_t` поверхности (подмножество) + `mtexinfo_t::vecs`
/// из `com_model.h:67-92`. `width/height` — текстура поверхности
/// (`surf->texinfo->texture->width`), нужны для `sccoord` в меши.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfTexInfo {
    pub vecs: [Vec4; 2],
    pub texture_width: u32,
    pub texture_height: u32,
}
impl Default for SurfTexInfo {
    fn default() -> Self {
        Self { vecs: [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0]], texture_width: 1, texture_height: 1 }
    }
}

/// dedup: `glvert_t` из `com_model.h:96`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct GlVert {
    pub vertex: Vec3,
    pub normal: Vec3,
    pub stcoord: Vec2,
    pub lmcoord: Vec2,
    pub sccoord: Vec2,
    pub tangent: Vec3,
    pub binormal: Vec3,
    pub color: [u8; 4],
}

/// dedup: `msurfmesh_t` из `com_model.h:209` (без `next`-цепочки и
/// `startVert/startElem`; `surf` — индекс поверхности в [`DecalSystem::surfaces`]).
#[derive(Debug, Clone, PartialEq)]
pub struct SurfaceMesh {
    pub num_verts: usize,
    pub num_elems: usize,
    pub verts: Vec<GlVert>,
    pub elems: Vec<u16>,
    pub surf: usize,
}

/// dedup: `decal_s` / `decal_t` из `com_model.h:138`.
/// `pnext` — индекс следующего в пуле, `psurface` — индекс поверхности
/// (в C — указатели).
#[derive(Debug, Clone, PartialEq)]
pub struct Decal {
    pub pnext: Option<usize>,
    pub psurface: Option<usize>,
    pub dx: f32,
    pub dy: f32,
    pub scale: f32,
    pub texture: i16,
    pub flags: u8,
    pub entity_index: i16,
    pub position: Vec3,
    pub saxis: Vec3,
    pub mesh: Option<Box<SurfaceMesh>>,
    pub reserved: [i32; 4],
}
impl Default for Decal {
    fn default() -> Self {
        Self {
            pnext: None,
            psurface: None,
            dx: 0.0,
            dy: 0.0,
            scale: 0.0,
            texture: 0,
            flags: 0,
            entity_index: 0,
            position: [0.0; 3],
            saxis: [0.0; 3],
            mesh: None,
            reserved: [0; 4],
        }
    }
}

/// dedup: `msurface_s` / `msurface_t` (подмножество + `pdecals` как индекс
/// головы в пуле) из `com_model.h:175`. `poly_verts` — `polys->verts[0..numverts]`
/// (xyz; страйд `VERTEXSIZE` в C, читаются только первые 3 компоненты).
#[derive(Debug, Clone, PartialEq)]
pub struct DecalSurface {
    pub flags: i32,
    pub plane: Plane,
    pub texinfo: SurfTexInfo,
    pub poly_verts: Vec<Vec3>,
    pub texturemins: [i16; 2],
    pub extents: [i16; 2],
    pub light_s: i32,
    pub light_t: i32,
    pub pdecals: Option<usize>,
}
impl Default for DecalSurface {
    fn default() -> Self {
        Self {
            flags: 0,
            plane: Plane::default(),
            texinfo: SurfTexInfo::default(),
            poly_verts: Vec::new(),
            texturemins: [0; 2],
            extents: [0; 2],
            light_s: 0,
            light_t: 0,
            pdecals: None,
        }
    }
}

/// dedup: `mnode_s` (подмножество) из `com_model.h:117`.
/// `contents < 0` — лист; `children` — индексы в `DecalModel::nodes`
/// (`None` вместо лидер-указателя — защита).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BspNode {
    pub contents: i32,
    pub plane: Plane,
    pub children: [Option<usize>; 2],
    pub firstsurface: usize,
    pub numsurfaces: usize,
}
impl Default for BspNode {
    fn default() -> Self {
        Self { contents: 0, plane: Plane::default(), children: [None, None], firstsurface: 0, numsurfaces: 0 }
    }
}

/// dedup: `model_t` для декалей (подмножество): тип, флаг origin,
/// `hulls[0].firstclipnode`, диапазон модельных поверхностей.
#[derive(Debug, Clone, PartialEq)]
pub struct DecalModel {
    pub is_brush: bool,
    pub has_origin: bool,
    pub nodes: Vec<BspNode>,
    pub first_clip_node: usize,
    pub first_model_surface: usize,
    pub num_model_surfaces: usize,
}
impl Default for DecalModel {
    fn default() -> Self {
        Self { is_brush: true, has_origin: false, nodes: Vec::new(), first_clip_node: 0, first_model_surface: 0, num_model_surfaces: 0 }
    }
}

/// `decalinfo_t` из gl_decals.c:42 (локальная структура файла).
/// `model` — индекс модели в [`DecalSystem::models`] (`m_pModel`).
/// Поля `m_Flags` в C — `int`, в `decal_t.flags` при записи усекается до `u8`.
#[derive(Debug, Clone, PartialEq)]
pub struct DecalInfo {
    pub position: Vec3,
    pub saxis: Vec3,
    pub model: Option<usize>,
    pub texture: i32,
    pub size: i32,
    pub flags: i32,
    pub entity: i32,
    pub scale: f32,
    pub decal_width: i32,
    pub decal_height: i32,
    pub basis: [Vec3; 3],
}
impl Default for DecalInfo {
    fn default() -> Self {
        Self {
            position: [0.0; 3],
            saxis: [0.0; 3],
            model: None,
            texture: 0,
            size: 0,
            flags: 0,
            entity: 0,
            scale: 1.0,
            decal_width: 0,
            decal_height: 0,
            basis: [[0.0; 3]; 3],
        }
    }
}

/// dedup: `modelstate_s` (12 байт) из `render_api.h:136`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ModelState {
    pub sequence: i16,
    pub frame: i16,
    pub blending: [u8; 2],
    pub controller: [u8; 4],
    pub body: u8,
    pub skin: u8,
}

/// dedup: `decallist_s` / `decallist_t` из `render_api.h:146`.
/// `name` — C-строка в `[u8;64]` с NUL.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DecalListEntry {
    pub position: Vec3,
    pub name: [u8; 64],
    pub entity_index: i16,
    pub depth: u8,
    pub flags: u8,
    pub scale: f32,
    pub impact_plane_normal: Vec3,
    pub studio_state: ModelState,
}
impl Default for DecalListEntry {
    fn default() -> Self {
        Self {
            position: Default::default(),
            name: [0; 64],
            entity_index: 0,
            depth: 0,
            flags: 0,
            scale: 0.0,
            impact_plane_normal: Default::default(),
            studio_state: ModelState::default(),
        }
    }
}
impl DecalListEntry {
    pub fn name_str(&self) -> &str {
        let end = self.name.iter().position(|&c| c == 0).unwrap_or(self.name.len());
        std::str::from_utf8(&self.name[..end]).unwrap_or("")
    }
    /// Как `Q_strncpy(out, base, len+1)` + NUL у вызывающего; здесь усечение до 63 байт.
    pub fn set_name(&mut self, s: &str) {
        self.name = [0; 64];
        let b = s.as_bytes();
        let n = b.len().min(63);
        self.name[..n].copy_from_slice(&b[..n]);
    }
}

/// dedup: `cl_entity_t` для `R_DecalShoot` (подмножество).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct DecalEntity {
    pub origin: Vec3,
    pub angles: Vec3,
    pub model_index: i32,
}

/// Опции, которые в C берутся из глобального состояния (`cls.state`,
/// `glState.stencilEnabled`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DecalShootOpts {
    /// `cls.state == ca_connected` — режим восстановления (дедуп в `R_DecalSurface`).
    pub restore_mode: bool,
    /// `glState.stencilEnabled`.
    pub stencil_enabled: bool,
}

// ---- dedup: мат. хелперы (mathlib.h / matrixlib.c) --------------------------
/// dedup: `DotProduct` (vec3).
#[inline]
pub fn dot3(a: &Vec3, b: &Vec3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
/// dedup: `CrossProduct`.
#[inline]
pub fn cross3(a: &Vec3, b: &Vec3) -> Vec3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
#[inline]
pub fn vec_add(a: &Vec3, b: &Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
#[inline]
pub fn vec_sub(a: &Vec3, b: &Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
#[inline]
pub fn vec_scale(a: &Vec3, s: f32) -> Vec3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
#[inline]
pub fn vec_neg(a: &Vec3) -> Vec3 {
    [-a[0], -a[1], -a[2]]
}
/// dedup: `VectorLength` = `sqrt(DotProduct(v,v))`.
#[inline]
pub fn vec_length(a: &Vec3) -> f32 {
    dot3(a, a).sqrt()
}
#[inline]
pub fn vec_is_null(a: &Vec3) -> bool {
    a[0] == 0.0 && a[1] == 0.0 && a[2] == 0.0
}
/// dedup: `bound(min,x,max)`.
#[inline]
pub fn bound(min: f32, x: f32, max: f32) -> f32 {
    x.clamp(min, max)
}
/// dedup: `rsqrt` из `mathlib.c:155` (fast inverse sqrt, 1 итерация Ньютона).
pub fn rsqrt(number: f32) -> f32 {
    if number == 0.0 {
        return 0.0;
    }
    let x = number * 0.5;
    let i = (number.to_bits() as i32) >> 1;
    let i = 0x5f3759dfi32.wrapping_sub(i);
    let mut y = f32::from_bits(i as u32);
    y = y * (1.5f32 - (x * y * y));
    y
}
/// dedup: `VectorNormalizeFast` (через [`rsqrt`]; нулевой вектор остаётся нулём).
pub fn normalize_fast(v: &Vec3) -> Vec3 {
    let il = rsqrt(dot3(v, v));
    [v[0] * il, v[1] * il, v[2] * il]
}

/// dedup: `FS_FileBase` из `filesystem.c:540` — без пути и расширения
/// (пустой вход -> пустая строка; в C буфер вызывающего не трогается).
pub fn fs_file_base(input: &str) -> String {
    let b = input.as_bytes();
    let len = b.len();
    if len == 0 {
        return String::new();
    }
    let mut end = len - 1;
    while end > 0 && b[end] != b'.' && b[end] != b'/' && b[end] != b'\\' {
        end -= 1;
    }
    if b[end] == b'.' {
        end = end.saturating_sub(1);
    } else {
        end = len - 1;
    }
    let mut start = len - 1;
    while start > 0 && b[start] != b'/' && b[start] != b'\\' {
        start -= 1;
    }
    // стартовая позиция: после последнего разделителя (в C — инвариант на len-1)
    let mut s: isize = (len - 1) as isize;
    while s >= 0 && b[s as usize] != b'/' && b[s as usize] != b'\\' {
        s -= 1;
    }
    start = if s < 0 || (b[s as usize] != b'/' && b[s as usize] != b'\\') {
        0
    } else {
        (s + 1) as usize
    };
    let _ = start.min(end);
    if end < start {
        return String::new();
    }
    String::from_utf8_lossy(&b[start..=end]).into_owned()
}

/// dedup: `matrix4x4` + `Matrix4x4_CreateFromEntity` из `matrixlib.c:345`
/// (ветки по ROLL/PITCH/YAW/FALSE; `SinCosFast*` не воспроизведён — std sin_cos).
pub type Mat4 = [[f32; 4]; 4];
const PITCH: usize = 0;
const YAW: usize = 1;
const ROLL: usize = 2;
pub fn matrix_create_from_entity(angles: &Vec3, origin: &Vec3, scale: f32) -> Mat4 {
    let conv = |deg: f32| deg * (std::f32::consts::PI * 2.0 / 360.0);
    let mut out = [[0.0f32; 4]; 4];
    if angles[ROLL] != 0.0 {
        let (sy, cy) = conv(angles[YAW]).sin_cos();
        let (sp, cp) = conv(angles[PITCH]).sin_cos();
        let (sr, cr) = conv(angles[ROLL]).sin_cos();
        out[0][0] = (cp * cy) * scale;
        out[0][1] = (sr * sp * cy + cr * -sy) * scale;
        out[0][2] = (cr * sp * cy + -sr * -sy) * scale;
        out[0][3] = origin[0];
        out[1][0] = (cp * sy) * scale;
        out[1][1] = (sr * sp * sy + cr * cy) * scale;
        out[1][2] = (cr * sp * sy + -sr * cy) * scale;
        out[1][3] = origin[1];
        out[2][0] = (-sp) * scale;
        out[2][1] = (sr * cp) * scale;
        out[2][2] = (cr * cp) * scale;
        out[2][3] = origin[2];
    } else if angles[PITCH] != 0.0 {
        let (sy, cy) = conv(angles[YAW]).sin_cos();
        let (sp, cp) = conv(angles[PITCH]).sin_cos();
        out[0][0] = (cp * cy) * scale;
        out[0][1] = (-sy) * scale;
        out[0][2] = (sp * cy) * scale;
        out[0][3] = origin[0];
        out[1][0] = (cp * sy) * scale;
        out[1][1] = cy * scale;
        out[1][2] = (sp * sy) * scale;
        out[1][3] = origin[1];
        out[2][0] = (-sp) * scale;
        out[2][1] = 0.0;
        out[2][2] = cp * scale;
        out[2][3] = origin[2];
    } else if angles[YAW] != 0.0 {
        let (sy, cy) = conv(angles[YAW]).sin_cos();
        out[0][0] = cy * scale;
        out[0][1] = (-sy) * scale;
        out[1][0] = sy * scale;
        out[1][1] = cy * scale;
        out[2][2] = scale;
        out[0][3] = origin[0];
        out[1][3] = origin[1];
        out[2][3] = origin[2];
    } else {
        out[0][0] = scale;
        out[0][3] = origin[0];
        out[1][1] = scale;
        out[1][3] = origin[1];
        out[2][2] = scale;
        out[2][3] = origin[2];
    }
    out[3][3] = 1.0;
    out
}
/// dedup: `Matrix4x4_VectorITransform` из `matrixlib.c:268`.
pub fn matrix_vector_itransform(m: &Mat4, v: &Vec3) -> Vec3 {
    let d = [v[0] - m[0][3], v[1] - m[1][3], v[2] - m[2][3]];
    [
        d[0] * m[0][0] + d[1] * m[1][0] + d[2] * m[2][0],
        d[0] * m[0][1] + d[1] * m[1][1] + d[2] * m[2][1],
        d[0] * m[0][2] + d[1] * m[1][2] + d[2] * m[2][2],
    ]
}

// ---- хост-трейты -------------------------------------------------------------
/// dedup/NEEDS: информация `gltexture_t` (`R_GetTexture`), подмножество.
#[derive(Debug, Clone, PartialEq)]
pub struct GlTextureInfo {
    pub width: i32,
    pub height: i32,
    pub name: String,
    pub flags: i32,
    pub fog_params: [u8; 4],
}
impl Default for GlTextureInfo {
    fn default() -> Self {
        Self { width: 0, height: 0, name: String::new(), flags: 0, fog_params: [0; 4] }
    }
}

/// Зависимости gl_decals.c от подсистемы текстур (`gl_image.c`).
/// Дефолты трейта — узкий шов без паник: нет текстуры = `(0, 0)` / пустая
/// [`GlTextureInfo`] (в C `R_GetTexture` на битом индексе — `ASSERT`,
/// здесь безопасный пустой результат). Интегратор переопределяет методы
/// поверх `r_textures[]` или использует [`RegistryDecalTextureHost`].
pub trait DecalTextureHost {
    /// `R_GetTextureParms(&w, &h, texture)`.
    fn texture_parms(&self, _texture: i32) -> (i32, i32) {
        (0, 0)
    }
    /// `R_GetTexture(texture)`.
    fn get_texture(&self, _texture: i32) -> GlTextureInfo {
        GlTextureInfo::default()
    }
}

/// Реестр текстур: индекс движка -> [`GlTextureInfo`] (интегратор заполняет
/// из `r_textures[]` при загрузке текстур). Промах по индексу = пустой
/// результат трейта (не паника).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RegistryDecalTextureHost {
    pub textures: HashMap<i32, GlTextureInfo>,
}
impl RegistryDecalTextureHost {
    pub fn new() -> Self {
        Self { textures: HashMap::new() }
    }
    pub fn register(&mut self, texture: i32, info: GlTextureInfo) {
        self.textures.insert(texture, info);
    }
    pub fn with_texture(mut self, texture: i32, info: GlTextureInfo) -> Self {
        self.register(texture, info);
        self
    }
}
impl DecalTextureHost for RegistryDecalTextureHost {
    fn texture_parms(&self, texture: i32) -> (i32, i32) {
        match self.textures.get(&texture) {
            Some(t) => (t.width, t.height),
            None => (0, 0),
        }
    }
    fn get_texture(&self, texture: i32) -> GlTextureInfo {
        self.textures.get(&texture).cloned().unwrap_or_default()
    }
}
/// Легаси-имя пустого текстурного хоста; теперь это пустой реестр
/// (промахи дают пустой результат, а не панику).
pub type TodoDecalTextureHost = RegistryDecalTextureHost;

/// Возможности GL-стейта, используемые gl_decals.c.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlCap {
    Blend,
    AlphaTest,
    Texture2d,
    PolygonOffsetFill,
    StencilTest,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlendFactor {
    SrcAlpha,
    OneMinusSrcAlpha,
    DstColor,
    SrcColor,
    One,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TexEnvMode {
    Modulate,
    Replace,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CullMode {
    None,
    Front,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StencilFunc {
    Always,
    Equal,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StencilOp {
    Keep,
    Replace,
    Decr,
}

/// GL-зависимости gl_decals.c. Логика функций (`DrawSingleDecal`,
/// `DrawSurfaceDecals`, точка вызова `R_AddDecalVBO`) реализована против
/// этого трейта. Дефолты — no-op шов «GL не подключён» (immediate-рисование
/// пропускается тихо, без паники); реальный GL — [`RealDecalGl`].
/// `add_decal_vbo` остаётся швом renderer-батча (`gl_rsurf.c` владеет
/// глобальным пулом `vbos.decaldata`): дефолт просто проксирует mesh-вызов
/// в него, а [`RealDecalGl`] переопределяет [`DecalGlHost::add_decal_vbo_mesh`]
/// и грузит вершины через [`RealDecalGl::upload_decal_verts`].
pub trait DecalGlHost {
    /// `R_AddDecalVBO(pdecal, surf)` из `gl_rsurf.c` — GL upload в VBO.
    /// Шов renderer-батча: сам по себе (без вершин) ничего не грузит;
    /// вершины приходят в [`DecalGlHost::add_decal_vbo_mesh`].
    fn add_decal_vbo(&mut self, _decal_idx: usize, _surf_idx: usize) {}
    /// Mesh-вариант `R_AddDecalVBO`: [`DecalSystem::add_decal_to_surface`]
    /// передаёт сюда вершины из `R_DecalSetupVerts`. Дефолт проксирует
    /// в индексированный [`DecalGlHost::add_decal_vbo`] (совместимость
    /// с хостами, писавшими только его).
    fn add_decal_vbo_mesh(&mut self, decal_idx: usize, surf_idx: usize, _verts: &[Vertex]) {
        self.add_decal_vbo(decal_idx, surf_idx);
    }
    /// `GL_Bind(tmu, texnum)`; `tmu < 0` — `GL_KEEP_UNIT` (активный юнит не трогать).
    fn bind_texture(&mut self, _texture_unit: i32, _texture: i32) {}
    fn begin_polygon(&mut self) {}
    fn end(&mut self) {}
    fn tex_coord2f(&mut self, _u: f32, _v: f32) {}
    fn vertex3f(&mut self, _v: &Vec3) {}
    fn depth_mask(&mut self, _enable: bool) {}
    fn enable(&mut self, _cap: GlCap) {}
    fn disable(&mut self, _cap: GlCap) {}
    fn blend_func(&mut self, _src: BlendFactor, _dst: BlendFactor) {}
    fn tex_env_mode(&mut self, _mode: TexEnvMode) {}
    fn cull(&mut self, _mode: CullMode) {}
    fn stencil_func(&mut self, _func: StencilFunc, _reference: i32, _mask: u32) {}
    fn stencil_op(&mut self, _fail: StencilOp, _zfail: StencilOp, _zpass: StencilOp) {}
    fn color_mask(&mut self, _r: bool, _g: bool, _b: bool, _a: bool) {}
}
/// Легаси-имя пустого GL-хоста: наследует no-op дефолты трейта
/// (GL не подключён). Для реального GL — [`RealDecalGl`].
pub struct TodoDecalGlHost;
impl DecalGlHost for TodoDecalGlHost {}
/// Читаемое имя того же пустого хоста.
pub type NoOpDecalGlHost = TodoDecalGlHost;

/// Зависимости `R_DecalShoot` от мира: сущности, модели, worldmodel.
/// Дефолты трейта — узкий шов без паник: `None` = «не найдено» (в C —
/// NULL-результаты `CL_GetEntityByIndex`/`Mod_Handle`); интегратор
/// переопределяет поверх клиента или использует [`RegistryDecalWorldHost`].
pub trait DecalWorldHost {
    /// `CL_GetEntityByIndex(entityIndex)`.
    fn entity_by_index(&self, _entity_index: i32) -> Option<DecalEntity> {
        None
    }
    /// `Mod_Handle(modelIndex)` -> индекс в [`DecalSystem::models`].
    fn model_by_index(&self, _model_index: i32) -> Option<usize> {
        None
    }
    /// `cl.worldmodel`.
    fn world_model(&self) -> Option<usize> {
        None
    }
}

/// Реестр мира: сущности по индексу, модели (engine modelIndex ->
/// индекс в [`DecalSystem::models`]) и worldmodel. Промах = `None`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RegistryDecalWorldHost {
    pub entities: HashMap<i32, DecalEntity>,
    pub models: HashMap<i32, usize>,
    pub world: Option<usize>,
}
impl RegistryDecalWorldHost {
    pub fn new() -> Self {
        Self { entities: HashMap::new(), models: HashMap::new(), world: None }
    }
    pub fn register_entity(&mut self, index: i32, entity: DecalEntity) {
        self.entities.insert(index, entity);
    }
    pub fn register_model(&mut self, model_index: i32, model_idx: usize) {
        self.models.insert(model_index, model_idx);
    }
    pub fn set_world_model(&mut self, model_idx: Option<usize>) {
        self.world = model_idx;
    }
}
impl DecalWorldHost for RegistryDecalWorldHost {
    fn entity_by_index(&self, entity_index: i32) -> Option<DecalEntity> {
        self.entities.get(&entity_index).copied()
    }
    fn model_by_index(&self, model_index: i32) -> Option<usize> {
        self.models.get(&model_index).copied()
    }
    fn world_model(&self) -> Option<usize> {
        self.world
    }
}
/// Легаси-имя пустого мирового хоста; теперь это пустой реестр
/// (все запросы дают `None`, выстрел декали тихо отклоняется).
pub type TodoDecalWorldHost = RegistryDecalWorldHost;

// ---- реальный OpenGL FFI (platform realization, стиль W3-B003 RealGl) ----
//
// Контекст крейт не создаёт и не требует: все вызовы идут в текущий
// контекст, который создал интегратор (glX/EGL/SDL). Immediate-режим
// (`glBegin(GL_POLYGON)` и т.д.) повторяет `DrawSingleDecal`/
// `DrawSurfaceDecals` из gl_decals.c 1-в-1 через pgl*-обёртки оригинала.

use std::collections::HashMap;
use std::ffi::c_void;

/// GL enum (как в W3-B003).
pub type GlEnum = u32;
pub const GL_TEXTURE_2D: GlEnum = 0x0DE1;
pub const GL_TEXTURE_ENV: GlEnum = 0x2300;
pub const GL_TEXTURE_ENV_MODE: GlEnum = 0x2200;
pub const GL_MODULATE: GlEnum = 0x2100;
pub const GL_REPLACE: GlEnum = 0x1E01;
pub const GL_BLEND: GlEnum = 0x0BE2;
pub const GL_ALPHA_TEST: GlEnum = 0x0BC0;
pub const GL_POLYGON_OFFSET_FILL: GlEnum = 0x8037;
pub const GL_STENCIL_TEST: GlEnum = 0x0B90;
pub const GL_CULL_FACE: GlEnum = 0x0B44;
pub const GL_FRONT: GlEnum = 0x0404;
pub const GL_NONE_ENUM: GlEnum = 0;
pub const GL_POLYGON: GlEnum = 0x0009;
pub const GL_SRC_ALPHA: GlEnum = 0x0303;
pub const GL_ONE_MINUS_SRC_ALPHA: GlEnum = 0x0301;
pub const GL_DST_COLOR: GlEnum = 0x0306;
pub const GL_SRC_COLOR: GlEnum = 0x0300;
pub const GL_ONE: GlEnum = 0x0001;
pub const GL_ALWAYS: GlEnum = 0x0207;
pub const GL_EQUAL: GlEnum = 0x0202;
pub const GL_KEEP: GlEnum = 0x1E00;
pub const GL_DECR: GlEnum = 0x1E03;
pub const GL_TEXTURE0: GlEnum = 0x84C0;
pub const GL_ARRAY_BUFFER: GlEnum = 0x8892;
pub const GL_STATIC_DRAW: GlEnum = 0x88E4;

/// `GlCap` -> GL enum способности.
pub fn gl_cap_value(cap: GlCap) -> GlEnum {
    match cap {
        GlCap::Blend => GL_BLEND,
        GlCap::AlphaTest => GL_ALPHA_TEST,
        GlCap::Texture2d => GL_TEXTURE_2D,
        GlCap::PolygonOffsetFill => GL_POLYGON_OFFSET_FILL,
        GlCap::StencilTest => GL_STENCIL_TEST,
    }
}
/// `BlendFactor` -> GL enum фактора смешивания.
pub fn blend_factor_value(f: BlendFactor) -> GlEnum {
    match f {
        BlendFactor::SrcAlpha => GL_SRC_ALPHA,
        BlendFactor::OneMinusSrcAlpha => GL_ONE_MINUS_SRC_ALPHA,
        BlendFactor::DstColor => GL_DST_COLOR,
        BlendFactor::SrcColor => GL_SRC_COLOR,
        BlendFactor::One => GL_ONE,
    }
}
/// `TexEnvMode` -> GL enum режима среды текстуры.
pub fn tex_env_mode_value(m: TexEnvMode) -> GlEnum {
    match m {
        TexEnvMode::Modulate => GL_MODULATE,
        TexEnvMode::Replace => GL_REPLACE,
    }
}
/// `CullMode` -> аргумент `GL_Cull`: `None` = `GL_NONE` (0, cull выключен),
/// `Front` = `GL_FRONT`.
pub fn cull_face_value(m: CullMode) -> GlEnum {
    match m {
        CullMode::None => GL_NONE_ENUM,
        CullMode::Front => GL_FRONT,
    }
}
/// `StencilFunc` -> GL enum функции сравнения трафарета.
pub fn stencil_func_value(f: StencilFunc) -> GlEnum {
    match f {
        StencilFunc::Always => GL_ALWAYS,
        StencilFunc::Equal => GL_EQUAL,
    }
}
/// `StencilOp` -> GL enum операции трафарета (`Replace` = `GL_REPLACE`).
pub fn stencil_op_value(op: StencilOp) -> GlEnum {
    match op {
        StencilOp::Keep => GL_KEEP,
        StencilOp::Replace => GL_REPLACE,
        StencilOp::Decr => GL_DECR,
    }
}
/// Номер TMU -> `GL_TEXTURE0 + unit` (отрицательный unit здесь не нужен:
/// `GL_KEEP_UNIT` обрабатывает сама реализация `bind_texture`).
pub fn gl_texture_unit_value(unit: i32) -> GlEnum {
    GL_TEXTURE0 + unit.max(0) as GlEnum
}

#[link(name = "GL")]
extern "C" {
    fn glActiveTexture(texture: GlEnum);
    fn glBindTexture(target: GlEnum, texture: u32);
    fn glEnable(cap: GlEnum);
    fn glDisable(cap: GlEnum);
    fn glBegin(mode: GlEnum);
    fn glEnd();
    fn glTexCoord2f(s: f32, t: f32);
    fn glVertex3fv(v: *const f32);
    fn glDepthMask(flag: u8);
    fn glBlendFunc(src: GlEnum, dst: GlEnum);
    fn glTexEnvi(target: GlEnum, pname: GlEnum, param: i32);
    fn glCullFace(mode: GlEnum);
    fn glStencilFunc(func: GlEnum, reference: i32, mask: u32);
    fn glStencilOp(fail: GlEnum, zfail: GlEnum, zpass: GlEnum);
    fn glColorMask(r: u8, g: u8, b: u8, a: u8);
    fn glGenBuffers(n: i32, buffers: *mut u32);
    fn glDeleteBuffers(n: i32, buffers: *const u32);
    fn glBindBuffer(target: GlEnum, buffer: u32);
    fn glBufferData(target: GlEnum, size: isize, data: *const c_void, usage: GlEnum);
    fn glBufferSubData(target: GlEnum, offset: isize, size: isize, data: *const c_void);
    fn glGetError() -> GlEnum;
}

/// `DECAL_VERTS_CUT` из `gl_rsurf.c:1840` — вершин декали в одном слоте
/// пула VBO; больше — слот помечается `-1` (fallback на client arrays).
pub const DECAL_VERTS_CUT: usize = 8;
/// Байтов в одной вершине при загрузке в пул: `VERTEXSIZE` float, как
/// `Q_memcpy(..., v + i * VERTEXSIZE, VERTEXSIZE * 4)` в C. Interleaved
/// `vbovertex_t` (страйд `sizeof(vbovertex_t)`) — layout renderer-батча.
pub const DECAL_VERTEX_STRIDE_BYTES: usize = VERTEXSIZE * 4;
/// Смещение слота декали в пуле под `glBufferSubData` (в байтах).
pub fn decal_vbo_slot_offset(decal_idx: usize) -> usize {
    decal_idx
        .saturating_mul(DECAL_VERTS_CUT)
        .saturating_mul(DECAL_VERTEX_STRIDE_BYTES)
}

/// CPU-сторона пула `vbos.decaldata` из `gl_rsurf.c`: `slots[i]` —
/// `decals[i].numVerts` (`-1` = fallback при превышении `DECAL_VERTS_CUT`),
/// `verts` — `decalarray` (`MAX_RENDER_DECALS * DECAL_VERTS_CUT` вершин).
/// Чистая логика слотов тестируется без GL-контекста; загрузку в буфер
/// выполняет [`RealDecalGl::upload_decal_verts`].
#[derive(Debug, Clone, PartialEq)]
pub struct DecalVboStaging {
    pub slots: Vec<i32>,
    pub verts: Vec<Vertex>,
}
impl Default for DecalVboStaging {
    fn default() -> Self {
        Self::new(0)
    }
}
impl DecalVboStaging {
    pub fn new(max_decals: usize) -> Self {
        Self {
            slots: vec![0; max_decals],
            verts: vec![[0.0; VERTEXSIZE]; max_decals.saturating_mul(DECAL_VERTS_CUT)],
        }
    }
    /// Число слотов пула.
    pub fn capacity(&self) -> usize {
        self.slots.len()
    }
    /// `decals[idx].numVerts`; вне пула — `-1` (fallback-сентинел C).
    pub fn num_verts(&self, decal_idx: usize) -> i32 {
        self.slots.get(decal_idx).copied().unwrap_or(-1)
    }
    /// Копирует вершины в слот декали (как `Q_memcpy` в `R_AddDecalVBO`).
    /// `verts.len() > DECAL_VERTS_CUT` (или декаль вне пула) -> слот `-1`
    /// и возврат `-1`; иначе слот = число вершин и возврат его же.
    pub fn push_decal(&mut self, decal_idx: usize, verts: &[Vertex]) -> i32 {
        if decal_idx >= self.slots.len() || verts.len() > DECAL_VERTS_CUT {
            if decal_idx < self.slots.len() {
                self.slots[decal_idx] = -1;
            }
            return -1;
        }
        let base = decal_idx * DECAL_VERTS_CUT;
        self.verts[base..base + verts.len()].copy_from_slice(verts);
        self.slots[decal_idx] = verts.len() as i32;
        verts.len() as i32
    }
    /// Вершины слота (пусто при `-1`/нуле вершин/вне пула).
    pub fn slot_slice(&self, decal_idx: usize) -> &[Vertex] {
        let n = self.num_verts(decal_idx);
        if n <= 0 || decal_idx >= self.slots.len() {
            return &[];
        }
        let base = decal_idx * DECAL_VERTS_CUT;
        &self.verts[base..base + n as usize]
    }
    /// Длина данных слота для `glBufferSubData` (0 при `-1`/пустом слоте).
    pub fn byte_len(&self, decal_idx: usize) -> usize {
        let n = self.num_verts(decal_idx);
        if n <= 0 {
            0
        } else {
            n as usize * DECAL_VERTEX_STRIDE_BYTES
        }
    }
    /// Полный размер пула в байтах (размер аргумента `glBufferData`).
    pub fn byte_size(&self) -> usize {
        self.slots.len() * DECAL_VERTS_CUT * DECAL_VERTEX_STRIDE_BYTES
    }
    /// Сбросить все слоты (как освобождение `decaldata` в `R_ClearVBO`).
    pub fn clear(&mut self) {
        self.slots.iter_mut().for_each(|s| *s = 0);
        self.verts.iter_mut().for_each(|v| *v = [0.0; VERTEXSIZE]);
    }
}

/// Реальный GL-хост поверх [`DecalGlHost`]: каждый метод — прямой вызов
/// соответствующего `gl*` в текущий контекст (как `RealGl` в W3-B003;
/// интегратор заранее создаёт контекст glX/EGL/SDL). Биндинг текстур:
/// `bind_texture(unit, texture)` резолвит индекс текстуры движка в GL-имя
/// через реестр `textures` (аналог `r_textures[texnum].texnum` в `GL_Bind`);
/// `texture <= 0` или промах реестра -> `default_texture` (аналог
/// `tr.defaultTexture` в C; 0 = GL_TEXTURE_NONE по умолчанию).
/// VBO-пул декалей создаётся [`RealDecalGl::create_decal_vbo`], вершины
/// грузятся [`RealDecalGl::upload_decal_verts`] (вызывается из
/// `add_decal_vbo_mesh`); пока буфер не создан, upload повторяет C-семантику
/// `if (!vbos.decaldata) return;` — слот не трогается.
#[derive(Debug, Clone)]
pub struct RealDecalGl {
    pub textures: HashMap<i32, u32>,
    pub default_texture: u32,
    decal_vbo: u32,
    staging: DecalVboStaging,
}
impl RealDecalGl {
    pub fn new() -> Self {
        Self {
            textures: HashMap::new(),
            default_texture: 0,
            decal_vbo: 0,
            staging: DecalVboStaging::new(MAX_RENDER_DECALS),
        }
    }
    /// Реестр текстур из готовой карты «индекс движка -> GL-имя».
    pub fn from_texture_map(textures: HashMap<i32, u32>) -> Self {
        Self { textures, ..Self::new() }
    }
    pub fn register_texture(&mut self, texture: i32, gl_name: u32) {
        self.textures.insert(texture, gl_name);
    }
    pub fn set_default_texture(&mut self, gl_name: u32) {
        self.default_texture = gl_name;
    }
    /// GL-имя текстуры: зарегистрированное, иначе `default_texture`
    /// (в т.ч. для `texture <= 0`, как `tr.defaultTexture` в `GL_Bind`).
    pub fn texture_name(&self, texture: i32) -> u32 {
        if texture <= 0 {
            return self.default_texture;
        }
        self.textures.get(&texture).copied().unwrap_or(self.default_texture)
    }
    /// Создаёт VBO пула декалей (`glGenBuffers` + `glBufferData` размером
    /// пула, `GL_STATIC_DRAW`) и запоминает его; повторный вызов возвращает
    /// существующий буфер. Возвращает GL-имя буфера.
    pub fn create_decal_vbo(&mut self) -> u32 {
        if self.decal_vbo != 0 {
            return self.decal_vbo;
        }
        let mut id: u32 = 0;
        let size = self.staging.byte_size();
        let data: *const c_void = if size == 0 {
            std::ptr::null()
        } else {
            self.staging.verts.as_ptr().cast()
        };
        unsafe {
            glGenBuffers(1, &mut id);
            glBindBuffer(GL_ARRAY_BUFFER, id);
            glBufferData(GL_ARRAY_BUFFER, size as isize, data, GL_STATIC_DRAW);
            glBindBuffer(GL_ARRAY_BUFFER, 0);
        }
        self.decal_vbo = id;
        id
    }
    /// Удаляет VBO пула (`glDeleteBuffers`) и сбрасывает staging-слоты.
    pub fn destroy_decal_vbo(&mut self) {
        if self.decal_vbo != 0 {
            unsafe { glDeleteBuffers(1, &self.decal_vbo) };
            self.decal_vbo = 0;
        }
        self.staging.clear();
    }
    pub fn decal_vbo(&self) -> u32 {
        self.decal_vbo
    }
    pub fn staging(&self) -> &DecalVboStaging {
        &self.staging
    }
    /// `R_AddDecalVBO` с готовыми вершинами: стейджинг слота
    /// ([`DecalVboStaging::push_decal`]) + `glBufferSubData` по смещению
    /// слота, затем unbind. Возвращает `numVerts` слота (`-1` = fallback
    /// client arrays при `verts.len() > DECAL_VERTS_CUT`). Без созданного
    /// буфера (`decal_vbo == 0`) слот не трогается — C-семантика
    /// `if (!vbos.decaldata) return;`.
    pub fn upload_decal_verts(&mut self, decal_idx: usize, verts: &[Vertex]) -> i32 {
        if self.decal_vbo == 0 {
            return self.staging.num_verts(decal_idx);
        }
        let n = self.staging.push_decal(decal_idx, verts);
        if n <= 0 {
            return n;
        }
        let offset = decal_vbo_slot_offset(decal_idx);
        let len = self.staging.byte_len(decal_idx);
        let base = decal_idx * DECAL_VERTS_CUT;
        let data = unsafe { self.staging.verts.as_ptr().add(base) }.cast::<c_void>();
        unsafe {
            glBindBuffer(GL_ARRAY_BUFFER, self.decal_vbo);
            glBufferSubData(GL_ARRAY_BUFFER, offset as isize, len as isize, data);
            glBindBuffer(GL_ARRAY_BUFFER, 0);
        }
        n
    }
    /// `glGetError()` текущего контекста (GL_NO_ERROR = 0 при успехе).
    pub fn get_error(&self) -> GlEnum {
        unsafe { glGetError() }
    }
}
impl Default for RealDecalGl {
    fn default() -> Self {
        Self::new()
    }
}
impl DecalGlHost for RealDecalGl {
    /// Индексированный вызов сам по себе вершин не имеет (шов
    /// renderer-батча, `gl_rsurf.c`); реальная загрузка — в
    /// `add_decal_vbo_mesh` ниже, который зовёт `DecalSystem`.
    fn add_decal_vbo(&mut self, _decal_idx: usize, _surf_idx: usize) {}
    fn add_decal_vbo_mesh(&mut self, decal_idx: usize, _surf_idx: usize, verts: &[Vertex]) {
        self.upload_decal_verts(decal_idx, verts);
    }
    fn bind_texture(&mut self, unit: i32, texture: i32) {
        // GL_Bind: tmu != GL_KEEP_UNIT -> GL_SelectTexture(tmu)
        let name = self.texture_name(texture);
        unsafe {
            if unit >= 0 {
                glActiveTexture(gl_texture_unit_value(unit));
            }
            glBindTexture(GL_TEXTURE_2D, name);
        }
    }
    fn begin_polygon(&mut self) {
        unsafe { glBegin(GL_POLYGON) }
    }
    fn end(&mut self) {
        unsafe { glEnd() }
    }
    fn tex_coord2f(&mut self, u: f32, v: f32) {
        unsafe { glTexCoord2f(u, v) }
    }
    fn vertex3f(&mut self, v: &Vec3) {
        unsafe { glVertex3fv(v.as_ptr()) }
    }
    fn depth_mask(&mut self, enable: bool) {
        unsafe { glDepthMask(enable as u8) }
    }
    fn enable(&mut self, cap: GlCap) {
        unsafe { glEnable(gl_cap_value(cap)) }
    }
    fn disable(&mut self, cap: GlCap) {
        unsafe { glDisable(gl_cap_value(cap)) }
    }
    fn blend_func(&mut self, src: BlendFactor, dst: BlendFactor) {
        unsafe { glBlendFunc(blend_factor_value(src), blend_factor_value(dst)) }
    }
    fn tex_env_mode(&mut self, mode: TexEnvMode) {
        unsafe { glTexEnvi(GL_TEXTURE_ENV, GL_TEXTURE_ENV_MODE, tex_env_mode_value(mode) as i32) }
    }
    fn cull(&mut self, mode: CullMode) {
        // GL_Cull (gl_backend.c): GL_NONE(0) -> glDisable(GL_CULL_FACE),
        // иначе glEnable + glCullFace(mode).
        unsafe {
            match mode {
                CullMode::None => glDisable(GL_CULL_FACE),
                CullMode::Front => {
                    glEnable(GL_CULL_FACE);
                    glCullFace(GL_FRONT);
                }
            }
        }
    }
    fn stencil_func(&mut self, func: StencilFunc, reference: i32, mask: u32) {
        unsafe { glStencilFunc(stencil_func_value(func), reference, mask) }
    }
    fn stencil_op(&mut self, fail: StencilOp, zfail: StencilOp, zpass: StencilOp) {
        unsafe { glStencilOp(stencil_op_value(fail), stencil_op_value(zfail), stencil_op_value(zpass)) }
    }
    fn color_mask(&mut self, r: bool, g: bool, b: bool, a: bool) {
        unsafe { glColorMask(r as u8, g as u8, b as u8, a as u8) }
    }
}
/// Короткий алиас в стиле W3-B003, где реальный GL-хост зовётся `RealGl`.
pub type RealGl = RealDecalGl;


// ---- базис и клиппинг (чистая математика) ------------------------------------
/// Clip edges gl_decals.c:36-39 (`LEFT_EDGE=0` и т.д.).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(i32)]
pub enum ClipEdge {
    Left = 0,
    Right = 1,
    Top = 2,
    Bottom = 3,
}
impl ClipEdge {
    pub fn from_i32(v: i32) -> Option<Self> {
        match v {
            0 => Some(Self::Left),
            1 => Some(Self::Right),
            2 => Some(Self::Top),
            3 => Some(Self::Bottom),
            _ => None,
        }
    }
}

/// `R_DecalComputeBasis`: базис текстуры по нормали поверхности и
/// предпочтительной S-оси (или texinfo-векторам поверхности как fallback).
pub fn decal_compute_basis(surf: &DecalSurface, s_axis: Option<&Vec3>) -> [Vec3; 3] {
    let mut basis: [Vec3; 3] = [[0.0; 3]; 3];
    let normal = if surf.flags & SURF_PLANEBACK != 0 {
        vec_neg(&surf.plane.normal)
    } else {
        surf.plane.normal
    };
    basis[2] = normal;

    if let Some(sa) = s_axis {
        // T = S x N
        let t = cross3(sa, &basis[2]);
        if dot3(&t, &t) > 1e-6 {
            // S = N x T
            basis[1] = t;
            basis[0] = cross3(&basis[2], &basis[1]);
            basis[0] = normalize_fast(&basis[0]);
            basis[1] = normalize_fast(&basis[1]);
            return basis;
        }
        // параллельная/антипараллельная ось — fallback ниже
    }

    basis[0] = normalize_fast(&[surf.texinfo.vecs[0][0], surf.texinfo.vecs[0][1], surf.texinfo.vecs[0][2]]);
    basis[1] = normalize_fast(&[surf.texinfo.vecs[1][0], surf.texinfo.vecs[1][1], surf.texinfo.vecs[1][2]]);
    basis
}

/// `R_SetupDecalTextureSpaceBasis`: базис + масштаб мира в uv `[0,1]`.
/// Возвращает `(basis_scaled, decalWorldScale)`.
pub fn setup_decal_texture_space_basis(
    decal: &Decal,
    surf: &DecalSurface,
    texture: i32,
    host: &dyn DecalTextureHost,
) -> ([Vec3; 3], [f32; 2]) {
    let s_axis = if decal.flags & FDECAL_USESAXIS != 0 { Some(&decal.saxis) } else { None };
    let mut basis = decal_compute_basis(surf, s_axis);
    let (width, height) = host.texture_parms(texture);
    let world_scale = [decal.scale / width as f32, decal.scale / height as f32];
    basis[0] = vec_scale(&basis[0], world_scale[0]);
    basis[1] = vec_scale(&basis[1], world_scale[1]);
    (basis, world_scale)
}

/// `R_SetupDecalVertsForMSurface`: вершины поверхности с uv в пространстве декали.
/// `basis` — уже масштабированный [`setup_decal_texture_space_basis`].
pub fn setup_decal_verts_for_msurface(decal: &Decal, surf: &DecalSurface, basis: &[Vec3; 3]) -> Vec<Vertex> {
    let mut out = Vec::with_capacity(surf.poly_verts.len());
    for v in &surf.poly_verts {
        let u = dot3(v, &basis[0]) - decal.dx + 0.5;
        let vv = dot3(v, &basis[1]) - decal.dy + 0.5;
        out.push([v[0], v[1], v[2], u, vv, 0.0, 0.0]);
    }
    out
}

/// `R_SetupDecalClip`: базис + пересчёт `decal.dx/dy` (мутирует декаль).
pub fn setup_decal_clip(
    decal: &mut Decal,
    surf: &DecalSurface,
    texture: i32,
    host: &dyn DecalTextureHost,
) -> ([Vec3; 3], [f32; 2]) {
    let (basis, ws) = setup_decal_texture_space_basis(decal, surf, texture, host);
    decal.dx = dot3(&decal.position, &basis[0]);
    decal.dy = dot3(&decal.position, &basis[1]);
    (basis, ws)
}

/// `R_ClipInside`: строгие неравенства (граница = outside).
pub fn clip_inside(vert: &Vertex, edge: ClipEdge) -> bool {
    match edge {
        ClipEdge::Left => vert[3] > 0.0,
        ClipEdge::Right => vert[3] < 1.0,
        ClipEdge::Top => vert[4] > 0.0,
        ClipEdge::Bottom => vert[4] < 1.0,
    }
}

/// `R_ClipInside` с числовым ребром (неизвестное ребро -> false, как в C).
pub fn clip_inside_i32(vert: &Vertex, edge: i32) -> bool {
    match ClipEdge::from_i32(edge) {
        Some(e) => clip_inside(vert, e),
        None => false,
    }
}

/// `R_ClipIntersect` — точка пересечения отрезка `one`-`two` с ребром.
/// ВНИМАНИЕ: для Top/Bottom воспроизводтся баг C:
/// `out[5] = one[5] + (two[4] - one[5]) * t` (`two[4]`, не `two[5]`).
/// `VectorLerp(one, t, two, out)` в C трогает только xyz — здесь так же.
pub fn clip_intersect(one: &Vertex, two: &Vertex, edge: ClipEdge) -> Vertex {
    let mut out = [0.0f32; VERTEXSIZE];
    let t: f32;
    if (edge as i32) < ClipEdge::Top as i32 {
        if edge == ClipEdge::Left {
            t = (one[3] - 0.0) / (one[3] - two[3]);
            out[3] = 0.0;
            out[5] = 0.0;
        } else {
            t = (one[3] - 1.0) / (one[3] - two[3]);
            out[3] = 1.0;
            out[5] = 1.0;
        }
        out[4] = one[4] + (two[4] - one[4]) * t;
        out[6] = one[6] + (two[6] - one[6]) * t;
    } else {
        if edge == ClipEdge::Top {
            t = (one[4] - 0.0) / (one[4] - two[4]);
            out[4] = 0.0;
            out[6] = 0.0;
        } else {
            t = (one[4] - 1.0) / (one[4] - two[4]);
            out[4] = 1.0;
            out[6] = 1.0;
        }
        out[3] = one[3] + (two[3] - one[3]) * t;
        // BUG оригинала (сохранён): two[4] вместо two[5].
        out[5] = one[5] + (two[4] - one[5]) * t;
    }
    // VectorLerp(one, t, two, out): только xyz.
    out[0] = one[0] + t * (two[0] - one[0]);
    out[1] = one[1] + t * (two[1] - one[1]);
    out[2] = one[2] + t * (two[2] - one[2]);
    out
}

/// `SHClip` — один проход Sutherland–Hodgman по одному ребру.
/// В C `vertCount==0` — UB (`s = &vert[-VERTEXSIZE]`); здесь пустой вход -> пустой выход.
pub fn sh_clip(verts: &[Vertex], edge: ClipEdge) -> Vec<Vertex> {
    if verts.is_empty() {
        return Vec::new();
    }
    let mut out: Vec<Vertex> = Vec::with_capacity(verts.len() + 2);
    let mut s = verts[verts.len() - 1];
    for p in verts {
        let p_in = clip_inside(p, edge);
        let s_in = clip_inside(&s, edge);
        match (p_in, s_in) {
            (true, true) => out.push(*p),
            (true, false) => {
                out.push(clip_intersect(&s, p, edge));
                out.push(*p);
            }
            (false, true) => out.push(clip_intersect(p, &s, edge)),
            (false, false) => {}
        }
        s = *p;
    }
    out
}

/// `R_DoDecalSHClip`: клиппинг последовательно LEFT, RIGHT, TOP, BOTTOM.
/// В C `pDecal` не используется и возвращается указатель на статический буфер.
pub fn do_decal_sh_clip(input: &[Vertex]) -> Vec<Vertex> {
    let a = sh_clip(input, ClipEdge::Left);
    let b = sh_clip(&a, ClipEdge::Right);
    let c = sh_clip(&b, ClipEdge::Top);
    sh_clip(&c, ClipEdge::Bottom)
}

/// `R_DecalVertsClip`: базис+dx/dy, вершины поверхности, SH-клиппинг.
/// Возвращаемые вершины — без lightmap-координат (их ставит [`decal_verts_light`]).
pub fn decal_verts_clip(
    decal: &mut Decal,
    surf: &DecalSurface,
    texture: i32,
    host: &dyn DecalTextureHost,
) -> Vec<Vertex> {
    let (basis, _ws) = setup_decal_clip(decal, surf, texture, host);
    let verts = setup_decal_verts_for_msurface(decal, surf, &basis);
    do_decal_sh_clip(&verts)
}

/// `R_DecalVertsLight`: lightmap-координаты в `v[5]`, `v[6]` по texinfo поверхности.
/// `lm_sample_size`/`block_size` — `world.lm_sample_size`/`world.block_size`
/// (в C макросы; дефолты 16/128 в [`DecalSystem`]).
pub fn decal_verts_light(verts: &mut [Vertex], surf: &DecalSurface, lm_sample_size: i32, block_size: i32) {
    let tex = &surf.texinfo;
    let denom = (block_size * lm_sample_size) as f32;
    let half = (lm_sample_size >> 1) as f32;
    for v in verts.iter_mut() {
        let xyz = [v[0], v[1], v[2]];
        let mut s = dot3(&xyz, &[tex.vecs[0][0], tex.vecs[0][1], tex.vecs[0][2]]) + tex.vecs[0][3]
            - surf.texturemins[0] as f32;
        s += (surf.light_s * lm_sample_size) as f32;
        s += half;
        s /= denom;
        let mut t = dot3(&xyz, &[tex.vecs[1][0], tex.vecs[1][1], tex.vecs[1][2]]) + tex.vecs[1][3]
            - surf.texturemins[1] as f32;
        t += (surf.light_t * lm_sample_size) as f32;
        t += half;
        t /= denom;
        v[5] = s;
        v[6] = t;
    }
}

// ---- система декалей ---------------------------------------------------------
/// Пул декалей + поверхности + модели. Заменяет глобалки
/// `gDecalPool[MAX_RENDER_DECALS]`, `gDecalCount` и указатели
/// `surf->pdecals`/`decal->psurface`/`decal->pnext` (индексы вместо указателей).
pub struct DecalSystem {
    pub pool: Vec<Decal>,
    /// `gDecalCount` — курсор round-robin аллокатора (не число живых декалей!).
    pub decal_count: usize,
    /// `r_decals->integer` (лимит в `R_DecalAlloc`: `min(r_decals, MAX_RENDER_DECALS)`).
    pub r_decals_limit: i32,
    pub surfaces: Vec<DecalSurface>,
    pub models: Vec<DecalModel>,
    /// `host.features & ENGINE_BUILD_SURFMESHES` (интегратор ставит из движка).
    pub build_surfmeshes: bool,
    /// dedup: `world.lm_sample_size` (дефолт 16).
    pub lm_sample_size: i32,
    /// dedup: `world.block_size` (`BLOCK_SIZE_DEFAULT` = 128).
    pub block_size: i32,
}
impl Default for DecalSystem {
    fn default() -> Self {
        Self::new(MAX_RENDER_DECALS as i32)
    }
}
impl DecalSystem {
    pub fn new(r_decals_limit: i32) -> Self {
        Self {
            pool: (0..MAX_RENDER_DECALS).map(|_| Decal::default()).collect(),
            decal_count: 0,
            r_decals_limit,
            surfaces: Vec::new(),
            models: Vec::new(),
            build_surfmeshes: false,
            lm_sample_size: 16,
            block_size: 128,
        }
    }

    /// Цепочка декалей поверхности (индексы пула, от головы по `pnext`).
    /// Защита от циклов (в C — бесконечный цикл).
    pub fn surface_chain(&self, surf_idx: usize) -> Vec<usize> {
        let mut out = Vec::new();
        if surf_idx >= self.surfaces.len() {
            return out;
        }
        let mut cur = self.surfaces[surf_idx].pdecals;
        while let Some(idx) = cur {
            if idx >= self.pool.len() || out.len() > self.pool.len() {
                break;
            }
            out.push(idx);
            cur = self.pool[idx].pnext;
        }
        out
    }

    /// `R_ClearDecals`: пул обнулён, курсор 0. (Также сброшены головы
    /// поверхностей — в C там оставались висячие указатели на обнулённый пул.)
    pub fn clear_decals(&mut self) {
        for d in self.pool.iter_mut() {
            *d = Decal::default();
        }
        self.decal_count = 0;
        for s in self.surfaces.iter_mut() {
            s.pdecals = None;
        }
    }

    /// `R_DecalUnlink`: отцепить декаль от поверхности, освободить mesh.
    /// `pnext` у декали в C не затирается — здесь так же (следующее
    /// `add_decal_to_surface`/`unlink` значения не читают, кроме обхода цепочек).
    /// Возвращает true, если декаль была привязана к поверхности.
    pub fn decal_unlink(&mut self, idx: usize) -> bool {
        if idx >= self.pool.len() {
            return false;
        }
        let mut was_linked = false;
        if let Some(s) = self.pool[idx].psurface {
            was_linked = true;
            if s < self.surfaces.len() {
                if self.surfaces[s].pdecals == Some(idx) {
                    self.surfaces[s].pdecals = self.pool[idx].pnext;
                } else {
                    // найти предыдущую в цепочке (в C при пустой цепочке — Host_Error)
                    let mut cur = self.surfaces[s].pdecals;
                    let mut guard = 0usize;
                    while let Some(c) = cur {
                        if c >= self.pool.len() || guard > self.pool.len() {
                            break;
                        }
                        guard += 1;
                        if self.pool[c].pnext == Some(idx) {
                            let nxt = self.pool[idx].pnext;
                            self.pool[c].pnext = nxt;
                            break;
                        }
                        cur = self.pool[c].pnext;
                    }
                }
            }
            self.pool[idx].psurface = None;
        }
        if self.pool[idx].mesh.is_some() {
            self.pool[idx].mesh = None;
        }
        was_linked
    }

    /// `R_DecalAlloc`: переused следующей декали round-robin (пропуская
    /// `FDECAL_PERMANENT`, до `limit` попыток), либо переиспользование
    /// переданной. Поля старой декали НЕ затираются (как в C) — unlink только.
    pub fn decal_alloc(&mut self, existing: Option<usize>) -> Option<usize> {
        let limit = self.r_decals_limit.min(MAX_RENDER_DECALS as i32);
        if limit <= 0 {
            return None;
        }
        let limit = limit as usize;
        let idx = match existing {
            Some(i) => i,
            None => {
                let mut count = 0usize;
                loop {
                    if self.decal_count >= limit {
                        self.decal_count = 0;
                    }
                    let idx = self.decal_count;
                    self.decal_count += 1;
                    count += 1;
                    if self.pool[idx].flags & FDECAL_PERMANENT == 0 || count >= limit {
                        break idx;
                    }
                }
            }
        };
        if idx >= self.pool.len() {
            return None;
        }
        self.decal_unlink(idx);
        Some(idx)
    }

    /// `R_DecalIntersect`: поиск декали-жертвы для переиспользования при
    /// сильном перекрытии. Возвращает `(candidate, count)`.
    /// ВНИМАНИЕ: `flArea` — с багом оригинала (см. [`clip_intersect`] док).
    pub fn decal_intersect(
        &self,
        info: &DecalInfo,
        surf_idx: usize,
        host: &dyn DecalTextureHost,
    ) -> (Option<usize>, i32) {
        if surf_idx >= self.surfaces.len() {
            return (None, 0);
        }
        let surf = &self.surfaces[surf_idx];
        let (mw, mh) = host.texture_parms(info.texture);
        let ext0 = vec_scale(&info.basis[0], (mw as f32 / info.scale) * 0.5);
        let ext1 = vec_scale(&info.basis[1], (mh as f32 / info.scale) * 0.5);

        let mut plast: Option<usize> = None;
        let mut last_area: f32 = 2.0;
        let mut count: i32 = 0;

        for p in self.surface_chain(surf_idx) {
            let pdecal = &self.pool[p];
            if pdecal.flags & FDECAL_PERMANENT != 0 {
                continue;
            }
            let (test_basis, _ws) = setup_decal_texture_space_basis(pdecal, surf, pdecal.texture as i32, host);
            let tp0 = vec_sub(&info.position, &ext0);
            let tp1 = vec_sub(&info.position, &ext1);
            let decal_min: Vec2 = [
                dot3(&tp0, &test_basis[0]) - pdecal.dx + 0.5,
                dot3(&tp1, &test_basis[1]) - pdecal.dy + 0.5,
            ];
            let tp0 = vec_add(&info.position, &ext0);
            let tp1 = vec_add(&info.position, &ext1);
            let decal_max: Vec2 = [
                dot3(&tp0, &test_basis[0]) - pdecal.dx + 0.5,
                dot3(&tp1, &test_basis[1]) - pdecal.dy + 0.5,
            ];
            let union_min: Vec2 = [decal_min[0].max(0.0), decal_min[1].max(0.0)];
            let union_max: Vec2 = [decal_max[0].min(1.0), decal_max[1].min(1.0)];

            if union_min[0] < 1.0 && union_min[1] < 1.0 && union_max[0] > 0.0 && union_max[1] > 0.0 {
                // BUG оригинала (сохранён): Min[1] вместо Min[0] в первом сомножителе.
                let fl_area = (union_max[0] - union_min[1]) * (union_max[1] - union_min[1]);
                if fl_area > 0.6 {
                    count += 1;
                    if plast.is_none() || fl_area <= last_area {
                        plast = Some(p);
                        last_area = fl_area;
                    }
                }
            }
        }
        (plast, count)
    }

    /// `R_DecalCreateMesh`: CPU-mesh (вершины/индексы fan) строится реально;
    /// GL-загрузка — не здесь (см. [`DecalGlHost::add_decal_vbo`]).
    /// Возвращает true, если mesh есть (был или создан).
    pub fn decal_create_mesh(
        &mut self,
        info: &DecalInfo,
        decal_idx: usize,
        surf_idx: usize,
        host: &dyn DecalTextureHost,
    ) -> bool {
        if decal_idx >= self.pool.len() || surf_idx >= self.surfaces.len() {
            return false;
        }
        if self.pool[decal_idx].mesh.is_some() {
            return true;
        }
        let verts = self.decal_setup_verts(decal_idx, surf_idx, host);
        if verts.is_empty() {
            return false;
        }
        let (tex, tw, th) = {
            let t = self.surfaces[surf_idx].texinfo;
            (t, t.texture_width, t.texture_height)
        };
        let inv_w = 1.0f32 / tw as f32;
        let inv_h = 1.0f32 / th as f32;
        let num_verts = verts.len();
        let num_elems = num_verts.saturating_sub(2) * 3;
        let mut elems: Vec<u16> = Vec::with_capacity(num_elems);
        for i in 0..num_verts.saturating_sub(2) {
            elems.push(0);
            elems.push((i + 1) as u16);
            elems.push((i + 2) as u16);
        }
        let mut glverts: Vec<GlVert> = Vec::with_capacity(num_verts);
        for v in &verts {
            let xyz = [v[0], v[1], v[2]];
            let sc0 = (dot3(&xyz, &[tex.vecs[0][0], tex.vecs[0][1], tex.vecs[0][2]]) + tex.vecs[0][3]) * inv_w;
            let sc1 = (dot3(&xyz, &[tex.vecs[1][0], tex.vecs[1][1], tex.vecs[1][2]]) + tex.vecs[1][3]) * inv_h;
            glverts.push(GlVert {
                vertex: xyz,
                normal: info.basis[2],
                stcoord: [v[3], v[4]],
                lmcoord: [v[5], v[6]],
                sccoord: [sc0, sc1],
                tangent: info.basis[0],
                binormal: info.basis[1],
                color: [0xFF; 4],
            });
        }
        self.pool[decal_idx].mesh = Some(Box::new(SurfaceMesh {
            num_verts,
            num_elems,
            verts: glverts,
            elems,
            surf: surf_idx,
        }));
        true
    }

    /// `R_AddDecalToSurface`: в хвост цепочки поверхности + mesh (если разрешено)
    /// + `R_AddDecalVBO` через GL-хост.
    pub fn add_decal_to_surface(
        &mut self,
        decal_idx: usize,
        surf_idx: usize,
        info: &DecalInfo,
        tex_host: &dyn DecalTextureHost,
        gl: &mut dyn DecalGlHost,
    ) {
        if decal_idx >= self.pool.len() || surf_idx >= self.surfaces.len() {
            return;
        }
        self.pool[decal_idx].pnext = None;
        match self.surfaces[surf_idx].pdecals {
            None => {
                self.surfaces[surf_idx].pdecals = Some(decal_idx);
            }
            Some(_) => {
                let mut cur = self.surfaces[surf_idx].pdecals.unwrap();
                let mut guard = 0usize;
                loop {
                    if cur >= self.pool.len() || guard > self.pool.len() {
                        break;
                    }
                    guard += 1;
                    match self.pool[cur].pnext {
                        None => {
                            self.pool[cur].pnext = Some(decal_idx);
                            break;
                        }
                        Some(n) => cur = n,
                    }
                }
            }
        }
        self.pool[decal_idx].psurface = Some(surf_idx);
        if self.build_surfmeshes {
            self.decal_create_mesh(info, decal_idx, surf_idx, tex_host);
            // R_AddDecalVBO в C сам зовёт R_DecalSetupVerts; здесь вершины
            // передаём mesh-варианту хоста (RealDecalGl грузит их в пул VBO,
            // дефолт трейта проксирует в add_decal_vbo).
            let verts = self.decal_setup_verts(decal_idx, surf_idx, tex_host);
            gl.add_decal_vbo_mesh(decal_idx, surf_idx, &verts);
        } else {
            gl.add_decal_vbo(decal_idx, surf_idx);
        }
    }

    /// `R_DecalCreate`: аллок (с переиспользованием при overlap >= MAX_OVERLAP_DECALS),
    /// проверка пересечения клиппингом, привязка к поверхности.
    /// Возвращает true, если декаль размещена.
    pub fn decal_create(
        &mut self,
        info: &DecalInfo,
        surf_idx: Option<usize>,
        x: f32,
        y: f32,
        tex_host: &dyn DecalTextureHost,
        gl: &mut dyn DecalGlHost,
    ) -> bool {
        let surf_idx = match surf_idx {
            Some(s) if s < self.surfaces.len() => s,
            _ => return false, // psurface NULL в C (MsgDev)
        };
        let (pold, count) = self.decal_intersect(info, surf_idx, tex_host);
        let pold = if count < MAX_OVERLAP_DECALS { None } else { pold };
        let d = match self.decal_alloc(pold) {
            Some(d) => d,
            None => return false,
        };
        {
            let p = &mut self.pool[d];
            p.flags = info.flags as u8;
            p.position = info.position;
            if p.flags & FDECAL_USESAXIS != 0 {
                p.saxis = info.saxis;
            }
            p.dx = x;
            p.dy = y;
            p.texture = info.texture as i16;
            p.scale = info.scale;
            p.entity_index = info.entity as i16;
        }
        let vert_count = {
            let surf = &self.surfaces[surf_idx];
            decal_verts_clip(&mut self.pool[d], surf, info.texture, tex_host).len()
        };
        if vert_count == 0 {
            self.decal_unlink(d);
            return false;
        }
        self.add_decal_to_surface(d, surf_idx, info, tex_host, gl);
        true
    }

    /// `R_DecalSurface`: проекция центра декали в tex-пространство поверхности,
    /// вычисление `info.basis`, отбраковка вне прямоугольника поверхности, штамп.
    /// `restore_mode` — `cls.state == ca_connected` (дедуп по позиции+текстуре).
    /// Возвращает true, если дошло до `R_DecalCreate` и декаль размещена.
    pub fn decal_surface(
        &mut self,
        surf_idx: usize,
        info: &mut DecalInfo,
        restore_mode: bool,
        tex_host: &dyn DecalTextureHost,
        gl: &mut dyn DecalGlHost,
    ) -> bool {
        if surf_idx >= self.surfaces.len() {
            return false;
        }
        if restore_mode {
            for p in self.surface_chain(surf_idx) {
                let d = &self.pool[p];
                if d.position == info.position && d.texture == info.texture as i16 {
                    return false;
                }
            }
        }
        let (texture_u, texture_v, tmins, extents) = {
            let s = &self.surfaces[surf_idx];
            (s.texinfo.vecs[0], s.texinfo.vecs[1], s.texturemins, s.extents)
        };
        let mut s = dot3(&info.position, &[texture_u[0], texture_u[1], texture_u[2]]) + texture_u[3] - tmins[0] as f32;
        let mut t = dot3(&info.position, &[texture_v[0], texture_v[1], texture_v[2]]) + texture_v[3] - tmins[1] as f32;

        let s_axis = if info.flags & FDECAL_USESAXIS as i32 != 0 { Some(info.saxis) } else { None };
        info.basis = {
            let surf = &self.surfaces[surf_idx];
            let sa_ref = s_axis.as_ref();
            decal_compute_basis(surf, sa_ref)
        };

        let w = ((info.decal_width as f32) * dot3(&[texture_u[0], texture_u[1], texture_u[2]], &info.basis[0])).abs()
            + ((info.decal_height as f32) * dot3(&[texture_u[0], texture_u[1], texture_u[2]], &info.basis[1])).abs();
        let h = ((info.decal_width as f32) * dot3(&[texture_v[0], texture_v[1], texture_v[2]], &info.basis[0])).abs()
            + ((info.decal_height as f32) * dot3(&[texture_v[0], texture_v[1], texture_v[2]], &info.basis[1])).abs();

        s -= w * 0.5;
        t -= h * 0.5;

        if s <= -w || t <= -h || s > extents[0] as f32 + w || t > extents[1] as f32 + h {
            return false;
        }
        self.decal_create(info, Some(surf_idx), s, t, tex_host, gl)
    }

    /// `R_DecalNodeSurfaces`: поверхности узла (пропуск water/sky/conveyor
    /// и transparent без stencil).
    pub fn decal_node_surfaces(
        &mut self,
        model_idx: usize,
        node_idx: usize,
        info: &mut DecalInfo,
        opts: &DecalShootOpts,
        tex_host: &dyn DecalTextureHost,
        gl: &mut dyn DecalGlHost,
    ) {
        if model_idx >= self.models.len() || node_idx >= self.models[model_idx].nodes.len() {
            return;
        }
        let (first, num, base) = {
            let m = &self.models[model_idx];
            (m.nodes[node_idx].firstsurface, m.nodes[node_idx].numsurfaces, m.first_model_surface)
        };
        for i in 0..num {
            let sidx = base + first + i;
            if sidx >= self.surfaces.len() {
                continue;
            }
            let flags = self.surfaces[sidx].flags;
            if flags & (SURF_DRAWTURB | SURF_DRAWSKY | SURF_CONVEYOR) != 0 {
                continue;
            }
            if flags & SURF_TRANSPARENT != 0 && !opts.stencil_enabled {
                continue;
            }
            self.decal_surface(sidx, info, opts.restore_mode, tex_host, gl);
        }
    }

    /// `R_DecalNode`: рекурсивный спуск по BSP (дистанция до плоскости узла
    /// против `m_Size`; в полосе `±DECAL_DISTANCE` — поверхности узла + оба потомка).
    pub fn decal_node(
        &mut self,
        model_idx: usize,
        node_idx: usize,
        info: &mut DecalInfo,
        opts: &DecalShootOpts,
        tex_host: &dyn DecalTextureHost,
        gl: &mut dyn DecalGlHost,
    ) {
        if model_idx >= self.models.len() || node_idx >= self.models[model_idx].nodes.len() {
            return;
        }
        let node = self.models[model_idx].nodes[node_idx];
        if node.contents < 0 {
            return; // лист
        }
        let dist = dot3(&info.position, &node.plane.normal) - node.plane.dist;
        let size = info.size as f32;
        if dist > size {
            if let Some(c) = node.children[0] {
                self.decal_node(model_idx, c, info, opts, tex_host, gl);
            }
        } else if dist < -size {
            if let Some(c) = node.children[1] {
                self.decal_node(model_idx, c, info, opts, tex_host, gl);
            }
        } else {
            if dist < DECAL_DISTANCE && dist > -DECAL_DISTANCE {
                self.decal_node_surfaces(model_idx, node_idx, info, opts, tex_host, gl);
            }
            if let Some(c) = node.children[0] {
                self.decal_node(model_idx, c, info, opts, tex_host, gl);
            }
            if let Some(c) = node.children[1] {
                self.decal_node(model_idx, c, info, opts, tex_host, gl);
            }
        }
    }

    /// `R_DecalShoot`: разрешение модели/сущности, локальное пространство,
    /// размер/масштаб из текстуры, спуск по BSP.
    /// `saxis` — `None` вместо пустого указателя в C; при `Some` ставится `FDECAL_USESAXIS`.
    /// Возвращает true, если выстрел дошёл до BSP-обхода.
    #[allow(clippy::too_many_arguments)]
    pub fn decal_shoot(
        &mut self,
        texture_index: i32,
        entity_index: i32,
        model_index: i32,
        pos: &Vec3,
        flags_in: i32,
        saxis: Option<Vec3>,
        scale: f32,
        opts: &DecalShootOpts,
        world: &dyn DecalWorldHost,
        tex_host: &dyn DecalTextureHost,
        gl: &mut dyn DecalGlHost,
    ) -> bool {
        if texture_index <= 0 || texture_index >= MAX_TEXTURES {
            return false; // MsgDev "Decal has invalid texture!"
        }
        let mut flags = flags_in;
        let mut ent: Option<DecalEntity> = None;
        let model_idx: Option<usize>;
        if entity_index > 0 {
            ent = world.entity_by_index(entity_index);
            if model_index > 0 {
                model_idx = world.model_by_index(model_index);
            } else if let Some(e) = ent {
                model_idx = world.model_by_index(e.model_index);
            } else {
                return false;
            }
        } else if model_index > 0 {
            model_idx = world.model_by_index(model_index);
        } else {
            model_idx = world.world_model();
        }
        let model_idx = match model_idx {
            Some(m) if m < self.models.len() => m,
            _ => return false,
        };
        if !self.models[model_idx].is_brush {
            return false; // MsgDev "Decals must hit mod_brush!"
        }

        let mut info = DecalInfo::default();
        info.model = Some(model_idx);

        // локальное пространство bmodel-сущности
        if let Some(e) = ent {
            if flags & FDECAL_LOCAL_SPACE as i32 == 0 {
                if !vec_is_null(&e.angles) {
                    let mat = matrix_create_from_entity(&e.angles, &e.origin, 1.0);
                    info.position = matrix_vector_itransform(&mat, pos);
                } else {
                    info.position = vec_sub(pos, &e.origin);
                }
                flags |= FDECAL_LOCAL_SPACE as i32;
            } else {
                info.position = *pos;
            }
        } else {
            info.position = *pos;
        }

        if let Some(sa) = saxis {
            flags |= FDECAL_USESAXIS as i32;
            info.saxis = sa;
        }
        if !self.models[model_idx].has_origin {
            flags |= FDECAL_USE_LANDMARK as i32;
        }

        info.texture = texture_index;
        info.entity = entity_index;
        info.flags = flags;

        let (width, height) = tex_host.texture_parms(texture_index);
        let mut size = width >> 1;
        if (height >> 1) > size {
            size = height >> 1;
        }
        info.size = size;
        info.scale = bound(MIN_DECAL_SCALE, scale, MAX_DECAL_SCALE);
        info.decal_width = (width as f32 / info.scale) as i32;
        info.decal_height = (height as f32 / info.scale) as i32;

        let first_node = self.models[model_idx].first_clip_node;
        if first_node >= self.models[model_idx].nodes.len() {
            return false;
        }
        self.decal_node(model_idx, first_node, &mut info, opts, tex_host, gl);
        true
    }

    /// `R_DecalSetupVerts`: вершины из mesh (если есть) либо клиппинг + lightmap.
    /// Мутирует `dx/dy` декали в пути без mesh (как в C).
    pub fn decal_setup_verts(
        &mut self,
        decal_idx: usize,
        surf_idx: usize,
        host: &dyn DecalTextureHost,
    ) -> Vec<Vertex> {
        if decal_idx >= self.pool.len() || surf_idx >= self.surfaces.len() {
            return Vec::new();
        }
        if let Some(mesh) = &self.pool[decal_idx].mesh {
            return mesh
                .verts
                .iter()
                .map(|p| [p.vertex[0], p.vertex[1], p.vertex[2], p.stcoord[0], p.stcoord[1], p.lmcoord[0], p.lmcoord[1]])
                .collect();
        }
        let texture = self.pool[decal_idx].texture as i32;
        let mut verts = {
            let surf = &self.surfaces[surf_idx];
            decal_verts_clip(&mut self.pool[decal_idx], surf, texture, host)
        };
        let (lm, bs) = (self.lm_sample_size, self.block_size);
        decal_verts_light(&mut verts, &self.surfaces[surf_idx], lm, bs);
        verts
    }

    /// `DrawSingleDecal`: GL-полигон по вершинам декали (GL — через хост).
    pub fn draw_single_decal(
        &mut self,
        decal_idx: usize,
        surf_idx: usize,
        tex_host: &dyn DecalTextureHost,
        gl: &mut dyn DecalGlHost,
    ) {
        if decal_idx >= self.pool.len() {
            return;
        }
        let verts = self.decal_setup_verts(decal_idx, surf_idx, tex_host);
        if verts.is_empty() {
            return;
        }
        gl.bind_texture(0, self.pool[decal_idx].texture as i32);
        gl.begin_polygon();
        for v in &verts {
            gl.tex_coord2f(v[3], v[4]);
            gl.vertex3f(&[v[0], v[1], v[2]]);
        }
        gl.end();
    }

    /// `DrawSurfaceDecals`: полный проход по цепочке декалей поверхности
    /// (стейт GL — через хост; stencil-путь для transparent-поверхностей).
    pub fn draw_surface_decals(
        &mut self,
        surf_idx: usize,
        rendermode: i32,
        stencil_enabled: bool,
        tex_host: &dyn DecalTextureHost,
        gl: &mut dyn DecalGlHost,
    ) {
        if surf_idx >= self.surfaces.len() {
            return;
        }
        let chain = self.surface_chain(surf_idx);
        if chain.is_empty() {
            return;
        }
        let is_normal_alpha = rendermode == K_RENDER_NORMAL || rendermode == K_RENDER_TRANS_ALPHA;
        if is_normal_alpha {
            gl.depth_mask(false);
            gl.enable(GlCap::Blend);
            if rendermode == K_RENDER_TRANS_ALPHA {
                gl.disable(GlCap::AlphaTest);
            }
        }
        if rendermode == K_RENDER_TRANS_COLOR {
            gl.enable(GlCap::Texture2d);
        }
        if rendermode == K_RENDER_TRANS_TEXTURE || rendermode == K_RENDER_TRANS_ADD {
            gl.cull(CullMode::None);
        }
        gl.enable(GlCap::PolygonOffsetFill);
        gl.blend_func(BlendFactor::SrcAlpha, BlendFactor::OneMinusSrcAlpha);

        let surf_flags = self.surfaces[surf_idx].flags;
        let transparent_stencil = surf_flags & SURF_TRANSPARENT != 0 && stencil_enabled;
        if transparent_stencil {
            let tex = self.surfaces[surf_idx].texinfo;
            for &p in &chain {
                if self.pool[p].texture != 0 {
                    let mut o = self.decal_setup_verts(p, surf_idx, tex_host);
                    gl.enable(GlCap::StencilTest);
                    gl.stencil_func(StencilFunc::Always, 1, 0xFFFF_FFFF);
                    gl.color_mask(false, false, false, false);
                    gl.stencil_op(StencilOp::Keep, StencilOp::Keep, StencilOp::Replace);
                    gl.begin_polygon();
                    for v in o.iter_mut() {
                        let xyz = [v[0], v[1], v[2]];
                        v[5] = (dot3(&xyz, &[tex.vecs[0][0], tex.vecs[0][1], tex.vecs[0][2]]) + tex.vecs[0][3])
                            / tex.texture_width as f32;
                        v[6] = (dot3(&xyz, &[tex.vecs[1][0], tex.vecs[1][1], tex.vecs[1][2]]) + tex.vecs[1][3])
                            / tex.texture_height as f32;
                        gl.tex_coord2f(v[5], v[6]);
                        gl.vertex3f(&xyz);
                    }
                    gl.end();
                    gl.stencil_op(StencilOp::Keep, StencilOp::Keep, StencilOp::Decr);
                    gl.enable(GlCap::AlphaTest);
                    gl.begin_polygon();
                    for v in o.iter() {
                        gl.tex_coord2f(v[5], v[6]);
                        gl.vertex3f(&[v[0], v[1], v[2]]);
                    }
                    gl.end();
                    gl.disable(GlCap::AlphaTest);
                    gl.color_mask(true, true, true, true);
                    gl.stencil_func(StencilFunc::Equal, 0, 0xFFFF_FFFF);
                    gl.stencil_op(StencilOp::Keep, StencilOp::Keep, StencilOp::Keep);
                }
            }
        }

        for &p in &chain {
            let texture = self.pool[p].texture;
            if texture != 0 {
                let glt = tex_host.get_texture(texture as i32);
                if glt.flags & TF_HAS_ALPHA != 0 {
                    if glt.fog_params[3] > DECAL_TRANSPARENT_THRESHOLD {
                        gl.tex_env_mode(TexEnvMode::Modulate);
                    } else {
                        gl.tex_env_mode(TexEnvMode::Replace);
                    }
                    gl.blend_func(BlendFactor::SrcAlpha, BlendFactor::OneMinusSrcAlpha);
                } else {
                    gl.tex_env_mode(TexEnvMode::Replace);
                    gl.blend_func(BlendFactor::DstColor, BlendFactor::SrcColor);
                }
                self.draw_single_decal(p, surf_idx, tex_host, gl);
            }
        }

        if transparent_stencil {
            gl.disable(GlCap::StencilTest);
        }
        if is_normal_alpha {
            gl.depth_mask(true);
            gl.disable(GlCap::Blend);
            if rendermode == K_RENDER_TRANS_ALPHA {
                gl.enable(GlCap::AlphaTest);
            }
        }
        gl.disable(GlCap::PolygonOffsetFill);
        if rendermode == K_RENDER_TRANS_TEXTURE || rendermode == K_RENDER_TRANS_ADD {
            gl.cull(CullMode::Front);
        }
        if rendermode == K_RENDER_TRANS_COLOR {
            gl.disable(GlCap::Texture2d);
        }
        if rendermode == K_RENDER_TRANS_ADD || rendermode == K_RENDER_GLOW {
            gl.blend_func(BlendFactor::SrcAlpha, BlendFactor::One);
        }
    }

    /// `R_DecalRemoveAll(textureIndex)`: снять все декали с текстурой
    /// (0 — все), кроме `FDECAL_PERMANENT`. Обход — `0..gDecalCount`.
    pub fn decal_remove_all(&mut self, texture_index: i32) {
        if texture_index < 0 || texture_index >= MAX_TEXTURES {
            return; // MsgDev "Decal has invalid texture!"
        }
        let n = self.decal_count.min(self.pool.len());
        for i in 0..n {
            if self.pool[i].flags & FDECAL_PERMANENT != 0 {
                continue;
            }
            if texture_index == 0 || self.pool[i].texture as i32 == texture_index {
                self.decal_unlink(i);
            }
        }
    }

    /// `R_EntityRemoveDecals(mod)`: снять декали со всех модельных поверхностей.
    pub fn entity_remove_decals(&mut self, model_idx: usize) {
        if model_idx >= self.models.len() || !self.models[model_idx].is_brush {
            return;
        }
        let (first, num) = (self.models[model_idx].first_model_surface, self.models[model_idx].num_model_surfaces);
        for i in 0..num {
            let sidx = first + i;
            if sidx >= self.surfaces.len() {
                continue;
            }
            for p in self.surface_chain(sidx) {
                self.decal_unlink(p);
            }
        }
    }

    /// `R_ClearAllDecals`: unlink всех пула + studio-колбэк (если задан).
    pub fn clear_all_decals(&mut self, clear_studio: Option<&mut dyn FnMut()>) {
        for i in 0..self.pool.len() {
            self.decal_unlink(i);
        }
        if let Some(f) = clear_studio {
            f();
        }
    }

    /// `R_CreateDecalList(pList, changelevel)`: живые не-`DONTSAVE` декали
    /// в список с глубиной в цепочке поверхности, дедуп по имени/сущности/
    /// позиции, studio-колбэк, сортировка по глубине по возрастанию.
    /// `list[count]` в C — слот-кандидат; здесь список может быть короче —
    /// слоты добавляются, в конце список усекается до `total`.
    /// Возвращает итоговый `count`.
    pub fn create_decal_list(
        &self,
        list: &mut Vec<DecalListEntry>,
        has_worldmodel: bool,
        changelevel: bool,
        tex_host: &dyn DecalTextureHost,
        create_studio: Option<&mut dyn FnMut(&mut Vec<DecalListEntry>, usize, bool) -> usize>,
    ) -> usize {
        let mut total: usize = 0;
        if has_worldmodel {
            for i in 0..self.pool.len() {
                let decal = &self.pool[i];
                if decal.psurface.is_none() || (decal.flags & FDECAL_DONTSAVE != 0) {
                    continue;
                }
                let s = decal.psurface.unwrap();
                if s >= self.surfaces.len() {
                    continue;
                }
                let chain = self.surface_chain(s);
                let depth = chain.iter().position(|&x| x == i).unwrap_or(chain.len());
                if list.len() <= total {
                    list.push(DecalListEntry::default());
                }
                let entry = &mut list[total];
                entry.depth = depth as u8;
                entry.flags = decal.flags;
                entry.scale = decal.scale;
                decal_unproject(decal, Some(&self.surfaces[s]), entry);
                let tex_name = tex_host.get_texture(decal.texture as i32).name;
                let base = fs_file_base(&tex_name);
                entry.set_name(&base);
                total = decal_list_add(list, total);
            }
            if let Some(f) = create_studio {
                total += f(list, total, changelevel);
            }
        }
        let n = total.min(list.len());
        list[..n].sort_by(decal_depth_compare);
        list.truncate(total);
        total
    }
}

/// `R_DecalUnProject`: позиция/сущность + нормаль плоскости поверхности
/// (с учётом `SURF_PLANEBACK`). `surf=None` — как `!pdecal->psurface` в C.
pub fn decal_unproject(decal: &Decal, surf: Option<&DecalSurface>, entry: &mut DecalListEntry) -> bool {
    let surf = match surf {
        Some(s) if decal.psurface.is_some() => s,
        _ => return false,
    };
    entry.position = decal.position;
    entry.entity_index = decal.entity_index;
    entry.impact_plane_normal = if surf.flags & SURF_PLANEBACK != 0 {
        vec_neg(&surf.plane.normal)
    } else {
        surf.plane.normal
    };
    true
}

/// `DecalListAdd(pList, count)`: `pList[count]` — кандидат; дубликат по
/// имени+сущности с расстоянием < `DECAL_OVERLAP_DISTANCE` не добавляется
/// (возвращается `count`, иначе `count+1`).
pub fn decal_list_add(list: &[DecalListEntry], count: usize) -> usize {
    if count >= list.len() {
        return count + 1;
    }
    let cand = &list[count];
    for e in &list[..count] {
        if e.name_str() == cand.name_str() && e.entity_index == cand.entity_index {
            let tmp = vec_sub(&cand.position, &e.position);
            if vec_length(&tmp) < DECAL_OVERLAP_DISTANCE {
                return count;
            }
        }
    }
    count + 1
}

/// `DecalDepthCompare` (qsort по глубине по возрастанию).
pub fn decal_depth_compare(a: &DecalListEntry, b: &DecalListEntry) -> Ordering {
    a.depth.cmp(&b.depth)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    struct MockTex;
    impl DecalTextureHost for MockTex {
        fn texture_parms(&self, _t: i32) -> (i32, i32) {
            (64, 64)
        }
        fn get_texture(&self, _t: i32) -> GlTextureInfo {
            GlTextureInfo {
                width: 64,
                height: 64,
                name: "decals/blood1.bmp".to_string(),
                flags: TF_HAS_ALPHA,
                fog_params: [0, 0, 0, 231],
            }
        }
    }

    #[derive(Default)]
    struct MockGl {
        log: RefCell<Vec<String>>,
    }
    impl MockGl {
        fn push(&self, s: String) {
            self.log.borrow_mut().push(s);
        }
        fn has(&self, s: &str) -> bool {
            self.log.borrow().iter().any(|x| x == s)
        }
        fn count(&self, s: &str) -> usize {
            self.log.borrow().iter().filter(|x| *x == s).count()
        }
    }
    impl DecalGlHost for MockGl {
        fn add_decal_vbo(&mut self, d: usize, s: usize) {
            self.push(format!("vbo:{d}:{s}"));
        }
        fn bind_texture(&mut self, u: i32, t: i32) {
            self.push(format!("bind:{u}:{t}"));
        }
        fn begin_polygon(&mut self) {
            self.push("begin".into());
        }
        fn end(&mut self) {
            self.push("end".into());
        }
        fn tex_coord2f(&mut self, u: f32, v: f32) {
            self.push(format!("tc:{u:.3}:{v:.3}"));
        }
        fn vertex3f(&mut self, v: &Vec3) {
            self.push(format!("v:{:.1}:{:.1}:{:.1}", v[0], v[1], v[2]));
        }
        fn depth_mask(&mut self, e: bool) {
            self.push(format!("dm:{e}"));
        }
        fn enable(&mut self, c: GlCap) {
            self.push(format!("en:{c:?}"));
        }
        fn disable(&mut self, c: GlCap) {
            self.push(format!("dis:{c:?}"));
        }
        fn blend_func(&mut self, s: BlendFactor, d: BlendFactor) {
            self.push(format!("bf:{s:?}:{d:?}"));
        }
        fn tex_env_mode(&mut self, m: TexEnvMode) {
            self.push(format!("te:{m:?}"));
        }
        fn cull(&mut self, m: CullMode) {
            self.push(format!("cull:{m:?}"));
        }
        fn stencil_func(&mut self, f: StencilFunc, r: i32, m: u32) {
            self.push(format!("sf:{f:?}:{r}:{m:x}"));
        }
        fn stencil_op(&mut self, a: StencilOp, b: StencilOp, c: StencilOp) {
            self.push(format!("so:{a:?}:{b:?}:{c:?}"));
        }
        fn color_mask(&mut self, r: bool, g: bool, b: bool, a: bool) {
            self.push(format!("cm:{r}:{g}:{b}:{a}"));
        }
    }

    fn quad_surface() -> DecalSurface {
        DecalSurface {
            flags: 0,
            plane: Plane { normal: [0.0, 0.0, 1.0], dist: 0.0 },
            texinfo: SurfTexInfo {
                vecs: [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0]],
                texture_width: 64,
                texture_height: 64,
            },
            poly_verts: vec![
                [-32.0, -32.0, 0.0],
                [32.0, -32.0, 0.0],
                [32.0, 32.0, 0.0],
                [-32.0, 32.0, 0.0],
            ],
            texturemins: [-32, -32],
            extents: [64, 64],
            light_s: 0,
            light_t: 0,
            pdecals: None,
        }
    }

    fn placed_system() -> (DecalSystem, MockGl) {
        let mut sys = DecalSystem::new(4096);
        sys.build_surfmeshes = true;
        sys.surfaces.push(quad_surface());
        let mut gl = MockGl::default();
        let mut info = DecalInfo {
            position: [0.0, 0.0, 0.0],
            texture: 1,
            size: 32,
            scale: 1.0,
            decal_width: 64,
            decal_height: 64,
            ..Default::default()
        };
        let ok = sys.decal_surface(0, &mut info, false, &MockTex, &mut gl);
        assert!(ok);
        (sys, gl)
    }

    #[test]
    fn clip_inside_strict() {
        let v: Vertex = [0.0, 0.0, 0.0, 0.0, 0.5, 0.0, 0.0];
        assert!(!clip_inside(&v, ClipEdge::Left)); // u==0 — outside
        let mut v2 = v;
        v2[3] = 1.0;
        assert!(!clip_inside(&v2, ClipEdge::Right));
        assert!(clip_inside(&v, ClipEdge::Top));
        assert!(!clip_inside_i32(&v, 99));
    }

    #[test]
    fn clip_intersect_left_and_right() {
        let one: Vertex = [0.0, 0.0, 0.0, -0.5, 0.2, 9.0, 0.1];
        let two: Vertex = [2.0, 4.0, 6.0, 0.5, 0.6, 8.0, 0.3];
        let o = clip_intersect(&one, &two, ClipEdge::Left);
        // t = (-0.5-0)/(-0.5-0.5) = 0.5
        assert!((o[3] - 0.0).abs() < 1e-6);
        assert!((o[5] - 0.0).abs() < 1e-6);
        assert!((o[4] - 0.4).abs() < 1e-6);
        assert!((o[6] - 0.2).abs() < 1e-6);
        assert!((o[0] - 1.0).abs() < 1e-6 && (o[1] - 2.0).abs() < 1e-6 && (o[2] - 3.0).abs() < 1e-6);
        let o2 = clip_intersect(&two, &one, ClipEdge::Right);
        // t = (0.5-1)/(0.5-(-0.5)) = -0.5 -> точка та же граница u=1? нет: отрезок two->one на u=1 вне отрезка; t=-0.5
        assert!((o2[3] - 1.0).abs() < 1e-6 && (o2[5] - 1.0).abs() < 1e-6);
    }

    #[test]
    fn clip_intersect_top_preserves_c_bug() {
        // one[5]=0.2 (lm u), two[4]=1.0 (v), two[5]=9.9 — баг: out[5] берёт two[4].
        let one: Vertex = [0.0, 0.0, 0.0, 0.2, -1.0, 0.2, 0.0];
        let two: Vertex = [0.0, 0.0, 0.0, 0.6, 1.0, 9.9, 0.0];
        let o = clip_intersect(&one, &two, ClipEdge::Top);
        // t = (-1-0)/(-1-1) = 0.5; out[5] = 0.2 + (1.0-0.2)*0.5 = 0.6 (по багу), не 0.2+(9.9-0.2)*0.5
        assert!((o[5] - 0.6).abs() < 1e-6, "out[5]={}", o[5]);
        assert!((o[4]).abs() < 1e-6 && (o[6]).abs() < 1e-6);
        assert!((o[3] - 0.4).abs() < 1e-6);
    }

    #[test]
    fn sh_clip_full_square() {
        let sq: Vec<Vertex> = vec![
            [-32.0, -32.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            [32.0, -32.0, 0.0, 1.0, 0.0, 0.0, 0.0],
            [32.0, 32.0, 0.0, 1.0, 1.0, 0.0, 0.0],
            [-32.0, 32.0, 0.0, 0.0, 1.0, 0.0, 0.0],
        ];
        // границы строгие: углы снаружи, но пересечения дают те же 4 угла
        let out = do_decal_sh_clip(&sq);
        assert_eq!(out.len(), 4);
        for v in &out {
            assert!(v[3] >= 0.0 && v[3] <= 1.0 && v[4] >= 0.0 && v[4] <= 1.0);
        }
        let mut pts: Vec<(i32, i32)> = out.iter().map(|v| ((v[3] * 1000.0) as i32, (v[4] * 1000.0) as i32)).collect();
        pts.sort();
        assert_eq!(pts, vec![(0, 0), (0, 1000), (1000, 0), (1000, 1000)]);
    }

    #[test]
    fn sh_clip_partial_and_empty() {
        // половина слева
        let poly: Vec<Vertex> = vec![
            [0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0],
            [0.0, 0.0, 0.0, 0.5, 0.0, 0.0, 0.0],
            [0.0, 0.0, 0.0, 0.5, 1.0, 0.0, 0.0],
            [0.0, 0.0, 0.0, -1.0, 1.0, 0.0, 0.0],
        ];
        let out = do_decal_sh_clip(&poly);
        assert!(!out.is_empty());
        for v in &out {
            assert!(v[3] >= 0.0 && v[3] <= 1.0 && v[4] >= 0.0 && v[4] <= 1.0);
        }
        // полностью вне справа
        let far: Vec<Vertex> = poly.iter().map(|v| [v[0], v[1], v[2], v[3] + 5.0, v[4], v[5], v[6]]).collect();
        assert!(do_decal_sh_clip(&far).is_empty());
        assert!(do_decal_sh_clip(&[]).is_empty());
        assert!(sh_clip(&[], ClipEdge::Left).is_empty());
    }

    #[test]
    fn basis_variants() {
        let mut surf = quad_surface();
        surf.texinfo.vecs = [[2.0, 0.0, 0.0, 5.0], [0.0, 3.0, 0.0, 7.0]];
        // без saxis: texinfo, нормализованы fast
        let b = decal_compute_basis(&surf, None);
        assert!((b[0][0] - 1.0).abs() < 0.01 && (b[1][1] - 1.0).abs() < 0.01);
        assert_eq!(b[2], [0.0, 0.0, 1.0]);
        // planeback
        surf.flags = SURF_PLANEBACK;
        let b2 = decal_compute_basis(&surf, None);
        assert_eq!(b2[2], [0.0, 0.0, -1.0]);
        surf.flags = 0;
        // saxis перпендикулярный нормали
        let b3 = decal_compute_basis(&surf, Some(&[0.0, 1.0, 0.0]));
        assert!((b3[0][0]).abs() < 0.01 && (b3[1][0]).abs() > 0.99, "{:?}", b3);
        // saxis параллельный нормали -> fallback на texinfo
        let b4 = decal_compute_basis(&surf, Some(&[0.0, 0.0, 5.0]));
        assert!((b4[0][0] - 1.0).abs() < 0.01);
    }

    #[test]
    fn normalize_fast_zero_and_rsqrt() {
        assert_eq!(normalize_fast(&[0.0, 0.0, 0.0]), [0.0, 0.0, 0.0]);
        let n = normalize_fast(&[3.0, 4.0, 0.0]);
        assert!((n[0] - 0.6).abs() < 0.01 && (n[1] - 0.8).abs() < 0.01);
        assert_eq!(rsqrt(0.0), 0.0);
        assert!((rsqrt(4.0) - 0.5).abs() < 0.01);
    }

    #[test]
    fn fs_file_base_cases() {
        assert_eq!(fs_file_base("decals/blood1.bmp"), "blood1");
        assert_eq!(fs_file_base("blood1"), "blood1");
        assert_eq!(fs_file_base("a/b\\c.wad"), "c");
        assert_eq!(fs_file_base(""), "");
        assert_eq!(fs_file_base("x.y.z"), "x.y");
    }

    #[test]
    fn place_decal_and_mesh() {
        let (sys, gl) = placed_system();
        assert_eq!(sys.surfaces[0].pdecals, Some(0));
        assert_eq!(sys.pool[0].psurface, Some(0));
        assert_eq!(sys.pool[0].texture, 1);
        assert!(gl.has("vbo:0:0"));
        let mesh = sys.pool[0].mesh.as_ref().expect("mesh built");
        assert_eq!(mesh.num_verts, 4);
        assert_eq!(mesh.num_elems, 6);
        assert_eq!(mesh.elems, vec![0u16, 1, 2, 0, 2, 3]);
        for v in &mesh.verts {
            assert_eq!(v.color, [0xFF; 4]);
            assert!(v.stcoord[0] >= 0.0 && v.stcoord[0] <= 1.0);
        }
        // setup verts из mesh повторяет st/lm
        let mut sys2 = placed_system().0;
        let verts = sys2.decal_setup_verts(0, 0, &MockTex);
        assert_eq!(verts.len(), 4);
    }

    #[test]
    fn decal_outside_surface_rejected() {
        let mut sys = DecalSystem::new(4096);
        sys.surfaces.push(quad_surface());
        let mut gl = MockGl::default();
        let mut info = DecalInfo {
            position: [10000.0, 0.0, 0.0],
            texture: 1,
            size: 32,
            scale: 1.0,
            decal_width: 64,
            decal_height: 64,
            ..Default::default()
        };
        assert!(!sys.decal_surface(0, &mut info, false, &MockTex, &mut gl));
        assert!(sys.surfaces[0].pdecals.is_none());
    }

    #[test]
    fn alloc_skips_permanent_and_limit0() {
        let mut sys = DecalSystem::new(0);
        assert!(sys.decal_alloc(None).is_none());
        let mut sys = DecalSystem::new(3);
        sys.pool[0].flags = FDECAL_PERMANENT;
        sys.pool[1].flags = FDECAL_PERMANENT;
        assert_eq!(sys.decal_alloc(None), Some(2));
        assert!(!sys.decal_unlink(2)); // не была привязана
        assert_eq!(sys.decal_alloc(Some(1)), Some(1));
    }

    #[test]
    fn unlink_and_remove_all() {
        let (mut sys, _gl) = placed_system();
        sys.pool[0].flags |= FDECAL_PERMANENT;
        sys.decal_remove_all(0);
        assert_eq!(sys.surfaces[0].pdecals, Some(0)); // permanent не снята
        sys.pool[0].flags &= !FDECAL_PERMANENT;
        sys.decal_remove_all(2); // другая текстура
        assert_eq!(sys.surfaces[0].pdecals, Some(0));
        sys.decal_remove_all(1);
        assert!(sys.surfaces[0].pdecals.is_none());
        assert!(sys.pool[0].psurface.is_none());
        assert!(sys.pool[0].mesh.is_none());
        sys.decal_remove_all(-1); // invalid — no-op, без паники
        sys.decal_remove_all(MAX_TEXTURES);
    }

    #[test]
    fn draw_single_and_surface_via_mock() {
        let (mut sys, _) = placed_system();
        let mut gl = MockGl::default();
        sys.draw_single_decal(0, 0, &MockTex, &mut gl);
        assert!(gl.has("bind:0:1"));
        assert!(gl.has("begin") && gl.has("end"));
        assert_eq!(gl.count("begin"), 1);

        let mut gl2 = MockGl::default();
        sys.draw_surface_decals(0, K_RENDER_NORMAL, false, &MockTex, &mut gl2);
        assert!(gl2.has("dm:false") && gl2.has("dm:true"));
        assert!(gl2.has("en:Blend") && gl2.has("dis:Blend"));
        assert!(gl2.has("en:PolygonOffsetFill"));
        // fogParams[3]=231 > 230 -> MODULATE
        assert!(gl2.has("te:Modulate"));
        assert!(gl2.has("bf:SrcAlpha:OneMinusSrcAlpha"));
    }

    #[test]
    fn decal_list_dedup_and_create() {
        let mut e1 = DecalListEntry::default();
        e1.set_name("blood1");
        e1.entity_index = 7;
        e1.position = [0.0, 0.0, 0.0];
        e1.depth = 2;
        let mut e2 = e1;
        e2.position = [1.0, 0.0, 0.0]; // dist 1 < 2 — дубль
        let mut list = vec![e1, e2];
        assert_eq!(decal_list_add(&list, 1), 1);
        let mut e3 = e1;
        e3.position = [5.0, 0.0, 0.0];
        list[1] = e3;
        assert_eq!(decal_list_add(&list, 1), 2);
        assert_eq!(decal_depth_compare(&e1, &e3), Ordering::Equal);

        let (sys, _gl) = placed_system();
        let mut out: Vec<DecalListEntry> = Vec::new();
        let n = sys.create_decal_list(&mut out, true, false, &MockTex, None);
        assert_eq!(n, 1);
        assert_eq!(out[0].name_str(), "blood1");
        assert_eq!(out[0].depth, 0);
        assert_eq!(out[0].impact_plane_normal, [0.0, 0.0, 1.0]);
        // без worldmodel — пусто
        let mut out2: Vec<DecalListEntry> = Vec::new();
        assert_eq!(sys.create_decal_list(&mut out2, false, false, &MockTex, None), 0);
    }

    #[test]
    fn decal_shoot_paths() {
        struct World;
        impl DecalWorldHost for World {
            fn entity_by_index(&self, i: i32) -> Option<DecalEntity> {
                if i == 5 {
                    Some(DecalEntity { origin: [10.0, 0.0, 0.0], angles: [0.0, 0.0, 0.0], model_index: 2 })
                } else {
                    None
                }
            }
            fn model_by_index(&self, i: i32) -> Option<usize> {
                match i {
                    2 => Some(0),
                    9 => Some(1),
                    _ => None,
                }
            }
            fn world_model(&self) -> Option<usize> {
                Some(0)
            }
        }
        let mut sys = DecalSystem::new(4096);
        sys.surfaces.push(quad_surface());
        // узел-лист с поверхностью quad в нулевом узлеcontents=0, плоскость z=0
        let mut node = BspNode::default();
        node.contents = 0;
        node.plane = Plane { normal: [0.0, 0.0, 1.0], dist: 0.0 };
        node.firstsurface = 0;
        node.numsurfaces = 1;
        sys.models.push(DecalModel { is_brush: true, has_origin: false, nodes: vec![node], first_clip_node: 0, first_model_surface: 0, num_model_surfaces: 1 });
        sys.models.push(DecalModel { is_brush: false, ..Default::default() });
        let mut gl = MockGl::default();
        let opts = DecalShootOpts::default();
        // invalid texture
        assert!(!sys.decal_shoot(0, 0, 0, &[0.0, 0.0, 0.0], 0, None, 1.0, &opts, &World, &MockTex, &mut gl));
        assert!(!sys.decal_shoot(MAX_TEXTURES, 0, 0, &[0.0, 0.0, 0.0], 0, None, 1.0, &opts, &World, &MockTex, &mut gl));
        // не-brush модель
        assert!(!sys.decal_shoot(1, 0, 9, &[0.0, 0.0, 0.0], 0, None, 1.0, &opts, &World, &MockTex, &mut gl));
        // worldmodel выстрел в центр quad
        assert!(sys.decal_shoot(1, 0, 0, &[0.0, 0.0, 0.0], 0, None, 1.0, &opts, &World, &MockTex, &mut gl));
        assert_eq!(sys.surfaces[0].pdecals, Some(0));
        assert_eq!(sys.pool[0].flags & FDECAL_USE_LANDMARK, FDECAL_USE_LANDMARK);
        // entity без углов: позиция минус origin (10,0,0) -> (-10,0,0), всё ещё в quad
        let mut gl2 = MockGl::default();
        assert!(sys.decal_shoot(1, 5, 0, &[10.0, 0.0, 0.0], 0, None, 1.0, &opts, &World, &MockTex, &mut gl2));
        let chain = sys.surface_chain(0);
        assert_eq!(chain.len(), 2);
        assert_eq!(sys.pool[chain[1]].position, [0.0, 0.0, 0.0]);
        assert_ne!(sys.pool[chain[1]].flags & FDECAL_LOCAL_SPACE, 0);
    }

    #[test]
    fn clear_all_and_entity_remove() {
        let (mut sys, _gl) = placed_system();
        sys.models.push(DecalModel { is_brush: true, first_model_surface: 0, num_model_surfaces: 1, ..Default::default() });
        let mut called = false;
        {
            let mut cb = || {
                called = true;
            };
            sys.clear_all_decals(Some(&mut cb));
        }
        assert!(called);
        assert!(sys.surfaces[0].pdecals.is_none());

        let (mut sys2, _g2) = placed_system();
        sys2.models.push(DecalModel { is_brush: false, first_model_surface: 0, num_model_surfaces: 1, ..Default::default() });
        sys2.entity_remove_decals(0); // не brush — no-op
        assert_eq!(sys2.surfaces[0].pdecals, Some(0));
        sys2.models[0].is_brush = true;
        sys2.entity_remove_decals(0);
        assert!(sys2.surfaces[0].pdecals.is_none());
        sys2.clear_decals();
        assert_eq!(sys2.decal_count, 0);
        assert_eq!(sys2.pool[0].texture, 0);
    }

    #[test]
    fn lights_coords() {
        let surf = quad_surface();
        // texvecs identity, texturemins -32, light 0,0, lm=16, block=128:
        // s = (x + 32 + 0 + 8) / (128*16) ; для x=-32 -> 8/2048
        let mut verts: Vec<Vertex> = vec![[-32.0, -32.0, 0.0, 0.0, 0.0, 0.0, 0.0]];
        decal_verts_light(&mut verts, &surf, 16, 128);
        assert!((verts[0][5] - 8.0 / 2048.0).abs() < 1e-7);
        assert!((verts[0][6] - 8.0 / 2048.0).abs() < 1e-7);
    }

    #[test]
    fn matrix_entity_roundtrip() {
        // yaw=90: мировая точка (origin + forward) -> локальная (1,0,0)-эквивалент
        let origin = [10.0, 0.0, 0.0];
        let m = matrix_create_from_entity(&[0.0, 90.0, 0.0], &origin, 1.0);
        let p = matrix_vector_itransform(&m, &[10.0, 5.0, 0.0]);
        // yaw 90: локальный x смотрит в +y мира; точка (0,5,0) относ. origin -> local (5, ~0, 0)
        assert!((p[0] - 5.0).abs() < 1e-4, "{p:?}");
        assert!(p[1].abs() < 1e-4);
        // identity
        let m0 = matrix_create_from_entity(&[0.0, 0.0, 0.0], &[1.0, 2.0, 3.0], 1.0);
        assert_eq!(matrix_vector_itransform(&m0, &[4.0, 5.0, 6.0]), [3.0, 3.0, 3.0]);
    }

    #[test]
    fn registry_texture_and_world_hosts() {
        // пустой легаси-хост: текстуры пустые, мир — None (без паник)
        let empty_tex = TodoDecalTextureHost::new();
        assert_eq!(empty_tex.texture_parms(9), (0, 0));
        assert_eq!(empty_tex.get_texture(9), GlTextureInfo::default());
        let empty_world = TodoDecalWorldHost::new();
        assert!(empty_world.entity_by_index(1).is_none());
        assert!(empty_world.model_by_index(1).is_none());
        assert!(empty_world.world_model().is_none());

        let mut tex = RegistryDecalTextureHost::new();
        tex.register(7, GlTextureInfo { width: 128, height: 64, name: "decals/x.bmp".into(), flags: TF_HAS_ALPHA, fog_params: [0, 0, 0, 200] });
        assert_eq!(tex.texture_parms(7), (128, 64));
        assert_eq!(tex.get_texture(7).name, "decals/x.bmp");
        assert_eq!(tex.texture_parms(8), (0, 0));

        let mut world = RegistryDecalWorldHost::new();
        world.register_entity(3, DecalEntity { origin: [1.0, 2.0, 3.0], angles: [0.0; 3], model_index: 4 });
        world.register_model(4, 2);
        world.set_world_model(Some(0));
        assert_eq!(world.entity_by_index(3).unwrap().origin, [1.0, 2.0, 3.0]);
        assert_eq!(world.model_by_index(4), Some(2));
        assert_eq!(world.world_model(), Some(0));
        assert!(world.entity_by_index(99).is_none());
    }

    #[test]
    fn gl_enum_mappings() {
        assert_eq!(gl_cap_value(GlCap::Blend), GL_BLEND);
        assert_eq!(gl_cap_value(GlCap::AlphaTest), GL_ALPHA_TEST);
        assert_eq!(gl_cap_value(GlCap::Texture2d), GL_TEXTURE_2D);
        assert_eq!(gl_cap_value(GlCap::PolygonOffsetFill), GL_POLYGON_OFFSET_FILL);
        assert_eq!(gl_cap_value(GlCap::StencilTest), GL_STENCIL_TEST);
        assert_eq!(blend_factor_value(BlendFactor::SrcAlpha), GL_SRC_ALPHA);
        assert_eq!(blend_factor_value(BlendFactor::OneMinusSrcAlpha), GL_ONE_MINUS_SRC_ALPHA);
        assert_eq!(blend_factor_value(BlendFactor::DstColor), GL_DST_COLOR);
        assert_eq!(blend_factor_value(BlendFactor::SrcColor), GL_SRC_COLOR);
        assert_eq!(blend_factor_value(BlendFactor::One), GL_ONE);
        assert_eq!(tex_env_mode_value(TexEnvMode::Modulate), GL_MODULATE);
        assert_eq!(tex_env_mode_value(TexEnvMode::Replace), GL_REPLACE);
        assert_eq!(cull_face_value(CullMode::None), GL_NONE_ENUM);
        assert_eq!(cull_face_value(CullMode::Front), GL_FRONT);
        assert_eq!(stencil_func_value(StencilFunc::Always), GL_ALWAYS);
        assert_eq!(stencil_func_value(StencilFunc::Equal), GL_EQUAL);
        assert_eq!(stencil_op_value(StencilOp::Keep), GL_KEEP);
        assert_eq!(stencil_op_value(StencilOp::Replace), GL_REPLACE);
        assert_eq!(stencil_op_value(StencilOp::Decr), GL_DECR);
        assert_eq!(gl_texture_unit_value(0), GL_TEXTURE0);
        assert_eq!(gl_texture_unit_value(2), GL_TEXTURE0 + 2);
        assert_eq!(gl_texture_unit_value(-1), GL_TEXTURE0); // KEEP_UNIT обрабатывает caller
    }

    #[test]
    fn decal_vbo_staging_slots() {
        let mut st = DecalVboStaging::new(4);
        assert_eq!(st.capacity(), 4);
        assert_eq!(st.byte_size(), 4 * DECAL_VERTS_CUT * DECAL_VERTEX_STRIDE_BYTES);
        let verts: Vec<Vertex> = (0..DECAL_VERTS_CUT).map(|i| [i as f32; VERTEXSIZE]).collect();
        assert_eq!(st.push_decal(3, &verts), DECAL_VERTS_CUT as i32);
        assert_eq!(st.num_verts(3), DECAL_VERTS_CUT as i32);
        assert_eq!(st.slot_slice(3), verts.as_slice());
        assert_eq!(st.byte_len(3), DECAL_VERTS_CUT * DECAL_VERTEX_STRIDE_BYTES);
        assert_eq!(decal_vbo_slot_offset(3), 3 * DECAL_VERTS_CUT * DECAL_VERTEX_STRIDE_BYTES);
        // больше DECAL_VERTS_CUT -> слот -1 (fallback client arrays в C)
        let many: Vec<Vertex> = vec![[0.0; VERTEXSIZE]; DECAL_VERTS_CUT + 1];
        assert_eq!(st.push_decal(1, &many), -1);
        assert_eq!(st.num_verts(1), -1);
        assert!(st.slot_slice(1).is_empty());
        assert_eq!(st.byte_len(1), 0);
        // вне пула -> -1, без паники
        assert_eq!(st.push_decal(99, &verts), -1);
        assert_eq!(st.num_verts(99), -1);
        // пустой список — валидный слот из 0 вершин
        assert_eq!(st.push_decal(0, &[]), 0);
        st.clear();
        assert_eq!(st.num_verts(3), 0);
    }

    #[test]
    fn real_gl_registry_and_no_vbo_upload() {
        // без GL-контекста вызываем только не-GL пути: реестр + ранний
        // return upload_decal_verts при decal_vbo == 0 (C: no decaldata).
        let mut gl = RealDecalGl::new();
        assert_eq!(gl.texture_name(5), 0); // default_texture = 0
        gl.set_default_texture(42);
        gl.register_texture(5, 77);
        assert_eq!(gl.texture_name(5), 77);
        assert_eq!(gl.texture_name(0), 42); // texnum<=0 -> default (GL_Bind)
        assert_eq!(gl.texture_name(-3), 42);
        assert_eq!(gl.texture_name(1234), 42); // промах реестра -> default
        assert_eq!(gl.decal_vbo(), 0);
        let verts: Vec<Vertex> = vec![[1.0; VERTEXSIZE]; 4];
        assert_eq!(gl.upload_decal_verts(0, &verts), 0); // слот не тронут
        assert!(gl.staging().slot_slice(0).is_empty());
        assert_eq!(gl.staging().capacity(), MAX_RENDER_DECALS);
    }

    #[test]
    fn real_gl_placement_and_noop_draw_paths() {
        // размещение через RealDecalGl (build_surfmeshes=true): mesh-вызов
        // уходит в upload_decal_verts, который без буфера тихо возвращает
        // numVerts слота — GL-вызовов нет, контекст не нужен.
        let mut sys = DecalSystem::new(4096);
        sys.build_surfmeshes = true;
        sys.surfaces.push(quad_surface());
        let mut gl = RealDecalGl::new();
        let mut info = DecalInfo {
            position: [0.0, 0.0, 0.0],
            texture: 1,
            size: 32,
            scale: 1.0,
            decal_width: 64,
            decal_height: 64,
            ..Default::default()
        };
        assert!(sys.decal_surface(0, &mut info, false, &MockTex, &mut gl));
        assert_eq!(sys.surfaces[0].pdecals, Some(0));
        assert!(sys.pool[0].mesh.is_some());
        // no-op легаси-хост: рисование не паникует и ничего не делает
        let mut noop = TodoDecalGlHost;
        sys.draw_single_decal(0, 0, &MockTex, &mut noop);
        sys.draw_surface_decals(0, K_RENDER_NORMAL, false, &MockTex, &mut noop);
    }
}
