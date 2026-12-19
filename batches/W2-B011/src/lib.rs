//! Порт `xash3d/engine/studio.h` (370 строк) — GoldSrc studio-модели:
//! заголовки `.mdl`/seqgroup, кости, хитбоксы, последовательности, пивоты,
//! аттачменты, текстуры, субмодели, меши и триверты.
//!
//! Точный порт: все struct'ы `#[repr(C)]`, порядок/типы/размеры полей как в C
//! (размер/offset ключевых struct'ов проверяются в `tests/api.rs`).
//! Зависимые типы инлайнены минимально под теми же именами и помечены
//! `integrator: dedup`:
//! - `common/xash3d_types.h`: `byte`, `vec_t`, `vec3_t` (здесь локальный [`Vec3`]),
//!   `matrix3x4` как `[f32; 12]` (в этом заголовке не используется);
//! - `common/studio_event.h`: `mstudioevent_t` — подключается через
//!   `#include "studio_event.h"` в середине `studio.h`.
//!
//! `char` в C на x86 Linux знаковый — именные массивы портированы как `[i8; N]`
//! (размер тот же, что у `u8`).

#![allow(non_camel_case_types, non_snake_case)]

use std::ffi::c_void;

// ---- from xash3d_types.h (DEDUP wave1F: canonical xtypes) ----
// DEDUP wave1F: `byte = u8`, `vec_t = f32`, канонический `Vec3{x,y,z: f32}`
// `#[repr(C)]` (12 B, `const fn new`/`ZERO` есть у канона; лишних inherent-impl
// сверх канона не было) + `vec3_t = Vec3`, `matrix3x4 = [f32; 12]` (flat,
// тот же contiguous layout/48 B) — идентичны локальным; локальные
// определения/impl удалены → single `pub use xtypes::{...}`.
pub use xtypes::{byte, matrix3x4, vec3_t, vec_t, Vec3};

// Ручной `Default` для struct'ов с `[i8; 64]`: derived Default в std нет для
// массивов >32. Все поля этих типов — POD (числа/Vec3/указатель cache), поэтому
// нулевая битовая маска валидна и эквивалентна derived Default.
macro_rules! default_zeroed {
    ($($t:ty),+ $(,)?) => {
        $(impl Default for $t {
            fn default() -> Self {
                // SAFETY: поля — POD, нули валидны для i8/i32/f32/Vec3 и null-указателя.
                unsafe { std::mem::zeroed() }
            }
        })+
    };
}
default_zeroed!(
    studiohdr_t,
    studioseqhdr_t,
    mstudioseqgroup_t,
    mstudioevent_t,
    mstudiobodyparts_t,
    mstudiotexture_t,
    mstudiomodel_t
);

// ---- header ----

/// C: `#define STUDIO_VERSION 10`
pub const STUDIO_VERSION: i32 = 10;
/// C: `#define IDSTUDIOHEADER (('T'<<24)+('S'<<16)+('D'<<8)+'I')` — little-endian "IDST".
pub const IDSTUDIOHEADER: i32 = 0x5453_4449;
/// C: `#define IDSEQGRPHEADER (('Q'<<24)+('S'<<16)+('D'<<8)+'I')` — little-endian "IDSQ".
pub const IDSEQGRPHEADER: i32 = 0x5153_4449;

// ---- studio limits ----

/// C: `#define MAXSTUDIOTRIANGLES 32768` — max triangles per model
pub const MAXSTUDIOTRIANGLES: i32 = 32768;
/// C: `#define MAXSTUDIOVERTS 4096` — max vertices per submodel
pub const MAXSTUDIOVERTS: i32 = 4096;
/// C: `#define MAXSTUDIOSEQUENCES 256` — total animation sequences
pub const MAXSTUDIOSEQUENCES: i32 = 256;
/// C: `#define MAXSTUDIOSKINS 256` — total textures
pub const MAXSTUDIOSKINS: i32 = 256;
/// C: `#define MAXSTUDIOSRCBONES 512` — bones allowed at source movement
pub const MAXSTUDIOSRCBONES: i32 = 512;
/// C: `#define MAXSTUDIOBONES 128` — total bones actually used
pub const MAXSTUDIOBONES: i32 = 128;
/// C: `#define MAXSTUDIOMODELS 32` — sub-models per model
pub const MAXSTUDIOMODELS: i32 = 32;
/// C: `#define MAXSTUDIOBODYPARTS 32` — body parts per submodel
pub const MAXSTUDIOBODYPARTS: i32 = 32;
/// C: `#define MAXSTUDIOGROUPS 16` — sequence groups (e.g. barney01.mdl, barney02.mdl, e.t.c)
pub const MAXSTUDIOGROUPS: i32 = 16;
/// C: `#define MAXSTUDIOANIMATIONS 512` — max frames per sequence
pub const MAXSTUDIOANIMATIONS: i32 = 512;
/// C: `#define MAXSTUDIOMESHES 256` — max textures per model
pub const MAXSTUDIOMESHES: i32 = 256;
/// C: `#define MAXSTUDIOEVENTS 1024` — events per model
pub const MAXSTUDIOEVENTS: i32 = 1024;
/// C: `#define MAXSTUDIOPIVOTS 256` — pivot points
pub const MAXSTUDIOPIVOTS: i32 = 256;
/// C: `#define MAXSTUDIOBLENDS 16` — max anim blends
pub const MAXSTUDIOBLENDS: i32 = 16;
/// C: `#define MAXSTUDIOCONTROLLERS 8` — max controllers per model
pub const MAXSTUDIOCONTROLLERS: i32 = 8;
/// C: `#define MAXSTUDIOATTACHMENTS 4` — max attachments per model
pub const MAXSTUDIOATTACHMENTS: i32 = 4;

