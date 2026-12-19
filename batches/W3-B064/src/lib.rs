//! Порт `xash3d/engine/common/soundlib/libmpg/parse.c` (1083 строки) —
//! компактный mpg123: парсинг заголовков MPEG audio, поиск/ресинк
//! фреймов, чтение фрейма (`read_frame`), Xing/LAME-тег, ID3v1/v2-скип.
//!
//! Реально перенесено (логика как в C):
//! - таблицы [`TABSEL_123`] (битрейты [lsf][layer][idx], idx=15 = неявный
//!   C-нулевой хвост) и [`FREQS`];
//! - `set_pointer`, `frame_bitrate`, `frame_freq`, `compute_bpf`
//!   (Layer I: `br*12000*4/(freq<<lsf)`; Layer II/III: `br*144000/...`),
//!   `mpg123_spf`, `mpg123_tpf` (bs = {0,384,1152,1152}), `get_songlen`;
//! - `head_check`/`head_compatible`/`header_mono`, `bit_read_long/short`,
//!   макрос `synchsafe_to_long`;
//! - `check_lame_tag` целиком: поиск Xing/Info по смещениям
//!   stereo/mono × MPEG1/2, флаги frames/bytes/TOC/quality, LAME-extra
//!   (версия → gain_offset 6 для <3.95, vbr-метод, ReplayGain 2×9 бит,
//!   ABR rate, encoder delay/padding 12 бит), `check_bytes_left`→хвост
//!   с переключением буфера (в C это `goto check_lame_tag_yes`);
//! - `do_readahead`, `halfspeed_prepare`/`halfspeed_do`,
//!   `guess_freeformat_framesize`, `decode_header` (поля заголовка,
//!   freeformat-гадание до 5 раз, framesize Layer III целочисленной
//!   арифметикой C, default→`PARSE_BAD` для lay 1/2 — как в C switch),
//!   `forget_head_shift`, `parse_new_id3` (включая C-особенность:
//!   footer при флаге 16 скипается длиной тега, а не 10 байтами),
//!   `handle_id3v2`, `skip_junk` (ID3v2, RIFF→`data`, мусор до лимита),
//!   `wetwork` (ID3v1 `TAG`, ресинк-цикл), `read_frame` целиком
//!   (goto-структура C → помеченные блоки `bad`/`read_again`/`init_resync`);
//! - Layer I/II математика, присутствующая в файле: таблицы битрейтов
//!   для lay 1/2, `compute_bpf` для lay 1/2/3, `mpg123_tpf`/`spf`
//!   (384/1152/1152), [`samples_per_frame`], [`layer23_framesize`]
//!   (формула C для lay 2/3 одинакова). Тел декодеров Layer I/II и
//!   allocation/subband-математики в `parse.c` НЕТ (в дереве нет
//!   layer1.c/layer2.c, `decode_header` отвергает lay≠3) — отдельных
//!   крейтов Layer I/II в дереве нет, поэтому [`do_layer1`]/[`do_layer2`]
//!   возвращают нейтральный `MPG123_ERR` (см. REALIZATION в SUMMARY.md);
//! - локально портированы dedup-expanded зависимости из соседних
//!   файлов: `getbits` (getbits.h, только нужен для CRC-skip),
//!   `frame_gapless_init`/`frame_fill_toc`/`do_rva`+`get_rva` (frame.c),
//!   `fi_*` (index.c) — помечены в коде, при интеграции сливаются с
//!   владеющими батчами;
//! - HDR-маски/извлечения из mpeghead.h (dedup-expanded, W3-B062 владеет).
//!
//! Внешние зависимости — трейты/хуки, тела-перечисление в SUMMARY.md:
//! - ридер: трейт [`ParseReader`] (сигнатуры = методы B065 `Reader`:
//!   `head_read`/`head_shift`/`skip_bytes`/`read_frame_body`/
//!   `back_bytes`/`tell`/`fullread`/`forget`), плюс доступ к
//!   `rdat.flags/filelen`; реальный in-memory [`MemoryReader`] —
//!   dedup-expanded помощник для тестов/интеграции (reader.c, W3-B065);
//! - `do_layer3` (layer3.c + DCT36/synth): поле `do_layer` типа
//!   [`LayerFn`]; [`do_layer3`] — адаптер к настоящему декодеру
//!   W3-B060 (`w3_b060::do_layer3_global`): у B060 свой тип handle,
//!   поэтому состояние синхронизируется в/из поля `layer3_state`
//!   (подробности у функции). IMDCT внутри B060 — настоящий
//!   (`w3_b052`); synth адаптер не устанавливает: PCM-копит поле
//!   `synth_handle` состояния B060, его ставит интегратор явным
//!   `w3_b060::install_synth_b067` (контракт самого B060);
//! - `make_decode_tables` (tabinit.c, W3-B068): опциональный хук-поле,
//!   `None` = как C NULL (проверка в `do_rva` сохранена).
//!
//! Реплика состояния [`Mpg123Handle`] (dedup-expanded): только поля,
//! используемые parse.c (+ напрямую связанные gapless/rva/index),
//! в C-порядке, где возможно. Указатели развернуты:
//! `bsbuf`/`bsbufold` → (`slot`, `off`) в `bsspace[2]`
//! (инициализация frame.c: bsbuf=bsspace[1]+0, bsnum=0 — воспроизведена
//! в `Default`), `wordpointer` → смещение от начала `bsbuf`,
//! `xing_toc` → `Option<Box<[u8;100]>>`, `rd` → `Option<Box<dyn ParseReader>>`.
//!
//! Отклонения от C (осознанные):
//! - `frame_bitrate`/`frame_freq`/`mpg123_tpf` при выходе индекса за
//!   таблицу возвращают 0/`MPG123_ERR` вместо C-UB (lay=0 даёт idx −1);
//! - в `read_frame` тело фрейма читается во временный Vec и копируется
//!   в слот (в C — напрямую в `newbuf`), поведение то же;
//! - `check_lame_tag` читает снимок тела фрейма в локальный Vec
//!   (в C — по указателю `bsbuf`); во время парсинга буфер не меняется.
//!
//! C-кодовая нумерация ошибок/флагов сохранена как `i32`-константы.

/// `mpg_off_t` (mpg123.h, dedup): C `long`.
pub type MpgOff = i64;
/// `mpg_ssize_t` (mpg123.h, dedup): C `ssize_t`.
pub type MpgSsize = i64;
/// `byte` (mpg123.h, dedup).
pub type Byte = u8;
/// `word` (mpg123.h, dedup): C `unsigned short`.
pub type Word = u16;
/// `ulong` заголовка (mpg123.h, dedup): 32-битное значение заголовка.
pub type Ulong = u32;
/// `FALSE` (mpg123.h, dedup).
pub const FALSE: i32 = 0;
/// `TRUE` (mpg123.h, dedup).
pub const TRUE: i32 = 1;

/// `MPG123_OK` (mpg123.h enum, dedup).
pub const MPG123_OK: i32 = 0;
/// `MPG123_ERR` (mpg123.h enum, dedup).
pub const MPG123_ERR: i32 = -1;
/// `MPG123_NEED_MORE` (mpg123.h enum, dedup).
pub const MPG123_NEED_MORE: i32 = -10;
/// `MPG123_ERR_READER` (mpg123.h enum, dedup; позиция 18 в enum).
pub const MPG123_ERR_READER: i32 = 18;
/// `MPG123_OUT_OF_SYNC` (mpg123.h enum, dedup; позиция 27).
pub const MPG123_OUT_OF_SYNC: i32 = 27;
/// `MPG123_RESYNC_FAIL` (mpg123.h enum, dedup; позиция 28).
pub const MPG123_RESYNC_FAIL: i32 = 28;

/// `MPG_MD_MONO` (mpg123.h, dedup).
pub const MPG_MD_MONO: i32 = 3;
/// `MPG123_GAPLESS` param flag (mpg123.h, dedup).
pub const MPG123_GAPLESS: i64 = 0x40;
/// `MPG123_NO_RESYNC` param flag (mpg123.h, dedup).
pub const MPG123_NO_RESYNC: i64 = 0x80;
/// `MPG123_IGNORE_STREAMLENGTH` param flag (mpg123.h, dedup).
pub const MPG123_IGNORE_STREAMLENGTH: i64 = 0x1000;
/// `MPG123_IGNORE_INFOFRAME` param flag (mpg123.h, dedup).
pub const MPG123_IGNORE_INFOFRAME: i64 = 0x4000;
/// `MPG123_AUTO_RESAMPLE` param flag (mpg123.h, dedup).
pub const MPG123_AUTO_RESAMPLE: i64 = 0x8000;

/// `MPG123_CBR` (mpg123.h enum mpg123_vbr, dedup).
pub const MPG123_CBR: i32 = 0;
/// `MPG123_VBR` (mpg123.h enum, dedup).
pub const MPG123_VBR: i32 = 1;
/// `MPG123_ABR` (mpg123.h enum, dedup).
pub const MPG123_ABR: i32 = 2;

/// `MPG123_NEW_ID3` (mpg123.h, dedup).
pub const MPG123_NEW_ID3: i32 = 0x1;
/// `MPG123_ID3` (mpg123.h, dedup).
pub const MPG123_ID3: i32 = 0x3;

/// `FRAME_ACCURATE` (mpg123.h frame_state_flags, dedup).
pub const FRAME_ACCURATE: i32 = 0x1;
/// `FRAME_FRANKENSTEIN` (mpg123.h, dedup).
pub const FRAME_FRANKENSTEIN: i32 = 0x2;

/// `READER_ID3TAG` (reader.h, dedup).
pub const READER_ID3TAG: i32 = 0x2;
/// `READER_SEEKABLE` (reader.h, dedup).
pub const READER_SEEKABLE: i32 = 0x4;
/// `READER_BUFFERED` (reader.h, dedup).
pub const READER_BUFFERED: i32 = 0x8;

/// `MAXFRAMESIZE` (frame.h, dedup).
pub const MAXFRAMESIZE: i32 = 3456;
/// `GAPLESS_DELAY` (mpg123.h, dedup; frame_gapless_init).
pub const GAPLESS_DELAY: MpgOff = 529;
/// `FORGET_INTERVAL` (parse.c).
pub const FORGET_INTERVAL: u32 = 1024;
/// `TRACK_MAX_FRAMES` (parse.c): `ULONG_MAX / 4 / 1152` (64-бит ulong).
pub const TRACK_MAX_FRAMES: u64 = u64::MAX / 4 / 1152;

// ---- mpeghead.h (dedup-expanded, владелец — W3-B062) ----

/// `HDR_SYNC` (mpeghead.h, dedup).
pub const HDR_SYNC: Ulong = 0xffe0_0000;
/// `HDR_VERSION` (mpeghead.h, dedup).
pub const HDR_VERSION: Ulong = 0x0018_0000;
/// `HDR_LAYER` (mpeghead.h, dedup).
pub const HDR_LAYER: Ulong = 0x0006_0000;
/// `HDR_CRC` (mpeghead.h, dedup).
pub const HDR_CRC: Ulong = 0x0001_0000;
/// `HDR_BITRATE` (mpeghead.h, dedup).
pub const HDR_BITRATE: Ulong = 0x0000_f000;
/// `HDR_SAMPLERATE` (mpeghead.h, dedup).
pub const HDR_SAMPLERATE: Ulong = 0x0000_0c00;
/// `HDR_PADDING` (mpeghead.h, dedup).
pub const HDR_PADDING: Ulong = 0x0000_0200;
/// `HDR_PRIVATE` (mpeghead.h, dedup).
pub const HDR_PRIVATE: Ulong = 0x0000_0100;
/// `HDR_CHANNEL` (mpeghead.h, dedup).
pub const HDR_CHANNEL: Ulong = 0x0000_00c0;
/// `HDR_CHANEX` (mpeghead.h, dedup).
pub const HDR_CHANEX: Ulong = 0x0000_0030;
/// `HDR_COPYRIGHT` (mpeghead.h, dedup).
pub const HDR_COPYRIGHT: Ulong = 0x0000_0008;
/// `HDR_ORIGINAL` (mpeghead.h, dedup).
pub const HDR_ORIGINAL: Ulong = 0x0000_0004;
/// `HDR_EMPHASIS` (mpeghead.h, dedup).
pub const HDR_EMPHASIS: Ulong = 0x0000_0003;
/// `HDR_CMPMASK` (mpeghead.h, dedup).
pub const HDR_CMPMASK: Ulong = HDR_SYNC | HDR_VERSION | HDR_LAYER | HDR_SAMPLERATE;
/// `HDR_SAMEMASK` (mpeghead.h, dedup).
pub const HDR_SAMEMASK: Ulong =
    HDR_SYNC | HDR_VERSION | HDR_LAYER | HDR_BITRATE | HDR_SAMPLERATE | HDR_CHANNEL | HDR_CHANEX;

