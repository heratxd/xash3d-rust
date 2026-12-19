//! Shared constants — subset, rest in wave-0 task.
//!
//! Ported from `xash3d/common/const.h` (main groups) plus the
//! protocol/limit constants from `xash3d/engine/common/protocol.h` and a
//! few `MAX_MAP_*` from `xash3d/common/bspfile.h`. C names are kept in
//! UPPER_SNAKE form (e.g. C `kRenderNormal` -> `K_RENDER_NORMAL`,
//! C `svc_version` -> `SVC_VERSION`); values and comments mirror C.
//! The remaining ~600 lines of `const.h` (temp-entity payload docs etc.)
//! are ported by the wave-0 subagent that owns this file.

// ---- protocol.h: version / svc / clc (subset, central messages) ----

/// C: `PROTOCOL_VERSION`
pub const PROTOCOL_VERSION: i32 = 48;

/// C: `svc_bad`
pub const SVC_BAD: i32 = 0;
/// C: `svc_nop`
pub const SVC_NOP: i32 = 1;
/// C: `svc_disconnect`
pub const SVC_DISCONNECT: i32 = 2;
/// C: `svc_changing`
pub const SVC_CHANGING: i32 = 3;
/// C: `svc_version`
pub const SVC_VERSION: i32 = 4;
/// C: `svc_setview`
pub const SVC_SETVIEW: i32 = 5;
/// C: `svc_sound`
pub const SVC_SOUND: i32 = 6;
/// C: `svc_time`
pub const SVC_TIME: i32 = 7;
/// C: `svc_print`
pub const SVC_PRINT: i32 = 8;
/// C: `svc_stufftext`
pub const SVC_STUFFTEXT: i32 = 9;
/// C: `svc_setangle`
pub const SVC_SETANGLE: i32 = 10;
/// C: `svc_serverdata`
pub const SVC_SERVERDATA: i32 = 11;
/// C: `svc_lightstyle`
pub const SVC_LIGHTSTYLE: i32 = 12;
/// C: `svc_updateuserinfo`
pub const SVC_UPDATEUSERINFO: i32 = 13;
/// C: `svc_deltatable`
pub const SVC_DELTATABLE: i32 = 14;
/// C: `svc_clientdata`
pub const SVC_CLIENTDATA: i32 = 15;
/// C: `svc_stopsound`
pub const SVC_STOPSOUND: i32 = 16;
/// C: `svc_updatepings`
pub const SVC_UPDATEPINGS: i32 = 17;
/// C: `svc_particle`
pub const SVC_PARTICLE: i32 = 18;
/// C: `svc_restoresound`
pub const SVC_RESTORESOUND: i32 = 19;
/// C: `svc_spawnstatic`
pub const SVC_SPAWNSTATIC: i32 = 20;
/// C: `svc_event_reliable`
pub const SVC_EVENT_RELIABLE: i32 = 21;
/// C: `svc_spawnbaseline`
pub const SVC_SPAWNBASELINE: i32 = 22;
/// C: `svc_temp_entity`
pub const SVC_TEMP_ENTITY: i32 = 23;
/// C: `svc_setpause`
pub const SVC_SETPAUSE: i32 = 24;
/// C: `svc_signonnum`
pub const SVC_SIGNONNUM: i32 = 25;
/// C: `svc_centerprint`
pub const SVC_CENTERPRINT: i32 = 26;
/// C: `svc_event`
pub const SVC_EVENT: i32 = 27;
/// C: `svc_soundindex`
pub const SVC_SOUNDINDEX: i32 = 28;
/// C: `svc_ambientsound`
pub const SVC_AMBIENTSOUND: i32 = 29;
/// C: `svc_intermission`
pub const SVC_INTERMISSION: i32 = 30;
/// C: `svc_modelindex`
pub const SVC_MODELINDEX: i32 = 31;
/// C: `svc_cdtrack`
pub const SVC_CDTRACK: i32 = 32;
/// C: `svc_serverinfo`
pub const SVC_SERVERINFO: i32 = 33;
/// C: `svc_eventindex`
pub const SVC_EVENTINDEX: i32 = 34;
/// C: `svc_weaponanim`
pub const SVC_WEAPONANIM: i32 = 35;
/// C: `svc_bspdecal`
pub const SVC_BSPDECAL: i32 = 36;
/// C: `svc_roomtype`
pub const SVC_ROOMTYPE: i32 = 37;
/// C: `svc_addangle`
pub const SVC_ADDANGLE: i32 = 38;
/// C: `svc_usermessage`
pub const SVC_USERMESSAGE: i32 = 39;
/// C: `svc_packetentities`
pub const SVC_PACKETENTITIES: i32 = 40;
/// C: `svc_deltapacketentities`
pub const SVC_DELTAPACKETENTITIES: i32 = 41;
/// C: `svc_chokecount`
pub const SVC_CHOKECOUNT: i32 = 42;
/// C: `svc_resourcelist`
pub const SVC_RESOURCELIST: i32 = 43;
/// C: `svc_deltamovevars`
pub const SVC_DELTAMOVEVARS: i32 = 44;
/// C: `svc_customization`
pub const SVC_CUSTOMIZATION: i32 = 45;
/// C: `svc_crosshairangle`
pub const SVC_CROSSHAIRANGLE: i32 = 47;
/// C: `svc_soundfade`
pub const SVC_SOUNDFADE: i32 = 48;
/// C: `svc_director`
pub const SVC_DIRECTOR: i32 = 51;
/// C: `svc_studiodecal`
pub const SVC_STUDIODECAL: i32 = 52;
/// C: `svc_querycvarvalue`
pub const SVC_QUERYCVARVALUE: i32 = 57;
/// C: `svc_querycvarvalue2`
pub const SVC_QUERYCVARVALUE2: i32 = 58;
/// C: `svc_lastmsg` (start user messages at this point)
pub const SVC_LASTMSG: i32 = 64;

