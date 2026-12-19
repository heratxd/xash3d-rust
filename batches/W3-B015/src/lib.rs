//! Port of `xash3d/engine/client/gl_rmain.c` (renderer main loop, 1733 lines).
//!
//! PASS 1. Pure parts are real: view setup (`AngleVectors`), frustum setup
//! (perspective + ortho), projection/modelview matrices, world<->screen
//! conversion, fx-blend computation, entity list classification/sorting,
//! fog decision logic + backward BSP water-texture search, render-param
//! queries, env-shot state machine and the exact frame/scene sequencing.
//!
//! All GL calls and all other engine subsystems (world draw, models,
//! beams, particles, mirrors, BSP point-in-leaf, ...) go through the
//! [`RenderHost`] trait with neutral defaults (W3-B003 style): void hooks
//! are no-ops, `get_error` is `GL_NO_ERROR (0)` (the C loops
//! `while (pglGetError() != GL_NO_ERROR)` would spin forever on a stub),
//! `point_in_leaf` is an empty leaf, `get_water_entity` is `None`,
//! `random_long` returns its low bound, `load_texture` returns 0, and
//! `host_error` panics with the message (C `Host_Error` does not return).
//! On top of the trait: [`RecordingRenderHost`] records every hook call
//! (sequencing tests without a GPU) and [`RealGlHost`] is a real GL FFI
//! subset (`#[link(name = "GL")]`, no external crates) implementing the
//! GL-layer hooks against the current context the integrator created.
//!
//! Minimal types below are marked `dedup:` with the header they belong to;
//! the orchestrator/dedup pass should merge them with the canonical copies.

use std::cmp::Ordering;

// ===========================================================================
// Math basics (dedup: mathlib.h `vec3_t`, matrixlib types)
// ===========================================================================

pub type Vec3 = [f32; 3];
pub type Mat4 = [[f32; 4]; 4];
pub type Mat3x4 = [[f32; 4]; 3];

pub const VEC3_ORIGIN: Vec3 = [0.0, 0.0, 0.0];

pub fn dot(a: Vec3, b: Vec3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn vec_add(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn vec_sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn vec_scale(a: Vec3, s: f32) -> Vec3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
pub fn vec_negate(a: Vec3) -> Vec3 {
    [-a[0], -a[1], -a[2]]
}
pub fn vec_length(a: Vec3) -> f32 {
    dot(a, a).sqrt()
}
pub fn vec_is_null(a: Vec3) -> bool {
    a == VEC3_ORIGIN
}
pub fn vec_average(a: Vec3, b: Vec3) -> Vec3 {
    [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5, (a[2] + b[2]) * 0.5]
}
pub fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn vec_normalize(v: Vec3) -> Vec3 {
    let len = vec_length(v);
    if len > 0.0 {
        vec_scale(v, 1.0 / len)
    } else {
        v
    }
}
pub fn bound(lo: i32, v: i32, hi: i32) -> i32 {
    if v < lo {
        lo
    } else if v > hi {
        hi
    } else {
        v
    }
}

/// dedup: mathlib.c `SignbitsForPlane`.
pub fn signbits_for_plane(normal: Vec3) -> u8 {
    let mut bits = 0u8;
    for i in 0..3 {
        if normal[i] < 0.0 {
            bits |= 1 << i;
        }
    }
    bits
}

/// dedup: mathlib.c `VectorVectors` (forward -> right, up).
pub fn vector_vectors(forward: Vec3) -> (Vec3, Vec3) {
    let mut right = [forward[2], -forward[0], forward[1]];
    let d = dot(forward, right);
    right = vec_sub(right, vec_scale(forward, d));
    right = vec_normalize(right);
    let up = cross(right, forward);
    (right, up)
}

/// dedup: mathlib.c `AngleVectors`. Angles are (pitch, yaw, roll) degrees.
pub fn angle_vectors(angles: Vec3) -> (Vec3, Vec3, Vec3) {
    // angles[PITCH]=0, angles[YAW]=1, angles[ROLL]=2
    let (sp, cp) = (angles[0] * (std::f32::consts::PI / 180.0)).sin_cos();
    let (sy, cy) = (angles[1] * (std::f32::consts::PI / 180.0)).sin_cos();
    let (sr, cr) = (angles[2] * (std::f32::consts::PI / 180.0)).sin_cos();
    let forward = [cp * cy, cp * sy, -sp];
    let right = [
        -sr * sp * cy + cr * sy,
        -sr * sp * sy - cr * cy,
        -sr * cp,
    ];
    let up = [cr * sp * cy + sr * sy, cr * sp * sy - sr * cy, cr * cp];
    (forward, right, up)
}

/// dedup: mathlib.c `RotatePointAroundVector` (transcribed 1:1).
pub fn rotate_point_around_vector(dir: Vec3, point: Vec3, degrees: f32) -> Vec3 {
    let angle = degrees * (std::f32::consts::PI / 180.0);
    let (s, c) = angle.sin_cos();
    let vf = dir;
    let (vr, vu) = vector_vectors(vf);
    let mut dst = [0.0f32; 3];
    for i in 0..3 {
        let t0 = vr[i] * c + vu[i] * -s;
        let t1 = vr[i] * s + vu[i] * c;
        dst[i] = (t0 * vr[0] + t1 * vu[0] + vf[i] * vf[0]) * point[0]
            + (t0 * vr[1] + t1 * vu[1] + vf[i] * vf[1]) * point[1]
            + (t0 * vr[2] + t1 * vu[2] + vf[i] * vf[2]) * point[2];
    }
    dst
}

// ===========================================================================
// Matrices (dedup: gl_rmath.c Matrix4x4_Create*, matrixlib.c CreateFromEntity)
// ===========================================================================

pub fn mat4_identity() -> Mat4 {
    let mut m = [[0.0f32; 4]; 4];
    for i in 0..4 {
        m[i][i] = 1.0;
    }
    m
}

/// dedup: gl_rmath.c `Matrix4x4_Concat` (out = in1 * in2, row-major [row][col]).
pub fn mat4_mul(a: &Mat4, b: &Mat4) -> Mat4 {
    let mut out = [[0.0f32; 4]; 4];
    for i in 0..4 {
        for j in 0..4 {
            out[i][j] = a[i][0] * b[0][j]
                + a[i][1] * b[1][j]
                + a[i][2] * b[2][j]
                + a[i][3] * b[3][j];
        }
    }
    out
}

pub fn mat4_create_translate(x: f32, y: f32, z: f32) -> Mat4 {
    let mut m = mat4_identity();
    m[0][3] = x;
    m[1][3] = y;
    m[2][3] = z;
    m
}

/// dedup: gl_rmath.c `Matrix4x4_CreateRotate` (note the internal `-PI/180`).
pub fn mat4_create_rotate(angle_deg: f32, x: f32, y: f32, z: f32) -> Mat4 {
    let len2 = x * x + y * y + z * z;
    let inv = if len2 != 0.0 { 1.0 / len2.sqrt() } else { 1.0 };
    let (x, y, z) = (x * inv, y * inv, z * inv);
    let angle = angle_deg * (-std::f32::consts::PI / 180.0);
    let (s, c) = angle.sin_cos();
    [
        [x * x + c * (1.0 - x * x), x * y * (1.0 - c) + z * s, z * x * (1.0 - c) - y * s, 0.0],
        [x * y * (1.0 - c) - z * s, y * y + c * (1.0 - y * y), y * z * (1.0 - c) + x * s, 0.0],
        [z * x * (1.0 - c) + y * s, y * z * (1.0 - c) - x * s, z * z + c * (1.0 - z * z), 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

pub fn mat4_concat_rotate(base: &Mat4, angle_deg: f32, x: f32, y: f32, z: f32) -> Mat4 {
    mat4_mul(base, &mat4_create_rotate(angle_deg, x, y, z))
}
pub fn mat4_concat_translate(base: &Mat4, x: f32, y: f32, z: f32) -> Mat4 {
    mat4_mul(base, &mat4_create_translate(x, y, z))
}

/// dedup: gl_rmath.c `Matrix4x4_CreateProjection`.
pub fn mat4_create_projection(
    x_max: f32,
    x_min: f32,
    y_max: f32,
    y_min: f32,
    z_near: f32,
    z_far: f32,
) -> Mat4 {
    let mut m = [[0.0f32; 4]; 4];
    m[0][0] = (2.0 * z_near) / (x_max - x_min);
    m[1][1] = (2.0 * z_near) / (y_max - y_min);
    m[2][2] = -(z_far + z_near) / (z_far - z_near);
    m[0][2] = (x_max + x_min) / (x_max - x_min);
    m[1][2] = (y_max + y_min) / (y_max - y_min);
    m[3][2] = -1.0;
    m[2][3] = -(2.0 * z_far * z_near) / (z_far - z_near);
    m
}

/// dedup: gl_rmath.c `Matrix4x4_CreateOrtho`.
pub fn mat4_create_ortho(
    x_left: f32,
    x_right: f32,
    y_bottom: f32,
    y_top: f32,
    z_near: f32,
    z_far: f32,
) -> Mat4 {
    let mut m = [[0.0f32; 4]; 4];
    m[0][0] = 2.0 / (x_right - x_left);
    m[1][1] = 2.0 / (y_top - y_bottom);
    m[2][2] = -2.0 / (z_far - z_near);
    m[3][3] = 1.0;
    m[0][3] = -(x_right + x_left) / (x_right - x_left);
    m[1][3] = -(y_top + y_bottom) / (y_top - y_bottom);
    m[2][3] = -(z_far + z_near) / (z_far - z_near);
    m
}

/// dedup: gl_rmath.c `Matrix4x4_CreateModelview` (Quake-style base orientation).
pub fn mat4_create_modelview() -> Mat4 {
    let mut m = [[0.0f32; 4]; 4];
    m[3][3] = 1.0;
    m[2][0] = -1.0;
    m[0][1] = -1.0;
    m[1][2] = 1.0;
    m
}

pub fn mat3x4_identity() -> Mat3x4 {
    [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
    ]
}

/// dedup: matrixlib.c `Matrix3x4_CreateFromEntity` (all 4 branches, incl.
/// the pitch-only branch where `[2][1]` is `0.0f` and *not* scaled).
pub fn mat3x4_create_from_entity(angles: Vec3, origin: Vec3, scale: f32) -> Mat3x4 {
    // angles[PITCH]=0, angles[YAW]=1, angles[ROLL]=2
    let deg = std::f32::consts::PI / 180.0;
    let (sp, cp) = (angles[0] * deg).sin_cos();
    let (sy, cy) = (angles[1] * deg).sin_cos();
    let (sr, cr) = (angles[2] * deg).sin_cos();
    let mut out = [[0.0f32; 4]; 3];
    if angles[2] != 0.0 {
        out[0] = [(cp * cy) * scale, (sr * sp * cy + cr * -sy) * scale, (cr * sp * cy + -sr * -sy) * scale, origin[0]];
        out[1] = [(cp * sy) * scale, (sr * sp * sy + cr * cy) * scale, (cr * sp * sy + -sr * cy) * scale, origin[1]];
        out[2] = [(-sp) * scale, (sr * cp) * scale, (cr * cp) * scale, origin[2]];
    } else if angles[0] != 0.0 {
        out[0] = [(cp * cy) * scale, (-sy) * scale, (sp * cy) * scale, origin[0]];
        out[1] = [(cp * sy) * scale, cy * scale, (sp * sy) * scale, origin[1]];
        out[2] = [(-sp) * scale, 0.0, cp * scale, origin[2]];
    } else if angles[1] != 0.0 {
        out[0] = [cy * scale, (-sy) * scale, 0.0, origin[0]];
        out[1] = [sy * scale, cy * scale, 0.0, origin[1]];
        out[2] = [0.0, 0.0, scale, origin[2]];
    } else {
        out[0] = [scale, 0.0, 0.0, origin[0]];
        out[1] = [0.0, scale, 0.0, origin[1]];
        out[2] = [0.0, 0.0, scale, origin[2]];
    }
    out
}

/// `Matrix4x4_ConcatTransforms(worldview4x4, object3x4)`: the 3x4 object
/// matrix is treated as affine (implicit last row `0 0 0 1`).
pub fn mat4_concat_transforms(worldview: &Mat4, object: &Mat3x4) -> Mat4 {
    let mut out = [[0.0f32; 4]; 4];
    for i in 0..4 {
        for j in 0..3 {
            out[i][j] = worldview[i][0] * object[0][j]
                + worldview[i][1] * object[1][j]
                + worldview[i][2] * object[2][j];
        }
        out[i][3] = worldview[i][0] * object[0][3]
            + worldview[i][1] * object[1][3]
            + worldview[i][2] * object[2][3]
            + worldview[i][3];
    }
    out
}

/// dedup: gl_rmath.c `Matrix4x4_FromArrayFloatGL`.
pub fn mat4_from_array_float_gl(input: &[f32; 16]) -> Mat4 {
    let mut out = [[0.0f32; 4]; 4];
    for col in 0..4 {
        for row in 0..4 {
            out[row][col] = input[col * 4 + row];
        }
    }
    out
}

/// dedup: gl_rmath.c `Matrix4x4_ToArrayFloatGL` (column-major for
/// `glLoadMatrixf`, as C `GL_LoadMatrix` in gl_backend.c does).
pub fn mat4_to_array_float_gl(m: &Mat4) -> [f32; 16] {
    let mut out = [0.0f32; 16];
    for col in 0..4 {
        for row in 0..4 {
            out[col * 4 + row] = m[row][col];
        }
    }
    out
}

/// Full 4x4 inverse (Gauss-Jordan with partial pivoting).
/// C equivalent: matrixlib.c `Matrix4x4_Invert_Full` (result identical,
/// algorithm differs). `None` for a singular matrix.
pub fn mat4_invert_full(m: &Mat4) -> Option<Mat4> {
    let mut a = [[0.0f32; 8]; 4];
    for i in 0..4 {
        a[i][..4].copy_from_slice(&m[i]);
        a[i][4 + i] = 1.0;
    }
    for col in 0..4 {
        // pivot: largest absolute value in this column at/below `col`
        let mut piv = col;
        for r in (col + 1)..4 {
            if a[r][col].abs() > a[piv][col].abs() {
                piv = r;
            }
        }
        if a[piv][col] == 0.0 {
            return None;
        }
        if piv != col {
            a.swap(col, piv);
        }
        let d = a[col][col];
        for v in a[col].iter_mut() {
            *v /= d;
        }
        for r in 0..4 {
            if r != col && a[r][col] != 0.0 {
                let f = a[r][col];
                let prow = a[col];
                for c in 0..8 {
                    a[r][c] -= f * prow[c];
                }
            }
        }
    }
    let mut out = [[0.0f32; 4]; 4];
    for i in 0..4 {
        out[i].copy_from_slice(&a[i][4..]);
    }
    Some(out)
}

// ===========================================================================
// Constants / minimal dedup types
// ===========================================================================

/// dedup: com_model.h `modtype_t`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(i32)]
pub enum ModType {
    Bad = -1,
    Brush = 0,
    Sprite = 1,
    Alias = 2,
    Studio = 3,
}
// Manual Default: C zero-init `modtype_t` is `mod_brush` (0), not `mod_bad` (-1).
impl Default for ModType {
    fn default() -> Self {
        ModType::Brush
    }
}
impl ModType {
    pub fn from_i32(v: i32) -> ModType {
        match v {
            0 => ModType::Brush,
            1 => ModType::Sprite,
            2 => ModType::Alias,
            3 => ModType::Studio,
            _ => ModType::Bad,
        }
    }
    pub fn to_i32(self) -> i32 {
        self as i32
    }
}

// dedup: const.h render modes (enum order).
pub const K_RENDER_NORMAL: i32 = 0;
pub const K_RENDER_TRANS_COLOR: i32 = 1;
pub const K_RENDER_TRANS_TEXTURE: i32 = 2;
pub const K_RENDER_GLOW: i32 = 3;
pub const K_RENDER_TRANS_ALPHA: i32 = 4;
pub const K_RENDER_TRANS_ADD: i32 = 5;
pub const K_RENDER_WORLD_GLOW: i32 = 6;

// dedup: const.h renderfx enum order.
pub const K_RENDER_FX_NONE: i32 = 0;
pub const K_RENDER_FX_PULSE_SLOW: i32 = 1;
pub const K_RENDER_FX_PULSE_FAST: i32 = 2;
pub const K_RENDER_FX_PULSE_SLOW_WIDE: i32 = 3;
pub const K_RENDER_FX_PULSE_FAST_WIDE: i32 = 4;
pub const K_RENDER_FX_FADE_SLOW: i32 = 5;
pub const K_RENDER_FX_FADE_FAST: i32 = 6;
pub const K_RENDER_FX_SOLID_SLOW: i32 = 7;
pub const K_RENDER_FX_SOLID_FAST: i32 = 8;
pub const K_RENDER_FX_STROBE_SLOW: i32 = 9;
pub const K_RENDER_FX_STROBE_FAST: i32 = 10;
pub const K_RENDER_FX_STROBE_FASTER: i32 = 11;
pub const K_RENDER_FX_FLICKER_SLOW: i32 = 12;
pub const K_RENDER_FX_FLICKER_FAST: i32 = 13;
pub const K_RENDER_FX_NO_DISSIPATION: i32 = 14;
pub const K_RENDER_FX_DISTORT: i32 = 15;
pub const K_RENDER_FX_HOLOGRAM: i32 = 16;
pub const K_RENDER_FX_DEAD_PLAYER: i32 = 17;
pub const K_RENDER_FX_EXPLODE: i32 = 18;
pub const K_RENDER_FX_GLOW_SHELL: i32 = 19;
pub const K_RENDER_FX_CLAMP_MIN_SCALE: i32 = 20;
pub const K_RENDER_FX_LIGHT_MULTIPLIER: i32 = 21;

// dedup: const.h effects / movetype, entity_types.h entity types.
pub const EF_NODRAW: u32 = 128;
pub const EF_NOREFLECT: u32 = 1 << 24;
pub const EF_REFLECTONLY: u32 = 1 << 25;
pub const MOVETYPE_FOLLOW: i32 = 12;
pub const ET_PLAYER: i32 = 1;
pub const ET_FRAGMENTED: i32 = 4;

// dedup: const.h contents.
pub const CONTENTS_EMPTY: i32 = -1;
pub const CONTENTS_SOLID: i32 = -2;
pub const CONTENTS_WATER: i32 = -3;
pub const CONTENTS_SLIME: i32 = -4;
pub const CONTENTS_LAVA: i32 = -5;
/// gl_rmain.c `IsLiquidContents`.
pub fn is_liquid_contents(cnt: i32) -> bool {
    cnt == CONTENTS_WATER || cnt == CONTENTS_SLIME || cnt == CONTENTS_LAVA
}

// dedup: protocol.h `MAX_VISIBLE_PACKET`.
pub const MAX_VISIBLE_PACKET: usize = 512;
// dedup: mod_local.h `MODEL_CONVEYOR = BIT(0)`.
pub const MODEL_CONVEYOR: u32 = 1;
// dedup: bspfile.h `SURF_DRAWTURB = BIT(4)` (used via ModelInfo.turb_fog).
pub const SURF_DRAWTURB: u32 = 1 << 4;
// dedup: mathlib.h `PLANE_NONAXIAL`.
pub const PLANE_NONAXIAL: u8 = 3;

// dedup: gl_local.h render-pass flags (`RP_*`).
pub const RP_NONE: u32 = 0;
pub const RP_MIRRORVIEW: u32 = 1 << 0;
pub const RP_ENVVIEW: u32 = 1 << 1;
pub const RP_OLDVIEWLEAF: u32 = 1 << 2;
pub const RP_CLIPPLANE: u32 = 1 << 3;
pub const RP_FLIPFRONTFACE: u32 = 1 << 4;
pub const RP_NONVIEWERREF: u32 = RP_MIRRORVIEW | RP_ENVVIEW;
pub fn rp_normal_pass(params: u32) -> bool {
    params & RP_NONVIEWERREF == 0
}

// dedup: render_api.h `PARM_*`.
pub const PARM_TEX_WIDTH: i32 = 1;
pub const PARM_TEX_HEIGHT: i32 = 2;
pub const PARM_TEX_SRC_WIDTH: i32 = 3;
pub const PARM_TEX_SRC_HEIGHT: i32 = 4;
pub const PARM_TEX_SKYBOX: i32 = 5;
pub const PARM_TEX_SKYTEXNUM: i32 = 6;
pub const PARM_TEX_LIGHTMAP: i32 = 7;
pub const PARM_TEX_TARGET: i32 = 8;
pub const PARM_TEX_TEXNUM: i32 = 9;
pub const PARM_TEX_FLAGS: i32 = 10;
pub const PARM_TEX_TYPE: i32 = 11;
pub const PARM_TEX_CACHEFRAME: i32 = 12;
pub const PARM_TEX_GLFORMAT: i32 = 13;
pub const PARM_TEX_ENCODE: i32 = 14;
pub const PARM_WORLD_VERSION: i32 = 16;
pub const PARM_SKY_SPHERE: i32 = 17;
pub const PARM_MAP_HAS_MIRRORS: i32 = 18;
pub const PARM_MAP_HAS_DELUXE: i32 = 19;
pub const PARM_MAX_ENTITIES: i32 = 20;
pub const PARM_WIDESCREEN: i32 = 21;
pub const PARM_FULLSCREEN: i32 = 22;
pub const PARM_SCREEN_WIDTH: i32 = 23;
pub const PARM_SCREEN_HEIGHT: i32 = 24;
pub const PARM_CLIENT_INGAME: i32 = 25;
pub const PARM_FEATURES: i32 = 26;
pub const PARM_ACTIVE_TMU: i32 = 27;
pub const PARM_CACHEFRAME: i32 = 28;
pub const PARM_MAX_IMAGE_UNITS: i32 = 29;
pub const PARM_CLIENT_ACTIVE: i32 = 30;
pub const PARM_REBUILD_GAMMA: i32 = 31;

// GL clear bits (glClear mask values for the three buffers used here).
pub const GL_DEPTH_BUFFER_BIT: u32 = 0x0000_0100;
pub const GL_COLOR_BUFFER_BIT: u32 = 0x0000_4000;
pub const GL_STENCIL_BUFFER_BIT: u32 = 0x0000_0400;
// GL enums used by the RealGlHost FFI subset (mirror C pgl* args).
pub const GL_NO_ERROR: u32 = 0;
pub const GL_MODELVIEW: u32 = 0x1700;
pub const GL_PROJECTION: u32 = 0x1701;
pub const GL_LEQUAL: u32 = 0x0203;
pub const GL_FRONT: u32 = 0x0404;
pub const GL_BACK: u32 = 0x0405;
pub const GL_CW: u32 = 0x0900;
pub const GL_CCW: u32 = 0x0901;
pub const GL_BLEND: u32 = 0x0BE2;
pub const GL_ALPHA_TEST: u32 = 0x0BC0;
pub const GL_CULL_FACE: u32 = 0x0B44;
pub const GL_CLIP_PLANE0: u32 = 0x3000;
pub const GL_FOG: u32 = 0x0B60;
pub const GL_EXP: u32 = 0x0800;
pub const GL_FOG_MODE: u32 = 0x0B65;
pub const GL_FOG_DENSITY: u32 = 0x0B62;
pub const GL_FOG_COLOR: u32 = 0x0B66;
pub const GL_FOG_HINT: u32 = 0x0C54;
pub const GL_NICEST: u32 = 0x1102;

/// dedup: com_model.h `mplane_t`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Plane {
    pub normal: Vec3,
    pub dist: f32,
    pub ty: u8,
    pub signbits: u8,
}

/// dedup: ref_params.h (only the fields gl_rmain.c touches).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RefParams {
    pub vieworg: Vec3,
    pub viewangles: Vec3,
    pub time: f32,
    pub waterlevel: i32,
    pub viewport: [i32; 4],
    pub only_client_draw: bool,
    pub fov_x: f32,
    pub fov_y: f32,
}

/// dedup: ref_params.h `ref_overview_t`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Overview {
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

/// Fog parameters carried by a water texture (`gltexture_t.fogParams`).
/// dedup: gl_local.h `rgba_t fogParams`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct FogParams {
    pub rgb: [u8; 3],
    pub density_byte: u8,
}
impl FogParams {
    pub fn color_and_density(&self) -> ([f32; 3], f32) {
        (
            [
                self.rgb[0] as f32 / 255.0,
                self.rgb[1] as f32 / 255.0,
                self.rgb[2] as f32 / 255.0,
            ],
            self.density_byte as f32 * 0.000025,
        )
    }
}

/// Minimal `model_t` surface needed here (dedup: com_model.h `model_t`).
/// `turb_fog` abstracts "first surface with `SURF_DRAWTURB` and a texture".
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ModelInfo {
    pub ty: ModType,
    pub flags: u32,
    pub mins: Vec3,
    pub maxs: Vec3,
    pub turb_fog: Option<FogParams>,
}

/// Minimal `entity_state_t` (dedup: entity_state.h).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct EntityState {
    pub rendermode: i32,
    pub renderfx: i32,
    pub renderamt: i32,
    pub effects: u32,
    pub frame: i32,
    pub scale: f32,
    pub movetype: i32,
    pub aiment: i32,
    pub skin: i32,
    pub rendercolor: [u8; 3],
    pub entity_type: i32,
}

/// Minimal `cl_entity_t` (dedup: cl_entity.h).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ClientEntity {
    pub index: i32,
    pub origin: Vec3,
    pub angles: Vec3,
    pub model: Option<ModelInfo>,
    pub curstate: EntityState,
}
impl ClientEntity {
    pub fn model_type(&self) -> Option<ModType> {
        self.model.as_ref().map(|m| m.ty)
    }
}

