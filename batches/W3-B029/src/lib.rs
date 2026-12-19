//! Порт `xash3d/engine/client/s_load.c` (402 строки) — реестр звуковых
//! эффектов (`sfx_t`): поиск по хэшу, регистрация на время загрузки уровня,
//! загрузка `wavdata_t` в кэш, освобождение по `touchFrame`, список звуков.
//!
//! Глобалы C (`s_knownSfx`, `s_sfxHashList`, `s_numSfx`,
//! `s_sentenceImmediateName`, `s_registering`, `s_registration_sequence`)
//! свёрнуты в [`SoundRegistry`]; указатели `sfx_t*`/`hashNext` заменены
//! индексами (handle `sound_t` в C и есть индекс в `s_knownSfx`).
//!
//! Сам файл WAV не парсит: `S_LoadSound` делегирует в `FS_LoadSound`
//! (`snd_main.c`, другой файл/батч). По заданию батча за локальным
//! trait-байт-сорсом [`SoundHost::read_file`] реализован реальный
//! byte-exact PCM-WAV парсер [`parse_wav`] (логика `Sound_LoadWAV` из
//! `snd_wav.c`); MPG-декодер (`Sound_LoadMPG`, fmt=85 и `.mpg`) —
//! trait-шв [`SoundHost::load_mpg`]: дефолт нейтрально возвращает `None`
//! (неподдерживаемый формат → вызывающий берёт default-sound), реальный
//! декодер подключает хост движка. `Sound_Process` (ресемпл, `snd_utils.c`)
//! по умолчанию — identity (no-op), `S_StopAllSounds` (`s_main.c`) — no-op;
//! остальные внешние точки (консоль, FS, GI) — нейтральные дефолты без паник.

#![allow(dead_code)]

// --- Константы (dedup: канон — sound.h / common.h / vox.h / com_model.h) ---

/// `MAX_SFX` (s_load.c:25).
pub const MAX_SFX: usize = 8192;
/// `MAX_SFX_HASH` = `MAX_SFX/4` (s_load.c:26).
pub const MAX_SFX_HASH: usize = MAX_SFX / 4;
/// `MAX_STRING` (common.h:71) — размер `string` в `sfx_t.name`.
pub const MAX_STRING: usize = 256;
/// `NUM_AMBIENTS` (com_model.h:35).
pub const NUM_AMBIENTS: usize = 4;
/// `SENTENCE_INDEX` (vox.h:22).
pub const SENTENCE_INDEX: i32 = -99999;
/// `sound_t` (xash3d_types.h:5) — handle = индекс в реестре.
pub type SoundT = i32;
/// `SOUND_11k` (sound.h:28).
pub const SOUND_11K: i32 = 11025;
/// `SOUND_22k` (sound.h:30).
pub const SOUND_22K: i32 = 22050;
/// `SOUND_32k` (sound.h:32).
pub const SOUND_32K: i32 = 32000;
/// `SOUND_44k` (sound.h:34).
pub const SOUND_44K: i32 = 44100;
/// `SOUND_DMA_SPEED` (sound.h:33).
pub const SOUND_DMA_SPEED: i32 = SOUND_44K;
/// `SOUND_RESAMPLE` (common.h:716): ресемплить в заданную частоту.
pub const SOUND_RESAMPLE: u32 = 1 << 12;
/// `SOUND_LOOPED` (common.h:712).
pub const SOUND_LOOPED: u32 = 1 << 0;
/// `SOUND_STREAM` (common.h:713).
pub const SOUND_STREAM: u32 = 1 << 1;
/// `WF_UNKNOWN` (common.h:694).
pub const WF_UNKNOWN: u32 = 0;
/// `WF_PCMDATA` (common.h:695).
pub const WF_PCMDATA: u32 = 1;
/// `WF_MPGDATA` (common.h:696).
pub const WF_MPGDATA: u32 = 2;

/// Уровни `MsgDev` (common.h:142-149).
pub const D_INFO: i32 = 1;
pub const D_WARN: i32 = 2;
pub const D_ERROR: i32 = 3;
pub const D_AICONSOLE: i32 = 4;
pub const D_NOTE: i32 = 5;

// --- Минимальные типы (все dedup: заменить каноном при интеграции) ---

/// `wavdata_t` (common.h:720-731), dedup. `buffer: byte*` + `size`
/// свёрнуты в owned `Vec<u8>`; поле `size` сохранено для паритета
/// (C-код читает `sc->size` отдельно от длины буфера).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WavData {
    pub rate: u16,
    pub width: u8,
    pub channels: u8,
    pub loop_start: i32,
    pub samples: i32,
    /// C `type` (`sndformat_t`).
    pub typ: u32,
    pub flags: u32,
    pub buffer: Vec<u8>,
    pub size: usize,
}

/// `sfx_t` (sound.h:97-105), dedup. `hashNext` — индекс следующего в
/// хэш-цепочке вместо указателя; `cache` — owned `wavdata_t`.
#[derive(Clone, Debug, Default)]
pub struct Sfx {
    pub name: String,
    pub cache: Option<Box<WavData>>,
    pub touch_frame: i32,
    pub hash_value: u32,
    pub hash_next: Option<usize>,
}

// --- Чистые хелперы (dedup с common: формулы дословно) ---

/// `Com_HashKey` (crclib.c:600-608): `hash = (hash + i) * 37 + tolower(c)`,
/// результат `% hashSize`. `i` — индекс символа.
pub fn com_hash_key(string: &str, hash_size: u32) -> u32 {
    let mut hash_key: u32 = 0;
    if hash_size == 0 {
        return 0;
    }
    for (i, b) in string.bytes().enumerate() {
        hash_key = hash_key
            .wrapping_add(i as u32)
            .wrapping_mul(37)
            .wrapping_add(b.to_ascii_lowercase() as u32);
    }
    hash_key % hash_size
}

/// `COM_FixSlashes` (common.c:190-198): все `\` → `/`.
pub fn com_fix_slashes(pname: &str) -> String {
    pname
        .chars()
        .map(|c| if c == '\\' { '/' } else { c })
        .collect()
}

/// `Q_pretifymem(value, digits)` (crtlib.c:422-492): "1.5 Kb" с запятыми
/// по три разряда.
pub fn q_pretifymem(mut value: f32, digitsafterdecimal: i32) -> String {
    let onekb = 1024.0f32;
    let onemb = onekb * onekb;
    let suffix = if value > onemb {
        value /= onemb;
        " Mb"
    } else if value > onekb {
        value /= onekb;
        " Kb"
    } else {
        " bytes"
    };
    let digits = digitsafterdecimal.max(0) as usize;
    let val = if (value - value as i32 as f32).abs() < 0.00001 {
        format!("{}{}", value as i32, suffix)
    } else {
        format!("{:.*}{}", digits, value, suffix)
    };
    // Запятая каждые три цифры слева от точки/пробела — как в C.
    let dot = val.find('.').or_else(|| val.find(' ')).unwrap_or(val.len());
    let mut pos: i32 = dot as i32 - 3;
    let mut out = String::new();
    for ch in val.chars() {
        if pos >= 0 && pos % 3 == 0 && !out.is_empty() {
            out.push(',');
        }
        pos -= 1;
        out.push(ch);
    }
    out
}

/// `Q_memprint(val)` = `Q_pretifymem(val, 2)` (crtlib.h:298).
pub fn q_memprint(value: usize) -> String {
    q_pretifymem(value as f32, 2)
}

/// `Q_strncpy(dst, src, MAX_STRING)` для `string[256]`: максимум 255 байт.
fn strncpy_string(src: &str) -> String {
    let mut out = String::new();
    for ch in src.chars() {
        if out.len() + ch.len_utf8() > MAX_STRING - 1 {
            break;
        }
        out.push(ch);
    }
    out
}

