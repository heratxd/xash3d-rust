//! Порт `xash3d/engine/eiface.h` (503 строки) — интерфейс engine <-> game DLL.
//!
//! Раскладка `#[repr(C)]` критична: это ABI серверной DLL
//! (`enginefuncs_t` движок отдаёт DLL, `DLL_FUNCTIONS` — наоборот).
//! Порядок и типы полей сохранены 1:1, включая правило C:
//! "ONLY ADD NEW FUNCTIONS TO THE END OF THIS STRUCT".
//!
//! Все поля-указатели на функции — `Option<unsafe extern "C" fn(..)>`:
//! в C `NULL` допустим, размер поля при этом не меняется
//! (указатель на функцию = указатель, 8 байт на LP64).
//! Три колбэка с `...` (`pfnClientCommand`, `pfnAlertMessage`,
//! `pfnEngineFprintf`) портированы как настоящие FFI-variadic.
//! Вложенные function-pointer параметры (`pfnDeltaAddEncoder`,
//! `pfnAddServerCommand`) — `Option<unsafe extern "C" fn(..)>` внутри
//! сигнатуры (nullable, как в C).
//!
//! Зависимые типы (custom.h / cvardef.h / progdefs.h / const.h /
//! xash3d_types.h / stdio.h и forward-declared struct'ы) — локально,
//! минимально, помечены `integrator: dedup`: либо полные маленькие
//! типы (`byte`, `string_t`, `Vec3`/`vec3_t`, `qboolean`), либо
//! documented opaque-заглушки, используемые только указателями
//! (`edict_s`, `entvars_s`, `cvar_s`, `delta_s`, `entity_state_s`,
//! `customization_s`, `playermove_s`, `clientdata_s`, `weapon_data_s`,
//! `usercmd_s`, `netadr_s`, `FILE`). Реальные определения интегратор
//! подставит из соответствующих заголовков (см. SUMMARY.md NEEDS).
//!
//! # SAFETY
//! Вызов любого `Some(f)` поля [`enginefuncs_t`] / [`DLL_FUNCTIONS`] /
//! [`NEW_DLL_FUNCTIONS`] — `unsafe`: вызываемый обязан выполнить
//! контракт C. В частности: все `*mut`-аргументы — валидные
//! (non-null, выровненные, живые на время вызова) указатели, кроме
//! явно nullable мест (`pEdictStartSearchAfter` у `pfnFindEntity*`,
//! `pentToSkip`/`pentToIgnore` у trace-функций, `pPlayer` у
//! `pfnGetInfoKeyBuffer` NULL = serverinfo);
//! `char*`-строки должны быть NUL-терминированы;
//! `TraceResult`/`KeyValueData`/`SAVERESTOREDATA`-out-параметры
//! выделит вызывающий. Возвращаемые `const char*` принадлежат
//! движку (не освобождать, не писать через них).
//! Параметр `vec3_t` по значению в C (`pfnCreateBaseline`) после
//! array-to-pointer adjustment становится указателем — портирован
//! как `*mut f32` (см. поле).

#![allow(non_camel_case_types, non_snake_case, dead_code)]

use core::ffi::{c_char, c_int, c_long, c_ulong, c_void};

// ---- константы eiface.h ----

/// C: `#define INTERFACE_VERSION 140` (ветка `!HLDEMO_BUILD`; демо-ветка
/// `001` не портирована — см. SUMMARY.md).
pub const INTERFACE_VERSION: i32 = 140;

/// C: `#define NEW_DLL_FUNCTIONS_VERSION 1`.
pub const NEW_DLL_FUNCTIONS_VERSION: i32 = 1;

/// C: `#define MAX_LEVEL_CONNECTIONS 16`.
pub const MAX_LEVEL_CONNECTIONS: usize = 16;

/// C: `#define FENTTABLE_PLAYER 0x80000000` (бит-паттерн `flags: int`).
pub const FENTTABLE_PLAYER: u32 = 0x8000_0000;
/// C: `#define FENTTABLE_REMOVED 0x40000000`.
pub const FENTTABLE_REMOVED: u32 = 0x4000_0000;
/// C: `#define FENTTABLE_MOVEABLE 0x20000000`.
pub const FENTTABLE_MOVEABLE: u32 = 0x2000_0000;
/// C: `#define FENTTABLE_GLOBAL 0x10000000`.
pub const FENTTABLE_GLOBAL: u32 = 0x1000_0000;

/// C: `#define FTYPEDESC_GLOBAL 0x0001`.
pub const FTYPEDESC_GLOBAL: i16 = 0x0001;
/// C: `#define FTYPEDESC_SAVE 0x0002`.
pub const FTYPEDESC_SAVE: i16 = 0x0002;
/// C: `#define FTYPEDESC_KEY 0x0004`.
pub const FTYPEDESC_KEY: i16 = 0x0004;
/// C: `#define FTYPEDESC_FUNCTIONTABLE 0x0008`.
pub const FTYPEDESC_FUNCTIONTABLE: i16 = 0x0008;

// ---- dedup: базовые типы зависимых заголовков ----

// DEDUP wave1E: канон xtypes — `byte = u8`, `vec_t = f32`, `string_t = i32`
// тождественны; `qboolean` — тот же enum `False=0`/`True=1` (4 байта,
// `Default=False`, `From<bool>`↔`From<qboolean> for bool`), локальный
// `#[repr(i32)]` нормализован к каноническому `#[repr(C)]` (размер тот же,
// проверяется `size_of::<qboolean>() == 4` в тестах). `Vec3` — тот же
// `#[repr(C)] Vec3{x,y,z: f32}` с `new()` и `From<[f32; 3]>` в обе стороны,
// что уже было у канона; `vec3_t = Vec3`.
pub use xtypes::{byte, qboolean, string_t, vec_t, Vec3, vec3_t};
pub use xtypes::{QFALSE as FALSE, QTRUE as TRUE};

// ---- dedup: opaque-типы (только указатели; integrator: dedup
//      с настоящими определениями из progdefs.h/cvardef.h и др.) ----

/// C: `struct edict_s` + `typedef struct edict_s edict_t;` (opaque, dedup).
#[derive(Debug, Clone, Copy)]
pub struct edict_s { _opaque: () }
/// C: `edict_t` — алиас [`edict_s`] (dedup).
pub type edict_t = edict_s;

/// C: `struct entvars_s` (opaque, dedup).
#[derive(Debug, Clone, Copy)]
pub struct entvars_s { _opaque: () }
/// C: `entvars_t` — алиас [`entvars_s`] (dedup).
pub type entvars_t = entvars_s;

/// C (`cvardef.h`): `typedef struct cvar_s { ... } cvar_t;` (opaque, dedup).
#[derive(Debug, Clone, Copy)]
pub struct cvar_s { _opaque: () }
/// C: `cvar_t` — алиас [`cvar_s`] (dedup).
pub type cvar_t = cvar_s;

