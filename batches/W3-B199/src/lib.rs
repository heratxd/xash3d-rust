//! Порт `mainui/menus/TouchEdit.cpp` (`CMenuTouchEdit` — пустое меню,
//! позволяющее движку рисовать touch editor) в Rust.
//!
//! Standalone: package `w3_b199`, edition 2021, ноль зависимостей.
//! Логика самого файла (save/restore `touch_enable`, `touch_in_menu`,
//! `touch_enableedit`/`touch_disableedit`, автоскрытие в `Draw`,
//! Escape в `KeyDown`, пустой `Precache`) перенесена дословно; движок
//! и база `CMenuFramework` — локальные `dedup`-трейт и поля ниже
//! (помечены `dedup`).

// --- dedup: клавиши (engine/keydefs.h) и UI::Key::IsEscape (Utils.h) ---

/// dedup: `K_ESCAPE` (`engine/keydefs.h:24`).
pub const K_ESCAPE: i32 = 27;
/// dedup: `K_B_BUTTON` (`engine/keydefs.h:92`, `#define K_B_BUTTON K_AUX2`).
pub const K_B_BUTTON: i32 = 208;

/// dedup: `UI::Key::IsEscape(int key)` (`Utils.h:206-217`):
/// `K_ESCAPE`, а без `XASH_DISABLE_FWGS_EXTENSIONS` — ещё и `K_B_BUTTON`.
pub fn is_escape(key: i32) -> bool {
    key == K_ESCAPE || key == K_B_BUTTON
}

/// dedup: `uiSoundOut` (`BaseMenu.cpp:56`; при `CS16CLIENT` — `""`, `BaseMenu.cpp:51`).
pub const UI_SOUND_OUT: &str = "media/launch_dnmenu1.wav";

// --- dedup: внешние вызовы движка за трейтом ---

/// dedup: всё, что TouchEdit.cpp берёт снаружи:
/// `EngFuncs::GetCvarFloat` / `CvarSetValue` / `ClientCmd` /
/// `PlayLocalSound` (`enginecallback_menu.h:100-125`) и
/// `UI_TouchButtons_GetButtonList()` (`BaseMenu.h:269`, тело в
/// `menus/TouchButtons.cpp`).
pub trait TouchEditHost {
    /// `EngFuncs::GetCvarFloat(const char *szName)`.
    fn get_cvar_float(&mut self, name: &str) -> f32;
    /// `EngFuncs::CvarSetValue(const char *szName, float flValue)`.
    fn cvar_set_value(&mut self, name: &str, value: f32);
    /// `EngFuncs::ClientCmd(int execute_now, const char *szCmdString)`;
    /// в TouchEdit.cpp всегда `ClientCmd(FALSE, ..)` — `execute_now = false`.
    fn client_cmd(&mut self, execute_now: bool, cmd: &str);
    /// `EngFuncs::PlayLocalSound(const char *szSound)` (в C++ зовётся
    /// неквалифицированно как `PlayLocalSound(uiSoundOut)`).
    fn play_local_sound(&mut self, sound: &str);
    /// `UI_TouchButtons_GetButtonList(void)`.
    fn touch_buttons_get_button_list(&mut self);
}

// --- Порт TouchEdit.cpp ---

/// `CMenuTouchEdit : public CMenuFramework` (TouchEdit.cpp:28-40).
/// База `CMenuFramework`/`CMenuBaseWindow` сведена к `name` + флагу
/// видимости `shown` (dedup: в C `Show`/`Hide` ходят в window stack);
/// своих элементов меню у этого экрана нет — оно пустое.
#[derive(Debug, Clone, PartialEq)]
pub struct CMenuTouchEdit {
    /// Имя из ctor `CMenuFramework("CMenuTouchEdit")`.
    pub name: String,
    /// Private-член TouchEdit.cpp:39; у статического инстанса в C —
    /// zero-init, поэтому дефолт `0.0`.
    save_touch_enable: f32,
    /// Видимость окна (dedup `CMenuFramework::Show`/`Hide`).
    shown: bool,
}

impl Default for CMenuTouchEdit {
    fn default() -> Self {
        Self::new()
    }
}

impl CMenuTouchEdit {
    /// Ctor: `CMenuTouchEdit() : CMenuFramework("CMenuTouchEdit") { }`.
    pub fn new() -> Self {
        Self {
            name: "CMenuTouchEdit".to_owned(),
            save_touch_enable: 0.0,
            shown: false,
        }
    }