// ---- client-side model flags ----

/// C: `#define STUDIO_ROCKET 0x0001` — leave a trail
pub const STUDIO_ROCKET: i32 = 0x0001;
/// C: `#define STUDIO_GRENADE 0x0002` — leave a trail
pub const STUDIO_GRENADE: i32 = 0x0002;
/// C: `#define STUDIO_GIB 0x0004` — leave a trail
pub const STUDIO_GIB: i32 = 0x0004;
/// C: `#define STUDIO_ROTATE 0x0008` — rotate (bonus items)
pub const STUDIO_ROTATE: i32 = 0x0008;
/// C: `#define STUDIO_TRACER 0x0010` — green split trail
pub const STUDIO_TRACER: i32 = 0x0010;
/// C: `#define STUDIO_ZOMGIB 0x0020` — small blood trail
pub const STUDIO_ZOMGIB: i32 = 0x0020;
/// C: `#define STUDIO_TRACER2 0x0040` — orange split trail + rotate
pub const STUDIO_TRACER2: i32 = 0x0040;
/// C: `#define STUDIO_TRACER3 0x0080` — purple trail
pub const STUDIO_TRACER3: i32 = 0x0080;
/// C: `#define STUDIO_DYNAMIC_LIGHT 0x0100` — dynamically get lighting from floor or ceil (flying monsters)
pub const STUDIO_DYNAMIC_LIGHT: i32 = 0x0100;
/// C: `#define STUDIO_TRACE_HITBOX 0x0200` — always use hitbox trace instead of bbox
pub const STUDIO_TRACE_HITBOX: i32 = 0x0200;

// ---- lighting & rendermode options (поле texture.flags — unsigned int) ----

/// C: `#define STUDIO_NF_FLATSHADE 0x0001`
pub const STUDIO_NF_FLATSHADE: u32 = 0x0001;
/// C: `#define STUDIO_NF_CHROME 0x0002`
pub const STUDIO_NF_CHROME: u32 = 0x0002;
/// C: `#define STUDIO_NF_FULLBRIGHT 0x0004`
pub const STUDIO_NF_FULLBRIGHT: u32 = 0x0004;
/// C: `#define STUDIO_NF_COLORMAP 0x0008` — can changed by colormap command
pub const STUDIO_NF_COLORMAP: u32 = 0x0008;
/// C: `#define STUDIO_NF_ALPHA 0x0010` — rendering as transparent texture
pub const STUDIO_NF_ALPHA: u32 = 0x0010;
/// C: `#define STUDIO_NF_ADDITIVE 0x0020` — rendering with additive mode
pub const STUDIO_NF_ADDITIVE: u32 = 0x0020;
/// C: `#define STUDIO_NF_TRANSPARENT 0x0040` — use texture with alpha channel
pub const STUDIO_NF_TRANSPARENT: u32 = 0x0040;
/// C: `#define STUDIO_NF_NORMALMAP 0x0080` — indexed normalmap
pub const STUDIO_NF_NORMALMAP: u32 = 0x0080;
/// C: `#define STUDIO_NF_GLOSSMAP 0x0100` — heightmap that can be used for parallax or normalmap
pub const STUDIO_NF_GLOSSMAP: u32 = 0x0100;
/// C: `#define STUDIO_NF_GLOSSPOWER 0x0200` — glossmap
pub const STUDIO_NF_GLOSSPOWER: u32 = 0x0200;
/// C: `#define STUDIO_NF_UV_COORDS (1U<<31)` — using half-float coords instead of ST
pub const STUDIO_NF_UV_COORDS: u32 = 1u32 << 31;

