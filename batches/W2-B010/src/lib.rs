//! Порт `xash3d/engine/sprite.h` (102 строки) — форматы `.spr`
//! (расширенная Half-Life версия спрайтов с Xash3D-расширениями).
//!
//! Все enum и структуры — `#[repr(C)]`, порядок полей, типы и
//! дискриминанты сохранены 1-в-1: C `int` -> `i32`, `float` -> `f32`.
//! Имена типов, полей и вариантов enum — как в C (поле `type`,
//! ключевое слово Rust, переименовано в `type_`; ABI не меняется).
//! Плюс плоские константы-варианты (`ST_SYNC`, `SPR_NORMAL`, ...),
//! потому что в C enum-константы живут в глобальном пространстве имён.
//! `Default` = нули / первый вариант enum, как C zero-init.
//!
//! Внешних типов файл не использует: только `int`/`float` и собственные
//! enum/структуры, поэтому dep-типов для dedup нет.

#![allow(non_camel_case_types, non_snake_case)]

// --- Константы ---

/// C: `'P'<<24 + 'S'<<16 + 'D'<<8 + 'I'` — little-endian `"IDSP"`.
pub const IDSPRITEHEADER: i32 = ('P' as i32) << 24
    | ('S' as i32) << 16
    | ('D' as i32) << 8
    | ('I' as i32);
/// C: `#define SPRITE_VERSION 2` — Half-Life sprites.
pub const SPRITE_VERSION: i32 = 2;

// --- Enums ---

/// C: `typedef enum { ST_SYNC = 0, ST_RAND } synctype_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum synctype_t {
    #[default]
    ST_SYNC = 0,
    ST_RAND = 1,
}

/// C: `ST_SYNC` (плоская константа enum'а в C).
pub const ST_SYNC: synctype_t = synctype_t::ST_SYNC;
/// C: `ST_RAND` (плоская константа enum'а в C).
pub const ST_RAND: synctype_t = synctype_t::ST_RAND;

impl synctype_t {
    /// Все варианты в порядке дискриминантов C.
    pub const ALL: [Self; 2] = [Self::ST_SYNC, Self::ST_RAND];
    /// C-дискриминант (`0`/`1`).
    pub const fn as_c_int(self) -> i32 {
        self as i32
    }
    /// Вариант по C-дискриминанту; `None` вне `0..=1`.
    pub const fn from_c_int(v: i32) -> Option<Self> {
        match v {
            0 => Some(Self::ST_SYNC),
            1 => Some(Self::ST_RAND),
            _ => None,
        }
    }
}

/// C: `typedef enum { FRAME_SINGLE = 0, FRAME_GROUP, FRAME_ANGLED } frametype_t;`
/// (`FRAME_ANGLED` — Xash3D ext.)
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum frametype_t {
    #[default]
    FRAME_SINGLE = 0,
    FRAME_GROUP = 1,
    FRAME_ANGLED = 2,
}

/// C: `FRAME_SINGLE` (плоская константа enum'а в C).
pub const FRAME_SINGLE: frametype_t = frametype_t::FRAME_SINGLE;
/// C: `FRAME_GROUP` (плоская константа enum'а в C).
pub const FRAME_GROUP: frametype_t = frametype_t::FRAME_GROUP;
/// C: `FRAME_ANGLED` (плоская константа enum'а в C, Xash3D ext).
pub const FRAME_ANGLED: frametype_t = frametype_t::FRAME_ANGLED;

impl frametype_t {
    /// Все варианты в порядке дискриминантов C.
    pub const ALL: [Self; 3] = [Self::FRAME_SINGLE, Self::FRAME_GROUP, Self::FRAME_ANGLED];
    /// C-дискриминант (`0..=2`).
    pub const fn as_c_int(self) -> i32 {
        self as i32
    }
    /// Вариант по C-дискриминанту; `None` вне `0..=2`.
    pub const fn from_c_int(v: i32) -> Option<Self> {
        match v {
            0 => Some(Self::FRAME_SINGLE),
            1 => Some(Self::FRAME_GROUP),
            2 => Some(Self::FRAME_ANGLED),
            _ => None,
        }
    }
}

/// C: `typedef enum { SPR_NORMAL = 0, SPR_ADDITIVE, SPR_INDEXALPHA, SPR_ALPHTEST } drawtype_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum drawtype_t {
    #[default]
    SPR_NORMAL = 0,
    SPR_ADDITIVE = 1,
    SPR_INDEXALPHA = 2,
    SPR_ALPHTEST = 3,
}

