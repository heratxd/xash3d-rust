//! Порт `xash3d/mainui/menus/Multiplayer.cpp` (118 строк) —
//! `CMenuMultiplayer : CMenuFramework` + `UI_MultiPlayer_Precache` +
//! `UI_MultiPlayer_Menu` (`ADD_MENU(menu_multiplayer, …)`).
//!
//! REAL-логика файла:
//! - [`CMenuMultiplayer::init`] (`_Init`): background, баннер
//!   [`ART_BANNER`], кнопки Internet / LAN / Customize / Controls / Done
//!   (все [`QMF_NOTIFY`]; закомментированная в C++ кнопка Spectate не
//!   добавляется — как и в оригинале), настройка `msgBox`
//!   ([`YES_NO_MESSAGE`], OK/Cancel, [`HighlightChoice::HIGHLIGHT_YES`],
//!   `Link(this)`), колбэки positive/negative.
//! - `AskPredictEnable()` — показ msgBox.
//! - `onPositive`: `cl_predict=1`, `menu_mp_firsttime=0`, затем
//!   `UI_PlayerIntroduceDialog_Show(&uiMultiPlayer)`.
//! - `onNegative`: `menu_mp_firsttime=0`, затем тот же диалог.
//! - [`ui_multiplayer_menu`]: при `GAME_SINGLEPLAYER_ONLY` — ранний
//!   return; иначе `Show()`, затем если `menu_mp_firsttime && !cl_predict`
//!   — спросить про prediction, `else if !CheckIsNameValid(name)` —
//!   показать introduce-диалог (else-if: при первом условии имя не
//!   проверяется).
//! - [`ui_multiplayer_precache`]: `PIC_Load(ART_BANNER)`.
//!
//! Интегратору: всё движковое/фреймворковое — локальные минимальные
//! типы и трейт, помечены `dedup` (реальные живут в
//! `mainui/Primitive.h`, `mainui/BtnsBMPTable.h`, `mainui/BaseMenu.h`,
//! `mainui/Framework.h`, `mainui/controls/YesNoMessageBox.h`,
//! `mainui/menus/PlayerIntroduceDialog.h`, `mainui/Utils.h`):
//! [`MultiplayerEngine`] (gamemode, cvars, `PIC_Load`, проверка имени,
//! показ introduce-диалога), [`GameMode`], [`EDefaultBtns`],
//! [`HighlightChoice`]. `L(...)` (локализация) в Rust — строка-ключ
//! как есть, резолвит интегратор. Статический `uiMultiPlayer` и
//! регистрация `ADD_MENU` — у интегратора (см. NEEDS).

#![allow(non_camel_case_types, non_snake_case, dead_code)]

// ===================== dedup: константы =====================

/// C: `#define ART_BANNER "gfx/shell/head_multi"`.
pub const ART_BANNER: &str = "gfx/shell/head_multi";

/// dedup: `QMF_NOTIFY = BIT(9)` (`Primitive.h`) — у всех кнопок меню.
pub const QMF_NOTIFY: u32 = 1 << 9;
/// dedup: `QMF_GRAYED = BIT(1)` (`Primitive.h`) — нужен только
/// закомментированной кнопке Spectate в оригинале.
pub const QMF_GRAYED: u32 = 1 << 1;

/// C: `ADD_MENU( menu_multiplayer, …)` — имя регистрации меню.
pub const MENU_MULTIPLAYER_NAME: &str = "menu_multiplayer";

/// C: текст `msgBox.SetMessage(L("It is recomended …"))` — дословно,
/// включая опечатку `recomended` и код цвета `^5`.
pub const YES_NO_MESSAGE: &str = "It is recomended to enable client movement prediction.\nPress OK to enable it now or enable it later in ^5(Multiplayer/Customize)";

/// dedup: `GAME_*` из `Primitive.h` (enum без имени, `gMenu.m_gameinfo.gamemode`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GameMode {
    #[default]
    GAME_NORMAL = 0,
    GAME_SINGLEPLAYER_ONLY = 1,
    GAME_MULTIPLAYER_ONLY = 2,
}

