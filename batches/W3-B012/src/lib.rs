//! Порт `xash3d/engine/client/gl_mirror.c` — зеркальные/водные отражения.
//!
//! Реальная (вычисляемая) часть: математика плоскости зеркала
//! (`plane_for_mirror`, отражение базиса камеры, texgen-матрица,
//! viewport-ограничения, поиск одинаковых плоскостей для dedup пассов),
//! рекурсия сцены (`recursive_mirror_node`, `find_bmodel_mirrors`,
//! `check_entities_on_list`, `find_mirrors`) и `BoxOnPlaneSide`
//! ([`box_on_plane_side`], world.c дословно).
//! GL-вызовы и перерендер сцены — через [`MirrorRenderer`]: по умолчанию
//! нейтральные тела (no-op / `false` / `0`, без паник), реальный GL-поднабор
//! даёт [`RealMirrorGl`] (FFI в libGL, стиль RealGl из W3-B003), для тестов —
//! [`RecordingMirrorRenderer`]. Методы сцены (`render_scene`, cull по BSP,
//! `Mod_PointInLeaf`, frustum/markleaves, camera offset) принадлежат
//! gl_ref/клиенту: переопределяет интегратор, дефолт — безопасная нейтраль.
//!
//! Локальные типы помечены `dedup`: это минимальные срезы C-структур
//! (`mplane_t`, `msurface_t`+`mextrasurf_t`, `cl_entity_t`, `mnode_t`/`mleaf_t`,
//! `ref_instance_t`, `tr`/`r_stats`), подлежащие слиянию с владельцами при интеграции.

use std::collections::HashMap;

// ───────────────────────── dedup-типы и константы ─────────────────────────

/// `vec3_t` (dedup).
pub type Vec3 = [f32; 3];
/// `matrix4x4` = `float[4][4]` (dedup, строки как в C).
pub type Matrix4x4 = [[f32; 4]; 4];

/// `mplane_t` (dedup).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Plane {
    pub normal: Vec3,
    pub dist: f32,
    /// `type` в C (PLANE_*).
    pub typ: u8,
    pub signbits: u8,
    pub pad: [u8; 2],
}

/// `msurface_t` + зеркальные поля `mextrasurf_t`, слитые в одну запись (dedup).
/// В C это две структуры, связанные через `SURF_INFO(surf, model)`.
#[derive(Clone, Debug, PartialEq)]
pub struct Surface {
    pub plane: Plane,
    /// Флаги поверхности (`SURF_*`).
    pub flags: u32,
    pub visframe: i32,
    /// `mextrasurf_t.origin` — центр поверхности (для pvsorigin).
    pub origin: Vec3,
    /// `mextrasurf_t.mirrormatrix`.
    pub mirrormatrix: Matrix4x4,
    /// `mextrasurf_t.mirrortexturenum` (0 = не заполнена).
    pub mirrortexturenum: i32,
}

impl Default for Surface {
    fn default() -> Self {
        Self {
            plane: Plane::default(),
            flags: 0,
            visframe: 0,
            origin: [0.0; 3],
            mirrormatrix: IDENTITY,
            mirrortexturenum: 0,
        }
    }
}

/// Срез `cl_entity_t`: только трансформ + visframe (dedup).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Entity {
    pub origin: Vec3,
    pub angles: Vec3,
    pub visframe: i32,
}

/// Срез `model_t` (brush) (dedup).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BModel {
    pub mins: Vec3,
    pub maxs: Vec3,
    pub radius: f32,
    pub surfaces: Vec<Surface>,
    /// `type == mod_brush`.
    pub is_brush: bool,
}

/// Срез `mnode_t`/`mleaf_t` (dedup): дерево видимости мира.
#[derive(Clone, Debug, PartialEq)]
pub struct MirrorNode {
    pub contents: i32,
    pub visframe: i32,
    pub plane: Plane,
    /// `minmaxs[6]` = mins(3) + maxs(3).
    pub minmaxs: [f32; 6],
    pub children: Option<Box<[MirrorNode; 2]>>,
    pub firstsurface: usize,
    pub numsurfaces: usize,
    /// Лист: диапазон `firstmarksurface..+nummarksurfaces` индексов в surfaces.
    pub firstmarksurface: usize,
    pub nummarksurface: usize,
}

impl Default for MirrorNode {
    fn default() -> Self {
        Self {
            contents: 0,
            visframe: 0,
            plane: Plane::default(),
            minmaxs: [0.0; 6],
            children: None,
            firstsurface: 0,
            numsurfaces: 0,
            firstmarksurface: 0,
            nummarksurface: 0,
        }
    }
}

impl MirrorNode {
    pub fn leaf(contents: i32, visframe: i32, firstmarksurface: usize, nummarksurface: usize) -> Self {
        Self { contents, visframe, firstmarksurface, nummarksurface, ..Self::default() }
    }
    pub fn branch(plane: Plane, visframe: i32, children: [MirrorNode; 2], firstsurface: usize, numsurfaces: usize) -> Self {
        Self {
            contents: 0, visframe, plane, children: Some(Box::new(children)),
            firstsurface, numsurfaces, ..Self::default()
        }
    }
}

/// Мир для `R_FindMirrors` (dedup): корень BSP + поверхности.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WorldModel {
    pub root: MirrorNode,
    pub surfaces: Vec<Surface>,
}

/// Срез `ref_params_t` (dedup).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RefParams {
    pub vieworg: Vec3,
    pub viewangles: Vec3,
    pub only_client_draw: bool,
}

/// Срез `ref_instance_t` (dedup): только поля, трогаемые gl_mirror.c.
#[derive(Clone, Debug, PartialEq)]
pub struct RefInstance {
    pub vieworg: Vec3,
    pub vforward: Vec3,
    pub vright: Vec3,
    pub vup: Vec3,
    pub cullorigin: Vec3,
    pub pvsorigin: Vec3,
    pub cull_vforward: Vec3,
    pub cull_vright: Vec3,
    pub cull_vup: Vec3,
    pub viewport: [i32; 4],
    pub params: u32,
    pub clip_plane: Plane,
    pub clip_flags: u32,
    pub frustum: [Plane; 6],
    pub refdef_vieworg: Vec3,
    pub refdef_viewangles: Vec3,
    pub current_entity: Option<Entity>,
    pub current_is_world: bool,
    pub projection_matrix: Matrix4x4,
    pub modelview_matrix: Matrix4x4,
    pub worldview_matrix: Matrix4x4,
    pub worldview_projection_matrix: Matrix4x4,
    pub object_matrix: Matrix4x4,
}

impl Default for RefInstance {
    fn default() -> Self {
        Self {
            vieworg: [0.0; 3], vforward: [0.0; 3], vright: [0.0; 3], vup: [0.0; 3],
            cullorigin: [0.0; 3], pvsorigin: [0.0; 3],
            cull_vforward: [0.0; 3], cull_vright: [0.0; 3], cull_vup: [0.0; 3],
            viewport: [0; 4], params: 0, clip_plane: Plane::default(), clip_flags: 0,
            frustum: [Plane::default(); 6], refdef_vieworg: [0.0; 3], refdef_viewangles: [0.0; 3],
            current_entity: None, current_is_world: false,
            projection_matrix: IDENTITY, modelview_matrix: IDENTITY,
            worldview_matrix: IDENTITY, worldview_projection_matrix: IDENTITY,
            object_matrix: IDENTITY,
        }
    }
}

/// Одна запись `tr.mirror_entities[i]` (dedup).
/// `chain[0]` — голова C-цепочки (последняя добавленная, prepend).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MirrorEntity {
    pub ent: Option<Entity>,
    /// `ent == clgame.entities` (world) — ветка pvsorigin в C.
    pub is_world: bool,
    pub chain: Vec<Surface>,
}

/// Контекст (dedup срезы глобалок `RI`, `tr`, `r_stats` и viewleaf-глобалок).
#[derive(Clone, Debug, PartialEq)]
pub struct MirrorContext {
    pub ri: RefInstance,
    pub framecount: i32,
    pub visframecount: i32,
    pub modelorg: Vec3,
    /// Слоты mirror-entity; слот 0 — world/static-аккумулятор.
    pub mirror_slots: Vec<MirrorEntity>,
    /// `tr.num_mirror_entities` — сколько слотов уже «назначено» entity.
    pub num_mirror_entities: usize,
    /// `tr.num_mirrors_used`.
    pub num_mirrors_used: usize,
    /// `tr.mirrorTextures[MAX_MIRRORS]`.
    pub mirror_textures: [i32; MAX_MIRRORS],
    /// `r_stats.c_mirror_passes`.
    pub mirror_passes: u32,
    /// `r_viewleaf` / `r_viewleaf2` (id листа из `Mod_PointInLeaf`).
    pub view_leaf: Option<i32>,
    pub view_leaf2: Option<i32>,
}

impl Default for MirrorContext {
    fn default() -> Self {
        Self::new()
    }
}

pub const IDENTITY: Matrix4x4 = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

pub const MAX_MIRRORS: usize = 32; // gl_local.h
pub const SURF_PLANEBACK: u32 = 1 << 1; // bspfile.h BIT(1)
pub const SURF_REFLECT: u32 = 1 << 31; // bspfile.h BIT(31)
pub const CONTENTS_SOLID: i32 = -2; // const.h
pub const PLANE_NONAXIAL: u8 = 3; // mathlib.h
pub const RP_MIRRORVIEW: u32 = 1 << 0;
pub const RP_OLDVIEWLEAF: u32 = 1 << 2;
pub const RP_CLIPPLANE: u32 = 1 << 3;
pub const EQUAL_EPSILON: f32 = 0.001;
pub const PITCH: usize = 0;
pub const YAW: usize = 1;
pub const ROLL: usize = 2;

// ───────────────────────── vec3 / mathlib-хелперы (dedup, реальные) ─────────────────────────

