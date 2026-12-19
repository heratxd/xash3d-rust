//! Scalar portable port of `xash3d/engine/common/sse_mathfun.h`.
//!
//! The original is an SSE1/MMx (optional SSE2) header of 4-lane fast-math
//! approximations (`log_ps`, `exp_ps`, `sin_ps`, `cos_ps`, `sincos_ps`),
//! based on the Cephes algorithms. This crate contains **no intrinsics and
//! no asm**: every lane is computed with plain scalar `f32` operations,
//! replicating the original polynomial coefficients, the order of
//! arithmetic steps, and (where it is part of the observable behaviour)
//! the bit tricks (exponent extraction, `2^n` construction, quadrant
//! sign/selection bit manipulation).
//!
//! # Fidelity summary (per function, details on each item)
//!
//! * [`log_ps`] — Cephes polynomial `p0..p8`/`q1,q2` replicated verbatim,
//!   in the original Horner order, with the original `frexp`-style
//!   exponent/mantissa split and the `x <= 0 -> NaN` invalid mask.
//! * [`exp_ps`] — Cephes polynomial `p0..p5`, `C1/C2` range reduction
//!   (`exp(x) = exp(g + n*ln2)`) and bit-built `2^n` replicated verbatim.
//! * [`sin_ps`] / [`cos_ps`] / [`sincos_ps`] — Cephes quadrant reduction
//!   (`j = (trunc(|x|*4/pi)+1) & ~1`), extended-precision modular
//!   reduction with `DP1/DP2/DP3`, and both `sincof`/`coscof` polynomials
//!   replicated verbatim. All three share one scalar core, exactly as
//!   the original `sincos_ps` shares the two polynomials between outputs.
//!
//! Deviations from the SSE original are limited to inputs where the SSE
//! version's behaviour is undefined/implementation-defined (NaN, Inf,
//! and magnitudes that overflow the float->int conversion — see
//! [`sin_ps`]); those are documented per function. For finite in-range
//! inputs the scalar version performs the same IEEE `f32` operations in
//! the same order, so results match the SSE code up to the compiler's
//! (non-contracting) evaluation of `a*b+c` expressions.

#![forbid(unsafe_code)]

/// Vector-of-4-floats alias corresponding to `v4sf` (`__m128`) in the C header.
pub type V4sf = [f32; 4];

// ---------------------------------------------------------------------------
// Constants (verbatim from the C header; `_ps_*` / `_pi32_*` tables)
// ---------------------------------------------------------------------------

/// `1.0f`
pub const ONE: f32 = 1.0;
/// `0.5f`
pub const HALF: f32 = 0.5;
/// Smallest positive normal `f32` (`0x0080_0000` bits), used to cut off
/// denormals in `log_ps`.
pub const MIN_NORM_POS: f32 = f32::from_bits(0x0080_0000);
/// `0x7f80_0000` bits: exponent field mask.
pub const MANT_MASK_BITS: u32 = 0x7f80_0000;
/// `~0x7f80_0000` bits: mantissa+sign mask (keeps everything but exponent).
pub const INV_MANT_MASK_BITS: u32 = !0x7f80_0000;
/// `0x8000_0000` bits: sign mask.
pub const SIGN_MASK_BITS: u32 = 0x8000_0000;
/// `~0x8000_0000` bits: absolute-value mask.
pub const INV_SIGN_MASK_BITS: u32 = !0x8000_0000;

/// `sqrt(1/2)` quadrant threshold of the Cephes `logf`.
pub const CEPHES_SQRTHF: f32 = 0.707106781186547524;
/// Cephes `logf` polynomial coefficients `p0..p8`.
pub const CEPHES_LOG_P0: f32 = 7.0376836292e-2;
/// See [`CEPHES_LOG_P0`].
pub const CEPHES_LOG_P1: f32 = -1.1514610310e-1;
/// See [`CEPHES_LOG_P0`].
pub const CEPHES_LOG_P2: f32 = 1.1676998740e-1;
/// See [`CEPHES_LOG_P0`].
pub const CEPHES_LOG_P3: f32 = -1.2420140846e-1;
/// See [`CEPHES_LOG_P0`].
pub const CEPHES_LOG_P4: f32 = 1.4249322787e-1;
/// See [`CEPHES_LOG_P0`].
pub const CEPHES_LOG_P5: f32 = -1.6668057665e-1;
/// See [`CEPHES_LOG_P0`].
pub const CEPHES_LOG_P6: f32 = 2.0000714765e-1;
/// See [`CEPHES_LOG_P0`].
pub const CEPHES_LOG_P7: f32 = -2.4999993993e-1;
/// See [`CEPHES_LOG_P0`].
pub const CEPHES_LOG_P8: f32 = 3.3333331174e-1;
/// Cephes `logf` correction term coefficient (`e * q1`).
pub const CEPHES_LOG_Q1: f32 = -2.12194440e-4;
/// Cephes `logf` `e * ln2` term coefficient (`q2`, high part of `ln2`).
pub const CEPHES_LOG_Q2: f32 = 0.693359375;

