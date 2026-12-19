//! Порт `xash3d/engine/progdefs.h` (218 строк) — QuakeC ABI:
//! `globalvars_t` (глобалы VM) и `entvars_t` (поля сущности / edict).
//!
//! Точный порт: `#[repr(C)]`, порядок/типы/размеры полей как в C
//! (проверено компилятором C на Linux/x86_64: `globalvars_t` 192 байта,
//! `entvars_t` 720 байт, align 8 у обоих). В файле нет `#define`-констант
//! и функций — только две структуры.
//!
//! Зависимые типы инлайнены локально и помечены `integrator: dedup`:
//! - `common/xash3d_types.h`: `byte`, `vec_t`;
//! - `common/const.h`: `string_t`;
//! - `vec3_t` в C — `vec_t[3]`; по правилам задания здесь локальный
//!   [`Vec3`] + алиас `vec3_t = Vec3` (integrator: dedup со скелетным Vec3);
//! - `edict_t` в C — неполный (opaque) `struct edict_s`, используется
//!   только указателями; локально opaque-заглушка (integrator: dedup).

#![allow(non_camel_case_types, non_snake_case)]

use core::ffi::{c_char, c_void};

// ---- from xash3d_types.h (integrator: dedup) ----

// DEDUP wave1E: канон xtypes — `byte = u8`, `vec_t = f32`, `string_t = i32`
// тождественны; `Vec3` — тот же `#[repr(C)] Vec3{x,y,z: f32}` (12 байт,
// `const fn new`), `vec3_t = Vec3` как локальный алиас вместо C `vec_t[3]`.
pub use xtypes::{byte, string_t, vec_t, Vec3, vec3_t};

// ---- edict_t (opaque, integrator: dedup) ----

/// C: `typedef struct edict_s edict_t;` — неполный/opaque тип, в этом
/// заголовке встречается только как указатели (`edict_t *`). integrator:
/// dedup с основным определением `edict_t` в скелете.
#[allow(dead_code)]
pub struct edict_t {
    _opaque: (),
}

// ---- globalvars_t (progdefs.h) ----

/// C: `typedef struct { ... } globalvars_t;` (анонимная структура, тега нет).
/// Глобалы QuakeC VM: время, trace-результат последнего трейса движка,
/// лимиты клиентов/сущностей.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct globalvars_t {
    pub time: f32,
    pub frametime: f32,
    pub force_retouch: f32,
    pub mapname: string_t,
    pub startspot: string_t,
    pub deathmatch: f32,
    pub coop: f32,
    pub teamplay: f32,
    pub serverflags: f32,
    pub found_secrets: f32,
    pub v_forward: vec3_t,
    pub v_up: vec3_t,
    pub v_right: vec3_t,
    pub trace_allsolid: f32,
    pub trace_startsolid: f32,
    pub trace_fraction: f32,
    pub trace_endpos: vec3_t,
    pub trace_plane_normal: vec3_t,
    pub trace_plane_dist: f32,
    pub trace_ent: *mut edict_t,
    pub trace_inopen: f32,
    pub trace_inwater: f32,
    pub trace_hitgroup: i32,
    pub trace_flags: i32,
    /// Transition in progress when true (was msg_entity).
    pub changelevel: i32,
    pub cdAudioTrack: i32,
    pub maxClients: i32,
    pub maxEntities: i32,
    pub pStringBase: *const c_char,
    /// `(SAVERESTOREDATA *)` pointer.
    pub pSaveData: *mut c_void,
    pub vecLandmarkOffset: vec3_t,
}

// ---- entvars_t (progdefs.h) ----