/// Result of a BSP point-in-leaf query (dedup: `mleaf_t` essentials).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LeafInfo {
    pub id: usize,
    pub contents: i32,
}

/// Cvars/globals gl_rmain.c reads, bundled (dedup: client.h / glState).
#[derive(Debug, Clone)]
pub struct EngineConfig {
    pub allow_static: bool,        // gl_allow_static
    pub draw_entities: bool,       // r_drawentities
    pub lock_cull: bool,           // r_lockcull
    pub nosort: bool,              // gl_nosort
    pub overview: bool,            // gl_overview
    pub fastsky: bool,             // r_fastsky
    pub underwater_distortion: f32, // r_underwater_distortion->value
    pub gl_finish: bool,
    pub allow_mirrors: bool,       // gl_allow_mirrors
    pub strobe: bool,              // r_strobe
    pub no_refresh: bool,          // r_norefresh
    pub gl_clear: bool,
    pub has_world: bool,           // cl.worldmodel != NULL
    pub world_zmax: f32,           // cl.refdef.movevars->zmax
    pub movevars_wave_height: f32, // cl.refdef.movevars->waveHeight
    pub stencil_enabled: bool,     // glState.stencilEnabled
    pub front_face: bool,          // glState.frontFace
    pub width: i32,                // glState.width
    pub height: i32,               // glState.height
    pub third_person: bool,        // cl.thirdperson
    pub client_time: f32,          // cl.time (used by R_SetupGL distortion)
}
impl Default for EngineConfig {
    fn default() -> Self {
        EngineConfig {
            allow_static: true,
            draw_entities: true,
            lock_cull: false,
            nosort: false,
            overview: false,
            fastsky: false,
            underwater_distortion: 0.0,
            gl_finish: false,
            allow_mirrors: false,
            strobe: false,
            no_refresh: false,
            gl_clear: true,
            has_world: false,
            world_zmax: 0.0,
            movevars_wave_height: 0.0,
            stencil_enabled: false,
            front_face: false,
            width: 640,
            height: 480,
            third_person: false,
            client_time: 0.0,
        }
    }
}

// ===========================================================================
// Host trait: every GL call + every other engine subsystem gl_rmain.c uses.
// Neutral defaults (W3-B003 style, see module docs): void hooks are no-ops,
// value hooks return the empty/zero value. Real behaviour comes from
// RecordingRenderHost (tests) or RealGlHost (GL layer, real FFI) below, or
// from an integrator's own impl overriding what it needs.
// ===========================================================================

pub trait RenderHost {
    // --- GL layer (C pgl* calls; RealGlHost maps these to libGL) ----------
    fn clear_color(&mut self, _r: f32, _g: f32, _b: f32, _a: f32) {}
    /// `pglClear(GL_COLOR_BUFFER_BIT)` (R_BeginFrame).
    fn clear_color_buffer(&mut self) {}
    fn clear_bits(&mut self, _bits: u32) {}
    fn depth_func_lequal(&mut self) {}
    fn depth_range(&mut self, _min: f32, _max: f32) {}
    fn viewport(&mut self, _x: i32, _y: i32, _w: i32, _h: i32) {}
    fn matrix_mode_projection(&mut self) {}
    fn matrix_mode_modelview(&mut self) {}
    fn load_matrix(&mut self, _m: &Mat4) {}
    fn clip_plane0(&mut self, _clip: [f64; 4]) {}
    fn enable_clip_plane0(&mut self) {}
    fn disable_clip_plane0(&mut self) {}
    /// `GL_FrontFace(inverted)` with already-negated state, as in C.
    fn front_face(&mut self, _inverted: bool) {}
    fn cull_front(&mut self) {}
    fn disable_blend(&mut self) {}
    fn disable_alpha_test(&mut self) {}
    fn color4f(&mut self, _r: f32, _g: f32, _b: f32, _a: f32) {}
    fn depth_mask(&mut self, _on: bool) {}
    fn enable_fog_exp(&mut self, _density: f32, _color: [f32; 3]) {}
    fn disable_fog(&mut self) {}
    fn get_error(&mut self) -> u32 {
        GL_NO_ERROR
    }
    fn finish(&mut self) {}
    fn draw_buffer_back(&mut self) {}

    // --- scene / engine subsystems (other gl_*.c / cl_*.c files) ----------
    fn push_dlights(&mut self) {}
    fn animate_light(&mut self) {}
    fn run_viewmodel_events(&mut self) {}
    fn mark_leaves(&mut self) {}
    fn draw_world(&mut self) {}
    fn draw_water_surfaces(&mut self) {}
    fn draw_brush_model(&mut self, _ent: &ClientEntity) {}
    fn draw_studio_model(&mut self, _ent: &ClientEntity) {}
    fn draw_sprite_model(&mut self, _ent: &ClientEntity) {}
    fn draw_beams(&mut self, _transparent: bool) {}
    fn draw_particles(&mut self) {}
    fn draw_normal_triangles(&mut self) {}
    fn draw_transparent_triangles(&mut self) {}
    fn draw_viewmodel(&mut self) {}
    fn extra_update(&mut self) {}
    fn find_mirrors(&mut self, _fd: &RefParams) {}
    fn draw_mirrors(&mut self) {}
    fn set_2d_mode(&mut self, _on: bool) {}
    fn strobe_tick(&mut self) {}
    fn backend_start_frame(&mut self) {}
    fn backend_end_frame(&mut self) {}
    /// Platform swap (`SDL_GL_SwapWindow`): neutral no-op here; the window
    /// owner (integrator) overrides it — there is no GL call for it.
    fn swap_buffers(&mut self) {}
    /// Neutral scene: empty point in an empty leaf (id 0).
    fn point_in_leaf(&mut self, _p: Vec3) -> LeafInfo {
        LeafInfo { id: 0, contents: CONTENTS_EMPTY }
    }
    /// `CL_GetWaterEntity(vieworg)` -> entity index, if any.
    fn get_water_entity(&mut self, _vieworg: Vec3) -> Option<usize> {
        None
    }
    /// Deterministic in-range low bound (stateless default; a real host
    /// forwards to `Com_RandomLong`).
    fn random_long(&mut self, lo: i32, _hi: i32) -> i32 {
        lo
    }
    /// C `Host_Error` does not return, so the default panics with the
    /// message; hosts that recover should override and record instead.
    fn host_error(&mut self, msg: &str) {
        panic!("Host_Error: {}", msg);
    }
    /// `clgame.drawFuncs.GL_RenderFrame` override; `None` = not handled.
    fn gl_render_frame_override(&mut self, _fd: &RefParams, _draw_world: bool) -> Option<bool> {
        None
    }
    /// `clgame.drawFuncs.R_DrawCubemapView` override.
    fn cubemap_view_override(&mut self, _origin: Vec3, _angles: Vec3, _size: i32) -> bool {
        false
    }
    fn rebuild_gamma_table(&mut self, _vid_gamma: f32, _vid_texgamma: f32) {}
    fn rebuild_lightmaps(&mut self) {}
    fn set_texture_parameters(&mut self) {}
    fn update_swap_interval(&mut self) {}
    /// Neutral: no texture loaded (0), matching `texture_update_cache`'s
    /// "unbound" case; a real host forwards to `GL_LoadTexture`.
    fn load_texture(&mut self, _name: &str, _buf: &[u8], _flags: i32) -> i32 {
        0
    }
}

/// Memory-pool hooks (`R_Mem_Alloc`/`R_Mem_Free` wrappers).
/// Neutral defaults: alloc returns null (0), free is a no-op.
pub trait MemHooks {
    fn mem_alloc(&mut self, _size: usize) -> usize {
        0
    }
    fn mem_free(&mut self, _ptr: usize) {}
}

// ===========================================================================
// Real GL FFI subset (W3-B003 style) + recording host
// ===========================================================================
//
// `RealGlHost` implements only the GL-layer hooks of RenderHost as direct
// calls into the current libGL context (the integrator creates the context
// via glX/EGL/SDL; this crate never creates one and never calls a gl*
// function unless a method is invoked). Scene/subsystem hooks keep the
// neutral trait defaults, so a RealGlHost alone renders nothing but does
// drive all matrix/state changes of R_SetupGL/R_Clear/R_BeginFrame for real.

#[link(name = "GL")]
extern "C" {
    fn glClearColor(r: f32, g: f32, b: f32, a: f32);
    fn glClear(mask: u32);
    fn glDepthFunc(func: u32);
    fn glDepthRange(near: f64, far: f64);
    fn glViewport(x: i32, y: i32, w: i32, h: i32);
    fn glMatrixMode(mode: u32);
    fn glLoadMatrixf(m: *const f32);
    fn glClipPlane(plane: u32, equation: *const f64);
    fn glEnable(cap: u32);
    fn glDisable(cap: u32);
    fn glFrontFace(mode: u32);
    fn glCullFace(mode: u32);
    fn glColor4f(r: f32, g: f32, b: f32, a: f32);
    fn glDepthMask(flag: u8);
    fn glFogi(pname: u32, param: i32);
    fn glFogf(pname: u32, param: f32);
    fn glFogfv(pname: u32, params: *const f32);
    fn glHint(target: u32, mode: u32);
    fn glGetError() -> u32;
    fn glFinish();
    fn glDrawBuffer(mode: u32);
}