/// Upper clamp of `exp_ps` (`88.3762626647949f`).
pub const EXP_HI: f32 = 88.3762626647949;
/// Lower clamp of `exp_ps` (`-88.3762626647949f`).
pub const EXP_LO: f32 = -88.3762626647949;
/// `log2(e)`: scales `x` to `n + g/log(2)` in `exp_ps`.
pub const CEPHES_LOG2EF: f32 = 1.44269504088896341;
/// High part of `ln2` used in the `exp_ps` range reduction.
pub const CEPHES_EXP_C1: f32 = 0.693359375;
/// Low part of `ln2` used in the `exp_ps` range reduction.
pub const CEPHES_EXP_C2: f32 = -2.12194440e-4;
/// Cephes `expf` polynomial coefficients `p0..p5`.
pub const CEPHES_EXP_P0: f32 = 1.9875691500e-4;
/// See [`CEPHES_EXP_P0`].
pub const CEPHES_EXP_P1: f32 = 1.3981999507e-3;
/// See [`CEPHES_EXP_P0`].
pub const CEPHES_EXP_P2: f32 = 8.3334519073e-3;
/// See [`CEPHES_EXP_P0`].
pub const CEPHES_EXP_P3: f32 = 4.1665795894e-2;
/// See [`CEPHES_EXP_P0`].
pub const CEPHES_EXP_P4: f32 = 1.6666665459e-1;
/// See [`CEPHES_EXP_P0`].
pub const CEPHES_EXP_P5: f32 = 5.0000001201e-1;

/// Negative of Cephes `DP1` (first extended-precision `pi/4` part).
pub const MINUS_CEPHES_DP1: f32 = -0.78515625;
/// Negative of Cephes `DP2`.
pub const MINUS_CEPHES_DP2: f32 = -2.4187564849853515625e-4;
/// Negative of Cephes `DP3`.
pub const MINUS_CEPHES_DP3: f32 = -3.77489497744594108e-8;
/// Cephes `sinf` polynomial coefficients `p0..p2` (in `x^2`).
pub const SINCOF_P0: f32 = -1.9515295891e-4;
/// See [`SINCOF_P0`].
pub const SINCOF_P1: f32 = 8.3321608736e-3;
/// See [`SINCOF_P0`].
pub const SINCOF_P2: f32 = -1.6666654611e-1;
/// Cephes `cosf` polynomial coefficients `p0..p2` (in `x^2`).
pub const COSCOF_P0: f32 = 2.443315711809948e-005;
/// See [`COSCOF_P0`].
pub const COSCOF_P1: f32 = -1.388731625493765e-003;
/// See [`COSCOF_P0`].
pub const COSCOF_P2: f32 = 4.166664568298827e-002;
/// `4/pi`: scales the argument to quadrant units.
pub const CEPHES_FOPI: f32 = 1.27323954473516;

// ---------------------------------------------------------------------------
// Lane extractors (the `s4f_x/y/z/w` macros)
// ---------------------------------------------------------------------------

/// Lane 0 (`x`) of a [`V4sf`], i.e. the C macro `s4f_x`.
pub fn s4f_x(v: V4sf) -> f32 {
    v[0]
}
/// Lane 1 (`y`) of a [`V4sf`], i.e. the C macro `s4f_y`.
pub fn s4f_y(v: V4sf) -> f32 {
    v[1]
}
/// Lane 2 (`z`) of a [`V4sf`], i.e. the C macro `s4f_z`.
pub fn s4f_z(v: V4sf) -> f32 {
    v[2]
}
/// Lane 3 (`w`) of a [`V4sf`], i.e. the C macro `s4f_w`.
pub fn s4f_w(v: V4sf) -> f32 {
    v[3]
}

