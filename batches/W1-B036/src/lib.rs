//! Порт `xash3d/engine/cdll_int.h` (312 строк) — интерфейс client-DLL.
//!
//! Оригинал: константы `MAX_ALIAS_NAME`, `SCRINFO_*`,
//! `CLDLL_INTERFACE_VERSION`; структуры `cmdalias_t`, `SCREENINFO`,
//! `client_data_t`, `client_sprite_t`, `client_textmessage_t`,
//! `hud_player_info_t` и большая таблица движковых функций
//! `cl_enginefunc_t` (134 поля-указателя: 128 fn-указателей и 6
//! указателей на под-API), typedef `HSPRITE` и `pfnUserMsgHook`.
//!
//! Соответствие C → Rust:
//! - `int` → [`c_int`], `short` → [`c_short`], `unsigned short` →
//!   [`c_ushort`], `unsigned int` → [`c_uint`], `float` → [`c_float`],
//!   `double` → [`c_double`], `char` → [`c_char`], `uint64_t` → [`u64`],
//!   `byte` (`unsigned char`) → [`byte`] (`u8`),
//!   `qboolean` → [`qboolean`] (`c_int`: в `xash3d_types.h` это
//!   `typedef int qboolean` в C++ и enum `{false,true}` в C —
//!   у обоих представление `int`);
//! - `vec3_t` (`typedef vec_t vec3_t[3]`, `vec_t` = `float`) →
//!   [`vec3_t`] = `[f32; 3]` (array-typedef сохраняет layout точно);
//! - каждый function-pointer → `Option<unsafe extern "C" fn(...)>`
//!   (в C nullable-указатель; `Option` сохраняет размер указателя
//!   и делает отсутствие колбэка явным `None`);
//! - параметры-массивы в сигнатурах fn-указателей
//!   (`float *`-подобный decay в C): `int extents[4]`
//!   (`VGui_ViewportPaintBackground`) и `char playerID[16]`
//!   (`GetPlayerUniqueID`) → указатели `*mut c_int` / `*mut c_char`,
//!   так как C-adjusted параметр функции — именно указатель;
//! - C-записи `()` без аргументов у `Con_IsVisible`/`VGui_GetPanel`
//!   (unspecified parameters) → пустой список аргументов `()`;
//! - variadic `Con_Printf`/`Con_DPrintf`/`Con_NPrintf`/`Con_NXPrintf`
//!   → `unsafe extern "C" fn(..., ...)` (Rust поддерживает объявление
//!   variadic FFI-сигнатур);
//! - include guard не портирован.
//!
//! # SAFETY
//! Все поля-колбэки `cl_enginefunc_t` — `unsafe extern "C" fn`.
//! Вызывающий обязан:
//! - проверять `Some(...)` перед вызовом (в C — non-null проверка);
//! - передавать валидные указатели на время вызова: C-строки должны
//!   быть NUL-терминированы и жить весь вызов, out-указатели
//!   (`float *`, `int *`, `SCREENINFO *`, `hud_player_info_t *` и т.п.)
//!   — не-null и на память нужного размера, если конкретный C-колбэк
//!   не допускает иное; в `GetPlayerUniqueID` буфер — 16 `char`;
//! - вызываемая сторона соблюдает C ABI, не паникует через границу
//!   обратно в C/C++ и не хранит переданные указатели дольше вызова,
//!   если C-сторона этого не делает.
//!
//! Dep-типы нужны только за указателями, поэтому здесь — локальные
//! минимальные opaque-заглушки, помеченные `integrator: dedup`
//! (полные определения живут в своих заголовках, см. `SUMMARY.md`).

#![allow(non_camel_case_types, non_snake_case)]

use std::ffi::c_void;
use std::os::raw::{c_char, c_double, c_float, c_int, c_short, c_uint, c_ushort};

// ---- basic typedefs from const.h / xash3d_types.h (integrator: dedup) ----

