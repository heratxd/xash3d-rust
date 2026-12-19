//! Порт `xash3d/engine/cdll_exp.h` (77 строк) в standalone-крейт.
//!
//! В заголовке ровно одна таблица экспортов клиентской DLL —
//! `cldll_func_t` (48 function-указателей, `// NOTE: ordering is important!`:
//! порядок полей сохранён 1-в-1, перестановка полей ломает ABI).
//! Констант, макросов и inline-функций в файле нет.
//!
//! Все поля — nullable C function pointers, портированы как
//! `Option<unsafe extern "C" fn(..)>` с точным сохранением сигнатур C
//! (размер и ABI не меняются: `NULL` <=> `None`, niche-указатель на
//! функцию гарантирует тот же размер, что у сырого указателя).
//!
//! # SAFETY
//! Вызов любого `Some(f)` — `unsafe`. Вызывающий обязан выполнить
//! контракты C оригинала, в частности:
//! - все `*mut`-/`*const`-аргументы валидны (non-null, выровнены, живы
//!   на время вызова), кроме явно nullable мест;
//! - `char*`/`const char*`-строки (`pfnPlayerMoveTexture.name`,
//!   `KB_Find.name`, `pfnAddEntity.modelname`, `pfnConnectionlessPacket.args`,
//!   `pfnKey_Event.pszCurrentBinding`) — NUL-terminated C-строки;
//! - `pfnDemo_ReadBuffer.buffer` — буфер на `size` байт;
//!   `pfnConnectionlessPacket.buffer`/`size` — буфер и его размер,
//!   движок пишет ответ и обновляет `*size`;
//! - возвращённые `KB_Find`/`pfnGetClientFactory` указатели принадлежат
//!   клиентской DLL (в C контракта освобождения нет — не освобождать);
//! - для `pfnClipMoveToEntity` параметры `vec3_t` в C затухают
//!   (decay) в `float*` — см. поле [`cldll_func_s::pfnClipMoveToEntity`].
//!
//! Зависимости: все referenced типы, кроме базовых алиасов / `qboolean`,
//! в этом заголовке только за указателями — портированы локальными
//! opaque-placeholder'ами (integrator: dedup, заменить полными
//! определениями из соответствующих заголовков при интеграции).
//! Forward-declared в самом `cdll_exp.h` (строки 18–20) типы:
//! [`tempent_s`], [`engine_studio_api_s`], [`r_studio_interface_s`].

#![allow(non_camel_case_types, non_snake_case)]

use std::os::raw::{c_char, c_uint, c_void};

// =====================================================================
// Базовые типы: xash3d_types.h / mathlib.h (integrator: dedup)
// =====================================================================

// DEDUP wave1E: канон xtypes — `byte = u8`, `vec_t = f32` тождественны;
// `qboolean` — тот же 4-байтный `#[repr(C)]`-enum `False=0`/`True=1` с
// `From<bool>`↔`From<qboolean> for bool`. `FALSE`/`TRUE` — канонические
// `QFALSE`/`QTRUE` под исходными именами.
pub use xtypes::byte;
pub use xtypes::vec_t;
pub use xtypes::qboolean;
pub use xtypes::{QFALSE as FALSE, QTRUE as TRUE};

/// DEDUP wave1E: kept-local — C: `typedef vec_t vec3_t[3];` массив против
/// канонического struct `Vec3{x,y,z}` в xtypes.
pub type vec3_t = [vec_t; 3];

// =====================================================================
// Opaque placeholder'ы зависимостей — только за указателями
// (integrator: dedup — заменить полными определениями)
// =====================================================================

macro_rules! opaque {
    ($name:ident) => {
        #[repr(C)]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
        pub struct $name {
            pub _private: [u8; 0],
        }
    };
}

// C: `struct tempent_s;` (forward-declared в `cdll_exp.h`:18; полное
// определение — в другом заголовке). integrator: dedup
opaque!(tempent_s);

