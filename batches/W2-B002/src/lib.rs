//! Порт `xash3d/engine/edict.h` (42 строки) — структура сущности `edict_s`.
//!
//! В C `edict_s` здесь **полная** (не opaque): поля `free`, `serialnumber`,
//! `area`, `headnode`, `num_leafs`, `leafnums[MAX_ENT_LEAFS]`, `freetime`,
//! `pvPrivateData`, `v` — порядок, типы и размеры сохранены точно
//! (`#[repr(C)]`, 64-бит: `sizeof(edict_t) == 864`, `sizeof(entvars_t) == 720`).
//! Typedef `edict_t` в C живёт в `common/const.h`
//! (`typedef struct edict_s edict_t;`) — здесь alias.
//!
//! Dep-типы — DEDUP wave1F: канонические из `xtypes` (`qboolean`, `byte`,
//! `vec_t`/`Vec3`/`vec3_t`, `string_t`; `FALSE`/`TRUE` — алиасы `QFALSE`/`QTRUE`);
//! локально остались только отсутствующие в каноне `link_t`
//! (`struct link_s { prev, next }` — `common/const.h`) и `entvars_t` ниже.
//! - `entvars_t` — `engine/progdefs.h`: вложена в `edict_s` **по значению**,
//!   opaque-заглушка здесь невозможна (сломала бы размер/смещения), поэтому
//!   портирована целиком и тоже помечена dedup до интеграции с progdefs.
//!
//! `globalvars_t` из того же `progdefs.h` в `edict_s` не referenced —
//! не портируется (см. NEEDS в SUMMARY.md).
//!
//! Соответствие C → Rust: `int` → [`c_int`], `float` → [`c_float`],
//! `short` → [`c_short`], `void *` → `*mut c_void`, указатели `edict_t *` →
//! `*mut edict_t`. `qboolean` в C — `enum { false, true }` (4 байта,
//! в C++-сборке `int`) — здесь `#[repr(C)]` enum того же размера/значений.

#![allow(non_camel_case_types, non_snake_case)]

use std::os::raw::{c_float, c_int, c_short, c_void};

// ---- базовые типы из common/xash3d_types.h + const.h (DEDUP wave1F: canonical xtypes) ----
// DEDUP wave1F: `byte = u8`, `vec_t = f32`, `qboolean` (тот же 4-байтный
// `#[repr(C)]` enum `False=0`/`True=1`, `Default=False`, те же
// `From<bool>`/`From<qboolean> for bool` у канона), канонический
// `Vec3{x,y,z: f32}` `#[repr(C)]` (12 B, `const fn new` есть у канона; лишних
// inherent-impl сверх канона не было) + `vec3_t = Vec3`, `string_t = i32`
// (локальный был `c_int` — на целевой платформе тождествен `i32`, width та же)
// — идентичны локальным; локальные определения/impl'ы удалены → single
// `pub use xtypes::{...}`. `FALSE`/`TRUE` — канонические `QFALSE`/`QTRUE`
// под исходными именами этого заголовка.
pub use xtypes::{byte, qboolean, string_t, vec3_t, vec_t, Vec3, QFALSE as FALSE, QTRUE as TRUE};

// ---- типы из common/const.h (integrator: dedup; в каноне xtypes отсутствуют) ----

/// integrator: dedup — C: `typedef struct link_s { struct link_s *prev, *next; } link_t;`
/// Полное определение: `link_t` вложен в `edict_s` по значению.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct link_s {
    /// C: `struct link_s *prev`
    pub prev: *mut link_s,
    /// C: `struct link_s *next`
    pub next: *mut link_s,
}

/// integrator: dedup — C-typedef alias: `typedef struct link_s link_t;`
pub type link_t = link_s;

// ---- entvars_t из engine/progdefs.h (integrator: dedup) ----

