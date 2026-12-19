//! Внешний smoke: сборка заголовка `.spr` так, как это делает загрузчик,
//! и чтение полей кадра/группы/интервала.

use std::mem::size_of;
use w2_b010::{
    angletype_t, drawtype_t, facetype_t, frametype_t, synctype_t, IDSPRITEHEADER,
    SPRITE_VERSION,
};

#[test]
fn sprite_header_smoke() {
    let mut h = w2_b010::dsprite_t::default();
    h.ident = IDSPRITEHEADER;
    h.version = SPRITE_VERSION;
    h.type_ = angletype_t::SPR_FWD_PARALLEL;
    h.texFormat = drawtype_t::SPR_ADDITIVE;
    h.boundingradius = 64;
    h.bounds = [-32, 32];
    h.numframes = 3;
    h.facetype = facetype_t::SPR_CULL_NONE;
    h.synctype = synctype_t::ST_RAND;

    assert_eq!(h.ident.to_le_bytes(), *b"IDSP");
    assert_eq!(h.version, 2);
    assert_eq!(h.type_.as_c_int(), 2);
    assert_eq!(h.texFormat.as_c_int(), 1);
    assert_eq!(h.bounds, [-32, 32]);
    assert_eq!(h.facetype, facetype_t::SPR_CULL_NONE);
    assert_eq!(h.synctype, synctype_t::ST_RAND);
    assert_eq!(size_of::<w2_b010::dsprite_t>(), 40);
}

#[test]
fn frame_records_smoke() {
    let frame = w2_b010::dspriteframe_t {
        origin: [1, -2],
        width: 16,
        height: 24,
    };
    assert_eq!(frame.width * frame.height, 384);

    let group = w2_b010::dspritegroup_t { numframes: 4 };
    let interval = w2_b010::dspriteinterval_t { interval: 0.25 };
    let kind = w2_b010::dframetype_t {
        type_: frametype_t::FRAME_GROUP,
    };
    assert_eq!(group.numframes, 4);
    assert_eq!(interval.interval, 0.25);
    assert_eq!(kind.type_, frametype_t::FRAME_GROUP);
    // Плоские C-константы того же значения.
    assert_eq!(w2_b010::FRAME_GROUP, kind.type_);
    assert_eq!(w2_b010::SPR_ADDITIVE.as_c_int(), 1);
}