// C: `struct engine_studio_api_s;` (forward-declared в `cdll_exp.h`:19;
// полное определение + `engine_studio_api_t` — `common/r_studioint.h`).
// integrator: dedup
opaque!(engine_studio_api_s);
/// C: `typedef struct engine_studio_api_s engine_studio_api_t;`
/// integrator: dedup
pub type engine_studio_api_t = engine_studio_api_s;

// C: `struct r_studio_interface_s;` (forward-declared в `cdll_exp.h`:20;
// полное определение + `r_studio_interface_t` — `common/r_studioint.h`).
// integrator: dedup
opaque!(r_studio_interface_s);
/// C: `typedef struct r_studio_interface_s r_studio_interface_t;`
/// integrator: dedup
pub type r_studio_interface_t = r_studio_interface_s;

// C (`engine/cdll_int.h`): `typedef struct cl_enginefuncs_s { ... }
// cl_enginefunc_t;` — здесь только за указателем (`pfnInitialize`).
// integrator: dedup
opaque!(cl_enginefuncs_s);
/// C: `typedef struct cl_enginefuncs_s cl_enginefunc_t;` integrator: dedup
pub type cl_enginefunc_t = cl_enginefuncs_s;

// C (`engine/cdll_int.h`): `typedef struct client_data_s { ... }
// client_data_t;` — НЕ путать с `clientdata_t` (`entity_state.h`).
// integrator: dedup
opaque!(client_data_s);
/// C: `typedef struct client_data_s client_data_t;` integrator: dedup
pub type client_data_t = client_data_s;

// C (`pm_shared/pm_defs.h`): `typedef struct playermove_s { ... }
// playermove_t;` integrator: dedup
opaque!(playermove_s);
/// C: `typedef struct playermove_s playermove_t;` integrator: dedup
pub type playermove_t = playermove_s;

// C (`common/usercmd.h`): `typedef struct usercmd_s { ... } usercmd_t;`
// (полный порт — W0/W1-крейт `usercmd.h`). integrator: dedup
opaque!(usercmd_s);
/// C: `typedef struct usercmd_s usercmd_t;` integrator: dedup
pub type usercmd_t = usercmd_s;

// C (`common/ref_params.h`): `typedef struct ref_params_s { ... }
// ref_params_t;` integrator: dedup
opaque!(ref_params_s);
/// C: `typedef struct ref_params_s ref_params_t;` integrator: dedup
pub type ref_params_t = ref_params_s;

// C (`common/cl_entity.h`): `typedef struct cl_entity_s cl_entity_t;`
// integrator: dedup
opaque!(cl_entity_s);
/// C: `typedef struct cl_entity_s cl_entity_t;` integrator: dedup
pub type cl_entity_t = cl_entity_s;

// C (`common/studio_event.h`): `typedef struct mstudioevent_s { ... }
// mstudioevent_t;` integrator: dedup
opaque!(mstudioevent_s);
/// C: `typedef struct mstudioevent_s mstudioevent_t;` integrator: dedup
pub type mstudioevent_t = mstudioevent_s;

// C (`common/entity_state.h`): `typedef struct local_state_s { ... }
// local_state_t;` integrator: dedup
opaque!(local_state_s);
/// C: `typedef struct local_state_s local_state_t;` integrator: dedup
pub type local_state_t = local_state_s;

// C (`common/entity_state.h`): `typedef struct entity_state_s
// entity_state_t;` integrator: dedup
opaque!(entity_state_s);
/// C: `typedef struct entity_state_s entity_state_t;` integrator: dedup
pub type entity_state_t = entity_state_s;

// C (`common/entity_state.h`): `typedef struct clientdata_s { ... }
// clientdata_t;` — НЕ путать с `client_data_t` (`cdll_int.h`).
// integrator: dedup
opaque!(clientdata_s);
/// C: `typedef struct clientdata_s clientdata_t;` integrator: dedup
pub type clientdata_t = clientdata_s;

