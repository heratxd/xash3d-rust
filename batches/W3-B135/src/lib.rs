//! Порт `xash3d/mainui/enginecallback_menu.h` (309 строк) —
//! класс `EngFuncs`: статические C++-обёртки меню над таблицей
//! движковых колбэков `engfuncs` (`ui_enginefuncs_t`) и текстовой
//! таблицей `textfuncs` (`ui_textfuncs_t`).
//!
//! В оригинале определений структур таблиц нет: `ui_enginefuncs_t` /
//! `ui_textfuncs_t` приходят через `extdll_menu.h` → `engine/menu_int.h`.
//! Здесь они введены локально полными копиями (81 + 4 поля, `repr(C)`,
//! все поля `Option<unsafe extern "C" fn(..)>`) и помечены
//! `integrator: dedup` — канонический порт того же заголовка уже есть
//! в крейтете `w2_b005`, при склейке оставить его.
//!
//! # FFI / SAFETY
//!
//! Все обёртки [`EngFuncs`] — `unsafe fn`: вызывающий гарантирует,
//! что глобальные таблицы [`engfuncs`] / [`textfuncs`] инициализированы
//! движком (через `MENUAPI`, см. `w2_b005`), все `*const/*mut`
//! указывают на валидные NUL-терминированные строки / живые объекты
//! на время вызова, а сигнатуры колбэков соответствуют C-оригиналу.
//! В C++ обёртки слепо вызывают поле таблицы: NULL-вызов = краш.
//! В Rust `expect(...)` превращает это в panic с именем поля.
//! `None` в поле таблицы соответствует нулевому указателю в C.
//!
//! # Перегрузки C++
//!
//! Rust не поддерживает перегрузку: основная сигнатура сохраняет имя,
//! остальные получают суффиксы (см. SUMMARY.md за картой):
//! `PIC_Load_flags` (2-аргументная), `*_xy`, `*_point_size`, `*_point`
//! для семейства `PIC_Draw*`, `DrawConsoleString_point`.
//! Дефолтные аргументы C++ (`flags = 0`, `prc = NULL`, `alpha = 255`,
//! `gamedironly = 0`, `pLength = 0`, `topColor/bottomColor = -1`,
//! `a = 255` у `PIC_Set`) в Rust стали обязательными параметрами —
//! значения по умолчанию указаны в doc-комментариях.
//!
//! # Условные ветки оригинала
//!
//! - `NEW_ENGINE_INTERFACE` (строки 25–31, 265–279) в этом дереве не
//!   определён: алиас `ref_menu_params_*` = `ref_params_*`, а
//!   `COM_SaveFile` / `DeleteFile` возвращают `false` (0) — так и
//!   портировано, с сохранением обеих веток в документации.
//! - `XASH_DISABLE_FWGS_EXTENSIONS` (строки 283–289) не определён:
//!   портирована FWGS-ветка `EnableTextInput` (проверка на NULL).

#![allow(non_camel_case_types, non_snake_case, unused_unsafe, static_mut_refs)]

use core::ffi::{c_char, c_int, c_long, c_uchar, c_void};

// =====================================================================
// Dedup-типы из включённых заголовков (integrator: dedup)
// =====================================================================

/// integrator: dedup — C (`extdll_menu.h:79`): `typedef unsigned char byte;`
pub type byte = u8;

/// integrator: dedup — C (`engine/menu_int.h:23`): `typedef int HIMAGE;`
pub type HIMAGE = c_int;

/// integrator: dedup — C (`common/wrect.h`):
/// `typedef struct wrect_s { int left, right, top, bottom; } wrect_t;`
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

/// integrator: dedup — C (`common/cvardef.h`):
/// `typedef struct cvar_s { char *name; char *string; int flags;
/// float value; struct cvar_s *next; } cvar_t;`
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

/// integrator: dedup — C (`common/gameinfo.h`): `GAMEINFO`.
/// Поле `type` — raw identifier `r#type`.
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

impl Default for GAMEINFO {
    /// C zero-init: все байты 0.
    fn default() -> Self {
        // SAFETY: все поля — plain-data массивы/числа, all-zero pattern валиден.
        unsafe { core::mem::zeroed() }
    }
}

/// integrator: dedup — C (`common/netadr.h`): `netadrtype_t`.
/// Передаётся по значению (`pfnClientJoin`), layout полный.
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

/// integrator: dedup — C (`common/netadr.h`):
/// `typedef struct netadr_s { netadrtype_t type; unsigned char ip[4];
/// unsigned char ipx[10]; unsigned short port; } netadr_t;`
/// Поле `type` — raw identifier `r#type`.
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

/// integrator: dedup — C (`common/con_nprint.h`):
/// `typedef struct con_nprint_s { int index; float time_to_live;
/// float color[3]; } con_nprint_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct con_nprint_t {
    pub index: c_int,
    pub time_to_live: f32,
    pub color: [f32; 3],
}
/// C тег структуры.
pub type con_nprint_s = con_nprint_t;

/// integrator: dedup — C (`mainui/Primitive.h:111-152`): `struct Point`
/// (минимальная layout-копия: только поля `x, y`; методы/операторы
/// C++ в этот батч не входят).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Point {
    pub x: c_int,
    pub y: c_int,
}

impl Point {
    /// C++: `Point(int x, int y)`.
    pub const fn new(x: c_int, y: c_int) -> Self {
        Point { x, y }
    }
}

/// integrator: dedup — C (`mainui/Primitive.h:154-189`): `struct Size`
/// (минимальная layout-копия: только поля `w, h`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Size {
    pub w: c_int,
    pub h: c_int,
}

impl Size {
    /// C++: `Size(int w, int h)`.
    pub const fn new(w: c_int, h: c_int) -> Self {
        Size { w, h }
    }
}

// ---- Opaque pointer-only заглушки (integrator: dedup) ----
//
// Эти типы в заголовке встречаются только за указателями
// (`cl_entity_s *`, `const ref_params_s *`); полные layout-копии —
// отдельные батчи. Здесь — zero-sized заглушки: размер/поля НЕ
// соответствуют C, корректны только как тип указателя.
// integrator: dedup — заменить на настоящие определения.

/// integrator: dedup — C: `struct cl_entity_s` (только указатели).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct cl_entity_s {
    pub _private: [u8; 0],
}
/// C typedef: `cl_entity_t`.
pub type cl_entity_t = cl_entity_s;

/// integrator: dedup — C: `struct ref_params_s` (только указатели).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ref_params_s {
    pub _private: [u8; 0],
}
/// C typedef: `ref_params_t`.
pub type ref_params_t = ref_params_s;

/// integrator: dedup — C: `struct ref_viewpass_s`: цель алиаса
/// `ref_menu_params_*` при определённом `NEW_ENGINE_INTERFACE`
/// (строки 25–27 оригинала). В текущей конфигурации не используется.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ref_viewpass_s {
    pub _private: [u8; 0],
}
/// C typedef: `ref_viewpass_t`.
pub type ref_viewpass_t = ref_viewpass_s;

// =====================================================================
// Алиас ref_menu_params_* (строки 25–31 оригинала)
// =====================================================================

/// `true`: `NEW_ENGINE_INTERFACE` не определён, активна else-ветка
/// (строки 28–30): `ref_menu_params_t` = `ref_params_t`.
pub const REF_MENU_PARAMS_IS_REF_PARAMS: bool = true;

/// C (строки 28–30): `#define ref_menu_params_t ref_params_t`
/// (при `NEW_ENGINE_INTERFACE`: `ref_viewpass_t`, строки 25–26).
pub type ref_menu_params_t = ref_params_t;

/// C (строки 28–30): `#define ref_menu_params_s ref_params_s`
/// (при `NEW_ENGINE_INTERFACE`: `ref_viewpass_s`, строки 25–26).
pub type ref_menu_params_s = ref_params_s;

// =====================================================================
// Таблицы движковых колбэков (integrator: dedup с engine/menu_int.h,
// канонический порт — крейт w2_b005)
// =====================================================================

/// integrator: dedup — C (`engine/menu_int.h:47-166`):
/// `typedef struct ui_enginefuncs_s { ... } ui_enginefuncs_t;` (81 поле).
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

/// integrator: dedup — C (`engine/menu_int.h:168-173`):
/// `typedef struct ui_textfuncs_s { ... } ui_textfuncs_t;` (4 поля).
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

// =====================================================================
// Статические таблицы класса EngFuncs (строки 280, 284 оригинала)
// =====================================================================

/// C: `static ui_enginefuncs_t engfuncs;` (строка 280) — член класса
/// `EngFuncs`; здесь — глобалка крейта с тем же именем и zero-init
/// (все поля `None` = NULL, как статик в C++).
pub static mut engfuncs: ui_enginefuncs_t = unsafe { core::mem::zeroed() };

/// C: `static ui_textfuncs_t textfuncs;` (строка 284, ветка FWGS).
/// Zero-init: все поля `None`.
pub static mut textfuncs: ui_textfuncs_t = unsafe { core::mem::zeroed() };

// =====================================================================
// Шов EngineCallback.cpp (тела 11 decl-only методов, строки 20-94):
// зеркало uiStatic + g_FontMgr + UI_DrawString + Con_Utf*.
// Интегратор держит это в синхроне с каноническим BaseMenu/uiStatic
// (W3-B127 UiStatic.enable_alpha_factor/alpha_factor/h_console_font)
// и W2-B046 (шрифт conchars, g_FontMgr).
// =====================================================================

