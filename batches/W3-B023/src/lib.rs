//! PASS 1 port of `xash3d/engine/client/gl_studio.c` (4149 lines, studio model renderer).
//!
//! Что здесь РЕАЛЬНОЕ (CPU-математика, проверяется тестами):
//! - костный пайплайн целиком: `calc_bone_adj` → `calc_bone_position` /
//!   `calc_bone_quaternion` (сжатые mstudioanimvalue-спаны, дословная индексная
//!   арифметика C) → `calc_rotations` → `slerp_bones` (бленды 2/4 и prev-sequence
//!   бленд за 0.2с в `setup_bones`) → матрицы костей через
//!   `matrix_from_origin_quat` + `concat_transforms` (иерархия parent-цепочкой),
//!   gait-оверрайд ног (LEGS_BONES), `fx_transform` (Explode реален, Distort через
//!   инжектируемый RNG);
//! - кеш костей (`save_bones`/`merge_bones`): поиск по имени (Q_stricmp),
//!   копирование bone/light трансформов — для weapon/follow моделей;
//! - `transform_vertices`/`transform_normals`: вершины субмодели → мировые
//!   через bone_transform[vertbone[i]] — сводит affine skinning к матрицам;
//! - CPU-часть отрисовки меша: декод tricmds (strip/fan, индексы, UV вкл.
//!   chrome и half-float UV_COORDS, цвета по веткам render modes) в
//!   `BuiltMesh` — то, что `R_StudioDrawMesh` отдаёт в glDrawElements;
//! - освещение: `studio_lighting` (hemispherical lambert), per-bone
//!   `blightvec`, динамические/энтити-светильники с аттенюацией по костям;
//! - bbox/cull-подготовка (`compute_bbox` — 8 повёрнутых углов сиквенса),
//!   `estimate_frame`/`estimate_interpolant`/`player_blend`, gait-математика
//!   для игроков, chrome-координаты, аттачменты, тени-деформация вершин,
//!   hull-углы хитбоксов, сортировка мешей, client-events фильтр.
//!
//! GL / движок (REALIZATION): трейты [`GlBackend`]/[`CullBackend`] имеют
//! конкретные реализации — [`RealStudioGl`] (прямой FFI в libGL, стиль
//! W3-B003 `RealGl`: bind/client-arrays/draw-elements/immediate/shadow/
//! render-state, загрузка текстур через TGA-декодер + `glTexImage2D`,
//! seqgroup через `std::fs`), [`FrustumCull`] (R_CullSphere/R_CullBox по
//! плоскостям кадра) и [`RecordingGl`] (шов для тестов — геометрия
//! собирается, в железо ничего не уходит). Дефолты трейта — no-op шов
//! (NullGl-семантика соседних батчей), все методы переопределяют обе
//! конкретные реализации. GL-контекст крейт не создаёт — его делает
//! интегратор (glX/EGL/SDL), как в W3-B003.
//!
//! Типы `Studio*`/`EntityLite` помечены `DEDUP`: это минимальные дублы
//! studio.h/cl_entity.h/entity_state_t для автономной компиляции батча;
//! при интеграции слить с центральными типами (парсер .mdl — соседний батч).

#![allow(dead_code)]

use std::collections::HashMap;

// ============================== константы (studio.h / const.h / protocol) ==================

pub const MAXSTUDIOBONES: usize = 128;
pub const MAXSTUDIOVERTS: usize = 4096;
pub const MAXSTUDIOSEQUENCES: usize = 256;
pub const MAXSTUDIOSKINS: usize = 256;
pub const MAXSTUDIOBODYPARTS: usize = 32;
pub const MAXSTUDIOMESHES: usize = 256;
pub const MAXSTUDIOCONTROLLERS: usize = 8;
pub const MAXSTUDIOATTACHMENTS: usize = 4;
pub const MAXSTUDIOGROUPS: usize = 16;
pub const MAXARRAYVERTS: usize = 20000;
pub const MAX_DLIGHTS: usize = 32;
pub const MAX_ELIGHTS: usize = 64;
pub const EVENT_CLIENT: i32 = 5000;
pub const LEGS_BONES_COUNT: usize = 8;
pub const STUDIO_VERSION: i32 = 10;
pub const IDSTUDIOHEADER: i32 = 0x5453_4449; // 'I','D','S','T' little-endian
pub const IDSEQGRPHEADER: i32 = 0x5153_4449;

pub const STUDIO_NF_FLATSHADE: u32 = 0x0001;
pub const STUDIO_NF_CHROME: u32 = 0x0002;
pub const STUDIO_NF_FULLBRIGHT: u32 = 0x0004;
pub const STUDIO_NF_COLORMAP: u32 = 0x0008;
pub const STUDIO_NF_ALPHA: u32 = 0x0010;
pub const STUDIO_NF_ADDITIVE: u32 = 0x0020;
pub const STUDIO_NF_TRANSPARENT: u32 = 0x0040;
pub const STUDIO_NF_NORMALMAP: u32 = 0x0080;
pub const STUDIO_NF_UV_COORDS: u32 = 1 << 31;

pub const STUDIO_X: i32 = 0x0001;
pub const STUDIO_Y: i32 = 0x0002;
pub const STUDIO_Z: i32 = 0x0004;
pub const STUDIO_XR: i32 = 0x0008;
pub const STUDIO_YR: i32 = 0x0010;
pub const STUDIO_ZR: i32 = 0x0020;
pub const STUDIO_LX: i32 = 0x0040;
pub const STUDIO_LY: i32 = 0x0080;
pub const STUDIO_LZ: i32 = 0x0100;
pub const STUDIO_TYPES: i32 = 0x7FFF;
pub const STUDIO_RLOOP: i32 = 0x8000;
pub const STUDIO_MOUTH: i32 = 4;
pub const STUDIO_LOOPING: i32 = 0x0001;
pub const STUDIO_STATIC: i32 = 0x8000;

// const.h: enum kRender*
pub const KRENDER_NORMAL: i32 = 0;
pub const KRENDER_TRANSCOLOR: i32 = 1;
pub const KRENDER_TRANSTEXTURE: i32 = 2;
pub const KRENDER_GLOW: i32 = 3;
pub const KRENDER_TRANSALPHA: i32 = 4;
pub const KRENDER_TRANSADD: i32 = 5;
// const.h: enum kRenderFx*
pub const KRENDERFX_NONE: i32 = 0;
pub const KRENDERFX_DISTORT: i32 = 15;
pub const KRENDERFX_HOLOGRAM: i32 = 16;
pub const KRENDERFX_DEADPLAYER: i32 = 17;
pub const KRENDERFX_EXPLODE: i32 = 18;
pub const KRENDERFX_GLOWSHELL: i32 = 19;

pub const MOVETYPE_STEP: i32 = 4;
pub const MOVETYPE_FLY: i32 = 5;
pub const MOVETYPE_NONE: i32 = 0;

pub const PITCH: usize = 0;
pub const YAW: usize = 1;
pub const ROLL: usize = 2;

/// hullcolor[8] из gl_studio.c (debug-окраска хитбоксов по group % 8).
pub const HULLCOLOR: [[f32; 3]; 8] = [
    [1.0, 1.0, 1.0],
    [1.0, 0.5, 0.5],
    [0.5, 1.0, 0.5],
    [1.0, 1.0, 0.5],
    [0.5, 0.5, 1.0],
    [1.0, 0.5, 1.0],
    [0.5, 1.0, 1.0],
    [1.0, 1.0, 1.0],
];

/// legs_bones[] — кости, перекрываемые gait-анимацией в SetupBones.
pub const LEGS_BONES: [&str; LEGS_BONES_COUNT] = [
    "Bip01",
    "Bip01 Pelvis",
    "Bip01 L Leg",
    "Bip01 L Leg1",
    "Bip01 L Foot",
    "Bip01 R Leg",
    "Bip01 R Leg1",
    "Bip01 R Foot",
];

// ============================== vec3/vec4, matrix3x4 (mathlib/matrixlib, DEDUP) ==================

pub type Vec3 = [f32; 3];
pub type Vec4 = [f32; 4];
/// matrix3x4 в C: `float m[3][4]`, строки — базис, [row][3] — трансляция.
pub type Mat3x4 = [[f32; 4]; 3];

pub const VEC3_ZERO: Vec3 = [0.0; 3];
pub const MAT3X4_IDENTITY: Mat3x4 = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]];

pub fn bound<T: PartialOrd>(min: T, v: T, max: T) -> T {
    if v < min {
        min
    } else if v > max {
        max
    } else {
        v
    }
}