// ---- motion flags ----

/// C: `#define STUDIO_X 0x0001`
pub const STUDIO_X: i32 = 0x0001;
/// C: `#define STUDIO_Y 0x0002`
pub const STUDIO_Y: i32 = 0x0002;
/// C: `#define STUDIO_Z 0x0004`
pub const STUDIO_Z: i32 = 0x0004;
/// C: `#define STUDIO_XR 0x0008`
pub const STUDIO_XR: i32 = 0x0008;
/// C: `#define STUDIO_YR 0x0010`
pub const STUDIO_YR: i32 = 0x0010;
/// C: `#define STUDIO_ZR 0x0020`
pub const STUDIO_ZR: i32 = 0x0020;
/// C: `#define STUDIO_LX 0x0040`
pub const STUDIO_LX: i32 = 0x0040;
/// C: `#define STUDIO_LY 0x0080`
pub const STUDIO_LY: i32 = 0x0080;
/// C: `#define STUDIO_LZ 0x0100`
pub const STUDIO_LZ: i32 = 0x0100;
/// C: `#define STUDIO_AX 0x0200`
pub const STUDIO_AX: i32 = 0x0200;
/// C: `#define STUDIO_AY 0x0400`
pub const STUDIO_AY: i32 = 0x0400;
/// C: `#define STUDIO_AZ 0x0800`
pub const STUDIO_AZ: i32 = 0x0800;
/// C: `#define STUDIO_AXR 0x1000`
pub const STUDIO_AXR: i32 = 0x1000;
/// C: `#define STUDIO_AYR 0x2000`
pub const STUDIO_AYR: i32 = 0x2000;
/// C: `#define STUDIO_AZR 0x4000`
pub const STUDIO_AZR: i32 = 0x4000;
/// C: `#define STUDIO_TYPES 0x7FFF`
pub const STUDIO_TYPES: i32 = 0x7FFF;
/// C: `#define STUDIO_RLOOP 0x8000` — controller that wraps shortest distance
pub const STUDIO_RLOOP: i32 = 0x8000;

// ---- bonecontroller types / sequence flags / bone flags ----

/// C: `#define STUDIO_MOUTH 4` — hardcoded
pub const STUDIO_MOUTH: i32 = 4;

/// C: `#define STUDIO_LOOPING 0x0001`
pub const STUDIO_LOOPING: i32 = 0x0001;
/// C: `#define STUDIO_STATIC 0x8000` — studiomodel is static
pub const STUDIO_STATIC: i32 = 0x8000;

/// C: `#define STUDIO_HAS_NORMALS 0x0001`
pub const STUDIO_HAS_NORMALS: i32 = 0x0001;
/// C: `#define STUDIO_HAS_VERTICES 0x0002`
pub const STUDIO_HAS_VERTICES: i32 = 0x0002;
/// C: `#define STUDIO_HAS_BBOX 0x0004`
pub const STUDIO_HAS_BBOX: i32 = 0x0004;
/// C: `#define STUDIO_HAS_CHROME 0x0008` — if any of the textures have chrome on them
pub const STUDIO_HAS_CHROME: i32 = 0x0008;

// ---- studiohdr_t ----

/// C: `typedef struct { ... } studiohdr_t;` — заголовок studio-модели.
/// 244 байта, align 4.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct studiohdr_t {
    pub ident: i32,
    pub version: i32,
    pub name: [i8; 64],
    pub length: i32,
    /// ideal eye position
    pub eyeposition: Vec3,
    /// ideal movement hull size
    pub min: Vec3,
    pub max: Vec3,
    /// clipping bounding box
    pub bbmin: Vec3,
    pub bbmax: Vec3,
    pub flags: i32,
    /// bones
    pub numbones: i32,
    pub boneindex: i32,
    /// bone controllers
    pub numbonecontrollers: i32,
    pub bonecontrollerindex: i32,
    /// complex bounding boxes
    pub numhitboxes: i32,
    pub hitboxindex: i32,
    /// animation sequences
    pub numseq: i32,
    pub seqindex: i32,
    /// demand loaded sequences
    pub numseqgroups: i32,
    pub seqgroupindex: i32,
    /// raw textures
    pub numtextures: i32,
    pub textureindex: i32,
    pub texturedataindex: i32,
    /// replaceable textures
    pub numskinref: i32,
    pub numskinfamilies: i32,
    pub skinindex: i32,
    pub numbodyparts: i32,
    pub bodypartindex: i32,
    /// queryable attachable points
    pub numattachments: i32,
    pub attachmentindex: i32,
    pub soundtable: i32,
    pub soundindex: i32,
    pub soundgroups: i32,
    pub soundgroupindex: i32,
    /// animation node to animation node transition graph
    pub numtransitions: i32,
    pub transitionindex: i32,
}

