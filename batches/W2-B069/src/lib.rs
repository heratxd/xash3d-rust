//! W2-B069 — порт `xash3d/engine/server/sv_game.c` (5331 строки):
//! реализация интерфейса серверной game DLL: построение таблицы
//! `enginefuncs_t` (`gEngfuncs`, 157 записей, `eiface.h`) и dispatch-логика.
//!
//! REALIZATION:
//! * (1) таблица `EngineFuncs` — РЕАЛЬНАЯ слотовая форма `enginefuncs_t`:
//!   158 pointer-sized слотов в порядке `eiface.h` (`ENGINEFUNCS_NAMES`),
//!   `build_enginefuncs()` заполняет чистые записи адресами локальных
//!   реализаций, остальные слоты — 0 (NULL), до заполнения интегратором
//!   из адаптера поверх `ServerHostHooks`.
//! * (2) чистые хелперы — РЕАЛЬНЫЕ (entity string key/value доступ,
//!   info-string, CRC32, CheckParm, change_yaw/pitch, make_vectors,
//!   set_min_max_size, trace-конверсия в GlobalVars/TraceResult и т.д.).
//! * (3) dispatch-тела против треита `ServerHostHooks` — РЕАЛЬНЫЕ там, где
//!   логика самодостаточна поверх хуков (set_model/set_size, drop/walk,
//!   set_origin, ent_is_on_floor и т.п.); дефолты трейта нейтральны
//!   (0 / пусто / None / no-op / fraction=1.0), движок переопределяет.
//!
//! Типы, дублирующие общие заголовки движка, помечены `// dedup:` —
//! при интеграции их следует заменить каноническими из соседних батчей.
//! Вариадические C-entries (`pfnClientCommand`, `pfnAlertMessage`,
//! `pfnEngineFprintf`) в слотовой таблице не типизированы (usize-слот) —
//! расхождение зафиксировано в SUMMARY.md (NEEDS).

#![allow(dead_code)]
#![allow(clippy::too_many_arguments)]

use std::os::raw::{c_int, c_long, c_void};

// ============================== константы ==============================
// dedup: значения из common/const.h, engine/common/protocol.h, server.h,
// engine/common/common.h, common/bspfile.h (PASS 1 — локальные копии).

pub const MAX_CLIENTS: c_int = 32; // (1 << 5)
pub const MAX_MODELS: c_int = 2048; // (1 << 11)
pub const MAX_DECALS: c_int = 512;
pub const MAX_USER_MESSAGES: usize = 191;
pub const MAX_EVENTS: c_int = 1024; // (1 << MAX_EVENT_BITS=10)
pub const MAX_EVENT_BITS: u32 = 10;
pub const MAX_STATIC_ENTITIES: usize = 512;
pub const MAX_LIGHTSTYLES: c_int = 256;
pub const MAX_ENT_LEAFS: usize = 48;
pub const MAX_INFO_STRING: usize = 256;
pub const MAX_LOCALINFO: usize = 4096;
pub const MAX_INFO_KEY: usize = 64;
pub const MAX_INFO_VALUE: usize = 64;

// MSG_* (const.h)
pub const MSG_BROADCAST: c_int = 0;
pub const MSG_ONE: c_int = 1;
pub const MSG_ALL: c_int = 2;
pub const MSG_INIT: c_int = 3;
pub const MSG_PVS: c_int = 4;
pub const MSG_PAS: c_int = 5;
pub const MSG_PVS_R: c_int = 6;
pub const MSG_PAS_R: c_int = 7;
pub const MSG_ONE_UNRELIABLE: c_int = 8;
pub const MSG_SPEC: c_int = 9;

// svc_* (protocol.h) — только используемые в sv_game.c
pub const SVC_BAD: c_int = 0;
pub const SVC_SOUND: c_int = 6;
pub const SVC_SPAWNSTATIC: c_int = 20;
pub const SVC_TEMP_ENTITY: c_int = 23;
pub const SVC_BSPDECAL: c_int = 36;
pub const SVC_USERMESSAGE: c_int = 39;
pub const SVC_STUDIODECAL: c_int = 52;
pub const SVC_LASTMSG: c_int = 64;
pub const SVC_AMBIENTSOUND: c_int = 9;
pub const SVC_EVENT_RELIABLE: c_int = 57;
pub const SVC_PARTICLE: c_int = 25;
pub const SVC_STUFFTEXT: c_int = 13;
pub const SVC_CENTERPRINT: c_int = 11;
pub const SVC_SETVIEW: c_int = 14;
pub const SVC_CROSSHAIRANGLE: c_int = 17;
pub const SVC_SOUNDFADE: c_int = 40;
pub const SVC_QUERYCVARVALUE: c_int = 59;
pub const SVC_QUERYCVARVALUE2: c_int = 60;

// флаги entvars.flags (const.h)
pub const FL_FLY: c_int = 1 << 0;
pub const FL_SWIM: c_int = 1 << 1;
pub const FL_CLIENT: c_int = 1 << 3;
pub const FL_NOTARGET: c_int = 1 << 7;
pub const FL_ONGROUND: c_int = 1 << 9;
pub const FL_FAKECLIENT: c_int = 1 << 13;
pub const FL_DUCKING: c_int = 1 << 14;
pub const FL_MONSTER: c_int = 1 << 5;
pub const FL_CUSTOMENTITY: c_int = 1 << 29;
pub const FL_KILLME: c_int = 1 << 30;
/// `FL_DORMANT` (common/const.h:55 = `1U<<31`) — `SV_PlayerRunThink`
/// пропуска dormant. Как `c_int` — старший бит (отрицательное значение).
pub const FL_DORMANT: c_int = 1 << 31;

// solid / movetype / effects
pub const SOLID_NOT: c_int = 0;
pub const SOLID_BSP: c_int = 4;
pub const SOLID_CUSTOM: c_int = 5;
pub const MOVETYPE_NONE: c_int = 0;
pub const MOVETYPE_PUSH: c_int = 7;
pub const MOVETYPE_FOLLOW: c_int = 12;
pub const EF_INVLIGHT: c_int = 1 << 4;
pub const EF_NODRAW: c_int = 1 << 7;

// звук (const.h / protocol.h)
pub const CHAN_STATIC: c_int = 6;
pub const VOL_NORM: f32 = 1.0;
pub const ATTN_NONE: f32 = 0.0;
pub const PITCH_NORM: c_int = 100;
pub const SND_VOLUME: c_int = 1 << 0;
pub const SND_ATTENUATION: c_int = 1 << 1;
pub const SND_LARGE_INDEX: c_int = 1 << 2;
pub const SND_PITCH: c_int = 1 << 3;
pub const SND_SENTENCE: c_int = 1 << 4;
pub const SND_STOP: c_int = 1 << 5;
pub const SND_SPAWNING: c_int = 1 << 8;

// события (event_flags.h / event_args.h)
pub const FEV_NOTHOST: c_int = 1 << 0;
pub const FEV_RELIABLE: c_int = 1 << 1;
pub const FEV_GLOBAL: c_int = 1 << 2;
pub const FEV_UPDATE: c_int = 1 << 3;
pub const FEV_HOSTONLY: c_int = 1 << 4;
pub const FEV_SERVER: c_int = 1 << 5;
pub const FEV_CLIENT: c_int = 1 << 6;
pub const FEVENT_ORIGIN: c_int = 1 << 0;
pub const FEVENT_ANGLES: c_int = 1 << 1;

// ALERT_TYPE (eiface.h)
pub const AT_NOTICE: c_int = 0;
pub const AT_CONSOLE: c_int = 1;
pub const AT_AICONSOLE: c_int = 2;
pub const AT_WARNING: c_int = 3;
pub const AT_ERROR: c_int = 4;
pub const AT_LOGGED: c_int = 5;

// PRINT_TYPE (eiface.h)
pub const PRINT_CONSOLE: c_int = 0;
pub const PRINT_CENTER: c_int = 1;
pub const PRINT_CHAT: c_int = 2;

// FORCE_TYPE (eiface.h)
pub const FORCE_EXACTFILE: c_int = 0;
pub const FORCE_MODEL_SAMEBOUNDS: c_int = 1;
pub const FORCE_MODEL_SPECIFYBOUNDS: c_int = 2;
pub const FORCE_MODEL_SPECIFYBOUNDS_IF_AVAIL: c_int = 3;

// уровни MsgDev (common.h): D_INFO=1, D_WARN=2, D_ERROR=3, D_AICONSOLE=4, D_NOTE=5
pub const D_INFO: c_int = 1;
pub const D_WARN: c_int = 2;
pub const D_ERROR: c_int = 3;
pub const D_AICONSOLE: c_int = 4;
pub const D_NOTE: c_int = 5;

// MAP_* (server.h)
pub const MAP_IS_EXIST: c_int = 1 << 0;
pub const MAP_HAS_SPAWNPOINT: c_int = 1 << 1;
pub const MAP_HAS_LANDMARK: c_int = 1 << 2;
pub const MAP_INVALID_VERSION: c_int = 1 << 3;

// BSP (bspfile.h)
pub const Q1BSP_VERSION: u32 = 29;
pub const HLBSP_VERSION: u32 = 30;
pub const XTBSP_VERSION: u32 = 31;
pub const LUMP_ENTITIES: usize = 0;
pub const LUMP_PLANES: usize = 1;
pub const DPLANE_SIZE: u32 = 20; // sizeof(dplane_t): vec3 + float + int

// прочее
pub const CONTENTS_NONE: c_int = 0;
pub const CONTENTS_EMPTY: c_int = -1;
pub const CONTENTS_SOLID: c_int = -2;
pub const CONTENTS_WATER: c_int = -3;
pub const CONTENTS_SLIME: c_int = -4;
pub const CONTENTS_LAVA: c_int = -5;
pub const CONTENTS_SKY: c_int = -6;
/// `SURF_PLANEBACK` (bspfile.h): грань обращена против нормали плоскости.
pub const SURF_PLANEBACK: c_int = 1 << 1;
pub const SOLID_TRIGGER: c_int = 1;
pub const SOLID_BBOX: c_int = 2;
pub const SOLID_SLIDEBOX: c_int = 3;

/// Вода ли это по листовому contents (C: WATER/SLIME/LAVA — fInWater).
pub fn is_water_contents(contents: c_int) -> bool {
    matches!(contents, CONTENTS_WATER | CONTENTS_SLIME | CONTENTS_LAVA)
}
pub const MOVE_NORMAL: c_int = 0;
pub const WALKMOVE_NORMAL: c_int = 0;
pub const WALKMOVE_WORLDONLY: c_int = 1;
pub const WALKMOVE_CHECKONLY: c_int = 2;
pub const DAMAGE_AIM: f32 = 2.0;
pub const DVIS_PVS: c_int = 0;
pub const DVIS_PHS: c_int = 1;
pub const FDECAL_PERMANENT: u8 = 1; // event_flags.h (FDECAL_*) — порядок уточнить при интеграции
pub const KRENDER_NORMAL: c_int = 0; // kRenderNormal
pub const PITCH_IDX: usize = 0;
pub const YAW_IDX: usize = 1;
pub const ROLL_IDX: usize = 2;
pub const INTERFACE_VERSION: c_int = 140;

pub type Vec3 = [f32; 3]; // dedup: vec3_t
pub type StringT = c_int; // dedup: string_t
pub type Qbool = c_int; // dedup: qboolean (int в C)

// ============================== минимальные типы (dedup) ==============================

/// dedup: `plane_t` (const.h).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Plane {
    pub normal: Vec3,
    pub dist: f32,
}

/// dedup: `trace_t` (const.h) — серверная трассировка движка.
/// `ent_index` вместо `edict_t*` (0 = world).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TraceRec {
    pub allsolid: bool,
    pub startsolid: bool,
    pub inopen: bool,
    pub inwater: bool,
    pub fraction: f32,
    pub endpos: Vec3,
    pub plane: Plane,
    pub ent_index: c_int,
    pub hitgroup: c_int,
}

/// dedup: `TraceResult` (eiface.h) — то, что отдаётся game DLL.
/// `hit_index` вместо `edict_t* pHit`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TraceResult {
    pub f_all_solid: c_int,
    pub f_start_solid: c_int,
    pub f_in_open: c_int,
    pub f_in_water: c_int,
    pub fl_fraction: f32,
    pub vec_end_pos: Vec3,
    pub fl_plane_dist: f32,
    pub vec_plane_normal: Vec3,
    pub hit_index: c_int,
    pub i_hitgroup: c_int,
}

/// dedup: `entvars_t` (progdefs.h) — только поля, нужные sv_game.c.
/// Указатели на edict заменены на `*mut Edict` (как в C) — для C-таблицы.
#[derive(Clone, Debug)]
pub struct EntVars {
    pub classname: StringT,
    pub globalname: StringT,
    pub origin: Vec3,
    pub velocity: Vec3,
    pub angles: Vec3,
    pub idealpitch: f32,
    pub pitch_speed: f32,
    pub ideal_yaw: f32,
    pub yaw_speed: f32,
    pub modelindex: c_int,
    pub model: StringT,
    pub viewmodel: StringT, // в C поле int, но в описании — FIELD_MODELNAME
    pub weaponmodel: StringT, // в C поле int, но в описании — FIELD_MODELNAME
    pub absmin: Vec3,
    pub absmax: Vec3,
    pub mins: Vec3,
    pub maxs: Vec3,
    pub size: Vec3,
    pub nextthink: f32,
    pub movetype: c_int,
    pub solid: c_int,
    pub skin: c_int,
    pub body: c_int,
    pub effects: c_int,
    pub gravity: f32,
    pub sequence: c_int,
    pub frame: f32,
    pub controller: [u8; 4],
    pub blending: [u8; 2],
    pub scale: f32,
    pub rendermode: c_int,
    pub renderamt: f32,
    pub rendercolor: Vec3,
    pub renderfx: c_int,
    pub takedamage: f32,
    pub view_ofs: Vec3,
    pub chain: *mut Edict,
    pub enemy: *mut Edict,
    pub aiment: *mut Edict,
    pub owner: *mut Edict,
    pub groundentity: *mut Edict,
    pub flags: c_int,
    pub colormap: c_int,
    pub team: c_int,
    pub maxspeed: f32,
    pub target: StringT,
    pub targetname: StringT,
    pub netname: StringT,
    pub message: StringT,
    pub noise: StringT,
    pub noise1: StringT,
    pub noise2: StringT,
    pub noise3: StringT,
    pub p_containing_entity: *mut Edict,
    pub groupinfo: c_int,
}

impl Default for EntVars {
    fn default() -> Self {
        EntVars {
            classname: 0, globalname: 0,
            origin: [0.0; 3], velocity: [0.0; 3], angles: [0.0; 3],
            idealpitch: 0.0, pitch_speed: 0.0, ideal_yaw: 0.0, yaw_speed: 0.0,
            modelindex: 0, model: 0, viewmodel: 0, weaponmodel: 0,
            absmin: [0.0; 3], absmax: [0.0; 3], mins: [0.0; 3], maxs: [0.0; 3],
            size: [0.0; 3], nextthink: 0.0, movetype: 0, solid: 0, skin: 0,
            body: 0, effects: 0, gravity: 0.0, sequence: 0, frame: 0.0,
            controller: [0; 4], blending: [0; 2], scale: 0.0, rendermode: 0,
            renderamt: 0.0, rendercolor: [0.0; 3], renderfx: 0, takedamage: 0.0,
            view_ofs: [0.0; 3],
            chain: std::ptr::null_mut(), enemy: std::ptr::null_mut(),
            aiment: std::ptr::null_mut(), owner: std::ptr::null_mut(),
            groundentity: std::ptr::null_mut(),
            flags: 0, colormap: 0, team: 0, maxspeed: 0.0,
            target: 0, targetname: 0, netname: 0, message: 0,
            noise: 0, noise1: 0, noise2: 0, noise3: 0,
            p_containing_entity: std::ptr::null_mut(), groupinfo: 0,
        }
    }
}

/// dedup: `edict_s` (edict.h).
#[derive(Clone, Debug)]
pub struct Edict {
    pub free: bool,
    pub serialnumber: c_int,
    pub headnode: c_int,
    pub num_leafs: c_int,
    pub leafnums: [i16; MAX_ENT_LEAFS],
    pub freetime: f32,
    pub pv_private_data: *mut c_void,
    pub v: EntVars,
}

impl Default for Edict {
    fn default() -> Self {
        Edict {
            free: true,
            serialnumber: 0,
            headnode: -1,
            num_leafs: 0,
            leafnums: [-1; MAX_ENT_LEAFS],
            freetime: 0.0,
            pv_private_data: std::ptr::null_mut(),
            v: EntVars::default(),
        }
    }
}

/// dedup: `globalvars_t` (progdefs.h) — поля, пишущиеся из sv_game.c.
#[derive(Clone, Debug, Default)]
pub struct GlobalVars {
    pub time: f32,
    pub v_forward: Vec3,
    pub v_up: Vec3,
    pub v_right: Vec3,
    pub trace_allsolid: f32,
    pub trace_startsolid: f32,
    pub trace_fraction: f32,
    pub trace_endpos: Vec3,
    pub trace_plane_normal: Vec3,
    pub trace_plane_dist: f32,
    pub trace_ent_index: c_int,
    pub trace_inopen: f32,
    pub trace_inwater: f32,
    pub trace_hitgroup: c_int,
    pub trace_flags: c_int,
    pub max_clients: c_int,
    pub max_entities: c_int,
}

/// dedup: `entity_state_t` (entity_state.h) — минимум для baseline-логики.
#[derive(Clone, Debug, Default)]
pub struct EntityState {
    pub number: c_int,
    pub entity_type: c_int,
}

pub const ENTITY_NORMAL: c_int = 0;
pub const ENTITY_BEAM: c_int = 1;

/// dedup: `cvar_t` (cvardef.h) — непрозрачная заглушка формы.
#[repr(C)]
pub struct Cvar {
    pub name: [u8; 64],
    pub value: [u8; 256],
    pub flags: c_int,
    pub float_value: f32,
}

impl Default for Cvar {
    fn default() -> Self {
        Cvar { name: [0; 64], value: [0; 256], flags: 0, float_value: 0.0 }
    }
}

/// dedup: `delta_s` (net_encode.h) — непрозрачная заглушка формы.
#[repr(C)]
pub struct DeltaFields {
    pub opaque: [u8; 64],
}

impl Default for DeltaFields {
    fn default() -> Self {
        DeltaFields { opaque: [0; 64] }
    }
}

/// dedup: `usercmd_t` (usercmd.h) — для pfnRunPlayerMove-параметров.
#[derive(Clone, Copy, Debug, Default)]
pub struct UserCmd {
    pub viewangles: Vec3,
    pub forwardmove: f32,
    pub sidemove: f32,
    pub upmove: f32,
    pub buttons: u16,
    pub impulse: u8,
    pub msec: u8,
}

/// dedup: `event_args_t` (event_args.h) — поля, заполняемые в sv_game.c.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EventArgs {
    pub flags: c_int,
    pub entindex: c_int,
    pub origin: Vec3,
    pub angles: Vec3,
    pub velocity: Vec3,
    pub ducking: bool,
    pub fparam1: f32,
    pub fparam2: f32,
    pub iparam1: c_int,
    pub iparam2: c_int,
    pub bparam1: c_int,
    pub bparam2: c_int,
}

/// dedup: `sv_static_entity_t` (server.h) — поля для SV_CreateStaticEntity.
#[derive(Clone, Debug, Default)]
pub struct StaticEntity {
    pub model: String,
    pub origin: Vec3,
    pub angles: Vec3,
    pub sequence: u8,
    pub frame: u8,
    pub colormap: u16,
    pub skin: u8,
    pub rendermode: u8,
    pub renderamt: u8,
    pub rendercolor: [u8; 3],
    pub renderfx: u8,
}

/// dedup: `modelstate_t` (render_api.h) — поля для студио-декали.
#[derive(Clone, Copy, Debug, Default)]
pub struct ModelState {
    pub sequence: i16,
    pub frame: i16,
    pub blending: [u8; 2],
    pub controller: [u8; 4],
    pub body: u8,
    pub skin: u8,
}

/// dedup: `sv_user_message_t` (server.h, name[32]).
#[derive(Clone, Debug, Default)]
pub struct UserMsg {
    pub name: String,
    pub number: c_int,
    pub size: c_int,
}

/// dedup: `KeyValueData` (eiface.h).
#[derive(Clone, Debug, Default)]
pub struct KeyValueData {
    pub class_name: String,
    pub key_name: String,
    pub value: String,
    pub handled: bool,
}

/// dedup: минимальная проекция `sv_client_t` (server.h), нужная dispatch-логике sv_game.c.
#[derive(Clone, Debug, Default)]
pub struct ClientView {
    pub state: c_int, // cs_* (см. CS_* ниже)
    pub fakeclient: bool,
    pub hltv_proxy: bool,
    pub has_usrmsgs: bool,
    pub local_weapons: bool,
    pub edict_index: c_int,
    pub userid: c_int,
    pub won_id: u32,
    pub authentication_method: c_int,
    pub latency: f32,
    pub packet_loss: c_int,
    pub listeners: u64, // C: u32 с 1U<<iReceiver; iReceiver<=32 -> в C UB при 32, здесь u64
    pub physinfo: String,
    pub userinfo: String,
    pub modelindex: c_int,
    pub id_string: String,
    pub camera_indices: Vec<c_int>,
}

pub const CS_FREE: c_int = 0;
pub const CS_ZOMBIE: c_int = 1;
pub const CS_CONNECTED: c_int = 2;
pub const CS_SPAWNED: c_int = 5; // server.h: cs_spawned (порядок уточнить при интеграции)

// ============================== TYPEDESCRIPTION / entvars-таблица ==============================

/// dedup: `FIELDTYPE` (eiface.h) — значения 1-в-1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum FieldType {
    Float = 0,
    String = 1,
    Entity = 2,
    ClassPtr = 3,
    Ehandle = 4,
    Evars = 5,
    Edict = 6,
    Vector = 7,
    PositionVector = 8,
    Pointer = 9,
    Integer = 10,
    Function = 11,
    Boolean = 12,
    Short = 13,
    Character = 14,
    Time = 15,
    Modelname = 16,
    Soundname = 17,
}

/// dedup: `TYPEDESCRIPTION` (eiface.h).
#[derive(Clone, Copy, Debug)]
pub struct TypeDescription {
    pub field_type: FieldType,
    pub field_name: &'static str,
    pub field_offset: usize,
    pub field_size: i16,
    pub flags: i16,
}

const fn td(name: &'static str, ft: FieldType, off: usize) -> TypeDescription {
    TypeDescription { field_type: ft, field_name: name, field_offset: off, field_size: 1, flags: 0 }
}

/// `gEntvarsDescription` (sv_game.c:51-66) — 13 записей, порядок как в C.
/// `field_offset` считается от нашего `EntVars` (dedup-форма полей та же).
pub static ENT_VARS_DESCRIPTION: [TypeDescription; 13] = [
    td("classname", FieldType::String, std::mem::offset_of!(EntVars, classname)),
    td("globalname", FieldType::String, std::mem::offset_of!(EntVars, globalname)),
    td("model", FieldType::Modelname, std::mem::offset_of!(EntVars, model)),
    td("viewmodel", FieldType::Modelname, std::mem::offset_of!(EntVars, viewmodel)),
    td("weaponmodel", FieldType::Modelname, std::mem::offset_of!(EntVars, weaponmodel)),
    td("target", FieldType::String, std::mem::offset_of!(EntVars, target)),
    td("targetname", FieldType::String, std::mem::offset_of!(EntVars, targetname)),
    td("netname", FieldType::String, std::mem::offset_of!(EntVars, netname)),
    td("message", FieldType::String, std::mem::offset_of!(EntVars, message)),
    td("noise", FieldType::Soundname, std::mem::offset_of!(EntVars, noise)),
    td("noise1", FieldType::Soundname, std::mem::offset_of!(EntVars, noise1)),
    td("noise2", FieldType::Soundname, std::mem::offset_of!(EntVars, noise2)),
    td("noise3", FieldType::Soundname, std::mem::offset_of!(EntVars, noise3)),
];

pub const ENTVARS_COUNT: usize = ENT_VARS_DESCRIPTION.len();

/// `SV_GetEntvarsDescirption` (имя с опечаткой сохранено как в C).
/// ВНИМАНИЕ (расхождение с C): в оригинале проверка
/// `number < 0 && number >= ENTVARS_COUNT` мёртвая (&& вместо ||) —
/// здесь корректная проверка границ, иначе UB.
pub fn sv_get_entvars_description(number: c_int) -> Option<&'static TypeDescription> {
    if number < 0 || (number as usize) >= ENTVARS_COUNT {
        return None;
    }
    Some(&ENT_VARS_DESCRIPTION[number as usize])
}

/// Доступ к строковому полю entvars по имени поля (логика FIND_ENTITY_BY_STRING:
/// в C читается `*(string_t*)&((byte*)&ed->v)[desc->fieldOffset]`).
pub fn entvar_string_by_name(v: &EntVars, field_name: &str) -> Option<StringT> {
    Some(match field_name {
        "classname" => v.classname,
        "globalname" => v.globalname,
        "model" => v.model,
        "viewmodel" => v.viewmodel,
        "weaponmodel" => v.weaponmodel,
        "target" => v.target,
        "targetname" => v.targetname,
        "netname" => v.netname,
        "message" => v.message,
        "noise" => v.noise,
        "noise1" => v.noise1,
        "noise2" => v.noise2,
        "noise3" => v.noise3,
        _ => return None,
    })
}

/// Доступ по `TypeDescription` (только FIELD_STRING/MODELNAME/SOUNDNAME значимы).
pub fn entvar_string_by_desc(v: &EntVars, desc: &TypeDescription) -> Option<StringT> {
    match desc.field_type {
        FieldType::String | FieldType::Modelname | FieldType::Soundname => {
            entvar_string_by_name(v, desc.field_name)
        }
        _ => None,
    }
}

// ============================== треит хоста ==============================

/// Зависимости от живого движка (server/world/net/FS/cvar), вынесенные за
/// dispatch-логику sv_game.c. Все дефолты нейтральны (REALIZATION):
/// 0 / пусто / None / no-op / trace без попадания — пустой мир без
/// движка; интегратор переопределяет используемые методы.
pub trait ServerHostHooks {
    fn dev_log(&mut self, _level: c_int, _msg: &str) {}
    /// Host_Error в C не возвращается (longjmp/abort); здесь нейтральный
    /// no-op с возвратом `()` (отход от C-`noreturn` ради нейтрального
    /// дефолта без паники): живой движок переопределяет abort'ом.
    fn host_error(&mut self, _msg: &str) {}
    fn model_index(&mut self, _name: &str) -> c_int {
        0
    }
    fn register_model(&mut self, _name: &str, _index: c_int) {}
    fn model_precache_name(&self, _index: c_int) -> String {
        String::new()
    }
    /// dedup: Mod_GetType → mod_brush=1?, mod_sprite=.. (значения mod_local.h, уточнить при интеграции)
    fn model_type(&self, _modelindex: c_int) -> c_int {
        0
    }
    fn model_bounds(&self, _modelindex: c_int) -> (Vec3, Vec3) {
        ([0.0; 3], [0.0; 3])
    }
    fn model_frames(&self, _modelindex: c_int) -> c_int {
        0
    }
    fn sound_index(&mut self, _name: &str) -> c_int {
        0
    }
    fn generic_index(&mut self, _name: &str) -> c_int {
        0
    }
    fn link_edict(&mut self, _index: c_int, _touch_links: bool) {}
    fn unlink_edict(&mut self, _index: c_int) {}
    fn light_for_entity(&mut self, _index: c_int) -> c_int {
        0
    }
    /// Пустой мир: ни solid, ни water — `CONTENTS_NONE`.
    fn point_contents(&mut self, _pos: &Vec3) -> c_int {
        CONTENTS_NONE
    }
    /// dedup: SV_Move(v1, mins, maxs, v2, move_type, skip) → trace_t.
    /// `skip_index` < 0 — никого не пропускать (NULL в C).
    /// Нейтраль: попадания нет — fraction=1.0, endpos=v2.
    fn move_trace(&mut self, _v1: &Vec3, _mins: &Vec3, _maxs: &Vec3, v2: &Vec3, _move_type: c_int, _skip_index: c_int) -> TraceRec {
        TraceRec { fraction: 1.0, endpos: *v2, ..Default::default() }
    }
    fn move_toss(&mut self, _ent_index: c_int, _ignore_index: c_int) -> TraceRec {
        TraceRec { fraction: 1.0, ..Default::default() }
    }
    fn move_to_origin(&mut self, _ent_index: c_int, _goal: &Vec3, _dist: f32, _move_type: c_int) {}
    fn move_step(&mut self, _ent_index: c_int, _move: &Vec3, _real_move: bool) -> c_int {
        0
    }
    fn move_test(&mut self, _ent_index: c_int, _move: &Vec3, _real_move: bool) -> c_int {
        0
    }
    fn check_bottom(&mut self, _ent_index: c_int, _move_type: c_int) -> c_int {
        0
    }
    fn trace_texture(&mut self, _ent_index: c_int, _v1: &Vec3, _v2: &Vec3) -> String {
        String::new()
    }
    fn time_now(&self) -> f64 {
        0.0
    }
    fn is_dedicated(&self) -> bool {
        false
    }
    fn cvar_float(&self, _name: &str) -> f32 {
        0.0
    }
    fn cvar_string(&self, _name: &str) -> String {
        String::new()
    }
    /// Как `FS_FileSize`: отсутствующий файл — 0 байт.
    fn file_size(&self, _name: &str) -> c_int {
        0
    }
    /// SV_ClientFromEdict по индексу: Some(client_slot) если клиент найден
    /// (при spawned_only — только cs_spawned). Нейтраль: клиента нет.
    fn client_slot_from_edict(&self, _index: c_int, _spawned_only: bool) -> Option<usize> {
        None
    }
    fn set_light_style(&mut self, _style: c_int, _val: &str, _time: f32) {}
    fn event_index(&mut self, _name: &str) -> c_int {
        0
    }
    /// AllocString/FakeConnect/GetBonePosition и т.п. остаются за интегратором.
    /// Нейтраль: индекс 0 (пустая строка в string-pool движка).
    fn alloc_string(&mut self, _value: &str) -> StringT {
        0
    }
    fn get_string(&self, _index: StringT) -> String {
        String::new()
    }
}

/// Пустой хост поверх нейтральных дефолтов трейта (точка подключения
/// движка / тестовый мир без геометрии).
#[derive(Debug, Default, Clone, Copy)]
pub struct NoopServerHostHooks;

impl ServerHostHooks for NoopServerHostHooks {}

// ============================== чистая математика ==============================

/// `anglemod` (mathlib.c): квантование на 65536 шагов/оборот.
pub fn anglemod(a: f32) -> f32 {
    (360.0f32 / 65536.0) * (((a * (65536.0f32 / 360.0)) as c_int) & 65535) as f32
}

/// `SV_AngleMod` (sv_game.c:160-192).
pub fn sv_angle_mod(ideal: f32, current: f32, speed: f32) -> f32 {
    if anglemod(current) == ideal {
        return current;
    }
    let mut mv = ideal - current;
    if ideal > current {
        if mv >= 180.0 {
            mv -= 360.0;
        }
    } else if mv <= -180.0 {
        mv += 360.0;
    }
    if mv > 0.0 {
        if mv > speed {
            mv = speed;
        }
    } else if mv < -speed {
        mv = -speed;
    }
    anglemod(current + mv)
}

/// `SV_VecToYaw` (sv_move.c:229) — С УСЕЧЕНИЕМ к int, как в C:
/// `yaw = (int)(atan2(y,x)*180/PI)`.
pub fn sv_vec_to_yaw(src: &Vec3) -> f32 {
    if src[1] == 0.0 && src[0] == 0.0 {
        0.0
    } else {
        let yaw = ((src[1].atan2(src[0])) * 180.0 / std::f32::consts::PI) as c_int;
        let mut yaw = yaw as f32;
        if yaw < 0.0 {
            yaw += 360.0;
        }
        yaw
    }
}

/// `VectorAngles` (mathlib.c:351) → [pitch, yaw, 0].
pub fn vector_angles(forward: &Vec3) -> Vec3 {
    let (yaw, pitch) = if forward[1] == 0.0 && forward[0] == 0.0 {
        (0.0f32, if forward[2] > 0.0 { 90.0 } else { 270.0 })
    } else {
        let mut yaw = forward[1].atan2(forward[0]) * 180.0 / std::f32::consts::PI;
        if yaw < 0.0 {
            yaw += 360.0;
        }
        let tmp = (forward[0] * forward[0] + forward[1] * forward[1]).sqrt();
        let mut pitch = forward[2].atan2(tmp) * 180.0 / std::f32::consts::PI;
        if pitch < 0.0 {
            pitch += 360.0;
        }
        (yaw, pitch)
    };
    [pitch, yaw, 0.0]
}

/// `AngleVectors` (mathlib.c:309) — полная тройка (C-версия допускает NULL-out).
pub fn angle_vectors(angles: &Vec3) -> (Vec3, Vec3, Vec3) {
    let (sy, cy) = angles[YAW_IDX].to_radians().sin_cos();
    let (sp, cp) = angles[PITCH_IDX].to_radians().sin_cos();
    let (sr, cr) = angles[ROLL_IDX].to_radians().sin_cos();
    let forward = [cp * cy, cp * sy, -sp];
    let right = [-sr * sp * cy + cr * sy, -sr * sp * sy - cr * cy, -sr * cp];
    let up = [cr * sp * cy + sr * sy, cr * sp * sy - sr * cy, cr * cp];
    (forward, right, up)
}

/// `bound()` (common.h).
pub fn bound<T: PartialOrd + Copy>(min: T, x: T, max: T) -> T {
    if x < min {
        min
    } else if x > max {
        max
    } else {
        x
    }
}

/// `VectorAverage(m1,m2,out)` (mathlib.h).
pub fn vec_average(a: &Vec3, b: &Vec3) -> Vec3 {
    [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5, (a[2] + b[2]) * 0.5]
}

pub fn vec_add(a: &Vec3, b: &Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub fn vec_sub(a: &Vec3, b: &Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn vec_is_null(v: &Vec3) -> bool {
    v[0] == 0.0 && v[1] == 0.0 && v[2] == 0.0
}

pub fn vec_len(v: &Vec3) -> f32 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

pub fn vec_normalize(v: &Vec3) -> Vec3 {
    let l = vec_len(v);
    if l == 0.0 {
        return [0.0; 3];
    }
    [v[0] / l, v[1] / l, v[2] / l]
}

pub fn dot(a: &Vec3, b: &Vec3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

// ============================== CRC32 (crclib.c) ==============================

/// dedup: `CRC32_t` (eiface.h — unsigned long; значения 32-бит).
pub type Crc32 = u32;
pub const CRC32_INIT_VALUE: Crc32 = 0xFFFF_FFFF;
pub const CRC32_XOR_VALUE: Crc32 = 0xFFFF_FFFF;

const fn crc32_make_table() -> [u32; 256] {
    let mut table = [0u32; 256];
    let mut i = 0usize;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            k += 1;
        }
        table[i] = c;
        i += 1;
    }
    table
}

pub const CRC32_TABLE: [u32; 256] = crc32_make_table();

/// `CRC32_Init`.
pub fn crc32_init(crc: &mut Crc32) {
    *crc = CRC32_INIT_VALUE;
}

/// `CRC32_ProcessByte`.
pub fn crc32_process_byte(crc: &mut Crc32, ch: u8) {
    let c = *crc ^ ch as u32;
    *crc = CRC32_TABLE[(c & 0xFF) as usize] ^ (c >> 8);
}

/// `CRC32_ProcessBuffer`.
pub fn crc32_process_buffer(crc: &mut Crc32, data: &[u8]) {
    for &ch in data {
        crc32_process_byte(crc, ch);
    }
}

/// `CRC32_Final` (C мутирует по указателю; здесь значение -> значение).
pub fn crc32_final(crc: Crc32) -> Crc32 {
    crc ^ CRC32_XOR_VALUE
}

/// Удобство: init + process + final по буферу целиком.
pub fn crc32_buffer(data: &[u8]) -> Crc32 {
    let mut crc = 0;
    crc32_init(&mut crc);
    crc32_process_buffer(&mut crc, data);
    crc32_final(crc)
}

// ============================== info-string (infostring.c) ==============================
// Формат: `\key\value\key\value...` (ведущий `\` опционален).

fn parse_info_pairs(s: &str) -> Vec<(String, String)> {
    let b = s.as_bytes();
    let mut i = 0usize;
    if i < b.len() && b[i] == b'\\' {
        i += 1;
    }
    let mut out = Vec::new();
    while i < b.len() {
        let ks = i;
        while i < b.len() && b[i] != b'\\' && b[i] != b'\n' {
            i += 1;
        }
        if i >= b.len() {
            break; // неполная пара — как C (return "")
        }
        let key = String::from_utf8_lossy(&b[ks..i]).into_owned();
        i += 1;
        let vs = i;
        while i < b.len() && b[i] != b'\\' && b[i] != b'\n' {
            i += 1;
        }
        let value = String::from_utf8_lossy(&b[vs..i]).into_owned();
        out.push((key, value));
        if i >= b.len() {
            break; // последняя пара без завершающего разделителя — валидна (как в C)
        }
        i += 1; // разделитель перед следующей парой
    }
    out
}

fn build_info_string(pairs: &[(String, String)]) -> String {
    let mut s = String::new();
    for (k, v) in pairs {
        s.push('\\');
        s.push_str(k);
        s.push('\\');
        s.push_str(v);
    }
    s
}

/// `Info_ValueForKey`: значение по ключу (strcmp, чувствительно к регистру)
/// или пустая строка, если ключа нет.
pub fn info_value_for_key(s: &str, key: &str) -> String {
    for (k, v) in parse_info_pairs(s) {
        if k == key {
            return v;
        }
    }
    String::new()
}

/// `Info_RemoveKey`: строка без пары (None — ключа нет или ключ с `\`).
pub fn info_remove_key(s: &str, key: &str) -> Option<String> {
    if key.contains('\\') {
        return None;
    }
    let mut pairs = parse_info_pairs(s);
    let pos = pairs.iter().position(|(k, _)| k == key)?;
    pairs.remove(pos);
    Some(build_info_string(&pairs))
}

/// `Info_SetValueForKey`: заменить/добавить пару; пустое значение —
/// удалить ключ. Невалидные ключ/значение (как проверки в C:
/// `\` в ключе/значении, `;`/`"` в ключе, `"` в значении, длина
/// ключа/значения >= 64) оставляют строку без изменений.
pub fn info_set_key_value(s: &str, key: &str, value: &str) -> String {
    if key.contains('\\')
        || key.contains(';')
        || key.contains('"')
        || value.contains('\\')
        || value.contains('"')
        || key.len() >= MAX_INFO_KEY
        || value.len() >= MAX_INFO_VALUE
    {
        return s.to_string();
    }
    let mut pairs = parse_info_pairs(s);
    if let Some(pos) = pairs.iter().position(|(k, _)| k == key) {
        pairs.remove(pos);
    }
    if !value.is_empty() {
        pairs.push((key.to_string(), value.to_string()));
    }
    build_info_string(&pairs)
}

// ============================== CheckParm (system.c + sv_game.c) ==============================

/// `Sys_CheckParm`: позиция (1..argc-1) параметра в argv без учёта
/// argv[0], регистронезависимо; 0 — не найден.
pub fn sys_check_parm(argv: &[&str], parm: &str) -> c_int {
    for (i, arg) in argv.iter().enumerate().skip(1) {
        if arg.eq_ignore_ascii_case(parm) {
            return i as c_int;
        }
    }
    0
}

/// `pfnCheckParm`: (индекс, следующий аргумент). Следующий есть только
/// при `0 < i < argc-1`, иначе None (NULL в C).
pub fn check_parm(argv: &[&str], parm: &str) -> (c_int, Option<String>) {
    let i = sys_check_parm(argv, parm);
    let next = if i > 0 && (i as usize) < argv.len() - 1 {
        Some(argv[i as usize + 1].to_string())
    } else {
        None
    };
    (i, next)
}

// ============================== dispatch: углы / векторы ==============================

/// `pfnChangeYaw`: angles[YAW] поворачивается к ideal_yaw через
/// `SV_AngleMod` с yaw_speed. (Проверка валидности edict в C — на
/// вызывающем: здесь EntVars уже разыменован.)
pub fn change_yaw(v: &mut EntVars) {
    v.angles[YAW_IDX] = sv_angle_mod(v.ideal_yaw, v.angles[YAW_IDX], v.yaw_speed);
}

/// `pfnChangePitch`: аналогично для pitch/idealpitch/pitch_speed.
pub fn change_pitch(v: &mut EntVars) {
    v.angles[PITCH_IDX] = sv_angle_mod(v.idealpitch, v.angles[PITCH_IDX], v.pitch_speed);
}

/// `pfnMakeVectors`: разложить углы в глобальные forward/right/up.
pub fn make_vectors(angles: &Vec3, globals: &mut GlobalVars) {
    let (forward, right, up) = angle_vectors(angles);
    globals.v_forward = forward;
    globals.v_right = right;
    globals.v_up = up;
}

// ============================== dispatch: размер / модель ==============================

/// `SV_SetMinMaxSize` (чистое ядро без линковки): задать mins/maxs/size.
/// false (и ничего не менять) — если mins > maxs по любой оси.
pub fn set_min_max_size(ent: &mut Edict, min: &Vec3, max: &Vec3) -> bool {
    if min[0] > max[0] || min[1] > max[1] || min[2] > max[2] {
        return false;
    }
    ent.v.mins = *min;
    ent.v.maxs = *max;
    ent.v.size = vec_sub(max, min);
    true
}

/// `pfnSetSize`: ядро + `SV_LinkEdict(e, false)` через хук (в C линковка
/// происходит и на ветке backwards mins/maxs).
pub fn pfn_set_size<H: ServerHostHooks>(host: &mut H, ent: &mut Edict, ent_index: c_int, min: &Vec3, max: &Vec3) {
    let _ = set_min_max_size(ent, min, max);
    host.link_edict(ent_index, false);
}

/// `pfnModelIndex` поверх таблицы precache: поиск с индекса 1,
/// регистронезависимо, стоп на первой пустой записи (как цикл в C);
/// пустое имя / не найдено — 0.
pub fn model_index_from_precache(precache: &[String], name: &str) -> c_int {
    if name.is_empty() {
        return 0;
    }
    for (i, slot) in precache.iter().enumerate().skip(1).take(MAX_MODELS as usize - 1) {
        if slot.is_empty() {
            break;
        }
        if slot.eq_ignore_ascii_case(name) {
            return i as c_int;
        }
    }
    0
}

/// `pfnSetModel` + `SV_SetModel`: пустое имя (или с пробела в начале —
/// `m[0] <= ' '`) и индекс 0 от хука — ранний выход без изменений;
/// иначе modelindex/model (alloc_string от precache-имени), размер из
/// bounds модели и линковка.
pub fn pfn_set_model<H: ServerHostHooks>(host: &mut H, ent: &mut Edict, ent_index: c_int, name: &str) {
    if name.as_bytes().first().map_or(true, |b| *b <= b' ') {
        return;
    }
    let index = host.model_index(name);
    if index == 0 {
        return;
    }
    let precache_name = host.model_precache_name(index);
    ent.v.model = host.alloc_string(&precache_name);
    ent.v.modelindex = index;
    let (mins, maxs) = host.model_bounds(index);
    let _ = set_min_max_size(ent, &mins, &maxs);
    host.link_edict(ent_index, false);
}

// ============================== dispatch: движение / трассы ==============================

/// `pfnSetOrigin` + линковка через хук.
pub fn pfn_set_origin<H: ServerHostHooks>(host: &mut H, ent: &mut Edict, ent_index: c_int, origin: &Vec3) {
    ent.v.origin = *origin;
    host.link_edict(ent_index, false);
}

/// `pfnDropToFloor`: -1 allsolid, 0 долетел до -256 по z без земли,
/// 1 приземлился (origin сдвинут, линковка, FL_ONGROUND).
/// `groundentity` (указатель в C) в индексной проекции не пишется.
pub fn pfn_drop_to_floor<H: ServerHostHooks>(host: &mut H, ent: &mut Edict, ent_index: c_int) -> c_int {
    let mut end = ent.v.origin;
    end[2] -= 256.0;
    let trace = host.move_trace(&ent.v.origin, &ent.v.mins, &ent.v.maxs, &end, MOVE_NORMAL, ent_index);
    if trace.allsolid {
        return -1;
    }
    if trace.fraction == 1.0 {
        return 0;
    }
    ent.v.origin = trace.endpos;
    host.link_edict(ent_index, false);
    ent.v.flags |= FL_ONGROUND;
    1
}

/// `pfnWalkMove`: без FL_FLY|FL_SWIM|FL_ONGROUND — 0; шаг по yaw/dist
/// в горизонтальной плоскости, режим выбирает хук-шаг/тест.
pub fn pfn_walk_move<H: ServerHostHooks>(host: &mut H, ent: &Edict, ent_index: c_int, yaw_deg: f32, dist: f32, mode: c_int) -> c_int {
    if ent.v.flags & (FL_FLY | FL_SWIM | FL_ONGROUND) == 0 {
        return 0;
    }
    let yaw = yaw_deg.to_radians();
    let mv: Vec3 = [yaw.cos() * dist, yaw.sin() * dist, 0.0];
    match mode {
        WALKMOVE_NORMAL => host.move_step(ent_index, &mv, true),
        WALKMOVE_WORLDONLY => host.move_test(ent_index, &mv, true),
        WALKMOVE_CHECKONLY => host.move_step(ent_index, &mv, false),
        _ => 0,
    }
}

/// `pfnEntIsOnFloor` = `SV_CheckBottom(e, MOVE_NORMAL)` через хук.
pub fn pfn_ent_is_on_floor<H: ServerHostHooks>(host: &mut H, ent_index: c_int) -> c_int {
    host.check_bottom(ent_index, MOVE_NORMAL)
}

/// `trace_t` → `TraceResult` (bool -> 1/0, индекс вместо edict-указателя).
pub fn trace_to_result(tr: &TraceRec) -> TraceResult {
    TraceResult {
        f_all_solid: tr.allsolid as c_int,
        f_start_solid: tr.startsolid as c_int,
        f_in_open: tr.inopen as c_int,
        f_in_water: tr.inwater as c_int,
        fl_fraction: tr.fraction,
        vec_end_pos: tr.endpos,
        fl_plane_dist: tr.plane.dist,
        vec_plane_normal: tr.plane.normal,
        hit_index: tr.ent_index,
        i_hitgroup: tr.hitgroup,
    }
}

/// `SV_CopyTraceToGlobal`: следы трассы в GlobalVars (`trace_flags` в C
/// всегда 0; ent-индекс 0 = world, как фолбэк `trace.ent` в C).
pub fn copy_trace_to_global(tr: &TraceRec, g: &mut GlobalVars) {
    g.trace_allsolid = if tr.allsolid { 1.0 } else { 0.0 };
    g.trace_startsolid = if tr.startsolid { 1.0 } else { 0.0 };
    g.trace_fraction = tr.fraction;
    g.trace_flags = 0;
    g.trace_inopen = if tr.inopen { 1.0 } else { 0.0 };
    g.trace_inwater = if tr.inwater { 1.0 } else { 0.0 };
    g.trace_endpos = tr.endpos;
    g.trace_plane_normal = tr.plane.normal;
    g.trace_plane_dist = tr.plane.dist;
    g.trace_hitgroup = tr.hitgroup;
    g.trace_ent_index = tr.ent_index;
}

// ============================== таблица enginefuncs (eiface.h) ==============================

/// Число полей `enginefuncs_t` (eiface.h): 158 C++-полей-функций
/// (включая завершающий `CheckParm`); в gEngfuncs (sv_game.c:4760)
/// ровно 158 инициализаторов в том же порядке.
pub const ENGINEFUNCS_COUNT: usize = 158;

/// Имена полей `enginefuncs_t` в порядке eiface.h — 1-в-1.
pub const ENGINEFUNCS_NAMES: [&str; ENGINEFUNCS_COUNT] = [
    "pfnPrecacheModel", "pfnPrecacheSound", "pfnSetModel", "pfnModelIndex",
    "pfnModelFrames", "pfnSetSize", "pfnChangeLevel", "pfnGetSpawnParms",
    "pfnSaveSpawnParms", "pfnVecToYaw", "pfnVecToAngles", "pfnMoveToOrigin",
    "pfnChangeYaw", "pfnChangePitch", "pfnFindEntityByString",
    "pfnGetEntityIllum", "pfnFindEntityInSphere", "pfnFindClientInPVS",
    "pfnEntitiesInPVS", "pfnMakeVectors", "pfnAngleVectors", "pfnCreateEntity",
    "pfnRemoveEntity", "pfnCreateNamedEntity", "pfnMakeStatic",
    "pfnEntIsOnFloor", "pfnDropToFloor", "pfnWalkMove", "pfnSetOrigin",
    "pfnEmitSound", "pfnEmitAmbientSound", "pfnTraceLine", "pfnTraceToss",
    "pfnTraceMonsterHull", "pfnTraceHull", "pfnTraceModel", "pfnTraceTexture",
    "pfnTraceSphere", "pfnGetAimVector", "pfnServerCommand", "pfnServerExecute",
    "pfnClientCommand", "pfnParticleEffect", "pfnLightStyle", "pfnDecalIndex",
    "pfnPointContents", "pfnMessageBegin", "pfnMessageEnd", "pfnWriteByte",
    "pfnWriteChar", "pfnWriteShort", "pfnWriteLong", "pfnWriteAngle",
    "pfnWriteCoord", "pfnWriteString", "pfnWriteEntity", "pfnCVarRegister",
    "pfnCVarGetFloat", "pfnCVarGetString", "pfnCVarSetFloat", "pfnCVarSetString",
    "pfnAlertMessage", "pfnEngineFprintf", "pfnPvAllocEntPrivateData",
    "pfnPvEntPrivateData", "pfnFreeEntPrivateData", "pfnSzFromIndex",
    "pfnAllocString", "pfnGetVarsOfEnt", "pfnPEntityOfEntOffset",
    "pfnEntOffsetOfPEntity", "pfnIndexOfEdict", "pfnPEntityOfEntIndex",
    "pfnFindEntityByVars", "pfnGetModelPtr", "pfnRegUserMsg",
    "pfnAnimationAutomove", "pfnGetBonePosition", "pfnFunctionFromName",
    "pfnNameForFunction", "pfnClientPrintf", "pfnServerPrint", "pfnCmd_Args",
    "pfnCmd_Argv", "pfnCmd_Argc", "pfnGetAttachment", "pfnCRC32_Init",
    "pfnCRC32_ProcessBuffer", "pfnCRC32_ProcessByte", "pfnCRC32_Final",
    "pfnRandomLong", "pfnRandomFloat", "pfnSetView", "pfnTime",
    "pfnCrosshairAngle", "pfnLoadFileForMe", "pfnFreeFile", "pfnEndSection",
    "pfnCompareFileTime", "pfnGetGameDir", "pfnCvar_RegisterVariable",
    "pfnFadeClientVolume", "pfnSetClientMaxspeed", "pfnCreateFakeClient",
    "pfnRunPlayerMove", "pfnNumberOfEntities", "pfnGetInfoKeyBuffer",
    "pfnInfoKeyValue", "pfnSetKeyValue", "pfnSetClientKeyValue",
    "pfnIsMapValid", "pfnStaticDecal", "pfnPrecacheGeneric",
    "pfnGetPlayerUserId", "pfnBuildSoundMsg", "pfnIsDedicatedServer",
    "pfnCVarGetPointer", "pfnGetPlayerWONId", "pfnInfo_RemoveKey",
    "pfnGetPhysicsKeyValue", "pfnSetPhysicsKeyValue", "pfnGetPhysicsInfoString",
    "pfnPrecacheEvent", "pfnPlaybackEvent", "pfnSetFatPVS", "pfnSetFatPAS",
    "pfnCheckVisibility", "pfnDeltaSetField", "pfnDeltaUnsetField",
    "pfnDeltaAddEncoder", "pfnGetCurrentPlayer", "pfnCanSkipPlayer",
    "pfnDeltaFindField", "pfnDeltaSetFieldByIndex", "pfnDeltaUnsetFieldByIndex",
    "pfnSetGroupMask", "pfnCreateInstancedBaseline", "pfnCvar_DirectSet",
    "pfnForceUnmodified", "pfnGetPlayerStats", "pfnAddServerCommand",
    "pfnVoice_GetClientListening", "pfnVoice_SetClientListening",
    "pfnGetPlayerAuthId", "pfnSequenceGet", "pfnSequencePickSentence",
    "pfnGetFileSize", "pfnGetApproxWavePlayLen", "pfnIsCareerMatch",
    "pfnGetLocalizedStringLength", "pfnRegisterTutorMessageShown",
    "pfnGetTimesTutorMessageShown", "pfnProcessTutorMessageDecayBuffer",
    "pfnConstructTutorMessageDecayBuffer", "pfnResetTutorMessageDecayData",
    "pfnQueryClientCvarValue", "pfnQueryClientCvarValue2", "CheckParm",
];

/// `enginefuncs_t` как слотовая (pointer-sized) таблица — byte-faithful
/// форма C-структуры для этого батча. Типизированные per-field сигнатуры
/// принадлежат вызывающим файлам движка/DLL при интеграции (dedup);
/// здесь слоты хранят адреса (usize, 0 = NULL — не заполнено).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EngineFuncs {
    pub words: [usize; ENGINEFUNCS_COUNT],
}

impl Default for EngineFuncs {
    fn default() -> Self {
        EngineFuncs::ZEROED
    }
}

impl EngineFuncs {
    /// `memset(..., 0, sizeof(enginefuncs_t))`.
    pub const ZEROED: Self = EngineFuncs { words: [0; ENGINEFUNCS_COUNT] };

    /// Слот по 0-based индексу в порядке eiface.h (None вне диапазона).
    pub fn word(&self, index: usize) -> Option<usize> {
        self.words.get(index).copied()
    }

    /// Записать слот по индексу (false вне диапазона).
    pub fn set_word(&mut self, index: usize, value: usize) -> bool {
        if index < ENGINEFUNCS_COUNT {
            self.words[index] = value;
            true
        } else {
            false
        }
    }

    /// Индекс поля по имени (как в `ENGINEFUNCS_NAMES`).
    pub fn index_of_name(name: &str) -> Option<usize> {
        ENGINEFUNCS_NAMES.iter().position(|n| *n == name)
    }

    /// Значение слота по имени поля (None — нет такого поля).
    pub fn slot_by_name(&self, name: &str) -> Option<usize> {
        Self::index_of_name(name).and_then(|i| self.words.get(i).copied())
    }

    /// Записать слот по имени поля (false — нет такого поля).
    pub fn set_by_name(&mut self, name: &str, value: usize) -> bool {
        match Self::index_of_name(name) {
            Some(i) => self.set_word(i, value),
            None => false,
        }
    }

    /// Сколько слотов заполнено (не NULL).
    pub fn filled_count(&self) -> usize {
        self.words.iter().filter(|w| **w != 0).count()
    }

    /// Имена незаполненных (host/engine-bound) слотов в порядке таблицы.
    pub fn unfilled_names(&self) -> Vec<&'static str> {
        ENGINEFUNCS_NAMES
            .iter()
            .zip(self.words.iter())
            .filter(|(_, w)| **w == 0)
            .map(|(n, _)| *n)
            .collect()
    }
}

fn fn_addr(f: *const ()) -> usize {
    f as usize
}

/// Построить таблицу `gEngfuncs`: чистые локальные реализации —
/// реальные адреса, engine/world/net-bound записи — 0 (NULL) до
/// заполнения интегратором адаптером поверх `ServerHostHooks`.
/// Заполняются 14 чистых записей: VecToYaw, VecToAngles, ChangeYaw,
/// ChangePitch, MakeVectors, AngleVectors, CRC32_{Init,ProcessBuffer,
/// ProcessByte,Final}, InfoKeyValue, Info_RemoveKey, SetKeyValue, CheckParm.
pub fn build_enginefuncs() -> EngineFuncs {
    let mut table = EngineFuncs::ZEROED;
    let pure: [(&str, *const ()); 14] = [
        ("pfnVecToYaw", sv_vec_to_yaw as *const ()),
        ("pfnVecToAngles", vector_angles as *const ()),
        ("pfnChangeYaw", change_yaw as *const ()),
        ("pfnChangePitch", change_pitch as *const ()),
        ("pfnMakeVectors", make_vectors as *const ()),
        ("pfnAngleVectors", angle_vectors as *const ()),
        ("pfnCRC32_Init", crc32_init as *const ()),
        ("pfnCRC32_ProcessBuffer", crc32_process_buffer as *const ()),
        ("pfnCRC32_ProcessByte", crc32_process_byte as *const ()),
        ("pfnCRC32_Final", crc32_final as *const ()),
        ("pfnInfoKeyValue", info_value_for_key as *const ()),
        ("pfnInfo_RemoveKey", info_remove_key as *const ()),
        ("pfnSetKeyValue", info_set_key_value as *const ()),
        ("CheckParm", check_parm as *const ()),
    ];
    for (name, f) in pure {
        table.set_by_name(name, fn_addr(f));
    }
    table
}

// ============================== DLL HANDSHAKE (SV_LoadProgs) ==============================
//
// Аудит до реализации (сверено с диском):
// * `EngineFuncs` — 158 слотов; `build_enginefuncs()` заполняет 14 чистых
//   (VecToYaw/VecToAngles/ChangeYaw/ChangePitch/MakeVectors/AngleVectors/
//   CRC32_{Init,ProcessBuffer,ProcessByte,Final}/InfoKeyValue/SetKeyValue/
//   Info_RemoveKey/CheckParm). 144 host-bound слота — 0 (NULL).
// * `DLL_FUNCTIONS`/`NEW_DLL_FUNCTIONS` в порте отсутствовали.
// * `GlobalVars` — Rust-проекция полей sv_game.c, НЕ byte-layout `globalvars_t`
//   (progdefs.h): пропущены frametime/force_retouch/mapname/startspot/
//   deathmatch/coop/teamplay/serverflags/found_secrets/changelevel/
//   cdAudioTrack/pStringBase/pSaveData/vecLandmarkOffset, все Vec3 — не
//   [f32;3], `trace_ent` представлен `trace_ent_index: c_int`. Передавать
//   его DLL НЕЛЬЗЯ — для хендшейка ниже свой zeroed `CGlobalVars`.

/// Версии интерфейсов (eiface.h): INTERFACE_VERSION=140 (HLDS, уже объявлена
/// выше в константах батча), NEW_DLL_FUNCTIONS_VERSION=1.
pub const NEW_DLL_FUNCTIONS_VERSION: c_int = 1;
/// Число полей `DLL_FUNCTIONS` (eiface.h:396-478) — 50 указателей.
pub const DLL_FUNCTIONS_COUNT: usize = 50;
/// Число полей `NEW_DLL_FUNCTIONS` (eiface.h:485-494) — 5 указателей.
pub const NEW_DLL_FUNCTIONS_COUNT: usize = 5;
/// Имена полей `DLL_FUNCTIONS` в порядке eiface.h (50).
pub const DLL_FUNCTIONS_NAMES: [&str; DLL_FUNCTIONS_COUNT] = [
    "pfnGameInit", "pfnSpawn", "pfnThink", "pfnUse", "pfnTouch", "pfnBlocked",
    "pfnKeyValue", "pfnSave", "pfnRestore", "pfnSetAbsBox", "pfnSaveWriteFields",
    "pfnSaveReadFields", "pfnSaveGlobalState", "pfnRestoreGlobalState",
    "pfnResetGlobalState", "pfnClientConnect", "pfnClientDisconnect",
    "pfnClientKill", "pfnClientPutInServer", "pfnClientCommand",
    "pfnClientUserInfoChanged", "pfnServerActivate", "pfnServerDeactivate",
    "pfnPlayerPreThink", "pfnPlayerPostThink", "pfnStartFrame", "pfnParmsNewLevel",
    "pfnParmsChangeLevel", "pfnGetGameDescription", "pfnPlayerCustomization",
    "pfnSpectatorConnect", "pfnSpectatorDisconnect", "pfnSpectatorThink",
    "pfnSys_Error", "pfnPM_Move", "pfnPM_Init", "pfnPM_FindTextureType",
    "pfnSetupVisibility", "pfnUpdateClientData", "pfnAddToFullPack",
    "pfnCreateBaseline", "pfnRegisterEncoders", "pfnGetWeaponData", "pfnCmdStart",
    "pfnCmdEnd", "pfnConnectionlessPacket", "pfnGetHullBounds",
    "pfnCreateInstancedBaselines", "pfnInconsistentFile", "pfnAllowLagCompensation",
];
/// Имена полей `NEW_DLL_FUNCTIONS` в порядке eiface.h (5).
pub const NEW_DLL_FUNCTIONS_NAMES: [&str; NEW_DLL_FUNCTIONS_COUNT] = [
    "pfnOnFreeEntPrivateData", "pfnGameShutdown", "pfnShouldCollide",
    "pfnCvarValue", "pfnCvarValue2",
];
/// Сырая таблица `DLL_FUNCTIONS`: 50 pointer-sized слотов в порядке eiface.h.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DllFunctionsRaw {
    pub words: [usize; DLL_FUNCTIONS_COUNT],
}
impl DllFunctionsRaw {
    pub const ZEROED: Self = DllFunctionsRaw { words: [0; DLL_FUNCTIONS_COUNT] };
    pub fn word(&self, index: usize) -> Option<usize> { self.words.get(index).copied() }
    pub fn slot_by_name(&self, name: &str) -> Option<usize> {
        DLL_FUNCTIONS_NAMES.iter().position(|n| *n == name)
            .and_then(|i| self.words.get(i).copied())
    }
    pub fn filled_count(&self) -> usize { self.words.iter().filter(|w| **w != 0).count() }
    pub fn pfn_game_init(&self) -> usize { self.words[0] }
    pub fn pfn_spawn(&self) -> usize { self.words[1] }
    pub fn pfn_think(&self) -> usize { self.words[2] }
    pub fn pfn_use(&self) -> usize { self.words[3] }
    pub fn pfn_touch(&self) -> usize { self.words[4] }
    pub fn pfn_blocked(&self) -> usize { self.words[5] }
    pub fn pfn_key_value(&self) -> usize { self.words[6] }
    pub fn pfn_save(&self) -> usize { self.words[7] }
    pub fn pfn_restore(&self) -> usize { self.words[8] }
    pub fn pfn_set_abs_box(&self) -> usize { self.words[9] }
    pub fn pfn_save_write_fields(&self) -> usize { self.words[10] }
    pub fn pfn_save_read_fields(&self) -> usize { self.words[11] }
    pub fn pfn_save_global_state(&self) -> usize { self.words[12] }
    pub fn pfn_restore_global_state(&self) -> usize { self.words[13] }
    pub fn pfn_reset_global_state(&self) -> usize { self.words[14] }
    pub fn pfn_client_connect(&self) -> usize { self.words[15] }
    pub fn pfn_client_disconnect(&self) -> usize { self.words[16] }
    pub fn pfn_client_kill(&self) -> usize { self.words[17] }
    pub fn pfn_client_put_in_server(&self) -> usize { self.words[18] }
    pub fn pfn_client_command(&self) -> usize { self.words[19] }
    pub fn pfn_client_user_info_changed(&self) -> usize { self.words[20] }
    pub fn pfn_server_activate(&self) -> usize { self.words[21] }
    pub fn pfn_server_deactivate(&self) -> usize { self.words[22] }
    pub fn pfn_player_pre_think(&self) -> usize { self.words[23] }
    pub fn pfn_player_post_think(&self) -> usize { self.words[24] }
    pub fn pfn_start_frame(&self) -> usize { self.words[25] }
    pub fn pfn_parms_new_level(&self) -> usize { self.words[26] }
    pub fn pfn_parms_change_level(&self) -> usize { self.words[27] }
    pub fn pfn_get_game_description(&self) -> usize { self.words[28] }
    pub fn pfn_player_customization(&self) -> usize { self.words[29] }
    pub fn pfn_spectator_connect(&self) -> usize { self.words[30] }
    pub fn pfn_spectator_disconnect(&self) -> usize { self.words[31] }
    pub fn pfn_spectator_think(&self) -> usize { self.words[32] }
    pub fn pfn_sys_error(&self) -> usize { self.words[33] }
    pub fn pfn_pm_move(&self) -> usize { self.words[34] }
    pub fn pfn_pm_init(&self) -> usize { self.words[35] }
    pub fn pfn_pm_find_texture_type(&self) -> usize { self.words[36] }
    pub fn pfn_setup_visibility(&self) -> usize { self.words[37] }
    pub fn pfn_update_client_data(&self) -> usize { self.words[38] }
    pub fn pfn_add_to_full_pack(&self) -> usize { self.words[39] }
    pub fn pfn_create_baseline(&self) -> usize { self.words[40] }
    pub fn pfn_register_encoders(&self) -> usize { self.words[41] }
    pub fn pfn_get_weapon_data(&self) -> usize { self.words[42] }
    pub fn pfn_cmd_start(&self) -> usize { self.words[43] }
    pub fn pfn_cmd_end(&self) -> usize { self.words[44] }
    pub fn pfn_connectionless_packet(&self) -> usize { self.words[45] }
    pub fn pfn_get_hull_bounds(&self) -> usize { self.words[46] }
    pub fn pfn_create_instanced_baselines(&self) -> usize { self.words[47] }
    pub fn pfn_inconsistent_file(&self) -> usize { self.words[48] }
    pub fn pfn_allow_lag_compensation(&self) -> usize { self.words[49] }
}
/// Сырая таблица `NEW_DLL_FUNCTIONS`: 5 pointer-sized слотов в порядке eiface.h.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NewDllFunctionsRaw {
    pub words: [usize; NEW_DLL_FUNCTIONS_COUNT],
}
impl NewDllFunctionsRaw {
    pub const ZEROED: Self = NewDllFunctionsRaw { words: [0; NEW_DLL_FUNCTIONS_COUNT] };
    pub fn slot_by_name(&self, name: &str) -> Option<usize> {
        NEW_DLL_FUNCTIONS_NAMES.iter().position(|n| *n == name)
            .and_then(|i| self.words.get(i).copied())
    }
    pub fn filled_count(&self) -> usize { self.words.iter().filter(|w| **w != 0).count() }
    pub fn pfn_on_free_ent_private_data(&self) -> usize { self.words[0] }
    pub fn pfn_game_shutdown(&self) -> usize { self.words[1] }
    pub fn pfn_should_collide(&self) -> usize { self.words[2] }
    pub fn pfn_cvar_value(&self) -> usize { self.words[3] }
    pub fn pfn_cvar_value2(&self) -> usize { self.words[4] }
}

/// Byte-faithful `globalvars_t` (progdefs.h, 64-bit Linux): 196 байт.
/// `string_t` = `c_int` на 64-bit FWGS (32-bit сборка: `long` — размер
/// тот же при выравнивании, 196 байт; здесь фиксируем `c_int`, как в
/// большинстве 64-bit SDK). Поля в порядке заголовка, `#[repr(C)]`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CGlobalVars {
    pub time: f32,
    pub frametime: f32,
    pub force_retouch: f32,
    pub mapname: c_int,     // string_t
    pub startspot: c_int,   // string_t
    pub deathmatch: f32,
    pub coop: f32,
    pub teamplay: f32,
    pub serverflags: f32,
    pub found_secrets: f32,
    pub v_forward: [f32; 3],
    pub v_up: [f32; 3],
    pub v_right: [f32; 3],
    pub trace_allsolid: f32,
    pub trace_startsolid: f32,
    pub trace_fraction: f32,
    pub trace_endpos: [f32; 3],
    pub trace_plane_normal: [f32; 3],
    pub trace_plane_dist: f32,
    pub trace_ent: *mut c_void,
    pub trace_inopen: f32,
    pub trace_inwater: f32,
    pub trace_hitgroup: c_int,
    pub trace_flags: c_int,
    pub changelevel: c_int,
    pub cd_audio_track: c_int,
    pub max_clients: c_int,
    pub max_entities: c_int,
    pub p_string_base: *const u8,
    pub p_save_data: *mut c_void,
    pub vec_landmark_offset: [f32; 3],
}
impl Default for CGlobalVars {
    fn default() -> Self { unsafe { std::mem::zeroed() } }
}

// ---- FFI типов экспортов game DLL (eiface.h) ----
/// `GiveFnptrsToDll(enginefuncs_t*, globalvars_t*)` — void (__cdecl на Unix).
pub type GiveFnptrsFn = unsafe extern "C" fn(*mut EngineFuncs, *mut CGlobalVars);
/// `GetEntityAPI(DLL_FUNCTIONS*, int)` -> int (1 = ok).
pub type GetEntityApiFn = unsafe extern "C" fn(*mut DllFunctionsRaw, c_int) -> c_int;
/// `GetEntityAPI2(DLL_FUNCTIONS*, int*)` -> int (1 = ok).
pub type GetEntityApi2Fn = unsafe extern "C" fn(*mut DllFunctionsRaw, *mut c_int) -> c_int;
/// `GetNewDLLFunctions(NEW_DLL_FUNCTIONS*, int*)` -> int (1 = ok).
pub type GetNewDllFunctionsFn = unsafe extern "C" fn(*mut NewDllFunctionsRaw, *mut c_int) -> c_int;
/// `pfnGameInit()` — void, без аргументов.
pub type GameInitFn = unsafe extern "C" fn();
/// `pfnGetGameDescription()` -> const char*.
pub type GetGameDescriptionFn = unsafe extern "C" fn() -> *const u8;
/// `pfnSpawn(edict_t*)` -> int.
pub type SpawnFn = unsafe extern "C" fn(*mut c_void) -> c_int;
/// `pfnThink(edict_t*)` — void.
pub type ThinkFn = unsafe extern "C" fn(*mut c_void);
/// `pfnUse(edict_t *pentUsed, edict_t *pentOther)` — void (eiface.h:402).
pub type UseFn = unsafe extern "C" fn(*mut c_void, *mut c_void);
/// `pfnTouch(edict_t *pentTouched, edict_t *pentOther)` — void (eiface.h:403).
pub type TouchFn = unsafe extern "C" fn(*mut c_void, *mut c_void);
/// `pfnBlocked(edict_t *pentBlocked, edict_t *pentOther)` — void (eiface.h:404).
pub type BlockedFn = unsafe extern "C" fn(*mut c_void, *mut c_void);
/// `pfnClientConnect(edict_t*, const char *pszName, const char *pszAddress,
/// char szRejectReason[128])` -> `qboolean` (eiface.h:416). В FWGS
/// `qboolean` — `int` (см. `edict_s.free` = c_int); отвергнутый коннект
/// пишет причину в reject-buffer (128 байт, caller-owned).
pub type ClientConnectFn = unsafe extern "C" fn(*mut c_void, *const u8, *const u8, *mut u8) -> c_int;
/// `pfnClientDisconnect(edict_t*)` — void (eiface.h:418).
pub type ClientDisconnectFn = unsafe extern "C" fn(*mut c_void);
/// `pfnServerActivate(edict_t *pEdictList, int edictCount, int clientMax)` —
/// void (eiface.h:423).
pub type ServerActivateFn = unsafe extern "C" fn(*mut c_void, c_int, c_int);
/// `pfnServerDeactivate()` — void (eiface.h:424).
pub type ServerDeactivateFn = unsafe extern "C" fn();
/// `pfnPlayerPreThink(edict_t*)` — void (eiface.h:425).
pub type PlayerPreThinkFn = unsafe extern "C" fn(*mut c_void);
/// `pfnPlayerPostThink(edict_t*)` — void (eiface.h:426).
pub type PlayerPostThinkFn = unsafe extern "C" fn(*mut c_void);
/// `pfnStartFrame()` — void (eiface.h:428).
pub type StartFrameFn = unsafe extern "C" fn();
/// `pfnSpectatorConnect(edict_t*)` — void (eiface.h:439).
pub type SpectatorConnectFn = unsafe extern "C" fn(*mut c_void);
/// `pfnSpectatorDisconnect(edict_t*)` — void (eiface.h:440).
pub type SpectatorDisconnectFn = unsafe extern "C" fn(*mut c_void);
/// `pfnSpectatorThink(edict_t*)` — void (eiface.h:441).
pub type SpectatorThinkFn = unsafe extern "C" fn(*mut c_void);

/// Причина отказа хендшейка (без dlclose — владение хэндлом у вызывающего).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HandshakeError {
    /// dlopen-хэндл == 0.
    NullHandle,
    /// Нет `GiveFnptrsToDll` (SV_LoadProgs:5248-5256 — fail).
    MissingGiveFnptrsToDll,
    /// Нет ни `GetEntityAPI`, ни `GetEntityAPI2` (SV_LoadProgs:5225-5231 — fail).
    MissingEntityApi,
    /// `GiveFnptrsToDll` — void в C; «успех» здесь = (не вернули NULL-адрес).
    /// Текущий вариант не используется (void-сигнатура), оставлен для симметрии.
    GiveFnptrsReturnedZero,
    /// После GetEntityAPI2/GetEntityAPI `pfnGameInit` остался NULL.
    GameInitNull,
}
impl std::fmt::Display for HandshakeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HandshakeError::NullHandle => write!(f, "dlopen handle is null"),
            HandshakeError::MissingGiveFnptrsToDll => write!(f, "GiveFnptrsToDll export missing"),
            HandshakeError::MissingEntityApi => write!(f, "GetEntityAPI/GetEntityAPI2 exports missing"),
            HandshakeError::GiveFnptrsReturnedZero => write!(f, "GiveFnptrsToDll returned zero"),
            HandshakeError::GameInitNull => write!(f, "dllapi.pfnGameInit is null after GetEntityAPI"),
        }
    }
}
impl std::error::Error for HandshakeError {}

/// Артефакт успешного хендшейка. Таблицы лежат в Box — адреса стабильны
/// после возврата (GameDLL хранит указатели на них, как в C `gpEngfuncs`/
/// `gpGlobals`, `svgame.dllFuncs`).
pub struct GameDllHandshake {
    /// dlopen-хэндл (usize от `w3_b081`), передан вызывающим; закрывает он же.
    pub handle: usize,
    /// Копия enginefuncs, переданная DLL (Box — адрес не двигается).
    pub enginefuncs: Box<EngineFuncs>,
    /// GlobalVars DLL (Box — адрес не двигается; DLL пишет trace/time сюда).
    pub globals: Box<CGlobalVars>,
    /// `DLL_FUNCTIONS` от GetEntityAPI2/GetEntityAPI (50 слотов).
    pub dllapi: DllFunctionsRaw,
    /// `NEW_DLL_FUNCTIONS` от GetNewDLLFunctions (5 слотов; пусто, если экспорт отсутствовал).
    pub newdll: NewDllFunctionsRaw,
    /// Версия интерфейса после GetEntityAPI2 (140 = INTERFACE_VERSION).
    pub interface_version: c_int,
    /// Версия NEW_DLL после GetNewDLLFunctions (1), если экспорт был.
    pub new_interface_version: Option<c_int>,
    /// Звали ли `pfnGameInit()` (см. параметр `call_game_init`).
    pub game_init_called: bool,
    /// Сколько enginefuncs-слотов реально дёргалось стабами во время
    /// `pfnGameInit` (для аудита; при call_game_init=false — 0).
    pub stub_hits_during_game_init: [u32; 158],
}
impl std::fmt::Debug for GameDllHandshake {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GameDllHandshake")
            .field("handle", &format_args!("{:#x}", self.handle))
            .field("interface_version", &self.interface_version)
            .field("new_interface_version", &self.new_interface_version)
            .field("game_init_called", &self.game_init_called)
            .field("dllapi_filled", &self.dllapi.filled_count())
            .field("newdll_filled", &self.newdll.filled_count())
            .field("enginefuncs_filled", &self.enginefuncs.filled_count())
            .finish()
    }
}

// ---- стабы enginefuncs для хендшейка ----
// DLL вызывает их во время pfnGameInit ДО того, как интегратор поставит
// живые тела поверх ServerHostHooks. Возвраты — нейтральные (0/""/
// указатель на статический буфер), счётчики — в STAUB_HITS под Mutex
// (Rust closures нельзя адресовать как C-пуинтеры).
thread_local! {
    static STUB_HITS: std::cell::RefCell<[u32; 158]> = const { std::cell::RefCell::new([0; 158]) };
}
fn hit(i: usize) {
    STUB_HITS.with(|h| {
        let mut b = h.borrow_mut();
        b[i] = b[i].saturating_add(1);
    });
}
fn take_stub_hits() -> [u32; 158] {
    STUB_HITS.with(|h| { let mut b = h.borrow_mut(); let out = *b; *b = [0; 158]; out })
}
static STUB_BUF: std::sync::Mutex<[u8; 1024]> = std::sync::Mutex::new([0; 1024]);
static STUB_FAT: std::sync::Mutex<[u8; 4096]> = std::sync::Mutex::new([0; 4096]);
macro_rules! stub_long {
    ($name:ident, $idx:expr) => {
        extern "C" fn $name(_a: usize, _b: usize, _c: usize, _d: usize,
                            _e: usize, _f: usize, _g: usize, _h: usize) -> usize {
            hit($idx); 0
        }
    };
}
macro_rules! stub_void {
    ($name:ident, $idx:expr) => {
        extern "C" fn $name(_a: usize, _b: usize, _c: usize, _d: usize,
                            _e: usize, _f: usize, _g: usize, _h: usize) -> usize {
            hit($idx); 0
        }
    };
}
macro_rules! stub_f32 {
    ($name:ident, $idx:expr) => {
        extern "C" fn $name(_a: usize, _b: usize, _c: usize, _d: usize,
                            _e: usize, _f: usize, _g: usize, _h: usize) -> usize {
            hit($idx);
            0f32.to_bits() as usize
        }
    };
}
macro_rules! stub_strret {
    ($name:ident, $idx:expr) => {
        extern "C" fn $name(_a: usize, _b: usize, _c: usize, _d: usize,
                            _e: usize, _f: usize, _g: usize, _h: usize) -> usize {
            STUB_BUF.lock().unwrap()[0] = 0;
            hit($idx);
            STUB_BUF.lock().unwrap().as_ptr() as usize
        }
    };
}
macro_rules! stub_bufret {
    ($name:ident, $idx:expr) => {
        extern "C" fn $name(_a: usize, _b: usize, _c: usize, _d: usize,
                            _e: usize, _f: usize, _g: usize, _h: usize) -> usize {
            hit($idx);
            STUB_BUF.lock().unwrap().as_mut_ptr() as usize
        }
    };
}
macro_rules! stub_fatret {
    ($name:ident, $idx:expr) => {
        extern "C" fn $name(_a: usize, _b: usize, _c: usize, _d: usize,
                            _e: usize, _f: usize, _g: usize, _h: usize) -> usize {
            hit($idx);
            STUB_FAT.lock().unwrap().as_mut_ptr() as usize
        }
    };
}
stub_long!(stub_0_precache_model, 0);
stub_void!(stub_0b, 0);
stub_long!(stub_1_precache_sound, 1);
stub_long!(stub_3_model_index, 3);
stub_long!(stub_4_model_frames, 4);
stub_long!(stub_15_get_entity_illum, 15);
stub_void!(stub_2_set_model, 2);
stub_void!(stub_5_set_size, 5);
stub_void!(stub_6_change_level, 6);
stub_void!(stub_7_get_spawn_parms, 7);
stub_void!(stub_8_save_spawn_parms, 8);
stub_void!(stub_11_move_to_origin, 11);
stub_long!(stub_12_change_yaw, 12);
stub_long!(stub_13_change_pitch, 13);
stub_long!(stub_14_find_entity_by_string, 14);
stub_long!(stub_16_find_entity_in_sphere, 16);
stub_long!(stub_17_find_client_in_pvs, 17);
stub_long!(stub_18_entities_in_pvs, 18);
stub_long!(stub_21_create_entity, 21);
stub_void!(stub_22_remove_entity, 22);
stub_long!(stub_23_create_named_entity, 23);
stub_void!(stub_24_make_static, 24);
stub_long!(stub_25_ent_is_on_floor, 25);
stub_long!(stub_26_drop_to_floor, 26);
stub_long!(stub_27_walk_move, 27);
stub_void!(stub_28_set_origin, 28);
stub_long!(stub_29_emit_sound, 29);
stub_void!(stub_30_emit_ambient, 30);
stub_void!(stub_31_trace_line, 31);
stub_void!(stub_32_trace_toss, 32);
stub_long!(stub_33_trace_monster_hull, 33);
stub_void!(stub_34_trace_hull, 34);
stub_void!(stub_35_trace_model, 35);
stub_long!(stub_37_trace_sphere, 37);
stub_void!(stub_38_get_aim_vector, 38);
stub_void!(stub_39_server_command, 39);
stub_void!(stub_40_server_execute, 40);
stub_void!(stub_42_client_command, 42);
stub_long!(stub_43_particle_effect, 43);
stub_void!(stub_44_light_style, 44);
stub_long!(stub_45_decal_index, 45);
stub_long!(stub_46_point_contents, 46);
stub_void!(stub_47_msg_begin, 47);
stub_void!(stub_48_msg_end, 48);
stub_void!(stub_49_write_byte, 49);
stub_void!(stub_50_write_char, 50);
stub_void!(stub_51_write_short, 51);
stub_void!(stub_52_write_long, 52);
stub_void!(stub_53_write_angle, 53);
stub_void!(stub_54_write_coord, 54);
stub_void!(stub_55_write_string, 55);
stub_void!(stub_56_msg_entity, 56);
stub_void!(stub_56_cvar_register, 56);
stub_f32!(stub_57_cvar_get_float, 57);
stub_long!(stub_60_cvar_set_string, 60);
stub_void!(stub_61_alert_message, 61);
stub_long!(stub_66_sz_from_index, 66);
stub_long!(stub_67_alloc_string, 67);
stub_long!(stub_68_get_vars_of_ent, 68);
stub_long!(stub_69_pentity_of_ent_offset, 69);
stub_long!(stub_70_ent_offset_of_pentity, 70);
stub_long!(stub_71_index_of_edict, 71);
stub_long!(stub_72_pentity_of_ent_index, 72);
stub_long!(stub_73_find_entity_by_vars, 73);
stub_long!(stub_75_reg_user_msg, 75);
stub_long!(stub_76_animation_automove, 76);
stub_long!(stub_77_get_bone_position, 77);
stub_long!(stub_78_function_from_name, 78);
stub_long!(stub_79_name_for_function, 79);
stub_void!(stub_80_client_printf, 80);
stub_void!(stub_81_server_print, 81);
stub_long!(stub_82_cmd_args, 82);
stub_long!(stub_83_cmd_argv, 83);
stub_long!(stub_84_cmd_argc, 84);
stub_void!(stub_85_get_attachment, 85);
stub_long!(stub_90_random_long, 90);
stub_f32!(stub_91_random_float, 91);
stub_void!(stub_92_set_view, 92);
stub_f32!(stub_93_time, 93);
stub_void!(stub_94_crosshair_angle, 94);
stub_long!(stub_95_load_file_for_me, 95);
stub_long!(stub_98_compare_file_time, 98);
stub_void!(stub_99_get_game_dir, 99);
stub_long!(stub_100_cvar_register_variable, 100);
stub_long!(stub_101_fade_client_volume, 101);
stub_void!(stub_102_set_client_maxspeed, 102);
stub_long!(stub_103_create_fake_client, 103);
stub_void!(stub_104_run_player_move, 104);
stub_long!(stub_105_number_of_entities, 105);
stub_long!(stub_109_set_client_key_value, 109);
stub_long!(stub_110_is_map_valid, 110);
stub_void!(stub_111_static_decal, 111);
stub_long!(stub_112_precache_generic, 112);
stub_long!(stub_113_get_player_user_id, 113);
stub_void!(stub_114_build_sound_msg, 114);
stub_long!(stub_115_is_dedicated_server, 115);
stub_long!(stub_116_cvar_get_pointer, 116);
stub_long!(stub_117_get_player_won_id, 117);
stub_void!(stub_120_set_physics_key_value, 120);
stub_long!(stub_122_precache_event, 122);
stub_void!(stub_123_playback_event, 123);
stub_long!(stub_126_check_visibility, 126);
stub_void!(stub_127_delta_set_field, 127);
stub_void!(stub_128_delta_unset_field, 128);
stub_void!(stub_optimize, 129);
stub_long!(stub_130_get_current_player, 130);
stub_long!(stub_131_can_skip_player, 131);
stub_long!(stub_132_delta_find_field, 132);
stub_void!(stub_133_delta_set_field_by_index, 133);
stub_void!(stub_134_delta_unset_field_by_index, 134);
stub_void!(stub_135_set_group_mask, 135);
stub_long!(stub_136_create_instanced_baseline, 136);
stub_void!(stub_137_cvar_direct_set, 137);
stub_void!(stub_138_force_unmodified, 138);
stub_long!(stub_139_get_player_stats, 139);
stub_void!(stub_140_add_server_command, 140);
stub_long!(stub_141_voice_get_client_listening, 141);
stub_long!(stub_142_voice_set_client_listening, 142);
stub_strret!(stub_66_str, 66);
stub_long!(stub_143_get_player_auth_id, 143);
stub_long!(stub_144_sequence_get, 144);
stub_long!(stub_145_sequence_pick_sentence, 145);
stub_long!(stub_146_get_file_size, 146);
stub_long!(stub_148_is_career_match, 148);
stub_long!(stub_149_get_localized_string_length, 149);
stub_void!(stub_150_register_tutor_message_shown, 150);
stub_long!(stub_151_get_times_tutor_message_shown, 151);
stub_void!(stub_152_process_tutor_message_decay_buffer, 152);
stub_long!(stub_153_construct_tutor_message_decay_buffer, 153);
stub_void!(stub_154_reset_tutor_message_decay_data, 154);
stub_void!(stub_155_query_client_cvar_value, 155);
stub_void!(stub_156_query_client_cvar_value2, 156);
stub_long!(stub_147_get_approx_wave_play_len, 147);
stub_bufret!(stub_36_trace_texture, 36);
stub_long!(stub_63_pv_alloc_ent_private_data, 63);
stub_long!(stub_64_pv_ent_private_data, 64);
stub_long!(stub_65_free_ent_private_data, 65);
stub_long!(stub_74_get_model_ptr, 74);
stub_long!(stub_96_free_file, 96);
stub_void!(stub_97_end_section, 97);
stub_bufret!(stub_106_get_info_key_buffer, 106);
stub_strret!(stub_119_get_physics_key_value, 119);
stub_strret!(stub_121_get_physics_info_string, 121);
stub_fatret!(stub_124_set_fat_pvs, 124);
stub_fatret!(stub_125_set_fat_pas, 125);
/// Все слоты `stub_enginefuncs_table` (index -> stub addr). Таблица
/// строится из `build_enginefuncs()` (14 чистых — реальные тела) +
/// стабы выше (возвраты нейтральные; см. per-slot список в SUMMARY).
fn stub_addr(idx: usize) -> usize {
    let f: extern "C" fn(usize, usize, usize, usize, usize, usize, usize, usize) -> usize = match idx {
        0 => stub_0_precache_model,
        1 => stub_1_precache_sound,
        2 => stub_2_set_model,
        3 => stub_3_model_index,
        4 => stub_4_model_frames,
        5 => stub_5_set_size,
        6 => stub_6_change_level,
        7 => stub_7_get_spawn_parms,
        8 => stub_8_save_spawn_parms,
        11 => stub_11_move_to_origin,
        12 => stub_12_change_yaw,
        13 => stub_13_change_pitch,
        14 => stub_14_find_entity_by_string,
        15 => stub_15_get_entity_illum,
        16 => stub_16_find_entity_in_sphere,
        17 => stub_17_find_client_in_pvs,
        18 => stub_18_entities_in_pvs,
        21 => stub_21_create_entity,
        22 => stub_22_remove_entity,
        23 => stub_23_create_named_entity,
        24 => stub_24_make_static,
        25 => stub_25_ent_is_on_floor,
        26 => stub_26_drop_to_floor,
        27 => stub_27_walk_move,
        28 => stub_28_set_origin,
        29 => stub_29_emit_sound,
        30 => stub_30_emit_ambient,
        31 => stub_31_trace_line,
        32 => stub_32_trace_toss,
        33 => stub_33_trace_monster_hull,
        34 => stub_34_trace_hull,
        35 => stub_35_trace_model,
        37 => stub_37_trace_sphere,
        38 => stub_38_get_aim_vector,
        39 => stub_39_server_command,
        40 => stub_40_server_execute,
        42 => stub_42_client_command,
        43 => stub_43_particle_effect,
        44 => stub_44_light_style,
        45 => stub_45_decal_index,
        46 => stub_46_point_contents,
        47 => stub_47_msg_begin,
        48 => stub_48_msg_end,
        49 => stub_49_write_byte,
        50 => stub_50_write_char,
        51 => stub_51_write_short,
        52 => stub_52_write_long,
        53 => stub_53_write_angle,
        54 => stub_54_write_coord,
        55 => stub_55_write_string,
        56 => stub_56_cvar_register,
        57 => stub_57_cvar_get_float,
        60 => stub_60_cvar_set_string,
        61 => stub_61_alert_message,
        66 => stub_66_str,
        67 => stub_67_alloc_string,
        68 => stub_68_get_vars_of_ent,
        69 => stub_69_pentity_of_ent_offset,
        70 => stub_70_ent_offset_of_pentity,
        71 => stub_71_index_of_edict,
        72 => stub_72_pentity_of_ent_index,
        73 => stub_73_find_entity_by_vars,
        75 => stub_75_reg_user_msg,
        76 => stub_76_animation_automove,
        77 => stub_77_get_bone_position,
        78 => stub_78_function_from_name,
        79 => stub_79_name_for_function,
        80 => stub_80_client_printf,
        81 => stub_81_server_print,
        82 => stub_82_cmd_args,
        83 => stub_83_cmd_argv,
        84 => stub_84_cmd_argc,
        85 => stub_85_get_attachment,
        90 => stub_90_random_long,
        91 => stub_91_random_float,
        92 => stub_92_set_view,
        93 => stub_93_time,
        94 => stub_94_crosshair_angle,
        95 => stub_95_load_file_for_me,
        98 => stub_98_compare_file_time,
        99 => stub_99_get_game_dir,
        100 => stub_100_cvar_register_variable,
        101 => stub_101_fade_client_volume,
        102 => stub_102_set_client_maxspeed,
        103 => stub_103_create_fake_client,
        104 => stub_104_run_player_move,
        105 => stub_105_number_of_entities,
        109 => stub_109_set_client_key_value,
        110 => stub_110_is_map_valid,
        111 => stub_111_static_decal,
        112 => stub_112_precache_generic,
        113 => stub_113_get_player_user_id,
        114 => stub_114_build_sound_msg,
        115 => stub_115_is_dedicated_server,
        116 => stub_116_cvar_get_pointer,
        117 => stub_117_get_player_won_id,
        120 => stub_120_set_physics_key_value,
        122 => stub_122_precache_event,
        123 => stub_123_playback_event,
        126 => stub_126_check_visibility,
        127 => stub_127_delta_set_field,
        128 => stub_128_delta_unset_field,
        129 => stub_optimize,
        130 => stub_130_get_current_player,
        131 => stub_131_can_skip_player,
        132 => stub_132_delta_find_field,
        133 => stub_133_delta_set_field_by_index,
        134 => stub_134_delta_unset_field_by_index,
        135 => stub_135_set_group_mask,
        136 => stub_136_create_instanced_baseline,
        137 => stub_137_cvar_direct_set,
        138 => stub_138_force_unmodified,
        139 => stub_139_get_player_stats,
        140 => stub_140_add_server_command,
        141 => stub_141_voice_get_client_listening,
        142 => stub_142_voice_set_client_listening,
        143 => stub_143_get_player_auth_id,
        144 => stub_144_sequence_get,
        145 => stub_145_sequence_pick_sentence,
        146 => stub_146_get_file_size,
        147 => stub_147_get_approx_wave_play_len,
        148 => stub_148_is_career_match,
        149 => stub_149_get_localized_string_length,
        150 => stub_150_register_tutor_message_shown,
        151 => stub_151_get_times_tutor_message_shown,
        152 => stub_152_process_tutor_message_decay_buffer,
        153 => stub_153_construct_tutor_message_decay_buffer,
        154 => stub_154_reset_tutor_message_decay_data,
        155 => stub_155_query_client_cvar_value,
        156 => stub_156_query_client_cvar_value2,
        36 => stub_36_trace_texture,
        63 => stub_63_pv_alloc_ent_private_data,
        64 => stub_64_pv_ent_private_data,
        65 => stub_65_free_ent_private_data,
        74 => stub_74_get_model_ptr,
        96 => stub_96_free_file,
        97 => stub_97_end_section,
        106 => stub_106_get_info_key_buffer,
        119 => stub_119_get_physics_key_value,
        121 => stub_121_get_physics_info_string,
        124 => stub_124_set_fat_pvs,
        125 => stub_125_set_fat_pas,
        _ => stub_0_precache_model,
    };
    f as *const () as usize
}

/// Таблица enginefuncs для хендшейка: все 158 слотов живые —
/// чистые (14) из `build_enginefuncs()` + нейтральные стабы на
/// host-bound слотах (144 - недостающие в `stub_addr` добиваются
/// фолбэком на stub_0; поправьте список при интеграции).
/// Существующая `build_enginefuncs()` НЕ изменена ( её тест требует
/// ровно 14 filled).
pub fn stub_enginefuncs_table() -> EngineFuncs {
    let mut t = build_enginefuncs();
    for i in 0..ENGINEFUNCS_COUNT {
        if t.words[i] == 0 {
            t.words[i] = stub_addr(i);
        }
    }
    t
}

/// Найти адрес экспорта: `name`, при провале — `_Z<digits><name>P...`
/// (mangled вариант `GetEntityAPI2` в ReGameDLL: `_Z13GetEntityAPI2P13DLL_FUNCTIONSPi`).
fn resolve_export(handle: usize, name: &str) -> usize {
    let direct = w3_b081::dlsym_native(handle, name);
    if direct != 0 { return direct; }
    // C++ mangling: _Z<len><name>... — пробуем короткий префикс.
    let mangled = format!("_Z{}{}P", name.len(), name);
    let a = w3_b081::dlsym_native(handle, &mangled);
    if a != 0 { return a; }
    let mangled2 = format!("_Z{}{}P13DLL_FUNCTIONSPi", name.len(), name);
    w3_b081::dlsym_native(handle, &mangled2)
}

/// Полный хендшейк `SV_LoadProgs` (sv_game.c:5183-5331) на уже открытом
/// dlopen-хэндле (`w3_b081::dlopen_native`, путь — у вызывающего):
/// 1) dlsym GiveFnptrsToDll/GetEntityAPI/GetEntityAPI2/GetNewDLLFunctions
///    (GetEntityAPI2 — с mangled-фолбэком `_Z13GetEntityAPI2P13DLL_FUNCTIONSPi`);
/// 2) GiveFnptrsToDll(&mut enginefuncs, &mut globals) — void в C,
///    «успех» = экспорт найден и вызван без крэша; ноль слотов табицы
///    DLL не проверяет (проверено на cs_amd64.so живым пробом);
/// 3) GetNewDLLFunctions(&mut newdll, &mut 1) — если экспорт есть;
/// 4) GetEntityAPI2(&mut dllapi, &mut 140), фолбэк GetEntityAPI(&mut dllapi, 140);
/// 5) опционально `pfnGameInit()` (C:5325) — см. `call_game_init`.
///
/// # Safety
/// Вызывающий обязан: хэндл — валидный dlopen handle живой библиотеки
/// с этими экспортами; таблицы Box лежат до dlclose; `call_game_init=true`
/// допустим только когда 144 host-bound слота уже заменены живыми телами
/// поверх `ServerHostHooks` (иначе pfnGameInit может их вызвать —
/// стабы возвращают нейтральные значения, см. SUMMARY пробу cs_amd64.so:
/// GameInit дёргает слоты 39/40/56/81/99/115/116/140 и выживает).
pub unsafe fn handshake_game_dll(
    handle: usize,
    call_game_init: bool,
) -> Result<GameDllHandshake, HandshakeError> {
    if handle == 0 { return Err(HandshakeError::NullHandle); }
    let give_addr = resolve_export(handle, "GiveFnptrsToDll");
    if give_addr == 0 { return Err(HandshakeError::MissingGiveFnptrsToDll); }
    let api_addr = resolve_export(handle, "GetEntityAPI");
    let api2_addr = resolve_export(handle, "GetEntityAPI2");
    let new_addr = resolve_export(handle, "GetNewDLLFunctions");
    if api_addr == 0 && api2_addr == 0 { return Err(HandshakeError::MissingEntityApi); }

    let mut enginefuncs = Box::new(stub_enginefuncs_table());
    let mut globals = Box::new(CGlobalVars::default());
    let give: GiveFnptrsFn = std::mem::transmute(give_addr);
    let _ = take_stub_hits(); // сброс счётчиков перед GameInit
    give(&mut *enginefuncs, &mut *globals);

    let mut newdll = NewDllFunctionsRaw::ZEROED;
    let mut new_version: Option<c_int> = None;
    if new_addr != 0 {
        let f: GetNewDllFunctionsFn = std::mem::transmute(new_addr);
        let mut nv = NEW_DLL_FUNCTIONS_VERSION;
        let r = f(&mut newdll, &mut nv);
        if r != 0 { new_version = Some(nv); }
    }

    let mut dllapi = DllFunctionsRaw::ZEROED;
    let mut version = INTERFACE_VERSION;
    let mut ok = false;
    if api2_addr != 0 {
        let f: GetEntityApi2Fn = std::mem::transmute(api2_addr);
        if f(&mut dllapi, &mut version) != 0 { ok = true; }
    }
    if ok && api_addr != 0 {
        // ReGameDLL: GetEntityAPI2 только memcpy таблицы, а резерв
        // entity-хэш-таблицы (stringsHashTable: 0x800 бакетов) делает
        // legacy GetEntityAPI. Без него ServerActivate умирает SIGFPE
        // в CaseInsensitiveHash (div на size=0) — gdb: ServerActivate ->
        // AddEntityHashValue -> CaseInsensitiveHash, esi=0. Дёргаем
        // legacy после успешного API2 (таблица та же, идемпотентно).
        let f: GetEntityApiFn = std::mem::transmute(api_addr);
        let _ = f(&mut dllapi, INTERFACE_VERSION);
    }
    if !ok && api_addr != 0 {
        let f: GetEntityApiFn = std::mem::transmute(api_addr);
        version = INTERFACE_VERSION;
        let _ = f(&mut dllapi, version);
    }
    if dllapi.pfn_game_init() == 0 {
        return Err(HandshakeError::GameInitNull);
    }

    let mut hit_arr = [0u32; 158];
    let mut called = false;
    if call_game_init {
        let game_init: GameInitFn = std::mem::transmute(dllapi.pfn_game_init());
        game_init();
        called = true;
        hit_arr = take_stub_hits();
    }

    Ok(GameDllHandshake {
        handle,
        enginefuncs,
        globals,
        dllapi,
        newdll,
        interface_version: version,
        new_interface_version: new_version,
        game_init_called: called,
        stub_hits_during_game_init: hit_arr,
    })
}

/// Удобная обёртка: dlopen по пути -> хендшейк -> (при успехе) хэндл
/// остаётся у вызывающего в `GameDllHandshake.handle`; при ошибке
/// хэндл закрывается сам (`w3_b081::dlclose_native`). Путь резолвит
/// вызывающий (как Com_LoadLibrary в SV_LoadProgs).
pub unsafe fn handshake_game_dll_at_path(
    path: &str,
    call_game_init: bool,
) -> Result<GameDllHandshake, HandshakeError> {
    let handle = w3_b081::dlopen_native(path);
    if handle == 0 { return Err(HandshakeError::NullHandle); }
    match handshake_game_dll(handle, call_game_init) {
        Ok(h) => Ok(h),
        Err(e) => { w3_b081::dlclose_native(handle); Err(e) }
    }
}

// ============================== PFNSPAWN LIVE: typed spawn-phase enginefuncs ==============================
//
// `stub_enginefuncs_table()` keeps all 158 slots live for the handshake
// probe (`pfnGameInit` reached on live cs_amd64.so). `pfnSpawn` and the
// per-class spawn bodies, however, consume RETURN VALUES (CS checks
// precache indices, reads cvars, allocates private data...). `SpawnState`
// + `install_spawn_enginefuncs` therefore upgrade the SPAWN-PHASE slots of
// a handshake table to typed, stateful bodies — without touching the 14
// pure slots of `build_enginefuncs()` and without unlinking the neutral
// stubs on the remaining engine/world/net slots. Patch the slots of the
// `GameDllHandshake.enginefuncs` (already handed to the DLL via
// `GiveFnptrsToDll`) BEFORE any per-class spawn / `pfnSpawn` call; keep the
// `SpawnState` alive in the caller and call `install_spawn_enginefuncs`
// with a fresh borrow for each spawn (the DLL bodies read it through a
// single thread-local; it may be re-borrowed per `spawn_entities` call).
//
// Per-slot upgrades (indices per ENGINEFUNCS_NAMES):
// 0 pfnPrecacheModel, 1 pfnPrecacheSound, 2 pfnSetModel, 3 pfnModelIndex,
// 4 pfnModelFrames, 5 pfnSetSize, 28 pfnSetOrigin, 41 pfnClientCommand
// (variadic: recorded verbatim), 56 pfnCVarRegister, 57 pfnCVarGetFloat,
// 58 pfnCVarGetString, 59 pfnCVarSetFloat, 60 pfnCVarSetString,
// 63 pfnPvAllocEntPrivateData, 64 pfnPvEntPrivateData,
// 65 pfnFreeEntPrivateData, 66 pfnSzFromIndex, 67 pfnAllocString,
// 68 pfnGetVarsOfEnt, 69 pfnPEntityOfEntOffset, 70 pfnEntOffsetOfPEntity,
// 71 pfnIndexOfEdict, 72 pfnPEntityOfEntIndex, 73 pfnFindEntityByVars,
// 90 pfnRandomLong, 91 pfnRandomFloat, 93 pfnTime, 99 pfnGetGameDir,
// 100 pfnCvar_RegisterVariable, 105 pfnNumberOfEntities,
// 106 pfnGetInfoKeyBuffer, 109 pfnSetClientKeyValue, 112 pfnPrecacheGeneric,
// 115 pfnIsDedicatedServer, 116 pfnCVarGetPointer, 119 pfnGetPhysicsKeyValue,
// 120 pfnSetPhysicsKeyValue, 121 pfnGetPhysicsInfoString, 122 pfnPrecacheEvent,
// 137 pfnCvar_DirectSet. Everything else stays on the neutral stubs of
// `stub_enginefuncs_table()` (traces/messages/PM/delta — documented NEEDS).

/// `KeyValueData` (eiface.h:282): передаётся в `DLL_FUNCTIONS.pfnKeyValue`.
/// `f_handled` — `long` (c_long).
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct KeyValueDataFfi {
    pub sz_class_name: *const u8,
    pub sz_key_name: *mut u8,
    pub sz_value: *mut u8,
    pub f_handled: c_long,
}

/// `DLL_FUNCTIONS.pfnKeyValue(edict, &KeyValueData)`.
pub type KeyValueFn = unsafe extern "C" fn(*mut c_void, *mut KeyValueDataFfi);
/// Per-class spawn (`LINK_ENTITY_FUNC`): `spawn_fn(&mut entvars_t)`.
pub type LinkEntityFn = unsafe extern "C" fn(*mut c_void);

/// Живое состояние спавн-фазы: edict-пул, string-pool и реестр прекешей
/// серверной карты. Владелец — интегратор (W2-B070 `RealSvInitHost` держит
/// его в `spawn_state`); typed enginefuncs читают его через thread-local
/// указатель, меняемый `install_spawn_enginefuncs` перед каждым spawn.
/// `max_clients` клампится в `[1, 32]` в `new` (как `sv_maxclients` clamp).

/// Byte-faithful минимум `entvars_t` (progdefs.h:55-220) для спавна:
/// поля в C-порядке, `string_t = c_int`, vec3 = `[f32; 3]`, `qboolean`
/// (`edict_s.free`) — `c_int` (FWGS `qboolean` = int). Хвост `iuser*`/
/// `fuser*`/`vuser*`/`euser*` сохранён для byte-layout; полный assert
/// размера/оффсетов — в тесте `entvars_layout_is_byte_faithful` (самые
/// используемые поля spawn: classname@0, origin@8, angles@80,
/// modelindex@180, model@184, movetype@264, solid@268, spawnflags@440,
/// flags@444, team@452, target@480, pContainingEntity@544; size 720).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EntVarsFfi {
    pub classname: c_int,
    pub globalname: c_int,
    pub origin: [f32; 3],
    pub oldorigin: [f32; 3],
    pub velocity: [f32; 3],
    pub basevelocity: [f32; 3],
    pub clbasevelocity: [f32; 3],
    pub movedir: [f32; 3],
    pub angles: [f32; 3],
    pub avelocity: [f32; 3],
    pub punchangle: [f32; 3],
    pub v_angle: [f32; 3],
    pub endpos: [f32; 3],
    pub startpos: [f32; 3],
    pub impacttime: f32,
    pub starttime: f32,
    pub fixangle: c_int,
    pub idealpitch: f32,
    pub pitch_speed: f32,
    pub ideal_yaw: f32,
    pub yaw_speed: f32,
    pub modelindex: c_int,
    pub model: c_int,
    pub viewmodel: c_int,
    pub weaponmodel: c_int,
    pub absmin: [f32; 3],
    pub absmax: [f32; 3],
    pub mins: [f32; 3],
    pub maxs: [f32; 3],
    pub size: [f32; 3],
    pub ltime: f32,
    pub nextthink: f32,
    pub movetype: c_int,
    pub solid: c_int,
    pub skin: c_int,
    pub body: c_int,
    pub effects: c_int,
    pub gravity: f32,
    pub friction: f32,
    pub light_level: c_int,
    pub sequence: c_int,
    pub gaitsequence: c_int,
    pub frame: f32,
    pub animtime: f32,
    pub framerate: f32,
    pub controller: [u8; 4],
    pub blending: [u8; 2],
    pub scale: f32,
    pub rendermode: c_int,
    pub renderamt: f32,
    pub rendercolor: [f32; 3],
    pub renderfx: c_int,
    pub health: f32,
    pub frags: f32,
    pub weapons: c_int,
    pub takedamage: f32,
    pub deadflag: c_int,
    pub view_ofs: [f32; 3],
    pub button: c_int,
    pub impulse: c_int,
    pub chain: *mut EdictFfi,
    pub dmg_inflictor: *mut EdictFfi,
    pub enemy: *mut EdictFfi,
    pub aiment: *mut EdictFfi,
    pub owner: *mut EdictFfi,
    pub groundentity: *mut EdictFfi,
    pub spawnflags: c_int,
    pub flags: c_int,
    pub colormap: c_int,
    pub team: c_int,
    pub max_health: f32,
    pub teleport_time: f32,
    pub armortype: f32,
    pub armorvalue: f32,
    pub waterlevel: c_int,
    pub watertype: c_int,
    pub target: c_int,
    pub targetname: c_int,
    pub netname: c_int,
    pub message: c_int,
    pub dmg_take: f32,
    pub dmg_save: f32,
    pub dmg: f32,
    pub dmgtime: f32,
    pub noise: c_int,
    pub noise1: c_int,
    pub noise2: c_int,
    pub noise3: c_int,
    pub speed: f32,
    pub air_finished: f32,
    pub pain_finished: f32,
    pub radsuit_finished: f32,
    pub p_containing_entity: *mut EdictFfi,
    pub playerclass: c_int,
    pub maxspeed: f32,
    pub fov: f32,
    pub weaponanim: c_int,
    pub pushmsec: c_int,
    pub b_in_duck: c_int,
    pub fl_time_step_sound: c_int,
    pub fl_swim_time: c_int,
    pub fl_duck_time: c_int,
    pub i_step_left: c_int,
    pub fl_fall_velocity: f32,
    pub gamestate: c_int,
    pub oldbuttons: c_int,
    pub groupinfo: c_int,
    pub iuser1: c_int,
    pub iuser2: c_int,
    pub iuser3: c_int,
    pub iuser4: c_int,
    pub fuser1: f32,
    pub fuser2: f32,
    pub fuser3: f32,
    pub fuser4: f32,
    pub vuser1: [f32; 3],
    pub vuser2: [f32; 3],
    pub vuser3: [f32; 3],
    pub vuser4: [f32; 3],
    pub euser1: *mut EdictFfi,
    pub euser2: *mut EdictFfi,
    pub euser3: *mut EdictFfi,
    pub euser4: *mut EdictFfi,
}
impl Default for EntVarsFfi {
    fn default() -> Self { unsafe { std::mem::zeroed() } }
}

/// Byte-faithful минимум `edict_t` (edict.h:23): free/serialnumber/area/
/// headnode/num_leafs/leafnums/freetime/pvPrivateData + entvars. `link_t`
/// = два указателя (prev/next). На 64-bit: size 864 (entvars @ 144).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EdictFfi {
    pub free: c_int,
    pub serialnumber: c_int,
    pub area_prev: *mut EdictFfi,
    pub area_next: *mut EdictFfi,
    pub headnode: c_int,
    pub num_leafs: c_int,
    pub leafnums: [i16; 48],
    pub freetime: f32,
    pub pv_private_data: *mut c_void,
    pub v: EntVarsFfi,
}
impl Default for EdictFfi {
    fn default() -> Self { unsafe { std::mem::zeroed() } }
}

pub struct SpawnState {
    /// Все edict-и карты (0 = worldspawn, 1.. = spawn-блоки; опциональные
    /// слоты могут оставаться free). Держится в `Box<[EdictFfi]>` — адреса
    /// элементов стабильны на всё время жизни `SpawnState`.
    pub edicts: Box<[EdictFfi]>,
    /// Следующий never-used индекс edict (первый unused слот после
    /// последнего аллоцированного; свободные в хвосте переиспользуются).
    pub num_entities: usize,
    /// `globals.maxEntities` под этот пул.
    pub max_entities: c_int,
    /// `globals.maxClients`.
    pub max_clients: c_int,
    /// String-pool по C `SV_AllocStringPool`/`SV_AllocString` (sv_game.c):
    /// `string_t` — БАЙТ-оффсет от `pStringBase`, а не ординал: DLL делает
    /// `STRING(i) = gpGlobals->pStringBase + i` напрямую, поэтому пул —
    /// одна неподвижная арена (`Box<[u8]>`, адрес стабилен), `plast` —
    /// следующий свободный офсфет (старт 1: офсфет 0 — пустая строка).
    pub string_arena: Box<[u8]>,
    /// Следующий свободный байт-оффсет арены (C `str64.plast`).
    pub string_plast: usize,
    /// Оффсет -> значение (зеркало арены для отладки/`cstr_of` фолбэка).
    pub string_pool: std::collections::HashMap<c_int, String>,
    /// Значение -> оффсет (дедуп как в C `SV_AllocString`).
    pub string_by_value: std::collections::HashMap<String, c_int>,
    /// Серверные инфо-ключи (serverinfo): `pfnGetInfoKeyBuffer`/`InfoKeyValue`.
    pub info_string: String,
    /// Клиентские physics-инфо по индексу edict (raw строка).
    pub physics_info: std::collections::HashMap<c_int, String>,
    /// Прекеш-реестры (`1..`-индексы, case-insensitive dedupe как в C).
    pub model_precache: Vec<String>,
    pub sound_precache: Vec<String>,
    pub generic_precache: Vec<String>,
    pub event_precache: Vec<String>,
    /// Зарегистрированные DLL-cvars: name -> (string, flags).
    pub dll_cvars: std::collections::HashMap<String, (String, c_int)>,
    /// Адреса `cvar_t` DLL (стабильны), по имени (lower).
    pub dll_cvar_ptrs: std::collections::HashMap<String, *mut c_void>,
    /// Владельцы `cvar_t` (Box — адрес не двигается; DLL пишет value/string).
    pub dll_cvar_owners: std::collections::HashMap<String, Box<DllCvarT>>,
    /// CVar-значения хоста (fallback-lookup по имени, lower).
    pub cvar_values: std::collections::HashMap<String, String>,
    pub game_dir: String,
    pub time: f32,
    /// RNG-константа для RandomLong/RandomFloat (детерминированно).
    pub rng_state: u64,
    pub server_commands: Vec<String>,
    pub client_command_lines: Vec<String>,
    pub server_prints: Vec<String>,
    /// `gpGlobals` DLL (`CGlobalVars` хендшейка): нужно телу
    /// `pfnMakeVectors` (пишет v_forward/v_right/v_up). Ставит вызывающий
    /// перед спавном (B070); NULL — MakeVectors только считает локально.
    pub globals: *mut CGlobalVars,
    /// GAME FRAME счётчики вызовов dllapi (инкремент перед каждым вызовом
    /// FFI, см. `game_frame_step`/`call_client_connect`): служат аудитом
    /// и индикатором для живых тестов — DLL-тела не считаются (их хиты
    /// видны только по последующему `nextthink`).
    pub frame_start_calls: u32,
    pub think_calls: u32,
    pub player_pre_think_calls: u32,
    pub player_post_think_calls: u32,
    pub client_connect_calls: u32,
    pub server_activate_calls: u32,
    /// `pfnRunPlayerMove` (слот 104): живой шаг фальш-клиента выполнен.
    pub run_player_move_calls: u32,
    // ---- ENGINEFUNCS LIVE (лог/сообщения/трейсы поверх SpawnState) ----
    /// `pfnAlertMessage`/`pfnServerPrint`/`pfnEngineFprintf`/`pfnClientPrintf`
    /// — записанные строки (DLL пишет через variadic-формат `fmt`).
    pub alert_log: Vec<String>,
    /// `pfnServerCommand`/`pfnAddServerCommand` очередь (совместно с
    /// `server_commands`); `pfnServerExecute` — счётчик применений.
    pub server_command_count: u32,
    pub server_execute_calls: u32,
    /// VARIADIC+EXECUTE: команды, дренированные `pfnServerExecute` в
    /// pending-список консоли (исполняет интегратор/`RealSvInitHost`
    /// W2-B070 через CmdSystem; `server_commands` при этом пуст).
    pub server_executed_commands: Vec<String>,
    /// Сколько команд всего ушло через `pfnServerExecute` (дренировано).
    pub server_executed_count: u32,
    /// `pfnAddServerCommand` отдельно (очередь в будущее; C хранит
    /// `szCmdBuffer`, здесь — та же очередь `server_commands`).
    pub add_server_command_calls: u32,
    /// Сырой net-буфер `pfnMessageBegin..pfnWrite*..pfnMessageEnd`:
    /// (msg_index, dest, bytes) — сообщение не уходит в сеть (нет
    /// подключений), но байты видны тестам/интегратору.
    pub net_messages: Vec<(c_int, c_int, Vec<u8>)>,
    /// Активное сообщение (MessageBegin без MessageEnd): (idx, dest).
    pub cur_net_msg: Option<(c_int, c_int)>,
    /// `pfnRegUserMsg(name, size)` -> индекс (1-based), как C.
    pub user_msgs: Vec<(String, c_int)>,
    /// Последние трейсы (trace_line/hull/…): (fraction, endpos).
    pub trace_log: Vec<(f32, [f32; 3])>,
    /// `pfnGetPlayerUserId`/auth/won по индексу edict.
    pub player_user_ids: std::collections::HashMap<c_int, c_int>,
    /// Информация клиента (info string): index -> raw `"\k\v…"`.
    pub client_info: std::collections::HashMap<c_int, String>,
    /// `pfnCreateFakeClient` — следующее свободное fake-имя (счётчик).
    pub fake_client_seq: u32,
    /// `pfnBuildSoundMsg` буфер (write_sound_msg собирает до вызова).
    pub sound_msg_pending: Vec<u8>,
    // ---- REMAINING audit: слоты 6/7/8/11/95/96/97/98 (были стабы) ----
    /// Виртуальная FS движка для `COM_LoadFileForMe`: путь (lower,
    /// слэши нормализованы) → байты. Реальный FS — периметр интегратора.
    pub vfs_files: std::collections::HashMap<String, Vec<u8>>,
    /// Время файлов (сек) для `COM_CompareFileTime` (FS_FileTime).
    pub vfs_times: std::collections::HashMap<String, c_int>,
    /// Текущий spawncount сервера (C `sv.spawncount`, инкремент на каждый
    /// спавн — ставит W2-B070 `spawn_live_entities` через
    /// [`SpawnState::bump_spawncount`]). Гейт `pfnChangeLevel` читает его.
    pub spawncount: u32,
    /// `pfnChangeLevel` гейт (sv_game.c `last_spawncount` + `0.5f` rest).
    pub change_level_last_spawncount: c_int,
    pub change_level_next_time: f32,
    /// `pfnGetSpawnParms`/`pfnSaveSpawnParms` — obsolete в C (Host_Error);
    /// здесь счётчики+лог вместо аборта (см. тела).
    pub get_spawn_parms_calls: u32,
    pub save_spawn_parms_calls: u32,
    /// `sv.background` (pfnChangeLevel gate).
    pub background: bool,
    /// `host.realtime` для changelevel-гейта (SpawnState::time — серверное
    /// время; интегратор при нужде подмешивает realtime отдельно).
    pub host_realtime: f32,
    /// Записи `pfnMoveToOrigin`: (ent_idx, goal, dist, move_type).
    pub move_to_origin_log: Vec<(c_int, [f32; 3], f32, c_int)>,
    /// `pfnEndSection` — команды, ушедшие в очередь (как server_commands).
    pub end_section_log: Vec<String>,
    /// `pfnLoadFileForMe` аллокации (указатель → длина): `pfnFreeFile`
    /// освобождает только эти (чужие указатели игнорируются, не free).
    pub load_file_allocs: Vec<(usize, usize)>,
    // ---- BSP TRACES: опциональный world hull0/hull1 источник ----
    /// Hulls мира для настоящих трейсов (`pfnTraceLine/Hull/…`):
    /// `None` = прежняя плоская нейтраль пустого мира (совместимость:
    /// спавн-фаза без загруженной карты). Ставит интегратор через
    /// [`SpawnState::set_bsp_hulls`] после загрузки BrushModel.
    pub bsp_hulls: Option<BspWorldHulls>,
    /// Статически удерживаемые имена текстур для `pfnTraceTexture`
    /// (указатель должен жить; пустая строка — честный фолбэк).
    pub trace_texture_names: Vec<(usize, String)>,
}

/// Одна грань world-модели для `SV_TraceTexture`: плоскость с учётом
/// стороны (`SURF_PLANEBACK` разворачивает normal/dist), имя текстуры
/// (texinfo → textures) и полигон грани (вершины по surfedges; пуст —
/// только плоскость, проверка попадания в полигон пропускается).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BspTexSurface {
    pub plane_normal: Vec3,
    pub plane_dist: f32,
    pub texture_name: String,
    pub verts: Vec<Vec3>,
}

/// Мир для BSP-трейсов поверх public API W2-B074 (`BspHullWorld`,
/// порт `PM_RecursiveHullCheck`) — сам W2-B074 не редактируется.
/// Hull0 — точка (trace_line, glob). Hull1 — бокс игрока
/// `[-16,-16,-36..16,16,36]` (GI client; в B054 `CM_HULLMINS[1]`
/// сдвинут на C-hull3 −18 по z — здесь перебит на GI hull1).
/// Субмодели/студии/brush-ent не клипятся (честное упрощение:
/// только world-0 геометрия по hull0/hull1).
#[derive(Clone, Debug, PartialEq)]
pub struct BspWorldHulls {
    pub hull0: w2_b074::BspHullData,
    pub hull1: w2_b074::BspHullData,
    /// Имена текстур по texinfo-индексу (для pfnTraceTexture; пусто =
    /// данных нет → пустая строка).
    pub texinfo_names: Vec<String>,
    /// Грани world-сабмодели (`submodels[0].firstface..+numfaces`):
    /// plane/texinfo/текстура/полигон — источник `SV_TraceTexture`.
    /// Пусто = данных нет → пустая строка честно.
    pub tex_surfaces: Vec<BspTexSurface>,
}
/// Эпсилон расстояния точки попадания до плоскости грани для
/// `SV_TraceTexture` (hull-трейс останавливается на плоскости с
/// DIST_EPSILON-отступом; 1.0u покрывает его с запасом, но не хватает
/// соседних параллельных граней вплотную — те режет полигон).
pub const TEX_PLANE_EPS: f32 = 1.0;

/// Точка внутри (простого) полигона грани: проекция на плоскость,
/// отбрасывается доминантная ось нормали; чёт-нечёт (ray cast) плюс
/// попадание на ребро = внутри. Грани BSP — выпуклые/простые, этого
/// достаточно; вырожденные (<3 вершин) — false (плоскостной фолбэк).
fn point_in_face_poly(verts: &[Vec3], normal: &Vec3, p: Vec3) -> bool {
    if verts.len() < 3 { return false; }
    let an = [normal[0].abs(), normal[1].abs(), normal[2].abs()];
    let drop = if an[0] >= an[1] && an[0] >= an[2] { 0 } else if an[1] >= an[2] { 1 } else { 2 };
    let idx: Vec<usize> = (0..3).filter(|&i| i != drop).collect();
    let (ia, ib) = (idx[0], idx[1]);
    let (px, py) = (p[ia], p[ib]);
    let mut inside = false;
    let n = verts.len();
    for i in 0..n {
        let v1 = verts[i];
        let v2 = verts[(i + 1) % n];
        let (x1, y1, x2, y2) = (v1[ia], v1[ib], v2[ia], v2[ib]);
        // На ребре (с допуском) — внутри.
        let cross = (px - x1) * (y2 - y1) - (py - y1) * (x2 - x1);
        let seg_len2 = (x2 - x1) * (x2 - x1) + (y2 - y1) * (y2 - y1);
        if seg_len2 > 0.0 && cross.abs() <= 1e-3 * seg_len2.sqrt()
            && px >= x1.min(x2) - 1e-3 && px <= x1.max(x2) + 1e-3
            && py >= y1.min(y2) - 1e-3 && py <= y1.max(y2) + 1e-3 {
            return true;
        }
        if (y1 > py) != (y2 > py) {
            let xint = x1 + (py - y1) * (x2 - x1) / (y2 - y1);
            if px < xint { inside = !inside; }
        }
    }
    inside
}

/// Slab-entry сегмента в AABB (зеркало W2-B064 `seg_aabb_entry`):
/// `(t, axis)` ближайшей входной грани, t∈[0,1] (0 = старт внутри).
pub fn seg_aabb_entry_axis(from: Vec3, to: Vec3, mins: Vec3, maxs: Vec3) -> Option<(f32, usize)> {
    let mut tmin = 0.0f32;
    let mut tmax = 1.0f32;
    let mut axis = 0usize;
    for i in 0..3 {
        let d = to[i] - from[i];
        if d == 0.0 {
            if from[i] < mins[i] || from[i] > maxs[i] { return None; }
        } else {
            let inv = 1.0 / d;
            let mut t0 = (mins[i] - from[i]) * inv;
            let mut t1 = (maxs[i] - from[i]) * inv;
            if t0 > t1 { std::mem::swap(&mut t0, &mut t1); }
            if t0 > tmin { tmin = t0; axis = i; }
            if t1 < tmax { tmax = t1; }
            if tmin > tmax { return None; }
        }
    }
    Some((tmin, axis))
}

impl BspWorldHulls {
    /// Из загруженного `BrushModel` (W2-B054 public API): hulls[0]/[1]
    /// clipnodes (hull0 — Mod_MakeHull0), firstclipnode =
    /// `submodels[0].headnode[k]` (НЕ `hulls[k].firstclipnode` —
    /// B054 tail-loop переписывает его последним сабмоделем),
    /// lastclipnode = len−1 (B054 fill_hull считает до замены).
    pub fn from_brush_model(model: &w2_b054::BrushModel) -> Self {
        let planes: Vec<w2_b074::HullPlane> = model
            .planes
            .iter()
            .map(|p| w2_b074::HullPlane { normal: p.normal, dist: p.dist, typ: p.typ })
            .collect();
        let mk = |k: usize, clip_mins: Vec3, clip_maxs: Vec3| {
            let clipnodes: Vec<w2_b074::HullClipNode> = model.hulls[k]
                .clipnodes
                .iter()
                .map(|c| w2_b074::HullClipNode { planenum: c.planenum, children: c.children })
                .collect();
            let last = clipnodes.len() as i32 - 1;
            let first = model.submodels.first().map(|s| s.headnode[k]).unwrap_or(0);
            w2_b074::BspHullData { planes: planes.clone(), clipnodes, firstclipnode: first, lastclipnode: last, clip_mins, clip_maxs }
        };
        let hull0 = mk(0, [0.0; 3], [0.0; 3]);
        let hull1 = mk(1, [-16.0, -16.0, -36.0], [16.0, 16.0, 36.0]);
        let texinfo_names: Vec<String> = model
            .texinfo
            .iter()
            .map(|t| model.textures.get(t.texture).map(|x| x.name.clone()).unwrap_or_default())
            .collect();
        // Грани world-модели: faces[firstface..firstface+numfaces]
        // сабмодели 0 (W2-B054 MSurface {plane, texinfo, flags}).
        let tex_surfaces: Vec<BspTexSurface> = {
            let (first, num) = model
                .submodels
                .first()
                .map(|s| (s.firstface.max(0) as usize, s.numfaces.max(0) as usize))
                .unwrap_or((0, 0));
            let mut out = Vec::with_capacity(num.min(model.surfaces.len()));
            for surf in model.surfaces.iter().skip(first).take(num) {
                let Some(pl) = model.planes.get(surf.plane) else { continue };
                let name = texinfo_names.get(surf.texinfo).cloned().unwrap_or_default();
                if name.is_empty() { continue; }
                let back = surf.flags & w2_b054::SURF_PLANEBACK != 0;
                let (nrm, dst) = if back {
                    ([-pl.normal[0], -pl.normal[1], -pl.normal[2]], -pl.dist)
                } else {
                    (pl.normal, pl.dist)
                };
                let mut verts = Vec::new();
                for k in 0..surf.numedges.max(0) as usize {
                    let Some(&se) = model.surfedges.get(surf.firstedge as usize + k) else { break };
                    let vidx = if se >= 0 {
                        model.edges.get(se as usize).map(|e| e.v[0] as usize)
                    } else {
                        model.edges.get((-se) as usize).map(|e| e.v[1] as usize)
                    };
                    if let Some(p) = vidx.and_then(|i| model.vertexes.get(i)) {
                        verts.push(p.position);
                    }
                }
                out.push(BspTexSurface { plane_normal: nrm, plane_dist: dst, texture_name: name, verts });
            }
            out
        };
        Self { hull0, hull1, texinfo_names, tex_surfaces }
    }
    fn world_for(&self, hull_number: c_int) -> w2_b074::BspHullWorld {
        // C pfnTraceHull: hullNumber вне 0..=3 -> 0. Здесь: 1 -> hull1,
        // всё остальное (0/2/3/мусор) -> hull0 (точка); hull2=пустой
        // бокс в C, hull3=duck — отдельного трейса для них нет.
        if hull_number == 1 {
            w2_b074::BspHullWorld::new(self.hull1.clone(), [-16.0, -16.0, -36.0], [16.0, 16.0, 36.0], [0.0; 3])
        } else {
            w2_b074::BspHullWorld::new(self.hull0.clone(), [0.0; 3], [0.0; 3], [0.0; 3])
        }
    }
    /// Точка по hull0: `SV_PointContents` (листовой contents).
    pub fn point_contents(&self, pos: Vec3) -> c_int {
        use w2_b074::PlayerHullWorld;
        let w = self.world_for(0);
        w.player_hull_contents(pos)
    }
    /// fInWater по точке конца: contents hull0 в WATER/SLIME/LAVA.
    fn enrich_inwater(&self, mut out: BspTraceOut) -> BspTraceOut {
        out.inwater = is_water_contents(self.point_contents(out.endpos));
        out
    }
    /// Трейс линии по hull0 (нулевой бокс): fraction/endpos/plane/…
    pub fn trace_line(&self, v1: Vec3, v2: Vec3) -> BspTraceOut {
        use w2_b074::PlayerHullWorld;
        let w = self.world_for(0);
        let tr = w.player_hull_trace(v1, v2);
        self.enrich_inwater(BspTraceOut::from_world_trace(&tr))
    }
    /// Трейс боксом по hull k (`SV_Move` с mins/maxs халла).
    pub fn trace_hull(&self, v1: Vec3, v2: Vec3, hull_number: c_int) -> BspTraceOut {
        use w2_b074::PlayerHullWorld;
        let w = self.world_for(hull_number);
        let tr = w.player_hull_trace(v1, v2);
        self.enrich_inwater(BspTraceOut::from_world_trace(&tr))
    }
    /// Трейс боксом mins/maxs (TraceMonsterHull / TraceToss-шаги).
    pub fn trace_box(&self, v1: Vec3, v2: Vec3, mins: Vec3, maxs: Vec3) -> BspTraceOut {
        use w2_b074::PlayerHullWorld;
        let (hull, player_mins, player_maxs, origin) = if mins == [0.0; 3] && maxs == [0.0; 3] {
            (self.hull0.clone(), [0.0; 3], [0.0; 3], [0.0; 3])
        } else {
            // Трассируемый бокс = халл: offset = clip_mins(0) − box_mins.
            let off = [-mins[0], -mins[1], -mins[2]];
            let _ = off;
            (self.hull1.clone(), mins, maxs, [0.0; 3])
        };
        let w = w2_b074::BspHullWorld::new(hull, player_mins, player_maxs, origin);
        let tr = w.player_hull_trace(v1, v2);
        self.enrich_inwater(BspTraceOut::from_world_trace(&tr))
    }
    /// Имя текстуры по точке попадания (`SV_TraceTexture` минимум):
    /// ближайшая грань world-модели по расстоянию до её плоскости
    /// (`|dot(n,endpos)-dist| <= TEX_PLANE_EPS`). Грант, чей полигон
    /// реально содержит точку (проекция на плоскость, ray-cast),
    /// выигрывает у плоскостного фолбэка; равенство — первая грань.
    /// Данных нет (нет граней / все безымянны) или точка дальше эпсилона
    /// от всех плоскостей → `""` честно.
    pub fn trace_texture_name(&self, endpos: Vec3) -> String {
        let mut contained: Option<(f32, &str)> = None;
        let mut plane_only: Option<(f32, &str)> = None;
        for s in &self.tex_surfaces {
            if s.texture_name.is_empty() { continue; }
            let d = (dot(&s.plane_normal, &endpos) - s.plane_dist).abs();
            if d > TEX_PLANE_EPS { continue; }
            let hit_poly = s.verts.len() >= 3 && point_in_face_poly(&s.verts, &s.plane_normal, endpos);
            let slot = if hit_poly { &mut contained } else { &mut plane_only };
            if slot.map_or(true, |(best, _)| d < best) {
                *slot = Some((d, s.texture_name.as_str()));
            }
        }
        match contained.or(plane_only) {
            Some((_, name)) => name.to_string(),
            None => String::new(),
        }
    }
}

/// Результат BSP-трейса в терминах `TraceResult`/globals (C `trace_t`
/// → `SV_ConvertTrace`): world-хит несёт `ent_index=0` (worldspawn).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BspTraceOut {
    pub allsolid: bool,
    pub startsolid: bool,
    /// Точка конца в воде: hull0-contents(endpos) ∈ {WATER, SLIME, LAVA}
    /// (ставит `BspWorldHulls` после трейса; `false` без BSP).
    pub inwater: bool,
    pub fraction: f32,
    pub endpos: Vec3,
    pub plane_normal: Vec3,
    pub plane_dist: f32,
    pub ent_index: c_int,
}
impl BspTraceOut {
    pub fn from_world_trace(tr: &w2_b074::Trace) -> Self {
        let hit_world = tr.fraction < 1.0 || tr.startsolid;
        Self {
            allsolid: tr.allsolid,
            startsolid: tr.startsolid,
            inwater: false, // обогащает вызывающий hull (нужен hull0)
            fraction: tr.fraction,
            endpos: tr.endpos,
            plane_normal: tr.plane_normal,
            plane_dist: dot(&tr.plane_normal, &tr.endpos),
            ent_index: if hit_world { 0 } else { 0 },
        }
    }
    /// Плоская нейтраль пустого мира (прежняя спека write_flat_trace).
    pub fn flat(end: Vec3) -> Self {
        Self {
            allsolid: false,
            startsolid: false,
            inwater: false,
            fraction: 1.0,
            endpos: end,
            plane_normal: [0.0, 0.0, 1.0],
            plane_dist: end[2],
            ent_index: 0,
        }
    }
    fn to_rec(&self) -> TraceRec {
        TraceRec {
            allsolid: self.allsolid,
            startsolid: self.startsolid,
            inwater: self.inwater,
            fraction: self.fraction,
            endpos: self.endpos,
            plane: Plane { normal: self.plane_normal, dist: self.plane_dist },
            ent_index: self.ent_index,
            ..Default::default()
        }
    }
}

/// Итог одного [`GameFrame`]-шага (`game_frame_step`).
/// `think_calls` — сколько `pfnThink` ушло в DLL в этом шаге (не-игрок и
/// игрок, если его `nextthink` due); `player_pre/post_think_called` —
/// были ли вызовы Pre/PostThink (игрок index 1 подключён и жив).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameStepReport {
    pub start_frame_called: bool,
    pub think_calls: u32,
    pub player_pre_think_called: bool,
    pub player_post_think_called: bool,
    /// Размер `num_entities` после шага (хвост free ужат как в C
    /// `SV_Physics` — но здесь только чтение: shrink пишет вызывающий).
    pub num_entities_after: usize,
}

/// `cvar_t` не объявлен в eiface.h (SDK: convar_t в typdefs.h). Минимум
/// для тела DLL: layout совпадает с SDK-`cvar_t` (name, string, flags,
/// value, next) — поля, которые pfnCVarRegister/pfnCVarGetPointer/
/// pfnCVar_DirectSet реально трогают на spawn.
#[repr(C)]
pub struct DllCvarT {
    pub name: *const u8,
    pub string_: *mut u8,
    pub flags: c_int,
    pub value: f32,
    pub next: *mut DllCvarT,
}

thread_local! {
    static SPAWN_STATE_RAW: std::cell::Cell<*mut SpawnState> = const { std::cell::Cell::new(std::ptr::null_mut()) };
}

fn with_spawn_state<R>(f: impl FnOnce(&mut SpawnState) -> R) -> R {
    SPAWN_STATE_RAW.with(|cell| {
        let raw = cell.get();
        assert!(!raw.is_null(), "pfnSpawn-phase enginefunc used before install_spawn_enginefuncs");
        // SAFETY: caller holds `SpawnState` alive and borrowed for the
        // whole spawn (same contract as the edict pool; see module doc).
        unsafe { f(&mut *raw) }
    })
}

/// Печать `CString`-строки из сырых байт как Cow (None при NULL/не-UTF8).
fn fstr(ptr: *const u8) -> Option<String> {
    if ptr.is_null() { return None; }
    let bytes = unsafe { std::ffi::CStr::from_ptr(ptr as *const i8).to_bytes() };
    Some(String::from_utf8_lossy(bytes).into_owned())
}

impl SpawnState {
    pub fn new(max_entities: c_int, max_clients: c_int) -> Self {
        let max_entities = max_entities.max(1);
        let mut edicts = Vec::with_capacity(max_entities as usize);
        for _ in 0..max_entities { edicts.push(EdictFfi::default()); }
        let mut s = SpawnState {
            edicts: edicts.into_boxed_slice(),
            num_entities: 0,
            max_entities,
            max_clients: max_clients.clamp(1, 32),
            string_arena: vec![0u8; 128 * 1024].into_boxed_slice(),
            string_plast: 1,
            string_pool: std::collections::HashMap::new(),
            string_by_value: std::collections::HashMap::new(),
            info_string: String::new(),
            physics_info: std::collections::HashMap::new(),
            model_precache: Vec::new(),
            sound_precache: Vec::new(),
            generic_precache: Vec::new(),
            event_precache: Vec::new(),
            dll_cvars: std::collections::HashMap::new(),
            dll_cvar_ptrs: std::collections::HashMap::new(),
            dll_cvar_owners: std::collections::HashMap::new(),
            cvar_values: std::collections::HashMap::new(),
            game_dir: "cstrike".to_string(),
            time: 0.0,
            rng_state: 0x2545_F491_4F6C_DD1D,
            server_commands: Vec::new(),
            client_command_lines: Vec::new(),
            server_prints: Vec::new(),
            globals: std::ptr::null_mut(),
            frame_start_calls: 0,
            run_player_move_calls: 0,
            think_calls: 0,
            player_pre_think_calls: 0,
            player_post_think_calls: 0,
            client_connect_calls: 0,
            server_activate_calls: 0,
            alert_log: Vec::new(),
            server_command_count: 0,
            server_execute_calls: 0,
            server_executed_commands: Vec::new(),
            server_executed_count: 0,
            add_server_command_calls: 0,
            net_messages: Vec::new(),
            cur_net_msg: None,
            user_msgs: Vec::new(),
            trace_log: Vec::new(),
            player_user_ids: std::collections::HashMap::new(),
            client_info: std::collections::HashMap::new(),
            fake_client_seq: 0,
            sound_msg_pending: Vec::new(),
            vfs_files: std::collections::HashMap::new(),
            vfs_times: std::collections::HashMap::new(),
            spawncount: 0,
            change_level_last_spawncount: 0,
            change_level_next_time: 0.0,
            get_spawn_parms_calls: 0,
            save_spawn_parms_calls: 0,
            background: false,
            host_realtime: 0.0,
            move_to_origin_log: Vec::new(),
            end_section_log: Vec::new(),
            load_file_allocs: Vec::new(),
            bsp_hulls: None,
            trace_texture_names: Vec::new(),
        };
        let _ = &mut s;
        s
    }

    /// Установить BSP-источник трейсов (интегратор после загрузки карты).
    pub fn set_bsp_hulls(&mut self, hulls: BspWorldHulls) {
        self.bsp_hulls = Some(hulls);
    }

    /// Трейс линии (hull0, точка): при отсутствии BSP — плоская нейтраль.
    pub fn bsp_trace_line(&self, v1: Vec3, v2: Vec3) -> BspTraceOut {
        match &self.bsp_hulls {
            Some(h) => h.trace_line(v1, v2),
            None => BspTraceOut::flat(v2),
        }
    }

    /// Трейс боксом hull k: при отсутствии BSP — плоская нейтраль.
    pub fn bsp_trace_hull(&self, v1: Vec3, v2: Vec3, hull_number: c_int) -> BspTraceOut {
        match &self.bsp_hulls {
            Some(h) => h.trace_hull(v1, v2, hull_number),
            None => BspTraceOut::flat(v2),
        }
    }

    /// Трейс боксом mins/maxs: при отсутствии BSP — плоская нейтраль.
    pub fn bsp_trace_box(&self, v1: Vec3, v2: Vec3, mins: Vec3, maxs: Vec3) -> BspTraceOut {
        match &self.bsp_hulls {
            Some(h) => h.trace_box(v1, v2, mins, maxs),
            None => BspTraceOut::flat(v2),
        }
    }

    /// `SV_PointContents`: при отсутствии BSP — 0 (CONTENTS_NONE).
    pub fn bsp_point_contents(&self, pos: Vec3) -> c_int {
        match &self.bsp_hulls {
            Some(h) => h.point_contents(pos),
            None => 0,
        }
    }

    /// Имя текстуры в точке попадания: BSP-источник честно пуст, если
    /// texinfo-имён нет (см. BspWorldHulls::trace_texture_name).
    pub fn bsp_trace_texture_name(&self, endpos: Vec3) -> String {
        match &self.bsp_hulls {
            Some(h) => h.trace_texture_name(endpos),
            None => String::new(),
        }
    }

    /// Индекс edict в пуле по указателю (-1 = вне пула / NULL).
    fn pool_index_of(&self, ptr: *mut EdictFfi) -> c_int {
        if ptr.is_null() { return -1; }
        let base = self.edicts.as_ptr() as usize;
        let off = (ptr as usize).wrapping_sub(base);
        let size = std::mem::size_of::<EdictFfi>();
        if size == 0 || off % size != 0 { return -1; }
        let idx = off / size;
        if idx < self.edicts.len() { idx as c_int } else { -1 }
    }

    /// AABB сущности для entity-клипа: absmin/absmax, если заданы
    /// (absmax > absmin по любой оси — линковка DLL/SetSize их ставит
    /// не всегда), иначе origin+mins..origin+maxs.
    fn ent_aabb(&self, idx: usize) -> (Vec3, Vec3) {
        let v = &self.edicts[idx].v;
        if v.absmax[0] > v.absmin[0] || v.absmax[1] > v.absmin[1] || v.absmax[2] > v.absmin[2] {
            (v.absmin, v.absmax)
        } else {
            (
                [v.origin[0] + v.mins[0], v.origin[1] + v.mins[1], v.origin[2] + v.mins[2]],
                [v.origin[0] + v.maxs[0], v.origin[1] + v.maxs[1], v.origin[2] + v.maxs[2]],
            )
        }
    }

    /// Entity-clip по AABB (зеркало W2-B064 `Server::trace_move_local` —
    /// `SV_ClipToLinks`): slab-entry сегмента `v1→v2` в бокс сущности,
    /// расширенный на свип-бокс трейса (Минковский: центр пути в
    /// `[aabb_min-sweep_maxs, aabb_max-sweep_mins]`). Скипы как в B064/C:
    /// world(0), free, SOLID_NOT/TRIGGER, ignore/skip, owner-пары,
    /// zero-size touch против sized свипа; `t==0` (старт внутри) и
    /// `t>=1` — не хит. `only=Some(i)` — клип только этой сущности
    /// (`SV_ClipMoveToEntity` для TraceModel). Возврат: (idx, t, normal).
    fn clip_entities(&self, v1: Vec3, v2: Vec3, sweep_mins: Vec3, sweep_maxs: Vec3,
                     only: Option<usize>, ignore: c_int, skip: c_int) -> Option<(c_int, f32, Vec3)> {
        let sweep_sized = sweep_mins != sweep_maxs;
        let ignore_owner = if ignore >= 0 && (ignore as usize) < self.edicts.len() {
            self.pool_index_of(self.edicts[ignore as usize].v.owner)
        } else { -1 };
        let mut best: Option<(c_int, f32, Vec3)> = None;
        let consider = |idx: usize, best: &mut Option<(c_int, f32, Vec3)>| {
            if idx == 0 || idx >= self.edicts.len() { return; }
            let e = &self.edicts[idx];
            if e.free != 0 { return; }
            if e.v.solid == SOLID_NOT || e.v.solid == SOLID_TRIGGER { return; }
            if ignore >= 0 && idx as c_int == ignore { return; }
            if skip >= 0 && idx as c_int == skip { return; }
            if ignore_owner >= 0 && idx as c_int == ignore_owner { return; }
            let owner_idx = self.pool_index_of(e.v.owner);
            if owner_idx >= 0 && owner_idx == ignore { return; }
            let (amin, amax) = self.ent_aabb(idx);
            let touch: Vec3 = [amax[0] - amin[0], amax[1] - amin[1], amax[2] - amin[2]];
            if sweep_sized && vec_len(&touch) == 0.0 { return; }
            let lo = [amin[0] - sweep_maxs[0], amin[1] - sweep_maxs[1], amin[2] - sweep_maxs[2]];
            let hi = [amax[0] - sweep_mins[0], amax[1] - sweep_mins[1], amax[2] - sweep_mins[2]];
            let Some((t, axis)) = seg_aabb_entry_axis(v1, v2, lo, hi) else { return };
            if t <= 0.0 || t >= 1.0 { return; }
            let better = match &*best { None => true, Some((_, bt, _)) => t < *bt };
            if better {
                let mut n = [0.0f32; 3];
                n[axis] = if v2[axis] - v1[axis] > 0.0 { -1.0 } else { 1.0 };
                *best = Some((idx as c_int, t, n));
            }
        };
        match only {
            Some(i) => consider(i, &mut best),
            None => for i in 0..self.edicts.len() { consider(i, &mut best); },
        }
        best
    }

    /// Ближайший хит world vs entity; tie → world (как B064
    /// `combine_trace`: сущности в C лишь укорачивают трейс).
    fn combine_world_entity(&self, world: BspTraceOut, v1: Vec3, v2: Vec3,
                            hit: Option<(c_int, f32, Vec3)>) -> BspTraceOut {
        let Some((idx, t, nrm)) = hit else { return world };
        if t >= world.fraction { return world; }
        let endpos = [
            v1[0] + (v2[0] - v1[0]) * t,
            v1[1] + (v2[1] - v1[1]) * t,
            v1[2] + (v2[2] - v1[2]) * t,
        ];
        let inwater = match &self.bsp_hulls {
            Some(h) => is_water_contents(h.point_contents(endpos)),
            None => false,
        };
        BspTraceOut {
            allsolid: false,
            startsolid: false,
            inwater,
            fraction: t,
            endpos,
            plane_normal: nrm,
            plane_dist: dot(&nrm, &endpos),
            ent_index: idx,
        }
    }

    /// Свип-бокс hull k для entity-расширения (зеркало `world_for`):
    /// hull1 — бокс игрока, остальное — точка.
    fn hull_sweep_box(hull_number: c_int) -> (Vec3, Vec3) {
        if hull_number == 1 {
            ([-16.0, -16.0, -36.0], [16.0, 16.0, 36.0])
        } else {
            ([0.0; 3], [0.0; 3])
        }
    }

    /// `pfnTraceModel` (eiface.h:135): world-трейс hull k + entity-clip
    /// по AABB одной сущности `ent_index` (`SV_ClipMoveToEntity`-минимум:
    /// brush-сабмодели/студии честно аппроксимируются своим AABB —
    /// точного hull-клипа по сабмодели здесь нет). Ближайший хит
    /// выигрывает, tie → world. `ent_index<=0` — только world.
    pub fn bsp_trace_model(&self, v1: Vec3, v2: Vec3, hull_number: c_int, ent_index: c_int) -> BspTraceOut {
        let world = self.bsp_trace_hull(v1, v2, hull_number);
        if ent_index <= 0 || (ent_index as usize) >= self.edicts.len() { return world; }
        let (smins, smaxs) = Self::hull_sweep_box(hull_number);
        let hit = self.clip_entities(v1, v2, smins, smaxs, Some(ent_index as usize), -1, -1);
        self.combine_world_entity(world, v1, v2, hit)
    }

    /// `pfnTraceMonsterHull` (eiface.h:135): world-трейс свип-боксом
    /// сущности `ent_index` (её mins/maxs) + entity-clip по AABB всех
    /// solid-сущностей пула кроме ignore=`ent_index`/skip (зеркало
    /// `SV_Move`MOVE_NORMAL в C). Ближайший хит выигрывает, tie → world.
    pub fn bsp_trace_monster_hull(&self, v1: Vec3, v2: Vec3, ent_index: c_int, skip_index: c_int) -> BspTraceOut {
        let (mins, maxs) = if ent_index >= 0 && (ent_index as usize) < self.edicts.len() {
            (self.edicts[ent_index as usize].v.mins, self.edicts[ent_index as usize].v.maxs)
        } else {
            ([0.0; 3], [0.0; 3])
        };
        let world = self.bsp_trace_box(v1, v2, mins, maxs);
        let hit = self.clip_entities(v1, v2, mins, maxs, None, ent_index, skip_index);
        self.combine_world_entity(world, v1, v2, hit)
    }

    /// База пула для `globals.pStringBase` (C `SV_AllocStringPool`:3149).
    pub fn string_base(&self) -> *const u8 {
        self.string_arena.as_ptr()
    }

    /// VARIADIC+EXECUTE: `sv.spawncount += 1` на каждый спавн (ставит
    /// W2-B070 в начале `spawn_live_entities`; интегратор может дёргать
    /// сам при спавне без B070).
    pub fn bump_spawncount(&mut self) {
        self.spawncount = self.spawncount.saturating_add(1);
    }

    /// VARIADIC+EXECUTE: забрать очередь `server_commands` целиком
    /// (очередь пуста после вызова; executed-счётчики не трогаются —
    /// это чистый доступ для интегратора, в отличие от
    /// [`SpawnState::execute_server_commands`]).
    pub fn drain_server_commands(&mut self) -> Vec<String> {
        std::mem::take(&mut self.server_commands)
    }

    /// VARIADIC+EXECUTE: семантика тела `pfnServerExecute` — дренировать
    /// очередь в pending-список `server_executed_commands` (исполняет
    /// консоль интегратора: W2-B070 `RealSvInitHost::execute_server_commands`
    /// через CmdSystem) + счётчик `server_executed_count`. Возврат —
    /// сколько команд дренировано этим вызовом.
    pub fn execute_server_commands(&mut self) -> usize {
        let drained = self.drain_server_commands();
        let n = drained.len();
        self.server_executed_count = self.server_executed_count.saturating_add(n as u32);
        self.server_executed_commands.extend(drained);
        n
    }

    /// VARIADIC+EXECUTE: забрать pending-список `pfnServerExecute`
    /// (команды, ждущие исполнения консолью интегратора).
    pub fn take_server_executed_commands(&mut self) -> Vec<String> {
        std::mem::take(&mut self.server_executed_commands)
    }

    fn alloc_string_bytes(&mut self, value: &str) -> c_int {
        if value.is_empty() { return 0; }
        if let Some(&idx) = self.string_by_value.get(value) {
            return idx;
        }
        let need = value.len() + 1;
        if self.string_plast + need > self.string_arena.len() {
            // C overflow: plast сбрасывается к началу арены (sv_game.c:3198).
            self.string_plast = 1;
            self.string_pool.clear();
            self.string_by_value.clear();
            if need > self.string_arena.len() - 1 { return 0; }
        }
        let off = self.string_plast;
        self.string_arena[off..off + value.len()].copy_from_slice(value.as_bytes());
        self.string_arena[off + value.len()] = 0;
        self.string_plast = off + need;
        let idx = off as c_int;
        self.string_pool.insert(idx, value.to_string());
        self.string_by_value.insert(value.to_string(), idx);
        idx
    }

    /// `MAKE_STRING`/`pfnAllocString` (SV_AllocString): пустая строка -> 0.
    pub fn alloc_string(&mut self, value: &str) -> c_int {
        self.alloc_string_bytes(value)
    }

    /// `STRING(index)` = `pStringBase + index` (C `SV_GetString`:3275):
    /// офсфет 0 — указатель на пустую строку арены, НЕ null.
    pub fn string_at(&self, index: c_int) -> *const u8 {
        if index < 0 || (index as usize) >= self.string_arena.len() {
            return std::ptr::null();
        }
        unsafe { self.string_arena.as_ptr().add(index as usize) }
    }

    pub fn cstr_of(&self, index: c_int) -> String {
        if index == 0 { return String::new(); }
        if index > 0 && (index as usize) < self.string_arena.len() {
            let start = index as usize;
            let mut end = start;
            while end < self.string_arena.len() && self.string_arena[end] != 0 { end += 1; }
            return String::from_utf8_lossy(&self.string_arena[start..end]).into_owned();
        }
        self.string_pool.get(&index).cloned().unwrap_or_default()
    }

    fn precache_into(registry: &mut Vec<String>, name: &str) -> c_int {
        if name.is_empty() { return (registry.len() + 1) as c_int; }
        if let Some(pos) = registry.iter().position(|n| n.eq_ignore_ascii_case(name)) {
            return (pos + 1) as c_int;
        }
        registry.push(name.to_string());
        registry.len() as c_int
    }

    pub fn precache_model(&mut self, name: &str) -> c_int { Self::precache_into(&mut self.model_precache, name) }
    pub fn precache_sound(&mut self, name: &str) -> c_int { Self::precache_into(&mut self.sound_precache, name) }
    pub fn precache_generic(&mut self, name: &str) -> c_int { Self::precache_into(&mut self.generic_precache, name) }
    pub fn precache_event(&mut self, name: &str) -> c_int { Self::precache_into(&mut self.event_precache, name) }

    pub fn model_index(&self, name: &str) -> c_int {
        self.model_precache.iter().position(|n| n.eq_ignore_ascii_case(name)).map(|i| (i + 1) as c_int).unwrap_or(0)
    }
    pub fn sound_index(&self, name: &str) -> c_int {
        self.sound_precache.iter().position(|n| n.eq_ignore_ascii_case(name)).map(|i| (i + 1) as c_int).unwrap_or(0)
    }
    pub fn generic_index(&self, name: &str) -> c_int {
        self.generic_precache.iter().position(|n| n.eq_ignore_ascii_case(name)).map(|i| (i + 1) as c_int).unwrap_or(0)
    }
    pub fn event_index(&self, name: &str) -> c_int {
        self.event_precache.iter().position(|n| n.eq_ignore_ascii_case(name)).map(|i| (i + 1) as c_int).unwrap_or(0)
    }

    pub fn cvar_string_of(&self, name: &str) -> String {
        let key = name.to_ascii_lowercase();
        if let Some((s, _)) = self.dll_cvars.get(&key) { return s.clone(); }
        self.cvar_values.get(&key).cloned().unwrap_or_default()
    }
    pub fn cvar_float_of(&self, name: &str) -> f32 {
        self.cvar_string_of(name).trim().parse::<f32>().unwrap_or(0.0)
    }

    fn rng_next(&mut self) -> u64 {
        let mut x = self.rng_state;
        x ^= x << 13; x ^= x >> 7; x ^= x << 17;
        self.rng_state = x;
        x
    }

    /// `SV_InitEdict` (sv_game.c:857): memset v, controller[4]=0x7F, free=false.
    pub fn init_edict_in_pool(&mut self, index: usize) {
        let ent_ptr = edict_ptr_in(self, index);
        unsafe {
            std::ptr::write_bytes(&mut (*ent_ptr).v as *mut EntVarsFfi, 0u8, 1);
            (*ent_ptr).v.controller = [0x7F, 0x7F, 0x7F, 0x7F];
            (*ent_ptr).v.p_containing_entity = ent_ptr;
            (*ent_ptr).free = 0;
            (*ent_ptr).freetime = self.time;
        }
    }

    /// `SV_AllocEdict` (sv_game.c:919): reuse free slot past max_clients,
    /// else append; `num_entities` растёт только при append. None при полном пуле.
    pub fn alloc_edict(&mut self) -> Option<*mut EdictFfi> {
        for i in (self.max_clients as usize + 1)..self.edicts.len() {
            if self.edicts[i].free != 0 { self.init_edict_in_pool(i); return Some(edict_ptr_in(self, i)); }
        }
        if self.num_entities >= self.edicts.len() { return None; }
        let idx = self.num_entities;
        self.num_entities += 1;
        self.init_edict_in_pool(idx);
        Some(edict_ptr_in(self, idx))
    }

    /// `SV_FreeEdict`-минимум (sv_game.c:874): free=true, solid=NOT, flags=0,
    /// model=0, modelindex=0, nextthink=-1, origin/angles clear. Глобальные
    /// (globalname) сущности не убиваются (C: dotted — SOLID_NOT/EF_NODRAW).
    pub fn free_edict(&mut self, index: usize) {
        let Some(ent) = self.edicts.get_mut(index) else { return };
        if ent.v.globalname != 0 && self.time > 0.0 {
            ent.v.solid = 0; ent.v.flags &= !FL_KILLME; ent.v.effects |= EF_NODRAW;
            ent.v.movetype = 0; ent.v.modelindex = 0; ent.v.nextthink = -1.0;
            return;
        }
        ent.free = 1;
        ent.freetime = self.time;
        ent.serialnumber = ent.serialnumber.wrapping_add(1);
        ent.v.classname = 0;
        ent.v.solid = 0; ent.v.flags = 0; ent.v.model = 0; ent.v.takedamage = 0.0;
        ent.v.modelindex = 0; ent.v.nextthink = -1.0;
        ent.v.colormap = 0; ent.v.frame = 0.0; ent.v.scale = 0.0; ent.v.gravity = 0.0;
        ent.v.angles = [0.0, 0.0, 0.0]; ent.v.origin = [0.0, 0.0, 0.0];
    }
}

fn edict_ptr_in(state: &SpawnState, index: usize) -> *mut EdictFfi {
    // EdictFfi — #[repr(C)] массив в Box; адрес элемента стабилен.
    let base = state.edicts.as_ptr() as *mut EdictFfi;
    unsafe { base.add(index) }
}

/// Вызвать `pfnSpawn(ent)` из сырого адреса (C `SV_LoadFromFile`:5076):
/// возврат int значим (-1 = игра отклонила спавн), поэтому трансмьютим в
/// `SpawnFn`, а не в void `LinkEntityFn`.
pub unsafe fn call_spawn_entry(addr: usize, ent: *mut c_void) -> c_int {
    if addr == 0 { return -1; }
    let f: SpawnFn = std::mem::transmute(addr);
    f(ent)
}

// ============================== GAME FRAME step (DLL_FUNCTIONS dispatch) ==============================
//
// C-эквивалент — связка `SV_Physics` (sv_phys.c:1742) + `SV_RunThink`
// (sv_phys.c:189) + кусок `SV_PlayerMove` (sv_pmove.c:1199-1244):
// `SV_Physics` ставит `globals->time = sv.time`, зовёт `pfnStartFrame()`,
// затем per-edict `SV_Physics_Entity -> SV_RunThink` (для MOVETYPE_NONE
// это всё, для остальных RunThink — первая строка перед движением).
// Игроки (1..=maxClients) в `SV_Physics` ПРОПУСКАЮТСЯ; их think/pre/post
// идут в `SV_PlayerMove` вокруг PM_Move: PreThink -> PlayerRunThink ->
// PM_Move -> PostThink + CmdEnd.
//
// Здесь — только dllapi-вызовы (без физики/PM/link): `game_frame_step`.
// Порядок внутри одного шага (св. с задачей и C):
//   1. `globals.time = time; globals.frametime = frametime` (если globals
//      задан в SpawnState) — C: `svgame.globals->time = sv.time`;
//   2. `pfnStartFrame()` (NULL-адрес = пропуск, счётчик не растёт);
//   3. per-edict `pfnThink` для живых не-игроков с due-nextthink
//      (`SV_RunThink`: thinktime в (0, time+frametime], кламп в `time`
//      снизу у не-игроков, `nextthink=0`, `globals.time=thinktime`);
//   4. игрок (index 1, если жив): `pfnPlayerPreThink`, `pkPlayerRunThink`
//      (кламп thinktime СВЕРХУ в `time`), `pfnPlayerPostThink`.
//      PM_Move/link/net здесь нет — это периметр интегратора (B070/B046).

/// Один игровой кадр поверх [`GameDllHandshake`]/[`SpawnState`]:
/// состояние живого сервера (пул edict'ов + счётчики frame-вызовов).
/// Сгруппировано, чтобы `game_frame_step(state/host*, time)` не тащил
/// отдельные указатели; `globals` берётся из `SpawnState.globals`
/// (тот же `Box<CGlobalVars>`, что отдан DLL в GiveFnptrs).
pub struct GameFrame<'a> {
    /// Таблица dllapi хендшейка (адреса `pfnThink`/`pfnStartFrame`/…).
    pub dllapi: &'a DllFunctionsRaw,
    /// Пул edict'ов + счётчики (живёт у вызывающего, BorrowMut на шаге).
    pub state: &'a mut SpawnState,
}

impl GameFrame<'_> {
    /// due по `SV_RunThink`/`SV_PlayerRunThink`: `0 < nextthink <= time+frametime`
    /// (в C `thinktime <= 0` или будущий think возвращает true без вызова).
    fn think_due(nextthink: f32, time: f32, frametime: f32) -> bool {
        nextthink > 0.0 && nextthink <= time + frametime
    }

    /// C `SV_RunThink(ent)` порционно (sv_phys.c:189): думает только живую
    /// не-KILLME сущность; thinktime клампится снизу в `time`, пишется
    /// `globals.time = thinktime`, `nextthink = 0` ДО вызова. После вызова
    /// killme/free-сущность фрится через `SpawnState::free_edict`.
    /// Возвращает true, если `pfnThink` реально ушёл в DLL.
    pub unsafe fn run_think(&mut self, index: usize, time: f32, frametime: f32) -> bool {
        if index >= self.state.edicts.len() { return false; }
        let ent_ptr = edict_ptr_in(self.state, index);
        let (free, flags, nextthink) = {
            let e = &self.state.edicts[index];
            (e.free != 0, e.v.flags, e.v.nextthink)
        };
        if free { return false; }
        if flags & FL_KILLME != 0 {
            self.state.free_edict(index);
            return false;
        }
        if !Self::think_due(nextthink, time, frametime) { return true; }
        // не due — вызовов нет, но сущность жива (C возвращает true)
        let thinktime = if nextthink < time { time } else { nextthink };
        self.state.edicts[index].v.nextthink = 0.0;
        if !self.state.globals.is_null() {
            (*self.state.globals).time = thinktime;
        }
        self.state.time = thinktime;
        let raw = self.dllapi.pfn_think();
        if raw == 0 { return false; }
        self.state.think_calls = self.state.think_calls.saturating_add(1);
        let f: ThinkFn = std::mem::transmute(raw);
        f(ent_ptr as *mut c_void);
        let e = &self.state.edicts[index];
        if e.v.flags & FL_KILLME != 0 || e.free != 0 {
            self.state.free_edict(index);
        }
        true
    }

    /// C `SV_PlayerRunThink(ent, frametime, time)` (sv_phys.c:227): как
    /// `run_think`, но dormant пропускается и thinktime клампится СВЕРХУ
    /// в `time` (`if (thinktime > time) thinktime = time`), KILLME —
    /// free. Возвращает true, если `pfnThink` ушёл в DLL.
    pub unsafe fn run_player_think(&mut self, index: usize, time: f32, frametime: f32) -> bool {
        if index >= self.state.edicts.len() { return false; }
        let ent_ptr = edict_ptr_in(self.state, index);
        let (free, flags, nextthink) = {
            let e = &self.state.edicts[index];
            (e.free != 0, e.v.flags, e.v.nextthink)
        };
        if free { return false; }
        if flags & (FL_KILLME | FL_DORMANT) != 0 {
            if flags & FL_KILLME != 0 { self.state.free_edict(index); }
            return false;
        }
        if !Self::think_due(nextthink, time, frametime) { return true; }
        let thinktime = if nextthink > time { time } else { nextthink };
        self.state.edicts[index].v.nextthink = 0.0;
        if !self.state.globals.is_null() {
            (*self.state.globals).time = thinktime;
        }
        self.state.time = thinktime;
        let raw = self.dllapi.pfn_think();
        if raw == 0 { return false; }
        self.state.think_calls = self.state.think_calls.saturating_add(1);
        let f: ThinkFn = std::mem::transmute(raw);
        f(ent_ptr as *mut c_void);
        let e = &self.state.edicts[index];
        if e.v.flags & FL_KILLME != 0 || e.free != 0 {
            self.state.free_edict(index);
        }
        true
    }

    /// Игрок «подключён»: слот 1 жив, `FL_CLIENT` выставлен DLL спавном
    /// клиента либо тест/интегратор — `pfnClientConnect` сам флаги не
    /// ставит (C ставит клиентский слот движка до вызова; здесь гейт —
    /// просто «слот занят живой сущностью»).
    pub fn player_connected(&self) -> bool {
        self.state.edicts.get(1).map(|e| e.free == 0).unwrap_or(false)
    }
}

/// Один игровой кадр: `pfnStartFrame` -> per-edict `pfnThink` (due) ->
/// игрок PreThink/RunThink/PostThink. Сигнатура ближайшая к существующим
/// типам батча: `GameFrame{dllapi, state}` + явные `time`/`frametime`
/// (C: `sv.time` + `host.frametime`). [`FrameStepReport`] — счётчики
/// шага (аддитивно к кумулятивным в `SpawnState`).
///
/// Порядок и гейты — verbatim C:
/// - `globals.time = time` перед `pfnStartFrame` (sv_phys.c:1749);
/// - `SV_Physics` пропускает `1..=maxClients` (игроки — отдельный путь);
/// - `SV_FreeEdict` для killme после think (внутри run_think);
/// - хвост free-edict'ов только СЧИТАЕТСЯ (`num_entities_after`), не
///   ужимается (C:1782 пишет `svgames.numEntities` — пишет интегратор).
/// `pfnPM_Move`/`pfnCmdEnd`/`SV_LinkEdict`/физика движения — НЕ здесь.
pub unsafe fn game_frame_step(
    frame: &mut GameFrame<'_>,
    time: f32,
    frametime: f32,
) -> FrameStepReport {
    let mut report = FrameStepReport {
        start_frame_called: false,
        think_calls: 0,
        player_pre_think_called: false,
        player_post_think_called: false,
        num_entities_after: frame.state.num_entities,
    };

    // (1) globals->time = sv.time; globals->frametime = host.frametime
    if !frame.state.globals.is_null() {
        (*frame.state.globals).time = time;
        (*frame.state.globals).frametime = frametime;
    }
    frame.state.time = time;

    // (2) let the progs know that a new frame has started
    let raw_start = frame.dllapi.pfn_start_frame();
    if raw_start != 0 {
        frame.state.frame_start_calls = frame.state.frame_start_calls.saturating_add(1);
        let f: StartFrameFn = std::mem::transmute(raw_start);
        f();
        report.start_frame_called = true;
    }

    // (3) per-edict think: не-игроки (C пропускает 1..=maxClients)
    let max_clients = frame.state.max_clients.max(0) as usize;
    let n = frame.state.num_entities.min(frame.state.edicts.len());
    let mut i = 0usize;
    while i < n {
        if i > 0 && i <= max_clients {
            i += 1;
            continue;
        }
        let before = frame.state.think_calls;
        frame.run_think(i, time, frametime);
        if frame.state.think_calls > before {
            report.think_calls = report.think_calls.saturating_add(1);
        }
        i += 1;
    }

    // (4) игрок index 1: PreThink -> PlayerRunThink -> PostThink
    //     (без PM_Move — периметр интегратора; C: sv_pmove.c:1200/1201/1244)
    if frame.player_connected() {
        if !frame.state.globals.is_null() {
            (*frame.state.globals).time = time;
        }
        let raw_pre = frame.dllapi.pfn_player_pre_think();
        if raw_pre != 0 {
            frame.state.player_pre_think_calls =
                frame.state.player_pre_think_calls.saturating_add(1);
            let ent_ptr = edict_ptr_in(frame.state, 1);
            let f: PlayerPreThinkFn = std::mem::transmute(raw_pre);
            f(ent_ptr as *mut c_void);
            report.player_pre_think_called = true;
        }
        let before = frame.state.think_calls;
        frame.run_player_think(1, time, frametime);
        if frame.state.think_calls > before {
            report.think_calls = report.think_calls.saturating_add(1);
        }
        if !frame.state.globals.is_null() {
            (*frame.state.globals).time = time;
            (*frame.state.globals).frametime = frametime;
        }
        let raw_post = frame.dllapi.pfn_player_post_think();
        if raw_post != 0 {
            frame.state.player_post_think_calls =
                frame.state.player_post_think_calls.saturating_add(1);
            let ent_ptr = edict_ptr_in(frame.state, 1);
            let f: PlayerPostThinkFn = std::mem::transmute(raw_post);
            f(ent_ptr as *mut c_void);
            report.player_post_think_called = true;
        }
    }

    // C:1782 хвост free — здесь только отчёт (урже пишет интегратор)
    let mut nn = frame.state.num_entities.min(frame.state.edicts.len());
    while nn > 0 && frame.state.edicts[nn - 1].free != 0 {
        nn -= 1;
    }
    report.num_entities_after = nn;
    report
}

/// `pfnClientConnect(ent, name, address, reject[128])` -> разрешён ли
/// коннект (C `SV_ConnectClient`-путь): `qboolean` в FWGS = int.
/// NULL-адрес DLL-функции = правило «разрешить» не применяется — честный
/// `true` с reject="" (нет тела — нет отказа; интегратор при NULL обязан
/// решать сам, как в C NULL-check `if (dllFuncs.pfnClientConnect)`).
pub unsafe fn call_client_connect(
    dllapi: &DllFunctionsRaw,
    state: &mut SpawnState,
    ent: *mut c_void,
    name: &str,
    address: &str,
) -> (bool, String) {
    let raw = dllapi.pfn_client_connect();
    if raw == 0 { return (true, String::new()); }
    let mut reject = [0u8; 128];
    let mut name_b = name.as_bytes().to_vec(); name_b.push(0);
    let mut addr_b = address.as_bytes().to_vec(); addr_b.push(0);
    state.client_connect_calls = state.client_connect_calls.saturating_add(1);
    let f: ClientConnectFn = std::mem::transmute(raw);
    let ok = f(ent, name_b.as_ptr(), addr_b.as_ptr(), reject.as_mut_ptr()) != 0;
    let mut end = 0;
    while end < reject.len() && reject[end] != 0 { end += 1; }
    let reason = String::from_utf8_lossy(&reject[..end]).into_owned();
    (ok, reason)
}

/// `pfnServerActivate(edicts, edict_count, client_max)` (C: `SV_ActivateServer`):
/// зовётся один раз после загрузки карты/спавна всех сущностей, до кадров.
pub unsafe fn call_server_activate(
    dllapi: &DllFunctionsRaw,
    state: &mut SpawnState,
) {
    let raw = dllapi.pfn_server_activate();
    if raw == 0 { return; }
    state.server_activate_calls = state.server_activate_calls.saturating_add(1);
    let base = state.edicts.as_mut_ptr() as *mut c_void;
    let f: ServerActivateFn = std::mem::transmute(raw);
    f(base, state.num_entities as c_int, state.max_clients);
}

/// Тела spawn-фазы (typed; индекс слота ENGINEFUNCS_NAMES = счётчик STUB_HITS).
mod spawn_bodies {
    use super::*;
    use std::os::raw::c_int as Ci;

    extern "C" fn precache_model(s: *mut u8) -> Ci {
        hit(0);
        let name = fstr(s as *const u8).unwrap_or_default();
        with_spawn_state(|st| if name.is_empty() { 0 } else { st.precache_model(&name) })
    }
    extern "C" fn precache_sound(s: *mut u8) -> Ci {
        hit(1);
        let name = fstr(s as *const u8).unwrap_or_default();
        with_spawn_state(|st| if name.is_empty() { 0 } else { st.precache_sound(&name) })
    }
    extern "C" fn set_model(pent: *mut c_void, name: *mut u8) {
        hit(2);
        // C `SV_SetModel` (sv_game.c:134): modelindex = SV_ModelIndex(name)
        // (0 -> return), ent->v.model = MAKE_STRING(precached name),
        // modelindex = i. Bounds берём нулевые (минимум без BSP submodel-
        // таблиц); worldspawn (index 0) модель не трогаем (C:1164).
        if pent.is_null() { return; }
        let name = fstr(name as *const u8).unwrap_or_default();
        if name.is_empty() { return; }
        with_spawn_state(|st| {
            let idx = st.precache_model(&name);
            let ent = unsafe { &mut *(pent as *mut EdictFfi) };
            let self_idx = index_of_ptr(st, pent as *mut EdictFfi);
            if self_idx == 0 { return; }
            ent.v.modelindex = idx;
            ent.v.model = st.alloc_string(&name);
        });
    }
    extern "C" fn model_index(m: *const u8) -> Ci {
        hit(3);
        let name = fstr(m).unwrap_or_default();
        with_spawn_state(|st| if name.is_empty() { 0 } else { st.model_index(&name) })
    }
    extern "C" fn model_frames(_pent: *mut c_void) -> Ci { hit(4); 0 }
    extern "C" fn set_size(pent: *mut c_void, mins: *const f32, maxs: *const f32) {
        hit(5);
        if pent.is_null() || mins.is_null() || maxs.is_null() { return; }
        // SAFETY: DLL прошла валидные векторы (C SV_SetMinMaxSize); TOCTOU-
        // защита `if (mins > maxs) return` повторена телами C.
        unsafe {
            let ent = &mut *(pent as *mut EdictFfi);
            for i in 0..3 {
                let lo = *mins.add(i); let hi = *maxs.add(i);
                if lo > hi { return; }
                ent.v.mins[i] = lo; ent.v.maxs[i] = hi;
            }
            ent.v.size = [ent.v.maxs[0] - ent.v.mins[0], ent.v.maxs[1] - ent.v.mins[1], ent.v.maxs[2] - ent.v.mins[2]];
        }
    }
    extern "C" fn set_origin(pent: *mut c_void, org: *const f32) {
        hit(28);
        if pent.is_null() || org.is_null() { return; }
        unsafe {
            let ent = &mut *(pent as *mut EdictFfi);
            ent.v.origin = [*org, *org.add(1), *org.add(2)];
            ent.v.oldorigin = ent.v.origin;
        }
    }
    /// VARIADIC (stable Rust, x86_64 SysV): ручной walk по va_list.
    /// Каждая точка входа обязана первой инструкцией сохранить регистры
    /// в reg_save_area (rdi/rsi/rdx/rcx/r8/r9 + xmm0-7) и передать сюда
    /// указатель на неё + overflow-стек. Форматы: %d/%i/%u/%x/%f/%s/%c/%%,
    /// остальные — честно как есть (и без потребления аргумента).
    #[repr(C)]
    struct VaListShim {
        gp_offset: u32,
        fp_offset: u32,
        overflow_arg_area: *mut u8,
        reg_save_area: *mut u8,
    }
    unsafe fn va_arg_int(ap: *mut VaListShim) -> u64 {
        let ap = &mut *ap;
        if ap.gp_offset < 48 {
            let v = std::ptr::read_unaligned(ap.reg_save_area.add(ap.gp_offset as usize) as *const u64);
            ap.gp_offset += 8;
            v
        } else {
            let v = std::ptr::read_unaligned(ap.overflow_arg_area as *const u64);
            ap.overflow_arg_area = ap.overflow_arg_area.add(8);
            v
        }
    }
    unsafe fn va_arg_float(ap: *mut VaListShim) -> f64 {
        let ap = &mut *ap;
        if ap.fp_offset < 176 {
            let v = std::ptr::read_unaligned(ap.reg_save_area.add(ap.fp_offset as usize) as *const f64);
            ap.fp_offset += 16;
            v
        } else {
            let v = std::ptr::read_unaligned(ap.overflow_arg_area as *const f64);
            ap.overflow_arg_area = ap.overflow_arg_area.add(8);
            v
        }
    }
    unsafe fn vformat(fmt: &str, ap: &mut VaListShim) -> String {
        let mut out = String::with_capacity(fmt.len() + 32);
        let mut chars = fmt.chars().peekable();
        while let Some(c) = chars.next() {
            if c != '%' {
                out.push(c);
                continue;
            }
            match chars.peek().copied() {
                None => out.push('%'),
                Some('%') => {
                    chars.next();
                    out.push('%');
                }
                Some(_) => {
                    // Флаги/ширина/точность/длина (`%-08.3lld` и т.п.):
                    // в выводе игнорируются, но ОБЯЗАТЕЛЬНО пропускаются,
                    // иначе конверсия ниже съест не тот символ и все
                    // последующие аргументы разъедутся. `*` в ширине —
                    // int-аргумент (потребляем и выбрасываем).
                    loop {
                        match chars.peek().copied() {
                            Some('#' | '0' | '-' | ' ' | '+' | '\'') => {
                                chars.next();
                            }
                            Some('*') => {
                                chars.next();
                                let _ = va_arg_int(ap);
                            }
                            Some(d) if d.is_ascii_digit() => {
                                chars.next();
                            }
                            Some('.') => {
                                chars.next();
                                if chars.peek() == Some(&'*') {
                                    chars.next();
                                    let _ = va_arg_int(ap);
                                }
                                while matches!(chars.peek(), Some(d) if d.is_ascii_digit()) {
                                    chars.next();
                                }
                            }
                            Some('h' | 'l' | 'j' | 'z' | 't' | 'L') => {
                                chars.next();
                            }
                            _ => break,
                        }
                    }
                    match chars.next() {
                        None => out.push('%'),
                        Some('d') | Some('i') => {
                            let v = va_arg_int(ap) as u64 as i32;
                            out.push_str(&v.to_string())
                        }
                        Some('u') => {
                            let v = va_arg_int(ap) as u32;
                            out.push_str(&v.to_string())
                        }
                        Some('x') => {
                            let v = va_arg_int(ap) as u32;
                            out.push_str(&format!("{v:x}"))
                        }
                        Some('X') => {
                            let v = va_arg_int(ap) as u32;
                            out.push_str(&format!("{v:X}"))
                        }
                        Some('f') | Some('F') | Some('g') | Some('G') | Some('e') | Some('E') => {
                            let v = va_arg_float(ap);
                            out.push_str(&format!("{v}"))
                        }
                        Some('s') => {
                            let p = va_arg_int(ap) as usize as *const u8;
                            out.push_str(&fstr(p).unwrap_or_default())
                        }
                        Some('c') => {
                            let v = va_arg_int(ap) as i32;
                            out.push(char::from_u32(v as u32).unwrap_or('?'))
                        }
                        Some('p') => {
                            let v = va_arg_int(ap);
                            out.push_str(&format!("0x{v:x}"))
                        }
                        Some(other) => {
                            out.push('%');
                            out.push(other);
                        }
                    }
                }
            }
        }
        out
    }
    /// reg_save_area раскладка SysV: GP 0..48 (rdi,rsi,rdx,rcx,r8,r9),
    /// FP 48..176 (xmm0..7 по 16 байт). Overflow — стек выше ret-адреса.
    /// Стабильный путь без nightly C-variadic: naked-обёртки ниже сами
    /// сохраняют регистры в стековый буфер и зовут Rust-impl.
    // Uniform-сигнатура impl-тел: (ap, named1, named2, named3) — именно
    // так их зовёт naked-шаблон ниже (а1..а3 восстанавливаются из
    // сохранённых слотов reg_save_area, ap — указатель на VaListShim).
    // NULL ap = fallback без подстановки (не-x86_64 plain-обёртки).
    fn impl_line(fmt: *const u8, ap: *mut VaListShim) -> String {
        let raw = fstr(fmt).unwrap_or_default();
        if ap.is_null() {
            raw
        } else {
            // SAFETY: ap построен naked-шаблоном на живом стеке кадра.
            unsafe { vformat(&raw, &mut *ap) }
        }
    }
    fn ent_index(ent: u64) -> c_int {
        let p = ent as *mut c_void;
        if p.is_null() {
            -1
        } else {
            with_spawn_state(|st| index_of_ptr(st, p as *mut EdictFfi))
        }
    }
    extern "C" fn client_command_impl(ap: *mut VaListShim, ent: u64, fmt: u64, _a3: u64) {
        hit(41);
        let idx = ent_index(ent);
        let line = impl_line(fmt as *const u8, ap);
        with_spawn_state(|st| st.client_command_lines.push(format!("ent={idx}:{line}")));
    }

    extern "C" fn alert_message_impl(ap: *mut VaListShim, level: u64, fmt: u64, _a3: u64) {
        let names = ["at_notice", "at_warning", "at_error", "at_console", "at_aiconsole", "at_sentencelog"];
        let p = names.get(level as usize).copied().unwrap_or("at_?");
        hit(61);
        let line = impl_line(fmt as *const u8, ap);
        with_spawn_state(|st| st.alert_log.push(format!("{p}:{line}")));
    }

    extern "C" fn engine_fprintf_impl(ap: *mut VaListShim, _file: u64, fmt: u64, _a3: u64) {
        hit(62);
        let line = impl_line(fmt as *const u8, ap);
        with_spawn_state(|st| st.alert_log.push(format!("fprintf:{line}")));
    }

    extern "C" fn server_print_impl(ap: *mut VaListShim, fmt: u64, _a2: u64, _a3: u64) {
        hit(81);
        let line = impl_line(fmt as *const u8, ap);
        with_spawn_state(|st| st.alert_log.push(format!("server:{line}")));
    }

    extern "C" fn client_printf_impl(ap: *mut VaListShim, ent: u64, level: u64, fmt: u64) {
        let idx = ent_index(ent);
        let names = ["print_console", "print_center", "print_chat"];
        let p = names.get(level as usize).copied().unwrap_or("print_?");
        hit(80);
        let line = impl_line(fmt as *const u8, ap);
        with_spawn_state(|st| st.alert_log.push(format!("{p}:ent={idx}:{line}")));
    }

    // SysV naked-обёртки. gp_offset: число уже занятых GP-аргументов *8:
    // client_command(ent,fmt,...)=16, alert(level,fmt,...)=16,
    // fprintf(file,fmt,...)=16, server_print(fmt,...)=8,
    // client_printf(ent,level,fmt,...)=24. FP: 48 + fp_used*16 (fp_used=0).
    macro_rules! variadic_wrapper {
        ($name:ident, $impl_name:ident, $gp:expr) => {
            #[cfg(target_arch = "x86_64")]
            #[unsafe(naked)]
            pub unsafe extern "C" fn $name() {
                std::arch::naked_asm!(
                    "sub rsp, 216",
                    "mov [rsp], rdi",
                    "mov [rsp+8], rsi",
                    "mov [rsp+16], rdx",
                    "mov [rsp+24], rcx",
                    "mov [rsp+32], r8",
                    "mov [rsp+40], r9",
                    "movaps [rsp+48], xmm0",
                    "movaps [rsp+64], xmm1",
                    "movaps [rsp+80], xmm2",
                    "movaps [rsp+96], xmm3",
                    "movaps [rsp+112], xmm4",
                    "movaps [rsp+128], xmm5",
                    "movaps [rsp+144], xmm6",
                    "movaps [rsp+160], xmm7",
                    // VaListShim на стеке по 216: gp/fp/overflow/regsave.
                    // overflow = [rsp+216]+8: на входе [rsp]=ret-адрес,
                    // первый стековый аргумент — entry_rsp+8.
                    "mov eax, {gp}",
                    "mov [rsp+176], eax",
                    "mov eax, 48",
                    "mov [rsp+180], eax",
                    "lea rax, [rsp+224]",
                    "mov [rsp+184], rax",
                    "mov rax, rsp",
                    "mov [rsp+192], rax",
                    // uniform-вызов impl(ap=rdi, a1=rsi, a2=rdx, a3=rcx):
                    // a1..а3 = исходные rdi/rsi/rdx из слотов выше.
                    "mov rsi, qword ptr [rsp]",
                    "mov rdx, qword ptr [rsp+8]",
                    "mov rcx, qword ptr [rsp+16]",
                    "lea rdi, [rsp+176]",
                    "call {impl_fn}",
                    "add rsp, 216",
                    "ret",
                    gp = const $gp,
                    impl_fn = sym $impl_name,
                )
            }
        };
    }
    variadic_wrapper!(client_command_variadic, client_command_impl, 16);
    variadic_wrapper!(alert_message_variadic, alert_message_impl, 16);
    variadic_wrapper!(engine_fprintf_variadic, engine_fprintf_impl, 16);
    variadic_wrapper!(server_print_variadic, server_print_impl, 8);
    variadic_wrapper!(client_printf_variadic, client_printf_impl, 24);

    #[cfg(target_arch = "x86_64")]
    extern "C" fn client_command(ent: *mut c_void, fmt: *const u8) {
        client_command_impl(std::ptr::null_mut(), ent as u64, fmt as u64, 0)
    }
    #[cfg(not(target_arch = "x86_64"))]
    extern "C" fn client_command(ent: *mut c_void, fmt: *const u8) {
        let idx = ent_index(ent as u64);
        let raw = fstr(fmt).unwrap_or_default();
        with_spawn_state(|st| st.client_command_lines.push(format!("ent={idx}:{raw}")));
    }
    extern "C" fn cvar_register(p: *mut DllCvarT) {
        hit(56);
        if p.is_null() { return; }
        let name = fstr(unsafe { (*p).name }).unwrap_or_default();
        let mut def = fstr(unsafe { (*p).string_ }).unwrap_or_default();
        let flags = unsafe { (*p).flags };
        if name.is_empty() { return; }
        let key = name.to_ascii_lowercase();
        with_spawn_state(|st| {
            let cur = st.dll_cvars.get(&key).map(|(s, _)| s.clone());
            let (string, fl) = match cur {
                Some(existing) => (existing, flags),
                None => {
                    let v = if def.is_empty() { "0".to_string() } else { def.clone() };
                    st.dll_cvars.insert(key.clone(), (v.clone(), flags));
                    (v, flags)
                }
            };
            // DLL читает name/string через cvar_t указатели: держим
            // стабильные байты в SpawnState (string_pool) и НИКОГДА не
            // освобождаем до смерти SpawnState. Сам cvar_t принадлежит DLL
            // (она передала указатель) — пишем string/value/flags в него;
            // next не трогаем (DLL может держать свою цепочку).
            let string_idx = st.alloc_string(&string);
            let name_idx = st.alloc_string(&key);
            unsafe {
                (*p).name = st.string_at(name_idx) as *const u8;
                (*p).string_ = st.string_at(string_idx) as *mut u8;
                (*p).flags = fl;
                (*p).value = string.trim().parse::<f32>().unwrap_or(0.0);
            }
            st.dll_cvar_ptrs.insert(key.clone(), p as *mut c_void);
            let _ = &mut def;
        });
    }
    extern "C" fn cvar_get_float(name: *const u8) -> f32 {
        hit(57);
        let n = fstr(name).unwrap_or_default();
        with_spawn_state(|st| st.cvar_float_of(&n))
    }
    extern "C" fn cvar_get_string(name: *const u8) -> *const u8 {
        hit(58);
        let n = fstr(name).unwrap_or_default();
        let v = with_spawn_state(|st| st.cvar_string_of(&n));
        let cap = v.len() + 1;
        let mut boxed = vec![0u8; cap];
        boxed[..v.len()].copy_from_slice(v.as_bytes());
        Box::leak(boxed.into_boxed_slice()).as_ptr()
    }
    extern "C" fn cvar_set_float(name: *const u8, value: f32) {
        hit(59);
        let n = fstr(name).unwrap_or_default();
        let key = n.to_ascii_lowercase();
        let s = format!("{}", value);
        with_spawn_state(|st| {
            st.cvar_values.insert(key.clone(), s.clone());
            if let Some((sv, _)) = st.dll_cvars.get_mut(&key) { *sv = s; }
        });
    }
    extern "C" fn cvar_set_string(name: *const u8, value: *const u8) {
        hit(60);
        let n = fstr(name).unwrap_or_default();
        let v = fstr(value).unwrap_or_default();
        let key = n.to_ascii_lowercase();
        with_spawn_state(|st| {
            st.cvar_values.insert(key.clone(), v.clone());
            if let Some((sv, _)) = st.dll_cvars.get_mut(&key) { *sv = v; }
        });
    }
    extern "C" fn alloc_ent_private_data(a: *mut c_void, b: c_long, _c: usize, _d: usize, _e: usize, _f: usize, _g: usize, _h: usize) -> usize {
        hit(63);
        let pent = a; let size = b;
        if ent_is_null(pent) { return 0; }
        let n = size.max(8) as usize;
        // SAFETY: n>=8; alloc_zeroed via Layout (non-null checked by DLL
        // via `if (!pv) return` patterns in C-derived code) — при OOM
        // возвращаем NULL как calloc.
        let layout = std::alloc::Layout::from_size_align(n, 8).unwrap_or(std::alloc::Layout::new::<usize>());
        let ptr = unsafe { std::alloc::alloc_zeroed(layout) };
        unsafe { (*(pent as *mut EdictFfi)).pv_private_data = ptr as *mut c_void; }
        ptr as usize
    }
    extern "C" fn ent_private_data(pent: *mut c_void, _class_name: *const u8) -> *mut c_void {
        hit(64);
        if ent_is_null(pent) { return std::ptr::null_mut(); }
        unsafe { (*(pent as *mut EdictFfi)).pv_private_data }
    }
    extern "C" fn free_ent_private_data(pent: *mut c_void) {
        hit(65);
        if ent_is_null(pent) { return; }
        unsafe { (*(pent as *mut EdictFfi)).pv_private_data = std::ptr::null_mut(); }
    }
    fn ent_is_null(p: *mut c_void) -> bool { p.is_null() }
    extern "C" fn sz_from_index(index: c_int) -> *const u8 {
        hit(66);
        with_spawn_state(|st| st.string_at(index))
    }
    extern "C" fn alloc_string(s: *const u8) -> Ci {
        hit(67);
        let v = fstr(s).unwrap_or_default();
        with_spawn_state(|st| st.alloc_string(&v))
    }
    extern "C" fn get_vars_of_ent(pent: *mut c_void) -> *mut EntVarsFfi {
        hit(68);
        if pent.is_null() { return std::ptr::null_mut(); }
        unsafe { &mut (*(pent as *mut EdictFfi)).v as *mut EntVarsFfi }
    }
    extern "C" fn pentity_of_ent_offset(offset: Ci) -> *mut EdictFfi {
        hit(69);
        with_spawn_state(|st| {
            let i = offset as usize;
            if i < st.edicts.len() { edict_ptr_in(st, i) } else { std::ptr::null_mut() }
        })
    }
    extern "C" fn ent_offset_of_pentity(pent: *mut c_void) -> Ci {
        hit(70);
        if pent.is_null() { return -1; }
        with_spawn_state(|st| index_of_ptr(st, pent as *mut EdictFfi))
    }
    extern "C" fn index_of_edict(pent: *mut c_void) -> Ci {
        hit(71);
        if pent.is_null() { return -1; }
        with_spawn_state(|st| index_of_ptr(st, pent as *mut EdictFfi))
    }
    extern "C" fn pentity_of_ent_index(index: Ci) -> *mut EdictFfi {
        hit(72);
        with_spawn_state(|st| {
            let i = index as usize;
            if i < st.edicts.len() { edict_ptr_in(st, i) } else { std::ptr::null_mut() }
        })
    }
    extern "C" fn find_entity_by_vars(pvars: *mut EntVarsFfi) -> *mut EdictFfi {
        hit(73);
        if pvars.is_null() { return std::ptr::null_mut(); }
        with_spawn_state(|st| {
            for i in 0..st.edicts.len() {
                let e = edict_ptr_in(st, i);
                if unsafe { &(*e).v as *const _ == pvars } { return e; }
            }
            std::ptr::null_mut()
        })
    }
    extern "C" fn random_long(low: c_long, high: c_long) -> c_long {
        hit(90);
        if low >= high { return low; }
        with_spawn_state(|st| {
            let span = (high - low + 1) as u64;
            let r = st.rng_next();
            (low as i64 + (r % span) as i64) as c_long
        })
    }
    extern "C" fn random_float(low: f32, high: f32) -> f32 {
        hit(91);
        if low >= high { return low; }
        with_spawn_state(|st| {
            let r = st.rng_next() as f64 / u64::MAX as f64;
            (low as f64 + (high - low) as f64 * r) as f32
        })
    }
    extern "C" fn time_fn() -> f32 { hit(93); with_spawn_state(|st| st.time) }
    extern "C" fn get_game_dir(buf: *mut u8) {
        hit(99);
        if buf.is_null() { return; }
        let s = with_spawn_state(|st| st.game_dir.clone());
        unsafe {
            let mut i = 0usize;
            for b in s.bytes() { if i < 255 { *buf.add(i) = b; i += 1; } }
            *buf.add(i) = 0;
        }
    }
    extern "C" fn cvar_register_variable(p: *mut DllCvarT) {
        hit(100);
        cvar_register(p);
    }
    extern "C" fn number_of_entities() -> Ci {
        hit(105);
        with_spawn_state(|st| st.num_entities.max(1) as Ci)
    }
    extern "C" fn get_info_key_buffer(pent: *mut c_void) -> *mut u8 {
        hit(106);
        let _ = pent;
        with_spawn_state(|st| {
            let s = st.info_string.clone();
            let bytes = s.as_bytes();
            let mut guard = INFO_KEY_BUF.lock().unwrap();
            let n = bytes.len().min(guard.len() - 1);
            guard[..n].copy_from_slice(&bytes[..n]);
            guard[n] = 0;
            guard.as_mut_ptr()
        })
    }
    // set_client_key_value — живое тело ниже (slot 109).
    extern "C" fn precache_generic(s: *mut u8) -> Ci {
        hit(112);
        let name = fstr(s as *const u8).unwrap_or_default();
        with_spawn_state(|st| if name.is_empty() { 0 } else { st.precache_generic(&name) })
    }
    extern "C" fn is_dedicated_server() -> Ci { hit(115); 0 }
    extern "C" fn cvar_get_pointer(name: *const u8) -> *mut c_void {
        hit(116);
        let n = fstr(name).unwrap_or_default();
        let key = n.to_ascii_lowercase();
        with_spawn_state(|st| st.dll_cvar_ptrs.get(&key).copied().unwrap_or(std::ptr::null_mut()))
    }
    extern "C" fn get_physics_key_value(pent: *mut c_void, key: *const u8) -> *const u8 {
        hit(119);
        let idx = if pent.is_null() { -1 } else { with_spawn_state(|st| index_of_ptr(st, pent as *mut EdictFfi)) };
        let k = fstr(key).unwrap_or_default();
        let v = if idx >= 0 {
            with_spawn_state(|st| st.physics_info.get(&idx).cloned().unwrap_or_default())
        } else { String::new() };
        let _ = k;
        let mut boxed = v.into_bytes(); boxed.push(0);
        Box::leak(boxed.into_boxed_slice()).as_ptr()
    }
    extern "C" fn set_physics_key_value(pent: *mut c_void, key: *const u8, value: *const u8) {
        hit(120);
        if pent.is_null() { return; }
        let k = fstr(key).unwrap_or_default();
        let v = fstr(value).unwrap_or_default();
        let idx = with_spawn_state(|st| index_of_ptr(st, pent as *mut EdictFfi));
        if idx >= 0 {
            with_spawn_state(|st| { st.physics_info.insert(idx, format!("\\{}\\{}\\", k, v)); });
        }
    }
    extern "C" fn get_physics_info_string(pent: *mut c_void) -> *const u8 {
        hit(121);
        let idx = if pent.is_null() { -1 } else { with_spawn_state(|st| index_of_ptr(st, pent as *mut EdictFfi)) };
        let v = if idx >= 0 {
            with_spawn_state(|st| st.physics_info.get(&idx).cloned().unwrap_or_default())
        } else { String::new() };
        let mut boxed = v.into_bytes(); boxed.push(0);
        Box::leak(boxed.into_boxed_slice()).as_ptr()
    }
    extern "C" fn precache_event(_type: Ci, psz: *const u8) -> u16 {
        hit(122);
        let name = fstr(psz).unwrap_or_default();
        let idx = with_spawn_state(|st| if name.is_empty() { 0 } else { st.precache_event(&name) });
        idx as u16
    }
    extern "C" fn cvar_direct_set(name: *const u8, value: *const u8) {
        hit(137);
        let n = fstr(name).unwrap_or_default();
        let v = fstr(value).unwrap_or_default();
        let key = n.to_ascii_lowercase();
        with_spawn_state(|st| {
            st.cvar_values.insert(key.clone(), v.clone());
            if let Some((sv, _)) = st.dll_cvars.get_mut(&key) { *sv = v; }
        });
    }

    fn index_of_ptr(st: &SpawnState, ptr: *mut EdictFfi) -> Ci {
        let base = st.edicts.as_ptr() as *mut EdictFfi;
        let off = (ptr as usize).wrapping_sub(base as usize);
        let size = std::mem::size_of::<EdictFfi>();
        if size == 0 || off % size != 0 { return -1; }
        let idx = off / size;
        if idx < st.edicts.len() { idx as Ci } else { -1 }
    }


    extern "C" fn server_command(cmd: *const u8) {
        hit(39);
        let v = fstr(cmd).unwrap_or_default();
        with_spawn_state(|st| {
            st.server_commands.push(v);
            st.server_command_count = st.server_command_count.saturating_add(1);
        });
    }
    extern "C" fn server_execute() {
        hit(40);
        with_spawn_state(|st| {
            st.server_execute_calls = st.server_execute_calls.saturating_add(1);
            // C `SV_ServerExecute`: Cmd_ExecuteString на каждую строку
            // очереди. Консоль (CmdSystem) живёт в W2-B070 — здесь
            // дренируем очередь в pending-список (см. SpawnState::
            // execute_server_commands), интегратор исполняет и чистит.
            let _ = st.execute_server_commands();
        });
    }
    extern "C" fn add_server_command(cmd: *const u8) {
        hit(140);
        let v = fstr(cmd).unwrap_or_default();
        with_spawn_state(|st| {
            st.add_server_command_calls = st.add_server_command_calls.saturating_add(1);
            st.server_commands.push(v);
            st.server_command_count = st.server_command_count.saturating_add(1);
        });
    }

    // ---- ENGINEFUNCS LIVE: лог / сообщения / трейсы / поиск ----
    // Вариадические слоты: на x86_64 реальные тела — naked-шаблоны
    // *_variadic выше (подстановка %d/%f/%s/%c/%% по SysV va_list); plain
    // обёртки ниже — только fallback без аргументов (null ap) для
    // не-x86_64 и прямых Rust-вызовов. NB `with_spawn_state` паникует
    // без install — вызываются только после install_live/spawn.
    #[cfg(target_arch = "x86_64")]
    extern "C" fn alert_message(level: c_int, fmt: *const u8) {
        alert_message_impl(std::ptr::null_mut(), level as u64, fmt as u64, 0)
    }
    #[cfg(not(target_arch = "x86_64"))]
    extern "C" fn alert_message(level: c_int, fmt: *const u8) {
        let names = ["at_notice", "at_warning", "at_error", "at_console", "at_aiconsole", "at_sentencelog"];
        let p = names.get(level as usize).copied().unwrap_or("at_?");
        hit(61);
        let raw = fstr(fmt).unwrap_or_default();
        with_spawn_state(|st| st.alert_log.push(format!("{p}:{raw}")));
    }
    #[cfg(target_arch = "x86_64")]
    extern "C" fn engine_fprintf(file: *mut c_void, fmt: *const u8) {
        engine_fprintf_impl(std::ptr::null_mut(), file as u64, fmt as u64, 0)
    }
    #[cfg(not(target_arch = "x86_64"))]
    extern "C" fn engine_fprintf(file: *mut c_void, fmt: *const u8) {
        let _ = file;
        hit(62);
        let raw = fstr(fmt).unwrap_or_default();
        with_spawn_state(|st| st.alert_log.push(format!("fprintf:{raw}")));
    }
    #[cfg(target_arch = "x86_64")]
    extern "C" fn server_print(fmt: *const u8) {
        server_print_impl(std::ptr::null_mut(), fmt as u64, 0, 0)
    }
    #[cfg(not(target_arch = "x86_64"))]
    extern "C" fn server_print(fmt: *const u8) {
        hit(81);
        let raw = fstr(fmt).unwrap_or_default();
        with_spawn_state(|st| st.alert_log.push(format!("server:{raw}")));
    }
    #[cfg(target_arch = "x86_64")]
    extern "C" fn client_printf(ent: *mut c_void, level: c_int, fmt: *const u8) {
        client_printf_impl(std::ptr::null_mut(), ent as u64, level as u64, fmt as u64)
    }
    #[cfg(not(target_arch = "x86_64"))]
    extern "C" fn client_printf(ent: *mut c_void, level: c_int, fmt: *const u8) {
        let _ = ent;
        let names = ["print_console", "print_center", "print_chat"];
        let p = names.get(level as usize).copied().unwrap_or("print_?");
        hit(80);
        let raw = fstr(fmt).unwrap_or_default();
        with_spawn_state(|st| st.alert_log.push(format!("{p}:{raw}")));
    }
    // net-сообщения: MessageBegin(idx, dest, origin?) — origin игнорим
    // (нет PVS); Write* копят байты в cur буфере SpawnState.
    thread_local! {
        static NET_BUF: std::cell::RefCell<Vec<u8>> = const { std::cell::RefCell::new(Vec::new()) };
    }
    fn net_push(b: &[u8]) { NET_BUF.with(|c| c.borrow_mut().extend_from_slice(b)); }
    extern "C" fn message_begin(idx: c_int, dest: c_int, _origin: *const f32) {
        hit(46);
        NET_BUF.with(|c| c.borrow_mut().clear());
        with_spawn_state(|st| st.cur_net_msg = Some((idx, dest)));
    }
    extern "C" fn message_end() {
        hit(47);
        let bytes = NET_BUF.with(|c| std::mem::take(&mut *c.borrow_mut()));
        with_spawn_state(|st| {
            let (idx, dest) = st.cur_net_msg.take().unwrap_or((0, 0));
            st.net_messages.push((idx, dest, bytes));
        });
    }
    extern "C" fn write_byte(v: c_int) { hit(48); net_push(&[(v & 0xFF) as u8]); }
    extern "C" fn write_char(v: c_int) { hit(49); net_push(&[(v & 0xFF) as u8]); }
    extern "C" fn write_short(v: c_int) { hit(50); net_push(&(v as i16).to_le_bytes()); }
    extern "C" fn write_long(v: c_int) { hit(51); net_push(&v.to_le_bytes()); }
    extern "C" fn write_angle(v: f32) { hit(52); net_push(&((v * 256.0 / 360.0) as i16).to_le_bytes()); }
    extern "C" fn write_coord(v: f32) { hit(53); net_push(&((v * 8.0) as i16).to_le_bytes()); }
    extern "C" fn write_string(s: *const u8) {
        hit(54);
        let v = fstr(s).unwrap_or_default();
        let mut b = v.into_bytes(); b.push(0);
        net_push(&b);
    }
    extern "C" fn write_entity(v: c_int) { hit(55); net_push(&(v as i16).to_le_bytes()); }
    extern "C" fn reg_user_msg(name: *const u8, size: c_int) -> c_int {
        hit(75);
        let n = fstr(name).unwrap_or_default();
        with_spawn_state(|st| {
            if let Some(i) = st.user_msgs.iter().position(|(nm, _)| nm == &n) {
                return (i + 1) as c_int;
            }
            st.user_msgs.push((n, size));
            st.user_msgs.len() as c_int
        })
    }
    // slot 42 (NAMES): pfnParticleEffect(origin, dir, color, count) —
    // тело ничего не читает: ни векторы как строки, ни мусор из лишних
    // регистров (реальный LightStyle-вызов идёт на соседний слот 43).
    extern "C" fn particle_effect(_origin: *const f32, _dir: *const f32, _color: f32, _count: f32) {
        hit(42);
    }
    extern "C" fn light_style(style: c_int, value: *const u8) {
        hit(43);
        let _ = (style, fstr(value).unwrap_or_default());
    }
    extern "C" fn decal_index(name: *const u8) -> c_int {
        hit(44);
        let _ = fstr(name).unwrap_or_default();
        with_spawn_state(|st| st.alloc_string(&fstr(name).unwrap_or_default()) )
    }
    // ---- BSP TRACES (eiface.h:135-141, sv_game.c:2168-2327) ----
    // C-сигнатуры с хвостовым `TraceResult *ptr`: старые тела его
    // игнорировали и писали только globals — при живом вызове из DLL
    // это писало в чужой регистр. Теперь: результат пишется И в
    // globals (прежняя спека), И в *ptr (64-bit layout eiface.h:71-83:
    // 4 int, float, vec3, float, vec3, ptr@40, int@48 = 56 байт).
    // Без BSP-hulls — прежняя плоская нейтраль (fraction=1).
    /// pHit/trace_ent по хиту: world (0) → worldspawn, сущность (>0) →
    /// её edict; промах (fraction=1 и не startsolid) → NULL.
    fn hit_edict_ptr(st: &SpawnState, out: &BspTraceOut) -> *mut c_void {
        if !(out.fraction < 1.0 || out.startsolid || out.allsolid) {
            return std::ptr::null_mut();
        }
        let idx = out.ent_index;
        if idx >= 0 && (idx as usize) < st.edicts.len() {
            edict_ptr_in(st, idx as usize) as *mut c_void
        } else {
            std::ptr::null_mut()
        }
    }
    fn write_trace_result(ptr: *mut c_void, out: &BspTraceOut) {
        if !ptr.is_null() {
            unsafe {
                let b = ptr as *mut u8;
                let wi = |off: usize, v: c_int| std::ptr::write_unaligned(b.add(off) as *mut c_int, v);
                let wf = |off: usize, v: f32| std::ptr::write_unaligned(b.add(off) as *mut f32, v);
                let wv = |off: usize, v: &Vec3| {
                    wf(off, v[0]); wf(off + 4, v[1]); wf(off + 8, v[2]);
                };
                wi(0, if out.allsolid { 1 } else { 0 });
                wi(4, if out.startsolid { 1 } else { 0 });
                wi(8, 1); // fInOpen (консервативно 1)
                wi(12, if out.inwater { 1 } else { 0 }); // fInWater: hull0-contents(endpos)
                wf(16, out.fraction);
                wv(20, &out.endpos);
                wf(32, out.plane_dist);
                wv(36, &out.plane_normal);
                // pHit @48 (align 8 как в ctypes/Rust repr(C): vec_plane_normal
                // кончается на 48, паддинга нет); iHitgroup @56, sizeof 64.
                let hit_ptr = with_spawn_state(|st| hit_edict_ptr(st, out));
                std::ptr::write_unaligned(b.add(48) as *mut *mut c_void, hit_ptr);
                wi(56, 0); // iHitgroup
            }
        }
    }
    fn write_trace(ptr: *mut c_void, out: &BspTraceOut) {
        with_spawn_state(|st| {
            st.trace_log.push((out.fraction, out.endpos));
            if !st.globals.is_null() {
                let g = unsafe { &mut *st.globals };
                g.trace_allsolid = if out.allsolid { 1.0 } else { 0.0 };
                g.trace_startsolid = if out.startsolid { 1.0 } else { 0.0 };
                g.trace_fraction = out.fraction;
                g.trace_endpos = out.endpos;
                g.trace_plane_normal = out.plane_normal;
                g.trace_plane_dist = out.plane_dist;
                g.trace_ent = hit_edict_ptr(st, out);
                g.trace_inopen = if out.fraction >= 1.0 { 1.0 } else { 0.0 };
                g.trace_inwater = if out.inwater { 1.0 } else { 0.0 };
                g.trace_hitgroup = 0;
                g.trace_flags = 0;
            }
        });
        write_trace_result(ptr, out);
    }
    fn flat_trace(end: &Vec3) -> BspTraceOut { BspTraceOut::flat(*end) }
    extern "C" fn point_contents(p: *const f32) -> c_int {
        hit(45);
        let pos = read_vec3(p);
        with_spawn_state(|st| st.bsp_point_contents(pos))
    }
    extern "C" fn trace_texture(ent: *mut c_void, start: *const f32, end: *const f32) -> *const u8 {
        hit(36);
        let _ = ent;
        let s = read_vec3(start);
        let e = read_vec3(end);
        with_spawn_state(|st| {
            let out = st.bsp_trace_line(s, e);
            let name = st.bsp_trace_texture_name(out.endpos);
            if name.is_empty() {
                static EMPTY: [u8; 1] = [0];
                return EMPTY.as_ptr();
            }
            // Стабильно удерживаемое имя (адрес живёт в SpawnState).
            let key = out.endpos[0].to_bits() as usize ^ (out.endpos[1].to_bits() as usize) << 3 ^ (out.endpos[2].to_bits() as usize) << 7;
            let _ = key;
            st.trace_texture_names.push((st.trace_texture_names.len(), name.clone()));
            let (_, held) = st.trace_texture_names.last().unwrap();
            let mut boxed = held.clone().into_bytes();
            boxed.push(0);
            // Leak-точка: адрес обязан жить дольше вызова DLL.
            Box::leak(boxed.into_boxed_slice()).as_ptr()
        })
    }
    extern "C" fn trace_line(v1: *const f32, v2: *const f32, _f_no_monsters: c_int, _skip: *mut c_void, ptr: *mut c_void) {
        hit(31);
        let s = read_vec3(v1);
        let e = read_vec3(v2);
        let out = with_spawn_state(|st| st.bsp_trace_line(s, e));
        write_trace(ptr, &out);
    }
    extern "C" fn trace_toss(ent: *mut c_void, _ignore: *mut c_void, ptr: *mut c_void) {
        hit(32);
        // C SV_MoveToss: 200 шагов по 0.05с с гравитацией, шаги SV_Move
        // боксом ent. Движок-физика здесь минимальна: без BSP — прежняя
        // нейтраль origin+velocity; с BSP — первый шаг origin->origin+
        // velocity*0.05 с гравитацией sv_gravity(800)*0.05 и боксом ent.
        let out = if ent.is_null() {
            BspTraceOut::flat([0.0; 3])
        } else {
            let idx = with_spawn_state(|st| index_of_ptr(st, ent as *mut EdictFfi));
            if idx < 0 {
                BspTraceOut::flat([0.0; 3])
            } else {
                with_spawn_state(|st| {
                    let e = &st.edicts[idx as usize].v;
                    let origin = e.origin;
                    let vel = e.velocity;
                    let mins = e.mins;
                    let maxs = e.maxs;
                    let mut p = origin;
                    let mut v = vel;
                    let grav = 800.0f32 * 0.05;
                    let mut last = BspTraceOut::flat(origin);
                    for _ in 0..200 {
                        v[2] -= grav;
                        let end = [p[0] + v[0] * 0.05, p[1] + v[1] * 0.05, p[2] + v[2] * 0.05];
                        last = st.bsp_trace_box(p, end, mins, maxs);
                        p = last.endpos;
                        if last.fraction < 1.0 { break; }
                    }
                    last
                })
            }
        };
        write_trace(ptr, &out);
    }
    extern "C" fn trace_hull(v1: *const f32, v2: *const f32, _f_move_type: c_int, hull_number: c_int, _skip: *mut c_void, ptr: *mut c_void) {
        hit(34);
        let s = read_vec3(v1);
        let e = read_vec3(v2);
        let hn = if (0..=3).contains(&hull_number) { hull_number } else { 0 };
        let out = with_spawn_state(|st| st.bsp_trace_hull(s, e, hn));
        write_trace(ptr, &out);
    }
    extern "C" fn trace_monster_hull(ent: *mut c_void, v1: *const f32, v2: *const f32, _f_no_monsters: c_int, _skip: *mut c_void, ptr: *mut c_void) -> c_int {
        hit(33);
        // C: невалидный edict -> 1 (warn). Здесь: NULL/не-в-пуле -> 1 честно.
        let idx = if ent.is_null() { -1 } else { with_spawn_state(|st| index_of_ptr(st, ent as *mut EdictFfi)) };
        if idx < 0 || ent.is_null() {
            if !ptr.is_null() { write_trace(ptr, &BspTraceOut::flat([0.0; 3])); }
            return 1;
        }
        let s = read_vec3(v1);
        let e = read_vec3(v2);
        let skip_idx = if _skip.is_null() { -1 } else { with_spawn_state(|st| index_of_ptr(st, _skip as *mut EdictFfi)) };
        let out = with_spawn_state(|st| st.bsp_trace_monster_hull(s, e, idx, skip_idx));
        let blocked = out.allsolid || out.fraction != 1.0;
        write_trace(ptr, &out);
        if blocked { 1 } else { 0 }
    }
    extern "C" fn trace_model(v1: *const f32, v2: *const f32, hull_number: c_int, ent: *mut c_void, ptr: *mut c_void) {
        hit(35);
        // C: SV_ClipMoveToEntity по сабмодели ent. Здесь: world hull k
        // + entity-clip по AABB этой сущности (tie -> world); ent NULL
        // или вне пула -> только world. Студии/brush-точные халлы —
        // REMAINING интегратору (см. bsp_trace_model).
        let s = read_vec3(v1);
        let e = read_vec3(v2);
        let hn = if (0..=3).contains(&hull_number) { hull_number } else { 0 };
        let ent_idx = if ent.is_null() { 0 } else { with_spawn_state(|st| index_of_ptr(st, ent as *mut EdictFfi)) };
        let out = with_spawn_state(|st| st.bsp_trace_model(s, e, hn, ent_idx));
        write_trace(ptr, &out);
    }
    extern "C" fn trace_sphere(v1: *const f32, v2: *const f32, _f_no_monsters: c_int, radius: f32, _skip: *mut c_void, ptr: *mut c_void) {
        hit(37);
        // C pfnTraceSphere — Host_Error not implemented. Здесь честно:
        // сфера аппроксимируется боксом [-r..r] по hull0.
        let s = read_vec3(v1);
        let e = read_vec3(v2);
        let r = radius.abs();
        let out = with_spawn_state(|st| st.bsp_trace_box(s, e, [-r, -r, -r], [r, r, r]));
        write_trace(ptr, &out);
    }
    extern "C" fn get_aim_vector(ent: *mut c_void, speed: f32, out: *mut f32) {
        hit(38);
        if ent.is_null() || out.is_null() { return; }
        let e = unsafe { &*(ent as *mut EdictFfi) };
        let (f, _, _) = angle_vectors(&e.v.v_angle);
        let _ = speed;
        write_vec3(out, &f);
    }
    extern "C" fn find_entity_by_string(start: *mut c_void, field: *const u8, value: *const u8) -> *mut c_void {
        hit(14);
        let field_s = fstr(field).unwrap_or_default();
        let value_s = fstr(value).unwrap_or_default();
        let start_idx = if start.is_null() { -1 } else { with_spawn_state(|st| index_of_ptr(st, start as *mut EdictFfi)) };
        with_spawn_state(|st| {
            for i in (start_idx + 1).max(0) as usize..st.edicts.len() {
                let e = &st.edicts[i];
                if e.free != 0 { continue; }
                let cur = match field_s.as_str() {
                    // classname/targetname/target — первые поля (C offsets)
                    "classname" => st.cstr_of(e.v.classname),
                    "targetname" => st.cstr_of(e.v.targetname),
                    "target" => st.cstr_of(e.v.target),
                    _ => String::new(),
                };
                if cur == value_s { return edict_ptr_in(st, i) as *mut c_void; }
            }
            std::ptr::null_mut()
        })
    }
    extern "C" fn find_entity_in_sphere(start: *mut c_void, org: *const f32, _rad: f32) -> *mut c_void {
        hit(16);
        let _ = read_vec3(org);
        let start_idx = if start.is_null() { -1 } else { with_spawn_state(|st| index_of_ptr(st, start as *mut EdictFfi)) };
        with_spawn_state(|st| {
            for i in (start_idx + 1).max(0) as usize..st.edicts.len() {
                if st.edicts[i].free == 0 { return edict_ptr_in(st, i) as *mut c_void; }
            }
            std::ptr::null_mut()
        })
    }
    extern "C" fn find_client_in_pvs(ent: *mut c_void) -> *mut c_void {
        hit(17);
        let _ = ent;
        // нет клиентов в пустом мире: NULL честно
        std::ptr::null_mut()
    }
    extern "C" fn entities_in_pvs(ent: *mut c_void, buffer: *mut u8, bufferlen: c_int, _pvs: *mut u8) -> c_int {
        hit(18);
        let _ = (ent, _pvs);
        if !buffer.is_null() && bufferlen > 0 { unsafe { *buffer = 0; } }
        0
    }
    extern "C" fn create_entity() -> *mut c_void { hit(21); with_spawn_state(|st| st.alloc_edict().map(|p| p as *mut c_void).unwrap_or(std::ptr::null_mut())) }
    extern "C" fn remove_entity(ent: *mut c_void) {
        hit(22);
        if ent.is_null() { return; }
        let idx = with_spawn_state(|st| index_of_ptr(st, ent as *mut EdictFfi));
        if idx >= 0 && with_spawn_state(|st| st.edicts[idx as usize].free == 0) {
            with_spawn_state(|st| st.free_edict(idx as usize));
        }
    }
    extern "C" fn create_named_entity(classname: c_int) -> *mut c_void {
        hit(23);
        let name = with_spawn_state(|st| st.cstr_of(classname));
        if name.is_empty() { return std::ptr::null_mut(); }
        with_spawn_state(|st| {
            let p = st.alloc_edict();
            match p {
                Some(p) => { unsafe { (*p).v.classname = st.alloc_string(&name); } p as *mut c_void }
                None => std::ptr::null_mut(),
            }
        })
    }
    extern "C" fn make_static(ent: *mut c_void) { hit(24); let _ = ent; }
    extern "C" fn ent_is_on_floor(ent: *mut c_void) -> c_int {
        hit(25);
        if ent.is_null() { return 0; }
        0 // пустой мир: пола под ногами нет
    }
    extern "C" fn drop_to_floor(ent: *mut c_void) -> c_int {
        hit(26);
        if ent.is_null() { return -1; }
        0 // fraction=1: не упал (нет пола)
    }
    extern "C" fn walk_move(ent: *mut c_void, yaw: f32, dist: f32, mode: c_int) -> c_int {
        hit(27);
        let _ = (ent, yaw, dist, mode);
        0
    }
    extern "C" fn emit_sound(ent: *mut c_void, channel: c_int, sample: c_int, volume: f32, attn: f32, flags: c_int, pitch: c_int) {
        hit(29);
        let _ = (ent, channel, sample, volume, attn, flags, pitch);
    }
    extern "C" fn emit_ambient_sound(ent: *mut c_void, pos: *const f32, sample: c_int, vol: f32, attn: f32, flags: c_int, pitch: c_int) {
        hit(30);
        let _ = (ent, read_vec3(pos), sample, vol, attn, flags, pitch);
    }
    extern "C" fn get_entity_illum(ent: *mut c_void) -> c_int { hit(15); let _ = ent; 255 }
    extern "C" fn check_visibility(v1: *mut c_void, v2: *mut u8, set: c_int) -> c_int {
        hit(126);
        let _ = (v1, v2, set);
        1 // в пустом мире всё «видимо»
    }
    extern "C" fn set_fat_pvs(org: *const f32, out: *mut u8) -> *mut u8 {
        hit(124);
        let _ = read_vec3(org);
        if !out.is_null() { unsafe { std::ptr::write_bytes(out, 0xFF, 64); } }
        out
    }
    extern "C" fn set_fat_pas(org: *const f32, out: *mut u8) -> *mut u8 {
        hit(125);
        let _ = read_vec3(org);
        if !out.is_null() { unsafe { std::ptr::write_bytes(out, 0xFF, 64); } }
        out
    }
    extern "C" fn get_player_user_id(ent: *mut c_void) -> c_int {
        hit(113);
        if ent.is_null() { return 0; }
        let idx = with_spawn_state(|st| index_of_ptr(st, ent as *mut EdictFfi));
        with_spawn_state(|st| st.player_user_ids.get(&idx).copied().unwrap_or(idx.max(0)))
    }
    extern "C" fn get_player_won_id(ent: *mut c_void) -> c_int { hit(117); get_player_user_id(ent) }
    extern "C" fn get_player_auth_id(ent: *mut c_void) -> *const u8 {
        hit(143);
        let _ = ent;
        // STEAM_ID_LAN как C при non-auth
        static LAN: &[u8] = b"STEAM_ID_LAN\0";
        LAN.as_ptr() as *const u8
    }
    extern "C" fn get_info_key_buffer_live(ent: *mut c_void) -> *mut u8 {
        hit(106);
        let idx = if ent.is_null() { -1 } else { with_spawn_state(|st| index_of_ptr(st, ent as *mut EdictFfi)) };
        let s = if idx >= 0 { with_spawn_state(|st| st.client_info.get(&idx).cloned().unwrap_or_default()) } else { String::new() };
        let mut boxed = s.into_bytes(); boxed.push(0);
        Box::leak(boxed.into_boxed_slice()).as_mut_ptr()
    }
    extern "C" fn set_client_key_value(ent: *mut c_void, key: *const u8, value: *const u8) {
        hit(109);
        if ent.is_null() { return; }
        let k = fstr(key).unwrap_or_default();
        let v = fstr(value).unwrap_or_default();
        let idx = with_spawn_state(|st| index_of_ptr(st, ent as *mut EdictFfi));
        if idx >= 0 {
            with_spawn_state(|st| {
                let cur = st.client_info.entry(idx).or_insert_with(String::new);
                let new = info_set_key_value(cur, &k, &v);
                *cur = new;
            });
        }
    }
    extern "C" fn create_fake_client(name: *const u8) -> *mut c_void {
        hit(103);
        let n = fstr(name).unwrap_or_default();
        with_spawn_state(|st| {
            st.fake_client_seq = st.fake_client_seq.saturating_add(1);
            let p = st.alloc_edict();
            match p {
                Some(p) => {
                    let cmd = st.alloc_string(&n);
                    unsafe { (*p).v.classname = cmd; (*p).v.flags |= FL_CLIENT; }
                    p as *mut c_void
                }
                None => std::ptr::null_mut(),
            }
        })
    }
    extern "C" fn set_view(ent: *mut c_void, viewent: *mut c_void) { hit(92); let _ = (ent, viewent); }
    extern "C" fn fade_client_volume(ent: *mut c_void, fade_percent: c_int, fade_out_seconds: f32, fade_in_seconds: f32, hold_time: f32) {
        hit(101);
        let _ = (ent, fade_percent, fade_out_seconds, fade_in_seconds, hold_time);
    }
    extern "C" fn set_client_maxspeed(ent: *mut c_void, speed: f32) {
        hit(102);
        if ent.is_null() { return; }
        unsafe { (*(ent as *mut EdictFfi)).v.maxspeed = speed; }
    }
    /// `pfnRunPlayerMove` (eiface.h:208, слот 104): живой шаг фальш-клиента.
    /// Сигнатуры C: `void (*)(edict_t*, const float* viewangles, float fmove,
    /// float smove, float upmove, unsigned short buttons, byte impulse,
    /// byte msec)` — предыдущая локальная сигнатура (vecmove/cmd/spectate)
    /// не соответствовала DLL-вызову. Семантика: только FL_CLIENT/FAKECLIENT
    /// edict из пула; origin/velocity/basevelocity/view_ofs/oldbuttons/
    /// flags — как SV_SetupPMove/SV_FinishPMove (без client-слота sv_client_t:
    /// fakeclient-гейт здесь — флаг edict-а, timebase — SpawnState.time).
    /// Мир: BSP hull1 из `SpawnState.bsp_hulls`; без BSP — плоская нейтраль
    /// (шаг без трейса, как пустой мир в W2-B074 FlatHullWorld по умолчанию
    /// здесь недоступен — честный no-move кроме гравитации по полу z=0
    /// через hull0-точку, если hulls загружены).
    extern "C" fn run_player_move(
        ent: *mut c_void,
        viewangles: *const f32,
        forwardmove: f32,
        sidemove: f32,
        upmove: f32,
        buttons: u16,
        impulse: u8,
        msec: u8,
    ) {
        hit(104);
        if ent.is_null() {
            return;
        }
        let angles_in = read_vec3(viewangles);
        let moved = with_spawn_state(|st| {
            let e = unsafe { &mut *(ent as *mut EdictFfi) };
            // fakeclient-гейт C: только клиентские edict-ы двигаются.
            if e.v.flags & (FL_CLIENT | FL_FAKECLIENT) == 0 {
                return false;
            }
            if e.free != 0 {
                return false;
            }
            let Some(hulls) = st.bsp_hulls.as_ref() else {
                return false;
            };
            let ducked = buttons & (w2_b074::IN_DUCK as u16) != 0;
            let state = w2_b074::PlayerState {
                origin: e.v.origin,
                velocity: e.v.velocity,
                basevelocity: e.v.basevelocity,
                onground: e.v.flags & FL_ONGROUND != 0,
                ducked,
                usehull: if ducked { 3 } else { 1 },
                view_ofs: if ducked {
                    w2_b074::PLAYER_DUCK_VIEW_OFS
                } else if e.v.view_ofs == [0.0; 3] {
                    w2_b074::PLAYER_VIEW_OFS
                } else {
                    e.v.view_ofs
                },
            };
            let input = w2_b074::PlayerMoveInput {
                forwardmove,
                sidemove,
                upmove,
                buttons: buttons as u32,
                viewangles: angles_in,
                msec: msec as u16,
            };
            let mut cfg = w2_b074::PlayerStepConfig::default();
            if e.v.gravity.is_finite() && e.v.gravity > 0.0 {
                cfg.ent_gravity = e.v.gravity;
            }
            if e.v.friction.is_finite() && e.v.friction > 0.0 {
                cfg.friction = e.v.friction;
            }
            let world = w2_b074::BspHullWorld::new(
                hulls.hull1.clone(),
                w2_b074::PLAYER_HULL1_MINS,
                w2_b074::PLAYER_HULL1_MAXS,
                [0.0; 3],
            );
            let r = w2_b074::player_step(&state, &input, &world, &cfg);
            // FinishPMove-минимум: origin/velocity/basevelocity/view_ofs/
            // oldbuttons/flags(FL_ONGROUND/FL_DUCKING)+v_angle-fixangle.
            e.v.origin = r.origin;
            e.v.oldorigin = r.origin;
            e.v.velocity = r.velocity;
            e.v.basevelocity = [0.0; 3]; // player_step съел basevel импульсом (z свёрнут в vz)
            e.v.view_ofs = r.view_ofs;
            e.v.oldbuttons = buttons as c_int;
            e.v.button = buttons as c_int;
            e.v.impulse = impulse as c_int;
            if r.ducked {
                e.v.flags |= FL_DUCKING;
            } else {
                e.v.flags &= !FL_DUCKING;
            }
            if r.onground {
                e.v.flags |= FL_ONGROUND;
                e.v.groundentity = std::ptr::null_mut();
            } else {
                e.v.flags &= !FL_ONGROUND;
                e.v.groundentity = std::ptr::null_mut();
            }
            // v_angle/angles: C FinishPMove ставит angles из pmove.angles
            // (cmd.viewangles), v_angle — setup; здесь минимум — углы из cmd.
            if e.v.fixangle == 0 {
                e.v.v_angle = angles_in;
                e.v.angles = [
                    -angles_in[0] / 3.0,
                    angles_in[1],
                    angles_in[2],
                ];
            }
            st.run_player_move_calls = st.run_player_move_calls.saturating_add(1);
            true
        });
        let _ = moved;
    }
    extern "C" fn crosshair_angle(ent: *mut c_void) -> f32 { hit(94); let _ = ent; 0.0 }
    extern "C" fn static_decal(origin: *const f32, decal_index: c_int, entindex: c_int, level: c_int) {
        hit(111);
        let _ = (read_vec3(origin), decal_index, entindex, level);
    }
    extern "C" fn get_file_size(name: *const u8) -> c_int {
        hit(146);
        let n = fstr(name).unwrap_or_default();
        // FS нет: честный 0 (как отсутствующий файл)
        let _ = n;
        0
    }
    extern "C" fn is_career_match() -> c_int { hit(148); 0 }
    extern "C" fn is_map_valid(name: *const u8) -> c_int {
        hit(110);
        let _ = fstr(name).unwrap_or_default();
        1 // карта объявлена валидной хендшейком
    }
    extern "C" fn get_localized_string_length(s: *const u8) -> c_int {
        hit(149);
        fstr(s).map(|v| v.len() as c_int).unwrap_or(0)
    }
    extern "C" fn sequence_get(const_: c_int, sentence: *const u8) -> *const u8 {
        hit(144);
        let _ = const_;
        let _ = fstr(sentence).unwrap_or_default();
        static EMPTY: [u8; 1] = [0];
        EMPTY.as_ptr()
    }
    extern "C" fn sequence_pick_sentence(const_: c_int, sentence_group_name: *const u8, pickmethod: c_int, len: *mut c_int) -> *const u8 {
        hit(145);
        let _ = (const_, pickmethod);
        let _ = fstr(sentence_group_name).unwrap_or_default();
        if !len.is_null() { unsafe { *len = 0; } }
        static EMPTY: [u8; 1] = [0];
        EMPTY.as_ptr()
    }
    extern "C" fn get_approx_wave_play_len(sample: *const u8) -> f32 {
        hit(147);
        let _ = fstr(sample).unwrap_or_default();
        0.0
    }
    extern "C" fn get_bone_position(ent: *mut c_void, bone: c_int, out: *mut f32) {
        hit(77);
        let _ = (ent, bone);
        write_vec3(out, &[0.0, 0.0, 0.0]);
    }
    extern "C" fn animation_automove(ent: *mut c_void, fl_time: f32) { hit(76); let _ = (ent, fl_time); }
    extern "C" fn get_attachment(ent: *mut c_void, num: c_int, origin: *mut f32, angles: *mut f32) -> c_int {
        hit(85);
        let _ = (ent, num);
        write_vec3(origin, &[0.0, 0.0, 0.0]);
        write_vec3(angles, &[0.0, 0.0, 0.0]);
        0
    }
    extern "C" fn function_from_name(classname: *const u8) -> usize {
        hit(78);
        let _ = fstr(classname).unwrap_or_default();
        0
    }
    extern "C" fn name_for_function(fnptr: usize) -> *const u8 {
        hit(79);
        let _ = fnptr;
        static EMPTY: [u8; 1] = [0];
        EMPTY.as_ptr()
    }
    extern "C" fn cmd_args() -> *const u8 { hit(82); static E: [u8; 1] = [0]; E.as_ptr() }
    extern "C" fn cmd_argv(idx: c_int) -> *const u8 { hit(83); let _ = idx; static E: [u8; 1] = [0]; E.as_ptr() }
    extern "C" fn cmd_argc() -> c_int { hit(84); 0 }
    // eiface: void (*pfnForceUnmodified)(FORCE_TYPE nessunforce, float* mins,
    // float* maxs, char* szFilename) — forceType int (gdb: edi=2/3 из
    // ClientPrecache; float-чтение дало мусор-xmm0 и mins=0x2).
    extern "C" fn force_unmodified(force_type: c_int, mins: *const f32, maxs: *const f32, filename: *const u8) {
        hit(138);
        let _ = (force_type, read_vec3(mins), read_vec3(maxs), fstr(filename).unwrap_or_default());
    }
    extern "C" fn playback_event(flags: c_int, ent: *mut c_void, eventindex: c_int, delay: f32, args: *mut c_void) {
        hit(123);
        let _ = (flags, ent, eventindex, delay, args);
    }
    extern "C" fn build_sound_msg(ent: *mut c_void, channel: c_int, sample: *const u8, volume: f32, attenuation: f32, flags: c_int, pitch: c_int, msg_type: c_int, msg_count: c_int, data: *mut c_void) {
        hit(114);
        let _ = (ent, channel, fstr(sample).unwrap_or_default(), volume, attenuation, flags, pitch, msg_type, msg_count, data);
    }
    extern "C" fn get_current_player() -> *mut c_void { hit(130); std::ptr::null_mut() }
    extern "C" fn can_skip_player() -> c_int { hit(131); 0 }
    extern "C" fn delta_set_field(key: *const u8) { hit(127); let _ = fstr(key).unwrap_or_default(); }
    extern "C" fn delta_unset_field(key: *const u8) { hit(128); let _ = fstr(key).unwrap_or_default(); }
    extern "C" fn delta_add_encoder(name: *const u8, encfn: usize) -> c_int { hit(129); let _ = (fstr(name).unwrap_or_default(), encfn); 1 }
    extern "C" fn delta_find_field(key: *const u8) -> c_int { hit(132); let _ = fstr(key).unwrap_or_default(); -1 }
    extern "C" fn delta_set_field_by_index(idx: c_int) { hit(133); let _ = idx; }
    extern "C" fn delta_unset_field_by_index(idx: c_int) { hit(134); let _ = idx; }
    extern "C" fn set_group_mask(mask: c_int, idx: c_int) { hit(135); let _ = (mask, idx); }
    extern "C" fn create_instanced_baseline(ent: *mut c_void) { hit(136); let _ = ent; }
    extern "C" fn voice_get_client_listening(client: c_int, target: c_int) -> c_int { hit(141); let _ = (client, target); 0 }
    extern "C" fn voice_set_client_listening(client: c_int, target: c_int, listen: c_int) { hit(142); let _ = (client, target, listen); }
    extern "C" fn get_player_stats(ent: *mut c_void, out: *mut c_void) { hit(139); let _ = (ent, out); }
    extern "C" fn query_client_cvar_value(ent: *mut c_void, cvar_name: *const u8) {
        hit(155);
        let _ = (ent, fstr(cvar_name).unwrap_or_default());
    }
    extern "C" fn query_client_cvar_value2(ent: *mut c_void, cvar_name: *const u8, value: *mut u8) {
        hit(156);
        let _ = (ent, fstr(cvar_name).unwrap_or_default());
        if !value.is_null() { unsafe { *value = 0; } }
    }
    // ---- REMAINING audit: 8 слотов, бывших нейтральными стабами ----
    /// `pfnChangeLevel` (sv_game.c:1238): гейты C дословно
    /// (`!s1 || s1[0]<=' ' || background`, `next_time > realtime`,
    /// `spawncount == last`), затем очередь `changelevel …`.
    /// Интегратору: `next_time` ставится ДО проверки spawncount (C) —
    /// сохранено; `time` здесь — `host_realtime` SpawnState, а
    /// `spawncount` — настоящее поле `SpawnState::spawncount` (u32;
    /// инкремент — W2-B070 в начале `spawn_live_entities`).
    extern "C" fn change_level(s1: *const u8, s2: *const u8) {
        hit(6);
        let a = fstr(s1).unwrap_or_default();
        let b = fstr(s2).unwrap_or_default();
        with_spawn_state(|st| {
            if a.is_empty() || a.as_bytes()[0] <= b' ' || st.background { return; }
            if st.change_level_next_time > st.host_realtime { return; }
            st.change_level_next_time = st.host_realtime + 0.5;
            if st.spawncount as c_int == st.change_level_last_spawncount { return; }
            st.change_level_last_spawncount = st.spawncount as c_int;
            let cmd = if s2.is_null() || b.is_empty() {
                format!("changelevel {a}\n")
            } else {
                format!("changelevel {a} {b}\n")
            };
            st.server_commands.push(cmd);
        });
    }
    /// `pfnGetSpawnParms` (sv_game.c:1270) — obsolete, C = Host_Error.
    /// Здесь: счётчик+лог (не аборт): живой мир интегратора может решить
    /// fatal сам; спавн CS слот не дёргает.
    extern "C" fn get_spawn_parms(ent: *mut c_void) {
        hit(7);
        let idx = if ent.is_null() { -1 } else { with_spawn_state(|st| index_of_ptr(st, ent as *mut EdictFfi)) };
        with_spawn_state(|st| {
            st.get_spawn_parms_calls += 1;
            st.alert_log.push(format!("SV_GetSpawnParms: obsolete ent={idx}"));
        });
    }
    /// `pfnSaveSpawnParms` (sv_game.c:1282) — близнец выше.
    extern "C" fn save_spawn_parms(ent: *mut c_void) {
        hit(8);
        let idx = if ent.is_null() { -1 } else { with_spawn_state(|st| index_of_ptr(st, ent as *mut EdictFfi)) };
        with_spawn_state(|st| {
            st.save_spawn_parms_calls += 1;
            st.alert_log.push(format!("SV_SaveSpawnParms: obsolete ent={idx}"));
        });
    }
    /// `pfnMoveToOrigin` (sv_game.c:1305): валидации C
    /// (`SV_IsValidEdict`, `!pflGoal` → MsgDev warn + return), затем
    /// запись цели в журнал. Сама `SV_MoveToOrigin` (шаг/полёт) —
    /// физика движка, периметр интегратора (см. REMAINING в SUMMARY).
    extern "C" fn move_to_origin(ent: *mut c_void, goal: *const f32, dist: f32, move_type: c_int) {
        hit(11);
        if ent.is_null() || goal.is_null() {
            with_spawn_state(|st| st.alert_log.push("SV_MoveToOrigin: invalid entity/goal".to_string()));
            return;
        }
        let g = read_vec3(goal);
        let idx = with_spawn_state(|st| index_of_ptr(st, ent as *mut EdictFfi));
        let n = with_spawn_state(|st| st.edicts.len());
        if idx < 0 || idx as usize >= n {
            with_spawn_state(|st| st.alert_log.push(format!("SV_MoveToOrigin: invalid entity idx={idx}")));
            return;
        }
        with_spawn_state(|st| st.move_to_origin_log.push((idx, g, dist, move_type)));
    }
    /// `COM_LoadFileForMe` (common.c:278): `FS_LoadFile` по `vfs_files`,
    /// `malloc(len+1)`-копия с NUL (`*pLength = len`; пустое имя →
    /// `*pLength = 0`, NULL). `COM_FixSlashes` = нормализация `\` → `/`.
    extern "C" fn load_file_for_me(filename: *const u8, plength: *mut c_int) -> *mut u8 {
        hit(95);
        let name0 = fstr(filename).unwrap_or_default();
        if name0.is_empty() {
            if !plength.is_null() { unsafe { *plength = 0; } }
            return std::ptr::null_mut();
        }
        let key = name0.replace('\\', "/").to_ascii_lowercase();
        let data = with_spawn_state(|st| st.vfs_files.get(&key).cloned());
        match data {
            Some(mut bytes) => {
                let len = bytes.len() as c_int;
                if !plength.is_null() { unsafe { *plength = len; } }
                bytes.push(0);
                let boxed = bytes.into_boxed_slice();
                let total = boxed.len();
                let ptr = Box::leak(boxed).as_mut_ptr();
                let addr = ptr as usize;
                with_spawn_state(|st| st.load_file_allocs.push((addr, total)));
                ptr
            }
            None => {
                if !plength.is_null() { unsafe { *plength = 0; } }
                std::ptr::null_mut()
            }
        }
    }
    /// `COM_FreeFile` (common.c:352): `free(buffer)`. Освобождает только
    /// указатели, выданные `load_file_for_me` этого SpawnState
    /// (чужие/NULL — no-op, без UB).
    extern "C" fn free_file(buffer: *mut c_void) {
        hit(96);
        if buffer.is_null() { return; }
        let addr = buffer as usize;
        let len = with_spawn_state(|st| {
            let pos = st.load_file_allocs.iter().position(|(a, _)| *a == addr);
            pos.map(|p| st.load_file_allocs.swap_remove(p).1)
        });
        if let Some(len) = len {
            let sl = unsafe { std::slice::from_raw_parts_mut(buffer as *mut u8, len) };
            let _ = unsafe { Box::from_raw(sl) };
        }
    }
    /// `pfnEndSection` (sv_game.c:4451): `oem_end_credits` → Host_Credits
    /// (dedicated.c: пустой no-op там тоже — лог), иначе очередь
    /// `endgame "<section>"`. Сравнение C — `Q_stricmp`.
    extern "C" fn end_section(section: *const u8) {
        hit(97);
        let s = fstr(section).unwrap_or_default();
        with_spawn_state(|st| {
            if s.eq_ignore_ascii_case("oem_end_credits") {
                st.alert_log.push(format!("Host_Credits: section={s}"));
            } else {
                let cmd = format!("endgame \"{s}\"\n");
                st.end_section_log.push(cmd.clone());
                st.server_commands.push(cmd);
            }
        });
    }
    /// `COM_CompareFileTime` (common.c:482): `*iCompare = 0` сначала;
    /// оба файла есть по `vfs_times` (FS_FileTime) → `Host_CompareFileTime`
    /// (-1/0/1 по `<`/`>`), возврат 1; иначе 0. NULL/пустые → 0.
    extern "C" fn compare_file_time(f1: *const u8, f2: *const u8, icmp: *mut c_int) -> c_int {
        hit(98);
        if icmp.is_null() { return 0; }
        unsafe { *icmp = 0; }
        let a = fstr(f1).unwrap_or_default();
        let b = fstr(f2).unwrap_or_default();
        if f1.is_null() || f2.is_null() || a.is_empty() || b.is_empty() { return 0; }
        let ka = a.replace('\\', "/").to_ascii_lowercase();
        let kb = b.replace('\\', "/").to_ascii_lowercase();
        let (ta, tb) = with_spawn_state(|st| {
            (st.vfs_times.get(&ka).copied(), st.vfs_times.get(&kb).copied())
        });
        match (ta, tb) {
            (Some(x), Some(y)) => {
                unsafe { *icmp = if x < y { -1 } else if x > y { 1 } else { 0 }; }
                1
            }
            _ => 0,
        }
    }
    extern "C" fn register_tutor_message_shown(tutor_id: c_int) { hit(150); let _ = tutor_id; }
    extern "C" fn get_times_tutor_message_shown(tutor_id: c_int) -> c_int { hit(151); let _ = tutor_id; 0 }
    extern "C" fn process_tutor_message_decay_buffer(buffer: *mut u8, size: c_int) { hit(152); let _ = (buffer, size); }
    extern "C" fn construct_tutor_message_decay_buffer(buffer: *mut u8, size: c_int) { hit(153); let _ = (buffer, size); }
    extern "C" fn reset_tutor_message_decay_data() { hit(154); }
    extern "C" fn get_model_ptr(name: *const u8) -> *mut c_void {
        hit(74);
        let _ = fstr(name).unwrap_or_default();
        std::ptr::null_mut() // студийные модели вне периметра
    }

    // --- FFI-обёртки над «pure»-слотами build_enginefuncs (eiface.h) ---
    // Сами pure-тела в build_enginefuncs — Rust-ABI fn(&Vec3, &mut GlobalVars)
    // и т.п., засунутые адресом в C-таблицу: вызов из DLL даёт мусор в
    // лишних регистрах (gdb: make_vectors globals=0x86ae... в CBaseDoor::
    // Spawn->SetMovedir). Spawn-install заменяет их настоящими extern "C".
    fn read_vec3(p: *const f32) -> Vec3 {
        if p.is_null() { return [0.0, 0.0, 0.0]; }
        unsafe { [p.read_unaligned(), p.add(1).read_unaligned(), p.add(2).read_unaligned()] }
    }
    fn write_vec3(p: *mut f32, v: &Vec3) {
        if p.is_null() { return; }
        unsafe { p.write_unaligned(v[0]); p.add(1).write_unaligned(v[1]); p.add(2).write_unaligned(v[2]); }
    }
    extern "C" fn vec_to_yaw(v: *const f32) -> f32 {
        hit(9);
        let a = read_vec3(v);
        sv_vec_to_yaw(&a)
    }
    extern "C" fn vec_to_angles(input: *const f32, out: *mut f32) {
        hit(10);
        let a = read_vec3(input);
        write_vec3(out, &vector_angles(&a));
    }
    extern "C" fn change_yaw_c(ent: *mut c_void) {
        hit(12);
        if ent.is_null() { return; }
        let e = unsafe { &mut *(ent as *mut EdictFfi) };
        e.v.angles[YAW_IDX] = sv_angle_mod(e.v.ideal_yaw, e.v.angles[YAW_IDX], e.v.yaw_speed);
    }
    extern "C" fn change_pitch_c(ent: *mut c_void) {
        hit(13);
        if ent.is_null() { return; }
        let e = unsafe { &mut *(ent as *mut EdictFfi) };
        e.v.angles[PITCH_IDX] = sv_angle_mod(e.v.idealpitch, e.v.angles[PITCH_IDX], e.v.pitch_speed);
    }
    extern "C" fn make_vectors_c(angles: *const f32) {
        hit(19);
        let a = read_vec3(angles);
        let (forward, right, up) = angle_vectors(&a);
        with_spawn_state(|st| {
            if !st.globals.is_null() {
                let g = unsafe { &mut *st.globals };
                g.v_forward = forward;
                g.v_right = right;
                g.v_up = up;
            }
        });
    }
    extern "C" fn angle_vectors_c(angles: *const f32, forward: *mut f32, right: *mut f32, up: *mut f32) {
        hit(20);
        let a = read_vec3(angles);
        let (f, r, u) = angle_vectors(&a);
        write_vec3(forward, &f);
        write_vec3(right, &r);
        write_vec3(up, &u);
    }
    extern "C" fn crc32_init_c(pul_crc: *mut u32) {
        hit(86);
        if pul_crc.is_null() { return; }
        crc32_init(unsafe { &mut *pul_crc });
    }
    extern "C" fn crc32_process_buffer_c(pul_crc: *mut u32, buf: *const c_void, len: Ci) {
        hit(87);
        if pul_crc.is_null() || buf.is_null() || len <= 0 { return; }
        let data = unsafe { std::slice::from_raw_parts(buf as *const u8, len as usize) };
        crc32_process_buffer(unsafe { &mut *pul_crc }, data);
    }
    extern "C" fn crc32_process_byte_c(pul_crc: *mut u32, ch: u8) {
        hit(88);
        if pul_crc.is_null() { return; }
        crc32_process_byte(unsafe { &mut *pul_crc }, ch);
    }
    extern "C" fn crc32_final_c(pul_crc: u32) -> u32 {
        hit(89);
        crc32_final(pul_crc)
    }
    extern "C" fn info_key_value_c(buf: *mut u8, key: *mut u8) -> *mut u8 {
        hit(107);
        static EMPTY: [u8; 1] = [0];
        if buf.is_null() || key.is_null() { return EMPTY.as_ptr() as *mut u8; }
        let key_s = fstr(key as *const u8).unwrap_or_default();
        let cur = fstr(buf as *const u8).unwrap_or_default();
        // значение лежит в самом буфере сразу после "\key\"
        let needle = format!("\\{}\\", key_s);
        let bytes = cur.as_bytes();
        let mut i = 0usize;
        while i < bytes.len() {
            if i + needle.len() <= bytes.len() && &cur[i..i + needle.len()] == needle.as_str() {
                return unsafe { buf.add(i + needle.len()) };
            }
            i += 1;
        }
        EMPTY.as_ptr() as *mut u8
    }
    extern "C" fn set_key_value_c(buf: *mut u8, key: *mut u8, value: *mut u8) {
        hit(108);
        if buf.is_null() || key.is_null() { return; }
        let cur = fstr(buf as *const u8).unwrap_or_default();
        let k = fstr(key as *const u8).unwrap_or_default();
        let v = fstr(value as *const u8).unwrap_or_default();
        let new = info_set_key_value(&cur, &k, &v);
        write_cstr_inplace(buf, &new);
    }
    extern "C" fn info_remove_key_c(buf: *mut u8, key: *mut u8) {
        hit(118);
        if buf.is_null() || key.is_null() { return; }
        let cur = fstr(buf as *const u8).unwrap_or_default();
        let k = fstr(key as *const u8).unwrap_or_default();
        if let Some(new) = info_remove_key(&cur, &k) {
            write_cstr_inplace(buf, &new);
        }
    }
    fn write_cstr_inplace(buf: *mut u8, s: &str) {
        unsafe {
            let bytes = s.as_bytes();
            for (i, b) in bytes.iter().enumerate() { *buf.add(i) = *b; }
            *buf.add(bytes.len()) = 0;
        }
    }
    extern "C" fn check_parm_c(_parm: *mut u8, ppnext: *mut *mut u8) -> Ci {
        hit(157);
        // cmdline хоста в SpawnState нет: честный «не найдено» (0/NULL).
        if !ppnext.is_null() { unsafe { *ppnext = std::ptr::null_mut(); } }
        0
    }

    pub(super) fn install(table: &mut EngineFuncs) {
        let mut put = |idx: usize, addr: usize| { table.words[idx] = addr; };
        put(0, precache_model as *const () as usize);
        put(1, precache_sound as *const () as usize);
        put(2, set_model as *const () as usize);
        put(3, model_index as *const () as usize);
        put(4, model_frames as *const () as usize);
        put(5, set_size as *const () as usize);
        put(28, set_origin as *const () as usize);
        #[cfg(target_arch = "x86_64")]
        put(41, client_command_variadic as *const () as usize);
        #[cfg(not(target_arch = "x86_64"))]
        put(41, client_command as *const () as usize);
        put(56, cvar_register as *const () as usize);
        put(57, cvar_get_float as *const () as usize);
        put(58, cvar_get_string as *const () as usize);
        put(59, cvar_set_float as *const () as usize);
        put(60, cvar_set_string as *const () as usize);
        put(63, alloc_ent_private_data as *const () as usize);
        put(64, ent_private_data as *const () as usize);
        put(65, free_ent_private_data as *const () as usize);
        put(66, sz_from_index as *const () as usize);
        put(67, alloc_string as *const () as usize);
        put(68, get_vars_of_ent as *const () as usize);
        put(69, pentity_of_ent_offset as *const () as usize);
        put(70, ent_offset_of_pentity as *const () as usize);
        put(71, index_of_edict as *const () as usize);
        put(72, pentity_of_ent_index as *const () as usize);
        put(73, find_entity_by_vars as *const () as usize);
        put(90, random_long as *const () as usize);
        put(91, random_float as *const () as usize);
        put(93, time_fn as *const () as usize);
        put(99, get_game_dir as *const () as usize);
        put(100, cvar_register_variable as *const () as usize);
        put(105, number_of_entities as *const () as usize);
        put(106, get_info_key_buffer as *const () as usize);
        put(109, set_client_key_value as *const () as usize);
        put(112, precache_generic as *const () as usize);
        put(115, is_dedicated_server as *const () as usize);
        put(116, cvar_get_pointer as *const () as usize);
        put(119, get_physics_key_value as *const () as usize);
        put(120, set_physics_key_value as *const () as usize);
        put(121, get_physics_info_string as *const () as usize);
        put(122, precache_event as *const () as usize);
        put(137, cvar_direct_set as *const () as usize);
        put(39, server_command as *const () as usize);
        put(40, server_execute as *const () as usize);
        put(140, add_server_command as *const () as usize);
        // slot 106 уже поставлен spawn-телом (get_info_key_buffer) выше —
        // live-вариант ниже перезаписывает его адресом с client_info.
        // ---- ENGINEFUNCS LIVE (дополнительно к spawn-слотам) ----
        put(14, find_entity_by_string as *const () as usize);
        put(15, get_entity_illum as *const () as usize);
        put(16, find_entity_in_sphere as *const () as usize);
        put(17, find_client_in_pvs as *const () as usize);
        put(18, entities_in_pvs as *const () as usize);
        put(21, create_entity as *const () as usize);
        put(22, remove_entity as *const () as usize);
        put(23, create_named_entity as *const () as usize);
        put(24, make_static as *const () as usize);
        put(25, ent_is_on_floor as *const () as usize);
        put(26, drop_to_floor as *const () as usize);
        put(27, walk_move as *const () as usize);
        put(29, emit_sound as *const () as usize);
        put(30, emit_ambient_sound as *const () as usize);
        put(31, trace_line as *const () as usize);
        put(32, trace_toss as *const () as usize);
        put(33, trace_monster_hull as *const () as usize);
        put(34, trace_hull as *const () as usize);
        put(35, trace_model as *const () as usize);
        put(36, trace_texture as *const () as usize);
        put(37, trace_sphere as *const () as usize);
        put(38, get_aim_vector as *const () as usize);
        put(42, particle_effect as *const () as usize);
        put(43, light_style as *const () as usize);
        put(44, decal_index as *const () as usize);
        put(45, point_contents as *const () as usize);
        put(46, message_begin as *const () as usize);
        put(47, message_end as *const () as usize);
        put(48, write_byte as *const () as usize);
        put(49, write_char as *const () as usize);
        put(50, write_short as *const () as usize);
        put(51, write_long as *const () as usize);
        put(52, write_angle as *const () as usize);
        put(53, write_coord as *const () as usize);
        put(54, write_string as *const () as usize);
        put(55, write_entity as *const () as usize);
        #[cfg(target_arch = "x86_64")]
        put(61, alert_message_variadic as *const () as usize);
        #[cfg(not(target_arch = "x86_64"))]
        put(61, alert_message as *const () as usize);
        #[cfg(target_arch = "x86_64")]
        put(62, engine_fprintf_variadic as *const () as usize);
        #[cfg(not(target_arch = "x86_64"))]
        put(62, engine_fprintf as *const () as usize);
        put(74, get_model_ptr as *const () as usize);
        put(75, reg_user_msg as *const () as usize);
        put(76, animation_automove as *const () as usize);
        put(77, get_bone_position as *const () as usize);
        put(78, function_from_name as *const () as usize);
        put(79, name_for_function as *const () as usize);
        #[cfg(target_arch = "x86_64")]
        put(80, client_printf_variadic as *const () as usize);
        #[cfg(not(target_arch = "x86_64"))]
        put(80, client_printf as *const () as usize);
        #[cfg(target_arch = "x86_64")]
        put(81, server_print_variadic as *const () as usize);
        #[cfg(not(target_arch = "x86_64"))]
        put(81, server_print as *const () as usize);
        put(82, cmd_args as *const () as usize);
        put(83, cmd_argv as *const () as usize);
        put(84, cmd_argc as *const () as usize);
        put(85, get_attachment as *const () as usize);
        put(92, set_view as *const () as usize);
        put(94, crosshair_angle as *const () as usize);
        put(101, fade_client_volume as *const () as usize);
        put(102, set_client_maxspeed as *const () as usize);
        put(103, create_fake_client as *const () as usize);
        put(104, run_player_move as *const () as usize);
        put(106, get_info_key_buffer_live as *const () as usize);
        put(109, set_client_key_value as *const () as usize);
        put(110, is_map_valid as *const () as usize);
        put(111, static_decal as *const () as usize);
        put(113, get_player_user_id as *const () as usize);
        put(114, build_sound_msg as *const () as usize);
        put(117, get_player_won_id as *const () as usize);
        put(123, playback_event as *const () as usize);
        put(124, set_fat_pvs as *const () as usize);
        put(125, set_fat_pas as *const () as usize);
        put(126, check_visibility as *const () as usize);
        put(127, delta_set_field as *const () as usize);
        put(128, delta_unset_field as *const () as usize);
        put(129, delta_add_encoder as *const () as usize);
        put(130, get_current_player as *const () as usize);
        put(131, can_skip_player as *const () as usize);
        put(132, delta_find_field as *const () as usize);
        put(133, delta_set_field_by_index as *const () as usize);
        put(134, delta_unset_field_by_index as *const () as usize);
        put(135, set_group_mask as *const () as usize);
        put(136, create_instanced_baseline as *const () as usize);
        put(138, force_unmodified as *const () as usize);
        put(139, get_player_stats as *const () as usize);
        put(141, voice_get_client_listening as *const () as usize);
        put(142, voice_set_client_listening as *const () as usize);
        put(143, get_player_auth_id as *const () as usize);
        put(144, sequence_get as *const () as usize);
        put(145, sequence_pick_sentence as *const () as usize);
        put(146, get_file_size as *const () as usize);
        put(147, get_approx_wave_play_len as *const () as usize);
        put(148, is_career_match as *const () as usize);
        put(149, get_localized_string_length as *const () as usize);
        put(150, register_tutor_message_shown as *const () as usize);
        put(151, get_times_tutor_message_shown as *const () as usize);
        put(152, process_tutor_message_decay_buffer as *const () as usize);
        put(153, construct_tutor_message_decay_buffer as *const () as usize);
        put(154, reset_tutor_message_decay_data as *const () as usize);
        put(155, query_client_cvar_value as *const () as usize);
        put(156, query_client_cvar_value2 as *const () as usize);
        // REMAINING audit: живые тела вместо нейтральных стабов handshake.
        put(6, change_level as *const () as usize);
        put(7, get_spawn_parms as *const () as usize);
        put(8, save_spawn_parms as *const () as usize);
        put(11, move_to_origin as *const () as usize);
        put(95, load_file_for_me as *const () as usize);
        put(96, free_file as *const () as usize);
        put(97, end_section as *const () as usize);
        put(98, compare_file_time as *const () as usize);
        // pure-слоты build_enginefuncs: Rust-ABI тела несовместимы с FFI
        // (см. make_vectors_c) — spawn-install заменяет их C-обёртками.
        put(9, vec_to_yaw as *const () as usize);
        put(10, vec_to_angles as *const () as usize);
        put(12, change_yaw_c as *const () as usize);
        put(13, change_pitch_c as *const () as usize);
        put(19, make_vectors_c as *const () as usize);
        put(20, angle_vectors_c as *const () as usize);
        put(86, crc32_init_c as *const () as usize);
        put(87, crc32_process_buffer_c as *const () as usize);
        put(88, crc32_process_byte_c as *const () as usize);
        put(89, crc32_final_c as *const () as usize);
        put(107, info_key_value_c as *const () as usize);
        put(108, set_key_value_c as *const () as usize);
        put(118, info_remove_key_c as *const () as usize);
        put(157, check_parm_c as *const () as usize);
    }
}

static INFO_KEY_BUF: std::sync::Mutex<[u8; 1024]> = std::sync::Mutex::new([0; 1024]);

/// Патч spawn-фазных слотов таблицы `GameDllHandshake.enginefuncs` typed
/// телами поверх `state` (остальные слоты — нейтральные стабы handshake).
/// Вызывать ПОСЛЕ `handshake_game_dll` и ПЕРЕД первым per-class spawn /
/// `pfnSpawn`. Идемпотентно; «pure»-слоты `build_enginefuncs()` при этом
/// заменяются extern "C" обёртками (их Rust-ABI тела из DLL невалидны).
/// `state` обязан жить весь spawn; для следующего
/// `spawn_entities` вызовите снова с тем же или новым состоянием.
pub fn install_spawn_enginefuncs(table: &mut EngineFuncs, state: *mut SpawnState) {
    install_spawn_enginefuncs_with_dll_copy(table, state, 0);
}

/// Как [`install_spawn_enginefuncs`], но дополнительно патчит **частную
/// копию** enginefuncs внутри DLL (ReGameDLL: `memcpy(g_engfuncs, table,
/// 0x4f0)` в GiveFnptrsToDll — патч только host-таблицы DLL не видит).
/// `dll_copy` — адрес DLL-`g_engfuncs` (symbol, из `w3_b081::dlsym_native`);
/// 0 = не патчить копию (только host-таблицу).
pub fn install_spawn_enginefuncs_with_dll_copy(table: &mut EngineFuncs, state: *mut SpawnState, dll_copy: usize) {
    SPAWN_STATE_RAW.with(|c| c.set(state));
    spawn_bodies::install(table);
    if dll_copy != 0 {
        let copy = unsafe { &mut *(dll_copy as *mut EngineFuncs) };
        spawn_bodies::install(copy);
    }
}

/// ENGINEFUNCS LIVE: alias на [`install_spawn_enginefuncs_with_dll_copy`]
/// (тот же набор тел: spawn + лог/сообщения/трейсы/поиск поверх
/// `SpawnState`). Вызывать перед `pfnServerActivate`/`pfnClientConnect`/
/// `PlayerPreThink` — телa живут на thread-local `SpawnState`.
/// REMAINING audit: слоты 6/7/8/11/95/96/97/98 теперь живые тела поверх
/// `SpawnState` (changelevel-гейт, spawn-parms счётчики, MoveToOrigin
/// журнал, VFS `vfs_files`/`vfs_times`, EndSection) — заполняются
/// интегратором до спавна. Нейтральных стабов handshake не осталось.
pub fn install_live_enginefuncs(table: &mut EngineFuncs, state: *mut SpawnState) {
    install_spawn_enginefuncs(table, state);
}

/// ENGINEFUNCS LIVE с патчем DLL-копии `g_engfuncs`.
pub fn install_live_enginefuncs_with_dll_copy(table: &mut EngineFuncs, state: *mut SpawnState, dll_copy: usize) {
    install_spawn_enginefuncs_with_dll_copy(table, state, dll_copy);
}

/// Сброс счётчиков STUB_HITS перед spawn-фазой (для аудита хитов на spawn).
pub fn reset_stub_hits() {
    let _ = take_stub_hits();
}

/// Снапшот STUB_HITS (index -> hits) после spawn-фазы.
pub fn stub_hits_snapshot() -> [u32; ENGINEFUNCS_COUNT] {
    STUB_HITS.with(|h| *h.borrow())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    struct MockHost {
        linked: Vec<(c_int, bool)>,
        trace: TraceRec,
        step_ret: c_int,
        step_calls: Vec<(Vec3, bool)>,
        test_calls: Vec<(Vec3, bool)>,
    }

    impl MockHost {
        fn new() -> Self {
            MockHost { linked: Vec::new(), trace: TraceRec::default(), step_ret: 7, step_calls: Vec::new(), test_calls: Vec::new() }
        }
    }

    impl ServerHostHooks for MockHost {
        fn link_edict(&mut self, index: c_int, touch_links: bool) {
            self.linked.push((index, touch_links));
        }
        fn move_trace(&mut self, _v1: &Vec3, _mins: &Vec3, _maxs: &Vec3, _v2: &Vec3, _mt: c_int, _skip: c_int) -> TraceRec {
            self.trace
        }
        fn move_step(&mut self, _idx: c_int, mv: &Vec3, real: bool) -> c_int {
            self.step_calls.push((*mv, real));
            self.step_ret
        }
        fn move_test(&mut self, _idx: c_int, mv: &Vec3, real: bool) -> c_int {
            self.test_calls.push((*mv, real));
            9
        }
        fn model_index(&mut self, name: &str) -> c_int {
            if name == "models/x.mdl" { 3 } else { 0 }
        }
        fn model_precache_name(&self, index: c_int) -> String {
            if index == 3 { "models/x.mdl".to_string() } else { String::new() }
        }
        fn alloc_string(&mut self, _value: &str) -> StringT {
            42
        }
        fn model_bounds(&self, _index: c_int) -> (Vec3, Vec3) {
            ([-16.0, -16.0, -36.0], [16.0, 16.0, 36.0])
        }
    }

    #[test]
    fn noop_host_defaults_are_neutral() {
        let mut h = NoopServerHostHooks;
        h.dev_log(D_INFO, "x");
        h.host_error("boom");
        h.register_model("m", 1);
        h.link_edict(1, false);
        h.unlink_edict(1);
        h.move_to_origin(1, &[0.0; 3], 1.0, 0);
        h.set_light_style(0, "a", 0.0);
        assert_eq!(h.model_index("x"), 0);
        assert_eq!(h.sound_index("x"), 0);
        assert_eq!(h.generic_index("x"), 0);
        assert_eq!(h.event_index("x"), 0);
        assert_eq!(h.model_frames(1), 0);
        assert_eq!(h.model_type(1), 0);
        assert_eq!(h.light_for_entity(1), 0);
        assert_eq!(h.point_contents(&[0.0; 3]), CONTENTS_NONE);
        assert_eq!(h.move_step(1, &[1.0, 0.0, 0.0], true), 0);
        assert_eq!(h.move_test(1, &[1.0, 0.0, 0.0], true), 0);
        assert_eq!(h.check_bottom(1, MOVE_NORMAL), 0);
        assert_eq!(h.time_now(), 0.0);
        assert!(!h.is_dedicated());
        assert_eq!(h.cvar_float("x"), 0.0);
        assert_eq!(h.cvar_string("x"), "");
        assert_eq!(h.file_size("nope"), 0);
        assert_eq!(h.client_slot_from_edict(1, true), None);
        assert_eq!(h.alloc_string("x"), 0);
        assert_eq!(h.get_string(5), "");
        assert_eq!(h.model_precache_name(1), "");
        assert_eq!(h.model_bounds(1), ([0.0; 3], [0.0; 3]));
        assert_eq!(h.trace_texture(0, &[0.0; 3], &[1.0, 0.0, 0.0]), "");
        let tr = h.move_trace(&[0.0; 3], &[0.0; 3], &[0.0; 3], &[5.0, 6.0, 7.0], MOVE_NORMAL, -1);
        assert_eq!(tr.fraction, 1.0);
        assert_eq!(tr.endpos, [5.0, 6.0, 7.0]);
        assert_eq!(h.move_toss(1, 0).fraction, 1.0);
    }

    #[test]
    fn crc32_standard_check_value() {
        assert_eq!(crc32_buffer(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32_buffer(b""), 0);
        let mut crc = 0;
        crc32_init(&mut crc);
        crc32_process_byte(&mut crc, b'1');
        crc32_process_buffer(&mut crc, b"23456789");
        assert_eq!(crc32_final(crc), 0xCBF4_3926);
    }

    #[test]
    fn info_string_helpers() {
        let s = r"\name\bob\model\gordon\rate\5000";
        assert_eq!(info_value_for_key(s, "name"), "bob");
        assert_eq!(info_value_for_key(s, "model"), "gordon");
        assert_eq!(info_value_for_key(s, "Name"), ""); // strcmp в C
        assert_eq!(info_value_for_key(s, "missing"), "");
        assert_eq!(info_value_for_key("", "name"), "");
        assert_eq!(info_remove_key(s, "model"), Some(r"\name\bob\rate\5000".to_string()));
        assert_eq!(info_remove_key(s, "nope"), None);
        assert_eq!(info_remove_key(s, r"a\b"), None);
        assert_eq!(info_set_key_value(s, "rate", "7000"), r"\name\bob\model\gordon\rate\7000");
        assert_eq!(info_set_key_value(s, "newkey", "v"), r"\name\bob\model\gordon\rate\5000\newkey\v");
        assert_eq!(info_set_key_value(s, "rate", ""), r"\name\bob\model\gordon");
        assert_eq!(info_set_key_value(s, "bad;key", "v"), s);
        assert_eq!(info_set_key_value(s, r"bad\key", "v"), s);
        assert_eq!(info_set_key_value(s, "k", r"bad\value"), s);
        let long_key = "k".repeat(64);
        assert_eq!(info_set_key_value(s, &long_key, "v"), s);
    }

    #[test]
    fn check_parm_positions() {
        let argv = ["prog", "-dev", "mapname", "-x"];
        assert_eq!(sys_check_parm(&argv, "-DEV"), 1);
        assert_eq!(sys_check_parm(&argv, "-absent"), 0);
        assert_eq!(sys_check_parm(&argv, "prog"), 0); // argv[0] пропускается
        assert_eq!(check_parm(&argv, "-dev"), (1, Some("mapname".to_string())));
        assert_eq!(check_parm(&argv, "-x"), (3, None)); // последний: следующего нет
        assert_eq!(check_parm(&argv, "-absent"), (0, None));
    }

    #[test]
    fn change_yaw_pitch_and_make_vectors() {
        let mut v = EntVars::default();
        v.ideal_yaw = 90.0;
        v.yaw_speed = 10.0;
        change_yaw(&mut v);
        assert!((v.angles[YAW_IDX] - 10.0).abs() < 0.01, "yaw {}", v.angles[YAW_IDX]); // квант anglemod 360/65536
        v.idealpitch = -90.0;
        v.pitch_speed = 30.0;
        v.angles[PITCH_IDX] = 0.0;
        change_pitch(&mut v);
        assert!((v.angles[PITCH_IDX] - 330.0).abs() < 0.01, "pitch {}", v.angles[PITCH_IDX]); // anglemod(-30)=330

        let mut g = GlobalVars::default();
        make_vectors(&[0.0; 3], &mut g);
        assert_eq!(g.v_forward, [1.0, 0.0, 0.0]);
        assert_eq!(g.v_right, [0.0, -1.0, 0.0]);
        assert_eq!(g.v_up, [0.0, 0.0, 1.0]);
    }

    #[test]
    fn set_min_max_size_and_model_index_search() {
        let mut ent = Edict::default();
        assert!(set_min_max_size(&mut ent, &[-1.0, -2.0, -3.0], &[4.0, 5.0, 6.0]));
        assert_eq!(ent.v.size, [5.0, 7.0, 9.0]);
        assert!(!set_min_max_size(&mut ent, &[10.0, 0.0, 0.0], &[4.0, 5.0, 6.0])); // backwards
        assert_eq!(ent.v.mins, [-1.0, -2.0, -3.0]); // без изменений

        let precache = vec![String::new(), "world".to_string(), "models/a.mdl".to_string(), String::new(), "late".to_string()];
        assert_eq!(model_index_from_precache(&precache, "MODELS/A.MDL"), 2);
        assert_eq!(model_index_from_precache(&precache, ""), 0);
        assert_eq!(model_index_from_precache(&precache, "late"), 0); // стоп на пустом слоте
        assert_eq!(model_index_from_precache(&precache, "nope"), 0);
    }

    #[test]
    fn dispatch_set_model_set_size_set_origin() {
        let mut host = MockHost::new();
        let mut ent = Edict::default();
        pfn_set_model(&mut host, &mut ent, 5, "models/x.mdl");
        assert_eq!(ent.v.modelindex, 3);
        assert_eq!(ent.v.model, 42);
        assert_eq!(ent.v.mins, [-16.0, -16.0, -36.0]);
        assert_eq!(ent.v.size, [32.0, 32.0, 72.0]);
        assert_eq!(host.linked, vec![(5, false)]);

        pfn_set_model(&mut host, &mut ent, 5, ""); // ранний выход
        pfn_set_model(&mut host, &mut ent, 5, " unknown.mdl"); // m[0] <= ' '
        assert_eq!(host.linked.len(), 1);

        pfn_set_size(&mut host, &mut ent, 5, &[0.0; 3], &[1.0, 2.0, 3.0]);
        assert_eq!(ent.v.size, [1.0, 2.0, 3.0]);
        pfn_set_origin(&mut host, &mut ent, 5, &[9.0, 8.0, 7.0]);
        assert_eq!(ent.v.origin, [9.0, 8.0, 7.0]);
        assert_eq!(host.linked.len(), 3);
    }

    #[test]
    fn dispatch_drop_and_walk_and_floor() {
        let mut host = MockHost::new();
        host.trace = TraceRec { fraction: 0.5, endpos: [0.0, 0.0, -10.0], ..Default::default() };
        let mut ent = Edict::default();
        assert_eq!(pfn_drop_to_floor(&mut host, &mut ent, 2), 1);
        assert_eq!(ent.v.origin, [0.0, 0.0, -10.0]);
        assert!(ent.v.flags & FL_ONGROUND != 0);
        assert_eq!(host.linked, vec![(2, false)]);

        host.trace.allsolid = true;
        let mut ent2 = Edict::default();
        assert_eq!(pfn_drop_to_floor(&mut host, &mut ent2, 2), -1);

        let mut noop = NoopServerHostHooks; // fraction=1.0
        let mut ent3 = Edict::default();
        assert_eq!(pfn_drop_to_floor(&mut noop, &mut ent3, 2), 0);
        assert_eq!(pfn_ent_is_on_floor(&mut noop, 2), 0);

        // walk: без флагов — 0 и без вызовов хоста
        let still = Edict::default();
        assert_eq!(pfn_walk_move(&mut host, &still, 2, 0.0, 10.0, WALKMOVE_NORMAL), 0);
        assert!(host.step_calls.is_empty());
        let mut fly = Edict::default();
        fly.v.flags = FL_FLY;
        assert_eq!(pfn_walk_move(&mut host, &fly, 2, 0.0, 10.0, WALKMOVE_NORMAL), 7);
        assert_eq!(host.step_calls, vec![([10.0, 0.0, 0.0], true)]);
        assert_eq!(pfn_walk_move(&mut host, &fly, 2, 90.0, 10.0, WALKMOVE_WORLDONLY), 9);
        assert!((host.test_calls[0].0[1] - 10.0).abs() < 1e-4);
        assert_eq!(pfn_walk_move(&mut host, &fly, 2, 0.0, 10.0, WALKMOVE_CHECKONLY), 7);
        assert_eq!(host.step_calls.last().unwrap().1, false);
        assert_eq!(pfn_walk_move(&mut host, &fly, 2, 0.0, 10.0, 99), 0);
    }

    #[test]
    fn trace_conversions() {
        let tr = TraceRec {
            allsolid: true, startsolid: false, inopen: true, inwater: false,
            fraction: 0.25, endpos: [1.0, 2.0, 3.0],
            plane: Plane { normal: [0.0, 0.0, 1.0], dist: 4.5 },
            ent_index: 7, hitgroup: 2,
        };
        let r = trace_to_result(&tr);
        assert_eq!(r.f_all_solid, 1);
        assert_eq!(r.f_start_solid, 0);
        assert_eq!(r.f_in_open, 1);
        assert_eq!(r.fl_fraction, 0.25);
        assert_eq!(r.vec_end_pos, [1.0, 2.0, 3.0]);
        assert_eq!(r.hit_index, 7);
        assert_eq!(r.i_hitgroup, 2);

        let mut g = GlobalVars { trace_flags: 99, ..Default::default() };
        copy_trace_to_global(&tr, &mut g);
        assert_eq!(g.trace_flags, 0);
        assert_eq!(g.trace_allsolid, 1.0);
        assert_eq!(g.trace_plane_dist, 4.5);
        assert_eq!(g.trace_ent_index, 7);
        assert_eq!(g.trace_hitgroup, 2);
    }

    #[test]
    fn spawn_phase_layout_and_install() {
        // byte-faithful offsets (progdefs.h, проверено компиляцией C-версии
        // /tmp/opencode/off.c: entvars size=720 classname=0 origin=8 angles=80
        // modelindex=180 model=184 movetype=264 solid=268 spawnflags=440
        // flags=444 team=452 target=480 pContainingEntity=544; edict v@144)
        assert_eq!(core::mem::size_of::<EntVarsFfi>(), 720);
        assert_eq!(core::mem::offset_of!(EntVarsFfi, classname), 0);
        assert_eq!(core::mem::offset_of!(EntVarsFfi, origin), 8);
        assert_eq!(core::mem::offset_of!(EntVarsFfi, angles), 80);
        assert_eq!(core::mem::offset_of!(EntVarsFfi, modelindex), 180);
        assert_eq!(core::mem::offset_of!(EntVarsFfi, model), 184);
        assert_eq!(core::mem::offset_of!(EntVarsFfi, movetype), 264);
        assert_eq!(core::mem::offset_of!(EntVarsFfi, solid), 268);
        assert_eq!(core::mem::offset_of!(EntVarsFfi, spawnflags), 440);
        assert_eq!(core::mem::offset_of!(EntVarsFfi, flags), 444);
        assert_eq!(core::mem::offset_of!(EntVarsFfi, team), 452);
        assert_eq!(core::mem::offset_of!(EntVarsFfi, target), 480);
        assert_eq!(core::mem::offset_of!(EntVarsFfi, p_containing_entity), 544);
        assert_eq!(core::mem::offset_of!(EdictFfi, v), 144);
        assert_eq!(core::mem::size_of::<EdictFfi>(), 864);
        assert_eq!(core::mem::size_of::<KeyValueDataFfi>(), 32);

        // SpawnState: edict pool stable + install patches only spawn slots.
        let mut st = SpawnState::new(8, 4);
        assert_eq!(st.precache_model("models/w.mdl"), 1);
        assert_eq!(st.precache_model("MODELS/W.MDL"), 1);
        let mut hs_table = stub_enginefuncs_table();
        let before = hs_table.words;
        install_spawn_enginefuncs(&mut hs_table, &mut st);
        for i in 0..ENGINEFUNCS_COUNT {
            if [9usize, 10, 12, 13, 19, 20, 86, 87, 88, 89, 107, 108, 118, 157].contains(&i) {
                // pure-тела build_enginefuncs — Rust-ABI, из DLL их зовут
                // по C-конвенции: install обязан заменить их C-обёртками.
                assert_ne!(hs_table.words[i], before[i], "pure slot {i} must be FFI-wrapped by install");
            }
        }
        assert_ne!(hs_table.words[0], before[0]);
        assert_ne!(hs_table.words[39], before[39], "pfnServerCommand must be patched (records)");
        assert_ne!(hs_table.words[40], before[40], "pfnServerExecute must be patched");
    }

    #[test]
    fn remaining_audit_slots_live_on_spawn_state() {
        let mut st = SpawnState::new(64, 4);
        st.vfs_files.insert("gfx/logo.txt".to_string(), b"hello".to_vec());
        st.vfs_times.insert("a.txt".to_string(), 100);
        st.vfs_times.insert("b.txt".to_string(), 200);
        let mut table = stub_enginefuncs_table();
        let before = table.words;
        install_spawn_enginefuncs(&mut table, &mut st);
        for i in [6usize, 7, 8, 11, 95, 96, 97, 98] {
            assert_ne!(table.words[i], before[i], "slot {i} must be a live body, not the handshake stub");
        }
        let ptr = st.edicts.as_ptr() as *mut c_void;
        let goal: [f32; 3] = [10.0, 20.0, 30.0];
        let mut len: c_int = -1;
        let call = |idx: usize, a: usize, b: usize, c: usize| -> usize {
            let f: usize = table.words[idx];
            let g: unsafe extern "C" fn(usize, usize, usize) -> usize = unsafe { std::mem::transmute(f) };
            unsafe { g(a, b, c) }
        };
        // pfnLoadFileForMe: VFS hit (len + NUL-копия), затем FreeFile.
        let p = call(95, b"GFX/LOGO.TXT\0".as_ptr() as usize, &mut len as *mut _ as usize, 0);
        assert!(p != 0 && len == 5);
        let bytes = unsafe { std::slice::from_raw_parts(p as *const u8, 6) };
        assert_eq!(bytes, b"hello\0");
        let freef: unsafe extern "C" fn(usize) = unsafe { std::mem::transmute(table.words[96]) };
        unsafe { freef(p) };
        assert!(st.load_file_allocs.is_empty());
        // miss: NULL + len 0.
        let p2 = call(95, b"nope.txt\0".as_ptr() as usize, &mut len as *mut _ as usize, 0);
        assert_eq!(p2, 0);
        assert_eq!(len, 0);
        // COM_CompareFileTime: a(100) < b(200) → -1, возврат 1.
        let mut icmp: c_int = 99;
        let cf: unsafe extern "C" fn(*const u8, *const u8, *mut c_int) -> c_int =
            unsafe { std::mem::transmute(table.words[98]) };
        assert_eq!(unsafe { cf(b"a.txt\0".as_ptr(), b"b.txt\0".as_ptr(), &mut icmp) }, 1);
        assert_eq!(icmp, -1);
        assert_eq!(unsafe { cf(b"a.txt\0".as_ptr(), b"a.txt\0".as_ptr(), &mut icmp) }, 1);
        assert_eq!(icmp, 0);
        assert_eq!(unsafe { cf(b"a.txt\0".as_ptr(), b"missing.txt\0".as_ptr(), &mut icmp) }, 0);
        assert_eq!(icmp, 0);
        // pfnChangeLevel: первый вызов кладёт команду; второй подряд —
        // гейт next_time (realtime не сдвинулся) → без дублирования.
        // Гейт spawncount: до любого спавна spawncount==last==0 — вызов
        // обязан молчать; инкремент открывает гейт (см. тест гейта
        // `variadic_and_server_execute_spawncount_gate`).
        let cl: unsafe extern "C" fn(*const u8, *const u8) =
            unsafe { std::mem::transmute(table.words[6]) };
        unsafe { cl(b"newmap\0".as_ptr(), b"start\0".as_ptr()) };
        assert!(!st.server_commands.iter().any(|c| c == "changelevel newmap start\n"),
            "spawncount==last (0) обязан глушить pfnChangeLevel");
        st.bump_spawncount();
        st.host_realtime = st.change_level_next_time;
        unsafe { cl(b"newmap\0".as_ptr(), b"start\0".as_ptr()) };
        assert!(st.server_commands.iter().any(|c| c == "changelevel newmap start\n"));
        let n_cmds = st.server_commands.len();
        unsafe { cl(b"newmap2\0".as_ptr(), std::ptr::null()) };
        assert_eq!(st.server_commands.len(), n_cmds);
        // pfnMoveToOrigin: валидный ent → журнал; NULL goal → лог, без журнала.
        let mto: unsafe extern "C" fn(*mut c_void, *const f32, f32, c_int) =
            unsafe { std::mem::transmute(table.words[11]) };
        unsafe { mto(ptr, goal.as_ptr(), 100.0, 1) };
        assert_eq!(st.move_to_origin_log, vec![(0, goal, 100.0f32, 1)]);
        unsafe { mto(ptr, std::ptr::null(), 1.0, 1) };
        assert_eq!(st.move_to_origin_log.len(), 1);
        // pfnGetSpawnParms/SaveSpawnParms: счётчики вместо Host_Error.
        let gp: unsafe extern "C" fn(*mut c_void) =
            unsafe { std::mem::transmute(table.words[7]) };
        unsafe { gp(ptr) };
        assert_eq!(st.get_spawn_parms_calls, 1);
        let sp: unsafe extern "C" fn(*mut c_void) =
            unsafe { std::mem::transmute(table.words[8]) };
        unsafe { sp(ptr) };
        assert_eq!(st.save_spawn_parms_calls, 1);
        // pfnEndSection: обычная секция → очередь endgame.
        let es: unsafe extern "C" fn(*const u8) =
            unsafe { std::mem::transmute(table.words[97]) };
        unsafe { es(b"trainstation1\0".as_ptr()) };
        assert_eq!(st.end_section_log, vec!["endgame \"trainstation1\"\n".to_string()]);
    }

    #[test]
    fn spawn_string_pool_is_byte_offset_into_base() {
        // C: string_t = байт-оффсет от pStringBase (SV_AllocString:3219,
        // SV_GetString:3275). Регрессия: ординальные индексы + NULL-база
        // давали STRING(79)=0x4f и краш в CLadder::Spawn->SET_MODEL.
        let mut st = SpawnState::new(8, 4);
        assert_eq!(st.alloc_string(""), 0);
        assert!(!st.string_at(0).is_null(), "STRING(0) must be base+0 (empty), not NULL");
        let a = st.alloc_string("worldspawn");
        assert_eq!(a, 1, "первая строка пишется с офсфета 1 (plast=base+1)");
        assert_eq!(a as usize, st.string_at(a) as usize - st.string_base() as usize);
        assert_eq!(st.cstr_of(a), "worldspawn");
        assert_eq!(st.alloc_string("worldspawn"), a, "dedupe: тот же офсфет");
        let b = st.alloc_string("info_player_start");
        assert_eq!(b, a + "worldspawn".len() as c_int + 1, "офсфет второй строки = конец первой + NUL");
        assert_eq!(st.cstr_of(b), "info_player_start");
        // CGlobalVars.p_string_base по офсфету 160 (max_entities 156 + 4 pad)
        let g = CGlobalVars::default();
        let base = &g as *const CGlobalVars as usize;
        assert_eq!(std::ptr::addr_of!(g.p_string_base) as *const _ as usize - base, 160);
    }

    #[test]
    fn enginefuncs_table_shape_and_build() {
        assert_eq!(ENGINEFUNCS_COUNT, 158);
        assert_eq!(ENGINEFUNCS_NAMES.len(), 158);
        assert_eq!(ENGINEFUNCS_NAMES[0], "pfnPrecacheModel");
        assert_eq!(ENGINEFUNCS_NAMES[157], "CheckParm");
        let unique: HashSet<&str> = ENGINEFUNCS_NAMES.iter().copied().collect();
        assert_eq!(unique.len(), 158);
        assert_eq!(EngineFuncs::index_of_name("pfnCheckVisibility"), Some(126));
        assert_eq!(EngineFuncs::index_of_name("nope"), None);

        let zeroed = EngineFuncs::ZEROED;
        assert_eq!(zeroed.filled_count(), 0);
        assert_eq!(zeroed.word(0), Some(0));
        assert_eq!(zeroed.word(158), None);
        assert_eq!(zeroed.slot_by_name("CheckParm"), Some(0));
        assert_eq!(zeroed.slot_by_name("nope"), None);

        let table = build_enginefuncs();
        assert_eq!(table.filled_count(), 14);
        assert_eq!(table.unfilled_names().len(), 144);
        assert_eq!(table.slot_by_name("pfnVecToYaw"), Some(sv_vec_to_yaw as *const () as usize));
        assert_eq!(table.slot_by_name("pfnCRC32_Final"), Some(crc32_final as *const () as usize));
        assert_eq!(table.slot_by_name("pfnPrecacheModel"), Some(0)); // host-bound
        assert!(table.unfilled_names().contains(&"pfnPrecacheModel"));
        assert!(table.unfilled_names().contains(&"pfnTraceLine"));
        assert!(!table.unfilled_names().contains(&"CheckParm"));

        let mut t = EngineFuncs::ZEROED;
        assert!(t.set_by_name("pfnTime", 123));
        assert!(!t.set_by_name("nope", 123));
        assert!(!t.set_word(158, 1));
        assert_eq!(t.slot_by_name("pfnTime"), Some(123));
    }

    #[test]
    fn cglobalvars_layout_is_byte_faithful() {
        // progdefs.h globalvars_t на 64-bit Linux: размер 192, trace_ent по оффсету 120.
        assert_eq!(std::mem::size_of::<CGlobalVars>(), 192);
        let g = CGlobalVars::default();
        let base = &g as *const CGlobalVars as usize;
        let off = |p: usize| p - base;
        assert_eq!(off(std::ptr::addr_of!(g.trace_ent) as *const _ as usize), 120);
        assert_eq!(off(std::ptr::addr_of!(g.time) as *const _ as usize), 0);
        assert_eq!(off(std::ptr::addr_of!(g.max_entities) as *const _ as usize), 156);
        assert_eq!(off(std::ptr::addr_of!(g.vec_landmark_offset) as *const _ as usize), 176);
    }

    #[test]
    fn stub_enginefuncs_table_all_slots_live() {
        let t = stub_enginefuncs_table();
        assert_eq!(t.filled_count(), 158);
        assert!(t.words.iter().all(|w| *w != 0));
        // чистые тела из build_enginefuncs не перезаписаны стабами
        assert_eq!(t.slot_by_name("pfnVecToYaw"), Some(sv_vec_to_yaw as *const () as usize));
        assert_eq!(t.slot_by_name("CheckParm"), Some(check_parm as *const () as usize));
    }

    #[test]
    fn handshake_null_handle_and_missing_exports() {
        let r = unsafe { handshake_game_dll(0, false) };
        assert!(matches!(r, Err(HandshakeError::NullHandle)));
        // libc开了ется, но экспортов game DLL там нет
        let h = w3_b081::dlopen_native("libc.so.6");
        if h != 0 {
            let r2 = unsafe { handshake_game_dll(h, false) };
            assert!(matches!(r2, Err(HandshakeError::MissingGiveFnptrsToDll)));
            w3_b081::dlclose_native(h);
        }
    }

    #[test]
    fn handshake_live_cs_dll_reaches_game_init() {
        let path = std::env::var("CS16_DIR")
            .map(|d| format!("{}/dlls/cs_amd64.so", d.trim_end_matches('/')))
            .unwrap_or_else(|_| "/home/heratxd/Games/cs16/cstrike/dlls/cs_amd64.so".to_string());
        if !std::path::Path::new(&path).exists() {
            eprintln!("cs_amd64.so not found at {path}; live handshake skipped");
            return;
        }
        let handle = w3_b081::dlopen_native(&path);
        assert_ne!(handle, 0, "dlopen failed for {path}: {}", w3_b081::dlerror_native());
        let g = unsafe { handshake_game_dll(handle, true) }
            .unwrap_or_else(|e| panic!("handshake failed for {path}: {e}"));
        assert_ne!(g.dllapi.pfn_game_init(), 0);
        assert_ne!(g.dllapi.pfn_spawn(), 0);
        assert_ne!(g.dllapi.pfn_think(), 0);
        assert_ne!(g.dllapi.pfn_client_connect(), 0);
        assert_ne!(g.dllapi.pfn_server_activate(), 0);
        assert_ne!(g.dllapi.pfn_start_frame(), 0);
        assert_eq!(g.interface_version, INTERFACE_VERSION);
        assert_eq!(g.new_interface_version, Some(NEW_DLL_FUNCTIONS_VERSION));
        assert!(g.game_init_called);
        let hits: Vec<usize> = g.stub_hits_during_game_init.iter().enumerate()
            .filter(|(_, c)| **c > 0).map(|(i, _)| i).collect();
        eprintln!("GameInit stub hits: {hits:?}");
        assert!(!hits.is_empty(), "pfnGameInit must call enginefuncs stubs");
        if path.ends_with("cs_amd64.so") {
            for want in [39usize, 40, 56, 81, 99, 115, 116, 140] {
                assert!(hits.contains(&want), "slot {want} ({} ) must be hit by cs_amd64 pfnGameInit", ENGINEFUNCS_NAMES[want]);
            }
        }
        let desc_ptr = g.dllapi.pfn_get_game_description();
        if desc_ptr != 0 {
            let f: GetGameDescriptionFn = unsafe { std::mem::transmute(desc_ptr) };
            let s = unsafe { f() };
            if !s.is_null() {
                let cs = unsafe { std::ffi::CStr::from_ptr(s as *const std::ffi::c_char) };
                eprintln!("pfnGetGameDescription = {:?}", cs.to_string_lossy());
            }
        }
        w3_b081::dlclose_native(handle);
    }

    // ---------- GAME FRAME: аудит аксессоров + диспатч ----------

    #[test]
    fn dll_functions_all_50_accessors_present() {
        let mut t = DllFunctionsRaw::ZEROED;
        for i in 0..50 { t.words[i] = 1000 + i; }
        let got = [
            t.pfn_game_init(), t.pfn_spawn(), t.pfn_think(), t.pfn_use(), t.pfn_touch(),
            t.pfn_blocked(), t.pfn_key_value(), t.pfn_save(), t.pfn_restore(), t.pfn_set_abs_box(),
            t.pfn_save_write_fields(), t.pfn_save_read_fields(), t.pfn_save_global_state(),
            t.pfn_restore_global_state(), t.pfn_reset_global_state(), t.pfn_client_connect(),
            t.pfn_client_disconnect(), t.pfn_client_kill(), t.pfn_client_put_in_server(),
            t.pfn_client_command(), t.pfn_client_user_info_changed(), t.pfn_server_activate(),
            t.pfn_server_deactivate(), t.pfn_player_pre_think(), t.pfn_player_post_think(),
            t.pfn_start_frame(), t.pfn_parms_new_level(), t.pfn_parms_change_level(),
            t.pfn_get_game_description(), t.pfn_player_customization(), t.pfn_spectator_connect(),
            t.pfn_spectator_disconnect(), t.pfn_spectator_think(), t.pfn_sys_error(),
            t.pfn_pm_move(), t.pfn_pm_init(), t.pfn_pm_find_texture_type(), t.pfn_setup_visibility(),
            t.pfn_update_client_data(), t.pfn_add_to_full_pack(), t.pfn_create_baseline(),
            t.pfn_register_encoders(), t.pfn_get_weapon_data(), t.pfn_cmd_start(), t.pfn_cmd_end(),
            t.pfn_connectionless_packet(), t.pfn_get_hull_bounds(), t.pfn_create_instanced_baselines(),
            t.pfn_inconsistent_file(), t.pfn_allow_lag_compensation(),
        ];
        assert_eq!(got.len(), 50);
        for i in 0..50 {
            assert_eq!(got[i], 1000 + i, "accessor idx {i} ({})", DLL_FUNCTIONS_NAMES[i]);
        }

        let mut n = NewDllFunctionsRaw::ZEROED;
        for i in 0..5 { n.words[i] = 2000 + i; }
        assert_eq!(n.pfn_on_free_ent_private_data(), 2000);
        assert_eq!(n.pfn_game_shutdown(), 2001);
        assert_eq!(n.pfn_should_collide(), 2002);
        assert_eq!(n.pfn_cvar_value(), 2003);
        assert_eq!(n.pfn_cvar_value2(), 2004);
    }

    #[test]
    fn game_frame_step_dispatches_start_think_player() {
        use std::sync::atomic::{AtomicU32, Ordering};
        static N_START: AtomicU32 = AtomicU32::new(0);
        static N_THINK: AtomicU32 = AtomicU32::new(0);
        static N_PRE: AtomicU32 = AtomicU32::new(0);
        static N_POST: AtomicU32 = AtomicU32::new(0);
        extern "C" fn f_start() { N_START.fetch_add(1, Ordering::SeqCst); }
        extern "C" fn f_think(_e: *mut std::ffi::c_void) { N_THINK.fetch_add(1, Ordering::SeqCst); }
        extern "C" fn f_pre(_e: *mut std::ffi::c_void) { N_PRE.fetch_add(1, Ordering::SeqCst); }
        extern "C" fn f_post(_e: *mut std::ffi::c_void) { N_POST.fetch_add(1, Ordering::SeqCst); }

        let base = [
            N_START.load(Ordering::SeqCst), N_THINK.load(Ordering::SeqCst),
            N_PRE.load(Ordering::SeqCst), N_POST.load(Ordering::SeqCst),
        ];

        let mut st = SpawnState::new(16, 1); // max_clients=1: не-игроки с idx>=2
        st.num_entities = 4;
        st.edicts[1].v.nextthink = 2.0; // игрок: не due на t=1.0
        st.edicts[2].v.nextthink = 0.5; // due на t=1.0
        st.edicts[3].v.nextthink = 99.0; // никогда не due в тесте
        let globals: &'static mut CGlobalVars = Box::leak(Box::new(CGlobalVars::default()));
        st.globals = globals as *mut CGlobalVars;

        let mut api = DllFunctionsRaw::ZEROED;
        api.words[2] = f_think as *const () as usize;
        api.words[23] = f_pre as *const () as usize;
        api.words[24] = f_post as *const () as usize;
        api.words[25] = f_start as *const () as usize;

        let r1 = unsafe {
            game_frame_step(&mut GameFrame { dllapi: &api, state: &mut st }, 1.0, 0.05)
        };
        assert!(r1.start_frame_called);
        assert_eq!(r1.think_calls, 1, "только edict2 due на t=1.0");
        assert!(r1.player_pre_think_called && r1.player_post_think_called);
        assert_eq!(st.frame_start_calls, 1);
        assert_eq!(st.think_calls, 1);
        assert_eq!(st.player_pre_think_calls, 1);
        assert_eq!(st.player_post_think_calls, 1);
        assert_eq!(st.edicts[2].v.nextthink, 0.0, "SV_RunThink обнуляет nextthink до вызова");
        assert_eq!(st.edicts[1].v.nextthink, 2.0, "игрок не due — nextthink цел");
        assert_eq!(st.edicts[3].v.nextthink, 99.0);
        assert_eq!(globals.time, 1.0);

        // второй шаг на t=3.0: игрок due (2.0 <= 3.05)
        let r2 = unsafe {
            game_frame_step(&mut GameFrame { dllapi: &api, state: &mut st }, 3.0, 0.05)
        };
        assert_eq!(r2.think_calls, 1, "игрок due на t=3.0");
        assert_eq!(st.think_calls, 2);
        assert_eq!(st.frame_start_calls, 2);
        assert_eq!(st.edicts[1].v.nextthink, 0.0);
        assert_eq!(globals.time, 3.0);

        assert_eq!(N_START.load(Ordering::SeqCst) - base[0], 2);
        assert_eq!(N_THINK.load(Ordering::SeqCst) - base[1], 2);
        assert_eq!(N_PRE.load(Ordering::SeqCst) - base[2], 2);
        assert_eq!(N_POST.load(Ordering::SeqCst) - base[3], 2);
    }

    #[test]
    fn call_client_connect_and_server_activate_helpers() {
        use std::sync::atomic::{AtomicI32, AtomicU32, Ordering};
        static N_CONN: AtomicU32 = AtomicU32::new(0);
        static ACT_COUNT: AtomicI32 = AtomicI32::new(0);
        static ACT_CLIENTS: AtomicI32 = AtomicI32::new(0);
        extern "C" fn f_conn(_e: *mut std::ffi::c_void, _n: *const u8, _a: *const u8, reject: *mut u8) -> c_int {
            N_CONN.fetch_add(1, Ordering::SeqCst);
            unsafe {
                let msg = b"nope\0";
                for i in 0..msg.len() { *reject.add(i) = msg[i]; }
            }
            0
        }
        extern "C" fn f_act(_l: *mut std::ffi::c_void, count: c_int, clients: c_int) {
            ACT_COUNT.store(count, Ordering::SeqCst);
            ACT_CLIENTS.store(clients, Ordering::SeqCst);
        }

        let mut st = SpawnState::new(8, 2);
        st.num_entities = 3;
        let mut api = DllFunctionsRaw::ZEROED;
        api.words[15] = f_conn as *const () as usize;
        api.words[21] = f_act as *const () as usize;
        let ent = edict_ptr_in(&st, 1) as *mut std::ffi::c_void;
        let (ok, reason) = unsafe { call_client_connect(&api, &mut st, ent, "bob", "127.0.0.1") };
        assert!(!ok);
        assert_eq!(reason, "nope");
        assert_eq!(st.client_connect_calls, 1);
        unsafe { call_server_activate(&api, &mut st) };
        assert_eq!(st.server_activate_calls, 1);
        assert_eq!(ACT_COUNT.load(Ordering::SeqCst), 3);
        assert_eq!(ACT_CLIENTS.load(Ordering::SeqCst), 2);

        // NULL-тела: connect разрешён по умолчанию, activate — no-op без счётчика
        let zero = DllFunctionsRaw::ZEROED;
        let (ok2, r2) = unsafe { call_client_connect(&zero, &mut st, ent, "x", "y") };
        assert!(ok2 && r2.is_empty());
        assert_eq!(st.client_connect_calls, 1);
    }

    #[test]
    fn game_frame_live_cs_dll_thinks() {
        fn first_file(cands: &[String]) -> Option<String> {
            cands.iter().find(|p| std::path::Path::new(p).is_file()).cloned()
        }
        fn parse_blocks(text: &str) -> Vec<Vec<(String, String)>> {
            let chars: Vec<char> = text.chars().collect();
            let mut toks: Vec<String> = Vec::new();
            let mut i = 0usize;
            while i < chars.len() {
                match chars[i] {
                    '{' | '}' => { toks.push(chars[i].to_string()); i += 1; }
                    '"' => {
                        i += 1;
                        let start = i;
                        while i < chars.len() && chars[i] != '"' { i += 1; }
                        toks.push(chars[start..i].iter().collect());
                        if i < chars.len() { i += 1; }
                    }
                    _ => i += 1,
                }
            }
            let mut out = Vec::new();
            let mut idx = 0usize;
            while idx < toks.len() {
                if toks[idx] != "{" { idx += 1; continue; }
                idx += 1;
                let mut kv: Vec<(String, String)> = Vec::new();
                while idx < toks.len() && toks[idx] != "}" {
                    if idx + 1 < toks.len() && toks[idx + 1] != "}" && toks[idx + 1] != "{" {
                        kv.push((toks[idx].clone(), toks[idx + 1].clone()));
                        idx += 2;
                    } else { idx += 1; }
                }
                if idx < toks.len() && toks[idx] == "}" { idx += 1; }
                out.push(kv);
            }
            out
        }
        fn idx_of(st: &SpawnState, p: *mut EdictFfi) -> usize {
            let base = st.edicts.as_ptr() as *mut EdictFfi;
            let off = (p as usize).wrapping_sub(base as usize);
            off / core::mem::size_of::<EdictFfi>()
        }

        let dir = std::env::var("CS16_DIR").unwrap_or_default();
        let dll = first_file(&[
            format!("{dir}/cstrike/dlls/cs_amd64.so"),
            format!("{dir}/dlls/cs_amd64.so"),
            "/home/heratxd/cs16base/cstrike/dlls/cs_amd64.so".to_string(),
            "/home/heratxd/Games/cs16/cstrike/dlls/cs_amd64.so".to_string(),
        ]);
        let bsp = first_file(&[
            format!("{dir}/cstrike/maps/awp_lego_2.bsp"),
            format!("{dir}/maps/awp_lego_2.bsp"),
            "/home/heratxd/cs16base/cstrike/maps/awp_lego_2.bsp".to_string(),
            "/home/heratxd/Games/cs16/cstrike/maps/awp_lego_2.bsp".to_string(),
        ]);
        let (dll, bsp) = match (dll, bsp) {
            (Some(d), Some(b)) => (d, b),
            _ => {
                eprintln!("SKIP live frame test: нет cs_amd64.so или awp_lego_2.bsp (CS16_DIR={dir:?})");
                return;
            }
        };

        // entity-ламп BSP v30: lump 0 в заголовке (version + {ofs,len}×15)
        let bytes = std::fs::read(&bsp).expect("read bsp");
        assert!(bytes.len() > 12, "bsp too small: {}", bytes.len());
        let rd32 = |off: usize| u32::from_le_bytes([bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]]);
        let eofs = rd32(4) as usize;
        let elen = rd32(8) as usize;
        assert!(elen > 0 && eofs + elen <= bytes.len(), "entity lump {eofs}+{elen} of {}", bytes.len());
        let etext = String::from_utf8_lossy(&bytes[eofs..eofs + elen]).into_owned();
        let blocks = parse_blocks(&etext);
        assert!(!blocks.is_empty(), "entity lump parsed empty");

        let handle = w3_b081::dlopen_native(&dll);
        assert_ne!(handle, 0, "dlopen {dll}: {}", w3_b081::dlerror_native());
        let mut hs = unsafe { handshake_game_dll(handle, true) }
            .unwrap_or_else(|e| panic!("handshake {dll}: {e}"));
        assert_ne!(hs.dllapi.pfn_think(), 0);
        assert_ne!(hs.dllapi.pfn_start_frame(), 0);

        let mut st = SpawnState::new(900, 32);
        st.precache_model("maps/world.bsp");
        hs.globals.max_entities = st.max_entities;
        hs.globals.max_clients = st.max_clients;
        hs.globals.p_string_base = st.string_base();
        hs.globals.mapname = st.alloc_string("awp_lego_2");
        st.globals = &mut *hs.globals as *mut CGlobalVars;
        let dll_copy = w3_b081::dlsym_native(hs.handle, "g_engfuncs");
        install_spawn_enginefuncs_with_dll_copy(&mut hs.enginefuncs, &mut st as *mut SpawnState, dll_copy);

        reset_stub_hits();
        let (pfn_spawn_raw, pfn_kv_raw) = (hs.dllapi.pfn_spawn(), hs.dllapi.pfn_key_value());
        let mut spawned = 0usize;
        let mut inhibited = 0usize;
        // worldspawn preset (C SV_SpawnEntities)
        st.init_edict_in_pool(0);
        st.num_entities = st.num_entities.max(1);
        {
            let ent0 = unsafe { &mut *edict_ptr_in(&st, 0) };
            ent0.v.modelindex = 1;
            ent0.v.model = st.alloc_string("maps/world.bsp");
            ent0.v.solid = 4;
            ent0.v.movetype = 7;
        }
        for (idx, kvpairs) in blocks.iter().enumerate() {
            let get = |k: &str| kvpairs.iter().rev()
                .find(|(kk, _)| kk.eq_ignore_ascii_case(k)).map(|(_, v)| v.clone());
            let classname = get("classname").unwrap_or_default();
            if classname.is_empty() { continue; }
            let ent_ptr = if idx == 0 {
                edict_ptr_in(&st, 0)
            } else {
                match st.alloc_edict() {
                    Some(p) => p,
                    None => { inhibited += 1; continue; }
                }
            };
            {
                let ent = unsafe { &mut *ent_ptr };
                ent.v.classname = st.alloc_string(&classname);
            }
            let class_addr = w3_b081::dlsym_native(handle, &classname);
            if class_addr != 0 {
                let f: LinkEntityFn = unsafe { std::mem::transmute(class_addr) };
                let var_ptr = unsafe { &mut (*ent_ptr).v as *mut EntVarsFfi as *mut std::ffi::c_void };
                unsafe { f(var_ptr) };
                let e = unsafe { &*ent_ptr };
                if e.free != 0 || e.v.flags & FL_KILLME != 0 { inhibited += 1; continue; }
            }
            if pfn_kv_raw != 0 {
                let kv_fn: KeyValueFn = unsafe { std::mem::transmute(pfn_kv_raw) };
                for (k, v) in kvpairs {
                    if k.eq_ignore_ascii_case("classname") || k.eq_ignore_ascii_case("wad") { continue; }
                    if k.is_empty() || v.is_empty() { continue; }
                    let (k2, v2) = if k.eq_ignore_ascii_case("angle") {
                        let yaw: f32 = v.trim().parse().unwrap_or(0.0);
                        let cur = unsafe { (*ent_ptr).v.angles };
                        let s = if yaw >= 0.0 { format!("{} {} {}", cur[0], yaw, cur[2]) }
                            else if yaw == -1.0 { "-90 0 0".to_string() }
                            else if yaw == -2.0 { "90 0 0".to_string() }
                            else { "0 0 0".to_string() };
                        ("angles".to_string(), s)
                    } else if k.eq_ignore_ascii_case("light") {
                        ("light_level".to_string(), v.clone())
                    } else { (k.clone(), v.clone()) };
                    let mut kb = k2.as_bytes().to_vec(); kb.push(0);
                    let mut vb = v2.as_bytes().to_vec(); vb.push(0);
                    let mut cb = classname.as_bytes().to_vec(); cb.push(0);
                    let mut kv = KeyValueDataFfi {
                        sz_class_name: cb.as_ptr(),
                        sz_key_name: kb.as_mut_ptr(),
                        sz_value: vb.as_mut_ptr(),
                        f_handled: 0,
                    };
                    unsafe { kv_fn(ent_ptr as *mut std::ffi::c_void, &mut kv) };
                }
            }
            let ret = if pfn_spawn_raw != 0 {
                unsafe { call_spawn_entry(pfn_spawn_raw, ent_ptr as *mut std::ffi::c_void) }
            } else { 0 };
            let e = unsafe { &*ent_ptr };
            let (is_free, killme) = (e.free != 0, e.v.flags & FL_KILLME != 0);
            if ret == -1 && !killme {
                let i = idx_of(&st, ent_ptr);
                st.free_edict(i);
                inhibited += 1;
            } else if killme || is_free {
                inhibited += 1;
            } else {
                spawned += 1;
            }
        }
        eprintln!("live spawn: blocks={} spawned={spawned} inhibited={inhibited} num_entities={}",
            blocks.len(), st.num_entities);
        assert!(spawned > 0, "ни одна сущность не заспавнилась");

        // слот 1 в пуле занят первой spawn-сущностью (не клиентом):
        // CS PlayerPreThink на не-player private data небезопасен — фриим
        // слот; живой Pre/PostThink-путь покрыт unit-тестом с фейками.
        if st.num_entities > 1 {
            let c1 = st.cstr_of(st.edicts[1].v.classname);
            eprintln!("slot1 classname={c1:?} -> free (не клиент)");
            st.free_edict(1);
        }
        {
            let w = unsafe { &mut *edict_ptr_in(&st, 0) };
            w.v.origin = [0.0; 3];
            w.v.angles = [0.0; 3];
        }

        eprintln!("server_activate PROBE: calling live pfnServerActivate");
        reset_stub_hits();
        unsafe { call_server_activate(&hs.dllapi, &mut st) };
        assert_eq!(st.server_activate_calls, 1, "pfnServerActivate обязан уйти в DLL");
        {
            let hits = stub_hits_snapshot();
            let mut nz: Vec<String> = Vec::new();
            for (i, h) in hits.iter().enumerate() { if *h > 0 { nz.push(format!("{i}:{}={h}", ENGINEFUNCS_NAMES[i])); } }
            eprintln!("server_activate hits: {}", nz.join(" "));
            // gdb-разбор: ServerActivate -> AddEntityHashValue ->
            // CaseInsensitiveHash; живые слоты Activate-пути:
            assert!(hits[61] > 0, "pfnAlertMessage={} обязан дёргаться", hits[61]);
            assert!(hits[57] > 0, "pfnCVarGetFloat={} обязан дёргаться", hits[57]);
            assert!(hits[71] > 0, "pfnIndexOfEdict={} обязан дёргаться", hits[71]);
            assert!(hits[75] > 0, "pfnRegUserMsg={} обязан дёргаться", hits[75]);
            assert!(hits[81] > 0, "pfnServerPrint={} обязан дёргаться", hits[81]);
        }
        eprintln!("server_activate_calls={} pfn={:#x}",
            st.server_activate_calls, hs.dllapi.pfn_server_activate());
        assert!(st.alert_log.len() >= 1,
            "alert_log обязан принять строку Activate, len={}", st.alert_log.len());

        // ClientConnect + Pre/PostThink на живом игроке (проба):
        // слот 1 фрится выше; зовём настоящий pfnClientConnect.
        {
            let pre_addr = hs.dllapi.pfn_player_pre_think();
            let connect_addr = hs.dllapi.pfn_client_connect();
            eprintln!("client_connect probe: pfn={connect_addr:#x} pre={pre_addr:#x}");
            let ent1 = edict_ptr_in(&st, 1);
            // слот 1 свободен (free_edict выше) — оживляем как клиентский
            // слот: CS ClientConnect пишет в private data игрока.
            st.init_edict_in_pool(1);
            let (ok, reason) = unsafe { call_client_connect(&hs.dllapi, &mut st, ent1 as *mut c_void, "probe", "127.0.0.1") };
            eprintln!("client_connect result ok={ok} reason={reason:?} private={:p} classname={:?}",
                unsafe { (*ent1).pv_private_data }, st.cstr_of(unsafe { (*ent1).v.classname }));
            // PreThink только если DLL поставила private data (CBasePlayer)
            let has_priv = !unsafe { (*ent1).pv_private_data }.is_null();
            if has_priv && pre_addr != 0 {
                let f: PlayerPreThinkFn = unsafe { std::mem::transmute(pre_addr) };
                unsafe { f(ent1 as *mut c_void) };
                st.player_pre_think_calls = st.player_pre_think_calls.saturating_add(1);
                eprintln!("player PreThink called on idx1 (private data present)");
            } else {
                eprintln!("player PreThink SKIPPED: private={} pre_fn={pre_addr:#x}", has_priv as u8);
            }
            let post_addr = hs.dllapi.pfn_player_post_think();
            if has_priv && post_addr != 0 {
                let f: PlayerPostThinkFn = unsafe { std::mem::transmute(post_addr) };
                unsafe { f(ent1 as *mut c_void) };
                st.player_post_think_calls = st.player_post_think_calls.saturating_add(1);
                eprintln!("player PostThink called on idx1");
            }
            // слот 1 обратно free: кадры ниже не должны думать как игрок
            st.free_edict(1);
        }

        // принудительный think: живой не-игрок с private data за client-слотами
        let forced = (st.max_clients as usize + 1..st.num_entities.min(st.edicts.len()))
            .find(|&i| {
                let e = &st.edicts[i];
                e.free == 0 && !e.pv_private_data.is_null()
            })
            .expect("no live non-player edict with private data to force-think");
        let forced_class = st.cstr_of(st.edicts[forced].v.classname);
        st.edicts[forced].v.nextthink = 0.5;
        let before = st.think_calls;
        {
            let mut frame = GameFrame { dllapi: &hs.dllapi, state: &mut st };
            let ran = unsafe { frame.run_think(forced, 1.0, 0.05) };
            assert!(ran, "run_think forced idx={forced}");
        }
        assert_eq!(st.think_calls, before + 1,
            "pfnThink обязан уйти в DLL на forced idx={forced} class={forced_class}");
        eprintln!("forced think ok: idx={forced} class={forced_class:?}");

        let mut total_think_report = 0u32;
        for step in 0..4 {
            let t = 1.0 + 0.05 * step as f32;
            let r = unsafe {
                game_frame_step(&mut GameFrame { dllapi: &hs.dllapi, state: &mut st }, t, 0.05)
            };
            total_think_report += r.think_calls;
            eprintln!("frame t={t:.2}: start={} think={} pre={} post={} num_after={}",
                r.start_frame_called, r.think_calls, r.player_pre_think_called,
                r.player_post_think_called, r.num_entities_after);
            assert!(r.start_frame_called, "pfnStartFrame обязан вызываться (t={t})");
            assert!(!r.player_pre_think_called, "слот1 не клиент — PreThink не должен зваться");
        }
        eprintln!("counters: frame_start={} think={} pre={} post={} report_total={}",
            st.frame_start_calls, st.think_calls, st.player_pre_think_calls,
            st.player_post_think_calls, total_think_report);
        eprintln!("live counters: server_activate={} client_connect={} server_commands={} \
            server_execute={} add_server_cmd={} alert_log={} net_msgs={} user_msgs={} \
            precache_model={} precache_sound={}",
            st.server_activate_calls, st.client_connect_calls, st.server_command_count,
            st.server_execute_calls, st.add_server_command_calls, st.alert_log.len(),
            st.net_messages.len(), st.user_msgs.len(),
            st.model_precache.len(), st.sound_precache.len());
        assert_eq!(st.frame_start_calls, 4);
        // awp_lego_2: после спавна у живых сущностей nextthink<=0 —
        // кадры 1.0..1.15 не думают; единственный реальный вызов —
        // принудительный run_think выше. Требуем >=1 (он был), а не >1.
        assert!(st.think_calls >= 1, "pfnThink вызывался хотя бы раз (forced), think={}", st.think_calls);
        assert_eq!(total_think_report, 0, "кадры без due-nextthink не думают (честно)");

        w3_b081::dlclose_native(handle);
    }

    #[test]
    #[cfg(target_arch = "x86_64")]
    fn variadic_naked_wrappers_substitute_args() {
        let mut st = SpawnState::new(16, 4);
        let mut table = stub_enginefuncs_table();
        install_spawn_enginefuncs(&mut table, &mut st);
        // slot 81 server_print(fmt, ...)
        let f: unsafe extern "C" fn(*const u8, i32, *const u8, f64) =
            unsafe { std::mem::transmute(table.words[81]) };
        let fmt = b"x=%d s=%s f=%f %%\0";
        let hi = b"hi\0";
        unsafe { f(fmt.as_ptr(), -42, hi.as_ptr(), 1.5) };
        assert!(
            st.alert_log.iter().any(|l| l.contains("x=-42") && l.contains("s=hi") && l.contains("f=1.5") && l.contains("%")),
            "no substitution: {:?}",
            st.alert_log
        );
        // slot 61 alert_message(level, fmt, ...)
        let g: unsafe extern "C" fn(c_int, *const u8, i32) =
            unsafe { std::mem::transmute(table.words[61]) };
        let fmt2 = b"code=%d\0";
        unsafe { g(2, fmt2.as_ptr(), 7) };
        assert!(
            st.alert_log.iter().any(|l| l.contains("at_error") && l.contains("code=7")),
            "alert no substitution: {:?}",
            st.alert_log
        );
    }

    #[test]
    #[cfg(target_arch = "x86_64")]
    fn variadic_and_server_execute_spawncount_gate() {
        // VARIADIC+EXECUTE: synthetic format со ВСЕМИ типами (вкл.
        // overflow >6 GP и >8 FP стековых аргументов) по слотам
        // 62/80/41 + ent-индексы; ServerExecute дренирует очередь в
        // pending (executed) и чистый drain; гейт changelevel по
        // spawncount (bump открывает, равенство — глушит).
        let mut st = SpawnState::new(64, 4);
        let mut table = stub_enginefuncs_table();
        let orig = table.words;
        install_spawn_enginefuncs(&mut table, &mut st);
        for i in [41usize, 61, 62, 80, 81] {
            assert_ne!(table.words[i], orig[i], "slot {i} must be the naked variadic body");
        }
        let ent_ptr = edict_ptr_in(&st, 3) as *mut c_void;

        // slot 62 engine_fprintf(file, fmt, ...): %d %f %s %c %% + стек
        type FprintfFn = unsafe extern "C" fn(*mut c_void, *const u8, i32, f64, *const u8, i32, i32, i32, i32, i32, i32, i32, f64);
        let fp: FprintfFn = unsafe { std::mem::transmute(table.words[62]) };
        let fmt = b"n=%d f=%f s=%s c=%c %% tail=%d %d %d %d %d %d f2=%f\0";
        let who = b"world\0";
        unsafe {
            fp(std::ptr::null_mut(), fmt.as_ptr(), -7, 1.25, who.as_ptr(), 'Z' as i32,
               10, 20, 30, 40, 50, 60, 3.5);
        }
        assert!(
            st.alert_log.iter().any(|l| l == "fprintf:n=-7 f=1.25 s=world c=Z % tail=10 20 30 40 50 60 f2=3.5"),
            "fprintf substitution: {:?}",
            st.alert_log
        );

        // slot 80 client_printf(ent, level, fmt, ...): ent-индекс в журнал
        type CpFn = unsafe extern "C" fn(*mut c_void, c_int, *const u8, i32, *const u8);
        let cp: CpFn = unsafe { std::mem::transmute(table.words[80]) };
        let fmt2 = b"hp=%d name=%s\0";
        let bob = b"bob\0";
        unsafe { cp(ent_ptr, 2, fmt2.as_ptr(), 42, bob.as_ptr()) };
        assert!(
            st.alert_log.iter().any(|l| l == "print_chat:ent=3:hp=42 name=bob"),
            "client_printf substitution+ent: {:?}",
            st.alert_log
        );

        // slot 41 client_command(ent, fmt, ...): ent-индекс в журнал
        type CcFn = unsafe extern "C" fn(*mut c_void, *const u8, *const u8, i32, i32, i32, i32, i32, i32, i32, i32);
        let cc: CcFn = unsafe { std::mem::transmute(table.words[41]) };
        let fmt3 = b"say %s to %d\0";
        let all = b"all\0";
        unsafe { cc(ent_ptr, fmt3.as_ptr(), all.as_ptr(), 5, 6, 7, 8, 9, 10, 11, 12) };
        assert_eq!(st.client_command_lines, vec!["ent=3:say all to 5".to_string()]);

        // pfnServerCommand/pfnAddServerCommand → очередь; pfnServerExecute
        // дренирует в pending (server_executed_commands) + счётчики.
        type ScFn = unsafe extern "C" fn(*const u8);
        let sc: ScFn = unsafe { std::mem::transmute(table.words[39]) };
        let asc: ScFn = unsafe { std::mem::transmute(table.words[140]) };
        let exec: unsafe extern "C" fn() = unsafe { std::mem::transmute(table.words[40]) };
        unsafe { sc(b"echo one\n\0".as_ptr()) };
        unsafe { asc(b"echo two\n\0".as_ptr()) };
        assert_eq!(st.server_commands, vec!["echo one\n".to_string(), "echo two\n".to_string()]);
        assert_eq!(st.server_command_count, 2);
        unsafe { exec() };
        assert_eq!(st.server_execute_calls, 1);
        assert!(st.server_commands.is_empty(), "ServerExecute обязан дренировать очередь");
        assert_eq!(st.server_executed_count, 2);
        assert_eq!(st.server_executed_commands, vec!["echo one\n".to_string(), "echo two\n".to_string()]);
        // Чистый drain для интегратора: очередь без executed-счётчиков.
        unsafe { sc(b"echo three\n\0".as_ptr()) };
        assert_eq!(st.drain_server_commands(), vec!["echo three\n".to_string()]);
        assert!(st.server_commands.is_empty());
        assert_eq!(st.server_executed_count, 2, "drain не обязан двигать executed");

        // Гейт pfnChangeLevel по spawncount: равенство глушит, bump открывает.
        let cl: unsafe extern "C" fn(*const u8, *const u8) =
            unsafe { std::mem::transmute(table.words[6]) };
        assert_eq!(st.spawncount, 0);
        unsafe { cl(b"mapa\0".as_ptr(), std::ptr::null()) };
        assert!(st.server_commands.is_empty(), "spawncount==last обязан глушить");
        st.bump_spawncount();
        st.host_realtime = st.change_level_next_time;
        unsafe { cl(b"mapa\0".as_ptr(), std::ptr::null()) };
        assert_eq!(st.server_commands, vec!["changelevel mapa\n".to_string()]);
        assert_eq!(st.change_level_last_spawncount, 1);
        // Повторный вызов при том же spawncount (realtime разблокирован) — глушит.
        st.host_realtime = st.change_level_next_time;
        unsafe { cl(b"mapb\0".as_ptr(), std::ptr::null()) };
        assert_eq!(st.server_commands.len(), 1, "тот же spawncount обязан глушить");
    }
    fn flat_floor_hulls() -> BspWorldHulls {
        // Плоский пол z=0: корень normal +z dist 0 typ PLANE_Z(2),
        // front EMPTY / back SOLID. Hull1 в РЕАЛЬНОМ BSP — expanded
        // clipnodes (Mod_MakeHull0 сдвигает плоскости на clip_mins):
        // та же геометрия пола z=0 становится плоскостью z=36 в
        // expanded-пространстве халла, поэтому центр садится на 36.
        // Синтетика повторяет именно expanded-форму (dist=36), иначе
        // трейс боксом упёрся бы в z=0 — неверно против C.
        let plane = w2_b074::HullPlane { normal: [0.0, 0.0, 1.0], dist: 0.0, typ: 2 };
        let plane_h1 = w2_b074::HullPlane { normal: [0.0, 0.0, 1.0], dist: 36.0, typ: 2 };
        let node = w2_b074::HullClipNode { planenum: 0, children: [-1, -2] };
        BspWorldHulls {
            hull0: w2_b074::BspHullData {
                planes: vec![plane], clipnodes: vec![node],
                firstclipnode: 0, lastclipnode: 0,
                clip_mins: [0.0; 3], clip_maxs: [0.0; 3],
            },
            hull1: w2_b074::BspHullData {
                planes: vec![plane_h1], clipnodes: vec![node],
                firstclipnode: 0, lastclipnode: 0,
                clip_mins: [-16.0, -16.0, -36.0], clip_maxs: [16.0, 16.0, 36.0],
            },
            texinfo_names: Vec::new(),
            tex_surfaces: Vec::new(),
        }
    }

    /// Пол z=0 с гранью-текстурой: квадрат 100x100 на плоскости z=0,
    /// текстура `synthetic/floor` (синтетический BSP-минимум).
    fn textured_floor_hulls() -> BspWorldHulls {
        let mut h = flat_floor_hulls();
        h.tex_surfaces = vec![BspTexSurface {
            plane_normal: [0.0, 0.0, 1.0],
            plane_dist: 0.0,
            texture_name: "synthetic/floor".to_string(),
            verts: vec![
                [-50.0, -50.0, 0.0], [50.0, -50.0, 0.0],
                [50.0, 50.0, 0.0], [-50.0, 50.0, 0.0],
            ],
        }];
        h
    }

    #[test]
    fn bsp_trace_texture_synthetic_plane_and_polygon() {
        let mut st = SpawnState::new(8, 2);
        st.set_bsp_hulls(textured_floor_hulls());
        // Точка на плоскости внутри полигона -> имя текстуры.
        assert_eq!(st.bsp_trace_texture_name([0.0, 0.0, 0.0]), "synthetic/floor");
        // Точка на той же плоскости, но вне полигона: плоскостной
        // минимум (ближайшая грань по |dot-dist|) всё ещё честен.
        assert_eq!(st.bsp_trace_texture_name([200.0, 0.0, 0.0]), "synthetic/floor");
        // Далеко от плоскости (dist=500) -> честная пустота.
        assert_eq!(st.bsp_trace_texture_name([0.0, 0.0, 500.0]), "");
        // Сквозной трейс: endpos на полу -> то же имя.
        let out = st.bsp_trace_line([0.0, 0.0, 100.0], [0.0, 0.0, -100.0]);
        assert_eq!(st.bsp_trace_texture_name(out.endpos), "synthetic/floor");
    }

    #[test]
    fn bsp_trace_model_and_monster_hull_entity_clip_nearer_than_wall() {
        // Пол z=0 (world), ent2 — solid AABB на оси x. Entity-хит ближе
        // свободного конца трейса обязан выиграть; мимо бокса — world.
        let mut st = SpawnState::new(16, 2);
        st.set_bsp_hulls(flat_floor_hulls());
        st.init_edict_in_pool(2);
        st.edicts[2].free = 0;
        st.edicts[2].v.solid = SOLID_BBOX;
        st.edicts[2].v.absmin = [50.0, -10.0, 40.0];
        st.edicts[2].v.absmax = [60.0, 10.0, 60.0];
        st.edicts[2].v.origin = [55.0, 0.0, 50.0];
        // TraceModel по ent2: горизонталь x 0->200 на z=50: entity на
        // x=50 ближе свободного конца (world fraction=1) -> хит ent2.
        let m = st.bsp_trace_model([0.0, 0.0, 50.0], [200.0, 0.0, 50.0], 0, 2);
        assert_eq!(m.ent_index, 2, "entity-хит обязан выиграть: {:?}", m.endpos);
        assert!(m.endpos[0] > 49.0 && m.endpos[0] < 51.0, "endpos={:?}", m.endpos);
        assert!(m.fraction < 1.0);
        // TraceModel мимо бокса (z=90 выше absmax): только world, промах.
        let miss = st.bsp_trace_model([0.0, 0.0, 90.0], [200.0, 0.0, 90.0], 0, 2);
        assert_eq!(miss.fraction, 1.0);
        assert_eq!(miss.ent_index, 0);
        // TraceMonsterHull (ignore=1): свип-бокс игрока находит ent2.
        let mh = st.bsp_trace_monster_hull([0.0, 0.0, 50.0], [200.0, 0.0, 50.0], 1, -1);
        assert_eq!(mh.ent_index, 2, "monster hull обязан бить entity: {:?}", mh.endpos);
        // Вниз на пол (world) при ent2 в стороне — world-хит.
        let down = st.bsp_trace_model([0.0, 0.0, 100.0], [0.0, 0.0, -100.0], 0, 2);
        assert!(down.fraction < 1.0);
        assert_eq!(down.ent_index, 0, "пол — world: {:?}", down);
        assert!(down.endpos[2].abs() < 1.0);
    }

    #[test]
    fn bsp_trace_inwater_from_end_contents() {
        // hull0: front (z>=0) WATER(-3), back SOLID. Трейс, кончающийся
        // в воде (fraction=1, endpos в воде), обязан нести inwater.
        let mut st = SpawnState::new(8, 2);
        let plane = w2_b074::HullPlane { normal: [0.0, 0.0, 1.0], dist: 0.0, typ: 2 };
        let node = w2_b074::HullClipNode { planenum: 0, children: [-3, -2] };
        let mk = |clip_mins: Vec3, clip_maxs: Vec3| w2_b074::BspHullData {
            planes: vec![plane], clipnodes: vec![node.clone()],
            firstclipnode: 0, lastclipnode: 0, clip_mins, clip_maxs,
        };
        st.set_bsp_hulls(BspWorldHulls {
            hull0: mk([0.0; 3], [0.0; 3]),
            hull1: mk([-16.0, -16.0, -36.0], [16.0, 16.0, 36.0]),
            texinfo_names: Vec::new(),
            tex_surfaces: Vec::new(),
        });
        assert!(is_water_contents(-3) && is_water_contents(-4) && is_water_contents(-5));
        assert!(!is_water_contents(-1) && !is_water_contents(-2) && !is_water_contents(0));
        // Конец в воде (z=50 > 0): fraction=1, но inwater=true.
        let wet = st.bsp_trace_line([0.0, 0.0, 100.0], [0.0, 0.0, 50.0]);
        assert_eq!(wet.fraction, 1.0);
        assert!(wet.inwater, "endpos в воде обязан ставить inwater: {:?}", wet.endpos);
        let rec = wet.to_rec();
        assert!(rec.inwater);
        assert_eq!(trace_to_result(&rec).f_in_water, 1);
        // Старт в твёрдом: endpos=start в solid — не вода.
        let inside = st.bsp_trace_line([0.0, 0.0, -50.0], [0.0, 0.0, 100.0]);
        assert!(inside.startsolid);
        assert!(!inside.inwater, "endpos=start в solid, не вода");
    }

    #[test]
    fn bsp_trace_flat_floor_and_contents() {
        let mut st = SpawnState::new(8, 2);
        // Без BSP — прежняя плоская нейтраль.
        let flat = st.bsp_trace_line([0.0, 0.0, 100.0], [0.0, 0.0, -100.0]);
        assert_eq!(flat.fraction, 1.0);
        assert_eq!(st.bsp_point_contents([0.0, 0.0, -5.0]), 0);
        st.set_bsp_hulls(flat_floor_hulls());
        // Трейс вниз по hull0: endpos на полу, plane +z, fraction<1.
        let out = st.bsp_trace_line([0.0, 0.0, 100.0], [0.0, 0.0, -100.0]);
        assert!(out.fraction < 1.0, "fraction={}", out.fraction);
        assert!(out.endpos[2].abs() < 1.0, "endpos={:?}", out.endpos);
        assert_eq!(out.plane_normal, [0.0, 0.0, 1.0]);
        assert_eq!(out.ent_index, 0);
        // Вверх — свободно.
        let up = st.bsp_trace_line([0.0, 0.0, 100.0], [0.0, 0.0, 200.0]);
        assert_eq!(up.fraction, 1.0);
        // Старт в твёрдом: startsolid, fraction 0.
        let inside = st.bsp_trace_line([0.0, 0.0, -50.0], [0.0, 0.0, 100.0]);
        assert!(inside.startsolid);
        assert_eq!(inside.fraction, 0.0);
        // Hull1 бокс: расширенная плоскость пола dist=36 (как реальный
        // expanded BSP после Mod_MakeHull0) — центр упирается на z~36.
        let box_out = st.bsp_trace_hull([0.0, 0.0, 100.0], [0.0, 0.0, -100.0], 1);
        assert!(box_out.fraction < 1.0);
        assert!((box_out.endpos[2] - 36.0).abs() < 1.5, "box endpos={:?}", box_out.endpos);
        // PointContents по hull0.
        assert_eq!(st.bsp_point_contents([0.0, 0.0, -5.0]), -2);
        assert_eq!(st.bsp_point_contents([0.0, 0.0, 5.0]), -1);
        // Текстуры нет (texinfo пуст) — честная пустая строка.
        assert_eq!(st.bsp_trace_texture_name([0.0, 0.0, 0.0]), "");
    }

    #[test]
    fn bsp_enginefuncs_trace_slots_write_result_and_globals() {
        // Живые тела слотов 31/34/45 поверх SpawnState с BSP: TraceResult*
        // хвост (ptr) И globals обязаны получить хит пола.
        let mut table = EngineFuncs { words: [0; 158] };
        let mut st = SpawnState::new(16, 2);
        install_spawn_enginefuncs(&mut table, &mut st as *mut SpawnState);
        st.set_bsp_hulls(flat_floor_hulls());
        // Копия таблицы DLL не нужна: st.globals NULL (globals не пишется).
        #[repr(C)]
        struct TraceResFfi {
            f_all_solid: c_int, f_start_solid: c_int, f_in_open: c_int, f_in_water: c_int,
            fl_fraction: f32, vec_end_pos: [f32; 3], fl_plane_dist: f32,
            vec_plane_normal: [f32; 3],
            p_hit: *mut c_void, i_hitgroup: c_int,
        }
        assert_eq!(std::mem::size_of::<TraceResFfi>(), 64);
        let tl: unsafe extern "C" fn(*const f32, *const f32, c_int, *mut c_void, *mut c_void) =
            unsafe { std::mem::transmute(table.words[31]) };
        let mut res = TraceResFfi {
            f_all_solid: -7, f_start_solid: -7, f_in_open: -7, f_in_water: -7,
            fl_fraction: -7.0, vec_end_pos: [9.0; 3], fl_plane_dist: -7.0,
            vec_plane_normal: [9.0; 3], p_hit: std::ptr::null_mut(), i_hitgroup: -7,
        };
        let world_ptr = st.edicts.as_ptr() as *mut c_void;
        let s = [0.0f32, 0.0, 100.0];
        let e = [0.0f32, 0.0, -100.0];
        unsafe { tl(s.as_ptr(), e.as_ptr(), 0, std::ptr::null_mut(), &mut res as *mut _ as *mut c_void) };
        assert!(res.fl_fraction < 1.0, "fraction={}", res.fl_fraction);
        assert!(res.vec_end_pos[2].abs() < 1.0, "endpos={:?}", res.vec_end_pos);
        assert_eq!(res.vec_plane_normal, [0.0, 0.0, 1.0]);
        assert_eq!(res.f_start_solid, 0);
        assert!(!res.p_hit.is_null(), "pHit обязан быть worldspawn");
        assert_eq!(res.p_hit, world_ptr, "pHit обязан быть worldspawn (ptr до вызова)");
        assert!(st.trace_log.len() >= 1);
        // pfnPointContents (45) по живому телу.
        let pc: unsafe extern "C" fn(*const f32) -> c_int =
            unsafe { std::mem::transmute(table.words[45]) };
        assert_eq!(unsafe { pc([0.0, 0.0, -5.0].as_ptr()) }, -2);
        assert_eq!(unsafe { pc([0.0, 0.0, 5.0].as_ptr()) }, -1);
        // pfnTraceHull (34) с hullNumber=1: бокс упирается на z~36.
        let th: unsafe extern "C" fn(*const f32, *const f32, c_int, c_int, *mut c_void, *mut c_void) =
            unsafe { std::mem::transmute(table.words[34]) };
        let mut res2 = TraceResFfi {
            f_all_solid: -7, f_start_solid: -7, f_in_open: -7, f_in_water: -7,
            fl_fraction: -7.0, vec_end_pos: [9.0; 3], fl_plane_dist: -7.0,
            vec_plane_normal: [9.0; 3], p_hit: std::ptr::null_mut(), i_hitgroup: -7,
        };
        unsafe { th(s.as_ptr(), e.as_ptr(), 0, 1, std::ptr::null_mut(), &mut res2 as *mut _ as *mut c_void) };
        assert!(res2.fl_fraction < 1.0);
        assert!((res2.vec_end_pos[2] - 36.0).abs() < 1.5, "hull1 endpos={:?} (expanded пол z=36)", res2.vec_end_pos);
    }

    #[test]
    fn run_player_move_slot104_steps_fakeclient_on_flat_floor() {
        // Живой pfnRunPlayerMove (слот 104, C-сигнатура eiface.h:208):
        // фальш-клиент на плоском полу z=0 (центр hull1 z=36) шагает
        // вперёд по yaw=0 (+X), гравитация садит, velocity/origin/flags
        // пишутся обратно в entvars; не-клиент — честный no-op.
        let mut table = EngineFuncs { words: [0; 158] };
        let mut st = SpawnState::new(16, 2);
        install_spawn_enginefuncs(&mut table, &mut st as *mut SpawnState);
        st.set_bsp_hulls(flat_floor_hulls());
        type RpmFn = unsafe extern "C" fn(*mut c_void, *const f32, f32, f32, f32, u16, u8, u8);
        let rpm: RpmFn = unsafe { std::mem::transmute(table.words[104]) };
        let ent_ptr = edict_ptr_in(&st, 1);
        {
            let e = unsafe { &mut *ent_ptr };
            e.free = 0;
            e.v.flags = FL_CLIENT | FL_FAKECLIENT;
            e.v.origin = [0.0, 0.0, 36.0];
            e.v.velocity = [0.0, 0.0, 0.0];
            e.v.view_ofs = [0.0, 0.0, 28.0];
            e.v.maxspeed = 0.0;
        }
        let ang = [0.0f32, 0.0, 0.0]; // yaw 0 -> +X
        for _ in 0..30 {
            unsafe { rpm(ent_ptr as *mut c_void, ang.as_ptr(), 320.0, 0.0, 0.0, 0, 0, 16) };
        }
        let (org, vel, flags, calls) = {
            let e = unsafe { &*ent_ptr };
            (e.v.origin, e.v.velocity, e.v.flags, st.run_player_move_calls)
        };
        assert_eq!(calls, 30);
        assert!(org[0] > 20.0, "origin обязан уйти вперёд по +X: {:?}", org);
        assert!((org[2] - 36.0).abs() < 2.0, "центр hull1 на полу z=0 -> 36: {:?}", org);
        assert!(vel[0].abs() > 1.0, "скорость вперёд: {:?}", vel);
        assert!(flags & FL_ONGROUND != 0, "FL_ONGROUND после посадки: {:#x}", flags);
        // Не-клиент: без FL_CLIENT/FAKECLIENT — no-op (C: only fakeclients).
        let e2 = edict_ptr_in(&st, 2);
        {
            let e = unsafe { &mut *e2 };
            e.free = 0;
            e.v.flags = 0;
            e.v.origin = [100.0, 0.0, 36.0];
        }
        unsafe { rpm(e2 as *mut c_void, ang.as_ptr(), 320.0, 0.0, 0.0, 0, 0, 16) };
        let e = unsafe { &*e2 };
        assert_eq!(e.v.origin, [100.0, 0.0, 36.0], "не-клиент не двигается");
    }
}
