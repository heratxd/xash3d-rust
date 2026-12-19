//! Порт `xash3d/mainui/menus/NewGame.cpp` (145 строк) — меню выбора
//! сложности новой одиночной игры (`CMenuNewGame`).
//!
//! Оригинал целиком:
//! - `CMenuNewGame : CMenuFramework("CMenuNewGame")`, поля `msgBox`,
//!   `easyCallback`/`normCallback`/`hardCallback`, статичный экземпляр
//!   `uiNewGame` (cpp 30-47);
//! - `StartGameCb(skill)` (54-69): если `host_serverstate` truthy и
//!   `maxplayers > 1` — `HostEndGame("end of the game")`; далее строго
//!   в порядке `skill=<skill>`, `deathmatch=0`, `teamplay=0`,
//!   `pausable=1`, `maxplayers=1`, `coop=0`; `PlayBackgroundTrack(NULL,
//!   NULL)`; `ClientCmd(FALSE, "newgame\n")`;
//! - `ShowDialogCb(self, extra)` (71-77): `msgBox.onPositive =
//!   *(CEventCallback*)extra`, `msgBox.Show()` — родитель достаётся из
//!   `pSelf->Parent()`;
//! - `_Init()` (84-112): `AddItem(background)`, `AddItem(banner)`,
//!   `banner.SetPicture(ART_BANNER)`; `SET_EVENT` колбэков сложности
//!   1.0/2.0/3.0; три pic-кнопки (Easy/Medium/Hard) с `QMF_NOTIFY`, у
//!   каждой `onReleasedClActive = ShowDialogCb` и
//!   `pExtra = &<skill>Callback`; кнопка Cancel с `VoidCb(&Hide)`;
//!   `msgBox.SetMessage(L("StringsList_240"))`,
//!   `HighlightChoice(HIGHLIGHT_NO)`, `Link(this)`;
//! - `UI_NewGame_Precache` (119-122): `PIC_Load(ART_BANNER)`;
//! - `UI_NewGame_Menu` (129-144): multiplayer-only или нет GameDll —
//!   выход (short-circuit: `CheckGameDll()` не зовётся при
//!   multiplayer-only); под `#ifdef GFL_NOSKILLS` при флаге игры —
//!   `StartGameCb(1.0)` и выход; иначе `Show()`;
//! - `ADD_MENU(menu_newgame, Precache, Menu)` (145).
//!
//! Движковые зависимости вынесены в локальный трейт [`EngineFuncs`]
//! и минимальные типы с пометкой `dedup` — при сборке всего mainui
//! они схлопнутся с настоящими `EngFuncs`/`CMenuFramework`/
//! `CMenuPicButton`/`CMenuYesNoMessageBox`/`CEventCallback`/
//! `EDefaultBtns`/`GAMEINFO`. Наследование C++ заменено композицией:
//! [`MenuNewGame`] владеет минимальным [`MenuFramework`] вместо базы
//! `CMenuFramework`, а статичный `uiNewGame` — `thread_local!`
//! ([`with_ui_new_game`]).
//!
//! `L(...)` (Utils.h:146, «L means Localize!») в порте —
//! [`l`]-заглушка-тождество: хранятся ключи строк, реальный перевод
//! (`MenuStrings`) — NEEDS при интеграции.

use std::cell::RefCell;

// ---------------------------------------------------------------------
// Константы оригинала
// ---------------------------------------------------------------------

/// `ART_BANNER` (cpp 28).
pub const ART_BANNER: &str = "gfx/shell/head_newgame";
/// Сложности из `SET_EVENT` (cpp 91-93).
pub const SKILL_EASY: f32 = 1.0;
pub const SKILL_NORMAL: f32 = 2.0;
pub const SKILL_HARD: f32 = 3.0;
/// Текст `HostEndGame` (cpp 57).
pub const HOST_END_GAME_REASON: &str = "end of the game";
/// Команда запуска (cpp 68).
pub const NEWGAME_COMMAND: &str = "newgame\n";
/// dedup: `QMF_NOTIFY = BIT(9)` (Primitive.h:60).
pub const QMF_NOTIFY: u32 = 1 << 9;

// Ключи строк из `_Init` (cpp 95-109). Реальный текст даёт `L()` —
// здесь хранится сам ключ (см. [`l`]).
pub const STR_EASY: &str = "GameUI_Easy";
pub const STR_EASY_STATUS: &str = "StringsList_200";
pub const STR_MEDIUM: &str = "GameUI_Medium";
pub const STR_MEDIUM_STATUS: &str = "StringsList_201";
pub const STR_HARD: &str = "GameUI_Hard";
pub const STR_HARD_STATUS: &str = "StringsList_202";
pub const STR_CANCEL: &str = "GameUI_Cancel";
pub const STR_CANCEL_STATUS: &str = "Go back to the Main menu";
pub const STR_CONFIRM_MESSAGE: &str = "StringsList_240";

// ---------------------------------------------------------------------
// Минимальные типы (dedup). При интеграции заменить общими.
// ---------------------------------------------------------------------