// ---- studioseqhdr_t ----

/// C: `typedef struct { ... } studioseqhdr_t;` — заголовок demand-loaded
/// sequence group data. 76 байт, align 4.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct studioseqhdr_t {
    pub id: i32,
    pub version: i32,
    pub name: [i8; 64],
    pub length: i32,
}

// ---- mstudiobone_t ----

/// C: `typedef struct { ... } mstudiobone_t;` — кости. 112 байт, align 4.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct mstudiobone_t {
    /// bone name for symbolic links
    pub name: [i8; 32],
    /// parent bone
    pub parent: i32,
    pub flags: i32,
    /// bone controller index, -1 == none
    pub bonecontroller: [i32; 6],
    /// default DoF values
    pub value: [f32; 6],
    /// scale for delta DoF values
    pub scale: [f32; 6],
}

// ---- mstudiobonecontroller_t ----

/// C: `typedef struct { ... } mstudiobonecontroller_t;` — bone controllers.
/// 24 байта, align 4.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct mstudiobonecontroller_t {
    /// -1 == 0
    pub bone: i32,
    /// X, Y, Z, XR, YR, ZR, M
    pub r#type: i32,
    pub start: f32,
    pub end: f32,
    /// byte index value at rest
    pub rest: i32,
    /// 0-3 user set controller, 4 mouth
    pub index: i32,
}

// ---- mstudiobbox_t ----

/// C: `typedef struct { ... } mstudiobbox_t;` — intersection boxes.
/// 32 байта, align 4.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct mstudiobbox_t {
    pub bone: i32,
    /// intersection group
    pub group: i32,
    /// bounding box
    pub bbmin: Vec3,
    pub bbmax: Vec3,
}

// ---- cache_user_t ----

/// C: `typedef struct cache_user_s { void *data; } cache_user_t;`
/// Размер = размер указателя (8 байт на x86_64, 4 на x86), align = align указателя.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct cache_user_t {
    /// extradata
    pub data: *mut c_void,
}

/// C tag: `struct cache_user_s`.
pub type cache_user_s = cache_user_t;

// ---- mstudioseqgroup_t ----

/// C: `typedef struct { ... } mstudioseqgroup_t;` — demand loaded sequence
/// groups. 104 байта на обеих платформах: на 64 бит поле `data` отсутствует
/// (указатель 8 байт), на 32 бит — `int data` после 4-байтного указателя.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct mstudioseqgroup_t {
    /// textual name
    pub label: [i8; 32],
    /// file name
    pub name: [i8; 64],
    /// cache index pointer
    pub cache: cache_user_t,
    // C `#if !defined XASH_64BIT`: it is not really used, but helps to keep pointer
    #[cfg(target_pointer_width = "32")]
    pub data: i32,
}

// ---- mstudioseqdesc_t ----

/// C: `typedef struct { ... } mstudioseqdesc_t;` — sequence descriptions.
/// 176 байт, align 4.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct mstudioseqdesc_t {
    /// sequence label
    pub label: [i8; 32],
    /// frames per second
    pub fps: f32,
    /// looping/non-looping flags
    pub flags: i32,
    pub activity: i32,
    pub actweight: i32,
    pub numevents: i32,
    pub eventindex: i32,
    /// number of frames per sequence
    pub numframes: i32,
    /// number of foot pivots
    pub numpivots: i32,
    pub pivotindex: i32,
    pub motiontype: i32,
    pub motionbone: i32,
    pub linearmovement: Vec3,
    pub automoveposindex: i32,
    pub automoveangleindex: i32,
    /// per sequence bounding box
    pub bbmin: Vec3,
    pub bbmax: Vec3,
    pub numblends: i32,
    /// mstudioanim_t pointer relative to start of sequence group data
    /// [blend][bone][X, Y, Z, XR, YR, ZR]
    pub animindex: i32,
    /// X, Y, Z, XR, YR, ZR
    pub blendtype: [i32; 2],
    /// starting value
    pub blendstart: [f32; 2],
    /// ending value
    pub blendend: [f32; 2],
    pub blendparent: i32,
    /// sequence group for demand loading
    pub seqgroup: i32,
    /// transition node at entry
    pub entrynode: i32,
    /// transition node at exit
    pub exitnode: i32,
    /// transition rules
    pub nodeflags: i32,
    /// auto advancing sequences
    pub nextseq: i32,
}

