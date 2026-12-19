//! Порт `xash3d/engine/physint.h` (115 строк) — Server Physics Interface.
//!
//! Оригинал: константы, `areanode_t`, две interface-struct'ы с
//! function-pointer полями (`server_physics_api_t`, `physics_interface_t`).
//! Порядок полей и типы сохранены 1-в-1 (`#[repr(C)]`), C-имена полей — как есть.
//!
//! # Function pointers / SAFETY
//! Каждое C function-pointer поле портировано как
//! `Option<unsafe extern "C" fn(..)>`: тот же размер, что голый указатель
//! в C, `None` <=> NULL. Вызывающий обязан убедиться, что:
//! - указатель не NULL (или поле == `None`) перед вызовом;
//! - все `*mut`/`*const` аргументы валидны и живут дольше вызова, а
//!   `*mut c_float`-аргументы (`mins`/`maxs` в `Clip*`) допускают запись;
//! - edict/указатели принадлежат движку/вызывающей стороне по контракту C;
//! - для variadic-колбэков (`pfnHost_Error`, `Con_NPrintf`, `Con_NXPrintf`)
//!   добавляемые аргументы соответствуют `...`/`%`-формату вызываемого;
//! - `qboolean` передаётся как [`qboolean`] (`False`=0/`True`=1, 4 байта),
//!   не как Rust `bool` (1 байт).
//!
//! # Зависимые типы (локально, integrator: dedup)
//! - `xash3d_types.h`: [`byte`], [`qboolean`].
//! - `common/const.h`: [`string_t`] (`int`), [`link_s`]/[`link_t`] (реальное
//!   определение: `prev`/`next`), [`trace_t`] — только за указателем, поэтому
//!   opaque (полное определение — в `const.h`, integrator: заменить).
//! - `engine/edict.h`: [`edict_s`]/[`edict_t`] — opaque, только за указателями.
//! - opaque, только за указателями: [`triangleapi_s`], [`con_nprint_s`],
//!   [`msurface_s`], [`physent_s`], [`pmtrace_s`], [`SAVERESTOREDATA`],
//!   [`decallist_s`]. Полные определения живут в своих хедерах
//!   (integrator: dedup/map на реальные типы).
//!
//! `vec3_t`/Vec3 в этом файле не встречается: все векторы — `const float *`
//! / `float *`, сохранены как [`c_float`]-указатели.

#![allow(non_camel_case_types, non_snake_case)]

use std::os::raw::{c_char, c_double, c_float, c_int, c_uint, c_void};

// ---- constants (physint.h) ----

/// C: `SV_PHYSICS_INTERFACE_VERSION` = 6. Версия интерфейса заморожена.
pub const SV_PHYSICS_INTERFACE_VERSION: c_int = 6;

/// C: `ADDRESS_OF_AREA` = 8 — смещение поля `area` (`link_t`) в `edict_t`
/// (`qboolean free` 4 + `int serialnumber` 4).
pub const ADDRESS_OF_AREA: c_int = 8;

/// C: `SERVER_DEAD` = 0 — значение, возвращаемое `pfnServerState`.
pub const SERVER_DEAD: c_int = 0;
/// C: `SERVER_LOADING` = 1.
pub const SERVER_LOADING: c_int = 1;
/// C: `SERVER_ACTIVE` = 2.
pub const SERVER_ACTIVE: c_int = 2;

// ---- dep types: xash3d_types.h / const.h (integrator: dedup) ----

/// C: `typedef unsigned char byte;` (xash3d_types.h).
pub type byte = u8;

/// C: `typedef enum { false, true } qboolean;` (xash3d_types.h, 4 байта).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum qboolean {
    #[default]
    False = 0,
    True = 1,
}

/// C enum variant: `false` (0).
pub const FALSE: qboolean = qboolean::False;
/// C enum variant: `true` (1).
pub const TRUE: qboolean = qboolean::True;

impl From<bool> for qboolean {
    fn from(b: bool) -> Self {
        if b { qboolean::True } else { qboolean::False }
    }
}
impl From<qboolean> for bool {
    fn from(q: qboolean) -> Self {
        q == qboolean::True
    }
}

/// C: `typedef int string_t;` (common/const.h).
pub type string_t = c_int;

/// C: `struct link_s { struct link_s *prev, *next; } link_t;` (common/const.h).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct link_s {
    pub prev: *mut link_s,
    pub next: *mut link_s,
}
/// C: `link_t`.
pub type link_t = link_s;

// ---- opaque pointer-only dep types (integrator: dedup) ----

