//! Порт `xash3d/engine/common/matrixlib.c` (Unholy Uncle Mike, GPLv3)
//! в standalone Rust (зависимость только `xtypes` — dedup wave1C), no `unsafe`.
//!
//! Объявлений в `matrixlib.h` нет: прототипы лежат в
//! `engine/common/mathlib.h:175-217`, типы — `typedef vec_t matrix3x4[3][4]`
//! / `matrix4x4[4][4]` (`common/xash3d_types.h:13-14`, `vec_t = float`).
//!
//! # Раскладка памяти (зеркально C)
//!
//! * [`Matrix3x4`] = `[[f32; 4]; 3]` — те же 12 `f32` подряд, row-major:
//!   элемент `[r][c]` лежит по flat-индексу `r*4 + c`.
//!   Столбец 3 (`[0][3],[1][3],[2][3]`) — origin/translate.
//!   Плоский вид: [`Matrix3x4Flat`] = `[f32; 12]`,
//!   [`matrix3x4_to_flat`] / [`matrix3x4_from_flat`].
//! * [`Matrix4x4`] = `[[f32; 4]; 4]` — 16 `f32`, flat-индекс `r*4 + c`;
//!   строка 3 в affine-матрицах `[0,0,0,1]`, но [`matrix4x4_transpose`] и
//!   [`matrix4x4_invert_full`] работают с полной 4x4.
//!   Плоский вид: [`Matrix4x4Flat`] = `[f32; 16]`.
//!
//! Порядок строк C: строка 0 — pitch/forward, 1 — yaw/right, 2 — roll/up.
//! Углы entity — `vec3_t` = `[pitch, yaw, roll]` ([`PITCH`]/[`YAW`]/[`ROLL`]),
//! в нашем [`Vec3`] это `x/y/z` соответственно. Кватернион `vec4_t` —
//! `[x, y, z, w]`.
//!
//! Основные функции возвращают значение; для каждой C-функции с
//! out-параметром есть суффикс `_out` с сигнатурой в стиле C
//! (`&mut` out первым параметром), см. SUMMARY.md.

/// Индекс pitch в `vec3_t` углов (C `PITCH`).
pub const PITCH: usize = 0;
/// Индекс yaw в `vec3_t` углов (C `YAW`).
pub const YAW: usize = 1;
/// Индекс roll в `vec3_t` углов (C `ROLL`).
pub const ROLL: usize = 2;

/// `M_PI` из mathlib.h как `f32`: `(float)3.14159265358979323846`.
pub const M_PI_F: f32 = 3.14159265358979323846_f32;
/// `M_PI2` из mathlib.h: `(float)6.28318530717958647692`.
pub const M_PI2_F: f32 = 6.28318530717958647692_f32;

/// Локальный vec3 (C `vec3_t = float[3]`): вектор или углы pitch/yaw/roll —
/// canonical `xtypes::Vec3` (`{x,y,z}`, `new`/`ZERO`/`from_array`/`to_array`,
/// `From<[f32; 3]>`/`From<Vec3> for [f32; 3]`, `Index`/`IndexMut`).
pub use xtypes::{Vec3};

/// C `vec4_t` (кватернион `[x,y,z,w]`).
pub type Vec4 = [f32; 4];
/// C `matrix3x4 = vec_t[3][4]`, flat — `[f32; 12]` row-major.
pub type Matrix3x4 = [[f32; 4]; 3];
/// C `matrix4x4 = vec_t[4][4]`, flat — `[f32; 16]` row-major.
pub type Matrix4x4 = [[f32; 4]; 4];
/// Плоская раскладка [`Matrix3x4`]: `flat[r*4+c] == m[r][c]`.
pub type Matrix3x4Flat = [f32; 12];
/// Плоская раскладка [`Matrix4x4`]: `flat[r*4+c] == m[r][c]`.
pub type Matrix4x4Flat = [f32; 16];

/// C `matrix3x4_identity`.
pub const MATRIX3X4_IDENTITY: Matrix3x4 = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]];
/// C `matrix4x4_identity`.
pub const MATRIX4X4_IDENTITY: Matrix4x4 = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];
#[allow(non_upper_case_globals)]
/// Алиас в C-стиле имени константы.
pub const matrix3x4_identity: Matrix3x4 = MATRIX3X4_IDENTITY;
#[allow(non_upper_case_globals)]
/// Алиас в C-стиле имени константы.
pub const matrix4x4_identity: Matrix4x4 = MATRIX4X4_IDENTITY;

/// `flat[r*4+c] = m[r][c]` для 3x4.
pub fn matrix3x4_to_flat(m: &Matrix3x4) -> Matrix3x4Flat {
    [m[0][0], m[0][1], m[0][2], m[0][3], m[1][0], m[1][1], m[1][2], m[1][3], m[2][0], m[2][1], m[2][2], m[2][3]]
}
/// Обратно к [`Matrix3x4`].
pub fn matrix3x4_from_flat(f: &Matrix3x4Flat) -> Matrix3x4 {
    [[f[0], f[1], f[2], f[3]], [f[4], f[5], f[6], f[7]], [f[8], f[9], f[10], f[11]]]
}
/// `flat[r*4+c] = m[r][c]` для 4x4.
pub fn matrix4x4_to_flat(m: &Matrix4x4) -> Matrix4x4Flat {
    [
        m[0][0], m[0][1], m[0][2], m[0][3],
        m[1][0], m[1][1], m[1][2], m[1][3],
        m[2][0], m[2][1], m[2][2], m[2][3],
        m[3][0], m[3][1], m[3][2], m[3][3],
    ]
}
/// Обратно к [`Matrix4x4`].
pub fn matrix4x4_from_flat(f: &Matrix4x4Flat) -> Matrix4x4 {
    [
        [f[0], f[1], f[2], f[3]],
        [f[4], f[5], f[6], f[7]],
        [f[8], f[9], f[10], f[11]],
        [f[12], f[13], f[14], f[15]],
    ]
}

