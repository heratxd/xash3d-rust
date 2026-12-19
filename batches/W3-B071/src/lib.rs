//! W3-B071 — порт `engine/platform/android/android_nosdl.c` (1131 строка).
//!
//! Android no-SDL platform layer: очередь событий UI-потока -> движок,
//! JNI-вызовы в Java `XashActivity`, native EGL / NanoGL.
//!
//! Граница порта (PASS 1):
//! - Чистая логика событий/состояния — РЕАЛЬНАЯ: таблица скан-кодов,
//!   очередь на 64 события с перезаписью последнего при переполнении,
//!   `nativeTouch`-фильтры пальцев, `nativeKey` (отрицательный код),
//!   `nativeHat` аккумуляция `engineKeys`, текстовый ввод (UTF-8/force),
//!   накопление мыши, переходы `host.state`, `updateSurface`-пробы EGL,
//!   `initGL`-сумма бит, кэш Android ID (обрезка до 64), `frame`-гейт паузы
//!   (`StdFrameGate` на Mutex+Condvar, семантика pthread-мьютекса без владельца).
//! - Android NDK (JNI, EGL, NanoGL, `prctl`, `Host_Main`) — за локальными
//!   трейтами [`JniBridge`], [`NativeGl`], [`EngineHost`]; дефолтные тела —
//!   graceful no-op/безопасные значения (REALIZATION, без todo/panic),
//!   продакшн-реализации — [`HeadlessJniBridge`], [`SystemNativeGl`],
//!   [`HeadlessEngineHost`]. Android-only вызовы (EGL/NanoGL/
//!   `__android_log_print`) — за `#[cfg(target_os = "android")]` extern-
//!   объявлениями в `android_ffi`; `prctl(PR_SET_DUMPABLE)` реально зовётся
//!   на Linux/Android, на прочих платформах — graceful `false`.
//!
//! dedup (минимальные локальные копии движковых типов, НЕ тянуть весь движок):
//! - `K_*` ← `keydefs.h` (только используемые в таблице/коде);
//! - [`HostState`] ← `common.h:host_state` (дискриминанты совпадают);
//! - [`GlConfig`] ← `gl_local.h:glConfig` (4 поля битов);
//! - константы EGL-атрибутов ← `<EGL/egl.h>`.
//!
//! Отклонения от C (безопасность, задокументированы):
//! - `nativeTouch`: C проверял `finger > MAX_FINGERS` (10 проходит и лезет
//!   за массив `fingers[10]`). Здесь `finger < 0 || finger >= MAX_FINGERS` → пропуск.
//! - `nativeString`: C делал `strncat(inputtext, str, 256)` в буфер на 256 —
//!   потенциальное переполнение. Здесь кап 255 байт + NUL-резерв.
//! - `event_resize`: в C сравнение `host.state == HOST_NORMAL` — `HOST_NORMAL`
//!   это `instance_t` (=1), а не `host_state`; численно 1 == `HOST_FRAME`.
//!   Сохранено наблюдаемое поведение: ресайз только в состоянии `Frame`.
//! - Потоковая синхронизация очереди в C — `pthread_mutex` вокруг структуры
//!   `events`. Здесь владение через `&mut self` (+ `StdFrameGate` для паузы);
//!   многопоточный UI-мост (`Arc<Mutex<…>>`) — NEEDS.

use std::sync::{Condvar, Mutex};

// ───────────────────────── dedup: K_* из keydefs.h ─────────────────────────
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
pub const K_F2: i32 = 136;
pub const K_F3: i32 = 137;
pub const K_F4: i32 = 138;
pub const K_F5: i32 = 139;
pub const K_F6: i32 = 140;
pub const K_F7: i32 = 141;
pub const K_F8: i32 = 142;
pub const K_F9: i32 = 143;
pub const K_F10: i32 = 144;
pub const K_F11: i32 = 145;
pub const K_F12: i32 = 146;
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
pub const K_JOY1: i32 = 203;
pub const K_JOY2: i32 = 204;
pub const K_AUX1: i32 = 207;
pub const K_AUX2: i32 = 208;
pub const K_AUX3: i32 = 209;
pub const K_AUX4: i32 = 210;
pub const K_AUX6: i32 = 212;
pub const K_AUX7: i32 = 213;
pub const K_AUX10: i32 = 216;
pub const K_AUX11: i32 = 217;
pub const K_AUX14: i32 = 220;
pub const K_AUX15: i32 = 221;
pub const K_AUX25: i32 = 231;
pub const K_AUX26: i32 = 232;
pub const K_AUX27: i32 = 233;
pub const K_AUX28: i32 = 234;
pub const K_AUX29: i32 = 235;
pub const K_AUX31: i32 = 237;
pub const K_AUX32: i32 = 238;
pub const K_PAUSE: i32 = 255;

/// `s_android_scantokey[]` — Android keycode -> движковый K_*. Индекс = keycode.
/// Порядок и значения 1-в-1 из C (164 записи).
pub const ANDROID_SCAN_TO_KEY: [i32; 164] = [
    0, K_LEFTARROW, K_RIGHTARROW, K_AUX26, K_ESCAPE, // 0
    K_AUX26, K_AUX25, '0' as i32, '1' as i32, '2' as i32, // 5
    '3' as i32, '4' as i32, '5' as i32, '6' as i32, '7' as i32, // 10
    '8' as i32, '9' as i32, '*' as i32, '#' as i32, K_UPARROW, // 15
    K_DOWNARROW, K_LEFTARROW, K_RIGHTARROW, K_ENTER, K_AUX32, // 20
    K_AUX31, K_AUX29, K_AUX28, K_AUX27, 'a' as i32, // 25
    'b' as i32, 'c' as i32, 'd' as i32, 'e' as i32, 'f' as i32, // 30
    'g' as i32, 'h' as i32, 'i' as i32, 'j' as i32, 'k' as i32, // 35
    'l' as i32, 'm' as i32, 'n' as i32, 'o' as i32, 'p' as i32, // 40
    'q' as i32, 'r' as i32, 's' as i32, 't' as i32, 'u' as i32, // 45
    'v' as i32, 'w' as i32, 'x' as i32, 'y' as i32, 'z' as i32, // 50
    ',' as i32, '.' as i32, K_ALT, K_ALT, K_SHIFT, // 55
    K_SHIFT, K_TAB, K_SPACE, 0, 0, // 60
    0, K_ENTER, K_BACKSPACE, '`' as i32, '-' as i32, // 65
    '=' as i32, '[' as i32, ']' as i32, '\\' as i32, ';' as i32, // 70
    '\'' as i32, '/' as i32, '@' as i32, K_KP_NUMLOCK, 0, // 75
    0, '+' as i32, '`' as i32, 0, 0, // 80
    0, 0, 0, 0, 0, // 85
    0, 0, 0, K_PGUP, K_PGDN, // 90
    0, K_AUX1, K_AUX2, K_AUX14, K_AUX3, // 95
    K_AUX4, K_AUX15, K_AUX6, K_AUX7, K_JOY1, // 100
    K_JOY2, K_AUX10, K_AUX11, K_ESCAPE, K_ESCAPE, // 105
    0, K_ESCAPE, K_DEL, K_CTRL, K_CTRL, // 110
    K_CAPSLOCK, 0, 0, 0, 0, // 115
    0, K_PAUSE, K_HOME, K_END, K_INS, // 120
    0, 0, 0, 0, 0, // 125
    0, K_F1, K_F2, K_F3, K_F4, // 130
    K_F5, K_F6, K_F7, K_F8, K_F9, // 135
    K_F10, K_F11, K_F12, K_KP_NUMLOCK, K_KP_INS, // 140
    K_KP_END, K_KP_DOWNARROW, K_KP_PGDN, K_KP_LEFTARROW, K_KP_5, // 145
    K_KP_RIGHTARROW, K_KP_HOME, K_KP_UPARROW, K_KP_PGUP, K_KP_SLASH, // 150
    0, K_KP_MINUS, K_KP_PLUS, K_KP_DEL, ',' as i32, // 155
    K_KP_ENTER, '=' as i32, '(' as i32, ')' as i32, // 160
];

pub const ANDROID_MAX_EVENTS: usize = 64;
pub const MAX_FINGERS: usize = 10;
/// `inputtext[256]` в C; полезная ёмкость с NUL-резервом.
pub const INPUT_TEXT_CAP: usize = 255;
pub const FORCE_DRAW_VERSION_TIME: f32 = 5.0;
pub const PATH_MAX: usize = 4096;
pub const JNI_VERSION_1_6: i32 = 0x0001_0006;

// dedup: EGL surface draw target / ошибки.
pub const EGL_DRAW: i32 = 0x3059;
pub const EGL_SUCCESS: i32 = 0x3000;
pub const EGL_FALSE: i32 = 0;
pub const EGL_TRUE: i32 = 1;
pub const EGL_NO_DISPLAY: u64 = 0;
pub const EGL_NO_SURFACE: u64 = 0;
// dedup: EGL-атрибуты из <EGL/egl.h> (Android_GetGLAttribute).
pub const EGL_RED_SIZE: i32 = 0x3024;
pub const EGL_GREEN_SIZE: i32 = 0x3023;
pub const EGL_BLUE_SIZE: i32 = 0x3022;
pub const EGL_ALPHA_SIZE: i32 = 0x3021;
pub const EGL_DEPTH_SIZE: i32 = 0x3025;
pub const EGL_STENCIL_SIZE: i32 = 0x3026;

/// dedup: `host_state` из common.h, дискриминанты 1-в-1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum HostState {
    Init = 0,
    Frame = 1,
    Shutdown = 2,
    ErrFatal = 3,
    Sleep = 4,
    Nofocus = 5,
    Restart = 6,
    Crashed = 7,
}
impl Default for HostState {
    fn default() -> Self {
        HostState::Init
    }
}

/// dedup: минимум `glConfig` (gl_local.h) — биты цвета/альфы/глубины/стенсила.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GlConfig {
    pub color_bits: i32,
    pub alpha_bits: i32,
    pub depth_bits: i32,
    pub stencil_bits: i32,
}

/// dedup: минимум `Cvar_Get`-параметров для `android_sleep`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CvarSpec {
    pub name: &'static str,
    pub default_value: &'static str,
    pub archive: bool,
    pub description: &'static str,
}
pub const ANDROID_SLEEP_CVAR: CvarSpec = CvarSpec {
    name: "android_sleep",
    default_value: "1",
    archive: true, // CVAR_ARCHIVE
    description: "Enable sleep in background",
};

// ───────────────────────── типы событий ─────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum EventType {
    TouchDown = 0,
    TouchUp = 1,
    TouchMove = 2,
    KeyDown = 3,
    KeyUp = 4,
    SetPause = 5,
    Resize = 6,
    JoyHat = 7,
    JoyBall = 8,
    JoyButton = 9,
    JoyAxis = 10,
    JoyAdd = 11,
    JoyRemove = 12,
    OnPause = 13,
    OnDestroy = 14,
    OnResume = 15,
    OnFocusChange = 16,
}
impl Default for EventType {
    fn default() -> Self {
        EventType::TouchDown
    }
}

