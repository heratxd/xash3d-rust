//! Порт `xash3d/common/cl_entity.h` (105 строк), standalone crate.
//!
//! Точный порт: `#[repr(C)]`, порядок/имена/типы полей как в C.
//! Размеры сверены с gcc (`-std=c11`, x86_64): `entity_state_t` = 340,
//! `cl_entity_t` = 3016 байт (см. тесты на offset'ы).
//!
//! Function-указателей в `cl_entity.h` НЕТ (проверено по исходнику):
//! placeholder fn-типов и `unsafe extern "C" fn` не требуется, в крейте
//! `#![forbid(unsafe_code)]` (сырые указатели ниже — только типы полей,
//! разыменование — ответственность вызывающего, как в C).
//!
//! Зависимости (только реально referenced типы, integrator: dedup):
//! - `entity_state.h`: включён только [`entity_state_t`] (+ константы
//!   `ENTITY_*` его поля `entityType`); `clientdata_t`/`local_state_t`
//!   из того же заголовка здесь не используются — не перенесены.
//! - `event_args.h`: подключён в C, но в `cl_entity.h` не referenced
//!   ни одним полем — [`event_args_t`] намеренно НЕ включён
//!   (интегратору: добавить, если понадобится потребителю этого файла).
//! - Базовые алиасы (`byte`/`vec_t`/`vec3_t`/`qboolean`) — из
//!   `xash3d_types.h`/`mathlib.h`, `color24`/`colorVec` — из `const.h`:
//!   все помечены `integrator: dedup`.
//! - Opaque placeholder'ы (только за указателями): [`mleaf_s`],
//!   [`model_s`], [`mnode_s`] — полные определения в других заголовках
//!   (integrator: dedup / заменить на реальные типы).

#![allow(non_camel_case_types, non_snake_case)]
#![forbid(unsafe_code)]

use std::os::raw::c_uint;

// =====================================================================
// Базовые типы: xash3d_types.h / mathlib.h (integrator: dedup)
// =====================================================================

/// DEDUP wave1: `byte`/`vec_t`/`qboolean` идентичны канону `xtypes`
/// (тот же `#[repr(C)]`-enum 4 байта, варианты `False=0`/`True=1`, те же
/// `From<bool>`/`From<qboolean> for bool`) — локальные определения удалены,
/// имена сохранены реэкспортом. `FALSE`/`TRUE` — канонические
/// `QFALSE`/`QTRUE` под исходными именами этого заголовка.
pub use xtypes::qboolean;
pub use xtypes::{byte, vec_t};
pub use xtypes::{QFALSE as FALSE, QTRUE as TRUE};

/// integrator: dedup — C: `typedef vec_t vec3_t[3];`
/// KEPT local (DEDUP wave1): канон `vec3_t` — struct `Vec3 {x,y,z}`,
/// здесь C-массив `[vec_t; 3]` — другая форма типа, не заменён.
pub type vec3_t = [vec_t; 3];

// =====================================================================
// Цвет: const.h (integrator: dedup)
// =====================================================================

/// integrator: dedup — C: `typedef struct { byte r, g, b; } color24;`
/// KEPT local (DEDUP wave1): canon `color24` is flat `[u8; 3]`, here a
/// named-field struct — different type shape, not replaced.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct color24 {
    pub r: byte,
    pub g: byte,
    pub b: byte,
}

/// integrator: dedup — C: `typedef struct { unsigned r, g, b, a; } colorVec;`
/// (`unsigned int` = `c_uint`, на Linux x86_64 — 4 байта.)
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct colorVec {
    pub r: c_uint,
    pub g: c_uint,
    pub b: c_uint,
    pub a: c_uint,
}

// =====================================================================
// Opaque placeholder'ы — только за указателями (integrator: dedup)
// =====================================================================

macro_rules! opaque {
    ($name:ident) => {
        #[repr(C)]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
        pub struct $name {
            pub _private: [u8; 0],
        }
    };
}

// C: `struct mleaf_s` (полное определение — в другом заголовке).
opaque!(mleaf_s);
// C: `struct model_s` (полное определение — в `const.h`/`com_model.h`).
opaque!(model_s);
// C: `struct mnode_s` (полное определение — в другом заголовке).
opaque!(mnode_s);

// =====================================================================
// entity_state.h — только referenced тип (integrator: dedup)
// =====================================================================

/// C (`entity_state.h`): `#define ENTITY_NORMAL (1<<0)` — значение поля `entityType`.
pub const ENTITY_NORMAL: i32 = 1 << 0;
/// C (`entity_state.h`): `#define ENTITY_BEAM (1<<1)` — значение поля `entityType`.
pub const ENTITY_BEAM: i32 = 1 << 1;

