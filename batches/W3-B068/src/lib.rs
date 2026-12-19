//! Port of `libmpg/tabinit.c` (102 lines): the synthesis-window base
//! table `intwinbase`, the DCT64 cosine tables (`cos64`/`cos32`/`cos16`/
//! `cos8`/`cos4`, exposed in C as `pnts[]`), and the two table builders
//! `prepare_decode_tables` / `make_decode_tables` from the vendored
//! (compact) mpg123.
//!
//! Faithfulness notes:
//! * `DOUBLE_TO_REAL(x)` in this build is plain `(float)(x)`
//!   (`mpg123.h:86`), mirrored as `as f32` on an `f64` expression.
//! * The cosine tables are *generated*: `prepare_decode_tables` computes
//!   `1.0 / (2.0 * cos(M_PI * (2*k + 1) / divv))` in `f64`, then casts to
//!   `f32`, exactly like the C code. `f64::cos` is not a `const fn`, so
//!   the tables cannot be `const`; they are built at run time by
//!   [`CosTables::prepared`] / [`prepare_decode_tables`], or lazily once
//!   via [`prepared_cos_tables`] (mirrors the C file-scope statics being
//!   filled once by `prepare_decode_tables()` at `mpg123_init` time).
//! * [`make_decode_tables`] keeps the C index arithmetic verbatim,
//!   including `idx -= 1023` every 32 steps, the `scaleval` sign flip
//!   every 64 steps, and the `idx < 512 + 16` write guard. `idx`/`j` are
//!   therefore signed `i32`, like C `int` — `idx` goes negative between
//!   the `-= 1023` and the loop increment.

use std::f64::consts::PI;
use std::sync::OnceLock;

/// `static long intwinbase[]` from `tabinit.c` — 257 entries, transcribed
/// verbatim (C `long` is `i64` on LP64; every value also fits `i32`).
/// Entry `j` is the unscaled synthesis-window coefficient; the decode
/// window is built from it by [`make_decode_tables`].
pub const INTWINBASE: [i64; 257] = [
    0, -1, -1, -1, -1, -1, -1, -2, -2, -2,
    -2, -3, -3, -4, -4, -5, -5, -6, -7, -7,
    -8, -9, -10, -11, -13, -14, -16, -17, -19, -21,
    -24, -26, -29, -31, -35, -38, -41, -45, -49, -53,
    -58, -63, -68, -73, -79, -85, -91, -97, -104, -111,
    -117, -125, -132, -139, -147, -154, -161, -169, -176, -183,
    -190, -196, -202, -208, -213, -218, -222, -225, -227, -228,
    -228, -227, -224, -221, -215, -208, -200, -189, -177, -163,
    -146, -127, -106, -83, -57, -29, 2, 36, 72, 111,
    153, 197, 244, 294, 347, 401, 459, 519, 581, 645,
    711, 779, 848, 919, 991, 1064, 1137, 1210, 1283, 1356,
    1428, 1498, 1567, 1634, 1698, 1759, 1817, 1870, 1919, 1962,
    2001, 2032, 2057, 2075, 2085, 2087, 2080, 2063, 2037, 2000,
    1952, 1893, 1822, 1739, 1644, 1535, 1414, 1280, 1131, 970,
    794, 605, 402, 185, -45, -288, -545, -814, -1095, -1388,
    -1692, -2006, -2330, -2663, -3004, -3351, -3705, -4063, -4425, -4788,
    -5153, -5517, -5879, -6237, -6589, -6935, -7271, -7597, -7910, -8209,
    -8491, -8755, -8998, -9219, -9416, -9585, -9727, -9838, -9916, -9959,
    -9966, -9935, -9863, -9750, -9592, -9389, -9139, -8840, -8492, -8092,
    -7640, -7134, -6574, -5959, -5288, -4561, -3776, -2935, -2037, -1082,
    -70, 998, 2122, 3300, 4533, 5818, 7154, 8540, 9975, 11455,
    12980, 14548, 16155, 17799, 19478, 21189, 22929, 24694, 26482, 28289,
    30112, 31947, 33791, 35640, 37489, 39336, 41176, 43006, 44821, 46617,
    48390, 50137, 51853, 53534, 55178, 56778, 58333, 59838, 61289, 62684,
    64019, 65290, 66494, 67629, 68692, 69679, 70590, 71420, 72169, 72835,
    73415, 73908, 74313, 74630, 74856, 74992, 75038,
];

