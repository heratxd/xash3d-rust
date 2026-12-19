//! Порт `xash3d/common/entity_state.h` (186 строк) — состояние сущности
//! для baseline и delta-compression, плюс `clientdata_t` и `local_state_t`.
//!
//! Точный порт: `#[repr(C)]`, порядок/типы/размеры полей как в C
//! (проверено компилятором C: entity_state_t 340, clientdata_t 476,
//! weapon_data_t 88, local_state_t 6448 байт, align 4 у всех, кроме
//! color24 — 3 байта / align 1).
//!
//! Зависимые типы инлайнены минимально под теми же именами и помечены
//! `integrator: dedup`:
//! - `pm_shared/pm_info.h`: только `MAX_PHYSINFO_STRING` (256);
//! - `common/weaponinfo.h`: `weapon_data_t` целиком (нужен размер для
//!   `local_state_t.weapondata[64]`);
//! - `common/xash3d_types.h`: `byte`, `vec_t`, `qboolean`;
//! - `common/const.h`: `color24`;
//! - `vec3_t` в C — `vec_t[3]`; по правилам задания здесь локальный
//!   [`Vec3`] + алиас `vec3_t = Vec3` (integrator: dedup со скелетным Vec3).

#![allow(non_camel_case_types, non_snake_case)]

// ---- entityType (entity_state.h) ----

/// C: `#define ENTITY_NORMAL (1<<0)`
pub const ENTITY_NORMAL: i32 = 1 << 0;
/// C: `#define ENTITY_BEAM (1<<1)`
pub const ENTITY_BEAM: i32 = 1 << 1;

// ---- from pm_info.h (integrator: dedup) ----

/// C (`pm_shared/pm_info.h`): `#define MAX_PHYSINFO_STRING 256`
pub const MAX_PHYSINFO_STRING: usize = 256;

// ---- from xash3d_types.h (DEDUP wave1: canonical `xtypes`) ----
// Identical shape: `byte=u8`, `vec_t=f32`; `qboolean` repr(C) enum
// False=0/True=1 (4B, как C enum / C++ int) with From<bool>/
// From<qboolean> for bool in xtypes; `Vec3{x,y,z:f32}` repr(C) +
// `vec3_t = Vec3`. Canonical variant consts are QFALSE/QTRUE; FALSE/TRUE
// kept below as aliases so public API is unchanged. Canonical Vec3 has
// no `new()`; test references use struct literals.
pub use xtypes::{byte, vec_t, qboolean, Vec3, vec3_t};

/// C enum variant: `false` (0).
pub const FALSE: qboolean = xtypes::QFALSE;
/// C enum variant: `true` (1).
pub const TRUE: qboolean = xtypes::QTRUE;

// ---- from const.h (integrator: dedup) — KEPT LOCAL (see SUMMARY) ----
// Canonical xtypes `color24 = [u8; 3]` (array) differs semantically from
// this C struct `{ byte r, g, b; }`: code/tests use `.r/.g/.b` fields and
// struct literals, which an array alias cannot provide. Kept local.

/// C (`common/const.h`): `typedef struct { byte r, g, b; } color24;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct color24 {
    pub r: byte,
    pub g: byte,
    pub b: byte,
}

// ---- from weaponinfo.h (integrator: dedup) ----

/// C (`common/weaponinfo.h`): `typedef struct weapon_data_s { ... } weapon_data_t;`
/// Инлайнена целиком: `local_state_t` содержит `weapondata[64]`, размер важен.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct weapon_data_t {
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

/// C tag: `struct weapon_data_s`.
pub type weapon_data_s = weapon_data_t;

// ---- entity_state_t (entity_state.h) ----

/// C: `typedef struct entity_state_s { ... } entity_state_t;`
/// Состояние сущности для baseline и delta compression.
/// Порядок полей — точно как в C, включая PLAYER SPECIFIC и mod-поля.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct entity_state_t {
    // Поля, заполняемые вне delta compression.
    pub entityType: i32,
    /// Index into cl_entities array for this entity.
    pub number: i32,
    pub msg_time: f32,
    /// Message number last time the player/entity state was updated.
    pub messagenum: i32,

    // Поля, передаваемые и восстанавливаемые по сети.
    pub origin: vec3_t,
    pub angles: vec3_t,
    pub modelindex: i32,
    pub sequence: i32,
    pub frame: f32,
    pub colormap: i32,
    pub skin: i16,
    pub solid: i16,
    pub effects: i32,
    pub scale: f32,
    pub eflags: byte,

    // Render information.
    pub rendermode: i32,
    pub renderamt: i32,
    pub rendercolor: color24,
    pub renderfx: i32,

    pub movetype: i32,
    pub animtime: f32,
    pub framerate: f32,
    pub body: i32,
    pub controller: [byte; 4],
    pub blending: [byte; 4],
    pub velocity: vec3_t,

    // Bbox уходит клиенту для prediction.
    pub mins: vec3_t,
    pub maxs: vec3_t,

    pub aiment: i32,
    /// If owned by a player, the index of that player (for projectiles).
    pub owner: i32,

    /// Friction, for prediction.
    pub friction: f32,
    /// Gravity multiplier.
    pub gravity: f32,

    // PLAYER SPECIFIC
    pub team: i32,
    pub playerclass: i32,
    pub health: i32,
    pub spectator: qboolean,
    pub weaponmodel: i32,
    pub gaitsequence: i32,
    /// If standing on conveyor, e.g.
    pub basevelocity: vec3_t,
    /// Use the crouched hull, or the regular player hull.
    pub usehull: i32,
    /// Latched buttons last time state updated.
    pub oldbuttons: i32,
    /// -1 = in air, else pmove entity number.
    pub onground: i32,
    pub iStepLeft: i32,
    /// How fast we are falling.
    pub flFallVelocity: f32,

    pub fov: f32,
    pub weaponanim: i32,

    // Parametric movement overrides.
    pub startpos: vec3_t,
    pub endpos: vec3_t,
    pub impacttime: f32,
    pub starttime: f32,

    // For mods.
    pub iuser1: i32,
    pub iuser2: i32,
    pub iuser3: i32,
    pub iuser4: i32,
    pub fuser1: f32,
    pub fuser2: f32,
    pub fuser3: f32,
    pub fuser4: f32,
    pub vuser1: vec3_t,
    pub vuser2: vec3_t,
    pub vuser3: vec3_t,
    pub vuser4: vec3_t,
}

