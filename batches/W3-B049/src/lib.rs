//! snd_utils.c - sound common tools (Xash3D, Uncle Mike, GPL-3.0-or-later)
//!
//! Порт `xash3d/engine/common/soundlib/snd_utils.c` (284 строки):
//! таблицы load/stream форматов, `Sound_Init`/`Sound_Shutdown`/`Sound_Copy`,
//! приближённая длина WAV (`Sound_GetApproxWavePlayLen`), конверт
//! unsigned->signed и resample (`Sound_ResampleInternal`/`Sound_Process`).
//!
//! # Адаптации (явно, не молча)
//! - Глобалы C (`sound`, `host.soundpool`, `sound.tempbuffer`) заменены
//!   явным состоянием: `sndlib_t` + `&mut Vec<u8>` tempbuffer в параметрах.
//!   Сигнатуры с `**wavdata_t`/`byte*` становятся `&mut wavdata_t`/`Vec<u8>`.
//! - Функции-указатели таблиц (`Sound_LoadWAV`, `Stream_OpenMPG`, ...)
//!   заменены enum-видами (`LoadFuncKind`/`StreamOps`): сами лоадеры/стримеры
//!   живут в других файлах (`snd_wav.c`/`snd_mp3.c`, DEDUP), здесь только данные таблиц.
//! - `Mem_*` (пул), `FS_*` (виртуальная ФС), `MsgDev` - DEDUP, не портируются:
//!   пул заменён `Vec`, `FS_Open/FileLength` - `std::fs` (только плоские файлы),
//!   `MsgDev`-строка resample возвращается в `ResampleOutput::log_msg`.
//! - Все `*mut`/`byte*` внутри буфера:`Vec<u8>`; 16-битные сэмплы - LE
//!   (C полагался на хост-эндянность каста `(short*)data`).
//! - Баг оригинала сохранён: `Sound_Process` всегда возвращает `false`
//!   (строка 283: `return false;` при живом `result`). Есть `Sound_Process_fixed`.

#![allow(non_snake_case, non_camel_case_type, dead_code)]

use std::fs::File;
use std::io::Read;

// === DEDUP(platform) ========================================================
// Локальные копии базовых типов Xash (не определены в snd_utils.c).
/// DEDUP(platform): C `byte` = `unsigned char`.
pub type byte = u8;
/// DEDUP(platform): C `word` = `unsigned short`.
pub type word = u16;
/// DEDUP(platform): C `uint` = `unsigned int`.
pub type uint = u32;
/// DEDUP(platform): C `qboolean` (в Xash - int 0/1; здесь `bool`).
pub type qboolean = bool;
/// DEDUP(platform): C `TRUE`.
pub const TRUE: qboolean = true;
/// DEDUP(platform): C `FALSE`.
pub const FALSE: qboolean = false;

// === DEDUP(common.h): instance_t / host.type ================================
/// DEDUP(common.h:151-156): тип инстанса хоста. В этом файле используется
/// только для выбора таблиц форматов в `Sound_Init`.
#[repr(i32)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum instance_t {
    HOST_UNKNOWN = 0,
    HOST_NORMAL = 1,
    HOST_DEDICATED = 2,
}
pub const HOST_UNKNOWN: instance_t = instance_t::HOST_UNKNOWN;
pub const HOST_NORMAL: instance_t = instance_t::HOST_NORMAL;
pub const HOST_DEDICATED: instance_t = instance_t::HOST_DEDICATED;

// === DEDUP(soundlib.h): OUTBUF_SIZE =========================================
/// DEDUP(soundlib.h:21): размер буфера стримера ("don't change!").
pub const OUTBUF_SIZE: usize = 8192;

// === DEDUP(common.h): флаги звука ===========================================
/// DEDUP(common.h:703): `SL_USE_LERPING`.
pub const SL_USE_LERPING: uint = 1 << 0;
/// DEDUP(common.h:704): `SL_KEEP_8BIT`.
pub const SL_KEEP_8BIT: uint = 1 << 1;
/// DEDUP(common.h:705): `SL_ALLOW_OVERWRITE`.
pub const SL_ALLOW_OVERWRITE: uint = 1 << 2;
/// DEDUP(common.h:712): `SOUND_LOOPED` (wavdata->flags).
pub const SOUND_LOOPED: uint = 1 << 0;
/// DEDUP(common.h:713): `SOUND_STREAM` (wavdata->flags).
pub const SOUND_STREAM: uint = 1 << 1;
/// DEDUP(common.h:716): `SOUND_RESAMPLE` (флаг Sound_Process).
pub const SOUND_RESAMPLE: uint = 1 << 12;
/// DEDUP(common.h:717): `SOUND_CONVERT16BIT`.
pub const SOUND_CONVERT16BIT: uint = 1 << 13;