// --- Хост-окружение (FS + движок снаружи файла) ---

/// Окружение движка вне `s_load.c` (dedup). Реальный byte-exact WAV —
/// дефолтная реализация [`load_sound`](SoundHost::load_sound) поверх
/// [`read_file`](SoundHost::read_file); MPG, `Sound_Process`,
/// `S_StopAllSounds`, консоль, FS и GI — внешние точки с нейтральными
/// дефолтами (no-op / `None` / пустая строка): хост движка переопределяет
/// нужное, голый трейт никого не паникует.
pub trait SoundHost {
    /// `dma.initialized` (dma_t в s_main.c).
    fn dma_initialized(&self) -> bool {
        false
    }
    /// `Msg(...)`. Дефолт: no-op (консоль движка переопределяет).
    fn msg(&mut self, _message: String) {}
    /// `MsgDev(level, ...)`. Дефолт: no-op.
    fn msg_dev(&mut self, _level: i32, _message: String) {}
    /// `GI->ambientsound[index]` (gameinfo_t, common.h:281).
    /// Дефолт: пустая строка (эмбиент не задан).
    fn ambient_sound(&self, _index: usize) -> String {
        String::new()
    }
    /// `S_StopAllSounds()` (s_main.c). Дефолт: no-op.
    fn stop_all_sounds(&mut self) {}
    /// Байт-сорс FS: прочитать файл целиком (`FS_LoadFile` из snd_main.c).
    /// Дефолт: `None` (файла нет → вызывающий берёт default-sound).
    fn read_file(&mut self, _filename: &str) -> Option<Vec<u8>> {
        None
    }
    /// `FS_LoadSound(filename, buffer, size)` (snd_main.c:57).
    ///
    /// Дефолт: байты из `buffer`/ФС → [`parse_wav`] (REAL, byte-exact
    /// `Sound_LoadWAV`); fmt=85 (MPG в WAV-контейнере) → [`load_mpg`].
    /// Подбор по расширению (список форматов soundlib) живёт в snd_main.c
    /// и здесь не дублируется — см. NEEDS в SUMMARY.md.
    fn load_sound(&mut self, filename: &str, buffer: Option<&[u8]>) -> Option<WavData> {
        let bytes: Vec<u8> = match buffer {
            Some(b) => b.to_vec(),
            None => match self.read_file(filename) {
                Some(b) => b,
                None => return None,
            },
        };
        match parse_wav(&bytes) {
            Ok(wav) => Some(wav),
            Err(WavError::MpegInWav { offset }) => self.load_mpg(filename, &bytes[offset..]),
            Err(e) => {
                let (level, text) = match e {
                    WavError::MissingRiffWave => (
                        D_ERROR,
                        format!("Sound_LoadWAV: {} missing 'RIFF/WAVE' chunks\n", filename),
                    ),
                    WavError::MissingFmt => (
                        D_ERROR,
                        format!("Sound_LoadWAV: {} missing 'fmt ' chunk\n", filename),
                    ),
                    WavError::NotPcmOrMpeg { .. } => (
                        D_ERROR,
                        format!("Sound_LoadWAV: {} not a microsoft PCM format\n", filename),
                    ),
                    WavError::BadChannels(_) => (
                        D_ERROR,
                        format!(
                            "Sound_LoadWAV: only mono and stereo WAV files supported ({})\n",
                            filename
                        ),
                    ),
                    WavError::BadWidth(_) => (
                        D_WARN,
                        format!(
                            "Sound_LoadWAV: only 8 and 16 bit WAV files supported ({})\n",
                            filename
                        ),
                    ),
                    WavError::MissingData => (
                        D_WARN,
                        format!("Sound_LoadWAV: {} missing 'data' chunk\n", filename),
                    ),
                    WavError::BadLoop => (
                        D_ERROR,
                        format!("Sound_LoadWAV: {} has a bad loop length\n", filename),
                    ),
                    WavError::BadSamples(n) => (
                        D_ERROR,
                        format!("Sound_LoadWAV: file with {} samples ({})\n", n, filename),
                    ),
                    WavError::Truncated => (
                        D_WARN,
                        format!("Sound_LoadWAV: {} truncated file\n", filename),
                    ),
                    WavError::MpegInWav { .. } => unreachable!(),
                };
                self.msg_dev(level, text);
                None
            }
        }
    }
    /// `Sound_LoadMPG` (snd_mp3.c) — MPG-декодер, codec-bound. Дефолт
    /// нейтральный: `None` (формат не поддерживается этим хостом; реестр
    /// подставит default-sound). Реальный декодер — переопределение хоста:
    /// соседний `W3-B063` (`w3_b063::mpg123_decode`) целиком generic над
    /// `Mpg123Backend`, готового `decode(&[u8]) -> PCM` не отдаёт, поэтому
    /// path-dep сюда не тянется (его единственный бэкенд — `TodoBackend`).
    fn load_mpg(&mut self, _name: &str, _buffer: &[u8]) -> Option<WavData> {
        None
    }
    /// `FS_FreeSound(pack)` (snd_main.c:134): владение паком — drop.
    fn free_sound(&mut self, pack: WavData) {
        drop(pack);
    }
    /// `Sound_Process(&wav, rate, width, flags)` (snd_utils.c:255):
    /// ресемпл/конверсия; в C может заменить указатель — здесь принимает
    /// и возвращает owned [`WavData`]. Дефолт: identity (no-op, пак без
    /// изменений) — ресемпл движка подключается переопределением.
    fn sound_process(
        &mut self,
        pack: WavData,
        _rate: i32,
        _width: u8,
        _flags: u32,
    ) -> WavData {
        pack
    }
}

/// Автономный хост в памяти (для тестов/standalone): ФС — карта имя→байты,
/// консоль пишется в `messages`, `sound_process` — identity с записью
/// вызовов (тестовый двойник, не ресемпл).
#[derive(Clone, Debug)]
pub struct SimpleSoundHost {
    pub dma_initialized: bool,
    pub files: std::collections::HashMap<String, Vec<u8>>,
    pub ambients: Vec<String>,
    pub messages: Vec<String>,
    pub process_calls: Vec<(i32, u8, u32)>,
    pub freed_count: usize,
    pub stopped_count: usize,
    pub mpg_calls: usize,
}

impl Default for SimpleSoundHost {
    fn default() -> Self {
        Self {
            dma_initialized: true,
            files: std::collections::HashMap::new(),
            ambients: vec![String::new(); NUM_AMBIENTS],
            messages: Vec::new(),
            process_calls: Vec::new(),
            freed_count: 0,
            stopped_count: 0,
            mpg_calls: 0,
        }
    }
}

impl SoundHost for SimpleSoundHost {
    fn dma_initialized(&self) -> bool {
        self.dma_initialized
    }
    fn msg(&mut self, message: String) {
        self.messages.push(message);
    }
    fn msg_dev(&mut self, _level: i32, message: String) {
        self.messages.push(message);
    }
    fn ambient_sound(&self, index: usize) -> String {
        self.ambients.get(index).cloned().unwrap_or_default()
    }
    fn stop_all_sounds(&mut self) {
        self.stopped_count += 1;
    }
    fn read_file(&mut self, filename: &str) -> Option<Vec<u8>> {
        if let Some(b) = self.files.get(filename) {
            return Some(b.clone());
        }
        // Упрощение тестового хоста: пробуем `name.wav` (в движке это —
        // подбор по списку форматов в FS_LoadSound, snd_main.c).
        self.files.get(&format!("{}.wav", filename)).cloned()
    }
    fn load_mpg(&mut self, _name: &str, _buffer: &[u8]) -> Option<WavData> {
        self.mpg_calls += 1;
        None
    }
    fn free_sound(&mut self, pack: WavData) {
        self.freed_count += 1;
        drop(pack);
    }
    fn sound_process(&mut self, pack: WavData, rate: i32, width: u8, flags: u32) -> WavData {
        self.process_calls.push((rate, width, flags));
        pack
    }
}

