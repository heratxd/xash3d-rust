//! Порт `engine/common/soundlib/snd_main.c` (286 строк) — диспетчер
//! загрузки/стриминга звука soundlib.
//!
//! PASS 1: вся логика файла — РЕАЛЬНАЯ: `Sound_Reset`, `SoundPack`,
//! `FS_LoadSound` (выбор формата по расширению, `anyformat`-fallback,
//! файл-цикл → внутренний буфер-цикл, хак с `#`), `FS_FreeSound`,
//! `FS_OpenStream`, `FS_StreamInfo`, `FS_ReadStream`, `FS_GetStreamPos`,
//! `FS_SetStreamPos`, `FS_FreeStream`, плюс перенесённые 1:1 хелперы
//! `FS_FileExtension`/`FS_StripExtension` (`filesystem.c`) и
//! `Q_sprintf`-подстановка `%s` в formatstring.
//!
//! Вынесено в локальные трейты/типы (помечены `DEDUP`, дедуп при интеграции):
//! - [`SoundBackend`] — `FS_LoadFile` (только чтение файла целиком) и
//!   `MsgDev` (логи D_NOTE/D_WARN). Настоящий декодер звуковых форматов
//!   (WAV/MPG) в этот файл не входит: это колбэки `loadfunc`/`openfunc`
//!   таблиц форматов ([`LoadFunc`]/[`StreamOpenFunc`]) — их поставляют
//!   snd_wav/snd_mpg при интеграции, сетап таблиц — `Sound_Init` (snd_utils.c).
//! - Глобалка C `sndlib_t sound` → явный [`SndLib`] (реестр форматов +
//!   текущее состояние декодера в одном типе, как в C).
//! - Сырые указатели C → владение Rust: `wavdata_t.buffer` — `Option<Vec<u8>>`,
//!   `FS_FreeSound(Option<WavData>)` дропает буфер; NULL-проверки C
//!   (`stream == NULL` и т.п.) — `Option<&Stream>`/`Option<&mut Stream>`.
//!
//! Отклонения от C (задокументированы у мест): `SoundPack` забирает буфер
//! (`mem::take`) вместо шаринга указателя; `FS_StreamInfo` возвращает свежий
//! [`WavData`] вместо общей `static`-структуры; запись с `formatstring`,
//! но без `loadfunc`/`openfunc` пропускается вместо разыменования NULL.

use std::fmt;

/// `OUTBUF_SIZE` (soundlib.h, dedup): размер `stream_t.temp[]` (mpeg decoder stuff).
pub const OUTBUF_SIZE: usize = 8192;

/// `sndformat_t` (common.h, dedup): `WF_UNKNOWN`.
pub const WF_UNKNOWN: i32 = 0;
/// `WF_PCMDATA`.
pub const WF_PCMDATA: i32 = 1;
/// `WF_MPGDATA`.
pub const WF_MPGDATA: i32 = 2;

/// `SOUND_LOOPED = BIT(0)` (common.h, dedup): звук содержит cue-маркеры.
pub const SOUND_LOOPED: u32 = 1 << 0;
/// `SOUND_STREAM = BIT(1)`: это streaminfo, а не реальный звук.
pub const SOUND_STREAM: u32 = 1 << 1;
/// `SOUND_RESAMPLE = BIT(12)`: манипуляционный флаг `Sound_Process` (snd_utils.c).
pub const SOUND_RESAMPLE: u32 = 1 << 12;
/// `SOUND_CONVERT16BIT = BIT(13)`: манипуляционный флаг `Sound_Process`.
pub const SOUND_CONVERT16BIT: u32 = 1 << 13;

/// Уровни `MsgDev` (common.h, dedup): в файле используются только эти два.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MsgLevel {
    /// `D_NOTE`.
    Note,
    /// `D_WARN`.
    Warn,
}

/// DEDUP: бэкенд, нужный файлу, — чтение файла целиком (`FS_LoadFile(..., false)`)
/// и `MsgDev`. `None` из `load_file` = файла нет/пуст (в C — `NULL` или `filesize == 0`).
pub trait SoundBackend {
    fn load_file(&self, path: &str) -> Option<Vec<u8>>;
    fn msg_dev(&self, level: MsgLevel, message: &str);
}

/// `wavdata_t` (common.h, dedup) — результат загрузки/инфо потока.
/// Поле `type` переименовано в `typ`, `loopStart` → `loop_start`.
/// `buffer: None` = C `NULL` (для streaminfo всегда NULL).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WavData {
    /// `word rate` — сэмплов в секунду (11025 = 11 khz).
    pub rate: u16,
    /// `byte width` — биты/8 (8 bit = 1, 16 bit = 2).
    pub width: u8,
    /// `byte channels` — 1 mono, 2 stereo.
    pub channels: u8,
    /// `int loopStart` — точка, с которой звук лупится.
    pub loop_start: i32,
    /// `int samples` — всего сэмплов в wav.
    pub samples: i32,
    /// `uint type` — тип сжатия (`WF_*`).
    pub typ: u32,
    /// `uint flags` — misc (`SOUND_*`).
    pub flags: u32,
    /// `byte *buffer` — распакованный wav-буфер (владеет).
    pub buffer: Option<Vec<u8>>,
    /// `size_t size` — размер буфера (bounds checking).
    pub size: usize,
}

/// Колбэк загрузки формата: C `qboolean (*)(const char *name, const byte *buffer, size_t filesize)`.
/// В C декодер пишет результат прямо в глобалку `sound`; здесь — в [`SndLib`].
pub type LoadFunc = fn(&mut SndLib, &str, &[u8]) -> bool;

// ======================= SOUND BACKEND: WAV-декодер =======================
// Реальный порт `Sound_LoadWAV` (snd_wav.c) для PCM WAV: RIFF/WAVE проверка,
// fmt-чанк (fmt==1), только mono/stereo, 8/16-bit, cue-чанк -> loopstart,
// data-чанк -> сэмплы. MP3-в-WAV (fmt==85) НЕ поддерживается (вернёт None/false).
// Выход: исходный PCM в `SndLib.wav` (как `sound.wav` в C: 8-bit переводится
// в signed) плюс готовый f32-вектор в `SndLib.decoded` (interleaved,
// нормализация: 8-bit unsigned -> (b-128)/128, 16-bit LE -> v/32768) —
// это то, что ест микшер в W3-B030.
//
// Расхождения с C (безопасность, не семантика валидных файлов):
// - все чтения с bounds-check: битый/обрезанный файл -> None/false, а не
//   чтение за конец буфера (в C GetLittle* разыменовывал без проверки).

/// `SOUND_DMA_SPEED` (sound.h, dedup): частота DMA-выхода, 44100.
pub const SOUND_DMA_SPEED: u16 = 44100;

/// Распакованный WAV в f32 (interleaved по каналам, диапазон [-1, 1)) —
/// результат [`decode_wav_to_f32`], вход микшера в W3-B030.
#[derive(Clone, Debug, PartialEq)]
pub struct DecodedWav {
    pub rate: u16,
    pub channels: u8,
    pub bits: u8,
    /// Сэмпл кадра (per-channel), с которого начинается луп; -1 = нет лупа.
    pub loop_start: i32,
    /// Всего сэмплов на канал (`data`-чанк / width / channels, как в C).
    pub samples: i32,
    /// Interleaved f32, длина = samples * channels.
    pub samples_f32: Vec<f32>,
}