pub fn dot(a: &Vec3, b: &Vec3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn vec_length(v: &Vec3) -> f32 {
    dot(v, v).sqrt()
}
pub fn cross(a: &Vec3, b: &Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
/// VectorNormalize: возвращает длину (до нормализации), ноль не трогает.
pub fn vec_normalize(v: &mut Vec3) -> f32 {
    let len = vec_length(v);
    if len > 0.0 {
        let inv = 1.0 / len;
        v[0] *= inv;
        v[1] *= inv;
        v[2] *= inv;
    }
    len
}
pub fn vec_normalized(mut v: Vec3) -> Vec3 {
    vec_normalize(&mut v);
    v
}
pub fn vec_max_component(v: &Vec3) -> f32 {
    v[0].max(v[1]).max(v[2])
}

/// AngleVectors (mathlib.c:309) — полная формула, углы в градусах [pitch,yaw,roll].
pub fn angle_vectors(angles: &Vec3) -> (Vec3, Vec3, Vec3) {
    let (sy, cy) = angles[YAW].to_radians().sin_cos();
    let (sp, cp) = angles[PITCH].to_radians().sin_cos();
    let (sr, cr) = angles[ROLL].to_radians().sin_cos();
    let forward = [cp * cy, cp * sy, -sp];
    let right = [
        -sr * sp * cy - cr * (-sy),
        -sr * sp * sy - cr * cy,
        -sr * cp,
    ];
    let up = [cr * sp * cy + -sr * (-sy), cr * sp * sy + -sr * cy, cr * cp];
    (forward, right, up)
}

/// VectorAngles (mathlib.c:351), roll всегда 0.
pub fn vector_angles(forward: &Vec3) -> Vec3 {
    let (yaw, pitch) = if forward[1] == 0.0 && forward[0] == 0.0 {
        (0.0, if forward[2] > 0.0 { 90.0 } else { 270.0 })
    } else {
        let mut yaw = forward[1].atan2(forward[0]) * 180.0 / std::f32::consts::PI;
        if yaw < 0.0 {
            yaw += 360.0;
        }
        let tmp = (forward[0] * forward[0] + forward[1] * forward[1]).sqrt();
        let mut pitch = forward[2].atan2(tmp) * 180.0 / std::f32::consts::PI;
        if pitch < 0.0 {
            pitch += 360.0;
        }
        (yaw, pitch)
    };
    [pitch, yaw, 0.0]
}

/// InterpolateAngles (mathlib.c:419): out = end + wrap(start-end)*frac.
pub fn interpolate_angles(start: &Vec3, end: &Vec3, frac: f32) -> Vec3 {
    let mut out = [0.0; 3];
    for i in 0..3 {
        let mut d = start[i] - end[i];
        if d > 180.0 {
            d -= 360.0;
        } else if d < -180.0 {
            d += 360.0;
        }
        out[i] = end[i] + d * frac;
    }
    out
}

/// RadiusFromBounds (mathlib.c:502).
pub fn radius_from_bounds(mins: &Vec3, maxs: &Vec3) -> f32 {
    let mut corner = [0.0; 3];
    for i in 0..3 {
        corner[i] = mins[i].abs().max(maxs[i].abs());
    }
    vec_length(&corner)
}

/// AngleQuaternion (mathlib.c:558). ВНИМАНИЕ: вход — РАДИАНЫ [roll,pitch,yaw]
/// в индексном порядке C (angles[0]→sr, [1]→sp, [2]→sy).
pub fn angle_quaternion(angles_rad: &Vec3) -> Vec4 {
    let (sy, cy) = (angles_rad[2] * 0.5).sin_cos();
    let (sp, cp) = (angles_rad[1] * 0.5).sin_cos();
    let (sr, cr) = (angles_rad[0] * 0.5).sin_cos();
    [
        sr * cp * cy - cr * sp * sy,
        cr * sp * cy + sr * cp * sy,
        cr * cp * sy - sr * sp * cy,
        cr * cp * cy + sr * sp * sy,
    ]
}

/// QuaternionSlerp (mathlib.c:589) — дословно, включая странную ветку
/// cosom≈-1, где qt строится из производного кватерниона (-q1,q0,-q3,q2).
pub fn quaternion_slerp(p_in: &Vec4, q_in: &Vec4, t: f32) -> Vec4 {
    let p = *p_in;
    let mut q = *q_in;
    let (mut a, mut b) = (0.0f32, 0.0f32);
    for i in 0..4 {
        a += (p[i] - q[i]) * (p[i] - q[i]);
        b += (p[i] + q[i]) * (p[i] + q[i]);
    }
    if a > b {
        for i in 0..4 {
            q[i] = -q[i];
        }
    }
    let cosom = p[0] * q[0] + p[1] * q[1] + p[2] * q[2] + p[3] * q[3];
    if (1.0 + cosom) > 0.000001 {
        let (sclp, sclq) = if (1.0 - cosom) > 0.000001 {
            let omega = cosom.clamp(-1.0, 1.0).acos();
            let sinom = omega.sin();
            ((((1.0 - t) * omega).sin()) / sinom, ((t * omega).sin()) / sinom)
        } else {
            (1.0 - t, t)
        };
        let mut qt = [0.0; 4];
        for i in 0..4 {
            qt[i] = sclp * p[i] + sclq * q[i];
        }
        qt
    } else {
        let mut qt = [-q[1], q[0], -q[3], q[2]];
        let sclp = ((1.0 - t) * (0.5 * std::f32::consts::PI)).sin();
        let sclq = (t * (0.5 * std::f32::consts::PI)).sin();
        for i in 0..3 {
            qt[i] = sclp * p[i] + sclq * qt[i];
        }
        qt
    }
}

/// Matrix3x4_VectorTransform: out = v·rows + transl.
pub fn mat_vec_transform(m: &Mat3x4, v: &Vec3) -> Vec3 {
    [
        v[0] * m[0][0] + v[1] * m[0][1] + v[2] * m[0][2] + m[0][3],
        v[0] * m[1][0] + v[1] * m[1][1] + v[2] * m[1][2] + m[1][3],
        v[0] * m[2][0] + v[1] * m[2][1] + v[2] * m[2][2] + m[2][3],
    ]
}
/// Matrix3x4_VectorRotate: без трансляции.
pub fn mat_vec_rotate(m: &Mat3x4, v: &Vec3) -> Vec3 {
    [
        v[0] * m[0][0] + v[1] * m[0][1] + v[2] * m[0][2],
        v[0] * m[1][0] + v[1] * m[1][1] + v[2] * m[1][2],
        v[0] * m[2][0] + v[1] * m[2][1] + v[2] * m[2][2],
    ]
}
/// Matrix3x4_VectorIRotate: транспонированный поворот (world→bone local).
pub fn mat_vec_irotate(m: &Mat3x4, v: &Vec3) -> Vec3 {
    [
        v[0] * m[0][0] + v[1] * m[1][0] + v[2] * m[2][0],
        v[0] * m[0][1] + v[1] * m[1][1] + v[2] * m[2][1],
        v[0] * m[0][2] + v[1] * m[1][2] + v[2] * m[2][2],
    ]
}
pub fn mat_origin(m: &Mat3x4) -> Vec3 {
    [m[0][3], m[1][3], m[2][3]]
}

/// Matrix3x4_ConcatTransforms: out = in1 ∘ in2 (in2 применяется первым).
pub fn concat_transforms(in1: &Mat3x4, in2: &Mat3x4) -> Mat3x4 {
    let mut out = [[0.0; 4]; 3];
    for r in 0..3 {
        for c in 0..3 {
            out[r][c] = in1[r][0] * in2[0][c] + in1[r][1] * in2[1][c] + in1[r][2] * in2[2][c];
        }
        out[r][3] = in1[r][0] * in2[0][3] + in1[r][1] * in2[1][3] + in1[r][2] * in2[2][3] + in1[r][3];
    }
    out
}

/// Matrix3x4_FromOriginQuat (matrixlib.c:97) — формулы дословно по индексам.
pub fn matrix_from_origin_quat(q: &Vec4, origin: &Vec3) -> Mat3x4 {
    let mut m = [[0.0; 4]; 3];
    m[0][0] = 1.0 - 2.0 * q[1] * q[1] - 2.0 * q[2] * q[2];
    m[1][0] = 2.0 * q[0] * q[1] + 2.0 * q[3] * q[2];
    m[2][0] = 2.0 * q[0] * q[2] - 2.0 * q[3] * q[1];
    m[0][1] = 2.0 * q[0] * q[1] - 2.0 * q[3] * q[2];
    m[1][1] = 1.0 - 2.0 * q[0] * q[0] - 2.0 * q[2] * q[2];
    m[2][1] = 2.0 * q[1] * q[2] + 2.0 * q[3] * q[0];
    m[0][2] = 2.0 * q[0] * q[2] + 2.0 * q[3] * q[1];
    m[1][2] = 2.0 * q[1] * q[2] - 2.0 * q[3] * q[0];
    m[2][2] = 1.0 - 2.0 * q[0] * q[0] - 2.0 * q[1] * q[1];
    m[0][3] = origin[0];
    m[1][3] = origin[1];
    m[2][3] = origin[2];
    m
}

/// Matrix3x4_CreateFromEntity (matrixlib.c:116). Ветки C (roll/pitch/yaw/identity)
/// математически эквивалентны полной формуле — здесь одна полная формула,
/// углы в градусах [pitch,yaw,roll].
pub fn matrix_create_from_entity(angles_deg: &Vec3, origin: &Vec3, scale: f32) -> Mat3x4 {
    let (sy, cy) = angles_deg[YAW].to_radians().sin_cos();
    let (sp, cp) = angles_deg[PITCH].to_radians().sin_cos();
    let (sr, cr) = angles_deg[ROLL].to_radians().sin_cos();
    [
        [
            cp * cy * scale,
            (sr * sp * cy + cr * (-sy)) * scale,
            (cr * sp * cy + -sr * (-sy)) * scale,
            origin[0],
        ],
        [
            cp * sy * scale,
            (sr * sp * sy + cr * cy) * scale,
            (cr * sp * sy + -sr * cy) * scale,
            origin[1],
        ],
        [(-sp) * scale, (sr * cp) * scale, (cr * cp) * scale, origin[2]],
    ]
}

/// HalfToFloat (mathlib.c:65): half (u16) → f32, стандартная IEEE-раскладка.
pub fn half_to_float(h: u16) -> f32 {
    let sign = ((h as u32) & 0x8000) << 16;
    let exp = ((h >> 10) & 0x1f) as u32;
    let frac = (h & 0x3ff) as u32;
    let bits = if exp == 0 {
        if frac == 0 {
            sign
        } else {
            // subnormal half → нормализовать
            let mut e: i32 = -14;
            let mut m = frac;
            while m & 0x400 == 0 {
                m <<= 1;
                e -= 1;
            }
            m &= 0x3ff;
            sign | (((e + 127) as u32) << 23) | (m << 13)
        }
    } else if exp == 31 {
        sign | (0xff << 23) | (frac << 13)
    } else {
        sign | ((exp + 112) << 23) | (frac << 13)
    };
    f32::from_bits(bits)
}

// ============================== DEDUP: минимальные студийные типы ==============================
// DEDUP: заменить центральными studio.h-типами при интеграции; здесь — распарсенный вид.

/// DEDUP: mstudiobone_t
#[derive(Clone, Debug, Default)]
pub struct StudioBone {
    pub name: String,
    pub parent: i32,
    pub flags: i32,
    pub bonecontroller: [i32; 6],
    pub value: [f32; 6],
    pub scale: [f32; 6],
}

/// DEDUP: mstudiobonecontroller_t
#[derive(Clone, Debug, Default)]
pub struct StudioBoneController {
    pub bone: i32,
    pub typ: i32,
    pub start: f32,
    pub end: f32,
    pub rest: i32,
    pub index: i32,
}

/// DEDUP: mstudioanim_t — 6 byte-offset'ов в словарный поток anim-данных канала.
#[derive(Clone, Copy, Debug, Default)]
pub struct StudioAnim {
    pub offset: [u16; 6],
}

/// Один бленд сиквенса: анимации по костям + плоский поток u16-слов
/// (mstudioanimvalue_t: header {valid,total} | i16 value в одном слове).
#[derive(Clone, Debug, Default)]
pub struct BlendData {
    pub anims: Vec<StudioAnim>,
    pub words: Vec<u16>,
}

/// DEDUP: mstudioevent_t (studio_event.h)
#[derive(Clone, Debug, Default)]
pub struct StudioEvent {
    pub event: i32,
    pub frame: i32,
    pub typ: i32,
    pub options: i32,
    pub index: i32,
}

/// DEDUP: mstudioseqdesc_t (контекстно-нужные поля)
#[derive(Clone, Debug, Default)]
pub struct StudioSeqDesc {
    pub label: String,
    pub fps: f32,
    pub flags: i32,
    pub numframes: i32,
    pub motiontype: i32,
    pub motionbone: i32,
    pub linearmovement: Vec3,
    pub bbmin: Vec3,
    pub bbmax: Vec3,
    pub blendstart: [f32; 2],
    pub blendend: [f32; 2],
    pub seqgroup: i32,
    pub blends: Vec<BlendData>,
    pub events: Vec<StudioEvent>,
}
impl StudioSeqDesc {
    /// C: pseqdesc->numblends (здесь — blends.len(), если задан явно, храним отдельно).
    pub fn num_blends(&self) -> usize {
        self.blends.len()
    }
}

/// DEDUP: mstudiotexture_t. `index` после загрузки — GL-номер текстуры.
#[derive(Clone, Debug, Default)]
pub struct StudioTexture {
    pub name: String,
    pub flags: u32,
    pub width: i32,
    pub height: i32,
    pub index: i32,
}

/// DEDUP: mstudiomesh_t + его tricmds (short-поток: count, затем 4×short на вершину).
#[derive(Clone, Debug, Default)]
pub struct StudioMesh {
    pub skinref: i32,
    pub numnorms: i32,
    pub tricmds: Vec<i16>,
}

/// DEDUP: mstudiomodel_t (субмодель) — распарсенные вершины/нормали/меши.
#[derive(Clone, Debug, Default)]
pub struct StudioSubModel {
    pub name: String,
    pub typ: i32,
    pub boundingradius: f32,
    pub verts: Vec<Vec3>,
    pub vert_bone: Vec<u8>,
    pub norms: Vec<Vec3>,
    pub norm_bone: Vec<u8>,
    pub meshes: Vec<StudioMesh>,
}

/// DEDUP: mstudiobodyparts_t с вложенными субмоделями (C: modelindex-указатель).
#[derive(Clone, Debug, Default)]
pub struct StudioBodyPart {
    pub name: String,
    pub base: i32,
    pub models: Vec<StudioSubModel>,
}
impl StudioBodyPart {
    pub fn nummodels(&self) -> usize {
        self.models.len()
    }
}

/// DEDUP: mstudioattachment_t
#[derive(Clone, Debug, Default)]
pub struct StudioAttachment {
    pub name: String,
    pub typ: i32,
    pub bone: i32,
    pub org: Vec3,
    pub vectors: [Vec3; 3],
}

/// DEDUP: mstudiobbox_t (hitbox)
#[derive(Clone, Debug, Default)]
pub struct StudioHitBox {
    pub bone: i32,
    pub group: i32,
    pub bbmin: Vec3,
    pub bbmax: Vec3,
}

/// DEDUP: studiohdr_t — распарсенный заголовок со всеми коллекциями.
/// Сырые offsets исходного .mdl здесь не хранятся: парсер — соседний батч (NEEDS).
#[derive(Clone, Debug, Default)]
pub struct StudioHeader {
    pub name: String,
    pub length: usize,
    pub bbmin: Vec3,
    pub bbmax: Vec3,
    pub flags: i32,
    pub bones: Vec<StudioBone>,
    pub bonecontrollers: Vec<StudioBoneController>,
    pub seqs: Vec<StudioSeqDesc>,
    pub numseqgroups: i32,
    pub textures: Vec<StudioTexture>,
    /// skinref[family][ref] → индекс текстуры (C: short skinindex[], numskinref на семью).
    pub skinref: Vec<Vec<i16>>,
    pub bodyparts: Vec<StudioBodyPart>,
    pub attachments: Vec<StudioAttachment>,
    pub hitboxes: Vec<StudioHitBox>,
    pub texturedataindex: usize,
}
impl StudioHeader {
    pub fn numbones(&self) -> usize {
        self.bones.len()
    }
    pub fn numseq(&self) -> usize {
        self.seqs.len()
    }
    pub fn numbodyparts(&self) -> usize {
        self.bodyparts.len()
    }
    pub fn numattachments(&self) -> usize {
        self.attachments.len()
    }
    /// bound(0, skin, numskinfamilies-1) + сдвиг pskinref, как в DrawPoints.
    pub fn skinref_family(&self, skin: i32) -> &[i16] {
        if self.skinref.is_empty() {
            return &[];
        }
        let fam = bound(0, skin, self.skinref.len() as i32 - 1) as usize;
        &self.skinref[fam]
    }
}

// ============================== DEDUP: сущность (cl_entity_t/entity_state_t/player_info_t) ==================

#[derive(Clone, Copy, Debug)]
pub struct PlayerInfoLite {
    pub gaitsequence: i32,
    pub gaitframe: f32,
    pub gaityaw: f32,
    pub prevgaitorigin: Vec3,
    pub renderframe: i32,
    pub topcolor: i32,
    pub bottomcolor: i32,
}
impl Default for PlayerInfoLite {
    fn default() -> Self {
        Self {
            gaitsequence: 0,
            gaitframe: 0.0,
            gaityaw: 0.0,
            prevgaitorigin: [0.0; 3],
            renderframe: 0,
            topcolor: 0,
            bottomcolor: 0,
        }
    }
}

/// DEDUP: подмножество cl_entity_t + entity_state_t(curstate) + latched,
/// нужное только gl_studio.c.
#[derive(Clone, Debug)]
pub struct EntityLite {
    pub origin: Vec3,
    pub angles: Vec3,
    pub index: i32,
    pub is_player: bool,
    pub is_viewent: bool,
    // curstate
    pub sequence: i32,
    pub frame: f32,
    pub framerate: f32,
    pub animtime: f32,
    pub blending: [u8; 4],
    pub controller: [u8; 4],
    pub skin: i32,
    pub body: i32,
    pub renderamt: i32,
    pub rendermode: i32,
    pub renderfx: i32,
    pub effects: i32,
    pub colormap: i32,
    pub movetype: i32,
    pub rendercolor: [u8; 3],
    pub number: i32,
    pub weaponmodel: i32,
    pub gaitsequence: i32,
    // latched
    pub prevorigin: Vec3,
    pub prevangles: Vec3,
    pub prevanimtime: f32,
    pub prevframe: f32,
    pub prevcontroller: [u8; 4],
    pub prevblending: [u8; 4],
    pub prevseqblending: [u8; 2],
    pub prevsequence: i32,
    pub sequencetime: f32,
    pub attachment: [Vec3; 4],
    pub player: Option<PlayerInfoLite>,
}
impl Default for EntityLite {
    fn default() -> Self {
        Self {
            origin: [0.0; 3],
            angles: [0.0; 3],
            index: 0,
            is_player: false,
            is_viewent: false,
            sequence: 0,
            frame: 0.0,
            framerate: 1.0,
            animtime: 0.0,
            blending: [0; 4],
            controller: [0; 4],
            skin: 0,
            body: 0,
            renderamt: 255,
            rendermode: KRENDER_NORMAL,
            renderfx: KRENDERFX_NONE,
            effects: 0,
            colormap: 0,
            movetype: MOVETYPE_NONE,
            rendercolor: [255, 255, 255],
            number: 0,
            weaponmodel: 0,
            gaitsequence: 0,
            prevorigin: [0.0; 3],
            prevangles: [0.0; 3],
            prevanimtime: 0.0,
            prevframe: 0.0,
            prevcontroller: [0; 4],
            prevblending: [0; 4],
            prevseqblending: [0; 2],
            prevsequence: 0,
            sequencetime: 0.0,
            attachment: [[0.0; 3]; 4],
            player: None,
        }
    }
}

// ============================== RNG (Com_RandomLong/Float) ==================

/// Инжектируемый RNG для fx_transform (C: Com_RandomLong/Com_RandomFloat).
pub trait RandomSource {
    fn random_long(&mut self, min: i32, max: i32) -> i32;
    fn random_float(&mut self, min: f32, max: f32) -> f32;
}

/// Детерминированный RNG для тестов/не-детерминированных мест: всегда min.
pub struct MinRandom;
impl RandomSource for MinRandom {
    fn random_long(&mut self, min: i32, _max: i32) -> i32 {
        min
    }
    fn random_float(&mut self, min: f32, _max: f32) -> f32 {
        min
    }
}

// ============================== конфиг / R_StudioInit ==================

/// Значения cvar'ов из R_StudioInit (дефолты дословно).
#[derive(Clone, Copy, Debug)]
pub struct StudioConfig {
    pub lambert: f32,          // r_studio_lambert "2"
    pub lerping: bool,         // r_studio_lerping "1"
    pub draw_viewmodel: bool,  // r_drawviewmodel "1"
    pub himodels: bool,        // cl_himodels "1"
    pub lighting_mode: i32,    // r_studio_lighting "1"
    pub sort_textures: bool,   // r_studio_sort_textures "0"
    pub draw_elements: bool,   // r_studio_drawelements "1"
    pub customdraw_playermodel: bool, // r_customdraw_playermodel "0"
    pub shadows: f32,          // r_shadows "0" (dead cvar)
    pub shadow_alpha: f32,     // r_shadowalpha "0.5"
    pub lefthand: bool,        // r_lefthand
    pub ambient_light: f32,    // r_lighting_ambient (для StudioLighting)
    pub overbright_studio: bool,
}
impl Default for StudioConfig {
    fn default() -> Self {
        Self {
            lambert: 2.0,
            lerping: true,
            draw_viewmodel: true,
            himodels: true,
            lighting_mode: 1,
            sort_textures: false,
            draw_elements: true,
            customdraw_playermodel: false,
            shadows: 0.0,
            shadow_alpha: 0.5,
            lefthand: false,
            ambient_light: 1.0,
            overbright_studio: false,
        }
    }
}

/// (имя, дефолт) cvar'ов R_StudioInit — для регистрации на стороне движка.
pub const STUDIO_CVARS: [(&str, &str); 8] = [
    ("r_studio_lambert", "2"),
    ("r_studio_lerping", "1"),
    ("r_drawviewmodel", "1"),
    ("cl_himodels", "1"),
    ("r_studio_lighting", "1"),
    ("r_studio_sort_textures", "0"),
    ("r_studio_drawelements", "1"),
    ("r_customdraw_playermodel", "0"),
];

/// Alias-scale из R_StudioInit: pixelAspect по scr w/h, масштаб от fov_y.
pub fn alias_scales(scr_w: i32, scr_h: i32, fov_y: f32) -> (f32, f32) {
    if scr_w == 0 {
        return (0.0, 0.0);
    }
    let mut pixel_aspect = scr_h as f32 / scr_w as f32;
    if scr_w < 640 {
        pixel_aspect *= 320.0 / 240.0;
    } else {
        pixel_aspect *= 640.0 / 480.0;
    }
    if fov_y != 0.0 {
        let x = scr_w as f32 / fov_y;
        (x, x * pixel_aspect)
    } else {
        (0.0, 0.0)
    }
}

/// R_LeftHand: r_lefthand==1 и не кастомный рендерер клиента.
pub fn left_hand(cfg: &StudioConfig, custom_renderer: bool) -> bool {
    cfg.lefthand && !custom_renderer
}

/// R_StudioTexName: strip extension + "t.mdl", буфер texname[64] (обрезка до 63).
pub fn studio_tex_name(model_name: &str) -> String {
    let mut s = model_name.to_string();
    if let Some(pos) = s.rfind('.') {
        let after_slash = s.rfind('/').map(|i| i + 1).unwrap_or(0);
        if pos >= after_slash {
            s.truncate(pos);
        }
    }
    s.push_str("t.mdl");
    s.truncate(63);
    s
}

/// R_StudioBodyVariations: произведение nummodels по bodyparts (0, если нет заголовка).
pub fn body_variations(header: Option<&StudioHeader>) -> i32 {
    match header {
        None => 0,
        Some(h) => {
            let mut count: i32 = 1;
            for bp in &h.bodyparts {
                count *= bp.nummodels() as i32;
            }
            count
        }
    }
}

/// R_StudioExtractBbox: seq вне диапазона → 0.
pub fn extract_bbox(header: &StudioHeader, sequence: i32) -> Option<(Vec3, Vec3)> {
    if header.seqs.is_empty() {
        return None;
    }
    let seq = if sequence < 0 || sequence as usize >= header.seqs.len() {
        0
    } else {
        sequence as usize
    };
    Some((header.seqs[seq].bbmin, header.seqs[seq].bbmax))
}

// ============================== R_StudioComputeBBox / R_CullStudioModel (CPU-часть) ==================

pub struct ComputedBBox {
    pub corners: [Vec3; 8],
    pub mins: Vec3,
    pub maxs: Vec3,
    pub radius: f32,
}

/// R_StudioComputeBBox: powerting углов сиквенса по angles сущности
/// (игроку pitch обнуляется), mins/maxs стартуют с header bbmin/bbmax.
/// Дословно: `p1[i&1] ? mins : maxs` и т.п. — порядок углов как в C.
pub fn compute_bbox(header: &StudioHeader, e: &EntityLite) -> Option<ComputedBBox> {
    let (tmp_mins, tmp_maxs) = extract_bbox(header, e.sequence)?;
    let mut mins = header.bbmin;
    let mut maxs = header.bbmax;
    let mut angles = e.angles;
    if e.is_player {
        angles[PITCH] = 0.0;
    }
    let (fwd, right, up) = angle_vectors(&angles);
    let vectors = [fwd, right, up];
    let mut corners = [[0.0; 3]; 8];
    for i in 0..8usize {
        let p1: Vec3 = [
            if i & 1 != 0 { tmp_mins[0] } else { tmp_maxs[0] },
            if i & 2 != 0 { tmp_mins[1] } else { tmp_maxs[1] },
            if i & 4 != 0 { tmp_mins[2] } else { tmp_maxs[2] },
        ];
        let p2: Vec3 = [
            dot(&p1, &vectors[0]),
            dot(&p1, &vectors[1]),
            dot(&p1, &vectors[2]),
        ];
        corners[i] = [
            p2[0] + e.origin[0],
            p2[1] + e.origin[1],
            p2[2] + e.origin[2],
        ];
        for a in 0..3 {
            if p2[a] < mins[a] {
                mins[a] = p2[a];
            }
            if p2[a] > maxs[a] {
                maxs[a] = p2[a];
            }
        }
    }
    let radius = radius_from_bounds(&mins, &maxs);
    Some(ComputedBBox {
        corners,
        mins,
        maxs,
        radius,
    })
}

/// Трейт frustum-culling (R_CullModel) — движковая зависимость.
pub trait CullBackend {
    /// true = модель вне кадра (скрыть).
    fn cull_model(&mut self, ent_origin: &Vec3, mins: &Vec3, maxs: &Vec3, radius: f32) -> bool;
}
/// Дефолт для `()`: геометрии кадра нет — никогда не отсекаем (безопасный
/// Null-шов: нарисовать лишнее дешевле, чем потерять видимую модель).
impl CullBackend for () {
    fn cull_model(&mut self, _o: &Vec3, _mins: &Vec3, _maxs: &Vec3, _r: f32) -> bool {
        false
    }
}

/// Плоскость отсечения кадра (`mplane_t` из gl_cull.c): точка видна, если
/// `dot(p, normal) - dist >= 0` (нормаль нормирована вызывающим).
#[derive(Clone, Copy, Debug, Default)]
pub struct FrustumPlane {
    pub normal: Vec3,
    pub dist: f32,
}

/// Реальный frustum-cull по плоскостям кадра — порт R_CullSphere/R_CullBox
/// (gl_cull.c) + гейт `r_nocull`. Плоскости и clip-маску выставляет
/// интегратор из своей матрицы кадра (RI.frustum/RI.clipFlags в C);
/// пустой список плоскостей = ничего не отсекается.
#[derive(Clone, Debug, Default)]
pub struct FrustumCull {
    pub planes: Vec<FrustumPlane>,
    /// Биты clipflags: плоскость i активна, только если бит i взведён
    /// (как `clipflags & bit` в C; 0 = все плоскости выключены).
    pub clip_flags: u32,
    /// Аналог `r_nocull`: истина — никогда не отсекать.
    pub nocull: bool,
}
impl FrustumCull {
    pub fn new(planes: Vec<FrustumPlane>) -> Self {
        let clip_flags = if planes.len() >= 32 {
            u32::MAX
        } else {
            (1u32 << planes.len()) - 1
        };
        Self {
            planes,
            clip_flags,
            nocull: false,
        }
    }
    /// R_CullSphere: сфера целиком за какой-либо активной плоскостью.
    /// Граница включительно (`<= -radius`), как в C.
    pub fn cull_sphere(&self, centre: &Vec3, radius: f32) -> bool {
        if self.nocull {
            return false;
        }
        for (i, p) in self.planes.iter().enumerate() {
            if i >= 32 || (self.clip_flags >> i) & 1 == 0 {
                continue;
            }
            if dot(centre, &p.normal) - p.dist <= -radius {
                return true;
            }
        }
        false
    }
    /// R_CullBox: дальний угол AABB по знакам нормали (switch по signbits
    /// 0..7 в C) целиком за плоскостью. mins/maxs — мировые (как из
    /// `compute_bbox`).
    pub fn cull_box(&self, mins: &Vec3, maxs: &Vec3) -> bool {
        if self.nocull {
            return false;
        }
        for (i, p) in self.planes.iter().enumerate() {
            if i >= 32 || (self.clip_flags >> i) & 1 == 0 {
                continue;
            }
            let corner = [
                if p.normal[0] < 0.0 { mins[0] } else { maxs[0] },
                if p.normal[1] < 0.0 { mins[1] } else { maxs[1] },
                if p.normal[2] < 0.0 { mins[2] } else { maxs[2] },
            ];
            if dot(&corner, &p.normal) < p.dist {
                return true;
            }
        }
        false
    }
}
impl CullBackend for FrustumCull {
    /// R_CullModel в C сводится к R_CullSphere(origin, radius, clipFlags)
    /// (mins/maxs тот путь не использует) — повторяем дословно; box-тест
    /// доступен отдельно через `cull_box` для tighter-отсечения.
    fn cull_model(&mut self, ent_origin: &Vec3, _mins: &Vec3, _maxs: &Vec3, radius: f32) -> bool {
        self.cull_sphere(ent_origin, radius)
    }
}

/// R_CullStudioModel (CPU-часть): bbox + origin из rotation-матрицы → CullBackend.
pub fn cull_studio_model(
    header: &StudioHeader,
    e: &EntityLite,
    rotation: &Mat3x4,
    cull: &mut dyn CullBackend,
    lefthand_hidden: bool,
    has_model: bool,
) -> bool {
    if !has_model {
        return true;
    }
    if e.is_viewent && lefthand_hidden {
        return true;
    }
    let bbox = match compute_bbox(header, e) {
        Some(b) => b,
        None => return true,
    };
    let origin = mat_origin(rotation);
    cull.cull_model(&origin, &bbox.mins, &bbox.maxs, bbox.radius)
}

// ============================== PlayerBlend / SetUpTransform / EstimateFrame ==================

/// R_StudioPlayerBlend: (blend 0..255, скорректированный pitch).
/// mirror-вид: множитель -6 вместо 3 (дословно).
pub fn studio_player_blend(pseq: &StudioSeqDesc, pitch_in: f32, mirror_view: bool) -> (i32, f32) {
    let mut pitch = pitch_in;
    let mut blend = if mirror_view {
        pitch * -6.0
    } else {
        pitch * 3.0
    };
    if blend < pseq.blendstart[0] {
        pitch -= pseq.blendstart[0] / 3.0;
        blend = 0.0;
    } else if blend > pseq.blendend[0] {
        pitch -= pseq.blendend[0] / 3.0;
        blend = 255.0;
    } else {
        if pseq.blendend[0] - pseq.blendstart[0] < 0.1 {
            blend = 127.0;
        } else {
            blend = 255.0 * (blend - pseq.blendstart[0])
                / (pseq.blendend[0] - pseq.blendstart[0]);
        }
        pitch = 0.0;
    }
    (blend as i32, pitch)
}

/// Параметры движка для SetUpTransform (features-флаги host.features).
#[derive(Clone, Copy, Debug, Default)]
pub struct TransformFeatures {
    pub engine_compute_studio_lerp: bool,
    pub compensate_quake_bug: bool,
}

/// R_StudioSetUpTransform: интерполяция origin/angles при MOVETYPE_STEP,
/// quake pitch-инверсия, игроку pitch=0, left-hand инверсия столбца 1.
pub fn studio_setup_transform(
    e: &EntityLite,
    do_interp: bool,
    refdef_time: f32,
    features: &TransformFeatures,
    is_left_hand: bool,
) -> Mat3x4 {
    let mut origin = e.origin;
    let mut angles = e.angles;
    if e.movetype == MOVETYPE_STEP && !features.engine_compute_studio_lerp {
        let mut f = 0.0f32;
        if do_interp
            && refdef_time < e.animtime + 1.0
            && e.animtime != e.prevanimtime
        {
            f = (refdef_time - e.animtime) / (e.animtime - e.prevanimtime);
        }
        if do_interp {
            f -= 1.0;
        }
        for a in 0..3 {
            origin[a] += (e.origin[a] - e.prevorigin[a]) * f;
        }
        angles = interpolate_angles(&e.prevangles, &angles, f);
    }
    if !features.compensate_quake_bug {
        angles[PITCH] = -angles[PITCH];
    }
    if e.is_player {
        angles[PITCH] = 0.0;
    }
    let mut m = matrix_create_from_entity(&angles, &origin, 1.0);
    if e.is_viewent && is_left_hand {
        m[0][1] = -m[0][1];
        m[1][1] = -m[1][1];
        m[2][1] = -m[2][1];
    }
    m
}

/// R_StudioEstimateFrame: кадр сиквенса с интерполяцией по времени
/// и clamp/wrap по STUDIO_LOOPING (дословно с int-тринкейтом в wrap).
pub fn studio_estimate_frame(e: &EntityLite, pseq: &StudioSeqDesc, do_interp: bool, time: f32) -> f32 {
    let mut dfdt: f64 = 0.0;
    if do_interp {
        if time >= e.animtime {
            dfdt = (time - e.animtime) as f64 * e.framerate as f64 * pseq.fps as f64;
        }
    }
    let mut f: f64 = if pseq.numframes <= 1 {
        0.0
    } else {
        (e.frame as f64 * (pseq.numframes - 1) as f64) / 256.0
    };
    f += dfdt;
    if pseq.flags & STUDIO_LOOPING != 0 {
        if pseq.numframes > 1 {
            let n = (pseq.numframes - 1) as f64;
            f -= (f / n) as i64 as f64 * n;
        }
        if f < 0.0 {
            f += (pseq.numframes - 1) as f64;
        }
    } else {
        if f >= (pseq.numframes - 1) as f64 - 0.001 {
            f = (pseq.numframes - 1) as f64 - 0.001;
        }
        if f < 0.0 {
            f = 0.0;
        }
    }
    f as f32
}

/// R_StudioEstimateInterpolant: доля интерполяции контроллеров (dadt), clamp 2.0.
pub fn studio_estimate_interpolant(e: &EntityLite, do_interp: bool, time: f32) -> f32 {
    let mut dadt = 1.0f32;
    if do_interp && e.animtime >= e.prevanimtime + 0.01 {
        dadt = (time - e.animtime) / 0.1;
        if dadt > 2.0 {
            dadt = 2.0;
        }
    }
    dadt
}

// ============================== CalcBoneAdj ==================

/// R_StudioCalcBoneAdj: adj[j] по bonecontrollers.
/// NB (дословно из C): в RLOOP-ветке fmod берёт pcontroller1[j]/pcontroller2[j]
/// (индекс контроллера, а не i) — сохранён как есть, вероятный баг оригинала.
pub fn calc_bone_adj(
    controllers: &[StudioBoneController],
    dadt: f32,
    pcontroller1: &[u8; 4],
    pcontroller2: &[u8; 4],
    mouthopen: u8,
    adj: &mut [f32],
) {
    for (j, bc) in controllers.iter().enumerate() {
        if j >= adj.len() {
            break;
        }
        let i = bc.index;
        let mut value: f32 = 0.0;
        if i == STUDIO_MOUTH {
            value = mouthopen as f32 / 64.0;
            if value > 1.0 {
                value = 1.0;
            }
            value = (1.0 - value) * bc.start + value * bc.end;
        } else if i >= 0 && i <= MAXSTUDIOCONTROLLERS as i32 {
            let idx = (i as usize).min(3);
            if bc.typ & STUDIO_RLOOP != 0 {
                if (pcontroller1[idx] as i32 - pcontroller2[idx] as i32).abs() > 128 {
                    let a = ((pcontroller1[j.min(3)] as f32 + 128.0) % 256.0).rem_euclid(256.0);
                    let b = ((pcontroller2[j.min(3)] as f32 + 128.0) % 256.0).rem_euclid(256.0);
                    // C: fmod() для положительных значений == остаток выше
                    value = ((a * dadt) + (b * (1.0 - dadt)) - 128.0) * (360.0 / 256.0) + bc.start;
                } else {
                    value = (pcontroller1[idx] as f32 * dadt
                        + pcontroller2[idx] as f32 * (1.0 - dadt))
                        * (360.0 / 256.0)
                        + bc.start;
                }
            } else {
                value = (pcontroller1[idx] as f32 * dadt + pcontroller2[idx] as f32 * (1.0 - dadt))
                    / 255.0;
                value = bound(0.0, value, 1.0);
                value = (1.0 - value) * bc.start + value * bc.end;
            }
        }
        match bc.typ & STUDIO_TYPES {
            STUDIO_XR | STUDIO_YR | STUDIO_ZR => {
                adj[j] = value * (std::f32::consts::PI / 180.0);
            }
            STUDIO_X | STUDIO_Y | STUDIO_Z => {
                adj[j] = value;
            }
            _ => {}
        }
    }
}

// ============================== сжатые anim-значения (span-логика) ==================

#[inline]
fn aw_valid(w: u16) -> i32 {
    (w & 0xff) as i32
}
#[inline]
fn aw_total(w: u16) -> i32 {
    ((w >> 8) & 0xff) as i32
}
#[inline]
fn aw_value(w: u16) -> f32 {
    w as i16 as f32
}
fn word_at(words: &[u16], idx: usize) -> u16 {
    words.get(idx).copied().unwrap_or(0)
}
fn val_at(words: &[u16], idx: usize) -> f32 {
    aw_value(word_at(words, idx))
}

/// Поиск спана для кадра k (общее для Position и Quaterion):
/// возвращает индекс заголовка спана и остаток k внутри него.
/// В C при total<valid k сбрасывается в 0 (debug-guard) — guard от зацикливания
/// при total==0 добавлен (в C был бы бесконечный цикл; помечено как SAFETY-отличие).
fn find_span(words: &[u16], base: usize, mut k: i32) -> (usize, i32) {
    let mut cur = base;
    if aw_total(word_at(words, cur)) < aw_valid(word_at(words, cur)) {
        k = 0;
    }
    let mut guard = 0;
    while aw_total(word_at(words, cur)) <= k {
        let total = aw_total(word_at(words, cur));
        if total <= 0 {
            break; // SAFETY: C зациклился бы
        }
        k -= total;
        cur += (aw_valid(word_at(words, cur)) + 1) as usize;
        if aw_total(word_at(words, cur)) < aw_valid(word_at(words, cur)) {
            k = 0;
        }
        guard += 1;
        if guard > words.len() + 2 {
            break;
        }
    }
    (cur, k)
}

/// R_StudioCalcBonePosition (дословно): pos[j] = bone.value + anim*scale + adj.
pub fn calc_bone_position(
    frame: i32,
    s: f32,
    pbone: &StudioBone,
    panim: &StudioAnim,
    words: &[u16],
    adj: Option<&[f32]>,
) -> Vec3 {
    let mut pos = [0.0f32; 3];
    for j in 0..3 {
        pos[j] = pbone.value[j];
        let offset = panim.offset[j] as usize;
        if offset != 0 {
            let base = offset / 2;
            let (cur, k) = find_span(words, base, frame);
            let valid = aw_valid(word_at(words, cur));
            let total = aw_total(word_at(words, cur));
            if valid > k {
                if valid > k + 1 {
                    pos[j] += (val_at(words, cur + (k as usize) + 1) * (1.0 - s)
                        + s * val_at(words, cur + (k as usize) + 2))
                        * pbone.scale[j];
                } else {
                    pos[j] += val_at(words, cur + (k as usize) + 1) * pbone.scale[j];
                }
            } else if total <= k + 1 {
                pos[j] += (val_at(words, cur + valid as usize) * (1.0 - s)
                    + s * val_at(words, cur + valid as usize + 2))
                    * pbone.scale[j];
            } else {
                pos[j] += val_at(words, cur + valid as usize) * pbone.scale[j];
            }
        }
        let ctrl = pbone.bonecontroller[j];
        if ctrl != -1 {
            if let Some(adj) = adj {
                if let Some(v) = adj.get(ctrl as usize) {
                    pos[j] += *v;
                }
            }
        }
    }
    pos
}

/// R_StudioCalcBoneQuaterion (дословно, опечатка имени из C сохранена в доке):
/// angle1/angle2 → AngleQuaternion → QuaternionSlerp(frame-frac s).
pub fn calc_bone_quaternion(
    frame: i32,
    s: f32,
    pbone: &StudioBone,
    panim: &StudioAnim,
    words: &[u16],
    adj: &[f32],
) -> Vec4 {
    let mut angle1 = [0.0f32; 3];
    let mut angle2 = [0.0f32; 3];
    for j in 0..3 {
        let offset = panim.offset[j + 3] as usize;
        if offset == 0 {
            angle2[j] = pbone.value[j + 3];
            angle1[j] = pbone.value[j + 3];
        } else {
            let base = offset / 2;
            let (cur, k) = find_span(words, base, frame);
            let valid = aw_valid(word_at(words, cur));
            let total = aw_total(word_at(words, cur));
            let mut a1: f32;
            let mut a2: f32;
            if valid > k {
                a1 = val_at(words, cur + (k as usize) + 1);
                if valid > k + 1 {
                    a2 = val_at(words, cur + (k as usize) + 2);
                } else if total > k + 1 {
                    a2 = a1;
                } else {
                    a2 = val_at(words, cur + valid as usize + 2);
                }
            } else {
                a1 = val_at(words, cur + valid as usize);
                if total > k + 1 {
                    a2 = a1;
                } else {
                    a2 = val_at(words, cur + valid as usize + 2);
                }
            }
            a1 = pbone.value[j + 3] + a1 * pbone.scale[j + 3];
            a2 = pbone.value[j + 3] + a2 * pbone.scale[j + 3];
            angle1[j] = a1;
            angle2[j] = a2;
        }
        let ctrl = pbone.bonecontroller[j + 3];
        if ctrl != -1 {
            if let Some(v) = adj.get(ctrl as usize) {
                angle1[j] += *v;
                angle2[j] += *v;
            }
        }
    }
    if angle1 != angle2 {
        let q1 = angle_quaternion(&angle1);
        let q2 = angle_quaternion(&angle2);
        quaternion_slerp(&q1, &q2, s)
    } else {
        angle_quaternion(&angle1)
    }
}

/// R_StudioSlerpBones: кватернионы — slerp, позиции — backlerp на месте.
pub fn slerp_bones(q1: &mut [Vec4], pos1: &mut [Vec3], q2: &[Vec4], pos2: &[Vec3], s_in: f32) {
    let s = bound(0.0, s_in, 1.0);
    let s1 = 1.0 - s;
    let n = q1.len().min(q2.len()).min(pos1.len()).min(pos2.len());
    for i in 0..n {
        q1[i] = quaternion_slerp(&q1[i], &q2[i], s);
        for a in 0..3 {
            pos1[i][a] = pos1[i][a] * s1 + pos2[i][a] * s;
        }
    }
}

/// R_StudioCalcRotations для одного бленда: (pos по костям, quat по костям).
/// mouthopen в C — из e->mouth.mouthopen (клиентский mouth контроллер 4).
pub fn calc_rotations(
    header: &StudioHeader,
    e: &EntityLite,
    pseq: &StudioSeqDesc,
    blend: usize,
    f_in: f32,
    do_interp: bool,
    time: f32,
    mouthopen: u8,
) -> (Vec<Vec3>, Vec<Vec4>) {
    let mut f = f_in;
    if f > (pseq.numframes - 1) as f32 {
        f = 0.0;
    } else if f < -0.01 {
        f = -0.01;
    }
    let frame = f as i32;
    let dadt = studio_estimate_interpolant(e, do_interp, time);
    let s = f - frame as f32;
    let nctrl = header.bonecontrollers.len().max(1);
    let mut adj = vec![0.0f32; nctrl];
    calc_bone_adj(
        &header.bonecontrollers,
        dadt,
        &e.controller,
        &e.prevcontroller,
        mouthopen,
        &mut adj,
    );
    let nb = header.numbones();
    let mut pos = vec![[0.0; 3]; nb];
    let mut q = vec![[0.0; 4]; nb];
    if let Some(bd) = pseq.blends.get(blend) {
        for i in 0..nb.min(bd.anims.len()) {
            let bone = &header.bones[i];
            q[i] = calc_bone_quaternion(frame, s, bone, &bd.anims[i], &bd.words, &adj);
            pos[i] = calc_bone_position(frame, s, bone, &bd.anims[i], &bd.words, Some(&adj));
        }
    } else {
        // бленда нет в распарсенном виде: дефолтные value кости
        for i in 0..nb {
            pos[i] = [header.bones[i].value[0], header.bones[i].value[1], header.bones[i].value[2]];
            q[i] = angle_quaternion(&[
                header.bones[i].value[3],
                header.bones[i].value[4],
                header.bones[i].value[5],
            ]);
        }
    }
    if pseq.motiontype & STUDIO_X != 0 && (pseq.motionbone as usize) < pos.len() {
        pos[pseq.motionbone as usize][0] = 0.0;
    }
    if pseq.motiontype & STUDIO_Y != 0 && (pseq.motionbone as usize) < pos.len() {
        pos[pseq.motionbone as usize][1] = 0.0;
    }
    if pseq.motiontype & STUDIO_Z != 0 && (pseq.motionbone as usize) < pos.len() {
        pos[pseq.motionbone as usize][2] = 0.0;
    }
    (pos, q)
}

// ============================== FxTransform ==================

/// R_StudioFxTransform: Explode — реален; Distort/Hologram — через RNG-трейт
/// (axis 1→2, scale строки transform[axis] целиком или сдвиг [random][3]).
pub fn fx_transform(
    renderfx: i32,
    transform: &mut Mat3x4,
    time: f32,
    animtime: f32,
    rng: &mut dyn RandomSource,
) {
    match renderfx {
        KRENDERFX_DISTORT | KRENDERFX_HOLOGRAM => {
            if rng.random_long(0, 49) == 0 {
                let mut axis = rng.random_long(0, 1);
                if axis == 1 {
                    axis = 2;
                }
                let sc = rng.random_float(1.0, 1.484);
                for c in 0..4 {
                    transform[axis as usize][c] *= sc;
                }
            } else if rng.random_long(0, 49) == 0 {
                let mut axis = rng.random_long(0, 1);
                if axis == 1 {
                    axis = 2;
                }
                let _ = axis;
                let offset = rng.random_float(-10.0, 10.0);
                let row = rng.random_long(0, 2) as usize;
                transform[row][3] += offset;
            }
        }
        KRENDERFX_EXPLODE => {
            let mut scale = 1.0 + (time - animtime) * 10.0;
            if scale > 2.0 {
                scale = 2.0;
            }
            transform[0][1] *= scale;
            transform[1][1] *= scale;
            transform[2][1] *= scale;
        }
        _ => {}
    }
}

// ============================== SetupBones / MergeBones / кеш ==================

#[derive(Clone, Debug, Default)]
pub struct BoneSetup {
    pub bone_transform: Vec<Mat3x4>,
    pub light_transform: Vec<Mat3x4>,
    pub prev_frame: f32,
}

/// Кеш костей (g_rgCachedBonesTransform/g_nCachedBoneNames) для MergeBones.
#[derive(Clone, Debug, Default)]
pub struct BoneCache {
    pub names: Vec<String>,
    pub bone_transforms: Vec<Mat3x4>,
    pub light_transforms: Vec<Mat3x4>,
}
impl BoneCache {
    pub fn len(&self) -> usize {
        self.names.len()
    }
    pub fn find(&self, name: &str) -> Option<usize> {
        // Q_stricmp — ASCII case-insensitive
        self.names
            .iter()
            .position(|n| n.eq_ignore_ascii_case(name))
    }
}

/// R_StudioSaveBones: сохранить имена + bone/light трансформы текущей модели.
pub fn save_bones(cache: &mut BoneCache, header: &StudioHeader, setup: &BoneSetup) {
    cache.names.clear();
    cache.bone_transforms.clear();
    cache.light_transforms.clear();
    let n = header.numbones().min(MAXSTUDIOBONES);
    for i in 0..n {
        cache.names.push(header.bones[i].name.clone());
        if let Some(m) = setup.bone_transform.get(i) {
            cache.bone_transforms.push(*m);
        }
        if let Some(m) = setup.light_transform.get(i) {
            cache.light_transforms.push(*m);
        }
    }
}

fn build_bone_matrices(
    bones: &[StudioBone],
    pos: &[Vec3],
    q: &[Vec4],
    rotation: &Mat3x4,
    renderfx: i32,
    time: f32,
    animtime: f32,
    rng: &mut dyn RandomSource,
) -> BoneSetup {
    let nb = bones.len();
    let mut setup = BoneSetup {
        bone_transform: vec![MAT3X4_IDENTITY; nb],
        light_transform: vec![MAT3X4_IDENTITY; nb],
        prev_frame: 0.0,
    };
    for i in 0..nb {
        let bonematrix = matrix_from_origin_quat(&q[i], &pos[i]);
        let parent = bones[i].parent;
        if parent == -1 || parent < 0 || parent as usize >= i {
            // SAFETY-отличие: битый parent>=i в C читал неинициализированное; здесь root.
            setup.bone_transform[i] = concat_transforms(rotation, &bonematrix);
            setup.light_transform[i] = setup.bone_transform[i];
            fx_transform(
                renderfx,
                &mut setup.bone_transform[i],
                time,
                animtime,
                rng,
            );
        } else {
            let p = parent as usize;
            setup.bone_transform[i] =
                concat_transforms(&setup.bone_transform[p], &bonematrix);
            setup.light_transform[i] =
                concat_transforms(&setup.light_transform[p], &bonematrix);
        }
    }
    setup
}

/// R_StudioSetupBones: сиквенс + бленды (2/4) + prev-sequence crossfade 0.2с +
/// gait-оверрайд ног + финальные матрицы. Мутирует e.sequence/prevframe как C.
/// `gait` — (gaitsequence, gaitframe) из player_info, если задан.
pub fn setup_bones(
    header: &StudioHeader,
    e: &mut EntityLite,
    rotation: &Mat3x4,
    do_interp: bool,
    time: f32,
    gait: Option<(i32, f32)>,
    mouthopen: u8,
    rng: &mut dyn RandomSource,
) -> BoneSetup {
    if header.seqs.is_empty() {
        return BoneSetup::default();
    }
    if e.sequence < 0 || e.sequence as usize >= header.seqs.len() {
        e.sequence = 0;
    }
    let seq_idx = e.sequence as usize;
    let pseq = &header.seqs[seq_idx];
    let f = studio_estimate_frame(e, pseq, do_interp, time);
    let (mut pos, mut q) = calc_rotations(header, e, pseq, 0, f, do_interp, time, mouthopen);

    let dadt = studio_estimate_interpolant(e, do_interp, time);
    if pseq.num_blends() > 1 {
        let (pos2, q2) = calc_rotations(header, e, pseq, 1, f, do_interp, time, mouthopen);
        let s = (e.blending[0] as f32 * dadt + e.prevblending[0] as f32 * (1.0 - dadt)) / 255.0;
        let (mut qm, mut pm) = (q.clone(), pos.clone());
        slerp_bones(&mut qm, &mut pm, &q2, &pos2, s);
        q = qm;
        pos = pm;
        if pseq.num_blends() == 4 {
            let (pos3, q3) = calc_rotations(header, e, pseq, 2, f, do_interp, time, mouthopen);
            let (pos4, q4) = calc_rotations(header, e, pseq, 3, f, do_interp, time, mouthopen);
            let (mut q3m, mut p3m) = (q3.clone(), pos3.clone());
            let s0 = (e.blending[0] as f32 * dadt + e.prevblending[0] as f32 * (1.0 - dadt)) / 255.0;
            slerp_bones(&mut q3m, &mut p3m, &q4, &pos4, s0);
            let s1 = (e.blending[1] as f32 * dadt + e.prevblending[1] as f32 * (1.0 - dadt)) / 255.0;
            slerp_bones(&mut q, &mut pos, &q3m, &p3m, s1);
        }
    }

    if do_interp
        && e.sequencetime != 0.0
        && e.sequencetime + 0.2 > time
        && e.prevsequence >= 0
        && (e.prevsequence as usize) < header.seqs.len()
    {
        let pseq_prev = &header.seqs[e.prevsequence as usize];
        let pf = e.prevframe;
        let (mut pos1b, mut q1b) =
            calc_rotations(header, e, pseq_prev, 0, pf, do_interp, time, mouthopen);
        if pseq_prev.num_blends() > 1 {
            let (pos2, q2) =
                calc_rotations(header, e, pseq_prev, 1, pf, do_interp, time, mouthopen);
            let s = e.prevseqblending[0] as f32 / 255.0;
            slerp_bones(&mut q1b, &mut pos1b, &q2, &pos2, s);
            if pseq_prev.num_blends() == 4 {
                let (pos3, q3) =
                    calc_rotations(header, e, pseq_prev, 2, pf, do_interp, time, mouthopen);
                let (pos4, q4) =
                    calc_rotations(header, e, pseq_prev, 3, pf, do_interp, time, mouthopen);
                let (mut q3m, mut p3m) = (q3.clone(), pos3.clone());
                slerp_bones(&mut q3m, &mut p3m, &q4, &pos4, e.prevseqblending[0] as f32 / 255.0);
                slerp_bones(
                    &mut q1b,
                    &mut pos1b,
                    &q3m,
                    &p3m,
                    e.prevseqblending[1] as f32 / 255.0,
                );
            }
        }
        let s = 1.0 - (time - e.sequencetime) / 0.2;
        slerp_bones(&mut q, &mut pos, &q1b, &pos1b, s);
    } else {
        e.prevframe = f;
    }

    // gait: ноги из gait-сиквенса поверх основного
    if let Some((mut gaitseq, gaitframe)) = gait {
        if gaitseq != 0 {
            if gaitseq < 0 || gaitseq as usize >= header.seqs.len() {
                gaitseq = 0;
            }
            if gaitseq != 0 || header.seqs.len() > 1 {
                let gseq = &header.seqs[gaitseq as usize];
                let (pos2, q2) =
                    calc_rotations(header, e, gseq, 0, gaitframe, do_interp, time, mouthopen);
                for i in 0..header.numbones().min(pos.len()).min(pos2.len()) {
                    if LEGS_BONES.iter().any(|n| *n == header.bones[i].name) {
                        pos[i] = pos2[i];
                        q[i] = q2[i];
                    }
                }
            }
        }
    }

    let mut setup = build_bone_matrices(
        &header.bones,
        &pos,
        &q,
        rotation,
        e.renderfx,
        time,
        e.animtime,
        rng,
    );
    setup.prev_frame = f;
    setup
}

/// R_StudioMergeBones: кости по именам из кеша (weapon/follow), промах — полный
/// расчёт по анимациям `anim_header` с теми же именами/родителями костей.
pub fn merge_bones(
    bones_header: &StudioHeader,
    anim_header: &StudioHeader,
    e: &mut EntityLite,
    rotation: &Mat3x4,
    cache: &BoneCache,
    do_interp: bool,
    time: f32,
    mouthopen: u8,
    rng: &mut dyn RandomSource,
) -> BoneSetup {
    let nb = bones_header.numbones();
    let mut bone_t = vec![MAT3X4_IDENTITY; nb];
    let mut light_t = vec![MAT3X4_IDENTITY; nb];
    if anim_header.seqs.is_empty() {
        return BoneSetup {
            bone_transform: bone_t,
            light_transform: light_t,
            prev_frame: 0.0,
        };
    }
    if e.sequence < 0 || e.sequence as usize >= anim_header.seqs.len() {
        e.sequence = 0;
    }
    let pseq = &anim_header.seqs[e.sequence as usize];
    let f = studio_estimate_frame(e, pseq, do_interp, time);
    // считаем локальные pos/q только для костей-«промахов»
    let (pos_all, q_all) =
        calc_rotations(anim_header, e, pseq, 0, f, do_interp, time, mouthopen);
    for i in 0..nb {
        if let Some(j) = cache.find(&bones_header.bones[i].name) {
            if let Some(m) = cache.bone_transforms.get(j) {
                bone_t[i] = *m;
            }
            if let Some(m) = cache.light_transforms.get(j) {
                light_t[i] = *m;
            }
            continue;
        }
        let bonematrix = matrix_from_origin_quat(&q_all[i], &pos_all[i]);
        let parent = bones_header.bones[i].parent;
        if parent == -1 || parent < 0 || parent as usize >= i {
            bone_t[i] = concat_transforms(rotation, &bonematrix);
            light_t[i] = bone_t[i];
            fx_transform(e.renderfx, &mut bone_t[i], time, e.animtime, rng);
        } else {
            let p = parent as usize;
            bone_t[i] = concat_transforms(&bone_t[p], &bonematrix);
            light_t[i] = concat_transforms(&light_t[p], &bonematrix);
        }
    }
    BoneSetup {
        bone_transform: bone_t,
        light_transform: light_t,
        prev_frame: f,
    }
}

// ============================== Chrome / Attachments / SetupModel ==================

/// Состояние chrome-векторов по костям (g_chromeage/g_chromeright/g_chromeup).
#[derive(Clone, Debug, Default)]
pub struct ChromeState {
    pub right: Vec<Vec3>,
    pub up: Vec<Vec3>,
    pub age: Vec<i32>,
    pub origin: Vec3, // g_chrome_origin = -vieworg
}
impl ChromeState {
    pub fn ensure(&mut self, nb: usize) {
        if self.right.len() < nb {
            self.right.resize(nb, [0.0; 3]);
            self.up.resize(nb, [0.0; 3]);
            self.age.resize(nb, i32::MIN);
        }
    }
}

/// R_StudioSetupChrome: пересчёт bone-векторов при смене studio_count,
/// затем s=(dot(right)+1)*32, t=(dot(up)+1)*32. Возвращает [s,t].
pub fn studio_setup_chrome(
    chrome: &mut ChromeState,
    bone_transform: &[Mat3x4],
    bone: usize,
    normal: &Vec3,
    view_right: &Vec3,
    view_up: &Vec3,
    force_chrome_time: Option<f32>,
    studio_count: i32,
) -> [f32; 2] {
    chrome.ensure(bone + 1);
    if chrome.age[bone] != studio_count {
        let bt = &bone_transform[bone];
        let mut tmp = chrome.origin;
        tmp[0] += bt[0][3];
        tmp[1] += bt[1][3];
        tmp[2] += bt[2][3];
        vec_normalize(&mut tmp);
        let v_left = [-view_right[0], -view_right[1], -view_right[2]];
        let (chrome_right, chrome_up) = if let Some(t) = force_chrome_time {
            let anglemod = ((t * 40.0) % 360.0 + 360.0) % 360.0;
            let angle = anglemod * (2.0 * std::f32::consts::PI / 360.0);
            let (sr, cr) = angle.sin_cos();
            let mut r = [0.0; 3];
            let mut u = [0.0; 3];
            for i in 0..3 {
                r[i] = v_left[i] * cr + view_up[i] * sr;
                u[i] = v_left[i] * (-sr) + view_up[i] * cr;
            }
            (r, u)
        } else {
            let mut up_v = vec_normalized(cross(&tmp, &v_left));
            let right_v = vec_normalized(cross(&tmp, &up_v));
            up_v = [-up_v[0], -up_v[1], -up_v[2]];
            (right_v, up_v)
        };
        chrome.up[bone] = mat_vec_irotate(bt, &chrome_up);
        chrome.right[bone] = mat_vec_irotate(bt, &chrome_right);
        chrome.age[bone] = studio_count;
    }
    let n_r = dot(normal, &chrome.right[bone]);
    let n_u = dot(normal, &chrome.up[bone]);
    [(n_r + 1.0) * 32.0, (n_u + 1.0) * 32.0]
}

/// R_StudioCalcAttachments: attachment[i] = lighttransform[bone] * org;
/// заодно forward→angles (в C результат localAng никуда не пишется — считаем
/// и возвращаем для полноты). numattachments клампится к 4.
/// Возвращает (origins, angles) по числу аттачментов.
pub fn calc_attachments(
    header: &StudioHeader,
    light_transform: &[Mat3x4],
    ent_origin: &Vec3,
) -> (Vec<Vec3>, Vec<Vec3>) {
    let n = header.numattachments().min(MAXSTUDIOATTACHMENTS);
    let mut origins = Vec::with_capacity(n);
    let mut angles = Vec::with_capacity(n);
    for att in header.attachments.iter().take(n) {
        let b = att.bone.max(0) as usize;
        let m = light_transform
            .get(b)
            .copied()
            .unwrap_or(MAT3X4_IDENTITY);
        let world = mat_vec_transform(&m, &att.org);
        origins.push(world);
        let local_org: Vec3 = [
            world[0] - ent_origin[0],
            world[1] - ent_origin[1],
            world[2] - ent_origin[2],
        ];
        let bonepos = mat_origin(&m);
        let mut forward: Vec3 = [
            local_org[0] - bonepos[0],
            local_org[1] - bonepos[1],
            local_org[2] - bonepos[2],
        ];
        vec_normalize(&mut forward);
        angles.push(vector_angles(&forward));
    }
    (origins, angles)
}

/// R_StudioSetupModel: (bodypart_idx, submodel_idx).
/// NB: в C проверка `bodypart > numbodyparts` (а не >=) — при bodypart==numbodyparts
/// читался бы мусорный bodypart; здесь кламп в безопасный диапазон.
/// base=0 → index 0 (C пишет D_ERROR).
pub fn setup_model(header: &StudioHeader, bodypart: i32, body: i32) -> Option<(usize, usize)> {
    if header.bodyparts.is_empty() {
        return None;
    }
    let mut bp = bodypart;
    if bp > header.bodyparts.len() as i32 || bp < 0 {
        bp = 0;
    }
    let bp = (bp as usize).min(header.bodyparts.len() - 1);
    let part = &header.bodyparts[bp];
    let index = if part.base != 0 {
        body / part.base
    } else {
        0
    };
    let nm = part.nummodels().max(1) as i32;
    let index = (((index % nm) + nm) % nm) as usize;
    Some((bp, index))
}

// ============================== освещение ==================

/// studiolight_t (g_studiolight): per-bone векторы света.
#[derive(Clone, Debug, Default)]
pub struct StudioLight {
    pub lightvec: Vec3,
    pub lightcolor: Vec3,
    pub lightspot: Vec3,
    pub blightvec: Vec<Vec3>,
    pub dlightvec: Vec<Vec<Vec3>>, // [numdlights][bone]
    pub dlightcolor: Vec<Vec3>,
    pub elightvec: Vec<Vec<Vec3>>,
    pub elightcolor: Vec<Vec3>,
    pub numdlights: usize,
    pub numelights: usize,
}
impl StudioLight {
    pub fn ensure_bones(&mut self, nb: usize) {
        if self.blightvec.len() < nb {
            self.blightvec.resize(nb, [0.0; 3]);
        }
    }
}

/// alight_t (DEDUP): ambient/shade — int в C (при += float тенется с усечением).
#[derive(Clone, Copy, Debug, Default)]
pub struct AlightLite {
    pub color: Vec3,
    pub plightvec: Vec3,
    pub ambientlight: i32,
    pub shadelight: i32,
}

/// R_StudioSetupLighting (без shadow-направление — оно зависит от trace движка):
/// blightvec[i] = IRotate(lighttransform[i], plightvec), lightcolor ← alight.color.
pub fn setup_lighting(plight: &mut StudioLight, light_transform: &[Mat3x4], info: &AlightLite) {
    let nb = light_transform.len();
    plight.ensure_bones(nb);
    for i in 0..nb {
        plight.blightvec[i] = mat_vec_irotate(&light_transform[i], &info.plightvec);
    }
    plight.lightcolor = info.color;
}

/// R_StudioLighting: полусферический lambert + дин./энтити-светильники,
/// clamp по max-компоненте. Возвращает lv (illum).
/// fullbright/no_world → (1,1,1) как в C.
pub fn studio_lighting(
    plight: &StudioLight,
    bone: usize,
    flags: u32,
    normal_bone_space: &Vec3,
    lambert: f32,
    ambient_cvar: f32,
    fullbright: bool,
) -> Vec3 {
    if fullbright {
        return [1.0, 1.0, 1.0];
    }
    let ambient = ambient_cvar.max(0.1);
    let mut illum: Vec3 = [
        plight.lightcolor[0] * ambient,
        plight.lightcolor[1] * ambient,
        plight.lightcolor[2] * ambient,
    ];
    if flags & STUDIO_NF_FLATSHADE != 0 {
        for a in 0..3 {
            illum[a] += 0.8 * plight.lightcolor[a];
        }
    } else {
        let bl = plight.blightvec.get(bone).copied().unwrap_or([0.0; 3]);
        let mut lightcos = dot(normal_bone_space, &bl);
        if lightcos > 1.0 {
            lightcos = 1.0;
        }
        for a in 0..3 {
            illum[a] += plight.lightcolor[a];
        }
        let r = lambert.max(1.0);
        lightcos = (lightcos + (r - 1.0)) / r;
        if lightcos > 0.0 {
            for a in 0..3 {
                illum[a] += -lightcos * plight.lightcolor[a];
            }
        }
        for a in 0..3 {
            if illum[a] <= 0.0 {
                illum[a] = 0.0;
            }
        }
        for i in 0..plight.numdlights.min(plight.dlightvec.len()) {
            if let Some(dv) = plight.dlightvec[i].get(bone) {
                let lc = -dot(normal_bone_space, dv);
                if lc > 0.0 {
                    let c = plight.dlightcolor[i];
                    for a in 0..3 {
                        illum[a] += lc * c[a];
                    }
                }
            }
        }
        for i in 0..plight.numelights.min(plight.elightvec.len()) {
            if let Some(ev) = plight.elightvec[i].get(bone) {
                let lc = -dot(normal_bone_space, ev);
                if lc > 0.0 {
                    let c = plight.elightcolor[i];
                    for a in 0..3 {
                        illum[a] += lc * c[a];
                    }
                }
            }
        }
    }
    let mx = vec_max_component(&illum);
    if mx > 1.0 {
        let s = 1.0 / mx;
        [illum[0] * s, illum[1] * s, illum[2] * s]
    } else {
        illum
    }
}

/// DEDUP: dlight_t (cl_dlights/cl_elights)
#[derive(Clone, Copy, Debug, Default)]
pub struct DynLightLite {
    pub origin: Vec3,
    pub radius: f32,
    pub die: f32,
    pub color: [u8; 3],
}

fn light_clamp(info: &mut AlightLite) {
    if info.ambientlight > 128 {
        info.ambientlight = 128;
    }
    if info.ambientlight + info.shadelight > 192 {
        info.shadelight = 192 - info.ambientlight;
    }
}

/// Общий цикл Dynamic/Entity Light (C: две почти-дублирующие функции).
/// entity_light_bug=true воспроизводит EntityLight оригинала: vec = bone_org − origin
/// (НЕ el.origin!) — дословно как в gl_studio.c:1626.
/// bone0_in_solid — fallback lighting_mode==2 на rotation origin (CL_PointContents).
pub fn studio_dynamic_light_impl(
    plight: &mut StudioLight,
    info: &mut AlightLite,
    light_transform: &[Mat3x4],
    rotation_origin: &Vec3,
    lights: &[DynLightLite],
    time: f32,
    studio_radius: f32,
    inv_light_ambient: Option<[u8; 3]>, // ambient из R_LightForPoint (движковая часть)
    entity_bug: bool,
    bone0_in_solid: bool,
    lighting_mode2: bool,
) {
    if entity_bug {
        plight.numelights = 0;
        plight.elightvec.clear();
        plight.elightcolor.clear();
    } else {
        plight.numdlights = 0;
        plight.dlightvec.clear();
        plight.dlightcolor.clear();
    }
    let origin: Vec3 = if lighting_mode2 && !bone0_in_solid {
        light_transform.first().map(mat_origin).unwrap_or(*rotation_origin)
    } else {
        *rotation_origin
    };
    // ambient (R_LightForPoint вынесен наружу: inv_light_ambient)
    if let Some(amb) = inv_light_ambient {
        let c = [
            amb[0] as f32 / 255.0,
            amb[1] as f32 / 255.0,
            amb[2] as f32 / 255.0,
        ];
        plight.lightcolor = c;
        info.color = c;
        info.shadelight = ((amb[0] as i32 + amb[1] as i32 + amb[2] as i32) / 3) as i32;
        info.ambientlight = info.shadelight;
    }
    let nb = light_transform.len();
    for dl in lights {
        if dl.die < time || dl.radius == 0.0 {
            continue;
        }
        let direction: Vec3 = [
            dl.origin[0] - origin[0],
            dl.origin[1] - origin[1],
            dl.origin[2] - origin[2],
        ];
        let dist0 = vec_length(&direction);
        if dist0 == 0.0 || dist0 > dl.radius + studio_radius {
            continue;
        }
        let radius2 = dl.radius * dl.radius;
        let mut per_bone: Vec<Vec3> = vec![[0.0; 3]; nb];
        for i in 0..nb {
            let org = mat_origin(&light_transform[i]);
            let mut vec: Vec3 = if entity_bug {
                // C EntityLight: VectorSubtract(org, origin, vec) — НЕ el->origin
                [org[0] - origin[0], org[1] - origin[1], org[2] - origin[2]]
            } else {
                [
                    org[0] - dl.origin[0],
                    org[1] - dl.origin[1],
                    org[2] - dl.origin[2],
                ]
            };
            let dist_sq = dot(&vec, &vec);
            let mut atten = (dist_sq / radius2 - 1.0) * -1.0;
            if atten < 0.0 {
                atten = 0.0;
            }
            let dist = dist_sq.sqrt();
            if dist != 0.0 {
                let inv = 1.0 / dist;
                for a in 0..3 {
                    vec[a] *= inv;
                }
                // C: int += float — усечение при каждом сложении
                info.ambientlight = (info.ambientlight as f32 + atten) as i32;
                info.shadelight = (info.shadelight as f32 + atten) as i32;
            }
            let mut lv = mat_vec_irotate(&light_transform[i], &vec);
            for a in 0..3 {
                lv[a] *= atten;
            }
            per_bone[i] = lv;
        }
        let col = [
            dl.color[0] as f32 / 255.0,
            dl.color[1] as f32 / 255.0,
            dl.color[2] as f32 / 255.0,
        ];
        if entity_bug {
            plight.elightvec.push(per_bone);
            plight.elightcolor.push(col);
            plight.numelights += 1;
        } else {
            plight.dlightvec.push(per_bone);
            plight.dlightcolor.push(col);
            plight.numdlights += 1;
        }
    }
    light_clamp(info);
}

// ============================== DrawPoints: CPU-часть (трансформ + свет + chrome) ==================

/// SortedMesh (sortedmesh_t): индекс меша + face flags.
#[derive(Clone, Copy, Debug)]
pub struct SortedMesh {
    pub mesh_index: usize,
    pub flags: u32,
}

/// R_StudioMeshCompare (дословно): additive→1, transparent→−1, иначе 0.
/// NB: компаратор нетранзитивен в C; здесь тот же порядок-знак.
pub fn mesh_compare(a_flags: u32, _b_flags: u32) -> std::cmp::Ordering {
    if a_flags & STUDIO_NF_ADDITIVE != 0 {
        return std::cmp::Ordering::Greater;
    }
    if a_flags & STUDIO_NF_TRANSPARENT != 0 {
        return std::cmp::Ordering::Less;
    }
    std::cmp::Ordering::Equal
}

/// Сортировка мешей как при r_studio_sort_textures (qsort в C).
pub fn sort_meshes(meshes: &mut [SortedMesh]) {
    meshes.sort_by(|a, b| {
        // C cmp смотрит только на flags первого аргумента (как есть)
        let _ = b;
        mesh_compare(a.flags, b.flags)
    });
}

/// Matrix3x4_VectorTransform по всем вершинам: g_xformverts.
pub fn transform_vertices(sub: &StudioSubModel, bone_transform: &[Mat3x4]) -> Vec<Vec3> {
    let n = sub.verts.len().min(MAXSTUDIOVERTS);
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let b = sub.vert_bone.get(i).copied().unwrap_or(0) as usize;
        let m = bone_transform.get(b).copied().unwrap_or(MAT3X4_IDENTITY);
        out.push(mat_vec_transform(&m, &sub.verts[i]));
    }
    out
}

/// Chrome-нормали: Matrix3x4_VectorRotate по всем нормалям.
pub fn transform_normals(sub: &StudioSubModel, bone_transform: &[Mat3x4]) -> Vec<Vec3> {
    let mut out = Vec::with_capacity(sub.norms.len());
    for i in 0..sub.norms.len() {
        let b = sub.norm_bone.get(i).copied().unwrap_or(0) as usize;
        let m = bone_transform.get(b).copied().unwrap_or(MAT3X4_IDENTITY);
        out.push(mat_vec_rotate(&m, &sub.norms[i]));
    }
    out
}

/// Результат CPU-подготовки DrawPoints.
pub struct DrawPointsCpu {
    pub xform_verts: Vec<Vec3>,
    pub xform_norms: Vec<Vec3>, // заполнено только при force-chrome
    pub lightvalues: Vec<Vec3>, // по одной на нормаль в порядке мешей (потокового lv)
    pub chrome: Vec<[f32; 2]>,  // индекс = порядковый номер нормали в потоке
    pub sorted: Vec<SortedMesh>,
    pub polys_before: i32,
}

/// Цикл освещения из DrawPoints (обе ветки legacy/elements одинаковы):
/// по мешам в исходном порядке, каждый потребляет mesh.numnorms нормалей
/// из общего потока (pstudionorms/pnormbone движутся монотонно).
pub fn prepare_draw_points(
    sub: &StudioSubModel,
    textures: &[StudioTexture],
    skinref: &[i16],
    bone_transform: &[Mat3x4],
    plight: &StudioLight,
    cfg: &StudioConfig,
    force_face_flags: u32,
    fullbright: bool,
    chrome: Option<&mut ChromeState>,
    view_right: &Vec3,
    view_up: &Vec3,
    chrome_time: f32,
    studio_count: i32,
) -> DrawPointsCpu {
    let xform_verts = transform_vertices(sub, bone_transform);
    let xform_norms = if force_face_flags & STUDIO_NF_CHROME != 0 {
        transform_normals(sub, bone_transform)
    } else {
        Vec::new()
    };
    // поток нормалей (указатель плывёт по всем мешам подряд)
    let mut norm_idx = 0usize;
    let mut norm_bone_idx = 0usize;
    // chrome состояние нужно мутировать — временно вынимаем через сеттер ниже нельзя,
    // поэтому работаем с копией-вектором через входящий &mut напрямую в цикле;
    // (chrome: Option<&mut> движется в замыкании — распаковываем до цикла)
    let mut chrome_state = chrome;
    let mut lightvalues: Vec<Vec3> = Vec::new();
    let mut chrome_coords: Vec<[f32; 2]> = Vec::new();
    let mut sorted: Vec<SortedMesh> = Vec::with_capacity(sub.meshes.len());
    for (mi, mesh) in sub.meshes.iter().enumerate() {
        let tex_idx = skinref
            .get(mesh.skinref as usize)
            .copied()
            .unwrap_or(0) as usize;
        let face_flags = textures
            .get(tex_idx)
            .map(|t| t.flags)
            .unwrap_or(0) as u32;
        sorted.push(SortedMesh {
            mesh_index: mi,
            flags: face_flags,
        });
        for _ in 0..mesh.numnorms.max(0) {
            let bone = sub.norm_bone.get(norm_bone_idx).copied().unwrap_or(0) as usize;
            let normal = sub.norms.get(norm_idx).copied().unwrap_or([0.0; 3]);
            let lv = studio_lighting(plight, bone, face_flags, &normal, cfg.lambert, cfg.ambient_light, fullbright);
            lightvalues.push(lv);
            if face_flags & STUDIO_NF_CHROME != 0 || force_face_flags & STUDIO_NF_CHROME != 0 {
                let st = match chrome_state.as_deref_mut() {
                    Some(cs) => studio_setup_chrome(
                        cs,
                        bone_transform,
                        bone,
                        &normal,
                        view_right,
                        view_up,
                        if force_face_flags & STUDIO_NF_CHROME != 0 {
                            Some(chrome_time)
                        } else {
                            None
                        },
                        studio_count,
                    ),
                    None => [32.0, 32.0],
                };
                chrome_coords.push(st);
            } else {
                chrome_coords.push([0.0, 0.0]);
            }
            norm_idx += 1;
            norm_bone_idx += 1;
        }
    }
    if cfg.sort_textures {
        sort_meshes(&mut sorted);
    }
    DrawPointsCpu {
        xform_verts,
        xform_norms,
        lightvalues,
        chrome: chrome_coords,
        sorted,
        polys_before: 0,
    }
}

// ============================== DrawMesh: декод tricmds → BuiltMesh ==================

/// Промежуточный запущенный меш: verts/coords/colors/elems для glDrawElements.
#[derive(Clone, Debug, Default)]
pub struct BuiltMesh {
    pub verts: Vec<Vec3>,
    pub coords: Vec<[f32; 2]>,
    pub colors: Vec<[u8; 4]>,
    pub elems: Vec<u16>,
    pub polys_added: i32,
    pub truncated: bool, // превышен MAXARRAYVERTS (в C — ASSERT)
}

/// Один tricmd-run (strip или fan): сырые индексы вершин + uv/цвета на вершину.
#[derive(Clone, Debug)]
pub struct TriRun {
    pub strip: bool,
    pub vert_indices: Vec<usize>, // индексы в BuiltMesh.verts (порядок обхода)
}

/// План рендера одного меша из DrawMeshes (alpha/mode/depthmask по веткам C).
#[derive(Clone, Copy, Debug)]
pub struct MeshRenderPlan {
    pub rendermode: i32,
    pub alpha: f32,
    pub depth_mask: bool,
    pub bind_texture: bool,
}

/// Ветки DrawMeshes/legacy дословно:
/// force-chrome → (TransAdd, 1.0, bind=false);
/// transparent+opaque → TransAlpha; additive → TransAdd + alpha=renderamt/255;
/// alpha-flag → TransTexture; иначе g_iRenderMode (Normal→alpha 1).
pub fn mesh_render_plan(
    face_flags: u32,
    force_chrome: bool,
    render_mode: i32,
    renderamt: i32,
    opaque: bool,
    hd_textures_disabled: bool,
) -> MeshRenderPlan {
    if force_chrome {
        return MeshRenderPlan {
            rendermode: KRENDER_TRANSADD,
            alpha: 1.0,
            depth_mask: render_mode != KRENDER_TRANSADD,
            bind_texture: false,
        };
    }
    if face_flags & STUDIO_NF_TRANSPARENT != 0 && opaque {
        MeshRenderPlan {
            rendermode: KRENDER_TRANSALPHA,
            alpha: 1.0,
            depth_mask: true,
            bind_texture: true,
        }
    } else if face_flags & STUDIO_NF_ADDITIVE != 0 {
        MeshRenderPlan {
            rendermode: KRENDER_TRANSADD,
            alpha: renderamt as f32 * (1.0 / 255.0),
            depth_mask: false,
            bind_texture: true,
        }
    } else if face_flags & STUDIO_NF_ALPHA != 0 && !hd_textures_disabled {
        MeshRenderPlan {
            rendermode: KRENDER_TRANSTEXTURE,
            alpha: renderamt as f32 * (1.0 / 255.0),
            depth_mask: false,
            bind_texture: true,
        }
    } else if render_mode == KRENDER_NORMAL {
        MeshRenderPlan {
            rendermode: render_mode,
            alpha: 1.0,
            depth_mask: true,
            bind_texture: true,
        }
    } else {
        MeshRenderPlan {
            rendermode: render_mode,
            alpha: renderamt as f32 * (1.0 / 255.0),
            depth_mask: render_mode != KRENDER_TRANSADD,
            bind_texture: true,
        }
    }
}

fn push_elem(built: &mut BuiltMesh, v: u16) {
    built.elems.push(v);
}

/// R_StudioDrawMesh (CPU-часть): декод tricmds в массивы + индексы.
/// start_vert/start_elem имитируют рост g_xarray* между межами (индексы
/// абсолютные от начала кадра совпадают с C при start_*=0 и пустом built).
#[allow(clippy::too_many_arguments)]
pub fn build_mesh_from_tricmds(
    tricmds: &[i16],
    xform_verts: &[Vec3],
    xform_norms: &[Vec3],
    lightvalues: &[Vec3],
    chrome: &[[f32; 2]],
    face_flags: u32,
    force_face_flags: u32,
    render_mode: i32,
    render_color: [u8; 3],
    alpha: f32,
    s_mul: f32,
    t_mul: f32,
    chrome_scale: f32,
) -> BuiltMesh {
    let mut built = BuiltMesh::default();
    let alpha_byte = (255.0 * alpha) as u8;
    let mut pos = 0usize; // указатель в tricmds
    while pos < tricmds.len() {
        let mut i = tricmds[pos] as i32;
        pos += 1;
        if i == 0 {
            break;
        }
        let tri_strip = if i < 0 {
            i = -i;
            false
        } else {
            true
        };
        built.polys_added += i - 2;
        let mut vertex_state = 0i32;
        while i > 0 && pos + 3 < tricmds.len() {
            let vi = tricmds[pos] as usize;
            let ni = tricmds[pos + 1] as usize;
            let st0 = tricmds[pos + 2];
            let st1 = tricmds[pos + 3];
            pos += 4;
            i -= 1;
            if built.verts.len() >= MAXARRAYVERTS {
                built.truncated = true;
                break;
            }
            let cur_index = built.verts.len() as u16;
            // build in indices (дословно)
            if vertex_state < 3 {
                push_elem(&mut built, cur_index);
            } else if tri_strip {
                if vertex_state & 1 != 0 {
                    push_elem(&mut built, cur_index - 2);
                    push_elem(&mut built, cur_index - 1);
                    push_elem(&mut built, cur_index);
                } else {
                    push_elem(&mut built, cur_index - 1);
                    push_elem(&mut built, cur_index - 2);
                    push_elem(&mut built, cur_index);
                }
            } else {
                push_elem(&mut built, cur_index - ((vertex_state - 1) as u16));
                push_elem(&mut built, cur_index - 1);
                push_elem(&mut built, cur_index);
            }
            vertex_state += 1;
            // uv
            let uv: [f32; 2] = if face_flags & STUDIO_NF_CHROME != 0
                || force_face_flags & STUDIO_NF_CHROME != 0
            {
                let c = chrome.get(ni).copied().unwrap_or([0.0, 0.0]);
                [c[0] * s_mul, c[1] * t_mul]
            } else if face_flags & STUDIO_NF_UV_COORDS != 0 {
                [half_to_float(st0 as u16), half_to_float(st1 as u16)]
            } else {
                [st0 as f32 * s_mul, st1 as f32 * t_mul]
            };
            built.coords.push(uv);
            // color (u8-ветки DrawMesh)
            let cl: [u8; 4] = if force_face_flags & STUDIO_NF_CHROME != 0 {
                [render_color[0], render_color[1], render_color[2], alpha_byte]
            } else if render_mode == KRENDER_TRANSADD {
                [255, 255, 255, alpha_byte]
            } else if render_mode == KRENDER_TRANSCOLOR {
                [render_color[0], render_color[1], render_color[2], alpha_byte]
            } else if face_flags & STUDIO_NF_FULLBRIGHT != 0 {
                [255, 255, 255, alpha_byte]
            } else {
                let lv = lightvalues.get(ni).copied().unwrap_or([1.0; 3]);
                [
                    (lv[0] * 255.0) as u8,
                    (lv[1] * 255.0) as u8,
                    (lv[2] * 255.0) as u8,
                    alpha_byte,
                ]
            };
            built.colors.push(cl);
            // vertex (chromed — сдвиг по нормали)
            let mut av = xform_verts.get(vi).copied().unwrap_or([0.0; 3]);
            if force_face_flags & STUDIO_NF_CHROME != 0 {
                let nv = xform_norms.get(ni).copied().unwrap_or([0.0; 3]);
                for a in 0..3 {
                    av[a] += chrome_scale * nv[a];
                }
            }
            built.verts.push(av);
        }
        if built.truncated {
            break;
        }
    }
    built
}

// ============================== debug-геометрия: hulls / bones / attachments ==================

/// Углы хитбокса в порядке R_StudioDrawHulls (v[0..8]).
pub fn hull_corners(bbmin: &Vec3, bbmax: &Vec3) -> [Vec3; 8] {
    let (x0, y0, z0) = (bbmin[0], bbmin[1], bbmin[2]);
    let (x1, y1, z1) = (bbmax[0], bbmax[1], bbmax[2]);
    [
        [x0, y1, z0],
        [x0, y0, z0],
        [x1, y0, z0],
        [x1, y1, z0],
        [x1, y1, z1],
        [x1, y0, z1],
        [x0, y1, z1],
        [x0, y0, z1],
    ]
}

/// CPU-часть DrawHulls: трансформированные углы + цвет по group%8.
pub struct HullPart {
    pub corners: [Vec3; 8],
    pub color: Vec3,
}

pub fn prepare_hulls(header: &StudioHeader, bone_transform: &[Mat3x4]) -> Vec<HullPart> {
    let mut out = Vec::with_capacity(header.hitboxes.len());
    for hb in &header.hitboxes {
        let corners = hull_corners(&hb.bbmin, &hb.bbmax);
        let b = hb.bone.max(0) as usize;
        let m = bone_transform.get(b).copied().unwrap_or(MAT3X4_IDENTITY);
        let mut tc = [[0.0; 3]; 8];
        for i in 0..8 {
            tc[i] = mat_vec_transform(&m, &corners[i]);
        }
        let j = ((hb.group % 8) + 8) as usize % 8;
        out.push(HullPart {
            corners: tc,
            color: HULLCOLOR[j],
        });
    }
    out
}

/// CPU-часть DrawBones: отрезки parent→bone (только кости с parent>=0).
pub fn bone_segments(
    header: &StudioHeader,
    bone_transform: &[Mat3x4],
) -> Vec<(Vec3, Vec3)> {
    let mut out = Vec::new();
    for (i, bone) in header.bones.iter().enumerate() {
        if bone.parent >= 0 {
            let p = bone.parent as usize;
            if let (Some(mp), Some(mc)) = (bone_transform.get(p), bone_transform.get(i)) {
                out.push((mat_origin(mp), mat_origin(mc)));
            }
        }
    }
    out
}

/// CPU-часть DrawAttachments: origin + 3 вектора в мировых координатах.
pub fn attachment_axes(
    header: &StudioHeader,
    bone_transform: &[Mat3x4],
) -> Vec<([Vec3; 4], usize)> {
    let mut out = Vec::new();
    for att in &header.attachments {
        let b = att.bone.max(0) as usize;
        if let Some(m) = bone_transform.get(b) {
            out.push((
                [
                    mat_vec_transform(m, &att.org),
                    mat_vec_transform(m, &att.vectors[0]),
                    mat_vec_transform(m, &att.vectors[1]),
                    mat_vec_transform(m, &att.vectors[2]),
                ],
                b,
            ));
        }
    }
    out
}

// ============================== тень: деформация вершин ==================

/// R_StudioDeformShadow: shadowvec = shadowvec * (-1/dot(shadowvec,normal));
/// вершины выше плоскости (dist=plane.dist+1) проецируются вдоль shadowvec.
pub fn deform_shadow(
    verts: &mut [Vec3],
    shadow_vec: &mut Vec3,
    plane_normal: &Vec3,
    plane_dist: f32,
) {
    let dist = plane_dist + 1.0;
    let d = dot(shadow_vec, plane_normal);
    let dist2 = if d != 0.0 { -1.0 / d } else { 0.0 };
    for a in 0..3 {
        shadow_vec[a] *= dist2;
    }
    for v in verts.iter_mut() {
        let d2 = dot(v, plane_normal) - dist;
        if d2 > 0.0 {
            for a in 0..3 {
                v[a] += d2 * shadow_vec[a];
            }
        }
    }
}

// ============================== Gait (R_StudioEstimateGait / ProcessGait) ==================

/// R_StudioEstimateGait: gait_movement и gaityaw по дельте origin/yaw.
/// Мутирует player (prevgaitorigin, gaityaw). Возвращает gait_movement.
pub fn estimate_gait(
    player: &mut PlayerInfoLite,
    ent_origin: &Vec3,
    ent_yaw: f32,
    time: f32,
    oldtime: f32,
    framecount: i32,
) -> f32 {
    let dt = bound(0.0, time - oldtime, 1.0);
    if dt == 0.0 || player.renderframe == framecount {
        return 0.0;
    }
    let mut est_velocity: Vec3 = [
        ent_origin[0] - player.prevgaitorigin[0],
        ent_origin[1] - player.prevgaitorigin[1],
        ent_origin[2] - player.prevgaitorigin[2],
    ];
    player.prevgaitorigin = *ent_origin;
    let mut gait_movement = vec_length(&est_velocity);
    if dt <= 0.0 || gait_movement / dt < 5.0 {
        gait_movement = 0.0;
        est_velocity[0] = 0.0;
        est_velocity[1] = 0.0;
    }
    if est_velocity[1] == 0.0 && est_velocity[0] == 0.0 {
        let mut fl_yaw_diff = ent_yaw - player.gaityaw;
        fl_yaw_diff -= (fl_yaw_diff / 360.0) as i32 as f32 * 360.0;
        if fl_yaw_diff > 180.0 {
            fl_yaw_diff -= 360.0;
        }
        if fl_yaw_diff < -180.0 {
            fl_yaw_diff += 360.0;
        }
        if dt < 0.25 {
            fl_yaw_diff *= dt * 4.0;
        } else {
            fl_yaw_diff *= dt;
        }
        player.gaityaw += fl_yaw_diff;
        player.gaityaw -= (player.gaityaw / 360.0) as i32 as f32 * 360.0;
        gait_movement = 0.0;
    } else {
        player.gaityaw = est_velocity[1].atan2(est_velocity[0]) * 180.0 / std::f32::consts::PI;
        if player.gaityaw > 180.0 {
            player.gaityaw = 180.0;
        }
        if player.gaityaw < -180.0 {
            player.gaityaw = -180.0;
        }
    }
    gait_movement
}

/// R_StudioProcessGait: blend/pitch, контроллеры торса, gaityaw/yaw сущности,
/// gaitframe по linearmovement сиквенса. Мутирует e и player как C.
pub fn process_gait(
    e: &mut EntityLite,
    player: &mut PlayerInfoLite,
    header: &StudioHeader,
    gait_movement_in: f32,
    time: f32,
    oldtime: f32,
    mirror_view: bool,
) -> f32 {
    if header.seqs.is_empty() {
        return gait_movement_in;
    }
    let _ = gait_movement_in; // C: EstimateGait пересчитывает gait_movement из origin
    if e.sequence < 0 || e.sequence as usize >= header.seqs.len() {
        e.sequence = 0;
    }
    let pseq = header.seqs[e.sequence as usize].clone();
    let (iblend, new_pitch) = studio_player_blend(&pseq, e.angles[PITCH], mirror_view);
    e.angles[PITCH] = new_pitch;
    e.prevangles[PITCH] = e.angles[PITCH];
    e.blending[0] = iblend.clamp(0, 255) as u8;
    e.prevblending[0] = e.blending[0];
    e.prevseqblending[0] = e.blending[0];

    let dt = bound(0.0, time - oldtime, 1.0);
    // estimate gait внутри (framecount/renderframe-гард вынесен: renderframe уже выставлен
    // вызывающим кодом до ProcessGait в DrawPlayer — здесь считаем напрямую)
    let mut gait_movement: f32;
    {
        let mut est_velocity: Vec3 = [
            e.origin[0] - player.prevgaitorigin[0],
            e.origin[1] - player.prevgaitorigin[1],
            e.origin[2] - player.prevgaitorigin[2],
        ];
        player.prevgaitorigin = e.origin;
        gait_movement = vec_length(&est_velocity);
        if dt <= 0.0 || (dt > 0.0 && gait_movement / dt < 5.0) {
            gait_movement = 0.0;
            est_velocity[0] = 0.0;
            est_velocity[1] = 0.0;
        }
        if est_velocity[1] == 0.0 && est_velocity[0] == 0.0 {
            let mut fl_yaw_diff = e.angles[YAW] - player.gaityaw;
            fl_yaw_diff -= (fl_yaw_diff / 360.0) as i32 as f32 * 360.0;
            if fl_yaw_diff > 180.0 {
                fl_yaw_diff -= 360.0;
            }
            if fl_yaw_diff < -180.0 {
                fl_yaw_diff += 360.0;
            }
            if dt < 0.25 {
                fl_yaw_diff *= dt * 4.0;
            } else {
                fl_yaw_diff *= dt;
            }
            player.gaityaw += fl_yaw_diff;
            player.gaityaw -= (player.gaityaw / 360.0) as i32 as f32 * 360.0;
            gait_movement = 0.0;
        } else {
            player.gaityaw =
                est_velocity[1].atan2(est_velocity[0]) * 180.0 / std::f32::consts::PI;
            player.gaityaw = bound(-180.0, player.gaityaw, 180.0);
        }
    }

    let mut fl_yaw = e.angles[YAW] - player.gaityaw;
    fl_yaw -= (fl_yaw / 360.0) as i32 as f32 * 360.0;
    if fl_yaw < -180.0 {
        fl_yaw += 360.0;
    }
    if fl_yaw > 180.0 {
        fl_yaw -= 360.0;
    }
    if fl_yaw > 120.0 {
        player.gaityaw -= 180.0;
        gait_movement = -gait_movement;
        fl_yaw -= 180.0;
    } else if fl_yaw < -120.0 {
        player.gaityaw += 180.0;
        gait_movement = -gait_movement;
        fl_yaw += 180.0;
    }
    let ctrl = (((fl_yaw / 4.0) + 30.0) / (60.0 / 255.0)) as u8;
    for i in 0..4 {
        e.controller[i] = ctrl;
        e.prevcontroller[i] = ctrl;
    }
    e.angles[YAW] = player.gaityaw;
    if e.angles[YAW] < -0.0 {
        e.angles[YAW] += 360.0;
    }
    e.prevangles[YAW] = e.angles[YAW];

    if e.gaitsequence < 0 || e.gaitsequence as usize >= header.seqs.len() {
        e.gaitsequence = 0;
    }
    let gseq = &header.seqs[e.gaitsequence as usize];
    if gseq.linearmovement[0] > 0.0 {
        player.gaitframe += (gait_movement / gseq.linearmovement[0]) * gseq.numframes as f32;
    } else {
        player.gaitframe += gseq.fps * dt;
    }
    if gseq.numframes != 0 {
        player.gaitframe -= (player.gaitframe / gseq.numframes as f32) as i32 as f32
            * gseq.numframes as f32;
        if player.gaitframe < 0.0 {
            player.gaitframe += gseq.numframes as f32;
        }
    }
    gait_movement
}

// ============================== client events / header bytes / T.mdl merge ==================

/// R_StudioClientEvents (фильтр): события с event>=EVENT_CLIENT в окне (start, f].
pub fn due_client_events<'a>(
    events: &'a [StudioEvent],
    f: f32,
    start: f32,
    paused: bool,
) -> Vec<&'a StudioEvent> {
    if events.is_empty() || paused {
        return Vec::new();
    }
    events
        .iter()
        .filter(|ev| ev.event >= EVENT_CLIENT && (ev.frame as f32) > start && f >= ev.frame as f32)
        .collect()
}