/// dedup: `enum EDefaultBtns` в объёме этого файла (BtnsBMPTable.h:
/// `PC_EASY`=9, `PC_MEDIUM`=10, `PC_DIFFICULT`=11, `PC_CANCEL`=14).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum EDefaultBtns {
    Easy = 9,
    Medium = 10,
    Difficult = 11,
    Cancel = 14,
}
impl EDefaultBtns {
    pub fn as_i32(self) -> i32 {
        self as i32
    }
}
pub const PC_EASY: EDefaultBtns = EDefaultBtns::Easy;
pub const PC_MEDIUM: EDefaultBtns = EDefaultBtns::Medium;
pub const PC_DIFFICULT: EDefaultBtns = EDefaultBtns::Difficult;
pub const PC_CANCEL: EDefaultBtns = EDefaultBtns::Cancel;

/// dedup: режимы игры (Primitive.h:38-42).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum GameMode {
    #[default]
    Normal = 0,
    SingleplayerOnly = 1,
    MultiplayerOnly = 2,
}
pub const GAME_NORMAL: GameMode = GameMode::Normal;
pub const GAME_SINGLEPLAYER_ONLY: GameMode = GameMode::SingleplayerOnly;
pub const GAME_MULTIPLAYER_ONLY: GameMode = GameMode::MultiplayerOnly;

/// Флаг `GFL_NOSKILLS`. Ветка cpp 135-141 — под `#ifdef GFL_NOSKILLS`,
/// а в текущем дереве этот макрос нигде не определён (есть только
/// `GFL_NOMODELS` в `xash3d/common/gameinfo.h:19`), т.е. ветка
/// вырезана препроцессором. Порт сохраняет форму ветки за константой
/// [`GFL_NOSKILLS_ENABLED`] = `false`; значение бита — dedup-гипотеза
/// `1<<1`, проверить при интеграции (NEEDS).
pub const GFL_NOSKILLS: i32 = 1 << 1;
pub const GFL_NOSKILLS_ENABLED: bool = false;

/// dedup: срез `GAMEINFO` (`gMenu.m_gameinfo`), нужный этому файлу
/// (gameinfo.h:34,52): `gamemode`, `flags`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GameInfo {
    pub gamemode: GameMode,
    pub flags: i32,
}

/// dedup: `CMenuYesNoMessageBox::EHighlight` (YesNoMessageBox.h:39-43).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum Highlight {
    #[default]
    NoHighlight = 0,
    Yes = 1,
    No = 2,
}
pub const HIGHLIGHT_NO_HIGHLIGHT: Highlight = Highlight::NoHighlight;
pub const HIGHLIGHT_YES: Highlight = Highlight::Yes;
pub const HIGHLIGHT_NO: Highlight = Highlight::No;

/// dedup: вид колбэка `CEventCallback` (EventSystem.h:85-119) в объёме
/// этого файла. В C++ это union «указатель на функцию + pExtra»,
/// копируемый по значению; здесь — enum + опциональный `p_extra`
/// (для `ShowDialogCb` он указывает на колбэк сложности, cpp 102-104).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CallbackKind {
    /// `SET_EVENT(cb, StartGameCb(skill))` (cpp 91-93).
    StartGame { skill: f32 },
    /// `VoidCb(&CMenuNewGame::Hide)` (cpp 106).
    Hide,
    /// `ShowDialogCb` (cpp 71-77, 99-101); `p_extra` — колбэк сложности.
    ShowDialog,
}

/// dedup: `CEventCallback`. `None`-kind = пустой колбэк
/// (`operator bool` в C++ — false, EventSystem.h:93-103).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EventCallback {
    pub kind: Option<CallbackKind>,
    pub p_extra: Option<Box<EventCallback>>,
}
impl EventCallback {
    pub fn new(kind: CallbackKind) -> Self {
        Self {
            kind: Some(kind),
            p_extra: None,
        }
    }
    /// `SET_EVENT(cb, CMenuNewGame::StartGameCb(skill))`.
    pub fn start_game(skill: f32) -> Self {
        Self::new(CallbackKind::StartGame { skill })
    }
    /// `VoidCb(&CMenuNewGame::Hide)`.
    pub fn hide() -> Self {
        Self::new(CallbackKind::Hide)
    }
    /// Обработчик `onReleasedClActive = ShowDialogCb` с
    /// `pExtra = &<колбэк сложности>` (cpp 99-104).
    pub fn show_dialog(extra: EventCallback) -> Self {
        Self {
            kind: Some(CallbackKind::ShowDialog),
            p_extra: Some(Box::new(extra)),
        }
    }
    pub fn is_some(&self) -> bool {
        self.kind.is_some()
    }
    pub fn is_none(&self) -> bool {
        self.kind.is_none()
    }
    /// Сложность, если это `StartGame`-колбэк.
    pub fn start_game_skill(&self) -> Option<f32> {
        match self.kind {
            Some(CallbackKind::StartGame { skill }) => Some(skill),
            _ => None,
        }
    }
}

/// `L(szStr)` (Utils.h:146) — заглушечное тождество: возвращает ключ.
/// Реальная локализация (`MenuStrings`) — NEEDS при интеграции.
pub fn l(key: &str) -> &str {
    key
}

