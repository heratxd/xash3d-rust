//! Порт `xash3d/common/lightstyle.h` (29 строк), standalone crate.
//!
//! Единственная сущность исходника — `struct lightstyle_t` (описание
//! светового стиля: паттерн, карта интенсивностей, длина и текущее
//! значение). Порядок/типы полей сохранены 1-в-1, `#[repr(C)]`.
//! Констант, функций и глобалок в заголовке нет.
//!
//! Зависимости:
//! - `qboolean` из `xash3d/common/xash3d_types.h` — canonical re-export
//!   из `xtypes` (см. DEDUP wave1D в SUMMARY.md). В C-сборке это
//!   `enum { false, true }` = 4 байта; C++ — `int`. `bool`-алиас дал бы
//!   1 байт и неверный layout / offset поля `time`.

#![allow(non_camel_case_types, non_snake_case, non_upper_case_globals)]

use std::os::raw::c_char;

// ---- from xash3d_types.h (DEDUP wave1D: canonical xtypes) ----
/// C: `typedef enum { false, true } qboolean;` (4 байта в C) — идентичен
/// канону `xtypes` (тот же `#[repr(C)]` enum `False=0`/`True=1`, `Default=
// False`, те же `From<bool>`/`From<qboolean> for bool`); локальное
/// определение и его `From`-impl'ы удалены. `FALSE`/`TRUE` — канонические
/// `QFALSE`/`QTRUE` под исходными именами этого заголовка.
pub use xtypes::{qboolean, QFALSE as FALSE, QTRUE as TRUE};

// ---- from lightstyle.h ----
/// C: `typedef struct { ... } lightstyle_t;`
/// Размер 1296 байт, align 4, padding нет:
/// `pattern` 0..256, `map` 256..1280, `length` 1280, `value` 1284,
/// `interp` 1288, `time` 1292.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct lightstyle_t {
    pub pattern: [c_char; 256],
    pub map: [f32; 256],
    pub length: i32,
    pub value: f32,
    /// allow to interpolate this lightstyle
    pub interp: qboolean,
    /// local time warranties that new style begins from the start, not mid
    /// or end of the sequence
    pub time: f32,
}

// Ручной Default = C zero-init: derived не работает для массивов > 32.
impl Default for lightstyle_t {
    fn default() -> Self {
        Self {
            pattern: [0; 256],
            map: [0.0; 256],
            length: 0,
            value: 0.0,
            interp: qboolean::False,
            time: 0.0,
        }
    }
}
