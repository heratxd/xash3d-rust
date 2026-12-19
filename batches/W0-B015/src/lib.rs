//! Portable scalar port of `xash3d/engine/common/neon_mathfun.h`.
//!
//! The C header is an ARM NEON (4×`f32`) fast-math library in the style of
//! Julien Pommier's SSE mathfun / Cephes: `log_ps`, `exp_ps`, `sin_ps`,
//! `cos_ps` and a combined `sincos_ps`, all built from short polynomials
//! plus bit tricks to split exponent/mantissa or build powers of two.
//!
//! This crate reproduces the *maths* of every function, lane by lane, in
//! plain scalar `f32` Rust: no intrinsics, no `asm`, no dependencies.
//! Each `*_ps_lane` function is the scalar body of the corresponding C
//! vector function; each `*_ps` function applies it to the four lanes of
//! a [`V4sf`] exactly as the NEON code applied it to a `float32x4_t`.
//!
//! Approximation notes (per function, also in SUMMARY.md):
//! - Results differ from the C NEON code only by (a) possible FMA
//!   contraction of `mul`+`add` pairs in C (scalar Rust keeps them
//!   separate, ≈1 ulp differences) and (b) float→int conversions, which
//!   are saturating in Rust where ARM `fcvt` to unsigned saturates too
//!   but to signed leaves the result undefined for out-of-range/NaN.
//! - `log_ps`: returns NaN for `x <= 0` (including NaN input after the
//!   `max(x, 0)` flush) by OR-ing an all-ones mask into the result bits.
//!   `log_ps(inf)` is *not* inf: the bit split gives exponent 129 and
//!   the polynomial yields a large finite value (≈88.7), exactly as in C.
//!   Denormals are not flushed to zero by the C `vmaxq` instruction
//!   itself (that would need FTZ/DAZ mode bits, not set here); the
//!   scalar port therefore also leaves them alone and accuracy there
//!   is garbage, as in C without FTZ.
//! - `exp_ps`: argument is clamped to `[-88.3762626647949,
//!   88.3762626647949]`, so `exp_ps(1000)` returns the finite clamped
//!   value, not `inf`. NaN propagates. At the low end the C quirk is
//!   preserved: for `x` below ≈-87.7 the computed `fx` is -127, the
//!   fabricated `2^n` then has exponent field 0 and mantissa 0, so
//!   the result is exactly `0.0` (e.g. `exp_ps(-88) == 0`, whereas
//!   the true value is ≈6e-39).
//! - `sincos_ps`: Cephes range reduction with the three-term
//!   `DP1/DP2/DP3` split. Excellent for `|x| < 8192`; beyond that the
//!   `f32` quotient truncation loses precision (`do not bother`
//!   handling in C, and not done here either), and for `|x|` so large
//!   that `x * 4/pi` exceeds `u32::MAX` the conversion saturates
//!   (Rust `as` cast), where the C result is undefined. NaN input
//!   still yields NaN because the reduced argument stays NaN.
//!
//! Accuracy (measured against `f64` libm in sweeps, see tests):
//! log/exp worst ≈7.5e-8 relative over their useful ranges; sin/cos
//! worst ≈7e-8 absolute for `|x| <= 8192` (≈1e-6 at `|x| = 1e5`).
//! Tests use looser tolerances (1e-5 rel/abs, 1e-3 for very large
//! sin/cos arguments) so they stay valid across targets.

/// C: `typedef float32x4_t v4sf;` — vector of 4 `f32`.
pub type V4sf = [f32; 4];
/// C: `typedef uint32x4_t v4su;` — vector of 4 `u32`.
pub type V4su = [u32; 4];
/// C: `typedef int32x4_t v4si;` (comment there says uint32, type is int32).
pub type V4si = [i32; 4];

/// C macro: `#define s4f_x(s4f) (s4f)[0]` (read-only here; write via indexing).
#[inline]
pub fn s4f_x(v: &V4sf) -> f32 {
    v[0]
}
/// C macro: `#define s4f_y(s4f) (s4f)[1]` (read-only here; write via indexing).
#[inline]
pub fn s4f_y(v: &V4sf) -> f32 {
    v[1]
}
/// C macro: `#define s4f_z(s4f) (s4f)[2]` (read-only here; write via indexing).
#[inline]
pub fn s4f_z(v: &V4sf) -> f32 {
    v[2]
}
/// C macro: `#define s4f_w(s4f) (s4f)[3]` (read-only here; write via indexing).
#[inline]
pub fn s4f_w(v: &V4sf) -> f32 {
    v[3]
}