// --- WAV-парсер (byte-exact Sound_LoadWAV из snd_wav.c:143-306, PCM-путь) ---

/// Ошибки [`parse_wav`]; соответствуют веткам отказа в `Sound_LoadWAV`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WavError {
    MissingRiffWave,
    MissingFmt,
    /// `fmt` не 1 и не 85 (не PCM и не MPG-в-WAV).
    NotPcmOrMpeg { fmt: i16 },
    BadChannels(i16),
    BadWidth(i16),
    MissingData,
    BadLoop,
    BadSamples(i32),
    /// В C — чтение за границу буфера (UB); здесь — отказ на обрезанном входе.
    Truncated,
    /// MPG-поток в WAV-контейнере (fmt=85): `offset` — начало payload
    /// data-чанка, как `buffer + hdr_size` в C. Декодируется в `load_mpg`.
    MpegInWav { offset: usize },
}

/// Курсор IFF как в snd_wav.c (`iff_dataPtr`/`iff_lastChunk`/`iff_chunkLen`).
struct IffReader<'a> {
    buf: &'a [u8],
    ptr: Option<usize>,
    last_chunk: usize,
}

impl<'a> IffReader<'a> {
    fn get_little_short(&mut self) -> Option<i16> {
        let p = self.ptr?;
        let b = self.buf.get(p..p + 2)?;
        self.ptr = Some(p + 2);
        Some(i16::from_le_bytes([b[0], b[1]]))
    }
    fn get_little_long(&mut self) -> Option<i32> {
        let p = self.ptr?;
        let b = self.buf.get(p..p + 4)?;
        self.ptr = Some(p + 4);
        Some(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    /// `FindNextChunk`: шаг по чанкам от `last_chunk`, лимит 100 МБ.
    fn find_next_chunk(&mut self, name: &[u8; 4]) {
        loop {
            let mut p = self.last_chunk;
            if p >= self.buf.len() {
                self.ptr = None;
                return;
            }
            p += 4;
            self.ptr = Some(p);
            let chunk_len = match self.get_little_long() {
                Some(v) => v,
                None => {
                    self.ptr = None;
                    return;
                }
            };
            let after_len = self.ptr.unwrap();
            // Условие C (приоритет && над || сохранён):
            // len < 0 || (!strcmp(name,"LIST") && end < ptr+4) || len > 100MB
            if chunk_len < 0
                || (name == b"LIST" && self.buf.len() < after_len + 4)
                || chunk_len > 1024 * 1024 * 100
            {
                self.ptr = None;
                return;
            }
            let chunk_start = after_len - 8;
            self.last_chunk = chunk_start + 8 + ((chunk_len + 1) & !1) as usize;
            if chunk_start + 4 <= self.buf.len()
                && &self.buf[chunk_start..chunk_start + 4] == name
            {
                self.ptr = Some(chunk_start);
                return;
            }
        }
    }
    /// `FindChunk`: поиск с начала области `start`.
    fn find_chunk(&mut self, start: usize, name: &[u8; 4]) {
        self.last_chunk = start;
        self.find_next_chunk(name);
    }
}

/// `Sound_LoadWAV` (snd_wav.c:143): PCM-путь byte-exact, включая cue/LIST
/// loop, деление samples на channels, `width = bits/8` и конверсию
/// 8-бит из unsigned в signed (`byte - 128`). MPG-в-WAV (fmt=85) отдаётся
/// как [`WavError::MpegInWav`]. Отличия только на невалидных входах:
/// чтения за границу — [`WavError::Truncated`] вместо UB в C.
pub fn parse_wav(buffer: &[u8]) -> Result<WavData, WavError> {
    if buffer.is_empty() {
        return Err(WavError::Truncated);
    }
    let mut rd = IffReader {
        buf: buffer,
        ptr: None,
        last_chunk: 0,
    };

    // "RIFF" + проверка "WAVE" по смещению +8.
    rd.find_chunk(0, b"RIFF");
    let riff = match rd.ptr {
        Some(p) if p + 12 <= buffer.len() && &buffer[p + 8..p + 12] == b"WAVE" => p,
        _ => return Err(WavError::MissingRiffWave),
    };

    // "fmt ".
    rd.find_chunk(riff + 12, b"fmt ");
    let fmt_ptr = rd.ptr.ok_or(WavError::MissingFmt)?;
    rd.ptr = Some(fmt_ptr + 8);
    let fmt = rd.get_little_short().ok_or(WavError::Truncated)?;
    let mut mpeg_stream = false;
    if fmt != 1 {
        if fmt != 85 {
            return Err(WavError::NotPcmOrMpeg { fmt });
        }
        mpeg_stream = true;
    }
    let channels = rd.get_little_short().ok_or(WavError::Truncated)?;
    if channels != 1 && channels != 2 {
        return Err(WavError::BadChannels(channels));
    }
    let rate = rd.get_little_long().ok_or(WavError::Truncated)?;
    rd.ptr = Some(rd.ptr.unwrap() + 6); // nAvgBytesPerSec + nBlockAlign
    let bits = rd.get_little_short().ok_or(WavError::Truncated)?;
    let mut width = bits / 8;
    if mpeg_stream {
        width = 2; // mp3 всегда 16 бит
    }
    if width != 1 && width != 2 {
        return Err(WavError::BadWidth(bits));
    }

    // "cue " (+ "LIST"/"mark"): loopstart и samples в петле, если есть.
    let mut loopstart: i32 = -1;
    let mut cue_samples: i32 = 0;
    rd.find_chunk(riff + 12, b"cue ");
    if let Some(cue_ptr) = rd.ptr {
        rd.ptr = Some(cue_ptr + 32);
        loopstart = rd.get_little_long().ok_or(WavError::Truncated)?;
        rd.find_next_chunk(b"LIST");
        if let Some(list_ptr) = rd.ptr {
            if list_ptr + 32 <= buffer.len()
                && &buffer[list_ptr + 28..list_ptr + 32] == b"mark"
            {
                rd.ptr = Some(list_ptr + 24);
                let mark_len = rd.get_little_long().ok_or(WavError::Truncated)?;
                cue_samples = loopstart + mark_len;
            }
        }
    }

    // "data".
    rd.find_chunk(riff + 12, b"data");
    let data_ptr = rd.ptr.ok_or(WavError::MissingData)?;
    rd.ptr = Some(data_ptr + 4);
    let data_len = rd.get_little_long().ok_or(WavError::Truncated)?;
    let samples_data = data_len / width as i32;
    let mut samples = cue_samples;
    if samples != 0 {
        if samples_data < samples {
            return Err(WavError::BadLoop);
        }
    } else {
        samples = samples_data;
    }
    if samples <= 0 {
        return Err(WavError::BadSamples(samples));
    }
    samples /= channels as i32;

    let payload_off = rd.ptr.unwrap();
    if mpeg_stream {
        return Err(WavError::MpegInWav { offset: payload_off });
    }

    let size = (samples * width as i32 * channels as i32) as usize;
    let payload = buffer
        .get(payload_off..payload_off + size)
        .ok_or(WavError::Truncated)?;
    let mut data = payload.to_vec();
    // 8-бит: unsigned -> signed сдвигом на 128 (как C: (byte)*pData - 128).
    if width == 1 {
        for b in data.iter_mut() {
            *b = b.wrapping_sub(128);
        }
    }

    Ok(WavData {
        rate: rate as u16,
        width: width as u8,
        channels: channels as u8,
        loop_start: loopstart,
        samples,
        typ: WF_PCMDATA,
        flags: 0,
        buffer: data,
        size,
    })
}

// --- S_TestSoundChar / S_SkipSoundChar (s_load.c:70-98) ---

/// `S_TestSoundChar(pch, c)`: true, если `c` — один из первых двух
/// символов строки; NULL/пустая строка — false.
pub fn test_sound_char(pch: Option<&str>, c: u8) -> bool {
    let pch = match pch {
        Some(s) if !s.is_empty() => s,
        _ => return false,
    };
    pch.bytes().take(2).any(|b| b == c)
}

/// `S_SkipSoundChar(pch)`: указатель после ведущего `'!'`, если есть.
/// (В C нет проверки NULL — здесь `NULL` не представим, вход `&str`.)
pub fn skip_sound_char(pch: &str) -> &str {
    if pch.starts_with('!') {
        &pch[1..]
    } else {
        pch
    }
}
#[allow(non_snake_case)]
pub fn S_TestSoundChar(pch: Option<&str>, c: u8) -> bool {
    test_sound_char(pch, c)
}
#[allow(non_snake_case)]
pub fn S_SkipSoundChar(pch: &str) -> &str {
    skip_sound_char(pch)
}

// --- S_CreateDefaultSound (s_load.c:105-120) ---

/// Тихая заглушка на SOUND_DMA_SPEED: 1 канал, 16 бит, loopStart=-1,
/// `samples = SOUND_DMA_SPEED`, `size = samples * width * channels`.
/// В C буфер из `Mem_Alloc` не занулен; здесь — нули (детерминизм).
pub fn create_default_sound() -> WavData {
    let width: u8 = 2;
    let channels: u8 = 1;
    let samples = SOUND_DMA_SPEED;
    let size = (samples * width as i32 * channels as i32) as usize;
    WavData {
        rate: SOUND_DMA_SPEED as u16,
        width,
        channels,
        loop_start: -1,
        samples,
        typ: 0,
        flags: 0,
        buffer: vec![0u8; size],
        size,
    }
}

/// Результат `S_FindName` (`pfInCache` вынесен в поле; на ранних
/// возвратах C поле не трогает — здесь false).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FindNameResult {
    pub sfx: Option<usize>,
    pub in_cache: bool,
}

/// Отчёт `S_SoundList_f` (строки уходят в `Msg` хоста, счётчики — сюда).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SoundListReport {
    pub total_sfx: usize,
    pub total_size: usize,
}