/// `HDR_SYNC_VAL(h)` (mpeghead.h, dedup).
pub const fn hdr_sync_val(h: Ulong) -> Ulong {
    (h & HDR_SYNC) >> 21
}
/// `HDR_VERSION_VAL(h)` (mpeghead.h, dedup).
pub const fn hdr_version_val(h: Ulong) -> Ulong {
    (h & HDR_VERSION) >> 19
}
/// `HDR_LAYER_VAL(h)` (mpeghead.h, dedup).
pub const fn hdr_layer_val(h: Ulong) -> Ulong {
    (h & HDR_LAYER) >> 17
}
/// `HDR_CRC_VAL(h)` (mpeghead.h, dedup).
pub const fn hdr_crc_val(h: Ulong) -> Ulong {
    (h & HDR_CRC) >> 16
}
/// `HDR_BITRATE_VAL(h)` (mpeghead.h, dedup).
pub const fn hdr_bitrate_val(h: Ulong) -> Ulong {
    (h & HDR_BITRATE) >> 12
}
/// `HDR_SAMPLERATE_VAL(h)` (mpeghead.h, dedup).
pub const fn hdr_samplerate_val(h: Ulong) -> Ulong {
    (h & HDR_SAMPLERATE) >> 10
}
/// `HDR_PADDING_VAL(h)` (mpeghead.h, dedup).
pub const fn hdr_padding_val(h: Ulong) -> Ulong {
    (h & HDR_PADDING) >> 9
}
/// `HDR_PRIVATE_VAL(h)` (mpeghead.h, dedup).
pub const fn hdr_private_val(h: Ulong) -> Ulong {
    (h & HDR_PRIVATE) >> 8
}
/// `HDR_CHANNEL_VAL(h)` (mpeghead.h, dedup).
pub const fn hdr_channel_val(h: Ulong) -> Ulong {
    (h & HDR_CHANNEL) >> 6
}
/// `HDR_CHANEX_VAL(h)` (mpeghead.h, dedup).
pub const fn hdr_chanex_val(h: Ulong) -> Ulong {
    (h & HDR_CHANEX) >> 4
}
/// `HDR_COPYRIGHT_VAL(h)` (mpeghead.h, dedup).
pub const fn hdr_copyright_val(h: Ulong) -> Ulong {
    (h & HDR_COPYRIGHT) >> 3
}
/// `HDR_ORIGINAL_VAL(h)` (mpeghead.h, dedup).
pub const fn hdr_original_val(h: Ulong) -> Ulong {
    (h & HDR_ORIGINAL) >> 2
}
/// `HDR_EMPHASIS_VAL(h)` (mpeghead.h, dedup).
pub const fn hdr_emphasis_val(h: Ulong) -> Ulong {
    (h & HDR_EMPHASIS) >> 0
}

// ---- parse.c: коды возврата ----

/// `PARSE_MORE` = `MPG123_NEED_MORE` (parse.c enum parse_codes).
pub const PARSE_MORE: i32 = MPG123_NEED_MORE;
/// `PARSE_ERR` = `MPG123_ERR` (parse.c).
pub const PARSE_ERR: i32 = MPG123_ERR;
/// `PARSE_END` (parse.c): данных больше нет.
pub const PARSE_END: i32 = 10;
/// `PARSE_GOOD` = 1 (parse.c).
pub const PARSE_GOOD: i32 = 1;
/// `PARSE_BAD` = 0 (parse.c).
pub const PARSE_BAD: i32 = 0;
/// `PARSE_RESYNC` = 2 (parse.c).
pub const PARSE_RESYNC: i32 = 2;
/// `PARSE_AGAIN` = 3 (parse.c).
pub const PARSE_AGAIN: i32 = 3;

// ---- таблицы parse.c ----

/// Битрейты MPEG1 (lsf=0): Layer I / II / III (parse.c `tabsel_123[0]`).
/// В C строки объявлены `[16]`, в инициализаторах по 15 значений —
/// индекс 15 это неявный нулевой хвост (воспроизведён явно).
pub const TABSEL_MPEG1: [[i32; 16]; 3] = [
    [0, 32, 64, 96, 128, 160, 192, 224, 256, 288, 320, 352, 384, 416, 448, 0],
    [0, 32, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 384, 0],
    [0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 0],
];
/// Битрейты MPEG2/2.5 (lsf=1): Layer I / II / III (parse.c `tabsel_123[1]`).
pub const TABSEL_MPEG2: [[i32; 16]; 3] = [
    [0, 32, 48, 56, 64, 80, 96, 112, 128, 144, 160, 176, 192, 224, 256, 0],
    [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160, 0],
    [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160, 0],
];

/// `tabsel_123[lsf][layer-1][bitrate_index]` (parse.c) целиком:
/// `[MPEG1, MPEG2/2.5]`.
pub const TABSEL_123: [[[i32; 16]; 3]; 2] = [TABSEL_MPEG1, TABSEL_MPEG2];

/// Частоты дискретизации по индексу 0..8 (parse.c `freqs[9]`).
pub const FREQS: [i64; 9] = [44100, 48000, 32000, 22050, 24000, 16000, 11025, 12000, 8000];

/// `tabsel_123[lsf][lay-1][bitrate_index]` с гардом C-UB (lay вне 1..=3 → 0).
fn tabsel_at(lsf: i32, lay: i32, bitrate_index: i32) -> i32 {
    if !(1..=3).contains(&lay) || !(0..16).contains(&bitrate_index) {
        return 0;
    }
    let table = if lsf == 0 { &TABSEL_MPEG1 } else { &TABSEL_MPEG2 };
    table[(lay - 1) as usize][bitrate_index as usize]
}

/// Число сэмплов на фрейм по слою (parse.c: `mpg123_tpf` bs[] {0,384,1152,1152}
/// и `decode_header` для Layer III: lsf ? 576 : 1152).
pub fn samples_per_frame(lay: i32, lsf: i32) -> i64 {
    match lay {
        1 => 384,
        2 => 1152,
        3 => {
            if lsf != 0 {
                576
            } else {
                1152
            }
        }
        _ => 0,
    }
}

/// Размер фрейма Layer II/III в байтах (parse.c `decode_header`, case 3;
/// формула bpf для lay 2 и 3 в `compute_bpf` одинакова):
/// `bitrate*144000/(freq<<lsf) + padding - 4`, целочисленное деление как в C.
pub fn layer23_framesize(bitrate_index: i32, lsf: i32, sampling_frequency: i32, padding: i32) -> i32 {
    let lay = 3;
    let br = tabsel_at(lsf, lay, bitrate_index) as i64;
    let freq = FREQS[sampling_frequency as usize];
    ((br * 144000) / (freq << lsf) + padding as i64 - 4) as i32
}

// ---- трейты внешних зависимостей ----

/// Функция декодера слоя (C: `int (*do_layer)(mpg123_handle_t*)`).
pub type LayerFn = fn(&mut Mpg123Handle) -> i32;
/// Функция пересборки таблиц громкости (C: `make_decode_tables`, tabinit.c).
pub type MakeDecodeTablesFn = fn(&mut Mpg123Handle);

/// Декодер Layer III: адаптер к настоящему `do_layer3` из W3-B060
/// (`w3_b060::do_layer3_global`, таблицы — синглтон того крейта).
///
/// API не совпадают напрямую (у B060 свой `Mpg123Handle` и сигнатура
/// `fn(&mut B060Handle, &Layer3Tables)`), поэтому handle B064 хранит
/// персистентное B060-состояние в поле `layer3_state` (hybrid_block,
/// gainpow2/limits, single, synth-функции): создаётся один раз
/// (`down_sample_sblimit=32` + `init_layer3_stuff`, как в C init),
/// дальше на каждый вызов в него синхронизируются скаляры из handle
/// B064 (stereo/lsf/mpeg25/mode/mode_ext/sampling_frequency/framesize/
/// error_protection/ssize/bitreservoir/fsizeold + битридер
/// wordpointer/bitindex/ultmp/uctmp) и буферы (снимки текущих
/// `bsbuf`/`bsbufold` B064 от их начал — смещения wordpointer у обоих
/// крейтов от начала bsbuf, поэтому совпадают). После вызова обратно
/// синхронизируются битридер/bitreservoir и буфер `bsbuf` (хвост,
/// дописанный `set_pointer` B060 из старого кадра, как в C).
/// Возврат — clip-счётчик B060 как есть (C: `int do_layer3`).
///
/// Поля B060, которых нет в реплике B064, живут только в `layer3_state`:
/// `single` (по умолчанию SINGLE_STEREO) и synth-хуки. Адаптер synth
/// НЕ устанавливает (как и контракт B060: установка явная): колбэки
/// `synth_mono`/`synth_stereo` и `synth_handle` (W3-B067) остаются
/// `None`, декодирование идёт с нейтральным вкладом синтеза 0 —
/// PCM-вывод в C идёт через synth в выходной буфер handle, а поля
/// выходного буфера в реплике B064 нет. Интегратору, нужному PCM:
/// `w3_b060::install_synth_b067(...)` на `**fr.layer3_state` после
/// первого вызова, затем дренить буфер B067 из `synth_handle`
/// (накапливается без дренирования). IMDCT внутри B060 настоящий
/// (B060 делегирует `w3_b052::dct36`/`dct12`), поэтому кадр с
/// `maxb > 0` проходит целиком, кроме отсутствующего synth-вывода.
pub fn do_layer3(fr: &mut Mpg123Handle) -> i32 {
    // Снимки буферов до заимствования layer3_state: bsbuf/bsbufold в C —
    // указатели в bsspace[2], здесь — от начала текущего слота.
    let bsbuf_len = fr.bsspace[fr.bsbuf_slot].len() - fr.bsbuf_off;
    let bsbuf_snapshot = fr.bs_copy(0, bsbuf_len);
    let bsbufold_snapshot = fr.bsspace[fr.bsbufold_slot][fr.bsbufold_off..].to_vec();
    let (clip, wordpointer, bitindex, ultmp, uctmp, bitreservoir, new_bsbuf) = {
        let state = fr.layer3_state.get_or_insert_with(|| {
            let mut h = w3_b060::Mpg123Handle::default();
            h.down_sample_sblimit = 32;
            w3_b060::init_layer3_stuff(&mut h);
            Box::new(h)
        });
        state.stereo = fr.stereo;
        state.lsf = fr.lsf;
        state.mpeg25 = fr.mpeg25;
        state.mode = fr.mode;
        state.mode_ext = fr.mode_ext;
        state.sampling_frequency = fr.sampling_frequency;
        state.framesize = fr.framesize;
        state.error_protection = fr.error_protection;
        state.ssize = fr.ssize;
        state.bitreservoir = fr.bitreservoir;
        state.fsizeold = fr.fsizeold;
        state.bitindex = fr.bitindex;
        state.wordpointer = fr.wordpointer;
        state.ultmp = fr.ultmp;
        state.uctmp = fr.uctmp;
        state.bsbuf = bsbuf_snapshot;
        state.bsbufold = bsbufold_snapshot;
        let clip = w3_b060::do_layer3_global(state);
        (
            clip,
            state.wordpointer,
            state.bitindex,
            state.ultmp,
            state.uctmp,
            state.bitreservoir,
            std::mem::take(&mut state.bsbuf),
        )
    };
    fr.wordpointer = wordpointer;
    fr.bitindex = bitindex;
    fr.ultmp = ultmp;
    fr.uctmp = uctmp;
    fr.bitreservoir = bitreservoir;
    // Хвост в bsbuf, дописанный set_pointer из bsbufold, — в слот обратно.
    let n = new_bsbuf.len().min(fr.bsspace[fr.bsbuf_slot].len() - fr.bsbuf_off);
    fr.bsspace[fr.bsbuf_slot][fr.bsbuf_off..fr.bsbuf_off + n].copy_from_slice(&new_bsbuf[..n]);
    clip
}

/// Декодер Layer I. Отдельного крейта/файла layer1.c в дереве нет
/// (allocation/subband-математики Layer I в parse.c отсутствует,
/// `decode_header` для lay 1 возвращает `PARSE_BAD`, как C-switch),
/// поэтому нейтральный отказ вместо паники при прямом вызове.
/// При появлении Layer I-декодера: привязать сюда адаптером по образцу
/// [`do_layer3`] и расширить `decode_header` (случай 1).
pub fn do_layer1(_fr: &mut Mpg123Handle) -> i32 {
    MPG123_ERR
}

/// Декодер Layer II. Отдельного крейта/файла layer2.c в дереве нет
/// (аналогично Layer I; на момент реализации проверено по дереву
/// batches/ — есть только паникующие стабы-соседи без тел), поэтому
/// нейтральный отказ вместо паники при прямом вызове.
/// При появлении Layer II-декодера: адаптер по образцу [`do_layer3`]
/// и случай 2 в `decode_header`.
pub fn do_layer2(_fr: &mut Mpg123Handle) -> i32 {
    MPG123_ERR
}

