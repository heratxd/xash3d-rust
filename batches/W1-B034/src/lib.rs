//! Порт `xash3d/common/weaponinfo.h` в standalone-крейт.
//!
//! В C это одна структура `weapon_data_s` (typedef `weapon_data_t`) —
//! информация об оружии, которое может быть у игрока. Констант, функций,
//! макросов и внешних типов в заголовке нет.
//!
//! Сохранены точно: порядок полей, их имена и типы
//! (`int` -> `i32`, `float` -> `f32`, `#[repr(C)]`). Все поля 4-байтные,
//! поэтому layout: размер 88 байт, выравнивание 4, без паддинга.
//! Include guard не портируется.
//!
//! Зависимых типов нет, поэтому помечать `integrator: dedup` некого.

#![allow(non_camel_case_types, non_snake_case)]

/// C: `struct weapon_data_s` (typedef `weapon_data_t`).
///
/// Информация об оружии игрока: id/магазин, таймеры атак и перезарядки,
/// прицеливание/зум, состояние оружия и пользовательские `iuser*`/`fuser*`.
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct weapon_data_s {
    pub m_iId: i32,
    pub m_iClip: i32,

    pub m_flNextPrimaryAttack: f32,
    pub m_flNextSecondaryAttack: f32,
    pub m_flTimeWeaponIdle: f32,

    pub m_fInReload: i32,
    pub m_fInSpecialReload: i32,
    pub m_flNextReload: f32,
    pub m_flPumpTime: f32,
    pub m_fReloadTime: f32,

    pub m_fAimedDamage: f32,
    pub m_fNextAimBonus: f32,
    pub m_fInZoom: i32,
    pub m_iWeaponState: i32,

    pub iuser1: i32,
    pub iuser2: i32,
    pub iuser3: i32,
    pub iuser4: i32,
    pub fuser1: f32,
    pub fuser2: f32,
    pub fuser3: f32,
    pub fuser4: f32,
}

/// C: `typedef struct weapon_data_s weapon_data_t;`
pub type weapon_data_t = weapon_data_s;

impl weapon_data_s {
    /// Все поля обнулены (как `memset(..., 0, sizeof(weapon_data_t))` в C).
    pub const fn new() -> Self {
        Self {
            m_iId: 0,
            m_iClip: 0,
            m_flNextPrimaryAttack: 0.0,
            m_flNextSecondaryAttack: 0.0,
            m_flTimeWeaponIdle: 0.0,
            m_fInReload: 0,
            m_fInSpecialReload: 0,
            m_flNextReload: 0.0,
            m_flPumpTime: 0.0,
            m_fReloadTime: 0.0,
            m_fAimedDamage: 0.0,
            m_fNextAimBonus: 0.0,
            m_fInZoom: 0,
            m_iWeaponState: 0,
            iuser1: 0,
            iuser2: 0,
            iuser3: 0,
            iuser4: 0,
            fuser1: 0.0,
            fuser2: 0.0,
            fuser3: 0.0,
            fuser4: 0.0,
        }
    }
}
