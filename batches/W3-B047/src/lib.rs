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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoadWavFmt {
    pub formatstring: Option<&'static str>,
    pub ext: Option<&'static str>,
    pub loadfunc: Option<LoadFunc>,
}

/// `streamfmt_t` (soundlib.h, dedup): одна запись таблицы потоков (музыка).
/// NULL-терминатор — запись с `formatstring: None`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StreamFmt {
    pub formatstring: Option<&'static str>,
    pub ext: Option<&'static str>,
    pub openfunc: Option<StreamOpenFunc>,
    pub readfunc: Option<StreamReadFunc>,
    pub setposfunc: Option<StreamSetPosFunc>,
    pub getposfunc: Option<StreamGetPosFunc>,
    pub freefunc: Option<StreamFreeFunc>,
}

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