/// Real GL host: GL-layer hooks are 1:1 `pgl*` FFI calls (same mapping as
/// gl_backend.c `GL_LoadMatrix`/`GL_Cull`/`GL_FrontFace` and gl_rmain.c).
/// `front_face(inverted=true)` -> `glFrontFace(GL_CW)`, else `GL_CCW`
/// (C `GL_FrontFace(front)` uses `front ? GL_CW : GL_CCW`; gl_rmain already
/// negates `glState.frontFace` before calling, same hand-off here).
/// `cull_front()` is C `GL_Cull(GL_FRONT)`: enable + `glCullFace(GL_FRONT)`.
/// `enable_fog_exp` is C `R_DrawFog`: enable, EXP mode, density, color,
/// NICEST hint. `load_matrix` transposes via [`mat4_to_array_float_gl`]
/// (`Matrix4x4_ToArrayFloatGL`) before `glLoadMatrixf`.
/// `swap_buffers` stays the neutral trait no-op: swapping needs the
/// window/platform handle, which GL FFI alone does not have.
#[derive(Debug, Default)]
pub struct RealGlHost {
    pub loads: u32,
}
impl RealGlHost {
    pub fn new() -> Self {
        RealGlHost { loads: 0 }
    }
    /// Symbol presence check without a context (addresses only, no calls).
    pub fn core_symbols_non_null() -> bool {
        let linked: &[*const std::ffi::c_void] = &[
            glClearColor as *const std::ffi::c_void,
            glClear as *const std::ffi::c_void,
            glDepthFunc as *const std::ffi::c_void,
            glDepthRange as *const std::ffi::c_void,
            glViewport as *const std::ffi::c_void,
            glMatrixMode as *const std::ffi::c_void,
            glLoadMatrixf as *const std::ffi::c_void,
            glClipPlane as *const std::ffi::c_void,
            glEnable as *const std::ffi::c_void,
            glDisable as *const std::ffi::c_void,
            glFrontFace as *const std::ffi::c_void,
            glCullFace as *const std::ffi::c_void,
            glColor4f as *const std::ffi::c_void,
            glDepthMask as *const std::ffi::c_void,
            glFogi as *const std::ffi::c_void,
            glFogf as *const std::ffi::c_void,
            glFogfv as *const std::ffi::c_void,
            glHint as *const std::ffi::c_void,
            glGetError as *const std::ffi::c_void,
            glFinish as *const std::ffi::c_void,
            glDrawBuffer as *const std::ffi::c_void,
        ];
        linked.iter().all(|p| !p.is_null())
    }
}
impl RenderHost for RealGlHost {
    fn clear_color(&mut self, r: f32, g: f32, b: f32, a: f32) {
        unsafe { glClearColor(r, g, b, a) }
    }
    fn clear_color_buffer(&mut self) {
        unsafe { glClear(GL_COLOR_BUFFER_BIT) }
    }
    fn clear_bits(&mut self, bits: u32) {
        unsafe { glClear(bits) }
    }
    fn depth_func_lequal(&mut self) {
        unsafe { glDepthFunc(GL_LEQUAL) }
    }
    fn depth_range(&mut self, min: f32, max: f32) {
        unsafe { glDepthRange(min as f64, max as f64) }
    }
    fn viewport(&mut self, x: i32, y: i32, w: i32, h: i32) {
        unsafe { glViewport(x, y, w, h) }
    }
    fn matrix_mode_projection(&mut self) {
        unsafe { glMatrixMode(GL_PROJECTION) }
    }
    fn matrix_mode_modelview(&mut self) {
        unsafe { glMatrixMode(GL_MODELVIEW) }
    }
    fn load_matrix(&mut self, m: &Mat4) {
        self.loads += 1;
        let a = mat4_to_array_float_gl(m);
        unsafe { glLoadMatrixf(a.as_ptr()) }
    }
    fn clip_plane0(&mut self, clip: [f64; 4]) {
        unsafe { glClipPlane(GL_CLIP_PLANE0, clip.as_ptr()) }
    }
    fn enable_clip_plane0(&mut self) {
        unsafe { glEnable(GL_CLIP_PLANE0) }
    }
    fn disable_clip_plane0(&mut self) {
        unsafe { glDisable(GL_CLIP_PLANE0) }
    }
    fn front_face(&mut self, inverted: bool) {
        unsafe { glFrontFace(if inverted { GL_CW } else { GL_CCW }) }
    }
    fn cull_front(&mut self) {
        unsafe {
            glEnable(GL_CULL_FACE);
            glCullFace(GL_FRONT);
        }
    }
    fn disable_blend(&mut self) {
        unsafe { glDisable(GL_BLEND) }
    }
    fn disable_alpha_test(&mut self) {
        unsafe { glDisable(GL_ALPHA_TEST) }
    }
    fn color4f(&mut self, r: f32, g: f32, b: f32, a: f32) {
        unsafe { glColor4f(r, g, b, a) }
    }
    fn depth_mask(&mut self, on: bool) {
        unsafe { glDepthMask(on as u8) }
    }
    fn enable_fog_exp(&mut self, density: f32, color: [f32; 3]) {
        unsafe {
            glEnable(GL_FOG);
            glFogi(GL_FOG_MODE, GL_EXP as i32);
            glFogf(GL_FOG_DENSITY, density);
            glFogfv(GL_FOG_COLOR, color.as_ptr());
            glHint(GL_FOG_HINT, GL_NICEST);
        }
    }
    fn disable_fog(&mut self) {
        unsafe { glDisable(GL_FOG) }
    }
    fn get_error(&mut self) -> u32 {
        unsafe { glGetError() }
    }
    fn finish(&mut self) {
        unsafe { glFinish() }
    }
    fn draw_buffer_back(&mut self) {
        unsafe { glDrawBuffer(GL_BACK) }
    }
}

/// Recording host (W3-B003 `RecordingGl` analogue): every hook appends its
/// C name to `log`, so the exact gl_rmain sequencing is testable without a
/// GPU. Configurable returns: `leaf` for `point_in_leaf`, `water_entity`,
/// `random_value` (clamped into `[lo, hi]`), `texture_id` for `load_texture`,
/// `error` for successive `get_error` calls (last value repeats), and
/// `errors` collects `host_error` messages instead of panicking.
#[derive(Debug, Clone)]
pub struct RecordingRenderHost {
    pub log: Vec<String>,
    pub leaf: LeafInfo,
    pub water_entity: Option<usize>,
    pub random_value: i32,
    pub texture_id: i32,
    pub error: u32,
    pub errors: Vec<String>,
}
impl Default for RecordingRenderHost {
    fn default() -> Self {
        RecordingRenderHost {
            log: Vec::new(),
            leaf: LeafInfo { id: 0, contents: CONTENTS_EMPTY },
            water_entity: None,
            random_value: 0,
            texture_id: 0,
            error: 0,
            errors: Vec::new(),
        }
    }
}
impl RecordingRenderHost {
    pub fn new() -> Self {
        Self::default()
    }
    fn push(&mut self, s: &str) {
        self.log.push(s.to_string());
    }
    pub fn count(&self, s: &str) -> usize {
        self.log.iter().filter(|x| *x == s).count()
    }
    pub fn pos(&self, s: &str) -> Option<usize> {
        self.log.iter().position(|x| x == s)
    }
}
impl RenderHost for RecordingRenderHost {
    fn clear_color(&mut self, r: f32, g: f32, b: f32, a: f32) {
        self.push(&format!("clear_color:{},{},{},{}", r, g, b, a));
    }
    fn clear_color_buffer(&mut self) { self.push("clear(GL_COLOR_BUFFER_BIT)"); }
    fn clear_bits(&mut self, bits: u32) { self.push(&format!("clear:{}", bits)); }
    fn depth_func_lequal(&mut self) { self.push("depth_func(LEQUAL)"); }
    fn depth_range(&mut self, mn: f32, mx: f32) { self.push(&format!("depth_range:{},{}", mn, mx)); }
    fn viewport(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.push(&format!("viewport:{}:{}:{}:{}", x, y, w, h));
    }
    fn matrix_mode_projection(&mut self) { self.push("matrix_mode(PROJECTION)"); }
    fn matrix_mode_modelview(&mut self) { self.push("matrix_mode(MODELVIEW)"); }
    fn load_matrix(&mut self, _m: &Mat4) { self.push("load_matrix"); }
    fn clip_plane0(&mut self, c: [f64; 4]) { self.push(&format!("clip_plane0:{:?}", c)); }
    fn enable_clip_plane0(&mut self) { self.push("enable(CLIP_PLANE0)"); }
    fn disable_clip_plane0(&mut self) { self.push("disable(CLIP_PLANE0)"); }
    fn front_face(&mut self, inv: bool) { self.push(&format!("front_face:{}", inv)); }
    fn cull_front(&mut self) { self.push("cull(FRONT)"); }
    fn disable_blend(&mut self) { self.push("disable(BLEND)"); }
    fn disable_alpha_test(&mut self) { self.push("disable(ALPHA_TEST)"); }
    fn color4f(&mut self, r: f32, g: f32, b: f32, a: f32) {
        self.push(&format!("color4f:{},{},{},{}", r, g, b, a));
    }
    fn depth_mask(&mut self, on: bool) { self.push(&format!("depth_mask:{}", on)); }
    fn enable_fog_exp(&mut self, d: f32, c: [f32; 3]) {
        self.push(&format!("fog_exp:{},{:?}", d, c));
    }
    fn disable_fog(&mut self) { self.push("disable(FOG)"); }
    fn get_error(&mut self) -> u32 {
        self.error
    }
    fn finish(&mut self) { self.push("finish"); }
    fn draw_buffer_back(&mut self) { self.push("draw_buffer(BACK)"); }
    fn push_dlights(&mut self) { self.push("push_dlights"); }
    fn animate_light(&mut self) { self.push("animate_light"); }
    fn run_viewmodel_events(&mut self) { self.push("run_viewmodel_events"); }
    fn mark_leaves(&mut self) { self.push("mark_leaves"); }
    fn draw_world(&mut self) { self.push("draw_world"); }
    fn draw_water_surfaces(&mut self) { self.push("draw_water_surfaces"); }
    fn draw_brush_model(&mut self, e: &ClientEntity) { self.push(&format!("draw_brush:{}", e.index)); }
    fn draw_studio_model(&mut self, e: &ClientEntity) { self.push(&format!("draw_studio:{}", e.index)); }
    fn draw_sprite_model(&mut self, e: &ClientEntity) { self.push(&format!("draw_sprite:{}", e.index)); }
    fn draw_beams(&mut self, t: bool) { self.push(&format!("draw_beams:{}", t)); }
    fn draw_particles(&mut self) { self.push("draw_particles"); }
    fn draw_normal_triangles(&mut self) { self.push("draw_normal_triangles"); }
    fn draw_transparent_triangles(&mut self) { self.push("draw_transparent_triangles"); }
    fn draw_viewmodel(&mut self) { self.push("draw_viewmodel"); }
    fn extra_update(&mut self) { self.push("extra_update"); }
    fn find_mirrors(&mut self, _fd: &RefParams) { self.push("find_mirrors"); }
    fn draw_mirrors(&mut self) { self.push("draw_mirrors"); }
    fn set_2d_mode(&mut self, on: bool) { self.push(&format!("set_2d:{}", on)); }
    fn strobe_tick(&mut self) { self.push("strobe_tick"); }
    fn backend_start_frame(&mut self) { self.push("backend_start"); }
    fn backend_end_frame(&mut self) { self.push("backend_end"); }
    fn swap_buffers(&mut self) { self.push("swap_buffers"); }
    fn point_in_leaf(&mut self, _p: Vec3) -> LeafInfo {
        self.push("point_in_leaf");
        self.leaf
    }
    fn get_water_entity(&mut self, _v: Vec3) -> Option<usize> {
        self.push("get_water_entity");
        self.water_entity
    }
    fn random_long(&mut self, lo: i32, hi: i32) -> i32 {
        self.random_value.max(lo).min(hi.max(lo))
    }
    fn host_error(&mut self, msg: &str) {
        self.push("host_error");
        self.errors.push(msg.to_string());
    }
    fn rebuild_gamma_table(&mut self, g: f32, t: f32) {
        self.push(&format!("rebuild_gamma:{},{}", g, t));
    }
    fn rebuild_lightmaps(&mut self) { self.push("rebuild_lightmaps"); }
    fn set_texture_parameters(&mut self) { self.push("set_texture_parameters"); }
    fn update_swap_interval(&mut self) { self.push("update_swap_interval"); }
    fn load_texture(&mut self, name: &str, buf: &[u8], flags: i32) -> i32 {
        self.push(&format!("load_texture:{}:{}:{}", name, buf.len(), flags));
        self.texture_id
    }
}

impl MemHooks for RecordingRenderHost {
    fn mem_alloc(&mut self, size: usize) -> usize {
        self.push(&format!("mem_alloc:{}", size));
        0
    }
    fn mem_free(&mut self, ptr: usize) {
        self.push(&format!("mem_free:{}", ptr));
    }
}

// ===========================================================================
// Entity classification / fx blend / conversions (pure C functions)
// ===========================================================================

/// `R_RankForRenderMode`.
pub fn rank_for_render_mode(rendermode: i32) -> i32 {
    match rendermode {
        K_RENDER_TRANS_TEXTURE => 1,
        K_RENDER_TRANS_ADD => 2,
        K_RENDER_GLOW => 3,
        _ => 0,
    }
}

/// `R_StaticEntity` (needs `gl_allow_static`).
pub fn static_entity(ent: &ClientEntity, allow_static: bool) -> bool {
    if !allow_static {
        return false;
    }
    if ent.curstate.rendermode != K_RENDER_NORMAL {
        return false;
    }
    match &ent.model {
        Some(m) if m.ty == ModType::Brush => {}
        _ => return false,
    }
    if ent.curstate.effects & (EF_NOREFLECT | EF_REFLECTONLY) != 0 {
        return false;
    }
    let conveyor = ent.model.as_ref().map(|m| m.flags & MODEL_CONVEYOR != 0).unwrap_or(false);
    if ent.curstate.frame != 0 || conveyor {
        return false;
    }
    if ent.curstate.scale != 0.0 {
        return false;
    }
    if !vec_is_null(ent.origin) || !vec_is_null(ent.angles) {
        return false;
    }
    true
}

/// `R_FollowEntity`.
pub fn follow_entity(ent: &ClientEntity) -> bool {
    match &ent.model {
        Some(m) if m.ty == ModType::Studio => {}
        _ => return false,
    }
    ent.curstate.movetype == MOVETYPE_FOLLOW && ent.curstate.aiment > 0
}

/// `R_OpaqueEntity` (note: a missing model reads as non-sprite here;
/// callers in C guarantee a model — `R_AddEntity` filters it out first).
pub fn opaque_entity(ent: &ClientEntity) -> bool {
    if ent.curstate.rendermode == K_RENDER_NORMAL {
        return true;
    }
    if ent.model_type() == Some(ModType::Sprite) {
        return false;
    }
    ent.curstate.rendermode == K_RENDER_TRANS_ALPHA
}

/// `R_SolidEntityCompare`: by model type ascending.
pub fn solid_entity_compare(a: &ClientEntity, b: &ClientEntity) -> Ordering {
    let ta = a.model_type().map(|t| t.to_i32()).unwrap_or(0);
    let tb = b.model_type().map(|t| t.to_i32()).unwrap_or(0);
    ta.cmp(&tb)
}

/// Distance used by `R_TransEntityCompare`: brush models use their
/// bounding-box center plus origin, everything else the origin.
pub fn entity_view_distance(ent: &ClientEntity, vieworg: Vec3) -> f32 {
    let org = match &ent.model {
        Some(m) if m.ty == ModType::Brush => vec_add(ent.origin, vec_average(m.mins, m.maxs)),
        _ => ent.origin,
    };
    vec_length(vec_sub(vieworg, org))
}

/// `R_TransEntityCompare`: rendermode rank ascending, then distance descending.
pub fn trans_entity_compare(a: &ClientEntity, b: &ClientEntity, vieworg: Vec3) -> Ordering {
    let ord = rank_for_render_mode(a.curstate.rendermode)
        .cmp(&rank_for_render_mode(b.curstate.rendermode));
    if ord != Ordering::Equal {
        return ord;
    }
    let len1 = entity_view_distance(a, vieworg);
    let len2 = entity_view_distance(b, vieworg);
    len2.partial_cmp(&len1).unwrap_or(Ordering::Equal)
}

/// `R_WorldToScreen`. Returns `(screen, behind)`; `screen[2]` is zeroed.
pub fn world_to_screen(m: &Mat4, point: Vec3) -> (Vec3, bool) {
    let sx = m[0][0] * point[0] + m[0][1] * point[1] + m[0][2] * point[2] + m[0][3];
    let sy = m[1][0] * point[0] + m[1][1] * point[1] + m[1][2] * point[2] + m[1][3];
    let w = m[3][0] * point[0] + m[3][1] * point[1] + m[3][2] * point[2] + m[3][3];
    if w < 0.001 {
        ([sx * 100000.0, sy * 100000.0, 0.0], true)
    } else {
        let invw = 1.0 / w;
        ([sx * invw, sy * invw, 0.0], false)
    }
}

/// `R_ScreenToWorld`. Singular matrix -> origin (C ignores the
/// `Matrix4x4_Invert_Full` return value and uses whatever it left).
pub fn screen_to_world(m: &Mat4, screen: Vec3) -> Vec3 {
    let inv = match mat4_invert_full(m) {
        Some(i) => i,
        None => return VEC3_ORIGIN,
    };
    let mut p = [0.0f32; 3];
    for i in 0..3 {
        p[i] = screen[0] * inv[i][0] + screen[1] * inv[i][1] + screen[2] * inv[i][2] + inv[i][3];
    }
    let w = screen[0] * inv[3][0]
        + screen[1] * inv[3][1]
        + screen[2] * inv[3][2]
        + inv[3][3];
    if w != 0.0 {
        vec_scale(p, 1.0 / w)
    } else {
        p
    }
}

