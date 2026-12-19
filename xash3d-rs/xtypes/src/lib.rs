//! Canonical shared types for the Xash3D Rust port (dedup target).
//! Batch crates gradually replace local duplicate definitions with these.
//! Semantics mirror xash3d common headers (xash3d_types.h etc).

/// C: `typedef unsigned char byte;`
pub type byte = u8;
/// C: `typedef unsigned short word;`
pub type word = u16;
/// C: `typedef unsigned int uint;`
pub type uint = u32;
/// C: `typedef unsigned long ulong;` (LP64 host)
pub type ulong = u64;
/// C: `typedef float vec_t;`
pub type vec_t = f32;
/// C: `typedef long int32_t`-family aliases (miniutl/windef)
pub type int8_t = i8;
pub type uint8_t = u8;
pub type int16_t = i16;
pub type uint16_t = u16;
pub type int32_t = i32;
pub type uint32_t = u32;
pub type int64_t = i64;
pub type uint64_t = u64;

/// C: `typedef enum {false, true} qboolean;` — 4-byte repr(C) enum (layout-critical).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum qboolean {
    False = 0,
    True = 1,
}
impl Default for qboolean {
    fn default() -> Self { qboolean::False }
}
impl qboolean {
    pub fn new(v: bool) -> Self { if v { qboolean::True } else { qboolean::False } }
    pub fn is_true(self) -> bool { matches!(self, qboolean::True) }
    pub fn as_bool(self) -> bool { self.is_true() }
    pub fn from_i32(v: i32) -> Self { if v != 0 { qboolean::True } else { qboolean::False } }
    pub fn as_i32(self) -> i32 { self as i32 }
}
impl From<bool> for qboolean {
    fn from(v: bool) -> Self { qboolean::new(v) }
}
impl From<qboolean> for bool {
    fn from(v: qboolean) -> Self { v.is_true() }
}
pub const QFALSE: qboolean = qboolean::False;
pub const QTRUE: qboolean = qboolean::True;

/// 3D vector (xash3d_types.h `vec3_t`, mathlib.h). Canonical definition.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}
pub type vec3_t = Vec3;
pub type vec2_t = [f32; 2];
pub type vec4_t = [f32; 4];
pub type quat_t = [f32; 4];
pub type rgba_t = [u8; 4];
pub type rgb_t = [u8; 3];
pub type matrix3x4 = [f32; 12];
pub type matrix4x4 = [f32; 16];
pub type color24 = [u8; 3];
pub type sound_t = u8;
pub type integer64 = u64;
pub type longtime_t = i64;

/// C int aliases used across headers.
pub type string_t = i32;

/// 2D screen point (Primitive.h `Point`). Canonical dedup definition.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Point { pub x: i32, pub y: i32 }
impl Point {
    pub const fn new(x: i32, y: i32) -> Self { Self { x, y } }
}

/// 2D size (Primitive.h `Size`). Note: derived Eq is correct C++-intended semantics;
/// the original `Primitive.h:171` bug (`w==a.w && w==a.w`) survives only in W3-B140's local copy.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Size { pub w: i32, pub h: i32 }
impl Size {
    pub const fn new(w: i32, h: i32) -> Self { Self { w, h } }
}

/// Rect as origin+size (Primitive.h:214 `Rect { Point pt; Size sz; }`).
/// Layout-identical to flat {x,y,w,h}; access via .pt/.sz.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Rect { pub pt: Point, pub sz: Size }
impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self { Self { pt: Point::new(x, y), sz: Size::new(w, h) } }
    pub const fn from_point_size(pt: Point, sz: Size) -> Self { Self { pt, sz } }
    pub const fn x(&self) -> i32 { self.pt.x }
    pub const fn y(&self) -> i32 { self.pt.y }
    pub const fn w(&self) -> i32 { self.sz.w }
    pub const fn h(&self) -> i32 { self.sz.h }
}

impl Vec3 {
    pub const ZERO: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 0.0 };
    pub const fn new(x: f32, y: f32, z: f32) -> Self { Self { x, y, z } }
    pub fn from_array(a: [f32; 3]) -> Self { Self { x: a[0], y: a[1], z: a[2] } }
    pub fn to_array(self) -> [f32; 3] { [self.x, self.y, self.z] }
}
impl From<[f32; 3]> for Vec3 {
    fn from(a: [f32; 3]) -> Self { Vec3::from_array(a) }
}
impl From<Vec3> for [f32; 3] {
    fn from(v: Vec3) -> Self { v.to_array() }
}
impl std::ops::Index<usize> for Vec3 {
    type Output = f32;
    fn index(&self, i: usize) -> &f32 {
        match i { 0 => &self.x, 1 => &self.y, 2 => &self.z, _ => panic!("Vec3 index out of range") }
    }
}
impl std::ops::IndexMut<usize> for Vec3 {
    fn index_mut(&mut self, i: usize) -> &mut f32 {
        match i { 0 => &mut self.x, 1 => &mut self.y, 2 => &mut self.z, _ => panic!("Vec3 index out of range") }
    }
}