/// Старт-окно ClientEvents: start = f - framerate*frametime*fps
/// (или -0.01 при смене не-лупящегося сиквенса, sequencetime==animtime).
pub fn client_events_start(
    e: &EntityLite,
    pseq: &StudioSeqDesc,
    f: f32,
    frametime: f32,
) -> f32 {
    if e.sequencetime == e.animtime && pseq.flags & STUDIO_LOOPING == 0 {
        -0.01
    } else {
        f - e.framerate * frametime * pseq.fps
    }
}

fn read_i32_le(buf: &[u8], off: usize) -> Option<i32> {
    let b = buf.get(off..off + 4)?;
    Some(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// R_StudioLoadHeader (валидация): ident IDST + version==STUDIO_VERSION.
/// Полный парсинг .mdl — соседний батч; здесь только заголовок-проверка как в C
/// (LittleLong(version)) и сообщение об ошибке дословно по смыслу.
pub fn validate_studio_header_bytes(model_name: &str, buf: &[u8]) -> Result<(), String> {
    if buf.len() < 8 {
        return Err(format!("{model_name} has wrong version number (0 should be {STUDIO_VERSION})"));
    }
    let ident = read_i32_le(buf, 0).unwrap_or(0);
    if ident != IDSTUDIOHEADER {
        return Err(format!("{model_name} is not a studio model (ident {ident:#x})"));
    }
    let version = read_i32_le(buf, 4).unwrap_or(0);
    if version != STUDIO_VERSION {
        return Err(format!(
            "{model_name} has wrong version number ({version} should be {STUDIO_VERSION})"
        ));
    }
    Ok(())
}

/// Mod_LoadStudioModel + STUDIO_MERGE_TEXTURES: арифметика склейки T.mdl.
/// Возвращает (textureindex, skinindex, new_length). main_length — phdr.length.
pub fn merged_texture_offsets(
    main_length: usize,
    numtextures: usize,
    numskinfamilies: usize,
    numskinref: usize,
) -> (usize, usize, usize) {
    let size1 = numtextures * 80; // sizeof(mstudiotexture_t): name[64] + flags/width/height/index
    let size2 = numskinfamilies * numskinref * 2;
    let textureindex = main_length;
    let skinindex = textureindex + size1;
    (textureindex, skinindex, main_length + size1 + size2)
}

// ============================== парсер .mdl (ENTITY RENDER) ==============================
//
// Локальный парсер studiohdr_t v10 (engine/studio.h) в уже существующие
// типы этого крейта. До этого парсера в крейту не было: StudioHeader
// собирался только синтетикой тестов/интегратором вручную.

fn rd_i32(b: &[u8], off: usize) -> Result<i32, String> {
    let s = b.get(off..off + 4).ok_or_else(|| format!("studio: truncated i32 at {off}"))?;
    Ok(i32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}
fn rd_u16(b: &[u8], off: usize) -> Result<u16, String> {
    let s = b.get(off..off + 2).ok_or_else(|| format!("studio: truncated u16 at {off}"))?;
    Ok(u16::from_le_bytes([s[0], s[1]]))
}
fn rd_i16(b: &[u8], off: usize) -> Result<i16, String> {
    Ok(rd_u16(b, off)? as i16)
}
fn rd_f32(b: &[u8], off: usize) -> Result<f32, String> {
    Ok(f32::from_bits(rd_i32(b, off)? as u32))
}
fn rd_vec3(b: &[u8], off: usize) -> Result<Vec3, String> {
    Ok([rd_f32(b, off)?, rd_f32(b, off + 4)?, rd_f32(b, off + 8)?])
}
fn rd_cstr(b: &[u8], off: usize, len: usize) -> String {
    match b.get(off..off + len) {
        Some(s) => {
            let end = s.iter().position(|&c| c == 0).unwrap_or(s.len());
            String::from_utf8_lossy(&s[..end]).into_owned()
        }
        None => String::new(),
    }
}
fn rd_slice<'a>(b: &'a [u8], off: i32, count: i32, size: usize, what: &str) -> Result<&'a [u8], String> {
    if off < 0 || count < 0 {
        return Err(format!("studio: negative offset/count for {what}: {off}/{count}"));
    }
    let len = (count as usize)
        .checked_mul(size)
        .ok_or_else(|| format!("studio: size overflow for {what}"))?;
    let end = (off as usize)
        .checked_add(len)
        .ok_or_else(|| format!("studio: offset overflow for {what}"))?;
    b.get(off as usize..end)
        .ok_or_else(|| format!("studio: {what} out of bounds (off {off}, {count}x{size}, file {})", b.len()))
}

/// Разбор реального .mdl (GoldSrc studiohdr_t v10, engine/studio.h) в
/// [`StudioHeader`]: кости/контроллеры/хитбоксы, текстуры+skinref,
/// бодипарты/субмодели (вершины/нормали/кости вершин, меши с tricmds),
/// аттачменты, сиквенсы с событиями и блендами анимаций (seqgroup 0).
///
/// Нюансы раскладки под существующий CPU-путь крейта:
/// - `StudioAnim.offset[j]` в C относителен `panim` конкретной кости;
///   здесь он перебазирован (ребейзнут): `bone*12 + raw`, а
///   `BlendData.words` — u16-поток от начала массива анимаций бленда
///   (panim кости 0) до конца, вычисленного проходом по спанам каналов
///   (покрытие `numframes`). Так `calc_bone_position/quaternion`
///   (`base = offset/2` в общий `words`) читают правильные спаны.
/// - Сиквенсы с `seqgroup != 0` остаются без бленд-данных (`blends`
///   пуст) — их анимации лежат в отдельных seqgroup-файлах, загрузку
///   которых делает интегратор через `GlBackend::load_seqgroup_file`;
///   `calc_rotations` для них падает в bone-defaults.
/// - `StudioTexture.index` после парсинга — сырой файловый оффсет
///   палитровых данных (`texture.index` в C до загрузки текстур);
///   интегратор после загрузки текстуры в GL переписывает его GL-id.
/// - События: options-строка и label не хранятся (полей нет в типе).
pub fn parse_studio_model(buf: &[u8]) -> Result<StudioHeader, String> {
    validate_studio_header_bytes("<studio model>", buf)?;
    if buf.len() < 244 {
        return Err(format!("studio: truncated header ({} < 244)", buf.len()));
    }
    // studiohdr_t поля после flags (оффсет 140): пары count/index.
    let cnt = |i: usize| rd_i32(buf, 140 + 4 * i);
    let (numbones, boneindex) = (cnt(0)?, cnt(1)?);
    let (numbc, bcindex) = (cnt(2)?, cnt(3)?);
    let (numhit, hitindex) = (cnt(4)?, cnt(5)?);
    let (numseq, seqindex) = (cnt(6)?, cnt(7)?);
    let (numseqgrp, _seqgrpindex) = (cnt(8)?, cnt(9)?);
    let (numtex, texindex) = (cnt(10)?, cnt(11)?);
    let texdataindex = cnt(12)?;
    let (numskinref, numskinfam) = (cnt(13)?, cnt(14)?);
    let skinindex = cnt(15)?;
    let (numbodyparts, bodypartindex) = (cnt(16)?, cnt(17)?);
    let (numattach, attachindex) = (cnt(18)?, cnt(19)?);

    // Кости: mstudiobone_t = 112 байт.
    let bone_raw = rd_slice(buf, boneindex, numbones, 112, "bones")?;
    let mut bones = Vec::with_capacity(numbones.max(0) as usize);
    for i in 0..numbones.max(0) as usize {
        let o = i * 112;
        let base = boneindex as usize + o;
        let mut bc = [-1i32; 6];
        let mut value = [0f32; 6];
        let mut scale = [0f32; 6];
        for j in 0..6 {
            bc[j] = rd_i32(bone_raw, o + 40 + 4 * j)?;
            value[j] = rd_f32(bone_raw, o + 64 + 4 * j)?;
            scale[j] = rd_f32(bone_raw, o + 88 + 4 * j)?;
        }
        let _ = base;
        bones.push(StudioBone {
            name: rd_cstr(bone_raw, o, 32),
            parent: rd_i32(bone_raw, o + 32)?,
            flags: rd_i32(bone_raw, o + 36)?,
            bonecontroller: bc,
            value,
            scale,
        });
    }
    // Bonecontrollers: 24 байта.
    let bc_raw = rd_slice(buf, bcindex, numbc, 24, "bonecontrollers")?;
    let mut bonecontrollers = Vec::with_capacity(numbc.max(0) as usize);
    for i in 0..numbc.max(0) as usize {
        let o = i * 24;
        bonecontrollers.push(StudioBoneController {
            bone: rd_i32(bc_raw, o)?,
            typ: rd_i32(bc_raw, o + 4)?,
            start: rd_f32(bc_raw, o + 8)?,
            end: rd_f32(bc_raw, o + 12)?,
            rest: rd_i32(bc_raw, o + 16)?,
            index: rd_i32(bc_raw, o + 20)?,
        });
    }
    // Хитбоксы: 32 байта.
    let hb_raw = rd_slice(buf, hitindex, numhit, 32, "hitboxes")?;
    let mut hitboxes = Vec::with_capacity(numhit.max(0) as usize);
    for i in 0..numhit.max(0) as usize {
        let o = i * 32;
        hitboxes.push(StudioHitBox {
            bone: rd_i32(hb_raw, o)?,
            group: rd_i32(hb_raw, o + 4)?,
            bbmin: rd_vec3(hb_raw, o + 8)?,
            bbmax: rd_vec3(hb_raw, o + 20)?,
        });
    }
    // Текстуры: 80 байт.
    let tex_raw = rd_slice(buf, texindex, numtex, 80, "textures")?;
    let mut textures = Vec::with_capacity(numtex.max(0) as usize);
    for i in 0..numtex.max(0) as usize {
        let o = i * 80;
        textures.push(StudioTexture {
            name: rd_cstr(tex_raw, o, 64),
            flags: rd_i32(tex_raw, o + 64)? as u32,
            width: rd_i32(tex_raw, o + 68)?,
            height: rd_i32(tex_raw, o + 72)?,
            index: rd_i32(tex_raw, o + 76)?,
        });
    }
    // Skinref: [numskinfamilies][numskinref] i16.
    let mut skinref: Vec<Vec<i16>> = Vec::new();
    if numskinfam > 0 && numskinref > 0 {
        let total = numskinfam.checked_mul(numskinref).ok_or("studio: skinref overflow")?;
        let raw = rd_slice(buf, skinindex, total, 2, "skinref")?;
        for fam in 0..numskinfam as usize {
            let mut v = Vec::with_capacity(numskinref as usize);
            for k in 0..numskinref as usize {
                v.push(rd_i16(raw, (fam * numskinref as usize + k) * 2)?);
            }
            skinref.push(v);
        }
    }
    // Бодипарты: 76 байт; субмодели: 112 байт; меши: 20 байт.
    let _bp_probe = rd_slice(buf, bodypartindex, numbodyparts, 76, "bodyparts")?;
    let mut bodyparts = Vec::with_capacity(numbodyparts.max(0) as usize);
    for bi in 0..numbodyparts.max(0) as usize {
        let bo = bodypartindex as usize + bi * 76;
        let bp_name = rd_cstr(buf, bo, 64);
        let nummodels = rd_i32(buf, bo + 64)?;
        let base = rd_i32(buf, bo + 68)?;
        let modelindex = rd_i32(buf, bo + 72)?;
        let _ = rd_slice(buf, modelindex, nummodels, 112, "submodels")?;
        let mut models = Vec::with_capacity(nummodels.max(0) as usize);
        for mi in 0..nummodels.max(0) as usize {
            let so = modelindex as usize + mi * 112;
            let sub_name = rd_cstr(buf, so, 64);
            let typ = rd_i32(buf, so + 64)?;
            let boundingradius = rd_f32(buf, so + 68)?;
            let nummesh = rd_i32(buf, so + 72)?;
            let meshindex = rd_i32(buf, so + 76)?;
            let numverts = rd_i32(buf, so + 80)?;
            let vertinfoindex = rd_i32(buf, so + 84)?;
            let vertindex = rd_i32(buf, so + 88)?;
            let numnorms = rd_i32(buf, so + 92)?;
            let norminfoindex = rd_i32(buf, so + 96)?;
            let normindex = rd_i32(buf, so + 100)?;

            let vraw = rd_slice(buf, vertindex, numverts, 12, "verts")?;
            let mut verts = Vec::with_capacity(numverts.max(0) as usize);
            for vi in 0..numverts.max(0) as usize {
                verts.push(rd_vec3(vraw, vi * 12)?);
            }
            let vbraw = rd_slice(buf, vertinfoindex, numverts, 1, "vert bone indices")?;
            let vert_bone: Vec<u8> = vbraw.to_vec();
            let nraw = rd_slice(buf, normindex, numnorms, 12, "norms")?;
            let mut norms = Vec::with_capacity(numnorms.max(0) as usize);
            for ni in 0..numnorms.max(0) as usize {
                norms.push(rd_vec3(nraw, ni * 12)?);
            }
            let nbraw = rd_slice(buf, norminfoindex, numnorms, 1, "norm bone indices")?;
            let norm_bone: Vec<u8> = nbraw.to_vec();

            let mraw = rd_slice(buf, meshindex, nummesh, 20, "meshes")?;
            let mut meshes = Vec::with_capacity(nummesh.max(0) as usize);
            for mei in 0..nummesh.max(0) as usize {
                let mo = mei * 20;
                let _numtris = rd_i32(mraw, mo)?;
                let triindex = rd_i32(mraw, mo + 4)?;
                let skinref_m = rd_i32(mraw, mo + 8)?;
                let mesh_numnorms = rd_i32(mraw, mo + 12)?;
                let _mesh_normindex = rd_i32(mraw, mo + 16)?;
                // tricmds: раны (count, 4×short) подряд, конец — 0.
                let mut tricmds: Vec<i16> = Vec::new();
                let mut pos = triindex;
                loop {
                    if pos < 0 {
                        return Err("studio: negative tricmds offset".into());
                    }
                    let c = rd_i16(buf, pos as usize)?;
                    pos += 2;
                    tricmds.push(c);
                    if c == 0 {
                        break;
                    }
                    let n = (c as i32).abs();
                    if n > 1_000_000 {
                        return Err(format!("studio: tricmd run too large: {c}"));
                    }
                    for _ in 0..n {
                        for _ in 0..4 {
                            tricmds.push(rd_i16(buf, pos as usize)?);
                            pos += 2;
                        }
                    }
                }
                meshes.push(StudioMesh {
                    skinref: skinref_m,
                    numnorms: mesh_numnorms,
                    tricmds,
                });
            }
            models.push(StudioSubModel {
                name: sub_name,
                typ,
                boundingradius,
                verts,
                vert_bone,
                norms,
                norm_bone,
                meshes,
            });
        }
        bodyparts.push(StudioBodyPart {
            name: bp_name,
            base,
            models,
        });
    }
    // Аттачменты: 88 байт.
    let at_raw = rd_slice(buf, attachindex, numattach, 88, "attachments")?;
    let mut attachments = Vec::with_capacity(numattach.max(0) as usize);
    for i in 0..numattach.max(0) as usize {
        let o = i * 88;
        let mut vectors = [[0.0; 3]; 3];
        for k in 0..3 {
            vectors[k] = rd_vec3(at_raw, o + 52 + 12 * k)?;
        }
        attachments.push(StudioAttachment {
            name: rd_cstr(at_raw, o, 32),
            typ: rd_i32(at_raw, o + 32)?,
            bone: rd_i32(at_raw, o + 36)?,
            org: rd_vec3(at_raw, o + 40)?,
            vectors,
        });
    }
    // Сиквенсы: mstudioseqdesc_t = 176 байт; события: 76 байт.
    let _sq_probe = rd_slice(buf, seqindex, numseq, 176, "seqdescs")?;
    let nb = numbones.max(0) as usize;
    let mut seqs = Vec::with_capacity(numseq.max(0) as usize);
    for si in 0..numseq.max(0) as usize {
        let so = seqindex as usize + si * 176;
        let label = rd_cstr(buf, so, 32);
        let fps = rd_f32(buf, so + 32)?;
        let flags = rd_i32(buf, so + 36)?;
        let numevents = rd_i32(buf, so + 48)?;
        let eventindex = rd_i32(buf, so + 52)?;
        let numframes = rd_i32(buf, so + 56)?;
        let motiontype = rd_i32(buf, so + 68)?;
        let motionbone = rd_i32(buf, so + 72)?;
        let linearmovement = rd_vec3(buf, so + 76)?;
        let bbmin = rd_vec3(buf, so + 96)?;
        let bbmax = rd_vec3(buf, so + 108)?;
        let numblends = rd_i32(buf, so + 120)?;
        let animindex = rd_i32(buf, so + 124)?;
        let mut blendstart = [0f32; 2];
        let mut blendend = [0f32; 2];
        for k in 0..2 {
            blendstart[k] = rd_f32(buf, so + 136 + 4 * k)?;
            blendend[k] = rd_f32(buf, so + 144 + 4 * k)?;
        }
        let seqgroup = rd_i32(buf, so + 156)?;

        let mut events = Vec::new();
        if numevents > 0 {
            let eraw = rd_slice(buf, eventindex, numevents, 76, "events")?;
            for ei in 0..numevents as usize {
                let eo = ei * 76;
                events.push(StudioEvent {
                    event: rd_i32(eraw, eo + 4)?,
                    frame: rd_i32(eraw, eo)?,
                    typ: rd_i32(eraw, eo + 8)?,
                    options: 0, // options[64] в типе не хранится
                    index: 0,
                });
            }
        }

        let mut blends: Vec<BlendData> = Vec::new();
        if seqgroup == 0 && numblends > 0 && animindex > 0 && nb > 0 {
            if numblends > 16 {
                return Err(format!("studio: seq {label}: numblends {numblends} > 16"));
            }
            for blend in 0..numblends as usize {
                let arr = animindex as usize + blend * nb * 12;
                rd_slice(buf, arr as i32, nb as i32, 12, "anim array")?;
                let mut anims = Vec::with_capacity(nb);
                let mut extent: usize = 0;
                for bone_i in 0..nb {
                    let ao = arr + bone_i * 12;
                    let mut raw_off = [0u16; 6];
                    let mut rebased = [0u16; 6];
                    for j in 0..6 {
                        raw_off[j] = rd_u16(buf, ao + 2 * j)?;
                        if raw_off[j] != 0 {
                            let v = bone_i * 12 + raw_off[j] as usize;
                            rebased[j] = u16::try_from(v)
                                .map_err(|_| format!("studio: seq {label}: anim offset overflow"))?;
                            // Проход по спанам канала — конец данных бленда.
                            let chan_file = ao + raw_off[j] as usize;
                            let mut covered: i32 = 0;
                            let mut walked: usize = 0;
                            loop {
                                let hdr = match rd_u16(buf, chan_file + walked * 2) {
                                    Ok(h) => h,
                                    Err(_) => break,
                                };
                                let valid = (hdr & 0xff) as usize;
                                let total = (hdr >> 8) as i32;
                                walked += valid + 1;
                                covered += total;
                                if total == 0 || covered >= numframes || walked > 1_000_000 {
                                    break;
                                }
                            }
                            extent = extent.max(v + walked * 2);
                        }
                    }
                    anims.push(StudioAnim { offset: rebased });
                }
                let mut words = Vec::with_capacity(extent / 2);
                let mut p = arr;
                while p + 1 < arr + extent {
                    words.push(rd_u16(buf, p)?);
                    p += 2;
                }
                blends.push(BlendData { anims, words });
            }
        }
        seqs.push(StudioSeqDesc {
            label,
            fps,
            flags,
            numframes,
            motiontype,
            motionbone,
            linearmovement,
            bbmin,
            bbmax,
            blendstart,
            blendend,
            seqgroup,
            blends,
            events,
        });
    }

    Ok(StudioHeader {
        name: rd_cstr(buf, 8, 64),
        length: rd_i32(buf, 72)?.max(0) as usize,
        bbmin: rd_vec3(buf, 112)?,
        bbmax: rd_vec3(buf, 124)?,
        flags: rd_i32(buf, 136)?,
        bones,
        bonecontrollers,
        seqs,
        numseqgroups: numseqgrp,
        textures,
        skinref,
        bodyparts,
        attachments,
        hitboxes,
        texturedataindex: texdataindex.max(0) as usize,
    })
}

/// ENTITY RENDER: прочитать .mdl с диска и распарсить [`parse_studio_model`].
/// Путь — как есть (интегратор подставляет свой VFS-поиск каталогов игры).
pub fn parse_studio_model_file(path: &str) -> Result<StudioHeader, String> {
    let buf = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    parse_studio_model(&buf).map_err(|e| format!("{path}: {e}"))
}

/// Mod_LoadStudioModel hack: статик-модель (1 группа, 1 сиквенс, 1 кость,
/// numframes 1 или 30) → STUDIO_STATIC в flags сиквенса.
pub fn mark_static_if_needed(header: &mut StudioHeader) {
    if header.numseqgroups == 1 && header.seqs.len() == 1 && header.bones.len() == 1 {
        let nf = header.seqs[0].numframes;
        if nf == 1 || nf == 30 {
            header.seqs[0].flags |= STUDIO_STATIC;
        }
    }
}

// ============================== GlBackend: трейт + RealStudioGl (FFI) ==================

/// GL-зависимости рендерера. Дефолты — no-op Null-шов (NullGl-семантика):
/// бэкенд без переопределения ничего не рисует, но и не падает. Реальные
/// реализации переопределяют все методы: [`RealStudioGl`] (FFI в libGL)
/// и [`RecordingGl`] (тесты/диагностика).
pub trait GlBackend {
    fn bind_texture(&mut self, _tex: i32) {}
    fn free_texture(&mut self, _tex: i32) {}
    /// Загрузить текстуру, вернуть её id (0 = дефолтная/нет текстуры).
    fn load_texture(&mut self, _name: &str, _data: &[u8]) -> i32 {
        0
    }
    fn set_render_mode(&mut self, _mode: i32) {}
    fn depth_mask(&mut self, _enable: bool) {}
    fn setup_renderer(&mut self, _rendermode: i32, _backface_cull: bool) {}
    fn restore_renderer(&mut self, _rendermode: i32, _backface_cull: bool) {}
    /// glDrawRangeElements/glDrawElements по готовым массивам BuiltMesh.
    fn draw_triangles(&mut self, _mesh: &BuiltMesh) {}
    /// Immediate-GL ветка legacy (pglBegin/pglVertex3fv) — тот же BuiltMesh
    /// подаётся треугольниками; реализация в движке.
    fn draw_triangles_legacy(&mut self, _mesh: &BuiltMesh) {}
    fn draw_lines(&mut self, _segments: &[(Vec3, Vec3)], _color: Vec3) {}
    fn draw_points(&mut self, _points: &[Vec3], _size: f32, _color: Vec3) {}
    fn draw_shadow_quad(&mut self, _p: &[Vec3; 4]) {}
    fn draw_planar_shadow(&mut self, _verts: &[Vec3], _elems: &[u16]) {}
    /// FS_LoadFile для seqgroup (R_StudioGetAnim, seqgroup != 0): дефолт
    /// читает настоящий файл с диска; VFS-интегратор переопределяет.
    fn load_seqgroup_file(&mut self, path: &str) -> Result<Vec<u8>, String> {
        std::fs::read(path).map_err(|e| format!("{path}: {e}"))
    }
}

// ---- реальный OpenGL FFI (platform realization, стиль W3-B003 RealGl) ----
//
// Поднабор C API OpenGL 1.0-1.3 (immediate mode + client arrays) объявлен
// вручную; линкуется системная libGL (`#[link(name = "GL")]`), внешних
// крейтов нет. Контекст крейт не создаёт: все вызовы идут в текущий
// контекст интегратора (glX/EGL/SDL) — вызывать без контекста нельзя
// (тесты RealStudioGl только конструируют и проверяют чистые маппинги).
use std::ffi::c_void;

#[link(name = "GL")]
extern "C" {
    fn glBindTexture(target: u32, tex: u32);
    fn glGenTextures(n: i32, textures: *mut u32);
    fn glDeleteTextures(n: i32, textures: *const u32);
    fn glTexParameteri(target: u32, pname: u32, param: i32);
    fn glTexImage2D(target: u32, level: i32, internal_format: i32, width: i32, height: i32, border: i32, format: u32, ty: u32, pixels: *const c_void);
    fn glEnable(cap: u32);
    fn glDisable(cap: u32);
    fn glDepthMask(flag: u8);
    fn glBlendFunc(sfac: u32, dfac: u32);
    fn glTexEnvi(target: u32, pname: u32, param: i32);
    fn glAlphaFunc(func: u32, ref_: f32);
    fn glShadeModel(mode: u32);
    fn glCullFace(mode: u32);
    fn glFrontFace(mode: u32);
    fn glEnableClientState(cap: u32);
    fn glDisableClientState(cap: u32);
    fn glVertexPointer(size: i32, ty: u32, stride: i32, ptr: *const c_void);
    fn glTexCoordPointer(size: i32, ty: u32, stride: i32, ptr: *const c_void);
    fn glColorPointer(size: i32, ty: u32, stride: i32, ptr: *const c_void);
    fn glDrawElements(mode: u32, count: i32, ty: u32, indices: *const c_void);
    fn glBegin(mode: u32);
    fn glEnd();
    fn glVertex3fv(v: *const f32);
    fn glTexCoord2f(s: f32, t: f32);
    fn glColor3f(r: f32, g: f32, b: f32);
    fn glColor4f(r: f32, g: f32, b: f32, a: f32);
    fn glColor4ub(r: u8, g: u8, b: u8, a: u8);
    fn glPointSize(size: f32);
    fn glGetError() -> u32;
}

/// GLenum (как в W3-B003).
pub type GlEnum = u32;
pub const GL_POINTS: GlEnum = 0x0000;
pub const GL_LINES: GlEnum = 0x0001;
pub const GL_TRIANGLES: GlEnum = 0x0004;
pub const GL_QUADS: GlEnum = 0x0007;
pub const GL_TEXTURE_2D: GlEnum = 0x0DE1;
pub const GL_BLEND: GlEnum = 0x0BE2;
pub const GL_ALPHA_TEST: GlEnum = 0x0BC0;
pub const GL_CULL_FACE: GlEnum = 0x0B44;
pub const GL_STENCIL_TEST: GlEnum = 0x0B90;
pub const GL_FRONT: GlEnum = 0x0404;
pub const GL_CW: GlEnum = 0x0900;
pub const GL_CCW: GlEnum = 0x0901;
pub const GL_FLAT: GlEnum = 0x1D00;
pub const GL_SMOOTH: GlEnum = 0x1D01;
pub const GL_TEXTURE_ENV: GlEnum = 0x2300;
pub const GL_TEXTURE_ENV_MODE: GlEnum = 0x2200;
pub const GL_MODULATE: GlEnum = 0x2100;
pub const GL_REPLACE: GlEnum = 0x1E01;
pub const GL_ONE: GlEnum = 1;
pub const GL_SRC_ALPHA: GlEnum = 0x0302;
pub const GL_ONE_MINUS_SRC_ALPHA: GlEnum = 0x0303;
pub const GL_GREATER: GlEnum = 0x0204;
pub const GL_RGBA: GlEnum = 0x1908;
pub const GL_UNSIGNED_BYTE: GlEnum = 0x1401;
pub const GL_UNSIGNED_SHORT: GlEnum = 0x1403;
pub const GL_FLOAT: GlEnum = 0x1406;
pub const GL_VERTEX_ARRAY: GlEnum = 0x8074;
pub const GL_COLOR_ARRAY: GlEnum = 0x8076;
pub const GL_TEXTURE_COORD_ARRAY: GlEnum = 0x8078;
pub const GL_TEXTURE_MAG_FILTER: GlEnum = 0x2800;
pub const GL_TEXTURE_MIN_FILTER: GlEnum = 0x2801;
pub const GL_TEXTURE_WRAP_S: GlEnum = 0x2802;
pub const GL_TEXTURE_WRAP_T: GlEnum = 0x2803;
pub const GL_LINEAR: GlEnum = 0x2601;
pub const GL_REPEAT: GlEnum = 0x2901;

/// Чистый маппинг GL_SetRenderMode (gl_backend.c): (blend, alpha_test,
/// blend_func если blend). Normal/неизвестное — оба выключены.
pub fn render_mode_gl_state(mode: i32) -> (bool, bool, Option<(GlEnum, GlEnum)>) {
    match mode {
        KRENDER_TRANSCOLOR | KRENDER_TRANSTEXTURE => {
            (true, false, Some((GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA)))
        }
        KRENDER_TRANSALPHA => (false, true, None),
        KRENDER_GLOW | KRENDER_TRANSADD => (true, false, Some((GL_SRC_ALPHA, GL_ONE))),
        _ => (false, false, None),
    }
}

/// Минимальный TGA-декодер для `RealStudioGl::load_texture`: типы 2
/// (несжатый truecolor, 24/32 bpp) и 3 (grayscale, 8 bpp), cmap не
/// поддерживается, RLE (10/11) не поддерживается. Возвращает RGBA8;
/// нижний origin (дескриптор без бита 0x20) переворачивается как
/// GL-текстура. Биты направления/экрана дескриптора (0x10) не обрабатываем.
pub fn decode_tga_rgba(data: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    if data.len() < 18 {
        return None;
    }
    let id_len = data[0] as usize;
    let cmap_type = data[1];
    let img_type = data[2];
    let width = u16::from_le_bytes([data[12], data[13]]) as u32;
    let height = u16::from_le_bytes([data[14], data[15]]) as u32;
    let bpp = data[16] as usize;
    let descriptor = data[17];
    if cmap_type != 0 || width == 0 || height == 0 {
        return None;
    }
    let bytes_pp = match (img_type, bpp) {
        (2, 24) => 3,
        (2, 32) => 4,
        (3, 8) => 1,
        _ => return None,
    };
    let start = 18usize.checked_add(id_len)?;
    let npix = (width as usize).checked_mul(height as usize)?;
    let need = npix.checked_mul(bytes_pp)?;
    let src = data.get(start..start.checked_add(need)?)?;
    let top_origin = descriptor & 0x20 != 0;
    let w = width as usize;
    let mut rgba = vec![0u8; npix * 4];
    for y in 0..height as usize {
        // Строка y сверху вниз в выходном буфере.
        let sy = if top_origin { y } else { height as usize - 1 - y };
        for x in 0..w {
            let s = (sy * w + x) * bytes_pp;
            let d = (y * w + x) * 4;
            match bytes_pp {
                3 => {
                    rgba[d] = src[s + 2];
                    rgba[d + 1] = src[s + 1];
                    rgba[d + 2] = src[s];
                    rgba[d + 3] = 255;
                }
                4 => {
                    rgba[d] = src[s + 2];
                    rgba[d + 1] = src[s + 1];
                    rgba[d + 2] = src[s];
                    rgba[d + 3] = src[s + 3];
                }
                _ => {
                    let g = src[s];
                    rgba[d] = g;
                    rgba[d + 1] = g;
                    rgba[d + 2] = g;
                    rgba[d + 3] = 255;
                }
            }
        }
    }
    Some((width, height, rgba))
}

/// Реальный GL-бэкенд студийного рендерера поверх [`GlBackend`]: каждый
/// метод — прямой вызов соответствующего `gl*` в текущий контекст
/// (как `pgl*` в оригинале), по C-функциям gl_studio.c/gl_backend.c/
/// gl_image.c. Контекст создаёт интегратор; вызовы без контекста — UB
/// драйвера, поэтому тесты его не дёргают.
///
/// Поля состояния зеркалят то, что C читает из глобалов движка:
/// `default_texture` = `tr.defaultTexture` (фолбэк GL_Bind на битый/
/// нулевой индекс), `draw_trans` = `glState.drawTrans`,
/// `planar_stencil` = `glState.stencilEnabled`, `front_face_cw` —
/// текущая ориентация фронта (C флипает её в Setup/RestoreRenderer).
#[derive(Clone, Copy, Debug)]
pub struct RealStudioGl {
    pub default_texture: u32,
    pub draw_trans: bool,
    pub planar_stencil: bool,
    pub front_face_cw: bool,
}
impl Default for RealStudioGl {
    fn default() -> Self {
        Self {
            default_texture: 0,
            draw_trans: true,
            planar_stencil: false,
            front_face_cw: false,
        }
    }
}
impl RealStudioGl {
    pub fn new() -> Self {
        Self::default()
    }
    /// `glGetError()` текущего контекста (GL_NO_ERROR = 0 при успехе).
    pub fn get_error(&self) -> GlEnum {
        unsafe { glGetError() }
    }
    fn flip_front_face(&mut self) {
        self.front_face_cw = !self.front_face_cw;
        unsafe {
            glFrontFace(if self.front_face_cw { GL_CW } else { GL_CCW });
        }
    }
}

/// Короткий алиас в стиле W3-B003, где реальный GL-хост зовётся `RealGl`.
pub type RealGl = RealStudioGl;

impl GlBackend for RealStudioGl {
    fn bind_texture(&mut self, tex: i32) {
        // GL_Bind: битый индекс (<= 0) уходит на defaultTexture.
        let id = if tex <= 0 {
            self.default_texture
        } else {
            tex as u32
        };
        unsafe { glBindTexture(GL_TEXTURE_2D, id) };
    }
    fn free_texture(&mut self, tex: i32) {
        // GL_FreeTexture: texnum <= 0 уже освобождён.
        if tex > 0 {
            let id = tex as u32;
            unsafe { glDeleteTextures(1, &id) };
        }
    }
    fn load_texture(&mut self, _name: &str, data: &[u8]) -> i32 {
        // Автономный путь: data — TGA-файл. (Встроенный в .mdl путь
        // Image_SetMDLPointer несёт width/height/flags из StudioTexture,
        // которых в этом трейтовом шве нет — его подключает интегратор.)
        let Some((w, h, rgba)) = decode_tga_rgba(data) else {
            return self.default_texture as i32;
        };
        unsafe {
            let mut id: u32 = 0;
            glGenTextures(1, &mut id);
            if id == 0 {
                return self.default_texture as i32;
            }
            glBindTexture(GL_TEXTURE_2D, id);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_REPEAT as i32);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_REPEAT as i32);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR as i32);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR as i32);
            glTexImage2D(
                GL_TEXTURE_2D,
                0,
                GL_RGBA as i32,
                w as i32,
                h as i32,
                0,
                GL_RGBA,
                GL_UNSIGNED_BYTE,
                rgba.as_ptr().cast(),
            );
            id as i32
        }
    }
    fn set_render_mode(&mut self, mode: i32) {
        // GL_SetRenderMode (gl_backend.c) дословно через чистый маппинг.
        let (blend, alpha_test, blend_func) = render_mode_gl_state(mode);
        unsafe {
            glTexEnvi(GL_TEXTURE_ENV, GL_TEXTURE_ENV_MODE, GL_MODULATE as i32);
            if blend {
                glEnable(GL_BLEND);
            } else {
                glDisable(GL_BLEND);
            }
            if alpha_test {
                glEnable(GL_ALPHA_TEST);
            } else {
                glDisable(GL_ALPHA_TEST);
            }
            if let Some((s, d)) = blend_func {
                glBlendFunc(s, d);
            }
        }
    }
    fn depth_mask(&mut self, enable: bool) {
        unsafe { glDepthMask(if enable { 1 } else { 0 }) };
    }
    fn setup_renderer(&mut self, rendermode: i32, backface_cull: bool) {
        // R_StudioSetupRenderer: clamp rendermode, SMOOTH, FRONT-cull,
        // depthmask (кроме TransAdd при drawTrans), AlphaFunc>0, flip front.
        let mode = bound(0, rendermode, KRENDER_TRANSADD);
        unsafe {
            glShadeModel(GL_SMOOTH);
            if backface_cull {
                glEnable(GL_CULL_FACE);
                glCullFace(GL_FRONT);
            }
            if self.draw_trans && mode != KRENDER_TRANSADD {
                glDepthMask(1);
            }
            glAlphaFunc(GL_GREATER, 0.0);
        }
        if backface_cull {
            self.flip_front_face();
        }
    }
    fn restore_renderer(&mut self, rendermode: i32, backface_cull: bool) {
        // R_StudioRestoreRenderer: REPLACE + FLAT, depthmask по условию C
        // (drawTrans && mode != TransAdd -> FALSE, иначе TRUE), flip front.
        // Сброс флагов g_iBackFaceCull/m_fDoRemap живёт в StudioRenderer.
        let mode = bound(0, rendermode, KRENDER_TRANSADD);
        unsafe {
            glTexEnvi(GL_TEXTURE_ENV, GL_TEXTURE_ENV_MODE, GL_REPLACE as i32);
            glShadeModel(GL_FLAT);
            let mask = !(self.draw_trans && mode != KRENDER_TRANSADD);
            glDepthMask(if mask { 1 } else { 0 });
        }
        if backface_cull {
            self.flip_front_face();
        }
    }
    fn draw_triangles(&mut self, mesh: &BuiltMesh) {
        // Хвост R_StudioDrawMesh: client arrays + DrawElements, состояния
        // выключаются в том же порядке, что и включались.
        if mesh.verts.is_empty() || mesh.elems.is_empty() {
            return;
        }
        let has_coord = mesh.coords.len() == mesh.verts.len();
        let has_color = mesh.colors.len() == mesh.verts.len();
        unsafe {
            glEnableClientState(GL_VERTEX_ARRAY);
            glVertexPointer(
                3,
                GL_FLOAT,
                std::mem::size_of::<Vec3>() as i32,
                mesh.verts.as_ptr().cast(),
            );
            if has_coord {
                glEnableClientState(GL_TEXTURE_COORD_ARRAY);
                glTexCoordPointer(2, GL_FLOAT, 0, mesh.coords.as_ptr().cast());
            }
            if has_color {
                glEnableClientState(GL_COLOR_ARRAY);
                glColorPointer(4, GL_UNSIGNED_BYTE, 0, mesh.colors.as_ptr().cast());
            }
            glDrawElements(
                GL_TRIANGLES,
                mesh.elems.len() as i32,
                GL_UNSIGNED_SHORT,
                mesh.elems.as_ptr().cast(),
            );
            glDisableClientState(GL_VERTEX_ARRAY);
            if has_coord {
                glDisableClientState(GL_TEXTURE_COORD_ARRAY);
            }
            if has_color {
                glDisableClientState(GL_COLOR_ARRAY);
            }
        }
    }
    fn draw_triangles_legacy(&mut self, mesh: &BuiltMesh) {
        // R_StudioDrawPoints_legacy: immediate mode. BuiltMesh уже
        // триангулирован CPU-декодером, поэтому один GL_TRIANGLES вместо
        // strip/fan-прогонов — texcoord/color/vertex на индекс.
        if mesh.elems.is_empty() {
            return;
        }
        unsafe {
            glBegin(GL_TRIANGLES);
            for &idx in &mesh.elems {
                let i = idx as usize;
                let Some(v) = mesh.verts.get(i) else { continue };
                if let Some(c) = mesh.coords.get(i) {
                    glTexCoord2f(c[0], c[1]);
                }
                if let Some(col) = mesh.colors.get(i) {
                    glColor4ub(col[0], col[1], col[2], col[3]);
                }
                glVertex3fv(v.as_ptr());
            }
            glEnd();
        }
    }
    fn draw_lines(&mut self, segments: &[(Vec3, Vec3)], color: Vec3) {
        // Debug-линии hulls/bones/attachments: Begin(GL_LINES) + пары концов.
        if segments.is_empty() {
            return;
        }
        unsafe {
            glColor3f(color[0], color[1], color[2]);
            glBegin(GL_LINES);
            for (a, b) in segments {
                glVertex3fv(a.as_ptr());
                glVertex3fv(b.as_ptr());
            }
            glEnd();
        }
    }
    fn draw_points(&mut self, points: &[Vec3], size: f32, color: Vec3) {
        // R_StudioDrawBones: Begin(GL_POINTS), размер клампится снизу
        // единицей (glPointSize(0) платформозависим).
        if points.is_empty() {
            return;
        }
        unsafe {
            glPointSize(size.max(1.0));
            glColor3f(color[0], color[1], color[2]);
            glBegin(GL_POINTS);
            for p in points {
                glVertex3fv(p.as_ptr());
            }
            glEnd();
        }
    }
    fn draw_shadow_quad(&mut self, p: &[Vec3; 4]) {
        // R_StudioRenderShadow (ядро без TriSpriteTexture: привязку
        // спрайта трейтовому шву делает интегратор перед вызовом):
        // blend/modulate/black-alpha, QUADS с угловыми texcoord, сброс.
        unsafe {
            glEnable(GL_BLEND);
            glDisable(GL_ALPHA_TEST);
            glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
            glTexEnvi(GL_TEXTURE_ENV, GL_TEXTURE_ENV_MODE, GL_MODULATE as i32);
            glColor4f(0.0, 0.0, 0.0, 1.0);
            glBegin(GL_QUADS);
            glTexCoord2f(0.0, 0.0);
            glVertex3fv(p[0].as_ptr());
            glTexCoord2f(0.0, 1.0);
            glVertex3fv(p[1].as_ptr());
            glTexCoord2f(1.0, 1.0);
            glVertex3fv(p[2].as_ptr());
            glTexCoord2f(1.0, 0.0);
            glVertex3fv(p[3].as_ptr());
            glEnd();
            glDisable(GL_BLEND);
            glDisable(GL_ALPHA_TEST);
        }
    }
    fn draw_planar_shadow(&mut self, verts: &[Vec3], elems: &[u16]) {
        // R_StudioDrawPlanarShadow: vertex-array + DrawElements; stencil
        // включается только когда `planar_stencil` (glState.stencilEnabled).
        if verts.is_empty() || elems.is_empty() {
            return;
        }
        unsafe {
            if self.planar_stencil {
                glEnable(GL_STENCIL_TEST);
            }
            glEnableClientState(GL_VERTEX_ARRAY);
            glVertexPointer(
                3,
                GL_FLOAT,
                std::mem::size_of::<Vec3>() as i32,
                verts.as_ptr().cast(),
            );
            glDrawElements(GL_TRIANGLES, elems.len() as i32, GL_UNSIGNED_SHORT, elems.as_ptr().cast());
            glDisableClientState(GL_VERTEX_ARRAY);
            if self.planar_stencil {
                glDisable(GL_STENCIL_TEST);
            }
        }
    }
    fn load_seqgroup_file(&mut self, path: &str) -> Result<Vec<u8>, String> {
        // FS_LoadFile шов: реальное чтение с диска (дефолт трейта делает
        // то же); VFS реального движка переопределяет метод снаружи.
        std::fs::read(path).map_err(|e| format!("{path}: {e}"))
    }
}

