//! Порт `synth.c` + `synth.h` (libmpg, compact mpg123) на Rust.
//!
//! Полифазный синтез (polyphase filterbank): `synth_1to1` — DCT64 по 32
//! субполосам + оконное суммирование по `decwin`, выход i16 с клиппингом.
//! Обёртки: stereo (два вызова 1to1), mono->stereo дублирование,
//! mono уплотнение в один канал.
//!
//! dedup: типы состояния (`SynthHandle`, `SynthTable`, `OutBuffer`-поля) —
//! локальная копия полей `mpg123_handle_t`, нужных только synth.c; при
//! интеграции слить с центральным хэндлом (батчи dct64/tabinit/frame).
//! dedup: `dct64`/`dct64_core` — локальная реализация из dct64.c; при
//! интеграции заменить внешним батчем dct64.
//! dedup: `make_decode_tables`/`INTWINBASE` — локальная реализация из
//! tabinit.c; при интеграции заменить внешним батчем tabinit.

/// Мы используем autoincrement и потому нуждаемся в этой переadjustировке
/// для window/b0.
pub const BACKPEDAL: i32 = 0x10;
/// Один блок декодирования — 64 сэмпла.
pub const BLOCK: i32 = 0x40;

/// Шаг одной float-корзины (`0x110` float в rawbuffs).
const BUF_STRIDE: usize = 0x110;
/// Размер decwin: `(512 + 32) * sizeof(float)` в frame.c.
pub const DECWIN_SIZE: usize = 512 + 32;

pub const MPG123_OK: i32 = 0;
pub const MPG123_ERR: i32 = -1;
/// enum mpg123_errors: OK=0, далее по порядку объявления в mpg123.h.
pub const MPG123_NO_BUFFERS: i32 = 11;
pub const MPG123_BAD_DECODER_SETUP: i32 = 37;
/// fmt123.h
pub const MPG123_ENC_16: i32 = 0x040;
pub const MPG123_ENC_SIGNED_16: i32 = MPG123_ENC_16 | 0x080 | 0x10;

/// synth.h: `enum synth_channel`
#[repr(i32)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SynthChannel {
    Plain = 0,
    Stereo = 1,
    M2s = 2,
    Mono = 3,
    Limit = 4,
}

/// synth.h: `enum synth_resample`
#[repr(i32)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SynthResample {
    None = -1,
    R1to1 = 0,
    Limit = 1,
}
pub const R_LIMIT: usize = 1;
pub const R_NONE: i32 = -1;
pub const R_1TO1: i32 = 0;

/// synth.h: `enum synth_format`
#[repr(i32)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SynthFormat {
    None = -1,
    F16 = 0,
    Limit = 1,
}
pub const F_LIMIT: usize = 1;
pub const F_NONE: i32 = -1;
pub const F_16: i32 = 0;

/// synth.h: `typedef int (*func_synth)(float*, int, mpg123_handle_t*, int)`
pub type FuncSynth = fn(&[f32], i32, &mut SynthHandle, i32) -> i32;
/// synth.h: `typedef int (*func_synth_mono)(float*, mpg123_handle_t*)`
pub type FuncSynthMono = fn(&[f32], &mut SynthHandle) -> i32;
/// synth.h: `typedef int (*func_synth_stereo)(float*, float*, mpg123_handle_t*)`
pub type FuncSynthStereo = fn(&[f32], &[f32], &mut SynthHandle) -> i32;

/// synth.h: `struct synth_s` / `synth_t`.
///
/// dedup: локальная копия; слить с центральным типом при интеграции.
#[derive(Clone, Copy)]
pub struct SynthTable {
    pub plain: [[FuncSynth; F_LIMIT]; R_LIMIT],
    pub stereo: [[FuncSynthStereo; F_LIMIT]; R_LIMIT],
    pub mono2stereo: [[FuncSynthMono; F_LIMIT]; R_LIMIT],
    pub mono: [[FuncSynthMono; F_LIMIT]; R_LIMIT],
}

/// dedup: локальный хэндл — только те поля `mpg123_handle_t`, что трогает
/// synth.c (`bo`, `float_buffs`, `decwin`, `buffer`, `synths`, `synth*`,
/// `af.dec_enc/channels`, `down_sample`, `err`, `lastscale`, `p.outscale`,
/// `make_decode_tables`). При интеграции заменить центральным хэндлом.
pub struct SynthHandle {
    /// `fr->bo`
    pub bo: i32,
    /// `fr->float_buffs[ch]`: две корзины по `0x110` float идут подряд в
    /// rawbuffs, поэтому храним плоский массив `[2 * 0x110]` на канал —
    /// чтение b0 за границей первой корзины (в C это чтение второй корзины
    /// подряд идущей памяти) воспроизводится точно.
    pub float_buffs: [[f32; BUF_STRIDE * 2]; 2],
    /// `fr->decwin` (512+32 float).
    pub decwin: [f32; DECWIN_SIZE],
    /// `fr->buffer.data` (байты, i16 в native-endian, как в C).
    pub buffer_data: Vec<u8>,
    /// `fr->buffer.fill` (байтовый сдвиг в buffer.data).
    pub buffer_fill: usize,
    /// `fr->synths`
    pub synths: SynthTable,
    /// `fr->synth`
    pub synth: Option<FuncSynth>,
    /// `fr->synth_stereo`
    pub synth_stereo: Option<FuncSynthStereo>,
    /// `fr->synth_mono`
    pub synth_mono: Option<FuncSynthMono>,
    /// `fr->make_decode_tables`
    pub make_decode_tables: Option<fn(&mut SynthHandle)>,
    /// `fr->af.dec_enc`
    pub dec_enc: i32,
    /// `fr->af.channels`
    pub channels: i32,
    /// `fr->down_sample`
    pub down_sample: i32,
    /// `fr->err`
    pub err: i32,
    /// `fr->lastscale`
    pub lastscale: f64,
    /// `fr->p.outscale`
    pub outscale: f64,
}

