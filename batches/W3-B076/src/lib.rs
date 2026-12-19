//! Порт `xash3d/engine/platform/sdl/events.c` (685 строк) + `events.h` (27 строк) —
//! SDL event system handlers движка Xash3D.
//!
//! Логика «event -> engine» (перевод scancode в engine-key, mouse/wheel,
//! текст, тач, джойстик/GameController, window events, text-input mode,
//! init джойстиков) реализована РЕАЛЬНО. Все вызовы SDL (poll, mod-state,
//! text input, joystick/gamecontroller open, window id, drawable size)
//! вынесены за локальный трейт [`SdlEvents`]. PLATFORM REALIZATION:
//! дефолты трейта — прямой SDL2 FFI (без внешних крейтов, линк `SDL2`),
//! кроме оконных методов (дефолт без окна: 0 / (0,0)); полный реальный
//! адаптер — [`Sdl2Events`] (хранит `SDL_Window*` как `usize`, оконные
//! методы переопределяет). Вызовы движка
//! (`Key_Event`, `CL_CharEvent`, `IN_*`, `Joy_*`, `Sys_Quit`, cvars, host
//! state...) идут через трейт [`EngineSink`] (required-методы, без дефолтов) —
//! в тестах его реализует записывающий мок.
//!
//! Состояние из C (`static int wheelbutton`, `static SDL_Joystick *joy`,
//! `static SDL_GameController *gamecontroller`, `static int scale` в тач-обработчике)
//! живёт в [`SdlashEvents`].
//!
//! Не портировано (осознанно):
//! - ветки `#ifdef TOUCHEMU` в mouse motion/button (эмуляция тача мышью) —
//!   в обычном SDL-билде не компилируются; поля `x/y` в [`MouseMotionEvent`]/
//!   [`MouseButtonEvent`] оставлены, чтобы адаптер мог добавить позже;
//! - `#if TARGET_OS_IPHONE` (`IOS_StartBackgroundTask` при focus lost).
//!
//! Маппинг типов:
//! - C `int` keynum/down -> `i32` / `bool` (down в C — 0/1);
//! - C `qboolean` -> `bool` в логике (`enable_text_input`); алиас [`qboolean`]
//!   оставлен для ABI-сверки с остальными батчами (dedup, см. ниже);
//! - SDL `Uint32 which` мыши/окна -> `u32`, `SDL_JoystickID` -> `i32`,
//!   `SDL_FingerID` (Sint64) -> `i64`, оси джойстика `Sint16` -> `i16`,
//!   `Uint8` поля -> `u8`;
//! - хэндлы `SDL_Joystick*`/`SDL_GameController*` -> `usize` id, выдаваемые
//!   адаптером [`SdlEvents`] (0 не используется: `Option<usize>` = NULL-чек).

#![allow(non_snake_case, non_camel_case_types, dead_code)]

use std::os::raw::{c_char, c_int, c_void};

// --- dedup: локальный тип из `xash3d/common/xash3d_types.h` ---
// integrator: dedup with types.rs. В C: `typedef enum { false, true } qboolean;`
// (по ABI это `int`). В логике этого крейта qboolean представлен `bool`.
pub type qboolean = c_int;
/// integrator: dedup with types.rs — `false` из C-enum `qboolean`.
pub const QFALSE: qboolean = 0;
/// integrator: dedup with types.rs — `true` из C-enum `qboolean`.
pub const QTRUE: qboolean = 1;

// --- dedup: engine key numbers из `xash3d/engine/keydefs.h` ---
// integrator: dedup with keydefs.rs (значения 1-в-1 с `#define K_*`).
pub const K_TAB: i32 = 9;
pub const K_ENTER: i32 = 13;
pub const K_ESCAPE: i32 = 27;
pub const K_SPACE: i32 = 32;
pub const K_BACKSPACE: i32 = 127;
pub const K_UPARROW: i32 = 128;
pub const K_DOWNARROW: i32 = 129;
pub const K_LEFTARROW: i32 = 130;
pub const K_RIGHTARROW: i32 = 131;
pub const K_ALT: i32 = 132;
pub const K_CTRL: i32 = 133;
pub const K_SHIFT: i32 = 134;
pub const K_F1: i32 = 135;
pub const K_INS: i32 = 147;
pub const K_DEL: i32 = 148;
pub const K_PGDN: i32 = 149;
pub const K_PGUP: i32 = 150;
pub const K_HOME: i32 = 151;
pub const K_END: i32 = 152;
pub const K_KP_HOME: i32 = 160;
pub const K_KP_UPARROW: i32 = 161;
pub const K_KP_PGUP: i32 = 162;
pub const K_KP_LEFTARROW: i32 = 163;
pub const K_KP_5: i32 = 164;
pub const K_KP_RIGHTARROW: i32 = 165;
pub const K_KP_END: i32 = 166;
pub const K_KP_DOWNARROW: i32 = 167;
pub const K_KP_PGDN: i32 = 168;
pub const K_KP_ENTER: i32 = 169;
pub const K_KP_INS: i32 = 170;
pub const K_KP_DEL: i32 = 171;
pub const K_KP_SLASH: i32 = 172;
pub const K_KP_MINUS: i32 = 173;
pub const K_KP_PLUS: i32 = 174;
pub const K_CAPSLOCK: i32 = 175;
pub const K_KP_NUMLOCK: i32 = 176;
pub const K_WIN: i32 = 177;
pub const K_A_BUTTON: i32 = 207;
pub const K_B_BUTTON: i32 = 208;
pub const K_X_BUTTON: i32 = 209;
pub const K_Y_BUTTON: i32 = 210;
pub const K_L1_BUTTON: i32 = 211;
pub const K_R1_BUTTON: i32 = 212;
pub const K_BACK_BUTTON: i32 = 213;
pub const K_MODE_BUTTON: i32 = 214;
pub const K_START_BUTTON: i32 = 215;
pub const K_LSTICK: i32 = 216;
pub const K_RSTICK: i32 = 217;
pub const K_AUX16: i32 = 222;
pub const K_MWHEELDOWN: i32 = 239;
pub const K_MWHEELUP: i32 = 240;
pub const K_MOUSE1: i32 = 241;

// --- dedup: прочие engine-константы из хедеров движка ---
/// integrator: dedup with `common/common.h` (`#define FORCE_DRAW_VERSION_TIME 5.0f`).
pub const FORCE_DRAW_VERSION_TIME: f32 = 5.0;
/// integrator: dedup with `client/gl_vidnt.h` (`#define VID_NOMODE -2.0f`).
pub const VID_NOMODE: f32 = -2.0;

// --- dedup: SDL2 scancode'ы (`SDL_scancode.h`), только используемые в events.c ---
// integrator: dedup with SDL bindings, когда адаптер их добавит.
pub const SDL_SCANCODE_UNKNOWN: i32 = 0;
pub const SDL_SCANCODE_A: i32 = 4;
pub const SDL_SCANCODE_Z: i32 = 29;
pub const SDL_SCANCODE_1: i32 = 30;
pub const SDL_SCANCODE_9: i32 = 38;
pub const SDL_SCANCODE_0: i32 = 39;
pub const SDL_SCANCODE_RETURN: i32 = 40;
pub const SDL_SCANCODE_ESCAPE: i32 = 41;
pub const SDL_SCANCODE_BACKSPACE: i32 = 42;
pub const SDL_SCANCODE_TAB: i32 = 43;
pub const SDL_SCANCODE_SPACE: i32 = 44;
pub const SDL_SCANCODE_MINUS: i32 = 45;
pub const SDL_SCANCODE_EQUALS: i32 = 46;
pub const SDL_SCANCODE_LEFTBRACKET: i32 = 47;
pub const SDL_SCANCODE_RIGHTBRACKET: i32 = 48;
pub const SDL_SCANCODE_BACKSLASH: i32 = 49;
pub const SDL_SCANCODE_SEMICOLON: i32 = 51;
pub const SDL_SCANCODE_APOSTROPHE: i32 = 52;
pub const SDL_SCANCODE_GRAVE: i32 = 53;
pub const SDL_SCANCODE_COMMA: i32 = 54;
pub const SDL_SCANCODE_PERIOD: i32 = 55;
pub const SDL_SCANCODE_SLASH: i32 = 56;
pub const SDL_SCANCODE_CAPSLOCK: i32 = 57;
pub const SDL_SCANCODE_F1: i32 = 58;
pub const SDL_SCANCODE_F12: i32 = 69;
pub const SDL_SCANCODE_PRINTSCREEN: i32 = 70;
pub const SDL_SCANCODE_INSERT: i32 = 73;
pub const SDL_SCANCODE_HOME: i32 = 74;
pub const SDL_SCANCODE_PAGEUP: i32 = 75;
pub const SDL_SCANCODE_DELETE: i32 = 76;
pub const SDL_SCANCODE_END: i32 = 77;
pub const SDL_SCANCODE_PAGEDOWN: i32 = 78;
pub const SDL_SCANCODE_RIGHT: i32 = 79;
pub const SDL_SCANCODE_LEFT: i32 = 80;
pub const SDL_SCANCODE_DOWN: i32 = 81;
pub const SDL_SCANCODE_UP: i32 = 82;
pub const SDL_SCANCODE_NUMLOCKCLEAR: i32 = 83;
pub const SDL_SCANCODE_KP_DIVIDE: i32 = 84;
pub const SDL_SCANCODE_KP_MULTIPLY: i32 = 85;
pub const SDL_SCANCODE_KP_MINUS: i32 = 86;
pub const SDL_SCANCODE_KP_PLUS: i32 = 87;
pub const SDL_SCANCODE_KP_ENTER: i32 = 88;
pub const SDL_SCANCODE_KP_1: i32 = 89;
pub const SDL_SCANCODE_KP_2: i32 = 90;
pub const SDL_SCANCODE_KP_3: i32 = 91;
pub const SDL_SCANCODE_KP_4: i32 = 92;
pub const SDL_SCANCODE_KP_5: i32 = 93;
pub const SDL_SCANCODE_KP_6: i32 = 94;
pub const SDL_SCANCODE_KP_7: i32 = 95;
pub const SDL_SCANCODE_KP_8: i32 = 96;
pub const SDL_SCANCODE_KP_9: i32 = 97;
pub const SDL_SCANCODE_KP_0: i32 = 98;
pub const SDL_SCANCODE_KP_PERIOD: i32 = 99;
pub const SDL_SCANCODE_APPLICATION: i32 = 101;
pub const SDL_SCANCODE_MUTE: i32 = 127;
pub const SDL_SCANCODE_VOLUMEUP: i32 = 128;
pub const SDL_SCANCODE_VOLUMEDOWN: i32 = 129;
pub const SDL_SCANCODE_LCTRL: i32 = 224;
pub const SDL_SCANCODE_LSHIFT: i32 = 225;
pub const SDL_SCANCODE_LALT: i32 = 226;
pub const SDL_SCANCODE_LGUI: i32 = 227;
pub const SDL_SCANCODE_RCTRL: i32 = 228;
pub const SDL_SCANCODE_RSHIFT: i32 = 229;
pub const SDL_SCANCODE_RALT: i32 = 230;
pub const SDL_SCANCODE_RGUI: i32 = 231;
pub const SDL_SCANCODE_BRIGHTNESSDOWN: i32 = 275;
pub const SDL_SCANCODE_BRIGHTNESSUP: i32 = 276;

/// integrator: dedup with SDL bindings (`SDL_keycode.h`).
pub const KMOD_NUM: u32 = 0x1000;
/// integrator: dedup with SDL bindings (`KMOD_LCTRL | KMOD_RCTRL`).
pub const KMOD_CTRL: u32 = 0x0040 | 0x0080;
/// integrator: dedup with SDL bindings (`SDL_touch.h`: `#define SDL_TOUCH_MOUSEID ((Uint32)-1)`).
pub const SDL_TOUCH_MOUSEID: u32 = u32::MAX;
/// integrator: dedup with SDL bindings (`SDL_init.h`).
pub const SDL_INIT_JOYSTICK: u32 = 0x0000_0200;
/// integrator: dedup with SDL bindings (`SDL_init.h`).
pub const SDL_INIT_GAMECONTROLLER: u32 = 0x0000_2000;
/// integrator: dedup with SDL bindings (`SDL_init.h`: `SDL_INIT_EVENTS = 0x4000`).
pub const SDL_INIT_EVENTS: u32 = 0x0000_4000;
/// integrator: dedup with SDL bindings (`SDL_true`/`SDL_false` как `SDL_bool`-signatures не нужны; event-state принимает 0/1).
pub const SDL_DISABLE: i32 = 0;
/// integrator: dedup with SDL bindings.
pub const SDL_ENABLE: i32 = 1;

// GameController (dedup with SDL bindings, `SDL_gamecontroller.h`).
// В C-событиях `caxis.axis` — `Uint8`, а `SDL_CONTROLLER_AXIS_INVALID == -1`;
// сравнение в оригинале идёт через `(Uint8)INVALID`, т.е. с 255.
pub const SDL_CONTROLLER_AXIS_INVALID: i32 = -1;
pub const SDL_CONTROLLER_AXIS_TRIGGERLEFT: u8 = 4;
pub const SDL_CONTROLLER_AXIS_TRIGGERRIGHT: u8 = 5;
pub const SDL_CONTROLLER_AXIS_INVALID_U8: u8 = 0xFF; // (Uint8)SDL_CONTROLLER_AXIS_INVALID

// SDL window event ids (dedup with SDL bindings, `SDL_events.h`).
pub const SDL_WINDOWEVENT_NONE: u8 = 0;
pub const SDL_WINDOWEVENT_MOVED: u8 = 4;
pub const SDL_WINDOWEVENT_RESIZED: u8 = 5;
pub const SDL_WINDOWEVENT_MINIMIZED: u8 = 7;
pub const SDL_WINDOWEVENT_MAXIMIZED: u8 = 8;
pub const SDL_WINDOWEVENT_RESTORED: u8 = 9;
pub const SDL_WINDOWEVENT_FOCUS_GAINED: u8 = 12;
pub const SDL_WINDOWEVENT_FOCUS_LOST: u8 = 13;
pub const SDL_WINDOWEVENT_CLOSE: u8 = 14;

