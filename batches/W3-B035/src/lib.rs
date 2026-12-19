//! Порт `engine/client/s_utils.c` (327 строк, Xash3D) — standalone, zero deps.
//!
//! Общие звуковые утилиты клиента: сплайн-интерполяция громкости
//! (`S_SimpleSpline`), поиск перехода через ноль в PCM-буфере
//! (`S_ZeroCrossingBefore`/`After`), пересчёт зацикленной позиции
//! (`S_ConvertLoopedPosition`), выдача непрерывного куска буфера
//! (`S_GetOutputData`) и установка границ воспроизведения канала
//! (`S_SetSampleStart`/`S_SetSampleEnd`). Файл целиком под
//! `#ifndef XASH_DEDICATED` — крейт всегда является клиентским вариантом.
//!
//! Движковые зависимости (`wavdata_t` из common.h, `channel_t`/`mixer_t`
//! из sound.h) сведены к минимальным трейтам [`WavDataSource`] /
//! [`MixerAccess`] + локальным структурам [`WavData`] / [`Mixer`] /
//! [`Channel`]; все помечены `dedup` — при интеграции заменить на
//! настоящие типы движка (см. SUMMARY.md NEEDS).
//!
//! Поведение оригинала сохранено дословно, включая его quirks:
//! - поиск шагает указателем на ОДИН элемент (`pData++`/`pData--`) на
//!   кадр, а не на размер кадра — для стерео это даёт проверки через
//!   границу кадров (см. тесты);
//! - `S_ZeroCrossingBefore` никогда не проверяет сэмпл 0 (цикл
//!   `while( sample > 0 )`);
//! - 16-битная ветка `S_ZeroCrossingAfter` в C ошибочно использует
//!   условие `while( sample > 0 )` вместо `sample < samples` — баг
//!   сохранён (старт с сэмпла 0 ничего не ищет).
//!
//! Безопасные отклонения от C только там, где оригинал читает за
//! пределами буфера (UB): чтение за концом буфера останавливает поиск,
//! а в 16-битный After дополнительно добавлена граница `sample <
//! samples`. 16-битные сэмплы читаются как little-endian (родной
//! порядок `short*` в оригинале на x86).

/// `sndformat_t` из common.h (dedup).
pub const WF_UNKNOWN: u32 = 0;
pub const WF_PCMDATA: u32 = 1;
pub const WF_MPGDATA: u32 = 2;
pub const WF_TOTALCOUNT: u32 = 3;

/// Макрос `ZERO_X_8` из s_utils.c: `(b) < 2 && (b) > -2`.
pub fn zero_x_8(b: i8) -> bool {
    b < 2 && b > -2
}

/// Макрос `ZERO_X_16` из s_utils.c: `(b) < 512 && (b) > -512`.
pub fn zero_x_16(b: i16) -> bool {
    b < 512 && b > -512
}

/// Минимальный доступ к `wavdata_t` (common.h) — dedup: при интеграции
/// заменить на реализацию для настоящего `wavdata_t`.
pub trait WavDataSource {
    /// `width` — бит на сэмпл / 8 (8 бит = 1, 16 бит = 2).
    fn width(&self) -> u8;
    /// `channels` — 1 моно, 2 стерео.
    fn channels(&self) -> u8;
    /// `loopStart` — сэмпл начала петли, < 0 если петли нет.
    fn loop_start(&self) -> i32;
    /// `samples` — общее число кадров в буфере.
    fn samples(&self) -> i32;
    /// `type` — тип сжатия (`sndformat_t`).
    fn snd_type(&self) -> u32;
    /// `buffer` — PCM-байты в родном порядке (16 бит — LE).
    fn buffer(&self) -> &[u8];
}

/// Минимальный доступ к `channel_t.pMixer` (sound.h, `mixer_t`) — dedup.
pub trait MixerAccess {
    fn mixer_sample(&self) -> f64;
    fn set_mixer_sample(&mut self, v: f64);
    fn forced_end_sample(&self) -> f64;
    fn set_forced_end_sample(&mut self, v: f64);
}

/// Локальная копия нужных полей `wavdata_t` (common.h) — dedup.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WavData {
    pub rate: u16,
    pub width: u8,
    pub channels: u8,
    pub loop_start: i32,
    pub samples: i32,
    pub snd_type: u32,
    pub flags: u32,
    pub buffer: Vec<u8>,
}

