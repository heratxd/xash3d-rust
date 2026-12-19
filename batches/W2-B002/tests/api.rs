use std::mem::{offset_of, size_of};
use std::os::raw::{c_int, c_short, c_void};
use std::ptr;
use w2_b002::*;

#[test]
fn constants_and_scalar_aliases() {
    assert_eq!(MAX_ENT_LEAFS, 48);
    // C: enum { false, true } qboolean — 4 байта, FALSE=0, TRUE=1
    assert_eq!(size_of::<qboolean>(), 4);
    assert_eq!(FALSE as c_int, 0);
    assert_eq!(TRUE as c_int, 1);
    assert_eq!(qboolean::False, FALSE);
    assert_eq!(qboolean::True, TRUE);
    assert_eq!(bool::from(TRUE), true);
    assert_eq!(bool::from(FALSE), false);
    assert_eq!(qboolean::from(true), TRUE);
    assert_eq!(qboolean::from(false), FALSE);
    assert_eq!(qboolean::default(), FALSE);

    let _b: byte = 0u8;
    let _t: vec_t = 0.0f32;
    let _s: string_t = 0 as c_int;
    assert_eq!(size_of::<string_t>(), 4);
    assert_eq!(size_of::<byte>(), 1);
    assert_eq!(size_of::<vec_t>(), 4);
}

#[test]
fn vec3_alias() {
    assert_eq!(size_of::<Vec3>(), 12);
    let v: vec3_t = Vec3::new(1.0, 2.0, 3.0);
    assert_eq!((v.x, v.y, v.z), (1.0, 2.0, 3.0));
    assert_eq!(Vec3::default(), Vec3::new(0.0, 0.0, 0.0));
}

#[test]
fn typedef_aliases_coincide() {
    // C: typedef struct link_s link_t; typedef struct edict_s edict_t;
    let _l: link_t = link_s::default();
    let _e: edict_t = edict_s::default();
    let l: link_t = _l;
    assert!(l.prev.is_null() && l.next.is_null());
}

#[test]
fn default_edict_is_zeroed() {
    let e = edict_t::default();
    assert_eq!(e.free, FALSE);
    assert_eq!(e.serialnumber, 0);
    assert!(e.area.prev.is_null() && e.area.next.is_null());
    assert_eq!(e.headnode, 0);
    assert_eq!(e.num_leafs, 0);
    assert_eq!(e.leafnums.len(), MAX_ENT_LEAFS);
    assert!(e.leafnums.iter().all(|&x| x == 0 as c_short));
    assert_eq!(e.freetime, 0.0);
    assert!(e.pvPrivateData.is_null());
    // entvars_t внутри — тоже zeroed
    assert_eq!(e.v.classname, 0);
    assert_eq!(e.v.origin, Vec3::default());
    assert_eq!(e.v.health, 0.0);
    assert!(e.v.chain.is_null());
    assert!(e.v.dmg_inflictor.is_null());
    assert!(e.v.enemy.is_null());
    assert!(e.v.aiment.is_null());
    assert!(e.v.owner.is_null());
    assert!(e.v.groundentity.is_null());
    assert!(e.v.pContainingEntity.is_null());
    assert!(e.v.euser1.is_null() && e.v.euser4.is_null());
    assert_eq!(e.v.controller, [0u8; 4]);
    assert_eq!(e.v.blending, [0u8; 2]);
}

