//! Порт `xash3d/mainui/menus/Main.cpp` (393 строки) — главное меню
//! (`CMenuMain : CMenuFramework`, статичный экземпляр `uiMain`,
//! регистрация `ADD_MENU( menu_main, UI_Main_Precache, UI_Main_Menu )`).
//!
//! Портирована вся реальная логика файла:
//! - [`MainBannerBitmap::draw`] логика вынесена в [`MenuMain::banner_draw`]:
//!   не рисовать без logo-movie (`background.ShouldDrawLogoMovie()`) и для
//!   stub-логотипа GoldSrc (`GetLogoLength() <= 0.05 || GetLogoWidth() <= 32`);
//!   геометрия: `scaleX = ScreenWidth/640`, `scaleY = ScreenHeight/480`,
//!   `w = GetLogoWidth()*scaleX`, `h = GetLogoHeight()*scaleY*uiStatic.scaleY`,
//!   `y = 70*scaleY*uiStatic.scaleY`, файл `"logo.avi"`, `x = 0`;
//! - диалоги: [`MenuMain::quit_dialog`] (сообщение `StringsList_235` только
//!   при `CL_IsActive() && host_serverstate && maxplayers == 1`, иначе
//!   `StringsList_236`; positive = команда `quit\n` следующим кадром),
//!   [`MenuMain::disconnect_dialog_cb`] (positive =
//!   `cmd disconnect;endgame disconnect;wait;wait;wait;menu_options;menu_main\n`),
//!   [`MenuMain::hazard_course_dialog_cb`] (positive = [`MainAction::HazardCourseCb`]);
//! - [`MenuMain::key_down`]: Escape при активном клиенте закрывает меню
//!   (если диалог не видим), без клиента — quit-диалог; иначе делегирует базе;
//! - [`MenuMain::hazard_course_cb`]: при `host_serverstate && maxplayers > 1` —
//!   `HostEndGame("end of the game")`, затем cvar-ы skill/deathmatch/teamplay/
//!   pausable/coop/maxplayers, остановка фонового трека, `hazardcourse\n`;
//! - [`MenuMain::init`] (`_Init`): `bTrainMap` (trainmap непуст и не равен
//!   startmap без учёта регистра), `bCustomGame` (`host_allow_changegame`),
//!   все кнопки/пиктограммы/флаги/колбэки, grayed-матрица по gamemode и
//!   отсутствию game.dll, порядок `AddItem` (console — только при
//!   `developer`, hazardCourse — при `bTrainMap`, customGame — при
//!   `bCustomGame`, disconnect ПЕРЕД resumeGame — как в оригинале);
//! - [`MenuMain::vid_init`] (`_VidInit`): Show/Hide resume/disconnect по
//!   `CL_IsActive()`, `console.pos.y = 130/230` при `developer`,
//!   `ClearButtonStack`, таблица координат (шаг 72 по x, y зависит от
//!   `bTrainMap`/`bCustomGame`), имя/пиктограмма saveRestore по состоянию
//!   клиента, previews grayed при `strlen(MenuStrings[IDS_MEDIA_PREVIEWURL]) <= 3`,
//!   rect-ы minimize/quit кнопок справа вверху (`uiStatic.width-72/-36, 13, 32, 32`);
//! - [`ui_main_precache`]: PIC_Load шести артов minimize/close + PrecacheLogo;
//! - [`ui_main_menu`]: `uiMain.Show()`.
//!
//! Движковые зависимости (`EngFuncs`, `CL_IsActive`, свободные `UI_*`-функции,
//! `L()`, `MenuStrings[]`, `CMenuFramework::KeyDown`, `ClearButtonStack`)
//! вынесены в локальные трейты [`MainEngine`] / [`FrameworkBaseOps`] и
//! минимальные типы с пометкой `dedup` — при интеграции схлопнутся с
//! настоящими `EngFuncs`/controls. Наследование заменено композицией,
//! `CEventCallback` (указатель на функцию + extra) — enum-ом
//! [`EventCallback`] / [`MainAction`]: присваивания колбэков в `_Init`
//! различимы и вызываемы через [`MenuMain::invoke_callback`]. Выбор между
//! `onReleasedClActive`/`onReleased` — как в `BaseItem.cpp`: cl-active
//! вариант только если задан и `CL_IsActive()` (short-circuit, порядок
//! сохранён в [`PicButton::released_callback`]).
//!
//! Известные отступления (все — про владение, не про поведение):
//! - статик `uiMain` не моделируется: экземпляр [`MenuMain`] создаёт
//!   интегратор, а `CMenuMainBanner::Draw` обращается к полям `self`
//!   вместо глобального `uiMain` (см. NEEDS в SUMMARY.md);
//! - `background`/`banner` в C++ — члены базовых классов
//!   (`CMenuBaseWindow`/`CMenuFramework`), здесь — поля [`MenuMain`];
//! - `dialog.Link(this)` — флаг `linked` (указатель на родителя не храним).

// ---------------------------------------------------------------------
// Константы оригинала
// ---------------------------------------------------------------------

/// `ART_MINIMIZE_N` (строка 31).
pub const ART_MINIMIZE_N: &str = "gfx/shell/min_n";
/// `ART_MINIMIZE_F` (строка 32).
pub const ART_MINIMIZE_F: &str = "gfx/shell/min_f";
/// `ART_MINIMIZE_D` (строка 33).
pub const ART_MINIMIZE_D: &str = "gfx/shell/min_d";
/// `ART_CLOSEBTN_N` (строка 34).
pub const ART_CLOSEBTN_N: &str = "gfx/shell/cls_n";
/// `ART_CLOSEBTN_F` (строка 35).
pub const ART_CLOSEBTN_F: &str = "gfx/shell/cls_f";
/// `ART_CLOSEBTN_D` (строка 36).
pub const ART_CLOSEBTN_D: &str = "gfx/shell/cls_d";
/// Файл логотипа: `DrawLogo("logo.avi", ...)` (строка 104) и
/// `PrecacheLogo("logo.avi")` (строка 381).
pub const LOGO_FILE: &str = "logo.avi";
/// Имя меню в ctor `CMenuFramework("CMenuMain")` (строка 41).
pub const MENU_MAIN_NAME: &str = "CMenuMain";
/// Команда регистрации `ADD_MENU(menu_main, ...)` (строка 393).
pub const MENU_MAIN_CMD: &str = "menu_main";

/// X всех pic-кнопок и `console.pos.x` (строки 330–359): `72`.
pub const BUTTON_X: i32 = 72;
/// Y resumeGame (строка 331).
pub const RESUME_Y: i32 = 230;
/// Y disconnect (строка 332).
pub const DISCONNECT_Y: i32 = 180;
/// Y newGame (строка 333).
pub const NEW_GAME_Y: i32 = 280;
/// Y hazardCourse (строка 334).
pub const HAZARD_COURSE_Y: i32 = 330;
/// Y console при активном клиенте (строка 325).
pub const CONSOLE_Y_ACTIVE: i32 = 130;
/// Y console без клиента (строка 325).
pub const CONSOLE_Y_INACTIVE: i32 = 230;
/// Магическое `70` в Y логотипа (строка 102, комментарий оригинала).
pub const LOGO_POS_Y_MAGIC: f32 = 70.0;
/// Порог stub-логотипа: `GetLogoLength() <= 0.05f` (строка 90).
pub const LOGO_MIN_LENGTH: f32 = 0.05;
/// Порог stub-логотипа: `GetLogoWidth() <= 32` (строка 90).
pub const LOGO_MIN_WIDTH: i32 = 32;
/// Базовый виртуальный экран логотипа: 640×480 (строки 96–97).
pub const LOGO_BASE_WIDTH: f32 = 640.0;
pub const LOGO_BASE_HEIGHT: f32 = 480.0;
/// Rect-ы угловых bitmap-кнопок: высота/ширина 32, y = 13 (строки 361–363).
pub const CORNER_BTN_SIZE: i32 = 32;
pub const CORNER_BTN_Y: i32 = 13;
/// Отступ minimizeBtn от правого края: `uiStatic.width - 72` (строка 361).
pub const MINIMIZE_BTN_X_OFFSET: i32 = 72;
/// Отступ quitButton от правого края: `uiStatic.width - 36` (строка 363).
pub const QUIT_BTN_X_OFFSET: i32 = 36;
/// Порог `strlen(MenuStrings[IDS_MEDIA_PREVIEWURL]) <= 3` (строка 356):
/// короче — «не настоящая команда», previews серая.
pub const PREVIEW_URL_MIN_LEN: usize = 3;

/// `IDS_MEDIA_PREVIEWURL` (MenuStrings.h:420) — dedup.
pub const IDS_MEDIA_PREVIEWURL: i32 = 402;

/// Режимы игры (Primitive.h:38-43 / common.h:291-293) — dedup.
pub const GAME_NORMAL: i32 = 0;
pub const GAME_SINGLEPLAYER_ONLY: i32 = 1;
pub const GAME_MULTIPLAYER_ONLY: i32 = 2;

/// Дестинации клавиатуры (Primitive.h:45-50) — dedup.
pub const KEY_CONSOLE: i32 = 0;
pub const KEY_GAME: i32 = 1;
pub const KEY_MENU: i32 = 2;

/// Коды клавиш (engine/keydefs.h:24, 88-92) — dedup.
pub const K_ESCAPE: i32 = 27;
pub const K_AUX1: i32 = 207;
pub const K_AUX2: i32 = 208;
/// `K_A_BUTTON = K_AUX1` (keydefs.h:89).
pub const K_A_BUTTON: i32 = K_AUX1;
/// `K_B_BUTTON = K_AUX2` (keydefs.h:92); Escape-альтернатива геймпада.
pub const K_B_BUTTON: i32 = K_AUX2;
/// Сборка без `XASH_DISABLE_FWGS_EXTENSIONS`: `K_B_BUTTON` тоже Escape
/// (Utils.h:206-217).
pub const XASH_DISABLE_FWGS_EXTENSIONS: bool = false;

/// `UI::Key::IsEscape(key)` (Utils.h:206-217) — dedup.
pub fn is_escape(key: i32) -> bool {
    match key {
        K_ESCAPE => true,
        K_B_BUTTON if !XASH_DISABLE_FWGS_EXTENSIONS => true,
        _ => false,
    }
}

/// Флаги `QMF_*` (Primitive.h:54-69) — dedup.
pub const QMF_GRAYED: u32 = 1 << 1;
pub const QMF_INACTIVE: u32 = 1 << 2;
pub const QMF_DROPSHADOW: u32 = 1 << 4;
pub const QMF_HASMOUSEFOCUS: u32 = 1 << 6;
pub const QMF_MOUSEONLY: u32 = 1 << 7;
pub const QMF_NOTIFY: u32 = 1 << 9;
pub const QMF_HASKEYBOARDFOCUS: u32 = 1 << 11;
pub const QMF_DISABLESCAILING: u32 = 1 << 13;
pub const QMF_HIDDENBYPARENT: u32 = 1 << 30;
pub const QMF_HIDDEN: u32 = 1 << 31;

/// Коды клавиш навигации/активации (keydefs.h) — FULL MENU, dedup
/// с W3-B156/B158: `K_TAB=9`, `K_ENTER=13`, `K_KP_ENTER=169`,
/// стрелки 128..131, keypad 161/163/165/167, `K_MOUSE1=241`.
pub const K_TAB: i32 = 9;
pub const K_ENTER: i32 = 13;
pub const K_KP_ENTER: i32 = 169;
pub const K_UPARROW: i32 = 128;
pub const K_DOWNARROW: i32 = 129;
pub const K_LEFTARROW: i32 = 130;
pub const K_RIGHTARROW: i32 = 131;
pub const K_KP_UPARROW: i32 = 161;
pub const K_KP_LEFTARROW: i32 = 163;
pub const K_KP_RIGHTARROW: i32 = 165;
pub const K_KP_DOWNARROW: i32 = 167;
pub const K_MOUSE1: i32 = 241;

/// Состояния PicButton (PicButton.h) — FULL MENU, dedup с W3-B158.
pub const BUTTON_NOFOCUS: i32 = 0;
pub const BUTTON_FOCUS: i32 = 1;
pub const BUTTON_PRESSED: i32 = 2;

/// Дефолт `uiColorHelp = 0xFF7F7F7F` (BaseMenu.cpp:68) — FULL MENU,
/// dedup с W3-B155/W3-B127.
pub const UI_COLOR_HELP_DEFAULT: u32 = 0xFF7F7F7F;
/// Дефолт `uiColorWhite` (BackgroundBitmap/PicButton) — FULL MENU.
pub const UI_COLOR_WHITE: u32 = 0xFFFF_FFFF;
/// `uiColorDkGrey = 0x80404040` (Bitmap.cpp) — FULL MENU grayed-п. ветка.
pub const UI_COLOR_DK_GREY: u32 = 0x8040_4040;

/// Анимация фокуса (Primitive.h:87-92) — dedup.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum FocusAnimation {
    #[default]
    NoFocusAnimation = 0,
    HighlightIfFocus = 1,
    PulseIfFocus = 2,
}
/// `QM_HIGHLIGHTIFFOCUS` (Primitive.h:90).
pub const QM_HIGHLIGHTIFFOCUS: FocusAnimation = FocusAnimation::HighlightIfFocus;
/// `QM_DRAWADDITIVE` (Primitive.h:106) — dedup.
pub const QM_DRAWADDITIVE: u32 = 3;
/// Баннер: `UI_BANNER_POSX/POSY/WIDTH/HEIGHT` (Bitmap.h:59-62) — dedup.
pub const UI_BANNER_POSX: i32 = 72;
pub const UI_BANNER_POSY: i32 = 72;
pub const UI_BANNER_WIDTH: i32 = 736;
pub const UI_BANNER_HEIGHT: i32 = 128;
/// Размер pic-кнопки из ctor (PicButton.cpp, `UI_BUTTONS_WIDTH/HEIGHT`) — dedup.
pub const UI_BUTTONS_WIDTH: i32 = 240;
pub const UI_BUTTONS_HEIGHT: i32 = 40;
/// `PC_BUTTONCOUNT` (BtnsBMPTable.h:92) — dedup.
pub const PC_BUTTONCOUNT: i32 = 71;

/// `stricmp(a, b) == 0` — ASCII-регистронезависимое равенство
/// (`_Init`, строка 179).
pub fn stricmp_eq(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

// ---------------------------------------------------------------------
// Минимальные типы (dedup)
// ---------------------------------------------------------------------

pub use xtypes::{Point, Size};

/// dedup: значения `EDefaultBtns` (BtnsBMPTable.h:19-93), нужные Main.cpp;
/// дискриминанты — как в оригинале.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum EDefaultBtns {
    NewGame = 0,
    ResumeGame = 1,
    HazardCourse = 2,
    Config = 3,
    LoadGame = 4,
    SaveLoadGame = 5,
    Quit = 7,
    Multiplayer = 8,
    Disconnect = 54,
    Console = 55,
    Previews = 59,
    CustomGame = 62,
}
impl EDefaultBtns {
    pub fn as_i32(self) -> i32 {
        self as i32
    }
    pub fn from_i32(v: i32) -> Option<Self> {
        Some(match v {
            0 => EDefaultBtns::NewGame,
            1 => EDefaultBtns::ResumeGame,
            2 => EDefaultBtns::HazardCourse,
            3 => EDefaultBtns::Config,
            4 => EDefaultBtns::LoadGame,
            5 => EDefaultBtns::SaveLoadGame,
            7 => EDefaultBtns::Quit,
            8 => EDefaultBtns::Multiplayer,
            54 => EDefaultBtns::Disconnect,
            55 => EDefaultBtns::Console,
            59 => EDefaultBtns::Previews,
            62 => EDefaultBtns::CustomGame,
            _ => return None,
        })
    }
}
/// Алиасы `PC_*` (BtnsBMPTable.h) для использованных в Main.cpp кнопок — dedup.
pub const PC_NEW_GAME: EDefaultBtns = EDefaultBtns::NewGame;
pub const PC_RESUME_GAME: EDefaultBtns = EDefaultBtns::ResumeGame;
pub const PC_HAZARD_COURSE: EDefaultBtns = EDefaultBtns::HazardCourse;
pub const PC_CONFIG: EDefaultBtns = EDefaultBtns::Config;
pub const PC_LOAD_GAME: EDefaultBtns = EDefaultBtns::LoadGame;
pub const PC_SAVE_LOAD_GAME: EDefaultBtns = EDefaultBtns::SaveLoadGame;
pub const PC_QUIT: EDefaultBtns = EDefaultBtns::Quit;
pub const PC_MULTIPLAYER: EDefaultBtns = EDefaultBtns::Multiplayer;
pub const PC_DISCONNECT: EDefaultBtns = EDefaultBtns::Disconnect;
pub const PC_CONSOLE: EDefaultBtns = EDefaultBtns::Console;
pub const PC_PREVIEWS: EDefaultBtns = EDefaultBtns::Previews;
pub const PC_CUSTOM_GAME: EDefaultBtns = EDefaultBtns::CustomGame;

/// dedup: срез `gameinfo_t` (common.h:243-289), читаемый Main.cpp
/// (`gMenu.m_gameinfo`): только `trainmap`/`startmap`/`gamemode`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GameInfo {
    pub trainmap: String,
    pub startmap: String,
    pub gamemode: i32,
}