impl WavData {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        rate: u16,
        width: u8,
        channels: u8,
        loop_start: i32,
        samples: i32,
        snd_type: u32,
        flags: u32,
        buffer: Vec<u8>,
    ) -> Self {
        Self { rate, width, channels, loop_start, samples, snd_type, flags, buffer }
    }

    /// `width * channels` как в C, без защиты от нуля.
    pub fn sample_size_raw(&self) -> i32 {
        i32::from(self.width) * i32::from(self.channels)
    }

    /// Размер кадра с клампом `<= 0 -> 1` (как в каждой функции C).
    pub fn sample_size(&self) -> i32 {
        clamped_sample_size(self.width, self.channels)
    }

    pub fn is_pcm(&self) -> bool {
        self.snd_type == WF_PCMDATA
    }
}

impl WavDataSource for WavData {
    fn width(&self) -> u8 {
        self.width
    }
    fn channels(&self) -> u8 {
        self.channels
    }
    fn loop_start(&self) -> i32 {
        self.loop_start
    }
    fn samples(&self) -> i32 {
        self.samples
    }
    fn snd_type(&self) -> u32 {
        self.snd_type
    }
    fn buffer(&self) -> &[u8] {
        &self.buffer
    }
}

/// Локальная копия `mixer_t` (sound.h) без указателя `pData` — dedup.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mixer {
    pub sample: f64,
    pub forced_end_sample: f64,
}

impl MixerAccess for Mixer {
    fn mixer_sample(&self) -> f64 {
        self.sample
    }
    fn set_mixer_sample(&mut self, v: f64) {
        self.sample = v;
    }
    fn forced_end_sample(&self) -> f64 {
        self.forced_end_sample
    }
    fn set_forced_end_sample(&mut self, v: f64) {
        self.forced_end_sample = v;
    }
}

/// Локальная заглушка `channel_t` только с полем `pMixer` — dedup.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Channel {
    pub mixer: Mixer,
}

impl Channel {
    pub fn new() -> Self {
        Self::default()
    }
}

impl MixerAccess for Channel {
    fn mixer_sample(&self) -> f64 {
        self.mixer.sample
    }
    fn set_mixer_sample(&mut self, v: f64) {
        self.mixer.sample = v;
    }
    fn forced_end_sample(&self) -> f64 {
        self.mixer.forced_end_sample
    }
    fn set_forced_end_sample(&mut self, v: f64) {
        self.mixer.forced_end_sample = v;
    }
}

/// `width * channels` с клампом `<= 0 -> 1` — как в каждой функции C
/// («this can never be zero… avoid crashing»).
fn clamped_sample_size(width: u8, channels: u8) -> i32 {
    let size = i32::from(width) * i32::from(channels);
    if size <= 0 {
        1
    } else {
        size
    }
}

/// Чтение одного сэмпла как знаковое значение: байт кастится в `i8`
/// (как `(signed char*)` в C), два байта — `i16` из LE-порядка.
fn read_elem(buffer: &[u8], byte_idx: i64, sixteen: bool) -> Option<i32> {
    if byte_idx < 0 {
        return None;
    }
    let idx = byte_idx as usize;
    if sixteen {
        buffer
            .get(idx..idx + 2)
            .map(|b| i32::from(i16::from_le_bytes([b[0], b[1]])))
    } else {
        buffer.get(idx).map(|b| i32::from(*b as i8))
    }
}

/// Проверка перехода через ноль в точке `byte_idx`: моно — один сэмпл,
/// иначе — сэмпл и следующий элемент (второй канал), как `ZERO_X` по
/// `*pData` и `pData[1]` в C. `None` — чтение за пределами буфера
/// (в C это UB; здесь поиск останавливается).
fn zero_at<W: WavDataSource + ?Sized>(src: &W, byte_idx: i64, sixteen: bool) -> Option<bool> {
    let step: i64 = if sixteen { 2 } else { 1 };
    let is_zero = |v: i32| {
        if sixteen {
            v > -512 && v < 512
        } else {
            v > -2 && v < 2
        }
    };
    let first = read_elem(src.buffer(), byte_idx, sixteen)?;
    if src.channels() == 1 {
        Some(is_zero(first))
    } else {
        let second = read_elem(src.buffer(), byte_idx + step, sixteen)?;
        Some(is_zero(first) && is_zero(second))
    }
}