macro_rules! opaque {
    ($name:ident, $doc:literal) => {
        #[doc = $doc]
        #[repr(C)]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
        pub struct $name {
            pub _private: [u8; 0],
        }
    };
}

opaque!(edict_s, "C: `struct edict_s` (engine/edict.h) — opaque, только за указателем.");
/// C: `edict_t` = `struct edict_s`.
pub type edict_t = edict_s;

opaque!(triangleapi_s, "C: `struct triangleapi_s` (common/triangleapi.h) — opaque.");
opaque!(con_nprint_s, "C: `struct con_nprint_s` (common/con_nprint.h) — opaque.");
opaque!(msurface_s, "C: `struct msurface_s` (common/com_model.h) — opaque.");
opaque!(physent_s, "C: `struct physent_s` (pm_shared) — opaque.");
opaque!(pmtrace_s, "C: `struct pmtrace_s` (common/pmtrace.h) — opaque.");
/// C: `pmtrace_t` = `struct pmtrace_s`.
pub type pmtrace_t = pmtrace_s;
opaque!(trace_t, "C: `trace_t` (common/const.h, анонимный struct) — opaque, только за указателем.");
opaque!(SAVERESTOREDATA, "C: `SAVERESTOREDATA` (engine/eiface.h) — opaque, только за указателем.");
opaque!(decallist_s, "C: `struct decallist_s` (common/render_api.h) — opaque.");

// ---- STRUCT_FROM_LINK / EDICT_FROM_AREA (physint.h macros) ----

/// Порт C-макроса `STRUCT_FROM_LINK(l, t, m)`:
/// `((t *)((byte *)l - (int)&(((t *)0)->m)))` — указатель на контейнер по
/// указателю на поле-связку и смещению поля внутри контейнера.
///
/// # Safety
/// `l` должен указывать на поле `link_s` внутри живого объекта типа `T`,
/// а `member_offset` — быть точным смещением этого поля в `T`.
pub unsafe fn struct_from_link<T>(l: *mut link_s, member_offset: usize) -> *mut T {
    // SAFETY: контракт caller'а выше.
    unsafe { (l as *mut u8).sub(member_offset) as *mut T }
}

/// Порт C-макроса `EDICT_FROM_AREA(l)`:
/// `STRUCT_FROM_LINK(l, edict_t, area)` — при этом в C используется
/// [`ADDRESS_OF_AREA`] (8), актуальное пока раскладка `edict_t` не менялась.
///
/// # Safety
/// `l` должен указывать на поле `area` живого `edict_t`.
pub unsafe fn edict_from_area(l: *mut link_s) -> *mut edict_s {
    // SAFETY: см. контракт выше; смещение — ADDRESS_OF_AREA.
    unsafe { struct_from_link(l, ADDRESS_OF_AREA as usize) }
}

// ---- areanode_t (physint.h) ----

/// C: `struct areanode_s { int axis; float dist; struct areanode_s *children[2];
/// link_t trigger_edicts, solid_edicts, water_edicts; } areanode_t;`
/// `axis == -1` — leaf node.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct areanode_s {
    pub axis: c_int,
    pub dist: c_float,
    pub children: [*mut areanode_s; 2],
    pub trigger_edicts: link_t,
    pub solid_edicts: link_t,
    pub water_edicts: link_t,
}
/// C: `areanode_t`.
pub type areanode_t = areanode_s;

// ---- server_physics_api_t (physint.h) ----