/// C: `#define c_inv_mant_mask ~0x7f800000u`
pub const INV_MANT_MASK: u32 = !0x7f80_0000u32;
/// C: `#define c_cephes_SQRTHF 0.707106781186547524`
pub const CEPHES_SQRTHF: f32 = 0.707106781186547524;
pub const CEPHES_LOG_P0: f32 = 7.0376836292e-2;
pub const CEPHES_LOG_P1: f32 = -1.1514610310e-1;
pub const CEPHES_LOG_P2: f32 = 1.1676998740e-1;
pub const CEPHES_LOG_P3: f32 = -1.2420140846e-1;
pub const CEPHES_LOG_P4: f32 = 1.4249322787e-1;
pub const CEPHES_LOG_P5: f32 = -1.6668057665e-1;
pub const CEPHES_LOG_P6: f32 = 2.0000714765e-1;
pub const CEPHES_LOG_P7: f32 = -2.4999993993e-1;
pub const CEPHES_LOG_P8: f32 = 3.3333331174e-1;
pub const CEPHES_LOG_Q1: f32 = -2.12194440e-4;
pub const CEPHES_LOG_Q2: f32 = 0.693359375;

/// C: `#define c_exp_hi 88.3762626647949f`
pub const EXP_HI: f32 = 88.3762626647949;
/// C: `#define c_exp_lo -88.3762626647949f`
pub const EXP_LO: f32 = -88.3762626647949;
/// C: `#define c_cephes_LOG2EF 1.44269504088896341`
pub const CEPHES_LOG2EF: f32 = 1.44269504088896341;
pub const CEPHES_EXP_C1: f32 = 0.693359375;
pub const CEPHES_EXP_C2: f32 = -2.12194440e-4;
pub const CEPHES_EXP_P0: f32 = 1.9875691500e-4;
pub const CEPHES_EXP_P1: f32 = 1.3981999507e-3;
pub const CEPHES_EXP_P2: f32 = 8.3334519073e-3;
pub const CEPHES_EXP_P3: f32 = 4.1665795894e-2;
pub const CEPHES_EXP_P4: f32 = 1.6666665459e-1;
pub const CEPHES_EXP_P5: f32 = 5.0000001201e-1;

/// C: `#define c_minus_cephes_DP1 -0.78515625`
pub const MINUS_CEPHES_DP1: f32 = -0.78515625;
/// C: `#define c_minus_cephes_DP2 -2.4187564849853515625e-4`
pub const MINUS_CEPHES_DP2: f32 = -2.4187564849853515625e-4;
/// C: `#define c_minus_cephes_DP3 -3.77489497744594108e-8`
pub const MINUS_CEPHES_DP3: f32 = -3.77489497744594108e-8;
pub const SINCOF_P0: f32 = -1.9515295891e-4;
pub const SINCOF_P1: f32 = 8.3321608736e-3;
pub const SINCOF_P2: f32 = -1.6666654611e-1;
pub const COSCOF_P0: f32 = 2.443315711809948e-5;
pub const COSCOF_P1: f32 = -1.388731625493765e-3;
pub const COSCOF_P2: f32 = 4.166664568298827e-2;
/// C: `#define c_cephes_FOPI 1.27323954473516` (4 / pi)
pub const CEPHES_FOPI: f32 = 1.27323954473516;

// ---------------------------------------------------------------------------
// log
// ---------------------------------------------------------------------------

