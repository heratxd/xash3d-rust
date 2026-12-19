//! Порт `libmpg/format.c` (435 строк) — компактный mpg123 (Uncle Mike,
//! GPL-3.0-or-later): подбор выходного аудиоформата (`frame_output_format`),
//! таблицы поддерживаемых rate/encoding, проверки caps (`mpg123_format*`),
//! пересчёты samples<->bytes и финальная постобработка буфера
//! (`conv_s16_to_u16` — единственная конверсия в этом билде: таблицы
//! encodings урезаны до двух 16-битных, 8-битных/float конвертеров в
//! исходнике нет).
//!
//! DEDUP: все типы состояния (`AudioFormat`, `Mpg123Parm`, `Mpg123Handle`,
//! `OutBuffer`, алиас `MpgOffT`) и константы из `mpg123.h`/`fmt123.h`/
//! `frame.h` определены локально минимально — только поля, нужные
//! `format.c`. При сведении с остальными libmpg-батчами (frame/parse/
//! mpg123) эти определения должны уступить место каноническим.

/// `mpg_off_t` из `mpg123.h` (`typedef long`).
///
/// DEDUP: локальный алиас на платформенный `c_long` (Linux x86_64 = `i64`,
/// Windows = `i32`, как C `long`).
pub type MpgOffT = std::ffi::c_long;

// ---------------------------------------------------------------------------
// Константы из mpg123.h / fmt123.h / frame.h (DEDUP: локальные копии)
// ---------------------------------------------------------------------------

/// `MPG123_RATES` (`fmt123.h`).
pub const MPG123_RATES: usize = 9;
/// `MPG123_ENCODINGS` (`fmt123.h`).
pub const MPG123_ENCODINGS: usize = 2;
/// `NUM_CHANNELS` (`frame.h`).
pub const NUM_CHANNELS: usize = 2;

/// `MPG123_MONO` (`enum mpg123_channelcount` в самом `format.c`).
pub const MPG123_MONO: i32 = 1;
/// `MPG123_STEREO` (`enum mpg123_channelcount` в самом `format.c`).
pub const MPG123_STEREO: i32 = 2;

// Коды ошибок (`enum mpg123_errors`, значения как в C).
/// `MPG123_ERR`.
pub const MPG123_ERR: i32 = -1;
/// `MPG123_OK`.
pub const MPG123_OK: i32 = 0;
/// `MPG123_BAD_OUTFORMAT`.
pub const MPG123_BAD_OUTFORMAT: i32 = 1;
/// `MPG123_BAD_CHANNEL`.
pub const MPG123_BAD_CHANNEL: i32 = 2;
/// `MPG123_BAD_RATE`.
pub const MPG123_BAD_RATE: i32 = 3;
/// `MPG123_BAD_HANDLE`.
pub const MPG123_BAD_HANDLE: i32 = 10;
/// `MPG123_BAD_PARS`.
pub const MPG123_BAD_PARS: i32 = 25;

// Флаги параметров (`enum mpg123_param_flags`).
/// `MPG123_FORCE_MONO` (битмаска 0x7: любой mono-режим).
pub const MPG123_FORCE_MONO: MpgOffT = 0x7;
/// `MPG123_FORCE_STEREO`.
pub const MPG123_FORCE_STEREO: MpgOffT = 0x8;
/// `MPG123_AUTO_RESAMPLE`.
pub const MPG123_AUTO_RESAMPLE: MpgOffT = 0x8000;

// Кодировки (`enum mpg123_enc_enum` из `fmt123.h`, значения как в C).
/// `MPG123_ENC_8 = 0x00f`.
pub const MPG123_ENC_8: i32 = 0x00f;
/// `MPG123_ENC_16 = 0x040`.
pub const MPG123_ENC_16: i32 = 0x040;
/// `MPG123_ENC_SIGNED = 0x080`.
pub const MPG123_ENC_SIGNED: i32 = 0x080;
/// `MPG123_ENC_SIGNED_16 = ENC_16|ENC_SIGNED|0x10` (0xD0).
pub const MPG123_ENC_SIGNED_16: i32 = MPG123_ENC_16 | MPG123_ENC_SIGNED | 0x10;
/// `MPG123_ENC_UNSIGNED_16 = ENC_16|0x20` (0x60).
pub const MPG123_ENC_UNSIGNED_16: i32 = MPG123_ENC_16 | 0x20;
/// `MPG123_ENC_UNSIGNED_8 = 0x01`.
pub const MPG123_ENC_UNSIGNED_8: i32 = 0x01;
/// `MPG123_ENC_SIGNED_8 = ENC_SIGNED|0x02` (0x82).
pub const MPG123_ENC_SIGNED_8: i32 = MPG123_ENC_SIGNED | 0x02;
/// `MPG123_ENC_ULAW_8 = 0x04`.
pub const MPG123_ENC_ULAW_8: i32 = 0x04;
/// `MPG123_ENC_ALAW_8 = 0x08`.
pub const MPG123_ENC_ALAW_8: i32 = 0x08;