// ---------------------------------------------------------------------
// Трейт движковых зависимостей (dedup: EngFuncs).
// ---------------------------------------------------------------------

/// dedup: `EngFuncs` в объёме этого файла.
pub trait EngineFuncs {
    /// `EngFuncs::GetCvarFloat(name)` (cpp 56).
    fn get_cvar_float(&self, name: &str) -> f32;
    /// `EngFuncs::CvarSetValue(name, value)` (cpp 59-64).
    fn cvar_set_value(&mut self, name: &str, value: f32);
    /// `EngFuncs::HostEndGame(reason)` (cpp 57).
    fn host_end_game(&mut self, reason: &str);
    /// `EngFuncs::PlayBackgroundTrack(track, loopTrack)` (cpp 66).
    fn play_background_track(&mut self, track: Option<&str>, loop_track: Option<&str>);
    /// `EngFuncs::ClientCmd(execute_now, cmd)` (cpp 68; `FALSE`).
    fn client_cmd(&mut self, execute_now: bool, cmd: &str);
    /// `EngFuncs::CheckGameDll()` (cpp 132).
    fn check_game_dll(&self) -> bool;
    /// `EngFuncs::PIC_Load(path)` (cpp 121).
    fn pic_load(&mut self, path: &str);
}

// ---------------------------------------------------------------------
// Минимальный framework (dedup: CMenuFramework / CMenuPicButton /
// CMenuBannerBitmap / CMenuBackgroundBitmap).
// ---------------------------------------------------------------------

/// dedup: маркер `CMenuBackgroundBitmap` (BaseWindow.h:85) — поля
/// этому файлу не нужны, важен только факт `AddItem(background)`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BackgroundBitmap;

/// dedup: `CMenuBannerBitmap::SetPicture` (Bitmap.h:41-46): хранит
/// путь картинки; загрузка — движковая (см. `UI_NewGame_Precache`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BannerBitmap {
    pub picture: Option<String>,
}
impl BannerBitmap {
    pub fn set_picture(&mut self, pic: &str) {
        self.picture = Some(pic.to_owned());
    }
}

/// dedup: `CMenuPicButton` в объёме этого файла (PicButton.h):
/// имя/статус, картинка, флаги, оба обработчика отпускания.
#[derive(Clone, Debug, PartialEq)]
pub struct PicButton {
    pub sz_name: String,
    pub sz_status_text: String,
    pub picture: EDefaultBtns,
    pub i_flags: u32,
    /// `onReleased` из параметра `AddButton` (cpp 95-97, 106).
    pub on_released: EventCallback,
    /// `onReleasedClActive` (cpp 99-104); `None` у Cancel.
    pub on_released_cl_active: Option<EventCallback>,
}

/// Порядок items в холдере — для проверки `_Init` (cpp 86-106):
/// сначала background и banner, затем кнопки в порядке создания.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameworkItemKind {
    Background,
    Banner,
    Button(usize),
}

/// dedup: `CMenuFramework` минимум (Framework.h): база `MenuNewGame`,
/// имя из ctor (`"CMenuNewGame"`, cpp 33), `banner` (h:50), список
/// кнопок и `Show`/`Hide` базы (счётчики вместо настоящего стека окон).
#[derive(Clone, Debug, Default)]
pub struct MenuFramework {
    pub name: String,
    pub background: BackgroundBitmap,
    pub banner: BannerBitmap,
    pub items: Vec<FrameworkItemKind>,
    pub buttons: Vec<PicButton>,
    pub shown_count: usize,
    pub hidden_count: usize,
}
impl MenuFramework {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            ..Default::default()
        }
    }
    /// `AddItem(background)` (cpp 86).
    pub fn add_item_background(&mut self) {
        self.items.push(FrameworkItemKind::Background);
    }
    /// `AddItem(banner)` (cpp 87).
    pub fn add_item_banner(&mut self) {
        self.items.push(FrameworkItemKind::Banner);
    }
    /// `AddButton(szName, szStatus, pic, onReleased, iFlags)`
    /// (Framework.h:42-43) — минимум: запись кнопки + item в хвост.
    /// Возвращает индекс кнопки (аналог указателя `CMenuPicButton*`).
    pub fn add_button(
        &mut self,
        sz_name: &str,
        sz_status: &str,
        picture: EDefaultBtns,
        on_released: EventCallback,
        i_flags: u32,
    ) -> usize {
        let idx = self.buttons.len();
        self.buttons.push(PicButton {
            sz_name: sz_name.to_owned(),
            sz_status_text: sz_status.to_owned(),
            picture,
            i_flags,
            on_released,
            on_released_cl_active: None,
        });
        self.items.push(FrameworkItemKind::Button(idx));
        idx
    }
    pub fn button(&self, idx: usize) -> Option<&PicButton> {
        self.buttons.get(idx)
    }
    pub fn button_mut(&mut self, idx: usize) -> Option<&mut PicButton> {
        self.buttons.get_mut(idx)
    }
    /// `CMenuFramework::Show` — заглушка базы (см. NEEDS).
    pub fn show(&mut self) {
        self.shown_count += 1;
    }
    /// `Hide` кнопки Cancel (`VoidCb(&CMenuNewGame::Hide)`, cpp 106) —
    /// заглушка базы.
    pub fn hide(&mut self) {
        self.hidden_count += 1;
    }
}

