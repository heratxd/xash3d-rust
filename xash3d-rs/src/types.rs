//! Fundamental type aliases.
//!
//! Ported from `xash3d/common/xash3d_types.h` (plus the scalar typedefs at
//! the tail of `xash3d/common/const.h`). C names are noted in comments.
//!
//! Note on `qboolean`: in C it is `enum { false, true }` (C) / `int` (C++).
//! In this pure-Rust port it is `bool`; any future FFI boundary must map
//! explicitly instead of assuming C layout equality.
//!
//! Note on `vec3_t`: in C it is `vec_t[3]`. In this port the frozen
//! representation is [`crate::mathlib::Vec3`] (see `mathlib.rs`), so this
//! alias points there instead of duplicating an `[f32; 3]` type.
//! `vec2_t`/`vec4_t`/`quat_t` remain plain arrays for now.

/// C: `typedef unsigned char byte;`
pub type byte = u8;
/// C: `typedef int sound_t;`
pub type sound_t = i32;
/// C: `typedef float vec_t;`
pub type vec_t = f32;
/// C: `typedef vec_t vec2_t[2];`
pub type vec2_t = [vec_t; 2];
/// C: `typedef vec_t vec3_t[3];` — frozen Rust port: `mathlib::Vec3`.
pub type vec3_t = crate::mathlib::Vec3;
/// C: `typedef vec_t vec4_t[4];`
pub type vec4_t = [vec_t; 4];
/// C: `typedef vec_t quat_t[4];`
pub type quat_t = [vec_t; 4];
/// C: `typedef byte rgba_t[4];`
pub type rgba_t = [byte; 4];
/// C: `typedef byte rgb_t[3];`
pub type rgb_t = [byte; 3];
/// C: `typedef vec_t matrix3x4[3][4];`
pub type matrix3x4 = [[vec_t; 4]; 3];
/// C: `typedef vec_t matrix4x4[4][4];`
pub type matrix4x4 = [[vec_t; 4]; 4];
/// C: `typedef enum { false, true } qboolean;` (C) / `typedef int qboolean;` (C++)
pub type qboolean = bool;
/// C: `typedef unsigned long long integer64;`
pub type integer64 = u64;
/// C: `typedef integer64 longtime_t;`
pub type longtime_t = integer64;

/// C (`common/const.h`): `typedef int func_t;`
pub type func_t = i32;
/// C (`common/const.h`): `typedef int string_t;`
pub type string_t = i32;
/// C (`common/const.h`): `typedef unsigned short word;`
pub type word = u16;

/// C (`common/const.h`): `typedef struct { byte r, g, b; } color24;`
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct color24 {
    pub r: byte,
    pub g: byte,
    pub b: byte,
}

/// C (`common/const.h`): `typedef struct { unsigned r, g, b, a; } colorVec;`
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct colorVec {
    pub r: u32,
    pub g: u32,
    pub b: u32,
    pub a: u32,
}
