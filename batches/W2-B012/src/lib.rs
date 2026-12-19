//! Порт `xash3d/engine/vgui_api.h` (215 строк) — интерфейс vgui_support.
//!
//! Соответствие C → Rust:
//! - `vec2_t`/`vec_t`/`byte`/`qboolean` из `xash3d_types.h` — локальные
//!   типы, помеченные `integrator: dedup` (см. NEEDS в SUMMARY.md);
//! - C-enum → `#[repr(C)]` enum с точными именами вариантов и значениями
//!   (размер 4 байта = C `int` на целевой платформе);
//! - структуры → `#[repr(C)]` struct с сохранёнными именами полей (C-имена
//!   в PascalCase сохранены, `non_snake_case` разрешён на уровне крейта);
//! - каждый function-pointer → `Option<unsafe extern "C" fn(...)>`
//!   (в C nullable-указатель; `Option` сохраняет размер указателя
//!   и делает отсутствие колбэка явным `None`).
//!
//! # SAFETY
//! Все поля-колбэки `vguiapi_t` — `unsafe extern "C" fn`. Вызывающий обязан:
//! - проверять `Some(...)` перед вызовом (в C — non-null проверка);
//! - `*mut c_int` (C `int*`, не `const`) — валидный, выровненный, живой
//!   на время вызова; `*const c_char`/`*const byte`/`*const vpoint_t` —
//!   валидные на время вызова;
//! - `EngineMalloc` возвращает C-участок памяти: освобождением владеет
//!   C-сторона (в заголовке free-колбэка нет);
//! - вызываемая сторона обязана соблюдать C ABI.
//!
//! Include guard `VGUI_API_H` не перенесён.

#![allow(non_camel_case_types, non_snake_case, non_upper_case_globals)]

use std::os::raw::{c_char, c_int, c_void};

// ---- dep-типы из `xash3d_types.h` (integrator: dedup) ----

/// integrator: dedup — C: `typedef unsigned char byte;`
pub type byte = u8;
/// integrator: dedup — C: `typedef float vec_t;`
pub type vec_t = f32;
/// integrator: dedup — C: `typedef vec_t vec2_t[2];`
pub type vec2_t = [vec_t; 2];

/// integrator: dedup — C: `typedef enum { false, true } qboolean;`
/// (не-C++ ветка; `#[repr(C)]`, размер 4 байта как C enum/int).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum qboolean {
    /// C: `false`
    #[default]
    False = 0,
    /// C: `true`
    True = 1,
}

/// integrator: dedup — C: `false` (вариант `qboolean`).
pub const FALSE: qboolean = qboolean::False;
/// integrator: dedup — C: `true` (вариант `qboolean`).
pub const TRUE: qboolean = qboolean::True;

// ---- vpoint_t ----

/// C: `typedef struct { vec2_t point; vec2_t coord; } vpoint_t;`
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct vpoint_t {
    pub point: vec2_t,
    pub coord: vec2_t,
}

// ---- C-Style VGUI enums ----

/// C: `enum VGUI_MouseCode`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum VGUI_MouseCode {
    /// C: `MOUSE_LEFT=0`
    #[default]
    MOUSE_LEFT = 0,
    /// C: `MOUSE_RIGHT`
    MOUSE_RIGHT,
    /// C: `MOUSE_MIDDLE`
    MOUSE_MIDDLE,
    /// C: `MOUSE_LAST`
    MOUSE_LAST,
}

