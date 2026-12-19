//! Порт `xash3d/engine/common/soundlib/snd_wav.c` (469 строк) — WAV load & stream.
//!
//! Реальная (не stub) логика файла перенесена byte-exact для валидных
//! входов: посимвольный разбор RIFF-чанков глобалами-аналогами
//! `iff_data/iff_dataPtr/iff_end/iff_lastChunk/iff_chunkLen` (здесь —
//! [`IffReader`] с индексами вместо указателей), `GetLittleShort/Long`,
//! `FindNextChunk/FindChunk`, `Sound_LoadWAV` (fmt 1 = PCM, fmt 85 =
//! MPEG-в-WAV-контейнере с делегированием в `Sound_LoadMPG`), cue/LIST
//! loop-marker parse, 8-bit→signed конверсия, и файловый stream-путь
//! (`StreamFindNextChunk`, `Stream_OpenWAV/ReadWAV/SetPosWAV/GetPosWAV/FreeWAV`).
//!
//! Сохранённые C-quirks оригинала (см. SUMMARY.md):
//! - приоритет в условии лимита чанка `iff_chunkLen < 0 || !Q_strcmp(name,"LIST") && end < ptr+4 || len > 100MB`
//!   разобран ровно как в C (`||` ниже `&&`);
//! - в `Stream_OpenWAV` после поиска RIFF читаются следующие 4 байта
//!   (размер RIFF-чанка, а не «WAVE»), и ошибка «missing WAVE» срабатывает
//!   при равенстве считанного плану `WAVE` (инвертированная проверка
//!   оригинала, не «исправлена»);
//! - cue loop: `sound.samples = sound.loopstart + GetLittleLong()` по
//!   смещениям LIST+24/+28 («mark») без полноценного парса;
//! - сравнение `samples < sound.samples` как в C — в uint-домене;
//! - MPEG ветка < 16384: `tempbuffer` на 16384, в `Sound_LoadMPG`
//!   передаётся ровно 16384 байт (в C хвост — неинициализированная
//!   память `Mem_Realloc`; здесь — нули, см. NEEDS);
//! - `Stream_ReadWAV` игнорирует фактическое число прочитанных байт
//!   и возвращает запрошенное (как в C).
//!
//! Безопасные расхождения только там, где в C — UB/OOB-read или
//! деление на ноль на битом входе: усечённые буферы дают `false`,
//! payload за концом файла — `false` вместо memcpy-OOB, нулевые
//! width/channels в stream-пути — `None` вместо SIGFPE.
//!
//! Save-функций в `snd_wav.c` нет (несмотря на «load & save» в шапке
//! файла) — портировать нечего, см. SUMMARY.md.
//!
//! Локальные dedup-типы (помечены `integrator: dedup`, при интеграции
//! свести к скелету движка): [`byte`], [`qboolean`], [`uint`],
//! [`sndformat_t`]/[`WF_PCMDATA`] (`common.h`), [`sndlib_t`]
//! (`soundlib.h`, owned-вариант: `wav`/`tempbuffer` — `Vec<u8>` вместо
//! `byte*`), [`stream_t`] (`stream.h`/`soundlib.h`, минимальный
//! набор полей этого файла, generic по файлу), заголовки чанков
//! [`wavehdr_t`]/[`chunkhdr_t`]. FS-зависимости — трейт [`WavFs`] +
//! файл [`WavFile`] + in-memory реализация [`MemoryFs`]/[`MemoryFile`]
//! для тестов. `Sound_LoadMPG` — трейт [`MpgLoader`]. `MsgDev` —
//! опциональный sink `Vec<String>` в `*_logged` вариантах.
//!
//! Глобальный `sound` из C заменён явным параметром `&mut sndlib_t`
//! (как в соседних батчах, напр. W3-B034/W3-B016).

#![allow(non_camel_case_types, non_snake_case)]
#![forbid(unsafe_code)]

use std::collections::HashMap;
use std::ffi::c_char;

// ---------------------------------------------------------------------------
// dep: базовые типы (integrator: dedup)
// ---------------------------------------------------------------------------

/// C: `typedef unsigned char byte;` (`common/xash3d_types.h:4`, dedup).
pub type byte = u8;

/// C: `typedef unsigned int uint;` (dedup — минимальное локальное определение).
pub type uint = u32;

/// C: `typedef enum { false, true } qboolean;` (`common/xash3d_types.h:20`,
/// dedup). В C (не C++) это int-enum размером 4 байта; здесь
/// `#[repr(C)]`-enum тех же размеров + `FALSE`/`TRUE` и `From<bool>`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum qboolean {
    False = 0,
    True = 1,
}

/// C: `false` (значение 0 enum `qboolean`).
pub const FALSE: qboolean = qboolean::False;
/// C: `true` (значение 1 enum `qboolean`).
pub const TRUE: qboolean = qboolean::True;

impl From<bool> for qboolean {
    fn from(b: bool) -> Self {
        if b {
            qboolean::True
        } else {
            qboolean::False
        }
    }
}

impl From<qboolean> for bool {
    fn from(q: qboolean) -> Self {
        q == qboolean::True
    }
}

// ---------------------------------------------------------------------------
// dep: sndformat_t (integrator: dedup, `common.h:692-698`)
// ---------------------------------------------------------------------------

/// C: `WF_UNKNOWN = 0` (`typedef enum … sndformat_t` в `common.h`, dedup).
pub const WF_UNKNOWN: i32 = 0;
/// C: `WF_PCMDATA` (= 1).
pub const WF_PCMDATA: i32 = 1;
/// C: `WF_MPGDATA` (= 2).
pub const WF_MPGDATA: i32 = 2;
/// C: `WF_TOTALCOUNT` (= 3, must be last).
pub const WF_TOTALCOUNT: i32 = 3;
/// C: `typedef enum { WF_UNKNOWN=0, WF_PCMDATA, WF_MPGDATA, WF_TOTALCOUNT } sndformat_t;` (dedup).
pub type sndformat_t = i32;

// ---------------------------------------------------------------------------
// consts from soundlib.h / snd_wav.c
// ---------------------------------------------------------------------------

/// C: `#define OUTBUF_SIZE 8192` (`soundlib.h:21`).
pub const OUTBUF_SIZE: usize = 8192;

/// C: `#define RIFFHEADER (('F'<<24)+('F'<<16)+('I'<<8)+'R')` («RIFF» little-endian, `soundlib.h:88`).
pub const RIFFHEADER: i32 = (('F' as i32) << 24) + (('F' as i32) << 16) + (('I' as i32) << 8) + ('R' as i32);
/// C: `#define WAVEHEADER (('E'<<24)+('V'<<16)+('A'<<8)+'W')` (`soundlib.h:89`).
pub const WAVEHEADER: i32 = (('E' as i32) << 24) + (('V' as i32) << 16) + (('A' as i32) << 8) + ('W' as i32);
/// C: `#define FORMHEADER ((' '<<24)+('t'<<16)+('m'<<8)+'f')` (`soundlib.h:90`, «fmt »).
pub const FORMHEADER: i32 = ((' ' as i32) << 24) + (('t' as i32) << 16) + (('m' as i32) << 8) + ('f' as i32);
/// C: `#define DATAHEADER (('a'<<24)+('t'<<16)+('a'<<8)+'d')` (`soundlib.h:91`).
pub const DATAHEADER: i32 = (('a' as i32) << 24) + (('t' as i32) << 16) + (('a' as i32) << 8) + ('d' as i32);

/// C: лимит в `FindNextChunk` — `1024 * 1024 * 100` (100 MB, комментарий в коде).
pub const MAX_CHUNK_LEN: i32 = 1024 * 1024 * 100;

/// C: `16384` — порог/размер буфера MPEG-ветки в `Sound_LoadWAV`.
pub const MPG_TEMP_BUFFER_SIZE: usize = 16384;

// ---------------------------------------------------------------------------
// dep: wavehdr_t / chunkhdr_t (integrator: dedup, `soundlib.h:93-112`)
// В `snd_wav.c` напрямую не используются — заголовок лежит рядом, перенесён
// для полноты; значения/поля — как в C.
// ---------------------------------------------------------------------------

