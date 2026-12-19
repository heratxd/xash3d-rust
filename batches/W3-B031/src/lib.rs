//! Порт `engine/client/s_mix.c` (Xash3D): программный миксер, ресемплинг,
//! пеинтбуферы, 2x-апсемплинг (linear/cubic), трансфер в DMA-буфер устройства.
//!
//! Глобалы C (`g_curpaintbuffer`, `paintbuffer`/`roombuffer`/`streambuffer`,
//! `paintbuffers`, `snd_scaletable`, `paintedtime`, `dma`, `s_listener`,
//! `s_rawsamples`/`s_rawend`, convar'ы) свёрнуты в [`Mixer`]; зависящие от
//! остального движка функции (`S_GetOutputData`, `S_LoadSound`, `S_FreeChannel`,
//! `VOX_*`, `SND_MoveMouth*`, `CL_GetEntityByIndex`, `DSP_Process`,
//! `CheckNewDspPresets`, `S_GetMasterVolume`/`S_GetMusicVolume`) вынесены в
//! трейт [`MixHost`]. Типы `portable_samplepair_t`, `paintbuffer_t`,
//! `wavdata_t`, `channel_t`, `mixer_t`, `dma_t`, `listener_t` (sound.h/common.h)
//! здесь локальные минимальные версии помечены `// dedup`.
//!
//! Целочисленная семантика C сохранена: `wrapping_*` там, где C опирался на
//! переполнение 32-битного `int`, арифметические `>>`, деление с усечением
//! к нулю. Фикс. точка: FIX_BITS=28 (`FIX_SCALE = 1<<28`).

// ============================ константы из sound.h ===========================
// dedup: sound.h
pub const SOUND_11K: i32 = 11025;
pub const SOUND_16K: i32 = 16000;
pub const SOUND_22K: i32 = 22050;
pub const SOUND_32K: i32 = 32000;
pub const SOUND_44K: i32 = 44100;
pub const SOUND_DMA_SPEED: i32 = SOUND_44K;

pub const PAINTBUFFER_SIZE: usize = 1024;
pub const CPAINTBUFFERS: usize = 3;
pub const CPAINTFILTERMEM: usize = 3;
pub const CPAINTFILTERS: usize = 4;
pub const MAX_RAW_SAMPLES: usize = 8192;

// dedup: common.h enum keydest_t (только нужные значения)
pub const KEY_CONSOLE: i32 = 0;
pub const KEY_GAME: i32 = 1;
// dedup: const.h
pub const CHAN_VOICE: i32 = 2;

// s_mix.c
pub const IPAINTBUFFER: usize = 0;
pub const IROOMBUFFER: usize = 1;
pub const ISTREAMBUFFER: usize = 2;

pub const FILTERTYPE_NONE: i32 = 0;
pub const FILTERTYPE_LINEAR: i32 = 1;
pub const FILTERTYPE_CUBIC: i32 = 2;

pub const CCHANVOLUMES: usize = 2;

pub const SND_SCALE_BITS: usize = 7;
pub const SND_SCALE_SHIFT: usize = 8 - SND_SCALE_BITS; // 1
pub const SND_SCALE_LEVELS: usize = 1 << SND_SCALE_BITS; // 128

// dedup: sound.h (fixed-point resampling)
pub const FIX_BITS: u32 = 28;
pub const FIX_SCALE: u32 = 1 << FIX_BITS;
pub const FIX_MASK: u32 = FIX_SCALE - 1;

/// `FIX(a) = ((uint)(a)) << FIX_BITS`
pub const fn fix(a: u32) -> u32 {
    a << FIX_BITS
}
/// `FIX_FLOAT(a)` для double: `(int)((a) * FIX_SCALE)` (усечение к нулю).
pub fn fix_float(a: f64) -> i32 {
    (a * FIX_SCALE as f64) as i32
}
/// `FIX_FLOAT(a)` для float (rate в C — `float`): арифметика f32.
pub fn fix_float_f32(a: f32) -> i32 {
    (a * FIX_SCALE as f32) as i32
}
/// `FIX_INTPART(a) = ((int)(a)) >> FIX_BITS` (арифметический сдвиг).
pub const fn fix_intpart(a: u32) -> i32 {
    (a as i32) >> FIX_BITS
}
/// `FIX_FRACPART(a) = (a) & FIX_MASK`
pub const fn fix_fracpart(a: u32) -> u32 {
    a & FIX_MASK
}

/// `CLIP(x)` из sound.h (dedup): клип к +/-32760.
pub const fn clip(x: i32) -> i32 {
    if x > 32760 {
        32760
    } else if x < -32760 {
        -32760
    } else {
        x
    }
}

/// `bound(min, val, max)` для int (dedup: mathlib.h).
pub fn bound_i(min: i32, val: i32, max: i32) -> i32 {
    if val < min {
        min
    } else if val > max {
        max
    } else {
        val
    }
}

// ============================ типы (dedup: sound.h) ==========================

/// `portable_samplepair_t` — стереопара int-сэмплов в пеинтбуфере. // dedup
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct SamplePair {
    pub left: i32,
    pub right: i32,
}
/// `portable_samplepair_t` // dedup
pub type PortableSamplePair = SamplePair;

impl SamplePair {
    pub const fn new(left: i32, right: i32) -> Self {
        Self { left, right }
    }
}

/// `paintbuffer_t`, но указатель `pbuf` заменён индексом буфера
/// (0=paintbuffer, 1=roombuffer, 2=streambuffer; `None` = NULL). // dedup
#[derive(Clone, Copy, Default, Debug)]
pub struct PaintBuffer {
    pub factive: bool,
    pub pbuf: Option<usize>,
    pub ifilter: i32,
    pub fltmem: [[SamplePair; CPAINTFILTERMEM]; CPAINTFILTERS],
}
/// `paintbuffer_t` // dedup
pub type PaintBufferT = PaintBuffer;

/// `wavdata_t` (common.h) — минимальная версия. // dedup
#[derive(Clone, Default, Debug)]
pub struct WavData {
    pub rate: u16,     // samples/sec
    pub width: u8,     // 1 = 8 bit, 2 = 16 bit
    pub channels: u8,  // 1 mono, 2 stereo
    pub loop_start: i32,
    pub samples: i32, // всего моно-сэмплов
    pub typ: u32,
    pub flags: u32,
    pub buffer: Vec<u8>,
}
/// `wavdata_t` // dedup
pub type WavdataT = WavData;

/// `sfx_t` (sound.h) — минимальная версия. // dedup
#[derive(Clone, Default, Debug)]
pub struct Sfx {
    pub name: String,
    pub cache: Option<WavData>,
}
/// `sfx_t` // dedup
pub type SfxT = Sfx;

/// `mixer_t` (sound.h) — указатель `pData` заменён флагом наличия. // dedup
#[derive(Clone, Copy, Default, Debug)]
pub struct MixerChan {
    pub sample: f64,
    pub forced_end_sample: f64,
    pub has_p_data: bool,
    pub finished: bool,
}
/// `mixer_t` // dedup
pub type MixerT = MixerChan;

/// `channel_t` (sound.h) — только поля, используемые s_mix.c.
/// Указатель `currentWord` заменён флагом `current_word`. // dedup
#[derive(Clone, Default, Debug)]
pub struct Channel {
    pub sfx: Option<Sfx>,
    pub leftvol: i32,  // 0..255
    pub rightvol: i32, // 0..255
    pub entnum: i32,
    pub entchannel: i32,
    pub is_sentence: bool,
    pub current_word: bool,
    pub base_pitch: i32, // проценты, 100 = норма
    pub pitch: f32,
    pub use_loop: bool,
    pub staticsound: bool,
    pub localsound: bool,
    pub p_mixer: MixerChan,
}
/// `channel_t` // dedup
pub type ChannelT = Channel;

impl Channel {
    /// `ch->sfx->cache` (None, если sfx или cache отсутствуют).
    pub fn source(&self) -> Option<&WavData> {
        self.sfx.as_ref().and_then(|s| s.cache.as_ref())
    }
}

// ============================ scale table ====================================

/// `S_InitScaletable`: `((signed char)j) * i * (1<<SND_SCALE_SHIFT)`.
pub fn s_init_scaletable() -> [[i32; 256]; SND_SCALE_LEVELS] {
    let mut table = [[0i32; 256]; SND_SCALE_LEVELS];
    for (i, row) in table.iter_mut().enumerate() {
        for (j, cell) in row.iter_mut().enumerate() {
            *cell = (j as i8 as i32) * i as i32 * (1 << SND_SCALE_SHIFT);
        }
    }
    table
}

