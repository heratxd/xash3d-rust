//! Texture material type characters ported from
//! `xash3d/pm_shared/pm_materials.h`.
//!
//! All `#define` constants from the C header are ported as `pub const`
//! with values preserved exactly:
//! - `CBTEXTURENAMEMAX` — plain C `int` literal -> `i32`.
//! - `CHAR_TEX_*` — C char literals (`'C'`, `'M'`, ...) -> Rust byte
//!   literals (`b'C'`, `b'M'`, ...) with type `u8`, matching the C
//!   `char` byte used in texture names.
//!
//! The C include guard (`PM_MATERIALS_H`) is not a constant and is
//! not ported. The header contains no enums, structs, or functions.

/// C: `CBTEXTURENAMEMAX` — only load first n chars of name
pub const CBTEXTURENAMEMAX: i32 = 13;

// ---- texture types (CHAR_TEX_*) ----

/// C: `CHAR_TEX_CONCRETE`
pub const CHAR_TEX_CONCRETE: u8 = b'C';

/// C: `CHAR_TEX_METAL`
pub const CHAR_TEX_METAL: u8 = b'M';

/// C: `CHAR_TEX_DIRT`
pub const CHAR_TEX_DIRT: u8 = b'D';

/// C: `CHAR_TEX_VENT`
pub const CHAR_TEX_VENT: u8 = b'V';

/// C: `CHAR_TEX_GRATE`
pub const CHAR_TEX_GRATE: u8 = b'G';

/// C: `CHAR_TEX_TILE`
pub const CHAR_TEX_TILE: u8 = b'T';

/// C: `CHAR_TEX_SLOSH`
pub const CHAR_TEX_SLOSH: u8 = b'S';

/// C: `CHAR_TEX_WOOD`
pub const CHAR_TEX_WOOD: u8 = b'W';

/// C: `CHAR_TEX_COMPUTER`
pub const CHAR_TEX_COMPUTER: u8 = b'P';

/// C: `CHAR_TEX_GLASS`
pub const CHAR_TEX_GLASS: u8 = b'Y';

/// C: `CHAR_TEX_FLESH`
pub const CHAR_TEX_FLESH: u8 = b'F';

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn max_texture_name_len() {
        assert_eq!(CBTEXTURENAMEMAX, 13);
    }

    #[test]
    fn texture_type_chars_exact() {
        assert_eq!(CHAR_TEX_CONCRETE, b'C');
        assert_eq!(CHAR_TEX_METAL, b'M');
        assert_eq!(CHAR_TEX_DIRT, b'D');
        assert_eq!(CHAR_TEX_VENT, b'V');
        assert_eq!(CHAR_TEX_GRATE, b'G');
        assert_eq!(CHAR_TEX_TILE, b'T');
        assert_eq!(CHAR_TEX_SLOSH, b'S');
        assert_eq!(CHAR_TEX_WOOD, b'W');
        assert_eq!(CHAR_TEX_COMPUTER, b'P');
        assert_eq!(CHAR_TEX_GLASS, b'Y');
        assert_eq!(CHAR_TEX_FLESH, b'F');
    }

    #[test]
    fn texture_type_chars_distinct_ascii() {
        let all = [
            CHAR_TEX_CONCRETE,
            CHAR_TEX_METAL,
            CHAR_TEX_DIRT,
            CHAR_TEX_VENT,
            CHAR_TEX_GRATE,
            CHAR_TEX_TILE,
            CHAR_TEX_SLOSH,
            CHAR_TEX_WOOD,
            CHAR_TEX_COMPUTER,
            CHAR_TEX_GLASS,
            CHAR_TEX_FLESH,
        ];
        assert_eq!(all.len(), 11);
        for (i, &a) in all.iter().enumerate() {
            assert!(a.is_ascii_uppercase(), "not uppercase ASCII: {a}");
            for &b in &all[i + 1..] {
                assert_ne!(a, b, "duplicate texture char");
            }
        }
        // ASCII codes preserved exactly (C char == its byte value).
        assert_eq!(CHAR_TEX_CONCRETE, 67);
        assert_eq!(CHAR_TEX_FLESH, 70);
    }
}