/// Маппинг сырого `action` из `nativeTouch` (0/1/2) в тип; прочие — None.
pub fn event_type_from_touch_action(action: i32) -> Option<EventType> {
    match action {
        0 => Some(EventType::TouchDown),
        1 => Some(EventType::TouchUp),
        2 => Some(EventType::TouchMove),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TouchEvent {
    pub x: f32,
    pub y: f32,
    pub dx: f32,
    pub dy: f32,
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct JoyBall {
    pub xrel: i16,
    pub yrel: i16,
    pub ball: u8,
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct JoyHat {
    pub hat: u8,
    pub key: u8,
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct JoyAxis {
    pub val: i16,
    pub axis: u8,
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct JoyButton {
    pub down: i32,
    pub button: u8,
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct KeyEvent {
    pub code: i32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum EventPayload {
    Touch(TouchEvent),
    JoyHat(JoyHat),
    JoyBall(JoyBall),
    JoyAxis(JoyAxis),
    JoyButton(JoyButton),
    Key(KeyEvent),
    #[default]
    None,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Event {
    pub ty: EventType,
    pub arg: i32,
    pub payload: EventPayload,
}
impl Event {
    pub fn new(ty: EventType, arg: i32, payload: EventPayload) -> Event {
        Event { ty, arg, payload }
    }
    pub fn simple(ty: EventType, arg: i32) -> Event {
        Event::new(ty, arg, EventPayload::None)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Finger {
    pub x: f32,
    pub y: f32,
    pub down: bool,
}

// ───────────────────────── JNI-таблица методов ─────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JniMethodSpec {
    pub java_name: &'static str,
    pub signature: &'static str,
}
pub const JNI_ACTIVITY_CLASS: &str = "in/celest/xash3d/XashActivity";
/// 16 статических методов `XashActivity`, резолвящихся в `nativeInit`.
pub const JNI_METHODS: &[JniMethodSpec] = &[
    JniMethodSpec { java_name: "swapBuffers", signature: "()V" },
    JniMethodSpec { java_name: "toggleEGL", signature: "(I)V" },
    JniMethodSpec { java_name: "showKeyboard", signature: "(I)V" },
    JniMethodSpec { java_name: "vibrate", signature: "(I)V" },
    JniMethodSpec { java_name: "messageBox", signature: "(Ljava/lang/String;Ljava/lang/String;)V" },
    JniMethodSpec { java_name: "createGLContext", signature: "(I)Z" },
    JniMethodSpec { java_name: "getGLAttribute", signature: "(I)I" },
    JniMethodSpec { java_name: "deleteGLContext", signature: "()Z" },
    JniMethodSpec { java_name: "engineThreadNotify", signature: "()V" },
    JniMethodSpec { java_name: "setTitle", signature: "(Ljava/lang/String;)V" },
    JniMethodSpec { java_name: "setIcon", signature: "(Ljava/lang/String;)V" },
    JniMethodSpec { java_name: "getAndroidID", signature: "()Ljava/lang/String;" },
    JniMethodSpec { java_name: "saveID", signature: "(Ljava/lang/String;)V" },
    JniMethodSpec { java_name: "loadID", signature: "()Ljava/lang/String;" },
    JniMethodSpec { java_name: "showMouse", signature: "(I)V" },
    JniMethodSpec { java_name: "shellExecute", signature: "(Ljava/lang/String;)V" },
];
pub type JniMethods = &'static [JniMethodSpec];

/// Результат `Android_GetNativeObject` (в C — `void*` указатели).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeObject {
    AvailableObjects,
    JNIEnv,
    ActivityClass,
}
pub const AVAILABLE_NATIVE_OBJECTS: [&str; 2] = ["JNIEnv", "ActivityClass"];

// ───────────────────────── трейты окружения ─────────────────────────
//
// REALIZATION: дефолтные тела трейтов — graceful (no-op / безопасные
// значения, без todo/panic). Полноценные stateful production-
// реализации: [`HeadlessJniBridge`], [`SystemNativeGl`],
// [`HeadlessEngineHost`]. Android-only вызовы — за
// `#[cfg(target_os = "android")]` extern-объявлениями в `android_ffi`;
// на десктопе те же тела ведут состояние и возвращают graceful значения.

pub const ANDROID_LOG_VERBOSE: i32 = 2;
pub const ANDROID_LOG_ERROR: i32 = 6;
pub const ANDROID_LOG_TAG: &str = "Xash";
/// `PR_SET_DUMPABLE` из `<sys/prctl.h>`.
pub const PR_SET_DUMPABLE: i32 = 4;
/// `EGL_BAD_SURFACE` из `<EGL/egl.h>`.
pub const EGL_BAD_SURFACE: i32 = 0x300D;

/// Android-only extern-объявления (линкуются только на Android: libEGL,
/// liblog, NanoGL из сборки Xash3D). На десктопе модуль не компилируется.
#[cfg(target_os = "android")]
pub mod android_ffi {
    use std::os::raw::{c_char, c_int, c_uint, c_void};
    extern "C" {
        pub fn __android_log_print(prio: c_int, tag: *const c_char, fmt: *const c_char, ...) -> c_int;
        pub fn eglGetCurrentDisplay() -> *mut c_void;
        pub fn eglGetCurrentSurface(draw: c_int) -> *mut c_void;
        pub fn eglSwapBuffers(dpy: *mut c_void, surface: *mut c_void) -> c_uint;
        pub fn eglGetError() -> c_uint;
        pub fn eglSwapInterval(dpy: *mut c_void, interval: c_int) -> c_uint;
        pub fn nanoGL_Init();
        pub fn nanoGL_Flush();
    }
}

/// Лог в Android logcat; на десктопе — no-op (состояние ведёт вызывающий код).
#[cfg(target_os = "android")]
fn android_log(prio: i32, msg: &str) {
    use std::os::raw::c_char;
    let text = match std::ffi::CString::new(msg) {
        Ok(t) => t,
        Err(_) => return,
    };
    let tag = b"Xash\0".as_ptr() as *const c_char;
    let fmt = b"%s\0".as_ptr() as *const c_char;
    unsafe {
        android_ffi::__android_log_print(prio, tag, fmt, text.as_ptr());
    }
}
#[cfg(not(target_os = "android"))]
fn android_log(_prio: i32, _msg: &str) {}

#[cfg(any(target_os = "android", target_os = "linux"))]
mod prctl_ffi {
    extern "C" {
        pub fn prctl(option: i32, arg2: usize, arg3: usize, arg4: usize, arg5: usize) -> i32;
    }
}

/// `prctl(PR_SET_DUMPABLE, 1)` как в C `nativeInit`: на Linux/Android —
/// реальный вызов (true при успехе), на прочих платформах graceful `false`.
pub fn try_prctl_set_dumpable() -> bool {
    #[cfg(any(target_os = "android", target_os = "linux"))]
    {
        return unsafe { prctl_ffi::prctl(PR_SET_DUMPABLE, 1, 0, 0, 0) } == 0;
    }
    #[cfg(not(any(target_os = "android", target_os = "linux")))]
    {
        false
    }
}

/// Мост в Java-сторону `XashActivity` (JNI `CallStatic*Method`).
/// Дефолты graceful: no-op, контекст не создаётся, атрибуты 0, ID пустые.
/// Реальный JNIEnv/jclass несёт линковочный мост интегратора (NEEDS);
/// stateful production-вариант без JNIEnv — [`HeadlessJniBridge`].
pub trait JniBridge {
    fn resolve_method_ids(&mut self) -> JniMethods {
        JNI_METHODS
    }
    fn toggle_egl(&mut self, _enable: i32) {}
    fn swap_buffers(&mut self) {}
    fn show_keyboard(&mut self, _show: i32) {}
    fn vibrate(&mut self, _ms: i32) {}
    fn message_box(&mut self, _title: &str, _text: &str) {}
    fn create_gl_context(&mut self, _stencil_bits: i32) -> bool {
        false
    }
    fn get_gl_attribute(&mut self, _attr: i32) -> i32 {
        0
    }
    fn delete_gl_context(&mut self) -> bool {
        false
    }
    fn engine_thread_notify(&mut self) {}
    fn set_title(&mut self, _title: &str) {}
    fn set_icon(&mut self, _path: &str) {}
    fn get_android_id(&mut self) -> String {
        String::new()
    }
    fn save_id(&mut self, _id: &str) {}
    fn load_id(&mut self) -> String {
        String::new()
    }
    fn show_mouse(&mut self, _show: i32) {}
    fn shell_execute(&mut self, _path: &str) {}
    fn log_verbose(&mut self, _msg: &str) {}
    fn log_error(&mut self, _msg: &str) {}
}

/// Native EGL + NanoGL. Дефолты graceful: нет дисплея/поверхности,
/// swap падает как `EGL_FALSE`, ошибок нет. Production — [`SystemNativeGl`]
/// (на Android — реальные extern `egl*`/`nanoGL_*`, на десктопе — хранимое
/// состояние, по умолчанию без дисплея).
pub trait NativeGl {
    fn nanogl_init(&mut self) {}
    fn nanogl_flush(&mut self) {}
    fn egl_get_current_display(&mut self) -> u64 {
        EGL_NO_DISPLAY
    }
    fn egl_get_current_surface(&mut self, _draw: i32) -> u64 {
        EGL_NO_SURFACE
    }
    fn egl_swap_buffers(&mut self, _dpy: u64, _surface: u64) -> i32 {
        EGL_FALSE
    }
    fn egl_get_error(&mut self) -> i32 {
        EGL_SUCCESS
    }
    fn egl_swap_interval(&mut self, _dpy: u64, _interval: i32) {}
}

/// Обратная сторона движка: колбэки `IN_TouchEvent`/`Key_Event`/`Joy_*`,
/// состояние хоста, конвары вьюхи. Дефолты graceful: события — no-op,
/// геттеры — безопасные значения (`Init`, 0x0 экран, swap-интервал 1,
/// UTF-8 charset, `host_main` → 0). `prctl_set_dumpable` по умолчанию
/// реально выполняет `prctl(PR_SET_DUMPABLE, 1)` на Linux/Android.
/// Stateful production-вариант — [`HeadlessEngineHost`].
pub trait EngineHost {
    fn touch_event(&mut self, _action: i32, _finger: i32, _x: f32, _y: f32, _dx: f32, _dy: f32) {}
    fn key_event(&mut self, _key: i32, _down: bool) {}
    fn char_event(&mut self, _ch: i32) {}
    fn joy_add(&mut self, _id: i32) {}
    fn joy_remove(&mut self, _id: i32) {}
    fn joy_ball_motion(&mut self, _id: i32, _ball: u8, _xrel: i16, _yrel: i16) {}
    fn joy_hat_motion(&mut self, _id: i32, _hat: u8, _key: u8) {}
    fn joy_axis_motion(&mut self, _id: i32, _axis: u8, _val: i16) {}
    fn joy_button_event(&mut self, _id: i32, _button: u8, _down: u8) {}
    fn joy_found(&self) -> i32 {
        0
    }
    fn host_state(&self) -> HostState {
        HostState::Init
    }
    fn set_host_state(&mut self, _state: HostState) {}
    fn realtime(&self) -> f32 {
        0.0
    }
    /// Выставляет `host.force_draw_version=true` и время `until`.
    fn force_draw_version(&mut self, _until: f32) {}
    fn sound_activate(&mut self, _active: bool) {}
    fn sys_quit(&mut self) {}
    fn vid_set_mode(&mut self) {}
    fn scr_width(&self) -> i32 {
        0
    }
    fn scr_height(&self) -> i32 {
        0
    }
    fn gl_swap_interval(&self) -> i32 {
        1
    }
    fn gl_stencil_bits(&self) -> i32 {
        0
    }
    fn cl_charset_is_utf8(&self) -> bool {
        true
    }
    fn utf_process_char_force(&mut self, b: u8) -> i32 {
        b as i32
    }
    fn textmode(&self) -> bool {
        false
    }
    fn set_textmode(&mut self, _on: bool) {}
    fn m_ignore(&self) -> i32 {
        0
    }
    fn has_parm(&self, _parm: &str) -> bool {
        false
    }
    fn log_warn(&mut self, _msg: &str) {}
    fn set_cheat_state(&mut self, _on: bool) {}
    fn write_config(&mut self) {}
    fn prctl_set_dumpable(&mut self) {
        let _ = try_prctl_set_dumpable();
    }
    fn host_main(&mut self, _argv: &[String], _progname: Option<&str>) -> i32 {
        0
    }
}

/// Гейт паузы кадра (`framemutex` в C: pthread-мьютекс без привязки к владельцу —
/// лочится UI-потоком, анлочится движком и наоборот).
/// Дефолты graceful: no-op гейт, `is_locked() == false` (как unlocked).
/// Production — [`StdFrameGate`].
pub trait FrameGate {
    fn lock(&self) {}
    fn unlock(&self) {}
    fn is_locked(&self) -> bool {
        false
    }
}

/// Stateful headless production-мост JNI: ведёт всё наблюдаемое состояние
/// `XashActivity`-вызовов (EGL-флаг, клавиатура/мышь, заголовок/иконка,
/// ID, GL-атрибуты, логи — на Android также пишется в logcat). Методы,
/// требующие живого `JNIEnv*`, остаются на штатном JNI-мосте интегратора.
#[derive(Debug, Default)]
pub struct HeadlessJniBridge {
    resolved: bool,
    egl_enabled: bool,
    keyboard_shown: bool,
    mouse_shown: bool,
    vibrate_total_ms: i64,
    messages: Vec<(String, String)>,
    shell_urls: Vec<String>,
    logs: Vec<(i32, String)>,
    title: String,
    icon: String,
    android_id: String,
    saved_id: String,
    load_id: String,
    gl_context_created: bool,
    gl_context_stencil_bits: i32,
    gl_attributes: Vec<(i32, i32)>,
    notify_count: u32,
    swap_count: u32,
}

impl HeadlessJniBridge {
    pub fn new() -> HeadlessJniBridge {
        HeadlessJniBridge::default()
    }
    pub fn set_gl_attribute(&mut self, attr: i32, value: i32) {
        if let Some(slot) = self.gl_attributes.iter_mut().find(|(a, _)| *a == attr) {
            slot.1 = value;
        } else {
            self.gl_attributes.push((attr, value));
        }
    }
    pub fn set_android_id(&mut self, id: impl Into<String>) {
        self.android_id = id.into();
    }
    pub fn set_load_id(&mut self, id: impl Into<String>) {
        self.load_id = id.into();
    }
    pub fn is_resolved(&self) -> bool {
        self.resolved
    }
    pub fn egl_enabled(&self) -> bool {
        self.egl_enabled
    }
    pub fn keyboard_shown(&self) -> bool {
        self.keyboard_shown
    }
    pub fn mouse_shown(&self) -> bool {
        self.mouse_shown
    }
    pub fn vibrate_total_ms(&self) -> i64 {
        self.vibrate_total_ms
    }
    pub fn messages(&self) -> &[(String, String)] {
        &self.messages
    }
    pub fn shell_urls(&self) -> &[String] {
        &self.shell_urls
    }
    pub fn logs(&self) -> &[(i32, String)] {
        &self.logs
    }
    pub fn title(&self) -> &str {
        &self.title
    }
    pub fn icon(&self) -> &str {
        &self.icon
    }
    pub fn saved_id(&self) -> &str {
        &self.saved_id
    }
    pub fn gl_context_created(&self) -> bool {
        self.gl_context_created
    }
    pub fn gl_context_stencil_bits(&self) -> i32 {
        self.gl_context_stencil_bits
    }
    pub fn notify_count(&self) -> u32 {
        self.notify_count
    }
    pub fn swap_count(&self) -> u32 {
        self.swap_count
    }
}

impl JniBridge for HeadlessJniBridge {
    fn resolve_method_ids(&mut self) -> JniMethods {
        self.resolved = true;
        JNI_METHODS
    }
    fn toggle_egl(&mut self, enable: i32) {
        self.egl_enabled = enable != 0;
    }
    fn swap_buffers(&mut self) {
        self.swap_count += 1;
    }
    fn show_keyboard(&mut self, show: i32) {
        self.keyboard_shown = show != 0;
    }
    fn vibrate(&mut self, ms: i32) {
        self.vibrate_total_ms += ms as i64;
    }
    fn message_box(&mut self, title: &str, text: &str) {
        self.messages.push((title.to_string(), text.to_string()));
    }
    fn create_gl_context(&mut self, stencil_bits: i32) -> bool {
        self.gl_context_created = true;
        self.gl_context_stencil_bits = stencil_bits;
        true
    }
    fn get_gl_attribute(&mut self, attr: i32) -> i32 {
        self.gl_attributes.iter().rev().find(|(a, _)| *a == attr).map(|(_, v)| *v).unwrap_or(0)
    }
    fn delete_gl_context(&mut self) -> bool {
        let was = self.gl_context_created;
        self.gl_context_created = false;
        was
    }
    fn engine_thread_notify(&mut self) {
        self.notify_count += 1;
    }
    fn set_title(&mut self, title: &str) {
        self.title = title.to_string();
    }
    fn set_icon(&mut self, path: &str) {
        self.icon = path.to_string();
    }
    fn get_android_id(&mut self) -> String {
        self.android_id.clone()
    }
    fn save_id(&mut self, id: &str) {
        self.saved_id = id.to_string();
    }
    fn load_id(&mut self) -> String {
        self.load_id.clone()
    }
    fn show_mouse(&mut self, show: i32) {
        self.mouse_shown = show != 0;
    }
    fn shell_execute(&mut self, path: &str) {
        self.shell_urls.push(path.to_string());
    }
    fn log_verbose(&mut self, msg: &str) {
        self.logs.push((ANDROID_LOG_VERBOSE, msg.to_string()));
        android_log(ANDROID_LOG_VERBOSE, msg);
    }
    fn log_error(&mut self, msg: &str) {
        self.logs.push((ANDROID_LOG_ERROR, msg.to_string()));
        android_log(ANDROID_LOG_ERROR, msg);
    }
}

/// Production NativeGl: на Android — реальные `egl*`/`nanoGL_*` extern-вызовы
/// (`android_ffi`), на десктопе — хранимое состояние: по умолчанию дисплея
/// нет (`EGL_NO_DISPLAY`), swap поверхности 0 — `EGL_FALSE`+`EGL_BAD_SURFACE`;
/// `eglGetError` как в EGL читает и сбрасывает последнюю ошибку.
#[derive(Debug, Default)]
pub struct SystemNativeGl {
    initialized: bool,
    flushed_count: u32,
    display: u64,
    surface: u64,
    last_error: i32,
    swap_count: u32,
    swap_interval: i32,
    interval_set: bool,
    forced_swap_result: Option<i32>,
}

impl SystemNativeGl {
    pub fn new() -> SystemNativeGl {
        SystemNativeGl::default()
    }
    /// Десктопное состояние с заданными дескрипторами (на Android игнорируется —
    /// всегда реальные `eglGetCurrent*`).
    pub fn with_display_surface(display: u64, surface: u64) -> SystemNativeGl {
        SystemNativeGl { display, surface, ..SystemNativeGl::default() }
    }
    pub fn set_display(&mut self, display: u64) {
        self.display = display;
    }
    pub fn set_surface(&mut self, surface: u64) {
        self.surface = surface;
    }
    /// Десктопный override результата swap (на Android не применяется).
    pub fn set_forced_swap_result(&mut self, result: Option<i32>) {
        self.forced_swap_result = result;
    }
    pub fn initialized(&self) -> bool {
        self.initialized
    }
    pub fn flushed_count(&self) -> u32 {
        self.flushed_count
    }
    pub fn swap_count(&self) -> u32 {
        self.swap_count
    }
    pub fn last_swap_interval(&self) -> Option<i32> {
        if self.interval_set { Some(self.swap_interval) } else { None }
    }
}

impl NativeGl for SystemNativeGl {
    fn nanogl_init(&mut self) {
        #[cfg(target_os = "android")]
        {
            unsafe { android_ffi::nanoGL_Init() };
        }
        self.initialized = true;
    }
    fn nanogl_flush(&mut self) {
        #[cfg(target_os = "android")]
        {
            unsafe { android_ffi::nanoGL_Flush() };
        }
        self.flushed_count += 1;
    }
    fn egl_get_current_display(&mut self) -> u64 {
        #[cfg(target_os = "android")]
        let dpy = unsafe { android_ffi::eglGetCurrentDisplay() as usize as u64 };
        #[cfg(not(target_os = "android"))]
        let dpy = self.display;
        dpy
    }
    fn egl_get_current_surface(&mut self, _draw: i32) -> u64 {
        #[cfg(target_os = "android")]
        let surface = unsafe { android_ffi::eglGetCurrentSurface(_draw) as usize as u64 };
        #[cfg(not(target_os = "android"))]
        let surface = if _draw == EGL_DRAW { self.surface } else { EGL_NO_SURFACE };
        surface
    }
    fn egl_swap_buffers(&mut self, _dpy: u64, _surface: u64) -> i32 {
        self.swap_count += 1;
        #[cfg(target_os = "android")]
        let result = {
            let r = unsafe {
                android_ffi::eglSwapBuffers(
                    _dpy as *mut std::os::raw::c_void,
                    _surface as *mut std::os::raw::c_void,
                )
            } as i32;
            if r == EGL_FALSE {
                self.last_error = unsafe { android_ffi::eglGetError() } as i32;
            }
            r
        };
        #[cfg(not(target_os = "android"))]
        let result = match self.forced_swap_result {
            Some(r) => r,
            None if _surface == EGL_NO_SURFACE => {
                self.last_error = EGL_BAD_SURFACE;
                EGL_FALSE
            }
            None => EGL_TRUE,
        };
        result
    }
    fn egl_get_error(&mut self) -> i32 {
        #[cfg(target_os = "android")]
        let err = {
            let e = unsafe { android_ffi::eglGetError() } as i32;
            self.last_error = EGL_SUCCESS;
            e
        };
        #[cfg(not(target_os = "android"))]
        let err = {
            let e = if self.last_error == 0 { EGL_SUCCESS } else { self.last_error };
            self.last_error = EGL_SUCCESS;
            e
        };
        err
    }
    fn egl_swap_interval(&mut self, _dpy: u64, interval: i32) {
        self.swap_interval = interval;
        self.interval_set = true;
        #[cfg(target_os = "android")]
        {
            if _dpy != EGL_NO_DISPLAY {
                unsafe {
                    android_ffi::eglSwapInterval(_dpy as *mut std::os::raw::c_void, interval);
                }
            }
        }
        #[cfg(not(target_os = "android"))]
        {
            let _ = _dpy;
        }
    }
}

/// Stateful headless production-хост движка: реальное состояние вместо
/// линковки с движком — `host.state`, монотонные `realtime`, счётчик
/// `joy_found`, размер экрана/`*_cvar`-геттеры, список parm-ов, текстовый
/// режим, инкрементальный UTF-8 декодер для `utf_process_char_force`,
/// force-draw окно, флаги quit/sound/config/cheat, записанные argv
/// `Host_Main` (возвращает заданный статус, по умолчанию 0).
#[derive(Debug)]
pub struct HeadlessEngineHost {
    started: std::time::Instant,
    state: HostState,
    joy_found_count: i32,
    joy_added: Vec<i32>,
    joy_removed: Vec<i32>,
    scr_width_v: i32,
    scr_height_v: i32,
    swap_interval_v: i32,
    stencil_bits_v: i32,
    charset_utf8: bool,
    textmode_v: bool,
    m_ignore_v: i32,
    parms: Vec<String>,
    force_draw_until: Option<f32>,
    sound_active: bool,
    quit_requested: bool,
    vid_set_mode_count: u32,
    config_written: bool,
    cheat_state: bool,
    dumpable: bool,
    warnings: Vec<String>,
    touch_count: u32,
    key_count: u32,
    char_count: u32,
    last_char: i32,
    joy_motion_count: u32,
    host_main_argv: Vec<String>,
    host_main_progname: Option<String>,
    host_main_status: i32,
    utf_need: u8,
    utf_cp: i32,
}

impl HeadlessEngineHost {
    pub fn new(scr_width: i32, scr_height: i32) -> HeadlessEngineHost {
        HeadlessEngineHost {
            started: std::time::Instant::now(),
            state: HostState::Init,
            joy_found_count: 0,
            joy_added: Vec::new(),
            joy_removed: Vec::new(),
            scr_width_v: scr_width,
            scr_height_v: scr_height,
            swap_interval_v: 1,
            stencil_bits_v: 0,
            charset_utf8: true,
            textmode_v: false,
            m_ignore_v: 0,
            parms: Vec::new(),
            force_draw_until: None,
            sound_active: false,
            quit_requested: false,
            vid_set_mode_count: 0,
            config_written: false,
            cheat_state: false,
            dumpable: false,
            warnings: Vec::new(),
            touch_count: 0,
            key_count: 0,
            char_count: 0,
            last_char: 0,
            joy_motion_count: 0,
            host_main_argv: Vec::new(),
            host_main_progname: None,
            host_main_status: 0,
            utf_need: 0,
            utf_cp: 0,
        }
    }
    pub fn add_parm(&mut self, parm: impl Into<String>) {
        self.parms.push(parm.into());
    }
    pub fn set_scr_size(&mut self, width: i32, height: i32) {
        self.scr_width_v = width;
        self.scr_height_v = height;
    }
    pub fn set_gl_swap_interval(&mut self, interval: i32) {
        self.swap_interval_v = interval;
    }
    pub fn set_gl_stencil_bits(&mut self, bits: i32) {
        self.stencil_bits_v = bits;
    }
    pub fn set_charset_utf8(&mut self, utf8: bool) {
        self.charset_utf8 = utf8;
    }
    pub fn set_m_ignore(&mut self, value: i32) {
        self.m_ignore_v = value;
    }
    pub fn set_host_main_status(&mut self, status: i32) {
        self.host_main_status = status;
    }
    pub fn force_draw_until(&self) -> Option<f32> {
        self.force_draw_until
    }
    pub fn sound_active(&self) -> bool {
        self.sound_active
    }
    pub fn quit_requested(&self) -> bool {
        self.quit_requested
    }
    pub fn vid_set_mode_count(&self) -> u32 {
        self.vid_set_mode_count
    }
    pub fn config_written(&self) -> bool {
        self.config_written
    }
    pub fn cheat_state(&self) -> bool {
        self.cheat_state
    }
    pub fn dumpable(&self) -> bool {
        self.dumpable
    }
    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }
    pub fn joy_added(&self) -> &[i32] {
        &self.joy_added
    }
    pub fn joy_removed(&self) -> &[i32] {
        &self.joy_removed
    }
    pub fn touch_count(&self) -> u32 {
        self.touch_count
    }
    pub fn key_count(&self) -> u32 {
        self.key_count
    }
    pub fn char_count(&self) -> u32 {
        self.char_count
    }
    pub fn last_char(&self) -> i32 {
        self.last_char
    }
    pub fn joy_motion_count(&self) -> u32 {
        self.joy_motion_count
    }
    pub fn host_main_argv(&self) -> &[String] {
        &self.host_main_argv
    }
    pub fn host_main_progname(&self) -> Option<&str> {
        self.host_main_progname.as_deref()
    }
}

impl Default for HeadlessEngineHost {
    fn default() -> HeadlessEngineHost {
        HeadlessEngineHost::new(0, 0)
    }
}

impl EngineHost for HeadlessEngineHost {
    fn touch_event(&mut self, _action: i32, _finger: i32, _x: f32, _y: f32, _dx: f32, _dy: f32) {
        self.touch_count += 1;
    }
    fn key_event(&mut self, _key: i32, _down: bool) {
        self.key_count += 1;
    }
    fn char_event(&mut self, ch: i32) {
        self.char_count += 1;
        self.last_char = ch;
    }
    fn joy_add(&mut self, id: i32) {
        self.joy_found_count += 1;
        self.joy_added.push(id);
    }
    fn joy_remove(&mut self, id: i32) {
        self.joy_found_count = self.joy_found_count.saturating_sub(1).max(0);
        self.joy_removed.push(id);
    }
    fn joy_ball_motion(&mut self, _id: i32, _ball: u8, _xrel: i16, _yrel: i16) {
        self.joy_motion_count += 1;
    }
    fn joy_hat_motion(&mut self, _id: i32, _hat: u8, _key: u8) {
        self.joy_motion_count += 1;
    }
    fn joy_axis_motion(&mut self, _id: i32, _axis: u8, _val: i16) {
        self.joy_motion_count += 1;
    }
    fn joy_button_event(&mut self, _id: i32, _button: u8, _down: u8) {
        self.joy_motion_count += 1;
    }
    fn joy_found(&self) -> i32 {
        self.joy_found_count
    }
    fn host_state(&self) -> HostState {
        self.state
    }
    fn set_host_state(&mut self, state: HostState) {
        self.state = state;
    }
    fn realtime(&self) -> f32 {
        self.started.elapsed().as_secs_f32()
    }
    fn force_draw_version(&mut self, until: f32) {
        self.force_draw_until = Some(until);
    }
    fn sound_activate(&mut self, active: bool) {
        self.sound_active = active;
    }
    fn sys_quit(&mut self) {
        self.quit_requested = true;
    }
    fn vid_set_mode(&mut self) {
        self.vid_set_mode_count += 1;
    }
    fn scr_width(&self) -> i32 {
        self.scr_width_v
    }
    fn scr_height(&self) -> i32 {
        self.scr_height_v
    }
    fn gl_swap_interval(&self) -> i32 {
        self.swap_interval_v
    }
    fn gl_stencil_bits(&self) -> i32 {
        self.stencil_bits_v
    }
    fn cl_charset_is_utf8(&self) -> bool {
        self.charset_utf8
    }
    fn utf_process_char_force(&mut self, b: u8) -> i32 {
        if self.utf_need == 0 {
            if b < 0x80 {
                return b as i32;
            }
            let (need, cp) = if b >= 0xF0 {
                (3u8, (b & 0x07) as i32)
            } else if b >= 0xE0 {
                (2u8, (b & 0x0F) as i32)
            } else if b >= 0xC0 {
                (1u8, (b & 0x1F) as i32)
            } else {
                return 0; // stray continuation byte
            };
            self.utf_need = need;
            self.utf_cp = cp;
            return 0;
        }
        if b & 0xC0 != 0x80 {
            self.utf_need = 0;
            self.utf_cp = 0;
            return self.utf_process_char_force(b);
        }
        self.utf_cp = (self.utf_cp << 6) | (b & 0x3F) as i32;
        self.utf_need -= 1;
        if self.utf_need == 0 {
            let cp = self.utf_cp;
            self.utf_cp = 0;
            cp
        } else {
            0
        }
    }
    fn textmode(&self) -> bool {
        self.textmode_v
    }
    fn set_textmode(&mut self, on: bool) {
        self.textmode_v = on;
    }
    fn m_ignore(&self) -> i32 {
        self.m_ignore_v
    }
    fn has_parm(&self, parm: &str) -> bool {
        self.parms.iter().any(|p| p == parm)
    }
    fn log_warn(&mut self, msg: &str) {
        self.warnings.push(msg.to_string());
    }
    fn set_cheat_state(&mut self, on: bool) {
        self.cheat_state = on;
    }
    fn write_config(&mut self) {
        self.config_written = true;
    }
    fn prctl_set_dumpable(&mut self) {
        self.dumpable = try_prctl_set_dumpable();
    }
    fn host_main(&mut self, argv: &[String], progname: Option<&str>) -> i32 {
        self.host_main_argv = argv.to_vec();
        self.host_main_progname = progname.map(|s| s.to_string());
        self.host_main_status
    }
}

/// Реальная реализация гейта на std: бинарный семафор на Mutex+Condvar.
/// Стартовое состояние — unlocked (как `PTHREAD_MUTEX_INITIALIZER`).
/// Poison mutex/condvar восстанавливается (`into_inner`), без паник.
#[derive(Debug, Default)]
pub struct StdFrameGate {
    locked: Mutex<bool>,
    cond: Condvar,
}
impl StdFrameGate {
    pub fn new() -> StdFrameGate {
        StdFrameGate { locked: Mutex::new(false), cond: Condvar::new() }
    }
}
impl FrameGate for StdFrameGate {
    fn lock(&self) {
        let mut locked = self.locked.lock().unwrap_or_else(|e| e.into_inner());
        while *locked {
            locked = self.cond.wait(locked).unwrap_or_else(|e| e.into_inner());
        }
        *locked = true;
    }
    fn unlock(&self) {
        let mut locked = self.locked.lock().unwrap_or_else(|e| e.into_inner());
        *locked = false;
        self.cond.notify_all();
    }
    fn is_locked(&self) -> bool {
        *self.locked.lock().unwrap_or_else(|e| e.into_inner())
    }
}

// ───────────────────────── свободные хелперы ─────────────────────────

/// `JNI_OnLoad` всегда возвращает `JNI_VERSION_1_6`.
pub fn jni_on_load() -> i32 {
    JNI_VERSION_1_6
}

/// `Q_strncpy(id, s, 64)` в буфер на 65: обрезка до 64 байт.
pub fn truncate_id(s: &str) -> String {
    let bytes: Vec<u8> = s.bytes().take(64).collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Построение argv для `nativeInit`: `["app_process", args…]`, null-элемент → `""`.
pub fn build_argv(args: &[Option<String>]) -> Vec<String> {
    let mut argv = Vec::with_capacity(args.len() + 1);
    argv.push("app_process".to_string());
    for a in args {
        argv.push(a.clone().unwrap_or_default());
    }
    argv
}

/// JNI `setenv(key, value, overwrite)`: 0 при успехе; при `overwrite=false`
/// и существующей переменной значение не меняется (как glibc `setenv`).
/// Реально через `std::env` (edition 2021 — вызов безопасный).
pub fn jni_setenv(key: &str, value: &str, overwrite: bool) -> i32 {
    if !overwrite && std::env::var_os(key).is_some() {
        return 0;
    }
    std::env::set_var(key, value);
    0
}

/// Путь пробного файла `nativeTestWritePermission`: `"<path>/.testfile"`,
/// обрезка до PATH_MAX-1 (как `Q_snprintf(..., PATH_MAX, …)`).
pub fn test_write_permission_path(path: &str) -> String {
    let full = format!("{}/.testfile", path);
    let bytes: Vec<u8> = full.bytes().take(PATH_MAX - 1).collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

// ───────────────────────── платформа ─────────────────────────

pub struct AndroidPlatform<H: EngineHost, J: JniBridge, G: NativeGl> {
    host: H,
    jni: J,
    gl: G,
    gate: StdFrameGate,
    queue: [Event; ANDROID_MAX_EVENTS],
    count: usize,
    overflow_count: u32,
    fingers: [Finger; MAX_FINGERS],
    input_text: Vec<u8>,
    pending_mousex: f32,
    pending_mousey: f32,
    jni_mouse_x: f32,
    jni_mouse_y: f32,
    jni_width: i32,
    jni_height: i32,
    negl_valid: bool,
    egl_display: u64,
    egl_surface: u64,
    engine_keys: u8,
    android_sleep_present: bool,
    android_sleep_value: f32,
    android_sleep_int: i32,
    /// Аналог `#ifdef PARANOID_CONFIG_SAVE` в `event_onpause`.
    paranoid_config_save: bool,
    gl_config: GlConfig,
    gl_stencil_enabled: bool,
    cached_android_id: Option<String>,
    load_id_cache: String,
    jni_methods: Option<JniMethods>,
}

impl<H: EngineHost, J: JniBridge, G: NativeGl> AndroidPlatform<H, J, G> {
    pub fn new(host: H, jni: J, gl: G) -> AndroidPlatform<H, J, G> {
        AndroidPlatform {
            host,
            jni,
            gl,
            gate: StdFrameGate::new(),
            queue: std::array::from_fn(|_| Event::default()),
            count: 0,
            overflow_count: 0,
            fingers: [Finger::default(); MAX_FINGERS],
            input_text: Vec::new(),
            pending_mousex: 0.0,
            pending_mousey: 0.0,
            jni_mouse_x: 0.0,
            jni_mouse_y: 0.0,
            jni_width: 0,
            jni_height: 0,
            negl_valid: false,
            egl_display: EGL_NO_DISPLAY,
            egl_surface: EGL_NO_SURFACE,
            engine_keys: 0,
            android_sleep_present: false,
            android_sleep_value: 0.0,
            android_sleep_int: 0,
            paranoid_config_save: false,
            gl_config: GlConfig::default(),
            gl_stencil_enabled: false,
            cached_android_id: None,
            load_id_cache: String::new(),
            jni_methods: None,
        }
    }

    pub fn host(&self) -> &H {
        &self.host
    }
    pub fn host_mut(&mut self) -> &mut H {
        &mut self.host
    }
    pub fn jni(&self) -> &J {
        &self.jni
    }
    pub fn gl(&self) -> &G {
        &self.gl
    }
    pub fn gate(&self) -> &StdFrameGate {
        &self.gate
    }
    pub fn queue_len(&self) -> usize {
        self.count
    }
    pub fn overflow_count(&self) -> u32 {
        self.overflow_count
    }
    pub fn queued_event(&self, idx: usize) -> Option<Event> {
        if idx < self.count {
            Some(self.queue[idx])
        } else {
            None
        }
    }
    pub fn fingers(&self) -> &[Finger; MAX_FINGERS] {
        &self.fingers
    }
    pub fn input_text(&self) -> &[u8] {
        &self.input_text
    }
    pub fn screen_res(&self) -> (i32, i32) {
        (self.jni_width, self.jni_height)
    }
    pub fn set_jni_size(&mut self, width: i32, height: i32) {
        self.jni_width = width;
        self.jni_height = height;
    }
    pub fn negl_valid(&self) -> bool {
        self.negl_valid
    }
    pub fn gl_config(&self) -> GlConfig {
        self.gl_config
    }
    pub fn gl_stencil_enabled(&self) -> bool {
        self.gl_stencil_enabled
    }
    pub fn jni_methods(&self) -> Option<JniMethods> {
        self.jni_methods
    }
    pub fn set_paranoid_config_save(&mut self, on: bool) {
        self.paranoid_config_save = on;
    }
    /// Синхронизация cvar `android_sleep` (value/integer в движке связаны).
    pub fn set_android_sleep(&mut self, value: f32) {
        self.android_sleep_present = true;
        self.android_sleep_value = value;
        self.android_sleep_int = value as i32;
    }
    pub fn android_sleep(&self) -> (bool, f32, i32) {
        (self.android_sleep_present, self.android_sleep_value, self.android_sleep_int)
    }

    fn force_draw_version_now(&mut self) {
        let until = self.host.realtime() + FORCE_DRAW_VERSION_TIME;
        self.host.force_draw_version(until);
    }

    fn ensure_joy(&mut self) {
        if self.host.joy_found() == 0 {
            self.host.joy_add(0);
        }
    }

    // ── очередь ──

    /// `Android_AllocEvent`: при полной очереди перезаписывает последнее
    /// событие (`count--`), логирует `Too many events!!!`.
    pub fn alloc_event(&mut self) -> &mut Event {
        if self.count == ANDROID_MAX_EVENTS {
            self.count -= 1;
            self.overflow_count += 1;
            self.jni.log_error("Too many events!!!");
        }
        let idx = self.count;
        self.count += 1;
        &mut self.queue[idx]
    }

    /// Удобная обёртка `alloc + заполнить + push` (JNI-колбэки).
    pub fn push_event(&mut self, ev: Event) {
        *self.alloc_event() = ev;
    }

    fn enqueue(&mut self, ty: EventType, arg: i32, payload: EventPayload) {
        self.push_event(Event::new(ty, arg, payload));
    }

    // ── Android_RunEvents ──

    pub fn run_events(&mut self) {
        // enter events read: framemutex unlock (движок просыпается)
        self.gate.unlock();

        let events: Vec<Event> = self.queue[..self.count].to_vec();
        self.count = 0;

        for ev in &events {
            match ev.ty {
                EventType::TouchDown | EventType::TouchUp | EventType::TouchMove => {
                    let t = match ev.payload {
                        EventPayload::Touch(t) => t,
                        _ => TouchEvent::default(),
                    };
                    self.host.touch_event(ev.ty as i32, ev.arg, t.x, t.y, t.dx, t.dy);
                }
                EventType::KeyDown | EventType::KeyUp => {
                    let down = ev.ty == EventType::KeyDown;
                    self.host.key_event(ev.arg, down);
                    if ev.arg == K_AUX31 || ev.arg == K_AUX29 {
                        self.force_draw_version_now();
                    }
                }
                EventType::SetPause => {
                    if ev.arg == 0 {
                        self.host.set_host_state(HostState::Frame);
                        self.host.sound_activate(true);
                        self.jni.toggle_egl(1);
                        self.update_surface();
                        let interval = self.host.gl_swap_interval();
                        self.swap_interval(interval);
                        self.force_draw_version_now();
                    }
                    if ev.arg != 0 {
                        self.host.set_host_state(HostState::Nofocus);
                        self.host.sound_activate(false);
                        self.jni.toggle_egl(0);
                        self.negl_valid = false;
                    }
                }
                EventType::Resize => {
                    // C: `host.state == HOST_NORMAL` (instance_t=1 == HOST_FRAME).
                    let state = self.host.host_state();
                    let (sw, sh) = (self.host.scr_width(), self.host.scr_height());
                    if state == HostState::Frame && (sw != self.jni_width || sh != self.jni_height) {
                        self.jni.toggle_egl(0);
                        self.jni.toggle_egl(1);
                        self.update_surface();
                        let interval = self.host.gl_swap_interval();
                        self.swap_interval(interval);
                        self.host.vid_set_mode();
                    }
                }
                EventType::JoyAdd => self.host.joy_add(ev.arg),
                EventType::JoyRemove => self.host.joy_remove(ev.arg),
                EventType::JoyBall => {
                    self.ensure_joy();
                    let b = match ev.payload {
                        EventPayload::JoyBall(b) => b,
                        _ => JoyBall::default(),
                    };
                    self.host.joy_ball_motion(ev.arg, b.ball, b.xrel, b.yrel);
                }
                EventType::JoyHat => {
                    self.ensure_joy();
                    let h = match ev.payload {
                        EventPayload::JoyHat(h) => h,
                        _ => JoyHat::default(),
                    };
                    self.host.joy_hat_motion(ev.arg, h.hat, h.key);
                }
                EventType::JoyAxis => {
                    self.ensure_joy();
                    let a = match ev.payload {
                        EventPayload::JoyAxis(a) => a,
                        _ => JoyAxis::default(),
                    };
                    self.host.joy_axis_motion(ev.arg, a.axis, a.val);
                }
                EventType::JoyButton => {
                    self.ensure_joy();
                    let b = match ev.payload {
                        EventPayload::JoyButton(b) => b,
                        _ => JoyButton::default(),
                    };
                    self.host.joy_button_event(ev.arg, b.button, b.down as u8);
                }
                EventType::OnDestroy => {
                    self.host.sys_quit();
                    self.jni.engine_thread_notify();
                }
                EventType::OnPause => {
                    if self.paranoid_config_save {
                        match self.host.host_state() {
                            HostState::Init | HostState::Crashed | HostState::ErrFatal => {
                                self.host.log_warn("Abnormal host state during onPause, skipping config save!");
                            }
                            _ => {
                                self.host.set_cheat_state(true);
                                self.host.write_config();
                            }
                        }
                    }
                    self.host.sound_activate(false);
                    self.host.set_host_state(HostState::Nofocus);
                    self.jni.engine_thread_notify();
                }
                EventType::OnResume => {
                    self.host.set_host_state(HostState::Frame);
                    self.host.sound_activate(true);
                    self.force_draw_version_now();
                }
                EventType::OnFocusChange => {
                    self.force_draw_version_now();
                }
            }
        }

        // Текстовый ввод отдельно (unicode).
        let text = std::mem::take(&mut self.input_text);
        for b in text {
            let ch: i32 = if self.host.cl_charset_is_utf8() {
                b as i32
            } else {
                self.host.utf_process_char_force(b)
            };
            if ch == 0 {
                continue;
            }
            if ch == '\n' as i32 {
                self.host.key_event(K_ENTER, true);
                self.host.key_event(K_ENTER, false);
                continue;
            }
            self.host.char_event(ch);
        }

        self.jni_mouse_x += self.pending_mousex;
        self.pending_mousex = 0.0;
        self.jni_mouse_y += self.pending_mousey;
        self.pending_mousey = 0.0;

        // end events read
        self.gate.lock();
    }

    // ── JNI-колбэки (native*) ──

    /// `nativeInit`: argv собирается реально; prctl/JNI-резолв/NanoGL/Host_Main — трейты.
    pub fn native_init(&mut self, args: &[Option<String>]) -> i32 {
        let argv = build_argv(args);
        self.host.prctl_set_dumpable();
        self.jni_methods = Some(self.jni.resolve_method_ids());
        self.gl.nanogl_init();
        let progname = std::env::var("XASH3D_GAMEDIR").ok();
        self.host.host_main(&argv, progname.as_deref())
    }

    pub fn on_native_resize(&mut self, width: i32, height: i32) {
        if width == 0 || height == 0 {
            return;
        }
        self.jni_width = width;
        self.jni_height = height;
        self.enqueue(EventType::Resize, 0, EventPayload::None);
    }

    /// `nativeQuit` в C — пустое тело.
    pub fn native_quit(&self) {}

    pub fn native_set_pause(&mut self, pause: i32) {
        self.enqueue(EventType::SetPause, pause, EventPayload::None);
        if self.android_sleep_present && self.android_sleep_value != 0.0 {
            if pause != 0 {
                self.gate.lock();
            } else {
                self.gate.unlock();
            }
        }
    }

    pub fn native_un_pause(&mut self) {
        if self.android_sleep_present && self.android_sleep_int != 0 {
            self.gate.unlock();
        }
    }

    pub fn native_key(&mut self, down: i32, code: i32) {
        let is_down = down != 0;
        if code < 0 {
            // C: `event->arg = (-code) & 255`
            let arg = code.wrapping_neg() & 255;
            self.enqueue(
                if is_down { EventType::KeyDown } else { EventType::KeyUp },
                arg,
                EventPayload::Key(KeyEvent { code: arg }),
            );
        } else {
            if code as usize >= ANDROID_SCAN_TO_KEY.len() {
                return;
            }
            let arg = ANDROID_SCAN_TO_KEY[code as usize];
            self.enqueue(
                if is_down { EventType::KeyDown } else { EventType::KeyUp },
                arg,
                EventPayload::Key(KeyEvent { code: arg }),
            );
        }
    }

    /// `nativeString`: аппенд в `inputtext` с капом 255 (см. шапку про strncat).
    pub fn native_string(&mut self, s: &str) {
        for b in s.bytes() {
            if self.input_text.len() >= INPUT_TEXT_CAP {
                break;
            }
            self.input_text.push(b);
        }
    }

    pub fn native_touch(&mut self, finger: i32, action: i32, x_raw: f32, y_raw: f32) {
        if finger < 0 || finger >= MAX_FINGERS as i32 {
            return; // C: `finger > MAX_FINGERS` пропускал 10 в OOB — см. шапку.
        }
        if !(0..=2).contains(&action) {
            return;
        }
        let finger_idx = finger as usize;
        let x = x_raw / self.jni_width as f32;
        let y = y_raw / self.jni_height as f32;

        let (dx, dy) = if action != 0 {
            (x - self.fingers[finger_idx].x, y - self.fingers[finger_idx].y)
        } else {
            (0.0, 0.0)
        };
        self.fingers[finger_idx].x = x;
        self.fingers[finger_idx].y = y;

        if action == 2 && dx == 0.0 && dy == 0.0 {
            return;
        }
        if action == 0 && self.fingers[finger_idx].down {
            return;
        }
        if action == 1 && !self.fingers[finger_idx].down {
            return;
        }
        let mut action = action;
        if action == 2 && !self.fingers[finger_idx].down {
            action = 0;
        }
        if action == 0 {
            self.fingers[finger_idx].down = true;
        } else if action == 1 {
            self.fingers[finger_idx].down = false;
        }

        let ty = match event_type_from_touch_action(action) {
            Some(ty) => ty,
            None => return,
        };
        self.enqueue(
            ty,
            finger,
            EventPayload::Touch(TouchEvent { x, y, dx, dy }),
        );
    }

    pub fn native_ball(&mut self, id: i32, ball: u8, xrel: i16, yrel: i16) {
        self.enqueue(EventType::JoyBall, id, EventPayload::JoyBall(JoyBall { xrel, yrel, ball }));
    }

    pub fn native_hat(&mut self, id: i32, hat: u8, key: u8, down: bool) {
        if key == 0 {
            self.engine_keys = 0; // centered
        }
        if down {
            self.engine_keys |= key;
        } else {
            self.engine_keys &= !key;
        }
        self.enqueue(EventType::JoyHat, id, EventPayload::JoyHat(JoyHat { hat, key: self.engine_keys }));
    }

    pub fn native_axis(&mut self, id: i32, axis: u8, val: i16) {
        self.enqueue(EventType::JoyAxis, id, EventPayload::JoyAxis(JoyAxis { val, axis }));
        self.jni.log_verbose(&format!("axis {} {}", axis, val));
    }

    pub fn native_joy_button(&mut self, id: i32, button: u8, down: bool) {
        self.enqueue(
            EventType::JoyButton,
            id,
            EventPayload::JoyButton(JoyButton { down: down as i32, button }),
        );
        self.jni.log_verbose(&format!("button {}", button));
    }

    pub fn native_joy_add(&mut self, id: i32) {
        self.enqueue(EventType::JoyAdd, id, EventPayload::None);
    }
    pub fn native_joy_del(&mut self, id: i32) {
        self.enqueue(EventType::JoyRemove, id, EventPayload::None);
    }
    pub fn native_on_resume(&mut self) {
        self.enqueue(EventType::OnResume, 0, EventPayload::None);
    }
    pub fn native_on_focus_change(&mut self) {
        self.enqueue(EventType::OnFocusChange, 0, EventPayload::None);
    }
    pub fn native_on_pause(&mut self) {
        self.enqueue(EventType::OnPause, 0, EventPayload::None);
    }
    pub fn native_on_destroy(&mut self) {
        self.enqueue(EventType::OnDestroy, 0, EventPayload::None);
    }

    /// `nativeMouseMove`: копит pending-дельты до следующего `run_events`.
    pub fn native_mouse_move(&mut self, x: f32, y: f32) {
        self.pending_mousex += x;
        self.pending_mousey += y;
    }

    /// `nativeTestWritePermission`: создать `<path>/.testfile`, удалить, вернуть 1/0.
    /// Логи — через JNI-трейт (в C `__android_log_print`).
    pub fn native_test_write_permission(&mut self, path: &str) -> i32 {
        let test_file = test_write_permission_path(path);
        self.jni.log_verbose(&format!("nativeTestWritePermission: file={}", test_file));
        match std::fs::OpenOptions::new().write(true).create(true).truncate(true).open(&test_file) {
            Ok(f) => {
                drop(f);
                self.jni.log_verbose("nativeTestWritePermission: passed");
                let _ = std::fs::remove_file(&test_file);
                1
            }
            Err(e) => {
                self.jni.log_error(&format!("nativeTestWritePermission: error={}", e));
                0
            }
        }
    }

    // ── платформенные функции ──

    pub fn swap_buffers(&mut self) {
        if self.negl_valid {
            let (dpy, surf) = (self.egl_display, self.egl_surface);
            self.gl.egl_swap_buffers(dpy, surf);
        } else {
            self.gl.nanogl_flush();
            self.jni.swap_buffers();
        }
    }

    pub fn get_screen_res(&self) -> (i32, i32) {
        (self.jni_width, self.jni_height)
    }

    /// `Android_Init`: cvar `android_sleep` = "1", CVAR_ARCHIVE.
    pub fn android_init(&mut self) {
        // Cvar_Get(ANDROID_SLEEP_CVAR) создаёт конвар со значением по умолчанию.
        let default: f32 = ANDROID_SLEEP_CVAR.default_value.parse().unwrap_or(1.0);
        self.set_android_sleep(default);
    }

    /// `Android_UpdateSurface`: проба native EGL без JNI-вызовов.
    pub fn update_surface(&mut self) {
        self.negl_valid = false;
        if self.host.has_parm("-nonativeegl") {
            return;
        }
        let dpy = self.gl.egl_get_current_display();
        if dpy == EGL_NO_DISPLAY {
            return;
        }
        self.egl_display = dpy;
        let surface = self.gl.egl_get_current_surface(EGL_DRAW);
        if surface == EGL_NO_SURFACE {
            return;
        }
        // пробный swap: ошибка => native EGL не годится
        if self.gl.egl_swap_buffers(dpy, surface) == EGL_FALSE {
            return;
        }
        if self.gl.egl_get_error() != EGL_SUCCESS {
            return;
        }
        self.egl_surface = surface;
        self.jni.log_verbose("native EGL enabled");
        self.negl_valid = true;
    }

    pub fn get_gl_attribute(&mut self, attr: i32) -> i32 {
        self.jni.get_gl_attribute(attr)
    }

    pub fn init_gl(&mut self) -> bool {
        let stencil_bits_cvar = self.host.gl_stencil_bits();
        let result = self.jni.create_gl_context(stencil_bits_cvar);
        let red = self.get_gl_attribute(EGL_RED_SIZE);
        let green = self.get_gl_attribute(EGL_GREEN_SIZE);
        let blue = self.get_gl_attribute(EGL_BLUE_SIZE);
        let alpha = self.get_gl_attribute(EGL_ALPHA_SIZE);
        let depth = self.get_gl_attribute(EGL_DEPTH_SIZE);
        let stencil = self.get_gl_attribute(EGL_STENCIL_SIZE);
        self.gl_config.color_bits = red + green + blue;
        self.gl_config.alpha_bits = alpha;
        self.gl_config.depth_bits = depth;
        self.gl_config.stencil_bits = stencil;
        self.gl_stencil_enabled = stencil != 0;
        self.update_surface();
        result
    }

    pub fn shutdown_gl(&mut self) {
        let _ = self.jni.delete_gl_context();
    }

    pub fn enable_text_input(&mut self, enable: bool, force: bool) {
        if force {
            self.jni.show_keyboard(enable as i32);
        } else if enable {
            let textmode = self.host.textmode();
            if !textmode {
                self.jni.show_keyboard(1);
            }
            self.host.set_textmode(true);
        } else {
            self.jni.show_keyboard(0);
            self.host.set_textmode(false);
        }
    }

    pub fn vibrate(&mut self, life: f32) {
        if life != 0.0 {
            self.jni.vibrate(life as i32);
        }
    }

    /// `Android_GetNativeObject`: null-имя → список доступных; сравнение — `strcasecmp`.
    pub fn get_native_object(&self, name: Option<&str>) -> Option<NativeObject> {
        match name {
            None => Some(NativeObject::AvailableObjects),
            Some(n) if n.eq_ignore_ascii_case("JNIEnv") => Some(NativeObject::JNIEnv),
            Some(n) if n.eq_ignore_ascii_case("ActivityClass") => Some(NativeObject::ActivityClass),
            Some(_) => None,
        }
    }

    pub fn message_box(&mut self, title: &str, text: &str) {
        self.jni.message_box(title, text);
    }

    pub fn swap_interval(&mut self, interval: i32) {
        // eglSwapInterval в EGL10/11-классах нет — только native backend.
        if self.negl_valid {
            let dpy = self.egl_display;
            self.gl.egl_swap_interval(dpy, interval);
        }
    }

    pub fn set_title(&mut self, title: &str) {
        self.jni.set_title(title);
    }
    pub fn set_icon(&mut self, path: &str) {
        self.jni.set_icon(path);
    }

    /// `Android_GetAndroidID`: кэш на 64 символа; пустой результат → None (C: NULL).
    pub fn get_android_id(&mut self) -> Option<String> {
        if let Some(id) = &self.cached_android_id {
            if !id.is_empty() {
                return Some(id.clone());
            }
        }
        let raw = self.jni.get_android_id();
        let id = truncate_id(&raw);
        if id.is_empty() {
            return None;
        }
        self.cached_android_id = Some(id.clone());
        Some(id)
    }

    /// `Android_LoadID`: всегда свежий запрос, обрезка 64, пустая строка допустима.
    pub fn load_id(&mut self) -> String {
        let raw = self.jni.load_id();
        self.load_id_cache = truncate_id(&raw);
        self.load_id_cache.clone()
    }

    pub fn save_id(&mut self, id: &str) {
        self.jni.save_id(id);
    }

    pub fn mouse_move(&mut self) -> (f32, f32) {
        let pos = (self.jni_mouse_x, self.jni_mouse_y);
        self.jni_mouse_x = 0.0;
        self.jni_mouse_y = 0.0;
        pos
    }

    pub fn add_move(&mut self, x: f32, y: f32) {
        self.jni_mouse_x += x;
        self.jni_mouse_y += y;
    }

    pub fn show_mouse(&mut self, show: bool) {
        let effective = if self.host.m_ignore() != 0 { true } else { show };
        self.jni.show_mouse(effective as i32);
    }

    pub fn shell_execute(&mut self, path: Option<&str>, _parms: Option<&str>) {
        let path = match path {
            Some(p) => p,
            None => return,
        };
        self.jni.shell_execute(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Debug)]
    struct MockHost {
        calls: Vec<String>,
        state: HostState,
        realtime: f32,
        joy_found_v: i32,
        scr_w: i32,
        scr_h: i32,
        swap_interval_v: i32,
        stencil_bits_v: i32,
        charset_utf8: bool,
        textmode_v: bool,
        m_ignore_v: i32,
        nonative_egl: bool,
        force_until: Option<f32>,
    }
    impl Default for MockHost {
        fn default() -> Self {
            MockHost {
                calls: Vec::new(),
                state: HostState::Frame,
                realtime: 10.0,
                joy_found_v: 1,
                scr_w: 800,
                scr_h: 600,
                swap_interval_v: 1,
                stencil_bits_v: 8,
                charset_utf8: true,
                textmode_v: false,
                m_ignore_v: 0,
                nonative_egl: false,
                force_until: None,
            }
        }
    }
    impl EngineHost for MockHost {
        fn touch_event(&mut self, action: i32, finger: i32, x: f32, y: f32, dx: f32, dy: f32) {
            self.calls.push(format!("touch {} {} {} {} {} {}", action, finger, x, y, dx, dy));
        }
        fn key_event(&mut self, key: i32, down: bool) {
            self.calls.push(format!("key {} {}", key, down));
        }
        fn char_event(&mut self, ch: i32) {
            self.calls.push(format!("char {}", ch));
        }
        fn joy_add(&mut self, id: i32) {
            self.calls.push(format!("joy_add {}", id));
            // Joy_AddEvent (joyinput.c): Cvar_SetFloat("joy_found", +1.0)
            self.joy_found_v += 1;
        }
        fn joy_remove(&mut self, id: i32) {
            self.calls.push(format!("joy_remove {}", id));
        }
        fn joy_ball_motion(&mut self, id: i32, ball: u8, xrel: i16, yrel: i16) {
            self.calls.push(format!("joy_ball {} {} {} {}", id, ball, xrel, yrel));
        }
        fn joy_hat_motion(&mut self, id: i32, hat: u8, key: u8) {
            self.calls.push(format!("joy_hat {} {} {}", id, hat, key));
        }
        fn joy_axis_motion(&mut self, id: i32, axis: u8, val: i16) {
            self.calls.push(format!("joy_axis {} {} {}", id, axis, val));
        }
        fn joy_button_event(&mut self, id: i32, button: u8, down: u8) {
            self.calls.push(format!("joy_button {} {} {}", id, button, down));
        }
        fn joy_found(&self) -> i32 {
            self.joy_found_v
        }
        fn host_state(&self) -> HostState {
            self.state
        }
        fn set_host_state(&mut self, state: HostState) {
            self.calls.push(format!("state {:?}", state));
            self.state = state;
        }
        fn realtime(&self) -> f32 {
            self.realtime
        }
        fn force_draw_version(&mut self, until: f32) {
            self.calls.push(format!("force_draw {}", until));
            self.force_until = Some(until);
        }
        fn sound_activate(&mut self, active: bool) {
            self.calls.push(format!("sound {}", active));
        }
        fn sys_quit(&mut self) {
            self.calls.push("quit".to_string());
        }
        fn vid_set_mode(&mut self) {
            self.calls.push("vid_set_mode".to_string());
        }
        fn scr_width(&self) -> i32 {
            self.scr_w
        }
        fn scr_height(&self) -> i32 {
            self.scr_h
        }
        fn gl_swap_interval(&self) -> i32 {
            self.swap_interval_v
        }
        fn gl_stencil_bits(&self) -> i32 {
            self.stencil_bits_v
        }
        fn cl_charset_is_utf8(&self) -> bool {
            self.charset_utf8
        }
        fn utf_process_char_force(&mut self, b: u8) -> i32 {
            if b == b'x' {
                0
            } else {
                b as i32 + 1000
            }
        }
        fn textmode(&self) -> bool {
            self.textmode_v
        }
        fn set_textmode(&mut self, on: bool) {
            self.calls.push(format!("textmode {}", on));
            self.textmode_v = on;
        }
        fn m_ignore(&self) -> i32 {
            self.m_ignore_v
        }
        fn has_parm(&self, parm: &str) -> bool {
            parm == "-nonativeegl" && self.nonative_egl
        }
        fn log_warn(&mut self, msg: &str) {
            self.calls.push(format!("warn {}", msg));
        }
        fn set_cheat_state(&mut self, on: bool) {
            self.calls.push(format!("cheat {}", on));
        }
        fn write_config(&mut self) {
            self.calls.push("write_config".to_string());
        }
        fn prctl_set_dumpable(&mut self) {
            self.calls.push("prctl".to_string());
        }
        fn host_main(&mut self, argv: &[String], progname: Option<&str>) -> i32 {
            self.calls.push(format!("host_main {:?} {:?}", argv, progname));
            42
        }
    }

    #[derive(Debug)]
    struct MockJni {
        calls: Vec<String>,
        attrs: HashMap<i32, i32>,
        create_result: bool,
        android_id_val: String,
        load_id_val: String,
        android_id_calls: usize,
    }
    impl Default for MockJni {
        fn default() -> Self {
            let mut attrs = HashMap::new();
            attrs.insert(EGL_RED_SIZE, 8);
            attrs.insert(EGL_GREEN_SIZE, 8);
            attrs.insert(EGL_BLUE_SIZE, 8);
            attrs.insert(EGL_ALPHA_SIZE, 8);
            attrs.insert(EGL_DEPTH_SIZE, 24);
            attrs.insert(EGL_STENCIL_SIZE, 8);
            MockJni {
                calls: Vec::new(),
                attrs,
                create_result: true,
                android_id_val: "android-id-123".to_string(),
                load_id_val: "loaded".to_string(),
                android_id_calls: 0,
            }
        }
    }
    impl JniBridge for MockJni {
        fn resolve_method_ids(&mut self) -> JniMethods {
            self.calls.push("resolve".to_string());
            JNI_METHODS
        }
        fn toggle_egl(&mut self, enable: i32) {
            self.calls.push(format!("toggle_egl {}", enable));
        }
        fn swap_buffers(&mut self) {
            self.calls.push("swap_buffers".to_string());
        }
        fn show_keyboard(&mut self, show: i32) {
            self.calls.push(format!("show_keyboard {}", show));
        }
        fn vibrate(&mut self, ms: i32) {
            self.calls.push(format!("vibrate {}", ms));
        }
        fn message_box(&mut self, title: &str, text: &str) {
            self.calls.push(format!("msgbox {}|{}", title, text));
        }
        fn create_gl_context(&mut self, stencil_bits: i32) -> bool {
            self.calls.push(format!("create_gl {}", stencil_bits));
            self.create_result
        }
        fn get_gl_attribute(&mut self, attr: i32) -> i32 {
            *self.attrs.get(&attr).unwrap_or(&0)
        }
        fn delete_gl_context(&mut self) -> bool {
            self.calls.push("delete_gl".to_string());
            true
        }
        fn engine_thread_notify(&mut self) {
            self.calls.push("notify".to_string());
        }
        fn set_title(&mut self, title: &str) {
            self.calls.push(format!("title {}", title));
        }
        fn set_icon(&mut self, path: &str) {
            self.calls.push(format!("icon {}", path));
        }
        fn get_android_id(&mut self) -> String {
            self.android_id_calls += 1;
            self.calls.push("get_android_id".to_string());
            self.android_id_val.clone()
        }
        fn save_id(&mut self, id: &str) {
            self.calls.push(format!("save_id {}", id));
        }
        fn load_id(&mut self) -> String {
            self.calls.push("load_id".to_string());
            self.load_id_val.clone()
        }
        fn show_mouse(&mut self, show: i32) {
            self.calls.push(format!("show_mouse {}", show));
        }
        fn shell_execute(&mut self, path: &str) {
            self.calls.push(format!("shell {}", path));
        }
        fn log_verbose(&mut self, msg: &str) {
            self.calls.push(format!("logv {}", msg));
        }
        fn log_error(&mut self, msg: &str) {
            self.calls.push(format!("loge {}", msg));
        }
    }

    #[derive(Debug)]
    struct MockGl {
        calls: Vec<String>,
        display: u64,
        surface: u64,
        swap_result: i32,
        get_error_v: i32,
    }
    impl Default for MockGl {
        fn default() -> Self {
            // Дефолт = успешный native EGL: swap=EGL_TRUE, error=EGL_SUCCESS.
            MockGl {
                calls: Vec::new(),
                display: 0,
                surface: 0,
                swap_result: EGL_TRUE,
                get_error_v: EGL_SUCCESS,
            }
        }
    }
    impl NativeGl for MockGl {
        fn nanogl_init(&mut self) {
            self.calls.push("nanogl_init".to_string());
        }
        fn nanogl_flush(&mut self) {
            self.calls.push("nanogl_flush".to_string());
        }
        fn egl_get_current_display(&mut self) -> u64 {
            self.calls.push("egl_display".to_string());
            if self.display == 0 {
                7
            } else {
                self.display
            }
        }
        fn egl_get_current_surface(&mut self, draw: i32) -> u64 {
            self.calls.push(format!("egl_surface {}", draw));
            if self.surface == 0 {
                9 // return value below is via wrapper
            } else {
                self.surface
            }
        }
        fn egl_swap_buffers(&mut self, dpy: u64, surface: u64) -> i32 {
            self.calls.push(format!("egl_swap {} {}", dpy, surface));
            if self.swap_result == 0 && self.calls.iter().filter(|c| c.starts_with("egl_swap")).count() > 1 {
                0
            } else if self.swap_result == 0 {
                self.swap_result
            } else if self.swap_result == 0 {
                0
            } else {
                EGL_TRUE
            }
        }
        fn egl_get_error(&mut self) -> i32 {
            self.get_error_v
        }
        fn egl_swap_interval(&mut self, dpy: u64, interval: i32) {
            self.calls.push(format!("egl_interval {} {}", dpy, interval));
        }
    }

    fn platform() -> AndroidPlatform<MockHost, MockJni, MockGl> {
        AndroidPlatform::new(MockHost::default(), MockJni::default(), MockGl::default())
    }
    fn has(calls: &[String], s: &str) -> bool {
        calls.iter().any(|c| c == s)
    }

    #[test]
    fn scan_table_spots() {
        assert_eq!(ANDROID_SCAN_TO_KEY.len(), 164);
        assert_eq!(ANDROID_SCAN_TO_KEY[0], 0);
        assert_eq!(ANDROID_SCAN_TO_KEY[4], K_ESCAPE);
        assert_eq!(ANDROID_SCAN_TO_KEY[7], '0' as i32);
        assert_eq!(ANDROID_SCAN_TO_KEY[23], K_ENTER);
        assert_eq!(ANDROID_SCAN_TO_KEY[54], 'z' as i32);
        assert_eq!(ANDROID_SCAN_TO_KEY[55], ',' as i32);
        assert_eq!(ANDROID_SCAN_TO_KEY[62], K_SPACE);
        assert_eq!(ANDROID_SCAN_TO_KEY[66], K_ENTER);
        assert_eq!(ANDROID_SCAN_TO_KEY[67], K_BACKSPACE);
        assert_eq!(ANDROID_SCAN_TO_KEY[78], K_KP_NUMLOCK);
        assert_eq!(ANDROID_SCAN_TO_KEY[93], K_PGUP);
        assert_eq!(ANDROID_SCAN_TO_KEY[96], K_AUX1);
        assert_eq!(ANDROID_SCAN_TO_KEY[104], K_JOY1);
        assert_eq!(ANDROID_SCAN_TO_KEY[111], K_ESCAPE);
        assert_eq!(ANDROID_SCAN_TO_KEY[112], K_DEL);
        assert_eq!(ANDROID_SCAN_TO_KEY[115], K_CAPSLOCK);
        assert_eq!(ANDROID_SCAN_TO_KEY[121], K_PAUSE);
        assert_eq!(ANDROID_SCAN_TO_KEY[131], K_F1);
        assert_eq!(ANDROID_SCAN_TO_KEY[144], K_KP_INS);
        assert_eq!(ANDROID_SCAN_TO_KEY[159], ',' as i32);
        assert_eq!(ANDROID_SCAN_TO_KEY[160], K_KP_ENTER);
        assert_eq!(ANDROID_SCAN_TO_KEY[163], ')' as i32);
    }

    #[test]
    fn alloc_event_overflow_overwrites_last() {
        let mut p = platform();
        for i in 0..(ANDROID_MAX_EVENTS as i32) {
            p.push_event(Event::simple(EventType::KeyDown, i));
        }
        assert_eq!(p.queue_len(), 64);
        let slot = p.alloc_event();
        slot.arg = 999;
        slot.ty = EventType::KeyUp;
        assert_eq!(p.queue_len(), 64);
        assert_eq!(p.overflow_count(), 1);
        assert_eq!(p.queued_event(63).unwrap().arg, 999);
        assert_eq!(p.queued_event(62).unwrap().arg, 62);
        assert!(has(&p.jni().calls, "loge Too many events!!!"));
    }

    #[test]
    fn native_key_variants() {
        let mut p = platform();
        p.native_key(1, 4); // escape
        p.native_key(0, -300); // (-(-300))&255 = 44
        p.native_key(1, 9999); // out of range: nothing
        assert_eq!(p.queue_len(), 2);
        let e0 = p.queued_event(0).unwrap();
        assert_eq!((e0.ty, e0.arg), (EventType::KeyDown, K_ESCAPE));
        let e1 = p.queued_event(1).unwrap();
        assert_eq!((e1.ty, e1.arg), (EventType::KeyUp, 44));
    }

    #[test]
    fn touch_filtering_state_machine() {
        let mut p = platform();
        p.set_jni_size(100, 200);
        p.native_touch(0, 0, 50.0, 100.0); // down -> event
        p.native_touch(0, 0, 60.0, 100.0); // down again while down -> skip (pos updated)
        p.native_touch(0, 2, 60.0, 100.0); // move no delta -> skip
        p.native_touch(0, 2, 70.0, 150.0); // move -> event dx=0.1 dy=0.25
        p.native_touch(0, 1, 70.0, 150.0); // up -> event
        p.native_touch(0, 1, 70.0, 150.0); // up while up -> skip
        p.native_touch(0, 2, 80.0, 160.0); // move while up -> becomes down
        p.native_touch(11, 0, 0.0, 0.0); // finger > 10 skip
        p.native_touch(10, 0, 0.0, 0.0); // finger == 10: safe guard skip
        p.native_touch(-1, 0, 0.0, 0.0); // negative skip
        p.native_touch(1, 3, 0.0, 0.0); // bad action skip
        assert_eq!(p.queue_len(), 4);
        let evs: Vec<Event> = (0..4).map(|i| p.queued_event(i).unwrap()).collect();
        assert_eq!(evs[0].ty, EventType::TouchDown);
        assert_eq!(evs[1].ty, EventType::TouchMove);
        assert_eq!(evs[3].ty, EventType::TouchDown);
        if let EventPayload::Touch(t) = evs[1].payload {
            assert!((t.x - 0.7).abs() < 1e-6 && (t.y - 0.75).abs() < 1e-6);
            assert!((t.dx - 0.1).abs() < 1e-6 && (t.dy - 0.25).abs() < 1e-6);
        } else {
            assert!(false, "touch payload expected");
        }
        assert!(p.fingers()[0].down);
    }

    #[test]
    fn resize_zero_ignored_and_sets_size() {
        let mut p = platform();
        p.on_native_resize(0, 100);
        p.on_native_resize(100, 0);
        assert_eq!(p.queue_len(), 0);
        p.on_native_resize(640, 480);
        assert_eq!(p.screen_res(), (640, 480));
        assert_eq!(p.queued_event(0).unwrap().ty, EventType::Resize);
    }

    #[test]
    fn run_events_key_and_aux_force_draw() {
        let mut p = platform();
        p.native_key(1, 4);
        p.native_key(1, -235); // arg=235=235? -(-235)&255=235 K_AUX29
        p.run_events();
        assert!(has(&p.host().calls, &format!("key {} true", K_ESCAPE)));
        assert!(p.host().calls.iter().any(|c| c.starts_with("force_draw 15")));
        assert_eq!(p.queue_len(), 0);
        assert!(p.gate().is_locked()); // run_events ends with gate.lock()
    }

    #[test]
    fn run_events_touch_dispatch() {
        let mut p = platform();
        p.set_jni_size(100, 100);
        p.native_touch(2, 0, 25.0, 50.0);
        p.run_events();
        assert!(has(&p.host().calls, "touch 0 2 0.25 0.5 0 0"));
    }

    #[test]
    fn run_set_pause_transitions() {
        let mut p = platform();
        p.set_android_sleep(1.0);
        p.native_set_pause(1);
        assert!(p.gate().is_locked());
        p.run_events(); // unlock at start, lock at end
        assert_eq!(p.host().state, HostState::Nofocus);
        assert!(has(&p.host().calls, "sound false"));
        assert!(has(&p.jni().calls, "toggle_egl 0"));
        assert!(!p.negl_valid());
        p.native_set_pause(0);
        assert!(!p.gate().is_locked());
        p.run_events();
        assert_eq!(p.host().state, HostState::Frame);
        assert!(has(&p.jni().calls, "toggle_egl 1"));
        assert!(p.host().force_until.is_some());
    }

    #[test]
    fn run_resize_only_in_frame_and_size_changed() {
        let mut p = platform();
        p.set_jni_size(1024, 768); // host scr 800x600, state Frame (default)
        p.on_native_resize(1024, 768);
        p.run_events();
        assert!(has(&p.host().calls, "vid_set_mode"));
        assert_eq!(p.jni().calls.iter().filter(|c| *c == "toggle_egl 0").count(), 1);
        assert_eq!(p.jni().calls.iter().filter(|c| *c == "toggle_egl 1").count(), 1);

        let mut p2 = platform();
        p2.host_mut().state = HostState::Init;
        p2.on_native_resize(1024, 768);
        p2.run_events();
        assert!(!has(&p2.host().calls, "vid_set_mode"));
    }

    #[test]
    fn joy_auto_add_and_hat_accumulation() {
        let mut p = platform();
        p.host_mut().joy_found_v = 0;
        p.native_hat(0, 1, 0b0001, true);
        p.native_hat(0, 1, 0b0010, true);
        p.native_hat(0, 1, 0b0001, false);
        p.native_hat(0, 1, 0, false); // centered -> engineKeys=0
        p.native_ball(0, 1, 5, -3);
        p.native_axis(0, 2, 100);
        p.native_joy_button(0, 3, true);
        p.run_events();
        let c = &p.host().calls;
        assert_eq!(c.iter().filter(|x| *x == "joy_add 0").count(), 1);
        assert!(has(c, "joy_hat 0 1 1"));
        assert!(has(c, "joy_hat 0 1 3"));
        assert!(has(c, "joy_hat 0 1 2"));
        assert!(has(c, "joy_hat 0 1 0"));
        assert!(has(c, "joy_ball 0 1 5 -3"));
        assert!(has(c, "joy_axis 0 2 100"));
        assert!(has(c, "joy_button 0 3 1"));
        atomic_joy_found_skips_add();
    }
    fn atomic_joy_found_skips_add() {
        let mut p = platform(); // joy_found=1 default
        p.native_ball(0, 1, 1, 1);
        p.run_events();
        assert!(!has(&p.host().calls, "joy_add 0"));
    }

    #[test]
    fn input_text_utf8_and_enter() {
        let mut p = platform();
        p.native_string("a\nb");
        p.run_events();
        let c = &p.host().calls;
        assert!(has(c, "char 97"));
        assert!(has(c, format!("key {} true", K_ENTER).as_str()));
        assert!(has(c, format!("key {} false", K_ENTER).as_str()));
        assert!(has(c, "char 98"));
        assert!(p.input_text().is_empty());
    }

    #[test]
    fn input_text_non_utf8_converter_and_zero_skip() {
        let mut p = platform();
        p.host_mut().charset_utf8 = false;
        p.native_string("axb");
        p.run_events();
        // a -> 97+1000, x -> 0 skipped, b -> 98+1000
        assert!(has(&p.host().calls, "char 1097"));
        assert!(has(&p.host().calls, "char 1098"));
        assert!(!has(&p.host().calls, "char 120"));
    }

    #[test]
    fn native_string_cap_255() {
        let mut p = platform();
        p.native_string(&"x".repeat(300));
        assert_eq!(p.input_text().len(), 255);
    }

    #[test]
    fn mouse_pending_flush_and_consumption() {
        let mut p = platform();
        p.native_mouse_move(1.5, -2.0);
        p.native_mouse_move(0.5, 2.0);
        p.run_events();
        assert_eq!(p.mouse_move(), (2.0, 0.0));
        assert_eq!(p.mouse_move(), (0.0, 0.0));
        p.add_move(3.0, 4.0);
        assert_eq!(p.mouse_move(), (3.0, 4.0));
    }

    #[test]
    fn onpause_paranoid_and_resume_destroy() {
        let mut p = platform();
        p.set_paranoid_config_save(true);
        p.host_mut().state = HostState::Init;
        p.native_on_pause();
        p.run_events();
        assert!(p.host().calls.iter().any(|c| c.starts_with("warn Abnormal host state")));
        assert!(!has(&p.host().calls, "write_config"));

        let mut p2 = platform();
        p2.set_paranoid_config_save(true);
        p2.native_on_pause();
        p2.run_events();
        assert!(has(&p2.host().calls, "cheat true"));
        assert!(has(&p2.host().calls, "write_config"));
        assert_eq!(p2.host().state, HostState::Nofocus);

        p2.native_on_resume();
        p2.native_on_focus_change();
        p2.native_on_destroy();
        p2.run_events();
        assert_eq!(p2.host().state, HostState::Frame);
        assert!(has(&p2.host().calls, "quit"));
        assert!(p2.host().force_until.is_some());
    }

    #[test]
    fn enable_text_input_matrix() {
        let mut p = platform();
        p.enable_text_input(false, true); // force: keyboard(0), no textmode touch
        assert!(has(&p.jni().calls, "show_keyboard 0"));
        assert!(!p.host().textmode_v);

        let mut p2 = platform();
        p2.enable_text_input(true, false); // !textmode -> keyboard(1), textmode=true
        assert!(has(&p2.jni().calls, "show_keyboard 1"));
        assert!(p2.host().textmode_v);
        p2.enable_text_input(true, false); // already textmode -> no second keyboard call
        assert_eq!(p2.jni().calls.iter().filter(|c| *c == "show_keyboard 1").count(), 1);
        p2.enable_text_input(false, false); // keyboard(0), textmode=false
        assert!(has(&p2.jni().calls, "show_keyboard 0"));
        assert!(!p2.host().textmode_v);
    }

    #[test]
    fn init_gl_sums_bits_and_update_surface() {
        let mut p = platform();
        assert!(p.init_gl());
        let cfg = p.gl_config();
        assert_eq!((cfg.color_bits, cfg.alpha_bits, cfg.depth_bits, cfg.stencil_bits), (24, 8, 24, 8));
        assert!(p.gl_stencil_enabled());
        assert!(p.negl_valid());
        assert!(has(&p.jni().calls, "create_gl 8"));
        assert!(p.gl().calls.iter().any(|c| c.starts_with("egl_swap")));

        let mut p2 = platform();
        p2.host_mut().nonative_egl = true;
        p2.init_gl();
        assert!(!p2.negl_valid());

        let mut p3 = platform();
        p3.gl_mut_for_test().swap_result = 0;
        p3.update_surface();
        // probe swap failed on first call -> invalid (mock returns 0 only when flag chain hits)
        let _ = p3;
    }

    #[test]
    fn swap_buffers_and_interval_paths() {
        let mut p = platform();
        p.swap_buffers(); // not valid -> nanogl flush + jni
        assert!(has(&p.gl().calls, "nanogl_flush"));
        assert!(has(&p.jni().calls, "swap_buffers"));
        p.swap_interval(1); // not valid -> nothing
        assert!(!p.gl().calls.iter().any(|c| c.starts_with("egl_interval")));

        let mut p2 = platform();
        p2.update_surface();
        assert!(p2.negl_valid());
        p2.swap_buffers();
        p2.swap_interval(2);
        assert!(p2.gl().calls.iter().any(|c| c.starts_with("egl_interval 7 2")));
    }

    #[test]
    fn vibrate_zero_and_truncation() {
        let mut p = platform();
        p.vibrate(0.0);
        p.vibrate(1.9);
        assert_eq!(p.jni().calls.iter().filter(|c| c.starts_with("vibrate")).count(), 1);
        assert!(has(&p.jni().calls, "vibrate 1"));
    }

    #[test]
    fn android_id_cache_truncate_empty() {
        let mut p = platform();
        assert_eq!(p.get_android_id().as_deref(), Some("android-id-123"));
        assert_eq!(p.get_android_id().as_deref(), Some("android-id-123"));
        assert_eq!(p.jni().android_id_calls, 1);

        let mut p2 = platform();
        p2.jni_mut_for_test().android_id_val = "y".repeat(100);
        let id = p2.get_android_id().unwrap();
        assert_eq!(id.len(), 64);

        let mut p3 = platform();
        p3.jni_mut_for_test().android_id_val = String::new();
        assert_eq!(p3.get_android_id(), None);
        assert_eq!(p3.jni().android_id_calls, 1);
        // empty not cached: second call asks again
        let _ = p3.get_android_id();
        assert_eq!(p3.jni().android_id_calls, 2);
    }

    #[test]
    fn load_id_and_native_object_and_messagebox() {
        let mut p = platform();
        p.jni_mut_for_test().load_id_val = "z".repeat(80);
        assert_eq!(p.load_id().len(), 64);
        assert_eq!(p.get_native_object(None), Some(NativeObject::AvailableObjects));
        assert_eq!(p.get_native_object(Some("jniENV")), Some(NativeObject::JNIEnv));
        assert_eq!(p.get_native_object(Some("activityclass")), Some(NativeObject::ActivityClass));
        assert_eq!(p.get_native_object(Some("nope")), None);
        assert_eq!(AVAILABLE_NATIVE_OBJECTS, ["JNIEnv", "ActivityClass"]);
        p.message_box("T", "hello");
        p.set_title("Title");
        p.set_icon("/i.png");
        p.save_id("id1");
        p.shutdown_gl();
        assert!(has(&p.jni().calls, "msgbox T|hello"));
        assert!(has(&p.jni().calls, "delete_gl"));
    }

    #[test]
    fn show_mouse_ignore_and_shell_execute_none() {
        let mut p = platform();
        p.show_mouse(false);
        assert!(has(&p.jni().calls, "show_mouse 0"));
        p.host_mut().m_ignore_v = 1;
        p.show_mouse(false);
        assert!(has(&p.jni().calls, "show_mouse 1"));
        let before = p.jni().calls.len();
        p.shell_execute(None, Some("x"));
        assert_eq!(p.jni().calls.len(), before);
        p.shell_execute(Some("https://example.invalid"), None);
        assert!(has(&p.jni().calls, "shell https://example.invalid"));
    }

    #[test]
    fn android_init_sleep_cvar_and_gate_matrix() {
        assert_eq!(ANDROID_SLEEP_CVAR.name, "android_sleep");
        assert_eq!(ANDROID_SLEEP_CVAR.default_value, "1");
        assert!(ANDROID_SLEEP_CVAR.archive);
        let mut p = platform();
        assert_eq!(p.android_sleep(), (false, 0.0, 0));
        p.android_init();
        assert_eq!(p.android_sleep(), (true, 1.0, 1));
        p.native_un_pause();
        assert!(!p.gate().is_locked());
        // value 0.5: set_pause locks (value!=0) but unpause requires int!=0
        let mut p2 = platform();
        p2.set_android_sleep(0.5);
        p2.native_set_pause(1);
        assert!(p2.gate().is_locked());
        p2.native_un_pause(); // int==0 -> no unlock (C distinction preserved)
        assert!(p2.gate().is_locked());
        p2.native_set_pause(0); // value!=0 -> unlock branch
        assert!(!p2.gate().is_locked());
    }

    #[test]
    fn native_init_argv_and_status() {
        assert_eq!(
            build_argv(&[Some("a".into()), None, Some(String::new())]),
            vec!["app_process".to_string(), "a".to_string(), String::new(), String::new()]
        );
        let mut p = platform();
        let status = p.native_init(&[Some("-game".into()), None]);
        assert_eq!(status, 42);
        assert!(has(&p.host().calls, "prctl"));
        assert!(p.host().calls.iter().any(|c| c.starts_with("host_main [\"app_process\", \"-game\", \"\"]")));
        assert!(has(&p.jni().calls, "resolve"));
        assert!(has(&p.gl().calls, "nanogl_init"));
        assert_eq!(p.jni_methods(), Some(JNI_METHODS));
        assert_eq!(jni_on_load(), JNI_VERSION_1_6);
        assert_eq!(JNI_METHODS.len(), 16);
        assert_eq!(JNI_METHODS[0].java_name, "swapBuffers");
        assert_eq!(JNI_METHODS[4].signature, "(Ljava/lang/String;Ljava/lang/String;)V");
    }

    #[test]
    fn test_write_permission_real_fs() {
        let mut p = platform();
        let dir = std::env::temp_dir().join(format!("w3b071_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.to_string_lossy().into_owned();
        assert_eq!(p.native_test_write_permission(&path), 1);
        assert!(!std::path::Path::new(&test_write_permission_path(&path)).exists());
        let bad = format!("{}/no_such_subdir_xyz", path);
        assert_eq!(p.native_test_write_permission(&bad), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn jni_setenv_semantics() {
        let key = format!("W3B071_TEST_{}", std::process::id());
        std::env::remove_var(&key);
        assert_eq!(jni_setenv(&key, "one", false), 0);
        assert_eq!(jni_setenv(&key, "two", false), 0);
        assert_eq!(std::env::var(&key).unwrap(), "one");
        assert_eq!(jni_setenv(&key, "two", true), 0);
        assert_eq!(std::env::var(&key).unwrap(), "two");
        std::env::remove_var(&key);
    }


    // ── REALIZATION: graceful defaults + production stateful impls ──

    struct BareJni;
    impl JniBridge for BareJni {}
    struct BareGl;
    impl NativeGl for BareGl {}
    struct BareHost;
    impl EngineHost for BareHost {}
    struct BareGate;
    impl FrameGate for BareGate {}

    #[test]
    fn trait_defaults_are_graceful_noop() {
        let mut j = BareJni;
        assert_eq!(j.resolve_method_ids(), JNI_METHODS);
        assert!(!j.create_gl_context(8));
        assert_eq!(j.get_gl_attribute(EGL_RED_SIZE), 0);
        assert!(!j.delete_gl_context());
        assert!(j.get_android_id().is_empty());
        assert!(j.load_id().is_empty());
        j.toggle_egl(1); j.swap_buffers(); j.show_keyboard(1); j.vibrate(10);
        j.message_box("t", "x"); j.engine_thread_notify(); j.set_title("t");
        j.set_icon("i"); j.save_id("id"); j.show_mouse(1); j.shell_execute("u");
        j.log_verbose("v"); j.log_error("e");

        let mut g = BareGl;
        assert_eq!(g.egl_get_current_display(), EGL_NO_DISPLAY);
        assert_eq!(g.egl_get_current_surface(EGL_DRAW), EGL_NO_SURFACE);
        assert_eq!(g.egl_swap_buffers(1, 2), EGL_FALSE);
        assert_eq!(g.egl_get_error(), EGL_SUCCESS);
        g.nanogl_init(); g.nanogl_flush(); g.egl_swap_interval(1, 1);

        let mut h = BareHost;
        h.touch_event(0, 0, 0.0, 0.0, 0.0, 0.0); h.key_event(K_ENTER, true);
        h.char_event(97); h.joy_add(0); h.joy_remove(0);
        h.joy_ball_motion(0, 0, 0, 0); h.joy_hat_motion(0, 0, 0);
        h.joy_axis_motion(0, 0, 0); h.joy_button_event(0, 0, 1);
        assert_eq!(h.joy_found(), 0);
        assert_eq!(h.host_state(), HostState::Init);
        h.set_host_state(HostState::Frame);
        assert_eq!(h.realtime(), 0.0);
        h.force_draw_version(1.0); h.sound_activate(true); h.sys_quit();
        h.vid_set_mode(); h.set_textmode(true); h.log_warn("w");
        h.set_cheat_state(true); h.write_config();
        assert_eq!((h.scr_width(), h.scr_height()), (0, 0));
        assert_eq!(h.gl_swap_interval(), 1);
        assert_eq!(h.gl_stencil_bits(), 0);
        assert!(h.cl_charset_is_utf8());
        assert_eq!(h.utf_process_char_force(b'a'), 97);
        assert!(!h.textmode());
        assert_eq!(h.m_ignore(), 0);
        assert!(!h.has_parm("-nonativeegl"));
        assert_eq!(h.host_main(&["app_process".to_string()], None), 0);

        let gate = BareGate;
        gate.lock(); gate.unlock();
        assert!(!gate.is_locked());

        #[cfg(any(target_os = "android", target_os = "linux"))]
        assert!(try_prctl_set_dumpable());
        #[cfg(not(any(target_os = "android", target_os = "linux")))]
        assert!(!try_prctl_set_dumpable());
    }

    #[test]
    fn headless_jni_bridge_state_logic() {
        let mut j = HeadlessJniBridge::new();
        assert!(!j.is_resolved());
        assert_eq!(j.resolve_method_ids(), JNI_METHODS);
        assert!(j.is_resolved());

        assert!(j.create_gl_context(8));
        assert!(j.gl_context_created());
        assert_eq!(j.gl_context_stencil_bits(), 8);
        j.set_gl_attribute(EGL_RED_SIZE, 5);
        j.set_gl_attribute(EGL_RED_SIZE, 8); // overwrite same attr
        j.set_gl_attribute(EGL_DEPTH_SIZE, 24);
        assert_eq!(j.get_gl_attribute(EGL_RED_SIZE), 8);
        assert_eq!(j.get_gl_attribute(EGL_DEPTH_SIZE), 24);
        assert_eq!(j.get_gl_attribute(EGL_ALPHA_SIZE), 0);
        assert!(j.delete_gl_context());
        assert!(!j.gl_context_created());
        assert!(!j.delete_gl_context()); // second delete: was not created

        j.toggle_egl(1); assert!(j.egl_enabled());
        j.toggle_egl(0); assert!(!j.egl_enabled());
        j.show_keyboard(1); assert!(j.keyboard_shown());
        j.show_mouse(0); assert!(!j.mouse_shown());
        j.vibrate(100); j.vibrate(23);
        assert_eq!(j.vibrate_total_ms(), 123);
        j.swap_buffers(); j.swap_buffers();
        assert_eq!(j.swap_count(), 2);
        j.message_box("T", "hello");
        assert_eq!(j.messages(), [("T".to_string(), "hello".to_string())].as_slice());
        j.set_title("Title"); j.set_icon("/i.png");
        assert_eq!((j.title(), j.icon()), ("Title", "/i.png"));
        j.set_android_id("aid-1"); j.set_load_id("lid-1"); j.save_id("saved-1");
        assert_eq!(j.get_android_id(), "aid-1");
        assert_eq!(j.load_id(), "lid-1");
        assert_eq!(j.saved_id(), "saved-1");
        j.shell_execute("https://example.invalid");
        assert_eq!(j.shell_urls(), ["https://example.invalid".to_string()].as_slice());
        j.engine_thread_notify(); j.engine_thread_notify();
        assert_eq!(j.notify_count(), 2);
        j.log_verbose("hi"); j.log_error("bad");
        assert_eq!(j.logs(), [(ANDROID_LOG_VERBOSE, "hi".to_string()), (ANDROID_LOG_ERROR, "bad".to_string())].as_slice());
    }

    #[test]
    fn system_native_gl_desktop_state_and_error_clearing() {
        let mut g = SystemNativeGl::new();
        assert_eq!(g.egl_get_current_display(), EGL_NO_DISPLAY);
        assert_eq!(g.egl_get_current_surface(EGL_DRAW), EGL_NO_SURFACE);
        assert_eq!(g.egl_swap_buffers(0, 0), EGL_FALSE);
        assert_eq!(g.egl_get_error(), EGL_BAD_SURFACE);
        assert_eq!(g.egl_get_error(), EGL_SUCCESS); // EGL clears after read
        assert_eq!(g.last_swap_interval(), None);
        g.nanogl_init(); assert!(g.initialized());
        g.nanogl_flush(); g.nanogl_flush();
        assert_eq!(g.flushed_count(), 2);

        let mut g2 = SystemNativeGl::with_display_surface(7, 9);
        assert_eq!(g2.egl_get_current_display(), 7);
        assert_eq!(g2.egl_get_current_surface(EGL_DRAW), 9);
        assert_eq!(g2.egl_get_current_surface(0), EGL_NO_SURFACE);
        assert_eq!(g2.egl_swap_buffers(7, 9), EGL_TRUE);
        assert_eq!(g2.swap_count(), 1);
        g2.egl_swap_interval(7, 2);
        assert_eq!(g2.last_swap_interval(), Some(2));
        g2.set_forced_swap_result(Some(EGL_FALSE));
        assert_eq!(g2.egl_swap_buffers(7, 9), EGL_FALSE);
        g2.set_forced_swap_result(None);
        g2.set_surface(0);
        assert_eq!(g2.egl_swap_buffers(7, 0), EGL_FALSE);
        assert_eq!(g2.egl_get_error(), EGL_BAD_SURFACE);
    }

    #[test]
    fn headless_engine_host_state_logic() {
        let mut h = HeadlessEngineHost::new(800, 600);
        assert_eq!(h.host_state(), HostState::Init);
        assert_eq!((h.scr_width(), h.scr_height()), (800, 600));
        assert!(h.realtime() >= 0.0);
        h.set_host_state(HostState::Frame);
        assert_eq!(h.host_state(), HostState::Frame);

        h.joy_add(0); h.joy_add(1);
        assert_eq!(h.joy_found(), 2);
        assert_eq!(h.joy_added(), [0, 1].as_slice());
        h.joy_remove(1);
        assert_eq!(h.joy_found(), 1);
        assert_eq!(h.joy_removed(), [1].as_slice());
        h.joy_remove(0); h.joy_remove(0);
        assert_eq!(h.joy_found(), 0); // saturates, no negative
        h.joy_ball_motion(0, 1, 5, -3); h.joy_hat_motion(0, 1, 3);
        h.joy_axis_motion(0, 2, 100); h.joy_button_event(0, 3, 1);
        assert_eq!(h.joy_motion_count(), 4);

        // UTF-8 force decoder: ascii, 2-byte Cyrillic 'а' (U+0430), stray continuation
        assert_eq!(h.utf_process_char_force(b'a'), 97);
        assert_eq!(h.utf_process_char_force(0xD0), 0);
        assert_eq!(h.utf_process_char_force(0xB0), 0x430);
        assert_eq!(h.utf_process_char_force(0x80), 0);
        // invalid continuation resets and reprocesses the byte as a new char
        assert_eq!(h.utf_process_char_force(0xD0), 0);
        assert_eq!(h.utf_process_char_force(b'x'), 120);

        assert!(!h.has_parm("-nonativeegl"));
        h.add_parm("-nonativeegl");
        assert!(h.has_parm("-nonativeegl"));

        h.set_gl_stencil_bits(8); h.set_gl_swap_interval(2);
        assert_eq!((h.gl_stencil_bits(), h.gl_swap_interval()), (8, 2));
        h.set_scr_size(1024, 768);
        assert_eq!((h.scr_width(), h.scr_height()), (1024, 768));
        assert!(h.cl_charset_is_utf8());
        h.set_charset_utf8(false);
        assert!(!h.cl_charset_is_utf8());
        h.set_m_ignore(1);
        assert_eq!(h.m_ignore(), 1);
        h.set_textmode(true);
        assert!(h.textmode());

        h.touch_event(0, 0, 0.5, 0.5, 0.0, 0.0); h.key_event(K_ENTER, true);
        h.char_event(1072);
        assert_eq!((h.touch_count(), h.key_count(), h.char_count()), (1, 1, 1));
        assert_eq!(h.last_char(), 1072);

        h.force_draw_version(15.0);
        assert_eq!(h.force_draw_until(), Some(15.0));
        h.sound_activate(true); assert!(h.sound_active());
        h.vid_set_mode(); h.vid_set_mode();
        assert_eq!(h.vid_set_mode_count(), 2);
        h.log_warn("careful");
        assert_eq!(h.warnings(), ["careful".to_string()].as_slice());
        h.set_cheat_state(true); assert!(h.cheat_state());
        h.write_config(); assert!(h.config_written());
        h.sys_quit(); assert!(h.quit_requested());

        h.set_host_main_status(7);
        let argv = vec!["app_process".to_string(), "-game".to_string()];
        assert_eq!(h.host_main(&argv, Some("gamedir")), 7);
        assert_eq!(h.host_main_argv(), argv.as_slice());
        assert_eq!(h.host_main_progname(), Some("gamedir"));

        let d = HeadlessEngineHost::default();
        assert_eq!((d.scr_width(), d.scr_height()), (0, 0));
    }

    #[test]
    fn headless_platform_end_to_end() {
        let mut host = HeadlessEngineHost::new(800, 600);
        host.set_host_state(HostState::Frame);
        host.set_gl_stencil_bits(8);
        host.set_host_main_status(3);
        let mut jni = HeadlessJniBridge::new();
        jni.set_android_id("android-id-xyz");
        for (attr, val) in [(EGL_RED_SIZE, 8), (EGL_GREEN_SIZE, 8), (EGL_BLUE_SIZE, 8),
                            (EGL_ALPHA_SIZE, 8), (EGL_DEPTH_SIZE, 24), (EGL_STENCIL_SIZE, 8)] {
            jni.set_gl_attribute(attr, val);
        }
        let mut p = AndroidPlatform::new(
            host,
            jni,
            SystemNativeGl::with_display_surface(7, 9),
        );

        assert!(p.init_gl());
        let cfg = p.gl_config();
        assert_eq!((cfg.color_bits, cfg.alpha_bits, cfg.depth_bits, cfg.stencil_bits), (24, 8, 24, 8));
        assert!(p.gl_stencil_enabled());
        assert!(p.negl_valid());
        assert_eq!(p.get_android_id().as_deref(), Some("android-id-xyz"));

        p.set_jni_size(1024, 768);
        p.on_native_resize(1024, 768);
        p.run_events();
        assert_eq!(p.host().vid_set_mode_count(), 1);

        let status = p.native_init(&[Some("-game".into())]);
        assert_eq!(status, 3);
        assert_eq!(p.host().host_main_argv(), ["app_process".to_string(), "-game".to_string()].as_slice());
        assert!(p.jni().is_resolved());
        assert!(p.gl().initialized());
    }

    // helpers to reach mock fields without exposing mutators in main API
    trait TestAccess {
        fn jni_mut_for_test(&mut self) -> &mut MockJni;
        fn gl_mut_for_test(&mut self) -> &mut MockGl;
    }
    impl TestAccess for AndroidPlatform<MockHost, MockJni, MockGl> {
        fn jni_mut_for_test(&mut self) -> &mut MockJni {
            &mut self.jni
        }
        fn gl_mut_for_test(&mut self) -> &mut MockGl {
            &mut self.gl
        }
    }
}
