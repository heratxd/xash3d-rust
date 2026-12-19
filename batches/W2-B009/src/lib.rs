//! Порт `xash3d/engine/shake.h` (51 строка) — screen shake / fade, standalone.
//!
//! Заголовок описывает wire-структуры сетевых сообщений `ScreenShake` и
//! `ScreenFade`, константы флагов `FFADE_*` для `ScreenFade.fadeFlags` и
//! `extern int`-глобалы `gmsgShake` / `gmsgFade` (id пользовательских
//! сообщений). Функций и макросов-функций в оригинале нет; FIXED-декодинг
//! wire-полей живёт в `cl_parse.c` (`CL_ParseScreenShake` /
//! `CL_ParseScreenFade`), сюда не перенесён.
//!
//! Зависимости:
//! - `byte` из `xash3d/common/xash3d_types.h` (`typedef unsigned char byte;`)
//!   — локальный алиас `u8`, помечен `integrator: dedup`.
//! - `Vec3` / `vec3_t` в заголовке не встречается — не нужен.

#![allow(non_camel_case_types, non_snake_case, non_upper_case_globals)]

// ---- from xash3d_types.h (integrator: dedup with types.rs) ----
/// integrator: dedup with types.rs — C: `typedef unsigned char byte;`
pub type byte = u8;

// ---- ScreenShake (screen shake) ----

/// C: `extern int gmsgShake;` — id user-message «ScreenShake» (zero-init).
/// integrator: dedup/решить владение (в main-crate это может быть не static mut).
pub static mut gmsgShake: i32 = 0;

/// C: `typedef struct { unsigned short amplitude; unsigned short duration;
/// unsigned short frequency; } ScreenShake;` — отправляется по сети.
///
/// Layout (gcc, Linux x86_64): size 6, align 2; offsets
/// `amplitude`=0, `duration`=2, `frequency`=4.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct ScreenShake {
    /// FIXED 4.12 amount of shake
    pub amplitude: u16,
    /// FIXED 4.12 seconds duration
    pub duration: u16,
    /// FIXED 8.8 noise frequency (low frequency is a jerk, high frequency is a rumble)
    pub frequency: u16,
}

// ---- ScreenFade (fade in/out) ----

/// C: `extern int gmsgFade;` — id user-message «ScreenFade» (zero-init).
/// integrator: dedup/решить владение (в main-crate это может быть не static mut).
pub static mut gmsgFade: i32 = 0;

/// C: `#define FFADE_IN 0x0000` — Just here so we don't pass 0 into the function
pub const FFADE_IN: i16 = 0x0000;
/// C: `#define FFADE_OUT 0x0001` — Fade out (not in)
pub const FFADE_OUT: i16 = 0x0001;
/// C: `#define FFADE_MODULATE 0x0002` — Modulate (don't blend)
pub const FFADE_MODULATE: i16 = 0x0002;
/// C: `#define FFADE_STAYOUT 0x0004` — ignores the duration, stays faded out until new ScreenFade message received
pub const FFADE_STAYOUT: i16 = 0x0004;
/// C: `#define FFADE_LONGFADE 0x0008` — used to indicate the fade can be longer than 16 seconds (added for czero)
pub const FFADE_LONGFADE: i16 = 0x0008;

/// C: `typedef struct { unsigned short duration; unsigned short holdTime;
/// short fadeFlags; byte r, g, b, a; } ScreenFade;` — отправляется по сети.
///
/// Layout (gcc, Linux x86_64): size 10, align 2; offsets
/// `duration`=0, `holdTime`=2, `fadeFlags`=4, `r`=6, `g`=7, `b`=8, `a`=9.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct ScreenFade {
    /// FIXED 4.12 seconds duration
    pub duration: u16,
    /// FIXED 4.12 seconds duration until reset (fade & hold)
    pub holdTime: u16,
    /// flags (`FFADE_*`)
    pub fadeFlags: i16,
    /// fade to color (max alpha)
    pub r: byte,
    /// fade to color (max alpha)
    pub g: byte,
    /// fade to color (max alpha)
    pub b: byte,
    /// fade to color (max alpha)
    pub a: byte,
}
