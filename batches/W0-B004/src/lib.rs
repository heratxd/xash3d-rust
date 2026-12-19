//! Port of `xash3d/common/mathlib.h` (95 lines) — public SDK mathlib.
//!
//! The header only *declares* most functions; implementations are taken
//! from the canonical sources in / adjacent to this tree, in order:
//! - `xash3d/engine/common/mathlib.c` (verbatim where present):
//!   `anglemod`, `AngleVectors`, `VectorAngles`, `InterpolateAngles`,
//!   `vec3_origin`.
//! - `xash3d/engine/common/world.c`: `BoxOnPlaneSide` (signbits table).
//! - GoldSrc SDK `pm_shared/pm_math.c` (FWGS cs16-client copy) and
//!   ReHLDS `engine/mathlib.cpp` / `HLTV/common/mathlib.cpp`:
//!   `AngleVectorsTranspose`, `AngleMatrix`, `NormalizeAngles`,
//!   `VectorMatrix`, `AngleBetweenVectors`, globals `nanmask`.
//! - Valve SDK `utils/common/mathlib.c`: `AngleIMatrix`,
//!   `R_ConcatTransforms`, `VectorTransform`.
//! - `InvertMatrix` has no surviving implementation anywhere
//!   (ReHLDS keeps it a `NOBODY` stub): reconstructed as a standard
//!   4x4 inverse — see SUMMARY.md NEEDS.
//!
//! Rust API shape (same convention as the main crate skeleton
//! `xash3d-rs/src/mathlib.rs`):
//! - Primary snake_case functions are *pure* (out-params become return
//!   values; `Option<&mut Vec3>` only where C allowed NULL outputs).
//! - Exact C names are additionally provided as wrappers with the
//!   original `&mut` out-parameter signatures and identical semantics
//!   (`#[allow(non_snake_case)]`, doc comment carries the C name).
//! - Angle vectors are `Vec3 { x: pitch, y: yaw, z: roll }`
//!   (indices 0/1/2 = PITCH/YAW/ROLL), matching engine `AngleVectors`.
//!
//! Matrix layout: `[[f32; 4]; 3]` row-major 3x4 (`matrix[row][col]`),
//! exactly as C `float[3][4]`. `AngleMatrix` stores basis vectors as
//! *columns*, `AngleIMatrix` as *rows* (they are transposes).

#![allow(non_camel_case_types)]

// DEDUP wave1: canonical basic types from `xtypes` (identical shape:
// `vec_t=f32`, `vec2_t=[f32;2]`, `vec4_t=[f32;4]`, `Vec3{x,y,z:f32}`
// repr(C), `vec3_t = Vec3`). Canonical Vec3 has no `new`/`ZERO`/
// `From`/`Index` (orphan rule bars adding them downstream), so internal
// references use struct literals / `.x/.y/.z` below.
pub use xtypes::{vec_t, vec2_t, Vec3, vec3_t, vec4_t};

/// C: `#define M_PI 3.14159265358979323846` (double literal, exact).
pub const M_PI: f64 = 3.14159265358979323846;

/// C: `extern vec3_t vec3_origin;` = `{ 0, 0, 0 }`
pub const VEC3_ORIGIN: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 0.0 };

/// C: `vec3_origin` (name-preserving alias of [`VEC3_ORIGIN`]).
#[allow(non_upper_case_globals)]
pub const vec3_origin: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 0.0 };

/// C: `extern int nanmask;` — value `255 << 23` (pm_math.c:
/// `int nanmask = 255<<23;`), i.e. all exponent bits. Note this makes
/// `IS_NAN` also true for infinities (exact C semantics, preserved).
pub const NANMASK: i32 = 255 << 23;

/// C: `nanmask` (name-preserving alias of [`NANMASK`]).
#[allow(non_upper_case_globals)]
pub const nanmask: i32 = NANMASK;

/// Engine angle indices (from `engine/common/mathlib.h`, used to read
/// an angles `Vec3`): index 0 = pitch.
pub const PITCH: usize = 0;
/// Engine angle index: 1 = yaw.
pub const YAW: usize = 1;
/// Engine angle index: 2 = roll.
pub const ROLL: usize = 2;

/// C: `struct mplane_s` — forward-declared in mathlib.h; full layout
/// from `xash3d/common/com_model.h` (`mplane_t`), which is what
/// `BoxOnPlaneSide` operates on in `engine/common/world.c`.
/// Integrator: dedup with the owning com_model port.
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct mplane_s {
    pub normal: Vec3,
    pub dist: f32,
    /// C field `type` (0,1,2 axial; >=3 general). Named `r#type`.
    pub r#type: u8,
    pub signbits: u8,
    pub pad: [u8; 2],
}

/// C: `mplane_t` (com_model.h spelling)
pub type mplane_t = mplane_s;

// ---------------------------------------------------------------------
// Macros from the header, as real functions (pure snake_case primaries,
// plus exact-C-name `&mut` wrappers).
// ---------------------------------------------------------------------

/// C: `#define IS_NAN(x) (((*(int *)&x)&nanmask)==nanmask)`
/// True when all exponent bits are set — includes NaN *and* infinities,
/// exactly as in C. Const-expressible.
pub const fn is_nan(x: f32) -> bool {
    (x.to_bits() as i32 & NANMASK) == NANMASK
}

/// C: `#define IS_NAN(x) (((*(int *)&x)&nanmask)==nanmask)`
#[allow(non_snake_case)]
pub const fn IS_NAN(x: f32) -> bool {
    is_nan(x)
}

/// C: `#define DotProduct(x,y) ((x)[0]*(y)[0]+(x)[1]*(y)[1]+(x)[2]*(y)[2])`
pub const fn dot_product(a: Vec3, b: Vec3) -> f32 {
    a.x * b.x + a.y * b.y + a.z * b.z
}

/// C: `DotProduct` macro (see [`dot_product`]).
#[allow(non_snake_case)]
pub const fn DotProduct(a: Vec3, b: Vec3) -> f32 {
    dot_product(a, b)
}

/// C: `vec_t _DotProduct(vec3_t v1, vec3_t v2);` — same arithmetic.
#[allow(non_snake_case)]
pub const fn _DotProduct(a: Vec3, b: Vec3) -> f32 {
    dot_product(a, b)
}

/// C: `#define VectorAdd(a,b,c) {(c)[0]=(a)[0]+(b)[0]; ...}`
pub const fn vector_add(a: Vec3, b: Vec3) -> Vec3 {
    Vec3 {
        x: a.x + b.x,
        y: a.y + b.y,
        z: a.z + b.z,
    }
}

/// C: `VectorAdd(a,b,c)` macro, out-param form.
#[allow(non_snake_case)]
pub fn VectorAdd(a: Vec3, b: Vec3, c: &mut Vec3) {
    *c = vector_add(a, b);
}

/// C: `void _VectorAdd(vec3_t, vec3_t, vec3_t);`
#[allow(non_snake_case)]
pub fn _VectorAdd(a: Vec3, b: Vec3, out: &mut Vec3) {
    *out = vector_add(a, b);
}

/// C: `#define VectorSubtract(a,b,c) {(c)[0]=(a)[0]-(b)[0]; ...}`
pub const fn vector_subtract(a: Vec3, b: Vec3) -> Vec3 {
    Vec3 {
        x: a.x - b.x,
        y: a.y - b.y,
        z: a.z - b.z,
    }
}

/// C: `VectorSubtract(a,b,c)` macro, out-param form.
#[allow(non_snake_case)]
pub fn VectorSubtract(a: Vec3, b: Vec3, c: &mut Vec3) {
    *c = vector_subtract(a, b);
}