// === DEDUP(soundlib.h): заголовки RIFF ======================================
/// DEDUP(soundlib.h:88): little-endian `"RIFF"` как `int`.
pub const RIFFHEADER: i32 = (('F' as i32) << 24) + (('F' as i32) << 16) + (('I' as i32) << 8) + 'R' as i32;
/// DEDUP(soundlib.h:89): little-endian `"WAVE"` как `int`.
pub const WAVEHEADER: i32 = (('E' as i32) << 24) + (('V' as i32) << 16) + (('A' as i32) << 8) + 'W' as i32;
/// DEDUP(soundlib.h:90): little-endian `"fmt "` как `int`.
pub const FORMHEADER: i32 = ((' ' as i32) << 24) + (('t' as i32) << 16) + (('m' as i32) << 8) + 'f' as i32;
/// DEDUP(soundlib.h:91): little-endian `"data"` как `int`.
pub const DATAHEADER: i32 = (('a' as i32) << 24) + (('t' as i32) << 16) + (('a' as i32) << 8) + 'd' as i32;

// === DEDUP(soundlib.h): wavehdr_t / chunkhdr_t ==============================
/// DEDUP(soundlib.h:93-106): заголовок WAV (36 байт, LE на диске).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(C)]
pub struct wavehdr_t {
    pub riff_id: i32,
    pub rLen: i32,
    pub wave_id: i32,
    pub fmt_id: i32,
    pub pcm_header_len: i32,
    pub wFormatTag: i16,
    pub nChannels: i16,
    pub nSamplesPerSec: i32,
    pub nAvgBytesPerSec: i32,
    pub nBlockAlign: i16,
    pub nBitsPerSample: i16,
}
impl wavehdr_t {
    /// `sizeof(wavehdr_t)` в C (36: 5*4 + 2+2 + 4+4 + 2+2, без паддинга).
    pub const SIZE: usize = 36;
    /// Разбор первых 36 байт (LE). `None`, если данных меньше заголовка.
    pub fn parse(data: &[u8]) -> Option<wavehdr_t> {
        if data.len() < Self::SIZE {
            return None;
        }
        Some(wavehdr_t {
            riff_id: rd_i32(data, 0),
            rLen: rd_i32(data, 4),
            wave_id: rd_i32(data, 8),
            fmt_id: rd_i32(data, 12),
            pcm_header_len: rd_i32(data, 16),
            wFormatTag: rd_i16(data, 20),
            nChannels: rd_i16(data, 22),
            nSamplesPerSec: rd_i32(data, 24),
            nAvgBytesPerSec: rd_i32(data, 28),
            nBlockAlign: rd_i16(data, 32),
            nBitsPerSample: rd_i16(data, 34),
        })
    }
}
/// DEDUP(soundlib.h:108-112): заголовок чанка данных (8 байт).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(C)]
pub struct chunkhdr_t {
    pub data_id: i32,
    pub dLen: i32,
}
impl chunkhdr_t {
    /// `sizeof(chunkhdr_t)` в C.
    pub const SIZE: usize = 8;
    /// Разбор первых 8 байт (LE). `None`, если данных меньше.
    pub fn parse(data: &[u8]) -> Option<chunkhdr_t> {
        if data.len() < Self::SIZE {
            return None;
        }
        Some(chunkhdr_t {
            data_id: rd_i32(data, 0),
            dLen: rd_i32(data, 4),
        })
    }
}
fn rd_i32(data: &[u8], off: usize) -> i32 {
    i32::from_le_bytes([data[off], data[off + 1], data[off + 2], data[off + 3]])
}
fn rd_i16(data: &[u8], off: usize) -> i16 {
    i16::from_le_bytes([data[off], data[off + 1]])
}

// === DEDUP(common.h): wavdata_t ==============================================
/// DEDUP(common.h:720-731): распакованный звук.
/// `buffer` заменяет `byte*` (`Vec<u8>`, пустой = NULL в смысле проверок C);
/// поле C `type` названо `type_` (Rust-ключевое слово).
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct wavdata_t {
    pub rate: word,
    pub width: byte,
    pub channels: byte,
    pub loopStart: i32,
    pub samples: i32,
    pub type_: uint,
    pub flags: uint,
    pub buffer: Vec<u8>,
    pub size: usize,
}

// === DEDUP(soundlib.h): таблицы форматов =====================================
/// Вид лоадера вместо fn-указателя таблицы (DEDUP: `Sound_LoadWAV`/`Sound_LoadMPG`,
/// реализация - другие файлы soundlib).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LoadFuncKind {
    Sound_LoadWAV,
    Sound_LoadMPG,
}
/// DEDUP(soundlib.h:23-28): строка таблицы загрузки одного формата.
/// `loadfunc: None` - терминатор таблицы (`{NULL, NULL, NULL}`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct loadwavfmt_t {
    pub formatstring: Option<&'static str>,
    pub ext: Option<&'static str>,
    pub loadfunc: Option<LoadFuncKind>,
}
/// Вид стримера вместо 5 fn-указателей (DEDUP: `Stream_*WAV`/`Stream_*MPG`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StreamOps {
    WAV,
    MPG,
}
/// DEDUP(soundlib.h:30-40): строка таблицы стрима одного формата.
/// Все пять ops одной строки - один вид (WAV-строка / MPG-строка);
/// терминатор - все поля `None`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct streamfmt_t {
    pub formatstring: Option<&'static str>,
    pub ext: Option<&'static str>,
    pub openfunc: Option<StreamOps>,
    pub readfunc: Option<StreamOps>,
    pub setposfunc: Option<StreamOps>,
    pub getposfunc: Option<StreamOps>,
    pub freefunc: Option<StreamOps>,
}