/// C: `clc_bad`
pub const CLC_BAD: i32 = 0;
/// C: `clc_nop`
pub const CLC_NOP: i32 = 1;
/// C: `clc_move`
pub const CLC_MOVE: i32 = 2;
/// C: `clc_stringcmd`
pub const CLC_STRINGCMD: i32 = 3;
/// C: `clc_delta`
pub const CLC_DELTA: i32 = 4;
/// C: `clc_resourcelist`
pub const CLC_RESOURCELIST: i32 = 5;
/// C: `clc_userinfo`
pub const CLC_USERINFO: i32 = 6;
/// C: `clc_fileconsistency`
pub const CLC_FILECONSISTENCY: i32 = 7;
/// C: `clc_voicedata`
pub const CLC_VOICEDATA: i32 = 8;
/// C: `clc_requestcvarvalue`
pub const CLC_REQUESTCVARVALUE: i32 = 9;
/// C: `clc_requestcvarvalue2`
pub const CLC_REQUESTCVARVALUE2: i32 = 10;

// ---- protocol.h: limits/bits ----

/// C: `MAX_VISIBLE_PACKET`
pub const MAX_VISIBLE_PACKET: i32 = 512;
/// C: `MAX_CLIENT_BITS`
pub const MAX_CLIENT_BITS: i32 = 5;
/// C: `MAX_CLIENTS` (`1<<MAX_CLIENT_BITS`)
pub const MAX_CLIENTS: i32 = 1 << MAX_CLIENT_BITS;
/// C: `MAX_WEAPON_BITS`
pub const MAX_WEAPON_BITS: i32 = 5;
/// C: `MAX_WEAPONS`
pub const MAX_WEAPONS: i32 = 1 << MAX_WEAPON_BITS;
/// C: `MAX_EVENT_BITS`
pub const MAX_EVENT_BITS: i32 = 10;
/// C: `MAX_EVENTS`
pub const MAX_EVENTS: i32 = 1 << MAX_EVENT_BITS;
/// C: `MAX_MODEL_BITS`
pub const MAX_MODEL_BITS: i32 = 11;
/// C: `MAX_MODELS`
pub const MAX_MODELS: i32 = 1 << MAX_MODEL_BITS;
/// C: `MAX_SOUND_BITS`
pub const MAX_SOUND_BITS: i32 = 11;
/// C: `MAX_SOUNDS`
pub const MAX_SOUNDS: i32 = 1 << MAX_SOUND_BITS;
/// C: `MAX_ENTITY_BITS`
pub const MAX_ENTITY_BITS: i32 = 12;
/// C: `MAX_EDICTS`
pub const MAX_EDICTS: i32 = 1 << MAX_ENTITY_BITS;
/// C: `MAX_CUSTOM`
pub const MAX_CUSTOM: i32 = 1024;
/// C: `MAX_USER_MESSAGES`
pub const MAX_USER_MESSAGES: i32 = 191;
/// C: `MAX_DLIGHTS`
pub const MAX_DLIGHTS: i32 = 32;
/// C: `MAX_ELIGHTS`
pub const MAX_ELIGHTS: i32 = 64;
/// C: `MAX_LIGHTSTYLES`
pub const MAX_LIGHTSTYLES: i32 = 256;
/// C: `MAX_RENDER_DECALS`
pub const MAX_RENDER_DECALS: i32 = 4096;

/// C (`bspfile.h`): `MAX_MAP_HULLS`
pub const MAX_MAP_HULLS: i32 = 4;
/// C (`bspfile.h`): `MAX_MAP_MODELS`
pub const MAX_MAP_MODELS: i32 = 1024;
/// C (`bspfile.h`): `MAX_MAP_BRUSHES`
pub const MAX_MAP_BRUSHES: i32 = 32768;
/// C (`bspfile.h`): `MAX_MAP_ENTITIES`
pub const MAX_MAP_ENTITIES: i32 = 8192;
/// C (`bspfile.h`): `MAX_MAP_PLANES`
pub const MAX_MAP_PLANES: i32 = 65536;
/// C (`bspfile.h`): `MAX_MAP_TEXTURES`
pub const MAX_MAP_TEXTURES: i32 = 2048;

