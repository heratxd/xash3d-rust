//! Port of `libmpg/dct36.c` (321 lines): the MP3 Layer III inverse MDCT
//! helpers `dct36` (long blocks) and `dct12` (short blocks), from Jeff
//! Tsay's/maplay-style optimized code as vendored in mpg123 (GPL, see C file).
//!
//! Faithfulness notes:
//! * All arithmetic is `f32`, in the same order as the C source. `REAL_MUL`
//!   in this build is plain `((x) * (y))` (`mpg123.h`), i.e. a single `f32`
//!   rounding per multiplication; there is no `DOUBLE_TO_REAL` scaling here.
//! * The DCT tables (`COS6_1`, `COS6_2`, `cos9`, `cos18`, `tfcos12`,
//!   `tfcos36`) are *not* defined in `dct36.c`; they are computed in
//!   `init_layer3()` in `layer3.c` as `(float)(double expression)`.
//!   They are reproduced below as local minimal copies marked `DEDUP`:
//!   values are the exact `f64 -> f32` results of those expressions.
//!   When the Layer III batch lands, these constants should be deduplicated
//!   against its table owner.
//! * `SBLIMIT` (= 32) is the `tsbuf` stride from `mpg123.h`.
//!
//! Minimum slice lengths (C would be UB below these; Rust indexes panic):
//! * `dct36`: `inbuf >= 18`, `o1 >= 18`, `o2 >= 18`, `wintab >= 36`,
//!   `tsbuf >= 18 * SBLIMIT` (last touched index is `17 * SBLIMIT`).
//! * `dct12`: `inp >= 18`, `rawout1 >= 18`, `rawout2 >= 18`, `wi >= 12`,
//!   `ts >= 18 * SBLIMIT`.
//!
//! Unlike the C pointers, the Rust slices must not alias each other.

/// `SBLIMIT` from `mpg123.h` — stride of the `tsbuf` (hybrid) buffer.
pub const SBLIMIT: usize = 32;
/// `SSLIMIT` from `mpg123.h` — number of subbands-positions per granule;
/// the usual `tsbuf` allocation is `SBLIMIT * SSLIMIT`.
pub const SSLIMIT: usize = 18;

/// `COS6_1 = (float)cos(M_PI / 6.0)` — DEDUP: owned by `init_layer3` in C.
pub const COS6_1: f32 = 0.8660253882408142;
/// `COS6_2 = (float)cos(M_PI / 6.0 * 2)` (= 0.5) — DEDUP: `init_layer3`.
pub const COS6_2: f32 = 0.5;
/// `cos9[i] = (float)cos({1,5,7} * M_PI / 9.0)` — DEDUP: `init_layer3`.
pub const COS9: [f32; 3] = [
    0.9396926164627075,
    -0.1736481785774231,
    -0.7660444378852844,
];
/// `cos18[i] = (float)cos({1,11,13} * M_PI / 18.0)` — DEDUP: `init_layer3`.
pub const COS18: [f32; 3] = [
    0.9848077297210693,
    -0.3420201539993286,
    -0.6427876353263855,
];
/// `tfcos12[i] = (float)(0.5 / cos(M_PI * (2*i + 1) / 12.0))`, i = 0..3
/// — DEDUP: `init_layer3`.
pub const TFCOS12: [f32; 3] = [
    0.517638087272644,
    0.7071067690849304,
    1.9318516254425049,
];
/// `tfcos36[i] = (float)(0.5 / cos(M_PI * (2*i + 1) / 36.0))`, i = 0..9
/// — DEDUP: `init_layer3`.
pub const TFCOS36: [f32; 9] = [
    0.5019099116325378,
    0.517638087272644,
    0.5516889691352844,
    0.6103872656822205,
    0.7071067690849304,
    0.8717234134674072,
    1.1831008195877075,
    1.9318516254425049,
    5.736856460571289,
];