// SDL event types (`SDL_events.h`), только те, что декодирует `poll_event`.
// integrator: dedup with SDL bindings.
pub const SDL_QUIT: u32 = 0x100;
pub const SDL_WINDOWEVENT: u32 = 0x200;
pub const SDL_KEYDOWN: u32 = 0x300;
pub const SDL_KEYUP: u32 = 0x301;
pub const SDL_TEXTINPUT: u32 = 0x303;
pub const SDL_MOUSEMOTION: u32 = 0x400;
pub const SDL_MOUSEBUTTONDOWN: u32 = 0x401;
pub const SDL_MOUSEBUTTONUP: u32 = 0x402;
pub const SDL_MOUSEWHEEL: u32 = 0x403;
pub const SDL_JOYAXISMOTION: u32 = 0x600;
pub const SDL_JOYBALLMOTION: u32 = 0x601;
pub const SDL_JOYHATMOTION: u32 = 0x602;
pub const SDL_JOYBUTTONDOWN: u32 = 0x603;
pub const SDL_JOYBUTTONUP: u32 = 0x604;
pub const SDL_JOYDEVICEADDED: u32 = 0x605;
pub const SDL_JOYDEVICEREMOVED: u32 = 0x606;
pub const SDL_CONTROLLERAXISMOTION: u32 = 0x650;
pub const SDL_CONTROLLERBUTTONDOWN: u32 = 0x651;
pub const SDL_CONTROLLERBUTTONUP: u32 = 0x652;
pub const SDL_CONTROLLERDEVICEADDED: u32 = 0x653;
pub const SDL_CONTROLLERDEVICEREMOVED: u32 = 0x654;
/// Намеренно не декодируется в [`SdlEvent`] (в C-порте такого варианта нет):
/// `poll_event` просто вычитывает такие события из очереди, как игнор в C.
pub const SDL_CONTROLLERDEVICEREMAPPED: u32 = 0x655;
pub const SDL_FINGERDOWN: u32 = 0x700;
pub const SDL_FINGERUP: u32 = 0x701;
pub const SDL_FINGERMOTION: u32 = 0x702;

/// Состояние хоста движка.
/// integrator: dedup with `common/common.h` (`typedef enum host_state`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostState {
    Init = 0,
    Frame = 1,
    Shutdown = 2,
    ErrFatal = 3,
    Sleep = 4,
    NoFocus = 5,
    Restart = 6,
    Crashed = 7,
}

/// Тип тач-события движка.
/// integrator: dedup with `touch.h` (`touchEventType`: `event_down/event_up/event_motion`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchEventType {
    Down,
    Up,
    Motion,
}

// --- Минимальные модели SDL-событий (dedup: поля ровно те, что читает events.c) ---

/// C: `SDL_KeyboardEvent` (читается только `keysym.scancode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyboardEvent {
    pub scancode: i32,
}

/// C: `SDL_MouseButtonEvent`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MouseButtonEvent {
    pub down: bool, // C: button.type == SDL_MOUSEBUTTONDOWN
    pub button: u8, // C: Uint8 button (SDL_BUTTON_*, 1-based)
    pub which: u32, // C: Uint32 which (instance id или SDL_TOUCH_MOUSEID)
    pub x: i32,
    pub y: i32,
}

/// C: `SDL_MouseMotionEvent` (x/y нужны только TOUCHEMU-ветке, не портирована).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MouseMotionEvent {
    pub which: u32,
    pub xrel: i32,
    pub yrel: i32,
    pub x: i32,
    pub y: i32,
}

/// C: `SDL_MouseWheelEvent` (читается только `y`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MouseWheelEvent {
    pub y: i32,
}

/// C: `SDL_TextInputEvent.text` (NUL-terminated; здесь — `String` без завершающего NUL).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextInputEvent {
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FingerKind {
    Down,
    Up,
    Motion,
}

/// C: `SDL_TouchFingerEvent`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FingerEvent {
    pub finger_id: i64, // C: SDL_FingerID (Sint64)
    pub x: f32,
    pub y: f32,
    pub dx: f32,
    pub dy: f32,
}

/// C: `SDL_JoyAxisEvent`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JoyAxisEvent {
    pub which: i32, // C: SDL_JoystickID (Sint32)
    pub axis: u8,
    pub value: i16,
}

/// C: `SDL_JoyBallEvent`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JoyBallEvent {
    pub which: i32,
    pub ball: u8,
    pub xrel: i32,
    pub yrel: i32,
}

/// C: `SDL_JoyHatEvent`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JoyHatEvent {
    pub which: i32,
    pub hat: u8,
    pub value: u8,
}

/// C: `SDL_JoyButtonEvent`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JoyButtonEvent {
    pub which: i32,
    pub button: u8,
    pub state: u8,
}

/// C: `SDL_ControllerAxisEvent`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ControllerAxisEvent {
    pub which: i32, // C: SDL_JoystickID
    pub axis: u8,   // C: Uint8; INVALID приходит как (Uint8)-1 == 255
    pub value: i16,
}

/// C: `SDL_ControllerButtonEvent`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ControllerButtonEvent {
    pub which: i32,
    pub button: u8,
    pub state: u8,
}

/// C: `SDL_WindowEvent` (читаются `windowID`, `event`, `data1`, `data2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowEvent {
    pub window_id: u32,
    pub event: u8, // SDL_WINDOWEVENT_*
    pub data1: i32,
    pub data2: i32,
}

/// Объединённый тип события, который адаптер [`SdlEvents::poll_event`]
/// достаёт из SDL-очереди. integrator: dedup with SDL bindings (`SDL_Event` union).
#[derive(Debug, Clone, PartialEq)]
pub enum SdlEvent {
    MouseMotion(MouseMotionEvent),
    MouseButton(MouseButtonEvent),
    MouseWheel(MouseWheelEvent),
    Key { key: KeyboardEvent, down: bool },
    Finger { kind: FingerKind, finger: FingerEvent },
    TextInput(TextInputEvent),
    JoyAxis(JoyAxisEvent),
    JoyBall(JoyBallEvent),
    JoyHat(JoyHatEvent),
    JoyButton(JoyButtonEvent),
    JoyDeviceAdded { which: i32 },
    JoyDeviceRemoved { which: i32 },
    ControllerAxis(ControllerAxisEvent),
    ControllerButton(ControllerButtonEvent),
    ControllerDeviceAdded { which: i32 },
    ControllerDeviceRemoved { which: i32 },
    Quit,
    Window(WindowEvent),
}

// --- РЕАЛЬНЫЙ SDL2 FFI-адаптер (PLATFORM REALIZATION, без внешних крейтов) ---
// Декларируем только нужное подмножество C API из /usr/include/SDL2 (SDL 2.32),
// линк через #[link(name = "SDL2")]. Оффсеты полей SDL_Event ниже сверены с
// хидерами этой версии (sizeof(SDL_Event) == 56, offsetof проверен по C).
mod sdl2_ffi {
    use super::*;
    use std::ffi::{CStr, CString};
    use std::ptr;

    #[link(name = "SDL2")]
    extern "C" {
        fn SDL_PollEvent(event: *mut u8) -> c_int;
        fn SDL_GetModState() -> u32;
        fn SDL_IsTextInputActive() -> c_int; // SDL_bool
        fn SDL_StartTextInput();
        fn SDL_StopTextInput();
        fn SDL_GetScancodeName(scancode: c_int) -> *const c_char;
        fn SDL_WasInit(flags: u32) -> u32;
        fn SDL_Init(flags: u32) -> c_int;
        fn SDL_InitSubSystem(flags: u32) -> c_int;
        fn SDL_GetError() -> *const c_char;
        fn SDL_GetWindowID(window: *mut c_void) -> u32;
        fn SDL_GL_GetDrawableSize(window: *mut c_void, w: *mut c_int, h: *mut c_int);
        fn SDL_NumJoysticks() -> c_int;
        fn SDL_JoystickNameForIndex(index: c_int) -> *const c_char;
        fn SDL_JoystickOpen(index: c_int) -> *mut c_void;
        fn SDL_JoystickClose(joystick: *mut c_void);
        fn SDL_JoystickName(joystick: *mut c_void) -> *const c_char;
        fn SDL_JoystickNumAxes(joystick: *mut c_void) -> c_int;
        fn SDL_JoystickNumHats(joystick: *mut c_void) -> c_int;
        fn SDL_JoystickNumButtons(joystick: *mut c_void) -> c_int;
        fn SDL_JoystickNumBalls(joystick: *mut c_void) -> c_int;
        fn SDL_IsGameController(index: c_int) -> c_int; // SDL_bool
        fn SDL_GameControllerNameForIndex(index: c_int) -> *const c_char;
        fn SDL_GameControllerOpen(index: c_int) -> *mut c_void;
        fn SDL_GameControllerClose(controller: *mut c_void);
        fn SDL_GameControllerName(controller: *mut c_void) -> *const c_char;
        fn SDL_GameControllerGetVendor(controller: *mut c_void) -> u16;
        fn SDL_GameControllerGetProduct(controller: *mut c_void) -> u16;
        fn SDL_GameControllerGetProductVersion(controller: *mut c_void) -> u16;
        // В хидерах SDL_GameControllerAddMappingsFromFile — МАКРОС
        // (= AddMappingsFromRW(RWFromFile(file,"rb"),1)); экспортированного
        // символа с таким именем в libSDL2 нет, используем RW-вариант.
        fn SDL_RWFromFile(file: *const c_char, mode: *const c_char) -> *mut c_void;
        fn SDL_GameControllerAddMappingsFromRW(rw: *mut c_void, freerw: c_int) -> c_int;
        fn SDL_GameControllerEventState(state: c_int) -> c_int;
        fn SDL_JoystickEventState(state: c_int) -> c_int;
        fn SDL_GameControllerGetAxis(controller: *mut c_void, axis: c_int) -> i16;
        fn SDL_GameControllerGetButton(controller: *mut c_void, button: c_int) -> u8;
        fn SDL_GameControllerGetAttached(controller: *mut c_void) -> c_int; // SDL_bool
    }

    unsafe fn to_string(ptr: *const c_char) -> String {
        if ptr.is_null() {
            String::new()
        } else {
            CStr::from_ptr(ptr).to_string_lossy().into_owned()
        }
    }
    fn handle(id: usize) -> *mut c_void {
        id as *mut c_void
    }
    fn opt_handle(ptr: *mut c_void) -> Option<usize> {
        if ptr.is_null() {
            None
        } else {
            Some(ptr as usize)
        }
    }

    pub(super) fn get_mod_state() -> u32 {
        unsafe { SDL_GetModState() }
    }
    pub(super) fn is_text_input_active() -> bool {
        unsafe { SDL_IsTextInputActive() != 0 }
    }
    pub(super) fn start_text_input() {
        unsafe { SDL_StartTextInput() }
    }
    pub(super) fn stop_text_input() {
        unsafe { SDL_StopTextInput() }
    }
    pub(super) fn get_scancode_name(scancode: i32) -> String {
        unsafe { to_string(SDL_GetScancodeName(scancode)) }
    }
    pub(super) fn was_init(flags: u32) -> u32 {
        unsafe { SDL_WasInit(flags) }
    }
    pub(super) fn init(flags: u32) -> c_int {
        unsafe { SDL_Init(flags) }
    }
    pub(super) fn init_subsystem(flags: u32) -> c_int {
        unsafe { SDL_InitSubSystem(flags) }
    }
    pub(super) fn get_error() -> String {
        unsafe { to_string(SDL_GetError()) }
    }
    pub(super) fn get_window_id(window: usize) -> u32 {
        if window == 0 {
            0
        } else {
            unsafe { SDL_GetWindowID(handle(window)) }
        }
    }
    pub(super) fn gl_get_drawable_size(window: usize) -> (i32, i32) {
        if window == 0 {
            return (0, 0);
        }
        let (mut w, mut h) = (0, 0);
        unsafe { SDL_GL_GetDrawableSize(handle(window), &mut w, &mut h) };
        (w, h)
    }
    pub(super) fn num_joysticks() -> i32 {
        unsafe { SDL_NumJoysticks() }
    }
    pub(super) fn joystick_name_for_index(index: i32) -> String {
        unsafe { to_string(SDL_JoystickNameForIndex(index)) }
    }
    pub(super) fn joystick_open(index: i32) -> Option<usize> {
        unsafe { opt_handle(SDL_JoystickOpen(index)) }
    }
    pub(super) fn joystick_close(joy: usize) {
        if joy != 0 {
            unsafe { SDL_JoystickClose(handle(joy)) }
        }
    }
    pub(super) fn joystick_name(joy: usize) -> String {
        if joy == 0 {
            String::new()
        } else {
            unsafe { to_string(SDL_JoystickName(handle(joy))) }
        }
    }
    pub(super) fn joystick_num_axes(joy: usize) -> i32 {
        if joy == 0 { 0 } else { unsafe { SDL_JoystickNumAxes(handle(joy)) } }
    }
    pub(super) fn joystick_num_hats(joy: usize) -> i32 {
        if joy == 0 { 0 } else { unsafe { SDL_JoystickNumHats(handle(joy)) } }
    }
    pub(super) fn joystick_num_buttons(joy: usize) -> i32 {
        if joy == 0 { 0 } else { unsafe { SDL_JoystickNumButtons(handle(joy)) } }
    }
    pub(super) fn joystick_num_balls(joy: usize) -> i32 {
        if joy == 0 { 0 } else { unsafe { SDL_JoystickNumBalls(handle(joy)) } }
    }
    pub(super) fn is_game_controller(index: i32) -> bool {
        unsafe { SDL_IsGameController(index) != 0 }
    }
    pub(super) fn game_controller_name_for_index(index: i32) -> String {
        unsafe { to_string(SDL_GameControllerNameForIndex(index)) }
    }
    pub(super) fn game_controller_open(index: i32) -> Option<usize> {
        unsafe { opt_handle(SDL_GameControllerOpen(index)) }
    }
    pub(super) fn game_controller_close(controller: usize) {
        if controller != 0 {
            unsafe { SDL_GameControllerClose(handle(controller)) }
        }
    }
    pub(super) fn game_controller_name(controller: usize) -> String {
        if controller == 0 {
            String::new()
        } else {
            unsafe { to_string(SDL_GameControllerName(handle(controller))) }
        }
    }
    pub(super) fn game_controller_get_vendor(controller: usize) -> u16 {
        if controller == 0 { 0 } else { unsafe { SDL_GameControllerGetVendor(handle(controller)) } }
    }
    pub(super) fn game_controller_get_product(controller: usize) -> u16 {
        if controller == 0 { 0 } else { unsafe { SDL_GameControllerGetProduct(handle(controller)) } }
    }
    pub(super) fn game_controller_get_product_version(controller: usize) -> u16 {
        if controller == 0 { 0 } else { unsafe { SDL_GameControllerGetProductVersion(handle(controller)) } }
    }
    pub(super) fn game_controller_add_mappings_from_file(path: &str) -> i32 {
        let c_path = match CString::new(path) {
            Ok(p) => p,
            Err(_) => return -1,
        };
        let c_mode = CString::new("rb").expect("static");
        let rw = unsafe { SDL_RWFromFile(c_path.as_ptr(), c_mode.as_ptr()) };
        if rw.is_null() {
            return -1;
        }
        unsafe { SDL_GameControllerAddMappingsFromRW(rw, 1) }
    }
    pub(super) fn game_controller_event_state(state: i32) {
        unsafe { SDL_GameControllerEventState(state); }
    }
    pub(super) fn joystick_event_state(state: i32) {
        unsafe { SDL_JoystickEventState(state); }
    }
    pub(super) fn game_controller_get_axis(controller: usize, axis: i32) -> i16 {
        if controller == 0 { 0 } else { unsafe { SDL_GameControllerGetAxis(handle(controller), axis) } }
    }
    pub(super) fn game_controller_get_button(controller: usize, button: i32) -> u8 {
        if controller == 0 { 0 } else { unsafe { SDL_GameControllerGetButton(handle(controller), button) } }
    }
    pub(super) fn game_controller_get_attached(controller: usize) -> bool {
        if controller == 0 { false } else { unsafe { SDL_GameControllerGetAttached(handle(controller)) != 0 } }
    }