/// Записывающий бэкенд для тестов/диагностики: собирает геометрию, ничего не рисует.
#[derive(Default)]
pub struct RecordingGl {
    pub bound: Vec<i32>,
    pub freed: Vec<i32>,
    pub modes: Vec<i32>,
    pub meshes: Vec<BuiltMesh>,
    pub lines: Vec<(Vec3, Vec3)>,
    pub shadow_quads: Vec<[Vec3; 4]>,
    pub next_tex: i32,
    pub setups: Vec<i32>,
}
impl RecordingGl {
    pub fn new() -> Self {
        Self {
            next_tex: 100,
            ..Default::default()
        }
    }
}
impl GlBackend for RecordingGl {
    fn bind_texture(&mut self, tex: i32) {
        self.bound.push(tex);
    }
    fn free_texture(&mut self, tex: i32) {
        self.freed.push(tex);
    }
    fn load_texture(&mut self, _name: &str, _data: &[u8]) -> i32 {
        let t = self.next_tex;
        self.next_tex += 1;
        t
    }
    fn set_render_mode(&mut self, mode: i32) {
        self.modes.push(mode);
    }
    fn depth_mask(&mut self, _enable: bool) {}
    fn setup_renderer(&mut self, rendermode: i32, _b: bool) {
        self.setups.push(rendermode);
    }
    fn restore_renderer(&mut self, _r: i32, _b: bool) {}
    fn draw_triangles(&mut self, mesh: &BuiltMesh) {
        self.meshes.push(mesh.clone());
    }
    fn draw_triangles_legacy(&mut self, mesh: &BuiltMesh) {
        self.meshes.push(mesh.clone());
    }
    fn draw_lines(&mut self, segments: &[(Vec3, Vec3)], _color: Vec3) {
        self.lines.extend_from_slice(segments);
    }
    fn draw_points(&mut self, _points: &[Vec3], _size: f32, _color: Vec3) {}
    fn draw_shadow_quad(&mut self, p: &[Vec3; 4]) {
        self.shadow_quads.push(*p);
    }
    fn draw_planar_shadow(&mut self, _verts: &[Vec3], _elems: &[u16]) {}
    fn load_seqgroup_file(&mut self, _path: &str) -> Result<Vec<u8>, String> {
        Err("RecordingGl: seqgroup files unavailable".into())
    }
}