    /// `CMenuTouchEdit::Show()` (TouchEdit.cpp:44-53) дословно:
    /// сохранить `touch_enable`, выставить `touch_enable=1`,
    /// `touch_in_menu=1`, `ClientCmd(FALSE, "touch_enableedit")`,
    /// затем `CMenuFramework::Show()` (здесь — флаг `shown`).
    pub fn show(&mut self, host: &mut dyn TouchEditHost) {
        self.save_touch_enable = host.get_cvar_float("touch_enable");

        host.cvar_set_value("touch_enable", 1.0);
        host.cvar_set_value("touch_in_menu", 1.0);
        host.client_cmd(false, "touch_enableedit");

        self.shown = true;
    }

    /// `CMenuTouchEdit::Hide()` (TouchEdit.cpp:55-62) дословно:
    /// восстановить `touch_enable`, `touch_in_menu=0`,
    /// `ClientCmd(FALSE, "touch_disableedit")`, затем
    /// `CMenuFramework::Hide()` (здесь — флаг `shown`).
    pub fn hide(&mut self, host: &mut dyn TouchEditHost) {
        host.cvar_set_value("touch_enable", self.save_touch_enable);
        host.cvar_set_value("touch_in_menu", 0.0);
        host.client_cmd(false, "touch_disableedit");

        self.shown = false;
    }

    /// `CMenuTouchEdit::DrawAnimation()` (TouchEdit.cpp:64-67): `return true;`
    pub fn draw_animation(&self) -> bool {
        true
    }

    /// `CMenuTouchEdit::Draw()` (TouchEdit.cpp:74-81) дословно:
    /// если `touch_in_menu` ещё не выставлен движком редактора — скрыться
    /// и перечитать список touch-кнопок; иначе ничего не рисовать
    /// (движок рисует редактор сам). `!GetCvarFloat(..)` в C для `float`
    /// — проверка на `0.0` (`NaN != 0.0`, как и в C).
    pub fn draw(&mut self, host: &mut dyn TouchEditHost) {
        if host.get_cvar_float("touch_in_menu") == 0.0 {
            self.hide(host);
            host.touch_buttons_get_button_list();
        }
    }

    /// `CMenuTouchEdit::KeyDown(int key)` (TouchEdit.cpp:88-97) дословно:
    /// на Escape (`UI::Key::IsEscape`) — `Hide()`, `PlayLocalSound(uiSoundOut)`,
    /// `return true`; все прочие клавиши не обрабатываются (`return false`).
    pub fn key_down(&mut self, key: i32, host: &mut dyn TouchEditHost) -> bool {
        if is_escape(key) {
            self.hide(host);
            host.play_local_sound(UI_SOUND_OUT);
            return true;
        }
        false
    }

    /// Значение `saveTouchEnable` (private в C++): сохранённый при `Show`
    /// `touch_enable` (до первого `Show` — `0.0`).
    pub fn save_touch_enable(&self) -> f32 {
        self.save_touch_enable
    }

    pub fn is_shown(&self) -> bool {
        self.shown
    }
}

/// `static CMenuTouchEdit uiTouchEdit;` (TouchEdit.cpp:42) — глобальный
/// экземпляр меню. В Rust — `OnceLock<Mutex<..>>` (zero deps, std).
pub fn ui_touch_edit() -> &'static std::sync::Mutex<CMenuTouchEdit> {
    static UI_TOUCH_EDIT: std::sync::OnceLock<std::sync::Mutex<CMenuTouchEdit>> =
        std::sync::OnceLock::new();
    UI_TOUCH_EDIT.get_or_init(|| std::sync::Mutex::new(CMenuTouchEdit::new()))
}

/*
=================
UI_TouchEdit_Precache
=================
*/
/// `UI_TouchEdit_Precache` (TouchEdit.cpp:104-107): тело пустое.
pub fn ui_touch_edit_precache() {}

/// `UI_TouchEdit_Menu` (TouchEdit.cpp:114-117): `uiTouchEdit.Show();` —
/// здесь для переданного экземпляра (глобальный `ui_touch_edit()` —
/// та же семантика через lock у вызывающего).
pub fn ui_touch_edit_menu(
    menu: &mut CMenuTouchEdit,
    host: &mut dyn TouchEditHost,
) {
    menu.show(host);
}

/// dedup: `CMenuEntry` + `ADD_MENU(menu_touchedit, UI_TouchEdit_Precache,
/// UI_TouchEdit_Menu)` (`BaseMenu.h`) — регистрация команды меню;
/// сам список `CMenuEntry` принадлежит общему крейту меню.
pub struct MenuEntry {
    /// Команда (`#cmd` в макросе).
    pub cmd: &'static str,
    pub precache: fn(),
    pub show: fn(&mut CMenuTouchEdit, &mut dyn TouchEditHost),
}