/// integrator: dedup — C: `typedef struct entvars_s { ... } entvars_t;`
/// (`engine/progdefs.h`). Вложена в `edict_s` по значению, поэтому
/// портирована целиком (123 поля, порядок как в C); указатели на
/// `edict_t` — `*mut edict_t`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct entvars_t {
    /// C: `string_t classname;`
    pub classname: string_t,
    /// C: `string_t globalname;`
    pub globalname: string_t,

    /// C: `vec3_t origin;`
    pub origin: vec3_t,
    /// C: `vec3_t oldorigin;`
    pub oldorigin: vec3_t,
    /// C: `vec3_t velocity;`
    pub velocity: vec3_t,
    /// C: `vec3_t basevelocity;`
    pub basevelocity: vec3_t,
    // Base velocity that was passed in to server physics so client can
    // predict conveyors correctly. Server zeroes it, so we need to store here, too.
    /// C: `vec3_t clbasevelocity;`
    pub clbasevelocity: vec3_t,
    /// C: `vec3_t movedir;`
    pub movedir: vec3_t,

    /// C: `vec3_t angles;` — Model angles
    pub angles: vec3_t,
    /// C: `vec3_t avelocity;` — angle velocity (degrees per second)
    pub avelocity: vec3_t,
    /// C: `vec3_t punchangle;` — auto-decaying view angle adjustment
    pub punchangle: vec3_t,
    /// C: `vec3_t v_angle;` — Viewing angle (player only)
    pub v_angle: vec3_t,

    // For parametric entities
    /// C: `vec3_t endpos;`
    pub endpos: vec3_t,
    /// C: `vec3_t startpos;`
    pub startpos: vec3_t,
    /// C: `float impacttime;`
    pub impacttime: c_float,
    /// C: `float starttime;`
    pub starttime: c_float,

    /// C: `int fixangle;` — 0:nothing, 1:force view angles, 2:add avelocity
    pub fixangle: c_int,
    /// C: `float idealpitch;`
    pub idealpitch: c_float,
    /// C: `float pitch_speed;`
    pub pitch_speed: c_float,
    /// C: `float ideal_yaw;`
    pub ideal_yaw: c_float,
    /// C: `float yaw_speed;`
    pub yaw_speed: c_float,

    /// C: `int modelindex;`
    pub modelindex: c_int,

    /// C: `string_t model;`
    pub model: string_t,
    /// C: `int viewmodel;` — player's viewmodel
    pub viewmodel: c_int,
    /// C: `int weaponmodel;` — what other players see
    pub weaponmodel: c_int,

    /// C: `vec3_t absmin;` — BB max translated to world coord
    pub absmin: vec3_t,
    /// C: `vec3_t absmax;` — BB max translated to world coord
    pub absmax: vec3_t,
    /// C: `vec3_t mins;` — local BB min
    pub mins: vec3_t,
    /// C: `vec3_t maxs;` — local BB max
    pub maxs: vec3_t,
    /// C: `vec3_t size;` — maxs - mins
    pub size: vec3_t,

    /// C: `float ltime;`
    pub ltime: c_float,
    /// C: `float nextthink;`
    pub nextthink: c_float,

    /// C: `int movetype;`
    pub movetype: c_int,
    /// C: `int solid;`
    pub solid: c_int,

    /// C: `int skin;`
    pub skin: c_int,
    /// C: `int body;` — sub-model selection for studiomodels
    pub body: c_int,
    /// C: `int effects;`
    pub effects: c_int,
    /// C: `float gravity;` — % of "normal" gravity
    pub gravity: c_float,
    /// C: `float friction;` — inverse elasticity of MOVETYPE_BOUNCE
    pub friction: c_float,

    /// C: `int light_level;`
    pub light_level: c_int,

    /// C: `int sequence;` — animation sequence
    pub sequence: c_int,
    /// C: `int gaitsequence;` — movement animation sequence for player (0 for none)
    pub gaitsequence: c_int,
    /// C: `float frame;` — % playback position in animation sequences (0..255)
    pub frame: c_float,
    /// C: `float animtime;` — world time when frame was set
    pub animtime: c_float,
    /// C: `float framerate;` — animation playback rate (-8x to 8x)
    pub framerate: c_float,
    /// C: `byte controller[4];` — bone controller setting (0..255)
    pub controller: [byte; 4],
    /// C: `byte blending[2];` — blending amount between sub-sequences (0..255)
    pub blending: [byte; 2],

    /// C: `float scale;` — sprites and models rendering scale (0..255)
    pub scale: c_float,
    /// C: `int rendermode;`
    pub rendermode: c_int,
    /// C: `float renderamt;`
    pub renderamt: c_float,
    /// C: `vec3_t rendercolor;`
    pub rendercolor: vec3_t,
    /// C: `int renderfx;`
    pub renderfx: c_int,

    /// C: `float health;`
    pub health: c_float,
    /// C: `float frags;`
    pub frags: c_float,
    /// C: `int weapons;` — bit mask for available weapons
    pub weapons: c_int,
    /// C: `float takedamage;`
    pub takedamage: c_float,

    /// C: `int deadflag;`
    pub deadflag: c_int,
    /// C: `vec3_t view_ofs;` — eye position
    pub view_ofs: vec3_t,

    /// C: `int button;`
    pub button: c_int,
    /// C: `int impulse;`
    pub impulse: c_int,

    /// C: `edict_t *chain;` — Entity pointer when linked into a linked list
    pub chain: *mut edict_t,
    /// C: `edict_t *dmg_inflictor;`
    pub dmg_inflictor: *mut edict_t,
    /// C: `edict_t *enemy;`
    pub enemy: *mut edict_t,
    /// C: `edict_t *aiment;` — entity pointer when MOVETYPE_FOLLOW
    pub aiment: *mut edict_t,
    /// C: `edict_t *owner;`
    pub owner: *mut edict_t,
    /// C: `edict_t *groundentity;`
    pub groundentity: *mut edict_t,

    /// C: `int spawnflags;`
    pub spawnflags: c_int,
    /// C: `int flags;`
    pub flags: c_int,

    /// C: `int colormap;` — lowbyte topcolor, highbyte bottomcolor
    pub colormap: c_int,
    /// C: `int team;`
    pub team: c_int,

    /// C: `float max_health;`
    pub max_health: c_float,
    /// C: `float teleport_time;`
    pub teleport_time: c_float,
    /// C: `float armortype;`
    pub armortype: c_float,
    /// C: `float armorvalue;`
    pub armorvalue: c_float,
    /// C: `int waterlevel;`
    pub waterlevel: c_int,
    /// C: `int watertype;`
    pub watertype: c_int,

    /// C: `string_t target;`
    pub target: string_t,
    /// C: `string_t targetname;`
    pub targetname: string_t,
    /// C: `string_t netname;`
    pub netname: string_t,
    /// C: `string_t message;`
    pub message: string_t,

    /// C: `float dmg_take;`
    pub dmg_take: c_float,
    /// C: `float dmg_save;`
    pub dmg_save: c_float,
    /// C: `float dmg;`
    pub dmg: c_float,
    /// C: `float dmgtime;`
    pub dmgtime: c_float,

    /// C: `string_t noise;`
    pub noise: string_t,
    /// C: `string_t noise1;`
    pub noise1: string_t,
    /// C: `string_t noise2;`
    pub noise2: string_t,
    /// C: `string_t noise3;`
    pub noise3: string_t,

    /// C: `float speed;`
    pub speed: c_float,
    /// C: `float air_finished;`
    pub air_finished: c_float,
    /// C: `float pain_finished;`
    pub pain_finished: c_float,
    /// C: `float radsuit_finished;`
    pub radsuit_finished: c_float,

    /// C: `edict_t *pContainingEntity;`
    pub pContainingEntity: *mut edict_t,

    /// C: `int playerclass;`
    pub playerclass: c_int,
    /// C: `float maxspeed;`
    pub maxspeed: c_float,

    /// C: `float fov;`
    pub fov: c_float,
    /// C: `int weaponanim;`
    pub weaponanim: c_int,

    /// C: `int pushmsec;`
    pub pushmsec: c_int,

    /// C: `int bInDuck;`
    pub bInDuck: c_int,
    /// C: `int flTimeStepSound;`
    pub flTimeStepSound: c_int,
    /// C: `int flSwimTime;`
    pub flSwimTime: c_int,
    /// C: `int flDuckTime;`
    pub flDuckTime: c_int,
    /// C: `int iStepLeft;`
    pub iStepLeft: c_int,
    /// C: `float flFallVelocity;`
    pub flFallVelocity: c_float,

    /// C: `int gamestate;`
    pub gamestate: c_int,

    /// C: `int oldbuttons;`
    pub oldbuttons: c_int,

    /// C: `int groupinfo;`
    pub groupinfo: c_int,

    // For mods
    /// C: `int iuser1;`
    pub iuser1: c_int,
    /// C: `int iuser2;`
    pub iuser2: c_int,
    /// C: `int iuser3;`
    pub iuser3: c_int,
    /// C: `int iuser4;`
    pub iuser4: c_int,
    /// C: `float fuser1;`
    pub fuser1: c_float,
    /// C: `float fuser2;`
    pub fuser2: c_float,
    /// C: `float fuser3;`
    pub fuser3: c_float,
    /// C: `float fuser4;`
    pub fuser4: c_float,
    /// C: `vec3_t vuser1;`
    pub vuser1: vec3_t,
    /// C: `vec3_t vuser2;`
    pub vuser2: vec3_t,
    /// C: `vec3_t vuser3;`
    pub vuser3: vec3_t,
    /// C: `vec3_t vuser4;`
    pub vuser4: vec3_t,
    /// C: `edict_t *euser1;`
    pub euser1: *mut edict_t,
    /// C: `edict_t *euser2;`
    pub euser2: *mut edict_t,
    /// C: `edict_t *euser3;`
    pub euser3: *mut edict_t,
    /// C: `edict_t *euser4;`
    pub euser4: *mut edict_t,
}