/// Ридер потока (C: `reader_t` vtable в `fr->rd` + `reader_data_t fr->rdat`).
/// Сигнатуры методов повторяют B065 `Reader`. Возвраты — как в C:
/// `head_read`/`head_shift`: TRUE(1) ок, FALSE(0) короткий ввод,
/// `MPG123_NEED_MORE`/`MPG123_ERR` иначе; `back_bytes`: 0 ок;
/// `read_frame_body`: число байт ок, `MPG123_ERR` иначе;
/// `skip_bytes`: позиция ≥0 ок, <0 ошибка/`NEED_MORE`.
pub trait ParseReader {
    /// `rd->head_read`: 4 байта BE в `*newhead`.
    fn head_read(&mut self, newhead: &mut Ulong) -> i32;
    /// `rd->head_shift`: сдвиг на 1 байт в `*head`.
    fn head_shift(&mut self, head: &mut Ulong) -> i32;
    /// `rd->skip_bytes(len)`.
    fn skip_bytes(&mut self, len: MpgOff) -> MpgOff;
    /// `rd->read_frame_body(buf)`: ровно `buf.len()` байт или ошибка.
    fn read_frame_body(&mut self, buf: &mut [u8]) -> i32;
    /// `rd->back_bytes(bytes)`: 0 ок, иначе ошибка.
    fn back_bytes(&mut self, bytes: MpgOff) -> i32;
    /// `rd->tell()`.
    fn tell(&mut self) -> MpgOff;
    /// `rd->fullread(buf)`: байт прочитано или <0.
    fn fullread(&mut self, buf: &mut [u8]) -> MpgSsize;
    /// C: `rd->forget != NULL` (vtable-поле может отсутствовать).
    fn has_forget(&self) -> bool {
        true
    }
    /// `rd->forget()`.
    fn forget(&mut self) {}
    /// `rdat.flags` (READER_*).
    fn rdat_flags(&self) -> i32;
    /// `rdat.filelen`.
    fn rdat_filelen(&self) -> MpgOff;
    /// Записать `rdat.filelen` (check_lame_tag: Xing bytes).
    fn set_rdat_filelen(&mut self, v: MpgOff);
    /// `rdat.flags |= f` (wetwork: READER_ID3TAG).
    fn or_rdat_flags(&mut self, f: i32);
}

/// Реальный in-memory ридер (dedup-expanded: настоящий ридер — reader.c,
/// W3-B065 `Reader`; этот — тестовая/интеграционная реализация трейта
/// [`ParseReader`] поверх `Vec<u8>`, seekable-семантика).
#[derive(Debug, Clone)]
pub struct MemoryReader {
    /// Данные потока.
    pub data: Vec<u8>,
    /// Текущая позиция (байт).
    pub pos: usize,
    /// `rdat.flags` (READER_*); по умолчанию SEEKABLE|BUFFERED.
    pub flags: i32,
    /// `rdat.filelen`; по умолчанию длина данных.
    pub filelen: MpgOff,
    /// Есть ли forget-операция (C: `rd->forget != NULL`).
    pub has_forget: bool,
    /// Сколько раз вызывался `forget` (наблюдаемость для тестов).
    pub forget_calls: usize,
}

impl Default for MemoryReader {
    fn default() -> Self {
        Self {
            data: Vec::new(),
            pos: 0,
            flags: READER_SEEKABLE | READER_BUFFERED,
            filelen: 0,
            has_forget: true,
            forget_calls: 0,
        }
    }
}

impl MemoryReader {
    /// Новый ридер поверх данных, позиция 0, SEEKABLE|BUFFERED.
    pub fn new(data: Vec<u8>) -> Self {
        let n = data.len() as MpgOff;
        Self {
            data,
            pos: 0,
            flags: READER_SEEKABLE | READER_BUFFERED,
            filelen: n,
            has_forget: true,
            forget_calls: 0,
        }
    }
    /// Текущая позиция.
    pub fn position(&self) -> usize {
        self.pos
    }
    /// Загрузить новые данные и сбросить позицию/forget-счётчик.
    pub fn load(&mut self, data: Vec<u8>) {
        self.filelen = data.len() as MpgOff;
        self.data = data;
        self.pos = 0;
        self.forget_calls = 0;
    }
}

impl ParseReader for MemoryReader {
    fn head_read(&mut self, newhead: &mut Ulong) -> i32 {
        if self.data.len() - self.pos < 4 {
            return FALSE;
        }
        let mut b = [0u8; 4];
        b.copy_from_slice(&self.data[self.pos..self.pos + 4]);
        self.pos += 4;
        *newhead = Ulong::from_be_bytes(b);
        TRUE
    }
    fn head_shift(&mut self, head: &mut Ulong) -> i32 {
        if self.data.len() - self.pos < 1 {
            return FALSE;
        }
        let b = self.data[self.pos];
        self.pos += 1;
        *head = (*head << 8) | b as Ulong;
        TRUE
    }
    fn skip_bytes(&mut self, len: MpgOff) -> MpgOff {
        let target = self.pos as MpgOff + len;
        if target < 0 || target as usize > self.data.len() {
            return MPG123_ERR as MpgOff;
        }
        self.pos = target as usize;
        self.pos as MpgOff
    }
    fn read_frame_body(&mut self, buf: &mut [u8]) -> i32 {
        if self.data.len() - self.pos < buf.len() {
            return MPG123_ERR;
        }
        buf.copy_from_slice(&self.data[self.pos..self.pos + buf.len()]);
        self.pos += buf.len();
        buf.len() as i32
    }
    fn back_bytes(&mut self, bytes: MpgOff) -> i32 {
        let target = self.pos as MpgOff - bytes;
        if target < 0 || target as usize > self.data.len() {
            return MPG123_ERR;
        }
        self.pos = target as usize;
        0
    }
    fn tell(&mut self) -> MpgOff {
        self.pos as MpgOff
    }
    fn fullread(&mut self, buf: &mut [u8]) -> MpgSsize {
        let n = (self.data.len() - self.pos).min(buf.len());
        buf[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
        self.pos += n;
        n as MpgSsize
    }
    fn has_forget(&self) -> bool {
        self.has_forget
    }
    fn forget(&mut self) {
        self.forget_calls += 1;
    }
    fn rdat_flags(&self) -> i32 {
        self.flags
    }
    fn rdat_filelen(&self) -> MpgOff {
        self.filelen
    }
    fn set_rdat_filelen(&mut self, v: MpgOff) {
        self.filelen = v;
    }
    fn or_rdat_flags(&mut self, f: i32) {
        self.flags |= f;
    }
}

// ---- frame.h: параметры (dedup-expanded) ----

/// `mpg123_parm_t` (frame.h, dedup-expanded): только поля, читаемые parse.c
/// и локальным `do_rva`.
#[derive(Debug, Clone)]
pub struct Mpg123Parm {
    /// `flags` (MPG123_* param flags, C long).
    pub flags: i64,
    /// `halfspeed` (C long).
    pub halfspeed: i64,
    /// `resync_limit` (C long).
    pub resync_limit: i64,
    /// `rva` (0 off, 1 radio, 2 album).
    pub rva: i32,
    /// `outscale`.
    pub outscale: f64,
}

impl Default for Mpg123Parm {
    /// Как `frame_default_parm` (frame.c, dedup): GAPLESS|AUTO_RESAMPLE,
    /// outscale=1, resync_limit=1024.
    fn default() -> Self {
        Self {
            flags: MPG123_GAPLESS | MPG123_AUTO_RESAMPLE,
            halfspeed: 0,
            resync_limit: 1024,
            rva: 0,
            outscale: 1.0,
        }
    }
}

/// RVA-состояние (mpg123.h `rva`, dedup-expanded).
#[derive(Debug, Clone)]
pub struct Rva {
    /// `level[2]` (-1 = не задан).
    pub level: [i32; 2],
    /// `gain[2]` (дБ).
    pub gain: [f32; 2],
    /// `peak[2]`.
    pub peak: [f32; 2],
}

impl Default for Rva {
    fn default() -> Self {
        Self {
            level: [-1, -1],
            gain: [0.0, 0.0],
            peak: [0.0, 0.0],
        }
    }
}

// ---- index.h: frame index (dedup-expanded, index.c) ----

/// `frame_index_t` (index.h, dedup-expanded). `data` имеет длину `size`
/// (свободные слоты — нули), `fill` — занято.
#[derive(Debug, Clone)]
pub struct FrameIndex {
    /// Позиции фреймов.
    pub data: Vec<MpgOff>,
    /// Шаг индекса в фреймах.
    pub step: MpgOff,
    /// Следующий ожидаемый номер фрейма.
    pub next: MpgOff,
    /// Вместимость (`size` в C).
    pub size: usize,
    /// Занято (`fill` в C).
    pub fill: usize,
    /// Шаг роста, 0 = не расти (`grow_size` в C).
    pub grow_size: usize,
}

impl Default for FrameIndex {
    /// Как `fi_init` (index.c).
    fn default() -> Self {
        let mut fi = Self {
            data: Vec::new(),
            step: 1,
            next: 0,
            size: 0,
            fill: 0,
            grow_size: 0,
        };
        fi.next = fi_expected_next(&fi);
        fi
    }
}

/// `fi_next(fi)` (index.c static): `fill*step`.
fn fi_expected_next(fi: &FrameIndex) -> MpgOff {
    fi.fill as MpgOff * fi.step
}

impl FrameIndex {
    /// `FI_NEXT(fi, framenum)` (index.h): `size && framenum == next`.
    pub fn is_next(&self, framenum: MpgOff) -> bool {
        self.size != 0 && framenum == self.next
    }

    /// `fi_shrink` (index.c): удвоить шаг, уполовинить fill (данные 2c→c).
    fn shrink(&mut self) {
        if self.fill < 2 {
            return; // won't shrink below 1; C здесь не трогает next
        }
        self.step *= 2;
        self.fill /= 2;
        for c in 0..self.fill {
            self.data[c] = self.data[2 * c];
        }
        self.next = fi_expected_next(self);
    }

    /// `fi_resize` (index.c): realloc не падает никогда (Rust abort) → всегда 0,
    /// кроме проектирования: возврат -1 в C только при OOM.
    pub fn resize(&mut self, newsize: usize) -> i32 {
        if newsize == self.size {
            return 0;
        }
        if newsize > 0 && newsize < self.size {
            while self.fill > newsize {
                self.shrink();
            }
        }
        self.data.resize(newsize, 0);
        self.size = newsize;
        if self.fill > self.size {
            self.fill = self.size;
        }
        self.next = fi_expected_next(self);
        0
    }

    /// `fi_add` (index.c).
    pub fn add(&mut self, pos: MpgOff) {
        if self.fill == self.size {
            let framenum = self.fill as MpgOff * self.step;
            let grew = self.grow_size != 0 && self.resize(self.size + self.grow_size) == 0;
            if !grew {
                self.shrink();
            }
            if self.next != framenum {
                return;
            }
        }
        if self.fill < self.size {
            self.data[self.fill] = pos;
            self.fill += 1;
            self.next = fi_expected_next(self);
        }
    }