/// C: `enum VGUI_KeyCode`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum VGUI_KeyCode {
    /// C: `KEY_0=0`
    #[default]
    KEY_0 = 0,
    /// C: `KEY_1`
    KEY_1,
    /// C: `KEY_2`
    KEY_2,
    /// C: `KEY_3`
    KEY_3,
    /// C: `KEY_4`
    KEY_4,
    /// C: `KEY_5`
    KEY_5,
    /// C: `KEY_6`
    KEY_6,
    /// C: `KEY_7`
    KEY_7,
    /// C: `KEY_8`
    KEY_8,
    /// C: `KEY_9`
    KEY_9,
    /// C: `KEY_A`
    KEY_A,
    /// C: `KEY_B`
    KEY_B,
    /// C: `KEY_C`
    KEY_C,
    /// C: `KEY_D`
    KEY_D,
    /// C: `KEY_E`
    KEY_E,
    /// C: `KEY_F`
    KEY_F,
    /// C: `KEY_G`
    KEY_G,
    /// C: `KEY_H`
    KEY_H,
    /// C: `KEY_I`
    KEY_I,
    /// C: `KEY_J`
    KEY_J,
    /// C: `KEY_K`
    KEY_K,
    /// C: `KEY_L`
    KEY_L,
    /// C: `KEY_M`
    KEY_M,
    /// C: `KEY_N`
    KEY_N,
    /// C: `KEY_O`
    KEY_O,
    /// C: `KEY_P`
    KEY_P,
    /// C: `KEY_Q`
    KEY_Q,
    /// C: `KEY_R`
    KEY_R,
    /// C: `KEY_S`
    KEY_S,
    /// C: `KEY_T`
    KEY_T,
    /// C: `KEY_U`
    KEY_U,
    /// C: `KEY_V`
    KEY_V,
    /// C: `KEY_W`
    KEY_W,
    /// C: `KEY_X`
    KEY_X,
    /// C: `KEY_Y`
    KEY_Y,
    /// C: `KEY_Z`
    KEY_Z,
    /// C: `KEY_PAD_0`
    KEY_PAD_0,
    /// C: `KEY_PAD_1`
    KEY_PAD_1,
    /// C: `KEY_PAD_2`
    KEY_PAD_2,
    /// C: `KEY_PAD_3`
    KEY_PAD_3,
    /// C: `KEY_PAD_4`
    KEY_PAD_4,
    /// C: `KEY_PAD_5`
    KEY_PAD_5,
    /// C: `KEY_PAD_6`
    KEY_PAD_6,
    /// C: `KEY_PAD_7`
    KEY_PAD_7,
    /// C: `KEY_PAD_8`
    KEY_PAD_8,
    /// C: `KEY_PAD_9`
    KEY_PAD_9,
    /// C: `KEY_PAD_DIVIDE`
    KEY_PAD_DIVIDE,
    /// C: `KEY_PAD_MULTIPLY`
    KEY_PAD_MULTIPLY,
    /// C: `KEY_PAD_MINUS`
    KEY_PAD_MINUS,
    /// C: `KEY_PAD_PLUS`
    KEY_PAD_PLUS,
    /// C: `KEY_PAD_ENTER`
    KEY_PAD_ENTER,
    /// C: `KEY_PAD_DECIMAL`
    KEY_PAD_DECIMAL,
    /// C: `KEY_LBRACKET`
    KEY_LBRACKET,
    /// C: `KEY_RBRACKET`
    KEY_RBRACKET,
    /// C: `KEY_SEMICOLON`
    KEY_SEMICOLON,
    /// C: `KEY_APOSTROPHE`
    KEY_APOSTROPHE,
    /// C: `KEY_BACKQUOTE`
    KEY_BACKQUOTE,
    /// C: `KEY_COMMA`
    KEY_COMMA,
    /// C: `KEY_PERIOD`
    KEY_PERIOD,
    /// C: `KEY_SLASH`
    KEY_SLASH,
    /// C: `KEY_BACKSLASH`
    KEY_BACKSLASH,
    /// C: `KEY_MINUS`
    KEY_MINUS,
    /// C: `KEY_EQUAL`
    KEY_EQUAL,
    /// C: `KEY_ENTER`
    KEY_ENTER,
    /// C: `KEY_SPACE`
    KEY_SPACE,
    /// C: `KEY_BACKSPACE`
    KEY_BACKSPACE,
    /// C: `KEY_TAB`
    KEY_TAB,
    /// C: `KEY_CAPSLOCK`
    KEY_CAPSLOCK,
    /// C: `KEY_NUMLOCK`
    KEY_NUMLOCK,
    /// C: `KEY_ESCAPE`
    KEY_ESCAPE,
    /// C: `KEY_SCROLLLOCK`
    KEY_SCROLLLOCK,
    /// C: `KEY_INSERT`
    KEY_INSERT,
    /// C: `KEY_DELETE`
    KEY_DELETE,
    /// C: `KEY_HOME`
    KEY_HOME,
    /// C: `KEY_END`
    KEY_END,
    /// C: `KEY_PAGEUP`
    KEY_PAGEUP,
    /// C: `KEY_PAGEDOWN`
    KEY_PAGEDOWN,
    /// C: `KEY_BREAK`
    KEY_BREAK,
    /// C: `KEY_LSHIFT`
    KEY_LSHIFT,
    /// C: `KEY_RSHIFT`
    KEY_RSHIFT,
    /// C: `KEY_LALT`
    KEY_LALT,
    /// C: `KEY_RALT`
    KEY_RALT,
    /// C: `KEY_LCONTROL`
    KEY_LCONTROL,
    /// C: `KEY_RCONTROL`
    KEY_RCONTROL,
    /// C: `KEY_LWIN`
    KEY_LWIN,
    /// C: `KEY_RWIN`
    KEY_RWIN,
    /// C: `KEY_APP`
    KEY_APP,
    /// C: `KEY_UP`
    KEY_UP,
    /// C: `KEY_LEFT`
    KEY_LEFT,
    /// C: `KEY_DOWN`
    KEY_DOWN,
    /// C: `KEY_RIGHT`
    KEY_RIGHT,
    /// C: `KEY_F1`
    KEY_F1,
    /// C: `KEY_F2`
    KEY_F2,
    /// C: `KEY_F3`
    KEY_F3,
    /// C: `KEY_F4`
    KEY_F4,
    /// C: `KEY_F5`
    KEY_F5,
    /// C: `KEY_F6`
    KEY_F6,
    /// C: `KEY_F7`
    KEY_F7,
    /// C: `KEY_F8`
    KEY_F8,
    /// C: `KEY_F9`
    KEY_F9,
    /// C: `KEY_F10`
    KEY_F10,
    /// C: `KEY_F11`
    KEY_F11,
    /// C: `KEY_F12`
    KEY_F12,
    /// C: `KEY_LAST`
    KEY_LAST,
}

