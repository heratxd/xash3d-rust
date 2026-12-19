//! Port of `xash3d/common/wrect.h` — rectangle definitions.
//!
//! Exact port: `#[repr(C)]`, C field names/order/types preserved.
//! No functions, constants or macros exist in the C header; the
//! include guard (`WRECT_H`) is not ported.

#![allow(non_camel_case_types)]

/// C: `typedef struct wrect_s { int left, right, top, bottom; } wrect_t;`
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct wrect_t {
    pub left: i32,
    pub right: i32,
    pub top: i32,
    pub bottom: i32,
}

/// C: `typedef struct rectf_s { float x, y, w, h; } rectf_t;`
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct rectf_t {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{align_of, offset_of, size_of};

    #[test]
    fn wrect_values_and_order() {
        let r = wrect_t {
            left: 10,
            right: 110,
            top: 20,
            bottom: 120,
        };
        assert_eq!(r.left, 10);
        assert_eq!(r.right, 110);
        assert_eq!(r.top, 20);
        assert_eq!(r.bottom, 120);
        assert_eq!(offset_of!(wrect_t, left), 0);
        assert_eq!(offset_of!(wrect_t, right), 4);
        assert_eq!(offset_of!(wrect_t, top), 8);
        assert_eq!(offset_of!(wrect_t, bottom), 12);
    }

    #[test]
    fn rectf_values_and_order() {
        let r = rectf_t {
            x: 1.5,
            y: -2.5,
            w: 100.0,
            h: 50.25,
        };
        assert_eq!(r.x, 1.5);
        assert_eq!(r.y, -2.5);
        assert_eq!(r.w, 100.0);
        assert_eq!(r.h, 50.25);
        assert_eq!(offset_of!(rectf_t, x), 0);
        assert_eq!(offset_of!(rectf_t, y), 4);
        assert_eq!(offset_of!(rectf_t, w), 8);
        assert_eq!(offset_of!(rectf_t, h), 12);
    }

    #[test]
    fn defaults_are_zero() {
        let a = wrect_t::default();
        assert_eq!(a, wrect_t { left: 0, right: 0, top: 0, bottom: 0 });
        let b = rectf_t::default();
        assert_eq!(b, rectf_t { x: 0.0, y: 0.0, w: 0.0, h: 0.0 });
    }

    #[test]
    fn layout_matches_c() {
        assert_eq!(size_of::<wrect_t>(), 16);
        assert_eq!(align_of::<wrect_t>(), 4);
        assert_eq!(size_of::<rectf_t>(), 16);
        assert_eq!(align_of::<rectf_t>(), 4);
    }

    #[test]
    fn copy_and_mutation() {
        let mut r = wrect_t::default();
        let c = r;
        r.left = -1;
        assert_eq!(c.left, 0);
        assert_eq!(r.left, -1);
    }
}
