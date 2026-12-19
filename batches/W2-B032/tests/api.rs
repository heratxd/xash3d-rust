use std::mem::size_of;
use w2_b032::*;

#[test]
fn public_api_smoke() {
    assert_eq!(MAX_CHANNELS, 160);
    assert_eq!(MAX_DYNAMIC_CHANNELS, 32);
    assert_eq!(SOUND_DMA_SPEED, 44100);
    assert_eq!(size_of::<portable_samplepair_t>(), 8);
    assert_eq!(size_of::<soundfade_t>(), 24);
    assert_eq!(size_of::<listener_t>(), 96);

    let ch = channel_t::default();
    assert_eq!(ch.words.len(), CVOXWORDMAX);
    assert_eq!(ch.leftvol, 0);
    assert_eq!(ch.origin, Vec3::new(0.0, 0.0, 0.0));
    assert!(ch.sfx.is_null() && ch.currentWord.is_null());

    let mut pair = portable_samplepair_t { left: -5, right: 7 };
    pair.left = CLIP(pair.left);
    assert_eq!(AVG(pair.left, pair.right), 1);
    assert_eq!(FIX_INTPART(FIX(2)), 2);
}