/// dedup: `CMenuYesNoMessageBox` в объёме этого файла
/// (YesNoMessageBox.h:25-55): `SetMessage`, `HighlightChoice`,
/// `Link`, `onPositive`, `Show`. Семантика пульса кнопок при
/// `HighlightChoice` — YesNoMessageBox.cpp:187-198.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct YesNoMessageBox {
    /// Текст из `SetMessage` (`dlgMessage1.szName`, cpp 108).
    pub message: Option<String>,
    pub highlight: Highlight,
    pub yes_pulse: bool,
    pub no_pulse: bool,
    /// Родитель из `Link(this)` (BaseWindow.h:78-81: `m_pParent = h`);
    /// здесь — имя родителя-меню.
    pub linked_to: Option<String>,
    pub on_positive: EventCallback,
    pub on_negative: EventCallback,
    pub shown_count: usize,
}
impl YesNoMessageBox {
    pub fn new() -> Self {
        Self::default()
    }
    /// `SetMessage(msg)` (cpp 151-154).
    pub fn set_message(&mut self, msg: &str) {
        self.message = Some(msg.to_owned());
    }
    /// `HighlightChoice` (cpp 187-198): NO_HIGHLIGHT гасит оба пульса;
    /// HIGHLIGHT_YES/NO пульсирует только выбранную кнопку.
    pub fn highlight_choice(&mut self, choice: Highlight) {
        self.highlight = choice;
        match choice {
            Highlight::NoHighlight => {
                self.yes_pulse = false;
                self.no_pulse = false;
            }
            Highlight::Yes => {
                self.yes_pulse = true;
                self.no_pulse = false;
            }
            Highlight::No => {
                self.yes_pulse = false;
                self.no_pulse = true;
            }
        }
    }
    /// `Link(this)` (cpp 110; BaseWindow.h:78).
    pub fn link(&mut self, parent_name: &str) {
        self.linked_to = Some(parent_name.to_owned());
    }
    /// `Show()` (cpp 76) — заглушка базы.
    pub fn show(&mut self) {
        self.shown_count += 1;
    }
}
pub type CMenuYesNoMessageBox = YesNoMessageBox;

// ---------------------------------------------------------------------
// CMenuNewGame
// ---------------------------------------------------------------------

/// `CMenuNewGame : CMenuFramework` (cpp 30-45), композиция вместо
/// наследования: база — [`MenuFramework`] с именем `"CMenuNewGame"`.
pub struct MenuNewGame {
    pub framework: MenuFramework,
    pub msg_box: YesNoMessageBox,
    pub easy_callback: EventCallback,
    pub normal_callback: EventCallback,
    pub hard_callback: EventCallback,
}
pub type CMenuNewGame = MenuNewGame;

impl MenuNewGame {
    /// `CMenuNewGame() : CMenuFramework("CMenuNewGame")` (cpp 33).
    pub fn new() -> Self {
        Self {
            framework: MenuFramework::new("CMenuNewGame"),
            msg_box: YesNoMessageBox::new(),
            easy_callback: EventCallback::default(),
            normal_callback: EventCallback::default(),
            hard_callback: EventCallback::default(),
        }
    }

    /// `CMenuNewGame::StartGameCb(float skill)` (cpp 54-69) —
    /// статический метод оригинала, здесь свободная [`start_game_cb`]
    /// плюс этот враппер с тем же именем.
    pub fn start_game_cb(skill: f32, eng: &mut dyn EngineFuncs) {
        crate::start_game_cb(skill, eng);
    }

    /// `CMenuNewGame::ShowDialogCb(pSelf, pExtra)` (cpp 71-77):
    /// родитель — это само меню (в C++ — `pSelf->Parent()`), принимает
    /// указатель на колбэк сложности из `pExtra` вместо `pSelf`.
    pub fn show_dialog_cb(&mut self, extra: &EventCallback) {
        self.msg_box.on_positive = extra.clone();
        self.msg_box.show();
    }