// ---- const.h: edict->flags (FL_*) ----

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

// ---- const.h: trace flags / walkmove / movetype / solid / dead / damage ----

/// C: `FTRACE_SIMPLEBOX`
pub const FTRACE_SIMPLEBOX: u32 = 1 << 0;
/// C: `FTRACE_IGNORE_GLASS`
pub const FTRACE_IGNORE_GLASS: u32 = 1 << 1;

/// C: `WALKMOVE_NORMAL`
pub const WALKMOVE_NORMAL: i32 = 0;
/// C: `WALKMOVE_WORLDONLY`
pub const WALKMOVE_WORLDONLY: i32 = 1;
/// C: `WALKMOVE_CHECKONLY`
pub const WALKMOVE_CHECKONLY: i32 = 2;

/// C: `MOVETYPE_NONE`
pub const MOVETYPE_NONE: i32 = 0;
/// C: `MOVETYPE_WALK` (1 and 2 are commented out in C)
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

/// C: `DAMAGE_NO`
pub const DAMAGE_NO: i32 = 0;
/// C: `DAMAGE_YES`
pub const DAMAGE_YES: i32 = 1;
/// C: `DAMAGE_AIM`
pub const DAMAGE_AIM: i32 = 2;

// ---- const.h: entity effects ----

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

/// C: `EFLAG_SLERP`
pub const EFLAG_SLERP: i32 = 1;

// ---- const.h: temp entities (central subset) ----

/// C: `TE_BEAMPOINTS`
pub const TE_BEAMPOINTS: i32 = 0;
/// C: `TE_BEAMENTPOINT`
pub const TE_BEAMENTPOINT: i32 = 1;
/// C: `TE_GUNSHOT`
pub const TE_GUNSHOT: i32 = 2;
/// C: `TE_EXPLOSION`
pub const TE_EXPLOSION: i32 = 3;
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

// ---- const.h: MSG_* / CONTENTS_* / channels ----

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
/// C: `CONTENT_EMPTY` (alias of `CONTENTS_EMPTY` in C, same value)
pub const CONTENT_EMPTY: i32 = -1;
/// C: `CONTENT_SOLID` (alias of `CONTENTS_SOLID`)
pub const CONTENT_SOLID: i32 = -2;
/// C: `CONTENT_WATER` (alias of `CONTENTS_WATER`)
pub const CONTENT_WATER: i32 = -3;
/// C: `CONTENT_SLIME` (alias of `CONTENTS_SLIME`)
pub const CONTENT_SLIME: i32 = -4;
/// C: `CONTENT_LAVA` (alias of `CONTENTS_LAVA`)
pub const CONTENT_LAVA: i32 = -5;
/// C: `CONTENT_SKY` (alias of `CONTENTS_SKY`)
pub const CONTENT_SKY: i32 = -6;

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

/// C: `ATTN_NONE`
pub const ATTN_NONE: f32 = 0.0;
/// C: `ATTN_NORM`
pub const ATTN_NORM: f32 = 0.8;
/// C: `ATTN_IDLE`
pub const ATTN_IDLE: f32 = 2.0;
/// C: `ATTN_STATIC`
pub const ATTN_STATIC: f32 = 1.25;

/// C: `PITCH_NORM`
pub const PITCH_NORM: i32 = 100;
/// C: `PITCH_LOW`
pub const PITCH_LOW: i32 = 95;
/// C: `PITCH_HIGH`
pub const PITCH_HIGH: i32 = 120;

/// C: `VOL_NORM`
pub const VOL_NORM: f32 = 1.0;

/// C: `PLAT_LOW_TRIGGER`
pub const PLAT_LOW_TRIGGER: i32 = 1;

/// C: `SF_TRAIN_WAIT_RETRIGGER`
pub const SF_TRAIN_WAIT_RETRIGGER: i32 = 1;
/// C: `SF_TRAIN_START_ON`
pub const SF_TRAIN_START_ON: i32 = 4;
/// C: `SF_TRAIN_PASSABLE`
pub const SF_TRAIN_PASSABLE: i32 = 8;

// ---- const.h: buttons (IN_*) ----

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

// ---- const.h: break model / bounce ----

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

/// C: `TE_BOUNCE_NULL`
pub const TE_BOUNCE_NULL: i32 = 0;
/// C: `TE_BOUNCE_SHELL`
pub const TE_BOUNCE_SHELL: i32 = 1;
/// C: `TE_BOUNCE_SHOTSHELL`
pub const TE_BOUNCE_SHOTSHELL: i32 = 2;

// ---- const.h: rendering enums ----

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