fn le_u16(b: &[u8], off: usize) -> Option<u16> {
    Some(u16::from_le_bytes([*b.get(off)?, *b.get(off + 1)?]))
}
fn le_i32(b: &[u8], off: usize) -> Option<i32> {
    Some(i32::from_le_bytes([
        *b.get(off)?,
        *b.get(off + 1)?,
        *b.get(off + 2)?,
        *b.get(off + 3)?,
    ]))
}

/// Ищет чанк `name` от `from` (C `FindChunk`/`FindNextChunk`): возвращает
/// офсет после 8-байтного заголовка чанка и его длину. Чанки выровнены на
/// чётную границу (`(len+1)&~1`), как в C. `None` — чанк не найден/битый.
fn find_chunk(data: &[u8], from: usize, name: &[u8; 4]) -> Option<(usize, i32)> {
    let mut pos = from;
    loop {
        if pos + 8 > data.len() {
            return None;
        }
        let len = le_i32(data, pos + 4)?;
        if len < 0 || len > 100 * 1024 * 1024 {
            return None;
        }
        let body = pos + 8;
        if &data[pos..pos + 4] == name {
            return Some((body, len));
        }
        pos = body.checked_add((len as usize + 1) & !1)?;
    }
}

/// Декодировать PCM WAV из памяти в f32. Ограничения как в `Sound_LoadWAV`:
/// RIFF/WAVE, fmt audioFormat == 1 (PCM), channels ∈ {1, 2}, bits ∈ {8, 16},
/// data непуста; cue-чанк при наличии даёт loopstart (и длину лупа через
/// LIST/mark как в C).
pub fn decode_wav_to_f32(data: &[u8]) -> Option<DecodedWav> {
    if data.len() < 12 {
        return None;
    }
    // RIFF chunk + "WAVE" (C: FindChunk("RIFF"), затем ptr+8 == "WAVE")
    let (riff_body, _) = find_chunk(data, 0, b"RIFF")?;
    if data.get(riff_body..riff_body + 4)? != b"WAVE" {
        return None;
    }
    // fmt чанк (C: iff_data = iff_dataPtr + 12; FindChunk("fmt "))
    let (fmt_body, _) = find_chunk(data, riff_body + 4, b"fmt ")?;
    let audio_format = le_u16(data, fmt_body)?;
    if audio_format != 1 {
        return None; // не PCM (в т.ч. mpeg-в-wav fmt==85 — не поддерживается)
    }
    let channels = le_u16(data, fmt_body + 2)?;
    if channels != 1 && channels != 2 {
        return None;
    }
    let rate = le_i32(data, fmt_body + 4)?;
    if !(8000..=192_000).contains(&rate) {
        return None;
    }
    let bits = le_u16(data, fmt_body + 14)?;
    if bits != 8 && bits != 16 {
        return None;
    }
    let width = (bits / 8) as usize;
    // cue чанк (C): loopstart из +32, длина лупа — LIST/mark (+28 == "mark",
    // затем +24 -> длина). Битый LIST просто игнорируется, как и в C
    // (там проверяется только сигнатура mark).
    let mut loop_start: i32 = -1;
    let mut cue_samples: i32 = 0;
    let fmt_start = fmt_body - 8; // начало fmt-чанка: поиск cue/data — от него (как FindChunk в C)
    if let Some((cue_body, cue_len)) = find_chunk(data, fmt_start, b"cue ") {
        if let Some(ls) = le_i32(data, cue_body + 32) {
            loop_start = ls;
            // FindNextChunk("LIST") в C стартует с конца cue-чанка.
            let after_cue = cue_body + ((cue_len.max(0) as usize + 1) & !1);
            if let Some((list_body, _)) = find_chunk(data, after_cue, b"LIST") {
                if data.get(list_body + 28..list_body + 32) == Some(b"mark") {
                    if let Some(n) = le_i32(data, list_body + 24) {
                        cue_samples = loop_start.saturating_add(n);
                    }
                }
            }
        }
    }
    // data чанк
    let (data_body, data_len) = find_chunk(data, fmt_start, b"data")?;
    if data_len <= 0 {
        return None;
    }
    let total = (data_len as usize) / width; // всего значений со всех каналов
    if total == 0 {
        return None;
    }
    let mut samples = (total / channels as usize) as i32;
    if cue_samples > 0 {
        if (total as i32) < cue_samples {
            return None; // bad loop length (C)
        }
        samples = cue_samples;
    }
    if samples <= 0 {
        return None;
    }
    let want = (samples as usize) * channels as usize;
    let avail = total.min(want).min(data.len().saturating_sub(data_body) / width);
    if avail == 0 {
        return None;
    }
    let mut out = Vec::with_capacity(want);
    if width == 1 {
        // 8-bit: unsigned PCM -> [-1,1): (b-128)/128 (C конвертит байт в
        // signed тем же вычитанием 128).
        for &byte in &data[data_body..data_body + avail] {
            out.push((byte as i32 - 128) as f32 / 128.0);
        }
    } else {
        for i in 0..avail {
            let off = data_body + i * 2;
            let s = i16::from_le_bytes([*data.get(off)?, *data.get(off + 1)?]);
            out.push(s as f32 / 32768.0);
        }
    }
    if out.is_empty() {
        return None;
    }
    let frames = (out.len() / channels as usize) as i32;
    Some(DecodedWav {
        rate: rate as u16,
        channels: channels as u8,
        bits: bits as u8,
        loop_start,
        samples: frames,
        samples_f32: out,
    })
}

/// `Sound_LoadWAV` (snd_wav.c) как [`LoadFunc`]: декодирует PCM-буфер в
/// состояние [`SndLib`] — `wav` получает сырой PCM (8-bit в signed-виде,
/// как в C), `decoded` — f32 тех же сэмплов для микшера. `false` —
/// не-PCM/битый буфер. MP3-в-WAV (fmt 85) возвращает false: декодер MPG
/// в этот батч не входит.
pub fn sound_load_wav(sound: &mut SndLib, _name: &str, buf: &[u8]) -> bool {
    let d = match decode_wav_to_f32(buf) {
        Some(d) => d,
        None => return false,
    };
    let width = (d.bits / 8).max(1) as i32;
    sound.rate = d.rate as i32;
    sound.width = width;
    sound.channels = d.channels as i32;
    sound.loopstart = d.loop_start;
    sound.samples = d.samples as u32;
    sound.typ = WF_PCMDATA;
    sound.flags = 0;
    if d.loop_start >= 0 {
        sound.flags |= SOUND_LOOPED;
    }
    sound.size = d.samples_f32.len() * width as usize;
    let mut raw = Vec::with_capacity(sound.size);
    if d.bits == 8 {
        // signed-байт в C = (unsigned - 128) как i8; из f32 обратно точно:
        // round(s*128) == b-128 (s=(b-128)/128 без ошибок на этих значениях).
        for &s in &d.samples_f32 {
            raw.push((s * 128.0).round() as i8 as u8);
        }
    } else {
        for &s in &d.samples_f32 {
            let v = ((s * 32768.0).round() as i32).clamp(-32768, 32767) as i16;
            raw.extend_from_slice(&v.to_le_bytes());
        }
    }
    sound.wav = Some(raw);
    sound.decoded = Some(d.samples_f32);
    true
}

/// Таблица загрузки игры (snd_utils.c `load_game`, только WAV-часть —
/// MPG-декодера в батче нет): `"sound/%s%s.%s"` и `"%s%s.%s"` с ext `wav`.
pub fn default_load_formats() -> Vec<LoadWavFmt> {
    vec![
        LoadWavFmt {
            formatstring: Some("sound/%s%s.%s"),
            ext: Some("wav"),
            loadfunc: Some(sound_load_wav),
        },
        LoadWavFmt {
            formatstring: Some("%s%s.%s"),
            ext: Some("wav"),
            loadfunc: Some(sound_load_wav),
        },
        LoadWavFmt { formatstring: None, ext: None, loadfunc: None },
    ]
}

