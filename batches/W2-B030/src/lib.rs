//! Порт `xash3d/engine/client/input.c` (983 строки) + `input.h` (58 строк)
//! в standalone Rust (zero deps).
//!
//! Чистая логика (таблица сканкодов, `Host_MapKey`, mouse-button edges,
//! joy/stick thresholds, sensitivity/`look_filter`, evdev-аккумуляция и
//! state-машины активации мыши) портирована по-настоящему.
//! SDL/Windows/evdev-IO, джойстик, тачскрин, VGUI/UI и клиентские DLL-колбэки
//! вынесены в локальные трейты [`PlatformInput`], [`EvdevPlatform`],
//! [`MoveProviders`], [`ClientMouse`], [`InputSink`]. Дефолты методов
//! платформенных трейтов — нейтральные (0/no-op, как оконные дефолты в
//! W3-B076), а реальные реализации лежат рядом: replayable-очереди
//! [`QueuedPlatformInput`]/[`QueuedEvdevPlatform`]/[`QueuedMoveProviders`]
//! (кормятся вызывающим, тестируются headless) и SDL2 FFI-поллер
//! [`Sdl2PlatformInput`] под `PlatformInput` (трейт SDL-shaped).
//!
//! Типы, уже существующие в других местах движка (`keydefs.h`, `common.h`,
//! `kbutton.h`, `usercmd_t`, `refdef`), помечены `dedup` — это минимальные
//! локальные копии только тех полей, что нужны `input.c`.

#![allow(non_snake_case)] // имена методов местами повторяют C-стиль для трассировки

// ---------------------------------------------------------------------------
// dedup: engine/keydefs.h — номера клавиш, передаваемые в Key_Event.
// ---------------------------------------------------------------------------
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
pub const K_WIN: i32 = 177;
pub const K_JOY1: i32 = 203;
pub const K_JOY2: i32 = 204;
pub const K_JOY3: i32 = 205;
pub const K_JOY4: i32 = 206;
pub const K_MWHEELDOWN: i32 = 239;
pub const K_MWHEELUP: i32 = 240;
pub const K_PAUSE: i32 = 255;
// C: K_MOUSE1..5 именно в таком порядке значений (MOUSE2=243, MOUSE3=242!)
pub const K_MOUSE1: i32 = 241;
pub const K_MOUSE2: i32 = 243;
pub const K_MOUSE3: i32 = 242;
pub const K_MOUSE4: i32 = 244;
pub const K_MOUSE5: i32 = 245;

/// dedup: `engine/common/mathlib.h` — индексы углов обзора.
pub const PITCH: usize = 0;
pub const YAW: usize = 1;
pub const ROLL: usize = 2;

/// dedup: `engine/common/common.h` `keydest_t` (порядок = значениям в C).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum KeyDest {
    Console = 0,
    Game = 1,
    Menu = 2,
    Message = 3,
}
impl Default for KeyDest {
    fn default() -> Self {
        KeyDest::Console
    }
}

/// dedup: `engine/common/common.h` `host_state` (только те значения,
/// что использует `Host_InputFrame`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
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
impl Default for HostState {
    fn default() -> Self {
        HostState::Init
    }
}

/// dedup: `input.h` `keyname_t`. Сама таблица `keynames[]` определена в
/// `engine/client/keys.c` (другой батч) — здесь только тип, как в C объявлен extern.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyName {
    pub name: &'static str,
    pub keynum: i32,
    pub binding: &'static str,
}
#[allow(non_camel_case_types)]
#[allow(non_camel_case_types)]
pub type keyname_t = KeyName;

/// dedup: `input.h` `Xash_Cursor` = `SDL_Cursor*` (SDL) или `void*`.
/// Локально — непрозрачный хэндл; интегратор подменяет реальной платформой.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct XashCursor(pub u64);

/// dedup: минимальное поле `usercmd_t`, которое трогает `IN_JoyAppendMove`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct UserCmd {
    pub forwardmove: f32,
    pub sidemove: f32,
}

/// dedup: минимальные поля `refdef`/`cl` оттуда, что читает `input.c`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewState {
    pub angles: [f32; 3], // cl_viewangles[PITCH/YAW/ROLL]
    pub fov_x: f32,
    pub paused: bool,
    pub intermission: bool,
}
impl Default for ViewState {
    fn default() -> Self {
        ViewState {
            angles: [0.0; 3],
            fov_x: 90.0,
            paused: false,
            intermission: false,
        }
    }
}
impl ViewState {
    pub fn pitch(&self) -> f32 {
        self.angles[PITCH]
    }
    pub fn yaw(&self) -> f32 {
        self.angles[YAW]
    }
}

/// `bound(-90, pitch, 90)` из `IN_EngineAppendMove`.
pub fn bound_pitch(pitch: f32) -> f32 {
    pitch.clamp(-90.0, 90.0)
}

// ---------------------------------------------------------------------------
// Платформенные трейты. Дефолты — нейтральные (0 / no-op / None / пусто),
// как оконные дефолты в W3-B076: голая структура на трейтах не падает,
// а молчит; реальные поллеры — Queued* и Sdl2PlatformInput ниже.
// ---------------------------------------------------------------------------

/// Источник платформенных событий мыши (SDL в C). Дефолты нейтральные;
/// реальные реализации: [`QueuedPlatformInput`] (очередь от вызывающего)
/// и [`Sdl2PlatformInput`] (SDL2 FFI).
pub trait PlatformInput {
    /// C: `SDL_GetMouseState` (абсолютная позиция). Дефолт — (0,0).
    fn mouse_state(&mut self) -> (i32, i32) {
        (0, 0)
    }
    /// C: `SDL_GetRelativeMouseState` (дельта с прошлого вызова). Дефолт — (0,0).
    fn relative_mouse_state(&mut self) -> (i32, i32) {
        (0, 0)
    }
    /// C: `SDL_WarpMouseInWindow`. Дефолт — no-op.
    fn warp_mouse(&mut self, _x: i32, _y: i32) {}
    /// C: `SDL_ShowCursor`. Дефолт — no-op.
    fn show_cursor(&mut self, _show: bool) {}
    /// C: `SDL_SetCursor`. Дефолт — no-op.
    fn set_cursor(&mut self, _cursor: &XashCursor) {}
    /// C: `SDL_SetRelativeMouseMode`. Дефолт — no-op.
    fn set_relative_mouse_mode(&mut self, _on: bool) {}
    /// C: `SDL_SetWindowGrab`. Дефолт — no-op.
    fn set_window_grab(&mut self, _on: bool) {}
    /// Win32-путь из `input.h`: `IN_WndProc(void*, uint, uint, long)`.
    /// Дефолт — 0 (сообщение не обработано платформой). Реальные
    /// реализации декодируют WM_MOUSEMOVE/кнопки/колесо (см. `decode_wndproc`).
    fn wnd_proc(&mut self, _hwnd: usize, _msg: u32, _wparam: u32, _lparam: i64) -> i64 {
        0
    }
}

/// Платформа без поллинга: все методы — нейтральные дефолты трейта.
/// Имя сохранено для совместимости; живой поллинг дают
/// [`QueuedPlatformInput`] и [`Sdl2PlatformInput`].
pub type NullPlatform = UnsupportedPlatform;

/// Платформа без поллинга (нейтральные дефолты трейта).
pub struct UnsupportedPlatform;
impl PlatformInput for UnsupportedPlatform {}

/// evdev-IO (`/dev/input`, ioctl EVIOCGRAB/EVIOCGBIT) — за этим трейтом.
/// Дефолты нейтральные (open -> None, read -> пусто); реальная реализация —
/// [`QueuedEvdevPlatform`] (очередь событий по fd, кандидаты autodetect'а
/// кормит вызывающий после ioctl-проб).
pub trait EvdevPlatform {
    /// Дефолт — no-op (на desktop ordinarily не нужны su/SELinux-костыли C).
    fn check_permissions(&mut self) {}
    /// Дефолт — no-op: устройства не добавляются.
    fn autodetect(&mut self, _state: &mut EvdevState) {}
    /// Дефолт — None (открыть не удалось).
    fn open_device(&mut self, _path: &str) -> Option<i32> {
        None
    }
    /// Дефолт — no-op.
    fn close_device(&mut self, _fd: i32) {}
    /// Дефолт — no-op.
    fn grab_device(&mut self, _fd: i32, _grab: bool) {}
    /// Дефолт — пустой кадр (нет событий).
    fn read_events(&mut self, _fd: i32) -> Vec<EvdevRawEvent> {
        Vec::new()
    }
}

/// Джойстик/тачскрин (`joyinput.h`, `touch.h`) — опросы за этим трейтом.
/// Возвраты — как out-параметры в C: `(forward, side, yaw, pitch)` для
/// `Joy_FinalizeMove`/`Touch_GetMove` в `Host_InputFrame` и
/// `(forward, side, dyaw, dpitch)` в `IN_EngineAppendMove` — порядок
/// уточнён в соответствующих методах.
pub trait MoveProviders {
    /// Дефолт — no-op.
    fn joy_init(&mut self) {}
    /// Дефолт — все нули (стик в покое), как пустой `Joy_FinalizeMove`.
    fn joy_finalize_move(&mut self) -> (f32, f32, f32, f32) {
        (0.0, 0.0, 0.0, 0.0)
    }
    /// Дефолт — все нули (нет тач-вклада).
    fn touch_get_move(&mut self) -> (f32, f32, f32, f32) {
        (0.0, 0.0, 0.0, 0.0)
    }
}

/// Куда уходят `Key_Event`, `Cmd_ExecuteString("-forward", ...)`,
/// `Key_ClearStates()` и `Cbuf_Execute()`. Дефолты — no-op (внешний движок);
/// записывающие фейки в тестах переопределяют.
pub trait InputSink {
    fn key_event(&mut self, _key: i32, _down: bool) {}
    fn execute_string(&mut self, _cmd: &str) {}
    fn clear_states(&mut self) {}
    fn cbuf_execute(&mut self) {}
}

/// Клиентская DLL (`clgame.dllFuncs.*`) + VGUI/UI-курсор.
pub trait ClientMouse {
    fn activate_mouse(&mut self) {}
    fn deactivate_mouse(&mut self) {}
    fn mouse_event(&mut self, _mstate: u32) {}
    fn look_event(&mut self, _yaw: f32, _pitch: f32) {}
    fn move_event(&mut self, _forward: f32, _side: f32) {}
    fn show_ui_cursor(&mut self, _show: bool) {}
    fn vgui_mouse_move(&mut self, _x: i32, _y: i32) {}
    fn ui_mouse_move(&mut self, _x: i32, _y: i32) {}
}

/// UI/view-снимок, который в C читают глобалками (`UI_IsVisible`,
/// `CL_Active`, `host.mouse_visible`, `UI_MouseInRect`, `vid_fullscreen`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct UiContext {
    pub client_active: bool, // CL_Active()
    pub mouse_visible: bool, // host.mouse_visible (VGUI захватил мышь)
    pub ui_visible: bool, //    UI_IsVisible()
    pub mouse_in_rect: bool, // UI_MouseInRect()
    /// `vid_fullscreen != NULL && vid_fullscreen->integer == 0`
    pub vid_windowed: bool,
}

// ---------------------------------------------------------------------------
// Конкретные реализации платформенных трейтов (REALIZATION).
// Queued* — replayable-очереди: вызывающий кормит событиями (тесты,
// replay демок, headless), поллинг потребляет их по SDL-семантике.
// Sdl2PlatformInput — живой SDL2 FFI-поллер (стиль W3-B076).
// ---------------------------------------------------------------------------

use std::collections::{BTreeMap, VecDeque};

/// Win32-сообщения мыши (dedup: winuser.h) для `IN_WndProc`-декодирования.
pub const WM_MOUSEMOVE: u32 = 0x0200;
pub const WM_LBUTTONDOWN: u32 = 0x0201;
pub const WM_LBUTTONUP: u32 = 0x0202;
pub const WM_RBUTTONDOWN: u32 = 0x0204;
pub const WM_RBUTTONUP: u32 = 0x0205;
pub const WM_MBUTTONDOWN: u32 = 0x0207;
pub const WM_MBUTTONUP: u32 = 0x0208;
pub const WM_MOUSEWHEEL: u32 = 0x020A;

/// Координаты из `lparam`: младшее/старшее слова как знаковые i16 (Win32).
pub fn wndproc_coords(lparam: i64) -> (i32, i32) {
    (
        (lparam & 0xFFFF) as i16 as i32,
        ((lparam >> 16) & 0xFFFF) as i16 as i32,
    )
}

/// Дельта колеса из старшего слова `wparam` (кратна 120, WHEEL_DELTA).
pub fn wndproc_wheel_delta(wparam: u32) -> i32 {
    ((wparam >> 16) & 0xFFFF) as i16 as i32
}

/// Результат декодирования одного Win32-сообщения мыши.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WndProcEffect {
    None,
    Move { x: i32, y: i32 },
    Button { index: u8, down: bool, x: i32, y: i32 },
    Wheel { delta: i32 },
}

/// Чистое декодирование `IN_WndProc`-сообщений мыши; прочее — `None`.
pub fn decode_wnd_proc(msg: u32, wparam: u32, lparam: i64) -> WndProcEffect {
    let (x, y) = wndproc_coords(lparam);
    match msg {
        WM_MOUSEMOVE => WndProcEffect::Move { x, y },
        WM_LBUTTONDOWN => WndProcEffect::Button { index: 0, down: true, x, y },
        WM_LBUTTONUP => WndProcEffect::Button { index: 0, down: false, x, y },
        WM_RBUTTONDOWN => WndProcEffect::Button { index: 1, down: true, x, y },
        WM_RBUTTONUP => WndProcEffect::Button { index: 1, down: false, x, y },
        WM_MBUTTONDOWN => WndProcEffect::Button { index: 2, down: true, x, y },
        WM_MBUTTONUP => WndProcEffect::Button { index: 2, down: false, x, y },
        WM_MOUSEWHEEL => WndProcEffect::Wheel { delta: wndproc_wheel_delta(wparam) },
        _ => WndProcEffect::None,
    }
}

/// Одно событие очереди [`QueuedPlatformInput`] (модель SDL-моушн/кнопок).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueuedPlatformEvent {
    /// Абсолютное движение: позиция ставится, дельта уходит в relative-аккум.
    MouseMove { x: i32, y: i32 },
    /// Относительное движение (relative-mode): позиция и дельта сдвигаются.
    MouseMotion { dx: i32, dy: i32 },
    /// Кнопка `index` (0=L,1=R,2=M...) нажата/отпущена: бит в маске кнопок.
    MouseButton { index: u8, down: bool },
    /// Программный warp: позиция ставится, relative-аккум НЕ трогается
    /// (warp — не физическое движение; движок глушит его через ignore_warp).
    Warp { x: i32, y: i32 },
    ShowCursor(bool),
    SetRelativeMode(bool),
    SetWindowGrab(bool),
}

/// Replayable [`PlatformInput`]: вызывающий кормит очередь событиями,
/// поллинг потребляет по SDL-семантике (`relative_mouse_state` — дельта
/// с прошлого вызова с последующим сбросом, как `SDL_GetRelativeMouseState`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct QueuedPlatformInput {
    queue: VecDeque<QueuedPlatformEvent>,
    /// Абсолютная позиция мыши.
    pub mouse: (i32, i32),
    /// Накопленная relative-дельта с прошлого relative-вызова.
    pub relative: (i32, i32),
    /// Маска кнопок (бит i = кнопка i зажата).
    pub buttons: u32,
    pub cursor_visible: bool,
    pub cursor: Option<XashCursor>,
    pub relative_mode: bool,
    pub grabbed: bool,
    /// Суммарная дельта колеса из `wnd_proc` (WM_MOUSEWHEEL).
    pub wheel_delta: i32,
    /// Лог warp-вызовов (x,y) в порядке исполнения.
    pub warp_log: Vec<(i32, i32)>,
    /// Лог всех `wnd_proc` вызовов (hwnd,msg,wparam,lparam).
    pub wndproc_log: Vec<(usize, u32, u32, i64)>,
}