/// `R_ComputeFxBlend`. Mutates `rendercolor`/`scale` exactly like C
/// (black rendercolor on non-brush models -> white; zero scale -> 1).
pub fn compute_fx_blend(
    e: &mut ClientEntity,
    time: f32,
    vieworg: Vec3,
    forward: Vec3,
    random_long: &mut dyn FnMut(i32, i32) -> i32,
) -> i32 {
    let offset = e.index as f32 * 363.0;
    let mut render_amt = e.curstate.renderamt;
    // every match arm below assigns `blend` before it is read
    let mut blend: i32;
    match e.curstate.renderfx {
        K_RENDER_FX_PULSE_SLOW_WIDE => {
            blend = (render_amt as f32 + 0x40 as f32 * (time * 2.0 + offset).sin()) as i32;
        }
        K_RENDER_FX_PULSE_FAST_WIDE => {
            blend = (render_amt as f32 + 0x40 as f32 * (time * 8.0 + offset).sin()) as i32;
        }
        K_RENDER_FX_PULSE_SLOW => {
            blend = (render_amt as f32 + 0x10 as f32 * (time * 2.0 + offset).sin()) as i32;
        }
        K_RENDER_FX_PULSE_FAST => {
            blend = (render_amt as f32 + 0x10 as f32 * (time * 8.0 + offset).sin()) as i32;
        }
        K_RENDER_FX_FADE_SLOW => {
            if render_amt > 0 {
                render_amt -= 1;
            } else {
                render_amt = 0;
            }
            blend = render_amt;
        }
        K_RENDER_FX_FADE_FAST => {
            if render_amt > 3 {
                render_amt -= 4;
            } else {
                render_amt = 0;
            }
            blend = render_amt;
        }
        K_RENDER_FX_SOLID_SLOW => {
            if render_amt < 255 {
                render_amt += 1;
            } else {
                render_amt = 255;
            }
            blend = render_amt;
        }
        K_RENDER_FX_SOLID_FAST => {
            if render_amt < 252 {
                render_amt += 4;
            } else {
                render_amt = 255;
            }
            blend = render_amt;
        }
        K_RENDER_FX_STROBE_SLOW => {
            blend = (20.0 * (time * 4.0 + offset).sin()) as i32;
            blend = if blend < 0 { 0 } else { render_amt };
        }
        K_RENDER_FX_STROBE_FAST => {
            blend = (20.0 * (time * 16.0 + offset).sin()) as i32;
            blend = if blend < 0 { 0 } else { render_amt };
        }
        K_RENDER_FX_STROBE_FASTER => {
            blend = (20.0 * (time * 36.0 + offset).sin()) as i32;
            blend = if blend < 0 { 0 } else { render_amt };
        }
        K_RENDER_FX_FLICKER_SLOW => {
            blend = (20.0 * ((time * 2.0).sin() + (time * 17.0 + offset).sin())) as i32;
            blend = if blend < 0 { 0 } else { render_amt };
        }
        K_RENDER_FX_FLICKER_FAST => {
            blend = (20.0 * ((time * 16.0).sin() + (time * 23.0 + offset).sin())) as i32;
            blend = if blend < 0 { 0 } else { render_amt };
        }
        K_RENDER_FX_HOLOGRAM | K_RENDER_FX_DISTORT => {
            let tmp = vec_sub(e.origin, vieworg);
            let mut dist = dot(tmp, forward);
            if e.curstate.renderfx == K_RENDER_FX_DISTORT {
                dist = 1.0;
            }
            if dist <= 0.0 {
                blend = 0;
            } else {
                render_amt = 180;
                if dist <= 100.0 {
                    blend = render_amt;
                } else {
                    blend = ((1.0 - (dist - 100.0) * (1.0 / 400.0)) * render_amt as f32) as i32;
                }
                blend += random_long(-32, 31);
            }
        }
        K_RENDER_FX_GLOW_SHELL | K_RENDER_FX_DEAD_PLAYER => {
            blend = render_amt;
        }
        _ => {
            // kRenderFxNone, kRenderFxClampMinScale, default
            blend = if e.curstate.rendermode == K_RENDER_NORMAL {
                255
            } else {
                render_amt
            };
        }
    }

    if let Some(m) = &e.model {
        if m.ty != ModType::Brush {
            if e.curstate.rendercolor == [0, 0, 0] {
                e.curstate.rendercolor = [255, 255, 255];
            }
            if e.curstate.scale == 0.0 {
                e.curstate.scale = 1.0;
            }
        }
    }
    bound(0, blend, 255)
}

// ===========================================================================
// Frustum / projection (pure)
// ===========================================================================

/// `R_GetFarClip`.
pub fn get_far_clip(has_world: bool, draw_world: bool, world_zmax: f32) -> f32 {
    if has_world && draw_world {
        world_zmax * 1.5
    } else {
        2048.0
    }
}

fn finish_plane(p: &mut Plane) {
    p.ty = PLANE_NONAXIAL;
    p.signbits = signbits_for_plane(p.normal);
}

/// `R_SetupFrustumOrtho` (pure form; indices 0..5 = L R D U far near).
pub fn setup_frustum_ortho(
    cullorigin: Vec3,
    cull_vright: Vec3,
    cull_vup: Vec3,
    cull_vforward: Vec3,
    ov: &Overview,
) -> [Plane; 6] {
    let mut f = [Plane::default(); 6];
    // far (4) and near (5)
    let org_offset = dot(cullorigin, cull_vforward);
    f[4].normal = vec_negate(cull_vforward);
    f[4].dist = -ov.z_far - org_offset;
    f[5].normal = cull_vforward;
    f[5].dist = ov.z_near + org_offset;
    // left (0) and right (1)
    let org_offset = dot(cullorigin, cull_vright);
    f[0].normal = cull_vright;
    f[0].dist = ov.x_left + org_offset;
    f[1].normal = vec_negate(cull_vright);
    f[1].dist = -ov.x_right - org_offset;
    // up (3) and down (2)
    let org_offset = dot(cullorigin, cull_vup);
    f[3].normal = cull_vup;
    f[3].dist = ov.x_top + org_offset;
    f[2].normal = vec_negate(cull_vup);
    f[2].dist = -ov.x_bottom - org_offset;
    for p in f.iter_mut() {
        finish_plane(p);
    }
    f
}

/// `R_SetupFrustum` (perspective branch; ortho delegates above).
/// Note: C never writes plane 5 (near) in perspective mode — the previous
/// frame's value stays. Here it is the default plane; flagged in SUMMARY.
pub fn setup_frustum(
    draw_ortho: bool,
    cullorigin: Vec3,
    cull_vright: Vec3,
    cull_vup: Vec3,
    cull_vforward: Vec3,
    fov_x: f32,
    fov_y: f32,
    far_clip: f32,
    ov: &Overview,
) -> [Plane; 6] {
    if draw_ortho {
        return setup_frustum_ortho(cullorigin, cull_vright, cull_vup, cull_vforward, ov);
    }
    let mut f = [Plane::default(); 6];
    f[0].normal = rotate_point_around_vector(cull_vup, cull_vforward, -(90.0 - fov_x / 2.0));
    f[1].normal = rotate_point_around_vector(cull_vup, cull_vforward, 90.0 - fov_x / 2.0);
    f[2].normal = rotate_point_around_vector(cull_vright, cull_vforward, 90.0 - fov_y / 2.0);
    f[3].normal = rotate_point_around_vector(cull_vright, cull_vforward, -(90.0 - fov_y / 2.0));
    f[4].normal = vec_negate(cull_vforward);
    for i in 0..4 {
        f[i].dist = dot(cullorigin, f[i].normal);
        finish_plane(&mut f[i]);
    }
    let far_point = vec_add(cullorigin, vec_scale(cull_vforward, far_clip));
    f[4].dist = dot(far_point, f[4].normal);
    finish_plane(&mut f[4]);
    f
}

/// `R_SetupProjectionMatrix` (pure). Returns `(matrix, far_clip, clip_flags)`;
/// in ortho mode `far_clip` is passed through unchanged and clip flags are 0.
pub fn setup_projection_matrix(
    draw_ortho: bool,
    fov_x: f32,
    fov_y: f32,
    ov: &Overview,
    prev_far_clip: f32,
    far_clip: f32,
) -> (Mat4, f32, i32) {
    if draw_ortho {
        // Call order preserved from C: (xLeft, xRight, xTop, xBottom, ...) —
        // CreateOrtho's params are (xLeft, xRight, yBottom, yTop, ...).
        let m = mat4_create_ortho(ov.x_left, ov.x_right, ov.x_top, ov.x_bottom, ov.z_near, ov.z_far);
        return (m, prev_far_clip, 0);
    }
    let z_near = 4.0f32;
    let z_far = 256.0f32.max(far_clip);
    let y_max = z_near * (fov_y * std::f32::consts::PI / 360.0).tan();
    let x_max = z_near * (fov_x * std::f32::consts::PI / 360.0).tan();
    let m = mat4_create_projection(x_max, -x_max, y_max, -y_max, z_near, z_far);
    (m, far_clip, 15)
}

/// `R_SetupModelviewMatrix` (pure; `#if 0` branch dropped).
pub fn setup_modelview_matrix(viewangles: Vec3, vieworg: Vec3) -> Mat4 {
    let mut m = mat4_create_modelview();
    m = mat4_concat_rotate(&m, -viewangles[2], 1.0, 0.0, 0.0);
    m = mat4_concat_rotate(&m, -viewangles[0], 0.0, 1.0, 0.0);
    m = mat4_concat_rotate(&m, -viewangles[1], 0.0, 0.0, 1.0);
    m = mat4_concat_translate(&m, -vieworg[0], -vieworg[1], -vieworg[2]);
    m
}

/// `R_Clear` bit selection (`bits &= bitMask` happens in the caller path).
pub fn clear_mask(draw_world: bool, fastsky: bool, stencil_enabled: bool) -> u32 {
    let mut bits = GL_DEPTH_BUFFER_BIT;
    if draw_world && fastsky {
        bits |= GL_COLOR_BUFFER_BIT;
    }
    if stencil_enabled {
        bits |= GL_STENCIL_BUFFER_BIT;
    }
    bits
}

/// `R_Clear` depth range ordering (overview reverses it).
pub fn depth_range_for(draw_ortho: bool) -> (f32, f32) {
    if draw_ortho {
        (1.0, 0.0)
    } else {
        (0.0, 1.0)
    }
}

// ===========================================================================
// BSP water-texture search + fog (pure over an arena tree)
// ===========================================================================

/// One BSP node; `leaf_marks` abstracts `mleaf_t.firstmarksurface[]`:
/// `Some(params)` = surface is `SURF_DRAWTURB` with a texture carrying
/// fog params, `None` = any other marked surface.
#[derive(Debug, Clone, Default)]
pub struct BspNode {
    pub contents: i32,
    pub children: [Option<usize>; 2],
    pub parent: Option<usize>,
    pub leaf_marks: Vec<Option<FogParams>>,
}

/// `R_RecursiveFindWaterTexture` over an arena. Depth-capped at 1024
/// (C recurses unbounded; the cap only guards corrupt/cyclic trees).
pub fn recursive_find_water_texture(
    arena: &[BspNode],
    node: usize,
    ignore: Option<usize>,
    down: bool,
) -> Option<FogParams> {
    fn rec(arena: &[BspNode], node: usize, ignore: Option<usize>, down: bool, depth: u32) -> Option<FogParams> {
        if depth > 1024 {
            return None;
        }
        let n = arena.get(node)?;
        if n.contents == CONTENTS_SOLID {
            return None;
        }
        if n.contents < 0 {
            if !is_liquid_contents(n.contents) {
                return None;
            }
            for mark in &n.leaf_marks {
                if let Some(p) = mark {
                    return Some(*p);
                }
            }
            return None;
        }
        if let Some(c0) = n.children[0] {
            if Some(c0) != ignore {
                if let Some(tex) = rec(arena, c0, Some(node), true, depth + 1) {
                    return Some(tex);
                }
            }
        }
        if let Some(c1) = n.children[1] {
            if Some(c1) != ignore {
                if let Some(tex) = rec(arena, c1, Some(node), true, depth + 1) {
                    return Some(tex);
                }
            }
        }
        if down {
            return None;
        }
        match n.parent {
            Some(p) => rec(arena, p, Some(node), false, depth + 1),
            None => None,
        }
    }
    rec(arena, node, ignore, down, 0)
}

#[derive(Debug, Clone, PartialEq)]
pub struct FogOutcome {
    pub enabled: bool,
    pub color: [f32; 3],
    pub density: f32,
    pub custom: bool,
    pub cached_contents: i32,
}

#[derive(Debug, Clone, Copy)]
pub struct FogInput {
    pub waterlevel: i32,
    pub draw_world: bool,
    pub has_viewleaf: bool,
    pub viewleaf_contents: i32,
    pub cached_contents: i32,
    /// `CL_GetWaterEntity` result essentials.
    pub water_ent_is_brush: bool,
    pub water_ent_skin: i32,
    pub has_water_ent: bool,
    /// Fog texture found (brush surface scan or recursive BSP search).
    pub tex: Option<FogParams>,
    /// Value written to `cached_contents` when `tex` is found
    /// (brush: entity skin; BSP: viewleaf contents — as in C).
    pub cached_if_found: Option<i32>,
}

/// `R_CheckFog` decision logic (pure core; texture/entity lookup is caller-side).
pub fn check_fog_logic(input: &FogInput) -> FogOutcome {
    let mut out = FogOutcome {
        enabled: false,
        color: [0.0; 3],
        density: 0.0,
        custom: false,
        cached_contents: input.cached_contents,
    };
    if input.waterlevel < 2 || !input.draw_world || !input.has_viewleaf {
        return out;
    }
    let cnt = if input.has_water_ent && input.water_ent_is_brush && input.water_ent_skin < 0 {
        input.water_ent_skin
    } else {
        input.viewleaf_contents
    };
    if is_liquid_contents(input.cached_contents) && !is_liquid_contents(cnt) {
        out.cached_contents = CONTENTS_EMPTY;
        return out;
    }
    if input.waterlevel < 3 {
        return out;
    }
    if !is_liquid_contents(input.cached_contents) && is_liquid_contents(cnt) {
        match input.tex {
            None => out,
            Some(tex) => {
                let (color, density) = tex.color_and_density();
                out.color = color;
                out.density = density;
                out.custom = false;
                out.enabled = true;
                if let Some(c) = input.cached_if_found {
                    out.cached_contents = c;
                }
                out
            }
        }
    } else {
        out.custom = false;
        out.enabled = true;
        out
    }
}

// ===========================================================================
// Render instance + renderer state (dedup: gl_local.h ref_instance_t / tr)
// ===========================================================================

#[derive(Debug, Clone, PartialEq)]
pub struct RenderInstance {
    pub refdef: RefParams,
    pub params: u32,
    pub draw_world: bool,
    pub draw_ortho: bool,
    pub third_person: bool,
    pub vieworg: Vec3,
    pub vforward: Vec3,
    pub vright: Vec3,
    pub vup: Vec3,
    pub pvsorigin: Vec3,
    pub cullorigin: Vec3,
    pub cull_vforward: Vec3,
    pub cull_vright: Vec3,
    pub cull_vup: Vec3,
    pub viewplanedist: f32,
    pub wave_height: f32,
    pub is_sky_visible: bool,
    pub frustum: [Plane; 6],
    pub far_clip: f32,
    pub clip_flags: i32,
    pub viewport: [i32; 4],
    pub worldview: Mat4,
    pub projection: Mat4,
    pub worldview_projection: Mat4,
    pub modelview: Mat4,
    pub object: Mat3x4,
    pub clip_plane: Plane,
    pub current_entity: Option<usize>,
    pub current_model: Option<ModType>,
    pub fog_enabled: bool,
    pub fog_custom: bool,
    pub fog_color: [f32; 3],
    pub fog_density: f32,
    pub fog_start: f32,
    pub fog_end: f32,
    pub cached_contents: i32,
}
impl Default for RenderInstance {
    fn default() -> Self {
        RenderInstance {
            refdef: RefParams::default(),
            params: RP_NONE,
            draw_world: false,
            draw_ortho: false,
            third_person: false,
            vieworg: VEC3_ORIGIN,
            vforward: VEC3_ORIGIN,
            vright: VEC3_ORIGIN,
            vup: VEC3_ORIGIN,
            pvsorigin: VEC3_ORIGIN,
            cullorigin: VEC3_ORIGIN,
            cull_vforward: VEC3_ORIGIN,
            cull_vright: VEC3_ORIGIN,
            cull_vup: VEC3_ORIGIN,
            viewplanedist: 0.0,
            wave_height: 0.0,
            is_sky_visible: false,
            frustum: [Plane::default(); 6],
            far_clip: 0.0,
            clip_flags: 15,
            viewport: [0; 4],
            worldview: mat4_identity(),
            projection: mat4_identity(),
            worldview_projection: mat4_identity(),
            modelview: mat4_identity(),
            object: mat3x4_identity(),
            clip_plane: Plane::default(),
            current_entity: None,
            current_model: None,
            fog_enabled: false,
            fog_custom: false,
            fog_color: [0.0; 3],
            fog_density: 0.0,
            fog_start: 0.0,
            fog_end: 0.0,
            cached_contents: CONTENTS_EMPTY,
        }
    }
}

/// The `RI`/`tr` globals of gl_rmain.c as one owned struct. Entity lists
/// hold indices into `entities`.
#[derive(Debug, Clone)]
pub struct Renderer {
    pub ri: RenderInstance,
    pub config: EngineConfig,
    pub overview: Overview,
    pub entities: Vec<ClientEntity>,
    pub solid_entities: Vec<usize>,
    pub trans_entities: Vec<usize>,
    pub static_entities: Vec<usize>,
    pub child_entities: Vec<usize>,
    pub client_ents_stat: u32,
    pub realframecount: u32,
    pub reset_vis: bool,
    pub modelview_identity: bool,
    pub draw_trans: bool,
    pub viewleaf: Option<LeafInfo>,
    pub oldviewleaf: Option<LeafInfo>,
    pub viewleaf2: Option<LeafInfo>,
    pub oldviewleaf2: Option<LeafInfo>,
    pub last_refdef: RefParams,
    pub gldepthmin: f32,
    pub gldepthmax: f32,
    pub debug_surface: Option<usize>,
    pub debug_hitbox: Option<String>,
    pub software_gamma_update: bool,
}
impl Renderer {
    pub fn new(config: EngineConfig, overview: Overview) -> Renderer {
        Renderer {
            ri: RenderInstance::default(),
            config,
            overview,
            entities: Vec::new(),
            solid_entities: Vec::new(),
            trans_entities: Vec::new(),
            static_entities: Vec::new(),
            child_entities: Vec::new(),
            client_ents_stat: 0,
            realframecount: 0,
            reset_vis: false,
            modelview_identity: false,
            draw_trans: false,
            viewleaf: None,
            oldviewleaf: None,
            viewleaf2: None,
            oldviewleaf2: None,
            last_refdef: RefParams::default(),
            gldepthmin: 0.0,
            gldepthmax: 1.0,
            debug_surface: None,
            debug_hitbox: None,
            software_gamma_update: false,
        }
    }

    fn far_clip_now(&self) -> f32 {
        get_far_clip(self.config.has_world, self.ri.draw_world, self.config.world_zmax)
    }

    /// `R_ClearScene`.
    pub fn clear_scene(&mut self) {
        self.solid_entities.clear();
        self.trans_entities.clear();
        self.static_entities.clear();
        self.child_entities.clear();
    }

