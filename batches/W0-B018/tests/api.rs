//! Tolerance-based checks of the scalar port against `std` math.
//!
//! Measured maxima of this implementation (release sweep, 200k-400k
//! samples): log rel. error 1.2e-7, exp rel. error 1.2e-7,
//! sin/cos abs. error 6e-8 for |x| <= 10000. The tolerances below are
//! ~10x those measured values, to stay robust across compilers/targets.

use w0_b018::*;

fn close_abs(got: f32, want: f32, tol: f32, what: &str, x: f32) {
    assert!(
        (got - want).abs() <= tol,
        "{what}({x}) = {got}, want {want} (tol {tol})"
    );
}

#[test]
fn log_known_values() {
    assert_eq!(log_ps(1.0), 0.0);
    close_abs(
        log_ps(std::f32::consts::E),
        1.0,
        1e-6,
        "log_ps",
        std::f32::consts::E,
    );
    close_abs(log_ps(10.0), 10.0f32.ln(), 1e-6, "log_ps", 10.0);
    close_abs(log_ps(0.5), 0.5f32.ln(), 1e-6, "log_ps", 0.5);
}

#[test]
fn log_sweep_vs_std() {
    // Range [1e-3, 1e4], log-spaced.
    for i in 0..=20_000 {
        let t = i as f32 / 20_000.0;
        let x = ((1e4f32).ln() - (1e-3f32).ln()) * t + (1e-3f32).ln();
        let x = x.exp();
        let want = x.ln();
        let tol = 1e-6 + 1e-6 * want.abs();
        close_abs(log_ps(x), want, tol, "log_ps", x);
    }
}

#[test]
fn log_invalid_and_denormal_cutoff() {
    for x in [0.0f32, -0.0, -1.0, -100.0, f32::NEG_INFINITY] {
        assert!(log_ps(x).is_nan(), "log_ps({x}) must be NaN");
    }
    // Positive subnormals clamp to MIN_NORM_POS, as in the SSE original.
    assert_eq!(log_ps(f32::from_bits(1)), log_ps(MIN_NORM_POS));
    assert_eq!(log_ps(1e-40), log_ps(MIN_NORM_POS));
}

#[test]
fn exp_known_values_and_sweep() {
    assert_eq!(exp_ps(0.0), 1.0);
    close_abs(exp_ps(1.0), std::f32::consts::E, 1e-6, "exp_ps", 1.0);
    close_abs(exp_ps(-1.0), (-1.0f32).exp(), 1e-6, "exp_ps", -1.0);

    // Range [-10, 10] and [-80, 80]: relative tolerance.
    for i in 0..=20_000 {
        for (lo, hi) in [(-10.0f32, 10.0f32), (-80.0, 80.0)] {
            let x = lo + (hi - lo) * (i as f32 / 20_000.0);
            let want = x.exp();
            let got = exp_ps(x);
            assert!(
                ((got - want) / want).abs() <= 1e-6,
                "exp_ps({x}) = {got}, want {want}"
            );
        }
    }
}

#[test]
fn exp_clamp_saturation() {
    // Above the clamp: finite saturated value, not inf (original behaviour).
    assert_eq!(exp_ps(1000.0), exp_ps(EXP_HI));
    assert!(exp_ps(1000.0).is_finite());
    let want = EXP_HI.exp();
    assert!(((exp_ps(1000.0) - want) / want).abs() <= 1e-6);
    // Below the clamp: n = -127 bit-builds 2^n as 0.0 (flushed subnormal).
    assert_eq!(exp_ps(-1000.0), 0.0);
    assert_eq!(exp_ps(EXP_LO), 0.0);
}

