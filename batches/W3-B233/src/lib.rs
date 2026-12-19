//! Порт `xash3d/vgui_support/vgui_input.cpp` (86 строк, Copyright (C) 2011
//! Uncle Mike, GPLv3+) — маршрутизация клавиатуры и мыши от движка в
//! VGUI `App`.
//!
//! Соответствие C++ -> Rust:
//! - `namespace vgui_support` сплющен в корень крейта, имена функций —
//!   snake_case ([`vgui_key`], [`vgui_mouse`], [`vgui_mouse_move`]); рядом
//!   лежат C++-точные обёртки `VGUI_Key` / `VGUI_Mouse` / `VGUI_MouseMove`.
//! - `App *pApp = App::getInstance()` и глобальный
//!   `extern CEngineSurface *surface` (`vgui_main.h:221`) в C++ — синглтоны.
//!   В Rust глобалей нет: вызывающий код сам получает app (аналог
//!   `getInstance()`) и передаёт его параметром `app: &mut dyn VguiApp`
//!   вместе с `surface: Option<&EngineSurface>` (`None` ≡ `surface == NULL`).
//!   Порядок сохранён по смыслу: при отсутствии surface диспетчеризация не
//!   происходит (в оригинале `getInstance()` вызывается до проверки, но его
//!   результат нигде не используется при `!surface`).
//! - `switch(action)` без `default` -> `match` по полному enum: все варианты
//!   покрыты, недостижимых веток нет, как и в C++.
//! - Касты `(KeyCode)code` / `(MouseCode)code` -> [`KeyCode::from_i32`] /
//!   [`MouseCode::from_i32`]: числовое значение сохраняется как есть, без
//!   проверки диапазона (C-каст тоже диапазон не проверяет). Обратите
//!   внимание на колесо: `internalMouseWheeled(code, surface)` в C++ получает
//!   сырой `int` без каста — здесь так же (`code: i32`).
//! - Закомментированные `fprintf`-отладки оригинала не портированы.
//!
//! Типы:
//! - [`VguiKeyCode`], [`VguiKeyAction`], [`VguiMouseAction`] — из
//!   `xash3d/engine/vgui_api.h:38-158`, портированы полностью (пометка dedup:
//!   при слиянии батчей заменить на общий источник).
//! - [`KeyCode`] / [`MouseCode`] — внутренние коды Valve VGUI
//!   (`VGUI_KeyCode.h` / `VGUI_MouseCode.h`, в репозитории отсутствуют):
//!   локальные обёртки над `i32`, dedup.
//! - [`EngineSurface`] — локальная заглушка `CEngineSurface`
//!   (`vgui_main.h:117`, тело — в другом батче vgui_surf), dedup.
//! - Трейт [`VguiApp`] — `vgui::App` (`VGUI_App.h`, внешний Valve VGUI),
//!   методы `internal*` с теми же именами (snake_case), dedup-интерфейс.

/// C++: `enum VGUI_KeyAction { KA_TYPED=0, KA_PRESSED, KA_RELEASED }`
/// (`vgui_api.h:146-151`). dedup: общий источник при слиянии.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum VguiKeyAction {
    KaTyped = 0,
    KaPressed = 1,
    KaReleased = 2,
}

impl VguiKeyAction {
    /// Дискриминант варианта (значение C-enum).
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    /// Обратное преобразование; значения вне enum -> `None`
    /// (в C++ такой action молча проваливался сквозь `switch` без `default`).
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::KaTyped),
            1 => Some(Self::KaPressed),
            2 => Some(Self::KaReleased),
            _ => None,
        }
    }
}

/// C++: `enum VGUI_MouseAction { MA_PRESSED=0, MA_RELEASED, MA_DOUBLE,
/// MA_WHEEL }` (`vgui_api.h:152-158`). dedup: общий источник при слиянии.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum VguiMouseAction {
    MaPressed = 0,
    MaReleased = 1,
    MaDouble = 2,
    MaWheel = 3,
}

impl VguiMouseAction {
    /// Дискриминант варианта (значение C-enum).
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    /// Обратное преобразование; значения вне enum -> `None`
    /// (в C++ такой action молча проваливался сквозь `switch` без `default`).
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::MaPressed),
            1 => Some(Self::MaReleased),
            2 => Some(Self::MaDouble),
            3 => Some(Self::MaWheel),
            _ => None,
        }
    }
}

