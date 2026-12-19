//! Порт `xash3d/engine/common/soundlib/soundlib.h` (135 строк) —
//! интерфейс звуковой библиотеки движка (загрузка WAV/MPG, потоковое
//! воспроизведение музыки).
//!
//! PASS 1: только типы, константы и `extern "C"`-декларации.
//! Реализации (`Sound_LoadWAV`, `Stream_*WAV/MPG`, глобалка `sound`)
//! живут в .c-файлах soundlib (другие батчи).
//!
//! Конвенции:
//! - все собственные struct — `#[repr(C)]`, поля/порядок как в C;
//! - типы из соседних заголовков — локальные зеркала в [`deps`], помечены
//!   `dedup`: при слиянии заменить каноническими типами канонических батчей
//!   (xash3d_types.h / common.h / filesystem.h);
//! - колбэки форматов — `Option<unsafe extern "C" fn>` (в C — голый
//!   function pointer): `None` допустим только как отсутствие колбэка,
//!   вызов через `Some` — см. SAFETY у алиасов [`LoadFunc`] и др.

#![allow(non_snake_case, non_camel_case_types, dead_code)]

use std::os::raw::{c_char, c_int, c_short, c_void};

pub mod deps {
    //! Локальные зеркала типов из соседних заголовков (dedup при слиянии).
    use std::os::raw::c_uint;

    /// `byte` (xash3d_types.h: `typedef unsigned char byte`) — dedup.
    pub type Byte = u8;
    /// `qboolean` (xash3d_types.h: C — `enum {false, true}`, C++ — `int`;
    /// в обоих случаях underlying = int = `c_int`). Значения 0/1. — dedup.
    pub type Qboolean = i32;
    /// `false` — dedup.
    pub const QFALSE: Qboolean = 0;
    /// `true` — dedup.
    pub const QTRUE: Qboolean = 1;
    /// `uint` (common.h: `typedef unsigned int uint`) — dedup.
    pub type Uint = c_uint;

    /// `file_t` (common.h: `struct file_s`, полное определение — filesystem.h) —
    /// здесь используется только указатель, поэтому непрозрачно. — dedup.
    #[repr(C)]
    #[derive(Debug)]
    pub struct FileS {
        _private: [u8; 0],
    }
    /// `file_t` — dedup-алиас.
    pub type FileT = FileS;
}

// C-имена типов — алиасы на dedup-типы deps.
pub type byte = deps::Byte;
pub type qboolean = deps::Qboolean;
pub type uint = deps::Uint;
pub type file_t = deps::FileT;

/// `OUTBUF_SIZE` — don't change!
pub const OUTBUF_SIZE: usize = 8192;

// ---------------------------------------------------------------------------
// Колбэки форматов (function pointers из loadwavfmt_t / streamfmt_t)
// ---------------------------------------------------------------------------

/// `qboolean (*loadfunc)(const char *name, const byte *buffer, size_t filesize)`
///
/// SAFETY: вызывающий обязан гарантировать: `name` — валидная
/// NUL-terminated строка (или null, если реализация это допускает),
/// `buffer` валиден на протяжении `filesize` байт (или null при
/// `filesize == 0`), а сама функция соблюдает C-контракт оригинала.
pub type LoadFunc = unsafe extern "C" fn(
    name: *const c_char,
    buffer: *const byte,
    filesize: usize,
) -> qboolean;

/// `stream_t *(*openfunc)(const char *filename)`
///
/// SAFETY: вызывающий обязан передать валидную NUL-terminated строку;
/// возвращённый указатель (если не null) принадлежит вызывающему и
/// должен освобождаться парным `freefunc` того же формата.
pub type StreamOpenFunc =
    unsafe extern "C" fn(filename: *const c_char) -> *mut StreamS;