#[test]
fn assign_and_link_edicts() {
    let mut a = edict_t::default();
    let mut b = edict_t::default();

    a.free = TRUE;
    a.serialnumber = 42;
    a.headnode = -1;
    a.num_leafs = 2;
    a.leafnums[0] = 7;
    a.leafnums[MAX_ENT_LEAFS - 1] = -3;
    a.freetime = 12.5;
    let mut payload: u8 = 99;
    a.pvPrivateData = (&mut payload as *mut u8) as *mut c_void;

    // link_t: prev/next — указатели на link_s (prev/next самой области)
    let mut area_link = link_t::default();
    a.area.prev = ptr::null_mut();
    a.area.next = &mut area_link;

    // entvars_t: alias-типы и указатели
    a.v.classname = 3 as string_t;
    a.v.origin = Vec3::new(1.0, 2.0, 3.0);
    a.v.health = 100.0;
    a.v.controller = [10, 20, 30, 40];
    a.v.blending = [1, 2];
    a.v.chain = &mut b as *mut edict_t;
    a.v.owner = &mut b as *mut edict_t;
    a.v.euser3 = &mut b as *mut edict_t;

    assert_eq!(a.free, TRUE);
    assert!(bool::from(a.free));
    assert_eq!(a.serialnumber, 42);
    assert_eq!(a.headnode, -1);
    assert_eq!(a.num_leafs, 2);
    assert_eq!(a.leafnums[0], 7);
    assert_eq!(a.leafnums[MAX_ENT_LEAFS - 1], -3);
    assert_eq!(a.freetime, 12.5);
    assert!(!a.pvPrivateData.is_null());
    assert!(a.area.next == (&mut area_link as *mut link_t));
    assert_eq!(a.v.classname, 3);
    assert_eq!((a.v.origin.x, a.v.origin.y, a.v.origin.z), (1.0, 2.0, 3.0));
    assert_eq!(a.v.health, 100.0);
    assert_eq!(a.v.controller, [10, 20, 30, 40]);
    assert!(a.v.chain == (&mut b as *mut edict_t));
    assert!(a.v.euser3 == (&mut b as *mut edict_t));

    // SAFETY in test: pvPrivateData указывает на живой payload выше.
    unsafe {
        assert_eq!(*(a.pvPrivateData as *const u8), 99);
    }
    let _ = b.v;
}

#[test]
fn sizes_relationships_portable() {
    assert_eq!(size_of::<link_t>(), 2 * size_of::<*mut link_s>());
    assert_eq!(size_of::<*mut edict_t>(), size_of::<usize>());
    assert_eq!(size_of::<LeafnumsArray>(), MAX_ENT_LEAFS * size_of::<c_short>());
    // edict_s заканчивается полем v: размер >= offset(v) + sizeof(entvars_t),
    // с точностью до хвостового padding’a под alignof(edict_t).
    assert!(size_of::<edict_t>() >= offset_of!(edict_t, v) + size_of::<entvars_t>());
    assert_eq!(align_of::<edict_t>(), align_of::<usize>());
    assert_eq!(align_of::<entvars_t>(), align_of::<usize>());
}

// helper только для portable-проверки размера leafnums
type LeafnumsArray = [c_short; MAX_ENT_LEAFS];