/// Макрос C `Matrix3x4_LoadIdentity`.
pub fn matrix3x4_load_identity(out: &mut Matrix3x4) {
    *out = MATRIX3X4_IDENTITY;
}
/// Макрос C `Matrix3x4_Copy` (`Q_memcpy`).
pub fn matrix3x4_copy(out: &mut Matrix3x4, src: &Matrix3x4) {
    *out = *src;
}
/// Макрос C `Matrix4x4_LoadIdentity`.
pub fn matrix4x4_load_identity(out: &mut Matrix4x4) {
    *out = MATRIX4X4_IDENTITY;
}
/// Макрос C `Matrix4x4_Copy` (`Q_memcpy`).
pub fn matrix4x4_copy(out: &mut Matrix4x4, src: &Matrix4x4) {
    *out = *src;
}

// SinCos из mathlib.c: не-векторная ветка — `sincosf`/`sinf`+`cosf`.
// Векторная ветка с `XASH_VECTORIZE_SINCOS` (`sincos_ps`, аппроксимация)
// заменена тем же точным `f32::sin_cos`; порядок аргументов и
// `angle = deg * (M_PI2 / 360.0f)` — как в C.
fn sin_cos_deg(deg: f32) -> (f32, f32) {
    let angle = deg * (M_PI2_F / 360.0f32);
    angle.sin_cos()
}

/// C `RAD2DEG(x) = (float)x * (float)(180.f / M_PI)`.
fn rad2deg(x: f32) -> f32 {
    x * (180.0f32 / M_PI_F)
}

// ========================================================================
// Matrix3x4
// ========================================================================

/// C `Matrix3x4_VectorTransform`: `out = R*v + origin` (по строкам C).
pub fn matrix3x4_vector_transform(m: &Matrix3x4, v: Vec3) -> Vec3 {
    Vec3::new(
        v.x * m[0][0] + v.y * m[0][1] + v.z * m[0][2] + m[0][3],
        v.x * m[1][0] + v.y * m[1][1] + v.z * m[1][2] + m[1][3],
        v.x * m[2][0] + v.y * m[2][1] + v.z * m[2][2] + m[2][3],
    )
}
pub fn matrix3x4_vector_transform_out(m: &Matrix3x4, v: Vec3, out: &mut Vec3) {
    *out = matrix3x4_vector_transform(m, v);
}

/// C `Matrix3x4_VectorITransform`: `out = R^T*(v - origin)`.
pub fn matrix3x4_vector_itransform(m: &Matrix3x4, v: Vec3) -> Vec3 {
    let dir = Vec3::new(v.x - m[0][3], v.y - m[1][3], v.z - m[2][3]);
    Vec3::new(
        dir.x * m[0][0] + dir.y * m[1][0] + dir.z * m[2][0],
        dir.x * m[0][1] + dir.y * m[1][1] + dir.z * m[2][1],
        dir.x * m[0][2] + dir.y * m[1][2] + dir.z * m[2][2],
    )
}
pub fn matrix3x4_vector_itransform_out(m: &Matrix3x4, v: Vec3, out: &mut Vec3) {
    *out = matrix3x4_vector_itransform(m, v);
}

/// C `Matrix3x4_VectorRotate`: `out = R*v` (без origin).
pub fn matrix3x4_vector_rotate(m: &Matrix3x4, v: Vec3) -> Vec3 {
    Vec3::new(
        v.x * m[0][0] + v.y * m[0][1] + v.z * m[0][2],
        v.x * m[1][0] + v.y * m[1][1] + v.z * m[1][2],
        v.x * m[2][0] + v.y * m[2][1] + v.z * m[2][2],
    )
}
pub fn matrix3x4_vector_rotate_out(m: &Matrix3x4, v: Vec3, out: &mut Vec3) {
    *out = matrix3x4_vector_rotate(m, v);
}

/// C `Matrix3x4_VectorIRotate`: `out = R^T*v`.
pub fn matrix3x4_vector_irotate(m: &Matrix3x4, v: Vec3) -> Vec3 {
    Vec3::new(
        v.x * m[0][0] + v.y * m[1][0] + v.z * m[2][0],
        v.x * m[0][1] + v.y * m[1][1] + v.z * m[2][1],
        v.x * m[0][2] + v.y * m[1][2] + v.z * m[2][2],
    )
}
pub fn matrix3x4_vector_irotate_out(m: &Matrix3x4, v: Vec3, out: &mut Vec3) {
    *out = matrix3x4_vector_irotate(m, v);
}