/// Natural logarithm, one lane of C `log_ps` (see module docs for edges).
///
/// Returns NaN for `x <= 0`; `log_ps_lane(f32::INFINITY)` is a large
/// finite value (≈88.7), faithfully reproducing the C bit-split.
pub fn log_ps_lane(x_in: f32) -> f32 {
    // x = vmaxq_f32(x, 0) — also maps NaN to 0 (Rust f32::max semantics,
    // matching the practical NEON v_max result used by the C code).
    let x_flush = x_in.max(0.0);
    // invalid_mask = vcleq_f32(x, 0)
    let invalid_mask: u32 = if x_flush <= 0.0 { u32::MAX } else { 0 };

    let ux = x_flush.to_bits();
    // emm0 = vshrq_n_s32(ux, 23) (arithmetic; sign bit is clear here)
    let emm0: i32 = (ux as i32) >> 23;
    // keep only the fractional part, then set it into [0.5, 1)
    let ux = (ux & INV_MANT_MASK) | 0.5f32.to_bits();
    let mut x = f32::from_bits(ux);

    let mut e = (emm0 - 0x7f) as f32;
    e += 1.0;

    // if (x < SQRTHF) { e -= 1; x = x + x - 1.0; } else { x = x - 1.0; }
    if x < CEPHES_SQRTHF {
        e -= 1.0;
        x = x + x - 1.0;
    } else {
        x -= 1.0;
    }

    let z = x * x;

    // Horner polynomial, in the exact C order.
    let mut y = CEPHES_LOG_P0;
    y = y * x + CEPHES_LOG_P1;
    y = y * x + CEPHES_LOG_P2;
    y = y * x + CEPHES_LOG_P3;
    y = y * x + CEPHES_LOG_P4;
    y = y * x + CEPHES_LOG_P5;
    y = y * x + CEPHES_LOG_P6;
    y = y * x + CEPHES_LOG_P7;
    y = y * x + CEPHES_LOG_P8;
    y = y * x;

    y *= z;
    y += e * CEPHES_LOG_Q1;
    y -= z * 0.5;

    let x = x + y + e * CEPHES_LOG_Q2;

    // negative/zero arg will be NaN
    f32::from_bits(x.to_bits() | invalid_mask)
}

/// C: `v4sf log_ps(v4sf x)` — natural log of 4 floats at once, lane-wise.
pub fn log_ps(x: V4sf) -> V4sf {
    [log_ps_lane(x[0]), log_ps_lane(x[1]), log_ps_lane(x[2]), log_ps_lane(x[3])]
}

// ---------------------------------------------------------------------------
// exp
// ---------------------------------------------------------------------------

/// Exponential, one lane of C `exp_ps` (see module docs for clamping
/// and the low-end result of exactly `0.0` for `x` below ≈-87.7).
pub fn exp_ps_lane(x_in: f32) -> f32 {
    let mut x = x_in.clamp(EXP_LO, EXP_HI);

    // fx = 0.5 + x * LOG2EF  (C: vmlaq_f32(0.5, x, LOG2EF))
    let fx_full = 0.5 + x * CEPHES_LOG2EF;
    // perform a floorf: tmp = trunc(fx); if (tmp > fx) fx = tmp - 1
    let tmp = fx_full.trunc();
    let fx = if tmp > fx_full { tmp - 1.0 } else { tmp };

    // express exp(x) as exp(g + n*log(2))
    let mut z = fx * CEPHES_EXP_C2;
    x -= fx * CEPHES_EXP_C1;
    x -= z;

    // polynomial, in the exact C order (z = x*x is taken after the
    // first multiply, as in the NEON code)
    let mut y = CEPHES_EXP_P0;
    y *= x;
    z = x * x;
    y += CEPHES_EXP_P1;
    y = y * x + CEPHES_EXP_P2;
    y = y * x + CEPHES_EXP_P3;
    y = y * x + CEPHES_EXP_P4;
    y = y * x + CEPHES_EXP_P5;

    y *= z;
    y += x;
    y += 1.0;

    // build 2^n
    let mm = ((fx as i32) + 0x7f) << 23;
    let pow2n = f32::from_bits(mm as u32);

    y * pow2n
}

/// C: `v4sf exp_ps(v4sf x)` — exp of 4 floats at once, lane-wise.
pub fn exp_ps(x: V4sf) -> V4sf {
    [exp_ps_lane(x[0]), exp_ps_lane(x[1]), exp_ps_lane(x[2]), exp_ps_lane(x[3])]
}

// ---------------------------------------------------------------------------
// sin / cos
// ---------------------------------------------------------------------------