/// C: `struct delta_s;` (forward-declared, opaque, dedup).
#[derive(Debug, Clone, Copy)]
pub struct delta_s { _opaque: () }
/// C: `struct entity_state_s` (opaque, dedup).
#[derive(Debug, Clone, Copy)]
pub struct entity_state_s { _opaque: () }
/// C: `entity_state_t` — алиас [`entity_state_s`] (dedup).
pub type entity_state_t = entity_state_s;
/// C: `customization_t` (`struct customization_s`, opaque, dedup).
#[derive(Debug, Clone, Copy)]
pub struct customization_s { _opaque: () }
/// C: `customization_t` — алиас [`customization_s`] (dedup).
pub type customization_t = customization_s;
/// C: `struct playermove_s` (opaque, dedup).
#[derive(Debug, Clone, Copy)]
pub struct playermove_s { _opaque: () }
/// C: `struct clientdata_s` (opaque, dedup).
#[derive(Debug, Clone, Copy)]
pub struct clientdata_s { _opaque: () }
/// C: `struct weapon_data_s` (opaque, dedup; полное определение — `weaponinfo.h`).
#[derive(Debug, Clone, Copy)]
pub struct weapon_data_s { _opaque: () }
/// C: `weapon_data_t` — алиас [`weapon_data_s`] (dedup).
pub type weapon_data_t = weapon_data_s;
/// C: `struct usercmd_s` (opaque, dedup).
#[derive(Debug, Clone, Copy)]
pub struct usercmd_s { _opaque: () }
/// C: `struct netadr_s` (opaque, dedup; полное определение — `netadr.h`).
#[derive(Debug, Clone, Copy)]
pub struct netadr_s { _opaque: () }
/// C: `netadr_t` — алиас [`netadr_s`] (dedup).
pub type netadr_t = netadr_s;
/// C (`stdio.h`): `FILE` (opaque, dedup). Используется только `FILE*`.
#[derive(Debug, Clone, Copy)]
pub struct FILE { _opaque: () }

// ---- enum'ы eiface.h (C enum = int, 4 байта) ----

/// C: `ALERT_TYPE` для `pfnAlertMessage`.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ALERT_TYPE {
    #[default]
    at_notice = 0,
    at_console = 1,
    at_aiconsole = 2,
    at_warning = 3,
    at_error = 4,
    at_logged = 5,
}

/// C: `PRINT_TYPE` для `pfnClientPrintf`.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PRINT_TYPE {
    #[default]
    print_console = 0,
    print_center = 1,
    print_chat = 2,
}

/// C: `FORCE_TYPE` для integrity checking / `pfnForceUnmodified`.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum FORCE_TYPE {
    #[default]
    force_exactfile = 0,
    force_model_samebounds = 1,
    force_model_specifybounds = 2,
    force_model_specifybounds_if_avail = 3,
}

/// C: `typedef unsigned long CRC32_t;` — на LP64 это `c_ulong` (u64).
pub type CRC32_t = c_ulong;

// ---- TraceResult / CDStatus ----

/// C: результат `TraceLine` и прочих трейсов.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct TraceResult {
    pub fAllSolid: c_int,
    pub fStartSolid: c_int,
    pub fInOpen: c_int,
    pub fInWater: c_int,
    pub flFraction: f32,
    pub vecEndPos: vec3_t,
    pub flPlaneDist: f32,
    pub vecPlaneNormal: vec3_t,
    pub pHit: *mut edict_t,
    pub iHitgroup: c_int,
}

/// C: CD audio status.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CDStatus {
    pub fPlaying: c_int,
    pub fWasPlaying: c_int,
    pub fInitialized: c_int,
    pub fEnabled: c_int,
    pub fPlayLooping: c_int,
    pub cdvolume: f32,
    pub fCDRom: c_int,
    pub fPlayTrack: c_int,
}

// ---- enginefuncs_t (158 полей; порядок заморожен, только в конец) ----