/// `S_SimpleSpline`: hermite-basis ease-in/ease-out, `value` в [0, 1].
/// `3*valueSquared - 2*valueSquared*value`.
pub fn s_simple_spline(value: f32) -> f32 {
    let value_squared = value * value;
    3.0 * value_squared - 2.0 * value_squared * value
}

/// Поиск назад ближайшего перехода через ноль, начиная с `sample`
/// (проверяется сам `*pData`, затем указатель шагает на один элемент).
/// `None`/не-PCM — `sample` без изменений, как в C.
pub fn s_zero_crossing_before<W: WavDataSource + ?Sized>(
    wave: Option<&W>,
    mut sample: i32,
) -> i32 {
    let Some(src) = wave else { return sample };
    if src.snd_type() != WF_PCMDATA {
        return sample;
    }
    let sixteen = src.width() != 1;
    let step: i64 = if sixteen { 2 } else { 1 };
    let sample_size = clamped_sample_size(src.width(), src.channels());
    let mut byte_idx = i64::from(sample) * i64::from(sample_size);
    while sample > 0 {
        match zero_at(src, byte_idx, sixteen) {
            Some(true) => break,
            Some(false) => {
                sample -= 1;
                byte_idx -= step;
            }
            None => break,
        }
    }
    sample
}

/// Поиск вперёд ближайшего перехода через ноль, начиная с `sample`.
/// 8 бит: цикл `sample < samples`. 16 бит: в C условие ошибочно
/// `sample > 0` (сохранено) — дополнительно ограничено `sample <
/// samples`, чтобы не выйти за буфер там, где C читает UB.
pub fn s_zero_crossing_after<W: WavDataSource + ?Sized>(
    wave: Option<&W>,
    mut sample: i32,
) -> i32 {
    let Some(src) = wave else { return sample };
    if src.snd_type() != WF_PCMDATA {
        return sample;
    }
    let sixteen = src.width() != 1;
    let step: i64 = if sixteen { 2 } else { 1 };
    let sample_size = clamped_sample_size(src.width(), src.channels());
    let mut byte_idx = i64::from(sample) * i64::from(sample_size);
    let in_range = |s: i32| if sixteen { s > 0 } else { s < src.samples() };
    while in_range(sample) && sample < src.samples() {
        match zero_at(src, byte_idx, sixteen) {
            Some(true) => break,
            Some(false) => {
                sample += 1;
                byte_idx += step;
            }
            None => break,
        }
    }
    sample
}

/// `S_ConvertLoopedPosition`: если звук зациклен и позиция за концом,
/// завернуть её в петлю `[loopStart, samples)`. При `loopSize == 0`
/// C возвращает уже уменьшенную на `loopStart` позицию — сохранено.
pub fn s_convert_looped_position<W: WavDataSource + ?Sized>(
    src: &W,
    mut sample_position: i32,
    use_loop: bool,
) -> i32 {
    if src.loop_start() >= 0 && sample_position >= src.samples() && use_loop {
        let loop_size = src.samples().wrapping_sub(src.loop_start());
        sample_position = sample_position.wrapping_sub(src.loop_start());
        if loop_size != 0 {
            sample_position = src
                .loop_start()
                .wrapping_add(sample_position.wrapping_rem(loop_size));
        }
    }
    sample_position
}

