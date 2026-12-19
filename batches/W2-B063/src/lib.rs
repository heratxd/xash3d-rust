//! Порт `xash3d/engine/server/server.h` (718 строк) — серверное состояние движка.
//!
//! Перенесено точно:
//! - все 11 собственных структур заголовка (`server_log_t`, `sv_baselines_t`,
//!   `sv_consistency_t`, `sv_static_entity_t`, `server_t`, `client_frame_t`,
//!   `sv_client_t`, `challenge_t`, `sv_user_message_t`, `sv_pushed_t`,
//!   `sv_interp_t`, `svgame_static_t`, `server_static_t` — фактически 13)
//!   `#[repr(C)]`, поля/порядок/типы как в C;
//! - enum'ы `sv_state_t` (3), `cl_state_t` (4);
//! - константы этого заголовка (`MAX_LOCALINFO`, `SVF_*`, `MAP_*`,
//!   `MAX_PUSHED_ENTS`, `MAX_CAMERAS`, `DVIS_*`, `MAX_CHALLENGES`);
//! - extern-глобалы: `sv`, `svs`, `svgame`, `SV_UPDATE_BACKUP`, `localinfo`,
//!   `sv_areanodes`, 69 `convar_t*`;
//! - 165 прототипов функций разделов `sv_main.c` … `sv_filter.c` —
//!   `extern "C"`-декларации (реализаций в standalone-крейте нет, символы
//!   определяет движок).
//!
//! Layout сверен пробой на C (`cc -std=gnu11 -DXASH_DEDICATED=1`, Linux
//! x86_64 LP64): `server_t` 1993608/8, `sv_client_t` 889328/8,
//! `client_frame_t` 6136/8, `svgame_static_t` 23368/8,
//! `server_static_t` 41096/8 — offsets ключевых полей совпадают (тесты).
//!
//! Зависимости (помечены `integrator: dedup`; DEDUP wave1G: базовые типы —
//! реэкспорт канона `xtypes`, `color24`/`string` оставлены локально):
//! - Полностью и точно: базовые типы (`byte`, `word`, `vec_t`, `Vec3`,
//!   `qboolean`, `integer64`, `string_t` — из `xtypes`; `string`), `color24`,
//!   `FORCE_TYPE`, `netadr_t`, `sizebuf_t`.
//! - Sized-opaque плейсхолдеры с точными C `sizeof`/`alignof` (владеющие
//!   заголовки — другие батчи): `entity_state_t` 340/4, `lightstyle_t`
//!   1296/4, `resource_t` 144/8, `resourcelist_t` 417796/4,
//!   `clientdata_t` 476/4, `weapon_data_t` 88/4, `netchan_t` 801776/8,
//!   `customization_t` 192/8, `usercmd_t` 52/4, `event_state_t` 5632/4,
//!   `movevars_t` 160/4, `trace_t` 64/8, `event_args_t` 72/4,
//!   `DLL_FUNCTIONS` 400/8, `NEW_DLL_FUNCTIONS` 40/8,
//!   `physics_interface_t` 160/8, `SAVERESTOREDATA` 1544/8.
//!   Точные размеры нужны, чтобы смещения полей после них в `server_t`/
//!   `sv_client_t`/`svgame_static_t` совпадали с C. Внутренние поля этих
//!   типов (включая fn-указатели `DLL_FUNCTIONS`/`NEW_DLL_FUNCTIONS`/
//!   `physics_interface_t`) здесь НЕ представлены — полные определения
//!   живут в владеющих заголовках (в частности `eiface.h`, W1-B038, где
//!   fn-поля — `Option<unsafe extern "C" fn(..)>`).
//! - Pointer-only ZST-opaque (`_private: [u8; 0]`, размер указателя от
//!   плейсхолдера не зависит): `edict_t`, `file_t`, `model_t`,
//!   `playermove_t`, `globalvars_t`, `areanode_t`, `convar_t`, `mnode_t`,
//!   `msurface_t`.
//!
//! Не портированы (см. SUMMARY.md → Placeholders): макросы `SV_UPDATE_MASK`,
//! `SV_IsValidEdict`, `NUM_FOR_EDICT`, `EDICT_NUM`, `STRING`, `ALLOC_STRING`,
//! `MAKE_STRING` и inline `SV_EDICT_NUM` — требуют полных `edict_t.free` /
//! `globalvars_t.maxEntities` / `Host_Error` (см. NEEDS).
//!
//! SAFETY: вызовы extern-функций — `unsafe`, контракты как в C (живые
//! указатели, NUL-строки, `vec3_t`-параметры после decay — `*const/*mut f32`).

#![allow(non_camel_case_types, non_snake_case, non_upper_case_globals)]

use core::ffi::{c_char, c_void};
use core::ptr::null_mut;

// ---- dep: xash3d_types.h / const.h (integrator: dedup) ----
// DEDUP wave1G: identical local defs removed -> canon `xtypes` re-export.
// `byte=u8`, `word=u16`, `vec_t=f32`, `integer64=u64`, `string_t=i32`,
// `Vec3{x,y,z:f32}` repr(C) (`ZERO`/`new`/обе `From<[f32;3]>` есть в каноне —
// локальные impl'ы удалены; канон также добавляет `Index`/`IndexMut`),
// `vec3_t = Vec3`.
// `qboolean`: локальный `#[repr(i32)]` enum False=0/True=1 нормализован к
// каноническому `#[repr(C)]` enum (размер тот же — 4 Б, `Default=False`,
// `From<bool>`/`From<qboolean> for bool` в каноне).
// `FALSE`/`TRUE` — canon `QFALSE`/`QTRUE` under the original C names.
pub use xtypes::{
    byte, integer64, qboolean, string_t, vec_t, word, Vec3, vec3_t, QFALSE as FALSE,
    QTRUE as TRUE,
};

/// C: `#define MAX_STRING 256` (`common.h`) — generic string.
pub const MAX_STRING: usize = 256;

/// C: `typedef char string[MAX_STRING];` (`common.h`). `char` на x86 Linux
/// знаковый — `[i8; 256]`, размер тот же.
pub type string = [i8; MAX_STRING];

/// C (`const.h`): `typedef struct { byte r, g, b; } color24;` — 3 байта, align 1.
/// KEPT local (DEDUP wave1G): именованная struct `{r,g,b}` против плоского
/// канонического `color24 = [u8; 3]`; поле `sv_static_entity_t.rendercolor`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct color24 {
    pub r: byte,
    pub g: byte,
    pub b: byte,
}

/// C (`eiface.h`): `FORCE_TYPE` — проверка целостности контента на клиентах.
/// integrator: dedup.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum FORCE_TYPE {
    /// File on client must exactly match server's file
    #[default]
    force_exactfile = 0,
    /// For model files only, the geometry must fit in the same bbox
    force_model_samebounds = 1,
    /// For model files only, the geometry must fit in the specified bbox
    force_model_specifybounds = 2,
    /// For Steam model files only, the geometry must fit in the specified bbox (if the file is available)
    force_model_specifybounds_if_avail = 3,
}

/// C (`netadr.h`): `netadrtype_t`. integrator: dedup.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum netadrtype_t {
    #[default]
    NA_UNUSED = 0,
    NA_LOOPBACK = 1,
    NA_BROADCAST = 2,
    NA_IP = 3,
    NA_IPX = 4,
    NA_BROADCAST_IPX = 5,
}

/// C (`netadr.h`): `typedef struct netadr_s { netadrtype_t type; unsigned
/// char ip[4]; unsigned char ipx[10]; unsigned short port; } netadr_t;`
/// 20 байт, align 4. Поле `type` — ключевое слово Rust, здесь `type_`.
/// integrator: dedup.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct netadr_t {
    pub type_: netadrtype_t,
    pub ip: [u8; 4],
    pub ipx: [u8; 10],
    pub port: u16,
}

/// C тег структуры `netadr_s`.
pub type netadr_s = netadr_t;

/// C (`engine/common/net_buffer.h`): `typedef struct sizebuf_s { qboolean
/// bOverflow; const char *pDebugName; byte *pData; int iCurBit; int
/// nDataBits; } sizebuf_t;` — 32 байта, align 8. integrator: dedup.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct sizebuf_t {
    pub bOverflow: qboolean,
    pub pDebugName: *const c_char,
    pub pData: *mut byte,
    pub iCurBit: i32,
    pub nDataBits: i32,
}

/// C тег структуры `sizebuf_s`.
pub type sizebuf_s = sizebuf_t;

impl Default for sizebuf_t {
    fn default() -> Self {
        sizebuf_t {
            bOverflow: qboolean::False,
            pDebugName: null_mut(),
            pData: null_mut(),
            iCurBit: 0,
            nDataBits: 0,
        }
    }
}

// ---- dep: константные лимиты (integrator: dedup) ----