/// C: `typedef struct enginefuncs_s { ... } enginefuncs_t;`
/// Индекс версии: `INTERFACE_VERSION` = 140.
///
/// # SAFETY
/// См. контракты в документации крейта: любой вызов `Some(f)` —
/// `unsafe`, non-null/выровненные живые указатели и NUL-строки
/// обязан обеспечить вызывающий; возвращаемые строки — engine-owned.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct enginefuncs_t {
    pub pfnPrecacheModel: Option<unsafe extern "C" fn(*mut c_char) -> c_int>,
    pub pfnPrecacheSound: Option<unsafe extern "C" fn(*mut c_char) -> c_int>,
    pub pfnSetModel: Option<unsafe extern "C" fn(*mut edict_t, *const c_char)>,
    pub pfnModelIndex: Option<unsafe extern "C" fn(*const c_char) -> c_int>,
    pub pfnModelFrames: Option<unsafe extern "C" fn(c_int) -> c_int>,
    pub pfnSetSize: Option<unsafe extern "C" fn(*mut edict_t, *const f32, *const f32)>,
    pub pfnChangeLevel: Option<unsafe extern "C" fn(*mut c_char, *mut c_char)>,
    pub pfnGetSpawnParms: Option<unsafe extern "C" fn(*mut edict_t)>,
    pub pfnSaveSpawnParms: Option<unsafe extern "C" fn(*mut edict_t)>,
    pub pfnVecToYaw: Option<unsafe extern "C" fn(*const f32) -> f32>,
    pub pfnVecToAngles: Option<unsafe extern "C" fn(*const f32, *mut f32)>,
    pub pfnMoveToOrigin: Option<unsafe extern "C" fn(*mut edict_t, *const f32, f32, c_int)>,
    pub pfnChangeYaw: Option<unsafe extern "C" fn(*mut edict_t)>,
    pub pfnChangePitch: Option<unsafe extern "C" fn(*mut edict_t)>,
    pub pfnFindEntityByString: Option<unsafe extern "C" fn(*mut edict_t, *const c_char, *const c_char) -> *mut edict_t>,
    pub pfnGetEntityIllum: Option<unsafe extern "C" fn(*mut edict_t) -> c_int>,
    pub pfnFindEntityInSphere: Option<unsafe extern "C" fn(*mut edict_t, *const f32, f32) -> *mut edict_t>,
    pub pfnFindClientInPVS: Option<unsafe extern "C" fn(*mut edict_t) -> *mut edict_t>,
    pub pfnEntitiesInPVS: Option<unsafe extern "C" fn(*mut edict_t) -> *mut edict_t>,
    pub pfnMakeVectors: Option<unsafe extern "C" fn(*const f32)>,
    pub pfnAngleVectors: Option<unsafe extern "C" fn(*const f32, *mut f32, *mut f32, *mut f32)>,
    pub pfnCreateEntity: Option<unsafe extern "C" fn() -> *mut edict_t>,
    pub pfnRemoveEntity: Option<unsafe extern "C" fn(*mut edict_t)>,
    pub pfnCreateNamedEntity: Option<unsafe extern "C" fn(c_int) -> *mut edict_t>,
    pub pfnMakeStatic: Option<unsafe extern "C" fn(*mut edict_t)>,
    pub pfnEntIsOnFloor: Option<unsafe extern "C" fn(*mut edict_t) -> c_int>,
    pub pfnDropToFloor: Option<unsafe extern "C" fn(*mut edict_t) -> c_int>,
    pub pfnWalkMove: Option<unsafe extern "C" fn(*mut edict_t, f32, f32, c_int) -> c_int>,
    pub pfnSetOrigin: Option<unsafe extern "C" fn(*mut edict_t, *const f32)>,
    pub pfnEmitSound: Option<unsafe extern "C" fn(*mut edict_t, c_int, *const c_char, f32, f32, c_int, c_int)>,
    pub pfnEmitAmbientSound: Option<unsafe extern "C" fn(*mut edict_t, *mut f32, *const c_char, f32, f32, c_int, c_int)>,
    pub pfnTraceLine: Option<unsafe extern "C" fn(*const f32, *const f32, c_int, *mut edict_t, *mut TraceResult)>,
    pub pfnTraceToss: Option<unsafe extern "C" fn(*mut edict_t, *mut edict_t, *mut TraceResult)>,
    pub pfnTraceMonsterHull: Option<unsafe extern "C" fn(*mut edict_t, *const f32, *const f32, c_int, *mut edict_t, *mut TraceResult) -> c_int>,
    pub pfnTraceHull: Option<unsafe extern "C" fn(*const f32, *const f32, c_int, c_int, *mut edict_t, *mut TraceResult)>,
    pub pfnTraceModel: Option<unsafe extern "C" fn(*const f32, *const f32, c_int, *mut edict_t, *mut TraceResult)>,
    pub pfnTraceTexture: Option<unsafe extern "C" fn(*mut edict_t, *const f32, *const f32) -> *const c_char>,
    pub pfnTraceSphere: Option<unsafe extern "C" fn(*const f32, *const f32, c_int, f32, *mut edict_t, *mut TraceResult)>,
    pub pfnGetAimVector: Option<unsafe extern "C" fn(*mut edict_t, f32, *mut f32)>,
    pub pfnServerCommand: Option<unsafe extern "C" fn(*mut c_char)>,
    pub pfnServerExecute: Option<unsafe extern "C" fn()>,
    /// C: `void (*)(edict_t*, char*, ...)` — variadic.
    pub pfnClientCommand: Option<unsafe extern "C" fn(*mut edict_t, *mut c_char, ...)>,
    pub pfnParticleEffect: Option<unsafe extern "C" fn(*const f32, *const f32, f32, f32)>,
    pub pfnLightStyle: Option<unsafe extern "C" fn(c_int, *mut c_char)>,
    pub pfnDecalIndex: Option<unsafe extern "C" fn(*const c_char) -> c_int>,
    pub pfnPointContents: Option<unsafe extern "C" fn(*const f32) -> c_int>,
    pub pfnMessageBegin: Option<unsafe extern "C" fn(c_int, c_int, *const f32, *mut edict_t)>,
    pub pfnMessageEnd: Option<unsafe extern "C" fn()>,
    pub pfnWriteByte: Option<unsafe extern "C" fn(c_int)>,
    pub pfnWriteChar: Option<unsafe extern "C" fn(c_int)>,
    pub pfnWriteShort: Option<unsafe extern "C" fn(c_int)>,
    pub pfnWriteLong: Option<unsafe extern "C" fn(c_int)>,
    pub pfnWriteAngle: Option<unsafe extern "C" fn(f32)>,
    pub pfnWriteCoord: Option<unsafe extern "C" fn(f32)>,
    pub pfnWriteString: Option<unsafe extern "C" fn(*const c_char)>,
    pub pfnWriteEntity: Option<unsafe extern "C" fn(c_int)>,
    pub pfnCVarRegister: Option<unsafe extern "C" fn(*mut cvar_t)>,
    pub pfnCVarGetFloat: Option<unsafe extern "C" fn(*const c_char) -> f32>,
    pub pfnCVarGetString: Option<unsafe extern "C" fn(*const c_char) -> *const c_char>,
    pub pfnCVarSetFloat: Option<unsafe extern "C" fn(*const c_char, f32)>,
    pub pfnCVarSetString: Option<unsafe extern "C" fn(*const c_char, *const c_char)>,
    /// C: `void (*)(ALERT_TYPE, char*, ...)` — variadic.
    pub pfnAlertMessage: Option<unsafe extern "C" fn(ALERT_TYPE, *mut c_char, ...)>,
    /// C: `void (*)(FILE*, char*, ...)` — variadic.
    pub pfnEngineFprintf: Option<unsafe extern "C" fn(*mut FILE, *mut c_char, ...)>,
    pub pfnPvAllocEntPrivateData: Option<unsafe extern "C" fn(*mut edict_t, c_long) -> *mut c_void>,
    pub pfnPvEntPrivateData: Option<unsafe extern "C" fn(*mut edict_t) -> *mut c_void>,
    pub pfnFreeEntPrivateData: Option<unsafe extern "C" fn(*mut edict_t)>,
    pub pfnSzFromIndex: Option<unsafe extern "C" fn(c_int) -> *const c_char>,
    pub pfnAllocString: Option<unsafe extern "C" fn(*const c_char) -> c_int>,
    pub pfnGetVarsOfEnt: Option<unsafe extern "C" fn(*mut edict_t) -> *mut entvars_s>,
    pub pfnPEntityOfEntOffset: Option<unsafe extern "C" fn(c_int) -> *mut edict_t>,
    pub pfnEntOffsetOfPEntity: Option<unsafe extern "C" fn(*const edict_t) -> c_int>,
    pub pfnIndexOfEdict: Option<unsafe extern "C" fn(*const edict_t) -> c_int>,
    pub pfnPEntityOfEntIndex: Option<unsafe extern "C" fn(c_int) -> *mut edict_t>,
    pub pfnFindEntityByVars: Option<unsafe extern "C" fn(*mut entvars_s) -> *mut edict_t>,
    pub pfnGetModelPtr: Option<unsafe extern "C" fn(*mut edict_t) -> *mut c_void>,
    pub pfnRegUserMsg: Option<unsafe extern "C" fn(*const c_char, c_int) -> c_int>,
    pub pfnAnimationAutomove: Option<unsafe extern "C" fn(*const edict_t, f32)>,
    pub pfnGetBonePosition: Option<unsafe extern "C" fn(*const edict_t, c_int, *mut f32, *mut f32)>,
    pub pfnFunctionFromName: Option<unsafe extern "C" fn(*const c_char) -> c_ulong>,
    pub pfnNameForFunction: Option<unsafe extern "C" fn(c_ulong) -> *const c_char>,
    pub pfnClientPrintf: Option<unsafe extern "C" fn(*mut edict_t, PRINT_TYPE, *const c_char)>,
    pub pfnServerPrint: Option<unsafe extern "C" fn(*const c_char)>,
    pub pfnCmd_Args: Option<unsafe extern "C" fn() -> *const c_char>,
    pub pfnCmd_Argv: Option<unsafe extern "C" fn(c_int) -> *const c_char>,
    pub pfnCmd_Argc: Option<unsafe extern "C" fn() -> c_int>,
    pub pfnGetAttachment: Option<unsafe extern "C" fn(*const edict_t, c_int, *mut f32, *mut f32)>,
    pub pfnCRC32_Init: Option<unsafe extern "C" fn(*mut CRC32_t)>,
    pub pfnCRC32_ProcessBuffer: Option<unsafe extern "C" fn(*mut CRC32_t, *mut c_void, c_int)>,
    pub pfnCRC32_ProcessByte: Option<unsafe extern "C" fn(*mut CRC32_t, u8)>,
    pub pfnCRC32_Final: Option<unsafe extern "C" fn(CRC32_t) -> CRC32_t>,
    pub pfnRandomLong: Option<unsafe extern "C" fn(c_long, c_long) -> c_long>,
    pub pfnRandomFloat: Option<unsafe extern "C" fn(f32, f32) -> f32>,
    pub pfnSetView: Option<unsafe extern "C" fn(*const edict_t, *const edict_t)>,
    pub pfnTime: Option<unsafe extern "C" fn() -> f32>,
    pub pfnCrosshairAngle: Option<unsafe extern "C" fn(*const edict_t, f32, f32)>,
    pub pfnLoadFileForMe: Option<unsafe extern "C" fn(*mut c_char, *mut c_int) -> *mut byte>,
    pub pfnFreeFile: Option<unsafe extern "C" fn(*mut c_void)>,
    pub pfnEndSection: Option<unsafe extern "C" fn(*const c_char)>,
    pub pfnCompareFileTime: Option<unsafe extern "C" fn(*mut c_char, *mut c_char, *mut c_int) -> c_int>,
    pub pfnGetGameDir: Option<unsafe extern "C" fn(*mut c_char)>,
    pub pfnCvar_RegisterVariable: Option<unsafe extern "C" fn(*mut cvar_t)>,
    pub pfnFadeClientVolume: Option<unsafe extern "C" fn(*const edict_t, c_int, c_int, c_int, c_int)>,
    pub pfnSetClientMaxspeed: Option<unsafe extern "C" fn(*const edict_t, f32)>,
    pub pfnCreateFakeClient: Option<unsafe extern "C" fn(*const c_char) -> *mut edict_t>,
    pub pfnRunPlayerMove: Option<unsafe extern "C" fn(*mut edict_t, *const f32, f32, f32, f32, u16, byte, byte)>,
    pub pfnNumberOfEntities: Option<unsafe extern "C" fn() -> c_int>,
    pub pfnGetInfoKeyBuffer: Option<unsafe extern "C" fn(*mut edict_t) -> *mut c_char>,
    pub pfnInfoKeyValue: Option<unsafe extern "C" fn(*mut c_char, *mut c_char) -> *mut c_char>,
    pub pfnSetKeyValue: Option<unsafe extern "C" fn(*mut c_char, *mut c_char, *mut c_char)>,
    pub pfnSetClientKeyValue: Option<unsafe extern "C" fn(c_int, *mut c_char, *mut c_char, *mut c_char)>,
    pub pfnIsMapValid: Option<unsafe extern "C" fn(*const c_char) -> c_int>,
    pub pfnStaticDecal: Option<unsafe extern "C" fn(*const f32, c_int, c_int, c_int)>,
    pub pfnPrecacheGeneric: Option<unsafe extern "C" fn(*mut c_char) -> c_int>,
    pub pfnGetPlayerUserId: Option<unsafe extern "C" fn(*mut edict_t) -> c_int>,
    pub pfnBuildSoundMsg: Option<unsafe extern "C" fn(*mut edict_t, c_int, *const c_char, f32, f32, c_int, c_int, c_int, c_int, *const f32, *mut edict_t)>,
    pub pfnIsDedicatedServer: Option<unsafe extern "C" fn() -> c_int>,
    pub pfnCVarGetPointer: Option<unsafe extern "C" fn(*const c_char) -> *mut cvar_t>,
    pub pfnGetPlayerWONId: Option<unsafe extern "C" fn(*mut edict_t) -> core::ffi::c_uint>,
    pub pfnInfo_RemoveKey: Option<unsafe extern "C" fn(*mut c_char, *const c_char)>,
    pub pfnGetPhysicsKeyValue: Option<unsafe extern "C" fn(*const edict_t, *const c_char) -> *const c_char>,
    pub pfnSetPhysicsKeyValue: Option<unsafe extern "C" fn(*const edict_t, *const c_char, *const c_char)>,
    pub pfnGetPhysicsInfoString: Option<unsafe extern "C" fn(*const edict_t) -> *const c_char>,
    pub pfnPrecacheEvent: Option<unsafe extern "C" fn(c_int, *const c_char) -> u16>,
    pub pfnPlaybackEvent: Option<unsafe extern "C" fn(c_int, *const edict_t, u16, f32, *mut f32, *mut f32, f32, f32, c_int, c_int, c_int, c_int)>,
    pub pfnSetFatPVS: Option<unsafe extern "C" fn(*mut f32) -> *mut u8>,
    pub pfnSetFatPAS: Option<unsafe extern "C" fn(*mut f32) -> *mut u8>,
    pub pfnCheckVisibility: Option<unsafe extern "C" fn(*const edict_t, *mut u8) -> c_int>,
    pub pfnDeltaSetField: Option<unsafe extern "C" fn(*mut delta_s, *const c_char)>,
    pub pfnDeltaUnsetField: Option<unsafe extern "C" fn(*mut delta_s, *const c_char)>,
    /// C: вложенный `void (*)(delta_s*, const unsigned char*, const unsigned char*)`.
    pub pfnDeltaAddEncoder: Option<unsafe extern "C" fn(*mut c_char, Option<unsafe extern "C" fn(*mut delta_s, *const u8, *const u8)>)>,
    pub pfnGetCurrentPlayer: Option<unsafe extern "C" fn() -> c_int>,
    pub pfnCanSkipPlayer: Option<unsafe extern "C" fn(*const edict_t) -> c_int>,
    pub pfnDeltaFindField: Option<unsafe extern "C" fn(*mut delta_s, *const c_char) -> c_int>,
    pub pfnDeltaSetFieldByIndex: Option<unsafe extern "C" fn(*mut delta_s, c_int)>,
    pub pfnDeltaUnsetFieldByIndex: Option<unsafe extern "C" fn(*mut delta_s, c_int)>,
    pub pfnSetGroupMask: Option<unsafe extern "C" fn(c_int, c_int)>,
    pub pfnCreateInstancedBaseline: Option<unsafe extern "C" fn(c_int, *mut entity_state_s) -> c_int>,
    pub pfnCvar_DirectSet: Option<unsafe extern "C" fn(*mut cvar_s, *mut c_char)>,
    pub pfnForceUnmodified: Option<unsafe extern "C" fn(FORCE_TYPE, *mut f32, *mut f32, *const c_char)>,
    pub pfnGetPlayerStats: Option<unsafe extern "C" fn(*const edict_t, *mut c_int, *mut c_int)>,
    /// C: вложенный `void (*)(void)`.
    pub pfnAddServerCommand: Option<unsafe extern "C" fn(*mut c_char, Option<unsafe extern "C" fn()>)>,
    pub pfnVoice_GetClientListening: Option<unsafe extern "C" fn(c_int, c_int) -> qboolean>,
    pub pfnVoice_SetClientListening: Option<unsafe extern "C" fn(c_int, c_int, qboolean) -> qboolean>,
    pub pfnGetPlayerAuthId: Option<unsafe extern "C" fn(*mut edict_t) -> *const c_char>,
    pub pfnSequenceGet: Option<unsafe extern "C" fn(*const c_char, *const c_char) -> *mut c_void>,
    pub pfnSequencePickSentence: Option<unsafe extern "C" fn(*const c_char, c_int, *mut c_int) -> *mut c_void>,
    pub pfnGetFileSize: Option<unsafe extern "C" fn(*mut c_char) -> c_int>,
    pub pfnGetApproxWavePlayLen: Option<unsafe extern "C" fn(*const c_char) -> core::ffi::c_uint>,
    pub pfnIsCareerMatch: Option<unsafe extern "C" fn() -> c_int>,
    pub pfnGetLocalizedStringLength: Option<unsafe extern "C" fn(*const c_char) -> c_int>,
    pub pfnRegisterTutorMessageShown: Option<unsafe extern "C" fn(c_int)>,
    pub pfnGetTimesTutorMessageShown: Option<unsafe extern "C" fn(c_int) -> c_int>,
    pub pfnProcessTutorMessageDecayBuffer: Option<unsafe extern "C" fn(*mut c_int, c_int)>,
    pub pfnConstructTutorMessageDecayBuffer: Option<unsafe extern "C" fn(*mut c_int, c_int)>,
    pub pfnResetTutorMessageDecayData: Option<unsafe extern "C" fn()>,
    pub pfnQueryClientCvarValue: Option<unsafe extern "C" fn(*const edict_t, *const c_char)>,
    pub pfnQueryClientCvarValue2: Option<unsafe extern "C" fn(*const edict_t, *const c_char, c_int)>,
    pub CheckParm: Option<unsafe extern "C" fn(*mut c_char, *mut *mut c_char) -> c_int>,
}
/// C struct tag name of [`enginefuncs_t`].
pub type enginefuncs_s = enginefuncs_t;