/// C: `enum VGUI_KeyAction`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum VGUI_KeyAction {
    /// C: `KA_TYPED=0`
    #[default]
    KA_TYPED = 0,
    /// C: `KA_PRESSED`
    KA_PRESSED,
    /// C: `KA_RELEASED`
    KA_RELEASED,
}

/// C: `enum VGUI_MouseAction`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum VGUI_MouseAction {
    /// C: `MA_PRESSED=0`
    #[default]
    MA_PRESSED = 0,
    /// C: `MA_RELEASED`
    MA_RELEASED,
    /// C: `MA_DOUBLE`
    MA_DOUBLE,
    /// C: `MA_WHEEL`
    MA_WHEEL,
}

/// C: `enum VGUI_DefaultCursor`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum VGUI_DefaultCursor {
    /// C: `dc_user`
    #[default]
    dc_user = 0,
    /// C: `dc_none`
    dc_none,
    /// C: `dc_arrow`
    dc_arrow,
    /// C: `dc_ibeam`
    dc_ibeam,
    /// C: `dc_hourglass`
    dc_hourglass,
    /// C: `dc_crosshair`
    dc_crosshair,
    /// C: `dc_up`
    dc_up,
    /// C: `dc_sizenwse`
    dc_sizenwse,
    /// C: `dc_sizenesw`
    dc_sizenesw,
    /// C: `dc_sizewe`
    dc_sizewe,
    /// C: `dc_sizens`
    dc_sizens,
    /// C: `dc_sizeall`
    dc_sizeall,
    /// C: `dc_no`
    dc_no,
    /// C: `dc_hand`
    dc_hand,
    /// C: `dc_last`
    dc_last,
}

// ---- vguiapi_t ----

/// C: `typedef struct vguiapi_s { ... } vguiapi_t;`
///
/// Порядок, типы и const-ность полей сохранены точно как в C:
/// 1 поле `initialized: qboolean` + 27 function-pointer полей.
/// Маппинг: `int→c_int`, `int*→*mut c_int`, `const char*→*const c_char`,
/// `const byte*→*const byte`, `const vpoint_t*→*const vpoint_t`,
/// `size_t→usize`, `void*→*mut c_void`.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct vguiapi_t {
    pub initialized: qboolean,
    pub DrawInit: Option<unsafe extern "C" fn()>,
    pub DrawShutdown: Option<unsafe extern "C" fn()>,
    pub SetupDrawingText: Option<unsafe extern "C" fn(*mut c_int)>,
    pub SetupDrawingRect: Option<unsafe extern "C" fn(*mut c_int)>,
    pub SetupDrawingImage: Option<unsafe extern "C" fn(*mut c_int)>,
    pub BindTexture: Option<unsafe extern "C" fn(c_int)>,
    pub EnableTexture: Option<unsafe extern "C" fn(qboolean)>,
    pub CreateTexture: Option<unsafe extern "C" fn(c_int, c_int, c_int)>,
    pub UploadTexture: Option<unsafe extern "C" fn(c_int, *const c_char, c_int, c_int)>,
    pub UploadTextureBlock:
        Option<unsafe extern "C" fn(c_int, c_int, c_int, *const byte, c_int, c_int)>,
    pub DrawQuad: Option<unsafe extern "C" fn(*const vpoint_t, *const vpoint_t)>,
    pub GetTextureSizes: Option<unsafe extern "C" fn(*mut c_int, *mut c_int)>,
    pub GenerateTexture: Option<unsafe extern "C" fn() -> c_int>,
    /// C: `void *(*EngineMalloc)( size_t size );` — `size_t` → `usize`.
    pub EngineMalloc: Option<unsafe extern "C" fn(usize) -> *mut c_void>,
    pub CursorSelect: Option<unsafe extern "C" fn(VGUI_DefaultCursor)>,
    pub GetColor: Option<unsafe extern "C" fn(c_int, c_int) -> byte>,
    pub IsInGame: Option<unsafe extern "C" fn() -> qboolean>,
    pub SetVisible: Option<unsafe extern "C" fn(qboolean)>,
    pub GetCursorPos: Option<unsafe extern "C" fn(*mut c_int, *mut c_int)>,
    pub ProcessUtfChar: Option<unsafe extern "C" fn(c_int) -> c_int>,
    pub Startup: Option<unsafe extern "C" fn(c_int, c_int)>,
    pub Shutdown: Option<unsafe extern "C" fn()>,
    /// C: `void *(*GetPanel)( void );`
    pub GetPanel: Option<unsafe extern "C" fn() -> *mut c_void>,
    pub Paint: Option<unsafe extern "C" fn()>,
    pub Mouse: Option<unsafe extern "C" fn(VGUI_MouseAction, c_int)>,
    pub Key: Option<unsafe extern "C" fn(VGUI_KeyAction, VGUI_KeyCode)>,
    pub MouseMove: Option<unsafe extern "C" fn(c_int, c_int)>,
}

/// C: `struct vguiapi_s` — имя C-тега структуры (alias).
pub type vguiapi_s = vguiapi_t;
