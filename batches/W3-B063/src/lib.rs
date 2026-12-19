//! Порт `soundlib/libmpg/mpg123.{c,h}` (970 + 495 строк) — ядро-драйвер
//! libmpg123: константы/коды ошибок/параметры, `mpg123_handle_t` (expanded-for-file:
//! все поля из mpg123.h плюс развёрнутые вложенные типы из frame.h/reader.h/
//! synth.h/index.h/fmt123.h, которые mpg123.h инклудит), жизненный цикл хэндла
//! (init/new/par/param/open/close/delete), `decode_update`, `get_next_frame`,
//! `mpg123_decode/read/feed/getformat/scan/tell/seek`, gapless-арифметика
//! (`sample_adjust/unadjust`, `frame_buffercheck`) и таблица ошибок.
//!
//! REALIZATION (W3-B063): вся логика именно этого файла — РЕАЛЬНАЯ
//! (проверяется фейковым бэкендом в тестах). Внешние файлы libmpg
//! (frame.c, parse.c, format.c, reader.c, index.c, synth.c, layer1/2/3.c,
//! dct12/36/64.c, tabinit.c) — локальный трейт [`Mpg123Backend`] с
//! нейтральными дефолтами (без паник); [`TodoBackend`] делегирует
//! DCT в `w3_b052`/`w3_b053`, формат — в `w3_b055`, окно синта — в
//! `w3_b068`, а frame.c/index-логику несёт локально на полях хэндла.
//! Декодеры слоёв/DCT/synth живут внутри методов бэкенда (`do_layer`,
//! `set_synth_functions`, `init_layer3`, `prepare_decode_tables`); DCT-трио
//! вынесено отдельными методами трейта.
//!
//! Отклонения от C (задокументированы у мест): NULL-проверки хэндла исчезают
//! (ссылки/`Option`); `outbuffer_t.p`/`wordpointer`/`bsbuf*` — смещения
//! (`usize`), а не указатели; `do_layer`/`rd`/synth-таблицы — токены (`i32`),
//! диспетчеризация через бэкенд; `xing_toc`/буферы-`byte*` — `Vec<u8>`;
//! `initialized` — `AtomicBool` (C `static int`); `mpg123_tell` никогда не
//! возвращает <0 для живого хэндла (в C <0 — только NULL-хэндл).

use std::ffi::{c_int, c_void};
use std::sync::atomic::{AtomicBool, Ordering};

// ---------------------------------------------------------------------------
// Типы из mpg123.h (begin used typedefs)
// ---------------------------------------------------------------------------

/// `byte` (mpg123.h).
pub type Byte = u8;
/// `word` (mpg123.h).
pub type Word = u16;
/// `ulong` (mpg123.h): на LP64 это u64.
pub type Ulong = u64;
/// `uint` (mpg123.h).
pub type Uint = u32;
/// `mpg_off_t` (mpg123.h): `long` смещения.
pub type MpgOffT = i64;
/// `mpg_ssize_t` (mpg123.h): `ssize_t`.
pub type MpgSsizeT = isize;

/// `FALSE` (mpg123.h).
pub const FALSE: i32 = 0;
/// `TRUE` (mpg123.h).
pub const TRUE: i32 = 1;

/// `SBLIMIT` (mpg123.h).
pub const SBLIMIT: i32 = 32;
/// `SSLIMIT` (mpg123.h).
pub const SSLIMIT: i32 = 18;
/// `INDEX_SIZE` (mpg123.h): дефолтный размер frame-индекса.
pub const INDEX_SIZE: i64 = 1000;
/// `GAPLESS_DELAY` (mpg123.h).
pub const GAPLESS_DELAY: i64 = 529;
/// `SHORT_SCALE` (mpg123.h): делитель `MPG123_OUTSCALE` в `mpg123_par`.
pub const SHORT_SCALE: i64 = 32768;
/// `MAXFRAMESIZE` (frame.h, expanded-for-file).
pub const MAXFRAMESIZE: usize = 3456;
/// `NUM_CHANNELS` (frame.h, expanded-for-file).
pub const NUM_CHANNELS: usize = 2;
/// `MPG123_RATES` (fmt123.h, expanded-for-file).
pub const MPG123_RATES: usize = 9;
/// `MPG123_ENCODINGS` (fmt123.h, expanded-for-file).
pub const MPG123_ENCODINGS: usize = 2;

/// `M_PI` (mpg123.h).
pub const M_PI: f64 = 3.14159265358979323846;
/// `M_SQRT2` (mpg123.h).
pub const M_SQRT2: f64 = 1.41421356237309504880;

// Идентичные макросы вещественной арифметики (mpg123.h:86-100, real = float).
/// `DOUBLE_TO_REAL(x)`.
pub fn double_to_real(x: f64) -> f32 {
    x as f32
}
/// `DOUBLE_TO_REAL_15(x)`.
pub fn double_to_real_15(x: f64) -> f32 {
    x as f32
}
/// `DOUBLE_TO_REAL_POW43(x)`.
pub fn double_to_real_pow43(x: f64) -> f32 {
    x as f32
}
/// `DOUBLE_TO_REAL_SCALE_LAYER12(x)`.
pub fn double_to_real_scale_layer12(x: f64) -> f32 {
    x as f32
}
/// `DOUBLE_TO_REAL_SCALE_LAYER3(x, y)`: `y` игнорируется.
pub fn double_to_real_scale_layer3(x: f64, _y: f64) -> f32 {
    x as f32
}
/// `REAL_TO_DOUBLE(x)`.
pub fn real_to_double(x: f32) -> f32 {
    x
}
/// `REAL_MUL(x, y)`.
pub fn real_mul(x: f32, y: f32) -> f32 {
    x * y
}
/// `REAL_MUL_SYNTH(x, y)`.
pub fn real_mul_synth(x: f32, y: f32) -> f32 {
    x * y
}
/// `REAL_MUL_15(x, y)`.
pub fn real_mul_15(x: f32, y: f32) -> f32 {
    x * y
}
/// `REAL_MUL_SCALE_LAYER12(x, y)`.
pub fn real_mul_scale_layer12(x: f32, y: f32) -> f32 {
    x * y
}
/// `REAL_MUL_SCALE_LAYER3(x, y)`.
pub fn real_mul_scale_layer3(x: f32, y: f32) -> f32 {
    x * y
}
/// `REAL_SCALE_LAYER12(x)`.
pub fn real_scale_layer12(x: f32) -> f32 {
    x
}
/// `REAL_SCALE_LAYER3(x)`.
pub fn real_scale_layer3(x: f32) -> f32 {
    x
}
/// `REAL_SCALE_DCT64(x)`.
pub fn real_scale_dct64(x: f32) -> f32 {
    x
}

// ---------------------------------------------------------------------------
// Коды ошибок (mpg123.h enum mpg123_errors)
// ---------------------------------------------------------------------------

pub const MPG123_DONE: i32 = -12;
pub const MPG123_NEW_FORMAT: i32 = -11;
pub const MPG123_NEED_MORE: i32 = -10;
pub const MPG123_ERR: i32 = -1;
pub const MPG123_OK: i32 = 0;
pub const MPG123_BAD_OUTFORMAT: i32 = 1;
pub const MPG123_BAD_CHANNEL: i32 = 2;
pub const MPG123_BAD_RATE: i32 = 3;
pub const MPG123_ERR_16TO8TABLE: i32 = 4;
pub const MPG123_BAD_PARAM: i32 = 5;
pub const MPG123_BAD_BUFFER: i32 = 6;
pub const MPG123_OUT_OF_MEM: i32 = 7;
pub const MPG123_NOT_INITIALIZED: i32 = 8;
pub const MPG123_BAD_DECODER: i32 = 9;
pub const MPG123_BAD_HANDLE: i32 = 10;
pub const MPG123_NO_BUFFERS: i32 = 11;
pub const MPG123_BAD_RVA: i32 = 12;
pub const MPG123_NO_GAPLESS: i32 = 13;
pub const MPG123_NO_SPACE: i32 = 14;
pub const MPG123_BAD_TYPES: i32 = 15;
pub const MPG123_BAD_BAND: i32 = 16;
pub const MPG123_ERR_NULL: i32 = 17;
pub const MPG123_ERR_READER: i32 = 18;
pub const MPG123_NO_SEEK_FROM_END: i32 = 19;
pub const MPG123_BAD_WHENCE: i32 = 20;
pub const MPG123_NO_TIMEOUT: i32 = 21;
pub const MPG123_BAD_FILE: i32 = 22;
pub const MPG123_NO_SEEK: i32 = 23;
pub const MPG123_NO_READER: i32 = 24;
pub const MPG123_BAD_PARS: i32 = 25;
pub const MPG123_BAD_INDEX_PAR: i32 = 26;
pub const MPG123_OUT_OF_SYNC: i32 = 27;
pub const MPG123_RESYNC_FAIL: i32 = 28;
pub const MPG123_NO_8BIT: i32 = 29;
pub const MPG123_BAD_ALIGN: i32 = 30;
pub const MPG123_NULL_BUFFER: i32 = 31;
pub const MPG123_NO_RELSEEK: i32 = 32;
pub const MPG123_NULL_POINTER: i32 = 33;
pub const MPG123_BAD_KEY: i32 = 34;
pub const MPG123_NO_INDEX: i32 = 35;
pub const MPG123_INDEX_FAIL: i32 = 36;
pub const MPG123_BAD_DECODER_SETUP: i32 = 37;
pub const MPG123_MISSING_FEATURE: i32 = 38;
pub const MPG123_BAD_VALUE: i32 = 39;
pub const MPG123_LSEEK_FAILED: i32 = 40;
pub const MPG123_BAD_CUSTOM_IO: i32 = 41;
pub const MPG123_LFS_OVERFLOW: i32 = 42;
pub const MPG123_INT_OVERFLOW: i32 = 43;

// ---------------------------------------------------------------------------
// Параметры, флаги, режимы (mpg123.h enums)
// ---------------------------------------------------------------------------

/// `enum mpg123_parms::MPG123_VERBOSE`.
pub const MPG123_VERBOSE: i32 = 0;
/// `MPG123_FLAGS`.
pub const MPG123_FLAGS: i32 = 1;
/// `MPG123_ADD_FLAGS`.
pub const MPG123_ADD_FLAGS: i32 = 2;
/// `MPG123_FORCE_RATE`.
pub const MPG123_FORCE_RATE: i32 = 3;
/// `MPG123_DOWN_SAMPLE`.
pub const MPG123_DOWN_SAMPLE: i32 = 4;
/// `MPG123_RVA`.
pub const MPG123_RVA: i32 = 5;
/// `MPG123_DOWNSPEED`.
pub const MPG123_DOWNSPEED: i32 = 6;
/// `MPG123_UPSPEED`.
pub const MPG123_UPSPEED: i32 = 7;
/// `MPG123_START_FRAME` (в `mpg123_par` НЕ обрабатывается — default BAD_PARAM).
pub const MPG123_START_FRAME: i32 = 8;
/// `MPG123_DECODE_FRAMES` (дата же).
pub const MPG123_DECODE_FRAMES: i32 = 9;
/// `MPG123_OUTSCALE`.
pub const MPG123_OUTSCALE: i32 = 10;
/// `MPG123_TIMEOUT`.
pub const MPG123_TIMEOUT: i32 = 11;
/// `MPG123_REMOVE_FLAGS`.
pub const MPG123_REMOVE_FLAGS: i32 = 12;
/// `MPG123_RESYNC_LIMIT`.
pub const MPG123_RESYNC_LIMIT: i32 = 13;
/// `MPG123_INDEX_SIZE` (параметр; не путать с константой [`INDEX_SIZE`]).
pub const MPG123_INDEX_SIZE: i32 = 14;
/// `MPG123_PREFRAMES`.
pub const MPG123_PREFRAMES: i32 = 15;
/// `MPG123_FEEDPOOL`.
pub const MPG123_FEEDPOOL: i32 = 16;
/// `MPG123_FEEDBUFFER`.
pub const MPG123_FEEDBUFFER: i32 = 17;

/// `MPG123_FORCE_MONO` (битмаска).
pub const MPG123_FORCE_MONO: i64 = 0x7;
/// `MPG123_MONO_LEFT`.
pub const MPG123_MONO_LEFT: i64 = 0x1;
/// `MPG123_MONO_RIGHT`.
pub const MPG123_MONO_RIGHT: i64 = 0x2;
/// `MPG123_MONO_MIX`.
pub const MPG123_MONO_MIX: i64 = 0x4;
/// `MPG123_FORCE_STEREO`.
pub const MPG123_FORCE_STEREO: i64 = 0x8;
/// `MPG123_QUIET`.
pub const MPG123_QUIET: i64 = 0x20;
/// `MPG123_GAPLESS`.
pub const MPG123_GAPLESS: i64 = 0x40;
/// `MPG123_NO_RESYNC`.
pub const MPG123_NO_RESYNC: i64 = 0x80;
/// `MPG123_SEEKBUFFER`.
pub const MPG123_SEEKBUFFER: i64 = 0x100;
/// `MPG123_FUZZY`.
pub const MPG123_FUZZY: i64 = 0x200;
/// `MPG123_IGNORE_STREAMLENGTH`.
pub const MPG123_IGNORE_STREAMLENGTH: i64 = 0x1000;
/// `MPG123_IGNORE_INFOFRAME`.
pub const MPG123_IGNORE_INFOFRAME: i64 = 0x4000;
/// `MPG123_AUTO_RESAMPLE`.
pub const MPG123_AUTO_RESAMPLE: i64 = 0x8000;

/// `MPG123_RVA_OFF`.
pub const MPG123_RVA_OFF: i32 = 0;
/// `MPG123_RVA_MIX`.
pub const MPG123_RVA_MIX: i32 = 1;
/// `MPG123_RVA_ALBUM`.
pub const MPG123_RVA_ALBUM: i32 = 2;
/// `MPG123_RVA_MAX`.
pub const MPG123_RVA_MAX: i32 = MPG123_RVA_ALBUM;

/// `FRAME_ACCURATE` (enum frame_state_flags).
pub const FRAME_ACCURATE: i32 = 0x1;
/// `FRAME_FRANKENSTEIN`.
pub const FRAME_FRANKENSTEIN: i32 = 0x2;
/// `FRAME_FRESH_DECODER`.
pub const FRAME_FRESH_DECODER: i32 = 0x4;

/// `MPG123_CBR` (enum mpg123_vbr).
pub const MPG123_CBR: i32 = 0;
/// `MPG123_VBR`.
pub const MPG123_VBR: i32 = 1;
/// `MPG123_ABR`.
pub const MPG123_ABR: i32 = 2;

/// `MPG_MD_STEREO`.
pub const MPG_MD_STEREO: i32 = 0;
/// `MPG_MD_JOINT_STEREO`.
pub const MPG_MD_JOINT_STEREO: i32 = 1;
/// `MPG_MD_DUAL_CHANNEL`.
pub const MPG_MD_DUAL_CHANNEL: i32 = 2;
/// `MPG_MD_MONO`.
pub const MPG_MD_MONO: i32 = 3;

/// `SINGLE_STEREO`.
pub const SINGLE_STEREO: i32 = -1;
/// `SINGLE_LEFT`.
pub const SINGLE_LEFT: i32 = 0;
/// `SINGLE_RIGHT`.
pub const SINGLE_RIGHT: i32 = 1;
/// `SINGLE_MIX`.
pub const SINGLE_MIX: i32 = 3;

/// `MPG123_ID3`.
pub const MPG123_ID3: i32 = 0x3;
/// `MPG123_NEW_ID3`.
pub const MPG123_NEW_ID3: i32 = 0x1;

// Кодировки (fmt123.h, expanded-for-file; в mpg123.c не используются).
/// `MPG123_ENC_8`.
pub const MPG123_ENC_8: i32 = 0x00f;
/// `MPG123_ENC_16`.
pub const MPG123_ENC_16: i32 = 0x040;
/// `MPG123_ENC_SIGNED`.
pub const MPG123_ENC_SIGNED: i32 = 0x080;
/// `MPG123_ENC_SIGNED_16`.
pub const MPG123_ENC_SIGNED_16: i32 = MPG123_ENC_16 | MPG123_ENC_SIGNED | 0x10;
/// `MPG123_ENC_UNSIGNED_16`.
pub const MPG123_ENC_UNSIGNED_16: i32 = MPG123_ENC_16 | 0x20;
/// `MPG123_ENC_UNSIGNED_8`.
pub const MPG123_ENC_UNSIGNED_8: i32 = 0x01;
/// `MPG123_ENC_SIGNED_8`.
pub const MPG123_ENC_SIGNED_8: i32 = MPG123_ENC_SIGNED | 0x02;
/// `MPG123_ENC_ULAW_8`.
pub const MPG123_ENC_ULAW_8: i32 = 0x04;
/// `MPG123_ENC_ALAW_8`.
pub const MPG123_ENC_ALAW_8: i32 = 0x08;

// Флаги reader_data (reader.h, expanded-for-file).
/// `READER_FD_OPENED`.
pub const READER_FD_OPENED: i32 = 0x1;
/// `READER_ID3TAG`.
pub const READER_ID3TAG: i32 = 0x2;
/// `READER_SEEKABLE`.
pub const READER_SEEKABLE: i32 = 0x4;
/// `READER_BUFFERED`.
pub const READER_BUFFERED: i32 = 0x8;
/// `READER_NONBLOCK`.
pub const READER_NONBLOCK: i32 = 0x20;
/// `READER_HANDLEIO`.
pub const READER_HANDLEIO: i32 = 0x40;

// Whence для seek (libc, dedup).
/// `SEEK_SET`.
pub const SEEK_SET: c_int = 0;
/// `SEEK_CUR`.
pub const SEEK_CUR: c_int = 1;
/// `SEEK_END`.
pub const SEEK_END: c_int = 2;

/// `mpg123_id3v1` (mpg123.h): последние 128 байт файла, без гарантий '\0'.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mpg123Id3v1 {
    pub tag: [u8; 3],
    pub title: [u8; 30],
    pub artist: [u8; 30],
    pub album: [u8; 30],
    pub year: [u8; 4],
    pub comment: [u8; 30],
    pub genre: u8,
}

// ---------------------------------------------------------------------------
// Вложенные типы handle'а (expanded-for-file: frame.h / reader.h / synth.h / index.h)
// ---------------------------------------------------------------------------

/// `al_table_t` (frame.h); в C поле `alloc` — указатель в статическую таблицу
/// layer12, здесь — копия по значению в `Option` (см. [`Mpg123Handle::alloc`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AlTable {
    pub bits: i16,
    pub d: i16,
}

/// `audioformat_t` (frame.h).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AudioFormat {
    pub encoding: i32,
    pub encsize: i32,
    pub dec_enc: i32,
    pub dec_encsize: i32,
    pub channels: i32,
    pub rate: i32,
}

