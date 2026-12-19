//! Shared constants and tail types ported from `xash3d/common/const.h`.
//!
//! All `#define` constants from the C header are ported as `pub const`
//! with values preserved exactly (hex literals and `1 << n` shifts kept).
//! `(1U << n)` flags are `u32`; plain C `int` values are `i32`; the
//! `(float)` attenuation/volume values are `f32`. Anonymous C enums
//! (`kRender*`, `kRenderFx*`) become `K_RENDER_*` / `K_RENDER_FX_*`
//! `i32` consts, matching the naming in the main crate's `consts.rs`.
//!
//! No function-like macros exist in `const.h` (verified: no
//! `#define NAME(...)`); the include guard and the two commented-out
//! defines (`MOVETYPE_ANGLENOCLIP`, `MOVETYPE_ANGLECLIP`) are not ported.

#![allow(non_camel_case_types)]

// integrator: dedup with types.rs — local aliases for the types from the
// included `xash3d_types.h` that the structs below actually need.
// In the main crate `vec3_t` is `mathlib::Vec3`; locally (standalone,
// zero deps) it keeps the C definition `vec_t[3]`.

/// DEDUP wave1: `byte`/`vec_t`/`string_t`/`word` identical to canon
/// `xtypes` — local aliases removed, names preserved via re-export
/// (`string_t`/`word` were defined in the tail typedef block below;
/// re-exported here, order of `pub` items is irrelevant).
pub use xtypes::{byte, string_t, vec_t, word};

/// integrator: dedup with types.rs — C: `typedef vec_t vec3_t[3];`
/// KEPT local (DEDUP wave1): canon `vec3_t` is struct `Vec3 {x,y,z}`,
/// here a C array `[vec_t; 3]` (used by `plane_t`/`trace_t`) — not replaced.
pub type vec3_t = [vec_t; 3];
/// integrator: dedup with types.rs — C: `typedef enum { false, true } qboolean;`
/// KEPT local (DEDUP wave1): canon `qboolean` is a 4-byte `#[repr(C)]`
/// enum; this port is `bool` (used as `bool` by `trace_t`) — not replaced.
pub type qboolean = bool;

// ---- edict->flags (FL_*) ----

/// C: `FL_FLY`
pub const FL_FLY: u32 = 1 << 0;

/// C: `FL_SWIM`
pub const FL_SWIM: u32 = 1 << 1;

/// C: `FL_CONVEYOR`
pub const FL_CONVEYOR: u32 = 1 << 2;

/// C: `FL_CLIENT`
pub const FL_CLIENT: u32 = 1 << 3;

/// C: `FL_INWATER`
pub const FL_INWATER: u32 = 1 << 4;

/// C: `FL_MONSTER`
pub const FL_MONSTER: u32 = 1 << 5;

/// C: `FL_GODMODE`
pub const FL_GODMODE: u32 = 1 << 6;

/// C: `FL_NOTARGET`
pub const FL_NOTARGET: u32 = 1 << 7;

/// C: `FL_SKIPLOCALHOST`
pub const FL_SKIPLOCALHOST: u32 = 1 << 8;

/// C: `FL_ONGROUND`
pub const FL_ONGROUND: u32 = 1 << 9;

/// C: `FL_PARTIALGROUND`
pub const FL_PARTIALGROUND: u32 = 1 << 10;

/// C: `FL_WATERJUMP`
pub const FL_WATERJUMP: u32 = 1 << 11;

/// C: `FL_FROZEN`
pub const FL_FROZEN: u32 = 1 << 12;

/// C: `FL_FAKECLIENT`
pub const FL_FAKECLIENT: u32 = 1 << 13;

/// C: `FL_DUCKING`
pub const FL_DUCKING: u32 = 1 << 14;

/// C: `FL_FLOAT`
pub const FL_FLOAT: u32 = 1 << 15;

/// C: `FL_GRAPHED`
pub const FL_GRAPHED: u32 = 1 << 16;

/// C: `FL_IMMUNE_WATER`
pub const FL_IMMUNE_WATER: u32 = 1 << 17;

/// C: `FL_IMMUNE_SLIME`
pub const FL_IMMUNE_SLIME: u32 = 1 << 18;

/// C: `FL_IMMUNE_LAVA`
pub const FL_IMMUNE_LAVA: u32 = 1 << 19;

/// C: `FL_PROXY`
pub const FL_PROXY: u32 = 1 << 20;

/// C: `FL_ALWAYSTHINK`
pub const FL_ALWAYSTHINK: u32 = 1 << 21;

/// C: `FL_BASEVELOCITY`
pub const FL_BASEVELOCITY: u32 = 1 << 22;

/// C: `FL_MONSTERCLIP`
pub const FL_MONSTERCLIP: u32 = 1 << 23;

/// C: `FL_ONTRAIN`
pub const FL_ONTRAIN: u32 = 1 << 24;

/// C: `FL_WORLDBRUSH`
pub const FL_WORLDBRUSH: u32 = 1 << 25;

/// C: `FL_SPECTATOR`
pub const FL_SPECTATOR: u32 = 1 << 26;

/// C: `FL_CUSTOMENTITY`
pub const FL_CUSTOMENTITY: u32 = 1 << 29;

