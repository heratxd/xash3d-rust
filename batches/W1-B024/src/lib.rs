//! Порт `xash3d/common/qfont.h` (38 строк), standalone crate.
//!
//! Источник содержит одну константу и две структуры описания
//! встроенного шрифта (размеры картинки шрифта и построчная таблица
//! глифов: смещение/ширина символа). Порядок/типы полей сохранены
//! 1-в-1, `#[repr(C)]`, фиксированные массивы — как в C.
//! Функций и глобалок в заголовке нет.

#![allow(non_camel_case_types, non_snake_case, non_upper_case_globals)]

// ---- from xash3d_types.h (integrator: dedup) ----
/// C: `typedef unsigned char byte;` (integrator: dedup — локальная копия,
/// слить с общим типом в `types.rs`).
pub type byte = u8;

// ---- from qfont.h ----

/// C: `#define NUM_GLYPHS 256`
pub const NUM_GLYPHS: usize = 256;

/// C: `typedef struct { short startoffset; short charwidth; } charinfo;`
///
/// Размер 4 байта, align 2, padding нет:
/// `startoffset` 0, `charwidth` 2. `short` = `i16`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct charinfo {
    pub startoffset: i16,
    pub charwidth: i16,
}

/// C: `typedef struct qfont_s { ... } qfont_t;`
///
/// Размер 1044 байта, align 4, padding нет:
/// `width` 0, `height` 4, `rowcount` 8, `rowheight` 12,
/// `fontinfo` 16..1040 (256 * `charinfo`), `data` 1040..1044.
/// `int` = `i32`, `byte` = `u8`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct qfont_t {
    pub width: i32,
    pub height: i32,
    pub rowcount: i32,
    pub rowheight: i32,
    pub fontinfo: [charinfo; NUM_GLYPHS],
    pub data: [byte; 4],
}

// Вручную: derive Default не работает для массивов длиной > 32.
impl Default for qfont_t {
    fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            rowcount: 0,
            rowheight: 0,
            fontinfo: [charinfo::default(); NUM_GLYPHS],
            data: [0; 4],
        }
    }
}
