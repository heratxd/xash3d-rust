//! Порт `xash3d/engine/client/cl_video.c` (323 строки) — AVI-видеоплеер:
//! стартовый плейлист (`StartupVids.txt`), кинематографик, гамма-таблица,
//! извлечение аудиочанков для стриминга.
//!
//! В самом `cl_video.c` парсинга формата нет: ни RIFF/AVI, ни Bink здесь
//! не трогаются — всё делегируется абстракции `AVI_*` из `common/avikit.c`
//! (`movie_state_t`, слоты `CIN_MAIN`/`CIN_LOGO`). Поэтому здесь:
//! - вся state/playlist/timing-логика файла — реальная, поверх трейтов
//!   [`CinematicHost`] (движок), [`ByteSource`] (FS) и [`AviCodec`] (avikit);
//! - кодек (`AviCodec`: открытие, `GetVideoFrame(Number)`, аудиочанк) —
//!   за трейтом. Готовые реализации: нейтральный [`TodoAviCodec`]
//!   (без источника/декодера: слот всегда неактивен, все запросы —
//!   нейтральные `false`/`None`/`0`, как сборка без USE_VFW) и реальный
//!   [`AviKitCodec`] поверх sibling-порта avikit (крейт `w2_b035`):
//!   RIFF/AVI-разбор, состояние слотов, номер кадра, PCM-аудио — настоящие;
//!   декод кадра/ACM-аудио — за трейтами W2, по умолчанию нейтральные.
//!
//! Статики C (`xres`/`yres`/`video_duration`/`cin_time`/`cin_frame`/
//! `cin_audio`/`cin_state` + function-static `last_frame` в
//! `SCR_DrawCinematic`) вынесены в [`CinematicPlayer`], нужное подмножество
//! `cls` — в [`ClsState`]. Типы-дубли заголовков движка помечены `dedup`.
//!
//! Сохранённые квирки C (см. SUMMARY): `SCR_FreeCinematic` затеняет
//! глобальный `cin_state` локальной переменной (глобал не меняется);
//! `last_frame` не сбрасывается в Play/Stop; `SCR_CheckStartupVids` при
//! непрогружаемом файле не трогает `movienum`; ровно 8 токенов в плейлисте
//! тоже дают warning `max %i movies`. Одно осознанное отступление:
//! в `SCR_PlayCinematic` C печатает неинициализированный `path` вместо
//! `arg` — здесь печатается `arg` (UB не воспроизводим).

#![allow(non_camel_case_types, non_snake_case)]

/// dedup: `MAX_MOVIES` (client.h).
pub const MAX_MOVIES: usize = 8;
/// dedup: `MAX_STRING` (common.h) — размер `string`/`cls.movies[i]`.
pub const MAX_STRING: usize = 256;
/// dedup: `CIN_MAIN` (common.h) — слот основного кинематографика.
pub const CIN_MAIN: i32 = 0;
/// dedup: `CIN_LOGO` (common.h) — слот логотипа (menu).
pub const CIN_LOGO: i32 = 1;
/// dedup: `key_menu` (`keydest_t`, common.h) = 2.
pub const KEY_MENU: i32 = 2;
/// `media/StartupVids.txt` — стандартный плейлист (дословно из C).
pub const STARTUP_VIDS_PATH: &str = "media/StartupVids.txt";
/// Содержимое, записываемое `SCR_CreateStartupVids` (два `FS_Print`).
pub const STARTUP_VIDS_DEFAULT: &str = "media/sierra.avi\nmedia/valve.avi\n";

/// dedup: `qboolean` совместимый флаг — в логике файла это plain bool
/// (C: `true`/`false`); enum-вариант живёт в типах-заголовках движка.
pub type qboolean = bool;

/// dedup: `connstate_t` (client.h), нужны только `Cinematic`/`Disconnected`,
/// но значения сохранены все.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ConnState {
    #[default]
    Uninitialized = 0, // ca_uninitialized
    Disconnected = 1, // ca_disconnected
    Connecting = 2,   // ca_connecting
    Connected = 3,    // ca_connected
    Active = 4,       // ca_active
    Cinematic = 5,    // ca_cinematic
}

/// dedup: `netadr_t` (common/netadr.h) — нужен только `Q_memset(...,0)`.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NetAdr {
    pub r#type: i32, // netadrtype_t
    pub ip: [u8; 4],
    pub ipx: [u8; 10],
    pub port: u16,
}