pub fn vec_is_null(v: &Vec3) -> bool {
    // VectorIsNull: все компоненты == 0
    v[0] == 0.0 && v[1] == 0.0 && v[2] == 0.0
}
pub fn vec_dot(a: &Vec3, b: &Vec3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn vec_add(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn vec_sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
/// VectorMA: `out = v + s*acc`.
pub fn vec_ma(v: Vec3, s: f32, acc: Vec3) -> Vec3 {
    [v[0] + s * acc[0], v[1] + s * acc[1], v[2] + s * acc[2]]
}
/// VectorNormalize (макрос mathlib.h): нулевой вектор остаётся нулевым.
pub fn vec_normalize(mut v: Vec3) -> Vec3 {
    let mut ilength = vec_dot(&v, &v).sqrt();
    if ilength != 0.0 {
        ilength = 1.0 / ilength;
    }
    v[0] *= ilength;
    v[1] *= ilength;
    v[2] *= ilength;
    v
}
/// PlaneDiff.
pub fn plane_diff(point: Vec3, plane: &Plane) -> f32 {
    vec_dot(&point, &plane.normal) - plane.dist
}
/// SignbitsForPlane (mathlib.c).
pub fn signbits_for_plane(normal: &Vec3) -> u8 {
    let mut bits = 0u8;
    for i in 0..3 {
        if normal[i] < 0.0 {
            bits |= 1 << i;
        }
    }
    bits
}
/// NearestPOW (mathlib.c).
pub fn nearest_pow(value: i32, round_down: bool) -> i32 {
    let mut n = 1i32;
    if value <= 0 {
        return 1;
    }
    while n < value {
        n <<= 1;
    }
    if round_down && n > value {
        n >>= 1;
    }
    n
}
/// Макрос `bound(low, num, high)`.
pub fn bound_i32(low: i32, num: i32, high: i32) -> i32 {
    let num = if num < high { num } else { high };
    if num >= low { num } else { low }
}
/// anglemod (mathlib.c).
pub fn anglemod(a: f32) -> f32 {
    (360.0f32 / 65536.0) * (((a * (65536.0f32 / 360.0)) as i32 & 65535) as f32)
}
fn deg2rad_sin_cos(deg: f32) -> (f32, f32) {
    ((deg * (core::f32::consts::TAU / 360.0)).sin(), (deg * (core::f32::consts::TAU / 360.0)).cos())
}
/// AngleVectors (mathlib.c, без vectorized SinCos).
pub fn angle_vectors(angles: Vec3) -> (Vec3, Vec3, Vec3) {
    let (sy, cy) = deg2rad_sin_cos(angles[YAW]);
    let (sp, cp) = deg2rad_sin_cos(angles[PITCH]);
    let (sr, cr) = deg2rad_sin_cos(angles[ROLL]);
    let forward = [cp * cy, cp * sy, -sp];
    let right = [-sr * sp * cy - cr * -sy, -sr * sp * sy - cr * cy, -sr * cp];
    let up = [cr * sp * cy - sr * -sy, cr * sp * sy - sr * cy, cr * cp];
    (forward, right, up)
}
/// VectorsAngles (mathlib.c).
pub fn vectors_angles(forward: Vec3, right: Vec3, up: Vec3) -> Vec3 {
    let to_deg = 180.0f32 / core::f32::consts::PI;
    let mut pitch = -forward[2].asin();
    let cpitch = pitch.cos();
    let (yaw, roll);
    if cpitch.abs() > EQUAL_EPSILON {
        let inv = 1.0 / cpitch;
        pitch *= to_deg;
        yaw = forward[1].mul_add(inv, 0.0).atan2(forward[0] * inv) * to_deg;
        roll = (-right[2] * inv).atan2(up[2] * inv) * to_deg;
    } else {
        pitch = if forward[2] > 0.0 { -90.0 } else { 90.0 };
        yaw = right[0].atan2(-right[1]) * to_deg;
        roll = 180.0;
    }
    [pitch, yaw, roll]
}

// ───────────────────────── matrix-хелперы (dedup, реальные) ─────────────────────────

/// Matrix4x4_Concat (gl_rmath.c, полная 4x4).
pub fn matrix_concat(a: &Matrix4x4, b: &Matrix4x4) -> Matrix4x4 {
    let mut out = [[0.0f32; 4]; 4];
    for i in 0..4 {
        for j in 0..4 {
            out[i][j] = a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j] + a[i][3] * b[3][j];
        }
    }
    out
}
/// Matrix4x4_ConcatTransforms (matrixlib.c): только строки 0..3;
/// в C строка 3 не пишется — здесь = identity (NEEDS, см. SUMMARY).
pub fn matrix_concat_transforms(a: &Matrix4x4, b: &Matrix4x4) -> Matrix4x4 {
    let mut out = IDENTITY;
    for i in 0..3 {
        for j in 0..3 {
            out[i][j] = a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j];
        }
        out[i][3] = a[i][0] * b[0][3] + a[i][1] * b[1][3] + a[i][2] * b[2][3] + a[i][3];
    }
    out
}
/// Matrix4x4_CreateTranslate (gl_rmath.c).
pub fn matrix_create_translate(x: f32, y: f32, z: f32) -> Matrix4x4 {
    let mut m = IDENTITY;
    m[0][3] = x;
    m[1][3] = y;
    m[2][3] = z;
    m
}
/// Matrix4x4_CreateScale (gl_rmath.c).
pub fn matrix_create_scale(x: f32) -> Matrix4x4 {
    let mut m = IDENTITY;
    m[0][0] = x;
    m[1][1] = x;
    m[2][2] = x;
    m
}
/// Matrix4x4_ConcatScale: `out = out * scale`.
pub fn matrix_concat_scale(m: &Matrix4x4, x: f32) -> Matrix4x4 {
    matrix_concat(m, &matrix_create_scale(x))
}
/// Matrix4x4_ConcatTranslate: `out = out * translate`.
pub fn matrix_concat_translate(m: &Matrix4x4, x: f32, y: f32, z: f32) -> Matrix4x4 {
    matrix_concat(m, &matrix_create_translate(x, y, z))
}
/// Matrix4x4_VectorTransform.
pub fn matrix_vector_transform(m: &Matrix4x4, v: Vec3) -> Vec3 {
    [
        v[0] * m[0][0] + v[1] * m[0][1] + v[2] * m[0][2] + m[0][3],
        v[0] * m[1][0] + v[1] * m[1][1] + v[2] * m[1][2] + m[1][3],
        v[0] * m[2][0] + v[1] * m[2][1] + v[2] * m[2][2] + m[2][3],
    ]
}
/// Matrix4x4_VectorITransform.
pub fn matrix_vector_itransform(m: &Matrix4x4, v: Vec3) -> Vec3 {
    let d = [v[0] - m[0][3], v[1] - m[1][3], v[2] - m[2][3]];
    [
        d[0] * m[0][0] + d[1] * m[1][0] + d[2] * m[2][0],
        d[0] * m[0][1] + d[1] * m[1][1] + d[2] * m[2][1],
        d[0] * m[0][2] + d[1] * m[1][2] + d[2] * m[2][2],
    ]
}
/// Matrix4x4_TransformPositivePlane (matrixlib.c).
pub fn matrix_transform_positive_plane(m: &Matrix4x4, normal: Vec3, d: f32) -> (Vec3, f32) {
    let scale = (m[0][0] * m[0][0] + m[0][1] * m[0][1] + m[0][2] * m[0][2]).sqrt();
    let iscale = 1.0 / scale;
    let out = [
        (normal[0] * m[0][0] + normal[1] * m[0][1] + normal[2] * m[0][2]) * iscale,
        (normal[0] * m[1][0] + normal[1] * m[1][1] + normal[2] * m[1][2]) * iscale,
        (normal[0] * m[2][0] + normal[1] * m[2][1] + normal[2] * m[2][2]) * iscale,
    ];
    let dist = d * scale + (out[0] * m[0][3] + out[1] * m[1][3] + out[2] * m[2][3]);
    (out, dist)
}
/// Matrix4x4_CreateFromEntity (matrixlib.c, все 4 ветки, без vectorized SinCos).
pub fn matrix_create_from_entity(angles: Vec3, origin: Vec3, scale: f32) -> Matrix4x4 {
    let mut out = [[0.0f32; 4]; 4];
    out[3][3] = 1.0;
    if angles[ROLL] != 0.0 {
        let (sy, cy) = deg2rad_sin_cos(angles[YAW]);
        let (sp, cp) = deg2rad_sin_cos(angles[PITCH]);
        let (sr, cr) = deg2rad_sin_cos(angles[ROLL]);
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
        let (sy, cy) = deg2rad_sin_cos(angles[YAW]);
        let (sp, cp) = deg2rad_sin_cos(angles[PITCH]);
        out[0][0] = (cp * cy) * scale;
        out[0][1] = (-sy) * scale;
        out[0][2] = (sp * cy) * scale;
        out[0][3] = origin[0];
        out[1][0] = (cp * sy) * scale;
        out[1][1] = (cy) * scale;
        out[1][2] = (sp * sy) * scale;
        out[1][3] = origin[1];
        out[2][0] = (-sp) * scale;
        out[2][1] = 0.0;
        out[2][2] = cp * scale;
        out[2][3] = origin[2];
    } else if angles[YAW] != 0.0 {
        let (sy, cy) = deg2rad_sin_cos(angles[YAW]);
        out[0][0] = cy * scale;
        out[0][1] = (-sy) * scale;
        out[0][2] = 0.0;
        out[0][3] = origin[0];
        out[1][0] = sy * scale;
        out[1][1] = cy * scale;
        out[1][2] = 0.0;
        out[1][3] = origin[1];
        out[2][0] = 0.0;
        out[2][1] = 0.0;
        out[2][2] = scale;
        out[2][3] = origin[2];
    } else {
        out[0][0] = scale;
        out[0][3] = origin[0];
        out[1][1] = scale;
        out[1][3] = origin[1];
        out[2][2] = scale;
        out[2][3] = origin[2];
    }
    out
}