    /// `fi_reset` (index.c): fill=0, step=1, размер сохранён.
    pub fn reset(&mut self) {
        self.fill = 0;
        self.step = 1;
        self.next = fi_expected_next(self);
    }
}

// ---- реплика состояния mpg123 (dedup-expanded) ----

/// Реплика `struct mpg123_handle_s` (mpg123.h, dedup-expanded): только поля,
/// используемые parse.c и локально портированными frame/index хелперами.
pub struct Mpg123Handle {
    /// C: `byte ssave[34]` (halfspeed, кадр Layer III).
    pub ssave: [u8; 34],
    /// C: `int halfphase`.
    pub halfphase: i32,
    /// C: `int stereo` (1=mono, 2=stereo).
    pub stereo: i32,
    /// C: `int lsf` (0=MPEG1, 1=MPEG2/2.5; bool и индекс).
    pub lsf: i32,
    /// C: `int mpeg25`.
    pub mpeg25: i32,
    /// C: `long spf`.
    pub spf: i64,
    /// C: `int (*do_layer)(...)`.
    pub do_layer: Option<LayerFn>,
    /// C: `int error_protection`.
    pub error_protection: i32,
    /// C: `int bitrate_index`.
    pub bitrate_index: i32,
    /// C: `int sampling_frequency` (индекс 0..8 в FREQS).
    pub sampling_frequency: i32,
    /// C: `int padding`.
    pub padding: i32,
    /// C: `int extension` (private bit).
    pub extension: i32,
    /// C: `int lay` (1..3).
    pub lay: i32,
    /// C: `int mode` (MPG_MD_*).
    pub mode: i32,
    /// C: `int mode_ext`.
    pub mode_ext: i32,
    /// C: `int copyright`.
    pub copyright: i32,
    /// C: `int original`.
    pub original: i32,
    /// C: `int emphasis`.
    pub emphasis: i32,
    /// C: `int framesize`.
    pub framesize: i32,
    /// C: `int vbr` (MPG123_CBR/VBR/ABR).
    pub vbr: i32,
    /// C: `mpg_off_t num` (номер текущего фрейма, −1 до первого).
    pub num: MpgOff,
    /// C: `mpg_off_t input_offset`.
    pub input_offset: MpgOff,
    /// C: `mpg_off_t audio_start`.
    pub audio_start: MpgOff,
    /// C: `int state_flags` (FRAME_*).
    pub state_flags: i32,
    /// C: `char silent_resync` (здесь i32).
    pub silent_resync: i32,
    /// C: `byte *xing_toc` (100 байт TOC из Xing).
    pub xing_toc: Option<Box<[u8; 100]>>,
    /// C: `int freeformat`.
    pub freeformat: i32,
    /// C: `long freeformat_framesize` (−1 = не угадан).
    pub freeformat_framesize: i64,
    /// C: `int bitindex` (бит-читалка getbits.h).
    pub bitindex: i32,
    /// C: `byte *wordpointer` → смещение от начала текущего `bsbuf`.
    pub wordpointer: usize,
    /// C: `ulong ultmp` (getbits.h temp).
    pub ultmp: u64,
    /// C: `byte uctmp` (getbits.h temp).
    pub uctmp: u8,
    /// C: `struct { level, gain, peak } rva`.
    pub rva: Rva,
    /// C: `mpg_off_t track_frames`.
    pub track_frames: MpgOff,
    /// C: `double mean_framesize`.
    pub mean_framesize: f64,
    /// C: `mpg_off_t mean_frames`.
    pub mean_frames: MpgOff,
    /// C: `int fsizeold`.
    pub fsizeold: i32,
    /// C: `int ssize` (размер заголовка кадра для layer3).
    pub ssize: i32,
    /// C: `uint bitreservoir`.
    pub bitreservoir: u32,
    /// C: `byte bsspace[2][MAXFRAMESIZE+512]`.
    pub bsspace: [Vec<u8>; 2],
    /// C: `byte *bsbuf` → слот в `bsspace`.
    pub bsbuf_slot: usize,
    /// C: `byte *bsbuf` → смещение в слоте (обычно 512, init — 0).
    pub bsbuf_off: usize,
    /// C: `byte *bsbufold` → слот.
    pub bsbufold_slot: usize,
    /// C: `byte *bsbufold` → смещение.
    pub bsbufold_off: usize,
    /// C: `int bsnum` (следующий слот заполнения, 0/1).
    pub bsnum: usize,
    /// C: `ulong oldhead` (заголовок прошлого фрейма).
    pub oldhead: Ulong,
    /// C: `ulong firsthead` (первый заголовок сегмента).
    pub firsthead: Ulong,
    /// C: `int abr_rate`.
    pub abr_rate: i32,
    /// C: `frame_index_t index`.
    pub index: FrameIndex,
    /// C: `int header_change`.
    pub header_change: i32,
    /// C: `int to_decode`.
    pub to_decode: i32,
    /// C: `int to_ignore`.
    pub to_ignore: i32,
    /// C: `mpg_off_t gapless_frames`.
    pub gapless_frames: MpgOff,
    /// C: `mpg_off_t begin_s` / `end_s` (gapless, входные сэмплы).
    pub begin_s: MpgOff,
    /// C: `mpg_off_t end_s`.
    pub end_s: MpgOff,
    /// C: `mpg_off_t begin_os` / `end_os` / `fullend_os` (выходные; ставит realinit).
    pub begin_os: MpgOff,
    /// C: `mpg_off_t end_os`.
    pub end_os: MpgOff,
    /// C: `mpg_off_t fullend_os`.
    pub fullend_os: MpgOff,
    /// C: `uint crc`.
    pub crc: u32,
    /// C: `reader_t *rd` (vtable; rdat — внутри ридера за трейтом).
    pub rd: Option<Box<dyn ParseReader>>,
    /// C: `mpg123_parm_t p`.
    pub p: Mpg123Parm,
    /// C: `int err` (MPG123_*).
    pub err: i32,
    /// C: `int decoder_change` (ставит frame_init; читает do_rva).
    pub decoder_change: i32,
    /// C: `double lastscale` (−1 = форс первого rva).
    pub lastscale: f64,
    /// C: `int metaflags` (MPG123_NEW_ID3|MPG123_ID3).
    pub metaflags: i32,
    /// C: `byte id3buf[128]`.
    pub id3buf: [u8; 128],
    /// C: `void (*make_decode_tables)(...)` — хук tabinit.c (W3-B068).
    pub make_decode_tables: Option<MakeDecodeTablesFn>,
    /// Персистентное состояние декодера B060 для адаптера [`do_layer3`]
    /// (в C это поля общего `mpg123_handle`: hybrid_block, gainpow2/limits,
    /// ht/htc, synth-хуки). Создаётся лениво при первом вызове;
    /// `None` = ещё не декодировали ни одного кадра Layer III.
    pub layer3_state: Option<Box<w3_b060::Mpg123Handle>>,
}

impl Default for Mpg123Handle {
    /// Значения — как `frame_fixed_reset`/`frame_buffers_reset` (frame.c,
    /// dedup): num=−1, state_flags=FRAME_ACCURATE, rva.level=−1,
    /// lastscale=−1, freeformat_framesize=−1, bsbuf=bsspace[1]+0, bsnum=0,
    /// decoder_change=1.
    fn default() -> Self {
        let slot = || vec![0u8; (MAXFRAMESIZE + 512) as usize];
        Self {
            ssave: [0; 34],
            halfphase: 0,
            stereo: 0,
            lsf: 0,
            mpeg25: 0,
            spf: 0,
            do_layer: None,
            error_protection: 0,
            bitrate_index: 0,
            sampling_frequency: 0,
            padding: 0,
            extension: 0,
            lay: 0,
            mode: 0,
            mode_ext: 0,
            copyright: 0,
            original: 0,
            emphasis: 0,
            framesize: 0,
            vbr: MPG123_CBR,
            num: -1,
            input_offset: -1,
            audio_start: 0,
            state_flags: FRAME_ACCURATE,
            silent_resync: 0,
            xing_toc: None,
            freeformat: 0,
            freeformat_framesize: -1,
            bitindex: 0,
            wordpointer: 0,
            ultmp: 0,
            uctmp: 0,
            rva: Rva::default(),
            track_frames: 0,
            mean_framesize: 0.0,
            mean_frames: 0,
            fsizeold: 0,
            ssize: 0,
            bitreservoir: 0,
            bsspace: [slot(), slot()],
            bsbuf_slot: 1,
            bsbuf_off: 0,
            bsbufold_slot: 1,
            bsbufold_off: 0,
            bsnum: 0,
            oldhead: 0,
            firsthead: 0,
            abr_rate: 0,
            index: FrameIndex::default(),
            header_change: 0,
            to_decode: FALSE,
            to_ignore: FALSE,
            gapless_frames: 0,
            begin_s: 0,
            end_s: 0,
            begin_os: 0,
            end_os: 0,
            fullend_os: 0,
            crc: 0,
            rd: None,
            p: Mpg123Parm::default(),
            err: MPG123_OK,
            decoder_change: 1,
            lastscale: -1.0,
            metaflags: 0,
            id3buf: [0; 128],
            make_decode_tables: None,
            layer3_state: None,
        }
    }
}

impl Mpg123Handle {
    /// Байт текущего `bsbuf` по смещению от его начала (C: `bsbuf[i]`).
    pub fn bs_byte(&self, idx: usize) -> u8 {
        self.bsspace[self.bsbuf_slot][self.bsbuf_off + idx]
    }
    /// Срез текущего `bsbuf` от начала (C: `bsbuf + off`).
    pub fn bs_slice_from(&self, off: usize) -> &[u8] {
        &self.bsspace[self.bsbuf_slot][self.bsbuf_off + off..]
    }
    /// Копия диапазона текущего `bsbuf` (C memcpy из `bsbuf+off`).
    pub fn bs_copy(&self, off: usize, len: usize) -> Vec<u8> {
        self.bs_slice_from(off)[..len].to_vec()
    }
    /// Запись в текущий `bsbuf` (C memcpy в `bsbuf+off`).
    pub fn bs_write(&mut self, off: usize, data: &[u8]) {
        let start = self.bsbuf_off + off;
        self.bsspace[self.bsbuf_slot][start..start + data.len()].copy_from_slice(data);
    }
    /// Запись в слот `slot` по абсолютному смещению внутри слота
    /// (C: запись в `bsspace[bsnum]+512` в `read_frame`).
    pub fn bs_write_slot(&mut self, slot: usize, off: usize, data: &[u8]) {
        self.bsspace[slot][off..off + data.len()].copy_from_slice(data);
    }
    /// Байт `bsbufold` по смещению от его начала (C: `bsbufold[i]`).
    pub fn bold_byte(&self, idx: usize) -> u8 {
        self.bsspace[self.bsbufold_slot][self.bsbufold_off + idx]
    }

    // -- диспетч ридера (C: fr->rd->...; None → MPG123_ERR, tell → ERR) --

    fn rd_head_read(&mut self, head: &mut Ulong) -> i32 {
        match self.rd.as_mut() {
            Some(r) => r.head_read(head),
            None => MPG123_ERR,
        }
    }
    fn rd_head_shift(&mut self, head: &mut Ulong) -> i32 {
        match self.rd.as_mut() {
            Some(r) => r.head_shift(head),
            None => MPG123_ERR,
        }
    }
    fn rd_skip_bytes(&mut self, len: MpgOff) -> MpgOff {
        match self.rd.as_mut() {
            Some(r) => r.skip_bytes(len),
            None => MPG123_ERR as MpgOff,
        }
    }
    fn rd_read_frame_body(&mut self, buf: &mut [u8]) -> i32 {
        match self.rd.as_mut() {
            Some(r) => r.read_frame_body(buf),
            None => MPG123_ERR,
        }
    }
    fn rd_back_bytes(&mut self, bytes: MpgOff) -> i32 {
        match self.rd.as_mut() {
            Some(r) => r.back_bytes(bytes),
            None => MPG123_ERR,
        }
    }
    fn rd_tell(&mut self) -> MpgOff {
        match self.rd.as_mut() {
            Some(r) => r.tell(),
            None => MPG123_ERR as MpgOff,
        }
    }
    fn rd_fullread(&mut self, buf: &mut [u8]) -> MpgSsize {
        match self.rd.as_mut() {
            Some(r) => r.fullread(buf),
            None => MPG123_ERR as MpgSsize,
        }
    }
    /// C: `if (fr->rd->forget != NULL) fr->rd->forget(fr);`
    fn rd_forget_if(&mut self) {
        if let Some(r) = self.rd.as_mut() {
            if r.has_forget() {
                r.forget();
            }
        }
    }
    /// `fr->rdat.flags` (0 без ридера).
    pub fn rd_flags(&self) -> i32 {
        match self.rd.as_ref() {
            Some(r) => r.rdat_flags(),
            None => 0,
        }
    }
    /// `fr->rdat.filelen` (−1 без ридера).
    pub fn rd_filelen(&self) -> MpgOff {
        match self.rd.as_ref() {
            Some(r) => r.rdat_filelen(),
            None => -1,
        }
    }
    fn rd_set_filelen(&mut self, v: MpgOff) {
        if let Some(r) = self.rd.as_mut() {
            r.set_rdat_filelen(v);
        }
    }
    fn rd_or_flags(&mut self, f: i32) {
        if let Some(r) = self.rd.as_mut() {
            r.or_rdat_flags(f);
        }
    }