/// C: `FL_KILLME`
pub const FL_KILLME: u32 = 1 << 30;

/// C: `FL_DORMANT`
pub const FL_DORMANT: u32 = 1 << 31;

// ---- globalvars_t.trace_flags (FTRACE_*) ----

/// C: `FTRACE_SIMPLEBOX`
pub const FTRACE_SIMPLEBOX: u32 = 1 << 0;

/// C: `FTRACE_IGNORE_GLASS`
pub const FTRACE_IGNORE_GLASS: u32 = 1 << 1;

// ---- walkmove modes ----

/// C: `WALKMOVE_NORMAL`
pub const WALKMOVE_NORMAL: i32 = 0;

/// C: `WALKMOVE_WORLDONLY`
pub const WALKMOVE_WORLDONLY: i32 = 1;

/// C: `WALKMOVE_CHECKONLY`
pub const WALKMOVE_CHECKONLY: i32 = 2;

// ---- edict->movetype values ----

/// C: `MOVETYPE_NONE`
pub const MOVETYPE_NONE: i32 = 0;

/// C: `MOVETYPE_WALK`
pub const MOVETYPE_WALK: i32 = 3;

/// C: `MOVETYPE_STEP`
pub const MOVETYPE_STEP: i32 = 4;

/// C: `MOVETYPE_FLY`
pub const MOVETYPE_FLY: i32 = 5;

/// C: `MOVETYPE_TOSS`
pub const MOVETYPE_TOSS: i32 = 6;

/// C: `MOVETYPE_PUSH`
pub const MOVETYPE_PUSH: i32 = 7;

/// C: `MOVETYPE_NOCLIP`
pub const MOVETYPE_NOCLIP: i32 = 8;

/// C: `MOVETYPE_FLYMISSILE`
pub const MOVETYPE_FLYMISSILE: i32 = 9;

/// C: `MOVETYPE_BOUNCE`
pub const MOVETYPE_BOUNCE: i32 = 10;

/// C: `MOVETYPE_BOUNCEMISSILE`
pub const MOVETYPE_BOUNCEMISSILE: i32 = 11;

/// C: `MOVETYPE_FOLLOW`
pub const MOVETYPE_FOLLOW: i32 = 12;

/// C: `MOVETYPE_PUSHSTEP`
pub const MOVETYPE_PUSHSTEP: i32 = 13;

/// C: `MOVETYPE_COMPOUND`
pub const MOVETYPE_COMPOUND: i32 = 14;

// ---- edict->solid values ----

/// C: `SOLID_NOT`
pub const SOLID_NOT: i32 = 0;

/// C: `SOLID_TRIGGER`
pub const SOLID_TRIGGER: i32 = 1;

/// C: `SOLID_BBOX`
pub const SOLID_BBOX: i32 = 2;

/// C: `SOLID_SLIDEBOX`
pub const SOLID_SLIDEBOX: i32 = 3;

/// C: `SOLID_BSP`
pub const SOLID_BSP: i32 = 4;

/// C: `SOLID_CUSTOM`
pub const SOLID_CUSTOM: i32 = 5;

// ---- edict->deadflag values ----

/// C: `DEAD_NO`
pub const DEAD_NO: i32 = 0;

/// C: `DEAD_DYING`
pub const DEAD_DYING: i32 = 1;

/// C: `DEAD_DEAD`
pub const DEAD_DEAD: i32 = 2;

/// C: `DEAD_RESPAWNABLE`
pub const DEAD_RESPAWNABLE: i32 = 3;

/// C: `DEAD_DISCARDBODY`
pub const DEAD_DISCARDBODY: i32 = 4;

// ---- damage values ----

/// C: `DAMAGE_NO`
pub const DAMAGE_NO: i32 = 0;

/// C: `DAMAGE_YES`
pub const DAMAGE_YES: i32 = 1;

/// C: `DAMAGE_AIM`
pub const DAMAGE_AIM: i32 = 2;

// ---- entity effects (EF_*) ----

/// C: `EF_BRIGHTFIELD`
pub const EF_BRIGHTFIELD: i32 = 1;

/// C: `EF_MUZZLEFLASH`
pub const EF_MUZZLEFLASH: i32 = 2;

/// C: `EF_BRIGHTLIGHT`
pub const EF_BRIGHTLIGHT: i32 = 4;

/// C: `EF_DIMLIGHT`
pub const EF_DIMLIGHT: i32 = 8;

/// C: `EF_INVLIGHT`
pub const EF_INVLIGHT: i32 = 16;

/// C: `EF_NOINTERP`
pub const EF_NOINTERP: i32 = 32;

/// C: `EF_LIGHT`
pub const EF_LIGHT: i32 = 64;

/// C: `EF_NODRAW`
pub const EF_NODRAW: i32 = 128;

/// C: `EF_NIGHTVISION`
pub const EF_NIGHTVISION: i32 = 256;

/// C: `EF_SNIPERLASER`
pub const EF_SNIPERLASER: i32 = 512;

/// C: `EF_FIBERCAMERA`
pub const EF_FIBERCAMERA: i32 = 1024;