/// dedup: `EDefaultBtns` из `BtnsBMPTable.h` — только картинки,
/// используемые этим файлом (+ Spectate из закомментированной строки),
/// значения — порядковый номер в исходном enum.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum EDefaultBtns {
    #[default]
    PC_CANCEL = 14,
    PC_CONTROLS = 18,
    PC_DONE = 19,
    PC_OK = 22,
    PC_INET_GAME = 28,
    PC_LAN_GAME = 30,
    PC_CUSTOMIZE = 31,
    /// Закомментированная в C++ кнопка Spectate (`PC_SPECTATE_GAMES`).
    PC_SPECTATE_GAMES = 70,
}

/// dedup: `CMenuYesNoMessageBox::EHighlight` из `YesNoMessageBox.h`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum HighlightChoice {
    #[default]
    NO_HIGHLIGHT = 0,
    HIGHLIGHT_YES = 1,
    HIGHLIGHT_NO = 2,
}

// ===================== dedup: трейт движка =====================

/// dedup: движковая половина зависимостей файла — `gMenu.m_gameinfo.gamemode`,
/// `EngFuncs::{GetCvarFloat, GetCvarString, CvarSetValue, PIC_Load}`,
/// `UI::Names::CheckIsNameValid`, `UI_PlayerIntroduceDialog_Show`.
/// Сеттеры по умолчанию — no-op (stub-приёмник); чтения интегратор
/// обязан определить. `show_player_introduce_dialog` вызывается с
/// подразумеваемым caller'ом `&uiMultiPlayer`.
pub trait MultiplayerEngine {
    /// C: `gMenu.m_gameinfo.gamemode`.
    fn game_mode(&mut self) -> GameMode {
        GameMode::GAME_NORMAL
    }
    /// C: `EngFuncs::GetCvarFloat(name)`.
    fn get_cvar_float(&mut self, _name: &str) -> f32 {
        0.0
    }
    /// C: `EngFuncs::GetCvarString(name)`.
    fn get_cvar_string(&mut self, _name: &str) -> String {
        String::new()
    }
    /// C: `EngFuncs::CvarSetValue(name, value)`.
    fn cvar_set_value(&mut self, _name: &str, _value: f32) {}
    /// C: `EngFuncs::PIC_Load(path)`.
    fn pic_load(&mut self, _path: &str) {}
    /// C: `UI::Names::CheckIsNameValid(name)` (`Utils.cpp`, не этот файл).
    fn check_is_name_valid(&mut self, _name: &str) -> bool {
        true
    }
    /// C: `UI_PlayerIntroduceDialog_Show(&uiMultiPlayer)`.
    fn show_player_introduce_dialog(&mut self) {}
}

/// Stub-приёмник движка: gamemode normal, cvar-float 0, имя валидно —
/// `ui_multiplayer_menu` просто показывает меню и ничего не спрашивает.
pub struct NullEngine;

impl MultiplayerEngine for NullEngine {}

// ===================== кнопки / элементы меню =====================

/// dedup: чем кнопка открывает меню в C++. Хранение указателя на
/// `UI_*_Menu`/`Hide` — за фреймворком интегратора; здесь — тег
/// целевого колбэка в исходном порядке.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MenuButtonAction {
    /// C: `UI_InternetGames_Menu`.
    InternetGames,
    /// C: `UI_LanGame_Menu`.
    LanGame,
    /// C: `UI_PlayerSetup_Menu`.
    PlayerSetup,
    /// C: `UI_Controls_Menu`.
    Controls,
    /// C: `VoidCb(&CMenuMultiplayer::Hide)` — кнопка Done.
    Hide,
}

/// dedup: параметры `AddButton(label, status, pic, callback, flags)`
/// (фреймворк `CMenuFramework`). `label`/`status_text` — ключи `L(...)` как есть.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ButtonSpec {
    pub label: &'static str,
    pub status_text: &'static str,
    pub pic: EDefaultBtns,
    pub action: MenuButtonAction,
    pub flags: u32,
}

/// Элемент, добавленный в меню (`AddItem`): background-пикча фреймворка,
/// баннер и кнопки — в порядке `_Init`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuItem {
    /// C: `AddItem(background)` (dedup: картинка фона фреймворка).
    Background,
    /// C: `banner.SetPicture(ART_BANNER); AddItem(banner)`.
    Banner(String),
    /// C: `AddButton(…)`.
    Button(ButtonSpec),
}