/// `SndLib` с установленной WAV-таблицей форматов (аналог `Sound_Init`
/// для HOST_NORMAL без MPG).
pub fn init_sound_lib() -> SndLib {
    SndLib {
        loadformats: default_load_formats(),
        ..Default::default()
    }
}
/// Колбэк открытия потока: C `stream_t *(*)(const char *filename)` (NULL → `None`).
pub type StreamOpenFunc = fn(&str) -> Option<Stream>;
/// C `int (*)(stream_t *, int bytes, void *buffer)`: возвращает число прочитанных байт.
pub type StreamReadFunc = fn(&mut Stream, i32, &mut [u8]) -> i32;
/// C `int (*)(stream_t *, int newpos)`.
pub type StreamSetPosFunc = fn(&mut Stream, i32) -> i32;
/// C `int (*)(stream_t *)`.
pub type StreamGetPosFunc = fn(&mut Stream) -> i32;
/// C `void (*)(stream_t *)`.
pub type StreamFreeFunc = fn(&mut Stream);

/// `loadwavfmt_t` (soundlib.h, dedup): одна запись таблицы загрузки.
/// `None` у `formatstring` — NULL-терминатор C-таблицы; итерация по таблице
/// в оригинале останавливается на нём (`format && format->formatstring`),
/// здесь записи с `None` допустимы и эмулируют тот же стоп.
/// `PartialEq/Eq` вручную (без fn-указателей) — иначе warn `fn_addr_eq`.
#[derive(Clone, Copy, Debug)]
pub struct LoadWavFmt {
    pub formatstring: Option<&'static str>,
    pub ext: Option<&'static str>,
    pub loadfunc: Option<LoadFunc>,
}

/// `streamfmt_t` (soundlib.h, dedup): одна запись таблицы потоков (музыка).
/// NULL-терминатор — запись с `formatstring: None`.
/// `PartialEq/Eq` вручную по полям таблиц (кроме fn-указателей): derive на
/// `Option<fn>` даёт warn `fn_addr_eq` (адрес не обязан быть стабилен).
#[derive(Clone, Copy, Debug)]
pub struct StreamFmt {
    pub formatstring: Option<&'static str>,
    pub ext: Option<&'static str>,
    pub openfunc: Option<StreamOpenFunc>,
    pub readfunc: Option<StreamReadFunc>,
    pub setposfunc: Option<StreamSetPosFunc>,
    pub getposfunc: Option<StreamGetPosFunc>,
    pub freefunc: Option<StreamFreeFunc>,
}

impl PartialEq for LoadWavFmt {
    fn eq(&self, other: &Self) -> bool {
        self.formatstring == other.formatstring && self.ext == other.ext
            && self.loadfunc.map(|f| f as usize) == other.loadfunc.map(|f| f as usize)
    }
}
impl Eq for LoadWavFmt {}

impl PartialEq for StreamFmt {
    fn eq(&self, other: &Self) -> bool {
        self.formatstring == other.formatstring && self.ext == other.ext
            && self.openfunc.map(|f| f as usize) == other.openfunc.map(|f| f as usize)
            && self.readfunc.map(|f| f as usize) == other.readfunc.map(|f| f as usize)
            && self.setposfunc.map(|f| f as usize) == other.setposfunc.map(|f| f as usize)
            && self.getposfunc.map(|f| f as usize) == other.getposfunc.map(|f| f as usize)
            && self.freefunc.map(|f| f as usize) == other.freefunc.map(|f| f as usize)
    }
}
impl Eq for StreamFmt {}

/// `stream_t` (soundlib.h, dedup). Поля `file_t *file` + `void *ptr`
/// слиты в `state` (непрозрачное внутреннее состояние декодера).
pub struct Stream {
    /// `const streamfmt_t *format` — формат, назначенный `FS_OpenStream`.
    pub format: Option<StreamFmt>,
    /// DEDUP: `file_t *file` + `void *ptr`.
    pub state: Option<Box<dyn std::any::Any + Send>>,
    pub width: i32,    // биты/8
    pub rate: i32,     // stream rate
    pub channels: i32, // stream channels
    pub typ: i32,      // wavtype (WF_*)
    pub size: usize,   // total stream size
    pub pos: i32,      // actual track position
    pub temp: [u8; OUTBUF_SIZE],
    pub buffsize: i32, // cached buffer size
    pub timejump: bool,
}

impl Default for Stream {
    fn default() -> Self {
        Self {
            format: None,
            state: None,
            width: 0,
            rate: 0,
            channels: 0,
            typ: WF_UNKNOWN,
            size: 0,
            pos: 0,
            temp: [0; OUTBUF_SIZE],
            buffsize: 0,
            timejump: false,
        }
    }
}

impl fmt::Debug for Stream {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Stream")
            .field("format", &self.format)
            .field("width", &self.width)
            .field("rate", &self.rate)
            .field("channels", &self.channels)
            .field("typ", &self.typ)
            .field("size", &self.size)
            .field("pos", &self.pos)
            .field("buffsize", &self.buffsize)
            .field("timejump", &self.timejump)
            .finish_non_exhaustive()
    }
}

/// `sndlib_t` (soundlib.h, dedup) — глобалка `sound` из C как явный тип:
/// таблицы форматов + текущее состояние декодера.
#[derive(Clone, Debug, Default)]
pub struct SndLib {
    pub loadformats: Vec<LoadWavFmt>,
    pub streamformat: Vec<StreamFmt>,
    // --- current sound state (пишет декодер через loadfunc) ---
    pub typ: i32, // sound.type
    pub rate: i32,
    pub width: i32,
    pub channels: i32,
    pub loopstart: i32,
    pub samples: u32,
    pub flags: u32,
    pub size: usize,
    pub wav: Option<Vec<u8>>, // byte *wav
    /// SOUND BACKEND (аддитивно, dedup): декодированные f32-сэмплы текущего
    /// звука (interleaved по каналам), заполняет [`sound_load_wav`];
    /// `sound_reset` очищает вместе с остальным состоянием.
    pub decoded: Option<Vec<f32>>,
    // --- прочее (Sound_Reset в C не трогает) ---
    pub tempbuffer: Option<Vec<u8>>,
    pub cmd_flags: i32,
}

impl SndLib {
    /// `Sound_Reset` (static в C): сброс только текущего состояния звука;
    /// таблицы форматов, `tempbuffer` и `cmd_flags` не трогаются — как в C.
    pub fn sound_reset(&mut self) {
        self.width = 0;
        self.rate = 0;
        self.channels = 0;
        self.loopstart = 0;
        self.samples = 0;
        self.flags = 0;
        self.typ = WF_UNKNOWN;
        self.wav = None;
        self.decoded = None;
        self.size = 0;
    }

    /// `SoundPack` (static в C): пак текущего состояния в [`WavData`].
    /// Отклонение: буфер забирается (`mem::take`) — в C указатель шарится,
    /// но следующий `Sound_Reset`/`FS_FreeSound` всё равно им распоряжается.
    /// Касты — как сужения C (`int→word/byte`, `uint→int`, `int→uint`).
    pub fn sound_pack(&mut self) -> WavData {
        WavData {
            buffer: std::mem::take(&mut self.wav),
            width: self.width as u8,
            rate: self.rate as u16,
            typ: self.typ as u32,
            size: self.size,
            loop_start: self.loopstart,
            samples: self.samples as i32,
            channels: self.channels as u8,
            flags: self.flags,
        }
    }