/// `ADD_MENU( menu_touchedit, UI_TouchEdit_Precache, UI_TouchEdit_Menu );`
pub const MENU_TOUCHEDIT: MenuEntry = MenuEntry {
    cmd: "menu_touchedit",
    precache: ui_touch_edit_precache,
    show: ui_touch_edit_menu,
};

#[cfg(test)]
mod tests {
    use super::*;

    /// Записывающий хост: фиксирует каждый внешний вызов по порядку,
    /// cvar-ы ведёт как простые float-поля.
    #[derive(Debug, Default)]
    struct RecordingHost {
        touch_enable: f32,
        touch_in_menu: f32,
        calls: Vec<String>,
    }

    impl RecordingHost {
        fn new(touch_enable: f32, touch_in_menu: f32) -> Self {
            Self { touch_enable, touch_in_menu, calls: Vec::new() }
        }
    }

    impl TouchEditHost for RecordingHost {
        fn get_cvar_float(&mut self, name: &str) -> f32 {
            self.calls.push(format!("get:{name}"));
            match name {
                "touch_enable" => self.touch_enable,
                "touch_in_menu" => self.touch_in_menu,
                _ => 0.0,
            }
        }
        fn cvar_set_value(&mut self, name: &str, value: f32) {
            self.calls.push(format!("set:{name}={value}"));
            match name {
                "touch_enable" => self.touch_enable = value,
                "touch_in_menu" => self.touch_in_menu = value,
                _ => {}
            }
        }
        fn client_cmd(&mut self, execute_now: bool, cmd: &str) {
            self.calls.push(format!("client_cmd:{execute_now}:{cmd}"));
        }
        fn play_local_sound(&mut self, sound: &str) {
            self.calls.push(format!("sound:{sound}"));
        }
        fn touch_buttons_get_button_list(&mut self) {
            self.calls.push("get_button_list".to_owned());
        }
    }

    #[test]
    fn ctor_defaults_match_static_zero_init() {
        let menu = CMenuTouchEdit::new();
        assert_eq!(menu.name, "CMenuTouchEdit");
        assert_eq!(menu.save_touch_enable(), 0.0);
        assert!(!menu.is_shown());
        assert_eq!(CMenuTouchEdit::default(), menu);
    }

    #[test]
    fn show_saves_touch_enable_then_enables_editor_in_c_order() {
        let mut host = RecordingHost::new(0.0, 0.0);
        let mut menu = CMenuTouchEdit::new();
        menu.show(&mut host);

        assert_eq!(menu.save_touch_enable(), 0.0);
        assert!(menu.is_shown());
        assert_eq!(host.touch_enable, 1.0);
        assert_eq!(host.touch_in_menu, 1.0);
        assert_eq!(
            host.calls,
            vec![
                "get:touch_enable".to_owned(),
                "set:touch_enable=1".to_owned(),
                "set:touch_in_menu=1".to_owned(),
                "client_cmd:false:touch_enableedit".to_owned(),
            ]
        );
    }

    #[test]
    fn show_twice_resaves_current_value_like_cpp_no_guard() {
        // В C++ гарда от повторного Show нет: второй save берёт уже выставленный 1.
        let mut host = RecordingHost::new(0.5, 0.0);
        let mut menu = CMenuTouchEdit::new();
        menu.show(&mut host);
        assert_eq!(menu.save_touch_enable(), 0.5);
        menu.show(&mut host);
        assert_eq!(menu.save_touch_enable(), 1.0);
    }

    #[test]
    fn hide_restores_saved_touch_enable_in_c_order() {
        let mut host = RecordingHost::new(0.0, 0.0);
        let mut menu = CMenuTouchEdit::new();
        menu.show(&mut host);
        host.calls.clear();

        menu.hide(&mut host);
        assert_eq!(menu.save_touch_enable(), 0.0);
        assert!(!menu.is_shown());
        assert_eq!(host.touch_enable, 0.0);
        assert_eq!(host.touch_in_menu, 0.0);
        assert_eq!(
            host.calls,
            vec![
                "set:touch_enable=0".to_owned(),
                "set:touch_in_menu=0".to_owned(),
                "client_cmd:false:touch_disableedit".to_owned(),
            ]
        );

        // Сохранённое ненулевое значение восстанавливается как есть.
        let mut host = RecordingHost::new(0.25, 0.0);
        let mut menu = CMenuTouchEdit::new();
        menu.show(&mut host);
        menu.hide(&mut host);
        assert_eq!(host.touch_enable, 0.25);
    }