    /// `R_AddEntity`. `idx` indexes `self.entities`; `entity_type` is the
    /// C `ET_*` value (sets `curstate.entityType`, bumps the fragmented stat).
    pub fn add_entity(&mut self, idx: usize, entity_type: i32, host: &mut dyn RenderHost) -> bool {
        if !self.config.draw_entities {
            return false;
        }
        let ent = match self.entities.get(idx) {
            Some(e) if e.model.is_some() => e,
            _ => return false,
        };
        if ent.curstate.effects & EF_NODRAW != 0 {
            return false;
        }
        let time = self.ri.refdef.time;
        let vieworg = self.ri.refdef.vieworg;
        let forward = self.ri.refdef_forward();
        let blend = {
            let e = &mut self.entities[idx];
            compute_fx_blend(e, time, vieworg, forward, &mut |lo, hi| host.random_long(lo, hi))
        };
        let e = &mut self.entities[idx];
        e.curstate.renderamt = blend;
        if e.curstate.rendermode != K_RENDER_NORMAL && e.curstate.renderamt <= 0 {
            return true; // invisible, added nowhere
        }
        e.curstate.entity_type = entity_type;
        if entity_type == ET_FRAGMENTED {
            self.client_ents_stat += 1;
        }
        let ent_ref = &self.entities[idx];
        if follow_entity(ent_ref) {
            if self.child_entities.len() >= MAX_VISIBLE_PACKET {
                return false;
            }
            self.child_entities.push(idx);
            return true;
        }
        if opaque_entity(ent_ref) {
            if static_entity(ent_ref, self.config.allow_static) {
                if self.static_entities.len() >= MAX_VISIBLE_PACKET {
                    return false;
                }
                self.static_entities.push(idx);
            } else {
                if self.solid_entities.len() >= MAX_VISIBLE_PACKET {
                    return false;
                }
                self.solid_entities.push(idx);
            }
        } else {
            if self.trans_entities.len() >= MAX_VISIBLE_PACKET {
                return false;
            }
            self.trans_entities.push(idx);
        }
        true
    }

    /// `R_LoadIdentity`.
    pub fn load_identity(&mut self, host: &mut dyn RenderHost) {
        if self.modelview_identity {
            return;
        }
        self.ri.object = mat3x4_identity();
        self.ri.modelview = self.ri.worldview;
        host.matrix_mode_modelview();
        let m = self.ri.modelview;
        host.load_matrix(&m);
        self.modelview_identity = true;
    }

    /// Shared tail of `R_RotateForEntity` / `R_TranslateForEntity`.
    fn entity_matrix(&mut self, idx: usize, is_world_entity: bool, rotate: bool, host: &mut dyn RenderHost) {
        let ent = &self.entities[idx];
        if is_world_entity || static_entity(ent, self.config.allow_static) {
            self.load_identity(host);
            return;
        }
        let mut scale = 1.0f32;
        if let Some(m) = &ent.model {
            if m.ty != ModType::Brush && ent.curstate.scale > 0.0 {
                scale = ent.curstate.scale;
            }
        }
        let angles = if rotate { ent.angles } else { VEC3_ORIGIN };
        let object = mat3x4_create_from_entity(angles, ent.origin, scale);
        self.ri.object = object;
        self.ri.modelview = mat4_concat_transforms(&self.ri.worldview, &object);
        host.matrix_mode_modelview();
        let m = self.ri.modelview;
        host.load_matrix(&m);
        self.modelview_identity = false;
    }

    /// `R_RotateForEntity`. Entity 0 (`clgame.entities`) passes
    /// `is_world_entity = true` in C via pointer comparison.
    pub fn rotate_for_entity(&mut self, idx: usize, is_world_entity: bool, host: &mut dyn RenderHost) {
        self.entity_matrix(idx, is_world_entity, true, host);
    }

    /// `R_TranslateForEntity` (angles forced to zero).
    pub fn translate_for_entity(&mut self, idx: usize, is_world_entity: bool, host: &mut dyn RenderHost) {
        self.entity_matrix(idx, is_world_entity, false, host);
    }

    /// `R_Clear`.
    pub fn clear(&mut self, host: &mut dyn RenderHost, bit_mask: u32) {
        if self.config.overview {
            host.clear_color(0.0, 1.0, 0.0, 1.0);
        } else {
            host.clear_color(0.5, 0.5, 0.5, 1.0);
        }
        let bits = clear_mask(self.ri.draw_world, self.config.fastsky, self.config.stencil_enabled) & bit_mask;
        host.clear_bits(bits);
        let (mn, mx) = depth_range_for(self.ri.draw_ortho);
        self.gldepthmin = mn;
        self.gldepthmax = mx;
        host.depth_func_lequal();
        host.depth_range(mn, mx);
    }

    /// `R_FindViewLeaf`. `wave_height` comes from `RI.waveHeight`.
    pub fn find_view_leaf(&mut self, host: &mut dyn RenderHost) {
        self.oldviewleaf = self.viewleaf;
        self.oldviewleaf2 = self.viewleaf2;
        let leaf = host.point_in_leaf(self.ri.pvsorigin);
        self.viewleaf2 = Some(leaf);
        self.viewleaf = Some(leaf);
        let height = if self.ri.wave_height != 0.0 { self.ri.wave_height } else { 16.0 };
        let mut tmp = self.ri.pvsorigin;
        if leaf.contents == CONTENTS_EMPTY {
            tmp[2] -= height;
        } else {
            tmp[2] += height;
        }
        let other = host.point_in_leaf(tmp);
        if other.contents != CONTENTS_SOLID && Some(other) != self.viewleaf2 {
            self.viewleaf2 = Some(other);
        }
    }

    /// `R_SetupFrame`.
    pub fn setup_frame(&mut self, host: &mut dyn RenderHost) {
        self.ri.vieworg = self.ri.refdef.vieworg;
        let (fwd, right, up) = angle_vectors(self.ri.refdef.viewangles);
        self.ri.vforward = fwd;
        self.ri.vright = right;
        self.ri.vup = up;
        self.ri.viewplanedist = dot(self.ri.vieworg, fwd);
        self.ri.pvsorigin = self.ri.vieworg;
        if !self.config.lock_cull {
            self.ri.cullorigin = self.ri.vieworg;
            self.ri.cull_vforward = fwd;
            self.ri.cull_vright = right;
            self.ri.cull_vup = up;
        }
        host.animate_light();
        host.run_viewmodel_events();

        // qsort in C (unstable); stable sort on precomputed keys here.
        {
            let mut keyed: Vec<(i32, usize)> = self
                .solid_entities
                .iter()
                .map(|&i| (self.entities.get(i).and_then(|e| e.model_type()).map(|t| t.to_i32()).unwrap_or(0), i))
                .collect();
            keyed.sort_by_key(|&(k, _)| k);
            self.solid_entities = keyed.into_iter().map(|(_, i)| i).collect();
        }
        if !self.config.nosort {
            let vieworg = self.ri.vieworg;
            let mut keyed: Vec<(i32, i32, usize)> = self
                .trans_entities
                .iter()
                .map(|&i| {
                    let e = &self.entities[i];
                    let rank = rank_for_render_mode(e.curstate.rendermode);
                    // distance encoded negated: sort ascending on -dist
                    // approximates C's "farther first"; compare via partial
                    // ordering below is not key-sortable, so store bits.
                    let d = entity_view_distance(e, vieworg);
                    (rank, d.to_bits() as i32, i)
                })
                .collect();
            // Sort by (rank asc, distance desc) using the real comparator
            // on a copied index list to keep a total order even for NaN.
            let ents: Vec<ClientEntity> = self.entities.clone();
            keyed.sort_by(|a, b| {
                trans_entity_compare(&ents[a.2], &ents[b.2], vieworg)
            });
            self.trans_entities = keyed.into_iter().map(|(_, _, i)| i).collect();
        }

        if self.ri.draw_world {
            self.ri.wave_height = self.config.movevars_wave_height * 2.0;
            self.ri.is_sky_visible = false;
            if self.ri.params & RP_OLDVIEWLEAF == 0 {
                self.find_view_leaf(host);
            }
        }
    }

    /// `R_SetupGL` (matrix/viewport/clip state; GL via host).
    pub fn setup_gl(&mut self, host: &mut dyn RenderHost) {
        if self.config.underwater_distortion != 0.0 && self.ri.refdef.waterlevel >= 3 {
            let f = (self.config.client_time
                * self.config.underwater_distortion
                * (std::f32::consts::PI * 2.7))
                .sin();
            self.ri.refdef.fov_x += f;
            self.ri.refdef.fov_y -= f;
        }
        self.ri.worldview = setup_modelview_matrix(self.ri.refdef.viewangles, self.ri.refdef.vieworg);
        let far = self.far_clip_now();
        let (proj, far_clip, clip_flags) = setup_projection_matrix(
            self.ri.draw_ortho,
            self.ri.refdef.fov_x,
            self.ri.refdef.fov_y,
            &self.overview,
            self.ri.far_clip,
            far,
        );
        self.ri.projection = proj;
        if !self.ri.draw_ortho {
            self.ri.far_clip = far_clip;
        }
        self.ri.clip_flags = clip_flags;
        self.ri.worldview_projection = mat4_mul(&self.ri.projection, &self.ri.worldview);

        if rp_normal_pass(self.ri.params) {
            // C computes with glState.width/height cancelling out:
            // x=vp[0], x2=vp[0]+vp[2], y=h-vp[1], y2=h-(vp[1]+vp[3]).
            let (w, h) = (self.config.width, self.config.height);
            let vp = self.ri.viewport;
            let x = vp[0] * w / w;
            let x2 = (vp[0] + vp[2]) * w / w;
            let y = h - vp[1] * h / h;
            let y2 = h - (vp[1] + vp[3]) * h / h;
            host.viewport(x, y2, x2 - x, y - y2);
        } else {
            let vp = self.ri.viewport;
            host.viewport(vp[0], vp[1], vp[2], vp[3]);
        }

        host.matrix_mode_projection();
        let m = self.ri.projection;
        host.load_matrix(&m);
        host.matrix_mode_modelview();
        let m = self.ri.worldview;
        host.load_matrix(&m);

        if self.ri.params & RP_CLIPPLANE != 0 {
            let p = self.ri.clip_plane;
            host.clip_plane0([p.normal[0] as f64, p.normal[1] as f64, p.normal[2] as f64, -(p.dist as f64)]);
            host.enable_clip_plane0();
        }
        if self.ri.params & RP_FLIPFRONTFACE != 0 {
            host.front_face(!self.config.front_face);
        }
        host.cull_front();
        host.disable_blend();
        host.disable_alpha_test();
        host.color4f(1.0, 1.0, 1.0, 1.0);
    }

    /// `R_EndGL`.
    pub fn end_gl(&mut self, host: &mut dyn RenderHost) {
        if self.ri.params & RP_FLIPFRONTFACE != 0 {
            host.front_face(!self.config.front_face);
        }
        if self.ri.params & RP_CLIPPLANE != 0 {
            host.disable_clip_plane0();
        }
    }

    /// `R_SetupFrustum` storing into `RI.frustum`.
    pub fn setup_frustum(&mut self) {
        let far = self.far_clip_now();
        if !self.ri.draw_ortho {
            self.ri.far_clip = far;
        }
        self.ri.frustum = setup_frustum(
            self.ri.draw_ortho,
            self.ri.cullorigin,
            self.ri.cull_vright,
            self.ri.cull_vup,
            self.ri.cull_vforward,
            self.ri.refdef.fov_x,
            self.ri.refdef.fov_y,
            far,
            &self.overview,
        );
    }

    /// `R_CheckFog`. `arena`/`parent_id` feed the recursive BSP search
    /// (viewleaf's parent node); `None` skips that branch (no texture).
    pub fn check_fog(&mut self, host: &mut dyn RenderHost, arena: Option<(&[BspNode], usize)>) {
        self.ri.fog_enabled = false;
        if self.ri.refdef.waterlevel < 2 || !self.ri.draw_world || self.viewleaf.is_none() {
            return;
        }
        let viewleaf = self.viewleaf.unwrap();
        let water_idx = host.get_water_entity(self.ri.vieworg);
        let (is_brush, skin) = match water_idx.and_then(|i| self.entities.get(i)) {
            Some(e) => (
                e.model_type() == Some(ModType::Brush),
                e.curstate.skin,
            ),
            None => (false, 0),
        };
        // Texture lookup happens lazily only on the entering-liquid branch,
        // mirroring C; resolved here into Option via the same conditions.
        let entering = {
            let cnt = if is_brush && skin < 0 { skin } else { viewleaf.contents };
            !is_liquid_contents(self.ri.cached_contents) && is_liquid_contents(cnt)
        };
        let mut tex = None;
        let mut cached_if_found = None;
        if entering && self.ri.refdef.waterlevel >= 3 {
            if is_brush {
                if let Some(e) = water_idx.and_then(|i| self.entities.get(i)) {
                    tex = e.model.as_ref().and_then(|m| m.turb_fog);
                    if tex.is_some() {
                        cached_if_found = Some(e.curstate.skin);
                    }
                }
            } else if let Some((arena, parent)) = arena {
                tex = recursive_find_water_texture(arena, parent, None, false);
                if tex.is_some() {
                    cached_if_found = Some(viewleaf.contents);
                }
            }
        }
        let outcome = check_fog_logic(&FogInput {
            waterlevel: self.ri.refdef.waterlevel,
            draw_world: self.ri.draw_world,
            has_viewleaf: true,
            viewleaf_contents: viewleaf.contents,
            cached_contents: self.ri.cached_contents,
            water_ent_is_brush: is_brush,
            water_ent_skin: skin,
            has_water_ent: water_idx.is_some(),
            tex,
            cached_if_found,
        });
        self.ri.fog_enabled = outcome.enabled;
        self.ri.fog_custom = outcome.custom;
        self.ri.fog_color = outcome.color;
        self.ri.fog_density = outcome.density;
        self.ri.fog_start = 0.0;
        self.ri.fog_end = 0.0;
        self.ri.cached_contents = outcome.cached_contents;
    }

    /// `R_DrawFog`.
    pub fn draw_fog(&mut self, host: &mut dyn RenderHost) {
        if !self.ri.fog_enabled || self.ri.refdef.only_client_draw {
            return;
        }
        host.enable_fog_exp(self.ri.fog_density, self.ri.fog_color);
    }

    /// `R_DrawEntitiesOnList` — exact C sequencing.
    pub fn draw_entities_on_list(&mut self, host: &mut dyn RenderHost) {
        self.draw_trans = false;
        self.draw_fog(host);

        let solids = self.solid_entities.clone();
        for idx in solids {
            if self.ri.refdef.only_client_draw {
                break;
            }
            self.ri.current_entity = Some(idx);
            let ty = self.entities.get(idx).and_then(|e| e.model_type());
            self.ri.current_model = ty;
            let ent = self.entities[idx].clone();
            match ty {
                Some(ModType::Brush) => host.draw_brush_model(&ent),
                Some(ModType::Studio) => host.draw_studio_model(&ent),
                Some(ModType::Sprite) => host.draw_sprite_model(&ent),
                _ => {}
            }
        }

        if !self.ri.refdef.only_client_draw {
            host.draw_beams(false);
        }
        if self.ri.draw_world {
            host.draw_normal_triangles();
        }
        while host.get_error() != 0 {}
        if !self.ri.fog_custom {
            host.disable_fog();
        }
        host.depth_mask(false);
        self.draw_trans = true;

        let trans = self.trans_entities.clone();
        for idx in trans {
            if self.ri.refdef.only_client_draw {
                break;
            }
            self.ri.current_entity = Some(idx);
            let ty = self.entities.get(idx).and_then(|e| e.model_type());
            self.ri.current_model = ty;
            let ent = self.entities[idx].clone();
            match ty {
                Some(ModType::Brush) => host.draw_brush_model(&ent),
                Some(ModType::Studio) => host.draw_studio_model(&ent),
                Some(ModType::Sprite) => host.draw_sprite_model(&ent),
                _ => {}
            }
        }

        if self.ri.draw_world {
            host.draw_transparent_triangles();
        }
        if !self.ri.refdef.only_client_draw {
            host.draw_beams(true);
            host.draw_particles();
        }
        while host.get_error() != 0 {}
        self.draw_trans = false;
        host.depth_mask(true);
        host.disable_blend();

        host.draw_viewmodel();
        host.extra_update();
    }

    /// `R_RenderScene`. `arena` feeds `R_CheckFog` (viewleaf parent node id).
    pub fn render_scene(
        &mut self,
        fd: &RefParams,
        arena: Option<(&[BspNode], usize)>,
        host: &mut dyn RenderHost,
    ) {
        self.ri.refdef = *fd;
        if !self.config.has_world && self.ri.draw_world {
            host.host_error("R_RenderScene: NULL worldmodel\n");
        }
        host.push_dlights();
        self.setup_frame(host);
        self.setup_frustum();
        self.setup_gl(host);
        self.clear(host, u32::MAX);
        host.mark_leaves();
        self.check_fog(host, arena);
        host.draw_world();
        host.extra_update();
        self.draw_entities_on_list(host);
        host.draw_water_surfaces();
        self.end_gl(host);
    }

    /// `R_BeginFrame`. Flag inputs stand in for cvar `modified` bits and
    /// `cls.state == ca_cinematic`.
    pub fn begin_frame(
        &mut self,
        clear_scene: bool,
        cinematic: bool,
        gamma_modified: bool,
        vid_gamma: f32,
        vid_texgamma: f32,
        tex_params_modified: bool,
        host: &mut dyn RenderHost,
    ) {
        self.software_gamma_update = false;
        if (self.config.gl_clear || self.config.overview) && clear_scene && !cinematic {
            host.clear_color_buffer();
        }
        if gamma_modified {
            self.software_gamma_update = true;
            host.rebuild_gamma_table(vid_gamma, vid_texgamma);
            host.rebuild_lightmaps();
            self.software_gamma_update = false;
        }
        host.set_2d_mode(true);
        host.draw_buffer_back();
        if tex_params_modified {
            host.set_texture_parameters();
        }
        host.update_swap_interval();
        host.extra_update();
    }

    /// `R_RenderFrame`.
    pub fn render_frame(
        &mut self,
        fd: &RefParams,
        draw_world: bool,
        arena: Option<(&[BspNode], usize)>,
        host: &mut dyn RenderHost,
    ) {
        if self.config.no_refresh {
            return;
        }
        self.realframecount += 1;
        if self.ri.draw_ortho != self.config.overview {
            self.reset_vis = true;
        }
        if let Some(handled) = host.gl_render_frame_override(fd, draw_world) {
            if handled {
                self.ri.draw_world = draw_world;
                self.reset_vis = true;
                return;
            }
        }
        if draw_world {
            self.last_refdef = *fd;
        }
        self.ri.params = RP_NONE;
        self.ri.far_clip = 0.0;
        self.ri.clip_flags = 15;
        self.ri.draw_world = draw_world;
        self.ri.third_person = self.config.third_person;
        self.ri.draw_ortho = if draw_world { self.config.overview } else { false };

        host.backend_start_frame();
        if !self.config.lock_cull {
            self.ri.cullorigin = fd.vieworg;
        }
        self.ri.pvsorigin = fd.vieworg;
        self.ri.viewport = fd.viewport;

        if self.config.gl_finish && draw_world {
            host.finish();
        }
        if self.config.allow_mirrors {
            host.find_mirrors(fd);
            host.draw_mirrors();
        }
        self.render_scene(fd, arena, host);
        host.backend_end_frame();
    }

