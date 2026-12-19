use w1_b039::*;

// Размеры/оффсеты сверены с компиляцией C-версии progdefs.h (Linux/x86_64):
// globalvars_t = 192, entvars_t = 720, align 8 у обеих.

#[test]
fn dep_type_sizes() {
    assert_eq!(core::mem::size_of::<byte>(), 1);
    assert_eq!(core::mem::size_of::<vec_t>(), 4);
    assert_eq!(core::mem::size_of::<string_t>(), 4);
    assert_eq!(core::mem::size_of::<vec3_t>(), 12);
    assert_eq!(core::mem::size_of::<Vec3>(), 12);
    assert_eq!(core::mem::align_of::<Vec3>(), 4);
    let v = Vec3::new(1.0, 2.0, 3.0);
    assert_eq!((v.x, v.y, v.z), (1.0, 2.0, 3.0));
    assert_eq!(Vec3::default(), Vec3::new(0.0, 0.0, 0.0));
}

#[cfg(target_pointer_width = "64")]
#[test]
fn struct_sizes_match_c() {
    assert_eq!(core::mem::size_of::<globalvars_t>(), 192);
    assert_eq!(core::mem::align_of::<globalvars_t>(), 8);
    assert_eq!(core::mem::size_of::<entvars_t>(), 720);
    assert_eq!(core::mem::align_of::<entvars_t>(), 8);
    // entvars_s — тот же тип, что entvars_t
    assert_eq!(core::mem::size_of::<entvars_s>(), 720);
}

#[cfg(target_pointer_width = "64")]
#[test]
fn globalvars_offsets_match_c() {
    use core::mem::offset_of;
    assert_eq!(offset_of!(globalvars_t, time), 0);
    assert_eq!(offset_of!(globalvars_t, mapname), 12);
    assert_eq!(offset_of!(globalvars_t, v_forward), 40);
    assert_eq!(offset_of!(globalvars_t, trace_endpos), 88);
    assert_eq!(offset_of!(globalvars_t, trace_plane_dist), 112);
    // padding 116..120 перед указателем (align 8)
    assert_eq!(offset_of!(globalvars_t, trace_ent), 120);
    assert_eq!(offset_of!(globalvars_t, trace_inopen), 128);
    assert_eq!(offset_of!(globalvars_t, maxEntities), 156);
    assert_eq!(offset_of!(globalvars_t, pStringBase), 160);
    assert_eq!(offset_of!(globalvars_t, pSaveData), 168);
    assert_eq!(offset_of!(globalvars_t, vecLandmarkOffset), 176);
}

#[cfg(target_pointer_width = "64")]
#[test]
fn entvars_offsets_match_c() {
    use core::mem::offset_of;
    assert_eq!(offset_of!(entvars_t, classname), 0);
    assert_eq!(offset_of!(entvars_t, origin), 8);
    assert_eq!(offset_of!(entvars_t, v_angle), 116);
    assert_eq!(offset_of!(entvars_t, modelindex), 180);
    assert_eq!(offset_of!(entvars_t, absmin), 196);
    assert_eq!(offset_of!(entvars_t, size), 244);
    assert_eq!(offset_of!(entvars_t, controller), 316);
    assert_eq!(offset_of!(entvars_t, blending), 320);
    // padding 322..324 перед float scale
    assert_eq!(offset_of!(entvars_t, scale), 324);
    assert_eq!(offset_of!(entvars_t, rendercolor), 336);
    assert_eq!(offset_of!(entvars_t, view_ofs), 372);
    assert_eq!(offset_of!(entvars_t, impulse), 388);
    // padding 392..392 нет: button/impulse кончаются ровно на 392, chain align 8
    assert_eq!(offset_of!(entvars_t, chain), 392);
    assert_eq!(offset_of!(entvars_t, groundentity), 432);
    assert_eq!(offset_of!(entvars_t, spawnflags), 440);
    assert_eq!(offset_of!(entvars_t, target), 480);
    // padding 540..544 перед указателем pContainingEntity
    assert_eq!(offset_of!(entvars_t, pContainingEntity), 544);
    assert_eq!(offset_of!(entvars_t, playerclass), 552);
    assert_eq!(offset_of!(entvars_t, flFallVelocity), 592);
    assert_eq!(offset_of!(entvars_t, gamestate), 596);
    assert_eq!(offset_of!(entvars_t, iuser1), 608);
    assert_eq!(offset_of!(entvars_t, fuser1), 624);
    assert_eq!(offset_of!(entvars_t, vuser1), 640);
    assert_eq!(offset_of!(entvars_t, euser1), 688);
    assert_eq!(offset_of!(entvars_t, euser4), 712);
}