impl Point {
    pub const ZERO: Point = Point { x: 0, y: 0 };
    pub const fn set(&mut self, x: i32, y: i32) { self.x = x; self.y = y; }
    pub fn scale(self, sx: f32, sy: f32) -> Self {
        Self::new((self.x as f32 * sx) as i32, (self.y as f32 * sy) as i32)
    }
    pub fn scale_with(self, sx: f32, sy: f32) -> Self { self.scale(sx, sy) }
    pub const fn add(self, o: Point) -> Self { Self::new(self.x + o.x, self.y + o.y) }
    pub const fn sub(self, o: Point) -> Self { Self::new(self.x - o.x, self.y - o.y) }
}
impl Size {
    pub const ZERO: Size = Size { w: 0, h: 0 };
    pub const fn set(&mut self, w: i32, h: i32) { self.w = w; self.h = h; }
    pub fn scale(self, sx: f32, sy: f32) -> Self {
        Self::new((self.w as f32 * sx) as i32, (self.h as f32 * sy) as i32)
    }
    pub fn scale_with(self, sx: f32, sy: f32) -> Self { self.scale(sx, sy) }
    pub const fn add(self, o: Size) -> Self { Self::new(self.w + o.w, self.h + o.h) }
    pub const fn sub(self, o: Size) -> Self { Self::new(self.w - o.w, self.h - o.h) }
    pub const fn add_vertical(self, v: i32) -> Self { Self::new(self.w, self.h + v) }
    pub const fn add_horizontal(self, v: i32) -> Self { Self::new(self.w + v, self.h) }
    pub const fn add_vert(self, v: i32) -> Self { self.add_vertical(v) }
    pub const fn is_ok(self) -> bool { self.w != 0 && self.h != 0 }
}
impl std::ops::Add for Point { type Output = Point; fn add(self, o: Point) -> Point { self.add(o) } }
impl std::ops::Sub for Point { type Output = Point; fn sub(self, o: Point) -> Point { self.sub(o) } }
impl std::ops::AddAssign for Point { fn add_assign(&mut self, o: Point) { *self = self.add(o); } }
impl std::ops::SubAssign for Point { fn sub_assign(&mut self, o: Point) { *self = self.sub(o); } }
impl std::ops::Add for Size { type Output = Size; fn add(self, o: Size) -> Size { self.add(o) } }
impl std::ops::Sub for Size { type Output = Size; fn sub(self, o: Size) -> Size { self.sub(o) } }
impl std::ops::AddAssign for Size { fn add_assign(&mut self, o: Size) { *self = self.add(o); } }
impl std::ops::SubAssign for Size { fn sub_assign(&mut self, o: Size) { *self = self.sub(o); } }
impl Rect {
    pub const ZERO: Rect = Rect { pt: Point::ZERO, sz: Size::ZERO };
    pub const fn set(&mut self, x: i32, y: i32, w: i32, h: i32) { self.pt = Point::new(x, y); self.sz = Size::new(w, h); }
    pub const fn set_size(&mut self, sz: Size) { self.sz = sz; }
    pub const fn set_coord(&mut self, pt: Point) { self.pt = pt; }
    pub const fn is_inside(self, p: Point) -> bool {
        p.x >= self.pt.x && p.y >= self.pt.y && p.x < self.pt.x + self.sz.w && p.y < self.pt.y + self.sz.h
    }
    pub const fn contains(self, p: Point) -> bool { self.is_inside(p) }
    pub fn scale(self, sx: f32, sy: f32) -> Self {
        Self { pt: self.pt.scale(sx, sy), sz: self.sz.scale(sx, sy) }
    }
}

impl Vec3 {
    pub fn dot(self, o: Vec3) -> f32 { self.x * o.x + self.y * o.y + self.z * o.z }
    pub fn length(self) -> f32 { self.dot(self).sqrt() }
    pub fn length_xy(self) -> f32 { (self.x * self.x + self.y * self.y).sqrt() }
    pub fn is_null(self) -> bool { self.x == 0.0 && self.y == 0.0 && self.z == 0.0 }
    pub fn is_null2(self) -> bool { self.x == 0.0 && self.y == 0.0 }
    pub fn normalized(self) -> Vec3 {
        let len = self.length();
        if len != 0.0 { self * (1.0 / len) } else { self }
    }
    pub fn normalize_in_place(&mut self) { *self = self.normalized(); }
    pub fn lerp(self, end: Vec3, frac: f32) -> Vec3 { self + (end - self) * frac }
    pub fn ma(self, scale: f32, add: Vec3) -> Vec3 { add + self * scale }
    pub fn negated(self) -> Vec3 { Vec3::new(-self.x, -self.y, -self.z) }
    pub fn to_point(self) -> Point { Point::new(self.x as i32, self.y as i32) }
}
impl std::ops::Add for Vec3 { type Output = Vec3; fn add(self, o: Vec3) -> Vec3 { Vec3::new(self.x + o.x, self.y + o.y, self.z + o.z) } }
impl std::ops::Sub for Vec3 { type Output = Vec3; fn sub(self, o: Vec3) -> Vec3 { Vec3::new(self.x - o.x, self.y - o.y, self.z - o.z) } }
impl std::ops::Mul<f32> for Vec3 { type Output = Vec3; fn mul(self, s: f32) -> Vec3 { Vec3::new(self.x * s, self.y * s, self.z * s) } }
impl std::ops::Div<f32> for Vec3 { type Output = Vec3; fn div(self, s: f32) -> Vec3 { Vec3::new(self.x / s, self.y / s, self.z / s) } }
impl std::ops::Neg for Vec3 { type Output = Vec3; fn neg(self) -> Vec3 { self.negated() } }
impl std::ops::AddAssign for Vec3 { fn add_assign(&mut self, o: Vec3) { *self = *self + o; } }
impl std::ops::SubAssign for Vec3 { fn sub_assign(&mut self, o: Vec3) { *self = *self - o; } }
impl std::ops::MulAssign<f32> for Vec3 { fn mul_assign(&mut self, s: f32) { *self = *self * s; } }
