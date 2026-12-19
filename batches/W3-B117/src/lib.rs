//! Port of `xash3d/loader/wine/pshpack8.h` (12 lines).
//!
//! Packing pragma header: pushes alignment 8, counterpart of `poppack.h`.
//!
//! Rust has no `#pragma pack(push/pop)` equivalent and no `#[repr(pack)]`
//! stack, so this crate mirrors the original only as documented
//! constants/comments. No runtime behaviour is added.
//!
//! Original (verbatim logic):
//! ```text
//! #ifndef MPLAYER_PSHPACK_H
//! #define MPLAYER_PSHPACK_H 8
//!
//! #if 0
//! //#pragma pack(8)
//! #elif !defined(RC_INVOKED)
//! #error "8 as alignment is not supported"
//! #endif /* 0 ; !defined(RC_INVOKED) */
//!
//! #else /* MPLAYER_PSHPACK_H */
//! #error "Nested pushing of alignment isn't supported by the compiler"
//! #endif /* MPLAYER_PSHPACK_H */
//! ```
//!
//! Notes on the original branches:
//! - `#if 0` (line 4) disables the `#pragma pack(8)` on line 5 (itself
//!   commented out), so the pragma never takes effect.
//! - With `RC_INVOKED` undefined the `#elif` fires `#error` (line 7);
//!   with `RC_INVOKED` defined the header is a silent no-op.
//! - A second inclusion (guard already defined) is a nested push and
//!   always errors (line 11), except the guard value is `8`, not `1`.

/// Include guard macro from the original: `MPLAYER_PSHPACK_H` (lines 1-2).
///
/// In C, `#ifndef MPLAYER_PSHPACK_H` (line 1) selects this whole file and
/// `#define MPLAYER_PSHPACK_H 8` (line 2) records the pushed alignment.
pub const GUARD_MACRO: &str = "MPLAYER_PSHPACK_H";

/// Pushed alignment value: `#define MPLAYER_PSHPACK_H 8` (line 2) and
/// `//#pragma pack(8)` (line 5).
pub const PACK_VALUE: usize = 8;

/// Error emitted unless `RC_INVOKED` is defined (line 7):
/// `#error "8 as alignment is not supported"`.
///
/// The `#if 0` branch above it (line 4) disables the pragma, so in
/// practice any non-`RC_INVOKED` inclusion of this header fails.
pub const UNSUPPORTED_ALIGNMENT_ERROR: &str = "8 as alignment is not supported";

/// Error emitted on nested inclusion, when `MPLAYER_PSHPACK_H` is
/// already defined (line 11).
pub const NESTED_PUSH_ERROR: &str =
    "Nested pushing of alignment isn't supported by the compiler";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_match_original_lines() {
        assert_eq!(GUARD_MACRO, "MPLAYER_PSHPACK_H");
        assert_eq!(PACK_VALUE, 8);
        assert_eq!(UNSUPPORTED_ALIGNMENT_ERROR, "8 as alignment is not supported");
        assert_eq!(
            NESTED_PUSH_ERROR,
            "Nested pushing of alignment isn't supported by the compiler"
        );
    }
}