    #[test]
    fn hide_without_show_restores_zero_default_like_static() {
        let mut host = RecordingHost::new(1.0, 1.0);
        let mut menu = CMenuTouchEdit::new();
        menu.hide(&mut host);
        assert_eq!(host.touch_enable, 0.0);
        assert_eq!(host.touch_in_menu, 0.0);
        assert!(!menu.is_shown());
    }

    #[test]
    fn draw_animation_always_true() {
        let menu = CMenuTouchEdit::new();
        assert!(menu.draw_animation());
    }

    #[test]
    fn draw_with_touch_in_menu_set_is_noop_besides_get() {
        let mut host = RecordingHost::new(1.0, 1.0);
        let mut menu = CMenuTouchEdit::new();
        menu.show(&mut host);
        host.calls.clear();

        menu.draw(&mut host);
        assert!(menu.is_shown());
        assert_eq!(host.calls, vec!["get:touch_in_menu".to_owned()]);
    }

    #[test]
    fn draw_with_touch_in_menu_clear_hides_then_gets_button_list() {
        let mut host = RecordingHost::new(0.0, 0.0);
        let mut menu = CMenuTouchEdit::new();
        menu.show(&mut host);
        host.touch_in_menu = 0.0; // движок редактора снял флаг
        host.calls.clear();

        menu.draw(&mut host);
        assert!(!menu.is_shown());
        assert_eq!(
            host.calls,
            vec![
                "get:touch_in_menu".to_owned(),
                "set:touch_enable=0".to_owned(),
                "set:touch_in_menu=0".to_owned(),
                "client_cmd:false:touch_disableedit".to_owned(),
                "get_button_list".to_owned(),
            ]
        );
    }

    #[test]
    fn key_down_escape_hides_plays_sound_out_and_returns_true() {
        let mut host = RecordingHost::new(0.0, 0.0);
        let mut menu = CMenuTouchEdit::new();
        menu.show(&mut host);
        host.calls.clear();

        assert!(menu.key_down(K_ESCAPE, &mut host));
        assert!(!menu.is_shown());
        assert_eq!(
            host.calls,
            vec![
                "set:touch_enable=0".to_owned(),
                "set:touch_in_menu=0".to_owned(),
                "client_cmd:false:touch_disableedit".to_owned(),
                format!("sound:{UI_SOUND_OUT}"),
            ]
        );
    }

    #[test]
    fn key_down_b_button_is_escape_and_other_keys_pass_through() {
        let mut host = RecordingHost::new(0.0, 0.0);
        let mut menu = CMenuTouchEdit::new();
        menu.show(&mut host);
        host.calls.clear();

        assert!(!menu.key_down(13, &mut host)); // K_ENTER
        assert!(!menu.key_down(32, &mut host)); // K_SPACE
        assert!(!menu.key_down(0, &mut host));
        assert!(host.calls.is_empty());
        assert!(menu.is_shown());

        // K_B_BUTTON=K_AUX2 — Escape по IsEscape из Utils.h (FWGS extension).
        assert!(menu.key_down(K_B_BUTTON, &mut host));
        assert!(!menu.is_shown());
    }

    #[test]
    fn precache_is_empty_like_cpp() {
        ui_touch_edit_precache();
        (MENU_TOUCHEDIT.precache)();
    }

    #[test]
    fn menu_entry_registers_menu_touchedit_and_shows() {
        assert_eq!(MENU_TOUCHEDIT.cmd, "menu_touchedit");
        let mut host = RecordingHost::new(0.0, 0.0);
        let mut menu = CMenuTouchEdit::new();
        (MENU_TOUCHEDIT.show)(&mut menu, &mut host);
        assert!(menu.is_shown());
        assert_eq!(host.touch_enable, 1.0);

        let mut menu = CMenuTouchEdit::new();
        ui_touch_edit_menu(&mut menu, &mut host);
        assert!(menu.is_shown());
    }

    #[test]
    fn global_static_starts_hidden_with_zero_saved() {
        let guard = ui_touch_edit().lock().unwrap();
        assert_eq!(guard.name, "CMenuTouchEdit");
        assert!(!guard.is_shown());
        assert_eq!(guard.save_touch_enable(), 0.0);
    }

    #[test]
    fn constants_match_cpp_headers() {
        assert_eq!(K_ESCAPE, 27);
        assert_eq!(K_B_BUTTON, 208); // K_AUX2, engine/keydefs.h:91-92
        assert_eq!(UI_SOUND_OUT, "media/launch_dnmenu1.wav");
        assert!(is_escape(K_ESCAPE));
        assert!(is_escape(K_B_BUTTON));
        assert!(!is_escape(13));
    }
}