/// `dct36` from `dct36.c`: inverse MDCT for long blocks.
///
/// `inbuf` (18 samples) is transformed **in place**, exactly as in C.
/// Results are accumulated into `tsbuf` at stride `SBLIMIT` and written
/// (windowed, no accumulation) into `o2`.
pub fn dct36(
    inbuf: &mut [f32],
    o1: &mut [f32],
    o2: &mut [f32],
    wintab: &[f32],
    tsbuf: &mut [f32],
) {
    let inp = inbuf;
    let mut tmp = [0.0f32; 18];

    // In-place cumulative sums over the input (C lines 87-95).
    inp[17] += inp[16];
    inp[16] += inp[15];
    inp[15] += inp[14];
    inp[14] += inp[13];
    inp[13] += inp[12];
    inp[12] += inp[11];
    inp[11] += inp[10];
    inp[10] += inp[9];
    inp[9] += inp[8];
    inp[8] += inp[7];
    inp[7] += inp[6];
    inp[6] += inp[5];
    inp[5] += inp[4];
    inp[4] += inp[3];
    inp[3] += inp[2];
    inp[2] += inp[1];
    inp[1] += inp[0];

    inp[17] += inp[15];
    inp[15] += inp[13];
    inp[13] += inp[11];
    inp[11] += inp[9];
    inp[9] += inp[7];
    inp[7] += inp[5];
    inp[5] += inp[3];
    inp[3] += inp[1];

    // Even part: 9-point IDCT (C lines 97-126).
    let mut t3;
    {
        let t0 = COS6_2 * (inp[8] + inp[16] - inp[4]);
        let t1 = COS6_2 * inp[12];

        t3 = inp[0];
        let t2 = t3 - t1 - t1;
        tmp[1] = t2 - t0;
        tmp[7] = t2 - t0;
        tmp[4] = t2 + t0 + t0;
        t3 += t1;

        let t2 = COS6_1 * (inp[10] + inp[14] - inp[2]);
        tmp[1] -= t2;
        tmp[7] += t2;
    }
    {
        let t0 = COS9[0] * (inp[4] + inp[8]);
        let t1 = COS9[1] * (inp[8] - inp[16]);
        let t2 = COS9[2] * (inp[4] + inp[16]);

        tmp[2] = t3 - t0 - t2;
        tmp[6] = t3 - t0 - t2;
        tmp[0] = t3 + t0 + t1;
        tmp[8] = t3 + t0 + t1;
        tmp[3] = t3 - t1 + t2;
        tmp[5] = t3 - t1 + t2;
    }

    // Even part, cos18 refinement (C lines 127-152).
    {
        let mut t1 = COS18[0] * (inp[2] + inp[10]);
        let mut t2 = COS18[1] * (inp[10] - inp[14]);
        let mut t3 = COS6_1 * inp[6];

        let t0 = t1 + t2 + t3;
        tmp[0] += t0;
        tmp[8] -= t0;

        t2 -= t3;
        t1 -= t3;

        t3 = COS18[2] * (inp[2] + inp[14]);

        t1 += t3;
        tmp[3] += t1;
        tmp[5] -= t1;

        t2 -= t3;
        tmp[2] += t2;
        tmp[6] -= t2;
    }

    // Odd part (C lines 153-193).
    {
        let mut t1 = COS6_2 * inp[13];
        let mut t2 = COS6_2 * (inp[9] + inp[17] - inp[5]);

        let mut t3 = inp[1] + t1;
        let t4 = inp[1] - t1 - t1;
        let t5 = t4 - t2;

        let mut t0 = COS9[0] * (inp[5] + inp[9]);
        t1 = COS9[1] * (inp[9] - inp[17]);

        tmp[13] = (t4 + t2 + t2) * TFCOS36[17 - 13];
        t2 = COS9[2] * (inp[5] + inp[17]);

        let t6 = t3 - t0 - t2;
        t0 += t3 + t1;
        t3 += t2 - t1;

        let mut t2 = COS18[0] * (inp[3] + inp[11]);
        let mut t4 = COS18[1] * (inp[11] - inp[15]);
        let t7 = COS6_1 * inp[7];

        t1 = t2 + t4 + t7;
        tmp[17] = (t0 + t1) * TFCOS36[17 - 17];
        tmp[9] = (t0 - t1) * TFCOS36[17 - 9];
        t1 = COS18[2] * (inp[3] + inp[15]);
        t2 += t1 - t7;

        tmp[14] = (t3 + t2) * TFCOS36[17 - 14];
        t0 = COS6_1 * (inp[11] + inp[15] - inp[3]);
        tmp[12] = (t3 - t2) * TFCOS36[17 - 12];

        t4 -= t1 + t7;

        tmp[16] = (t5 - t0) * TFCOS36[17 - 16];
        tmp[10] = (t5 + t0) * TFCOS36[17 - 10];
        tmp[15] = (t6 + t4) * TFCOS36[17 - 15];
        tmp[11] = (t6 - t4) * TFCOS36[17 - 11];
    }

    // MACRO(v) for v = 0..=8 (C lines 39-46, 203-211).
    for v in 0..9usize {
        let tmpval = tmp[v] + tmp[17 - v];
        o2[9 + v] = tmpval * wintab[27 + v];
        o2[8 - v] = tmpval * wintab[26 - v];
        let tmpval = tmp[v] - tmp[17 - v];
        tsbuf[SBLIMIT * (8 - v)] = o1[8 - v] + tmpval * wintab[8 - v];
        tsbuf[SBLIMIT * (9 + v)] = o1[9 + v] + tmpval * wintab[9 + v];
    }
}