/// dedup: срез `uiStatic_t` + `ScreenWidth/ScreenHeight`, нужных этому
/// файлу (`uiStatic.width`, `uiStatic.scaleY`, строки 96-97, 101-102, 361).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UiStaticSnapshot {
    pub width: i32,
    pub scale_y: f32,
    pub screen_width: i32,
    pub screen_height: i32,
    // --- FULL MENU (аддитивно, дефолты = нулевые/1.0; существующие
    // литералы struct-update не ломаются) ---
    /// `uiStatic.scaleX` (PicButton status-x: `290*scaleX`).
    pub scale_x: f32,
    /// `uiStatic.xOffset` (Framework Init/VidInit pos).
    pub x_offset: i32,
    /// `uiStatic.yOffset` (Framework pos/status-y).
    pub y_offset: i32,
    /// `uiStatic.realTime` (PicButton pulse/fade, Framework status fade).
    pub real_time: i32,
    /// `uiStatic.buttons_draw_width` (PicButton DrawButton w; 0 → `size.w`).
    pub buttons_draw_width: i32,
    /// `uiStatic.buttons_draw_height` (0 → `size.h`).
    pub buttons_draw_height: i32,
    /// `uiStatic.buttons_width` (rects-столбец PicButton, дефолт 240).
    pub buttons_width: i32,
    /// `uiColorHelp` (Framework status + PicButton notify-text).
    pub ui_color_help: u32,
    /// `uiColorWhite` (PicButton non-grayed).
    pub ui_color_white: u32,
    /// `uiColorDkGrey` (PicButton grayed).
    pub ui_color_dk_grey: u32,
    /// `EngFuncs::ConsoleCharacterHeight()` (PicButton status-y центр).
    pub console_char_height: i32,
    /// `ui_borderclip->value` (ItemsHolder::Draw красный бордер).
    pub border_clip: bool,
}
impl Default for UiStaticSnapshot {
    fn default() -> Self {
        Self {
            width: 0,
            scale_y: 1.0,
            screen_width: 0,
            screen_height: 0,
            scale_x: 1.0,
            x_offset: 0,
            y_offset: 0,
            real_time: 0,
            buttons_draw_width: 0,
            buttons_draw_height: 0,
            buttons_width: 240,
            ui_color_help: UI_COLOR_HELP_DEFAULT,
            ui_color_white: UI_COLOR_WHITE,
            ui_color_dk_grey: UI_COLOR_DK_GREY,
            console_char_height: 0,
            border_clip: false,
        }
    }
}

/// Геометрия вызова `EngFuncs::DrawLogo("logo.avi", x, y, w, h)` (строка 104).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LogoRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}
/// Чистая геометрия баннера (строки 96-104) без проверок условия:
/// `scaleX = screen_w/640`, `scaleY = screen_h/480`,
/// `width = logo_w*scaleX`, `height = logo_h*scaleY*ui_scale_y`,
/// `y = 70*scaleY*ui_scale_y`, `x = 0`.
pub fn logo_rect(
    screen_width: i32,
    screen_height: i32,
    ui_scale_y: f32,
    logo_width: i32,
    logo_height: i32,
) -> LogoRect {
    let scale_x = screen_width as f32 / LOGO_BASE_WIDTH;
    let scale_y = screen_height as f32 / LOGO_BASE_HEIGHT;
    LogoRect {
        x: 0.0,
        y: LOGO_POS_Y_MAGIC * scale_y * ui_scale_y,
        width: logo_width as f32 * scale_x,
        height: logo_height as f32 * scale_y * ui_scale_y,
    }
}

// ---------------------------------------------------------------------
// Трейты движковых зависимостей (dedup)
// ---------------------------------------------------------------------

/// dedup: `EngFuncs` + макрос `CL_IsActive()` + свободные `UI_*`-функции
/// главного меню + `L()`/`MenuStrings[]` — всё внешнее, что дёргает
/// Main.cpp. `CL_IsActive()` в оригинале — макрос
/// `ClientInGame() && !GetCvarFloat("cl_background")` (enginecallback_menu.h:302);
/// здесь это один метод трейта (расширение — внутри реализации интегратора).
/// `client_cmd(execute_now)` — `TRUE`/`FALSE` оригинала: `true` = немедленно
/// (`CmdExecuteNowCb`), `false` = следующим кадром (`CmdExecuteNextFrameCb`).
pub trait MainEngine {
    fn cl_is_active(&self) -> bool;
    fn get_cvar_float(&self, name: &str) -> f32;
    fn cvar_set_value(&mut self, name: &str, value: f32);
    /// `EngFuncs::CheckGameDll()` возвращает int; `!CheckGameDll()` в C++.
    fn check_game_dll(&self) -> bool;
    fn client_cmd(&mut self, execute_now: bool, cmd: &str);
    fn host_end_game(&mut self, msg: &str);
    /// `PlayBackgroundTrack(NULL, NULL)` (строка 172) — `None, None`.
    fn play_background_track(&mut self, intro: Option<&str>, loop_track: Option<&str>);
    fn key_set_dest(&mut self, dest: i32);
    /// `EngFuncs::ShellExecute(MenuStrings[IDS_MEDIA_PREVIEWURL], NULL, false)`.
    fn shell_execute(&mut self, url: &str, args: Option<&str>, close_engine: bool);
    fn pic_load(&mut self, path: &str);
    fn precache_logo(&mut self, path: &str);
    /// `GetLogoLength()` — длительность, float (enginecallback_menu.h:135).
    fn get_logo_length(&self) -> f32;
    /// `GetLogoWidth()` — int (enginecallback_menu.h:131).
    fn get_logo_width(&self) -> i32;
    /// `GetLogoHeight()` — int (enginecallback_menu.h:133).
    fn get_logo_height(&self) -> i32;
    fn draw_logo(&mut self, filename: &str, x: f32, y: f32, width: f32, height: f32);
    /// `L(key)` — локализация (Utils.h:146).
    fn localize(&self, key: &str) -> String;
    /// `MenuStrings[idx]`.
    fn menu_string(&self, idx: i32) -> String;
    fn ui_close_menu(&mut self);
    fn ui_set_active_menu(&mut self, active: bool);
    fn ui_new_game_menu(&mut self);
    fn ui_load_game_menu(&mut self);
    fn ui_save_load_menu(&mut self);
    fn ui_multiplayer_menu(&mut self);
    fn ui_options_menu(&mut self);
    fn ui_custom_game_menu(&mut self);
}

/// dedup: `CMenuFramework`/`CMenuBaseWindow` как база `CMenuMain` в
/// объёме Main.cpp: fallback `KeyDown` (строка 152) и статик
/// `CMenuPicButton::ClearButtonStack()` (строка 328).
pub trait FrameworkBaseOps {
    fn base_key_down(&mut self, key: i32) -> bool;
    fn clear_button_stack(&mut self);
}

// ---------------------------------------------------------------------
// FULL MENU: recording-friendly draw-backend (аддитивно)
// ---------------------------------------------------------------------

/// Одна draw-команда полного главного меню (порядок — как вызовы в C:
/// `ItemsHolder::Draw` → `item->Draw()` → `Framework::Draw` статус).
/// `kind`: `background` | `banner_logo` | `banner_pic` | `pic_button`
/// | `bitmap_button` | `status_text` | `border_clip`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DrawCmd {
    pub kind: &'static str,
    pub name: String,
    pub pos: Point,
    pub size: Size,
    pub rect_index: Option<i32>,
    pub grayed: bool,
    pub text: String,
}

/// Шов рендера/full-меню-draw (dedup с W3-B158 `PicButtonHost` +
/// W3-B151 `BitmapEnv` + W3-B147 `BackgroundBackend` + W3-B155
/// `EngineDraw`). Все методы — с no-op дефолтами: `Null`-реализация
/// ничего не рисует, реальная — интегратор (W3-B127 `UiBackend`).
pub trait MainDrawBackend {
    fn pic_set(&mut self, _name: &str, _r: i32, _g: i32, _b: i32, _a: i32) {}
    fn pic_draw_additive_rect(
        &mut self,
        _x: i32,
        _y: i32,
        _w: i32,
        _h: i32,
        _rect_top: i32,
        _rect_bottom: i32,
    ) {
    }
    fn pic_draw_additive(&mut self, _x: i32, _y: i32, _w: i32, _h: i32) {}
    fn draw_pic(&mut self, _pos: Point, _size: Size, _color: u32, _pic: &str) {}
    fn fill_rect(&mut self, _pos: Point, _size: Size, _color: u32) {}
    fn draw_rectangle(&mut self, _pos: Point, _size: Size, _color: u32) {}
    fn draw_set_text_color(&mut self, _r: i32, _g: i32, _b: i32, _a: i32) {}
    fn draw_console_string(&mut self, _x: i32, _y: i32, _text: &str) {}
    fn draw_string(
        &mut self,
        _pos: Point,
        _size: Size,
        _text: &str,
        _color: u32,
        _flags: u32,
    ) {
    }
    fn console_string_len(&self, text: &str) -> i32 {
        text.len() as i32
    }
    fn play_local_sound(&mut self, _name: &str) {}
}

/// Записывающий backend для тестов/интеграции без движка (FULL MENU).
#[derive(Clone, Debug, Default)]
pub struct RecordingMainDrawBackend {
    pub commands: Vec<DrawCmd>,
    pub pic_sets: Vec<(String, i32, i32, i32, i32)>,
    pub console_strings: Vec<(i32, i32, String)>,
    pub logo_draws: Vec<(String, f32, f32, f32, f32)>,
    /// Имя последней кнопки из `pic_set` (для `pic_button`-команд).
    pub last_pic_name: String,
}
impl RecordingMainDrawBackend {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn push(&mut self, cmd: DrawCmd) {
        self.commands.push(cmd);
    }
    pub fn kinds(&self) -> Vec<&'static str> {
        self.commands.iter().map(|c| c.kind).collect()
    }
    pub fn names_of(&self, kind: &str) -> Vec<String> {
        self.commands
            .iter()
            .filter(|c| c.kind == kind)
            .map(|c| c.name.clone())
            .collect()
    }
}
impl MainDrawBackend for RecordingMainDrawBackend {
    fn pic_set(&mut self, name: &str, r: i32, g: i32, b: i32, a: i32) {
        self.pic_sets.push((name.to_owned(), r, g, b, a));
        self.last_pic_name = name.to_owned();
    }
    fn pic_draw_additive_rect(&mut self, x: i32, y: i32, w: i32, h: i32, t: i32, b: i32) {
        self.commands.push(DrawCmd {
            kind: "pic_button",
            name: self.last_pic_name.clone(),
            pos: Point::new(x, y),
            size: Size::new(w, h),
            rect_index: Some(t),
            grayed: false,
            text: String::new(),
        });
        let _ = b;
    }
    fn pic_draw_additive(&mut self, _x: i32, _y: i32, _w: i32, _h: i32) {}
    fn draw_pic(&mut self, pos: Point, size: Size, _color: u32, pic: &str) {
        self.commands.push(DrawCmd {
            kind: "bitmap_button",
            name: pic.to_owned(),
            pos,
            size,
            rect_index: None,
            grayed: false,
            text: String::new(),
        });
    }
    fn fill_rect(&mut self, pos: Point, size: Size, _color: u32) {
        self.commands.push(DrawCmd {
            kind: "background",
            name: "background".to_owned(),
            pos,
            size,
            rect_index: None,
            grayed: false,
            text: String::new(),
        });
    }
    fn draw_string(&mut self, pos: Point, size: Size, text: &str, _color: u32, _flags: u32) {
        self.commands.push(DrawCmd {
            kind: "pic_button_text",
            name: text.to_owned(),
            pos,
            size,
            rect_index: None,
            grayed: false,
            text: text.to_owned(),
        });
    }
    fn draw_set_text_color(&mut self, _r: i32, _g: i32, _b: i32, _a: i32) {}
    fn draw_console_string(&mut self, x: i32, y: i32, text: &str) {
        self.console_strings.push((x, y, text.to_owned()));
        self.commands.push(DrawCmd {
            kind: "status_text",
            name: String::new(),
            pos: Point::new(x, y),
            size: Size::default(),
            rect_index: None,
            grayed: false,
            text: text.to_owned(),
        });
    }
    fn draw_rectangle(&mut self, pos: Point, size: Size, _color: u32) {
        self.commands.push(DrawCmd {
            kind: "border_clip",
            name: String::new(),
            pos,
            size,
            rect_index: None,
            grayed: false,
            text: String::new(),
        });
    }
    fn console_string_len(&self, text: &str) -> i32 {
        text.len() as i32
    }
}

/// `unpack_rgb` (Utils.h) — FULL MENU, dedup с W3-B158.
pub fn unpack_rgb(color: u32) -> (i32, i32, i32) {
    (
        ((color >> 16) & 0xFF) as i32,
        ((color >> 8) & 0xFF) as i32,
        (color & 0xFF) as i32,
    )
}

/// `bound(0, x, 1)` для Framework status-alpha (Framework.cpp:59).
pub fn status_alpha(real_time: i32, status_fade_time: i32) -> f32 {
    let a = ((real_time - status_fade_time - 100) as f32) * 0.01;
    if a < 0.0 {
        0.0
    } else if a > 1.0 {
        1.0
    } else {
        a
    }
}

/// `is_enter` (PicButton/Bitmap): Enter/KP_Enter — FULL MENU.
pub fn is_enter_key(key: i32) -> bool {
    key == K_ENTER || key == K_KP_ENTER || key == K_A_BUTTON
}

fn base_key_fallback(_key: i32) -> bool {
    false
}

fn base_color_of(_base: &MenuBaseItem) -> u32 {
    UI_COLOR_HELP_DEFAULT
}

fn backend_as_recording(_b: &mut dyn MainDrawBackend) -> Option<()> {
    None
}

/// Состояние pic-кнопки в draw (PicButton.cpp:125-145, без CS16CLIENT):
/// focus по `QMF_HASMOUSEFOCUS|QMF_HASKEYBOARDFOCUS`, pressed выигрывает.
pub fn pic_button_state(i_flags: u32, pressed: bool) -> i32 {
    let mut state = BUTTON_NOFOCUS;
    if i_flags & (QMF_HASMOUSEFOCUS | QMF_HASKEYBOARDFOCUS) != 0 {
        state = BUTTON_FOCUS;
    }
    if pressed {
        state = BUTTON_PRESSED;
    }
    state
}

// ---------------------------------------------------------------------
// Колбэки (dedup: CEventCallback, EventSystem.h:85-161)
// ---------------------------------------------------------------------

/// Именованные действия, присваиваемые кнопкам/dialog в Main.cpp вместо
/// указателей на функции-члены и свободные `UI_*`-функции.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MainAction {
    /// `UI_CloseMenu` (resumeGame.onReleased, строка 200).
    CloseMenu,
    /// `UI_NewGame_Menu` (newGame, строка 210).
    NewGameMenu,
    /// `UI_LoadGame_Menu` (saveRestore.onReleased, строка 230).
    LoadGameMenu,
    /// `UI_SaveLoad_Menu` (saveRestore.onReleasedClActive, строка 229).
    SaveLoadMenu,
    /// `UI_MultiPlayer_Menu` (multiPlayer, строка 221).
    MultiPlayerMenu,
    /// `UI_Options_Menu` (configuration, строка 226).
    OptionsMenu,
    /// `UI_CustomGame_Menu` (customGame, строка 235).
    CustomGameMenu,
    /// Лямбда console (строки 191-195): `UI_SetActiveMenu(FALSE); KEY_SetDest(KEY_CONSOLE)`.
    Console,
    /// Лямбда previews (строка 240): `ShellExecute(MenuStrings[IDS_MEDIA_PREVIEWURL], NULL, false)`.
    /// Строка читается в момент вызова, как в лямбде оригинала.
    ShellExecutePreviews,
    /// `VoidCb(&CMenuMain::DisconnectDialogCb)` (строка 205).
    DisconnectDialogCb,
    /// `VoidCb(&CMenuMain::HazardCourseDialogCb)` (строка 215).
    HazardCourseDialogCb,
    /// `VoidCb(&CMenuMain::HazardCourseCb)` (строки 127, 216).
    HazardCourseCb,
    /// `MenuCb(&CMenuMain::QuitDialog)` (строки 245, 250); `pExtra` игнорируется.
    QuitDialog,
}

/// dedup: `CEventCallback` в объёме Main.cpp. `Command` —
/// `SetCommand(execute_now, sz)` (EventSystem.h:124): при вызове
/// `EngFuncs::ClientCmd(execute_now, sz)` (CmdExecuteNow/NextFrameCb).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum EventCallback {
    #[default]
    None,
    Command {
        execute_now: bool,
        command: String,
    },
    Action(MainAction),
}
impl EventCallback {
    pub fn command(execute_now: bool, command: &str) -> Self {
        EventCallback::Command {
            execute_now,
            command: command.to_owned(),
        }
    }
    pub fn action(action: MainAction) -> Self {
        EventCallback::Action(action)
    }
    pub fn is_some(&self) -> bool {
        !matches!(self, EventCallback::None)
    }
    pub fn is_none(&self) -> bool {
        matches!(self, EventCallback::None)
    }
}

// ---------------------------------------------------------------------
// Базовые item-ы (dedup: BaseItem.h / PicButton.h / Bitmap.h)
// ---------------------------------------------------------------------