    /// C: `getbits(fr, number_of_bits)` (getbits.h, dedup-expanded):
    /// 24-битное окно `bsbuf[wordpointer..+2] << bitindex`, маска 0xffffff.
    pub fn getbits(&mut self, number_of_bits: i32) -> u32 {
        let mut rval: u64 = self.bs_byte(self.wordpointer) as u64;
        rval <<= 8;
        rval |= self.bs_byte(self.wordpointer + 1) as u64;
        rval <<= 8;
        rval |= self.bs_byte(self.wordpointer + 2) as u64;
        rval <<= self.bitindex;
        rval &= 0xffffff;
        self.bitindex += number_of_bits;
        rval >>= 24 - number_of_bits;
        self.wordpointer += (self.bitindex >> 3) as usize;
        self.bitindex &= 7;
        rval as u32
    }
}

// ---- parse.c: простые функции ----

/// C: `set_pointer(fr, backstep)` (parse.c:61):
/// `wordpointer = bsbuf + ssize - backstep`, копирует хвост `bsbufold`.
pub fn set_pointer(fr: &mut Mpg123Handle, backstep: i64) {
    fr.wordpointer = (fr.ssize as i64 - backstep) as usize;
    if backstep != 0 {
        let src = (fr.fsizeold as i64 - backstep) as usize;
        let dst = fr.wordpointer;
        let (oslot, ooff, slot, off) = (fr.bsbufold_slot, fr.bsbufold_off, fr.bsbuf_slot, fr.bsbuf_off);
        for k in 0..backstep as usize {
            let b = fr.bsspace[oslot][ooff + src + k];
            fr.bsspace[slot][off + dst + k] = b;
        }
    }
    fr.bitindex = 0;
}

/// C: `frame_bitrate(fr)` = `tabsel_123[lsf][lay-1][bitrate_index]`
/// (при lay вне 1..=3 — 0 вместо C-UB).
pub fn frame_bitrate(fr: &Mpg123Handle) -> i32 {
    tabsel_at(fr.lsf, fr.lay, fr.bitrate_index)
}

/// C: `frame_freq(fr)` = `freqs[sampling_frequency]` (гард → 0).
pub fn frame_freq(fr: &Mpg123Handle) -> i64 {
    match FREQS.get(fr.sampling_frequency as usize) {
        Some(&f) => f,
        None => 0,
    }
}

/// C: `compute_bpf(fr)` (parse.c): байт на фрейм (без padding).
/// lay1: `br*12000*4/(freq<<lsf)`; lay2/3: `br*144000/(freq<<lsf)`; иначе 1.0.
pub fn compute_bpf(fr: &Mpg123Handle) -> f64 {
    let freq = frame_freq(fr);
    match fr.lay {
        1 => {
            let mut bpf = tabsel_at(fr.lsf, 1, fr.bitrate_index) as f64;
            bpf *= 12000.0 * 4.0;
            bpf /= (freq << fr.lsf) as f64;
            bpf
        }
        2 | 3 => {
            let mut bpf = tabsel_at(fr.lsf, fr.lay, fr.bitrate_index) as f64;
            bpf *= 144000.0;
            bpf /= (freq << fr.lsf) as f64;
            bpf
        }
        _ => 1.0,
    }
}

/// C: `mpg123_spf(mh)`: NULL → `MPG123_ERR`; иначе `spf`, если `firsthead` задан.
pub fn mpg123_spf(mh: Option<&Mpg123Handle>) -> i32 {
    match mh {
        None => MPG123_ERR,
        Some(fr) => {
            if fr.firsthead != 0 {
                fr.spf as i32
            } else {
                MPG123_ERR
            }
        }
    }
}

/// C: `mpg123_tpf(fr)`: NULL/!firsthead → `MPG123_ERR` как double (−1.0);
/// иначе `bs[lay]/(freq<<lsf)`, bs={0,384,1152,1152} (гард lay → ERR).
pub fn mpg123_tpf(fr: Option<&Mpg123Handle>) -> f64 {
    const BS: [i64; 4] = [0, 384, 1152, 1152];
    match fr {
        None => MPG123_ERR as f64,
        Some(fr) => {
            if fr.firsthead == 0 || !(0..=3).contains(&fr.lay) {
                return MPG123_ERR as f64;
            }
            (BS[fr.lay as usize] as f64) / ((frame_freq(fr) << fr.lsf) as f64)
        }
    }
}

/// C: `get_songlen(fr, no)`: длина трека в секундах. При `no<0` — по
/// `filelen/compute_bpf`; без ридера или filelen<0 → 0.
pub fn get_songlen(fr: Option<&Mpg123Handle>, no: i32) -> i32 {
    let fr = match fr {
        None => return 0,
        Some(f) => f,
    };
    let mut no = no as f64;
    if no < 0.0 {
        if fr.rd.is_none() || fr.rd_filelen() < 0 {
            return 0;
        }
        no = fr.rd_filelen() as f64 / compute_bpf(fr);
    }
    (no * mpg123_tpf(Some(fr))) as i32
}

/// C: `header_mono(newhead)` (static): `HDR_CHANNEL_VAL == MPG_MD_MONO`.
pub fn header_mono(newhead: Ulong) -> bool {
    hdr_channel_val(newhead) as i32 == MPG_MD_MONO
}

/// C: `head_check(head)` (static).
pub fn head_check(head: Ulong) -> bool {
    if (head & HDR_SYNC) != HDR_SYNC
        || hdr_layer_val(head) == 0
        || hdr_bitrate_val(head) == 0xf
        || hdr_samplerate_val(head) == 0x3
    {
        return false;
    }
    true
}

/// C: `head_compatible(fred, bret)` (static).
pub fn head_compatible(fred: Ulong, bret: Ulong) -> bool {
    (fred & HDR_CMPMASK) == (bret & HDR_CMPMASK) && header_mono(fred) == header_mono(bret)
}

/// C: `bit_read_long(buf, &offset)` (static): 4 байта BE, offset += 4.
pub fn bit_read_long(buf: &[u8], offset: &mut i32) -> Ulong {
    let o = *offset as usize;
    let val = ((buf[o] as Ulong) << 24)
        | ((buf[o + 1] as Ulong) << 16)
        | ((buf[o + 2] as Ulong) << 8)
        | (buf[o + 3] as Ulong);
    *offset += 4;
    val
}

/// C: `bit_read_short(buf, &offset)` (static): 2 байта BE, offset += 2.
pub fn bit_read_short(buf: &[u8], offset: &mut i32) -> Word {
    let o = *offset as usize;
    let val = ((buf[o] as Word) << 8) | (buf[o + 1] as Word);
    *offset += 2;
    val
}

/// C-макрос `synchsafe_to_long(buf, res)`: 4 байта по 7 бит → 28-бит значение;
/// если хоть в одном байте стоит старший бит — false, `res` не тронут.
pub fn synchsafe_to_long(buf: &[u8], res: &mut u64) -> bool {
    if (buf[0] | buf[1] | buf[2] | buf[3]) & 0x80 != 0 {
        return false;
    }
    *res = ((buf[0] as u64) << 21) | ((buf[1] as u64) << 14) | ((buf[2] as u64) << 7) | (buf[3] as u64);
    true
}

// ---- локальные dedup-expanded хелперы из frame.c / index.c ----

/// C: `frame_gapless_init(fr, framecount, bskip, eskip)` (frame.c,
/// dedup-expanded): ставит gapless_frames/begin_s/end_s и обнуляет *_os.
pub fn frame_gapless_init(fr: &mut Mpg123Handle, framecount: MpgOff, bskip: MpgOff, eskip: MpgOff) {
    fr.gapless_frames = framecount;
    if fr.gapless_frames > 0 && bskip >= 0 && eskip >= 0 {
        fr.begin_s = bskip + GAPLESS_DELAY;
        fr.end_s = framecount * fr.spf - eskip + GAPLESS_DELAY;
    } else {
        fr.begin_s = 0;
        fr.end_s = 0;
    }
    fr.begin_os = 0;
    fr.end_os = 0;
    fr.fullend_os = 0;
}

/// C: `frame_fill_toc(fr, in)` (frame.c, dedup-expanded): копирует 100 байт TOC.
pub fn frame_fill_toc(fr: &mut Mpg123Handle, inp: &[u8]) -> i32 {
    if fr.xing_toc.is_none() {
        fr.xing_toc = Some(Box::new([0u8; 100]));
    }
    if let Some(toc) = fr.xing_toc.as_mut() {
        toc.copy_from_slice(&inp[..100]);
        return TRUE;
    }
    FALSE
}

/// C: `get_rva(fr, &peak, &gain)` (frame.c, dedup-expanded).
fn get_rva(fr: &Mpg123Handle, peak: &mut f64, gain: &mut f64) -> i32 {
    let mut p = -1.0f64;
    let mut g = 0.0f64;
    let mut ret = 0;
    if fr.p.rva != 0 {
        let mut rt = 0;
        if fr.p.rva == 2 && fr.rva.level[1] != -1 {
            rt = 1;
        }
        if fr.rva.level[rt] != -1 {
            p = fr.rva.peak[rt] as f64;
            g = fr.rva.gain[rt] as f64;
            ret = 1;
        }
    }
    *peak = p;
    *gain = g;
    ret
}

/// C: `do_rva(fr)` (frame.c, dedup-expanded): громкость по RVA/outscale;
/// `make_decode_tables` — хук-поле (`None` = C NULL, проверка сохранена).
pub fn do_rva(fr: &mut Mpg123Handle) {
    let mut peak = 0.0f64;
    let mut gain = 0.0f64;
    let mut rvafact = 1.0f64;
    if get_rva(fr, &mut peak, &mut gain) != 0 {
        rvafact = 10f64.powf(gain / 20.0);
    }
    let mut newscale = fr.p.outscale * rvafact;
    if peak * newscale > 1.0 {
        newscale = 1.0 / peak;
    }
    if newscale != fr.lastscale || fr.decoder_change != 0 {
        fr.lastscale = newscale;
        if let Some(mdt) = fr.make_decode_tables {
            mdt(fr);
        }
    }
}

/// C: `fi_add(&fr->index, pos)` (index.c, dedup-expanded).
pub fn fi_add(index: &mut FrameIndex, pos: MpgOff) {
    index.add(pos);
}

// ---- parse.c: Xing/LAME ----

/// Разбор `sscanf(nb+4, "%u.%u%s") >= 2` (check_lame_tag): ведущие
/// `major.minor` из байтов 4..9 имени (латиница, без NUL-терминатора).
fn parse_lame_version_major_minor(nb: &[u8; 9]) -> Option<(u32, u32)> {
    let s = &nb[4..];
    let mut i = 0usize;
    let mut major: u32 = 0;
    let mut any_major = false;
    while i < s.len() && s[i].is_ascii_digit() {
        major = major * 10 + (s[i] - b'0') as u32;
        any_major = true;
        i += 1;
    }
    if !any_major || i >= s.len() || s[i] != b'.' {
        return None;
    }
    i += 1;
    let mut minor: u32 = 0;
    let mut any_minor = false;
    while i < s.len() && s[i].is_ascii_digit() {
        minor = minor * 10 + (s[i] - b'0') as u32;
        any_minor = true;
        i += 1;
    }
    if !any_minor {
        return None;
    }
    Some((major, minor))
}

/// C: `check_lame_tag(fr)` (static, parse.c): Xing/Info-заголовок первого
/// фрейма. 1 = тег распознан (буфер переключается на хвосте), 0 = нет.
/// `check_bytes_left(n)` в C — `goto check_lame_tag_yes`; здесь замыкание.
pub fn check_lame_tag(fr: &mut Mpg123Handle) -> i32 {
    let lame_offset0: i32 = if fr.stereo == 2 {
        if fr.lsf != 0 {
            17
        } else {
            32
        }
    } else if fr.lsf != 0 {
        9
    } else {
        17
    };

    if fr.p.flags & MPG123_IGNORE_INFOFRAME != 0 {
        return 0;
    }
    if fr.framesize < lame_offset0 + 8 {
        return 0;
    }
    // only search for tag when all zero before it (apart from checksum)
    for i in 2..lame_offset0 {
        if fr.bs_byte(i as usize) != 0 {
            return 0;
        }
    }

    let is_info = fr.bs_byte(lame_offset0 as usize) == b'I'
        && fr.bs_byte(lame_offset0 as usize + 1) == b'n'
        && fr.bs_byte(lame_offset0 as usize + 2) == b'f'
        && fr.bs_byte(lame_offset0 as usize + 3) == b'o';
    let is_xing = fr.bs_byte(lame_offset0 as usize) == b'X'
        && fr.bs_byte(lame_offset0 as usize + 1) == b'i'
        && fr.bs_byte(lame_offset0 as usize + 2) == b'n'
        && fr.bs_byte(lame_offset0 as usize + 3) == b'g';
    if is_xing {
        fr.vbr = MPG123_VBR;
    } else if !is_info {
        return 0;
    }

    // Снимок тела кадра: в C читают по bsbuf; здесь буфер на время
    // парсинга не меняется (мутации — только поля handle).
    let snap_len = fr.framesize.max(0) as usize;
    let snap = fr.bs_copy(0, snap_len);

    let inner = |fr: &mut Mpg123Handle, snap: &[u8]| -> i32 {
        macro_rules! check_bytes_left {
            ($fr:expr, $off:expr, $n:expr) => {
                if $fr.framesize < $off + $n {
                    return 1; // goto check_lame_tag_yes
                }
            };
        }
        let mut lame_offset = lame_offset0 + 4;
        let xing_flags = bit_read_long(snap, &mut lame_offset);

        if xing_flags & 1 != 0 {
            check_bytes_left!(fr, lame_offset, 4);
            let long_tmp = bit_read_long(snap, &mut lame_offset);
            if fr.p.flags & MPG123_IGNORE_STREAMLENGTH == 0 {
                fr.track_frames = if (long_tmp as u64) > TRACK_MAX_FRAMES {
                    0
                } else {
                    long_tmp as MpgOff
                };
                if fr.p.flags & MPG123_GAPLESS != 0 {
                    let tf = fr.track_frames;
                    frame_gapless_init(fr, tf, 0, 0);
                }
            }
        }

        if xing_flags & 0x2 != 0 {
            check_bytes_left!(fr, lame_offset, 4);
            let long_tmp = bit_read_long(snap, &mut lame_offset);
            if fr.p.flags & MPG123_IGNORE_STREAMLENGTH == 0 && fr.rd_filelen() < 1 {
                let v = long_tmp as MpgOff + fr.audio_start;
                fr.rd_set_filelen(v);
            }
        }

        if xing_flags & 0x4 != 0 {
            check_bytes_left!(fr, lame_offset, 100);
            frame_fill_toc(fr, &snap[lame_offset as usize..lame_offset as usize + 100]);
            lame_offset += 100;
        }

        if xing_flags & 0x8 != 0 {
            check_bytes_left!(fr, lame_offset, 4);
            let _long_tmp = bit_read_long(snap, &mut lame_offset);
        }

        check_bytes_left!(fr, lame_offset, 24); // I'm interested in 24 B of extra info.

        if snap[lame_offset as usize] != 0 {
            let mut nb = [0u8; 9];
            nb.copy_from_slice(&snap[lame_offset as usize..lame_offset as usize + 9]);
            let mut gain_offset = 0.0f32;

            if nb[..4] == *b"LAME" {
                if let Some((major, minor)) = parse_lame_version_major_minor(&nb) {
                    // < 3.95 used 83 dB reference; we stick with 89, adding 6 dB.
                    if major < 3 || (major == 3 && minor < 95) {
                        gain_offset = 6.0;
                    }
                }
            }

            let mut replay_gain = [0.0f32; 2];
            lame_offset += 9;
            let lame_vbr = snap[lame_offset as usize] & 15;
            lame_offset += 1;
            fr.vbr = match lame_vbr {
                1 | 8 => MPG123_CBR,
                2 | 9 => MPG123_ABR,
                _ => MPG123_VBR,
            };
            lame_offset += 1; // skipping lowpass filter value
            lame_offset += 4; // peak placeholder in C

            for _ in 0..2 {
                let b = snap[lame_offset as usize];
                let gt = b >> 5;
                let origin = (b >> 2) & 0x7;
                let factor: f32 = if b & 0x2 != 0 { -0.1 } else { 0.1 };
                let gain = bit_read_short(snap, &mut lame_offset) & 0x1ff;
                if origin == 0 || gt < 1 || gt > 2 {
                    continue;
                }
                let slot = (gt - 1) as usize;
                replay_gain[slot] = factor * gain as f32;
                if origin == 3 {
                    replay_gain[slot] += gain_offset;
                }
            }

            for i in 0..2 {
                if fr.rva.level[i] <= 0 {
                    fr.rva.peak[i] = 0.0;
                    fr.rva.gain[i] = replay_gain[i];
                    fr.rva.level[i] = 0;
                }
            }

            lame_offset += 1; // skipping encoding flags byte
            if fr.vbr == MPG123_ABR {
                fr.abr_rate = snap[lame_offset as usize] as i32;
            }
            lame_offset += 1;

            let pad_in = ((snap[lame_offset as usize] as i32) << 4)
                | ((snap[lame_offset as usize + 1] as i32) >> 4);
            let pad_out = (((snap[lame_offset as usize + 1] as i32) << 8)
                | (snap[lame_offset as usize + 2] as i32))
                & 0xfff;
            lame_offset += 3;
            let _ = lame_offset;

            if fr.p.flags & MPG123_GAPLESS != 0 {
                let tf = fr.track_frames;
                frame_gapless_init(fr, tf, pad_in as MpgOff, pad_out as MpgOff);
            }
        }
        1
    };

    if inner(fr, &snap) == 0 {
        return 0;
    }

    // check_lame_tag_yes: switch buffer back ...
    fr.bsbuf_slot = fr.bsnum;
    fr.bsbuf_off = 512;
    fr.bsnum = (fr.bsnum + 1) & 1;
    1
}

// ---- parse.c: readahead / halfspeed / freeformat ----

/// C: `do_readahead(fr, newhead)` (static).
pub fn do_readahead(fr: &mut Mpg123Handle, newhead: Ulong) -> i32 {
    if !(fr.firsthead == 0 && (fr.rd_flags() & (READER_SEEKABLE | READER_BUFFERED)) != 0) {
        return PARSE_GOOD;
    }
    let start = fr.rd_tell();
    let oret = {
        let fs = fr.framesize as MpgOff;
        fr.rd_skip_bytes(fs)
    };
    if oret < 0 {
        return if oret == MPG123_NEED_MORE as MpgOff {
            PARSE_MORE
        } else {
            PARSE_ERR
        };
    }
    let mut nexthead: Ulong = 0;
    let hd = fr.rd_head_read(&mut nexthead);
    let back = fr.rd_tell() - start;
    if fr.rd_back_bytes(back) < 0 {
        return PARSE_ERR;
    }
    if hd == MPG123_NEED_MORE {
        return PARSE_MORE;
    }
    if hd == 0 {
        return PARSE_END;
    }
    if !head_check(nexthead) || !head_compatible(newhead, nexthead) {
        fr.oldhead = 0;
        if fr.rd_back_bytes(3) < 0 {
            return PARSE_ERR;
        }
        return PARSE_AGAIN;
    }
    PARSE_GOOD
}

/// C: `halfspeed_prepare(fr)` (static): сохранить кадр Layer III для повтора.
pub fn halfspeed_prepare(fr: &mut Mpg123Handle) {
    if fr.p.halfspeed != 0 && fr.lay == 3 {
        let n = (fr.ssize.max(0) as usize).min(fr.ssave.len());
        let data = fr.bs_copy(0, n);
        fr.ssave[..n].copy_from_slice(&data);
    }
}

/// C: `halfspeed_do(fr)` (static): 1 = повторить последний фрейм.
pub fn halfspeed_do(fr: &mut Mpg123Handle) -> i32 {
    if fr.p.halfspeed != 0 {
        if fr.halfphase != 0 {
            fr.to_decode = TRUE;
            fr.to_ignore = TRUE;
            fr.halfphase -= 1;
            fr.bitindex = 0;
            fr.wordpointer = 0;
            if fr.lay == 3 {
                let n = (fr.ssize.max(0) as usize).min(fr.ssave.len());
                let data: Vec<u8> = fr.ssave[..n].to_vec();
                fr.bs_write(0, &data);
            }
            if fr.error_protection != 0 {
                fr.crc = fr.getbits(16);
            }
            return 1;
        } else {
            fr.halfphase = fr.p.halfspeed as i32 - 1;
        }
    }
    0
}

/// C: `guess_freeformat_framesize(fr, oldhead)` (static).
pub fn guess_freeformat_framesize(fr: &mut Mpg123Handle, oldhead: Ulong) -> i32 {
    if fr.rd_flags() & (READER_SEEKABLE | READER_BUFFERED) == 0 {
        return PARSE_BAD;
    }
    let mut head: Ulong = 0;
    let ret = fr.rd_head_read(&mut head);
    if ret <= 0 {
        return ret;
    }
    let mut i: i64 = 4;
    while i < (MAXFRAMESIZE + 4) as i64 {
        let ret = fr.rd_head_shift(&mut head);
        if ret <= 0 {
            return ret;
        }
        if (head & HDR_SAMEMASK) == (oldhead & HDR_SAMEMASK) {
            let _ = fr.rd_back_bytes(i + 1);
            fr.framesize = (i - 3) as i32;
            return PARSE_GOOD;
        }
        i += 1;
    }
    let _ = fr.rd_back_bytes(i);
    PARSE_BAD
}

/// C: `decode_header(fr, newhead, &freeformat_count)` (static):
/// поля заголовка в handle; требуемый `head_check` перед вызовом —
/// ответственность вызывающего (как в C). Lay≠3 → `PARSE_BAD`
/// (switch в компактной сборке содержит только case 3).
pub fn decode_header(fr: &mut Mpg123Handle, newhead: Ulong, freeformat_count: &mut i32) -> i32 {
    fr.lay = 4 - hdr_layer_val(newhead) as i32;

    if hdr_version_val(newhead) & 0x2 != 0 {
        fr.lsf = if hdr_version_val(newhead) & 0x1 != 0 { 0 } else { 1 };
        fr.sampling_frequency = hdr_samplerate_val(newhead) as i32 + fr.lsf * 3;
        fr.mpeg25 = 0;
    } else {
        fr.sampling_frequency = 6 + hdr_samplerate_val(newhead) as i32;
        fr.mpeg25 = 1;
        fr.lsf = 1;
    }

    fr.error_protection = (hdr_crc_val(newhead) ^ 0x1) as i32;
    fr.bitrate_index = hdr_bitrate_val(newhead) as i32;
    fr.padding = hdr_padding_val(newhead) as i32;
    fr.extension = hdr_private_val(newhead) as i32;
    fr.mode = hdr_channel_val(newhead) as i32;
    fr.mode_ext = hdr_chanex_val(newhead) as i32;
    fr.copyright = hdr_copyright_val(newhead) as i32;
    fr.original = hdr_original_val(newhead) as i32;
    fr.emphasis = hdr_emphasis_val(newhead) as i32;
    fr.freeformat = if newhead & HDR_BITRATE == 0 { TRUE } else { FALSE };
    fr.stereo = if fr.mode == MPG_MD_MONO { 1 } else { 2 };

    if fr.freeformat != 0 {
        if fr.freeformat_framesize < 0 {
            *freeformat_count += 1;
            if *freeformat_count > 5 {
                return PARSE_BAD;
            }
            let ret = guess_freeformat_framesize(fr, newhead);
            if ret == PARSE_GOOD {
                fr.freeformat_framesize = (fr.framesize - fr.padding) as i64;
            } else {
                return ret;
            }
        } else {
            fr.framesize = (fr.freeformat_framesize + fr.padding as i64) as i32;
        }
    }

    match fr.lay {
        3 => {
            fr.spf = if fr.lsf != 0 { 576 } else { 1152 };
            fr.do_layer = Some(do_layer3 as LayerFn);
            if fr.lsf != 0 {
                fr.ssize = if fr.stereo == 1 { 9 } else { 17 };
            } else {
                fr.ssize = if fr.stereo == 1 { 17 } else { 32 };
            }
            if fr.error_protection != 0 {
                fr.ssize += 2;
            }
            if fr.freeformat == 0 {
                fr.framesize = layer23_framesize(fr.bitrate_index, fr.lsf, fr.sampling_frequency, fr.padding);
            }
        }
        _ => return PARSE_BAD,
    }

    if fr.framesize > MAXFRAMESIZE {
        return PARSE_BAD;
    }
    PARSE_GOOD
}

/// C: `forget_head_shift(fr, &newhead, forget)` (static).
pub fn forget_head_shift(fr: &mut Mpg123Handle, newheadp: &mut Ulong, forget: bool) -> i32 {
    let ret = fr.rd_head_shift(newheadp);
    if ret <= 0 {
        return ret;
    }
    // Forget buffered data early to speed up resync in feed readers;
    // keep the last 4 bytes so the header can be re-read.
    if forget {
        let has = fr.rd.as_ref().map(|r| r.has_forget()).unwrap_or(false);
        if has && fr.rd_back_bytes(4) == 0 {
            fr.rd_forget_if();
            let _ = fr.rd_back_bytes(-4);
        }
    }
    ret
}

// ---- parse.c: ID3 ----

/// C: `parse_new_id3(fr, first4bytes)`: скип ID3v2-тега.
/// C-особенность сохранена: footer (флаг 16) скипается `length` байтами
/// повторно, а не 10.
pub fn parse_new_id3(fr: &mut Mpg123Handle, first4bytes: Ulong) -> i32 {
    let mut buf = [0u8; 6];
    let mut ret: i32 = 1;
    let major = (first4bytes & 0xff) as u8;
    if major == 0xff {
        return 0;
    }
    let ret2 = fr.rd_read_frame_body(&mut buf);
    if ret2 < 0 {
        return ret2;
    }
    if buf[0] == 0xff {
        return 0;
    }
    let flags = buf[1];
    let mut length: u64 = 0;
    if !synchsafe_to_long(&buf[2..], &mut length) {
        return 0;
    }
    let r = fr.rd_skip_bytes(length as MpgOff);
    if r < 0 {
        ret = r as i32;
    }
    if ret > 0 && (flags & 16) != 0 {
        let r2 = fr.rd_skip_bytes(length as MpgOff); // C: length again (not 10)
        if r2 < 0 {
            ret = r2 as i32;
        }
    }
    ret
}

/// C: `handle_id3v2(fr, newhead)` (static).
pub fn handle_id3v2(fr: &mut Mpg123Handle, newhead: Ulong) -> i32 {
    fr.oldhead = 0;
    let ret = parse_new_id3(fr, newhead);
    if ret < 0 {
        return ret;
    }
    PARSE_AGAIN
}

/// C: `skip_junk(fr, &newhead, &headcount)` (static): начальный мусор/теги.
pub fn skip_junk(fr: &mut Mpg123Handle, newheadp: &mut Ulong, headcount: &mut i64) -> i32 {
    let mut freeformat_count: i32 = 0;
    let mut newhead = *newheadp;
    let mut forgetcount: u32 = 0;
    let mut limit: i64 = 65536;

    if (newhead & 0xffffff00) == 0x49443300 {
        return handle_id3v2(fr, newhead);
    }

    // RIFF headers at the beginning of MPEG streams.
    if newhead == (b'R' as Ulong) << 24 | (b'I' as Ulong) << 16 | (b'F' as Ulong) << 8 | b'F' as Ulong {
        let mut ret = fr.rd_head_read(&mut newhead);
        if ret <= 0 {
            return ret;
        }
        let data_magic: Ulong = (b'd' as Ulong) << 24 | (b'a' as Ulong) << 16 | (b't' as Ulong) << 8 | b'a' as Ulong;
        while newhead != data_magic {
            forgetcount += 1;
            if forgetcount > FORGET_INTERVAL {
                forgetcount = 0;
            }
            ret = forget_head_shift(fr, &mut newhead, forgetcount == 0);
            if ret <= 0 {
                return ret;
            }
        }
        ret = fr.rd_head_read(&mut newhead);
        if ret <= 0 {
            return ret;
        }
        fr.oldhead = 0;
        *newheadp = newhead;
        return PARSE_AGAIN;
    }

    *newheadp = 0;
    let mut ret: i32 = 0;
    if fr.p.resync_limit < 0 || fr.p.resync_limit > limit {
        limit = fr.p.resync_limit;
    }

    loop {
        *headcount += 1;
        if limit >= 0 && *headcount >= limit {
            break;
        }
        forgetcount += 1;
        if forgetcount > FORGET_INTERVAL {
            forgetcount = 0;
        }
        ret = forget_head_shift(fr, &mut newhead, forgetcount == 0);
        if ret <= 0 {
            return ret;
        }
        if head_check(newhead) {
            ret = decode_header(fr, newhead, &mut freeformat_count);
            if ret != 0 {
                break;
            }
        }
    }

    if ret < 0 {
        return ret;
    }
    if limit >= 0 && *headcount >= limit {
        return PARSE_END;
    }
    *newheadp = newhead;
    PARSE_GOOD
}

/// C: `wetwork(fr, &newhead)` (static): плохой заголовок — ID3v1/ID3v2/ресинк.
pub fn wetwork(fr: &mut Mpg123Handle, newheadp: &mut Ulong) -> i32 {
    let mut newhead = *newheadp;
    *newheadp = 0;

    // classic ID3 tags: "TAG" + 124 bytes.
    if (newhead & 0xffffff00) == ((b'T' as Ulong) << 24 | (b'A' as Ulong) << 16 | (b'G' as Ulong) << 8) {
        fr.id3buf[0] = ((newhead >> 24) & 0xff) as u8;
        fr.id3buf[1] = ((newhead >> 16) & 0xff) as u8;
        fr.id3buf[2] = ((newhead >> 8) & 0xff) as u8;
        fr.id3buf[3] = (newhead & 0xff) as u8;
        let mut tmp = [0u8; 124];
        let r = fr.rd_fullread(&mut tmp);
        if r < 0 {
            return r as i32;
        }
        fr.id3buf[4..128].copy_from_slice(&tmp);
        fr.metaflags |= MPG123_NEW_ID3 | MPG123_ID3;
        fr.rd_or_flags(READER_ID3TAG);
        return PARSE_AGAIN;
    }

    if (newhead & 0xffffff00) == 0x49443300 {
        // C: *newheadp уже обнулён в начале wetwork — не восстанавливаем.
        return handle_id3v2(fr, newhead);
    }

    if fr.p.flags & MPG123_NO_RESYNC == 0 {
        let limit = fr.p.resync_limit;
        let mut forgetcount: u32 = 0;
        fr.bitreservoir = 0;
        let mut try_count: i64 = 0;
        let mut ret: i32;
        loop {
            try_count += 1;
            if limit >= 0 && try_count >= limit {
                break;
            }
            forgetcount += 1;
            if forgetcount > FORGET_INTERVAL {
                forgetcount = 0;
            }
            ret = forget_head_shift(fr, &mut newhead, forgetcount == 0);
            if ret <= 0 {
                *newheadp = newhead;
                return if ret != 0 { ret } else { PARSE_END };
            }
            if head_check(newhead) {
                break;
            }
        }
        *newheadp = newhead;
        if limit >= 0 && try_count >= limit {
            fr.err = MPG123_RESYNC_FAIL;
            return PARSE_ERR;
        }
        fr.oldhead = 0;
        return PARSE_RESYNC;
    }

    fr.err = MPG123_OUT_OF_SYNC;
    PARSE_ERR
}

// ---- parse.c: read_frame ----

/// C: `read_frame(fr)` (parse.c): 1 = фрейм прочитан, ≤0 = ошибка/конец.
/// Goto-структура C передана помеченными блоками:
/// `bad` (хвост `read_frame_bad`), `read_again`, `init_resync`.
pub fn read_frame(fr: &mut Mpg123Handle) -> i32 {
    let mut freeformat_count: i32 = 0;
    let oldsize = fr.framesize;
    let oldphase = fr.halfphase;
    let mut headcount: i64 = 0;

    fr.fsizeold = fr.framesize;

    if halfspeed_do(fr) == 1 {
        return 1;
    }

    #[allow(unused_assignments)]
    let mut ret: i32 = 0;
    'bad: {
        'read_again: loop {
            fr.rd_forget_if();

            let mut newhead: Ulong = 0;
            ret = fr.rd_head_read(&mut newhead);
            if ret <= 0 {
                break 'bad;
            }

            'init_resync: loop {
                if fr.firsthead == 0 && !head_check(newhead) {
                    ret = skip_junk(fr, &mut newhead, &mut headcount);
                    if ret < 0 {
                        break 'bad;
                    } else if ret == PARSE_AGAIN {
                        continue 'read_again;
                    } else if ret == PARSE_RESYNC {
                        continue 'init_resync;
                    } else if ret == PARSE_END {
                        ret = 0;
                        break 'bad;
                    }
                }

                ret = if head_check(newhead) {
                    decode_header(fr, newhead, &mut freeformat_count)
                } else {
                    FALSE
                };
                if ret < 0 {
                    break 'bad;
                } else if ret == PARSE_AGAIN {
                    continue 'read_again;
                } else if ret == PARSE_RESYNC {
                    continue 'init_resync;
                } else if ret == PARSE_END {
                    ret = 0;
                    break 'bad;
                }

                if ret == PARSE_BAD {
                    ret = wetwork(fr, &mut newhead);
                    if ret < 0 {
                        break 'bad;
                    } else if ret == PARSE_AGAIN {
                        continue 'read_again;
                    } else if ret == PARSE_RESYNC {
                        continue 'init_resync;
                    } else if ret == PARSE_END {
                        ret = 0;
                        break 'bad;
                    }
                    if ret != PARSE_GOOD {
                        break 'bad;
                    }
                }

                if fr.firsthead == 0 {
                    ret = do_readahead(fr, newhead);
                    if ret < 0 {
                        let _ = fr.rd_back_bytes(4);
                        break 'bad;
                    } else if ret == PARSE_AGAIN {
                        continue 'read_again;
                    } else if ret == PARSE_RESYNC {
                        continue 'init_resync;
                    } else if ret == PARSE_END {
                        ret = 0;
                        break 'bad;
                    }
                }
                break 'init_resync;
            }

