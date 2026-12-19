//! Порт `xash3d/engine/client/vox.h` (51 строка) — приватный заголовок
//! sentence/vox-подсистемы (`s_vox.c`).
//!
//! Перенесено точно: 4 `#define`-константы и `#[repr(C)]`-структуры
//! `voxword_t` / `sentence_t` с исходными именами полей, порядком и
//! C-размерами (проверено gcc на x86_64 Linux, см. тесты).
//!
//! Зависимые типы — локально, помечены `integrator: dedup`:
//! - `sfx_t` из `engine/client/sound.h` (`#include "sound.h"` в строке 38,
//!   хотя в C он нужен уже полю `sfx` в `voxword_t` выше) — перенесён
//!   полностью; транзитивно его зависимости `string`/`MAX_STRING` и
//!   `wavdata_t` из `engine/common/common.h`, плюс базовые `byte`/`word`.
//! - `channel_s`/`channel_t` — в самом `vox.h` только forward-declaration
//!   (`typedef struct channel_s channel_t;`, полное определение — в
//!   `sound.h`); здесь непрозрачная заглушка `_private: [u8; 0]` — тип
//!   нужен лишь за указателями в сигнатурах.
//!
//! Функции `VOX_LoadWord`/`VOX_FreeWord` (`void f(channel_t *)`) — только
//! объявления; тела живут в `s_vox.c` и требуют полного `channel_s` и
//! звукового движка. В этот стаб-крейт не портированы (см. NEEDS в
//! SUMMARY.md).

#![allow(non_camel_case_types, non_snake_case)]

use std::os::raw::c_char;

// ---- dep: byte / word (integrator: dedup, из xash3d_types.h/common.h) ----

/// C: `typedef unsigned char byte;`
pub type byte = u8;
/// C: `typedef unsigned short word;`
pub type word = u16;

// ---- dep: MAX_STRING / string (integrator: dedup, из common.h:71,134) ----

/// C: `#define MAX_STRING 256` (generic string).
pub const MAX_STRING: usize = 256;

/// C: `typedef char string[MAX_STRING];`
pub type string = [c_char; MAX_STRING];

// ---- dep: wavdata_t (integrator: dedup, из engine/common/common.h:720) ----
// Нужен только как `sfx_t.cache`; определение — анонимная C-структура,
// поэтому полевое имя совпадает с typedef.

/// C: `typedef struct { word rate; byte width; byte channels;
/// int loopStart; int samples; uint type; uint flags; byte *buffer;
/// size_t size; } wavdata_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct wavdata_t {
    /// Num samples per second (e.g. 11025 - 11 khz).
    pub rate: word,
    /// Resolution - bum bits divided by 8 (8 bit is 1, 16 bit is 2).
    pub width: byte,
    /// Num channels (1 - mono, 2 - stereo).
    pub channels: byte,
    /// Offset at this point sound will be looping while playing more than
    /// only once.
    pub loopStart: i32,
    /// Total samplecount in wav.
    pub samples: i32,
    /// Compression type. (Поле `type` — ключевое слово Rust: `r#type`.)
    pub r#type: u32,
    /// Misc sound flags.
    pub flags: u32,
    /// Sound buffer (nullable).
    pub buffer: *mut byte,
    /// For bounds checking.
    pub size: usize,
}

// ---- dep: sfx_t (integrator: dedup, из engine/client/sound.h:97) ----

/// C: `typedef struct sfx_s { string name; wavdata_t *cache;
/// int touchFrame; uint hashValue; struct sfx_s *hashNext; } sfx_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct sfx_s {
    /// Sound name (`string`, MAX_STRING байт).
    pub name: string,
    /// Кэш загруженного wav (nullable).
    pub cache: *mut wavdata_t,
    pub touchFrame: i32,
    pub hashValue: u32,
    /// Next in hash chain (nullable).
    pub hashNext: *mut sfx_s,
}

/// C: `sfx_t`
pub type sfx_t = sfx_s;

// Ручной Default: `[c_char; 256]` не реализует `Default` в std.
impl Default for sfx_s {
    fn default() -> Self {
        sfx_s {
            name: [0; MAX_STRING],
            cache: std::ptr::null_mut(),
            touchFrame: 0,
            hashValue: 0,
            hashNext: std::ptr::null_mut(),
        }
    }
}

// ---- consts (vox.h:19-22) ----

/// C: `#define CVOXWORDMAX 64`
pub const CVOXWORDMAX: i32 = 64;
/// C: `#define CVOXZEROSCANMAX 255` — scan up to this many samples for next
/// zero crossing.
pub const CVOXZEROSCANMAX: i32 = 255;
/// C: `#define MAX_SENTENCES 2048`
pub const MAX_SENTENCES: i32 = 2048;
/// C: `#define SENTENCE_INDEX -99999` — unique sentence index.
pub const SENTENCE_INDEX: i32 = -99999;

// ---- voxword_t (vox.h:25) ----

/// C: `typedef struct voxword_s { ... } voxword_t;` — параметры одного
/// слова предложения: громкость/питч и границы во времени волны.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct voxword_s {
    /// Increase percent, ie: 125 = 125% increase.
    pub volume: i32,
    /// Pitch shift up percent.
    pub pitch: i32,
    /// Offset start of wave percent.
    pub start: i32,
    /// Offset end of wave percent.
    pub end: i32,
    /// End of wave after being trimmed to `end`.
    pub cbtrim: i32,
    /// 1 if this word was already in cache before sentence referenced it.
    pub fKeepCached: i32,
    /// If pitch shifting, this is position into wav * 256.
    pub samplefrac: i32,
    /// % of wave to skip during playback (causes no pitch shift).
    pub timecompress: i32,
    /// Name and cache pointer (nullable, `sfx_t *`).
    pub sfx: *mut sfx_t,
}