// === Таблицы форматов (snd_utils.c:26-58, 1:1 данные) =======================
/// snd_utils.c:26-29: пустая (stub) таблица загрузки.
pub const LOAD_NULL: [loadwavfmt_t; 1] = [loadwavfmt_t {
    formatstring: None,
    ext: None,
    loadfunc: None,
}];
/// snd_utils.c:31-38: игровая таблица загрузки (wav/mp3 x2 пути + терминатор).
pub const LOAD_GAME: [loadwavfmt_t; 5] = [
    loadwavfmt_t {
        formatstring: Some("sound/%s%s.%s"),
        ext: Some("wav"),
        loadfunc: Some(LoadFuncKind::Sound_LoadWAV),
    },
    loadwavfmt_t {
        formatstring: Some("%s%s.%s"),
        ext: Some("wav"),
        loadfunc: Some(LoadFuncKind::Sound_LoadWAV),
    },
    loadwavfmt_t {
        formatstring: Some("sound/%s%s.%s"),
        ext: Some("mp3"),
        loadfunc: Some(LoadFuncKind::Sound_LoadMPG),
    },
    loadwavfmt_t {
        formatstring: Some("%s%s.%s"),
        ext: Some("mp3"),
        loadfunc: Some(LoadFuncKind::Sound_LoadMPG),
    },
    loadwavfmt_t {
        formatstring: None,
        ext: None,
        loadfunc: None,
    },
];
/// snd_utils.c:48-51: пустая (stub) таблица стримов.
pub const STREAM_NULL: [streamfmt_t; 1] = [streamfmt_t {
    formatstring: None,
    ext: None,
    openfunc: None,
    readfunc: None,
    setposfunc: None,
    getposfunc: None,
    freefunc: None,
}];
/// snd_utils.c:53-58: игровая таблица стримов (mp3, wav + терминатор).
pub const STREAM_GAME: [streamfmt_t; 3] = [
    streamfmt_t {
        formatstring: Some("%s%s.%s"),
        ext: Some("mp3"),
        openfunc: Some(StreamOps::MPG),
        readfunc: Some(StreamOps::MPG),
        setposfunc: Some(StreamOps::MPG),
        getposfunc: Some(StreamOps::MPG),
        freefunc: Some(StreamOps::MPG),
    },
    streamfmt_t {
        formatstring: Some("%s%s.%s"),
        ext: Some("wav"),
        openfunc: Some(StreamOps::WAV),
        readfunc: Some(StreamOps::WAV),
        setposfunc: Some(StreamOps::WAV),
        getposfunc: Some(StreamOps::WAV),
        freefunc: Some(StreamOps::WAV),
    },
    streamfmt_t {
        formatstring: None,
        ext: None,
        openfunc: None,
        readfunc: None,
        setposfunc: None,
        getposfunc: None,
        freefunc: None,
    },
];

// === DEDUP(soundlib.h): sndlib_t (глобал `sound`) ===========================
/// DEDUP(soundlib.h:42-60): состояние soundlib.
/// `byte *wav/tempbuffer` заменены `Vec<u8>` (пустой = NULL), поле C `type`
/// названо `type_`. Ссылки на таблицы - `'static` (сами таблицы - `const` выше).
#[derive(Clone, Debug)]
pub struct sndlib_t {
    pub loadformats: &'static [loadwavfmt_t],
    pub streamformat: &'static [streamfmt_t],
    pub type_: i32,
    pub rate: i32,
    pub width: i32,
    pub channels: i32,
    pub loopstart: i32,
    pub samples: uint,
    pub flags: uint,
    pub size: usize,
    pub wav: Vec<u8>,
    pub tempbuffer: Vec<u8>,
    pub cmd_flags: i32,
}
impl Default for sndlib_t {
    fn default() -> sndlib_t {
        sndlib_t {
            loadformats: &[],
            streamformat: &[],
            type_: 0,
            rate: 0,
            width: 0,
            channels: 0,
            loopstart: 0,
            samples: 0,
            flags: 0,
            size: 0,
            wav: Vec::new(),
            tempbuffer: Vec::new(),
            cmd_flags: 0,
        }
    }
}

// === Sound_Init / Sound_Shutdown / Sound_Copy (snd_utils.c:60-94) ===========

/// snd_utils.c:60-78: `Sound_Init`.
/// C: `host.soundpool = Mem_AllocPool("SoundLib Pool")` - DEDUP (пул заменён
/// `Vec`, аллокация пула не нужна и не эмулируется). Дальше 1:1: для
/// `HOST_NORMAL` ставятся игровые таблицы, для всех прочих - stub-таблицы;
/// `tempbuffer = NULL` (пустой `Vec`).
pub fn Sound_Init(sound: &mut sndlib_t, host_type: instance_t) {
    match host_type {
        instance_t::HOST_NORMAL => {
            sound.loadformats = &LOAD_GAME;
            sound.streamformat = &STREAM_GAME;
        }
        _ => {
            sound.loadformats = &LOAD_NULL;
            sound.streamformat = &STREAM_NULL;
        }
    }
    sound.tempbuffer = Vec::new();
}