/// C `Matrix3x4_ConcatTransforms`: `out = in1 * in2`, т.е.
/// `transform(out,v) == transform(in1, transform(in2,v))`.
pub fn matrix3x4_concat_transforms(in1: &Matrix3x4, in2: &Matrix3x4) -> Matrix3x4 {
    let mut out = [[0.0f32; 4]; 3];
    out[0][0] = in1[0][0] * in2[0][0] + in1[0][1] * in2[1][0] + in1[0][2] * in2[2][0];
    out[0][1] = in1[0][0] * in2[0][1] + in1[0][1] * in2[1][1] + in1[0][2] * in2[2][1];
    out[0][2] = in1[0][0] * in2[0][2] + in1[0][1] * in2[1][2] + in1[0][2] * in2[2][2];
    out[0][3] = in1[0][0] * in2[0][3] + in1[0][1] * in2[1][3] + in1[0][2] * in2[2][3] + in1[0][3];
    out[1][0] = in1[1][0] * in2[0][0] + in1[1][1] * in2[1][0] + in1[1][2] * in2[2][0];
    out[1][1] = in1[1][0] * in2[0][1] + in1[1][1] * in2[1][1] + in1[1][2] * in2[2][1];
    out[1][2] = in1[1][0] * in2[0][2] + in1[1][1] * in2[1][2] + in1[1][2] * in2[2][2];
    out[1][3] = in1[1][0] * in2[0][3] + in1[1][1] * in2[1][3] + in1[1][2] * in2[2][3] + in1[1][3];
    out[2][0] = in1[2][0] * in2[0][0] + in1[2][1] * in2[1][0] + in1[2][2] * in2[2][0];
    out[2][1] = in1[2][0] * in2[0][1] + in1[2][1] * in2[1][1] + in1[2][2] * in2[2][1];
    out[2][2] = in1[2][0] * in2[0][2] + in1[2][1] * in2[1][2] + in1[2][2] * in2[2][2];
    out[2][3] = in1[2][0] * in2[0][3] + in1[2][1] * in2[1][3] + in1[2][2] * in2[2][3] + in1[2][3];
    out
}
pub fn matrix3x4_concat_transforms_out(out: &mut Matrix3x4, in1: &Matrix3x4, in2: &Matrix3x4) {
    *out = matrix3x4_concat_transforms(in1, in2);
}

/// C `Matrix3x4_SetOrigin`: пишет только столбец 3.
pub fn matrix3x4_set_origin(out: &mut Matrix3x4, x: f32, y: f32, z: f32) {
    out[0][3] = x;
    out[1][3] = y;
    out[2][3] = z;
}

/// C `Matrix3x4_OriginFromMatrix`: столбец 3 как [`Vec3`].
pub fn matrix3x4_origin_from_matrix(m: &Matrix3x4) -> Vec3 {
    Vec3::new(m[0][3], m[1][3], m[2][3])
}

/// C `Matrix3x4_FromOriginQuat`: кватернион `[x,y,z,w]` + origin.
/// Формулы и порядок присваиваний — как в C.
pub fn matrix3x4_from_origin_quat(quaternion: &Vec4, origin: Vec3) -> Matrix3x4 {
    let q = quaternion;
    let mut out = [[0.0f32; 4]; 3];
    out[0][0] = 1.0f32 - 2.0f32 * q[1] * q[1] - 2.0f32 * q[2] * q[2];
    out[1][0] = 2.0f32 * q[0] * q[1] + 2.0f32 * q[3] * q[2];
    out[2][0] = 2.0f32 * q[0] * q[2] - 2.0f32 * q[3] * q[1];
    out[0][1] = 2.0f32 * q[0] * q[1] - 2.0f32 * q[3] * q[2];
    out[1][1] = 1.0f32 - 2.0f32 * q[0] * q[0] - 2.0f32 * q[2] * q[2];
    out[2][1] = 2.0f32 * q[1] * q[2] + 2.0f32 * q[3] * q[0];
    out[0][2] = 2.0f32 * q[0] * q[2] + 2.0f32 * q[3] * q[1];
    out[1][2] = 2.0f32 * q[1] * q[2] - 2.0f32 * q[3] * q[0];
    out[2][2] = 1.0f32 - 2.0f32 * q[0] * q[0] - 2.0f32 * q[1] * q[1];
    out[0][3] = origin.x;
    out[1][3] = origin.y;
    out[2][3] = origin.z;
    out
}
pub fn matrix3x4_from_origin_quat_out(out: &mut Matrix3x4, quaternion: &Vec4, origin: Vec3) {
    *out = matrix3x4_from_origin_quat(quaternion, origin);
}