/// C: `uiStatic.enableAlphaFactor` / `alphaFactor` / `hConsoleFont`
/// (`BaseMenu.h:86,96-97`) — то, что читают тела EngineCallback.cpp.
/// Дефолт zero-init как статика C++.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EngCallbackUiState {
    pub enable_alpha_factor: bool,
    pub alpha_factor: f32,
    pub h_console_font: c_int,
    pub screen_width: f32,
    pub screen_height: f32,
}

impl Default for EngCallbackUiState {
    fn default() -> Self {
        Self {
            enable_alpha_factor: false,
            alpha_factor: 0.0,
            h_console_font: 0,
            screen_width: 0.0,
            screen_height: 0.0,
        }
    }
}

/// Глобалка-зеркало `uiStatic` для тел EngFuncs (EngineCallback.cpp).
/// Интегратор обновляет из канонического UiStatic (W3-B127) на init/vid_init.
pub static mut ENG_CALLBACK_UI: EngCallbackUiState = EngCallbackUiState {
    enable_alpha_factor: false,
    alpha_factor: 0.0,
    h_console_font: 0,
    screen_width: 0.0,
    screen_height: 0.0,
};

/// C: file-static `color` (EngineCallback.cpp:50), zero-init.
/// Ставится `DrawSetTextColor`, читается `DrawConsoleString`.
pub static mut ENG_TEXT_COLOR: u32 = 0;

/// Шов `g_FontMgr` (font/FontManager.h:41,47) + `UI_DrawString`
/// (BaseMenu.h:184). Реальная реализация — W2-B046/W3-B127 у интегратора;
/// здесь только контракт с C-сигнатурами. `None`-бекенд = no-op/ноль
/// (безопасный дефолт, не паника).
pub trait EngFontManager {
    /// C: `g_FontMgr.GetFontTall(font)`.
    fn get_font_tall(&mut self, font: c_int) -> c_int {
        0
    }
    /// C: `g_FontMgr.GetTextSize(font, text, wide, tall)`.
    fn get_text_size(&mut self, font: c_int, _text: *const c_char, wide: *mut c_int, tall: *mut c_int) {
        unsafe {
            if !wide.is_null() {
                *wide = 0;
            }
            if !tall.is_null() {
                *tall = 0;
            }
        }
    }
    /// C: `UI_DrawString(font, x, y, w, h, str, col, charH, justify, flags=0)`.
    #[allow(clippy::too_many_arguments)]
    fn ui_draw_string(
        &mut self,
        _font: c_int,
        _x: c_int,
        _y: c_int,
        _w: c_int,
        _h: c_int,
        _text: *const c_char,
        _col: u32,
        _char_h: c_int,
        _justify: u32,
        _flags: u32,
    ) -> c_int {
        0
    }
}

/// No-op [`EngFontManager`]: tall 0, size (0,0), ничего не рисует.
#[derive(Debug, Default, Clone, Copy)]
pub struct NullEngFontManager;
impl EngFontManager for NullEngFontManager {}

/// Точка установки бекенда шрифтов (интегратор ставит свой адаптер
/// поверх W2-B046 `g_FontMgr` + W3-B127 `UiStatic::draw_string`).
/// Не установлен (`None`) → no-op/ноль, как у Null-бекенда.
pub static mut ENG_FONT_MGR: Option<*mut dyn EngFontManager> = None;

/// Установить бекенд шрифтов на время жизни указателя.
/// SAFETY: указатель должен оставаться валидным, пока установлен.
pub unsafe fn set_eng_font_manager(mgr: *mut dyn EngFontManager) {
    unsafe {
        *core::ptr::addr_of_mut!(ENG_FONT_MGR) = Some(mgr);
    }
}

/// Снять бекенд шрифтов (вернуться к no-op).
pub unsafe fn clear_eng_font_manager() {
    unsafe {
        *core::ptr::addr_of_mut!(ENG_FONT_MGR) = None;
    }
}

/// Вызвать замыкание с бекендом шрифтов, если установлен.
/// SAFETY: вызывающий гарантирует, что установленный указатель валиден.
unsafe fn with_font_mgr<R>(f: impl FnOnce(&mut dyn EngFontManager) -> R) -> Option<R> {
    unsafe {
        match *core::ptr::addr_of!(ENG_FONT_MGR) {
            Some(p) if !p.is_null() => Some(f(&mut *p)),
            _ => None,
        }
    }
}

/// C: `PackRGBA(r,g,b,a)` (Utils.h:79): `((a)<<24|(r)<<16|(g)<<8|(b))`
/// over `unsigned int` (конверсия int→unsigned — wrap).
pub const fn pack_rgba_cb(r: c_int, g: c_int, b: c_int, a: c_int) -> u32 {
    ((a as u32) << 24) | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32)
}

/// Чистое ядро `PIC_Set`/`FillRGBA` (EngineCallback.cpp:22-23,30-31):
/// `a *= alphaFactor` (float, усечение к int), только при включённом факторе.
pub fn scale_alpha_cb(alpha: c_int, enable: bool, factor: f32) -> c_int {
    if enable {
        (alpha as f32 * factor) as c_int
    } else {
        alpha
    }
}

// Состояние Con_UtfProcessChar (Utils.cpp:435-501, ветка FWGS):
// function-static m/k/uc. В C++ — process-global-статики без синхронизации;
// здесь — один `static` Mutex: наблюдаемое однопоточное поведение то же
// (C-static), конкурентные вызовы сериализуются вместо UB. Интегратору:
// W3-B144 держит thread-local вариант — на склейке оставить этот канон.
struct ConUtfState {
    m: c_int,
    k: c_int,
    uc: c_int,
}
static CON_UTF_STATE: std::sync::Mutex<ConUtfState> =
    std::sync::Mutex::new(ConUtfState { m: -1, k: 0, uc: 0 });

/// Снимок состояния декодера `(m, k, uc)` (для тестов/интегратора).
pub fn con_utf_state() -> (c_int, c_int, c_int) {
    let st = CON_UTF_STATE.lock().unwrap_or_else(|p| p.into_inner());
    (st.m, st.k, st.uc)
}

/// Сбросить/вернуть состояние декодера (для тестов/интегратора).
pub fn con_utf_reset() {
    let mut st = CON_UTF_STATE.lock().unwrap_or_else(|p| p.into_inner());
    st.m = -1;
    st.k = 0;
    st.uc = 0;
}

/// C: `Con_UtfProcessChar(in)` (Utils.cpp:435, FWGS-ветка) — дословный порт.
pub fn con_utf_process_char(input: c_int) -> c_int {
    let mut st = CON_UTF_STATE.lock().unwrap_or_else(|p| p.into_inner());
    // Disjoint-field reborrows через raw-указатели на поля того же lock:
    // компилятор не видит disjointness через tuple из &mut — берём адреса.
    let (m_ptr, k_ptr, uc_ptr) = (
        &mut st.m as *mut c_int,
        &mut st.k as *mut c_int,
        &mut st.uc as *mut c_int,
    );
    let (m_ptr, k_ptr, uc_ptr) = unsafe { (&mut *m_ptr, &mut *k_ptr, &mut *uc_ptr) };
    if input == 0 {
        *m_ptr = -1;
        *k_ptr = 0;
        *uc_ptr = 0;
        return 0;
    }
    if *m_ptr == -1 {
        *uc_ptr = 0;
        if input >= 0xF8 {
            return 0;
        } else if input >= 0xF0 {
            *uc_ptr = input & 0x07;
            *m_ptr = 3;
        } else if input >= 0xE0 {
            *uc_ptr = input & 0x0F;
            *m_ptr = 2;
        } else if input >= 0xC0 {
            *uc_ptr = input & 0x1F;
            *m_ptr = 1;
        } else if input <= 0x7F {
            return input;
        }
        *k_ptr = 0;
        return 0;
    }
    if *k_ptr <= *m_ptr {
        *uc_ptr <<= 6;
        *uc_ptr += input & 0x3F;
        *k_ptr += 1;
    }
    if input > 0xBF || *m_ptr < 0 {
        *m_ptr = -1;
        return 0;
    }
    if *k_ptr == *m_ptr {
        *k_ptr = -1;
        *m_ptr = -1;
        return *uc_ptr;
    }
    0
}

unsafe fn cstr_bytes(p: *const c_char) -> &'static [u8] {
    if p.is_null() {
        return &[];
    }
    unsafe {
        let mut len = 0usize;
        while *p.add(len) != 0 {
            len += 1;
        }
        core::slice::from_raw_parts(p as *const u8, len)
    }
}

/// C: `Con_UtfMoveLeft(str, pos)` (Utils.cpp:523-534).
/// В C читает `str[i]` без проверки длины; здесь конец строки = NUL
/// (декодируется в 0, границу не двигает) вместо UB.
pub fn con_utf_move_left(s: *const c_char, pos: c_int) -> c_int {
    let _ = con_utf_process_char(0);
    if pos == 1 {
        return 0;
    }
    let bytes = unsafe { cstr_bytes(s) };
    let limit = (pos - 1).min(bytes.len() as c_int).max(0);
    let mut k = 0;
    let mut i = 0;
    while i < limit {
        if con_utf_process_char(bytes[i as usize] as c_int) != 0 {
            k = i + 1;
        }
        i += 1;
    }
    let _ = con_utf_process_char(0);
    k
}