/// Реестр звуков: все статики `s_load.c` одним экспортируемым стейтом.
#[derive(Clone, Debug)]
pub struct SoundRegistry {
    /// `s_knownSfx[MAX_SFX]`.
    pub known_sfx: Vec<Sfx>,
    /// `s_sfxHashList[MAX_SFX_HASH]` — головы хэш-цепочек (индексы).
    pub sfx_hash_list: Vec<Option<usize>>,
    /// `s_numSfx` (сколько слотов когда-либо занято; дырки от
    /// `S_FreeSound` остаются пустыми строками внутри диапазона).
    pub num_sfx: usize,
    /// `s_sentenceImmediateName` (`string`).
    pub sentence_immediate_name: String,
    /// `s_registering`.
    pub registering: bool,
    /// `s_registration_sequence`.
    pub registration_sequence: i32,
    /// `ambient_sfx[NUM_AMBIENTS]` (глобалка s_main.c, dedup) — живёт
    /// здесь, т.к. пишется только в `S_BeginRegistration` этого файла.
    pub ambient_sfx: [SoundT; NUM_AMBIENTS],
    /// `snd_ambient` (s_main.c, dedup), см. выше.
    pub snd_ambient: bool,
}

impl Default for SoundRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl SoundRegistry {
    pub fn new() -> Self {
        Self {
            known_sfx: vec![Sfx::default(); MAX_SFX],
            sfx_hash_list: vec![None; MAX_SFX_HASH],
            num_sfx: 0,
            sentence_immediate_name: String::new(),
            registering: false,
            registration_sequence: 0,
            ambient_sfx: [0; NUM_AMBIENTS],
            snd_ambient: false,
        }
    }

    /// `S_SoundList_f` (s_load.c:40-68): строки в консоль хоста,
    /// итого — в [`SoundListReport`]. Слоты с `touchFrame == 0` или без
    /// кэша пропускаются (как в C).
    pub fn sound_list_f(&self, host: &mut dyn SoundHost) -> SoundListReport {
        let mut report = SoundListReport::default();
        for sfx in self.known_sfx.iter().take(self.num_sfx) {
            if sfx.touch_frame == 0 {
                continue;
            }
            if let Some(sc) = &sfx.cache {
                report.total_size += sc.size;
                host.msg(if sc.loop_start >= 0 {
                    "L".to_string()
                } else {
                    " ".to_string()
                });
                host.msg(format!(
                    " ({:2}b) {} : sound/{}\n",
                    sc.width * 8,
                    q_memprint(sc.size),
                    sfx.name
                ));
                report.total_sfx += 1;
            }
        }
        host.msg("-------------------------------------------\n".to_string());
        host.msg(format!("{} total sounds\n", report.total_sfx));
        host.msg(format!("{} total memory\n", q_memprint(report.total_size)));
        host.msg("\n".to_string());
        report
    }

    /// `S_LoadSound(sfx)` (s_load.c:127-158): кэш → `FS_LoadSound`
    /// (кроме `"*default"`, регистронезависимо) → [`create_default_sound`]
    /// при провале → ресемпл-диспетчер по частоте:
    /// `<11k → 11k`, `11k<rate<22k → 22k`, `22k<rate<=32k → 44k`
    /// (ветки под `#if SOUND_DMA_SPEED > ...`, при 44100 обе активны).
    /// Возвращает индекс после загрузки; `None` — нет такого слота
    /// (в C `!sfx` → `NULL`).
    pub fn load_sound(
        &mut self,
        idx: usize,
        host: &mut dyn SoundHost,
    ) -> Option<&WavData> {
        if idx >= self.num_sfx {
            return None;
        }
        if self.known_sfx[idx].cache.is_some() {
            return self.known_sfx[idx].cache.as_deref();
        }
        let name = self.known_sfx[idx].name.clone();
        let mut sc: Option<WavData> = None;
        if !name.eq_ignore_ascii_case("*default") {
            let loadname: &str = match name.strip_prefix('*') {
                Some(rest) => rest,
                None => &name,
            };
            sc = host.load_sound(loadname, None);
        }
        let mut sc = sc.unwrap_or_else(create_default_sound);
        let rate = sc.rate as i32;
        let width = sc.width;
        if rate < SOUND_11K {
            sc = host.sound_process(sc, SOUND_11K, width, SOUND_RESAMPLE);
        } else if rate > SOUND_11K && rate < SOUND_22K {
            sc = host.sound_process(sc, SOUND_22K, width, SOUND_RESAMPLE);
        } else if rate > SOUND_22K && rate <= SOUND_32K {
            sc = host.sound_process(sc, SOUND_44K, width, SOUND_RESAMPLE);
        }
        self.known_sfx[idx].cache = Some(Box::new(sc));
        self.known_sfx[idx].cache.as_deref()
    }