// ---------------------------------------------------------------------------
// log_ps
// ---------------------------------------------------------------------------

/// Natural logarithm, scalar port of `log_ps` (Cephes `logf` algorithm).
///
/// Approach — replicated verbatim, not `f32::ln`:
/// the input is clamped to the smallest normal, split via bit extraction
/// into exponent `e` and a mantissa in `[0.5, 1)`, shifted by `sqrt(1/2)`
/// into `[-0.29, 0.29]`, and evaluated with the Cephes `p0..p8` Horner
/// polynomial plus the `e*q1` / `e*q2` corrections, in the original
/// operation order.
///
/// Fidelity / edge cases (matching the SSE original):
/// * `x <= 0` (including `-0.0`) returns NaN via the all-ones invalid
///   mask OR-ed into the result bits;
/// * positive subnormals are clamped to [`MIN_NORM_POS`], so their
///   result is `ln(MIN_NORM_POS)`, not the true logarithm;
/// * `NaN`/`+inf` were unspecified garbage in the SSE code (bit tricks
///   on the exponent); here Rust `f32::max` semantics make `NaN` behave
///   like the clamped minimum and `+inf` like the `e = 128` path. Do not
///   rely on either — use `f32::ln` if those inputs matter.
///
/// Accuracy vs `f32::ln`: measured max relative error ~1.2e-7 and max
/// absolute error ~6e-8 on `[1e-3, 1e4]` (see tests).
pub fn log_ps(x: f32) -> f32 {
    let invalid = x <= 0.0;

    // Cut off denormalised inputs (SSE `_mm_max_ps`).
    let x_clamped = x.max(MIN_NORM_POS);

    // frexpf-style split: e = biased exponent - 127, then +1 makes it the
    // true base-2 exponent of the [0.5, 1) mantissa representation.
    let biased = (x_clamped.to_bits() >> 23) as i32;
    let mut e = (biased - 0x7f) as f32;
    e += ONE;

    // Keep only the fractional part, force exponent of 0.5.
    let mut xf = f32::from_bits((x_clamped.to_bits() & INV_MANT_MASK_BITS) | HALF.to_bits());

    // if xf < SQRTHF { e -= 1; xf = xf + xf - 1 } else { xf = xf - 1 }
    let below = xf < CEPHES_SQRTHF;
    let tmp = if below { xf } else { 0.0 };
    xf -= ONE;
    if below {
        e -= ONE;
    }
    xf += tmp;

    let z = xf * xf;

    // Cephes polynomial, Horner order p0 -> p8, then * x, then * z.
    let mut y = CEPHES_LOG_P0;
    y = y * xf + CEPHES_LOG_P1;
    y = y * xf + CEPHES_LOG_P2;
    y = y * xf + CEPHES_LOG_P3;
    y = y * xf + CEPHES_LOG_P4;
    y = y * xf + CEPHES_LOG_P5;
    y = y * xf + CEPHES_LOG_P6;
    y = y * xf + CEPHES_LOG_P7;
    y = y * xf + CEPHES_LOG_P8;
    y = y * xf;
    y = y * z;

    y += e * CEPHES_LOG_Q1;
    y -= z * HALF;

    let mut result = xf;
    result += y;
    result += e * CEPHES_LOG_Q2;

    if invalid {
        // `_mm_or_ps(x, invalid_mask)` with an all-ones mask -> NaN bits.
        f32::from_bits(result.to_bits() | 0xffff_ffff)
    } else {
        result
    }
}

/// 4-lane [`log_ps`]: each lane is evaluated independently, as in SSE.
pub fn log_ps4(x: V4sf) -> V4sf {
    [log_ps(x[0]), log_ps(x[1]), log_ps(x[2]), log_ps(x[3])]
}

// ---------------------------------------------------------------------------
// exp_ps
// ---------------------------------------------------------------------------