impl Default for SynthHandle {
    fn default() -> Self {
        Self::new()
    }
}

impl SynthHandle {
    pub fn new() -> Self {
        SynthHandle {
            bo: 1, // frame.c:99 `fr->bo = 1; // the usual bo`
            float_buffs: [[0.0; BUF_STRIDE * 2]; 2],
            decwin: [0.0; DECWIN_SIZE],
            buffer_data: Vec::new(),
            buffer_fill: 0,
            synths: SYNTH_BASE,
            synth: None,
            synth_stereo: None,
            synth_mono: None,
            make_decode_tables: None,
            dec_enc: MPG123_ENC_SIGNED_16,
            channels: 2,
            down_sample: 0,
            err: MPG123_OK,
            lastscale: -1.0, // frame.c:82 `fr->lastscale = -1;`
            outscale: 1.0,
        }
    }

    /// Корзина `idx` канала `ch` как срез (0x110 float).
    pub fn float_buf(&self, ch: usize, idx: usize) -> &[f32] {
        let base = idx * BUF_STRIDE;
        &self.float_buffs[ch][base..base + BUF_STRIDE]
    }

    pub fn float_buf_mut(&mut self, ch: usize, idx: usize) -> &mut [f32] {
        let base = idx * BUF_STRIDE;
        &mut self.float_buffs[ch][base..base + BUF_STRIDE]
    }

    fn ensure_buffer(&mut self, byte_end: usize) {
        if self.buffer_data.len() < byte_end {
            self.buffer_data.resize(byte_end, 0);
        }
    }

    /// Макрос WRITE_SHORT_SAMPLE из synth.c.
    fn write_sample(&mut self, byte_pos: usize, sum: f32, clip: &mut i32) {
        let val: i16 = if sum > 32767.0 {
            *clip += 1;
            0x7fff
        } else if sum < -32768.0 {
            *clip += 1;
            -0x8000i16
        } else {
            real_to_short(sum)
        };
        self.ensure_buffer(byte_pos + 2);
        self.buffer_data[byte_pos..byte_pos + 2].copy_from_slice(&val.to_ne_bytes());
    }

    /// Содержимое выходного буфера как i16 (native-endian пары байтов).
    pub fn buffer_samples(&self) -> Vec<i16> {
        self.buffer_data
            .chunks_exact(2)
            .map(|c| i16::from_ne_bytes([c[0], c[1]]))
            .collect()
    }
}

/// sample.h: ACCURATE_ROUNDING включён, IEEE_FLOAT выключен:
/// `(short)((x) > 0.0 ? (x) + 0.5 : (x) - 0.5)`.
pub fn real_to_short(x: f32) -> i16 {
    if x > 0.0 {
        (x + 0.5) as i16
    } else {
        (x - 0.5) as i16
    }
}

fn read_i16(buf: &[u8], byte_pos: usize) -> i16 {
    i16::from_ne_bytes([buf[byte_pos], buf[byte_pos + 1]])
}

// ---------------------------------------------------------------------------
// dct64 (dedup: локальная реализация из dct64.c; таблицы cos — prepare_decode_tables из tabinit.c)
// ---------------------------------------------------------------------------

/// prepare_decode_tables (tabinit.c): costab[k] = 1 / (2*cos(pi*(2k+1)/divv)).
fn cos_table(kr: usize, divv: f64) -> Vec<f32> {
    (0..kr)
        .map(|k| {
            let v = 1.0 / (2.0 * (std::f64::consts::PI * (k as f64 * 2.0 + 1.0) / divv).cos());
            v as f32
        })
        .collect()
}