/// C: `SPR_NORMAL` (плоская константа enum'а в C).
pub const SPR_NORMAL: drawtype_t = drawtype_t::SPR_NORMAL;
/// C: `SPR_ADDITIVE` (плоская константа enum'а в C).
pub const SPR_ADDITIVE: drawtype_t = drawtype_t::SPR_ADDITIVE;
/// C: `SPR_INDEXALPHA` (плоская константа enum'а в C).
pub const SPR_INDEXALPHA: drawtype_t = drawtype_t::SPR_INDEXALPHA;
/// C: `SPR_ALPHTEST` (плоская константа enum'а в C).
pub const SPR_ALPHTEST: drawtype_t = drawtype_t::SPR_ALPHTEST;

impl drawtype_t {
    /// Все варианты в порядке дискриминантов C.
    pub const ALL: [Self; 4] = [
        Self::SPR_NORMAL,
        Self::SPR_ADDITIVE,
        Self::SPR_INDEXALPHA,
        Self::SPR_ALPHTEST,
    ];
    /// C-дискриминант (`0..=3`).
    pub const fn as_c_int(self) -> i32 {
        self as i32
    }
    /// Вариант по C-дискриминанту; `None` вне `0..=3`.
    pub const fn from_c_int(v: i32) -> Option<Self> {
        match v {
            0 => Some(Self::SPR_NORMAL),
            1 => Some(Self::SPR_ADDITIVE),
            2 => Some(Self::SPR_INDEXALPHA),
            3 => Some(Self::SPR_ALPHTEST),
            _ => None,
        }
    }
}

/// C: `typedef enum { SPR_FWD_PARALLEL_UPRIGHT = 0, SPR_FACING_UPRIGHT,
/// SPR_FWD_PARALLEL, SPR_ORIENTED, SPR_FWD_PARALLEL_ORIENTED } angletype_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum angletype_t {
    #[default]
    SPR_FWD_PARALLEL_UPRIGHT = 0,
    SPR_FACING_UPRIGHT = 1,
    SPR_FWD_PARALLEL = 2,
    SPR_ORIENTED = 3,
    SPR_FWD_PARALLEL_ORIENTED = 4,
}

/// C: `SPR_FWD_PARALLEL_UPRIGHT` (плоская константа enum'а в C).
pub const SPR_FWD_PARALLEL_UPRIGHT: angletype_t = angletype_t::SPR_FWD_PARALLEL_UPRIGHT;
/// C: `SPR_FACING_UPRIGHT` (плоская константа enum'а в C).
pub const SPR_FACING_UPRIGHT: angletype_t = angletype_t::SPR_FACING_UPRIGHT;
/// C: `SPR_FWD_PARALLEL` (плоская константа enum'а в C).
pub const SPR_FWD_PARALLEL: angletype_t = angletype_t::SPR_FWD_PARALLEL;
/// C: `SPR_ORIENTED` (плоская константа enum'а в C).
pub const SPR_ORIENTED: angletype_t = angletype_t::SPR_ORIENTED;
/// C: `SPR_FWD_PARALLEL_ORIENTED` (плоская константа enum'а в C).
pub const SPR_FWD_PARALLEL_ORIENTED: angletype_t = angletype_t::SPR_FWD_PARALLEL_ORIENTED;

impl angletype_t {
    /// Все варианты в порядке дискриминантов C.
    pub const ALL: [Self; 5] = [
        Self::SPR_FWD_PARALLEL_UPRIGHT,
        Self::SPR_FACING_UPRIGHT,
        Self::SPR_FWD_PARALLEL,
        Self::SPR_ORIENTED,
        Self::SPR_FWD_PARALLEL_ORIENTED,
    ];
    /// C-дискриминант (`0..=4`).
    pub const fn as_c_int(self) -> i32 {
        self as i32
    }
    /// Вариант по C-дискриминанту; `None` вне `0..=4`.
    pub const fn from_c_int(v: i32) -> Option<Self> {
        match v {
            0 => Some(Self::SPR_FWD_PARALLEL_UPRIGHT),
            1 => Some(Self::SPR_FACING_UPRIGHT),
            2 => Some(Self::SPR_FWD_PARALLEL),
            3 => Some(Self::SPR_ORIENTED),
            4 => Some(Self::SPR_FWD_PARALLEL_ORIENTED),
            _ => None,
        }
    }
}

/// C: `typedef enum { SPR_CULL_FRONT = 0, SPR_CULL_NONE } facetype_t;`
/// (`SPR_CULL_FRONT`: oriented sprite рисуется одной гранью;
/// `SPR_CULL_NONE`: ещё и обратной гранью.)
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum facetype_t {
    #[default]
    SPR_CULL_FRONT = 0,
    SPR_CULL_NONE = 1,
}

/// C: `SPR_CULL_FRONT` (плоская константа enum'а в C).
pub const SPR_CULL_FRONT: facetype_t = facetype_t::SPR_CULL_FRONT;
/// C: `SPR_CULL_NONE` (плоская константа enum'а в C).
pub const SPR_CULL_NONE: facetype_t = facetype_t::SPR_CULL_NONE;