// ============================ painting (без ресемплинга) =====================

fn scale_row<'a>(table: &'a [[i32; 256]; SND_SCALE_LEVELS], volume: i32) -> &'a [i32; 256] {
    &table[(volume >> SND_SCALE_SHIFT) as usize]
}

/// `S_PaintMonoFrom8`.
pub fn s_paint_mono_from8(
    table: &[[i32; 256]; SND_SCALE_LEVELS],
    pbuf: &mut [SamplePair],
    volume: &[i32; CCHANVOLUMES],
    p_data: &[u8],
    out_count: i32,
) {
    let lscale = scale_row(table, volume[0]);
    let rscale = scale_row(table, volume[1]);
    for i in 0..out_count as usize {
        let data = p_data[i] as usize;
        pbuf[i].left = pbuf[i].left.wrapping_add(lscale[data]);
        pbuf[i].right = pbuf[i].right.wrapping_add(rscale[data]);
    }
}

/// `S_PaintStereoFrom8`: байты идут парами L,R (LE-порядок слова в C).
pub fn s_paint_stereo_from8(
    table: &[[i32; 256]; SND_SCALE_LEVELS],
    pbuf: &mut [SamplePair],
    volume: &[i32; CCHANVOLUMES],
    p_data: &[u8],
    out_count: i32,
) {
    let lscale = scale_row(table, volume[0]);
    let rscale = scale_row(table, volume[1]);
    for i in 0..out_count as usize {
        let left = p_data[2 * i] as usize;
        let right = p_data[2 * i + 1] as usize;
        pbuf[i].left = pbuf[i].left.wrapping_add(lscale[left]);
        pbuf[i].right = pbuf[i].right.wrapping_add(rscale[right]);
    }
}

/// `S_PaintMonoFrom16`: `(data * volume) >> 8`.
pub fn s_paint_mono_from16(
    pbuf: &mut [SamplePair],
    volume: &[i32; CCHANVOLUMES],
    p_data: &[i16],
    out_count: i32,
) {
    for i in 0..out_count as usize {
        let data = p_data[i] as i32;
        let left = data.wrapping_mul(volume[0]) >> 8;
        let right = data.wrapping_mul(volume[1]) >> 8;
        pbuf[i].left = pbuf[i].left.wrapping_add(left);
        pbuf[i].right = pbuf[i].right.wrapping_add(right);
    }
}

/// `S_PaintStereoFrom16`: чередующиеся L,R в `p_data` (как `(uint*)` в C на LE).
pub fn s_paint_stereo_from16(
    pbuf: &mut [SamplePair],
    volume: &[i32; CCHANVOLUMES],
    p_data: &[i16],
    out_count: i32,
) {
    for i in 0..out_count as usize {
        let left = (p_data[2 * i] as i32).wrapping_mul(volume[0]) >> 8;
        let right = (p_data[2 * i + 1] as i32).wrapping_mul(volume[1]) >> 8;
        pbuf[i].left = pbuf[i].left.wrapping_add(left);
        pbuf[i].right = pbuf[i].right.wrapping_add(right);
    }
}

// ============================ mixing с ресемплингом ==========================
// input_offset — FIX_FLOAT(drobь) как int (в C кастуется в uint sampleFrac);
// rate_scale — FIX_FLOAT(rate) как uint. sampleIndex — в байтах (8бит) /
// в i16-элементах (16бит), для стерео шаг удвоен, как в C.

/// `S_Mix8Mono`.
pub fn s_mix8_mono(
    table: &[[i32; 256]; SND_SCALE_LEVELS],
    pbuf: &mut [SamplePair],
    volume: &[i32; CCHANVOLUMES],
    p_data: &[u8],
    input_offset: i32,
    rate_scale: u32,
    out_count: i32,
) {
    if rate_scale == fix(1) {
        s_paint_mono_from8(table, pbuf, volume, p_data, out_count);
        return;
    }
    let lscale = scale_row(table, volume[0]);
    let rscale = scale_row(table, volume[1]);
    let mut sample_index: i32 = 0;
    let mut sample_frac: u32 = input_offset as u32;
    for i in 0..out_count as usize {
        let d = p_data[sample_index as usize] as usize;
        pbuf[i].left = pbuf[i].left.wrapping_add(lscale[d]);
        pbuf[i].right = pbuf[i].right.wrapping_add(rscale[d]);
        sample_frac = sample_frac.wrapping_add(rate_scale);
        sample_index += fix_intpart(sample_frac);
        sample_frac = fix_fracpart(sample_frac);
    }
}

/// `S_Mix8Stereo`.
pub fn s_mix8_stereo(
    table: &[[i32; 256]; SND_SCALE_LEVELS],
    pbuf: &mut [SamplePair],
    volume: &[i32; CCHANVOLUMES],
    p_data: &[u8],
    input_offset: i32,
    rate_scale: u32,
    out_count: i32,
) {
    if rate_scale == fix(1) {
        s_paint_stereo_from8(table, pbuf, volume, p_data, out_count);
        return;
    }
    let lscale = scale_row(table, volume[0]);
    let rscale = scale_row(table, volume[1]);
    let mut sample_index: i32 = 0;
    let mut sample_frac: u32 = input_offset as u32;
    for i in 0..out_count as usize {
        let si = sample_index as usize;
        pbuf[i].left = pbuf[i].left.wrapping_add(lscale[p_data[si] as usize]);
        pbuf[i].right = pbuf[i].right.wrapping_add(rscale[p_data[si + 1] as usize]);
        sample_frac = sample_frac.wrapping_add(rate_scale);
        sample_index += fix_intpart(sample_frac) << 1;
        sample_frac = fix_fracpart(sample_frac);
    }
}

/// `S_Mix16Mono`.
pub fn s_mix16_mono(
    pbuf: &mut [SamplePair],
    volume: &[i32; CCHANVOLUMES],
    p_data: &[i16],
    input_offset: i32,
    rate_scale: u32,
    out_count: i32,
) {
    if rate_scale == fix(1) {
        s_paint_mono_from16(pbuf, volume, p_data, out_count);
        return;
    }
    let mut sample_index: i32 = 0;
    let mut sample_frac: u32 = input_offset as u32;
    for i in 0..out_count as usize {
        let data = p_data[sample_index as usize] as i32;
        pbuf[i].left = pbuf[i].left.wrapping_add(volume[0].wrapping_mul(data) >> 8);
        pbuf[i].right = pbuf[i].right.wrapping_add(volume[1].wrapping_mul(data) >> 8);
        sample_frac = sample_frac.wrapping_add(rate_scale);
        sample_index += fix_intpart(sample_frac);
        sample_frac = fix_fracpart(sample_frac);
    }
}

/// `S_Mix16Stereo`.
pub fn s_mix16_stereo(
    pbuf: &mut [SamplePair],
    volume: &[i32; CCHANVOLUMES],
    p_data: &[i16],
    input_offset: i32,
    rate_scale: u32,
    out_count: i32,
) {
    if rate_scale == fix(1) {
        s_paint_stereo_from16(pbuf, volume, p_data, out_count);
        return;
    }
    let mut sample_index: i32 = 0;
    let mut sample_frac: u32 = input_offset as u32;
    for i in 0..out_count as usize {
        let si = sample_index as usize;
        let left = p_data[si] as i32;
        let right = p_data[si + 1] as i32;
        pbuf[i].left = pbuf[i].left.wrapping_add(volume[0].wrapping_mul(left) >> 8);
        pbuf[i].right = pbuf[i].right.wrapping_add(volume[1].wrapping_mul(right) >> 8);
        sample_frac = sample_frac.wrapping_add(rate_scale);
        sample_index += fix_intpart(sample_frac) << 1;
        sample_frac = fix_fracpart(sample_frac);
    }
}

/// `S_ShouldContinueMixing`.
pub fn s_should_continue_mixing(ch: &Channel) -> bool {
    if ch.is_sentence {
        return ch.current_word;
    }
    !ch.p_mixer.finished
}

// ============================ трансфер в DMA =================================

