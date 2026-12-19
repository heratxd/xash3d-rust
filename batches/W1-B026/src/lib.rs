//! Порт `xash3d/common/r_studioint.h` (154 строки) — studio interfaces.
//!
//! Оригинал: 2 константы версий и 4 структуры-таблицы колбэков:
//! [`engine_studio_api_t`] (46 function-pointer полей, клиентский
//! рендер), [`server_studio_api_t`] (4 поля, серверный минимум),
//! [`r_studio_interface_t`] (`version` + 2 draw-колбэка) и
//! [`sv_blending_interface_t`] (`version` + `SV_StudioSetupBones`).
//!
//! Соответствие C → Rust:
//! - `int` → [`c_int`], `float` → [`c_float`], `double` → [`c_double`],
//!   `size_t` → `usize`, `char *` → `*mut c_char`,
//!   `const char *` → `*const c_char`, `void *` → `*mut c_void`;
//! - каждый function-pointer → `Option<unsafe extern "C" fn(...)>`
//!   (в C nullable-указатель; `Option` сохраняет размер указателя
//!   и делает отсутствие колбэка явным `None`);
//! - `float****` → `*mut *mut *mut *mut c_float` (и т.д. для `***`).
//! - `const vec3_t angles/origin` в `SV_StudioSetupBones`: в C параметр
//!   вида `vec_t[3]` затухает (decay) в указатель, поэтому здесь
//!   `*const vec3_t` — тот же ABI, что у C-реализации.
//!
//! # SAFETY
//! Все поля-колбэки — `unsafe extern "C" fn`. Вызывающий обязан:
//! - проверять `Some(...)` перед вызовом (в C — non-null проверка);
//! - передавать валидные C-строки (`*const c_char`/`*mut c_char`),
//!   не-null out-указатели (`*mut c_int`, `*mut c_float`, `**` и т.д.)
//!   и живые `model_s`/`cl_entity_s`/`entity_state_s`/`alight_s`/
//!   `cache_user_s`/`cvar_s`/`player_info_s`/`edict_t` на время вызова;
//! - вызываемая сторона обязана соблюдать C ABI и не хранить
//!   переданные указатели дольше вызова, если C-сторона этого не делает.
//!
//! Dep-типы (`cache_user_s`, `model_s`, `cl_entity_s`, `player_info_s`,
//! `entity_state_s`, `cvar_s`, `alight_s`, `edict_s`) нужны только за
//! указателями, поэтому здесь — локальные минимальные opaque-заглушки,
//! помеченные `integrator: dedup` (полные определения живут в их
//! владельческих заголовках: `com_model.h`, `cl_entity.h`,
//! `entity_state.h`, `cvardef.h`, `const.h`).

#![allow(non_camel_case_types, non_snake_case)]

use std::os::raw::{c_char, c_double, c_float, c_int, c_void};

/// C: `#define STUDIO_INTERFACE_VERSION 1`
pub const STUDIO_INTERFACE_VERSION: c_int = 1;

/// C: `#define SV_BLENDING_INTERFACE_VERSION 1`
pub const SV_BLENDING_INTERFACE_VERSION: c_int = 1;

// ---- базовые типы из xash3d_types.h (DEDUP wave1D: canonical xtypes) ----
// DEDUP wave1D: `byte=u8`, `vec_t=f32`, `matrix3x4=[f32; 12]` (flat,
// row-major; C `matrix3x4[3][4]` — 12 `f32`, 48 байт), canonical
// `Vec3{x,y,z:f32}` repr(C) + `vec3_t = Vec3` из xtypes — все идентичны
// локальным (та же форма полей/`new`). Локальные определения и struct-impl
// удалены, лишних inherent-impl сверх канона нет.
pub use xtypes::{byte, matrix3x4, vec_t, Vec3, vec3_t};

// ---- opaque pointer-only stubs (integrator: dedup) ----

macro_rules! opaque {
    ($name:ident, $c:literal) => {
        #[doc = concat!("Opaque placeholder for C `", $c, "` (integrator: dedup).")]
        #[repr(C)]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
        pub struct $name {
            pub _private: [u8; 0],
        }
    };
}