/// C: `#define CS_SIZE 64` — size of one config string (`common.h`).
pub const CS_SIZE: usize = 64;
/// C: `#define MAX_CLIENT_BITS 5` (`protocol.h`).
pub const MAX_CLIENT_BITS: i32 = 5;
/// C: `#define MAX_CLIENTS (1<<MAX_CLIENT_BITS)` — 32 clients.
pub const MAX_CLIENTS: usize = 1 << MAX_CLIENT_BITS;
/// C: `#define MAX_EVENT_BITS 10` (`protocol.h`).
pub const MAX_EVENT_BITS: i32 = 10;
/// C: `#define MAX_EVENTS (1<<MAX_EVENT_BITS)` — 1024 events.
pub const MAX_EVENTS: usize = 1 << MAX_EVENT_BITS;
/// C: `#define MAX_MODEL_BITS 11` (`protocol.h`).
pub const MAX_MODEL_BITS: i32 = 11;
/// C: `#define MAX_MODELS (1<<MAX_MODEL_BITS)` — 2048 models.
pub const MAX_MODELS: usize = 1 << MAX_MODEL_BITS;
/// C: `#define MAX_SOUND_BITS 11` (`protocol.h`).
pub const MAX_SOUND_BITS: i32 = 11;
/// C: `#define MAX_SOUNDS (1<<MAX_SOUND_BITS)` — 2048 sounds.
pub const MAX_SOUNDS: usize = 1 << MAX_SOUND_BITS;
/// C: `#define MAX_CUSTOM 1024` — max custom resources per level (`protocol.h`).
pub const MAX_CUSTOM: usize = 1024;
/// C: `#define MAX_USER_MESSAGES 191` (`protocol.h`).
pub const MAX_USER_MESSAGES: usize = 191;
/// C: `#define MAX_LIGHTSTYLES 256` — a byte limit, don't modify (`protocol.h`).
pub const MAX_LIGHTSTYLES: usize = 256;
/// C: `#define MAX_STATIC_ENTITIES 512` (`common.h`).
pub const MAX_STATIC_ENTITIES: usize = 512;
/// C: `#define MAX_INFO_STRING 256` — infostrings (`common.h`).
pub const MAX_INFO_STRING: usize = 256;
/// C: `#define NET_MAX_PAYLOAD 80000` (`netchan.h`).
pub const NET_MAX_PAYLOAD: usize = 80000;
/// C: `#define MAX_MAP_HULLS 4` (`bspfile.h`).
pub const MAX_MAP_HULLS: usize = 4;
/// C: `#define SINGLEPLAYER_BACKUP 16` (`netchan.h`).
pub const SINGLEPLAYER_BACKUP: i32 = 16;
/// C: `#define MULTIPLAYER_BACKUP 128` (`netchan.h`).
pub const MULTIPLAYER_BACKUP: i32 = 128;

// ---- dep: sized-opaque плейсхолдеры (integrator: dedup) ----
// Точные C sizeof/alignof (проба cc, LP64); внутренние поля — у владельцев.

macro_rules! sized_opaque {
    ($name:ident, $size:literal, $align:literal) => {
        #[repr(C, align($align))]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub struct $name {
            pub _opaque: [u8; $size],
        }
        impl Default for $name {
            fn default() -> Self {
                Self { _opaque: [0; $size] }
            }
        }
    };
}

/// C (`entity_state.h`): `entity_state_t`, 340 байта, align 4. integrator: dedup.
sized_opaque!(entity_state_t, 340, 4);
/// C тег `entity_state_s`.
pub type entity_state_s = entity_state_t;

/// C (`world.h`): `lightstyle_t`, 1296 байт, align 4. integrator: dedup.
sized_opaque!(lightstyle_t, 1296, 4);
/// C тег `lightstyle_s`.
pub type lightstyle_s = lightstyle_t;

/// C (`custom.h`): `resource_t`, 144 байта, align 8. integrator: dedup.
sized_opaque!(resource_t, 144, 8);
/// C тег `resource_s`.
pub type resource_s = resource_t;

/// C (`custom.h`): `resourcelist_t`, 417796 байт, align 4. integrator: dedup.
sized_opaque!(resourcelist_t, 417796, 4);
/// C тег `resourcelist_s`.
pub type resourcelist_s = resourcelist_t;

/// C (`entity_state.h`): `clientdata_t`, 476 байт, align 4. integrator: dedup.
sized_opaque!(clientdata_t, 476, 4);
/// C тег `clientdata_s`.
pub type clientdata_s = clientdata_t;

/// C (`entity_state.h`): `weapon_data_t`, 88 байт, align 4. integrator: dedup.
sized_opaque!(weapon_data_t, 88, 4);
/// C тег `weapon_data_s`.
pub type weapon_data_s = weapon_data_t;

/// C (`netchan.h`): `netchan_t`, 801776 байт, align 8. integrator: dedup.
sized_opaque!(netchan_t, 801776, 8);
/// C тег `netchan_s`.
pub type netchan_s = netchan_t;

/// C (`custom.h`): `customization_t`, 192 байта, align 8. integrator: dedup.
sized_opaque!(customization_t, 192, 8);
/// C тег `customization_s`.
pub type customization_s = customization_t;

/// C (`pm_defs.h`): `usercmd_t`, 52 байта, align 4. integrator: dedup.
sized_opaque!(usercmd_t, 52, 4);
/// C тег `usercmd_s`.
pub type usercmd_s = usercmd_t;

/// C (`world.h`): `event_state_t`, 5632 байта, align 4. integrator: dedup.
sized_opaque!(event_state_t, 5632, 4);
/// C тег `event_state_s`.
pub type event_state_s = event_state_t;

/// C (`pm_movevars.h`): `movevars_t`, 160 байт, align 4. integrator: dedup.
sized_opaque!(movevars_t, 160, 4);
/// C тег `movevars_s`.
pub type movevars_s = movevars_t;

/// C (`world.h`): `trace_t`, 64 байта, align 8. integrator: dedup.
sized_opaque!(trace_t, 64, 8);
/// C тег `trace_s`.
pub type trace_s = trace_t;

/// C (`event_args.h`): `event_args_t`, 72 байта, align 4. integrator: dedup.
sized_opaque!(event_args_t, 72, 4);
/// C тег `event_args_s`.
pub type event_args_s = event_args_t;

/// C (`eiface.h`): `DLL_FUNCTIONS`, 400 байт (50 fn-указателей), align 8.
/// Fn-поля здесь не представлены — полное определение в `eiface.h` (W1-B038):
/// `Option<unsafe extern "C" fn(..)>`, `None` = NULL. integrator: dedup.
sized_opaque!(DLL_FUNCTIONS, 400, 8);

/// C (`eiface.h`): `NEW_DLL_FUNCTIONS`, 40 байт (5 fn-указателей), align 8.
/// integrator: dedup (см. [`DLL_FUNCTIONS`]).
sized_opaque!(NEW_DLL_FUNCTIONS, 40, 8);

/// C (`physint.h`): `physics_interface_t`, 160 байт, align 8. integrator: dedup.
sized_opaque!(physics_interface_t, 160, 8);
/// C тег `physics_interface_s`.
pub type physics_interface_s = physics_interface_t;

/// C (`eiface.h`): `saverestore_s` (`SAVERESTOREDATA`), 1544 байта, align 8.
/// integrator: dedup.
sized_opaque!(saverestore_s, 1544, 8);
/// C: `typedef ... SAVERESTOREDATA;`
pub type SAVERESTOREDATA = saverestore_s;
/// Удобный алиас.
pub type saverestore_t = saverestore_s;

// ---- dep: pointer-only ZST-opaque (integrator: dedup) ----

macro_rules! ptr_opaque {
    ($name:ident) => {
        #[repr(C)]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
        pub struct $name {
            pub _private: [u8; 0],
        }
    };
}

/// C (`edict.h`): `edict_t` — здесь только за указателями. integrator: dedup.
ptr_opaque!(edict_s);
/// C: `typedef struct edict_s edict_t;`
pub type edict_t = edict_s;

/// C (`filesystem.h`): `file_t` — только за указателем (`server_log_t.file`).
/// integrator: dedup.
ptr_opaque!(file_s);
/// C: `typedef struct file_s file_t;`
pub type file_t = file_s;

/// C (`mod_local.h`): `model_t` — только `server_t.worldmodel`. integrator: dedup.
ptr_opaque!(model_s);
/// C: `typedef struct model_s model_t;`
pub type model_t = model_s;

/// C (`pm_defs.h`): `playermove_t` — только `svgame_static_t.pmove`. integrator: dedup.
ptr_opaque!(playermove_s);
/// C: `typedef struct playermove_s playermove_t;`
pub type playermove_t = playermove_s;

/// C (`eiface.h`): `globalvars_t` — только `svgame_static_t.globals`. integrator: dedup.
ptr_opaque!(globalvars_s);
/// C: `typedef struct globalvars_s globalvars_t;`
pub type globalvars_t = globalvars_s;

/// C (`world.h`): `areanode_t` — только `extern areanode_t sv_areanodes[]` и
/// параметр `SV_TouchLinks`. integrator: dedup.
ptr_opaque!(areanode_s);
/// C: `typedef struct areanode_s areanode_t;`
pub type areanode_t = areanode_s;