/// C: `void _VectorSubtract(vec3_t, vec3_t, vec3_t);`
#[allow(non_snake_case)]
pub fn _VectorSubtract(a: Vec3, b: Vec3, out: &mut Vec3) {
    *out = vector_subtract(a, b);
}

/// C: `#define VectorCopy(a,b) {(b)[0]=(a)[0]; ...}` — pure form
/// (returns the copy; identical value).
pub const fn vector_copy(a: Vec3) -> Vec3 {
    a
}

/// C: `VectorCopy(a,b)` macro, out-param form.
#[allow(non_snake_case)]
pub fn VectorCopy(a: Vec3, b: &mut Vec3) {
    *b = a;
}

/// C: `void _VectorCopy(vec3_t in, vec3_t out);`
#[allow(non_snake_case)]
pub fn _VectorCopy(a: Vec3, out: &mut Vec3) {
    *out = a;
}

/// C: `#define VectorClear(a) {(a)[0]=0.0;(a)[1]=0.0;(a)[2]=0.0;}`
pub fn vector_clear(a: &mut Vec3) {
    *a = Vec3 { x: 0.0, y: 0.0, z: 0.0 };
}

/// C: `VectorClear(a)` macro.
#[allow(non_snake_case)]
pub fn VectorClear(a: &mut Vec3) {
    vector_clear(a);
}

/// C: `void VectorMA(const vec3_t veca, float scale, const vec3_t vecb, vec3_t vecc);`
/// `vecc = veca + scale * vecb`.
pub const fn vector_ma(a: Vec3, scale: f32, b: Vec3) -> Vec3 {
    Vec3 {
        x: a.x + scale * b.x,
        y: a.y + scale * b.y,
        z: a.z + scale * b.z,
    }
}

/// C: `VectorMA(veca, scale, vecb, vecc)`
#[allow(non_snake_case)]
pub fn VectorMA(a: Vec3, scale: f32, b: Vec3, c: &mut Vec3) {
    *c = vector_ma(a, scale, b);
}

/// C: `int VectorCompare(const vec3_t v1, const vec3_t v2);`
/// Exact per-component equality (pm_math / engine macro semantics;
/// the SDK *tools* variant uses an epsilon — see SUMMARY NEEDS).
pub const fn vector_compare(a: Vec3, b: Vec3) -> bool {
    a.x == b.x && a.y == b.y && a.z == b.z
}

/// C: `VectorCompare(v1, v2)` — returns C `int` 1/0.
#[allow(non_snake_case)]
pub fn VectorCompare(a: Vec3, b: Vec3) -> i32 {
    vector_compare(a, b) as i32
}

/// C: `float Length(const vec3_t v);` — `sqrt(v.v)`.
pub fn length(v: Vec3) -> f32 {
    dot_product(v, v).sqrt()
}

/// C: `Length(v)` (also engine macro `VectorLength`).
#[allow(non_snake_case)]
pub fn Length(v: Vec3) -> f32 {
    length(v)
}

/// C: engine macro `VectorLength(a)` (`sqrt(DotProduct(a,a))`); alias
/// kept for skeleton compatibility (`xash3d-rs/src/mathlib.rs` name).
pub fn vector_length(v: Vec3) -> f32 {
    length(v)
}

/// C: `void CrossProduct(const vec3_t v1, const vec3_t v2, vec3_t cross);`
pub const fn cross_product(a: Vec3, b: Vec3) -> Vec3 {
    Vec3 {
        x: a.y * b.z - a.z * b.y,
        y: a.z * b.x - a.x * b.z,
        z: a.x * b.y - a.y * b.x,
    }
}

/// C: `CrossProduct(v1, v2, cross)`
#[allow(non_snake_case)]
pub fn CrossProduct(a: Vec3, b: Vec3, cross: &mut Vec3) {
    *cross = cross_product(a, b);
}

/// C: `float VectorNormalize(vec3_t v);` — pure form: returns the
/// normalized vector; zero vector maps to zero vector (C macro scales
/// by 0.0f when length is 0). Use [`VectorNormalize`] for the exact
/// C signature returning the pre-normalization length.
pub fn vector_normalize(v: Vec3) -> Vec3 {
    let len = length(v);
    if len == 0.0 {
        Vec3 { x: 0.0, y: 0.0, z: 0.0 }
    } else {
        vector_scale(v, 1.0 / len)
    }
}

/// C: `float VectorNormalize(vec3_t v);` — exact form: normalizes
/// in place and returns the original length (0.0 for a zero vector,
/// which is left unchanged/zero).
#[allow(non_snake_case)]
pub fn VectorNormalize(v: &mut Vec3) -> f32 {
    let len = length(*v);
    if len != 0.0 {
        *v = vector_scale(*v, 1.0 / len);
    }
    len
}

/// C: `VectorInverse(vec3_t v);` — pure form: negated vector.
pub const fn vector_inverse(v: Vec3) -> Vec3 {
    Vec3 {
        x: -v.x,
        y: -v.y,
        z: -v.z,
    }
}

/// C: `VectorInverse(v)` — in-place negation.
#[allow(non_snake_case)]
pub fn VectorInverse(v: &mut Vec3) {
    *v = vector_inverse(*v);
}

/// C: `void VectorScale(const vec3_t in, vec_t scale, vec3_t out);`
pub const fn vector_scale(v: Vec3, s: f32) -> Vec3 {
    Vec3 {
        x: v.x * s,
        y: v.y * s,
        z: v.z * s,
    }
}

/// C: `VectorScale(in, scale, out)`
#[allow(non_snake_case)]
pub fn VectorScale(v: Vec3, s: f32, out: &mut Vec3) {
    *out = vector_scale(v, s);
}

// ---------------------------------------------------------------------
// Matrices
// ---------------------------------------------------------------------

/// C: `void R_ConcatRotations(float in1[3][3], float in2[3][3], float out[3][3]);`
/// `out = in1 * in2` (3x3 multiply, same pattern as
/// `R_ConcatTransforms` restricted to 3 columns).
pub fn r_concat_rotations(in1: [[f32; 3]; 3], in2: [[f32; 3]; 3]) -> [[f32; 3]; 3] {
    let mut out = [[0.0f32; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            out[i][j] = in1[i][0] * in2[0][j] + in1[i][1] * in2[1][j] + in1[i][2] * in2[2][j];
        }
    }
    out
}

/// C: `R_ConcatRotations(in1, in2, out)`
#[allow(non_snake_case)]
pub fn R_ConcatRotations(in1: [[f32; 3]; 3], in2: [[f32; 3]; 3], out: &mut [[f32; 3]; 3]) {
    *out = r_concat_rotations(in1, in2);
}

/// C: `void R_ConcatTransforms(float in1[3][4], float in2[3][4], float out[3][4]);`
/// Affine 3x4 concatenation: rotation part `in1.rot * in2.rot`,
/// translation `in1.rot * in2.trans + in1.trans` (SDK utils
/// mathlib.c, expanded form).
pub fn r_concat_transforms(in1: [[f32; 4]; 3], in2: [[f32; 4]; 3]) -> [[f32; 4]; 3] {
    let mut out = [[0.0f32; 4]; 3];
    for i in 0..3 {
        for j in 0..3 {
            out[i][j] = in1[i][0] * in2[0][j] + in1[i][1] * in2[1][j] + in1[i][2] * in2[2][j];
        }
        out[i][3] =
            in1[i][0] * in2[0][3] + in1[i][1] * in2[1][3] + in1[i][2] * in2[2][3] + in1[i][3];
    }
    out
}