/// `outbuffer_t` (frame.h). Отклонение: `p` — смещение от начала `data`
/// (в C `p` — указатель чтения в том же буфере, `data` — выровненная база).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OutBuffer {
    pub data: Vec<u8>,
    /// Смещение указателя чтения от `data` (C: `byte *p`).
    pub p: usize,
    pub fill: usize,
    pub size: usize,
    pub rdata: Vec<u8>,
}

/// `frame_index_t` (index.h).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FrameIndex {
    pub data: Vec<MpgOffT>,
    pub step: MpgOffT,
    pub next: MpgOffT,
    pub size: usize,
    pub fill: usize,
    pub grow_size: usize,
}

/// `FI_NEXT(fi, framenum)` (index.h).
pub fn fi_next(fi: &FrameIndex, framenum: MpgOffT) -> bool {
    fi.size != 0 && framenum == fi.next
}

/// `enum synth_channel` (synth.h): индексы для токенов synth-таблиц.
pub const C_PLAIN: i32 = 0;
/// `c_stereo`.
pub const C_STEREO: i32 = 1;
/// `c_m2s`.
pub const C_M2S: i32 = 2;
/// `c_mono`.
pub const C_MONO: i32 = 3;
/// `c_limit`.
pub const C_LIMIT: i32 = 4;
/// `r_none` (synth.h).
pub const R_NONE: i32 = -1;
/// `r_1to1`.
pub const R_1TO1: i32 = 0;
/// `r_limit`.
pub const R_LIMIT: i32 = 2;
/// `f_none` (synth.h).
pub const F_NONE: i32 = -1;
/// `f_16`.
pub const F_16: i32 = 0;
/// `f_limit`.
pub const F_LIMIT: i32 = 1;

/// `synth_t` (synth.h). Отклонение: func-указатели заменены токенами `i32`
/// (0 = нет функции); реальная диспетчеризация — в бэкенде (synth.c).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SynthTables {
    pub plain: [[i32; 1]; 2],
    pub stereo: [[i32; 1]; 2],
    pub mono2stereo: [[i32; 1]; 2],
    pub mono: [[i32; 1]; 2],
}

/// `buffy_t` (reader.h). Отклонение: `next` — индекс в [`BufferChain::buffies`]
/// (`usize::MAX` = NULL), а не указатель.
#[derive(Clone, Debug, Default)]
pub struct Buffy {
    pub data: Vec<u8>,
    pub size: MpgSsizeT,
    pub realsize: MpgSsizeT,
    pub next: usize,
}

/// `bufferchain_t` (reader.h): `first`/`last`/`pool` — индексы в `buffies`.
#[derive(Clone, Debug, Default)]
pub struct BufferChain {
    pub first: usize,
    pub last: usize,
    pub size: MpgSsizeT,
    pub pos: MpgSsizeT,
    pub firstpos: MpgSsizeT,
    pub fileoff: MpgOffT,
    pub bufblock: usize,
    pub pool_size: usize,
    pub pool_fill: usize,
    pub pool: usize,
    pub buffies: Vec<Buffy>,
}

/// `mpg_ssize_t (*)(int, void*, size_t)` — `r_read`/`read` (reader.h).
pub type RReadFn = unsafe extern "C" fn(c_int, *mut c_void, usize) -> MpgSsizeT;
/// `mpg_off_t (*)(int, mpg_off_t, int)` — `r_lseek`/`lseek` (reader.h).
pub type RLseekFn = unsafe extern "C" fn(c_int, MpgOffT, c_int) -> MpgOffT;
/// `mpg_ssize_t (*)(void*, void*, size_t)` — `r_read_handle` (reader.h).
pub type RReadHandleFn = unsafe extern "C" fn(*mut c_void, *mut c_void, usize) -> MpgSsizeT;
/// `mpg_off_t (*)(void*, mpg_off_t, int)` — `r_lseek_handle` (reader.h).
pub type RLseekHandleFn = unsafe extern "C" fn(*mut c_void, MpgOffT, c_int) -> MpgOffT;
/// `void (*)(void*)` — `cleanup_handle` (reader.h).
pub type CleanupHandleFn = unsafe extern "C" fn(*mut c_void);
/// `mpg_ssize_t (*)(mpg123_handle_t*, void*, size_t)` — `fdread` (reader.h).
pub type FdReadFn = unsafe extern "C" fn(&mut Mpg123Handle, *mut c_void, usize) -> MpgSsizeT;
/// `mpg_ssize_t (*)(mpg123_handle_t*, byte*, mpg_ssize_t)` — `fullread` (reader.h).
pub type FullReadFn = unsafe extern "C" fn(&mut Mpg123Handle, *mut u8, MpgSsizeT) -> MpgSsizeT;

/// `reader_data_t` (reader.h). Поля-функции `read`/`lseek`/`fullread`
/// названы `read_fn`/`lseek_fn`/`fullread_fn`, чтобы не конфликтовать.
#[derive(Clone, Default)]
pub struct ReaderData {
    pub filelen: MpgOffT,
    pub filepos: MpgOffT,
    pub filept: i32,
    pub iohandle: *mut c_void,
    pub flags: i32,
    pub timeout_sec: i64,
    pub fdread: Option<FdReadFn>,
    pub r_read: Option<RReadFn>,
    pub r_lseek: Option<RLseekFn>,
    pub r_read_handle: Option<RReadHandleFn>,
    pub r_lseek_handle: Option<RLseekHandleFn>,
    pub cleanup_handle: Option<CleanupHandleFn>,
    pub read_fn: Option<RReadFn>,
    pub lseek_fn: Option<RLseekFn>,
    pub fullread_fn: Option<FullReadFn>,
    pub buffer: BufferChain,
}

impl std::fmt::Debug for ReaderData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReaderData")
            .field("filelen", &self.filelen)
            .field("filepos", &self.filepos)
            .field("filept", &self.filept)
            .field("flags", &self.flags)
            .field("timeout_sec", &self.timeout_sec)
            .field("buffer", &self.buffer)
            .finish_non_exhaustive()
    }
}

/// `mpg123_parm_t` (frame.h). Дефолт — `frame_default_parm` из frame.c
/// (outscale 1.0, флаги GAPLESS|AUTO_RESAMPLE, resync_limit 1024,
/// index_size [`INDEX_SIZE`], preframes 4, feedpool 5, feedbuffer 4096);
/// `audio_caps` заполняет `mpg123_fmt_all` (format.c, бэкенд) — здесь нули.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mpg123Parm {
    pub verbose: i32,
    pub flags: i64,
    pub down_sample: i32,
    pub rva: i32,
    pub halfspeed: i64,
    pub doublespeed: i64,
    pub timeout: i64,
    pub audio_caps: [[[i8; MPG123_ENCODINGS]; MPG123_RATES + 1]; NUM_CHANNELS],
    pub outscale: f64,
    pub resync_limit: i64,
    pub index_size: i64,
    pub preframes: i64,
    pub feedpool: i64,
    pub feedbuffer: i64,
}

impl Default for Mpg123Parm {
    fn default() -> Self {
        Mpg123Parm {
            verbose: 0,
            flags: MPG123_GAPLESS | MPG123_AUTO_RESAMPLE,
            down_sample: 0,
            rva: 0,
            halfspeed: 0,
            doublespeed: 0,
            timeout: 0,
            audio_caps: [[[0; MPG123_ENCODINGS]; MPG123_RATES + 1]; NUM_CHANNELS],
            outscale: 1.0,
            resync_limit: 1024,
            index_size: INDEX_SIZE,
            preframes: 4,
            feedpool: 5,
            feedbuffer: 4096,
        }
    }
}

/// Анонимный `rva`-блок внутри `mpg123_handle_s` (mpg123.h).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RvaData {
    pub level: [i32; 2],
    pub gain: [f32; 2],
    pub peak: [f32; 2],
}

/// Анонимный `layer3`-блок внутри `mpg123_handle_s` (mpg123.h).
/// Отклонение: указатели `float (*)[SBLIMIT][SSLIMIT]` заменены плоскими
/// `Vec<f32>` длины `2*SBLIMIT*SSLIMIT` (hybrid_in) и `2*SSLIMIT*SBLIMIT`
/// (hybrid_out) — row-major, без указателей.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layer3Scratch {
    pub hybrid_in: Vec<f32>,
    pub hybrid_out: Vec<f32>,
}

/// `void (*)(void*)` — `wrapperclean` (mpg123.h).
pub type WrapperCleanFn = unsafe extern "C" fn(*mut c_void);

// ---------------------------------------------------------------------------
// mpg123_handle_s (mpg123.h), expanded-for-file
// ---------------------------------------------------------------------------

/// Состояние декодера: поле-в-поле `struct mpg123_handle_s` (mpg123.h:246-418).
/// Отклонения от указателей C см. у полей; все числовые поля — как в оригинале
/// (`mpg_off_t` = i64, `long` = i64, `uint` = u32, `size_t` = usize).
pub struct Mpg123Handle {
    pub fresh: i32,
    pub new_format: i32,
    pub hybrid_block: [[[f32; 576]; 2]; 2],
    pub hybrid_blc: [i32; 2],
    pub short_buffs: [[Vec<i16>; 2]; 2],
    pub float_buffs: [[Vec<f32>; 2]; 2],
    pub rawbuffs: Vec<u8>,
    pub rawbuffss: i32,
    pub bo: i32,
    pub rawdecwin: Vec<u8>,
    pub rawdecwins: i32,
    pub decwin: Vec<f32>,
    pub ssave: [u8; 34],
    pub halfphase: i32,
    pub long_limit: [[i32; 23]; 9],
    pub short_limit: [[i32; 14]; 9],
    pub gainpow2: [f32; 256 + 118 + 4],
    pub synths: SynthTables,
    pub verbose: i32,
    /// C: `const al_table_t *alloc` — здесь копия таблицы layer12 (Option).
    pub alloc: Option<AlTable>,
    /// C: `func_synth synth` — токен диспетчеризации бэкенда (synth.c).
    pub synth: i32,
    /// C: `func_synth_stereo synth_stereo` — токен.
    pub synth_stereo: i32,
    /// C: `func_synth_mono synth_mono` — токен.
    pub synth_mono: i32,
    /// C: `void (*make_decode_tables)(mh)` — токен (tabinit.c у бэкенда).
    pub make_decode_tables: i32,
    pub stereo: i32,
    pub jsbound: i32,
    pub single: i32,
    pub ii_sblimit: i32,
    pub down_sample_sblimit: i32,
    pub lsf: i32,
    pub mpeg25: i32,
    pub down_sample: i32,
    pub header_change: i32,
    pub lay: i32,
    pub spf: i64,
    /// C: `int (*do_layer)(mh)` — токен слоя (0=нет,1/2/3); вызов идёт через
    /// [`Mpg123Backend::do_layer`], который диспетчеризует layer1/2/3.c.
    pub do_layer_id: i32,
    pub error_protection: i32,
    pub bitrate_index: i32,
    pub sampling_frequency: i32,
    pub padding: i32,
    pub extension: i32,
    pub mode: i32,
    pub mode_ext: i32,
    pub copyright: i32,
    pub original: i32,
    pub emphasis: i32,
    pub framesize: i32,
    pub freesize: i32,
    pub vbr: i32,
    pub num: MpgOffT,
    pub input_offset: MpgOffT,
    pub playnum: MpgOffT,
    pub audio_start: MpgOffT,
    pub state_flags: i32,
    pub silent_resync: i8,
    /// C: `byte *xing_toc` (NULL = пустой Vec).
    pub xing_toc: Vec<u8>,
    pub freeformat: i32,
    pub freeformat_framesize: i64,
    pub bitindex: i32,
    /// C: `byte *wordpointer` — плоское смещение в `bsspace` (2*(MAXFRAMESIZE+512)).
    pub wordpointer: usize,
    pub ultmp: Ulong,
    pub uctmp: u8,
    pub maxoutburst: f64,
    pub lastscale: f64,
    pub rva: RvaData,
    pub track_frames: MpgOffT,
    pub track_samples: MpgOffT,
    pub mean_framesize: f64,
    pub mean_frames: MpgOffT,
    pub fsizeold: i32,
    pub ssize: i32,
    pub bitreservoir: Uint,
    pub bsspace: [[u8; MAXFRAMESIZE + 512]; 2],
    /// C: `byte *bsbuf` — смещение в `bsspace[bsnum]`.
    pub bsbuf: usize,
    /// C: `byte *bsbufold` — смещение в `bsspace[bsnum]`.
    pub bsbufold: usize,
    pub bsnum: i32,
    pub oldhead: Ulong,
    pub firsthead: Ulong,
    pub abr_rate: i32,
    pub index: FrameIndex,
    pub buffer: OutBuffer,
    pub af: AudioFormat,
    pub own_buffer: i32,
    pub outblock: usize,
    pub to_decode: i32,
    pub to_ignore: i32,
    pub firstframe: MpgOffT,
    pub lastframe: MpgOffT,
    pub ignoreframe: MpgOffT,
    pub gapless_frames: MpgOffT,
    pub firstoff: MpgOffT,
    pub lastoff: MpgOffT,
    pub begin_s: MpgOffT,
    pub begin_os: MpgOffT,
    pub end_s: MpgOffT,
    pub end_os: MpgOffT,
    pub fullend_os: MpgOffT,
    pub crc: Uint,
    /// C: `reader_t *rd` — токен ридера (0=bad_reader); вызовы `rd->close` /
    /// `rd->seek_frame` идут через бэкенд (reader.c).
    pub rd: i32,
    pub rdat: ReaderData,
    pub p: Mpg123Parm,
    pub err: i32,
    pub decoder_change: i32,
    pub delayed_change: i32,
    pub clip: i64,
    pub metaflags: i32,
    pub id3buf: [u8; 128],
    pub layerscratch: Vec<f32>,
    pub layer3: Layer3Scratch,
    pub wrapperdata: *mut c_void,
    pub wrapperclean: Option<WrapperCleanFn>,
}

impl Mpg123Handle {
    /// Нулевой хэндл + сентинелы `num=-1`/`input_offset=-1`/`playnum=-1`/
    /// `rdat.filelen=-1` (как после malloc+frame_fixed_reset в C; полная
    /// инициализация — [`Mpg123Backend::frame_init_par`] в `mpg123_parnew`).
    pub fn new() -> Self {
        Mpg123Handle {
            fresh: 0,
            new_format: 0,
            hybrid_block: [[[0.0; 576]; 2]; 2],
            hybrid_blc: [0; 2],
            short_buffs: [[Vec::new(), Vec::new()], [Vec::new(), Vec::new()]],
            float_buffs: [[Vec::new(), Vec::new()], [Vec::new(), Vec::new()]],
            rawbuffs: Vec::new(),
            rawbuffss: 0,
            bo: 0,
            rawdecwin: Vec::new(),
            rawdecwins: 0,
            decwin: Vec::new(),
            ssave: [0; 34],
            halfphase: 0,
            long_limit: [[0; 23]; 9],
            short_limit: [[0; 14]; 9],
            gainpow2: [0.0; 256 + 118 + 4],
            synths: SynthTables::default(),
            verbose: 0,
            alloc: None,
            synth: 0,
            synth_stereo: 0,
            synth_mono: 0,
            make_decode_tables: 0,
            stereo: 0,
            jsbound: 0,
            single: 0,
            ii_sblimit: 0,
            down_sample_sblimit: 0,
            lsf: 0,
            mpeg25: 0,
            down_sample: 0,
            header_change: 0,
            lay: 0,
            spf: 0,
            do_layer_id: 0,
            error_protection: 0,
            bitrate_index: 0,
            sampling_frequency: 0,
            padding: 0,
            extension: 0,
            mode: 0,
            mode_ext: 0,
            copyright: 0,
            original: 0,
            emphasis: 0,
            framesize: 0,
            freesize: 0,
            vbr: 0,
            num: -1,
            input_offset: -1,
            playnum: -1,
            audio_start: 0,
            state_flags: 0,
            silent_resync: 0,
            xing_toc: Vec::new(),
            freeformat: 0,
            freeformat_framesize: 0,
            bitindex: 0,
            wordpointer: 0,
            ultmp: 0,
            uctmp: 0,
            maxoutburst: 0.0,
            lastscale: 0.0,
            rva: RvaData::default(),
            track_frames: 0,
            track_samples: 0,
            mean_framesize: 0.0,
            mean_frames: 0,
            fsizeold: 0,
            ssize: 0,
            bitreservoir: 0,
            bsspace: [[0; MAXFRAMESIZE + 512]; 2],
            bsbuf: 0,
            bsbufold: 0,
            bsnum: 0,
            oldhead: 0,
            firsthead: 0,
            abr_rate: 0,
            index: FrameIndex::default(),
            buffer: OutBuffer::default(),
            af: AudioFormat::default(),
            own_buffer: 0,
            outblock: 0,
            to_decode: FALSE,
            to_ignore: FALSE,
            firstframe: 0,
            lastframe: -1,
            ignoreframe: -1,
            gapless_frames: 0,
            firstoff: 0,
            lastoff: 0,
            begin_s: 0,
            begin_os: 0,
            end_s: 0,
            end_os: 0,
            fullend_os: 0,
            crc: 0,
            rd: 0,
            rdat: ReaderData {
                filelen: -1,
                ..Default::default()
            },
            p: Mpg123Parm::default(),
            err: 0,
            decoder_change: 0,
            delayed_change: 0,
            clip: 0,
            metaflags: 0,
            id3buf: [0; 128],
            layerscratch: Vec::new(),
            layer3: Layer3Scratch::default(),
            wrapperdata: std::ptr::null_mut(),
            wrapperclean: None,
        }
    }
}

impl Default for Mpg123Handle {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for Mpg123Handle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Mpg123Handle")
            .field("num", &self.num)
            .field("lay", &self.lay)
            .field("spf", &self.spf)
            .field("af", &self.af)
            .field("err", &self.err)
            .field("state_flags", &self.state_flags)
            .field("to_decode", &self.to_decode)
            .finish_non_exhaustive()
    }
}

/// `SEEKFRAME(mh)` (mpg123.h).
pub fn seekframe(mh: &Mpg123Handle) -> MpgOffT {
    if mh.ignoreframe < 0 {
        0
    } else {
        mh.ignoreframe
    }
}

/// `track_need_init(mh)` (mpg123.h).
pub fn track_need_init(mh: &Mpg123Handle) -> bool {
    mh.num < 0
}

