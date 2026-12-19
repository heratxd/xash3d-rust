//! Port of `xash3d/common/con_nprint.h` — console nprint entry definition.
//!
//! Exact port: `#[repr(C)]`, C field names/order/types preserved.
//! No functions, constants or macros exist in the C header; the
//! include guard (`CON_NPRINT_H`) is not ported. No dependency types.

#![allow(non_camel_case_types)]

/// C: `typedef struct con_nprint_s { int index; float time_to_live; float color[3]; } con_nprint_t;`
///
/// `index` — row #; `time_to_live` — # of seconds before it disappears;
/// `color` — RGB colors (0.0 -> 1.0 scale).
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct con_nprint_t {
    pub index: i32,
    pub time_to_live: f32,
    pub color: [f32; 3],
}