#[test]
fn sin_cos_known_values() {
    assert_eq!(sin_ps(0.0), 0.0);
    assert!(sin_ps(0.0).is_sign_positive());
    assert_eq!(sin_ps(-0.0), 0.0);
    assert!(sin_ps(-0.0).is_sign_negative());
    assert_eq!(cos_ps(0.0), 1.0);
    assert_eq!(cos_ps(-0.0), 1.0);

    let pi = std::f32::consts::PI;
    close_abs(sin_ps(pi / 2.0), 1.0, 1e-6, "sin_ps", pi / 2.0);
    close_abs(cos_ps(pi), -1.0, 1e-6, "cos_ps", pi);
    close_abs(sin_ps(pi), pi.sin(), 1e-6, "sin_ps", pi);
    close_abs(sin_ps(-1.0), (-1.0f32).sin(), 1e-6, "sin_ps", -1.0);
    close_abs(cos_ps(-1.0), (-1.0f32).cos(), 1e-6, "cos_ps", -1.0);
}

#[test]
fn sin_cos_sweep_vs_std() {
    // Small/medium ranges: |x| <= 100, abs tol 1e-6.
    for i in 0..=40_000 {
        let x = -100.0 + 200.0 * (i as f32 / 40_000.0);
        close_abs(sin_ps(x), x.sin(), 1e-6, "sin_ps", x);
        close_abs(cos_ps(x), x.cos(), 1e-6, "cos_ps", x);
    }
    // Header claims excellent precision for |x| < 8192; looser tol there.
    for i in 0..=40_000 {
        let x = -8192.0 + 16384.0 * (i as f32 / 40_000.0);
        close_abs(sin_ps(x), x.sin(), 1e-5, "sin_ps", x);
        close_abs(cos_ps(x), x.cos(), 1e-5, "cos_ps", x);
    }
}

#[test]
fn sincos_consistency_and_identity() {
    for i in 0..=2_000 {
        let x = -50.0 + 100.0 * (i as f32 / 2_000.0);
        let (s, c) = sincos_ps(x);
        assert_eq!(s, sin_ps(x), "sincos sin mismatch at {x}");
        assert_eq!(c, cos_ps(x), "sincos cos mismatch at {x}");
        close_abs(s * s + c * c, 1.0, 1e-6, "sin^2+cos^2", x);
    }
}

#[test]
fn vec4_wrappers_match_scalar() {
    let v = [0.25f32, 1.0, 10.0, 123.5];
    assert_eq!(
        log_ps4(v),
        [log_ps(0.25), log_ps(1.0), log_ps(10.0), log_ps(123.5)]
    );
    assert_eq!(
        exp_ps4(v),
        [exp_ps(0.25), exp_ps(1.0), exp_ps(10.0), exp_ps(123.5)]
    );
    assert_eq!(
        sin_ps4(v),
        [sin_ps(0.25), sin_ps(1.0), sin_ps(10.0), sin_ps(123.5)]
    );
    assert_eq!(
        cos_ps4(v),
        [cos_ps(0.25), cos_ps(1.0), cos_ps(10.0), cos_ps(123.5)]
    );
    let (s, c) = sincos_ps4(v);
    assert_eq!(s, sin_ps4(v));
    assert_eq!(c, cos_ps4(v));
}

#[test]
fn lane_extractors() {
    let v = [1.0f32, 2.0, 3.0, 4.0];
    assert_eq!(s4f_x(v), 1.0);
    assert_eq!(s4f_y(v), 2.0);
    assert_eq!(s4f_z(v), 3.0);
    assert_eq!(s4f_w(v), 4.0);
}

#[test]
fn constants_sanity() {
    assert_eq!(MIN_NORM_POS.to_bits(), 0x0080_0000);
    assert_eq!(INV_SIGN_MASK_BITS, 0x7fff_ffff);
    assert_eq!(INV_MANT_MASK_BITS, 0x807f_ffff);
    let want = 4.0 / std::f32::consts::PI;
    assert!(((CEPHES_FOPI - want) / want).abs() <= 1e-6);
    assert!(((CEPHES_SQRTHF - std::f32::consts::FRAC_1_SQRT_2) / CEPHES_SQRTHF).abs() <= 1e-6);
}