opaque!(cache_user_s, "struct cache_user_s");
opaque!(model_s, "struct model_s");
opaque!(cl_entity_s, "struct cl_entity_s");
opaque!(player_info_s, "struct player_info_s");
opaque!(entity_state_s, "struct entity_state_s");
opaque!(cvar_s, "struct cvar_s");
opaque!(alight_s, "struct alight_s");
opaque!(edict_s, "struct edict_s");

/// C-typedef aliases used by owning headers (integrator: dedup).
pub type cache_user_t = cache_user_s;
/// C-typedef alias (integrator: dedup).
pub type model_t = model_s;
/// C-typedef alias (integrator: dedup).
pub type cl_entity_t = cl_entity_s;
/// C-typedef alias (integrator: dedup).
pub type player_info_t = player_info_s;
/// C-typedef alias (integrator: dedup).
pub type entity_state_t = entity_state_s;
/// C-typedef alias (integrator: dedup).
pub type cvar_t = cvar_s;
/// C-typedef alias (integrator: dedup).
pub type alight_t = alight_s;
/// C-typedef alias (integrator: dedup).
pub type edict_t = edict_s;

/// Original C: `typedef struct engine_studio_api_s { ... } engine_studio_api_t;`
///
/// Порядок, типы и const-ness полей сохранены точно как в C (46 полей).
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct engine_studio_api_t {
    /// C: `void *(*Mem_Calloc)(int number, size_t size);`
    pub Mem_Calloc: Option<unsafe extern "C" fn(c_int, usize) -> *mut c_void>,
    /// C: `void *(*Cache_Check)(struct cache_user_s *c);`
    pub Cache_Check:
        Option<unsafe extern "C" fn(*mut cache_user_s) -> *mut c_void>,
    /// C: `void (*LoadCacheFile)(char *path, struct cache_user_s *cu);`
    pub LoadCacheFile:
        Option<unsafe extern "C" fn(*mut c_char, *mut cache_user_s)>,
    /// C: `struct model_s *(*Mod_ForName)(const char *name, int crash_if_missing);`
    pub Mod_ForName:
        Option<unsafe extern "C" fn(*const c_char, c_int) -> *mut model_s>,
    /// C: `void *(*Mod_Extradata)(struct model_s *mod);`
    pub Mod_Extradata:
        Option<unsafe extern "C" fn(*mut model_s) -> *mut c_void>,
    /// C: `struct model_s *(*GetModelByIndex)(int index);`
    pub GetModelByIndex: Option<unsafe extern "C" fn(c_int) -> *mut model_s>,
    /// C: `struct cl_entity_s *(*GetCurrentEntity)(void);`
    pub GetCurrentEntity: Option<unsafe extern "C" fn() -> *mut cl_entity_s>,
    /// C: `struct player_info_s *(*PlayerInfo)(int index);`
    pub PlayerInfo: Option<unsafe extern "C" fn(c_int) -> *mut player_info_s>,
    /// C: `struct entity_state_s *(*GetPlayerState)(int index);`
    pub GetPlayerState:
        Option<unsafe extern "C" fn(c_int) -> *mut entity_state_s>,
    /// C: `struct cl_entity_s *(*GetViewEntity)(void);`
    pub GetViewEntity: Option<unsafe extern "C" fn() -> *mut cl_entity_s>,
    /// C: `void (*GetTimes)(int *framecount, double *current, double *old);`
    pub GetTimes:
        Option<unsafe extern "C" fn(*mut c_int, *mut c_double, *mut c_double)>,
    /// C: `struct cvar_s *(*GetCvar)(const char *name);`
    pub GetCvar: Option<unsafe extern "C" fn(*const c_char) -> *mut cvar_s>,
    /// C: `void (*GetViewInfo)(float *origin, float *upv, float *rightv, float *vpnv);`
    pub GetViewInfo: Option<
        unsafe extern "C" fn(*mut c_float, *mut c_float, *mut c_float, *mut c_float),
    >,
    /// C: `struct model_s *(*GetChromeSprite)(void);`
    pub GetChromeSprite: Option<unsafe extern "C" fn() -> *mut model_s>,
    /// C: `void (*GetModelCounters)(int **s, int **a);`
    pub GetModelCounters:
        Option<unsafe extern "C" fn(*mut *mut c_int, *mut *mut c_int)>,
    /// C: `void (*GetAliasScale)(float *x, float *y);`
    pub GetAliasScale:
        Option<unsafe extern "C" fn(*mut c_float, *mut c_float)>,

    /// C: `float ****(*StudioGetBoneTransform)(void);`
    pub StudioGetBoneTransform:
        Option<unsafe extern "C" fn() -> *mut *mut *mut *mut c_float>,
    /// C: `float ****(*StudioGetLightTransform)(void);`
    pub StudioGetLightTransform:
        Option<unsafe extern "C" fn() -> *mut *mut *mut *mut c_float>,
    /// C: `float ***(*StudioGetAliasTransform)(void);`
    pub StudioGetAliasTransform:
        Option<unsafe extern "C" fn() -> *mut *mut *mut c_float>,
    /// C: `float ***(*StudioGetRotationMatrix)(void);`
    pub StudioGetRotationMatrix:
        Option<unsafe extern "C" fn() -> *mut *mut *mut c_float>,

    /// C: `void (*StudioSetupModel)(int bodypart, void **ppbodypart, void **ppsubmodel);`
    pub StudioSetupModel: Option<
        unsafe extern "C" fn(c_int, *mut *mut c_void, *mut *mut c_void),
    >,
    /// C: `int (*StudioCheckBBox)(void);`
    pub StudioCheckBBox: Option<unsafe extern "C" fn() -> c_int>,
    /// C: `void (*StudioDynamicLight)(struct cl_entity_s *ent, struct alight_s *plight);`
    pub StudioDynamicLight:
        Option<unsafe extern "C" fn(*mut cl_entity_s, *mut alight_s)>,
    /// C: `void (*StudioEntityLight)(struct alight_s *plight);`
    pub StudioEntityLight: Option<unsafe extern "C" fn(*mut alight_s)>,
    /// C: `void (*StudioSetupLighting)(struct alight_s *plighting);`
    pub StudioSetupLighting: Option<unsafe extern "C" fn(*mut alight_s)>,

    /// C: `void (*StudioDrawPoints)(void);`
    pub StudioDrawPoints: Option<unsafe extern "C" fn()>,
    /// C: `void (*StudioDrawHulls)(void);`
    pub StudioDrawHulls: Option<unsafe extern "C" fn()>,
    /// C: `void (*StudioDrawAbsBBox)(void);`
    pub StudioDrawAbsBBox: Option<unsafe extern "C" fn()>,
    /// C: `void (*StudioDrawBones)(void);`
    pub StudioDrawBones: Option<unsafe extern "C" fn()>,
    /// C: `void (*StudioSetupSkin)(void *ptexturehdr, int index);`
    pub StudioSetupSkin: Option<unsafe extern "C" fn(*mut c_void, c_int)>,
    /// C: `void (*StudioSetRemapColors)(int top, int bottom);`
    pub StudioSetRemapColors: Option<unsafe extern "C" fn(c_int, c_int)>,
    /// C: `struct model_s *(*SetupPlayerModel)(int index);`
    pub SetupPlayerModel: Option<unsafe extern "C" fn(c_int) -> *mut model_s>,
    /// C: `void (*StudioClientEvents)(void);`
    pub StudioClientEvents: Option<unsafe extern "C" fn()>,
    /// C: `int (*GetForceFaceFlags)(void);`
    pub GetForceFaceFlags: Option<unsafe extern "C" fn() -> c_int>,
    /// C: `void (*SetForceFaceFlags)(int flags);`
    pub SetForceFaceFlags: Option<unsafe extern "C" fn(c_int)>,
    /// C: `void (*StudioSetHeader)(void *header);`
    pub StudioSetHeader: Option<unsafe extern "C" fn(*mut c_void)>,
    /// C: `void (*SetRenderModel)(struct model_s *model);`
    pub SetRenderModel: Option<unsafe extern "C" fn(*mut model_s)>,

    /// C: `void (*SetupRenderer)(int rendermode);`
    pub SetupRenderer: Option<unsafe extern "C" fn(c_int)>,
    /// C: `void (*RestoreRenderer)(void);`
    pub RestoreRenderer: Option<unsafe extern "C" fn()>,

    /// C: `void (*SetChromeOrigin)(void);`
    pub SetChromeOrigin: Option<unsafe extern "C" fn()>,

    /// C: `int (*IsHardware)(void);`
    pub IsHardware: Option<unsafe extern "C" fn() -> c_int>,

    /// C: `void (*GL_StudioDrawShadow)(void);`
    pub GL_StudioDrawShadow: Option<unsafe extern "C" fn()>,
    /// C: `void (*GL_SetRenderMode)(int mode);`
    pub GL_SetRenderMode: Option<unsafe extern "C" fn(c_int)>,

    /// C: `void (*StudioSetRenderamt)(int iRenderamt);`
    pub StudioSetRenderamt: Option<unsafe extern "C" fn(c_int)>,
    /// C: `void (*StudioSetCullState)(int iCull);`
    pub StudioSetCullState: Option<unsafe extern "C" fn(c_int)>,
    /// C: `void (*StudioRenderShadow)(int iSprite, float *p1, float *p2, float *p3, float *p4);`
    pub StudioRenderShadow: Option<
        unsafe extern "C" fn(
            c_int,
            *mut c_float,
            *mut c_float,
            *mut c_float,
            *mut c_float,
        ),
    >,
}

