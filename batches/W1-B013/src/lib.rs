//! Порт `xash3d/common/event_api.h` (54 строки) — event API.
//!
//! Оригинал: одна константа `EVENT_API_VERSION` и одна структура
//! `event_api_s` / `event_api_t` — `version` + 26 указателей на
//! C-функции (21 из Valve-оригинала + 5 в секции «Xash3D extension»).
//!
//! Соответствие C → Rust:
//! - `int` → [`c_int`], `float` → [`c_float`],
//!   `unsigned short` → [`c_ushort`], `const char *` → `*const c_char`,
//!   `float *` → `*mut c_float` (в C не `const`);
//! - каждый function-pointer → `Option<unsafe extern "C" fn(...)>`
//!   (в C nullable-указатель; `Option` сохраняет размер указателя
//!   и делает отсутствие колбэка явным `None`).
//!
//! # SAFETY
//! Все поля-колбэки — `unsafe extern "C" fn`. Вызывающий обязан:
//! - проверять `Some(...)` перед вызовом (в C — non-null проверка);
//! - передавать валидные C-строки (`*const c_char`), не-null векторы
//!   (`*mut c_float`, где в C не `const`), живые `pmtrace_s`/`physent_s`/
//!   `edict_s`/`msurface_s` на время вызова;
//! - вызываемая сторона обязана соблюдать C ABI и не хранить
//!   переданные указатели дольше вызова, если C-сторона этого не делает.
//!
//! Dep-типы (`pmtrace_s`, `physent_s`, `edict_s`, `msurface_s`) нужны
//! только за указателями, поэтому здесь — локальные минимальные
//! opaque-заглушки, помеченные `integrator: dedup` (полные определения
//! живут в их владельческих заголовках).

#![allow(non_camel_case_types, non_snake_case)]

use std::os::raw::{c_char, c_float, c_int, c_ushort};

/// C: `#define EVENT_API_VERSION 1`
pub const EVENT_API_VERSION: c_int = 1;

// ---- opaque pointer-only stubs (integrator: dedup) ----

macro_rules! opaque {
    ($name:ident, $c:literal) => {
        #[doc = concat!("Opaque placeholder for C `", $c, "` (integrator: dedup).")]
        #[repr(C)]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
        pub struct $name {
            pub _private: [u8; 0],
        }
    };
}

opaque!(pmtrace_s, "struct pmtrace_s");
opaque!(physent_s, "struct physent_s");
opaque!(edict_s, "struct edict_s");
opaque!(msurface_s, "struct msurface_s");

/// C-typedef aliases used by owning headers (integrator: dedup).
pub type pmtrace_t = pmtrace_s;
/// C-typedef alias (integrator: dedup).
pub type physent_t = physent_s;
/// C-typedef alias (integrator: dedup).
pub type edict_t = edict_s;
/// C-typedef alias (integrator: dedup).
pub type msurface_t = msurface_s;

/// Original C: `typedef struct event_api_s { ... } event_api_t;`
///
/// Порядок, типы и const-ness полей сохранены точно как в C,
/// включая nested-callback `pfnIgnore` в `EV_PlayerTraceExt`.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct event_api_t {
    pub version: c_int,
    pub EV_PlaySound: Option<
        unsafe extern "C" fn(
            c_int,
            *mut c_float,
            c_int,
            *const c_char,
            c_float,
            c_float,
            c_int,
            c_int,
            c_int,
        ),
    >,
    pub EV_StopSound:
        Option<unsafe extern "C" fn(c_int, c_int, *const c_char)>,
    pub EV_FindModelIndex:
        Option<unsafe extern "C" fn(*const c_char) -> c_int>,
    pub EV_IsLocal: Option<unsafe extern "C" fn(c_int) -> c_int>,
    pub EV_LocalPlayerDucking: Option<unsafe extern "C" fn() -> c_int>,
    pub EV_LocalPlayerViewheight:
        Option<unsafe extern "C" fn(*mut c_float)>,
    pub EV_LocalPlayerBounds:
        Option<unsafe extern "C" fn(c_int, *mut c_float, *mut c_float)>,
    pub EV_IndexFromTrace:
        Option<unsafe extern "C" fn(*mut pmtrace_s) -> c_int>,
    pub EV_GetPhysent:
        Option<unsafe extern "C" fn(c_int) -> *mut physent_s>,
    pub EV_SetUpPlayerPrediction:
        Option<unsafe extern "C" fn(c_int, c_int)>,
    pub EV_PushPMStates: Option<unsafe extern "C" fn()>,
    pub EV_PopPMStates: Option<unsafe extern "C" fn()>,
    pub EV_SetSolidPlayers: Option<unsafe extern "C" fn(c_int)>,
    pub EV_SetTraceHull: Option<unsafe extern "C" fn(c_int)>,
    pub EV_PlayerTrace: Option<
        unsafe extern "C" fn(
            *mut c_float,
            *mut c_float,
            c_int,
            c_int,
            *mut pmtrace_s,
        ),
    >,
    pub EV_WeaponAnimation: Option<unsafe extern "C" fn(c_int, c_int)>,
    pub EV_PrecacheEvent:
        Option<unsafe extern "C" fn(c_int, *const c_char) -> c_ushort>,
    pub EV_PlaybackEvent: Option<
        unsafe extern "C" fn(
            c_int,
            *const edict_s,
            c_ushort,
            c_float,
            *mut c_float,
            *mut c_float,
            c_float,
            c_float,
            c_int,
            c_int,
            c_int,
            c_int,
        ),
    >,
    pub EV_TraceTexture: Option<
        unsafe extern "C" fn(c_int, *mut c_float, *mut c_float) -> *const c_char,
    >,
    pub EV_StopAllSounds: Option<unsafe extern "C" fn(c_int, c_int)>,
    pub EV_KillEvents:
        Option<unsafe extern "C" fn(c_int, *const c_char)>,

    // Xash3D extension
    pub EV_IndexForEvent:
        Option<unsafe extern "C" fn(*const c_char) -> c_ushort>,
    pub EV_EventForIndex:
        Option<unsafe extern "C" fn(c_ushort) -> *const c_char>,
    pub EV_PlayerTraceExt: Option<
        unsafe extern "C" fn(
            *mut c_float,
            *mut c_float,
            c_int,
            Option<unsafe extern "C" fn(*mut physent_s) -> c_int>,
            *mut pmtrace_s,
        ),
    >,
    pub EV_SoundForIndex:
        Option<unsafe extern "C" fn(c_int) -> *const c_char>,
    pub EV_TraceSurface: Option<
        unsafe extern "C" fn(c_int, *mut c_float, *mut c_float) -> *mut msurface_s,
    >,
}

/// C: `struct event_api_s` — tag-name alias of [`event_api_t`].
pub type event_api_s = event_api_t;