/// C (`cvardef.h`): `convar_t` — в этом заголовке только extern-указатели.
/// integrator: dedup.
ptr_opaque!(convar_s);
/// C: `typedef struct convar_s convar_t;`
pub type convar_t = convar_s;
/// Синоним имени (`cvardef.h` также использует `cvar_t`).
pub type cvar_s = convar_s;
/// Синоним: `cvar_t`.
pub type cvar_t = convar_t;

/// C (`mod_local.h`): `mnode_t` — только параметр `SV_HeadnodeVisible`. integrator: dedup.
ptr_opaque!(mnode_s);
/// C: `typedef struct mnode_s mnode_t;`
pub type mnode_t = mnode_s;

/// C (`mod_local.h`): `msurface_t` — только возврат `SV_TraceSurface`. integrator: dedup.
ptr_opaque!(msurface_s);
/// C: `typedef struct msurface_s msurface_t;`
pub type msurface_t = msurface_s;

// ---- константы этого заголовка ----

/// C: `#define MAX_LOCALINFO 4096`
pub const MAX_LOCALINFO: usize = 4096;

/// C: `#define SVF_SKIPLOCALHOST BIT(0)` — misc server flags.
pub const SVF_SKIPLOCALHOST: i32 = 1 << 0;
/// C: `#define SVF_PLAYERSONLY BIT(1)`
pub const SVF_PLAYERSONLY: i32 = 1 << 1;
/// C: `#define SVF_PORTALPASS BIT(2)` — we are do portal pass.
pub const SVF_PORTALPASS: i32 = 1 << 2;

/// C: `#define MAP_IS_EXIST BIT(0)` — mapvalid flags.
pub const MAP_IS_EXIST: i32 = 1 << 0;
/// C: `#define MAP_HAS_SPAWNPOINT BIT(1)`
pub const MAP_HAS_SPAWNPOINT: i32 = 1 << 1;
/// C: `#define MAP_HAS_LANDMARK BIT(2)`
pub const MAP_HAS_LANDMARK: i32 = 1 << 2;
/// C: `#define MAP_INVALID_VERSION BIT(3)`
pub const MAP_INVALID_VERSION: i32 = 1 << 3;

/// C: `#define MAX_PUSHED_ENTS 256`
pub const MAX_PUSHED_ENTS: usize = 256;
/// C: `#define MAX_CAMERAS 32`
pub const MAX_CAMERAS: usize = 32;

/// C: `#define DVIS_PVS 0`
pub const DVIS_PVS: i32 = 0;
/// C: `#define DVIS_PHS 1`
pub const DVIS_PHS: i32 = 1;

/// C: `#define MAX_CHALLENGES 1024` — made large to prevent a denial of
/// service attack that could cycle all of them out.
pub const MAX_CHALLENGES: usize = 1024;

// ---- enum'ы этого заголовка ----

/// C: `typedef enum { ss_dead, ss_loading, ss_active } sv_state_t;`
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum sv_state_t {
    /// no map loaded
    #[default]
    ss_dead = 0,
    /// spawning level edicts
    ss_loading = 1,
    /// actively running
    ss_active = 2,
}

/// C: `typedef enum { cs_free = 0, cs_zombie, cs_connected, cs_spawned } cl_state_t;`
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum cl_state_t {
    /// can be reused for a new connection
    #[default]
    cs_free = 0,
    /// client has been disconnected, but don't reuse connection for a couple seconds
    cs_zombie = 1,
    /// has been assigned to a sv_client_t, but not in game yet
    cs_connected = 2,
    /// client is fully in game
    cs_spawned = 3,
}

// Ручной Default для struct'ов с массивами >32 и огромных структур:
// все поля — POD (числа/Vec3/enum с 0-вариантом/указатели/[u8;N]-плейсхолдеры),
// поэтому нулевая битовая маска валидна и эквивалентна derived Default.
macro_rules! default_zeroed {
    ($($t:ty),+ $(,)?) => {
        $(impl Default for $t {
            fn default() -> Self {
                // SAFETY: поля — POD, нули валидны для чисел/Vec3/enum с
                // 0-вариантом, null-указателей и [u8;N]-плейсхолдеров.
                unsafe { core::mem::zeroed() }
            }
        })+
    };
}

// ---- собственные структуры (порядок полей — как в C) ----

/// C: `typedef struct server_log_s { qboolean active; qboolean
/// network_logging; netadr_t net_address; file_t *file; } server_log_t;`
/// — 40 байт, align 8.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct server_log_t {
    pub active: qboolean,
    pub network_logging: qboolean,
    pub net_address: netadr_t,
    pub file: *mut file_t,
}

/// C тег `server_log_s`.
pub type server_log_s = server_log_t;

/// C: instanced baselines container —
/// `typedef struct { int count; string_t classnames[64]; entity_state_t
/// baselines[64]; } sv_baselines_t;` — 22020 байт, align 4.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct sv_baselines_t {
    pub count: i32,
    pub classnames: [string_t; 64],
    pub baselines: [entity_state_t; 64],
    #[doc(hidden)]
    pub _pad_after_baselines: [u8; 0],
}

/// C: `typedef struct { const char *name; FORCE_TYPE force_state; vec3_t
/// mins, maxs; } sv_consistency_t;` — 40 байт, align 8.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct sv_consistency_t {
    pub name: *const c_char,
    pub force_state: FORCE_TYPE,
    pub mins: Vec3,
    pub maxs: Vec3,
}

/// C: like as entity_state_t in Quake —
/// `typedef struct { char model[64]; vec3_t origin; vec3_t angles; byte
/// sequence; byte frame; short colormap; byte skin; byte rendermode; byte
/// renderamt; color24 rendercolor; byte renderfx; } sv_static_entity_t;`
/// — 100 байт, align 4. `char` — знаковый на x86 Linux: `[i8; 64]`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct sv_static_entity_t {
    /// name of static-entity model for right precache
    pub model: [i8; 64],
    pub origin: Vec3,
    pub angles: Vec3,
    pub sequence: byte,
    pub frame: byte,
    pub colormap: i16,
    /// can't set contents! only real skin!
    pub skin: byte,
    pub rendermode: byte,
    pub renderamt: byte,
    pub rendercolor: color24,
    pub renderfx: byte,
}

/// C: `typedef struct server_s { ... } server_t;` — локальное серверное
/// состояние. Гигантская структура (1993608 байт, align 8 на LP64):
/// 5 буферов по `NET_MAX_PAYLOAD`, precache-таблицы, ресурсы, baselines.
/// Поля и порядок — дословно как в C; указатели (`worldmodel`) — opaque
/// (`model_t` — pointer-only плейсхолдер, см. модуль).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct server_t {
    /// precache commands are only valid during load
    pub state: sv_state_t,
    /// this is background map
    pub background: qboolean,
    /// client begins should reuse existing entity
    pub loadgame: qboolean,
    /// set if changelevel in-action (smooth or classic)
    pub changelevel: qboolean,
    /// applied on client restore. this is temporare place until client connected
    pub viewentity: i32,
    /// sv.time += host.frametime
    pub time: f64,
    /// to avoid send edicts twice through portals
    pub net_framenum: i32,
    /// misc server flags: predicting etc.
    pub hostflags: i32,
    /// map name
    pub name: string,
    /// player_start name on nextmap
    pub startspot: string,
    pub lastchecktime: f64,
    /// number of last checked client
    pub lastcheck: i32,
    pub model_precache: [[i8; CS_SIZE]; MAX_MODELS],
    pub sound_precache: [[i8; CS_SIZE]; MAX_SOUNDS],
    pub files_precache: [[i8; CS_SIZE]; MAX_CUSTOM],
    pub event_precache: [[i8; CS_SIZE]; MAX_EVENTS],
    pub static_entities: [sv_static_entity_t; MAX_STATIC_ENTITIES],
    pub num_static_entities: i32,
    /// run local lightstyles to let SV_LightPoint grab the actual information
    pub lightstyles: [lightstyle_t; MAX_LIGHTSTYLES],
    pub consistency_files: [sv_consistency_t; MAX_MODELS],
    pub resources: [resource_t; MAX_MODELS],
    /// typically check model bounds on this
    pub num_consistency_resources: i32,
    pub num_resources: i32,
    /// instanced baselines
    pub instanced: sv_baselines_t,
    /// unreliable data to send to clients.
    pub datagram: sizebuf_t,
    pub datagram_buf: [u8; NET_MAX_PAYLOAD],
    /// reliable data to send to clients. copied to all clients at end of frame
    pub reliable_datagram: sizebuf_t,
    pub reliable_datagram_buf: [u8; NET_MAX_PAYLOAD],
    /// the multicast buffer is used to send a message to a set of clients
    pub multicast: sizebuf_t,
    pub multicast_buf: [u8; NET_MAX_PAYLOAD],
    pub signon: sizebuf_t,
    pub signon_buf: [u8; NET_MAX_PAYLOAD],
    pub spectator_datagram: sizebuf_t,
    pub spectator_buf: [u8; NET_MAX_PAYLOAD],
    /// pointer to world
    pub worldmodel: *mut model_t,
    /// for catching cheater maps
    pub checksum: u32,
    /// just for debug
    pub write_bad_message: qboolean,
    pub paused: qboolean,
    pub resourcelistcache: qboolean,
    pub reslist: resourcelist_t,
}