// ───────────────────────── GL / scene trait ─────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TexGenCoord {
    S,
    T,
    R,
    Q,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TexGenMode {
    ObjectLinear,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextureKind {
    ScreenCopy, // TEX_SCREENCOPY
}

/// GL-вызовы и перерендер сцены из gl_mirror.c.
/// Дефолты нейтральные (REALIZATION): void-методы — no-op, проверки —
/// `false` (не резать поверхности, POW-viewport), `load_texture_internal`/
/// `point_in_leaf` — `0`, `camera_offset` — нулевой, `log_error` — в stderr.
/// Исключение — [`MirrorRenderer::box_on_plane_side`]: реальный
/// `BoxOnPlaneSide` (world.c) через [`box_on_plane_side`], т.к. это чистая
/// математика этого батча. Реальный GL даёт [`RealMirrorGl`], запись для
/// тестов — [`RecordingMirrorRenderer`]; сцену (render/cull/leaf/frustum)
/// переопределяет интегратор (gl_ref/BSP-шов).
pub trait MirrorRenderer {
    fn tex_gen(&mut self, _coord: TexGenCoord, _mode: TexGenMode) {}
    fn tex_genfv(&mut self, _coord: TexGenCoord, _plane: &[f32; 4]) {}
    fn load_tex_matrix(&mut self, _m: &Matrix4x4) {}
    fn clean_up_texture_units(&mut self, _unit: i32) {}
    fn set_matrix_mode_modelview(&mut self) {}
    fn bind_texture(&mut self, _unit: i32, _tex: i32) {}
    fn copy_tex_image2d(&mut self, _x: i32, _y: i32, _w: i32, _h: i32) {}
    /// Нейтраль: `0` = текстура не создана (`R_AllocateMirrorTexture` это трактует как disable).
    fn load_texture_internal(&mut self, _name: &str, _w: i32, _h: i32) -> i32 {
        0
    }
    fn set_texture_type(&mut self, _tex: i32, _kind: TextureKind) {}
    fn render_scene(&mut self, _ri: &RefInstance) {}
    /// Консервативно `false` → ветка POW в `viewport_for_mirror`.
    fn support_npot(&self) -> bool {
        false
    }
    fn cull_surface(&mut self, _surf: &Surface, _clip_flags: u32) -> bool {
        false
    }
    fn cull_box(&mut self, _mins: Vec3, _maxs: Vec3, _clip_flags: u32) -> bool {
        false
    }
    /// Реальный `BoxOnPlaneSide` (world.c) — чистая математика, не шов.
    fn box_on_plane_side(&mut self, minmaxs: &[f32; 6], plane: &Plane) -> i32 {
        box_on_plane_side(minmaxs, plane)
    }
    fn point_in_leaf(&mut self, _point: Vec3) -> i32 {
        0
    }
    fn find_view_leaf(&mut self) {}
    fn setup_frustum(&mut self) {}
    fn mark_leaves(&mut self) {}
    fn camera_offset(&self) -> Vec3 {
        [0.0, 0.0, 0.0]
    }
    /// Дефолт вывода ошибки — stderr (аналог `MsgDev(D_ERROR)` хоста).
    fn log_error(&mut self, msg: &str) {
        eprint!("{}", msg);
    }
}

/// Пустой рендерер поверх нейтральных дефолтов trait (логика без GL/сцены).
#[derive(Debug, Default, Clone, Copy)]
pub struct NullMirrorRenderer;

impl MirrorRenderer for NullMirrorRenderer {}

/// `BoxOnPlaneSide` (world.c, дословно): 1 — бокс целиком по нормали
/// (`dist1 >= dist`), 2 — целиком за плоскостью (`dist2 < dist`), 3 — страддл.
pub fn box_on_plane_side(minmaxs: &[f32; 6], p: &Plane) -> i32 {
    let (emins, emaxs) = (&minmaxs[0..3], &minmaxs[3..6]);
    let (dist1, dist2) = match p.signbits {
        0 => (
            p.normal[0] * emaxs[0] + p.normal[1] * emaxs[1] + p.normal[2] * emaxs[2],
            p.normal[0] * emins[0] + p.normal[1] * emins[1] + p.normal[2] * emins[2],
        ),
        1 => (
            p.normal[0] * emins[0] + p.normal[1] * emaxs[1] + p.normal[2] * emaxs[2],
            p.normal[0] * emaxs[0] + p.normal[1] * emins[1] + p.normal[2] * emins[2],
        ),
        2 => (
            p.normal[0] * emaxs[0] + p.normal[1] * emins[1] + p.normal[2] * emaxs[2],
            p.normal[0] * emins[0] + p.normal[1] * emaxs[1] + p.normal[2] * emins[2],
        ),
        3 => (
            p.normal[0] * emins[0] + p.normal[1] * emins[1] + p.normal[2] * emaxs[2],
            p.normal[0] * emaxs[0] + p.normal[1] * emaxs[1] + p.normal[2] * emins[2],
        ),
        4 => (
            p.normal[0] * emaxs[0] + p.normal[1] * emaxs[1] + p.normal[2] * emins[2],
            p.normal[0] * emins[0] + p.normal[1] * emins[1] + p.normal[2] * emaxs[2],
        ),
        5 => (
            p.normal[0] * emins[0] + p.normal[1] * emaxs[1] + p.normal[2] * emins[2],
            p.normal[0] * emaxs[0] + p.normal[1] * emins[1] + p.normal[2] * emaxs[2],
        ),
        6 => (
            p.normal[0] * emins[0] + p.normal[1] * emaxs[1] + p.normal[2] * emins[2],
            p.normal[0] * emins[0] + p.normal[1] * emins[1] + p.normal[2] * emaxs[2],
        ),
        7 => (
            p.normal[0] * emaxs[0] + p.normal[1] * emins[1] + p.normal[2] * emins[2],
            p.normal[0] * emins[0] + p.normal[1] * emaxs[1] + p.normal[2] * emaxs[2],
        ),
        _ => (0.0, 0.0),
    };
    let mut sides = 0;
    if dist1 >= p.dist {
        sides = 1;
    }
    if dist2 < p.dist {
        sides |= 2;
    }
    sides
}

/// Транспонирование `Matrix4x4_ToArrayFloatGL` (gl_rmath.c): column-major для `glLoadMatrixf`.
pub fn matrix4x4_to_array_float_gl(src: &Matrix4x4) -> [f32; 16] {
    let mut out = [0.0f32; 16];
    for i in 0..4 {
        for j in 0..4 {
            out[i * 4 + j] = src[j][i];
        }
    }
    out
}

// ───────────────────────── реальный GL FFI + записывающий рендерер ─────────────────────────

/// dedup: C `GLenum`.
pub type GlEnum = u32;
/// dedup: C `GLint`.
pub type GlInt = i32;

pub const GL_TEXTURE_GEN_S: GlEnum = 0x0C60;
pub const GL_TEXTURE_GEN_T: GlEnum = 0x0C61;
pub const GL_TEXTURE_GEN_R: GlEnum = 0x0C62;
pub const GL_TEXTURE_GEN_Q: GlEnum = 0x0C63;
pub const GL_S: GlEnum = 0x2000;
pub const GL_T: GlEnum = 0x2001;
pub const GL_R: GlEnum = 0x2002;
pub const GL_Q: GlEnum = 0x2003;
pub const GL_TEXTURE_GEN_MODE: GlEnum = 0x2500;
pub const GL_OBJECT_LINEAR: GlEnum = 0x2400;
pub const GL_OBJECT_PLANE: GlEnum = 0x2501;
pub const GL_MODELVIEW: GlEnum = 0x1700;
pub const GL_TEXTURE: GlEnum = 0x1702;
pub const GL_TEXTURE_2D: GlEnum = 0x0DE1;
pub const GL_RGB: GlEnum = 0x1907;
pub const GL_RGBA: GlEnum = 0x1908;
pub const GL_UNSIGNED_BYTE: GlEnum = 0x1401;
pub const GL_TEXTURE0_ARB: GlEnum = 0x84C0;
pub const GL_TEXTURE_MIN_FILTER: GlEnum = 0x2801;
pub const GL_TEXTURE_MAG_FILTER: GlEnum = 0x2800;
pub const GL_LINEAR: GlEnum = 0x2601;
pub const GL_EXTENSIONS: GlEnum = 0x1F03;

/// GL-координата texgen'а (`GL_S/T/R/Q`).
pub fn tex_gen_coord_enum(coord: TexGenCoord) -> GlEnum {
    match coord {
        TexGenCoord::S => GL_S,
        TexGenCoord::T => GL_T,
        TexGenCoord::R => GL_R,
        TexGenCoord::Q => GL_Q,
    }
}
/// Capability включения texgen'а (`GL_TEXTURE_GEN_S/T/R/Q`), бит состояния — по возрастанию.
pub fn tex_gen_cap(coord: TexGenCoord) -> GlEnum {
    match coord {
        TexGenCoord::S => GL_TEXTURE_GEN_S,
        TexGenCoord::T => GL_TEXTURE_GEN_T,
        TexGenCoord::R => GL_TEXTURE_GEN_R,
        TexGenCoord::Q => GL_TEXTURE_GEN_Q,
    }
}
fn tex_gen_bit(coord: TexGenCoord) -> u32 {
    match coord {
        TexGenCoord::S => 1,
        TexGenCoord::T => 2,
        TexGenCoord::R => 4,
        TexGenCoord::Q => 8,
    }
}

// Подмножество C API OpenGL 1.x для gl_mirror.c; линкуется системная libGL
// (`#[link(name = "GL")]`), без внешних крейтов (стиль RealGl из W3-B003).
// Контекст крейт НЕ создаёт — текущий контекст создаёт интегратор.
#[link(name = "GL")]
extern "C" {
    fn glEnable(cap: GlEnum);
    fn glDisable(cap: GlEnum);
    fn glTexGeni(coord: GlEnum, pname: GlEnum, param: GlInt);
    fn glTexGenfv(coord: GlEnum, pname: GlEnum, params: *const f32);
    fn glMatrixMode(mode: GlEnum);
    fn glLoadMatrixf(m: *const f32);
    fn glLoadIdentity();
    fn glActiveTexture(tex: GlEnum);
    fn glBindTexture(target: GlEnum, tex: u32);
    fn glCopyTexImage2D(target: GlEnum, level: GlInt, internalformat: GlEnum, x: GlInt, y: GlInt, w: GlInt, h: GlInt, border: GlInt);
    fn glGenTextures(n: GlInt, textures: *mut u32);
    fn glTexImage2D(target: GlEnum, level: GlInt, internalformat: GlInt, w: GlInt, h: GlInt, border: GlInt, format: GlEnum, ty: GlEnum, pixels: *const core::ffi::c_void);
    fn glTexParameteri(target: GlEnum, pname: GlEnum, param: GlInt);
    fn glGetString(name: GlEnum) -> *const u8;
    fn glGetError() -> GlEnum;
}

/// Реальный GL-рендерер зеркал поверх trait'а [`MirrorRenderer`] (стиль
/// RealGl из W3-B003): прямые вызовы подмножества libGL в текущий контекст —
/// texgen S/T/R/Q, tex-матрица, bind/copy в `*screen<i>`-текстуры.
/// `load_texture_internal`/`set_texture_type` ведут минимальный реестр
/// имя→id/тип (в C это таблица текстур `GL_LoadTextureInternal`/
/// `GL_SetTextureType` — точка интеграции). Методы сцены (`render_scene`,
/// cull, leaf, frustum, camera offset) НЕ переопределяет: остаются
/// нейтральные дефолты trait, их реализует интегратор (gl_ref/BSP).
#[derive(Debug, Default)]
pub struct RealMirrorGl {
    active_unit: i32,
    gen_enabled: u32,
    textures: HashMap<String, i32>,
    kinds: HashMap<i32, TextureKind>,
}

impl RealMirrorGl {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn active_unit(&self) -> i32 {
        self.active_unit
    }
    pub fn texture_by_name(&self, name: &str) -> Option<i32> {
        self.textures.get(name).copied()
    }
    pub fn texture_kind(&self, tex: i32) -> Option<TextureKind> {
        self.kinds.get(&tex).copied()
    }
    /// `glGetError()` текущего контекста (0 = GL_NO_ERROR).
    pub fn get_error(&self) -> GlEnum {
        unsafe { glGetError() }
    }
}

impl MirrorRenderer for RealMirrorGl {
    fn tex_gen(&mut self, coord: TexGenCoord, _mode: TexGenMode) {
        let bit = tex_gen_bit(coord);
        unsafe {
            if self.gen_enabled & bit == 0 {
                glEnable(tex_gen_cap(coord));
                self.gen_enabled |= bit;
            }
            glTexGeni(tex_gen_coord_enum(coord), GL_TEXTURE_GEN_MODE, GL_OBJECT_LINEAR as GlInt);
        }
    }
    fn tex_genfv(&mut self, coord: TexGenCoord, plane: &[f32; 4]) {
        unsafe { glTexGenfv(tex_gen_coord_enum(coord), GL_OBJECT_PLANE, plane.as_ptr()) }
    }
    fn load_tex_matrix(&mut self, m: &Matrix4x4) {
        let flat = matrix4x4_to_array_float_gl(m);
        unsafe {
            glMatrixMode(GL_TEXTURE);
            glLoadMatrixf(flat.as_ptr());
        }
    }
    fn clean_up_texture_units(&mut self, last: i32) {
        // Подмножество GL_CleanUpTextureUnits: спуск от active_unit к last,
        // на каждом — identity tex-матрица + выкл. texgen'ов активного юнита.
        let mut i = self.active_unit;
        while i > last - 1 {
            if i >= 0 {
                unsafe {
                    glActiveTexture(GL_TEXTURE0_ARB + i as GlEnum);
                    glMatrixMode(GL_TEXTURE);
                    glLoadIdentity();
                    for c in [TexGenCoord::S, TexGenCoord::T, TexGenCoord::R, TexGenCoord::Q] {
                        if self.gen_enabled & tex_gen_bit(c) != 0 {
                            glDisable(tex_gen_cap(c));
                        }
                    }
                }
                self.gen_enabled = 0;
                self.active_unit = i;
            }
            i -= 1;
            if i >= 0 {
                unsafe { glActiveTexture(GL_TEXTURE0_ARB + i as GlEnum) }
                self.active_unit = i;
            }
        }
        self.active_unit = i;
    }
    fn set_matrix_mode_modelview(&mut self) {
        unsafe { glMatrixMode(GL_MODELVIEW) }
    }
    fn bind_texture(&mut self, unit: i32, tex: i32) {
        unsafe {
            if unit != self.active_unit {
                glActiveTexture(GL_TEXTURE0_ARB + unit.max(0) as GlEnum);
                self.active_unit = unit;
                self.gen_enabled = 0;
            }
            glBindTexture(GL_TEXTURE_2D, if tex < 0 { 0 } else { tex as u32 });
        }
    }
    fn copy_tex_image2d(&mut self, x: i32, y: i32, w: i32, h: i32) {
        // C: pglCopyTexImage2D(GL_TEXTURE_2D, 0, GL_RGB, vp[0], vp[1], vp[2], vp[3], 0)
        unsafe { glCopyTexImage2D(GL_TEXTURE_2D, 0, GL_RGB, x, y, w, h, 0) }
    }
    fn load_texture_internal(&mut self, name: &str, w: i32, h: i32) -> i32 {
        if let Some(&id) = self.textures.get(name) {
            return id;
        }
        let mut id: u32 = 0;
        unsafe {
            glGenTextures(1, &mut id);
            if id == 0 {
                return 0; // нет контекста/имён — зеркало отключено, как при лимите в C
            }
            glBindTexture(GL_TEXTURE_2D, id);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR as GlInt);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR as GlInt);
            glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA as GlInt, w.max(1), h.max(1), 0, GL_RGBA, GL_UNSIGNED_BYTE, core::ptr::null());
        }
        let id = id as i32;
        self.textures.insert(name.to_string(), id);
        id
    }
    fn set_texture_type(&mut self, tex: i32, kind: TextureKind) {
        self.kinds.insert(tex, kind);
    }
    fn support_npot(&self) -> bool {
        unsafe {
            let p = glGetString(GL_EXTENSIONS);
            if p.is_null() {
                return false;
            }
            let exts = core::ffi::CStr::from_ptr(p.cast::<std::ffi::c_char>());
            exts.to_string_lossy().split_whitespace().any(|e| e == "GL_ARB_texture_non_power_of_two")
        }
    }
}