/// `S_TransferPaintBuffer` (свободная форма): `paint` — текущий пеинтбуфер
/// (`PAINTBUFFER`), `dma` — интерливнутый i16-буфер устройства длиной
/// `dma_samples` шортов (кольцевой, `dma.samples` в C). Возвращает
/// локальное `lpaintedtime` по окончании (в void-функции C не использовалось).
pub fn s_transfer_paint_buffer(
    paint: &[SamplePair],
    dma: &mut [i16],
    dma_samples: i32,
    paintedtime: i32,
    endtime: i32,
    reverse_channels: bool,
) -> i32 {
    let (ls, rs) = if reverse_channels { (1usize, 0usize) } else { (0usize, 1usize) };
    let sample_mask = (dma_samples >> 1) - 1;
    let mut lpaintedtime = paintedtime;
    let mut paint_pos: usize = 0; // snd_p в кадрах от начала PAINTBUFFER
    while lpaintedtime < endtime {
        let lpos = (lpaintedtime & sample_mask) as usize;
        let mut linear_count = (dma_samples >> 1) - lpos as i32;
        if lpaintedtime + linear_count > endtime {
            linear_count = endtime - lpaintedtime;
        }
        let out_base = lpos << 1;
        for k in 0..linear_count as usize {
            let frame = paint[paint_pos + k];
            let chan = [frame.left, frame.right];
            let mut val = chan[ls].wrapping_mul(256) >> 8;
            if val > 0x7fff {
                val = 0x7fff;
            } else if val < i16::MIN as i32 {
                val = i16::MIN as i32;
            }
            dma[out_base + 2 * k] = val as i16;
            let mut val = chan[rs].wrapping_mul(256) >> 8;
            if val > 0x7fff {
                val = 0x7fff;
            } else if val < i16::MIN as i32 {
                val = i16::MIN as i32;
            }
            dma[out_base + 2 * k + 1] = val as i16;
        }
        paint_pos += linear_count as usize;
        lpaintedtime += linear_count;
    }
    lpaintedtime
}

// ============================ 2x апсемплинг ==================================

/// `S_GetNextpFilter` (возвращает копию пары: i=-1/0/1 — из filtermem,
/// иначе `pbuffer[(i-2)*2+1]`).
pub fn s_get_next_p_filter(
    i: i32,
    pbuffer: &[SamplePair],
    pfiltermem: &[SamplePair],
) -> SamplePair {
    match i {
        -1 => pfiltermem[0],
        0 => pfiltermem[1],
        1 => pfiltermem[2],
        _ => pbuffer[((i - 2) * 2 + 1) as usize],
    }
}

fn cubic_interp(xm1: i32, x0: i32, x1: i32, x2: i32) -> i32 {
    // C: a=(3*(x0-x1)-xm1+x2)/2; b=2*x1+xm1-(5*x0+x2)/2; c=(x1-xm1)/2;
    // y = a/8 + b/4 + c/2 + x0   (finpos=0.5)
    let a = (3i32
        .wrapping_mul(x0.wrapping_sub(x1))
        .wrapping_sub(xm1)
        .wrapping_add(x2))
        / 2;
    let b = 2i32
        .wrapping_mul(x1)
        .wrapping_add(xm1)
        .wrapping_sub(5i32.wrapping_mul(x0).wrapping_add(x2) / 2);
    let c = x1.wrapping_sub(xm1) / 2;
    (a / 8).wrapping_add(b / 4).wrapping_add(c / 2).wrapping_add(x0)
}

/// `S_Interpolate2xCubic`; `temppaintbuffer` — глобальный temp C, явным параметром.
pub fn s_interpolate2x_cubic(
    pbuffer: &mut [SamplePair],
    pfiltermem: &mut [SamplePair],
    cfltmem: i32,
    count: i32,
    temppaintbuffer: &mut [SamplePair],
) {
    let up_count = count << 1;
    assert!(up_count <= PAINTBUFFER_SIZE as i32);
    let mut outpos: usize = 0;
    for i in 0..count {
        let ps0 = s_get_next_p_filter(i - 1, pbuffer, pfiltermem);
        let ps1 = s_get_next_p_filter(i, pbuffer, pfiltermem);
        let ps2 = s_get_next_p_filter(i + 1, pbuffer, pfiltermem);
        let ps3 = s_get_next_p_filter(i + 2, pbuffer, pfiltermem);
        temppaintbuffer[outpos] = ps1;
        outpos += 1;
        temppaintbuffer[outpos].left =
            cubic_interp(ps0.left, ps1.left, ps2.left, ps3.left);
        temppaintbuffer[outpos].right =
            cubic_interp(ps0.right, ps1.right, ps2.right, ps3.right);
        outpos += 1;
        assert!(outpos <= temppaintbuffer.len());
    }
    assert!(cfltmem >= 3);
    let up = up_count as usize;
    pfiltermem[0] = pbuffer[up - 5];
    pfiltermem[1] = pbuffer[up - 3];
    pfiltermem[2] = pbuffer[up - 1];
    for i in 0..up {
        pbuffer[i] = temppaintbuffer[i];
    }
}

/// `S_Interpolate2xLinear`.
pub fn s_interpolate2x_linear(
    pbuffer: &mut [SamplePair],
    pfiltermem: &mut [SamplePair],
    cfltmem: i32,
    count: i32,
) {
    let up_count = count << 1;
    assert!(up_count <= PAINTBUFFER_SIZE as i32);
    assert!(cfltmem >= 1);
    pbuffer[0].left = pfiltermem[0].left.wrapping_add(pbuffer[0].left) >> 1;
    pbuffer[0].right = pfiltermem[0].right.wrapping_add(pbuffer[0].right) >> 1;
    let mut i = 2usize;
    while (i as i32) < up_count {
        pbuffer[i].left = pbuffer[i].left.wrapping_add(pbuffer[i - 1].left) >> 1;
        pbuffer[i].right = pbuffer[i].right.wrapping_add(pbuffer[i - 1].right) >> 1;
        i += 2;
    }
    pfiltermem[0] = pbuffer[(up_count - 1) as usize];
}

/// `S_MixBufferUpsample2x`. `pfiltermem=None` трактуется как «без фильтра»
/// (в C комментарий обещает то же, хотя вызовы всегда передают память).
pub fn s_mix_buffer_upsample2x(
    count: i32,
    pbuffer: &mut [SamplePair],
    pfiltermem: Option<&mut [SamplePair]>,
    cfltmem: i32,
    filtertype: i32,
    lerping: bool,
    temppaintbuffer: &mut [SamplePair],
) {
    let up_count = count << 1;
    // обратным проходом дублируемsamples: [o0 o0 o1 o1 ...]
    let mut j = count - 1;
    let mut i = up_count - 1;
    while j >= 0 {
        pbuffer[i as usize] = pbuffer[j as usize];
        pbuffer[(i - 1) as usize] = pbuffer[j as usize];
        i -= 2;
        j -= 1;
    }
    if !lerping {
        return;
    }
    let Some(pfiltermem) = pfiltermem else { return };
    match filtertype {
        FILTERTYPE_LINEAR => s_interpolate2x_linear(pbuffer, pfiltermem, cfltmem, count),
        FILTERTYPE_CUBIC => {
            s_interpolate2x_cubic(pbuffer, pfiltermem, cfltmem, count, temppaintbuffer)
        }
        _ => {}
    }
}

// ============================ host trait (dedup) =============================

/// Внешние зависимости s_mix.c. // dedup: s_utils.c/s_load.c/s_main.c/s_vox.c/
/// s_mouth.c/client.h/s_dsp.c — в других батчах; здесь только контракт.
pub trait MixHost {
    /// `S_GetOutputData`: возвращает срез байтов источника и число доступных
    /// моно-сэмплов при позиции `sample_position` (int от double в C).
    fn get_output_data<'a>(
        &mut self,
        source: &'a WavData,
        sample_position: i32,
        sample_count: i32,
        use_loop: bool,
    ) -> (&'a [u8], i32);

    /// `S_LoadSound` != NULL (cache может подгрузить реализация).
    fn load_sound(&mut self, ch: &mut Channel) -> bool {
        ch.source().is_some()
    }
    /// `S_FreeChannel` (+SND_CloseMouth вне этого файла).
    fn free_channel(&mut self, ch: &mut Channel) {
        ch.sfx = None;
        ch.p_mixer = MixerChan::default();
    }
    /// `VOX_ModifyPitch`.
    fn vox_modify_pitch(&mut self, _ch: &mut Channel, pitch: f32) -> f32 {
        pitch
    }
    /// `VOX_MixDataToDevice` — stub по умолчанию (0 сэмплов).
    fn vox_mix_data_to_device(
        &mut self,
        _mixer: &mut Mixer,
        _ch: &mut Channel,
        _sample_count: i32,
        _output_rate: i32,
        _output_offset: i32,
    ) -> i32 {
        0
    }
    /// `SND_MoveMouth8` (источник доступен через ch.source()).
    fn move_mouth8(&mut self, _ch: &Channel, _count: i32) {}
    /// `SND_MoveMouth16`.
    fn move_mouth16(&mut self, _ch: &Channel, _count: i32) {}
    /// `CL_GetEntityByIndex(entnum) != NULL`.
    fn entity_exists(&mut self, _entnum: i32) -> bool {
        false
    }
    /// `CheckNewDspPresets`.
    fn check_new_dsp_presets(&mut self) {}
    /// `DSP_Process`.
    fn dsp_process(&mut self, _idsp: i32, _buf: &mut [SamplePair], _count: i32) {}
    /// `S_GetMasterVolume`.
    fn master_volume(&mut self) -> f32 {
        1.0
    }
    /// `S_GetMusicVolume`.
    fn music_volume(&mut self) -> f32 {
        1.0
    }
}