/// C: `Con_UtfMoveRight(str, pos, length)` (Utils.cpp:543-555).
pub fn con_utf_move_right(s: *const c_char, pos: c_int, length: c_int) -> c_int {
    let _ = con_utf_process_char(0);
    let bytes = unsafe { cstr_bytes(s) };
    let mut i = pos.max(0);
    loop {
        if i > length {
            break;
        }
        let c = if (i as usize) < bytes.len() {
            bytes[i as usize] as c_int
        } else {
            0
        };
        if con_utf_process_char(c) != 0 {
            return i + 1;
        }
        if (i as usize) >= bytes.len() {
            break;
        }
        i += 1;
    }
    let _ = con_utf_process_char(0);
    pos + 1
}

/// Достать поле таблицы `engfuncs` с panic при NULL (в C — вызов NULL).
macro_rules! eng_fn {
    ($field:ident) => {{
        unsafe { (*core::ptr::addr_of!(engfuncs)).$field }
            .expect(concat!("engfuncs.", stringify!($field), " is NULL (engine table not initialized)"))
    }};
}

// =====================================================================
// Класс EngFuncs (строки 33–293 оригинала)
// =====================================================================

/// C++: `class EngFuncs` — только статические члены; в Rust — unit
/// struct с ассоциированными функциями. Имена методов сохранены
/// как в C++ (перегрузки — суффиксы, см. документацию крейта).
pub struct EngFuncs;

impl EngFuncs {
    // --- image handlers (строки 37–91) ---

    /// C (строка 37): `PIC_Load(szPicName, ucRawImage, ulRawImageSize, flags = 0)`.
    /// В Rust `flags` обязателен.
    pub unsafe fn PIC_Load(szPicName: *const c_char, ucRawImage: *const byte, ulRawImageSize: c_long, flags: c_long) -> HIMAGE {
        unsafe { (eng_fn!(pfnPIC_Load))(szPicName, ucRawImage, ulRawImageSize, flags) }
    }

    /// C (строка 39): перегрузка `PIC_Load(szPicName, flags = 0)` —
    /// зовёт `pfnPIC_Load(szPicName, 0, 0, flags)`.
    pub unsafe fn PIC_Load_flags(szPicName: *const c_char, flags: c_long) -> HIMAGE {
        unsafe { Self::PIC_Load(szPicName, core::ptr::null(), 0, flags) }
    }

    /// C (строка 41): `PIC_Free(szPicName)`.
    pub unsafe fn PIC_Free(szPicName: *const c_char) {
        unsafe { (eng_fn!(pfnPIC_Free))(szPicName) }
    }

    /// C (строка 43): `PIC_Width(hPic)`.
    pub unsafe fn PIC_Width(hPic: HIMAGE) -> c_int {
        unsafe { (eng_fn!(pfnPIC_Width))(hPic) }
    }

    /// C (строка 45): `PIC_Height(hPic)`.
    pub unsafe fn PIC_Height(hPic: HIMAGE) -> c_int {
        unsafe { (eng_fn!(pfnPIC_Height))(hPic) }
    }

    /// C (строка 47): `PIC_Size(hPic)` = `Size(PIC_Width(hPic), PIC_Height(hPic))`.
    pub unsafe fn PIC_Size(hPic: HIMAGE) -> Size {
        Size::new(unsafe { Self::PIC_Width(hPic) }, unsafe { Self::PIC_Height(hPic) })
    }

    /// C (строка 51): `PIC_Set(hPic, r, g, b, a = 255)`.
    /// Тело — `mainui/EngineCallback.cpp:20-26`: при
    /// `uiStatic.enableAlphaFactor` `a *= alphaFactor`, затем
    /// `pfnPIC_Set`. Фактор — [`ENG_CALLBACK_UI`].
    pub unsafe fn PIC_Set(hPic: HIMAGE, r: c_int, g: c_int, b: c_int, a: c_int) {
        let st = unsafe { *core::ptr::addr_of!(ENG_CALLBACK_UI) };
        let a = scale_alpha_cb(a, st.enable_alpha_factor, st.alpha_factor);
        unsafe { (eng_fn!(pfnPIC_Set))(hPic, r, g, b, a) }
    }

    /// C (строка 53): `PIC_Draw(x, y, width, height, prc = NULL)`.
    pub unsafe fn PIC_Draw(x: c_int, y: c_int, width: c_int, height: c_int, prc: *const wrect_t) {
        unsafe { (eng_fn!(pfnPIC_Draw))(x, y, width, height, prc) }
    }

    /// C (строка 55): `PIC_DrawHoles(x, y, width, height, prc = NULL)`.
    pub unsafe fn PIC_DrawHoles(x: c_int, y: c_int, width: c_int, height: c_int, prc: *const wrect_t) {
        unsafe { (eng_fn!(pfnPIC_DrawHoles))(x, y, width, height, prc) }
    }

    /// C (строка 57): `PIC_DrawTrans(x, y, width, height, prc = NULL)`.
    pub unsafe fn PIC_DrawTrans(x: c_int, y: c_int, width: c_int, height: c_int, prc: *const wrect_t) {
        unsafe { (eng_fn!(pfnPIC_DrawTrans))(x, y, width, height, prc) }
    }

    /// C (строка 59): `PIC_DrawAdditive(x, y, width, height, prc = NULL)`.
    pub unsafe fn PIC_DrawAdditive(x: c_int, y: c_int, width: c_int, height: c_int, prc: *const wrect_t) {
        unsafe { (eng_fn!(pfnPIC_DrawAdditive))(x, y, width, height, prc) }
    }

    /// C (строка 61): перегрузка `PIC_Draw(x, y, prc = NULL)` = `PIC_Draw(x, y, -1, -1, prc)`.
    pub unsafe fn PIC_Draw_xy(x: c_int, y: c_int, prc: *const wrect_t) {
        unsafe { Self::PIC_Draw(x, y, -1, -1, prc) }
    }

    /// C (строка 63): перегрузка `PIC_DrawHoles(x, y, prc = NULL)`.
    pub unsafe fn PIC_DrawHoles_xy(x: c_int, y: c_int, prc: *const wrect_t) {
        unsafe { Self::PIC_DrawHoles(x, y, -1, -1, prc) }
    }

    /// C (строка 65): перегрузка `PIC_DrawTrans(x, y, prc = NULL)`.
    pub unsafe fn PIC_DrawTrans_xy(x: c_int, y: c_int, prc: *const wrect_t) {
        unsafe { Self::PIC_DrawTrans(x, y, -1, -1, prc) }
    }

    /// C (строка 67): перегрузка `PIC_DrawAdditive(x, y, prc = NULL)`.
    pub unsafe fn PIC_DrawAdditive_xy(x: c_int, y: c_int, prc: *const wrect_t) {
        unsafe { Self::PIC_DrawAdditive(x, y, -1, -1, prc) }
    }

    /// C (строка 70): перегрузка `PIC_Draw(Point p, Size s, prc = NULL)`.
    pub unsafe fn PIC_Draw_point_size(p: Point, s: Size, prc: *const wrect_t) {
        unsafe { Self::PIC_Draw(p.x, p.y, s.w, s.h, prc) }
    }

    /// C (строка 72): перегрузка `PIC_DrawHoles(Point p, Size s, prc = NULL)`.
    pub unsafe fn PIC_DrawHoles_point_size(p: Point, s: Size, prc: *const wrect_t) {
        unsafe { Self::PIC_DrawHoles(p.x, p.y, s.w, s.h, prc) }
    }

    /// C (строка 74): перегрузка `PIC_DrawTrans(Point p, Size s, prc = NULL)`.
    pub unsafe fn PIC_DrawTrans_point_size(p: Point, s: Size, prc: *const wrect_t) {
        unsafe { Self::PIC_DrawTrans(p.x, p.y, s.w, s.h, prc) }
    }

    /// C (строка 76): перегрузка `PIC_DrawAdditive(Point p, Size s, prc = NULL)`.
    pub unsafe fn PIC_DrawAdditive_point_size(p: Point, s: Size, prc: *const wrect_t) {
        unsafe { Self::PIC_DrawAdditive(p.x, p.y, s.w, s.h, prc) }
    }

    /// C (строка 78): перегрузка `PIC_Draw(Point p, prc = NULL)` = `PIC_Draw(p.x, p.y, prc)`.
    pub unsafe fn PIC_Draw_point(p: Point, prc: *const wrect_t) {
        unsafe { Self::PIC_Draw_xy(p.x, p.y, prc) }
    }

    /// C (строка 80): перегрузка `PIC_DrawHoles(Point p, prc = NULL)`.
    pub unsafe fn PIC_DrawHoles_point(p: Point, prc: *const wrect_t) {
        unsafe { Self::PIC_DrawHoles_xy(p.x, p.y, prc) }
    }