/// dedup: `wavdata_t` (common.h) — минимально полный набор полей.
/// Отличие от C: `buffer: Vec<u8>` вместо `byte*`+`size` (владение).
#[derive(Debug, Clone, Default)]
pub struct WavData {
    pub rate: u16,
    pub width: u8,
    pub channels: u8,
    /// C: `loopStart` — текущая позиция стриминга (`SCR_GetAudioChunk`).
    pub loop_start: i32,
    pub samples: i32,
    pub r#type: u32,
    pub flags: u32,
    pub buffer: Vec<u8>,
    pub size: usize,
}

/// dedup: `movie_state_t*` (common.h/avikit.c) — непрозрачный слот `avi[2]`.
pub type MovieSlot = usize;
/// Слот-маркер «нет такого слота»: `avi_get_state` вне 0..2 (в C там UB-доступ
/// к массиву `avi[2]`). Все операции с ним у кодеков этого крейта —
/// нейтральные (`false`/`None`/`0`).
pub const INVALID_MOVIE_SLOT: MovieSlot = usize::MAX;

/// Индекс слота из опционального `MovieSlot` (None/мусор — нейтральное пусто).
fn movie_slot_index(slot: Option<MovieSlot>) -> Option<usize> {
    match slot {
        Some(s) if s < 2 => Some(s), // avi[2]: CIN_MAIN/CIN_LOGO
        _ => None,
    }
}

/// Номер слота по `AVI_GetState(num)`; вне 0..2 — [`INVALID_MOVIE_SLOT`].
fn slot_for_num(num: i32) -> MovieSlot {
    if num == CIN_MAIN || num == CIN_LOGO {
        num as MovieSlot
    } else {
        INVALID_MOVIE_SLOT
    }
}

/// dedup: минимальное подмножество `client_static_t` (`cls`), нужное файлу.
/// `Default` — нулевая инициализация C-статика (`movienum=0`, `demonum=0`);
/// движок при старте выставляет `-1` (иначе проверки `!= -1` в файле
/// не имеют смысла) — это обязанность интегратора, здесь не делаем.
#[derive(Debug, Clone)]
pub struct ClsState {
    pub state: ConnState,
    pub movienum: i32,
    pub movies: [String; MAX_MOVIES],
    pub demonum: i32,
    pub serveradr: NetAdr,
}
impl Default for ClsState {
    fn default() -> Self {
        ClsState {
            state: ConnState::Uninitialized,
            movienum: 0,
            movies: std::array::from_fn(|_| String::new()),
            demonum: 0,
            serveradr: NetAdr::default(),
        }
    }
}

/// Байт-источник FS (dedup: `FS_FileExists`/`FS_LoadFile`/`FS_GetDiskPath`/
/// `FS_Open("w")`+`FS_Print`+`FS_Close` в `common/filesystem.c`).
/// `use_game=false` везде в файле опущен. Последняя операция сворачивает
/// open/print/close в одну запись; `false` = открыть не удалось.
pub trait ByteSource {
    fn file_exists(&self, path: &str) -> bool;
    /// Текст/байты файла; `None` = `FS_LoadFile` вернул NULL.
    fn load_file(&self, path: &str) -> Option<Vec<u8>>;
    /// Дисковый путь; `None` = NULL (файл только в паке / отсутствует).
    fn disk_path(&self, path: &str) -> Option<String>;
    fn write_text_file(&mut self, path: &str, contents: &str) -> bool;
}