/// Минимальный хост: линейный/лупленный `S_GetOutputData` (логика из
/// s_utils.c перенесена сюда как реализация трейта), остальное — дефолты.
pub struct SimpleHost;

impl MixHost for SimpleHost {
    fn get_output_data<'a>(
        &mut self,
        source: &'a WavData,
        sample_position: i32,
        sample_count: i32,
        use_loop: bool,
    ) -> (&'a [u8], i32) {
        let mut pos = sample_position;
        // S_ConvertLoopedPosition
        if source.loop_start >= 0 && pos >= source.samples && use_loop {
            let loop_size = source.samples - source.loop_start;
            pos -= source.loop_start;
            if loop_size != 0 {
                pos = source.loop_start + pos % loop_size;
            }
        }
        let mut total = source.samples - pos;
        if total < 0 {
            total = 0;
        }
        let count = sample_count.min(total);
        let mut sample_size = source.width as i32 * source.channels as i32;
        if sample_size <= 0 {
            sample_size = 1;
        }
        if count <= 0 || pos < 0 {
            return (&[], 0);
        }
        let start = (pos * sample_size) as usize;
        let end = start.saturating_add((count * sample_size) as usize);
        match source.buffer.get(start..end.min(source.buffer.len())) {
            Some(slice) if !slice.is_empty() => (slice, count),
            _ => (&[], 0),
        }
    }
}

// ============================ Mixer (глобалы C) ==============================

/// Состояние s_mix.c: пеинтбуферы, scale-таблица и внешние скалярные глобалы
/// (paintedtime, dma.samples, s_rawend, listener/cl флаги, convar-значения).
pub struct Mixer {
    pub scaletable: [[i32; 256]; SND_SCALE_LEVELS],
    pub paintbuffer: [SamplePair; PAINTBUFFER_SIZE + 1],
    pub roombuffer: [SamplePair; PAINTBUFFER_SIZE + 1],
    pub streambuffer: [SamplePair; PAINTBUFFER_SIZE + 1],
    /// Глобальную в C, но ни в один paintbuffers[] не подключена.
    pub facingbuffer: [SamplePair; PAINTBUFFER_SIZE + 1],
    pub temppaintbuffer: [SamplePair; PAINTBUFFER_SIZE + 1],
    pub paintbuffers: [PaintBuffer; CPAINTBUFFERS],
    /// Индекс текущего пеинтбуфера (в C — указатель g_curpaintbuffer).
    pub cur_paintbuffer: usize,

    // dedup: внешние глобалы движка
    pub paintedtime: i32,
    pub dma_samples: i32, // dma.samples
    pub reverse_channels: bool,
    pub lerping: i32, // s_lerping->integer (идёт и как filtertype в S_MixUpsample)
    pub s_rawend: i32,
    pub raw_samples: [SamplePair; MAX_RAW_SAMPLES],
    pub listener_active: bool,
    pub listener_inmenu: bool,
    pub listener_paused: bool,
    pub client_background: bool, // cl.background
    pub key_dest: i32,           // cls.key_dest
    pub idsp_room: i32,
}

impl Default for Mixer {
    fn default() -> Self {
        let mut m = Self {
            scaletable: s_init_scaletable(),
            paintbuffer: [SamplePair::default(); PAINTBUFFER_SIZE + 1],
            roombuffer: [SamplePair::default(); PAINTBUFFER_SIZE + 1],
            streambuffer: [SamplePair::default(); PAINTBUFFER_SIZE + 1],
            facingbuffer: [SamplePair::default(); PAINTBUFFER_SIZE + 1],
            temppaintbuffer: [SamplePair::default(); PAINTBUFFER_SIZE + 1],
            paintbuffers: [PaintBuffer::default(); CPAINTBUFFERS],
            cur_paintbuffer: IPAINTBUFFER,
            paintedtime: 0,
            dma_samples: 0,
            reverse_channels: false,
            lerping: 0,
            s_rawend: 0,
            raw_samples: [SamplePair::default(); MAX_RAW_SAMPLES],
            listener_active: false,
            listener_inmenu: false,
            listener_paused: false,
            client_background: false,
            key_dest: KEY_GAME,
            idsp_room: 0,
        };
        m.mix_init_all_paintbuffers();
        m
    }
}

impl Mixer {
    pub fn new() -> Self {
        Self::default()
    }

    /// `S_InitScaletable`.
    pub fn s_init_scaletable(&mut self) {
        self.scaletable = s_init_scaletable();
    }

    fn resolved(&self, ipaintbuffer: usize) -> usize {
        self.paintbuffers[ipaintbuffer]
            .pbuf
            .expect("ASSERT(pbuf != NULL)")
    }

    /// Буфер пеинтбуфера по индексу (MIX_GetPFrontFromIPaint).
    pub fn buffer(&self, ipaintbuffer: usize) -> &[SamplePair; PAINTBUFFER_SIZE + 1] {
        match self.resolved(ipaintbuffer) {
            IPAINTBUFFER => &self.paintbuffer,
            IROOMBUFFER => &self.roombuffer,
            _ => &self.streambuffer,
        }
    }
    pub fn buffer_mut(
        &mut self,
        ipaintbuffer: usize,
    ) -> &mut [SamplePair; PAINTBUFFER_SIZE + 1] {
        match self.resolved(ipaintbuffer) {
            IPAINTBUFFER => &mut self.paintbuffer,
            IROOMBUFFER => &mut self.roombuffer,
            _ => &mut self.streambuffer,
        }
    }
    pub fn current_buffer(&self) -> &[SamplePair; PAINTBUFFER_SIZE + 1] {
        self.buffer(self.cur_paintbuffer)
    }
    pub fn current_buffer_mut(&mut self) -> &mut [SamplePair; PAINTBUFFER_SIZE + 1] {
        let cur = self.cur_paintbuffer;
        self.buffer_mut(cur)
    }

    // ---- MIX_*Activate/SetCurrent/GetCurrent (inline в C) ----

    /// `MIX_ActivatePaintbuffer`.
    pub fn mix_activate_paintbuffer(&mut self, ipaintbuffer: usize) {
        assert!(ipaintbuffer < CPAINTBUFFERS);
        self.paintbuffers[ipaintbuffer].factive = true;
    }
    /// `MIX_DeactivatePaintbuffer`.
    pub fn mix_deactivate_paintbuffer(&mut self, ipaintbuffer: usize) {
        assert!(ipaintbuffer < CPAINTBUFFERS);
        self.paintbuffers[ipaintbuffer].factive = false;
    }
    /// `MIX_SetCurrentPaintbuffer`.
    pub fn mix_set_current_paintbuffer(&mut self, ipaintbuffer: usize) {
        assert!(ipaintbuffer < CPAINTBUFFERS);
        let _ = self.resolved(ipaintbuffer); // ASSERT(g_curpaintbuffer != NULL)
        self.cur_paintbuffer = ipaintbuffer;
    }
    /// `MIX_GetCurrentPaintbufferIndex` (в C — поиск по указателю, фолбэк 0;
    /// здесь индекс хранится напрямую).
    pub fn mix_get_current_paintbuffer_index(&self) -> usize {
        self.cur_paintbuffer
    }
    /// `MIX_GetCurrentPaintbufferPtr` — индекс текущего (указатель в C).
    pub fn mix_get_current_paintbuffer_ptr(&self) -> usize {
        self.cur_paintbuffer
    }
    /// `MIX_DeactivateAllPaintbuffers`.
    pub fn mix_deactivate_all_paintbuffers(&mut self) {
        for p in &mut self.paintbuffers {
            p.factive = false;
        }
    }
    /// `MIX_ResetPaintbufferFilterCounters`.
    pub fn mix_reset_paintbuffer_filter_counters(&mut self) {
        for p in &mut self.paintbuffers {
            p.ifilter = FILTERTYPE_NONE;
        }
    }
    /// `MIX_ResetPaintbufferFilterCounter`.
    pub fn mix_reset_paintbuffer_filter_counter(&mut self, ipaintbuffer: usize) {
        assert!(ipaintbuffer < CPAINTBUFFERS);
        self.paintbuffers[ipaintbuffer].ifilter = 0;
    }
    /// `MIX_GetPFrontFromIPaint`.
    pub fn mix_get_p_front_from_i_paint(
        &self,
        ipaintbuffer: usize,
    ) -> &[SamplePair; PAINTBUFFER_SIZE + 1] {
        assert!(ipaintbuffer < CPAINTBUFFERS);
        self.buffer(ipaintbuffer)
    }
    pub fn mix_get_p_front_from_i_paint_mut(
        &mut self,
        ipaintbuffer: usize,
    ) -> &mut [SamplePair; PAINTBUFFER_SIZE + 1] {
        assert!(ipaintbuffer < CPAINTBUFFERS);
        self.buffer_mut(ipaintbuffer)
    }
    /// `MIX_GetPPaintFromIPaint`.
    pub fn mix_get_p_paint_from_i_paint(&self, ipaint: usize) -> &PaintBuffer {
        assert!(ipaint < CPAINTBUFFERS);
        &self.paintbuffers[ipaint]
    }