// ---- edict.h: MAX_ENT_LEAFS + edict_s (полное определение) ----

/// C: `#define MAX_ENT_LEAFS 48`
pub const MAX_ENT_LEAFS: usize = 48;

/// Original C (`engine/edict.h`): `struct edict_s { ... };`
/// Полное определение (не opaque), `#[repr(C)]`, порядок полей как в C:
///
/// ```text
/// qboolean free;
/// int      serialnumber;
/// link_t   area;        // linked to a division node or leaf
/// int      headnode;    // -1 to use normal leaf check
/// int      num_leafs;
/// short    leafnums[MAX_ENT_LEAFS];
/// float    freetime;    // sv.time when the object was freed
/// void    *pvPrivateData; // Alloced and freed by engine, used by DLLs
/// entvars_t v;          // C exported fields from progs
/// // other fields from progs come immediately after
/// ```
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct edict_s {
    /// C: `qboolean free;`
    pub free: qboolean,
    /// C: `int serialnumber;`
    pub serialnumber: c_int,

    /// C: `link_t area;` — linked to a division node or leaf
    pub area: link_t,
    /// C: `int headnode;` — -1 to use normal leaf check
    pub headnode: c_int,

    /// C: `int num_leafs;`
    pub num_leafs: c_int,
    /// C: `short leafnums[MAX_ENT_LEAFS];`
    pub leafnums: [c_short; MAX_ENT_LEAFS],

    /// C: `float freetime;` — sv.time when the object was freed
    pub freetime: c_float,

    /// C: `void *pvPrivateData;` — Alloced and freed by engine, used by DLLs
    pub pvPrivateData: *mut c_void,
    /// C: `entvars_t v;` — C exported fields from progs
    pub v: entvars_t,

    // other fields from progs come immediately after
}

/// C-typedef alias (живёт в `common/const.h`):
/// `typedef struct edict_s edict_t;`
pub type edict_t = edict_s;

impl Default for edict_s {
    fn default() -> Self {
        // Вручную: `[c_short; 48]` не реализует `Default` (derive покрывает только <= 32).
        edict_s {
            free: qboolean::default(),
            serialnumber: 0,
            area: link_t::default(),
            headnode: 0,
            num_leafs: 0,
            leafnums: [0; MAX_ENT_LEAFS],
            freetime: 0.0,
            pvPrivateData: std::ptr::null_mut(),
            v: entvars_t::default(),
        }
    }
}
