use w1_b021::{particle_s, particle_t, ptype_t, Vec3};

#[test]
fn public_api_smoke() {
    let p: particle_t = particle_s::default();
    assert_eq!(p.r#type, ptype_t::pt_static);
    assert_eq!(ptype_t::pt_tracer as i32, 11);
    assert_eq!(ptype_t::pt_clientcustom as i32, 10);
    assert_eq!(p.org, Vec3::new(0.0, 0.0, 0.0));
    assert!(p.next.is_null());
    assert!(p.deathfunc.is_none() && p.callback.is_none());
}

#[cfg(target_pointer_width = "64")]
#[test]
fn public_layout_64bit() {
    assert_eq!(std::mem::size_of::<particle_s>(), 72);
    assert_eq!(std::mem::size_of::<ptype_t>(), 4);
    assert_eq!(std::mem::offset_of!(particle_s, context), 64);
}

#[cfg(target_pointer_width = "32")]
#[test]
fn public_layout_32bit() {
    assert_eq!(std::mem::size_of::<particle_s>(), 56);
    assert_eq!(std::mem::size_of::<ptype_t>(), 4);
    assert_eq!(std::mem::offset_of!(particle_s, context), 52);
}