/// C тег `server_s`.
pub type server_s = server_t;

/// C: `typedef struct { double senttime; float ping_time; float latency;
/// clientdata_t clientdata; weapon_data_t weapondata[64]; int num_entities;
/// int first_entity; } client_frame_t;` — 6136 байт, align 8.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct client_frame_t {
    pub senttime: f64,
    pub ping_time: f32,
    pub latency: f32,
    pub clientdata: clientdata_t,
    pub weapondata: [weapon_data_t; 64],
    pub num_entities: i32,
    /// into the circular sv_packet_entities[]
    pub first_entity: i32,
}

/// C: `typedef struct sv_client_s { ... } sv_client_t;` — серверный клиент.
/// 889328 байт, align 8 (LP64): внутри `netchan_t` (801776) и буфер
/// `NET_MAX_PAYLOAD`. Поля/порядок — дословно как в C; указатели
/// `edict`/`pViewEntity`/`cameras`/`frames` — opaque (`edict_t`,
/// `client_frame_t`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct sv_client_t {
    pub state: cl_state_t,
    /// extracted from userinfo, color string allowed
    pub name: [i8; 32],
    /// name, etc (received from client)
    pub userinfo: [i8; MAX_INFO_STRING],
    /// set on server (transmit to client)
    pub physinfo: [i8; MAX_INFO_STRING],
    pub send_message: qboolean,
    pub skip_message: qboolean,
    /// enable weapon predicting
    pub local_weapons: qboolean,
    /// enable lag compensation
    pub lag_compensation: qboolean,
    /// this is spectator proxy (hltv)
    pub hltv_proxy: qboolean,
    pub hasusrmsgs: qboolean,
    pub netchan: netchan_t,
    /// number of messages rate supressed
    pub chokecount: i32,
    /// -1 = no compression.
    pub delta_sequence: i32,
    /// time when we should send next world state update
    pub next_messagetime: f64,
    /// default time to wait for next message
    pub cl_updaterate: f64,
    /// time to send all players pings to client
    pub next_checkpingtime: f64,
    /// client timebase
    pub timebase: f64,
    /// player customization linked list
    pub customization: customization_t,
    pub resource1: resource_t,
    /// <mapname.res> from client (server downloading)
    pub resource2: resource_t,
    pub sendmovevars: qboolean,
    pub sendinfo: qboolean,
    /// This client is a fake player controlled by the game DLL
    pub fakeclient: qboolean,
    /// for filling in big drops
    pub lastcmd: usercmd_t,
    pub last_cmdtime: f64,
    pub last_movetime: f64,
    pub next_movetime: f64,
    /// custom playermodel index
    pub modelindex: i32,
    pub packet_loss: i32,
    pub latency: f32,
    pub ping: f32,
    /// 32 bits == MAX_CLIENTS (voice listeners)
    pub listeners: i32,
    /// EDICT_NUM(clientnum+1)
    pub edict: *mut edict_t,
    /// svc_setview member
    pub pViewEntity: *mut edict_t,
    /// for filtering printed messages
    pub messagelevel: i32,
    /// list of portal cameras in player PVS
    pub cameras: [*mut edict_t; MAX_CAMERAS],
    /// num of portal cameras that can merge PVS
    pub num_cameras: i32,
    // the datagram is written to by sound calls, prints, temp ents, etc.
    // it can be harmlessly overflowed.
    pub datagram: sizebuf_t,
    pub datagram_buf: [u8; NET_MAX_PAYLOAD],
    /// updates can be delta'd from here
    pub frames: *mut client_frame_t,
    pub events: event_state_t,
    /// time when packet was last received
    pub lastmessage: f64,
    pub lastconnect: f64,
    /// challenge of this user, randomly generated
    pub challenge: i32,
    /// identifying number on server
    pub userid: i32,
    pub authentication_method: i32,
    /// WonID
    pub WonID: integer64,
    pub maxpayload: i32,
    pub resources_sent: i32,
    pub resources_count: i32,
    pub useragent: [i8; MAX_INFO_STRING],
    pub auth_id: [i8; 64],
    pub userinfo_next_changetime: f32,
    pub userinfo_penalty: f32,
    pub userinfo_change_attempts: i32,
}

/// C тег `sv_client_s`.
pub type sv_client_s = sv_client_t;

/// C: `typedef struct { netadr_t adr; int challenge; double time; qboolean
/// connected; } challenge_t;` — 40 байт, align 8.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct challenge_t {
    pub adr: netadr_t,
    pub challenge: i32,
    pub time: f64,
    pub connected: qboolean,
}

/// C: `typedef struct { char name[32]; int number; int size; }
/// sv_user_message_t;` — 40 байт, align 4. `size == -1` — размер из первого
/// байта после svcnum.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct sv_user_message_t {
    /// in GoldSrc max name length is 12
    pub name: [i8; 32],
    /// svc_ number
    pub number: i32,
    /// if size == -1, size come from first byte after svcnum
    pub size: i32,
}

/// C: `typedef struct { edict_t *ent; vec3_t origin; vec3_t angles; int
/// fixangle; } sv_pushed_t;` — 40 байт, align 8.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct sv_pushed_t {
    pub ent: *mut edict_t,
    pub origin: Vec3,
    pub angles: Vec3,
    pub fixangle: i32,
}

/// C: `typedef struct { qboolean active; qboolean moving; qboolean
/// firstframe; qboolean nointerp; vec3_t mins; vec3_t maxs; vec3_t curpos;
/// vec3_t oldpos; vec3_t newpos; vec3_t finalpos; } sv_interp_t;`
/// — 88 байт, align 4.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct sv_interp_t {
    pub active: qboolean,
    pub moving: qboolean,
    pub firstframe: qboolean,
    pub nointerp: qboolean,
    pub mins: Vec3,
    pub maxs: Vec3,
    pub curpos: Vec3,
    pub oldpos: Vec3,
    pub newpos: Vec3,
    pub finalpos: Vec3,
}

/// C анонимный `union { edict_t *edicts; void *vp; }` внутри
/// `svgame_static_t` (доступ в C: `svgame.edicts` / `svgame.vp`).
/// Здесь назван по полю; чтение полей — `unsafe`, как в C union.
/// 8 байт, align 8.
#[repr(C)]
#[derive(Clone, Copy)]
pub union svgame_edicts_t {
    /// acess by edict number
    pub edicts: *mut edict_t,
    /// acess by offset in bytes
    pub vp: *mut c_void,
}

impl Default for svgame_edicts_t {
    fn default() -> Self {
        svgame_edicts_t { edicts: null_mut() }
    }
}

/// C: `typedef struct { ... } svgame_static_t;` — persistant game info:
/// user-message регистрация, пушнутые энтити, интерполяция клиентов,
/// movevars, таблицы DLL/physics, пулы памяти. 23368 байт, align 8.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct svgame_static_t {
    // user messages stuff
    /// just for debug
    pub msg_name: *const c_char,
    /// user messages array
    pub msg: [sv_user_message_t; MAX_USER_MESSAGES],
    /// write message size at this pos in bitbuf
    pub msg_size_index: i32,
    /// left in bytes
    pub msg_realsize: i32,
    /// for debug messages
    pub msg_index: i32,
    /// msg destination ( MSG_ONE, MSG_ALL etc )
    pub msg_dest: i32,
    /// to avoid recursive included messages
    pub msg_started: qboolean,
    /// user message member entity
    pub msg_ent: *mut edict_t,
    /// user message member origin
    pub msg_org: Vec3,
    // catched user messages (nasty hack)
    /// -1 if not catched (e.g. mod not registered this message)
    pub gmsgHudText: i32,
    /// pointer to game.dll
    pub hInstance: *mut c_void,
    /// C анонимный union `{ edicts; vp; }` — в Rust доступ
    /// `svgame.edicts_vp.edicts` / `.vp` (unsafe-чтение union).
    pub edicts_vp: svgame_edicts_t,
    /// actual entities count
    pub numEntities: i32,
    /// curstate
    pub movevars: movevars_t,
    /// oldstate
    pub oldmovevars: movevars_t,
    /// pmove state
    pub pmove: *mut playermove_t,
    /// interpolate clients
    pub interp: [sv_interp_t; MAX_CLIENTS],
    /// no reason to keep array for all edicts, 256 it should be enough
    pub pushed: [sv_pushed_t; MAX_PUSHED_ENTS],
    /// 4 hulls allowed
    pub player_mins: [Vec3; MAX_MAP_HULLS],
    /// 4 hulls allowed
    pub player_maxs: [Vec3; MAX_MAP_HULLS],
    /// server globals
    pub globals: *mut globalvars_t,
    /// dll exported funcs
    pub dllFuncs: DLL_FUNCTIONS,
    /// new dll exported funcs (may be NULL)
    pub dllFuncs2: NEW_DLL_FUNCTIONS,
    /// physics interface functions (Xash3D extension)
    pub physFuncs: physics_interface_t,
    /// server premamnent pool: edicts etc
    pub mempool: *mut byte,
    /// for engine strings
    pub stringspool: *mut byte,
    /// shared struct, used for save data
    pub SaveData: SAVERESTOREDATA,
}