/// C: `voxword_t`
pub type voxword_t = voxword_s;

// ---- sentence_t (vox.h:40) ----

/// C: `typedef struct { char *pName; float length; } sentence_t;`
/// (анонимная структура — имя совпадает с typedef).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct sentence_t {
    /// Имя файла предложения (nullable, `char *`).
    pub pName: *mut c_char,
    pub length: f32,
}

// ---- channel_s / channel_t (vox.h:46, forward declaration) ----

/// C: `typedef struct channel_s channel_t;` — в `vox.h` только
/// forward-declaration; полное определение — в `sound.h`
/// (integrator: dedup: заменить настоящим `channel_s`, здесь тип
/// существует только за указателями).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct channel_s {
    pub _private: [u8; 0],
}

/// C: `channel_t`
pub type channel_t = channel_s;

// Функции из vox.h:48-49 (`VOX_LoadWord`/`VOX_FreeWord`) здесь не
// портированы намеренно: это объявления, тела — в `s_vox.c`, им нужен
// полный `channel_s` и звуковой движок (см. SUMMARY.md, NEEDS).

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{align_of, offset_of, size_of};
    use std::ptr;

    #[test]
    fn consts_match_c() {
        assert_eq!(CVOXWORDMAX, 64);
        assert_eq!(CVOXZEROSCANMAX, 255);
        assert_eq!(MAX_SENTENCES, 2048);
        assert_eq!(SENTENCE_INDEX, -99999);
    }

    #[test]
    fn sizes_match_c() {
        // Сверено с C-компиляцией (gcc, x86_64 Linux).
        assert_eq!(size_of::<wavdata_t>(), 40);
        assert_eq!(align_of::<wavdata_t>(), 8);
        assert_eq!(size_of::<sfx_t>(), 280);
        assert_eq!(align_of::<sfx_t>(), 8);
        assert_eq!(size_of::<voxword_t>(), 40);
        assert_eq!(align_of::<voxword_t>(), 8);
        assert_eq!(size_of::<sentence_t>(), 16);
        assert_eq!(align_of::<sentence_t>(), 8);
        assert_eq!(size_of::<channel_t>(), 0);
    }

    #[test]
    fn offsets_match_c() {
        assert_eq!(offset_of!(voxword_t, volume), 0);
        assert_eq!(offset_of!(voxword_t, pitch), 4);
        assert_eq!(offset_of!(voxword_t, start), 8);
        assert_eq!(offset_of!(voxword_t, end), 12);
        assert_eq!(offset_of!(voxword_t, cbtrim), 16);
        assert_eq!(offset_of!(voxword_t, fKeepCached), 20);
        assert_eq!(offset_of!(voxword_t, samplefrac), 24);
        assert_eq!(offset_of!(voxword_t, timecompress), 28);
        assert_eq!(offset_of!(voxword_t, sfx), 32);

        assert_eq!(offset_of!(sentence_t, pName), 0);
        assert_eq!(offset_of!(sentence_t, length), 8);

        // dep-типы (dedup): тоже сверено с C.
        assert_eq!(offset_of!(sfx_t, name), 0);
        assert_eq!(offset_of!(sfx_t, cache), 256);
        assert_eq!(offset_of!(sfx_t, touchFrame), 264);
        assert_eq!(offset_of!(sfx_t, hashValue), 268);
        assert_eq!(offset_of!(sfx_t, hashNext), 272);
        assert_eq!(offset_of!(wavdata_t, rate), 0);
        assert_eq!(offset_of!(wavdata_t, width), 2);
        assert_eq!(offset_of!(wavdata_t, loopStart), 4);
        assert_eq!(offset_of!(wavdata_t, buffer), 24);
        assert_eq!(offset_of!(wavdata_t, size), 32);
    }

    #[test]
    fn defaults_are_zeroed() {
        let w = voxword_t::default();
        assert_eq!(
            (w.volume, w.pitch, w.start, w.end, w.cbtrim, w.fKeepCached, w.samplefrac, w.timecompress),
            (0, 0, 0, 0, 0, 0, 0, 0)
        );
        assert!(w.sfx.is_null());

        let s = sentence_t::default();
        assert!(s.pName.is_null());
        assert_eq!(s.length, 0.0);

        let sfx = sfx_t::default();
        assert!(sfx.name.iter().all(|&c| c == 0));
        assert!(sfx.cache.is_null() && sfx.hashNext.is_null());
    }

    #[test]
    fn voxword_and_sentence_roundtrip() {
        let mut sfx = sfx_t::default();
        for (i, &b) in b"0927".iter().enumerate() {
            sfx.name[i] = b as c_char;
        }
        sfx.touchFrame = 42;

        let mut w = voxword_t::default();
        w.volume = 125;
        w.pitch = 110;
        w.start = 10;
        w.end = 90;
        w.cbtrim = 12345;
        w.fKeepCached = 1;
        w.samplefrac = 256;
        w.timecompress = 20;
        w.sfx = &mut sfx;
        assert_eq!(w.volume, 125);
        assert_eq!(unsafe { (*w.sfx).touchFrame }, 42);
        assert_eq!(unsafe { (*w.sfx).name[0] }, b'0' as c_char);

        let name = b"test.wav\0";
        let mut sent = sentence_t::default();
        sent.pName = name.as_ptr() as *mut c_char;
        sent.length = 1.5;
        assert_eq!(sent.pName, name.as_ptr() as *mut c_char);
        assert_eq!(sent.length, 1.5);
        assert!(!sent.pName.is_null() && !ptr::eq(sent.pName, ptr::null::<c_char>()));
    }
}