#[cfg(target_pointer_width = "64")]
#[test]
fn layout_64_matches_c() {
    // Эталон снят с настоящих заголовков (cc, offsetof/sizeof):
    //   sizeof(entvars_t)=720, sizeof(edict_t)=864, sizeof(link_t)=16.
    assert_eq!(size_of::<entvars_t>(), 720);
    assert_eq!(size_of::<edict_t>(), 864);
    assert_eq!(size_of::<link_t>(), 16);
    assert_eq!(size_of::<qboolean>(), 4);
    assert_eq!(size_of::<string_t>(), 4);
    assert_eq!(size_of::<vec3_t>(), 12);

    assert_eq!(offset_of!(link_t, prev), 0);
    assert_eq!(offset_of!(link_t, next), 8);

    assert_eq!(offset_of!(edict_t, free), 0);
    assert_eq!(offset_of!(edict_t, serialnumber), 4);
    assert_eq!(offset_of!(edict_t, area), 8);
    assert_eq!(offset_of!(edict_t, headnode), 24);
    assert_eq!(offset_of!(edict_t, num_leafs), 28);
    assert_eq!(offset_of!(edict_t, leafnums), 32);
    assert_eq!(offset_of!(edict_t, freetime), 128);
    assert_eq!(offset_of!(edict_t, pvPrivateData), 136);
    assert_eq!(offset_of!(edict_t, v), 144);

    assert_eq!(offset_of!(entvars_t, classname), 0);
    assert_eq!(offset_of!(entvars_t, origin), 8);
    assert_eq!(offset_of!(entvars_t, clbasevelocity), 56);
    assert_eq!(offset_of!(entvars_t, v_angle), 116);
    assert_eq!(offset_of!(entvars_t, startpos), 140);
    assert_eq!(offset_of!(entvars_t, impacttime), 152);
    assert_eq!(offset_of!(entvars_t, fixangle), 160);
    assert_eq!(offset_of!(entvars_t, modelindex), 180);
    assert_eq!(offset_of!(entvars_t, model), 184);
    assert_eq!(offset_of!(entvars_t, absmin), 196);
    assert_eq!(offset_of!(entvars_t, size), 244);
    assert_eq!(offset_of!(entvars_t, ltime), 256);
    assert_eq!(offset_of!(entvars_t, movetype), 264);
    assert_eq!(offset_of!(entvars_t, skin), 272);
    assert_eq!(offset_of!(entvars_t, gravity), 284);
    assert_eq!(offset_of!(entvars_t, light_level), 292);
    assert_eq!(offset_of!(entvars_t, frame), 304);
    assert_eq!(offset_of!(entvars_t, controller), 316);
    assert_eq!(offset_of!(entvars_t, blending), 320);
    assert_eq!(offset_of!(entvars_t, scale), 324);
    assert_eq!(offset_of!(entvars_t, rendermode), 328);
    assert_eq!(offset_of!(entvars_t, rendercolor), 336);
    assert_eq!(offset_of!(entvars_t, health), 352);
    assert_eq!(offset_of!(entvars_t, weapons), 360);
    assert_eq!(offset_of!(entvars_t, deadflag), 368);
    assert_eq!(offset_of!(entvars_t, view_ofs), 372);
    assert_eq!(offset_of!(entvars_t, button), 384);
    assert_eq!(offset_of!(entvars_t, chain), 392);
    assert_eq!(offset_of!(entvars_t, groundentity), 432);
    assert_eq!(offset_of!(entvars_t, spawnflags), 440);
    assert_eq!(offset_of!(entvars_t, colormap), 448);
    assert_eq!(offset_of!(entvars_t, max_health), 456);
    assert_eq!(offset_of!(entvars_t, waterlevel), 472);
    assert_eq!(offset_of!(entvars_t, target), 480);
    assert_eq!(offset_of!(entvars_t, dmg_take), 496);
    assert_eq!(offset_of!(entvars_t, noise), 512);
    assert_eq!(offset_of!(entvars_t, speed), 528);
    assert_eq!(offset_of!(entvars_t, pContainingEntity), 544);
    assert_eq!(offset_of!(entvars_t, playerclass), 552);
    assert_eq!(offset_of!(entvars_t, maxspeed), 556);
    assert_eq!(offset_of!(entvars_t, fov), 560);
    assert_eq!(offset_of!(entvars_t, weaponanim), 564);
    assert_eq!(offset_of!(entvars_t, pushmsec), 568);
    assert_eq!(offset_of!(entvars_t, flFallVelocity), 592);
    assert_eq!(offset_of!(entvars_t, gamestate), 596);
    assert_eq!(offset_of!(entvars_t, groupinfo), 604);
    assert_eq!(offset_of!(entvars_t, iuser1), 608);
    assert_eq!(offset_of!(entvars_t, fuser1), 624);
    assert_eq!(offset_of!(entvars_t, vuser1), 640);
    assert_eq!(offset_of!(entvars_t, euser1), 688);
    assert_eq!(offset_of!(entvars_t, euser4), 712);
}
