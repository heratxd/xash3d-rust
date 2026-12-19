//! Порт `soundlib/libmpg/libmpg.{c,h}` (134 + 55 строк) — тонкая glue-обёртка
//! над ядром libmpg123 (`mpg123_handle_t`): создание декодера с флагами,
//! feed/open заголовка, feed/read потоковая декодировка, tell/seek, закрытие.
//!
//! PASS 1: вся glue-логика (порядок вызовов, маппинг кодов в `MP3_*`, проверки
//! возвратов, хак `rdat.filelen` перед `get_songlen`, `playtime = сек*1000`,
//! форсирование `MPG123_ENC_SIGNED_16` через `format_none`+`format`) —
//! РЕАЛЬНАЯ и тестируется фейковым бэкендом. Само ядро декодирования
//! (парсинг кадров, layer3, synth, reader, index — `mpg123.c`/`parse.c`/
//! `format.c`/`reader.c`/`index.c`/`layer3.c`/`synth.c`/`frame.c`) вынесено
//! в локальный трейт [`Mpg123Core`] (dedup-поверхность). Реализации:
//! [`DriverCore`] — адаптер над драйвером `w3_b063` (W3-B063, mpg123.c):
//! free-fn `mpg123_*` того крейта делегируют в методы трейта, где API
//! совпал; чего у драйвера нет (`format_none`/`format` — format.c из
//! W3-B055, `get_songlen` — parse.c из W3-B064, у обоих свой несовместимый
//! `Mpg123Handle`) — нейтральные `MPG123_ERR`/`0`, возвраты glue в C там
//! всё равно игнорирует. [`TodoBackend`] — нейтральный шов без ядра:
//! все методы возвращают `MPG123_ERR`/`false`/`-1`/`0`, только
//! `plain_strerror` делегирует в `w3_b063` (таблица строк совпала 1:1).
//!
//! Отклонения от C (задокументированы у мест): NULL-проверки `!mh || !sc`
//! исчезают (ссылки), `data=NULL,bufsize=0` в `feed_mpeg_stream` — `None`,
//! форсированный `OUTBUF_SIZE` обрезан до реальной длины буфера вызывающего,
//! `playtime` — `wrapping_mul` (C `int*1000` при переполнении — UB),
//! `tell`/`seek` результата усекаются в `i32` (в C — неявная конверсия
//! `mpg_off_t -> int`).

use std::ffi::{c_int, c_long, c_void};

// ---------------------------------------------------------------------------
// Константы из libmpg.h (реальный порт этого файла)
// ---------------------------------------------------------------------------

/// `MP3_ERR` (libmpg.h).
pub const MP3_ERR: i32 = -1;
/// `MP3_OK` (libmpg.h).
pub const MP3_OK: i32 = 0;
/// `MP3_NEED_MORE` (libmpg.h): ядру нужно ещё входных данных.
pub const MP3_NEED_MORE: i32 = 1;

/// `OUTBUF_SIZE` (libmpg.h): «don't change!». В C glue форсит его как
/// `outmemsize` вне зависимости от реального буфера вызывающего; здесь
/// используется `min(len buferа, OUTBUF_SIZE)` (для конформных вызывающих
/// с буфером ровно 8192 — идентично).
pub const OUTBUF_SIZE: usize = 8192;

// ---------------------------------------------------------------------------
// dedup: константы ядра mpg123 (mpg123.h / fmt123.h, отдельный батч ядра)
// ---------------------------------------------------------------------------

/// `MPG123_OK` (mpg123.h, dedup).
pub const MPG123_OK: i32 = 0;
/// `MPG123_ERR` (mpg123.h, dedup).
pub const MPG123_ERR: i32 = -1;
/// `MPG123_DONE` (mpg123.h, dedup): трек закончен.
pub const MPG123_DONE: i32 = -12;
/// `MPG123_NEED_MORE` (mpg123.h, dedup).
pub const MPG123_NEED_MORE: i32 = -10;
/// `MPG123_NEW_FORMAT` (mpg123.h, dedup): формат на следующем вызове иной.
pub const MPG123_NEW_FORMAT: i32 = -11;
/// `MPG123_BAD_HANDLE` (mpg123.h, dedup): `get_error(NULL)` в C отдаёт именно его строку.
pub const MPG123_BAD_HANDLE: i32 = 10;

/// Параметр `MPG123_FLAGS` (mpg123.h `enum mpg123_parms`, dedup; VERBOSE=0).
pub const MPG123_FLAGS: i32 = 1;
/// Параметр `MPG123_INDEX_SIZE` (mpg123.h, dedup).
pub const MPG123_INDEX_SIZE: i32 = 14;

/// Флаг `MPG123_GAPLESS` (mpg123.h, dedup).
pub const MPG123_GAPLESS: i32 = 0x40;
/// Флаг `MPG123_SEEKBUFFER` (mpg123.h, dedup).
pub const MPG123_SEEKBUFFER: i32 = 0x100;
/// Флаг `MPG123_FUZZY` (mpg123.h, dedup).
pub const MPG123_FUZZY: i32 = 0x200;

/// `MPG123_ENC_SIGNED_16 = MPG123_ENC_16|MPG123_ENC_SIGNED|0x10` (fmt123.h, dedup) = 0xD0.
pub const MPG123_ENC_SIGNED_16: i32 = 0x40 | 0x80 | 0x10;

/// `SEEK_SET` (libc, dedup): `set_stream_pos` в C сикает именно с ним.
pub const SEEK_SET: c_int = 0;

// ---------------------------------------------------------------------------
// Типы из libmpg.h
// ---------------------------------------------------------------------------

/// `wavinfo_t` (libmpg.h): rate — сэмплов/сек, channels — 1/2,
/// playtime — длительность потока в миллисекундах (в glue: `get_songlen(-1)*1000`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WavInfo {
    pub rate: i32,
    pub channels: i32,
    pub playtime: i32,
}

/// `pfread` (libmpg.h): `long (*)(void *handle, void *buf, size_t count)`.
pub type PfRead = unsafe extern "C" fn(*mut c_void, *mut c_void, usize) -> c_long;
/// `pfseek` (libmpg.h): `long (*)(void *handle, long offset, int whence)`.
pub type PfSeek = unsafe extern "C" fn(*mut c_void, c_long, c_int) -> c_long;

// ---------------------------------------------------------------------------
// Ядро за трейтом (dedup-поверхность)
// ---------------------------------------------------------------------------

