//! Порт `xash3d/engine/menu_int.h` — интерфейс engine ↔ menu (204 строки).
//!
//! Перенесено один-в-один: `HIMAGE`, флаги `PIC_*`, [`ui_globalvars_t`],
//! таблица движковых колбэков [`ui_enginefuncs_t`] (81 поле),
//! [`ui_textfuncs_t`] (4 поля), таблица меню [`UI_FUNCTIONS`] (16 полей),
//! алиасы [`MENUAPI`] / [`UITEXTAPI`] / [`ADDTOUCHBUTTONTOLIST`] и
//! константы страниц обновления. Порядок и имена полей — как в C.
//!
//! # FFI / SAFETY
//!
//! Все таблицы — `#[repr(C)]`-структуры из `Option<unsafe extern "C" fn(..)>`:
//! `None` соответствует нулевому указателю в C-таблице. Вызов любого
//! колбэка — `unsafe`: вызывающий обязан гарантировать, что указатель
//! не `None`, сигнатура соответствует C-оригиналу, все `*const/*mut`
//! указывают на валидные NUL-терминированные строки / живые объекты
//! на время вызова, а для вариадиков (`Con_Printf`, `Con_DPrintf`,
//! `Con_NPrintf`, `Con_NXPrintf`, `pfnHostError`) аргументы после
//! формата точно соответствуют форматной строке. Структуры,
//! передающиеся по значению (`netadr_t` в `pfnClientJoin` /
//! `pfnAddServerToList`), — `repr(C)`, layout совпадает с C.
//!
//! # Зависимые типы (integrator: dedup)
//!
//! Локально инлайнены, помечены `integrator: dedup`:
//! `byte` (`common/xash3d_types.h`), [`wrect_t`] (`common/wrect.h`),
//! [`cvar_t`] (`common/cvardef.h`), [`GAMEINFO`] (`common/gameinfo.h`),
//! [`netadr_t`] + [`netadrtype_t`] (`common/netadr.h`),
//! [`con_nprint_t`] (`common/con_nprint.h`) — полные определения.
//! [`cl_entity_s`] (`common/cl_entity.h`) и [`ref_params_s`]
//! (`common/ref_params.h`) в этом заголовке встречаются только за
//! указателями — оставлены opaque-заглушками (полные определения —
//! отдельные батчи, integrator: dedup).

#![allow(non_camel_case_types, non_snake_case)]

use core::ffi::{c_char, c_int, c_long, c_uchar, c_void};

// ---- from xash3d_types.h (integrator: dedup) ----

/// C: `typedef unsigned char byte;` (integrator: dedup с общим `byte`).
pub type byte = u8;

// ---- HIMAGE и флаги PIC_Load (этот заголовок) ----

/// C: `typedef int HIMAGE;` — handle to a graphic.
pub type HIMAGE = c_int;

/// C: `PIC_NEAREST (1U << 0)` — disable texfilter.
pub const PIC_NEAREST: u32 = 1 << 0;
/// C: `PIC_KEEP_RGBDATA (1U << 1)` — some images keep source.
pub const PIC_KEEP_RGBDATA: u32 = 1 << 1;
/// C: `PIC_NOFLIP_TGA (1U << 2)` — Steam background completely ignore tga attribute 0x20.
pub const PIC_NOFLIP_TGA: u32 = 1 << 2;
/// C: `PIC_KEEP_8BIT (1U << 3)` — keep original 8-bit image (if present).
pub const PIC_KEEP_8BIT: u32 = 1 << 3;

// ---- from wrect.h (integrator: dedup) ----

/// C (`common/wrect.h`): `typedef struct wrect_s { int left, right, top, bottom; } wrect_t;`
/// (integrator: dedup).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct wrect_t {
    pub left: c_int,
    pub right: c_int,
    pub top: c_int,
    pub bottom: c_int,
}
/// C тег структуры.
pub type wrect_s = wrect_t;

/// C: `Wrect` — удобный алиас на [`wrect_t`].
pub type Wrect = wrect_t;

// ---- from cvardef.h (integrator: dedup) ----

