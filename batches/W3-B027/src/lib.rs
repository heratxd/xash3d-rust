//! joyinput.h / joyinput.c - joystick common input code (Xash3D, GPL-3.0-or-later)
//!
//! Порт `xash3d/engine/client/joyinput.c` (473 строки) + `joyinput.h` (43 строки).
//! Вся математика осей (deadzone, пороги триггеров/hat-симуляции, scaling в
//! `Joy_FinalizeMove`) портирована реально. Платформенные зависимости
//! (SDL-джойстики, `Key_Event`, `CL_IsInMenu/CL_IsInConsole`, cvars, touch-текст)
//! заменены локальными trait/типами с меткой DEDUP.
//!
//! REALIZATION (Linux): [`SdlJoystickBackend`] + [`sdlash_joy_init`] -
//! настоящий SDL2 FFI (`extern "C"`, линк `SDL2`, стиль W3-B076) по
//! `platform/sdl/events.c`: GameController-путь (`SDLash_JoyInit_New`,
//! дефолт в C) и старый joystick-путь (`SDLash_JoyInit_Old`), поллинг
//! `SDL_PollEvent` с декодированием joy/controller событий как в
//! `SDLash_EventFilter`. Для headless/тестов - [`QueuedJoystickBackend`]
//! (очередь событий в стиле W2-B030, кормит ту же ось/deadzone-логику).
//!
//! Глобалы C (`joyaxis[]`, `joyaxesmap[]`, `initialized`, convar-указатели)
//! свёрнуты в [`JoyState`] + [`JoyConfig`] (значения cvars из `Joy_Init`).

// === DEDUP(platform) =======================================================
// Базовые типы приходят от платформы Xash (не из joyinput.h/.c):
/// DEDUP(platform): C `byte` = `unsigned char`.
pub type Byte = u8;
/// DEDUP(platform): C `qboolean` (в оригинале - int 0/1, здесь bool).
pub type Qboolean = bool;

// === DEDUP(keydefs): коды клавиш (engine/keydefs.h) ========================
pub const K_UPARROW: i32 = 128;
pub const K_DOWNARROW: i32 = 129;
pub const K_LEFTARROW: i32 = 130;
pub const K_RIGHTARROW: i32 = 131;
pub const K_JOY1: i32 = 203;
pub const K_JOY2: i32 = 204;
pub const K_AUX1: i32 = 207;

/// DEDUP(platform): C `SHRT_MAX` (в .c есть fallback `#define SHRT_MAX 0x7FFF`).
pub const SHRT_MAX: i16 = 0x7FFF;

// === joyinput.h: hat-маска (как SDL hat values) ============================
pub const JOY_HAT_CENTERED: u8 = 0;
pub const JOY_HAT_UP: u8 = 1 << 0; // BIT(0)
pub const JOY_HAT_RIGHT: u8 = 1 << 1; // BIT(1)
pub const JOY_HAT_DOWN: u8 = 1 << 2; // BIT(2)
pub const JOY_HAT_LEFT: u8 = 1 << 3; // BIT(3)
pub const JOY_HAT_RIGHTUP: u8 = JOY_HAT_RIGHT | JOY_HAT_UP;
pub const JOY_HAT_RIGHTDOWN: u8 = JOY_HAT_RIGHT | JOY_HAT_DOWN;
pub const JOY_HAT_LEFTUP: u8 = JOY_HAT_LEFT | JOY_HAT_UP;
pub const JOY_HAT_LEFTDOWN: u8 = JOY_HAT_LEFT | JOY_HAT_DOWN;

/// `JOY_SIMULATED_HAT_ID` в .c (-1): id "виртуальной" шапки от стиков.
pub const JOY_SIMULATED_HAT_ID: i32 = -1;
/// `MAX_AXES` в .c = `JOY_AXIS_NULL` = 6 (поддерживаются только 6 осей).
pub const MAX_AXES: usize = 6;

// === engineAxis_t (joyinput.c:34-43) =======================================
/// Внутренняя ось движка (не hardware-id из события).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum EngineAxis {
    Side = 0,  // JOY_AXIS_SIDE  (left stick, x)
    Fwd = 1,   // JOY_AXIS_FWD   (left stick, y)
    Pitch = 2, // JOY_AXIS_PITCH (right stick, y)
    Yaw = 3,   // JOY_AXIS_YAW   (right stick, x)
    Rt = 4,    // JOY_AXIS_RT    (right trigger)
    Lt = 5,    // JOY_AXIS_LT    (left trigger)
    Null = 6,  // JOY_AXIS_NULL
}

pub const JOY_AXIS_SIDE: EngineAxis = EngineAxis::Side;
pub const JOY_AXIS_FWD: EngineAxis = EngineAxis::Fwd;
pub const JOY_AXIS_PITCH: EngineAxis = EngineAxis::Pitch;
pub const JOY_AXIS_YAW: EngineAxis = EngineAxis::Yaw;
pub const JOY_AXIS_RT: EngineAxis = EngineAxis::Rt;
pub const JOY_AXIS_LT: EngineAxis = EngineAxis::Lt;
pub const JOY_AXIS_NULL: EngineAxis = EngineAxis::Null;

impl EngineAxis {
    /// Все настоящие оси (без Null) в порядке enum.
    pub const ALL: [EngineAxis; 6] = [
        EngineAxis::Side,
        EngineAxis::Fwd,
        EngineAxis::Pitch,
        EngineAxis::Yaw,
        EngineAxis::Rt,
        EngineAxis::Lt,
    ];
    /// Индекс в `joyaxis[]` / `joyaxesmap[]` (для Null = 6, вне массива MAX_AXES).
    pub fn index(self) -> usize {
        self as usize
    }
    pub fn from_index(i: usize) -> Option<EngineAxis> {
        Some(match i {
            0 => EngineAxis::Side,
            1 => EngineAxis::Fwd,
            2 => EngineAxis::Pitch,
            3 => EngineAxis::Yaw,
            4 => EngineAxis::Rt,
            5 => EngineAxis::Lt,
            6 => EngineAxis::Null,
            _ => return None,
        })
    }
    pub fn from_raw(v: i32) -> Option<EngineAxis> {
        if v < 0 {
            None
        } else {
            EngineAxis::from_index(v as usize)
        }
    }
    /// C: `engineAxis >= JOY_AXIS_RT` (Null отсекается раньше, в AxisMotionEvent).
    pub fn is_trigger(self) -> bool {
        matches!(self, EngineAxis::Rt | EngineAxis::Lt)
    }
    /// C: стик-оси - все, кроме триггеров и Null.
    pub fn is_stick(self) -> bool {
        matches!(
            self,
            EngineAxis::Side | EngineAxis::Fwd | EngineAxis::Pitch | EngineAxis::Yaw
        )
    }
}

/// Дефолтный `joyaxesmap[]` (joyinput.c:51-59): hardware axis id -> engine axis.
pub const DEFAULT_AXES_MAP: [EngineAxis; MAX_AXES] = [
    EngineAxis::Side,  // left stick, x
    EngineAxis::Fwd,   // left stick, y
    EngineAxis::Pitch, // right stick, y
    EngineAxis::Yaw,   // right stick, x
    EngineAxis::Rt,    // right trigger
    EngineAxis::Lt,    // left trigger
];

/// `struct joy_axis_s` (joyinput.c:61-65).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct JoyAxis {
    pub val: i16,
    pub prevval: i16,
}

// === JoyConfig: convar-значения из Joy_Init (joyinput.c:411-436) ===========
// DEDUP(cvar): в C это глобальные `convar_t *joy_*`; здесь POD-структура со
// значениями по умолчанию ровно как в Cvar_Get. При центральной сборке поля
// должны читаться из настоящего cvar-реестра (см. SUMMARY.md NEEDS).
#[derive(Debug, Clone, PartialEq)]
pub struct JoyConfig {
    pub pitch: f32,                  // joy_pitch   = "100.0"
    pub yaw: f32,                    // joy_yaw     = "100.0"
    pub side: f32,                   // joy_side    = "1.0"
    pub forward: f32,                // joy_forward = "1.0"
    pub lt_threshold: i32,           // joy_lt_threshold = "-16384"
    pub rt_threshold: i32,           // joy_rt_threshold = "-16384"
    pub side_key_threshold: i32,     // joy_side_key_threshold = "24576"
    pub forward_key_threshold: i32,  // joy_forward_key_threshold = "24576"
    pub side_deadzone: i32,          // joy_side_deadzone = "0"
    pub forward_deadzone: i32,       // joy_forward_deadzone = "0"
    pub pitch_deadzone: i32,         // joy_pitch_deadzone = "0"
    pub yaw_deadzone: i32,           // joy_yaw_deadzone = "0"
    /// joy_axis_binding = "sfpyrl" (+ флаг `modified` у convar_t).
    pub axis_binding: String,
    pub axis_binding_modified: bool,
    /// joy_found (CVAR_READ_ONLY): хранится float, как `convar_t.value`.
    pub found: f32,
    /// joy_index (CVAR_READ_ONLY): индекс активного джойстика.
    pub index: i32,
    pub enable: i32, // joy_enable = "1"
    /// Ветка `#if defined(XASH_SDL)` в Joy_FinalizeMove зашита compile-time
    /// флагом; здесь - поле (по умолчанию true = SDL-сборка: инвертированные
    /// look-оси). false воспроизводит не-SDL ветку 1:1.
    pub sdl_look_inverted: bool,
}

impl Default for JoyConfig {
    fn default() -> Self {
        JoyConfig {
            pitch: 100.0,
            yaw: 100.0,
            side: 1.0,
            forward: 1.0,
            lt_threshold: -16384,
            rt_threshold: -16384,
            side_key_threshold: 24576,
            forward_key_threshold: 24576,
            side_deadzone: 0,
            forward_deadzone: 0,
            pitch_deadzone: 0,
            yaw_deadzone: 0,
            axis_binding: String::from("sfpyrl"),
            axis_binding_modified: false,
            found: 0.0,
            index: 0,
            enable: 1,
            sdl_look_inverted: true,
        }
    }
}

impl JoyConfig {
    /// `joy_found->integer`: Cvar integer = trunc(float value) к нулю.
    pub fn found_integer(&self) -> i32 {
        self.found as i32
    }
    /// Установка joy_axis_binding извне = cvar поменял значение (`modified=true`).
    pub fn set_axis_binding(&mut self, s: &str) {
        self.axis_binding = String::from(s);
        self.axis_binding_modified = true;
    }
    pub fn deadzone_for(&self, axis: EngineAxis) -> Option<i32> {
        Some(match axis {
            EngineAxis::Fwd => self.forward_deadzone,
            EngineAxis::Side => self.side_deadzone,
            EngineAxis::Pitch => self.pitch_deadzone,
            EngineAxis::Yaw => self.yaw_deadzone,
            _ => return None,
        })
    }
    /// (trigButton, trigThreshold) из Joy_ProcessTrigger.
    pub fn trigger_for(&self, axis: EngineAxis) -> Option<(i32, i32)> {
        Some(match axis {
            EngineAxis::Rt => (K_JOY2, self.rt_threshold),
            EngineAxis::Lt => (K_JOY1, self.lt_threshold),
            _ => return None,
        })
    }
}