/// Ядро dct64.c: указательная арифметика оригинала переписана индексами,
/// порядок операций и доступов к bufs сохранён 1-в-1.
fn dct64_core(samples: &[f32]) -> [f32; 64] {
    assert!(samples.len() >= 32, "dct64: нужно >=32 субполос");
    // pnts[] плоско: cos64[16] cos32[8] cos16[4] cos8[2] cos4[1]
    let mut pnts = [0.0f32; 31];
    pnts[0..16].copy_from_slice(&cos_table(16, 64.0));
    pnts[16..24].copy_from_slice(&cos_table(8, 32.0));
    pnts[24..28].copy_from_slice(&cos_table(4, 16.0));
    pnts[28..30].copy_from_slice(&cos_table(2, 8.0));
    pnts[30..31].copy_from_slice(&cos_table(1, 4.0));

    let mut bufs = [0.0f32; 64];
    let mut bs: usize = 0; // запись в bufs
    let mut b1: usize = 0; // чтение: сначала samples, затем bufs
    let mut b2: usize = 32; // чтение: сначала samples (b1+32), затем bufs
    let mut costab: usize = 16; // pnts[0]+16

    // for i=15..0: *bs++ = (*b1++ + *--b2)   (b1=samples)
    for _ in 0..16 {
        b2 -= 1;
        let v = samples[b1] + samples[b2];
        b1 += 1;
        bufs[bs] = v;
        bs += 1;
    }
    // for i=15..0: *bs++ = (*--b2 - *b1++) * *--costab
    for _ in 0..16 {
        b2 -= 1;
        costab -= 1;
        let v = (samples[b2] - samples[b1]) * pnts[costab];
        b1 += 1;
        bufs[bs] = v;
        bs += 1;
    }

    // b1=bufs, costab=pnts[1]+8, b2=b1+16
    b1 = 0;
    costab = 16 + 8;
    b2 = 16;
    for _ in 0..8 {
        b2 -= 1;
        let v = bufs[b1] + bufs[b2];
        b1 += 1;
        bufs[bs] = v;
        bs += 1;
    }
    for _ in 0..8 {
        b2 -= 1;
        costab -= 1;
        let v = (bufs[b2] - bufs[b1]) * pnts[costab];
        b1 += 1;
        bufs[bs] = v;
        bs += 1;
    }
    // b2 += 32; costab += 8;
    b2 += 32;
    costab += 8;
    for _ in 0..8 {
        b2 -= 1;
        let v = bufs[b1] + bufs[b2];
        b1 += 1;
        bufs[bs] = v;
        bs += 1;
    }
    for _ in 0..8 {
        b2 -= 1;
        costab -= 1;
        let v = (bufs[b1] - bufs[b2]) * pnts[costab];
        b1 += 1;
        bufs[bs] = v;
        bs += 1;
    }
    // b2 += 32;
    b2 += 32;

    // bs=bufs, costab=pnts[2], b2=b1+8
    bs = 0;
    costab = 24;
    b2 = b1 + 8;
    for _j in 0..2 {
        for _ in 0..4 {
            b2 -= 1;
            let v = bufs[b1] + bufs[b2];
            b1 += 1;
            bufs[bs] = v;
            bs += 1;
        }
        for i in (0..4).rev() {
            b2 -= 1;
            let v = (bufs[b2] - bufs[b1]) * pnts[costab + i];
            b1 += 1;
            bufs[bs] = v;
            bs += 1;
        }
        b2 += 16;
        for _ in 0..4 {
            b2 -= 1;
            let v = bufs[b1] + bufs[b2];
            b1 += 1;
            bufs[bs] = v;
            bs += 1;
        }
        for i in (0..4).rev() {
            b2 -= 1;
            let v = (bufs[b1] - bufs[b2]) * pnts[costab + i];
            b1 += 1;
            bufs[bs] = v;
            bs += 1;
        }
        b2 += 16;
    }

    // b1=bufs, costab=pnts[3], b2=b1+4 (bs продолжается с 32)
    b1 = 0;
    costab = 28;
    b2 = 4;
    for _j in 0..4 {
        for _ in 0..2 {
            b2 -= 1;
            let v = bufs[b1] + bufs[b2];
            b1 += 1;
            bufs[bs] = v;
            bs += 1;
        }
        b2 -= 1;
        let v = (bufs[b2] - bufs[b1]) * pnts[costab + 1];
        b1 += 1;
        bufs[bs] = v;
        bs += 1;
        b2 -= 1;
        let v = (bufs[b2] - bufs[b1]) * pnts[costab];
        b1 += 1;
        bufs[bs] = v;
        bs += 1;
        b2 += 8;
        for _ in 0..2 {
            b2 -= 1;
            let v = bufs[b1] + bufs[b2];
            b1 += 1;
            bufs[bs] = v;
            bs += 1;
        }
        b2 -= 1;
        let v = (bufs[b1] - bufs[b2]) * pnts[costab + 1];
        b1 += 1;
        bufs[bs] = v;
        bs += 1;
        b2 -= 1;
        let v = (bufs[b1] - bufs[b2]) * pnts[costab];
        b1 += 1;
        bufs[bs] = v;
        bs += 1;
        b2 += 8;
    }

    // bs=bufs, costab=pnts[4]; b1 остаётся (=32), *costab каждый раз один и тот же
    bs = 0;
    costab = 30;
    for _j in 0..8 {
        let v0 = bufs[b1];
        let v1 = bufs[b1 + 1];
        let s = v0 + v1;
        let d = (v0 - v1) * pnts[costab];
        b1 += 2;
        bufs[bs] = s;
        bufs[bs + 1] = d;
        bs += 2;
        let v0 = bufs[b1];
        let v1 = bufs[b1 + 1];
        let s = v0 + v1;
        let d = (v1 - v0) * pnts[costab];
        b1 += 2;
        bufs[bs] = s;
        bufs[bs + 1] = d;
        bs += 2;
    }

    // пост-обработка на месте (первых 32 элементах bufs)
    let mut b = 0usize;
    for _ in 0..8 {
        bufs[b + 2] += bufs[b + 3];
        b += 4;
    }
    let mut b = 0usize;
    for _ in 0..4 {
        bufs[b + 4] += bufs[b + 6];
        bufs[b + 6] += bufs[b + 5];
        bufs[b + 5] += bufs[b + 7];
        b += 8;
    }
    let mut b = 0usize;
    for _ in 0..2 {
        bufs[b + 8] += bufs[b + 12];
        bufs[b + 12] += bufs[b + 10];
        bufs[b + 10] += bufs[b + 14];
        bufs[b + 14] += bufs[b + 9];
        bufs[b + 9] += bufs[b + 13];
        bufs[b + 13] += bufs[b + 11];
        bufs[b + 11] += bufs[b + 15];
        b += 16;
    }
    bufs
}