// ---------------------------------------------------------------------------
// Внешние зависимости (dedup-поверхность): трейт-шёв с нейтральными
// дефолтами + [`TodoBackend`] — адаптер над соседними батчами там, где их
// API совместимо с полями этого хэндла (REALIZATION W3-B063).
//
// Что реально делегируется:
// - DCT-трио: `dct36`/`dct12` — крейт `w3_b052`, `dct64` — `w3_b053`
//   (чистые функции над срезами; сигнатуры B063 сохранены, вход копируется
//   в scratch, т.к. B052 `dct36` мутирует `inbuf` на месте);
// - форматные чистые функции format.c: `frame_output_format`,
//   `decoder_synth_bytes`, `samples_to_bytes`, `bytes_to_samples`,
//   `outblock_bytes`, `postprocess_buffer`, `invalidate_format` —
//   крейт `w3_b055` (у него минимальный хэндл из нужных полей; маппинг
//   туда-обратно — [`fmt_handle`]/[`fmt_back`]), `frame_freq` — тот же
//   B055 `FREQS` через его `frame_freq` (с гардом индекса вместо паники);
// - `make_decode_tables` при пересборке окна (set_synth/do_rva) —
//   крейт `w3_b068` (`DecodeWindowState` маппится на `decwin` + scale'ы);
// - frame.c-логика (`frame_init_par`/`frame_reset`/`frame_exit`/
//   `frame_outbuffer`/`frame_buffers_reset`/`frame_index_setup`,
//   gapless-*/seek-подготовка, `do_rva`) — локально на полях этого
//   хэндла, тело-в-тело по C `frame.c` (сверено с `xash3d/.../frame.c`);
//   индексный `fi_resize` — по B059; `bc_poolsize` — по B065.
// Что НЕ вяжется (свои несовместимые handle-типы у сиблингов, см. SUMMARY):
// `read_frame`/`do_layer*` (B064/B060/B061), ридер (`open_*`/`feed_more`/
// `reader_seek_frame`/`reader_close`, B065), `init_synth`-таблицы как fn-указатели
// (B067 — здесь токены `i32`), `init_layer3`/`prepare_decode_tables` как
// статики (B060/B068 — значения без хранилища в хэндле B063). Для них —
// нейтральные дефолты трейта ниже: без паник, с честным кодом ошибки там,
// где молчаливое «OK» врало бы (open/feed/seek ридера, set_synth), и
// `MPG123_NEED_MORE` у `read_frame` (драйвер это переваривает).
// ---------------------------------------------------------------------------

/// Маппинг `Mpg123Parm` B063 → `w3_b055::Mpg123Parm` (поля совпадают 1:1).
fn fmt_parm(p: &Mpg123Parm) -> w3_b055::Mpg123Parm {
    w3_b055::Mpg123Parm {
        verbose: p.verbose,
        flags: p.flags,
        down_sample: p.down_sample,
        rva: p.rva,
        halfspeed: p.halfspeed,
        doublespeed: p.doublespeed,
        timeout: p.timeout,
        audio_caps: p.audio_caps,
        outscale: p.outscale,
        resync_limit: p.resync_limit,
        index_size: p.index_size,
        preframes: p.preframes,
        feedpool: p.feedpool,
        feedbuffer: p.feedbuffer,
    }
}

/// Маппинг хэндла B063 → минимальный хэндл B055 (format.c трогает только
/// `stereo`/`sampling_frequency`/`p`/`af`/`buffer{data,fill}`/`err`).
fn fmt_handle(mh: &Mpg123Handle) -> w3_b055::Mpg123Handle {
    w3_b055::Mpg123Handle {
        stereo: mh.stereo,
        sampling_frequency: mh.sampling_frequency,
        p: fmt_parm(&mh.p),
        af: w3_b055::AudioFormat {
            encoding: mh.af.encoding,
            encsize: mh.af.encsize,
            dec_enc: mh.af.dec_enc,
            dec_encsize: mh.af.dec_encsize,
            channels: mh.af.channels,
            rate: mh.af.rate,
        },
        buffer: w3_b055::OutBuffer {
            data: mh.buffer.data.clone(),
            fill: mh.buffer.fill,
        },
        err: mh.err,
    }
}

/// Обратная запись `af`+`err` из временного хэндла B055 в хэндл B063.
fn fmt_back(mh: &mut Mpg123Handle, f: &w3_b055::Mpg123Handle) {
    mh.af.encoding = f.af.encoding;
    mh.af.encsize = f.af.encsize;
    mh.af.dec_enc = f.af.dec_enc;
    mh.af.dec_encsize = f.af.dec_encsize;
    mh.af.channels = f.af.channels;
    mh.af.rate = f.af.rate;
    mh.err = f.err;
}

/// `frame_ins2outs` (frame.c): только `down_sample == 0`, иначе 0 —
/// дословно как в компактной сборке C.
fn ins2outs_local(mh: &Mpg123Handle, ins: MpgOffT) -> MpgOffT {
    if mh.down_sample == 0 {
        ins >> mh.down_sample
    } else {
        0
    }
}

/// `frame_offset` (frame.c); деление на `spf<<0` при `spf==0` в C — UB,
/// здесь нейтральный 0.
fn offset_local(mh: &Mpg123Handle, outs: MpgOffT) -> MpgOffT {
    if mh.down_sample == 0 {
        let d = mh.spf >> mh.down_sample;
        if d == 0 {
            0
        } else {
            outs / d
        }
    } else {
        0
    }
}

/// `ignoreframe(fr)` (static, frame.c).
fn ignoreframe_local(mh: &Mpg123Handle) -> MpgOffT {
    let mut preshift = mh.p.preframes;
    if mh.lay == 3 && preshift < 1 {
        preshift = 1;
    }
    if mh.lay != 3 && preshift > 2 {
        preshift = 2;
    }
    mh.firstframe - preshift
}

/// `frame_gapless_init(fr, framecount, bskip, eskip)` (frame.c).
fn gapless_init_local(mh: &mut Mpg123Handle, framecount: MpgOffT, bskip: MpgOffT, eskip: MpgOffT) {
    mh.gapless_frames = framecount;
    if mh.gapless_frames > 0 && bskip >= 0 && eskip >= 0 {
        mh.begin_s = bskip + GAPLESS_DELAY;
        mh.end_s = framecount * mh.spf - eskip + GAPLESS_DELAY;
    } else {
        mh.begin_s = 0;
        mh.end_s = 0;
    }
    mh.begin_os = 0;
    mh.end_os = 0;
    mh.fullend_os = 0;
}

/// `fi_resize` (index.c, по `w3_b059`): shrink при уменьшении, рост —
/// через `try_reserve_exact` (неудача = -1, старый блок сохранён).
fn index_resize_local(fi: &mut FrameIndex, newsize: usize) -> i32 {
    if newsize == fi.size {
        return 0;
    }
    if newsize > 0 && newsize < fi.size {
        while fi.fill > newsize {
            // fi_shrink: step*2, fill/2, данные вниз, next пересчитать.
            if fi.fill < 2 {
                break;
            }
            fi.step = fi.step.wrapping_mul(2);
            fi.fill /= 2;
            for c in 0..fi.fill {
                // `data` короче `fill` (ручная порча полей) — нейтральный 0
                // вместо паники; в нормальном потоке обе длины согласованы.
                let v = fi.data.get(2 * c).copied().unwrap_or(0);
                if let Some(slot) = fi.data.get_mut(c) {
                    *slot = v;
                }
            }
            fi.next = fi.fill as MpgOffT * fi.step;
        }
    }
    if newsize == 0 {
        fi.data.clear();
        fi.data.shrink_to_fit();
    } else if newsize > fi.data.len() {
        if fi.data.try_reserve_exact(newsize - fi.data.len()).is_err() {
            return -1;
        }
        fi.data.resize(newsize, 0);
    } else if newsize < fi.data.len() {
        fi.data.truncate(newsize);
    }
    fi.size = newsize;
    if fi.fill > fi.size {
        fi.fill = fi.size;
    }
    fi.next = fi.fill as MpgOffT * fi.step;
    0
}

/// `frame_index_setup(fr)` (frame.c) на полях этого хэндла.
fn index_setup_local(mh: &mut Mpg123Handle) -> i32 {
    if mh.p.index_size >= 0 {
        mh.index.grow_size = 0;
        if index_resize_local(&mut mh.index, mh.p.index_size as usize) == 0 {
            MPG123_OK
        } else {
            MPG123_ERR
        }
    } else {
        mh.index.grow_size = (-mh.p.index_size) as usize;
        let grow_size = mh.index.grow_size;
        if mh.index.size < grow_size {
            if index_resize_local(&mut mh.index, grow_size) == 0 {
                MPG123_OK
            } else {
                MPG123_ERR
            }
        } else {
            MPG123_OK
        }
    }
}

/// `frame_fixed_reset(fr)` (static, frame.c) + `open_bad` в токен-модели:
/// `rd = 0` (bad_reader), `rdat.filelen = -1`.
fn fixed_reset_local(mh: &mut Mpg123Handle) {
    mh.rd = 0;
    mh.rdat.filelen = -1;
    mh.to_decode = FALSE;
    mh.to_ignore = FALSE;
    mh.metaflags = 0;
    mh.outblock = 0;
    mh.num = -1;
    mh.input_offset = -1;
    mh.playnum = -1;
    mh.state_flags = FRAME_ACCURATE;
    mh.silent_resync = 0;
    mh.audio_start = 0;
    mh.clip = 0;
    mh.oldhead = 0;
    mh.firsthead = 0;
    mh.vbr = MPG123_CBR;
    mh.abr_rate = 0;
    mh.track_frames = 0;
    mh.track_samples = -1;
    mh.framesize = 0;
    mh.mean_frames = 0;
    mh.mean_framesize = 0.0;
    mh.freesize = 0;
    mh.lastscale = -1.0;
    mh.rva.level = [-1, -1];
    mh.rva.gain = [0.0, 0.0];
    mh.rva.peak = [0.0, 0.0];
    mh.fsizeold = 0;
    mh.firstframe = 0;
    mh.ignoreframe = mh.firstframe - mh.p.preframes;
    mh.header_change = 0;
    mh.lastframe = -1;
    mh.fresh = 1;
    mh.new_format = 0;
    gapless_init_local(mh, -1, 0, 0);
    mh.lastoff = 0;
    mh.firstoff = 0;
    mh.bo = 1;
    mh.halfphase = 0;
    mh.error_protection = 0;
    mh.freeformat_framesize = -1;
}

/// `frame_buffers_reset(fr)` (frame.c) в offset-модели B063:
/// `bsbuf`/`bsbufold` — смещения 0 в `bsspace[bsnum]`.
fn buffers_reset_local(mh: &mut Mpg123Handle) -> i32 {
    mh.buffer.fill = 0;
    mh.bsnum = 0;
    mh.bsbuf = 0;
    mh.bsbufold = 0;
    mh.bitreservoir = 0;
    for b in &mut mh.rawbuffs {
        *b = 0;
    }
    mh.bsspace = [[0; MAXFRAMESIZE + 512]; 2];
    mh.ssave = [0; 34];
    mh.hybrid_blc = [0, 0];
    mh.hybrid_block = [[[0.0; 576]; 2]; 2];
    0
}

/// `frame_buffers(fr)` (frame.c, по `w3_b056`): размеры декодовых буферов.
/// Отклонение offset-модели: `short_buffs`/`float_buffs` (Vec<Vec>) не трогаем.
fn alloc_decode_buffers_local(mh: &mut Mpg123Handle) {
    let buffssize: i32 = 4352 + 15;
    if !mh.rawbuffs.is_empty() && mh.rawbuffss != buffssize {
        mh.rawbuffs.clear();
        mh.rawbuffss = 0;
    }
    if mh.rawbuffs.is_empty() {
        mh.rawbuffs = vec![0; buffssize as usize];
    }
    mh.rawbuffss = buffssize;
    let decwin_size: i32 = ((512 + 32) * std::mem::size_of::<f32>()) as i32;
    if !mh.rawdecwin.is_empty() && mh.rawdecwins != decwin_size {
        mh.rawdecwin.clear();
    }
    if mh.rawdecwin.is_empty() {
        mh.rawdecwin = vec![0; decwin_size as usize];
    }
    mh.rawdecwins = decwin_size;
    if mh.decwin.is_empty() {
        mh.decwin = vec![0.0; 512 + 32];
    }
    if mh.layerscratch.is_empty() {
        mh.layerscratch = vec![0.0; 2 * SBLIMIT as usize * SSLIMIT as usize * 2];
    }
}

/// Пересборка decode-окна делегированием в `w3_b068::make_decode_tables`.
fn make_decwin_local(mh: &mut Mpg123Handle) {
    let mut st = w3_b068::DecodeWindowState::new();
    st.lastscale = mh.lastscale;
    st.outscale = mh.p.outscale;
    let n = mh.decwin.len().min(st.decwin.len());
    st.decwin[..n].copy_from_slice(&mh.decwin[..n]);
    w3_b068::make_decode_tables(&mut st);
    mh.decwin = st.decwin.to_vec();
}

/// Всё, что `mpg123.c` берёт из соседних файлов libmpg:
/// frame.c (`frame_*`, `do_rva`), parse.c (`read_frame`, `frame_freq`,
/// `mpg123_spf` — последний здесь не дёргается), format.c
/// (`frame_output_format`, `invalidate_format`, `postprocess_buffer`,
/// `decoder_synth_bytes`, `samples_to_bytes`, `bytes_to_samples`,
/// `outblock_bytes`), reader.c (`reader_close`=`rd->close`,
/// `reader_seek_frame`=`rd->seek_frame`, `open_feed`, `open_stream_handle`,
/// `feed_more`, `bc_poolsize`), index.c (`frame_index_setup`),
/// synth.c (`init_synth`, `set_synth_functions`), layer3.c (`init_layer3`,
/// `do_layer` → layer1/2/3), tabinit.c (`prepare_decode_tables`).
/// DCT12/36/64 (dct*.c) — отдельные методы: их дёргает реализация `do_layer`
/// у бэкенда, а не этот файл.
///
/// Нейтральные дефолты (REALIZATION): каждый метод имеет безопасную
/// реализацию-заменитель без паник — no-op для void, [`MPG123_OK`] для
/// setup-возвратов, [`MPG123_ERR`] там, где «OK» врало бы (нет ридера/
/// синта), [`MPG123_NEED_MORE`] у `read_frame`. Форматные чистые функции
/// делегируют в `w3_b055` уже в дефолтах. Реальный бэкенд переопределяет
/// нужное; [`TodoBackend`] переопределяет frame.c/DCT-часть поверх дефолтов.
pub trait Mpg123Backend {
    /// `init_layer3()` (layer3.c). Дефолт: no-op (таблицы B060 — значение
    /// без хранилища в этом хэндле).
    fn init_layer3(&mut self) {}
    /// `prepare_decode_tables()` (tabinit.c). Дефолт: no-op (B068 — значение
    /// `CosTables`, в хэндле B063 cos-таблиц нет).
    fn prepare_decode_tables(&mut self) {}
    /// `frame_init_par(fr, mp)` (frame.c). Дефолт: только копия параметров.
    fn frame_init_par(&mut self, mh: &mut Mpg123Handle, mp: Option<&Mpg123Parm>) {
        if let Some(mp) = mp {
            mh.p = *mp;
        }
    }
    /// `init_synth(fr)` (synth.c). Дефолт: no-op.
    fn init_synth(&mut self, _mh: &mut Mpg123Handle) {}
    /// `frame_index_setup(fr)` (frame.c/index.c). Дефолт: [`MPG123_OK`].
    fn frame_index_setup(&mut self, _mh: &mut Mpg123Handle) -> i32 {
        MPG123_OK
    }
    /// `bc_poolsize(&mh->rdat.buffer, pool, bufblock)` (reader.c).
    /// Дефолт = тело B065: только два поля пула.
    fn bc_poolsize(&mut self, mh: &mut Mpg123Handle, pool_size: usize, bufblock: usize) {
        mh.rdat.buffer.pool_size = pool_size;
        mh.rdat.buffer.bufblock = bufblock;
    }
    /// `mh->rd->close(mh)` (reader.c), только если `close != NULL`.
    /// Дефолт: no-op (ридера у нейтрального бэкенда нет).
    fn reader_close(&mut self, _mh: &mut Mpg123Handle) {}
    /// `invalidate_format(&mh->af)` (format.c) — делегирование в `w3_b055`.
    fn invalidate_format(&mut self, af: &mut AudioFormat) {
        let mut f = w3_b055::AudioFormat {
            encoding: af.encoding,
            encsize: af.encsize,
            dec_enc: af.dec_enc,
            dec_encsize: af.dec_encsize,
            channels: af.channels,
            rate: af.rate,
        };
        w3_b055::invalidate_format(&mut f);
        af.encoding = f.encoding;
        af.channels = f.channels;
        af.rate = f.rate;
    }
    /// `frame_reset(mh)` (frame.c). Дефолт: сброс `fill` + [`MPG123_OK`].
    fn frame_reset(&mut self, mh: &mut Mpg123Handle) -> i32 {
        mh.buffer.fill = 0;
        MPG123_OK
    }
    /// `frame_exit(mh)` (frame.c): освободить буферы кадра. Дефолт: no-op.
    fn frame_exit(&mut self, _mh: &mut Mpg123Handle) {}
    /// `open_stream_handle(mh, iohandle)` (reader.c).
    /// Дефолт: [`MPG123_ERR`] — нейтральный бэкенд поток не открывает.
    fn open_stream_handle(&mut self, _mh: &mut Mpg123Handle, _iohandle: *mut c_void) -> i32 {
        MPG123_ERR
    }
    /// `open_feed(mh)` (reader.c). Дефолт: [`MPG123_ERR`] (см. выше).
    fn open_feed(&mut self, _mh: &mut Mpg123Handle) -> i32 {
        MPG123_ERR
    }
    /// `frame_freq(mh)` (parse.c), `long`. Дефолт: 0 (неизвестно).
    fn frame_freq(&mut self, _mh: &mut Mpg123Handle) -> i64 {
        0
    }
    /// `frame_output_format(mh)` (format.c): <0 ошибка, 1 = формат сменился.
    /// Дефолт делегирует в `w3_b055` (формат не сменился при нулевых caps =
    /// честный [`MPG123_ERR`] оттуда).
    fn frame_output_format(&mut self, mh: &mut Mpg123Handle) -> i32 {
        // Гарды прекондиций B055 (иначе паника): каналы обязаны быть 1..=2
        // (эффективные — с FORCE_MONO/STEREO), индекс частоты 0..9,
        // `down_sample` — допустимый шифтер для `freq >> down_sample`.
        let mut channels = mh.stereo;
        if mh.p.flags & MPG123_FORCE_MONO != 0 {
            channels = 1;
        }
        if mh.p.flags & MPG123_FORCE_STEREO != 0 {
            channels = 2;
        }
        if !(1..=2).contains(&channels)
            || !(0..9).contains(&mh.sampling_frequency)
            || !(0..=30).contains(&mh.p.down_sample)
        {
            mh.err = MPG123_BAD_OUTFORMAT;
            return MPG123_ERR;
        }
        let mut f = fmt_handle(mh);
        let r = w3_b055::frame_output_format(&mut f);
        fmt_back(mh, &f);
        r
    }
    /// `set_synth_functions(mh)` (synth.c). Дефолт: [`MPG123_ERR`] — синта нет.
    fn set_synth_functions(&mut self, _mh: &mut Mpg123Handle) -> i32 {
        MPG123_ERR
    }
    /// `frame_outbuffer(mh)` (frame.c). Дефолт: [`MPG123_OK`] (буфер не трогаем).
    fn frame_outbuffer(&mut self, _mh: &mut Mpg123Handle) -> i32 {
        MPG123_OK
    }
    /// `do_rva(mh)` (frame.c). Дефолт: no-op.
    fn do_rva(&mut self, _mh: &mut Mpg123Handle) {}
    /// `outblock_bytes(mh, s)` (format.c) — делегирование в `w3_b055`.
    fn outblock_bytes(&mut self, mh: &mut Mpg123Handle, s: MpgOffT) -> MpgOffT {
        w3_b055::outblock_bytes(&fmt_handle(mh), s)
    }
    /// `read_frame(mh)` (parse.c): 1 = кадр прочитан, 0/отриц. — конец/ошибка,
    /// [`MPG123_NEED_MORE`] — нужно ещё входных данных.
    /// Дефолт: [`MPG123_NEED_MORE`] (входного источника у нейтрального бэкенда нет).
    fn read_frame(&mut self, _mh: &mut Mpg123Handle) -> i32 {
        MPG123_NEED_MORE
    }
    /// `(mh->do_layer)(mh)` (layer1/2/3.c): возвращает прирост `clip`.
    /// Дефолт: 0 (кадр не декодируется; драйвер добьёт буфер нулями).
    fn do_layer(&mut self, _mh: &mut Mpg123Handle) -> i32 {
        0
    }
    /// `frame_skip(mh)` (frame.c). Дефолт: no-op (set_pointer B064 не сведён).
    fn frame_skip(&mut self, _mh: &mut Mpg123Handle) {}
    /// `frame_gapless_realinit(mh)` (frame.c). Дефолт: no-op.
    fn frame_gapless_realinit(&mut self, _mh: &mut Mpg123Handle) {}
    /// `frame_set_frameseek(mh, fe)` (frame.c). Дефолт: no-op.
    fn frame_set_frameseek(&mut self, _mh: &mut Mpg123Handle, _fe: MpgOffT) {}
    /// `frame_gapless_update(mh, total_samples)` (frame.c). Дефолт: no-op.
    fn frame_gapless_update(&mut self, _mh: &mut Mpg123Handle, _total_samples: MpgOffT) {}
    /// `frame_outs(mh, num)` (frame.c): выходные сэмплы до кадра `num`.
    /// Дефолт = тело C: только `down_sample == 0`, иначе 0.
    fn frame_outs(&mut self, mh: &mut Mpg123Handle, num: MpgOffT) -> MpgOffT {
        if mh.down_sample == 0 {
            (mh.spf >> mh.down_sample) * num
        } else {
            0
        }
    }
    /// `bytes_to_samples(mh, b)` (format.c) — делегирование в `w3_b055`;
    /// при `encsize`/`channels` == 0 нейтральный 0 вместо деления на ноль.
    fn bytes_to_samples(&mut self, mh: &mut Mpg123Handle, b: MpgOffT) -> MpgOffT {
        if mh.af.encsize == 0 || mh.af.channels == 0 {
            return 0;
        }
        w3_b055::bytes_to_samples(&fmt_handle(mh), b)
    }
    /// `samples_to_bytes(mh, s)` (format.c) — делегирование в `w3_b055`.
    fn samples_to_bytes(&mut self, mh: &mut Mpg123Handle, s: MpgOffT) -> MpgOffT {
        w3_b055::samples_to_bytes(&fmt_handle(mh), s)
    }
    /// `frame_expect_outsamples(mh)` (frame.c). Дефолт = тело C (см. `frame_outs`).
    fn frame_expect_outsamples(&mut self, mh: &mut Mpg123Handle) -> MpgOffT {
        if mh.down_sample == 0 {
            mh.spf >> mh.down_sample
        } else {
            0
        }
    }
    /// `decoder_synth_bytes(mh, s)` (format.c) — делегирование в `w3_b055`.
    fn decoder_synth_bytes(&mut self, mh: &mut Mpg123Handle, s: MpgOffT) -> MpgOffT {
        w3_b055::decoder_synth_bytes(&fmt_handle(mh), s)
    }
    /// `postprocess_buffer(mh)` (format.c) — делегирование в `w3_b055`
    /// (конверсия signed16→unsigned16 над `data[..fill]`).
    fn postprocess_buffer(&mut self, mh: &mut Mpg123Handle) {
        let mut f = fmt_handle(mh);
        // B055 индексирует `data[..fill]` парами — кламп вместо паники.
        f.buffer.fill = f.buffer.fill.min(f.buffer.data.len());
        w3_b055::postprocess_buffer(&mut f);
        mh.buffer.data = f.buffer.data;
    }
    /// `feed_more(mh, in, count)` (reader.c): 0 = OK.
    /// Дефолт: [`MPG123_ERR`] — принимать вход некуда.
    fn feed_more(&mut self, _mh: &mut Mpg123Handle, _input: &[u8]) -> i32 {
        MPG123_ERR
    }
    /// `mh->rd->seek_frame(mh, num)` (reader.c).
    /// Дефолт: [`MPG123_ERR`] — ридера нет.
    fn reader_seek_frame(&mut self, _mh: &mut Mpg123Handle, _num: MpgOffT) -> i32 {
        MPG123_ERR
    }
    /// `frame_set_seek(mh, sp)` (frame.c). Дефолт: no-op.
    fn frame_set_seek(&mut self, _mh: &mut Mpg123Handle, _sp: MpgOffT) {}
    /// `frame_buffers_reset(mh)` (frame.c).
    /// Дефолт: сброс `fill` + [`MPG123_OK`].
    fn frame_buffers_reset(&mut self, mh: &mut Mpg123Handle) -> i32 {
        mh.buffer.fill = 0;
        MPG123_OK
    }

