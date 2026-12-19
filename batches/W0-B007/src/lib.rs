//! Port of `xash3d/common/xash3d_types.h` — basic typedefs.
//!
//! Leaf header: depends on nothing, ported 100%.
//! Original C names are kept verbatim (already snake_case) in doc comments;
//! `#![allow(non_camel_case_types)]` silences the CamelCase lint for these
//! C-mirror aliases.
//!
//! Platform conditionals in the header, resolved here:
//! - `qboolean`: C builds use `enum { false, true }`, C++ builds use `int`.
//!   Ported as Rust `bool` (only 0/1 values exist in the C enum);
//!   `false as i32 == 0`, `true as i32 == 1` preserves the C values.
//! - `integer64`: MSVC6 (`__int64`, signed) / SDL (`Uint64`, unsigned) /
//!   fallback (`unsigned long long`, unsigned). Ported as `u64`, matching
//!   the SDL and fallback (non-MSVC6) branches.

#![allow(non_camel_case_types)]

/// DEDUP wave1: identical-to-canon aliases now re-exported from `xtypes`
/// (`byte`, `vec_t`, `vec2_t`, `vec4_t`, `quat_t`, `rgba_t`, `rgb_t`,
/// `integer64` — same underlying types as the former local definitions).
pub use xtypes::{byte, integer64, quat_t, rgba_t, rgb_t, vec2_t, vec4_t, vec_t};

/// Original C: `typedef int sound_t;`
/// KEPT local (DEDUP wave1): canon `xtypes::sound_t = u8` differs
/// semantically (C `int`, signed, 4 bytes) — not replaced.
pub type sound_t = i32;

/// Original C: `typedef vec_t vec3_t[3];`
/// KEPT local (DEDUP wave1): canon `vec3_t` is struct `Vec3 {x,y,z}`,
/// this header's is the C array `[vec_t; 3]` — different type shape.
pub type vec3_t = [vec_t; 3];

/// Original C: `typedef vec_t matrix3x4[3][4];`
/// KEPT local (DEDUP wave1): canon `matrix3x4` is flat `[f32; 12]`,
/// this one is nested `[[vec_t; 4]; 3]` — different indexing semantics.
pub type matrix3x4 = [[vec_t; 4]; 3];

/// Original C: `typedef vec_t matrix4x4[4][4];`
/// KEPT local (DEDUP wave1): canon `matrix4x4` is flat `[f32; 16]`,
/// this one is nested `[[vec_t; 4]; 4]` — different indexing semantics.
pub type matrix4x4 = [[vec_t; 4]; 4];

/// Original C: `typedef enum { false, true } qboolean;` (C) /
/// `typedef int qboolean;` (C++). Ported as `bool`.
/// KEPT local (DEDUP wave1): canon `qboolean` is a 4-byte `#[repr(C)]`
/// enum; this port is `bool` (1 byte) — different size/semantics.
pub type qboolean = bool;

/// Original C enum variant: `false` (value 0).
pub const FALSE: qboolean = false;

/// Original C enum variant: `true` (value 1).
pub const TRUE: qboolean = true;

/// Original C: `typedef integer64 longtime_t;`
/// KEPT local (DEDUP wave1): canon `longtime_t = i64` (signed) differs
/// from this header's `integer64` (unsigned `u64`) — not replaced.
pub type longtime_t = integer64;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_match_c_layout() {
        assert_eq!(size_of::<byte>(), 1);
        assert_eq!(size_of::<sound_t>(), 4);
        assert_eq!(size_of::<vec_t>(), 4);
        assert_eq!(size_of::<vec2_t>(), 8);
        assert_eq!(size_of::<vec3_t>(), 12);
        assert_eq!(size_of::<vec4_t>(), 16);
        assert_eq!(size_of::<quat_t>(), 16);
        assert_eq!(size_of::<rgba_t>(), 4);
        assert_eq!(size_of::<rgb_t>(), 3);
        assert_eq!(size_of::<matrix3x4>(), 3 * 4 * 4);
        assert_eq!(size_of::<matrix4x4>(), 4 * 4 * 4);
        assert_eq!(size_of::<integer64>(), 8);
        assert_eq!(size_of::<longtime_t>(), 8);
        assert_eq!(size_of::<qboolean>(), 1);
    }

    #[test]
    fn vec_and_quat_values() {
        let v: vec3_t = [1.0, 2.0, 3.0];
        assert_eq!(v, [1.0f32, 2.0, 3.0]);
        let q: quat_t = [0.0, 0.0, 0.0, 1.0];
        assert_eq!(q[3], 1.0);
        let v2: vec2_t = [0.5, -0.5];
        assert_eq!(v2[0] + v2[1], 0.0);
        let v4: vec4_t = [4.0; 4];
        assert_eq!(v4.iter().sum::<f32>(), 16.0);
    }

    #[test]
    fn colorpacks() {
        let c: rgba_t = [255, 128, 0, 255];
        assert_eq!(c, [255u8, 128, 0, 255]);
        let rgb: rgb_t = [10, 20, 30];
        assert_eq!(rgb.len(), 3);
        assert_eq!(rgb[2], 30);
    }

    #[test]
    fn matrices_indexing() {
        let mut m3: matrix3x4 = [[0.0; 4]; 3];
        m3[2][3] = 1.0;
        assert_eq!(m3[2][3], 1.0);
        let m4: matrix4x4 = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
        assert_eq!(m4[0][0] + m4[3][3], 2.0);
    }

    #[test]
    fn qboolean_values_match_c_enum() {
        assert!(!FALSE);
        assert!(TRUE);
        assert_eq!(FALSE as i32, 0);
        assert_eq!(TRUE as i32, 1);
        let q: qboolean = true;
        assert!(q);
    }

    #[test]
    fn integer64_and_longtime() {
        let a: integer64 = u64::MAX;
        let b: longtime_t = a;
        assert_eq!(b, u64::MAX);
        assert_eq!(size_of::<longtime_t>(), size_of::<integer64>());
    }

    #[test]
    fn sound_t_signed() {
        let s: sound_t = -1;
        assert_eq!(s, -1i32);
        let b: byte = 255;
        assert_eq!(b, 255u8);
    }
}