/// Финальная раскладка dct64.c: out0/out1 с шагом 0x10, REAL_SCALE_DCT64(x)=x.
/// Две половины — отдельными функциями: в synth_1to1 out0/out1 лежат в одном
/// плоском буфере канала, и два одновременных `&mut` на него не выразить.
fn write_dct64_out0(out0: &mut [f32], o0: usize, bufs: &[f32; 64]) {
    out0[o0 + 0x10 * 16] = bufs[0];
    out0[o0 + 0x10 * 15] = bufs[16] + bufs[16 + 8];
    out0[o0 + 0x10 * 14] = bufs[8];
    out0[o0 + 0x10 * 13] = bufs[16 + 8] + bufs[16 + 4];
    out0[o0 + 0x10 * 12] = bufs[4];
    out0[o0 + 0x10 * 11] = bufs[16 + 4] + bufs[16 + 12];
    out0[o0 + 0x10 * 10] = bufs[12];
    out0[o0 + 0x10 * 9] = bufs[16 + 12] + bufs[16 + 2];
    out0[o0 + 0x10 * 8] = bufs[2];
    out0[o0 + 0x10 * 7] = bufs[16 + 2] + bufs[16 + 10];
    out0[o0 + 0x10 * 6] = bufs[10];
    out0[o0 + 0x10 * 5] = bufs[16 + 10] + bufs[16 + 6];
    out0[o0 + 0x10 * 4] = bufs[6];
    out0[o0 + 0x10 * 3] = bufs[16 + 6] + bufs[16 + 14];
    out0[o0 + 0x10 * 2] = bufs[14];
    out0[o0 + 0x10 * 1] = bufs[16 + 14] + bufs[16 + 1];
    out0[o0 + 0x10 * 0] = bufs[1];
}

fn write_dct64_out1(out1: &mut [f32], o1: usize, bufs: &[f32; 64]) {
    out1[o1 + 0x10 * 0] = bufs[1];
    out1[o1 + 0x10 * 1] = bufs[16 + 1] + bufs[16 + 9];
    out1[o1 + 0x10 * 2] = bufs[9];
    out1[o1 + 0x10 * 3] = bufs[16 + 9] + bufs[16 + 5];
    out1[o1 + 0x10 * 4] = bufs[5];
    out1[o1 + 0x10 * 5] = bufs[16 + 5] + bufs[16 + 13];
    out1[o1 + 0x10 * 6] = bufs[13];
    out1[o1 + 0x10 * 7] = bufs[16 + 13] + bufs[16 + 3];
    out1[o1 + 0x10 * 8] = bufs[3];
    out1[o1 + 0x10 * 9] = bufs[16 + 3] + bufs[16 + 11];
    out1[o1 + 0x10 * 10] = bufs[11];
    out1[o1 + 0x10 * 11] = bufs[16 + 11] + bufs[16 + 7];
    out1[o1 + 0x10 * 12] = bufs[7];
    out1[o1 + 0x10 * 13] = bufs[16 + 7] + bufs[16 + 15];
    out1[o1 + 0x10 * 14] = bufs[15];
    out1[o1 + 0x10 * 15] = bufs[16 + 15];
}

fn write_dct64_outputs(out0: &mut [f32], o0: usize, out1: &mut [f32], o1: usize, bufs: &[f32; 64]) {
    write_dct64_out0(out0, o0, bufs);
    write_dct64_out1(out1, o1, bufs);
}

/// Публичный dct64 (dedup, см. заголовок файла): out0/out1 длиной >= 0x10*16+1.
pub fn dct64(out0: &mut [f32], out1: &mut [f32], samples: &[f32]) {
    assert!(out0.len() > 0x10 * 16 && out1.len() > 0x10 * 16);
    let bufs = dct64_core(samples);
    write_dct64_outputs(out0, 0, out1, 0, &bufs);
}

// ---------------------------------------------------------------------------
// make_decode_tables (dedup: локальная реализация из tabinit.c)
// ---------------------------------------------------------------------------