    /// `dct36(inbuf, o1, o2, wintab, tsbuf)` (dct36.c).
    /// Дефолт: no-op (выходы не трогаются).
    fn dct36(
        &mut self,
        _inbuf: &[f32],
        _o1: &mut [f32],
        _o2: &mut [f32],
        _wintab: &[f32],
        _tsbuf: &mut [f32],
    ) {
    }
    /// `dct12(in, rawout1, rawout2, wi, ts)` (dct36.c). Дефолт: no-op.
    fn dct12(
        &mut self,
        _input: &[f32],
        _rawout1: &mut [f32],
        _rawout2: &mut [f32],
        _wi: &[f32],
        _ts: &mut [f32],
    ) {
    }
    /// `dct64(out0, out1, samples)` (dct64.c). Дефолт: no-op.
    fn dct64(&mut self, _out0: &mut [f32], _out1: &mut [f32], _samples: &[f32]) {}
}

/// Адаптер бэкенда поверх соседних батчей + локальная frame.c-логика.
/// Имя сохранено для совместимости API (ранее — PASS-1 стаб с паникой);
/// теперь: DCT — `w3_b052`/`w3_b053`, формат — дефолты трейта (`w3_b055`),
/// окно синта — `w3_b068`, frame.c/index — локальные тела по C (см. шапку
/// секции). Внешние ридер/layer-вызовы наследуют нейтральные дефолты трейта.
pub struct TodoBackend;

/// Синоним, отражающий фактическую роль типа после REALIZATION.
pub type NeutralBackend = TodoBackend;

impl Mpg123Backend for TodoBackend {
    /// `frame_init_par(fr, mp)` (frame.c) тело-в-тело (в offset-модели):
    /// сброс буферов/ридерных fn-указателей, параметры (с `mpg123_fmt_all`
    /// из B055 при `mp=None`, как `frame_default_parm` в C), `bc_prepare`
    /// поля пула, `frame_fixed_reset`, `fi_init` + `frame_index_setup`.
    fn frame_init_par(&mut self, mh: &mut Mpg123Handle, mp: Option<&Mpg123Parm>) {
        mh.own_buffer = TRUE;
        mh.buffer.data.clear();
        mh.buffer.rdata.clear();
        mh.buffer.p = 0;
        mh.buffer.fill = 0;
        mh.buffer.size = 0;
        mh.rawbuffs.clear();
        mh.rawbuffss = 0;
        mh.rawdecwin.clear();
        mh.rawdecwins = 0;
        mh.layerscratch.clear();
        mh.xing_toc.clear();
        self.invalidate_format(&mut mh.af);
        mh.rdat.r_read = None;
        mh.rdat.r_lseek = None;
        mh.rdat.iohandle = std::ptr::null_mut();
        mh.rdat.r_read_handle = None;
        mh.rdat.r_lseek_handle = None;
        mh.rdat.cleanup_handle = None;
        mh.wrapperdata = std::ptr::null_mut();
        mh.wrapperclean = None;
        mh.decoder_change = 1;
        mh.err = MPG123_OK;
        if let Some(mp) = mp {
            mh.p = *mp;
        } else {
            mh.p = Mpg123Parm::default();
            let mut fp = fmt_parm(&mh.p);
            w3_b055::mpg123_fmt_all(&mut fp);
            mh.p.audio_caps = fp.audio_caps;
        }
        // bc_prepare (reader.c): только учёт пула (тело B065 `poolsize`).
        mh.rdat.buffer.pool_size = mh.p.feedpool.max(0) as usize;
        mh.rdat.buffer.bufblock = mh.p.feedbuffer.max(0) as usize;
        mh.down_sample = 0;
        fixed_reset_local(mh);
        mh.synth = 0;
        mh.synth_stereo = 0;
        mh.synth_mono = 0;
        mh.make_decode_tables = 0;
        mh.index = FrameIndex {
            step: 1,
            ..Default::default()
        };
        let _ = index_setup_local(mh);
    }

    /// `init_synth(fr)` (synth.c, B067 `SYNTH_BASE`): все токены таблиц —
    /// 1to1/с16 (токен 1); выбор активной функции — `set_synth_functions`.
    fn init_synth(&mut self, mh: &mut Mpg123Handle) {
        mh.synths = SynthTables {
            plain: [[1; 1]; 2],
            stereo: [[1; 1]; 2],
            mono2stereo: [[1; 1]; 2],
            mono: [[1; 1]; 2],
        };
    }

    /// `frame_index_setup` — локальное тело frame.c/index.c.
    fn frame_index_setup(&mut self, mh: &mut Mpg123Handle) -> i32 {
        index_setup_local(mh)
    }

    /// `frame_freq` — делегирование в B055 (`FREQS[sampling_frequency]`);
    /// индекс вне 0..9: нейтральный 0 вместо паники B055.
    fn frame_freq(&mut self, mh: &mut Mpg123Handle) -> i64 {
        if (0..9).contains(&mh.sampling_frequency) {
            w3_b055::frame_freq(&fmt_handle(mh))
        } else {
            0
        }
    }

    /// `set_synth_functions(fr)` (synth.c, по B067): нужен ENC_16 в
    /// `dec_enc`; токены plain/stereo/mono по `down_sample`/`channels`;
    /// аллокация декодовых буферов + пересборка окна через B068.
    fn set_synth_functions(&mut self, mh: &mut Mpg123Handle) -> i32 {
        if mh.af.dec_enc & MPG123_ENC_16 == 0 {
            return MPG123_ERR;
        }
        let ri = (mh.down_sample.max(0) as usize).min(1);
        mh.synth = mh.synths.plain[ri][0];
        mh.synth_stereo = mh.synths.stereo[ri][0];
        mh.synth_mono = if mh.af.channels == 2 {
            mh.synths.mono2stereo[ri][0]
        } else {
            mh.synths.mono[ri][0]
        };
        alloc_decode_buffers_local(mh);
        mh.make_decode_tables = 1;
        make_decwin_local(mh);
        0
    }

    /// `frame_outbuffer(fr)` (frame.c) в Vec-модели: чужой малый буфер —
    /// `BAD_BUFFER`/`ERR` как в C; свой — размер `outblock`, `fill` сброшен.
    fn frame_outbuffer(&mut self, mh: &mut Mpg123Handle) -> i32 {
        let size = mh.outblock;
        if mh.own_buffer == 0 && mh.buffer.size < size {
            mh.err = MPG123_BAD_BUFFER;
            return MPG123_ERR;
        }
        if !mh.buffer.rdata.is_empty() && mh.buffer.size != size {
            mh.buffer.rdata.clear();
        }
        mh.buffer.size = size;
        if mh.buffer.rdata.is_empty() {
            mh.buffer.rdata = vec![0; size + 15];
        } else if mh.buffer.rdata.len() < size + 15 {
            mh.buffer.rdata.resize(size + 15, 0);
        }
        if mh.buffer.data.len() < size {
            mh.buffer.data.resize(size, 0);
        }
        mh.own_buffer = TRUE;
        mh.buffer.fill = 0;
        mh.buffer.p = 0;
        MPG123_OK
    }

    /// `do_rva(mh)` (frame.c): gain/peak из `rva` по `p.rva`, пересборка
    /// окна через B068 только при включённом токене `make_decode_tables`.
    fn do_rva(&mut self, mh: &mut Mpg123Handle) {
        let (mut peak, mut gain, mut ok) = (-1.0f64, 0.0f64, 0i32);
        if mh.p.rva != 0 {
            let rt = if mh.p.rva == 2 && mh.rva.level[1] != -1 {
                1usize
            } else {
                0usize
            };
            if mh.rva.level[rt] != -1 {
                peak = mh.rva.peak[rt] as f64;
                gain = mh.rva.gain[rt] as f64;
                ok = 1;
            }
        }
        let rvafact = if ok == 1 { 10f64.powf(gain / 20.0) } else { 1.0 };
        let mut newscale = mh.p.outscale * rvafact;
        if peak * newscale > 1.0 {
            newscale = 1.0 / peak;
        }
        if newscale != mh.lastscale || mh.decoder_change != 0 {
            mh.lastscale = newscale;
            if mh.make_decode_tables != 0 {
                make_decwin_local(mh);
            }
        }
    }

    /// `frame_reset(mh)` (frame.c): buffers_reset + fixed_reset +
    /// free_toc + fi_reset.
    fn frame_reset(&mut self, mh: &mut Mpg123Handle) -> i32 {
        buffers_reset_local(mh);
        fixed_reset_local(mh);
        mh.xing_toc.clear();
        mh.index.fill = 0;
        mh.index.step = 1;
        mh.index.next = 0;
        0
    }

    /// `frame_exit(mh)` (frame.c): освободить буферы кадра/индекс/TOC,
    /// `bc_cleanup` пула. Wrapper-cleanup — на вызывающем (внешний) коде:
    /// здесь только обнуление ссылки, функцию не дёргаем.
    fn frame_exit(&mut self, mh: &mut Mpg123Handle) {
        mh.buffer.rdata.clear();
        mh.buffer.data.clear();
        mh.buffer.p = 0;
        mh.buffer.fill = 0;
        mh.buffer.size = 0;
        mh.rawbuffs.clear();
        mh.rawbuffss = 0;
        mh.rawdecwin.clear();
        mh.rawdecwins = 0;
        mh.decwin.clear();
        mh.layerscratch.clear();
        mh.xing_toc.clear();
        mh.index = FrameIndex {
            step: 1,
            ..Default::default()
        };
        mh.rdat.buffer.pool = 0;
        mh.rdat.buffer.pool_fill = 0;
    }

    /// `frame_gapless_realinit(mh)` (frame.c) через `ins2outs_local`.
    fn frame_gapless_realinit(&mut self, mh: &mut Mpg123Handle) {
        mh.begin_os = ins2outs_local(mh, mh.begin_s);
        mh.end_os = ins2outs_local(mh, mh.end_s);
        if mh.gapless_frames > 0 {
            mh.fullend_os = ins2outs_local(mh, mh.gapless_frames * mh.spf);
        } else {
            mh.fullend_os = 0;
        }
    }

    /// `frame_set_frameseek(mh, fe)` (frame.c) тело-в-тело на локальных
    /// `offset_local`/`frame_outs`-дефолте/`ignoreframe_local`.
    fn frame_set_frameseek(&mut self, mh: &mut Mpg123Handle, fe: MpgOffT) {
        mh.firstframe = fe;
        if mh.p.flags & MPG123_GAPLESS != 0 && mh.gapless_frames > 0 {
            let beg_f = offset_local(mh, mh.begin_os);
            if fe <= beg_f {
                mh.firstframe = beg_f;
                mh.firstoff = mh.begin_os - self.frame_outs(mh, beg_f);
            } else {
                mh.firstoff = 0;
            }
            if mh.end_os > 0 {
                mh.lastframe = offset_local(mh, mh.end_os);
                mh.lastoff = mh.end_os - self.frame_outs(mh, mh.lastframe);
            } else {
                mh.lastframe = -1;
                mh.lastoff = 0;
            }
        } else {
            mh.firstoff = 0;
            mh.lastoff = 0;
            mh.lastframe = -1;
        }
        mh.ignoreframe = ignoreframe_local(mh);
    }

    /// `frame_gapless_update(mh, total)` (frame.c).
    fn frame_gapless_update(&mut self, mh: &mut Mpg123Handle, total_samples: MpgOffT) {
        let gapless_samples = mh.gapless_frames * mh.spf;
        if mh.gapless_frames < 1 {
            return;
        }
        if gapless_samples > total_samples {
            gapless_init_local(mh, -1, 0, 0);
            self.frame_gapless_realinit(mh);
            mh.lastframe = -1;
            mh.lastoff = 0;
        }
    }

    /// `frame_set_seek(mh, sp)` (frame.c).
    fn frame_set_seek(&mut self, mh: &mut Mpg123Handle, sp: MpgOffT) {
        mh.firstframe = offset_local(mh, sp);
        mh.ignoreframe = ignoreframe_local(mh);
        mh.firstoff = sp - self.frame_outs(mh, mh.firstframe);
    }

    /// `frame_buffers_reset(mh)` — локальное тело frame.c.
    fn frame_buffers_reset(&mut self, mh: &mut Mpg123Handle) -> i32 {
        buffers_reset_local(mh)
    }

    /// `dct36` — делегирование в `w3_b052` (вход копируется в scratch:
    /// B052 мутирует `inbuf` in-place, сигнатура B063 — `&[f32]`; выходы
    /// при этом идентичны, побочный эффект на вход не виден вызывающему).
    /// Короткие срезы — нейтральный no-op вместо паники индексов B052.
    fn dct36(
        &mut self,
        inbuf: &[f32],
        o1: &mut [f32],
        o2: &mut [f32],
        wintab: &[f32],
        tsbuf: &mut [f32],
    ) {
        if inbuf.len() < 18 || o1.len() < 18 || o2.len() < 18 || wintab.len() < 36 || tsbuf.len() < 576 {
            return;
        }
        let mut inp = inbuf.to_vec();
        w3_b052::dct36(&mut inp, o1, o2, wintab, tsbuf);
    }