/// Общие строки 0..2 для `CreateFromEntity` (3x4 и 4x4 в C идентичны,
/// 4x4 только дописывает строку 3). Ветки и выражения — дословно C,
/// включая `0.0f32` без `* scale` там, где так в C.
fn create_from_entity_rows(angles: Vec3, origin: Vec3, scale: f32) -> [[f32; 4]; 3] {
    // angles.x/y/z == angles[PITCH/YAW/ROLL]
    let mut out = [[0.0f32; 4]; 3];
    if angles.z != 0.0 {
        let (sy, cy) = sin_cos_deg(angles.y);
        let (sp, cp) = sin_cos_deg(angles.x);
        let (sr, cr) = sin_cos_deg(angles.z);
        out[0][0] = (cp * cy) * scale;
        out[0][1] = (sr * sp * cy + cr * -sy) * scale;
        out[0][2] = (cr * sp * cy + -sr * -sy) * scale;
        out[0][3] = origin.x;
        out[1][0] = (cp * sy) * scale;
        out[1][1] = (sr * sp * sy + cr * cy) * scale;
        out[1][2] = (cr * sp * sy + -sr * cy) * scale;
        out[1][3] = origin.y;
        out[2][0] = (-sp) * scale;
        out[2][1] = (sr * cp) * scale;
        out[2][2] = (cr * cp) * scale;
        out[2][3] = origin.z;
    } else if angles.x != 0.0 {
        let (sy, cy) = sin_cos_deg(angles.y);
        let (sp, cp) = sin_cos_deg(angles.x);
        out[0][0] = (cp * cy) * scale;
        out[0][1] = (-sy) * scale;
        out[0][2] = (sp * cy) * scale;
        out[0][3] = origin.x;
        out[1][0] = (cp * sy) * scale;
        out[1][1] = (cy) * scale;
        out[1][2] = (sp * sy) * scale;
        out[1][3] = origin.y;
        out[2][0] = (-sp) * scale;
        out[2][1] = 0.0f32;
        out[2][2] = (cp) * scale;
        out[2][3] = origin.z;
    } else if angles.y != 0.0 {
        let (sy, cy) = sin_cos_deg(angles.y);
        out[0][0] = (cy) * scale;
        out[0][1] = (-sy) * scale;
        out[0][2] = 0.0f32;
        out[0][3] = origin.x;
        out[1][0] = (sy) * scale;
        out[1][1] = (cy) * scale;
        out[1][2] = 0.0f32;
        out[1][3] = origin.y;
        out[2][0] = 0.0f32;
        out[2][1] = 0.0f32;
        out[2][2] = scale;
        out[2][3] = origin.z;
    } else {
        out[0][0] = scale;
        out[0][1] = 0.0f32;
        out[0][2] = 0.0f32;
        out[0][3] = origin.x;
        out[1][0] = 0.0f32;
        out[1][1] = scale;
        out[1][2] = 0.0f32;
        out[1][3] = origin.y;
        out[2][0] = 0.0f32;
        out[2][1] = 0.0f32;
        out[2][2] = scale;
        out[2][3] = origin.z;
    }
    out
}

/// C `Matrix3x4_CreateFromEntity`(angles = `[pitch,yaw,roll]`).
pub fn matrix3x4_create_from_entity(angles: Vec3, origin: Vec3, scale: f32) -> Matrix3x4 {
    create_from_entity_rows(angles, origin, scale)
}
pub fn matrix3x4_create_from_entity_out(out: &mut Matrix3x4, angles: Vec3, origin: Vec3, scale: f32) {
    *out = create_from_entity_rows(angles, origin, scale);
}

/// C `Matrix3x4_TransformPositivePlane` -> `(out_normal, dist)`.
/// `dist = d*scale + out·origin`.
pub fn matrix3x4_transform_positive_plane(m: &Matrix3x4, normal: Vec3, d: f32) -> (Vec3, f32) {
    let scale = (m[0][0] * m[0][0] + m[0][1] * m[0][1] + m[0][2] * m[0][2]).sqrt();
    let iscale = 1.0f32 / scale;
    let out = Vec3::new(
        (normal.x * m[0][0] + normal.y * m[0][1] + normal.z * m[0][2]) * iscale,
        (normal.x * m[1][0] + normal.y * m[1][1] + normal.z * m[1][2]) * iscale,
        (normal.x * m[2][0] + normal.y * m[2][1] + normal.z * m[2][2]) * iscale,
    );
    let dist = d * scale + (out.x * m[0][3] + out.y * m[1][3] + out.z * m[2][3]);
    (out, dist)
}
pub fn matrix3x4_transform_positive_plane_out(m: &Matrix3x4, normal: Vec3, d: f32, out: &mut Vec3, dist: &mut f32) {
    let (o, dd) = matrix3x4_transform_positive_plane(m, normal, d);
    *out = o;
    *dist = dd;
}

/// C `Matrix3x4_Invert_Simple`: только uniform scale (берётся строка 0,
/// без sqrt — как в комментарии C), транспонирует поворот.
pub fn matrix3x4_invert_simple(m: &Matrix3x4) -> Matrix3x4 {
    let scale = 1.0f32 / (m[0][0] * m[0][0] + m[0][1] * m[0][1] + m[0][2] * m[0][2]);
    let mut out = [[0.0f32; 4]; 3];
    out[0][0] = m[0][0] * scale;
    out[0][1] = m[1][0] * scale;
    out[0][2] = m[2][0] * scale;
    out[1][0] = m[0][1] * scale;
    out[1][1] = m[1][1] * scale;
    out[1][2] = m[2][1] * scale;
    out[2][0] = m[0][2] * scale;
    out[2][1] = m[1][2] * scale;
    out[2][2] = m[2][2] * scale;
    out[0][3] = -(m[0][3] * out[0][0] + m[1][3] * out[0][1] + m[2][3] * out[0][2]);
    out[1][3] = -(m[0][3] * out[1][0] + m[1][3] * out[1][1] + m[2][3] * out[1][2]);
    out[2][3] = -(m[0][3] * out[2][0] + m[1][3] * out[2][1] + m[2][3] * out[2][2]);
    out
}
pub fn matrix3x4_invert_simple_out(out: &mut Matrix3x4, m: &Matrix3x4) {
    *out = matrix3x4_invert_simple(m);
}

// ========================================================================
// Matrix4x4
// ========================================================================