/// `S_GetOutputData`: клиппит `sample_count` по доступным сэмплам от
/// (возможно зацикленной) позиции и возвращает срез буфера от байтового
/// смещения `position * sampleSize`. В C результат — `void*` в буфер;
/// здесь безопасный срез, укороченный до фактической длины буфера.
/// `sample_count == 0` в C не трогает выходной указатель -> `None`;
/// отрицательный count в C возвращает как есть и ставит указатель —
/// здесь возвращается как есть с `None`.
pub fn s_get_output_data<'a, W: WavDataSource + ?Sized>(
    src: &'a W,
    sample_position: i32,
    sample_count: i32,
    use_loop: bool,
) -> (i32, Option<&'a [u8]>) {
    let position = s_convert_looped_position(src, sample_position, use_loop);
    let mut total = src.samples().wrapping_sub(position);
    if total < 0 {
        total = 0;
    }
    let mut count = sample_count;
    if count > total {
        count = total;
    }
    if count <= 0 {
        return (count, None);
    }
    let sample_size = clamped_sample_size(src.width(), src.channels());
    let byte_offset = i64::from(position) * i64::from(sample_size);
    let byte_len = i64::from(count) * i64::from(sample_size);
    if byte_offset < 0 {
        return (count, None);
    }
    let offset = byte_offset as usize;
    let len = byte_len as usize;
    let slice = src
        .buffer()
        .get(offset..)
        .map(|rest| &rest[..rest.len().min(len)]);
    (count, slice)
}

/// `S_SetSampleStart`: сдвинуть `pMixer.sample` на `newPosition`,
/// предварительно подтянув её к ближайшему переходу через ноль вперёд.
pub fn s_set_sample_start<C: MixerAccess + ?Sized, W: WavDataSource + ?Sized>(
    chan: &mut C,
    src: Option<&W>,
    mut new_position: i32,
) {
    if let Some(w) = src {
        new_position = s_zero_crossing_after(Some(w), new_position);
    }
    chan.set_mixer_sample(f64::from(new_position));
}

/// `S_SetSampleEnd`: конец воспроизведения. `0` форсится в `1`
/// («play the whole sample»), затем подтягивается к переходу через
/// ноль назад и не может оказаться раньше текущей позиции микшера;
/// усечение дробной текущей позиции до `int` — как в C.
pub fn s_set_sample_end<C: MixerAccess + ?Sized, W: WavDataSource + ?Sized>(
    chan: &mut C,
    src: Option<&W>,
    mut new_end_position: i32,
) {
    if new_end_position == 0 {
        new_end_position = 1;
    }
    if let Some(w) = src {
        new_end_position = s_zero_crossing_before(Some(w), new_end_position);
    }
    if f64::from(new_end_position) < chan.mixer_sample() {
        new_end_position = chan.mixer_sample() as i32;
    }
    chan.set_forced_end_sample(f64::from(new_end_position));
}