/// snd_utils.c:80-84: `Sound_Shutdown`.
/// C: `Mem_Check()` (проверка утечек пула) + `Mem_FreePool(&host.soundpool)`
/// - DEDUP: пула нет, переносить нечего. Rust-эквивалент освобождения:
/// очищается `tempbuffer`; таблицы/поля C не трогал - не трогаем и здесь.
pub fn Sound_Shutdown(sound: &mut sndlib_t) {
    sound.tempbuffer = Vec::new();
}

/// snd_utils.c:86-94: `Sound_Copy`.
/// C: аллоцирует `size` байт из пула и копирует `size` байт из
/// `sound.tempbuffer`. Rust: копия первых `size` байт с `tempbuffer`
/// (паника при `size > tempbuffer.len()`, где в C было бы UB).
pub fn Sound_Copy(tempbuffer: &[u8], size: usize) -> Vec<u8> {
    tempbuffer[..size].to_vec()
}

// === Sound_GetApproxWavePlayLen (snd_utils.c:96-137) ========================

/// Ядро `Sound_GetApproxWavePlayLen` на срезе (чистая, тестируемая):
/// `data` - начало файла (нужно >= 36 байт заголовка), `filesize` - полная
/// длина файла (в C - `FS_FileLength` открытого файла, независимо от чтения).
/// Возврат - миллисекунды (строка 136: `(uint)(seconds * 1000)`; переменная
/// `samples` в C считается и выбрасывается - мёртвый код сохранён комментарием).
/// Отклонение от C: при `filesize < sizeof(wavehdr)+sizeof(chunkhdr)` в C
/// `size_t` ушёл бы в минус-огромное; здесь `checked_sub` -> `0`.
pub fn sound_get_approx_wave_play_len_from_bytes(data: &[u8], filesize: usize) -> uint {
    let wav = match wavehdr_t::parse(data) {
        Some(w) => w,
        None => return 0,
    };
    let datasize = match filesize.checked_sub(wavehdr_t::SIZE + chunkhdr_t::SIZE) {
        Some(s) => s,
        None => return 0,
    };

    // is real wav file ?
    if wav.riff_id != RIFFHEADER || wav.wave_id != WAVEHEADER || wav.fmt_id != FORMHEADER {
        return 0;
    }
    if wav.wFormatTag != 1 {
        return 0;
    }
    if wav.nChannels != 1 && wav.nChannels != 2 {
        return 0;
    }
    if wav.nBitsPerSample != 8 && wav.nBitsPerSample != 16 {
        return 0;
    }

    // calc samplecount (в C результат никуда не пишется - строка 133-136)
    let seconds = datasize as f32 / wav.nAvgBytesPerSec as f32 / wav.nChannels as f32;
    let _approx_samples = (wav.nSamplesPerSec.wrapping_mul(wav.nChannels.into()) as f32) * seconds;

    // g-cont. this function returns samplecount or time in milliseconds ???
    (seconds * 1000.0) as uint
}

/// snd_utils.c:96-137: `Sound_GetApproxWavePlayLen`.
/// C открывает файл через `FS_Open` (виртуальная ФС движка, DEDUP) и читает
/// только заголовок + `FS_FileLength`. Здесь - `std::fs` (плоские файлы):
/// читаются первые 36 байт, длина - из метаданных. Нет файла / короткий
/// заголовок -> `0`, как в C.
pub fn Sound_GetApproxWavePlayLen(filepath: &str) -> uint {
    let mut f = match File::open(filepath) {
        Ok(f) => f,
        Err(_) => return 0,
    };
    let filesize = match f.metadata() {
        Ok(m) => m.len() as usize,
        Err(_) => return 0,
    };
    let mut header = [0u8; wavehdr_t::SIZE];
    if f.read_exact(&mut header).is_err() {
        return 0;
    }
    sound_get_approx_wave_play_len_from_bytes(&header, filesize)
}

/// Удобная обёртка: длина = `data.len()` (файл целиком в памяти).
pub fn sound_get_approx_wave_play_len_from_slice(data: &[u8]) -> uint {
    sound_get_approx_wave_play_len_from_bytes(data, data.len())
}

// === Sound_ConvertToSigned (snd_utils.c:146-163) ============================

/// snd_utils.c:146-163: конверт unsigned 8-бит (0..255) в signed (-128..127)
/// в `tempbuffer`. C пишет в глобал `sound.tempbuffer` и берёт `data`;
/// здесь оба буфера явные. `channels == 2` - стерео-ветка, иначе моно
/// (как в C). Размеров не проверяет: выход/вход должны вмещать
/// `samples * channels` байт (в C - UB, в Rust - паника индекса).
pub fn Sound_ConvertToSigned(data: &[u8], channels: i32, samples: i32, tempbuffer: &mut [u8]) {
    if channels == 2 {
        for i in 0..samples {
            let i = i as usize;
            tempbuffer[i * 2] = (data[i * 2] as i32 - 128) as i8 as u8;
            tempbuffer[i * 2 + 1] = (data[i * 2 + 1] as i32 - 128) as i8 as u8;
        }
    } else {
        for i in 0..samples {
            let i = i as usize;
            tempbuffer[i] = (data[i] as i32 - 128) as i8 as u8;
        }
    }
}