/// dedup: `CMenuBaseItem` в объёме Main.cpp (BaseItem.h:78-157):
/// `iFlags`, `pos`, `size`, `szName`, `szStatusText`, `eFocusAnimation`,
/// `onReleased`, `onReleasedClActive`, сеттеры `SetNameAndStatus`/
/// `SetCoord`/`SetRect`/`SetGrayed`, `Show`/`Hide`/`IsVisible`.
pub struct MenuBaseItem {
    pub i_flags: u32,
    pub pos: Point,
    pub size: Size,
    pub sz_name: Option<String>,
    pub sz_status_text: Option<String>,
    pub e_focus_animation: FocusAnimation,
    pub on_released: EventCallback,
    pub on_released_cl_active: EventCallback,
    // --- FULL MENU (аддитивно) ---
    /// `m_scPos` (render-позиция; пустой → fallback на `pos` в draw).
    pub sc_pos: Point,
    /// `m_scSize` (render-размер; пустой → fallback на `size`).
    pub sc_size: Size,
    /// `m_bPressed` (PicButton/Bitmap pressed-состояние).
    pub pressed: bool,
    /// `m_iLastFocusTime` (Framework fade / PicButton focus-анимация).
    pub last_focus_time: i32,
}
impl Default for MenuBaseItem {
    fn default() -> Self {
        Self::new()
    }
}
impl MenuBaseItem {
    pub fn new() -> Self {
        Self {
            i_flags: 0,
            pos: Point::default(),
            size: Size::default(),
            sz_name: None,
            sz_status_text: None,
            e_focus_animation: FocusAnimation::NoFocusAnimation,
            on_released: EventCallback::None,
            on_released_cl_active: EventCallback::None,
            sc_pos: Point::default(),
            sc_size: Size::default(),
            pressed: false,
            last_focus_time: 0,
        }
    }
    /// Render-позиция для draw: `m_scPos`, а если интегратор её не
    /// заполнил (нулевая) — логический `pos` (CalcPosition W3-B149
    /// сделает scPos=pos*scale; recording-тесты живут на логике).
    pub fn render_pos(&self) -> Point {
        if self.sc_pos == Point::default() {
            self.pos
        } else {
            self.sc_pos
        }
    }
    /// Render-размер: `m_scSize`, иначе `size`.
    pub fn render_size(&self) -> Size {
        if self.sc_size == Size::default() {
            self.size
        } else {
            self.sc_size
        }
    }
    /// `SyncScaledPos` (FULL MENU): `sc_pos/sc_size = pos/size` —
    /// минимальный CalcPosition/CalcSizes для recording-draw до
    /// подключения W3-B149; повторный вызов идемпотентен.
    pub fn sync_sc_pos_size(&mut self) {
        self.sc_pos = self.pos;
        self.sc_size = self.size;
    }
    /// `SetNameAndStatus(name, status)` (BaseItem.h:152).
    pub fn set_name_and_status(&mut self, name: &str, status: &str) {
        self.sz_name = Some(name.to_owned());
        self.sz_status_text = Some(status.to_owned());
    }
    /// `SetCoord(x, y)` (BaseItem.h:144).
    pub fn set_coord(&mut self, x: i32, y: i32) {
        self.pos = Point::new(x, y);
    }
    pub fn set_size(&mut self, w: i32, h: i32) {
        self.size = Size::new(w, h);
    }
    /// `SetRect(x, y, w, h)` (BaseItem.h:146).
    pub fn set_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.set_coord(x, y);
        self.set_size(w, h);
    }
    /// `SetGrayed(bool)` (BaseItem.h:105-109).
    pub fn set_grayed(&mut self, grayed: bool) {
        if grayed {
            self.i_flags |= QMF_GRAYED;
        } else {
            self.i_flags &= !QMF_GRAYED;
        }
    }
    pub fn is_grayed(&self) -> bool {
        self.i_flags & QMF_GRAYED != 0
    }
    /// `Show()` (BaseItem.h:78).
    pub fn show(&mut self) {
        self.i_flags &= !QMF_HIDDEN;
    }
    /// `Hide()` (BaseItem.h:83).
    pub fn hide(&mut self) {
        self.i_flags |= QMF_HIDDEN;
    }
    /// `IsVisible()` (BaseItem.h:86).
    pub fn is_visible(&self) -> bool {
        self.i_flags & QMF_HIDDEN == 0
    }
}
pub type CMenuBaseItem = MenuBaseItem;

/// dedup: картинка `CMenuPicButton` — обе перегрузки `SetPicture`
/// (PicButton.h:43-44).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ButtonPicture {
    Default(EDefaultBtns),
    Path(String),
}
impl Default for ButtonPicture {
    fn default() -> Self {
        ButtonPicture::Default(EDefaultBtns::NewGame)
    }
}

/// dedup: `CMenuPicButton` в объёме Main.cpp (PicButton.h:33-59).
/// Ctor: `bEnableTransitions = true`, `eFocusAnimation = QM_HIGHLIGHTIFFOCUS`,
/// `iFlags = QMF_DROPSHADOW`, `m_iLastFocusTime = -512`, `bPulse = false`,
/// `SetSize(UI_BUTTONS_WIDTH, UI_BUTTONS_HEIGHT)`, `button_id = 0`.
pub struct PicButton {
    pub base: MenuBaseItem,
    pub picture: ButtonPicture,
    pub button_id: i32,
    pub b_enable_transitions: bool,
    pub b_pulse: bool,
}
impl Default for PicButton {
    fn default() -> Self {
        Self::new()
    }
}
impl PicButton {
    pub fn new() -> Self {
        let mut base = MenuBaseItem::new();
        base.i_flags = QMF_DROPSHADOW;
        base.e_focus_animation = QM_HIGHLIGHTIFFOCUS;
        base.set_size(UI_BUTTONS_WIDTH, UI_BUTTONS_HEIGHT);
        Self {
            base,
            picture: ButtonPicture::default(),
            button_id: 0,
            b_enable_transitions: true,
            b_pulse: false,
        }
    }
    /// `SetPicture(EDefaultBtns)` (PicButton.cpp:288-298). Загрузка
    /// `hPic` — движковая часть (NEEDS).
    pub fn set_picture_default(&mut self, id: EDefaultBtns) {
        self.button_id = id.as_i32();
        self.picture = ButtonPicture::Default(id);
    }
    /// `SetPicture(const char *filename)` (PicButton.cpp:300-305).
    pub fn set_picture_path(&mut self, filename: &str) {
        self.picture = ButtonPicture::Path(filename.to_owned());
    }
    /// Выбор callback при `QM_RELEASED` (BaseItem.cpp:137-140):
    /// `onReleasedClActive`, если задан И `CL_IsActive()` (short-circuit —
    /// `CL_IsActive` не дёргается без заданного cl-варианта), иначе
    /// `onReleased`. Возвращается owned-копия (в C++ — сам callback).
    pub fn released_callback(&self, eng: &dyn MainEngine) -> EventCallback {
        if self.base.on_released_cl_active.is_some() && eng.cl_is_active() {
            self.base.on_released_cl_active.clone()
        } else {
            self.base.on_released.clone()
        }
    }
}
impl std::ops::Deref for PicButton {
    type Target = MenuBaseItem;
    fn deref(&self) -> &MenuBaseItem {
        &self.base
    }
}
impl std::ops::DerefMut for PicButton {
    fn deref_mut(&mut self) -> &mut MenuBaseItem {
        &mut self.base
    }
}
pub type CMenuPicButton = PicButton;

/// dedup: `CMenuBitmap` (Bitmap.h:23-56): `SetPicture(pic, focus, press)`
/// только сохраняет пути (fallback `focus = pic` при NULL делается в
/// `VidInit` Bitmap.cpp — здесь не моделируется, см. NEEDS).
pub struct MenuBitmap {
    pub base: MenuBaseItem,
    pub sz_pic: Option<String>,
    pub sz_focus_pic: Option<String>,
    pub sz_press_pic: Option<String>,
}
impl Default for MenuBitmap {
    fn default() -> Self {
        Self::new()
    }
}
impl MenuBitmap {
    pub fn new() -> Self {
        Self {
            base: MenuBaseItem::new(),
            sz_pic: None,
            sz_focus_pic: None,
            sz_press_pic: None,
        }
    }
    /// `SetPicture(const char *pic, const char *focusPic = NULL, const char *pressPic = NULL)`.
    pub fn set_picture(&mut self, pic: &str, focus_pic: &str, press_pic: &str) {
        self.sz_pic = Some(pic.to_owned());
        self.sz_focus_pic = Some(focus_pic.to_owned());
        self.sz_press_pic = Some(press_pic.to_owned());
    }
}
impl std::ops::Deref for MenuBitmap {
    type Target = MenuBaseItem;
    fn deref(&self) -> &MenuBaseItem {
        &self.base
    }
}
impl std::ops::DerefMut for MenuBitmap {
    fn deref_mut(&mut self) -> &mut MenuBaseItem {
        &mut self.base
    }
}
pub type CMenuBitmap = MenuBitmap;

/// dedup: `CMenuBannerBitmap` (Bitmap.h:64-80) как база вложенного
/// `CMenuMainBanner`: ctor ставит `iFlags = QMF_INACTIVE`, rect
/// `(72, 72, 736, 128)`, `QM_DRAWADDITIVE`. `SetCharSize(QM_BIGFONT)` —
/// dedup (значение шрифта здесь не хранится).
pub struct MainBannerBitmap {
    pub base: MenuBaseItem,
    pub render_mode: u32,
}
impl Default for MainBannerBitmap {
    fn default() -> Self {
        Self::new()
    }
}
impl MainBannerBitmap {
    pub fn new() -> Self {
        let mut base = MenuBaseItem::new();
        base.i_flags = QMF_INACTIVE;
        base.set_rect(UI_BANNER_POSX, UI_BANNER_POSY, UI_BANNER_WIDTH, UI_BANNER_HEIGHT);
        Self {
            base,
            render_mode: QM_DRAWADDITIVE,
        }
    }
}
impl std::ops::Deref for MainBannerBitmap {
    type Target = MenuBaseItem;
    fn deref(&self) -> &MenuBaseItem {
        &self.base
    }
}
impl std::ops::DerefMut for MainBannerBitmap {
    fn deref_mut(&mut self) -> &mut MenuBaseItem {
        &mut self.base
    }
}
pub type CMenuMainBanner = MainBannerBitmap;

/// dedup: `CMenuBackgroundBitmap` (BackgroundBitmap.h:28-56) в объёме
/// Main.cpp: только статик `s_bEnableLogoMovie` (инит. `false`,
/// BackgroundBitmap.cpp:23; ставится в LoadBackground/VidInit), читаемый
/// через `ShouldDrawLogoMovie()` (строка 87).
#[derive(Default)]
pub struct MenuBackgroundBitmap {
    pub base: MenuBaseItem,
    pub enable_logo_movie: bool,
    // --- FULL MENU draw/background (аддитивно) ---
    /// `bForceColor` (диалоги; W3-B147 ctor `false`).
    pub b_force_color: bool,
    /// `bForceWON` (хранится, в Draw этого файла не читается — как в C).
    pub b_force_won: bool,
    /// `colorBase` по умолчанию `0xFF505050` (BackgroundBitmap VidInit).
    pub color_base: u32,
}
impl MenuBackgroundBitmap {
    pub fn new() -> Self {
        let mut s = Self::default();
        // C ctor BackgroundBitmap: QMF_INACTIVE|QMF_DISABLESCAILING
        // (FULL MENU: иначе курсор садится на фон; dedup-base его не ставил).
        s.base.i_flags = QMF_INACTIVE | QMF_DISABLESCAILING;
        s.b_force_color = false;
        s.b_force_won = false;
        s.color_base = 0xFF50_5050;
        s
    }
    pub fn should_draw_logo_movie(&self) -> bool {
        self.enable_logo_movie
    }
    /// `QMF_INACTIVE|QMF_DISABLESCAILING` ctor BackgroundBitmap.cpp.
    pub fn background_flags() -> u32 {
        QMF_INACTIVE | QMF_DISABLESCAILING
    }
}
impl std::ops::Deref for MenuBackgroundBitmap {
    type Target = MenuBaseItem;
    fn deref(&self) -> &MenuBaseItem {
        &self.base
    }
}
impl std::ops::DerefMut for MenuBackgroundBitmap {
    fn deref_mut(&mut self) -> &mut MenuBaseItem {
        &mut self.base
    }
}
pub type CMenuBackgroundBitmap = MenuBackgroundBitmap;

/// dedup: `CMenuYesNoMessageBox` (YesNoMessageBox.h:25-63) в объёме
/// Main.cpp: `SetMessage`, `onPositive`, `Show`, `IsVisible`, `Link`.
/// `bAutoHide = true` по умолчанию (ctor YesNoMessageBox.cpp:27);
/// `QMF_DIALOG` в ctor — dedup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct YesNoMessageBox {
    pub message: Option<String>,
    pub on_positive: EventCallback,
    pub on_negative: EventCallback,
    pub visible: bool,
    /// `Link(parent)` (строка 277): в оригинале — указатель на holder.
    pub linked: bool,
    pub b_auto_hide: bool,
}
impl Default for YesNoMessageBox {
    fn default() -> Self {
        Self {
            message: None,
            on_positive: EventCallback::None,
            on_negative: EventCallback::None,
            visible: false,
            linked: false,
            b_auto_hide: true,
        }
    }
}
impl YesNoMessageBox {
    pub fn new() -> Self {
        Self::default()
    }
    /// `SetMessage(const char *msg)` (YesNoMessageBox.cpp:151-154).
    pub fn set_message(&mut self, msg: &str) {
        self.message = Some(msg.to_owned());
    }
    pub fn show(&mut self) {
        self.visible = true;
    }
    pub fn hide(&mut self) {
        self.visible = false;
    }
    pub fn is_visible(&self) -> bool {
        self.visible
    }
    /// `Link(CMenuItemsHolder *h)` (BaseWindow.h:78) — здесь только флаг.
    pub fn link(&mut self) {
        self.linked = true;
    }
}
pub type CMenuYesNoMessageBox = YesNoMessageBox;

/// Один слот в порядке `AddItem` из `_Init` (строки 279-302).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemKind {
    Background,
    Banner,
    Console,
    Disconnect,
    ResumeGame,
    NewGame,
    HazardCourse,
    SaveRestore,
    Configuration,
    MultiPlayer,
    CustomGame,
    Previews,
    Quit,
    MinimizeBtn,
    QuitButton,
}

/// Pic-кнопка главного меню для [`MenuMain::release_pic_button`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonSlot {
    Console,
    ResumeGame,
    Disconnect,
    NewGame,
    HazardCourse,
    Configuration,
    SaveRestore,
    MultiPlayer,
    CustomGame,
    Previews,
    Quit,
}

/// Bitmap-кнопка правого верхнего угла для [`MenuMain::release_bitmap_button`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BitmapSlot {
    MinimizeBtn,
    QuitButton,
}

// ---------------------------------------------------------------------
// CMenuMain
// ---------------------------------------------------------------------

/// `CMenuMain : CMenuFramework` (Main.cpp:38-81), композиция вместо
/// наследования. Поля — дословно члены класса; `background`/`banner`
/// в оригинале унаследованы от `CMenuBaseWindow`/`CMenuFramework`.
pub struct MenuMain {
    pub name: String,
    pub background: MenuBackgroundBitmap,
    pub banner: MainBannerBitmap,
    pub console: PicButton,
    pub resume_game: PicButton,
    pub disconnect: PicButton,
    pub new_game: PicButton,
    pub hazard_course: PicButton,
    pub configuration: PicButton,
    pub save_restore: PicButton,
    pub multi_player: PicButton,
    pub custom_game: PicButton,
    pub previews: PicButton,
    pub quit: PicButton,
    /// `minimizeBtn` (строка 73).
    pub minimize_btn: MenuBitmap,
    /// `quitButton` (строка 74).
    pub quit_button: MenuBitmap,
    /// Quit/disconnect/hazard диалог (строка 77).
    pub dialog: YesNoMessageBox,
    pub b_train_map: bool,
    pub b_custom_game: bool,
    /// Порядок `AddItem` из `_Init` (строки 279-302).
    pub items: Vec<ItemKind>,
    /// `Show()` вызывался (строка 391) — флаг вместо стека окон (dedup).
    pub shown: bool,
    // --- FULL MENU (аддитивно): ItemsHolder-курсор/фокус ---
    /// `m_iCursor` (ItemsHolder; -1 — ещё не выставлен).
    pub cursor: i32,
    /// `m_iCursorPrev`.
    pub cursor_prev: i32,
    /// Framework Draw статики: `statusFadeTime`/`lastItem` (здесь полями).
    pub status_fade_time: i32,
    pub last_item_kind: Option<ItemKind>,
}
pub type CMenuMain = MenuMain;

impl MenuMain {
    /// `CMenuMain() : CMenuFramework("CMenuMain")` (строка 41).
    pub fn new() -> Self {
        Self {
            name: MENU_MAIN_NAME.to_owned(),
            background: MenuBackgroundBitmap::new(),
            banner: MainBannerBitmap::new(),
            console: PicButton::new(),
            resume_game: PicButton::new(),
            disconnect: PicButton::new(),
            new_game: PicButton::new(),
            hazard_course: PicButton::new(),
            configuration: PicButton::new(),
            save_restore: PicButton::new(),
            multi_player: PicButton::new(),
            custom_game: PicButton::new(),
            previews: PicButton::new(),
            quit: PicButton::new(),
            minimize_btn: MenuBitmap::new(),
            quit_button: MenuBitmap::new(),
            dialog: YesNoMessageBox::new(),
            b_train_map: false,
            b_custom_game: false,
            items: Vec::new(),
            shown: false,
            cursor: -1,
            cursor_prev: -1,
            status_fade_time: 0,
            last_item_kind: None,
        }
    }

    /// `Show()` главного меню (`UI_Main_Menu`, строка 391; в оригинале —
    /// `CMenuFramework::Show`). Здесь — флаг `shown` (dedup).
    pub fn show(&mut self) {
        self.shown = true;
    }
    pub fn is_shown(&self) -> bool {
        self.shown
    }

    fn base_mut_for_item(&mut self, item: ItemKind) -> &mut MenuBaseItem {
        match item {
            ItemKind::Background => &mut self.background.base,
            ItemKind::Banner => &mut self.banner.base,
            ItemKind::Console => &mut self.console.base,
            ItemKind::Disconnect => &mut self.disconnect.base,
            ItemKind::ResumeGame => &mut self.resume_game.base,
            ItemKind::NewGame => &mut self.new_game.base,
            ItemKind::HazardCourse => &mut self.hazard_course.base,
            ItemKind::SaveRestore => &mut self.save_restore.base,
            ItemKind::Configuration => &mut self.configuration.base,
            ItemKind::MultiPlayer => &mut self.multi_player.base,
            ItemKind::CustomGame => &mut self.custom_game.base,
            ItemKind::Previews => &mut self.previews.base,
            ItemKind::Quit => &mut self.quit.base,
            ItemKind::MinimizeBtn => &mut self.minimize_btn.base,
            ItemKind::QuitButton => &mut self.quit_button.base,
        }
    }

    /// `AddItem(CMenuBaseItem&)` (ItemsHolder.h:55) — dedup: очистить
    /// `QMF_HASMOUSEFOCUS|QMF_HIDDENBYPARENT` и дописать в список.
    /// Хук `item->Init()` здесь не вызывается (как в Framework-портах).
    /// Повторный `_Init` в оригинале элементы не очищает — здесь так же:
    /// список только растёт (дословно).
    pub fn add_item(&mut self, item: ItemKind) {
        let base = self.base_mut_for_item(item);
        base.i_flags &= !(QMF_HASMOUSEFOCUS | QMF_HIDDENBYPARENT);
        self.items.push(item);
    }