/// Стандартные частоты (`my_rates` в `format.c`).
pub const MY_RATES: [MpgOffT; MPG123_RATES] = [
    8000, 11025, 12000, 16000, 22050, 24000, 32000, 44100, 48000,
];

/// Все кодировки этого билда (`my_encodings` в `format.c`).
pub const MY_ENCODINGS: [i32; MPG123_ENCODINGS] =
    [MPG123_ENC_SIGNED_16, MPG123_ENC_UNSIGNED_16];

/// Реально возможные кодировки (`good_encodings` в `format.c`).
pub const GOOD_ENCODINGS: [i32; 2] = [MPG123_ENC_SIGNED_16, MPG123_ENC_UNSIGNED_16];

/// Таблица `freqs` из `parse.c` (индекс — `sampling_frequency` хендла);
/// нужна `freq_fit` через `frame_freq`. DEDUP: локальная копия, каноническая
/// таблица при дедупликации живёт в parse-батче.
pub const FREQS: [MpgOffT; 9] = [44100, 48000, 32000, 22050, 24000, 16000, 11025, 12000, 8000];

// ---------------------------------------------------------------------------
// Локальные типы состояния (DEDUP, см. шапку модуля)
// ---------------------------------------------------------------------------

/// `audioformat_t` из `frame.h` — поля в том же порядке, что в C.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct AudioFormat {
    /// Финальная кодировка после постобработки.
    pub encoding: i32,
    /// Размер одного сэмпла в байтах.
    pub encsize: i32,
    /// Кодировка декодерного синта.
    pub dec_enc: i32,
    /// Размер одного декодерного сэмпла.
    pub dec_encsize: i32,
    pub channels: i32,
    pub rate: i32,
}

/// `audio_caps[ch][rate][enc]` из `mpg123_parm_t`: `char` в C — здесь `i8`,
/// ненулевое значение = формат разрешён. DEDUP-алиас.
pub type AudioCaps = [[[i8; MPG123_ENCODINGS]; MPG123_RATES + 1]; NUM_CHANNELS];

/// `mpg123_parm_t` из `frame.h` — все поля, как в C (в `format.c`
/// используются `flags`, `down_sample`, `audio_caps`).
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Mpg123Parm {
    pub verbose: i32,
    pub flags: MpgOffT,
    pub down_sample: i32,
    pub rva: i32,
    pub halfspeed: MpgOffT,
    pub doublespeed: MpgOffT,
    pub timeout: MpgOffT,
    pub audio_caps: AudioCaps,
    pub outscale: f64,
    pub resync_limit: MpgOffT,
    pub index_size: MpgOffT,
    pub preframes: MpgOffT,
    pub feedpool: MpgOffT,
    pub feedbuffer: MpgOffT,
}

/// `outbuffer_t` из `frame.h`, минимально для `format.c`: только `data`
/// и `fill` (поля `p`/`size`/`rdata` здесь не нужны и опущены — DEDUP).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct OutBuffer {
    pub data: Vec<u8>,
    /// Заполнено байт от начала `data` (`fill` в C).
    pub fill: usize,
}

/// Минимальный `mpg123_handle_t` (DEDUP): только поля, которые трогает
/// `format.c` (`stereo`, `sampling_frequency` для `frame_freq`, `p`, `af`,
/// `buffer`, `err`).
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Mpg123Handle {
    /// 1 = mono, 2 = stereo (как в C).
    pub stereo: i32,
    /// Индекс в [`FREQS`] (`sampling_frequency` в C).
    pub sampling_frequency: i32,
    pub p: Mpg123Parm,
    pub af: AudioFormat,
    pub buffer: OutBuffer,
    pub err: i32,
}

// ---------------------------------------------------------------------------
// Таблицы rate/encoding
// ---------------------------------------------------------------------------

/// `good_enc` (static): кодировка входит в `good_encodings` этого билда.
fn good_enc(enc: i32) -> bool {
    GOOD_ENCODINGS.iter().any(|&e| e == enc)
}

/// `mpg123_rates`: в C — указатели-выходы `list`/`number` (NULL допустим);
/// в Rust возвращается срез стандартных частот (длина = `MPG123_RATES`).
pub fn mpg123_rates() -> &'static [MpgOffT] {
    &MY_RATES
}