/// C: `EF_NOREFLECT`
pub const EF_NOREFLECT: u32 = 1 << 24;

/// C: `EF_REFLECTONLY`
pub const EF_REFLECTONLY: u32 = 1 << 25;

/// C: `EF_NOWATERCSG`
pub const EF_NOWATERCSG: u32 = 1 << 26;

/// C: `EF_FULLBRIGHT`
pub const EF_FULLBRIGHT: u32 = 1 << 27;

/// C: `EF_NOSHADOW`
pub const EF_NOSHADOW: u32 = 1 << 28;

/// C: `EF_MERGE_VISIBILITY`
pub const EF_MERGE_VISIBILITY: u32 = 1 << 29;

/// C: `EF_REQUEST_PHS`
pub const EF_REQUEST_PHS: u32 = 1 << 30;

// ---- entity flags ----

/// C: `EFLAG_SLERP`
pub const EFLAG_SLERP: i32 = 1;

// ---- temp entity events (TE_*) ----

/// C: `TE_BEAMPOINTS`
pub const TE_BEAMPOINTS: i32 = 0;

/// C: `TE_BEAMENTPOINT`
pub const TE_BEAMENTPOINT: i32 = 1;

/// C: `TE_GUNSHOT`
pub const TE_GUNSHOT: i32 = 2;

/// C: `TE_EXPLOSION`
pub const TE_EXPLOSION: i32 = 3;

// ---- TE_EXPLOSION flags ----

/// C: `TE_EXPLFLAG_NONE`
pub const TE_EXPLFLAG_NONE: i32 = 0;

/// C: `TE_EXPLFLAG_NOADDITIVE`
pub const TE_EXPLFLAG_NOADDITIVE: i32 = 1;

/// C: `TE_EXPLFLAG_NODLIGHTS`
pub const TE_EXPLFLAG_NODLIGHTS: i32 = 2;

/// C: `TE_EXPLFLAG_NOSOUND`
pub const TE_EXPLFLAG_NOSOUND: i32 = 4;

/// C: `TE_EXPLFLAG_NOPARTICLES`
pub const TE_EXPLFLAG_NOPARTICLES: i32 = 8;

/// C: `TE_EXPLFLAG_DRAWALPHA`
pub const TE_EXPLFLAG_DRAWALPHA: i32 = 16;

/// C: `TE_EXPLFLAG_ROTATE`
pub const TE_EXPLFLAG_ROTATE: i32 = 32;

/// C: `TE_TAREXPLOSION`
pub const TE_TAREXPLOSION: i32 = 4;

/// C: `TE_SMOKE`
pub const TE_SMOKE: i32 = 5;

/// C: `TE_TRACER`
pub const TE_TRACER: i32 = 6;

/// C: `TE_LIGHTNING`
pub const TE_LIGHTNING: i32 = 7;

/// C: `TE_BEAMENTS`
pub const TE_BEAMENTS: i32 = 8;

/// C: `TE_SPARKS`
pub const TE_SPARKS: i32 = 9;

/// C: `TE_LAVASPLASH`
pub const TE_LAVASPLASH: i32 = 10;

/// C: `TE_TELEPORT`
pub const TE_TELEPORT: i32 = 11;

/// C: `TE_EXPLOSION2`
pub const TE_EXPLOSION2: i32 = 12;

/// C: `TE_BSPDECAL`
pub const TE_BSPDECAL: i32 = 13;

/// C: `TE_IMPLOSION`
pub const TE_IMPLOSION: i32 = 14;

/// C: `TE_SPRITETRAIL`
pub const TE_SPRITETRAIL: i32 = 15;

/// C: `TE_BEAM`
pub const TE_BEAM: i32 = 16;

/// C: `TE_SPRITE`
pub const TE_SPRITE: i32 = 17;

/// C: `TE_BEAMSPRITE`
pub const TE_BEAMSPRITE: i32 = 18;

/// C: `TE_BEAMTORUS`
pub const TE_BEAMTORUS: i32 = 19;

/// C: `TE_BEAMDISK`
pub const TE_BEAMDISK: i32 = 20;

/// C: `TE_BEAMCYLINDER`
pub const TE_BEAMCYLINDER: i32 = 21;

/// C: `TE_BEAMFOLLOW`
pub const TE_BEAMFOLLOW: i32 = 22;

/// C: `TE_GLOWSPRITE`
pub const TE_GLOWSPRITE: i32 = 23;

/// C: `TE_BEAMRING`
pub const TE_BEAMRING: i32 = 24;

/// C: `TE_STREAK_SPLASH`
pub const TE_STREAK_SPLASH: i32 = 25;

/// C: `TE_BEAMHOSE`
pub const TE_BEAMHOSE: i32 = 26;

/// C: `TE_DLIGHT`
pub const TE_DLIGHT: i32 = 27;

/// C: `TE_ELIGHT`
pub const TE_ELIGHT: i32 = 28;

/// C: `TE_TEXTMESSAGE`
pub const TE_TEXTMESSAGE: i32 = 29;

/// C: `TE_LINE`
pub const TE_LINE: i32 = 30;

/// C: `TE_BOX`
pub const TE_BOX: i32 = 31;