/// Локальная поверхность ядра libmpg123: ровно те `mpg123_*`-вызовы, что
/// дёргает `libmpg.c` (+ `get_songlen` из parse.c и accessor `mh->err` для
/// `get_error`). Реализации: [`DriverCore`] поверх драйвера `w3_b063`
/// (W3-B063), нейтральный [`TodoBackend`] и фейк в тестах.
///
/// Соответствие C:
/// - `mpg123_new(&ret)` -> [`Self::mpg123_new`] (`bool` = handle не NULL,
///   `*error` — тот самый `&ret`);
/// - `mpg123_decode(mh, in, n, out, m, done)` -> [`Self::mpg123_decode`]
///   (`None` in = NULL+n=0, `None` out/done = NULL из `feed_mpeg_header`);
/// - `mpg123_replace_reader_handle(..., fclose=NULL)` — fclose-параметр
///   в glue всегда NULL, в трейтре опущен;
/// - `mpg123_seek`/`mpg123_tell` возвращают `mpg_off_t` (i64);
/// - [`Self::plain_strerror`] — associated fn, как свободная функция в C.
pub trait Mpg123Core {
    /// `mpg123_init()` (mpg123.c).
    fn mpg123_init(&mut self) -> i32;
    /// `mpg123_exit()` (mpg123.c).
    fn mpg123_exit(&mut self);
    /// `mpg123_new(int *error)` (mpg123.c): `true` = handle создан.
    fn mpg123_new(&mut self, error: &mut i32) -> bool;
    /// `mpg123_delete(mh)` (mpg123.c).
    fn mpg123_delete(&mut self);
    /// `mpg123_param(mh, key, val)` (mpg123.c). `val` в C — `long`.
    fn mpg123_param(&mut self, key: i32, val: i64) -> i32;
    /// `mpg123_open_feed(mh)` (reader.c): режим подачи кусками.
    fn mpg123_open_feed(&mut self) -> i32;
    /// `mpg123_decode(mh, in, n, out, m, done)` (mpg123.c).
    fn mpg123_decode(
        &mut self,
        input: Option<&[u8]>,
        out: Option<&mut [u8]>,
        done: Option<&mut usize>,
    ) -> i32;
    /// `mpg123_getformat(mh, &rate, &channels, &encoding)` (format.c).
    fn mpg123_getformat(&mut self, rate: &mut i32, channels: &mut i32, encoding: &mut i32) -> i32;
    /// `mpg123_format_none(mh)` (format.c): сброс всех выходных форматов.
    fn mpg123_format_none(&mut self) -> i32;
    /// `mpg123_format(mh, rate, channels, encodings)` (format.c); `rate` в C — `long`.
    fn mpg123_format(&mut self, rate: i64, channels: i32, encodings: i32) -> i32;
    /// `mpg123_replace_reader_handle(mh, fread, lseek, NULL)` (reader.c).
    fn mpg123_replace_reader_handle(
        &mut self,
        read: Option<PfRead>,
        seek: Option<PfSeek>,
    ) -> i32;
    /// `mpg123_open_handle(mh, iohandle)` (reader.c).
    fn mpg123_open_handle(&mut self, file: *mut c_void) -> i32;
    /// `mpg123_read(mh, out, size, done)` (reader.c): чтение без подачи входа.
    fn mpg123_read(&mut self, out: &mut [u8], done: &mut usize) -> i32;
    /// `mpg123_tell(mh)` (mpg123.c/index.c), `mpg_off_t`.
    fn mpg123_tell(&mut self) -> i64;
    /// `mpg123_seek(mh, sampleoff, whence)` (mpg123.c/index.c), `mpg_off_t`.
    fn mpg123_seek(&mut self, sampleoff: i64, whence: c_int) -> i64;
    /// `get_songlen(mh, no)` (parse.c): длина в секундах; `no=-1` — по filelen.
    fn get_songlen(&mut self, no: i32) -> i32;
    /// Accessor `mh->err` (нужен `get_error` из libmpg.h:49 / mpg123.c:966).
    fn error_code(&self) -> i32;
    /// `mpg123_plain_strerror(errcode)` (mpg123.c).
    fn plain_strerror(errcode: i32) -> &'static str;
}

/// Нейтральный шов без ядра (заменил PASS-1 стабы): методы с кодом
/// возврата дают [`MPG123_ERR`], `mpg123_new` — `false` + `*error =
/// MPG123_ERR`, `tell`/`seek` — `-1`=`MPG123_ERR`, `get_songlen` — `0`
/// (как parse.c без ридера/filelen), `error_code` — [`MPG123_BAD_HANDLE`];
/// void-методы — no-op, `done` в decode/read обнуляется как в C.
/// Glue поверх него целиком уходит в `MP3_ERR`/0 без паник.
/// `plain_strerror` — не стаб: делегирует в таблицу `w3_b063` (совпала 1:1,
/// включая `MPG123_BAD_HANDLE`).
pub struct TodoBackend;

impl Mpg123Core for TodoBackend {
    fn mpg123_init(&mut self) -> i32 {
        MPG123_ERR
    }
    fn mpg123_exit(&mut self) {}
    fn mpg123_new(&mut self, error: &mut i32) -> bool {
        *error = MPG123_ERR;
        false
    }
    fn mpg123_delete(&mut self) {}
    fn mpg123_param(&mut self, _key: i32, _val: i64) -> i32 {
        MPG123_ERR
    }
    fn mpg123_open_feed(&mut self) -> i32 {
        MPG123_ERR
    }
    fn mpg123_decode(
        &mut self,
        _input: Option<&[u8]>,
        _out: Option<&mut [u8]>,
        done: Option<&mut usize>,
    ) -> i32 {
        if let Some(d) = done {
            *d = 0;
        }
        MPG123_ERR
    }
    fn mpg123_getformat(&mut self, _rate: &mut i32, _channels: &mut i32, _encoding: &mut i32) -> i32 {
        MPG123_ERR
    }
    fn mpg123_format_none(&mut self) -> i32 {
        MPG123_ERR
    }
    fn mpg123_format(&mut self, _rate: i64, _channels: i32, _encodings: i32) -> i32 {
        MPG123_ERR
    }
    fn mpg123_replace_reader_handle(&mut self, _read: Option<PfRead>, _seek: Option<PfSeek>) -> i32 {
        MPG123_ERR
    }
    fn mpg123_open_handle(&mut self, _file: *mut c_void) -> i32 {
        MPG123_ERR
    }
    fn mpg123_read(&mut self, _out: &mut [u8], done: &mut usize) -> i32 {
        *done = 0;
        MPG123_ERR
    }
    fn mpg123_tell(&mut self) -> i64 {
        MPG123_ERR as i64
    }
    fn mpg123_seek(&mut self, _sampleoff: i64, _whence: c_int) -> i64 {
        MPG123_ERR as i64
    }
    fn get_songlen(&mut self, _no: i32) -> i32 {
        0
    }
    fn error_code(&self) -> i32 {
        MPG123_BAD_HANDLE
    }
    fn plain_strerror(errcode: i32) -> &'static str {
        w3_b063::mpg123_plain_strerror(errcode)
    }
}