/// C `Matrix4x4_VectorTransform` (строка 3 не участвует, как в C).
pub fn matrix4x4_vector_transform(m: &Matrix4x4, v: Vec3) -> Vec3 {
    Vec3::new(
        v.x * m[0][0] + v.y * m[0][1] + v.z * m[0][2] + m[0][3],
        v.x * m[1][0] + v.y * m[1][1] + v.z * m[1][2] + m[1][3],
        v.x * m[2][0] + v.y * m[2][1] + v.z * m[2][2] + m[2][3],
    )
}
pub fn matrix4x4_vector_transform_out(m: &Matrix4x4, v: Vec3, out: &mut Vec3) {
    *out = matrix4x4_vector_transform(m, v);
}

/// C `Matrix4x4_VectorITransform`.
pub fn matrix4x4_vector_itransform(m: &Matrix4x4, v: Vec3) -> Vec3 {
    let dir = Vec3::new(v.x - m[0][3], v.y - m[1][3], v.z - m[2][3]);
    Vec3::new(
        dir.x * m[0][0] + dir.y * m[1][0] + dir.z * m[2][0],
        dir.x * m[0][1] + dir.y * m[1][1] + dir.z * m[2][1],
        dir.x * m[0][2] + dir.y * m[1][2] + dir.z * m[2][2],
    )
}
pub fn matrix4x4_vector_itransform_out(m: &Matrix4x4, v: Vec3, out: &mut Vec3) {
    *out = matrix4x4_vector_itransform(m, v);
}

/// C `Matrix4x4_VectorRotate`.
pub fn matrix4x4_vector_rotate(m: &Matrix4x4, v: Vec3) -> Vec3 {
    Vec3::new(
        v.x * m[0][0] + v.y * m[0][1] + v.z * m[0][2],
        v.x * m[1][0] + v.y * m[1][1] + v.z * m[1][2],
        v.x * m[2][0] + v.y * m[2][1] + v.z * m[2][2],
    )
}
pub fn matrix4x4_vector_rotate_out(m: &Matrix4x4, v: Vec3, out: &mut Vec3) {
    *out = matrix4x4_vector_rotate(m, v);
}

/// C `Matrix4x4_VectorIRotate`.
pub fn matrix4x4_vector_irotate(m: &Matrix4x4, v: Vec3) -> Vec3 {
    Vec3::new(
        v.x * m[0][0] + v.y * m[1][0] + v.z * m[2][0],
        v.x * m[0][1] + v.y * m[1][1] + v.z * m[2][1],
        v.x * m[0][2] + v.y * m[1][2] + v.z * m[2][2],
    )
}
pub fn matrix4x4_vector_irotate_out(m: &Matrix4x4, v: Vec3, out: &mut Vec3) {
    *out = matrix4x4_vector_irotate(m, v);
}

/// C `Matrix4x4_ConcatTransforms`: та же 3x4-часть; строку 3 результата
/// C не пишет (в возвращаемой версии она нулевая, `_out`-версия её сохраняет).
pub fn matrix4x4_concat_transforms(in1: &Matrix4x4, in2: &Matrix4x4) -> Matrix4x4 {
    let mut out = [[0.0f32; 4]; 4];
    out[0][0] = in1[0][0] * in2[0][0] + in1[0][1] * in2[1][0] + in1[0][2] * in2[2][0];
    out[0][1] = in1[0][0] * in2[0][1] + in1[0][1] * in2[1][1] + in1[0][2] * in2[2][1];
    out[0][2] = in1[0][0] * in2[0][2] + in1[0][1] * in2[1][2] + in1[0][2] * in2[2][2];
    out[0][3] = in1[0][0] * in2[0][3] + in1[0][1] * in2[1][3] + in1[0][2] * in2[2][3] + in1[0][3];
    out[1][0] = in1[1][0] * in2[0][0] + in1[1][1] * in2[1][0] + in1[1][2] * in2[2][0];
    out[1][1] = in1[1][0] * in2[0][1] + in1[1][1] * in2[1][1] + in1[1][2] * in2[2][1];
    out[1][2] = in1[1][0] * in2[0][2] + in1[1][1] * in2[1][2] + in1[1][2] * in2[2][2];
    out[1][3] = in1[1][0] * in2[0][3] + in1[1][1] * in2[1][3] + in1[1][2] * in2[2][3] + in1[1][3];
    out[2][0] = in1[2][0] * in2[0][0] + in1[2][1] * in2[1][0] + in1[2][2] * in2[2][0];
    out[2][1] = in1[2][0] * in2[0][1] + in1[2][1] * in2[1][1] + in1[2][2] * in2[2][1];
    out[2][2] = in1[2][0] * in2[0][2] + in1[2][1] * in2[1][2] + in1[2][2] * in2[2][2];
    out[2][3] = in1[2][0] * in2[0][3] + in1[2][1] * in2[1][3] + in1[2][2] * in2[2][3] + in1[2][3];
    out
}
pub fn matrix4x4_concat_transforms_out(out: &mut Matrix4x4, in1: &Matrix4x4, in2: &Matrix4x4) {
    let r = matrix4x4_concat_transforms(in1, in2);
    out[0] = r[0];
    out[1] = r[1];
    out[2] = r[2];
    // Строка 3 в C не пишется — сохраняем прежнюю.
}