    /// `MIX_FreeAllPaintbuffers`: memset структур (pbuf = NULL).
    pub fn mix_free_all_paintbuffers(&mut self) {
        self.paintbuffers = [PaintBuffer::default(); CPAINTBUFFERS];
    }

    /// `MIX_InitAllPaintbuffers`.
    pub fn mix_init_all_paintbuffers(&mut self) {
        self.mix_free_all_paintbuffers();
        self.paintbuffers[IPAINTBUFFER].pbuf = Some(IPAINTBUFFER);
        self.paintbuffers[IROOMBUFFER].pbuf = Some(IROOMBUFFER);
        self.paintbuffers[ISTREAMBUFFER].pbuf = Some(ISTREAMBUFFER);
        self.mix_set_current_paintbuffer(IPAINTBUFFER);
    }

    /// `S_TransferPaintBuffer` по текущему пеинтбуферу.
    pub fn s_transfer_paint_buffer(&self, dma: &mut [i16], endtime: i32) {
        let paint = self.current_buffer();
        s_transfer_paint_buffer(
            paint,
            dma,
            self.dma_samples,
            self.paintedtime,
            endtime,
            self.reverse_channels,
        );
    }

    // ---- channel mixing ----

    /// `S_MixChannel`: микс в текущий пеинтбуфер начиная с `output_offset`.
    /// 16-битные данные распаковываются из байтов LE в Vec<i16> (без unsafe).
    pub fn s_mix_channel(
        &mut self,
        ch: &Channel,
        data: &[u8],
        output_offset: i32,
        input_offset: i32,
        frac_rate: u32,
        out_count: i32,
    ) {
        let source = ch.source().expect("ASSERT(pSource != NULL)");
        let channels = source.channels;
        let width = source.width;
        let pvol = [
            bound_i(0, ch.leftvol, 255),
            bound_i(0, ch.rightvol, 255),
        ];
        let data16: Vec<i16> = if width != 1 {
            data.chunks_exact(2)
                .map(|c| i16::from_le_bytes([c[0], c[1]]))
                .collect()
        } else {
            Vec::new()
        };
        let table = &self.scaletable;
        let cur = self.cur_paintbuffer;
        let idx = self.resolved(cur);
        let off = output_offset as usize;
        let apply = |buf: &mut [SamplePair]| {
            if channels == 1 {
                if width == 1 {
                    s_mix8_mono(table, buf, &pvol, data, input_offset, frac_rate, out_count);
                } else {
                    s_mix16_mono(buf, &pvol, &data16, input_offset, frac_rate, out_count);
                }
            } else if width == 1 {
                s_mix8_stereo(table, buf, &pvol, data, input_offset, frac_rate, out_count);
            } else {
                s_mix16_stereo(buf, &pvol, &data16, input_offset, frac_rate, out_count);
            }
        };
        match idx {
            IPAINTBUFFER => apply(&mut self.paintbuffer[off..]),
            IROOMBUFFER => apply(&mut self.roombuffer[off..]),
            _ => apply(&mut self.streambuffer[off..]),
        }
    }

    /// `S_MixDataToDevice`.
    pub fn s_mix_data_to_device<H: MixHost>(
        &mut self,
        host: &mut H,
        ch: &mut Channel,
        mut sample_count: i32,
        output_rate: i32,
        mut output_offset: i32,
    ) -> i32 {
        let starting_offset = output_offset;
        let src_rate = ch.source().expect("ASSERT(pSource != NULL)").rate as f32;
        // C: float inputRate = pitch * cache->rate; float rate = inputRate / outputRate
        let rate: f32 = ch.pitch * src_rate / output_rate as f32;

        if ch.p_mixer.finished {
            return 0;
        }
        if ch.p_mixer.forced_end_sample != 0.0 {
            let samples_required = (sample_count as f32 * rate) as i32;
            if ch.p_mixer.sample + samples_required as f64
                >= ch.p_mixer.forced_end_sample
            {
                ch.p_mixer.finished = true;
                sample_count =
                    ((ch.p_mixer.forced_end_sample - ch.p_mixer.sample) / rate as f64) as i32;
            }
        }

        let mut exhausted = false;
        while sample_count > 0 {
            let output_sample_count: i32;
            {
                // C: rate*sampleCount — float-произведение, затем + double sample
                let end = ch.p_mixer.sample + (rate * sample_count as f32) as f64;
                let input_sample_count =
                    (end.ceil() - ch.p_mixer.sample.floor()) as i32;
                let source = ch.source().expect("ASSERT(pSource != NULL)");
                let (data, available) = host.get_output_data(
                    source,
                    ch.p_mixer.sample as i32,
                    input_sample_count,
                    ch.use_loop,
                );
                if available == 0 {
                    exhausted = true;
                    break;
                }
                let sample_fraction = ch.p_mixer.sample - ch.p_mixer.sample.floor();
                output_sample_count = if available < input_sample_count {
                    ((available as f64 - sample_fraction) / rate as f64).ceil() as i32
                } else {
                    sample_count
                };
                debug_assert!(
                    (sample_fraction
                        + (rate * (output_sample_count - 1) as f32) as f64)
                        .floor()
                        <= available as f64
                );
                let saved = self.mix_get_current_paintbuffer_index();
                for i in 0..CPAINTBUFFERS {
                    if self.paintbuffers[i].factive {
                        self.mix_set_current_paintbuffer(i);
                        self.s_mix_channel(
                            ch,
                            data,
                            output_offset,
                            fix_float(sample_fraction),
                            fix_float_f32(rate) as u32,
                            output_sample_count,
                        );
                    }
                }
                self.mix_set_current_paintbuffer(saved);
            }
            // C: pMixer.sample += outputSampleCount * rate (float-произведение)
            ch.p_mixer.sample += (output_sample_count as f32 * rate) as f64;
            output_offset += output_sample_count;
            sample_count -= output_sample_count;
        }
        let _ = exhausted;
        if sample_count > 0 {
            ch.p_mixer.finished = true;
        }
        output_offset - starting_offset
    }

    /// `MIX_MixChannelsToPaintbuffer`.
    pub fn mix_mix_channels_to_paintbuffer<H: MixHost>(
        &mut self,
        host: &mut H,
        channels: &mut [Channel],
        endtime: i32,
        rate: i32,
        output_rate: i32,
    ) {
        assert!(output_rate <= SOUND_DMA_SPEED);
        debug_assert!(
            ((endtime - self.paintedtime) & 0x3) == 0 || output_rate == SOUND_DMA_SPEED
        );
        let sample_count = (endtime - self.paintedtime) / (SOUND_DMA_SPEED / output_rate);
        if sample_count <= 0 {
            return;
        }
        for ch in channels.iter_mut() {
            if ch.sfx.is_none() {
                continue;
            }
            if !self.client_background {
                if self.key_dest == KEY_CONSOLE && ch.localsound {
                    // play, playvol — fallthrough
                } else if (self.listener_inmenu || self.listener_paused) && !ch.localsound {
                    continue;
                } else if !self.listener_inmenu && !self.listener_active && !ch.staticsound {
                    continue;
                }
            } else if self.key_dest == KEY_CONSOLE {
                continue; // silent mode in console
            }

            let has_source = host.load_sound(ch);
            let (src_rate, src_width, src_loop_start) = match ch.source() {
                Some(s) => (s.rate as i32, s.width, s.loop_start),
                None => (0, 0, 0),
            };

            let mut b_zero_volume = ch.leftvol == 0 && ch.rightvol == 0;
            if !b_zero_volume && ch.leftvol <= 5 && ch.rightvol <= 5 {
                b_zero_volume = true;
            }

            // Ветка C дословно (см. SUMMARY: zero-vol + non-loop НЕ пропускается).
            if !has_source || (b_zero_volume && src_loop_start == -1) {
                if !has_source {
                    host.free_channel(ch);
                    continue;
                }
            } else if b_zero_volume {
                continue;
            }

            match rate {
                SOUND_11K | SOUND_22K | SOUND_44K => {
                    if rate != src_rate {
                        continue;
                    }
                }
                _ => {}
            }

            if ch.is_sentence {
                let p = ch.base_pitch as f32 * 0.01f32;
                ch.pitch = host.vox_modify_pitch(ch, p);
            } else {
                ch.pitch = ch.base_pitch as f32 * 0.01f32;
            }

            if host.entity_exists(ch.entnum) && ch.entchannel == CHAN_VOICE {
                if src_width == 1 {
                    host.move_mouth8(ch, sample_count);
                } else {
                    host.move_mouth16(ch, sample_count);
                }
            }

            if ch.is_sentence {
                host.vox_mix_data_to_device(self, ch, sample_count, output_rate, 0);
            } else {
                self.s_mix_data_to_device(host, ch, sample_count, output_rate, 0);
            }

            if !s_should_continue_mixing(ch) {
                host.free_channel(ch);
            }
        }
    }