            // valid header: read the frame body into bsspace[bsnum]+512.
            let framepos = fr.rd_tell() - 4;
            let newbuf_slot = fr.bsnum;
            let framesize = fr.framesize.max(0) as usize;
            let mut body = vec![0u8; framesize];
            ret = fr.rd_read_frame_body(&mut body);
            if ret < 0 {
                break 'bad;
            }
            fr.bs_write_slot(newbuf_slot, 512, &body);

            fr.bsbufold_slot = fr.bsbuf_slot;
            fr.bsbufold_off = fr.bsbuf_off;
            fr.bsbuf_slot = newbuf_slot;
            fr.bsbuf_off = 512;
            fr.bsnum = (fr.bsnum + 1) & 1;

            if fr.firsthead == 0 {
                fr.firsthead = newhead;
                if fr.num < 0 {
                    fr.audio_start = framepos;
                    // only check for LAME tag at beginning of whole stream
                    if fr.lay == 3 && check_lame_tag(fr) == 1 {
                        fr.rd_forget_if();
                        fr.oldhead = 0;
                        continue 'read_again;
                    }
                    do_rva(fr);
                }
            }

            fr.bitindex = 0;
            fr.wordpointer = 0;

            fr.mean_frames += 1;
            if fr.mean_frames != 0 {
                fr.mean_framesize = ((fr.mean_frames - 1) as f64 * fr.mean_framesize
                    + compute_bpf(fr))
                    / fr.mean_frames as f64;
            }