// C (`common/weaponinfo.h`): `typedef struct weapon_data_s { ... }
// weapon_data_t;` integrator: dedup
opaque!(weapon_data_s);
/// C: `typedef struct weapon_data_s weapon_data_t;` integrator: dedup
pub type weapon_data_t = weapon_data_s;

// C (`common/netadr.h`): `typedef struct netadr_s { ... } netadr_t;`
// integrator: dedup
opaque!(netadr_s);
/// C: `typedef struct netadr_s netadr_t;` integrator: dedup
pub type netadr_t = netadr_s;

// C (`common/render_api.h`): `typedef struct render_api_s { ... }
// render_api_t;` integrator: dedup
opaque!(render_api_s);
/// C: `typedef struct render_api_s render_api_t;` integrator: dedup
pub type render_api_t = render_api_s;

// C (`common/render_api.h`): `typedef struct render_interface_s { ... }
// render_interface_t;` integrator: dedup
opaque!(render_interface_s);
/// C: `typedef struct render_interface_s render_interface_t;`
/// integrator: dedup
pub type render_interface_t = render_interface_s;

// C (`pm_shared/pm_defs.h`): `typedef struct physent_s { ... } physent_t;`
// integrator: dedup
opaque!(physent_s);
/// C: `typedef struct physent_s physent_t;` integrator: dedup
pub type physent_t = physent_s;

// C (`common/pmtrace.h`): `typedef struct pmtrace_s pmtrace_t;`
// integrator: dedup
opaque!(pmtrace_s);
/// C: `typedef struct pmtrace_s pmtrace_t;` integrator: dedup
pub type pmtrace_t = pmtrace_s;

// =====================================================================
// cdll_exp.h — таблица экспортов клиентской DLL
// =====================================================================