/// C: `R_ConcatTransforms(in1, in2, out)`
#[allow(non_snake_case)]
pub fn R_ConcatTransforms(in1: [[f32; 4]; 3], in2: [[f32; 4]; 3], out: &mut [[f32; 4]; 3]) {
    *out = r_concat_transforms(in1, in2);
}

/// C: `void VectorTransform(const vec3_t in1, float in2[3][4], vec3_t out);`
/// `out[i] = DotProduct(in1, in2[i][0..3]) + in2[i][3]`.
pub fn vector_transform(v: Vec3, m: [[f32; 4]; 3]) -> Vec3 {
    Vec3 {
        x: dot_product(v, Vec3 { x: m[0][0], y: m[0][1], z: m[0][2] }) + m[0][3],
        y: dot_product(v, Vec3 { x: m[1][0], y: m[1][1], z: m[1][2] }) + m[1][3],
        z: dot_product(v, Vec3 { x: m[2][0], y: m[2][1], z: m[2][2] }) + m[2][3],
    }
}

/// C: `VectorTransform(in1, in2, out)`
#[allow(non_snake_case)]
pub fn VectorTransform(v: Vec3, m: [[f32; 4]; 3], out: &mut Vec3) {
    *out = vector_transform(v, m);
}

// ---------------------------------------------------------------------
// Angles. Index convention: angles.x = PITCH, angles.y = YAW,
// angles.z = ROLL (engine AngleVectors). DEG2RAD in f32:
// (float)(x) * (float)(M_PI / 180.f), M_PI as f32, like the engine.
// ---------------------------------------------------------------------

fn sincos_deg(deg: f32) -> (f32, f32) {
    (deg * ((M_PI as f32) / 180.0)).sin_cos()
}

struct EulerTrig {
    sr: f32,
    sp: f32,
    sy: f32,
    cr: f32,
    cp: f32,
    cy: f32,
}

fn euler_trig(angles: Vec3) -> EulerTrig {
    let (sy, cy) = sincos_deg(angles.y);
    let (sp, cp) = sincos_deg(angles.x);
    let (sr, cr) = sincos_deg(angles.z);
    EulerTrig {
        sr,
        sp,
        sy,
        cr,
        cp,
        cy,
    }
}

/// C: `void AngleVectors(const vec3_t angles, vec3_t forward, vec3_t right, vec3_t up);`
/// Pure tuple form `(forward, right, up)`. Formulas verbatim from
/// `engine/common/mathlib.c`.
pub fn angle_vectors(angles: Vec3) -> (Vec3, Vec3, Vec3) {
    let t = euler_trig(angles);
    let forward = Vec3 {
        x: t.cp * t.cy,
        y: t.cp * t.sy,
        z: -t.sp,
    };
    let right = Vec3 {
        x: -1.0 * t.sr * t.sp * t.cy + -1.0 * t.cr * -t.sy,
        y: -1.0 * t.sr * t.sp * t.sy + -1.0 * t.cr * t.cy,
        z: -1.0 * t.sr * t.cp,
    };
    let up = Vec3 {
        x: t.cr * t.sp * t.cy + -t.sr * -t.sy,
        y: t.cr * t.sp * t.sy + -t.sr * t.cy,
        z: t.cr * t.cp,
    };
    (forward, right, up)
}

/// `AngleVectors` with exact C NULL-output semantics.
pub fn angle_vectors_into(
    angles: Vec3,
    forward: Option<&mut Vec3>,
    right: Option<&mut Vec3>,
    up: Option<&mut Vec3>,
) {
    let (f, r, u) = angle_vectors(angles);
    if let Some(o) = forward {
        *o = f;
    }
    if let Some(o) = right {
        *o = r;
    }
    if let Some(o) = up {
        *o = u;
    }
}

/// C: `AngleVectors(angles, forward, right, up)` — NULL outputs allowed.
#[allow(non_snake_case)]
pub fn AngleVectors(
    angles: Vec3,
    forward: Option<&mut Vec3>,
    right: Option<&mut Vec3>,
    up: Option<&mut Vec3>,
) {
    angle_vectors_into(angles, forward, right, up);
}

/// C: `void AngleVectorsTranspose(const vec3_t angles, vec3_t forward, vec3_t right, vec3_t up);`
/// Pure tuple form. Formulas verbatim from HL `pm_math.c` / ReHLDS:
/// the returned vectors are the *rows* of `AngleMatrix` (equivalently
/// columns of the AngleVectors basis with `right` negated).
pub fn angle_vectors_transpose(angles: Vec3) -> (Vec3, Vec3, Vec3) {
    let t = euler_trig(angles);
    let forward = Vec3 {
        x: t.cp * t.cy,
        y: t.sr * t.sp * t.cy + t.cr * -t.sy,
        z: t.cr * t.sp * t.cy + -t.sr * -t.sy,
    };
    let right = Vec3 {
        x: t.cp * t.sy,
        y: t.sr * t.sp * t.sy + t.cr * t.cy,
        z: t.cr * t.sp * t.sy + -t.sr * t.cy,
    };
    let up = Vec3 {
        x: -t.sp,
        y: t.sr * t.cp,
        z: t.cr * t.cp,
    };
    (forward, right, up)
}

/// `AngleVectorsTranspose` with exact C NULL-output semantics.
pub fn angle_vectors_transpose_into(
    angles: Vec3,
    forward: Option<&mut Vec3>,
    right: Option<&mut Vec3>,
    up: Option<&mut Vec3>,
) {
    let (f, r, u) = angle_vectors_transpose(angles);
    if let Some(o) = forward {
        *o = f;
    }
    if let Some(o) = right {
        *o = r;
    }
    if let Some(o) = up {
        *o = u;
    }
}

/// C: `AngleVectorsTranspose(angles, forward, right, up)` — NULL allowed.
#[allow(non_snake_case)]
pub fn AngleVectorsTranspose(
    angles: Vec3,
    forward: Option<&mut Vec3>,
    right: Option<&mut Vec3>,
    up: Option<&mut Vec3>,
) {
    angle_vectors_transpose_into(angles, forward, right, up);
}

/// C: `#define AngleIVectors AngleVectorsTranspose` (alias).
pub fn angle_ivectors(
    angles: Vec3,
    forward: Option<&mut Vec3>,
    right: Option<&mut Vec3>,
    up: Option<&mut Vec3>,
) {
    angle_vectors_transpose_into(angles, forward, right, up);
}

/// C: `#define AngleIVectors AngleVectorsTranspose`
#[allow(non_snake_case)]
pub fn AngleIVectors(
    angles: Vec3,
    forward: Option<&mut Vec3>,
    right: Option<&mut Vec3>,
    up: Option<&mut Vec3>,
) {
    angle_ivectors(angles, forward, right, up);
}

/// C: `void AngleMatrix(const vec3_t angles, float (*matrix)[4]);`
/// Basis vectors stored as *columns*:
/// col0 = forward, col1 = -right (AngleVectors), col2 = up;
/// `matrix[*][3] = 0`. Entry formulas from SDK utils mathlib.c /
/// ReHLDS (variable names there are permuted; values identical).
pub fn angle_matrix(angles: Vec3) -> [[f32; 4]; 3] {
    let t = euler_trig(angles);
    [
        [t.cp * t.cy, t.sr * t.sp * t.cy + t.cr * -t.sy, t.cr * t.sp * t.cy + -t.sr * -t.sy, 0.0],
        [t.cp * t.sy, t.sr * t.sp * t.sy + t.cr * t.cy, t.cr * t.sp * t.sy + -t.sr * t.cy, 0.0],
        [-t.sp, t.sr * t.cp, t.cr * t.cp, 0.0],
    ]
}