            fr.num += 1;

            if (fr.state_flags & FRAME_FRANKENSTEIN) == 0
                && ((fr.track_frames > 0 && fr.num >= fr.track_frames)
                    || (fr.gapless_frames > 0 && fr.num >= fr.gapless_frames))
            {
                fr.state_flags |= FRAME_FRANKENSTEIN;
            }

            halfspeed_prepare(fr);
            fr.input_offset = framepos;

            if (fr.state_flags & FRAME_ACCURATE) != 0 && fr.index.is_next(fr.num) {
                fi_add(&mut fr.index, framepos);
            }

            if fr.silent_resync > 0 {
                fr.silent_resync -= 1;
            }

            fr.rd_forget_if();
            fr.to_decode = TRUE;
            fr.to_ignore = TRUE;
            if fr.error_protection != 0 {
                fr.crc = fr.getbits(16);
            }

            if fr.header_change < 2 {
                fr.header_change = 2;
                if fr.oldhead != 0 {
                    if fr.oldhead == newhead {
                        fr.header_change = 0;
                    } else if head_compatible(fr.oldhead, newhead) {
                        fr.header_change = 1;
                    } else {
                        fr.state_flags |= FRAME_FRANKENSTEIN;
                    }
                } else if fr.firsthead != 0 && !head_compatible(fr.firsthead, newhead) {
                    fr.state_flags |= FRAME_FRANKENSTEIN;
                }
            }

            fr.oldhead = newhead;
            return 1;
        }
    }

    // read_frame_bad:
    fr.rd_forget_if();
    fr.silent_resync = 0;
    if fr.err == MPG123_OK {
        fr.err = MPG123_ERR_READER;
    }
    fr.framesize = oldsize;
    fr.halfphase = oldphase;
    ret
}

#[cfg(test)]
mod tests {
    use super::*;

    // MPEG1 Layer III, 128 kbps, 44100 Hz, stereo: 0xFFFB9000.
    const HEAD_L3_M1: Ulong = 0xFFFB_9000;
    // framesize тела = 128*144000/44100 - 4 = 417-4 = 413; полный фрейм 417.
    const L3_M1_BODY: usize = 413;
    const L3_M1_FULL: usize = 417;

    fn handle() -> Mpg123Handle {
        Mpg123Handle::default()
    }

    fn frame_bytes(head: Ulong, body_len: usize, fill: u8) -> Vec<u8> {
        let mut v = head.to_be_bytes().to_vec();
        v.extend(std::iter::repeat(fill).take(body_len));
        v
    }

    #[test]
    fn head_check_and_compatible() {
        assert!(head_check(HEAD_L3_M1));
        assert!(!head_check(0xFFFB_9000 ^ HDR_SYNC)); // no sync
        assert!(!head_check(0xFFFB_F000)); // bitrate idx 15
        assert!(!head_check(0xFFFB_9C00)); // samplerate idx 3 (0x90 -> 0x9C: sr bits 11)
        assert!(!head_check(0xFFF9_9000)); // layer bits 00
        assert!(head_compatible(HEAD_L3_M1, HEAD_L3_M1));
        // другой битрейт — совместимы (не в CMPMASK); другой samplerate — нет
        assert!(head_compatible(HEAD_L3_M1, 0xFFFB_A000));
        assert!(!head_compatible(HEAD_L3_M1, 0xFFFB_9400));
        assert!(!header_mono(HEAD_L3_M1));
        assert!(header_mono(0xFFFB_90C0)); // channel=11 mono
    }

    #[test]
    fn decode_header_mpeg1_layer3() {
        let mut fr = handle();
        let mut ffc = 0;
        assert_eq!(decode_header(&mut fr, HEAD_L3_M1, &mut ffc), PARSE_GOOD);
        assert_eq!(fr.lay, 3);
        assert_eq!(fr.lsf, 0);
        assert_eq!(fr.mpeg25, 0);
        assert_eq!(fr.sampling_frequency, 0);
        assert_eq!(fr.bitrate_index, 9);
        assert_eq!(fr.error_protection, 0);
        assert_eq!(fr.mode, 0);
        assert_eq!(fr.stereo, 2);
        assert_eq!(fr.spf, 1152);
        assert_eq!(fr.ssize, 32);
        assert_eq!(fr.framesize, L3_M1_BODY as i32);
        assert_eq!(frame_bitrate(&fr), 128);
        assert_eq!(frame_freq(&fr), 44100);
        assert!(fr.do_layer.is_some());
        // mpg123_tpf / spf
        fr.firsthead = HEAD_L3_M1;
        assert_eq!(mpg123_spf(Some(&fr)), 1152);
        assert!((mpg123_tpf(Some(&fr)) - 1152.0 / 44100.0).abs() < 1e-12);
        assert_eq!(mpg123_spf(None), MPG123_ERR);
        assert_eq!(mpg123_tpf(None), MPG123_ERR as f64);
    }