// ---- KeyValueData / LEVELLIST / ENTITYTABLE / SAVERESTOREDATA ----

/// C: передаётся в `pfnKeyValue`.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct KeyValueData {
    pub szClassName: *mut c_char,
    pub szKeyName: *mut c_char,
    pub szValue: *mut c_char,
    /// `long` в C: на LP64 — `c_long` (8 байт), на Windows — 4.
    pub fHandled: c_long,
}
/// C struct tag name of [`KeyValueData`].
pub type KeyValueData_s = KeyValueData;

/// C: `LEVELLIST`.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct LEVELLIST {
    pub mapName: [c_char; 32],
    pub landmarkName: [c_char; 32],
    pub pentLandmark: *mut edict_t,
    pub vecLandmarkOrigin: vec3_t,
}

/// C: `ENTITYTABLE`.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct ENTITYTABLE {
    pub id: c_int,
    pub pent: *mut edict_t,
    pub location: c_int,
    pub size: c_int,
    pub flags: c_int,
    pub classname: string_t,
}

/// C: `SAVERESTOREDATA`.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct SAVERESTOREDATA {
    pub pBaseData: *mut c_char,
    pub pCurrentData: *mut c_char,
    pub size: c_int,
    pub bufferSize: c_int,
    pub tokenSize: c_int,
    pub tokenCount: c_int,
    pub pTokens: *mut *mut c_char,
    pub currentIndex: c_int,
    pub tableCount: c_int,
    pub connectionCount: c_int,
    pub pTable: *mut ENTITYTABLE,
    pub levelList: [LEVELLIST; MAX_LEVEL_CONNECTIONS],
    pub fUseLandmark: c_int,
    pub szLandmarkName: [c_char; 20],
    pub vecLandmarkOffset: vec3_t,
    pub time: f32,
    pub szCurrentMapName: [c_char; 32],
}
/// C struct tag name of [`SAVERESTOREDATA`].
pub type saverestore_s = SAVERESTOREDATA;