macro_rules! vgui_key_code_enum {
    ($($name:ident),+ $(,)?) => {
        /// C++: `enum VGUI_KeyCode { KEY_0=0, ..., KEY_LAST }`
        /// (`vgui_api.h:38-144`, 104 варианта, последовательные дискриминанты
        /// от 0). dedup: общий источник при слиянии.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        #[repr(i32)]
        pub enum VguiKeyCode {
            $($name),+
        }

        impl VguiKeyCode {
            /// Все варианты по порядку дискриминантов (`KEY_0` = индекс 0).
            pub const ALL: &'static [Self] = &[$(Self::$name),+];

            /// Дискриминант варианта (значение C-enum).
            pub const fn as_i32(self) -> i32 {
                self as i32
            }

            /// Обратное преобразование по дискриминанту; значения вне
            /// `KEY_0..=KEY_LAST` -> `None`.
            pub fn from_i32(value: i32) -> Option<Self> {
                if value < 0 {
                    None
                } else {
                    Self::ALL.get(value as usize).copied()
                }
            }
        }
    };
}

vgui_key_code_enum! {
    Key0, Key1, Key2, Key3, Key4, Key5, Key6, Key7, Key8, Key9,
    KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL,
    KeyM, KeyN, KeyO, KeyP, KeyQ, KeyR, KeyS, KeyT, KeyU, KeyV, KeyW, KeyX,
    KeyY, KeyZ,
    KeyPad0, KeyPad1, KeyPad2, KeyPad3, KeyPad4, KeyPad5, KeyPad6, KeyPad7,
    KeyPad8, KeyPad9, KeyPadDivide, KeyPadMultiply, KeyPadMinus, KeyPadPlus,
    KeyPadEnter, KeyPadDecimal,
    KeyLbracket, KeyRbracket, KeySemicolon, KeyApostrophe, KeyBackquote,
    KeyComma, KeyPeriod, KeySlash, KeyBackslash, KeyMinus, KeyEqual,
    KeyEnter, KeySpace, KeyBackspace, KeyTab, KeyCapslock, KeyNumlock,
    KeyEscape, KeyScrolllock, KeyInsert, KeyDelete, KeyHome, KeyEnd,
    KeyPageup, KeyPagedown, KeyBreak, KeyLshift, KeyRshift, KeyLalt, KeyRalt,
    KeyLcontrol, KeyRcontrol, KeyLwin, KeyRwin, KeyApp, KeyUp, KeyLeft,
    KeyDown, KeyRight,
    KeyF1, KeyF2, KeyF3, KeyF4, KeyF5, KeyF6, KeyF7, KeyF8, KeyF9, KeyF10,
    KeyF11, KeyF12,
    KeyLast
}

/// C++: `vgui::KeyCode` (Valve VGUI, `VGUI_KeyCode.h` — в репозитории нет).
/// dedup-заглушка: прозрачная обёртка над сырым `i32`, потому что каст
/// `(KeyCode)code` в оригинале только сохраняет число. Константы/имена
/// вариантов внутреннего enum не выдумываются.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(transparent)]
pub struct KeyCode(pub i32);

impl KeyCode {
    /// Аналог C-каста `(KeyCode)value`: без проверки диапазона.
    pub const fn from_i32(value: i32) -> Self {
        Self(value)
    }

    /// Сырое числовое значение.
    pub const fn as_i32(self) -> i32 {
        self.0
    }
}

/// C++: `vgui::MouseCode` (Valve VGUI, `VGUI_MouseCode.h` — в репозитории
/// нет; движковый аналог `VGUI_MouseCode { MOUSE_LEFT=0, MOUSE_RIGHT,
/// MOUSE_MIDDLE, MOUSE_LAST }` живёт в `vgui_api.h:30-36`, но в
/// `vgui_input.cpp` кастится именно в VGUI-`MouseCode`).
/// dedup-заглушка: прозрачная обёртка над сырым `i32`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(transparent)]
pub struct MouseCode(pub i32);

impl MouseCode {
    /// Аналог C-каста `(MouseCode)value`: без проверки диапазона.
    pub const fn from_i32(value: i32) -> Self {
        Self(value)
    }

    /// Сырое числовое значение.
    pub const fn as_i32(self) -> i32 {
        self.0
    }
}

/// C++: `CEngineSurface` (`vgui_main.h:117`, `class CEngineSurface :
/// public SurfaceBase`). dedup-заглушка: непрозрачный маркер поверхности;
/// методы рисования/курсора — дело батча vgui_surf, этому файлу нужен только
/// сам факт существования указателя `surface`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct EngineSurface;