/// C `Matrix4x4_SetOrigin`.
pub fn matrix4x4_set_origin(out: &mut Matrix4x4, x: f32, y: f32, z: f32) {
    out[0][3] = x;
    out[1][3] = y;
    out[2][3] = z;
}

/// C `Matrix4x4_OriginFromMatrix`.
pub fn matrix4x4_origin_from_matrix(m: &Matrix4x4) -> Vec3 {
    Vec3::new(m[0][3], m[1][3], m[2][3])
}

/// C `Matrix4x4_FromOriginQuat` (строка 3 = `[0,0,0,1]`).
pub fn matrix4x4_from_origin_quat(quaternion: &Vec4, origin: Vec3) -> Matrix4x4 {
    let q = quaternion;
    let mut out = [[0.0f32; 4]; 4];
    out[0][0] = 1.0f32 - 2.0f32 * q[1] * q[1] - 2.0f32 * q[2] * q[2];
    out[1][0] = 2.0f32 * q[0] * q[1] + 2.0f32 * q[3] * q[2];
    out[2][0] = 2.0f32 * q[0] * q[2] - 2.0f32 * q[3] * q[1];
    out[0][3] = origin.x;
    out[0][1] = 2.0f32 * q[0] * q[1] - 2.0f32 * q[3] * q[2];
    out[1][1] = 1.0f32 - 2.0f32 * q[0] * q[0] - 2.0f32 * q[2] * q[2];
    out[2][1] = 2.0f32 * q[1] * q[2] + 2.0f32 * q[3] * q[0];
    out[1][3] = origin.y;
    out[0][2] = 2.0f32 * q[0] * q[2] + 2.0f32 * q[3] * q[1];
    out[1][2] = 2.0f32 * q[1] * q[2] - 2.0f32 * q[3] * q[0];
    out[2][2] = 1.0f32 - 2.0f32 * q[0] * q[0] - 2.0f32 * q[1] * q[1];
    out[2][3] = origin.z;
    out[3][0] = 0.0f32;
    out[3][1] = 0.0f32;
    out[3][2] = 0.0f32;
    out[3][3] = 1.0f32;
    out
}
pub fn matrix4x4_from_origin_quat_out(out: &mut Matrix4x4, quaternion: &Vec4, origin: Vec3) {
    *out = matrix4x4_from_origin_quat(quaternion, origin);
}

/// C `Matrix4x4_CreateFromEntity` (строки 0..2 — как 3x4, строка 3 `[0,0,0,1]`).
pub fn matrix4x4_create_from_entity(angles: Vec3, origin: Vec3, scale: f32) -> Matrix4x4 {
    let rows = create_from_entity_rows(angles, origin, scale);
    [rows[0], rows[1], rows[2], [0.0f32, 0.0f32, 0.0f32, 1.0f32]]
}
pub fn matrix4x4_create_from_entity_out(out: &mut Matrix4x4, angles: Vec3, origin: Vec3, scale: f32) {
    *out = matrix4x4_create_from_entity(angles, origin, scale);
}

/// C `Matrix4x4_ConvertToEntity` -> `(angles[pitch,yaw,roll], origin)`.
/// Ветка gimbal lock (`xyDist <= 0.001`) — как в C.
pub fn matrix4x4_convert_to_entity(m: &Matrix4x4) -> (Vec3, Vec3) {
    let xy_dist = (m[0][0] * m[0][0] + m[1][0] * m[1][0]).sqrt();
    let angles = if xy_dist > 0.001f32 {
        Vec3::new(
            rad2deg((-m[2][0]).atan2(xy_dist)),
            rad2deg(m[1][0].atan2(m[0][0])),
            rad2deg(m[2][1].atan2(m[2][2])),
        )
    } else {
        Vec3::new(
            rad2deg((-m[2][0]).atan2(xy_dist)),
            rad2deg((-m[0][1]).atan2(m[1][1])),
            0.0f32,
        )
    };
    let origin = Vec3::new(m[0][3], m[1][3], m[2][3]);
    (angles, origin)
}
pub fn matrix4x4_convert_to_entity_out(m: &Matrix4x4, angles: &mut Vec3, origin: &mut Vec3) {
    let (a, o) = matrix4x4_convert_to_entity(m);
    *angles = a;
    *origin = o;
}

/// C `Matrix4x4_TransformPositivePlane` -> `(out, dist)`, `dist = d*scale + out·origin`.
pub fn matrix4x4_transform_positive_plane(m: &Matrix4x4, normal: Vec3, d: f32) -> (Vec3, f32) {
    let scale = (m[0][0] * m[0][0] + m[0][1] * m[0][1] + m[0][2] * m[0][2]).sqrt();
    let iscale = 1.0f32 / scale;
    let out = Vec3::new(
        (normal.x * m[0][0] + normal.y * m[0][1] + normal.z * m[0][2]) * iscale,
        (normal.x * m[1][0] + normal.y * m[1][1] + normal.z * m[1][2]) * iscale,
        (normal.x * m[2][0] + normal.y * m[2][1] + normal.z * m[2][2]) * iscale,
    );
    let dist = d * scale + (out.x * m[0][3] + out.y * m[1][3] + out.z * m[2][3]);
    (out, dist)
}
pub fn matrix4x4_transform_positive_plane_out(m: &Matrix4x4, normal: Vec3, d: f32, out: &mut Vec3, dist: &mut f32) {
    let (o, dd) = matrix4x4_transform_positive_plane(m, normal, d);
    *out = o;
    *dist = dd;
}

