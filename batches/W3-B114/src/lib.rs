//! Port of `xash3d/loader/wine/pshpack1.h` (12 lines).
//!
//! Packing pragma header (Wine/MPlayer): push alignment `1` for the
//! definitions that follow.
//!
//! Rust has no `#pragma pack(push/pop)` equivalent and no global packing
//! state, so this crate mirrors the original only as documentation
//! constants/comments. No runtime behaviour is added. Real packed layouts
//! in Rust are expressed per type, e.g. `#[repr(C, packed(1))]`.

/// Include-guard macro from the original (line 1-2):
/// `#ifndef MPLAYER_PSHPACK_H` / `#define MPLAYER_PSHPACK_H 1`.
pub const GUARD_MACRO: &str = "MPLAYER_PSHPACK_H";

/// Alignment pushed by this header: `1`.
///
/// This is both the value of the guard define above
/// (`#define MPLAYER_PSHPACK_H 1`, line 2) and the argument of the
/// `#pragma pack(1)` on line 5. Note that in the original that pragma is
/// commented out (`//#pragma pack(1)`), so on that branch no packing is
/// actually requested by the macro text itself.
pub const PACK_VALUE: usize = 1;

/// Error emitted when the compiler is neither `__GNUC__`, `__SUNPRO_C`
/// nor `__SUNPRO_CC` and `RC_INVOKED` is not defined (line 7).
pub const UNSUPPORTED_COMPILER_ERROR: &str =
    "1 as alignment isn't supported by the compiler";

/// Error emitted when this header is included while `MPLAYER_PSHPACK_H`
/// is already defined, i.e. a previous push was not popped (line 11).
pub const NESTED_PUSH_ERROR: &str =
    "Nested pushing of alignment isn't supported by the compiler";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_match_original_lines() {
        assert_eq!(GUARD_MACRO, "MPLAYER_PSHPACK_H");
        assert_eq!(PACK_VALUE, 1);
        assert_eq!(
            UNSUPPORTED_COMPILER_ERROR,
            "1 as alignment isn't supported by the compiler"
        );
        assert_eq!(
            NESTED_PUSH_ERROR,
            "Nested pushing of alignment isn't supported by the compiler"
        );
    }
}