/// C: `TE_KILLBEAM`
pub const TE_KILLBEAM: i32 = 99;

/// C: `TE_LARGEFUNNEL`
pub const TE_LARGEFUNNEL: i32 = 100;

/// C: `TE_BLOODSTREAM`
pub const TE_BLOODSTREAM: i32 = 101;

/// C: `TE_SHOWLINE`
pub const TE_SHOWLINE: i32 = 102;

/// C: `TE_BLOOD`
pub const TE_BLOOD: i32 = 103;

/// C: `TE_DECAL`
pub const TE_DECAL: i32 = 104;

/// C: `TE_FIZZ`
pub const TE_FIZZ: i32 = 105;

/// C: `TE_MODEL`
pub const TE_MODEL: i32 = 106;

/// C: `TE_EXPLODEMODEL`
pub const TE_EXPLODEMODEL: i32 = 107;

/// C: `TE_BREAKMODEL`
pub const TE_BREAKMODEL: i32 = 108;

/// C: `TE_GUNSHOTDECAL`
pub const TE_GUNSHOTDECAL: i32 = 109;

/// C: `TE_SPRITE_SPRAY`
pub const TE_SPRITE_SPRAY: i32 = 110;

/// C: `TE_ARMOR_RICOCHET`
pub const TE_ARMOR_RICOCHET: i32 = 111;

/// C: `TE_PLAYERDECAL`
pub const TE_PLAYERDECAL: i32 = 112;

/// C: `TE_BUBBLES`
pub const TE_BUBBLES: i32 = 113;

/// C: `TE_BUBBLETRAIL`
pub const TE_BUBBLETRAIL: i32 = 114;

/// C: `TE_BLOODSPRITE`
pub const TE_BLOODSPRITE: i32 = 115;

/// C: `TE_WORLDDECAL`
pub const TE_WORLDDECAL: i32 = 116;

/// C: `TE_WORLDDECALHIGH`
pub const TE_WORLDDECALHIGH: i32 = 117;

/// C: `TE_DECALHIGH`
pub const TE_DECALHIGH: i32 = 118;

/// C: `TE_PROJECTILE`
pub const TE_PROJECTILE: i32 = 119;

/// C: `TE_SPRAY`
pub const TE_SPRAY: i32 = 120;

/// C: `TE_PLAYERSPRITES`
pub const TE_PLAYERSPRITES: i32 = 121;

/// C: `TE_PARTICLEBURST`
pub const TE_PARTICLEBURST: i32 = 122;

/// C: `TE_FIREFIELD`
pub const TE_FIREFIELD: i32 = 123;

// ---- TE_FIREFIELD flags (TEFIRE_FLAG_*) ----

/// C: `TEFIRE_FLAG_ALLFLOAT`
pub const TEFIRE_FLAG_ALLFLOAT: i32 = 1;

/// C: `TEFIRE_FLAG_SOMEFLOAT`
pub const TEFIRE_FLAG_SOMEFLOAT: i32 = 2;

/// C: `TEFIRE_FLAG_LOOP`
pub const TEFIRE_FLAG_LOOP: i32 = 4;

/// C: `TEFIRE_FLAG_ALPHA`
pub const TEFIRE_FLAG_ALPHA: i32 = 8;

/// C: `TEFIRE_FLAG_PLANAR`
pub const TEFIRE_FLAG_PLANAR: i32 = 16;

/// C: `TEFIRE_FLAG_ADDITIVE`
pub const TEFIRE_FLAG_ADDITIVE: i32 = 32;

/// C: `TE_PLAYERATTACHMENT`
pub const TE_PLAYERATTACHMENT: i32 = 124;

/// C: `TE_KILLPLAYERATTACHMENTS`
pub const TE_KILLPLAYERATTACHMENTS: i32 = 125;

/// C: `TE_MULTIGUNSHOT`
pub const TE_MULTIGUNSHOT: i32 = 126;

/// C: `TE_USERTRACER`
pub const TE_USERTRACER: i32 = 127;

// ---- message destinations (MSG_*) ----

/// C: `MSG_BROADCAST`
pub const MSG_BROADCAST: i32 = 0;

/// C: `MSG_ONE`
pub const MSG_ONE: i32 = 1;

/// C: `MSG_ALL`
pub const MSG_ALL: i32 = 2;

/// C: `MSG_INIT`
pub const MSG_INIT: i32 = 3;

/// C: `MSG_PVS`
pub const MSG_PVS: i32 = 4;

/// C: `MSG_PAS`
pub const MSG_PAS: i32 = 5;

/// C: `MSG_PVS_R`
pub const MSG_PVS_R: i32 = 6;

/// C: `MSG_PAS_R`
pub const MSG_PAS_R: i32 = 7;

/// C: `MSG_ONE_UNRELIABLE`
pub const MSG_ONE_UNRELIABLE: i32 = 8;

/// C: `MSG_SPEC`
pub const MSG_SPEC: i32 = 9;

// ---- contents of a spot in the world ----

/// C: `CONTENTS_EMPTY`
pub const CONTENTS_EMPTY: i32 = -1;

/// C: `CONTENTS_SOLID`
pub const CONTENTS_SOLID: i32 = -2;