// ---- FIELDTYPE / TYPEDESCRIPTION ----

/// C: `enum _fieldtypes` / `FIELDTYPE`.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum FIELDTYPE {
    #[default]
    FIELD_FLOAT = 0,
    FIELD_STRING = 1,
    FIELD_ENTITY = 2,
    FIELD_CLASSPTR = 3,
    FIELD_EHANDLE = 4,
    FIELD_EVARS = 5,
    FIELD_EDICT = 6,
    FIELD_VECTOR = 7,
    FIELD_POSITION_VECTOR = 8,
    FIELD_POINTER = 9,
    FIELD_INTEGER = 10,
    FIELD_FUNCTION = 11,
    FIELD_BOOLEAN = 12,
    FIELD_SHORT = 13,
    FIELD_CHARACTER = 14,
    FIELD_TIME = 15,
    FIELD_MODELNAME = 16,
    FIELD_SOUNDNAME = 17,
    FIELD_TYPECOUNT = 18,
}

/// C: `TYPEDESCRIPTION` (макросы `_FIELD`/`DEFINE_FIELD*`/`offsetof`/
/// `ARRAYSIZE` не портированы — см. SUMMARY.md).
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct TYPEDESCRIPTION {
    pub fieldType: FIELDTYPE,
    pub fieldName: *mut c_char,
    pub fieldOffset: c_int,
    pub fieldSize: i16,
    pub flags: i16,
}

// ---- DLL_FUNCTIONS (50 полей) ----