/// C: `struct server_physics_api_s`.
/// Только добавлять новые функции в конец; версия интерфейса заморожена на 6.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct server_physics_api_s {
    /// unlink edict from old position and link onto new
    /// C: `void (*pfnLinkEdict)(edict_t *ent, qboolean touch_triggers);`
    pub pfnLinkEdict: Option<unsafe extern "C" fn(*mut edict_s, qboolean)>,
    /// unclamped. C: `double (*pfnGetServerTime)(void);`
    pub pfnGetServerTime: Option<unsafe extern "C" fn() -> c_double>,
    /// unclamped. C: `double (*pfnGetFrameTime)(void);`
    pub pfnGetFrameTime: Option<unsafe extern "C" fn() -> c_double>,
    /// C: `void *(*pfnGetModel)(int modelindex);`
    pub pfnGetModel: Option<unsafe extern "C" fn(c_int) -> *mut c_void>,
    /// BSP tree for all physic entities.
    /// C: `areanode_t *(*pfnGetHeadnode)(void);`
    pub pfnGetHeadnode: Option<unsafe extern "C" fn() -> *mut areanode_s>,
    /// C: `int (*pfnServerState)(void);` — возвращает SERVER_DEAD/LOADING/ACTIVE.
    pub pfnServerState: Option<unsafe extern "C" fn() -> c_int>,
    /// cause Host Error. C: `void (*pfnHost_Error)(const char *error, ...);`
    pub pfnHost_Error: Option<unsafe extern "C" fn(*const c_char, ...)>,
    /// draw collisions etc. Only for local system.
    /// C: `struct triangleapi_s *pTriAPI;`
    pub pTriAPI: *mut triangleapi_s,
    /// C: `int (*pfnDrawConsoleString)(int x, int y, char *string);`
    pub pfnDrawConsoleString: Option<unsafe extern "C" fn(c_int, c_int, *mut c_char) -> c_int>,
    /// C: `void (*pfnDrawSetTextColor)(float r, float g, float b);`
    pub pfnDrawSetTextColor: Option<unsafe extern "C" fn(c_float, c_float, c_float)>,
    /// C: `void (*pfnDrawConsoleStringLen)(const char *string, int *length, int *height);`
    pub pfnDrawConsoleStringLen: Option<unsafe extern "C" fn(*const c_char, *mut c_int, *mut c_int)>,
    /// C: `void (*Con_NPrintf)(int pos, char *fmt, ...);`
    pub Con_NPrintf: Option<unsafe extern "C" fn(c_int, *mut c_char, ...)>,
    /// C: `void (*Con_NXPrintf)(struct con_nprint_s *info, char *fmt, ...);`
    pub Con_NXPrintf: Option<unsafe extern "C" fn(*mut con_nprint_s, *mut c_char, ...)>,
    /// read custom appearance for selected lightstyle.
    /// C: `const char *(*pfnGetLightStyle)(int style);`
    pub pfnGetLightStyle: Option<unsafe extern "C" fn(c_int) -> *const c_char>,
    /// C: `void (*pfnUpdateFogSettings)(unsigned int packed_fog);`
    pub pfnUpdateFogSettings: Option<unsafe extern "C" fn(c_uint)>,
    /// C: `char **(*pfnGetFilesList)(const char *pattern, int *numFiles, int gamedironly);`
    pub pfnGetFilesList: Option<unsafe extern "C" fn(*const c_char, *mut c_int, c_int) -> *mut *mut c_char>,
    /// C: `struct msurface_s *(*pfnTraceSurface)(edict_t *pTextureEntity, const float *v1, const float *v2);`
    pub pfnTraceSurface: Option<unsafe extern "C" fn(*mut edict_s, *const c_float, *const c_float) -> *mut msurface_s>,
    /// C: `const byte *(*pfnGetTextureData)(unsigned int texnum);`
    pub pfnGetTextureData: Option<unsafe extern "C" fn(c_uint) -> *const byte>,
    // static allocations
    /// C: `void *(*pfnMemAlloc)(size_t cb, const char *filename, const int fileline);`
    pub pfnMemAlloc: Option<unsafe extern "C" fn(usize, *const c_char, c_int) -> *mut c_void>,
    /// C: `void (*pfnMemFree)(void *mem, const char *filename, const int fileline);`
    pub pfnMemFree: Option<unsafe extern "C" fn(*mut c_void, *const c_char, c_int)>,
}
/// C: `server_physics_api_t`.
pub type server_physics_api_t = server_physics_api_s;

// ---- physics_interface_t (physint.h) ----