    /// `S_FindName(pname, pfInCache)` (s_load.c:169-232).
    pub fn find_name(
        &mut self,
        host: &mut dyn SoundHost,
        pname: Option<&str>,
    ) -> FindNameResult {
        let mut result = FindNameResult::default();
        let pname = match pname {
            Some(p) if !p.is_empty() && host.dma_initialized() => p,
            _ => return result,
        };
        if pname.len() >= MAX_STRING {
            host.msg_dev(
                D_ERROR,
                format!("S_FindSound: sound name too long: {}", pname),
            );
            return result;
        }
        let name = com_fix_slashes(pname);

        // Уже загружен: обход хэш-цепочки.
        let hash = com_hash_key(&name, MAX_SFX_HASH as u32) as usize;
        let mut cur = self.sfx_hash_list[hash];
        while let Some(i) = cur {
            if self.known_sfx[i].name == name {
                result.in_cache = self.known_sfx[i].cache.is_some();
                result.sfx = Some(i);
                // prolonge registration
                self.known_sfx[i].touch_frame = self.registration_sequence;
                return result;
            }
            cur = self.known_sfx[i].hash_next;
        }

        // Свободный слот: первый с пустым именем внутри [0, s_numSfx).
        let mut i = 0usize;
        while i < self.num_sfx && !self.known_sfx[i].name.is_empty() {
            i += 1;
        }
        if i == self.num_sfx {
            if self.num_sfx == MAX_SFX {
                host.msg_dev(
                    D_ERROR,
                    "S_FindName: MAX_SFX limit exceeded\n".to_string(),
                );
                return result;
            }
            self.num_sfx += 1;
        }

        // memset слота + вставка в голову хэш-цепочки.
        self.known_sfx[i] = Sfx::default();
        result.in_cache = false;
        self.known_sfx[i].name = name;
        self.known_sfx[i].touch_frame = self.registration_sequence;
        self.known_sfx[i].hash_value = hash as u32;
        self.known_sfx[i].hash_next = self.sfx_hash_list[hash];
        self.sfx_hash_list[hash] = Some(i);
        result.sfx = Some(i);
        result
    }

    /// `S_FreeSound(sfx)` (s_load.c:239-264): выцеп из хэша, `FS_FreeSound`
    /// кэша, memset слота. Пустой слот/`idx` вне массива — no-op (в C
    /// `!sfx || !sfx->name[0]`).
    pub fn free_sound(&mut self, idx: usize, host: &mut dyn SoundHost) {
        if idx >= MAX_SFX || self.known_sfx[idx].name.is_empty() {
            return;
        }
        let hv = self.known_sfx[idx].hash_value as usize;
        // Выцеп: владелец ссылки — голова (None) или узел-цепочка.
        let mut owner: Option<usize> = None;
        loop {
            let cur = match owner {
                None => self.sfx_hash_list[hv],
                Some(n) => self.known_sfx[n].hash_next,
            };
            match cur {
                None => break,
                Some(c) if c == idx => {
                    let next = self.known_sfx[idx].hash_next;
                    match owner {
                        None => self.sfx_hash_list[hv] = next,
                        Some(n) => self.known_sfx[n].hash_next = next,
                    }
                    break;
                }
                Some(c) => owner = Some(c),
            }
        }
        if let Some(cache) = self.known_sfx[idx].cache.take() {
            host.free_sound(*cache);
        }
        self.known_sfx[idx] = Sfx::default();
    }

    /// `S_BeginRegistration` (s_load.c:272-295).
    pub fn begin_registration(&mut self, host: &mut dyn SoundHost) {
        self.registration_sequence += 1;
        self.registering = true;
        // create unused 0-entry
        self.register_sound("*default", host);
        self.snd_ambient = false;
        for ambient in 0..NUM_AMBIENTS {
            let name = host.ambient_sound(ambient);
            if name.is_empty() {
                continue;
            }
            if self.ambient_sfx[ambient] == 0 {
                host.msg_dev(
                    D_NOTE,
                    format!("Loading ambient[{}]: ^2{}^7\n", ambient, name),
                );
            }
            self.ambient_sfx[ambient] = self.register_sound(&name, host);
            if self.ambient_sfx[ambient] != 0 {
                self.snd_ambient = true;
            }
        }
    }

    /// `S_EndRegistration` (s_load.c:303-325): освободить всё с чужим
    /// `touchFrame`, загрузить остальное, `s_registering = false`.
    pub fn end_registration(&mut self, host: &mut dyn SoundHost) {
        if !host.dma_initialized() {
            return;
        }
        for i in 0..self.num_sfx {
            let stale = !self.known_sfx[i].name.is_empty()
                && self.known_sfx[i].touch_frame != self.registration_sequence;
            if stale {
                self.free_sound(i, host);
            }
        }
        for i in 0..self.num_sfx {
            if !self.known_sfx[i].name.is_empty() {
                self.load_sound(i, host);
            }
        }
        self.registering = false;
    }

    /// `S_RegisterSound(name)` (s_load.c:333-356):
    /// `!dma → 0`; `'!'` в первых двух символах → имя предложения +
    /// [`SENTENCE_INDEX`]; до двух ведущих `/`|`\` срезаются;
    /// не найден → `-1`; иначе touch (+ загрузка, если не идёт регистрация).
    pub fn register_sound(&mut self, name: &str, host: &mut dyn SoundHost) -> SoundT {
        if !host.dma_initialized() {
            return 0;
        }
        if test_sound_char(Some(name), b'!') {
            self.sentence_immediate_name = strncpy_string(name);
            return SENTENCE_INDEX;
        }
        let mut n = name;
        for _ in 0..2 {
            if n.starts_with('/') || n.starts_with('\\') {
                n = &n[1..];
            }
        }
        let idx = match self.find_name(host, Some(n)).sfx {
            Some(i) => i,
            None => return -1,
        };
        self.known_sfx[idx].touch_frame = self.registration_sequence;
        if !self.registering {
            self.load_sound(idx, host);
        }
        idx as SoundT
    }

    /// `S_GetSfxByHandle(handle)` (s_load.c:358-375): `-99999` создаёт/
    /// находит по `s_sentenceImmediateName`; вне `[0, s_numSfx)` — ошибка.
    pub fn get_sfx_by_handle(
        &mut self,
        handle: SoundT,
        host: &mut dyn SoundHost,
    ) -> Option<usize> {
        if !host.dma_initialized() {
            return None;
        }
        if handle == SENTENCE_INDEX {
            let name = self.sentence_immediate_name.clone();
            return self.find_name(host, Some(&name)).sfx;
        }
        if handle < 0 || handle as usize >= self.num_sfx {
            host.msg_dev(
                D_ERROR,
                format!(
                    "S_GetSfxByHandle: handle {} out of range ({})\n",
                    handle, self.num_sfx
                ),
            );
            return None;
        }
        Some(handle as usize)
    }

    /// `S_FreeSounds` (s_load.c:382-401): стоп всех звуков, освободить
    /// все слоты, обнулить массив/хэш, `s_numSfx = 0`.
    pub fn free_sounds(&mut self, host: &mut dyn SoundHost) {
        if !host.dma_initialized() {
            return;
        }
        host.stop_all_sounds();
        for i in 0..self.num_sfx {
            self.free_sound(i, host);
        }
        for s in self.known_sfx.iter_mut() {
            *s = Sfx::default();
        }
        for h in self.sfx_hash_list.iter_mut() {
            *h = None;
        }
        self.num_sfx = 0;
    }

    // C-имена (тонкие алиасы 1:1).