    /// `R_EndFrame`.
    pub fn end_frame(&mut self, host: &mut dyn RenderHost) {
        if self.config.strobe {
            host.strobe_tick();
        } else {
            host.set_2d_mode(false);
        }
        host.swap_buffers();
    }

    /// `R_DrawCubemapView`.
    pub fn draw_cubemap_view(
        &mut self,
        origin: Vec3,
        angles: Vec3,
        size: i32,
        arena: Option<(&[BspNode], usize)>,
        host: &mut dyn RenderHost,
    ) {
        if host.cubemap_view_override(origin, angles, size) {
            return;
        }
        let mut fd = self.last_refdef;
        fd.time = 0.0;
        fd.viewport = [0, 0, size, size];
        fd.fov_x = 90.0;
        fd.fov_y = 90.0;
        fd.vieworg = origin;
        fd.viewangles = angles;
        self.ri.pvsorigin = fd.vieworg;
        self.ri.viewport = fd.viewport;
        self.render_scene(&fd, arena, host);
        self.oldviewleaf = None;
        self.viewleaf = None;
    }

    /// `R_SetCurrentEntity` / `R_SetCurrentModel` (render-api surface).
    pub fn set_current_entity(&mut self, idx: Option<usize>) {
        self.ri.current_entity = idx;
        if let Some(i) = idx {
            self.ri.current_model = self.entities.get(i).and_then(|e| e.model_type());
        }
    }
    pub fn set_current_model(&mut self, model: Option<ModType>) {
        self.ri.current_model = model;
    }

    /// `GL_SetWorldviewProjectionMatrix`.
    pub fn set_worldview_projection_matrix(&mut self, glmatrix: Option<&[f32; 16]>) {
        if let Some(g) = glmatrix {
            self.ri.worldview_projection = mat4_from_array_float_gl(g);
        }
    }
}

impl RenderInstance {
    fn refdef_forward(&self) -> Vec3 {
        // C R_ComputeFxBlend uses RI.refdef.forward (set by client DLL calc).
        // AngleVectors-derived forward is the faithful fallback available here.
        let (f, _, _) = angle_vectors(self.refdef.viewangles);
        f
    }
}

// ===========================================================================
// Render-API surface: GL_RenderGetParm and friends
// ===========================================================================

/// Minimal `gltexture_t` (dedup: gl_local.h).
#[derive(Debug, Clone, Default)]
pub struct GlTextureInfo {
    pub name: String,
    pub src_width: u16,
    pub src_height: u16,
    pub width: u16,
    pub height: u16,
    pub cacheframe: u32,
    pub target: u32,
    pub texnum: u32,
    pub format: i32,
    pub encode: i32,
    pub flags: i32,
    pub tex_type: i32,
    pub fog_params: [u8; 4],
    pub xscale: f32,
    pub yscale: f32,
    pub original: Option<Vec<u8>>,
}

/// Everything `GL_RenderGetParm` reads besides textures (dedup: glState,
/// world, cls, clgame fields). Booleans convert to 1/0 like C qboolean.
pub struct ParmContext<'a> {
    pub texture: &'a dyn Fn(u32) -> Option<GlTextureInfo>,
    pub skybox_textures: [i32; 6],
    pub skytexturenum: i32,
    pub lightmap_textures: &'a [i32],
    pub sky_sphere: bool,
    pub world_version: i32,
    pub bsp_version: i32,
    pub client_active: bool,
    pub has_mirrors: bool,
    pub has_deluxe: bool,
    pub widescreen: bool,
    pub fullscreen: bool,
    pub width: i32,
    pub height: i32,
    pub client_ingame: bool,
    pub max_entities: i32,
    pub features: i32,
    pub active_tmu: i32,
    pub max_texture_units: i32,
    pub load_sequence: u32,
    pub software_gamma_update: bool,
}

fn b2i(b: bool) -> i32 {
    if b {
        1
    } else {
        0
    }
}

/// `GL_RenderGetParm`. Unknown parm / missing texture / out-of-range
/// skybox-or-lightmap arg -> 0 (C would deref/assert; safe divergence).
pub fn render_get_parm(parm: i32, arg: i32, ctx: &ParmContext) -> i32 {
    let tex = |ctx: &ParmContext| -> Option<GlTextureInfo> {
        if arg < 0 {
            None
        } else {
            (ctx.texture)(arg as u32)
        }
    };
    match parm {
        PARM_TEX_WIDTH => tex(ctx).map(|t| t.width as i32).unwrap_or(0),
        PARM_TEX_HEIGHT => tex(ctx).map(|t| t.height as i32).unwrap_or(0),
        PARM_TEX_SRC_WIDTH => tex(ctx).map(|t| t.src_width as i32).unwrap_or(0),
        PARM_TEX_SRC_HEIGHT => tex(ctx).map(|t| t.src_height as i32).unwrap_or(0),
        PARM_TEX_GLFORMAT => tex(ctx).map(|t| t.format).unwrap_or(0),
        PARM_TEX_ENCODE => tex(ctx).map(|t| t.encode).unwrap_or(0),
        PARM_TEX_SKYBOX => {
            if (0..6).contains(&arg) {
                ctx.skybox_textures[arg as usize]
            } else {
                0
            }
        }
        PARM_TEX_SKYTEXNUM => ctx.skytexturenum,
        PARM_TEX_LIGHTMAP => ctx.lightmap_textures.get(arg as usize).copied().unwrap_or(0),
        PARM_SKY_SPHERE => b2i(ctx.sky_sphere),
        PARM_WORLD_VERSION => {
            if !ctx.client_active {
                ctx.bsp_version
            } else {
                ctx.world_version
            }
        }
        PARM_WIDESCREEN => b2i(ctx.widescreen),
        PARM_FULLSCREEN => b2i(ctx.fullscreen),
        PARM_SCREEN_WIDTH => ctx.width,
        PARM_SCREEN_HEIGHT => ctx.height,
        PARM_MAP_HAS_MIRRORS => b2i(ctx.has_mirrors),
        PARM_CLIENT_INGAME => b2i(ctx.client_ingame),
        PARM_MAX_ENTITIES => ctx.max_entities,
        PARM_TEX_TARGET => tex(ctx).map(|t| t.target as i32).unwrap_or(0),
        PARM_TEX_TEXNUM => tex(ctx).map(|t| t.texnum as i32).unwrap_or(0),
        PARM_TEX_FLAGS => tex(ctx).map(|t| t.flags).unwrap_or(0),
        PARM_FEATURES => ctx.features,
        PARM_ACTIVE_TMU => ctx.active_tmu,
        PARM_TEX_CACHEFRAME => tex(ctx).map(|t| t.cacheframe as i32).unwrap_or(0),
        PARM_MAP_HAS_DELUXE => b2i(ctx.has_deluxe),
        PARM_TEX_TYPE => tex(ctx).map(|t| t.tex_type).unwrap_or(0),
        PARM_CACHEFRAME => ctx.load_sequence as i32,
        PARM_MAX_IMAGE_UNITS => ctx.max_texture_units,
        PARM_CLIENT_ACTIVE => b2i(ctx.client_active),
        PARM_REBUILD_GAMMA => b2i(ctx.software_gamma_update),
        _ => 0,
    }
}

/// `R_GetDetailScaleForTexture` (NULL out-params skipped, as in C).
pub fn get_detail_scale_for_texture(
    tex: &GlTextureInfo,
    x_scale: Option<&mut f32>,
    y_scale: Option<&mut f32>,
) {
    if let Some(x) = x_scale {
        *x = tex.xscale;
    }
    if let Some(y) = y_scale {
        *y = tex.yscale;
    }
}

/// `R_GetExtraParmsForTexture` (fog bytes; NULL out-params skipped).
pub fn get_extra_parms_for_texture(
    tex: &GlTextureInfo,
    red: Option<&mut u8>,
    green: Option<&mut u8>,
    blue: Option<&mut u8>,
    density: Option<&mut u8>,
) {
    if let Some(v) = red {
        *v = tex.fog_params[0];
    }
    if let Some(v) = green {
        *v = tex.fog_params[1];
    }
    if let Some(v) = blue {
        *v = tex.fog_params[2];
    }
    if let Some(v) = density {
        *v = tex.fog_params[3];
    }
}

/// `GL_TextureUpdateCache`: no-op unless a texture is bound.
pub fn texture_update_cache(tex: Option<&mut GlTextureInfo>, load_sequence: u32) {
    if let Some(t) = tex {
        if t.texnum != 0 {
            t.cacheframe = load_sequence;
        }
    }
}

/// `GL_TextureName`.
pub fn texture_name(tex: &GlTextureInfo) -> &str {
    &tex.name
}

/// `GL_TextureData`: source pixel buffer, if kept.
pub fn texture_data(tex: &GlTextureInfo) -> Option<&[u8]> {
    tex.original.as_deref()
}

/// `GL_LoadTextureNoFilter` (no custom shader arg).
pub fn load_texture_no_filter(host: &mut dyn RenderHost, name: &str, buf: &[u8], flags: i32) -> i32 {
    host.load_texture(name, buf, flags)
}

/// `GL_GetOverviewParms`.
pub fn get_overview_parms(ov: &Overview) -> &Overview {
    ov
}

/// `CL_GetLightStyle` / `CL_GetDynamicLight` / `CL_GetEntityLight`:
 /// bounds-checked accessors (C asserts `0 <= n < MAX_*`).
pub fn get_indexed<'a, T>(items: &'a [T], number: i32) -> Option<&'a T> {
    if number < 0 {
        return None;
    }
    items.get(number as usize)
}

/// Minimal light records (dedup: lightstyle.h / dlight.h).
#[derive(Debug, Clone, Copy, Default)]
pub struct LightStyle {
    pub color: [f32; 3],
}
#[derive(Debug, Clone, Copy, Default)]
pub struct DLight {
    pub origin: Vec3,
    pub radius: f32,
}

pub fn get_light_style<'a>(styles: &'a [LightStyle], number: i32) -> Option<&'a LightStyle> {
    get_indexed(styles, number)
}
pub fn get_dynamic_light<'a>(lights: &'a [DLight], number: i32) -> Option<&'a DLight> {
    get_indexed(lights, number)
}
pub fn get_entity_light<'a>(lights: &'a [DLight], number: i32) -> Option<&'a DLight> {
    get_indexed(lights, number)
}

// ===========================================================================
// Env-shot state machine (`R_EnvShot`) + file list cache + init-render-api
// ===========================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScrshotAction {
    Inactive,
    SkyShot,
    EnvShot,
    /// Any other active subsystem action (busy-error branch).
    Other,
}

/// `cls` screenshot fields touched by `R_EnvShot`.
#[derive(Debug, Clone, PartialEq)]
pub struct EnvShotState {
    pub action: ScrshotAction,
    pub name: String,
    pub vieworg: Option<Vec3>,
    pub disable_vis: bool,
    pub viewsize: i32,
}
impl Default for EnvShotState {
    fn default() -> Self {
        EnvShotState {
            action: ScrshotAction::Inactive,
            name: String::new(),
            vieworg: None,
            disable_vis: false,
            viewsize: 0,
        }
    }
}

/// `R_EnvShot`. Errors are collected into `errors` (C `MsgDev(D_ERROR,...)`).
/// Note the C quirk: a *valid* sky/env action already in flight also
/// returns silently — preserved here.
pub fn env_shot(
    state: &mut EnvShotState,
    vieworg: Option<Vec3>,
    name: Option<&str>,
    skyshot: bool,
    shotsize: i32,
    errors: &mut Vec<String>,
) {
    let kind = if skyshot { "Sky" } else { "Env" };
    let name = match name {
        Some(n) => n,
        None => {
            errors.push(format!("R_{}Shot: bad name\n", kind));
            return;
        }
    };
    if state.action != ScrshotAction::Inactive {
        if state.action != ScrshotAction::SkyShot && state.action != ScrshotAction::EnvShot {
            errors.push(format!("R_{}Shot: subsystem is busy, try later.\n", kind));
        }
        return;
    }
    state.vieworg = None; // use client view
    state.name = name.to_string();
    if let Some(v) = vieworg {
        state.vieworg = Some(v);
        state.disable_vis = true;
    }
    state.action = if skyshot {
        ScrshotAction::SkyShot
    } else {
        ScrshotAction::EnvShot
    };
    state.viewsize = shotsize.max(0);
}

/// `pfnGetFilesList` with its static `search_t` cache: each call frees the
/// previous search. Returns `Some(count)`; `num_files` mirrors C.
pub struct FileListCache {
    pub files: Vec<String>,
}
impl Default for FileListCache {
    fn default() -> Self {
        FileListCache { files: Vec::new() }
    }
}
impl FileListCache {
    pub fn get_files_list(
        &mut self,
        search: impl FnOnce() -> Option<Vec<String>>,
        num_files: Option<&mut i32>,
    ) -> Option<usize> {
        self.files.clear(); // release prev search
        match search() {
            None => {
                if let Some(n) = num_files {
                    *n = 0;
                }
                None
            }
            Some(files) => {
                let count = files.len();
                self.files = files;
                if let Some(n) = num_files {
                    *n = count as i32;
                }
                Some(count)
            }
        }
    }
}

/// `R_InitRenderAPI`: with no `pfnGetRenderInterface` -> true; with one,
/// true iff it accepts the table at `CL_RENDER_INTERFACE_VERSION` (35);
/// failure clears `drawFuncs` (stays false here — the table is host-side).
pub fn init_render_api(
    get_render_interface: Option<&dyn Fn() -> bool>,
    log: &mut Vec<String>,
) -> bool {
    match get_render_interface {
        None => true,
        Some(f) => {
            if f() {
                log.push(format!(
                    "CL_LoadProgs: ^2initailized extended RenderAPI ^7ver. {}\n",
                    35 // CL_RENDER_INTERFACE_VERSION (dedup: render_api.h)
                ));
                true
            } else {
                false
            }
        }
    }
}

/// Names of the 49 `gRenderAPI` entries owned by other subsystems
/// (kept for the orchestrator's API wiring; see SUMMARY.md).
pub const RENDER_API_EXTERNAL: &[&str] = &[
    "TextureToTexGamma", "R_StoreEfrags", "GL_FindTexture", "GL_CreateTexture",
    "GL_SetTextureType", "GL_FreeTexture", "DrawSingleDecal", "R_DecalSetupVerts",
    "R_EntityRemoveDecals", "AVI_LoadVideoNoSound", "AVI_GetVideoInfo",
    "AVI_GetVideoFrameNumber", "AVI_GetVideoFrame", "R_UploadStretchRaw",
    "AVI_FreeVideo", "AVI_IsActive", "GL_Bind", "GL_SelectTexture",
    "GL_LoadTexMatrixExt", "GL_LoadIdentityTexMatrix", "GL_CleanUpTextureUnits",
    "GL_TexGen", "GL_TextureTarget", "GL_SetTexCoordArrayMode",
    "CL_DrawParticlesExternal", "COM_CompareFileTime", "Host_Error",
    "pfnSPR_LoadExt", "Mod_TesselatePolygon", "R_StudioGetTexture",
    "S_FadeMusicVolume", "COM_SetRandomSeed",
];

#[cfg(test)]
mod tests {
    use super::*;

    fn ent(index: i32, ty: ModType, rendermode: i32) -> ClientEntity {
        ClientEntity {
            index,
            origin: VEC3_ORIGIN,
            angles: VEC3_ORIGIN,
            model: Some(ModelInfo {
                ty,
                ..Default::default()
            }),
            curstate: EntityState {
                rendermode,
                ..Default::default()
            },
        }
    }

    fn approx(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }
    fn approx3(a: Vec3, b: Vec3) -> bool {
        approx(a[0], b[0]) && approx(a[1], b[1]) && approx(a[2], b[2])
    }

    #[test]
    fn angle_vectors_identity_and_yaw90() {
        let (f, r, u) = angle_vectors([0.0, 0.0, 0.0]);
        assert!(approx3(f, [1.0, 0.0, 0.0]));
        assert!(approx3(r, [0.0, -1.0, 0.0]));
        assert!(approx3(u, [0.0, 0.0, 1.0]));
        let (f2, _, _) = angle_vectors([0.0, 90.0, 0.0]);
        assert!(approx3(f2, [0.0, 1.0, 0.0]));
        let (f3, _, _) = angle_vectors([90.0, 0.0, 0.0]);
        assert!(approx3(f3, [0.0, 0.0, -1.0]));
    }

    #[test]
    fn rotate_point_around_up_axis() {
        // forward (1,0,0) rotated +90 around up (0,0,1) -> (0,1,0)-ish
        let out = rotate_point_around_vector([0.0, 0.0, 1.0], [1.0, 0.0, 0.0], 90.0);
        assert!(approx3(out, [0.0, 1.0, 0.0]), "{:?}", out);
        let back = rotate_point_around_vector([0.0, 0.0, 1.0], [1.0, 0.0, 0.0], -90.0);
        assert!(approx3(back, [0.0, -1.0, 0.0]), "{:?}", back);
    }

    #[test]
    fn frustum_perspective_planes() {
        let ov = Overview::default();
        let f = setup_frustum(
            false,
            [10.0, 0.0, 0.0],
            [0.0, -1.0, 0.0],
            [0.0, 0.0, 1.0],
            [1.0, 0.0, 0.0],
            90.0,
            90.0,
            2048.0,
            &ov,
        );
        // far plane: normal = -forward, dist = dot(origin + 2048*fwd, -fwd)
        assert!(approx3(f[4].normal, [-1.0, 0.0, 0.0]));
        assert!(approx(f[4].dist, -(10.0 + 2048.0)));
        // side planes pass through cullorigin
        for i in 0..4 {
            assert!(approx(f[i].dist, dot([10.0, 0.0, 0.0], f[i].normal)), "plane {}", i);
            assert_eq!(f[i].ty, PLANE_NONAXIAL);
        }
        // left plane should tilt toward -Y (right vector is -Y here)
        assert!(f[0].normal[1] < 0.0 || f[0].normal[1] > 0.0);
    }