/// Кодек/контейнер за `AVI_*` (dedup: `common/avikit.c`, `movie_state_t`).
/// Слот — `Option`, как nullable `movie_state_t*` в C. `filename: None` —
/// тот самый NULL-`fullpath`, который C пробрасывает в `AVI_OpenVideo`,
/// когда файла на диске нет. Реализации этого крейта: нейтральная
/// [`TodoAviCodec`] и реальная [`AviKitCodec`] поверх `w2_b035`
/// (RIFF/AVI-разбор настоящий; декод кадра/Bink — за трейтами W2).
pub trait AviCodec {
    /// `AVI_Initailize` (sic, опечатка оригинала).
    fn avi_initialize(&mut self) -> bool;
    fn avi_shutdown(&mut self);
    /// `AVI_GetState(num)` — указатель на `avi[num]`.
    fn avi_get_state(&mut self, num: i32) -> MovieSlot;
    /// `AVI_OpenVideo(Avi, filename, load_audio, ignore_hwgamma, quiet)`;
    /// в C `quiet` — int, файл передаёт `false`.
    fn avi_open_video(
        &mut self,
        slot: Option<MovieSlot>,
        filename: Option<&str>,
        load_audio: bool,
        ignore_hwgamma: bool,
        quiet: bool,
    );
    fn avi_close_video(&mut self, slot: Option<MovieSlot>);
    fn avi_is_active(&mut self, slot: Option<MovieSlot>) -> bool;
    /// `AVI_GetVideoInfo(..., &xres, &yres, &duration)`; `None` = false.
    fn avi_get_video_info(&mut self, slot: Option<MovieSlot>) -> Option<(i64, i64, f32)>;
    fn avi_get_audio_info(&mut self, slot: Option<MovieSlot>, snd_info: &mut WavData) -> bool;
    /// `AVI_GetVideoFrameNumber(Avi, time)` (C `long`).
    fn avi_get_video_frame_number(&mut self, slot: Option<MovieSlot>, time: f32) -> i64;
    /// `AVI_GetVideoFrame(Avi, frame)`; C `byte*`, NULL -> `None`.
    /// Отличие: owned `Vec<u8>` вместо сырого указателя.
    fn avi_get_video_frame(&mut self, slot: Option<MovieSlot>, frame: i64) -> Option<Vec<u8>>;
    /// `AVI_GetAudioChunk(Avi, audiodata, offset, length)` (`fs_offset_t`).
    fn avi_get_audio_chunk(
        &mut self,
        slot: Option<MovieSlot>,
        audiodata: &mut [u8],
        offset: i64,
        length: i64,
    ) -> i64;
}

/// Нейтральный кодек без источника файлов и декодера: инициализация
/// всегда неуспешна (`false`, как `-noavi` / сборка без USE_VFW), ни один
/// слот никогда не активен, все запросы отдают нейтральные
/// `false`/`None`/`0` и не трогают буферы вызывающего. Вызывающая логика
/// `cl_video` на этом ведёт себя как при отсутствующем кодеке:
/// `SCR_PlayCinematic` закрывает слот и возвращает `false`,
/// `SCR_RunCinematic`/`SCR_GetMovieInfo` — no-op/`None`.
/// Настоящий разбор AVI — [`AviKitCodec`].
#[derive(Debug, Clone, Copy, Default)]
pub struct TodoAviCodec;
impl AviCodec for TodoAviCodec {
    fn avi_initialize(&mut self) -> bool {
        false
    }
    fn avi_shutdown(&mut self) {}
    fn avi_get_state(&mut self, num: i32) -> MovieSlot {
        slot_for_num(num)
    }
    fn avi_open_video(
        &mut self,
        _slot: Option<MovieSlot>,
        _filename: Option<&str>,
        _load_audio: bool,
        _ignore_hwgamma: bool,
        _quiet: bool,
    ) {
        // Неактивен: последующим IsActive вызывающий сам закроет слот и откажет.
    }
    fn avi_close_video(&mut self, _slot: Option<MovieSlot>) {}
    fn avi_is_active(&mut self, _slot: Option<MovieSlot>) -> bool {
        false
    }
    fn avi_get_video_info(&mut self, _slot: Option<MovieSlot>) -> Option<(i64, i64, f32)> {
        None
    }
    fn avi_get_audio_info(&mut self, _slot: Option<MovieSlot>, _snd_info: &mut WavData) -> bool {
        false
    }
    fn avi_get_video_frame_number(&mut self, _slot: Option<MovieSlot>, _time: f32) -> i64 {
        0
    }
    fn avi_get_video_frame(&mut self, _slot: Option<MovieSlot>, _frame: i64) -> Option<Vec<u8>> {
        None
    }
    fn avi_get_audio_chunk(
        &mut self,
        _slot: Option<MovieSlot>,
        _audiodata: &mut [u8],
        _offset: i64,
        _length: i64,
    ) -> i64 {
        0
    }
}