/// C: `typedef struct { int riff_id; int rLen; int wave_id; int fmt_id;
/// int pcm_header_len; short wFormatTag; short nChannels;
/// int nSamplesPerSec; int nAvgBytesPerSec; short nBlockAlign;
/// short nBitsPerSample; } wavehdr_t;` (`soundlib.h:93`, dedup).
/// На 64-бит: 36 байт, `wFormatTag` @20, `nBitsPerSample` @34.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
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

/// C: `typedef struct { int data_id; int dLen; } chunkhdr_t;` (`soundlib.h:111`, dedup).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct chunkhdr_t {
    pub data_id: i32,
    pub dLen: i32,
}

// ---------------------------------------------------------------------------
// dep: sndlib_t (integrator: dedup, `soundlib.h:42-60`) — минимальный owned
// вариант: поля `loadformats`/`streamformat` (указатели на таблицы
// форматов, в `snd_wav.c` не используются) опущены; `wav`/`tempbuffer`
// — `Vec<u8>` вместо `byte*` (владение вместо `Mem_Alloc`/`host.soundpool`).
// ---------------------------------------------------------------------------

/// C: `typedef struct sndlib_s { … } sndlib_t;` (`soundlib.h:42`, dedup).
/// `type` из C назван `type_` (Rust keyword).
#[derive(Debug, Clone, Default)]
pub struct sndlib_s {
    /// C: `int type; // sound type`
    pub type_: i32,
    /// C: `int rate; // num samples per second`
    pub rate: i32,
    /// C: `int width; // resolution - bits divided by 8`
    pub width: i32,
    /// C: `int channels; // 1 - mono, 2 - stereo`
    pub channels: i32,
    /// C: `int loopstart; // start looping from`
    pub loopstart: i32,
    /// C: `uint samples; // total samplecount in sound`
    pub samples: uint,
    /// C: `uint flags; // additional sound flags`
    pub flags: uint,
    /// C: `size_t size; // sound unpacked size`
    pub size: usize,
    /// C: `byte *wav;` — здесь owned `Vec<u8>` (dedup).
    pub wav: Vec<byte>,
    /// C: `byte *tempbuffer; // for convert operations` — здесь `Vec<u8>` (dedup).
    pub tempbuffer: Vec<byte>,
    /// C: `int cmd_flags;`
    pub cmd_flags: i32,
}

/// C: `sndlib_t`
pub type sndlib_t = sndlib_s;

// ---------------------------------------------------------------------------
// dep: stream_t (integrator: dedup, `soundlib.h:62-78`) — минимальная
// версия: только поля, которые трогает `snd_wav.c`, generic по файлу
// вместо `file_t*`. Поля mpeg-декодера (`format`/`ptr`/`temp[8192]`/
// `timejump`) опущены (в этом файле не используются).
// ---------------------------------------------------------------------------

/// C: `struct stream_s { … } stream_t;` (`soundlib.h:62`, dedup, минимальный).
/// `type` из C назван `type_`.
#[derive(Debug, Clone)]
pub struct stream_s<F: WavFile> {
    /// C: `file_t *file;` — здесь `Option<F>` (generic файл, dedup).
    pub file: Option<F>,
    /// C: `int width; // resolution - num bits divided by 8`
    pub width: i32,
    /// C: `int rate;`
    pub rate: i32,
    /// C: `int channels;`
    pub channels: i32,
    /// C: `int type; // wavtype`
    pub type_: i32,
    /// C: `size_t size; // total stream size`
    pub size: usize,
    /// C: `int pos; // actual track position`
    pub pos: i32,
    /// C: `int buffsize; // cached buffer size` (здесь — длина заголовка, как в C)
    pub buffsize: i32,
}

/// C: `stream_t`
pub type stream_t<F> = stream_s<F>;

// ---------------------------------------------------------------------------
// dep: FS (integrator: dedup) — локальный трейт вместо движкового `file_t`
// и `FS_Open/FS_Read/FS_Seek/FS_Tell/FS_Eof/FS_Close` (`common.h:489-512`).
// Семантика повторяяет C: `seek` возвращает 0 при успехе / -1 при ошибке
// (как `fseek` под `FS_Seek`), `read` — число прочитанных байт
// (`fs_offset_t`), `tell` — `fs_offset_t` (здесь `i64`, как `off_t`).
// ---------------------------------------------------------------------------

/// C: `SEEK_SET` (`stdio.h`, dedup).
pub const SEEK_SET: i32 = 0;
/// C: `SEEK_CUR` (`stdio.h`, dedup).
pub const SEEK_CUR: i32 = 1;
/// C: `SEEK_END` (`stdio.h`, dedup; в этом файле не используется).
pub const SEEK_END: i32 = 2;

/// Один открытый файл FS (integrator: dedup — локальный трейт вместо `file_t`).
pub trait WavFile {
    /// C: `int FS_Seek( file_t *file, fs_offset_t offset, int whence );`
    /// Возврат: 0 — успех, -1 — ошибка (как обёртка над `fseek` в движке).
    fn seek(&mut self, offset: i64, whence: i32) -> i32;
    /// C: `fs_offset_t FS_Read( file_t *file, void *buffer, size_t buffersize );`
    /// Возврат: фактически прочитано байт.
    fn read(&mut self, buffer: &mut [u8]) -> i64;
    /// C: `fs_offset_t FS_Tell( file_t *file );`
    fn tell(&mut self) -> i64;
    /// C: `qboolean FS_Eof( file_t *file );`
    fn eof(&mut self) -> bool;
    /// C: `int FS_Close( file_t *file );` — по умолчанию no-op
    /// (реальная реализация закрывает при Drop/close по своему усмотрению).
    fn close(&mut self) {}
}

/// Фабрика файлов FS (integrator: dedup — локальный трейт вместо `FS_Open`).
pub trait WavFs {
    /// Тип открытого файла.
    type File: WavFile;
    /// C: `file_t *FS_Open( const char *filepath, const char *mode, qboolean gamedironly );`
    /// `None` = NULL (не найден).
    fn fs_open(&mut self, filepath: &str, mode: &str, gamedironly: bool) -> Option<Self::File>;
}

/// In-memory файл для тестов/интеграции (dedup: реализация [`WavFile`]
/// поверх `Vec<u8>` с `fseek`-семантикой: seek за начало — -1, seek за
/// конец разрешён, read у конца — 0 байт, eof ⇔ pos >= len).
#[derive(Debug, Clone, Default)]
pub struct MemoryFile {
    data: Vec<u8>,
    pos: i64,
}

impl MemoryFile {
    /// Создать файл из содержимого, позиция 0.
    pub fn new(data: Vec<u8>) -> Self {
        MemoryFile { data, pos: 0 }
    }
    /// Текущая позиция (без заголовка не учитывается — как `ftell`).
    pub fn position(&self) -> i64 {
        self.pos
    }
    /// Содержимое файла.
    pub fn data(&self) -> &[u8] {
        &self.data
    }
}

impl WavFile for MemoryFile {
    fn seek(&mut self, offset: i64, whence: i32) -> i32 {
        let base: i64 = match whence {
            SEEK_SET => 0,
            SEEK_CUR => self.pos,
            SEEK_END => self.data.len() as i64,
            _ => return -1,
        };
        let new_pos = base.wrapping_add(offset);
        if new_pos < 0 {
            return -1;
        }
        self.pos = new_pos;
        0
    }

    fn read(&mut self, buffer: &mut [u8]) -> i64 {
        if self.pos < 0 || self.pos as usize >= self.data.len() {
            return 0;
        }
        let start = self.pos as usize;
        let n = std::cmp::min(buffer.len(), self.data.len() - start);
        buffer[..n].copy_from_slice(&self.data[start..start + n]);
        self.pos += n as i64;
        n as i64
    }

    fn tell(&mut self) -> i64 {
        self.pos
    }

    fn eof(&mut self) -> bool {
        self.pos >= self.data.len() as i64
    }
}

/// In-memory FS из карты имя→содержимое (dedup: реализация [`WavFs`]
/// для тестов; `mode`/`gamedironly` игнорируются).
#[derive(Debug, Clone, Default)]
pub struct MemoryFs {
    files: HashMap<String, Vec<u8>>,
}