/// Size of the decode window `fr->decwin`: `(512 + 32)` floats, as
/// allocated in `frame.c` (`decwin_size = (512 + 32) * sizeof(float)`).
pub const DECWIN_SIZE: usize = 512 + 32;

/// The DCT64 cosine tables `cos64`/`cos32`/`cos16`/`cos8`/`cos4`
/// (`tabinit.c:19-23`), held together so the C `pnts[]` pointer array
/// becomes [`CosTables::pnts`]. Zero-filled until
/// [`prepare_decode_tables`](CosTables::prepare_decode_tables) runs,
/// like the C statics before `prepare_decode_tables()`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CosTables {
    pub cos64: [f32; 16],
    pub cos32: [f32; 8],
    pub cos16: [f32; 4],
    pub cos8: [f32; 2],
    pub cos4: [f32; 1],
}

impl CosTables {
    /// All-zero tables (C static zero-initialisation).
    pub const fn new() -> Self {
        Self {
            cos64: [0.0; 16],
            cos32: [0.0; 8],
            cos16: [0.0; 4],
            cos8: [0.0; 2],
            cos4: [0.0; 1],
        }
    }

    /// `prepare_decode_tables()` from `tabinit.c`: fills each table with
    /// `(float)(1.0 / (2.0 * cos(M_PI * (2*k + 1) / divv)))` for
    /// `k = 0..kr`, where step `i` (0..5) uses `kr = 0x10 >> i` entries
    /// and `divv = 0x40 >> i`.
    pub fn prepare_decode_tables(&mut self) {
        let tabs: [&mut [f32]; 5] = [
            &mut self.cos64[..],
            &mut self.cos32[..],
            &mut self.cos16[..],
            &mut self.cos8[..],
            &mut self.cos4[..],
        ];
        for (i, costab) in tabs.into_iter().enumerate() {
            let kr = 0x10usize >> i;
            let divv = 0x40i32 >> i;
            for k in 0..kr {
                let v: f64 =
                    1.0 / (2.0 * (PI * (k as f64 * 2.0 + 1.0) / divv as f64).cos());
                costab[k] = v as f32; // DOUBLE_TO_REAL
            }
        }
    }

    /// Zero tables with [`prepare_decode_tables`](Self::prepare_decode_tables)
    /// already applied.
    pub fn prepared() -> Self {
        let mut t = Self::new();
        t.prepare_decode_tables();
        t
    }

    /// `float *pnts[] = { cos64, cos32, cos16, cos8, cos4 }` — the five
    /// tables in C order, for consumers addressing them by index
    /// (e.g. `dct64.c`: `pnts[0] + 16`, `pnts[1] + 8`, ...).
    pub fn pnts(&self) -> [&[f32]; 5] {
        [
            &self.cos64[..],
            &self.cos32[..],
            &self.cos16[..],
            &self.cos8[..],
            &self.cos4[..],
        ]
    }
}

impl Default for CosTables {
    fn default() -> Self {
        Self::new()
    }
}

/// Free-function form of `prepare_decode_tables()` (C name/signature),
/// operating on an explicit [`CosTables`] instead of file-scope statics.
pub fn prepare_decode_tables(tables: &mut CosTables) {
    tables.prepare_decode_tables();
}

static PREPARED_COS_TABLES: OnceLock<CosTables> = OnceLock::new();