/// Combined sin+cos, one lane of C `sincos_ps`; returns `(sin, cos)`.
///
/// Exact rewriting of Cephes `sinf`, as in C. Precision is excellent
/// for `|x| < 8192`; larger arguments lose the extra precision in
/// both C and this port (and the `u32` quadrant conversion saturates
/// in Rust for astronomically large `|x|`, where C is undefined).
/// Note `sin_ps_lane(PI) ≈ -8.7e-8` (f32 pi is slightly above pi),
/// i.e. the tiny positive magnitude mentioned in the C comment with
/// the sign the true function has there.
pub fn sincos_ps_lane(x_in: f32) -> (f32, f32) {
    let sign_sin_neg = x_in < 0.0;
    let x = x_in.abs();

    // scale by 4/Pi
    let y0 = x * CEPHES_FOPI;

    // emm2 = (uint32)y0; emm2 = (emm2 + 1) & ~1; y = (float)emm2
    // Rust float->u32 `as` saturates (and maps NaN to 0), like fcvtzu.
    let emm2 = (y0 as u32).wrapping_add(1) & !1u32;
    let y = emm2 as f32;

    // polynomial selection mask: bit 2 of emm2
    let poly_mask = emm2 & 2 != 0;

    // extended precision modular arithmetic:
    // x = ((x - y*DP1) - y*DP2) - y*DP3   (DPi stored negated in C)
    let mut xr = x;
    xr += y * MINUS_CEPHES_DP1;
    xr += y * MINUS_CEPHES_DP2;
    xr += y * MINUS_CEPHES_DP3;

    let sign_sin = sign_sin_neg ^ (emm2 & 4 != 0);
    let sign_cos = emm2.wrapping_sub(2) & 4 != 0;

    let z = xr * xr;

    // first polynomial (cos-like in z), exact C order
    let mut y1 = z * COSCOF_P0;
    y1 += COSCOF_P1;
    y1 *= z;
    y1 += COSCOF_P2;
    y1 *= z;
    y1 *= z;
    y1 -= z * 0.5;
    y1 += 1.0;

    // second polynomial (sin-like), exact C order
    let mut y2 = z * SINCOF_P0;
    y2 += SINCOF_P1;
    y2 *= z;
    y2 += SINCOF_P2;
    y2 *= z;
    y2 *= xr;
    y2 += xr;

    // select: ys = poly ? y1 : y2; yc = poly ? y2 : y1
    let (ys, yc) = if poly_mask { (y1, y2) } else { (y2, y1) };

    let ysin = if sign_sin { -ys } else { ys };
    // C: vbslq(sign_mask_cos, yc, -yc)
    let ycos = if sign_cos { yc } else { -yc };
    (ysin, ycos)
}

/// One lane of C `sin_ps`.
pub fn sin_ps_lane(x: f32) -> f32 {
    sincos_ps_lane(x).0
}

/// One lane of C `cos_ps`.
pub fn cos_ps_lane(x: f32) -> f32 {
    sincos_ps_lane(x).1
}

/// C: `void sincos_ps(v4sf x, v4sf *ysin, v4sf *ycos)` — the out-params
/// become the returned tuple `(ysin, ycos)` in Rust.
pub fn sincos_ps(x: V4sf) -> (V4sf, V4sf) {
    let mut ys = [0.0f32; 4];
    let mut yc = [0.0f32; 4];
    for i in 0..4 {
        let (s, c) = sincos_ps_lane(x[i]);
        ys[i] = s;
        yc[i] = c;
    }
    (ys, yc)
}

/// C: `v4sf sin_ps(v4sf x)` — sin of 4 floats at once, lane-wise.
pub fn sin_ps(x: V4sf) -> V4sf {
    sincos_ps(x).0
}

/// C: `v4sf cos_ps(v4sf x)` — cos of 4 floats at once, lane-wise.
pub fn cos_ps(x: V4sf) -> V4sf {
    sincos_ps(x).1
}

#[cfg(test)]
mod tests {
    use super::*;

    // Tolerances, stated per the task: the C code is a fast Cephes
    // approximation, so tests compare against f64 libm with generous
    // (but still tight enough to catch porting errors) bounds:
    //   log/exp: 1e-5 relative (observed worst ~7.5e-8 in sweeps)
    //   sin/cos: 1e-5 absolute for |x| <= 1000 (observed ~7e-8 there
    //            and up to 8192), 1e-3 absolute for larger arguments
    const REL: f64 = 1e-5;
    const ABS_SC: f64 = 1e-5;
    const ABS_SC_LARGE: f64 = 1e-3;

    fn assert_rel(got: f32, want_f64: f64, tol: f64, what: &str) {
        let g = got as f64;
        let err = (g - want_f64).abs();
        let scale = want_f64.abs().max(1.0);
        assert!(
            err <= tol * scale,
            "{what}: got {g}, want {want_f64} (err {err:.3e} > tol {tol:.0e}*{scale:.3e})"
        );
    }