/// C (`common/cvardef.h`): `typedef struct cvar_s { char *name; char *string;
/// int flags; float value; struct cvar_s *next; } cvar_t;`
/// (integrator: dedup с основным определением `cvar_t`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct cvar_t {
    pub name: *mut c_char,
    pub string: *mut c_char,
    pub flags: c_int,
    pub value: f32,
    pub next: *mut cvar_t,
}
/// C тег структуры.
pub type cvar_s = cvar_t;

// ---- from gameinfo.h (integrator: dedup) ----

/// C (`common/gameinfo.h`): GAMEINFO (internal shared game info,
/// readonly for engine parts). Поле `type` — raw identifier `r#type`.
/// (integrator: dedup с основным определением `GAMEINFO`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GAMEINFO {
    pub gamefolder: [c_char; 64],
    pub startmap: [c_char; 64],
    pub trainmap: [c_char; 64],
    pub title: [c_char; 64],
    pub version: [c_char; 14],
    pub flags: i16,
    pub game_url: [c_char; 256],
    pub update_url: [c_char; 256],
    pub r#type: [c_char; 64],
    pub date: [c_char; 64],
    pub size: [c_char; 64],
    pub gamemode: c_int,
}
/// Удобный алиас на [`GAMEINFO`].
pub type GameInfo = GAMEINFO;

impl Default for GAMEINFO {
    /// C zero-init: все байты 0 (derive не работает для `[c_char; 256]`).
    fn default() -> Self {
        // SAFETY: все поля — plain-data массивы/числа, all-zero pattern валиден.
        unsafe { core::mem::zeroed() }
    }
}

// ---- from netadr.h (integrator: dedup) ----

/// C (`common/netadr.h`): `netadrtype_t`. Передаётся/хранится по значению,
/// поэтому layout полный (integrator: dedup).
#[repr(C)]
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

/// C (`common/netadr.h`): `typedef struct netadr_s { netadrtype_t type;
/// unsigned char ip[4]; unsigned char ipx[10]; unsigned short port; } netadr_t;`
/// (integrator: dedup). Поле `type` — raw identifier `r#type`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct netadr_t {
    pub r#type: netadrtype_t,
    pub ip: [c_uchar; 4],
    pub ipx: [c_uchar; 10],
    pub port: u16,
}
/// C тег структуры.
pub type netadr_s = netadr_t;

/// C: `Netadr` — удобный алиас на [`netadr_t`].
pub type Netadr = netadr_t;

// ---- from con_nprint.h (integrator: dedup) ----

/// C (`common/con_nprint.h`): `typedef struct con_nprint_s { int index;
/// float time_to_live; float color[3]; } con_nprint_t;` (integrator: dedup).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct con_nprint_t {
    pub index: c_int,
    pub time_to_live: f32,
    pub color: [f32; 3],
}
/// C тег структуры.
pub type con_nprint_s = con_nprint_t;

// ---- opaque pointer-only stubs (integrator: dedup) ----
//
// В `menu_int.h` эти типы встречаются только за указателями
// (`cl_entity_s *`, `const ref_params_s *`); полные определения —
// в `common/cl_entity.h` / `common/ref_params.h` (отдельные батчи).
// Здесь — zero-sized заглушки: размер/поля НЕ соответствуют C,
// корректны только как тип указателя. integrator: dedup — заменить
// на настоящие определения.

macro_rules! opaque {
    ($name:ident) => {
        #[repr(C)]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
        pub struct $name {
            pub _private: [u8; 0],
        }
    };
}

/// C: `struct cl_entity_s` (в этом заголовке — только указатели).
/// Opaque-заглушка, integrator: dedup.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct cl_entity_s {
    pub _private: [u8; 0],
}
/// C typedef: `cl_entity_t`.
pub type cl_entity_t = cl_entity_s;
opaque!(ref_params_s);
/// C typedef: `ref_params_t`.
pub type ref_params_t = ref_params_s;

// ---- ui_globalvars_t (этот заголовок) ----