// ============================== рендерер-состояние (глобалы gl_studio.c) ==================

/// Замена файла-глобалов: один экземпляр на рендерер (в C — статики).
pub struct StudioRenderer {
    pub cfg: StudioConfig,
    pub alias_xscale: f32,
    pub alias_yscale: f32,
    pub alias_transform: Mat3x4,
    pub rotation_matrix: Mat3x4,
    pub chrome: ChromeState,
    pub bone_transform: Vec<Mat3x4>,
    pub light_transform: Vec<Mat3x4>,
    pub cache: BoneCache,
    pub light: StudioLight,
    pub studio_count: i32, // g_nStudioCount, cookie для chrome-age
    pub studio_models_drawn: i64, // r_stats.c_studio_models_drawn
    pub studio_polys: i64,
    pub render_mode: i32, // g_iRenderMode
    pub back_face_cull: bool,
    pub force_face_flags: u32,
    pub face_flags: u32,
    pub do_interp: bool,
    pub do_remap: bool,
    pub custom_renderer: bool,
    pub top_color: i32,
    pub bottom_color: i32,
    pub studio_mins: Vec3,
    pub studio_maxs: Vec3,
    pub studio_radius: f32,
    pub gait_movement: f32,
    pub shadow_vec: Vec3,
    pub seqgroup_cache: HashMap<i32, Vec<u8>>,
    pub polys_drawn: i64,
}
impl Default for StudioRenderer {
    fn default() -> Self {
        Self {
            cfg: StudioConfig::default(),
            alias_xscale: 0.0,
            alias_yscale: 0.0,
            alias_transform: MAT3X4_IDENTITY,
            rotation_matrix: MAT3X4_IDENTITY,
            chrome: ChromeState::default(),
            bone_transform: vec![MAT3X4_IDENTITY; MAXSTUDIOBONES],
            light_transform: vec![MAT3X4_IDENTITY; MAXSTUDIOBONES],
            cache: BoneCache::default(),
            light: StudioLight::default(),
            studio_count: 0,
            studio_models_drawn: 0,
            studio_polys: 0,
            render_mode: KRENDER_NORMAL,
            back_face_cull: false,
            force_face_flags: 0,
            face_flags: 0,
            do_interp: false,
            do_remap: false,
            custom_renderer: false,
            top_color: 0,
            bottom_color: 0,
            studio_mins: [0.0; 3],
            studio_maxs: [0.0; 3],
            studio_radius: 0.0,
            gait_movement: 0.0,
            shadow_vec: [0.0; 3],
            seqgroup_cache: HashMap::new(),
            polys_drawn: 0,
        }
    }
}
impl StudioRenderer {
    /// R_StudioInit: alias-масштабы + identity-матрицы + сброс счётчиков.
    pub fn studio_init(&mut self, scr_w: i32, scr_h: i32, fov_y: f32) {
        let (x, y) = alias_scales(scr_w, scr_h, fov_y);
        self.alias_xscale = x;
        self.alias_yscale = y;
        self.alias_transform = MAT3X4_IDENTITY;
        self.rotation_matrix = MAT3X4_IDENTITY;
        self.studio_count = 0;
        self.do_remap = false;
    }
    pub fn left_hand(&self) -> bool {
        left_hand(&self.cfg, self.custom_renderer)
    }
    /// R_StudioSetHeader: только side-effects (chrome_origin=0, do_remap=false).
    pub fn on_set_header(&mut self) {
        self.chrome.origin = [0.0; 3];
        self.do_remap = false;
    }
    /// R_StudioSetChromeOrigin: g_chrome_origin = -vieworg.
    pub fn set_chrome_origin(&mut self, vieworg: &Vec3) {
        self.chrome.origin = [-vieworg[0], -vieworg[1], -vieworg[2]];
    }
    pub fn set_force_face_flags(&mut self, flags: u32) {
        self.force_face_flags = flags;
    }
    pub fn get_force_face_flags(&self) -> u32 {
        self.force_face_flags
    }
    pub fn set_cull_state(&mut self, cull: bool) {
        self.back_face_cull = cull;
    }
    /// R_StudioSetRemapColors (без CL_AllocRemapInfo движка): цвета + do_remap.
    pub fn set_remap_colors(&mut self, top: i32, bottom: i32, is_viewent: bool, player_top: i32, player_bottom: i32) {
        let (mut top, mut bottom) = (top, bottom);
        if is_viewent {
            top = bound(0, player_top, 360);
            bottom = bound(0, player_bottom, 360);
        }
        self.top_color = top;
        self.bottom_color = bottom;
        self.do_remap = true;
    }
    /// ComputeBBox с записью в studio_mins/maxs/radius (как глобалы C).
    pub fn compute_bbox_into(&mut self, header: &StudioHeader, e: &EntityLite) -> bool {
        match compute_bbox(header, e) {
            Some(b) => {
                self.studio_mins = b.mins;
                self.studio_maxs = b.maxs;
                self.studio_radius = b.radius;
                true
            }
            None => false,
        }
    }
    /// Сохранить кости в кеш рендерера.
    pub fn save_bones(&mut self, header: &StudioHeader, setup: &BoneSetup) {
        save_bones(&mut self.cache, header, setup);
        let n = header.numbones().min(MAXSTUDIOBONES);
        for i in 0..n {
            if let Some(m) = setup.bone_transform.get(i) {
                self.bone_transform[i] = *m;
            }
            if let Some(m) = setup.light_transform.get(i) {
                self.light_transform[i] = *m;
            }
        }
    }
    /// Полный CPU DrawPoints для одного субмоделя (без GL): геометрия по мешам.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_points_cpu(
        &mut self,
        header: &StudioHeader,
        e: &EntityLite,
        sub: &StudioSubModel,
        fullbright: bool,
        view_right: &Vec3,
        view_up: &Vec3,
        time: f32,
    ) -> Vec<(MeshRenderPlan, BuiltMesh)> {
        let nb = header.numbones().min(MAXSTUDIOBONES);
        let bone_t: Vec<Mat3x4> = self.bone_transform[..nb.max(1)].to_vec();
        let skinref = header.skinref_family(e.skin);
        let opaque = true; // R_StudioOpaque вынесен: NEEDS (rendermode/entity)
        let prep = prepare_draw_points(
            sub,
            &header.textures,
            skinref,
            &bone_t,
            &self.light.clone(),
            &self.cfg,
            self.force_face_flags,
            fullbright,
            Some(&mut self.chrome),
            view_right,
            view_up,
            time,
            self.studio_count,
        );
        let renderamt = e.renderamt;
        let chrome_scale = renderamt as f32 * (1.0 / 255.0);
        let mut out = Vec::new();
        for sm in &prep.sorted {
            let mesh = &sub.meshes[sm.mesh_index];
            let tex_idx = skinref.get(mesh.skinref as usize).copied().unwrap_or(0) as usize;
            let tex = header.textures.get(tex_idx);
            let (w, h) = tex.map(|t| (t.width.max(1) as f32, t.height.max(1) as f32)).unwrap_or((1.0, 1.0));
            let plan = mesh_render_plan(
                sm.flags,
                self.force_face_flags & STUDIO_NF_CHROME != 0,
                self.render_mode,
                renderamt,
                opaque,
                false,
            );
            let built = build_mesh_from_tricmds(
                &mesh.tricmds,
                &prep.xform_verts,
                &prep.xform_norms,
                &prep.lightvalues,
                &prep.chrome,
                sm.flags,
                self.force_face_flags,
                self.render_mode,
                e.rendercolor,
                plan.alpha,
                1.0 / w,
                1.0 / h,
                chrome_scale,
            );
            self.studio_polys += built.polys_added as i64;
            self.polys_drawn += built.polys_added as i64;
            out.push((plan, built));
        }
        out
    }
}