impl QueuedPlatformInput {
    pub fn new() -> Self {
        QueuedPlatformInput::default()
    }
    pub fn with_events(events: impl IntoIterator<Item = QueuedPlatformEvent>) -> Self {
        let mut s = Self::new();
        s.push_events(events);
        s
    }
    pub fn push_event(&mut self, ev: QueuedPlatformEvent) {
        self.queue.push_back(ev);
    }
    pub fn push_events(&mut self, events: impl IntoIterator<Item = QueuedPlatformEvent>) {
        self.queue.extend(events);
    }
    /// Непотреблённых событий в очереди.
    pub fn pending(&self) -> usize {
        self.queue.len()
    }
    /// Применить все queued-события к состоянию; вернуть, сколько было.
    pub fn poll_events(&mut self) -> usize {
        let mut n = 0;
        while let Some(ev) = self.queue.pop_front() {
            n += 1;
            match ev {
                QueuedPlatformEvent::MouseMove { x, y } => {
                    self.relative.0 += x - self.mouse.0;
                    self.relative.1 += y - self.mouse.1;
                    self.mouse = (x, y);
                }
                QueuedPlatformEvent::MouseMotion { dx, dy } => {
                    self.mouse.0 += dx;
                    self.mouse.1 += dy;
                    self.relative.0 += dx;
                    self.relative.1 += dy;
                }
                QueuedPlatformEvent::MouseButton { index, down } => {
                    if down {
                        self.buttons |= 1u32 << index;
                    } else {
                        self.buttons &= !(1u32 << index);
                    }
                }
                QueuedPlatformEvent::Warp { x, y } => {
                    self.mouse = (x, y);
                    self.warp_log.push((x, y));
                }
                QueuedPlatformEvent::ShowCursor(v) => self.cursor_visible = v,
                QueuedPlatformEvent::SetRelativeMode(v) => self.relative_mode = v,
                QueuedPlatformEvent::SetWindowGrab(v) => self.grabbed = v,
            }
        }
        n
    }
    fn apply_wndproc(&mut self, effect: WndProcEffect) {
        match effect {
            WndProcEffect::None => {}
            WndProcEffect::Move { x, y } => {
                self.relative.0 += x - self.mouse.0;
                self.relative.1 += y - self.mouse.1;
                self.mouse = (x, y);
            }
            WndProcEffect::Button { index, down, x, y } => {
                self.mouse = (x, y);
                if down {
                    self.buttons |= 1u32 << index;
                } else {
                    self.buttons &= !(1u32 << index);
                }
            }
            WndProcEffect::Wheel { delta } => self.wheel_delta += delta,
        }
    }
}

impl PlatformInput for QueuedPlatformInput {
    fn mouse_state(&mut self) -> (i32, i32) {
        self.poll_events();
        self.mouse
    }
    fn relative_mouse_state(&mut self) -> (i32, i32) {
        self.poll_events();
        let r = self.relative;
        self.relative = (0, 0); // SDL: дельта с прошлого вызова
        r
    }
    fn warp_mouse(&mut self, x: i32, y: i32) {
        self.mouse = (x, y);
        self.warp_log.push((x, y));
    }
    fn show_cursor(&mut self, show: bool) {
        self.cursor_visible = show;
    }
    fn set_cursor(&mut self, cursor: &XashCursor) {
        self.cursor = Some(*cursor);
    }
    fn set_relative_mouse_mode(&mut self, on: bool) {
        self.relative_mode = on;
    }
    fn set_window_grab(&mut self, on: bool) {
        self.grabbed = on;
    }
    fn wnd_proc(&mut self, hwnd: usize, msg: u32, wparam: u32, lparam: i64) -> i64 {
        self.wndproc_log.push((hwnd, msg, wparam, lparam));
        self.apply_wndproc(decode_wnd_proc(msg, wparam, lparam));
        0
    }
}

/// SDL2 FFI-подмножество мыши/окна (стиль `sdl2_ffi` в W3-B076:
/// `#[link(name = "SDL2")] extern "C"`, хэндлы окон — `usize`, 0 = нет окна).
mod sdl2_ffi {
    use std::os::raw::{c_int, c_void};

    #[link(name = "SDL2")]
    extern "C" {
        fn SDL_GetMouseState(x: *mut c_int, y: *mut c_int) -> u32;
        fn SDL_GetRelativeMouseState(x: *mut c_int, y: *mut c_int) -> u32;
        fn SDL_WarpMouseInWindow(window: *mut c_void, x: c_int, y: c_int);
        fn SDL_ShowCursor(toggle: c_int) -> c_int;
        fn SDL_SetCursor(cursor: *mut c_void);
        fn SDL_SetRelativeMouseMode(enabled: c_int) -> c_int;
        fn SDL_SetWindowGrab(window: *mut c_void, grabbed: c_int);
    }

    fn handle(window: usize) -> *mut c_void {
        window as *mut c_void
    }

    pub(super) fn get_mouse_state() -> (i32, i32) {
        let (mut x, mut y) = (0, 0);
        unsafe {
            SDL_GetMouseState(&mut x, &mut y);
        }
        (x, y)
    }
    pub(super) fn get_relative_mouse_state() -> (i32, i32) {
        let (mut x, mut y) = (0, 0);
        unsafe {
            SDL_GetRelativeMouseState(&mut x, &mut y);
        }
        (x, y)
    }
    pub(super) fn warp_mouse(window: usize, x: i32, y: i32) {
        if window != 0 {
            unsafe { SDL_WarpMouseInWindow(handle(window), x, y) }
        }
    }
    pub(super) fn show_cursor(show: bool) {
        unsafe {
            SDL_ShowCursor(if show { 1 } else { 0 });
        }
    }
    pub(super) fn set_cursor(cursor: u64) {
        // XashCursor хранит SDL_Cursor* как u64; 0 = NULL (force redraw в SDL).
        unsafe { SDL_SetCursor(cursor as *mut c_void) }
    }
    pub(super) fn set_relative_mouse_mode(on: bool) {
        unsafe {
            SDL_SetRelativeMouseMode(if on { 1 } else { 0 });
        }
    }
    pub(super) fn set_window_grab(window: usize, on: bool) {
        if window != 0 {
            unsafe { SDL_SetWindowGrab(handle(window), if on { 1 } else { 0 }) }
        }
    }
}

/// Живой SDL2-поллер [`PlatformInput`]: все методы (кроме Win32 `wnd_proc`)
/// идут в libSDL2. Хранит только `SDL_Window*` как `usize` (0 = окна нет:
/// warp/grab тогда no-op — как guard'ы в W3-B076).
#[derive(Debug, Clone, Copy, Default)]
pub struct Sdl2PlatformInput {
    window: usize,
}

/// Алиас имени в стиле W3-B076 (`RealSdlEvents`).
pub type RealSdlPlatformInput = Sdl2PlatformInput;

impl Sdl2PlatformInput {
    /// Без окна: warp/grab — no-op, остальное ходит в SDL напрямую.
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
}

impl PlatformInput for Sdl2PlatformInput {
    fn mouse_state(&mut self) -> (i32, i32) {
        sdl2_ffi::get_mouse_state()
    }
    fn relative_mouse_state(&mut self) -> (i32, i32) {
        sdl2_ffi::get_relative_mouse_state()
    }
    fn warp_mouse(&mut self, x: i32, y: i32) {
        sdl2_ffi::warp_mouse(self.window, x, y)
    }
    fn show_cursor(&mut self, show: bool) {
        sdl2_ffi::show_cursor(show)
    }
    fn set_cursor(&mut self, cursor: &XashCursor) {
        sdl2_ffi::set_cursor(cursor.0)
    }
    fn set_relative_mouse_mode(&mut self, on: bool) {
        sdl2_ffi::set_relative_mouse_mode(on)
    }
    fn set_window_grab(&mut self, on: bool) {
        sdl2_ffi::set_window_grab(self.window, on)
    }
    /// Win32-пути у SDL-поллера нет: сообщение декодируется чистой
    /// логикой `decode_wnd_proc` (совместимость трейта) и не применяется —
    /// возврат 0.
    fn wnd_proc(&mut self, _hwnd: usize, msg: u32, wparam: u32, lparam: i64) -> i64 {
        let _ = decode_wnd_proc(msg, wparam, lparam);
        0
    }
}

/// Кандидат autodetect'а evdev: путь и результат ioctl-проб
/// вызывающего (`evdev_device_qualifies` по EVIOCGBIT/.. в реальной жизни).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueuedEvdevCandidate {
    pub path: String,
    pub qualifies: bool,
}
impl QueuedEvdevCandidate {
    pub fn new(path: impl Into<String>, qualifies: bool) -> Self {
        QueuedEvdevCandidate { path: path.into(), qualifies }
    }
}

/// Replayable [`EvdevPlatform`]: fd выдаёт сам (от 100), события по fd
/// кормит вызывающий, `read_events` вычитывает очередь досуха.
/// Запрещённые вызывающим пути (`deny_path`) не открываются.
#[derive(Debug, Clone, PartialEq)]
pub struct QueuedEvdevPlatform {
    pub permissions_checked: bool,
    /// Лог успешных open: (path, fd) в порядке исполнения.
    pub opened: Vec<(String, i32)>,
    /// Лог close по fd.
    pub closed: Vec<i32>,
    queues: BTreeMap<i32, VecDeque<EvdevRawEvent>>,
    grabbed: BTreeMap<i32, bool>,
    path_to_fd: BTreeMap<String, i32>,
    denied: Vec<String>,
    candidates: Vec<QueuedEvdevCandidate>,
    next_fd: i32,
}
impl Default for QueuedEvdevPlatform {
    fn default() -> Self {
        QueuedEvdevPlatform {
            permissions_checked: false,
            opened: Vec::new(),
            closed: Vec::new(),
            queues: BTreeMap::new(),
            grabbed: BTreeMap::new(),
            path_to_fd: BTreeMap::new(),
            denied: Vec::new(),
            candidates: Vec::new(),
            next_fd: 100,
        }
    }
}
impl QueuedEvdevPlatform {
    pub fn new() -> Self {
        Self::default()
    }
    /// Путь никогда не откроется (`open_device` -> None).
    pub fn deny_path(&mut self, path: impl Into<String>) {
        self.denied.push(path.into());
    }
    /// Добавить кандидата для `autodetect` (в порядке вызова).
    pub fn add_candidate(&mut self, path: impl Into<String>, qualifies: bool) {
        self.candidates.push(QueuedEvdevCandidate::new(path, qualifies));
    }
    pub fn push_event(&mut self, fd: i32, ev: EvdevRawEvent) {
        self.queues.entry(fd).or_default().push_back(ev);
    }
    pub fn push_events(&mut self, fd: i32, events: impl IntoIterator<Item = EvdevRawEvent>) {
        self.queues.entry(fd).or_default().extend(events);
    }
    /// Событий в очереди fd (неизвестный fd — 0).
    pub fn pending(&self, fd: i32) -> usize {
        self.queues.get(&fd).map(|q| q.len()).unwrap_or(0)
    }
    pub fn is_open(&self, fd: i32) -> bool {
        self.queues.contains_key(&fd)
    }
    pub fn is_grabbed(&self, fd: i32) -> bool {
        self.grabbed.get(&fd).copied().unwrap_or(false)
    }
}
impl EvdevPlatform for QueuedEvdevPlatform {
    fn check_permissions(&mut self) {
        // Desktop-путь: ничего не нужно; флаг — для наблюдаемости в тестах.
        self.permissions_checked = true;
    }
    fn autodetect(&mut self, state: &mut EvdevState) {
        let candidates: Vec<QueuedEvdevCandidate> = self.candidates.clone();
        for cand in candidates {
            if !cand.qualifies || state.devices >= MAX_EVDEV_DEVICES {
                continue;
            }
            if (0..state.devices).any(|i| state.paths[i] == cand.path) {
                continue; // уже открыто в state
            }
            if let Some(fd) = self.open_device(&cand.path) {
                let index = state.devices;
                state.fds[index] = fd;
                state.paths[index] = cand.path;
                state.devices += 1;
            }
        }
    }
    fn open_device(&mut self, path: &str) -> Option<i32> {
        if self.denied.iter().any(|p| p == path) {
            return None;
        }
        if let Some(fd) = self.path_to_fd.get(path) {
            return Some(*fd); // повторный open того же пути — тот же fd
        }
        let fd = self.next_fd;
        self.next_fd += 1;
        self.queues.insert(fd, VecDeque::new());
        self.grabbed.insert(fd, false);
        self.path_to_fd.insert(path.to_string(), fd);
        self.opened.push((path.to_string(), fd));
        Some(fd)
    }
    fn close_device(&mut self, fd: i32) {
        if self.queues.remove(&fd).is_some() {
            self.grabbed.remove(&fd);
            if let Some(path) = self.path_to_fd.iter().find(|(_, f)| **f == fd).map(|(p, _)| p.clone()) {
                self.path_to_fd.remove(&path);
            }
            self.closed.push(fd);
        }
    }
    fn grab_device(&mut self, fd: i32, grab: bool) {
        if self.is_open(fd) {
            self.grabbed.insert(fd, grab);
        }
    }
    fn read_events(&mut self, fd: i32) -> Vec<EvdevRawEvent> {
        match self.queues.get_mut(&fd) {
            Some(q) => q.drain(..).collect(),
            None => Vec::new(),
        }
    }
}

/// Replayable [`MoveProviders`]: вызывающий кормит очереди joy/touch-сэмплов
/// `(forward, side, yaw, pitch)`, поллинг отдаёт их по одному; пустая
/// очередь — нули (стик в покое), как у живого провайдера без вклада.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct QueuedMoveProviders {
    joy_queue: VecDeque<(f32, f32, f32, f32)>,
    touch_queue: VecDeque<(f32, f32, f32, f32)>,
    pub joy_initialized: bool,
    /// Сколько раз опросили joy / touch (последний сэмпл не повторяется).
    pub joy_polls: usize,
    pub touch_polls: usize,
}
impl QueuedMoveProviders {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn push_joy(&mut self, forward: f32, side: f32, yaw: f32, pitch: f32) {
        self.joy_queue.push_back((forward, side, yaw, pitch));
    }
    pub fn push_touch(&mut self, forward: f32, side: f32, yaw: f32, pitch: f32) {
        self.touch_queue.push_back((forward, side, yaw, pitch));
    }
    pub fn push_joy_many(&mut self, samples: impl IntoIterator<Item = (f32, f32, f32, f32)>) {
        self.joy_queue.extend(samples);
    }
    pub fn push_touch_many(&mut self, samples: impl IntoIterator<Item = (f32, f32, f32, f32)>) {
        self.touch_queue.extend(samples);
    }
    pub fn joy_pending(&self) -> usize {
        self.joy_queue.len()
    }
    pub fn touch_pending(&self) -> usize {
        self.touch_queue.len()
    }
}
impl MoveProviders for QueuedMoveProviders {
    fn joy_init(&mut self) {
        self.joy_initialized = true;
    }
    fn joy_finalize_move(&mut self) -> (f32, f32, f32, f32) {
        self.joy_polls += 1;
        self.joy_queue.pop_front().unwrap_or((0.0, 0.0, 0.0, 0.0))
    }
    fn touch_get_move(&mut self) -> (f32, f32, f32, f32) {
        self.touch_polls += 1;
        self.touch_queue.pop_front().unwrap_or((0.0, 0.0, 0.0, 0.0))
    }
}