// === Чистая математика (REAL, тестируется без состояния) ===================

/// Deadzone из Joy_ProcessStick дословно:
/// `if (value < deadzone && value > -deadzone) value = 0;`
/// Границы НЕ обнуляются (строгое неравенство). Сравнение в i64: в C при
/// deadzone == INT_MIN выражение `-deadzone` - UB, здесь - корректно.
pub fn apply_deadzone(value: i16, deadzone: i32) -> i16 {
    let v = value as i64;
    let d = deadzone as i64;
    if v < d && v > -d {
        0
    } else {
        value
    }
}

/// Пересечение порога вверх: `val > thr && prevval <= thr`.
pub fn axis_crossed_above(val: i16, prevval: i16, threshold: i32) -> bool {
    (val as i64) > (threshold as i64) && (prevval as i64) <= (threshold as i64)
}

/// Пересечение порога вниз (release триггера): `val < thr && prevval >= thr`.
pub fn axis_crossed_below(val: i16, prevval: i16, threshold: i32) -> bool {
    (val as i64) < (threshold as i64) && (prevval as i64) >= (threshold as i64)
}

/// Тело Joy_GetHatValueForAxis: positive при пересечении +thr вверх,
/// negative при пересечении -thr вниз, иначе 0.
pub fn hat_value_for(val: i16, prevval: i16, threshold: i32, negative: u8, positive: u8) -> u8 {
    if axis_crossed_above(val, prevval, threshold) {
        return positive;
    }
    if (val as i64) < -(threshold as i64) && (prevval as i64) >= -(threshold as i64) {
        return negative;
    }
    0
}

/// Парсинг joy_axis_binding из Joy_FinalizeMove: байты 's'->Side, 'f'->Fwd,
/// 'y'->Yaw, 'p'->Pitch, 'r'->Rt, 'l'->Lt, всё прочее (и отсутствующие) -> Null.
/// ВНИМАНИЕ: help-текст cvar в Joy_Init называет r/l наоборот ("r - left
/// trigger, l - right trigger"); switch в Joy_FinalizeMove - источник правды,
/// он сохранён здесь. C-цикл идёт по 7 байтам `bind[7]` и пишет
/// joyaxesmap[6] за границами массива (баг); в Rust мапится только первые 6.
pub fn parse_axis_binding(s: &str) -> [EngineAxis; MAX_AXES] {
    let bytes = s.as_bytes();
    let mut out = [EngineAxis::Null; MAX_AXES];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = match bytes.get(i) {
            Some(b's') => EngineAxis::Side,
            Some(b'f') => EngineAxis::Fwd,
            Some(b'y') => EngineAxis::Yaw,
            Some(b'p') => EngineAxis::Pitch,
            Some(b'r') => EngineAxis::Rt,
            Some(b'l') => EngineAxis::Lt,
            _ => EngineAxis::Null,
        };
    }
    out
}

/// Конверсия кнопки из Joy_ButtonEvent. Возвращает (keycode, was_converted):
/// button > 32 -> `(button & 31) + K_AUX1` (с логом), иначе `button + K_AUX1`.
pub fn convert_joy_button(button: u8) -> (i32, bool) {
    if button > 32 {
        (((button & 31) as i32) + K_AUX1, true)
    } else {
        (button as i32 + K_AUX1, false)
    }
}

/// Изменение движения за кадр (аргументы Joy_FinalizeMove).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct MoveDelta {
    pub fw: f32,
    pub side: f32,
    pub dpitch: f32,
    pub dyaw: f32,
}

// === Лог (DEDUP: MsgDev) ====================================================
/// DEDUP(log): уровни MsgDev, используемые в joyinput.c (D_ERROR/D_INFO).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JoyLogLevel {
    Error,
    Info,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JoyLogMessage {
    pub level: JoyLogLevel,
    pub message: String,
}

// === Платформа: опрос джойстика (DEDUP(platform/SDL)) =======================
/// Событие опроса от бэкенда; соответствует Joy_*Event входам .c.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JoystickEvent {
    Axis { id: i32, axis: u8, value: i16 },
    Button { id: i32, button: u8, down: bool },
    Hat { id: i32, hat: u8, value: u8 },
    Ball { id: i32, ball: u8, xrel: i16, yrel: i16 },
    Added { id: i32 },
    Removed { id: i32 },
    /// SDL_CONTROLLERBUTTONDOWN/UP. В C (`platform/sdl/events.c`) эти
    /// события НЕ идут через Joy_ButtonEvent, а напрямую в Key_Event по
    /// таблице `sdlControllerButtonToEngine` - поэтому отдельный вариант,
    /// а не Button. Мост - [`controller_button_to_engine`].
    ControllerButton { id: i32, button: u8, down: bool },
}

/// DEDUP(platform): источник джойстик-событий. В C это SDL event loop
/// (`platform/sdl/events.c`, `SDLash_JoyInit`); здесь - опрос: `init` должен
/// вернуть число найденных джойстиков (значение joy_found), `poll_events` -
/// накопившиеся с прошлого вызова события. Реальные реализации -
/// [`SdlJoystickBackend`] (SDL2 FFI) и [`QueuedJoystickBackend`] (очередь).
pub trait JoystickBackend {
    /// Аналог `SDLash_JoyInit(joy_index)`: открыть джойстик с device-индексом
    /// `index` (joy_index, дефолт 0), вернуть число найденных устройств.
    /// Как в C, невалидный индекс -> открытие падает -> 0.
    fn init(&mut self, index: i32) -> i32;
    /// Забрать все pending-события (один poll-кадр SDL).
    fn poll_events(&mut self) -> Vec<JoystickEvent>;
    /// Удобный фильтр: только оси текущего poll-вызова.
    fn poll_axes(&mut self) -> Vec<(i32, u8, i16)> {
        self.poll_events()
            .into_iter()
            .filter_map(|e| match e {
                JoystickEvent::Axis { id, axis, value } => Some((id, axis, value)),
                _ => None,
            })
            .collect()
    }
    /// Удобный фильтр: только кнопки текущего poll-вызова.
    fn poll_buttons(&mut self) -> Vec<(i32, u8, bool)> {
        self.poll_events()
            .into_iter()
            .filter_map(|e| match e {
                JoystickEvent::Button { id, button, down } => Some((id, button, down)),
                _ => None,
            })
            .collect()
    }
}

/// DEDUP(key input): приёмник Key_Event/Key_IsDown/Key_KeynumToString.
/// В C это глобалы из keys.c/input.h.
pub trait KeySink {
    fn key_event(&mut self, key: i32, down: bool);
    fn key_is_down(&self, key: i32) -> bool;
    /// DEDUP: `Key_KeynumToString`; по умолчанию - десятичное число.
    fn key_num_to_string(&self, key: i32) -> String {
        key.to_string()
    }
}

// === SDL2 FFI (Linux REALIZATION, стиль W3-B076) ============================
// Подмножество C API из /usr/include/SDL2 (SDL 2.32), линк #[link(name="SDL2")],
// без внешних крейтов. Покрывает ровно то, что дёргает platform/sdl/events.c:
// SDLash_JoyInit_New/Old + поллинг SDL_PollEvent в SDLash_PollEvents.
pub const SDL_INIT_JOYSTICK: u32 = 0x0000_0200;
pub const SDL_INIT_GAMECONTROLLER: u32 = 0x0000_2000;
/// SDL_Enable / SDL_Disable для SDL_*EventState.
pub const SDL_DISABLE: i32 = 0;
pub const SDL_ENABLE: i32 = 1;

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
/// SDL_CONTROLLER_AXIS_INVALID (-1 как u8 в событии).
pub const SDL_CONTROLLER_AXIS_INVALID: u8 = 0xFF;
pub const SDL_CONTROLLER_AXIS_TRIGGERLEFT: u8 = 4;
pub const SDL_CONTROLLER_AXIS_TRIGGERRIGHT: u8 = 5;

/// Таблица `sdlControllerButtonToEngine` из events.c (индекс = SDL_GameControllerButton):
/// [0]=INVALID->K_AUX16(222), A/B/X/Y->K_AUX1..4 (207..210),
/// BACK->K_AUX7(213), GUIDE->K_AUX8(214), START->K_AUX9(215),
/// LEFTSTICK->K_AUX10(216), RIGHTSTICK->K_AUX11(217),
/// LEFTSHOULDER->K_AUX5(211), RIGHTSHOULDER->K_AUX6(212),
/// DPAD_UP/DOWN/LEFT/RIGHT->K_UPARROW..RIGHTARROW (128..131).
/// В C индекс `event->cbutton.button` (u8) не проверяется - выход за таблицу
/// был бы UB; здесь [`controller_button_to_engine`] возвращает None вне 0..16.
pub const SDL_CONTROLLER_BUTTON_TO_ENGINE: [i32; 16] = [
    222, 207, 208, 209, 210, 213, 214, 215, 216, 217, 211, 212, 128, 129, 130, 131,
];

/// Маппинг SDL_CONTROLLER_BUTTON_* -> engine keycode (см. таблицу выше).
pub fn controller_button_to_engine(button: u8) -> Option<i32> {
    SDL_CONTROLLER_BUTTON_TO_ENGINE.get(button as usize).copied()
}

/// Декодирует сырой `SDL_Event` (56 байт, как отдаёт `SDL_PollEvent`) в
/// [`JoystickEvent`]; не-джойстик типы -> None. Чистая функция (без SDL-вызовов),
/// оффсеты полей сверены с хидерами SDL 2.32 (как в W3-B076): type@0,
/// which@8, axis/button/hat/ball@12, hat value/button state@13,
/// axis value@16, ball xrel@16/yrel@18. Controller-оси триггеров SWAP-яются
/// (TriggerLeft<->TriggerRight, как в SDLash_EventFilter), INVALID скипается.
pub fn decode_sdl_joystick_event(raw: &[u8; 56]) -> Option<JoystickEvent> {
    decode_sdl_event(raw).map(|(ev, _is_controller)| ev)
}

