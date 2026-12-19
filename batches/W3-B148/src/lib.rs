//! Порт `xash3d/mainui/controls/BaseClientWindow.h` (30 строк) +
//! `BaseClientWindow.cpp` (41 строка) — `CMenuBaseClientWindow`.
//!
//! Наследник `CMenuBaseWindow` (`BaseWindow.h/.cpp`) для клиентских окон:
//! отличается ровно двумя вещами — стеком окон `&uiStatic.client` вместо
//! `&uiStatic.menu` в конструкторе, и перехватом Escape/'`'` в `KeyDown`
//! (установить engine key-dest до команды `escape`, консоль по '`'`,
//! остальное — поведение базового класса).
//!
//! В Rust наследования нет: [`MenuBaseClientWindow`] содержит поле
//! `base: MenuBaseWindow` (аналог базового подобъекта `BaseClass`),
//! вызовы движка (`EngFuncs::KEY_SetDest` / `ClientCmd`) и делегация
//! `BaseClass::KeyDown` вынесены в локальный трейт [`ClientWindowBackend`].
//! Зависимые типы (`CMenuBaseWindow`, `CWindowStack`, `KEY_*`, `K_*`,
//! `FALSE`, `UI::Key::IsEscape`) повторены локально минимально и помечены
//! `integrator: dedup` — заменить каноническими при интеграции (SUMMARY.md).

// ---------------------------------------------------------------------------
// dedup: константы из engine/keydefs.h и extdll_menu.h
// ---------------------------------------------------------------------------

/// `K_ESCAPE` (engine/keydefs.h:24).
pub const K_ESCAPE: i32 = 27;

/// `K_B_BUTTON` = `K_AUX2` (engine/keydefs.h:91-92; геймпад B).
/// В C участвует в `UI::Key::IsEscape` только без `XASH_DISABLE_FWGS_EXTENSIONS`
/// (Utils.h:211-213) — ветка по умолчанию в дереве.
pub const K_B_BUTTON: i32 = 208;

/// `FALSE` (extdll_menu.h:60) — первый аргумент `EngFuncs::ClientCmd`.
pub const FALSE: i32 = 0;

// ---------------------------------------------------------------------------
// dedup: key-dest из mainui/Primitive.h:45-50 (анонимный enum, int в C)
// ---------------------------------------------------------------------------

/// `enum { KEY_CONSOLE = 0, KEY_GAME, KEY_MENU }` (Primitive.h:45-50).
/// `EngFuncs::KEY_SetDest(int)` принимает голый `int`, дискриминанты = значения C.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum KeyDest {
    /// `KEY_CONSOLE = 0`.
    #[default]
    Console = 0,
    /// `KEY_GAME = 1`.
    Game = 1,
    /// `KEY_MENU = 2`.
    Menu = 2,
}

/// `KEY_CONSOLE` (Primitive.h:47).
pub const KEY_CONSOLE: i32 = KeyDest::Console as i32;
/// `KEY_GAME` (Primitive.h:48).
pub const KEY_GAME: i32 = KeyDest::Game as i32;
/// `KEY_MENU` (Primitive.h:49).
pub const KEY_MENU: i32 = KeyDest::Menu as i32;

// ---------------------------------------------------------------------------
// dedup: UI::Key::IsEscape из mainui/Utils.h:206-217
// ---------------------------------------------------------------------------

/// `UI::Key::IsEscape(key)`: `K_ESCAPE`, плюс `K_B_BUTTON` без
/// `XASH_DISABLE_FWGS_EXTENSIONS` (дефолтная сборка дерева).
pub fn is_escape(key: i32) -> bool {
    match key {
        K_ESCAPE => true,
        K_B_BUTTON => true,
        _ => false,
    }
}

// ---------------------------------------------------------------------------
// dedup: идентичность стека окон (CWindowStack*, mainui/WindowSystem.h)
// ---------------------------------------------------------------------------

/// Какая именно из двух глобальных стековых переменных `uiStatic`.
///
/// В C `CMenuBaseWindow::m_pStack` — указатель `CWindowStack*`, и код
/// сравнивает его адресом (`m_pStack == &uiStatic.menu`, BaseWindow.cpp:66).
/// Здесь та же идентичность — enum: `Menu` = `&uiStatic.menu`,
/// `Client` = `&uiStatic.client` (BaseMenu.h:76-77).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WindowStackId {
    /// `&uiStatic.menu` — стек обычных меню-окон.
    Menu,
    /// `&uiStatic.client` — отдельный стек клиентских окон (BaseMenu.h:77).
    Client,
}