/// `mpg123_encodings`: срез реально возможных кодировок этого билда
/// (`good_encodings`, как в C; не `my_encodings`).
pub fn mpg123_encodings() -> &'static [i32] {
    &GOOD_ENCODINGS
}

/// `mpg123_encsize`: в этом билде всегда `sizeof(short)` (2), аргумент
/// игнорируется — как в C.
pub fn mpg123_encsize(encoding: i32) -> i32 {
    let _ = encoding;
    core::mem::size_of::<i16>() as i32
}

/// `rate2num` (static): индекс частоты в `MY_RATES` или -1.
fn rate2num(r: MpgOffT) -> i32 {
    for i in 0..MPG123_RATES {
        if MY_RATES[i] == r {
            return i as i32;
        }
    }
    -1
}

/// `enc2num` (static): индекс кодировки в `MY_ENCODINGS` или -1.
fn enc2num(encoding: i32) -> i32 {
    for i in 0..MPG123_ENCODINGS {
        if MY_ENCODINGS[i] == encoding {
            return i as i32;
        }
    }
    -1
}

/// `frame_freq` из `parse.c` (DEDUP-хелпер): частота кадра по индексу
/// `sampling_frequency` хендла. В C индекс не проверяется; в Rust
/// выход за таблицу паникует, как UB-аналог.
pub fn frame_freq(fr: &Mpg123Handle) -> MpgOffT {
    FREQS[fr.sampling_frequency as usize]
}

// ---------------------------------------------------------------------------
// Подбор выходного формата
// ---------------------------------------------------------------------------

/// `cap_fit` (static): ищет первую разрешённую кодировку в диапазоне
/// индексов `f0..f2` для каналов/частоты из `nf`; при успехе записывает
/// кодировку в `nf.encoding`.
/// Предусловие (в C — UB при нарушении): `nf.channels` в 1..=2,
/// `0 <= f0 <= f2 <= MPG123_ENCODINGS`.
fn cap_fit(fr: &Mpg123Handle, nf: &mut AudioFormat, f0: i32, f2: i32) -> bool {
    let c = nf.channels - 1;
    let rn = rate2num(nf.rate as MpgOffT);

    if rn >= 0 {
        for i in f0..f2 {
            if fr.p.audio_caps[c as usize][rn as usize][i as usize] != 0 {
                nf.encoding = MY_ENCODINGS[i as usize];
                return true;
            }
        }
    }
    false
}

/// `freq_fit` (static): частота кадра с учётом `down_sample`, затем
/// `cap_fit`; при `MPG123_AUTO_RESAMPLE` пробует `>>1` и ещё `>>1`.
fn freq_fit(fr: &Mpg123Handle, nf: &mut AudioFormat, f0: i32, f2: i32) -> bool {
    nf.rate = (frame_freq(fr) >> fr.p.down_sample) as i32;

    if cap_fit(fr, nf, f0, f2) {
        return true;
    }

    if fr.p.flags & MPG123_AUTO_RESAMPLE != 0 {
        nf.rate >>= 1;
        if cap_fit(fr, nf, f0, f2) {
            return true;
        }

        nf.rate >>= 1;
        if cap_fit(fr, nf, f0, f2) {
            return true;
        }
    }
    false
}