/// C: `AngleMatrix(angles, matrix)`
#[allow(non_snake_case)]
pub fn AngleMatrix(angles: Vec3, matrix: &mut [[f32; 4]; 3]) {
    *matrix = angle_matrix(angles);
}

/// C: `void AngleIMatrix(const vec3_t angles, float (*matrix)[4]);`
/// Exact transpose of [`angle_matrix`]: basis vectors as *rows*;
/// `matrix[*][3] = 0`.
pub fn angle_imatrix(angles: Vec3) -> [[f32; 4]; 3] {
    let t = euler_trig(angles);
    [
        [t.cp * t.cy, t.cp * t.sy, -t.sp, 0.0],
        [
            t.sr * t.sp * t.cy + t.cr * -t.sy,
            t.sr * t.sp * t.sy + t.cr * t.cy,
            t.sr * t.cp,
            0.0,
        ],
        [t.cr * t.sp * t.cy + -t.sr * -t.sy, t.cr * t.sp * t.sy + -t.sr * t.cy, t.cr * t.cp, 0.0],
    ]
}

/// C: `AngleIMatrix(angles, matrix)`
#[allow(non_snake_case)]
pub fn AngleIMatrix(angles: Vec3, matrix: &mut [[f32; 4]; 3]) {
    *matrix = angle_imatrix(angles);
}

/// C: `void NormalizeAngles(vec3_t angles);` — pure form. Single-step
/// only (HL pm_math): `>180 -> -=360`, `<-180 -> +=360`, once per
/// component. Values like 540 become 180, exactly as in C.
pub const fn normalize_angles(angles: Vec3) -> Vec3 {
    let mut a = angles;
    if a.x > 180.0 {
        a.x -= 360.0;
    } else if a.x < -180.0 {
        a.x += 360.0;
    }
    if a.y > 180.0 {
        a.y -= 360.0;
    } else if a.y < -180.0 {
        a.y += 360.0;
    }
    if a.z > 180.0 {
        a.z -= 360.0;
    } else if a.z < -180.0 {
        a.z += 360.0;
    }
    a
}

/// C: `NormalizeAngles(angles)` — in-place.
#[allow(non_snake_case)]
pub fn NormalizeAngles(angles: &mut Vec3) {
    *angles = normalize_angles(*angles);
}

/// C: `void InterpolateAngles(vec3_t start, vec3_t end, vec3_t output, float frac);`
/// Verbatim `engine/common/mathlib.c` semantics (note: this differs
/// from HL pm_math — see SUMMARY NEEDS):
/// `d = start - end` (adjusted by one 360 step), `out = end + d*frac`.
/// Hence frac=0 yields `end`, frac=1 yields `start` (adjusted).
pub fn interpolate_angles(start: Vec3, end: Vec3, frac: f32) -> Vec3 {
    // Canonical Vec3 has no Index impl; former loop over components
    // 0..3 (= x/y/z) unrolled per component, semantics unchanged.
    fn interp(ang1: f32, ang2: f32, frac: f32) -> f32 {
        let mut d = ang1 - ang2;
        if d > 180.0 {
            d -= 360.0;
        } else if d < -180.0 {
            d += 360.0;
        }
        ang2 + d * frac
    }
    Vec3 {
        x: interp(start.x, end.x, frac),
        y: interp(start.y, end.y, frac),
        z: interp(start.z, end.z, frac),
    }
}

/// C: `InterpolateAngles(start, end, output, frac)`
#[allow(non_snake_case)]
pub fn InterpolateAngles(start: Vec3, end: Vec3, output: &mut Vec3, frac: f32) {
    *output = interpolate_angles(start, end, frac);
}

/// C: `float AngleBetweenVectors(const vec3_t v1, const vec3_t v2);`
/// `acos(dot / (|v1|*|v2|))` in degrees; 0.0 if either length is 0
/// (HLTV/common/mathlib.cpp formula; pm_math's parenthesisation
/// `acos(dot)/(l1*l2)` is a pm-only bug, not ported — see SUMMARY).
/// No clamping: parallel vectors with a rounding dot > 1 inside acos
/// yield NaN, as in C.
pub fn angle_between_vectors(v1: Vec3, v2: Vec3) -> f32 {
    let l1 = length(v1);
    let l2 = length(v2);
    if l1 == 0.0 || l2 == 0.0 {
        return 0.0;
    }
    let angle = (dot_product(v1, v2) / (l1 * l2)).acos();
    angle * (180.0 / (M_PI as f32))
}

/// C: `AngleBetweenVectors(v1, v2)`
#[allow(non_snake_case)]
pub fn AngleBetweenVectors(v1: Vec3, v2: Vec3) -> f32 {
    angle_between_vectors(v1, v2)
}

/// C: `void VectorMatrix(vec3_t forward, vec3_t right, vec3_t up);`
/// Pure form returning `(right, up)` built from `forward` (HL
/// pm_math semantics, including its degenerate-case quirk):
/// if `forward.x == 0 && forward.y == 0`, right=(1,0,0) and
/// up=(-forward.z, 0, 0); otherwise right = normalize(forward × Z),
/// up = normalize(right × forward).
pub fn vector_matrix(forward: Vec3) -> (Vec3, Vec3) {
    if forward.x == 0.0 && forward.y == 0.0 {
        return (
            Vec3 { x: 1.0, y: 0.0, z: 0.0 },
            Vec3 { x: -forward.z, y: 0.0, z: 0.0 },
        );
    }
    let right = vector_normalize(cross_product(forward, Vec3 { x: 0.0, y: 0.0, z: 1.0 }));
    let up = vector_normalize(cross_product(right, forward));
    (right, up)
}

/// C: `VectorMatrix(forward, right, up)` — forward not modified.
#[allow(non_snake_case)]
pub fn VectorMatrix(forward: Vec3, right: &mut Vec3, up: &mut Vec3) {
    let (r, u) = vector_matrix(forward);
    *right = r;
    *up = u;
}

/// C: `void VectorAngles(const vec3_t forward, vec3_t angles);`
/// Verbatim `engine/common/mathlib.c`: returns `(pitch, yaw, 0)`;
/// fast case when x==y==0 gives yaw=0, pitch=90 (z>0) else 270
/// (so a zero forward vector yields pitch 270).
pub fn vector_angles(forward: Vec3) -> Vec3 {
    let (yaw, pitch) = if forward.y == 0.0 && forward.x == 0.0 {
        (0.0f32, if forward.z > 0.0 { 90.0 } else { 270.0 })
    } else {
        let mut yaw = forward.y.atan2(forward.x) * 180.0 / (M_PI as f32);
        if yaw < 0.0 {
            yaw += 360.0;
        }
        let tmp = (forward.x * forward.x + forward.y * forward.y).sqrt();
        let mut pitch = forward.z.atan2(tmp) * 180.0 / (M_PI as f32);
        if pitch < 0.0 {
            pitch += 360.0;
        }
        (yaw, pitch)
    };
    Vec3 { x: pitch, y: yaw, z: 0.0 }
}

/// C: `VectorAngles(forward, angles)` — exact NULL semantics of the
/// engine implementation: NULL forward clears angles (VectorClear)
/// and returns; (NULL angles is unrepresentable here, `&mut` required).
#[allow(non_snake_case)]
pub fn VectorAngles(forward: Option<Vec3>, angles: &mut Vec3) {
    match forward {
        Some(f) => *angles = vector_angles(f),
        None => vector_clear(angles),
    }
}

// ---------------------------------------------------------------------
// Matrix inverse (reconstructed — no surviving C implementation;
// ReHLDS marks `InvertMatrix` NOBODY). Flat row-major 4x4.
// ---------------------------------------------------------------------