/// Чистый вариант: конверт в новый `Vec<u8>` (для fast-path resample не нужен,
/// это удобство снаружи CA). Поведение - то же, что `Sound_ConvertToSigned`.
pub fn convert_to_signed(data: &[u8], channels: i32, samples: i32) -> Vec<u8> {
    let n = if channels == 2 { samples * 2 } else { samples };
    let mut out = vec![0u8; if n < 0 { 0 } else { n as usize }];
    Sound_ConvertToSigned(data, channels, samples, &mut out);
    out
}

// === Sound_ResampleInternal (snd_utils.c:172-253) ===========================

/// Результат чистого ядра resample (аналог побочных эффектов C на `sc` +
/// `sound.tempbuffer` + `MsgDev`-строки).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ResampleOutput {
    /// Содержимое нового `sound.tempbuffer`.
    pub buffer: Vec<u8>,
    /// Новый `sc->samples` (`outcount`).
    pub samples: i32,
    /// Новый `sc->size` (`outcount * outwidth * channels`).
    pub size: usize,
    /// Новый `sc->loopStart` (если был `-1` - остался `-1`).
    pub loop_start: i32,
    /// Строка `MsgDev(D_NOTE, ...)` из общей ветки; `None` в fast-path
    /// (в C лога там нет). Формат - дословно строка 246.
    pub log_msg: Option<String>,
}

fn read_i16(data: &[u8], byte_off: usize) -> i32 {
    i16::from_le_bytes([data[byte_off], data[byte_off + 1]]) as i32
}
fn read_i8_shifted(data: &[u8], idx: usize) -> i32 {
    // C: ((char)data[idx]) << 8 -- знаковый char, затем арифметический сдвиг.
    (data[idx] as i8 as i32) << 8
}
fn write_i16(out: &mut [u8], sample_idx: usize, sample: i32) {
    let o = sample_idx * 2;
    out[o..o + 2].copy_from_slice(&(sample as i16).to_le_bytes());
}

/// Чистое ядро `Sound_ResampleInternal`: входной буфер не трогает, результат
/// - в `ResampleOutput`. Арифметика 1:1 с C:
/// - `stepscale = inrate/outrate` (f32), `outcount = samples/stepscale` (trunc);
/// - fast-path при `stepscale == 1.0 && inwidth == 1 && outwidth == 1` -
///   только `Sound_ConvertToSigned` ("convert even if nothing to resample");
/// - общий случай: фикс-поинт `samplefrac/fracstep = stepscale*256` (trunc в i32),
///   `srcsample = samplefrac >> 8`, ближайший сэмпл без интерполяции;
///   8->16: `(i8) << 8`, 16->8: `>> 8` в `i8` (моно-ветка C идёт через
///   `(uint)(char)` - по модулю 2^32 даёт тот же результат, см. SUMMARY);
/// - `loopStart /= stepscale`, если не `-1`.
pub fn resample_internal_buffer(
    data: &[u8],
    channels: i32,
    samples: i32,
    loop_start: i32,
    inrate: i32,
    inwidth: i32,
    outrate: i32,
    outwidth: i32,
) -> ResampleOutput {
    let stepscale = inrate as f32 / outrate as f32;
    let outcount = (samples as f32 / stepscale) as i32;
    let size_i = outcount * outwidth * channels;
    let size = if size_i < 0 { 0 } else { size_i as usize };
    let mut loop_start = loop_start;
    if loop_start != -1 {
        loop_start = (loop_start as f32 / stepscale) as i32;
    }

    let mut buffer = vec![0u8; size];
    let log_msg = if stepscale == 1.0f32 && inwidth == 1 && outwidth == 1 {
        Sound_ConvertToSigned(data, channels, outcount, &mut buffer);
        None
    } else {
        let mut samplefrac: i32 = 0;
        let fracstep = (stepscale * 256.0) as i32;

        if channels == 2 {
            for i in 0..outcount {
                let srcsample = samplefrac >> 8;
                samplefrac += fracstep;
                let s0 = (srcsample * 2) as usize;
                let (sample, sample2) = if inwidth == 2 {
                    (
                        read_i16(data, s0 * 2),
                        read_i16(data, (s0 + 1) * 2),
                    )
                } else {
                    (read_i8_shifted(data, s0), read_i8_shifted(data, s0 + 1))
                };
                let i = i as usize;
                if outwidth == 2 {
                    write_i16(&mut buffer, i * 2, sample);
                    write_i16(&mut buffer, i * 2 + 1, sample2);
                } else {
                    buffer[i * 2] = (sample >> 8) as i8 as u8;
                    buffer[i * 2 + 1] = (sample2 >> 8) as i8 as u8;
                }
            }
        } else {
            for i in 0..outcount {
                let srcsample = samplefrac >> 8;
                samplefrac += fracstep;
                let s = srcsample as usize;
                let sample = if inwidth == 2 {
                    read_i16(data, s * 2)
                } else {
                    read_i8_shifted(data, s)
                };
                let i = i as usize;
                if outwidth == 2 {
                    write_i16(&mut buffer, i, sample);
                } else {
                    buffer[i] = (sample >> 8) as i8 as u8;
                }
            }
        }
        Some(format!(
            "Sound_Resample: from[{} bit {} kHz] to [{} bit {} kHz]\n",
            inwidth * 8,
            inrate,
            outwidth * 8,
            outrate
        ))
    };

    ResampleOutput {
        buffer,
        samples: outcount,
        size,
        loop_start,
        log_msg,
    }
}