/// intwinbase из tabinit.c (257 значений, точно).
pub static INTWINBASE: [i32; 257] = [
    0, -1, -1, -1, -1, -1, -1, -2, -2, -2, -2, -3, -3, -4, -4, -5, -5, -6, -7, -7, -8, -9, -10,
    -11, -13, -14, -16, -17, -19, -21, -24, -26, -29, -31, -35, -38, -41, -45, -49, -53, -58, -63,
    -68, -73, -79, -85, -91, -97, -104, -111, -117, -125, -132, -139, -147, -154, -161, -169, -176,
    -183, -190, -196, -202, -208, -213, -218, -222, -225, -227, -228, -228, -227, -224, -221, -215,
    -208, -200, -189, -177, -163, -146, -127, -106, -83, -57, -29, 2, 36, 72, 111, 153, 197, 244,
    294, 347, 401, 459, 519, 581, 645, 711, 779, 848, 919, 991, 1064, 1137, 1210, 1283, 1356,
    1428, 1498, 1567, 1634, 1698, 1759, 1817, 1870, 1919, 1962, 2001, 2032, 2057, 2075, 2085, 2087,
    2080, 2063, 2037, 2000, 1952, 1893, 1822, 1739, 1644, 1535, 1414, 1280, 1131, 970, 794, 605,
    402, 185, -45, -288, -545, -814, -1095, -1388, -1692, -2006, -2330, -2663, -3004, -3351, -3705,
    -4063, -4425, -4788, -5153, -5517, -5879, -6237, -6589, -6935, -7271, -7597, -7910, -8209,
    -8491, -8755, -8998, -9219, -9416, -9585, -9727, -9838, -9916, -9959, -9966, -9935, -9863,
    -9750, -9592, -9389, -9139, -8840, -8492, -8092, -7640, -7134, -6574, -5959, -5288, -4561,
    -3776, -2935, -2037, -1082, -70, 998, 2122, 3300, 4533, 5818, 7154, 8540, 9975, 11455, 12980,
    14548, 16155, 17799, 19478, 21189, 22929, 24694, 26482, 28289, 30112, 31947, 33791, 35640,
    37489, 39336, 41176, 43006, 44821, 46617, 48390, 50137, 51853, 53534, 55178, 56778, 58333,
    59838, 61289, 62684, 64019, 65290, 66494, 67629, 68692, 69679, 70590, 71420, 72169, 72835,
    73415, 73908, 74313, 74630, 74856, 74992, 75038,
];

/// tabinit.c `make_decode_tables`: scaleval = -0.5*(lastscale<0 ? outscale : lastscale).
pub fn make_decode_tables(fr: &mut SynthHandle) {
    let mut scaleval = -0.5 * (if fr.lastscale < 0.0 { fr.outscale } else { fr.lastscale });
    let mut idx: i32 = 0;
    let mut i: i32 = 0;
    let mut j: i32 = 0;

    while i < 256 {
        if idx >= 0 && idx < 512 + 16 {
            let v = (INTWINBASE[j as usize] as f64 * scaleval) as f32;
            fr.decwin[(idx + 16) as usize] = v;
            fr.decwin[idx as usize] = v;
        }
        if i % 32 == 31 {
            idx -= 1023;
        }
        if i % 64 == 63 {
            scaleval = -scaleval;
        }
        i += 1;
        j += 1;
        idx += 32;
    }
    while i < 512 {
        if idx >= 0 && idx < 512 + 16 {
            let v = (INTWINBASE[j as usize] as f64 * scaleval) as f32;
            fr.decwin[(idx + 16) as usize] = v;
            fr.decwin[idx as usize] = v;
        }
        if i % 32 == 31 {
            idx -= 1023;
        }
        if i % 64 == 63 {
            scaleval = -scaleval;
        }
        i += 1;
        j -= 1;
        idx += 32;
    }
}

// ---------------------------------------------------------------------------
// synth.c
// ---------------------------------------------------------------------------