/// Original C: `typedef struct cldll_func_s { ... } cldll_func_t;`
/// (`cdll_exp.h`, строки 23–75). Порядок полей — часть ABI
/// (`// NOTE: ordering is important!`), не менять.
///
/// Все 48 полей — `Option<unsafe extern "C" fn(..)>` с сигнатурами C
/// 1-в-1 (const-корректность указателей сохранена):
///
/// - `pfnInitialize: int (*)(cl_enginefunc_t *, int)`
/// - `pfnInit: void (*)(void)`
/// - `pfnVidInit: int (*)(void)`
/// - `pfnRedraw: int (*)(float, int)`
/// - `pfnUpdateClientData: int (*)(client_data_t *, float)`
/// - `pfnReset: void (*)(void)`
/// - `pfnPlayerMove: void (*)(struct playermove_s *, int)`
/// - `pfnPlayerMoveInit: void (*)(struct playermove_s *)`
/// - `pfnPlayerMoveTexture: char (*)(char *)`
/// - `IN_ActivateMouse` / `IN_DeactivateMouse` / `IN_ClearStates` /
///   `IN_Accumulate` / `CAM_Think`: `void (*)(void)`
/// - `IN_MouseEvent: void (*)(int)`
/// - `CL_CreateMove: void (*)(float, struct usercmd_s *, int)`
/// - `CL_IsThirdPerson: int (*)(void)`
/// - `CL_CameraOffset: void (*)(float *)`
/// - `KB_Find: void *(*)(const char *)`
/// - `pfnCalcRefdef: void (*)(ref_params_t *)`
/// - `pfnAddEntity: int (*)(int, cl_entity_t *, const char *)`
/// - `pfnCreateEntities` / `pfnDrawNormalTriangles` /
///   `pfnDrawTransparentTriangles`: `void (*)(void)`
/// - `pfnStudioEvent: void (*)(const struct mstudioevent_s *,
///   const cl_entity_t *)`
/// - `pfnPostRunCmd: void (*)(struct local_state_s *,
///   struct local_state_s *, usercmd_t *, int, double, unsigned int)`
/// - `pfnShutdown: void (*)(void)`
/// - `pfnTxferLocalOverrides: void (*)(entity_state_t *,
///   const clientdata_t *)`
/// - `pfnProcessPlayerState: void (*)(entity_state_t *,
///   const entity_state_t *)`
/// - `pfnTxferPredictionData: void (*)(entity_state_t *,
///   const entity_state_t *, clientdata_t *, const clientdata_t *,
///   weapon_data_t *, const weapon_data_t *)`
/// - `pfnDemo_ReadBuffer: void (*)(int, byte *)`
/// - `pfnConnectionlessPacket: int (*)(const struct netadr_s *,
///   const char *, char *, int *)`
/// - `pfnGetHullBounds: int (*)(int, float *, float *)`
/// - `pfnFrame: void (*)(double)`
/// - `pfnKey_Event: int (*)(int, int, const char *)`
/// - `pfnTempEntUpdate: void (*)(double, double, double,
///   struct tempent_s **, struct tempent_s **,
///   int (*)(cl_entity_t *),
///   void (*)(struct tempent_s *, float))`
/// - `pfnGetUserEntity: cl_entity_t *(*)(int)`
/// - `pfnVoiceStatus: void (*)(int, qboolean)`
/// - `pfnDirectorMessage: void (*)(int, void *)`
/// - `pfnGetStudioModelInterface: int (*)(int,
///   struct r_studio_interface_s **, struct engine_studio_api_s *)`
/// - `pfnChatInputPosition: void (*)(int *, int *)`
/// - `pfnGetPlayerTeam: int (*)(int)`
/// - `pfnGetClientFactory: void *(*)(void)`
/// - `pfnGetRenderInterface` (Xash3D ext):
///   `int (*)(int, render_api_t *, render_interface_t *)`
/// - `pfnClipMoveToEntity` (Xash3D ext):
///   `void (*)(struct physent_s *, const vec3_t, vec3_t, vec3_t,
///   const vec3_t, struct pmtrace_s *)` — параметры `vec3_t` в C
///   затухают в `vec_t*` (array-to-pointer decay у параметра-массива,
///   ср. `physint.h: ClipMoveToEntity(..., const float *, float *,
///   float *, const float *, ...)`), поэтому здесь `*const vec_t` /
///   *mut [`vec_t`], а НЕ [`vec3_t`] по значению.
/// - `pfnTouchEvent` (SDL ext):
///   `int (*)(int, int, float, float, float, float)`
/// - `pfnMoveEvent` (SDL ext): `void (*)(float, float)`
/// - `pfnLookEvent` (SDL ext): `void (*)(float, float)`
///
/// # SAFETY
/// Вызов любого `Some(f)` — `unsafe`: см. контракт в crate-документации.
/// Вложенные колбэки `pfnTempEntUpdate` в C — обычные function pointers
/// (могут быть `NULL`), поэтому обёрнуты в `Option<...>` — ABI тот же.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct cldll_func_s {
    pub pfnInitialize:
        Option<unsafe extern "C" fn(*mut cl_enginefunc_t, i32) -> i32>,
    pub pfnInit: Option<unsafe extern "C" fn()>,
    pub pfnVidInit: Option<unsafe extern "C" fn() -> i32>,
    pub pfnRedraw: Option<unsafe extern "C" fn(f32, i32) -> i32>,
    pub pfnUpdateClientData:
        Option<unsafe extern "C" fn(*mut client_data_t, f32) -> i32>,
    pub pfnReset: Option<unsafe extern "C" fn()>,
    pub pfnPlayerMove:
        Option<unsafe extern "C" fn(*mut playermove_s, i32)>,
    pub pfnPlayerMoveInit:
        Option<unsafe extern "C" fn(*mut playermove_s)>,
    pub pfnPlayerMoveTexture:
        Option<unsafe extern "C" fn(*mut c_char) -> c_char>,
    pub IN_ActivateMouse: Option<unsafe extern "C" fn()>,
    pub IN_DeactivateMouse: Option<unsafe extern "C" fn()>,
    pub IN_MouseEvent: Option<unsafe extern "C" fn(i32)>,
    pub IN_ClearStates: Option<unsafe extern "C" fn()>,
    pub IN_Accumulate: Option<unsafe extern "C" fn()>,
    pub CL_CreateMove:
        Option<unsafe extern "C" fn(f32, *mut usercmd_s, i32)>,
    pub CL_IsThirdPerson: Option<unsafe extern "C" fn() -> i32>,
    pub CL_CameraOffset: Option<unsafe extern "C" fn(*mut f32)>,
    pub KB_Find:
        Option<unsafe extern "C" fn(*const c_char) -> *mut c_void>,
    pub CAM_Think: Option<unsafe extern "C" fn()>,
    pub pfnCalcRefdef: Option<unsafe extern "C" fn(*mut ref_params_t)>,
    pub pfnAddEntity: Option<
        unsafe extern "C" fn(i32, *mut cl_entity_t, *const c_char) -> i32,
    >,
    pub pfnCreateEntities: Option<unsafe extern "C" fn()>,
    pub pfnDrawNormalTriangles: Option<unsafe extern "C" fn()>,
    pub pfnDrawTransparentTriangles: Option<unsafe extern "C" fn()>,
    pub pfnStudioEvent: Option<
        unsafe extern "C" fn(*const mstudioevent_s, *const cl_entity_t),
    >,
    pub pfnPostRunCmd: Option<
        unsafe extern "C" fn(
            *mut local_state_s,
            *mut local_state_s,
            *mut usercmd_t,
            i32,
            f64,
            c_uint,
        ),
    >,
    pub pfnShutdown: Option<unsafe extern "C" fn()>,
    pub pfnTxferLocalOverrides: Option<
        unsafe extern "C" fn(*mut entity_state_t, *const clientdata_t),
    >,
    pub pfnProcessPlayerState: Option<
        unsafe extern "C" fn(*mut entity_state_t, *const entity_state_t),
    >,
    pub pfnTxferPredictionData: Option<
        unsafe extern "C" fn(
            *mut entity_state_t,
            *const entity_state_t,
            *mut clientdata_t,
            *const clientdata_t,
            *mut weapon_data_t,
            *const weapon_data_t,
        ),
    >,
    pub pfnDemo_ReadBuffer: Option<unsafe extern "C" fn(i32, *mut byte)>,
    pub pfnConnectionlessPacket: Option<
        unsafe extern "C" fn(
            *const netadr_s,
            *const c_char,
            *mut c_char,
            *mut i32,
        ) -> i32,
    >,
    pub pfnGetHullBounds:
        Option<unsafe extern "C" fn(i32, *mut f32, *mut f32) -> i32>,
    pub pfnFrame: Option<unsafe extern "C" fn(f64)>,
    pub pfnKey_Event:
        Option<unsafe extern "C" fn(i32, i32, *const c_char) -> i32>,
    pub pfnTempEntUpdate: Option<
        unsafe extern "C" fn(
            f64,
            f64,
            f64,
            *mut *mut tempent_s,
            *mut *mut tempent_s,
            Option<unsafe extern "C" fn(*mut cl_entity_t) -> i32>,
            Option<unsafe extern "C" fn(*mut tempent_s, f32)>,
        ),
    >,
    pub pfnGetUserEntity:
        Option<unsafe extern "C" fn(i32) -> *mut cl_entity_t>,
    pub pfnVoiceStatus: Option<unsafe extern "C" fn(i32, qboolean)>,
    pub pfnDirectorMessage: Option<unsafe extern "C" fn(i32, *mut c_void)>,
    pub pfnGetStudioModelInterface: Option<
        unsafe extern "C" fn(
            i32,
            *mut *mut r_studio_interface_s,
            *mut engine_studio_api_s,
        ) -> i32,
    >,
    pub pfnChatInputPosition: Option<unsafe extern "C" fn(*mut i32, *mut i32)>,
    pub pfnGetPlayerTeam: Option<unsafe extern "C" fn(i32) -> i32>,
    pub pfnGetClientFactory: Option<unsafe extern "C" fn() -> *mut c_void>,
    // Xash3D extension
    pub pfnGetRenderInterface: Option<
        unsafe extern "C" fn(i32, *mut render_api_t, *mut render_interface_t) -> i32,
    >,
    pub pfnClipMoveToEntity: Option<
        unsafe extern "C" fn(
            *mut physent_s,
            *const vec_t,
            *mut vec_t,
            *mut vec_t,
            *const vec_t,
            *mut pmtrace_s,
        ),
    >,
    // More extensions for the extensions god! (SDL Xash port)
    pub pfnTouchEvent:
        Option<unsafe extern "C" fn(i32, i32, f32, f32, f32, f32) -> i32>,
    pub pfnMoveEvent: Option<unsafe extern "C" fn(f32, f32)>,
    pub pfnLookEvent: Option<unsafe extern "C" fn(f32, f32)>,
}

