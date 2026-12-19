use w3_b011::*;

#[test]
fn public_consts() {
    assert_eq!(GL_EXTCOUNT, 37);
    assert_eq!(MAX_TEXTURE_UNITS, 32);
    assert_eq!(RP_NONVIEWERREF, RP_MIRRORVIEW | RP_ENVVIEW);
    assert_eq!(TF_IMAGE, TF_FONT);
    assert_eq!(block_size(128), 128);
}

#[test]
fn public_structs_zero() {
    let globals = RefGlobalsT::ZERO;
    assert_eq!(globals.mirrorTextures.len(), MAX_MIRRORS);
    assert_eq!(globals.skyboxTextures.len(), 6);
    let g = GlconfigT::ZERO;
    assert_eq!(g.extension.len(), GL_EXTCOUNT);
    let s = GlstateT::ZERO;
    assert_eq!(s.genSTEnabled.len(), MAX_TEXTURE_UNITS);
    let c = RendererCvars::ALL_NULL;
    assert!(c.gl_overbright.is_null() && c.r_bump.is_null() && c.vid_mode.is_null());
}