/// snd_utils.c:172-253: `Sound_ResampleInternal`.
/// Адаптация сигнатуры: `tempbuffer` (в C - глобал `sound.tempbuffer`)
/// передаётся явно вторым аргументом. Как в C: результат пишется в
/// `tempbuffer`, поля `sc` (samples/size/loopStart/rate/width) обновляются,
/// исходный `sc->buffer` НЕ заменяется (это делает `Sound_Process` через
/// `Sound_Copy`). `MsgDev` из общей ветки здесь отбрасывается
/// (см. `resample_internal_buffer::log_msg`). Всегда возвращает `true`,
/// как оригинал. `rate/width` сужаются кастом в `u16/u8`, как поля C.
pub fn Sound_ResampleInternal(
    sc: &mut wavdata_t,
    tempbuffer: &mut Vec<u8>,
    inrate: i32,
    inwidth: i32,
    outrate: i32,
    outwidth: i32,
) -> qboolean {
    let out = resample_internal_buffer(
        &sc.buffer,
        sc.channels as i32,
        sc.samples,
        sc.loopStart,
        inrate,
        inwidth,
        outrate,
        outwidth,
    );
    *tempbuffer = out.buffer;
    sc.samples = out.samples;
    sc.size = out.size;
    sc.loopStart = out.loop_start;
    sc.rate = outrate as u16;
    sc.width = outwidth as u8;
    true
}

// === Sound_Process (snd_utils.c:255-284) ====================================

fn sound_process_impl(
    snd: Option<&mut wavdata_t>,
    sound: &mut sndlib_t,
    rate: i32,
    width: i32,
    flags: uint,
) -> qboolean {
    let snd = match snd {
        Some(s) => s,
        None => return false,
    };
    // C: if( !snd || !snd->buffer ) { MsgDev(D_WARN, "Sound_Process: NULL sound\n"); return false; }
    if snd.buffer.is_empty() {
        return false;
    }

    let mut result = true;
    if (flags & SOUND_RESAMPLE) != 0 && (width > 0 || rate > 0) {
        let inrate = snd.rate as i32;
        let inwidth = snd.width as i32;
        if Sound_ResampleInternal(snd, &mut sound.tempbuffer, inrate, inwidth, rate, width) {
            let size = snd.size;
            snd.buffer = Sound_Copy(&sound.tempbuffer, size); // unzone buffer (memcpy из temp)
            // tempbuffer намеренно не трогаем, как в комментарии C
        } else {
            result = false;
        }
    }
    result
}

/// snd_utils.c:255-284: `Sound_Process`.
/// Адаптация: `wavdata_t **` -> `Option<&mut wavdata_t>` (None = NULL `*wav`),
/// глобал `sound` - явным параметром.
/// ВНИМАНИЕ, баг оригинала сохранён 1:1: функция ВСЕГДА возвращает `false`
/// (строка 283), даже при успешном resample - локальный `result` игнорируется.
/// Для исправленной версии см. `Sound_Process_fixed`.
pub fn Sound_Process(
    snd: Option<&mut wavdata_t>,
    sound: &mut sndlib_t,
    rate: i32,
    width: i32,
    flags: uint,
) -> qboolean {
    let _result = sound_process_impl(snd, sound, rate, width, flags);
    false
}

/// Исправленный вариант `Sound_Process` (ложется поверх того же ядра):
/// возвращает `result` из C (true при успешном/не требовавшемся resample,
/// false при NULL-звуке). В оригинале такого символа нет - добавка к батчу.
pub fn Sound_Process_fixed(
    snd: Option<&mut wavdata_t>,
    sound: &mut sndlib_t,
    rate: i32,
    width: i32,
    flags: uint,
) -> qboolean {
    sound_process_impl(snd, sound, rate, width, flags)
}

