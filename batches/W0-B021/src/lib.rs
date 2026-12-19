//! Port of `xash3d/pm_shared/pm_info.h` (20 lines), standalone crate.
//!
//! The header contains no structs, enums, or functions — only a single
//! preprocessor constant:
//! ```c
//! #define MAX_PHYSINFO_STRING 256
//! ```
//! Used in `pm_defs.h` as the size of `char physinfo[MAX_PHYSINFO_STRING]`.
//!
//! No `Vec3` is referenced by this header, so no local `Vec3` type is
//! defined here (integrator dedup: N/A).

#![allow(non_camel_case_types, non_snake_case)]

/// Original C: `#define MAX_PHYSINFO_STRING 256`
///
/// As in other `MAX_*` constants (`pm_defs.h` port), typed as `usize`
/// so it can be used directly as an array length.
pub const MAX_PHYSINFO_STRING: usize = 256;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn max_physinfo_string_value() {
        assert_eq!(MAX_PHYSINFO_STRING, 256);
    }

    #[test]
    fn usable_as_array_length() {
        // Mirrors the C use site: `char physinfo[MAX_PHYSINFO_STRING]`.
        let physinfo: [i8; MAX_PHYSINFO_STRING] = [0; MAX_PHYSINFO_STRING];
        assert_eq!(physinfo.len(), 256);
        assert_eq!(std::mem::size_of_val(&physinfo), 256);
    }
}