/// C: `DLL_FUNCTIONS` — таблица движка, заполняемая game DLL.
///
/// # SAFETY
/// См. контракты крейта: вызов `Some(f)` — `unsafe`; указатели и
/// NUL-строки обязан гарантировать вызывающий. Особые места:
/// `pfnClientConnect` — буфер `szRejectReason[128]` в C распадается
/// в `char*` (здесь `*mut c_char`); `pfnCreateBaseline` — параметры
/// `vec3_t` по значению в C после array-adjustment становятся
/// `float*` (здесь `*mut f32`).
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct DLL_FUNCTIONS {
    pub pfnGameInit: Option<unsafe extern "C" fn()>,
    pub pfnSpawn: Option<unsafe extern "C" fn(*mut edict_t) -> c_int>,
    pub pfnThink: Option<unsafe extern "C" fn(*mut edict_t)>,
    pub pfnUse: Option<unsafe extern "C" fn(*mut edict_t, *mut edict_t)>,
    pub pfnTouch: Option<unsafe extern "C" fn(*mut edict_t, *mut edict_t)>,
    pub pfnBlocked: Option<unsafe extern "C" fn(*mut edict_t, *mut edict_t)>,
    pub pfnKeyValue: Option<unsafe extern "C" fn(*mut edict_t, *mut KeyValueData)>,
    pub pfnSave: Option<unsafe extern "C" fn(*mut edict_t, *mut SAVERESTOREDATA)>,
    pub pfnRestore: Option<unsafe extern "C" fn(*mut edict_t, *mut SAVERESTOREDATA, c_int) -> c_int>,
    pub pfnSetAbsBox: Option<unsafe extern "C" fn(*mut edict_t)>,
    pub pfnSaveWriteFields: Option<unsafe extern "C" fn(*mut SAVERESTOREDATA, *const c_char, *mut c_void, *mut TYPEDESCRIPTION, c_int)>,
    pub pfnSaveReadFields: Option<unsafe extern "C" fn(*mut SAVERESTOREDATA, *const c_char, *mut c_void, *mut TYPEDESCRIPTION, c_int)>,
    pub pfnSaveGlobalState: Option<unsafe extern "C" fn(*mut SAVERESTOREDATA)>,
    pub pfnRestoreGlobalState: Option<unsafe extern "C" fn(*mut SAVERESTOREDATA)>,
    pub pfnResetGlobalState: Option<unsafe extern "C" fn()>,
    pub pfnClientConnect: Option<unsafe extern "C" fn(*mut edict_t, *const c_char, *const c_char, *mut c_char) -> qboolean>,
    pub pfnClientDisconnect: Option<unsafe extern "C" fn(*mut edict_t)>,
    pub pfnClientKill: Option<unsafe extern "C" fn(*mut edict_t)>,
    pub pfnClientPutInServer: Option<unsafe extern "C" fn(*mut edict_t)>,
    pub pfnClientCommand: Option<unsafe extern "C" fn(*mut edict_t)>,
    pub pfnClientUserInfoChanged: Option<unsafe extern "C" fn(*mut edict_t, *mut c_char)>,
    pub pfnServerActivate: Option<unsafe extern "C" fn(*mut edict_t, c_int, c_int)>,
    pub pfnServerDeactivate: Option<unsafe extern "C" fn()>,
    pub pfnPlayerPreThink: Option<unsafe extern "C" fn(*mut edict_t)>,
    pub pfnPlayerPostThink: Option<unsafe extern "C" fn(*mut edict_t)>,
    pub pfnStartFrame: Option<unsafe extern "C" fn()>,
    pub pfnParmsNewLevel: Option<unsafe extern "C" fn()>,
    pub pfnParmsChangeLevel: Option<unsafe extern "C" fn()>,
    pub pfnGetGameDescription: Option<unsafe extern "C" fn() -> *const c_char>,
    pub pfnPlayerCustomization: Option<unsafe extern "C" fn(*mut edict_t, *mut customization_t)>,
    pub pfnSpectatorConnect: Option<unsafe extern "C" fn(*mut edict_t)>,
    pub pfnSpectatorDisconnect: Option<unsafe extern "C" fn(*mut edict_t)>,
    pub pfnSpectatorThink: Option<unsafe extern "C" fn(*mut edict_t)>,
    pub pfnSys_Error: Option<unsafe extern "C" fn(*const c_char)>,
    pub pfnPM_Move: Option<unsafe extern "C" fn(*mut playermove_s, qboolean)>,
    pub pfnPM_Init: Option<unsafe extern "C" fn(*mut playermove_s)>,
    pub pfnPM_FindTextureType: Option<unsafe extern "C" fn(*mut c_char) -> c_char>,
    pub pfnSetupVisibility: Option<unsafe extern "C" fn(*mut edict_s, *mut edict_s, *mut *mut u8, *mut *mut u8)>,
    pub pfnUpdateClientData: Option<unsafe extern "C" fn(*const edict_s, c_int, *mut clientdata_s)>,
    pub pfnAddToFullPack: Option<unsafe extern "C" fn(*mut entity_state_s, c_int, *mut edict_t, *mut edict_t, c_int, c_int, *mut u8) -> c_int>,
    pub pfnCreateBaseline: Option<unsafe extern "C" fn(c_int, c_int, *mut entity_state_s, *mut edict_s, c_int, *mut f32, *mut f32)>,
    pub pfnRegisterEncoders: Option<unsafe extern "C" fn()>,
    pub pfnGetWeaponData: Option<unsafe extern "C" fn(*mut edict_s, *mut weapon_data_s) -> c_int>,
    pub pfnCmdStart: Option<unsafe extern "C" fn(*const edict_t, *const usercmd_s, core::ffi::c_uint)>,
    pub pfnCmdEnd: Option<unsafe extern "C" fn(*const edict_t)>,
    pub pfnConnectionlessPacket: Option<unsafe extern "C" fn(*const netadr_s, *const c_char, *mut c_char, *mut c_int) -> c_int>,
    pub pfnGetHullBounds: Option<unsafe extern "C" fn(c_int, *mut f32, *mut f32) -> c_int>,
    pub pfnCreateInstancedBaselines: Option<unsafe extern "C" fn()>,
    pub pfnInconsistentFile: Option<unsafe extern "C" fn(*const edict_s, *const c_char, *mut c_char) -> c_int>,
    pub pfnAllowLagCompensation: Option<unsafe extern "C" fn() -> c_int>,
}

impl DLL_FUNCTIONS {
    /// Все поля `None` — эквивалент обнулённого C-`DLL_FUNCTIONS`.
    pub const EMPTY: Self = Self {
        pfnGameInit: None, pfnSpawn: None, pfnThink: None, pfnUse: None,
        pfnTouch: None, pfnBlocked: None, pfnKeyValue: None, pfnSave: None,
        pfnRestore: None, pfnSetAbsBox: None, pfnSaveWriteFields: None,
        pfnSaveReadFields: None, pfnSaveGlobalState: None,
        pfnRestoreGlobalState: None, pfnResetGlobalState: None,
        pfnClientConnect: None, pfnClientDisconnect: None, pfnClientKill: None,
        pfnClientPutInServer: None, pfnClientCommand: None,
        pfnClientUserInfoChanged: None, pfnServerActivate: None,
        pfnServerDeactivate: None, pfnPlayerPreThink: None,
        pfnPlayerPostThink: None, pfnStartFrame: None, pfnParmsNewLevel: None,
        pfnParmsChangeLevel: None, pfnGetGameDescription: None,
        pfnPlayerCustomization: None, pfnSpectatorConnect: None,
        pfnSpectatorDisconnect: None, pfnSpectatorThink: None,
        pfnSys_Error: None, pfnPM_Move: None, pfnPM_Init: None,
        pfnPM_FindTextureType: None, pfnSetupVisibility: None,
        pfnUpdateClientData: None, pfnAddToFullPack: None,
        pfnCreateBaseline: None, pfnRegisterEncoders: None,
        pfnGetWeaponData: None, pfnCmdStart: None, pfnCmdEnd: None,
        pfnConnectionlessPacket: None, pfnGetHullBounds: None,
        pfnCreateInstancedBaselines: None, pfnInconsistentFile: None,
        pfnAllowLagCompensation: None,
    };
}