/// C `Matrix4x4_TransformStandardPlane`: как Positive, но
/// `dist = d*scale - out·origin`.
pub fn matrix4x4_transform_standard_plane(m: &Matrix4x4, normal: Vec3, d: f32) -> (Vec3, f32) {
    let scale = (m[0][0] * m[0][0] + m[0][1] * m[0][1] + m[0][2] * m[0][2]).sqrt();
    let iscale = 1.0f32 / scale;
    let out = Vec3::new(
        (normal.x * m[0][0] + normal.y * m[0][1] + normal.z * m[0][2]) * iscale,
        (normal.x * m[1][0] + normal.y * m[1][1] + normal.z * m[1][2]) * iscale,
        (normal.x * m[2][0] + normal.y * m[2][1] + normal.z * m[2][2]) * iscale,
    );
    let dist = d * scale - (out.x * m[0][3] + out.y * m[1][3] + out.z * m[2][3]);
    (out, dist)
}
pub fn matrix4x4_transform_standard_plane_out(m: &Matrix4x4, normal: Vec3, d: f32, out: &mut Vec3, dist: &mut f32) {
    let (o, dd) = matrix4x4_transform_standard_plane(m, normal, d);
    *out = o;
    *dist = dd;
}

/// C `Matrix4x4_Invert_Simple` (uniform scale, строка 3 = `[0,0,0,1]`).
pub fn matrix4x4_invert_simple(m: &Matrix4x4) -> Matrix4x4 {
    let scale = 1.0f32 / (m[0][0] * m[0][0] + m[0][1] * m[0][1] + m[0][2] * m[0][2]);
    let mut out = [[0.0f32; 4]; 4];
    out[0][0] = m[0][0] * scale;
    out[0][1] = m[1][0] * scale;
    out[0][2] = m[2][0] * scale;
    out[1][0] = m[0][1] * scale;
    out[1][1] = m[1][1] * scale;
    out[1][2] = m[2][1] * scale;
    out[2][0] = m[0][2] * scale;
    out[2][1] = m[1][2] * scale;
    out[2][2] = m[2][2] * scale;
    out[0][3] = -(m[0][3] * out[0][0] + m[1][3] * out[0][1] + m[2][3] * out[0][2]);
    out[1][3] = -(m[0][3] * out[1][0] + m[1][3] * out[1][1] + m[2][3] * out[1][2]);
    out[2][3] = -(m[0][3] * out[2][0] + m[1][3] * out[2][1] + m[2][3] * out[2][2]);
    out[3][0] = 0.0f32;
    out[3][1] = 0.0f32;
    out[3][2] = 0.0f32;
    out[3][3] = 1.0f32;
    out
}
pub fn matrix4x4_invert_simple_out(out: &mut Matrix4x4, m: &Matrix4x4) {
    *out = matrix4x4_invert_simple(m);
}

/// C `Matrix4x4_Transpose` (полная 4x4).
pub fn matrix4x4_transpose(m: &Matrix4x4) -> Matrix4x4 {
    let mut out = [[0.0f32; 4]; 4];
    out[0][0] = m[0][0];
    out[0][1] = m[1][0];
    out[0][2] = m[2][0];
    out[0][3] = m[3][0];
    out[1][0] = m[0][1];
    out[1][1] = m[1][1];
    out[1][2] = m[2][1];
    out[1][3] = m[3][1];
    out[2][0] = m[0][2];
    out[2][1] = m[1][2];
    out[2][2] = m[2][2];
    out[2][3] = m[3][2];
    out[3][0] = m[0][3];
    out[3][1] = m[1][3];
    out[3][2] = m[2][3];
    out[3][3] = m[3][3];
    out
}
pub fn matrix4x4_transpose_out(out: &mut Matrix4x4, m: &Matrix4x4) {
    *out = matrix4x4_transpose(m);
}

/// C `Matrix4x4_Invert_Full` -> `Some(inv)` / `None` (C: `true`/`false`).
/// Гауссово исключение с частичным пивотом ровно в том порядке сравнений,
/// что в C (не полная сортировка строк).
pub fn matrix4x4_invert_full(m: &Matrix4x4) -> Option<Matrix4x4> {
    let mut out = [[0.0f32; 4]; 4];
    if matrix4x4_invert_full_out(&mut out, m) {
        Some(out)
    } else {
        None
    }
}