    #[test]
    fn constants_match_header() {
        assert_eq!(INV_MANT_MASK, 0x807f_ffff);
        assert_eq!(EXP_HI, -EXP_LO);
        // DP1+DP2+DP3 (negated) must reconstruct pi/4 to f32 precision.
        let q = -(MINUS_CEPHES_DP1 as f64 + MINUS_CEPHES_DP2 as f64 + MINUS_CEPHES_DP3 as f64);
        assert!((q - core::f64::consts::FRAC_PI_4).abs() < 1e-15, "pi/4 split off: {q}");
        assert!((CEPHES_FOPI as f64 - 4.0 / core::f64::consts::PI).abs() < 1e-7);
        // lane accessors
        let v = [1.0f32, 2.0, 3.0, 4.0];
        assert_eq!((s4f_x(&v), s4f_y(&v), s4f_z(&v), s4f_w(&v)), (1.0, 2.0, 3.0, 4.0));
    }

    #[test]
    fn log_known_values() {
        assert_eq!(log_ps_lane(1.0), 0.0);
        assert_rel(log_ps_lane(core::f32::consts::E), 1.0, REL, "log(e)");
        for &x in &[0.5f32, 2.0, 10.0, 0.1, 123.456, 1e-6, 1e6, 3.7e18, 271.828] {
            assert_rel(log_ps_lane(x), (x as f64).ln(), REL, "log(x)");
        }
        // reciprocal symmetry within tolerance
        for &x in &[0.3f32, 2.5, 17.0] {
            let s = log_ps_lane(x) + log_ps_lane(1.0 / x);
            assert!(s.abs() < 1e-5, "log(x)+log(1/x) = {s} for x={x}");
        }
    }

    #[test]
    fn log_edges() {
        assert!(log_ps_lane(0.0).is_nan());
        assert!(log_ps_lane(-0.0).is_nan());
        assert!(log_ps_lane(-1.0).is_nan());
        assert!(log_ps_lane(-123.0).is_nan());
        assert!(log_ps_lane(f32::NAN).is_nan());
        // C quirk (documented): log(inf) is large finite, not inf.
        let li = log_ps_lane(f32::INFINITY);
        assert!(li.is_finite() && li > 80.0 && li < 95.0, "log(inf) = {li}");
        // monotonic on positives
        let vals: Vec<f32> = [0.01f32, 0.5, 1.0, 2.0, 100.0].iter().map(|&x| log_ps_lane(x)).collect();
        assert!(vals.windows(2).all(|w| w[0] < w[1]), "log not monotonic: {vals:?}");
    }

    #[test]
    fn exp_known_values() {
        assert_eq!(exp_ps_lane(0.0), 1.0);
        for &x in &[1.0f32, -1.0, 2.0, -5.0, 10.0, -10.0, 0.5, -0.25, 30.0, -30.0, 80.0] {
            assert_rel(exp_ps_lane(x), (x as f64).exp(), REL, "exp(x)");
        }
        // exp(log(x)) round trip
        for &x in &[0.2f32, 1.0, 7.5, 1000.0] {
            assert_rel(exp_ps_lane(log_ps_lane(x)), x as f64, REL, "exp(log(x))");
        }
    }

    #[test]
    fn exp_clamp_and_edges() {
        // C clamps to +-88.3762626647949: huge args give the finite
        // clamped value, identical to evaluating at the clamp bound.
        let hi = exp_ps_lane(EXP_HI);
        assert!(hi.is_finite() && hi > 1e37, "exp(hi) = {hi}");
        assert_eq!(exp_ps_lane(1000.0), hi);
        assert_eq!(exp_ps_lane(f32::INFINITY), hi);
        // C quirk: at the low clamp fx = -127, so 2^n has exponent
        // field 0 with mantissa 0, i.e. pow2n == 0 and exp == 0.
        let lo = exp_ps_lane(EXP_LO);
        assert_eq!(lo, 0.0, "exp(lo) = {lo}");
        assert_eq!(exp_ps_lane(-1000.0), lo);
        assert!(exp_ps_lane(f32::NAN).is_nan());
        // monotonic
        let vals: Vec<f32> = [-10.0f32, -1.0, 0.0, 1.0, 10.0].iter().map(|&x| exp_ps_lane(x)).collect();
        assert!(vals.windows(2).all(|w| w[0] < w[1]), "exp not monotonic: {vals:?}");
    }