// DEDUP wave1E: канон xtypes — `byte = u8` тождественен; `vec_t`: локальный
// был `c_float`, на LP64 Linux это тот же `f32`, что канонический — тождество по ширине.
pub use xtypes::byte;
pub use xtypes::vec_t;
/// DEDUP wave1E: kept-local — C: `typedef vec_t vec3_t[3];` массив против
/// канонического struct `Vec3{x,y,z}` в xtypes.
pub type vec3_t = [vec_t; 3];
/// DEDUP wave1E: kept-local — удобный алиас того же C-массива [`vec3_t`]
/// (layout идентичен); канонический `Vec3` — struct, не массив.
pub type Vec3 = vec3_t;
/// C: `typedef int qboolean;` (`xash3d_types.h`, C++-ветка; в C — enum
/// `{false, true}` с представлением `int`).
/// DEDUP wave1E: kept-local — это плоский `c_int`-алиас (любое i32-значение,
/// сигнатуры колбэков ждут int), а не канонический enum `qboolean` xtypes.
pub type qboolean = c_int;

// ---- opaque pointer-only stubs (integrator: dedup) ----

/// Opaque placeholder for C `struct cl_entity_s` (integrator: dedup;
/// полное определение — `xash3d/common/cl_entity.h`).
/// Используется только за указателем.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct cl_entity_s {
    pub _private: [u8; 0],
}

/// Opaque placeholder for C `struct pmtrace_s` (integrator: dedup;
/// полное определение — `xash3d/common/pmtrace.h`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct pmtrace_s {
    pub _private: [u8; 0],
}

/// Opaque placeholder for C `struct model_s` (integrator: dedup;
/// полное определение — `xash3d/common/com_model.h`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct model_s {
    pub _private: [u8; 0],
}

/// Opaque placeholder for C `struct cvar_s` (integrator: dedup;
/// полное определение — cvar-заголовок движка).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct cvar_s {
    pub _private: [u8; 0],
}

/// Opaque placeholder for C `struct edict_s` (integrator: dedup).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct edict_s {
    pub _private: [u8; 0],
}

/// Opaque placeholder for C `struct event_args_s` (integrator: dedup).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct event_args_s {
    pub _private: [u8; 0],
}

/// Opaque placeholder for C `struct screenfade_s`
/// (forward-declared в самом `cdll_int.h`; integrator: dedup).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct screenfade_s {
    pub _private: [u8; 0],
}

/// Opaque placeholder for C `struct tagPOINT` (Win32 `POINT`;
/// forward-declared в самом `cdll_int.h`; integrator: dedup).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct tagPOINT {
    pub _private: [u8; 0],
}

/// Opaque placeholder for C `struct con_nprint_s` (integrator: dedup).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct con_nprint_s {
    pub _private: [u8; 0],
}

/// Opaque placeholder for C `struct triangleapi_s` (integrator: dedup;
/// полное определение — `triangleapi_t` в `xash3d/common/triangleapi.h`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct triangleapi_s {
    pub _private: [u8; 0],
}

/// Opaque placeholder for C `struct efx_api_s` (integrator: dedup;
/// полное определение — `r_efx.h`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct efx_api_s {
    pub _private: [u8; 0],
}

/// Opaque placeholder for C `struct event_api_s` (integrator: dedup).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct event_api_s {
    pub _private: [u8; 0],
}

/// Opaque placeholder for C `struct demo_api_s` (integrator: dedup).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct demo_api_s {
    pub _private: [u8; 0],
}

/// Opaque placeholder for C `struct net_api_s` (integrator: dedup).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct net_api_s {
    pub _private: [u8; 0],
}

/// Opaque placeholder for C `struct IVoiceTweak_s` (integrator: dedup).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct IVoiceTweak_s {
    pub _private: [u8; 0],
}

// ---- wrect.h dep (integrator: dedup) ----

/// C (`wrect.h`): `typedef struct wrect_s { int left, right, top, bottom; } wrect_t;`
/// (integrator: dedup — полное определение живёт в `wrect.h`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct wrect_t {
    pub left: c_int,
    pub right: c_int,
    pub top: c_int,
    pub bottom: c_int,
}

