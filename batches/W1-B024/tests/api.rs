use std::mem::{align_of, offset_of, size_of};
use w1_b024::{byte, charinfo, qfont_t, NUM_GLYPHS};

#[test]
fn const_and_byte_alias() {
    assert_eq!(NUM_GLYPHS, 256);
    assert_eq!(size_of::<byte>(), 1);
    assert_eq!(align_of::<byte>(), 1);
}

#[test]
fn size_align_charinfo() {
    assert_eq!(size_of::<charinfo>(), 4);
    assert_eq!(align_of::<charinfo>(), 2);
}

#[test]
fn size_align_qfont() {
    // 4 * 4 (width..rowheight) + 256 * 4 (fontinfo) + 4 (data)
    assert_eq!(size_of::<qfont_t>(), 1044);
    assert_eq!(align_of::<qfont_t>(), 4);
}

#[test]
fn field_offsets() {
    assert_eq!(offset_of!(charinfo, startoffset), 0);
    assert_eq!(offset_of!(charinfo, charwidth), 2);

    assert_eq!(offset_of!(qfont_t, width), 0);
    assert_eq!(offset_of!(qfont_t, height), 4);
    assert_eq!(offset_of!(qfont_t, rowcount), 8);
    assert_eq!(offset_of!(qfont_t, rowheight), 12);
    assert_eq!(offset_of!(qfont_t, fontinfo), 16);
    assert_eq!(offset_of!(qfont_t, data), 1040);
}

#[test]
fn default_is_c_zero_init() {
    let ci = charinfo::default();
    assert_eq!(ci.startoffset, 0);
    assert_eq!(ci.charwidth, 0);

    let f = qfont_t::default();
    assert_eq!(f.width, 0);
    assert_eq!(f.height, 0);
    assert_eq!(f.rowcount, 0);
    assert_eq!(f.rowheight, 0);
    assert_eq!(f.fontinfo, [charinfo::default(); NUM_GLYPHS]);
    assert_eq!(f.data, [0; 4]);
}

#[test]
fn fields_roundtrip() {
    let mut f = qfont_t::default();
    f.width = 640;
    f.height = 480;
    f.rowcount = 8;
    f.rowheight = 16;
    f.fontinfo[0] = charinfo {
        startoffset: -3,
        charwidth: 8,
    };
    f.fontinfo[255].startoffset = 1000;
    f.fontinfo[255].charwidth = i16::MAX;
    f.data = [0xDE, 0xAD, 0xBE, 0xEF];

    assert_eq!(f.width, 640);
    assert_eq!(f.height, 480);
    assert_eq!(f.rowcount, 8);
    assert_eq!(f.rowheight, 16);
    assert_eq!(f.fontinfo[0].startoffset, -3);
    assert_eq!(f.fontinfo[0].charwidth, 8);
    assert_eq!(f.fontinfo[1], charinfo::default());
    assert_eq!(f.fontinfo[255].startoffset, 1000);
    assert_eq!(f.fontinfo[255].charwidth, i16::MAX);
    assert_eq!(f.data, [0xDE, 0xAD, 0xBE, 0xEF]);
}