/// `int (*readfunc)(stream_t *stream, int bytes, void *buffer)`
///
/// SAFETY: вызывающий обязан гарантировать валидность `stream`
/// (не null, жив и принадлежит этому формату) и что `buffer` writable
/// на протяжении `bytes` байт.
pub type StreamReadFunc = unsafe extern "C" fn(
    stream: *mut StreamS,
    bytes: c_int,
    buffer: *mut c_void,
) -> c_int;

/// `int (*setposfunc)(stream_t *stream, int newpos)`
///
/// SAFETY: вызывающий обязан гарантировать валидность `stream`.
pub type StreamSetPosFunc =
    unsafe extern "C" fn(stream: *mut StreamS, newpos: c_int) -> c_int;

/// `int (*getposfunc)(stream_t *stream)`
///
/// SAFETY: вызывающий обязан гарантировать валидность `stream`.
pub type StreamGetPosFunc = unsafe extern "C" fn(stream: *mut StreamS) -> c_int;

/// `void (*freefunc)(stream_t *stream)`
///
/// SAFETY: вызывающий обязан гарантировать, что `stream` валиден
/// (или null, если реализация это допускает) и ещё не освобождён;
/// после вызова указатель использовать нельзя.
pub type StreamFreeFunc = unsafe extern "C" fn(stream: *mut StreamS);

// ---------------------------------------------------------------------------
// Таблицы форматов
// ---------------------------------------------------------------------------

/// `loadwavfmt_t` (`struct loadwavfmt_s`)
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct LoadwavfmtS {
    pub formatstring: *const c_char,
    pub ext: *const c_char,
    /// SAFETY: при вызове `Some`-функции соблюдаются требования [`LoadFunc`].
    pub loadfunc: Option<LoadFunc>,
}
/// `loadwavfmt_t`
pub type loadwavfmt_t = LoadwavfmtS;

/// `streamfmt_t` (`struct streamfmt_s`)
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct StreamfmtS {
    pub formatstring: *const c_char,
    pub ext: *const c_char,
    /// SAFETY: при вызове `Some`-функции соблюдаются требования [`StreamOpenFunc`].
    pub openfunc: Option<StreamOpenFunc>,
    /// SAFETY: при вызове `Some`-функции соблюдаются требования [`StreamReadFunc`].
    pub readfunc: Option<StreamReadFunc>,
    /// SAFETY: при вызове `Some`-функции соблюдаются требования [`StreamSetPosFunc`].
    pub setposfunc: Option<StreamSetPosFunc>,
    /// SAFETY: при вызове `Some`-функции соблюдаются требования [`StreamGetPosFunc`].
    pub getposfunc: Option<StreamGetPosFunc>,
    /// SAFETY: при вызове `Some`-функции соблюдаются требования [`StreamFreeFunc`].
    pub freefunc: Option<StreamFreeFunc>,
}
/// `streamfmt_t`
pub type streamfmt_t = StreamfmtS;

// ---------------------------------------------------------------------------
// Текущее состояние звука и потока
// ---------------------------------------------------------------------------

/// `sndlib_t` (`struct sndlib_s`) — текущее состояние загруженного звука.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SndlibS {
    pub loadformats: *const loadwavfmt_t,
    /// music stream
    pub streamformat: *const streamfmt_t,
    /// sound type
    pub type_: c_int,
    /// num samples per second (e.g. 11025 — 11 khz)
    pub rate: c_int,
    /// resolution — num bits divided by 8 (8 bit is 1, 16 bit is 2)
    pub width: c_int,
    /// num channels (1 — mono, 2 — stereo)
    pub channels: c_int,
    /// start looping from
    pub loopstart: c_int,
    /// total samplecount in sound
    pub samples: uint,
    /// additional sound flags
    pub flags: uint,
    /// sound unpacked size (for bounds checking); C: `size_t`
    pub size: usize,
    /// sound pointer (see sound_type for details)
    pub wav: *mut byte,
    /// for convert operations
    pub tempbuffer: *mut byte,
    pub cmd_flags: c_int,
}
/// `sndlib_t`
pub type sndlib_t = SndlibS;