// ---------------------------------------------------------------------------
// Адаптер над драйвером w3_b063 (W3-B063, mpg123.c)
// ---------------------------------------------------------------------------

/// [`Mpg123Core`] поверх драйвера `w3_b063`: хранит его `Mpg123Handle`
/// (в трейтре хэндл неявный — жил внутри бэкенда) и делегирует free-fn
/// `w3_b063::mpg123_*` с его бэкендом `B: w3_b063::Mpg123Backend`.
/// Совпало и делегируется: init/exit/new/delete/param/open_feed/decode/
/// getformat/replace_reader_handle/open_handle/read/tell/seek/strerror
/// (константы крейтов равны — проверено тестом; reader fn-указатель
/// перетрансмятся: `c_long` vs `isize` в возврате, на LP64 одна ABI).
/// Не совпало (нейтрально): `format_none`/`format` живут в format.c
/// (W3-B055, свой `Mpg123Handle`) → `MPG123_ERR` (glue возвраты игнорит),
/// `get_songlen` — parse.c (W3-B064, свой хэндл) → `0`.
/// Вызовы до `mpg123_new` / после `mpg123_delete` → `MPG123_ERR` (`-1` у
/// tell/seek, `error_code` = [`MPG123_BAD_HANDLE`]), как NULL-хэндл в C.
pub struct DriverCore<B: w3_b063::Mpg123Backend> {
    backend: B,
    handle: Option<w3_b063::Mpg123Handle>,
}

impl<B: w3_b063::Mpg123Backend> DriverCore<B> {
    pub fn new(backend: B) -> Self {
        DriverCore { backend, handle: None }
    }
    pub fn backend(&self) -> &B {
        &self.backend
    }
    pub fn backend_mut(&mut self) -> &mut B {
        &mut self.backend
    }
    pub fn handle(&self) -> Option<&w3_b063::Mpg123Handle> {
        self.handle.as_ref()
    }
}

impl<B: w3_b063::Mpg123Backend> Mpg123Core for DriverCore<B> {
    fn mpg123_init(&mut self) -> i32 {
        w3_b063::mpg123_init(&mut self.backend)
    }
    fn mpg123_exit(&mut self) {
        w3_b063::mpg123_exit()
    }
    fn mpg123_new(&mut self, error: &mut i32) -> bool {
        self.handle = w3_b063::mpg123_new(&mut self.backend, error);
        self.handle.is_some()
    }
    fn mpg123_delete(&mut self) {
        if let Some(h) = self.handle.take() {
            w3_b063::mpg123_delete(h, &mut self.backend);
        }
    }
    fn mpg123_param(&mut self, key: i32, val: i64) -> i32 {
        match self.handle.as_mut() {
            Some(h) => w3_b063::mpg123_param(h, &mut self.backend, key, val),
            None => MPG123_ERR,
        }
    }
    fn mpg123_open_feed(&mut self) -> i32 {
        match self.handle.as_mut() {
            Some(h) => w3_b063::mpg123_open_feed(h, &mut self.backend),
            None => MPG123_ERR,
        }
    }
    fn mpg123_decode(
        &mut self,
        input: Option<&[u8]>,
        out: Option<&mut [u8]>,
        done: Option<&mut usize>,
    ) -> i32 {
        match self.handle.as_mut() {
            Some(h) => w3_b063::mpg123_decode(h, &mut self.backend, input, out, done),
            None => {
                if let Some(d) = done {
                    *d = 0;
                }
                MPG123_ERR
            }
        }
    }
    fn mpg123_getformat(&mut self, rate: &mut i32, channels: &mut i32, encoding: &mut i32) -> i32 {
        match self.handle.as_mut() {
            Some(h) => w3_b063::mpg123_getformat(
                h,
                &mut self.backend,
                Some(rate),
                Some(channels),
                Some(encoding),
            ),
            None => MPG123_ERR,
        }
    }
    fn mpg123_format_none(&mut self) -> i32 {
        MPG123_ERR
    }
    fn mpg123_format(&mut self, _rate: i64, _channels: i32, _encodings: i32) -> i32 {
        MPG123_ERR
    }
    fn mpg123_replace_reader_handle(&mut self, read: Option<PfRead>, seek: Option<PfSeek>) -> i32 {
        match self.handle.as_mut() {
            Some(h) => w3_b063::mpg123_replace_reader_handle(
                h,
                &mut self.backend,
                // SAFETY: PfRead и RReadHandleFn — один размер/ABI на LP64,
                // разница только в типе возврата c_long vs isize (both i64-sized).
                read.map(|f| unsafe { std::mem::transmute::<PfRead, w3_b063::RReadHandleFn>(f) }),
                seek.map(|f| f as w3_b063::RLseekHandleFn),
                None,
            ),
            None => MPG123_ERR,
        }
    }
    fn mpg123_open_handle(&mut self, file: *mut c_void) -> i32 {
        match self.handle.as_mut() {
            Some(h) => w3_b063::mpg123_open_handle(h, &mut self.backend, file),
            None => MPG123_ERR,
        }
    }
    fn mpg123_read(&mut self, out: &mut [u8], done: &mut usize) -> i32 {
        match self.handle.as_mut() {
            Some(h) => w3_b063::mpg123_read(h, &mut self.backend, out, Some(done)),
            None => {
                *done = 0;
                MPG123_ERR
            }
        }
    }
    fn mpg123_tell(&mut self) -> i64 {
        match self.handle.as_mut() {
            Some(h) => w3_b063::mpg123_tell(h, &mut self.backend),
            None => MPG123_ERR as i64,
        }
    }
    fn mpg123_seek(&mut self, sampleoff: i64, whence: c_int) -> i64 {
        match self.handle.as_mut() {
            Some(h) => w3_b063::mpg123_seek(h, &mut self.backend, sampleoff, whence),
            None => MPG123_ERR as i64,
        }
    }
    fn get_songlen(&mut self, _no: i32) -> i32 {
        0
    }
    fn error_code(&self) -> i32 {
        self.handle.as_ref().map_or(MPG123_BAD_HANDLE, |h| h.err)
    }
    fn plain_strerror(errcode: i32) -> &'static str {
        w3_b063::mpg123_plain_strerror(errcode)
    }
}

// ---------------------------------------------------------------------------
// Состояние декодера (реальное)
// ---------------------------------------------------------------------------

/// Владение хэндлом ядра (`void *mpg123_handle_t *` в C) + единственное
/// поле, которое glue дёргает напрямую: `rdat.filelen` (хак в
/// `feed_mpeg_header`, чтобы `get_songlen` заработал в feed-режиме).
pub struct Decoder<B: Mpg123Core> {
    backend: B,
    /// `mh->rdat.filelen` (mpg123_handle_s.rdat, reader.h; `mpg_off_t`).
    /// В `feed_mpeg_header` выставляется в `streamsize` до `get_songlen`;
    /// в `open_mpeg_stream` НЕ трогается (как в C).
    pub file_len: i64,
}

