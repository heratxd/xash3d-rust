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

use std::os::raw::{c_int, c_void};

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
pub const CONTENTS_SOLID: c_int = -2;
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
}

