use std::mem::{align_of, offset_of, size_of};
use w1_b022::*;

#[test]
fn vec3_layout_and_new() {
    assert_eq!(size_of::<Vec3>(), 12);
    assert_eq!(align_of::<Vec3>(), 4);
    assert_eq!(offset_of!(Vec3, x), 0);
    assert_eq!(offset_of!(Vec3, y), 4);
    assert_eq!(offset_of!(Vec3, z), 8);
    let v = Vec3::new(1.5, -2.5, 3.5);
    assert_eq!((v.x, v.y, v.z), (1.5, -2.5, 3.5));
    let a: vec3_t = v;
    assert_eq!(a, v);
    assert_eq!(Vec3::default(), Vec3::new(0.0, 0.0, 0.0));
}

#[test]
fn qboolean_values_and_size() {
    // C enum / C++ int: 4 байта, false=0, true=1.
    assert_eq!(size_of::<qboolean>(), 4);
    assert_eq!(FALSE as i32, 0);
    assert_eq!(TRUE as i32, 1);
    assert_eq!(qboolean::default(), FALSE);
    assert_eq!(qboolean::from(true), TRUE);
    assert_eq!(bool::from(FALSE), false);
    assert_eq!(bool::from(TRUE), true);
}

#[test]
fn pmplane_layout() {
    assert_eq!(size_of::<pmplane_t>(), 16);
    assert_eq!(align_of::<pmplane_t>(), 4);
    assert_eq!(offset_of!(pmplane_t, normal), 0);
    assert_eq!(offset_of!(pmplane_t, dist), 12);
}

#[test]
fn pmtrace_layout() {
    assert_eq!(size_of::<pmtrace_t>(), 68);
    assert_eq!(align_of::<pmtrace_t>(), 4);
    assert_eq!(offset_of!(pmtrace_t, allsolid), 0);
    assert_eq!(offset_of!(pmtrace_t, startsolid), 4);
    assert_eq!(offset_of!(pmtrace_t, inopen), 8);
    assert_eq!(offset_of!(pmtrace_t, inwater), 12);
    assert_eq!(offset_of!(pmtrace_t, fraction), 16);
    assert_eq!(offset_of!(pmtrace_t, endpos), 20);
    assert_eq!(offset_of!(pmtrace_t, plane), 32);
    assert_eq!(offset_of!(pmtrace_t, ent), 48);
    assert_eq!(offset_of!(pmtrace_t, deltavelocity), 52);
    assert_eq!(offset_of!(pmtrace_t, hitgroup), 64);
    // tag-алиас — тот же тип
    assert_eq!(size_of::<pmtrace_s>(), size_of::<pmtrace_t>());
}

#[test]
fn default_is_zeroed() {
    let tr = pmtrace_t::default();
    assert_eq!(tr.allsolid, FALSE);
    assert_eq!(tr.startsolid, FALSE);
    assert_eq!(tr.inopen, FALSE);
    assert_eq!(tr.inwater, FALSE);
    assert_eq!(tr.fraction, 0.0);
    assert_eq!(tr.endpos, Vec3::default());
    assert_eq!(tr.plane, pmplane_t::default());
    assert_eq!(tr.plane.normal, Vec3::default());
    assert_eq!(tr.plane.dist, 0.0);
    assert_eq!(tr.ent, 0);
    assert_eq!(tr.deltavelocity, Vec3::default());
    assert_eq!(tr.hitgroup, 0);

    let by_tag: pmtrace_s = tr;
    assert_eq!(by_tag, tr);
}

#[test]
fn field_roundtrip() {
    let mut tr = pmtrace_t::default();
    tr.allsolid = TRUE;
    tr.inwater = qboolean::True;
    tr.fraction = 0.5;
    tr.endpos = Vec3::new(10.0, 20.0, 30.0);
    tr.plane.normal = Vec3::new(0.0, 1.0, 0.0);
    tr.plane.dist = -3.25;
    tr.ent = 7;
    tr.deltavelocity = Vec3::new(1.0, 2.0, 3.0);
    tr.hitgroup = 2;

    assert_eq!(tr.allsolid, TRUE);
    assert!(bool::from(tr.inwater));
    assert_eq!(tr.fraction, 0.5);
    assert_eq!(tr.endpos.z, 30.0);
    assert_eq!(tr.plane.normal.y, 1.0);
    assert_eq!(tr.plane.dist, -3.25);
    assert_eq!(tr.ent, 7);
    assert_eq!(tr.deltavelocity, Vec3::new(1.0, 2.0, 3.0));
    assert_eq!(tr.hitgroup, 2);
}
