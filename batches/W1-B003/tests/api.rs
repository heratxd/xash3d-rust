use std::mem::{offset_of, size_of};
use w1_b003::*;

#[test]
fn public_sizes() {
    assert_eq!(size_of::<dlump_t>(), 8);
    assert_eq!(size_of::<dheader_t>(), 124);
    assert_eq!(size_of::<dheader31_t>(), 140);
    assert_eq!(size_of::<dextrahdr_t>(), 72);
    assert_eq!(size_of::<dmodel_t>(), 64);
    assert_eq!(size_of::<dmiptexlump_t>(), 20);
    assert_eq!(size_of::<dvertex_t>(), 12);
    assert_eq!(size_of::<dplane_t>(), 20);
    assert_eq!(size_of::<dnode_t>(), 24);
    assert_eq!(size_of::<dleaf_t>(), 28);
    assert_eq!(size_of::<dclipnode_t>(), 8);
    assert_eq!(size_of::<dtexinfo_t>(), 40);
    assert_eq!(size_of::<dedge_t>(), 4);
    assert_eq!(size_of::<dface_t>(), 20);
}

#[test]
fn key_offsets() {
    assert_eq!(offset_of!(dface_t, lightofs), 16);
    assert_eq!(offset_of!(dleaf_t, ambient_level), 24);
    assert_eq!(offset_of!(dnode_t, numfaces), 22);
    assert_eq!(offset_of!(dtexinfo_t, flags), 36);
    assert_eq!(offset_of!(dmodel_t, numfaces), 60);
}

#[test]
fn constants_spot_checks() {
    assert_eq!(MAX_MAP_HULLS, 4);
    assert_eq!(MAX_MAP_TEXINFO, MAX_MAP_FACES);
    assert_eq!(MAX_MAP_MIPTEX, 0x2000000);
    assert_eq!(MAX_MAP_LIGHTING, 0x2000000);
    assert_eq!(HEADER_LUMPS, 15);
    assert_eq!(HEADER_LUMPS_31, 17);
    assert_eq!(EXTRA_LUMPS, 8);
    assert_eq!(LUMP_MODELS, 14);
    assert_eq!(LUMP_CLIPNODES2, 15);
    assert_eq!(LUMP_CLIPNODES3, 16);
    assert_eq!(LS_NONE, 0xFF);
    assert_eq!(AMBIENT_WATER, 0);
    assert_eq!(AMBIENT_LAVA, 3);
    assert_eq!(SURF_DRAWSKY, 1 << 2);
    assert_eq!(SURF_TRANSPARENT, 1 << 8);
}

#[test]
fn default_and_aliases() {
    let face = dface_t::default();
    assert_eq!(face.planenum, 0 as word);
    assert_eq!(face.lightofs, 0);
    let v: vec3_t = [1.0, 2.0, 3.0];
    assert_eq!(dvertex_t { point: v }.point[2], 3.0);
    let e: dedge_t = Default::default();
    assert_eq!(e.v, [0 as dmarkface_t; 2]);
    let se: dsurfedge_t = -1;
    assert_eq!(se, -1);
}