/// C: `typedef struct ui_globalvars_s { ... } ui_globalvars_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ui_globalvars_t {
    pub time: f32,
    pub frametime: f32,
    pub scrWidth: c_int,
    pub scrHeight: c_int,
    pub maxClients: c_int,
    pub developer: c_int,
    pub demoplayback: c_int,
    pub demorecording: c_int,
    pub demoname: [c_char; 64],
    pub maptitle: [c_char; 64],
}
/// C тег структуры.
pub type ui_globalvars_s = ui_globalvars_t;
/// Удобный алиас на [`ui_globalvars_t`].
pub type UiGlobalvars = ui_globalvars_t;

impl Default for ui_globalvars_t {
    /// C zero-init: все байты 0 (derive не работает для `[c_char; 64]`).
    fn default() -> Self {
        // SAFETY: все поля — plain-data (f32/i32/массивы c_char), all-zero валиден.
        unsafe { core::mem::zeroed() }
    }
}

// ---- ui_enginefuncs_t (этот заголовок) ----

/// C: `typedef struct ui_enginefuncs_s { ... } ui_enginefuncs_t;`
///
/// SAFETY: каждое поле — `unsafe extern "C" fn`; см. раздел
/// «FFI / SAFETY» в документации крейта. `None` = NULL в C.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct ui_enginefuncs_t {
    // image handlers
    pub pfnPIC_Load: Option<unsafe extern "C" fn(*const c_char, *const byte, c_long, c_long) -> HIMAGE>,
    pub pfnPIC_Free: Option<unsafe extern "C" fn(*const c_char)>,
    pub pfnPIC_Width: Option<unsafe extern "C" fn(HIMAGE) -> c_int>,
    pub pfnPIC_Height: Option<unsafe extern "C" fn(HIMAGE) -> c_int>,
    pub pfnPIC_Set: Option<unsafe extern "C" fn(HIMAGE, c_int, c_int, c_int, c_int)>,
    pub pfnPIC_Draw: Option<unsafe extern "C" fn(c_int, c_int, c_int, c_int, *const wrect_t)>,
    pub pfnPIC_DrawHoles: Option<unsafe extern "C" fn(c_int, c_int, c_int, c_int, *const wrect_t)>,
    pub pfnPIC_DrawTrans: Option<unsafe extern "C" fn(c_int, c_int, c_int, c_int, *const wrect_t)>,
    pub pfnPIC_DrawAdditive: Option<unsafe extern "C" fn(c_int, c_int, c_int, c_int, *const wrect_t)>,
    pub pfnPIC_EnableScissor: Option<unsafe extern "C" fn(c_int, c_int, c_int, c_int)>,
    pub pfnPIC_DisableScissor: Option<unsafe extern "C" fn()>,
    // screen handlers
    pub pfnFillRGBA: Option<unsafe extern "C" fn(c_int, c_int, c_int, c_int, c_int, c_int, c_int, c_int)>,
    // cvar handlers
    pub pfnRegisterVariable: Option<unsafe extern "C" fn(*const c_char, *const c_char, c_int) -> *mut cvar_t>,
    pub pfnGetCvarFloat: Option<unsafe extern "C" fn(*const c_char) -> f32>,
    pub pfnGetCvarString: Option<unsafe extern "C" fn(*const c_char) -> *mut c_char>,
    pub pfnCvarSetString: Option<unsafe extern "C" fn(*const c_char, *const c_char)>,
    pub pfnCvarSetValue: Option<unsafe extern "C" fn(*const c_char, f32)>,
    // command handlers
    pub pfnAddCommand: Option<unsafe extern "C" fn(*const c_char, Option<unsafe extern "C" fn()>) -> c_int>,
    pub pfnClientCmd: Option<unsafe extern "C" fn(c_int, *const c_char)>,
    pub pfnDelCommand: Option<unsafe extern "C" fn(*const c_char)>,
    pub pfnCmdArgc: Option<unsafe extern "C" fn() -> c_int>,
    pub pfnCmdArgv: Option<unsafe extern "C" fn(c_int) -> *mut c_char>,
    pub pfnCmd_Args: Option<unsafe extern "C" fn() -> *mut c_char>,
    // debug messages (variadic)
    pub Con_Printf: Option<unsafe extern "C" fn(*const c_char, ...)>,
    pub Con_DPrintf: Option<unsafe extern "C" fn(*const c_char, ...)>,
    pub Con_NPrintf: Option<unsafe extern "C" fn(c_int, *const c_char, ...)>,
    pub Con_NXPrintf: Option<unsafe extern "C" fn(*mut con_nprint_t, *const c_char, ...)>,
    // sound handlers
    pub pfnPlayLocalSound: Option<unsafe extern "C" fn(*const c_char)>,
    // cinematic handlers
    pub pfnDrawLogo: Option<unsafe extern "C" fn(*const c_char, f32, f32, f32, f32)>,
    pub pfnGetLogoWidth: Option<unsafe extern "C" fn() -> c_int>,
    pub pfnGetLogoHeight: Option<unsafe extern "C" fn() -> c_int>,
    pub pfnGetLogoLength: Option<unsafe extern "C" fn() -> f32>,
    // text message system
    pub pfnDrawCharacter: Option<unsafe extern "C" fn(c_int, c_int, c_int, c_int, c_int, c_int, HIMAGE)>,
    pub pfnDrawConsoleString: Option<unsafe extern "C" fn(c_int, c_int, *const c_char) -> c_int>,
    pub pfnDrawSetTextColor: Option<unsafe extern "C" fn(c_int, c_int, c_int, c_int)>,
    pub pfnDrawConsoleStringLen: Option<unsafe extern "C" fn(*const c_char, *mut c_int, *mut c_int)>,
    pub pfnSetConsoleDefaultColor: Option<unsafe extern "C" fn(c_int, c_int, c_int)>,
    // custom rendering (for playermodel preview)
    pub pfnGetPlayerModel: Option<unsafe extern "C" fn() -> *mut cl_entity_s>,
    pub pfnSetModel: Option<unsafe extern "C" fn(*mut cl_entity_s, *const c_char)>,
    pub pfnClearScene: Option<unsafe extern "C" fn()>,
    pub pfnRenderScene: Option<unsafe extern "C" fn(*const ref_params_s)>,
    pub CL_CreateVisibleEntity: Option<unsafe extern "C" fn(c_int, *mut cl_entity_s) -> c_int>,
    // misc handlers
    pub pfnHostError: Option<unsafe extern "C" fn(*const c_char, ...)>,
    pub pfnFileExists: Option<unsafe extern "C" fn(*const c_char, c_int) -> c_int>,
    pub pfnGetGameDir: Option<unsafe extern "C" fn(*mut c_char)>,
    // gameinfo handlers
    pub pfnCreateMapsList: Option<unsafe extern "C" fn(c_int) -> c_int>,
    pub pfnClientInGame: Option<unsafe extern "C" fn() -> c_int>,
    pub pfnClientJoin: Option<unsafe extern "C" fn(netadr_t)>,
    // parse txt files
    pub COM_LoadFile: Option<unsafe extern "C" fn(*const c_char, *mut c_int) -> *mut byte>,
    pub COM_ParseFile: Option<unsafe extern "C" fn(*mut c_char, *mut c_char) -> *mut c_char>,
    pub COM_FreeFile: Option<unsafe extern "C" fn(*mut c_void)>,
    // keyfuncs
    pub pfnKeyClearStates: Option<unsafe extern "C" fn()>,
    pub pfnSetKeyDest: Option<unsafe extern "C" fn(c_int)>,
    pub pfnKeynumToString: Option<unsafe extern "C" fn(c_int) -> *const c_char>,
    pub pfnKeyGetBinding: Option<unsafe extern "C" fn(c_int) -> *const c_char>,
    pub pfnKeySetBinding: Option<unsafe extern "C" fn(c_int, *const c_char)>,
    pub pfnKeyIsDown: Option<unsafe extern "C" fn(c_int) -> c_int>,
    pub pfnKeyGetOverstrikeMode: Option<unsafe extern "C" fn() -> c_int>,
    pub pfnKeySetOverstrikeMode: Option<unsafe extern "C" fn(c_int)>,
    pub pfnKeyGetState: Option<unsafe extern "C" fn(*const c_char) -> *mut c_void>,
    // engine memory manager
    pub pfnMemAlloc: Option<unsafe extern "C" fn(usize, *const c_char, c_int) -> *mut c_void>,
    pub pfnMemFree: Option<unsafe extern "C" fn(*mut c_void, *const c_char, c_int)>,
    // collect info from engine
    pub pfnGetGameInfo: Option<unsafe extern "C" fn(*mut GAMEINFO) -> c_int>,
    pub pfnGetGamesList: Option<unsafe extern "C" fn(*mut c_int) -> *mut *mut GAMEINFO>,
    pub pfnGetFilesList: Option<unsafe extern "C" fn(*const c_char, *mut c_int, c_int) -> *mut *mut c_char>,
    pub pfnGetSaveComment: Option<unsafe extern "C" fn(*const c_char, *mut c_char) -> c_int>,
    pub pfnGetDemoComment: Option<unsafe extern "C" fn(*const c_char, *mut c_char) -> c_int>,
    pub pfnCheckGameDll: Option<unsafe extern "C" fn() -> c_int>,
    pub pfnGetClipboardData: Option<unsafe extern "C" fn() -> *mut c_char>,
    // engine launcher
    pub pfnShellExecute: Option<unsafe extern "C" fn(*const c_char, *const c_char, c_int)>,
    pub pfnWriteServerConfig: Option<unsafe extern "C" fn(*const c_char)>,
    pub pfnChangeInstance: Option<unsafe extern "C" fn(*const c_char, *const c_char)>,
    pub pfnPlayBackgroundTrack: Option<unsafe extern "C" fn(*const c_char, *const c_char)>,
    pub pfnHostEndGame: Option<unsafe extern "C" fn(*const c_char)>,
    // menu interface is freezed at version 0.75; new functions starts here
    pub pfnRandomFloat: Option<unsafe extern "C" fn(f32, f32) -> f32>,
    pub pfnRandomLong: Option<unsafe extern "C" fn(c_long, c_long) -> c_long>,
    pub pfnSetCursor: Option<unsafe extern "C" fn(*mut c_void)>,
    pub pfnIsMapValid: Option<unsafe extern "C" fn(*const c_char) -> c_int>,
    pub pfnProcessImage: Option<unsafe extern "C" fn(c_int, f32, c_int, c_int)>,
    pub pfnCompareFileTime: Option<unsafe extern "C" fn(*mut c_char, *mut c_char, *mut c_int) -> c_int>,
    pub pfnGetModeString: Option<unsafe extern "C" fn(c_int) -> *const c_char>,
}
/// C тег структуры.
pub type ui_enginefuncs_s = ui_enginefuncs_t;
/// Удобный алиас на [`ui_enginefuncs_t`].
pub type UiEnginefuncs = ui_enginefuncs_t;