// === Тесты ==================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn wavdata(buffer: Vec<u8>, channels: u8, width: u8, samples: i32, loop_start: i32) -> wavdata_t {
        let size = buffer.len();
        wavdata_t {
            rate: 11025,
            width,
            channels,
            loopStart: loop_start,
            samples,
            type_: 0,
            flags: 0,
            buffer,
            size,
        }
    }

    fn header(n_channels: i16, bits: i16, avg_bytes_per_sec: i32) -> Vec<u8> {
        let mut h = vec![0u8; wavehdr_t::SIZE];
        h[0..4].copy_from_slice(&RIFFHEADER.to_le_bytes());
        h[8..12].copy_from_slice(&WAVEHEADER.to_le_bytes());
        h[12..16].copy_from_slice(&FORMHEADER.to_le_bytes());
        h[20..22].copy_from_slice(&1i16.to_le_bytes()); // wFormatTag = PCM
        h[22..24].copy_from_slice(&n_channels.to_le_bytes());
        h[24..28].copy_from_slice(&11025i32.to_le_bytes()); // nSamplesPerSec
        h[28..32].copy_from_slice(&avg_bytes_per_sec.to_le_bytes());
        h[34..36].copy_from_slice(&bits.to_le_bytes());
        h
    }

    // --- таблицы / Sound_Init ---

    #[test]
    fn init_normal_installs_game_tables() {
        let mut s = sndlib_t::default();
        Sound_Init(&mut s, HOST_NORMAL);
        assert_eq!(s.loadformats.len(), 5);
        assert_eq!(s.loadformats[0].ext, Some("wav"));
        assert_eq!(s.loadformats[2].ext, Some("mp3"));
        assert_eq!(s.loadformats[4].loadfunc, None); // терминатор
        assert_eq!(s.streamformat.len(), 3);
        assert_eq!(s.streamformat[0].ext, Some("mp3"));
        assert_eq!(s.streamformat[1].ext, Some("wav"));
        assert_eq!(s.streamformat[2].openfunc, None);
        assert!(s.tempbuffer.is_empty());
    }

    #[test]
    fn init_other_installs_null_tables() {
        let mut s = sndlib_t::default();
        s.tempbuffer = vec![1, 2, 3];
        Sound_Init(&mut s, HOST_DEDICATED);
        assert_eq!(s.loadformats.len(), 1);
        assert_eq!(s.loadformats[0].formatstring, None);
        assert_eq!(s.streamformat.len(), 1);
        assert!(s.tempbuffer.is_empty()); // tempbuffer = NULL
    }

    // --- Sound_Copy ---

    #[test]
    fn copy_takes_prefix() {
        assert_eq!(Sound_Copy(&[9, 8, 7, 6], 2), vec![9, 8]);
    }

    // --- Sound_GetApproxWavePlayLen ---

    #[test]
    fn approx_len_stereo_16bit_half_second() {
        // avg = 11025*2 ch; datasize = 44+22050 => seconds = 22050/22050/2 = 0.5
        let h = header(2, 16, 22050);
        assert_eq!(sound_get_approx_wave_play_len_from_bytes(&h, 44 + 22050), 500);
    }

    #[test]
    fn approx_len_rejects_bad_files() {
        let h = header(2, 16, 22050);
        assert_eq!(sound_get_approx_wave_play_len_from_bytes(&h[..20], 9999), 0); // короткий
        let mut bad = h.clone();
        bad[0] = b'X';
        assert_eq!(sound_get_approx_wave_play_len_from_bytes(&bad, 9999), 0); // не RIFF
        let h24 = header(2, 24, 22050);
        assert_eq!(sound_get_approx_wave_play_len_from_bytes(&h24, 9999), 0); // 24 бита
        let h3 = header(3, 16, 22050);
        assert_eq!(sound_get_approx_wave_play_len_from_bytes(&h3, 9999), 0); // 3 канала
        assert_eq!(sound_get_approx_wave_play_len_from_bytes(&h, 10), 0); // filesize < заголовков
        assert_eq!(Sound_GetApproxWavePlayLen("/nonexistent/nope.wav"), 0);
    }

    #[test]
    fn approx_len_from_slice_mono_8bit() {
        // mono 8bit: avg=11025; файл = 36 hdr + 8 chunk + 11025 data -> 1000 мс
        let mut data = header(1, 8, 11025);
        data.extend_from_slice(&[0u8; chunkhdr_t::SIZE + 11025]);
        assert_eq!(sound_get_approx_wave_play_len_from_slice(&data), 1000);
    }

    // --- Sound_ConvertToSigned ---

    #[test]
    fn convert_mono() {
        let mut out = [0u8; 3];
        Sound_ConvertToSigned(&[0, 128, 255], 1, 3, &mut out);
        assert_eq!(out, [0x80, 0, 0x7F]);
    }

    #[test]
    fn convert_stereo() {
        let mut out = [0u8; 4];
        Sound_ConvertToSigned(&[0, 255, 128, 64], 2, 2, &mut out);
        assert_eq!(out, [0x80, 0x7F, 0, 0xC0]);
        assert_eq!(convert_to_signed(&[0, 255, 128, 64], 2, 2), out.to_vec());
    }

    // --- resample: fast path ---

    #[test]
    fn resample_identity_8bit_fast_path() {
        let out = resample_internal_buffer(&[0, 128, 255], 1, 3, -1, 11025, 1, 11025, 1);
        assert_eq!(out.buffer, vec![0x80, 0, 0x7F]);
        assert_eq!(out.samples, 3);
        assert_eq!(out.size, 3);
        assert_eq!(out.loop_start, -1);
        assert_eq!(out.log_msg, None);
    }

    // --- resample: общий случай ---

    #[test]
    fn resample_mono_16to8_downsample2() {
        let mut data = Vec::new();
        for v in [0i16, 16384, -32768, 32767] {
            data.extend_from_slice(&v.to_le_bytes());
        }
        // stepscale=2: берутся src 0 и 2; -32768>>8 = -128
        let out = resample_internal_buffer(&data, 1, 4, 4, 22050, 2, 11025, 1);
        assert_eq!(out.buffer, vec![0, 0x80]);
        assert_eq!(out.samples, 2);
        assert_eq!(out.size, 2);
        assert_eq!(out.loop_start, 2);
        assert_eq!(
            out.log_msg.as_deref(),
            Some("Sound_Resample: from[16 bit 22050 kHz] to [8 bit 11025 kHz]\n")
        );
    }

    #[test]
    fn resample_mono_8to16_same_rate() {
        // общ. ветка (ширина меняется): (i8)<<8
        let out = resample_internal_buffer(&[0x00, 0x7F, 0x80], 1, 3, -1, 11025, 1, 11025, 2);
        let mut expect = Vec::new();
        for v in [0i16, 32512, -32768] {
            expect.extend_from_slice(&v.to_le_bytes());
        }
        assert_eq!(out.buffer, expect);
        assert_eq!(out.samples, 3);
        assert_eq!(out.size, 6);
    }

    #[test]
    fn resample_stereo_8to16_upsample2() {
        // кадры: (0x00,0x40) (0x80,0xFF); stepscale=0.5 -> src 0,0,1,1
        let data = [0x00u8, 0x40, 0x80, 0xFF];
        let out = resample_internal_buffer(&data, 2, 2, -1, 11025, 1, 22050, 2);
        let mut expect = Vec::new();
        for v in [0i16, 16384, 0, 16384, -32768, -256, -32768, -256] {
            expect.extend_from_slice(&v.to_le_bytes());
        }
        assert_eq!(out.buffer, expect);
        assert_eq!(out.samples, 4);
        assert_eq!(out.size, 16);
    }

    #[test]
    fn resample_stereo_16to16_downsample2() {
        let mut data = Vec::new();
        for v in [100i16, -100, 200, -200, 300, -300] {
            data.extend_from_slice(&v.to_le_bytes());
        }
        let out = resample_internal_buffer(&data, 2, 3, -1, 22050, 2, 11025, 2);
        let mut expect = Vec::new();
        for v in [100i16, -100, 300, -300] {
            expect.extend_from_slice(&v.to_le_bytes());
        }
        // outcount = trunc(3/2)=1 -> только первый кадр... пересчёт ниже
        assert_eq!(out.samples, 1);
        assert_eq!(out.buffer, expect[..4].to_vec());
    }

    // --- Sound_ResampleInternal / Sound_Process ---

    #[test]
    fn resample_internal_wrapper_updates_sc_not_buffer() {
        let mut sc = wavdata(vec![0, 128, 255], 1, 1, 3, -1);
        let mut temp: Vec<u8> = Vec::new();
        assert!(Sound_ResampleInternal(&mut sc, &mut temp, 11025, 1, 11025, 1));
        assert_eq!(temp, vec![0x80, 0, 0x7F]);
        assert_eq!(sc.buffer, vec![0, 128, 255]); // оригинал не тронут (как в C)
        assert_eq!(sc.samples, 3);
        assert_eq!(sc.size, 3);
        assert_eq!(sc.rate, 11025);
        assert_eq!(sc.width, 1);
    }

    #[test]
    fn process_resamples_buffer_via_copy() {
        let mut sc = wavdata(vec![0, 128, 255, 64, 255, 0], 1, 1, 6, -1);
        let mut sound = sndlib_t::default();
        let ok = Sound_Process_fixed(Some(&mut sc), &mut sound, 11025, 1, SOUND_RESAMPLE);
        assert!(ok);
        assert_eq!(sc.buffer, vec![0x80, 0, 0x7F, 0xC0, 0x7F, 0x80]);
        assert_eq!(sound.tempbuffer, sc.buffer); // tempbuffer не очищается
    }

    #[test]
    fn process_always_false_bug_preserved() {
        let mut sc = wavdata(vec![0, 128, 255], 1, 1, 3, -1);
        let mut sound = sndlib_t::default();
        let r = Sound_Process(Some(&mut sc), &mut sound, 11025, 1, SOUND_RESAMPLE);
        assert!(!r); // return false; в C -- даже при успешном resample
        assert_eq!(sc.buffer, vec![0x80, 0, 0x7F]); // но работа сделана
    }

    #[test]
    fn process_null_and_no_resample() {
        let mut sound = sndlib_t::default();
        assert!(!Sound_Process(None, &mut sound, 11025, 1, SOUND_RESAMPLE));
        assert!(!Sound_Process_fixed(None, &mut sound, 11025, 1, SOUND_RESAMPLE));
        let mut empty = wavdata_t::default();
        assert!(!Sound_Process_fixed(Some(&mut empty), &mut sound, 11025, 1, SOUND_RESAMPLE));
        // без флага SOUND_RESAMPLE: fixed=true, буфер не тронут; C-форма всегда false
        let mut sc = wavdata(vec![10, 20], 1, 1, 2, -1);
        assert!(!Sound_Process(Some(&mut sc), &mut sound, 22050, 2, 0));
        assert_eq!(sc.buffer, vec![10, 20]);
        let mut sc2 = wavdata(vec![10, 20], 1, 1, 2, -1);
        assert!(Sound_Process_fixed(Some(&mut sc2), &mut sound, 22050, 2, 0));
        assert_eq!(sc2.buffer, vec![10, 20]);
        let _ = &mut empty;
    }

    #[test]
    fn header_consts_are_le_magic() {
        assert_eq!(RIFFHEADER.to_le_bytes(), *b"RIFF");
        assert_eq!(WAVEHEADER.to_le_bytes(), *b"WAVE");
        assert_eq!(FORMHEADER.to_le_bytes(), *b"fmt ");
        assert_eq!(DATAHEADER.to_le_bytes(), *b"data");
        assert_eq!(wavehdr_t::SIZE, 36);
        assert_eq!(chunkhdr_t::SIZE, 8);
    }
}