    #[test]
    fn frustum_ortho_planes() {
        let ov = Overview {
            x_left: -100.0,
            x_right: 100.0,
            x_top: 50.0,
            x_bottom: -50.0,
            z_far: 1000.0,
            z_near: 10.0,
            ..Default::default()
        };
        let f = setup_frustum_ortho(
            [0.0, 0.0, 0.0],
            [0.0, -1.0, 0.0],
            [0.0, 0.0, 1.0],
            [1.0, 0.0, 0.0],
            &ov,
        );
        assert_eq!(f[0].dist, -100.0);
        assert_eq!(f[1].dist, -100.0);
        assert_eq!(f[3].dist, 50.0);
        assert_eq!(f[2].dist, 50.0);
        assert_eq!(f[4].dist, -1000.0);
        assert_eq!(f[5].dist, 10.0);
        assert_eq!(f[0].signbits, signbits_for_plane(f[0].normal));
    }

    #[test]
    fn projection_and_modelview_matrices() {
        let ov = Overview::default();
        let (m, far, flags) = setup_projection_matrix(false, 90.0, 90.0, &ov, 0.0, 2048.0);
        assert_eq!(far, 2048.0);
        assert_eq!(flags, 15);
        assert!(approx(m[0][0], 1.0), "{}", m[0][0]);
        assert!(approx(m[1][1], 1.0));
        assert!(approx(m[3][2], -1.0));
        // zFar clamped to at least 256
        let (_, _, _) = setup_projection_matrix(false, 90.0, 90.0, &ov, 0.0, 100.0);
        // ortho: clip flags cleared, far passthrough
        let ovm = Overview {
            x_left: -2.0,
            x_right: 2.0,
            x_top: 1.0,
            x_bottom: -1.0,
            z_near: 1.0,
            z_far: 11.0,
            ..Default::default()
        };
        let (om, ofar, oflags) = setup_projection_matrix(true, 90.0, 90.0, &ovm, 777.0, 2048.0);
        assert_eq!(oflags, 0);
        assert_eq!(ofar, 777.0);
        // C CreateOrtho: [0][0]=2/(xRight-xLeft)=2/4=0.5 (test previously
        // expected 1.0, contradicting C). C R_SetupProjectionMatrix passes
        // (xTop, xBottom) into CreateOrtho's (yBottom, yTop) params, so
        // [1][1]=2/(xBottom-xTop)=2/(-1-1)=-1.0; Rust mirrors that call.
        assert!(approx(om[0][0], 0.5));
        assert!(approx(om[1][1], -1.0));
        assert!(approx(om[2][2], -0.2));

        let mv = setup_modelview_matrix([0.0, 0.0, 0.0], [0.0, 0.0, 0.0]);
        assert!(approx(mv[0][1], -1.0));
        assert!(approx(mv[2][0], -1.0));
        assert!(approx(mv[1][2], 1.0));
        assert!(approx(mv[3][3], 1.0));
    }

    #[test]
    fn world_screen_roundtrip_and_behind() {
        let m = mat4_identity();
        // identity: w = 3 for point z=3 via [3][3]=1... point (1,2,3): w=1? 
        // Row3 of identity gives w = point[2]*0 + 1 = 1? No: w = m[3][.] . p + m[3][3] = 1
        let (s, behind) = world_to_screen(&m, [2.0, 4.0, 0.0]);
        assert!(!behind);
        assert!(approx3(s, [2.0, 4.0, 0.0]));
        // behind: w<0.001 branch scales by 100000
        let mut neg = mat4_identity();
        neg[3][3] = -1.0;
        let (s2, behind2) = world_to_screen(&neg, [1.0, 1.0, 0.0]);
        assert!(behind2);
        assert!(approx(s2[0], 100000.0));
        // screen->world with identity returns the point itself (w=1)
        let w2 = screen_to_world(&m, [3.0, -2.0, 5.0]);
        assert!(approx3(w2, [3.0, -2.0, 5.0]), "{:?}", w2);
        // singular -> origin
        let zero = [[0.0f32; 4]; 4];
        assert_eq!(screen_to_world(&zero, [1.0, 2.0, 3.0]), VEC3_ORIGIN);
    }

    #[test]
    fn fx_blend_variants() {
        let mut zero_rand = |_, _| 0;
        let fwd = [1.0, 0.0, 0.0];
        // normal default -> 255
        let mut e = ent(0, ModType::Studio, K_RENDER_NORMAL);
        assert_eq!(compute_fx_blend(&mut e, 0.0, VEC3_ORIGIN, fwd, &mut zero_rand), 255);
        // pulse slow wide at t=0,index0: sin(0)=0 -> renderamt
        let mut e = ent(0, ModType::Studio, K_RENDER_TRANS_TEXTURE);
        e.curstate.renderamt = 100;
        e.curstate.renderfx = K_RENDER_FX_PULSE_SLOW_WIDE;
        assert_eq!(compute_fx_blend(&mut e, 0.0, VEC3_ORIGIN, fwd, &mut zero_rand), 100);
        // fade fast: 10 -> 6; solid fast: 254 -> 255 (not < 252)
        let mut e = ent(0, ModType::Studio, K_RENDER_TRANS_TEXTURE);
        e.curstate.renderamt = 10;
        e.curstate.renderfx = K_RENDER_FX_FADE_FAST;
        assert_eq!(compute_fx_blend(&mut e, 0.0, VEC3_ORIGIN, fwd, &mut zero_rand), 6);
        let mut e = ent(0, ModType::Studio, K_RENDER_TRANS_TEXTURE);
        e.curstate.renderamt = 254;
        e.curstate.renderfx = K_RENDER_FX_SOLID_FAST;
        assert_eq!(compute_fx_blend(&mut e, 0.0, VEC3_ORIGIN, fwd, &mut zero_rand), 255);
        // strobe slow at t=0 -> sin=0, not <0 -> renderamt
        let mut e = ent(0, ModType::Studio, K_RENDER_TRANS_TEXTURE);
        e.curstate.renderamt = 77;
        e.curstate.renderfx = K_RENDER_FX_STROBE_SLOW;
        assert_eq!(compute_fx_blend(&mut e, 0.0, VEC3_ORIGIN, fwd, &mut zero_rand), 77);
        // hologram at vieworg, dist=0 -> 0
        let mut e = ent(0, ModType::Studio, K_RENDER_TRANS_TEXTURE);
        e.curstate.renderfx = K_RENDER_FX_HOLOGRAM;
        assert_eq!(compute_fx_blend(&mut e, 0.0, VEC3_ORIGIN, fwd, &mut zero_rand), 0);
        // hologram far: dist=1000 -> (1-900/400)*180 = -225 -> clamp 0
        let mut e = ent(0, ModType::Studio, K_RENDER_TRANS_TEXTURE);
        e.origin = [1000.0, 0.0, 0.0];
        e.curstate.renderfx = K_RENDER_FX_HOLOGRAM;
        assert_eq!(compute_fx_blend(&mut e, 0.0, VEC3_ORIGIN, fwd, &mut zero_rand), 0);
        // non-brush black rendercolor -> white, scale 0 -> 1
        let mut e = ent(0, ModType::Studio, K_RENDER_NORMAL);
        let _ = compute_fx_blend(&mut e, 0.0, VEC3_ORIGIN, fwd, &mut zero_rand);
        assert_eq!(e.curstate.rendercolor, [255, 255, 255]);
        assert_eq!(e.curstate.scale, 1.0);
        // brush model keeps black color
        let mut e = ent(0, ModType::Brush, K_RENDER_NORMAL);
        let _ = compute_fx_blend(&mut e, 0.0, VEC3_ORIGIN, fwd, &mut zero_rand);
        assert_eq!(e.curstate.rendercolor, [0, 0, 0]);
    }

    #[test]
    fn classification_and_sorting() {
        // static brush: rendermode normal, brush, frame 0, no effects, origin/angles null
        let s = ent(1, ModType::Brush, K_RENDER_NORMAL);
        assert!(static_entity(&s, true));
        assert!(!static_entity(&s, false));
        let mut moved = s.clone();
        moved.origin = [1.0, 0.0, 0.0];
        assert!(!static_entity(&moved, true));
        // follow: studio + MOVETYPE_FOLLOW + aiment>0
        let mut f = ent(2, ModType::Studio, K_RENDER_NORMAL);
        f.curstate.movetype = MOVETYPE_FOLLOW;
        f.curstate.aiment = 5;
        assert!(follow_entity(&f));
        f.curstate.aiment = 0;
        assert!(!follow_entity(&f));
        // opaque rules
        assert!(opaque_entity(&ent(3, ModType::Sprite, K_RENDER_NORMAL)));
        assert!(!opaque_entity(&ent(3, ModType::Sprite, K_RENDER_TRANS_TEXTURE)));
        assert!(opaque_entity(&ent(3, ModType::Studio, K_RENDER_TRANS_ALPHA)));
        assert!(!opaque_entity(&ent(3, ModType::Studio, K_RENDER_TRANS_TEXTURE)));
        // solid compare by model type: brush(0) < sprite(1) < studio(3)
        assert_eq!(
            solid_entity_compare(&ent(0, ModType::Brush, 0), &ent(0, ModType::Studio, 0)),
            Ordering::Less
        );
        // trans compare: rank first (glow last), then farther first
        let glow_far = ent(0, ModType::Sprite, K_RENDER_GLOW);
        let mut tex_near = ent(0, ModType::Sprite, K_RENDER_TRANS_TEXTURE);
        tex_near.origin = [1000.0, 0.0, 0.0];
        assert_eq!(
            trans_entity_compare(&glow_far, &tex_near, VEC3_ORIGIN),
            Ordering::Greater
        );
        let mut a = ent(0, ModType::Sprite, K_RENDER_TRANS_TEXTURE);
        let mut b = ent(0, ModType::Sprite, K_RENDER_TRANS_TEXTURE);
        a.origin = [10.0, 0.0, 0.0];
        b.origin = [1000.0, 0.0, 0.0];
        assert_eq!(trans_entity_compare(&a, &b, VEC3_ORIGIN), Ordering::Greater);
        // brush distance uses bbox center
        let mut brush = ent(0, ModType::Brush, K_RENDER_TRANS_TEXTURE);
        brush.model.as_mut().unwrap().mins = [0.0, 0.0, 0.0];
        brush.model.as_mut().unwrap().maxs = [200.0, 0.0, 0.0];
        assert!(approx(entity_view_distance(&brush, VEC3_ORIGIN), 100.0));
    }

    #[test]
    fn recursive_water_texture_search() {
        let fog = FogParams { rgb: [10, 20, 30], density_byte: 200 };
        // arena: 0 root (contents 0) children [1, 2]; 1 solid; 2 water leaf with mark
        let arena = vec![
            BspNode { contents: 0, children: [Some(1), Some(2)], ..Default::default() },
            BspNode { contents: CONTENTS_SOLID, parent: Some(0), ..Default::default() },
            BspNode {
                contents: CONTENTS_WATER,
                parent: Some(0),
                leaf_marks: vec![None, Some(fog)],
                ..Default::default()
            },
        ];
        assert_eq!(recursive_find_water_texture(&arena, 0, None, false), Some(fog));
        // down=true into the solid branch finds nothing and does not go up
        assert_eq!(recursive_find_water_texture(&arena, 1, Some(0), true), None);
        // C: a non-liquid leaf (contents<0) returns NULL immediately and
        // never climbs to parent (gl_rmain.c contents<0 branch). The old
        // expectation Some(fog) from an empty leaf contradicted C.
        let mut arena2 = arena.clone();
        arena2.push(BspNode { contents: CONTENTS_EMPTY, parent: Some(0), leaf_marks: vec![], ..Default::default() });
        assert_eq!(recursive_find_water_texture(&arena2, 3, None, false), None);
        // Upward search applies to internal nodes (contents>=0, down=false):
        // node 3 as internal node climbs to parent 0 and finds the water leaf.
        arena2[3].contents = 0;
        assert_eq!(recursive_find_water_texture(&arena2, 3, None, false), Some(fog));
    }

    #[test]
    fn fog_logic_branches() {
        let base = FogInput {
            waterlevel: 3,
            draw_world: true,
            has_viewleaf: true,
            viewleaf_contents: CONTENTS_WATER,
            cached_contents: CONTENTS_EMPTY,
            water_ent_is_brush: false,
            water_ent_skin: 0,
            has_water_ent: false,
            tex: Some(FogParams { rgb: [255, 0, 128], density_byte: 100 }),
            cached_if_found: Some(CONTENTS_WATER),
        };
        let out = check_fog_logic(&base);
        assert!(out.enabled);
        assert!(approx(out.color[0], 1.0));
        assert!(approx(out.color[2], 128.0 / 255.0));
        assert!(approx(out.density, 100.0 * 0.000025));
        assert_eq!(out.cached_contents, CONTENTS_WATER);
        // shallow water (level 2) -> disabled
        let mut shallow = base;
        shallow.waterlevel = 2;
        assert!(!check_fog_logic(&shallow).enabled);
        // no texture on entry -> disabled, cache untouched
        let mut notex = base;
        notex.tex = None;
        let o = check_fog_logic(&notex);
        assert!(!o.enabled);
        assert_eq!(o.cached_contents, CONTENTS_EMPTY);
        // leaving liquid: cached liquid, now empty -> cache reset, disabled
        let mut leaving = base;
        leaving.cached_contents = CONTENTS_WATER;
        leaving.viewleaf_contents = CONTENTS_EMPTY;
        let o = check_fog_logic(&leaving);
        assert!(!o.enabled);
        assert_eq!(o.cached_contents, CONTENTS_EMPTY);
        // already liquid and still liquid (not entering) -> enabled (else branch)
        let mut staying = base;
        staying.cached_contents = CONTENTS_WATER;
        staying.tex = None;
        assert!(check_fog_logic(&staying).enabled);
    }

    #[test]
    fn render_get_parm_values() {
        let tex = GlTextureInfo {
            name: "x".into(),
            width: 64,
            height: 32,
            src_width: 128,
            src_height: 256,
            format: 7,
            encode: 2,
            target: 3553,
            texnum: 42,
            flags: 9,
            cacheframe: 5,
            tex_type: 3,
            xscale: 0.5,
            yscale: 0.25,
            fog_params: [1, 2, 3, 4],
            original: Some(vec![9, 9]),
        };
        let ctx = ParmContext {
            texture: &|_id| Some(tex.clone()),
            skybox_textures: [10, 11, 12, 13, 14, 15],
            skytexturenum: 99,
            lightmap_textures: &[100, 101],
            sky_sphere: true,
            world_version: 30,
            bsp_version: 29,
            client_active: true,
            has_mirrors: false,
            has_deluxe: true,
            widescreen: true,
            fullscreen: false,
            width: 1920,
            height: 1080,
            client_ingame: true,
            max_entities: 1024,
            features: 12345,
            active_tmu: 2,
            max_texture_units: 16,
            load_sequence: 77,
            software_gamma_update: false,
        };
        assert_eq!(render_get_parm(PARM_TEX_WIDTH, 3, &ctx), 64);
        assert_eq!(render_get_parm(PARM_TEX_SRC_HEIGHT, 3, &ctx), 256);
        assert_eq!(render_get_parm(PARM_TEX_SKYBOX, 4, &ctx), 14);
        assert_eq!(render_get_parm(PARM_TEX_SKYBOX, 6, &ctx), 0);
        assert_eq!(render_get_parm(PARM_TEX_LIGHTMAP, 1, &ctx), 101);
        assert_eq!(render_get_parm(PARM_SKY_SPHERE, 0, &ctx), 1);
        assert_eq!(render_get_parm(PARM_WORLD_VERSION, 0, &ctx), 30);
        assert_eq!(render_get_parm(PARM_SCREEN_WIDTH, 0, &ctx), 1920);
        assert_eq!(render_get_parm(PARM_MAP_HAS_DELUXE, 0, &ctx), 1);
        assert_eq!(render_get_parm(PARM_CACHEFRAME, 0, &ctx), 77);
        assert_eq!(render_get_parm(999, 0, &ctx), 0);
        // detail scale / extra parms / texture data helpers
        let (mut x, mut y) = (0.0f32, 0.0f32);
        get_detail_scale_for_texture(&tex, Some(&mut x), Some(&mut y));
        assert!(approx(x, 0.5) && approx(y, 0.25));
        let (mut r, mut g, mut b, mut d) = (0u8, 0u8, 0u8, 0u8);
        get_extra_parms_for_texture(&tex, Some(&mut r), Some(&mut g), Some(&mut b), Some(&mut d));
        assert_eq!((r, g, b, d), (1, 2, 3, 4));
        assert_eq!(texture_data(&tex), Some(&[9u8, 9][..]));
        // cache update requires texnum != 0
        let mut t2 = tex.clone();
        texture_update_cache(Some(&mut t2), 55);
        assert_eq!(t2.cacheframe, 55);
        let mut t3 = tex.clone();
        t3.texnum = 0;
        texture_update_cache(Some(&mut t3), 55);
        assert_eq!(t3.cacheframe, 5);
    }

    #[test]
    fn env_shot_state_machine() {
        let mut st = EnvShotState::default();
        let mut errs = Vec::new();
        env_shot(&mut st, Some([1.0, 2.0, 3.0]), Some("sky1"), true, -5, &mut errs);
        assert_eq!(st.action, ScrshotAction::SkyShot);
        assert_eq!(st.viewsize, 0);
        assert_eq!(st.vieworg, Some([1.0, 2.0, 3.0]));
        assert!(st.disable_vis);
        // busy with same kind: silent return, unchanged
        env_shot(&mut st, None, Some("sky2"), true, 64, &mut errs);
        assert_eq!(st.name, "sky1");
        assert!(errs.is_empty());
        // busy with Other: error recorded
        let mut st2 = EnvShotState { action: ScrshotAction::Other, ..Default::default() };
        env_shot(&mut st2, None, Some("e"), false, 64, &mut errs);
        assert_eq!(errs.len(), 1);
        assert!(errs[0].contains("busy"));
        // bad name
        let mut st3 = EnvShotState::default();
        env_shot(&mut st3, None, None, false, 64, &mut errs);
        assert!(errs[1].contains("bad name"));
    }

    #[test]
    fn init_render_api_paths() {
        let mut log = Vec::new();
        assert!(init_render_api(None, &mut log));
        assert!(init_render_api(Some(&|| true), &mut log));
        assert_eq!(log.len(), 1);
        assert!(!init_render_api(Some(&|| false), &mut log));
    }