    /// SOUND BACKEND glue для интегратора: текущий звук сразу как
    /// [`DecodedWav`] (f32 для микшера W3-B030), без повторного декода.
    /// `decoded == None` → `None` (не-WAV загрузка / не загружен).
    /// NB: `sound_reset` (начало каждого `fs_load_sound`) сбрасывает и
    /// `decoded` — забирать надо до следующей загрузки.
    pub fn take_decoded(&mut self) -> Option<DecodedWav> {
        let samples_f32 = self.decoded.take()?;
        Some(DecodedWav {
            rate: self.rate as u16,
            channels: self.channels as u8,
            bits: (self.width.max(0) * 8) as u8,
            loop_start: self.loopstart,
            samples: self.samples as i32,
            samples_f32,
        })
    }

    /// `true`, когда таблицы загрузки нет: пустая или первая запись без `ext`
    /// (C: `!sound.loadformats || sound.loadformats->ext == NULL`).
    pub fn loadformats_offline(&self) -> bool {
        self.loadformats.first().map_or(true, |f| f.ext.is_none())
    }

    /// `true`, когда таблицы потоков нет (аналогично `streamformat`).
    pub fn streamformat_offline(&self) -> bool {
        self.streamformat.first().map_or(true, |f| f.ext.is_none())
    }

    /// Метод-обёртка над [`fs_load_sound`].
    pub fn load_sound(
        &mut self,
        backend: &dyn SoundBackend,
        filename: &str,
        buffer: Option<&[u8]>,
    ) -> Option<WavData> {
        fs_load_sound(self, backend, filename, buffer)
    }

    /// Метод-обёртка над [`fs_open_stream`].
    pub fn open_stream(&mut self, backend: &dyn SoundBackend, filename: &str) -> Option<Stream> {
        fs_open_stream(self, backend, filename)
    }
}

// ---------------------------------------------------------------------
// Хелперы из filesystem.c / common (dedup), перенесены 1:1 по семантике.
// ---------------------------------------------------------------------

/// `FS_FileExtension` (filesystem.c, dedup): расширение после последней
/// точки, но только если точка после последнего разделителя (`/`, `\`, `:`).
/// Нет такой точки → `""`.
pub fn file_extension(input: &str) -> &str {
    let bytes = input.as_bytes();
    let last_of = |c: u8| bytes.iter().rposition(|&b| b == c);
    // separator = max(last '/', last '\\', last ':') в смысле C-указателей
    let mut separator: Option<usize> = None;
    for cand in [last_of(b'/'), last_of(b'\\'), last_of(b':')] {
        if let Some(i) = cand {
            if separator.map_or(true, |s| i > s) {
                separator = Some(i);
            }
        }
    }
    let dot = last_of(b'.');
    match dot {
        None => "",
        Some(d) if separator.map_or(false, |s| d < s) => "",
        Some(d) => &input[d + 1..],
    }
}

/// `FS_StripExtension` (filesystem.c, dedup): отрезает `.ext` в конце строки.
/// Квирки C сохранены: строка вида ".wav" (точка в индексе 0) не режется;
/// разделитель перед точкой (`dir/noext`, `dir.x/noext`) — тоже без изменений.
pub fn strip_extension(path: &str) -> String {
    let chars: Vec<char> = path.chars().collect();
    let mut length = chars.len();
    if length > 0 {
        length -= 1;
    }
    while length > 0 && chars[length] != '.' {
        length -= 1;
        if matches!(chars[length], '/' | '\\' | ':') {
            return path.to_string(); // no extension
        }
    }
    if length > 0 {
        chars[..length].iter().collect()
    } else {
        path.to_string()
    }
}

/// Минимальная `Q_sprintf`-подстановка для форматов таблиц:
/// `%s` подряд заменяются аргументами (здесь всегда `loadname, "", ext`),
/// `%%` → `%`. Лишние `%s` → `""` (в C это был бы UB-аргумент).
pub fn format_path(formatstring: &str, loadname: &str, ext: &str) -> String {
    let args = [loadname, "", ext];
    let mut next = 0usize;
    let mut out = String::with_capacity(formatstring.len() + loadname.len() + ext.len());
    let mut chars = formatstring.chars();
    while let Some(c) = chars.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('s') => {
                out.push_str(args.get(next).copied().unwrap_or(""));
                next += 1;
            }
            Some('%') => out.push('%'),
            Some(other) => {
                out.push('%');
                out.push(other);
            }
            None => out.push('%'),
        }
    }
    out
}