/// Главная синтезирующая функция, plain dct64. Возвращает число клиппингов.
pub fn synth_1to1(band_ptr: &[f32], channel: i32, fr: &mut SynthHandle, final_: i32) -> i32 {
    assert!(band_ptr.len() >= 32, "synth_1to1: нужно >=32 субполос");
    const STEP: usize = 2; // static const int step = 2 (в short)
    let ch: usize = if channel == 0 { 0 } else { 1 };
    let mut clip: i32 = 0;

    if channel == 0 {
        fr.bo -= 1;
        fr.bo &= 0xf;
    }
    // samples = (short*)(buffer.data + buffer.fill); channel!=0 -> samples++
    let mut sample_byte: usize = fr.buffer_fill + if channel == 0 { 0 } else { 2 };

    // (b0 абсолютный индекс в плоских float_buffs[ch], bo1, out0_off, out1_off)
    let (mut b0, bo1, out0_off, out1_off): (isize, i32, usize, usize) = if fr.bo & 0x1 != 0 {
        let b0 = 0isize; // C: b0 = buf[0]
        let bo1 = fr.bo;
        let o0 = BUF_STRIDE + (((fr.bo + 1) & 0xf) as usize);
        let o1 = fr.bo as usize;
        (b0, bo1, o0, o1)
    } else {
        let b0 = BUF_STRIDE as isize; // b0 = buf[1] (без сдвига!)
        let bo1 = fr.bo + 1;
        let o0 = fr.bo as usize;
        let o1 = BUF_STRIDE + (fr.bo + 1) as usize; // C: buf[1] + fr->bo + 1
        (b0, bo1, o0, o1)
    };

    {
        let bufs = dct64_core(band_ptr);
        // out0/out1 в пределах одного плоского буфера канала:
        // write_dct64_outputs пишет в один срез с двумя базами — временно
        // пишем через общий срез float_buffs[ch].
        let flat = &mut fr.float_buffs[ch];
        // out0 и out1 — области одного среза; пишем по очереди (порядок как в
        // write_dct64_outputs: сначала out0, затем out1).
        write_dct64_out0(flat, out0_off, &bufs);
        write_dct64_out1(flat, out1_off, &bufs);
    }

    let mut window: isize = 16 - bo1 as isize;

    // Первая половина: 16 выходов по 16 термов, знаки + - + - ...
    // for(j=BLOCK/4; j; j--, b0 += 0x400/BLOCK-BACKPEDAL (=0),
    //     window += 0x800/BLOCK-BACKPEDAL (=16), samples += step)
    for _j in 0..(BLOCK / 4) {
        let sum: f32 = {
            let mut s = 0.0f32;
            for k in 0..16 {
                let w = fr.decwin[window as usize];
                window += 1;
                let b = fr.float_buffs[ch][b0 as usize];
                b0 += 1;
                let term = w * b; // REAL_MUL_SYNTH
                if k == 0 {
                    s = term;
                } else if k % 2 == 0 {
                    s += term;
                } else {
                    s -= term;
                }
            }
            s
        };
        fr.write_sample(sample_byte, sum, &mut clip);
        b0 += (0x400 / BLOCK - BACKPEDAL) as isize; // = 0
        window += (0x800 / BLOCK - BACKPEDAL) as isize; // = 16
        sample_byte += STEP * 2;
    }

    // Средний выход: только чётные индексы.
    {
        let sum: f32 = {
            let mut s = fr.decwin[window as usize] * fr.float_buffs[ch][b0 as usize];
            let mut k: isize = 2;
            while k <= 0xE {
                s += fr.decwin[(window + k) as usize] * fr.float_buffs[ch][(b0 + k) as usize];
                k += 2;
            }
            s
        };
        fr.write_sample(sample_byte, sum, &mut clip);
        sample_byte += STEP * 2;
        b0 -= (0x400 / BLOCK) as isize;
        window -= (0x800 / BLOCK) as isize;
    }
    window += (bo1 << 1) as isize;

    // Вторая половина: 15 выходов по 16 термов, все с минусом, первый — с унарным минусом.
    // for(j=BLOCK/4-1; j; j--, b0 -= 0x400/BLOCK+BACKPEDAL,
    //     window -= 0x800/BLOCK-BACKPEDAL, samples += step)
    for _j in 0..((BLOCK / 4) - 1) {
        let sum: f32 = {
            window -= 1;
            let t0 = fr.decwin[window as usize] * fr.float_buffs[ch][b0 as usize];
            b0 += 1;
            let mut s = -t0;
            for _k in 0..15 {
                window -= 1;
                let term = fr.decwin[window as usize] * fr.float_buffs[ch][b0 as usize];
                b0 += 1;
                s -= term;
            }
            s
        };
        fr.write_sample(sample_byte, sum, &mut clip);
        b0 -= (0x400 / BLOCK + BACKPEDAL) as isize;
        window -= (0x800 / BLOCK - BACKPEDAL) as isize;
        sample_byte += STEP * 2;
    }

    if final_ != 0 {
        fr.buffer_fill += (BLOCK as usize) * 2;
    }
    clip
}

/// Вызов левого и правого plain synth, обёртка. (В C — static; здесь pub.)
pub fn synth_stereo(band_ptr_l: &[f32], band_ptr_r: &[f32], fr: &mut SynthHandle) -> i32 {
    let synth_fn = fr.synth.unwrap_or(synth_1to1);
    let mut clip = synth_fn(band_ptr_l, 0, fr, 0);
    clip += synth_fn(band_ptr_r, 1, fr, 1);
    clip
}

/// Моно в стерео, обёртка над synth_1to1.
pub fn synth_1to1_m2s(band_ptr: &[f32], fr: &mut SynthHandle) -> i32 {
    let ret = synth_1to1(band_ptr, 0, fr, 1);
    // В C buffer.data предвыделен; здесь Vec выросла только до последнего
    // записанного сэмпла (fill-2), дублирование требует полного fill.
    fr.ensure_buffer(fr.buffer_fill);
    let start = fr.buffer_fill - (BLOCK as usize) * 2;
    for i in 0..(BLOCK / 2) {
        let pos = start + (i as usize) * 2 * 2;
        let v = read_i16(&fr.buffer_data, pos);
        fr.buffer_data[pos + 2..pos + 4].copy_from_slice(&v.to_ne_bytes());
    }
    ret
}