fn decode_sdl_event(raw: &[u8; 56]) -> Option<(JoystickEvent, bool)> {
    unsafe fn read<T: Copy>(raw: &[u8; 56], off: usize) -> T {
        std::ptr::read_unaligned(raw.as_ptr().add(off) as *const T)
    }
    let ty: u32 = unsafe { read(raw, 0) };
    let which: i32 = unsafe { read(raw, 8) };
    Some(match ty {
        SDL_JOYAXISMOTION => (
            JoystickEvent::Axis {
                id: which,
                axis: unsafe { read(raw, 12) },
                value: unsafe { read(raw, 16) },
            },
            false,
        ),
        SDL_JOYBALLMOTION => (
            JoystickEvent::Ball {
                id: which,
                ball: unsafe { read(raw, 12) },
                xrel: unsafe { read(raw, 16) },
                yrel: unsafe { read(raw, 18) },
            },
            false,
        ),
        SDL_JOYHATMOTION => (
            JoystickEvent::Hat {
                id: which,
                hat: unsafe { read(raw, 12) },
                value: unsafe { read(raw, 13) },
            },
            false,
        ),
        SDL_JOYBUTTONDOWN | SDL_JOYBUTTONUP => (
            JoystickEvent::Button {
                id: which,
                button: unsafe { read(raw, 12) },
                down: ty == SDL_JOYBUTTONDOWN,
            },
            false,
        ),
        SDL_JOYDEVICEADDED => (JoystickEvent::Added { id: which }, false),
        SDL_JOYDEVICEREMOVED => (JoystickEvent::Removed { id: which }, false),
        SDL_CONTROLLERAXISMOTION => {
            let axis: u8 = unsafe { read(raw, 12) };
            if axis == SDL_CONTROLLER_AXIS_INVALID {
                return None;
            }
            // SDLash_EventFilter: swap триггеров под дефолтный joyaxesmap.
            let axis = match axis {
                SDL_CONTROLLER_AXIS_TRIGGERLEFT => SDL_CONTROLLER_AXIS_TRIGGERRIGHT,
                SDL_CONTROLLER_AXIS_TRIGGERRIGHT => SDL_CONTROLLER_AXIS_TRIGGERLEFT,
                a => a,
            };
            (
                JoystickEvent::Axis {
                    id: which,
                    axis,
                    value: unsafe { read(raw, 16) },
                },
                true,
            )
        }
        SDL_CONTROLLERBUTTONDOWN | SDL_CONTROLLERBUTTONUP => (
            JoystickEvent::ControllerButton {
                id: which,
                button: unsafe { read(raw, 12) },
                down: ty == SDL_CONTROLLERBUTTONDOWN,
            },
            true,
        ),
        SDL_CONTROLLERDEVICEADDED => (JoystickEvent::Added { id: which }, true),
        SDL_CONTROLLERDEVICEREMOVED => (JoystickEvent::Removed { id: which }, true),
        _ => return None,
    })
}

mod sdl2_ffi {
    use std::ffi::{CStr, CString};
    use std::os::raw::{c_char, c_int, c_void};