/// C: `typedef struct entvars_s { ... } entvars_t;`
/// Поля сущности (edict->v), доступные QuakeC-коду игры. Порядок полей —
/// точно как в C, включая mod-поля `iuser*`/`fuser*`/`vuser*`/`euser*`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct entvars_t {
    pub classname: string_t,
    pub globalname: string_t,

    pub origin: vec3_t,
    pub oldorigin: vec3_t,
    pub velocity: vec3_t,
    pub basevelocity: vec3_t,
    /// Base velocity that was passed in to server physics so client can
    /// predict conveyors correctly. Server zeroes it, so we need to store
    /// here, too.
    pub clbasevelocity: vec3_t,
    pub movedir: vec3_t,

    pub angles: vec3_t,     // Model angles
    pub avelocity: vec3_t,  // angle velocity (degrees per second)
    pub punchangle: vec3_t, // auto-decaying view angle adjustment
    pub v_angle: vec3_t,    // Viewing angle (player only)

    // For parametric entities
    pub endpos: vec3_t,
    pub startpos: vec3_t,
    pub impacttime: f32,
    pub starttime: f32,

    pub fixangle: i32, // 0:nothing, 1:force view angles, 2:add avelocity
    pub idealpitch: f32,
    pub pitch_speed: f32,
    pub ideal_yaw: f32,
    pub yaw_speed: f32,

    pub modelindex: i32,

    pub model: string_t,
    pub viewmodel: i32,   // player's viewmodel
    pub weaponmodel: i32, // what other players see

    pub absmin: vec3_t, // BB max translated to world coord
    pub absmax: vec3_t, // BB max translated to world coord
    pub mins: vec3_t,   // local BB min
    pub maxs: vec3_t,   // local BB max
    pub size: vec3_t,   // maxs - mins

    pub ltime: f32,
    pub nextthink: f32,

    pub movetype: i32,
    pub solid: i32,

    pub skin: i32,
    pub body: i32, // sub-model selection for studiomodels
    pub effects: i32,
    pub gravity: f32,  // % of "normal" gravity
    pub friction: f32, // inverse elasticity of MOVETYPE_BOUNCE

    pub light_level: i32,

    pub sequence: i32,      // animation sequence
    pub gaitsequence: i32,  // movement animation sequence for player (0 for none)
    pub frame: f32,         // % playback position in animation sequences (0..255)
    pub animtime: f32,      // world time when frame was set
    pub framerate: f32,     // animation playback rate (-8x to 8x)
    pub controller: [byte; 4], // bone controller setting (0..255)
    pub blending: [byte; 2],   // blending amount between sub-sequences (0..255)

    pub scale: f32, // sprites and models rendering scale (0..255)
    pub rendermode: i32,
    pub renderamt: f32,
    pub rendercolor: vec3_t,
    pub renderfx: i32,

    pub health: f32,
    pub frags: f32,
    pub weapons: i32, // bit mask for available weapons
    pub takedamage: f32,

    pub deadflag: i32,
    pub view_ofs: vec3_t, // eye position

    pub button: i32,
    pub impulse: i32,

    pub chain: *mut edict_t,        // Entity pointer when linked into a linked list
    pub dmg_inflictor: *mut edict_t,
    pub enemy: *mut edict_t,
    pub aiment: *mut edict_t,       // entity pointer when MOVETYPE_FOLLOW
    pub owner: *mut edict_t,
    pub groundentity: *mut edict_t,

    pub spawnflags: i32,
    pub flags: i32,

    pub colormap: i32, // lowbyte topcolor, highbyte bottomcolor
    pub team: i32,

    pub max_health: f32,
    pub teleport_time: f32,
    pub armortype: f32,
    pub armorvalue: f32,
    pub waterlevel: i32,
    pub watertype: i32,

    pub target: string_t,
    pub targetname: string_t,
    pub netname: string_t,
    pub message: string_t,

    pub dmg_take: f32,
    pub dmg_save: f32,
    pub dmg: f32,
    pub dmgtime: f32,

    pub noise: string_t,
    pub noise1: string_t,
    pub noise2: string_t,
    pub noise3: string_t,

    pub speed: f32,
    pub air_finished: f32,
    pub pain_finished: f32,
    pub radsuit_finished: f32,

    pub pContainingEntity: *mut edict_t,

    pub playerclass: i32,
    pub maxspeed: f32,

    pub fov: f32,
    pub weaponanim: i32,

    pub pushmsec: i32,

    pub bInDuck: i32,
    pub flTimeStepSound: i32,
    pub flSwimTime: i32,
    pub flDuckTime: i32,
    pub iStepLeft: i32,
    pub flFallVelocity: f32,

    pub gamestate: i32,

    pub oldbuttons: i32,

    pub groupinfo: i32,

    // For mods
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
    pub euser1: *mut edict_t,
    pub euser2: *mut edict_t,
    pub euser3: *mut edict_t,
    pub euser4: *mut edict_t,
}

/// C tag: `struct entvars_s`.
pub type entvars_s = entvars_t;