/// C++: `vgui::App` (`VGUI_App.h`, внешний Valve VGUI) в части методов,
/// вызываемых из `vgui_input.cpp`. dedup-интерфейс: реализация — у внешнего
/// VGUI/будущего порта; здесь только сигнатуры, нужные трём функциям файла.
pub trait VguiApp {
    /// C++: `App::internalKeyPressed(KeyCode, SurfaceBase*)`.
    fn internal_key_pressed(&mut self, code: KeyCode, surface: &EngineSurface);
    /// C++: `App::internalKeyReleased(KeyCode, SurfaceBase*)`.
    fn internal_key_released(&mut self, code: KeyCode, surface: &EngineSurface);
    /// C++: `App::internalKeyTyped(KeyCode, SurfaceBase*)`.
    fn internal_key_typed(&mut self, code: KeyCode, surface: &EngineSurface);
    /// C++: `App::internalMousePressed(MouseCode, SurfaceBase*)`.
    fn internal_mouse_pressed(&mut self, code: MouseCode, surface: &EngineSurface);
    /// C++: `App::internalMouseReleased(MouseCode, SurfaceBase*)`.
    fn internal_mouse_released(&mut self, code: MouseCode, surface: &EngineSurface);
    /// C++: `App::internalMouseDoublePressed(MouseCode, SurfaceBase*)`.
    fn internal_mouse_double_pressed(&mut self, code: MouseCode, surface: &EngineSurface);
    /// C++: `App::internalMouseWheeled(int, SurfaceBase*)` — код без каста.
    fn internal_mouse_wheeled(&mut self, code: i32, surface: &EngineSurface);
    /// C++: `App::internalCursorMoved(int, int, SurfaceBase*)`.
    fn internal_cursor_moved(&mut self, x: i32, y: i32, surface: &EngineSurface);
}

/// C++: `void VGUI_Key(VGUI_KeyAction action, VGUI_KeyCode code)`
/// (`vgui_input.cpp:31-50`): при `surface == NULL` — выход без действий,
/// иначе диспетчеризация по `action` в `internalKey*` с кастом кода в
/// VGUI-`KeyCode`.
pub fn vgui_key(
    app: &mut dyn VguiApp,
    surface: Option<&EngineSurface>,
    action: VguiKeyAction,
    code: VguiKeyCode,
) {
    let Some(surface) = surface else {
        return;
    };
    let code = KeyCode::from_i32(code.as_i32());
    match action {
        VguiKeyAction::KaPressed => app.internal_key_pressed(code, surface),
        VguiKeyAction::KaReleased => app.internal_key_released(code, surface),
        VguiKeyAction::KaTyped => app.internal_key_typed(code, surface),
    }
}

/// C++: `void VGUI_Mouse(VGUI_MouseAction action, int code)`
/// (`vgui_input.cpp:52-75`): при `surface == NULL` — выход без действий,
/// иначе диспетчеризация по `action` в `internalMouse*`; для кликов код
/// кастится в VGUI-`MouseCode`, для колеса уходит сырым `int`.
pub fn vgui_mouse(
    app: &mut dyn VguiApp,
    surface: Option<&EngineSurface>,
    action: VguiMouseAction,
    code: i32,
) {
    let Some(surface) = surface else {
        return;
    };
    match action {
        VguiMouseAction::MaPressed => {
            app.internal_mouse_pressed(MouseCode::from_i32(code), surface)
        }
        VguiMouseAction::MaReleased => {
            app.internal_mouse_released(MouseCode::from_i32(code), surface)
        }
        VguiMouseAction::MaDouble => {
            app.internal_mouse_double_pressed(MouseCode::from_i32(code), surface)
        }
        VguiMouseAction::MaWheel => app.internal_mouse_wheeled(code, surface),
    }
}

/// C++: `void VGUI_MouseMove(int x, int y)` (`vgui_input.cpp:77-85`): при
/// `surface == NULL` — выход без действий, иначе
/// `internalCursorMoved(x, y, surface)`.
pub fn vgui_mouse_move(app: &mut dyn VguiApp, surface: Option<&EngineSurface>, x: i32, y: i32) {
    let Some(surface) = surface else {
        return;
    };
    app.internal_cursor_moved(x, y, surface);
}

/// C++-точное имя: `vgui_support::VGUI_Key`. Тонкая обёртка над [`vgui_key`].
#[allow(non_snake_case)]
pub fn VGUI_Key(
    app: &mut dyn VguiApp,
    surface: Option<&EngineSurface>,
    action: VguiKeyAction,
    code: VguiKeyCode,
) {
    vgui_key(app, surface, action, code);
}