    #[allow(non_snake_case)]
    pub fn S_LoadSound(&mut self, idx: usize, host: &mut dyn SoundHost) -> Option<&WavData> {
        self.load_sound(idx, host)
    }
    #[allow(non_snake_case)]
    pub fn S_FindName(
        &mut self,
        host: &mut dyn SoundHost,
        pname: Option<&str>,
    ) -> FindNameResult {
        self.find_name(host, pname)
    }
    #[allow(non_snake_case)]
    pub fn S_FreeSound(&mut self, idx: usize, host: &mut dyn SoundHost) {
        self.free_sound(idx, host)
    }
    #[allow(non_snake_case)]
    pub fn S_BeginRegistration(&mut self, host: &mut dyn SoundHost) {
        self.begin_registration(host)
    }
    #[allow(non_snake_case)]
    pub fn S_EndRegistration(&mut self, host: &mut dyn SoundHost) {
        self.end_registration(host)
    }
    #[allow(non_snake_case)]
    pub fn S_RegisterSound(&mut self, name: &str, host: &mut dyn SoundHost) -> SoundT {
        self.register_sound(name, host)
    }
    #[allow(non_snake_case)]
    pub fn S_GetSfxByHandle(
        &mut self,
        handle: SoundT,
        host: &mut dyn SoundHost,
    ) -> Option<usize> {
        self.get_sfx_by_handle(handle, host)
    }
    #[allow(non_snake_case)]
    pub fn S_FreeSounds(&mut self, host: &mut dyn SoundHost) {
        self.free_sounds(host)
    }
    #[allow(non_snake_case)]
    pub fn S_SoundList_f(&self, host: &mut dyn SoundHost) -> SoundListReport {
        self.sound_list_f(host)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(id: &[u8; 4], payload: &[u8]) -> Vec<u8> {
        let mut v = id.to_vec();
        v.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        v.extend_from_slice(payload);
        if payload.len() % 2 == 1 {
            v.push(0);
        }
        v
    }

    fn fmt_payload(tag: u16, channels: u16, rate: u32, bits: u16) -> Vec<u8> {
        let mut p = Vec::new();
        p.extend_from_slice(&tag.to_le_bytes());
        p.extend_from_slice(&channels.to_le_bytes());
        p.extend_from_slice(&rate.to_le_bytes());
        p.extend_from_slice(&(rate * channels as u32 * (bits as u32 / 8)).to_le_bytes());
        p.extend_from_slice(&(channels * (bits / 8)).to_le_bytes());
        p.extend_from_slice(&bits.to_le_bytes());
        p
    }

    fn make_wav(tag: u16, channels: u16, rate: u32, bits: u16, data: &[u8]) -> Vec<u8> {
        let mut body = b"WAVE".to_vec();
        body.extend(chunk(b"fmt ", &fmt_payload(tag, channels, rate, bits)));
        body.extend(chunk(b"data", data));
        chunk(b"RIFF", &body)
    }

    fn pcm16_mono(rate: u32, data: &[u8]) -> Vec<u8> {
        make_wav(1, 1, rate, 16, data)
    }

    fn host_with_wav(name: &str, bytes: Vec<u8>) -> SimpleSoundHost {
        let mut h = SimpleSoundHost::default();
        h.files.insert(name.to_string(), bytes);
        h
    }

    #[test]
    fn test_and_skip_sound_char() {
        assert!(test_sound_char(Some("!abc"), b'!'));
        assert!(test_sound_char(Some("a!"), b'!')); // второй символ
        assert!(!test_sound_char(Some("ab"), b'!'));
        assert!(!test_sound_char(Some(""), b'!'));
        assert!(!test_sound_char(None, b'!'));
        assert!(!test_sound_char(Some("!"), b'x'));
        assert_eq!(skip_sound_char("!abc"), "abc");
        assert_eq!(skip_sound_char("abc"), "abc");
        assert_eq!(skip_sound_char("!"), "");
    }

    #[test]
    fn hash_key_exact() {
        assert_eq!(com_hash_key("", MAX_SFX_HASH as u32), 0);
        assert_eq!(com_hash_key("a", MAX_SFX_HASH as u32), 97);
        assert_eq!(com_hash_key("A", MAX_SFX_HASH as u32), 97); // tolower
        // "ab": i0 -> 97; i1 -> (97+1)*37 + 98 = 3724; 3724 % 2048 = 1676
        assert_eq!(com_hash_key("ab", MAX_SFX_HASH as u32), 1676);
        assert_eq!(com_hash_key("abcd", 100), com_hash_key("ABCD", 100));
    }

    #[test]
    fn memprint_exact() {
        assert_eq!(q_memprint(0), "0 bytes");
        assert_eq!(q_memprint(100), "100 bytes");
        // C crtlib.c:441: `value > onekb` (строго) -> Kb, не bytes.
        // 88200/1024 = 86.1328 -> "%.2f" = "86.13 Kb" (не "88,200 bytes").
        assert_eq!(q_memprint(88200), "86.13 Kb");
        assert_eq!(q_memprint(1024), "1,024 bytes"); // не > 1024
        assert_eq!(q_memprint(1024 * 1024), "1,024 Kb"); // не > 1Mb
        assert_eq!(q_memprint(2048), "2 Kb");
        assert_eq!(q_pretifymem(1536.0, 2), "1.50 Kb");
        assert_eq!(q_pretifymem(1024.0 * 1024.0 * 2.0, 2), "2 Mb");
    }

    #[test]
    fn fix_slashes() {
        assert_eq!(com_fix_slashes("a\\b\\c.wav"), "a/b/c.wav");
        assert_eq!(com_fix_slashes("a/b.wav"), "a/b.wav");
    }

    #[test]
    fn default_sound_fields() {
        let sc = create_default_sound();
        assert_eq!(sc.width, 2);
        assert_eq!(sc.channels, 1);
        assert_eq!(sc.loop_start, -1);
        assert_eq!(sc.rate, SOUND_44K as u16);
        assert_eq!(sc.samples, SOUND_44K);
        assert_eq!(sc.size, 88200);
        assert_eq!(sc.buffer.len(), 88200);
        assert!(sc.buffer.iter().all(|&b| b == 0));
    }

    #[test]
    fn wav_pcm16_mono() {
        let mut data = Vec::new();
        for s in [1i16, -2, 3, -4] {
            data.extend_from_slice(&s.to_le_bytes());
        }
        let wav = parse_wav(&pcm16_mono(22050, &data)).unwrap();
        assert_eq!(wav.rate, 22050);
        assert_eq!(wav.width, 2);
        assert_eq!(wav.channels, 1);
        assert_eq!(wav.loop_start, -1);
        assert_eq!(wav.samples, 4);
        assert_eq!(wav.size, 8);
        assert_eq!(wav.typ, WF_PCMDATA);
        assert_eq!(wav.buffer, data);
    }

    #[test]
    fn wav_pcm8_stereo_converts_signed() {
        // 2 кадра stereo 8-бит: [0,128,255,64] -> [-128,0,127,-64] как байты
        let wav = parse_wav(&make_wav(1, 2, 11025, 8, &[0, 128, 255, 64])).unwrap();
        assert_eq!(wav.samples, 2); // 4 байта / width 1 / channels 2
        assert_eq!(wav.size, 4);
        assert_eq!(wav.buffer, vec![128u8, 0, 127, 192]);
    }

    #[test]
    fn wav_cue_loop() {
        // cue payload 28 байт: loopstart по смещению payload+24
        let mut cue = vec![0u8; 28];
        cue[24..28].copy_from_slice(&2i32.to_le_bytes());
        // LIST payload: mark по смещению chunk+28 = payload+20,
        // длина петли по chunk+24 = payload+16 (loopstart + это = samples)
        let mut list = vec![0u8; 24];
        list[16..20].copy_from_slice(&2i32.to_le_bytes());
        list[20..24].copy_from_slice(b"mark");
        let mut body = b"WAVE".to_vec();
        body.extend(chunk(b"fmt ", &fmt_payload(1, 1, 22050, 8)));
        body.extend(chunk(b"cue ", &cue));
        body.extend(chunk(b"LIST", &list));
        body.extend(chunk(b"data", &[10u8, 20, 30, 40, 50, 60, 70, 80]));
        let bytes = chunk(b"RIFF", &body);
        let wav = parse_wav(&bytes).unwrap();
        assert_eq!(wav.loop_start, 2);
        // cue samples = 2 + 2 = 4 (не data_len/width = 8)
        assert_eq!(wav.samples, 4);
        assert_eq!(wav.size, 4);
        assert_eq!(wav.buffer, vec![10u8.wrapping_sub(128), 20u8.wrapping_sub(128), 30u8.wrapping_sub(128), 40u8.wrapping_sub(128)]);
    }

    #[test]
    fn wav_errors() {
        assert_eq!(parse_wav(&[]), Err(WavError::Truncated));
        assert_eq!(parse_wav(b"junkjunkjunk"), Err(WavError::MissingRiffWave));
        // fmt tag 3 (float) — не PCM и не MPG
        assert_eq!(
            parse_wav(&make_wav(3, 1, 22050, 16, &[0u8; 8])),
            Err(WavError::NotPcmOrMpeg { fmt: 3 })
        );
        assert_eq!(
            parse_wav(&make_wav(1, 3, 22050, 16, &[0u8; 8])),
            Err(WavError::BadChannels(3))
        );
        assert_eq!(
            parse_wav(&make_wav(1, 1, 22050, 24, &[0u8; 8])),
            Err(WavError::BadWidth(24))
        );
        // нет data-чанка
        let mut body = b"WAVE".to_vec();
        body.extend(chunk(b"fmt ", &fmt_payload(1, 1, 22050, 16)));
        assert_eq!(
            parse_wav(&chunk(b"RIFF", &body)),
            Err(WavError::MissingData)
        );
        // пустой data -> samples 0
        assert_eq!(
            parse_wav(&make_wav(1, 1, 22050, 16, &[])),
            Err(WavError::BadSamples(0))
        );
    }

    #[test]
    fn wav_mpeg_in_wav_offset() {
        let bytes = make_wav(85, 2, 44100, 16, &[0xFFu8; 16]);
        let riff_body = &bytes;
        // payload data: RIFF(12) + fmt chunk(8+16) + data hdr(8) = 44
        assert_eq!(riff_body.len(), 12 + 24 + 8 + 16);
        assert_eq!(
            parse_wav(&bytes),
            Err(WavError::MpegInWav { offset: 44 })
        );
    }

    #[test]
    fn find_and_register_basic() {
        let mut reg = SoundRegistry::new();
        let mut host = SimpleSoundHost::default();
        reg.begin_registration(&mut host);
        assert_eq!(reg.registration_sequence, 1);
        assert!(reg.registering);
        assert_eq!(reg.known_sfx[0].name, "*default");

        let h1 = reg.register_sound("sounds\\a.wav", &mut host);
        assert_eq!(h1, 1);
        assert_eq!(reg.known_sfx[1].name, "sounds/a.wav"); // FixSlashes
        assert_eq!(reg.known_sfx[1].touch_frame, 1);
        assert!(reg.known_sfx[1].cache.is_none()); // registering: не грузит

        // Повторный поиск: тот же слот, in_cache=false пока не загружен.
        let r = reg.find_name(&mut host, Some("sounds/a.wav"));
        assert_eq!(r.sfx, Some(1));
        assert!(!r.in_cache);

        reg.end_registration(&mut host);
        assert!(!reg.registering);
        let r = reg.find_name(&mut host, Some("sounds/a.wav"));
        assert_eq!(r.sfx, Some(1));
        assert!(r.in_cache); // загружен в EndRegistration (fallback default)

        // Ведущие слэши срезаются дважды (не больше).
        let h2 = reg.register_sound("//b.wav", &mut host);
        assert_eq!(reg.known_sfx[h2 as usize].name, "b.wav");
        let h3 = reg.register_sound("///c.wav", &mut host);
        assert_eq!(reg.known_sfx[h3 as usize].name, "/c.wav");
    }

    #[test]
    fn find_name_too_long_and_dma_off() {
        let mut reg = SoundRegistry::new();
        let mut host = SimpleSoundHost::default();
        let long = "x".repeat(MAX_STRING);
        let r = reg.find_name(&mut host, Some(&long));
        assert_eq!(r.sfx, None);
        assert!(host
            .messages
            .iter()
            .any(|m| m.contains("sound name too long")));
        assert_eq!(reg.find_name(&mut host, Some("")).sfx, None);
        assert_eq!(reg.find_name(&mut host, None).sfx, None);

        host.dma_initialized = false;
        assert_eq!(reg.find_name(&mut host, Some("a.wav")).sfx, None);
        assert_eq!(reg.register_sound("a.wav", &mut host), 0);
        assert_eq!(reg.get_sfx_by_handle(0, &mut host), None);
    }

    #[test]
    fn load_fallback_and_star_default() {
        let mut reg = SoundRegistry::new();
        let mut host = SimpleSoundHost::default();
        // Не registering: register сразу грузит; файла нет -> default sound.
        let h = reg.register_sound("missing.wav", &mut host);
        assert!(h >= 0);
        let sc = reg.known_sfx[h as usize].cache.as_ref().unwrap();
        assert_eq!(sc.rate, SOUND_44K as u16);
        assert_eq!(sc.size, 88200);

        // "*default" (любой регистр) не ходит в FS.
        let mut reg2 = SoundRegistry::new();
        let mut host2 = SimpleSoundHost::default();
        let idx = reg2.find_name(&mut host2, Some("*DEFAULT")).sfx.unwrap();
        let sc = reg2.load_sound(idx, &mut host2).unwrap();
        assert_eq!(sc.samples, SOUND_44K);
        assert!(host2.process_calls.is_empty());
    }

    #[test]
    fn load_real_wav_and_star_strip() {
        let mut data = vec![0u8; 16];
        data[0] = 5;
        let mut host = host_with_wav("real.wav", pcm16_mono(44100, &data));
        let mut reg = SoundRegistry::new();
        // Ведущая '*' срезается только для загрузки, имя хранится как есть.
        let h = reg.register_sound("*real.wav", &mut host);
        let sfx = &reg.known_sfx[h as usize];
        assert_eq!(sfx.name, "*real.wav");
        let sc = sfx.cache.as_ref().unwrap();
        assert_eq!(sc.rate, 44100);
        assert_eq!(sc.samples, 8);
        assert_eq!(sc.buffer[0], 5);
        assert!(host.process_calls.is_empty()); // 44100 не ресемплится
    }

    #[test]
    fn resample_dispatch() {
        let cases: [(u32, Option<i32>); 6] = [
            (8000, Some(SOUND_11K)),
            (11025, None),
            (16000, Some(SOUND_22K)),
            (22050, None),
            (32000, Some(SOUND_44K)),
            (44100, None),
        ];
        for (rate, expect) in cases {
            let mut host = host_with_wav("r.wav", pcm16_mono(rate, &[0u8; 8]));
            let mut reg = SoundRegistry::new();
            let h = reg.register_sound("r.wav", &mut host);
            assert!(h >= 0, "rate {}", rate);
            match expect {
                Some(target) => {
                    assert_eq!(host.process_calls, vec![(target, 2u8, SOUND_RESAMPLE)], "rate {}", rate);
                }
                None => assert!(host.process_calls.is_empty(), "rate {}", rate),
            }
        }
    }

    #[test]
    fn end_registration_frees_stale() {
        let mut host = host_with_wav("a.wav", pcm16_mono(44100, &[0u8; 8]));
        let mut reg = SoundRegistry::new();
        reg.begin_registration(&mut host); // seq 1, *default @0
        let ha = reg.register_sound("a.wav", &mut host);
        reg.end_registration(&mut host);
        assert!(reg.known_sfx[ha as usize].cache.is_some());

        reg.begin_registration(&mut host); // seq 2: a.wav не тронут
        let hb = reg.register_sound("b.wav", &mut host);
        reg.end_registration(&mut host);
        // a.wav (touch=1) освобождён, b.wav загружен.
        assert_eq!(reg.known_sfx[ha as usize].name, "");
        assert!(reg.known_sfx[hb as usize].cache.is_some());
        assert!(host.freed_count >= 1);
    }

    #[test]
    fn free_sound_unlinks_and_reuses_slot() {
        let mut host = SimpleSoundHost::default();
        let mut reg = SoundRegistry::new();
        reg.begin_registration(&mut host);
        let h1 = reg.register_sound("one.wav", &mut host);
        let h2 = reg.register_sound("two.wav", &mut host);
        reg.end_registration(&mut host);
        reg.free_sound(h1 as usize, &mut host);
        assert_eq!(reg.known_sfx[h1 as usize].name, "");
        // Из хэша выцеплен: find создаёт заново (не находит мёртвый слот).
        let r = reg.find_name(&mut host, Some("one.wav"));
        assert_eq!(r.sfx, Some(h1 as usize)); // переиспользован первый пустой
        assert!(!r.in_cache);
        // two.wav не пострадал
        assert_eq!(reg.find_name(&mut host, Some("two.wav")).sfx, Some(h2 as usize));
    }

    #[test]
    fn sentence_handle() {
        let mut host = SimpleSoundHost::default();
        let mut reg = SoundRegistry::new();
        reg.begin_registration(&mut host);
        assert_eq!(reg.register_sound("!hello world", &mut host), SENTENCE_INDEX);
        assert_eq!(reg.sentence_immediate_name, "!hello world");
        let idx = reg.get_sfx_by_handle(SENTENCE_INDEX, &mut host);
        assert!(idx.is_some());
        assert_eq!(reg.known_sfx[idx.unwrap()].name, "!hello world");
        // Вне диапазона — None + лог.
        assert_eq!(reg.get_sfx_by_handle(9999, &mut host), None);
        assert!(host
            .messages
            .iter()
            .any(|m| m.contains("out of range")));
        assert_eq!(reg.get_sfx_by_handle(-5, &mut host), None);
    }

    #[test]
    fn free_sounds_resets() {
        let mut host = SimpleSoundHost::default();
        let mut reg = SoundRegistry::new();
        reg.begin_registration(&mut host);
        reg.register_sound("x.wav", &mut host);
        reg.end_registration(&mut host);
        assert!(reg.num_sfx >= 2);
        reg.free_sounds(&mut host);
        assert_eq!(host.stopped_count, 1);
        assert_eq!(reg.num_sfx, 0);
        assert!(reg.known_sfx.iter().all(|s| s.name.is_empty()));
        assert!(reg.sfx_hash_list.iter().all(|h| h.is_none()));
        // Регистрация заново с нуля: *default снова слот 0.
        host.messages.clear();
        reg.begin_registration(&mut host);
        assert_eq!(reg.known_sfx[0].name, "*default");
    }

    #[test]
    fn sound_list_report() {
        let mut host = host_with_wav("loop.wav", {
            // cue без LIST mark: loop_start задан, samples из data
            let mut cue = vec![0u8; 28];
            cue[24..28].copy_from_slice(&0i32.to_le_bytes());
            let mut body = b"WAVE".to_vec();
            body.extend(chunk(b"fmt ", &fmt_payload(1, 1, 44100, 16)));
            body.extend(chunk(b"cue ", &cue));
            body.extend(chunk(b"data", &[0u8; 8]));
            chunk(b"RIFF", &body)
        });
        host.files
            .insert("plain.wav".to_string(), pcm16_mono(44100, &[0u8; 8]));
        let mut reg = SoundRegistry::new();
        reg.begin_registration(&mut host);
        reg.register_sound("loop.wav", &mut host);
        reg.register_sound("plain.wav", &mut host);
        reg.end_registration(&mut host);
        // touchFrame у всех != 0 (seq=1), кэши есть у loop/plain/*default
        let report = reg.sound_list_f(&mut host);
        assert_eq!(report.total_sfx, 3);
        assert_eq!(report.total_size, 88200 + 8 + 8);
        let joined = host.messages.join("");
        assert!(joined.contains("-------------------------------------------"));
        assert!(joined.contains("3 total sounds"));
        assert!(joined.contains("& : sound/") || joined.contains(": sound/loop.wav"));
        assert!(joined.contains("L"));
    }

    #[test]
    fn ambient_registration() {
        let mut host = SimpleSoundHost::default();
        host.ambients[1] = "amb1.wav".to_string();
        let mut reg = SoundRegistry::new();
        reg.begin_registration(&mut host);
        assert!(reg.ambient_sfx[1] != 0);
        assert!(reg.snd_ambient);
        // Следующая регистрация того же ambient не должна звать snd_ambient сбросом зря:
        reg.begin_registration(&mut host);
        assert!(reg.snd_ambient);
    }

    #[test]
    fn load_mpg_via_host_default_wav() {
        // fmt=85: parse -> MpegInWav -> SimpleSoundHost::load_mpg считает вызов.
        let mut host = host_with_wav("m.wav", make_wav(85, 2, 44100, 16, &[0u8; 32]));
        let mut reg = SoundRegistry::new();
        let h = reg.register_sound("m.wav", &mut host);
        assert_eq!(host.mpg_calls, 1);
        // load_mpg вернул None -> default sound в кэше
        let sc = reg.known_sfx[h as usize].cache.as_ref().unwrap();
        assert_eq!(sc.samples, SOUND_44K);
    }

    #[test]
    fn default_host_neutral_no_panic() {
        // Хост только с дефолтами трейта: ни один вызов не паникует и не
        // меняет данные (REALIZATION: нейтральные дефолты вместо todo).
        struct MinimalHost;
        impl SoundHost for MinimalHost {}

        let mut host = MinimalHost;
        assert!(!host.dma_initialized());
        host.msg("hi".to_string());
        host.msg_dev(D_WARN, "warn".to_string());
        assert_eq!(host.ambient_sound(0), "");
        host.stop_all_sounds(); // no-op, не паника
        assert_eq!(host.read_file("missing.wav"), None);
        // MPG нейтрально отклоняется (None -> реестр берёт default-sound).
        assert_eq!(host.load_mpg("x.mpg", &[0xFF, 0xFB, 0, 0]), None);
        // fmt=85 WAV через дефолтный load_sound тоже уходит в None, не в панику.
        assert_eq!(
            host.load_sound("m.wav", Some(&make_wav(85, 2, 44100, 16, &[0u8; 16]))),
            None
        );
        // sound_process — identity no-op: пак возвращается как есть.
        let pack = create_default_sound();
        let out = host.sound_process(pack.clone(), SOUND_11K, 2, SOUND_RESAMPLE);
        assert_eq!(out, pack);

        // Реестр поверх минимального хоста: dma=false — тихие no-op ветки.
        let mut reg = SoundRegistry::new();
        reg.free_sounds(&mut host); // dma off -> ранний возврат, без stop-паники
        let _ = reg.register_sound("a.wav", &mut host);
    }
}