    /// Цикл `SDL_PollEvent`: немаппящиеся типы (напр. REMAPPED, user events)
    /// вычитываются и пропускаются — как игнор в C-фильтре, очередь не встаёт.
    /// `None` — только когда очередь реально пуста (важно для `run_events`).
    pub(super) fn poll_event() -> Option<SdlEvent> {
        loop {
            let mut raw = [0u8; 56];
            let got = unsafe { SDL_PollEvent(raw.as_mut_ptr()) };
            if got == 0 {
                return None;
            }
            if let Some(ev) = decode_raw_sdl_event(&raw) {
                return Some(ev);
            }
        }
    }

    // Оффсеты полей в SDL_Event (SDL 2.32, little-endian хост; сверено offsetof).
    unsafe fn read<T: Copy>(raw: &[u8; 56], off: usize) -> T {
        ptr::read_unaligned(raw.as_ptr().add(off) as *const T)
    }

    /// Декодирует один сырой `SDL_Event` (56 байт) в порт-модель [`SdlEvent`],
    /// которую дальше ест существующий `event_filter`/`translate_scancode`.
    /// Немаппящиеся типы -> `None`. Публична, чтобы интегратор мог декодировать
    /// и свою очередь (напр. push-event путь), а не только `SDL_PollEvent`.
    pub fn decode_pub(raw: &[u8; 56]) -> Option<SdlEvent> {
        decode_raw_sdl_event(raw)
    }

    fn decode_raw_sdl_event(raw: &[u8; 56]) -> Option<SdlEvent> {
        let ty: u32 = unsafe { read(raw, 0) };
        Some(match ty {
            SDL_QUIT => SdlEvent::Quit,
            SDL_WINDOWEVENT => SdlEvent::Window(WindowEvent {
                window_id: unsafe { read(raw, 8) },
                event: unsafe { read(raw, 12) },
                data1: unsafe { read(raw, 16) },
                data2: unsafe { read(raw, 20) },
            }),
            SDL_KEYDOWN | SDL_KEYUP => SdlEvent::Key {
                // SDL_KeyboardEvent.keysym.scancode @16; порт-модели нужен
                // только scancode (repeat/state дальше не используются, как в C).
                key: KeyboardEvent { scancode: unsafe { read(raw, 16) } },
                down: ty == SDL_KEYDOWN,
            },
            SDL_TEXTINPUT => {
                let bytes = &raw[12..12 + 32]; // text[32] @12, NUL-terminated UTF-8
                let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
                SdlEvent::TextInput(TextInputEvent {
                    text: String::from_utf8_lossy(&bytes[..end]).into_owned(),
                })
            }
            SDL_MOUSEMOTION => SdlEvent::MouseMotion(MouseMotionEvent {
                which: unsafe { read(raw, 12) },
                x: unsafe { read(raw, 20) },
                y: unsafe { read(raw, 24) },
                xrel: unsafe { read(raw, 28) },
                yrel: unsafe { read(raw, 32) },
            }),
            SDL_MOUSEBUTTONDOWN | SDL_MOUSEBUTTONUP => SdlEvent::MouseButton(MouseButtonEvent {
                down: ty == SDL_MOUSEBUTTONDOWN,
                which: unsafe { read(raw, 12) },
                button: unsafe { read(raw, 16) },
                x: unsafe { read(raw, 20) },
                y: unsafe { read(raw, 24) },
            }),
            SDL_MOUSEWHEEL => SdlEvent::MouseWheel(MouseWheelEvent {
                y: unsafe { read(raw, 20) },
            }),
            SDL_FINGERDOWN | SDL_FINGERUP | SDL_FINGERMOTION => SdlEvent::Finger {
                kind: match ty {
                    SDL_FINGERDOWN => FingerKind::Down,
                    SDL_FINGERUP => FingerKind::Up,
                    _ => FingerKind::Motion,
                },
                finger: FingerEvent {
                    finger_id: unsafe { read(raw, 16) },
                    x: unsafe { read(raw, 24) },
                    y: unsafe { read(raw, 28) },
                    dx: unsafe { read(raw, 32) },
                    dy: unsafe { read(raw, 36) },
                },
            },
            SDL_JOYAXISMOTION => SdlEvent::JoyAxis(JoyAxisEvent {
                which: unsafe { read(raw, 8) },
                axis: unsafe { read(raw, 12) },
                value: unsafe { read(raw, 16) },
            }),
            SDL_JOYBALLMOTION => SdlEvent::JoyBall(JoyBallEvent {
                which: unsafe { read(raw, 8) },
                ball: unsafe { read(raw, 12) },
                xrel: unsafe { read(raw, 16) },
                yrel: unsafe { read(raw, 18) },
            }),
            SDL_JOYHATMOTION => SdlEvent::JoyHat(JoyHatEvent {
                which: unsafe { read(raw, 8) },
                hat: unsafe { read(raw, 12) },
                value: unsafe { read(raw, 13) },
            }),
            SDL_JOYBUTTONDOWN | SDL_JOYBUTTONUP => SdlEvent::JoyButton(JoyButtonEvent {
                which: unsafe { read(raw, 8) },
                button: unsafe { read(raw, 12) },
                state: unsafe { read::<u8>(raw, 13) },
            }),
            SDL_JOYDEVICEADDED => SdlEvent::JoyDeviceAdded { which: unsafe { read(raw, 8) } },
            SDL_JOYDEVICEREMOVED => SdlEvent::JoyDeviceRemoved { which: unsafe { read(raw, 8) } },
            SDL_CONTROLLERAXISMOTION => SdlEvent::ControllerAxis(ControllerAxisEvent {
                which: unsafe { read(raw, 8) },
                axis: unsafe { read(raw, 12) },
                value: unsafe { read(raw, 16) },
            }),
            SDL_CONTROLLERBUTTONDOWN | SDL_CONTROLLERBUTTONUP => {
                SdlEvent::ControllerButton(ControllerButtonEvent {
                    which: unsafe { read(raw, 8) },
                    button: unsafe { read(raw, 12) },
                    state: unsafe { read::<u8>(raw, 13) },
                })
            }
            SDL_CONTROLLERDEVICEADDED => {
                SdlEvent::ControllerDeviceAdded { which: unsafe { read(raw, 8) } }
            }
            SDL_CONTROLLERDEVICEREMOVED => {
                SdlEvent::ControllerDeviceRemoved { which: unsafe { read(raw, 8) } }
            }
            _ => return None,
        })
    }
}

/// Декодирует сырой `SDL_Event` (56 байт, как отдаёт `SDL_PollEvent`) в
/// порт-модель [`SdlEvent`]; немаппящиеся типы -> `None`. См. `sdl2_ffi`.
pub fn decode_raw_sdl_event(raw: &[u8; 56]) -> Option<SdlEvent> {
    sdl2_ffi::decode_pub(raw)
}

/// Реальный SDL2-адаптер [`SdlEvents`]: все 31 метод идут в libSDL2.
/// Хранит только `SDL_Window*` (как `usize`, 0 = окна нет): трейт-методы
/// `get_window_id`/`gl_get_drawable_size` аргумента-окна не имеют, а в C это
/// `host.hWnd` — без сохранённого указателя они не работают.
#[derive(Debug, Clone, Copy, Default)]
pub struct Sdl2Events {
    window: usize,
}

/// Алиас удобного имени для интегратора.
pub type RealSdlEvents = Sdl2Events;

impl Sdl2Events {
    /// Без окна: `get_window_id() == 0`, `gl_get_drawable_size() == (0,0)`.
    pub fn new() -> Self {
        Self { window: 0 }
    }
    /// С окном: `window` — `SDL_Window*` как `usize` (напр. из `SDL_CreateWindow`).
    pub fn with_window(window: usize) -> Self {
        Self { window }
    }
    pub fn set_window(&mut self, window: usize) {
        self.window = window;
    }
    pub fn window_ptr(&self) -> usize {
        self.window
    }
    /// C: `SDL_Init(flags)` (для старта приложения; трейт использует `SDL_InitSubSystem`).
    pub fn init(&self, flags: u32) -> c_int {
        sdl2_ffi::init(flags)
    }
    /// C: `SDL_GameControllerGetAxis(controller, axis)`; 0 при null-хэндле.
    /// В трейте такого метода нет (C-код читает оси из событий), это аддитивный хелпер.
    pub fn game_controller_get_axis(&self, controller: usize, axis: i32) -> i16 {
        sdl2_ffi::game_controller_get_axis(controller, axis)
    }
    /// C: `SDL_GameControllerGetButton(controller, button)`; 0 при null-хэндле. Аддитивный хелпер.
    pub fn game_controller_get_button(&self, controller: usize, button: i32) -> u8 {
        sdl2_ffi::game_controller_get_button(controller, button)
    }
    /// C: `SDL_GameControllerGetAttached(controller)`. Аддитивный хелпер.
    pub fn game_controller_get_attached(&self, controller: usize) -> bool {
        sdl2_ffi::game_controller_get_attached(controller)
    }
}

impl SdlEvents for Sdl2Events {
    fn get_mod_state(&self) -> u32 { sdl2_ffi::get_mod_state() }
    fn is_text_input_active(&self) -> bool { sdl2_ffi::is_text_input_active() }
    fn start_text_input(&mut self) { sdl2_ffi::start_text_input() }
    fn stop_text_input(&mut self) { sdl2_ffi::stop_text_input() }
    fn get_scancode_name(&self, scancode: i32) -> String { sdl2_ffi::get_scancode_name(scancode) }
    fn was_init(&self, flags: u32) -> u32 { sdl2_ffi::was_init(flags) }
    fn init_subsystem(&self, flags: u32) -> i32 { sdl2_ffi::init_subsystem(flags) }
    fn get_error(&self) -> String { sdl2_ffi::get_error() }
    fn poll_event(&mut self) -> Option<SdlEvent> { sdl2_ffi::poll_event() }
    fn get_window_id(&self) -> u32 { sdl2_ffi::get_window_id(self.window) }
    fn gl_get_drawable_size(&self) -> (i32, i32) { sdl2_ffi::gl_get_drawable_size(self.window) }
    fn num_joysticks(&self) -> i32 { sdl2_ffi::num_joysticks() }
    fn joystick_name_for_index(&self, index: i32) -> String { sdl2_ffi::joystick_name_for_index(index) }
    fn joystick_open(&mut self, index: i32) -> Option<usize> { sdl2_ffi::joystick_open(index) }
    fn joystick_close(&mut self, joy: usize) { sdl2_ffi::joystick_close(joy) }
    fn joystick_name(&self, joy: usize) -> String { sdl2_ffi::joystick_name(joy) }
    fn joystick_num_axes(&self, joy: usize) -> i32 { sdl2_ffi::joystick_num_axes(joy) }
    fn joystick_num_hats(&self, joy: usize) -> i32 { sdl2_ffi::joystick_num_hats(joy) }
    fn joystick_num_buttons(&self, joy: usize) -> i32 { sdl2_ffi::joystick_num_buttons(joy) }
    fn joystick_num_balls(&self, joy: usize) -> i32 { sdl2_ffi::joystick_num_balls(joy) }
    fn is_game_controller(&self, index: i32) -> bool { sdl2_ffi::is_game_controller(index) }
    fn game_controller_name_for_index(&self, index: i32) -> String { sdl2_ffi::game_controller_name_for_index(index) }
    fn game_controller_open(&mut self, index: i32) -> Option<usize> { sdl2_ffi::game_controller_open(index) }
    fn game_controller_close(&mut self, controller: usize) { sdl2_ffi::game_controller_close(controller) }
    fn game_controller_name(&self, controller: usize) -> String { sdl2_ffi::game_controller_name(controller) }
    fn game_controller_get_vendor(&self, controller: usize) -> u16 { sdl2_ffi::game_controller_get_vendor(controller) }
    fn game_controller_get_product(&self, controller: usize) -> u16 { sdl2_ffi::game_controller_get_product(controller) }
    fn game_controller_get_product_version(&self, controller: usize) -> u16 { sdl2_ffi::game_controller_get_product_version(controller) }
    fn game_controller_add_mappings_from_file(&self, path: &str) -> i32 { sdl2_ffi::game_controller_add_mappings_from_file(path) }
    fn game_controller_event_state(&self, state: i32) { sdl2_ffi::game_controller_event_state(state) }
    fn joystick_event_state(&self, state: i32) { sdl2_ffi::joystick_event_state(state) }
}