// ---- from studio_event.h (integrator: dedup; #include в studio.h) ----

/// C (`common/studio_event.h`, `#include "studio_event.h"` в `studio.h`):
/// `typedef struct mstudioevent_s { int frame; int event; int type; char options[64]; } mstudioevent_t;`
/// 76 байт, align 4. integrator: dedup с отдельным портом `studio_event.h`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct mstudioevent_t {
    pub frame: i32,
    pub event: i32,
    pub r#type: i32,
    pub options: [i8; 64],
}

// ---- mstudiopivot_t ----

/// C: `typedef struct { ... } mstudiopivot_t;` — pivots. 20 байт, align 4.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct mstudiopivot_t {
    /// pivot point
    pub org: Vec3,
    pub start: i32,
    pub end: i32,
}

// ---- mstudioattachment_t ----

/// C: `typedef struct { ... } mstudioattachment_t;` — attachment.
/// 88 байт, align 4.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct mstudioattachment_t {
    pub name: [i8; 32],
    pub r#type: i32,
    pub bone: i32,
    /// attachment point
    pub org: Vec3,
    pub vectors: [Vec3; 3],
}

// ---- mstudioanim_t ----

/// C: `typedef struct { unsigned short offset[6]; } mstudioanim_t;`
/// 12 байт, align 2.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct mstudioanim_t {
    pub offset: [u16; 6],
}

// ---- mstudioanimvalue_t ----

/// C анонимный вложенный struct в union ниже:
/// `struct { byte valid; byte total; } num;` — отдельного имени в C нет,
/// здесь назван по union + поле.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct mstudioanimvalue_num_t {
    pub valid: byte,
    pub total: byte,
}

/// C: `typedef union { struct { byte valid; byte total; } num; short value; } mstudioanimvalue_t;`
/// 2 байта, align 2. Чтение полей — `unsafe`, как в C union.
#[repr(C)]
#[derive(Clone, Copy)]
pub union mstudioanimvalue_t {
    pub num: mstudioanimvalue_num_t,
    pub value: i16,
}

impl Default for mstudioanimvalue_t {
    fn default() -> Self {
        mstudioanimvalue_t { value: 0 }
    }
}

// ---- mstudiobodyparts_t ----

/// C: `typedef struct { ... } mstudiobodyparts_t;` — body part index.
/// 76 байт, align 4.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct mstudiobodyparts_t {
    pub name: [i8; 64],
    pub nummodels: i32,
    pub base: i32,
    /// index into models array
    pub modelindex: i32,
}

// ---- mstudiotexture_t ----

/// C: `typedef struct mstudiotex_s { ... } mstudiotexture_t;` — skin info.
/// 80 байт, align 4.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct mstudiotexture_t {
    pub name: [i8; 64],
    pub flags: u32,
    pub width: i32,
    pub height: i32,
    pub index: i32,
}

/// C tag: `struct mstudiotex_s`.
pub type mstudiotex_s = mstudiotexture_t;

// ---- mstudiomodel_t ----

/// C: `typedef struct { ... } mstudiomodel_t;` — studio models.
/// 112 байт, align 4.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct mstudiomodel_t {
    pub name: [i8; 64],
    pub r#type: i32,
    pub boundingradius: f32,
    pub nummesh: i32,
    pub meshindex: i32,
    /// number of unique vertices
    pub numverts: i32,
    /// vertex bone info
    pub vertinfoindex: i32,
    /// vertex vec3_t
    pub vertindex: i32,
    /// number of unique surface normals
    pub numnorms: i32,
    /// normal bone info
    pub norminfoindex: i32,
    /// normal vec3_t
    pub normindex: i32,
    /// deformation groups
    pub numgroups: i32,
    pub groupindex: i32,
}

// ---- mstudiomesh_t ----

/// C: `typedef struct { ... } mstudiomesh_t;` — meshes. 20 байт, align 4.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct mstudiomesh_t {
    pub numtris: i32,
    pub triindex: i32,
    pub skinref: i32,
    /// per mesh normals
    pub numnorms: i32,
    /// normal vec3_t
    pub normindex: i32,
}

// ---- mstudiotrivert_t ----

/// C: `typedef struct { ... } mstudiotrivert_t;` — triangles.
/// 8 байт, align 2.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct mstudiotrivert_t {
    /// index into vertex array
    pub vertindex: i16,
    /// index into normal array
    pub normindex: i16,
    /// s,t position on skin
    pub s: i16,
    pub t: i16,
}