/// C: `struct wrect_s` — tag-name alias of [`wrect_t`].
pub type wrect_s = wrect_t;

// ---- constants ----

/// C: `#define MAX_ALIAS_NAME 32`
pub const MAX_ALIAS_NAME: usize = 32;

/// C: `#define SCRINFO_SCREENFLASH 1`
pub const SCRINFO_SCREENFLASH: c_int = 1;
/// C: `#define SCRINFO_STRETCHED 2`
pub const SCRINFO_STRETCHED: c_int = 2;

/// C: `#define CLDLL_INTERFACE_VERSION 7`
pub const CLDLL_INTERFACE_VERSION: c_int = 7;

// ---- cmdalias_t ----

/// C: `typedef struct cmdalias_s { ... } cmdalias_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct cmdalias_t {
    /// C: `struct cmdalias_s *next;`
    pub next: *mut cmdalias_t,
    /// C: `char name[MAX_ALIAS_NAME];`
    pub name: [c_char; MAX_ALIAS_NAME],
    /// C: `char *value;`
    pub value: *mut c_char,
}

/// C: `struct cmdalias_s` — tag-name alias of [`cmdalias_t`].
pub type cmdalias_s = cmdalias_t;

impl Default for cmdalias_t {
    fn default() -> Self {
        Self {
            next: std::ptr::null_mut(),
            name: [0; MAX_ALIAS_NAME],
            value: std::ptr::null_mut(),
        }
    }
}

// ---- HSPRITE & user-message hook ----

/// C: `typedef int HSPRITE;` — handle to a graphic.
pub type HSPRITE = c_int;

/// C: `typedef int (*pfnUserMsgHook)( const char *pszName, int iSize, void *pbuf );`
///
/// # SAFETY
/// Вызывающий обязан передавать валидные C-строку/`pbuf` на время
/// вызова и гарантировать отсутствие паник через границу FFI.
pub type pfnUserMsgHook =
    unsafe extern "C" fn(*const c_char, c_int, *mut c_void) -> c_int;

/// Анонимный в C колбэк `void (*function)( void )`
/// (аргумент `pfnAddCommand`).
///
/// # SAFETY
/// См. [`pfnUserMsgHook`].
pub type pfnVoidCallback = unsafe extern "C" fn();

/// Анонимный в C колбэк `void (*pfnEvent)( struct event_args_s *args )`
/// (аргумент `pfnHookEvent`).
///
/// # SAFETY
/// См. [`pfnUserMsgHook`]; `args` — живой `event_args_s` на время вызова.
pub type pfnEventCallback = unsafe extern "C" fn(*mut event_args_s);

// ---- SCREENINFO ----

/// C: `typedef struct SCREENINFO_s { ... } SCREENINFO;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SCREENINFO {
    pub iSize: c_int,
    pub iWidth: c_int,
    pub iHeight: c_int,
    pub iFlags: c_int,
    pub iCharHeight: c_int,
    pub charWidths: [c_short; 256],
}

// Вручную: `Default` для `[i16; 256]` в std не реализован (только до 32).
impl Default for SCREENINFO {
    fn default() -> Self {
        Self {
            iSize: 0,
            iWidth: 0,
            iHeight: 0,
            iFlags: 0,
            iCharHeight: 0,
            charWidths: [0; 256],
        }
    }
}

/// C: `struct SCREENINFO_s` — tag-name alias of [`SCREENINFO`].
pub type SCREENINFO_s = SCREENINFO;

// ---- client_data_t ----

/// C: `typedef struct client_data_s { ... } client_data_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct client_data_t {
    // fields that cannot be modified (ie. have no effect if changed)
    pub origin: vec3_t,
    // fields that can be changed by the cldll
    pub viewangles: vec3_t,
    pub iWeaponBits: c_int,
    /// field of view
    pub fov: c_float,
}

/// C: `struct client_data_s` — tag-name alias of [`client_data_t`].
pub type client_data_s = client_data_t;