// C-имена (алиасы для прямого маппинга с оригиналом).
#[allow(non_snake_case)]
pub fn S_SimpleSpline(value: f32) -> f32 {
    s_simple_spline(value)
}
#[allow(non_snake_case)]
pub fn S_ZeroCrossingBefore<W: WavDataSource + ?Sized>(w: Option<&W>, s: i32) -> i32 {
    s_zero_crossing_before(w, s)
}
#[allow(non_snake_case)]
pub fn S_ZeroCrossingAfter<W: WavDataSource + ?Sized>(w: Option<&W>, s: i32) -> i32 {
    s_zero_crossing_after(w, s)
}
#[allow(non_snake_case)]
pub fn S_ConvertLoopedPosition<W: WavDataSource + ?Sized>(
    w: &W,
    p: i32,
    u: bool,
) -> i32 {
    s_convert_looped_position(w, p, u)
}
#[allow(non_snake_case)]
pub fn S_GetOutputData<'a, W: WavDataSource + ?Sized>(
    w: &'a W,
    p: i32,
    c: i32,
    u: bool,
) -> (i32, Option<&'a [u8]>) {
    s_get_output_data(w, p, c, u)
}
#[allow(non_snake_case)]
pub fn S_SetSampleStart<C: MixerAccess + ?Sized, W: WavDataSource + ?Sized>(
    c: &mut C,
    w: Option<&W>,
    p: i32,
) {
    s_set_sample_start(c, w, p)
}
#[allow(non_snake_case)]
pub fn S_SetSampleEnd<C: MixerAccess + ?Sized, W: WavDataSource + ?Sized>(
    c: &mut C,
    w: Option<&W>,
    p: i32,
) {
    s_set_sample_end(c, w, p)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mono8(data: &[i8]) -> WavData {
        WavData {
            width: 1,
            channels: 1,
            loop_start: -1,
            samples: data.len() as i32,
            snd_type: WF_PCMDATA,
            buffer: data.iter().map(|v| *v as u8).collect(),
            ..Default::default()
        }
    }

    fn mono16(data: &[i16]) -> WavData {
        let mut buffer = Vec::with_capacity(data.len() * 2);
        for v in data {
            buffer.extend_from_slice(&v.to_le_bytes());
        }
        WavData {
            width: 2,
            channels: 1,
            loop_start: -1,
            samples: data.len() as i32,
            snd_type: WF_PCMDATA,
            buffer,
            ..Default::default()
        }
    }

    fn raw(width: u8, channels: u8, samples: i32, bytes: &[u8]) -> WavData {
        WavData {
            width,
            channels,
            loop_start: -1,
            samples,
            snd_type: WF_PCMDATA,
            buffer: bytes.to_vec(),
            ..Default::default()
        }
    }

    #[test]
    fn spline_values() {
        let eps = 1e-6;
        assert!((s_simple_spline(0.0) - 0.0).abs() < eps);
        assert!((s_simple_spline(1.0) - 1.0).abs() < eps);
        assert!((s_simple_spline(0.5) - 0.5).abs() < eps);
        assert!((s_simple_spline(0.25) - 0.15625).abs() < eps);
        assert!((S_SimpleSpline(0.25) - 0.15625).abs() < eps);
    }

    #[test]
    fn zero_x_thresholds() {
        assert!(zero_x_8(-1) && zero_x_8(0) && zero_x_8(1));
        assert!(!zero_x_8(-2) && !zero_x_8(2));
        assert!(zero_x_16(-511) && zero_x_16(511));
        assert!(!zero_x_16(-512) && !zero_x_16(512));
    }

    #[test]
    fn before_mono8() {
        let w = mono8(&[50, 0, 50, 50]);
        assert_eq!(s_zero_crossing_before(Some(&w), 3), 1);
        assert_eq!(s_zero_crossing_before(Some(&w), 1), 1);
        assert_eq!(s_zero_crossing_before(Some(&w), 0), 0);
    }

    #[test]
    fn before_mono16() {
        let w = mono16(&[1000, 0, 1000, 1000]);
        assert_eq!(s_zero_crossing_before(Some(&w), 3), 1);
        let w2 = mono16(&[1000, 1000]);
        assert_eq!(s_zero_crossing_before(Some(&w2), 1), 0);
    }

    #[test]
    fn before_none_nonpcm_and_negative() {
        assert_eq!(s_zero_crossing_before::<WavData>(None, 7), 7);
        let mut w = mono8(&[50, 0, 50]);
        w.snd_type = WF_MPGDATA;
        assert_eq!(s_zero_crossing_before(Some(&w), 2), 2);
        let w = mono8(&[50, 0, 50]);
        assert_eq!(s_zero_crossing_before(Some(&w), -3), -3);
    }

    #[test]
    fn before_stereo8_one_byte_step() {
        // Кадры: (10,10) (10,0) (0,10). Шаг указателя в C — 1 байт,
        // поэтому из кадра 2 находим пару байтов 3..5 = (0,0) и
        // возвращаем sample=1 — дословное поведение оригинала.
        let w = raw(1, 2, 3, &[10, 10, 10, 0, 0, 10]);
        assert_eq!(s_zero_crossing_before(Some(&w), 2), 1);
    }

    #[test]
    fn after_mono8_found_and_not_found() {
        let w = mono8(&[50, 50, 0, 50]);
        assert_eq!(s_zero_crossing_after(Some(&w), 1), 2);
        assert_eq!(s_zero_crossing_after(Some(&w), 2), 2);
        let w2 = mono8(&[50, 50, 50]);
        assert_eq!(s_zero_crossing_after(Some(&w2), 0), 3);
    }

    #[test]
    fn after_mono16_found() {
        let w = mono16(&[1000, 1000, 0, 1000]);
        assert_eq!(s_zero_crossing_after(Some(&w), 1), 2);
    }

    #[test]
    fn after_mono16_zero_start_bug_preserved() {
        // Баг C: 16-битный After с условием sample > 0 при старте 0
        // даже не входит в цикл.
        let w = mono16(&[1000, 0]);
        assert_eq!(s_zero_crossing_after(Some(&w), 0), 0);
    }

    #[test]
    fn after_mono16_no_zero_stops_at_samples() {
        // В C цикл безграничен (чтение за буфером); здесь — samples.
        let w = mono16(&[1000, 1000]);
        assert_eq!(s_zero_crossing_after(Some(&w), 1), 2);
    }

    #[test]
    fn after_none_nonpcm() {
        assert_eq!(s_zero_crossing_after::<WavData>(None, 7), 7);
        let mut w = mono8(&[50, 0, 50]);
        w.snd_type = WF_MPGDATA;
        assert_eq!(s_zero_crossing_after(Some(&w), 0), 0);
    }

    #[test]
    fn convert_looped_position_cases() {
        let mut w = mono8(&[0; 100]);
        w.loop_start = 10;
        assert_eq!(s_convert_looped_position(&w, 90, true), 90);
        assert_eq!(s_convert_looped_position(&w, 150, true), 60);
        assert_eq!(s_convert_looped_position(&w, 100, true), 10);
        assert_eq!(s_convert_looped_position(&w, 150, false), 150);
        w.loop_start = -1;
        assert_eq!(s_convert_looped_position(&w, 150, true), 150);
        // loopSize == 0: C возвращает позицию минус loopStart.
        w.loop_start = 100;
        assert_eq!(s_convert_looped_position(&w, 150, true), 50);
    }

    #[test]
    fn get_output_data_clipping_and_loop() {
        let w = mono16(&[1000, 2000, 3000, 4000]);
        let (n, slice) = s_get_output_data(&w, 1, 10, false);
        assert_eq!(n, 3);
        assert_eq!(slice, Some(&w.buffer[2..8]));
        let mut w2 = mono16(&[1000, 2000, 3000, 4000]);
        w2.loop_start = 1;
        let (n, slice) = s_get_output_data(&w2, 5, 10, true);
        assert_eq!(n, 2);
        assert_eq!(slice, Some(&w2.buffer[4..8]));
    }

    #[test]
    fn get_output_data_zero_negative_and_past_end() {
        let w = mono8(&[1, 2, 3, 4]);
        assert_eq!(s_get_output_data(&w, 10, 5, false), (0, None));
        assert_eq!(s_get_output_data(&w, 0, 0, false), (0, None));
        assert_eq!(s_get_output_data(&w, 0, -5, false), (-5, None));
    }

    #[test]
    fn set_sample_start_cases() {
        let w = mono8(&[50, 0, 50]);
        let mut ch = Channel::new();
        s_set_sample_start(&mut ch, Some(&w), 0);
        assert_eq!(ch.mixer.sample, 1.0);
        s_set_sample_start(&mut ch, None::<&WavData>, 7);
        assert_eq!(ch.mixer.sample, 7.0);
    }

    #[test]
    fn set_sample_end_cases() {
        // Обычный конец: подтянут назад к переходу через ноль.
        let w = mono8(&[50, 0, 50, 50]);
        let mut ch = Channel::new();
        s_set_sample_end(&mut ch, Some(&w), 3);
        assert_eq!(ch.mixer.forced_end_sample, 1.0);
        // end == 0 форсится в 1, без источника — просто 1.
        let mut ch = Channel::new();
        s_set_sample_end(&mut ch, None::<&WavData>, 0);
        assert_eq!(ch.mixer.forced_end_sample, 1.0);
        // Кламп к текущей позиции микшера с усечением до int, как в C.
        let mut ch = Channel::new();
        ch.mixer.sample = 2.7;
        s_set_sample_end(&mut ch, Some(&w), 3);
        assert_eq!(ch.mixer.forced_end_sample, 2.0);
    }

    #[test]
    fn wavdata_sample_size_clamp_and_trait() {
        let w = WavData::new(22050, 2, 2, -1, 16, WF_PCMDATA, 0, vec![0; 64]);
        assert_eq!(w.sample_size_raw(), 4);
        assert_eq!(w.sample_size(), 4);
        assert!(w.is_pcm());
        assert_eq!(w.rate, 22050);
        let mut z = WavData::default();
        assert_eq!(z.sample_size(), 1);
        z.width = 0;
        z.channels = 0;
        assert_eq!(z.sample_size(), 1);
        // Трейт-методы на конкретном типе.
        assert_eq!(WavDataSource::width(&w), 2);
        assert_eq!(WavDataSource::samples(&w), 16);
    }
}
