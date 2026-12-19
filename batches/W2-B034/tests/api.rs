//! Интеграционная проверка публичного API w2_b034 (vox.h).

use std::mem::{align_of, offset_of, size_of};
use w2_b034::*;

#[test]
fn public_consts() {
    assert_eq!(CVOXWORDMAX, 64);
    assert_eq!(CVOXZEROSCANMAX, 255);
    assert_eq!(MAX_SENTENCES, 2048);
    assert_eq!(SENTENCE_INDEX, -99999);
}

#[test]
fn public_layouts() {
    assert_eq!(size_of::<voxword_t>(), 40);
    assert_eq!(align_of::<voxword_t>(), 8);
    assert_eq!(offset_of!(voxword_t, sfx), 32);
    assert_eq!(size_of::<sentence_t>(), 16);
    assert_eq!(offset_of!(sentence_t, length), 8);
    assert_eq!(size_of::<sfx_t>(), 280);
    assert_eq!(size_of::<wavdata_t>(), 40);
    assert_eq!(size_of::<channel_t>(), 0);
}

#[test]
fn voxword_usable_with_sfx_pointer() {
    let mut sfx = sfx_t::default();
    let mut w = voxword_t::default();
    w.volume = 125;
    w.sfx = &mut sfx;
    assert_eq!(w.volume, 125);
    unsafe {
        (*w.sfx).hashValue = 7;
    }
    assert_eq!(sfx.hashValue, 7);
}