/// Запись GL-вызовов зеркал: последовательность `begin_draw_mirror`/
/// `allocate_mirror_texture`/`end_draw_mirror` тестируется без GPU.
/// `load_texture_internal` дедуплицирует по имени (как реестр текстур в C),
/// id выдаются по возрастанию с 1; cull — `false`, `point_in_leaf` — 0.
#[derive(Debug, Clone, PartialEq)]
pub enum MirrorGlCommand {
    TexGen(TexGenCoord, TexGenMode),
    TexGenfv(TexGenCoord, [f32; 4]),
    LoadTexMatrix([f32; 16]),
    CleanUpTextureUnits(i32),
    MatrixModeModelview,
    BindTexture(i32, i32),
    CopyTexImage2d(i32, i32, i32, i32),
    LoadTextureInternal(String, i32, i32),
    SetTextureType(i32, TextureKind),
    RenderScene,
    LogError(String),
}

#[derive(Debug)]
pub struct RecordingMirrorRenderer {
    pub commands: Vec<MirrorGlCommand>,
    pub npot: bool,
    textures: HashMap<String, i32>,
    next_id: i32,
}

impl RecordingMirrorRenderer {
    pub fn new(npot: bool) -> Self {
        Self { commands: Vec::new(), npot, textures: HashMap::new(), next_id: 1 }
    }
    pub fn has(&self, cmd: &MirrorGlCommand) -> bool {
        self.commands.contains(cmd)
    }
    pub fn count(&self, pred: impl Fn(&MirrorGlCommand) -> bool) -> usize {
        self.commands.iter().filter(|c| pred(c)).count()
    }
    pub fn renders(&self) -> usize {
        self.count(|c| matches!(c, MirrorGlCommand::RenderScene))
    }
}

impl Default for RecordingMirrorRenderer {
    fn default() -> Self {
        Self::new(false)
    }
}

impl MirrorRenderer for RecordingMirrorRenderer {
    fn tex_gen(&mut self, coord: TexGenCoord, mode: TexGenMode) {
        self.commands.push(MirrorGlCommand::TexGen(coord, mode));
    }
    fn tex_genfv(&mut self, coord: TexGenCoord, plane: &[f32; 4]) {
        self.commands.push(MirrorGlCommand::TexGenfv(coord, *plane));
    }
    fn load_tex_matrix(&mut self, m: &Matrix4x4) {
        self.commands.push(MirrorGlCommand::LoadTexMatrix(matrix4x4_to_array_float_gl(m)));
    }
    fn clean_up_texture_units(&mut self, unit: i32) {
        self.commands.push(MirrorGlCommand::CleanUpTextureUnits(unit));
    }
    fn set_matrix_mode_modelview(&mut self) {
        self.commands.push(MirrorGlCommand::MatrixModeModelview);
    }
    fn bind_texture(&mut self, unit: i32, tex: i32) {
        self.commands.push(MirrorGlCommand::BindTexture(unit, tex));
    }
    fn copy_tex_image2d(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.commands.push(MirrorGlCommand::CopyTexImage2d(x, y, w, h));
    }
    fn load_texture_internal(&mut self, name: &str, w: i32, h: i32) -> i32 {
        if let Some(&id) = self.textures.get(name) {
            return id;
        }
        let id = self.next_id;
        self.next_id += 1;
        self.textures.insert(name.to_string(), id);
        self.commands.push(MirrorGlCommand::LoadTextureInternal(name.to_string(), w, h));
        id
    }
    fn set_texture_type(&mut self, tex: i32, kind: TextureKind) {
        self.commands.push(MirrorGlCommand::SetTextureType(tex, kind));
    }
    fn render_scene(&mut self, _ri: &RefInstance) {
        self.commands.push(MirrorGlCommand::RenderScene);
    }
    fn support_npot(&self) -> bool {
        self.npot
    }
    fn log_error(&mut self, msg: &str) {
        self.commands.push(MirrorGlCommand::LogError(msg.to_string()));
    }
}