/// C tag: `struct entity_state_s`.
pub type entity_state_s = entity_state_t;

// ---- clientdata_t (entity_state.h, после #include "pm_info.h") ----

/// C: `typedef struct clientdata_s { ... } clientdata_t;`
/// `Default` ручной: std не даёт derived Default для `[i8; 256]`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct clientdata_t {
    pub origin: vec3_t,
    pub velocity: vec3_t,
    pub viewmodel: i32,
    pub punchangle: vec3_t,
    pub flags: i32,
    pub waterlevel: i32,
    pub watertype: i32,
    pub view_ofs: vec3_t,
    pub health: f32,
    pub bInDuck: i32,
    pub weapons: i32,
    pub flTimeStepSound: i32,
    pub flDuckTime: i32,
    pub flSwimTime: i32,
    pub waterjumptime: i32,
    pub maxspeed: f32,
    pub fov: f32,
    pub weaponanim: i32,
    pub m_iId: i32,
    pub ammo_shells: i32,
    pub ammo_nails: i32,
    pub ammo_cells: i32,
    pub ammo_rockets: i32,
    pub m_flNextAttack: f32,
    pub tfstate: i32,
    pub pushmsec: i32,
    pub deadflag: i32,
    /// C `char physinfo[MAX_PHYSINFO_STRING]` (`char` знаковый на x86 Linux).
    pub physinfo: [i8; MAX_PHYSINFO_STRING],

    // For mods.
    pub iuser1: i32,
    pub iuser2: i32,
    pub iuser3: i32,
    pub iuser4: i32,
    pub fuser1: f32,
    pub fuser2: f32,
    pub fuser3: f32,
    pub fuser4: f32,
    pub vuser1: vec3_t,
    pub vuser2: vec3_t,
    pub vuser3: vec3_t,
    pub vuser4: vec3_t,
}

impl Default for clientdata_t {
    fn default() -> Self {
        Self {
            origin: Vec3::default(),
            velocity: Vec3::default(),
            viewmodel: 0,
            punchangle: Vec3::default(),
            flags: 0,
            waterlevel: 0,
            watertype: 0,
            view_ofs: Vec3::default(),
            health: 0.0,
            bInDuck: 0,
            weapons: 0,
            flTimeStepSound: 0,
            flDuckTime: 0,
            flSwimTime: 0,
            waterjumptime: 0,
            maxspeed: 0.0,
            fov: 0.0,
            weaponanim: 0,
            m_iId: 0,
            ammo_shells: 0,
            ammo_nails: 0,
            ammo_cells: 0,
            ammo_rockets: 0,
            m_flNextAttack: 0.0,
            tfstate: 0,
            pushmsec: 0,
            deadflag: 0,
            physinfo: [0; MAX_PHYSINFO_STRING],
            iuser1: 0,
            iuser2: 0,
            iuser3: 0,
            iuser4: 0,
            fuser1: 0.0,
            fuser2: 0.0,
            fuser3: 0.0,
            fuser4: 0.0,
            vuser1: Vec3::default(),
            vuser2: Vec3::default(),
            vuser3: Vec3::default(),
            vuser4: Vec3::default(),
        }
    }
}

/// C tag: `struct clientdata_s`.
pub type clientdata_s = clientdata_t;

// ---- local_state_t (entity_state.h, после #include "weaponinfo.h") ----

/// C: `typedef struct local_state_s { ... } local_state_t;`
/// `Default` ручной: std не даёт derived Default для `[weapon_data_t; 64]`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct local_state_t {
    pub playerstate: entity_state_t,
    pub client: clientdata_t,
    pub weapondata: [weapon_data_t; 64],
}

impl Default for local_state_t {
    fn default() -> Self {
        Self {
            playerstate: entity_state_t::default(),
            client: clientdata_t::default(),
            weapondata: [weapon_data_t::default(); 64],
        }
    }
}

/// C tag: `struct local_state_s`.
pub type local_state_s = local_state_t;
