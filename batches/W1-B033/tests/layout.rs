use std::mem::{align_of, offset_of, size_of};
use w1_b033::*;

#[test]
fn const_spot_checks() {
    assert_eq!(IDWAD3HEADER, 0x3344_4157);
    assert_eq!(IDWAD3HEADER, ((b'3' as u32) << 24) + ((b'D' as u32) << 16) + ((b'A' as u32) << 8) + b'W' as u32);

    assert_eq!(ATTR_NONE, 0);
    assert_eq!(ATTR_READONLY, 1 << 0);
    assert_eq!(ATTR_COMPRESSED, 1 << 1);
    assert_eq!(ATTR_HIDDEN, 1 << 2);
    assert_eq!(ATTR_SYSTEM, 1 << 3);

    assert_eq!(TYP_ANY, -1);
    assert_eq!(TYP_NONE, 0);
    assert_eq!(TYP_LABEL, 1);
    assert_eq!(TYP_PALETTE, 64);
    assert_eq!(TYP_DDSTEX, 65);
    assert_eq!(TYP_GFXPIC, 66);
    assert_eq!(TYP_MIPTEX, 67);
    assert_eq!(TYP_RAWDATA, 68);
    assert_eq!(TYP_COLORMAP2, 69);
    assert_eq!(TYP_QFONT, 70);

    assert_eq!(IMG_DIFFUSE, 0);
    assert_eq!(IMG_ALPHAMASK, 1);
    assert_eq!(IMG_NORMALMAP, 2);
    assert_eq!(IMG_GLOSSMAP, 3);
    assert_eq!(IMG_GLOSSPOWER, 4);
    assert_eq!(IMG_HEIGHTMAP, 5);
    assert_eq!(IMG_LUMA, 6);
    assert_eq!(IMG_DECAL_ALPHA, 7);
    assert_eq!(IMG_DECAL_COLOR, 8);
}

#[test]
fn lmp_layout() {
    assert_eq!(size_of::<lmp_t>(), 8);
    assert_eq!(align_of::<lmp_t>(), 4);
    assert_eq!(offset_of!(lmp_t, width), 0);
    assert_eq!(offset_of!(lmp_t, height), 4);
    // C-name aliases are the same types.
    let _a: Lmp = lmp_t::default();
    let _b: lmp_s = Lmp::default();
}

#[test]
fn mip_layout() {
    assert_eq!(size_of::<mip_t>(), 40);
    assert_eq!(align_of::<mip_t>(), 4);
    assert_eq!(offset_of!(mip_t, name), 0);
    assert_eq!(offset_of!(mip_t, width), 16);
    assert_eq!(offset_of!(mip_t, height), 20);
    assert_eq!(offset_of!(mip_t, offsets), 24);
    assert_eq!(size_of::<[core::ffi::c_char; 16]>(), 16);
    assert_eq!(size_of::<[u32; 4]>(), 16);

    let _a: Mip = mip_t::default();
    let _b: mip_s = Mip::default();
    let m = mip_t { width: 256, height: 128, ..Default::default() };
    assert_eq!(m.width, 256);
    assert_eq!(m.height, 128);
    assert_eq!(m.offsets.len(), 4);
    assert_eq!(m.name.len(), 16);
}