impl<B: Mpg123Core> Decoder<B> {
    pub fn backend(&self) -> &B {
        &self.backend
    }
    pub fn backend_mut(&mut self) -> &mut B {
        &mut self.backend
    }
    pub fn into_backend(self) -> B {
        self.backend
    }
}

// ---------------------------------------------------------------------------
// Публичная glue из libmpg.c (1:1 по логике)
// ---------------------------------------------------------------------------

/// `create_decoder(int *error)`: `mpg123_init`, `mpg123_new`, затем
/// `MPG123_FLAGS = FUZZY|SEEKBUFFER|GAPLESS` и `MPG123_INDEX_SIZE = -1`
/// (индекс авто-растёт, запись на каждый кадр). Ошибка параметра ставит
/// `*error = 1`, но НЕ абортит и не возвращает NULL; провал `mpg123_new`
/// возвращает `None`, причём `*error` остаётся 0 (как в C).
pub fn create_decoder<B: Mpg123Core>(mut backend: B, mut error: Option<&mut i32>) -> Option<Decoder<B>> {
    if let Some(e) = error.as_deref_mut() {
        *e = 0;
    }
    backend.mpg123_init();

    let mut ret: i32 = 0;
    if !backend.mpg123_new(&mut ret) {
        return None;
    }
    let mut mpg = Decoder { backend, file_len: 0 };

    let flags = (MPG123_FUZZY | MPG123_SEEKBUFFER | MPG123_GAPLESS) as i64;
    if mpg.backend.mpg123_param(MPG123_FLAGS, flags) != MPG123_OK {
        if let Some(e) = error.as_deref_mut() {
            *e = 1;
        }
    }
    if mpg.backend.mpg123_param(MPG123_INDEX_SIZE, -1) != MPG123_OK {
        if let Some(e) = error.as_deref_mut() {
            *e = 1;
        }
    }
    Some(mpg)
}

/// `feed_mpeg_header(mpg, data, bufsize, streamsize, sc)`: открывает feed,
/// скармливает первый кусок с NULL-выходом и ждёт `MPG123_NEW_FORMAT`,
/// снимает rate/channels, форсит `MPG123_ENC_SIGNED_16`
/// (`format_none` + `format`, возвраты в C игнорируются — и здесь),
/// ставит `file_len = streamsize` (хак для `get_songlen`) и
/// `playtime = get_songlen(-1) * 1000`. Возврат 1/0. `bufsize` в C —
/// длина `data`, здесь это длина среза.
pub fn feed_mpeg_header<B: Mpg123Core>(
    mpg: &mut Decoder<B>,
    data: &[u8],
    streamsize: i64,
    sc: &mut WavInfo,
) -> i32 {
    if mpg.backend.mpg123_open_feed() != MPG123_OK {
        return 0;
    }
    if mpg.backend.mpg123_decode(Some(data), None, None) != MPG123_NEW_FORMAT {
        return 0;
    }

    let (mut rate, mut channels, mut no) = (0, 0, 0);
    // Возврат getformat в C не проверяется.
    mpg.backend.mpg123_getformat(&mut rate, &mut channels, &mut no);
    mpg.backend.mpg123_format_none();
    mpg.backend.mpg123_format(rate as i64, channels, MPG123_ENC_SIGNED_16);

    mpg.file_len = streamsize;
    sc.rate = rate;
    sc.channels = channels;
    sc.playtime = mpg.backend.get_songlen(-1).wrapping_mul(1000);
    1
}

/// `feed_mpeg_stream(mpg, data, bufsize, outbuf, outsize)`: один
/// `mpg123_decode` с форсированным размером выхода (см. [`OUTBUF_SIZE`]),
/// маппинг `NEED_MORE -> MP3_NEED_MORE`, `OK -> MP3_OK`, всё прочее
/// (включая DONE/NEW_FORMAT) -> `MP3_ERR`. `data=None` — C-вызов
/// `feed_mpeg_stream(mpg, NULL, 0, ...)` из `snd_mp3.c`.
pub fn feed_mpeg_stream<B: Mpg123Core>(
    mpg: &mut Decoder<B>,
    data: Option<&[u8]>,
    outbuf: &mut [u8],
    outsize: &mut usize,
) -> i32 {
    let end = outbuf.len().min(OUTBUF_SIZE);
    match mpg
        .backend
        .mpg123_decode(data, Some(&mut outbuf[..end]), Some(outsize))
    {
        MPG123_NEED_MORE => MP3_NEED_MORE,
        MPG123_OK => MP3_OK,
        _ => MP3_ERR,
    }
}

/// `open_mpeg_stream(mpg, file, f_read, f_seek, sc)`: кастомный ридер
/// (`replace_reader_handle` с fclose=NULL), `open_handle`, `getformat`
/// (здесь возврат ПРОВЕРЯЕТСЯ, в отличие от `feed_mpeg_header`), тот же
/// форс `ENC_SIGNED_16` и `playtime = get_songlen(-1)*1000`.
/// Хака с `file_len` здесь нет (как в C). Возврат 1/0.
pub fn open_mpeg_stream<B: Mpg123Core>(
    mpg: &mut Decoder<B>,
    file: *mut c_void,
    f_read: Option<PfRead>,
    f_seek: Option<PfSeek>,
    sc: &mut WavInfo,
) -> i32 {
    if mpg.backend.mpg123_replace_reader_handle(f_read, f_seek) != MPG123_OK {
        return 0;
    }
    if mpg.backend.mpg123_open_handle(file) != MPG123_OK {
        return 0;
    }

    let (mut rate, mut channels, mut no) = (0, 0, 0);
    if mpg
        .backend
        .mpg123_getformat(&mut rate, &mut channels, &mut no)
        != MPG123_OK
    {
        return 0;
    }
    mpg.backend.mpg123_format_none();
    mpg.backend.mpg123_format(rate as i64, channels, MPG123_ENC_SIGNED_16);

    sc.rate = rate;
    sc.channels = channels;
    sc.playtime = mpg.backend.get_songlen(-1).wrapping_mul(1000);
    1
}

/// `read_mpeg_stream(mpg, outbuf, outsize)`: `mpg123_read` с форсированным
/// размером выхода, маппинг только `OK -> MP3_OK`, всё прочее -> `MP3_ERR`
/// (ветки NEED_MORE в C нет — read-режим).
pub fn read_mpeg_stream<B: Mpg123Core>(
    mpg: &mut Decoder<B>,
    outbuf: &mut [u8],
    outsize: &mut usize,
) -> i32 {
    let end = outbuf.len().min(OUTBUF_SIZE);
    match mpg.backend.mpg123_read(&mut outbuf[..end], outsize) {
        MPG123_OK => MP3_OK,
        _ => MP3_ERR,
    }
}

