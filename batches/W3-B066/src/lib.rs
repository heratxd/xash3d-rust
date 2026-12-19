//! Port of `libmpg/sample.h` (48 lines): compact mpg123 sample-output
//! rounding helpers converting a `REAL` sample (`float` in this build)
//! to a 16-bit `short`.
//!
//! The C header is entirely compile-time branch selection; which branch
//! is live is fixed by `mpg123.h` (lines 44-45):
//!
//! ```c
//! #define ACCURATE_ROUNDING
//! //#define IEEE_FLOAT
//! ```
//!
//! So the **REAL** configuration ported by the canonical functions below is:
//! `IEEE_FLOAT` *off*, `ACCURATE_ROUNDING` *on*, i.e.
//!
//! * [`real_to_short_accurate`] is the "proper" rounding
//!   `(short)((x) > 0.0 ? (x) + 0.5 : (x) - 0.5)` — note `±0.5` rounds
//!   *away from zero* here (`0.5 -> 1`, `-0.5 -> -1`), which differs from
//!   the IEEE branch below;
//! * [`real_to_short`] is exactly [`real_to_short_accurate`] (the
//!   `ACCURATE_ROUNDING` branch makes `REAL_TO_SHORT` alias it).
//!
//! The inactive branches are still ported, under explicit names, so the
//! whole header is represented without changing the REAL semantics:
//!
//! * [`ftoi16`] — the `IEEE_FLOAT`-only `static _inline int16_t ftoi16(float)`
//!   (magic-number rounding via the `float`/`int32_t` union; in Rust the
//!   union pun is [`f32::to_bits`], no `unsafe`). Its `±0.5 -> 0` behaviour
//!   (round-half-to-even at the magic magnitude) is preserved exactly.
//! * [`real_to_short_accurate_ieee`] — `REAL_TO_SHORT_ACCURATE` as it would
//!   expand under `IEEE_FLOAT` (i.e. plain [`ftoi16`]).
//! * [`real_to_short_trunc`] — the non-`ACCURATE_ROUNDING` branch
//!   `(short)(x)`, plain truncation toward zero.
//!
//! Faithfulness notes:
//! * In the C proper-rounding macro the literals `0.0`/`0.5` are `double`,
//!   so a `float` argument is promoted to `double` before the `±0.5` and
//!   the truncating cast. That promotion is replicated here (`x as f64`)
//!   rather than doing the addition in `f32`.
//! * C float→`short` conversion truncates toward zero and is undefined
//!   for out-of-range results; Rust `as` also truncates and saturates.
//!   In-range behaviour is identical. The only in-tree caller
//!   (`synth.c` `WRITE_SHORT_SAMPLE`) clips to `[-32768, 32767]` before
//!   calling `REAL_TO_SHORT`, so the saturation path is unreachable there.
//! * No dependency types are needed: the only types are the primitives
//!   `f32` (`REAL`/`float`) and `i16` (`int16_t`/`short`), so there is
//!   nothing to stub or mark `DEDUP`.

/// `ftoi16` from `sample.h` — the `IEEE_FLOAT`-only magic-number rounding.
///
/// Only compiled in C under `#ifdef IEEE_FLOAT` (off in the REAL build).
/// `u_fi.f = x + 12582912.0f` (`2^23 + 2^22`); the low bits of the result
/// then hold the rounded integer. Nearly identical to proper rounding,
/// except `±0.5` rounds to `0` (round-half-to-even at that magnitude).
#[inline]
pub fn ftoi16(x: f32) -> i16 {
    let u_fi = (x + 12582912.0f32).to_bits() as i32;
    u_fi as i16
}

/// `REAL_TO_SHORT_ACCURATE(x)` under `IEEE_FLOAT` — plain [`ftoi16`].
///
/// Not the REAL configuration (`IEEE_FLOAT` is commented out in
/// `mpg123.h`); provided only to name that branch of the header.
#[inline]
pub fn real_to_short_accurate_ieee(x: f32) -> i16 {
    ftoi16(x)
}