/// Array-sized convenience wrapper for [`dct36`].
pub fn dct36_array(
    inbuf: &mut [f32; 18],
    o1: &mut [f32; 18],
    o2: &mut [f32; 18],
    wintab: &[f32; 36],
    tsbuf: &mut [f32; SBLIMIT * SSLIMIT],
) {
    dct36(inbuf, o1, o2, wintab, tsbuf);
}

/// `DCT12_PART1` from `dct36.c`: gathers every 3rd input sample starting
/// at `off` (0, 1 or 2 — the C code walks `in` with `in++` between blocks)
/// and applies the first half of the 12-point transform.
/// Returns `(in0, in1, in2, in3, in4, in5)`.
fn dct12_part1(inp: &[f32], off: usize) -> (f32, f32, f32, f32, f32, f32) {
    let mut in5 = inp[off + 5 * 3];
    let mut in4 = inp[off + 4 * 3];
    in5 += in4;
    let mut in3 = inp[off + 3 * 3];
    in4 += in3;
    let mut in2 = inp[off + 2 * 3];
    in3 += in2;
    let mut in1 = inp[off + 1 * 3];
    in2 += in1;
    let in0 = inp[off + 0 * 3];
    in1 += in0;

    in5 += in3;
    in3 += in1;

    in2 *= COS6_1;
    in3 *= COS6_1;

    (in0, in1, in2, in3, in4, in5)
}

/// `DCT12_PART2` from `dct36.c` (operates on the values after PART1).
fn dct12_part2(
    in0: &mut f32,
    in1: &mut f32,
    in2: &mut f32,
    in3: &mut f32,
    in4: &mut f32,
    in5: &mut f32,
) {
    *in0 += *in4 * COS6_2;

    *in4 = *in0 + *in2;
    *in0 -= *in2;

    *in1 += *in5 * COS6_2;

    *in5 = (*in1 + *in3) * TFCOS12[0];
    *in1 = (*in1 - *in3) * TFCOS12[2];

    *in3 = *in4 + *in5;
    *in4 -= *in5;

    *in2 = *in0 + *in1;
    *in0 -= *in1;
}

/// The `tmp0/tmp1` shuffle shared by all three `dct12` blocks
/// (uses post-PART1, pre-PART2 values, as in C):
/// `tmp1 = in0 - in4; tmp2 = (in1 - in5) * tfcos12[1];`
/// `tmp0 = tmp1 + tmp2; tmp1 -= tmp2;`
fn dct12_tmp(in0: f32, in1: f32, in4: f32, in5: f32) -> (f32, f32) {
    let mut tmp1 = in0 - in4;
    let tmp2 = (in1 - in5) * TFCOS12[1];
    let tmp0 = tmp1 + tmp2;
    tmp1 -= tmp2;
    (tmp0, tmp1)
}