    /// C (строка 82): перегрузка `PIC_DrawAdditive(Point p, prc = NULL)`.
    pub unsafe fn PIC_DrawAdditive_point(p: Point, prc: *const wrect_t) {
        unsafe { Self::PIC_DrawAdditive_xy(p.x, p.y, prc) }
    }

    /// C (строка 84): перегрузка `PIC_DrawTrans(Point p, prc = NULL)`.
    pub unsafe fn PIC_DrawTrans_point(p: Point, prc: *const wrect_t) {
        unsafe { Self::PIC_DrawTrans_xy(p.x, p.y, prc) }
    }

    /// C (строка 87): `PIC_EnableScissor(x, y, width, height)`.
    pub unsafe fn PIC_EnableScissor(x: c_int, y: c_int, width: c_int, height: c_int) {
        unsafe { (eng_fn!(pfnPIC_EnableScissor))(x, y, width, height) }
    }

    /// C (строка 90): `PIC_DisableScissor()`.
    pub unsafe fn PIC_DisableScissor() {
        unsafe { (eng_fn!(pfnPIC_DisableScissor))() }
    }

    // --- screen handlers (строка 94) ---

    /// C (строка 94): `FillRGBA(x, y, width, height, r, g, b, a)`.
    /// Тело — `mainui/EngineCallback.cpp:28-34`: тот же alpha-factor,
    /// затем `pfnFillRGBA`.
    pub unsafe fn FillRGBA(x: c_int, y: c_int, width: c_int, height: c_int, r: c_int, g: c_int, b: c_int, a: c_int) {
        let st = unsafe { *core::ptr::addr_of!(ENG_CALLBACK_UI) };
        let a = scale_alpha_cb(a, st.enable_alpha_factor, st.alpha_factor);
        unsafe { (eng_fn!(pfnFillRGBA))(x, y, width, height, r, g, b, a) }
    }

    // --- cvar handlers (строки 97–107) ---

    /// C (строка 97): `CvarRegister(szName, szValue, flags)`.
    pub unsafe fn CvarRegister(szName: *const c_char, szValue: *const c_char, flags: c_int) -> *mut cvar_t {
        unsafe { (eng_fn!(pfnRegisterVariable))(szName, szValue, flags) }
    }

    /// C (строка 100): `GetCvarFloat(szName)`.
    pub unsafe fn GetCvarFloat(szName: *const c_char) -> f32 {
        unsafe { (eng_fn!(pfnGetCvarFloat))(szName) }
    }

    /// C (строка 102): `GetCvarString(szName) -> const char *`
    /// (поле таблицы возвращает `char *` — каст как в C++).
    pub unsafe fn GetCvarString(szName: *const c_char) -> *const c_char {
        unsafe { (eng_fn!(pfnGetCvarString))(szName) as *const c_char }
    }

    /// C (строка 104): `CvarSetString(szName, szValue)`.
    pub unsafe fn CvarSetString(szName: *const c_char, szValue: *const c_char) {
        unsafe { (eng_fn!(pfnCvarSetString))(szName, szValue) }
    }

    /// C (строка 106): `CvarSetValue(szName, flValue)`.
    pub unsafe fn CvarSetValue(szName: *const c_char, flValue: f32) {
        unsafe { (eng_fn!(pfnCvarSetValue))(szName, flValue) }
    }

    // --- command handlers (строки 110–121) ---

    /// C (строка 110): `Cmd_AddCommand(cmd_name, function)`; тип
    /// `void (*)(void)` в табличном поле — `Option<unsafe extern "C" fn()>`.
    pub unsafe fn Cmd_AddCommand(cmd_name: *const c_char, function: Option<unsafe extern "C" fn()>) -> c_int {
        unsafe { (eng_fn!(pfnAddCommand))(cmd_name, function) }
    }

    /// C (строка 112): `ClientCmd(execute_now, szCmdString)`.
    pub unsafe fn ClientCmd(execute_now: c_int, szCmdString: *const c_char) {
        unsafe { (eng_fn!(pfnClientCmd))(execute_now, szCmdString) }
    }

    /// C (строка 114): `Cmd_RemoveCommand(cmd_name)`.
    pub unsafe fn Cmd_RemoveCommand(cmd_name: *const c_char) {
        unsafe { (eng_fn!(pfnDelCommand))(cmd_name) }
    }

    /// C (строка 116): `CmdArgc()`.
    pub unsafe fn CmdArgc() -> c_int {
        unsafe { (eng_fn!(pfnCmdArgc))() }
    }

    /// C (строка 118): `CmdArgv(argi) -> const char *` (поле — `char *`).
    pub unsafe fn CmdArgv(argi: c_int) -> *const c_char {
        unsafe { (eng_fn!(pfnCmdArgv))(argi) as *const c_char }
    }

    /// C (строка 120): `CmdArgs() -> const char *` (поле — `char *`).
    pub unsafe fn CmdArgs() -> *const c_char {
        unsafe { (eng_fn!(pfnCmd_Args))() as *const c_char }
    }

    // --- sound handlers (строка 124) ---

    /// C (строка 124): `PlayLocalSound(szSound)`.
    pub unsafe fn PlayLocalSound(szSound: *const c_char) {
        unsafe { (eng_fn!(pfnPlayLocalSound))(szSound) }
    }

    // --- cinematic handlers (строки 128–136) ---

    /// C (строка 128): `DrawLogo(filename, x, y, width, height)`.
    /// Тело — `mainui/EngineCallback.cpp:36-42`: при включённом
    /// alpha-factor — ранний выход, иначе `pfnDrawLogo`.
    pub unsafe fn DrawLogo(filename: *const c_char, x: f32, y: f32, width: f32, height: f32) {
        let st = unsafe { *core::ptr::addr_of!(ENG_CALLBACK_UI) };
        if st.enable_alpha_factor {
            return;
        }
        unsafe { (eng_fn!(pfnDrawLogo))(filename, x, y, width, height) }
    }

    /// C (строка 129): `PrecacheLogo(filename)` = `pfnDrawLogo(filename, 0, 0, 0, 0)`.
    pub unsafe fn PrecacheLogo(filename: *const c_char) {
        unsafe { (eng_fn!(pfnDrawLogo))(filename, 0.0, 0.0, 0.0, 0.0) }
    }

    /// C (строка 131): `GetLogoWidth()`.
    pub unsafe fn GetLogoWidth() -> c_int {
        unsafe { (eng_fn!(pfnGetLogoWidth))() }
    }

    /// C (строка 133): `GetLogoHeight()`.
    pub unsafe fn GetLogoHeight() -> c_int {
        unsafe { (eng_fn!(pfnGetLogoHeight))() }
    }

    /// C (строка 135): `GetLogoLength()` — cinematic duration in seconds.
    pub unsafe fn GetLogoLength() -> f32 {
        unsafe { (eng_fn!(pfnGetLogoLength))() }
    }

    // --- text message system (строки 139–151) ---

    /// C (строка 139): `DrawCharacter(x, y, width, height, ch, ulRGBA, hFont)`.
    /// Тело — `mainui/EngineCallback.cpp:45-48`: прямой форвард в
    /// `pfnDrawCharacter` (alpha-factor НЕ применяется).
    pub unsafe fn DrawCharacter(x: c_int, y: c_int, width: c_int, height: c_int, ch: c_int, ulRGBA: c_int, hFont: HIMAGE) {
        unsafe { (eng_fn!(pfnDrawCharacter))(x, y, width, height, ch, ulRGBA, hFont) }
    }

    /// C (строка 140): `DrawConsoleString(x, y, string)`.
    /// Тело — `mainui/EngineCallback.cpp:57-69`: бокс до правого/нижнего
    /// края экрана, `charSz = g_FontMgr.GetFontTall(hConsoleFont)`,
    /// цвет — file-static `color`, `UI_DrawString(..., QM_TOPLEFT)`.
    /// Шрифт — [`ENG_FONT_MGR`]; не установлен → 0 (ничего не нарисовано).
    pub unsafe fn DrawConsoleString(x: c_int, y: c_int, string: *const c_char) -> c_int {
        let st = unsafe { *core::ptr::addr_of!(ENG_CALLBACK_UI) };
        let w = (st.screen_width - x as f32) as c_int;
        let h = (st.screen_height - y as f32) as c_int;
        let color = unsafe { *core::ptr::addr_of!(ENG_TEXT_COLOR) };
        let font = st.h_console_font;
        unsafe {
            match with_font_mgr(|m| {
                let char_sz = m.get_font_tall(font);
                m.ui_draw_string(font, x, y, w, h, string, color, char_sz, 5, 0)
            }) {
                Some(v) => v,
                None => 0,
            }
        }
    }

    /// C (строка 141): `DrawSetTextColor(r, g, b, alpha = 255)`.
    /// Тело — `mainui/EngineCallback.cpp:52-55`: `color = PackRGBA(...)`.
    pub unsafe fn DrawSetTextColor(r: c_int, g: c_int, b: c_int, alpha: c_int) {
        unsafe {
            *core::ptr::addr_of_mut!(ENG_TEXT_COLOR) = pack_rgba_cb(r, g, b, alpha);
        }
    }