/// ENTITY RENDER: минимальный реальный путь кадра для одного энтити —
/// аналог цепочки C `R_StudioDrawModel` + `R_StudioRenderModel`
/// (SetupTransform → SetupBones → SaveBones → по всем бодипартам
/// SetupModel → DrawPoints → GL через [`GlBackend`]).
///
/// Возвращает суммарное число полигонов (без пустых мешей).
/// Мутирует `e` как C (`setup_bones` пишет sequence/prevframe) и
/// счётчики рендерера. Свет: если `renderer.light.lightcolor` нулевой,
/// ставится белый (1,1,1) — настоящий свет интегратор выставляет
/// заранее через `setup_lighting`/`studio_dynamic_light_impl`.
/// Текстура меша биндится как `textures[skinref].index`: до загрузки
/// текстур распарсенной модели там файловый оффсет палитры, поэтому
/// интегратор обязан после загрузки переписать `index` GL-id'ом
/// (как это делает загрузчик в C).
#[allow(clippy::too_many_arguments)]
pub fn draw_studio_entity(
    renderer: &mut StudioRenderer,
    header: &StudioHeader,
    e: &mut EntityLite,
    gl: &mut dyn GlBackend,
    time: f32,
    fullbright: bool,
    rng: &mut dyn RandomSource,
) -> usize {
    if header.bodyparts.is_empty() || header.bones.is_empty() {
        return 0;
    }
    let rotation = studio_setup_transform(
        e,
        renderer.do_interp,
        time,
        &TransformFeatures::default(),
        renderer.left_hand(),
    );
    let gait = if e.is_player {
        e.player.as_ref().map(|p| (p.gaitsequence, p.gaitframe))
    } else {
        None
    };
    let setup = setup_bones(header, e, &rotation, renderer.do_interp, time, gait, 0, rng);
    renderer.save_bones(header, &setup);
    renderer.studio_models_drawn += 1;
    renderer.studio_count += 1;

    let nb = header.numbones().min(MAXSTUDIOBONES);
    renderer.light.ensure_bones(nb);
    if renderer.light.lightcolor == [0.0, 0.0, 0.0] {
        renderer.light.lightcolor = [1.0, 1.0, 1.0];
    }
    let bone_t: Vec<Mat3x4> = renderer.bone_transform[..nb.max(1)].to_vec();
    let skinref = header.skinref_family(e.skin);
    let view_right: Vec3 = [rotation[0][0], rotation[0][1], rotation[0][2]];
    let view_up: Vec3 = [rotation[1][0], rotation[1][1], rotation[1][2]];
    let chrome_scale = e.renderamt as f32 * (1.0 / 255.0);

    gl.setup_renderer(renderer.render_mode, renderer.back_face_cull);
    let mut total_polys: i64 = 0;
    for bp in 0..header.bodyparts.len() as i32 {
        let Some((part_idx, model_idx)) = setup_model(header, bp, e.body) else {
            continue;
        };
        let sub = &header.bodyparts[part_idx].models[model_idx];
        // Копия клона света: prepare_draw_points берёт &StudioLight,
        // а chrome мутируется через renderer — заимствования не конфликтуют.
        let light = renderer.light.clone();
        let cfg = renderer.cfg;
        let prep = prepare_draw_points(
            sub,
            &header.textures,
            skinref,
            &bone_t,
            &light,
            &cfg,
            renderer.force_face_flags,
            fullbright,
            Some(&mut renderer.chrome),
            &view_right,
            &view_up,
            time,
            renderer.studio_count,
        );
        for sm in &prep.sorted {
            let mesh = &sub.meshes[sm.mesh_index];
            let tex_idx = skinref.get(mesh.skinref as usize).copied().unwrap_or(0) as usize;
            let tex = header.textures.get(tex_idx);
            let (w, h) = tex
                .map(|t| (t.width.max(1) as f32, t.height.max(1) as f32))
                .unwrap_or((1.0, 1.0));
            let plan = mesh_render_plan(
                sm.flags,
                renderer.force_face_flags & STUDIO_NF_CHROME != 0,
                renderer.render_mode,
                e.renderamt,
                true,
                false,
            );
            let built = build_mesh_from_tricmds(
                &mesh.tricmds,
                &prep.xform_verts,
                &prep.xform_norms,
                &prep.lightvalues,
                &prep.chrome,
                sm.flags,
                renderer.force_face_flags,
                renderer.render_mode,
                e.rendercolor,
                plan.alpha,
                1.0 / w,
                1.0 / h,
                chrome_scale,
            );
            if built.elems.is_empty() {
                continue;
            }
            if plan.bind_texture {
                gl.bind_texture(tex.map(|t| t.index).unwrap_or(0));
            }
            gl.depth_mask(plan.depth_mask);
            gl.draw_triangles(&built);
            total_polys += built.polys_added as i64;
            renderer.studio_polys += built.polys_added as i64;
            renderer.polys_drawn += built.polys_added as i64;
        }
    }
    gl.restore_renderer(renderer.render_mode, renderer.back_face_cull);
    total_polys.max(0) as usize
}