/// `REAL_TO_SHORT_ACCURATE(x)` — the REAL (non-`IEEE_FLOAT`) branch:
/// `(short)((x) > 0.0 ? (x) + 0.5 : (x) - 0.5)`.
///
/// The `±0.5` is done in `f64`, mirroring the C `double` promotion of the
/// `float` argument against the `double` literals; the final cast
/// truncates toward zero.
#[inline]
pub fn real_to_short_accurate(x: f32) -> i16 {
    let x = x as f64;
    (if x > 0.0 { x + 0.5 } else { x - 0.5 }) as i16
}

/// `REAL_TO_SHORT(x)` — under `ACCURATE_ROUNDING` (on in the REAL build)
/// this is exactly [`real_to_short_accurate`].
#[inline]
pub fn real_to_short(x: f32) -> i16 {
    real_to_short_accurate(x)
}

/// `REAL_TO_SHORT(x)` without `ACCURATE_ROUNDING` — `(short)(x)`, plain
/// truncation toward zero. Not the REAL configuration; provided only to
/// name that branch of the header.
#[inline]
pub fn real_to_short_trunc(x: f32) -> i16 {
    x as i16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accurate_proper_rounding() {
        assert_eq!(real_to_short_accurate(12345.67), 12346);
        assert_eq!(real_to_short_accurate(-12345.67), -12346);
        assert_eq!(real_to_short_accurate(1.49), 1);
        assert_eq!(real_to_short_accurate(-1.49), -1);
        assert_eq!(real_to_short_accurate(0.0), 0);
        assert_eq!(real_to_short_accurate(-0.0), 0);
    }

    #[test]
    fn accurate_half_rounds_away_from_zero() {
        // Proper rounding branch: ±0.5 goes away from zero (unlike ftoi16).
        assert_eq!(real_to_short_accurate(0.5), 1);
        assert_eq!(real_to_short_accurate(-0.5), -1);
        assert_eq!(real_to_short_accurate(2.5), 3);
        assert_eq!(real_to_short_accurate(-2.5), -3);
    }

    #[test]
    fn accurate_full_scale_edges() {
        assert_eq!(real_to_short_accurate(32767.4), 32767);
        assert_eq!(real_to_short_accurate(-32768.4), -32768);
        assert_eq!(real_to_short_accurate(-32767.6), -32768);
    }

    #[test]
    fn real_to_short_is_accurate_in_real_build() {
        for &x in &[0.0f32, 0.5, -0.5, 1.49, -1.49, 12345.67, -12345.67] {
            assert_eq!(real_to_short(x), real_to_short_accurate(x));
        }
    }

    #[test]
    fn ftoi16_magic_rounding() {
        // Sanity check from mpg123.c `init_mpg123` under IEEE_FLOAT.
        assert_eq!(ftoi16(12345.67), 12346);
        assert_eq!(ftoi16(-12345.67), -12346);
        assert_eq!(ftoi16(0.0), 0);
        assert_eq!(ftoi16(1.49), 1);
        assert_eq!(ftoi16(-1.49), -1);
    }

    #[test]
    fn ftoi16_half_rounds_to_zero() {
        // Header comment: in the IEEE branch, ∓0.5 is rounded to 0
        // (round-half-to-even at the 2^23 + 2^22 magic magnitude).
        assert_eq!(ftoi16(0.5), 0);
        assert_eq!(ftoi16(-0.5), 0);
        assert_eq!(ftoi16(1.5), 2);
        assert_eq!(ftoi16(-1.5), -2);
        assert_eq!(real_to_short_accurate_ieee(0.5), ftoi16(0.5));
    }

    #[test]
    fn trunc_variant() {
        assert_eq!(real_to_short_trunc(1.9), 1);
        assert_eq!(real_to_short_trunc(-1.9), -1);
        assert_eq!(real_to_short_trunc(0.5), 0);
        assert_eq!(real_to_short_trunc(-0.5), 0);
    }
}