#[test]
fn globalvars_default_smoke() {
    let g = globalvars_t::default();
    assert_eq!(g.time, 0.0);
    assert_eq!(g.frametime, 0.0);
    assert_eq!(g.mapname, 0);
    assert_eq!(g.startspot, 0);
    assert_eq!(g.v_forward, Vec3::default());
    assert_eq!(g.trace_fraction, 0.0);
    assert!(g.trace_ent.is_null());
    assert_eq!(g.trace_hitgroup, 0);
    assert_eq!(g.changelevel, 0);
    assert_eq!(g.maxClients, 0);
    assert_eq!(g.maxEntities, 0);
    assert!(g.pStringBase.is_null());
    assert!(g.pSaveData.is_null());
    assert_eq!(g.vecLandmarkOffset, Vec3::default());
}

#[test]
fn entvars_default_smoke() {
    let e = entvars_t::default();
    assert_eq!(e.classname, 0);
    assert_eq!(e.globalname, 0);
    assert_eq!(e.origin, Vec3::default());
    assert_eq!(e.fixangle, 0);
    assert_eq!(e.modelindex, 0);
    assert_eq!(e.model, 0);
    assert_eq!(e.controller, [0; 4]);
    assert_eq!(e.blending, [0; 2]);
    assert_eq!(e.health, 0.0);
    assert!(e.chain.is_null());
    assert!(e.dmg_inflictor.is_null());
    assert!(e.enemy.is_null());
    assert!(e.aiment.is_null());
    assert!(e.owner.is_null());
    assert!(e.groundentity.is_null());
    assert!(e.pContainingEntity.is_null());
    assert_eq!(e.waterlevel, 0);
    assert_eq!(e.target, 0);
    assert_eq!(e.noise3, 0);
    assert_eq!(e.flFallVelocity, 0.0);
    assert_eq!(e.iuser4, 0);
    assert_eq!(e.fuser4, 0.0);
    assert_eq!(e.vuser4, Vec3::default());
    assert!(e.euser1.is_null());
    assert!(e.euser4.is_null());
}

#[test]
fn entvars_mutation_smoke() {
    let mut e = entvars_t::default();
    e.classname = 42;
    e.origin = Vec3::new(1.5, -2.5, 3.5);
    e.controller[2] = 200;
    e.blending[1] = 7;
    e.health = 100.0;
    e.iuser1 = -9;
    e.fuser2 = 0.25;
    e.vuser3 = Vec3::new(9.0, 8.0, 7.0);
    assert_eq!(e.classname, 42);
    assert_eq!(e.origin.y, -2.5);
    assert_eq!(e.controller, [0, 0, 200, 0]);
    assert_eq!(e.blending, [0, 7]);
    assert_eq!(e.health, 100.0);
    assert_eq!(e.iuser1, -9);
    assert_eq!(e.fuser2, 0.25);
    assert_eq!(e.vuser3.z, 7.0);

    let mut g = globalvars_t::default();
    g.time = 12.5;
    g.maxClients = 32;
    g.trace_ent = core::ptr::null_mut();
    assert_eq!(g.time, 12.5);
    assert_eq!(g.maxClients, 32);
    assert!(g.trace_ent.is_null());
}