impl MemoryFs {
    /// Пустая FS.
    pub fn new() -> Self {
        MemoryFs {
            files: HashMap::new(),
        }
    }
    /// Положить файл в карту (тест-хелпер).
    pub fn insert(&mut self, name: &str, data: Vec<u8>) {
        self.files.insert(name.to_string(), data);
    }
}

impl WavFs for MemoryFs {
    type File = MemoryFile;

    fn fs_open(&mut self, filepath: &str, _mode: &str, _gamedironly: bool) -> Option<MemoryFile> {
        self.files
            .get(filepath)
            .map(|d| MemoryFile::new(d.clone()))
    }
}

// ---------------------------------------------------------------------------
// dep: Sound_LoadMPG (integrator: dedup) — тело живёт в `snd_mp3.c`,
// здесь только точка делегирования для fmt==85 ветки.
// ---------------------------------------------------------------------------

/// Точка делегирования в `Sound_LoadMPG` (`snd_mp3.c`, integrator: dedup).
/// Дефолтная реализация — `FALSE` (для `()`).
pub trait MpgLoader {
    /// C: `qboolean Sound_LoadMPG( const char *name, const byte *buffer, size_t filesize );`
    fn sound_load_mpg(&mut self, _sound: &mut sndlib_t, _name: &str, _buffer: &[u8]) -> qboolean {
        FALSE
    }
}

/// Пустой загрузчик MPEG: всегда `FALSE` (instance для PCM-only путей).
impl MpgLoader for () {}

// ---------------------------------------------------------------------------
// dep: MsgDev sink (integrator: dedup) — точные строки оригинала.
// ---------------------------------------------------------------------------

fn log_push(log: &mut Vec<String>, msg: String) {
    log.push(msg);
}

// ---------------------------------------------------------------------------
// IffReader — эквивалент глобалов `iff_data/iff_dataPtr/iff_end/iff_lastChunk/
// iff_chunkLen` из snd_wav.c (указатели заменены индексами/`Option`).
// ---------------------------------------------------------------------------

struct IffReader<'a> {
    buf: &'a [u8],
    /// C: `iff_dataPtr` (NULL → None).
    ptr: Option<usize>,
    /// C: `iff_lastChunk`.
    last_chunk: usize,
    /// C: `iff_chunkLen`.
    chunk_len: i32,
}

impl<'a> IffReader<'a> {
    fn new(buf: &'a [u8]) -> Self {
        IffReader {
            buf,
            ptr: None,
            last_chunk: 0,
            chunk_len: 0,
        }
    }

    /// C: `GetLittleShort` (static). Читает i16 LE из `ptr`, сдвигает на 2.
    /// Расхождение только на усечённом входе (в C — OOB read/UB):
    /// здесь `None` + ptr без сдвига логически выше по стеку = false.
    fn get_little_short(&mut self) -> Option<i16> {
        let p = self.ptr?;
        let end = p.checked_add(2)?;
        let b = self.buf.get(p..end)?;
        self.ptr = Some(end);
        Some(i16::from_le_bytes([b[0], b[1]]))
    }