/// C: `int InvertMatrix(const float *m, float *out);` — pure form.
/// Standard 4x4 inverse via Gauss-Jordan with partial pivoting on a
/// flat row-major `m[row*4+col]`; `None` iff a zero pivot is met
/// (singular matrix, as far as exact-zero detection goes).
/// Assumed contract (documented NEEDS): 4x4 row-major, returns
/// success boolean in the C wrapper.
pub fn invert_matrix(m: [f32; 16]) -> Option<[f32; 16]> {
    // Augmented 4x8 matrix.
    let mut a = [[0.0f32; 8]; 4];
    for i in 0..4 {
        for j in 0..4 {
            a[i][j] = m[i * 4 + j];
        }
        a[i][4 + i] = 1.0;
    }
    for col in 0..4 {
        // Partial pivot: largest |a[row][col]| at or below the diagonal.
        let mut piv = col;
        let mut best = a[col][col].abs();
        for row in (col + 1)..4 {
            let v = a[row][col].abs();
            if v > best {
                best = v;
                piv = row;
            }
        }
        if best == 0.0 {
            return None;
        }
        if piv != col {
            a.swap(col, piv);
        }
        let inv_piv = 1.0 / a[col][col];
        for j in 0..8 {
            a[col][j] *= inv_piv;
        }
        for row in 0..4 {
            if row != col {
                let factor = a[row][col];
                if factor != 0.0 {
                    for j in 0..8 {
                        let v = a[col][j] * factor;
                        a[row][j] -= v;
                    }
                }
            }
        }
    }
    let mut out = [0.0f32; 16];
    for i in 0..4 {
        for j in 0..4 {
            out[i * 4 + j] = a[i][4 + j];
        }
    }
    Some(out)
}

/// C: `InvertMatrix(m, out)` — writes the inverse and returns 1 on
/// success; on a singular matrix returns 0 and leaves `out`
/// unchanged (assumed contract, see [`invert_matrix`]).
#[allow(non_snake_case)]
pub fn InvertMatrix(m: &[f32; 16], out: &mut [f32; 16]) -> i32 {
    match invert_matrix(*m) {
        Some(inv) => {
            *out = inv;
            1
        }
        None => 0,
    }
}

// ---------------------------------------------------------------------
// Plane side test + anglemod
// ---------------------------------------------------------------------

/// C: `int BoxOnPlaneSide(vec3_t emins, vec3_t emaxs, struct mplane_s *plane);`
/// General case, verbatim `engine/common/world.c` signbits table.
/// Returns bitmask: 1 = box in front (dist1 >= dist),
/// 2 = box behind (dist2 < dist).
pub fn box_on_plane_side_general(emins: Vec3, emaxs: Vec3, plane: &mplane_s) -> i32 {
    let n = plane.normal;
    let (dist1, dist2) = match plane.signbits {
        0 => (
            n.x * emaxs.x + n.y * emaxs.y + n.z * emaxs.z,
            n.x * emins.x + n.y * emins.y + n.z * emins.z,
        ),
        1 => (
            n.x * emins.x + n.y * emaxs.y + n.z * emaxs.z,
            n.x * emaxs.x + n.y * emins.y + n.z * emins.z,
        ),
        2 => (
            n.x * emaxs.x + n.y * emins.y + n.z * emaxs.z,
            n.x * emins.x + n.y * emaxs.y + n.z * emins.z,
        ),
        3 => (
            n.x * emins.x + n.y * emins.y + n.z * emaxs.z,
            n.x * emaxs.x + n.y * emaxs.y + n.z * emins.z,
        ),
        4 => (
            n.x * emaxs.x + n.y * emaxs.y + n.z * emins.z,
            n.x * emins.x + n.y * emins.y + n.z * emaxs.z,
        ),
        5 => (
            n.x * emins.x + n.y * emaxs.y + n.z * emins.z,
            n.x * emaxs.x + n.y * emins.y + n.z * emaxs.z,
        ),
        6 => (
            n.x * emaxs.x + n.y * emins.y + n.z * emins.z,
            n.x * emins.x + n.y * emaxs.y + n.z * emaxs.z,
        ),
        7 => (
            n.x * emins.x + n.y * emins.y + n.z * emins.z,
            n.x * emaxs.x + n.y * emaxs.y + n.z * emaxs.z,
        ),
        _ => (0.0, 0.0),
    };
    let mut sides = 0;
    if dist1 >= plane.dist {
        sides = 1;
    }
    if dist2 < plane.dist {
        sides |= 2;
    }
    sides
}

/// C: `#define BOX_ON_PLANE_SIDE(emins, emaxs, p)` — axial shortcut
/// for `type < 3` (1 if dist <= emins[t], else 2 if dist >= emaxs[t],
/// else 3), general [`box_on_plane_side_general`] otherwise.
pub fn box_on_plane_side(emins: Vec3, emaxs: Vec3, plane: &mplane_s) -> i32 {
    if plane.r#type < 3 {
        // Former `emins[t]`/`emaxs[t]` array indexing (t = 0/1/2 = x/y/z).
        let (emin_t, emax_t) = match plane.r#type {
            0 => (emins.x, emaxs.x),
            1 => (emins.y, emaxs.y),
            _ => (emins.z, emaxs.z),
        };
        if plane.dist <= emin_t {
            1
        } else if plane.dist >= emax_t {
            2
        } else {
            3
        }
    } else {
        box_on_plane_side_general(emins, emaxs, plane)
    }
}

/// C: `BoxOnPlaneSide(emins, emaxs, plane)` (declared function —
/// the general signbits case, *not* the macro shortcut).
#[allow(non_snake_case)]
pub fn BoxOnPlaneSide(emins: Vec3, emaxs: Vec3, plane: &mplane_s) -> i32 {
    box_on_plane_side_general(emins, emaxs, plane)
}

/// C: `#define BOX_ON_PLANE_SIDE(emins, emaxs, p)`
#[allow(non_snake_case)]
pub fn BOX_ON_PLANE_SIDE(emins: Vec3, emaxs: Vec3, plane: &mplane_s) -> i32 {
    box_on_plane_side(emins, emaxs, plane)
}

