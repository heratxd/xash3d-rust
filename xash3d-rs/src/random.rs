//! Random number generator — TYPED STUB (wave 0 implements the body).
//!
//! Source: `xash3d/engine/common/random.c` (no separate `random.h` exists;
//! declarations are pulled in via `common.h`). C state is file-static:
//! `static int idum` (seed), plus inside `lran1` a static `iy` and
//! `iv[NTAB]`. Here that state is a plain struct so it can be owned and
//! tested; wave 0 will implement the Park-Miller `lran1` algorithm
//! (`IA=16807`, `IM=2147483647`, `IQ=127773`, `IR=2836`, `NTAB=32`)
//! exactly as in C, including `COM_SetRandomSeed`'s seed mangling.
//!
//! C functions mirrored by the methods below:
//! `COM_SetRandomSeed` -> [`Random::set_seed`], `lran1` -> [`Random::lran1`],
//! `fran1` -> [`Random::fran1`], `Com_RandomFloat` -> [`Random::random_float`],
//! `Com_RandomLong` -> [`Random::random_long`].

/// C: `#define NTAB 32`
pub const NTAB: usize = 32;

/// C: `#define MAX_RANDOM_RANGE 0x7FFFFFFF`
pub const MAX_RANDOM_RANGE: u32 = 0x7FFF_FFFF;

/// RNG state. C: file-static `idum`, `iy`, `iv[NTAB]` in `random.c`.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Random {
    /// C: `idum` (seed / running state)
    pub idum: i32,
    /// C: `iy` (static inside `lran1`)
    pub iy: i32,
    /// C: `iv[NTAB]` (static inside `lran1`)
    pub iv: [i32; NTAB],
}

impl Random {
    /// C: `void COM_SetRandomSeed( int lSeed )`
    pub fn set_seed(&mut self, _seed: i32) {
        todo!()
    }

    /// C: `int lran1( void )` — returns a value in `[1, IM-1]`.
    pub fn lran1(&mut self) -> i32 {
        todo!()
    }

    /// C: `float fran1( void )` — random float in `[0, 1)`.
    pub fn fran1(&mut self) -> f32 {
        todo!()
    }

    /// C: `float Com_RandomFloat( float flLow, float flHigh )`
    pub fn random_float(&mut self, _low: f32, _high: f32) -> f32 {
        todo!()
    }

    /// C: `int Com_RandomLong( int lLow, int lHigh )`
    pub fn random_long(&mut self, _low: i32, _high: i32) -> i32 {
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_zeroed() {
        let r = Random::default();
        assert_eq!(r.idum, 0);
        assert_eq!(r.iy, 0);
        assert_eq!(r.iv, [0; NTAB]);
    }
}