    /// `dct12` — делегирование в `w3_b052` (`rawout1` копируется в scratch:
    /// B052 принимает `&[f32]`, B063 — `&mut [f32]`).
    fn dct12(
        &mut self,
        input: &[f32],
        rawout1: &mut [f32],
        rawout2: &mut [f32],
        wi: &[f32],
        ts: &mut [f32],
    ) {
        if input.len() < 18 || rawout1.len() < 18 || rawout2.len() < 18 || wi.len() < 18 || ts.len() < 576 {
            return;
        }
        let raw1 = rawout1.to_vec();
        w3_b052::dct12(input, &raw1, rawout2, wi, ts);
    }

    /// `dct64` — делегирование в `w3_b053`; гарды по его precondition
    /// (samples ≥ 64, out0 > 256, out1 > 240), иначе нейтральный no-op.
    fn dct64(&mut self, out0: &mut [f32], out1: &mut [f32], samples: &[f32]) {
        if samples.len() < 64 || out0.len() <= 256 || out1.len() <= 240 {
            return;
        }
        w3_b053::dct64(out0, out1, samples);
    }
}

// ---------------------------------------------------------------------------
// Жизненный цикл: init / exit / new / parnew / par / param / close / delete / open
// ---------------------------------------------------------------------------

/// `static int initialized` (mpg123.c:19).
static INITIALIZED: AtomicBool = AtomicBool::new(false);

/// `mpg123_init()` (mpg123.c). Проверка типов: C `sizeof(long) < 4` — здесь
/// `sizeof(i64)` (LP64 `long`); `IEEE_FLOAT`-блок в C выключен (`#ifdef`).
pub fn mpg123_init<B: Mpg123Backend>(b: &mut B) -> i32 {
    if std::mem::size_of::<i16>() != 2 || std::mem::size_of::<i64>() < 4 {
        return MPG123_BAD_TYPES;
    }
    if INITIALIZED.load(Ordering::SeqCst) {
        return MPG123_OK;
    }
    b.init_layer3();
    b.prepare_decode_tables();
    INITIALIZED.store(true, Ordering::SeqCst);
    MPG123_OK
}

/// `mpg123_exit()` (mpg123.c): пустая; `initialized` в C НЕ сбрасывается.
pub fn mpg123_exit() {}

/// `mpg123_new(error)` (mpg123.c).
pub fn mpg123_new<B: Mpg123Backend>(b: &mut B, error: &mut i32) -> Option<Mpg123Handle> {
    mpg123_parnew(b, None, error)
}

/// `mpg123_parnew(mp, error)` (mpg123.c). `error=None` = NULL `int*`.
pub fn mpg123_parnew<B: Mpg123Backend>(
    b: &mut B,
    mp: Option<&Mpg123Parm>,
    error: &mut i32,
) -> Option<Mpg123Handle> {
    parnew_inner(b, mp, INITIALIZED.load(Ordering::SeqCst), error)
}

fn parnew_inner<B: Mpg123Backend>(
    b: &mut B,
    mp: Option<&Mpg123Parm>,
    initialized: bool,
    error: &mut i32,
) -> Option<Mpg123Handle> {
    let mut err = MPG123_OK;
    let mut fr: Option<Mpg123Handle> = if initialized {
        Some(Mpg123Handle::new())
    } else {
        err = MPG123_NOT_INITIALIZED;
        None
    };
    if let Some(mh) = fr.as_mut() {
        b.frame_init_par(mh, mp);
        b.init_synth(mh);
    }
    if fr.is_some() {
        fr.as_mut().unwrap().decoder_change = 1;
    } else if err == MPG123_OK {
        // malloc-failure ветка C: в Rust недостижима (new() не падает).
        err = MPG123_OUT_OF_MEM;
    }
    *error = err;
    fr
}

/// `mpg123_par(mp, key, val)` (mpg123.c): параметры на `mpg123_parm_t`.
/// NULL-`mp` в C — отдельный `BAD_PARS`; здесь `mp` — ссылка (см. [`mpg123_param`]).
pub fn mpg123_par(mp: &mut Mpg123Parm, key: i32, val: i64) -> i32 {
    let mut ret = MPG123_OK;
    match key {
        MPG123_VERBOSE => {
            mp.verbose = val as i32;
        }
        MPG123_FLAGS => {
            if ret == MPG123_OK {
                mp.flags = val;
            }
        }
        MPG123_ADD_FLAGS => {
            mp.flags |= val;
        }
        MPG123_REMOVE_FLAGS => {
            mp.flags &= !val;
        }
        MPG123_FORCE_RATE => {
            if val > 0 {
                ret = MPG123_BAD_RATE;
            }
        }
        MPG123_DOWN_SAMPLE => {
            if val != 0 {
                ret = MPG123_BAD_RATE;
            }
        }
        MPG123_RVA => {
            if val < 0 || val > MPG123_RVA_MAX as i64 {
                ret = MPG123_BAD_RVA;
            } else {
                mp.rva = val as i32;
            }
        }
        MPG123_DOWNSPEED => {
            mp.halfspeed = if val < 0 { 0 } else { val };
        }
        MPG123_UPSPEED => {
            mp.doublespeed = if val < 0 { 0 } else { val };
        }
        MPG123_OUTSCALE => {
            mp.outscale = val as f64 / SHORT_SCALE as f64;
        }
        MPG123_TIMEOUT => {
            if val > 0 {
                ret = MPG123_NO_TIMEOUT;
            }
        }
        MPG123_RESYNC_LIMIT => {
            mp.resync_limit = val;
        }
        MPG123_INDEX_SIZE => {
            mp.index_size = val;
        }
        MPG123_PREFRAMES => {
            if val >= 0 {
                mp.preframes = val;
            } else {
                ret = MPG123_BAD_VALUE;
            }
        }
        MPG123_FEEDPOOL => {
            if val >= 0 {
                mp.feedpool = val;
            } else {
                ret = MPG123_BAD_VALUE;
            }
        }
        MPG123_FEEDBUFFER => {
            if val > 0 {
                mp.feedbuffer = val;
            } else {
                ret = MPG123_BAD_VALUE;
            }
        }
        // В т.ч. MPG123_START_FRAME / MPG123_DECODE_FRAMES: в C своего
        // case нет, падает в default.
        _ => {
            ret = MPG123_BAD_PARAM;
        }
    }
    ret
}

/// `mpg123_param(mh, key, val)` (mpg123.c). NULL-`mh` исчезает (ссылка).
pub fn mpg123_param<B: Mpg123Backend>(mh: &mut Mpg123Handle, b: &mut B, key: i32, val: i64) -> i32 {
    let r0 = mpg123_par(&mut mh.p, key, val);
    if r0 != MPG123_OK {
        mh.err = r0;
        return MPG123_ERR;
    }
    let mut r = r0;
    if key == MPG123_INDEX_SIZE {
        r = b.frame_index_setup(mh);
        if r != MPG123_OK {
            mh.err = MPG123_INDEX_FAIL;
        }
    }
    if key == MPG123_FEEDPOOL || key == MPG123_FEEDBUFFER {
        b.bc_poolsize(mh, mh.p.feedpool as usize, mh.p.feedbuffer as usize);
    }
    r
}

/// `mpg123_close(mh)` (mpg123.c).
pub fn mpg123_close<B: Mpg123Backend>(mh: &mut Mpg123Handle, b: &mut B) -> i32 {
    // mh->rd is never NULL в C; здесь rd->close всегда через бэкенд.
    b.reader_close(mh);
    if mh.new_format != 0 {
        b.invalidate_format(&mut mh.af);
        mh.new_format = 0;
    }
    b.frame_reset(mh);
    MPG123_OK
}

/// `mpg123_delete(mh)` (mpg123.c): close + frame_exit + free (free = drop).
pub fn mpg123_delete<B: Mpg123Backend>(mh: Mpg123Handle, b: &mut B) {
    let mut mh = mh;
    mpg123_close(&mut mh, b);
    b.frame_exit(&mut mh);
}

/// `mpg123_open_handle(mh, iohandle)` (mpg123.c).
pub fn mpg123_open_handle<B: Mpg123Backend>(
    mh: &mut Mpg123Handle,
    b: &mut B,
    iohandle: *mut c_void,
) -> i32 {
    mpg123_close(mh, b);
    if mh.rdat.r_read_handle.is_none() {
        mh.err = MPG123_BAD_CUSTOM_IO;
        return MPG123_ERR;
    }
    b.open_stream_handle(mh, iohandle)
}

/// `mpg123_open_feed(mh)` (mpg123.c).
pub fn mpg123_open_feed<B: Mpg123Backend>(mh: &mut Mpg123Handle, b: &mut B) -> i32 {
    mpg123_close(mh, b);
    b.open_feed(mh)
}

/// `mpg123_replace_reader_handle(mh, fread, lseek, fclose)` (mpg123.c).
/// NULL-функции в C допустимы — здесь `Option`.
pub fn mpg123_replace_reader_handle<B: Mpg123Backend>(
    mh: &mut Mpg123Handle,
    b: &mut B,
    fread: Option<RReadHandleFn>,
    lseek: Option<RLseekHandleFn>,
    fclose: Option<CleanupHandleFn>,
) -> i32 {
    mpg123_close(mh, b);
    mh.rdat.r_read_handle = fread;
    mh.rdat.r_lseek_handle = lseek;
    mh.rdat.cleanup_handle = fclose;
    MPG123_OK
}

// ---------------------------------------------------------------------------
// decode_update / буферные помощники (mpg123.c)
// ---------------------------------------------------------------------------

/// `decode_update(mh)` (mpg123.c): обновить движок под новый формат/частоту.
/// Возвращает 0 или [`MPG123_ERR`] (-1).
pub fn decode_update<B: Mpg123Backend>(mh: &mut Mpg123Handle, b: &mut B) -> i32 {
    if mh.num < 0 {
        mh.err = MPG123_BAD_DECODER_SETUP;
        return MPG123_ERR;
    }
    mh.state_flags |= FRAME_FRESH_DECODER;
    let native_rate = b.frame_freq(mh);
    let bb = b.frame_output_format(mh);
    if bb < 0 {
        return MPG123_ERR;
    }
    if bb == 1 {
        mh.new_format = 1;
    }
    if mh.af.rate as i64 == native_rate {
        mh.down_sample = 0;
    } else if mh.af.rate as i64 == native_rate >> 1 {
        mh.down_sample = 1;
    } else if mh.af.rate as i64 == native_rate >> 2 {
        mh.down_sample = 2;
    } else {
        mh.down_sample = 3; // flexible (fixed) rate
    }
    match mh.down_sample {
        0 | 1 | 2 => {
            mh.down_sample_sblimit = SBLIMIT >> mh.down_sample;
            mh.outblock = b.outblock_bytes(mh, mh.spf >> mh.down_sample) as usize;
        }
        _ => {}
    }
    if mh.p.flags & MPG123_FORCE_MONO == 0 {
        mh.single = if mh.af.channels == 1 {
            SINGLE_MIX
        } else {
            SINGLE_STEREO
        };
    } else {
        mh.single = (mh.p.flags & MPG123_FORCE_MONO) as i32 - 1;
    }
    if b.set_synth_functions(mh) != 0 {
        return -1;
    }
    if b.frame_outbuffer(mh) != MPG123_OK {
        return -1;
    }
    b.do_rva(mh);
    0
}

/// `mpg123_safe_buffer()` (mpg123.c).
pub fn mpg123_safe_buffer() -> usize {
    std::mem::size_of::<f32>() * 2 * 1152
}

/// `mpg123_outblock(mh)` (mpg123.c): NULL-хэндл — `None`.
pub fn mpg123_outblock(mh: Option<&Mpg123Handle>) -> usize {
    if let Some(mh) = mh {
        if mh.outblock > 0 {
            return mh.outblock;
        }
    }
    mpg123_safe_buffer()
}

// ---------------------------------------------------------------------------
// Чтение следующего кадра: get_next_frame / init_track (mpg123.c)
// ---------------------------------------------------------------------------

fn get_next_frame<B: Mpg123Backend>(mh: &mut Mpg123Handle, b: &mut B) -> i32 {
    let mut change = mh.decoder_change;
    if mh.header_change > 1 && mh.num >= 0 {
        change = 1;
        mh.header_change = 0;
        if decode_update(mh, b) < 0 {
            return MPG123_ERR;
        }
    }
    loop {
        if mh.to_ignore != FALSE && mh.num < mh.firstframe && mh.num >= mh.ignoreframe {
            b.do_layer(mh);
            mh.buffer.fill = 0;
            mh.to_ignore = FALSE;
            mh.to_decode = FALSE;
        }
        mh.to_decode = FALSE;
        let bb = b.read_frame(mh);
        if bb == MPG123_NEED_MORE {
            return MPG123_NEED_MORE;
        } else if bb <= 0 {
            if bb == 0 || (mh.rdat.filelen >= 0 && mh.rdat.filepos == mh.rdat.filelen) {
                mh.track_frames = mh.num + 1;
                return MPG123_DONE;
            }
            return MPG123_ERR;
        }
        if mh.header_change > 1 {
            change = 1;
            mh.header_change = 0;
            if decode_update(mh, b) < 0 {
                return MPG123_ERR;
            }
        }
        mh.playnum += 1;
        if mh.num < mh.firstframe
            || (mh.p.doublespeed != 0 && mh.playnum % mh.p.doublespeed != 0)
        {
            if !(mh.to_ignore != FALSE && mh.num < mh.firstframe && mh.num >= mh.ignoreframe) {
                b.frame_skip(mh);
            }
        } else {
            break;
        }
    }
    if change != 0 {
        mh.decoder_change = 0;
        if mh.fresh != 0 {
            let mut bb = 0;
            b.frame_gapless_realinit(mh);
            b.frame_set_frameseek(mh, mh.num);
            mh.fresh = 0;
            if mh.num < mh.firstframe {
                bb = get_next_frame(mh, b);
            }
            if bb < 0 {
                return bb;
            }
        }
    }
    MPG123_OK
}

fn init_track<B: Mpg123Backend>(mh: &mut Mpg123Handle, b: &mut B) -> i32 {
    if track_need_init(mh) {
        let bb = get_next_frame(mh, b);
        if bb < 0 {
            return bb;
        }
    }
    0
}

/// `sample_adjust(mh, x)`: внутренний номер сэмпла -> внешний (mpg123.c).
fn sample_adjust(mh: &Mpg123Handle, x: MpgOffT) -> MpgOffT {
    if mh.p.flags & MPG123_GAPLESS != 0 {
        if x > mh.end_os {
            if x < mh.fullend_os {
                mh.end_os - mh.begin_os
            } else {
                x - (mh.fullend_os - mh.end_os + mh.begin_os)
            }
        } else {
            x - mh.begin_os
        }
    } else {
        x
    }
}

/// `sample_unadjust(mh, x)`: внешний -> внутренний (mpg123.c).
fn sample_unadjust(mh: &Mpg123Handle, x: MpgOffT) -> MpgOffT {
    if mh.p.flags & MPG123_GAPLESS != 0 {
        let mut s = x + mh.begin_os;
        if s >= mh.end_os {
            s += mh.fullend_os - mh.end_os;
        }
        s
    } else {
        x
    }
}

/// `frame_buffercheck(fr)` (mpg123.c): отрезать gapless-паддинги у буфера кадра.
fn frame_buffercheck<B: Mpg123Backend>(fr: &mut Mpg123Handle, b: &mut B) {
    if fr.state_flags & FRAME_ACCURATE == 0 {
        return;
    }
    if fr.gapless_frames > 0 && fr.num >= fr.gapless_frames {
        return;
    }
    if fr.lastframe > -1 && fr.num >= fr.lastframe {
        let byteoff = if fr.num == fr.lastframe {
            b.samples_to_bytes(fr, fr.lastoff)
        } else {
            0
        };
        if fr.buffer.fill as MpgOffT > byteoff {
            fr.buffer.fill = byteoff as usize;
        }
    }
    if fr.firstoff != 0 && fr.num == fr.firstframe {
        let byteoff = b.samples_to_bytes(fr, fr.firstoff);
        if fr.buffer.fill as MpgOffT > byteoff {
            fr.buffer.fill -= byteoff as usize;
            if fr.own_buffer != 0 {
                fr.buffer.p = byteoff as usize;
            } else {
                let fill = fr.buffer.fill;
                let start = byteoff as usize;
                fr.buffer.data.copy_within(start..start + fill, 0);
            }
        } else {
            fr.buffer.fill = 0;
        }
        fr.firstoff = 0;
    }
}

/// `decode_the_frame(fr)` (mpg123.c): декодировать кадр, добить нулями.
fn decode_the_frame<B: Mpg123Backend>(fr: &mut Mpg123Handle, b: &mut B) {
    let expected = b.frame_expect_outsamples(fr);
    let needed_bytes = b.decoder_synth_bytes(fr, expected) as usize;
    fr.clip += b.do_layer(fr) as i64;
    if fr.buffer.fill < needed_bytes {
        if fr.buffer.data.len() < needed_bytes {
            fr.buffer.data.resize(needed_bytes, 0);
        }
        for byte in &mut fr.buffer.data[fr.buffer.fill..needed_bytes] {
            *byte = 0;
        }
        fr.buffer.fill = needed_bytes;
    }
    b.postprocess_buffer(fr);
}

// ---------------------------------------------------------------------------
// Публичный декодовый API (mpg123.c)
// ---------------------------------------------------------------------------

/// `mpg123_feed(mh, in, size)` (mpg123.c). `None` = NULL-вход при size>0
/// (ветка [`MPG123_NULL_BUFFER`]); `Some(&[])` = size 0 — сразу OK.
pub fn mpg123_feed<B: Mpg123Backend>(
    mh: &mut Mpg123Handle,
    b: &mut B,
    input: Option<&[u8]>,
) -> i32 {
    match input {
        Some(inp) => {
            if inp.is_empty() {
                return MPG123_OK;
            }
            if b.feed_more(mh, inp) != 0 {
                return MPG123_ERR;
            }
            if mh.err == MPG123_ERR_READER {
                mh.err = MPG123_OK;
            }
            MPG123_OK
        }
        None => {
            mh.err = MPG123_NULL_BUFFER;
            MPG123_ERR
        }
    }
}