/// Реальный [`AviCodec`] поверх sibling-порта `avikit.c` (W2-B035, крейт
/// `w2_b035`): два слота `AviKit`, RIFF/AVI-разбор через
/// `open_video_bytes`, номер кадра `(time * fps)`, PCM-аудиочанки и
/// audio-info — настоящие (код W2). Декод кадра и сжатого аудио остаются
/// за трейтами W2 (`VideoFrameDecoder`/`AudioCodecConverter`): с
/// нейтральными дефолтами W2 кадр — `None`, сжатое аудио при открытии
/// отбрасывается (как сборка без USE_VFW), PCM идёт напрямую.
///
/// Сопоставление с трейтом этого крейта:
/// - источник байтов — обобщённый `S: AviFileSource` (W2): адаптер читает
///   файл по имени как есть (`read_file(filename)`), поэтому `media_path`
///   из `load_into` W2 сознательно не используется — сюда `cl_video`
///   передаёт уже полный дисковый путь из `FS_GetDiskPath`;
/// - `filename: None` (NULL в C), невалидный слот, неинициализированный
///   кодек, ошибка чтения/разбора — слот остаётся пустым (неактивным):
///   неуспешное открытие сбрасывает слот, `false`/`None`/`0` у остальных
///   методов;
/// - `avi_get_audio_info` заполняет только поля, которые несёт
///   `WavDataLite` W2 (`rate`/`width`/`channels`/`loop_start`/`size`),
///   остальные поля `WavData` вызывающего не трогаются.
pub struct AviKitCodec<S, D, C> {
    pub kit: w2_b035::AviKit,
    pub source: S,
    pub decoder: D,
    pub converter: C,
    /// Аналог `-noavi` для `AVI_Initailize`: в C флаг читается внутри
    /// инициализатора; трейт этого крейта аргумента не несёт.
    pub noavi: bool,
}
impl<S, D, C> AviKitCodec<S, D, C> {
    pub fn new(source: S, decoder: D, converter: C) -> Self {
        AviKitCodec {
            kit: w2_b035::AviKit::default(),
            source,
            decoder,
            converter,
            noavi: false,
        }
    }
}
impl<S: w2_b035::AviFileSource>
    AviKitCodec<S, w2_b035::UnimplementedVideoDecoder, w2_b035::AcmAudioConverter>
{
    /// Кодек с нейтральным декодером/конвертером W2 (кадр — `None`,
    /// сжатое аудио отбрасывается, PCM-аудио настоящее).
    pub fn with_neutral_decode(source: S) -> Self {
        AviKitCodec::new(
            source,
            w2_b035::UnimplementedVideoDecoder,
            w2_b035::AcmAudioConverter,
        )
    }
}
impl<S: w2_b035::AviFileSource, D: w2_b035::VideoFrameDecoder, C: w2_b035::AudioCodecConverter>
    AviCodec for AviKitCodec<S, D, C>
{
    fn avi_initialize(&mut self) -> bool {
        self.kit.initialize(self.noavi)
    }
    fn avi_shutdown(&mut self) {
        self.kit.shutdown();
    }
    fn avi_get_state(&mut self, num: i32) -> MovieSlot {
        match self.kit.get_state(num) {
            Some(_) => num as MovieSlot,
            None => INVALID_MOVIE_SLOT,
        }
    }
    fn avi_open_video(
        &mut self,
        slot: Option<MovieSlot>,
        filename: Option<&str>,
        load_audio: bool,
        ignore_hwgamma: bool,
        quiet: bool,
    ) {
        let Some(idx) = movie_slot_index(slot) else {
            return;
        };
        // Попытка открытия всегда начинается с пустого слота: неуспех — неактивен.
        self.kit.states[idx] = w2_b035::MovieState::default();
        let Some(filename) = filename else {
            return;
        };
        if !self.kit.is_initialized() {
            return;
        }
        let Ok(bytes) = self.source.read_file(filename) else {
            return;
        };
        if let Ok(state) = w2_b035::open_video_bytes(
            &bytes,
            load_audio,
            ignore_hwgamma,
            quiet,
            Some(&self.converter),
        ) {
            self.kit.states[idx] = state;
        }
    }
    fn avi_close_video(&mut self, slot: Option<MovieSlot>) {
        if let Some(idx) = movie_slot_index(slot) {
            self.kit.close(idx as i32);
        }
    }
    fn avi_is_active(&mut self, slot: Option<MovieSlot>) -> bool {
        match movie_slot_index(slot).and_then(|idx| self.kit.get_state(idx as i32)) {
            Some(state) => state.is_active(),
            None => false,
        }
    }
    fn avi_get_video_info(&mut self, slot: Option<MovieSlot>) -> Option<(i64, i64, f32)> {
        match movie_slot_index(slot).and_then(|idx| self.kit.get_state(idx as i32)) {
            Some(state) => state.get_video_info().map(|v| (v.xres, v.yres, v.duration)),
            None => None,
        }
    }
    fn avi_get_audio_info(&mut self, slot: Option<MovieSlot>, snd_info: &mut WavData) -> bool {
        let Some(state) = movie_slot_index(slot).and_then(|idx| self.kit.get_state(idx as i32))
        else {
            return false;
        };
        match state.get_audio_info() {
            Some(lite) => {
                snd_info.rate = lite.rate;
                snd_info.width = lite.width;
                snd_info.channels = lite.channels;
                snd_info.loop_start = lite.loop_start;
                snd_info.size = lite.size;
                true
            }
            None => false,
        }
    }
    fn avi_get_video_frame_number(&mut self, slot: Option<MovieSlot>, time: f32) -> i64 {
        match movie_slot_index(slot).and_then(|idx| self.kit.get_state(idx as i32)) {
            Some(state) => state.get_video_frame_number(time),
            None => 0,
        }
    }
    fn avi_get_video_frame(&mut self, slot: Option<MovieSlot>, frame: i64) -> Option<Vec<u8>> {
        let idx = movie_slot_index(slot)?;
        let state = self.kit.get_state(idx as i32)?;
        state.get_video_frame(frame, &self.decoder)
    }
    fn avi_get_audio_chunk(
        &mut self,
        slot: Option<MovieSlot>,
        audiodata: &mut [u8],
        offset: i64,
        length: i64,
    ) -> i64 {
        let Some(idx) = movie_slot_index(slot) else {
            return 0;
        };
        if length <= 0 || audiodata.is_empty() {
            return 0;
        }
        let n = audiodata.len().min(length as usize);
        let converter = &self.converter;
        let state = &mut self.kit.states[idx];
        state.get_audio_chunk(&mut audiodata[..n], offset, Some(converter)) as i64
    }
}