    /// `S_MixUpsample` для текущего пеинтбуфера.
    pub fn s_mix_upsample(&mut self, sample_count: i32, filtertype: i32) {
        let cur = self.cur_paintbuffer;
        let ifilter = self.paintbuffers[cur].ifilter;
        assert!(ifilter < CPAINTFILTERS as i32);
        let mut flt = self.paintbuffers[cur].fltmem[ifilter as usize];
        let idx = self.resolved(cur);
        let lerping = self.lerping != 0;
        match idx {
            IPAINTBUFFER => s_mix_buffer_upsample2x(
                sample_count,
                &mut self.paintbuffer,
                Some(&mut flt[..]),
                CPAINTFILTERMEM as i32,
                filtertype,
                lerping,
                &mut self.temppaintbuffer,
            ),
            IROOMBUFFER => s_mix_buffer_upsample2x(
                sample_count,
                &mut self.roombuffer,
                Some(&mut flt[..]),
                CPAINTFILTERMEM as i32,
                filtertype,
                lerping,
                &mut self.temppaintbuffer,
            ),
            _ => s_mix_buffer_upsample2x(
                sample_count,
                &mut self.streambuffer,
                Some(&mut flt[..]),
                CPAINTFILTERMEM as i32,
                filtertype,
                lerping,
                &mut self.temppaintbuffer,
            ),
        }
        self.paintbuffers[cur].fltmem[ifilter as usize] = flt;
        self.paintbuffers[cur].ifilter += 1;
    }

    /// `MIX_MixUpsampleBuffer`.
    pub fn mix_mix_upsample_buffer<H: MixHost>(
        &mut self,
        host: &mut H,
        channels: &mut [Channel],
        ipaintbuffer: usize,
        end: i32,
        count: i32,
    ) {
        let ipaintcur = self.mix_get_current_paintbuffer_index();
        self.mix_reset_paintbuffer_filter_counter(ipaintbuffer);
        self.mix_deactivate_all_paintbuffers();
        self.mix_activate_paintbuffer(ipaintbuffer);
        self.mix_set_current_paintbuffer(ipaintbuffer);

        self.mix_mix_channels_to_paintbuffer(host, channels, end, SOUND_11K, SOUND_11K);
        let lerping = self.lerping;
        self.s_mix_upsample(count / (SOUND_DMA_SPEED / SOUND_11K), lerping);

        self.mix_mix_channels_to_paintbuffer(host, channels, end, SOUND_22K, SOUND_22K);
        self.s_mix_upsample(count / (SOUND_DMA_SPEED / SOUND_22K), lerping);

        self.mix_mix_channels_to_paintbuffer(host, channels, end, SOUND_44K, SOUND_DMA_SPEED);

        self.mix_deactivate_all_paintbuffers();
        self.mix_set_current_paintbuffer(ipaintcur);
    }

    /// `MIX_MixStreamBuffer`.
    pub fn mix_mix_stream_buffer(&mut self, end: i32) {
        let painted = self.paintedtime;
        if self.listener_paused || self.s_rawend < painted {
            if end > painted {
                let n = (end - painted) as usize;
                let m = n.min(self.streambuffer.len());
                for s in &mut self.streambuffer[..m] {
                    *s = SamplePair::default();
                }
            }
        } else {
            let stop = end.min(self.s_rawend);
            let mut i = painted;
            while i < stop {
                let src = self.raw_samples[(i & (MAX_RAW_SAMPLES as i32 - 1)) as usize];
                self.streambuffer[(i - painted) as usize] = src;
                i += 1;
            }
            while i < end {
                self.streambuffer[(i - painted) as usize] = SamplePair::default();
                i += 1;
            }
        }
    }

    /// `MIX_UpsampleAllPaintbuffers`.
    pub fn mix_upsample_all_paintbuffers<H: MixHost>(
        &mut self,
        host: &mut H,
        channels: &mut [Channel],
        end: i32,
        count: i32,
    ) {
        self.mix_mix_stream_buffer(end);

        self.mix_deactivate_all_paintbuffers();
        self.mix_reset_paintbuffer_filter_counters();
        self.mix_activate_paintbuffer(IROOMBUFFER);

        self.mix_mix_channels_to_paintbuffer(host, channels, end, SOUND_11K, SOUND_11K);
        self.mix_set_current_paintbuffer(IROOMBUFFER);
        let lerping = self.lerping;
        self.s_mix_upsample(count / (SOUND_DMA_SPEED / SOUND_11K), lerping);

        self.mix_mix_channels_to_paintbuffer(host, channels, end, SOUND_22K, SOUND_22K);
        self.mix_set_current_paintbuffer(IROOMBUFFER);
        self.s_mix_upsample(count / (SOUND_DMA_SPEED / SOUND_22K), lerping);

        self.mix_mix_channels_to_paintbuffer(host, channels, end, SOUND_44K, SOUND_DMA_SPEED);

        self.mix_deactivate_all_paintbuffers();
        self.mix_set_current_paintbuffer(IPAINTBUFFER);
    }

    /// `MIX_ClearAllPaintBuffers`.
    pub fn mix_clear_all_paint_buffers(&mut self, sample_count: i32, clear_filters: bool) {
        let count = sample_count.min(PAINTBUFFER_SIZE as i32);
        if count >= 0 {
            let n = (count as usize) + 1; // C: (count+1) пар
            for i in 0..CPAINTBUFFERS {
                if self.paintbuffers[i].pbuf.is_some() {
                    match self.resolved(i) {
                        IPAINTBUFFER => {
                            for s in &mut self.paintbuffer[..n] {
                                *s = SamplePair::default();
                            }
                        }
                        IROOMBUFFER => {
                            for s in &mut self.roombuffer[..n] {
                                *s = SamplePair::default();
                            }
                        }
                        _ => {
                            for s in &mut self.streambuffer[..n] {
                                *s = SamplePair::default();
                            }
                        }
                    }
                }
                if clear_filters {
                    self.paintbuffers[i].fltmem =
                        [[SamplePair::default(); CPAINTFILTERMEM]; CPAINTFILTERS];
                }
            }
        }
        if clear_filters {
            self.mix_reset_paintbuffer_filter_counters();
        }
    }

    /// `MIX_MixPaintbuffers`: pb3 = pb1 + (pb2*gain)>>8, gain = 256*fgain.
    /// pb3 может совпадать с pb1/pb2 (поэлементно — как в C).
    pub fn mix_mix_paintbuffers(
        &mut self,
        ibuf1: usize,
        ibuf2: usize,
        ibuf3: usize,
        count: i32,
        fgain: f32,
    ) {
        let gain = (256.0f32 * fgain) as i32;
        assert!(count <= PAINTBUFFER_SIZE as i32);
        assert!(ibuf1 < CPAINTBUFFERS && ibuf2 < CPAINTBUFFERS && ibuf3 < CPAINTBUFFERS);
        for i in 0..count as usize {
            // Порядок C дословно: сначала pbuf3 = pbuf1 (оба канала), затем
            // чтение pbuf2. При ibuf3 == ibuf2 pbuf2 уже перезаписан pbuf1.
            let s1 = self.buffer(ibuf1)[i];
            self.buffer_mut(ibuf3)[i] = s1;
            let s2 = self.buffer(ibuf2)[i];
            let dest = self.buffer_mut(ibuf3);
            dest[i].left = dest[i].left.wrapping_add(s2.left.wrapping_mul(gain) >> 8);
            dest[i].right = dest[i].right.wrapping_add(s2.right.wrapping_mul(gain) >> 8);
        }
    }