/// C: `CONTENTS_WATER`
pub const CONTENTS_WATER: i32 = -3;

/// C: `CONTENTS_SLIME`
pub const CONTENTS_SLIME: i32 = -4;

/// C: `CONTENTS_LAVA`
pub const CONTENTS_LAVA: i32 = -5;

/// C: `CONTENTS_SKY`
pub const CONTENTS_SKY: i32 = -6;

/// C: `CONTENTS_ORIGIN`
pub const CONTENTS_ORIGIN: i32 = -7;

/// C: `CONTENTS_CLIP`
pub const CONTENTS_CLIP: i32 = -8;

/// C: `CONTENTS_CURRENT_0`
pub const CONTENTS_CURRENT_0: i32 = -9;

/// C: `CONTENTS_CURRENT_90`
pub const CONTENTS_CURRENT_90: i32 = -10;

/// C: `CONTENTS_CURRENT_180`
pub const CONTENTS_CURRENT_180: i32 = -11;

/// C: `CONTENTS_CURRENT_270`
pub const CONTENTS_CURRENT_270: i32 = -12;

/// C: `CONTENTS_CURRENT_UP`
pub const CONTENTS_CURRENT_UP: i32 = -13;

/// C: `CONTENTS_CURRENT_DOWN`
pub const CONTENTS_CURRENT_DOWN: i32 = -14;

/// C: `CONTENTS_TRANSLUCENT`
pub const CONTENTS_TRANSLUCENT: i32 = -15;

/// C: `CONTENTS_LADDER`
pub const CONTENTS_LADDER: i32 = -16;

/// C: `CONTENT_FLYFIELD`
pub const CONTENT_FLYFIELD: i32 = -17;

/// C: `CONTENT_GRAVITY_FLYFIELD`
pub const CONTENT_GRAVITY_FLYFIELD: i32 = -18;

/// C: `CONTENT_FOG`
pub const CONTENT_FOG: i32 = -19;

/// C: `CONTENT_EMPTY`
pub const CONTENT_EMPTY: i32 = -1;

/// C: `CONTENT_SOLID`
pub const CONTENT_SOLID: i32 = -2;

/// C: `CONTENT_WATER`
pub const CONTENT_WATER: i32 = -3;

/// C: `CONTENT_SLIME`
pub const CONTENT_SLIME: i32 = -4;

/// C: `CONTENT_LAVA`
pub const CONTENT_LAVA: i32 = -5;

/// C: `CONTENT_SKY`
pub const CONTENT_SKY: i32 = -6;

// ---- channels ----

/// C: `CHAN_AUTO`
pub const CHAN_AUTO: i32 = 0;

/// C: `CHAN_WEAPON`
pub const CHAN_WEAPON: i32 = 1;

/// C: `CHAN_VOICE`
pub const CHAN_VOICE: i32 = 2;

/// C: `CHAN_ITEM`
pub const CHAN_ITEM: i32 = 3;

/// C: `CHAN_BODY`
pub const CHAN_BODY: i32 = 4;

/// C: `CHAN_STREAM`
pub const CHAN_STREAM: i32 = 5;

/// C: `CHAN_STATIC`
pub const CHAN_STATIC: i32 = 6;

/// C: `CHAN_NETWORKVOICE_BASE`
pub const CHAN_NETWORKVOICE_BASE: i32 = 7;

/// C: `CHAN_NETWORKVOICE_END`
pub const CHAN_NETWORKVOICE_END: i32 = 500;

/// C: `CHAN_BOT`
pub const CHAN_BOT: i32 = 501;

// ---- attenuation values ----

/// C: `ATTN_NONE`
pub const ATTN_NONE: f32 = 0.0;

/// C: `ATTN_NORM`
pub const ATTN_NORM: f32 = 0.8;

/// C: `ATTN_IDLE`
pub const ATTN_IDLE: f32 = 2.0;

/// C: `ATTN_STATIC`
pub const ATTN_STATIC: f32 = 1.25;

// ---- pitch values ----

/// C: `PITCH_NORM`
pub const PITCH_NORM: i32 = 100;

/// C: `PITCH_LOW`
pub const PITCH_LOW: i32 = 95;

/// C: `PITCH_HIGH`
pub const PITCH_HIGH: i32 = 120;

// ---- volume values ----

/// C: `VOL_NORM`
pub const VOL_NORM: f32 = 1.0;

// ---- plats ----

/// C: `PLAT_LOW_TRIGGER`
pub const PLAT_LOW_TRIGGER: i32 = 1;

// ---- trains ----

/// C: `SF_TRAIN_WAIT_RETRIGGER`
pub const SF_TRAIN_WAIT_RETRIGGER: i32 = 1;

/// C: `SF_TRAIN_START_ON`
pub const SF_TRAIN_START_ON: i32 = 4;

/// C: `SF_TRAIN_PASSABLE`
pub const SF_TRAIN_PASSABLE: i32 = 8;

// ---- buttons (IN_*) ----

/// C: `IN_ATTACK`
pub const IN_ATTACK: u32 = 1 << 0;

/// C: `IN_JUMP`
pub const IN_JUMP: u32 = 1 << 1;