// ---- client_sprite_t ----

/// C: `typedef struct client_sprite_s { ... } client_sprite_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct client_sprite_t {
    pub szName: [c_char; 64],
    pub szSprite: [c_char; 64],
    pub hspr: c_int,
    pub iRes: c_int,
    pub rc: wrect_t,
}

/// C: `struct client_sprite_s` — tag-name alias of [`client_sprite_t`].
pub type client_sprite_s = client_sprite_t;

impl Default for client_sprite_t {
    fn default() -> Self {
        Self {
            szName: [0; 64],
            szSprite: [0; 64],
            hspr: 0,
            iRes: 0,
            rc: wrect_t::default(),
        }
    }
}

// ---- client_textmessage_t ----

/// C: `typedef struct client_textmessage_s { ... } client_textmessage_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct client_textmessage_t {
    pub effect: c_int,
    // 2 colors for effects
    pub r1: byte,
    pub g1: byte,
    pub b1: byte,
    pub a1: byte,
    pub r2: byte,
    pub g2: byte,
    pub b2: byte,
    pub a2: byte,
    pub x: c_float,
    pub y: c_float,
    pub fadein: c_float,
    pub fadeout: c_float,
    pub holdtime: c_float,
    pub fxtime: c_float,
    pub pName: *const c_char,
    pub pMessage: *const c_char,
}

/// C: `struct client_textmessage_s` — tag-name alias of [`client_textmessage_t`].
pub type client_textmessage_s = client_textmessage_t;

// ---- hud_player_info_t ----

/// C: `typedef struct hud_player_info_s { ... } hud_player_info_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct hud_player_info_t {
    pub name: *mut c_char,
    pub ping: c_short,
    /// TRUE if this is the calling player
    pub thisplayer: byte,
    // stuff that's unused at the moment, but should be done
    pub spectator: byte,
    pub packetloss: byte,
    pub model: *mut c_char,
    pub topcolor: c_short,
    pub bottomcolor: c_short,
    pub m_nSteamID: u64,
}

/// C: `struct hud_player_info_s` — tag-name alias of [`hud_player_info_t`].
pub type hud_player_info_s = hud_player_info_t;

// ---- cl_enginefunc_t ----