// ───────────────────────── R_BeginDrawMirror / R_EndDrawMirror ─────────────────────────

/// Чистая часть `R_BeginDrawMirror`: tex-матрица = T(0.5) * (S(0.5) * mirrormatrix).
pub fn mirror_texture_matrix(mirrormatrix: &Matrix4x4) -> Matrix4x4 {
    let mut m1 = IDENTITY;
    m1 = matrix_concat_scale(&m1, 0.5);
    let m2 = matrix_concat(&m1, mirrormatrix);
    let mut m1 = IDENTITY;
    m1 = matrix_concat_translate(&m1, 0.5, 0.5, 0.5);
    matrix_concat(&m1, &m2)
}

/// `R_BeginDrawMirror`: texgen GL_S/T/R/Q OBJECT_LINEAR + unit-строки + tex-матрица.
/// Матрицу возвращает (для тестов/интегратора); GL — через trait.
pub fn begin_draw_mirror<G: MirrorRenderer>(gl: &mut G, mirrormatrix: &Matrix4x4) -> Matrix4x4 {
    let matrix = mirror_texture_matrix(mirrormatrix);
    let coords = [TexGenCoord::S, TexGenCoord::T, TexGenCoord::R, TexGenCoord::Q];
    for c in coords {
        gl.tex_gen(c, TexGenMode::ObjectLinear);
    }
    // genVector[r][i] = (r == i)
    for (r, c) in coords.iter().enumerate() {
        let mut row = [0.0f32; 4];
        row[r] = 1.0;
        gl.tex_genfv(*c, &row);
    }
    gl.load_tex_matrix(&matrix);
    matrix
}

/// `R_EndDrawMirror`.
pub fn end_draw_mirror<G: MirrorRenderer>(gl: &mut G) {
    gl.clean_up_texture_units(0);
    gl.set_matrix_mode_modelview();
}

// ───────────────────────── R_PlaneForMirror ─────────────────────────

/// `R_PlaneForMirror`: плоскость поверхности (+PLANEBACK-инверсия), трансформированная
/// матрицей entity; возвращает (плоскость, entity-матрицу). Реальная математика.
pub fn plane_for_mirror(surf_plane: &Plane, surf_flags: u32, ent: &Entity) -> (Plane, Matrix4x4) {
    let mut out = *surf_plane;
    if surf_flags & SURF_PLANEBACK != 0 {
        out.normal = [-out.normal[0], -out.normal[1], -out.normal[2]];
        out.dist = -out.dist;
    }
    if !vec_is_null(&ent.origin) || !vec_is_null(&ent.angles) {
        let angles = if !vec_is_null(&ent.angles) { ent.angles } else { [0.0; 3] };
        let m = matrix_create_from_entity(angles, ent.origin, 1.0);
        let (normal, dist) = matrix_transform_positive_plane(&m, out.normal, out.dist);
        out.normal = normal;
        out.dist = dist;
        (out, m)
    } else {
        (out, IDENTITY)
    }
}

// ───────────────────────── отражённый взгляд (ядро R_DrawMirrors) ─────────────────────────

/// Отражение точки/базиса камеры относительно плоскости (вырезанная чистая часть пасса).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MirroredView {
    pub origin: Vec3,
    pub forward: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    pub angles: Vec3,
}

fn reflect_vector(v: Vec3, plane: &Plane) -> Vec3 {
    // d = -2 * dot(v, n); v' = v + d*n  (для базиса)
    vec_ma(v, -2.0 * vec_dot(&v, &plane.normal), plane.normal)
}

/// Отражение vieworg/forward/right/up + `VectorsAngles` с инверсией roll (как в C).
pub fn compute_mirror_view(vieworg: Vec3, vforward: Vec3, vright: Vec3, vup: Vec3, plane: &Plane) -> MirroredView {
    // d = -2*(dot(vieworg,n) - dist); origin = vieworg + d*n
    let d = -2.0 * plane_diff(vieworg, plane);
    let origin = vec_ma(vieworg, d, plane.normal);
    let forward = vec_normalize(reflect_vector(vforward, plane));
    let right = vec_normalize(reflect_vector(vright, plane));
    let up = vec_normalize(reflect_vector(vup, plane));
    let mut angles = vectors_angles(forward, right, up);
    angles[ROLL] = -angles[ROLL];
    MirroredView { origin, forward, right, up, angles }
}

/// Viewport зеркального пасса (ветка NPOT / POW из `R_DrawMirrors`).
pub fn viewport_for_mirror(viewport: [i32; 4], support_npot: bool) -> [i32; 4] {
    let mut vp = viewport;
    if support_npot {
        vp[2] = bound_i32(96, vp[2], 1024);
        vp[3] = bound_i32(72, vp[3], 768);
    } else {
        vp[2] = bound_i32(128, nearest_pow(vp[2], true), 1024);
        vp[3] = bound_i32(64, nearest_pow(vp[3], true), 512);
    }
    vp
}

// ───────────────────────── R_AllocateMirrorTexture ─────────────────────────

/// Имя `*screen%i` (C: `char txName[16]`, snprintf).
pub fn screen_texture_name(i: usize) -> String {
    format!("*screen{}", i)
}

/// `R_AllocateMirrorTexture`: слот из пула, создание `*screen<i>` при пустом слоте,
/// bind + copy. Возвращает 0 при превышении `MAX_MIRRORS` (после `log_error`).
pub fn allocate_mirror_texture<G: MirrorRenderer>(
    textures: &mut [i32; MAX_MIRRORS],
    num_used: &mut usize,
    gl: &mut G,
    viewport: [i32; 4],
) -> i32 {
    let i = *num_used;
    if i >= MAX_MIRRORS {
        gl.log_error("R_AllocateMirrorTexture: mirror textures limit exceeded!\n");
        return 0;
    }
    let mut texture = textures[i];
    *num_used += 1;
    if texture == 0 {
        let name = screen_texture_name(i);
        texture = gl.load_texture_internal(&name, viewport[2], viewport[3]);
        gl.set_texture_type(texture, TextureKind::ScreenCopy);
        textures[i] = texture;
    }
    gl.bind_texture(0, texture);
    gl.copy_tex_image2d(viewport[0], viewport[1], viewport[2], viewport[3]);
    texture
}

// ───────────────────────── контекст: слоты/цепи ─────────────────────────

impl MirrorContext {
    pub fn new() -> Self {
        Self {
            ri: RefInstance::default(),
            framecount: 0,
            visframecount: 0,
            modelorg: [0.0; 3],
            mirror_slots: vec![MirrorEntity::default()],
            num_mirror_entities: 0,
            num_mirrors_used: 0,
            mirror_textures: [0; MAX_MIRRORS],
            mirror_passes: 0,
            view_leaf: None,
            view_leaf2: None,
        }
    }

    pub fn ensure_slot(&mut self, idx: usize) {
        while self.mirror_slots.len() <= idx {
            self.mirror_slots.push(MirrorEntity::default());
        }
    }
    /// Prepend в цепь слота (C: `x->mirrorchain = slot.chain; slot.chain = x`).
    pub fn prepend_mirror_surface(&mut self, slot: usize, surf: Surface) {
        self.ensure_slot(slot);
        self.mirror_slots[slot].chain.insert(0, surf);
    }
    /// Prepend в world-слот 0 (`tr.mirror_entities[0].chain`).
    pub fn prepend_world_surface(&mut self, surf: Surface) {
        self.prepend_mirror_surface(0, surf);
    }
}

// ───────────────────────── R_DrawMirrors ─────────────────────────