/// Моно-синтез, обёртка над synth_1to1.
pub fn synth_1to1_mono(band_ptr: &[f32], fr: &mut SynthHandle) -> i32 {
    // samples_tmp[BLOCK]
    let mut samples_tmp = vec![0u8; (BLOCK as usize) * 2];
    let saved_data = std::mem::take(&mut fr.buffer_data);
    let pnt = fr.buffer_fill;
    fr.buffer_data = Vec::new();
    fr.buffer_fill = 0;

    let ret = synth_1to1(band_ptr, 0, fr, 0);
    std::mem::swap(&mut samples_tmp, &mut fr.buffer_data);
    fr.buffer_data = saved_data;

    fr.ensure_buffer(pnt + (BLOCK as usize) / 2 * 2);
    for i in 0..(BLOCK / 2) {
        let v = read_i16(&samples_tmp, (i as usize) * 2 * 2);
        let pos = pnt + (i as usize) * 2;
        fr.buffer_data[pos..pos + 2].copy_from_slice(&v.to_ne_bytes());
    }
    fr.buffer_fill = pnt + (BLOCK as usize) / 2 * 2;
    ret
}

/// synth_base из synth.c.
pub const SYNTH_BASE: SynthTable = SynthTable {
    plain: [[synth_1to1]],
    stereo: [[synth_stereo]],
    mono2stereo: [[synth_1to1_m2s]],
    mono: [[synth_1to1_mono]],
};

/// synth.c `init_synth`.
pub fn init_synth(fr: &mut SynthHandle) {
    fr.synths = SYNTH_BASE;
}

fn find_synth(synth: FuncSynth, synths: &[[FuncSynth; F_LIMIT]; R_LIMIT]) -> bool {
    for ri in 0..R_LIMIT {
        for fi in 0..F_LIMIT {
            if synth == synths[ri][fi] {
                return true;
            }
        }
    }
    false
}

/// synth.c `enum optdec`.
#[repr(i32)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OptDec {
    Autodec = 0,
    Generic = 1,
    Nodec = 2,
}

/// Определить, какой декодер фактически активен.
pub fn find_dectype(fr: &mut SynthHandle) -> i32 {
    let mut ty = OptDec::Nodec;
    if let Some(basic) = fr.synth {
        if find_synth(basic, &fr.synths.plain) {
            ty = OptDec::Generic;
        }
    }
    if ty != OptDec::Nodec {
        MPG123_OK
    } else {
        fr.err = MPG123_BAD_DECODER_SETUP;
        MPG123_ERR
    }
}

/// dedup/stub: реальное выделение буферов — frame.c (`frame_buffers`);
/// здесь буферы инлайн в хэндле, поэтому всегда 0.
pub fn frame_buffers(_fr: &mut SynthHandle) -> i32 {
    0
}

/// dedup/stub: `init_layer3_stuff` из layer3.c; для synth.c — только вызов,
/// состояние layer3 здесь не нужно.
pub fn init_layer3_stuff(_fr: &mut SynthHandle) {}

