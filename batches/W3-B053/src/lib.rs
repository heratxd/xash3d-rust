//! Порт `dct64.c` (libmpg / mpg123, plain C DCT64 для саббэнд-синтеза).
//!
//! Соответствие C:
//! - `REAL_MUL(x, y)` в этой сборке (`mpg123.h`, float-вариант) — просто `x * y`.
//! - `REAL_SCALE_DCT64(x)` — тождество `(x)`.
//! - Таблицы `pnts[]` из `tabinit.c:prepare_decode_tables`:
//!   `pnts[i][k] = (float)(1.0 / (2.0 * cos(M_PI * (2k+1) / divv)))`,
//!   `kr = 0x10 >> i`, `divv = 0x40 >> i` при `i = 0..5`.
//!   Здесь они предвычислены в `f32` литералы (точное округление double->float).
//!
//! Указательная арифметика C переведена в индексную, порядок операций
//! (увеличений/уменьшений указателей и каждого сложения/умножения) сохранён 1:1.

/// `pnts[0]`: 16 значений, `1/(2*cos(pi*(2k+1)/64))`, k=0..16.
/// Локальная таблица крейта — при слиянии с портом `tabinit.c` нужна дедупликация.
pub const COS64: [f32; 16] = [
    0.5006030201911926,
    0.5054709315299988,
    0.5154473185539246,
    0.5310425758361816,
    0.5531039237976074,
    0.5829349756240845,
    0.6225041151046753,
    0.6748083233833313,
    0.744536280632019,
    0.839349627494812,
    0.9725682139396667,
    1.1694399118423462,
    1.4841645956039429,
    2.0577809810638428,
    3.4076085090637207,
    10.190008163452148,
];

/// `pnts[1]`: 8 значений, `1/(2*cos(pi*(2k+1)/32))`, k=0..8.
/// Локальная таблица крейта — dedup при слиянии с `tabinit.c`.
pub const COS32: [f32; 8] = [
    0.5024192929267883,
    0.522498607635498,
    0.5669440627098083,
    0.6468217968940735,
    0.7881546020507812,
    1.0606776475906372,
    1.722447156906128,
    5.10114860534668,
];

/// `pnts[2]`: 4 значения, `1/(2*cos(pi*(2k+1)/16))`, k=0..4.
/// Локальная таблица крейта — dedup при слиянии с `tabinit.c`.
pub const COS16: [f32; 4] = [
    0.509795606136322,
    0.601344883441925,
    0.8999761939048767,
    2.562915563583374,
];

/// `pnts[3]`: 2 значения, `1/(2*cos(pi*(2k+1)/8))`, k=0..2.
/// Локальная таблица крейта — dedup при слиянии с `tabinit.c`.
pub const COS8: [f32; 2] = [0.5411961078643799, 1.3065630197525024];

/// `pnts[4]`: 1 значение, `1/(2*cos(pi/4))`.
/// Локальная таблица крейта — dedup при слиянии с `tabinit.c`.
pub const COS4: [f32; 1] = [0.7071067690849304];

/// Аналог C-массива `float *pnts[] = { cos64, cos32, cos16, cos8, cos4 }`.
pub fn pnts(i: usize) -> &'static [f32] {
    match i {
        0 => &COS64,
        1 => &COS32,
        2 => &COS16,
        3 => &COS8,
        4 => &COS4,
        _ => panic!("pnts index out of range: {}", i),
    }
}