// ---------------------------------------------------------------------------
// dedup: минимальный стаб CMenuBaseWindow (BaseWindow.h/.cpp — отдельный батч)
// ---------------------------------------------------------------------------

/// integrator: dedup with `CMenuBaseWindow` (`mainui/controls/BaseWindow.h/.cpp`).
///
/// Локальная минимальная копия: только то, что наблюдаемо из этого порта —
/// поле `szName` (BaseItem.h:170, присваивается в ctor BaseWindow.cpp:26)
/// и `m_pStack` (BaseWindow.h:95, protected). Конструктор стаба повторяет
/// ctor `CMenuBaseWindow` в части стека: `m_pStack = &uiStatic.menu`
/// (BaseWindow.cpp:27). Остальное (`bAllowDrag`, транзишены, `background`,
/// методы `Show/Hide/Draw/...`) здесь не моделируется — при интеграции
/// заменить полным каноническим портом BaseWindow.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuBaseWindow {
    /// `szName` (в C — `const char*`, здесь owned `String`).
    name: String,
    /// `m_pStack` (protected в `CMenuBaseWindow`).
    stack: WindowStackId,
}

impl MenuBaseWindow {
    /// `CMenuBaseWindow(name)`: `szName = name`, `m_pStack = &uiStatic.menu`.
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            stack: WindowStackId::Menu,
        }
    }

    /// `szName`.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// `CMenuBaseWindow::WindowStack()` (BaseWindow.h:87-90) — `m_pStack`.
    pub fn window_stack(&self) -> WindowStackId {
        self.stack
    }
}

/// C++-имя базового класса (для traceability при интеграции).
pub type CMenuBaseWindow = MenuBaseWindow;

// ---------------------------------------------------------------------------
// Backend-шов: EngFuncs::KEY_SetDest / ClientCmd + BaseClass::KeyDown
// ---------------------------------------------------------------------------

/// Окружение движка и базового класса для [`MenuBaseClientWindow::key_down`].
///
/// В C++ это `EngFuncs::` (enginecallback_menu.h:112-113, 193-194) и
/// виртуальный вызов `CMenuBaseWindow::KeyDown` (`BaseClass::KeyDown`).
pub trait ClientWindowBackend {
    /// `EngFuncs::KEY_SetDest(dest)` -> `engfuncs.pfnSetKeyDest(dest)`.
    fn key_set_dest(&mut self, dest: KeyDest);

    /// `EngFuncs::ClientCmd(execute_now, cmd)` -> `engfuncs.pfnClientCmd(...)`.
    /// Оригинал зовёт `ClientCmd(FALSE, "escape\n")`, т.е. `execute_now = 0`.
    fn client_cmd(&mut self, execute_now: i32, cmd: &str);

    /// `CMenuBaseWindow::KeyDown(key)` (`BaseClass::KeyDown`, BaseWindow.cpp:93-106).
    fn base_key_down(&mut self, key: i32) -> bool;
}

/// Пустой backend: вызовы движка — no-op, `base_key_down` всегда `false`.
///
/// Внимание: `false` от `base_key_down` — заглушка, не поведение реального
/// `CMenuBaseWindow::KeyDown` (тот может вернуть `true`, напр. на Escape,
/// но этот путь из `CMenuBaseClientWindow::KeyDown` недостижим — см. ниже).
#[derive(Clone, Copy, Debug, Default)]
pub struct NoopClientWindowBackend;

impl ClientWindowBackend for NoopClientWindowBackend {
    fn key_set_dest(&mut self, _dest: KeyDest) {}
    fn client_cmd(&mut self, _execute_now: i32, _cmd: &str) {}
    fn base_key_down(&mut self, _key: i32) -> bool {
        false
    }
}

// ---------------------------------------------------------------------------
// CMenuBaseClientWindow (BaseClientWindow.h:21-28, BaseClientWindow.cpp:18-39)
// ---------------------------------------------------------------------------

/// `typedef CMenuBaseWindow BaseClass;` (BaseClientWindow.h:24).
pub type BaseClass = MenuBaseWindow;