/// `mpg123_decode(mh, inmemory, inmemsize, outmemory, outmemsize, done)`
/// (mpg123.c). `inmemory=None`/пустой = без подачи; `outmemory=None` =
/// NULL-буфер (outmemsize форсится в 0, только статус).
pub fn mpg123_decode<B: Mpg123Backend>(
    mh: &mut Mpg123Handle,
    b: &mut B,
    inmemory: Option<&[u8]>,
    outmemory: Option<&mut [u8]>,
    done: Option<&mut usize>,
) -> i32 {
    let mut done = done;
    if let Some(d) = done.as_deref_mut() {
        *d = 0;
    }
    let mut ret = MPG123_OK;
    let mut mdone: usize = 0;
    if let Some(inp) = inmemory {
        if !inp.is_empty() && mpg123_feed(mh, b, Some(inp)) != MPG123_OK {
            ret = MPG123_ERR;
            if let Some(d) = done.as_deref_mut() {
                *d = mdone;
            }
            return ret;
        }
    }
    let out_slice: &mut [u8] = match outmemory {
        Some(o) => o,
        None => &mut [],
    };
    let outmemsize = out_slice.len();
    'decodeend: {
        while ret == MPG123_OK {
            if mh.to_decode != FALSE {
                if mh.new_format != 0 {
                    mh.new_format = 0;
                    ret = MPG123_NEW_FORMAT;
                    break 'decodeend;
                }
                if mh.buffer.size - mh.buffer.fill < mh.outblock {
                    ret = MPG123_NO_SPACE;
                    break 'decodeend;
                }
                decode_the_frame(mh, b);
                mh.to_decode = FALSE;
                mh.to_ignore = FALSE;
                mh.buffer.p = 0;
                frame_buffercheck(mh, b);
            }
            if mh.buffer.fill > 0 {
                let avail = outmemsize - mdone;
                let a = if mh.buffer.fill > avail {
                    avail
                } else {
                    mh.buffer.fill
                };
                if a > 0 {
                    let p = mh.buffer.p;
                    out_slice[mdone..mdone + a]
                        .copy_from_slice(&mh.buffer.data[p..p + a]);
                }
                mh.buffer.fill -= a;
                mdone += a;
                mh.buffer.p += a;
                if !(outmemsize > mdone) {
                    break 'decodeend;
                }
            } else {
                let bb = get_next_frame(mh, b);
                if bb < 0 {
                    ret = bb;
                    break 'decodeend;
                }
            }
        }
    }
    if let Some(d) = done.as_deref_mut() {
        *d = mdone;
    }
    ret
}

/// `mpg123_read(mh, out, size, done)` (mpg123.c).
pub fn mpg123_read<B: Mpg123Backend>(
    mh: &mut Mpg123Handle,
    b: &mut B,
    out: &mut [u8],
    done: Option<&mut usize>,
) -> i32 {
    mpg123_decode(mh, b, None, Some(out), done)
}

/// `mpg123_getformat(mh, rate, channels, encoding)` (mpg123.c).
pub fn mpg123_getformat<B: Mpg123Backend>(
    mh: &mut Mpg123Handle,
    b: &mut B,
    rate: Option<&mut i32>,
    channels: Option<&mut i32>,
    encoding: Option<&mut i32>,
) -> i32 {
    let bb = init_track(mh, b);
    if bb < 0 {
        return bb;
    }
    if let Some(r) = rate {
        *r = mh.af.rate;
    }
    if let Some(c) = channels {
        *c = mh.af.channels;
    }
    if let Some(e) = encoding {
        *e = mh.af.encoding;
    }
    mh.new_format = 0;
    MPG123_OK
}

/// `mpg123_scan(mh)` (mpg123.c): пройти весь файл, посчитать кадры/сэмплы.
pub fn mpg123_scan<B: Mpg123Backend>(mh: &mut Mpg123Handle, b: &mut B) -> i32 {
    if mh.rdat.flags & READER_SEEKABLE == 0 {
        mh.err = MPG123_NO_SEEK;
        return MPG123_ERR;
    }
    let bb = init_track(mh, b);
    if bb < 0 {
        if bb == MPG123_DONE {
            return MPG123_OK;
        }
        return MPG123_ERR;
    }
    let oldpos = mpg123_tell(mh, b);
    let bb = b.reader_seek_frame(mh, 0);
    if bb < 0 || mh.num != 0 {
        return MPG123_ERR;
    }
    let mut track_frames: MpgOffT = 1;
    let mut track_samples: MpgOffT = mh.spf;
    while b.read_frame(mh) == 1 {
        track_samples += mh.spf;
        track_frames += 1;
    }
    mh.track_frames = track_frames;
    mh.track_samples = track_samples;
    if mh.p.flags & MPG123_GAPLESS != 0 {
        b.frame_gapless_update(mh, mh.track_samples);
    }
    if mpg123_seek(mh, b, oldpos, SEEK_SET) >= 0 {
        MPG123_OK
    } else {
        MPG123_ERR
    }
}

/// `mpg123_tell(mh)` (mpg123.c). NULL-хэндл в C даёт [`MPG123_ERR`] (-1) —
/// здесь недостижимо (ссылка); `track_need_init` — 0, как в C.
pub fn mpg123_tell<B: Mpg123Backend>(mh: &mut Mpg123Handle, b: &mut B) -> MpgOffT {
    if track_need_init(mh) {
        return 0;
    }
    let mut pos: MpgOffT;
    if mh.num < mh.firstframe || (mh.num == mh.firstframe && mh.to_decode != FALSE) {
        pos = b.frame_outs(mh, mh.firstframe);
        pos += mh.firstoff;
    } else if mh.to_decode != FALSE {
        let outs = b.frame_outs(mh, mh.num);
        let fill = mh.buffer.fill as MpgOffT;
        pos = outs - b.bytes_to_samples(mh, fill);
    } else {
        let outs = b.frame_outs(mh, mh.num + 1);
        let fill = mh.buffer.fill as MpgOffT;
        pos = outs - b.bytes_to_samples(mh, fill);
    }
    pos = sample_adjust(mh, pos);
    if pos > 0 {
        pos
    } else {
        0
    }
}

fn do_the_seek<B: Mpg123Backend>(mh: &mut Mpg123Handle, b: &mut B) -> i32 {
    let fnum = seekframe(mh);
    mh.buffer.fill = 0;
    if mh.num < mh.firstframe {
        mh.to_decode = FALSE;
        if mh.num > fnum {
            return MPG123_OK;
        }
    }
    if mh.num == fnum && (mh.to_decode != FALSE || fnum < mh.firstframe) {
        return MPG123_OK;
    }
    if mh.num == fnum - 1 {
        mh.to_decode = FALSE;
        return MPG123_OK;
    }
    b.frame_buffers_reset(mh);
    let bb = b.reader_seek_frame(mh, fnum);
    if mh.header_change > 1 {
        if decode_update(mh, b) < 0 {
            return MPG123_ERR;
        }
        mh.header_change = 0;
    }
    if bb < 0 {
        return bb;
    }
    if mh.num < mh.firstframe {
        mh.to_decode = FALSE;
    }
    mh.playnum = mh.num;
    0
}

/// `mpg123_seek(mh, sampleoff, whence)` (mpg123.c).
pub fn mpg123_seek<B: Mpg123Backend>(
    mh: &mut Mpg123Handle,
    b: &mut B,
    sampleoff: MpgOffT,
    whence: c_int,
) -> MpgOffT {
    let mut pos = mpg123_tell(mh, b);
    if pos < 0 && whence != SEEK_SET {
        // В C сюда попадают ещё и после проваленных seek'ов; tell живого
        // хэндла у нас >= 0, ветка сохранена для верности.
        mh.err = MPG123_NO_RELSEEK;
        return MPG123_ERR as MpgOffT;
    }
    let bb = init_track(mh, b);
    if bb < 0 {
        return bb as MpgOffT;
    }
    match whence {
        SEEK_CUR => {
            pos += sampleoff;
        }
        SEEK_SET => {
            pos = sampleoff;
        }
        SEEK_END => {
            if mh.track_frames < 1 && mh.rdat.flags & READER_SEEKABLE != 0 {
                mpg123_scan(mh, b);
            }
            if mh.track_frames > 0 {
                let outs = {
                    let tf = mh.track_frames;
                    b.frame_outs(mh, tf)
                };
                pos = sample_adjust(mh, outs) - sampleoff;
            } else if mh.end_os > 0 {
                pos = sample_adjust(mh, mh.end_os) - sampleoff;
            } else {
                mh.err = MPG123_NO_SEEK_FROM_END;
                return MPG123_ERR as MpgOffT;
            }
        }
        _ => {
            mh.err = MPG123_BAD_WHENCE;
            return MPG123_ERR as MpgOffT;
        }
    }
    if pos < 0 {
        pos = 0;
    }
    let unadj = sample_unadjust(mh, pos);
    b.frame_set_seek(mh, unadj);
    let r = do_the_seek(mh, b);
    if r < 0 {
        return r as MpgOffT;
    }
    mpg123_tell(mh, b)
}

// ---------------------------------------------------------------------------
// Таблица ошибок (mpg123.c)
// ---------------------------------------------------------------------------

static MPG123_ERROR: [&str; 44] = [
    "No error... (code 0)",
    "Unable to set up output format! (code 1)",
    "Invalid channel number specified. (code 2)",
    "Invalid sample rate specified. (code 3)",
    "Unable to allocate memory for 16 to 8 converter table! (code 4)",
    "Bad parameter id! (code 5)",
    "Bad buffer given -- invalid pointer or too small size. (code 6)",
    "Out of memory -- some malloc() failed. (code 7)",
    "You didn't initialize the library! (code 8)",
    "Invalid decoder choice. (code 9)",
    "Invalid mpg123 handle. (code 10)",
    "Unable to initialize frame buffers (out of memory?)! (code 11)",
    "Invalid RVA mode. (code 12)",
    "This build doesn't support gapless decoding. (code 13)",
    "Not enough buffer space. (code 14)",
    "Incompatible numeric data types. (code 15)",
    "Bad equalizer band. (code 16)",
    "Null pointer given where valid storage address needed. (code 17)",
    "Error reading the stream. (code 18)",
    "Cannot seek from end (end is not known). (code 19)",
    "Invalid 'whence' for seek function. (code 20)",
    "Build does not support stream timeouts. (code 21)",
    "File access error. (code 22)",
    "Seek not supported by stream. (code 23)",
    "No stream opened. (code 24)",
    "Bad parameter handle. (code 25)",
    "Invalid parameter addresses for index retrieval. (code 26)",
    "Lost track in the bytestream and did not attempt resync. (code 27)",
    "Failed to find valid MPEG data within limit on resync. (code 28)",
    "No 8bit encoding possible. (code 29)",
    "Stack alignment is not good. (code 30)",
    "You gave me a NULL buffer? (code 31)",
    "File position is screwed up, please do an absolute seek (code 32)",
    "Inappropriate NULL-pointer provided.",
    "Bad key value given.",
    "There is no frame index (disabled in this build).",
    "Frame index operation failed.",
    "Decoder setup failed (invalid combination of settings?)",
    "Feature not in this build.",
    "Some bad value has been provided.",
    "Low-level seeking has failed (call to lseek(), usually).",
    "Custom I/O obviously not prepared.",
    "Overflow in LFS (large file support) conversion.",
    "Overflow in integer conversion.",
];

/// `mpg123_plain_strerror(errcode)` (mpg123.c).
pub fn mpg123_plain_strerror(errcode: i32) -> &'static str {
    if errcode >= 0 && (errcode as usize) < MPG123_ERROR.len() {
        return MPG123_ERROR[errcode as usize];
    }
    match errcode {
        MPG123_ERR => "A generic mpg123 error.",
        MPG123_DONE => "Message: I am done with this track.",
        MPG123_NEED_MORE => "Message: Feed me more input data!",
        MPG123_NEW_FORMAT => "Message: Prepare for a changed audio format (query the new one)!",
        _ => "I have no idea - an unknown error code!",
    }
}

/// `get_error(mh)` (mpg123.c): NULL-хэндл (`None`) — строка BAD_HANDLE.
pub fn get_error(mh: Option<&Mpg123Handle>) -> &'static str {
    match mh {
        None => mpg123_plain_strerror(MPG123_BAD_HANDLE),
        Some(mh) => mpg123_plain_strerror(mh.err),
    }
}

