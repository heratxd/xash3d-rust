//! Port of `xash3d/loader/config.h` (2 lines).
//!
//! ```h
//! #define EXTERN_PREFIX ""
//! #define ARCH_X86_32 1
//! ```

/// `EXTERN_PREFIX` — external symbol prefix (empty on this target).
pub const EXTERN_PREFIX: &str = "";

/// `ARCH_X86_32` — x86-32 architecture flag (`#if ARCH_X86_32` in C).
pub const ARCH_X86_32: i32 = 1;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extern_prefix_is_empty() {
        assert_eq!(EXTERN_PREFIX, "");
    }

    #[test]
    fn arch_x86_32_is_one() {
        assert_eq!(ARCH_X86_32, 1);
    }
}
