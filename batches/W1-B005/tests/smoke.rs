use std::mem::size_of;
use w1_b005::*;

#[test]
fn smoke_sizes_and_defaults() {
    assert_eq!(size_of::<model_t>(), 544);
    assert_eq!(size_of::<msurface_t>(), 128);
    assert_eq!(size_of::<player_info_t>(), 600);
    assert_eq!(ZISCALE, 32768.0);
    assert_eq!(modtype_t::mod_bad as i32, -1);
    let m = model_t::default();
    assert!(m.planes.is_null());
    assert_eq!(m.type_, modtype_t::mod_brush);
    let p = player_info_t::default();
    assert_eq!(p.customdata.resource.type_, resourcetype_t::t_sound);
}