/// `R_DrawMirrors`: по слотам 0..num_mirror_entities, dedup одинаковых сырых плоскостей,
/// отражённый пасс через `gl.render_scene`, аллокация текстуры, personal matrix.
/// Восстанавливает `RI`, `framecount`, счётчики; чистит цепи слотов.
pub fn draw_mirrors<G: MirrorRenderer>(ctx: &mut MirrorContext, gl: &mut G) {
    if ctx.num_mirror_entities == 0 {
        return; // no mirrors for this frame
    }
    let old_ri = ctx.ri.clone();
    let old_pvsorigin = old_ri.pvsorigin;
    let old_framecount = ctx.framecount;
    let num_entities = ctx.num_mirror_entities;

    for ei in 0..num_entities {
        ctx.ensure_slot(ei);
        let chain_len = ctx.mirror_slots[ei].chain.len();
        let ent = ctx.mirror_slots[ei].ent.clone();
        let is_world = ctx.mirror_slots[ei].is_world;
        let transform = ent.clone().unwrap_or_default();

        for idx in 0..chain_len {
            ctx.ri.current_entity = ent.clone();
            ctx.ri.current_is_world = is_world;

            // Dedup: та же raw-плоскость (dist + normal) у ранее пройденной поверхности.
            // В C сравнение идёт по surf->plane, а не по трансформированной плоскости.
            if idx != 0 {
                let cur_plane = ctx.mirror_slots[ei].chain[idx].plane;
                let mut found: Option<usize> = None;
                for ti in 0..idx {
                    let tmp = &ctx.mirror_slots[ei].chain[ti];
                    if tmp.mirrortexturenum == 0 {
                        continue;
                    }
                    if cur_plane.dist != tmp.plane.dist {
                        continue;
                    }
                    if cur_plane.normal != tmp.plane.normal {
                        continue;
                    }
                    found = Some(ti);
                    break;
                }
                if let Some(ti) = found {
                    let tmp = ctx.mirror_slots[ei].chain[ti].clone();
                    ctx.mirror_slots[ei].chain[idx].mirrormatrix = tmp.mirrormatrix;
                    ctx.mirror_slots[ei].chain[idx].mirrortexturenum = tmp.mirrortexturenum;
                    continue; // pass skipped (в C RI при этом не восстанавливается)
                }
            }

            let (raw_plane, surf_flags, extra_origin) = {
                let s = &ctx.mirror_slots[ei].chain[idx];
                (s.plane, s.flags, s.origin)
            };
            let (plane, mirrormatrix) = plane_for_mirror(&raw_plane, surf_flags, &transform);
            let mirrored = compute_mirror_view(ctx.ri.vieworg, ctx.ri.vforward, ctx.ri.vright, ctx.ri.vup, &plane);

            ctx.ri.params = RP_MIRRORVIEW | RP_CLIPPLANE | RP_OLDVIEWLEAF;
            ctx.ri.clip_plane = plane;
            ctx.ri.clip_flags |= 1 << 5;
            ctx.ri.frustum[5] = plane;
            ctx.ri.frustum[5].signbits = signbits_for_plane(&plane.normal);
            ctx.ri.frustum[5].typ = PLANE_NONAXIAL;
            ctx.ri.refdef_viewangles = [
                anglemod(mirrored.angles[PITCH]),
                anglemod(mirrored.angles[YAW]),
                anglemod(mirrored.angles[ROLL]),
            ];
            ctx.ri.refdef_vieworg = mirrored.origin;
            ctx.ri.cullorigin = mirrored.origin;

            // pvsorigin перед плоскостью, чтобы не получить полную видимость на world-зеркалах
            let pvs_point = if is_world {
                vec_add(extra_origin, plane.normal)
            } else {
                vec_add(matrix_vector_transform(&mirrormatrix, extra_origin), plane.normal)
            };
            ctx.ri.pvsorigin = pvs_point;

            ctx.view_leaf = Some(gl.point_in_leaf(old_pvsorigin));
            let mp = ctx.ri.pvsorigin;
            ctx.view_leaf2 = Some(gl.point_in_leaf(mp));

            let npot = gl.support_npot();
            let vp = ctx.ri.viewport;
            ctx.ri.viewport = viewport_for_mirror(vp, npot);

            ctx.framecount += 1;
            gl.render_scene(&ctx.ri);
            ctx.mirror_passes += 1;

            let vp = ctx.ri.viewport;
            let tex = allocate_mirror_texture(&mut ctx.mirror_textures, &mut ctx.num_mirrors_used, gl, vp);
            ctx.mirror_slots[ei].chain[idx].mirrortexturenum = tex;

            // personal projection matrix; в C else-ветка перезаписывает RI.modelviewMatrix
            // через ConcatTransforms и использует уже новое значение — сохранено как есть.
            if vec_is_null(&transform.origin) && vec_is_null(&transform.angles) {
                let m = ctx.ri.worldview_projection_matrix;
                ctx.mirror_slots[ei].chain[idx].mirrormatrix = m;
            } else {
                ctx.ri.modelview_matrix = matrix_concat_transforms(&ctx.ri.worldview_matrix, &mirrormatrix);
                let m = matrix_concat(&ctx.ri.projection_matrix, &ctx.ri.modelview_matrix);
                ctx.mirror_slots[ei].chain[idx].mirrormatrix = m;
            }

            ctx.ri = old_ri.clone();
        }

        ctx.mirror_slots[ei].chain.clear();
        ctx.mirror_slots[ei].ent = None;
        ctx.mirror_slots[ei].is_world = false;
    }

    ctx.view_leaf = None; // force markleafs next frame
    ctx.view_leaf2 = None;
    ctx.framecount = old_framecount;
    ctx.num_mirror_entities = 0;
    ctx.num_mirrors_used = 0;
}

// ───────────────────────── R_RecursiveMirrorNode ─────────────────────────

/// `R_RecursiveMirrorNode`: обход BSP мира с clipflags фрустума, штамп visframe
/// у marks листа, prepend SURF_REFLECT-поверхностей в world-слот 0.
pub fn recursive_mirror_node<G: MirrorRenderer>(
    node: &MirrorNode,
    surfaces: &mut [Surface],
    ctx: &mut MirrorContext,
    gl: &mut G,
    clipflags_in: u32,
) {
    if node.contents == CONTENTS_SOLID {
        return;
    }
    if node.visframe != ctx.visframecount {
        return;
    }
    let mut clipflags = clipflags_in;
    if clipflags != 0 {
        for i in 0..6 {
            if clipflags & (1 << i) == 0 {
                continue;
            }
            let plane = ctx.ri.frustum[i];
            let clipped = gl.box_on_plane_side(&node.minmaxs, &plane);
            if clipped == 2 {
                return;
            }
            if clipped == 1 {
                clipflags &= !(1 << i);
            }
        }
    }
    // лист
    if node.contents < 0 {
        let end = (node.firstmarksurface + node.nummarksurface).min(surfaces.len());
        for s in surfaces.iter_mut().take(end).skip(node.firstmarksurface) {
            s.visframe = ctx.framecount;
        }
        return;
    }
    let children = match &node.children {
        Some(c) => c,
        None => return,
    };
    let dot = plane_diff(ctx.modelorg, &node.plane);
    let side: usize = if dot >= 0.0 { 0 } else { 1 };

    recursive_mirror_node(&children[side], surfaces, ctx, gl, clipflags);

    let end = (node.firstsurface + node.numsurfaces).min(surfaces.len());
    for si in node.firstsurface..end {
        if surfaces[si].flags & SURF_REFLECT == 0 {
            continue;
        }
        if gl.cull_surface(&surfaces[si], clipflags) {
            continue;
        }
        let surf = surfaces[si].clone();
        ctx.prepend_world_surface(surf);
    }

    recursive_mirror_node(&children[1 - side], surfaces, ctx, gl, clipflags);
}

// ───────────────────────── R_FindBmodelMirrors ─────────────────────────

/// `R_FindBmodelMirrors`: cull бокса (static — модельный, dynamic — origin±radius при
/// повороте), personal objectMatrix, prepend SURF_REFLECT-поверхностей в слот
/// `num_mirror_entities`; dynamic с непустой цепью занимает слот и инкрементит счётчик.
pub fn find_bmodel_mirrors<G: MirrorRenderer>(
    ctx: &mut MirrorContext,
    gl: &mut G,
    model: &BModel,
    ent: &mut Entity,
    static_entity: bool,
) {
    let clip_flags: u32;
    if static_entity {
        ctx.ri.object_matrix = IDENTITY;
        if gl.cull_box(model.mins, model.maxs, ctx.ri.clip_flags) {
            return;
        }
        ctx.modelorg = ctx.ri.cullorigin;
        clip_flags = ctx.ri.clip_flags;
    } else {
        let rotated = !vec_is_null(&ent.angles);
        let (mins, maxs) = if rotated {
            let mut mins = [0.0; 3];
            let mut maxs = [0.0; 3];
            for i in 0..3 {
                mins[i] = ent.origin[i] - model.radius;
                maxs[i] = ent.origin[i] + model.radius;
            }
            (mins, maxs)
        } else {
            (vec_add(ent.origin, model.mins), vec_add(ent.origin, model.maxs))
        };
        if gl.cull_box(mins, maxs, ctx.ri.clip_flags) {
            return;
        }
        if !vec_is_null(&ent.origin) || !vec_is_null(&ent.angles) {
            let angles = if rotated { ent.angles } else { [0.0; 3] };
            ctx.ri.object_matrix = matrix_create_from_entity(angles, ent.origin, 1.0);
        } else {
            ctx.ri.object_matrix = IDENTITY;
        }
        ent.visframe = ctx.framecount;
        if rotated {
            ctx.modelorg = matrix_vector_itransform(&ctx.ri.object_matrix, ctx.ri.cullorigin);
        } else {
            ctx.modelorg = vec_sub(ctx.ri.cullorigin, ent.origin);
        }
        clip_flags = 0;
    }

    let target = ctx.num_mirror_entities;
    ctx.ensure_slot(target);
    for surf in model.surfaces.clone() {
        if surf.flags & SURF_REFLECT == 0 {
            continue;
        }
        if gl.cull_surface(&surf, clip_flags) {
            continue;
        }
        ctx.mirror_slots[target].chain.insert(0, surf);
    }

    if !static_entity && !ctx.mirror_slots[target].chain.is_empty() {
        ctx.mirror_slots[target].ent = Some(*ent);
        ctx.mirror_slots[target].is_world = false;
        ctx.num_mirror_entities += 1;
    }
}

// ───────────────────────── R_CheckEntitiesOnList ─────────────────────────

/// `R_CheckEntitiesOnList`: static (slot 0 → промоушн world), затем solid, затем trans.
/// Только brush-модели (`mod_brush`), как switch в C.
pub fn check_entities_on_list<G: MirrorRenderer>(
    ctx: &mut MirrorContext,
    gl: &mut G,
    static_entities: &mut [(Entity, BModel)],
    solid_entities: &mut [(Entity, BModel)],
    trans_entities: &mut [(Entity, BModel)],
    world_entity: &Entity,
) {
    for (ent, model) in static_entities.iter_mut() {
        ctx.ri.current_entity = Some(*ent);
        ctx.ri.current_is_world = false;
        if model.is_brush {
            find_bmodel_mirrors(ctx, gl, model, ent, true);
        }
    }
    ctx.ensure_slot(0);
    if !ctx.mirror_slots[0].chain.is_empty() {
        ctx.mirror_slots[0].ent = Some(*world_entity);
        ctx.mirror_slots[0].is_world = true;
        ctx.num_mirror_entities += 1;
    }
    for (ent, model) in solid_entities.iter_mut() {
        ctx.ri.current_entity = Some(*ent);
        ctx.ri.current_is_world = false;
        if model.is_brush {
            find_bmodel_mirrors(ctx, gl, model, ent, false);
        }
    }
    for (ent, model) in trans_entities.iter_mut() {
        ctx.ri.current_entity = Some(*ent);
        ctx.ri.current_is_world = false;
        if model.is_brush {
            find_bmodel_mirrors(ctx, gl, model, ent, false);
        }
    }
}