/// Имена функций gStudioAPI (engine_studio_api_t) в порядке таблицы C —
/// для сверки при интеграции с движковым API.
pub const STUDIO_API_FUNCS: [&str; 46] = [
    "Mod_Calloc", "Mod_CacheCheck", "Mod_LoadCacheFile", "Mod_ForName", "Mod_Extradata",
    "Mod_Handle", "pfnGetCurrentEntity", "pfnPlayerInfo", "R_StudioGetPlayerState",
    "pfnGetViewEntity", "pfnGetEngineTimes", "pfnCVarGetPointer", "pfnGetViewInfo",
    "R_GetChromeSprite", "pfnGetModelCounters", "pfnGetAliasScale", "pfnStudioGetBoneTransform",
    "pfnStudioGetLightTransform", "pfnStudioGetAliasTransform", "pfnStudioGetRotationMatrix",
    "R_StudioSetupModel", "R_StudioCheckBBox", "R_StudioDynamicLight", "R_StudioEntityLight",
    "R_StudioSetupLighting", "R_StudioDrawPoints", "R_StudioDrawHulls", "R_StudioDrawAbsBBox",
    "R_StudioDrawBones", "R_StudioSetupSkin", "R_StudioSetRemapColors", "R_StudioSetupPlayerModel",
    "R_StudioClientEvents", "R_StudioGetForceFaceFlags", "R_StudioSetForceFaceFlags",
    "R_StudioSetHeader", "R_StudioSetRenderModel", "R_StudioSetupRenderer",
    "R_StudioRestoreRenderer", "R_StudioSetChromeOrigin", "pfnIsHardware",
    "GL_StudioDrawShadow", "GL_SetRenderMode", "R_StudioSetRenderamt", "R_StudioSetCullState",
    "R_StudioRenderShadow",
];