/// Сервисы движка, используемые файлом (dedup: `host`/`cls`-cvar'ы,
/// `S_*`/`UI_*`/`Key_*`/`Cbuf_*`/`MsgDev`/`Sys_CheckParm`/`SV_Active`/`R_*`).
pub trait CinematicHost {
    /// `vid_gamma->value`.
    fn vid_gamma(&self) -> f32;
    fn stop_all_sounds(&mut self); // S_StopAllSounds
    fn start_streaming(&mut self); // S_StartStreaming
    fn stop_streaming(&mut self); // S_StopStreaming
    fn insert_text(&mut self, text: &str); // Cbuf_InsertText
    fn set_active_menu(&mut self, active: bool); // UI_SetActiveMenu
    fn ui_is_visible(&self) -> bool;
    fn gl_initialized(&self) -> bool; // glw_state.initialized
    fn set_key_dest(&mut self, dest: i32); // Key_SetKeyDest
    fn real_frametime(&self) -> f32; // host.realframetime
    fn scr_width(&self) -> f32; // scr_width->value
    fn scr_height(&self) -> f32; // scr_height->value
    /// `R_DrawStretchRaw(x, y, w, h, cols, rows, data, dirty)`; `data=None`
    /// — NULL-`frame` (кадр не пересчитывался в этом вызове).
    fn draw_stretch_raw(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        cols: i32,
        rows: i32,
        data: Option<&[u8]>,
        dirty: bool,
    );
    fn check_parm(&self, name: &str) -> bool; // Sys_CheckParm
    fn developer(&self) -> i32; // host.developer
    fn sv_active(&self) -> bool; // SV_Active
    fn msg_dev_warn(&mut self, text: &str); // MsgDev(D_WARN, ...)
    fn msg_dev_error(&mut self, text: &str); // MsgDev(D_ERROR, ...)
}

/// dedup: макрос `bound(min, x, max)` (crtlib) — сравнениями, не `clamp`
/// (поведение на NaN как у макроса: сравнения ложны — пробрасывается значение).
pub fn bound_f32(min: f32, value: f32, max: f32) -> f32 {
    if value < min {
        min
    } else if value > max {
        max
    } else {
        value
    }
}

/// Чистая гамма-таблица `SCR_RebuildGammaTable` для заданного `vid_gamma`.
/// C: `g==1` — тождество, иначе `(i/255)^g*255`, обрезанное `bound(0,...,255)`
/// и преобразованное в `byte` (усечение float->int).
pub fn rebuild_gamma_table(table: &mut [u8; 256], vid_gamma: f32) {
    let g = bound_f32(0.5, vid_gamma, 2.3);
    for (i, entry) in table.iter_mut().enumerate() {
        *entry = if g == 1.0 {
            i as u8
        } else {
            bound_f32(
                0.0,
                (i as f32 * (1.0f32 / 255.0f32)).powf(g) * 255.0f32,
                255.0,
            ) as u8
        };
    }
}

