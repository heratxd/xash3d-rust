//! Порт `xash3d/common/pmtrace.h` (41 строка) в standalone-крейт.
//!
//! Типы `pmplane_t` и `pmtrace_t`/`pmtrace_s` сохранены точно:
//! `#[repr(C)]`, порядок и типы полей — как в C. Функций и макросов
//! в оригинале нет, только эти две структуры.
//!
//! Зависимые типы (DEDUP wave1D, canonical re-export из `xtypes`):
//! - [`Vec3`] / [`vec3_t`] — C `vec3_t` (`float[3]`);
//! - [`qboolean`] — C `enum { false, true }` (в C++ это `int`), оба
//!   варианта — 4 байта, поэтому порт как `#[repr(C)]` enum сохраняет
//!   layout (алиас `bool` сжал бы структуру на 3 байта на поле).

#![allow(non_camel_case_types, non_snake_case)]

// DEDUP wave1D: canonical `Vec3{x,y,z:f32}` repr(C) + `vec3_t = Vec3` +
// `qboolean` из xtypes — идентичны локальным (та же форма полей/`new`;
// тот же 4-байтный `#[repr(C)]` enum `False=0`/`True=1`, `Default=False`,
// те же `From<bool>`/`From<qboolean> for bool`). Локальные определения и
// impl'ы удалены, лишних inherent-impl сверх канона нет. `FALSE`/`TRUE` —
// канонические `QFALSE`/`QTRUE` под исходными именами этого заголовка.
pub use xtypes::{Vec3, vec3_t, qboolean, QFALSE as FALSE, QTRUE as TRUE};

/// C: анонимная структура `pmplane_t`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct pmplane_t {
    /// Нормаль поверхности.
    pub normal: vec3_t,
    pub dist: f32,
}

/// C: `typedef struct pmtrace_s pmtrace_t;` / `struct pmtrace_s`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct pmtrace_t {
    /// Если true, plane невалидна.
    pub allsolid: qboolean,
    /// Если true, начальная точка была в сплошной области.
    pub startsolid: qboolean,
    /// Конечная точка в пустом пространстве / в воде.
    pub inopen: qboolean,
    pub inwater: qboolean,
    /// Время пройдено, 1.0 = ничего не задето.
    pub fraction: f32,
    /// Финальная позиция.
    pub endpos: vec3_t,
    /// Нормаль поверхности в точке удара.
    pub plane: pmplane_t,
    /// Entity в точке удара.
    pub ent: i32,
    /// Изменение скорости игрока, вызванное ударом. Только на сервере.
    pub deltavelocity: vec3_t,
    pub hitgroup: i32,
}

/// C: tag-имя структуры `struct pmtrace_s` — алиас [`pmtrace_t`].
pub type pmtrace_s = pmtrace_t;