    pub fn pic_button(&self, slot: ButtonSlot) -> &PicButton {
        match slot {
            ButtonSlot::Console => &self.console,
            ButtonSlot::ResumeGame => &self.resume_game,
            ButtonSlot::Disconnect => &self.disconnect,
            ButtonSlot::NewGame => &self.new_game,
            ButtonSlot::HazardCourse => &self.hazard_course,
            ButtonSlot::Configuration => &self.configuration,
            ButtonSlot::SaveRestore => &self.save_restore,
            ButtonSlot::MultiPlayer => &self.multi_player,
            ButtonSlot::CustomGame => &self.custom_game,
            ButtonSlot::Previews => &self.previews,
            ButtonSlot::Quit => &self.quit,
        }
    }
    pub fn pic_button_mut(&mut self, slot: ButtonSlot) -> &mut PicButton {
        match slot {
            ButtonSlot::Console => &mut self.console,
            ButtonSlot::ResumeGame => &mut self.resume_game,
            ButtonSlot::Disconnect => &mut self.disconnect,
            ButtonSlot::NewGame => &mut self.new_game,
            ButtonSlot::HazardCourse => &mut self.hazard_course,
            ButtonSlot::Configuration => &mut self.configuration,
            ButtonSlot::SaveRestore => &mut self.save_restore,
            ButtonSlot::MultiPlayer => &mut self.multi_player,
            ButtonSlot::CustomGame => &mut self.custom_game,
            ButtonSlot::Previews => &mut self.previews,
            ButtonSlot::Quit => &mut self.quit,
        }
    }
    pub fn bitmap_button(&self, slot: BitmapSlot) -> &MenuBitmap {
        match slot {
            BitmapSlot::MinimizeBtn => &self.minimize_btn,
            BitmapSlot::QuitButton => &self.quit_button,
        }
    }
    pub fn bitmap_button_mut(&mut self, slot: BitmapSlot) -> &mut MenuBitmap {
        match slot {
            BitmapSlot::MinimizeBtn => &mut self.minimize_btn,
            BitmapSlot::QuitButton => &mut self.quit_button,
        }
    }

    // --- CMenuMainBanner::Draw (строки 85-105) ---

    /// Рисует логотип, если условия оригинала выполнены; возвращает,
    /// был ли вызов `DrawLogo`. В C++ метод обращается к глобальному
    /// `uiMain.background` — здесь к `self.background` этого экземпляра.
    pub fn banner_draw(&self, eng: &mut dyn MainEngine, ui: &UiStaticSnapshot) -> bool {
        if !self.background.should_draw_logo_movie() {
            return false; // no logos for steam background
        }
        if eng.get_logo_length() <= LOGO_MIN_LENGTH || eng.get_logo_width() <= LOGO_MIN_WIDTH {
            return false; // don't draw stub logo (GoldSrc rules)
        }
        let rect = logo_rect(
            ui.screen_width,
            ui.screen_height,
            ui.scale_y,
            eng.get_logo_width(),
            eng.get_logo_height(),
        );
        eng.draw_logo(LOGO_FILE, rect.x, rect.y, rect.width, rect.height);
        true
    }

    // --- Диалоги и hazard course (строки 107-130, 160-175) ---

    /// `QuitDialog(void *pExtra = NULL)` (строки 107-116); `pExtra` в
    /// оригинале не используется.
    pub fn quit_dialog(&mut self, eng: &mut dyn MainEngine) {
        if eng.cl_is_active()
            && eng.get_cvar_float("host_serverstate") != 0.0
            && eng.get_cvar_float("maxplayers") == 1.0
        {
            let msg = eng.localize("StringsList_235");
            self.dialog.set_message(&msg);
        } else {
            let msg = eng.localize("StringsList_236");
            self.dialog.set_message(&msg);
        }
        self.dialog.on_positive = EventCallback::command(false, "quit\n");
        self.dialog.show();
    }

    /// `DisconnectDialogCb` (строки 118-123).
    pub fn disconnect_dialog_cb(&mut self, eng: &mut dyn MainEngine) {
        self.dialog.on_positive = EventCallback::command(
            false,
            "cmd disconnect;endgame disconnect;wait;wait;wait;menu_options;menu_main\n",
        );
        let msg = eng.localize("Really disconnect?");
        self.dialog.set_message(&msg);
        self.dialog.show();
    }

    /// `HazardCourseDialogCb` (строки 125-130).
    pub fn hazard_course_dialog_cb(&mut self, eng: &mut dyn MainEngine) {
        self.dialog.on_positive = EventCallback::action(MainAction::HazardCourseCb);
        let msg = eng.localize("StringsList_234");
        self.dialog.set_message(&msg);
        self.dialog.show();
    }

    /// `HazardCourseCb` (строки 160-175).
    pub fn hazard_course_cb(&mut self, eng: &mut dyn MainEngine) {
        if eng.get_cvar_float("host_serverstate") != 0.0
            && eng.get_cvar_float("maxplayers") > 1.0
        {
            let msg = eng.localize("end of the game");
            eng.host_end_game(&msg);
        }
        eng.cvar_set_value("skill", 1.0);
        eng.cvar_set_value("deathmatch", 0.0);
        eng.cvar_set_value("teamplay", 0.0);
        eng.cvar_set_value("pausable", 1.0); // singleplayer is always allowing pause
        eng.cvar_set_value("coop", 0.0);
        eng.cvar_set_value("maxplayers", 1.0); // singleplayer
        eng.play_background_track(None, None);
        eng.client_cmd(false, "hazardcourse\n");
    }

    // --- KeyDown (строки 137-153) ---

    /// `CMenuMain::KeyDown(int key)` (строки 137-153): Escape при
    /// активном клиенте — `UI_CloseMenu()` (если диалог не виден);
    /// без клиента — quit-диалог. В обоих случаях `true` (событие
    /// поглощено). Иначе — `CMenuFramework::KeyDown(key)`.
    pub fn key_down(
        &mut self,
        key: i32,
        eng: &mut dyn MainEngine,
        base: &mut dyn FrameworkBaseOps,
    ) -> bool {
        if is_escape(key) {
            if eng.cl_is_active() {
                if !self.dialog.is_visible() {
                    eng.ui_close_menu();
                }
            } else {
                self.quit_dialog(eng);
            }
            return true;
        }
        base.base_key_down(key)
    }

    // --- Вызов колбэков ---

    /// Исполнение одного именованного действия (см. [`MainAction`]).
    pub fn invoke_action(&mut self, action: MainAction, eng: &mut dyn MainEngine) {
        match action {
            MainAction::CloseMenu => eng.ui_close_menu(),
            MainAction::NewGameMenu => eng.ui_new_game_menu(),
            MainAction::LoadGameMenu => eng.ui_load_game_menu(),
            MainAction::SaveLoadMenu => eng.ui_save_load_menu(),
            MainAction::MultiPlayerMenu => eng.ui_multiplayer_menu(),
            MainAction::OptionsMenu => eng.ui_options_menu(),
            MainAction::CustomGameMenu => eng.ui_custom_game_menu(),
            MainAction::Console => {
                eng.ui_set_active_menu(false);
                eng.key_set_dest(KEY_CONSOLE);
            }
            MainAction::ShellExecutePreviews => {
                let url = eng.menu_string(IDS_MEDIA_PREVIEWURL);
                eng.shell_execute(&url, None, false);
            }
            MainAction::DisconnectDialogCb => self.disconnect_dialog_cb(eng),
            MainAction::HazardCourseDialogCb => self.hazard_course_dialog_cb(eng),
            MainAction::HazardCourseCb => self.hazard_course_cb(eng),
            MainAction::QuitDialog => self.quit_dialog(eng),
        }
    }

    /// Вызов `CEventCallback`: `None` — ничего (в C++ `if (callback)`),
    /// `Command` — `ClientCmd(execute_now, ...)`, `Action` — по таблице выше.
    pub fn invoke_callback(&mut self, callback: &EventCallback, eng: &mut dyn MainEngine) {
        match callback {
            EventCallback::None => {}
            EventCallback::Command {
                execute_now,
                command,
            } => {
                let execute_now = *execute_now;
                let command = command.clone();
                eng.client_cmd(execute_now, &command);
            }
            EventCallback::Action(action) => {
                let action = *action;
                self.invoke_action(action, eng);
            }
        }
    }

    /// `QM_RELEASED` для pic-кнопки: выбор cl-active/onReleased
    /// ([`PicButton::released_callback`]) и вызов. Callback клонируется
    /// до вызова, т.к. действия могут мутировать `self` (диалоги).
    pub fn release_pic_button(&mut self, slot: ButtonSlot, eng: &mut dyn MainEngine) {
        let callback = self.pic_button(slot).released_callback(eng);
        self.invoke_callback(&callback, eng);
    }

    /// `QM_RELEASED` для угловой bitmap-кнопки (cl-варианта нет).
    pub fn release_bitmap_button(&mut self, slot: BitmapSlot, eng: &mut dyn MainEngine) {
        let callback = self.bitmap_button(slot).on_released.clone();
        self.invoke_callback(&callback, eng);
    }

    /// Нажатие «Yes» в диалоге (YesNoMessageBox.cpp:46-53):
    /// `if (bAutoHide) Hide(); onPositive(this);`
    pub fn press_dialog_positive(&mut self, eng: &mut dyn MainEngine) {
        if self.dialog.b_auto_hide {
            self.dialog.hide();
        }
        let callback = self.dialog.on_positive.clone();
        self.invoke_callback(&callback, eng);
    }

    // --- _Init (строки 177-303) ---

    /// `CMenuMain::_Init()` (строки 177-303). `game_info` —
    /// `gMenu.m_gameinfo`. Порядок присваиваний и проверок — дословный.
    pub fn init(&mut self, eng: &mut dyn MainEngine, game_info: &GameInfo) {
        if !game_info.trainmap.is_empty()
            && !stricmp_eq(&game_info.trainmap, &game_info.startmap)
        {
            self.b_train_map = true;
        } else {
            self.b_train_map = false;
        }

        if eng.get_cvar_float("host_allow_changegame") != 0.0 {
            self.b_custom_game = true;
        } else {
            self.b_custom_game = false;
        }

        // console
        let name = eng.localize("GameUI_Console");
        let status = eng.localize("Show console");
        self.console.set_name_and_status(&name, &status);
        self.console.i_flags |= QMF_NOTIFY;
        self.console.set_picture_default(PC_CONSOLE);
        self.console.on_released = EventCallback::action(MainAction::Console);

        let name = eng.localize("GameUI_GameMenu_ResumeGame");
        let status = eng.localize("StringsList_188");
        self.resume_game.set_name_and_status(&name, &status);
        self.resume_game.set_picture_default(PC_RESUME_GAME);
        self.resume_game.i_flags |= QMF_NOTIFY;
        self.resume_game.on_released = EventCallback::action(MainAction::CloseMenu);

        let name = eng.localize("GameUI_GameMenu_Disconnect");
        let status = eng.localize("Disconnect from server");
        self.disconnect.set_name_and_status(&name, &status);
        self.disconnect.set_picture_default(PC_DISCONNECT);
        self.disconnect.i_flags |= QMF_NOTIFY;
        self.disconnect.on_released =
            EventCallback::action(MainAction::DisconnectDialogCb);

        let name = eng.localize("GameUI_NewGame");
        let status = eng.localize("StringsList_189");
        self.new_game.set_name_and_status(&name, &status);
        self.new_game.set_picture_default(PC_NEW_GAME);
        self.new_game.i_flags |= QMF_NOTIFY;
        self.new_game.on_released = EventCallback::action(MainAction::NewGameMenu);

        let name = eng.localize("GameUI_TrainingRoom");
        let status = eng.localize("StringsList_190");
        self.hazard_course.set_name_and_status(&name, &status);
        self.hazard_course.set_picture_default(PC_HAZARD_COURSE);
        self.hazard_course.i_flags |= QMF_NOTIFY;
        self.hazard_course.on_released_cl_active =
            EventCallback::action(MainAction::HazardCourseDialogCb);
        self.hazard_course.on_released =
            EventCallback::action(MainAction::HazardCourseCb);

        let name = eng.localize("GameUI_Multiplayer");
        let status = eng.localize("StringsList_198");
        self.multi_player.set_name_and_status(&name, &status);
        self.multi_player.set_picture_default(PC_MULTIPLAYER);
        self.multi_player.i_flags |= QMF_NOTIFY;
        self.multi_player.on_released = EventCallback::action(MainAction::MultiPlayerMenu);

        let name = eng.localize("GameUI_Options");
        let status = eng.localize("StringsList_193");
        self.configuration.set_name_and_status(&name, &status);
        self.configuration.set_picture_default(PC_CONFIG);
        self.configuration.i_flags |= QMF_NOTIFY;
        self.configuration.on_released = EventCallback::action(MainAction::OptionsMenu);

        // Имя/пиктограмма saveRestore задаются только в _VidInit.
        self.save_restore.i_flags |= QMF_NOTIFY;
        self.save_restore.on_released_cl_active =
            EventCallback::action(MainAction::SaveLoadMenu);
        self.save_restore.on_released = EventCallback::action(MainAction::LoadGameMenu);

        let name = eng.localize("GameUI_ChangeGame");
        let status = eng.localize("StringsList_530");
        self.custom_game.set_name_and_status(&name, &status);
        self.custom_game.set_picture_default(PC_CUSTOM_GAME);
        self.custom_game.i_flags |= QMF_NOTIFY;
        self.custom_game.on_released = EventCallback::action(MainAction::CustomGameMenu);

        let name = eng.localize("Previews");
        let status = eng.localize("StringsList_400");
        self.previews.set_name_and_status(&name, &status);
        self.previews.set_picture_default(PC_PREVIEWS);
        self.previews.i_flags |= QMF_NOTIFY;
        self.previews.on_released =
            EventCallback::action(MainAction::ShellExecutePreviews);

        let name = eng.localize("GameUI_GameMenu_Quit");
        let status = eng.localize("StringsList_236");
        self.quit.set_name_and_status(&name, &status);
        self.quit.set_picture_default(PC_QUIT);
        self.quit.i_flags |= QMF_NOTIFY;
        self.quit.on_released = EventCallback::action(MainAction::QuitDialog);

        self.quit_button
            .set_picture(ART_CLOSEBTN_N, ART_CLOSEBTN_F, ART_CLOSEBTN_D);
        self.quit_button.i_flags = QMF_MOUSEONLY;
        self.quit_button.e_focus_animation = QM_HIGHLIGHTIFFOCUS;
        self.quit_button.on_released = EventCallback::action(MainAction::QuitDialog);

        self.minimize_btn
            .set_picture(ART_MINIMIZE_N, ART_MINIMIZE_F, ART_MINIMIZE_D);
        self.minimize_btn.i_flags = QMF_MOUSEONLY;
        self.minimize_btn.e_focus_animation = QM_HIGHLIGHTIFFOCUS;
        self.minimize_btn.on_released = EventCallback::command(false, "minimize\n");

        if game_info.gamemode == GAME_MULTIPLAYER_ONLY || game_info.startmap.is_empty() {
            self.new_game.set_grayed(true);
        }

        if game_info.gamemode == GAME_SINGLEPLAYER_ONLY {
            self.multi_player.set_grayed(true);
        }

        if game_info.gamemode == GAME_MULTIPLAYER_ONLY {
            self.save_restore.set_grayed(true);
            self.hazard_course.set_grayed(true);
        }

        // server.dll needs for reading savefiles or startup newgame
        if !eng.check_game_dll() {
            self.save_restore.set_grayed(true);
            self.hazard_course.set_grayed(true);
            self.new_game.set_grayed(true);
        }

        self.dialog.link();

        self.add_item(ItemKind::Background);
        self.add_item(ItemKind::Banner);

        if eng.get_cvar_float("developer") != 0.0 {
            self.add_item(ItemKind::Console);
        }

        self.add_item(ItemKind::Disconnect);
        self.add_item(ItemKind::ResumeGame);
        self.add_item(ItemKind::NewGame);

        if self.b_train_map {
            self.add_item(ItemKind::HazardCourse);
        }

        self.add_item(ItemKind::SaveRestore);
        self.add_item(ItemKind::Configuration);
        self.add_item(ItemKind::MultiPlayer);

        if self.b_custom_game {
            self.add_item(ItemKind::CustomGame);
        }

        self.add_item(ItemKind::Previews);
        self.add_item(ItemKind::Quit);
        self.add_item(ItemKind::MinimizeBtn);
        self.add_item(ItemKind::QuitButton);
    }

    // --- _VidInit (строки 310-364) ---

    /// `CMenuMain::_VidInit()` (строки 310-364). Порядок и повторные
    /// вызовы `CL_IsActive()`/`GetCvarFloat("developer")` — как в оригинале.
    pub fn vid_init(
        &mut self,
        eng: &mut dyn MainEngine,
        ui: &UiStaticSnapshot,
        base: &mut dyn FrameworkBaseOps,
    ) {
        if eng.cl_is_active() {
            self.resume_game.show();
            self.disconnect.show();
        } else {
            self.resume_game.hide();
            self.disconnect.hide();
        }

        if eng.get_cvar_float("developer") != 0.0 {
            self.console.pos.y = if eng.cl_is_active() {
                CONSOLE_Y_ACTIVE
            } else {
                CONSOLE_Y_INACTIVE
            };
        }

        base.clear_button_stack();

        self.console.pos.x = BUTTON_X;
        self.resume_game.set_coord(BUTTON_X, RESUME_Y);
        self.disconnect.set_coord(BUTTON_X, DISCONNECT_Y);
        self.new_game.set_coord(BUTTON_X, NEW_GAME_Y);
        self.hazard_course.set_coord(BUTTON_X, HAZARD_COURSE_Y);

        if eng.cl_is_active() {
            let name = eng.localize("Save\\Load Game");
            let status = eng.localize("StringsList_192");
            self.save_restore.set_name_and_status(&name, &status);
            self.save_restore.set_picture_default(PC_SAVE_LOAD_GAME);
        } else {
            let name = eng.localize("GameUI_LoadGame");
            let status = eng.localize("StringsList_191");
            self.save_restore.set_name_and_status(&name, &status);
            self.save_restore.set_picture_default(PC_LOAD_GAME);
        }

        self.save_restore
            .set_coord(BUTTON_X, if self.b_train_map { 380 } else { 330 });
        self.configuration
            .set_coord(BUTTON_X, if self.b_train_map { 430 } else { 380 });
        self.multi_player
            .set_coord(BUTTON_X, if self.b_train_map { 480 } else { 430 });

        self.custom_game
            .set_coord(BUTTON_X, if self.b_train_map { 530 } else { 480 });

        self.previews.set_coord(
            BUTTON_X,
            if self.b_custom_game {
                if self.b_train_map {
                    580
                } else {
                    530
                }
            } else if self.b_train_map {
                530
            } else {
                480
            },
        );

        // too short execute string - not a real command
        if eng.menu_string(IDS_MEDIA_PREVIEWURL).len() <= PREVIEW_URL_MIN_LEN {
            self.previews.set_grayed(true);
        }

        self.quit.set_coord(
            BUTTON_X,
            if self.b_custom_game {
                if self.b_train_map {
                    630
                } else {
                    580
                }
            } else if self.b_train_map {
                580
            } else {
                530
            },
        );

        self.minimize_btn.set_rect(
            ui.width - MINIMIZE_BTN_X_OFFSET,
            CORNER_BTN_Y,
            CORNER_BTN_SIZE,
            CORNER_BTN_SIZE,
        );

        self.quit_button.set_rect(
            ui.width - QUIT_BTN_X_OFFSET,
            CORNER_BTN_Y,
            CORNER_BTN_SIZE,
            CORNER_BTN_SIZE,
        );

        // FULL MENU: минимальный CalcPosition/CalcSizes (sc = logical)
        // до подключения W3-B149; фон — на родителя (Framework pos/size).
        self.sync_all_sc_pos_size(ui);
        if self.background.base.size == Size::default() {
            self.background.base.set_size(ui.width, 768);
        }
        self.background.base.sync_sc_pos_size();
        // Первый видимый пункт под курсор (BaseWindow::Show MouseMove):
        // без курсора draw/status молчат — ставим на первый видимый.
        // first_visible_index возвращает -1 только когда items пуст;
        // здесь items уже заполнены init()'ом.
        if self.cursor < 0 {
            let first = self.first_visible_index();
            if first >= 0 {
                self.cursor = first;
                self.cursor_prev = -1;
                self.apply_keyboard_focus(first);
            }
        }
    }

