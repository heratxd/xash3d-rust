//! Внешние тесты порта `pm_local.h`: layout dedup-типов, typedef `pfnIgnore`
//! и нейтральные дефолты всех 9 функций (REALIZATION, без паник).

use std::ffi::c_void;
use std::mem::{offset_of, size_of};

use w1_b045::*;

const V0: vec3_t = [0.0; 3];

fn null<T>() -> *mut T {
    std::ptr::null_mut()
}

#[test]
fn base_types_layout() {
    assert_eq!(size_of::<vec_t>(), 4);
    assert_eq!(size_of::<vec3_t>(), 12);
    assert_eq!(size_of::<qboolean>(), 4);
    assert_eq!(qboolean::False as i32, 0);
    assert_eq!(qboolean::True as i32, 1);
    assert_eq!(bool::from(qboolean::True), true);
    assert_eq!(bool::from(qboolean::False), false);
    assert_eq!(qboolean::from(true), qboolean::True);
    assert_eq!(qboolean::default(), qboolean::False);
}

#[test]
fn pmplane_layout() {
    assert_eq!(size_of::<pmplane_t>(), 16);
    assert_eq!(offset_of!(pmplane_t, normal), 0);
    assert_eq!(offset_of!(pmplane_t, dist), 12);
    let p = pmplane_t {
        normal: [1.0, 2.0, 3.0],
        dist: 4.5,
    };
    assert_eq!(p.normal, [1.0, 2.0, 3.0]);
    assert_eq!(p.dist, 4.5);
    assert_eq!(pmplane_t::default(), pmplane_t { normal: V0, dist: 0.0 });
}

#[test]
fn pmtrace_layout() {
    // 4×qboolean(4) + fraction(4) + endpos(12) + plane(16) + ent(4) + deltavelocity(12) + hitgroup(4) = 68
    assert_eq!(size_of::<pmtrace_t>(), 68);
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
}

#[test]
fn pmtrace_roundtrip_and_default() {
    let t = pmtrace_t {
        allsolid: qboolean::True,
        startsolid: qboolean::False,
        inopen: qboolean::True,
        inwater: qboolean::False,
        fraction: 0.25,
        endpos: [10.0, 20.0, 30.0],
        plane: pmplane_t { normal: [0.0, 0.0, 1.0], dist: -5.0 },
        ent: 42,
        deltavelocity: [1.0, 2.0, 3.0],
        hitgroup: 2,
    };
    assert_eq!(t.allsolid, qboolean::True);
    assert_eq!(t.fraction, 0.25);
    assert_eq!(t.endpos, [10.0, 20.0, 30.0]);
    assert_eq!(t.plane.dist, -5.0);
    assert_eq!(t.ent, 42);
    assert_eq!(t.hitgroup, 2);
    let d = pmtrace_t::default();
    assert_eq!(d.allsolid, qboolean::False);
    assert_eq!(d.fraction, 0.0);
    assert_eq!(d.endpos, V0);
    assert_eq!(d.ent, 0);
}

#[test]
fn opaque_types_zero_size_and_aliases() {
    macro_rules! check {
        ($t:ty, $alias:ty) => {{
            assert_eq!(size_of::<$t>(), 0);
            // алиас *_s — тот же тип
            let _: $alias = <$t>::default();
            let _: $t = <$alias>::default();
        }};
    }
    check!(physent_t, physent_s);
    check!(playermove_t, playermove_s);
    check!(hull_t, hull_s);
    check!(msurface_t, msurface_s);
    check!(model_t, model_s);
    check!(mnode_t, mnode_s);
    // pmtrace_s — алиас pmtrace_t
    let _: pmtrace_s = pmtrace_t::default();
    let _: pmtrace_t = pmtrace_s::default();
    // указатели на opaque сравнимы/конвертируемы между собой по типу
    let pe: *mut physent_t = null();
    let p: *const c_void = pe.cast();
    assert!(p.is_null());
}

#[test]
fn pfnignore_shape() {
    // Option<fn ptr> — размер одного указателя, None ≡ NULL
    assert_eq!(size_of::<pfnIgnore>(), size_of::<*const c_void>());
    unsafe extern "C" fn accept(_pe: *mut physent_t) -> std::ffi::c_int {
        7
    }
    let f: pfnIgnore = Some(accept);
    assert!(f.is_some());
    let none: pfnIgnore = None;
    assert!(none.is_none());
    let v = unsafe { f.unwrap()(null()) };
    assert_eq!(v, 7);
}

// ---- REALIZATION: нейтральные дефолты всех 9 функций (без паник) ----

#[test]
fn neutral_pmove_init() {
    Pmove_Init();
}

#[test]
fn neutral_pm_init_box_hull() {
    PM_InitBoxHull();
}

#[test]
fn neutral_pm_hull_for_bsp_is_null() {
    assert!(PM_HullForBsp(null(), null(), null()).is_null());
}

#[test]
fn neutral_pm_player_trace_ext_no_hit() {
    let t = PM_PlayerTraceExt(null(), V0, [1.0, 2.0, 3.0], 0, 0, null(), -1, None);
    assert_eq!(t.fraction, 1.0);
    assert_eq!(t.endpos, [1.0, 2.0, 3.0]);
    assert_eq!(t.ent, -1);
    assert_eq!(t.allsolid, qboolean::False);
    assert_eq!(t.startsolid, qboolean::False);
    assert_eq!(t.inopen, qboolean::False);
    assert_eq!(t.inwater, qboolean::False);
    assert_eq!(t.plane, pmplane_t::default());
    assert_eq!(t.deltavelocity, V0);
    assert_eq!(t.hitgroup, 0);
}

#[test]
fn neutral_pm_test_player_position_none() {
    assert_eq!(PM_TestPlayerPosition(null(), V0, null(), None), -1);
}

#[test]
fn neutral_pm_hull_point_contents_none() {
    // 0 == CONTENTS_NONE
    assert_eq!(PM_HullPointContents(null(), 0, V0), 0);
}

#[test]
fn neutral_pm_trace_texture_is_null() {
    assert!(PM_TraceTexture(null(), V0, V0).is_null());
}

#[test]
fn neutral_pm_recursive_surf_check_is_null() {
    assert!(PM_RecursiveSurfCheck(null(), null(), V0, V0).is_null());
}

#[test]
fn neutral_pm_trace_surface_is_null() {
    assert!(PM_TraceSurface(null(), V0, V0).is_null());
}