// ===================== msgBox (dedup-состояние) =====================

/// dedup: состояние `CMenuYesNoMessageBox msgBox` в объёме, нужном
/// этому файлу (SetMessage/SetPositiveButton/SetNegativeButton/
/// HighlightChoice/Show/Link). Реальный виджет с draw/key — у
/// интегратора (батч YesNoMessageBox); `bAutoHide=true` по умолчанию
/// там: hide происходит ДО колбэка positive/negative — так же
/// делают [`CMenuMultiplayer::on_msg_box_positive`] /
/// [`CMenuMultiplayer::on_msg_box_negative`] ниже.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YesNoMessageBoxState {
    pub message: String,
    pub positive_label: String,
    pub positive_pic: EDefaultBtns,
    pub negative_label: String,
    pub negative_pic: EDefaultBtns,
    pub highlight: HighlightChoice,
    /// C: `msgBox.Show()` / `Hide()` — видимость окна.
    pub visible: bool,
    /// C: `msgBox.Link(this)` — залинковано на это меню.
    pub linked: bool,
}

impl Default for YesNoMessageBoxState {
    /// Как конструктор/`_Init` оригинала до настроек этого файла:
    /// OK/`PC_OK`, Cancel/`PC_CANCEL` (`YesNoMessageBox.cpp:76`), без подсветки.
    fn default() -> Self {
        Self {
            message: String::new(),
            positive_label: String::new(),
            positive_pic: EDefaultBtns::PC_OK,
            negative_label: String::new(),
            negative_pic: EDefaultBtns::PC_CANCEL,
            highlight: HighlightChoice::NO_HIGHLIGHT,
            visible: false,
            linked: false,
        }
    }
}

impl YesNoMessageBoxState {
    pub fn new() -> Self {
        Self::default()
    }
    /// C: `SetMessage(msg)`.
    pub fn set_message(&mut self, msg: &str) {
        self.message = msg.to_owned();
    }
    /// C: `SetPositiveButton(msg, buttonPic)` (extrawidth=0).
    pub fn set_positive_button(&mut self, msg: &str, pic: EDefaultBtns) {
        self.positive_label = msg.to_owned();
        self.positive_pic = pic;
    }
    /// C: `SetNegativeButton(msg, buttonPic)` (extrawidth=0).
    pub fn set_negative_button(&mut self, msg: &str, pic: EDefaultBtns) {
        self.negative_label = msg.to_owned();
        self.negative_pic = pic;
    }
    /// C: `HighlightChoice(ch)`.
    pub fn highlight_choice(&mut self, ch: HighlightChoice) {
        self.highlight = ch;
    }
    /// C: `Show()`.
    pub fn show(&mut self) {
        self.visible = true;
    }
    /// C: `Hide()`.
    pub fn hide(&mut self) {
        self.visible = false;
    }
    /// C: `Link(this)`.
    pub fn link(&mut self) {
        self.linked = true;
    }
}

// ===================== CMenuMultiplayer =====================

/// C: `class CMenuMultiplayer : public CMenuFramework`.
/// Поля базы (`background`, `banner`, составленный список items,
/// видимость окна) сплющены сюда; статический экземпляр
/// `uiMultiPlayer` держит интегратор.
pub struct CMenuMultiplayer {
    /// C: `CMenuFramework("CMenuMultiplayer")` — имя окна фреймворка.
    pub sz_name: String,
    /// Элементы в порядке добавления (`_Init`).
    pub items: Vec<MenuItem>,
    /// C: `CMenuYesNoMessageBox msgBox` (dedup-состояние, см. выше).
    pub msg_box: YesNoMessageBoxState,
    shown: bool,
}

impl CMenuMultiplayer {
    /// C: `CMenuMultiplayer::CMenuMultiplayer()` — только имя базы;
    /// содержимое ставит `_Init` при первом показе (фреймворк).
    pub fn new() -> Self {
        Self {
            sz_name: "CMenuMultiplayer".to_owned(),
            items: Vec::new(),
            msg_box: YesNoMessageBoxState::new(),
            shown: false,
        }
    }