    #[test]
    fn decode_header_mpeg2_layer3_and_crc() {
        // MPEG2 L3, bitrate idx 8 (64k), 22050 Hz, CRC present:
        // CRC-бит — LSB второго байта (0xF2), не третьего.
        let mut fr = handle();
        let mut ffc = 0;
        assert_eq!(decode_header(&mut fr, 0xFFF2_8000, &mut ffc), PARSE_GOOD);
        assert_eq!(fr.lsf, 1);
        assert_eq!(fr.sampling_frequency, 3);
        assert_eq!(fr.spf, 576);
        assert_eq!(fr.ssize, 19); // 17 + 2 CRC
        assert_eq!(fr.error_protection, 1);
        assert_eq!(fr.framesize, 204); // 64*144000/(22050<<1)=208, -4
        assert_eq!(samples_per_frame(3, 1), 576);
        assert_eq!(samples_per_frame(1, 0), 384);
        assert_eq!(samples_per_frame(2, 0), 1152);
    }

    #[test]
    fn decode_header_layer2_is_bad_faithful() {
        // В C switch только case 3: lay2 → PARSE_BAD, но поля уже выставлены.
        let mut fr = handle();
        let mut ffc = 0;
        assert_eq!(decode_header(&mut fr, 0xFFFC_9000, &mut ffc), PARSE_BAD);
        assert_eq!(fr.lay, 2);
        assert_eq!(frame_bitrate(&fr), 160); // MPEG1 L2 idx9=160 в таблице
    }

    #[test]
    fn compute_bpf_layers() {
        let mut fr = handle();
        fr.sampling_frequency = 0; // 44100
        fr.bitrate_index = 1; // 32k везде в MPEG1 idx1
        fr.lsf = 0;
        fr.lay = 1;
        assert!((compute_bpf(&fr) - 32.0 * 48000.0 / 44100.0).abs() < 1e-9);
        fr.lay = 2;
        assert!((compute_bpf(&fr) - 32.0 * 144000.0 / 44100.0).abs() < 1e-9);
        fr.lay = 3;
        assert!((compute_bpf(&fr) - 32.0 * 144000.0 / 44100.0).abs() < 1e-9);
        fr.lay = 0;
        assert_eq!(compute_bpf(&fr), 1.0);
        assert_eq!(layer23_framesize(9, 0, 0, 0), 413);
        assert_eq!(layer23_framesize(0, 0, 0, 0), -4); // 0*... +0-4 как C
    }

    #[test]
    fn synchsafe_and_bit_reads() {
        let mut res: u64 = 999;
        assert!(synchsafe_to_long(&[0, 0, 2, 3], &mut res));
        assert_eq!(res, (2 << 7) | 3);
        assert!(!synchsafe_to_long(&[0x80, 0, 0, 0], &mut res));
        assert_eq!(res, 259); // не тронут при false (как макрос C)
        let buf = [0x12u8, 0x34, 0x56, 0x78, 0x9A, 0xBC];
        let mut off = 0i32;
        assert_eq!(bit_read_long(&buf, &mut off), 0x12345678);
        assert_eq!(off, 4);
        assert_eq!(bit_read_short(&buf, &mut off), 0x9ABC);
        assert_eq!(off, 6);
    }

    #[test]
    fn read_frame_two_frames() {
        let mut data = frame_bytes(HEAD_L3_M1, L3_M1_BODY, 0x11);
        data.extend(frame_bytes(HEAD_L3_M1, L3_M1_BODY, 0x22));
        let mut fr = handle();
        fr.rd = Some(Box::new(MemoryReader::new(data)));
        assert_eq!(read_frame(&mut fr), 1);
        assert_eq!(fr.firsthead, HEAD_L3_M1);
        assert_eq!(fr.num, 0);
        assert_eq!(fr.framesize, L3_M1_BODY as i32);
        assert_eq!(fr.input_offset, 0);
        assert_eq!(fr.header_change, 2); // первый кадр: oldhead=0, firsthead совместим
        assert_eq!(fr.bs_byte(0), 0x11);
        assert_eq!(read_frame(&mut fr), 1);
        assert_eq!(fr.num, 1);
        assert_eq!(fr.input_offset, L3_M1_FULL as i64);
        assert_eq!(fr.bs_byte(0), 0x22);
    }

    #[test]
    fn read_frame_lame_info_discarded() {
        // Info-фрейм: "Info"@32, flags=1 (frames), track_frames=12345; затем настоящий кадр.
        let mut body = vec![0u8; L3_M1_BODY];
        body[32..36].copy_from_slice(b"Info");
        body[36..40].copy_from_slice(&1u32.to_be_bytes());
        body[40..44].copy_from_slice(&12345u32.to_be_bytes());
        let mut data = HEAD_L3_M1.to_be_bytes().to_vec();
        data.extend(body);
        data.extend(frame_bytes(HEAD_L3_M1, L3_M1_BODY, 0x33));
        let mut fr = handle();
        fr.rd = Some(Box::new(MemoryReader::new(data)));
        assert_eq!(read_frame(&mut fr), 1);
        assert_eq!(fr.track_frames, 12345);
        assert_eq!(fr.num, 0);
        assert_eq!(fr.bs_byte(0), 0x33);
    }

    #[test]
    fn read_frame_skips_id3v2() {
        // "ID3" ver3 rev0 flags0, synchsafe len=5, 5 байт тега, затем 2 кадра.
        let mut data = vec![b'I', b'D', b'3', 3, 0, 0, 0, 0, 0, 5];
        data.extend([9u8; 5]);
        data.extend(frame_bytes(HEAD_L3_M1, L3_M1_BODY, 0x44));
        data.extend(frame_bytes(HEAD_L3_M1, L3_M1_BODY, 0x44));
        let mut fr = handle();
        fr.rd = Some(Box::new(MemoryReader::new(data)));
        assert_eq!(read_frame(&mut fr), 1);
        assert_eq!(fr.num, 0);
        assert_eq!(fr.audio_start, 15); // 10 заголовок + 5 тег
        assert_eq!(fr.bs_byte(0), 0x44);
    }

    #[test]
    fn parse_new_id3_footer_quirk() {
        // flags bit4 (footer): C скипает length второй раз, а не 10.
        let mut data = vec![3u8, 16, 0, 0, 0, 4]; // rev, flags=16, len=4
        data.extend([7u8; 4]); // тег
        data.extend([8u8; 4]); // "footer" по C-скипу длиной 4
        data.extend([9u8; 3]);
        let mut fr = handle();
        fr.rd = Some(Box::new(MemoryReader::new(data)));
        let head = 0x4944_3303u32; // "ID3" + major 3 в младшем байте
        assert_eq!(parse_new_id3(&mut fr, head), 1);
        assert_eq!(fr.rd.as_mut().unwrap().tell(), 14); // 6 + 4 + 4
    }

    #[test]
    fn wetwork_tag() {
        let mut data = vec![0u8; 4];
        data.extend([b'x'; 124]);
        let mut fr = handle();
        fr.rd = Some(Box::new(MemoryReader::new(data)));
        let mut head: Ulong = 0x5441_4700; // "TAG\0"
        assert_eq!(wetwork(&mut fr, &mut head), PARSE_AGAIN);
        assert_eq!(&fr.id3buf[0..3], b"TAG");
        assert_eq!(fr.metaflags & MPG123_NEW_ID3, MPG123_NEW_ID3);
        assert_eq!(fr.rd_flags() & READER_ID3TAG, READER_ID3TAG);
    }

    #[test]
    fn halfspeed_repeat() {
        let mut fr = handle();
        fr.p.halfspeed = 2;
        fr.lay = 3;
        fr.ssize = 17;
        fr.bs_write(0, &[0xABu8; 17]);
        halfspeed_prepare(&mut fr);
        assert_eq!(&fr.ssave[..17], &[0xAB; 17]);
        // первый вызов: ставит фазу, второй: повтор кадра
        assert_eq!(halfspeed_do(&mut fr), 0);
        assert_eq!(fr.halfphase, 1);
        fr.bs_write(0, &[0xCDu8; 17]);
        assert_eq!(halfspeed_do(&mut fr), 1);
        assert_eq!(fr.bs_byte(0), 0xAB);
        assert_eq!(fr.to_decode, TRUE);
    }

    #[test]
    fn set_pointer_and_getbits() {
        let mut fr = handle();
        fr.ssize = 10;
        fr.fsizeold = 8;
        fr.bsbuf_slot = 0;
        fr.bsbuf_off = 512;
        fr.bsbufold_slot = 1;
        fr.bsbufold_off = 512;
        for i in 0..8u8 {
            fr.bsspace[1][512 + i as usize] = 0xF0 + i;
        }
        set_pointer(&mut fr, 3);
        assert_eq!(fr.wordpointer, 7);
        assert_eq!(fr.bs_byte(7), 0xF5);
        assert_eq!(fr.bs_byte(9), 0xF7);
        assert_eq!(fr.bitindex, 0);
        // getbits(fr,16): первые 2 байта окна
        fr.wordpointer = 0;
        fr.bs_write(0, &[0xAB, 0xCD, 0xEF]);
        assert_eq!(fr.getbits(16), 0xABCD);
        assert_eq!(fr.wordpointer, 2);
    }

    #[test]
    fn songlen_and_spf_null() {
        assert_eq!(get_songlen(None, 10), 0);
        let mut fr = handle();
        fr.lay = 3;
        fr.bitrate_index = 9;
        fr.firsthead = 0; // tpf → ERR(−1.0)
        assert_eq!(get_songlen(Some(&fr), 100), -100);
        fr.firsthead = HEAD_L3_M1;
        fr.spf = 1152;
        fr.rd = Some(Box::new(MemoryReader::new(vec![0u8; 41700])));
        // no<0: frames = filelen/bpf; bpf(128k,44100)=417.96..; tpf=1152/44100
        let expect = (41700.0 / (128.0 * 144000.0 / 44100.0) * (1152.0 / 44100.0)) as i32;
        assert_eq!(get_songlen(Some(&fr), -1), expect);
    }

    #[test]
    fn gapless_and_toc_real() {
        let mut fr = handle();
        fr.spf = 1152;
        frame_gapless_init(&mut fr, 100, 10, 20);
        assert_eq!(fr.gapless_frames, 100);
        assert_eq!(fr.begin_s, 10 + GAPLESS_DELAY);
        assert_eq!(fr.end_s, 100 * 1152 - 20 + GAPLESS_DELAY);
        assert_eq!(frame_fill_toc(&mut fr, &[7u8; 100]), TRUE);
        assert_eq!(fr.xing_toc.unwrap()[0], 7);
    }

    #[test]
    fn frame_index_add_shrink() {
        let mut fi = FrameIndex::default();
        assert_eq!(fi.resize(2), 0);
        fi.add(100);
        assert!(fi.is_next(1));
        fi.add(200);
        assert_eq!(fi.fill, 2);
        fi.add(300); // full → shrink (step=2, fill=1), framenum=2 == next(1*2) → add
        assert_eq!(fi.step, 2);
        assert_eq!(fi.fill, 2);
        assert_eq!(fi.data[0], 100);
        assert_eq!(fi.data[1], 300);
    }

    #[test]
    fn do_layer3_adapter_silent_frame() {
        // decode_header ставит fn-указатель настоящего адаптера (не заглушку).
        let mut fr = handle();
        let mut ffc = 0;
        assert_eq!(decode_header(&mut fr, HEAD_L3_M1, &mut ffc), PARSE_GOOD);
        assert!(fr.layer3_state.is_none());
        // Тело кадра — нули (bsbuf указывает в bsspace[1]+0 по Default,
        // слот уже нулевой): side-info с big_values=0 -> maxb=0,
        // IMDCT в B060 не зовётся, clip=0. Вызываем через назначенный
        // decode_header fn-указатель, а не напрямую.
        let f = fr.do_layer.expect("do_layer назначен decode_header");
        assert_eq!(f(&mut fr), 0);
        // Состояние B060 создано и инициализировано (gainpow2 заполнен).
        let st = fr.layer3_state.as_ref().expect("layer3_state создан");
        assert_eq!(st.down_sample_sblimit, 32);
        assert!(st.gainpow2.iter().all(|&g| g > 0.0 && g.is_finite()));
        assert_eq!(st.stereo, 2);
        assert_eq!(st.framesize, fr.framesize);
        // bitreservoir: framesize - ssize = 413 - 32, синхронизирован обратно.
        assert_eq!(fr.bitreservoir, 381);
        // Повторный вызов переиспользует то же состояние, не пересоздаёт.
        let ptr = st.as_ref() as *const w3_b060::Mpg123Handle;
        assert_eq!(do_layer3(&mut fr), 0);
        let st2 = fr.layer3_state.as_ref().unwrap();
        assert_eq!(st2.as_ref() as *const w3_b060::Mpg123Handle, ptr);
    }

    #[test]
    fn do_layer1_layer2_neutral_err() {
        // Крейтов layer1/layer2 в дереве нет: нейтральный Err, без паники.
        let mut fr = handle();
        fr.lay = 1;
        assert_eq!(do_layer1(&mut fr), MPG123_ERR);
        fr.lay = 2;
        assert_eq!(do_layer2(&mut fr), MPG123_ERR);
    }
}