/// `dct12` from `dct36.c`: inverse MDCT for short blocks.
///
/// `inp` is read at strides/offsets 0, 3, 6, ... then 1, 4, 7, ... then
/// 2, 5, 8, ... (the C `in++` walks). `rawout1` is read-only, `rawout2`
/// is written/accumulated, `ts` is first stored then accumulated into.
pub fn dct12(
    inp: &[f32],
    rawout1: &[f32],
    rawout2: &mut [f32],
    wi: &[f32],
    ts: &mut [f32],
) {
    // Block 1 (C lines 219-251): rawout1 -> ts.
    {
        let out1 = rawout1;
        ts[SBLIMIT * 0] = out1[0];
        ts[SBLIMIT * 1] = out1[1];
        ts[SBLIMIT * 2] = out1[2];
        ts[SBLIMIT * 3] = out1[3];
        ts[SBLIMIT * 4] = out1[4];
        ts[SBLIMIT * 5] = out1[5];

        let (mut in0, mut in1, mut in2, mut in3, mut in4, mut in5) = dct12_part1(inp, 0);

        let (tmp0, tmp1) = dct12_tmp(in0, in1, in4, in5);

        ts[(17 - 1) * SBLIMIT] = out1[17 - 1] + tmp0 * wi[11 - 1];
        ts[(12 + 1) * SBLIMIT] = out1[12 + 1] + tmp0 * wi[6 + 1];
        ts[(6 + 1) * SBLIMIT] = out1[6 + 1] + tmp1 * wi[1];
        ts[(11 - 1) * SBLIMIT] = out1[11 - 1] + tmp1 * wi[5 - 1];

        dct12_part2(&mut in0, &mut in1, &mut in2, &mut in3, &mut in4, &mut in5);

        ts[(17 - 0) * SBLIMIT] = out1[17 - 0] + in2 * wi[11 - 0];
        ts[(12 + 0) * SBLIMIT] = out1[12 + 0] + in2 * wi[6 + 0];
        ts[(12 + 2) * SBLIMIT] = out1[12 + 2] + in3 * wi[6 + 2];
        ts[(17 - 2) * SBLIMIT] = out1[17 - 2] + in3 * wi[11 - 2];

        ts[(6 + 0) * SBLIMIT] = out1[6 + 0] + in0 * wi[0];
        ts[(11 - 0) * SBLIMIT] = out1[11 - 0] + in0 * wi[5 - 0];
        ts[(6 + 2) * SBLIMIT] = out1[6 + 2] + in4 * wi[2];
        ts[(11 - 2) * SBLIMIT] = out1[11 - 2] + in4 * wi[5 - 2];
    }

    // Block 2 (C lines 255-285): in offset +1; rawout2 (store) / ts (accum).
    {
        let out2 = &mut *rawout2;

        let (mut in0, mut in1, mut in2, mut in3, mut in4, mut in5) = dct12_part1(inp, 1);

        let (tmp0, tmp1) = dct12_tmp(in0, in1, in4, in5);

        out2[5 - 1] = tmp0 * wi[11 - 1];
        out2[0 + 1] = tmp0 * wi[6 + 1];
        ts[(12 + 1) * SBLIMIT] += tmp1 * wi[1];
        ts[(17 - 1) * SBLIMIT] += tmp1 * wi[5 - 1];

        dct12_part2(&mut in0, &mut in1, &mut in2, &mut in3, &mut in4, &mut in5);

        out2[5 - 0] = in2 * wi[11 - 0];
        out2[0 + 0] = in2 * wi[6 + 0];
        out2[0 + 2] = in3 * wi[6 + 2];
        out2[5 - 2] = in3 * wi[11 - 2];

        ts[(12 + 0) * SBLIMIT] += in0 * wi[0];
        ts[(17 - 0) * SBLIMIT] += in0 * wi[5 - 0];
        ts[(12 + 2) * SBLIMIT] += in4 * wi[2];
        ts[(17 - 2) * SBLIMIT] += in4 * wi[5 - 2];
    }

    // Block 3 (C lines 289-320): in offset +2; rawout2 only.
    {
        let out2 = &mut *rawout2;
        out2[12] = 0.0;
        out2[13] = 0.0;
        out2[14] = 0.0;
        out2[15] = 0.0;
        out2[16] = 0.0;
        out2[17] = 0.0;

        let (mut in0, mut in1, mut in2, mut in3, mut in4, mut in5) = dct12_part1(inp, 2);

        let (tmp0, tmp1) = dct12_tmp(in0, in1, in4, in5);

        out2[11 - 1] = tmp0 * wi[11 - 1];
        out2[6 + 1] = tmp0 * wi[6 + 1];
        out2[0 + 1] += tmp1 * wi[1];
        out2[5 - 1] += tmp1 * wi[5 - 1];

        dct12_part2(&mut in0, &mut in1, &mut in2, &mut in3, &mut in4, &mut in5);

        out2[11 - 0] = in2 * wi[11 - 0];
        out2[6 + 0] = in2 * wi[6 + 0];
        out2[6 + 2] = in3 * wi[6 + 2];
        out2[11 - 2] = in3 * wi[11 - 2];

        out2[0 + 0] += in0 * wi[0];
        out2[5 - 0] += in0 * wi[5 - 0];
        out2[0 + 2] += in4 * wi[2];
        out2[5 - 2] += in4 * wi[5 - 2];
    }
}