/// `frame_output_format`: подобрать выходной формат под constraints хендла.
/// Возврат: -1 (`MPG123_ERR`, в `fr.err` — `MPG123_BAD_OUTFORMAT`) — нет
/// подходящего формата; 0 — формат не изменился; 1 — формат изменился
/// (записан в `fr.af`, включая `encsize`/`dec_enc`/`dec_encsize`).
pub fn frame_output_format(fr: &mut Mpg123Handle) -> i32 {
    let f0: i32 = 0;
    let f2: i32 = MPG123_ENCODINGS as i32;
    let mut nf = AudioFormat::default();

    // new format, encoding comes later
    nf.channels = fr.stereo;

    // force stereo is stronger
    if fr.p.flags & MPG123_FORCE_MONO != 0 {
        nf.channels = 1;
    }
    if fr.p.flags & MPG123_FORCE_STEREO != 0 {
        nf.channels = 2;
    }

    let mut found = freq_fit(fr, &mut nf, f0, 2); // try rates with 16bit
    if !found {
        // `f0 <= 2 ? 2 : f0` дословно из C (при f0=0 даёт пустой диапазон
        // 2..2 — вторая попытка в этом билде никогда не срабатывает).
        found = freq_fit(fr, &mut nf, if f0 <= 2 { 2 } else { f0 }, f2);
    }

    if !found {
        // try again with different stereoness
        if nf.channels == 2 && fr.p.flags & MPG123_FORCE_STEREO == 0 {
            nf.channels = 1;
        } else if nf.channels == 1 && fr.p.flags & MPG123_FORCE_MONO == 0 {
            nf.channels = 2;
        }

        found = freq_fit(fr, &mut nf, f0, 2);
        if !found {
            found = freq_fit(fr, &mut nf, if f0 <= 2 { 2 } else { f0 }, f2);
        }
    }

    if !found {
        fr.err = MPG123_BAD_OUTFORMAT;
        return MPG123_ERR;
    }

    // end: (метка `goto end` в C) — successful match, есть ли изменение?
    if nf.rate == fr.af.rate && nf.channels == fr.af.channels && nf.encoding == fr.af.encoding {
        return 0; // the same format as before
    }

    fr.af.rate = nf.rate;
    fr.af.channels = nf.channels;
    fr.af.encoding = nf.encoding;

    // cache the size of one sample in bytes
    fr.af.encsize = mpg123_encsize(fr.af.encoding);
    if fr.af.encsize < 1 {
        fr.err = MPG123_BAD_OUTFORMAT;
        return MPG123_ERR;
    }

    // decoder synth format: без high-precision синта signed 16 — базис
    // для всего выше 8 бит. (Ветка encsize > 2 в этом билде недостижима:
    // mpg123_encsize всегда возвращает 2 — как в C.)
    if fr.af.encsize > 2 {
        fr.af.dec_enc = MPG123_ENC_SIGNED_16;
    } else {
        fr.af.dec_enc = match fr.af.encoding {
            MPG123_ENC_UNSIGNED_16 => MPG123_ENC_SIGNED_16,
            enc => enc,
        };
    }

    fr.af.dec_encsize = mpg123_encsize(fr.af.dec_enc);

    1
}

// ---------------------------------------------------------------------------
// Caps по параметрам (parm-уровень)
// ---------------------------------------------------------------------------

/// `mpg123_fmt_none` (static): обнулить `audio_caps`.
/// NULL-ветка C (`mp` == NULL) в Rust — приватный хелпер с `Option`,
/// публичный уровень всегда передаёт действительный parm.
fn mpg123_fmt_none(mp: Option<&mut Mpg123Parm>) -> i32 {
    let Some(mp) = mp else {
        return MPG123_BAD_PARS;
    };
    mp.audio_caps = [[[0; MPG123_ENCODINGS]; MPG123_RATES + 1]; NUM_CHANNELS];
    MPG123_OK
}

/// `mpg123_fmt_all`: разрешить все хорошие кодировки на всех
/// частотах (`rate` в цикле — `0..MPG123_RATES+1`, как в C, т.е. включая
/// запасной слот `audio_caps[*][MPG123_RATES]`).
pub fn mpg123_fmt_all(mp: &mut Mpg123Parm) -> i32 {
    for ch in 0..NUM_CHANNELS {
        for rate in 0..MPG123_RATES + 1 {
            for enc in 0..MPG123_ENCODINGS {
                mp.audio_caps[ch][rate][enc] = good_enc(MY_ENCODINGS[enc]) as i8;
            }
        }
    }
    MPG123_OK
}

/// `mpg123_fmt` (static): разрешить формат `rate`/`channels`/`encodings`
/// (encodings — битмаска; совпадение проверяется как в C:
/// `(my_encodings[ie] & encodings) == my_encodings[ie]`).
fn mpg123_fmt(mp: Option<&mut Mpg123Parm>, rate: MpgOffT, channels: i32, encodings: i32) -> i32 {
    let mut ch = [0usize, 1usize];

    let Some(mp) = mp else {
        return MPG123_BAD_PARS;
    };

    if channels & (MPG123_MONO | MPG123_STEREO) == 0 {
        return MPG123_BAD_CHANNEL;
    }

    if channels & MPG123_STEREO == 0 {
        ch[1] = 0;
    } else if channels & MPG123_MONO == 0 {
        ch[0] = 1;
    }

    let ratei = rate2num(rate);
    if ratei < 0 {
        return MPG123_BAD_RATE;
    }

    for ic in 0..2 {
        for ie in 0..MPG123_ENCODINGS {
            if good_enc(MY_ENCODINGS[ie]) && (MY_ENCODINGS[ie] & encodings) == MY_ENCODINGS[ie] {
                mp.audio_caps[ch[ic]][ratei as usize][ie] = 1;
            }
        }
        if ch[0] == ch[1] {
            break; // no need to do it again
        }
    }

    MPG123_OK
}