    /// C (строка 142): `ConsoleStringLen(string, length, height)`.
    /// Тело — `mainui/EngineCallback.cpp:71-74`: `GetTextSize`. Без
    /// бекенда — `(0, 0)` в out-параметрах (не crash).
    pub unsafe fn ConsoleStringLen(string: *const c_char, length: *mut c_int, height: *mut c_int) {
        let font = unsafe { (*core::ptr::addr_of!(ENG_CALLBACK_UI)).h_console_font };
        unsafe {
            match with_font_mgr(|m| m.get_text_size(font, string, length, height)) {
                Some(()) => {}
                None => {
                    if !length.is_null() {
                        *length = 0;
                    }
                    if !height.is_null() {
                        *height = 0;
                    }
                }
            }
        }
    }

    /// C (строка 143): `ConsoleCharacterHeight()`.
    /// Тело — `mainui/EngineCallback.cpp:76-79`: `GetFontTall`. Без
    /// бекенда — 0.
    pub unsafe fn ConsoleCharacterHeight() -> c_int {
        let font = unsafe { (*core::ptr::addr_of!(ENG_CALLBACK_UI)).h_console_font };
        unsafe {
            match with_font_mgr(|m| m.get_font_tall(font)) {
                Some(v) => v,
                None => 0,
            }
        }
    }

    /// C (строка 145): перегрузка `DrawConsoleString(Point coord, string)`.
    pub unsafe fn DrawConsoleString_point(coord: Point, string: *const c_char) -> c_int {
        unsafe { Self::DrawConsoleString(coord.x, coord.y, string) }
    }

    /// C (строка 148): `SetConsoleDefaultColor(r, g, b)`
    /// (color must came from colors.lst).
    pub unsafe fn SetConsoleDefaultColor(r: c_int, g: c_int, b: c_int) {
        unsafe { (eng_fn!(pfnSetConsoleDefaultColor))(r, g, b) }
    }

    // --- custom rendering (строки 156–165) ---

    /// C (строка 156): `GetPlayerModel()`.
    pub unsafe fn GetPlayerModel() -> *mut cl_entity_s {
        unsafe { (eng_fn!(pfnGetPlayerModel))() }
    }

    /// C (строка 158): `SetModel(ed, path)`.
    pub unsafe fn SetModel(ed: *mut cl_entity_s, path: *const c_char) {
        unsafe { (eng_fn!(pfnSetModel))(ed, path) }
    }

    /// C (строка 160): `ClearScene()`.
    pub unsafe fn ClearScene() {
        unsafe { (eng_fn!(pfnClearScene))() }
    }

    /// C (строка 162): `RenderScene(fd)`; параметр — `ref_menu_params_s`
    /// (алиас, строки 25–31; поле принимает `ref_params_s` — тот же тип
    /// в активной ветке).
    pub unsafe fn RenderScene(fd: *const ref_menu_params_s) {
        unsafe { (eng_fn!(pfnRenderScene))(fd) }
    }