/// C: `typedef struct cldll_func_s cldll_func_t;`
pub type cldll_func_t = cldll_func_s;

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{offset_of, size_of};

    #[test]
    fn base_aliases_match_c() {
        assert_eq!(size_of::<byte>(), 1);
        assert_eq!(size_of::<vec_t>(), 4);
        assert_eq!(size_of::<vec3_t>(), 12);
        assert_eq!(size_of::<qboolean>(), 4);
        assert_eq!(FALSE as i32, 0);
        assert_eq!(TRUE as i32, 1);
        assert_eq!(qboolean::from(true), TRUE);
        assert!(!bool::from(FALSE));
    }

    #[cfg(target_pointer_width = "64")]
    #[test]
    fn cldll_layout_64() {
        // 48 указателей подряд, без паддинга: 48 * 8 = 384, шаг 8.
        assert_eq!(size_of::<cldll_func_t>(), 48 * 8);
        assert_eq!(size_of::<Option<unsafe extern "C" fn()>>(), 8);
        assert_eq!(offset_of!(cldll_func_t, pfnInitialize), 0);
        assert_eq!(offset_of!(cldll_func_t, pfnInit), 8);
        assert_eq!(offset_of!(cldll_func_t, pfnPlayerMoveTexture), 8 * 8);
        assert_eq!(offset_of!(cldll_func_t, IN_ActivateMouse), 9 * 8);
        assert_eq!(offset_of!(cldll_func_t, CL_CreateMove), 14 * 8);
        assert_eq!(offset_of!(cldll_func_t, KB_Find), 17 * 8);
        assert_eq!(offset_of!(cldll_func_t, pfnCalcRefdef), 19 * 8);
        assert_eq!(offset_of!(cldll_func_t, pfnPostRunCmd), 25 * 8);
        assert_eq!(offset_of!(cldll_func_t, pfnFrame), 33 * 8);
        assert_eq!(offset_of!(cldll_func_t, pfnTempEntUpdate), 35 * 8);
        assert_eq!(offset_of!(cldll_func_t, pfnGetUserEntity), 36 * 8);
        assert_eq!(offset_of!(cldll_func_t, pfnGetStudioModelInterface), 39 * 8);
        assert_eq!(offset_of!(cldll_func_t, pfnGetClientFactory), 42 * 8);
        assert_eq!(offset_of!(cldll_func_t, pfnGetRenderInterface), 43 * 8);
        assert_eq!(offset_of!(cldll_func_t, pfnClipMoveToEntity), 44 * 8);
        assert_eq!(offset_of!(cldll_func_t, pfnTouchEvent), 45 * 8);
        assert_eq!(offset_of!(cldll_func_t, pfnMoveEvent), 46 * 8);
        assert_eq!(offset_of!(cldll_func_t, pfnLookEvent), 47 * 8);
    }

    #[cfg(target_pointer_width = "32")]
    #[test]
    fn cldll_layout_32() {
        assert_eq!(size_of::<cldll_func_t>(), 48 * 4);
        assert_eq!(offset_of!(cldll_func_t, pfnInitialize), 0);
        assert_eq!(offset_of!(cldll_func_t, pfnLookEvent), 47 * 4);
    }

    #[test]
    fn default_is_all_none() {
        let api = cldll_func_t::default();
        assert!(api.pfnInitialize.is_none());
        assert!(api.pfnInit.is_none());
        assert!(api.pfnPlayerMoveTexture.is_none());
        assert!(api.KB_Find.is_none());
        assert!(api.pfnTempEntUpdate.is_none());
        assert!(api.pfnGetStudioModelInterface.is_none());
        assert!(api.pfnGetRenderInterface.is_none());
        assert!(api.pfnClipMoveToEntity.is_none());
        assert!(api.pfnTouchEvent.is_none());
        assert!(api.pfnLookEvent.is_none());
    }

    #[test]
    fn assign_and_call_smoke() {
        unsafe extern "C" fn init(_e: *mut cl_enginefunc_t, v: i32) -> i32 {
            v + 1
        }
        unsafe extern "C" fn redraw(t: f32, _i: i32) -> i32 {
            t as i32
        }
        unsafe extern "C" fn voice(_e: i32, talk: qboolean) -> () {
            assert_eq!(talk, qboolean::True);
        }

        let mut api = cldll_func_t::default();
        api.pfnInitialize = Some(init);
        api.pfnRedraw = Some(redraw);
        api.pfnVoiceStatus = Some(voice);

        // SAFETY: функции выше — безопасные заглушки, указатели не
        // разыменовываются (init игнорирует _e, передаём null).
        unsafe {
            assert_eq!(
                api.pfnInitialize.unwrap()(std::ptr::null_mut(), 41),
                42
            );
            assert_eq!(api.pfnRedraw.unwrap()(3.9, 1), 3);
            api.pfnVoiceStatus.unwrap()(7, qboolean::True);
        }
    }

    #[test]
    fn tempent_update_nested_callbacks_callable() {
        unsafe extern "C" fn add_visible(_e: *mut cl_entity_t) -> i32 {
            1
        }
        unsafe extern "C" fn play_sound(_t: *mut tempent_s, _d: f32) {}
        unsafe extern "C" fn upd(
            _ft: f64,
            _ct: f64,
            _g: f64,
            _free: *mut *mut tempent_s,
            _act: *mut *mut tempent_s,
            add: Option<unsafe extern "C" fn(*mut cl_entity_t) -> i32>,
            play: Option<unsafe extern "C" fn(*mut tempent_s, f32)>,
        ) {
            // SAFETY: add/play — переданные выше Some(...) заглушки,
            // указатели не разыменовываются.
            unsafe {
                assert_eq!(add.unwrap()(std::ptr::null_mut()), 1);
                play.unwrap()(std::ptr::null_mut(), 0.5);
            }
        }

        let mut api = cldll_func_t::default();
        api.pfnTempEntUpdate = Some(upd);
        // SAFETY: upd не разыменовывает указатели tempent'ов.
        unsafe {
            api.pfnTempEntUpdate.unwrap()(
                0.0,
                0.0,
                800.0,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                Some(add_visible),
                Some(play_sound),
            );
        }
    }

    #[test]
    fn opaque_pointers_are_zero_sized() {
        assert_eq!(size_of::<tempent_s>(), 0);
        assert_eq!(size_of::<cl_enginefunc_t>(), 0);
        assert_eq!(size_of::<entity_state_t>(), 0);
        assert!(std::ptr::null::<tempent_s>().is_null());
    }
}
