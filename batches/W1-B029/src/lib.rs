//! Порт `xash3d/common/screenfade.h` в standalone-крейт.
//!
//! В исходнике одна структура `screenfade_t` (тег `screenfade_s`):
//! `#[repr(C)]`, поля в исходном порядке, с исходными именами и типами.
//! Макросов и функций в C нет, include guard не портируется.
//!
//! Внимание: в C fade-цвет — не массив, а четыре отдельных поля
//! `fader`, `fadeg`, `fadeb`, `fadealpha` (тип `byte`). Они сохранены
//! как есть; массивный вид даёт аксессор [`screenfade_s::rgba`].
//!
//! integrator: dedup — локальный алиас [`byte`] (`u8`) при интеграции
//! заменить общим типом основного крейта.

#![allow(non_camel_case_types, non_snake_case)]

/// integrator: dedup — C: `typedef unsigned char byte;` (в этом заголовке
/// не определяется, приходит из общих заголовков Xash3D).
pub type byte = u8;

/// C: `typedef struct screenfade_s { ... } screenfade_t;`
///
/// Порядок и типы полей — точно как в C:
/// 4× `float`, 4× `byte` (fade-цвет), `int` fadeFlags.
/// Layout (Linux, любая разрядность): size 24, align 4;
/// offsets `fadeSpeed=0, fadeEnd=4, fadeTotalEnd=8, fadeReset=12,
/// fader=16, fadeg=17, fadeb=18, fadealpha=19, fadeFlags=20`.
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct screenfade_s {
    /// How fast to fade (tics / second) (+ fade in, - fade out)
    pub fadeSpeed: f32,
    /// When the fading hits maximum
    pub fadeEnd: f32,
    /// Total End Time of the fade (used for FFADE_OUT)
    pub fadeTotalEnd: f32,
    /// When to reset to not fading (for fadeout and hold)
    pub fadeReset: f32,
    /// Fade color, red component
    pub fader: byte,
    /// Fade color, green component
    pub fadeg: byte,
    /// Fade color, blue component
    pub fadeb: byte,
    /// Fade color, alpha component
    pub fadealpha: byte,
    /// Fading flags
    pub fadeFlags: i32,
}

/// C: `screenfade_t` — алиас структуры с тегом `screenfade_s`.
pub type screenfade_t = screenfade_s;

impl screenfade_s {
    /// Создать фейд со всеми полями (аргументы — в C-порядке полей).
    pub const fn new(
        fadeSpeed: f32,
        fadeEnd: f32,
        fadeTotalEnd: f32,
        fadeReset: f32,
        fader: byte,
        fadeg: byte,
        fadeb: byte,
        fadealpha: byte,
        fadeFlags: i32,
    ) -> Self {
        Self {
            fadeSpeed,
            fadeEnd,
            fadeTotalEnd,
            fadeReset,
            fader,
            fadeg,
            fadeb,
            fadealpha,
            fadeFlags,
        }
    }

    /// Fade-цвет как фиксированный массив `[r, g, b, a]` —
    /// массивный вид четырёх отдельных C-полей `fader..fadealpha`
    /// (в C поля-массива нет).
    pub const fn rgba(&self) -> [byte; 4] {
        [self.fader, self.fadeg, self.fadeb, self.fadealpha]
    }

    /// Записать fade-цвет из массива `[r, g, b, a]` в C-поля.
    pub const fn set_rgba(&mut self, rgba: [byte; 4]) {
        self.fader = rgba[0];
        self.fadeg = rgba[1];
        self.fadeb = rgba[2];
        self.fadealpha = rgba[3];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{align_of, offset_of, size_of};

    #[test]
    fn layout_matches_c() {
        assert_eq!(size_of::<screenfade_s>(), 24);
        assert_eq!(size_of::<screenfade_t>(), 24);
        assert_eq!(align_of::<screenfade_s>(), 4);
        assert_eq!(offset_of!(screenfade_s, fadeSpeed), 0);
        assert_eq!(offset_of!(screenfade_s, fadeEnd), 4);
        assert_eq!(offset_of!(screenfade_s, fadeTotalEnd), 8);
        assert_eq!(offset_of!(screenfade_s, fadeReset), 12);
        assert_eq!(offset_of!(screenfade_s, fader), 16);
        assert_eq!(offset_of!(screenfade_s, fadeg), 17);
        assert_eq!(offset_of!(screenfade_s, fadeb), 18);
        assert_eq!(offset_of!(screenfade_s, fadealpha), 19);
        assert_eq!(offset_of!(screenfade_s, fadeFlags), 20);
    }

    #[test]
    fn default_is_zero() {
        let s = screenfade_t::default();
        assert_eq!(s.fadeSpeed, 0.0);
        assert_eq!(s.fadeEnd, 0.0);
        assert_eq!(s.fadeTotalEnd, 0.0);
        assert_eq!(s.fadeReset, 0.0);
        assert_eq!(s.rgba(), [0, 0, 0, 0]);
        assert_eq!(s.fadeFlags, 0);
    }
}