/// Установить синтезирующие функции для текущего кадра.
pub fn set_synth_functions(fr: &mut SynthHandle) -> i32 {
    let mut resample = R_NONE;
    let mut basic_format = F_NONE;

    if fr.dec_enc & MPG123_ENC_16 != 0 {
        basic_format = F_16;
    }
    if basic_format == F_NONE {
        return -1;
    }

    match fr.down_sample {
        0 => resample = R_1TO1,
        _ => {}
    }
    if resample == R_NONE {
        return -1;
    }

    let ri = resample as usize; // 0
    let fi = basic_format as usize; // 0
    fr.synth = Some(fr.synths.plain[ri][fi]);
    fr.synth_stereo = Some(fr.synths.stereo[ri][fi]);
    fr.synth_mono = Some(if fr.channels == 2 {
        fr.synths.mono2stereo[ri][fi]
    } else {
        fr.synths.mono[ri][fi]
    });

    if find_dectype(fr) != MPG123_OK {
        fr.err = MPG123_BAD_DECODER_SETUP;
        return MPG123_ERR;
    }
    if frame_buffers(fr) != 0 {
        fr.err = MPG123_NO_BUFFERS;
        return MPG123_ERR;
    }
    init_layer3_stuff(fr);
    fr.make_decode_tables = Some(make_decode_tables);
    if let Some(f) = fr.make_decode_tables {
        f(fr);
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn band(fill: f32) -> Vec<f32> {
        vec![fill; 32]
    }

    #[test]
    fn real_to_short_rounding() {
        assert_eq!(real_to_short(0.0), 0);
        assert_eq!(real_to_short(0.4), 0);
        assert_eq!(real_to_short(0.5), 1);
        assert_eq!(real_to_short(-0.5), -1);
        assert_eq!(real_to_short(123.6), 124);
        assert_eq!(real_to_short(-123.6), -124);
    }

    #[test]
    fn dct64_zero_and_nonzero() {
        let mut o0 = [1.0f32; 300];
        let mut o1 = [1.0f32; 300];
        dct64(&mut o0, &mut o1, &band(0.0));
        // dct64 пишет только страйдовые позиции (шаг 0x10): out0 — 17 точек
        // 0..=256, out1 — 16 точек 0..=240; остальные остаются 1.0.
        assert!((0..=16).all(|k| o0[0x10 * k] == 0.0));
        assert!((0..16).all(|k| o1[0x10 * k] == 0.0));

        let samples: Vec<f32> = (0..32).map(|i| i as f32 - 16.0).collect();
        dct64(&mut o0, &mut o1, &samples);
        assert!(o0[..257].iter().all(|v| v.is_finite()));
        assert!(o1[..257].iter().all(|v| v.is_finite()));
        assert!(o0[..257].iter().any(|&v| v != 0.0));
        // шаг 0x10: нечётные позиции не трогаются dct64
        assert_eq!(o0[1], 1.0);
        assert_eq!(o1[1], 1.0);
    }

    #[test]
    fn make_decode_tables_spot() {
        let mut fr = SynthHandle::new();
        fr.lastscale = -1.0;
        fr.outscale = 2.0; // scaleval = -0.5*2 = -1
        make_decode_tables(&mut fr);
        // i=0,j=0,intwin=0 -> 0; i=1,idx=32,j=1,intwin=-1 -> 1.0
        assert_eq!(fr.decwin[0], 0.0);
        assert_eq!(fr.decwin[16], 0.0);
        assert_eq!(fr.decwin[32], 1.0);
        assert_eq!(fr.decwin[48], 1.0);
    }

    #[test]
    fn stereo_zero_silence_and_bo_cycle() {
        let mut fr = SynthHandle::new();
        init_synth(&mut fr);
        assert_eq!(set_synth_functions(&mut fr), 0);
        let silence = band(0.0);
        for _ in 0..16 {
            let clip = synth_stereo(&silence, &silence, &mut fr);
            assert_eq!(clip, 0);
        }
        // 16 кадров * 64 сэмпла * 2 канала * 2 байта; bo стартовал с 1
        // (frame.c:99) и после 16 декрементов вернулся к 1.
        assert_eq!(fr.buffer_fill, 16 * 128);
        assert_eq!(fr.bo & 0xf, 1);
        assert!(fr.buffer_samples().iter().all(|&s| s == 0));
    }

    #[test]
    fn stereo_impulse_nonzero() {
        let mut fr = SynthHandle::new();
        init_synth(&mut fr);
        assert_eq!(set_synth_functions(&mut fr), 0);
        let mut b = band(0.0);
        b[0] = 1000.0;
        b[5] = -500.0;
        let _ = synth_stereo(&b, &b, &mut fr);
        let s = fr.buffer_samples();
        assert_eq!(s.len(), 64);
        assert!(s.iter().any(|&v| v != 0));
    }

    #[test]
    fn clipping_counts_and_saturates() {
        let mut fr = SynthHandle::new();
        init_synth(&mut fr);
        assert_eq!(set_synth_functions(&mut fr), 0);
        fr.decwin.iter_mut().for_each(|v| *v = 1.0);
        // Константная полоса не годится: её DCT целиком в одном коэффициенте
        // out0[256], который первый кадр не читает (clip=0 и в C). Рамп даёт
        // ненулевые значения по всем страйдовым позициям.
        let huge: Vec<f32> = (0..32).map(|i| (i as f32 - 16.0) * 1_000_000.0).collect();
        let clip = synth_stereo(&huge, &huge, &mut fr);
        assert!(clip > 0);
        let s = fr.buffer_samples();
        assert!(s.iter().any(|&v| v == 32767 || v == -32768));
    }

    #[test]
    fn mono_compacts_samples() {
        let mut fr = SynthHandle::new();
        init_synth(&mut fr);
        assert_eq!(set_synth_functions(&mut fr), 0);
        let mut b = band(0.0);
        b[3] = 2000.0;
        let ret = synth_1to1_mono(&b, &mut fr);
        assert_eq!(ret, 0);
        assert_eq!(fr.buffer_fill, 64);
        let s = fr.buffer_samples();
        assert_eq!(s.len(), 32);
        assert!(s.iter().any(|&v| v != 0));
    }

    #[test]
    fn m2s_duplicates_left_to_right() {
        let mut fr = SynthHandle::new();
        init_synth(&mut fr);
        assert_eq!(set_synth_functions(&mut fr), 0);
        let mut b = band(0.0);
        b[3] = 2000.0;
        let _ = synth_1to1_m2s(&b, &mut fr);
        assert_eq!(fr.buffer_fill, 128);
        let s = fr.buffer_samples();
        assert_eq!(s.len(), 64);
        for i in 0..32 {
            assert_eq!(s[2 * i], s[2 * i + 1]);
        }
        assert!(s.iter().any(|&v| v != 0));
    }

    #[test]
    fn set_synth_rejects_bad_format_and_downsample() {
        let mut fr = SynthHandle::new();
        init_synth(&mut fr);
        fr.dec_enc = 0;
        assert_eq!(set_synth_functions(&mut fr), -1);
        fr.dec_enc = MPG123_ENC_16;
        fr.down_sample = 1;
        assert_eq!(set_synth_functions(&mut fr), -1);
        fr.down_sample = 0;
        assert_eq!(set_synth_functions(&mut fr), 0);
        assert!(fr.synth.is_some());
        assert!(fr.synth_mono.is_some());
    }
}