impl SndlibS {
    /// Нулевое состояние (как статический `sound` при запуске).
    pub const ZERO: Self = Self {
        loadformats: std::ptr::null(),
        streamformat: std::ptr::null(),
        type_: 0,
        rate: 0,
        width: 0,
        channels: 0,
        loopstart: 0,
        samples: 0,
        flags: 0,
        size: 0,
        wav: std::ptr::null_mut(),
        tempbuffer: std::ptr::null_mut(),
        cmd_flags: 0,
    };
}

/// `stream_t` (`struct stream_s`, объявлен в этом же заголовке;
/// в common.h — forward typedef на него же)
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StreamS {
    /// streamformat to operate
    pub format: *const streamfmt_t,
    /// stream file
    pub file: *mut file_t,
    /// resolution — num bits divided by 8 (8 bit is 1, 16 bit is 2)
    pub width: c_int,
    /// stream rate
    pub rate: c_int,
    /// stream channels
    pub channels: c_int,
    /// wavtype
    pub type_: c_int,
    /// total stream size; C: `size_t`
    pub size: usize,
    /// actual track position
    pub pos: c_int,
    /// internal decoder state
    pub ptr: *mut c_void,
    /// mpeg decoder stuff
    pub temp: [c_char; OUTBUF_SIZE],
    /// cached buffer size
    pub buffsize: c_int,
    /// true if position is changed
    pub timejump: qboolean,
}
/// `stream_t`
pub type stream_t = StreamS;

// Вручную: derive(Default) не работает для `[c_char; 8192]` (`[T; N]`: Default только до N=32).
impl Default for StreamS {
    fn default() -> Self {
        Self {
            format: std::ptr::null(),
            file: std::ptr::null_mut(),
            width: 0,
            rate: 0,
            channels: 0,
            type_: 0,
            size: 0,
            pos: 0,
            ptr: std::ptr::null_mut(),
            temp: [0; OUTBUF_SIZE],
            buffsize: 0,
            timejump: deps::QFALSE,
        }
    }
}

// ---------------------------------------------------------------------------
// .WAV sound format
// ---------------------------------------------------------------------------

/// `RIFFHEADER` — little-endian "RIFF" как `int`
/// (`('F'<<24)+('F'<<16)+('I'<<8)+'R'`).
pub const RIFFHEADER: c_int = (b'F' as c_int) << 24 | (b'F' as c_int) << 16 | (b'I' as c_int) << 8 | b'R' as c_int;
/// `WAVEHEADER` — little-endian "WAVE" как `int`
/// (`('E'<<24)+('V'<<16)+('A'<<8)+'W'`).
pub const WAVEHEADER: c_int = (b'E' as c_int) << 24 | (b'V' as c_int) << 16 | (b'A' as c_int) << 8 | b'W' as c_int;
/// `FORMHEADER` — little-endian "fmt " как `int`
/// (`(' '<<24)+('t'<<16)+('m'<<8)+'f'`).
pub const FORMHEADER: c_int = (b' ' as c_int) << 24 | (b't' as c_int) << 16 | (b'm' as c_int) << 8 | b'f' as c_int;
/// `DATAHEADER` — little-endian "data" как `int`
/// (`('a'<<24)+('t'<<16)+('a'<<8)+'d'`).
pub const DATAHEADER: c_int = (b'a' as c_int) << 24 | (b't' as c_int) << 16 | (b'a' as c_int) << 8 | b'd' as c_int;

/// `wavehdr_t` (анонимный struct в заголовке WAV)
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WavehdrT {
    /// 'RIFF'
    pub riff_id: c_int,
    pub rLen: c_int,
    /// 'WAVE'
    pub wave_id: c_int,
    /// 'fmt '
    pub fmt_id: c_int,
    /// varies...
    pub pcm_header_len: c_int,
    pub wFormatTag: c_short,
    /// 1,2 for stereo data is (l,r) pairs
    pub nChannels: c_short,
    pub nSamplesPerSec: c_int,
    pub nAvgBytesPerSec: c_int,
    pub nBlockAlign: c_short,
    pub nBitsPerSample: c_short,
}
/// `wavehdr_t`
pub type wavehdr_t = WavehdrT;