/// `mpg123_fmt_support` (static): битмаска каналов (`MPG123_MONO`/
/// `MPG123_STEREO`), для которых разрешён `encoding` на частоте `rate`;
/// 0 при плохих rate/encoding или NULL-parm.
fn mpg123_fmt_support(mp: Option<&Mpg123Parm>, rate: MpgOffT, encoding: i32) -> i32 {
    let ratei = rate2num(rate);
    let enci = enc2num(encoding);

    let Some(mp) = mp else { return 0 };
    if ratei < 0 || enci < 0 {
        return 0;
    }

    let mut ch = 0;
    if mp.audio_caps[0][ratei as usize][enci as usize] != 0 {
        ch |= MPG123_MONO;
    }
    if mp.audio_caps[1][ratei as usize][enci as usize] != 0 {
        ch |= MPG123_STEREO;
    }
    ch
}

// ---------------------------------------------------------------------------
// Caps по хендлу (публичный уровень mpg123_format*)
// NULL-хендлы в C дают MPG123_BAD_HANDLE / 0; в Rust публичные функции
// принимают &mut/& хендл, NULL-ветки покрыты приватными хелперами выше.
// ---------------------------------------------------------------------------

/// `mpg123_format_none`: очистить caps хендла.
pub fn mpg123_format_none(mh: &mut Mpg123Handle) -> i32 {
    let r = mpg123_fmt_none(Some(&mut mh.p));
    if r != MPG123_OK {
        mh.err = r;
        return MPG123_ERR;
    }
    r
}

/// `mpg123_format_all`: разрешить все форматы этого билда.
pub fn mpg123_format_all(mh: &mut Mpg123Handle) -> i32 {
    let r = mpg123_fmt_all(&mut mh.p);
    if r != MPG123_OK {
        mh.err = r;
        return MPG123_ERR;
    }
    r
}

/// `mpg123_format`: разрешить один формат (rate/channels/encodings-маска).
pub fn mpg123_format(mh: &mut Mpg123Handle, rate: MpgOffT, channels: i32, encodings: i32) -> i32 {
    let r = mpg123_fmt(Some(&mut mh.p), rate, channels, encodings);
    if r != MPG123_OK {
        mh.err = r;
        return MPG123_ERR;
    }
    r
}

/// `mpg123_format_support`: каналы, для которых разрешён формат.
pub fn mpg123_format_support(mh: &Mpg123Handle, rate: MpgOffT, encoding: i32) -> i32 {
    mpg123_fmt_support(Some(&mh.p), rate, encoding)
}

// ---------------------------------------------------------------------------
// Пересчёты и инвалидация
// ---------------------------------------------------------------------------

/// `invalidate_format`: обнулить только `encoding`/`channels`/`rate`
/// (как в C: `encsize`/`dec_enc`/`dec_encsize` не трогаются).
pub fn invalidate_format(af: &mut AudioFormat) {
    af.encoding = 0;
    af.channels = 0;
    af.rate = 0;
}

/// `decoder_synth_bytes`: байт декодерного синта для `s` сэмпов.
pub fn decoder_synth_bytes(fr: &Mpg123Handle, s: MpgOffT) -> MpgOffT {
    s * fr.af.dec_encsize as MpgOffT * fr.af.channels as MpgOffT
}

/// `samples_to_bytes`: байт выходного буфера для `s` сэмпов (без ресемплинга).
pub fn samples_to_bytes(fr: &Mpg123Handle, s: MpgOffT) -> MpgOffT {
    s * fr.af.encsize as MpgOffT * fr.af.channels as MpgOffT
}

/// `bytes_to_samples`: сэмплов в `b` байтах; целочисленное деление как
/// в C (`b / encsize / channels`, последовательно). Предусловие:
/// `encsize`/`channels` ненулевые (в C деление на ноль — крах).
pub fn bytes_to_samples(fr: &Mpg123Handle, b: MpgOffT) -> MpgOffT {
    b / fr.af.encsize as MpgOffT / fr.af.channels as MpgOffT
}

/// `outblock_bytes`: байт для декодирования и постобработки `s` сэмпов
/// (берётся max из encsize/dec_encsize, как тернарный оператор в C).
pub fn outblock_bytes(fr: &Mpg123Handle, s: MpgOffT) -> MpgOffT {
    let encsize = if fr.af.encsize > fr.af.dec_encsize {
        fr.af.encsize
    } else {
        fr.af.dec_encsize
    };
    s * encsize as MpgOffT * fr.af.channels as MpgOffT
}

// ---------------------------------------------------------------------------
// Конверсия сэмплов (постобработка)
// ---------------------------------------------------------------------------