/// dedup: `COM_ParseFile` (`common/common.c`) — токены: пропуск пробелов
/// (`<= ' '`), `//`-комментарии до конца строки, кавычки с `\"`-экраном.
pub fn com_parse_file_tokens(data: &str) -> Vec<String> {
    let bytes = data.as_bytes();
    let mut tokens = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        while i < bytes.len() && bytes[i] <= b' ' {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        if bytes[i] == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        let mut token = String::new();
        if bytes[i] == b'"' {
            i += 1;
            while i < bytes.len() {
                let c = bytes[i] as char;
                i += 1;
                if c == '\\' && i < bytes.len() && bytes[i] == b'"' {
                    i += 1;
                    token.push('"');
                } else if c == '"' {
                    break;
                } else {
                    token.push(c);
                }
            }
        } else {
            while i < bytes.len() && bytes[i] > b' ' {
                token.push(bytes[i] as char);
                i += 1;
            }
        }
        tokens.push(token);
    }
    tokens
}

/// `Q_strncpy(dst, token, sizeof dst)`: обрезка до `MAX_STRING-1` байт
/// (по границе char — C режет по байтам; для путей эквивалентно).
fn q_strncpy_movie(token: &str) -> String {
    let limit = MAX_STRING - 1;
    if token.len() <= limit {
        return token.to_string();
    }
    let mut end = limit;
    while end > 0 && !token.is_char_boundary(end) {
        end -= 1;
    }
    token[..end].to_string()
}

/// File-statics C + `clgame.ds.gammaTable` + function-static `last_frame`.
#[derive(Debug, Clone)]
pub struct CinematicPlayer {
    pub xres: i64, // C long
    pub yres: i64,
    pub video_duration: f32,
    pub cin_time: f32,
    pub cin_frame: i32,
    pub cin_audio: WavData,
    pub cin_state: Option<MovieSlot>,
    /// dedup: `clgame.ds.gammaTable[256]` (`client.h`/`ds`).
    pub gamma_table: [u8; 256],
    /// Function-static `last_frame` из `SCR_DrawCinematic` (init -1);
    /// в Play/Stop не сбрасывается — как в C.
    pub last_frame: i32,
}
impl Default for CinematicPlayer {
    fn default() -> Self {
        CinematicPlayer {
            xres: 0,
            yres: 0,
            video_duration: 0.0,
            cin_time: 0.0,
            cin_frame: 0,
            cin_audio: WavData::default(),
            cin_state: None,
            gamma_table: [0; 256],
            last_frame: -1,
        }
    }
}

impl CinematicPlayer {
    /// `SCR_RebuildGammaTable`: `bound(0.5, vid_gamma, 2.3)` + таблица.
    pub fn scr_rebuild_gamma_table<H: CinematicHost>(&mut self, host: &H) {
        rebuild_gamma_table(&mut self.gamma_table, host.vid_gamma());
    }

    /// `SCR_NextMovie`. Порядок как в C: стоп звуки/кинематографик —
    /// безусловно; `movienum==-1` —false без изменений; пустой слот или
    /// `movienum==MAX_MOVIES` — `movienum=-1`, false (в C второе условие
    /// читает `movies[MAX_MOVIES]` за границей — здесь индексно-безопасно,
    /// наблюдаемый результат тот же). Иначе вставка `movie %s full\n`,
    /// `movienum++`, true.
    pub fn scr_next_movie<H: CinematicHost, A: AviCodec>(
        &mut self,
        cls: &mut ClsState,
        host: &mut H,
        avi: &mut A,
    ) -> bool {
        host.stop_all_sounds();
        self.scr_stop_cinematic(cls, host, avi);

        if cls.movienum == -1 {
            return false; // don't play movies
        }
        let idx = cls.movienum;
        if idx < 0 || idx as usize >= MAX_MOVIES || cls.movies[idx as usize].is_empty() {
            cls.movienum = -1;
            return false;
        }
        let cmd = format!("movie {} full\n", cls.movies[idx as usize]);
        host.insert_text(&cmd);
        cls.movienum += 1;
        true
    }