/// The prepared tables as process globals, mirroring the C statics +
/// `pnts[]`: built lazily on first call, stable afterwards. Use
/// `prepared_cos_tables().pnts()` where C code reads `pnts[i]`.
pub fn prepared_cos_tables() -> &'static CosTables {
    PREPARED_COS_TABLES.get_or_init(CosTables::prepared)
}

/// dedup: minimal local stand-in for `mpg123_handle_t` — only the three
/// fields `make_decode_tables()` touches: `lastscale`, `p.outscale`
/// (flattened to `outscale` here) and `decwin`. Replace with the real
/// handle type when it lands; `decwin` is then the `(512 + 32)`-float
/// block the handle points at (`frame.c` allocation).
#[derive(Clone, Debug, PartialEq)]
pub struct DecodeWindowState {
    pub lastscale: f64,
    pub outscale: f64,
    pub decwin: [f32; DECWIN_SIZE],
}

impl DecodeWindowState {
    /// Fresh-handle defaults: `lastscale = -1` (`frame.c` init, which
    /// forces the first rebuild to take `outscale`), `outscale = 1.0`
    /// (`frame.c` parameter init), zeroed decode window.
    pub const fn new() -> Self {
        Self {
            lastscale: -1.0,
            outscale: 1.0,
            decwin: [0.0; DECWIN_SIZE],
        }
    }
}

impl Default for DecodeWindowState {
    fn default() -> Self {
        Self::new()
    }
}