    /// `CMenuNewGame::_Init()` (cpp 84-112), шаг за шагом в исходном
    /// порядке.
    pub fn init(&mut self) {
        self.framework.add_item_background();
        self.framework.add_item_banner();

        self.framework.banner.set_picture(ART_BANNER);

        // SET_EVENT(..., StartGameCb(1.0f / 2.0f / 3.0f)) (cpp 91-93).
        self.easy_callback = EventCallback::start_game(SKILL_EASY);
        self.normal_callback = EventCallback::start_game(SKILL_NORMAL);
        self.hard_callback = EventCallback::start_game(SKILL_HARD);

        let easy = self.framework.add_button(
            l(STR_EASY),
            l(STR_EASY_STATUS),
            PC_EASY,
            self.easy_callback.clone(),
            QMF_NOTIFY,
        );
        let norm = self.framework.add_button(
            l(STR_MEDIUM),
            l(STR_MEDIUM_STATUS),
            PC_MEDIUM,
            self.normal_callback.clone(),
            QMF_NOTIFY,
        );
        let hard = self.framework.add_button(
            l(STR_HARD),
            l(STR_HARD_STATUS),
            PC_DIFFICULT,
            self.hard_callback.clone(),
            QMF_NOTIFY,
        );

        // onReleasedClActive = ShowDialogCb для всех трёх; pExtra =
        // &<skill>Callback (cpp 99-104).
        for (idx, cb) in [
            (easy, self.easy_callback.clone()),
            (norm, self.normal_callback.clone()),
            (hard, self.hard_callback.clone()),
        ] {
            if let Some(btn) = self.framework.button_mut(idx) {
                btn.on_released_cl_active = Some(EventCallback::show_dialog(cb));
            }
        }

        self.framework.add_button(
            l(STR_CANCEL),
            l(STR_CANCEL_STATUS),
            PC_CANCEL,
            EventCallback::hide(),
            QMF_NOTIFY,
        );

        self.msg_box.set_message(l(STR_CONFIRM_MESSAGE));
        self.msg_box.highlight_choice(HIGHLIGHT_NO);
        let parent_name = self.framework.name.clone();
        self.msg_box.link(&parent_name);
    }

    /// `Show()` базы (cpp 143 зовёт `uiNewGame.Show()`).
    pub fn show(&mut self) {
        self.framework.show();
    }

    /// `Hide()` базы — цель `VoidCb(&CMenuNewGame::Hide)` у Cancel.
    pub fn hide(&mut self) {
        self.framework.hide();
    }

    /// Нажатие «Yes» в msgBox: вызов `onPositive` (YesNoMessageBox.cpp
    /// 46-52). В исходном NewGame.cpp этого вызова нет — он внутри
    /// `CMenuYesNoMessageBox`; здесь — удобная точка входа для тестов.
    pub fn press_positive(&mut self, eng: &mut dyn EngineFuncs) {
        let cb = self.msg_box.on_positive.clone();
        invoke_event_callback(&cb, self, eng);
    }
}
impl Default for MenuNewGame {
    fn default() -> Self {
        Self::new()
    }
}

/// `CMenuNewGame::StartGameCb(float skill)` (cpp 54-69) — реальная
/// логика целиком: условный `HostEndGame`, шесть cvar в исходном
/// порядке, стоп фонового трека, команда `newgame`.
pub fn start_game_cb(skill: f32, eng: &mut dyn EngineFuncs) {
    // В C++ float в условии: ненулевое значение — true.
    if eng.get_cvar_float("host_serverstate") != 0.0
        && eng.get_cvar_float("maxplayers") > 1.0
    {
        eng.host_end_game(HOST_END_GAME_REASON);
    }

    eng.cvar_set_value("skill", skill);
    eng.cvar_set_value("deathmatch", 0.0);
    eng.cvar_set_value("teamplay", 0.0);
    eng.cvar_set_value("pausable", 1.0); // singleplayer is always allowing pause
    eng.cvar_set_value("maxplayers", 1.0);
    eng.cvar_set_value("coop", 0.0);

    eng.play_background_track(None, None);

    eng.client_cmd(false, NEWGAME_COMMAND);
}

/// Вызов колбэка в смысле `CEventCallback::operator()(item)`
/// (EventSystem.h) — в объёме видов этого файла. `ShowDialog` без
/// `p_extra` ничего не делает (в C++ дереференс NULL — UB).
pub fn invoke_event_callback(cb: &EventCallback, menu: &mut MenuNewGame, eng: &mut dyn EngineFuncs) {
    match cb.kind {
        Some(CallbackKind::StartGame { skill }) => start_game_cb(skill, eng),
        Some(CallbackKind::Hide) => menu.hide(),
        Some(CallbackKind::ShowDialog) => {
            if let Some(extra) = &cb.p_extra {
                let extra = (**extra).clone();
                menu.show_dialog_cb(&extra);
            }
        }
        None => {}
    }
}

// ---------------------------------------------------------------------
// Точка входа меню и precache (cpp 119-145)
// ---------------------------------------------------------------------

/// Исход `UI_NewGame_Menu`: в C++ это просто «вышли / показали»,
/// здесь исход назван для тестов.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NewGameMenuOutcome {
    /// `gamemode == GAME_MULTIPLAYER_ONLY || !CheckGameDll()` (cpp 132).
    Skipped,
    /// Ветка `GFL_NOSKILLS` (cpp 135-141) — только при включённом гейте.
    StartedWithoutSkills,
    /// `uiNewGame.Show()` (cpp 143).
    Shown,
}

/// `UI_NewGame_Precache()` (cpp 119-122).
pub fn ui_new_game_precache(eng: &mut dyn EngineFuncs) {
    eng.pic_load(ART_BANNER);
}