/// Один сэмпл s16 -> u16: `(sample + 32768) as u16`, как в C
/// (`(uint16_t)((long)sample + 32768)`; для диапазона s16 значение
/// всегда в [0, 65535], усечение не срабатывает).
pub fn s16_to_u16_sample(sample: i16) -> u16 {
    (sample as i32 + 32768) as u16
}

/// `conv_s16_to_u16` (static): in-place конверсия первых `fill/2`
/// сэмплов буфера из знакового 16-битного формата в беззнаковый
/// (native endian, как каст указателей в C). Хвостовой непарный байт
/// (при нечётном `fill`) не трогается — как в C.
fn conv_s16_to_u16(buf: &mut OutBuffer) {
    let count = buf.fill / core::mem::size_of::<i16>();
    for i in 0..count {
        let lo = 2 * i;
        let sample = i16::from_ne_bytes([buf.data[lo], buf.data[lo + 1]]);
        let u = s16_to_u16_sample(sample);
        buf.data[lo..lo + 2].copy_from_slice(&u.to_ne_bytes());
    }
}

/// `postprocess_buffer`: финальная конверсия буфера хендла по текущей
/// паре (`dec_enc`, `encoding`). В этом билде ветка одна:
/// signed16 -> unsigned16.
pub fn postprocess_buffer(fr: &mut Mpg123Handle) {
    let (dec_enc, encoding) = (fr.af.dec_enc, fr.af.encoding);
    match dec_enc {
        MPG123_ENC_SIGNED_16 => match encoding {
            MPG123_ENC_UNSIGNED_16 => conv_s16_to_u16(&mut fr.buffer),
            _ => {}
        },
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn handle(stereo: i32, sampling_frequency: i32) -> Mpg123Handle {
        let mut h = Mpg123Handle::default();
        h.stereo = stereo;
        h.sampling_frequency = sampling_frequency; // 0 -> 44100 Hz
        h
    }

    #[test]
    fn rates_and_encodings_tables() {
        assert_eq!(mpg123_rates(), &[8000, 11025, 12000, 16000, 22050, 24000, 32000, 44100, 48000]);
        assert_eq!(mpg123_encodings(), &[MPG123_ENC_SIGNED_16, MPG123_ENC_UNSIGNED_16]);
        assert_eq!(MPG123_ENC_SIGNED_16, 0xD0);
        assert_eq!(MPG123_ENC_UNSIGNED_16, 0x60);
        // encsize всегда 2, аргумент игнорируется
        assert_eq!(mpg123_encsize(MPG123_ENC_SIGNED_16), 2);
        assert_eq!(mpg123_encsize(12345), 2);
        assert_eq!(mpg123_encsize(0), 2);
    }

    #[test]
    fn fmt_all_and_support() {
        let mut h = handle(2, 0);
        assert_eq!(mpg123_format_all(&mut h), MPG123_OK);
        assert_eq!(mpg123_format_support(&h, 44100, MPG123_ENC_SIGNED_16), MPG123_MONO | MPG123_STEREO);
        assert_eq!(mpg123_format_support(&h, 48000, MPG123_ENC_UNSIGNED_16), MPG123_MONO | MPG123_STEREO);
        // плохие rate/encoding -> 0
        assert_eq!(mpg123_format_support(&h, 12345, MPG123_ENC_SIGNED_16), 0);
        assert_eq!(mpg123_format_support(&h, 44100, MPG123_ENC_UNSIGNED_8), 0);
    }

    #[test]
    fn fmt_none_clears_caps() {
        let mut h = handle(2, 0);
        assert_eq!(mpg123_format_all(&mut h), MPG123_OK);
        assert_ne!(mpg123_format_support(&h, 44100, MPG123_ENC_SIGNED_16), 0);
        assert_eq!(mpg123_format_none(&mut h), MPG123_OK);
        assert_eq!(mpg123_format_support(&h, 44100, MPG123_ENC_SIGNED_16), 0);
        // NULL-ветки приватных хелперов (C: mp == NULL)
        assert_eq!(mpg123_fmt_none(None), MPG123_BAD_PARS);
        assert_eq!(mpg123_fmt(None, 44100, MPG123_MONO, MPG123_ENC_SIGNED_16), MPG123_BAD_PARS);
        assert_eq!(mpg123_fmt_support(None, 44100, MPG123_ENC_SIGNED_16), 0);
    }

    #[test]
    fn fmt_single_channel_and_encoding_mask() {
        let mut h = handle(1, 0);
        let both = MPG123_ENC_SIGNED_16 | MPG123_ENC_UNSIGNED_16;
        assert_eq!(mpg123_format(&mut h, 44100, MPG123_MONO, both), MPG123_OK);
        assert_eq!(mpg123_format_support(&h, 44100, MPG123_ENC_SIGNED_16), MPG123_MONO);
        assert_eq!(mpg123_format_support(&h, 44100, MPG123_ENC_UNSIGNED_16), MPG123_MONO);
        assert_eq!(mpg123_format_support(&h, 22050, MPG123_ENC_SIGNED_16), 0);

        // только unsigned16-маска: signed16 не должен разрешиться
        // (0xD0 & 0x60 = 0x40 != 0xD0), unsigned16 — да.
        let mut h2 = handle(2, 0);
        assert_eq!(mpg123_format(&mut h2, 44100, MPG123_STEREO, MPG123_ENC_UNSIGNED_16), MPG123_OK);
        assert_eq!(mpg123_format_support(&h2, 44100, MPG123_ENC_UNSIGNED_16), MPG123_STEREO);
        assert_eq!(mpg123_format_support(&h2, 44100, MPG123_ENC_SIGNED_16), 0);
    }

    #[test]
    fn fmt_bad_channel_and_rate_set_err() {
        let mut h = handle(2, 0);
        assert_eq!(mpg123_format(&mut h, 44100, 0, MPG123_ENC_SIGNED_16), MPG123_ERR);
        assert_eq!(h.err, MPG123_BAD_CHANNEL);
        assert_eq!(mpg123_format(&mut h, 12345, MPG123_MONO, MPG123_ENC_SIGNED_16), MPG123_ERR);
        assert_eq!(h.err, MPG123_BAD_RATE);
    }

    #[test]
    fn output_format_basic_and_no_change() {
        let mut h = handle(2, 0);
        assert_eq!(mpg123_format_all(&mut h), MPG123_OK);
        invalidate_format(&mut h.af);
        assert_eq!(frame_output_format(&mut h), 1);
        assert_eq!(h.af.rate, 44100);
        assert_eq!(h.af.channels, 2);
        assert_eq!(h.af.encoding, MPG123_ENC_SIGNED_16);
        assert_eq!(h.af.encsize, 2);
        assert_eq!(h.af.dec_enc, MPG123_ENC_SIGNED_16);
        assert_eq!(h.af.dec_encsize, 2);
        // повторный вызов тем же форматом — 0
        assert_eq!(frame_output_format(&mut h), 0);
    }

    #[test]
    fn output_format_force_mono_stereo_stronger() {
        let mut h = handle(1, 0);
        assert_eq!(mpg123_format_all(&mut h), MPG123_OK);
        h.p.flags = MPG123_FORCE_MONO;
        assert_eq!(frame_output_format(&mut h), 1);
        assert_eq!(h.af.channels, 1);

        let mut h2 = handle(1, 0);
        assert_eq!(mpg123_format_all(&mut h2), MPG123_OK);
        h2.p.flags = MPG123_FORCE_MONO | MPG123_FORCE_STEREO;
        assert_eq!(frame_output_format(&mut h2), 1);
        assert_eq!(h2.af.channels, 2);
    }

    #[test]
    fn output_format_flips_stereoness_when_needed() {
        let mut h = handle(1, 0); // поток mono, caps — только stereo
        assert_eq!(mpg123_format(&mut h, 44100, MPG123_STEREO, MPG123_ENC_SIGNED_16), MPG123_OK);
        invalidate_format(&mut h.af);
        assert_eq!(frame_output_format(&mut h), 1);
        assert_eq!(h.af.channels, 2);
    }

    #[test]
    fn output_format_down_sample_and_auto_resample() {
        // down_sample=1: 44100 >> 1 = 22050
        let mut h = handle(2, 0);
        assert_eq!(mpg123_format(&mut h, 22050, MPG123_MONO | MPG123_STEREO, MPG123_ENC_SIGNED_16), MPG123_OK);
        h.p.down_sample = 1;
        invalidate_format(&mut h.af);
        assert_eq!(frame_output_format(&mut h), 1);
        assert_eq!(h.af.rate, 22050);

        // без down_sample и без AUTO_RESAMPLE caps на 22050 не подходят
        let mut h2 = handle(2, 0);
        assert_eq!(mpg123_format(&mut h2, 22050, MPG123_MONO | MPG123_STEREO, MPG123_ENC_SIGNED_16), MPG123_OK);
        invalidate_format(&mut h2.af);
        assert_eq!(frame_output_format(&mut h2), MPG123_ERR);
        assert_eq!(h2.err, MPG123_BAD_OUTFORMAT);

        // с AUTO_RESAMPLE: 44100 -> 22050
        h2.p.flags = MPG123_AUTO_RESAMPLE;
        assert_eq!(frame_output_format(&mut h2), 1);
        assert_eq!(h2.af.rate, 22050);
    }

    #[test]
    fn output_format_unsigned16_dec_enc_is_signed16() {
        let mut h = handle(2, 0);
        assert_eq!(mpg123_format(&mut h, 44100, MPG123_MONO | MPG123_STEREO, MPG123_ENC_UNSIGNED_16), MPG123_OK);
        invalidate_format(&mut h.af);
        assert_eq!(frame_output_format(&mut h), 1);
        assert_eq!(h.af.encoding, MPG123_ENC_UNSIGNED_16);
        assert_eq!(h.af.dec_enc, MPG123_ENC_SIGNED_16);
        assert_eq!(h.af.dec_encsize, 2);
    }

    #[test]
    fn invalidate_only_three_fields() {
        let mut af = AudioFormat {
            encoding: 9, encsize: 2, dec_enc: 8, dec_encsize: 2, channels: 2, rate: 44100,
        };
        invalidate_format(&mut af);
        assert_eq!((af.encoding, af.channels, af.rate), (0, 0, 0));
        assert_eq!((af.encsize, af.dec_enc, af.dec_encsize), (2, 8, 2));
    }

    #[test]
    fn sample_byte_conversions() {
        let mut h = handle(2, 0);
        h.af.encsize = 2;
        h.af.dec_encsize = 2;
        h.af.channels = 2;
        assert_eq!(samples_to_bytes(&h, 10), 40);
        assert_eq!(decoder_synth_bytes(&h, 10), 40);
        assert_eq!(outblock_bytes(&h, 10), 40);
        assert_eq!(bytes_to_samples(&h, 40), 10);
        // последовательное целочисленное деление: 41/2=20, 20/2=10
        assert_eq!(bytes_to_samples(&h, 41), 10);
        h.af.dec_encsize = 4;
        assert_eq!(outblock_bytes(&h, 10), 80);
        assert_eq!(decoder_synth_bytes(&h, 10), 80);
    }

    #[test]
    fn conv_s16_to_u16_values() {
        assert_eq!(s16_to_u16_sample(-32768), 0);
        assert_eq!(s16_to_u16_sample(0), 32768);
        assert_eq!(s16_to_u16_sample(32767), 65535);

        let samples = [-32768i16, -1, 0, 1, 32767];
        let mut buf = OutBuffer { data: Vec::new(), fill: 0 };
        for s in samples {
            buf.data.extend_from_slice(&s.to_ne_bytes());
        }
        buf.fill = buf.data.len();
        conv_s16_to_u16(&mut buf);
        let got: Vec<u16> = buf
            .data
            .chunks_exact(2)
            .map(|c| u16::from_ne_bytes([c[0], c[1]]))
            .collect();
        assert_eq!(got, vec![0u16, 32767, 32768, 32769, 65535]);
    }

    #[test]
    fn conv_s16_to_u16_odd_fill_leaves_tail() {
        let mut buf = OutBuffer { data: vec![0xFF, 0x7F, 0xAB], fill: 3 };
        conv_s16_to_u16(&mut buf); // 1 сэмпл (32767 -> 65535), хвост цел
        assert_eq!(buf.data[0..2], [0xFF, 0xFF]);
        assert_eq!(buf.data[2], 0xAB);
    }

    #[test]
    fn postprocess_buffer_only_signed_to_unsigned() {
        let mut h = handle(2, 0);
        h.buffer.data = (-1i16).to_ne_bytes().to_vec();
        h.buffer.fill = 2;

        // dec=signed16, encoding=signed16 — no-op
        h.af.dec_enc = MPG123_ENC_SIGNED_16;
        h.af.encoding = MPG123_ENC_SIGNED_16;
        postprocess_buffer(&mut h);
        assert_eq!(h.buffer.data, (-1i16).to_ne_bytes().to_vec());

        // dec=signed16, encoding=unsigned16 — конверсия -1 -> 32767
        h.af.encoding = MPG123_ENC_UNSIGNED_16;
        postprocess_buffer(&mut h);
        assert_eq!(h.buffer.data, 32767u16.to_ne_bytes().to_vec());

        // dec != signed16 — no-op
        h.buffer.data = (-1i16).to_ne_bytes().to_vec();
        h.af.dec_enc = MPG123_ENC_UNSIGNED_16;
        postprocess_buffer(&mut h);
        assert_eq!(h.buffer.data, (-1i16).to_ne_bytes().to_vec());
    }
}
