//! Порт `xash3d/common/dlight.h` (31 строка) — динамический свет `dlight_t`.
//!
//! В C это единственная структура `dlight_s` / `dlight_t`; констант,
//! макросов и функций в файле нет (только include guard `DLIGHT_H`,
//! не портируется). Поля, порядок и типы сохранены 1:1, `#[repr(C)]`.
//!
//! Зависимые типы из других заголовков — локально и минимально,
//! помечены `dedup` (интегратор свернёт их в общие типы скелета):
//! - `vec3_t` (`xash3d_types.h` / `mathlib.h`: `vec_t vec3_t[3]`, `vec_t = f32`)
//!   — DEDUP wave1: канонический [`Vec3`] из `xtypes` (layout: 12 байт, align 4).
//! - `color24` (`const.h`: анонимная структура `{ byte r, g, b; }`,
//!   `byte = unsigned char`) — локальная структура [`color24`], `byte = u8`.
//! - `qboolean` (`xash3d_types.h`: C — `enum { false, true }`, 4 байта; C++ — `int`)
//!   — локальный `#[repr(C)]` enum [`qboolean`] (`False = 0`, `True = 1`, 4 байта),
//!   чтобы layout `dlight_t` совпадал с C точно (алиас `bool` ужался бы до 1 байта).

#![allow(non_camel_case_types, non_snake_case)]

// ---- dedup: xash3d_types.h / vec3_t (DEDUP wave1: canonical `xtypes`) ----
// Identical shape: `byte=u8`; `qboolean` repr(C) enum False=0/True=1 (4B)
// with From<bool>/From<qboolean> for bool in xtypes; `Vec3{x,y,z:f32}`
// repr(C) + `vec3_t = Vec3`. Canonical names for the enum variants are
// QFALSE/QTRUE; FALSE/TRUE kept below as aliases so public API is unchanged.
// Canonical Vec3 has no `new()`/`From<[f32;3]>` (orphan rule bars adding
// them downstream); test references use struct literals / components.
pub use xtypes::{byte, qboolean, Vec3, vec3_t};

/// C enum variant `false` (0).
pub const FALSE: qboolean = xtypes::QFALSE;
/// C enum variant `true` (1).
pub const TRUE: qboolean = xtypes::QTRUE;

// ---- dedup: color24 (const.h) — KEPT LOCAL (see SUMMARY) ----
// Canonical xtypes `color24 = [u8; 3]` (array) differs semantically from
// this C struct `{ byte r, g, b; }`: code/tests use `.r/.g/.b` fields and
// struct literals, which an array alias cannot provide. Kept local.

/// C: `typedef struct { byte r, g, b; } color24;` (dedup)
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct color24 {
    pub r: byte,
    pub g: byte,
    pub b: byte,
}

// ---- dlight.h ----

/// C: `typedef struct dlight_s { ... } dlight_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct dlight_s {
    /// C: `vec3_t origin;`
    pub origin: vec3_t,
    /// C: `float radius;`
    pub radius: f32,
    /// C: `color24 color;`
    pub color: color24,
    /// C: `float die;` — stop lighting after this time
    pub die: f32,
    /// C: `float decay;` — drop this each second
    pub decay: f32,
    /// C: `float minlight;` — don't add when contributing less
    pub minlight: f32,
    /// C: `int key;`
    pub key: i32,
    /// C: `qboolean dark;` — subtracts light instead of adding
    pub dark: qboolean,
}

/// C: `dlight_t` — алиас на `dlight_s`.
pub type dlight_t = dlight_s;