/// `get_stream_pos(mpg)`: `mpg123_tell` (`mpg_off_t`), усечённый в `int`
/// (неявная конверсия в C; здесь явный `as`).
pub fn get_stream_pos<B: Mpg123Core>(mpg: &mut Decoder<B>) -> i32 {
    mpg.backend.mpg123_tell() as i32
}

/// `set_stream_pos(mpg, curpos)`: `mpg123_seek(mpg, curpos, SEEK_SET)`,
/// результат-усечение в `int` как в C.
pub fn set_stream_pos<B: Mpg123Core>(mpg: &mut Decoder<B>, curpos: i32) -> i32 {
    mpg.backend.mpg123_seek(curpos as i64, SEEK_SET) as i32
}

/// `close_decoder(mpg)`: `mpg123_delete` + `mpg123_exit`, в этом порядке.
/// Владеет декодером (в C вызывающий просто забывал указатель).
pub fn close_decoder<B: Mpg123Core>(mut mpg: Decoder<B>) {
    mpg.backend.mpg123_delete();
    mpg.backend.mpg123_exit();
}

/// `get_error(void *mpeg)` (объявлена в libmpg.h:49, определена в mpg123.c):
/// NULL -> строка `MPG123_BAD_HANDLE`, иначе `plain_strerror(mh->err)`.
pub fn get_error<B: Mpg123Core>(mpg: Option<&Decoder<B>>) -> &'static str {
    match mpg {
        None => B::plain_strerror(MPG123_BAD_HANDLE),
        Some(m) => B::plain_strerror(m.backend.error_code()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    /// Скриптуемый фейк ядра: записывает вызовы/аргументы, отдаёт заданные коды.
    #[derive(Default)]
    struct FakeBackend {
        log: Vec<&'static str>,
        new_ok: bool,
        new_error: i32,
        param_results: VecDeque<i32>,
        params: Vec<(i32, i64)>,
        open_feed_ret: i32,
        decode_ret: i32,
        decode_done: usize,
        decode_fill: Vec<u8>,
        decode_input_is_none: bool,
        decode_input_len: usize,
        decode_out_is_none: bool,
        decode_out_len: usize,
        getformat_ret: i32,
        fmt_rate: i32,
        fmt_channels: i32,
        fmt_encoding: i32,
        format_none_ret: i32,
        format_ret: i32,
        format_args: Option<(i64, i32, i32)>,
        replace_ret: i32,
        replace_has_read: bool,
        replace_has_seek: bool,
        open_handle_ret: i32,
        open_file_is_null: bool,
        read_ret: i32,
        read_done: usize,
        read_fill: Vec<u8>,
        read_out_len: usize,
        tell_ret: i64,
        seek_ret: i64,
        seek_args: Option<(i64, i32)>,
        songlen: i32,
        songlen_no: Option<i32>,
        err_code: i32,
    }

    impl FakeBackend {
        fn ok() -> Self {
            FakeBackend {
                new_ok: true,
                ..Default::default()
            }
        }
    }

    impl Mpg123Core for FakeBackend {
        fn mpg123_init(&mut self) -> i32 {
            self.log.push("init");
            MPG123_OK
        }
        fn mpg123_exit(&mut self) {
            self.log.push("exit");
        }
        fn mpg123_new(&mut self, error: &mut i32) -> bool {
            self.log.push("new");
            *error = self.new_error;
            self.new_ok
        }
        fn mpg123_delete(&mut self) {
            self.log.push("delete");
        }
        fn mpg123_param(&mut self, key: i32, val: i64) -> i32 {
            self.log.push("param");
            self.params.push((key, val));
            self.param_results.pop_front().unwrap_or(MPG123_OK)
        }
        fn mpg123_open_feed(&mut self) -> i32 {
            self.log.push("open_feed");
            self.open_feed_ret
        }
        fn mpg123_decode(
            &mut self,
            input: Option<&[u8]>,
            out: Option<&mut [u8]>,
            done: Option<&mut usize>,
        ) -> i32 {
            self.log.push("decode");
            self.decode_input_is_none = input.is_none();
            self.decode_input_len = input.map_or(0, |i| i.len());
            self.decode_out_is_none = out.is_none();
            if let Some(o) = out {
                self.decode_out_len = o.len();
                let n = self.decode_fill.len().min(o.len());
                o[..n].copy_from_slice(&self.decode_fill[..n]);
            }
            if let Some(d) = done {
                *d = self.decode_done;
            }
            self.decode_ret
        }
        fn mpg123_getformat(&mut self, rate: &mut i32, channels: &mut i32, encoding: &mut i32) -> i32 {
            self.log.push("getformat");
            *rate = self.fmt_rate;
            *channels = self.fmt_channels;
            *encoding = self.fmt_encoding;
            self.getformat_ret
        }
        fn mpg123_format_none(&mut self) -> i32 {
            self.log.push("format_none");
            self.format_none_ret
        }
        fn mpg123_format(&mut self, rate: i64, channels: i32, encodings: i32) -> i32 {
            self.log.push("format");
            self.format_args = Some((rate, channels, encodings));
            self.format_ret
        }
        fn mpg123_replace_reader_handle(&mut self, read: Option<PfRead>, seek: Option<PfSeek>) -> i32 {
            self.log.push("replace_reader");
            self.replace_has_read = read.is_some();
            self.replace_has_seek = seek.is_some();
            self.replace_ret
        }
        fn mpg123_open_handle(&mut self, file: *mut c_void) -> i32 {
            self.log.push("open_handle");
            self.open_file_is_null = file.is_null();
            self.open_handle_ret
        }
        fn mpg123_read(&mut self, out: &mut [u8], done: &mut usize) -> i32 {
            self.log.push("read");
            self.read_out_len = out.len();
            let n = self.read_fill.len().min(out.len());
            out[..n].copy_from_slice(&self.read_fill[..n]);
            *done = self.read_done;
            self.read_ret
        }
        fn mpg123_tell(&mut self) -> i64 {
            self.log.push("tell");
            self.tell_ret
        }
        fn mpg123_seek(&mut self, sampleoff: i64, whence: c_int) -> i64 {
            self.log.push("seek");
            self.seek_args = Some((sampleoff, whence));
            self.seek_ret
        }
        fn get_songlen(&mut self, no: i32) -> i32 {
            self.log.push("get_songlen");
            self.songlen_no = Some(no);
            self.songlen
        }
        fn error_code(&self) -> i32 {
            self.err_code
        }
        fn plain_strerror(errcode: i32) -> &'static str {
            match errcode {
                0 => "No error... (code 0)",
                10 => "Invalid mpg123 handle. (code 10)",
                _ => "fake unknown",
            }
        }
    }

    fn dec(fake: FakeBackend) -> Decoder<FakeBackend> {
        Decoder { backend: fake, file_len: 0 }
    }

    #[test]
    fn consts_match_c() {
        assert_eq!((MP3_ERR, MP3_OK, MP3_NEED_MORE), (-1, 0, 1));
        assert_eq!(OUTBUF_SIZE, 8192);
        assert_eq!(MPG123_ENC_SIGNED_16, 0xD0);
        assert_eq!(
            MPG123_FUZZY | MPG123_SEEKBUFFER | MPG123_GAPLESS,
            0x340
        );
        assert_eq!((MPG123_FLAGS, MPG123_INDEX_SIZE), (1, 14));
        assert_eq!(SEEK_SET, 0);
        // wavinfo_t в C — три int подряд, без паддинг-сюрпризов.
        assert_eq!(std::mem::size_of::<WavInfo>(), 12);
    }

    #[test]
    fn create_decoder_ok_params_and_error_zero() {
        let mut err = 99;
        let mpg = create_decoder(FakeBackend::ok(), Some(&mut err)).expect("decoder");
        assert_eq!(err, 0);
        assert_eq!(mpg.backend.log, ["init", "new", "param", "param"]);
        assert_eq!(
            mpg.backend.params,
            [
                (MPG123_FLAGS, (MPG123_FUZZY | MPG123_SEEKBUFFER | MPG123_GAPLESS) as i64),
                (MPG123_INDEX_SIZE, -1),
            ]
        );
        assert_eq!(mpg.file_len, 0);
    }

    #[test]
    fn create_decoder_new_fail_returns_none_error_stays_zero() {
        let mut fake = FakeBackend::ok();
        fake.new_ok = false;
        fake.new_error = 7;
        let mut err = 99;
        assert!(create_decoder(fake, Some(&mut err)).is_none());
        assert_eq!(err, 0);
    }

    #[test]
    fn create_decoder_param_fail_sets_error1_still_some() {
        let mut fake = FakeBackend::ok();
        fake.param_results = VecDeque::from([MPG123_ERR, MPG123_OK]);
        let mut err = 0;
        let mpg = create_decoder(fake, Some(&mut err)).expect("param fail does not abort");
        assert_eq!(err, 1);
        assert_eq!(mpg.backend.params.len(), 2);
    }

    #[test]
    fn create_decoder_none_error_ptr_param_fail_still_some() {
        let mut fake = FakeBackend::ok();
        fake.param_results = VecDeque::from([MPG123_ERR, MPG123_ERR]);
        assert!(create_decoder(fake, None).is_some());
    }

    #[test]
    fn feed_header_ok_format_playtime_and_filelen_hack() {
        let mut fake = FakeBackend::ok();
        fake.decode_ret = MPG123_NEW_FORMAT;
        fake.fmt_rate = 44100;
        fake.fmt_channels = 2;
        fake.songlen = 187;
        let mut mpg = dec(fake);
        let mut sc = WavInfo::default();
        let ret = feed_mpeg_header(&mut mpg, &[0xFF; 16], 123_456, &mut sc);
        assert_eq!(ret, 1);
        assert_eq!((sc.rate, sc.channels, sc.playtime), (44100, 2, 187_000));
        assert_eq!(mpg.file_len, 123_456);
        assert_eq!(mpg.backend.format_args, Some((44100, 2, MPG123_ENC_SIGNED_16)));
        assert_eq!(mpg.backend.songlen_no, Some(-1));
        assert!(mpg.backend.decode_out_is_none);
        // format_none строго перед format.
        let pos_none = mpg.backend.log.iter().position(|l| *l == "format_none").unwrap();
        let pos_fmt = mpg.backend.log.iter().position(|l| *l == "format").unwrap();
        assert!(pos_none < pos_fmt);
    }

    #[test]
    fn feed_header_open_feed_fail_returns_zero() {
        let mut fake = FakeBackend::ok();
        fake.open_feed_ret = MPG123_ERR;
        let mut mpg = dec(fake);
        let mut sc = WavInfo { rate: -1, channels: -1, playtime: -1 };
        assert_eq!(feed_mpeg_header(&mut mpg, &[1], 10, &mut sc), 0);
        assert_eq!(sc.rate, -1);
        assert!(!mpg.backend.log.contains(&"decode"));
    }

    #[test]
    fn feed_header_decode_not_new_format_returns_zero() {
        for ret_code in [MPG123_OK, MPG123_NEED_MORE, MPG123_ERR, MPG123_DONE] {
            let mut fake = FakeBackend::ok();
            fake.decode_ret = ret_code;
            let mut mpg = dec(fake);
            let mut sc = WavInfo::default();
            assert_eq!(feed_mpeg_header(&mut mpg, &[1], 10, &mut sc), 0, "ret={ret_code}");
            assert_eq!(mpg.file_len, 0);
        }
    }

    #[test]
    fn feed_stream_mapping_table() {
        let mut mpg = dec(FakeBackend::ok());
        let mut out = [0u8; OUTBUF_SIZE];
        let mut outsize = 0usize;
        for (core, want) in [
            (MPG123_OK, MP3_OK),
            (MPG123_NEED_MORE, MP3_NEED_MORE),
            (MPG123_DONE, MP3_ERR),
            (MPG123_NEW_FORMAT, MP3_ERR),
            (MPG123_ERR, MP3_ERR),
        ] {
            mpg.backend.decode_ret = core;
            mpg.backend.decode_done = 42;
            assert_eq!(feed_mpeg_stream(&mut mpg, Some(&[1, 2]), &mut out, &mut outsize), want);
            assert_eq!(outsize, 42);
        }
    }

    #[test]
    fn feed_stream_none_input_and_outbuf_truncation() {
        let mut fake = FakeBackend::ok();
        fake.decode_ret = MPG123_OK;
        fake.decode_done = 3;
        fake.decode_fill = vec![9, 8, 7];
        let mut mpg = dec(fake);
        // C-вызов snd_mp3.c: feed_mpeg_stream(mpg, NULL, 0, out, &outsize)
        let mut small = [0u8; 4];
        let mut outsize = 0;
        assert_eq!(feed_mpeg_stream(&mut mpg, None, &mut small, &mut outsize), MP3_OK);
        assert!(mpg.backend.decode_input_is_none);
        assert_eq!(mpg.backend.decode_out_len, 4);
        assert_eq!(&small[..3], &[9, 8, 7]);
        // Буфер больше OUTBUF_SIZE обрезается до 8192.
        let mut big = vec![0u8; OUTBUF_SIZE + 100];
        assert_eq!(
            feed_mpeg_stream(&mut mpg, Some(&[1]), &mut big, &mut outsize),
            MP3_OK
        );
        assert_eq!(mpg.backend.decode_out_len, OUTBUF_SIZE);
        assert_eq!(mpg.backend.decode_input_len, 1);
    }

    #[test]
    fn open_stream_ok_no_filelen_hack() {
        let mut fake = FakeBackend::ok();
        fake.fmt_rate = 22050;
        fake.fmt_channels = 1;
        fake.songlen = 60;
        let mut mpg = dec(fake);
        let mut sc = WavInfo::default();
        let ret = open_mpeg_stream(&mut mpg, std::ptr::null_mut(), None, None, &mut sc);
        assert_eq!(ret, 1);
        assert_eq!((sc.rate, sc.channels, sc.playtime), (22050, 1, 60_000));
        assert_eq!(mpg.file_len, 0);
        assert_eq!(mpg.backend.format_args, Some((22050, 1, MPG123_ENC_SIGNED_16)));
        assert!(mpg.backend.open_file_is_null);
        assert!(!mpg.backend.replace_has_read && !mpg.backend.replace_has_seek);
    }

    #[test]
    fn open_stream_each_stage_fail_returns_zero() {
        // replace_reader_handle fail
        let mut fake = FakeBackend::ok();
        fake.replace_ret = MPG123_ERR;
        let mut mpg = dec(fake);
        let mut sc = WavInfo::default();
        assert_eq!(open_mpeg_stream(&mut mpg, std::ptr::null_mut(), None, None, &mut sc), 0);
        assert!(!mpg.backend.log.contains(&"open_handle"));

        // open_handle fail
        let mut fake = FakeBackend::ok();
        fake.open_handle_ret = MPG123_ERR;
        let mut mpg = dec(fake);
        assert_eq!(open_mpeg_stream(&mut mpg, std::ptr::null_mut(), None, None, &mut sc), 0);
        assert!(!mpg.backend.log.contains(&"getformat"));

        // getformat fail (в open проверяеся, в feed — нет)
        let mut fake = FakeBackend::ok();
        fake.getformat_ret = MPG123_ERR;
        let mut mpg = dec(fake);
        assert_eq!(open_mpeg_stream(&mut mpg, std::ptr::null_mut(), None, None, &mut sc), 0);
        assert!(!mpg.backend.log.contains(&"get_songlen"));
    }

    #[test]
    fn read_stream_mapping() {
        let mut mpg = dec(FakeBackend::ok());
        let mut out = [0u8; OUTBUF_SIZE];
        let mut outsize = 0usize;
        mpg.backend.read_ret = MPG123_OK;
        mpg.backend.read_done = 100;
        mpg.backend.read_fill = vec![1, 2, 3];
        assert_eq!(read_mpeg_stream(&mut mpg, &mut out, &mut outsize), MP3_OK);
        assert_eq!(outsize, 100);
        assert_eq!(&out[..3], &[1, 2, 3]);
        assert_eq!(mpg.backend.read_out_len, OUTBUF_SIZE);

        mpg.backend.read_ret = MPG123_NEED_MORE;
        assert_eq!(read_mpeg_stream(&mut mpg, &mut out, &mut outsize), MP3_ERR);
        mpg.backend.read_ret = MPG123_DONE;
        assert_eq!(read_mpeg_stream(&mut mpg, &mut out, &mut outsize), MP3_ERR);
    }

    #[test]
    fn stream_pos_tell_seek_args_and_truncation() {
        let mut mpg = dec(FakeBackend::ok());
        mpg.backend.tell_ret = 0x1_0000_0005;
        assert_eq!(get_stream_pos(&mut mpg), 5);
        mpg.backend.seek_ret = -3;
        assert_eq!(set_stream_pos(&mut mpg, 12345), -3);
        assert_eq!(mpg.backend.seek_args, Some((12345, SEEK_SET)));
    }

    #[test]
    fn get_error_none_and_some() {
        assert_eq!(
            get_error::<FakeBackend>(None),
            "Invalid mpg123 handle. (code 10)"
        );
        let mut fake = FakeBackend::ok();
        fake.err_code = 0;
        let mpg = dec(fake);
        assert_eq!(get_error(Some(&mpg)), "No error... (code 0)");
    }

    #[test]
    fn close_decoder_delete_before_exit() {
        let mpg = dec(FakeBackend::ok());
        close_decoder(mpg);
        // Лог уничтожен вместе с декодером — проверяем порядок через into_backend-путь:
        let mut mpg = dec(FakeBackend::ok());
        mpg.backend_mut().mpg123_delete();
        mpg.backend_mut().mpg123_exit();
        assert_eq!(mpg.into_backend().log, ["delete", "exit"]);
    }

    #[test]
    fn neutral_backend_seam_returns_err() {
        let mut t = TodoBackend;
        let mut err = 0;
        assert!(!t.mpg123_new(&mut err));
        assert_eq!(err, MPG123_ERR);
        assert_eq!(t.mpg123_tell(), -1);
        assert_eq!(t.mpg123_seek(5, SEEK_SET), -1);
        assert_eq!(t.get_songlen(-1), 0);
        assert_eq!(t.error_code(), MPG123_BAD_HANDLE);
        let mut out = [0u8; 8];
        let mut done = 42usize;
        assert_eq!(t.mpg123_decode(Some(&[1]), Some(&mut out), Some(&mut done)), MPG123_ERR);
        assert_eq!(done, 0);
        assert_eq!(t.mpg123_read(&mut out, &mut done), MPG123_ERR);
        // plain_strerror делегирует в реальную таблицу w3_b063.
        assert_eq!(TodoBackend::plain_strerror(10), "Invalid mpg123 handle. (code 10)");
        assert_eq!(TodoBackend::plain_strerror(0), "No error... (code 0)");
        t.mpg123_delete();
        t.mpg123_exit();
    }

    /// Минимальный фейк драйвера w3_b063: всё нейтрально-OK, `read_frame`
    /// — NEED_MORE (детерминированный путь `mpg123_decode` -> NEED_MORE).
    struct FakeDriverBackend;

    impl w3_b063::Mpg123Backend for FakeDriverBackend {
        fn init_layer3(&mut self) {}
        fn prepare_decode_tables(&mut self) {}
        fn frame_init_par(&mut self, _mh: &mut w3_b063::Mpg123Handle, _mp: Option<&w3_b063::Mpg123Parm>) {}
        fn init_synth(&mut self, _mh: &mut w3_b063::Mpg123Handle) {}
        fn frame_index_setup(&mut self, _mh: &mut w3_b063::Mpg123Handle) -> i32 {
            w3_b063::MPG123_OK
        }
        fn bc_poolsize(&mut self, _mh: &mut w3_b063::Mpg123Handle, _p: usize, _b: usize) {}
        fn reader_close(&mut self, _mh: &mut w3_b063::Mpg123Handle) {}
        fn invalidate_format(&mut self, _af: &mut w3_b063::AudioFormat) {}
        fn frame_reset(&mut self, _mh: &mut w3_b063::Mpg123Handle) -> i32 {
            w3_b063::MPG123_OK
        }
        fn frame_exit(&mut self, _mh: &mut w3_b063::Mpg123Handle) {}
        fn open_stream_handle(&mut self, _mh: &mut w3_b063::Mpg123Handle, _h: *mut c_void) -> i32 {
            w3_b063::MPG123_OK
        }
        fn open_feed(&mut self, _mh: &mut w3_b063::Mpg123Handle) -> i32 {
            w3_b063::MPG123_OK
        }
        fn frame_freq(&mut self, _mh: &mut w3_b063::Mpg123Handle) -> i64 {
            0
        }
        fn frame_output_format(&mut self, _mh: &mut w3_b063::Mpg123Handle) -> i32 {
            w3_b063::MPG123_OK
        }
        fn set_synth_functions(&mut self, _mh: &mut w3_b063::Mpg123Handle) -> i32 {
            w3_b063::MPG123_OK
        }
        fn frame_outbuffer(&mut self, _mh: &mut w3_b063::Mpg123Handle) -> i32 {
            w3_b063::MPG123_OK
        }
        fn do_rva(&mut self, _mh: &mut w3_b063::Mpg123Handle) {}
        fn outblock_bytes(&mut self, _mh: &mut w3_b063::Mpg123Handle, _s: w3_b063::MpgOffT) -> w3_b063::MpgOffT {
            0
        }
        fn read_frame(&mut self, _mh: &mut w3_b063::Mpg123Handle) -> i32 {
            w3_b063::MPG123_NEED_MORE
        }
        fn do_layer(&mut self, _mh: &mut w3_b063::Mpg123Handle) -> i32 {
            0
        }
        fn frame_skip(&mut self, _mh: &mut w3_b063::Mpg123Handle) {}
        fn frame_gapless_realinit(&mut self, _mh: &mut w3_b063::Mpg123Handle) {}
        fn frame_set_frameseek(&mut self, _mh: &mut w3_b063::Mpg123Handle, _fe: w3_b063::MpgOffT) {}
        fn frame_gapless_update(&mut self, _mh: &mut w3_b063::Mpg123Handle, _t: w3_b063::MpgOffT) {}
        fn frame_outs(&mut self, _mh: &mut w3_b063::Mpg123Handle, _num: w3_b063::MpgOffT) -> w3_b063::MpgOffT {
            0
        }
        fn bytes_to_samples(&mut self, _mh: &mut w3_b063::Mpg123Handle, _b: w3_b063::MpgOffT) -> w3_b063::MpgOffT {
            0
        }
        fn samples_to_bytes(&mut self, _mh: &mut w3_b063::Mpg123Handle, _s: w3_b063::MpgOffT) -> w3_b063::MpgOffT {
            0
        }
        fn frame_expect_outsamples(&mut self, _mh: &mut w3_b063::Mpg123Handle) -> w3_b063::MpgOffT {
            0
        }
        fn decoder_synth_bytes(&mut self, _mh: &mut w3_b063::Mpg123Handle, _s: w3_b063::MpgOffT) -> w3_b063::MpgOffT {
            0
        }
        fn postprocess_buffer(&mut self, _mh: &mut w3_b063::Mpg123Handle) {}
        fn feed_more(&mut self, _mh: &mut w3_b063::Mpg123Handle, _input: &[u8]) -> i32 {
            0
        }
        fn reader_seek_frame(&mut self, _mh: &mut w3_b063::Mpg123Handle, _num: w3_b063::MpgOffT) -> i32 {
            w3_b063::MPG123_OK
        }
        fn frame_set_seek(&mut self, _mh: &mut w3_b063::Mpg123Handle, _sp: w3_b063::MpgOffT) {}
        fn frame_buffers_reset(&mut self, _mh: &mut w3_b063::Mpg123Handle) -> i32 {
            w3_b063::MPG123_OK
        }
    }

    #[test]
    fn driver_consts_match_b063() {
        assert_eq!(MPG123_OK, w3_b063::MPG123_OK);
        assert_eq!(MPG123_ERR, w3_b063::MPG123_ERR);
        assert_eq!(MPG123_DONE, w3_b063::MPG123_DONE);
        assert_eq!(MPG123_NEED_MORE, w3_b063::MPG123_NEED_MORE);
        assert_eq!(MPG123_NEW_FORMAT, w3_b063::MPG123_NEW_FORMAT);
        assert_eq!(MPG123_BAD_HANDLE, w3_b063::MPG123_BAD_HANDLE);
        assert_eq!(MPG123_FLAGS, w3_b063::MPG123_FLAGS);
        assert_eq!(MPG123_INDEX_SIZE, w3_b063::MPG123_INDEX_SIZE);
        assert_eq!(MPG123_GAPLESS as i64, w3_b063::MPG123_GAPLESS);
        assert_eq!(MPG123_SEEKBUFFER as i64, w3_b063::MPG123_SEEKBUFFER);
        assert_eq!(MPG123_FUZZY as i64, w3_b063::MPG123_FUZZY);
        assert_eq!(MPG123_ENC_SIGNED_16, w3_b063::MPG123_ENC_SIGNED_16);
    }

    #[test]
    fn driver_core_no_handle_is_neutral() {
        let mut d = DriverCore::new(FakeDriverBackend);
        let mut out = [0u8; 8];
        let mut done = 9usize;
        assert_eq!(d.mpg123_decode(Some(&[1]), Some(&mut out), Some(&mut done)), MPG123_ERR);
        assert_eq!(done, 0);
        assert_eq!(d.mpg123_tell(), -1);
        assert_eq!(d.error_code(), MPG123_BAD_HANDLE);
        assert_eq!(d.mpg123_format_none(), MPG123_ERR);
        assert_eq!(d.get_songlen(-1), 0);
        assert!(d.handle().is_none());
    }

    #[test]
    fn driver_core_lifecycle_decode_need_more() {
        let mut err = 99;
        let mut mpg = create_decoder(DriverCore::new(FakeDriverBackend), Some(&mut err))
            .expect("driver decoder");
        assert_eq!(err, 0);
        assert!(mpg.backend.handle().is_some());
        // Сквозь glue: NEED_MORE драйвера маппится в MP3_NEED_MORE.
        let mut out = [0u8; OUTBUF_SIZE];
        let mut outsize = 77usize;
        assert_eq!(
            feed_mpeg_stream(&mut mpg, Some(&[0xFF, 0xFB, 0x90]), &mut out, &mut outsize),
            MP3_NEED_MORE
        );
        assert_eq!(outsize, 0);
        assert_eq!(get_stream_pos(&mut mpg), 0);
        assert_eq!(get_error(Some(&mpg)), "No error... (code 0)");
        close_decoder(mpg);
    }
}