    // --- FULL MENU: draw / input (аддитивно к C Main/Framework) ---

    /// `Point` слота из `items` (для курсора/фокуса).
    fn base_for_item(&self, item: ItemKind) -> &MenuBaseItem {
        match item {
            ItemKind::Background => &self.background.base,
            ItemKind::Banner => &self.banner.base,
            ItemKind::Console => &self.console.base,
            ItemKind::Disconnect => &self.disconnect.base,
            ItemKind::ResumeGame => &self.resume_game.base,
            ItemKind::NewGame => &self.new_game.base,
            ItemKind::HazardCourse => &self.hazard_course.base,
            ItemKind::SaveRestore => &self.save_restore.base,
            ItemKind::Configuration => &self.configuration.base,
            ItemKind::MultiPlayer => &self.multi_player.base,
            ItemKind::CustomGame => &self.custom_game.base,
            ItemKind::Previews => &self.previews.base,
            ItemKind::Quit => &self.quit.base,
            ItemKind::MinimizeBtn => &self.minimize_btn.base,
            ItemKind::QuitButton => &self.quit_button.base,
        }
    }

    fn base_mut_for_item_full(&mut self, item: ItemKind) -> &mut MenuBaseItem {
        self.base_mut_for_item(item)
    }

    /// Синхронизация scPos/scSize всех пунктов (FULL MENU stand-in
    /// для `CalcPosition/CalcSizes` W3-B149).
    pub fn sync_all_sc_pos_size(&mut self, _ui: &UiStaticSnapshot) {
        for i in 0..self.items.len() {
            let kind = self.items[i];
            self.base_mut_for_item_full(kind).sync_sc_pos_size();
        }
        // Пункты вне items (grayed/скрытые) тоже синхронизируем,
        // чтобы render_pos был детерминирован в draw.
        self.background.base.sync_sc_pos_size();
        self.banner.base.sync_sc_pos_size();
        self.console.base.sync_sc_pos_size();
        self.resume_game.base.sync_sc_pos_size();
        self.disconnect.base.sync_sc_pos_size();
        self.new_game.base.sync_sc_pos_size();
        self.hazard_course.base.sync_sc_pos_size();
        self.configuration.base.sync_sc_pos_size();
        self.save_restore.base.sync_sc_pos_size();
        self.multi_player.base.sync_sc_pos_size();
        self.custom_game.base.sync_sc_pos_size();
        self.previews.base.sync_sc_pos_size();
        self.quit.base.sync_sc_pos_size();
        self.minimize_btn.base.sync_sc_pos_size();
        self.quit_button.base.sync_sc_pos_size();
    }

    fn is_item_visible(&self, item: ItemKind) -> bool {
        let b = self.base_for_item(item);
        b.is_visible() && (b.i_flags & QMF_HIDDENBYPARENT) == 0
    }

    fn is_item_focusable(&self, item: ItemKind) -> bool {
        let b = self.base_for_item(item);
        self.is_item_visible(item)
            && (b.i_flags & (QMF_INACTIVE | QMF_MOUSEONLY)) == 0
    }

    fn first_visible_index(&self) -> i32 {
        for (i, &kind) in self.items.iter().enumerate() {
            if self.is_item_focusable(kind) {
                return i as i32;
            }
        }
        -1
    }

    fn apply_keyboard_focus(&mut self, idx: i32) {
        let kinds: Vec<ItemKind> = self.items.clone();
        for (i, kind) in kinds.iter().enumerate() {
            let b = self.base_mut_for_item_full(*kind);
            if i as i32 == idx {
                b.i_flags |= QMF_HASKEYBOARDFOCUS;
            } else {
                b.i_flags &= !QMF_HASKEYBOARDFOCUS;
            }
        }
    }

    /// `AdjustCursor(dir)` (ItemsHolder.cpp): шаг ±1 по focusable,
    /// wrap при `wrap_cursor=true` (дефолт Framework).
    pub fn adjust_cursor(&mut self, dir: i32) -> bool {
        if self.items.is_empty() || dir == 0 {
            return false;
        }
        let n = self.items.len() as i32;
        let start = if self.cursor < 0 {
            if dir > 0 {
                -1
            } else {
                n
            }
        } else {
            self.cursor
        };
        let mut idx = start;
        loop {
            idx += dir;
            if idx < 0 || idx >= n {
                idx = if dir > 0 { 0 } else { n - 1 };
                // wrap_cursor=true в ctor ItemsHolder (cpp:25)
                if idx == start {
                    return false;
                }
            }
            let kind = self.items[idx as usize];
            if self.is_item_focusable(kind) {
                self.cursor_prev = self.cursor;
                self.cursor = idx;
                self.apply_keyboard_focus(idx);
                return true;
            }
            if idx == start {
                return false;
            }
        }
    }

    /// `ItemAtCursor()` (ItemsHolder.cpp:397-407): вне диапазона или
    /// `QMF_INACTIVE` → `None`.
    pub fn item_at_cursor(&self) -> Option<ItemKind> {
        if self.cursor < 0 || self.cursor as usize >= self.items.len() {
            return None;
        }
        let kind = self.items[self.cursor as usize];
        let b = self.base_for_item(kind);
        if b.i_flags & QMF_INACTIVE != 0 {
            return None;
        }
        Some(kind)
    }

    fn cursor_kind(&self) -> Option<ItemKind> {
        if self.cursor < 0 || self.cursor as usize >= self.items.len() {
            None
        } else {
            Some(self.items[self.cursor as usize])
        }
    }

    /// `MouseMove(x,y)` подмножество (ItemsHolder.cpp:200-260):
    /// попадание в focusable-пункт → курсор + mousefocus. Возвращает
    /// попавший `ItemKind`.
    pub fn mouse_move(&mut self, x: i32, y: i32) -> Option<ItemKind> {
        let mut hit: Option<ItemKind> = None;
        for (i, &kind) in self.items.iter().enumerate().rev() {
            let b = self.base_for_item(kind);
            let p = b.render_pos();
            let s = b.render_size();
            let inside = x >= p.x && x <= p.x + s.w && y >= p.y && y <= p.y + s.h;
            if inside {
                hit = Some(kind);
                if self.is_item_focusable(kind) {
                    self.cursor_prev = self.cursor;
                    self.cursor = i as i32;
                    let cur = self.cursor;
                    let kinds: Vec<ItemKind> = self.items.clone();
                    // HASMOUSEFOCUS у hit, у prev — снять оба фокуса.
                    for (j, k2) in kinds.iter().enumerate() {
                        let bb = self.base_mut_for_item_full(*k2);
                        if j as i32 == cur {
                            bb.i_flags |= QMF_HASMOUSEFOCUS | QMF_HASKEYBOARDFOCUS;
                        } else {
                            bb.i_flags &= !(QMF_HASMOUSEFOCUS | QMF_HASKEYBOARDFOCUS);
                        }
                    }
                }
                break;
            }
        }
        hit
    }

    /// `KeyDown` для навигации/активации поверх CMain ESC-обвязки:
    /// стрелки/Tab → `adjust_cursor`, Enter/KP_Enter → `QM_PRESSED`
    /// пункту под курсором, `K_MOUSE1` → пункту по позиции курсора
    /// мыши (FULL MENU: mouse_pos задаёт интегратор). Остальное —
    /// существующий `key_down` (ESC + base fallback).
    pub fn key_down_full(
        &mut self,
        key: i32,
        mouse_x: i32,
        mouse_y: i32,
        eng: &mut dyn MainEngine,
        base: &mut dyn FrameworkBaseOps,
    ) -> bool {
        // Навигация (ItemsHolder KeyDown: UP/KP_UP/LEFT/KP_LEFT=-1,
        // DOWN/KP_DOWN/RIGHT/KP_RIGHT/TAB=+1).
        match key {
            K_UPARROW | K_KP_UPARROW | K_LEFTARROW | K_KP_LEFTARROW => {
                return self.adjust_cursor(-1);
            }
            K_DOWNARROW | K_KP_DOWNARROW | K_RIGHTARROW | K_KP_RIGHTARROW | K_TAB => {
                return self.adjust_cursor(1);
            }
            _ => {}
        }
        if key == K_MOUSE1 {
            if let Some(kind) = self.mouse_move(mouse_x, mouse_y) {
                return self.mouse_pressed(kind, eng);
            }
            return false;
        }
        if is_enter_key(key) {
            // C: ItemsHolder dispatch пункту под курсором; если курсор
            // ещё не выставлен/на inactive — первый focusable.
            if self.cursor < 0 {
                self.cursor = self.first_visible_index();
                self.apply_keyboard_focus(self.cursor);
            }
            if let Some(kind) = self.cursor_kind() {
                let bflags = self.base_for_item(kind).i_flags;
                if bflags & (QMF_GRAYED | QMF_INACTIVE) == 0
                    && bflags & QMF_MOUSEONLY == 0
                {
                    return self.press_item(kind, eng);
                }
            }
            return self.key_down(key, eng, base);
        }
        self.key_down(key, eng, base)
    }

    /// `KeyUp` (FULL MENU): Enter/KP_Enter/K_MOUSE1 отпускание →
    /// `QM_RELEASED` пункту (PicButton: звук launch, гейт SILENT).
    pub fn key_up(
        &mut self,
        key: i32,
        mouse_x: i32,
        mouse_y: i32,
        eng: &mut dyn MainEngine,
    ) -> bool {
        if is_enter_key(key) {
            if let Some(kind) = self.cursor_kind() {
                return self.release_item(kind, eng);
            }
            return false;
        }
        if key == K_MOUSE1 {
            if let Some(kind) = self.mouse_move(mouse_x, mouse_y) {
                return self.release_item(kind, eng);
            }
            return false;
        }
        let _ = self.dialog.is_visible();
        base_key_fallback(key)
    }

    fn mouse_pressed(&mut self, kind: ItemKind, _eng: &mut dyn MainEngine) -> bool {
        if !self.is_item_focusable(kind) && kind != ItemKind::MinimizeBtn && kind != ItemKind::QuitButton {
            // угловые MOUSEONLY-кнопки тоже нажимаемы мышью
            let b = self.base_for_item(kind);
            if b.i_flags & (QMF_GRAYED | QMF_INACTIVE) != 0 {
                return false;
            }
        }
        self.press_item(kind, _eng)
    }

    fn press_item(&mut self, kind: ItemKind, _eng: &mut dyn MainEngine) -> bool {
        match kind {
            ItemKind::Background | ItemKind::Banner => return false,
            ItemKind::Console => self.console.base.pressed = true,
            ItemKind::Disconnect => self.disconnect.base.pressed = true,
            ItemKind::ResumeGame => self.resume_game.base.pressed = true,
            ItemKind::NewGame => self.new_game.base.pressed = true,
            ItemKind::HazardCourse => self.hazard_course.base.pressed = true,
            ItemKind::SaveRestore => self.save_restore.base.pressed = true,
            ItemKind::Configuration => self.configuration.base.pressed = true,
            ItemKind::MultiPlayer => self.multi_player.base.pressed = true,
            ItemKind::CustomGame => self.custom_game.base.pressed = true,
            ItemKind::Previews => self.previews.base.pressed = true,
            ItemKind::Quit => self.quit.base.pressed = true,
            ItemKind::MinimizeBtn => self.minimize_btn.base.pressed = true,
            ItemKind::QuitButton => self.quit_button.base.pressed = true,
        }
        true
    }

    /// `QM_RELEASED` пункту: pressed=false, затем диспатч колбэка
    /// (PicButton `_Event(Released)` → звук → onReleased/onReleasedClActive).
    pub fn release_item(&mut self, kind: ItemKind, eng: &mut dyn MainEngine) -> bool {
        let was_pressed = match kind {
            ItemKind::Console => std::mem::replace(&mut self.console.base.pressed, false),
            ItemKind::Disconnect => std::mem::replace(&mut self.disconnect.base.pressed, false),
            ItemKind::ResumeGame => std::mem::replace(&mut self.resume_game.base.pressed, false),
            ItemKind::NewGame => std::mem::replace(&mut self.new_game.base.pressed, false),
            ItemKind::HazardCourse => std::mem::replace(&mut self.hazard_course.base.pressed, false),
            ItemKind::SaveRestore => std::mem::replace(&mut self.save_restore.base.pressed, false),
            ItemKind::Configuration => std::mem::replace(&mut self.configuration.base.pressed, false),
            ItemKind::MultiPlayer => std::mem::replace(&mut self.multi_player.base.pressed, false),
            ItemKind::CustomGame => std::mem::replace(&mut self.custom_game.base.pressed, false),
            ItemKind::Previews => std::mem::replace(&mut self.previews.base.pressed, false),
            ItemKind::Quit => std::mem::replace(&mut self.quit.base.pressed, false),
            ItemKind::MinimizeBtn => std::mem::replace(&mut self.minimize_btn.base.pressed, false),
            ItemKind::QuitButton => std::mem::replace(&mut self.quit_button.base.pressed, false),
            _ => false,
        };
        let _ = was_pressed;
        self.activate_item(kind, eng)
    }

    /// Активация пункта по kind (released-диспетчер для pic/bitmap).
    pub fn activate_item(&mut self, kind: ItemKind, eng: &mut dyn MainEngine) -> bool {
        match kind {
            ItemKind::Background | ItemKind::Banner => false,
            ItemKind::Console => {
                self.release_pic_button(ButtonSlot::Console, eng);
                true
            }
            ItemKind::Disconnect => {
                self.release_pic_button(ButtonSlot::Disconnect, eng);
                true
            }
            ItemKind::ResumeGame => {
                self.release_pic_button(ButtonSlot::ResumeGame, eng);
                true
            }
            ItemKind::NewGame => {
                self.release_pic_button(ButtonSlot::NewGame, eng);
                true
            }
            ItemKind::HazardCourse => {
                self.release_pic_button(ButtonSlot::HazardCourse, eng);
                true
            }
            ItemKind::SaveRestore => {
                self.release_pic_button(ButtonSlot::SaveRestore, eng);
                true
            }
            ItemKind::Configuration => {
                self.release_pic_button(ButtonSlot::Configuration, eng);
                true
            }
            ItemKind::MultiPlayer => {
                self.release_pic_button(ButtonSlot::MultiPlayer, eng);
                true
            }
            ItemKind::CustomGame => {
                self.release_pic_button(ButtonSlot::CustomGame, eng);
                true
            }
            ItemKind::Previews => {
                self.release_pic_button(ButtonSlot::Previews, eng);
                true
            }
            ItemKind::Quit => {
                self.release_pic_button(ButtonSlot::Quit, eng);
                true
            }
            ItemKind::MinimizeBtn => {
                self.release_bitmap_button(BitmapSlot::MinimizeBtn, eng);
                true
            }
            ItemKind::QuitButton => {
                self.release_bitmap_button(BitmapSlot::QuitButton, eng);
                true
            }
        }
    }

    // --- FULL MENU: Draw ---

    /// `Framework::Draw` + `ItemsHolder::Draw` + per-item Draw
    /// (FULL MENU recording-friendly):
    /// 1) `Base::Draw` → ItemsHolder: для каждого видимого пункта
    ///    `item->Draw()` в порядке `items` (background, banner, pic…)
    ///    + `ui_borderclip` красный бордер;
    /// 2) Framework статус-текст пункта под курсором по центру низа.
    /// Фон/баннер/pic рисуются командами в `backend` (интеграторский
    /// шов — `MainDrawBackend`) и дублируются в `Recording…`-совместимый
    /// журнал вызывающего через `draw` сам backend.
    pub fn draw(
        &self,
        ui: &UiStaticSnapshot,
        eng: &mut dyn MainEngine,
        backend: &mut dyn MainDrawBackend,
    ) {
        // --- ItemsHolder::Draw (cpp:309-329) ---
        for &kind in &self.items {
            let b = self.base_for_item(kind);
            if b.i_flags & QMF_HIDDENBYPARENT != 0 {
                continue;
            }
            if !self.is_item_visible(kind) {
                continue;
            }
            self.draw_item(kind, ui, eng, backend);
            if ui.border_clip {
                let p = b.render_pos();
                let s = b.render_size();
                backend.draw_rectangle(p, s, 0xFFFF_0000);
                if let Some(rec) = backend_as_recording(backend) {
                    let _ = rec;
                }
            }
        }
        // --- Framework::Draw статус (cpp:40-75) ---
        self.draw_status(ui, backend);
    }