// ---------------------------------------------------------------------------
// Тесты: фейковый бэкенд, реальная драйверная логика этого файла
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    #[derive(Default)]
    struct Fake {
        read_script: VecDeque<i32>,
        read_default: i32,
        rate_val: i64,
        out_rate: i32,
        out_channels: i32,
        out_fmt_ret: i32,
        synth_bytes_val: i64,
        expect_samples: i64,
        index_setup_ret: i32,
        feed_ret: i32,
        counts: [usize; 24],
        last_poolsize: (usize, usize),
        last_outblock_arg: i64,
        last_gapless_total: i64,
        last_feed_len: usize,
    }

    // индексы счётчиков
    const C_INIT3: usize = 0;
    const C_PREP: usize = 1;
    const C_INITPAR: usize = 2;
    const C_INITSYNTH: usize = 3;
    const C_CLOSE: usize = 4;
    const C_RESET: usize = 5;
    const C_EXIT: usize = 6;
    const C_OPENH: usize = 7;
    const C_OPENF: usize = 8;
    const C_SKIP: usize = 9;
    const C_GAPINIT: usize = 10;
    const C_FRAMESEEK: usize = 11;
    const C_GAPUPD: usize = 12;
    const C_POST: usize = 13;
    const C_SEEKFRAME: usize = 14;
    const C_FILESEEK: usize = 15;
    const C_SETSYNTH: usize = 16;
    const C_OUTBUF: usize = 17;
    const C_RVA: usize = 18;
    const C_BUFFRESET: usize = 19;
    const C_INVAF: usize = 20;
    const C_POOL: usize = 21;
    const C_INDEX: usize = 22;
    const C_FREQ: usize = 23;

    fn sample_size(mh: &Mpg123Handle) -> i64 {
        let enc = if mh.af.encsize > 0 { mh.af.encsize } else { 2 } as i64;
        let ch = if mh.af.channels > 0 { mh.af.channels } else { 2 } as i64;
        enc * ch
    }

    impl Fake {
        fn new() -> Self {
            Fake {
                read_default: 1,
                rate_val: 44100,
                out_rate: 44100,
                out_channels: 2,
                out_fmt_ret: 0,
                synth_bytes_val: 4,
                expect_samples: 1,
                ..Default::default()
            }
        }
    }

    impl Mpg123Backend for Fake {
        fn init_layer3(&mut self) {
            self.counts[C_INIT3] += 1;
        }
        fn prepare_decode_tables(&mut self) {
            self.counts[C_PREP] += 1;
        }
        fn frame_init_par(&mut self, mh: &mut Mpg123Handle, mp: Option<&Mpg123Parm>) {
            self.counts[C_INITPAR] += 1;
            if let Some(mp) = mp {
                mh.p = *mp;
            }
        }
        fn init_synth(&mut self, _mh: &mut Mpg123Handle) {
            self.counts[C_INITSYNTH] += 1;
        }
        fn frame_index_setup(&mut self, _mh: &mut Mpg123Handle) -> i32 {
            self.counts[C_INDEX] += 1;
            self.index_setup_ret
        }
        fn bc_poolsize(&mut self, mh: &mut Mpg123Handle, pool: usize, bufblock: usize) {
            self.counts[C_POOL] += 1;
            self.last_poolsize = (pool, bufblock);
            mh.rdat.buffer.pool_size = pool;
            mh.rdat.buffer.bufblock = bufblock;
        }
        fn reader_close(&mut self, _mh: &mut Mpg123Handle) {
            self.counts[C_CLOSE] += 1;
        }
        fn invalidate_format(&mut self, af: &mut AudioFormat) {
            self.counts[C_INVAF] += 1;
            *af = AudioFormat::default();
        }
        fn frame_reset(&mut self, mh: &mut Mpg123Handle) -> i32 {
            self.counts[C_RESET] += 1;
            mh.buffer.fill = 0;
            MPG123_OK
        }
        fn frame_exit(&mut self, _mh: &mut Mpg123Handle) {
            self.counts[C_EXIT] += 1;
        }
        fn open_stream_handle(&mut self, _mh: &mut Mpg123Handle, _h: *mut c_void) -> i32 {
            self.counts[C_OPENH] += 1;
            MPG123_OK
        }
        fn open_feed(&mut self, _mh: &mut Mpg123Handle) -> i32 {
            self.counts[C_OPENF] += 1;
            MPG123_OK
        }
        fn frame_freq(&mut self, _mh: &mut Mpg123Handle) -> i64 {
            self.counts[C_FREQ] += 1;
            self.rate_val
        }
        fn frame_output_format(&mut self, mh: &mut Mpg123Handle) -> i32 {
            mh.af.rate = self.out_rate;
            mh.af.channels = self.out_channels;
            mh.af.encsize = 2;
            self.out_fmt_ret
        }
        fn set_synth_functions(&mut self, _mh: &mut Mpg123Handle) -> i32 {
            self.counts[C_SETSYNTH] += 1;
            0
        }
        fn frame_outbuffer(&mut self, mh: &mut Mpg123Handle) -> i32 {
            self.counts[C_OUTBUF] += 1;
            if mh.buffer.size == 0 {
                mh.buffer.size = 8192;
            }
            MPG123_OK
        }
        fn do_rva(&mut self, _mh: &mut Mpg123Handle) {
            self.counts[C_RVA] += 1;
        }
        fn outblock_bytes(&mut self, mh: &mut Mpg123Handle, s: MpgOffT) -> MpgOffT {
            self.last_outblock_arg = s;
            s * sample_size(mh)
        }
        fn read_frame(&mut self, mh: &mut Mpg123Handle) -> i32 {
            let r = self.read_script.pop_front().unwrap_or(self.read_default);
            if r == 1 {
                mh.num += 1;
                mh.to_decode = TRUE;
            }
            r
        }
        fn do_layer(&mut self, mh: &mut Mpg123Handle) -> i32 {
            mh.buffer.data = vec![9, 9];
            mh.buffer.fill = 2;
            0
        }
        fn frame_skip(&mut self, mh: &mut Mpg123Handle) {
            self.counts[C_SKIP] += 1;
            mh.to_decode = FALSE;
        }
        fn frame_gapless_realinit(&mut self, _mh: &mut Mpg123Handle) {
            self.counts[C_GAPINIT] += 1;
        }
        fn frame_set_frameseek(&mut self, mh: &mut Mpg123Handle, fe: MpgOffT) {
            self.counts[C_FRAMESEEK] += 1;
            mh.firstframe = fe;
        }
        fn frame_gapless_update(&mut self, _mh: &mut Mpg123Handle, total: MpgOffT) {
            self.counts[C_GAPUPD] += 1;
            self.last_gapless_total = total;
        }
        fn frame_outs(&mut self, mh: &mut Mpg123Handle, num: MpgOffT) -> MpgOffT {
            let spf = if mh.spf > 0 { mh.spf } else { 1152 };
            num * spf
        }
        fn bytes_to_samples(&mut self, mh: &mut Mpg123Handle, b: MpgOffT) -> MpgOffT {
            b / sample_size(mh)
        }
        fn samples_to_bytes(&mut self, mh: &mut Mpg123Handle, s: MpgOffT) -> MpgOffT {
            s * sample_size(mh)
        }
        fn frame_expect_outsamples(&mut self, _mh: &mut Mpg123Handle) -> MpgOffT {
            self.expect_samples
        }
        fn decoder_synth_bytes(&mut self, _mh: &mut Mpg123Handle, _s: MpgOffT) -> MpgOffT {
            self.synth_bytes_val
        }
        fn postprocess_buffer(&mut self, _mh: &mut Mpg123Handle) {
            self.counts[C_POST] += 1;
        }
        fn feed_more(&mut self, _mh: &mut Mpg123Handle, input: &[u8]) -> i32 {
            self.last_feed_len = input.len();
            self.feed_ret
        }
        fn reader_seek_frame(&mut self, mh: &mut Mpg123Handle, num: MpgOffT) -> i32 {
            self.counts[C_SEEKFRAME] += 1;
            mh.num = num;
            mh.header_change = 0;
            MPG123_OK
        }
        fn frame_set_seek(&mut self, mh: &mut Mpg123Handle, sp: MpgOffT) {
            self.counts[C_FILESEEK] += 1;
            let spf = if mh.spf > 0 { mh.spf } else { 1152 };
            mh.ignoreframe = sp / spf;
            mh.firstframe = mh.ignoreframe;
        }
        fn frame_buffers_reset(&mut self, mh: &mut Mpg123Handle) -> i32 {
            self.counts[C_BUFFRESET] += 1;
            mh.to_decode = FALSE;
            MPG123_OK
        }
        fn dct36(&mut self, _i: &[f32], _o1: &mut [f32], _o2: &mut [f32], _w: &[f32], _t: &mut [f32]) {}
        fn dct12(&mut self, _i: &[f32], _o1: &mut [f32], _o2: &mut [f32], _w: &[f32], _t: &mut [f32]) {}
        fn dct64(&mut self, _o0: &mut [f32], _o1: &mut [f32], _s: &[f32]) {}
    }

    fn fresh_handle() -> Mpg123Handle {
        let mut mh = Mpg123Handle::new();
        mh.num = 0;
        mh.spf = 1152;
        mh.af.encsize = 2;
        mh.af.channels = 2;
        mh.buffer.size = 8192;
        mh
    }

    #[test]
    fn par_cases() {
        let mut mp = Mpg123Parm::default();
        assert_eq!(mpg123_par(&mut mp, MPG123_VERBOSE, 3), MPG123_OK);
        assert_eq!(mp.verbose, 3);
        assert_eq!(mpg123_par(&mut mp, MPG123_FLAGS, 0x40), MPG123_OK);
        assert_eq!(mpg123_par(&mut mp, MPG123_ADD_FLAGS, 0x8), MPG123_OK);
        assert_eq!(mp.flags, 0x48);
        assert_eq!(mpg123_par(&mut mp, MPG123_REMOVE_FLAGS, 0x40), MPG123_OK);
        assert_eq!(mp.flags, 0x8);
        assert_eq!(mpg123_par(&mut mp, MPG123_FORCE_RATE, 44100), MPG123_BAD_RATE);
        assert_eq!(mpg123_par(&mut mp, MPG123_FORCE_RATE, 0), MPG123_OK);
        assert_eq!(mpg123_par(&mut mp, MPG123_DOWN_SAMPLE, 1), MPG123_BAD_RATE);
        assert_eq!(mpg123_par(&mut mp, MPG123_DOWN_SAMPLE, 0), MPG123_OK);
        assert_eq!(mpg123_par(&mut mp, MPG123_RVA, 3), MPG123_BAD_RVA);
        assert_eq!(mpg123_par(&mut mp, MPG123_RVA, -1), MPG123_BAD_RVA);
        assert_eq!(mpg123_par(&mut mp, MPG123_RVA, 2), MPG123_OK);
        assert_eq!(mp.rva, 2);
        assert_eq!(mpg123_par(&mut mp, MPG123_DOWNSPEED, -5), MPG123_OK);
        assert_eq!(mp.halfspeed, 0);
        assert_eq!(mpg123_par(&mut mp, MPG123_UPSPEED, 2), MPG123_OK);
        assert_eq!(mp.doublespeed, 2);
        assert_eq!(mpg123_par(&mut mp, MPG123_OUTSCALE, SHORT_SCALE), MPG123_OK);
        assert_eq!(mp.outscale, 1.0);
        assert_eq!(mpg123_par(&mut mp, MPG123_TIMEOUT, 1), MPG123_NO_TIMEOUT);
        assert_eq!(mpg123_par(&mut mp, MPG123_TIMEOUT, 0), MPG123_OK);
        assert_eq!(mpg123_par(&mut mp, MPG123_RESYNC_LIMIT, 7), MPG123_OK);
        assert_eq!(mp.resync_limit, 7);
        assert_eq!(mpg123_par(&mut mp, MPG123_INDEX_SIZE, -1), MPG123_OK);
        assert_eq!(mp.index_size, -1);
        assert_eq!(mpg123_par(&mut mp, MPG123_PREFRAMES, -1), MPG123_BAD_VALUE);
        assert_eq!(mpg123_par(&mut mp, MPG123_PREFRAMES, 4), MPG123_OK);
        assert_eq!(mpg123_par(&mut mp, MPG123_FEEDPOOL, -1), MPG123_BAD_VALUE);
        assert_eq!(mpg123_par(&mut mp, MPG123_FEEDBUFFER, 0), MPG123_BAD_VALUE);
        assert_eq!(mpg123_par(&mut mp, MPG123_FEEDBUFFER, 4096), MPG123_OK);
        // START_FRAME / DECODE_FRAMES в C не обрабатываются mpg123_par.
        assert_eq!(mpg123_par(&mut mp, MPG123_START_FRAME, 10), MPG123_BAD_PARAM);
        assert_eq!(mpg123_par(&mut mp, MPG123_DECODE_FRAMES, 10), MPG123_BAD_PARAM);
        assert_eq!(mpg123_par(&mut mp, 999, 0), MPG123_BAD_PARAM);
    }

    #[test]
    fn param_special_cases() {
        let mut mh = fresh_handle();
        let mut fake = Fake::new();
        assert_eq!(mpg123_param(&mut mh, &mut fake, MPG123_RVA, 99), MPG123_ERR);
        assert_eq!(mh.err, MPG123_BAD_RVA);
        fake.index_setup_ret = -5;
        assert_eq!(mpg123_param(&mut mh, &mut fake, MPG123_INDEX_SIZE, 100), -5);
        assert_eq!(mh.err, MPG123_INDEX_FAIL);
        assert_eq!(fake.counts[C_INDEX], 1);
        assert_eq!(mpg123_param(&mut mh, &mut fake, MPG123_FEEDPOOL, 3), MPG123_OK);
        assert_eq!(fake.last_poolsize, (3, 4096));
        assert_eq!(fake.counts[C_POOL], 1);
    }

    #[test]
    fn strerror_table() {
        assert_eq!(mpg123_plain_strerror(0), "No error... (code 0)");
        assert_eq!(
            mpg123_plain_strerror(32),
            "File position is screwed up, please do an absolute seek (code 32)"
        );
        assert_eq!(mpg123_plain_strerror(43), "Overflow in integer conversion.");
        assert_eq!(mpg123_plain_strerror(MPG123_ERR), "A generic mpg123 error.");
        assert_eq!(
            mpg123_plain_strerror(MPG123_DONE),
            "Message: I am done with this track."
        );
        assert_eq!(
            mpg123_plain_strerror(MPG123_NEED_MORE),
            "Message: Feed me more input data!"
        );
        assert_eq!(mpg123_plain_strerror(999), "I have no idea - an unknown error code!");
        assert_eq!(
            get_error(None),
            "Invalid mpg123 handle. (code 10)"
        );
        let mut mh = fresh_handle();
        mh.err = MPG123_BAD_RVA;
        assert_eq!(get_error(Some(&mh)), "Invalid RVA mode. (code 12)");
    }

    #[test]
    fn sample_adjust_gapless() {
        let mut mh = fresh_handle();
        // Без GAPLESS — тождество.
        assert_eq!(sample_adjust(&mh, 1000), 1000);
        assert_eq!(sample_unadjust(&mh, 1000), 1000);
        mh.p.flags = MPG123_GAPLESS;
        mh.begin_os = 529;
        mh.end_os = 10000;
        mh.fullend_os = 10529;
        assert_eq!(sample_adjust(&mh, 529), 0);
        assert_eq!(sample_adjust(&mh, 10000), 9471);
        // Внутри хвостового паддинга (end_os..fullend_os) — конец трека.
        assert_eq!(sample_adjust(&mh, 10200), 9471);
        assert_eq!(sample_adjust(&mh, 10529), 10000 - 529);
        assert_eq!(sample_adjust(&mh, 11000), 11000 - (529 + 529));
        assert_eq!(sample_unadjust(&mh, 0), 529);
        assert_eq!(sample_unadjust(&mh, 9471), 10529);
        assert_eq!(sample_unadjust(&mh, 11000 - 1058), 11000);
    }

    #[test]
    fn decode_update_paths() {
        // num < 0 -> ERR + BAD_DECODER_SETUP.
        let mut mh = Mpg123Handle::new();
        let mut fake = Fake::new();
        assert_eq!(decode_update(&mut mh, &mut fake), MPG123_ERR);
        assert_eq!(mh.err, MPG123_BAD_DECODER_SETUP);
        // Норма: нативная частота, стерео, формат сменился.
        let mut mh = fresh_handle();
        let mut fake = Fake::new();
        fake.out_fmt_ret = 1;
        assert_eq!(decode_update(&mut mh, &mut fake), 0);
        assert_eq!(mh.new_format, 1);
        assert_eq!(mh.down_sample, 0);
        assert_eq!(mh.down_sample_sblimit, SBLIMIT);
        assert_eq!(mh.single, SINGLE_STEREO);
        assert_eq!(fake.last_outblock_arg, 1152);
        assert_eq!(mh.outblock, 1152 * 4);
        assert_ne!(mh.state_flags & FRAME_FRESH_DECODER, 0);
        assert_eq!(fake.counts[C_RVA], 1);
        // Половинная частота + mono-микс + FORCE_MONO.
        let mut mh = fresh_handle();
        let mut fake = Fake::new();
        fake.out_rate = 22050;
        fake.out_channels = 1;
        assert_eq!(decode_update(&mut mh, &mut fake), 0);
        assert_eq!(mh.down_sample, 1);
        assert_eq!(mh.down_sample_sblimit, SBLIMIT >> 1);
        assert_eq!(mh.single, SINGLE_MIX);
        let mut mh = fresh_handle();
        mh.p.flags = MPG123_MONO_LEFT;
        let mut fake = Fake::new();
        assert_eq!(decode_update(&mut mh, &mut fake), 0);
        assert_eq!(mh.single, SINGLE_LEFT);
    }

    #[test]
    fn decode_happy_and_zero_fill() {
        let mut mh = fresh_handle();
        mh.outblock = 4;
        let mut fake = Fake::new();
        let mut out = [0u8; 8];
        let mut done = 0usize;
        let r = mpg123_decode(&mut mh, &mut fake, None, Some(&mut out), Some(&mut done));
        assert_eq!(r, MPG123_OK);
        assert_eq!(done, 8);
        // do_layer дал [9,9] fill=2, decode_the_frame добил нулями до 4.
        assert_eq!(&out, &[9, 9, 0, 0, 9, 9, 0, 0]);
        assert!(fake.counts[C_POST] >= 2);
    }

    #[test]
    fn decode_need_more_and_done() {
        let mut mh = fresh_handle();
        mh.outblock = 4;
        let mut fake = Fake::new();
        fake.read_script.push_back(MPG123_NEED_MORE);
        let mut out = [0u8; 8];
        let mut done = 77usize;
        let r = mpg123_decode(&mut mh, &mut fake, None, Some(&mut out), Some(&mut done));
        assert_eq!(r, MPG123_NEED_MORE);
        assert_eq!(done, 0);
        // Конец потока: read_frame=0.
        let mut mh = fresh_handle();
        let mut fake = Fake::new();
        fake.read_script.push_back(0);
        let r = mpg123_decode(&mut mh, &mut fake, None, Some(&mut out[..]), None);
        assert_eq!(r, MPG123_DONE);
        assert_eq!(mh.track_frames, mh.num + 1);
    }

    #[test]
    fn decode_new_format_and_no_space() {
        // NEW_FORMAT: header_change>1 -> decode_update ставит new_format.
        let mut mh = fresh_handle();
        mh.header_change = 2;
        mh.outblock = 4;
        let mut fake = Fake::new();
        fake.out_fmt_ret = 1;
        let mut out = [0u8; 8];
        let mut done = 0usize;
        let r = mpg123_decode(&mut mh, &mut fake, None, Some(&mut out), Some(&mut done));
        assert_eq!(r, MPG123_NEW_FORMAT);
        assert_eq!(done, 0);
        assert_eq!(mh.new_format, 0);
        // NO_SPACE: to_decode уже стоит, буфер мал для outblock.
        let mut mh = fresh_handle();
        mh.to_decode = TRUE;
        mh.buffer.size = 2;
        mh.outblock = 100;
        let mut fake = Fake::new();
        let r = mpg123_decode(&mut mh, &mut fake, None, Some(&mut out), Some(&mut done));
        assert_eq!(r, MPG123_NO_SPACE);
        assert_eq!(done, 0);
    }

    #[test]
    fn decode_with_input_feed() {
        let mut mh = fresh_handle();
        mh.outblock = 4;
        let mut fake = Fake::new();
        let mut out = [0u8; 4];
        let mut done = 0usize;
        let r = mpg123_decode(
            &mut mh,
            &mut fake,
            Some(b"abc"),
            Some(&mut out),
            Some(&mut done),
        );
        assert_eq!(r, MPG123_OK);
        assert_eq!(fake.last_feed_len, 3);
        assert_eq!(done, 4);
        // feed_more падает -> ERR до декодирования.
        let mut mh = fresh_handle();
        let mut fake = Fake::new();
        fake.feed_ret = -1;
        let r = mpg123_decode(
            &mut mh,
            &mut fake,
            Some(b"abc"),
            Some(&mut out),
            Some(&mut done),
        );
        assert_eq!(r, MPG123_ERR);
    }

    #[test]
    fn frame_buffercheck_cuts() {
        // Нет FRAME_ACCURATE — ранний выход.
        let mut mh = fresh_handle();
        mh.firstframe = 0;
        mh.firstoff = 288;
        mh.buffer.data = vec![7u8; 2000];
        mh.buffer.fill = 2000;
        mh.buffer.size = 2000;
        let mut fake = Fake::new();
        frame_buffercheck(&mut mh, &mut fake);
        assert_eq!(mh.buffer.fill, 2000);
        // ACCURATE + firstoff, own_buffer: p сдвинут, fill уменьшен.
        mh.state_flags = FRAME_ACCURATE;
        mh.own_buffer = 1;
        frame_buffercheck(&mut mh, &mut fake);
        assert_eq!(mh.buffer.p, 288 * 4);
        assert_eq!(mh.buffer.fill, 2000 - 288 * 4);
        assert_eq!(mh.firstoff, 0);
        // ACCURATE + firstoff, memmove-ветка.
        let mut mh = fresh_handle();
        mh.state_flags = FRAME_ACCURATE;
        mh.firstframe = 0;
        mh.firstoff = 288;
        mh.buffer.data = (0..2000usize).map(|i| (i % 251) as u8).collect();
        mh.buffer.fill = 2000;
        mh.buffer.size = 2000;
        frame_buffercheck(&mut mh, &mut fake);
        assert_eq!(mh.buffer.fill, 2000 - 288 * 4);
        assert_eq!(mh.buffer.data[0], (1152 % 251) as u8);
        assert_eq!(mh.buffer.p, 0);
        // lastframe: только lastoff байт.
        let mut mh = fresh_handle();
        mh.state_flags = FRAME_ACCURATE;
        mh.num = 3;
        mh.lastframe = 3;
        mh.lastoff = 10;
        mh.buffer.data = vec![1u8; 2000];
        mh.buffer.fill = 2000;
        frame_buffercheck(&mut mh, &mut fake);
        assert_eq!(mh.buffer.fill, 40);
    }

    #[test]
    fn tell_cases() {
        let mut fake = Fake::new();
        // track_need_init -> 0.
        let mut mh = Mpg123Handle::new();
        assert_eq!(mpg123_tell(&mut mh, &mut fake), 0);
        // Начало: num < firstframe.
        let mut mh = fresh_handle();
        mh.num = 0;
        mh.firstframe = 5;
        mh.firstoff = 10;
        assert_eq!(mpg123_tell(&mut mh, &mut fake), 5 * 1152 + 10);
        // to_decode в середине.
        let mut mh = fresh_handle();
        mh.num = 2;
        mh.to_decode = TRUE;
        mh.buffer.fill = 0;
        assert_eq!(mpg123_tell(&mut mh, &mut fake), 2 * 1152);
        // В буфере ещё 1152 сэмпла.
        let mut mh = fresh_handle();
        mh.num = 2;
        mh.to_decode = FALSE;
        mh.buffer.fill = 1152 * 4;
        assert_eq!(mpg123_tell(&mut mh, &mut fake), 3 * 1152 - 1152);
    }

    #[test]
    fn seek_set_early_path_and_bad_whence() {
        let mut mh = fresh_handle();
        mh.num = 3;
        let mut fake = Fake::new();
        let r = mpg123_seek(&mut mh, &mut fake, 4 * 1152, SEEK_SET);
        // frame_set_seek (фейк) ставит ignoreframe=firstframe=4; num==fnum-1.
        assert_eq!(r, 4 * 1152);
        assert_eq!(fake.counts[C_SEEKFRAME], 0);
        assert_eq!(fake.counts[C_FILESEEK], 1);
        // Плохой whence.
        let mut mh = fresh_handle();
        let mut fake = Fake::new();
        let r = mpg123_seek(&mut mh, &mut fake, 0, 99);
        assert_eq!(r, MPG123_ERR as MpgOffT);
        assert_eq!(mh.err, MPG123_BAD_WHENCE);
        // SEEK_END без известной длины.
        let mut mh = fresh_handle();
        let mut fake = Fake::new();
        let r = mpg123_seek(&mut mh, &mut fake, 0, SEEK_END);
        assert_eq!(r, MPG123_ERR as MpgOffT);
        assert_eq!(mh.err, MPG123_NO_SEEK_FROM_END);
    }

    #[test]
    fn scan_counts_frames() {
        let mut mh = fresh_handle();
        mh.rdat.flags = READER_SEEKABLE;
        mh.num = 0;
        let mut fake = Fake::new();
        fake.read_script = VecDeque::from([1, 1, 0]);
        // init_track не нужен (num>=0), seek_frame(0) в фейке ставит num=0,
        // цикл: 2 кадра со скрипта + стартовый = 3.
        let r = mpg123_scan(&mut mh, &mut fake);
        assert_eq!(r, MPG123_OK);
        assert_eq!(mh.track_frames, 3);
        assert_eq!(mh.track_samples, 3 * 1152);
        // Несикабельный поток.
        let mut mh = fresh_handle();
        mh.rdat.flags = 0;
        let mut fake = Fake::new();
        assert_eq!(mpg123_scan(&mut mh, &mut fake), MPG123_ERR);
        assert_eq!(mh.err, MPG123_NO_SEEK);
    }

    #[test]
    fn feed_branches() {
        let mut mh = fresh_handle();
        let mut fake = Fake::new();
        assert_eq!(mpg123_feed(&mut mh, &mut fake, None), MPG123_ERR);
        assert_eq!(mh.err, MPG123_NULL_BUFFER);
        assert_eq!(mpg123_feed(&mut mh, &mut fake, Some(&[])), MPG123_OK);
        mh.err = MPG123_ERR_READER;
        assert_eq!(mpg123_feed(&mut mh, &mut fake, Some(b"x")), MPG123_OK);
        assert_eq!(mh.err, MPG123_OK);
        fake.feed_ret = 1;
        assert_eq!(mpg123_feed(&mut mh, &mut fake, Some(b"x")), MPG123_ERR);
    }

    unsafe extern "C" fn dummy_read_handle(
        _h: *mut c_void,
        _buf: *mut c_void,
        _n: usize,
    ) -> MpgSsizeT {
        0
    }

    #[test]
    fn open_handle_requires_reader_fn() {
        let mut mh = fresh_handle();
        let mut fake = Fake::new();
        assert_eq!(mpg123_open_handle(&mut mh, &mut fake, std::ptr::null_mut()), MPG123_ERR);
        assert_eq!(mh.err, MPG123_BAD_CUSTOM_IO);
        assert_eq!(fake.counts[C_CLOSE], 1);
        assert_eq!(
            mpg123_replace_reader_handle(&mut mh, &mut fake, Some(dummy_read_handle), None, None),
            MPG123_OK
        );
        assert_eq!(
            mpg123_open_handle(&mut mh, &mut fake, std::ptr::null_mut()),
            MPG123_OK
        );
        assert_eq!(fake.counts[C_OPENH], 1);
        assert_eq!(mpg123_open_feed(&mut mh, &mut fake), MPG123_OK);
        assert_eq!(fake.counts[C_OPENF], 1);
    }

    #[test]
    fn close_and_delete() {
        let mut mh = fresh_handle();
        mh.new_format = 1;
        let mut fake = Fake::new();
        assert_eq!(mpg123_close(&mut mh, &mut fake), MPG123_OK);
        assert_eq!(fake.counts[C_INVAF], 1);
        assert_eq!(mh.new_format, 0);
        assert_eq!(fake.counts[C_RESET], 1);
        mpg123_delete(mh, &mut fake);
        assert_eq!(fake.counts[C_EXIT], 1);
        assert_eq!(fake.counts[C_CLOSE], 2);
    }

    #[test]
    fn getformat_clears_new_format() {
        let mut mh = fresh_handle();
        mh.new_format = 1;
        mh.af.rate = 44100;
        mh.af.channels = 2;
        mh.af.encoding = MPG123_ENC_SIGNED_16;
        let mut fake = Fake::new();
        let (mut rate, mut ch, mut enc) = (0, 0, 0);
        let r = mpg123_getformat(
            &mut mh,
            &mut fake,
            Some(&mut rate),
            Some(&mut ch),
            Some(&mut enc),
        );
        assert_eq!(r, MPG123_OK);
        assert_eq!((rate, ch, enc), (44100, 2, MPG123_ENC_SIGNED_16));
        assert_eq!(mh.new_format, 0);
    }

    #[test]
    fn parnew_inner_init_paths() {
        let mut fake = Fake::new();
        let mut err = 0;
        let r = parnew_inner(&mut fake, None, false, &mut err);
        assert!(r.is_none());
        assert_eq!(err, MPG123_NOT_INITIALIZED);
        let r = parnew_inner(&mut fake, None, true, &mut err);
        let mh = r.expect("handle");
        assert_eq!(err, MPG123_OK);
        assert_eq!(mh.decoder_change, 1);
        assert_eq!(fake.counts[C_INITPAR], 1);
        assert_eq!(fake.counts[C_INITSYNTH], 1);
        // С кастомными параметрами mp копируется в mh.p (frame_init_par фейка).
        let mut mp = Mpg123Parm::default();
        mp.verbose = 2;
        let r = parnew_inner(&mut fake, Some(&mp), true, &mut err);
        assert_eq!(r.unwrap().p.verbose, 2);
    }

    #[test]
    fn init_idempotent_and_helpers() {
        let mut fake = Fake::new();
        assert_eq!(mpg123_init(&mut fake), MPG123_OK);
        assert_eq!(mpg123_init(&mut fake), MPG123_OK);
        // init_layer3/prepare_decode_tables — только при первом init;
        // глобал мог поднять другой тест, поэтому >=1 суммарно не требуем.
        mpg123_exit();
        assert_eq!(mpg123_safe_buffer(), std::mem::size_of::<f32>() * 2 * 1152);
        assert_eq!(mpg123_outblock(None), mpg123_safe_buffer());
        let mut mh = fresh_handle();
        assert_eq!(mpg123_outblock(Some(&mh)), mpg123_safe_buffer());
        mh.outblock = 123;
        assert_eq!(mpg123_outblock(Some(&mh)), 123);
        // SEEKFRAME / track_need_init / FI_NEXT.
        mh.ignoreframe = -1;
        assert_eq!(seekframe(&mh), 0);
        mh.ignoreframe = 7;
        assert_eq!(seekframe(&mh), 7);
        mh.num = -1;
        assert!(track_need_init(&mh));
        let fi = FrameIndex {
            size: 10,
            next: 5,
            ..Default::default()
        };
        assert!(fi_next(&fi, 5));
        assert!(!fi_next(&fi, 4));
    }

    #[test]
    fn todo_backend_neutral_defaults_no_panic() {
        // Нейтральные дефолты трейта: ни один внешний вызов не паникует.
        let mut b = TodoBackend;
        let mut mh = fresh_handle();
        assert_eq!(b.read_frame(&mut mh), MPG123_NEED_MORE);
        assert_eq!(b.do_layer(&mut mh), 0);
        assert_eq!(b.open_feed(&mut mh), MPG123_ERR);
        assert_eq!(b.feed_more(&mut mh, b"x"), MPG123_ERR);
        assert_eq!(b.reader_seek_frame(&mut mh, 3), MPG123_ERR);
        assert_eq!(
            b.open_stream_handle(&mut mh, std::ptr::null_mut()),
            MPG123_ERR
        );
        b.frame_skip(&mut mh);
        b.reader_close(&mut mh);
        b.init_layer3();
        b.prepare_decode_tables();
        // frame_outs/expect — тело C: только down_sample==0.
        let mut mh = fresh_handle();
        assert_eq!(b.frame_outs(&mut mh, 3), 3 * 1152);
        assert_eq!(b.frame_expect_outsamples(&mut mh), 1152);
        mh.down_sample = 1;
        assert_eq!(b.frame_outs(&mut mh, 3), 0);
        assert_eq!(b.frame_expect_outsamples(&mut mh), 0);
        // Гарды делегирования в B055: stereo=0 / битый индекс частоты —
        // честный ERR+BAD_OUTFORMAT вместо паники сиблинга.
        let mut mh = fresh_handle();
        assert_eq!(b.frame_output_format(&mut mh), MPG123_ERR);
        assert_eq!(mh.err, MPG123_BAD_OUTFORMAT);
        mh.stereo = 2;
        mh.sampling_frequency = 99;
        assert_eq!(b.frame_output_format(&mut mh), MPG123_ERR);
        assert_eq!(mh.err, MPG123_BAD_OUTFORMAT);
        // postprocess при fill > data.len(): кламп, конверсия первых пар.
        let mut mh = fresh_handle();
        mh.af.dec_enc = MPG123_ENC_SIGNED_16;
        mh.af.encoding = MPG123_ENC_UNSIGNED_16;
        mh.buffer.data = vec![0, 0, 1, 0];
        mh.buffer.fill = 100;
        b.postprocess_buffer(&mut mh);
        assert_eq!(mh.buffer.data, vec![0, 128, 1, 128]);
        // dct36 с коротким wintab (<36): нейтральный no-op без паники.
        let (mut o1, mut o2, mut ts) = (vec![7.0f32; 18], vec![8.0f32; 18], vec![9.0f32; 576]);
        b.dct36(&[1.0f32; 18], &mut o1, &mut o2, &[0.5f32; 20], &mut ts);
        assert_eq!(o1, vec![7.0f32; 18]);
        assert_eq!(o2, vec![8.0f32; 18]);
        // mpg123_decode поверх нейтрального бэкенда: NEED_MORE, без паники.
        let mut mh = fresh_handle();
        mh.outblock = 4;
        let mut out = [0u8; 8];
        let mut done = 9usize;
        let r = mpg123_decode(&mut mh, &mut b, None, Some(&mut out), Some(&mut done));
        assert_eq!(r, MPG123_NEED_MORE);
        assert_eq!(done, 0);
    }

    #[test]
    fn todo_backend_delegates_dct_and_format() {
        let mut b = TodoBackend;
        // dct36: результат тождествен прямому вызову w3_b052.
        let inp: Vec<f32> = (0..18).map(|i| i as f32 * 0.25 - 2.0).collect();
        let w = vec![0.1f32; 36];
        let (mut o1, mut o2) = (vec![7.0f32; 18], vec![7.0f32; 18]);
        let mut ts = vec![0.0f32; 576];
        b.dct36(&inp, &mut o1, &mut o2, &w, &mut ts);
        let (mut e1, mut e2) = (vec![7.0f32; 18], vec![7.0f32; 18]);
        let mut ets = vec![0.0f32; 576];
        w3_b052::dct36(&mut inp.clone(), &mut e1, &mut e2, &w, &mut ets);
        assert_eq!(o1, e1);
        assert_eq!(o2, e2);
        assert!(o1.iter().any(|v| *v != 0.0));
        // dct12: тождественно w3_b052.
        let raw1v: Vec<f32> = (0..18).map(|i| i as f32 - 9.0).collect();
        let (mut raw1, mut raw2) = (raw1v.clone(), vec![3.0f32; 18]);
        let mut ts2 = vec![0.0f32; 576];
        b.dct12(&inp, &mut raw1, &mut raw2, &w, &mut ts2);
        let (mut eref2, mut ets2) = (vec![3.0f32; 18], vec![0.0f32; 576]);
        w3_b052::dct12(&inp, &raw1v, &mut eref2, &w, &mut ets2);
        assert_eq!(raw2, eref2);
        assert_eq!(ts2, ets2);
        // dct64: тождественно w3_b053; короткие срезы — no-op без паники.
        let samples: Vec<f32> = (0..64).map(|i| i as f32 * 0.01).collect();
        let (mut p0, mut p1) = (vec![1.0f32; 300], vec![1.0f32; 300]);
        b.dct64(&mut p0, &mut p1, &samples);
        let (mut q0, mut q1) = (vec![1.0f32; 300], vec![1.0f32; 300]);
        w3_b053::dct64(&mut q0, &mut q1, &samples);
        assert_eq!(p0, q0);
        assert_eq!(p1, q1);
        b.dct36(&[], &mut [], &mut [], &[], &mut []);
        b.dct12(&[], &mut [], &mut [], &[], &mut []);
        b.dct64(&mut [], &mut [], &[]);
        // frame_freq через B055 + гард индекса.
        let mut mh = fresh_handle();
        mh.sampling_frequency = 0;
        assert_eq!(b.frame_freq(&mut mh), 44100);
        mh.sampling_frequency = 99;
        assert_eq!(b.frame_freq(&mut mh), 0);
        // Форматные чистые функции (дефолты трейта → w3_b055).
        let mut mh = fresh_handle();
        mh.af.encsize = 2;
        mh.af.dec_encsize = 2;
        mh.af.channels = 2;
        assert_eq!(b.samples_to_bytes(&mut mh, 10), 40);
        assert_eq!(b.decoder_synth_bytes(&mut mh, 10), 40);
        assert_eq!(b.outblock_bytes(&mut mh, 10), 40);
        assert_eq!(b.bytes_to_samples(&mut mh, 40), 10);
        mh.af.encsize = 0;
        assert_eq!(b.bytes_to_samples(&mut mh, 40), 0);
        // frame_output_format через B055: caps разрешают 44100/stereo/s16.
        let mut mh = fresh_handle();
        mh.stereo = 2;
        mh.sampling_frequency = 0;
        mh.p.audio_caps[1][7][0] = 1;
        assert_eq!(b.frame_output_format(&mut mh), 1);
        assert_eq!(mh.af.rate, 44100);
        assert_eq!(mh.af.channels, 2);
        assert_eq!(mh.af.encsize, 2);
        assert_eq!(mh.af.dec_enc, MPG123_ENC_SIGNED_16);
        // postprocess: signed16 -> unsigned16 над первыми fill байтами.
        let mut mh = fresh_handle();
        mh.af.dec_enc = MPG123_ENC_SIGNED_16;
        mh.af.encoding = MPG123_ENC_UNSIGNED_16;
        mh.buffer.data = [-1i16, 0, 32767]
            .iter()
            .flat_map(|v| v.to_ne_bytes())
            .collect();
        mh.buffer.fill = 6;
        b.postprocess_buffer(&mut mh);
        let got: Vec<i16> = mh.buffer.data[..6]
            .chunks_exact(2)
            .map(|c| i16::from_ne_bytes([c[0], c[1]]))
            .collect();
        // значения после конверсии читаем как u16 через i16-битпаттерн:
        let gotu: Vec<u16> = mh.buffer.data[..6]
            .chunks_exact(2)
            .map(|c| u16::from_ne_bytes([c[0], c[1]]))
            .collect();
        assert_eq!(gotu, vec![32767u16, 32768, 65535]);
        let _ = got;
        // invalidate_format (B055): только encoding/channels/rate.
        let mut mh = fresh_handle();
        mh.af.encoding = 5;
        mh.af.channels = 2;
        mh.af.rate = 44100;
        mh.af.encsize = 2;
        b.invalidate_format(&mut mh.af);
        assert_eq!(mh.af.encoding, 0);
        assert_eq!(mh.af.channels, 0);
        assert_eq!(mh.af.rate, 0);
        assert_eq!(mh.af.encsize, 2);
    }

    #[test]
    fn todo_backend_frame_lifecycle() {
        let mut b = TodoBackend;
        // frame_init_par(None): fixed_reset + fmt_all-caps + index_setup.
        let mut mh = Mpg123Handle::new();
        b.frame_init_par(&mut mh, None);
        assert_eq!(mh.num, -1);
        assert_eq!(mh.decoder_change, 1);
        assert_eq!(mh.own_buffer, TRUE);
        assert_eq!(mh.index.size, INDEX_SIZE as usize);
        assert_eq!(mh.index.step, 1);
        assert_ne!(mh.p.audio_caps[0][0][0], 0);
        assert_eq!(mh.rdat.buffer.pool_size, 5);
        assert_eq!(mh.rdat.buffer.bufblock, 4096);
        assert_eq!(mh.lastscale, -1.0);
        // frame_init_par(Some): caps не перезаполняются (memcpy-путь C).
        let mut mp = Mpg123Parm::default();
        mp.verbose = 2;
        let mut mh = Mpg123Handle::new();
        b.frame_init_par(&mut mh, Some(&mp));
        assert_eq!(mh.p.verbose, 2);
        assert_eq!(mh.p.audio_caps[0][0][0], 0);
        // init_synth/set_synth_functions: токены + окно через B068.
        let mut mh = fresh_handle();
        b.init_synth(&mut mh);
        assert_eq!(mh.synths.plain, [[1; 1]; 2]);
        assert_eq!(b.set_synth_functions(&mut mh), MPG123_ERR); // dec_enc=0
        mh.af.dec_enc = MPG123_ENC_UNSIGNED_16;
        mh.af.channels = 2;
        mh.lastscale = -1.0; // как после frame_fixed_reset; иначе B068 scale=0
        assert_eq!(b.set_synth_functions(&mut mh), 0);
        assert_eq!(mh.synth, 1);
        assert_eq!(mh.synth_mono, 1);
        assert_eq!(mh.make_decode_tables, 1);
        assert_eq!(mh.decwin.len(), 544);
        assert!(mh.decwin.iter().any(|v| *v != 0.0));
        assert!(!mh.rawbuffs.is_empty());
        // frame_outbuffer: чужой малый буфер — BAD_BUFFER, свой — OK.
        let mut mh = fresh_handle();
        mh.own_buffer = 0;
        mh.buffer.size = 0;
        mh.outblock = 100;
        assert_eq!(b.frame_outbuffer(&mut mh), MPG123_ERR);
        assert_eq!(mh.err, MPG123_BAD_BUFFER);
        mh.own_buffer = 1;
        assert_eq!(b.frame_outbuffer(&mut mh), MPG123_OK);
        assert_eq!(mh.buffer.size, 100);
        assert!(mh.buffer.data.len() >= 100);
        // gapless + seek-подготовка (frame.c).
        let mut mh = fresh_handle();
        mh.gapless_frames = 2;
        mh.begin_s = 529 + 1152;
        mh.end_s = 2 * 1152 + 529;
        b.frame_gapless_realinit(&mut mh);
        assert_eq!(mh.begin_os, 529 + 1152);
        assert_eq!(mh.fullend_os, 2 * 1152);
        b.frame_gapless_update(&mut mh, 100);
        assert_eq!(mh.gapless_frames, -1);
        assert_eq!(mh.begin_os, 0);
        assert_eq!(mh.lastframe, -1);
        let mut mh = fresh_handle();
        mh.lay = 1;
        b.frame_set_seek(&mut mh, 2 * 1152 + 10);
        assert_eq!(mh.firstframe, 2);
        assert_eq!(mh.firstoff, 10);
        assert_eq!(mh.ignoreframe, 0); // lay!=3: preshift обрезан до 2
        // frame_reset / frame_exit.
        let mut mh = fresh_handle();
        b.frame_init_par(&mut mh, None);
        mh.index.fill = 5;
        mh.buffer.fill = 33;
        assert_eq!(b.frame_reset(&mut mh), 0);
        assert_eq!(mh.num, -1);
        assert_eq!(mh.index.fill, 0);
        assert_eq!(mh.buffer.fill, 0);
        mh.rawbuffs = vec![1; 10];
        b.frame_exit(&mut mh);
        assert!(mh.rawbuffs.is_empty());
        assert_eq!(mh.index.size, 0);
        // parnew поверх TodoBackend (явный initialized — без глобала).
        let mut err = 0;
        let r = parnew_inner(&mut b, None, true, &mut err);
        let mh = r.expect("handle");
        assert_eq!(err, MPG123_OK);
        assert_eq!(mh.num, -1);
        assert_eq!(mh.index.size, INDEX_SIZE as usize);
    }
}