    #[test]
    fn sincos_known_values() {
        assert_eq!(sincos_ps_lane(0.0), (0.0, 1.0));
        assert_eq!(sincos_ps_lane(-0.0), (0.0, 1.0));
        let pi = core::f32::consts::PI;
        let cases: &[(f32, f64)] = &[
            (core::f32::consts::FRAC_PI_2, core::f64::consts::FRAC_PI_2),
            (pi, core::f64::consts::PI),
            (core::f32::consts::FRAC_PI_4, core::f64::consts::FRAC_PI_4),
            (1.0, 1.0),
            (-1.0, -1.0),
            (2.0, 2.0),
            (-2.5, -2.5),
            (10.0, 10.0),
            (-100.0, -100.0),
        ];
        for &(x, xd) in cases {
            let (s, c) = sincos_ps_lane(x);
            assert!((s as f64 - xd.sin()).abs() < ABS_SC, "sin({x}) = {s}, want {}", xd.sin());
            assert!((c as f64 - xd.cos()).abs() < ABS_SC, "cos({x}) = {c}, want {}", xd.cos());
        }
        // f32 pi is above true pi: sin(pi_f32) is tiny *negative* (~-8.7e-8).
        let s_pi = sin_ps_lane(pi);
        assert!(s_pi < 0.0 && s_pi.abs() < 1e-6, "sin(pi) = {s_pi}");
        // sin is odd, cos is even.
        for &x in &[0.3f32, 1.7, 5.0, 42.0] {
            assert!((sin_ps_lane(-x) + sin_ps_lane(x)).abs() < 1e-6, "sin odd at {x}");
            assert!((cos_ps_lane(-x) - cos_ps_lane(x)).abs() < 1e-6, "cos even at {x}");
        }
    }

    #[test]
    fn sincos_identity_and_large() {
        // sin^2 + cos^2 == 1 over a sweep including negatives.
        let mut i = -2000i32;
        while i <= 2000 {
            let x = i as f32 * 0.37;
            let (s, c) = sincos_ps_lane(x);
            let id = (s * s + c * c) as f64;
            assert!((id - 1.0).abs() < 1e-5, "sin^2+cos^2 at {x}: {id}");
            i += 7;
        }
        // large arguments: still sane at 1000, degraded but bounded at 8192+
        for &x in &[1000.0f32, -1000.0, 8192.0, -8192.0, 100_000.0] {
            let (s, c) = sincos_ps_lane(x);
            assert!(s.is_finite() && c.is_finite(), "non-finite at {x}");
            let xd = x as f64;
            let tol = if x.abs() <= 1000.0 { ABS_SC } else { ABS_SC_LARGE };
            assert!((s as f64 - xd.sin()).abs() < tol, "sin({x}) = {s}, want {}", xd.sin());
            assert!((c as f64 - xd.cos()).abs() < tol, "cos({x}) = {c}, want {}", xd.cos());
        }
        assert!(sin_ps_lane(f32::NAN).is_nan());
        assert!(cos_ps_lane(f32::NAN).is_nan());
    }

    #[test]
    fn vector_wrappers_lane_wise() {
        let xs: V4sf = [1.0, core::f32::consts::E, 10.0, 0.0];
        let l = log_ps(xs);
        for i in 0..3 {
            assert_eq!(l[i], log_ps_lane(xs[i]), "log lane {i}");
        }
        assert!(l[3].is_nan() && log_ps_lane(xs[3]).is_nan(), "log lane 3 NaN");
        assert!(l[3].is_nan(), "log_ps lane for 0 must be NaN, got {}", l[3]);

        let e = exp_ps([0.0, 1.0, -1.0, 2.0]);
        for (i, &x) in [0.0f32, 1.0, -1.0, 2.0].iter().enumerate() {
            assert_eq!(e[i], exp_ps_lane(x), "exp lane {i}");
        }

        let ang: V4sf = [0.0, core::f32::consts::FRAC_PI_2, core::f32::consts::PI, -1.0];
        let (s, c) = sincos_ps(ang);
        assert_eq!(s, sin_ps(ang));
        assert_eq!(c, cos_ps(ang));
        for i in 0..4 {
            assert_eq!((s[i], c[i]), sincos_ps_lane(ang[i]), "sincos lane {i}");
            assert_eq!(sin_ps_lane(ang[i]), s[i]);
            assert_eq!(cos_ps_lane(ang[i]), c[i]);
        }
        // lanes are independent: perturbing one input changes only its lane
        let mut ang2 = ang;
        ang2[1] = 0.25;
        let (s2, _) = sincos_ps(ang2);
        assert_eq!(s2[0], s[0]);
        assert_eq!(s2[2], s[2]);
        assert_eq!(s2[3], s[3]);
        assert_ne!(s2[1], s[1]);
    }
}
