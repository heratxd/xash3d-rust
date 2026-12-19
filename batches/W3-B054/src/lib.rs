//! Порт `xash3d/engine/common/soundlib/libmpg/fmt123.h` (44 строки) —
//! компактный `mpg123`: размеры таблиц форматов и enum кодировок звука.
//!
//! В файле нет ни структур, ни функций/inline: только два `#define` и
//! `enum mpg123_enc_enum`. Всё перечисленное ниже — 1:1 из C; единственное
//! добавление — Rust-конверсия enum <-> `i32` (`ALL`/`to_i32`/`from_i32`),
//! нужная интегратору, помечена как удобство, а не как C-код.
//!
//! Значения кодировок в C — битовые маски, которыми пользуются как
//! `int`: `mpg123_format(mh, rate, channels, int encodings)` (mpg123.h),
//! поле `dec_enc` (`int`), `switch` по `MPG123_ENC_*` (format.c).
//! Поэтому первичный API — свободные константы `MPG123_ENC_*: i32`
//! (андерлайн-типы C enum — `int`), а enum — `#[repr(i32)]`-тип с теми же
//! значениями для мест, где нужен именно тип.

#![allow(non_camel_case_types)]

/// `MPG123_RATES` (fmt123.h:19): число частот дискретизации в таблице
/// `my_rates` (format.c); размерность `audio_caps[][MPG123_RATES+1][]`
/// (frame.h). В C — нетипизированный макрос, здесь `usize` (размерность
/// массивов).
pub const MPG123_RATES: usize = 9;

/// `MPG123_ENCODINGS` (fmt123.h:20): число кодировок в таблице
/// `my_encodings` (format.c: `MPG123_ENC_SIGNED_16`, `MPG123_ENC_UNSIGNED_16`).
pub const MPG123_ENCODINGS: usize = 2;

/// `MPG123_ENC_8` (fmt123.h:25): `0000 0000 0000 1111` — некая 8-битная
/// целая кодировка (маска младшего ниббла).
pub const MPG123_ENC_8: i32 = 0x00f;
/// `MPG123_ENC_16` (fmt123.h:27): `0000 0000 0100 0000` — некая 16-битная
/// целая кодировка.
pub const MPG123_ENC_16: i32 = 0x040;
/// `MPG123_ENC_SIGNED` (fmt123.h:29): `0000 0000 1000 0000` — знаковая
/// целая кодировка.
pub const MPG123_ENC_SIGNED: i32 = 0x080;
/// `MPG123_ENC_SIGNED_16` (fmt123.h:31): `MPG123_ENC_16|MPG123_ENC_SIGNED|0x10`
/// — знаковая 16-битная (`0x0d0`).
pub const MPG123_ENC_SIGNED_16: i32 = MPG123_ENC_16 | MPG123_ENC_SIGNED | 0x10;
/// `MPG123_ENC_UNSIGNED_16` (fmt123.h:33): `MPG123_ENC_16|0x20` —
/// беззнаковая 16-битная (`0x060`).
pub const MPG123_ENC_UNSIGNED_16: i32 = MPG123_ENC_16 | 0x20;
/// `MPG123_ENC_UNSIGNED_8` (fmt123.h:35): `0000 0000 0000 0001` —
/// беззнаковая 8-битная.
pub const MPG123_ENC_UNSIGNED_8: i32 = 0x01;
/// `MPG123_ENC_SIGNED_8` (fmt123.h:37): `MPG123_ENC_SIGNED|0x02` —
/// знаковая 8-битная (`0x082`).
pub const MPG123_ENC_SIGNED_8: i32 = MPG123_ENC_SIGNED | 0x02;
/// `MPG123_ENC_ULAW_8` (fmt123.h:39): `0000 0000 0000 0100` — ulaw 8 бит.
pub const MPG123_ENC_ULAW_8: i32 = 0x04;
/// `MPG123_ENC_ALAW_8` (fmt123.h:41): `0000 0000 0000 1000` — alaw 8 бит.
pub const MPG123_ENC_ALAW_8: i32 = 0x08;

/// `enum mpg123_enc_enum` (fmt123.h:22-42), `#[repr(i32)]` — под C `int`.
/// Варианты носят те же имена, что и константы выше; дискриминанты
/// составных значений раскрыты в литералы (комментарии-формулы — из C).
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(non_camel_case_types)]
pub enum Mpg123EncEnum {
    /// `MPG123_ENC_8 = 0x00f`
    MPG123_ENC_8 = 0x00f,
    /// `MPG123_ENC_16 = 0x040`
    MPG123_ENC_16 = 0x040,
    /// `MPG123_ENC_SIGNED = 0x080`
    MPG123_ENC_SIGNED = 0x080,
    /// `MPG123_ENC_SIGNED_16 = (MPG123_ENC_16|MPG123_ENC_SIGNED|0x10)` = `0x0d0`
    MPG123_ENC_SIGNED_16 = 0x0d0,
    /// `MPG123_ENC_UNSIGNED_16 = (MPG123_ENC_16|0x20)` = `0x060`
    MPG123_ENC_UNSIGNED_16 = 0x060,
    /// `MPG123_ENC_UNSIGNED_8 = 0x01`
    MPG123_ENC_UNSIGNED_8 = 0x01,
    /// `MPG123_ENC_SIGNED_8 = (MPG123_ENC_SIGNED|0x02)` = `0x082`
    MPG123_ENC_SIGNED_8 = 0x082,
    /// `MPG123_ENC_ULAW_8 = 0x04`
    MPG123_ENC_ULAW_8 = 0x04,
    /// `MPG123_ENC_ALAW_8 = 0x08`
    MPG123_ENC_ALAW_8 = 0x08,
}