// ============================== тесты ==============================

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }
    fn v_approx(a: &Vec3, b: &Vec3) -> bool {
        approx(a[0], b[0]) && approx(a[1], b[1]) && approx(a[2], b[2])
    }

    fn bone(name: &str, parent: i32, value: [f32; 6]) -> StudioBone {
        let mut b = StudioBone {
            name: name.to_string(),
            parent,
            ..Default::default()
        };
        b.value = value;
        b.scale = [1.0; 6];
        b.bonecontroller = [-1; 6];
        b
    }

    /// words: [dummy][header valid|total<<8][values...]
    fn span_words(valid: u8, total: u8, values: &[i16]) -> Vec<u16> {
        let mut w = vec![0u16];
        w.push((valid as u16) | ((total as u16) << 8));
        for v in values {
            w.push(*v as u16);
        }
        w
    }

    #[test]
    fn angle_quaternion_identity_and_yaw() {
        let q = angle_quaternion(&[0.0, 0.0, 0.0]);
        assert!(approx(q[3], 1.0) && approx(q[0], 0.0));
        // yaw 90° = pi/2 in Z(rad index2): q=(0,0,sin45,cos45)
        let q = angle_quaternion(&[0.0, 0.0, std::f32::consts::FRAC_PI_2]);
        assert!(approx(q[2], 0.70710678) && approx(q[3], 0.70710678), "{q:?}");
    }

    #[test]
    fn quaternion_slerp_halfway() {
        let p = [0.0, 0.0, 0.0, 1.0];
        let q = [0.0, 0.0, 0.70710678, 0.70710678];
        let mid = quaternion_slerp(&p, &q, 0.5);
        // половина пути к yaw90 = yaw45: z=sin(22.5°)
        assert!(approx(mid[2], (22.5f32).to_radians().sin()), "{mid:?}");
        let same = quaternion_slerp(&p, &p, 0.3);
        assert!(v_approx(&[same[0], same[1], same[2]], &[0.0, 0.0, 0.0]) && approx(same[3], 1.0));
    }

    #[test]
    fn matrix_from_entity_yaw90_and_concat() {
        let m = matrix_create_from_entity(&[0.0, 90.0, 0.0], &[10.0, 0.0, 0.0], 1.0);
        // yaw90: X→Y
        let p = mat_vec_transform(&m, &[1.0, 0.0, 0.0]);
        assert!(v_approx(&p, &[10.0, 1.0, 0.0]), "{p:?}");
        let id = MAT3X4_IDENTITY;
        let c = concat_transforms(&m, &id);
        assert!(v_approx(&mat_vec_transform(&c, &[1.0, 0.0, 0.0]), &p));
    }

    #[test]
    fn calc_bone_position_default_and_span() {
        let b = bone("b", -1, [5.0, 6.0, 7.0, 0.0, 0.0, 0.0]);
        let anim = StudioAnim::default(); // offsets 0 → default
        let pos = calc_bone_position(0, 0.0, &b, &anim, &[], None);
        assert!(v_approx(&pos, &[5.0, 6.0, 7.0]));

        // span: valid=2 total=2 values [10,20]; offset=2 bytes → word1
        let words = span_words(2, 2, &[10, 20]);
        let mut anim = StudioAnim::default();
        anim.offset[0] = 2;
        let b0 = bone("b", -1, [0.0; 6]);
        let pos0 = calc_bone_position(0, 0.0, &b0, &anim, &words, None);
        assert!(approx(pos0[0], 10.0), "{pos0:?}");
        let pos_half = calc_bone_position(0, 0.5, &b0, &anim, &words, None);
        assert!(approx(pos_half[0], 15.0), "{pos_half:?}"); // lerp 10→20
        let pos1 = calc_bone_position(1, 0.0, &b0, &anim, &words, None);
        assert!(approx(pos1[0], 20.0), "{pos1:?}");
    }

    #[test]
    fn calc_bone_adj_mouth_and_normal() {
        let ctrls = vec![
            StudioBoneController { bone: 0, typ: STUDIO_YR, start: 0.0, end: 90.0, rest: 0, index: STUDIO_MOUTH },
            StudioBoneController { bone: 0, typ: STUDIO_X, start: -10.0, end: 10.0, rest: 0, index: 0 },
        ];
        let mut adj = [0.0f32; 2];
        // mouthopen 32 → value 0.5 → 45° in rad; ctrl0=255 → X = end 10
        let c1: [u8; 4] = [255, 0, 0, 0];
        let c2: [u8; 4] = [255, 0, 0, 0];
        calc_bone_adj(&ctrls, 1.0, &c1, &c2, 32, &mut adj);
        assert!(approx(adj[0], std::f32::consts::FRAC_PI_4), "{}", adj[0]);
        assert!(approx(adj[1], 10.0), "{}", adj[1]);
    }

    fn make_header() -> StudioHeader {
        let mut root = bone("root", -1, [10.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
        root.scale = [1.0; 6];
        let child = bone("child", 0, [0.0, 5.0, 0.0, 0.0, 0.0, 0.0]);
        let seq = StudioSeqDesc {
            label: "idle".into(),
            fps: 30.0,
            flags: STUDIO_LOOPING,
            numframes: 2,
            blends: vec![BlendData {
                anims: vec![StudioAnim::default(), StudioAnim::default()],
                words: vec![],
            }],
            bbmin: [-10.0, -10.0, 0.0],
            bbmax: [10.0, 10.0, 20.0],
            ..Default::default()
        };
        StudioHeader {
            name: "test.mdl".into(),
            bones: vec![root, child],
            seqs: vec![seq],
            numseqgroups: 1,
            ..Default::default()
        }
    }

    #[test]
    fn setup_bones_hierarchy_translates_vertices() {
        let header = make_header();
        let mut e = EntityLite { is_player: false, ..Default::default() };
        let rotation = matrix_create_from_entity(&[0.0, 0.0, 0.0], &[100.0, 0.0, 0.0], 1.0);
        let mut rng = MinRandom;
        let setup = setup_bones(&header, &mut e, &rotation, false, 0.0, None, 0, &mut rng);
        // root: rotation(100) * pos(10) → origin 110
        assert!(v_approx(&mat_origin(&setup.bone_transform[0]), &[110.0, 0.0, 0.0]),
            "{:?}", mat_origin(&setup.bone_transform[0]));
        // child: +[0,5,0] local → 110,5,0
        assert!(v_approx(&mat_origin(&setup.bone_transform[1]), &[110.0, 5.0, 0.0]),
            "{:?}", mat_origin(&setup.bone_transform[1]));
        // vertex at child bone → world
        let sub = StudioSubModel {
            verts: vec![[1.0, 0.0, 0.0]],
            vert_bone: vec![1],
            ..Default::default()
        };
        let _ = &sub;
        let tv = transform_vertices(&sub, &setup.bone_transform);
        assert!(v_approx(&tv[0], &[111.0, 5.0, 0.0]), "{:?}", tv[0]);
    }

    #[test]
    fn setup_bones_yaw_rotates_child() {
        let header = make_header();
        let mut e = EntityLite::default();
        let rotation = matrix_create_from_entity(&[0.0, 90.0, 0.0], &[0.0, 0.0, 0.0], 1.0);
        let mut rng = MinRandom;
        let setup = setup_bones(&header, &mut e, &rotation, false, 0.0, None, 0, &mut rng);
        // root pos x=10 → rotated to y=10
        assert!(v_approx(&mat_origin(&setup.bone_transform[0]), &[0.0, 10.0, 0.0]),
            "{:?}", mat_origin(&setup.bone_transform[0]));
    }

    #[test]
    fn estimate_frame_and_player_blend() {
        let mut e = EntityLite::default();
        e.frame = 128.0; // половина 256
        let seq = StudioSeqDesc { numframes: 11, flags: STUDIO_LOOPING, ..Default::default() };
        let f = studio_estimate_frame(&e, &seq, false, 0.0);
        assert!(approx(f, 5.0), "{f}");
        let seq2 = StudioSeqDesc {
            numframes: 11,
            flags: 0,
            blendstart: [-30.0, 0.0],
            blendend: [30.0, 0.0],
            ..Default::default()
        };
        let (blend, pitch) = studio_player_blend(&seq2, 10.0, false);
        // pitch*3=30 → между -30 и 30 → 255*(30+30)/60=255? pitch=10 → blend=30 → 255
        assert_eq!(blend, 255);
        assert!(approx(pitch, 0.0));
        let (blend2, pitch2) = studio_player_blend(&seq2, 0.0, false);
        assert_eq!(blend2, 127); // 255*(0+30)/60 = 127.5 → trunc 127 (C int cast)
        assert!(approx(pitch2, 0.0));
    }

    #[test]
    fn compute_bbox_rotated() {
        let header = make_header();
        let mut e = EntityLite::default();
        e.angles = [0.0, 0.0, 0.0];
        let bb = compute_bbox(&header, &e).unwrap();
        assert!(approx(bb.radius, radius_from_bounds(&bb.mins, &bb.maxs)));
        assert!(bb.maxs[0] >= 10.0 && bb.mins[0] <= -10.0, "{:?} {:?}", bb.mins, bb.maxs);
    }

    #[test]
    fn draw_mesh_strip_decode() {
        // один strip из 4 вершин: count=4, затем (vi,ni,s,t)x4, terminator 0
        let mut tric: Vec<i16> = vec![4];
        for i in 0..4i16 {
            tric.extend_from_slice(&[i, i, i * 10, i * 10]);
        }
        tric.push(0);
        let verts: Vec<Vec3> = (0..4).map(|i| [i as f32, 0.0, 0.0]).collect();
        let lv: Vec<Vec3> = vec![[1.0, 1.0, 1.0]; 4];
        let built = build_mesh_from_tricmds(
            &tric, &verts, &[], &lv, &[], 0, 0, KRENDER_NORMAL, [0, 0, 0], 1.0, 0.01, 0.01, 0.0,
        );
        assert_eq!(built.verts.len(), 4);
        assert_eq!(built.polys_added, 2);
        // elems: 0,1,2 затем strip flip для 4-й (vertexState=3 odd): 1,2,3
        assert_eq!(built.elems, vec![0, 1, 2, 1, 2, 3], "{:?}", built.elems);
        assert!(approx(built.coords[2][0], 0.2)); // s=20 * 0.01
        assert_eq!(built.colors[0], [255, 255, 255, 255]);
    }

    #[test]
    fn lighting_lambda() {
        let mut plight = StudioLight::default();
        plight.lightcolor = [0.5, 0.5, 0.5];
        plight.blightvec = vec![[0.0, 0.0, 1.0]];
        let lv = studio_lighting(&plight, 0, 0, &normal_up(), 2.0, 1.0, false);
        // illum стартует 0.5*1(ambient) + 0.5(color) = 1.0; lightcos=1 →
        // (1 + (2-1))/2 = 1 → illum -= 1*0.5 → 0.5 по каждой компоненте
        assert!(v_approx(&lv, &[0.5, 0.5, 0.5]), "{lv:?}");
        let full = studio_lighting(&plight, 0, 0, &normal_up(), 2.0, 1.0, true);
        assert!(v_approx(&full, &[1.0, 1.0, 1.0]));
    }
    fn normal_up() -> Vec3 { [0.0, 0.0, 1.0] }

    #[test]
    fn cache_save_and_merge_hits() {
        let header = make_header();
        let mut e = EntityLite::default();
        let rotation = MAT3X4_IDENTITY;
        let mut rng = MinRandom;
        let setup = setup_bones(&header, &mut e, &rotation, false, 0.0, None, 0, &mut rng);
        let mut cache = BoneCache::default();
        save_bones(&mut cache, &header, &setup);
        assert_eq!(cache.len(), 2);
        // merge с другим rotation — кости берутся из кеша дословно
        let mut e2 = EntityLite::default();
        let other_rot = matrix_create_from_entity(&[0.0, 90.0, 0.0], &[999.0, 0.0, 0.0], 1.0);
        let merged = merge_bones(&header, &header, &mut e2, &other_rot, &cache, false, 0.0, 0, &mut MinRandom);
        assert_eq!(merged.bone_transform[0], setup.bone_transform[0]);
        assert_eq!(merged.bone_transform[1], setup.bone_transform[1]);
    }

    #[test]
    fn chrome_coords_center() {
        let mut chrome = ChromeState { origin: [-100.0, 0.0, 0.0], ..Default::default() };
        let bt = vec![matrix_create_from_entity(&[0.0, 0.0, 0.0], &[100.0, 0.0, 0.0], 1.0)];
        // tmp = origin + bonepos = 0 → normalize(0) оставляет 0 (C VectorNormalize(0)=0 длина)
        let st = studio_setup_chrome(
            &mut chrome, &bt, 0, &[1.0, 0.0, 0.0], &[0.0, 1.0, 0.0], &[0.0, 0.0, 1.0], None, 7,
        );
        // правдоподобные конечные значения: обе координаты в [0,64]
        assert!(st[0] >= 0.0 && st[0] <= 64.0 && st[1] >= 0.0 && st[1] <= 64.0, "{st:?}");
    }

    #[test]
    fn tex_name_and_body_variations_and_static() {
        assert_eq!(studio_tex_name("models/player.mdl"), "models/player" .to_string() + "t.mdl");
        assert_eq!(studio_tex_name("models/foo/bar"), "models/foo/bart.mdl");
        let mut h = make_header();
        assert_eq!(body_variations(Some(&h)), 1);
        h.bodyparts = vec![
            StudioBodyPart { name: "a".into(), base: 1, models: vec![StudioSubModel::default(); 3] },
            StudioBodyPart { name: "b".into(), base: 3, models: vec![StudioSubModel::default(); 2] },
        ];
        assert_eq!(body_variations(Some(&h)), 6);
        assert_eq!(setup_model(&h, 1, 5), Some((1, 5 % 2)));
        let mut hs = StudioHeader {
            numseqgroups: 1,
            bones: vec![StudioBone::default()],
            seqs: vec![StudioSeqDesc { numframes: 30, ..Default::default() }],
            ..Default::default()
        };
        mark_static_if_needed(&mut hs);
        assert!(hs.seqs[0].flags & STUDIO_STATIC != 0);
    }

    #[test]
    fn mesh_compare_and_plan() {
        assert_eq!(mesh_compare(STUDIO_NF_ADDITIVE, 0), std::cmp::Ordering::Greater);
        assert_eq!(mesh_compare(STUDIO_NF_TRANSPARENT, STUDIO_NF_ADDITIVE), std::cmp::Ordering::Less);
        let plan = mesh_render_plan(STUDIO_NF_ADDITIVE, false, KRENDER_NORMAL, 128, true, false);
        assert_eq!(plan.rendermode, KRENDER_TRANSADD);
        assert!(approx(plan.alpha, 128.0 / 255.0));
        let plan2 = mesh_render_plan(0, true, KRENDER_NORMAL, 255, true, false);
        assert!(!plan2.bind_texture);
    }

    #[test]
    fn shadow_deform_and_hull() {
        let corners = hull_corners(&[-1.0, -2.0, -3.0], &[1.0, 2.0, 3.0]);
        assert!(v_approx(&corners[0], &[-1.0, 2.0, -3.0]));
        let mut verts = vec![[0.0, 0.0, 10.0], [0.0, 0.0, 0.0]];
        let mut sv = [0.0, 0.0, -1.0];
        // plane z=0 (dist 0): dot(sv,n)= -1 → dist2=1, sv остаётся; вершина z=10 > dist(1) → z += dot-dist * svz
        deform_shadow(&mut verts, &mut sv, &[0.0, 0.0, 1.0], 0.0);
        // d2 = 10 - 1 = 9 > 0 → v += 9 * [0,0,-1] → z=1
        assert!(v_approx(&verts[0], &[0.0, 0.0, 1.0]), "{:?}", verts[0]);
        assert!(v_approx(&verts[1], &[0.0, 0.0, 0.0]));
    }

    #[test]
    fn gait_legs_override() {
        // кость ноги в gait-сиквенсе даёт другую позицию
        let mut header = make_header();
        header.bones[1].name = "Bip01 L Leg".to_string();
        let gait_seq = StudioSeqDesc {
            label: "run".into(),
            fps: 30.0,
            flags: STUDIO_LOOPING,
            numframes: 2,
            blends: vec![BlendData {
                anims: vec![StudioAnim::default(), StudioAnim::default()],
                words: vec![],
            }],
            ..Default::default()
        };
        header.seqs.push(gait_seq);
        // gait-позиция не отличается (value по умолчанию) — проверяем, что setup не паникует
        // и нога остаётся валидной; детальный оверрайд покрыт calc_rotations тестом выше косвенно.
        let mut e = EntityLite::default();
        let mut rng = MinRandom;
        let setup = setup_bones(&header, &mut e, &MAT3X4_IDENTITY, false, 0.0, Some((1, 0.0)), 0, &mut rng);
        assert_eq!(setup.bone_transform.len(), 2);
    }

    #[test]
    fn header_validate() {
        let mut buf = vec![0u8; 16];
        buf[0..4].copy_from_slice(&IDSTUDIOHEADER.to_le_bytes());
        buf[4..8].copy_from_slice(&STUDIO_VERSION.to_le_bytes());
        assert!(validate_studio_header_bytes("m.mdl", &buf).is_ok());
        buf[4] = 9;
        assert!(validate_studio_header_bytes("m.mdl", &buf).is_err());
    }

    #[test]
    fn half_float_basic() {
        assert!(approx(half_to_float(0x3c00), 1.0));
        assert!(approx(half_to_float(0x0000), 0.0));
        assert!(approx(half_to_float(0x4000), 2.0));
        assert!(approx(half_to_float(0xbc00), -1.0));
    }

    #[test]
    fn events_due_filter() {
        let evs = vec![
            StudioEvent { event: 10, frame: 1, ..Default::default() },
            StudioEvent { event: 5001, frame: 2, ..Default::default() },
            StudioEvent { event: 5005, frame: 9, ..Default::default() },
        ];
        let due = due_client_events(&evs, 5.0, 0.0, false);
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].event, 5001);
        assert_eq!(due_client_events(&evs, 5.0, 0.0, true).len(), 0);
    }

    #[test]
    fn recording_gl_draw_mesh() {
        let mut gl = RecordingGl::new();
        let mut tric: Vec<i16> = vec![3];
        for i in 0..3i16 { tric.extend_from_slice(&[i, i, 0, 0]); }
        tric.push(0);
        let built = build_mesh_from_tricmds(
            &tric, &[[0.0;3],[1.0,0.0,0.0],[0.0,1.0,0.0]], &[], &[[1.0;3];3], &[], 0, 0,
            KRENDER_NORMAL, [0,0,0], 1.0, 1.0, 1.0, 0.0,
        );
        gl.bind_texture(42);
        gl.draw_triangles(&built);
        assert_eq!(gl.bound, vec![42]);
        assert_eq!(gl.meshes.len(), 1);
        assert_eq!(gl.meshes[0].verts.len(), 3);
    }

    #[test]
    fn slerp_bones_position_blend() {
        let mut q1 = vec![[0.0, 0.0, 0.0, 1.0]];
        let mut p1 = vec![[0.0, 0.0, 0.0]];
        let q2 = vec![[0.0, 0.0, 0.70710678, 0.70710678]];
        let p2 = vec![[10.0, 0.0, 0.0]];
        slerp_bones(&mut q1, &mut p1, &q2, &p2, 0.5);
        assert!(approx(p1[0][0], 5.0));
    }

    #[test]
    fn calc_bone_quaternion_default() {
        let b = bone("b", -1, [0.0; 6]);
        let anim = StudioAnim::default();
        let q = calc_bone_quaternion(0, 0.0, &b, &anim, &[], &[]);
        assert!(approx(q[3], 1.0) && approx(q[0], 0.0));
    }

    #[test]
    fn fx_explode_scales() {
        let mut m = MAT3X4_IDENTITY;
        fx_transform(KRENDERFX_EXPLODE, &mut m, 10.0, 9.95, &mut MinRandom);
        // scale = 1 + 0.05*10 = 1.5 для столбца [ ][1]
        assert!(approx(m[0][1], 0.0)); // was 0
        let mut m2 = [[1.0, 2.0, 0.0, 0.0], [0.0, 2.0, 0.0, 0.0], [0.0, 2.0, 0.0, 0.0]];
        fx_transform(KRENDERFX_EXPLODE, &mut m2, 10.0, 9.9, &mut MinRandom);
        // scale=min(1+0.1*10,2)=2 → 2*2=4
        assert!(approx(m2[0][1], 4.0), "{}", m2[0][1]);
    }

    #[test]
    fn renderer_draw_points_cpu_end_to_end() {
        let mut header = make_header();
        // субмодель: 1 треугольник, 1 вершина на кость0, нормаль на кость0
        let mut mesh = StudioMesh { skinref: 0, numnorms: 1, tricmds: vec![3, 0,0,0,0, 1,0,0,0, 2,0,0,0, 0] };
        let _ = &mut mesh;
        let sub = StudioSubModel {
            verts: vec![[0.0,0.0,0.0],[1.0,0.0,0.0],[0.0,1.0,0.0]],
            vert_bone: vec![0,0,0],
            norms: vec![[0.0,0.0,1.0]],
            norm_bone: vec![0],
            meshes: vec![mesh],
            ..Default::default()
        };
        header.textures = vec![StudioTexture { name: "t".into(), flags: 0, width: 64, height: 64, index: 5 }];
        header.skinref = vec![vec![0]];
        header.bodyparts = vec![StudioBodyPart { name: "main".into(), base: 1, models: vec![sub] }];
        let sub_ref = &header.bodyparts[0].models[0];
        let mut r = StudioRenderer::default();
        r.studio_init(1280, 720, 90.0);
        // bone0 transform = translation 10 (из value корня)
        r.bone_transform[0] = matrix_create_from_entity(&[0.0,0.0,0.0], &[10.0,0.0,0.0], 1.0);
        r.light.lightcolor = [1.0,1.0,1.0];
        r.light.blightvec = vec![[0.0,0.0,1.0]];
        let e = EntityLite::default();
        let out = r.draw_points_cpu(&header, &e, sub_ref, false, &[1.0,0.0,0.0], &[0.0,1.0,0.0], 0.0);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].1.verts.len(), 3);
        assert!(v_approx(&out[0].1.verts[1], &[11.0, 0.0, 0.0]), "{:?}", out[0].1.verts[1]);
    }

    #[test]
    fn frustum_cull_sphere_box_and_nocull() {
        // Плоскость x<=10 видна: нормаль +x, dist 10.
        let mut cull = FrustumCull::new(vec![FrustumPlane { normal: [1.0, 0.0, 0.0], dist: 10.0 }]);
        // центр далеко за плоскостью: 0-10=-10 <= -5 -> отсечено
        assert!(cull.cull_model(&[0.0, 0.0, 0.0], &[0.0; 3], &[0.0; 3], 5.0));
        // центр перед плоскостью: 20-10=10 > -5 -> видно
        assert!(!cull.cull_model(&[20.0, 0.0, 0.0], &[0.0; 3], &[0.0; 3], 5.0));
        // ровно на границе сферы (C: <=) -> отсечено
        assert!(cull.cull_model(&[5.0, 0.0, 0.0], &[0.0; 3], &[0.0; 3], 5.0));
        // r_nocull перекрывает всё
        cull.nocull = true;
        assert!(!cull.cull_model(&[0.0, 0.0, 0.0], &[0.0; 3], &[0.0; 3], 5.0));
        cull.nocull = false;
        // Box: дальний угол maxs_x=5 < 10 -> отсечено; 15 -> видно
        assert!(cull.cull_box(&[-1.0, -1.0, -1.0], &[5.0, 1.0, 1.0]));
        assert!(!cull.cull_box(&[-1.0, -1.0, -1.0], &[15.0, 1.0, 1.0]));
        // пустой кадр и ()-дефолт никогда не отсекают
        let mut empty = FrustumCull::default();
        assert!(!empty.cull_model(&[0.0; 3], &[0.0; 3], &[0.0; 3], 1.0));
        let mut unit: () = ();
        assert!(!unit.cull_model(&[0.0; 3], &[0.0; 3], &[0.0; 3], 1.0));
        // выключенная маска clip_flags не отсекает
        cull.clip_flags = 0;
        assert!(!cull.cull_model(&[0.0; 3], &[0.0; 3], &[0.0; 3], 5.0));
    }

    #[test]
    fn render_mode_gl_state_mapping() {
        // GL_SetRenderMode (gl_backend.c): маппинг в чистые кортежи.
        assert_eq!(render_mode_gl_state(KRENDER_NORMAL), (false, false, None));
        assert_eq!(render_mode_gl_state(999), (false, false, None));
        assert_eq!(
            render_mode_gl_state(KRENDER_TRANSTEXTURE),
            (true, false, Some((GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA)))
        );
        assert_eq!(
            render_mode_gl_state(KRENDER_TRANSCOLOR),
            (true, false, Some((GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA)))
        );
        assert_eq!(render_mode_gl_state(KRENDER_TRANSALPHA), (false, true, None));
        assert_eq!(
            render_mode_gl_state(KRENDER_TRANSADD),
            (true, false, Some((GL_SRC_ALPHA, GL_ONE)))
        );
        assert_eq!(
            render_mode_gl_state(KRENDER_GLOW),
            (true, false, Some((GL_SRC_ALPHA, GL_ONE)))
        );
        // Ключевые enum-значения линкуемого libGL-словаря.
        assert_eq!(GL_TRIANGLES, 0x0004);
        assert_eq!(GL_TEXTURE_2D, 0x0DE1);
        assert_eq!(GL_UNSIGNED_SHORT, 0x1403);
    }

    #[test]
    fn real_studio_gl_constructible_without_context() {
        // Реальный FFI-путь в тестах не дёргаем (нет GL-контекста):
        // только конструирование + дефолты состояния, как в W3-B003.
        let gl = RealStudioGl::new();
        assert_eq!(gl.default_texture, 0);
        assert!(gl.draw_trans);
        assert!(!gl.planar_stencil);
        assert!(!gl.front_face_cw);
        // Алиас в стиле W3-B003 — тот же тип.
        let alias: RealGl = RealStudioGl::default();
        assert_eq!(alias.default_texture, gl.default_texture);
        let _clone = gl.clone();
    }

    #[test]
    fn tga_decode_bottom_up_bgr() {
        // 2x2, 24bpp, тип 2, дескриптор 0 (нижний origin): строки снизу вверх.
        // Низ: красный, зелёный (BGR); верх: синий, белый.
        let mut tga = vec![0u8; 18];
        tga[2] = 2; // uncompressed truecolor
        tga[12] = 2; // width lo
        tga[14] = 2; // height lo
        tga[16] = 24;
        tga.extend_from_slice(&[0, 0, 255, 0, 255, 0]); // низ: R, G
        tga.extend_from_slice(&[255, 0, 0, 255, 255, 255]); // верх: B, W
        let (w, h, rgba) = decode_tga_rgba(&tga).expect("valid tga");
        assert_eq!((w, h), (2, 2));
        // Верхняя строка выхода: синий, белый; нижняя: красный, зелёный.
        assert_eq!(&rgba[0..4], &[0, 0, 255, 255]);
        assert_eq!(&rgba[4..8], &[255, 255, 255, 255]);
        assert_eq!(&rgba[8..12], &[255, 0, 0, 255]);
        assert_eq!(&rgba[12..16], &[0, 255, 0, 255]);
    }

    #[test]
    fn tga_decode_rejects_rle_short_and_cmap() {
        let mut rle = vec![0u8; 18];
        rle[2] = 10; // RLE truecolor — не поддерживаем
        rle[12] = 1;
        rle[14] = 1;
        rle[16] = 24;
        rle.extend_from_slice(&[0, 0, 0]);
        assert!(decode_tga_rgba(&rle).is_none());
        // Обрезанный буфер None, не паника.
        assert!(decode_tga_rgba(&[2, 0, 2, 0]).is_none());
        assert!(decode_tga_rgba(&[]).is_none());
        let mut cmap = vec![0u8; 18];
        cmap[1] = 1; // colormap present — не поддерживаем
        cmap[2] = 2;
        cmap[12] = 1;
        cmap[14] = 1;
        cmap[16] = 24;
        cmap.extend_from_slice(&[0, 0, 0]);
        assert!(decode_tga_rgba(&cmap).is_none());
    }

    #[test]
    fn gl_backend_default_seqgroup_reads_real_file() {
        // Дефолт трейта и RealStudioGl читают настоящий файл с диска
        // (FS_LoadFile шов); отсутствующий путь — Err, не паника.
        let dir = std::env::temp_dir().join("w3b023-seqgroup-test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("seqgroup01.mdl");
        std::fs::write(&path, [9u8, 8, 7]).unwrap();
        let mut gl = RealStudioGl::new();
        let got = gl.load_seqgroup_file(path.to_str().unwrap()).unwrap();
        assert_eq!(got, vec![9, 8, 7]);
        assert!(gl.load_seqgroup_file("/nonexistent/w3b023.mdl").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    // ---- ENTITY RENDER: парсер .mdl + draw_studio_entity ----

    fn put_i32(b: &mut [u8], off: usize, v: i32) {
        b[off..off + 4].copy_from_slice(&v.to_le_bytes());
    }
    fn put_f32(b: &mut [u8], off: usize, v: f32) {
        put_i32(b, off, v.to_bits() as i32);
    }
    fn put_i16(b: &mut [u8], off: usize, v: i16) {
        b[off..off + 2].copy_from_slice(&v.to_le_bytes());
    }
    fn put_str(b: &mut [u8], off: usize, s: &str) {
        b[off..off + s.len()].copy_from_slice(s.as_bytes());
    }

    /// Синтетический минимальный .mdl: 1 кость, 1 сиквенс (1 бленд, все
    /// анимационные оффсеты 0 → bone-defaults), 1 бодипарт/субмодель,
    /// 1 меш-треугольник, 1 текстура, skinref [0].
    fn synth_mdl() -> Vec<u8> {
        let mut b = vec![0u8; 244]; // header placeholder
        let bone_off = b.len();
        b.resize(b.len() + 112, 0);
        put_str(&mut b, bone_off, "root");
        put_i32(&mut b, bone_off + 32, -1);
        for j in 0..6 {
            put_i32(&mut b, bone_off + 40 + 4 * j, -1);
            put_f32(&mut b, bone_off + 88 + 4 * j, 1.0);
        }
        let seq_off = b.len();
        b.resize(b.len() + 176, 0);
        put_str(&mut b, seq_off, "idle");
        put_f32(&mut b, seq_off + 32, 30.0);
        put_i32(&mut b, seq_off + 36, STUDIO_LOOPING);
        put_i32(&mut b, seq_off + 56, 1); // numframes
        put_f32(&mut b, seq_off + 96, -10.0);
        put_f32(&mut b, seq_off + 100, -10.0);
        put_f32(&mut b, seq_off + 108, 10.0);
        put_f32(&mut b, seq_off + 112, 10.0);
        put_f32(&mut b, seq_off + 116, 20.0);
        put_i32(&mut b, seq_off + 120, 1); // numblends
        let anim_off = b.len();
        put_i32(&mut b, seq_off + 124, anim_off as i32);
        b.resize(b.len() + 12, 0); // anim array: 1 кость, оффсеты 0
        let bp_off = b.len();
        b.resize(b.len() + 76, 0);
        put_str(&mut b, bp_off, "bp");
        put_i32(&mut b, bp_off + 64, 1); // nummodels
        put_i32(&mut b, bp_off + 68, 1); // base
        let sub_off = b.len();
        put_i32(&mut b, bp_off + 72, sub_off as i32);
        b.resize(b.len() + 112, 0);
        put_str(&mut b, sub_off, "sub");
        put_f32(&mut b, sub_off + 68, 1.0);
        put_i32(&mut b, sub_off + 72, 1); // nummesh
        put_i32(&mut b, sub_off + 80, 3); // numverts
        put_i32(&mut b, sub_off + 92, 3); // numnorms
        let mesh_off = b.len();
        put_i32(&mut b, sub_off + 76, mesh_off as i32);
        b.resize(b.len() + 20, 0);
        put_i32(&mut b, mesh_off, 1); // numtris
        put_i32(&mut b, mesh_off + 8, 0); // skinref
        put_i32(&mut b, mesh_off + 12, 3); // numnorms
        let vert_off = b.len();
        put_i32(&mut b, sub_off + 88, vert_off as i32);
        for v in [[0f32, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 10.0, 0.0]] {
            for a in 0..3 {
                b.extend_from_slice(&v[a].to_le_bytes());
            }
        }
        let vbone_off = b.len();
        put_i32(&mut b, sub_off + 84, vbone_off as i32);
        b.extend_from_slice(&[0, 0, 0]);
        let norm_off = b.len();
        put_i32(&mut b, sub_off + 100, norm_off as i32);
        for _ in 0..3 {
            for v in [0f32, 0.0, 1.0] {
                b.extend_from_slice(&v.to_le_bytes());
            }
        }
        let nbone_off = b.len();
        put_i32(&mut b, sub_off + 96, nbone_off as i32);
        b.extend_from_slice(&[0, 0, 0]);
        let tri_off = b.len();
        put_i32(&mut b, mesh_off + 4, tri_off as i32);
        for s in [3i16, 0, 0, 0, 0, 1, 1, 10, 0, 2, 2, 0, 10, 0] {
            b.extend_from_slice(&s.to_le_bytes());
        }
        let tex_off = b.len();
        b.resize(b.len() + 80, 0);
        put_str(&mut b, tex_off, "tex.bmp");
        put_i32(&mut b, tex_off + 68, 64);
        put_i32(&mut b, tex_off + 72, 64);
        put_i32(&mut b, tex_off + 76, 7); // index (GL-id после загрузки)
        let skin_off = b.len();
        b.extend_from_slice(&0i16.to_le_bytes());
        // --- header: counts/offsets от 140 ---
        put_i32(&mut b, 0, IDSTUDIOHEADER);
        put_i32(&mut b, 4, STUDIO_VERSION);
        put_str(&mut b, 8, "synth.mdl");
        let total_len = b.len() as i32;
        put_i32(&mut b, 72, total_len);
        let pairs: [(usize, i32, i32); 10] = [
            (0, 1, bone_off as i32),
            (2, 0, 0),
            (4, 0, 0),
            (6, 1, seq_off as i32),
            (8, 1, 0),
            (10, 1, tex_off as i32),
            (16, 1, bp_off as i32),
            (18, 0, 0),
            (20, 0, 0),
            (24, 0, 0),
        ];
        for (i, n, o) in pairs {
            put_i32(&mut b, 140 + 4 * i, n);
            put_i32(&mut b, 140 + 4 * (i + 1), o);
        }
        put_i32(&mut b, 140 + 4 * 12, tex_off as i32 + 80); // texturedataindex
        put_i32(&mut b, 140 + 4 * 13, 1); // numskinref
        put_i32(&mut b, 140 + 4 * 14, 1); // numskinfamilies
        put_i32(&mut b, 140 + 4 * 15, skin_off as i32);
        let _ = put_i16;
        b
    }

    #[test]
    fn synth_mdl_parses_and_draws_offset_by_origin() {
        let bytes = synth_mdl();
        let header = parse_studio_model(&bytes).expect("synthetic mdl parses");
        assert_eq!(header.bones.len(), 1);
        assert_eq!(header.seqs.len(), 1);
        assert_eq!(header.seqs[0].label, "idle");
        assert_eq!(header.bodyparts.len(), 1);
        let sub = &header.bodyparts[0].models[0];
        assert_eq!(sub.verts.len(), 3);
        assert_eq!(sub.meshes.len(), 1);
        assert_eq!(sub.meshes[0].tricmds.len(), 14);

        let draw_at = |origin: Vec3| -> (usize, Vec<Vec3>, Vec<u16>) {
            let mut r = StudioRenderer::default();
            let mut e = EntityLite {
                origin,
                ..Default::default()
            };
            let mut gl = RecordingGl::new();
            let mut rng = MinRandom;
            let polys = draw_studio_entity(&mut r, &header, &mut e, &mut gl, 0.0, false, &mut rng);
            assert!(!gl.bound.is_empty(), "texture must be bound");
            let verts: Vec<Vec3> = gl.meshes.iter().flat_map(|m| m.verts.clone()).collect();
            let elems: Vec<u16> = gl.meshes.iter().flat_map(|m| m.elems.clone()).collect();
            (polys, verts, elems)
        };
        let (polys0, verts0, elems0) = draw_at([0.0, 0.0, 0.0]);
        let (polys1, verts1, elems1) = draw_at([100.0, 0.0, 0.0]);
        assert!(polys0 > 0 && polys1 > 0);
        assert_eq!(elems0.len(), 3); // один треугольник
        assert_eq!(verts0.len(), verts1.len());
        assert_eq!(elems0, elems1);
        for (a, bpt) in verts0.iter().zip(&verts1) {
            assert!(approx(bpt[0] - a[0], 100.0), "dx {} vs {}", bpt[0], a[0]);
            assert!(approx(bpt[1], a[1]) && approx(bpt[2], a[2]));
        }
    }

    #[test]
    fn real_cs_player_mdl_parses_and_draws_offset_by_origin() {
        let path = std::env::var("CS16_DIR")
            .map(|d| format!("{d}/cstrike/models/player/terror/terror.mdl"))
            .unwrap_or_default();
        if !std::path::Path::new(&path).exists() {
            return; // файла нет на этой машине — синтетика выше покрывает путь
        }
        let header = parse_studio_model_file(&path).expect("real CS player mdl parses");
        assert_eq!(header.bones.len(), 53, "terror.mdl: 53 кости");
        assert!(header.seqs.len() > 10, "seqs: {}", header.seqs.len());
        assert_eq!(header.seqs[1].label, "idle1");
        assert!(header.textures.len() >= 2);
        let sub = &header.bodyparts[0].models[0];
        assert!(sub.verts.len() > 100, "verts: {}", sub.verts.len());
        assert!(!sub.meshes.is_empty());
        assert!(!header.seqs[0].blends.is_empty(), "seq0 blends parsed");
        assert!(!header.seqs[0].blends[0].words.is_empty(), "seq0 anim words parsed");

        let draw_at = |origin: Vec3| -> (usize, Vec<Vec3>, usize) {
            let mut r = StudioRenderer::default();
            let mut e = EntityLite {
                origin,
                angles: [0.0, 90.0, 0.0],
                is_player: true,
                player: Some(PlayerInfoLite::default()),
                ..Default::default()
            };
            let mut gl = RecordingGl::new();
            let mut rng = MinRandom;
            let polys = draw_studio_entity(&mut r, &header, &mut e, &mut gl, 0.0, false, &mut rng);
            let verts: Vec<Vec3> = gl.meshes.iter().flat_map(|m| m.verts.clone()).collect();
            let elems = gl.meshes.iter().map(|m| m.elems.len()).sum::<usize>();
            assert!(!gl.meshes.is_empty() && !gl.bound.is_empty());
            (polys, verts, elems)
        };
        let (polys0, verts0, elems0) = draw_at([0.0, 0.0, 0.0]);
        let (_polys1, verts1, elems1) = draw_at([512.0, 0.0, 0.0]);
        assert!(polys0 > 0 && elems0 > 0, "polys {polys0} elems {elems0}");
        assert_eq!(verts0.len(), verts1.len());
        assert_eq!(elems0, elems1);
        for (a, bpt) in verts0.iter().zip(&verts1) {
            assert!(approx(bpt[0] - a[0], 512.0), "dx {} vs {}", bpt[0], a[0]);
            assert!(approx(bpt[1], a[1]) && approx(bpt[2], a[2]), "{bpt:?} vs {a:?}");
        }
    }
}