/// C: `typedef struct { ... } server_static_t;` — persistant server info.
/// 41096 байт, align 8.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct server_static_t {
    /// sv_init has completed
    pub initialized: qboolean,
    /// just for profiling
    pub timestart: f64,
    pub groupmask: i32,
    pub groupop: i32,
    pub log: server_log_t,
    /// don't execute multiple changelevels at once time
    pub changelevel_next_time: f64,
    /// incremented each server start, used to check late spawns
    pub spawncount: i32,
    /// [sv_maxclients->integer]
    pub clients: *mut sv_client_t,
    /// current client who network message sending on
    pub currentPlayer: *mut sv_client_t,
    /// for easy acess to some global arrays
    pub currentPlayerNum: i32,
    /// sv_maxclients->integer*UPDATE_BACKUP*MAX_PACKET_ENTITIES
    pub num_client_entities: i32,
    /// next client_entity to use
    pub next_client_entities: i32,
    /// [num_client_entities]
    pub packet_entities: *mut entity_state_t,
    /// [GI->max_edicts]
    pub baselines: *mut entity_state_t,
    pub last_heartbeat: f64,
    /// to prevent invalid IPs from connecting
    pub challenges: [challenge_t; MAX_CHALLENGES],
}

default_zeroed!(
    sv_baselines_t,
    sv_static_entity_t,
    server_t,
    client_frame_t,
    sv_client_t,
    svgame_static_t,
    server_static_t
);

// ---- extern-глобалы этого заголовка ----

/// C: `extern int SV_UPDATE_BACKUP;` — runtime-переменная: в C-инициализаторе
/// (`sv_init.c`) `= SINGLEPLAYER_BACKUP` (16), при старте сервера выставляется
/// в 16 (singleplayer) или 128 (multiplayer). Макрос `SV_UPDATE_MASK`
/// (`(SV_UPDATE_BACKUP - 1)`) зависит от runtime-значения — константой не
/// выражается, здесь не портирован (см. SUMMARY.md).
pub static mut SV_UPDATE_BACKUP: i32 = SINGLEPLAYER_BACKUP;

/// C: `extern char localinfo[MAX_LOCALINFO];` — standalone zero-init определение.
pub static mut localinfo: [i8; MAX_LOCALINFO] = [0; MAX_LOCALINFO];

/// C: `extern server_static_t svs;` — persistant server info.
pub static mut svs: server_static_t = unsafe { core::mem::zeroed() };

/// C: `extern server_t sv;` — local server.
pub static mut sv: server_t = unsafe { core::mem::zeroed() };

/// C: `extern svgame_static_t svgame;` — persistant game info.
pub static mut svgame: svgame_static_t = unsafe { core::mem::zeroed() };

/// C: `extern areanode_t sv_areanodes[];` — AABB dynamic tree. Неполный
/// C-массив: здесь `[areanode_t; 0]` (размер задаёт определение в `sv_world.c`);
/// адрес в тестах не брать.
pub static mut sv_areanodes: [areanode_t; 0] = [];

// extern convar_t* (69) — standalone null-init определения вместо extern-символов.
pub static mut sv_pausable: *mut convar_t = null_mut();
pub static mut sv_newunit: *mut convar_t = null_mut();
pub static mut sv_airaccelerate: *mut convar_t = null_mut();
pub static mut sv_accelerate: *mut convar_t = null_mut();
pub static mut sv_friction: *mut convar_t = null_mut();
pub static mut sv_edgefriction: *mut convar_t = null_mut();
pub static mut sv_maxvelocity: *mut convar_t = null_mut();
pub static mut sv_gravity: *mut convar_t = null_mut();
pub static mut sv_stopspeed: *mut convar_t = null_mut();
pub static mut sv_check_errors: *mut convar_t = null_mut();
pub static mut sv_reconnect_limit: *mut convar_t = null_mut();
pub static mut sv_lighting_modulate: *mut convar_t = null_mut();
pub static mut rcon_password: *mut convar_t = null_mut();
pub static mut hostname: *mut convar_t = null_mut();
pub static mut sv_stepsize: *mut convar_t = null_mut();
pub static mut sv_rollangle: *mut convar_t = null_mut();
pub static mut sv_rollspeed: *mut convar_t = null_mut();
pub static mut sv_maxspeed: *mut convar_t = null_mut();
pub static mut sv_maxclients: *mut convar_t = null_mut();
pub static mut sv_skyname: *mut convar_t = null_mut();
pub static mut serverinfo: *mut convar_t = null_mut();
pub static mut sv_failuretime: *mut convar_t = null_mut();
pub static mut sv_unlag: *mut convar_t = null_mut();
pub static mut sv_novis: *mut convar_t = null_mut();
pub static mut sv_maxunlag: *mut convar_t = null_mut();
pub static mut sv_unlagpush: *mut convar_t = null_mut();
pub static mut sv_unlagsamples: *mut convar_t = null_mut();
pub static mut sv_allow_upload: *mut convar_t = null_mut();
pub static mut sv_allow_download: *mut convar_t = null_mut();
pub static mut sv_allow_fragment: *mut convar_t = null_mut();
pub static mut sv_allow_studio_attachment_angles: *mut convar_t = null_mut();
pub static mut sv_allow_rotate_pushables: *mut convar_t = null_mut();
pub static mut sv_allow_godmode: *mut convar_t = null_mut();
pub static mut sv_allow_noclip: *mut convar_t = null_mut();
pub static mut sv_enttools_enable: *mut convar_t = null_mut();
pub static mut sv_enttools_maxfire: *mut convar_t = null_mut();
pub static mut sv_clienttrace: *mut convar_t = null_mut();
pub static mut sv_send_resources: *mut convar_t = null_mut();
pub static mut sv_send_logos: *mut convar_t = null_mut();
pub static mut sv_sendvelocity: *mut convar_t = null_mut();
pub static mut sv_skyspeed: *mut convar_t = null_mut();
pub static mut sv_skyangle: *mut convar_t = null_mut();
pub static mut sv_quakehulls: *mut convar_t = null_mut();
pub static mut sv_validate_changelevel: *mut convar_t = null_mut();
pub static mut sv_downloadurl: *mut convar_t = null_mut();
pub static mut sv_skipshield: *mut convar_t = null_mut();
pub static mut sv_trace_messages: *mut convar_t = null_mut();
pub static mut mp_consistency: *mut convar_t = null_mut();
pub static mut public_server: *mut convar_t = null_mut();
pub static mut physinfo: *mut convar_t = null_mut();
pub static mut deathmatch: *mut convar_t = null_mut();
pub static mut teamplay: *mut convar_t = null_mut();
pub static mut skill: *mut convar_t = null_mut();
pub static mut coop: *mut convar_t = null_mut();
pub static mut sv_corpse_solid: *mut convar_t = null_mut();
pub static mut sv_log_singleplayer: *mut convar_t = null_mut();
pub static mut sv_log_onefile: *mut convar_t = null_mut();
pub static mut mp_logecho: *mut convar_t = null_mut();
pub static mut mp_logfile: *mut convar_t = null_mut();
pub static mut sv_fixmulticast: *mut convar_t = null_mut();
pub static mut sv_allow_split: *mut convar_t = null_mut();
pub static mut sv_allow_compress: *mut convar_t = null_mut();
pub static mut sv_maxpacket: *mut convar_t = null_mut();
pub static mut sv_forcesimulating: *mut convar_t = null_mut();
pub static mut sv_password: *mut convar_t = null_mut();
pub static mut sv_userinfo_enable_penalty: *mut convar_t = null_mut();
pub static mut sv_userinfo_penalty_time: *mut convar_t = null_mut();
pub static mut sv_userinfo_penalty_multiplier: *mut convar_t = null_mut();
pub static mut sv_userinfo_penalty_attempts: *mut convar_t = null_mut();

// ---- прототипы функций (extern "C", реализаций в крейте нет) ----
// vec3_t-параметры: после array-to-pointer adjustment в C это float* —
// здесь *mut f32 (не-const vec3_t) / *const f32 (const vec3_t).