/// C: `IN_DUCK`
pub const IN_DUCK: u32 = 1 << 2;

/// C: `IN_FORWARD`
pub const IN_FORWARD: u32 = 1 << 3;

/// C: `IN_BACK`
pub const IN_BACK: u32 = 1 << 4;

/// C: `IN_USE`
pub const IN_USE: u32 = 1 << 5;

/// C: `IN_CANCEL`
pub const IN_CANCEL: u32 = 1 << 6;

/// C: `IN_LEFT`
pub const IN_LEFT: u32 = 1 << 7;

/// C: `IN_RIGHT`
pub const IN_RIGHT: u32 = 1 << 8;

/// C: `IN_MOVELEFT`
pub const IN_MOVELEFT: u32 = 1 << 9;

/// C: `IN_MOVERIGHT`
pub const IN_MOVERIGHT: u32 = 1 << 10;

/// C: `IN_ATTACK2`
pub const IN_ATTACK2: u32 = 1 << 11;

/// C: `IN_RUN`
pub const IN_RUN: u32 = 1 << 12;

/// C: `IN_RELOAD`
pub const IN_RELOAD: u32 = 1 << 13;

/// C: `IN_ALT1`
pub const IN_ALT1: u32 = 1 << 14;

/// C: `IN_SCORE`
pub const IN_SCORE: u32 = 1 << 15;

// ---- break model defines ----

/// C: `BREAK_TYPEMASK`
pub const BREAK_TYPEMASK: i32 = 0x4F;

/// C: `BREAK_GLASS`
pub const BREAK_GLASS: i32 = 0x01;

/// C: `BREAK_METAL`
pub const BREAK_METAL: i32 = 0x02;

/// C: `BREAK_FLESH`
pub const BREAK_FLESH: i32 = 0x04;

/// C: `BREAK_WOOD`
pub const BREAK_WOOD: i32 = 0x08;

/// C: `BREAK_SMOKE`
pub const BREAK_SMOKE: i32 = 0x10;

/// C: `BREAK_TRANS`
pub const BREAK_TRANS: i32 = 0x20;

/// C: `BREAK_CONCRETE`
pub const BREAK_CONCRETE: i32 = 0x40;

/// C: `BREAK_2`
pub const BREAK_2: i32 = 0x80;

// ---- colliding temp entity sounds (BOUNCE_*, alias BREAK_* where C does) ----

/// C: `BOUNCE_GLASS`
pub const BOUNCE_GLASS: i32 = BREAK_GLASS;

/// C: `BOUNCE_METAL`
pub const BOUNCE_METAL: i32 = BREAK_METAL;

/// C: `BOUNCE_FLESH`
pub const BOUNCE_FLESH: i32 = BREAK_FLESH;

/// C: `BOUNCE_WOOD`
pub const BOUNCE_WOOD: i32 = BREAK_WOOD;

/// C: `BOUNCE_SHRAP`
pub const BOUNCE_SHRAP: i32 = 0x10;

/// C: `BOUNCE_SHELL`
pub const BOUNCE_SHELL: i32 = 0x20;

/// C: `BOUNCE_CONCRETE`
pub const BOUNCE_CONCRETE: i32 = BREAK_CONCRETE;

/// C: `BOUNCE_SHOTSHELL`
pub const BOUNCE_SHOTSHELL: i32 = 0x80;

// ---- temp entity bounce sound types ----

/// C: `TE_BOUNCE_NULL`
pub const TE_BOUNCE_NULL: i32 = 0;

/// C: `TE_BOUNCE_SHELL`
pub const TE_BOUNCE_SHELL: i32 = 1;

/// C: `TE_BOUNCE_SHOTSHELL`
pub const TE_BOUNCE_SHOTSHELL: i32 = 2;

// ---- rendering enums (anonymous C enums) ----

/// C: `kRenderNormal`
pub const K_RENDER_NORMAL: i32 = 0;
/// C: `kRenderTransColor`
pub const K_RENDER_TRANS_COLOR: i32 = 1;
/// C: `kRenderTransTexture`
pub const K_RENDER_TRANS_TEXTURE: i32 = 2;
/// C: `kRenderGlow`
pub const K_RENDER_GLOW: i32 = 3;
/// C: `kRenderTransAlpha`
pub const K_RENDER_TRANS_ALPHA: i32 = 4;
/// C: `kRenderTransAdd`
pub const K_RENDER_TRANS_ADD: i32 = 5;
/// C: `kRenderWorldGlow`
pub const K_RENDER_WORLD_GLOW: i32 = 6;

