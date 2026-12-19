//! Core vec3 math.
//!
//! Ported from `xash3d/common/mathlib.h`, `xash3d/engine/common/mathlib.h`
//! and the vec3 functions in `xash3d/engine/common/mathlib.c`
//! (macros `VectorAdd`, `VectorSubtract`, `VectorScale`, `VectorMA`,
//! `DotProduct`, `VectorLength`, `VectorNormalize` and the function
//! `CrossProduct` / `VectorNormalizeLength2`).
//!
//! Frozen API: other porting subagents must not change these names or
//! signatures. All math is `f32`, matching C `vec_t`.
//!
//! C note on normalize: the `VectorNormalize` macro computes
//! `ilength = 1.0f / length` only when `length != 0`, otherwise it scales
//! by `0.0f`. For the zero vector both give the zero vector, which is the
//! semantics preserved here.

use std::ops::{Index, IndexMut};

/// C: `typedef vec_t vec3_t[3];` — frozen Rust representation.
///
/// `#[repr(C)]` so `Vec3` can be embedded in the `#[repr(C)]` structs of
/// `pm_shared` with a predictable field order/layout.
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

/// C: `vec3_t`
pub type vec3_t = Vec3;

impl Vec3 {
    /// Construct from components.
    pub const fn new(x: f32, y: f32, z: f32) -> Vec3 {
        Vec3 { x, y, z }
    }
}

impl From<[f32; 3]> for Vec3 {
    fn from(v: [f32; 3]) -> Vec3 {
        Vec3 {
            x: v[0],
            y: v[1],
            z: v[2],
        }
    }
}

impl From<Vec3> for [f32; 3] {
    fn from(v: Vec3) -> [f32; 3] {
        [v.x, v.y, v.z]
    }
}

impl Index<usize> for Vec3 {
    type Output = f32;

    fn index(&self, index: usize) -> &f32 {
        match index {
            0 => &self.x,
            1 => &self.y,
            2 => &self.z,
            _ => panic!("Vec3 index out of range: {index}"),
        }
    }
}

impl IndexMut<usize> for Vec3 {
    fn index_mut(&mut self, index: usize) -> &mut f32 {
        match index {
            0 => &mut self.x,
            1 => &mut self.y,
            2 => &mut self.z,
            _ => panic!("Vec3 index out of range: {index}"),
        }
    }
}

/// C: `vec3_origin` (`vec3_t vec3_origin = { 0, 0, 0 };`)
pub const VEC3_ORIGIN: Vec3 = Vec3 {
    x: 0.0,
    y: 0.0,
    z: 0.0,
};

/// C: `VectorAdd` macro.
pub fn vector_add(a: Vec3, b: Vec3) -> Vec3 {
    Vec3 {
        x: a.x + b.x,
        y: a.y + b.y,
        z: a.z + b.z,
    }
}

/// C: `VectorSubtract` macro.
pub fn vector_subtract(a: Vec3, b: Vec3) -> Vec3 {
    Vec3 {
        x: a.x - b.x,
        y: a.y - b.y,
        z: a.z - b.z,
    }
}

/// C: `VectorScale` macro.
pub fn vector_scale(v: Vec3, s: f32) -> Vec3 {
    Vec3 {
        x: v.x * s,
        y: v.y * s,
        z: v.z * s,
    }
}

/// C: `VectorLength` macro (`sqrt(DotProduct(a, a))`).
pub fn vector_length(v: Vec3) -> f32 {
    dot_product(v, v).sqrt()
}

/// C: `DotProduct` macro.
pub fn dot_product(a: Vec3, b: Vec3) -> f32 {
    a.x * b.x + a.y * b.y + a.z * b.z
}

/// C: `CrossProduct` macro.
pub fn cross_product(a: Vec3, b: Vec3) -> Vec3 {
    Vec3 {
        x: a.y * b.z - a.z * b.y,
        y: a.z * b.x - a.x * b.z,
        z: a.x * b.y - a.y * b.x,
    }
}

/// C: `VectorNormalize` macro (in-place in C; pure here).
/// Zero vector returns the zero vector (C scales by `0.0f` when length is 0).
pub fn vector_normalize(v: Vec3) -> Vec3 {
    let length = vector_length(v);
    if length == 0.0 {
        VEC3_ORIGIN
    } else {
        vector_scale(v, 1.0 / length)
    }
}

/// C: `VectorMA` macro: `c = a + scale * b`.
pub fn vector_ma(a: Vec3, scale: f32, b: Vec3) -> Vec3 {
    Vec3 {
        x: a.x + scale * b.x,
        y: a.y + scale * b.y,
        z: a.z + scale * b.z,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add() {
        let a = Vec3::new(1.0, 2.0, 3.0);
        let b = Vec3::new(4.0, 5.0, 6.0);
        assert_eq!(vector_add(a, b), Vec3::new(5.0, 7.0, 9.0));
    }

    #[test]
    fn subtract() {
        let a = Vec3::new(4.0, 5.0, 6.0);
        let b = Vec3::new(1.0, 2.0, 3.0);
        assert_eq!(vector_subtract(a, b), Vec3::new(3.0, 3.0, 3.0));
    }

    #[test]
    fn scale() {
        let v = Vec3::new(1.0, -2.0, 3.0);
        assert_eq!(vector_scale(v, 2.0), Vec3::new(2.0, -4.0, 6.0));
        assert_eq!(vector_scale(v, 0.0), VEC3_ORIGIN);
    }

    #[test]
    fn length_340() {
        assert_eq!(vector_length(Vec3::new(3.0, 4.0, 0.0)), 5.0);
        assert_eq!(vector_length(VEC3_ORIGIN), 0.0);
    }

    #[test]
    fn dot() {
        let a = Vec3::new(1.0, 2.0, 3.0);
        let b = Vec3::new(4.0, 5.0, 6.0);
        // 1*4 + 2*5 + 3*6 = 32
        assert_eq!(dot_product(a, b), 32.0);
    }

    #[test]
    fn cross() {
        let x = Vec3::new(1.0, 0.0, 0.0);
        let y = Vec3::new(0.0, 1.0, 0.0);
        assert_eq!(cross_product(x, y), Vec3::new(0.0, 0.0, 1.0));
        assert_eq!(cross_product(y, x), Vec3::new(0.0, 0.0, -1.0));
    }

    #[test]
    fn normalize_zero() {
        assert_eq!(vector_normalize(VEC3_ORIGIN), VEC3_ORIGIN);
    }

    #[test]
    fn normalize_axis() {
        let n = vector_normalize(Vec3::new(3.0, 4.0, 0.0));
        assert_eq!(n, Vec3::new(0.6, 0.8, 0.0));
    }

    #[test]
    fn ma() {
        // C VectorMA(a, scale, b, c): c = a + scale*b
        let a = Vec3::new(1.0, 1.0, 1.0);
        let b = Vec3::new(2.0, 0.0, -1.0);
        assert_eq!(vector_ma(a, 3.0, b), Vec3::new(7.0, 1.0, -2.0));
    }

    #[test]
    fn conversions_and_index() {
        let v = Vec3::from([1.0, 2.0, 3.0]);
        assert_eq!(v[0], 1.0);
        assert_eq!(v[1], 2.0);
        assert_eq!(v[2], 3.0);
        let arr: [f32; 3] = v.into();
        assert_eq!(arr, [1.0, 2.0, 3.0]);

        let mut w = VEC3_ORIGIN;
        w[1] = 5.0;
        assert_eq!(w.y, 5.0);
    }
}