/// `class CMenuBaseClientWindow : public CMenuBaseWindow` (BaseClientWindow.h:21).
///
/// Композиция вместо наследования: поле `base` — базовый подобъект.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuBaseClientWindow {
    /// Базовый подобъект `CMenuBaseWindow` (`BaseClass`).
    base: MenuBaseWindow,
}

impl MenuBaseClientWindow {
    /// Дефолтное имя из заголовка: `name = "BaseClientWindow"` (BaseClientWindow.h:25).
    pub const DEFAULT_NAME: &'static str = "BaseClientWindow";

    /// `CMenuBaseClientWindow(name) : BaseClass(name) { m_pStack = &uiStatic.client; }`
    /// (BaseClientWindow.cpp:18-22).
    ///
    /// Базовый ctor сначала ставит `&uiStatic.menu` (BaseWindow.cpp:27),
    /// затем тело этого ctor перезаписывает стек на клиентский.
    pub fn new(name: &str) -> Self {
        let mut base = MenuBaseWindow::new(name);
        base.stack = WindowStackId::Client; // m_pStack = &uiStatic.client;
        Self { base }
    }

    /// `CMenuBaseClientWindow()` с дефолтным именем `"BaseClientWindow"`.
    pub fn with_default_name() -> Self {
        Self::new(Self::DEFAULT_NAME)
    }

    /// Базовый подобъект (`BaseClass` subobject).
    pub fn base(&self) -> &MenuBaseWindow {
        &self.base
    }

    /// Базовый подобъект (изменяемый).
    pub fn base_mut(&mut self) -> &mut MenuBaseWindow {
        &mut self.base
    }

    /// `szName` базового окна.
    pub fn name(&self) -> &str {
        self.base.name()
    }

    /// `WindowStack()` — после ctor это всегда клиентский стек:
    /// `&uiStatic.client` (BaseClientWindow.cpp:21).
    pub fn window_stack(&self) -> WindowStackId {
        self.base.window_stack()
    }

    /// `bool KeyDown(int key) override` (BaseClientWindow.cpp:24-39) — дословно:
    ///
    /// - Escape (`UI::Key::IsEscape`): `KEY_SetDest(KEY_GAME)` («set engine
    ///   states before "escape"»), затем `ClientCmd(FALSE, "escape\n")`,
    ///   возврат `true` — базовый `KeyDown` в этом случае НЕ вызывается
    ///   (поэтому escape-ветка самого `CMenuBaseWindow::KeyDown` отсюда
    ///   недостижима).
    /// - иначе '`'`: `KEY_SetDest(KEY_CONSOLE)` — без возврата, выполнение
    ///   проваливается в `BaseClass::KeyDown(key)`.
    /// - всё остальное: сразу `BaseClass::KeyDown(key)`, его результат — возврат.
    pub fn key_down<B: ClientWindowBackend>(&mut self, backend: &mut B, key: i32) -> bool {
        // copy engine behaviour
        if is_escape(key) {
            backend.key_set_dest(KeyDest::Game); // set engine states before "escape"
            backend.client_cmd(FALSE, "escape\n");
            return true;
        } else if key == b'`' as i32 {
            backend.key_set_dest(KeyDest::Console);
        }

        backend.base_key_down(key)
    }
}

impl Default for MenuBaseClientWindow {
    /// Как `CMenuBaseClientWindow()` без аргумента: имя `"BaseClientWindow"`.
    fn default() -> Self {
        Self::with_default_name()
    }
}

/// C++-имя класса (для traceability при интеграции).
pub type CMenuBaseClientWindow = MenuBaseClientWindow;

#[cfg(test)]
mod tests {
    use super::*;

    /// Записывающий backend: порядок и аргументы всех трёх швов.
    #[derive(Default)]
    struct Rec {
        events: Vec<String>,
        base_result: bool,
    }

    impl Rec {
        fn with_base_result(base_result: bool) -> Self {
            Self {
                events: Vec::new(),
                base_result,
            }
        }
    }

    impl ClientWindowBackend for Rec {
        fn key_set_dest(&mut self, dest: KeyDest) {
            self.events.push(format!("set_dest({dest:?})"));
        }
        fn client_cmd(&mut self, execute_now: i32, cmd: &str) {
            self.events.push(format!("client_cmd({execute_now},{cmd:?})"));
        }
        fn base_key_down(&mut self, key: i32) -> bool {
            self.events.push(format!("base_key_down({key})"));
            self.base_result
        }
    }