/// Array-sized convenience wrapper for [`dct12`].
pub fn dct12_array(
    inp: &[f32; 18],
    rawout1: &[f32; 18],
    rawout2: &mut [f32; 18],
    wi: &[f32; 12],
    ts: &mut [f32; SBLIMIT * SSLIMIT],
) {
    dct12(inp, rawout1, rawout2, wi, ts);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_match_init_layer3_values() {
        assert_eq!(COS6_1, 0.8660253882408142f32);
        assert_eq!(COS6_2, 0.5f32);
        assert!((COS9[0] - 0.9396926).abs() < 1e-6);
        assert!((COS18[0] - 0.9848077).abs() < 1e-6);
        assert!((TFCOS12[1] - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-7);
        assert!((TFCOS36[8] - 5.7368565).abs() < 1e-6);
        assert_eq!(SBLIMIT, 32);
    }

    #[test]
    fn dct36_zero_is_zero() {
        let mut inp = [0.0f32; 18];
        let o1 = [0.0f32; 18];
        let mut o1m = o1;
        let mut o2 = [0.0f32; 18];
        let w = [1.0f32; 36];
        let mut ts = [0.0f32; SBLIMIT * SSLIMIT];
        dct36(&mut inp, &mut o1m, &mut o2, &w, &mut ts);
        assert!(o2.iter().all(|&x| x == 0.0));
        assert!(ts.iter().all(|&x| x == 0.0));
        assert!(inp.iter().all(|&x| x == 0.0));
    }

    #[test]
    fn dct36_impulse_finite_and_nonzero() {
        let mut inp = [0.0f32; 18];
        inp[0] = 1.0;
        let mut o1 = [0.0f32; 18];
        let mut o2 = [0.0f32; 18];
        let w = [1.0f32; 36];
        let mut ts = [0.0f32; SBLIMIT * SSLIMIT];
        dct36(&mut inp, &mut o1, &mut o2, &w, &mut ts);
        assert!(o2.iter().all(|x| x.is_finite()));
        assert!(ts.iter().all(|x| x.is_finite()));
        assert!(o2.iter().any(|&x| x != 0.0));
        // In-place cumulative transform must have mutated the input.
        assert!(inp.iter().any(|&x| x != 0.0));
    }

    #[test]
    fn dct12_zero_is_zero() {
        let inp = [0.0f32; 18];
        let raw1 = [0.0f32; 18];
        let mut raw2 = [0.0f32; 18];
        let wi = [1.0f32; 12];
        let mut ts = [0.0f32; SBLIMIT * SSLIMIT];
        dct12(&inp, &raw1, &mut raw2, &wi, &mut ts);
        assert!(raw2.iter().all(|&x| x == 0.0));
        assert!(ts.iter().all(|&x| x == 0.0));
    }

    #[test]
    fn dct12_impulse_finite() {
        let mut inp = [0.0f32; 18];
        inp[0] = 1.0;
        inp[5] = 0.5;
        let raw1 = [0.25f32; 18];
        let mut raw2 = [0.0f32; 18];
        let wi = [1.0f32; 12];
        let mut ts = [0.0f32; SBLIMIT * SSLIMIT];
        dct12(&inp, &raw1, &mut raw2, &wi, &mut ts);
        assert!(raw2.iter().all(|x| x.is_finite()));
        assert!(ts.iter().all(|x| x.is_finite()));
        assert!(raw2.iter().any(|&x| x != 0.0));
    }
}