    /// C: `CMenuMultiplayer::_Init()`. Вызывается однократно
    /// фреймворком (как в C++: повторный вызов задвоил бы items —
    /// здесь то же поведение, без очистки).
    pub fn init(&mut self) {
        self.items.push(MenuItem::Background);

        self.items.push(MenuItem::Banner(ART_BANNER.to_owned()));

        // Spectate в оригинале закомментирован — не добавляется.
        self.add_button(ButtonSpec {
            label: "Internet game",
            status_text: "View list of a game internet servers and join the one of your choice",
            pic: EDefaultBtns::PC_INET_GAME,
            action: MenuButtonAction::InternetGames,
            flags: QMF_NOTIFY,
        });
        self.add_button(ButtonSpec {
            label: "LAN game",
            status_text: "Set up the game on the local area network",
            pic: EDefaultBtns::PC_LAN_GAME,
            action: MenuButtonAction::LanGame,
            flags: QMF_NOTIFY,
        });
        self.add_button(ButtonSpec {
            label: "GameUI_GameMenu_Customize",
            status_text: "Choose your player name, and select visual options for your character",
            pic: EDefaultBtns::PC_CUSTOMIZE,
            action: MenuButtonAction::PlayerSetup,
            flags: QMF_NOTIFY,
        });
        self.add_button(ButtonSpec {
            label: "Controls",
            status_text: "Change keyboard and mouse settings",
            pic: EDefaultBtns::PC_CONTROLS,
            action: MenuButtonAction::Controls,
            flags: QMF_NOTIFY,
        });
        self.add_button(ButtonSpec {
            label: "Done",
            status_text: "Go back to the Main menu",
            pic: EDefaultBtns::PC_DONE,
            action: MenuButtonAction::Hide,
            flags: QMF_NOTIFY,
        });

        self.msg_box.set_message(YES_NO_MESSAGE);
        self.msg_box.set_positive_button("GameUI_OK", EDefaultBtns::PC_OK);
        self.msg_box.set_negative_button("GameUI_Cancel", EDefaultBtns::PC_CANCEL);
        self.msg_box.highlight_choice(HighlightChoice::HIGHLIGHT_YES);

        // Колбэки SET_EVENT_MULTI(onPositive/onNegative) живут
        // методами on_msg_box_positive/on_msg_box_negative ниже:
        // фреймворк YesNoMessageBox (dedup) вызывает их при нажатии
        // Yes/No (сначала bAutoHide-hide, как в YesNoMessageBox.cpp).
        self.msg_box.link();
    }

    fn add_button(&mut self, spec: ButtonSpec) {
        self.items.push(MenuItem::Button(spec));
    }

    /// Все кнопки меню в порядке `_Init` (без background/banner).
    pub fn buttons(&self) -> Vec<&ButtonSpec> {
        self.items
            .iter()
            .filter_map(|i| match i {
                MenuItem::Button(b) => Some(b),
                _ => None,
            })
            .collect()
    }

    /// Картинка баннера, если `_Init` уже отработал.
    pub fn banner_picture(&self) -> Option<&str> {
        self.items.iter().find_map(|i| match i {
            MenuItem::Banner(p) => Some(p.as_str()),
            _ => None,
        })
    }

    // ---------- сплющенная база CMenuFramework (минимум) ----------

    /// C: `CMenuFramework::Show()` (dedup: видимость окна).
    pub fn show(&mut self) {
        self.shown = true;
    }
    /// C: `CMenuFramework::Hide()` — цель кнопки Done.
    pub fn hide(&mut self) {
        self.shown = false;
    }
    pub fn is_shown(&self) -> bool {
        self.shown
    }

    /// C: `AskPredictEnable() { msgBox.Show(); }`.
    pub fn ask_predict_enable(&mut self) {
        self.msg_box.show();
    }

    /// C: тело `SET_EVENT_MULTI(msgBox.onPositive, {…})` в `_Init`.
    /// Hide перед этим — `bAutoHide` в диспатче YesNoMessageBox
    /// (dedup, интегратор), здесь отражён как сброс `visible`.
    /// Порядок вызовов движка — как в оригинале.
    pub fn on_msg_box_positive(&mut self, engine: &mut dyn MultiplayerEngine) {
        self.msg_box.hide();
        engine.cvar_set_value("cl_predict", 1.0);
        engine.cvar_set_value("menu_mp_firsttime", 0.0);
        engine.show_player_introduce_dialog();
    }