/// C: `float anglemod(float a);` — verbatim engine formula:
/// `(360.0f/65536) * ((int)(a*(65536/360.0f)) & 65535)`.
/// (C cast truncates toward zero; Rust `as i32` does the same.
/// For |a| so large the cast would overflow, C is UB while Rust
/// saturates — documented divergence for absurd inputs only.)
pub fn anglemod(a: f32) -> f32 {
    let k = (a * (65536.0f32 / 360.0)) as i32;
    (360.0f32 / 65536.0) * ((k & 65535) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(x: f32, y: f32, z: f32) -> Vec3 {
        Vec3 { x, y, z }
    }
    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-5
    }
    fn assert_vec_near(a: Vec3, b: Vec3) {
        assert!(
            near(a.x, b.x) && near(a.y, b.y) && near(a.z, b.z),
            "got {a:?} expected approx {b:?}"
        );
    }
    fn assert_mat_near(a: [[f32; 4]; 3], b: [[f32; 4]; 3]) {
        for i in 0..3 {
            for j in 0..4 {
                assert!(near(a[i][j], b[i][j]), "m[{i}][{j}] {} vs {}", a[i][j], b[i][j]);
            }
        }
    }

    #[test]
    fn constants_and_types() {
        assert_eq!(M_PI, 3.14159265358979323846f64);
        assert_eq!(NANMASK, 255 << 23);
        assert_eq!(nanmask, NANMASK);
        assert_eq!(vec3_origin, Vec3 { x: 0.0, y: 0.0, z: 0.0 });
        assert_eq!(VEC3_ORIGIN, v(0.0, 0.0, 0.0));
        let a3: vec3_t = v(1.0, 2.0, 3.0);
        assert_eq!(a3.y, 2.0);
        let arr: [f32; 3] = [a3.x, a3.y, a3.z];
        assert_eq!(arr, [1.0, 2.0, 3.0]);
        let back = Vec3 { x: 4.0, y: 5.0, z: 6.0 };
        assert_eq!(back.z, 6.0);
        let mut w = VEC3_ORIGIN;
        w.x = 9.0;
        assert_eq!(w.x, 9.0);
        // mplane_s layout per com_model.h: 12 + 4 + 1 + 1 + 2 = 20.
        assert_eq!(size_of::<mplane_s>(), 20);
        assert_eq!(size_of::<Vec3>(), 12);
    }

    #[test]
    fn basic_vector_ops() {
        let a = v(1.0, 2.0, 3.0);
        let b = v(4.0, 5.0, 6.0);
        assert_eq!(vector_add(a, b), v(5.0, 7.0, 9.0));
        assert_eq!(vector_subtract(b, a), v(3.0, 3.0, 3.0));
        assert_eq!(vector_scale(a, 2.0), v(2.0, 4.0, 6.0));
        assert_eq!(vector_ma(a, 3.0, v(2.0, 0.0, -1.0)), v(7.0, 2.0, 0.0));
        assert_eq!(vector_copy(a), a);
        assert_eq!(dot_product(a, b), 32.0);
        assert_eq!(DotProduct(a, b), 32.0);
        assert_eq!(_DotProduct(a, b), 32.0);
        assert_eq!(length(v(3.0, 4.0, 0.0)), 5.0);
        assert_eq!(Length(v(0.0, 3.0, 4.0)), 5.0);
        assert_eq!(vector_length(v(3.0, 4.0, 0.0)), 5.0);
        assert_eq!(cross_product(v(1.0, 0.0, 0.0), v(0.0, 1.0, 0.0)), v(0.0, 0.0, 1.0));
        assert_eq!(cross_product(v(0.0, 1.0, 0.0), v(1.0, 0.0, 0.0)), v(0.0, 0.0, -1.0));
        assert_eq!(vector_inverse(a), v(-1.0, -2.0, -3.0));
        assert!(vector_compare(a, a));
        assert!(!vector_compare(a, b));
        assert_eq!(VectorCompare(a, a), 1);
        assert_eq!(VectorCompare(a, b), 0);
    }

    #[test]
    fn out_param_wrappers_aliasing() {
        // C callers do VectorMA(x, s, y, x) with aliased out — by-value
        // inputs make this exact here too.
        let mut x = v(1.0, 1.0, 1.0);
        VectorMA(x, 2.0, v(1.0, 2.0, 3.0), &mut x);
        assert_eq!(x, v(3.0, 5.0, 7.0));
        let mut out = Vec3 { x: 0.0, y: 0.0, z: 0.0 };
        VectorSubtract(v(5.0, 5.0, 5.0), v(1.0, 2.0, 3.0), &mut out);
        assert_eq!(out, v(4.0, 3.0, 2.0));
        _VectorAdd(v(1.0, 1.0, 1.0), v(2.0, 2.0, 2.0), &mut out);
        assert_eq!(out, v(3.0, 3.0, 3.0));
        _VectorSubtract(v(3.0, 3.0, 3.0), v(1.0, 1.0, 1.0), &mut out);
        assert_eq!(out, v(2.0, 2.0, 2.0));
        VectorAdd(v(1.0, 0.0, 0.0), v(0.0, 1.0, 0.0), &mut out);
        assert_eq!(out, v(1.0, 1.0, 0.0));
        VectorCopy(v(7.0, 8.0, 9.0), &mut out);
        assert_eq!(out, v(7.0, 8.0, 9.0));
        _VectorCopy(v(4.0, 4.0, 4.0), &mut out);
        assert_eq!(out, v(4.0, 4.0, 4.0));
        VectorScale(v(1.0, -2.0, 3.0), 0.5, &mut out);
        assert_eq!(out, v(0.5, -1.0, 1.5));
        CrossProduct(v(1.0, 0.0, 0.0), v(0.0, 0.0, 1.0), &mut out);
        assert_eq!(out, v(0.0, -1.0, 0.0));
        VectorInverse(&mut out);
        assert_eq!(out, v(0.0, 1.0, 0.0));
        VectorClear(&mut out);
        assert_eq!(out, Vec3 { x: 0.0, y: 0.0, z: 0.0 });
        let mut c = v(9.0, 9.0, 9.0);
        vector_clear(&mut c);
        assert_eq!(c, Vec3 { x: 0.0, y: 0.0, z: 0.0 });
    }

    #[test]
    fn normalize_semantics() {
        // Pure form.
        assert_vec_near(vector_normalize(v(3.0, 4.0, 0.0)), v(0.6, 0.8, 0.0));
        assert_eq!(vector_normalize(Vec3 { x: 0.0, y: 0.0, z: 0.0 }), Vec3 { x: 0.0, y: 0.0, z: 0.0 });
        // Exact C form: returns length, mutates in place.
        let mut m = v(3.0, 4.0, 0.0);
        let len = VectorNormalize(&mut m);
        assert_eq!(len, 5.0);
        assert_vec_near(m, v(0.6, 0.8, 0.0));
        let mut z = Vec3 { x: 0.0, y: 0.0, z: 0.0 };
        assert_eq!(VectorNormalize(&mut z), 0.0);
        assert_eq!(z, Vec3 { x: 0.0, y: 0.0, z: 0.0 });
    }

    #[test]
    fn is_nan_semantics() {
        assert!(is_nan(f32::NAN));
        // Exact C quirk: exponent-all-ones also matches infinities.
        assert!(is_nan(f32::INFINITY));
        assert!(IS_NAN(f32::NEG_INFINITY));
        assert!(!is_nan(0.0));
        assert!(!is_nan(1.5));
        assert!(!is_nan(-273.15));
    }

    #[test]
    fn anglemod_values() {
        assert_eq!(anglemod(0.0), 0.0);
        assert_eq!(anglemod(90.0), 90.0);
        assert_eq!(anglemod(180.0), 180.0);
        assert_eq!(anglemod(-90.0), 270.0);
        assert_eq!(anglemod(450.0), 90.0);
        assert!((anglemod(370.0) - 10.0).abs() < 0.01);
        let a360 = anglemod(360.0);
        assert!(a360 < 0.01 || a360 > 359.99, "anglemod(360)={a360}");
    }

    #[test]
    fn angle_vectors_basis() {
        // Zero angles: forward=+X, right=-Y (HL left-handed), up=+Z.
        let (f, r, u) = angle_vectors(Vec3 { x: 0.0, y: 0.0, z: 0.0 });
        assert_vec_near(f, v(1.0, 0.0, 0.0));
        assert_vec_near(r, v(0.0, -1.0, 0.0));
        assert_vec_near(u, v(0.0, 0.0, 1.0));
        // Yaw 90 (angles.y): forward=+Y, right=+X.
        let (f, r, u) = angle_vectors(v(0.0, 90.0, 0.0));
        assert_vec_near(f, v(0.0, 1.0, 0.0));
        assert_vec_near(r, v(1.0, 0.0, 0.0));
        assert_vec_near(u, v(0.0, 0.0, 1.0));
        // Pitch 90 (angles.x): forward=-Z, up=+X.
        let (f, r, u) = angle_vectors(v(90.0, 0.0, 0.0));
        assert_vec_near(f, v(0.0, 0.0, -1.0));
        assert_vec_near(u, v(1.0, 0.0, 0.0));
        // NULL-output form writes only requested outputs.
        let mut fwd = v(9.0, 9.0, 9.0);
        AngleVectors(Vec3 { x: 0.0, y: 0.0, z: 0.0 }, Some(&mut fwd), None, None);
        assert_vec_near(fwd, v(1.0, 0.0, 0.0));
        let _ = r;
    }

    #[test]
    fn angle_vectors_transpose_values() {
        let (f, r, u) = angle_vectors_transpose(Vec3 { x: 0.0, y: 0.0, z: 0.0 });
        assert_vec_near(f, v(1.0, 0.0, 0.0));
        assert_vec_near(r, v(0.0, 1.0, 0.0)); // -right
        assert_vec_near(u, v(0.0, 0.0, 1.0));
        // Yaw 90 transpose: rows of AngleMatrix.
        let (f, r, u) = angle_vectors_transpose(v(0.0, 90.0, 0.0));
        assert_vec_near(f, v(0.0, -1.0, 0.0));
        assert_vec_near(r, v(1.0, 0.0, 0.0));
        assert_vec_near(u, v(0.0, 0.0, 1.0));
        // AngleIVectors alias == Transpose.
        let mut f2 = Vec3 { x: 0.0, y: 0.0, z: 0.0 };
        let mut r2 = Vec3 { x: 0.0, y: 0.0, z: 0.0 };
        let mut u2 = Vec3 { x: 0.0, y: 0.0, z: 0.0 };
        AngleIVectors(v(0.0, 90.0, 0.0), Some(&mut f2), Some(&mut r2), Some(&mut u2));
        assert_vec_near(f2, v(0.0, -1.0, 0.0));
        assert_vec_near(r2, v(1.0, 0.0, 0.0));
        assert_vec_near(u2, v(0.0, 0.0, 1.0));
        // Orthonormality for a mixed triple-angle case.
        let (f, r, u) = angle_vectors_transpose(v(30.0, 40.0, 50.0));
        for w in [f, r, u] {
            assert!(near(length(w), 1.0), "len {w:?}");
        }
        assert!(near(dot_product(f, r), 0.0));
        assert!(near(dot_product(f, u), 0.0));
        assert!(near(dot_product(r, u), 0.0));
    }

    #[test]
    fn angle_matrices() {
        let ident = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]];
        assert_mat_near(angle_matrix(Vec3 { x: 0.0, y: 0.0, z: 0.0 }), ident);
        assert_mat_near(angle_imatrix(Vec3 { x: 0.0, y: 0.0, z: 0.0 }), ident);
        // IMatrix is the exact transpose of Matrix.
        let ang = v(30.0, 40.0, 50.0);
        let m = angle_matrix(ang);
        let im = angle_imatrix(ang);
        for i in 0..3 {
            for j in 0..3 {
                assert!(near(m[i][j], im[j][i]), "transpose {i}{j}");
            }
        }
        assert_eq!(m[0][3], 0.0);
        assert_eq!(im[2][3], 0.0);
        // Transpose-basis vectors are the AngleMatrix rows.
        let (f, r, u) = angle_vectors_transpose(ang);
        assert!(near(f.x, m[0][0]) && near(f.y, m[0][1]) && near(f.z, m[0][2]));
        assert!(near(r.x, m[1][0]) && near(r.y, m[1][1]) && near(r.z, m[1][2]));
        assert!(near(u.x, m[2][0]) && near(u.y, m[2][1]) && near(u.z, m[2][2]));
        // Wrappers.
        let mut out = [[0.0f32; 4]; 3];
        AngleMatrix(Vec3 { x: 0.0, y: 0.0, z: 0.0 }, &mut out);
        assert_mat_near(out, ident);
        AngleIMatrix(Vec3 { x: 0.0, y: 0.0, z: 0.0 }, &mut out);
        assert_mat_near(out, ident);
    }

    #[test]
    fn concat_and_transform() {
        let ident3 = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let rot = [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];
        assert_eq!(r_concat_rotations(rot, ident3), rot);
        assert_eq!(r_concat_rotations(ident3, rot), rot);
        // rot * rot = rot180.
        assert_eq!(
            r_concat_rotations(rot, rot),
            [[-1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0]]
        );
        let mut out3 = [[0.0f32; 3]; 3];
        R_ConcatRotations(rot, ident3, &mut out3);
        assert_eq!(out3, rot);

        // Translations compose additively.
        let t1 = [[1.0, 0.0, 0.0, 10.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]];
        let t2 = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 2.0], [0.0, 0.0, 1.0, 0.0]];
        let expect = [[1.0, 0.0, 0.0, 10.0], [0.0, 1.0, 0.0, 2.0], [0.0, 0.0, 1.0, 0.0]];
        assert_eq!(r_concat_transforms(t1, t2), expect);
        let mut out4 = [[0.0f32; 4]; 3];
        R_ConcatTransforms(t1, t2, &mut out4);
        assert_eq!(out4, expect);

        // VectorTransform: identity rotation + translation (5,6,7).
        let m = [[1.0, 0.0, 0.0, 5.0], [0.0, 1.0, 0.0, 6.0], [0.0, 0.0, 1.0, 7.0]];
        assert_eq!(vector_transform(v(1.0, 2.0, 3.0), m), v(6.0, 8.0, 10.0));
        let mut o = Vec3 { x: 0.0, y: 0.0, z: 0.0 };
        VectorTransform(v(1.0, 2.0, 3.0), m, &mut o);
        assert_eq!(o, v(6.0, 8.0, 10.0));
    }

    #[test]
    fn normalize_and_interpolate_angles() {
        assert_eq!(normalize_angles(v(190.0, -190.0, 540.0)), v(-170.0, 170.0, 180.0));
        assert_eq!(normalize_angles(v(180.0, -180.0, 0.0)), v(180.0, -180.0, 0.0));
        let mut a = v(370.0, 0.0, 0.0);
        NormalizeAngles(&mut a);
        assert_eq!(a, v(10.0, 0.0, 0.0));

        // Engine semantics: out = end + (start-end adjusted)*frac.
        let start = v(350.0, 0.0, 0.0);
        let end = v(10.0, 0.0, 0.0);
        assert_eq!(interpolate_angles(start, end, 0.0), end);
        assert_eq!(interpolate_angles(start, end, 0.5), v(0.0, 0.0, 0.0));
        assert_eq!(interpolate_angles(start, end, 1.0), v(-10.0, 0.0, 0.0));
        assert_eq!(
            interpolate_angles(v(0.0, 0.0, 0.0), v(90.0, 0.0, 0.0), 0.5),
            v(45.0, 0.0, 0.0)
        );
        let mut o = Vec3 { x: 0.0, y: 0.0, z: 0.0 };
        InterpolateAngles(start, end, &mut o, 0.5);
        assert_eq!(o, v(0.0, 0.0, 0.0));
    }

    #[test]
    fn angle_between() {
        assert!(near(angle_between_vectors(v(1.0, 0.0, 0.0), v(0.0, 1.0, 0.0)), 90.0));
        assert!(near(angle_between_vectors(v(1.0, 0.0, 0.0), v(1.0, 0.0, 0.0)), 0.0));
        assert!(near(angle_between_vectors(v(2.0, 0.0, 0.0), v(0.0, 3.0, 0.0)), 90.0));
        assert!(near(angle_between_vectors(v(1.0, 0.0, 0.0), v(-1.0, 0.0, 0.0)), 180.0));
        assert_eq!(angle_between_vectors(Vec3 { x: 0.0, y: 0.0, z: 0.0 }, v(1.0, 0.0, 0.0)), 0.0);
        assert_eq!(AngleBetweenVectors(Vec3 { x: 0.0, y: 0.0, z: 0.0 }, Vec3 { x: 0.0, y: 0.0, z: 0.0 }), 0.0);
    }

    #[test]
    fn vector_angles_cases() {
        assert_vec_near(vector_angles(v(1.0, 0.0, 0.0)), v(0.0, 0.0, 0.0));
        assert_vec_near(vector_angles(v(0.0, 1.0, 0.0)), v(0.0, 90.0, 0.0));
        assert_vec_near(vector_angles(v(0.0, 0.0, 1.0)), v(90.0, 0.0, 0.0));
        assert_vec_near(vector_angles(v(0.0, 0.0, -1.0)), v(270.0, 0.0, 0.0));
        // Zero vector takes the else-branch of the fast case: pitch 270.
        assert_vec_near(vector_angles(Vec3 { x: 0.0, y: 0.0, z: 0.0 }), v(270.0, 0.0, 0.0));
        // C quirk (engine/common/mathlib.c): AngleVectors sets
        // forward.z = -sin(pitch), VectorAngles computes
        // pitch = atan2(forward.z, tmp) (+360 if negative), so the
        // pair is NOT an inverse for pitch != 0: 20 -> 360-20 = 340.
        // Yaw does round-trip.
        let angles = v(20.0, 70.0, 0.0);
        let (f, _, _) = angle_vectors(angles);
        assert_vec_near(vector_angles(f), v(340.0, 70.0, 0.0));
        // pitch == 0 is the true round-trip case.
        let (f, _, _) = angle_vectors(v(0.0, 70.0, 0.0));
        assert_vec_near(vector_angles(f), v(0.0, 70.0, 0.0));
        // Wrapper NULL forward clears.
        let mut o = v(5.0, 5.0, 5.0);
        VectorAngles(None, &mut o);
        assert_eq!(o, Vec3 { x: 0.0, y: 0.0, z: 0.0 });
        VectorAngles(Some(v(0.0, 1.0, 0.0)), &mut o);
        assert_vec_near(o, v(0.0, 90.0, 0.0));
    }

    #[test]
    fn vector_matrix_cases() {
        let (r, u) = vector_matrix(v(1.0, 0.0, 0.0));
        assert_vec_near(r, v(0.0, -1.0, 0.0));
        assert_vec_near(u, v(0.0, 0.0, 1.0));
        // Degenerate quirk preserved verbatim from pm_math.
        let (r, u) = vector_matrix(v(0.0, 0.0, 1.0));
        assert_eq!(r, v(1.0, 0.0, 0.0));
        assert_eq!(u, v(-1.0, 0.0, 0.0));
        let (r, u) = vector_matrix(Vec3 { x: 0.0, y: 0.0, z: 0.0 });
        assert_eq!(r, v(1.0, 0.0, 0.0));
        assert_eq!(u, v(0.0, 0.0, 0.0));
        let mut r2 = Vec3 { x: 0.0, y: 0.0, z: 0.0 };
        let mut u2 = Vec3 { x: 0.0, y: 0.0, z: 0.0 };
        VectorMatrix(v(1.0, 0.0, 0.0), &mut r2, &mut u2);
        assert_vec_near(r2, v(0.0, -1.0, 0.0));
        assert_vec_near(u2, v(0.0, 0.0, 1.0));
    }

    #[test]
    fn invert_matrix_values() {
        let ident: [f32; 16] = [
            1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
        ];
        assert_eq!(invert_matrix(ident), Some(ident));
        let diag: [f32; 16] = [
            2.0, 0.0, 0.0, 0.0, 0.0, 4.0, 0.0, 0.0, 0.0, 0.0, 5.0, 0.0, 0.0, 0.0, 0.0, 1.0,
        ];
        let inv = invert_matrix(diag).unwrap();
        assert!(near(inv[0], 0.5) && near(inv[5], 0.25) && near(inv[10], 0.2) && near(inv[15], 1.0));
        // Translation matrix inverse negates the translation.
        let trans: [f32; 16] = [
            1.0, 0.0, 0.0, 5.0, 0.0, 1.0, 0.0, 6.0, 0.0, 0.0, 1.0, 7.0, 0.0, 0.0, 0.0, 1.0,
        ];
        let tinv_expect: [f32; 16] = [
            1.0, 0.0, 0.0, -5.0, 0.0, 1.0, 0.0, -6.0, 0.0, 0.0, 1.0, -7.0, 0.0, 0.0, 0.0, 1.0,
        ];
        assert_eq!(invert_matrix(trans), Some(tinv_expect));
        // Singular: zero row -> None / wrapper 0 leaving out untouched.
        let sing: [f32; 16] = [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
        assert_eq!(invert_matrix(sing), None);
        let mut out = [9.0f32; 16];
        assert_eq!(InvertMatrix(&sing, &mut out), 0);
        assert_eq!(out, [9.0f32; 16]);
        assert_eq!(InvertMatrix(&ident, &mut out), 1);
        assert_eq!(out, ident);
        // Product check on a general matrix.
        let m: [f32; 16] = [
            1.0, 2.0, 0.0, 0.0, 0.0, 1.0, 3.0, 0.0, 2.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 2.0,
        ];
        let mi = invert_matrix(m).unwrap();
        for i in 0..4 {
            for j in 0..4 {
                let mut s = 0.0f32;
                for k in 0..4 {
                    s += m[i * 4 + k] * mi[k * 4 + j];
                }
                assert!(near(s, if i == j { 1.0 } else { 0.0 }), "prod {i}{j}={s}");
            }
        }
    }

    fn plane(normal: Vec3, dist: f32, ty: u8, signbits: u8) -> mplane_s {
        mplane_s {
            normal,
            dist,
            r#type: ty,
            signbits,
            pad: [0, 0],
        }
    }

    #[test]
    fn box_on_plane_side_cases() {
        let emins = v(-1.0, -1.0, -1.0);
        let emaxs = v(1.0, 1.0, 1.0);
        // Axial macro path (type < 3).
        assert_eq!(box_on_plane_side(emins, emaxs, &plane(v(1.0, 0.0, 0.0), -5.0, 0, 0)), 1);
        assert_eq!(box_on_plane_side(emins, emaxs, &plane(v(1.0, 0.0, 0.0), 5.0, 0, 0)), 2);
        assert_eq!(box_on_plane_side(emins, emaxs, &plane(v(1.0, 0.0, 0.0), 0.0, 0, 0)), 3);
        assert_eq!(BOX_ON_PLANE_SIDE(emins, emaxs, &plane(v(0.0, 1.0, 0.0), 5.0, 1, 0)), 2);
        // General path (type >= 3): normal +X, signbits 0.
        let p = plane(v(1.0, 0.0, 0.0), 0.0, 3, 0);
        assert_eq!(box_on_plane_side(emins, emaxs, &p), 3); // straddles: 1|2
        assert_eq!(BoxOnPlaneSide(emins, emaxs, &p), 3);
        // Box fully on the positive side.
        assert_eq!(
            box_on_plane_side_general(v(5.0, -1.0, -1.0), v(10.0, 1.0, 1.0), &p),
            1
        );
        // Box fully on the negative side: dist2 = -5 < 0 -> bit2... check:
        // emins.x=-10, emaxs.x=-5: dist1=-5 >= 0? no. dist2=-10 < 0? yes -> 2.
        assert_eq!(
            box_on_plane_side_general(v(-10.0, -1.0, -1.0), v(-5.0, 1.0, 1.0), &p),
            2
        );
        // signbits 7 swaps dist1/dist2 roles vs 0 (normal -X plane).
        let p7 = plane(v(-1.0, 0.0, 0.0), 0.0, 3, 7);
        assert_eq!(box_on_plane_side_general(emins, emaxs, &p7), 3);
    }
}
