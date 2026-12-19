//! Port of `xash3d/loader/wine/poppack.h` (15 lines).
//!
//! Packing pragma header: counterpart of `pshpack.h`, intended to restore
//! (pop) the alignment pushed by a matching `pshpack.h` include.
//!
//! Rust has no `#pragma pack(push/pop)` equivalent and no `#[repr(pack)]`
//! stack to restore, so this crate mirrors the original only as
//! documentation constants/comments. No runtime behaviour is added.
//!
//! Original (verbatim logic):
//! ```text
//! #ifdef MPLAYER_PSHPACK_H
//! #undef MPLAYER_PSHPACK_H
//!
//! #if (defined(__GNUC__) || defined(__SUNPRO_C)) && !defined(__APPLE__)
//! #pragma pack()
//! #elif defined(__SUNPRO_CC) || defined(__APPLE__)
//! #warning "Assumes default alignment is 4"
//! #pragma pack(4)
//! #elif !defined(RC_INVOKED)
//! #error "Restoration of the previous alignment isn't supported by the compiler"
//! #endif /* defined(__GNUC__) || defined(__SUNPRO_C) ; !defined(RC_INVOKED) */
//!
//! #else /* MPLAYER_PSHPACK_H */
//! #error "Popping alignment isn't possible since no alignment has been pushed"
//! #endif /* MPLAYER_PSHPACK_H */
//! ```

/// Include guard macro from the original: `MPLAYER_PSHPACK_H`.
///
/// In C, `#ifdef MPLAYER_PSHPACK_H` (line 1) selects this whole file and
/// `#undef MPLAYER_PSHPACK_H` (line 2) clears it, allowing any future
/// `pshpack.h` to push alignment again.
pub const PUSHED_GUARD_MACRO: &str = "MPLAYER_PSHPACK_H";

/// Alignment restored on the `__SUNPRO_CC` / `__APPLE__` branch:
/// `#pragma pack(4)` (line 8).
pub const APPLE_SUNPRO_CC_PACK_ALIGNMENT: usize = 4;

/// Warning emitted on that branch (line 7): `#warning "Assumes default alignment is 4"`.
pub const APPLE_SUNPRO_CC_WARNING: &str = "Assumes default alignment is 4";

/// Error emitted when neither branch above applies and `RC_INVOKED` is not
/// defined (line 10).
pub const UNSUPPORTED_COMPILER_ERROR: &str =
    "Restoration of the previous alignment isn't supported by the compiler";

/// Error emitted when `MPLAYER_PSHPACK_H` is not defined, i.e. no matching
/// push happened (line 14).
pub const NO_PUSH_ERROR: &str =
    "Popping alignment isn't possible since no alignment has been pushed";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_match_original_lines() {
        assert_eq!(PUSHED_GUARD_MACRO, "MPLAYER_PSHPACK_H");
        assert_eq!(APPLE_SUNPRO_CC_PACK_ALIGNMENT, 4);
        assert_eq!(APPLE_SUNPRO_CC_WARNING, "Assumes default alignment is 4");
        assert_eq!(
            UNSUPPORTED_COMPILER_ERROR,
            "Restoration of the previous alignment isn't supported by the compiler"
        );
        assert_eq!(
            NO_PUSH_ERROR,
            "Popping alignment isn't possible since no alignment has been pushed"
        );
    }
}