/// C: `extern DLL_FUNCTIONS gEntityInterface;`
///
/// SAFETY/placeholder: standalone-крейт сам определяет символ
/// нулями (все поля `None`), чтобы тесты линковались без движка.
/// Интегратор обязан заменить на настоящий extern-символ движка/DLL
/// (dedup, см. SUMMARY.md). Доступ — только через `unsafe`.
#[allow(non_upper_case_globals)]
pub static mut gEntityInterface: DLL_FUNCTIONS = DLL_FUNCTIONS::EMPTY;

// ---- NEW_DLL_FUNCTIONS ----

/// C: `NEW_DLL_FUNCTIONS` (указатели могут быть null, если DLL не
/// поддерживает этот API).
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct NEW_DLL_FUNCTIONS {
    pub pfnOnFreeEntPrivateData: Option<unsafe extern "C" fn(*mut edict_t)>,
    pub pfnGameShutdown: Option<unsafe extern "C" fn()>,
    pub pfnShouldCollide: Option<unsafe extern "C" fn(*mut edict_t, *mut edict_t) -> c_int>,
    pub pfnCvarValue: Option<unsafe extern "C" fn(*const edict_t, *const c_char)>,
    pub pfnCvarValue2: Option<unsafe extern "C" fn(*const edict_t, c_int, *const c_char, *const c_char)>,
}
impl NEW_DLL_FUNCTIONS {
    /// Все поля `None` — эквивалент обнулённого C-`NEW_DLL_FUNCTIONS`.
    pub const EMPTY: Self = Self {
        pfnOnFreeEntPrivateData: None,
        pfnGameShutdown: None,
        pfnShouldCollide: None,
        pfnCvarValue: None,
        pfnCvarValue2: None,
    };
}

/// C: `extern NEW_DLL_FUNCTIONS gNewDLLFunctions;` (placeholder — см.
/// [`gEntityInterface`]` integrator: dedup).
#[allow(non_upper_case_globals)]
pub static mut gNewDLLFunctions: NEW_DLL_FUNCTIONS = NEW_DLL_FUNCTIONS::EMPTY;

/// C: `typedef int (*NEW_DLL_FUNCTIONS_FN)(NEW_DLL_FUNCTIONS*, int*);`
pub type NEW_DLL_FUNCTIONS_FN =
    unsafe extern "C" fn(*mut NEW_DLL_FUNCTIONS, *mut c_int) -> c_int;
/// C: `typedef int (*APIFUNCTION)(DLL_FUNCTIONS*, int);`
pub type APIFUNCTION = unsafe extern "C" fn(*mut DLL_FUNCTIONS, c_int) -> c_int;
/// C: `typedef int (*APIFUNCTION2)(DLL_FUNCTIONS*, int*);`
pub type APIFUNCTION2 = unsafe extern "C" fn(*mut DLL_FUNCTIONS, *mut c_int) -> c_int;

#[cfg(test)]
mod tests {
    use super::*;
    use core::mem::{offset_of, size_of};

    #[test]
    fn constants_match_c() {
        assert_eq!(INTERFACE_VERSION, 140);
        assert_eq!(NEW_DLL_FUNCTIONS_VERSION, 1);
        assert_eq!(MAX_LEVEL_CONNECTIONS, 16);
        assert_eq!(FENTTABLE_PLAYER, 0x8000_0000);
        assert_eq!(FENTTABLE_REMOVED, 0x4000_0000);
        assert_eq!(FENTTABLE_MOVEABLE, 0x2000_0000);
        assert_eq!(FENTTABLE_GLOBAL, 0x1000_0000);
        assert_eq!(FTYPEDESC_GLOBAL, 0x0001);
        assert_eq!(FTYPEDESC_SAVE, 0x0002);
        assert_eq!(FTYPEDESC_KEY, 0x0004);
        assert_eq!(FTYPEDESC_FUNCTIONTABLE, 0x0008);
    }

    #[test]
    fn enums_match_c() {
        assert_eq!(ALERT_TYPE::at_notice as i32, 0);
        assert_eq!(ALERT_TYPE::at_console as i32, 1);
        assert_eq!(ALERT_TYPE::at_aiconsole as i32, 2);
        assert_eq!(ALERT_TYPE::at_warning as i32, 3);
        assert_eq!(ALERT_TYPE::at_error as i32, 4);
        assert_eq!(ALERT_TYPE::at_logged as i32, 5);
        assert_eq!(PRINT_TYPE::print_console as i32, 0);
        assert_eq!(PRINT_TYPE::print_center as i32, 1);
        assert_eq!(PRINT_TYPE::print_chat as i32, 2);
        assert_eq!(FORCE_TYPE::force_exactfile as i32, 0);
        assert_eq!(FORCE_TYPE::force_model_samebounds as i32, 1);
        assert_eq!(FORCE_TYPE::force_model_specifybounds as i32, 2);
        assert_eq!(FORCE_TYPE::force_model_specifybounds_if_avail as i32, 3);
        assert_eq!(FIELDTYPE::FIELD_FLOAT as i32, 0);
        assert_eq!(FIELDTYPE::FIELD_STRING as i32, 1);
        assert_eq!(FIELDTYPE::FIELD_ENTITY as i32, 2);
        assert_eq!(FIELDTYPE::FIELD_CLASSPTR as i32, 3);
        assert_eq!(FIELDTYPE::FIELD_EHANDLE as i32, 4);
        assert_eq!(FIELDTYPE::FIELD_EVARS as i32, 5);
        assert_eq!(FIELDTYPE::FIELD_EDICT as i32, 6);
        assert_eq!(FIELDTYPE::FIELD_VECTOR as i32, 7);
        assert_eq!(FIELDTYPE::FIELD_POSITION_VECTOR as i32, 8);
        assert_eq!(FIELDTYPE::FIELD_POINTER as i32, 9);
        assert_eq!(FIELDTYPE::FIELD_INTEGER as i32, 10);
        assert_eq!(FIELDTYPE::FIELD_FUNCTION as i32, 11);
        assert_eq!(FIELDTYPE::FIELD_BOOLEAN as i32, 12);
        assert_eq!(FIELDTYPE::FIELD_SHORT as i32, 13);
        assert_eq!(FIELDTYPE::FIELD_CHARACTER as i32, 14);
        assert_eq!(FIELDTYPE::FIELD_TIME as i32, 15);
        assert_eq!(FIELDTYPE::FIELD_MODELNAME as i32, 16);
        assert_eq!(FIELDTYPE::FIELD_SOUNDNAME as i32, 17);
        assert_eq!(FIELDTYPE::FIELD_TYPECOUNT as i32, 18);
        // C enum = int: 4 байта на всех платформах.
        assert_eq!(size_of::<ALERT_TYPE>(), 4);
        assert_eq!(size_of::<PRINT_TYPE>(), 4);
        assert_eq!(size_of::<FORCE_TYPE>(), 4);
        assert_eq!(size_of::<FIELDTYPE>(), 4);
        assert_eq!(size_of::<qboolean>(), 4);
    }