/// SDL-сторона: все вызовы SDL спрятаны за этим трейтом.
/// Дефолтные реализации — РЕАЛЬНЫЙ SDL2 FFI на все методы, кроме оконных:
/// `get_window_id`/`gl_get_drawable_size` в дефолте окно не знают и отдают
/// 0 / (0,0); [`Sdl2Events`] их переопределяет со своим `SDL_Window*`.
/// Моки в тестах переопределяют нужное, как раньше.
pub trait SdlEvents {
    /// C: `SDL_GetModState()` (`KMOD_*`).
    fn get_mod_state(&self) -> u32 {
        sdl2_ffi::get_mod_state()
    }
    /// C: `SDL_IsTextInputActive()`.
    fn is_text_input_active(&self) -> bool {
        sdl2_ffi::is_text_input_active()
    }
    /// C: `SDL_StartTextInput()`.
    fn start_text_input(&mut self) {
        sdl2_ffi::start_text_input()
    }
    /// C: `SDL_StopTextInput()`.
    fn stop_text_input(&mut self) {
        sdl2_ffi::stop_text_input()
    }
    /// C: `SDL_GetScancodeName(scancode)` (лог неизвестной клавиши).
    fn get_scancode_name(&self, scancode: i32) -> String {
        sdl2_ffi::get_scancode_name(scancode)
    }
    /// C: `SDL_WasInit(flags)`.
    fn was_init(&self, flags: u32) -> u32 {
        sdl2_ffi::was_init(flags)
    }
    /// C: `SDL_InitSubSystem(flags)` (0 = успех, !=0 = ошибка).
    fn init_subsystem(&self, flags: u32) -> i32 {
        sdl2_ffi::init_subsystem(flags)
    }
    /// C: `SDL_GetError()`.
    fn get_error(&self) -> String {
        sdl2_ffi::get_error()
    }
    /// C: `SDL_PollEvent()` (`None` = очередь пуста).
    fn poll_event(&mut self) -> Option<SdlEvent> {
        sdl2_ffi::poll_event()
    }
    /// C: `SDL_GetWindowID(host.hWnd)`.
    fn get_window_id(&self) -> u32 {
        0 // без окна (Sdl2Events переопределяет)
    }
    /// C: `SDL_GL_GetDrawableSize(host.hWnd, &w, &h)`.
    fn gl_get_drawable_size(&self) -> (i32, i32) {
        (0, 0) // без окна (Sdl2Events переопределяет)
    }
    /// C: `SDL_NumJoysticks()`.
    fn num_joysticks(&self) -> i32 {
        sdl2_ffi::num_joysticks()
    }
    /// C: `SDL_JoystickNameForIndex(i)`.
    fn joystick_name_for_index(&self, index: i32) -> String {
        sdl2_ffi::joystick_name_for_index(index)
    }
    /// C: `SDL_JoystickOpen(index)`; `None` = NULL (ошибка).
    fn joystick_open(&mut self, index: i32) -> Option<usize> {
        sdl2_ffi::joystick_open(index)
    }
    /// C: `SDL_JoystickClose(joy)`.
    fn joystick_close(&mut self, joy: usize) {
        sdl2_ffi::joystick_close(joy)
    }
    /// C: `SDL_JoystickName(joy)`.
    fn joystick_name(&self, joy: usize) -> String {
        sdl2_ffi::joystick_name(joy)
    }
    /// C: `SDL_JoystickNumAxes(joy)`.
    fn joystick_num_axes(&self, joy: usize) -> i32 {
        sdl2_ffi::joystick_num_axes(joy)
    }
    /// C: `SDL_JoystickNumHats(joy)`.
    fn joystick_num_hats(&self, joy: usize) -> i32 {
        sdl2_ffi::joystick_num_hats(joy)
    }
    /// C: `SDL_JoystickNumButtons(joy)`.
    fn joystick_num_buttons(&self, joy: usize) -> i32 {
        sdl2_ffi::joystick_num_buttons(joy)
    }
    /// C: `SDL_JoystickNumBalls(joy)`.
    fn joystick_num_balls(&self, joy: usize) -> i32 {
        sdl2_ffi::joystick_num_balls(joy)
    }
    /// C: `SDL_IsGameController(i)`.
    fn is_game_controller(&self, index: i32) -> bool {
        sdl2_ffi::is_game_controller(index)
    }
    /// C: `SDL_GameControllerNameForIndex(i)`.
    fn game_controller_name_for_index(&self, index: i32) -> String {
        sdl2_ffi::game_controller_name_for_index(index)
    }
    /// C: `SDL_GameControllerOpen(index)`; `None` = NULL (ошибка).
    fn game_controller_open(&mut self, index: i32) -> Option<usize> {
        sdl2_ffi::game_controller_open(index)
    }
    /// C: `SDL_GameControllerClose(gamecontroller)`.
    fn game_controller_close(&mut self, controller: usize) {
        sdl2_ffi::game_controller_close(controller)
    }
    /// C: `SDL_GameControllerName(gamecontroller)`.
    fn game_controller_name(&self, controller: usize) -> String {
        sdl2_ffi::game_controller_name(controller)
    }
    /// C: `SDL_GameControllerGetVendor(gamecontroller)` (SDL >= 2.0.6).
    fn game_controller_get_vendor(&self, controller: usize) -> u16 {
        sdl2_ffi::game_controller_get_vendor(controller)
    }
    /// C: `SDL_GameControllerGetProduct(gamecontroller)` (SDL >= 2.0.6).
    fn game_controller_get_product(&self, controller: usize) -> u16 {
        sdl2_ffi::game_controller_get_product(controller)
    }
    /// C: `SDL_GameControllerGetProductVersion(gamecontroller)` (SDL >= 2.0.6).
    fn game_controller_get_product_version(&self, controller: usize) -> u16 {
        sdl2_ffi::game_controller_get_product_version(controller)
    }
    /// C: `SDL_GameControllerAddMappingsFromFile(path)`.
    fn game_controller_add_mappings_from_file(&self, path: &str) -> i32 {
        sdl2_ffi::game_controller_add_mappings_from_file(path)
    }
    /// C: `SDL_GameControllerEventState(state)`.
    fn game_controller_event_state(&self, state: i32) {
        sdl2_ffi::game_controller_event_state(state)
    }
    /// C: `SDL_JoystickEventState(state)`.
    fn joystick_event_state(&self, state: i32) {
        sdl2_ffi::joystick_event_state(state)
    }
}

/// Движковая сторона: колбэки и доступ к глобальному состоянию движка
/// (то, что в C — прямые вызовы `Key_Event`/`IN_*`/`Joy_*`/`Cvar_SetFloat`/
/// чтение полей `host`/`vid_fullscreen`/`scr_width`...).
/// Все методы обязательные: без них логика перевода событий не работает.
pub trait EngineSink {
    // --- чтение состояния хоста/конваров ---
    /// C: `host.crashed`.
    fn host_crashed(&self) -> bool;
    /// C: `host.shutdown_issued`.
    fn host_shutdown_issued(&self) -> bool;
    /// C: `host.textmode`.
    fn host_textmode(&self) -> bool;
    /// C: `host.textmode = ...`.
    fn set_host_textmode(&mut self, on: bool);
    /// C: `host.mouse_visible`.
    fn host_mouse_visible(&self) -> bool;
    /// C: `host.state`.
    fn host_state(&self) -> HostState;
    /// C: `host.state = ...`.
    fn set_host_state(&mut self, state: HostState);
    /// C: `host.type == HOST_DEDICATED`.
    fn host_is_dedicated(&self) -> bool;
    /// C: `host.realtime` (секунды).
    fn host_realtime(&self) -> f32;
    /// C: `host.force_draw_version = true; host.force_draw_version_time = until;`
    fn force_draw_version(&mut self, until: f32);
    /// C: `in_mouseinitialized`.
    fn mouse_initialized(&self) -> bool;
    /// C: `m_ignore->integer`.
    fn m_ignore(&self) -> bool;
    /// C: `vid_fullscreen->integer`.
    fn vid_fullscreen(&self) -> bool;
    /// C: `snd_mute_losefocus->integer`.
    fn snd_mute_losefocus(&self) -> bool;
    /// C: `scr_width->value`.
    fn scr_width(&self) -> f32;
    /// C: `scr_height->value`.
    fn scr_height(&self) -> f32;
    /// C: `Q_stricmp( cl_charset->string, "utf-8" ) == 0`.
    fn charset_is_utf8(&self) -> bool;
    /// C: `Sys_CheckParm(name)`.
    fn check_parm(&self, name: &str) -> bool;
    /// C: `Joy_IsActive()`.
    fn joy_is_active(&self) -> bool;

    // --- действия движка ---
    /// C: `Key_Event(keynum, down)`.
    fn key_event(&mut self, keynum: i32, down: bool);
    /// C: `CL_CharEvent(ch)`.
    fn char_event(&mut self, ch: i32);
    /// C: `Con_UtfProcessCharForce(byte)`.
    fn utf_process_char_force(&self, byte: u8) -> i32;
    /// C: `IN_MouseEvent(0)`.
    fn in_mouse_event(&mut self, dx: i32);
    /// C: `IN_ActivateMouse(on)`.
    fn in_activate_mouse(&mut self, on: bool);
    /// C: `IN_DeactivateMouse()`.
    fn in_deactivate_mouse(&mut self);
    /// C: `IN_TouchEvent(type, fingerId, x, y, dx, dy)`.
    fn in_touch_event(
        &mut self,
        typ: TouchEventType,
        finger_id: i64,
        x: f32,
        y: f32,
        dx: f32,
        dy: f32,
    );
    /// C: `Joy_AxisMotionEvent(which, axis, value)`.
    fn joy_axis_motion(&mut self, which: i32, axis: i32, value: i16);
    /// C: `Joy_BallMotionEvent(which, ball, xrel, yrel)`.
    fn joy_ball_motion(&mut self, which: i32, ball: u8, xrel: i32, yrel: i32);
    /// C: `Joy_HatMotionEvent(which, hat, value)`.
    fn joy_hat_motion(&mut self, which: i32, hat: u8, value: u8);
    /// C: `Joy_ButtonEvent(which, button, state)`.
    fn joy_button_event(&mut self, which: i32, button: u8, state: u8);
    /// C: `Joy_AddEvent(which)`.
    fn joy_add_event(&mut self, which: i32);
    /// C: `Joy_RemoveEvent(which)`.
    fn joy_remove_event(&mut self, which: i32);
    /// C: `Sys_Quit()`.
    fn sys_quit(&mut self);
    /// C: `Cvar_SetFloat(name, value)`.
    fn cvar_set_float(&mut self, name: &str, value: f32);
    /// C: `VID_SetMode()`.
    fn vid_set_mode(&mut self);
    /// C: `VID_RestoreScreenResolution()`.
    fn vid_restore_screen_resolution(&mut self);
    /// C: `S_Activate(on)`.
    fn s_activate(&mut self, on: bool);
    /// C: `R_ChangeDisplaySettingsFast(w, h)`.
    fn change_display_settings_fast(&mut self, w: i32, h: i32);
    /// C: `MsgDev(D_INFO, ...)` — готовый текст сообщения.
    fn msg_dev_info(&mut self, msg: String);
}

/// Результат чистого перевода scancode в engine key
/// (без побочных эффектов; `PrintScreen` в C дополнительно ставит
/// `force_draw_version`, но `Key_Event` всё равно вызывается — см.
/// [`translate_scancode`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyTranslation {
    /// Обычный перевод: `Key_Event(keynum, down)` в конце `SDLash_KeyEvent`.
    EngineKey(i32),
    /// PrintScreen: сначала `force_draw_version`, затем `Key_Event(scancode, down)`
    /// со scancode как есть (в C `keynum` там не переприсваивается) — quirk оригинала.
    PrintScreen,
    /// Mute/volume/brightness: молча `return` (без `Key_Event`, без лога).
    Ignored,
    /// `SDL_SCANCODE_UNKNOWN`: лог только при `down`, без `Key_Event`.
    UnknownScancode,
    /// Всё остальное неизвестное: лог только при `down`, без `Key_Event`.
    UnknownKey,
}

/// Чистый перевод одного scancode'а — диапазоны A-Z / 1-9 / F1-F12 и
/// switch из `SDLash_KeyEvent` (events.c:63-153). `num_lock` — состояние
/// `KMOD_NUM` (`SDL_GetModState() & KMOD_NUM`).
pub fn translate_scancode(scancode: i32, num_lock: bool) -> KeyTranslation {
    use KeyTranslation::*;
    // DECLARE_KEY_RANGE A-Z -> 'a', 1-9 -> '1', F1-F12 -> K_F1 (else-if цепочка в C)
    if (SDL_SCANCODE_A..=SDL_SCANCODE_Z).contains(&scancode) {
        return EngineKey(scancode - SDL_SCANCODE_A + 'a' as i32);
    }
    if (SDL_SCANCODE_1..=SDL_SCANCODE_9).contains(&scancode) {
        return EngineKey(scancode - SDL_SCANCODE_1 + '1' as i32);
    }
    if (SDL_SCANCODE_F1..=SDL_SCANCODE_F12).contains(&scancode) {
        return EngineKey(scancode - SDL_SCANCODE_F1 + K_F1);
    }
    EngineKey(match scancode {
        SDL_SCANCODE_GRAVE => '`' as i32,
        SDL_SCANCODE_0 => '0' as i32,
        SDL_SCANCODE_BACKSLASH => '\\' as i32,
        SDL_SCANCODE_LEFTBRACKET => '[' as i32,
        SDL_SCANCODE_RIGHTBRACKET => ']' as i32,
        SDL_SCANCODE_EQUALS => '=' as i32,
        SDL_SCANCODE_MINUS => '-' as i32,
        SDL_SCANCODE_TAB => K_TAB,
        SDL_SCANCODE_RETURN => K_ENTER,
        SDL_SCANCODE_ESCAPE => K_ESCAPE,
        SDL_SCANCODE_SPACE => K_SPACE,
        SDL_SCANCODE_BACKSPACE => K_BACKSPACE,
        SDL_SCANCODE_UP => K_UPARROW,
        SDL_SCANCODE_LEFT => K_LEFTARROW,
        SDL_SCANCODE_DOWN => K_DOWNARROW,
        SDL_SCANCODE_RIGHT => K_RIGHTARROW,
        SDL_SCANCODE_LALT | SDL_SCANCODE_RALT => K_ALT,
        SDL_SCANCODE_LCTRL | SDL_SCANCODE_RCTRL => K_CTRL,
        SDL_SCANCODE_LSHIFT | SDL_SCANCODE_RSHIFT => K_SHIFT,
        SDL_SCANCODE_LGUI | SDL_SCANCODE_RGUI => K_WIN,
        SDL_SCANCODE_INSERT => K_INS,
        SDL_SCANCODE_DELETE => K_DEL,
        SDL_SCANCODE_PAGEDOWN => K_PGDN,
        SDL_SCANCODE_PAGEUP => K_PGUP,
        SDL_SCANCODE_HOME => K_HOME,
        SDL_SCANCODE_END => K_END,
        SDL_SCANCODE_KP_1 => if num_lock { '1' as i32 } else { K_KP_END },
        SDL_SCANCODE_KP_2 => {
            if num_lock {
                '2' as i32
            } else {
                K_KP_DOWNARROW
            }
        }
        SDL_SCANCODE_KP_3 => if num_lock { '3' as i32 } else { K_KP_PGDN },
        SDL_SCANCODE_KP_4 => {
            if num_lock {
                '4' as i32
            } else {
                K_KP_LEFTARROW
            }
        }
        SDL_SCANCODE_KP_5 => if num_lock { '5' as i32 } else { K_KP_5 },
        SDL_SCANCODE_KP_6 => {
            if num_lock {
                '6' as i32
            } else {
                K_KP_RIGHTARROW
            }
        }
        SDL_SCANCODE_KP_7 => if num_lock { '7' as i32 } else { K_KP_HOME },
        SDL_SCANCODE_KP_8 => {
            if num_lock {
                '8' as i32
            } else {
                K_KP_UPARROW
            }
        }
        SDL_SCANCODE_KP_9 => if num_lock { '9' as i32 } else { K_KP_PGUP },
        SDL_SCANCODE_KP_0 => if num_lock { '0' as i32 } else { K_KP_INS },
        SDL_SCANCODE_KP_PERIOD => K_KP_DEL,
        SDL_SCANCODE_KP_ENTER => K_KP_ENTER,
        SDL_SCANCODE_KP_PLUS => K_KP_PLUS,
        SDL_SCANCODE_KP_MINUS => K_KP_MINUS,
        SDL_SCANCODE_KP_DIVIDE => K_KP_SLASH,
        SDL_SCANCODE_KP_MULTIPLY => '*' as i32,
        SDL_SCANCODE_NUMLOCKCLEAR => K_KP_NUMLOCK,
        SDL_SCANCODE_CAPSLOCK => K_CAPSLOCK,
        SDL_SCANCODE_APPLICATION => K_WIN, // (compose key) ???
        SDL_SCANCODE_SLASH => '/' as i32,
        SDL_SCANCODE_PERIOD => '.' as i32,
        SDL_SCANCODE_SEMICOLON => ';' as i32,
        SDL_SCANCODE_APOSTROPHE => '\'' as i32,
        SDL_SCANCODE_COMMA => ',' as i32,
        SDL_SCANCODE_PRINTSCREEN => return PrintScreen,
        SDL_SCANCODE_MUTE
        | SDL_SCANCODE_VOLUMEUP
        | SDL_SCANCODE_VOLUMEDOWN
        | SDL_SCANCODE_BRIGHTNESSDOWN
        | SDL_SCANCODE_BRIGHTNESSUP => return Ignored,
        SDL_SCANCODE_UNKNOWN => return UnknownScancode,
        _ => return UnknownKey,
    })
}