impl facetype_t {
    /// Все варианты в порядке дискриминантов C.
    pub const ALL: [Self; 2] = [Self::SPR_CULL_FRONT, Self::SPR_CULL_NONE];
    /// C-дискриминант (`0`/`1`).
    pub const fn as_c_int(self) -> i32 {
        self as i32
    }
    /// Вариант по C-дискриминанту; `None` вне `0..=1`.
    pub const fn from_c_int(v: i32) -> Option<Self> {
        match v {
            0 => Some(Self::SPR_CULL_FRONT),
            1 => Some(Self::SPR_CULL_NONE),
            _ => None,
        }
    }
}

// --- Структуры (в C-порядке полей) ---

/// C: `typedef struct { ... } dsprite_t;` — заголовок `.spr`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct dsprite_t {
    /// LittleLong `'ISPR'` (в файле — `IDSPRITEHEADER`).
    pub ident: i32,
    /// Current version 2 (`SPRITE_VERSION`).
    pub version: i32,
    /// Camera align. C-поле `type` -> `type_`.
    pub type_: angletype_t,
    /// Rendering mode.
    pub texFormat: drawtype_t,
    /// Quick face culling.
    pub boundingradius: i32,
    /// Mins/maxs.
    pub bounds: [i32; 2],
    /// Including groups.
    pub numframes: i32,
    /// Cullface (Xash3D ext).
    pub facetype: facetype_t,
    /// Animation synctype.
    pub synctype: synctype_t,
}

/// C: `typedef struct { int origin[2]; int width; int height; } dspriteframe_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct dspriteframe_t {
    pub origin: [i32; 2],
    pub width: i32,
    pub height: i32,
}

/// C: `typedef struct { int numframes; } dspritegroup_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct dspritegroup_t {
    pub numframes: i32,
}

/// C: `typedef struct { float interval; } dspriteinterval_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct dspriteinterval_t {
    pub interval: f32,
}