// ---------------------------------------------------------------------------
// Конфиг (cvar'ы из IN_StartupMouse / IN_Init) — значения по умолчанию как в C.
// ---------------------------------------------------------------------------
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MouseConfig {
    pub m_ignore: bool, // DEFAULT_M_IGNORE (desktop "0", Android "1")
    pub m_enginemouse: bool,
    pub m_enginesens: f32,
    pub m_pitch: f32,
    pub m_yaw: f32,
    pub look_filter: bool,
    pub cl_forwardspeed: f32,
    pub cl_backspeed: f32,
    pub cl_sidespeed: f32,
}
impl Default for MouseConfig {
    fn default() -> Self {
        MouseConfig {
            m_ignore: false,
            m_enginemouse: false,
            m_enginesens: 0.3,
            m_pitch: 0.022,
            m_yaw: 0.022,
            look_filter: false,
            cl_forwardspeed: 400.0,
            cl_backspeed: 400.0,
            cl_sidespeed: 400.0,
        }
    }
}

// ---------------------------------------------------------------------------
// scan_to_key + Host_MapKey (чистые, дословно из input.c)
// ---------------------------------------------------------------------------

/// `static byte scan_to_key[128]` из `input.c` (значения — keynum'ы keydefs.h).
pub const SCAN_TO_KEY: [i32; 128] = [
    0, 27, b'1' as i32, b'2' as i32, b'3' as i32, b'4' as i32, b'5' as i32, b'6' as i32,
    b'7' as i32, b'8' as i32, b'9' as i32, b'0' as i32, b'-' as i32, b'=' as i32, K_BACKSPACE, 9,
    b'q' as i32, b'w' as i32, b'e' as i32, b'r' as i32, b't' as i32, b'y' as i32, b'u' as i32,
    b'i' as i32, b'o' as i32, b'p' as i32, b'[' as i32, b']' as i32, 13, K_CTRL, b'a' as i32,
    b's' as i32, b'd' as i32, b'f' as i32, b'g' as i32, b'h' as i32, b'j' as i32, b'k' as i32,
    b'l' as i32, b';' as i32, b'\'' as i32, b'`' as i32, K_SHIFT, b'\\' as i32, b'z' as i32,
    b'x' as i32, b'c' as i32, b'v' as i32, b'b' as i32, b'n' as i32, b'm' as i32, b',' as i32,
    b'.' as i32, b'/' as i32, K_SHIFT, b'*' as i32, K_ALT, b' ' as i32, K_CAPSLOCK,
    K_F1, K_F2, K_F3, K_F4, K_F5, K_F6, K_F7, K_F8, K_F9, K_F10, K_PAUSE, 0, K_HOME, K_UPARROW,
    K_PGUP, K_KP_MINUS, K_LEFTARROW, K_KP_5, K_RIGHTARROW, K_KP_PLUS, K_END, K_DOWNARROW, K_PGDN,
    K_INS, K_DEL, 0, 0, 0, K_F11, K_F12, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
];

/// `Host_MapKey(int key)`: `modified = (key >> 16) & 255`;
/// `>127 -> 0`; бит 24 — extended (клавиатура vs keypad).
pub fn host_map_key(key: i32) -> i32 {
    let modified = (key >> 16) & 255;
    if modified > 127 {
        return 0;
    }
    let is_extended = key & (1 << 24) != 0;
    let result = SCAN_TO_KEY[modified as usize];
    if !is_extended {
        match result {
            K_HOME => K_KP_HOME,
            K_UPARROW => K_KP_UPARROW,
            K_PGUP => K_KP_PGUP,
            K_LEFTARROW => K_KP_LEFTARROW,
            K_RIGHTARROW => K_KP_RIGHTARROW,
            K_END => K_KP_END,
            K_DOWNARROW => K_KP_DOWNARROW,
            K_PGDN => K_KP_PGDN,
            K_INS => K_KP_INS,
            K_DEL => K_KP_DEL,
            _ => result,
        }
    } else {
        match result {
            K_PAUSE => K_KP_NUMLOCK,
            0x0D => K_KP_ENTER,
            0x2F => K_KP_SLASH,
            0xAF => K_KP_PLUS,
            _ => result,
        }
    }
}

// ---------------------------------------------------------------------------
// Mouse sensitivity / look_filter (чистая математика из input.c)
// ---------------------------------------------------------------------------

/// `(float)cl.refdef.fov_x / 90.0f` из `IN_EngineAppendMove`.
/// Нелинейного accel в C нет: чувствительность строго линейна от fov.
pub fn sensitivity_factor(fov_x: f32) -> f32 {
    fov_x / 90.0f32
}

/// `pitch += dy * m_pitch * sens; yaw -= dx * m_yaw * sens`
/// (знак yaw инвертирован, как в C). Возврат `(dpitch, dyaw)`.
pub fn mouse_look_delta(dx: f32, dy: f32, cfg: &MouseConfig, sensitivity: f32) -> (f32, f32) {
    (dy * cfg.m_pitch * sensitivity, -dx * cfg.m_yaw * sensitivity)
}

// ---------------------------------------------------------------------------
// kbutton edges: трекер «кнопка удерживается клавишами» — dedup:
// `kbutton_t { int down[2]; int state; }` из common/kbutton.h уже портирован
// в батче W0-B003; здесь локальный edge-трекер с той же shape-логикой
// (2 слота источников, low bit = down) для проверки down/up переходов,
// которые в input.c приходят парами Key_Event(key, true/false).
// ---------------------------------------------------------------------------
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct KButton {
    pub down: [i32; 2],
    pub state: i32,
}
impl KButton {
    pub fn new() -> Self {
        KButton::default()
    }
    pub fn is_down(&self) -> bool {
        self.state & 1 != 0
    }
    /// Нажатие источника `keynum` (0 = «никакая клавиша», sentinel пустого слота).
    /// Повтор того же источника игнорируется; третий источник при полных
    /// слотах игнорируется (как фиксированный массив на 2 в C).
    pub fn key_down(&mut self, keynum: i32) {
        if keynum == 0 || self.down.contains(&keynum) {
            return;
        }
        if self.down[0] == 0 {
            self.down[0] = keynum;
        } else if self.down[1] == 0 {
            self.down[1] = keynum;
        } else {
            return;
        }
        self.state |= 1;
    }
    /// Отпускание источника. Кнопка остаётся down, пока жив второй слот.
    pub fn key_up(&mut self, keynum: i32) {
        for slot in self.down.iter_mut() {
            if *slot == keynum {
                *slot = 0;
            }
        }
        if self.down == [0, 0] {
            self.state &= !1;
        }
    }
    pub fn clear(&mut self) {
        self.down = [0, 0];
        self.state = 0;
    }
}

/// Чистое ядро цикла `IN_MouseEvent`: по битам `mstate` против
/// `old` порождает `(K_MOUSE1 + i, down)` переходы, как в C
/// (`(mstate & 1<<i) && !(old & 1<<i)` → down, наоборот → up).
/// NB quirks C: ключи идут подряд 241,242,243,.. хотя именованные
/// `K_MOUSE2=243`/`K_MOUSE3=242` переставлены; биты >= `buttons`
/// в события не попадают (но вызывающий сохраняет полный `old=mstate`).
pub fn mouse_button_edges(mstate: u32, old: u32, buttons: i32) -> Vec<(i32, bool)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < buttons {
        let bit = 1u32 << i;
        if mstate & bit != 0 && old & bit == 0 {
            out.push((K_MOUSE1 + i, true));
        }
        if mstate & bit == 0 && old & bit != 0 {
            out.push((K_MOUSE1 + i, false));
        }
        i += 1;
    }
    out
}

// ---------------------------------------------------------------------------
// evdev (USE_EVDEV): состояние + чистые решения; IO — за EvdevPlatform.
// ---------------------------------------------------------------------------
pub const MAX_EVDEV_DEVICES: usize = 5;

// linux/input-event-codes.h (dedup: платформенные константы ядра Linux)
pub const EV_KEY: u16 = 0x01;
pub const EV_REL: u16 = 0x02;
pub const REL_X: i32 = 0;
pub const REL_Y: i32 = 1;
pub const REL_WHEEL: i32 = 8;
pub const KEY_LEFTCTRL: i32 = 29;
pub const KEY_SPACE: i32 = 57;
pub const BTN_LEFT: i32 = 0x110;
pub const BTN_MIDDLE: i32 = 0x111;
pub const BTN_RIGHT: i32 = 0x112;
pub const BTN_MOUSE: i32 = BTN_LEFT;

/// `#define EV_HASBIT(x, y) (x[y/32] & (1 << y%32))`
pub fn ev_has_bit(bits: &[u32], bit: usize) -> bool {
    match bits.get(bit / 32) {
        Some(word) => word & (1u32 << (bit % 32)) != 0,
        None => false,
    }
}

/// Решение из `Evdev_Autodetect_f` после ioctl'ов: открыть ли устройство.
/// Комбинация Ctrl+Space (клавиатура) открывается сразу; иначе нужна
///_btn_-мышь с относительными осями X, Y и колесом.
pub fn evdev_device_qualifies(
    has_ev_key: bool,
    has_leftctrl: bool,
    has_space: bool,
    has_btn_mouse: bool,
    has_ev_rel: bool,
    has_rel_x: bool,
    has_rel_y: bool,
    has_rel_wheel: bool,
) -> bool {
    if !has_ev_key {
        return false;
    }
    if has_leftctrl && has_space {
        return true;
    }
    if !has_btn_mouse {
        return false;
    }
    if has_ev_rel {
        return has_rel_x && has_rel_y && has_rel_wheel;
    }
    false
}

/// Сырое событие evdev после чтения: платформа приводит `struct input_event`
/// (16 байт) к одному из этих вариантов.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvdevRawEvent {
    RelX(i32),
    RelY(i32),
    RelWheel(i32),
    Key { code: i32, value: i32 },
}