    #[test]
    fn small_types_match_c() {
        assert_eq!(size_of::<Vec3>(), 12);
        assert_eq!(size_of::<vec3_t>(), 12);
        assert_eq!(offset_of!(Vec3, y), 4);
        assert_eq!(offset_of!(Vec3, z), 8);
        assert_eq!(size_of::<CDStatus>(), 32);
        assert_eq!(offset_of!(CDStatus, cdvolume), 20);
        assert_eq!(offset_of!(CDStatus, fPlayTrack), 28);
        let v = Vec3::from([1.0, 2.0, 3.0]);
        assert_eq!(<[f32; 3]>::from(v), [1.0, 2.0, 3.0]);
        assert_eq!(bool::from(TRUE), true);
        assert_eq!(qboolean::from(false), FALSE);
    }

    #[cfg(target_pointer_width = "64")]
    #[test]
    fn layout64_match_c() {
        // TraceResult: 10 полей, pHit по выравниванию 8.
        assert_eq!(offset_of!(TraceResult, fAllSolid), 0);
        assert_eq!(offset_of!(TraceResult, flFraction), 16);
        assert_eq!(offset_of!(TraceResult, vecEndPos), 20);
        assert_eq!(offset_of!(TraceResult, flPlaneDist), 32);
        assert_eq!(offset_of!(TraceResult, vecPlaneNormal), 36);
        assert_eq!(offset_of!(TraceResult, pHit), 48);
        assert_eq!(offset_of!(TraceResult, iHitgroup), 56);
        assert_eq!(size_of::<TraceResult>(), 64);
        // LEVELLIST / ENTITYTABLE
        assert_eq!(offset_of!(LEVELLIST, landmarkName), 32);
        assert_eq!(offset_of!(LEVELLIST, pentLandmark), 64);
        assert_eq!(offset_of!(LEVELLIST, vecLandmarkOrigin), 72);
        assert_eq!(size_of::<LEVELLIST>(), 88);
        assert_eq!(offset_of!(ENTITYTABLE, id), 0);
        assert_eq!(offset_of!(ENTITYTABLE, pent), 8);
        assert_eq!(offset_of!(ENTITYTABLE, location), 16);
        assert_eq!(offset_of!(ENTITYTABLE, classname), 28);
        assert_eq!(size_of::<ENTITYTABLE>(), 32);
        // SAVERESTOREDATA
        assert_eq!(offset_of!(SAVERESTOREDATA, pTokens), 32);
        assert_eq!(offset_of!(SAVERESTOREDATA, pTable), 56);
        assert_eq!(offset_of!(SAVERESTOREDATA, levelList), 64);
        assert_eq!(offset_of!(SAVERESTOREDATA, fUseLandmark), 64 + 16 * 88);
        assert_eq!(offset_of!(SAVERESTOREDATA, time), 1508);
        assert_eq!(offset_of!(SAVERESTOREDATA, szCurrentMapName), 1512);
        assert_eq!(size_of::<SAVERESTOREDATA>(), 1544);
        // TYPEDESCRIPTION
        assert_eq!(offset_of!(TYPEDESCRIPTION, fieldName), 8);
        assert_eq!(offset_of!(TYPEDESCRIPTION, fieldOffset), 16);
        assert_eq!(offset_of!(TYPEDESCRIPTION, fieldSize), 20);
        assert_eq!(offset_of!(TYPEDESCRIPTION, flags), 22);
        assert_eq!(size_of::<TYPEDESCRIPTION>(), 24);
        // Таблицы функций: 158 / 50 / 5 полей-указателей.
        assert_eq!(offset_of!(enginefuncs_t, pfnPrecacheModel), 0);
        assert_eq!(offset_of!(enginefuncs_t, pfnSetModel), 16);
        assert_eq!(offset_of!(enginefuncs_t, pfnClientCommand), 41 * 8);
        assert_eq!(offset_of!(enginefuncs_t, CheckParm), 157 * 8);
        assert_eq!(size_of::<enginefuncs_t>(), 158 * 8);
        assert_eq!(offset_of!(DLL_FUNCTIONS, pfnGameInit), 0);
        assert_eq!(offset_of!(DLL_FUNCTIONS, pfnSpawn), 8);
        assert_eq!(offset_of!(DLL_FUNCTIONS, pfnAllowLagCompensation), 49 * 8);
        assert_eq!(size_of::<DLL_FUNCTIONS>(), 50 * 8);
        assert_eq!(offset_of!(NEW_DLL_FUNCTIONS, pfnCvarValue2), 4 * 8);
        assert_eq!(size_of::<NEW_DLL_FUNCTIONS>(), 5 * 8);
        assert_eq!(size_of::<Option<unsafe extern "C" fn()>>(), 8);
        assert_eq!(size_of::<APIFUNCTION>(), 8);
        assert_eq!(size_of::<APIFUNCTION2>(), 8);
        assert_eq!(size_of::<NEW_DLL_FUNCTIONS_FN>(), 8);
    }

    #[cfg(all(target_pointer_width = "64", unix))]
    #[test]
    fn keyvalue64_unix_match_c() {
        // c_long = 8 байт только на LP64 (Unix).
        assert_eq!(offset_of!(KeyValueData, szValue), 16);
        assert_eq!(offset_of!(KeyValueData, fHandled), 24);
        assert_eq!(size_of::<KeyValueData>(), 32);
    }

    #[test]
    fn defaults_smoke() {
        let e = enginefuncs_t::default();
        assert!(e.pfnPrecacheModel.is_none());
        assert!(e.pfnClientCommand.is_none());
        assert!(e.pfnAlertMessage.is_none());
        assert!(e.pfnEngineFprintf.is_none());
        assert!(e.pfnDeltaAddEncoder.is_none());
        assert!(e.CheckParm.is_none());
        let d = DLL_FUNCTIONS::EMPTY;
        assert!(d.pfnGameInit.is_none());
        assert!(d.pfnClientConnect.is_none());
        assert!(d.pfnAllowLagCompensation.is_none());
        let n = NEW_DLL_FUNCTIONS::EMPTY;
        assert!(n.pfnGameShutdown.is_none());
        assert!(n.pfnCvarValue2.is_none());
        let tr = TraceResult::default();
        assert_eq!(tr.flFraction, 0.0);
        assert!(tr.pHit.is_null());
        // SAFETY: только читаем нулевую статическую табличку-плейсхолдер.
        #[allow(static_mut_refs)]
        unsafe {
            assert!(gEntityInterface.pfnSpawn.is_none());
            assert!(gNewDLLFunctions.pfnShouldCollide.is_none());
        }
    }
}