    /// C: `GetLittleLong` (static). Читает i32 LE из `ptr`, сдвигает на 4.
    fn get_little_long(&mut self) -> Option<i32> {
        let p = self.ptr?;
        let end = p.checked_add(4)?;
        let b = self.buf.get(p..end)?;
        self.ptr = Some(end);
        Some(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    /// C: `FindNextChunk` (static). Идёт от `iff_lastChunk` по цепочке
    /// чанков; при успехе `ptr` — начало найденного чанка,
    /// `last_chunk` — начало следующего (с паддингом к чётному).
    fn find_next_chunk(&mut self, name: &[u8; 4]) {
        loop {
            let start = self.last_chunk;
            self.ptr = Some(start);

            if start >= self.buf.len() {
                // didn't find the chunk
                self.ptr = None;
                return;
            }

            // C: `iff_dataPtr += 4; iff_chunkLen = GetLittleLong();`
            // Нужны 8 байт заголовка (id+len); на усечённом входе в C —
            // OOB read, здесь — «не найден».
            match start.checked_add(8) {
                Some(header_end) if header_end <= self.buf.len() => {}
                _ => {
                    self.ptr = None;
                    return;
                }
            }
            self.ptr = Some(start + 4);
            match self.get_little_long() {
                Some(v) => self.chunk_len = v,
                None => {
                    self.ptr = None;
                    return;
                }
            }
            let after_len = start + 8; // iff_dataPtr после GetLittleLong

            // C (дословно, с приоритетом `&&` выше `||`):
            //   iff_chunkLen < 0
            //   || !Q_strcmp(name, "LIST") && iff_end < iff_dataPtr + 4
            //   || iff_chunkLen > 1024*1024*100
            // `Q_strcmp(name,"LIST")==0` ⇔ имя — ровно "LIST" (все вызовы
            // в файле передают 4-символьные литералы).
            if self.chunk_len < 0
                || (*name == *b"LIST" && self.buf.len() < after_len + 4)
                || self.chunk_len > MAX_CHUNK_LEN
            {
                self.ptr = None;
                return;
            }

            self.ptr = Some(start);
            // C: `iff_lastChunk = iff_dataPtr + 8 + ((iff_chunkLen + 1) & ~1);`
            self.last_chunk = start + 8 + ((self.chunk_len + 1) & !1) as usize;

            // C: `if( !Q_strncmp( (char *)iff_dataPtr, name, 4 )) return;`
            if self.buf[start..start + 4] == *name {
                return;
            }
        }
    }

    /// C: `FindChunk` (static): `iff_lastChunk = iff_data; FindNextChunk(name);`
    fn find_chunk(&mut self, from: usize, name: &[u8; 4]) {
        self.last_chunk = from;
        self.find_next_chunk(name);
    }
}

// ---------------------------------------------------------------------------
// StreamFindNextChunk
// ---------------------------------------------------------------------------

/// C: `qboolean StreamFindNextChunk( file_t *file, const char *name, int *last_chunk );`
///
/// Идёт по файлу от `*last_chunk`: seek в начало чанка, пропуск id,
/// чтение длины, `*last_chunk = tell + 8 + ((len+1)&~1)` (tell после
/// seek(-8) = начало чанка), чтение id и сравнение с `name`.
/// Короткое чтение длины/id в C оставляет хвост неинициализированным;
/// здесь недостающие байты — нули (расхождение только на битом входе).
pub fn stream_find_next_chunk<F: WavFile>(
    file: &mut F,
    name: &[u8; 4],
    last_chunk: &mut i32,
) -> qboolean {
    loop {
        file.seek(*last_chunk as i64, SEEK_SET);

        if file.eof() {
            return FALSE; // didn't find the chunk
        }

        file.seek(4, SEEK_CUR);
        let mut len_buf = [0u8; 4];
        file.read(&mut len_buf);
        let iff_chunk_len = i32::from_le_bytes(len_buf);
        if iff_chunk_len < 0 {
            return FALSE; // didn't find the chunk
        }

        file.seek(-8, SEEK_CUR);
        *last_chunk = (file.tell() as i32)
            .wrapping_add(8)
            .wrapping_add((iff_chunk_len.wrapping_add(1)) & !1);
        let mut chunk_name = [0u8; 4];
        file.read(&mut chunk_name);

        if &chunk_name == name {
            return TRUE;
        }
    }
}

/// C-имя: `StreamFindNextChunk`.
pub fn StreamFindNextChunk<F: WavFile>(
    file: &mut F,
    name: &[u8; 4],
    last_chunk: &mut i32,
) -> qboolean {
    stream_find_next_chunk(file, name, last_chunk)
}

// ---------------------------------------------------------------------------
// Sound_LoadWAV
// ---------------------------------------------------------------------------

fn sound_load_wav_impl(
    sound: &mut sndlib_t,
    name: &str,
    buffer: &[u8],
    mpg: &mut dyn MpgLoader,
    log: &mut Vec<String>,
) -> qboolean {
    // C: `if( !buffer || filesize <= 0 ) return false;`
    // (filesize — size_t, здесь buffer пуст ⇔ filesize == 0).
    if buffer.is_empty() {
        return FALSE;
    }

    let mut iff = IffReader::new(buffer);

    // find "RIFF" chunk
    iff.find_chunk(0, b"RIFF");

    let riff_found = iff
        .ptr
        .is_some_and(|p| iff.buf.get(p + 8..p + 12) == Some(b"WAVE" as &[u8]));
    if !riff_found {
        log_push(
            log,
            format!("Sound_LoadWAV: {name} missing 'RIFF/WAVE' chunks\n"),
        );
        return FALSE;
    }
    let riff_ptr = iff.ptr.unwrap();
    // C: `iff_data = iff_dataPtr + 12;` — все следующие поиски (fmt/cue/data)
    // стартуют отсюда (FindChunk сбрасывает lastChunk в iff_data).
    let iff_data = riff_ptr + 12;

    // get "fmt " chunk
    iff.find_chunk(iff_data, b"fmt ");
    let fmt_ptr = match iff.ptr {
        Some(p) => p,
        None => {
            log_push(
                log,
                format!("Sound_LoadWAV: {name} missing 'fmt ' chunk\n"),
            );
            return FALSE;
        }
    };

    iff.ptr = Some(fmt_ptr + 8);
    let fmt = match iff.get_little_short() {
        Some(v) => v,
        None => return FALSE, // усечено (в C — OOB read)
    };

    let mut mpeg_stream = false;
    if fmt != 1 {
        if fmt != 85 {
            log_push(
                log,
                format!("Sound_LoadWAV: {name} not a microsoft PCM format\n"),
            );
            return FALSE;
        } else {
            // mpeg stream in wav container
            mpeg_stream = true;
        }
    }

    let channels = match iff.get_little_short() {
        Some(v) => v,
        None => return FALSE,
    };
    sound.channels = channels as i32;
    if sound.channels != 1 && sound.channels != 2 {
        log_push(
            log,
            format!(
                "Sound_LoadWAV: only mono and stereo WAV files supported ({name})\n"
            ),
        );
        return FALSE;
    }

    sound.rate = match iff.get_little_long() {
        Some(v) => v,
        None => return FALSE,
    };
    // C: `iff_dataPtr += 6;`
    if let Some(p) = iff.ptr {
        iff.ptr = Some(p + 6);
    }

    let bits = match iff.get_little_short() {
        Some(v) => v,
        None => return FALSE,
    };
    sound.width = (bits / 8) as i32;
    if mpeg_stream {
        sound.width = 2; // mp3 always 16bit
    }

    if sound.width != 1 && sound.width != 2 {
        log_push(
            log,
            format!(
                "Sound_LoadWAV: only 8 and 16 bit WAV files supported ({name})\n"
            ),
        );
        return FALSE;
    }

    // get cue chunk
    iff.find_chunk(iff_data, b"cue ");
    if iff.ptr.is_some() {
        let cue_ptr = iff.ptr.unwrap();
        iff.ptr = Some(cue_ptr + 32);
        sound.loopstart = match iff.get_little_long() {
            Some(v) => v,
            None => return FALSE,
        };
        // if the next chunk is a LIST chunk, look for a cue length marker
        // (FindNextChunk продолжает с iff_lastChunk, выставленного поиском cue)
        iff.find_next_chunk(b"LIST");

        if let Some(list_ptr) = iff.ptr {
            if iff.buf.get(list_ptr + 28..list_ptr + 32) == Some(b"mark" as &[u8]) {
                // this is not a proper parse, but it works with CoolEdit...
                iff.ptr = Some(list_ptr + 24);
                let loop_len = match iff.get_little_long() {
                    Some(v) => v,
                    None => return FALSE,
                };
                // samples in loop (C: int-сложение, затем uint-присваивание)
                sound.samples = sound.loopstart.wrapping_add(loop_len) as uint;
            }
        }
    } else {
        sound.loopstart = -1;
        sound.samples = 0;
    }

    // find data chunk
    iff.find_chunk(iff_data, b"data");
    let data_ptr = match iff.ptr {
        Some(p) => p,
        None => {
            log_push(
                log,
                format!("Sound_LoadWAV: {name} missing 'data' chunk\n"),
            );
            return FALSE;
        }
    };

    iff.ptr = Some(data_ptr + 4);
    let data_len = match iff.get_little_long() {
        Some(v) => v,
        None => return FALSE,
    };
    // сюда iff_dataPtr указывает ровно на payload (начало данных)
    let payload_start = iff.ptr.unwrap();
    let samples = data_len / sound.width;

    if sound.samples != 0 {
        // C: `if( samples < sound.samples )` — int против uint ⇒
        // сравнение в C идёт в uint-домене (int приводится к uint).
        if (samples as uint) < sound.samples {
            log_push(
                log,
                format!("Sound_LoadWAV: {name} has a bad loop length\n"),
            );
            return FALSE;
        }
    } else {
        sound.samples = samples as uint;
    }

    // C: `if( sound.samples <= 0 )` для uint ⇔ == 0.
    if sound.samples == 0 {
        log_push(
            log,
            format!(
                "Sound_LoadWAV: file with {} samples ({name})\n",
                sound.samples as i32
            ),
        );
        return FALSE;
    }
    // Безопасное дополнение: отрицательная длина data в C после
    // uint-приведения даёт «огромное» samples и уходит в memcpy-OOB
    // (UB). Здесь — чистый false (только битый вход).
    if samples < 0 {
        log_push(
            log,
            format!("Sound_LoadWAV: {name} has a bad loop length\n"),
        );
        return FALSE;
    }

    sound.type_ = WF_PCMDATA;
    sound.samples /= sound.channels as uint;

    // g-cont. get support for mp3 streams packed in wav container
    if mpeg_stream {
        let hdr_size = payload_start; // C: (iff_dataPtr - buffer)
        let rest = &buffer[hdr_size..];
        if rest.len() < MPG_TEMP_BUFFER_SIZE {
            // C: Mem_Realloc(tempbuffer, 16384) + memcpy(rest) +
            // Sound_LoadMPG(name, tempbuffer, 16384).
            // Хвост в C неинициализирован; здесь — нули (см. NEEDS).
            sound.tempbuffer.resize(MPG_TEMP_BUFFER_SIZE, 0);
            sound.tempbuffer[..rest.len()].copy_from_slice(rest);
            let tmp = sound.tempbuffer.clone();
            return mpg.sound_load_mpg(sound, name, &tmp);
        }
        return mpg.sound_load_mpg(sound, name, rest);
    }

    // Load the data
    // C: `sound.size = sound.samples * sound.width * sound.channels;`
    // (uint-арифметика в C; здесь wrapping_mul в uint-домене как в C).
    let size32 = sound
        .samples
        .wrapping_mul(sound.width as uint)
        .wrapping_mul(sound.channels as uint);
    sound.size = size32 as usize;

    // C: Q_memcpy по sound.size без проверки остатка файла (OOB — UB);
    // здесь payload за концом буфера ⇒ false.
    let payload = match buffer.get(payload_start..payload_start + sound.size) {
        Some(p) => p,
        None => return FALSE,
    };
    sound.wav = payload.to_vec();

    // now convert 8-bit sounds to signed
    if sound.width == 1 {
        for i in 0..sound.samples {
            for j in 0..sound.channels as uint {
                let idx = (i as usize).wrapping_mul(sound.channels.max(0) as usize)
                    .wrapping_add(j as usize);
                if idx < sound.wav.len() {
                    // C: (byte)((int)(byte)*pData - 128) — те же биты.
                    sound.wav[idx] = sound.wav[idx].wrapping_sub(128);
                }
            }
        }
    }

    TRUE
}

/// C: `qboolean Sound_LoadWAV( const char *name, const byte *buffer, size_t filesize );`
/// (тихая версия: `MsgDev` отброшен; версия с логом — [`sound_load_wav_logged`]).
/// Глобальный `sound` движка — явный параметр `sound`.
pub fn sound_load_wav(
    sound: &mut sndlib_t,
    name: &str,
    buffer: &[u8],
    mpg: &mut dyn MpgLoader,
) -> qboolean {
    let mut sink: Vec<String> = Vec::new();
    sound_load_wav_impl(sound, name, buffer, mpg, &mut sink)
}

/// Как [`sound_load_wav`], но сообщения `MsgDev(D_ERROR/D_WARN, …)` в
/// точных строках оригинала складываются в `log`.
pub fn sound_load_wav_logged(
    sound: &mut sndlib_t,
    name: &str,
    buffer: &[u8],
    mpg: &mut dyn MpgLoader,
    log: &mut Vec<String>,
) -> qboolean {
    sound_load_wav_impl(sound, name, buffer, mpg, log)
}

/// C-имя: `Sound_LoadWAV`.
pub fn Sound_LoadWAV(
    sound: &mut sndlib_t,
    name: &str,
    buffer: &[u8],
    mpg: &mut dyn MpgLoader,
) -> qboolean {
    sound_load_wav(sound, name, buffer, mpg)
}

// ---------------------------------------------------------------------------
// Stream_OpenWAV / Stream_ReadWAV / Stream_SetPosWAV / Stream_GetPosWAV /
// Stream_FreeWAV
// ---------------------------------------------------------------------------

fn read_i16<F: WavFile>(file: &mut F) -> i16 {
    let mut b = [0u8; 2];
    file.read(&mut b);
    i16::from_le_bytes(b)
}

fn read_i32<F: WavFile>(file: &mut F) -> i32 {
    let mut b = [0u8; 4];
    file.read(&mut b);
    i32::from_le_bytes(b)
}

fn stream_open_wav_impl<FS: WavFs>(
    sound: &mut sndlib_t,
    fs: &mut FS,
    filename: &str,
    log: &mut Vec<String>,
) -> Option<stream_t<FS::File>> {
    // C: `if( !filename || !*filename ) return NULL;`
    if filename.is_empty() {
        return None;
    }

    // open
    let mut file = fs.fs_open(filename, "rb", false)?;
    // helper: закрыть файл перед return NULL (C: FS_Close(file))
    macro_rules! fail {
        ($msg:expr) => {{
            log_push(log, $msg);
            file.close();
            return None;
        }};
    }

    // find "RIFF" chunk
    let mut last_chunk: i32 = 0;
    if stream_find_next_chunk(&mut file, b"RIFF", &mut last_chunk) == FALSE {
        fail!(format!(
            "Stream_OpenWAV: {filename} missing RIFF chunk\n"
        ));
    }

    let mut chunk_name = [0u8; 4];
    file.read(&mut chunk_name);
    // C-QUIRK (byte-exact, не чинить): позиция файла после
    // StreamFindNextChunk — на id «RIFF», поэтому читается поле
    // длины RIFF-чанка (4 байта), а не «WAVE», и условие инвертировано:
    // ошибка «missing WAVE» срабатывает, только если считанные байты
    // в точности равны "WAVE". Для любого валидного WAV (длина RIFF
    // не равна 0x45564157) проверка молча пропускается.
    if &chunk_name == b"WAVE" {
        fail!(format!(
            "Stream_OpenWAV: {filename} missing WAVE chunk\n"
        ));
    }

    // get "fmt " chunk
    let iff_data_i = (file.tell() as i32).wrapping_add(4);
    last_chunk = iff_data_i;
    if stream_find_next_chunk(&mut file, b"fmt ", &mut last_chunk) == FALSE {
        fail!(format!(
            "Stream_OpenWAV: {filename} missing 'fmt ' chunk\n"
        ));
    }

    file.read(&mut chunk_name);

    let t_fmt = read_i16(&mut file);
    if t_fmt != 1 {
        fail!(format!(
            "Stream_OpenWAV: {filename} not a microsoft PCM format\n"
        ));
    }

    let t = read_i16(&mut file);
    sound.channels = t as i32;

    sound.rate = read_i32(&mut file);

    file.seek(6, SEEK_CUR);

    let t = read_i16(&mut file);
    sound.width = (t / 8) as i32;

    sound.loopstart = 0;

    // find data chunk
    last_chunk = iff_data_i;
    if stream_find_next_chunk(&mut file, b"data", &mut last_chunk) == FALSE {
        fail!(format!(
            "Stream_OpenWAV: {filename} missing 'data' chunk\n"
        ));
    }

    let raw_samples = read_i32(&mut file);
    // C делит без проверок: width/channels == 0 ⇒ SIGFPE. Здесь — None
    // (расхождение только на битом входе).
    if sound.width <= 0 || sound.channels <= 0 {
        file.close();
        return None;
    }
    let samples_i = (raw_samples / sound.width) / sound.channels;
    if samples_i <= 0 {
        // В C отрицательные/нулевые samples после приведения к uint
        // дают гигантский stream->size (UB-окрестность); здесь — None.
        file.close();
        return None;
    }
    sound.samples = samples_i as uint;

    // at this point we have valid stream
    let size = sound
        .samples
        .wrapping_mul(sound.width as uint)
        .wrapping_mul(sound.channels as uint) as usize;
    let buffsize = file.tell() as i32; // header length
    Some(stream_t {
        file: Some(file),
        width: sound.width,
        rate: sound.rate,
        channels: sound.channels,
        type_: WF_PCMDATA,
        size,
        pos: 0,
        buffsize,
    })
}

/// C: `stream_t *Stream_OpenWAV( const char *filename );`
/// Глобальный `sound` движка — явный параметр `sound` (поля channels/
/// rate/width/loopstart/samples выставляются в него побочно, как в C).
pub fn stream_open_wav<FS: WavFs>(
    sound: &mut sndlib_t,
    fs: &mut FS,
    filename: &str,
) -> Option<stream_t<FS::File>> {
    let mut sink: Vec<String> = Vec::new();
    stream_open_wav_impl(sound, fs, filename, &mut sink)
}

/// Как [`stream_open_wav`], но `MsgDev`-сообщения складываются в `log`.
pub fn stream_open_wav_logged<FS: WavFs>(
    sound: &mut sndlib_t,
    fs: &mut FS,
    filename: &str,
    log: &mut Vec<String>,
) -> Option<stream_t<FS::File>> {
    stream_open_wav_impl(sound, fs, filename, log)
}

/// C-имя: `Stream_OpenWAV`.
pub fn Stream_OpenWAV<FS: WavFs>(
    sound: &mut sndlib_t,
    fs: &mut FS,
    filename: &str,
) -> Option<stream_t<FS::File>> {
    stream_open_wav(sound, fs, filename)
}

/// C: `int Stream_ReadWAV( stream_t *stream, int bytes, void *buffer );`
/// assume stream is valid (в C — `!stream->file ⇒ 0`; `bytes` молча
/// клампится остатком; результат FS_Read игнорируется, возвращается bytes).
/// Здесь дополнительно: `bytes <= 0 ⇒ 0`, `bytes` не больше `buffer.len()`
/// (C доверяет вызывающему; расхождение только при нарушенном контракте).
/// Переменная `samples` в C считается и не используется — здесь тот же
/// расчёт (при ненулевых делителях) вычисляется и выбрасывается.
pub fn stream_read_wav<F: WavFile>(stream: &mut stream_t<F>, bytes: i32, buffer: &mut [u8]) -> i32 {
    let file = match stream.file.as_mut() {
        Some(f) => f,
        None => return 0, // invalid file
    };

    let remaining = stream.size as i64 - stream.pos as i64;
    if remaining <= 0 {
        return 0;
    }
    if bytes <= 0 {
        return 0;
    }
    let mut bytes_i64 = bytes as i64;
    if bytes_i64 > remaining {
        bytes_i64 = remaining;
    }
    let n = std::cmp::min(bytes_i64 as usize, buffer.len());

    stream.pos = stream.pos.wrapping_add(n as i32);
    if stream.width != 0 && stream.channels != 0 {
        // C: `samples = ( bytes / stream->width ) / stream->channels;` (unused)
        let _samples = (n as i32 / stream.width) / stream.channels;
    }
    file.read(&mut buffer[..n]);

    n as i32
}

/// C-имя: `Stream_ReadWAV`.
pub fn Stream_ReadWAV<F: WavFile>(stream: &mut stream_t<F>, bytes: i32, buffer: &mut [u8]) -> i32 {
    stream_read_wav(stream, bytes, buffer)
}

/// C: `int Stream_SetPosWAV( stream_t *stream, int newpos );`
/// NOTE: `stream->pos` — реальная позиция без заголовка; seek идёт в
/// `buffsize + newpos` (SEEK_SET), успех ⇔ возврат FS_Seek != -1.
/// В C `file == NULL` — crash; здесь `None ⇒ FALSE` (битый вход).
pub fn stream_set_pos_wav<F: WavFile>(stream: &mut stream_t<F>, newpos: i32) -> qboolean {
    let file = match stream.file.as_mut() {
        Some(f) => f,
        None => return FALSE,
    };
    let target = stream.buffsize.wrapping_add(newpos);
    if file.seek(target as i64, SEEK_SET) != -1 {
        stream.pos = newpos;
        return TRUE;
    }
    FALSE
}

/// C-имя: `Stream_SetPosWAV`.
pub fn Stream_SetPosWAV<F: WavFile>(stream: &mut stream_t<F>, newpos: i32) -> qboolean {
    stream_set_pos_wav(stream, newpos)
}

/// C: `int Stream_GetPosWAV( stream_t *stream );` — возвращает `stream->pos`.
pub fn stream_get_pos_wav<F: WavFile>(stream: &stream_t<F>) -> i32 {
    stream.pos
}

/// C-имя: `Stream_GetPosWAV`.
pub fn Stream_GetPosWAV<F: WavFile>(stream: &stream_t<F>) -> i32 {
    stream_get_pos_wav(stream)
}

/// C: `void Stream_FreeWAV( stream_t *stream );`
/// `FS_Close(file)` если файл есть, затем освобождение самого stream
/// (здесь владение — вызывающего: файл изымается и закрывается).
pub fn stream_free_wav<F: WavFile>(stream: &mut stream_t<F>) {
    if let Some(mut f) = stream.file.take() {
        f.close();
    }
}

/// C-имя: `Stream_FreeWAV`.
pub fn Stream_FreeWAV<F: WavFile>(stream: &mut stream_t<F>) {
    stream_free_wav(stream)
}

// ---------------------------------------------------------------------------
// tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    // --- builders ---

    fn chunk(id: &[u8; 4], payload: &[u8]) -> Vec<u8> {
        let mut v = Vec::new();
        v.extend_from_slice(id);
        v.extend_from_slice(&(payload.len() as i32).to_le_bytes());
        v.extend_from_slice(payload);
        if payload.len() % 2 == 1 {
            v.push(0); // padding к чётному, как ожидает FindNextChunk
        }
        v
    }

    fn fmt_payload(format: i16, channels: i16, rate: i32, bits: i16) -> Vec<u8> {
        let mut p = Vec::new();
        p.extend_from_slice(&format.to_le_bytes());
        p.extend_from_slice(&channels.to_le_bytes());
        p.extend_from_slice(&rate.to_le_bytes());
        p.extend_from_slice(&0i32.to_le_bytes()); // avg bytes/sec (пропускается +6 вместе с blockalign)
        p.extend_from_slice(&0i16.to_le_bytes()); // block align
        p.extend_from_slice(&bits.to_le_bytes());
        p
    }

    fn make_wav(chunks: &[Vec<u8>]) -> Vec<u8> {
        let body: Vec<u8> = chunks.concat();
        let mut v = Vec::new();
        v.extend_from_slice(b"RIFF");
        v.extend_from_slice(&((body.len() + 4) as i32).to_le_bytes());
        v.extend_from_slice(b"WAVE");
        v.extend_from_slice(&body);
        v
    }

    fn simple_wav(format: i16, channels: i16, rate: i32, bits: i16, data: &[u8]) -> Vec<u8> {
        make_wav(&[
            chunk(b"fmt ", &fmt_payload(format, channels, rate, bits)),
            chunk(b"data", data),
        ])
    }

    struct RecordingMpg {
        captured: Vec<u8>,
        result: qboolean,
        seen_name: String,
    }

    impl MpgLoader for RecordingMpg {
        fn sound_load_mpg(&mut self, _sound: &mut sndlib_t, name: &str, buffer: &[u8]) -> qboolean {
            self.captured = buffer.to_vec();
            self.seen_name = name.to_string();
            self.result
        }
    }

    // --- consts / types ---

    #[test]
    fn header_consts_match_c() {
        assert_eq!(RIFFHEADER, 0x4646_4952);
        assert_eq!(WAVEHEADER, 0x4556_4157);
        assert_eq!(FORMHEADER, 0x2074_6d66);
        assert_eq!(DATAHEADER, 0x6174_6164);
        assert_eq!(OUTBUF_SIZE, 8192);
        assert_eq!(MAX_CHUNK_LEN, 104_857_600);
        assert_eq!(WF_UNKNOWN, 0);
        assert_eq!(WF_PCMDATA, 1);
        assert_eq!(WF_MPGDATA, 2);
        assert_eq!(bool::from(TRUE), true);
        assert_eq!(qboolean::from(false), FALSE);
    }

    #[test]
    fn wavehdr_chunkhdr_layout() {
        assert_eq!(std::mem::size_of::<wavehdr_t>(), 36);
        assert_eq!(std::mem::offset_of!(wavehdr_t, wFormatTag), 20);
        assert_eq!(std::mem::offset_of!(wavehdr_t, nBitsPerSample), 34);
        assert_eq!(std::mem::size_of::<chunkhdr_t>(), 8);
        let w = wavehdr_t::default();
        assert_eq!(w.riff_id, 0);
    }

    // --- Sound_LoadWAV: PCM ---

    #[test]
    fn load_16bit_mono_byte_exact() {
        let data: Vec<u8> = vec![0x01, 0x00, 0xFE, 0xFF, 0x34, 0x12, 0x00, 0x80];
        let wav = simple_wav(1, 1, 22050, 16, &data);
        let mut sound = sndlib_t::default();
        let mut mpg = ();
        let mut log = Vec::new();
        assert_eq!(sound_load_wav_logged(&mut sound, "a.wav", &wav, &mut mpg, &mut log), TRUE);
        assert!(log.is_empty());
        assert_eq!(sound.type_, WF_PCMDATA);
        assert_eq!(sound.rate, 22050);
        assert_eq!(sound.width, 2);
        assert_eq!(sound.channels, 1);
        assert_eq!(sound.loopstart, -1); // нет cue
        assert_eq!(sound.samples, 4);
        assert_eq!(sound.size, 8);
        assert_eq!(sound.wav, data); // 16-бит: без конверсии, байт-в-байт
    }

    #[test]
    fn load_8bit_converts_to_signed() {
        let data: Vec<u8> = vec![0, 128, 255, 64];
        let wav = simple_wav(1, 1, 11025, 8, &data);
        let mut sound = sndlib_t::default();
        let mut mpg = ();
        assert_eq!(sound_load_wav(&mut sound, "b.wav", &wav, &mut mpg), TRUE);
        assert_eq!(sound.width, 1);
        assert_eq!(sound.samples, 4);
        // C: (byte)((byte)v - 128): 0->128, 128->0, 255->127, 64->192
        assert_eq!(sound.wav, vec![128u8, 0, 127, 192]);
    }

    #[test]
    fn load_16bit_stereo_samples_divided_by_channels() {
        let data: Vec<u8> = vec![1, 0, 2, 0, 3, 0, 4, 0]; // 2 кадра stereo 16bit
        let wav = simple_wav(1, 2, 44100, 16, &data);
        let mut sound = sndlib_t::default();
        let mut mpg = ();
        assert_eq!(sound_load_wav(&mut sound, "c.wav", &wav, &mut mpg), TRUE);
        assert_eq!(sound.channels, 2);
        assert_eq!(sound.samples, 2); // 8/2=4 total /2 channels
        assert_eq!(sound.size, 8);
        assert_eq!(sound.wav, data);
    }

    #[test]
    fn load_skips_odd_sized_chunk_with_padding() {
        // JUNK нечётной длины 3 между fmt и data: FindChunk обязан
        // перескочить padded размер ((len+1)&~1).
        let wav = make_wav(&[
            chunk(b"fmt ", &fmt_payload(1, 1, 8000, 16)),
            chunk(b"JUNK", &[9, 9, 9]),
            chunk(b"data", &[0x2A, 0x00]),
        ]);
        let mut sound = sndlib_t::default();
        let mut mpg = ();
        assert_eq!(sound_load_wav(&mut sound, "d.wav", &wav, &mut mpg), TRUE);
        assert_eq!(sound.samples, 1);
        assert_eq!(sound.wav, vec![0x2A, 0x00]);
    }

    #[test]
    fn load_rejects_bad_inputs_with_c_messages() {
        let mut mpg = ();

        // пустой буфер
        let mut sound = sndlib_t::default();
        let mut log = Vec::new();
        assert_eq!(sound_load_wav_logged(&mut sound, "e.wav", &[], &mut mpg, &mut log), FALSE);
        assert!(log.is_empty()); // C: return false без MsgDev

        // нет RIFF/WAVE
        let mut bad = simple_wav(1, 1, 8000, 16, &[1, 2]);
        bad[8] = b'X';
        let mut log = Vec::new();
        assert_eq!(sound_load_wav_logged(&mut sound, "e.wav", &bad, &mut mpg, &mut log), FALSE);
        assert_eq!(log, vec!["Sound_LoadWAV: e.wav missing 'RIFF/WAVE' chunks\n".to_string()]);

        // fmt != 1 и != 85
        let wav = simple_wav(3, 1, 8000, 16, &[1, 2]);
        let mut log = Vec::new();
        assert_eq!(sound_load_wav_logged(&mut sound, "e.wav", &wav, &mut mpg, &mut log), FALSE);
        assert_eq!(log, vec!["Sound_LoadWAV: e.wav not a microsoft PCM format\n".to_string()]);

        // channels != 1,2
        let wav = simple_wav(1, 3, 8000, 16, &[1, 2, 3, 4, 5, 6]);
        let mut log = Vec::new();
        assert_eq!(sound_load_wav_logged(&mut sound, "e.wav", &wav, &mut mpg, &mut log), FALSE);
        assert_eq!(log, vec!["Sound_LoadWAV: only mono and stereo WAV files supported (e.wav)\n".to_string()]);

        // bits != 8/16 (24 бита ⇒ width 3)
        let wav = simple_wav(1, 1, 8000, 24, &[1, 2, 3]);
        let mut log = Vec::new();
        assert_eq!(sound_load_wav_logged(&mut sound, "e.wav", &wav, &mut mpg, &mut log), FALSE);
        assert_eq!(log, vec!["Sound_LoadWAV: only 8 and 16 bit WAV files supported (e.wav)\n".to_string()]);
    }

    #[test]
    fn load_missing_data_and_zero_samples() {
        let mut mpg = ();

        // нет data-чанка
        let wav = make_wav(&[chunk(b"fmt ", &fmt_payload(1, 1, 8000, 16))]);
        let mut sound = sndlib_t::default();
        let mut log = Vec::new();
        assert_eq!(sound_load_wav_logged(&mut sound, "f.wav", &wav, &mut mpg, &mut log), FALSE);
        assert_eq!(log, vec!["Sound_LoadWAV: f.wav missing 'data' chunk\n".to_string()]);

        // data пуст ⇒ samples == 0
        let wav = simple_wav(1, 1, 8000, 16, &[]);
        let mut log = Vec::new();
        assert_eq!(sound_load_wav_logged(&mut sound, "f.wav", &wav, &mut mpg, &mut log), FALSE);
        assert_eq!(log, vec!["Sound_LoadWAV: file with 0 samples (f.wav)\n".to_string()]);
    }

    #[test]
    fn load_rejects_chunk_len_over_100mb() {
        // fmt-чанк с длиной > 100MB: FindNextChunk отсекает (missing fmt).
        let mut body = Vec::new();
        body.extend_from_slice(b"fmt ");
        body.extend_from_slice(&(MAX_CHUNK_LEN + 1).to_le_bytes());
        body.extend_from_slice(&fmt_payload(1, 1, 8000, 16));
        body.extend_from_slice(&chunk(b"data", &[1, 2]));
        let wav = make_wav(&[body]);
        let mut sound = sndlib_t::default();
        let mut mpg = ();
        let mut log = Vec::new();
        assert_eq!(sound_load_wav_logged(&mut sound, "g.wav", &wav, &mut mpg, &mut log), FALSE);
        assert_eq!(log, vec!["Sound_LoadWAV: g.wav missing 'fmt ' chunk\n".to_string()]);
    }

    #[test]
    fn load_truncated_payload_rejected_not_crash() {
        // data-чанк объявляет 100 байт, в файле 4 — C memcpy-OOB (UB),
        // здесь чистый false.
        let mut v = Vec::new();
        v.extend_from_slice(b"RIFF");
        v.extend_from_slice(&0i32.to_le_bytes());
        v.extend_from_slice(b"WAVE");
        v.extend_from_slice(&chunk(b"fmt ", &fmt_payload(1, 1, 8000, 16)));
        v.extend_from_slice(b"data");
        v.extend_from_slice(&100i32.to_le_bytes());
        v.extend_from_slice(&[1, 2, 3, 4]);
        let mut sound = sndlib_t::default();
        let mut mpg = ();
        assert_eq!(sound_load_wav(&mut sound, "h.wav", &v, &mut mpg), FALSE);
    }

    #[test]
    fn load_cue_list_loop_marker() {
        // cue: payload 36 байт, loopstart в payload[24..28] (ptr+32 от id чанка).
        let mut cue_payload = vec![0u8; 36];
        cue_payload[24..28].copy_from_slice(&1i32.to_le_bytes()); // loopstart = 1
        // LIST: «mark» на chunk_start+28 ⇒ payload[20..24];
        // loop-len значение на chunk_start+24 ⇒ payload[16..20].
        let mut list_payload = vec![0u8; 24];
        list_payload[16..20].copy_from_slice(&2i32.to_le_bytes()); // samples = 1 + 2 = 3 (total)
        list_payload[20..24].copy_from_slice(b"mark");

        let wav = make_wav(&[
            chunk(b"fmt ", &fmt_payload(1, 1, 8000, 16)),
            chunk(b"cue ", &cue_payload),
            chunk(b"LIST", &list_payload),
            chunk(b"data", &[10, 0, 20, 0, 30, 0, 40, 0]), // 4 сэмпла 16бит mono
        ]);
        let mut sound = sndlib_t::default();
        let mut mpg = ();
        assert_eq!(sound_load_wav(&mut sound, "loop.wav", &wav, &mut mpg), TRUE);
        assert_eq!(sound.loopstart, 1);
        assert_eq!(sound.samples, 3); // loop-samples из cue (не 4!), /1 channels
        assert_eq!(sound.size, 6); // C копирует ровно sound.size байт
        assert_eq!(sound.wav, vec![10u8, 0, 20, 0, 30, 0]);

        // bad loop length: data всего 2 сэмпла < loop 3
        let wav2 = make_wav(&[
            chunk(b"fmt ", &fmt_payload(1, 1, 8000, 16)),
            chunk(b"cue ", &cue_payload),
            chunk(b"LIST", &list_payload),
            chunk(b"data", &[10, 0, 20, 0]),
        ]);
        let mut sound2 = sndlib_t::default();
        let mut log = Vec::new();
        assert_eq!(
            sound_load_wav_logged(&mut sound2, "loop.wav", &wav2, &mut mpg, &mut log),
            FALSE
        );
        assert_eq!(log, vec!["Sound_LoadWAV: loop.wav has a bad loop length\n".to_string()]);
    }

    // --- Sound_LoadWAV: MPEG в WAV-контейнере (fmt 85) ---

    #[test]
    fn load_mpeg85_small_payload_padded_to_16384() {
        let wav = simple_wav(85, 1, 44100, 0, b"ABC\x04"); // bits=0: mpeg форсит width=2
        let mut sound = sndlib_t::default();
        let mut mpg = RecordingMpg {
            captured: Vec::new(),
            result: TRUE,
            seen_name: String::new(),
        };
        assert_eq!(sound_load_wav(&mut sound, "m.mp3.wav", &wav, &mut mpg), TRUE);
        assert_eq!(mpg.seen_name, "m.mp3.wav");
        assert_eq!(mpg.captured.len(), 16384);
        assert_eq!(&mpg.captured[..4], b"ABC\x04");
        assert!(mpg.captured[4..].iter().all(|&b| b == 0)); // C: неинициализировано
        assert_eq!(sound.tempbuffer.len(), 16384);
        assert_eq!(sound.width, 2);
        assert_eq!(sound.type_, WF_PCMDATA); // выставлен до делегирования, как в C
    }

    #[test]
    fn load_mpeg85_large_payload_passed_through() {
        let payload = vec![0xABu8; 20000];
        let wav = simple_wav(85, 2, 44100, 16, &payload);
        let mut sound = sndlib_t::default();
        let mut mpg = RecordingMpg {
            captured: Vec::new(),
            result: FALSE,
            seen_name: String::new(),
        };
        // результат делегирования возвращается как есть
        assert_eq!(sound_load_wav(&mut sound, "m.wav", &wav, &mut mpg), FALSE);
        assert_eq!(mpg.captured, payload); // >=16384: без tempbuffer, срез файла
        assert!(sound.tempbuffer.is_empty());
    }

    // --- stream-путь ---

    #[test]
    fn stream_find_next_chunk_walks_and_pads() {
        let wav = simple_wav(1, 1, 8000, 16, &[1, 0]);
        let mut f = MemoryFile::new(wav);
        let mut last: i32 = 0;
        assert_eq!(stream_find_next_chunk(&mut f, b"RIFF", &mut last), TRUE);
        assert_eq!(last, 46); // 0 + 8 + pad(riff_len=38) — конец RIFF-чанка (весь файл)
        // как в stream_open_wav: поиск fmt — с 12 (tell+4 после чтения длины RIFF), не с last
        last = 12;
        assert_eq!(stream_find_next_chunk(&mut f, b"fmt ", &mut last), TRUE);
        // позиция после нахождения: после id чанка (12 + 4)
        assert_eq!(f.tell(), 16);
        let mut last2: i32 = 12;
        assert_eq!(stream_find_next_chunk(&mut f, b"data", &mut last2), TRUE);
        assert_eq!(stream_find_next_chunk(&mut f, b"zzzz", &mut last2), FALSE);
    }

    fn open_stream(wav: Vec<u8>) -> (sndlib_t, MemoryFs, Option<stream_t<MemoryFile>>) {
        let mut fs = MemoryFs::new();
        fs.insert("s.wav", wav);
        let mut sound = sndlib_t::default();
        let st = stream_open_wav(&mut sound, &mut fs, "s.wav");
        (sound, fs, st)
    }

    #[test]
    fn stream_open_read_setpos_getpos_byte_exact() {
        let data: Vec<u8> = vec![0x11, 0x22, 0x33, 0x44, 0x55, 0x66];
        let wav = simple_wav(1, 1, 8000, 16, &data);
        let header_len = wav.len() - data.len();
        let (sound, _fs, st) = open_stream(wav);
        assert_eq!(sound.channels, 1);
        assert_eq!(sound.rate, 8000);
        assert_eq!(sound.width, 2);
        assert_eq!(sound.loopstart, 0);
        assert_eq!(sound.samples, 3);
        let mut st = st.expect("valid stream");
        assert_eq!(st.type_, WF_PCMDATA);
        assert_eq!(st.channels, 1);
        assert_eq!(st.width, 2);
        assert_eq!(st.rate, 8000);
        assert_eq!(st.size, 6);
        assert_eq!(st.buffsize as usize, header_len); // header length
        assert_eq!(stream_get_pos_wav(&st), 0);

        let mut buf = [0u8; 4];
        assert_eq!(stream_read_wav(&mut st, 4, &mut buf), 4);
        assert_eq!(&buf, &data[..4]);
        assert_eq!(stream_get_pos_wav(&st), 4);

        // кламп остатком: запрошено 100, осталось 2
        let mut buf2 = [0u8; 100];
        assert_eq!(stream_read_wav(&mut st, 100, &mut buf2), 2);
        assert_eq!(&buf2[..2], &data[4..]);
        assert_eq!(stream_get_pos_wav(&st), 6);

        // дальше читать нечего
        assert_eq!(stream_read_wav(&mut st, 10, &mut buf2), 0);

        // SetPos: seek в buffsize+newpos
        assert_eq!(stream_set_pos_wav(&mut st, 2), TRUE);
        assert_eq!(stream_get_pos_wav(&st), 2);
        let mut buf3 = [0u8; 2];
        assert_eq!(stream_read_wav(&mut st, 2, &mut buf3), 2);
        assert_eq!(&buf3, &data[2..4]);

        // отрицательный newpos, уводящий seek за начало файла ⇒ FALSE, pos не тронут
        let before = stream_get_pos_wav(&st);
        assert_eq!(stream_set_pos_wav(&mut st, -1000), FALSE);
        assert_eq!(stream_get_pos_wav(&st), before);

        stream_free_wav(&mut st);
        assert!(st.file.is_none());
        // после Free: Read/GetPos/SetPos по контракту C не зовутся;
        // здесь Read ⇒ 0, SetPos ⇒ FALSE (безопасно)
        assert_eq!(stream_read_wav(&mut st, 2, &mut buf3), 0);
        assert_eq!(stream_set_pos_wav(&mut st, 0), FALSE);
    }

    #[test]
    fn stream_open_failures() {
        // пустое имя
        let mut fs = MemoryFs::new();
        let mut sound = sndlib_t::default();
        assert!(stream_open_wav(&mut sound, &mut fs, "").is_none());
        // файла нет
        assert!(stream_open_wav(&mut sound, &mut fs, "no.wav").is_none());

        // нет RIFF
        let (mut sound, mut fs2, st) = open_stream(b"NOPE1234xxxx".to_vec());
        assert!(st.is_none());

        // logged-вариант: точная строка missing RIFF
        let mut log = Vec::new();
        let mut fs3 = MemoryFs::new();
        fs3.insert("x.wav", b"NOPE1234".to_vec());
        assert!(stream_open_wav_logged(&mut sound, &mut fs3, "x.wav", &mut log).is_none());
        assert_eq!(log, vec!["Stream_OpenWAV: x.wav missing RIFF chunk\n".to_string()]);

        // fmt != 1 в stream-пути ⇒ None (mp3 stream здесь не поддерживается)
        let wav = simple_wav(85, 1, 8000, 16, &[1, 2]);
        let (_s, _f, st) = open_stream(wav);
        assert!(st.is_none());
    }

    #[test]
    fn stream_open_wave_quirk_inverted_check_preserved() {
        // C-QUIRK: после RIFF читается поле длины; если его байты в
        // точности "WAVE" (0x45564157), Stream_OpenWAV ошибочно
        // возвращает NULL с «missing WAVE» на валидном по виду файле.
        let mut v = Vec::new();
        v.extend_from_slice(b"RIFF");
        v.extend_from_slice(b"WAVE"); // длина RIFF-чанка как байты
        v.extend_from_slice(&chunk(b"fmt ", &fmt_payload(1, 1, 8000, 16)));
        v.extend_from_slice(&chunk(b"data", &[1, 2]));
        let mut sound = sndlib_t::default();
        let mut fs = MemoryFs::new();
        fs.insert("q.wav", v);
        let mut log = Vec::new();
        assert!(stream_open_wav_logged(&mut sound, &mut fs, "q.wav", &mut log).is_none());
        assert_eq!(log, vec!["Stream_OpenWAV: q.wav missing WAVE chunk\n".to_string()]);
    }

    #[test]
    fn memory_file_seek_semantics() {
        let mut f = MemoryFile::new(vec![1, 2, 3, 4]);
        assert_eq!(f.seek(2, SEEK_SET), 0);
        assert_eq!(f.tell(), 2);
        assert_eq!(f.seek(-5, SEEK_CUR), -1); // за начало
        assert_eq!(f.tell(), 2);
        assert_eq!(f.seek(0, SEEK_END), 0);
        assert!(f.eof());
        assert_eq!(f.seek(100, SEEK_SET), 0); // за конец — как fseek, ок
        let mut b = [0u8; 4];
        assert_eq!(f.read(&mut b), 0);
        assert_eq!(f.seek(0x7fff_ffff_ffff_ffff, SEEK_SET), 0);
    }
}