/// C-стиль: `false` — out не трогается (в C содержимое не определено).
pub fn matrix4x4_invert_full_out(out: &mut Matrix4x4, in1: &Matrix4x4) -> bool {
    // rtemp[4][8]: слева исходная матрица, справа единичная.
    // C держит строки указателями и меняет их местами — swap строк здесь эквивалентен.
    let mut r: [[f32; 8]; 4] = [
        [in1[0][0], in1[0][1], in1[0][2], in1[0][3], 1.0f32, 0.0f32, 0.0f32, 0.0f32],
        [in1[1][0], in1[1][1], in1[1][2], in1[1][3], 0.0f32, 1.0f32, 0.0f32, 0.0f32],
        [in1[2][0], in1[2][1], in1[2][2], in1[2][3], 0.0f32, 0.0f32, 1.0f32, 0.0f32],
        [in1[3][0], in1[3][1], in1[3][2], in1[3][3], 0.0f32, 0.0f32, 0.0f32, 1.0f32],
    ];
    let mut m = [0.0f32; 4];

    if r[3][0].abs() > r[2][0].abs() {
        r.swap(3, 2);
    }
    if r[2][0].abs() > r[1][0].abs() {
        r.swap(2, 1);
    }
    if r[1][0].abs() > r[0][0].abs() {
        r.swap(1, 0);
    }

    if r[0][0] != 0.0 {
        m[1] = r[1][0] / r[0][0];
        m[2] = r[2][0] / r[0][0];
        m[3] = r[3][0] / r[0][0];

        let s = r[0][1];
        r[1][1] -= m[1] * s;
        r[2][1] -= m[2] * s;
        r[3][1] -= m[3] * s;

        let s = r[0][2];
        r[1][2] -= m[1] * s;
        r[2][2] -= m[2] * s;
        r[3][2] -= m[3] * s;

        let s = r[0][3];
        r[1][3] -= m[1] * s;
        r[2][3] -= m[2] * s;
        r[3][3] -= m[3] * s;

        for j in 4..8 {
            let s = r[0][j];
            if s != 0.0 {
                r[1][j] -= m[1] * s;
                r[2][j] -= m[2] * s;
                r[3][j] -= m[3] * s;
            }
        }

        if r[3][1].abs() > r[2][1].abs() {
            r.swap(3, 2);
        }
        if r[2][1].abs() > r[1][1].abs() {
            r.swap(2, 1);
        }

        if r[1][1] != 0.0 {
            m[2] = r[2][1] / r[1][1];
            m[3] = r[3][1] / r[1][1];
            r[2][2] -= m[2] * r[1][2];
            r[3][2] -= m[3] * r[1][2];
            r[2][3] -= m[2] * r[1][3];
            r[3][3] -= m[3] * r[1][3];

            for j in 4..8 {
                let s = r[1][j];
                if s != 0.0 {
                    r[2][j] -= m[2] * s;
                    r[3][j] -= m[3] * s;
                }
            }

            if r[3][2].abs() > r[2][2].abs() {
                r.swap(3, 2);
            }

            if r[2][2] != 0.0 {
                m[3] = r[3][2] / r[2][2];
                r[3][3] -= m[3] * r[2][3];
                r[3][4] -= m[3] * r[2][4];
                r[3][5] -= m[3] * r[2][5];
                r[3][6] -= m[3] * r[2][6];
                r[3][7] -= m[3] * r[2][7];

                if r[3][3] != 0.0 {
                    let s = 1.0f32 / r[3][3];
                    r[3][4] *= s;
                    r[3][5] *= s;
                    r[3][6] *= s;
                    r[3][7] *= s;

                    m[2] = r[2][3];
                    let s = 1.0f32 / r[2][2];
                    r[2][4] = s * (r[2][4] - r[3][4] * m[2]);
                    r[2][5] = s * (r[2][5] - r[3][5] * m[2]);
                    r[2][6] = s * (r[2][6] - r[3][6] * m[2]);
                    r[2][7] = s * (r[2][7] - r[3][7] * m[2]);

                    m[1] = r[1][3];
                    r[1][4] -= r[3][4] * m[1];
                    r[1][5] -= r[3][5] * m[1];
                    r[1][6] -= r[3][6] * m[1];
                    r[1][7] -= r[3][7] * m[1];

                    m[0] = r[0][3];
                    r[0][4] -= r[3][4] * m[0];
                    r[0][5] -= r[3][5] * m[0];
                    r[0][6] -= r[3][6] * m[0];
                    r[0][7] -= r[3][7] * m[0];

                    m[1] = r[1][2];
                    let s = 1.0f32 / r[1][1];
                    r[1][4] = s * (r[1][4] - r[2][4] * m[1]);
                    r[1][5] = s * (r[1][5] - r[2][5] * m[1]);
                    r[1][6] = s * (r[1][6] - r[2][6] * m[1]);
                    r[1][7] = s * (r[1][7] - r[2][7] * m[1]);

                    m[0] = r[0][2];
                    r[0][4] -= r[2][4] * m[0];
                    r[0][5] -= r[2][5] * m[0];
                    r[0][6] -= r[2][6] * m[0];
                    r[0][7] -= r[2][7] * m[0];

                    m[0] = r[0][1];
                    let s = 1.0f32 / r[0][0];
                    r[0][4] = s * (r[0][4] - r[1][4] * m[0]);
                    r[0][5] = s * (r[0][5] - r[1][5] * m[0]);
                    r[0][6] = s * (r[0][6] - r[1][6] * m[0]);
                    r[0][7] = s * (r[0][7] - r[1][7] * m[0]);

                    out[0][0] = r[0][4];
                    out[0][1] = r[0][5];
                    out[0][2] = r[0][6];
                    out[0][3] = r[0][7];
                    out[1][0] = r[1][4];
                    out[1][1] = r[1][5];
                    out[1][2] = r[1][6];
                    out[1][3] = r[1][7];
                    out[2][0] = r[2][4];
                    out[2][1] = r[2][5];
                    out[2][2] = r[2][6];
                    out[2][3] = r[2][7];
                    out[3][0] = r[3][4];
                    out[3][1] = r[3][5];
                    out[3][2] = r[3][6];
                    out[3][3] = r[3][7];
                    return true;
                }
            }
        }
    }
    false
}