/// C: `kRenderFxNone`
pub const K_RENDER_FX_NONE: i32 = 0;
/// C: `kRenderFxPulseSlow`
pub const K_RENDER_FX_PULSE_SLOW: i32 = 1;
/// C: `kRenderFxPulseFast`
pub const K_RENDER_FX_PULSE_FAST: i32 = 2;
/// C: `kRenderFxPulseSlowWide`
pub const K_RENDER_FX_PULSE_SLOW_WIDE: i32 = 3;
/// C: `kRenderFxPulseFastWide`
pub const K_RENDER_FX_PULSE_FAST_WIDE: i32 = 4;
/// C: `kRenderFxFadeSlow`
pub const K_RENDER_FX_FADE_SLOW: i32 = 5;
/// C: `kRenderFxFadeFast`
pub const K_RENDER_FX_FADE_FAST: i32 = 6;
/// C: `kRenderFxSolidSlow`
pub const K_RENDER_FX_SOLID_SLOW: i32 = 7;
/// C: `kRenderFxSolidFast`
pub const K_RENDER_FX_SOLID_FAST: i32 = 8;
/// C: `kRenderFxStrobeSlow`
pub const K_RENDER_FX_STROBE_SLOW: i32 = 9;
/// C: `kRenderFxStrobeFast`
pub const K_RENDER_FX_STROBE_FAST: i32 = 10;
/// C: `kRenderFxStrobeFaster`
pub const K_RENDER_FX_STROBE_FASTER: i32 = 11;
/// C: `kRenderFxFlickerSlow`
pub const K_RENDER_FX_FLICKER_SLOW: i32 = 12;
/// C: `kRenderFxFlickerFast`
pub const K_RENDER_FX_FLICKER_FAST: i32 = 13;
/// C: `kRenderFxNoDissipation`
pub const K_RENDER_FX_NO_DISSIPATION: i32 = 14;
/// C: `kRenderFxDistort`
pub const K_RENDER_FX_DISTORT: i32 = 15;
/// C: `kRenderFxHologram`
pub const K_RENDER_FX_HOLOGRAM: i32 = 16;
/// C: `kRenderFxDeadPlayer`
pub const K_RENDER_FX_DEAD_PLAYER: i32 = 17;
/// C: `kRenderFxExplode`
pub const K_RENDER_FX_EXPLODE: i32 = 18;
/// C: `kRenderFxGlowShell`
pub const K_RENDER_FX_GLOW_SHELL: i32 = 19;
/// C: `kRenderFxClampMinScale`
pub const K_RENDER_FX_CLAMP_MIN_SCALE: i32 = 20;
/// C: `kRenderFxLightMultiplier`
pub const K_RENDER_FX_LIGHT_MULTIPLIER: i32 = 21;

// ---- tail typedefs / structs (after `#include "xash3d_types.h"` in C) ----

/// C: `typedef int func_t;` (integrator: dedup with types.rs)
/// KEPT local (DEDUP wave1): no `func_t` in canon `xtypes` — no replacement.
pub type func_t = i32;
// `string_t` / `word` (C tail typedefs): DEDUP wave1 — identical to canon
// `xtypes::{string_t, word}`, re-exported at the top of this file.

/// C: `typedef struct { byte r, g, b; } color24;`
/// KEPT local (DEDUP wave1): canon `color24` is flat `[u8; 3]`, here a
/// named-field struct — different type shape, not replaced.
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct color24 {
    pub r: byte,
    pub g: byte,
    pub b: byte,
}

/// C: `typedef struct { unsigned r, g, b, a; } colorVec;`
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct colorVec {
    pub r: u32,
    pub g: u32,
    pub b: u32,
    pub a: u32,
}

/// C: `typedef struct link_s { struct link_s *prev, *next; } link_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct link_t {
    pub prev: *mut link_t,
    pub next: *mut link_t,
}

impl Default for link_t {
    fn default() -> Self {
        Self {
            prev: std::ptr::null_mut(),
            next: std::ptr::null_mut(),
        }
    }
}

/// C: `typedef struct edict_s edict_t;` — incomplete/opaque in C.
#[allow(dead_code)]
pub struct edict_t {
    _opaque: (),
}

/// C: `typedef struct { vec3_t normal; float dist; } plane_t;`
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct plane_t {
    pub normal: vec3_t,
    pub dist: f32,
}

/// C: `typedef struct { qboolean allsolid, startsolid, inopen, inwater;
/// float fraction; vec3_t endpos; plane_t plane; edict_t *ent;
/// int hitgroup; } trace_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct trace_t {
    pub allsolid: qboolean,
    pub startsolid: qboolean,
    pub inopen: qboolean,
    pub inwater: qboolean,
    pub fraction: f32,
    pub endpos: vec3_t,
    pub plane: plane_t,
    pub ent: *mut edict_t,
    pub hitgroup: i32,
}