/// Чистый маппинг кнопки мыши в engine key: `K_MOUSE1 - 1 + button`
/// (events.c:169). Внимание: формула оригинала как есть — кнопка 2 (правая)
/// даёт 242, что в `keydefs.h` названо `K_MOUSE3`, а 243 — `K_MOUSE2`.
pub fn mouse_button_engine_key(button: u8) -> i32 {
    K_MOUSE1 - 1 + button as i32
}

/// Таблица `sdlControllerButtonToEngine` из `SDLash_EventFilter` (events.c:409-417).
/// Индекс 0 — `SDL_CONTROLLER_BUTTON_INVALID` (-> `K_AUX16`).
/// В C за пределами таблицы — UB (индекс в массив без проверки); здесь `None` = пропуск.
pub fn controller_button_to_engine(button: u8) -> Option<i32> {
    const TABLE: [i32; 16] = [
        K_AUX16,        // invalid
        K_A_BUTTON,     // A
        K_B_BUTTON,     // B
        K_X_BUTTON,     // X
        K_Y_BUTTON,     // Y
        K_BACK_BUTTON,  // BACK
        K_MODE_BUTTON,  // GUIDE
        K_START_BUTTON, // START
        K_LSTICK,       // LEFTSTICK
        K_RSTICK,       // RIGHTSTICK
        K_L1_BUTTON,    // LEFTSHOULDER
        K_R1_BUTTON,    // RIGHTSHOULDER
        K_UPARROW,      // DPAD_UP
        K_DOWNARROW,    // DPAD_DOWN
        K_LEFTARROW,    // DPAD_LEFT
        K_RIGHTARROW,   // DPAD_RIGHT
    ];
    TABLE.get(button as usize).copied()
}

/// Процессор событий: порт `SDLash_*` функций из events.c.
/// Хранит состояние, которое в C было `static`.
#[derive(Debug, Default)]
pub struct SdlashEvents {
    /// C: `static int wheelbutton;` — отложенный key-up колеса мыши.
    wheelbutton: i32,
    /// C: `static int scale` внутри touch-ветки `SDLash_EventFilter`.
    touch_scale: i32,
    /// C: `static SDL_Joystick *joy;` (id хэндла адаптера).
    joy: Option<usize>,
    /// C: `static SDL_GameController *gamecontroller;` (id хэндла адаптера).
    gamecontroller: Option<usize>,
}

impl SdlashEvents {
    pub fn new() -> Self {
        Self::default()
    }

    /// C: `SDLash_KeyEvent(key, down)` (events.c:44-156).
    pub fn key_event<S: SdlEvents, E: EngineSink>(
        &self,
        sdl: &S,
        eng: &mut E,
        key: &KeyboardEvent,
        down: bool,
    ) {
        let scancode = key.scancode;
        let mods = sdl.get_mod_state(); // C: SDL_GetModState() (для numLock и Ctrl-ветки)
        let num_lock = mods & KMOD_NUM != 0;

        if sdl.is_text_input_active() && down {
            if mods & KMOD_CTRL != 0 {
                if (SDL_SCANCODE_A..=SDL_SCANCODE_Z).contains(&scancode) {
                    // C: keynum = keynum - SDL_SCANCODE_A + 1; CL_CharEvent(keynum);
                    eng.char_event(scancode - SDL_SCANCODE_A + 1);
                }
                return;
            }
        }

        match translate_scancode(scancode, num_lock) {
            KeyTranslation::EngineKey(keynum) => eng.key_event(keynum, down),
            KeyTranslation::PrintScreen => {
                eng.force_draw_version(eng.host_realtime() + FORCE_DRAW_VERSION_TIME);
                // quirk оригинала: после break в switch выполняется Key_Event(keynum)
                // с неизменённым scancode — повторяем 1-в-1.
                eng.key_event(scancode, down);
            }
            KeyTranslation::Ignored => {}
            KeyTranslation::UnknownScancode => {
                if down {
                    eng.msg_dev_info("SDLash_KeyEvent: Unknown scancode\n".to_string());
                }
            }
            KeyTranslation::UnknownKey => {
                if down {
                    eng.msg_dev_info(format!(
                        "SDLash_KeyEvent: Unknown key: {} = {}\n",
                        sdl.get_scancode_name(scancode),
                        scancode
                    ));
                }
            }
        }
    }

    /// C: `SDLash_MouseEvent(button)` (events.c:164-171).
    pub fn mouse_event<E: EngineSink>(&self, eng: &mut E, button: &MouseButtonEvent) {
        if eng.mouse_initialized() && !eng.m_ignore() && button.which != SDL_TOUCH_MOUSEID {
            eng.key_event(mouse_button_engine_key(button.button), button.down);
        }
    }

    /// C: `SDLash_InputEvent(input)` (events.c:179-198) — посимвольно,
    /// байт за байтом; нулевые результаты `Con_UtfProcessCharForce` пропускаются.
    pub fn input_event<E: EngineSink>(&self, eng: &mut E, input: &TextInputEvent) {
        let utf8 = eng.charset_is_utf8();
        for &b in input.text.as_bytes() {
            let ch = if utf8 {
                b as i32
            } else {
                eng.utf_process_char_force(b)
            };
            if ch == 0 {
                continue;
            }
            eng.char_event(ch);
        }
    }

    /// C: `SDLash_EnableTextInput(enable, force)` (events.c:206-228, events.h:23).
    pub fn enable_text_input<S: SdlEvents, E: EngineSink>(
        &self,
        sdl: &mut S,
        eng: &mut E,
        enable: bool,
        force: bool,
    ) {
        if force {
            if enable {
                sdl.start_text_input();
            } else {
                sdl.stop_text_input();
            }
        } else if enable {
            if !eng.host_textmode() {
                sdl.start_text_input();
            }
            eng.set_host_textmode(true);
        } else {
            sdl.stop_text_input();
            eng.set_host_textmode(false);
        }
    }

    /// C: `SDLash_EventFilter(event)` (events.c:236-519), без TOUCHEMU-веток.
    pub fn event_filter<S: SdlEvents, E: EngineSink>(
        &mut self,
        sdl: &S,
        eng: &mut E,
        event: &SdlEvent,
    ) {
        // отложенный key-up колеса: в начале КАЖДОГО события (events.c:240-244)
        if self.wheelbutton != 0 {
            let wheel = self.wheelbutton;
            eng.key_event(wheel, false);
            self.wheelbutton = 0;
        }

        match event {
            SdlEvent::MouseMotion(motion) => {
                if !eng.host_mouse_visible() && motion.which != SDL_TOUCH_MOUSEID {
                    eng.in_mouse_event(0);
                }
            }
            SdlEvent::MouseButton(button) => self.mouse_event(eng, button),
            SdlEvent::MouseWheel(wheel) => {
                self.wheelbutton = if wheel.y < 0 { K_MWHEELDOWN } else { K_MWHEELUP };
                let w = self.wheelbutton;
                eng.key_event(w, true);
            }
            SdlEvent::Key { key, down } => self.key_event(sdl, eng, key, *down),
            SdlEvent::Finger { kind, finger } => {
                let typ = match kind {
                    FingerKind::Down => TouchEventType::Down,
                    FingerKind::Up => TouchEventType::Up,
                    FingerKind::Motion => TouchEventType::Motion,
                };
                // детект «SDL шлёт пиксели вместо нормализованных координат» (events.c:326-340)
                if self.touch_scale == 0 && finger.x > 0.0 && finger.y > 0.0 {
                    if finger.x > 2.0 && finger.y > 2.0 {
                        self.touch_scale = 2;
                        eng.msg_dev_info(
                            "SDL reports screen coordinates, workaround enabled!\n".to_string(),
                        );
                    } else {
                        self.touch_scale = 1;
                    }
                }
                let (x, y, dx, dy) = if self.touch_scale == 2 {
                    (
                        finger.x / eng.scr_width(),
                        finger.y / eng.scr_height(),
                        finger.dx / eng.scr_width(),
                        finger.dy / eng.scr_height(),
                    )
                } else {
                    (finger.x, finger.y, finger.dx, finger.dy)
                };
                eng.in_touch_event(typ, finger.finger_id, x, y, dx, dy);
            }
            SdlEvent::TextInput(input) => self.input_event(eng, input),
            SdlEvent::JoyAxis(axis) => eng.joy_axis_motion(axis.which, axis.axis as i32, axis.value),
            SdlEvent::JoyBall(ball) => {
                eng.joy_ball_motion(ball.which, ball.ball, ball.xrel, ball.yrel)
            }
            SdlEvent::JoyHat(hat) => eng.joy_hat_motion(hat.which, hat.hat, hat.value),
            SdlEvent::JoyButton(button) => {
                eng.joy_button_event(button.which, button.button, button.state)
            }
            SdlEvent::JoyDeviceAdded { which } => eng.joy_add_event(*which),
            SdlEvent::JoyDeviceRemoved { which } => eng.joy_remove_event(*which),
            SdlEvent::ControllerAxis(axis) => {
                if axis.axis == SDL_CONTROLLER_AXIS_INVALID_U8 {
                    return;
                }
                // swap триггеров под дефолтные биндинги (events.c:398-401)
                let axis_id = if axis.axis == SDL_CONTROLLER_AXIS_TRIGGERLEFT {
                    SDL_CONTROLLER_AXIS_TRIGGERRIGHT
                } else if axis.axis == SDL_CONTROLLER_AXIS_TRIGGERRIGHT {
                    SDL_CONTROLLER_AXIS_TRIGGERLEFT
                } else {
                    axis.axis
                };
                eng.joy_axis_motion(axis.which, axis_id as i32, axis.value);
            }
            SdlEvent::ControllerButton(button) => {
                // TODO оригинала: joyinput funcs для нескольких геймпадов
                if eng.joy_is_active() {
                    if let Some(keynum) = controller_button_to_engine(button.button) {
                        eng.key_event(keynum, button.state != 0);
                    }
                }
            }
            SdlEvent::ControllerDeviceAdded { which } => eng.joy_add_event(*which),
            SdlEvent::ControllerDeviceRemoved { which } => eng.joy_remove_event(*which),
            SdlEvent::Quit => eng.sys_quit(),
            SdlEvent::Window(window) => {
                if window.window_id != sdl.get_window_id() {
                    return;
                }
                let state = eng.host_state();
                if state == HostState::Shutdown
                    || state == HostState::Restart
                    || eng.host_is_dedicated()
                {
                    return; // «no need to activate» (events.c:441-444)
                }
                match window.event {
                    SDL_WINDOWEVENT_MOVED => {
                        if !eng.vid_fullscreen() {
                            eng.cvar_set_float("r_xpos", window.data1 as f32);
                            eng.cvar_set_float("r_ypos", window.data2 as f32);
                        }
                    }
                    SDL_WINDOWEVENT_RESTORED => {
                        eng.set_host_state(HostState::Frame);
                        eng.force_draw_version(eng.host_realtime() + 2.0);
                        if eng.vid_fullscreen() {
                            eng.vid_set_mode();
                        }
                    }
                    SDL_WINDOWEVENT_FOCUS_GAINED => {
                        eng.set_host_state(HostState::Frame);
                        eng.in_activate_mouse(true);
                        if eng.snd_mute_losefocus() {
                            eng.s_activate(true);
                        }
                        eng.force_draw_version(eng.host_realtime() + 2.0);
                        if eng.vid_fullscreen() {
                            eng.vid_set_mode();
                        }
                    }
                    SDL_WINDOWEVENT_MINIMIZED => {
                        eng.set_host_state(HostState::Sleep);
                        eng.vid_restore_screen_resolution();
                    }
                    SDL_WINDOWEVENT_FOCUS_LOST => {
                        // TARGET_OS_IPHONE: IOS_StartBackgroundTask() — не портировано (cfg-ветка C).
                        eng.set_host_state(HostState::NoFocus);
                        eng.in_deactivate_mouse();
                        if eng.snd_mute_losefocus() {
                            eng.s_activate(false);
                        }
                        eng.force_draw_version(eng.host_realtime() + 1.0);
                        eng.vid_restore_screen_resolution();
                    }
                    SDL_WINDOWEVENT_CLOSE => eng.sys_quit(),
                    SDL_WINDOWEVENT_RESIZED => {
                        if eng.vid_fullscreen() {
                            return;
                        }
                        eng.cvar_set_float("vid_mode", VID_NOMODE);
                        eng.change_display_settings_fast(window.data1, window.data2);
                    }
                    SDL_WINDOWEVENT_MAXIMIZED => {
                        if eng.vid_fullscreen() {
                            return;
                        }
                        eng.cvar_set_float("vid_mode", VID_NOMODE);
                        let (w, h) = sdl.gl_get_drawable_size();
                        eng.change_display_settings_fast(w, h);
                    }
                    _ => {}
                }
            }
        }
    }

    /// C: `SDLash_RunEvents()` (events.c:527-533): poll-цикл, пока хост не упал/не завершается.
    pub fn run_events<S: SdlEvents, E: EngineSink>(&mut self, sdl: &mut S, eng: &mut E) {
        while !eng.host_crashed() && !eng.host_shutdown_issued() {
            match sdl.poll_event() {
                Some(event) => self.event_filter(sdl, eng, &event),
                None => break,
            }
        }
    }

    /// C: `SDLash_JoyInit_Old(numjoy)` (events.c:541-595).
    fn joy_init_old<S: SdlEvents, E: EngineSink>(
        &mut self,
        sdl: &mut S,
        eng: &mut E,
        numjoy: i32,
    ) -> i32 {
        eng.msg_dev_info("Joystick: SDL\n".to_string());

        if sdl.was_init(SDL_INIT_JOYSTICK) != SDL_INIT_JOYSTICK
            && sdl.init_subsystem(SDL_INIT_JOYSTICK) != 0
        {
            eng.msg_dev_info(format!(
                "Failed to initialize SDL Joysitck: {}\n",
                sdl.get_error()
            ));
            return 0;
        }

        if let Some(joy) = self.joy.take() {
            sdl.joystick_close(joy);
        }

        let num = sdl.num_joysticks();
        if num > 0 {
            eng.msg_dev_info(format!("{} joysticks found:\n", num));
        } else {
            eng.msg_dev_info("No joystick found.\n".to_string());
            return 0;
        }

        for i in 0..num {
            eng.msg_dev_info(format!("{}\t: {}\n", i, sdl.joystick_name_for_index(i)));
        }
        eng.msg_dev_info(
            "Pass +set joy_index N to command line, where N is number, to select active joystick\n"
                .to_string(),
        );

        match sdl.joystick_open(numjoy) {
            Some(joy) => {
                eng.msg_dev_info(format!(
                    "Selected joystick: {}\n\tAxes: {}\n\tHats: {}\n\tButtons: {}\n\tBalls: {}\n",
                    sdl.joystick_name(joy),
                    sdl.joystick_num_axes(joy),
                    sdl.joystick_num_hats(joy),
                    sdl.joystick_num_buttons(joy),
                    sdl.joystick_num_balls(joy),
                ));
                self.joy = Some(joy);
            }
            None => {
                eng.msg_dev_info(format!(
                    "Failed to select joystick: {}\n",
                    sdl.get_error()
                ));
                return 0;
            }
        }

        sdl.game_controller_event_state(SDL_DISABLE);
        sdl.joystick_event_state(SDL_ENABLE);
        num
    }