    /// C (строка 164): `CL_CreateVisibleEntity(type, ent)`.
    pub unsafe fn CL_CreateVisibleEntity(r#type: c_int, ent: *mut cl_entity_s) -> c_int {
        unsafe { (eng_fn!(CL_CreateVisibleEntity))(r#type, ent) }
    }

    // --- misc handlers (строки 169–172; HostError закомментирован, строка 168) ---

    /// C (строка 169): `FileExists(filename, gamedironly = 0)`.
    pub unsafe fn FileExists(filename: *const c_char, gamedironly: c_int) -> c_int {
        unsafe { (eng_fn!(pfnFileExists))(filename, gamedironly) }
    }

    /// C (строка 171): `GetGameDir(szGetGameDir)`.
    pub unsafe fn GetGameDir(szGetGameDir: *mut c_char) {
        unsafe { (eng_fn!(pfnGetGameDir))(szGetGameDir) }
    }

    // --- gameinfo handlers (строки 175–180) ---

    /// C (строка 175): `CreateMapsList(iRefresh)`.
    pub unsafe fn CreateMapsList(iRefresh: c_int) -> c_int {
        unsafe { (eng_fn!(pfnCreateMapsList))(iRefresh) }
    }

    /// C (строка 177): `ClientInGame()`.
    pub unsafe fn ClientInGame() -> c_int {
        unsafe { (eng_fn!(pfnClientInGame))() }
    }

    /// C (строка 179): `ClientJoin(adr)` — `netadr_s` по значению.
    pub unsafe fn ClientJoin(adr: netadr_s) {
        unsafe { (eng_fn!(pfnClientJoin))(adr) }
    }

    // --- parse txt files (строки 183–188) ---

    /// C (строка 183): `COM_LoadFile(filename, pLength = 0)` — `NULL`
    /// допустим для `pLength`.
    pub unsafe fn COM_LoadFile(filename: *const c_char, pLength: *mut c_int) -> *mut byte {
        unsafe { (eng_fn!(COM_LoadFile))(filename, pLength) }
    }

    /// C (строка 185): `COM_ParseFile(data, token)`.
    pub unsafe fn COM_ParseFile(data: *mut c_char, token: *mut c_char) -> *mut c_char {
        unsafe { (eng_fn!(COM_ParseFile))(data, token) }
    }

    /// C (строка 187): `COM_FreeFile(buffer)`.
    pub unsafe fn COM_FreeFile(buffer: *mut c_void) {
        unsafe { (eng_fn!(COM_FreeFile))(buffer) }
    }

    // --- keyfuncs (строки 191–209) ---

    /// C (строка 191): `KEY_ClearStates()` — call when menu open or close.
    pub unsafe fn KEY_ClearStates() {
        unsafe { (eng_fn!(pfnKeyClearStates))() }
    }

    /// C (строка 193): `KEY_SetDest(dest)`.
    pub unsafe fn KEY_SetDest(dest: c_int) {
        unsafe { (eng_fn!(pfnSetKeyDest))(dest) }
    }

    /// C (строка 195): `KeynumToString(keynum)`.
    pub unsafe fn KeynumToString(keynum: c_int) -> *const c_char {
        unsafe { (eng_fn!(pfnKeynumToString))(keynum) }
    }

    /// C (строка 197): `KEY_GetBinding(keynum)`.
    pub unsafe fn KEY_GetBinding(keynum: c_int) -> *const c_char {
        unsafe { (eng_fn!(pfnKeyGetBinding))(keynum) }
    }

    /// C (строка 199): `KEY_SetBinding(keynum, binding)`.
    pub unsafe fn KEY_SetBinding(keynum: c_int, binding: *const c_char) {
        unsafe { (eng_fn!(pfnKeySetBinding))(keynum, binding) }
    }

    /// C (строка 201): `KEY_IsDown(keynum)`.
    pub unsafe fn KEY_IsDown(keynum: c_int) -> c_int {
        unsafe { (eng_fn!(pfnKeyIsDown))(keynum) }
    }

    /// C (строка 203): `KEY_GetOverstrike()`.
    pub unsafe fn KEY_GetOverstrike() -> c_int {
        unsafe { (eng_fn!(pfnKeyGetOverstrikeMode))() }
    }

    /// C (строка 206): `KEY_SetOverstrike(fActive)`.
    pub unsafe fn KEY_SetOverstrike(fActive: c_int) {
        unsafe { (eng_fn!(pfnKeySetOverstrikeMode))(fActive) }
    }

    /// C (строка 208): `KEY_GetState(name)` — для mlook, klook etc.
    pub unsafe fn KEY_GetState(name: *const c_char) -> *mut c_void {
        unsafe { (eng_fn!(pfnKeyGetState))(name) }
    }

    // --- engine memory manager (строки 212–215) ---

    /// C (строка 212): `MemAlloc(cb, filename, fileline)`.
    pub unsafe fn MemAlloc(cb: usize, filename: *const c_char, fileline: c_int) -> *mut c_void {
        unsafe { (eng_fn!(pfnMemAlloc))(cb, filename, fileline) }
    }

    /// C (строка 214): `MemFree(mem, filename, fileline)`.
    pub unsafe fn MemFree(mem: *mut c_void, filename: *const c_char, fileline: c_int) {
        unsafe { (eng_fn!(pfnMemFree))(mem, filename, fileline) }
    }

    // --- collect info from engine (строки 218–231) ---

    /// C (строка 218): `GetGameInfo(pgameinfo)`.
    pub unsafe fn GetGameInfo(pgameinfo: *mut GAMEINFO) -> c_int {
        unsafe { (eng_fn!(pfnGetGameInfo))(pgameinfo) }
    }

    /// C (строка 220): `GetGamesList(numGames)`.
    pub unsafe fn GetGamesList(numGames: *mut c_int) -> *mut *mut GAMEINFO {
        unsafe { (eng_fn!(pfnGetGamesList))(numGames) }
    }

    /// C (строка 222): `GetFilesList(pattern, numFiles, gamedironly)`.
    pub unsafe fn GetFilesList(pattern: *const c_char, numFiles: *mut c_int, gamedironly: c_int) -> *mut *mut c_char {
        unsafe { (eng_fn!(pfnGetFilesList))(pattern, numFiles, gamedironly) }
    }

    /// C (строка 224): `GetSaveComment(savename, comment)`.
    pub unsafe fn GetSaveComment(savename: *const c_char, comment: *mut c_char) -> c_int {
        unsafe { (eng_fn!(pfnGetSaveComment))(savename, comment) }
    }

    /// C (строка 226): `GetDemoComment(demoname, comment)`.
    pub unsafe fn GetDemoComment(demoname: *const c_char, comment: *mut c_char) -> c_int {
        unsafe { (eng_fn!(pfnGetDemoComment))(demoname, comment) }
    }

    /// C (строка 228): `CheckGameDll()` — false if hl.dll missed/invalid.
    pub unsafe fn CheckGameDll() -> c_int {
        unsafe { (eng_fn!(pfnCheckGameDll))() }
    }

    /// C (строка 230): `GetClipboardData()`.
    pub unsafe fn GetClipboardData() -> *mut c_char {
        unsafe { (eng_fn!(pfnGetClipboardData))() }
    }

    // --- engine launcher (строки 234–245) ---

    /// C (строка 234): `ShellExecute(name, args, closeEngine)`.
    pub unsafe fn ShellExecute(name: *const c_char, args: *const c_char, closeEngine: c_int) {
        unsafe { (eng_fn!(pfnShellExecute))(name, args, closeEngine) }
    }

    /// C (строка 236): `WriteServerConfig(name)`.
    pub unsafe fn WriteServerConfig(name: *const c_char) {
        unsafe { (eng_fn!(pfnWriteServerConfig))(name) }
    }

    /// C (строка 238): `ChangeInstance(newInstance, szFinalMessage)`.
    pub unsafe fn ChangeInstance(newInstance: *const c_char, szFinalMessage: *const c_char) {
        unsafe { (eng_fn!(pfnChangeInstance))(newInstance, szFinalMessage) }
    }

    /// C (строка 240): `PlayBackgroundTrack(introName, loopName)`.
    pub unsafe fn PlayBackgroundTrack(introName: *const c_char, loopName: *const c_char) {
        unsafe { (eng_fn!(pfnPlayBackgroundTrack))(introName, loopName) }
    }

    /// C (строка 242): `StopBackgroundTrack()` = `pfnPlayBackgroundTrack(NULL, NULL)`.
    pub unsafe fn StopBackgroundTrack() {
        unsafe { (eng_fn!(pfnPlayBackgroundTrack))(core::ptr::null(), core::ptr::null()) }
    }

    /// C (строка 244): `HostEndGame(szFinalMessage)`.
    pub unsafe fn HostEndGame(szFinalMessage: *const c_char) {
        unsafe { (eng_fn!(pfnHostEndGame))(szFinalMessage) }
    }

    // --- menu interface is freezed at version 0.75 (строки 249–279) ---

    /// C (строка 249): `RandomFloat(flLow, flHigh)`.
    pub unsafe fn RandomFloat(flLow: f32, flHigh: f32) -> f32 {
        unsafe { (eng_fn!(pfnRandomFloat))(flLow, flHigh) }
    }

    /// C (строка 251): `RandomLong(lLow, lHigh)` — обёртка принимает
    /// `int`, поле таблицы — `long` (касты в обе стороны, как в C++).
    pub unsafe fn RandomLong(lLow: c_int, lHigh: c_int) -> c_int {
        unsafe { (eng_fn!(pfnRandomLong))(lLow as c_long, lHigh as c_long) as c_int }
    }

    /// C (строка 254): `SetCursor(hCursor)`.
    pub unsafe fn SetCursor(hCursor: *mut c_void) {
        unsafe { (eng_fn!(pfnSetCursor))(hCursor) }
    }

    /// C (строка 256): `IsMapValid(filename)` — в C++ каст
    /// `(char*)filename` перед `pfnIsMapValid`; табличное поле
    /// принимает `const char *`, каст не нужен.
    pub unsafe fn IsMapValid(filename: *const c_char) -> c_int {
        unsafe { (eng_fn!(pfnIsMapValid))(filename) }
    }

    /// C (строка 258): `ProcessImage(texnum, gamma, topColor = -1, bottomColor = -1)`.
    pub unsafe fn ProcessImage(texnum: c_int, gamma: f32, topColor: c_int, bottomColor: c_int) {
        unsafe { (eng_fn!(pfnProcessImage))(texnum, gamma, topColor, bottomColor) }
    }

    /// C (строка 260): `CompareFileTime(filename1, filename2, iCompare)`.
    pub unsafe fn CompareFileTime(filename1: *mut c_char, filename2: *mut c_char, iCompare: *mut c_int) -> c_int {
        unsafe { (eng_fn!(pfnCompareFileTime))(filename1, filename2, iCompare) }
    }

    /// C (строка 262): `GetModeString(mode)`.
    pub unsafe fn GetModeString(mode: c_int) -> *const c_char {
        unsafe { (eng_fn!(pfnGetModeString))(mode) }
    }

    /// C (строки 264–271): `COM_SaveFile(filename, buffer, len)` —
    /// при `NEW_ENGINE_INTERFACE` зовёт `engfuncs.COM_SaveFile`, иначе
    /// `return false`. В локальной таблице (порт `menu_int.h`) такого
    /// поля нет — активная else-ветка: всегда `0`.
    pub unsafe fn COM_SaveFile(filename: *const c_char, buffer: *const c_void, len: c_int) -> c_int {
        let _ = (filename, buffer, len);
        0
    }

    /// C (строки 272–279): `DeleteFile(filename)` —
    /// при `NEW_ENGINE_INTERFACE` зовёт `engfuncs.COM_RemoveFile`, иначе
    /// `return false`. Поля в локальной таблице нет — else-ветка: `0`.
    pub unsafe fn DeleteFile(filename: *const c_char) -> c_int {
        let _ = filename;
        0
    }

    // --- text funcs (строки 283–292) ---

    /// C (строки 285–286, ветка FWGS): `EnableTextInput(enable)` —
    /// вызывает `textfuncs.pfnEnableTextInput`, только если поле не NULL
    /// (единственная обёртка с NULL-проверкой, как в оригинале).
    /// Ветка `XASH_DISABLE_FWGS_EXTENSIONS` (строка 288) — пустая.
    pub unsafe fn EnableTextInput(enable: c_int) {
        unsafe {
            if let Some(f) = (*core::ptr::addr_of!(textfuncs)).pfnEnableTextInput {
                f(enable);
            }
        }
    }

    /// C (строка 290): `UtfProcessChar(ch)`.
    /// Тело — `mainui/EngineCallback.cpp:81-85`: `Con_UtfProcessChar`
    /// (реализован здесь же — [`con_utf_process_char`], Utils.cpp:435).
    /// Табличное поле `textfuncs.pfnUtfProcessChar` не задействовано,
    /// как в оригинале.
    pub unsafe fn UtfProcessChar(ch: c_int) -> c_int {
        con_utf_process_char(ch)
    }

    /// C (строка 291): `UtfMoveLeft(str, pos)`.
    /// Тело — `mainui/EngineCallback.cpp:87-90`: `Con_UtfMoveLeft`.
    /// NB: в хедере параметр `const char *`, табличное поле —
    /// `char *` (`menu_int.h:171`).
    pub unsafe fn UtfMoveLeft(str_: *const c_char, pos: c_int) -> c_int {
        con_utf_move_left(str_, pos)
    }

    /// C (строка 292): `UtfMoveRight(str, pos, length)`.
    /// Тело — `mainui/EngineCallback.cpp:92-95`: `Con_UtfMoveRight`.
    pub unsafe fn UtfMoveRight(str_: *const c_char, pos: c_int, length: c_int) -> c_int {
        con_utf_move_right(str_, pos, length)
    }

    // --- макросы-аксессоры строк 303–307: #define X (*EngFuncs::engfuncs.FIELD) ---

    /// C (строка 303): `#define Host_Error (*EngFuncs::engfuncs.pfnHostError)` —
    /// в Rust акцессор поля (вариадик): `EngFuncs::Host_Error().expect(..)(fmt, ..)`.
    pub unsafe fn Host_Error() -> Option<unsafe extern "C" fn(*const c_char, ...)> {
        unsafe { (*core::ptr::addr_of!(engfuncs)).pfnHostError }
    }

    /// C (строка 304): `#define Con_DPrintf (*EngFuncs::engfuncs.Con_DPrintf)`.
    pub unsafe fn Con_DPrintf() -> Option<unsafe extern "C" fn(*const c_char, ...)> {
        unsafe { (*core::ptr::addr_of!(engfuncs)).Con_DPrintf }
    }

    /// C (строка 305): `#define Con_NPrintf (*EngFuncs::engfuncs.Con_NPrintf)`.
    pub unsafe fn Con_NPrintf() -> Option<unsafe extern "C" fn(c_int, *const c_char, ...)> {
        unsafe { (*core::ptr::addr_of!(engfuncs)).Con_NPrintf }
    }

    /// C (строка 306): `#define Con_NXPrintf (*EngFuncs::engfuncs.Con_NXPrintf)`.
    pub unsafe fn Con_NXPrintf() -> Option<unsafe extern "C" fn(*mut con_nprint_t, *const c_char, ...)> {
        unsafe { (*core::ptr::addr_of!(engfuncs)).Con_NXPrintf }
    }

    /// C (строка 307): `#define Con_Printf (*EngFuncs::engfuncs.Con_Printf)`.
    pub unsafe fn Con_Printf() -> Option<unsafe extern "C" fn(*const c_char, ...)> {
        unsafe { (*core::ptr::addr_of!(engfuncs)).Con_Printf }
    }
}

// =====================================================================
// Макрос CL_IsActive (строка 302)
// =====================================================================

/// C (строка 302): `#define CL_IsActive() (EngFuncs::ClientInGame() &&
/// !EngFuncs::GetCvarFloat("cl_background"))` — `!float` в C++ это
/// сравнение с нулём; здесь честный `bool`.
pub unsafe fn CL_IsActive() -> bool {
    unsafe {
        EngFuncs::ClientInGame() != 0
            && EngFuncs::GetCvarFloat(c"cl_background".as_ptr()) == 0.0
    }
}

// =====================================================================
// Built-in memory manager макросы (строки 296–300)
// NOTE: not recommended to use, because object destruction may be
// after engine halts (строка 297).
// =====================================================================

/// C (строка 298): `#define MALLOC(x) EngFuncs::MemAlloc(x, __FILE__, __LINE__)`.
#[macro_export]
macro_rules! MALLOC {
    ($x:expr) => {
        unsafe {
            $crate::EngFuncs::MemAlloc(
                $x,
                concat!(file!(), "\0").as_bytes().as_ptr() as *const core::ffi::c_char,
                line!() as core::ffi::c_int,
            )
        }
    };
}

/// C (строка 299): `#define CALLOC(x, y) EngFuncs::MemAlloc((x) * (y), __FILE__, __LINE__)`.
#[macro_export]
macro_rules! CALLOC {
    ($x:expr, $y:expr) => {
        unsafe {
            $crate::EngFuncs::MemAlloc(
                ($x) * ($y),
                concat!(file!(), "\0").as_bytes().as_ptr() as *const core::ffi::c_char,
                line!() as core::ffi::c_int,
            )
        }
    };
}

/// C (строка 300): `#define FREE(x) EngFuncs::MemFree(x, __FILE__, __LINE__)`.
#[macro_export]
macro_rules! FREE {
    ($x:expr) => {
        unsafe {
            $crate::EngFuncs::MemFree(
                $x,
                concat!(file!(), "\0").as_bytes().as_ptr() as *const core::ffi::c_char,
                line!() as core::ffi::c_int,
            )
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::ffi::c_void;
    use core::mem::{offset_of, size_of};

    // Fakes, установленные в таблицу на время dispatch-теста.
    static mut CAP_LOAD_RAW_NULL: bool = false;
    static mut CAP_LOAD_SIZE: c_long = -1;
    static mut CAP_LOAD_FLAGS: c_long = -1;
    static mut CAP_DRAW: (c_int, c_int, c_int, c_int) = (0, 0, 0, 0);
    static mut CAP_CVAR_FLOAT: f32 = 0.0;
    static mut CAP_ENABLE: c_int = -1;
    static mut CAP_MEM_CB: usize = 0;

    unsafe extern "C" fn fake_pic_load(_n: *const c_char, raw: *const byte, raw_size: c_long, flags: c_long) -> HIMAGE {
        unsafe {
            CAP_LOAD_RAW_NULL = raw.is_null();
            CAP_LOAD_SIZE = raw_size;
            CAP_LOAD_FLAGS = flags;
        }
        42
    }
    unsafe extern "C" fn fake_pic_width(_h: HIMAGE) -> c_int { 11 }
    unsafe extern "C" fn fake_pic_height(_h: HIMAGE) -> c_int { 22 }
    unsafe extern "C" fn fake_pic_draw(x: c_int, y: c_int, w: c_int, h: c_int, _p: *const wrect_t) {
        unsafe { CAP_DRAW = (x, y, w, h) }
    }
    unsafe extern "C" fn fake_client_in_game() -> c_int { 1 }
    unsafe extern "C" fn fake_get_cvar_float(_n: *const c_char) -> f32 {
        unsafe { CAP_CVAR_FLOAT }
    }
    unsafe extern "C" fn fake_random_float(lo: f32, hi: f32) -> f32 { lo + hi }
    unsafe extern "C" fn fake_enable_text_input(enable: c_int) {
        unsafe { CAP_ENABLE = enable }
    }
    unsafe extern "C" fn fake_mem_alloc(cb: usize, _f: *const c_char, _l: c_int) -> *mut c_void {
        unsafe { CAP_MEM_CB = cb }
        0x1234usize as *mut c_void
    }
    // EngineCallback-тесты: recording-бекенд EngFontManager.
    static mut CAP_LOG: u32 = 0;
    #[derive(Debug, Default)]
    struct RecFont {
        tall: c_int,
        size: (c_int, c_int),
        draw_ret: c_int,
        last_draw: Option<(c_int, c_int, c_int, c_int, c_int, u32, c_int, u32)>,
        tall_calls: u32,
    }
    impl EngFontManager for RecFont {
        fn get_font_tall(&mut self, _font: c_int) -> c_int {
            unsafe { CAP_LOG += 1 };
            self.tall_calls += 1;
            self.tall
        }
        fn get_text_size(&mut self, _font: c_int, _t: *const c_char, wide: *mut c_int, tall: *mut c_int) {
            unsafe {
                if !wide.is_null() { *wide = self.size.0 };
                if !tall.is_null() { *tall = self.size.1 };
            }
        }
        fn ui_draw_string(&mut self, font: c_int, x: c_int, y: c_int, w: c_int, h: c_int, _t: *const c_char, col: u32, char_h: c_int, justify: u32, _flags: u32) -> c_int {
            self.last_draw = Some((font, x, y, w, h, col, char_h, justify));
            self.draw_ret
        }
    }
    static mut CAP_PIC_SET: (c_int, c_int, c_int, c_int, c_int) = (0, 0, 0, 0, 0);
    static mut CAP_FILL: (c_int, c_int, c_int, c_int, c_int, c_int, c_int, c_int) = (0, 0, 0, 0, 0, 0, 0, 0);
    static mut CAP_LOGO_CALLS: u32 = 0;
    static mut CAP_CHAR: (c_int, c_int, c_int, c_int, c_int, c_int, c_int) = (0, 0, 0, 0, 0, 0, 0);
    unsafe extern "C" fn fake_pic_set(h: HIMAGE, r: c_int, g: c_int, b: c_int, a: c_int) { unsafe { CAP_PIC_SET = (h, r, g, b, a) } }
    unsafe extern "C" fn fake_fill(x: c_int, y: c_int, w: c_int, h: c_int, r: c_int, g: c_int, b: c_int, a: c_int) { unsafe { CAP_FILL = (x, y, w, h, r, g, b, a) } }
    unsafe extern "C" fn fake_draw_logo(_f: *const c_char, _x: f32, _y: f32, _w: f32, _h: f32) { unsafe { CAP_LOGO_CALLS += 1 } }
    unsafe extern "C" fn fake_draw_character(x: c_int, y: c_int, w: c_int, h: c_int, ch: c_int, col: c_int, hf: HIMAGE) { unsafe { CAP_CHAR = (x, y, w, h, ch, col, hf) } }

    #[test]
    fn table_layout_matches_menu_int() {
        // 81 поле ui_enginefuncs_t и 4 поля ui_textfuncs_t — все указатели.
        let ptr = size_of::<*const c_void>();
        assert_eq!(size_of::<ui_enginefuncs_t>(), 81 * ptr);
        assert_eq!(size_of::<ui_textfuncs_t>(), 4 * ptr);
        assert_eq!(offset_of!(ui_enginefuncs_t, pfnPIC_Load), 0);
        // Con_Printf: 11 image + FillRGBA + 5 cvar + 6 command = 23 поля до него.
        assert_eq!(offset_of!(ui_enginefuncs_t, Con_Printf), 23 * ptr);
        assert_eq!(offset_of!(ui_enginefuncs_t, pfnGetModeString), 80 * ptr);
        assert_eq!(offset_of!(ui_textfuncs_t, pfnUtfMoveRight), 3 * ptr);
        // Dedup-типы.
        assert_eq!(size_of::<wrect_t>(), 16);
        assert_eq!(size_of::<netadr_t>(), 20);
        assert_eq!(size_of::<Point>(), 8);
        assert_eq!(size_of::<Size>(), 8);
        assert!(REF_MENU_PARAMS_IS_REF_PARAMS);
    }

    #[test]
    fn dispatch_through_installed_fakes() {
        // Один тест на все мутации глобалок: cargo test может гонять
        // тесты параллельно, а таблицы — глобальное состояние (как в C++).
        unsafe {
            // Zero-init: поля NULL до установки движком.
            assert!((*core::ptr::addr_of!(engfuncs)).pfnPIC_Load.is_none());
            *core::ptr::addr_of_mut!(engfuncs.pfnPIC_Load) = Some(fake_pic_load);
            *core::ptr::addr_of_mut!(engfuncs.pfnPIC_Width) = Some(fake_pic_width);
            *core::ptr::addr_of_mut!(engfuncs.pfnPIC_Height) = Some(fake_pic_height);
            *core::ptr::addr_of_mut!(engfuncs.pfnPIC_Draw) = Some(fake_pic_draw);
            *core::ptr::addr_of_mut!(engfuncs.pfnClientInGame) = Some(fake_client_in_game);
            *core::ptr::addr_of_mut!(engfuncs.pfnGetCvarFloat) = Some(fake_get_cvar_float);
            *core::ptr::addr_of_mut!(engfuncs.pfnRandomFloat) = Some(fake_random_float);
            *core::ptr::addr_of_mut!(engfuncs.pfnMemAlloc) = Some(fake_mem_alloc);

            // PIC_Load_flags (перегрузка, строка 39): raw=NULL, size=0.
            let h = EngFuncs::PIC_Load_flags(c"pic".as_ptr(), 7);
            assert_eq!(h, 42);
            assert!(CAP_LOAD_RAW_NULL);
            assert_eq!(CAP_LOAD_SIZE, 0);
            assert_eq!(CAP_LOAD_FLAGS, 7);

            // PIC_Size (строка 47) через Width/Height-обёртки.
            assert_eq!(EngFuncs::PIC_Size(h), Size::new(11, 22));

            // PIC_Draw_point (строка 78) -> xy-перегрузка -> (-1, -1).
            EngFuncs::PIC_Draw_point(Point::new(3, 4), core::ptr::null());
            assert_eq!(CAP_DRAW, (3, 4, -1, -1));

            // RandomFloat (строка 249).
            assert_eq!(EngFuncs::RandomFloat(1.5, 2.25), 3.75);

            // CL_IsActive (строка 302): in-game && cl_background == 0.
            CAP_CVAR_FLOAT = 0.0;
            assert!(CL_IsActive());
            CAP_CVAR_FLOAT = 2.5;
            assert!(!CL_IsActive());

            // EnableTextInput при NULL-поле — no-op, без panic (строка 286);
            // после установки fake — вызов с переданным значением.
            EngFuncs::EnableTextInput(1);
            assert_eq!(CAP_ENABLE, -1);
            *core::ptr::addr_of_mut!(textfuncs.pfnEnableTextInput) = Some(fake_enable_text_input);
            EngFuncs::EnableTextInput(1);
            assert_eq!(CAP_ENABLE, 1);
            *core::ptr::addr_of_mut!(textfuncs.pfnEnableTextInput) = None;

            // MALLOC! (строка 298): MemAlloc с __FILE__/__LINE__.
            let p = crate::MALLOC!(32usize);
            assert_eq!(p as usize, 0x1234);
            assert_eq!(CAP_MEM_CB, 32);

            // COM_SaveFile/DeleteFile: else-ветка всегда false (строки 264–279).
            assert_eq!(EngFuncs::COM_SaveFile(c"x".as_ptr(), core::ptr::null(), 3), 0);
            assert_eq!(EngFuncs::DeleteFile(c"x".as_ptr()), 0);

            // Восстановить NULL-ы (порядок тестов не важен).
            *core::ptr::addr_of_mut!(engfuncs.pfnPIC_Load) = None;
            *core::ptr::addr_of_mut!(engfuncs.pfnPIC_Width) = None;
            *core::ptr::addr_of_mut!(engfuncs.pfnPIC_Height) = None;
            *core::ptr::addr_of_mut!(engfuncs.pfnPIC_Draw) = None;
            *core::ptr::addr_of_mut!(engfuncs.pfnClientInGame) = None;
            *core::ptr::addr_of_mut!(engfuncs.pfnGetCvarFloat) = None;
            *core::ptr::addr_of_mut!(engfuncs.pfnRandomFloat) = None;
            *core::ptr::addr_of_mut!(engfuncs.pfnMemAlloc) = None;
        }
    }

    #[test]
    fn engine_callback_bodies_alpha_color_font_utf() {
        // Один тест: все мутации ENG_*-глобалок (параллельные тесты их не трогают).
        unsafe {
            // Чистые хелперы.
            assert_eq!(pack_rgba_cb(255, 128, 0, 255), 0xFFFF_8000);
            assert_eq!(scale_alpha_cb(200, false, 0.5), 200);
            assert_eq!(scale_alpha_cb(201, true, 0.5), 100); // trunc, C++ int*=float

            // Таблица + состояние.
            *core::ptr::addr_of_mut!(engfuncs.pfnPIC_Set) = Some(fake_pic_set);
            *core::ptr::addr_of_mut!(engfuncs.pfnFillRGBA) = Some(fake_fill);
            *core::ptr::addr_of_mut!(engfuncs.pfnDrawLogo) = Some(fake_draw_logo);
            *core::ptr::addr_of_mut!(engfuncs.pfnDrawCharacter) = Some(fake_draw_character);
            *core::ptr::addr_of_mut!(ENG_CALLBACK_UI) = EngCallbackUiState {
                enable_alpha_factor: false, alpha_factor: 0.5,
                h_console_font: 7, screen_width: 800.0, screen_height: 600.0,
            };
            *core::ptr::addr_of_mut!(ENG_TEXT_COLOR) = 0;

            // PIC_Set/FillRGBA: без фактора — альфа как есть.
            EngFuncs::PIC_Set(3, 10, 20, 30, 200);
            assert_eq!(CAP_PIC_SET, (3, 10, 20, 30, 200));
            EngFuncs::FillRGBA(1, 2, 3, 4, 10, 20, 30, 200);
            assert_eq!(CAP_FILL, (1, 2, 3, 4, 10, 20, 30, 200));
            // С фактором 0.5.
            (*core::ptr::addr_of_mut!(ENG_CALLBACK_UI)).enable_alpha_factor = true;
            EngFuncs::PIC_Set(3, 10, 20, 30, 201);
            assert_eq!(CAP_PIC_SET.4, 100);
            EngFuncs::FillRGBA(1, 2, 3, 4, 10, 20, 30, 200);
            assert_eq!(CAP_FILL.7, 100);
            // DrawLogo подавлен при включённом факторе.
            EngFuncs::DrawLogo(c"logo.avi".as_ptr(), 0.0, 0.0, 1.0, 1.0);
            assert_eq!(CAP_LOGO_CALLS, 0);
            (*core::ptr::addr_of_mut!(ENG_CALLBACK_UI)).enable_alpha_factor = false;
            EngFuncs::DrawLogo(c"logo.avi".as_ptr(), 0.0, 0.0, 1.0, 1.0);
            assert_eq!(CAP_LOGO_CALLS, 1);
            // DrawCharacter: прямой форвард, альфа не трогается.
            EngFuncs::DrawCharacter(1, 2, 3, 4, 65, 0x11223344, 9);
            assert_eq!(CAP_CHAR, (1, 2, 3, 4, 65, 0x11223344, 9));

            // Без бекенда шрифтов: 0 и (0,0), без panic.
            assert_eq!(EngFuncs::DrawConsoleString(10, 20, c"hi".as_ptr()), 0);
            assert_eq!(EngFuncs::ConsoleCharacterHeight(), 0);
            let (mut len, mut hgt) = (-9, -9);
            EngFuncs::ConsoleStringLen(c"abc".as_ptr(), &mut len, &mut hgt);
            assert_eq!((len, hgt), (0, 0));

            // С recording-бекендом.
            let mut rec = RecFont { tall: 13, size: (123, 13), draw_ret: 42, ..Default::default() };
            set_eng_font_manager(&mut rec as *mut RecFont as *mut dyn EngFontManager);
            EngFuncs::DrawSetTextColor(10, 20, 30, 40);
            assert_eq!(*core::ptr::addr_of!(ENG_TEXT_COLOR), pack_rgba_cb(10, 20, 30, 40));
            let n = EngFuncs::DrawConsoleString(10, 20, c"hello".as_ptr());
            assert_eq!(n, 42);
            assert_eq!(rec.last_draw, Some((7, 10, 20, 790, 580, pack_rgba_cb(10, 20, 30, 40), 13, 5)));
            EngFuncs::ConsoleStringLen(c"abc".as_ptr(), &mut len, &mut hgt);
            assert_eq!((len, hgt), (123, 13));
            assert_eq!(EngFuncs::ConsoleCharacterHeight(), 13);
            clear_eng_font_manager();

            // UTF: Con_UtfProcessChar/MoveLeft/MoveRight (Utils.cpp).
            con_utf_reset();
            assert_eq!(EngFuncs::UtfProcessChar(0xD0), 0);
            assert_eq!(EngFuncs::UtfProcessChar(0xB1), 0x0431);
            assert_eq!(EngFuncs::UtfProcessChar(65), 65);
            assert_eq!(EngFuncs::UtfProcessChar(0), 0);
            let s = c"a\u{431}\u{432}";
            assert_eq!(EngFuncs::UtfMoveLeft(s.as_ptr(), 3), 1);
            assert_eq!(EngFuncs::UtfMoveRight(s.as_ptr(), 1, 5), 3);
            assert_eq!(EngFuncs::UtfMoveRight(s.as_ptr(), 5, 5), 6); // хвост pos+1

            // Откат.
            *core::ptr::addr_of_mut!(engfuncs.pfnPIC_Set) = None;
            *core::ptr::addr_of_mut!(engfuncs.pfnFillRGBA) = None;
            *core::ptr::addr_of_mut!(engfuncs.pfnDrawLogo) = None;
            *core::ptr::addr_of_mut!(engfuncs.pfnDrawCharacter) = None;
            *core::ptr::addr_of_mut!(ENG_CALLBACK_UI) = EngCallbackUiState::default();
            *core::ptr::addr_of_mut!(ENG_TEXT_COLOR) = 0;
            con_utf_reset();
        }
    }
}