/// `chunkhdr_t` (анонимный struct в заголовке WAV)
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChunkhdrT {
    /// 'data' or 'fact'
    pub data_id: c_int,
    pub dLen: c_int,
}
/// `chunkhdr_t`
pub type chunkhdr_t = ChunkhdrT;

// ---------------------------------------------------------------------------
// extern: глобалка и функции движка
// ---------------------------------------------------------------------------

extern "C" {
    /// `extern sndlib_t sound;` — текущее состояние звука (синглтон движка).
    ///
    /// SAFETY: доступ только при соблюдении C-контракта оригинала
    /// (поля `wav`/`tempbuffer` могут указывать на буферы движка;
    /// не освобождать и не писать мимо размера `size`).
    pub static mut sound: sndlib_t;

    // formats load

    /// `qboolean Sound_LoadWAV(const char *name, const byte *buffer, size_t filesize)`
    ///
    /// SAFETY: `name` — валидная NUL-terminated строка; `buffer` валиден
    /// на протяжении `filesize` байт.
    pub fn Sound_LoadWAV(name: *const c_char, buffer: *const byte, filesize: usize) -> qboolean;
    /// `qboolean Sound_LoadMPG(const char *name, const byte *buffer, size_t filesize)`
    ///
    /// SAFETY: `name` — валидная NUL-terminated строка; `buffer` валиден
    /// на протяжении `filesize` байт.
    pub fn Sound_LoadMPG(name: *const c_char, buffer: *const byte, filesize: usize) -> qboolean;

    // stream operate

    /// `stream_t *Stream_OpenWAV(const char *filename)`
    ///
    /// SAFETY: `filename` — валидная NUL-terminated строка; возвращённый
    /// поток (если не null) освобождается через [`Stream_FreeWAV`].
    pub fn Stream_OpenWAV(filename: *const c_char) -> *mut stream_t;
    /// `int Stream_ReadWAV(stream_t *stream, int bytes, void *buffer)`
    ///
    /// SAFETY: `stream` валиден; `buffer` writable на протяжении `bytes` байт.
    pub fn Stream_ReadWAV(stream: *mut stream_t, bytes: c_int, buffer: *mut c_void) -> c_int;
    /// `int Stream_SetPosWAV(stream_t *stream, int newpos)`
    ///
    /// SAFETY: `stream` валиден.
    pub fn Stream_SetPosWAV(stream: *mut stream_t, newpos: c_int) -> c_int;
    /// `int Stream_GetPosWAV(stream_t *stream)`
    ///
    /// SAFETY: `stream` валиден.
    pub fn Stream_GetPosWAV(stream: *mut stream_t) -> c_int;
    /// `void Stream_FreeWAV(stream_t *stream)`
    ///
    /// SAFETY: `stream` валиден и ещё не освобождён (null допустим,
    /// если реализация это допускает); после вызова не использовать.
    pub fn Stream_FreeWAV(stream: *mut stream_t);
    /// `stream_t *Stream_OpenMPG(const char *filename)`
    ///
    /// SAFETY: `filename` — валидная NUL-terminated строка; возвращённый
    /// поток (если не null) освобождается через [`Stream_FreeMPG`].
    pub fn Stream_OpenMPG(filename: *const c_char) -> *mut stream_t;
    /// `int Stream_ReadMPG(stream_t *stream, int bytes, void *buffer)`
    ///
    /// SAFETY: `stream` валиден; `buffer` writable на протяжении `bytes` байт.
    pub fn Stream_ReadMPG(stream: *mut stream_t, bytes: c_int, buffer: *mut c_void) -> c_int;
    /// `int Stream_SetPosMPG(stream_t *stream, int newpos)`
    ///
    /// SAFETY: `stream` валиден.
    pub fn Stream_SetPosMPG(stream: *mut stream_t, newpos: c_int) -> c_int;
    /// `int Stream_GetPosMPG(stream_t *stream)`
    ///
    /// SAFETY: `stream` валиден.
    pub fn Stream_GetPosMPG(stream: *mut stream_t) -> c_int;
    /// `void Stream_FreeMPG(stream_t *stream)`
    ///
    /// SAFETY: `stream` валиден и ещё не освобождён (null допустим,
    /// если реализация это допускает); после вызова не использовать.
    pub fn Stream_FreeMPG(stream: *mut stream_t);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::size_of;

    #[test]
    fn outbuf_size() {
        assert_eq!(OUTBUF_SIZE, 8192);
    }

    #[test]
    fn fourcc_headers() {
        // Значения — точь-в-точь C-макросы ('F'<<24)+('F'<<16)+('I'<<8)+'R' и т.д.
        assert_eq!(RIFFHEADER, 0x4646_4952);
        assert_eq!(WAVEHEADER, 0x4556_4157);
        assert_eq!(FORMHEADER, 0x2074_6D66);
        assert_eq!(DATAHEADER, 0x6174_6164);
        // Little-endian раскладка читается как исходные FourCC-строки.
        assert_eq!(RIFFHEADER.to_le_bytes(), *b"RIFF");
        assert_eq!(WAVEHEADER.to_le_bytes(), *b"WAVE");
        assert_eq!(FORMHEADER.to_le_bytes(), *b"fmt ");
        assert_eq!(DATAHEADER.to_le_bytes(), *b"data");
    }

    #[test]
    fn wav_header_layouts() {
        // wavehdr_t: 5*int + short + short + 2*int + short + short = 36, без padding.
        assert_eq!(size_of::<wavehdr_t>(), 36);
        // chunkhdr_t: 2*int.
        assert_eq!(size_of::<chunkhdr_t>(), 8);
        let h = wavehdr_t {
            riff_id: RIFFHEADER,
            wave_id: WAVEHEADER,
            fmt_id: FORMHEADER,
            ..Default::default()
        };
        assert_eq!(h.riff_id.to_le_bytes(), *b"RIFF");
        assert_eq!(h.wave_id.to_le_bytes(), *b"WAVE");
        assert_eq!(h.fmt_id.to_le_bytes(), *b"fmt ");
        let c = chunkhdr_t {
            data_id: DATAHEADER,
            dLen: 0,
        };
        assert_eq!(c.data_id.to_le_bytes(), *b"data");
    }

    #[test]
    fn zero_states() {
        let s = sndlib_t::ZERO;
        assert_eq!(s.type_, 0);
        assert_eq!(s.rate, 0);
        assert!(s.wav.is_null());
        assert!(s.loadformats.is_null());
        assert!(s.streamformat.is_null());
        assert_eq!(s, sndlib_t::default());

        let st = stream_t::default();
        assert_eq!(st.temp.len(), OUTBUF_SIZE);
        assert!(st.char_is_zeroed());
        assert!(st.file.is_null());
        assert_eq!(st.timejump, deps::QFALSE);
    }

    trait CharZeroed {
        fn char_is_zeroed(&self) -> bool;
    }
    impl CharZeroed for stream_t {
        fn char_is_zeroed(&self) -> bool {
            self.temp.iter().all(|&c| c == 0)
        }
    }

    #[test]
    fn format_tables_default_none() {
        let lf = loadwavfmt_t::default();
        assert!(lf.loadfunc.is_none());
        assert!(lf.formatstring.is_null());
        let sf = streamfmt_t::default();
        assert!(sf.openfunc.is_none());
        assert!(sf.readfunc.is_none());
        assert!(sf.setposfunc.is_none());
        assert!(sf.getposfunc.is_none());
        assert!(sf.freefunc.is_none());
    }
}