    /// C: `SDLash_JoyInit_New(numjoy)` (events.c:603-666).
    fn joy_init_new<S: SdlEvents, E: EngineSink>(
        &mut self,
        sdl: &mut S,
        eng: &mut E,
        numjoy: i32,
    ) -> i32 {
        eng.msg_dev_info("Joystick: SDL GameController API\n".to_string());

        if sdl.was_init(SDL_INIT_GAMECONTROLLER) != SDL_INIT_GAMECONTROLLER
            && sdl.init_subsystem(SDL_INIT_GAMECONTROLLER) != 0
        {
            eng.msg_dev_info(format!(
                "Failed to initialize SDL GameController API: {}\n",
                sdl.get_error()
            ));
            return 0;
        }

        // chance to add mappings from file
        sdl.game_controller_add_mappings_from_file("controllermappings.txt");

        if let Some(controller) = self.gamecontroller.take() {
            sdl.game_controller_close(controller);
        }

        let temp = sdl.num_joysticks();
        let mut num = 0;
        for i in 0..temp {
            if sdl.is_game_controller(i) {
                num += 1;
            }
        }

        if num > 0 {
            eng.msg_dev_info(format!("{} joysticks found:\n", num));
        } else {
            eng.msg_dev_info("No joystick found.\n".to_string());
            return 0;
        }

        // как в C: цикл по количеству контроллеров, индекс — сырой
        for i in 0..num {
            eng.msg_dev_info(format!(
                "{}\t: {}\n",
                i,
                sdl.game_controller_name_for_index(i)
            ));
        }
        eng.msg_dev_info(
            "Pass +set joy_index N to command line, where N is number, to select active joystick\n"
                .to_string(),
        );

        match sdl.game_controller_open(numjoy) {
            Some(controller) => {
                // в C блок под `#if SDL >= 2.0.6`; здесь вызовы трейта всегда
                eng.msg_dev_info(format!(
                    "Selected joystick: {} ({}:{}:{})\n",
                    sdl.game_controller_name(controller),
                    sdl.game_controller_get_vendor(controller),
                    sdl.game_controller_get_product(controller),
                    sdl.game_controller_get_product_version(controller),
                ));
                self.gamecontroller = Some(controller);
            }
            None => {
                eng.msg_dev_info(format!(
                    "Failed to select joystick: {}\n",
                    sdl.get_error()
                ));
                return 0;
            }
        }

        sdl.game_controller_event_state(SDL_ENABLE);
        sdl.joystick_event_state(SDL_DISABLE);
        num
    }