/// C: `struct physics_interface_s`.
/// Только добавлять новые функции в конец; версия интерфейса заморожена на 6.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct physics_interface_s {
    pub version: c_int,
    /// passed through pfnCreate (0 is attempt to create, -1 is reject)
    /// C: `int (*SV_CreateEntity)(edict_t *pent, const char *szName);`
    pub SV_CreateEntity: Option<unsafe extern "C" fn(*mut edict_s, *const c_char) -> c_int>,
    /// run custom physics for each entity (return 0 to use built-in engine physic)
    /// C: `int (*SV_PhysicsEntity)(edict_t *pEntity);`
    pub SV_PhysicsEntity: Option<unsafe extern "C" fn(*mut edict_s) -> c_int>,
    /// spawn entities with internal mod function e.g. for re-arrange spawn order
    /// (0 - use engine parser, 1 - use mod parser)
    /// C: `int (*SV_LoadEntities)(const char *mapname, char *entities);`
    pub SV_LoadEntities: Option<unsafe extern "C" fn(*const c_char, *mut c_char) -> c_int>,
    /// update conveyor belt for clients
    /// C: `void (*SV_UpdatePlayerBaseVelocity)(edict_t *ent);`
    pub SV_UpdatePlayerBaseVelocity: Option<unsafe extern "C" fn(*mut edict_s)>,
    /// The game .dll should return 1 if save game should be allowed
    /// C: `int (*SV_AllowSaveGame)(void);`
    pub SV_AllowSaveGame: Option<unsafe extern "C" fn() -> c_int>,
    // ONLY ADD NEW FUNCTIONS TO THE END OF THIS STRUCT.  INTERFACE VERSION IS FROZEN AT 6
    /// override trigger area checking and touching
    /// C: `int (*SV_TriggerTouch)(edict_t *pent, edict_t *trigger);`
    pub SV_TriggerTouch: Option<unsafe extern "C" fn(*mut edict_s, *mut edict_s) -> c_int>,
    /// some engine features can be enabled only through this function
    /// C: `unsigned int (*SV_CheckFeatures)(void);`
    pub SV_CheckFeatures: Option<unsafe extern "C" fn() -> c_uint>,
    /// used for draw debug collisions for custom physic engine etc
    /// C: `void (*DrawDebugTriangles)(void);`
    pub DrawDebugTriangles: Option<unsafe extern "C" fn()>,
    /// used for draw debug overlay (textured)
    /// C: `void (*DrawNormalTriangles)(void);`
    pub DrawNormalTriangles: Option<unsafe extern "C" fn()>,
    /// used for draw debug messages (2d mode)
    /// C: `void (*DrawOrthoTriangles)(void);`
    pub DrawOrthoTriangles: Option<unsafe extern "C" fn()>,
    /// tracing entities with SOLID_CUSTOM mode on a server (not used by pmove code)
    /// C: `void (*ClipMoveToEntity)(edict_t *ent, const float *start, float *mins, float *maxs, const float *end, trace_t *trace);`
    pub ClipMoveToEntity: Option<unsafe extern "C" fn(*mut edict_s, *const c_float, *mut c_float, *mut c_float, *const c_float, *mut trace_t)>,
    /// tracing entities with SOLID_CUSTOM mode on a server (only used by pmove code)
    /// C: `void (*ClipPMoveToEntity)(struct physent_s *pe, const float *start, float *mins, float *maxs, const float *end, struct pmtrace_s *tr);`
    pub ClipPMoveToEntity: Option<unsafe extern "C" fn(*mut physent_s, *const c_float, *mut c_float, *mut c_float, *const c_float, *mut pmtrace_s)>,
    /// called at end the frame of SV_Physics call
    /// C: `void (*SV_EndFrame)(void);`
    pub SV_EndFrame: Option<unsafe extern "C" fn()>,
    /// called through save\restore process
    /// C: `void (*pfnCreateEntitiesInTransitionList)(SAVERESTOREDATA *, int levelMask);`
    pub pfnCreateEntitiesInTransitionList: Option<unsafe extern "C" fn(*mut SAVERESTOREDATA, c_int)>,
    /// called through save\restore process
    /// C: `void (*pfnCreateEntitiesInRestoreList)(SAVERESTOREDATA *, int createPlayers);`
    pub pfnCreateEntitiesInRestoreList: Option<unsafe extern "C" fn(*mut SAVERESTOREDATA, c_int)>,
    /// allocate custom string (e.g. using user implementation of stringtable, not engine strings)
    /// C: `string_t (*pfnAllocString)(const char *szValue);`
    pub pfnAllocString: Option<unsafe extern "C" fn(*const c_char) -> string_t>,
    /// make custom string (e.g. using user implementation of stringtable, not engine strings)
    /// C: `string_t (*pfnMakeString)(const char *szValue);`
    pub pfnMakeString: Option<unsafe extern "C" fn(*const c_char) -> string_t>,
    /// read custom string (e.g. using user implementation of stringtable, not engine strings)
    /// C: `const char *(*pfnGetString)(string_t iString);`
    pub pfnGetString: Option<unsafe extern "C" fn(string_t) -> *const c_char>,
    /// helper for restore custom decals that have custom message (e.g. Paranoia)
    /// C: `int (*pfnRestoreDecal)(struct decallist_s *entry, edict_t *pEdict, qboolean adjacent);`
    pub pfnRestoreDecal: Option<unsafe extern "C" fn(*mut decallist_s, *mut edict_s, qboolean) -> c_int>,
}
/// C: `physics_interface_t`.
pub type physics_interface_t = physics_interface_s;