/// `UI_NewGame_Menu()` (cpp 129-144). `menu` — экземпляр `uiNewGame`
/// (в оригинале статичный глобал, cpp 47). Short-circuit `||`
/// сохранён: при multiplayer-only `check_game_dll` не вызывается.
pub fn ui_new_game_menu(
    menu: &mut MenuNewGame,
    eng: &mut dyn EngineFuncs,
    gameinfo: &GameInfo,
) -> NewGameMenuOutcome {
    // completely ignore save\load menus for multiplayer_only
    if gameinfo.gamemode == GAME_MULTIPLAYER_ONLY || !eng.check_game_dll() {
        return NewGameMenuOutcome::Skipped;
    }

    // #ifdef GFL_NOSKILLS — в текущем дереве макрос не определён,
    // ветка вырезана; [`GFL_NOSKILLS_ENABLED`] повторяет это.
    if GFL_NOSKILLS_ENABLED && gameinfo.flags & GFL_NOSKILLS != 0 {
        start_game_cb(SKILL_EASY, eng);
        return NewGameMenuOutcome::StartedWithoutSkills;
    }

    menu.show();
    NewGameMenuOutcome::Shown
}

/// Статичный экземпляр `uiNewGame` (cpp 47) — `thread_local!`-аналог.
thread_local! {
    static UI_NEW_GAME: RefCell<MenuNewGame> = RefCell::new(MenuNewGame::new());
}

/// Доступ к глобальному `uiNewGame` (cpp 47).
pub fn with_ui_new_game<R>(f: impl FnOnce(&mut MenuNewGame) -> R) -> R {
    UI_NEW_GAME.with(|cell| f(&mut cell.borrow_mut()))
}

/// `UI_NewGame_Menu` поверх глобального `uiNewGame`.
pub fn ui_new_game_menu_instance(
    eng: &mut dyn EngineFuncs,
    gameinfo: &GameInfo,
) -> NewGameMenuOutcome {
    with_ui_new_game(|menu| ui_new_game_menu(menu, eng, gameinfo))
}

/// dedup: `CMenuEntry` (BaseMenu.h:228-234) минимум — только поля,
/// используемые `ADD_MENU`.
pub struct MenuEntry {
    pub cmd: &'static str,
    pub precache: fn(&mut dyn EngineFuncs),
    pub show: fn(&mut MenuNewGame, &mut dyn EngineFuncs, &GameInfo) -> NewGameMenuOutcome,
}