    /// C: тело `SET_EVENT_MULTI(msgBox.onNegative, {…})` в `_Init`.
    /// `cl_predict` НЕ трогается.
    pub fn on_msg_box_negative(&mut self, engine: &mut dyn MultiplayerEngine) {
        self.msg_box.hide();
        engine.cvar_set_value("menu_mp_firsttime", 0.0);
        engine.show_player_introduce_dialog();
    }
}

impl Default for CMenuMultiplayer {
    fn default() -> Self {
        Self::new()
    }
}

// ===================== свободные функции файла =====================

/// Чем закончился [`ui_multiplayer_menu`] (для тестов/диагностики;
/// в C++ это просто побочные эффекты Show/dialog).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MenuEntryOutcome {
    /// `gamemode == GAME_SINGLEPLAYER_ONLY` — ранний return, меню не показано.
    BlockedSingleplayerOnly,
    /// Меню показано и спросили про `cl_predict` (первая ветка).
    ShownPredictPrompt,
    /// Меню показано, имя невалидно — introduce-диалог (вторая ветка).
    ShownPlayerIntroduce,
    /// Меню показано, вопросов нет.
    ShownPlain,
}

/// C: `UI_MultiPlayer_Precache() { EngFuncs::PIC_Load(ART_BANNER); }`.
pub fn ui_multiplayer_precache(engine: &mut dyn MultiplayerEngine) {
    engine.pic_load(ART_BANNER);
}