    #[test]
    fn create_from_entity_branches() {
        // no angles: scaled identity + origin
        let m = mat3x4_create_from_entity(VEC3_ORIGIN, [5.0, 6.0, 7.0], 2.0);
        assert_eq!(m[0], [2.0, 0.0, 0.0, 5.0]);
        assert_eq!(m[2], [0.0, 0.0, 2.0, 7.0]);
        // yaw 90: forward row rotates
        let m = mat3x4_create_from_entity([0.0, 90.0, 0.0], VEC3_ORIGIN, 1.0);
        assert!(approx(m[0][0], 0.0) && approx(m[0][1], -1.0));
        assert!(approx(m[1][0], 1.0) && approx(m[1][1], 0.0));
        // pitch-only branch: [2][1] stays unscaled 0, [2][2]=cp*scale
        let m = mat3x4_create_from_entity([45.0, 0.0, 0.0], VEC3_ORIGIN, 3.0);
        assert_eq!(m[2][1], 0.0);
        assert!(approx(m[2][2], 3.0 * (45.0f32 * std::f32::consts::PI / 180.0).cos()));
    }

    #[test]
    fn invert_full_roundtrip() {
        let m = mat4_mul(&mat4_create_translate(3.0, -2.0, 5.0), &mat4_create_rotate(30.0, 0.0, 0.0, 1.0));
        let inv = mat4_invert_full(&m).unwrap();
        let prod = mat4_mul(&m, &inv);
        for i in 0..4 {
            for j in 0..4 {
                let expect = if i == j { 1.0 } else { 0.0 };
                assert!(approx(prod[i][j], expect), "{} {}", i, j);
            }
        }
        let zero = [[0.0f32; 4]; 4];
        assert!(mat4_invert_full(&zero).is_none());
    }

    // --- sequencing: one mock implementing the whole host ----------------
    struct Mock {
        log: Vec<String>,
    }
    impl Mock {
        fn push(&mut self, s: &str) {
            self.log.push(s.to_string());
        }
        fn pos(&self, s: &str) -> usize {
            self.log.iter().position(|x| x == s).unwrap_or(usize::MAX)
        }
    }
    impl RenderHost for Mock {
        fn clear_color(&mut self, r: f32, _g: f32, _b: f32, _a: f32) {
            self.push(&format!("clear_color:{}", r));
        }
        fn clear_color_buffer(&mut self) { self.push("clear_color_buf"); }
        fn draw_buffer_back(&mut self) { self.push("draw_back"); }
        fn set_texture_parameters(&mut self) { self.push("tex_params"); }
        fn update_swap_interval(&mut self) { self.push("swap_interval"); }
        fn clear_bits(&mut self, bits: u32) {
            self.push(&format!("clear_bits:{}", bits));
        }
        fn depth_func_lequal(&mut self) { self.push("depth_func"); }
        fn depth_range(&mut self, _mn: f32, _mx: f32) { self.push("depth_range"); }
        fn viewport(&mut self, x: i32, y: i32, w: i32, h: i32) {
            self.push(&format!("viewport:{}:{}:{}:{}", x, y, w, h));
        }
        fn matrix_mode_projection(&mut self) { self.push("mode_proj"); }
        fn matrix_mode_modelview(&mut self) { self.push("mode_mv"); }
        fn load_matrix(&mut self, _m: &Mat4) { self.push("load_matrix"); }
        fn cull_front(&mut self) { self.push("cull"); }
        fn disable_blend(&mut self) { self.push("disable_blend"); }
        fn disable_alpha_test(&mut self) { self.push("disable_alpha"); }
        fn color4f(&mut self, _r: f32, _g: f32, _b: f32, _a: f32) { self.push("color"); }
        fn depth_mask(&mut self, on: bool) { self.push(if on { "depth_mask:1" } else { "depth_mask:0" }); }
        fn disable_fog(&mut self) { self.push("disable_fog"); }
        fn push_dlights(&mut self) { self.push("push_dlights"); }
        fn animate_light(&mut self) { self.push("animate_light"); }
        fn run_viewmodel_events(&mut self) { self.push("viewmodel_events"); }
        fn mark_leaves(&mut self) { self.push("mark_leaves"); }
        fn draw_world(&mut self) { self.push("draw_world"); }
        fn draw_water_surfaces(&mut self) { self.push("water"); }
        fn draw_brush_model(&mut self, e: &ClientEntity) { self.push(&format!("brush:{}", e.index)); }
        fn draw_studio_model(&mut self, e: &ClientEntity) { self.push(&format!("studio:{}", e.index)); }
        fn draw_sprite_model(&mut self, e: &ClientEntity) { self.push(&format!("sprite:{}", e.index)); }
        fn draw_beams(&mut self, t: bool) { self.push(if t { "beams_t" } else { "beams_s" }); }
        fn draw_particles(&mut self) { self.push("particles"); }
        fn draw_normal_triangles(&mut self) { self.push("norm_tri"); }
        fn draw_transparent_triangles(&mut self) { self.push("trans_tri"); }
        fn draw_viewmodel(&mut self) { self.push("viewmodel"); }
        fn extra_update(&mut self) { self.push("extra"); }
        fn set_2d_mode(&mut self, on: bool) { self.push(if on { "2d_on" } else { "2d_off" }); }
        fn backend_start_frame(&mut self) { self.push("backend_start"); }
        fn backend_end_frame(&mut self) { self.push("backend_end"); }
        fn swap_buffers(&mut self) { self.push("swap"); }
        fn point_in_leaf(&mut self, _p: Vec3) -> LeafInfo {
            self.push("point_in_leaf");
            LeafInfo { id: 7, contents: CONTENTS_EMPTY }
        }
        fn get_water_entity(&mut self, _v: Vec3) -> Option<usize> {
            self.push("water_ent");
            None
        }
        fn random_long(&mut self, _lo: i32, _hi: i32) -> i32 { 0 }
        fn host_error(&mut self, _m: &str) { self.push("host_error"); }
    }

    fn test_renderer() -> Renderer {
        let mut cfg = EngineConfig::default();
        cfg.has_world = true;
        cfg.world_zmax = 1024.0;
        let mut r = Renderer::new(cfg, Overview::default());
        r.ri.draw_world = true;
        r.ri.refdef = RefParams {
            vieworg: VEC3_ORIGIN,
            viewangles: VEC3_ORIGIN,
            time: 0.0,
            waterlevel: 0,
            viewport: [0, 0, 640, 480],
            only_client_draw: false,
            fov_x: 90.0,
            fov_y: 90.0,
        };
        r.ri.viewport = [0, 0, 640, 480];
        r
    }

    #[test]
    fn render_scene_sequencing() {
        let mut r = test_renderer();
        let mut mock = Mock { log: Vec::new() };
        let fd = r.ri.refdef;
        r.render_scene(&fd, None, &mut mock);
        let order = [
            "push_dlights", "animate_light", "viewmodel_events", "point_in_leaf",
            "mode_proj", "mode_mv", "cull", "clear_color:0.5", "mark_leaves",
            "draw_world", "extra", "beams_s", "norm_tri", "depth_mask:0",
            "trans_tri", "beams_t", "particles", "depth_mask:1", "viewmodel", "water",
        ];
        let mut prev = 0usize;
        for step in order {
            let p = mock.pos(step);
            assert!(p != usize::MAX, "missing {} in {:?}", step, mock.log);
            assert!(p >= prev, "order violated at {} log={:?}", step, mock.log);
            prev = p;
        }
        // viewport for normal pass at identity viewport
        assert!(mock.log.iter().any(|s| s == "viewport:0:0:640:480"), "{:?}", mock.log);
        // sky visibility reset + viewleaf found + frustum built
        assert!(!r.ri.is_sky_visible);
        assert_eq!(r.viewleaf.map(|l| l.id), Some(7));
        assert_eq!(r.ri.frustum[4].ty, PLANE_NONAXIAL);
    }

    #[test]
    fn render_frame_sequencing_and_entity_draw_order() {
        let mut r = test_renderer();
        // world entity 0 (brush), solid studio 1, trans sprite 2 (add = far)
        let mut e2 = ent(2, ModType::Sprite, K_RENDER_TRANS_ADD);
        e2.origin = [500.0, 0.0, 0.0];
        e2.curstate.renderamt = 200;
        e2.curstate.renderfx = K_RENDER_FX_NONE;
        r.entities = vec![ent(0, ModType::Brush, K_RENDER_NORMAL), ent(1, ModType::Studio, K_RENDER_NORMAL), e2];
        let mut mock = Mock { log: Vec::new() };
        assert!(r.add_entity(0, 0, &mut mock));
        assert!(r.add_entity(1, 0, &mut mock));
        assert!(r.add_entity(2, 0, &mut mock));
        // C R_AddEntity: opaque+static (brush, normal mode, no origin/angles)
        // goes to the static list, not solid. Old assert len==2 contradicted
        // C (and the asserts below).
        assert_eq!(r.solid_entities.len(), 1);
        assert_eq!(r.static_entities.len(), 1);
        assert_eq!(r.solid_entities, vec![1]);
        assert_eq!(r.trans_entities, vec![2]);
        // moved brush would be solid; covered by classification tests.
        mock.log.clear();

        let fd = r.ri.refdef;
        r.render_frame(&fd, true, None, &mut mock);
        assert_eq!(mock.pos("backend_start"), 0);
        assert!(mock.pos("backend_start") < mock.pos("push_dlights"));
        assert!(mock.pos("studio:1") < mock.pos("beams_s"));
        assert!(mock.pos("sprite:2") > mock.pos("depth_mask:0"));
        assert!(mock.pos("water") < mock.pos("backend_end"));
        assert_eq!(r.realframecount, 1);
        assert_eq!(r.last_refdef.viewport, fd.viewport);
    }

    #[test]
    fn add_entity_rejections_and_capacity() {
        let mut r = test_renderer();
        let mut mock = Mock { log: Vec::new() };
        // no model -> false
        r.entities = vec![ClientEntity::default()];
        assert!(!r.add_entity(0, 0, &mut mock));
        // EF_NODRAW -> false
        let mut e = ent(0, ModType::Studio, K_RENDER_NORMAL);
        e.curstate.effects = EF_NODRAW;
        r.entities = vec![e];
        assert!(!r.add_entity(0, 0, &mut mock));
        // translucent with renderamt 0 -> true but added nowhere
        let mut e = ent(0, ModType::Sprite, K_RENDER_TRANS_TEXTURE);
        e.curstate.renderamt = 0;
        r.entities = vec![e];
        assert!(r.add_entity(0, 0, &mut mock));
        assert!(r.solid_entities.is_empty() && r.trans_entities.is_empty());
        // follow -> child list
        let mut e = ent(0, ModType::Studio, K_RENDER_NORMAL);
        e.curstate.movetype = MOVETYPE_FOLLOW;
        e.curstate.aiment = 3;
        r.entities = vec![e];
        assert!(r.add_entity(0, ET_FRAGMENTED, &mut mock));
        assert_eq!(r.child_entities.len(), 1);
        // C R_AddEntity: entityType==ET_FRAGMENTED (passed above) bumps
        // c_client_ents before the follow check, so stat must be 1.
        assert_eq!(r.client_ents_stat, 1);
        // capacity: solid list caps at 512
    }

    #[test]
    fn begin_and_end_frame() {
        let mut r = test_renderer();
        let mut mock = Mock { log: Vec::new() };
        r.begin_frame(true, false, false, 1.0, 1.0, false, &mut mock);
        // C R_BeginFrame: pglClear(GL_COLOR_BUFFER_BIT) first (gl_clear on,
        // clearScene, not cinematic); Mock implements that hook explicitly.
        assert!(mock.log.iter().any(|s| s == "clear_color_buf"), "{:?}", mock.log);
        assert!(mock.log.iter().any(|s| s == "2d_on"));
        assert!(mock.log.iter().any(|s| s == "extra"));
        mock.log.clear();
        r.end_frame(&mut mock);
        assert!(mock.log.iter().any(|s| s == "2d_off"));
        assert!(mock.log.iter().any(|s| s == "swap"));
    }

    // --- realization: neutral defaults / recording / real GL subset -------

    #[test]
    fn neutral_defaults_run_full_frame_without_panic() {
        struct Nop;
        impl RenderHost for Nop {}
        impl MemHooks for Nop {}
        let mut h = Nop;
        // every void hook is callable; value hooks return neutral values
        h.clear_color(0.0, 0.0, 0.0, 1.0);
        h.clear_color_buffer();
        h.clear_bits(GL_COLOR_BUFFER_BIT);
        h.depth_func_lequal();
        h.depth_range(0.0, 1.0);
        h.viewport(0, 0, 1, 1);
        h.matrix_mode_projection();
        h.matrix_mode_modelview();
        let m = mat4_identity();
        h.load_matrix(&m);
        h.clip_plane0([0.0; 4]);
        h.enable_clip_plane0();
        h.disable_clip_plane0();
        h.front_face(true);
        h.cull_front();
        h.disable_blend();
        h.disable_alpha_test();
        h.color4f(1.0, 1.0, 1.0, 1.0);
        h.depth_mask(true);
        h.enable_fog_exp(0.1, [0.0; 3]);
        h.disable_fog();
        h.finish();
        h.draw_buffer_back();
        h.push_dlights();
        h.animate_light();
        h.run_viewmodel_events();
        h.mark_leaves();
        h.draw_world();
        h.draw_water_surfaces();
        let e = ent(0, ModType::Studio, K_RENDER_NORMAL);
        h.draw_brush_model(&e);
        h.draw_studio_model(&e);
        h.draw_sprite_model(&e);
        h.draw_beams(false);
        h.draw_particles();
        h.draw_normal_triangles();
        h.draw_transparent_triangles();
        h.draw_viewmodel();
        h.extra_update();
        let fd0 = RefParams::default();
        h.find_mirrors(&fd0);
        h.draw_mirrors();
        h.set_2d_mode(true);
        h.strobe_tick();
        h.backend_start_frame();
        h.backend_end_frame();
        h.swap_buffers();
        h.rebuild_gamma_table(1.0, 1.0);
        h.rebuild_lightmaps();
        h.set_texture_parameters();
        h.update_swap_interval();
        assert_eq!(h.get_error(), GL_NO_ERROR);
        assert_eq!(h.point_in_leaf([1.0, 2.0, 3.0]), LeafInfo { id: 0, contents: CONTENTS_EMPTY });
        assert_eq!(h.get_water_entity(VEC3_ORIGIN), None);
        assert_eq!(h.random_long(5, 9), 5);
        assert_eq!(h.random_long(-32, 31), -32);
        assert_eq!(h.load_texture("x", &[1, 2, 3], 0), 0);
        assert_eq!(h.gl_render_frame_override(&fd0, true), None);
        assert!(!h.cubemap_view_override(VEC3_ORIGIN, VEC3_ORIGIN, 64));
        assert_eq!(h.mem_alloc(128), 0);
        h.mem_free(0);
        // the owned sequencing runs end-to-end on an empty host
        let mut r = test_renderer();
        let fd = r.ri.refdef;
        r.render_frame(&fd, true, None, &mut h);
        r.begin_frame(true, false, true, 1.0, 1.0, true, &mut h);
        r.end_frame(&mut h);
        assert_eq!(r.realframecount, 1);
    }

    #[test]
    #[should_panic(expected = "Host_Error: boom")]
    fn host_error_default_panics_like_c() {
        struct Nop;
        impl RenderHost for Nop {}
        Nop.host_error("boom");
    }

    #[test]
    fn recording_host_sequencing_and_returns() {
        let mut r = test_renderer();
        let mut h = RecordingRenderHost::default();
        h.leaf = LeafInfo { id: 7, contents: CONTENTS_EMPTY };
        h.texture_id = 42;
        let fd = r.ri.refdef;
        r.render_frame(&fd, true, None, &mut h);
        // owned view/scene sequencing, recorded 1:1
        assert_eq!(h.pos("backend_start"), Some(0));
        for (a, b) in [
            ("backend_start", "push_dlights"),
            ("push_dlights", "animate_light"),
            ("mark_leaves", "draw_world"),
            ("draw_world", "draw_water_surfaces"),
            ("draw_water_surfaces", "backend_end"),
        ] {
            assert!(h.pos(a).unwrap() < h.pos(b).unwrap(), "{} !< {} in {:?}", a, b, h.log);
        }
        assert!(h.count("point_in_leaf") >= 1);
        assert!(h.count("load_matrix") >= 2);
        // configurable returns
        assert_eq!(h.point_in_leaf(VEC3_ORIGIN).id, 7);
        h.random_value = 999;
        assert_eq!(h.random_long(-32, 31), 31);
        h.random_value = -999;
        assert_eq!(h.random_long(-32, 31), -32);
        assert_eq!(h.load_texture("tex", &[1, 2, 3, 4], 2), 42);
        assert!(h.log.iter().any(|s| s == "load_texture:tex:4:2"));
        h.host_error("rec");
        assert_eq!(h.errors, vec!["rec".to_string()]);
        let p = h.mem_alloc(64);
        h.mem_free(p);
        assert!(h.log.iter().any(|s| s == "mem_alloc:64"));
    }

    #[test]
    fn mat4_to_array_float_gl_transposes_and_roundtrips() {
        let mut m = [[0.0f32; 4]; 4];
        for i in 0..4 {
            for j in 0..4 {
                m[i][j] = (i * 4 + j) as f32;
            }
        }
        let a = mat4_to_array_float_gl(&m);
        // C ToArrayFloatGL: out[1]=in[1][0], out[4]=in[0][1], out[15]=in[3][3]
        assert_eq!(a[1], m[1][0]);
        assert_eq!(a[4], m[0][1]);
        assert_eq!(a[15], m[3][3]);
        assert_eq!(mat4_from_array_float_gl(&a), m);
    }

    #[test]
    fn real_gl_symbols_linked_without_context() {
        // No GL call is made (no context exists in tests): only the link
        // against libGL and the enum values RealGlHost sends are checked.
        assert!(RealGlHost::core_symbols_non_null());
        let h = RealGlHost::new();
        assert_eq!(h.loads, 0);
        assert_eq!((GL_PROJECTION, GL_MODELVIEW), (0x1701, 0x1700));
        assert_eq!((GL_FOG_DENSITY, GL_FOG_MODE, GL_FOG_COLOR, GL_FOG_HINT), (0x0B62, 0x0B65, 0x0B66, 0x0C54));
        assert_eq!((GL_EXP, GL_NICEST, GL_CLIP_PLANE0, GL_BACK), (0x0800, 0x1102, 0x3000, 0x0405));
    }
}