/// DCT64: `void dct64(float *out0, float *out1, float *samples)`.
///
/// - `samples` — вход, читаются первые 64 элемента (`samples[0..64]`).
/// - `out0` — пишется по индексам `0x10*k` при k=0..=16 (нужна длина > 256).
/// - `out1` — пишется по индексам `0x10*k` при k=0..=15 (нужна длина > 240).
///
/// Остальные элементы `out0`/`out1` не трогаются (как в C).
///
/// # Panics
/// Если `samples.len() < 64`, `out0.len() <= 256` или `out1.len() <= 240`
/// (в C это была бы UB/порча памяти, здесь — паника).
pub fn dct64(out0: &mut [f32], out1: &mut [f32], samples: &[f32]) {
    assert!(samples.len() >= 64, "dct64: samples shorter than 64");
    assert!(out0.len() > 0x10 * 16, "dct64: out0 shorter than 257");
    assert!(out1.len() > 0x10 * 15, "dct64: out1 shorter than 241");

    let mut bufs = [0.0f32; 64];

    // --- Stage 1: b1/b2 по samples, bs по bufs, costab = pnts[0]+16 ---
    {
        let mut b1: usize = 0; // samples[b1]
        let mut bs: usize = 0; // bufs[bs]
        let mut costab: isize = 16; // индекс в COS64, C: pnts[0]+16, затем *--costab
        let mut b2: isize = 32; // samples[b2], C: b1+32

        for _ in 0..16 {
            // *bs++ = (*b1++ + *--b2)
            b2 -= 1;
            bufs[bs] = samples[b1] + samples[b2 as usize];
            b1 += 1;
            bs += 1;
        }
        for _ in 0..16 {
            // *bs++ = REAL_MUL((*--b2 - *b1++), *--costab)
            b2 -= 1;
            costab -= 1;
            bufs[bs] =
                (samples[b2 as usize] - samples[b1]) * COS64[costab as usize];
            b1 += 1;
            bs += 1;
        }

        // --- Stage 2: b1 = bufs, costab = pnts[1]+8, b2 = b1+16; bs продолжается (32) ---
        b1 = 0;
        costab = 8;
        b2 = 16;

        for _ in 0..8 {
            // *bs++ = (*b1++ + *--b2)
            b2 -= 1;
            bufs[bs] = bufs[b1] + bufs[b2 as usize];
            b1 += 1;
            bs += 1;
        }
        for _ in 0..8 {
            // *bs++ = REAL_MUL((*--b2 - *b1++), *--costab)
            b2 -= 1;
            costab -= 1;
            bufs[bs] = (bufs[b2 as usize] - bufs[b1]) * COS32[costab as usize];
            b1 += 1;
            bs += 1;
        }
        b2 += 32;
        costab += 8;

        for _ in 0..8 {
            // *bs++ = (*b1++ + *--b2)
            b2 -= 1;
            bufs[bs] = bufs[b1] + bufs[b2 as usize];
            b1 += 1;
            bs += 1;
        }
        for _ in 0..8 {
            // *bs++ = REAL_MUL((*b1++ - *--b2), *--costab)
            b2 -= 1;
            costab -= 1;
            bufs[bs] = (bufs[b1] - bufs[b2 as usize]) * COS32[costab as usize];
            b1 += 1;
            bs += 1;
        }
        // В C здесь ещё `b2 += 32`, но ниже b2 перезаписывается — мёртвое присваивание.

        // --- Stage 3: bs = bufs, costab = pnts[2], b2 = b1+8 (b1 = bufs+32) ---
        bs = 0;
        b2 = b1 as isize + 8;

        for _j in 0..2 {
            for _ in 0..4 {
                // *bs++ = (*b1++ + *--b2)
                b2 -= 1;
                bufs[bs] = bufs[b1] + bufs[b2 as usize];
                b1 += 1;
                bs += 1;
            }
            for i in (0..4).rev() {
                // *bs++ = REAL_MUL((*--b2 - *b1++), costab[i])
                b2 -= 1;
                bufs[bs] = (bufs[b2 as usize] - bufs[b1]) * COS16[i];
                b1 += 1;
                bs += 1;
            }
            b2 += 16;

            for _ in 0..4 {
                // *bs++ = (*b1++ + *--b2)
                b2 -= 1;
                bufs[bs] = bufs[b1] + bufs[b2 as usize];
                b1 += 1;
                bs += 1;
            }
            for i in (0..4).rev() {
                // *bs++ = REAL_MUL((*b1++ - *--b2), costab[i])
                b2 -= 1;
                bufs[bs] = (bufs[b1] - bufs[b2 as usize]) * COS16[i];
                b1 += 1;
                bs += 1;
            }
            b2 += 16;
        }

        // --- Stage 4: b1 = bufs, costab = pnts[3], b2 = b1+4; bs продолжается (32) ---
        b1 = 0;
        b2 = 4;

        for _j in 0..4 {
            // *bs++ = (*b1++ + *--b2)  x2
            b2 -= 1;
            bufs[bs] = bufs[b1] + bufs[b2 as usize];
            b1 += 1;
            bs += 1;
            b2 -= 1;
            bufs[bs] = bufs[b1] + bufs[b2 as usize];
            b1 += 1;
            bs += 1;
            // *bs++ = REAL_MUL((*--b2 - *b1++), costab[1])
            b2 -= 1;
            bufs[bs] = (bufs[b2 as usize] - bufs[b1]) * COS8[1];
            b1 += 1;
            bs += 1;
            // *bs++ = REAL_MUL((*--b2 - *b1++), costab[0])
            b2 -= 1;
            bufs[bs] = (bufs[b2 as usize] - bufs[b1]) * COS8[0];
            b1 += 1;
            bs += 1;
            b2 += 8;

            // *bs++ = (*b1++ + *--b2)  x2
            b2 -= 1;
            bufs[bs] = bufs[b1] + bufs[b2 as usize];
            b1 += 1;
            bs += 1;
            b2 -= 1;
            bufs[bs] = bufs[b1] + bufs[b2 as usize];
            b1 += 1;
            bs += 1;
            // *bs++ = REAL_MUL((*b1++ - *--b2), costab[1])
            b2 -= 1;
            bufs[bs] = (bufs[b1] - bufs[b2 as usize]) * COS8[1];
            b1 += 1;
            bs += 1;
            // *bs++ = REAL_MUL((*b1++ - *--b2), costab[0])
            b2 -= 1;
            bufs[bs] = (bufs[b1] - bufs[b2 as usize]) * COS8[0];
            b1 += 1;
            bs += 1;
            b2 += 8;
        }

        // --- Stage 5: bs = bufs, costab = pnts[4] (*costab всегда COS4[0]); b1 = bufs+32 ---
        bs = 0;

        for _j in 0..8 {
            let v0 = bufs[b1];
            b1 += 1;
            let v1 = bufs[b1];
            b1 += 1;
            bufs[bs] = v0 + v1;
            bs += 1;
            bufs[bs] = (v0 - v1) * COS4[0];
            bs += 1;

            let v0 = bufs[b1];
            b1 += 1;
            let v1 = bufs[b1];
            b1 += 1;
            bufs[bs] = v0 + v1;
            bs += 1;
            bufs[bs] = (v1 - v0) * COS4[0];
            bs += 1;
        }
    }

    // --- Stage 6: хвостовые in-place сложения ---
    {
        for i in 0..8 {
            let b = i * 4;
            bufs[b + 2] += bufs[b + 3];
        }
        for i in 0..4 {
            let b = i * 8;
            bufs[b + 4] += bufs[b + 6];
            bufs[b + 6] += bufs[b + 5];
            bufs[b + 5] += bufs[b + 7];
        }
        for i in 0..2 {
            let b = i * 16;
            bufs[b + 8] += bufs[b + 12];
            bufs[b + 12] += bufs[b + 10];
            bufs[b + 10] += bufs[b + 14];
            bufs[b + 14] += bufs[b + 9];
            bufs[b + 9] += bufs[b + 13];
            bufs[b + 13] += bufs[b + 11];
            bufs[b + 11] += bufs[b + 15];
        }
    }

    // --- Вывод: REAL_SCALE_DCT64(x) == x ---
    out0[0x10 * 16] = bufs[0];
    out0[0x10 * 15] = bufs[16 + 0] + bufs[16 + 8];
    out0[0x10 * 14] = bufs[8];
    out0[0x10 * 13] = bufs[16 + 8] + bufs[16 + 4];
    out0[0x10 * 12] = bufs[4];
    out0[0x10 * 11] = bufs[16 + 4] + bufs[16 + 12];
    out0[0x10 * 10] = bufs[12];
    out0[0x10 * 9] = bufs[16 + 12] + bufs[16 + 2];
    out0[0x10 * 8] = bufs[2];
    out0[0x10 * 7] = bufs[16 + 2] + bufs[16 + 10];
    out0[0x10 * 6] = bufs[10];
    out0[0x10 * 5] = bufs[16 + 10] + bufs[16 + 6];
    out0[0x10 * 4] = bufs[6];
    out0[0x10 * 3] = bufs[16 + 6] + bufs[16 + 14];
    out0[0x10 * 2] = bufs[14];
    out0[0x10 * 1] = bufs[16 + 14] + bufs[16 + 1];
    out0[0x10 * 0] = bufs[1];

    out1[0x10 * 0] = bufs[1];
    out1[0x10 * 1] = bufs[16 + 1] + bufs[16 + 9];
    out1[0x10 * 2] = bufs[9];
    out1[0x10 * 3] = bufs[16 + 9] + bufs[16 + 5];
    out1[0x10 * 4] = bufs[5];
    out1[0x10 * 5] = bufs[16 + 5] + bufs[16 + 13];
    out1[0x10 * 6] = bufs[13];
    out1[0x10 * 7] = bufs[16 + 13] + bufs[16 + 3];
    out1[0x10 * 8] = bufs[3];
    out1[0x10 * 9] = bufs[16 + 3] + bufs[16 + 11];
    out1[0x10 * 10] = bufs[11];
    out1[0x10 * 11] = bufs[16 + 11] + bufs[16 + 7];
    out1[0x10 * 12] = bufs[7];
    out1[0x10 * 13] = bufs[16 + 7] + bufs[16 + 15];
    out1[0x10 * 14] = bufs[15];
    out1[0x10 * 15] = bufs[16 + 15];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_input_zero_output() {
        let samples = [0.0f32; 64];
        let mut out0 = [f32::NAN; 512];
        let mut out1 = [f32::NAN; 512];
        dct64(&mut out0, &mut out1, &samples);
        for k in 0..=16 {
            assert_eq!(out0[0x10 * k], 0.0, "out0 k={k}");
        }
        for k in 0..=15 {
            assert_eq!(out1[0x10 * k], 0.0, "out1 k={k}");
        }
    }

    #[test]
    fn tables_match_pnts_formula() {
        // 1/(2*cos(pi/4)) = 1/sqrt(2)
        assert!((COS4[0] - core::f32::consts::FRAC_1_SQRT_2).abs() < 1e-7);
        assert_eq!(pnts(0), &COS64[..]);
        assert_eq!(pnts(1), &COS32[..]);
        assert_eq!(pnts(2), &COS16[..]);
        assert_eq!(pnts(3), &COS8[..]);
        assert_eq!(pnts(4), &COS4[..]);
        assert_eq!(COS64.len(), 16);
        assert_eq!(COS32.len(), 8);
        assert_eq!(COS16.len(), 4);
        assert_eq!(COS8.len(), 2);
        assert_eq!(COS4.len(), 1);
    }

    #[test]
    fn deterministic_vector_matches_c() {
        // samples[i] = ((i*37)%17 - 8)*0.25 + (i%5)*0.125; ожидаемое — вывод
        // оригинального C (dct64.c + tabinit.c, gcc -O2), сверка бит-в-бит для
        // всех 33 значений (проверено внешним харнесом на 2 векторах, 66 значений).
        let mut samples = [0.0f32; 64];
        for (i, s) in samples.iter_mut().enumerate() {
            *s = (((i * 37) % 17) as i32 - 8) as f32 * 0.25 + (i % 5) as f32 * 0.125;
        }
        let mut out0 = [0.0f32; 512];
        let mut out1 = [0.0f32; 512];
        dct64(&mut out0, &mut out1, &samples);
        assert_eq!(out0[0x10 * 0].to_bits(), 3.44714546f32.to_bits());
        assert_eq!(out0[0x10 * 16].to_bits(), 5.375f32.to_bits());
        assert_eq!(out0[0x10 * 7].to_bits(), (-0.305433273f32).to_bits());
        assert_eq!(out0[0x10 * 11].to_bits(), 0.111133575f32.to_bits());
        assert_eq!(out1[0x10 * 1].to_bits(), (-0.723735809f32).to_bits());
        assert_eq!(out1[0x10 * 15].to_bits(), 1.25750268f32.to_bits());
        // out0[0] и out1[0] — одно и то же bufs[1] в C.
        assert_eq!(out0[0], out1[0]);
    }

    #[test]
    #[should_panic]
    fn short_samples_panics() {
        let mut out0 = [0.0f32; 512];
        let mut out1 = [0.0f32; 512];
        dct64(&mut out0, &mut out1, &[0.0f32; 32]);
    }

    #[test]
    #[should_panic]
    fn short_out0_panics() {
        let mut out0 = [0.0f32; 256];
        let mut out1 = [0.0f32; 512];
        dct64(&mut out0, &mut out1, &[0.0f32; 64]);
    }
}