/// C: `typedef struct { frametype_t type; } dframetype_t;`
/// C-поле `type` -> `type_`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct dframetype_t {
    pub type_: frametype_t,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{align_of, offset_of, size_of};

    #[test]
    fn constants() {
        assert_eq!(IDSPRITEHEADER, 0x5053_4449);
        assert_eq!(IDSPRITEHEADER.to_le_bytes(), *b"IDSP");
        assert_eq!(
            IDSPRITEHEADER,
            ('P' as i32) << 24 | ('S' as i32) << 16 | ('D' as i32) << 8 | 'I' as i32
        );
        assert_eq!(SPRITE_VERSION, 2);
    }

    #[test]
    fn enum_discriminants_and_roundtrip() {
        for (i, v) in synctype_t::ALL.iter().enumerate() {
            assert_eq!(*v as i32, i as i32);
            assert_eq!(synctype_t::from_c_int(i as i32), Some(*v));
            assert_eq!(v.as_c_int(), i as i32);
        }
        assert_eq!(synctype_t::from_c_int(-1), None);
        assert_eq!(synctype_t::from_c_int(2), None);

        for (i, v) in frametype_t::ALL.iter().enumerate() {
            assert_eq!(*v as i32, i as i32);
            assert_eq!(frametype_t::from_c_int(i as i32), Some(*v));
        }
        assert_eq!(frametype_t::from_c_int(3), None);

        for (i, v) in drawtype_t::ALL.iter().enumerate() {
            assert_eq!(*v as i32, i as i32);
            assert_eq!(drawtype_t::from_c_int(i as i32), Some(*v));
        }
        assert_eq!(drawtype_t::from_c_int(4), None);

        for (i, v) in angletype_t::ALL.iter().enumerate() {
            assert_eq!(*v as i32, i as i32);
            assert_eq!(angletype_t::from_c_int(i as i32), Some(*v));
        }
        assert_eq!(angletype_t::from_c_int(5), None);

        for (i, v) in facetype_t::ALL.iter().enumerate() {
            assert_eq!(*v as i32, i as i32);
            assert_eq!(facetype_t::from_c_int(i as i32), Some(*v));
        }
        assert_eq!(facetype_t::from_c_int(2), None);
        assert_eq!(facetype_t::from_c_int(-1), None);
    }

    #[test]
    fn flat_consts_match_variants() {
        assert_eq!(ST_SYNC, synctype_t::ST_SYNC);
        assert_eq!(ST_RAND, synctype_t::ST_RAND);
        assert_eq!(FRAME_SINGLE, frametype_t::FRAME_SINGLE);
        assert_eq!(FRAME_GROUP, frametype_t::FRAME_GROUP);
        assert_eq!(FRAME_ANGLED, frametype_t::FRAME_ANGLED);
        assert_eq!(SPR_NORMAL, drawtype_t::SPR_NORMAL);
        assert_eq!(SPR_ADDITIVE, drawtype_t::SPR_ADDITIVE);
        assert_eq!(SPR_INDEXALPHA, drawtype_t::SPR_INDEXALPHA);
        assert_eq!(SPR_ALPHTEST, drawtype_t::SPR_ALPHTEST);
        assert_eq!(SPR_FWD_PARALLEL_UPRIGHT, angletype_t::SPR_FWD_PARALLEL_UPRIGHT);
        assert_eq!(SPR_FACING_UPRIGHT, angletype_t::SPR_FACING_UPRIGHT);
        assert_eq!(SPR_FWD_PARALLEL, angletype_t::SPR_FWD_PARALLEL);
        assert_eq!(SPR_ORIENTED, angletype_t::SPR_ORIENTED);
        assert_eq!(SPR_FWD_PARALLEL_ORIENTED, angletype_t::SPR_FWD_PARALLEL_ORIENTED);
        assert_eq!(SPR_CULL_FRONT, facetype_t::SPR_CULL_FRONT);
        assert_eq!(SPR_CULL_NONE, facetype_t::SPR_CULL_NONE);
    }

    #[test]
    fn sizes_and_aligns() {
        // C enum = int: 4 байта / выравнивание 4.
        assert_eq!(size_of::<synctype_t>(), 4);
        assert_eq!(size_of::<frametype_t>(), 4);
        assert_eq!(size_of::<drawtype_t>(), 4);
        assert_eq!(size_of::<angletype_t>(), 4);
        assert_eq!(size_of::<facetype_t>(), 4);
        assert_eq!(align_of::<synctype_t>(), 4);

        // dsprite_t: 10 int/enum полей подряд, без паддинга.
        assert_eq!(size_of::<dsprite_t>(), 40);
        assert_eq!(align_of::<dsprite_t>(), 4);
        assert_eq!(size_of::<dspriteframe_t>(), 16);
        assert_eq!(size_of::<dspritegroup_t>(), 4);
        assert_eq!(size_of::<dspriteinterval_t>(), 4);
        assert_eq!(size_of::<dframetype_t>(), 4);
        assert_eq!(align_of::<dframetype_t>(), 4);
    }

    #[test]
    fn dsprite_offsets() {
        assert_eq!(offset_of!(dsprite_t, ident), 0);
        assert_eq!(offset_of!(dsprite_t, version), 4);
        assert_eq!(offset_of!(dsprite_t, type_), 8);
        assert_eq!(offset_of!(dsprite_t, texFormat), 12);
        assert_eq!(offset_of!(dsprite_t, boundingradius), 16);
        assert_eq!(offset_of!(dsprite_t, bounds), 20);
        assert_eq!(offset_of!(dsprite_t, numframes), 28);
        assert_eq!(offset_of!(dsprite_t, facetype), 32);
        assert_eq!(offset_of!(dsprite_t, synctype), 36);

        assert_eq!(offset_of!(dspriteframe_t, origin), 0);
        assert_eq!(offset_of!(dspriteframe_t, width), 8);
        assert_eq!(offset_of!(dspriteframe_t, height), 12);
        assert_eq!(offset_of!(dspritegroup_t, numframes), 0);
        assert_eq!(offset_of!(dspriteinterval_t, interval), 0);
        assert_eq!(offset_of!(dframetype_t, type_), 0);
    }

    #[test]
    fn defaults_are_zero() {
        let h = dsprite_t::default();
        assert_eq!(h.ident, 0);
        assert_eq!(h.version, 0);
        assert_eq!(h.type_, angletype_t::SPR_FWD_PARALLEL_UPRIGHT);
        assert_eq!(h.texFormat, drawtype_t::SPR_NORMAL);
        assert_eq!(h.boundingradius, 0);
        assert_eq!(h.bounds, [0, 0]);
        assert_eq!(h.numframes, 0);
        assert_eq!(h.facetype, facetype_t::SPR_CULL_FRONT);
        assert_eq!(h.synctype, synctype_t::ST_SYNC);

        assert_eq!(dspriteframe_t::default().origin, [0, 0]);
        assert_eq!(dspritegroup_t::default().numframes, 0);
        assert_eq!(dspriteinterval_t::default().interval, 0.0);
        assert_eq!(dframetype_t::default().type_, frametype_t::FRAME_SINGLE);

        assert_eq!(synctype_t::default(), synctype_t::ST_SYNC);
        assert_eq!(frametype_t::default(), frametype_t::FRAME_SINGLE);
        assert_eq!(drawtype_t::default(), drawtype_t::SPR_NORMAL);
        assert_eq!(angletype_t::default(), angletype_t::SPR_FWD_PARALLEL_UPRIGHT);
        assert_eq!(facetype_t::default(), facetype_t::SPR_CULL_FRONT);
    }
}