/// C: `UI_MultiPlayer_Menu()`. `menu` — тот самый `uiMultiPlayer`
/// у интегратора; условие-истина cvar — `GetCvarFloat(...) != 0.0`
/// (C++ truthiness), короткое замыкание else-if сохранено.
pub fn ui_multiplayer_menu(
    menu: &mut CMenuMultiplayer,
    engine: &mut dyn MultiplayerEngine,
) -> MenuEntryOutcome {
    if engine.game_mode() == GameMode::GAME_SINGLEPLAYER_ONLY {
        return MenuEntryOutcome::BlockedSingleplayerOnly;
    }

    menu.show();

    if engine.get_cvar_float("menu_mp_firsttime") != 0.0
        && engine.get_cvar_float("cl_predict") == 0.0
    {
        menu.ask_predict_enable();
        MenuEntryOutcome::ShownPredictPrompt
    } else {
        // else-if из C++: имя читается только здесь (не в первой ветке).
        let name = engine.get_cvar_string("name");
        if !engine.check_is_name_valid(&name) {
            engine.show_player_introduce_dialog();
            MenuEntryOutcome::ShownPlayerIntroduce
        } else {
            MenuEntryOutcome::ShownPlain
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// Записывающий движок: журнал вызовов + счётчики чтений имён/cvar.
    #[derive(Default)]
    struct Rec {
        log: Vec<String>,
        floats: HashMap<String, f32>,
        strings: HashMap<String, String>,
        gamemode: GameMode,
        name_valid: bool,
        name_valid_calls: usize,
        get_string_calls: Vec<String>,
    }

    impl Rec {
        fn with_floats(pairs: &[(&str, f32)]) -> Self {
            let mut r = Self::default();
            r.name_valid = true;
            for (k, v) in pairs {
                r.floats.insert(k.to_string(), *v);
            }
            r
        }
    }

    impl MultiplayerEngine for Rec {
        fn game_mode(&mut self) -> GameMode {
            self.gamemode
        }
        fn get_cvar_float(&mut self, name: &str) -> f32 {
            *self.floats.get(name).unwrap_or(&0.0)
        }
        fn get_cvar_string(&mut self, name: &str) -> String {
            self.get_string_calls.push(name.to_owned());
            self.strings.get(name).cloned().unwrap_or_default()
        }
        fn cvar_set_value(&mut self, name: &str, value: f32) {
            self.log.push(format!("set:{name}={value}"));
        }
        fn pic_load(&mut self, path: &str) {
            self.log.push(format!("pic_load:{path}"));
        }
        fn check_is_name_valid(&mut self, name: &str) -> bool {
            self.name_valid_calls += 1;
            let _ = name;
            self.name_valid
        }
        fn show_player_introduce_dialog(&mut self) {
            self.log.push("introduce".to_owned());
        }
    }

    fn inited() -> CMenuMultiplayer {
        let mut m = CMenuMultiplayer::new();
        m.init();
        m
    }

    #[test]
    fn ctor_and_init_structure() {
        let m = CMenuMultiplayer::new();
        assert_eq!(m.sz_name, "CMenuMultiplayer");
        assert!(m.items.is_empty());
        assert!(!m.is_shown());

        let m = inited();
        assert_eq!(m.items.len(), 7); // background + banner + 5 кнопок
        assert_eq!(m.items[0], MenuItem::Background);
        assert_eq!(m.banner_picture(), Some(ART_BANNER));

        let buttons = m.buttons();
        assert_eq!(buttons.len(), 5);
        let labels: Vec<&str> = buttons.iter().map(|b| b.label).collect();
        assert_eq!(
            labels,
            ["Internet game", "LAN game", "GameUI_GameMenu_Customize", "Controls", "Done"]
        );
        assert_eq!(
            buttons.iter().map(|b| b.pic as i32).collect::<Vec<_>>(),
            vec![
                EDefaultBtns::PC_INET_GAME as i32,
                EDefaultBtns::PC_LAN_GAME as i32,
                EDefaultBtns::PC_CUSTOMIZE as i32,
                EDefaultBtns::PC_CONTROLS as i32,
                EDefaultBtns::PC_DONE as i32,
            ]
        );
        assert_eq!(
            buttons.iter().map(|b| b.action).collect::<Vec<_>>(),
            vec![
                MenuButtonAction::InternetGames,
                MenuButtonAction::LanGame,
                MenuButtonAction::PlayerSetup,
                MenuButtonAction::Controls,
                MenuButtonAction::Hide,
            ]
        );
        assert!(buttons.iter().all(|b| b.flags == QMF_NOTIFY));
        // закомментированный Spectate не добавлен
        assert!(!labels.contains(&"Spectate game"));
    }

    #[test]
    fn init_msgbox_config() {
        let m = inited();
        assert_eq!(m.msg_box.message, YES_NO_MESSAGE);
        assert!(YES_NO_MESSAGE.contains("recomended")); // опечатка оригинала
        assert!(YES_NO_MESSAGE.contains("^5(Multiplayer/Customize)"));
        assert_eq!(m.msg_box.positive_label, "GameUI_OK");
        assert_eq!(m.msg_box.positive_pic, EDefaultBtns::PC_OK);
        assert_eq!(m.msg_box.negative_label, "GameUI_Cancel");
        assert_eq!(m.msg_box.negative_pic, EDefaultBtns::PC_CANCEL);
        assert_eq!(m.msg_box.highlight, HighlightChoice::HIGHLIGHT_YES);
        assert!(m.msg_box.linked);
        assert!(!m.msg_box.visible);
    }

    #[test]
    fn precache_loads_banner() {
        let mut e = Rec::default();
        ui_multiplayer_precache(&mut e);
        assert_eq!(e.log, ["pic_load:gfx/shell/head_multi"]);
    }

    #[test]
    fn menu_blocked_in_singleplayer_only() {
        let mut m = inited();
        let mut e = Rec::with_floats(&[("menu_mp_firsttime", 1.0)]);
        e.gamemode = GameMode::GAME_SINGLEPLAYER_ONLY;
        e.name_valid = false;
        let out = ui_multiplayer_menu(&mut m, &mut e);
        assert_eq!(out, MenuEntryOutcome::BlockedSingleplayerOnly);
        assert!(!m.is_shown());
        assert!(!m.msg_box.visible);
        assert!(e.log.is_empty());
        assert_eq!(e.name_valid_calls, 0);
    }

    #[test]
    fn menu_firsttime_without_predict_asks_and_skips_name_check() {
        let mut m = inited();
        // cl_predict не задан => 0.0; имя невалидно — но else-if не достижим
        let mut e = Rec::with_floats(&[("menu_mp_firsttime", 1.0)]);
        e.name_valid = false;
        let out = ui_multiplayer_menu(&mut m, &mut e);
        assert_eq!(out, MenuEntryOutcome::ShownPredictPrompt);
        assert!(m.is_shown());
        assert!(m.msg_box.visible);
        assert_eq!(e.name_valid_calls, 0); // короткое замыкание else-if
        assert!(e.get_string_calls.is_empty());
        assert!(e.log.is_empty()); // диалог ещё не показан
    }

    #[test]
    fn menu_firsttime_with_predict_invalid_name_shows_introduce() {
        let mut m = inited();
        let mut e = Rec::with_floats(&[("menu_mp_firsttime", 1.0), ("cl_predict", 1.0)]);
        e.name_valid = false;
        e.strings.insert("name".to_owned(), "default".to_owned());
        let out = ui_multiplayer_menu(&mut m, &mut e);
        assert_eq!(out, MenuEntryOutcome::ShownPlayerIntroduce);
        assert!(m.is_shown());
        assert!(!m.msg_box.visible);
        assert_eq!(e.log, ["introduce"]);
        assert_eq!(e.get_string_calls, ["name"]);
    }

    #[test]
    fn menu_not_firsttime_invalid_name_shows_introduce() {
        let mut m = inited();
        let mut e = Rec::default(); // все cvar 0
        e.name_valid = false;
        let out = ui_multiplayer_menu(&mut m, &mut e);
        assert_eq!(out, MenuEntryOutcome::ShownPlayerIntroduce);
        assert_eq!(e.log, ["introduce"]);
    }

    #[test]
    fn menu_plain_when_name_valid() {
        let mut m = inited();
        let mut e = Rec::with_floats(&[("menu_mp_firsttime", 1.0), ("cl_predict", 1.0)]);
        e.name_valid = true;
        let out = ui_multiplayer_menu(&mut m, &mut e);
        assert_eq!(out, MenuEntryOutcome::ShownPlain);
        assert!(m.is_shown());
        assert!(!m.msg_box.visible);
        assert!(e.log.is_empty());
    }

    #[test]
    fn msgbox_positive_sets_predict_then_firsttime_then_introduce() {
        let mut m = inited();
        m.ask_predict_enable();
        assert!(m.msg_box.visible);
        let mut e = Rec::default();
        m.on_msg_box_positive(&mut e);
        assert!(!m.msg_box.visible); // bAutoHide до колбэка
        assert_eq!(
            e.log,
            ["set:cl_predict=1", "set:menu_mp_firsttime=0", "introduce"]
        );
    }

    #[test]
    fn msgbox_negative_never_touches_cl_predict() {
        let mut m = inited();
        m.ask_predict_enable();
        let mut e = Rec::default();
        m.on_msg_box_negative(&mut e);
        assert!(!m.msg_box.visible);
        assert_eq!(e.log, ["set:menu_mp_firsttime=0", "introduce"]);
        assert!(!e.log.iter().any(|s| s.contains("cl_predict")));
    }

    #[test]
    fn hide_done_action_state() {
        let mut m = inited();
        m.show();
        assert!(m.is_shown());
        m.hide(); // цель кнопки Done (PC_DONE/Hide)
        assert!(!m.is_shown());
    }

    #[test]
    fn registration_name_and_null_engine_plain_show() {
        assert_eq!(MENU_MULTIPLAYER_NAME, "menu_multiplayer");
        let mut m = inited();
        let out = ui_multiplayer_menu(&mut m, &mut NullEngine);
        assert_eq!(out, MenuEntryOutcome::ShownPlain);
        assert!(m.is_shown());
    }

    #[test]
    fn btns_discriminants_match_header() {
        // BtnsBMPTable.h: порядок enum с PC_NEW_GAME=0
        assert_eq!(EDefaultBtns::PC_CANCEL as i32, 14);
        assert_eq!(EDefaultBtns::PC_CONTROLS as i32, 18);
        assert_eq!(EDefaultBtns::PC_DONE as i32, 19);
        assert_eq!(EDefaultBtns::PC_OK as i32, 22);
        assert_eq!(EDefaultBtns::PC_INET_GAME as i32, 28);
        assert_eq!(EDefaultBtns::PC_LAN_GAME as i32, 30);
        assert_eq!(EDefaultBtns::PC_CUSTOMIZE as i32, 31);
        assert_eq!(GameMode::GAME_SINGLEPLAYER_ONLY as i32, 1);
        assert_eq!(HighlightChoice::HIGHLIGHT_YES as i32, 1);
        assert_eq!(QMF_NOTIFY, 1 << 9);
    }
}