/// C++-точное имя: `vgui_support::VGUI_Mouse`. Тонкая обёртка над [`vgui_mouse`].
#[allow(non_snake_case)]
pub fn VGUI_Mouse(
    app: &mut dyn VguiApp,
    surface: Option<&EngineSurface>,
    action: VguiMouseAction,
    code: i32,
) {
    vgui_mouse(app, surface, action, code);
}

/// C++-точное имя: `vgui_support::VGUI_MouseMove`.
/// Тонкая обёртка над [`vgui_mouse_move`].
#[allow(non_snake_case)]
pub fn VGUI_MouseMove(app: &mut dyn VguiApp, surface: Option<&EngineSurface>, x: i32, y: i32) {
    vgui_mouse_move(app, surface, x, y);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Debug, PartialEq, Eq)]
    enum Call {
        KeyPressed(i32),
        KeyReleased(i32),
        KeyTyped(i32),
        MousePressed(i32),
        MouseReleased(i32),
        MouseDouble(i32),
        MouseWheeled(i32),
        CursorMoved(i32, i32),
    }

    #[derive(Default)]
    struct Recorder {
        calls: Vec<Call>,
        surfaces: usize,
    }

    impl Recorder {
        fn note(&mut self, call: Call, surface: &EngineSurface) {
            let _ = surface;
            self.surfaces += 1;
            self.calls.push(call);
        }
    }

    impl VguiApp for Recorder {
        fn internal_key_pressed(&mut self, code: KeyCode, s: &EngineSurface) {
            self.note(Call::KeyPressed(code.as_i32()), s);
        }
        fn internal_key_released(&mut self, code: KeyCode, s: &EngineSurface) {
            self.note(Call::KeyReleased(code.as_i32()), s);
        }
        fn internal_key_typed(&mut self, code: KeyCode, s: &EngineSurface) {
            self.note(Call::KeyTyped(code.as_i32()), s);
        }
        fn internal_mouse_pressed(&mut self, code: MouseCode, s: &EngineSurface) {
            self.note(Call::MousePressed(code.as_i32()), s);
        }
        fn internal_mouse_released(&mut self, code: MouseCode, s: &EngineSurface) {
            self.note(Call::MouseReleased(code.as_i32()), s);
        }
        fn internal_mouse_double_pressed(&mut self, code: MouseCode, s: &EngineSurface) {
            self.note(Call::MouseDouble(code.as_i32()), s);
        }
        fn internal_mouse_wheeled(&mut self, code: i32, s: &EngineSurface) {
            self.note(Call::MouseWheeled(code), s);
        }
        fn internal_cursor_moved(&mut self, x: i32, y: i32, s: &EngineSurface) {
            self.note(Call::CursorMoved(x, y), s);
        }
    }

    #[test]
    fn null_surface_suppresses_all_dispatch() {
        let mut app = Recorder::default();
        vgui_key(&mut app, None, VguiKeyAction::KaPressed, VguiKeyCode::KeyA);
        vgui_key(&mut app, None, VguiKeyAction::KaReleased, VguiKeyCode::KeyA);
        vgui_key(&mut app, None, VguiKeyAction::KaTyped, VguiKeyCode::KeyA);
        vgui_mouse(&mut app, None, VguiMouseAction::MaPressed, 0);
        vgui_mouse(&mut app, None, VguiMouseAction::MaReleased, 1);
        vgui_mouse(&mut app, None, VguiMouseAction::MaDouble, 2);
        vgui_mouse(&mut app, None, VguiMouseAction::MaWheel, -120);
        vgui_mouse_move(&mut app, None, 10, 20);
        assert!(app.calls.is_empty());
        assert_eq!(app.surfaces, 0);
    }

    #[test]
    fn key_actions_dispatch_with_cast_code() {
        let surface = EngineSurface;
        let mut app = Recorder::default();
        vgui_key(
            &mut app,
            Some(&surface),
            VguiKeyAction::KaPressed,
            VguiKeyCode::KeyEscape,
        );
        vgui_key(
            &mut app,
            Some(&surface),
            VguiKeyAction::KaReleased,
            VguiKeyCode::Key0,
        );
        vgui_key(
            &mut app,
            Some(&surface),
            VguiKeyAction::KaTyped,
            VguiKeyCode::KeyZ,
        );
        assert_eq!(
            app.calls,
            vec![
                Call::KeyPressed(VguiKeyCode::KeyEscape.as_i32()),
                Call::KeyReleased(0),
                Call::KeyTyped(VguiKeyCode::KeyZ.as_i32()),
            ]
        );
        assert_eq!(app.surfaces, 3);
    }

    #[test]
    fn mouse_actions_dispatch_and_wheel_stays_raw() {
        let surface = EngineSurface;
        let mut app = Recorder::default();
        vgui_mouse(&mut app, Some(&surface), VguiMouseAction::MaPressed, 0);
        vgui_mouse(&mut app, Some(&surface), VguiMouseAction::MaReleased, 1);
        vgui_mouse(&mut app, Some(&surface), VguiMouseAction::MaDouble, 2);
        // Колесо в C++ уходит без каста в MouseCode: отрицательный дельта — как есть.
        vgui_mouse(&mut app, Some(&surface), VguiMouseAction::MaWheel, -120);
        assert_eq!(
            app.calls,
            vec![
                Call::MousePressed(0),
                Call::MouseReleased(1),
                Call::MouseDouble(2),
                Call::MouseWheeled(-120),
            ]
        );
    }

    #[test]
    fn mouse_move_forwards_coordinates() {
        let surface = EngineSurface;
        let mut app = Recorder::default();
        vgui_mouse_move(&mut app, Some(&surface), 640, 480);
        vgui_mouse_move(&mut app, Some(&surface), -1, 0);
        assert_eq!(
            app.calls,
            vec![Call::CursorMoved(640, 480), Call::CursorMoved(-1, 0)]
        );
    }

    #[test]
    fn cpp_aliases_match_snake_case() {
        let surface = EngineSurface;
        let mut app = Recorder::default();
        VGUI_Key(
            &mut app,
            Some(&surface),
            VguiKeyAction::KaTyped,
            VguiKeyCode::KeyEnter,
        );
        VGUI_Mouse(&mut app, Some(&surface), VguiMouseAction::MaWheel, 120);
        VGUI_MouseMove(&mut app, Some(&surface), 1, 2);
        assert_eq!(
            app.calls,
            vec![
                Call::KeyTyped(VguiKeyCode::KeyEnter.as_i32()),
                Call::MouseWheeled(120),
                Call::CursorMoved(1, 2),
            ]
        );
    }

    #[test]
    fn key_code_discriminants_match_vgui_api_h() {
        assert_eq!(VguiKeyCode::Key0.as_i32(), 0);
        assert_eq!(VguiKeyCode::Key9.as_i32(), 9);
        assert_eq!(VguiKeyCode::KeyA.as_i32(), 10);
        assert_eq!(VguiKeyCode::KeyZ.as_i32(), 35);
        assert_eq!(VguiKeyCode::KeyPad0.as_i32(), 36);
        assert_eq!(VguiKeyCode::KeyEscape.as_i32(), 69);
        assert_eq!(VguiKeyCode::KeyF1.as_i32(), 91);
        assert_eq!(VguiKeyCode::KeyF12.as_i32(), 102);
        assert_eq!(VguiKeyCode::KeyLast.as_i32(), 103);
        assert_eq!(VguiKeyCode::ALL.len(), 104);
        assert_eq!(VguiKeyCode::from_i32(0), Some(VguiKeyCode::Key0));
        assert_eq!(VguiKeyCode::from_i32(103), Some(VguiKeyCode::KeyLast));
        assert_eq!(VguiKeyCode::from_i32(104), None);
        assert_eq!(VguiKeyCode::from_i32(-1), None);
    }

    #[test]
    fn action_discriminants_match_vgui_api_h() {
        assert_eq!(VguiKeyAction::KaTyped.as_i32(), 0);
        assert_eq!(VguiKeyAction::KaPressed.as_i32(), 1);
        assert_eq!(VguiKeyAction::KaReleased.as_i32(), 2);
        assert_eq!(VguiKeyAction::from_i32(2), Some(VguiKeyAction::KaReleased));
        assert_eq!(VguiKeyAction::from_i32(3), None);
        assert_eq!(VguiMouseAction::MaPressed.as_i32(), 0);
        assert_eq!(VguiMouseAction::MaReleased.as_i32(), 1);
        assert_eq!(VguiMouseAction::MaDouble.as_i32(), 2);
        assert_eq!(VguiMouseAction::MaWheel.as_i32(), 3);
        assert_eq!(VguiMouseAction::from_i32(3), Some(VguiMouseAction::MaWheel));
        assert_eq!(VguiMouseAction::from_i32(-1), None);
    }

    #[test]
    fn code_wrappers_preserve_raw_value() {
        assert_eq!(KeyCode::from_i32(42).as_i32(), 42);
        assert_eq!(KeyCode(-7).as_i32(), -7);
        assert_eq!(MouseCode::from_i32(2).as_i32(), 2);
    }
}