    /// `MIX_CompressPaintbuffer`: CLIP по каждому каналу.
    pub fn mix_compress_paintbuffer(&mut self, ipaint: usize, count: i32) {
        let buf = self.buffer_mut(ipaint);
        for s in &mut buf[..count as usize] {
            s.left = clip(s.left);
            s.right = clip(s.right);
        }
    }

    /// `MIX_PaintChannels`.
    pub fn mix_paint_channels<H: MixHost>(
        &mut self,
        host: &mut H,
        channels: &mut [Channel],
        dma: &mut [i16],
        endtime: i32,
    ) {
        host.check_new_dsp_presets();
        while self.paintedtime < endtime {
            let end = if endtime - self.paintedtime > PAINTBUFFER_SIZE as i32 {
                self.paintedtime + PAINTBUFFER_SIZE as i32
            } else {
                endtime
            };
            let count = end - self.paintedtime;

            self.mix_clear_all_paint_buffers(count, false);
            self.mix_upsample_all_paintbuffers(host, channels, end, count);

            let idsp = self.idsp_room;
            host.dsp_process(idsp, &mut self.roombuffer[..count as usize], count);

            let master = host.master_volume();
            self.mix_mix_paintbuffers(IPAINTBUFFER, IROOMBUFFER, IPAINTBUFFER, count, master);
            let music = host.music_volume();
            self.mix_mix_paintbuffers(IPAINTBUFFER, ISTREAMBUFFER, IPAINTBUFFER, count, music);

            self.mix_compress_paintbuffer(IPAINTBUFFER, count);
            self.mix_set_current_paintbuffer(IPAINTBUFFER);
            self.s_transfer_paint_buffer(dma, end);
            self.paintedtime = end;
        }
    }
}

// ============================ тесты ==========================================

#[cfg(test)]
mod tests {
    use super::*;

    fn pairs(v: &[(i32, i32)]) -> Vec<SamplePair> {
        v.iter().map(|&(l, r)| SamplePair::new(l, r)).collect()
    }

    fn chan16_mono(samples: &[i16], rate: u16, leftvol: i32, rightvol: i32) -> Channel {
        let mut buffer = Vec::with_capacity(samples.len() * 2);
        for s in samples {
            buffer.extend_from_slice(&s.to_le_bytes());
        }
        Channel {
            sfx: Some(Sfx {
                name: "t.wav".into(),
                cache: Some(WavData {
                    rate,
                    width: 2,
                    channels: 1,
                    loop_start: -1,
                    samples: samples.len() as i32,
                    buffer,
                    ..Default::default()
                }),
            }),
            leftvol,
            rightvol,
            base_pitch: 100,
            pitch: 1.0,
            ..Default::default()
        }
    }

    #[test]
    fn scaletable_values() {
        let t = s_init_scaletable();
        assert_eq!(t[0][200], 0);
        assert_eq!(t[127][255], -254); // (i8)255=-1 *127*2
        assert_eq!(t[64][128], -16384); // -128*64*2
        assert_eq!(t[128 - 1][127], 127 * 127 * 2);
    }

    #[test]
    fn paint_mono_from8_uses_scaletable() {
        let t = s_init_scaletable();
        let mut buf = pairs(&[(0, 0), (0, 0)]);
        // volume 255>>1 = 127; data 128 -> -128*127*2 = -32512; data 0 -> 0
        s_paint_mono_from8(&t, &mut buf, &[255, 255], &[128, 0], 2);
        assert_eq!(buf[0], SamplePair::new(-32512, -32512));
        assert_eq!(buf[1], SamplePair::new(0, 0));
    }

    #[test]
    fn paint_stereo_from16_and_mono16() {
        let mut buf = pairs(&[(0, 0)]);
        s_paint_stereo_from16(&mut buf, &[128, 256], &[1000, -1000], 1);
        assert_eq!(buf[0], SamplePair::new(500, -1000));

        let mut buf = pairs(&[(7, 7)]);
        s_paint_mono_from16(&mut buf, &[128, 255], &[1000], 1);
        assert_eq!(buf[0], SamplePair::new(507, 7 + 996));
    }

    #[test]
    fn paint_stereo_from8_byte_order() {
        let t = s_init_scaletable();
        let mut buf = pairs(&[(0, 0)]);
        // vol idx 64 (128>>1): byte127 -> 127*64*2=16256; byte128 -> -16384
        s_paint_stereo_from8(&t, &mut buf, &[128, 128], &[127, 128], 1);
        assert_eq!(buf[0], SamplePair::new(16256, -16384));
    }

    #[test]
    fn mix16_mono_resample_double_rate_skips() {
        let mut buf = pairs(&[(0, 0), (0, 0), (0, 0)]);
        // rate FIX(2): индексы 0,2,4; vol 256 => без масштаба
        s_mix16_mono(&mut buf, &[256, 256], &[10, 20, 30, 40, 50], 0, fix(2), 3);
        assert_eq!(
            buf,
            pairs(&[(10, 10), (30, 30), (50, 50)])
        );
    }

    #[test]
    fn mix16_mono_resample_half_rate_repeats_with_frac() {
        let mut buf = pairs(&[(0, 0), (0, 0), (0, 0), (0, 0)]);
        // rate 0.5: frac accumulates; intpart 0,0,1,0... индексы 0,0,1,1
        s_mix16_mono(&mut buf, &[256, 256], &[10, 20], 0, fix(1) / 2, 4);
        assert_eq!(buf, pairs(&[(10, 10), (10, 10), (20, 20), (20, 20)]));
    }

    #[test]
    fn mix8_stereo_rate1_fast_path() {
        let t = s_init_scaletable();
        let mut buf = pairs(&[(0, 0), (0, 0)]);
        // vol idx 127: byte128=(s8)-128 -> -128*127*2=-32512;
        // byte127=(s8)127 -> 127*127*2=32258 (по C S_InitScaletable)
        s_mix8_stereo(&t, &mut buf, &[255, 255], &[128, 127, 128, 127], 0, fix(1), 2);
        assert_eq!(
            buf,
            pairs(&[(-32512, 32258), (-32512, 32258)])
        );
    }

    #[test]
    fn transfer_wraps_and_clamps() {
        let paint = pairs(&[
            (1000, 1001),
            (2000, 2001),
            (3000, 3001),
            (40000, -40000),
            (5000, 5001),
            (6000, 6001),
        ]);
        let mut dma = vec![0i16; 8];
        // dma_samples=8 (4 кадра, mask=3); end=6 по C: 1-й blast пишет
        // paint[0..4] в слоты 0..3 (frame3 клампится 40000/-40000 ->
        // 32767/-32768), 2-й blast (lpaintedtime=4, lpos=0) перезаписывает
        // только слоты 0..1 значениями paint[4..6]; слоты 2..3 не тронуты.
        s_transfer_paint_buffer(&paint, &mut dma, 8, 0, 6, false);
        assert_eq!(
            dma,
            vec![5000, 5001, 6000, 6001, 3000, 3001, i16::MAX, i16::MIN]
        );
    }

    #[test]
    fn transfer_clips_and_reverses() {
        let paint = pairs(&[(40000, -40000)]);
        let mut dma = vec![0i16; 4];
        s_transfer_paint_buffer(&paint, &mut dma, 4, 0, 1, true);
        assert_eq!(dma[0], i16::MIN);
        assert_eq!(dma[1], 32767);
    }

    #[test]
    fn upsample_none_duplicates() {
        let mut buf = pairs(&[(1, -1), (2, -2), (3, -3), (9, 9), (9, 9), (9, 9)]);
        let mut flt = [SamplePair::default(); 3];
        let mut tmp = [SamplePair::default(); PAINTBUFFER_SIZE + 1];
        s_mix_buffer_upsample2x(3, &mut buf, Some(&mut flt), 3, FILTERTYPE_NONE, true, &mut tmp);
        assert_eq!(&buf[..6], &pairs(&[(1, -1), (1, -1), (2, -2), (2, -2), (3, -3), (3, -3)])[..]);
    }

    #[test]
    fn upsample_linear() {
        let mut buf = pairs(&[(0, 0), (0, 0), (8, 8), (8, 8), (16, 16), (16, 16)]);
        let mut flt = [SamplePair::new(10, 10), SamplePair::default(), SamplePair::default()];
        s_interpolate2x_linear(&mut buf, &mut flt, 3, 3);
        assert_eq!(&buf[..6], &pairs(&[(5, 5), (0, 0), (4, 4), (8, 8), (12, 12), (16, 16)])[..]);
        assert_eq!(flt[0], SamplePair::new(16, 16));
    }