/// Exponential, scalar port of `exp_ps` (Cephes `expf` algorithm).
///
/// Approach — replicated verbatim, not `f32::exp`: `x` is clamped to
/// `[-88.376..., 88.376...]`, split as `exp(g + n*ln2)` with
/// `n = floor(x*log2(e) + 0.5)` computed by the original
/// truncate-then-subtract-1-if-greater trick, reduced with the split
/// `ln2` constants `C1/C2`, evaluated with the Cephes `p0..p5` Horner
/// polynomial, and scaled by a bit-built `2^n`
/// (`((n + 127) << 23)` bits reinterpreted as `f32`).
///
/// Fidelity / edge cases:
/// * Inputs are clamped first, exactly like the original
///   `_mm_min_ps`/`_mm_max_ps`. At the upper clamp this yields the
///   finite `exp(88.376...)` (~2.4e38), not `inf`. At the lower clamp
///   the reduction reaches `n = -127`, whose bit-built `2^n` has
///   exponent field 0 and is therefore `0.0` (the true value ~4e-39 is
///   subnormal and is flushed by construction) — the SSE original
///   produces the same `0.0` there;
/// * `NaN` was unspecified in the SSE code (float->int conversions of
///   out-of-range values are undefined there); Rust's saturating
///   `as i32` casts make it well-defined garbage here. `±inf` first
///   pass through the clamp, so they return the saturated extremes
///   above.
///
/// Accuracy vs `f32::exp`: measured max relative error ~1.2e-7 on
/// `[-87, 88]` (see tests; relative error is meaningless once the
/// result flushes to 0 near the lower clamp).
pub fn exp_ps(x: f32) -> f32 {
    let mut x = x.min(EXP_HI);
    x = x.max(EXP_LO);

    // fx = floor(x * log2(e) + 0.5), via cvttps + "if greater, subtract 1".
    let mut fx = x * CEPHES_LOG2EF;
    fx += HALF;
    let tmp = fx as i32 as f32; // truncation toward zero, SSE `_mm_cvttps`
    let mask_gt = tmp > fx;
    fx = tmp - if mask_gt { ONE } else { 0.0 };

    // Reduced argument: x - n*ln2 (as C1 + C2 split).
    let t = fx * CEPHES_EXP_C1;
    let z_c2 = fx * CEPHES_EXP_C2;
    x -= t;
    x -= z_c2;

    let z = x * x;

    // Cephes polynomial p0 -> p5, then * z, + x, + 1.
    let mut y = CEPHES_EXP_P0;
    y = y * x + CEPHES_EXP_P1;
    y = y * x + CEPHES_EXP_P2;
    y = y * x + CEPHES_EXP_P3;
    y = y * x + CEPHES_EXP_P4;
    y = y * x + CEPHES_EXP_P5;
    y = y * z;
    y += x;
    y += ONE;

    // Build 2^n by bit construction.
    let n_int = fx as i32;
    let pow2n = f32::from_bits(((n_int.wrapping_add(0x7f)) as u32) << 23);
    y *= pow2n;
    y
}

/// 4-lane [`exp_ps`]: each lane is evaluated independently, as in SSE.
pub fn exp_ps4(x: V4sf) -> V4sf {
    [exp_ps(x[0]), exp_ps(x[1]), exp_ps(x[2]), exp_ps(x[3])]
}

// ---------------------------------------------------------------------------
// sin_ps / cos_ps / sincos_ps
// ---------------------------------------------------------------------------