// ---- ui_textfuncs_t (этот заголовок) ----

/// C: `typedef struct ui_textfuncs_s { ... } ui_textfuncs_t;`
///
/// SAFETY: см. [`ui_enginefuncs_t`].
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct ui_textfuncs_t {
    pub pfnEnableTextInput: Option<unsafe extern "C" fn(c_int)>,
    pub pfnUtfProcessChar: Option<unsafe extern "C" fn(c_int) -> c_int>,
    pub pfnUtfMoveLeft: Option<unsafe extern "C" fn(*mut c_char, c_int) -> c_int>,
    pub pfnUtfMoveRight: Option<unsafe extern "C" fn(*mut c_char, c_int, c_int) -> c_int>,
}
/// C тег структуры.
pub type ui_textfuncs_s = ui_textfuncs_t;
/// Удобный алиас на [`ui_textfuncs_t`].
pub type UiTextfuncs = ui_textfuncs_t;

// ---- UI_FUNCTIONS (этот заголовок, анонимная структура) ----

/// C: `typedef struct { ... } UI_FUNCTIONS;` (меню → движок).
///
/// SAFETY: см. [`ui_enginefuncs_t`]. `netadr_t` в `pfnAddServerToList`
/// передаётся по значению, как в C.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct UI_FUNCTIONS {
    pub pfnVidInit: Option<unsafe extern "C" fn() -> c_int>,
    pub pfnInit: Option<unsafe extern "C" fn()>,
    pub pfnShutdown: Option<unsafe extern "C" fn()>,
    pub pfnRedraw: Option<unsafe extern "C" fn(f32)>,
    pub pfnKeyEvent: Option<unsafe extern "C" fn(c_int, c_int)>,
    pub pfnMouseMove: Option<unsafe extern "C" fn(c_int, c_int)>,
    pub pfnSetActiveMenu: Option<unsafe extern "C" fn(c_int)>,
    pub pfnAddServerToList: Option<unsafe extern "C" fn(netadr_t, *const c_char)>,
    pub pfnGetCursorPos: Option<unsafe extern "C" fn(*mut c_int, *mut c_int)>,
    pub pfnSetCursorPos: Option<unsafe extern "C" fn(c_int, c_int)>,
    pub pfnShowCursor: Option<unsafe extern "C" fn(c_int)>,
    pub pfnCharEvent: Option<unsafe extern "C" fn(c_int)>,
    pub pfnMouseInRect: Option<unsafe extern "C" fn() -> c_int>,
    pub pfnIsVisible: Option<unsafe extern "C" fn() -> c_int>,
    pub pfnCreditsActive: Option<unsafe extern "C" fn() -> c_int>,
    pub pfnFinalCredits: Option<unsafe extern "C" fn()>,
}
/// Удобный алиас на [`UI_FUNCTIONS`].
pub type UiFunctions = UI_FUNCTIONS;