    /// `SCR_CheckStartupVids` (гейт -nointro/developer/demonum, создание
    /// файла при отсутствии, заполнение `cls.movies`, запуск первого).
    /// При непрогружаемом файле — ранний `return`, `movienum` не трогается.
    /// `c` растёт после записи; `++c > MAX_MOVIES-1` — warning+break
    /// (8-й токен записывается, предупреждение всё равно печатается).
    pub fn scr_check_startup_vids<H: CinematicHost, A: AviCodec, F: ByteSource>(
        &mut self,
        cls: &mut ClsState,
        host: &mut H,
        avi: &mut A,
        fs: &mut F,
    ) {
        if host.check_parm("-nointro") || host.developer() >= 2 || cls.demonum != -1 {
            // don't run movies where we in developer-mode
            cls.movienum = -1;
            return;
        }

        if !fs.file_exists(STARTUP_VIDS_PATH) {
            scr_create_startup_vids(fs);
        }

        let Some(bytes) = fs.load_file(STARTUP_VIDS_PATH) else {
            return; // something bad happens (movienum не трогаем — как в C)
        };
        let text = String::from_utf8_lossy(&bytes);

        let mut c: i32 = 0;
        for token in com_parse_file_tokens(&text) {
            cls.movies[c as usize] = q_strncpy_movie(&token);
            c += 1;
            if c > MAX_MOVIES as i32 - 1 {
                let msg = format!(
                    "Host_StartMovies: max {} movies in StartupVids\n",
                    MAX_MOVIES
                );
                host.msg_dev_warn(&msg);
                break;
            }
        }

        // run cinematic
        if !host.sv_active() && cls.movienum != -1 && cls.state != ConnState::Cinematic {
            cls.movienum = 0;
            self.scr_next_movie(cls, host, avi);
        } else {
            cls.movienum = -1;
        }
    }

    /// `SCR_RunCinematic`: продвижение времени, финиш (`> duration+0.1`),
    /// ветка видимого UI (закрытие с полным сбросом состояния).
    pub fn scr_run_cinematic<H: CinematicHost, A: AviCodec>(
        &mut self,
        cls: &mut ClsState,
        host: &mut H,
        avi: &mut A,
    ) {
        if cls.state != ConnState::Cinematic {
            return;
        }
        if !avi.avi_is_active(self.cin_state) {
            return;
        }

        if host.ui_is_visible() {
            // user set +menu_ option to cmdline
            avi.avi_close_video(self.cin_state);
            cls.state = ConnState::Disconnected;
            cls.serveradr = NetAdr::default();
            host.set_key_dest(KEY_MENU);
            host.stop_streaming();
            cls.movienum = -1;
            self.cin_time = 0.0;
            return;
        }

        // advances cinematic time (ignores maxfps and host_framerate settings)
        self.cin_time += host.real_frametime();

        // stop the video after it finishes
        if self.cin_time > self.video_duration + 0.1 {
            self.scr_next_movie(cls, host, avi);
            return;
        }

        // read the next frame (C long -> int усечение)
        self.cin_frame = avi.avi_get_video_frame_number(self.cin_state, self.cin_time) as i32;
    }

    /// `SCR_DrawCinematic`: false — рендер не пропускать. Кадр тянется
    /// только при смене `cin_frame`; иначе `data=None, dirty=false`
    /// (C передаёт NULL + `redraw=false` и всё равно рисует).
    pub fn scr_draw_cinematic<H: CinematicHost, A: AviCodec>(
        &mut self,
        host: &mut H,
        avi: &mut A,
    ) -> bool {
        if !host.gl_initialized() || self.cin_time <= 0.0 {
            return false;
        }

        let mut frame: Option<Vec<u8>> = None;
        let mut redraw = false;
        if self.cin_frame != self.last_frame {
            frame = avi.avi_get_video_frame(self.cin_state, self.cin_frame as i64);
            self.last_frame = self.cin_frame;
            redraw = true;
        }

        host.draw_stretch_raw(
            0.0,
            0.0,
            host.scr_width(),
            host.scr_height(),
            self.xres as i32,
            self.yres as i32,
            frame.as_deref(),
            redraw,
        );
        true
    }