// ───────────────────────── R_FindMirrors ─────────────────────────

pub struct FindMirrorsArgs<'a> {
    pub fd: &'a RefParams,
    pub world_has_mirrors: bool,
    pub draw_ortho: bool,
    pub draw_world: bool,
    pub has_worldmodel: bool,
    pub thirdperson: bool,
    pub lockcull: bool,
    pub world_entity: Entity,
}

/// `R_FindMirrors`: guard, thirdperson-смещение камеры, базис камеры, frustum/leaves
/// через trait, `R_RecursiveMirrorNode` по миру, затем `R_CheckEntitiesOnList`.
pub fn find_mirrors<G: MirrorRenderer>(
    ctx: &mut MirrorContext,
    gl: &mut G,
    args: &FindMirrorsArgs,
    world: &mut WorldModel,
    static_entities: &mut [(Entity, BModel)],
    solid_entities: &mut [(Entity, BModel)],
    trans_entities: &mut [(Entity, BModel)],
) {
    if !args.world_has_mirrors || args.draw_ortho || !args.draw_world || args.fd.only_client_draw || !args.has_worldmodel {
        return;
    }
    ctx.ri.refdef_vieworg = args.fd.vieworg;
    ctx.ri.refdef_viewangles = args.fd.viewangles;

    let (view_org, view_ang) = if args.thirdperson {
        let cam_ofs = gl.camera_offset();
        let view_ang = [cam_ofs[PITCH], cam_ofs[YAW], 0.0];
        let (vpn, _, _) = angle_vectors(view_ang);
        (vec_ma(args.fd.vieworg, -cam_ofs[ROLL], vpn), view_ang)
    } else {
        (args.fd.vieworg, args.fd.viewangles)
    };

    ctx.ri.vieworg = view_org;
    let (forward, right, up) = angle_vectors(view_ang);
    ctx.ri.vforward = forward;
    ctx.ri.vright = right;
    ctx.ri.vup = up;
    ctx.ri.pvsorigin = ctx.ri.vieworg;

    if !args.lockcull {
        ctx.ri.cullorigin = ctx.ri.vieworg;
        ctx.ri.cull_vforward = ctx.ri.vforward;
        ctx.ri.cull_vright = ctx.ri.vright;
        ctx.ri.cull_vup = ctx.ri.vup;
    }

    gl.find_view_leaf();
    gl.setup_frustum();
    gl.mark_leaves();

    ctx.modelorg = ctx.ri.cullorigin;
    ctx.ri.current_entity = Some(args.world_entity);
    ctx.ri.current_is_world = true;

    let clip_flags = ctx.ri.clip_flags;
    let WorldModel { root, surfaces } = world;
    recursive_mirror_node(root, surfaces, ctx, gl, clip_flags);

    check_entities_on_list(ctx, gl, static_entities, solid_entities, trans_entities, &args.world_entity);
}