#[derive(Debug, Clone, PartialEq)]
pub struct EvdevState {
    pub initialized: bool,
    pub devices: usize,
    pub fds: [i32; MAX_EVDEV_DEVICES],
    pub paths: [String; MAX_EVDEV_DEVICES],
    pub grab: bool,
    pub grabtime: f32,
    pub x: f32,
    pub y: f32,
}
impl Default for EvdevState {
    fn default() -> Self {
        EvdevState {
            initialized: false,
            devices: 0,
            fds: [-1; MAX_EVDEV_DEVICES],
            paths: std::array::from_fn(|_| String::new()),
            grab: false,
            grabtime: 0.0,
            x: 0.0,
            y: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum EvdevOpenResult {
    Opened { index: usize, fd: i32 },
    AlreadyOpen { index: usize },
    Full,
    PlatformFailed,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EvdevCloseResult {
    pub index: usize,
    pub fd: i32,
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct EvdevFrameOutcome {
    pub dx: i32,
    pub dy: i32,
    /// Устройства, которым в этом кадре нужен EVIOCGRAB(1) + Key_ClearStates
    /// (условие `grab && grabtime <= realtime` после событий устройства).
    pub grabbed_devices: Vec<usize>,
    pub cleared_states: usize,
}

/// `Q_isdigit(const char *str)` из crtlib.c: непустая строка целиком из цифр.
pub fn q_isdigit(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

// ---------------------------------------------------------------------------
// InputSystem: глобалы input.c как поля (in_mouse*, inputstate, evdev).
// ---------------------------------------------------------------------------

// IN_JoyAppendMove флаги (C: F,B,L,R,T,S)
pub const JOY_F: u32 = 1 << 0;
pub const JOY_B: u32 = 1 << 1;
pub const JOY_L: u32 = 1 << 2;
pub const JOY_R: u32 = 1 << 3;
pub const JOY_T: u32 = 1 << 4;
pub const JOY_S: u32 = 1 << 5;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct JoyMoveOutcome {
    /// `cmd->forwardmove`, если `forwardmove != 0` в этом вызове (иначе поле cmd не тронуто).
    pub applied_forwardmove: Option<f32>,
    pub applied_sidemove: Option<f32>,
    /// Команды в точном C-порядке исполнения (`+forward`, `-back`, ...).
    pub commands: Vec<&'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ToggleMouseOptions {
    pub touch_enable: bool,
    pub has_look_event: bool, // clgame.dllFuncs.pfnLookEvent != NULL
    pub window_center_x: i32,
    pub window_center_y: i32,
    pub is_background_map: bool,
    pub is_background_demo: bool,
}

/// Источники кадра для чистой `host_input_frame` (опросы делает вызывающий
/// через трейты; см. `host_input_frame_from_platform`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LookSources {
    /// `(dx, dy)` из `SDL_GetRelativeMouseState` (None = поллинг пропущен).
    pub engine_mouse: Option<(i32, i32)>,
    /// `(forward, side, yaw, pitch)` — порядок out-параметров
    /// `Joy_FinalizeMove`/`Touch_GetMove` в `Host_InputFrame`.
    pub joy: (f32, f32, f32, f32),
    pub touch: (f32, f32, f32, f32),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HostFrameContext {
    pub host_state: HostState,
    pub paused: bool,
    pub fullscreen: bool,
    pub has_look_event: bool,
}

pub struct InputSystem {
    pub cfg: MouseConfig,
    // глобалы input.c
    pub mouse_cursor: Option<XashCursor>, // in_mousecursor
    pub mouse_active: bool,               // in_mouseactive
    pub mouse_initialized: bool,          // in_mouseinitialized
    pub mouse_suspended: bool,            // in_mouse_suspended
    pub mouse_old_button_state: u32,      // in_mouse_oldbuttonstate
    pub mouse_buttons: i32,               // in_mouse_buttons
    // static struct inputstate_s
    pub last_pitch: f32,
    pub last_yaw: f32,
    // static oldstate внутри IN_ActivateMouse (C static, переживает вызовы)
    activate_old_state: bool,
    // static qboolean ignore внутри SDL-ветки IN_MouseEvent
    ignore_warp: bool,
    // static uint moveflags внутри IN_JoyAppendMove
    pub joy_move_flags: u32,
    pub evdev: EvdevState,
    // внешние (cls.*), которые в C глобалки; интегратор сетит сам
    pub key_dest: KeyDest,
    pub client_initialized: bool, // cls.initialized
}

impl Default for InputSystem {
    fn default() -> Self {
        InputSystem {
            cfg: MouseConfig::default(),
            mouse_cursor: None,
            mouse_active: false,
            mouse_initialized: false,
            mouse_suspended: false,
            mouse_old_button_state: 0,
            mouse_buttons: 0,
            last_pitch: 0.0,
            last_yaw: 0.0,
            activate_old_state: false,
            ignore_warp: false,
            joy_move_flags: JOY_T | JOY_S,
            evdev: EvdevState::default(),
            key_dest: KeyDest::Console,
            client_initialized: false,
        }
    }
}

impl InputSystem {
    pub fn new() -> Self {
        InputSystem::default()
    }

    // --- IN_StartupMouse / IN_Init / IN_Shutdown ---------------------------

    /// `IN_StartupMouse`: dedicated → return; `-noenginemouse` → return
    /// (после создания cvar'ов, до `in_mouse_buttons=8`). Создание cvar'ов
    /// здесь — дефолты [`MouseConfig`].
    pub fn startup_mouse(&mut self, dedicated: bool, noenginemouse: bool) {
        if dedicated {
            return;
        }
        if noenginemouse {
            return;
        }
        self.mouse_buttons = 8;
        self.mouse_initialized = true;
    }

    /// `IN_Init`: startup + (joy init, если не dedicated).
    pub fn init(&mut self, dedicated: bool, noenginemouse: bool, providers: &mut impl MoveProviders) {
        self.startup_mouse(dedicated, noenginemouse);
        if !dedicated {
            providers.joy_init();
        }
    }

    /// `IN_Shutdown`: deactivates mouse (+ remove evdev commands — платформа).
    pub fn shutdown(&mut self, platform: &mut impl PlatformInput, client: &mut impl ClientMouse) {
        self.deactivate_mouse(platform, client);
    }

    // --- курсор -------------------------------------------------------------

    fn activate_cursor(&self, platform: &mut impl PlatformInput) {
        if self.key_dest == KeyDest::Menu {
            if let Some(cursor) = &self.mouse_cursor {
                platform.set_cursor(cursor);
            }
        }
    }

    /// `IN_SetCursor(Xash_Cursor*)`.
    pub fn set_cursor(&mut self, cursor: XashCursor, platform: &mut impl PlatformInput) {
        self.mouse_cursor = Some(cursor);
        self.activate_cursor(platform);
    }

    // --- IN_ToggleClientMouse ----------------------------------------------

    /// Возвращает fd'ы, которым платформа должна снять EVIOCGRAB
    /// (ветка `Evdev_SetGrab(false)`); в ветке grab=true fd'ы пустые,
    /// escape-release/`Key_ClearStates` уже ушли в `sink`.
    pub fn toggle_client_mouse(
        &mut self,
        newstate: KeyDest,
        oldstate: KeyDest,
        opts: &ToggleMouseOptions,
        realtime: f32,
        platform: &mut impl PlatformInput,
        client: &mut impl ClientMouse,
        sink: &mut impl InputSink,
    ) -> Vec<i32> {
        let mut ungrab_fds = Vec::new();
        if newstate == oldstate {
            return ungrab_fds;
        }
        if oldstate == KeyDest::Game {
            if self.client_initialized {
                client.deactivate_mouse();
            }
        } else if newstate == KeyDest::Game {
            // reset mouse pos, so cancel effect in game
            if opts.touch_enable {
                platform.set_relative_mouse_mode(false);
                platform.set_window_grab(false);
            } else {
                platform.warp_mouse(opts.window_center_x, opts.window_center_y);
                platform.set_window_grab(true);
                if opts.has_look_event {
                    platform.set_relative_mouse_mode(true);
                }
            }
            if self.client_initialized {
                client.activate_mouse();
            }
        }
        if (newstate == KeyDest::Menu
            || newstate == KeyDest::Console
            || newstate == KeyDest::Message)
            && (!opts.is_background_map || opts.is_background_demo)
        {
            platform.set_window_grab(false);
            if opts.has_look_event {
                platform.set_relative_mouse_mode(false);
            }
            ungrab_fds = self.evdev_set_grab(false, realtime, sink);
        } else {
            let _ = self.evdev_set_grab(true, realtime, sink);
        }
        ungrab_fds
    }

    // --- IN_ActivateMouse / IN_DeactivateMouse -----------------------------

    pub fn activate_mouse(
        &mut self,
        force: bool,
        ui: &UiContext,
        platform: &mut impl PlatformInput,
        client: &mut impl ClientMouse,
    ) {
        if !self.mouse_initialized {
            return;
        }
        if ui.client_active && ui.mouse_visible && !force {
            return; // VGUI controls
        }
        if self.key_dest == KeyDest::Menu && ui.vid_windowed {
            if !self.mouse_suspended && !ui.mouse_in_rect {
                self.mouse_suspended = true;
            }
            if self.activate_old_state != self.mouse_suspended {
                if self.mouse_suspended {
                    platform.show_cursor(false);
                    client.show_ui_cursor(false);
                }
            }
            self.activate_old_state = self.mouse_suspended;
            if self.mouse_suspended {
                self.mouse_suspended = false;
                self.mouse_active = false; // re-initialize mouse
                client.show_ui_cursor(true);
            }
        }
        if self.mouse_active {
            return;
        }
        self.mouse_active = true;
        if ui.ui_visible {
            return;
        }
        if self.key_dest == KeyDest::Game {
            client.activate_mouse();
            let _ = platform.relative_mouse_state(); // reset mouse position
        }
    }

    pub fn deactivate_mouse(
        &mut self,
        platform: &mut impl PlatformInput,
        client: &mut impl ClientMouse,
    ) {
        if !self.mouse_initialized || !self.mouse_active {
            return;
        }
        if self.key_dest == KeyDest::Game && self.client_initialized {
            client.deactivate_mouse();
        }
        self.mouse_active = false;
        platform.set_window_grab(false);
    }

    // --- IN_MouseMove / IN_MouseEvent ---------------------------------------

    pub fn mouse_move(
        &mut self,
        ui_visible: bool,
        platform: &mut impl PlatformInput,
        client: &mut impl ClientMouse,
    ) {
        if !self.mouse_initialized || !self.mouse_active || self.cfg.m_ignore {
            return;
        }
        let (x, y) = platform.mouse_state();
        client.vgui_mouse_move(x, y);
        if !ui_visible {
            return;
        }
        platform.show_cursor(true);
        client.ui_mouse_move(x, y);
        self.activate_cursor(platform);
    }

    /// `IN_MouseEvent(int mstate)` (SDL-ветка). Возвращает испущенные
    /// button-edges; в `key_game` ветке edges всегда пусты (C `return`
    /// до цикла кнопок, событие уходит клиентской DLL).
    pub fn mouse_event(
        &mut self,
        mstate: u32,
        window_center: (i32, i32),
        mouse_visible: bool,
        ui_visible: bool,
        platform: &mut impl PlatformInput,
        client: &mut impl ClientMouse,
        sink: &mut impl InputSink,
    ) -> Vec<(i32, bool)> {
        if !self.mouse_initialized || !self.mouse_active {
            return Vec::new();
        }
        if self.cfg.m_ignore {
            return Vec::new();
        }
        if self.key_dest == KeyDest::Game {
            let (x, y) = platform.mouse_state();
            platform.show_cursor(mouse_visible);
            let (cx, cy) = window_center;
            if x < cx / 2 || y < cy / 2 || x > cx + cx / 2 || y > cy + cy / 2 {
                platform.warp_mouse(cx, cy);
                self.ignore_warp = true; // next mouse event will be mouse warp
                return Vec::new();
            }
            if !self.ignore_warp {
                if !self.cfg.m_enginemouse {
                    client.mouse_event(mstate);
                }
            } else {
                let _ = platform.relative_mouse_state(); // reset relative state
                self.ignore_warp = false;
            }
            return Vec::new();
        } else {
            platform.set_relative_mouse_mode(false);
            platform.show_cursor(true);
            self.mouse_move(ui_visible, platform, client);
        }
        // perform button actions
        let edges = mouse_button_edges(mstate, self.mouse_old_button_state, self.mouse_buttons);
        for (key, down) in &edges {
            sink.key_event(*key, *down);
        }
        self.mouse_old_button_state = mstate;
        edges
    }

    // --- IN_JoyAppendMove ----------------------------------------------------

    /// Дословно C-логика порогов/стопов:
    /// forward `>0.7`/`<-0.7`, side `>0.9`/`<-0.9` (граничные равенства
    /// флаг не меняют); stop-ветки при нуле шлют `-back,-forward` /
    /// `-moveleft,-moveright` и могут дублировать `-forward`/`-moveleft`
    /// из пороговых веток — quirk сохранён.
    pub fn joy_append_move(
        &mut self,
        cmd: &mut UserCmd,
        forwardmove: f32,
        sidemove: f32,
        sink: &mut impl InputSink,
    ) -> JoyMoveOutcome {
        let mut out = JoyMoveOutcome::default();
        let mut exec = |flags: &mut u32, cmd_str: &'static str, sink: &mut dyn InputSink| {
            let _ = flags;
            sink.execute_string(cmd_str);
            out.commands.push(cmd_str);
        };

        if forwardmove != 0.0 {
            cmd.forwardmove = forwardmove * self.cfg.cl_forwardspeed;
            out.applied_forwardmove = Some(cmd.forwardmove);
        }
        if sidemove != 0.0 {
            cmd.sidemove = sidemove * self.cfg.cl_sidespeed;
            out.applied_sidemove = Some(cmd.sidemove);
        }

        if forwardmove != 0.0 {
            self.joy_move_flags &= !JOY_T;
        } else if self.joy_move_flags & JOY_T == 0 {
            exec(&mut self.joy_move_flags, "-back", sink);
            exec(&mut self.joy_move_flags, "-forward", sink);
            self.joy_move_flags |= JOY_T;
        }
        if sidemove != 0.0 {
            self.joy_move_flags &= !JOY_S;
        } else if self.joy_move_flags & JOY_S == 0 {
            exec(&mut self.joy_move_flags, "-moveleft", sink);
            exec(&mut self.joy_move_flags, "-moveright", sink);
            self.joy_move_flags |= JOY_S;
        }

        if forwardmove > 0.7 && self.joy_move_flags & JOY_F == 0 {
            self.joy_move_flags |= JOY_F;
            exec(&mut self.joy_move_flags, "+forward", sink);
        } else if forwardmove < 0.7 && self.joy_move_flags & JOY_F != 0 {
            self.joy_move_flags &= !JOY_F;
            exec(&mut self.joy_move_flags, "-forward", sink);
        }
        if forwardmove < -0.7 && self.joy_move_flags & JOY_B == 0 {
            self.joy_move_flags |= JOY_B;
            exec(&mut self.joy_move_flags, "+back", sink);
        } else if forwardmove > -0.7 && self.joy_move_flags & JOY_B != 0 {
            self.joy_move_flags &= !JOY_B;
            exec(&mut self.joy_move_flags, "-back", sink);
        }
        if sidemove > 0.9 && self.joy_move_flags & JOY_R == 0 {
            self.joy_move_flags |= JOY_R;
            exec(&mut self.joy_move_flags, "+moveright", sink);
        } else if sidemove < 0.9 && self.joy_move_flags & JOY_R != 0 {
            self.joy_move_flags &= !JOY_R;
            exec(&mut self.joy_move_flags, "-moveright", sink);
        }
        if sidemove < -0.9 && self.joy_move_flags & JOY_L == 0 {
            self.joy_move_flags |= JOY_L;
            exec(&mut self.joy_move_flags, "+moveleft", sink);
        } else if sidemove > -0.9 && self.joy_move_flags & JOY_L != 0 {
            self.joy_move_flags &= !JOY_L;
            exec(&mut self.joy_move_flags, "-moveleft", sink);
        }
        out
    }

    // --- look_filter + IN_EvdevMove ------------------------------------------

    /// `if (look_filter) { x = (last + x)/2; last = x; }` — при выключенном
    /// фильтре `last*` НЕ обновляются (C-семантика). Аргументы `(dpitch, dyaw)`.
    pub fn apply_look_filter(&mut self, dpitch: f32, dyaw: f32) -> (f32, f32) {
        if self.cfg.look_filter {
            let dpitch = (self.last_pitch + dpitch) / 2.0;
            let dyaw = (self.last_yaw + dyaw) / 2.0;
            self.last_pitch = dpitch;
            self.last_yaw = dyaw;
            (dpitch, dyaw)
        } else {
            (dpitch, dyaw)
        }
    }

    /// `IN_EvdevMove(float *yaw, float *pitch)`: прибавить и обнулить.
    pub fn evdev_move(&mut self, yaw: &mut f32, pitch: &mut f32) {
        *yaw += self.evdev.x;
        *pitch += self.evdev.y;
        self.evdev.x = 0.0;
        self.evdev.y = 0.0;
    }

    // --- evdev: setup/open/close/grab/frame ----------------------------------

    /// `Evdev_Setup`: идемпотентно ставит initialized (su-команды Android —
    /// платформа за [`EvdevPlatform::check_permissions`]).
    pub fn evdev_setup(&mut self) {
        if self.evdev.initialized {
            return;
        }
        self.evdev.initialized = true;
    }

    pub fn evdev_check_permissions(&mut self, platform: &mut impl EvdevPlatform) {
        platform.check_permissions();
    }

    pub fn evdev_autodetect(&mut self, platform: &mut impl EvdevPlatform) {
        platform.autodetect(&mut self.evdev);
    }

    /// `Evdev_OpenDevice(path)`: лимит 5 → duplicate-check → platform open.
    pub fn evdev_open_device(
        &mut self,
        platform: &mut impl EvdevPlatform,
        path: &str,
    ) -> EvdevOpenResult {
        if self.evdev.devices >= MAX_EVDEV_DEVICES {
            return EvdevOpenResult::Full;
        }
        self.evdev_setup();
        platform.check_permissions();
        for i in 0..self.evdev.devices {
            if self.evdev.paths[i] == path {
                return EvdevOpenResult::AlreadyOpen { index: i };
            }
        }
        match platform.open_device(path) {
            Some(fd) => {
                let index = self.evdev.devices;
                self.evdev.fds[index] = fd;
                self.evdev.paths[index] = path.to_string();
                self.evdev.devices += 1;
                EvdevOpenResult::Opened { index, fd }
            }
            None => EvdevOpenResult::PlatformFailed,
        }
    }

    /// `Evdev_CloseDevice_f(arg)`: arg целиком из цифр → индекс, иначе поиск
    /// по пути; сдвиг хвоста влево. Платформенный `close(fd)` — вызывающий
    /// по возвращённому `fd` через тот же `EvdevPlatform`.
    pub fn evdev_close_device(&mut self, arg: &str) -> Option<EvdevCloseResult> {
        if arg.is_empty() {
            return None;
        }
        let index = if q_isdigit(arg) {
            arg.parse::<usize>().ok()?
        } else {
            (0..self.evdev.devices).find(|&i| self.evdev.paths[i] == arg)?
        };
        if index >= self.evdev.devices {
            return None;
        }
        let fd = self.evdev.fds[index];
        let path = self.evdev.paths[index].clone();
        self.evdev.devices -= 1;
        let n = self.evdev.devices;
        let mut j = index;
        while j < n {
            self.evdev.paths[j] = self.evdev.paths[j + 1].clone();
            self.evdev.fds[j] = self.evdev.fds[j + 1];
            j += 1;
        }
        // C последний слот не чистит; вне счётчика устройств не виден.
        self.evdev.paths[n] = String::new();
        self.evdev.fds[n] = -1;
        Some(EvdevCloseResult { index, fd, path })
    }

    /// `Evdev_SetGrab(qboolean)`: grab=true → escape-up + clear states +
    /// `grabtime = realtime + 0.5`; grab=false → вернуть fd'ы для ungrab'а.
    pub fn evdev_set_grab(
        &mut self,
        grab: bool,
        realtime: f32,
        sink: &mut impl InputSink,
    ) -> Vec<i32> {
        let mut ungrab_fds = Vec::new();
        if grab {
            sink.key_event(K_ESCAPE, false); // Do not leave ESC down
            self.evdev.grabtime = realtime + 0.5;
            sink.clear_states();
        } else {
            for i in 0..self.evdev.devices {
                ungrab_fds.push(self.evdev.fds[i]);
            }
        }
        self.evdev.grab = grab;
        ungrab_fds
    }

    /// `IN_EvdevFrame` (чистое ядро): `batches[i]` — события i-го открытого
    /// устройства за кадр (чтение — платформа). `dx/dy` НЕ сбрасываются
    /// между устройствами (C-семантика: суммарные dx,dy прибавляются к
    /// evdev.x/y на каждом устройстве, double-count при >1 устройстве).
    /// EV_KEY обрабатывается только при `key_dest == key_game`; колесо —
    /// внутри EV_REL, т.е. всегда. `KeycodeFromEvdev` приходит `mapper`
    /// (функция из `input_evdevkey.c`, другой батч — dedup).
    pub fn evdev_frame(
        &mut self,
        batches: &[Vec<EvdevRawEvent>],
        realtime: f32,
        sink: &mut impl InputSink,
        mapper: &dyn Fn(i32, i32) -> i32,
    ) -> EvdevFrameOutcome {
        let mut out = EvdevFrameOutcome::default();
        let mut dx: i32 = 0;
        let mut dy: i32 = 0;
        for i in 0..self.evdev.devices {
            if let Some(events) = batches.get(i) {
                for ev in events {
                    match *ev {
                        EvdevRawEvent::RelX(v) => dx += v,
                        EvdevRawEvent::RelY(v) => dy += v,
                        EvdevRawEvent::RelWheel(v) => {
                            if v > 0 {
                                sink.key_event(K_MWHEELDOWN, true);
                                sink.key_event(K_MWHEELDOWN, false);
                            } else {
                                sink.key_event(K_MWHEELUP, true);
                                sink.key_event(K_MWHEELUP, false);
                            }
                        }
                        EvdevRawEvent::Key { code, value } => {
                            if self.key_dest == KeyDest::Game {
                                match code {
                                    BTN_LEFT => sink.key_event(K_MOUSE1, value != 0),
                                    BTN_MIDDLE => sink.key_event(K_MOUSE3, value != 0),
                                    BTN_RIGHT => sink.key_event(K_MOUSE2, value != 0),
                                    _ => {
                                        let key = mapper(code, value);
                                        sink.key_event(key, value != 0);
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if self.evdev.grab && self.evdev.grabtime <= realtime {
                out.grabbed_devices.push(i);
                sink.clear_states();
                out.cleared_states += 1;
            }
            if self.cfg.m_ignore {
                continue;
            }
            self.evdev.x += -dx as f32 * self.cfg.m_yaw;
            self.evdev.y += dy as f32 * self.cfg.m_pitch;
        }
        out.dx = dx;
        out.dy = dy;
        if self.evdev.grabtime <= realtime {
            self.evdev.grab = false;
        }
        out
    }

    // --- IN_EngineAppendMove ---------------------------------------------------

    /// Чистое ядро `IN_EngineAppendMove(frametime, cmd, active)`
    /// (`frametime` в C не используется). `engine_mouse` — уже опрошенный
    /// вызывающим `(dx, dy)` относительной мыши; `joy`/`touch` —
    /// `(forward, side, dyaw, dpitch)` провайдеров.
    pub fn engine_append_move(
        &mut self,
        cmd: &mut UserCmd,
        view: &mut ViewState,
        active: bool,
        has_look_event: bool,
        engine_mouse: Option<(i32, i32)>,
        joy: (f32, f32, f32, f32),
        touch: (f32, f32, f32, f32),
        sink: &mut impl InputSink,
    ) {
        if has_look_event {
            return;
        }
        if self.key_dest != KeyDest::Game || view.paused || view.intermission {
            return;
        }
        if !active {
            return;
        }
        let sensitivity = sensitivity_factor(view.fov_x);
        if self.cfg.m_enginemouse && !self.cfg.m_ignore {
            if let Some((mouse_x, mouse_y)) = engine_mouse {
                let (dpitch, dyaw) =
                    mouse_look_delta(mouse_x as f32, mouse_y as f32, &self.cfg, sensitivity);
                view.angles[PITCH] += dpitch;
                view.angles[YAW] += dyaw;
            }
        }
        // C: Joy_FinalizeMove и Touch_GetMove получают указатели на те же
        // forward/side/dyaw/dpitch — провайдеры суммируют вклад.
        let forward = joy.0 + touch.0;
        let side = joy.1 + touch.1;
        let mut dyaw = joy.2 + touch.2;
        let mut dpitch = joy.3 + touch.3;
        self.joy_append_move(cmd, forward, side, sink);
        self.evdev_move(&mut dyaw, &mut dpitch);
        let (dpitch, dyaw) = self.apply_look_filter(dpitch, dyaw);
        view.angles[YAW] += dyaw * sensitivity;
        view.angles[PITCH] += dpitch * sensitivity;
        view.angles[PITCH] = bound_pitch(view.angles[PITCH]);
    }

    /// Платформенная обёртка: опрашивает относительную мышь через трейт
    /// (дефолты трейта нейтральные; живой поллер — [`Sdl2PlatformInput`] /
    /// [`QueuedPlatformInput`]).
    pub fn engine_append_move_from_platform<P: PlatformInput>(
        &mut self,
        cmd: &mut UserCmd,
        view: &mut ViewState,
        active: bool,
        has_look_event: bool,
        platform: &mut P,
        joy: (f32, f32, f32, f32),
        touch: (f32, f32, f32, f32),
        sink: &mut impl InputSink,
    ) {
        let engine_mouse = if self.cfg.m_enginemouse && !self.cfg.m_ignore {
            Some(platform.relative_mouse_state())
        } else {
            None
        };
        self.engine_append_move(
            cmd, view, active, has_look_event, engine_mouse, joy, touch, sink,
        );
    }

    // --- Host_InputFrame ---------------------------------------------------------

    /// Чистое ядро `Host_InputFrame` (см. [`LookSources`]).
    pub fn host_input_frame(
        &mut self,
        ctx: &mut HostFrameContext,
        sources: &LookSources,
        platform: &mut impl PlatformInput,
        client: &mut impl ClientMouse,
        sink: &mut impl InputSink,
        ui: &UiContext,
    ) {
        if ctx.has_look_event {
            let (mut forward, mut side, mut yaw, mut pitch) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
            if self.mouse_initialized && !self.cfg.m_ignore {
                if let Some((dx, dy)) = sources.engine_mouse {
                    pitch += dy as f32 * self.cfg.m_pitch;
                    yaw -= dx as f32 * self.cfg.m_yaw;
                }
            }
            forward += sources.joy.0 + sources.touch.0;
            side += sources.joy.1 + sources.touch.1;
            yaw += sources.joy.2 + sources.touch.2;
            pitch += sources.joy.3 + sources.touch.3;
            self.evdev_move(&mut yaw, &mut pitch);
            let (p, y) = self.apply_look_filter(pitch, yaw);
            pitch = p;
            yaw = y;
            if self.key_dest == KeyDest::Game {
                client.look_event(yaw, pitch);
                client.move_event(forward, side);
            }
        }
        sink.cbuf_execute(); // Cbuf_Execute()

        if ctx.host_state == HostState::Restart {
            ctx.host_state = HostState::Frame; // restart is finished
        }
        if !self.mouse_initialized {
            return;
        }
        if ctx.host_state != HostState::Frame {
            self.deactivate_mouse(platform, client);
            return;
        }
        let shutdown_mouse = ctx.paused && self.key_dest == KeyDest::Game;
        if shutdown_mouse && !ctx.fullscreen {
            self.deactivate_mouse(platform, client);
            return;
        }
        self.activate_mouse(false, ui, platform, client);
        self.mouse_move(ui.ui_visible, platform, client);
    }

    /// Платформенная обёртка: опрашивает мышь/джойстик/тач через трейты
    /// (дефолты трейтов нейтральные), evdev-кадр читает через [`EvdevPlatform`]
    /// в `batches` вызывающего — здесь только относительная мышь и провайдеры.
    pub fn host_input_frame_from_platform(
        &mut self,
        ctx: &mut HostFrameContext,
        platform: &mut impl PlatformInput,
        providers: &mut impl MoveProviders,
        client: &mut impl ClientMouse,
        sink: &mut impl InputSink,
        ui: &UiContext,
    ) {
        let engine_mouse = if self.mouse_initialized && !self.cfg.m_ignore {
            Some(platform.relative_mouse_state())
        } else {
            None
        };
        let sources = LookSources {
            engine_mouse,
            joy: providers.joy_finalize_move(),
            touch: providers.touch_get_move(),
        };
        self.host_input_frame(ctx, &sources, platform, client, sink, ui);
    }
}

// ---------------------------------------------------------------------------
#[cfg(test)]
mod tests {
    use super::*;

    // --- фейки -------------------------------------------------------------
    #[derive(Default)]
    struct FakePlatform {
        mouse: (i32, i32),
        relative: (i32, i32),
        calls: Vec<String>,
    }
    impl PlatformInput for FakePlatform {
        fn mouse_state(&mut self) -> (i32, i32) {
            self.calls.push("mouse_state".into());
            self.mouse
        }
        fn relative_mouse_state(&mut self) -> (i32, i32) {
            self.calls.push("relative".into());
            self.relative
        }
        fn warp_mouse(&mut self, x: i32, y: i32) {
            self.calls.push(format!("warp:{x},{y}"));
        }
        fn show_cursor(&mut self, show: bool) {
            self.calls.push(format!("show:{show}"));
        }
        fn set_cursor(&mut self, c: &XashCursor) {
            self.calls.push(format!("cursor:{}", c.0));
        }
        fn set_relative_mouse_mode(&mut self, on: bool) {
            self.calls.push(format!("relmode:{on}"));
        }
        fn set_window_grab(&mut self, on: bool) {
            self.calls.push(format!("grab:{on}"));
        }
    }

    #[derive(Default)]
    struct FakeClient {
        log: Vec<String>,
    }
    impl ClientMouse for FakeClient {
        fn activate_mouse(&mut self) {
            self.log.push("activate".into());
        }
        fn deactivate_mouse(&mut self) {
            self.log.push("deactivate".into());
        }
        fn mouse_event(&mut self, m: u32) {
            self.log.push(format!("mouse_event:{m}"));
        }
        fn look_event(&mut self, yaw: f32, pitch: f32) {
            self.log.push(format!("look:{yaw},{pitch}"));
        }
        fn move_event(&mut self, f: f32, s: f32) {
            self.log.push(format!("move:{f},{s}"));
        }
        fn show_ui_cursor(&mut self, show: bool) {
            self.log.push(format!("ui_cursor:{show}"));
        }
        fn vgui_mouse_move(&mut self, x: i32, y: i32) {
            self.log.push(format!("vgui:{x},{y}"));
        }
        fn ui_mouse_move(&mut self, x: i32, y: i32) {
            self.log.push(format!("ui:{x},{y}"));
        }
    }

    #[derive(Default)]
    struct RecSink {
        keys: Vec<(i32, bool)>,
        cmds: Vec<String>,
        clears: usize,
        cbuf: usize,
    }
    impl InputSink for RecSink {
        fn key_event(&mut self, k: i32, d: bool) {
            self.keys.push((k, d));
        }
        fn execute_string(&mut self, c: &str) {
            self.cmds.push(c.to_string());
        }
        fn clear_states(&mut self) {
            self.clears += 1;
        }
        fn cbuf_execute(&mut self) {
            self.cbuf += 1;
        }
    }

    fn started() -> InputSystem {
        let mut s = InputSystem::new();
        s.startup_mouse(false, false);
        s
    }
    fn approx(a: f32, b: f32) {
        assert!((a - b).abs() < 1e-6, "{a} != {b}");
    }

    // --- scan_to_key / Host_MapKey ------------------------------------------
    #[test]
    fn scan_table_spot_checks() {
        assert_eq!(SCAN_TO_KEY.len(), 128);
        assert_eq!(SCAN_TO_KEY[0], 0);
        assert_eq!(SCAN_TO_KEY[1], K_ESCAPE);
        assert_eq!(SCAN_TO_KEY[2], b'1' as i32);
        assert_eq!(SCAN_TO_KEY[16], b'q' as i32);
        assert_eq!(SCAN_TO_KEY[28], 13);
        assert_eq!(SCAN_TO_KEY[29], K_CTRL);
        assert_eq!(SCAN_TO_KEY[42], K_SHIFT);
        assert_eq!(SCAN_TO_KEY[57], K_SPACE);
        assert_eq!(SCAN_TO_KEY[59], K_F1);
        assert_eq!(SCAN_TO_KEY[69], K_PAUSE);
        assert_eq!(SCAN_TO_KEY[71], K_HOME);
        assert_eq!(SCAN_TO_KEY[127], 0);
    }

    fn wpk(scan: i32, extended: bool) -> i32 {
        (scan << 16) | if extended { 1 << 24 } else { 0 }
    }

    #[test]
    fn host_map_key_plain_vs_keypad() {
        // не-extended: навигационные клавиши основного блока → KP-варианты
        assert_eq!(host_map_key(wpk(71, false)), K_KP_HOME);
        assert_eq!(host_map_key(wpk(72, false)), K_KP_UPARROW);
        assert_eq!(host_map_key(wpk(83, false)), K_KP_DEL);
        // extended: те же сканкоды остаются «настоящими» клавишами
        assert_eq!(host_map_key(wpk(71, true)), K_HOME);
        assert_eq!(host_map_key(wpk(72, true)), K_UPARROW);
    }

    #[test]
    fn host_map_key_extended_specials() {
        assert_eq!(host_map_key(wpk(69, true)), K_KP_NUMLOCK); // K_PAUSE
        assert_eq!(host_map_key(wpk(69, false)), K_PAUSE);
        assert_eq!(host_map_key(wpk(28, true)), K_KP_ENTER); // 0x0D
        assert_eq!(host_map_key(wpk(28, false)), 13);
        assert_eq!(host_map_key(wpk(53, true)), K_KP_SLASH); // '/'
        assert_eq!(host_map_key(wpk(53, false)), b'/' as i32);
    }

    #[test]
    fn host_map_key_out_of_range_and_masking() {
        assert_eq!(host_map_key(wpk(200, false)), 0); // modified > 127
        assert_eq!(host_map_key(wpk(128, true)), 0);
        // modified берётся по маске &255: 0x1C7 -> 0xC7=199 >127 -> 0
        assert_eq!(host_map_key(wpk(0x1C7, false)), 0);
        // обычные буквы проходят как есть
        assert_eq!(host_map_key(wpk(30, false)), b'a' as i32);
        assert_eq!(host_map_key(wpk(30, true)), b'a' as i32);
        // KP_MINUS/KP_PLUS уже в таблице: extended их не переименовывает
        assert_eq!(host_map_key(wpk(74, true)), K_KP_MINUS);
        assert_eq!(host_map_key(wpk(78, true)), K_KP_PLUS);
    }

    // --- sensitivity / accel (линейная, как в C) + look_filter --------------
    #[test]
    fn sensitivity_scales_linearly_with_fov() {
        approx(sensitivity_factor(90.0), 1.0);
        approx(sensitivity_factor(180.0), 2.0);
        approx(sensitivity_factor(45.0), 0.5);
        let cfg = MouseConfig::default();
        let (p1, y1) = mouse_look_delta(10.0, 5.0, &cfg, 1.0);
        let (p2, y2) = mouse_look_delta(20.0, 10.0, &cfg, 1.0);
        let (p3, y3) = mouse_look_delta(10.0, 5.0, &cfg, 2.0);
        approx(p1, 5.0 * 0.022);
        approx(y1, -10.0 * 0.022); // yaw инвертирован
        approx(p2, 2.0 * p1); // удвоение движения = удвоенный угол (accel-кривая линейна)
        approx(y2, 2.0 * y1);
        approx(p3, 2.0 * p1); // fov 180 = x2 к fov 90
        approx(y3, 2.0 * y1);
    }

    #[test]
    fn look_filter_halves_then_converges() {
        let mut s = InputSystem::new();
        s.cfg.look_filter = true;
        let (p, y) = s.apply_look_filter(10.0, 20.0);
        approx(p, 5.0);
        approx(y, 10.0);
        approx(s.last_pitch, 5.0);
        approx(s.last_yaw, 10.0);
        let (p, y) = s.apply_look_filter(10.0, 20.0);
        approx(p, 7.5);
        approx(y, 15.0);
        let (p, _) = s.apply_look_filter(10.0, 20.0);
        approx(p, 8.75); // сходится к 10 геометрически
    }

    #[test]
    fn look_filter_off_passes_through_and_keeps_last() {
        let mut s = InputSystem::new();
        s.last_pitch = 3.0;
        s.last_yaw = 4.0;
        let (p, y) = s.apply_look_filter(10.0, 20.0);
        approx(p, 10.0);
        approx(y, 20.0);
        approx(s.last_pitch, 3.0); // C: last обновляется только внутри if
        approx(s.last_yaw, 4.0);
    }

    // --- mouse button edges ---------------------------------------------------
    #[test]
    fn mouse_edges_press_hold_release() {
        assert_eq!(mouse_button_edges(0b001, 0, 8), vec![(K_MOUSE1, true)]);
        assert_eq!(mouse_button_edges(0b001, 0b001, 8), Vec::<(i32, bool)>::new());
        assert_eq!(mouse_button_edges(0, 0b001, 8), vec![(K_MOUSE1, false)]);
        assert_eq!(mouse_button_edges(0, 0, 8), Vec::<(i32, bool)>::new());
    }

    #[test]
    fn mouse_edges_multi_and_order() {
        // i идёт 0..buttons: release кнопки 0 раньше press кнопок 1,2
        assert_eq!(
            mouse_button_edges(0b110, 0b001, 8),
            vec![(K_MOUSE1, false), (K_MOUSE1 + 1, true), (K_MOUSE1 + 2, true)]
        );
        // quirk C: K_MOUSE1+i подряд, хотя именованные MOUSE2/MOUSE3 переставлены
        assert_eq!(K_MOUSE1 + 1, K_MOUSE3);
        assert_eq!(K_MOUSE1 + 2, K_MOUSE2);
    }

    #[test]
    fn mouse_edges_beyond_buttons_ignored() {
        assert_eq!(mouse_button_edges(1 << 9, 0, 8), Vec::<(i32, bool)>::new());
        assert_eq!(mouse_button_edges(0, 1 << 9, 8), Vec::<(i32, bool)>::new());
        assert_eq!(mouse_button_edges(0xFF, 0, 0), Vec::<(i32, bool)>::new());
    }

    #[test]
    fn mouse_event_menu_emits_and_updates_old() {
        let mut s = started();
        s.mouse_active = true;
        s.key_dest = KeyDest::Menu;
        let mut plat = FakePlatform { mouse: (10, 10), ..Default::default() };
        let mut client = FakeClient::default();
        let mut sink = RecSink::default();
        let ui = UiContext::default();
        let e = s.mouse_event(0b101, (100, 100), false, ui.ui_visible, &mut plat, &mut client, &mut sink);
        assert_eq!(e, vec![(K_MOUSE1, true), (K_MOUSE1 + 2, true)]);
        assert_eq!(sink.keys, e);
        assert_eq!(s.mouse_old_button_state, 0b101);
        // повтор того же состояния — нет edges, old тот же
        let e = s.mouse_event(0b101, (100, 100), false, ui.ui_visible, &mut plat, &mut client, &mut sink);
        assert!(e.is_empty());
        // отпускание одной
        let e = s.mouse_event(0b100, (100, 100), false, ui.ui_visible, &mut plat, &mut client, &mut sink);
        assert_eq!(e, vec![(K_MOUSE1, false)]);
    }

    #[test]
    fn mouse_event_blocked_states_keep_old() {
        let mut s = started();
        s.key_dest = KeyDest::Menu;
        let mut plat = FakePlatform::default();
        let mut client = FakeClient::default();
        let mut sink = RecSink::default();
        // !mouse_active → return, old не обновляется
        assert!(s.mouse_event(1, (0, 0), false, false, &mut plat, &mut client, &mut sink).is_empty());
        assert_eq!(s.mouse_old_button_state, 0);
        s.mouse_active = true;
        s.cfg.m_ignore = true;
        assert!(s.mouse_event(1, (0, 0), false, false, &mut plat, &mut client, &mut sink).is_empty());
        assert_eq!(s.mouse_old_button_state, 0);
        s.cfg.m_ignore = false;
        assert_eq!(s.mouse_event(1, (0, 0), false, false, &mut plat, &mut client, &mut sink).len(), 1);
    }

    #[test]
    fn mouse_event_game_warp_ignore_cycle() {
        let mut s = started();
        s.mouse_active = true;
        s.key_dest = KeyDest::Game;
        let mut client = FakeClient::default();
        let mut sink = RecSink::default();
        // мышь вне центральной зоны → warp в центр, клиент не дёргается
        let mut plat = FakePlatform { mouse: (0, 50), ..Default::default() };
        let e = s.mouse_event(1, (100, 100), false, false, &mut plat, &mut client, &mut sink);
        assert!(e.is_empty() && client.log.is_empty());
        assert!(plat.calls.iter().any(|c| c == "warp:100,100"));
        // следующее событие в центре: ignore → сброс relative, клиент молчит
        plat.mouse = (100, 100);
        plat.calls.clear();
        let _ = s.mouse_event(1, (100, 100), false, false, &mut plat, &mut client, &mut sink);
        assert!(client.log.is_empty());
        assert!(plat.calls.iter().any(|c| c == "relative"));
        // третье: доходит до клиента, edges в game-ветке никогда не эмитятся
        let _ = s.mouse_event(1, (100, 100), true, false, &mut plat, &mut client, &mut sink);
        assert_eq!(client.log, vec!["mouse_event:1".to_string()]);
        assert!(sink.keys.is_empty());
        assert!(plat.calls.iter().any(|c| c == "show:true"));
    }

    #[test]
    fn mouse_event_game_enginemouse_suppresses_client() {
        let mut s = started();
        s.mouse_active = true;
        s.key_dest = KeyDest::Game;
        s.cfg.m_enginemouse = true;
        let mut plat = FakePlatform { mouse: (100, 100), ..Default::default() };
        let mut client = FakeClient::default();
        let mut sink = RecSink::default();
        let _ = s.mouse_event(1, (100, 100), false, false, &mut plat, &mut client, &mut sink);
        assert!(client.log.is_empty());
    }

    // --- KButton tracker -------------------------------------------------------
    #[test]
    fn kbutton_two_sources_overlap() {
        let mut b = KButton::new();
        assert!(!b.is_down());
        b.key_down(65); // 'a'
        assert!(b.is_down() && b.down == [65, 0]);
        b.key_down(66); // 'b' вторым источником
        assert!(b.is_down() && b.down == [65, 66]);
        b.key_up(65);
        assert!(b.is_down()); // жив второй слот
        assert_eq!(b.down, [0, 66]);
        b.key_up(66);
        assert!(!b.is_down() && b.state == 0);
    }

    #[test]
    fn kbutton_edge_cases() {
        let mut b = KButton::new();
        b.key_down(65);
        b.key_down(65); // дубль/автоповтор — без дубля в слотах
        assert_eq!(b.down, [65, 0]);
        b.key_up(999); // отпускание чужой клавиши — no-op
        assert!(b.is_down());
        b.key_down(66);
        b.key_down(67); // третий источник при полных слотах — игнорируется
        assert_eq!(b.down, [65, 66]);
        b.key_up(65);
        b.key_up(66);
        b.key_down(67); // после полного отпускания — снова работает
        assert!(b.is_down() && b.down == [67, 0]);
        b.clear();
        assert!(!b.is_down() && b.down == [0, 0]);
        b.key_down(0); // sentinel
        assert!(!b.is_down());
    }

    // --- joy append move ---------------------------------------------------------
    #[test]
    fn joy_forward_threshold_cycle() {
        let mut s = InputSystem::new();
        let mut cmd = UserCmd::default();
        let mut sink = RecSink::default();
        let o = s.joy_append_move(&mut cmd, 0.8, 0.0, &mut sink);
        approx(cmd.forwardmove, 320.0); // 0.8 * cl_forwardspeed(400)
        assert_eq!(o.commands, vec!["+forward"]);
        let o = s.joy_append_move(&mut cmd, 0.8, 0.0, &mut sink);
        assert!(o.commands.is_empty()); // уже зажат — нет повторной команды
        let o = s.joy_append_move(&mut cmd, 0.5, 0.0, &mut sink);
        approx(cmd.forwardmove, 200.0);
        assert_eq!(o.commands, vec!["-forward"]);
        let o = s.joy_append_move(&mut cmd, 0.0, 0.0, &mut sink);
        assert_eq!(o.applied_forwardmove, None); // cmd.forwardmove не трогали
        assert_eq!(o.commands, vec!["-back", "-forward"]); // stop-пара T
        let o = s.joy_append_move(&mut cmd, 0.0, 0.0, &mut sink);
        assert!(o.commands.is_empty()); // T уже выставлен
    }

    #[test]
    fn joy_back_and_side_thresholds() {
        let mut s = InputSystem::new();
        let mut cmd = UserCmd::default();
        let mut sink = RecSink::default();
        let o = s.joy_append_move(&mut cmd, -0.8, -0.95, &mut sink);
        approx(cmd.forwardmove, -320.0);
        approx(cmd.sidemove, -380.0);
        assert_eq!(o.commands, vec!["+back", "+moveleft"]);
        let o = s.joy_append_move(&mut cmd, -0.2, 0.95, &mut sink);
        // порядок C: B (−back), R (+moveright), L (−moveleft, sidemove > −0.9)
        assert_eq!(o.commands, vec!["-back", "+moveright", "-moveleft"]);
        let o = s.joy_append_move(&mut cmd, 0.0, 0.0, &mut sink);
        // stop-пары T/S, затем R-ветка: sidemove 0 < 0.9 при живом R → дубль "-moveright" (quirk C)
        assert_eq!(o.commands, vec!["-back", "-forward", "-moveleft", "-moveright", "-moveright"]);
    }

    #[test]
    fn joy_threshold_boundaries_are_strict() {
        let mut s = InputSystem::new();
        let mut cmd = UserCmd::default();
        let mut sink = RecSink::default();
        // ровно 0.7: не ставит F (нужно > 0.7)
        let o = s.joy_append_move(&mut cmd, 0.7, 0.9, &mut sink);
        assert!(o.commands.is_empty(), "{:?}", o.commands);
        // > 0.7 ставит, ровно 0.7 потом НЕ снимает (нужно < 0.7)
        assert_eq!(s.joy_append_move(&mut cmd, 0.71, 0.91, &mut sink).commands, vec!["+forward", "+moveright"]);
        assert!(s.joy_append_move(&mut cmd, 0.7, 0.9, &mut sink).commands.is_empty());
        assert_eq!(
            s.joy_append_move(&mut cmd, 0.69, 0.89, &mut sink).commands,
            vec!["-forward", "-moveright"]
        );
        // -0.7 / -0.9 аналогично строгие
        assert!(s.joy_append_move(&mut cmd, -0.7, -0.9, &mut sink).commands.is_empty());
    }

    #[test]
    fn joy_zero_quirk_duplicates_stop_commands() {
        let mut s = InputSystem::new();
        let mut cmd = UserCmd::default();
        let mut sink = RecSink::default();
        s.joy_append_move(&mut cmd, 0.9, -0.95, &mut sink); // F и L зажаты
        assert_eq!(
            s.joy_append_move(&mut cmd, 0.0, 0.0, &mut sink).commands,
            vec!["-back", "-forward", "-moveleft", "-moveright", "-forward", "-moveleft"]
        );
    }

    #[test]
    fn joy_custom_speeds() {
        let mut s = InputSystem::new();
        s.cfg.cl_forwardspeed = 100.0;
        s.cfg.cl_sidespeed = 50.0;
        let mut cmd = UserCmd::default();
        let mut sink = RecSink::default();
        s.joy_append_move(&mut cmd, 1.0, -1.0, &mut sink);
        approx(cmd.forwardmove, 100.0);
        approx(cmd.sidemove, -50.0);
    }

    // --- startup / activate / deactivate / toggle -------------------------------
    #[test]
    fn startup_variants() {
        let mut s = InputSystem::new();
        s.startup_mouse(true, false); // dedicated
        assert!(!s.mouse_initialized && s.mouse_buttons == 0);
        let mut s = InputSystem::new();
        s.startup_mouse(false, true); // -noenginemouse
        assert!(!s.mouse_initialized && s.mouse_buttons == 0);
        let s = started();
        assert!(s.mouse_initialized && s.mouse_buttons == 8);
        let d = MouseConfig::default();
        approx(d.m_pitch, 0.022);
        approx(d.m_yaw, 0.022);
        approx(d.m_enginesens, 0.3);
        assert!(!d.m_ignore && !d.look_filter);
    }

    #[test]
    fn activate_mouse_suspended_reinit_flow() {
        let mut s = started();
        s.key_dest = KeyDest::Menu;
        let ui = UiContext { vid_windowed: true, mouse_in_rect: false, ..Default::default() };
        let mut plat = FakePlatform::default();
        let mut client = FakeClient::default();
        s.activate_mouse(false, &ui, &mut plat, &mut client);
        assert!(s.mouse_active);
        assert!(!s.mouse_suspended);
        // курсор прятался (plat+ui), потом ui-курсор показан обратно
        assert!(plat.calls.iter().any(|c| c == "show:false"));
        assert_eq!(
            client.log.iter().filter(|l| l.starts_with("ui_cursor")).collect::<Vec<_>>(),
            vec!["ui_cursor:false", "ui_cursor:true"]
        );
        // второй вызов: курсор всё ещё вне rect — C снова взводит suspended,
        // сбрасывает active и показывает UI-курсор (oldstate уже true, поэтому
        // без пары show:false), затем active выставляется заново
        client.log.clear();
        s.activate_mouse(false, &ui, &mut plat, &mut client);
        assert!(s.mouse_active && !s.mouse_suspended);
        assert_eq!(client.log, vec!["ui_cursor:true".to_string()]);
    }

    #[test]
    fn activate_mouse_guards() {
        let mut s = InputSystem::new(); // не инициализирована
        let mut plat = FakePlatform::default();
        let mut client = FakeClient::default();
        s.activate_mouse(false, &UiContext::default(), &mut plat, &mut client);
        assert!(!s.mouse_active);
        // VGUI захватил мышь → return до активации
        let mut s = started();
        let ui = UiContext { client_active: true, mouse_visible: true, ..Default::default() };
        s.activate_mouse(false, &ui, &mut plat, &mut client);
        assert!(!s.mouse_active);
        // force обходит VGUI-guard
        s.activate_mouse(true, &ui, &mut plat, &mut client);
        assert!(s.mouse_active);
        // UI видна: active=true выставлен, но клиентскую мышь не активируют
        let mut s = started();
        s.key_dest = KeyDest::Game;
        s.client_initialized = true;
        let ui = UiContext { ui_visible: true, ..Default::default() };
        s.activate_mouse(false, &ui, &mut plat, &mut client);
        assert!(s.mouse_active && !client.log.iter().any(|l| l == "activate"));
    }

    #[test]
    fn deactivate_mouse_only_when_active() {
        let mut s = started();
        s.key_dest = KeyDest::Game;
        s.client_initialized = true;
        let mut plat = FakePlatform::default();
        let mut client = FakeClient::default();
        s.deactivate_mouse(&mut plat, &mut client); // не активна — no-op
        assert!(client.log.is_empty() && plat.calls.is_empty());
        s.mouse_active = true;
        s.deactivate_mouse(&mut plat, &mut client);
        assert!(!s.mouse_active);
        assert_eq!(client.log, vec!["deactivate".to_string()]);
        assert_eq!(plat.calls, vec!["grab:false".to_string()]);
    }

    #[test]
    fn toggle_same_state_is_noop() {
        let mut s = started();
        let opts = ToggleMouseOptions::default();
        let mut plat = FakePlatform::default();
        let mut client = FakeClient::default();
        let mut sink = RecSink::default();
        let fds = s.toggle_client_mouse(KeyDest::Game, KeyDest::Game, &opts, 0.0, &mut plat, &mut client, &mut sink);
        assert!(fds.is_empty() && plat.calls.is_empty() && client.log.is_empty());
    }

    #[test]
    fn toggle_game_to_menu_deactivates_and_ungrabs_evdev() {
        let mut s = started();
        s.client_initialized = true;
        s.evdev.devices = 1;
        s.evdev.fds[0] = 7;
        s.evdev.grab = true;
        let opts = ToggleMouseOptions { has_look_event: true, ..Default::default() };
        let mut plat = FakePlatform::default();
        let mut client = FakeClient::default();
        let mut sink = RecSink::default();
        let fds = s.toggle_client_mouse(KeyDest::Menu, KeyDest::Game, &opts, 1.0, &mut plat, &mut client, &mut sink);
        assert_eq!(fds, vec![7]);
        assert!(!s.evdev.grab);
        assert_eq!(client.log, vec!["deactivate".to_string()]);
        assert!(plat.calls.iter().any(|c| c == "grab:false"));
        assert!(plat.calls.iter().any(|c| c == "relmode:false"));
    }

    #[test]
    fn toggle_menu_to_game_warps_and_grabs() {
        let mut s = started();
        s.client_initialized = true;
        let opts = ToggleMouseOptions { window_center_x: 320, window_center_y: 240, has_look_event: true, ..Default::default() };
        let mut plat = FakePlatform::default();
        let mut client = FakeClient::default();
        let mut sink = RecSink::default();
        s.toggle_client_mouse(KeyDest::Game, KeyDest::Menu, &opts, 5.0, &mut plat, &mut client, &mut sink);
        assert!(plat.calls.iter().any(|c| c == "warp:320,240"));
        assert!(plat.calls.iter().any(|c| c == "grab:true"));
        assert!(plat.calls.iter().any(|c| c == "relmode:true"));
        assert_eq!(client.log, vec!["activate".to_string()]);
        // вторая ветка (else) взводит evdev grab: escape-up + clear
        assert!(s.evdev.grab);
        approx(s.evdev.grabtime, 5.5);
        assert_eq!(sink.keys, vec![(K_ESCAPE, false)]);
        assert_eq!(sink.clears, 1);
    }

    #[test]
    fn toggle_game_touch_branch_skips_warp() {
        let mut s = started();
        s.client_initialized = true;
        let opts = ToggleMouseOptions { touch_enable: true, has_look_event: true, ..Default::default() };
        let mut plat = FakePlatform::default();
        let mut client = FakeClient::default();
        let mut sink = RecSink::default();
        s.toggle_client_mouse(KeyDest::Game, KeyDest::Console, &opts, 0.0, &mut plat, &mut client, &mut sink);
        assert!(!plat.calls.iter().any(|c| c.starts_with("warp")));
        assert!(plat.calls.iter().any(|c| c == "relmode:false"));
        assert!(plat.calls.iter().any(|c| c == "grab:false"));
        assert_eq!(client.log, vec!["activate".to_string()]);
    }

    #[test]
    fn toggle_background_map_keeps_evdev_grab() {
        // new=Menu, но background map без демо → условие ложно → else: grab=true
        let mut s = started();
        s.client_initialized = true;
        let opts = ToggleMouseOptions { is_background_map: true, is_background_demo: false, ..Default::default() };
        let mut plat = FakePlatform::default();
        let mut client = FakeClient::default();
        let mut sink = RecSink::default();
        s.toggle_client_mouse(KeyDest::Menu, KeyDest::Game, &opts, 2.0, &mut plat, &mut client, &mut sink);
        assert!(s.evdev.grab);
        approx(s.evdev.grabtime, 2.5);
        assert_eq!(client.log, vec!["deactivate".to_string()]);
    }

    // --- engine_append_move -------------------------------------------------------
    #[test]
    fn engine_move_guards() {
        let mut s = started();
        s.key_dest = KeyDest::Game;
        let mut cmd = UserCmd::default();
        let mut view = ViewState::default();
        let mut sink1 = RecSink::default();
        s.engine_append_move(&mut cmd, &mut view, true, true, Some((100, 100)), (1.0, 1.0, 10.0, 10.0), (0.0, 0.0, 0.0, 0.0), &mut sink1);
        assert_eq!(view.angles, [0.0, 0.0, 0.0]); // has_look_event → клиент сам
        let mut view2 = ViewState { paused: true, ..Default::default() };
        s.engine_append_move(&mut cmd, &mut view2, true, false, None, (1.0, 0.0, 0.0, 0.0), (0.0, 0.0, 0.0, 0.0), &mut sink1);
        assert_eq!(cmd.forwardmove, 0.0);
        let mut view3 = ViewState::default();
        s.engine_append_move(&mut cmd, &mut view3, false, false, None, (1.0, 0.0, 0.0, 0.0), (0.0, 0.0, 0.0, 0.0), &mut sink1);
        assert_eq!(cmd.forwardmove, 0.0); // !active — блок целиком пропущен
    }

    #[test]
    fn engine_move_engine_mouse_and_sensitivity() {
        let mut s = started();
        s.key_dest = KeyDest::Game;
        s.cfg.m_enginemouse = true;
        let mut cmd = UserCmd::default();
        let mut sink = RecSink::default();
        let mut view = ViewState::default(); // fov 90 → sens 1
        s.engine_append_move(&mut cmd, &mut view, true, false, Some((10, 5)), (0.0, 0.0, 0.0, 0.0), (0.0, 0.0, 0.0, 0.0), &mut sink);
        approx(view.pitch(), 5.0 * 0.022);
        approx(view.yaw(), -10.0 * 0.022);
        let mut view = ViewState { fov_x: 180.0, ..Default::default() };
        s.engine_append_move(&mut cmd, &mut view, true, false, Some((10, 5)), (0.0, 0.0, 0.0, 0.0), (0.0, 0.0, 0.0, 0.0), &mut sink);
        approx(view.pitch(), 2.0 * 5.0 * 0.022);
        approx(view.yaw(), -2.0 * 10.0 * 0.022);
    }

    #[test]
    fn engine_move_joy_look_and_pitch_clamp() {
        let mut s = started();
        s.key_dest = KeyDest::Game;
        let mut cmd = UserCmd::default();
        let mut sink = RecSink::default();
        let mut view = ViewState { angles: [80.0, 0.0, 0.0], ..Default::default() };
        // joy (forward, side, dyaw, dpitch); touch добавляется
        s.engine_append_move(&mut cmd, &mut view, true, false, None, (0.8, 0.0, 4.0, 30.0), (0.0, 0.0, 1.0, 0.0), &mut sink);
        approx(cmd.forwardmove, 320.0);
        approx(view.yaw(), 5.0); // (4+1)*sens(1)
        approx(view.pitch(), 90.0); // 80+30 → bound(-90, ., 90)
        let mut view = ViewState { angles: [-80.0, 0.0, 0.0], ..Default::default() };
        s.engine_append_move(&mut cmd, &mut view, true, false, None, (0.0, 0.0, 0.0, -30.0), (0.0, 0.0, 0.0, 0.0), &mut sink);
        approx(view.pitch(), -90.0);
    }

    #[test]
    fn engine_move_look_filter_applies_to_joy_only() {
        let mut s = started();
        s.key_dest = KeyDest::Game;
        s.cfg.look_filter = true;
        let mut cmd = UserCmd::default();
        let mut sink = RecSink::default();
        let mut view = ViewState::default();
        s.engine_append_move(&mut cmd, &mut view, true, false, None, (0.0, 0.0, 10.0, 20.0), (0.0, 0.0, 0.0, 0.0), &mut sink);
        approx(view.yaw(), 5.0);
        approx(view.pitch(), 10.0);
    }

    // --- Host_InputFrame ------------------------------------------------------------
    fn host_ctx() -> HostFrameContext {
        HostFrameContext { host_state: HostState::Frame, paused: false, fullscreen: true, has_look_event: true }
    }

    #[test]
    fn host_frame_look_event_flow() {
        let mut s = started();
        s.key_dest = KeyDest::Game;
        s.mouse_active = true;
        let mut ctx = host_ctx();
        let sources = LookSources { engine_mouse: Some((10, 5)), joy: (0.5, -0.5, 2.0, 3.0), touch: (0.0, 0.0, 0.0, 0.0) };
        let mut plat = FakePlatform::default();
        let mut client = FakeClient::default();
        let mut sink = RecSink::default();
        let ui = UiContext::default();
        s.host_input_frame(&mut ctx, &sources, &mut plat, &mut client, &mut sink, &ui);
        // yaw = -10*0.022 + 2 = -0.22+2; pitch = 5*0.022 + 3
        assert!(client.log.iter().any(|l| l.starts_with("look:1.78")), "{:?}", client.log);
        assert!(client.log.iter().any(|l| l == "move:0.5,-0.5"));
        assert_eq!(sink.cbuf, 1);
    }

    #[test]
    fn host_frame_restart_becomes_frame_and_missing_init_returns() {
        let mut s = started();
        s.key_dest = KeyDest::Menu;
        let mut ctx = HostFrameContext { host_state: HostState::Restart, ..host_ctx() };
        ctx.has_look_event = false;
        let mut plat = FakePlatform::default();
        let mut client = FakeClient::default();
        let mut sink = RecSink::default();
        s.host_input_frame(&mut ctx, &LookSources::default(), &mut plat, &mut client, &mut sink, &UiContext::default());
        assert_eq!(ctx.host_state, HostState::Frame);
        assert!(s.mouse_active); // дошёл до activate_mouse
        // не инициализирована: после cbuf — ранний return, состояние не трогаем
        let mut s2 = InputSystem::new();
        let mut ctx2 = HostFrameContext { host_state: HostState::Sleep, ..host_ctx() };
        ctx2.has_look_event = false;
        s2.host_input_frame(&mut ctx2, &LookSources::default(), &mut plat, &mut client, &mut sink, &UiContext::default());
        assert_eq!(ctx2.host_state, HostState::Sleep);
    }

    #[test]
    fn host_frame_nonframe_state_deactivates() {
        let mut s = started();
        s.mouse_active = true;
        s.key_dest = KeyDest::Game;
        s.client_initialized = true;
        let mut ctx = HostFrameContext { host_state: HostState::NoFocus, has_look_event: false, ..host_ctx() };
        let mut plat = FakePlatform::default();
        let mut client = FakeClient::default();
        let mut sink = RecSink::default();
        s.host_input_frame(&mut ctx, &LookSources::default(), &mut plat, &mut client, &mut sink, &UiContext::default());
        assert!(!s.mouse_active);
        assert_eq!(client.log, vec!["deactivate".to_string()]);
    }

    #[test]
    fn host_frame_paused_shutdown_unless_fullscreen() {
        let mut s = started();
        s.mouse_active = true;
        s.key_dest = KeyDest::Game;
        let mut plat = FakePlatform::default();
        let mut client = FakeClient::default();
        let mut sink = RecSink::default();
        let mut ctx = HostFrameContext { host_state: HostState::Frame, paused: true, fullscreen: false, has_look_event: false };
        s.host_input_frame(&mut ctx, &LookSources::default(), &mut plat, &mut client, &mut sink, &UiContext::default());
        assert!(!s.mouse_active); // paused + !fullscreen → deactivate и return
        s.mouse_active = true;
        let mut ctx = HostFrameContext { fullscreen: true, ..ctx };
        s.host_input_frame(&mut ctx, &LookSources::default(), &mut plat, &mut client, &mut sink, &UiContext::default());
        assert!(s.mouse_active); // fullscreen: shutdownMouse игнорируется
    }

    // --- evdev ---------------------------------------------------------------------
    #[test]
    fn ev_has_bit_and_device_qualifies() {
        let mut bits = [0u32; 4];
        bits[1] |= 1 << 5;
        assert!(ev_has_bit(&bits, 32 + 5));
        assert!(!ev_has_bit(&bits, 32 + 4));
        assert!(!ev_has_bit(&bits, 999));
        // клавиатура Ctrl+Space открывается даже без мыши
        assert!(evdev_device_qualifies(true, true, true, false, false, false, false, false));
        // мышь: нужны все три относительные оси
        assert!(evdev_device_qualifies(true, false, false, true, true, true, true, true));
        assert!(!evdev_device_qualifies(true, false, false, true, true, true, true, false));
        assert!(!evdev_device_qualifies(true, false, false, true, false, true, true, true));
        assert!(!evdev_device_qualifies(false, true, true, true, true, true, true, true));
        assert!(!evdev_device_qualifies(true, false, false, false, true, true, true, true));
    }

    #[test]
    fn evdev_frame_accumulates_and_maps_keys() {
        let mut s = started();
        s.key_dest = KeyDest::Game;
        s.evdev.devices = 1;
        s.evdev.fds[0] = 3;
        let mut sink = RecSink::default();
        let batches = vec![vec![
            EvdevRawEvent::RelX(3),
            EvdevRawEvent::RelY(-2),
            EvdevRawEvent::RelX(1),
            EvdevRawEvent::RelWheel(1),
            EvdevRawEvent::RelWheel(-1),
            EvdevRawEvent::Key { code: BTN_LEFT, value: 1 },
            EvdevRawEvent::Key { code: BTN_MIDDLE, value: 1 },
            EvdevRawEvent::Key { code: BTN_RIGHT, value: 0 },
            EvdevRawEvent::Key { code: 30, value: 1 }, // 'a' через mapper
        ]];
        let out = s.evdev_frame(&batches, 100.0, &mut sink, &|code, _v| 1000 + code);
        assert_eq!((out.dx, out.dy), (4, -2));
        approx(s.evdev.x, -4.0 * 0.022);
        approx(s.evdev.y, -2.0 * 0.022);
        assert_eq!(
            sink.keys,
            vec![
                (K_MWHEELDOWN, true), (K_MWHEELDOWN, false),
                (K_MWHEELUP, true), (K_MWHEELUP, false),
                (K_MOUSE1, true), (K_MOUSE3, true) /* BTN_MIDDLE */, (K_MOUSE2, false) /* BTN_RIGHT */,
                (1030, true),
            ]
        );
        // grabtime=0 <= realtime → grab сброшен в конце кадра (C)
        assert!(!s.evdev.grab);
    }

    #[test]
    fn evdev_frame_keys_suppressed_outside_game_but_rel_counts() {
        let mut s = started();
        s.key_dest = KeyDest::Menu;
        s.evdev.devices = 1;
        let mut sink = RecSink::default();
        let batches = vec![vec![
            EvdevRawEvent::RelX(10),
            EvdevRawEvent::Key { code: BTN_LEFT, value: 1 },
            EvdevRawEvent::RelWheel(1), // колесо внутри EV_REL — всегда
        ]];
        let out = s.evdev_frame(&batches, 0.0, &mut sink, &|c, _| c);
        assert_eq!(out.dx, 10);
        assert_eq!(sink.keys, vec![(K_MWHEELDOWN, true), (K_MWHEELDOWN, false)]);
        approx(s.evdev.x, -10.0 * 0.022);
    }

    #[test]
    fn evdev_frame_wheel_zero_is_up_quirk() {
        let mut s = started();
        s.evdev.devices = 1;
        let mut sink = RecSink::default();
        let _ = s.evdev_frame(&[vec![EvdevRawEvent::RelWheel(0)]], 0.0, &mut sink, &|c, _| c);
        assert_eq!(sink.keys, vec![(K_MWHEELUP, true), (K_MWHEELUP, false)]);
    }

    #[test]
    fn evdev_frame_m_ignore_skips_accumulation_but_not_keys() {
        let mut s = started();
        s.key_dest = KeyDest::Game;
        s.cfg.m_ignore = true;
        s.evdev.devices = 1;
        let mut sink = RecSink::default();
        let batches = vec![vec![EvdevRawEvent::RelX(10), EvdevRawEvent::Key { code: BTN_LEFT, value: 1 }]];
        let out = s.evdev_frame(&batches, 0.0, &mut sink, &|c, _| c);
        assert_eq!(out.dx, 10);
        approx(s.evdev.x, 0.0);
        assert_eq!(sink.keys, vec![(K_MOUSE1, true)]);
    }

    #[test]
    fn evdev_frame_grab_expiry() {
        let mut s = started();
        s.evdev.devices = 2;
        s.evdev.fds = [3, 4, -1, -1, -1];
        let mut sink = RecSink::default();
        let fds = s.evdev_set_grab(true, 10.0, &mut sink);
        assert!(fds.is_empty());
        assert!(s.evdev.grab);
        approx(s.evdev.grabtime, 10.5);
        assert_eq!(sink.keys, vec![(K_ESCAPE, false)]);
        assert_eq!(sink.clears, 1);
        // realtime ещё не дошёл: ни grab-иоctl, ни сброса grab
        let out = s.evdev_frame(&[vec![], vec![]], 10.2, &mut sink, &|c, _| c);
        assert!(out.grabbed_devices.is_empty() && s.evdev.grab);
        // время пришло: grab для обоих устройств + clear на каждое, grab=false в конце
        let out = s.evdev_frame(&[vec![], vec![]], 10.6, &mut sink, &|c, _| c);
        assert_eq!(out.grabbed_devices, vec![0, 1]);
        assert_eq!(out.cleared_states, 2);
        assert!(!s.evdev.grab);
        // снятие grab'а возвращает все fd
        assert_eq!(s.evdev_set_grab(false, 11.0, &mut sink), vec![3, 4]);
    }

    #[test]
    fn evdev_frame_multi_device_double_counts_dx() {
        // C quirk: dx/dy не сбрасываются между устройствами
        let mut s = started();
        s.evdev.devices = 2;
        let mut sink = RecSink::default();
        let batches = vec![vec![EvdevRawEvent::RelX(10)], vec![EvdevRawEvent::RelX(1)]];
        let _ = s.evdev_frame(&batches, 0.0, &mut sink, &|c, _| c);
        // устройство 0: x += -10*yaw; устройство 1: dx уже 11 → x += -11*yaw
        approx(s.evdev.x, -(10.0 + 11.0) * 0.022);
    }

    #[test]
    fn evdev_move_drains() {
        let mut s = InputSystem::new();
        s.evdev.x = 1.5;
        s.evdev.y = -2.5;
        let (mut yaw, mut pitch) = (10.0f32, 20.0f32);
        s.evdev_move(&mut yaw, &mut pitch);
        approx(yaw, 11.5);
        approx(pitch, 17.5);
        approx(s.evdev.x, 0.0);
        approx(s.evdev.y, 0.0);
    }

    struct FakeEvdev;
    impl EvdevPlatform for FakeEvdev {
        fn check_permissions(&mut self) {}
        fn open_device(&mut self, path: &str) -> Option<i32> {
            if path.contains("bad") {
                None
            } else {
                Some(42)
            }
        }
        fn close_device(&mut self, _fd: i32) {}
        fn grab_device(&mut self, _fd: i32, _grab: bool) {}
    }

    #[test]
    fn evdev_open_close_paths() {
        let mut s = InputSystem::new();
        let mut p = FakeEvdev;
        assert_eq!(s.evdev_open_device(&mut p, "/dev/input/event0"), EvdevOpenResult::Opened { index: 0, fd: 42 });
        assert_eq!(s.evdev_open_device(&mut p, "/dev/input/event0"), EvdevOpenResult::AlreadyOpen { index: 0 });
        assert_eq!(s.evdev_open_device(&mut p, "/dev/input/bad"), EvdevOpenResult::PlatformFailed);
        assert_eq!(s.evdev_open_device(&mut p, "/dev/input/event1"), EvdevOpenResult::Opened { index: 1, fd: 42 });
        assert_eq!(s.evdev.devices, 2);
        // close по пути: сдвиг
        let c = s.evdev_close_device("/dev/input/event0").unwrap();
        assert_eq!((c.index, c.path.as_str()), (0, "/dev/input/event0"));
        assert_eq!(s.evdev.devices, 1);
        assert_eq!(s.evdev.paths[0], "/dev/input/event1");
        // close по числовому индексу ("1" >= devices=1 → None; "0" работает)
        assert!(s.evdev_close_device("1").is_none());
        assert!(s.evdev_close_device("notopen").is_none());
        assert!(s.evdev_close_device("").is_none());
        assert!(s.evdev_close_device("0").is_some());
        assert_eq!(s.evdev.devices, 0);
        // "12a" не all-digits → поиск по пути → None
        assert!(s.evdev_close_device("12a").is_none());
    }

    #[test]
    fn evdev_open_full() {
        let mut s = InputSystem::new();
        s.evdev.devices = MAX_EVDEV_DEVICES;
        let mut p = FakeEvdev;
        assert_eq!(s.evdev_open_device(&mut p, "/dev/input/event9"), EvdevOpenResult::Full);
    }

    #[test]
    fn q_isdigit_cases() {
        assert!(q_isdigit("0") && q_isdigit("123"));
        assert!(!q_isdigit("") && !q_isdigit("12a") && !q_isdigit("-1") && !q_isdigit(" 1"));
    }

    // --- реализация трейтов: нейтральные дефолты + Queued*/SDL ------------------
    #[test]
    fn unsupported_platform_is_neutral_not_panicking() {
        let mut p = UnsupportedPlatform;
        assert_eq!(p.mouse_state(), (0, 0));
        assert_eq!(p.relative_mouse_state(), (0, 0));
        p.warp_mouse(5, 5);
        p.show_cursor(true);
        p.set_cursor(&XashCursor(1));
        p.set_relative_mouse_mode(true);
        p.set_window_grab(true);
        assert_eq!(p.wnd_proc(1, WM_MOUSEMOVE, 0, 0), 0);
    }

    #[test]
    fn queued_platform_replays_events_with_sdl_relative_semantics() {
        let mut p = QueuedPlatformInput::with_events([
            QueuedPlatformEvent::MouseMove { x: 10, y: 20 },
            QueuedPlatformEvent::MouseMotion { dx: 5, dy: -2 },
            QueuedPlatformEvent::MouseButton { index: 0, down: true },
            QueuedPlatformEvent::MouseButton { index: 2, down: true },
            QueuedPlatformEvent::ShowCursor(false),
            QueuedPlatformEvent::SetWindowGrab(true),
        ]);
        assert_eq!(p.pending(), 6);
        assert_eq!(p.mouse_state(), (15, 18));
        assert_eq!(p.pending(), 0);
        assert_eq!(p.buttons, 0b101);
        assert!(!p.cursor_visible && p.grabbed);
        // relative: дельта с прошлого вызова, потом сброс (SDL)
        assert_eq!(p.relative_mouse_state(), (15, 18));
        assert_eq!(p.relative_mouse_state(), (0, 0));
        // warp: позиция меняется, relative не накапливается
        p.warp_mouse(100, 100);
        assert_eq!(p.mouse_state(), (100, 100));
        assert_eq!(p.relative_mouse_state(), (0, 0));
        assert_eq!(p.warp_log, vec![(100, 100)]);
        p.set_cursor(&XashCursor(7));
        assert_eq!(p.cursor, Some(XashCursor(7)));
        p.push_event(QueuedPlatformEvent::MouseButton { index: 0, down: false });
        let _ = p.mouse_state();
        assert_eq!(p.buttons, 0b100);
    }

    #[test]
    fn queued_platform_wndproc_decodes_mouse_messages() {
        let mut p = QueuedPlatformInput::new();
        let lp = |x: i32, y: i32| ((y as u16 as i64) << 16) | (x as u16 as i64);
        assert_eq!(p.wnd_proc(9, WM_MOUSEMOVE, 0, lp(10, 20)), 0);
        assert_eq!(p.mouse_state(), (10, 20));
        assert_eq!(p.wnd_proc(9, WM_LBUTTONDOWN, 0, lp(11, 21)), 0);
        assert_eq!(p.buttons & 1, 1);
        assert_eq!(p.wnd_proc(9, WM_MBUTTONDOWN, 0, lp(11, 21)), 0);
        assert_eq!(p.buttons & 0b101, 0b101);
        // колесо: старший short wparam = +120; lp — координаты курсора
        let wp = (120u32) << 16;
        let _ = p.wnd_proc(9, WM_MOUSEWHEEL, wp, lp(11, 21));
        assert_eq!(p.wheel_delta, 120);
        let _ = p.wnd_proc(9, WM_LBUTTONUP, 0, lp(11, 21));
        assert_eq!(p.buttons, 0b100);
        assert_eq!(p.wndproc_log.len(), 5);
        // чистое декодирование отдельно
        assert_eq!(decode_wnd_proc(0x9999, 0, 0), WndProcEffect::None);
        assert_eq!(wndproc_coords(lp(-3, 7)), (-3, 7));
        assert_eq!(wndproc_wheel_delta((0xFF88u32) << 16), -120);
    }

    #[test]
    fn queued_evdev_open_read_grab_close_cycle() {
        let mut p = QueuedEvdevPlatform::new();
        p.check_permissions();
        assert!(p.permissions_checked);
        p.deny_path("/dev/input/bad");
        assert_eq!(p.open_device("/dev/input/bad"), None);
        let fd = p.open_device("/dev/input/event0").unwrap();
        assert_eq!(fd, 100);
        assert_eq!(p.open_device("/dev/input/event0"), Some(fd)); // тот же путь — тот же fd
        let fd2 = p.open_device("/dev/input/event1").unwrap();
        assert_eq!((fd2, p.opened.len()), (101, 2));
        p.push_events(fd, [EvdevRawEvent::RelX(3), EvdevRawEvent::Key { code: BTN_LEFT, value: 1 }]);
        p.push_event(fd2, EvdevRawEvent::RelY(-1));
        assert_eq!(p.pending(fd), 2);
        p.grab_device(fd, true);
        p.grab_device(999, true); // неизвестный fd — ignored
        assert!(p.is_grabbed(fd) && !p.is_grabbed(999));
        // read вычитывает очередь досуха, соседний fd не тронут
        assert_eq!(p.read_events(fd), vec![EvdevRawEvent::RelX(3), EvdevRawEvent::Key { code: BTN_LEFT, value: 1 }]);
        assert!(p.read_events(fd).is_empty());
        assert_eq!(p.read_events(fd2), vec![EvdevRawEvent::RelY(-1)]);
        assert!(p.read_events(999).is_empty()); // неизвестный fd — пусто
        p.close_device(fd);
        assert!(!p.is_open(fd) && p.closed == vec![fd]);
        p.close_device(fd); // повторный close — no-op
        assert_eq!(p.closed.len(), 1);
    }

    #[test]
    fn queued_evdev_autodetect_opens_only_qualifying_unique() {
        let mut p = QueuedEvdevPlatform::new();
        p.add_candidate("/dev/input/event0", true);
        p.add_candidate("/dev/input/event1", false); // не прошёл пробы
        p.add_candidate("/dev/input/event0", true); // дубль — пропуск
        p.add_candidate("/dev/input/event2", true);
        let mut state = EvdevState::default();
        p.autodetect(&mut state);
        assert_eq!(state.devices, 2);
        assert_eq!(state.paths[0], "/dev/input/event0");
        assert_eq!(state.paths[1], "/dev/input/event2");
        assert_eq!(state.fds, [100, 101, -1, -1, -1]);
        // повторный autodetect ничего не добавляет
        p.autodetect(&mut state);
        assert_eq!(state.devices, 2);
    }

    #[test]
    fn queued_move_providers_drain_in_order_then_zero() {
        let mut p = QueuedMoveProviders::new();
        assert!(!p.joy_initialized);
        p.joy_init();
        assert!(p.joy_initialized);
        p.push_joy(1.0, 0.0, 0.0, 0.0);
        p.push_joy_many([(0.0, -1.0, 2.0, 3.0)]);
        p.push_touch(0.5, 0.5, 0.0, 0.0);
        assert_eq!(p.joy_pending(), 2);
        assert_eq!(p.joy_finalize_move(), (1.0, 0.0, 0.0, 0.0));
        assert_eq!(p.joy_finalize_move(), (0.0, -1.0, 2.0, 3.0));
        assert_eq!(p.joy_finalize_move(), (0.0, 0.0, 0.0, 0.0)); // пусто — покой, не повтор
        assert_eq!(p.touch_get_move(), (0.5, 0.5, 0.0, 0.0));
        assert_eq!(p.touch_get_move(), (0.0, 0.0, 0.0, 0.0));
        assert_eq!((p.joy_polls, p.touch_polls), (3, 2));
    }

    #[test]
    fn sdl_platform_without_window_guards_window_ops() {
        // Без SDL_Init/окна дёргаем только guarded-пути (окно=0).
        let mut p = Sdl2PlatformInput::new();
        assert_eq!(p.window_ptr(), 0);
        p.warp_mouse(10, 10); // no-op без окна, не падаем
        p.set_window_grab(true);
        assert_eq!(p.wnd_proc(0, WM_MOUSEMOVE, 0, 0), 0);
        p.set_window(0x1234);
        assert_eq!(p.window_ptr(), 0x1234);
        let alias: RealSdlPlatformInput = Sdl2PlatformInput::with_window(0);
        assert_eq!(alias.window_ptr(), 0);
    }

    #[test]
    fn queued_platform_drives_engine_append_move_from_platform() {
        // сквозной путь: очередь -> relative -> углы, провайдеры -> cmd
        let mut s = started();
        s.key_dest = KeyDest::Game;
        s.cfg.m_enginemouse = true;
        let mut plat = QueuedPlatformInput::with_events([
            QueuedPlatformEvent::MouseMotion { dx: 10, dy: 5 },
        ]);
        let mut providers = QueuedMoveProviders::new();
        providers.push_joy(1.0, 0.0, 0.0, 0.0);
        let mut cmd = UserCmd::default();
        let mut view = ViewState::default();
        let mut sink = RecSink::default();
        s.engine_append_move_from_platform(
            &mut cmd, &mut view, true, false, &mut plat,
            providers.joy_finalize_move(), providers.touch_get_move(), &mut sink,
        );
        approx(view.pitch(), 5.0 * 0.022);
        approx(view.yaw(), -10.0 * 0.022);
        approx(cmd.forwardmove, 400.0);
        assert_eq!(plat.pending(), 0);
    }

    #[test]
    fn set_cursor_activates_only_in_menu() {
        let mut s = started();
        let mut plat = FakePlatform::default();
        s.key_dest = KeyDest::Game;
        s.set_cursor(XashCursor(9), &mut plat);
        assert!(plat.calls.is_empty());
        s.key_dest = KeyDest::Menu;
        s.set_cursor(XashCursor(9), &mut plat);
        assert_eq!(plat.calls, vec!["cursor:9".to_string()]);
    }

    #[test]
    fn keyname_type_shape() {
        let k = KeyName { name: "MOUSE1", keynum: K_MOUSE1, binding: "+attack" };
        assert_eq!(k.keynum, 241);
        let alias: keyname_t = k;
        assert_eq!(alias.name, "MOUSE1");
    }
}