/// `make_decode_tables( mpg123_handle_t *fr )` from `tabinit.c`:
/// rebuilds `fr->decwin` from [`INTWINBASE`] at the current output
/// scale. The scale starts as `-0.5 * (lastscale < 0 ? outscale :
/// lastscale)` (C: `fr->p.outscale`) and flips sign every 64 steps;
/// each written value lands at both `decwin[idx]` and
/// `decwin[idx + 16]` while `idx < 512 + 16`. The two C loops
/// (`i < 256` walking `j` up, then `i < 512` walking `j` back down to
/// 0) are kept separate, verbatim.
pub fn make_decode_tables(fr: &mut DecodeWindowState) {
    // scale is always based on 1.0.
    let mut scaleval: f64 =
        -0.5 * if fr.lastscale < 0.0 { fr.outscale } else { fr.lastscale };

    let mut i: i32 = 0;
    let mut j: i32 = 0;
    let mut idx: i32 = 0;

    while i < 256 {
        if idx < 512 + 16 {
            let v = (INTWINBASE[j as usize] as f64 * scaleval) as f32; // DOUBLE_TO_REAL
            fr.decwin[idx as usize] = v;
            fr.decwin[(idx + 16) as usize] = v;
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
        if idx < 512 + 16 {
            let v = (INTWINBASE[j as usize] as f64 * scaleval) as f32; // DOUBLE_TO_REAL
            fr.decwin[idx as usize] = v;
            fr.decwin[(idx + 16) as usize] = v;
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

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_approx(actual: f32, expected: f32) {
        let tol = 1e-5 * expected.abs().max(1.0);
        assert!(
            (actual - expected).abs() <= tol,
            "{actual} !~ {expected} (tol {tol})"
        );
    }

    #[test]
    fn intwinbase_exact() {
        assert_eq!(INTWINBASE.len(), 257);
        assert_eq!(INTWINBASE[0], 0);
        assert_eq!(INTWINBASE[1], -1);
        assert_eq!(INTWINBASE[16], -5);
        assert_eq!(INTWINBASE[64], -213);
        assert_eq!(INTWINBASE[128], 2037);
        assert_eq!(INTWINBASE[192], -6574);
        assert_eq!(INTWINBASE[255], 74992);
        assert_eq!(INTWINBASE[256], 75038);
        assert_eq!(*INTWINBASE.iter().min().unwrap(), -9966);
        assert_eq!(*INTWINBASE.iter().max().unwrap(), 75038);
    }

    #[test]
    fn cos_tables_zero_before_prepare() {
        let t = CosTables::new();
        assert!(t.pnts().iter().all(|tab| tab.iter().all(|v| *v == 0.0)));
    }

    #[test]
    fn cos_tables_prepared_values() {
        let t = CosTables::prepared();
        assert_approx(t.cos64[0], 0.500_603_02);
        assert_approx(t.cos64[15], 10.190_008);
        assert_approx(t.cos32[7], 5.101_148_6);
        assert_approx(t.cos16[3], 2.562_915_4);
        assert_approx(t.cos8[1], 1.306_563_0);
        assert_approx(t.cos4[0], 0.707_106_77);
        // 1 / (2*cos(...)) grows as the angle approaches PI/2: strictly
        // increasing within every table.
        for tab in t.pnts() {
            assert!(tab.windows(2).all(|w| w[0] < w[1]));
        }
        let lens: Vec<usize> = t.pnts().iter().map(|tab| tab.len()).collect();
        assert_eq!(lens, [16, 8, 4, 2, 1]);
        assert_eq!(t.pnts()[4][0], t.cos4[0]);
    }

    #[test]
    fn prepared_cos_tables_global_is_lazy_and_stable() {
        let a = prepared_cos_tables();
        let b = prepared_cos_tables();
        assert!(std::ptr::eq(a, b));
        assert_approx(a.cos4[0], 0.707_106_77);
    }

    #[test]
    fn make_decode_tables_uses_outscale_when_lastscale_negative() {
        // lastscale = -1 (default) => scaleval starts at -0.5 * 2.0 = -1.
        let mut st = DecodeWindowState::new();
        st.outscale = 2.0;
        st.decwin.fill(999.0);
        make_decode_tables(&mut st);
        assert_eq!(st.decwin[0], 0.0);
        assert_eq!(st.decwin[16], 0.0);
        assert_eq!(st.decwin[32], 1.0); // base[1] * -1
        assert_eq!(st.decwin[48], 1.0);
        assert_eq!(st.decwin[1], 29.0); // base[32] * -1, idx reset at i=32
        assert_eq!(st.decwin[17], 29.0);
        assert_eq!(st.decwin[2], -213.0); // scale flipped at i=64: base[64] * +1
        assert_eq!(st.decwin[18], -213.0);
        assert_eq!(st.decwin[4], -2037.0); // flipped twice by i=128: base[128] * -1
        assert_eq!(st.decwin[20], -2037.0);
        assert_eq!(st.decwin[10], -6574.0); // second loop, i=320: base[192] * +1
        assert_eq!(st.decwin[8], -75038.0); // second loop head, i=256: base[256] * -1
        assert_eq!(st.decwin[24], -75038.0);
        assert_eq!(st.decwin[512], 5.0);
        assert_eq!(st.decwin[528], 5.0);
        assert_eq!(st.decwin[527], -5.0);
        assert_eq!(st.decwin[543], -5.0);
        // The pass writes every one of the 544 slots exactly once.
        assert!(st.decwin.iter().all(|v| *v != 999.0));
    }

    #[test]
    fn make_decode_tables_uses_lastscale_when_nonnegative() {
        // lastscale >= 0 => outscale ignored; scaleval starts at -0.25.
        let mut st = DecodeWindowState::new();
        st.lastscale = 0.5;
        st.outscale = 12345.0;
        make_decode_tables(&mut st);
        assert_eq!(st.decwin[32], 0.25);
        assert_eq!(st.decwin[48], 0.25);
        assert_eq!(st.decwin[8], -18759.5); // base[256] * -0.25 (4 flips by i=256)
    }

    #[test]
    fn free_prepare_matches_method() {
        let mut a = CosTables::new();
        prepare_decode_tables(&mut a);
        assert_eq!(a, CosTables::prepared());
    }
}