    fn draw_status(&self, ui: &UiStaticSnapshot, backend: &mut dyn MainDrawBackend) {
        if let Some(kind) = self.item_at_cursor() {
            if self.last_item_kind != Some(kind) {
                // m_iLastFocusTime/statusFadeTime обновляет интегратор
                // (нужен &mut self); здесь только чтение fade-поля.
            }
            let b = self.base_for_item(kind);
            if let Some(status) = &b.sz_status_text {
                let alpha = status_alpha(ui.real_time, self.status_fade_time);
                let len = backend.console_string_len(status);
                let (r, g, bb) = unpack_rgb(ui.ui_color_help);
                backend.draw_set_text_color(r, g, bb, (alpha * 255.0) as i32);
                let x = ((ui.screen_width - len) as f32 * 0.5) as i32;
                let y = (ui.y_offset as f32 + 720.0 * ui.scale_y) as i32;
                backend.draw_console_string(x, y, status);
            }
        }
    }

    fn draw_item(
        &self,
        kind: ItemKind,
        ui: &UiStaticSnapshot,
        eng: &mut dyn MainEngine,
        backend: &mut dyn MainDrawBackend,
    ) {
        match kind {
            ItemKind::Background => self.draw_background(backend),
            ItemKind::Banner => {
                // CMenuMainBanner::Draw (logo movie) — существующий banner_draw.
                let _ = self.banner_draw(eng, ui);
            }
            ItemKind::MinimizeBtn => self.draw_bitmap_button(
                &self.minimize_btn.sz_pic,
                &self.minimize_btn.base,
                ui,
                backend,
                "minimizeBtn",
            ),
            ItemKind::QuitButton => self.draw_bitmap_button(
                &self.quit_button.sz_pic,
                &self.quit_button.base,
                ui,
                backend,
                "quitButton",
            ),
            ItemKind::Console => self.draw_pic_button(&self.console, ui, backend, "console"),
            ItemKind::Disconnect => {
                self.draw_pic_button(&self.disconnect, ui, backend, "disconnect")
            }
            ItemKind::ResumeGame => {
                self.draw_pic_button(&self.resume_game, ui, backend, "resumeGame")
            }
            ItemKind::NewGame => self.draw_pic_button(&self.new_game, ui, backend, "newGame"),
            ItemKind::HazardCourse => {
                self.draw_pic_button(&self.hazard_course, ui, backend, "hazardCourse")
            }
            ItemKind::SaveRestore => {
                self.draw_pic_button(&self.save_restore, ui, backend, "saveRestore")
            }
            ItemKind::Configuration => {
                self.draw_pic_button(&self.configuration, ui, backend, "configuration")
            }
            ItemKind::MultiPlayer => {
                self.draw_pic_button(&self.multi_player, ui, backend, "multiPlayer")
            }
            ItemKind::CustomGame => {
                self.draw_pic_button(&self.custom_game, ui, backend, "customGame")
            }
            ItemKind::Previews => self.draw_pic_button(&self.previews, ui, backend, "previews"),
            ItemKind::Quit => self.draw_pic_button(&self.quit, ui, backend, "quit"),
        }
    }

    /// FULL MENU: фон билдом — `DrawColor` (fill color_base) когда
    /// нет тайлов/pic; интегратор с W3-B147 заменит на Layout/Splash.
    fn draw_background(&self, backend: &mut dyn MainDrawBackend) {
        let p = self.background.base.render_pos();
        let s = self.background.base.render_size();
        backend.fill_rect(p, s, self.background.color_base);
    }

    fn draw_bitmap_button(
        &self,
        pic: &Option<String>,
        base: &MenuBaseItem,
        _ui: &UiStaticSnapshot,
        backend: &mut dyn MainDrawBackend,
        name: &str,
    ) {
        let p = base.render_pos();
        let s = base.render_size();
        let grayed = base.i_flags & QMF_GRAYED != 0;
        if let Some(pic_name) = pic {
            let color = if grayed { UI_COLOR_DK_GREY } else { UI_COLOR_WHITE };
            backend.draw_pic(p, s, color, pic_name);
        } else {
            backend.fill_rect(p, s, base_color_of(base));
        }
        let _ = name;
    }

    /// FULL MENU: PicButton draw подмножество (PicButton.cpp:125+,
    /// без CS16CLIENT/MAINUI_RENDER_PICBUTTON_TEXT):
    /// - pic-ветка: если `button_id` задан (>0 или Default) —
    ///   `PIC_Set` + `PIC_DrawAdditive(rect[state])` (focus+nofocus
    ///   двойная отрисовка, pulse — упрощённо state-rect);
    /// - text-ветка (нет pic / id==0 Default NewGame до init):
    ///   `DrawString(name)` цветом по grayed/focus (uiColorDkGrey /
    ///   colorFocus-прокси = white / colorBase-прокси = help).
    /// Статус справа (`290*scaleX`) — только при `QMF_NOTIFY`.
    fn draw_pic_button(
        &self,
        btn: &PicButton,
        ui: &UiStaticSnapshot,
        backend: &mut dyn MainDrawBackend,
        name: &str,
    ) {
        let base = &btn.base;
        let p = base.render_pos();
        let s = base.render_size();
        let grayed = base.i_flags & QMF_GRAYED != 0;
        let state = pic_button_state(base.i_flags, base.pressed);
        let has_pic = matches!(btn.picture, ButtonPicture::Default(_))
            && EDefaultBtns::from_i32(btn.button_id).is_some();
        // notify-статус справа (не-CS16CLIENT ветка PicButton.cpp:159-172)
        if let Some(status) = &base.sz_status_text {
            if base.i_flags & QMF_NOTIFY != 0 {
                let (r, g, bb) = unpack_rgb(ui.ui_color_help);
                backend.draw_set_text_color(r, g, bb, 255);
                let x = p.x + (290.0 * ui.scale_x) as i32;
                let y = p.y + s.h / 2 - ui.console_char_height / 2;
                backend.draw_console_string(x, y, status);
            }
        }
        if has_pic {
            let (r, g, bb) = unpack_rgb(if grayed {
                ui.ui_color_dk_grey
            } else {
                ui.ui_color_white
            });
            let draw_w = if ui.buttons_draw_width != 0 {
                ui.buttons_draw_width
            } else {
                s.w
            };
            let draw_h = if ui.buttons_draw_height != 0 {
                ui.buttons_draw_height
            } else {
                s.h
            };
            let bw = if ui.buttons_width != 0 {
                ui.buttons_width
            } else {
                240
            };
            let rects: [(i32, i32); 3] = [(0, 26), (26, 52), (52, 78)];
            let draw_one = |backend: &mut dyn MainDrawBackend, st: i32, alpha: i32| {
                let (top, bottom) = rects[st as usize];
                backend.pic_set(name, r, g, bb, alpha);
                backend.pic_draw_additive_rect(p.x, p.y, draw_w, draw_h, top, bottom + bw - bw);
                let _ = bottom;
            };
            // a = (512-(now-lastFocus))>>1 фейд-подложка (nofocus+ a>0)
            let a = (512 - (ui.real_time - base.last_focus_time)) >> 1;
            if state == BUTTON_NOFOCUS && a > 0 {
                draw_one(backend, BUTTON_FOCUS, a);
            }
            if state == BUTTON_FOCUS {
                draw_one(backend, BUTTON_FOCUS, 255);
                draw_one(backend, BUTTON_NOFOCUS, 255);
            } else {
                draw_one(backend, state, 255);
            }
        } else {
            // text-ветка без картинки (дефолт сборки)
            if let Some(text) = &base.sz_name {
                let color = if grayed {
                    ui.ui_color_dk_grey
                } else if state == BUTTON_FOCUS {
                    ui.ui_color_white
                } else {
                    ui.ui_color_help
                };
                backend.draw_string(p, s, text, color, 1 | 4);
            }
        }
    }
}

impl Default for MenuMain {
    fn default() -> Self {
        Self::new()
    }
}

/// `UI_Main_Precache()` (строки 371-382).
pub fn ui_main_precache(eng: &mut dyn MainEngine) {
    eng.pic_load(ART_MINIMIZE_N);
    eng.pic_load(ART_MINIMIZE_F);
    eng.pic_load(ART_MINIMIZE_D);
    eng.pic_load(ART_CLOSEBTN_N);
    eng.pic_load(ART_CLOSEBTN_F);
    eng.pic_load(ART_CLOSEBTN_D);

    // precache .avi file and get logo width and height
    eng.precache_logo(LOGO_FILE);
}

