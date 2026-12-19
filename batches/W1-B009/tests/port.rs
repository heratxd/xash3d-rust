use std::mem::{align_of, offset_of, size_of};
use w1_b009::{color24, dlight_s, dlight_t, qboolean, Vec3, FALSE, TRUE};

#[test]
fn values_and_order() {
    let d = dlight_t {
        origin: Vec3 { x: 1.0, y: 2.0, z: 3.0 },
        radius: 128.0,
        color: color24 { r: 255, g: 128, b: 0 },
        die: 10.0,
        decay: 5.0,
        minlight: 0.25,
        key: 42,
        dark: TRUE,
    };
    assert_eq!(d.origin, Vec3 { x: 1.0, y: 2.0, z: 3.0 });
    assert_eq!(d.radius, 128.0);
    assert_eq!(d.color, color24 { r: 255, g: 128, b: 0 });
    assert_eq!(d.die, 10.0);
    assert_eq!(d.decay, 5.0);
    assert_eq!(d.minlight, 0.25);
    assert_eq!(d.key, 42);
    assert_eq!(d.dark, qboolean::True);
    assert!(bool::from(d.dark));
}

#[test]
fn offsets_match_c() {
    assert_eq!(offset_of!(dlight_t, origin), 0);
    assert_eq!(offset_of!(dlight_t, radius), 12);
    assert_eq!(offset_of!(dlight_t, color), 16);
    // 1 байт padding после color24 (3 байта) перед f32 die.
    assert_eq!(offset_of!(dlight_t, die), 20);
    assert_eq!(offset_of!(dlight_t, decay), 24);
    assert_eq!(offset_of!(dlight_t, minlight), 28);
    assert_eq!(offset_of!(dlight_t, key), 32);
    assert_eq!(offset_of!(dlight_t, dark), 36);
}

#[test]
fn layout_matches_c() {
    assert_eq!(size_of::<Vec3>(), 12);
    assert_eq!(size_of::<color24>(), 3);
    assert_eq!(align_of::<color24>(), 1);
    assert_eq!(size_of::<qboolean>(), 4);
    assert_eq!(size_of::<dlight_t>(), 40);
    assert_eq!(align_of::<dlight_t>(), 4);
    assert_eq!(size_of::<dlight_s>(), size_of::<dlight_t>());
}

#[test]
fn defaults_are_zero() {
    let d = dlight_t::default();
    assert_eq!(
        d,
        dlight_t {
            origin: Vec3::default(),
            radius: 0.0,
            color: color24::default(),
            die: 0.0,
            decay: 0.0,
            minlight: 0.0,
            key: 0,
            dark: FALSE,
        }
    );
    assert_eq!(d.dark, qboolean::False);
    assert_eq!(qboolean::False as i32, 0);
    assert_eq!(qboolean::True as i32, 1);
    assert_eq!(qboolean::from(true), TRUE);
    assert_eq!(qboolean::from(false), FALSE);
}

#[test]
fn copy_and_mutation() {
    let mut d = dlight_t::default();
    let c = d;
    d.origin.x = 9.0;
    d.color.g = 7;
    d.dark = TRUE;
    assert_eq!(c.origin.x, 0.0);
    assert_eq!(c.color.g, 0);
    assert_eq!(c.dark, FALSE);
    assert_eq!(d.origin.x, 9.0);
    assert_eq!(d.color.g, 7);
    assert_eq!(d.dark, TRUE);
    // dlight_s и dlight_t — один тип.
    let e: dlight_s = d;
    assert_eq!(e, d);
}

#[test]
fn vec3_from_array() {
    // DEDUP wave1: canonical xtypes Vec3 has no `new`/`From<[f32;3]>`
    // (orphan rule); former conversion assertions rewritten as literals.
    let v = Vec3 { x: 4.0, y: 5.0, z: 6.0 };
    assert_eq!(v, Vec3 { x: 4.0, y: 5.0, z: 6.0 });
    assert_eq!([v.x, v.y, v.z], [4.0, 5.0, 6.0]);
}
