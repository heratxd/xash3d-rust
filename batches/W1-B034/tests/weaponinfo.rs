use w1_b034::{weapon_data_s, weapon_data_t};
use std::mem::{align_of, offset_of, size_of};

#[test]
fn layout_exact() {
    // Все 22 поля по 4 байта, без паддинга: 22 * 4 = 88, align = 4.
    assert_eq!(size_of::<weapon_data_s>(), 88);
    assert_eq!(align_of::<weapon_data_s>(), 4);
    assert_eq!(size_of::<weapon_data_t>(), 88);
}

#[test]
fn offsets_in_c_order() {
    assert_eq!(offset_of!(weapon_data_s, m_iId), 0);
    assert_eq!(offset_of!(weapon_data_s, m_iClip), 4);
    assert_eq!(offset_of!(weapon_data_s, m_flNextPrimaryAttack), 8);
    assert_eq!(offset_of!(weapon_data_s, m_flNextSecondaryAttack), 12);
    assert_eq!(offset_of!(weapon_data_s, m_flTimeWeaponIdle), 16);
    assert_eq!(offset_of!(weapon_data_s, m_fInReload), 20);
    assert_eq!(offset_of!(weapon_data_s, m_fInSpecialReload), 24);
    assert_eq!(offset_of!(weapon_data_s, m_flNextReload), 28);
    assert_eq!(offset_of!(weapon_data_s, m_flPumpTime), 32);
    assert_eq!(offset_of!(weapon_data_s, m_fReloadTime), 36);
    assert_eq!(offset_of!(weapon_data_s, m_fAimedDamage), 40);
    assert_eq!(offset_of!(weapon_data_s, m_fNextAimBonus), 44);
    assert_eq!(offset_of!(weapon_data_s, m_fInZoom), 48);
    assert_eq!(offset_of!(weapon_data_s, m_iWeaponState), 52);
    assert_eq!(offset_of!(weapon_data_s, iuser1), 56);
    assert_eq!(offset_of!(weapon_data_s, iuser2), 60);
    assert_eq!(offset_of!(weapon_data_s, iuser3), 64);
    assert_eq!(offset_of!(weapon_data_s, iuser4), 68);
    assert_eq!(offset_of!(weapon_data_s, fuser1), 72);
    assert_eq!(offset_of!(weapon_data_s, fuser2), 76);
    assert_eq!(offset_of!(weapon_data_s, fuser3), 80);
    assert_eq!(offset_of!(weapon_data_s, fuser4), 84);
}

#[test]
fn default_and_new_are_zero() {
    let d = weapon_data_s::default();
    let n = weapon_data_s::new();
    assert_eq!(d, n);
    assert_eq!(d.m_iId, 0);
    assert_eq!(d.m_iClip, 0);
    assert_eq!(d.m_flNextPrimaryAttack, 0.0);
    assert_eq!(d.m_flNextSecondaryAttack, 0.0);
    assert_eq!(d.m_flTimeWeaponIdle, 0.0);
    assert_eq!(d.m_fInReload, 0);
    assert_eq!(d.m_fInSpecialReload, 0);
    assert_eq!(d.m_flNextReload, 0.0);
    assert_eq!(d.m_flPumpTime, 0.0);
    assert_eq!(d.m_fReloadTime, 0.0);
    assert_eq!(d.m_fAimedDamage, 0.0);
    assert_eq!(d.m_fNextAimBonus, 0.0);
    assert_eq!(d.m_fInZoom, 0);
    assert_eq!(d.m_iWeaponState, 0);
    assert_eq!(d.iuser1, 0);
    assert_eq!(d.iuser2, 0);
    assert_eq!(d.iuser3, 0);
    assert_eq!(d.iuser4, 0);
    assert_eq!(d.fuser1, 0.0);
    assert_eq!(d.fuser2, 0.0);
    assert_eq!(d.fuser3, 0.0);
    assert_eq!(d.fuser4, 0.0);
}

#[test]
fn roundtrip_all_fields() {
    let w = weapon_data_t {
        m_iId: 7,
        m_iClip: 30,
        m_flNextPrimaryAttack: 1.5,
        m_flNextSecondaryAttack: 2.5,
        m_flTimeWeaponIdle: 3.5,
        m_fInReload: 1,
        m_fInSpecialReload: 0,
        m_flNextReload: 4.5,
        m_flPumpTime: 5.5,
        m_fReloadTime: 6.5,
        m_fAimedDamage: 7.5,
        m_fNextAimBonus: 8.5,
        m_fInZoom: 1,
        m_iWeaponState: 9,
        iuser1: -1,
        iuser2: -2,
        iuser3: -3,
        iuser4: -4,
        fuser1: -1.5,
        fuser2: -2.5,
        fuser3: -3.5,
        fuser4: -4.5,
    };
    assert_eq!(w.m_iId, 7);
    assert_eq!(w.m_iClip, 30);
    assert_eq!(w.m_flNextPrimaryAttack, 1.5);
    assert_eq!(w.m_flNextSecondaryAttack, 2.5);
    assert_eq!(w.m_flTimeWeaponIdle, 3.5);
    assert_eq!(w.m_fInReload, 1);
    assert_eq!(w.m_fInSpecialReload, 0);
    assert_eq!(w.m_flNextReload, 4.5);
    assert_eq!(w.m_flPumpTime, 5.5);
    assert_eq!(w.m_fReloadTime, 6.5);
    assert_eq!(w.m_fAimedDamage, 7.5);
    assert_eq!(w.m_fNextAimBonus, 8.5);
    assert_eq!(w.m_fInZoom, 1);
    assert_eq!(w.m_iWeaponState, 9);
    assert_eq!(w.iuser1, -1);
    assert_eq!(w.iuser2, -2);
    assert_eq!(w.iuser3, -3);
    assert_eq!(w.iuser4, -4);
    assert_eq!(w.fuser1, -1.5);
    assert_eq!(w.fuser2, -2.5);
    assert_eq!(w.fuser3, -3.5);
    assert_eq!(w.fuser4, -4.5);

    // Copy: копия равна оригиналу, оригинал не перемещён.
    let copied = w;
    assert_eq!(copied, w);
    assert_eq!(w.clone(), copied);
}

#[test]
fn alias_is_same_type() {
    fn takes_s(_: weapon_data_s) {}
    fn takes_t(_: weapon_data_t) {}
    let w = weapon_data_s::new();
    takes_s(w);
    takes_t(w);
}