    #[test]
    fn ctor_default_and_explicit_name_client_stack() {
        let w = MenuBaseClientWindow::with_default_name();
        assert_eq!(w.name(), "BaseClientWindow");
        assert_eq!(w.window_stack(), WindowStackId::Client);

        let w2 = MenuBaseClientWindow::new("ScoreBoard");
        assert_eq!(w2.name(), "ScoreBoard");
        assert_eq!(w2.base().name(), "ScoreBoard");
        assert_eq!(w2.window_stack(), WindowStackId::Client);

        // Default = дефолтный ctor C++.
        assert_eq!(MenuBaseClientWindow::default(), w);
    }

    #[test]
    fn base_ctor_alone_points_at_menu_stack() {
        // Перезапись стека происходит именно в ctor наследника
        // (BaseWindow.cpp:27 ставит menu, BaseClientWindow.cpp:21 — client).
        assert_eq!(MenuBaseWindow::new("X").window_stack(), WindowStackId::Menu);
    }

    #[test]
    fn escape_sets_game_dest_then_client_cmd_and_skips_base() {
        let mut w = MenuBaseClientWindow::with_default_name();
        let mut rec = Rec::with_base_result(false);
        assert!(w.key_down(&mut rec, K_ESCAPE));
        // Порядок как в C++: сначала KEY_SetDest, потом ClientCmd; base не зван.
        assert_eq!(rec.events, ["set_dest(Game)", "client_cmd(0,\"escape\\n\")"]);
    }

    #[test]
    fn b_button_is_escape_too() {
        let mut w = MenuBaseClientWindow::with_default_name();
        let mut rec = Rec::with_base_result(false);
        assert!(w.key_down(&mut rec, K_B_BUTTON)); // K_AUX2 = 208
        assert_eq!(rec.events, ["set_dest(Game)", "client_cmd(0,\"escape\\n\")"]);
    }

    #[test]
    fn backtick_sets_console_dest_then_falls_through_to_base() {
        // '`' не возвращает из KeyDown: после KEY_SetDest зовётся BaseClass::KeyDown,
        // и возвращается его результат (проверено для true и false).
        let mut w = MenuBaseClientWindow::with_default_name();
        let mut rec = Rec::with_base_result(true);
        assert!(w.key_down(&mut rec, b'`' as i32));
        assert_eq!(rec.events, ["set_dest(Console)", "base_key_down(96)"]);

        let mut rec = Rec::with_base_result(false);
        assert!(!w.key_down(&mut rec, b'`' as i32));
        assert_eq!(rec.events, ["set_dest(Console)", "base_key_down(96)"]);
    }

    #[test]
    fn other_key_goes_straight_to_base() {
        let mut w = MenuBaseClientWindow::with_default_name();
        let mut rec = Rec::with_base_result(true);
        assert!(w.key_down(&mut rec, b'a' as i32));
        assert_eq!(rec.events, ["base_key_down(97)"]);

        let mut rec = Rec::with_base_result(false);
        assert!(!w.key_down(&mut rec, 0));
        assert_eq!(rec.events, ["base_key_down(0)"]);
    }

    #[test]
    fn is_escape_table() {
        assert!(is_escape(K_ESCAPE));
        assert!(is_escape(K_B_BUTTON));
        assert!(!is_escape(b'`' as i32));
        assert!(!is_escape(0));
        assert!(!is_escape(b'a' as i32));
    }

    #[test]
    fn key_dest_discriminants_match_c_enum() {
        assert_eq!(KEY_CONSOLE, 0);
        assert_eq!(KEY_GAME, 1);
        assert_eq!(KEY_MENU, 2);
        assert_eq!(KeyDest::Console as i32, KEY_CONSOLE);
        assert_eq!(KeyDest::Game as i32, KEY_GAME);
        assert_eq!(KeyDest::Menu as i32, KEY_MENU);
        assert_eq!(KeyDest::default(), KeyDest::Console);
    }

    #[test]
    fn noop_backend_escape_still_true() {
        let mut w = MenuBaseClientWindow::with_default_name();
        let mut noop = NoopClientWindowBackend;
        assert!(w.key_down(&mut noop, K_ESCAPE));
        // '`' через noop: set_dest — no-op, base_key_down стаба всегда false.
        assert!(!w.key_down(&mut noop, b'`' as i32));
    }
}