/// `ADD_MENU(menu_newgame, UI_NewGame_Precache, UI_NewGame_Menu)` (cpp 145).
pub const MENU_NEWGAME_ENTRY: MenuEntry = MenuEntry {
    cmd: "menu_newgame",
    precache: ui_new_game_precache,
    show: ui_new_game_menu,
};

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::collections::BTreeMap;

    /// Мок `EngFuncs`: логирует вызовы строками, cvar-значения задаются
    /// вручную, `check_game_dll` настраивается флагом.
    #[derive(Default)]
    struct MockEng {
        log: Vec<String>,
        cvars: BTreeMap<String, f32>,
        check_game_dll_result: bool,
        // `check_game_dll(&self)` в трейтах не мутирует, счётчик — Cell.
        check_game_dll_calls: Cell<usize>,
    }
    impl MockEng {
        fn new(check_game_dll_result: bool) -> Self {
            Self {
                check_game_dll_result,
                ..Default::default()
            }
        }
        fn with_cvars(pairs: &[(&str, f32)], check_game_dll_result: bool) -> Self {
            let mut eng = Self::new(check_game_dll_result);
            for (k, v) in pairs {
                eng.cvars.insert((*k).to_owned(), *v);
            }
            eng
        }
    }
    impl EngineFuncs for MockEng {
        fn get_cvar_float(&self, name: &str) -> f32 {
            self.cvars.get(name).copied().unwrap_or(0.0)
        }
        fn cvar_set_value(&mut self, name: &str, value: f32) {
            self.log.push(format!("cvar:{name}={value:?}"));
            self.cvars.insert(name.to_owned(), value);
        }
        fn host_end_game(&mut self, reason: &str) {
            self.log.push(format!("host_end_game:{reason}"));
        }
        fn play_background_track(&mut self, track: Option<&str>, loop_track: Option<&str>) {
            self.log.push(format!("bg:{track:?}:{loop_track:?}"));
        }
        fn client_cmd(&mut self, execute_now: bool, cmd: &str) {
            self.log.push(format!("client_cmd:{execute_now}:{cmd}"));
        }
        fn check_game_dll(&self) -> bool {
            self.check_game_dll_calls.set(self.check_game_dll_calls.get() + 1);
            self.check_game_dll_result
        }
        fn pic_load(&mut self, path: &str) {
            self.log.push(format!("pic_load:{path}"));
        }
    }

    /// Полная ожидаемая последовательность `StartGameCb` без HostEndGame.
    fn expected_start_log(skill: f32) -> Vec<String> {
        vec![
            format!("cvar:skill={skill:?}"),
            "cvar:deathmatch=0.0".to_owned(),
            "cvar:teamplay=0.0".to_owned(),
            "cvar:pausable=1.0".to_owned(),
            "cvar:maxplayers=1.0".to_owned(),
            "cvar:coop=0.0".to_owned(),
            "bg:None:None".to_owned(),
            "client_cmd:false:newgame\n".to_owned(),
        ]
    }

    #[test]
    fn start_game_cb_order_and_values_without_host_end() {
        // host_serverstate=0: HostEndGame не зовётся даже при maxplayers>1.
        let mut eng = MockEng::with_cvars(&[("host_serverstate", 0.0), ("maxplayers", 4.0)], true);
        start_game_cb(2.0, &mut eng);
        assert_eq!(eng.log, expected_start_log(2.0));
        assert_eq!(eng.cvars["skill"], 2.0);
        assert_eq!(eng.cvars["pausable"], 1.0);
        assert_eq!(eng.cvars["maxplayers"], 1.0);
        assert_eq!(eng.cvars["coop"], 0.0);
    }

    #[test]
    fn start_game_cb_host_end_condition() {
        // serverstate truthy + maxplayers>1: HostEndGame первым.
        let mut eng = MockEng::with_cvars(&[("host_serverstate", 1.0), ("maxplayers", 2.0)], true);
        MenuNewGame::start_game_cb(1.0, &mut eng);
        let mut expected = vec!["host_end_game:end of the game".to_owned()];
        expected.extend(expected_start_log(1.0));
        assert_eq!(eng.log, expected);

        // maxplayers == 1 — граница строгого `> 1.0` (cpp 56): без HostEndGame.
        let mut eng = MockEng::with_cvars(&[("host_serverstate", 1.0), ("maxplayers", 1.0)], true);
        start_game_cb(3.0, &mut eng);
        assert_eq!(eng.log, expected_start_log(3.0));

        // Дробное ненулевое serverstate — truthy в C++ (float->bool).
        let mut eng = MockEng::with_cvars(&[("host_serverstate", 0.5), ("maxplayers", 8.0)], true);
        start_game_cb(1.0, &mut eng);
        assert_eq!(eng.log[0], "host_end_game:end of the game");
    }

    #[test]
    fn init_builds_items_buttons_and_msgbox() {
        let mut menu = MenuNewGame::new();
        assert_eq!(menu.framework.name, "CMenuNewGame"); // cpp 33
        assert!(menu.easy_callback.is_none());
        menu.init();

        // Порядок AddItem/AddButton (cpp 86-106).
        assert_eq!(
            menu.framework.items,
            vec![
                FrameworkItemKind::Background,
                FrameworkItemKind::Banner,
                FrameworkItemKind::Button(0),
                FrameworkItemKind::Button(1),
                FrameworkItemKind::Button(2),
                FrameworkItemKind::Button(3),
            ]
        );
        assert_eq!(
            menu.framework.banner.picture.as_deref(),
            Some(ART_BANNER)
        );

        // name, status, picture, flags, onReleased-skill, ClActive-extra.
        let expected: [(&str, &str, EDefaultBtns, f32); 3] = [
            (STR_EASY, STR_EASY_STATUS, PC_EASY, SKILL_EASY),
            (STR_MEDIUM, STR_MEDIUM_STATUS, PC_MEDIUM, SKILL_NORMAL),
            (STR_HARD, STR_HARD_STATUS, PC_DIFFICULT, SKILL_HARD),
        ];
        for (i, (name, status, pic, skill)) in expected.iter().enumerate() {
            let btn = menu.framework.button(i).unwrap();
            assert_eq!(btn.sz_name, *name);
            assert_eq!(btn.sz_status_text, *status);
            assert_eq!(btn.picture, *pic);
            assert_eq!(btn.picture.as_i32(), *pic as i32);
            assert_eq!(btn.i_flags, QMF_NOTIFY);
            assert_eq!(btn.on_released.start_game_skill(), Some(*skill));
            let active = btn.on_released_cl_active.as_ref().unwrap();
            assert_eq!(active.kind, Some(CallbackKind::ShowDialog));
            let extra = active.p_extra.as_ref().unwrap();
            assert_eq!(extra.start_game_skill(), Some(*skill));
        }

        // Поля-колбэки самого меню (cpp 91-93).
        assert_eq!(menu.easy_callback.start_game_skill(), Some(1.0));
        assert_eq!(menu.normal_callback.start_game_skill(), Some(2.0));
        assert_eq!(menu.hard_callback.start_game_skill(), Some(3.0));

        // Cancel (cpp 106): VoidCb(&Hide), без ClActive.
        let cancel = menu.framework.button(3).unwrap();
        assert_eq!(cancel.sz_name, STR_CANCEL);
        assert_eq!(cancel.sz_status_text, STR_CANCEL_STATUS);
        assert_eq!(cancel.picture, PC_CANCEL);
        assert_eq!(cancel.i_flags, QMF_NOTIFY);
        assert_eq!(cancel.on_released.kind, Some(CallbackKind::Hide));
        assert!(cancel.on_released_cl_active.is_none());

        // msgBox (cpp 108-110): сообщение, HIGHLIGHT_NO, Link(this).
        assert_eq!(menu.msg_box.message.as_deref(), Some(STR_CONFIRM_MESSAGE));
        assert_eq!(menu.msg_box.highlight, HIGHLIGHT_NO);
        assert!(!menu.msg_box.yes_pulse && menu.msg_box.no_pulse);
        assert_eq!(menu.msg_box.linked_to.as_deref(), Some("CMenuNewGame"));
        assert_eq!(menu.msg_box.shown_count, 0);
    }

    #[test]
    fn show_dialog_copies_callback_and_press_positive_starts_game() {
        let mut menu = MenuNewGame::new();
        menu.init();
        let mut eng = MockEng::new(true);

        // Эмуляция отпускания кнопки Hard: onReleasedClActive ->
        // ShowDialogCb(extra=&hardCallback) (cpp 71-77, 99-104).
        let hard_active = menu
            .framework
            .button(2)
            .unwrap()
            .on_released_cl_active
            .clone()
            .unwrap();
        invoke_event_callback(&hard_active, &mut menu, &mut eng);
        assert_eq!(menu.msg_box.on_positive.start_game_skill(), Some(SKILL_HARD));
        assert_eq!(menu.msg_box.shown_count, 1);
        assert!(eng.log.is_empty()); // игра ещё не стартовала

        // «Yes» в диалоге: onPositive == hardCallback -> StartGameCb(3.0).
        menu.press_positive(&mut eng);
        assert_eq!(eng.log, expected_start_log(3.0));
    }

    #[test]
    fn cancel_callback_hides_menu() {
        let mut menu = MenuNewGame::new();
        menu.init();
        let mut eng = MockEng::new(true);
        let cancel = menu.framework.button(3).unwrap().on_released.clone();
        invoke_event_callback(&cancel, &mut menu, &mut eng);
        assert_eq!(menu.framework.hidden_count, 1);
        assert!(eng.log.is_empty());
    }

    #[test]
    fn new_game_menu_outcomes_and_short_circuit() {
        // multiplayer_only: CheckGameDll НЕ вызывается (cpp 132, `||`).
        let mut menu = MenuNewGame::new();
        menu.init();
        let mut eng = MockEng::new(true);
        let info = GameInfo {
            gamemode: GAME_MULTIPLAYER_ONLY,
            flags: 0,
        };
        assert_eq!(
            ui_new_game_menu(&mut menu, &mut eng, &info),
            NewGameMenuOutcome::Skipped
        );
        assert_eq!(eng.check_game_dll_calls.get(), 0);
        assert_eq!(menu.framework.shown_count, 0);
        assert!(eng.log.is_empty());

        // Normal + нет GameDll: Skipped, проверка вызвана один раз.
        let mut eng = MockEng::new(false);
        let info = GameInfo::default();
        assert_eq!(
            ui_new_game_menu(&mut menu, &mut eng, &info),
            NewGameMenuOutcome::Skipped
        );
        assert_eq!(eng.check_game_dll_calls.get(), 1);
        assert_eq!(menu.framework.shown_count, 0);

        // Normal + GameDll есть: Shown. Флаг NOSKILLS выставлен, но
        // ветка cpp 135-141 вырезана (#ifdef не определён в дереве) —
        // меню показывается, игра не стартует.
        let mut eng = MockEng::new(true);
        let info = GameInfo {
            gamemode: GAME_NORMAL,
            flags: GFL_NOSKILLS,
        };
        assert_eq!(
            ui_new_game_menu(&mut menu, &mut eng, &info),
            NewGameMenuOutcome::Shown
        );
        assert_eq!(menu.framework.shown_count, 1);
        assert!(eng.log.is_empty());
    }

    #[test]
    fn precache_loads_banner_and_entry_registered() {
        let mut eng = MockEng::new(true);
        ui_new_game_precache(&mut eng);
        assert_eq!(eng.log, vec![format!("pic_load:{ART_BANNER}")]);

        // ADD_MENU(menu_newgame, ...) (cpp 145).
        assert_eq!(MENU_NEWGAME_ENTRY.cmd, "menu_newgame");
        let mut menu = MenuNewGame::new();
        let mut eng2 = MockEng::new(true);
        let outcome = (MENU_NEWGAME_ENTRY.show)(&mut menu, &mut eng2, &GameInfo::default());
        assert_eq!(outcome, NewGameMenuOutcome::Shown);
    }

    #[test]
    fn highlight_choice_pulse_semantics() {
        // YesNoMessageBox.cpp:187-198 (dedup-поведение, нужно _Init).
        let mut mb = YesNoMessageBox::new();
        mb.highlight_choice(HIGHLIGHT_YES);
        assert!(mb.yes_pulse && !mb.no_pulse);
        mb.highlight_choice(HIGHLIGHT_NO);
        assert!(!mb.yes_pulse && mb.no_pulse);
        mb.highlight_choice(HIGHLIGHT_NO_HIGHLIGHT);
        assert!(!mb.yes_pulse && !mb.no_pulse);
    }

    #[test]
    fn global_instance_menu_shows() {
        // Статичный uiNewGame (cpp 47) через thread_local-доступ.
        with_ui_new_game(|menu| {
            menu.init();
            assert_eq!(menu.framework.buttons.len(), 4);
        });
        let mut eng = MockEng::new(true);
        let outcome = ui_new_game_menu_instance(&mut eng, &GameInfo::default());
        assert_eq!(outcome, NewGameMenuOutcome::Shown);
    }
}