    #[test]
    fn upsample_cubic_ramp() {
        // дублированный рамп [0,0,8,8,16,16,24,24], filtermem нули
        let orig = [0, 0, 8, 8, 16, 16, 24, 24];
        let mut buf: Vec<SamplePair> = orig.iter().map(|&v| SamplePair::new(v, v)).collect();
        let mut flt = [SamplePair::default(); 3];
        let mut tmp = [SamplePair::default(); PAINTBUFFER_SIZE + 1];
        s_interpolate2x_cubic(&mut buf, &mut flt, 3, 4, &mut tmp);
        let got: Vec<i32> = buf[..8].iter().map(|p| p.left).collect();
        assert_eq!(got, vec![0, 0, 0, -1, 0, 4, 8, 12]);
        assert!(buf[..8].iter().all(|p| p.left == p.right));
        assert_eq!(flt[0].left, 8);
        assert_eq!(flt[1].left, 16);
        assert_eq!(flt[2].left, 24);
    }

    #[test]
    fn mix_paintbuffers_gain_and_alias() {
        let mut m = Mixer::new();
        m.paintbuffer[0] = SamplePair::new(100, 100);
        m.roombuffer[0] = SamplePair::new(1000, -1000);
        m.mix_mix_paintbuffers(IPAINTBUFFER, IROOMBUFFER, IPAINTBUFFER, 1, 0.5);
        assert_eq!(m.paintbuffer[0], SamplePair::new(600, -400));
    }

    #[test]
    fn mix_paintbuffers_alias_dest_eq_src2_follows_c_order() {
        // C последовательно: pbuf3=pbuf1, затем += pbuf2*gain>>8.
        // При ibuf3==ibuf2 pbuf2 при чтении уже равен pbuf1:
        // 100 + (100*128)>>8 = 150, а не 100 + (1000*128)>>8 = 600.
        let mut m = Mixer::new();
        m.paintbuffer[0] = SamplePair::new(100, 100);
        m.roombuffer[0] = SamplePair::new(1000, -1000);
        m.mix_mix_paintbuffers(IPAINTBUFFER, IROOMBUFFER, IROOMBUFFER, 1, 0.5);
        assert_eq!(m.roombuffer[0], SamplePair::new(150, 150));
    }

    #[test]
    fn compress_clips_to_32760() {
        let mut m = Mixer::new();
        m.paintbuffer[0] = SamplePair::new(99999, -99999);
        m.mix_compress_paintbuffer(IPAINTBUFFER, 1);
        assert_eq!(m.paintbuffer[0], SamplePair::new(32760, -32760));
        assert_eq!(clip(-32760), -32760);
    }

    #[test]
    fn clear_all_zeroes_count_plus1_and_filters() {
        let mut m = Mixer::new();
        m.paintbuffer[0] = SamplePair::new(5, 5);
        m.paintbuffer[1] = SamplePair::new(5, 5);
        m.paintbuffer[2] = SamplePair::new(5, 5);
        m.paintbuffers[0].fltmem[0][0] = SamplePair::new(7, 7);
        m.paintbuffers[0].ifilter = 2;
        m.mix_clear_all_paint_buffers(1, true);
        assert_eq!(m.paintbuffer[0], SamplePair::default());
        assert_eq!(m.paintbuffer[1], SamplePair::default());
        assert_eq!(m.paintbuffer[2], SamplePair::new(5, 5)); // count+1 = 2 пары
        assert_eq!(m.paintbuffers[0].fltmem[0][0], SamplePair::default());
        assert_eq!(m.paintbuffers[0].ifilter, 0);
    }

    #[test]
    fn should_continue_sentence_and_finished() {
        let mut ch = Channel::default();
        assert!(s_should_continue_mixing(&ch));
        ch.p_mixer.finished = true;
        assert!(!s_should_continue_mixing(&ch));
        ch.is_sentence = true;
        ch.current_word = true;
        assert!(s_should_continue_mixing(&ch));
        ch.current_word = false;
        assert!(!s_should_continue_mixing(&ch));
    }

    #[test]
    fn mix_data_to_device_mono16_exact_end_then_finished() {
        let mut m = Mixer::new();
        m.mix_activate_paintbuffer(IPAINTBUFFER);
        let mut ch = chan16_mono(&[1000, -1000, 2000], SOUND_44K as u16, 128, 255);
        let mut host = SimpleHost;
        let n = m.s_mix_data_to_device(&mut host, &mut ch, 3, SOUND_DMA_SPEED, 0);
        assert_eq!(n, 3);
        assert_eq!(m.paintbuffer[0], SamplePair::new(500, 996));
        // арифметический сдвиг в C: (-1000*255)>>8 = -997 (floor, не trunc к нулю)
        assert_eq!(m.paintbuffer[1], SamplePair::new(-500, -997));
        assert_eq!(m.paintbuffer[2], SamplePair::new(1000, 1992));
        assert_eq!(ch.p_mixer.sample, 3.0);
        assert!(!ch.p_mixer.finished);
        // следующий вызов: данных нет -> finished
        let n = m.s_mix_data_to_device(&mut host, &mut ch, 3, SOUND_DMA_SPEED, 0);
        assert_eq!(n, 0);
        assert!(ch.p_mixer.finished);
    }

    #[test]
    fn mix_channels_to_paintbuffer_integration() {
        let mut m = Mixer::new();
        m.listener_active = true;
        m.mix_activate_paintbuffer(IROOMBUFFER);
        let mut chans = vec![chan16_mono(&[1000, 2000, 3000], SOUND_44K as u16, 255, 255)];
        let mut host = SimpleHost;
        m.mix_mix_channels_to_paintbuffer(&mut host, &mut chans, 3, 0, SOUND_DMA_SPEED);
        assert_eq!(m.roombuffer[1], SamplePair::new(1992, 1992));
        assert_eq!(chans[0].p_mixer.sample, 3.0);
        assert!(chans[0].sfx.is_some()); // не finished — не освобождён
    }

    #[test]
    fn mix_channels_zero_volume_looping_skips_but_nonloopable_mixes_through() {
        // loop_start != -1 + zero vol -> else-if continue (канал жив, sample не двинут)
        let mut m = Mixer::new();
        m.listener_active = true;
        m.mix_activate_paintbuffer(IROOMBUFFER);
        let mut ch = chan16_mono(&[1000, 1000], SOUND_44K as u16, 0, 0);
        ch.sfx.as_mut().unwrap().cache.as_mut().unwrap().loop_start = 0;
        let mut chans = vec![ch];
        let mut host = SimpleHost;
        m.mix_mix_channels_to_paintbuffer(&mut host, &mut chans, 2, 0, SOUND_DMA_SPEED);
        assert_eq!(chans[0].p_mixer.sample, 0.0);
        assert!(chans[0].sfx.is_some());
    }

    #[test]
    fn stream_buffer_copy_and_zero_tail() {
        let mut m = Mixer::new();
        m.paintedtime = 0;
        m.s_rawend = 2;
        m.raw_samples[0] = SamplePair::new(11, 12);
        m.raw_samples[1] = SamplePair::new(21, 22);
        m.streambuffer[2] = SamplePair::new(99, 99);
        m.mix_mix_stream_buffer(3);
        assert_eq!(m.streambuffer[0].left, 11);
        assert_eq!(m.streambuffer[1].left, 21);
        assert_eq!(m.streambuffer[2], SamplePair::default());
    }

    #[test]
    fn init_free_paintbuffers() {
        let mut m = Mixer::new();
        m.mix_set_current_paintbuffer(IROOMBUFFER);
        assert_eq!(m.mix_get_current_paintbuffer_index(), IROOMBUFFER);
        m.mix_free_all_paintbuffers();
        assert!(m.paintbuffers[0].pbuf.is_none());
        m.mix_init_all_paintbuffers();
        assert_eq!(m.paintbuffers[2].pbuf, Some(ISTREAMBUFFER));
        assert_eq!(m.mix_get_current_paintbuffer_index(), IPAINTBUFFER);
    }

    #[test]
    fn fix_helpers() {
        assert_eq!(fix(1), 1 << 28);
        assert_eq!(fix_float(0.5), 1 << 27);
        assert_eq!(fix_float(-1.5), -((1 << 28) + (1 << 27)));
        assert_eq!(fix_intpart(fix(3) + 12345), 3);
        assert_eq!(fix_fracpart(fix(3) + 12345), 12345);
        assert_eq!(fix_intpart(0u32.wrapping_sub(1)), -1);
    }
}