/// Точное C-имя типа `mpg123_enc_enum` (dedup: при интеграции — он и есть).
pub type mpg123_enc_enum = Mpg123EncEnum;

impl Mpg123EncEnum {
    /// Все 9 вариантов в порядке объявления в C.
    pub const ALL: [Self; 9] = [
        Self::MPG123_ENC_8,
        Self::MPG123_ENC_16,
        Self::MPG123_ENC_SIGNED,
        Self::MPG123_ENC_SIGNED_16,
        Self::MPG123_ENC_UNSIGNED_16,
        Self::MPG123_ENC_UNSIGNED_8,
        Self::MPG123_ENC_SIGNED_8,
        Self::MPG123_ENC_ULAW_8,
        Self::MPG123_ENC_ALAW_8,
    ];

    /// Значение варианта как C `int` (эквивалент свободной константы
    /// `MPG123_ENC_*`). Rust-удобство, в C такого нет.
    pub const fn to_i32(self) -> i32 {
        self as i32
    }

    /// Обратное преобразование из C-маски/`int` (`dec_enc`,
    /// аргумент `mpg123_format`). `None` — значения нет среди 9 вариантов
    /// (в C такое значение просто не попадало ни в один `case`).
    /// Rust-удобство, в C такого нет.
    pub fn from_i32(value: i32) -> Option<Self> {
        match value {
            MPG123_ENC_8 => Some(Self::MPG123_ENC_8),
            MPG123_ENC_16 => Some(Self::MPG123_ENC_16),
            MPG123_ENC_SIGNED => Some(Self::MPG123_ENC_SIGNED),
            MPG123_ENC_SIGNED_16 => Some(Self::MPG123_ENC_SIGNED_16),
            MPG123_ENC_UNSIGNED_16 => Some(Self::MPG123_ENC_UNSIGNED_16),
            MPG123_ENC_UNSIGNED_8 => Some(Self::MPG123_ENC_UNSIGNED_8),
            MPG123_ENC_SIGNED_8 => Some(Self::MPG123_ENC_SIGNED_8),
            MPG123_ENC_ULAW_8 => Some(Self::MPG123_ENC_ULAW_8),
            MPG123_ENC_ALAW_8 => Some(Self::MPG123_ENC_ALAW_8),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_sizes() {
        assert_eq!(MPG123_RATES, 9);
        assert_eq!(MPG123_ENCODINGS, 2);
    }

    #[test]
    fn encoding_values_exact() {
        assert_eq!(MPG123_ENC_8, 0x00f);
        assert_eq!(MPG123_ENC_16, 0x040);
        assert_eq!(MPG123_ENC_SIGNED, 0x080);
        assert_eq!(MPG123_ENC_UNSIGNED_8, 0x01);
        assert_eq!(MPG123_ENC_ULAW_8, 0x04);
        assert_eq!(MPG123_ENC_ALAW_8, 0x08);
        // составные — ровно C-формулы
        assert_eq!(MPG123_ENC_SIGNED_16, 0x0d0);
        assert_eq!(MPG123_ENC_SIGNED_16, MPG123_ENC_16 | MPG123_ENC_SIGNED | 0x10);
        assert_eq!(MPG123_ENC_UNSIGNED_16, 0x060);
        assert_eq!(MPG123_ENC_UNSIGNED_16, MPG123_ENC_16 | 0x20);
        assert_eq!(MPG123_ENC_SIGNED_8, 0x082);
        assert_eq!(MPG123_ENC_SIGNED_8, MPG123_ENC_SIGNED | 0x02);
    }

    #[test]
    fn enum_matches_free_consts_and_is_i32_sized() {
        assert_eq!(core::mem::size_of::<Mpg123EncEnum>(), core::mem::size_of::<i32>());
        assert_eq!(Mpg123EncEnum::ALL.len(), 9);
        let consts = [
            MPG123_ENC_8,
            MPG123_ENC_16,
            MPG123_ENC_SIGNED,
            MPG123_ENC_SIGNED_16,
            MPG123_ENC_UNSIGNED_16,
            MPG123_ENC_UNSIGNED_8,
            MPG123_ENC_SIGNED_8,
            MPG123_ENC_ULAW_8,
            MPG123_ENC_ALAW_8,
        ];
        for (enc, expected) in Mpg123EncEnum::ALL.iter().zip(consts) {
            assert_eq!(enc.to_i32(), expected);
            assert_eq!(*enc as i32, expected);
            assert_eq!(Mpg123EncEnum::from_i32(expected), Some(*enc));
        }
        // все 9 значений различны
        let mut sorted = consts;
        sorted.sort_unstable();
        assert!(sorted.windows(2).all(|w| w[0] != w[1]));
    }

    #[test]
    fn from_i32_unknown_is_none() {
        assert_eq!(Mpg123EncEnum::from_i32(0), None);
        assert_eq!(Mpg123EncEnum::from_i32(0x100), None);
        assert_eq!(Mpg123EncEnum::from_i32(-1), None);
    }
}
