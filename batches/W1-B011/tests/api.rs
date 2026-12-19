use w1_b011::*;
use std::mem::{align_of, offset_of, size_of};

#[test]
fn constants_match_c() {
    assert_eq!(ENTITY_NORMAL, 1);
    assert_eq!(ENTITY_BEAM, 2);
    assert_eq!(MAX_PHYSINFO_STRING, 256);
    assert_eq!(FALSE, qboolean::False);
    assert_eq!(TRUE, qboolean::True);
    assert_eq!(qboolean::False as i32, 0);
    assert_eq!(qboolean::True as i32, 1);
    assert_eq!(bool::from(FALSE), false);
    assert_eq!(qboolean::from(true), TRUE);
}

#[test]
fn dep_type_sizes_match_c() {
    // Сверено с компилятором C по реальным заголовкам (x86_64 Linux).
    assert_eq!(size_of::<byte>(), 1);
    assert_eq!(size_of::<vec_t>(), 4);
    assert_eq!(size_of::<Vec3>(), 12);
    assert_eq!(align_of::<Vec3>(), 4);
    assert_eq!(size_of::<vec3_t>(), 12);
    assert_eq!(size_of::<qboolean>(), 4);
    assert_eq!(size_of::<color24>(), 3);
    assert_eq!(align_of::<color24>(), 1);
    assert_eq!(size_of::<weapon_data_t>(), 88);
    assert_eq!(align_of::<weapon_data_t>(), 4);
}

#[test]
fn entity_state_layout_matches_c() {
    assert_eq!(size_of::<entity_state_t>(), 340);
    assert_eq!(align_of::<entity_state_t>(), 4);
    assert_eq!(offset_of!(entity_state_t, entityType), 0);
    assert_eq!(offset_of!(entity_state_t, number), 4);
    assert_eq!(offset_of!(entity_state_t, origin), 16);
    assert_eq!(offset_of!(entity_state_t, angles), 28);
    assert_eq!(offset_of!(entity_state_t, modelindex), 40);
    assert_eq!(offset_of!(entity_state_t, skin), 56);
    assert_eq!(offset_of!(entity_state_t, solid), 58);
    assert_eq!(offset_of!(entity_state_t, effects), 60);
    assert_eq!(offset_of!(entity_state_t, eflags), 68);
    // после eflags (68) + color24 (80..83) — C padding до i32.
    assert_eq!(offset_of!(entity_state_t, rendermode), 72);
    assert_eq!(offset_of!(entity_state_t, rendercolor), 80);
    assert_eq!(offset_of!(entity_state_t, renderfx), 84);
    assert_eq!(offset_of!(entity_state_t, velocity), 112);
    assert_eq!(offset_of!(entity_state_t, spectator), 176);
    assert_eq!(offset_of!(entity_state_t, basevelocity), 188);
    assert_eq!(offset_of!(entity_state_t, startpos), 228);
    assert_eq!(offset_of!(entity_state_t, vuser1), 292);
    assert_eq!(offset_of!(entity_state_t, vuser4), 328);
}

#[test]
fn clientdata_layout_matches_c() {
    assert_eq!(size_of::<clientdata_t>(), 476);
    assert_eq!(align_of::<clientdata_t>(), 4);
    assert_eq!(offset_of!(clientdata_t, origin), 0);
    assert_eq!(offset_of!(clientdata_t, velocity), 12);
    assert_eq!(offset_of!(clientdata_t, viewmodel), 24);
    assert_eq!(offset_of!(clientdata_t, punchangle), 28);
    assert_eq!(offset_of!(clientdata_t, health), 64);
    assert_eq!(offset_of!(clientdata_t, physinfo), 140);
    assert_eq!(offset_of!(clientdata_t, iuser1), 396);
    assert_eq!(offset_of!(clientdata_t, vuser4), 464);
    assert_eq!(offset_of!(weapon_data_t, m_iId), 0);
    assert_eq!(offset_of!(weapon_data_t, m_fInReload), 20);
    assert_eq!(offset_of!(weapon_data_t, fuser4), 84);
}

#[test]
fn local_state_layout_matches_c() {
    assert_eq!(size_of::<local_state_t>(), 6448);
    assert_eq!(align_of::<local_state_t>(), 4);
    assert_eq!(offset_of!(local_state_t, playerstate), 0);
    assert_eq!(offset_of!(local_state_t, client), 340);
    assert_eq!(offset_of!(local_state_t, weapondata), 816);
}

#[test]
fn default_smoke_is_all_zero() {
    let e = entity_state_t::default();
    assert_eq!(e.entityType, 0);
    assert_eq!(e.number, 0);
    assert_eq!(e.origin, Vec3::default());
    assert_eq!(e.rendercolor, color24::default());
    assert_eq!(e.spectator, FALSE);
    assert_eq!(e.controller, [0; 4]);
    assert_eq!(e.vuser4, Vec3 { x: 0.0, y: 0.0, z: 0.0 });

    let c = clientdata_t::default();
    assert_eq!(c.viewmodel, 0);
    assert_eq!(c.health, 0.0);
    assert_eq!(c.physinfo, [0; MAX_PHYSINFO_STRING]);

    let w = weapon_data_t::default();
    assert_eq!(w.m_iId, 0);
    assert_eq!(w.m_flNextPrimaryAttack, 0.0);

    let l = local_state_t::default();
    assert_eq!(l.playerstate, entity_state_t::default());
    assert_eq!(l.client, clientdata_t::default());
    assert_eq!(l.weapondata[63], weapon_data_t::default());
}

#[test]
fn mutation_and_alias_smoke() {
    let mut e = entity_state_t::default();
    e.entityType = ENTITY_NORMAL;
    e.number = 7;
    e.origin = Vec3 { x: 1.0, y: 2.0, z: 3.0 };
    e.rendercolor = color24 { r: 255, g: 128, b: 0 };
    e.spectator = TRUE;
    e.controller[0] = 90;
    assert_eq!(e.origin.x, 1.0);
    assert_eq!(e.origin.z, 3.0);
    assert_eq!(e.rendercolor.g, 128);

    let mut c = clientdata_t::default();
    c.physinfo[0] = b'*' as i8;
    c.view_ofs = Vec3 { x: 0.0, y: 0.0, z: 28.0 };
    assert_eq!(c.physinfo[0], b'*' as i8);

    let mut l = local_state_t::default();
    l.weapondata[63].m_iId = 29;
    assert_eq!(l.weapondata[63].m_iId, 29);
    assert_eq!(l.weapondata[0].m_iId, 0);

    // C tag-алиасы — те же типы.
    let a: entity_state_s = e;
    let b: clientdata_s = c;
    let d: local_state_s = l;
    let w: weapon_data_s = l.weapondata[63];
    assert_eq!(a.number, 7);
    assert_eq!(b.view_ofs.z, 28.0);
    assert_eq!(d.weapondata[63].m_iId, 29);
    assert_eq!(w.m_iId, 29);
}