// ---- function-pointer typedefs (этот заголовок) ----

/// C: `typedef int (*MENUAPI)( UI_FUNCTIONS *pFunctionTable, ui_enginefuncs_t* engfuncs, ui_globalvars_t *pGlobals );`
///
/// SAFETY: вызывающий гарантирует валидность всех трёх указателей
/// на время вызова и соответствие `unsafe extern "C"` ABI.
pub type MENUAPI = unsafe extern "C" fn(*mut UI_FUNCTIONS, *mut ui_enginefuncs_t, *mut ui_globalvars_t) -> c_int;

/// C: `typedef int (*UITEXTAPI)( ui_textfuncs_t* engfuncs );`
///
/// SAFETY: см. [`MENUAPI`].
pub type UITEXTAPI = unsafe extern "C" fn(*mut ui_textfuncs_t) -> c_int;

/// C: `typedef void (*ADDTOUCHBUTTONTOLIST)( const char *name, const char *texture, const char *command, unsigned char *color, int flags );`
///
/// SAFETY: см. [`MENUAPI`]; `color` — указатель на `byte`-массив (RGBA).
pub type ADDTOUCHBUTTONTOLIST =
    unsafe extern "C" fn(*const c_char, *const c_char, *const c_char, *mut c_uchar, c_int);

// ---- страницы обновления (этот заголовок) ----

/// C: `#define PLATFORM_UPDATE_PAGE "PlatformUpdatePage"`
pub const PLATFORM_UPDATE_PAGE: &str = "PlatformUpdatePage";
/// C: `#define GENERIC_UPDATE_PAGE "GenericUpdatePage"`
pub const GENERIC_UPDATE_PAGE: &str = "GenericUpdatePage";

/// Удобство (не из C): NUL-терминированные байты [`PLATFORM_UPDATE_PAGE`] для FFI.
pub const PLATFORM_UPDATE_PAGE_C: &[u8] = b"PlatformUpdatePage\0";
/// Удобство (не из C): NUL-терминированные байты [`GENERIC_UPDATE_PAGE`] для FFI.
pub const GENERIC_UPDATE_PAGE_C: &[u8] = b"GenericUpdatePage\0";