extern "C" {
    // sv_main.c
    /// C: `void SV_FinalMessage(char *message, qboolean reconnect);`
    pub fn SV_FinalMessage(message: *mut c_char, reconnect: qboolean);
    /// C: `void SV_DropClient(sv_client_t *drop);`
    pub fn SV_DropClient(drop: *mut sv_client_t);
    /// C: `void SV_UpdateMovevars(qboolean initialize);`
    pub fn SV_UpdateMovevars(initialize: qboolean);
    /// C: `int SV_CalcPacketLoss(sv_client_t *cl);`
    pub fn SV_CalcPacketLoss(cl: *mut sv_client_t) -> i32;
    /// C: `void SV_ExecuteUserCommand(char *s);`
    pub fn SV_ExecuteUserCommand(s: *mut c_char);
    /// C: `void SV_InitOperatorCommands(void);`
    pub fn SV_InitOperatorCommands();
    /// C: `void SV_KillOperatorCommands(void);`
    pub fn SV_KillOperatorCommands();
    /// C: `void SV_PrepWorldFrame(void);`
    pub fn SV_PrepWorldFrame();
    /// C: `void SV_ProcessFile(sv_client_t *cl, char *filename);`
    pub fn SV_ProcessFile(cl: *mut sv_client_t, filename: *mut c_char);
    /// C: `void SV_SendResourceList_f(sv_client_t *cl);`
    pub fn SV_SendResourceList_f(cl: *mut sv_client_t);
    /// C: `void Master_Add(void);`
    pub fn Master_Add();
    /// C: `void Master_Heartbeat(void);`
    pub fn Master_Heartbeat();
    /// C: `void Master_Packet(void);`
    pub fn Master_Packet();
    /// C: `void SV_AddToMaster(netadr_t from, sizebuf_t *msg);`
    pub fn SV_AddToMaster(from: netadr_t, msg: *mut sizebuf_t);
    /// C: `qboolean SV_ProcessUserAgent(netadr_t from, char *useragent);`
    pub fn SV_ProcessUserAgent(from: netadr_t, useragent: *mut c_char) -> qboolean;

    // sv_init.c
    /// C: `void SV_InitGame(void);`
    pub fn SV_InitGame();
    /// C: `void SV_ActivateServer(void);`
    pub fn SV_ActivateServer();
    /// C: `void SV_DeactivateServer(void);`
    pub fn SV_DeactivateServer();
    /// C: `void SV_LevelInit(const char *pMapName, char const *pOldLevel, char const *pLandmarkName, qboolean loadGame);`
    pub fn SV_LevelInit(pMapName: *const c_char, pOldLevel: *const c_char, pLandmarkName: *const c_char, loadGame: qboolean);
    /// C: `qboolean SV_SpawnServer(const char *server, const char *startspot);`
    pub fn SV_SpawnServer(server: *const c_char, startspot: *const c_char) -> qboolean;
    /// C: `int SV_ModelIndex(const char *name);`
    pub fn SV_ModelIndex(name: *const c_char) -> i32;
    /// C: `int SV_SoundIndex(const char *name);`
    pub fn SV_SoundIndex(name: *const c_char) -> i32;
    /// C: `int SV_EventIndex(const char *name);`
    pub fn SV_EventIndex(name: *const c_char) -> i32;
    /// C: `int SV_GenericIndex(const char *name);`
    pub fn SV_GenericIndex(name: *const c_char) -> i32;

    // sv_phys.c
    /// C: `void SV_Physics(void);`
    pub fn SV_Physics();
    /// C: `qboolean SV_InitPhysicsAPI(void);`
    pub fn SV_InitPhysicsAPI() -> qboolean;
    /// C: `void SV_CheckVelocity(edict_t *ent);`
    pub fn SV_CheckVelocity(ent: *mut edict_t);
    /// C: `qboolean SV_CheckWater(edict_t *ent);`
    pub fn SV_CheckWater(ent: *mut edict_t) -> qboolean;
    /// C: `qboolean SV_RunThink(edict_t *ent);`
    pub fn SV_RunThink(ent: *mut edict_t) -> qboolean;
    /// C: `qboolean SV_PlayerRunThink(edict_t *ent, float frametime, double time);`
    pub fn SV_PlayerRunThink(ent: *mut edict_t, frametime: f32, time: f64) -> qboolean;
    /// C: `qboolean SV_TestEntityPosition(edict_t *ent, edict_t *blocker);`
    pub fn SV_TestEntityPosition(ent: *mut edict_t, blocker: *mut edict_t) -> qboolean;
    /// C: `void SV_Impact(edict_t *e1, edict_t *e2, trace_t *trace);`
    pub fn SV_Impact(e1: *mut edict_t, e2: *mut edict_t, trace: *mut trace_t);
    /// C: `qboolean SV_CanPushed(edict_t *ent);`
    pub fn SV_CanPushed(ent: *mut edict_t) -> qboolean;
    /// C: `void SV_FreeOldEntities(void);`
    pub fn SV_FreeOldEntities();
    /// C: `void SV_CheckAllEnts(void);`
    pub fn SV_CheckAllEnts();

    // sv_move.c
    /// C: `qboolean SV_MoveStep(edict_t *ent, vec3_t move, qboolean relink);`
    pub fn SV_MoveStep(ent: *mut edict_t, move_: *mut f32, relink: qboolean) -> qboolean;
    /// C: `qboolean SV_MoveTest(edict_t *ent, vec3_t move, qboolean relink);`
    pub fn SV_MoveTest(ent: *mut edict_t, move_: *mut f32, relink: qboolean) -> qboolean;
    /// C: `void SV_MoveToOrigin(edict_t *ed, const vec3_t goal, float dist, int iMode);`
    pub fn SV_MoveToOrigin(ed: *mut edict_t, goal: *const f32, dist: f32, iMode: i32);
    /// C: `qboolean SV_CheckBottom(edict_t *ent, int iMode);`
    pub fn SV_CheckBottom(ent: *mut edict_t, iMode: i32) -> qboolean;
    /// C: `float SV_VecToYaw(const vec3_t src);`
    pub fn SV_VecToYaw(src: *const f32) -> f32;
    /// C: `void SV_WaterMove(edict_t *ent);`
    pub fn SV_WaterMove(ent: *mut edict_t);

    // sv_send.c
    /// C: `void SV_SendClientMessages(void);`
    pub fn SV_SendClientMessages();
    /// C: `void SV_ClientPrintf(sv_client_t *cl, int level, char *fmt, ...);`
    pub fn SV_ClientPrintf(cl: *mut sv_client_t, level: i32, fmt: *mut c_char, ...);
    /// C: `void SV_BroadcastPrintf(int level, char *fmt, ...);`
    pub fn SV_BroadcastPrintf(level: i32, fmt: *mut c_char, ...);
    /// C: `void SV_BroadcastCommand(char *fmt, ...);`
    pub fn SV_BroadcastCommand(fmt: *mut c_char, ...);

    // sv_client.c
    /// C: `char *SV_StatusString(void);`
    pub fn SV_StatusString() -> *mut c_char;
    /// C: `void SV_RefreshUserinfo(void);`
    pub fn SV_RefreshUserinfo();
    /// C: `void SV_GetChallenge(netadr_t from);`
    pub fn SV_GetChallenge(from: netadr_t);
    /// C: `void SV_DirectConnect(netadr_t from);`
    pub fn SV_DirectConnect(from: netadr_t);
    /// C: `void SV_TogglePause(const char *msg);`
    pub fn SV_TogglePause(msg: *const c_char);
    /// C: `void SV_PutClientInServer(edict_t *ent);`
    pub fn SV_PutClientInServer(ent: *mut edict_t);
    /// C: `qboolean SV_ShouldUpdatePing(sv_client_t *cl);`
    pub fn SV_ShouldUpdatePing(cl: *mut sv_client_t) -> qboolean;
    /// C: `const char *SV_GetClientIDString(sv_client_t *cl);`
    pub fn SV_GetClientIDString(cl: *mut sv_client_t) -> *const c_char;
    /// C: `sv_client_t *SV_ClientById(int id);`
    pub fn SV_ClientById(id: i32) -> *mut sv_client_t;
    /// C: `sv_client_t *SV_ClientByName(const char *name);`
    pub fn SV_ClientByName(name: *const c_char) -> *mut sv_client_t;
    /// C: `qboolean SV_SetCurrentClient(sv_client_t *cl);`
    pub fn SV_SetCurrentClient(cl: *mut sv_client_t) -> qboolean;
    /// C: `void SV_FullClientUpdate(sv_client_t *cl, sizebuf_t *msg);`
    pub fn SV_FullClientUpdate(cl: *mut sv_client_t, msg: *mut sizebuf_t);
    /// C: `void SV_FullUpdateMovevars(sv_client_t *cl, sizebuf_t *msg);`
    pub fn SV_FullUpdateMovevars(cl: *mut sv_client_t, msg: *mut sizebuf_t);
    /// C: `void SV_GetPlayerStats(sv_client_t *cl, int *ping, int *packet_loss);`
    pub fn SV_GetPlayerStats(cl: *mut sv_client_t, ping: *mut i32, packet_loss: *mut i32);
    /// C: `qboolean SV_ClientConnect(edict_t *ent, char *userinfo);`
    pub fn SV_ClientConnect(ent: *mut edict_t, userinfo: *mut c_char) -> qboolean;
    /// C: `void SV_ClientThink(sv_client_t *cl, usercmd_t *cmd);`
    pub fn SV_ClientThink(cl: *mut sv_client_t, cmd: *mut usercmd_t);
    /// C: `void SV_ExecuteClientMessage(sv_client_t *cl, sizebuf_t *msg);`
    pub fn SV_ExecuteClientMessage(cl: *mut sv_client_t, msg: *mut sizebuf_t);
    /// C: `void SV_ConnectionlessPacket(netadr_t from, sizebuf_t *msg);`
    pub fn SV_ConnectionlessPacket(from: netadr_t, msg: *mut sizebuf_t);
    /// C: `edict_t *SV_FakeConnect(const char *netname);`
    pub fn SV_FakeConnect(netname: *const c_char) -> *mut edict_t;
    /// C: `void SV_ExecuteClientCommand(sv_client_t *cl, char *s);`
    pub fn SV_ExecuteClientCommand(cl: *mut sv_client_t, s: *mut c_char);
    /// C: `void SV_RunCmd(sv_client_t *cl, usercmd_t *ucmd, int random_seed);`
    pub fn SV_RunCmd(cl: *mut sv_client_t, ucmd: *mut usercmd_t, random_seed: i32);
    /// C: `qboolean SV_IsPlayerIndex(int idx);`
    pub fn SV_IsPlayerIndex(idx: i32) -> qboolean;
    /// C: `void SV_InitClientMove(void);`
    pub fn SV_InitClientMove();
    /// C: `void SV_UpdateServerInfo(void);`
    pub fn SV_UpdateServerInfo();
    /// C: `void SV_EndRedirect(void);`
    pub fn SV_EndRedirect();
    /// C: `void SV_RemoteCommand(netadr_t from, sizebuf_t *msg);`
    pub fn SV_RemoteCommand(from: netadr_t, msg: *mut sizebuf_t);
    /// C: `int SV_CalcPing(sv_client_t *cl);`
    pub fn SV_CalcPing(cl: *mut sv_client_t) -> i32;
    /// C: `void SV_UpdateResourceList(void);`
    pub fn SV_UpdateResourceList();

    // sv_cmds.c
    /// C: `void SV_Status_f(void);`
    pub fn SV_Status_f();
    /// C: `void SV_Newgame_f(void);`
    pub fn SV_Newgame_f();
    /// C: `qboolean SV_SetPlayer(void);`
    pub fn SV_SetPlayer() -> qboolean;

    // sv_custom.c
    /// C: `void SV_ClearCustomizationList(customization_t *pHead);`
    pub fn SV_ClearCustomizationList(pHead: *mut customization_t);
    /// C: `void SV_SendResources(sizebuf_t *msg);`
    pub fn SV_SendResources(msg: *mut sizebuf_t);
    /// C: `int SV_TransferConsistencyInfo(void);`
    pub fn SV_TransferConsistencyInfo() -> i32;

    // sv_frame.c
    /// C: `void SV_WriteFrameToClient(sv_client_t *client, sizebuf_t *msg);`
    pub fn SV_WriteFrameToClient(client: *mut sv_client_t, msg: *mut sizebuf_t);
    /// C: `void SV_BuildClientFrame(sv_client_t *client);`
    pub fn SV_BuildClientFrame(client: *mut sv_client_t);
    /// C: `void SV_InactivateClients(void);`
    pub fn SV_InactivateClients();
    /// C: `void SV_SendMessagesToAll(void);`
    pub fn SV_SendMessagesToAll();
    /// C: `void SV_SkipUpdates(void);`
    pub fn SV_SkipUpdates();

    // sv_game.c
    /// C: `qboolean SV_LoadProgs(const char *name);`
    pub fn SV_LoadProgs(name: *const c_char) -> qboolean;
    /// C: `void SV_UnloadProgs(void);`
    pub fn SV_UnloadProgs();
    /// C: `void SV_FreeEdicts(void);`
    pub fn SV_FreeEdicts();
    /// C: `edict_t *SV_AllocEdict(void);`
    pub fn SV_AllocEdict() -> *mut edict_t;
    /// C: `void SV_FreeEdict(edict_t *pEdict);`
    pub fn SV_FreeEdict(pEdict: *mut edict_t);
    /// C: `void SV_InitEdict(edict_t *pEdict);`
    pub fn SV_InitEdict(pEdict: *mut edict_t);
    /// C: `const char *SV_ClassName(const edict_t *e);`
    pub fn SV_ClassName(e: *const edict_t) -> *const c_char;
    /// C: `void SV_SetModel(edict_t *ent, const char *name);`
    pub fn SV_SetModel(ent: *mut edict_t, name: *const c_char);
    /// C: `void SV_CopyTraceToGlobal(trace_t *trace);`
    pub fn SV_CopyTraceToGlobal(trace: *mut trace_t);
    /// C: `void SV_SetMinMaxSize(edict_t *e, const float *min, const float *max);`
    pub fn SV_SetMinMaxSize(e: *mut edict_t, min: *const f32, max: *const f32);
    /// C: `edict_t* SV_FindEntityByString(edict_t *pStartEdict, const char *pszField, const char *pszValue);`
    pub fn SV_FindEntityByString(pStartEdict: *mut edict_t, pszField: *const c_char, pszValue: *const c_char) -> *mut edict_t;
    /// C: `void SV_PlaybackEventFull(int flags, const edict_t *pInvoker, word eventindex, float delay, float *origin, float *angles, float fparam1, float fparam2, int iparam1, int iparam2, int bparam1, int bparam2);`
    pub fn SV_PlaybackEventFull(flags: i32, pInvoker: *const edict_t, eventindex: word, delay: f32, origin: *mut f32, angles: *mut f32, fparam1: f32, fparam2: f32, iparam1: i32, iparam2: i32, bparam1: i32, bparam2: i32);
    /// C: `void SV_PlaybackReliableEvent(sizebuf_t *msg, word eventindex, float delay, event_args_t *args);`
    pub fn SV_PlaybackReliableEvent(msg: *mut sizebuf_t, eventindex: word, delay: f32, args: *mut event_args_t);
    /// C: `void SV_BaselineForEntity(edict_t *pEdict);`
    pub fn SV_BaselineForEntity(pEdict: *mut edict_t);
    /// C: `void SV_WriteEntityPatch(const char *filename);`
    pub fn SV_WriteEntityPatch(filename: *const c_char);
    /// C: `char *SV_ReadEntityScript(const char *filename, int *flags);`
    pub fn SV_ReadEntityScript(filename: *const c_char, flags: *mut i32) -> *mut c_char;
    /// C: `float SV_AngleMod(float ideal, float current, float speed);`
    pub fn SV_AngleMod(ideal: f32, current: f32, speed: f32) -> f32;
    /// C: `void SV_SpawnEntities(const char *mapname, char *entities);`
    pub fn SV_SpawnEntities(mapname: *const c_char, entities: *mut c_char);
    /// C: `edict_t* SV_AllocPrivateData(edict_t *ent, string_t className);`
    pub fn SV_AllocPrivateData(ent: *mut edict_t, className: string_t) -> *mut edict_t;
    /// C: `string_t SV_AllocString(const char *szValue);`
    pub fn SV_AllocString(szValue: *const c_char) -> string_t;
    /// C: `string_t SV_MakeString(const char *szValue);`
    pub fn SV_MakeString(szValue: *const c_char) -> string_t;
    /// C: `const char *SV_GetString(string_t iString);`
    pub fn SV_GetString(iString: string_t) -> *const c_char;
    /// C: `void SV_SetStringArrayMode(qboolean dynamic);`
    pub fn SV_SetStringArrayMode(dynamic: qboolean);
    /// C: `void SV_EmptyStringPool(void);`
    pub fn SV_EmptyStringPool();
    /// C: `void SV_PrintStr64Stats_f(void);` — только под `#ifdef XASH_64BIT`.
    pub fn SV_PrintStr64Stats_f();
    /// C: `sv_client_t *SV_ClientFromEdict(const edict_t *pEdict, qboolean spawned_only);`
    pub fn SV_ClientFromEdict(pEdict: *const edict_t, spawned_only: qboolean) -> *mut sv_client_t;
    /// C: `void SV_SetClientMaxspeed(sv_client_t *cl, float fNewMaxspeed);`
    pub fn SV_SetClientMaxspeed(cl: *mut sv_client_t, fNewMaxspeed: f32);
    /// C: `int SV_MapIsValid(const char *filename, const char *spawn_entity, const char *landmark_name);`
    pub fn SV_MapIsValid(filename: *const c_char, spawn_entity: *const c_char, landmark_name: *const c_char) -> i32;
    /// C: `void SV_StartSound(edict_t *ent, int chan, const char *sample, float vol, float attn, int flags, int pitch);`
    pub fn SV_StartSound(ent: *mut edict_t, chan: i32, sample: *const c_char, vol: f32, attn: f32, flags: i32, pitch: i32);
    /// C: `void SV_StartSoundEx(edict_t *ent, int chan, const char *sample, float vol, float attn, int flags, int pitch, qboolean excludeSource);`
    pub fn SV_StartSoundEx(ent: *mut edict_t, chan: i32, sample: *const c_char, vol: f32, attn: f32, flags: i32, pitch: i32, excludeSource: qboolean);
    /// C: `void SV_CreateStaticEntity(struct sizebuf_s *msg, sv_static_entity_t *ent);`
    pub fn SV_CreateStaticEntity(msg: *mut sizebuf_s, ent: *mut sv_static_entity_t);
    /// C: `edict_t* pfnPEntityOfEntIndex(int iEntIndex);`
    pub fn pfnPEntityOfEntIndex(iEntIndex: i32) -> *mut edict_t;
    /// C: `int pfnIndexOfEdict(const edict_t *pEdict);`
    pub fn pfnIndexOfEdict(pEdict: *const edict_t) -> i32;
    /// C: `void SV_UpdateBaseVelocity(edict_t *ent);`
    pub fn SV_UpdateBaseVelocity(ent: *mut edict_t);
    /// C: `byte *pfnSetFatPVS(const float *org);`
    pub fn pfnSetFatPVS(org: *const f32) -> *mut byte;
    /// C: `byte *pfnSetFatPAS(const float *org);`
    pub fn pfnSetFatPAS(org: *const f32) -> *mut byte;
    /// C: `int pfnPrecacheModel(const char *s);`
    pub fn pfnPrecacheModel(s: *const c_char) -> i32;
    /// C: `int pfnNumberOfEntities(void);`
    pub fn pfnNumberOfEntities() -> i32;
    /// C: `int pfnDropToFloor(edict_t* e);`
    pub fn pfnDropToFloor(e: *mut edict_t) -> i32;
    /// C: `void SV_RestartStaticEnts(void);`
    pub fn SV_RestartStaticEnts();

    // sv_save.c
    /// C: `void SV_ClearSaveDir(void);`
    pub fn SV_ClearSaveDir();
    /// C: `void SV_SaveGame(const char *pName);`
    pub fn SV_SaveGame(pName: *const c_char);
    /// C: `qboolean SV_LoadGame(const char *pName);`
    pub fn SV_LoadGame(pName: *const c_char) -> qboolean;
    /// C: `void SV_ChangeLevel(qboolean loadfromsavedgame, const char *mapname, const char *start);`
    pub fn SV_ChangeLevel(loadfromsavedgame: qboolean, mapname: *const c_char, start: *const c_char);
    /// C: `int SV_LoadGameState(char const *level, qboolean createPlayers);`
    pub fn SV_LoadGameState(level: *const c_char, createPlayers: qboolean) -> i32;
    /// C: `void SV_LoadAdjacentEnts(const char *pOldLevel, const char *pLandmarkName);`
    pub fn SV_LoadAdjacentEnts(pOldLevel: *const c_char, pLandmarkName: *const c_char);
    /// C: `const char *SV_GetLatestSave(void);`
    pub fn SV_GetLatestSave() -> *const c_char;
    /// C: `void SV_InitSaveRestore(void);`
    pub fn SV_InitSaveRestore();

    // sv_pmove.c
    /// C: `void SV_GetTrueOrigin(sv_client_t *cl, int edictnum, vec3_t origin);`
    pub fn SV_GetTrueOrigin(cl: *mut sv_client_t, edictnum: i32, origin: *mut f32);
    /// C: `void SV_GetTrueMinMax(sv_client_t *cl, int edictnum, vec3_t mins, vec3_t maxs);`
    pub fn SV_GetTrueMinMax(cl: *mut sv_client_t, edictnum: i32, mins: *mut f32, maxs: *mut f32);

    // sv_world.c
    /// C: `void SV_ClearWorld(void);`
    pub fn SV_ClearWorld();
    /// C: `void SV_UnlinkEdict(edict_t *ent);`
    pub fn SV_UnlinkEdict(ent: *mut edict_t);
    /// C: `qboolean SV_HeadnodeVisible(mnode_t *node, byte *visbits, int *lastleaf);`
    pub fn SV_HeadnodeVisible(node: *mut mnode_t, visbits: *mut byte, lastleaf: *mut i32) -> qboolean;
    /// C: `void SV_ClipMoveToEntity(edict_t *ent, const vec3_t start, vec3_t mins, vec3_t maxs, const vec3_t end, trace_t *trace);`
    pub fn SV_ClipMoveToEntity(ent: *mut edict_t, start: *const f32, mins: *mut f32, maxs: *mut f32, end: *const f32, trace: *mut trace_t);
    /// C: `void SV_CustomClipMoveToEntity(edict_t *ent, const vec3_t start, vec3_t mins, vec3_t maxs, const vec3_t end, trace_t *trace);`
    pub fn SV_CustomClipMoveToEntity(ent: *mut edict_t, start: *const f32, mins: *mut f32, maxs: *mut f32, end: *const f32, trace: *mut trace_t);
    /// C: `trace_t SV_TraceHull(edict_t *ent, int hullNum, const vec3_t start, vec3_t mins, vec3_t maxs, const vec3_t end);`
    pub fn SV_TraceHull(ent: *mut edict_t, hullNum: i32, start: *const f32, mins: *mut f32, maxs: *mut f32, end: *const f32) -> trace_t;
    /// C: `trace_t SV_Move(const vec3_t start, vec3_t mins, vec3_t maxs, const vec3_t end, int type, edict_t *e);`
    pub fn SV_Move(start: *const f32, mins: *mut f32, maxs: *mut f32, end: *const f32, type_: i32, e: *mut edict_t) -> trace_t;
    /// C: `trace_t SV_MoveNoEnts(const vec3_t start, vec3_t mins, vec3_t maxs, const vec3_t end, int type, edict_t *e);`
    pub fn SV_MoveNoEnts(start: *const f32, mins: *mut f32, maxs: *mut f32, end: *const f32, type_: i32, e: *mut edict_t) -> trace_t;
    /// C: `const char *SV_TraceTexture(edict_t *ent, const vec3_t start, const vec3_t end);`
    pub fn SV_TraceTexture(ent: *mut edict_t, start: *const f32, end: *const f32) -> *const c_char;
    /// C: `msurface_t *SV_TraceSurface(edict_t *ent, const vec3_t start, const vec3_t end);`
    pub fn SV_TraceSurface(ent: *mut edict_t, start: *const f32, end: *const f32) -> *mut msurface_t;
    /// C: `trace_t SV_MoveToss(edict_t *tossent, edict_t *ignore);`
    pub fn SV_MoveToss(tossent: *mut edict_t, ignore: *mut edict_t) -> trace_t;
    /// C: `void SV_LinkEdict(edict_t *ent, qboolean touch_triggers);`
    pub fn SV_LinkEdict(ent: *mut edict_t, touch_triggers: qboolean);
    /// C: `void SV_TouchLinks(edict_t *ent, areanode_t *node);`
    pub fn SV_TouchLinks(ent: *mut edict_t, node: *mut areanode_t);
    /// C: `int SV_TruePointContents(const vec3_t p);`
    pub fn SV_TruePointContents(p: *const f32) -> i32;
    /// C: `int SV_PointContents(const vec3_t p);`
    pub fn SV_PointContents(p: *const f32) -> i32;
    /// C: `void SV_RunLightStyles(void);`
    pub fn SV_RunLightStyles();
    /// C: `void SV_SetLightStyle(int style, const char* s, float f);`
    pub fn SV_SetLightStyle(style: i32, s: *const c_char, f: f32);
    /// C: `const char *SV_GetLightStyle(int style);`
    pub fn SV_GetLightStyle(style: i32) -> *const c_char;
    /// C: `int SV_LightForEntity(edict_t *pEdict);`
    pub fn SV_LightForEntity(pEdict: *mut edict_t) -> i32;
    /// C: `void SV_ClearPhysEnts(void);`
    pub fn SV_ClearPhysEnts();

    // sv_log.c
    /// C: `void Log_Printf(const char *fmt, ...);`
    pub fn Log_Printf(fmt: *const c_char, ...);
    /// C: `void Log_PrintServerVars(void);`
    pub fn Log_PrintServerVars();
    /// C: `void Log_Close(void);`
    pub fn Log_Close();
    /// C: `void Log_Open(void);`
    pub fn Log_Open();
    /// C: `void Log_InitCvars(void);`
    pub fn Log_InitCvars();
    /// C: `void SV_SetLogAddress_f(void);`
    pub fn SV_SetLogAddress_f();
    /// C: `void SV_ServerLog_f(void);`
    pub fn SV_ServerLog_f();

    // sv_filter.c
    /// C: `void SV_InitFilter(void);`
    pub fn SV_InitFilter();
    /// C: `void SV_ShutdownFilter(void);`
    pub fn SV_ShutdownFilter();
    /// C: `qboolean SV_CheckIP(netadr_t *adr);`
    pub fn SV_CheckIP(adr: *mut netadr_t) -> qboolean;
    /// C: `qboolean SV_CheckID(const char *id);`
    pub fn SV_CheckID(id: *const c_char) -> qboolean;
}