// ───────────────────────── tests ─────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        logs: Vec<String>,
        renders: u32,
        creates: u32,
        npot: bool,
    }
    impl Mock {
        fn new(npot: bool) -> Self {
            Self { logs: Vec::new(), renders: 0, creates: 0, npot }
        }
    }
    impl MirrorRenderer for Mock {
        fn tex_gen(&mut self, _: TexGenCoord, _: TexGenMode) {}
        fn tex_genfv(&mut self, _: TexGenCoord, _: &[f32; 4]) {}
        fn load_tex_matrix(&mut self, _: &Matrix4x4) {}
        fn clean_up_texture_units(&mut self, _: i32) {}
        fn set_matrix_mode_modelview(&mut self) {}
        fn bind_texture(&mut self, _: i32, _: i32) {}
        fn copy_tex_image2d(&mut self, _: i32, _: i32, _: i32, _: i32) {}
        fn load_texture_internal(&mut self, _n: &str, _w: i32, _h: i32) -> i32 {
            self.creates += 1;
            77
        }
        fn set_texture_type(&mut self, _: i32, _: TextureKind) {}
        fn render_scene(&mut self, _ri: &RefInstance) {
            self.renders += 1;
        }
        fn support_npot(&self) -> bool {
            self.npot
        }
        fn cull_surface(&mut self, _: &Surface, _: u32) -> bool {
            false
        }
        fn cull_box(&mut self, _: Vec3, _: Vec3, _: u32) -> bool {
            false
        }
        fn box_on_plane_side(&mut self, _: &[f32; 6], _: &Plane) -> i32 {
            0
        }
        fn point_in_leaf(&mut self, _: Vec3) -> i32 {
            0
        }
        fn find_view_leaf(&mut self) {}
        fn setup_frustum(&mut self) {}
        fn mark_leaves(&mut self) {}
        fn camera_offset(&self) -> Vec3 {
            [0.0, 0.0, 0.0]
        }
        fn log_error(&mut self, msg: &str) {
            self.logs.push(msg.to_string());
        }
    }

    fn approx(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }
    fn plane(normal: Vec3, dist: f32) -> Plane {
        Plane { normal, dist, typ: 0, signbits: 0, pad: [0; 2] }
    }

    #[test]
    fn plane_for_mirror_world_identity() {
        let ent = Entity::default();
        let (out, m) = plane_for_mirror(&plane([1.0, 0.0, 0.0], 5.0), 0, &ent);
        assert_eq!(out.normal, [1.0, 0.0, 0.0]);
        assert_eq!(out.dist, 5.0);
        assert_eq!(m, IDENTITY);
    }

    #[test]
    fn plane_for_mirror_planeback_negates() {
        let ent = Entity::default();
        let (out, _) = plane_for_mirror(&plane([1.0, 0.0, 0.0], 5.0), SURF_PLANEBACK, &ent);
        assert_eq!(out.normal, [-1.0, 0.0, 0.0]);
        assert_eq!(out.dist, -5.0);
    }

    #[test]
    fn plane_for_mirror_translated_entity() {
        let ent = Entity { origin: [10.0, 0.0, 0.0], angles: [0.0; 3], visframe: 0 };
        let (out, _) = plane_for_mirror(&plane([1.0, 0.0, 0.0], 5.0), 0, &ent);
        assert!(approx(out.normal[0], 1.0));
        assert!(approx(out.dist, 15.0), "dist={}", out.dist);
    }

    #[test]
    fn plane_for_mirror_yaw90_rotates_normal() {
        let ent = Entity { origin: [0.0; 3], angles: [0.0, 90.0, 0.0], visframe: 0 };
        let (out, _) = plane_for_mirror(&plane([1.0, 0.0, 0.0], 0.0), 0, &ent);
        assert!(approx(out.normal[0], 0.0), "{:?}", out.normal);
        assert!(approx(out.normal[1], 1.0), "{:?}", out.normal);
        assert!(approx(out.normal[2], 0.0));
    }

    #[test]
    fn compute_mirror_view_reflects_origin_and_forward() {
        let p = plane([0.0, 0.0, 1.0], 0.0);
        let v = compute_mirror_view([1.0, 2.0, 3.0], [0.0, 0.0, -1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], &p);
        assert_eq!(v.origin, [1.0, 2.0, -3.0]);
        assert!(approx(v.forward[2], 1.0));
        assert_eq!(v.right, [1.0, 0.0, 0.0]);
    }

    #[test]
    fn texture_matrix_identity_mirror() {
        let m = mirror_texture_matrix(&IDENTITY);
        for i in 0..3 {
            assert!(approx(m[i][i], 0.5), "m[{i}][{i}]={}", m[i][i]);
            assert!(approx(m[i][3], 0.5), "m[{i}][3]={}", m[i][3]);
        }
    }

    #[test]
    fn viewport_bounds() {
        assert_eq!(viewport_for_mirror([0, 0, 800, 600], true), [0, 0, 800, 600]);
        assert_eq!(viewport_for_mirror([0, 0, 800, 600], false), [0, 0, 512, 512]);
        assert_eq!(viewport_for_mirror([0, 0, 10, 10], true), [0, 0, 96, 72]);
    }

    #[test]
    fn misc_mathlib_helpers() {
        assert_eq!(nearest_pow(800, true), 512);
        assert_eq!(nearest_pow(800, false), 1024);
        assert_eq!(nearest_pow(0, true), 1);
        assert_eq!(signbits_for_plane(&[-1.0, 2.0, -3.0]), 0b101);
        // anglemod в C квантует к шагу 360/65536 (~0.0055): 370 -> 9.9976, не ровно 10.
        assert!((anglemod(370.0) - 10.0).abs() < 0.01, "{}", anglemod(370.0));
        let a = vectors_angles([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]);
        assert!(approx(a[0], 0.0) && approx(a[1], 0.0) && approx(a[2], 0.0), "{a:?}");
        let (f, r, u) = angle_vectors([0.0, 0.0, 0.0]);
        assert_eq!(f, [1.0, 0.0, 0.0]);
        assert_eq!(r, [0.0, -1.0, 0.0]);
        assert_eq!(u, [0.0, 0.0, 1.0]);
    }

    #[test]
    fn allocate_limit_and_create() {
        let mut gl = Mock::new(true);
        let mut textures = [0i32; MAX_MIRRORS];
        let mut used = MAX_MIRRORS;
        assert_eq!(allocate_mirror_texture(&mut textures, &mut used, &mut gl, [0, 0, 64, 64]), 0);
        assert_eq!(gl.logs.len(), 1);

        let mut used = 0usize;
        let t = allocate_mirror_texture(&mut textures, &mut used, &mut gl, [0, 0, 64, 64]);
        assert_eq!(t, 77);
        assert_eq!(textures[0], 77);
        assert_eq!(used, 1);
        assert_eq!(gl.creates, 1);
        assert_eq!(screen_texture_name(0), "*screen0");
    }

    #[test]
    fn draw_mirrors_dedup_same_plane_one_pass() {
        let mut ctx = MirrorContext::new();
        ctx.ri.vieworg = [0.0, 0.0, 10.0];
        ctx.ri.vforward = [0.0, 0.0, -1.0];
        ctx.ri.vright = [1.0, 0.0, 0.0];
        ctx.ri.vup = [0.0, 1.0, 0.0];
        ctx.ri.viewport = [0, 0, 800, 600];
        ctx.framecount = 5;
        let world_ent = Entity::default();
        let surf = Surface { plane: plane([0.0, 0.0, 1.0], 0.0), ..Surface::default() };
        ctx.ensure_slot(0);
        ctx.mirror_slots[0].ent = Some(world_ent);
        ctx.mirror_slots[0].is_world = true;
        ctx.mirror_slots[0].chain = vec![surf.clone(), surf];
        ctx.num_mirror_entities = 1;

        let mut gl = Mock::new(true);
        draw_mirrors(&mut ctx, &mut gl);
        assert_eq!(gl.renders, 1);
        assert_eq!(ctx.mirror_passes, 1);
        assert_eq!(ctx.framecount, 5);
        assert_eq!(ctx.num_mirror_entities, 0);
        assert_eq!(ctx.num_mirrors_used, 0);
        assert_eq!(ctx.mirror_textures[0], 77);
    }

    #[test]
    fn recursive_node_marks_leaf_and_collects_reflect() {
        let mut surfaces = vec![
            Surface { flags: SURF_REFLECT, ..Surface::default() },
            Surface::default(),
        ];
        let leaf_mark = MirrorNode::leaf(-1, 7, 0, 1);
        let leaf_empty = MirrorNode::leaf(-1, 7, 0, 0);
        let root = MirrorNode::branch(plane([0.0, 0.0, 1.0], 0.0), 7, [leaf_mark, leaf_empty], 0, 2);
        let mut ctx = MirrorContext::new();
        ctx.visframecount = 7;
        ctx.framecount = 3;
        ctx.modelorg = [0.0, 0.0, 10.0];
        let mut gl = Mock::new(true);
        recursive_mirror_node(&root, &mut surfaces, &mut ctx, &mut gl, 0);
        assert_eq!(surfaces[0].visframe, 3);
        assert_eq!(ctx.mirror_slots[0].chain.len(), 1);
        assert_eq!(ctx.mirror_slots[0].chain[0].flags & SURF_REFLECT, SURF_REFLECT);
    }

    #[test]
    fn find_bmodel_static_promotes_world_slot() {
        let model = BModel {
            mins: [-1.0; 3], maxs: [1.0; 3], radius: 1.0, is_brush: true,
            surfaces: vec![
                Surface { flags: SURF_REFLECT, ..Surface::default() },
                Surface::default(),
            ],
        };
        let mut static_list = vec![(Entity::default(), model)];
        let mut solid: Vec<(Entity, BModel)> = Vec::new();
        let mut trans: Vec<(Entity, BModel)> = Vec::new();
        let mut ctx = MirrorContext::new();
        let mut gl = Mock::new(true);
        check_entities_on_list(&mut ctx, &mut gl, &mut static_list, &mut solid, &mut trans, &Entity::default());
        assert_eq!(ctx.mirror_slots[0].chain.len(), 1);
        assert!(ctx.mirror_slots[0].is_world);
        assert_eq!(ctx.num_mirror_entities, 1);
    }

    #[test]
    fn find_bmodel_dynamic_sets_visframe_and_promotes() {
        let model = BModel {
            mins: [-1.0; 3], maxs: [1.0; 3], radius: 1.0, is_brush: true,
            surfaces: vec![Surface { flags: SURF_REFLECT, ..Surface::default() }],
        };
        let mut ent = Entity::default();
        let mut ctx = MirrorContext::new();
        ctx.framecount = 9;
        let mut gl = Mock::new(true);
        find_bmodel_mirrors(&mut ctx, &mut gl, &model, &mut ent, false);
        assert_eq!(ent.visframe, 9);
        assert_eq!(ctx.num_mirror_entities, 1);
        assert_eq!(ctx.mirror_slots[0].chain.len(), 1);
        assert!(ctx.mirror_slots[0].ent.is_some());
    }

    #[test]
    fn begin_end_draw_mirror_gl_calls() {
        let mut gl = Mock::new(true);
        let m = begin_draw_mirror(&mut gl, &IDENTITY);
        assert!(approx(m[0][0], 0.5));
        end_draw_mirror(&mut gl);
    }

    #[test]
    fn box_on_plane_side_front_back_straddle() {
        // normal +X, dist=0, signbits=0: dist1 = maxs.x, dist2 = mins.x
        let p = Plane { normal: [1.0, 0.0, 0.0], dist: 0.0, typ: 0, signbits: 0, pad: [0; 2] };
        assert_eq!(box_on_plane_side(&[1.0, -1.0, -1.0, 2.0, 1.0, 1.0], &p), 1);
        assert_eq!(box_on_plane_side(&[-2.0, -1.0, -1.0, -1.0, 1.0, 1.0], &p), 2);
        assert_eq!(box_on_plane_side(&[-1.0, -1.0, -1.0, 1.0, 1.0, 1.0], &p), 3);
        // signbits=1 (normal.x < 0): dist1 = mins.x*nx + …, dist2 = maxs.x*nx + …
        let pn = Plane { normal: [-1.0, 0.0, 0.0], dist: 0.0, typ: 0, signbits: 1, pad: [0; 2] };
        assert_eq!(box_on_plane_side(&[-2.0, -1.0, -1.0, -1.0, 1.0, 1.0], &pn), 1);
        assert_eq!(box_on_plane_side(&[1.0, -1.0, -1.0, 2.0, 1.0, 1.0], &pn), 2);
    }

    #[test]
    fn matrix_to_array_float_gl_transposes() {
        let mut m = IDENTITY;
        m[0][3] = 10.0;
        m[1][3] = 20.0;
        let flat = matrix4x4_to_array_float_gl(&m);
        assert_eq!(flat[3], 0.0);
        assert_eq!(flat[12], 10.0);
        assert_eq!(flat[13], 20.0);
        assert_eq!(flat[15], 1.0);
        let flat_i = matrix4x4_to_array_float_gl(&IDENTITY);
        assert_eq!(flat_i, [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn null_renderer_neutral_defaults() {
        let mut gl = NullMirrorRenderer;
        assert!(!gl.support_npot());
        assert!(!gl.cull_surface(&Surface::default(), 0));
        assert!(!gl.cull_box([0.0; 3], [1.0; 3], 0));
        assert_eq!(gl.point_in_leaf([0.0; 3]), 0);
        assert_eq!(gl.camera_offset(), [0.0, 0.0, 0.0]);
        assert_eq!(gl.load_texture_internal("*screen0", 64, 64), 0);
        // box_on_plane_side — дефолт реальный (не нейтраль)
        let p = Plane { normal: [1.0, 0.0, 0.0], dist: 0.0, typ: 0, signbits: 0, pad: [0; 2] };
        assert_eq!(gl.box_on_plane_side(&[1.0, -1.0, -1.0, 2.0, 1.0, 1.0], &p), 1);
        // void-методы дефолта не падают
        gl.tex_gen(TexGenCoord::S, TexGenMode::ObjectLinear);
        gl.render_scene(&RefInstance::default());
        gl.log_error("");
    }

    #[test]
    fn recording_begin_end_and_allocate_sequence() {
        let mut gl = RecordingMirrorRenderer::new(true);
        let m = begin_draw_mirror(&mut gl, &IDENTITY);
        assert!(approx(m[1][1], 0.5));
        end_draw_mirror(&mut gl);
        assert_eq!(gl.count(|c| matches!(c, MirrorGlCommand::TexGen(_, _))), 4);
        assert_eq!(gl.count(|c| matches!(c, MirrorGlCommand::TexGenfv(_, _))), 4);
        assert!(gl.has(&MirrorGlCommand::CleanUpTextureUnits(0)));
        assert!(gl.has(&MirrorGlCommand::MatrixModeModelview));
        let flat = matrix4x4_to_array_float_gl(&m);
        assert!(gl.has(&MirrorGlCommand::LoadTexMatrix(flat)));

        let mut textures = [0i32; MAX_MIRRORS];
        let mut used = 0usize;
        let t1 = allocate_mirror_texture(&mut textures, &mut used, &mut gl, [0, 0, 800, 600]);
        let t2 = allocate_mirror_texture(&mut textures, &mut used, &mut gl, [0, 0, 800, 600]);
        assert_ne!(t1, t2);
        assert!(gl.has(&MirrorGlCommand::LoadTextureInternal("*screen0".into(), 800, 600)));
        assert!(gl.has(&MirrorGlCommand::SetTextureType(t1, TextureKind::ScreenCopy)));
        assert!(gl.has(&MirrorGlCommand::BindTexture(0, t1)));
        assert!(gl.has(&MirrorGlCommand::CopyTexImage2d(0, 0, 800, 600)));
        // повторное имя в load_texture_internal — тот же id, без второй записи
        let mut g2 = RecordingMirrorRenderer::default();
        let a = g2.load_texture_internal("*screen0", 64, 64);
        let b = g2.load_texture_internal("*screen0", 64, 64);
        assert_eq!(a, b);

        let mut g3 = RecordingMirrorRenderer::default();
        g3.render_scene(&RefInstance::default());
        assert_eq!(g3.renders(), 1);
    }

    #[test]
    fn real_gl_subset_mapping_and_construct() {
        // без контекста GL-вызовы не делаем: только маппинг + конструктор (линковка libGL)
        assert_eq!(tex_gen_coord_enum(TexGenCoord::S), GL_S);
        assert_eq!(tex_gen_coord_enum(TexGenCoord::Q), GL_Q);
        assert_eq!(tex_gen_cap(TexGenCoord::T), GL_TEXTURE_GEN_T);
        assert_eq!(GL_OBJECT_LINEAR, 0x2400);
        assert_eq!(GL_OBJECT_PLANE, 0x2501);
        let g = RealMirrorGl::new();
        assert_eq!(g.active_unit(), 0);
        assert_eq!(g.texture_by_name("*screen0"), None);
        assert_eq!(g.texture_kind(7), None);
    }
}
