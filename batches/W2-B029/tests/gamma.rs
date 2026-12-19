use std::cell::Cell;
use w2_b029::{build_and_apply, build_gamma_table, GammaRamp, GammaTables, byte};

struct RecordingRamp {
    calls: Cell<u32>,
    seen_128: Cell<byte>,
}

impl RecordingRamp {
    fn new() -> Self {
        Self {
            calls: Cell::new(0),
            seen_128: Cell::new(0),
        }
    }
}

impl GammaRamp for RecordingRamp {
    fn apply_ramp(&self, tables: &GammaTables) -> bool {
        self.calls.set(self.calls.get() + 1);
        self.seen_128.set(tables.texture_to_gamma(128));
        true
    }
}

#[test]
fn accessors_match_tables() {
    let t = build_gamma_table(1.8, 1.8);
    assert_eq!(t.texture_to_gamma(64), 47);
    assert_eq!(t.texture_to_tex_gamma(64), 64);
    assert_eq!(t.texture_to_gamma(255), 255);
    assert_eq!(t.texture_to_tex_gamma(0), 0);
}

#[test]
fn clamp_equivalences() {
    // gamma < 1.8 -> 1.8; texGamma < 1.0 -> 1.0
    assert_eq!(
        build_gamma_table(0.0, 0.0),
        build_gamma_table(1.8, 1.0)
    );
    assert_eq!(
        build_gamma_table(-5.0, 0.5),
        build_gamma_table(1.8, 1.0)
    );
    // gamma > 7.0 -> 7.0; texGamma > 15.0 -> 15.0
    assert_eq!(
        build_gamma_table(100.0, 100.0),
        build_gamma_table(7.0, 15.0)
    );
}

#[test]
fn tex_and_gamma_tables_differ_in_formula() {
    // tex: trunc((255*base^(tex/gamma))); gam: round(255*base^(2.2/tex)).
    let t = build_gamma_table(7.0, 1.0);
    assert_eq!(t.texture_to_tex_gamma(1), 115);
    assert_eq!(t.texture_to_gamma(1), 0);
    assert_eq!(t.texture_to_gamma(128), 56);
    assert_eq!(t.texture_to_tex_gamma(128), 231);
}

#[test]
fn rebuild_overwrites_previous() {
    let mut t = build_gamma_table(7.0, 1.0);
    let first = t.texture_to_tex_gamma(128);
    t.build_gamma_table(2.2, 2.2);
    assert_eq!(first, 231);
    assert_eq!(t.texture_to_tex_gamma(128), 128);
    assert_eq!(t.texture_to_gamma(128), 128);
}

#[test]
fn monotonic_for_various_params() {
    for &(g, tg) in &[(1.8f32, 1.0f32), (2.2, 2.2), (7.0, 15.0), (3.5, 7.0)] {
        let t = build_gamma_table(g, tg);
        for tab in [&t.gammatable, &t.texgammatable] {
            assert_eq!(tab[0], 0, "gamma={g} tex={tg}");
            assert_eq!(tab[255], 255, "gamma={g} tex={tg}");
            assert!(tab.windows(2).all(|w| w[0] <= w[1]), "gamma={g} tex={tg}");
        }
    }
}

#[test]
fn custom_ramp_receives_built_tables() {
    let ramp = RecordingRamp::new();
    let (t, applied) = build_and_apply(&ramp, 1.0, 1.0);
    assert!(applied);
    assert_eq!(ramp.calls.get(), 1);
    assert_eq!(ramp.seen_128.get(), 56);
    assert_eq!(t.texture_to_gamma(128), 56);
}

#[test]
fn byte_is_u8_and_constants() {
    let b: byte = 255;
    assert_eq!(b, 255u8);
    assert_eq!(w2_b029::MIN_GAMMA, 1.8);
    assert_eq!(w2_b029::MAX_GAMMA, 7.0);
    assert_eq!(w2_b029::MIN_TEX_GAMMA, 1.0);
    assert_eq!(w2_b029::MAX_TEX_GAMMA, 15.0);
}