    #[link(name = "SDL2")]
    extern "C" {
        fn SDL_PollEvent(event: *mut u8) -> c_int;
        fn SDL_WasInit(flags: u32) -> u32;
        fn SDL_InitSubSystem(flags: u32) -> c_int;
        fn SDL_GetError() -> *const c_char;
        fn SDL_NumJoysticks() -> c_int;
        fn SDL_JoystickOpen(index: c_int) -> *mut c_void;
        fn SDL_JoystickClose(joystick: *mut c_void);
        fn SDL_JoystickName(joystick: *mut c_void) -> *const c_char;
        fn SDL_JoystickNameForIndex(index: c_int) -> *const c_char;
        fn SDL_JoystickNumAxes(joystick: *mut c_void) -> c_int;
        fn SDL_JoystickNumHats(joystick: *mut c_void) -> c_int;
        fn SDL_JoystickNumButtons(joystick: *mut c_void) -> c_int;
        fn SDL_JoystickNumBalls(joystick: *mut c_void) -> c_int;
        fn SDL_JoystickEventState(state: c_int) -> c_int;
        fn SDL_IsGameController(index: c_int) -> c_int;
        fn SDL_GameControllerNameForIndex(index: c_int) -> *const c_char;
        fn SDL_GameControllerOpen(index: c_int) -> *mut c_void;
        fn SDL_GameControllerClose(controller: *mut c_void);
        fn SDL_GameControllerName(controller: *mut c_void) -> *const c_char;
        fn SDL_GameControllerGetVendor(controller: *mut c_void) -> u16;
        fn SDL_GameControllerGetProduct(controller: *mut c_void) -> u16;
        fn SDL_GameControllerGetProductVersion(controller: *mut c_void) -> u16;
        fn SDL_GameControllerGetAxis(controller: *mut c_void, axis: c_int) -> i16;
        fn SDL_GameControllerGetButton(controller: *mut c_void, button: c_int) -> u8;
        fn SDL_GameControllerEventState(state: c_int) -> c_int;
        // SDL_GameControllerAddMappingsFromFile в хидерах - макрос на RW-вариант,
        // экспортированного символа нет (как отмечено в W3-B076).
        fn SDL_RWFromFile(file: *const c_char, mode: *const c_char) -> *mut c_void;
        fn SDL_GameControllerAddMappingsFromRW(rw: *mut c_void, freerw: c_int) -> c_int;
        fn SDL_StartTextInput();
        fn SDL_StopTextInput();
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

    pub(super) fn was_init(flags: u32) -> u32 {
        unsafe { SDL_WasInit(flags) }
    }
    pub(super) fn init_subsystem(flags: u32) -> c_int {
        unsafe { SDL_InitSubSystem(flags) }
    }
    pub(super) fn get_error() -> String {
        unsafe { to_string(SDL_GetError()) }
    }
    pub(super) fn num_joysticks() -> i32 {
        unsafe { SDL_NumJoysticks() }
    }
    pub(super) fn joystick_open(index: i32) -> usize {
        unsafe { SDL_JoystickOpen(index) as usize }
    }
    pub(super) fn joystick_close(joy: usize) {
        if joy != 0 {
            unsafe { SDL_JoystickClose(handle(joy)) }
        }
    }
    pub(super) fn joystick_name(joy: usize) -> String {
        if joy == 0 { String::new() } else { unsafe { to_string(SDL_JoystickName(handle(joy))) } }
    }
    pub(super) fn joystick_name_for_index(index: i32) -> String {
        unsafe { to_string(SDL_JoystickNameForIndex(index)) }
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
    pub(super) fn joystick_event_state(state: i32) {
        unsafe { SDL_JoystickEventState(state); }
    }
    pub(super) fn is_game_controller(index: i32) -> bool {
        unsafe { SDL_IsGameController(index) != 0 }
    }
    pub(super) fn game_controller_name_for_index(index: i32) -> String {
        unsafe { to_string(SDL_GameControllerNameForIndex(index)) }
    }
    pub(super) fn game_controller_open(index: i32) -> usize {
        unsafe { SDL_GameControllerOpen(index) as usize }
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
    pub(super) fn game_controller_get_axis(controller: usize, axis: i32) -> i16 {
        if controller == 0 { 0 } else { unsafe { SDL_GameControllerGetAxis(handle(controller), axis) } }
    }
    pub(super) fn game_controller_get_button(controller: usize, button: i32) -> u8 {
        if controller == 0 { 0 } else { unsafe { SDL_GameControllerGetButton(handle(controller), button) } }
    }
    pub(super) fn game_controller_event_state(state: i32) {
        unsafe { SDL_GameControllerEventState(state); }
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
    pub(super) fn start_text_input() {
        unsafe { SDL_StartTextInput() }
    }
    pub(super) fn stop_text_input() {
        unsafe { SDL_StopTextInput() }
    }
    /// Один вызов SDL_PollEvent: None = очередь пуста (как цикл в SDLash_PollEvents).
    pub(super) fn poll_one_raw() -> Option<[u8; 56]> {
        let mut raw = [0u8; 56];
        let got = unsafe { SDL_PollEvent(raw.as_mut_ptr()) };
        if got == 0 { None } else { Some(raw) }
    }
}

/// Настоящий SDL2-бэкенд (Linux): GameController-путь по умолчанию
/// (`SDLash_JoyInit_New`), старый joystick-путь - при `old_api` (в C это
/// `-sdl_joy_old_api`). Держит открытые хэндлы (0 = нет), закрывает в Drop.
/// Диагностика инитa (MsgDev D_INFO из events.c) копится в `logs`, ошибка
/// инициализации - в `last_error`.
#[derive(Debug)]
pub struct SdlJoystickBackend {
    joy: usize,
    controller: usize,
    old_api: bool,
    logs: Vec<String>,
    last_error: String,
}

impl Default for SdlJoystickBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl SdlJoystickBackend {
    pub fn new() -> Self {
        SdlJoystickBackend {
            joy: 0,
            controller: 0,
            old_api: false,
            logs: Vec::new(),
            last_error: String::new(),
        }
    }
    pub fn with_old_api(old_api: bool) -> Self {
        let mut s = Self::new();
        s.old_api = old_api;
        s
    }
    pub fn is_old_api(&self) -> bool {
        self.old_api
    }
    pub fn set_old_api(&mut self, old_api: bool) {
        self.old_api = old_api;
    }
    /// Сырой `SDL_Joystick*` (0 = не открыт); только в old_api-режиме.
    pub fn joy_handle(&self) -> usize {
        self.joy
    }
    /// Сырой `SDL_GameController*` (0 = не открыт); только в New-режиме.
    pub fn controller_handle(&self) -> usize {
        self.controller
    }
    pub fn logs(&self) -> &[String] {
        &self.logs
    }
    pub fn take_logs(&mut self) -> Vec<String> {
        std::mem::take(&mut self.logs)
    }
    pub fn last_error(&self) -> &str {
        &self.last_error
    }
    /// Имя открытого устройства (пусто, если не открыто).
    pub fn selected_name(&self) -> String {
        if self.old_api {
            sdl2_ffi::joystick_name(self.joy)
        } else {
            sdl2_ffi::game_controller_name(self.controller)
        }
    }
    /// C: `SDL_GameControllerGetAxis(controller, axis)`; 0 без открытого контроллера.
    pub fn game_controller_get_axis(&self, axis: i32) -> i16 {
        sdl2_ffi::game_controller_get_axis(self.controller, axis)
    }
    /// C: `SDL_GameControllerGetButton(controller, button)`; 0 без контроллера.
    pub fn game_controller_get_button(&self, button: i32) -> u8 {
        sdl2_ffi::game_controller_get_button(self.controller, button)
    }
    fn log(&mut self, msg: String) {
        self.logs.push(msg);
    }
    fn fail(&mut self, msg: String) -> i32 {
        self.last_error = msg.clone();
        self.log(msg);
        0
    }
    /// Закрыть оба хэндла (в C закрывается только свой тип; закрытие обоих -
    /// безопасное расширение на случай смены режима между init).
    pub fn close(&mut self) {
        sdl2_ffi::game_controller_close(self.controller);
        self.controller = 0;
        sdl2_ffi::joystick_close(self.joy);
        self.joy = 0;
    }

    fn init_new(&mut self, numjoy: i32) -> i32 {
        self.log(String::from("Joystick: SDL GameController API"));
        if sdl2_ffi::was_init(SDL_INIT_GAMECONTROLLER) != SDL_INIT_GAMECONTROLLER
            && sdl2_ffi::init_subsystem(SDL_INIT_GAMECONTROLLER) != 0
        {
            let e = sdl2_ffi::get_error();
            return self.fail(format!("Failed to initialize SDL GameController API: {e}"));
        }
        // C: SDL_GameControllerAddMappingsFromFile("controllermappings.txt"), результат игнор.
        let _ = sdl2_ffi::game_controller_add_mappings_from_file("controllermappings.txt");

        let temp = sdl2_ffi::num_joysticks();
        let mut num = 0;
        for i in 0..temp {
            if sdl2_ffi::is_game_controller(i) {
                num += 1;
            }
        }
        if num == 0 {
            self.log(String::from("No joystick found."));
            return 0;
        }
        self.log(format!("{num} joysticks found:"));
        // C печатает i < num (число контроллеров), а не temp - сохранено как есть.
        for i in 0..num {
            self.log(format!("{i}\t: {}", sdl2_ffi::game_controller_name_for_index(i)));
        }
        self.log(String::from("Pass +set joy_index N to command line, where N is number, to select active joystick"));

        let controller = sdl2_ffi::game_controller_open(numjoy);
        if controller == 0 {
            let e = sdl2_ffi::get_error();
            return self.fail(format!("Failed to select joystick: {e}"));
        }
        self.controller = controller;
        self.log(format!(
            "Selected joystick: {} ({}:{}:{})",
            sdl2_ffi::game_controller_name(controller),
            sdl2_ffi::game_controller_get_vendor(controller),
            sdl2_ffi::game_controller_get_product(controller),
            sdl2_ffi::game_controller_get_product_version(controller)
        ));
        sdl2_ffi::game_controller_event_state(SDL_ENABLE);
        sdl2_ffi::joystick_event_state(SDL_DISABLE);
        self.last_error.clear();
        num
    }

    fn init_old(&mut self, numjoy: i32) -> i32 {
        self.log(String::from("Joystick: SDL"));
        if sdl2_ffi::was_init(SDL_INIT_JOYSTICK) != SDL_INIT_JOYSTICK
            && sdl2_ffi::init_subsystem(SDL_INIT_JOYSTICK) != 0
        {
            let e = sdl2_ffi::get_error();
            return self.fail(format!("Failed to initialize SDL Joysitck: {e}"));
        }
        let num = sdl2_ffi::num_joysticks();
        if num == 0 {
            self.log(String::from("No joystick found."));
            return 0;
        }
        self.log(format!("{num} joysticks found:"));
        for i in 0..num {
            self.log(format!("{i}\t: {}", sdl2_ffi::joystick_name_for_index(i)));
        }
        self.log(String::from("Pass +set joy_index N to command line, where N is number, to select active joystick"));

        let joy = sdl2_ffi::joystick_open(numjoy);
        if joy == 0 {
            let e = sdl2_ffi::get_error();
            return self.fail(format!("Failed to select joystick: {e}"));
        }
        self.joy = joy;
        self.log(format!(
            "Selected joystick: {}\n\tAxes: {}\n\tHats: {}\n\tButtons: {}\n\tBalls: {}",
            sdl2_ffi::joystick_name(joy),
            sdl2_ffi::joystick_num_axes(joy),
            sdl2_ffi::joystick_num_hats(joy),
            sdl2_ffi::joystick_num_buttons(joy),
            sdl2_ffi::joystick_num_balls(joy)
        ));
        sdl2_ffi::game_controller_event_state(SDL_DISABLE);
        sdl2_ffi::joystick_event_state(SDL_ENABLE);
        self.last_error.clear();
        num
    }
}

impl Drop for SdlJoystickBackend {
    fn drop(&mut self) {
        self.close();
    }
}

impl JoystickBackend for SdlJoystickBackend {
    fn init(&mut self, index: i32) -> i32 {
        self.close();
        if self.old_api {
            self.init_old(index)
        } else {
            self.init_new(index)
        }
    }
    /// Дренирует очередь SDL_PollEvent до пустой (как SDLash_PollEvents:
    /// цикл while(SDL_PollEvent)), декодирует joy/controller события и
    /// фильтрует по режиму, выставленному в init через SDL_*EventState:
    /// New-режим оставляет только controller, Old - только joystick.
    /// Не-джойстик события выбрасываются - владелец SDL-цикла в движке
    /// один (SDLash_PollEvents), этот бэкенд и есть тот цикл для джойстика.
    fn poll_events(&mut self) -> Vec<JoystickEvent> {
        let mut out = Vec::new();
        while let Some(raw) = sdl2_ffi::poll_one_raw() {
            if let Some((ev, is_controller)) = decode_sdl_event(&raw) {
                let keep = if self.old_api { !is_controller } else { is_controller };
                if keep {
                    out.push(ev);
                }
            }
        }
        out
    }
}

fn global_sdl_backend() -> &'static std::sync::Mutex<SdlJoystickBackend> {
    static GLOBAL: std::sync::OnceLock<std::sync::Mutex<SdlJoystickBackend>> =
        std::sync::OnceLock::new();
    GLOBAL.get_or_init(|| std::sync::Mutex::new(SdlJoystickBackend::new()))
}

/// DEDUP(platform/sdl/events.h:24): `int SDLash_JoyInit(int numjoy)`.
/// Реализация - [`SdlJoystickBackend`] на глобальном статике (в C это
/// статики `joy`/`gamecontroller` в events.c). Дефолт C без флага -
/// GameController-путь; выбор старого API в C делается
/// `Sys_CheckParm("-sdl_joy_old_api")` - здесь это [`sdlash_joy_init_mode`].
pub fn sdlash_joy_init(numjoy: i32) -> i32 {
    sdlash_joy_init_mode(numjoy, false)
}

/// [`sdlash_joy_init`] с явным выбором пути: `old_api=true` = SDLash_JoyInit_Old.
pub fn sdlash_joy_init_mode(numjoy: i32, old_api: bool) -> i32 {
    let mut backend = global_sdl_backend()
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    backend.set_old_api(old_api);
    backend.init(numjoy)
}

/// Очередной бэкенд в стиле W2-B030 `QueuedPlatformInput`: вызывающий
/// кормит очередь [`JoystickEvent`]ами (или тестами, или своим SDL-циклом),
/// `poll_events` отдаёт её целиком и очищает. `init` возвращает заданное
/// `found` (как `joy_found`) и запоминает индекс в `init_calls`.
/// События дальше ест та же логика осей/deadzone в [`JoyState`].
#[derive(Debug, Clone, PartialEq, Default)]
pub struct QueuedJoystickBackend {
    found: i32,
    queue: std::collections::VecDeque<JoystickEvent>,
    pub init_calls: Vec<i32>,
}

impl QueuedJoystickBackend {
    pub fn new(found: i32) -> Self {
        QueuedJoystickBackend {
            found,
            queue: std::collections::VecDeque::new(),
            init_calls: Vec::new(),
        }
    }
    pub fn with_events(
        found: i32,
        events: impl IntoIterator<Item = JoystickEvent>,
    ) -> Self {
        let mut s = Self::new(found);
        s.push_events(events);
        s
    }
    pub fn set_found(&mut self, found: i32) {
        self.found = found;
    }
    pub fn found(&self) -> i32 {
        self.found
    }
    pub fn push_event(&mut self, ev: JoystickEvent) {
        self.queue.push_back(ev);
    }
    pub fn push_events(&mut self, events: impl IntoIterator<Item = JoystickEvent>) {
        self.queue.extend(events);
    }
    /// Непотреблённых событий в очереди.
    pub fn pending(&self) -> usize {
        self.queue.len()
    }
}

impl JoystickBackend for QueuedJoystickBackend {
    fn init(&mut self, index: i32) -> i32 {
        self.init_calls.push(index);
        self.found
    }
    fn poll_events(&mut self) -> Vec<JoystickEvent> {
        self.queue.drain(..).collect()
    }
}

// === JoyState: глобалы joyinput.c ===========================================
#[derive(Debug, Clone, PartialEq)]
pub struct JoyState {
    pub config: JoyConfig,
    /// `joyaxis[MAX_AXES]`.
    pub axes: [JoyAxis; MAX_AXES],
    /// `joyaxesmap[]`: hardware axis id -> engine axis.
    pub axes_map: [EngineAxis; MAX_AXES],
    /// `initialized` (static bool в .c).
    pub initialized: bool,
    /// `forcedisable` (static bool в .c, ставится от `-nojoy`).
    pub force_disable: bool,
    /// DEDUP(client): снимок `CL_IsInMenu()` - хост обновляет каждый кадр.
    pub in_menu: bool,
    /// DEDUP(client): снимок `CL_IsInConsole()`.
    pub in_console: bool,
    /// Накопленные MsgDev-сообщения (хост может забрать через take_logs).
    pub logs: Vec<JoyLogMessage>,
}

impl Default for JoyState {
    fn default() -> Self {
        JoyState::new()
    }
}

impl JoyState {
    pub fn new() -> JoyState {
        JoyState {
            config: JoyConfig::default(),
            axes: [JoyAxis::default(); MAX_AXES],
            axes_map: DEFAULT_AXES_MAP,
            initialized: false,
            force_disable: false,
            in_menu: false,
            in_console: false,
            logs: Vec::new(),
        }
    }

    /// Joy_IsActive: `!forcedisable && initialized`.
    pub fn is_active(&self) -> bool {
        !self.force_disable && self.initialized
    }

    pub fn take_logs(&mut self) -> Vec<JoyLogMessage> {
        std::mem::take(&mut self.logs)
    }
    fn log_error(&mut self, message: String) {
        self.logs.push(JoyLogMessage {
            level: JoyLogLevel::Error,
            message,
        });
    }
    fn log_info(&mut self, message: String) {
        self.logs.push(JoyLogMessage {
            level: JoyLogLevel::Info,
            message,
        });
    }

    pub fn axis_state(&self, axis: EngineAxis) -> Option<&JoyAxis> {
        self.axes.get(axis.index())
    }
    pub fn axis_state_mut(&mut self, axis: EngineAxis) -> Option<&mut JoyAxis> {
        self.axes.get_mut(axis.index())
    }

    /// Joy_HatMotionEvent: DPad -> стрелки. Параметр `hat` в C не используется
    /// (используется только `value`-маска), биты проверяются по таблице.
    pub fn hat_motion_event<K: KeySink>(
        &mut self,
        _id: i32,
        _hat: u8,
        value: u8,
        keys: &mut K,
    ) {
        const KEYS: [(u8, i32); 4] = [
            (JOY_HAT_UP, K_UPARROW),
            (JOY_HAT_DOWN, K_DOWNARROW),
            (JOY_HAT_LEFT, K_LEFTARROW),
            (JOY_HAT_RIGHT, K_RIGHTARROW),
        ];
        if !self.initialized {
            return;
        }
        for (mask, key) in KEYS {
            if value & mask != 0 {
                if !keys.key_is_down(key) {
                    keys.key_event(key, true);
                }
            } else if keys.key_is_down(key) {
                keys.key_event(key, false);
            }
        }
    }

    /// Joy_GetHatValueForAxis. ВНИМАНИЕ (баг оригинала сохранён): для JOY_AXIS_FWD
    /// порог берётся из `joy_side_key_threshold`, а НЕ `joy_forward_key_threshold`
    /// (joyinput.c:191). Для прочих осей C делает ASSERT(false) и возвращает 0;
    /// здесь просто 0.
    pub fn get_hat_value_for_axis(&self, axis: EngineAxis) -> u8 {
        let (threshold, negative, positive) = match axis {
            EngineAxis::Side => (
                self.config.side_key_threshold,
                JOY_HAT_LEFT,
                JOY_HAT_RIGHT,
            ),
            EngineAxis::Fwd => (
                self.config.side_key_threshold, // BUG(оригинала): должен быть forward_key_threshold
                JOY_HAT_UP,
                JOY_HAT_DOWN,
            ),
            _ => return 0,
        };
        let state = match self.axis_state(axis) {
            Some(s) => *s,
            None => return 0,
        };
        hat_value_for(state.val, state.prevval, threshold, negative, positive)
    }

    /// Joy_ProcessTrigger. Не-триггерная ось: C логирует ошибку и продолжает с
    /// button=0/threshold=0 (а для JOY_AXIS_NULL пишет за границей joyaxis[]) -
    /// в Rust это log + return (безопасное расхождение, см. SUMMARY.md).
    pub fn process_trigger<K: KeySink>(&mut self, axis: EngineAxis, value: i16, keys: &mut K) {
        let (trig_button, trig_threshold) = match self.config.trigger_for(axis) {
            Some(x) => x,
            None => {
                self.log_error(format!(
                    "Joy_ProcessTrigger: invalid axis = {}",
                    axis.index()
                ));
                return;
            }
        };
        let idx = axis.index();
        self.axes[idx].prevval = self.axes[idx].val;
        self.axes[idx].val = value;
        let (val, prevval) = (self.axes[idx].val, self.axes[idx].prevval);
        if axis_crossed_above(val, prevval, trig_threshold) {
            // ignore random press
            keys.key_event(trig_button, true);
        } else if axis_crossed_below(val, prevval, trig_threshold) {
            // we're unpressing (inverted)
            keys.key_event(trig_button, false);
        }
    }

    /// Joy_ProcessStick: deadzone, обновление prev/val, и в меню/консоли -
    /// симуляция hat-движения от side/fwd осей (Joy_GetHatValueForAxis по обеим).
    pub fn process_stick<K: KeySink>(&mut self, axis: EngineAxis, value: i16, keys: &mut K) {
        let deadzone = match self.config.deadzone_for(axis) {
            Some(d) => d,
            None => {
                self.log_error(format!("Joy_ProcessStick: invalid axis = {}", axis.index()));
                return;
            }
        };
        let value = apply_deadzone(value, deadzone);
        let idx = axis.index();
        self.axes[idx].prevval = self.axes[idx].val;
        self.axes[idx].val = value;

        if matches!(axis, EngineAxis::Side | EngineAxis::Fwd)
            && (self.in_menu || self.in_console)
        {
            let mut val: u8 = 0;
            val |= self.get_hat_value_for_axis(EngineAxis::Side);
            val |= self.get_hat_value_for_axis(EngineAxis::Fwd);
            self.hat_motion_event(JOY_SIMULATED_HAT_ID, 0, val, keys);
        }
    }

    /// Joy_AxisMotionEvent: маппинг hardware axis -> engine axis -> dispatch.
    /// То же значение, что уже лежит в joyaxis[engine], игнорируется (поэтому
    /// сравнение - с уже применённым deadzone значением, как в C).
    pub fn axis_motion_event<K: KeySink>(
        &mut self,
        _id: i32,
        axis: u8,
        value: i16,
        keys: &mut K,
    ) {
        if !self.initialized {
            return;
        }
        if (axis as usize) >= MAX_AXES {
            self.log_info(String::from("Only 6 axes is supported\n"));
            return;
        }
        let engine_axis = self.axes_map[axis as usize];
        if engine_axis == EngineAxis::Null {
            return;
        }
        if value == self.axes[engine_axis.index()].val {
            return; // it is not an update
        }
        if engine_axis.is_trigger() {
            self.process_trigger(engine_axis, value, keys);
        } else {
            self.process_stick(engine_axis, value, keys);
        }
    }

    /// Joy_BallMotionEvent: UNDONE в оригинале (пустое тело, даже проверка
    /// initialized закомментирована). Сохранено как no-op.
    pub fn ball_motion_event(&mut self, _id: i32, _ball: u8, _xrel: i16, _yrel: i16) {}

    /// Joy_ButtonEvent: button + K_AUX1, с конвертацией button > 32.
    pub fn button_event<K: KeySink>(
        &mut self,
        _id: i32,
        button: u8,
        down: bool,
        keys: &mut K,
    ) {
        if !self.initialized {
            return;
        }
        let (key, converted) = convert_joy_button(button);
        if converted {
            self.log_info(format!(
                "Only 32 joybuttons is supported, converting {} button ID to {}\n",
                button,
                keys.key_num_to_string(key)
            ));
        }
        keys.key_event(key, down);
    }

    /// Joy_AddEvent: `initialized = true; joy_found += 1.0` (если не forcedisable).
    pub fn add_event(&mut self, _id: i32) {
        if self.force_disable {
            return;
        }
        self.initialized = true;
        self.config.found += 1.0;
    }

    /// Joy_RemoveEvent: `joy_found -= 1.0`, только если initialized, не
    /// forcedisable и `joy_found->integer != 0`. initialized НЕ сбрасывается.
    pub fn remove_event(&mut self, _id: i32) {
        if !self.force_disable && self.initialized && self.config.found_integer() != 0 {
            self.config.found -= 1.0;
        }
    }

    /// Перепарсинг joy_axis_binding (часть Joy_FinalizeMove при `modified`).
    /// Возвращает true, если был применён новый биндинг.
    pub fn refresh_axis_binding_if_modified(&mut self) -> bool {
        if !self.config.axis_binding_modified {
            return false;
        }
        self.axes_map = parse_axis_binding(&self.config.axis_binding);
        self.config.axis_binding_modified = false;
        true
    }

    /// Joy_FinalizeMove: накопление движения от осей.
    /// `*fw -= joy_forward * fwd/SHRT_MAX`, `*side += joy_side * side/SHRT_MAX`,
    /// pitch/yaw умножаются на frametime; знаки look-осей зависят от ветки
    /// XASH_SDL (поле `config.sdl_look_inverted`).
    pub fn finalize_move(&mut self, delta: &mut MoveDelta, realframetime: f32) {
        if !self.initialized || self.config.enable == 0 {
            return;
        }
        self.refresh_axis_binding_if_modified();

        let f = &self.config;
        delta.fw -= f.forward
            * (self.axes[EngineAxis::Fwd.index()].val as f32)
            / (SHRT_MAX as f32); // must be from -1.0 to 1.0
        delta.side += f.side
            * (self.axes[EngineAxis::Side.index()].val as f32)
            / (SHRT_MAX as f32);
        if f.sdl_look_inverted {
            // HACKHACK: SDL have inverted look axis.
            delta.dpitch -= f.pitch
                * (self.axes[EngineAxis::Pitch.index()].val as f32)
                / (SHRT_MAX as f32)
                * realframetime;
            delta.dyaw += f.yaw
                * (self.axes[EngineAxis::Yaw.index()].val as f32)
                / (SHRT_MAX as f32)
                * realframetime;
        } else {
            delta.dpitch += f.pitch
                * (self.axes[EngineAxis::Pitch.index()].val as f32)
                / (SHRT_MAX as f32)
                * realframetime;
            delta.dyaw -= f.yaw
                * (self.axes[EngineAxis::Yaw.index()].val as f32)
                / (SHRT_MAX as f32)
                * realframetime;
        }
    }

    /// Joy_Init (часть после создания cvars): `-nojoy` -> forcedisable + return;
    /// иначе joy_found = backend.init(joy_index), initialized = found > 0.
    /// DEDUP(cmdline): `Sys_CheckParm("-nojoy")` передаётся параметром `nojoy`.
    pub fn init_with_backend<B: JoystickBackend>(&mut self, backend: &mut B, nojoy: bool) {
        if nojoy {
            self.force_disable = true;
            return;
        }
        let found = backend.init(self.config.index);
        self.config.found = found as f32;
        self.initialized = found > 0;
    }

    /// Тот же Joy_Init без бэкенда (Android-ветка в C: инициализация после
    /// первого Joy_AddEvent; здесь found задаётся напрямую).
    pub fn init_from_found_count(&mut self, found_count: i32, nojoy: bool) {
        if nojoy {
            self.force_disable = true;
            return;
        }
        self.config.found = found_count as f32;
        self.initialized = found_count > 0;
    }

    /// Joy_Shutdown: joy_found = 0, initialized = false.
    pub fn shutdown(&mut self) {
        self.config.found = 0.0;
        self.initialized = false;
    }

    /// Один poll-кадр бэкенда -> диспетч в Joy_*Event. Возвращает число событий.
    pub fn poll_and_dispatch<B: JoystickBackend, K: KeySink>(
        &mut self,
        backend: &mut B,
        keys: &mut K,
    ) -> usize {
        let events = backend.poll_events();
        let n = events.len();
        for event in events {
            match event {
                JoystickEvent::Axis { id, axis, value } => {
                    self.axis_motion_event(id, axis, value, keys)
                }
                JoystickEvent::Button { id, button, down } => {
                    self.button_event(id, button, down, keys)
                }
                JoystickEvent::ControllerButton { button, down, .. } => {
                    // events.c: мимо Joy_ButtonEvent, прямо Key_Event по таблице,
                    // только при Joy_IsActive().
                    if self.is_active() {
                        if let Some(key) = controller_button_to_engine(button) {
                            keys.key_event(key, down);
                        }
                    }
                }
                JoystickEvent::Hat { id, hat, value } => {
                    self.hat_motion_event(id, hat, value, keys)
                }
                JoystickEvent::Ball {
                    id,
                    ball,
                    xrel,
                    yrel,
                } => self.ball_motion_event(id, ball, xrel, yrel),
                JoystickEvent::Added { id } => self.add_event(id),
                JoystickEvent::Removed { id } => self.remove_event(id),
            }
        }
        n
    }
}

// === Прочее из joyinput.h/.c вне joyinput.c (REALIZATION) ===================
// В C Joy_EnableTextInput/Joy_DrawOnScreenKeyboard объявлены в joyinput.h, но
// тел в joyinput.c НЕТ: вызовы в keys.c/cl_view.c стоят под `#if 0`, а живая
// ветка Key_EnableTextInput идёт в SDLash_EnableTextInput (events.c:206).
// IN_TouchDrawText/Character объявлены в joyinput.c:70-71, определений и
// вызовов в дереве нет вовсе. Ниже - конкретные тела под эти факты.

use std::sync::atomic::{AtomicBool, Ordering};

/// Локальный аналог `host.textmode` из SDLash_EnableTextInput.
static JOY_TEXTMODE: AtomicBool = AtomicBool::new(false);

/// Решение SDLash_EnableTextInput как чистая функция:
/// (Some(true)=StartTextInput / Some(false)=StopTextInput / None=ничего, новый textmode).
/// force-ветка в C textmode НЕ трогает - сохранено.
fn text_input_decision(enable: bool, force: bool, textmode: bool) -> (Option<bool>, bool) {
    if force {
        (Some(enable), textmode)
    } else if enable {
        (if textmode { None } else { Some(true) }, true)
    } else {
        (Some(false), false)
    }
}

/// Joy_EnableTextInput (joyinput.h:37): SDL-реализация из
/// `SDLash_EnableTextInput` (platform/sdl/events.c:206) - то, что реально
/// вызывает Key_EnableTextInput на INPUT_SDL. force=true: просто
/// Start/Stop; иначе Start только если textmode ещё не стоял, Stop всегда.
pub fn joy_enable_text_input(enable: bool, force: bool) {
    let (action, new_mode) =
        text_input_decision(enable, force, JOY_TEXTMODE.load(Ordering::SeqCst));
    match action {
        Some(true) => sdl2_ffi::start_text_input(),
        Some(false) => sdl2_ffi::stop_text_input(),
        None => {}
    }
    JOY_TEXTMODE.store(new_mode, Ordering::SeqCst);
}

/// Текущий локальный textmode (аналог чтения host.textmode снаружи).
pub fn joy_text_mode() -> bool {
    JOY_TEXTMODE.load(Ordering::SeqCst)
}

/// Joy_DrawOnScreenKeyboard (joyinput.h:39). В C тела нет, единственный
/// вызов (cl_view.c) под `#if 0`: на Linux/SDL десктоп экранная клавиатура
/// рисуется не joyinput, а SDL IME вне этого крейта. Пустое тело -
/// точный аналог отключённого вызова (ничего не рисуем, не падаем).
pub fn joy_draw_on_screen_keyboard() {}

/// DEDUP(touch): объявлена в joyinput.c:70, определения в дереве нет
/// (touch-рендера в этом крейте нет). Конкретное тело: ничего не рисует,
/// возвращает 0.0 (нулевая высота/продвижение) вместо паники.
pub fn in_touch_draw_text(
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    s: &str,
    color: &mut Byte,
    size: f32,
) -> f32 {
    let _ = (x1, y1, x2, y2, s, color, size);
    0.0
}

/// DEDUP(touch): объявлена в joyinput.c:71, определения в дереве нет.
/// Конкретное тело: ничего не рисует, возвращает 0.0 (см. выше).
pub fn in_touch_draw_character(x: f32, y: f32, number: i32, size: f32) -> f32 {
    let _ = (x, y, number, size);
    0.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[derive(Default)]
    struct MockKeys {
        down: BTreeSet<i32>,
        events: Vec<(i32, bool)>,
    }
    impl KeySink for MockKeys {
        fn key_event(&mut self, key: i32, down: bool) {
            self.events.push((key, down));
            if down {
                self.down.insert(key);
            } else {
                self.down.remove(&key);
            }
        }
        fn key_is_down(&self, key: i32) -> bool {
            self.down.contains(&key)
        }
    }

    struct MockBackend {
        found: i32,
        events: Vec<JoystickEvent>,
        init_calls: Vec<i32>,
    }
    impl MockBackend {
        fn new(found: i32, events: Vec<JoystickEvent>) -> MockBackend {
            MockBackend {
                found,
                events,
                init_calls: Vec::new(),
            }
        }
    }
    impl JoystickBackend for MockBackend {
        fn init(&mut self, index: i32) -> i32 {
            self.init_calls.push(index);
            self.found
        }
        fn poll_events(&mut self) -> Vec<JoystickEvent> {
            std::mem::take(&mut self.events)
        }
    }

    fn initialized_state() -> JoyState {
        let mut s = JoyState::new();
        s.initialized = true;
        s
    }
    fn near(a: f32, b: f32) {
        assert!((a - b).abs() < 1e-4, "{a} != {b}");
    }

    #[test]
    fn config_defaults_match_joy_init() {
        let c = JoyConfig::default();
        assert_eq!(c.pitch, 100.0);
        assert_eq!(c.yaw, 100.0);
        assert_eq!(c.side, 1.0);
        assert_eq!(c.forward, 1.0);
        assert_eq!(c.lt_threshold, -16384);
        assert_eq!(c.rt_threshold, -16384);
        assert_eq!(c.side_key_threshold, 24576);
        assert_eq!(c.forward_key_threshold, 24576);
        assert_eq!(c.side_deadzone, 0);
        assert_eq!(c.forward_deadzone, 0);
        assert_eq!(c.pitch_deadzone, 0);
        assert_eq!(c.yaw_deadzone, 0);
        assert_eq!(c.axis_binding, "sfpyrl");
        assert!(!c.axis_binding_modified);
        assert_eq!(c.found_integer(), 0);
        assert_eq!(c.index, 0);
        assert_eq!(c.enable, 1);
        assert!(c.sdl_look_inverted); // SDL-ветка по умолчанию
    }

    #[test]
    fn default_axes_map_and_enum_indices() {
        let s = JoyState::new();
        assert_eq!(s.axes_map, DEFAULT_AXES_MAP);
        assert_eq!(JOY_AXIS_SIDE.index(), 0);
        assert_eq!(JOY_AXIS_RT.index(), 4);
        assert_eq!(JOY_AXIS_NULL.index(), 6);
        assert!(JOY_AXIS_RT.is_trigger() && JOY_AXIS_LT.is_trigger());
        assert!(JOY_AXIS_SIDE.is_stick() && !JOY_AXIS_NULL.is_stick());
        assert_eq!(EngineAxis::from_raw(5), Some(EngineAxis::Lt));
        assert_eq!(EngineAxis::from_raw(6), Some(EngineAxis::Null));
        assert_eq!(EngineAxis::from_raw(7), None);
        assert_eq!(EngineAxis::from_raw(-1), None);
        assert_eq!(
            JOY_HAT_RIGHTUP,
            JOY_HAT_RIGHT | JOY_HAT_UP
        );
        assert_eq!(JOY_HAT_CENTERED, 0);
    }

    #[test]
    fn deadzone_is_strict_and_applied_in_process_stick() {
        assert_eq!(apply_deadzone(500, 1000), 0);
        assert_eq!(apply_deadzone(-500, 1000), 0);
        assert_eq!(apply_deadzone(1000, 1000), 1000); // граница не обнуляется
        assert_eq!(apply_deadzone(-1000, 1000), -1000);
        assert_eq!(apply_deadzone(1001, 1000), 1001);

        let mut s = initialized_state();
        s.config.side_deadzone = 1000;
        let mut keys = MockKeys::default();
        s.process_stick(EngineAxis::Side, 999, &mut keys);
        assert_eq!(s.axes[0].val, 0);
        s.process_stick(EngineAxis::Side, 1500, &mut keys);
        assert_eq!((s.axes[0].prevval, s.axes[0].val), (0, 1500));
    }

    #[test]
    fn trigger_press_release_edges_with_default_threshold() {
        let mut s = initialized_state();
        let mut keys = MockKeys::default();
        // Отдых триггера -32768.., порог -16384: первый уход вниз даёт release.
        s.process_trigger(EngineAxis::Rt, -20000, &mut keys);
        s.process_trigger(EngineAxis::Rt, 0, &mut keys); // press K_JOY2
        s.process_trigger(EngineAxis::Rt, 0, &mut keys); // без события
        s.process_trigger(EngineAxis::Rt, -20000, &mut keys); // release
        assert_eq!(
            keys.events,
            vec![(K_JOY2, false), (K_JOY2, true), (K_JOY2, false)]
        );
        // LT -> K_JOY1, свой порог
        s.config.lt_threshold = 10000;
        keys.events.clear();
        s.process_trigger(EngineAxis::Lt, 10000, &mut keys); // == thr: ничего
        s.process_trigger(EngineAxis::Lt, 10001, &mut keys); // press
        assert_eq!(keys.events, vec![(K_JOY1, true)]);
    }

    #[test]
    fn hat_value_thresholds_and_fwd_bug() {
        assert!(axis_crossed_above(10001, 10000, 10000));
        assert!(!axis_crossed_above(10000, 0, 10000));
        assert!(axis_crossed_below(-10001, -10000, -10000));

        let mut s = initialized_state();
        s.config.side_key_threshold = 10000;
        s.config.forward_key_threshold = 2000; // не должен влиять на FWD (баг C)
        s.axes[EngineAxis::Side.index()] = JoyAxis {
            val: 15000,
            prevval: 0,
        };
        assert_eq!(s.get_hat_value_for_axis(EngineAxis::Side), JOY_HAT_RIGHT);
        s.axes[EngineAxis::Side.index()] = JoyAxis {
            val: -15000,
            prevval: 0,
        };
        assert_eq!(s.get_hat_value_for_axis(EngineAxis::Side), JOY_HAT_LEFT);
        // FWD uses side_key_threshold (10000), not forward (2000):
        s.axes[EngineAxis::Fwd.index()] = JoyAxis {
            val: 5000,
            prevval: 0,
        };
        assert_eq!(s.get_hat_value_for_axis(EngineAxis::Fwd), 0);
        s.axes[EngineAxis::Fwd.index()] = JoyAxis {
            val: 15000,
            prevval: 0,
        };
        assert_eq!(s.get_hat_value_for_axis(EngineAxis::Fwd), JOY_HAT_DOWN);
        s.axes[EngineAxis::Fwd.index()] = JoyAxis {
            val: -15000,
            prevval: 0,
        };
        assert_eq!(s.get_hat_value_for_axis(EngineAxis::Fwd), JOY_HAT_UP);
        // Прочие оси: 0 (C: ASSERT(false) + return 0)
        assert_eq!(s.get_hat_value_for_axis(EngineAxis::Pitch), 0);
        assert_eq!(s.get_hat_value_for_axis(EngineAxis::Null), 0);
    }

    #[test]
    fn hat_motion_event_presses_and_releases_arrows_once() {
        let mut s = initialized_state();
        let mut keys = MockKeys::default();
        s.hat_motion_event(0, 0, JOY_HAT_UP, &mut keys);
        s.hat_motion_event(0, 0, JOY_HAT_UP, &mut keys); // уже нажата - без дубля
        s.hat_motion_event(0, 0, JOY_HAT_UP | JOY_HAT_LEFT, &mut keys);
        s.hat_motion_event(0, 0, JOY_HAT_CENTERED, &mut keys); // отпустить всё
        assert_eq!(
            keys.events,
            vec![
                (K_UPARROW, true),
                (K_LEFTARROW, true),
                (K_UPARROW, false),
                (K_LEFTARROW, false),
            ]
        );
        // Не initialized - полный игнор
        let mut cold = JoyState::new();
        keys.events.clear();
        cold.hat_motion_event(0, 0, JOY_HAT_UP, &mut keys);
        assert!(keys.events.is_empty());
    }

    #[test]
    fn process_stick_in_menu_simulates_hat() {
        let mut s = initialized_state();
        s.in_menu = true;
        let mut keys = MockKeys::default();
        s.process_stick(EngineAxis::Side, 30000, &mut keys); // > 24576
        assert_eq!(keys.events, vec![(K_RIGHTARROW, true)]);
        s.process_stick(EngineAxis::Side, 0, &mut keys); // hat value 0 -> release
        assert_eq!(
            keys.events,
            vec![(K_RIGHTARROW, true), (K_RIGHTARROW, false)]
        );
        // Вне меню/консоли hat не симулируется
        let mut s2 = initialized_state();
        let mut keys2 = MockKeys::default();
        s2.process_stick(EngineAxis::Side, 30000, &mut keys2);
        assert!(keys2.events.is_empty());
    }

    #[test]
    fn axis_motion_event_gates_and_mapping() {
        let mut keys = MockKeys::default();
        // !initialized - игнор
        let mut cold = JoyState::new();
        cold.axis_motion_event(0, 0, 5000, &mut keys);
        assert_eq!(cold.axes[0].val, 0);

        let mut s = initialized_state();
        s.axis_motion_event(0, 0, 5000, &mut keys); // hw0 -> Side
        assert_eq!((s.axes[0].prevval, s.axes[0].val), (0, 5000));
        s.axis_motion_event(0, 0, 5000, &mut keys); // то же значение - не update
        assert_eq!(s.axes[0].prevval, 0);
        s.axis_motion_event(0, 6, 5000, &mut keys); // >= MAX_AXES
        assert_eq!(s.logs.len(), 1);
        assert_eq!(s.logs[0].level, JoyLogLevel::Info);
        // hw4 -> RT (trigger): -20000 при дефолтном пороге даёт release
        s.axis_motion_event(0, 4, -20000, &mut keys);
        assert_eq!(s.axes[EngineAxis::Rt.index()].val, -20000);
        assert_eq!(keys.events, vec![(K_JOY2, false)]);
    }

    #[test]
    fn button_event_conversion_and_gate() {
        assert_eq!(convert_joy_button(0), (K_AUX1, false));
        assert_eq!(convert_joy_button(32), (K_AUX1 + 32, false));
        assert_eq!(convert_joy_button(40), (K_AUX1 + 8, true));

        let mut s = initialized_state();
        let mut keys = MockKeys::default();
        s.button_event(0, 1, true, &mut keys);
        s.button_event(0, 40, false, &mut keys);
        assert_eq!(keys.events, vec![(K_AUX1 + 1, true), (K_AUX1 + 8, false)]);
        assert_eq!(s.logs.len(), 1); // только конвертированная кнопка (>32)
        assert!(s.logs[0].message.contains("converting 40 button ID to 215"));

        let mut cold = JoyState::new();
        keys.events.clear();
        cold.button_event(0, 1, true, &mut keys);
        assert!(keys.events.is_empty());
    }

    #[test]
    fn finalize_move_scaling_and_sdl_signs() {
        let mut s = initialized_state();
        s.config.forward = 2.0;
        s.config.side = 0.5;
        s.config.pitch = 100.0;
        s.config.yaw = 100.0;
        s.axes[EngineAxis::Fwd.index()].val = SHRT_MAX;
        s.axes[EngineAxis::Side.index()].val = SHRT_MAX;
        s.axes[EngineAxis::Pitch.index()].val = SHRT_MAX;
        s.axes[EngineAxis::Yaw.index()].val = SHRT_MAX;

        // SDL-ветка (дефолт): dpitch -= , dyaw +=
        let mut d = MoveDelta {
            fw: 10.0,
            side: 10.0,
            dpitch: 0.0,
            dyaw: 0.0,
        };
        s.finalize_move(&mut d, 0.1);
        near(d.fw, 8.0); // 10 - 2.0*1.0
        near(d.side, 10.5); // 10 + 0.5*1.0
        near(d.dpitch, -10.0);
        near(d.dyaw, 10.0);

        // Не-SDL ветка: знаки наоборот
        s.config.sdl_look_inverted = false;
        let mut d2 = MoveDelta::default();
        s.finalize_move(&mut d2, 0.1);
        near(d2.dpitch, 10.0);
        near(d2.dyaw, -10.0);

        // joy_enable = 0 или !initialized - без изменений
        s.config.enable = 0;
        let mut d3 = MoveDelta {
            fw: 1.0,
            side: 1.0,
            dpitch: 1.0,
            dyaw: 1.0,
        };
        s.finalize_move(&mut d3, 0.1);
        assert_eq!(
            d3,
            MoveDelta {
                fw: 1.0,
                side: 1.0,
                dpitch: 1.0,
                dyaw: 1.0
            }
        );
    }

    #[test]
    fn axis_binding_reparse_in_finalize() {
        assert_eq!(
            parse_axis_binding("sfpyrl"),
            [
                EngineAxis::Side,
                EngineAxis::Fwd,
                EngineAxis::Pitch,
                EngineAxis::Yaw,
                EngineAxis::Rt,
                EngineAxis::Lt
            ]
        );
        assert_eq!(parse_axis_binding("r")[0], EngineAxis::Rt);
        assert_eq!(parse_axis_binding("r")[1], EngineAxis::Null); // короткая строка
        assert_eq!(parse_axis_binding("xxxxxx")[0], EngineAxis::Null);
        assert_eq!(parse_axis_binding("sfpyrlEXTRA")[5], EngineAxis::Lt); // хвост обрезан

        let mut s = initialized_state();
        s.config.set_axis_binding("fp");
        assert!(s.config.axis_binding_modified);
        let mut d = MoveDelta::default();
        s.finalize_move(&mut d, 0.016);
        assert_eq!(
            s.axes_map,
            [
                EngineAxis::Fwd,
                EngineAxis::Pitch,
                EngineAxis::Null,
                EngineAxis::Null,
                EngineAxis::Null,
                EngineAxis::Null
            ]
        );
        assert!(!s.config.axis_binding_modified);
    }

    #[test]
    fn add_remove_and_active_lifecycle() {
        let mut s = JoyState::new();
        assert!(!s.is_active());
        s.add_event(0);
        assert!(s.is_active());
        near(s.config.found, 1.0);
        s.add_event(0);
        near(s.config.found, 2.0);
        s.remove_event(0);
        near(s.config.found, 1.0);
        assert!(s.initialized); // remove не сбрасывает initialized
        s.remove_event(0);
        s.remove_event(0); // found_integer()==0 - больше не уходим в минус
        near(s.config.found, 0.0);

        s.force_disable = true;
        s.add_event(0); // blocked
        near(s.config.found, 0.0);
        assert!(!s.is_active());
    }

    #[test]
    fn init_with_backend_and_nojoy_and_shutdown() {
        let mut s = JoyState::new();
        let mut b = MockBackend::new(2, Vec::new());
        s.init_with_backend(&mut b, false);
        assert!(s.initialized);
        near(s.config.found, 2.0);
        assert_eq!(b.init_calls, vec![0]);

        let mut s2 = JoyState::new();
        let mut b2 = MockBackend::new(2, Vec::new());
        s2.init_with_backend(&mut b2, true); // -nojoy
        assert!(s2.force_disable);
        assert!(!s2.initialized);
        assert!(b2.init_calls.is_empty()); // backend даже не дёргался

        let mut s3 = JoyState::new();
        s3.init_from_found_count(0, false);
        assert!(!s3.initialized);

        s.shutdown();
        near(s.config.found, 0.0);
        assert!(!s.initialized);
    }

    #[test]
    fn poll_and_dispatch_routes_all_event_kinds() {
        let mut s = initialized_state();
        let mut keys = MockKeys::default();
        let mut b = MockBackend::new(
            1,
            vec![
                JoystickEvent::Axis {
                    id: 0,
                    axis: 0,
                    value: 1234,
                },
                JoystickEvent::Button {
                    id: 0,
                    button: 1,
                    down: true,
                },
                JoystickEvent::Hat {
                    id: 0,
                    hat: 0,
                    value: JOY_HAT_DOWN,
                },
                JoystickEvent::Ball {
                    id: 0,
                    ball: 0,
                    xrel: 5,
                    yrel: -5,
                }, // UNDONE no-op
                JoystickEvent::Added { id: 1 },
            ],
        );
        let n = s.poll_and_dispatch(&mut b, &mut keys);
        assert_eq!(n, 5);
        assert_eq!(s.axes[0].val, 1234);
        assert_eq!(
            keys.events,
            vec![(K_AUX1 + 1, true), (K_DOWNARROW, true)]
        );
        near(s.config.found, 1.0);
        assert_eq!(s.poll_and_dispatch(&mut b, &mut keys), 0); // всё забрано
    }

    #[test]
    fn invalid_axis_logs_and_is_ignored() {
        let mut s = initialized_state();
        let mut keys = MockKeys::default();
        s.process_trigger(EngineAxis::Pitch, 1000, &mut keys);
        s.process_stick(EngineAxis::Lt, 1000, &mut keys);
        s.process_stick(EngineAxis::Null, 1000, &mut keys);
        assert!(keys.events.is_empty());
        assert_eq!(s.logs.len(), 3);
        assert!(s.logs.iter().all(|l| l.level == JoyLogLevel::Error));
        assert!(s.logs[0].message.contains("Joy_ProcessTrigger: invalid axis = 2"));
        assert!(s.logs[1].message.contains("Joy_ProcessStick: invalid axis = 5"));
    }

    // --- REALIZATION-тесты: SDL decode / controller route / queued backend ---

    fn raw_event(ty: u32) -> [u8; 56] {
        let mut b = [0u8; 56];
        b[0..4].copy_from_slice(&ty.to_ne_bytes());
        b
    }
    fn set_i32(b: &mut [u8; 56], off: usize, v: i32) {
        b[off..off + 4].copy_from_slice(&v.to_ne_bytes());
    }
    fn set_i16(b: &mut [u8; 56], off: usize, v: i16) {
        b[off..off + 2].copy_from_slice(&v.to_ne_bytes());
    }

    #[test]
    fn decode_sdl_joystick_events() {
        // JOYAXISMOTION: which@8, axis@12, value@16
        let mut r = raw_event(SDL_JOYAXISMOTION);
        set_i32(&mut r, 8, 2);
        r[12] = 4;
        set_i16(&mut r, 16, -12345);
        assert_eq!(
            decode_sdl_joystick_event(&r),
            Some(JoystickEvent::Axis { id: 2, axis: 4, value: -12345 })
        );

        // JOYBUTTONUP: button@12, state@13 -> down=false
        let mut r = raw_event(SDL_JOYBUTTONUP);
        set_i32(&mut r, 8, 1);
        r[12] = 7;
        r[13] = 0;
        assert_eq!(
            decode_sdl_joystick_event(&r),
            Some(JoystickEvent::Button { id: 1, button: 7, down: false })
        );

        // JOYHATMOTION: hat@12, value@13
        let mut r = raw_event(SDL_JOYHATMOTION);
        set_i32(&mut r, 8, 0);
        r[12] = 0;
        r[13] = JOY_HAT_LEFTUP;
        assert_eq!(
            decode_sdl_joystick_event(&r),
            Some(JoystickEvent::Hat { id: 0, hat: 0, value: JOY_HAT_LEFTUP })
        );

        // JOYBALLMOTION: ball@12, xrel@16, yrel@18
        let mut r = raw_event(SDL_JOYBALLMOTION);
        set_i32(&mut r, 8, 3);
        r[12] = 1;
        set_i16(&mut r, 16, 10);
        set_i16(&mut r, 18, -20);
        assert_eq!(
            decode_sdl_joystick_event(&r),
            Some(JoystickEvent::Ball { id: 3, ball: 1, xrel: 10, yrel: -20 })
        );

        // JOYDEVICEADDED / REMOVED: which@8
        let mut r = raw_event(SDL_JOYDEVICEADDED);
        set_i32(&mut r, 8, 5);
        assert_eq!(decode_sdl_joystick_event(&r), Some(JoystickEvent::Added { id: 5 }));
        let mut r = raw_event(SDL_JOYDEVICEREMOVED);
        set_i32(&mut r, 8, 5);
        assert_eq!(decode_sdl_joystick_event(&r), Some(JoystickEvent::Removed { id: 5 }));

        // Не-джойстик тип (QUIT=0x100) -> None
        assert_eq!(decode_sdl_joystick_event(&raw_event(0x100)), None);
    }

    #[test]
    fn decode_sdl_controller_events_trigger_swap() {
        // TriggerLeft(4) -> 5, TriggerRight(5) -> 4 (SDLash_EventFilter swap)
        for (raw_axis, want) in [(4u8, 5u8), (5, 4), (0, 0), (3, 3)] {
            let mut r = raw_event(SDL_CONTROLLERAXISMOTION);
            set_i32(&mut r, 8, 9);
            r[12] = raw_axis;
            set_i16(&mut r, 16, 20000);
            assert_eq!(
                decode_sdl_joystick_event(&r),
                Some(JoystickEvent::Axis { id: 9, axis: want, value: 20000 }),
                "axis {raw_axis}"
            );
        }
        // INVALID (0xFF) скипается, как break в C
        let mut r = raw_event(SDL_CONTROLLERAXISMOTION);
        r[12] = SDL_CONTROLLER_AXIS_INVALID;
        assert_eq!(decode_sdl_joystick_event(&r), None);

        // CONTROLLERBUTTONDOWN -> отдельный вариант, не Button
        let mut r = raw_event(SDL_CONTROLLERBUTTONDOWN);
        set_i32(&mut r, 8, 2);
        r[12] = 0; // A
        r[13] = 1;
        assert_eq!(
            decode_sdl_joystick_event(&r),
            Some(JoystickEvent::ControllerButton { id: 2, button: 0, down: true })
        );

        // CONTROLLERDEVICEADDED -> Added
        let mut r = raw_event(SDL_CONTROLLERDEVICEADDED);
        set_i32(&mut r, 8, 4);
        assert_eq!(decode_sdl_joystick_event(&r), Some(JoystickEvent::Added { id: 4 }));
    }

    #[test]
    fn controller_button_table_matches_events_c() {
        assert_eq!(controller_button_to_engine(0), Some(222)); // invalid -> K_AUX16
        assert_eq!(controller_button_to_engine(1), Some(K_AUX1)); // A
        assert_eq!(controller_button_to_engine(5), Some(213)); // BACK -> K_AUX7
        assert_eq!(controller_button_to_engine(10), Some(211)); // L1 -> K_AUX5
        assert_eq!(controller_button_to_engine(12), Some(K_UPARROW)); // DPAD_UP
        assert_eq!(controller_button_to_engine(15), Some(K_RIGHTARROW));
        assert_eq!(controller_button_to_engine(16), None); // вне таблицы (в C - UB)
        assert_eq!(controller_button_to_engine(255), None);
    }

    #[test]
    fn poll_and_dispatch_controller_buttons_route_to_key_event() {
        let mut s = initialized_state();
        let mut keys = MockKeys::default();
        let mut b = QueuedJoystickBackend::with_events(
            1,
            [
                // A (1) down -> K_AUX1 напрямую, без конверсий Joy_ButtonEvent
                JoystickEvent::ControllerButton { id: 0, button: 1, down: true },
                // DPAD_LEFT (14) up -> K_LEFTARROW
                JoystickEvent::ControllerButton { id: 0, button: 14, down: false },
                // кнопка вне таблицы - игнор
                JoystickEvent::ControllerButton { id: 0, button: 99, down: true },
            ],
        );
        assert_eq!(s.poll_and_dispatch(&mut b, &mut keys), 3);
        assert_eq!(keys.events, vec![(K_AUX1, true), (K_LEFTARROW, false)]);

        // Не active (!initialized) - C гейтит Joy_IsActive()
        let mut cold = JoyState::new();
        keys.events.clear();
        cold.poll_and_dispatch(&mut b, &mut keys);
        assert!(keys.events.is_empty());
    }

    #[test]
    fn queued_backend_feeds_axis_and_deadzone_logic() {
        let mut s = JoyState::new();
        s.config.side_deadzone = 1000;
        let mut keys = MockKeys::default();
        let mut b = QueuedJoystickBackend::new(1);
        assert_eq!(b.pending(), 0);
        b.push_event(JoystickEvent::Axis { id: 0, axis: 0, value: 500 });
        b.push_events([JoystickEvent::Axis { id: 0, axis: 0, value: 1500 }]);
        assert_eq!(b.pending(), 2);

        s.init_with_backend(&mut b, false); // init -> found=1, initialized
        assert!(s.is_active());
        assert_eq!(b.init_calls, vec![0]);
        near(s.config.found, 1.0);

        assert_eq!(s.poll_and_dispatch(&mut b, &mut keys), 2);
        // 500 внутри deadzone -> 0; 1500 проходит как есть
        assert_eq!((s.axes[0].prevval, s.axes[0].val), (0, 1500));
        assert_eq!(b.pending(), 0);
        // poll_axes/poll_buttons трейта ходят через ту же очередь
        b.push_event(JoystickEvent::Button { id: 0, button: 2, down: true });
        assert_eq!(b.poll_buttons(), vec![(0, 2, true)]);
        assert!(b.poll_axes().is_empty());
    }

    #[test]
    fn sdl_backend_defaults_without_hardware_calls() {
        let mut b = SdlJoystickBackend::new();
        assert_eq!(b.joy_handle(), 0);
        assert_eq!(b.controller_handle(), 0);
        assert!(!b.is_old_api()); // дефолт C без -sdl_joy_old_api
        assert!(b.logs().is_empty());
        assert_eq!(b.last_error(), "");
        b.set_old_api(true);
        assert!(b.is_old_api());
        assert_eq!(b.selected_name(), ""); // хэндл 0 -> пусто, SDL не дёргаем с nullptr в C смысле
        assert_eq!(b.game_controller_get_axis(0), 0);
        assert_eq!(b.game_controller_get_button(0), 0);
        let b2 = SdlJoystickBackend::with_old_api(true);
        assert!(b2.is_old_api());
        let _ = SdlJoystickBackend::default();
    }

    #[test]
    fn real_sdl2_backend_headless_smoke() {
        // Как B076: dummy-видео, только джойстик-подсистема, без окна.
        std::env::set_var("SDL_VIDEODRIVER", "dummy");
        let mut b = SdlJoystickBackend::new();
        let found = b.init(0);
        if found == 0 && b.last_error().contains("Failed to initialize") {
            return; // нет SDL/драйвера в окружении - не флапаем
        }
        assert!(found >= 0);
        assert_eq!(b.logs()[0], "Joystick: SDL GameController API");
        // poll_events дренирует SDL_PollEvent до пустой очереди, без паники
        let _events = b.poll_events();
        b.close();
        assert_eq!(b.controller_handle(), 0);
    }

    #[test]
    fn text_input_decision_matches_sdlash_enable() {
        // force: Start/Stop как есть, textmode не тронут (кирк C)
        assert_eq!(text_input_decision(true, true, false), (Some(true), false));
        assert_eq!(text_input_decision(false, true, true), (Some(false), true));
        // !force enable: Start один раз, повтор - ничего
        assert_eq!(text_input_decision(true, false, false), (Some(true), true));
        assert_eq!(text_input_decision(true, false, true), (None, true));
        // !force disable: Stop всегда, textmode сброс
        assert_eq!(text_input_decision(false, false, true), (Some(false), false));
        assert_eq!(text_input_decision(false, false, false), (Some(false), false));
    }

    #[test]
    fn touch_and_keyboard_stubs_are_silent_noops() {
        joy_draw_on_screen_keyboard(); // просто не падает
        let mut color: Byte = 7;
        assert_eq!(in_touch_draw_text(0.0, 0.0, 10.0, 10.0, "hi", &mut color, 12.0), 0.0);
        assert_eq!(color, 7); // color не тронут
        assert_eq!(in_touch_draw_character(1.0, 2.0, 65, 12.0), 0.0);
    }
}