    /// `SCR_PlayCinematic(arg)`: пак без диска — отказ с ошибкой;
    /// неактивен после open или нет VideoInfo — close+false; есть аудио —
    /// стоп звуков + стриминг. `cin_frame` не сбрасывается (как в C).
    pub fn scr_play_cinematic<H: CinematicHost, A: AviCodec, F: ByteSource>(
        &mut self,
        cls: &mut ClsState,
        host: &mut H,
        avi: &mut A,
        fs: &F,
        arg: &str,
    ) -> bool {
        let fullpath = fs.disk_path(arg);

        if fs.file_exists(arg) && fullpath.is_none() {
            // В C здесь печатается неинициализированный `path` — берём `arg`.
            let msg = format!("Couldn't load {} from packfile. Please extract it\n", arg);
            host.msg_dev_error(&msg);
            return false;
        }

        avi.avi_open_video(self.cin_state, fullpath.as_deref(), true, true, false);
        if !avi.avi_is_active(self.cin_state) {
            avi.avi_close_video(self.cin_state);
            return false;
        }

        match avi.avi_get_video_info(self.cin_state) {
            Some((xres, yres, duration)) => {
                self.xres = xres;
                self.yres = yres;
                self.video_duration = duration;
            }
            None => {
                // couldn't open this at all
                avi.avi_close_video(self.cin_state);
                return false;
            }
        }

        if avi.avi_get_audio_info(self.cin_state, &mut self.cin_audio) {
            // begin streaming
            host.stop_all_sounds();
            host.start_streaming();
        }

        host.set_active_menu(false);
        self.scr_rebuild_gamma_table(host);

        cls.state = ConnState::Cinematic;
        self.cin_time = 0.0;
        true
    }

    /// `SCR_GetAudioChunk`: читает с `cin_audio.loopStart`, сдвигает его
    /// на фактически прочитанное (`fs_offset_t` -> int усечение как в C).
    pub fn scr_get_audio_chunk<A: AviCodec>(&mut self, avi: &mut A, rawdata: &mut [u8]) -> i32 {
        let r = avi.avi_get_audio_chunk(
            self.cin_state,
            rawdata,
            self.cin_audio.loop_start as i64,
            rawdata.len() as i64,
        );
        let r = r as i32;
        self.cin_audio.loop_start = self.cin_audio.loop_start.wrapping_add(r);
        r
    }

    /// `SCR_GetMovieInfo`: `&cin_audio`, только пока активен кодек.
    pub fn scr_get_movie_info<A: AviCodec>(&self, avi: &mut A) -> Option<&WavData> {
        if avi.avi_is_active(self.cin_state) {
            Some(&self.cin_audio)
        } else {
            None
        }
    }

    /// `SCR_StopCinematic` (гейт по состоянию; `movienum` не трогает).
    pub fn scr_stop_cinematic<H: CinematicHost, A: AviCodec>(
        &mut self,
        cls: &mut ClsState,
        host: &mut H,
        avi: &mut A,
    ) {
        if cls.state != ConnState::Cinematic {
            return;
        }

        avi.avi_close_video(self.cin_state);
        host.stop_streaming();
        self.cin_time = 0.0;

        cls.state = ConnState::Disconnected;
        cls.serveradr = NetAdr::default();
        host.set_active_menu(true);
    }

    /// `SCR_InitCinematic`: инициализация кодека (результат игнорируется,
    /// как в C), захват слота `CIN_MAIN`, перестройка гаммы.
    pub fn scr_init_cinematic<H: CinematicHost, A: AviCodec>(&mut self, host: &H, avi: &mut A) {
        let _ = avi.avi_initialize(); // AVI_Initailize (sic)
        self.cin_state = Some(avi.avi_get_state(CIN_MAIN));
        self.scr_rebuild_gamma_table(host);
    }
}

/// `SCR_CreateStartupVids`: стандарт/backstop — `media/sierra.avi`,
/// `media/valve.avi`; при неудачном открытии просто выход.
pub fn scr_create_startup_vids<F: ByteSource>(fs: &mut F) {
    let _ = fs.write_text_file(STARTUP_VIDS_PATH, STARTUP_VIDS_DEFAULT);
}

/// `SCR_FreeCinematic`: закрывает сначала `CIN_LOGO`, потом `CIN_MAIN`,
/// затем `AVI_Shutdown`. В C локальный `cin_state` затеняет глобал —
/// глобальный слот плеера здесь сознательно не трогаем (квирк сохранён).
pub fn scr_free_cinematic<A: AviCodec>(avi: &mut A) {
    let slot = avi.avi_get_state(CIN_LOGO);
    avi.avi_close_video(Some(slot));

    let slot = avi.avi_get_state(CIN_MAIN);
    avi.avi_close_video(Some(slot));

    avi.avi_shutdown();
}