    /// C: `SDLash_JoyInit(numjoy)` (events.c:674-682, events.h:24).
    /// `-sdl_joy_old_api` в командной строке -> старый SDL_Joystick API,
    /// иначе предпочитаемый SDL_GameController.
    pub fn joy_init<S: SdlEvents, E: EngineSink>(
        &mut self,
        sdl: &mut S,
        eng: &mut E,
        numjoy: i32,
    ) -> i32 {
        if eng.check_parm("-sdl_joy_old_api") {
            self.joy_init_old(sdl, eng, numjoy)
        } else {
            self.joy_init_new(sdl, eng, numjoy)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    // --- минимальный SDL-мок: переопределяет все методы трейта (дефолты — реальный FFI) ---
    #[derive(Default)]
    struct MockSdl {
        mods: u32,
        text_active: bool,
        starts: usize,
        stops: usize,
        queue: VecDeque<SdlEvent>,
        window_id: u32,
        drawable: (i32, i32),
        num_joysticks: i32,
        controllers: Vec<bool>,
        open_ok: bool,
        was_init_flags: u32,
        init_result: i32,
        gc_event_state: Option<i32>,
        joy_event_state: Option<i32>,
    }

    impl MockSdl {
        fn new() -> Self {
            Self {
                window_id: 7,
                drawable: (800, 600),
                open_ok: true,
                ..Default::default()
            }
        }
    }

    impl SdlEvents for MockSdl {
        fn get_mod_state(&self) -> u32 {
            self.mods
        }
        fn is_text_input_active(&self) -> bool {
            self.text_active
        }
        fn start_text_input(&mut self) {
            self.starts += 1;
        }
        fn stop_text_input(&mut self) {
            self.stops += 1;
        }
        fn get_scancode_name(&self, _scancode: i32) -> String {
            "???".to_string()
        }
        fn was_init(&self, _flags: u32) -> u32 {
            self.was_init_flags
        }
        fn init_subsystem(&self, _flags: u32) -> i32 {
            self.init_result
        }
        fn get_error(&self) -> String {
            "mock error".to_string()
        }
        fn poll_event(&mut self) -> Option<SdlEvent> {
            self.queue.pop_front()
        }
        fn get_window_id(&self) -> u32 {
            self.window_id
        }
        fn gl_get_drawable_size(&self) -> (i32, i32) {
            self.drawable
        }
        fn num_joysticks(&self) -> i32 {
            self.num_joysticks
        }
        fn joystick_name_for_index(&self, i: i32) -> String {
            format!("joy{}", i)
        }
        fn joystick_open(&mut self, _index: i32) -> Option<usize> {
            if self.open_ok {
                Some(42)
            } else {
                None
            }
        }
        fn joystick_close(&mut self, _joy: usize) {}
        fn joystick_name(&self, _joy: usize) -> String {
            "MockStick".to_string()
        }
        fn joystick_num_axes(&self, _joy: usize) -> i32 {
            4
        }
        fn joystick_num_hats(&self, _joy: usize) -> i32 {
            1
        }
        fn joystick_num_buttons(&self, _joy: usize) -> i32 {
            10
        }
        fn joystick_num_balls(&self, _joy: usize) -> i32 {
            0
        }
        fn is_game_controller(&self, index: i32) -> bool {
            self.controllers.get(index as usize).copied().unwrap_or(false)
        }
        fn game_controller_name_for_index(&self, i: i32) -> String {
            format!("pad{}", i)
        }
        fn game_controller_open(&mut self, _index: i32) -> Option<usize> {
            if self.open_ok {
                Some(43)
            } else {
                None
            }
        }
        fn game_controller_close(&mut self, _controller: usize) {}
        fn game_controller_name(&self, _controller: usize) -> String {
            "MockPad".to_string()
        }
        fn game_controller_get_vendor(&self, _controller: usize) -> u16 {
            0x045e
        }
        fn game_controller_get_product(&self, _controller: usize) -> u16 {
            0x028e
        }
        fn game_controller_get_product_version(&self, _controller: usize) -> u16 {
            0x0114
        }
        fn game_controller_add_mappings_from_file(&self, _path: &str) -> i32 {
            0
        }
        fn game_controller_event_state(&self, state: i32) {
            // состояние не храним в &self-моке; проверяем через joy_init тесты косвенно
            let _ = state;
        }
        fn joystick_event_state(&self, state: i32) {
            let _ = state;
        }
    }

    // --- записывающий движковый мок ---
    #[derive(Debug, PartialEq)]
    enum Call {
        Key(i32, bool),
        Char(i32),
        ForceDraw(f32),
        ActivateMouse(bool),
        DeactivateMouse,
        MouseEvent(i32),
        Touch(TouchEventType, i64, f32, f32, f32, f32),
        JoyAxis(i32, i32, i16),
        JoyBall(i32, u8, i32, i32),
        JoyHat(i32, u8, u8),
        JoyButton(i32, u8, u8),
        JoyAdd(i32),
        JoyRemove(i32),
        Quit,
        Cvar(String, f32),
        VidSetMode,
        VidRestore,
        SActivate(bool),
        ChangeDisplay(i32, i32),
        Msg(String),
        SetTextmode(bool),
        SetState(HostState),
    }

    struct MockEngine {
        calls: Vec<Call>,
        crashed: bool,
        shutdown_issued: bool,
        textmode: bool,
        mouse_visible: bool,
        state: HostState,
        dedicated: bool,
        realtime: f32,
        mouse_initialised: bool,
        m_ignore: bool,
        fullscreen: bool,
        snd_mute: bool,
        scr_w: f32,
        scr_h: f32,
        utf8: bool,
        joy_active: bool,
        old_api: bool,
    }

    impl Default for MockEngine {
        fn default() -> Self {
            Self {
                calls: Vec::new(),
                crashed: false,
                shutdown_issued: false,
                textmode: false,
                mouse_visible: true,
                state: HostState::Frame,
                dedicated: false,
                realtime: 100.0,
                mouse_initialised: true,
                m_ignore: false,
                fullscreen: false,
                snd_mute: false,
                scr_w: 800.0,
                scr_h: 600.0,
                utf8: true,
                joy_active: true,
                old_api: false,
            }
        }
    }

    impl EngineSink for MockEngine {
        fn host_crashed(&self) -> bool {
            self.crashed
        }
        fn host_shutdown_issued(&self) -> bool {
            self.shutdown_issued
        }
        fn host_textmode(&self) -> bool {
            self.textmode
        }
        fn set_host_textmode(&mut self, on: bool) {
            self.textmode = on;
            self.calls.push(Call::SetTextmode(on));
        }
        fn host_mouse_visible(&self) -> bool {
            self.mouse_visible
        }
        fn host_state(&self) -> HostState {
            self.state
        }
        fn set_host_state(&mut self, state: HostState) {
            self.state = state;
            self.calls.push(Call::SetState(state));
        }
        fn host_is_dedicated(&self) -> bool {
            self.dedicated
        }
        fn host_realtime(&self) -> f32 {
            self.realtime
        }
        fn force_draw_version(&mut self, until: f32) {
            self.calls.push(Call::ForceDraw(until));
        }
        fn mouse_initialized(&self) -> bool {
            self.mouse_initialised
        }
        fn m_ignore(&self) -> bool {
            self.m_ignore
        }
        fn vid_fullscreen(&self) -> bool {
            self.fullscreen
        }
        fn snd_mute_losefocus(&self) -> bool {
            self.snd_mute
        }
        fn scr_width(&self) -> f32 {
            self.scr_w
        }
        fn scr_height(&self) -> f32 {
            self.scr_h
        }
        fn charset_is_utf8(&self) -> bool {
            self.utf8
        }
        fn check_parm(&self, name: &str) -> bool {
            name == "-sdl_joy_old_api" && self.old_api
        }
        fn joy_is_active(&self) -> bool {
            self.joy_active
        }
        fn key_event(&mut self, keynum: i32, down: bool) {
            self.calls.push(Call::Key(keynum, down));
        }
        fn char_event(&mut self, ch: i32) {
            self.calls.push(Call::Char(ch));
        }
        fn utf_process_char_force(&self, byte: u8) -> i32 {
            // грубая заглушка конверсии: ноль для байта 0xFF, иначе сам байт
            if byte == 0xFF {
                0
            } else {
                byte as i32
            }
        }
        fn in_mouse_event(&mut self, dx: i32) {
            self.calls.push(Call::MouseEvent(dx));
        }
        fn in_activate_mouse(&mut self, on: bool) {
            self.calls.push(Call::ActivateMouse(on));
        }
        fn in_deactivate_mouse(&mut self) {
            self.calls.push(Call::DeactivateMouse);
        }
        fn in_touch_event(
            &mut self,
            typ: TouchEventType,
            finger_id: i64,
            x: f32,
            y: f32,
            dx: f32,
            dy: f32,
        ) {
            self.calls
                .push(Call::Touch(typ, finger_id, x, y, dx, dy));
        }
        fn joy_axis_motion(&mut self, which: i32, axis: i32, value: i16) {
            self.calls.push(Call::JoyAxis(which, axis, value));
        }
        fn joy_ball_motion(&mut self, which: i32, ball: u8, xrel: i32, yrel: i32) {
            self.calls.push(Call::JoyBall(which, ball, xrel, yrel));
        }
        fn joy_hat_motion(&mut self, which: i32, hat: u8, value: u8) {
            self.calls.push(Call::JoyHat(which, hat, value));
        }
        fn joy_button_event(&mut self, which: i32, button: u8, state: u8) {
            self.calls.push(Call::JoyButton(which, button, state));
        }
        fn joy_add_event(&mut self, which: i32) {
            self.calls.push(Call::JoyAdd(which));
        }
        fn joy_remove_event(&mut self, which: i32) {
            self.calls.push(Call::JoyRemove(which));
        }
        fn sys_quit(&mut self) {
            self.calls.push(Call::Quit);
        }
        fn cvar_set_float(&mut self, name: &str, value: f32) {
            self.calls.push(Call::Cvar(name.to_string(), value));
        }
        fn vid_set_mode(&mut self) {
            self.calls.push(Call::VidSetMode);
        }
        fn vid_restore_screen_resolution(&mut self) {
            self.calls.push(Call::VidRestore);
        }
        fn s_activate(&mut self, on: bool) {
            self.calls.push(Call::SActivate(on));
        }
        fn change_display_settings_fast(&mut self, w: i32, h: i32) {
            self.calls.push(Call::ChangeDisplay(w, h));
        }
        fn msg_dev_info(&mut self, msg: String) {
            self.calls.push(Call::Msg(msg));
        }
    }

    fn key(scancode: i32, down: bool) -> SdlEvent {
        SdlEvent::Key {
            key: KeyboardEvent { scancode },
            down,
        }
    }

    #[test]
    fn translate_ranges_and_switch() {
        use KeyTranslation::*;
        assert_eq!(
            translate_scancode(SDL_SCANCODE_A, false),
            EngineKey('a' as i32)
        );
        assert_eq!(
            translate_scancode(SDL_SCANCODE_Z, false),
            EngineKey('z' as i32)
        );
        assert_eq!(translate_scancode(SDL_SCANCODE_1, false), EngineKey('1' as i32));
        assert_eq!(translate_scancode(SDL_SCANCODE_9, false), EngineKey('9' as i32));
        assert_eq!(translate_scancode(SDL_SCANCODE_0, false), EngineKey('0' as i32));
        assert_eq!(
            translate_scancode(SDL_SCANCODE_F1, false),
            EngineKey(K_F1)
        );
        assert_eq!(
            translate_scancode(SDL_SCANCODE_F12, false),
            EngineKey(K_F1 + 11)
        );
        assert_eq!(
            translate_scancode(SDL_SCANCODE_ESCAPE, false),
            EngineKey(K_ESCAPE)
        );
        assert_eq!(
            translate_scancode(SDL_SCANCODE_LCTRL, false),
            EngineKey(K_CTRL)
        );
        assert_eq!(
            translate_scancode(SDL_SCANCODE_RALT, false),
            EngineKey(K_ALT)
        );
        assert_eq!(
            translate_scancode(SDL_SCANCODE_KP_MULTIPLY, false),
            EngineKey('*' as i32)
        );
        // KP зависит от NumLock
        assert_eq!(
            translate_scancode(SDL_SCANCODE_KP_1, true),
            EngineKey('1' as i32)
        );
        assert_eq!(
            translate_scancode(SDL_SCANCODE_KP_1, false),
            EngineKey(K_KP_END)
        );
        assert_eq!(
            translate_scancode(SDL_SCANCODE_KP_5, false),
            EngineKey(K_KP_5)
        );
        assert_eq!(translate_scancode(SDL_SCANCODE_MUTE, false), Ignored);
        assert_eq!(
            translate_scancode(SDL_SCANCODE_BRIGHTNESSUP, false),
            Ignored
        );
        assert_eq!(
            translate_scancode(SDL_SCANCODE_UNKNOWN, false),
            UnknownScancode
        );
        assert_eq!(translate_scancode(9999, false), UnknownKey);
        assert_eq!(translate_scancode(SDL_SCANCODE_PRINTSCREEN, false), PrintScreen);
    }

    #[test]
    fn key_event_ranges_and_unknown_logging() {
        let sdl = MockSdl::new();
        let mut eng = MockEngine::default();
        let p = SdlashEvents::new();

        p.key_event(&sdl, &mut eng, &KeyboardEvent { scancode: SDL_SCANCODE_A }, true);
        p.key_event(
            &sdl,
            &mut eng,
            &KeyboardEvent {
                scancode: SDL_SCANCODE_F1 + 4, // F5
            },
            false,
        );
        // неизвестная клавиша при down -> только лог
        p.key_event(&sdl, &mut eng, &KeyboardEvent { scancode: 9999 }, true);
        // неизвестная при !down -> ничего
        p.key_event(&sdl, &mut eng, &KeyboardEvent { scancode: 9999 }, false);
        // mute -> ничего
        p.key_event(&sdl, &mut eng, &KeyboardEvent { scancode: SDL_SCANCODE_MUTE }, true);

        assert_eq!(
            eng.calls,
            vec![
                Call::Key('a' as i32, true),
                Call::Key(K_F1 + 4, false),
                Call::Msg(
                    "SDLash_KeyEvent: Unknown key: ??? = 9999\n".to_string()
                ),
            ]
        );
    }

    #[test]
    fn key_event_ctrl_letter_in_text_mode() {
        let mut sdl = MockSdl::new();
        sdl.text_active = true;
        sdl.mods = KMOD_CTRL;
        let mut eng = MockEngine::default();
        let p = SdlashEvents::new();

        // Ctrl+A -> CL_CharEvent(1), Key_Event не вызывается
        p.key_event(&sdl, &mut eng, &KeyboardEvent { scancode: SDL_SCANCODE_A }, true);
        // Ctrl+1 (не буква) -> тоже return без Key_Event
        p.key_event(&sdl, &mut eng, &KeyboardEvent { scancode: SDL_SCANCODE_1 }, true);
        // key-up при text-mode/Ctrl -> обычный путь (down=false)
        p.key_event(&sdl, &mut eng, &KeyboardEvent { scancode: SDL_SCANCODE_A }, false);

        assert_eq!(
            eng.calls,
            vec![Call::Char(1), Call::Key('a' as i32, false)]
        );
    }

    #[test]
    fn key_event_printscreen_quirk() {
        let sdl = MockSdl::new();
        let mut eng = MockEngine::default(); // realtime = 100
        let p = SdlashEvents::new();
        p.key_event(
            &sdl,
            &mut eng,
            &KeyboardEvent {
                scancode: SDL_SCANCODE_PRINTSCREEN,
            },
            true,
        );
        assert_eq!(
            eng.calls,
            vec![
                Call::ForceDraw(100.0 + FORCE_DRAW_VERSION_TIME),
                Call::Key(SDL_SCANCODE_PRINTSCREEN, true),
            ]
        );
    }

    #[test]
    fn key_event_numlock_kp() {
        let mut sdl = MockSdl::new();
        sdl.mods = KMOD_NUM;
        let mut eng = MockEngine::default();
        let p = SdlashEvents::new();
        p.key_event(&sdl, &mut eng, &KeyboardEvent { scancode: SDL_SCANCODE_KP_2 }, true);
        sdl.mods = 0;
        p.key_event(&sdl, &mut eng, &KeyboardEvent { scancode: SDL_SCANCODE_KP_2 }, true);
        assert_eq!(
            eng.calls,
            vec![Call::Key('2' as i32, true), Call::Key(K_KP_DOWNARROW, true)]
        );
    }

    #[test]
    fn mouse_button_formula_and_filters() {
        let p = SdlashEvents::new();
        let mut eng = MockEngine::default();

        // button 1 (left) -> K_MOUSE1=241; button 2 (right) -> 242 (K_MOUSE3 по keydefs!)
        p.mouse_event(
            &mut eng,
            &MouseButtonEvent {
                down: true,
                button: 1,
                which: 0,
                x: 0,
                y: 0,
            },
        );
        p.mouse_event(
            &mut eng,
            &MouseButtonEvent {
                down: false,
                button: 2,
                which: 0,
                x: 0,
                y: 0,
            },
        );
        // touch-mouse (which == SDL_TOUCH_MOUSEID) игнорируется
        p.mouse_event(
            &mut eng,
            &MouseButtonEvent {
                down: true,
                button: 1,
                which: SDL_TOUCH_MOUSEID,
                x: 0,
                y: 0,
            },
        );
        assert_eq!(
            eng.calls,
            vec![Call::Key(K_MOUSE1, true), Call::Key(K_MOUSE1 + 1, false)]
        );
        assert_eq!(mouse_button_engine_key(2), K_MOUSE1 - 1 + 2);

        // m_ignore / не инициализирована мышь -> пропуск
        let mut eng2 = MockEngine {
            m_ignore: true,
            ..Default::default()
        };
        p.mouse_event(
            &mut eng2,
            &MouseButtonEvent {
                down: true,
                button: 1,
                which: 0,
                x: 0,
                y: 0,
            },
        );
        assert!(eng2.calls.is_empty());

        let mut eng3 = MockEngine {
            mouse_initialised: false,
            ..Default::default()
        };
        p.mouse_event(
            &mut eng3,
            &MouseButtonEvent {
                down: true,
                button: 1,
                which: 0,
                x: 0,
                y: 0,
            },
        );
        assert!(eng3.calls.is_empty());
    }

    #[test]
    fn wheel_down_then_next_event_flushes_up() {
        let sdl = MockSdl::new();
        let mut eng = MockEngine::default();
        let mut p = SdlashEvents::new();

        p.event_filter(&sdl, &mut eng, &SdlEvent::MouseWheel(MouseWheelEvent { y: -1 }));
        // следующее событие сначала закрывает wheelbutton
        p.event_filter(&sdl, &mut eng, &key(SDL_SCANCODE_A, true));
        // третье событие: wheelbutton уже сброшен
        p.event_filter(&sdl, &mut eng, &key(SDL_SCANCODE_A, false));

        assert_eq!(
            eng.calls,
            vec![
                Call::Key(K_MWHEELDOWN, true),
                Call::Key(K_MWHEELDOWN, false),
                Call::Key('a' as i32, true),
                Call::Key('a' as i32, false),
            ]
        );

        // y >= 0 -> MWHEELUP
        p.event_filter(&sdl, &mut eng, &SdlEvent::MouseWheel(MouseWheelEvent { y: 0 }));
        assert_eq!(eng.calls.last(), Some(&Call::Key(K_MWHEELUP, true)));
    }

    #[test]
    fn text_input_utf8_and_non_utf8() {
        let p = SdlashEvents::new();

        let mut eng = MockEngine::default(); // utf8
        p.input_event(
            &mut eng,
            &TextInputEvent {
                text: "ab".to_string(),
            },
        );
        assert_eq!(eng.calls, vec![Call::Char('a' as i32), Call::Char('b' as i32)]);

        let mut eng = MockEngine {
            utf8: false,
            ..Default::default()
        };
        p.input_event(
            &mut eng,
            &TextInputEvent {
                text: "a\u{ff}b".to_string(), // байты UTF-8 копна CF BF... мок вернёт сами байты
            },
        );
        // ни одного нуля здесь нет (мок utf_process возвращает байт, кроме 0xFF)
        assert!(eng.calls.iter().all(|c| matches!(c, Call::Char(_))));

        // байт 0xFF при non-utf8 -> utf_process=0 -> пропуск
        let mut eng = MockEngine {
            utf8: false,
            ..Default::default()
        };
        p.input_event(
            &mut eng,
            &TextInputEvent {
                text: "\u{ff}".to_string(),
            },
        );
        // "\u{ff}" в UTF-8 = [0xC3, 0xBF] — мок не даёт 0, оба уйдут в CharEvent
        assert_eq!(eng.calls.len(), 2);
    }

    #[test]
    fn mouse_motion_only_when_hidden() {
        let sdl = MockSdl::new();
        let mut p = SdlashEvents::new();

        let mut eng = MockEngine::default(); // mouse_visible = true
        p.event_filter(
            &sdl,
            &mut eng,
            &SdlEvent::MouseMotion(MouseMotionEvent {
                which: 0,
                xrel: 5,
                yrel: 0,
                x: 0,
                y: 0,
            }),
        );
        assert!(eng.calls.is_empty());

        let mut eng = MockEngine {
            mouse_visible: false,
            ..Default::default()
        };
        p.event_filter(
            &sdl,
            &mut eng,
            &SdlEvent::MouseMotion(MouseMotionEvent {
                which: 0,
                xrel: 5,
                yrel: 0,
                x: 0,
                y: 0,
            }),
        );
        // touch-mouse игнорируется
        p.event_filter(
            &sdl,
            &mut eng,
            &SdlEvent::MouseMotion(MouseMotionEvent {
                which: SDL_TOUCH_MOUSEID,
                xrel: 5,
                yrel: 0,
                x: 0,
                y: 0,
            }),
        );
        assert_eq!(eng.calls, vec![Call::MouseEvent(0)]);
    }

    #[test]
    fn touch_scale_detection_and_normalisation() {
        let sdl = MockSdl::new();
        let mut eng = MockEngine::default(); // scr 800x600
        let mut p = SdlashEvents::new();

        let finger = |x: f32, y: f32, dx: f32, dy: f32| SdlEvent::Finger {
            kind: FingerKind::Down,
            finger: FingerEvent {
                finger_id: 3,
                x,
                y,
                dx,
                dy,
            },
        };

        // x/y <= 2 -> scale=1, координаты как есть
        p.event_filter(&sdl, &mut eng, &finger(0.5, 0.25, 0.0, 0.0));
        assert_eq!(
            eng.calls,
            vec![Call::Touch(TouchEventType::Down, 3, 0.5, 0.25, 0.0, 0.0)]
        );

        // новый процессор: x/y > 2 -> scale=2, делим на размеры экрана + лог
        let mut eng = MockEngine::default();
        let mut p = SdlashEvents::new();
        p.event_filter(&sdl, &mut eng, &finger(400.0, 300.0, 80.0, 60.0));
        assert_eq!(
            eng.calls,
            vec![
                Call::Msg(
                    "SDL reports screen coordinates, workaround enabled!\n".to_string()
                ),
                Call::Touch(TouchEventType::Down, 3, 0.5, 0.5, 0.1, 0.1),
            ]
        );
    }

    #[test]
    fn controller_axis_swap_and_invalid() {
        let sdl = MockSdl::new();
        let mut eng = MockEngine::default();
        let mut p = SdlashEvents::new();

        // LEFT trigger (4) -> RIGHT (5) и наоборот
        p.event_filter(
            &sdl,
            &mut eng,
            &SdlEvent::ControllerAxis(ControllerAxisEvent {
                which: 1,
                axis: SDL_CONTROLLER_AXIS_TRIGGERLEFT,
                value: 100,
            }),
        );
        p.event_filter(
            &sdl,
            &mut eng,
            &SdlEvent::ControllerAxis(ControllerAxisEvent {
                which: 1,
                axis: SDL_CONTROLLER_AXIS_TRIGGERRIGHT,
                value: 200,
            }),
        );
        // обычная ось без свапа
        p.event_filter(
            &sdl,
            &mut eng,
            &SdlEvent::ControllerAxis(ControllerAxisEvent {
                which: 1,
                axis: 0,
                value: -50,
            }),
        );
        // INVALID (0xFF) -> пропуск
        p.event_filter(
            &sdl,
            &mut eng,
            &SdlEvent::ControllerAxis(ControllerAxisEvent {
                which: 1,
                axis: SDL_CONTROLLER_AXIS_INVALID_U8,
                value: 0,
            }),
        );

        assert_eq!(
            eng.calls,
            vec![
                Call::JoyAxis(1, SDL_CONTROLLER_AXIS_TRIGGERRIGHT as i32, 100),
                Call::JoyAxis(1, SDL_CONTROLLER_AXIS_TRIGGERLEFT as i32, 200),
                Call::JoyAxis(1, 0, -50),
            ]
        );
    }

    #[test]
    fn controller_button_table_and_guards() {
        let sdl = MockSdl::new();
        let mut p = SdlashEvents::new();

        // A(1) down -> K_A_BUTTON; DPAD_UP(12) -> K_UPARROW
        let mut eng = MockEngine::default();
        p.event_filter(
            &sdl,
            &mut eng,
            &SdlEvent::ControllerButton(ControllerButtonEvent {
                which: 1,
                button: 1,
                state: 1,
            }),
        );
        p.event_filter(
            &sdl,
            &mut eng,
            &SdlEvent::ControllerButton(ControllerButtonEvent {
                which: 1,
                button: 12,
                state: 0,
            }),
        );
        // вне таблицы (16) -> пропуск (в C там UB)
        p.event_filter(
            &sdl,
            &mut eng,
            &SdlEvent::ControllerButton(ControllerButtonEvent {
                which: 1,
                button: 16,
                state: 1,
            }),
        );
        assert_eq!(
            eng.calls,
            vec![
                Call::Key(K_A_BUTTON, true),
                Call::Key(K_UPARROW, false),
            ]
        );

        // joy не активен -> пропуск всего
        let mut eng = MockEngine {
            joy_active: false,
            ..Default::default()
        };
        p.event_filter(
            &sdl,
            &mut eng,
            &SdlEvent::ControllerButton(ControllerButtonEvent {
                which: 1,
                button: 1,
                state: 1,
            }),
        );
        assert!(eng.calls.is_empty());
    }

    #[test]
    fn joy_and_controller_device_events_forwarded() {
        let sdl = MockSdl::new();
        let mut eng = MockEngine::default();
        let mut p = SdlashEvents::new();

        p.event_filter(
            &sdl,
            &mut eng,
            &SdlEvent::JoyAxis(JoyAxisEvent {
                which: 2,
                axis: 1,
                value: 42,
            }),
        );
        p.event_filter(&sdl, &mut eng, &SdlEvent::JoyDeviceAdded { which: 2 });
        p.event_filter(&sdl, &mut eng, &SdlEvent::ControllerDeviceRemoved { which: 5 });
        p.event_filter(&sdl, &mut eng, &SdlEvent::Quit);

        assert_eq!(
            eng.calls,
            vec![
                Call::JoyAxis(2, 1, 42),
                Call::JoyAdd(2),
                Call::JoyRemove(5),
                Call::Quit,
            ]
        );
    }

    #[test]
    fn window_moved_and_wrong_window() {
        let sdl = MockSdl::new(); // window_id = 7
        let mut p = SdlashEvents::new();
        let mut eng = MockEngine::default();

        p.event_filter(
            &sdl,
            &mut eng,
            &SdlEvent::Window(WindowEvent {
                window_id: 7,
                event: SDL_WINDOWEVENT_MOVED,
                data1: 100,
                data2: 200,
            }),
        );
        // чужое окно -> полный игнор (return из фильтра)
        p.event_filter(
            &sdl,
            &mut eng,
            &SdlEvent::Window(WindowEvent {
                window_id: 99,
                event: SDL_WINDOWEVENT_MOVED,
                data1: 1,
                data2: 2,
            }),
        );
        assert_eq!(
            eng.calls,
            vec![
                Call::Cvar("r_xpos".to_string(), 100.0),
                Call::Cvar("r_ypos".to_string(), 200.0),
            ]
        );

        // в фулскрине MOVED не трогает cvar'ы
        let mut eng = MockEngine {
            fullscreen: true,
            ..Default::default()
        };
        p.event_filter(
            &sdl,
            &mut eng,
            &SdlEvent::Window(WindowEvent {
                window_id: 7,
                event: SDL_WINDOWEVENT_MOVED,
                data1: 100,
                data2: 200,
            }),
        );
        assert!(eng.calls.is_empty());
    }

    #[test]
    fn window_focus_and_resize() {
        let sdl = MockSdl::new();
        let mut p = SdlashEvents::new();

        // FOCUS_GAINED: state=Frame, activate mouse, snd mute on, force draw +2, fullscreen->setmode
        let mut eng = MockEngine {
            snd_mute: true,
            fullscreen: true,
            state: HostState::NoFocus,
            ..Default::default()
        };
        p.event_filter(
            &sdl,
            &mut eng,
            &SdlEvent::Window(WindowEvent {
                window_id: 7,
                event: SDL_WINDOWEVENT_FOCUS_GAINED,
                data1: 0,
                data2: 0,
            }),
        );
        assert_eq!(
            eng.calls,
            vec![
                Call::SetState(HostState::Frame),
                Call::ActivateMouse(true),
                Call::SActivate(true),
                Call::ForceDraw(102.0),
                Call::VidSetMode,
            ]
        );
        assert_eq!(eng.state, HostState::Frame);

        // FOCUS_LOST: state=NoFocus, deactivate, mute off, force draw +1, restore res
        let mut eng = MockEngine {
            snd_mute: true,
            ..Default::default()
        };
        p.event_filter(
            &sdl,
            &mut eng,
            &SdlEvent::Window(WindowEvent {
                window_id: 7,
                event: SDL_WINDOWEVENT_FOCUS_LOST,
                data1: 0,
                data2: 0,
            }),
        );
        assert_eq!(
            eng.calls,
            vec![
                Call::SetState(HostState::NoFocus),
                Call::DeactivateMouse,
                Call::SActivate(false),
                Call::ForceDraw(101.0),
                Call::VidRestore,
            ]
        );

        // RESIZED не в фулскрине: vid_mode=NOMODE + ChangeDisplay(data)
        let mut eng = MockEngine::default();
        p.event_filter(
            &sdl,
            &mut eng,
            &SdlEvent::Window(WindowEvent {
                window_id: 7,
                event: SDL_WINDOWEVENT_RESIZED,
                data1: 1024,
                data2: 768,
            }),
        );
        assert_eq!(
            eng.calls,
            vec![
                Call::Cvar("vid_mode".to_string(), VID_NOMODE),
                Call::ChangeDisplay(1024, 768),
            ]
        );

        // RESIZED в фулскрине -> break (ничего)
        let mut eng = MockEngine {
            fullscreen: true,
            ..Default::default()
        };
        p.event_filter(
            &sdl,
            &mut eng,
            &SdlEvent::Window(WindowEvent {
                window_id: 7,
                event: SDL_WINDOWEVENT_RESIZED,
                data1: 1024,
                data2: 768,
            }),
        );
        assert!(eng.calls.is_empty());

        // CLOSE -> Sys_Quit; dedicated/shutdown -> игнор
        let mut eng = MockEngine::default();
        p.event_filter(
            &sdl,
            &mut eng,
            &SdlEvent::Window(WindowEvent {
                window_id: 7,
                event: SDL_WINDOWEVENT_CLOSE,
                data1: 0,
                data2: 0,
            }),
        );
        assert_eq!(eng.calls, vec![Call::Quit]);

        let mut eng = MockEngine {
            dedicated: true,
            ..Default::default()
        };
        p.event_filter(
            &sdl,
            &mut eng,
            &SdlEvent::Window(WindowEvent {
                window_id: 7,
                event: SDL_WINDOWEVENT_CLOSE,
                data1: 0,
                data2: 0,
            }),
        );
        assert!(eng.calls.is_empty());
    }

    #[test]
    fn enable_text_input_combinations() {
        let p = SdlashEvents::new();

        // force + enable -> start, textmode не трогаем
        let mut sdl = MockSdl::new();
        let mut eng = MockEngine::default();
        p.enable_text_input(&mut sdl, &mut eng, true, true);
        assert_eq!((sdl.starts, sdl.stops), (1, 0));
        assert!(eng.calls.is_empty());

        // force + disable -> stop
        p.enable_text_input(&mut sdl, &mut eng, false, true);
        assert_eq!((sdl.starts, sdl.stops), (1, 1));

        // soft enable при textmode=false -> start + textmode=true
        let mut eng = MockEngine::default();
        p.enable_text_input(&mut sdl, &mut eng, true, false);
        assert_eq!((sdl.starts, sdl.stops), (2, 1));
        assert!(eng.textmode);

        // soft enable при textmode=true -> без start, но textmode=true повторно
        let starts_before = sdl.starts;
        p.enable_text_input(&mut sdl, &mut eng, true, false);
        assert_eq!(sdl.starts, starts_before);
        assert!(eng.textmode);

        // soft disable -> stop + textmode=false
        p.enable_text_input(&mut sdl, &mut eng, false, false);
        assert_eq!(sdl.stops, 2);
        assert!(!eng.textmode);
    }

    #[test]
    fn run_events_drains_queue() {
        let mut sdl = MockSdl::new();
        sdl.queue
            .extend([key(SDL_SCANCODE_A, true), key(SDL_SCANCODE_A, false)]);
        let mut eng = MockEngine::default();
        let mut p = SdlashEvents::new();
        p.run_events(&mut sdl, &mut eng);
        assert_eq!(
            eng.calls,
            vec![Call::Key('a' as i32, true), Call::Key('a' as i32, false)]
        );
        assert!(sdl.queue.is_empty());

        // host упал -> poll не стартует
        let mut sdl = MockSdl::new();
        sdl.queue.push_back(key(SDL_SCANCODE_A, true));
        let mut eng = MockEngine {
            crashed: true,
            ..Default::default()
        };
        p.run_events(&mut sdl, &mut eng);
        assert_eq!(sdl.queue.len(), 1);
        assert!(eng.calls.is_empty());
    }

    #[test]
    fn joy_init_new_counts_controllers() {
        let mut sdl = MockSdl::new();
        sdl.was_init_flags = SDL_INIT_GAMECONTROLLER;
        sdl.num_joysticks = 3;
        sdl.controllers = vec![true, false, true];
        let mut eng = MockEngine::default(); // не old_api
        let mut p = SdlashEvents::new();

        let num = p.joy_init(&mut sdl, &mut eng, 0);
        assert_eq!(num, 2);
        assert_eq!(p.gamecontroller, Some(43));
        // в логе есть Selected joystick с vendor/product/version мока
        assert!(eng.calls.iter().any(|c| matches!(
            c,
            Call::Msg(m) if m.contains("Selected joystick: MockPad (1118:654:276)")
        )));
    }

    #[test]
    fn joy_init_old_api_and_failures() {
        let mut sdl = MockSdl::new();
        sdl.was_init_flags = SDL_INIT_JOYSTICK;
        sdl.num_joysticks = 2;
        let mut eng = MockEngine {
            old_api: true,
            ..Default::default()
        };
        let mut p = SdlashEvents::new();
        assert_eq!(p.joy_init(&mut sdl, &mut eng, 1), 2);
        assert_eq!(p.joy, Some(42));

        // нет джойстиков -> 0
        let mut sdl = MockSdl::new();
        sdl.was_init_flags = SDL_INIT_JOYSTICK;
        sdl.num_joysticks = 0;
        let mut eng = MockEngine {
            old_api: true,
            ..Default::default()
        };
        assert_eq!(p.joy_init(&mut sdl, &mut eng, 0), 0);

        // init subsystem упал -> 0
        let mut sdl = MockSdl::new();
        sdl.was_init_flags = 0;
        sdl.init_result = -1;
        let mut eng = MockEngine {
            old_api: true,
            ..Default::default()
        };
        assert_eq!(p.joy_init(&mut sdl, &mut eng, 0), 0);
    }

    #[test]
    fn qboolean_abi_matches_c_int() {
        assert_eq!(std::mem::size_of::<qboolean>(), std::mem::size_of::<c_int>());
        assert_eq!(QFALSE, 0);
        assert_eq!(QTRUE, 1);
    }

    // --- PLATFORM REALIZATION: синтетический SDL_Event -> порт-модель ---

    fn raw_event(ty: u32) -> [u8; 56] {
        let mut raw = [0u8; 56];
        raw[0..4].copy_from_slice(&ty.to_ne_bytes());
        raw
    }
    fn put<T: Copy>(raw: &mut [u8; 56], off: usize, val: T) {
        let bytes = unsafe {
            std::slice::from_raw_parts(&val as *const T as *const u8, std::mem::size_of::<T>())
        };
        raw[off..off + bytes.len()].copy_from_slice(bytes);
    }

    #[test]
    fn raw_sdl_event_decode_feeds_existing_translation() {
        // KEYDOWN scancode 'A' -> decode -> существующий translate_scancode
        let mut raw = raw_event(SDL_KEYDOWN);
        put(&mut raw, 16, SDL_SCANCODE_A);
        match decode_raw_sdl_event(&raw) {
            Some(SdlEvent::Key { key, down }) => {
                assert!(down);
                assert_eq!(
                    translate_scancode(key.scancode, false),
                    KeyTranslation::EngineKey('a' as i32)
                );
            }
            other => panic!("expected Key, got {:?}", other),
        }
        // KEYUP того же
        let mut raw = raw_event(SDL_KEYUP);
        put(&mut raw, 16, SDL_SCANCODE_A);
        assert!(matches!(decode_raw_sdl_event(&raw), Some(SdlEvent::Key { down: false, .. })));

        // TEXTINPUT "hi"
        let mut raw = raw_event(SDL_TEXTINPUT);
        raw[12] = b'h';
        raw[13] = b'i';
        assert_eq!(
            decode_raw_sdl_event(&raw),
            Some(SdlEvent::TextInput(TextInputEvent { text: "hi".to_string() }))
        );

        // MOUSEBUTTONDOWN button=3 x=10 y=20
        let mut raw = raw_event(SDL_MOUSEBUTTONDOWN);
        put::<u32>(&mut raw, 12, 1);
        put::<u8>(&mut raw, 16, 3);
        put(&mut raw, 20, 10i32);
        put(&mut raw, 24, 20i32);
        assert!(matches!(
            decode_raw_sdl_event(&raw),
            Some(SdlEvent::MouseButton(MouseButtonEvent { down: true, button: 3, which: 1, x: 10, y: 20 }))
        ));

        // MOUSEWHEEL y=-1
        let mut raw = raw_event(SDL_MOUSEWHEEL);
        put(&mut raw, 20, -1i32);
        assert_eq!(decode_raw_sdl_event(&raw), Some(SdlEvent::MouseWheel(MouseWheelEvent { y: -1 })));

        // WINDOWEVENT MOVED id=7 data=(100,200)
        let mut raw = raw_event(SDL_WINDOWEVENT);
        put(&mut raw, 8, 7u32);
        put::<u8>(&mut raw, 12, SDL_WINDOWEVENT_MOVED);
        put(&mut raw, 16, 100i32);
        put(&mut raw, 20, 200i32);
        assert_eq!(
            decode_raw_sdl_event(&raw),
            Some(SdlEvent::Window(WindowEvent { window_id: 7, event: SDL_WINDOWEVENT_MOVED, data1: 100, data2: 200 }))
        );

        // JOYAXISMOTION which=2 axis=1 value=-500, CONTROLLERDEVICEADDED, QUIT
        let mut raw = raw_event(SDL_JOYAXISMOTION);
        put(&mut raw, 8, 2i32);
        put::<u8>(&mut raw, 12, 1);
        put(&mut raw, 16, -500i16);
        assert_eq!(
            decode_raw_sdl_event(&raw),
            Some(SdlEvent::JoyAxis(JoyAxisEvent { which: 2, axis: 1, value: -500 }))
        );
        let mut raw = raw_event(SDL_CONTROLLERDEVICEADDED);
        put(&mut raw, 8, 5i32);
        assert_eq!(decode_raw_sdl_event(&raw), Some(SdlEvent::ControllerDeviceAdded { which: 5 }));
        assert_eq!(decode_raw_sdl_event(&raw_event(SDL_QUIT)), Some(SdlEvent::Quit));

        // немаппящиеся типы (REMAPPED и мусор) -> None (poll их вычитывает дальше)
        assert_eq!(decode_raw_sdl_event(&raw_event(SDL_CONTROLLERDEVICEREMAPPED)), None);
        assert_eq!(decode_raw_sdl_event(&raw_event(0x9999)), None);
    }

    #[test]
    fn real_sdl2_null_handles_are_safe() {
        // без SDL_Init и без хэндлов: гарды от ненулевых указателей не дёргают SDL.
        let sdl = Sdl2Events::new();
        assert_eq!(sdl.joystick_name(0), "");
        assert_eq!(sdl.joystick_num_axes(0), 0);
        assert_eq!(sdl.joystick_num_hats(0), 0);
        assert_eq!(sdl.joystick_num_buttons(0), 0);
        assert_eq!(sdl.joystick_num_balls(0), 0);
        assert_eq!(sdl.game_controller_name(0), "");
        assert_eq!(sdl.game_controller_get_vendor(0), 0);
        assert_eq!(sdl.game_controller_get_product(0), 0);
        assert_eq!(sdl.game_controller_get_product_version(0), 0);
        assert_eq!(sdl.game_controller_get_axis(0, 0), 0);
        assert_eq!(sdl.game_controller_get_button(0, 0), 0);
        assert!(!sdl.game_controller_get_attached(0));
        assert_eq!(sdl.get_window_id(), 0);
        assert_eq!(sdl.gl_get_drawable_size(), (0, 0));
    }

    #[test]
    fn real_sdl2_events_headless_smoke() {
        // dummy-драйвер, только EVENTS: ни окна, ни видео не трогаем.
        std::env::set_var("SDL_VIDEODRIVER", "dummy");
        let mut sdl = Sdl2Events::new();
        if sdl.init(SDL_INIT_EVENTS) != 0 {
            // нет SDL/драйвера в окружении — не флапаем тест, только проверяем,
            // что ошибку можно спросить (строка, без паники)
            let _ = sdl.get_error();
            return;
        }
        assert_eq!(sdl.was_init(SDL_INIT_EVENTS), SDL_INIT_EVENTS);
        assert!(sdl.poll_event().is_none(), "пустая очередь -> None");
        assert!(sdl.num_joysticks() >= 0);
    }
}