/// C: `struct engine_studio_api_s` — tag-name alias of [`engine_studio_api_t`].
pub type engine_studio_api_s = engine_studio_api_t;

/// Original C: `typedef struct server_studio_api_s { ... } server_studio_api_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct server_studio_api_t {
    /// C: `void *(*Mem_Calloc)(int number, size_t size);`
    pub Mem_Calloc: Option<unsafe extern "C" fn(c_int, usize) -> *mut c_void>,
    /// C: `void *(*Cache_Check)(struct cache_user_s *c);`
    pub Cache_Check:
        Option<unsafe extern "C" fn(*mut cache_user_s) -> *mut c_void>,
    /// C: `void (*LoadCacheFile)(char *path, struct cache_user_s *cu);`
    pub LoadCacheFile:
        Option<unsafe extern "C" fn(*mut c_char, *mut cache_user_s)>,
    /// C: `void *(*Mod_Extradata)(struct model_s *mod);`
    pub Mod_Extradata:
        Option<unsafe extern "C" fn(*mut model_s) -> *mut c_void>,
}

/// C: `struct server_studio_api_s` — tag-name alias of [`server_studio_api_t`].
pub type server_studio_api_s = server_studio_api_t;

/// Original C: `typedef struct r_studio_interface_s { ... } r_studio_interface_t;`
/// (client blending)
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct r_studio_interface_t {
    /// C: `int version;`
    pub version: c_int,
    /// C: `int (*StudioDrawModel)(int flags);`
    pub StudioDrawModel: Option<unsafe extern "C" fn(c_int) -> c_int>,
    /// C: `int (*StudioDrawPlayer)(int flags, struct entity_state_s *pplayer);`
    pub StudioDrawPlayer:
        Option<unsafe extern "C" fn(c_int, *mut entity_state_s) -> c_int>,
}

/// C: `struct r_studio_interface_s` — tag-name alias of [`r_studio_interface_t`].
pub type r_studio_interface_s = r_studio_interface_t;

/// Original C: `typedef struct sv_blending_interface_s { ... } sv_blending_interface_t;`
/// (server blending)
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct sv_blending_interface_t {
    /// C: `int version;`
    pub version: c_int,
    /// C: `void (*SV_StudioSetupBones)(struct model_s *pModel, float frame,
    /// int sequence, const vec3_t angles, const vec3_t origin,
    /// const byte *pcontroller, const byte *pblending, int iBone,
    /// const edict_t *pEdict);`
    ///
    /// `const vec3_t` параметры в C затухают в `const vec_t *`,
    /// поэтому здесь `*const vec3_t`.
    pub SV_StudioSetupBones: Option<
        unsafe extern "C" fn(
            *mut model_s,
            c_float,
            c_int,
            *const vec3_t,
            *const vec3_t,
            *const byte,
            *const byte,
            c_int,
            *const edict_t,
        ),
    >,
}

/// C: `struct sv_blending_interface_s` — tag-name alias of
/// [`sv_blending_interface_t`].
pub type sv_blending_interface_s = sv_blending_interface_t;