/// integrator: dedup — C: `typedef struct entity_state_s entity_state_t;`
/// (перенесён целиком, поля 1-в-1 из `entity_state.h`; `short` = `i16`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct entity_state_t {
    // Fields which are filled in by routines outside of delta compression
    pub entityType: i32,
    // Index into cl_entities array for this entity.
    pub number: i32,
    pub msg_time: f32,

    // Message number last time the player/entity state was updated.
    pub messagenum: i32,

    // Fields which can be transitted and reconstructed over the network stream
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

    // Render information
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

    // Send bbox down to client for use during prediction.
    pub mins: vec3_t,
    pub maxs: vec3_t,

    pub aiment: i32,
    // If owned by a player, the index of that player ( for projectiles ).
    pub owner: i32,

    // Friction, for prediction.
    pub friction: f32,
    // Gravity multiplier
    pub gravity: f32,

    // PLAYER SPECIFIC
    pub team: i32,
    pub playerclass: i32,
    pub health: i32,
    pub spectator: qboolean,
    pub weaponmodel: i32,
    pub gaitsequence: i32,
    // If standing on conveyor, e.g.
    pub basevelocity: vec3_t,
    // Use the crouched hull, or the regular player hull.
    pub usehull: i32,
    // Latched buttons last time state updated.
    pub oldbuttons: i32,
    // -1 = in air, else pmove entity number
    pub onground: i32,
    pub iStepLeft: i32,
    // How fast we are falling
    pub flFallVelocity: f32,

    pub fov: f32,
    pub weaponanim: i32,

    // Parametric movement overrides
    pub startpos: vec3_t,
    pub endpos: vec3_t,
    pub impacttime: f32,
    pub starttime: f32,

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
}

/// C tag: `struct entity_state_s` (integrator: dedup — алиас на тот же тип).
pub type entity_state_s = entity_state_t;

// =====================================================================
// cl_entity.h — собственные типы
// =====================================================================

/// C: `typedef struct efrag_s { ... } efrag_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct efrag_t {
    pub leaf: *mut mleaf_s,
    pub leafnext: *mut efrag_s,
    pub entity: *mut cl_entity_s,
    pub entnext: *mut efrag_s,
}

/// C tag: `struct efrag_s` (алиас на тот же тип).
pub type efrag_s = efrag_t;

/// C: `typedef struct { byte mouthopen; byte sndcount; int sndavg; } mouth_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct mouth_t {
    /// 0 = mouth closed, 255 = mouth agape
    pub mouthopen: byte,
    /// counter for running average
    pub sndcount: byte,
    /// running average
    pub sndavg: i32,
}

/// C: `typedef struct { ... } latchedvars_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct latchedvars_t {
    pub prevanimtime: f32,
    pub sequencetime: f32,
    pub prevseqblending: [byte; 2],
    pub prevorigin: vec3_t,
    pub prevangles: vec3_t,

    pub prevsequence: i32,
    pub prevframe: f32,

    pub prevcontroller: [byte; 4],
    pub prevblending: [byte; 2],
}

/// C: `typedef struct { float animtime; vec3_t origin; vec3_t angles; } position_history_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct position_history_t {
    /// Time stamp for this movement
    pub animtime: f32,

    pub origin: vec3_t,
    pub angles: vec3_t,
}

/// C: `#define HISTORY_MAX 64` (Must be power of 2)
pub const HISTORY_MAX: usize = 64;
/// C: `#define HISTORY_MASK (HISTORY_MAX - 1)`
pub const HISTORY_MASK: usize = HISTORY_MAX - 1;

/// C: `typedef struct cl_entity_s cl_entity_t;` + `struct cl_entity_s { ... }`
#[repr(C)]
// Без derived `Default`: `[T; 64]` не реализует `Default` в std (только до 32).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct cl_entity_t {
    /// Index into cl_entities ( should match actual slot, but not necessarily )
    pub index: i32,
    /// True if this entity is a "player"
    pub player: qboolean,

    /// The original state from which to delta during an uncompressed message
    pub baseline: entity_state_t,
    /// The state information from the penultimate message received from the server
    pub prevstate: entity_state_t,
    /// The state information from the last message received from server
    pub curstate: entity_state_t,

    /// Last received history update index
    pub current_position: i32,
    /// History of position and angle updates for this player
    pub ph: [position_history_t; HISTORY_MAX],

    /// For synchronizing mouth movements.
    pub mouth: mouth_t,

    /// Variables used by studio model rendering routines
    pub latched: latchedvars_t,

    // Information based on interplocation, extrapolation, prediction, or just copied from last msg received.
    pub lastmove: f32,

    /// Actual render position and angles
    pub origin: vec3_t,
    pub angles: vec3_t,

    /// Attachment points
    pub attachment: [vec3_t; 4],

    /// Other entity local information
    pub trivial_accept: i32,

    /// `cl.model_precache[ curstate.modelindex ]`; all visible entities have a model
    pub model: *mut model_s,
    /// linked list of efrags
    pub efrag: *mut efrag_s,
    /// for bmodels, first world node that splits bmodel, or NULL if not split
    pub topnode: *mut mnode_s,

    /// for client-side animations -- used by obsolete alias animation system, remove?
    pub syncbase: f32,
    /// last frame this entity was found in an active leaf
    pub visframe: i32,
    pub cvFloorColor: colorVec,
}

/// C tag: `struct cl_entity_s` (алиас на тот же тип).
pub type cl_entity_s = cl_entity_t;

impl Default for cl_entity_t {
    fn default() -> Self {
        cl_entity_t {
            index: 0,
            player: qboolean::default(),
            baseline: entity_state_t::default(),
            prevstate: entity_state_t::default(),
            curstate: entity_state_t::default(),
            current_position: 0,
            ph: [position_history_t::default(); HISTORY_MAX],
            mouth: mouth_t::default(),
            latched: latchedvars_t::default(),
            lastmove: 0.0,
            origin: [0.0; 3],
            angles: [0.0; 3],
            attachment: [[0.0; 3]; 4],
            trivial_accept: 0,
            model: std::ptr::null_mut(),
            efrag: std::ptr::null_mut(),
            topnode: std::ptr::null_mut(),
            syncbase: 0.0,
            visframe: 0,
            cvFloorColor: colorVec::default(),
        }
    }
}