/// C: `typedef struct cl_enginefuncs_s { ... } cl_enginefunc_t;`
///
/// Порядок, типы и const-ность полей сохранены точно как в C.
/// Все 134 поля — указатели одного размера слова (fn-указатели
/// обёрнуты в `Option`, под-API — сырые указатели), поэтому
/// `size_of::<cl_enginefunc_t>()` == `134 * size_of::<usize>()`.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct cl_enginefunc_t {
    // sprite handlers
    pub pfnSPR_Load: Option<unsafe extern "C" fn(*const c_char) -> HSPRITE>,
    pub pfnSPR_Frames: Option<unsafe extern "C" fn(HSPRITE) -> c_int>,
    pub pfnSPR_Height: Option<unsafe extern "C" fn(HSPRITE, c_int) -> c_int>,
    pub pfnSPR_Width: Option<unsafe extern "C" fn(HSPRITE, c_int) -> c_int>,
    pub pfnSPR_Set: Option<unsafe extern "C" fn(HSPRITE, c_int, c_int, c_int)>,
    pub pfnSPR_Draw:
        Option<unsafe extern "C" fn(c_int, c_int, c_int, *const wrect_t)>,
    pub pfnSPR_DrawHoles:
        Option<unsafe extern "C" fn(c_int, c_int, c_int, *const wrect_t)>,
    pub pfnSPR_DrawAdditive:
        Option<unsafe extern "C" fn(c_int, c_int, c_int, *const wrect_t)>,
    pub pfnSPR_EnableScissor:
        Option<unsafe extern "C" fn(c_int, c_int, c_int, c_int)>,
    pub pfnSPR_DisableScissor: Option<unsafe extern "C" fn()>,
    pub pfnSPR_GetList:
        Option<unsafe extern "C" fn(*mut c_char, *mut c_int) -> *mut client_sprite_t>,

    // screen handlers
    pub pfnFillRGBA: Option<
        unsafe extern "C" fn(c_int, c_int, c_int, c_int, c_int, c_int, c_int, c_int),
    >,
    pub pfnGetScreenInfo: Option<unsafe extern "C" fn(*mut SCREENINFO) -> c_int>,
    pub pfnSetCrosshair:
        Option<unsafe extern "C" fn(HSPRITE, wrect_t, c_int, c_int, c_int)>,

    // cvar handlers
    pub pfnRegisterVariable:
        Option<unsafe extern "C" fn(*mut c_char, *mut c_char, c_int) -> *mut cvar_s>,
    pub pfnGetCvarFloat: Option<unsafe extern "C" fn(*mut c_char) -> c_float>,
    pub pfnGetCvarString: Option<unsafe extern "C" fn(*mut c_char) -> *mut c_char>,

    // command handlers
    pub pfnAddCommand:
        Option<unsafe extern "C" fn(*mut c_char, Option<pfnVoidCallback>) -> c_int>,
    pub pfnHookUserMsg:
        Option<unsafe extern "C" fn(*mut c_char, Option<pfnUserMsgHook>) -> c_int>,
    pub pfnServerCmd: Option<unsafe extern "C" fn(*mut c_char) -> c_int>,
    pub pfnClientCmd: Option<unsafe extern "C" fn(*mut c_char) -> c_int>,

    pub pfnGetPlayerInfo:
        Option<unsafe extern "C" fn(c_int, *mut hud_player_info_t)>,

    // sound handlers
    pub pfnPlaySoundByName: Option<unsafe extern "C" fn(*mut c_char, c_float)>,
    pub pfnPlaySoundByIndex: Option<unsafe extern "C" fn(c_int, c_float)>,

    // vector helpers
    pub pfnAngleVectors:
        Option<unsafe extern "C" fn(*const c_float, *mut c_float, *mut c_float, *mut c_float)>,

    // text message system
    pub pfnTextMessageGet:
        Option<unsafe extern "C" fn(*const c_char) -> *mut client_textmessage_t>,
    pub pfnDrawCharacter:
        Option<unsafe extern "C" fn(c_int, c_int, c_int, c_int, c_int, c_int) -> c_int>,
    pub pfnDrawConsoleString:
        Option<unsafe extern "C" fn(c_int, c_int, *mut c_char) -> c_int>,
    pub pfnDrawSetTextColor: Option<unsafe extern "C" fn(c_float, c_float, c_float)>,
    pub pfnDrawConsoleStringLen:
        Option<unsafe extern "C" fn(*const c_char, *mut c_int, *mut c_int)>,

    pub pfnConsolePrint: Option<unsafe extern "C" fn(*const c_char)>,
    pub pfnCenterPrint: Option<unsafe extern "C" fn(*const c_char)>,

    // Added for user input processing
    pub GetWindowCenterX: Option<unsafe extern "C" fn() -> c_int>,
    pub GetWindowCenterY: Option<unsafe extern "C" fn() -> c_int>,
    pub GetViewAngles: Option<unsafe extern "C" fn(*mut c_float)>,
    pub SetViewAngles: Option<unsafe extern "C" fn(*mut c_float)>,
    pub GetMaxClients: Option<unsafe extern "C" fn() -> c_int>,
    pub Cvar_SetValue: Option<unsafe extern "C" fn(*mut c_char, c_float)>,

    pub Cmd_Argc: Option<unsafe extern "C" fn() -> c_int>,
    pub Cmd_Argv: Option<unsafe extern "C" fn(c_int) -> *mut c_char>,
    pub Con_Printf: Option<unsafe extern "C" fn(*mut c_char, ...)>,
    pub Con_DPrintf: Option<unsafe extern "C" fn(*mut c_char, ...)>,
    pub Con_NPrintf: Option<unsafe extern "C" fn(c_int, *mut c_char, ...)>,
    pub Con_NXPrintf: Option<unsafe extern "C" fn(*mut con_nprint_s, *mut c_char, ...)>,

    pub PhysInfo_ValueForKey:
        Option<unsafe extern "C" fn(*const c_char) -> *const c_char>,
    pub ServerInfo_ValueForKey:
        Option<unsafe extern "C" fn(*const c_char) -> *const c_char>,
    pub GetClientMaxspeed: Option<unsafe extern "C" fn() -> c_float>,
    pub CheckParm: Option<unsafe extern "C" fn(*mut c_char, *mut *mut c_char) -> c_int>,

    pub Key_Event: Option<unsafe extern "C" fn(c_int, c_int)>,
    pub GetMousePosition: Option<unsafe extern "C" fn(*mut c_int, *mut c_int)>,
    pub IsNoClipping: Option<unsafe extern "C" fn() -> c_int>,

    pub GetLocalPlayer: Option<unsafe extern "C" fn() -> *mut cl_entity_s>,
    pub GetViewModel: Option<unsafe extern "C" fn() -> *mut cl_entity_s>,
    pub GetEntityByIndex: Option<unsafe extern "C" fn(c_int) -> *mut cl_entity_s>,

    pub GetClientTime: Option<unsafe extern "C" fn() -> c_float>,
    pub V_CalcShake: Option<unsafe extern "C" fn()>,
    pub V_ApplyShake: Option<unsafe extern "C" fn(*mut c_float, *mut c_float, c_float)>,

    pub PM_PointContents: Option<unsafe extern "C" fn(*mut c_float, *mut c_int) -> c_int>,
    pub PM_WaterEntity: Option<unsafe extern "C" fn(*mut c_float) -> c_int>,
    pub PM_TraceLine:
        Option<unsafe extern "C" fn(*mut c_float, *mut c_float, c_int, c_int, c_int) -> *mut pmtrace_s>,

    pub CL_LoadModel:
        Option<unsafe extern "C" fn(*const c_char, *mut c_int) -> *mut model_s>,
    pub CL_CreateVisibleEntity:
        Option<unsafe extern "C" fn(c_int, *mut cl_entity_s) -> c_int>,

    pub GetSpritePointer: Option<unsafe extern "C" fn(HSPRITE) -> *const model_s>,
    pub pfnPlaySoundByNameAtLocation:
        Option<unsafe extern "C" fn(*mut c_char, c_float, *mut c_float)>,

    pub pfnPrecacheEvent: Option<unsafe extern "C" fn(c_int, *const c_char) -> c_ushort>,
    pub pfnPlaybackEvent: Option<
        unsafe extern "C" fn(
            c_int,
            *const edict_s,
            c_ushort,
            c_float,
            *mut c_float,
            *mut c_float,
            c_float,
            c_float,
            c_int,
            c_int,
            c_int,
            c_int,
        ),
    >,
    pub pfnWeaponAnim: Option<unsafe extern "C" fn(c_int, c_int)>,
    pub pfnRandomFloat: Option<unsafe extern "C" fn(c_float, c_float) -> c_float>,
    pub pfnRandomLong: Option<unsafe extern "C" fn(c_int, c_int) -> c_int>,
    pub pfnHookEvent:
        Option<unsafe extern "C" fn(*mut c_char, Option<pfnEventCallback>)>,
    /// C: `int (*Con_IsVisible) ();` (unspecified args → `()`).
    pub Con_IsVisible: Option<unsafe extern "C" fn() -> c_int>,
    pub pfnGetGameDirectory: Option<unsafe extern "C" fn() -> *const c_char>,
    pub pfnGetCvarPointer: Option<unsafe extern "C" fn(*const c_char) -> *mut cvar_s>,
    pub Key_LookupBinding: Option<unsafe extern "C" fn(*const c_char) -> *const c_char>,
    pub pfnGetLevelName: Option<unsafe extern "C" fn() -> *const c_char>,
    pub pfnGetScreenFade: Option<unsafe extern "C" fn(*mut screenfade_s)>,
    pub pfnSetScreenFade: Option<unsafe extern "C" fn(*mut screenfade_s)>,
    /// C: `void* (*VGui_GetPanel)( );` (unspecified args → `()`).
    pub VGui_GetPanel: Option<unsafe extern "C" fn() -> *mut c_void>,
    /// `int extents[4]` в C распадается в `int *`.
    pub VGui_ViewportPaintBackground: Option<unsafe extern "C" fn(*mut c_int)>,

    pub COM_LoadFile:
        Option<unsafe extern "C" fn(*mut c_char, c_int, *mut c_int) -> *mut byte>,
    pub COM_ParseFile: Option<unsafe extern "C" fn(*mut c_char, *mut c_char) -> *mut c_char>,
    pub COM_FreeFile: Option<unsafe extern "C" fn(*mut c_void)>,

    pub pTriAPI: *mut triangleapi_s,
    pub pEfxAPI: *mut efx_api_s,
    pub pEventAPI: *mut event_api_s,
    pub pDemoAPI: *mut demo_api_s,
    pub pNetAPI: *mut net_api_s,
    pub pVoiceTweak: *mut IVoiceTweak_s,

    // returns 1 if the client is a spectator only (connected to a proxy), 0 otherwise or 2 if in dev_overview mode
    pub IsSpectateOnly: Option<unsafe extern "C" fn() -> c_int>,
    pub LoadMapSprite: Option<unsafe extern "C" fn(*const c_char) -> *mut model_s>,

    // file search functions
    pub COM_AddAppDirectoryToSearchPath:
        Option<unsafe extern "C" fn(*const c_char, *const c_char)>,
    pub COM_ExpandFilename:
        Option<unsafe extern "C" fn(*const c_char, *mut c_char, c_int) -> c_int>,

    // User info
    // playerNum is in the range (1, MaxClients)
    // returns NULL if player doesn't exit
    // returns "" if no value is set
    pub PlayerInfo_ValueForKey:
        Option<unsafe extern "C" fn(c_int, *const c_char) -> *const c_char>,
    pub PlayerInfo_SetValueForKey:
        Option<unsafe extern "C" fn(*const c_char, *const c_char)>,

    // Gets a unique ID for the specified player. This is the same even if you see the player on a different server.
    // iPlayer is an entity index, so client 0 would use iPlayer=1.
    // Returns false if there is no player on the server in the specified slot.
    /// `char playerID[16]` в C распадается в `char *` (буфер на 16 байт у вызывающего).
    pub GetPlayerUniqueID: Option<unsafe extern "C" fn(c_int, *mut c_char) -> qboolean>,

    // TrackerID access
    pub GetTrackerIDForPlayer: Option<unsafe extern "C" fn(c_int) -> c_int>,
    pub GetPlayerForTrackerID: Option<unsafe extern "C" fn(c_int) -> c_int>,

    // Same as pfnServerCmd, but the message goes in the unreliable stream so it can't clog the net stream
    // (but it might not get there).
    pub pfnServerCmdUnreliable: Option<unsafe extern "C" fn(*mut c_char) -> c_int>,

    pub pfnGetMousePos: Option<unsafe extern "C" fn(*mut tagPOINT)>,
    pub pfnSetMousePos: Option<unsafe extern "C" fn(c_int, c_int)>,
    pub pfnSetMouseEnable: Option<unsafe extern "C" fn(qboolean)>,

    // undocumented interface starts here
    pub pfnGetFirstCvarPtr: Option<unsafe extern "C" fn() -> *mut cvar_s>,
    pub pfnGetFirstCmdFunctionHandle: Option<unsafe extern "C" fn() -> *mut c_void>,
    pub pfnGetNextCmdFunctionHandle:
        Option<unsafe extern "C" fn(*mut c_void) -> *mut c_void>,
    pub pfnGetCmdFunctionName: Option<unsafe extern "C" fn(*mut c_void) -> *const c_char>,
    pub pfnGetClientOldTime: Option<unsafe extern "C" fn() -> c_float>,
    pub pfnGetGravity: Option<unsafe extern "C" fn() -> c_float>,
    pub pfnGetModelByIndex: Option<unsafe extern "C" fn(c_int) -> *mut model_s>,
    pub pfnSetFilterMode: Option<unsafe extern "C" fn(c_int)>, // same as gl_texsort in original Quake
    pub pfnSetFilterColor: Option<unsafe extern "C" fn(c_float, c_float, c_float)>,
    pub pfnSetFilterBrightness: Option<unsafe extern "C" fn(c_float)>,
    pub pfnSequenceGet:
        Option<unsafe extern "C" fn(*const c_char, *const c_char) -> *mut c_void>,
    pub pfnSPR_DrawGeneric: Option<
        unsafe extern "C" fn(c_int, c_int, c_int, *const wrect_t, c_int, c_int, c_int, c_int),
    >,
    pub pfnSequencePickSentence:
        Option<unsafe extern "C" fn(*const c_char, c_int, *mut c_int) -> *mut c_void>,
    pub pfnDrawString:
        Option<unsafe extern "C" fn(c_int, c_int, *const c_char, c_int, c_int, c_int) -> c_int>,
    pub pfnDrawStringReverse:
        Option<unsafe extern "C" fn(c_int, c_int, *const c_char, c_int, c_int, c_int) -> c_int>,
    pub LocalPlayerInfo_ValueForKey:
        Option<unsafe extern "C" fn(*const c_char) -> *const c_char>,
    pub pfnVGUI2DrawCharacter:
        Option<unsafe extern "C" fn(c_int, c_int, c_int, c_uint) -> c_int>,
    pub pfnVGUI2DrawCharacterAdditive:
        Option<unsafe extern "C" fn(c_int, c_int, c_int, c_int, c_int, c_int, c_uint) -> c_int>,
    pub pfnGetApproxWavePlayLen: Option<unsafe extern "C" fn(*mut c_char) -> c_uint>,
    pub GetCareerGameUI: Option<unsafe extern "C" fn() -> *mut c_void>, // g-cont. !!!! potential crash-point!
    pub Cvar_Set: Option<unsafe extern "C" fn(*mut c_char, *mut c_char)>,
    pub pfnIsPlayingCareerMatch: Option<unsafe extern "C" fn() -> c_int>,
    pub pfnPlaySoundVoiceByName: Option<unsafe extern "C" fn(*mut c_char, c_float, c_int)>,
    pub pfnPrimeMusicStream: Option<unsafe extern "C" fn(*mut c_char, c_int)>,
    pub pfnSys_FloatTime: Option<unsafe extern "C" fn() -> c_double>,

    // decay funcs
    pub pfnProcessTutorMessageDecayBuffer: Option<unsafe extern "C" fn(*mut c_int, c_int)>,
    pub pfnConstructTutorMessageDecayBuffer: Option<unsafe extern "C" fn(*mut c_int, c_int)>,
    pub pfnResetTutorMessageDecayData: Option<unsafe extern "C" fn()>,

    pub pfnPlaySoundByNameAtPitch: Option<unsafe extern "C" fn(*mut c_char, c_float, c_int)>,
    pub pfnFillRGBABlend:
        Option<unsafe extern "C" fn(c_int, c_int, c_int, c_int, c_int, c_int, c_int, c_int)>,
    pub pfnGetAppID: Option<unsafe extern "C" fn() -> c_int>,
    pub pfnGetAliases: Option<unsafe extern "C" fn() -> *mut cmdalias_t>,
    pub pfnVguiWrap2_GetMouseDelta: Option<unsafe extern "C" fn(*mut c_int, *mut c_int)>,
}

/// C: `struct cl_enginefuncs_s` — tag-name alias of [`cl_enginefunc_t`]
/// (обратите внимание: в C tag — `cl_enginefuncs_s`, typedef — `cl_enginefunc_t`).
pub type cl_enginefuncs_s = cl_enginefunc_t;