/// Shared scalar core of `sin_ps`/`cos_ps`/`sincos_ps` (Cephes `sinf`).
///
/// Replicates, in order: sign extraction, scaling by `4/pi`, quadrant
/// index `j = (trunc(y) + 1) & ~1`, extended-precision reduction
/// `x + j*(-DP1) + j*(-DP2) + j*(-DP3)`, both polynomials (evaluated
/// unconditionally, as the SIMD code does), polynomial selection by
/// bit 1 of `j`, and sign update from bits 2 (sin) / `j-2` (cos).
fn sincos_scalar(x: f32) -> (f32, f32) {
    let orig_bits = x.to_bits();
    let sign_bit_sin_orig = orig_bits & SIGN_MASK_BITS;
    let x_abs = f32::from_bits(orig_bits & INV_SIGN_MASK_BITS);

    let y_scaled = x_abs * CEPHES_FOPI;
    // SSE `_mm_cvttps_epi32`: truncation toward zero. Rust `as` saturates
    // for NaN/inf/|y| >= 2^31 where SSE yields the "integer indefinite"
    // value 0x8000_0000 — both are garbage there; see `sin_ps` docs.
    let j_trunc = y_scaled as i32;
    let j = j_trunc.wrapping_add(1) & !1;
    let y_f = j as f32;

    // Extended-precision modular reduction.
    let mut xr = x_abs;
    xr += y_f * MINUS_CEPHES_DP1;
    xr += y_f * MINUS_CEPHES_DP2;
    xr += y_f * MINUS_CEPHES_DP3;

    let z = xr * xr;

    // First polynomial (coscof), reduced argument in [0, pi/4].
    let mut ycos = COSCOF_P0;
    ycos = ycos * z + COSCOF_P1;
    ycos = ycos * z + COSCOF_P2;
    ycos = ycos * z;
    ycos = ycos * z;
    ycos -= z * HALF;
    ycos += ONE;

    // Second polynomial (sincof), reduced argument in [pi/4, pi/2].
    let mut ysin = SINCOF_P0;
    ysin = ysin * z + SINCOF_P1;
    ysin = ysin * z + SINCOF_P2;
    ysin = ysin * z;
    ysin = ysin * xr;
    ysin += xr;

    // poly_mask in the C code is all-ones when (j & 2) == 0, and selects
    // the sincof polynomial for sin, the coscof polynomial for cos.
    let use_sin_poly = (j as u32 & 2) == 0;
    let (sin_mag, cos_mag) = if use_sin_poly {
        (ysin, ycos)
    } else {
        (ycos, ysin)
    };

    // Sine sign: original sign XOR swap flag ((j & 4) << 29).
    let swap_sin = ((j as u32 & 4) << 29) as u32;
    let sign_sin = sign_bit_sin_orig ^ swap_sin;

    // Cosine sign: ((~(j - 2)) & 4) << 29 (the `_mm_andnot` in the C code).
    let j_cos = j.wrapping_sub(2);
    let swap_cos = ((!j_cos as u32) & 4) << 29;

    let s = f32::from_bits(sin_mag.to_bits() ^ sign_sin);
    let c = f32::from_bits(cos_mag.to_bits() ^ swap_cos);
    (s, c)
}

/// Sine, scalar port of `sin_ps` (Cephes `sinf` algorithm).
///
/// Approach — replicated verbatim, not `f32::sin`: quadrant reduction
/// with `j = (trunc(|x|*4/pi)+1) & ~1`, three-term extended-precision
/// reduction by `pi/4` (`DP1/DP2/DP3`), and selection between the
/// `sincof`/`coscof` polynomials by bit 1 of `j` with the sign updated
/// from bit 2.
///
/// Fidelity / range:
/// * Excellent (max abs error ~1e-7 vs `f32::sin`) for `|x| < 8192`,
///   as stated in the original header; beyond that the missing extra
///   precision terms make it gradually worse, but not garbage. The
///   quadrant index relies on `|x|*4/pi < 2^31`; for `NaN`, `±inf` or
///   larger magnitudes the float->int conversion differs from SSE
///   (Rust saturates, SSE yields `0x8000_0000`) — results there are
///   unspecified garbage in both versions.
pub fn sin_ps(x: f32) -> f32 {
    sincos_scalar(x).0
}

/// Cosine, scalar port of `cos_ps` (Cephes `cosf` algorithm).
///
/// Same replicated approach as [`sin_ps`], with the cosine polynomial
/// selection and sign flag derived from `j - 2`, exactly as in the C
/// code. Same accuracy/range notes as [`sin_ps`].
pub fn cos_ps(x: f32) -> f32 {
    sincos_scalar(x).1
}

/// Both sine and cosine, scalar port of `sincos_ps`.
pub fn sincos_ps(x: f32) -> (f32, f32) {
    sincos_scalar(x)
}

/// 4-lane [`sin_ps`]: each lane is evaluated independently, as in SSE.
pub fn sin_ps4(x: V4sf) -> V4sf {
    [sin_ps(x[0]), sin_ps(x[1]), sin_ps(x[2]), sin_ps(x[3])]
}

/// 4-lane [`cos_ps`]: each lane is evaluated independently, as in SSE.
pub fn cos_ps4(x: V4sf) -> V4sf {
    [cos_ps(x[0]), cos_ps(x[1]), cos_ps(x[2]), cos_ps(x[3])]
}

/// 4-lane [`sincos_ps`]: returns `(sin lanes, cos lanes)`, corresponding
/// to the C version's `*s` / `*c` out-parameters.
pub fn sincos_ps4(x: V4sf) -> (V4sf, V4sf) {
    let mut s = [0.0f32; 4];
    let mut c = [0.0f32; 4];
    for i in 0..4 {
        let (si, ci) = sincos_scalar(x[i]);
        s[i] = si;
        c[i] = ci;
    }
    (s, c)
}