/// `Q_stricmp(a, b) == 0` (ASCII, dedup).
fn str_ieq(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

// ---------------------------------------------------------------------
// Публичный API файла (имена — как в C, snake_case).
// ---------------------------------------------------------------------

/// `FS_LoadSound`: загрузить и распаковать в wav любой известный формат.
///
/// Логика 1:1 с C:
/// 1. `Sound_Reset`; если расширение имени есть в таблице — расширение
///    срезается из имени и `anyformat = false` (дальше пробуется только
///    этот формат); иначе `anyformat = true` (все форматы по очереди).
/// 2. Хак: имя от `#` + непустой буфер → пропуск файловой фазы целиком.
/// 3. Файловая фаза: для каждого подходящего формата строится путь по
///    formatstring, файл читается через бэкенд; успех `loadfunc` → пак.
/// 4. Внутренняя фаза: те же проверки по переданному буферу.
/// 5. Провал: offline-таблица → D_NOTE "soundlib offline", иначе D_WARN
///    (кроме имён от `#`).
pub fn fs_load_sound(
    sound: &mut SndLib,
    backend: &dyn SoundBackend,
    filename: &str,
    buffer: Option<&[u8]>,
) -> Option<WavData> {
    let ext = file_extension(filename).to_string();
    let mut loadname = filename.to_string();
    let mut anyformat = true;

    sound.sound_reset(); // clear old sounddata

    if !ext.is_empty() {
        // сравнить расширение с таблицей поддержанных форматов
        for format in &sound.loadformats {
            if format.formatstring.is_none() {
                break;
            }
            if let Some(fext) = format.ext {
                if str_ieq(fext, &ext) {
                    loadname = strip_extension(&loadname);
                    anyformat = false;
                    break;
                }
            }
        }
    }

    // HACKHACK: skip any checks, load file from buffer
    let skip_file_phase = filename.starts_with('#') && buffer.map_or(false, |b| !b.is_empty());

    if !skip_file_phase {
        // now try all the formats in the selected list
        let formats = sound.loadformats.clone();
        for format in &formats {
            let (Some(formatstring), Some(fext)) = (format.formatstring, format.ext) else {
                break;
            };
            if anyformat || str_ieq(&ext, fext) {
                let path = format_path(formatstring, &loadname, fext);
                if let Some(f) = backend.load_file(&path) {
                    if !f.is_empty() {
                        if let Some(loadfunc) = format.loadfunc {
                            if loadfunc(sound, &path, &f) {
                                return Some(sound.sound_pack()); // loaded
                            }
                        }
                    }
                }
            }
        }
    }

    // load_internal:
    {
        let formats = sound.loadformats.clone();
        for format in &formats {
            let (Some(_formatstring), Some(fext)) = (format.formatstring, format.ext) else {
                break;
            };
            if anyformat || str_ieq(&ext, fext) {
                if let Some(buf) = buffer {
                    if !buf.is_empty() {
                        if let Some(loadfunc) = format.loadfunc {
                            if loadfunc(sound, &loadname, buf) {
                                return Some(sound.sound_pack()); // loaded
                            }
                        }
                    }
                }
            }
        }
    }

    if sound.loadformats_offline() {
        backend.msg_dev(MsgLevel::Note, "FS_LoadSound: soundlib offline\n");
    } else if !filename.starts_with('#') {
        backend.msg_dev(
            MsgLevel::Warn,
            &format!("FS_LoadSound: couldn't load \"{}\"\n", loadname),
        );
    }

    None
}

/// `FS_FreeSound`: освободить wav-буфер (в Rust — дропнуть [`WavData`]).
/// `None` (C: `pack == NULL`) → D_WARN, как в C.
pub fn fs_free_sound(backend: &dyn SoundBackend, pack: Option<WavData>) {
    match pack {
        Some(pack) => {
            let WavData { buffer, .. } = pack;
            drop(buffer); // Mem_Free(pack->buffer); Mem_Free(pack) — остальные поля Copy
        }
        None => backend.msg_dev(MsgLevel::Warn, "FS_FreeSound: trying to free NULL sound\n"),
    }
}

/// `FS_OpenStream`: открыть поток, пробуя форматы таблицы по очереди.
/// Совпадение расширения срезает его из имени (`anyformat = false`),
/// успешному openfunc-у присвоить его формат — как `stream->format = format` в C.
pub fn fs_open_stream(
    sound: &mut SndLib,
    backend: &dyn SoundBackend,
    filename: &str,
) -> Option<Stream> {
    let ext = file_extension(filename).to_string();
    let mut loadname = filename.to_string();
    let mut anyformat = true;

    sound.sound_reset(); // clear old streaminfo

    if !ext.is_empty() {
        for format in &sound.streamformat {
            if format.formatstring.is_none() {
                break;
            }
            if let Some(fext) = format.ext {
                if str_ieq(fext, &ext) {
                    loadname = strip_extension(&loadname);
                    anyformat = false;
                    break;
                }
            }
        }
    }

    // now try all the formats in the selected list
    let formats = sound.streamformat.clone();
    for format in &formats {
        let (Some(formatstring), Some(fext)) = (format.formatstring, format.ext) else {
            break;
        };
        if anyformat || str_ieq(&ext, fext) {
            let path = format_path(formatstring, &loadname, fext);
            if let Some(openfunc) = format.openfunc {
                if let Some(mut stream) = openfunc(&path) {
                    stream.format = Some(*format);
                    return Some(stream); // done
                }
            }
        }
    }

    if sound.streamformat_offline() {
        backend.msg_dev(MsgLevel::Note, "FS_OpenStream: soundlib offline\n");
    } else {
        backend.msg_dev(
            MsgLevel::Note,
            &format!("FS_OpenStream: couldn't open \"{}\"\n", loadname),
        );
    }

    None
}

/// `FS_StreamInfo`: базовая инфо потока как [`WavData`].
/// Отклонение: в C это общая `static`-структура; здесь свежий owned-значение
/// (вызывающий код не может полагаться на её стабильность между вызовами).
pub fn fs_stream_info(stream: Option<&Stream>) -> Option<WavData> {
    let stream = stream?;
    Some(WavData {
        loop_start: -1,
        rate: stream.rate as u16,
        width: stream.width as u8,
        channels: stream.channels as u8,
        flags: SOUND_STREAM,
        size: stream.size,
        buffer: None,
        samples: 0, // not actual for streams
        typ: stream.typ as u32,
    })
}

/// `FS_ReadStream`: прочитать до `bytes` байт в `buffer`; возвращает сколько
/// прочитано. Нет потока/формата/readfunc, `bytes <= 0` или пустой буфер → 0.
pub fn fs_read_stream(stream: Option<&mut Stream>, bytes: i32, buffer: &mut [u8]) -> i32 {
    let stream = match stream {
        Some(s) => s,
        None => return 0,
    };
    let format = match stream.format {
        Some(f) => f,
        None => return 0,
    };
    let readfunc = match format.readfunc {
        Some(f) => f,
        None => return 0,
    };
    if bytes <= 0 || buffer.is_empty() {
        return 0;
    }
    let n = (bytes as usize).min(buffer.len());
    readfunc(stream, bytes, &mut buffer[..n])
}

/// `FS_GetStreamPos`: позиция потока в байтах; нет потока/формата/getposfunc → -1.
pub fn fs_get_stream_pos(stream: Option<&mut Stream>) -> i32 {
    let stream = match stream {
        Some(s) => s,
        None => return -1,
    };
    match stream.format.and_then(|f| f.getposfunc) {
        Some(getposfunc) => getposfunc(stream),
        None => -1,
    }
}

/// `FS_SetStreamPos`: установить позицию потока в байтах; нет
/// потока/формата/setposfunc → -1.
pub fn fs_set_stream_pos(stream: Option<&mut Stream>, newpos: i32) -> i32 {
    let stream = match stream {
        Some(s) => s,
        None => return -1,
    };
    match stream.format.and_then(|f| f.setposfunc) {
        Some(setposfunc) => setposfunc(stream, newpos),
        None => -1,
    }
}

/// `FS_FreeStream`: закрыть поток вызовом `freefunc` его формата.
/// Нет потока/формата/freefunc → no-op. Сам объект освобождает вызывающий
/// (в Rust — дроп [`Stream`]; в C freefunc освобождал и его).
pub fn fs_free_stream(stream: Option<&mut Stream>) {
    let stream = match stream {
        Some(s) => s,
        None => return,
    };
    if let Some(freefunc) = stream.format.and_then(|f| f.freefunc) {
        freefunc(stream);
    }
}

// ---------------------------------------------------------------------
// Тесты
// ---------------------------------------------------------------------

#[cfg(test)]
#[allow(dead_code)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap;

    /// Фейковый бэкенд: файлы из HashMap, запросы и логи записываются.
    struct FakeBackend {
        files: HashMap<String, Vec<u8>>,
        requested: RefCell<Vec<String>>,
        logs: RefCell<Vec<(MsgLevel, String)>>,
    }

    impl FakeBackend {
        fn new() -> Self {
            Self {
                files: HashMap::new(),
                requested: RefCell::new(Vec::new()),
                logs: RefCell::new(Vec::new()),
            }
        }
        fn with_file(mut self, path: &str, data: &[u8]) -> Self {
            self.files.insert(path.to_string(), data.to_vec());
            self
        }
        fn log_texts(&self) -> Vec<String> {
            self.logs.borrow().iter().map(|(_, m)| m.clone()).collect()
        }
    }

    impl SoundBackend for FakeBackend {
        fn load_file(&self, path: &str) -> Option<Vec<u8>> {
            self.requested.borrow_mut().push(path.to_string());
            self.files.get(path).cloned()
        }
        fn msg_dev(&self, level: MsgLevel, message: &str) {
            self.logs.borrow_mut().push((level, message.to_string()));
        }
    }

    fn fake_load_ok(sound: &mut SndLib, _name: &str, buf: &[u8]) -> bool {
        sound.wav = Some(buf.to_vec());
        sound.width = 2;
        sound.rate = 22050;
        sound.channels = 2;
        sound.loopstart = 7;
        sound.samples = 123;
        sound.typ = WF_PCMDATA;
        sound.flags = SOUND_LOOPED;
        sound.size = buf.len();
        true
    }

    fn fake_load_fail(_sound: &mut SndLib, _name: &str, _buf: &[u8]) -> bool {
        false
    }

    fn fake_open_ok(_path: &str) -> Option<Stream> {
        let mut s = Stream::default();
        s.width = 2;
        s.rate = 44100;
        s.channels = 1;
        s.typ = WF_MPGDATA;
        s.size = 999;
        Some(s)
    }

    fn fake_open_fail(_path: &str) -> Option<Stream> {
        None
    }

    fn fake_read(stream: &mut Stream, bytes: i32, buf: &mut [u8]) -> i32 {
        let remaining = (stream.size as i32 - stream.pos).max(0) as usize;
        let n = (bytes.max(0) as usize).min(buf.len()).min(remaining);
        for b in &mut buf[..n] {
            *b = 0xAB;
        }
        stream.pos += n as i32;
        n as i32
    }

    fn fake_set_pos(stream: &mut Stream, newpos: i32) -> i32 {
        stream.pos = newpos;
        newpos
    }

    fn fake_get_pos(stream: &mut Stream) -> i32 {
        stream.pos
    }

    fn fake_free(stream: &mut Stream) {
        stream.buffsize = -1; // маркер вызова
    }

    fn load_fmt(ext: &'static str, f: LoadFunc) -> LoadWavFmt {
        LoadWavFmt {
            formatstring: Some("sound/%s%s.%s"),
            ext: Some(ext),
            loadfunc: Some(f),
        }
    }

    fn stream_fmt(ext: &'static str, open: StreamOpenFunc) -> StreamFmt {
        StreamFmt {
            formatstring: Some("%s%s.%s"),
            ext: Some(ext),
            openfunc: Some(open),
            readfunc: Some(fake_read),
            setposfunc: Some(fake_set_pos),
            getposfunc: Some(fake_get_pos),
            freefunc: Some(fake_free),
        }
    }

    fn lib_with_load(formats: Vec<LoadWavFmt>) -> SndLib {
        SndLib {
            loadformats: formats,
            ..Default::default()
        }
    }

    #[test]
    fn reset_clears_state_but_keeps_registries_and_rest() {
        let mut s = lib_with_load(vec![load_fmt("wav", fake_load_ok)]);
        s.typ = WF_MPGDATA;
        s.rate = 1;
        s.width = 2;
        s.channels = 2;
        s.loopstart = 3;
        s.samples = 4;
        s.flags = 5;
        s.size = 6;
        s.wav = Some(vec![1]);
        s.tempbuffer = Some(vec![9]);
        s.cmd_flags = 42;
        s.sound_reset();
        assert_eq!(s.typ, WF_UNKNOWN);
        assert_eq!((s.rate, s.width, s.channels, s.loopstart), (0, 0, 0, 0));
        assert_eq!((s.samples, s.flags, s.size), (0, 0, 0));
        assert_eq!(s.wav, None);
        assert_eq!(s.tempbuffer, Some(vec![9])); // C не трогает
        assert_eq!(s.cmd_flags, 42);
        assert_eq!(s.loadformats.len(), 1);
    }

    #[test]
    fn sound_pack_transfers_and_casts() {
        let mut s = SndLib::default();
        s.wav = Some(vec![1, 2, 3]);
        s.width = 2;
        s.rate = 0x1_0001; // int -> word усекается в C
        s.channels = 2;
        s.loopstart = -5;
        s.samples = 77;
        s.typ = WF_MPGDATA;
        s.flags = SOUND_LOOPED;
        s.size = 3;
        let pack = s.sound_pack();
        assert_eq!(pack.buffer, Some(vec![1, 2, 3]));
        assert_eq!(pack.rate, 1);
        assert_eq!(pack.width, 2);
        assert_eq!(pack.channels, 2);
        assert_eq!(pack.loop_start, -5);
        assert_eq!(pack.samples, 77);
        assert_eq!(pack.typ, WF_MPGDATA as u32);
        assert_eq!(pack.flags, SOUND_LOOPED);
        assert_eq!(pack.size, 3);
        assert_eq!(s.wav, None); // take
    }

    #[test]
    fn file_extension_cases() {
        assert_eq!(file_extension("sound/foo.wav"), "wav");
        assert_eq!(file_extension("foo"), "");
        assert_eq!(file_extension("dir.x/foo"), "");
        assert_eq!(file_extension("dir\\foo.mp3"), "mp3");
        assert_eq!(file_extension("C:foo.wav"), "wav");
        assert_eq!(file_extension("a:b/c"), "");
        assert_eq!(file_extension(""), "");
        assert_eq!(file_extension("foo."), "");
        assert_eq!(file_extension(".wav"), "wav");
    }

    #[test]
    fn strip_extension_cases_and_quirks() {
        assert_eq!(strip_extension("sound/foo.wav"), "sound/foo");
        assert_eq!(strip_extension("foo"), "foo");
        assert_eq!(strip_extension("a.b.c"), "a.b");
        assert_eq!(strip_extension(".wav"), ".wav"); // C-квirk: length==0
        assert_eq!(strip_extension("dir/noext"), "dir/noext");
        assert_eq!(strip_extension("dir.x/noext"), "dir.x/noext");
        assert_eq!(strip_extension(""), "");
    }

    #[test]
    fn format_path_substitutes_three_args() {
        assert_eq!(
            format_path("sound/%s%s.%s", "foo", "wav"),
            "sound/foo.wav"
        );
        assert_eq!(format_path("%s%s.%s", "x/y", "mp3"), "x/y.mp3");
        assert_eq!(format_path("100%% %s", "z", "wav"), "100% z");
    }

    #[test]
    fn load_sound_from_file_known_ext_strips_and_packs() {
        let backend = FakeBackend::new().with_file("sound/foo.wav", b"RIFFdata");
        let mut s = lib_with_load(vec![load_fmt("wav", fake_load_ok)]);
        let pack = s.load_sound(&backend, "foo.wav", None).expect("loaded");
        assert_eq!(backend.requested.borrow().as_slice(), ["sound/foo.wav"]);
        assert_eq!(pack.buffer, Some(b"RIFFdata".to_vec()));
        assert_eq!(pack.rate, 22050);
        assert_eq!(pack.typ, WF_PCMDATA as u32);
        assert!(backend.logs.borrow().is_empty());
    }

    #[test]
    fn load_sound_only_matching_format_when_ext_known() {
        // mp3-формат фейковый "успешный", wav — провальный: для .wav mp3
        // пробоваться не должен (anyformat=false после совпадения ext).
        let backend = FakeBackend::new()
            .with_file("sound/foo.mp3", b"mp3")
            .with_file("sound/foo.wav", b"wav");
        let mut formats = vec![load_fmt("mp3", fake_load_ok), load_fmt("wav", fake_load_fail)];
        formats[0].formatstring = Some("sound/%s%s.%s");
        let mut s = lib_with_load(formats);
        assert!(s.load_sound(&backend, "foo.wav", None).is_none());
        assert_eq!(backend.requested.borrow().as_slice(), ["sound/foo.wav"]);
        let logs = backend.log_texts();
        assert_eq!(logs.len(), 1);
        assert!(logs[0].contains("couldn't load \"foo\""));
    }

    #[test]
    fn load_sound_anyformat_tries_all_and_keeps_ext() {
        // Расширение .ogg в таблице нет → anyformat=true, имя не режется,
        // путь = loadname + "." + ext формата (квирк оригинала).
        let backend = FakeBackend::new().with_file("sound/foo.ogg.wav", b"data");
        let mut s = lib_with_load(vec![load_fmt("wav", fake_load_ok)]);
        let pack = s.load_sound(&backend, "foo.ogg", None).expect("loaded");
        assert_eq!(pack.buffer, Some(b"data".to_vec()));
        assert_eq!(backend.requested.borrow().as_slice(), ["sound/foo.ogg.wav"]);
    }

    #[test]
    fn load_sound_hash_hack_skips_files() {
        let backend = FakeBackend::new().with_file("sound/#x.wav", b"file");
        let mut s = lib_with_load(vec![load_fmt("wav", fake_load_ok)]);
        let pack = s
            .load_sound(&backend, "#x", Some(b"buffer"))
            .expect("loaded from buffer");
        assert_eq!(pack.buffer, Some(b"buffer".to_vec()));
        assert!(backend.requested.borrow().is_empty()); // файл не запрашивался
    }

    #[test]
    fn load_sound_buffer_fallback_after_file_miss() {
        let backend = FakeBackend::new(); // файлов нет
        let mut s = lib_with_load(vec![load_fmt("wav", fake_load_ok)]);
        let pack = s
            .load_sound(&backend, "bar.wav", Some(b"buf"))
            .expect("loaded from buffer");
        assert_eq!(pack.buffer, Some(b"buf".to_vec()));
        assert_eq!(backend.requested.borrow().as_slice(), ["sound/bar.wav"]);
    }

    #[test]
    fn load_sound_empty_file_skipped_to_buffer() {
        // C: f && filesize > 0 — пустой файл не считается.
        let backend = FakeBackend::new().with_file("sound/bar.wav", b"");
        let mut s = lib_with_load(vec![load_fmt("wav", fake_load_ok)]);
        let pack = s.load_sound(&backend, "bar.wav", Some(b"buf")).expect("buf");
        assert_eq!(pack.buffer, Some(b"buf".to_vec()));
    }

    #[test]
    fn load_sound_failure_logs_offline_and_warn() {
        // Offline: таблица пуста.
        let backend = FakeBackend::new();
        let mut s = SndLib::default();
        assert!(s.load_sound(&backend, "x.wav", None).is_none());
        assert_eq!(
            backend.logs.borrow().as_slice(),
            &[(MsgLevel::Note, "FS_LoadSound: soundlib offline\n".to_string())]
        );
        // Warn: таблица есть, #-имя warn не печатает.
        let backend2 = FakeBackend::new();
        let mut s2 = lib_with_load(vec![load_fmt("wav", fake_load_fail)]);
        assert!(s2.load_sound(&backend2, "#y", Some(b"b")).is_none());
        assert!(backend2.logs.borrow().is_empty());
    }

    #[test]
    fn free_sound_none_warns_some_drops() {
        let backend = FakeBackend::new();
        fs_free_sound(&backend, None);
        assert_eq!(
            backend.logs.borrow().as_slice(),
            &[(
                MsgLevel::Warn,
                "FS_FreeSound: trying to free NULL sound\n".to_string()
            )]
        );
        fs_free_sound(
            &backend,
            Some(WavData {
                buffer: Some(vec![1, 2]),
                ..Default::default()
            }),
        );
        assert_eq!(backend.logs.borrow().len(), 1); // без новых логов
    }

    #[test]
    fn open_stream_sets_format_and_strips_ext() {
        let backend = FakeBackend::new();
        let mut s = SndLib {
            streamformat: vec![stream_fmt("mp3", fake_open_fail), stream_fmt("wav", fake_open_ok)],
            ..Default::default()
        };
        let mut stream = s.open_stream(&backend, "music.wav").expect("opened");
        assert_eq!(stream.format.expect("format set").ext, Some("wav"));
        assert_eq!(stream.rate, 44100);
        // после совпадения mp3 не пробовался: open mp3 фейковый всегда None,
        // но anyformat=false запрещает даже вызов с путём .wav-mp3;
        // проверяем через успешный путь только wav-формата:
        assert_eq!(stream.typ, WF_MPGDATA);
        fs_free_stream(Some(&mut stream));
        assert_eq!(stream.buffsize, -1);
    }

    #[test]
    fn open_stream_failure_logs() {
        let backend = FakeBackend::new();
        let mut s = SndLib {
            streamformat: vec![stream_fmt("wav", fake_open_fail)],
            ..Default::default()
        };
        assert!(s.open_stream(&backend, "nope.wav").is_none());
        let logs = backend.log_texts();
        assert_eq!(logs.len(), 1);
        assert!(logs[0].contains("couldn't open \"nope\""));

        let backend2 = FakeBackend::new();
        let mut s2 = SndLib::default();
        assert!(s2.open_stream(&backend2, "x.mp3").is_none());
        assert_eq!(
            backend2.logs.borrow().as_slice(),
            &[(MsgLevel::Note, "FS_OpenStream: soundlib offline\n".to_string())]
        );
    }

    #[test]
    fn stream_info_fields_and_none() {
        assert!(fs_stream_info(None).is_none());
        let mut stream = fake_open_ok("p").unwrap();
        stream.format = Some(stream_fmt("wav", fake_open_ok));
        let info = fs_stream_info(Some(&stream)).expect("info");
        assert_eq!(info.loop_start, -1);
        assert_eq!(info.rate, 44100);
        assert_eq!(info.width, 2);
        assert_eq!(info.channels, 1);
        assert_eq!(info.flags, SOUND_STREAM);
        assert_eq!(info.size, 999);
        assert_eq!(info.buffer, None);
        assert_eq!(info.samples, 0);
        assert_eq!(info.typ, WF_MPGDATA as u32);
    }

    #[test]
    fn read_stream_guards_and_success() {
        let mut stream = fake_open_ok("p").unwrap();
        let mut buf = [0u8; 8];
        // нет формата → 0
        assert_eq!(fs_read_stream(Some(&mut stream), 4, &mut buf), 0);
        assert_eq!(fs_read_stream(None, 4, &mut buf), 0);
        stream.format = Some(stream_fmt("wav", fake_open_ok));
        assert_eq!(fs_read_stream(Some(&mut stream), 0, &mut buf), 0);
        assert_eq!(fs_read_stream(Some(&mut stream), -3, &mut buf), 0);
        assert_eq!(fs_read_stream(Some(&mut stream), 4, &mut []), 0);
        assert_eq!(fs_read_stream(Some(&mut stream), 4, &mut buf), 4);
        assert_eq!(buf[..4], [0xAB; 4]);
        assert_eq!(stream.pos, 4);
        // format без readfunc → 0
        let mut bare = StreamFmt {
            readfunc: None,
            ..stream_fmt("wav", fake_open_ok)
        };
        bare.readfunc = None;
        stream.format = Some(bare);
        assert_eq!(fs_read_stream(Some(&mut stream), 4, &mut buf), 0);
    }

    #[test]
    fn stream_pos_guards_and_success() {
        let mut stream = fake_open_ok("p").unwrap();
        assert_eq!(fs_get_stream_pos(Some(&mut stream)), -1);
        assert_eq!(fs_set_stream_pos(Some(&mut stream), 10), -1);
        assert_eq!(fs_get_stream_pos(None), -1);
        assert_eq!(fs_set_stream_pos(None, 1), -1);
        stream.format = Some(stream_fmt("wav", fake_open_ok));
        assert_eq!(fs_set_stream_pos(Some(&mut stream), 42), 42);
        assert_eq!(fs_get_stream_pos(Some(&mut stream)), 42);
        // format без getposfunc
        let mut f = stream_fmt("wav", fake_open_ok);
        f.getposfunc = None;
        f.setposfunc = None;
        stream.format = Some(f);
        assert_eq!(fs_get_stream_pos(Some(&mut stream)), -1);
        assert_eq!(fs_set_stream_pos(Some(&mut stream), 1), -1);
    }

    #[test]
    fn free_stream_guards() {
        fs_free_stream(None); // no-op, без паники
        let mut stream = fake_open_ok("p").unwrap();
        fs_free_stream(Some(&mut stream)); // нет формата → no-op
        assert_eq!(stream.buffsize, 0);
        let mut f = stream_fmt("wav", fake_open_ok);
        f.freefunc = None;
        stream.format = Some(f);
        fs_free_stream(Some(&mut stream));
        assert_eq!(stream.buffsize, 0);
    }

    // --- SOUND BACKEND: WAV-декодер ---

    fn make_wav(channels: u16, rate: u32, bits: u16, pcm: &[u8]) -> Vec<u8> {
        let width = (bits / 8) as u32;
        let mut v = Vec::new();
        let block_align = channels * (bits / 8);
        let fmt_len: u32 = 16; // длина чанка — u32 (4 байта), не u16!
        let riff_len = 4 + (8 + fmt_len) + (8 + pcm.len() as u32);
        v.extend_from_slice(b"RIFF");
        v.extend_from_slice(&riff_len.to_le_bytes());
        v.extend_from_slice(b"WAVE");
        v.extend_from_slice(b"fmt ");
        v.extend_from_slice(&fmt_len.to_le_bytes());
        v.extend_from_slice(&1u16.to_le_bytes()); // PCM
        v.extend_from_slice(&channels.to_le_bytes());
        v.extend_from_slice(&rate.to_le_bytes());
        v.extend_from_slice(&(rate * width * channels as u32).to_le_bytes());
        v.extend_from_slice(&block_align.to_le_bytes());
        v.extend_from_slice(&bits.to_le_bytes());
        v.extend_from_slice(b"data");
        v.extend_from_slice(&(pcm.len() as u32).to_le_bytes());
        v.extend_from_slice(pcm);
        v
    }

    #[test]
    fn decode_wav_16bit_stereo_synthetic() {
        // 4 кадра stereo 22050: (16384,-16384) (0,32767) (-32768,8192) (1,-1)
        let mut pcm = Vec::new();
        for s in [16384i16, -16384, 0, 32767, -32768, 8192, 1, -1] {
            pcm.extend_from_slice(&s.to_le_bytes());
        }
        let wav = make_wav(2, 22050, 16, &pcm);
        let d = decode_wav_to_f32(&wav).expect("decode");
        assert_eq!(d.rate, 22050);
        assert_eq!(d.channels, 2);
        assert_eq!(d.bits, 16);
        assert_eq!(d.samples, 4);
        assert_eq!(d.loop_start, -1);
        assert_eq!(d.samples_f32.len(), 8);
        assert!((d.samples_f32[0] - 0.5).abs() < 1e-6); // 16384/32768
        assert!((d.samples_f32[1] + 0.5).abs() < 1e-6);
        assert!((d.samples_f32[2]).abs() < 1e-6);
        assert!((d.samples_f32[3] - 32767.0 / 32768.0).abs() < 1e-6);
        assert!((d.samples_f32[4] + 1.0).abs() < 1e-6); // -32768
        assert!((d.samples_f32[5] - 0.25).abs() < 1e-6);
    }

    #[test]
    fn decode_wav_8bit_mono_and_rejects() {
        // 8-bit mono 11025: unsigned 128(0), 255(~1), 0(-1), 64(-0.5)
        let wav = make_wav(1, 11025, 8, &[128, 255, 0, 64]);
        let d = decode_wav_to_f32(&wav).expect("decode");
        assert_eq!((d.rate, d.channels, d.bits, d.samples), (11025, 1, 8, 4));
        assert!((d.samples_f32[0]).abs() < 1e-6);
        assert!((d.samples_f32[1] - 127.0 / 128.0).abs() < 1e-6);
        assert!((d.samples_f32[2] + 1.0).abs() < 1e-6);
        assert!((d.samples_f32[3] + 0.5).abs() < 1e-6);

        // Отказы: не RIFF, мусор, обрезанный, 3 канала, 24 бита, пустой data.
        assert!(decode_wav_to_f32(b"not a wav file at all........").is_none());
        let trunc = &make_wav(1, 22050, 16, &[0, 0, 0, 0])[..10];
        assert!(decode_wav_to_f32(trunc).is_none());
        assert!(decode_wav_to_f32(&make_wav(3, 22050, 16, &[0u8; 12])).is_none());
        assert!(decode_wav_to_f32(&make_wav(1, 22050, 24, &[0u8; 12])).is_none());
        assert!(decode_wav_to_f32(&make_wav(1, 22050, 16, &[])).is_none());
        assert!(decode_wav_to_f32(&[]).is_none());
    }

    #[test]
    fn sound_load_wav_fills_sndlib_and_default_table_loads() {
        let mut pcm = Vec::new();
        for s in [8192i16, -8192, 16384, -16384] {
            pcm.extend_from_slice(&s.to_le_bytes());
        }
        let wav = make_wav(2, 22050, 16, &pcm); // stereo, 4 значения x2 = 8 сэмплов, 2 кадра

        // Прямой LoadFunc.
        let mut snd = SndLib::default();
        assert!(sound_load_wav(&mut snd, "x.wav", &wav));
        assert_eq!(snd.rate, 22050);
        assert_eq!(snd.width, 2);
        assert_eq!(snd.channels, 2);
        assert_eq!(snd.samples, 2); // per-channel (C: samples /= channels)
        assert_eq!(snd.typ, WF_PCMDATA);
        assert_eq!(snd.decoded.as_ref().map(|v| v.len()), Some(4)); // interleaved
        // wav-буфер: те же int16 LE (4 значения * 2 байта).
        assert_eq!(snd.wav.as_ref().map(|v| v.len()), Some(8));
        assert!(!sound_load_wav(&mut SndLib::default(), "x", b"junkjunkjunk"));

        // Через fs_load_sound с реальной таблицей (буферная фаза): имя с '#'
        // пропускает файловую фазу, декодер получает внутренний буфер.
        let backend = FakeBackend::new();
        let mut lib = init_sound_lib();
        let pack = lib.load_sound(&backend, "#test.wav", Some(&wav)).expect("loaded");
        assert_eq!(pack.rate, 22050);
        assert_eq!(pack.channels, 2);
        assert_eq!(pack.samples, 2); // per-channel
        assert_eq!(pack.buffer.as_ref().map(|b| b.len()), Some(8));
        assert!(backend.requested.borrow().is_empty()); // '#' хак: без диска
    }

    #[test]
    fn take_decoded_round_trips_and_clears() {
        let mut pcm = Vec::new();
        for s in [16384i16, -16384] {
            pcm.extend_from_slice(&s.to_le_bytes());
        }
        let wav = make_wav(1, 22050, 16, &pcm);
        let mut snd = SndLib::default();
        assert!(snd.take_decoded().is_none()); // ничего не загружено
        assert!(sound_load_wav(&mut snd, "x.wav", &wav));
        let d = snd.take_decoded().expect("decoded");
        assert_eq!((d.rate, d.channels, d.bits, d.samples), (22050, 1, 16, 2));
        assert!((d.samples_f32[0] - 0.5).abs() < 1e-6);
        assert!(snd.decoded.is_none()); // забрано
        assert!(snd.take_decoded().is_none());
    }

    #[test]
    fn load_resets_stale_state_before_attempt() {
        let backend = FakeBackend::new(); // всё мимо
        let mut s = lib_with_load(vec![load_fmt("wav", fake_load_fail)]);
        s.wav = Some(vec![9, 9]);
        s.rate = 8000;
        assert!(s.load_sound(&backend, "z.wav", None).is_none());
        assert_eq!(s.wav, None); // Sound_Reset в начале FS_LoadSound
        assert_eq!(s.rate, 0);
        assert_eq!(s.typ, WF_UNKNOWN);
    }
}