impl Default for trace_t {
    fn default() -> Self {
        Self {
            allsolid: false,
            startsolid: false,
            inopen: false,
            inwater: false,
            fraction: 0.0,
            endpos: [0.0; 3],
            plane: plane_t::default(),
            ent: std::ptr::null_mut(),
            hitgroup: 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_groups_spot_values() {
        assert_eq!(FL_FLY, 1 << 0);
        assert_eq!(FL_ONGROUND, 1 << 9);
        assert_eq!(FL_SPECTATOR, 1 << 26);
        // C skips bits 27/28: next defined flag is 1U << 29.
        assert_eq!(FL_CUSTOMENTITY, 1 << 29);
        assert_eq!(FL_DORMANT, 0x8000_0000);
        assert_eq!(FTRACE_IGNORE_GLASS, 1 << 1);
        assert_eq!(WALKMOVE_CHECKONLY, 2);
        assert_eq!(MOVETYPE_NONE, 0);
        assert_eq!(MOVETYPE_WALK, 3); // 1 and 2 commented out in C
        assert_eq!(MOVETYPE_COMPOUND, 14);
        assert_eq!(SOLID_CUSTOM, 5);
        assert_eq!(DEAD_DISCARDBODY, 4);
        assert_eq!(DAMAGE_AIM, 2);
    }

    #[test]
    fn effects_and_temp_entities() {
        assert_eq!(EF_BRIGHTFIELD, 1);
        assert_eq!(EF_FIBERCAMERA, 1024);
        assert_eq!(EF_NOREFLECT, 1 << 24);
        assert_eq!(EF_REQUEST_PHS, 1 << 30);
        assert_eq!(EFLAG_SLERP, 1);
        assert_eq!(TE_BEAMPOINTS, 0);
        assert_eq!(TE_EXPLFLAG_ROTATE, 32);
        assert_eq!(TE_BEAM, 16);
        assert_eq!(TE_BOX, 31);
        assert_eq!(TE_KILLBEAM, 99);
        assert_eq!(TE_LARGEFUNNEL, 100);
        assert_eq!(TE_USERTRACER, 127);
        assert_eq!(TEFIRE_FLAG_ALLFLOAT, 1);
        assert_eq!(TEFIRE_FLAG_ADDITIVE, 32);
        assert_eq!(TE_BOUNCE_SHOTSHELL, 2);
    }

    #[test]
    fn msg_contents_channels_and_last_groups() {
        assert_eq!(MSG_BROADCAST, 0);
        assert_eq!(MSG_SPEC, 9);
        assert_eq!(CONTENTS_EMPTY, -1);
        assert_eq!(CONTENTS_LADDER, -16);
        assert_eq!(CONTENT_FLYFIELD, -17);
        assert_eq!(CONTENT_FOG, -19);
        assert_eq!(CONTENT_EMPTY, CONTENTS_EMPTY);
        assert_eq!(CHAN_NETWORKVOICE_BASE, 7);
        assert_eq!(CHAN_NETWORKVOICE_END, 500);
        assert_eq!(CHAN_BOT, 501);
        assert_eq!(ATTN_NONE, 0.0);
        assert_eq!(ATTN_NORM, 0.8);
        assert_eq!(ATTN_IDLE, 2.0);
        assert_eq!(ATTN_STATIC, 1.25);
        assert_eq!(PITCH_NORM, 100);
        assert_eq!(PITCH_HIGH, 120);
        assert_eq!(VOL_NORM, 1.0);
        assert_eq!(PLAT_LOW_TRIGGER, 1);
        assert_eq!(SF_TRAIN_START_ON, 4);
        assert_eq!(SF_TRAIN_PASSABLE, 8);
        assert_eq!(IN_ATTACK, 1 << 0);
        assert_eq!(IN_SCORE, 1 << 15);
        assert_eq!(BREAK_TYPEMASK, 0x4F);
        assert_eq!(BREAK_GLASS, 0x01);
        assert_eq!(BREAK_2, 0x80);
        assert_eq!(BOUNCE_GLASS, BREAK_GLASS);
        assert_eq!(BOUNCE_FLESH, BREAK_FLESH);
        assert_eq!(BOUNCE_CONCRETE, BREAK_CONCRETE);
        assert_eq!(BOUNCE_SHRAP, 0x10);
        assert_eq!(BOUNCE_SHOTSHELL, 0x80);
    }

    #[test]
    fn rendering_enums() {
        assert_eq!(K_RENDER_NORMAL, 0);
        assert_eq!(K_RENDER_TRANS_ADD, 5);
        assert_eq!(K_RENDER_WORLD_GLOW, 6);
        assert_eq!(K_RENDER_FX_NONE, 0);
        assert_eq!(K_RENDER_FX_HOLOGRAM, 16);
        assert_eq!(K_RENDER_FX_LIGHT_MULTIPLIER, 21);
    }

    #[test]
    fn tail_types_and_structs() {
        let f: func_t = -3;
        let s: string_t = 7;
        let w: word = 0xFFFF;
        assert_eq!((f, s, w), (-3, 7, 0xFFFF));

        let c = color24 { r: 1, g: 2, b: 3 };
        assert_eq!((c.r, c.g, c.b), (1, 2, 3));
        let cv = colorVec { r: 10, g: 20, b: 30, a: 40 };
        assert_eq!((cv.r, cv.g, cv.b, cv.a), (10, 20, 30, 40));

        let p = plane_t { normal: [0.0, 0.0, 1.0], dist: -4.5 };
        assert_eq!(p.normal, [0.0, 0.0, 1.0]);
        assert_eq!(p.dist, -4.5);

        let t = trace_t::default();
        assert!(!t.allsolid && !t.startsolid && !t.inopen && !t.inwater);
        assert_eq!(t.fraction, 0.0);
        assert_eq!(t.endpos, [0.0; 3]);
        assert!(t.ent.is_null());
        assert_eq!(t.hitgroup, 0);

        let l = link_t::default();
        assert!(l.prev.is_null() && l.next.is_null());
    }
}