/// `UI_Main_Menu()` (строки 389-392): `uiMain.Show()`.
pub fn ui_main_menu(menu: &mut MenuMain) {
    menu.show();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    /// Мок движка: `localize` тождественен (сообщение == ключ, как
    /// fallback `L()`), `menu_string(IDS_MEDIA_PREVIEWURL)` — из поля.
    #[derive(Clone)]
    struct MockEngine {
        cl_active: bool,
        cvars: BTreeMap<String, f32>,
        game_dll: bool,
        logo_length: f32,
        logo_width: i32,
        logo_height: i32,
        preview_url: String,
        log: Vec<String>,
        logo_draws: Vec<(String, f32, f32, f32, f32)>,
    }
    impl Default for MockEngine {
        fn default() -> Self {
            Self {
                cl_active: false,
                cvars: BTreeMap::new(),
                game_dll: true,
                logo_length: 1.0,
                logo_width: 100,
                logo_height: 50,
                preview_url: "https://example.com/previews".to_owned(),
                log: Vec::new(),
                logo_draws: Vec::new(),
            }
        }
    }
    impl MockEngine {
        fn new() -> Self {
            Self::default()
        }
        fn set_cvar(&mut self, name: &str, value: f32) {
            self.cvars.insert(name.to_owned(), value);
        }
    }
    impl MainEngine for MockEngine {
        fn cl_is_active(&self) -> bool {
            self.cl_active
        }
        fn get_cvar_float(&self, name: &str) -> f32 {
            self.cvars.get(name).copied().unwrap_or(0.0)
        }
        fn cvar_set_value(&mut self, name: &str, value: f32) {
            self.log.push(format!("cvar_set_value:{name}={value}"));
            self.cvars.insert(name.to_owned(), value);
        }
        fn check_game_dll(&self) -> bool {
            self.game_dll
        }
        fn client_cmd(&mut self, execute_now: bool, cmd: &str) {
            self.log.push(format!("client_cmd:{execute_now}:{cmd}"));
        }
        fn host_end_game(&mut self, msg: &str) {
            self.log.push(format!("host_end_game:{msg}"));
        }
        fn play_background_track(&mut self, intro: Option<&str>, loop_track: Option<&str>) {
            self.log
                .push(format!("play_background_track:{intro:?},{loop_track:?}"));
        }
        fn key_set_dest(&mut self, dest: i32) {
            self.log.push(format!("key_set_dest:{dest}"));
        }
        fn shell_execute(&mut self, url: &str, args: Option<&str>, close_engine: bool) {
            self.log
                .push(format!("shell_execute:{url}:{args:?}:{close_engine}"));
        }
        fn pic_load(&mut self, path: &str) {
            self.log.push(format!("pic_load:{path}"));
        }
        fn precache_logo(&mut self, path: &str) {
            self.log.push(format!("precache_logo:{path}"));
        }
        fn get_logo_length(&self) -> f32 {
            self.logo_length
        }
        fn get_logo_width(&self) -> i32 {
            self.logo_width
        }
        fn get_logo_height(&self) -> i32 {
            self.logo_height
        }
        fn draw_logo(&mut self, filename: &str, x: f32, y: f32, width: f32, height: f32) {
            self.logo_draws
                .push((filename.to_owned(), x, y, width, height));
        }
        fn localize(&self, key: &str) -> String {
            key.to_owned()
        }
        fn menu_string(&self, idx: i32) -> String {
            if idx == IDS_MEDIA_PREVIEWURL {
                self.preview_url.clone()
            } else {
                String::new()
            }
        }
        fn ui_close_menu(&mut self) {
            self.log.push("ui_close_menu".to_owned());
        }
        fn ui_set_active_menu(&mut self, active: bool) {
            self.log.push(format!("ui_set_active_menu:{active}"));
        }
        fn ui_new_game_menu(&mut self) {
            self.log.push("ui_new_game_menu".to_owned());
        }
        fn ui_load_game_menu(&mut self) {
            self.log.push("ui_load_game_menu".to_owned());
        }
        fn ui_save_load_menu(&mut self) {
            self.log.push("ui_save_load_menu".to_owned());
        }
        fn ui_multiplayer_menu(&mut self) {
            self.log.push("ui_multiplayer_menu".to_owned());
        }
        fn ui_options_menu(&mut self) {
            self.log.push("ui_options_menu".to_owned());
        }
        fn ui_custom_game_menu(&mut self) {
            self.log.push("ui_custom_game_menu".to_owned());
        }
    }

    #[derive(Default)]
    struct MockBase {
        log: Vec<String>,
        key_down_result: bool,
    }
    impl FrameworkBaseOps for MockBase {
        fn base_key_down(&mut self, key: i32) -> bool {
            self.log.push(format!("base_key_down:{key}"));
            self.key_down_result
        }
        fn clear_button_stack(&mut self) {
            self.log.push("clear_button_stack".to_owned());
        }
    }

    fn game_info(trainmap: &str, startmap: &str, gamemode: i32) -> GameInfo {
        GameInfo {
            trainmap: trainmap.to_owned(),
            startmap: startmap.to_owned(),
            gamemode,
        }
    }
    fn init_menu(eng: &mut MockEngine, gi: &GameInfo) -> MenuMain {
        let mut menu = MenuMain::new();
        menu.init(eng, gi);
        menu
    }
    fn ui_snapshot() -> UiStaticSnapshot {
        UiStaticSnapshot {
            width: 1024,
            scale_y: 0.5,
            screen_width: 1280,
            screen_height: 960,
            ..Default::default()
        }
    }

    #[test]
    fn ctor_defaults() {
        let menu = MenuMain::new();
        assert_eq!(menu.name, "CMenuMain"); // строка 41
        assert!(!menu.b_train_map && !menu.b_custom_game);
        assert!(menu.items.is_empty() && !menu.is_shown());
        assert!(!menu.background.should_draw_logo_movie()); // BackgroundBitmap.cpp:23
        assert_eq!(menu.banner.base.i_flags, QMF_INACTIVE);
        assert_eq!(menu.banner.base.pos, Point::new(72, 72));
        assert_eq!(menu.banner.base.size, Size::new(736, 128));
        assert_eq!(menu.banner.render_mode, QM_DRAWADDITIVE);
        // PicButton ctor: DROPSHADOW, HIGHLIGHTIFFOCUS, 240x40, id 0.
        assert_eq!(menu.new_game.i_flags, QMF_DROPSHADOW);
        assert_eq!(menu.new_game.e_focus_animation, QM_HIGHLIGHTIFFOCUS);
        assert_eq!(menu.new_game.size, Size::new(240, 40));
        assert_eq!(menu.new_game.button_id, 0);
        assert!(menu.new_game.b_enable_transitions && !menu.new_game.b_pulse);
        assert!(menu.dialog.b_auto_hide && !menu.dialog.is_visible());
        // До _Init: saveRestore без имени (строки 228-230), имя — в _VidInit.
        assert!(menu.save_restore.sz_name.is_none());
    }

    #[test]
    fn init_plain_no_train_no_custom_no_dev() {
        let mut eng = MockEngine::new();
        let gi = game_info("", "c1a0", GAME_NORMAL);
        let menu = init_menu(&mut eng, &gi);
        assert!(!menu.b_train_map && !menu.b_custom_game);
        assert_eq!(
            menu.items,
            vec![
                ItemKind::Background,
                ItemKind::Banner,
                ItemKind::Disconnect,
                ItemKind::ResumeGame,
                ItemKind::NewGame,
                ItemKind::SaveRestore,
                ItemKind::Configuration,
                ItemKind::MultiPlayer,
                ItemKind::Previews,
                ItemKind::Quit,
                ItemKind::MinimizeBtn,
                ItemKind::QuitButton,
            ]
        );
        assert!(menu.dialog.linked); // строка 277
        assert!(eng.log.is_empty()); // init только читает cvar-ы
        // Кнопки: имя/статус/пиктограмма/флаг/колбэк (строки 187-245).
        let cases: &[(ButtonSlot, &str, &str, EDefaultBtns, MainAction)] = &[
            (
                ButtonSlot::Console,
                "GameUI_Console",
                "Show console",
                PC_CONSOLE,
                MainAction::Console,
            ),
            (
                ButtonSlot::ResumeGame,
                "GameUI_GameMenu_ResumeGame",
                "StringsList_188",
                PC_RESUME_GAME,
                MainAction::CloseMenu,
            ),
            (
                ButtonSlot::Disconnect,
                "GameUI_GameMenu_Disconnect",
                "Disconnect from server",
                PC_DISCONNECT,
                MainAction::DisconnectDialogCb,
            ),
            (
                ButtonSlot::NewGame,
                "GameUI_NewGame",
                "StringsList_189",
                PC_NEW_GAME,
                MainAction::NewGameMenu,
            ),
            (
                ButtonSlot::HazardCourse,
                "GameUI_TrainingRoom",
                "StringsList_190",
                PC_HAZARD_COURSE,
                MainAction::HazardCourseCb,
            ),
            (
                ButtonSlot::MultiPlayer,
                "GameUI_Multiplayer",
                "StringsList_198",
                PC_MULTIPLAYER,
                MainAction::MultiPlayerMenu,
            ),
            (
                ButtonSlot::Configuration,
                "GameUI_Options",
                "StringsList_193",
                PC_CONFIG,
                MainAction::OptionsMenu,
            ),
            (
                ButtonSlot::CustomGame,
                "GameUI_ChangeGame",
                "StringsList_530",
                PC_CUSTOM_GAME,
                MainAction::CustomGameMenu,
            ),
            (
                ButtonSlot::Previews,
                "Previews",
                "StringsList_400",
                PC_PREVIEWS,
                MainAction::ShellExecutePreviews,
            ),
            (
                ButtonSlot::Quit,
                "GameUI_GameMenu_Quit",
                "StringsList_236",
                PC_QUIT,
                MainAction::QuitDialog,
            ),
        ];
        for &(slot, name, status, pic, action) in cases {
            let btn = menu.pic_button(slot);
            assert_eq!(btn.sz_name.as_deref(), Some(name), "{slot:?} name");
            assert_eq!(
                btn.sz_status_text.as_deref(),
                Some(status),
                "{slot:?} status"
            );
            assert_eq!(btn.picture, ButtonPicture::Default(pic), "{slot:?} pic");
            assert_eq!(btn.button_id, pic.as_i32(), "{slot:?} button_id");
            assert_eq!(btn.i_flags & QMF_NOTIFY, QMF_NOTIFY, "{slot:?} notify");
            assert_eq!(
                btn.on_released,
                EventCallback::action(action),
                "{slot:?} onReleased"
            );
        }
        // hazardCourse: cl-active вариант — диалог (строка 215).
        assert_eq!(
            menu.hazard_course.on_released_cl_active,
            EventCallback::action(MainAction::HazardCourseDialogCb)
        );
        // saveRestore: только флаги/колбэки, без имени (строки 228-230).
        assert!(menu.save_restore.sz_name.is_none());
        assert_eq!(menu.save_restore.i_flags & QMF_NOTIFY, QMF_NOTIFY);
        assert_eq!(
            menu.save_restore.on_released_cl_active,
            EventCallback::action(MainAction::SaveLoadMenu)
        );
        assert_eq!(
            menu.save_restore.on_released,
            EventCallback::action(MainAction::LoadGameMenu)
        );
        // Угловые bitmap-кнопки (строки 247-255): iFlags ПРИСВАИВАЕТСЯ.
        assert_eq!(menu.quit_button.sz_pic.as_deref(), Some(ART_CLOSEBTN_N));
        assert_eq!(menu.quit_button.sz_focus_pic.as_deref(), Some(ART_CLOSEBTN_F));
        assert_eq!(menu.quit_button.sz_press_pic.as_deref(), Some(ART_CLOSEBTN_D));
        assert_eq!(menu.quit_button.i_flags, QMF_MOUSEONLY);
        assert_eq!(menu.quit_button.e_focus_animation, QM_HIGHLIGHTIFFOCUS);
        assert_eq!(
            menu.quit_button.on_released,
            EventCallback::action(MainAction::QuitDialog)
        );
        assert_eq!(menu.minimize_btn.sz_pic.as_deref(), Some(ART_MINIMIZE_N));
        assert_eq!(menu.minimize_btn.sz_focus_pic.as_deref(), Some(ART_MINIMIZE_F));
        assert_eq!(menu.minimize_btn.sz_press_pic.as_deref(), Some(ART_MINIMIZE_D));
        assert_eq!(menu.minimize_btn.i_flags, QMF_MOUSEONLY);
        assert_eq!(menu.minimize_btn.e_focus_animation, QM_HIGHLIGHTIFFOCUS);
        assert_eq!(
            menu.minimize_btn.on_released,
            EventCallback::command(false, "minimize\n")
        );
        // GAME_NORMAL + startmap задан + game.dll есть: серых нет.
        for slot in [
            ButtonSlot::NewGame,
            ButtonSlot::MultiPlayer,
            ButtonSlot::SaveRestore,
            ButtonSlot::HazardCourse,
        ] {
            assert!(!menu.pic_button(slot).is_grayed(), "{slot:?}");
        }
    }

    #[test]
    fn init_train_custom_developer_items_and_order() {
        let mut eng = MockEngine::new();
        eng.set_cvar("developer", 1.0);
        eng.set_cvar("host_allow_changegame", 1.0);
        let gi = game_info("trainmap", "c1a0", GAME_NORMAL);
        let menu = init_menu(&mut eng, &gi);
        assert!(menu.b_train_map && menu.b_custom_game);
        assert_eq!(
            menu.items,
            vec![
                ItemKind::Background,
                ItemKind::Banner,
                ItemKind::Console,
                ItemKind::Disconnect,
                ItemKind::ResumeGame,
                ItemKind::NewGame,
                ItemKind::HazardCourse,
                ItemKind::SaveRestore,
                ItemKind::Configuration,
                ItemKind::MultiPlayer,
                ItemKind::CustomGame,
                ItemKind::Previews,
                ItemKind::Quit,
                ItemKind::MinimizeBtn,
                ItemKind::QuitButton,
            ]
        );
    }

    #[test]
    fn train_map_stricmp_case_and_empty() {
        // trainmap == startmap без учёта регистра -> не training.
        let mut eng = MockEngine::new();
        let menu = init_menu(&mut eng, &game_info("TRAINMAP", "trainmap", GAME_NORMAL));
        assert!(!menu.b_train_map);
        // пустой trainmap -> не training, даже при пустом startmap.
        let mut eng = MockEngine::new();
        let menu = init_menu(&mut eng, &game_info("", "", GAME_NORMAL));
        assert!(!menu.b_train_map);
        // trainmap задан, startmap пуст и не равен -> training.
        let mut eng = MockEngine::new();
        let menu = init_menu(&mut eng, &game_info("t", "", GAME_NORMAL));
        assert!(menu.b_train_map);
    }

    #[test]
    fn grayed_matrix() {
        // MULTIPLAYER_ONLY: newGame серая (ещё и startmap ниже), save+hazard серые.
        let mut eng = MockEngine::new();
        let menu = init_menu(&mut eng, &game_info("t", "c1a0", GAME_MULTIPLAYER_ONLY));
        assert!(menu.new_game.is_grayed());
        assert!(menu.save_restore.is_grayed());
        assert!(menu.hazard_course.is_grayed());
        assert!(!menu.multi_player.is_grayed());
        // SINGLEPLAYER_ONLY: серая только multiPlayer.
        let mut eng = MockEngine::new();
        let menu = init_menu(&mut eng, &game_info("t", "c1a0", GAME_SINGLEPLAYER_ONLY));
        assert!(menu.multi_player.is_grayed());
        assert!(!menu.new_game.is_grayed());
        assert!(!menu.save_restore.is_grayed());
        assert!(!menu.hazard_course.is_grayed());
        // Пустой startmap при NORMAL: серая newGame (строка 257).
        let mut eng = MockEngine::new();
        let menu = init_menu(&mut eng, &game_info("", "", GAME_NORMAL));
        assert!(menu.new_game.is_grayed());
        assert!(!menu.multi_player.is_grayed());
        // Нет game.dll: saveRestore+hazardCourse+newGame серые (строки 270-275).
        let mut eng = MockEngine::new();
        eng.game_dll = false;
        let menu = init_menu(&mut eng, &game_info("t", "c1a0", GAME_NORMAL));
        assert!(menu.save_restore.is_grayed());
        assert!(menu.hazard_course.is_grayed());
        assert!(menu.new_game.is_grayed());
        assert!(!menu.multi_player.is_grayed());
    }

    #[test]
    fn vid_init_active_full_layout() {
        let mut eng = MockEngine::new();
        eng.cl_active = true;
        eng.set_cvar("developer", 1.0);
        eng.set_cvar("host_allow_changegame", 1.0);
        let mut menu = init_menu(&mut eng, &game_info("trainmap", "c1a0", GAME_NORMAL));
        let mut base = MockBase::default();
        menu.vid_init(&mut eng, &ui_snapshot(), &mut base);
        assert_eq!(base.log, vec!["clear_button_stack".to_owned()]);
        assert!(menu.resume_game.is_visible() && menu.disconnect.is_visible());
        assert_eq!(menu.console.pos, Point::new(72, 130));
        assert_eq!(menu.resume_game.pos, Point::new(72, 230));
        assert_eq!(menu.disconnect.pos, Point::new(72, 180));
        assert_eq!(menu.new_game.pos, Point::new(72, 280));
        assert_eq!(menu.hazard_course.pos, Point::new(72, 330));
        assert_eq!(menu.save_restore.pos, Point::new(72, 380));
        assert_eq!(menu.configuration.pos, Point::new(72, 430));
        assert_eq!(menu.multi_player.pos, Point::new(72, 480));
        assert_eq!(menu.custom_game.pos, Point::new(72, 530));
        assert_eq!(menu.previews.pos, Point::new(72, 580));
        assert_eq!(menu.quit.pos, Point::new(72, 630));
        assert!(!menu.previews.is_grayed()); // url длинный
        // saveRestore при активном клиенте (строки 337-340).
        assert_eq!(menu.save_restore.sz_name.as_deref(), Some("Save\\Load Game"));
        assert_eq!(
            menu.save_restore.sz_status_text.as_deref(),
            Some("StringsList_192")
        );
        assert_eq!(
            menu.save_restore.picture,
            ButtonPicture::Default(PC_SAVE_LOAD_GAME)
        );
        // Угловые кнопки: width=1024 (строки 361-363).
        assert_eq!(menu.minimize_btn.pos, Point::new(952, 13));
        assert_eq!(menu.minimize_btn.size, Size::new(32, 32));
        assert_eq!(menu.quit_button.pos, Point::new(988, 13));
        assert_eq!(menu.quit_button.size, Size::new(32, 32));
    }

    #[test]
    fn vid_init_inactive_layout_and_dev_off() {
        let mut eng = MockEngine::new(); // cl_active=false, developer=0
        let mut menu = init_menu(&mut eng, &game_info("", "c1a0", GAME_NORMAL));
        let mut base = MockBase::default();
        menu.vid_init(&mut eng, &ui_snapshot(), &mut base);
        assert!(!menu.resume_game.is_visible() && !menu.disconnect.is_visible());
        // developer=0: pos.y console не трогается (остаётся 0), x=72 ставится.
        assert_eq!(menu.console.pos, Point::new(72, 0));
        assert_eq!(menu.save_restore.pos, Point::new(72, 330));
        assert_eq!(menu.configuration.pos, Point::new(72, 380));
        assert_eq!(menu.multi_player.pos, Point::new(72, 430));
        assert_eq!(menu.custom_game.pos, Point::new(72, 480));
        assert_eq!(menu.previews.pos, Point::new(72, 480));
        assert_eq!(menu.quit.pos, Point::new(72, 530));
        // Без клиента: Load Game (строки 342-345).
        assert_eq!(menu.save_restore.sz_name.as_deref(), Some("GameUI_LoadGame"));
        assert_eq!(
            menu.save_restore.sz_status_text.as_deref(),
            Some("StringsList_191")
        );
        assert_eq!(
            menu.save_restore.picture,
            ButtonPicture::Default(PC_LOAD_GAME)
        );
    }

    #[test]
    fn vid_init_developer_console_y_inactive() {
        let mut eng = MockEngine::new();
        eng.set_cvar("developer", 1.0);
        let mut menu = init_menu(&mut eng, &game_info("", "c1a0", GAME_NORMAL));
        let mut base = MockBase::default();
        menu.vid_init(&mut eng, &ui_snapshot(), &mut base);
        assert_eq!(menu.console.pos, Point::new(72, 230));
    }

    #[test]
    fn vid_init_coord_quadrants() {
        // (train, custom) -> (previews_y, quit_y), строки 353/359.
        let cases = [
            (false, false, 480, 530),
            (true, false, 530, 580),
            (false, true, 530, 580),
            (true, true, 580, 630),
        ];
        for (train, custom, previews_y, quit_y) in cases {
            let mut eng = MockEngine::new();
            if custom {
                eng.set_cvar("host_allow_changegame", 1.0);
            }
            let gi = if train {
                game_info("trainmap", "c1a0", GAME_NORMAL)
            } else {
                game_info("", "c1a0", GAME_NORMAL)
            };
            let mut menu = init_menu(&mut eng, &gi);
            assert_eq!(menu.b_train_map, train);
            assert_eq!(menu.b_custom_game, custom);
            let mut base = MockBase::default();
            menu.vid_init(&mut eng, &ui_snapshot(), &mut base);
            assert_eq!(menu.previews.pos.y, previews_y, "train={train} custom={custom}");
            assert_eq!(menu.quit.pos.y, quit_y, "train={train} custom={custom}");
            assert_eq!(
                menu.save_restore.pos.y,
                if train { 380 } else { 330 },
                "train={train}"
            );
        }
    }

    #[test]
    fn vid_init_short_preview_url_grays_previews() {
        let mut eng = MockEngine::new();
        eng.preview_url = "ab".to_owned(); // strlen <= 3 (строка 356)
        let mut menu = init_menu(&mut eng, &game_info("", "c1a0", GAME_NORMAL));
        let mut base = MockBase::default();
        menu.vid_init(&mut eng, &ui_snapshot(), &mut base);
        assert!(menu.previews.is_grayed());
        // ровно 3 — тоже (<=), 4 — уже нет.
        let mut eng = MockEngine::new();
        eng.preview_url = "abc".to_owned();
        let mut menu = init_menu(&mut eng, &game_info("", "c1a0", GAME_NORMAL));
        menu.vid_init(&mut eng, &ui_snapshot(), &mut MockBase::default());
        assert!(menu.previews.is_grayed());
        let mut eng = MockEngine::new();
        eng.preview_url = "abcd".to_owned();
        let mut menu = init_menu(&mut eng, &game_info("", "c1a0", GAME_NORMAL));
        menu.vid_init(&mut eng, &ui_snapshot(), &mut MockBase::default());
        assert!(!menu.previews.is_grayed());
    }

    #[test]
    fn key_down_escape_variants() {
        // Escape + клиент + диалог скрыт -> UI_CloseMenu, true, база не тронута.
        let mut eng = MockEngine::new();
        eng.cl_active = true;
        let mut menu = MenuMain::new();
        let mut base = MockBase::default();
        assert!(menu.key_down(K_ESCAPE, &mut eng, &mut base));
        assert_eq!(eng.log, vec!["ui_close_menu".to_owned()]);
        assert!(base.log.is_empty());
        // Escape + клиент + диалог виден -> ничего (строки 141-144), true.
        let mut eng = MockEngine::new();
        eng.cl_active = true;
        let mut menu = MenuMain::new();
        menu.dialog.show();
        let mut base = MockBase::default();
        assert!(menu.key_down(K_ESCAPE, &mut eng, &mut base));
        assert!(eng.log.is_empty());
        assert!(menu.dialog.is_visible()); // KeyDown диалог не прячет
        assert!(base.log.is_empty());
        // Escape без клиента -> quit-диалог (строки 146-149).
        let mut eng = MockEngine::new();
        let mut menu = MenuMain::new();
        let mut base = MockBase::default();
        assert!(menu.key_down(K_ESCAPE, &mut eng, &mut base));
        assert!(menu.dialog.is_visible());
        assert_eq!(menu.dialog.message.as_deref(), Some("StringsList_236"));
        assert!(base.log.is_empty());
        // K_B_BUTTON тоже Escape (геймпад).
        let mut eng = MockEngine::new();
        eng.cl_active = true;
        let mut menu = MenuMain::new();
        assert!(menu.key_down(K_B_BUTTON, &mut eng, &mut base));
        assert_eq!(eng.log, vec!["ui_close_menu".to_owned()]);
        // Не-Escape -> делегирование базе (строка 152), результат базы.
        let mut eng = MockEngine::new();
        let mut menu = MenuMain::new();
        let mut base = MockBase {
            key_down_result: true,
            ..Default::default()
        };
        assert!(menu.key_down(65, &mut eng, &mut base));
        assert_eq!(base.log, vec!["base_key_down:65".to_owned()]);
        assert!(eng.log.is_empty());
        let mut base = MockBase::default(); // результат false
        assert!(!menu.key_down(65, &mut eng, &mut base));
    }

    #[test]
    fn quit_dialog_messages() {
        // CL + host_serverstate + maxplayers==1 -> StringsList_235.
        let mut eng = MockEngine::new();
        eng.cl_active = true;
        eng.set_cvar("host_serverstate", 1.0);
        eng.set_cvar("maxplayers", 1.0);
        let mut menu = MenuMain::new();
        menu.quit_dialog(&mut eng);
        assert_eq!(menu.dialog.message.as_deref(), Some("StringsList_235"));
        assert_eq!(
            menu.dialog.on_positive,
            EventCallback::command(false, "quit\n")
        );
        assert!(menu.dialog.is_visible());
        // maxplayers=2 -> StringsList_236.
        let mut eng = MockEngine::new();
        eng.cl_active = true;
        eng.set_cvar("host_serverstate", 1.0);
        eng.set_cvar("maxplayers", 2.0);
        let mut menu = MenuMain::new();
        menu.quit_dialog(&mut eng);
        assert_eq!(menu.dialog.message.as_deref(), Some("StringsList_236"));
        // host_serverstate=0 -> StringsList_236.
        let mut eng = MockEngine::new();
        eng.cl_active = true;
        eng.set_cvar("maxplayers", 1.0);
        let mut menu = MenuMain::new();
        menu.quit_dialog(&mut eng);
        assert_eq!(menu.dialog.message.as_deref(), Some("StringsList_236"));
        // Press positive: bAutoHide прячет диалог и шлёт quit след. кадром.
        let mut eng = MockEngine::new();
        let mut menu = MenuMain::new();
        menu.quit_dialog(&mut eng);
        menu.press_dialog_positive(&mut eng);
        assert!(!menu.dialog.is_visible());
        assert_eq!(eng.log, vec!["client_cmd:false:quit\n".to_owned()]);
    }

    #[test]
    fn disconnect_dialog_cb_exact_command() {
        let mut eng = MockEngine::new();
        let mut menu = MenuMain::new();
        menu.disconnect_dialog_cb(&mut eng);
        assert_eq!(menu.dialog.message.as_deref(), Some("Really disconnect?"));
        assert_eq!(
            menu.dialog.on_positive,
            EventCallback::command(
                false,
                "cmd disconnect;endgame disconnect;wait;wait;wait;menu_options;menu_main\n"
            )
        );
        assert!(menu.dialog.is_visible());
        menu.press_dialog_positive(&mut eng);
        assert_eq!(
            eng.log,
            vec![
                "client_cmd:false:cmd disconnect;endgame disconnect;wait;wait;wait;menu_options;menu_main\n"
                    .to_owned()
            ]
        );
    }

    #[test]
    fn hazard_course_cb_order_and_cvars() {
        // Сервер с >1 игроками: сначала HostEndGame (строки 162-163).
        let mut eng = MockEngine::new();
        eng.set_cvar("host_serverstate", 1.0);
        eng.set_cvar("maxplayers", 4.0);
        let mut menu = MenuMain::new();
        menu.hazard_course_cb(&mut eng);
        assert_eq!(
            eng.log,
            vec![
                "host_end_game:end of the game".to_owned(),
                "cvar_set_value:skill=1".to_owned(),
                "cvar_set_value:deathmatch=0".to_owned(),
                "cvar_set_value:teamplay=0".to_owned(),
                "cvar_set_value:pausable=1".to_owned(),
                "cvar_set_value:coop=0".to_owned(),
                "cvar_set_value:maxplayers=1".to_owned(),
                "play_background_track:None,None".to_owned(),
                "client_cmd:false:hazardcourse\n".to_owned(),
            ]
        );
        assert_eq!(eng.get_cvar_float("maxplayers"), 1.0);
        assert_eq!(eng.get_cvar_float("skill"), 1.0);
        assert_eq!(eng.get_cvar_float("pausable"), 1.0);
        // Одиночная игра: без HostEndGame, остальное то же.
        let mut eng = MockEngine::new();
        eng.set_cvar("maxplayers", 4.0);
        let mut menu = MenuMain::new();
        menu.hazard_course_cb(&mut eng);
        assert_eq!(eng.log.len(), 8);
        assert_eq!(eng.log[0], "cvar_set_value:skill=1");
        // maxplayers==1 при host_serverstate: тоже без HostEndGame (>1).
        let mut eng = MockEngine::new();
        eng.set_cvar("host_serverstate", 1.0);
        eng.set_cvar("maxplayers", 1.0);
        let mut menu = MenuMain::new();
        menu.hazard_course_cb(&mut eng);
        assert_eq!(eng.log.len(), 8);
        assert!(!eng.log.iter().any(|l| l.starts_with("host_end_game")));
    }

    #[test]
    fn hazard_dialog_then_positive_runs_cb() {
        let mut eng = MockEngine::new();
        let mut menu = MenuMain::new();
        menu.hazard_course_dialog_cb(&mut eng);
        assert_eq!(menu.dialog.message.as_deref(), Some("StringsList_234"));
        assert_eq!(
            menu.dialog.on_positive,
            EventCallback::action(MainAction::HazardCourseCb)
        );
        assert!(menu.dialog.is_visible());
        menu.press_dialog_positive(&mut eng);
        assert!(!menu.dialog.is_visible()); // bAutoHide
        assert!(eng.log.contains(&"client_cmd:false:hazardcourse\n".to_owned()));
    }

    #[test]
    fn banner_draw_conditions_and_geometry() {
        let ui = ui_snapshot(); // 1280x960, ui.scale_y=0.5
        // Нет logo-movie -> нет DrawLogo (строка 87-88).
        let mut eng = MockEngine::new();
        let menu = MenuMain::new();
        assert!(!menu.banner_draw(&mut eng, &ui));
        assert!(eng.logo_draws.is_empty());
        // Stub по длине: <= 0.05 -> нет (строка 90); ширина не важна.
        let mut eng = MockEngine::new();
        eng.logo_length = 0.05;
        let mut menu = MenuMain::new();
        menu.background.enable_logo_movie = true;
        assert!(!menu.banner_draw(&mut eng, &ui));
        // Stub по ширине: <= 32 -> нет.
        let mut eng = MockEngine::new();
        eng.logo_width = 32;
        let mut menu = MenuMain::new();
        menu.background.enable_logo_movie = true;
        assert!(!menu.banner_draw(&mut eng, &ui));
        // Норма: scaleX=1280/640=2, scaleY=960/480=2, ui.scaleY=0.5:
        // w=100*2=200, h=50*2*0.5=50, y=70*2*0.5=70, x=0.
        let mut eng = MockEngine::new();
        let mut menu = MenuMain::new();
        menu.background.enable_logo_movie = true;
        assert!(menu.banner_draw(&mut eng, &ui));
        assert_eq!(
            eng.logo_draws,
            vec![("logo.avi".to_owned(), 0.0, 70.0, 200.0, 50.0)]
        );
        // Чистая геометрия совпадает.
        assert_eq!(
            logo_rect(1280, 960, 0.5, 100, 50),
            LogoRect {
                x: 0.0,
                y: 70.0,
                width: 200.0,
                height: 50.0
            }
        );
        assert_eq!(
            logo_rect(640, 480, 1.0, 320, 240),
            LogoRect {
                x: 0.0,
                y: 70.0,
                width: 320.0,
                height: 240.0
            }
        );
    }

    #[test]
    fn precache_order_and_menu_show() {
        let mut eng = MockEngine::new();
        ui_main_precache(&mut eng);
        assert_eq!(
            eng.log,
            vec![
                "pic_load:gfx/shell/min_n".to_owned(),
                "pic_load:gfx/shell/min_f".to_owned(),
                "pic_load:gfx/shell/min_d".to_owned(),
                "pic_load:gfx/shell/cls_n".to_owned(),
                "pic_load:gfx/shell/cls_f".to_owned(),
                "pic_load:gfx/shell/cls_d".to_owned(),
                "precache_logo:logo.avi".to_owned(),
            ]
        );
        let mut menu = MenuMain::new();
        ui_main_menu(&mut menu);
        assert!(menu.is_shown());
    }

    #[test]
    fn release_dispatch_cl_active_selection() {
        // hazardCourse: CL активен -> диалог, не активен -> прямой запуск.
        let mut eng = MockEngine::new();
        eng.cl_active = true;
        let mut menu = init_menu(&mut eng, &game_info("trainmap", "c1a0", GAME_NORMAL));
        menu.release_pic_button(ButtonSlot::HazardCourse, &mut eng);
        assert!(menu.dialog.is_visible());
        assert_eq!(menu.dialog.message.as_deref(), Some("StringsList_234"));
        assert!(eng.log.is_empty());
        let mut eng = MockEngine::new();
        let mut menu = init_menu(&mut eng, &game_info("trainmap", "c1a0", GAME_NORMAL));
        menu.release_pic_button(ButtonSlot::HazardCourse, &mut eng);
        assert!(!menu.dialog.is_visible());
        assert!(eng.log.contains(&"client_cmd:false:hazardcourse\n".to_owned()));
        // saveRestore: CL активен -> SaveLoad, иначе Load (строки 229-230).
        let mut eng = MockEngine::new();
        eng.cl_active = true;
        let mut menu = init_menu(&mut eng, &game_info("", "c1a0", GAME_NORMAL));
        assert_eq!(
            menu.save_restore.released_callback(&eng),
            EventCallback::action(MainAction::SaveLoadMenu)
        );
        menu.release_pic_button(ButtonSlot::SaveRestore, &mut eng);
        assert_eq!(eng.log, vec!["ui_save_load_menu".to_owned()]);
        let mut eng = MockEngine::new();
        let mut menu = init_menu(&mut eng, &game_info("", "c1a0", GAME_NORMAL));
        assert_eq!(
            menu.save_restore.released_callback(&eng),
            EventCallback::action(MainAction::LoadGameMenu)
        );
        menu.release_pic_button(ButtonSlot::SaveRestore, &mut eng);
        assert_eq!(eng.log, vec!["ui_load_game_menu".to_owned()]);
        // Кнопка без cl-варианта: released_callback == onReleased (BaseItem.cpp:139).
        let mut eng = MockEngine::new();
        eng.cl_active = true;
        let menu = init_menu(&mut eng, &game_info("", "c1a0", GAME_NORMAL));
        assert_eq!(
            menu.new_game.released_callback(&eng),
            EventCallback::action(MainAction::NewGameMenu)
        );
    }

    #[test]
    fn release_console_previews_and_nav() {
        let mut eng = MockEngine::new();
        let mut menu = init_menu(&mut eng, &game_info("", "c1a0", GAME_NORMAL));
        menu.release_pic_button(ButtonSlot::Console, &mut eng);
        assert_eq!(
            eng.log,
            vec![
                "ui_set_active_menu:false".to_owned(),
                "key_set_dest:0".to_owned()
            ]
        );
        let mut eng = MockEngine::new();
        let mut menu = init_menu(&mut eng, &game_info("", "c1a0", GAME_NORMAL));
        menu.release_pic_button(ButtonSlot::Previews, &mut eng);
        assert_eq!(
            eng.log,
            vec![
                "shell_execute:https://example.com/previews:None:false".to_owned()
            ]
        );
        // Навигация остальных кнопок.
        let mut eng = MockEngine::new();
        let mut menu = init_menu(&mut eng, &game_info("", "c1a0", GAME_NORMAL));
        menu.release_pic_button(ButtonSlot::ResumeGame, &mut eng);
        menu.release_pic_button(ButtonSlot::NewGame, &mut eng);
        menu.release_pic_button(ButtonSlot::MultiPlayer, &mut eng);
        menu.release_pic_button(ButtonSlot::Configuration, &mut eng);
        menu.release_pic_button(ButtonSlot::CustomGame, &mut eng);
        assert_eq!(
            eng.log,
            vec![
                "ui_close_menu".to_owned(),
                "ui_new_game_menu".to_owned(),
                "ui_multiplayer_menu".to_owned(),
                "ui_options_menu".to_owned(),
                "ui_custom_game_menu".to_owned(),
            ]
        );
        // disconnect -> диалог; quit -> диалог (не клиент: StringsList_236).
        let mut eng = MockEngine::new();
        let mut menu = init_menu(&mut eng, &game_info("", "c1a0", GAME_NORMAL));
        menu.release_pic_button(ButtonSlot::Disconnect, &mut eng);
        assert_eq!(menu.dialog.message.as_deref(), Some("Really disconnect?"));
        menu.dialog.hide();
        menu.release_pic_button(ButtonSlot::Quit, &mut eng);
        assert_eq!(menu.dialog.message.as_deref(), Some("StringsList_236"));
        assert!(menu.dialog.is_visible());
    }

    #[test]
    fn release_bitmap_buttons() {
        let mut eng = MockEngine::new();
        let mut menu = init_menu(&mut eng, &game_info("", "c1a0", GAME_NORMAL));
        menu.release_bitmap_button(BitmapSlot::MinimizeBtn, &mut eng);
        assert_eq!(eng.log, vec!["client_cmd:false:minimize\n".to_owned()]);
        assert_eq!(
            menu.bitmap_button(BitmapSlot::QuitButton).sz_pic.as_deref(),
            Some(ART_CLOSEBTN_N)
        );
        menu.release_bitmap_button(BitmapSlot::QuitButton, &mut eng);
        assert!(menu.dialog.is_visible());
        assert_eq!(
            menu.dialog.on_positive,
            EventCallback::command(false, "quit\n")
        );
        // invoke пустого callback — ничего.
        let mut eng = MockEngine::new();
        let mut menu = MenuMain::new();
        menu.invoke_callback(&EventCallback::None, &mut eng);
        assert!(eng.log.is_empty());
        assert!(EventCallback::None.is_none());
        assert!(!EventCallback::None.is_some());
    }

    #[test]
    fn escape_and_stricmp_helpers() {
        assert!(is_escape(K_ESCAPE));
        assert!(is_escape(K_B_BUTTON));
        assert!(!is_escape(0));
        assert!(!is_escape(65));
        assert!(stricmp_eq("TrainMap", "trainmap"));
        assert!(!stricmp_eq("trainmap", "c1a0"));
        assert_eq!(PC_CONSOLE.as_i32(), 55);
        assert_eq!(PC_CUSTOM_GAME.as_i32(), 62);
        assert_eq!(EDefaultBtns::from_i32(59), Some(PC_PREVIEWS));
        assert_eq!(EDefaultBtns::from_i32(6), None); // PC_VIEW_README здесь не моделируется
        assert_eq!(PC_BUTTONCOUNT, 71);
    }

    // --- FULL MENU recording-тесты (аддитивно) ---

    fn full_menu_active() -> (MockEngine, MenuMain) {
        let mut eng = MockEngine::new();
        eng.cl_active = true;
        eng.set_cvar("host_serverstate", 1.0);
        eng.set_cvar("maxplayers", 1.0);
        let mut menu = init_menu(&mut eng, &game_info("", "c1a0", GAME_NORMAL));
        let mut base = MockBase::default();
        menu.vid_init(&mut eng, &ui_snapshot(), &mut base);
        (eng, menu)
    }

    #[test]
    fn full_draw_emits_pic_items_in_c_order() {
        let (mut eng, menu) = full_menu_active();
        let ui = ui_snapshot();
        let mut rec = RecordingMainDrawBackend::new();
        menu.draw(&ui, &mut eng, &mut rec);
        // ItemsHolder порядок: background первый, затем pic-кнопки.
        assert_eq!(rec.commands.first().map(|c| c.kind), Some("background"));
        let pic_names = rec.names_of("pic_button");
        for expected in [
            "disconnect",
            "resumeGame",
            "newGame",
            "saveRestore",
            "configuration",
            "multiPlayer",
            "previews",
            "quit",
        ] {
            assert!(
                pic_names.iter().any(|n| n == expected),
                "missing pic {expected} in {pic_names:?}"
            );
        }
        // Угловые bitmap-кнопки — draw_pic путями C.
        let bmp = rec.names_of("bitmap_button");
        assert!(bmp.iter().any(|n| n == ART_MINIMIZE_N), "{bmp:?}");
        assert!(bmp.iter().any(|n| n == ART_CLOSEBTN_N), "{bmp:?}");
        // PIC_Set вызывался для каждой pic-кнопки.
        assert!(!rec.pic_sets.is_empty());
        assert!(rec
            .pic_sets
            .iter()
            .any(|(n, ..)| n == "newGame"));
    }

    #[test]
    fn full_draw_hides_resume_disconnect_when_inactive() {
        let mut eng = MockEngine::new(); // cl_active=false
        let mut menu = init_menu(&mut eng, &game_info("", "c1a0", GAME_NORMAL));
        let mut base = MockBase::default();
        menu.vid_init(&mut eng, &ui_snapshot(), &mut base);
        let mut rec = RecordingMainDrawBackend::new();
        menu.draw(&ui_snapshot(), &mut eng, &mut rec);
        let pic_names = rec.names_of("pic_button");
        assert!(!pic_names.iter().any(|n| n == "resumeGame"), "{pic_names:?}");
        assert!(!pic_names.iter().any(|n| n == "disconnect"), "{pic_names:?}");
        assert!(pic_names.iter().any(|n| n == "newGame"));
    }

    #[test]
    fn full_draw_status_text_centered() {
        let (mut eng, menu) = full_menu_active();
        let mut ui = ui_snapshot();
        ui.real_time = 1000;
        let mut rec = RecordingMainDrawBackend::new();
        menu.draw(&ui, &mut eng, &mut rec);
        // Статус пункта под курсором (первый видимый = disconnect,
        // status "Disconnect from server") — Framework DrawString.
        assert!(
            rec.console_strings
                .iter()
                .any(|(_, _, t)| t == "Disconnect from server"),
            "{:?}",
            rec.console_strings
        );
        // status_alpha fade: 0 при rt==fade, растёт к 1.
        assert_eq!(status_alpha(1000, 1000), 0.0);
        assert!(status_alpha(1150, 1000) > 0.4 && status_alpha(1150, 1000) < 0.6);
        assert_eq!(status_alpha(5000, 1000), 1.0);
    }

    #[test]
    fn full_key_down_escape_and_enter() {
        // ESC через key_down_full: без клиента -> quit-диалог (C Main.cpp).
        let mut eng = MockEngine::new();
        let mut menu = init_menu(&mut eng, &game_info("", "c1a0", GAME_NORMAL));
        let mut base = MockBase::default();
        menu.vid_init(&mut eng, &ui_snapshot(), &mut base);
        assert!(menu.key_down_full(K_ESCAPE, 0, 0, &mut eng, &mut base));
        assert!(menu.dialog.is_visible());
        // Enter на пункте под курсором: pressed на down, release на up.
        let (mut eng, mut menu) = full_menu_active();
        let mut base = MockBase::default();
        let kind = menu.item_at_cursor().expect("cursor item");
        assert!(menu.key_down_full(K_ENTER, 0, 0, &mut eng, &mut base));
        let pressed = menu.base_for_item(kind).pressed;
        assert!(pressed, "Enter должен взвести pressed у {kind:?}");
        let before = eng.log.len();
        assert!(menu.key_up(K_ENTER, 0, 0, &mut eng));
        assert!(!menu.base_for_item(kind).pressed);
        // Disconnect (первый видимый) release -> диалог, не лог движка.
        assert!(menu.dialog.is_visible());
        assert_eq!(menu.dialog.message.as_deref(), Some("Really disconnect?"));
        let _ = before;
    }

    #[test]
    fn full_arrows_move_cursor_with_wrap_and_skip_inactive() {
        let (mut eng, mut menu) = full_menu_active();
        let mut base = MockBase::default();
        let start = menu.cursor;
        assert!(start >= 0);
        // DOWN/TAB — следующий focusable; UP — назад.
        assert!(menu.key_down_full(K_DOWNARROW, 0, 0, &mut eng, &mut base));
        assert_ne!(menu.cursor, start);
        let after_down = menu.cursor;
        assert!(menu.key_down_full(K_UPARROW, 0, 0, &mut eng, &mut base));
        assert_eq!(menu.cursor, start);
        assert!(menu.key_down_full(K_TAB, 0, 0, &mut eng, &mut base));
        assert_eq!(menu.cursor, after_down);
        // Wrap: много DOWN — курсор не уходит за пределы.
        for _ in 0..30 {
            menu.key_down_full(K_DOWNARROW, 0, 0, &mut eng, &mut base);
        }
        assert!(menu.cursor >= 0 && (menu.cursor as usize) < menu.items.len());
        // Курсор никогда не стоит на background/banner (inactive).
        let kind = menu.cursor_kind().unwrap();
        assert_ne!(kind, ItemKind::Background);
        assert_ne!(kind, ItemKind::Banner);
    }

    #[test]
    fn full_mouse_click_activates_button() {
        let (mut eng, mut menu) = full_menu_active();
        // newGame rect: pos (72,280) size 240x40 (vid_init активного меню).
        assert_eq!(menu.new_game.pos, Point::new(72, 280));
        let hit = menu.mouse_move(100, 290);
        assert_eq!(hit, Some(ItemKind::NewGame));
        let mut base = MockBase::default();
        assert!(menu.key_down_full(K_MOUSE1, 100, 290, &mut eng, &mut base));
        assert!(menu.new_game.base.pressed);
        eng.log.clear();
        assert!(menu.key_up(K_MOUSE1, 100, 290, &mut eng));
        assert!(!menu.new_game.base.pressed);
        assert_eq!(eng.log, vec!["ui_new_game_menu".to_owned()]);
    }

    #[test]
    fn full_banner_logo_emitted_through_draw() {
        let (mut eng, mut menu) = full_menu_active();
        menu.background.enable_logo_movie = true;
        let mut rec = RecordingMainDrawBackend::new();
        menu.draw(&ui_snapshot(), &mut eng, &mut rec);
        assert_eq!(
            eng.logo_draws,
            vec![("logo.avi".to_owned(), 0.0, 70.0, 200.0, 50.0)]
        );
    }
}
