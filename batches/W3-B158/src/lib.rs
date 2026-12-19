//! Порт `xash3d/mainui/controls/PicButton.cpp` (523 строки) +
//! `PicButton.h` (99 строк) — анимированная кнопка с картинкой
//! главного меню (`CMenuPicButton`): отрисовка трёх состояний из
//! `btns_main.bmp` (nofocus/focus/pressed), пульсация, текстовая
//! ветка без картинки, стек кнопок и анимация перехода
//! кнопка→title (`DrawTitleAnim`).
//!
//! Сборка по умолчанию оригинала (`mainui/CMakeLists.txt`):
//! `CS16CLIENT=OFF`, `MAINUI_RENDER_PICBUTTON_TEXT=OFF`,
//! `TA_ALT_MODE` выключен (закомментирован), а `TA_ALT_MODE2=1`
//! задан безусловно в `PicButton.h:28`. Порт повторяет именно эту
//! конфигурацию; отключённые `#ifdef`-ветки см. в SUMMARY.md (NEEDS).
//!
//! Движко-зависимые вызовы (`EngFuncs::PIC_*`, `PlayLocalSound`,
//! `UI_DrawString`, `DrawConsoleString`, `_Event`, родительский
//! `ItemAtCursor`) вынесены в локальный трейт [`PicButtonHost`],
//! глобальное состояние `uiStatic`/цветов — в [`MenuStatics`]
//! (dedup). Статики C++ (`ButtonStack`, `temp`, transition_*,
//! `s_*`) — в [`TransitionContext`]: методы, которые в C++
//! статические, принимают контекст и срез кнопок вызывающего
//! (индексы вместо сырых указателей).

#![allow(non_camel_case_types, dead_code)]

// --- dedup: базовые типы движка (канон — types.rs / Primitive.h) ---

/// integrator: dedup — C: `typedef int HIMAGE` (хэндл картинки движка,
/// `0` = NULL, как в оригинале).
pub type HImage = i32;
/// integrator: dedup — C: `typedef int HFont`.
pub type HFont = i32;

/// integrator: dedup — C: `wrect_t` (`common/wrect.h`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WRect {
    pub left: i32,
    pub right: i32,
    pub top: i32,
    pub bottom: i32,
}

/// dedup wave2: `Point`/`Size` — канон `xtypes` (Primitive.h). Локальный
/// `impl new` удалён: канонический `new` тождествен по сигнатуре (const fn).
pub use xtypes::{Point, Size};

/// integrator: dedup — C: `QMF_*` (`Primitive.h:52-69`); в файле
/// используются только перечисленные ниже.
pub const QMF_GRAYED: u32 = 1 << 1;
pub const QMF_DROPSHADOW: u32 = 1 << 4;
pub const QMF_SILENT: u32 = 1 << 5;
pub const QMF_HASMOUSEFOCUS: u32 = 1 << 6;
pub const QMF_MOUSEONLY: u32 = 1 << 7;
pub const QMF_NOTIFY: u32 = 1 << 9;
pub const QMF_HASKEYBOARDFOCUS: u32 = 1 << 11;

/// integrator: dedup — C: `ETextFlags` (`BaseMenu.h:176`).
pub const ETF_FORCECOL: u32 = 1 << 0;
pub const ETF_SHADOW: u32 = 1 << 1;
pub const ETF_NOSIZELIMIT: u32 = 1 << 2;
pub const ETF_ADDITIVE: u32 = 1 << 3;

/// integrator: dedup — C: `QM_TOP|QM_LEFT` (`Primitive.h:76-81`).
pub const QM_TOP: u32 = 1 << 0;
pub const QM_LEFT: u32 = 1 << 2;
pub const QM_TOPLEFT: u32 = QM_TOP | QM_LEFT;

/// integrator: dedup — C: `enum EFocusAnimation` (`Primitive.h:87`).
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FocusAnimation {
    NoFocusAnimation = 0,
    HighlightIfFocus = 1,
    PulseIfFocus = 2,
}

/// integrator: dedup — C: `CMenuBaseWindow::EAnimation` (`BaseWindow.h:42`).
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowAnimation {
    No = 0,
    Out = 1,
    In = 2,
}

/// integrator: dedup — C: `QM_PRESSED`/`QM_RELEASED` (`EventSystem.h`);
/// числовые значения в файле не используются, только смысл события.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuEvent {
    Pressed,
    Released,
}

// --- константы из PicButton.h / BtnsBMPTable.h / BaseMenu.h ---

/// C: `#define TA_ALT_MODE2 1` (`PicButton.h:28`) — при включённой
/// анимации перехода картинка рисуется целиком, без `wrect_t`.
pub const TA_ALT_MODE2: bool = true;
/// C: `#define TTT_PERIOD 200.0f` (`PicButton.h:31`) — период анимации title.
pub const TTT_PERIOD: f32 = 200.0;
/// C: `#define UI_MAX_MENUDEPTH 64` (`BaseMenu.h:30`) — размер `ButtonStack`.
pub const UI_MAX_MENUDEPTH: usize = 64;
/// C: `#define UI_PULSE_DIVISOR 75.0f` (`BaseMenu.h:33`).
pub const UI_PULSE_DIVISOR: f32 = 75.0;
/// C: `#define UI_BUTTONS_WIDTH 240` (`BaseMenu.h:43`).
pub const UI_BUTTONS_WIDTH: i32 = 240;
/// C: `#define UI_BUTTONS_HEIGHT 40` (`BaseMenu.h:44`).
pub const UI_BUTTONS_HEIGHT: i32 = 40;

/// C: `#define BUTTON_NOFOCUS 0` (`BtnsBMPTable.h:99`).
pub const BUTTON_NOFOCUS: i32 = 0;
/// C: `#define BUTTON_FOCUS 1` (`BtnsBMPTable.h:100`).
pub const BUTTON_FOCUS: i32 = 1;
/// C: `#define BUTTON_PRESSED 2` (`BtnsBMPTable.h:101`).
pub const BUTTON_PRESSED: i32 = 2;

/// C: `PC_BUTTONCOUNT` (`BtnsBMPTable.h:92`) — сентинел enum, он же
/// длина `buttonsPics[]` в `uiStatic_t` (`BaseMenu.h:111`): 71 картинка
/// с индексами 0..=70.
pub const PC_BUTTONCOUNT: usize = 71;

/// integrator: dedup — C: `enum EDefaultBtns` (`BtnsBMPTable.h:19-93`),
/// порядок и значения 1:1 (канонический enum живёт в порте
/// `BtnsBMPTable` мейн-крейта).
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EDefaultBtns {
    PcNewGame = 0,
    PcResumeGame = 1,
    PcHazardCourse = 2,
    PcConfig = 3,
    PcLoadGame = 4,
    PcSaveLoadGame = 5,
    PcViewReadme = 6,
    PcQuit = 7,
    PcMultiplayer = 8,
    PcEasy = 9,
    PcMedium = 10,
    PcDifficult = 11,
    PcSaveGame = 12,
    PcLoadGame2 = 13,
    PcCancel = 14,
    PcGameOptions = 15,
    PcVideo = 16,
    PcAudio = 17,
    PcControls = 18,
    PcDone = 19,
    PcQuickstart = 20,
    PcUseDefaults = 21,
    PcOk = 22,
    PcVidOpt = 23,
    PcVidModes = 24,
    PcAdvControls = 25,
    PcOrderHl = 26,
    PcDelete = 27,
    PcInetGame = 28,
    PcChatRooms = 29,
    PcLanGame = 30,
    PcCustomize = 31,
    PcSkip = 32,
    PcExit = 33,
    PcConnect = 34,
    PcRefresh = 35,
    PcFilter = 36,
    PcFilter2 = 37,
    PcCreate = 38,
    PcCreateGame = 39,
    PcChatRooms2 = 40,
    PcListRooms = 41,
    PcSearch = 42,
    PcServers = 43,
    PcJoin = 44,
    PcFind = 45,
    PcCreateRoom = 46,
    PcJoinGame = 47,
    PcSearchGames = 48,
    PcFindGame = 49,
    PcStartGame = 50,
    PcViewGameInfo = 51,
    PcUpdate = 52,
    PcAddServer = 53,
    PcDisconnect = 54,
    PcConsole = 55,
    PcContentControl = 56,
    PcUpdate2 = 57,
    PcVisitWon = 58,
    PcPreviews = 59,
    PcAdvOpt = 60,
    Pc3dinfoSite = 61,
    PcCustomGame = 62,
    PcActivate = 63,
    PcInstall = 64,
    PcVisitWebSite = 65,
    PcRefreshList = 66,
    PcDeactivate = 67,
    PcAdvOpt2 = 68,
    PcSpectateGame = 69,
    PcSpectateGames = 70,
    /// C: `PC_BUTTONCOUNT` — must be last.
    PcButtonCount = 71,
}

impl EDefaultBtns {
    pub fn as_i32(self) -> i32 {
        self as i32
    }
    pub fn from_i32(v: i32) -> Option<Self> {
        const ALL: [EDefaultBtns; 72] = [
            EDefaultBtns::PcNewGame,
            EDefaultBtns::PcResumeGame,
            EDefaultBtns::PcHazardCourse,
            EDefaultBtns::PcConfig,
            EDefaultBtns::PcLoadGame,
            EDefaultBtns::PcSaveLoadGame,
            EDefaultBtns::PcViewReadme,
            EDefaultBtns::PcQuit,
            EDefaultBtns::PcMultiplayer,
            EDefaultBtns::PcEasy,
            EDefaultBtns::PcMedium,
            EDefaultBtns::PcDifficult,
            EDefaultBtns::PcSaveGame,
            EDefaultBtns::PcLoadGame2,
            EDefaultBtns::PcCancel,
            EDefaultBtns::PcGameOptions,
            EDefaultBtns::PcVideo,
            EDefaultBtns::PcAudio,
            EDefaultBtns::PcControls,
            EDefaultBtns::PcDone,
            EDefaultBtns::PcQuickstart,
            EDefaultBtns::PcUseDefaults,
            EDefaultBtns::PcOk,
            EDefaultBtns::PcVidOpt,
            EDefaultBtns::PcVidModes,
            EDefaultBtns::PcAdvControls,
            EDefaultBtns::PcOrderHl,
            EDefaultBtns::PcDelete,
            EDefaultBtns::PcInetGame,
            EDefaultBtns::PcChatRooms,
            EDefaultBtns::PcLanGame,
            EDefaultBtns::PcCustomize,
            EDefaultBtns::PcSkip,
            EDefaultBtns::PcExit,
            EDefaultBtns::PcConnect,
            EDefaultBtns::PcRefresh,
            EDefaultBtns::PcFilter,
            EDefaultBtns::PcFilter2,
            EDefaultBtns::PcCreate,
            EDefaultBtns::PcCreateGame,
            EDefaultBtns::PcChatRooms2,
            EDefaultBtns::PcListRooms,
            EDefaultBtns::PcSearch,
            EDefaultBtns::PcServers,
            EDefaultBtns::PcJoin,
            EDefaultBtns::PcFind,
            EDefaultBtns::PcCreateRoom,
            EDefaultBtns::PcJoinGame,
            EDefaultBtns::PcSearchGames,
            EDefaultBtns::PcFindGame,
            EDefaultBtns::PcStartGame,
            EDefaultBtns::PcViewGameInfo,
            EDefaultBtns::PcUpdate,
            EDefaultBtns::PcAddServer,
            EDefaultBtns::PcDisconnect,
            EDefaultBtns::PcConsole,
            EDefaultBtns::PcContentControl,
            EDefaultBtns::PcUpdate2,
            EDefaultBtns::PcVisitWon,
            EDefaultBtns::PcPreviews,
            EDefaultBtns::PcAdvOpt,
            EDefaultBtns::Pc3dinfoSite,
            EDefaultBtns::PcCustomGame,
            EDefaultBtns::PcActivate,
            EDefaultBtns::PcInstall,
            EDefaultBtns::PcVisitWebSite,
            EDefaultBtns::PcRefreshList,
            EDefaultBtns::PcDeactivate,
            EDefaultBtns::PcAdvOpt2,
            EDefaultBtns::PcSpectateGame,
            EDefaultBtns::PcSpectateGames,
            EDefaultBtns::PcButtonCount,
        ];
        if (0..72).contains(&v) {
            Some(ALL[v as usize])
        } else {
            None
        }
    }
}

// --- коды клавиш (dedup: engine/keydefs.h) ---

/// integrator: dedup — C: `K_ENTER` (`engine/keydefs.h:23`).
pub const K_ENTER: i32 = 13;
/// integrator: dedup — C: `K_KP_ENTER` (`engine/keydefs.h:66`).
pub const K_KP_ENTER: i32 = 169;
/// integrator: dedup — C: `K_A_BUTTON = K_AUX1` (`keydefs.h:88-89`);
/// входит в `IsEnter` при включённом `XASH_DISABLE_FWGS_EXTENSIONS=off`
/// (дефолт сборки).
pub const K_A_BUTTON: i32 = 207;
/// integrator: dedup — C: `K_MOUSE1` (`engine/keydefs.h:158`).
pub const K_MOUSE1: i32 = 241;

/// C: `UI::Key::IsEnter` (`Utils.h:219`) — Enter / KP Enter / геймпад A.
pub fn is_enter(key: i32) -> bool {
    matches!(key, K_ENTER | K_KP_ENTER | K_A_BUTTON)
}

/// C: `UI::Key::IsLeftMouse` (`Utils.h:233`).
pub fn is_left_mouse(key: i32) -> bool {
    key == K_MOUSE1
}

/// C: `uiSoundLaunch` в не-CS16 сборке (`BaseMenu.cpp:57`).
pub const UI_SOUND_LAUNCH: &str = "media/launch_select2.wav";

// --- цвета (dedup: BaseMenu.cpp:68-77, значения по умолчанию) ---

/// integrator: dedup — C: `uiColorHelp = 0xFF7F7F7F`.
pub const UI_COLOR_HELP_DEFAULT: u32 = 0xFF7F_7F7F;
/// integrator: dedup — C: `uiColorWhite = 0xFFFFFFFF`.
pub const UI_COLOR_WHITE_DEFAULT: u32 = 0xFFFF_FFFF;
/// integrator: dedup — C: `uiColorDkGrey = 0x80404040`.
pub const UI_COLOR_DK_GREY_DEFAULT: u32 = 0x8040_4040;
/// integrator: dedup — C: `uiColorBlack = 0x80000000`.
pub const UI_COLOR_BLACK_DEFAULT: u32 = 0x8000_0000;

/// C: `UnpackRGB` (`Utils.h:89`) — каналы без альфы.
pub fn unpack_rgb(color: u32) -> (i32, i32, i32) {
    (
        ((color & 0x00FF_0000) >> 16) as i32,
        ((color & 0x0000_FF00) >> 8) as i32,
        (color & 0x0000_00FF) as i32,
    )
}

fn interp_val(from: f32, to: f32, frac: f32) -> f32 {
    from + (to - from) * frac
}

/// C: `InterpColor` (`Utils.h:117`): поканальная интерполяция
/// RGBA, float→uint — усечение (в C), в Rust `as u32` (насыщение
/// на границах, для валидных frac неотличимо).
pub fn interp_color(from: u32, to: u32, frac: f32) -> u32 {
    let ch = |shift: u32| -> u32 {
        let a = ((from >> shift) & 0xFF) as f32;
        let b = ((to >> shift) & 0xFF) as f32;
        interp_val(a, b, frac) as u32
    };
    (ch(24) << 24) | (ch(16) << 16) | (ch(8) << 8) | ch(0)
}

// --- uiStatic (dedup: BaseMenu.h:74-128, только читаемые полям) ---

/// integrator: dedup — минимальная копия `uiStatic_t` + глобальных
/// цветов меню: только поля, которые читает `PicButton.cpp`.
/// В мейн-крейте заменить живым `uiStatic` (C хранит именно его).
#[derive(Clone, Debug)]
pub struct MenuStatics {
    pub real_time: i32,
    pub scale_x: f32,
    pub scale_y: f32,
    /// `buttonsPics[PC_BUTTONCOUNT]` — предкешированные картинки кнопок.
    pub buttons_pics: [HImage; PC_BUTTONCOUNT],
    /// Ширина `btns_main.bmp` целиком.
    pub buttons_width: i32,
    /// Высота одной кнопки со всеми состояниями (в файле не читается,
    /// оставлена для полноты канона).
    pub buttons_height: i32,
    pub buttons_draw_width: i32,
    pub buttons_draw_height: i32,
    pub color_help: u32,
    pub color_white: u32,
    pub color_dk_grey: u32,
    pub color_black: u32,
}

impl Default for MenuStatics {
    fn default() -> Self {
        MenuStatics {
            real_time: 0,
            scale_x: 1.0,
            scale_y: 1.0,
            buttons_pics: [0; PC_BUTTONCOUNT],
            buttons_width: 0,
            buttons_height: 0,
            buttons_draw_width: 0,
            buttons_draw_height: 0,
            color_help: UI_COLOR_HELP_DEFAULT,
            color_white: UI_COLOR_WHITE_DEFAULT,
            color_dk_grey: UI_COLOR_DK_GREY_DEFAULT,
            color_black: UI_COLOR_BLACK_DEFAULT,
        }
    }
}

// --- трейт движковой обвязки ---

/// Сервисы движка/фреймворка, которые дёргает `PicButton.cpp`.
/// Дефолтные тела — no-op/нулевые: конкретный хост в мейн-крейте
/// обязан переопределить PIC-вызовы и отрисовку строк на живые
/// `EngFuncs::*`/`UI_DrawString` (см. NEEDS в SUMMARY.md).
pub trait PicButtonHost {
    /// C: `EngFuncs::PIC_Set(pic, r, g, b, a)`. В `DrawTitleAnim`
    /// оригинал зовёт с тремя каналами — туда порт передаёт `a=255`,
    /// как дефолт движкового макроса.
    fn pic_set(&mut self, _pic: HImage, _r: i32, _g: i32, _b: i32, _a: i32) {}
    /// C: `EngFuncs::PIC_DrawAdditive(x, y, w, h, &rect)`.
    fn pic_draw_additive_rect(&mut self, _x: i32, _y: i32, _w: i32, _h: i32, _rect: &WRect) {}
    /// C: `EngFuncs::PIC_DrawAdditive(x, y, w, h)` — ветка
    /// `TA_ALT_MODE2` (картинка целиком, без rect).
    fn pic_draw_additive(&mut self, _x: i32, _y: i32, _w: i32, _h: i32) {}
    /// C: `EngFuncs::PIC_Load(filename)`.
    fn pic_load(&mut self, _filename: &str) -> HImage {
        0
    }
    /// C: `EngFuncs::PlayLocalSound(name)` (флаг `QMF_SILENT`
    /// обрабатывает [`PicButton::play_local_sound`], как `BaseItem`).
    fn play_local_sound(&mut self, _name: &str) {}
    /// C: `EngFuncs::DrawSetTextColor(r, g, b)`.
    fn draw_set_text_color(&mut self, _r: i32, _g: i32, _b: i32) {}
    /// C: `EngFuncs::DrawConsoleString(coord, text)`.
    fn draw_console_string(&mut self, _coord: Point, _text: &str) {}
    /// C: `EngFuncs::ConsoleCharacterHeight()`.
    fn console_char_height(&self) -> i32 {
        0
    }
    /// C: `UI_DrawString(font, pos, size, text, color, charH, align, flags)`
    /// (в ветке `MAINUI_RENDER_PICBUTTON_TEXT` есть второй вызов с
    /// blur-шрифтом — здесь не моделируется, см. SUMMARY.md).
    #[allow(clippy::too_many_arguments)]
    fn draw_string(
        &mut self,
        _font: HFont,
        _pos: Point,
        _size: Size,
        _text: &str,
        _color: u32,
        _char_h: i32,
        _align: u32,
        _flags: u32,
    ) {
    }
    /// C: `this == m_pParent->ItemAtCursor()`. В C родитель здесь
    /// разыменовывается безусловно (null-parent = UB); хост обязан
    /// отвечать за «я ли под курсором» сам (см. NEEDS).
    fn parent_item_at_cursor_is_self(&self) -> bool {
        false
    }
    /// C: `CMenuBaseItem::_Event(ev)` — диспатч `onPressed`/`onReleased`
    /// и т.д. в BaseItem; здесь — точка входа для хоста-колбэков.
    fn on_event(&mut self, _ev: MenuEvent) {}
}

// --- Quad / состояние анимации ---

/// C: `struct Quad` (`PicButton.h:64`) — углы интерполяции
/// перехода (x, y — левый верхний, lx, ly — ширина/высота).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Quad {
    pub x: f32,
    pub y: f32,
    pub lx: f32,
    pub ly: f32,
}

/// C: `enum animState_e { AS_TO_TITLE = 0, AS_TO_BUTTON }` (`PicButton.h:63`).
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnimState {
    ToTitle = 0,
    ToButton = 1,
}

// --- TransitionContext: статики C++ (PicButton.cpp:26-28,345-350) ---

/// Состояние файловых статиков оригинала:
/// `ButtonStack[UI_MAX_MENUDEPTH]` + `ButtonStackDepth` →
/// [`stack`](TransitionContext::stack) (индексы кнопок в срезе
/// вызывающего, глубина = длина вектора — отдельного счётчика нет),
/// `CMenuPicButton::temp` → [`temp`](TransitionContext::temp),
/// `transition_state`/`transition_initial_time` →
/// [`state`](TransitionContext::state)/[`initial_time`](TransitionContext::initial_time),
/// `s_hCurrentTransPic`/`s_pCurrentTransRect`/`s_CurrentLerpQuads` →
/// одноимённые поля. Инициализация — как в C: `AS_TO_TITLE`, время 0.
#[derive(Clone, Debug)]
pub struct TransitionContext {
    pub stack: Vec<usize>,
    pub temp: Option<usize>,
    pub state: AnimState,
    pub initial_time: i32,
    pub current_trans_pic: HImage,
    pub current_trans_rect: WRect,
    pub current_lerp_quads: [Quad; 2],
}

impl Default for TransitionContext {
    fn default() -> Self {
        TransitionContext {
            stack: Vec::new(),
            temp: None,
            state: AnimState::ToTitle,
            initial_time: 0,
            current_trans_pic: 0,
            current_trans_rect: WRect::default(),
            current_lerp_quads: [Quad::default(), Quad::default()],
        }
    }
}

impl TransitionContext {
    pub fn new() -> Self {
        Self::default()
    }

    /// C: `ButtonStackDepth` — глубина стека.
    pub fn depth(&self) -> usize {
        self.stack.len()
    }

    /// C: `ButtonStack[ButtonStackDepth-1] == this` (верх стека — `idx`).
    pub fn top_is(&self, idx: usize) -> bool {
        self.stack.last() == Some(&idx)
    }
}

// --- CMenuPicButton ---

/// Порт `CMenuPicButton : CMenuBaseItem`. Поля базы (`BaseItem.h`)
/// уплощены сюда с dedup-именами: `iFlags`→[`flags`](PicButton::flags),
/// `m_scPos`→[`sc_pos`](PicButton::sc_pos), `m_scSize`→
/// [`sc_size`](PicButton::sc_size), `m_scChSize`→
/// [`sc_char_size`](PicButton::sc_char_size), `szName`→
/// [`name`](PicButton::name), `szStatusText`→
/// [`status_text`](PicButton::status_text) (`Option` вместо сырого
/// указателя: `None` = NULL в C), `colorBase`/`colorFocus`,
/// `eTextAlignment`, `eFocusAnimation`, `font`, `m_bPressed`→
/// [`pressed`](PicButton::pressed), `m_iLastFocusTime`→
/// [`last_focus_time`](PicButton::last_focus_time).
/// Родитель (`m_pParent`) не хранится: принадлежность «под курсором»
/// спрашивает хост (см. [`PicButtonHost::parent_item_at_cursor_is_self`]).
#[derive(Clone, Debug)]
pub struct PicButton {
    // BaseItem
    pub flags: u32,
    pub size: Size,
    pub sc_pos: Point,
    pub sc_size: Size,
    pub sc_char_size: i32,
    pub name: String,
    pub status_text: Option<String>,
    pub color_base: u32,
    pub color_focus: u32,
    pub text_alignment: u32,
    pub focus_animation: FocusAnimation,
    pub font: HFont,
    pub pressed: bool,
    pub last_focus_time: i32,
    // PicButton (public в C++)
    pub enable_transitions: bool,
    pub pulse: bool,
    roll_over: bool,
    h_pic: HImage,
    button_id: i32,
    focus_start_time: i32,
    old_state: i32,
    title_lerp_quads: [Quad; 2],
    trans_pic: HImage,
}

impl Default for PicButton {
    fn default() -> Self {
        Self::new()
    }
}

impl PicButton {
    /// C: `CMenuPicButton::CMenuPicButton()` (`PicButton.cpp:31`):
    /// `bEnableTransitions=true`, `eFocusAnimation=QM_HIGHLIGHTIFFOCUS`,
    /// `iFlags=QMF_DROPSHADOW` (присваивание, не OR),
    /// `eTextAlignment=QM_TOPLEFT`, `SetSize(UI_BUTTONS_WIDTH,
    /// UI_BUTTONS_HEIGHT)`, `m_iLastFocusTime=-512`, `iOldState=NOFOCUS`.
    /// `bRollOver` в C++ конструкторе не инициализируется; здесь `false`.
    pub fn new() -> Self {
        PicButton {
            flags: QMF_DROPSHADOW,
            size: Size::new(UI_BUTTONS_WIDTH, UI_BUTTONS_HEIGHT),
            sc_pos: Point::default(),
            sc_size: Size::default(),
            sc_char_size: 0,
            name: String::new(),
            status_text: None,
            color_base: 0,
            color_focus: 0,
            text_alignment: QM_TOPLEFT,
            focus_animation: FocusAnimation::HighlightIfFocus,
            font: 0,
            pressed: false,
            last_focus_time: -512,
            enable_transitions: true,
            pulse: false,
            roll_over: false,
            h_pic: 0,
            button_id: 0,
            focus_start_time: 0,
            old_state: BUTTON_NOFOCUS,
            title_lerp_quads: [Quad::default(), Quad::default()],
            trans_pic: 0,
        }
    }

    /// C: `CMenuBaseItem::SetSize(w, h)` — только `size`, не `m_scSize`
    /// (render-размеры считает `CalcSizes` фреймворка, здесь — сеттеры).
    pub fn set_size(&mut self, w: i32, h: i32) {
        self.size = Size::new(w, h);
    }

    /// Render-позиция (`m_scPos`), выставляется фреймворком в C.
    pub fn set_sc_pos(&mut self, x: i32, y: i32) {
        self.sc_pos = Point::new(x, y);
    }

    /// Render-размер (`m_scSize`), выставляется фреймворком в C.
    pub fn set_sc_size(&mut self, w: i32, h: i32) {
        self.sc_size = Size::new(w, h);
    }

    pub fn h_pic(&self) -> HImage {
        self.h_pic
    }

    pub fn button_id(&self) -> i32 {
        self.button_id
    }

    pub fn focus_start_time(&self) -> i32 {
        self.focus_start_time
    }

    pub fn old_state(&self) -> i32 {
        self.old_state
    }

    pub fn is_roll_over(&self) -> bool {
        self.roll_over
    }

    pub fn trans_pic(&self) -> HImage {
        self.trans_pic
    }

    pub fn title_lerp_quads(&self) -> [Quad; 2] {
        self.title_lerp_quads
    }

    /// C: `CMenuBaseItem::PlayLocalSound` (`BaseItem.h:126`):
    /// при `QMF_SILENT` — тишина, иначе `EngFuncs::PlayLocalSound`.
    pub fn play_local_sound(&self, host: &mut dyn PicButtonHost, name: &str) {
        if self.flags & QMF_SILENT != 0 {
            return;
        }
        host.play_local_sound(name);
    }

    /// C: `CMenuPicButton::KeyDown` (`PicButton.cpp:84`):
    /// Enter (не mouse-only) или левая мышь с mouse-focus →
    /// handled + `_Event(QM_PRESSED)`.
    pub fn key_down(&self, host: &mut dyn PicButtonHost, key: i32) -> bool {
        let handled = (is_enter(key) && self.flags & QMF_MOUSEONLY == 0)
            || (is_left_mouse(key) && self.flags & QMF_HASMOUSEFOCUS != 0);
        if handled {
            host.on_event(MenuEvent::Pressed);
        }
        handled
    }

    /// C: `CMenuPicButton::KeyUp` (`PicButton.cpp:62`): те же условия,
    /// при срабатывании — `temp = this`, `_Event(QM_RELEASED)`, звук
    /// `uiSoundLaunch`. Ветка `SetTransPicForLast(hPic)` выключена
    /// `TA_ALT_MODE2` и потому опущена. Возвращает «звук был» (handled).
    pub fn key_up(
        &self,
        host: &mut dyn PicButtonHost,
        ctx: &mut TransitionContext,
        idx: usize,
        key: i32,
    ) -> bool {
        let sound = (is_enter(key) && self.flags & QMF_MOUSEONLY == 0)
            || (is_left_mouse(key) && self.flags & QMF_HASMOUSEFOCUS != 0);
        if sound {
            ctx.temp = Some(idx);
            host.on_event(MenuEvent::Released);
            self.play_local_sound(host, UI_SOUND_LAUNCH);
        }
        sound
    }

    /// C: `CMenuPicButton::SetPicture(EDefaultBtns ID)` (`PicButton.cpp:288`):
    /// проверка `ID < 0 || ID > PC_BUTTONCOUNT` (в C строго `>`, т.е.
    /// сентинел `PC_BUTTONCOUNT` проходит и в C читает за границей
    /// `buttonsPics[]` — здесь индекс 71 даёт `hPic=0` через `get`,
    /// а `button_id` пишется как в оригинале). Сырой `i32` —
    /// чтобы сохранить проверяемость отрицательных/больших ID.
    pub fn set_picture_id(&mut self, statics: &MenuStatics, id: i32) {
        if id < 0 || id > PC_BUTTONCOUNT as i32 {
            return;
        }
        self.h_pic = statics.buttons_pics.get(id as usize).copied().unwrap_or(0);
        self.button_id = id;
    }

    /// C: `CMenuPicButton::SetPicture(const char*)` (`PicButton.cpp:300`):
    /// `hPic = EngFuncs::PIC_Load(filename)`, `button_id` не трогается.
    pub fn set_picture_file(&mut self, host: &mut dyn PicButtonHost, filename: &str) {
        self.h_pic = host.pic_load(filename);
    }

    /// C: `CMenuPicButton::DrawButton` (`PicButton.cpp:107`) без
    /// `ALT_PICBUTTON_FOCUS_ANIM` (закомментирован в оригинале):
    /// `PIC_Set` + `PIC_DrawAdditive` в `m_scPos` размером
    /// `buttons_draw_width/height`, саб-ректа `rects[state]`.
    /// Индекс вне `rects` в C — UB; здесь вызывающие передают 0..=2,
    /// `get` с фолбэком на нулевой rect страхует от паники.
    pub fn draw_button(
        &self,
        host: &mut dyn PicButtonHost,
        statics: &MenuStatics,
        r: i32,
        g: i32,
        b: i32,
        a: i32,
        rects: &[WRect],
        state: usize,
    ) {
        host.pic_set(self.h_pic, r, g, b, a);
        let rect = rects.get(state).copied().unwrap_or_default();
        host.pic_draw_additive_rect(
            self.sc_pos.x,
            self.sc_pos.y,
            statics.buttons_draw_width,
            statics.buttons_draw_height,
            &rect,
        );
    }

    /// C: `CMenuPicButton::Draw` (`PicButton.cpp:125`) в дефолтной
    /// конфигурации (без `CS16CLIENT`, без `MAINUI_RENDER_PICBUTTON_TEXT`).
    /// Сохраняет ранние `return` оригинала: верх стека кнопок в
    /// картинной ветке и grayed/no-cursor в текстовой ветке не
    /// обновляют `iOldState`.
    pub fn draw(
        &mut self,
        host: &mut dyn PicButtonHost,
        statics: &MenuStatics,
        ctx: &TransitionContext,
        idx: usize,
    ) {
        let mut state = BUTTON_NOFOCUS;

        if self.flags & (QMF_HASMOUSEFOCUS | QMF_HASKEYBOARDFOCUS) != 0 {
            state = BUTTON_FOCUS;
        }
        if self.pressed {
            state = BUTTON_PRESSED;
        }

        if self.old_state == BUTTON_NOFOCUS && state != BUTTON_NOFOCUS {
            self.focus_start_time = statics.real_time;
        }

        // `#ifndef CS16CLIENT`: статус-текст справа от кнопки.
        if let Some(status) = self.status_text.clone() {
            if self.flags & QMF_NOTIFY != 0 {
                // C: (int)(m_scPos.x + 290 * scaleX) — float, усечение.
                let coord_x = (self.sc_pos.x as f32 + 290.0 * statics.scale_x) as i32;
                let coord_y = self.sc_pos.y + self.sc_size.h / 2 - host.console_char_height() / 2;
                let (r, g, b) = unpack_rgb(statics.color_help);
                host.draw_set_text_color(r, g, b);
                host.draw_console_string(Point::new(coord_x, coord_y), &status);
            }
        }

        // C: int a = (512 - (realTime - m_iLastFocusTime)) >> 1;
        let a = (512 - (statics.real_time - self.last_focus_time)) >> 1;

        if self.h_pic != 0 {
            // C: if (ButtonStackDepth && ButtonStack[depth-1] == this) return;
            if ctx.top_is(idx) {
                return;
            }

            let (r, g, b) = unpack_rgb(if self.flags & QMF_GRAYED != 0 {
                statics.color_dk_grey
            } else {
                statics.color_white
            });

            let rects = [
                WRect {
                    left: 0,
                    right: statics.buttons_width,
                    top: 0,
                    bottom: 26,
                },
                WRect {
                    left: 0,
                    right: statics.buttons_width,
                    top: 26,
                    bottom: 52,
                },
                WRect {
                    left: 0,
                    right: statics.buttons_width,
                    top: 52,
                    bottom: 78,
                },
            ];

            if state == BUTTON_NOFOCUS && a > 0 {
                self.draw_button(host, statics, r, g, b, a, &rects, BUTTON_FOCUS as usize);
            }

            let pulse = (state == BUTTON_NOFOCUS && self.pulse)
                || (state == BUTTON_FOCUS && self.focus_animation == FocusAnimation::PulseIfFocus);
            if pulse {
                // C: 255 * (0.5 + 0.5 * sin(realTime / (UI_PULSE_DIVISOR * 2)))
                let alpha = (255.0
                    * (0.5 + 0.5 * (statics.real_time as f32 / (UI_PULSE_DIVISOR * 2.0)).sin()))
                    as i32;
                host.pic_set(self.h_pic, r, g, b, alpha);
                host.pic_draw_additive_rect(
                    self.sc_pos.x,
                    self.sc_pos.y,
                    statics.buttons_draw_width,
                    statics.buttons_draw_height,
                    &rects[BUTTON_FOCUS as usize],
                );
                host.pic_draw_additive_rect(
                    self.sc_pos.x,
                    self.sc_pos.y,
                    statics.buttons_draw_width,
                    statics.buttons_draw_height,
                    &rects[BUTTON_NOFOCUS as usize],
                );
            } else if state == BUTTON_FOCUS {
                // Focus: сначала фокусный саб-ректа, затем nofocus —
                // обоими с полным альфа и повторным PIC_Set (как в C).
                host.pic_set(self.h_pic, r, g, b, 255);
                host.pic_draw_additive_rect(
                    self.sc_pos.x,
                    self.sc_pos.y,
                    statics.buttons_draw_width,
                    statics.buttons_draw_height,
                    &rects[BUTTON_FOCUS as usize],
                );
                host.pic_set(self.h_pic, r, g, b, 255);
                host.pic_draw_additive_rect(
                    self.sc_pos.x,
                    self.sc_pos.y,
                    statics.buttons_draw_width,
                    statics.buttons_draw_height,
                    &rects[BUTTON_NOFOCUS as usize],
                );
            } else {
                host.pic_set(self.h_pic, r, g, b, 255);
                host.pic_draw_additive_rect(
                    self.sc_pos.x,
                    self.sc_pos.y,
                    statics.buttons_draw_width,
                    statics.buttons_draw_height,
                    &rects[state as usize],
                );
            }
        } else {
            // Текстовая ветка без MAINUI_RENDER_PICBUTTON_TEXT.
            let name = self.name.clone();
            let mut textflags = 0u32;
            if self.flags & QMF_DROPSHADOW != 0 {
                textflags |= ETF_SHADOW;
            }
            textflags |= ETF_NOSIZELIMIT | ETF_FORCECOL;

            if self.flags & QMF_GRAYED != 0 {
                host.draw_string(
                    self.font,
                    self.sc_pos,
                    self.sc_size,
                    &name,
                    statics.color_dk_grey,
                    self.sc_char_size,
                    self.text_alignment,
                    textflags,
                );
                return; // grayed (iOldState не обновляется — как в C)
            }

            if !host.parent_item_at_cursor_is_self() {
                host.draw_string(
                    self.font,
                    self.sc_pos,
                    self.sc_size,
                    &name,
                    self.color_base,
                    self.sc_char_size,
                    self.text_alignment,
                    textflags,
                );
                return; // no focus (iOldState не обновляется — как в C)
            }

            match self.focus_animation {
                FocusAnimation::HighlightIfFocus => {
                    host.draw_string(
                        self.font,
                        self.sc_pos,
                        self.sc_size,
                        &name,
                        self.color_focus,
                        self.sc_char_size,
                        self.text_alignment,
                        textflags,
                    );
                }
                FocusAnimation::PulseIfFocus => {
                    let pulsar = 0.5 + 0.5 * (statics.real_time as f32 / UI_PULSE_DIVISOR).sin();
                    let color = interp_color(self.color_base, self.color_focus, pulsar);
                    host.draw_string(
                        self.font,
                        self.sc_pos,
                        self.sc_size,
                        &name,
                        color,
                        self.sc_char_size,
                        self.text_alignment,
                        textflags,
                    );
                }
                FocusAnimation::NoFocusAnimation => {}
            }
        }

        self.old_state = state;
    }

    // ==================== анимации перехода (PicButton.cpp:307+) ====================

    /// C: `CMenuPicButton::LerpQuad` (`PicButton.cpp:421`).
    pub fn lerp_quad(a: Quad, b: Quad, frac: f32) -> Quad {
        Quad {
            x: a.x + (b.x - a.x) * frac,
            y: a.y + (b.y - a.y) * frac,
            lx: a.lx + (b.lx - a.lx) * frac,
            ly: a.ly + (b.ly - a.ly) * frac,
        }
    }

    /// C: `CMenuPicButton::GetTitleTransFraction` (`PicButton.cpp:352`):
    /// только верхний кламп в 1.0; отрицательные значения (часы «назад»)
    /// сохраняются, как в оригинале. Время — из [`MenuStatics::real_time`],
    /// не из контекста: в C это `uiStatic.realTime`.
    pub fn get_title_trans_fraction(ctx: &TransitionContext, statics: &MenuStatics) -> f32 {
        let mut fraction = (statics.real_time - ctx.initial_time) as f32 / TTT_PERIOD;
        if fraction > 1.0 {
            fraction = 1.0;
        }
        fraction
    }

    /// C: `CMenuPicButton::PushPButtonStack` (`PicButton.cpp:337`):
    /// дубль верха стека игнорируется. В C нет проверки переполнения
    /// массива на 64 — здесь полный стек просто не растёт (UB → no-op).
    pub fn push_pbutton_stack(ctx: &mut TransitionContext, idx: usize) {
        if ctx.top_is(idx) {
            return;
        }
        if ctx.stack.len() >= UI_MAX_MENUDEPTH {
            return;
        }
        ctx.stack.push(idx);
    }

    /// C: `CMenuPicButton::PopPButtonStack` (`PicButton.cpp:311`):
    /// сначала `SetTitleAnim(AS_TO_BUTTON)` у кнопки на вершине,
    /// затем уменьшение глубины.
    pub fn pop_pbutton_stack(
        ctx: &mut TransitionContext,
        buttons: &mut [PicButton],
        statics: &MenuStatics,
    ) {
        if ctx.depth() > 0 {
            Self::set_title_anim(ctx, buttons, AnimState::ToButton, statics);
            ctx.stack.pop();
        }
    }

    /// C: `CMenuPicButton::ClearButtonStack` (`PicButton.cpp:519`):
    /// глубина 0 и зануление массива. `temp` и transition-поля в C
    /// не трогаются — здесь так же.
    pub fn clear_button_stack(ctx: &mut TransitionContext) {
        ctx.stack.clear();
    }

    /// C: `CMenuPicButton::GetLastButtonText` (`PicButton.cpp:324`):
    /// `szName` кнопки на вершине стека или `None` (NULL).
    pub fn get_last_button_text<'a>(
        ctx: &TransitionContext,
        buttons: &'a [PicButton],
    ) -> Option<&'a str> {
        let top = *ctx.stack.last()?;
        buttons.get(top).map(|b| b.name.as_str())
    }

    /// C: `CMenuPicButton::SetTitleAnim` (`PicButton.cpp:362`).
    /// Порядок важен и сохранён: для `AS_TO_TITLE` кнопка из `temp`
    /// пушится в стек ДО проверок `hPic`/`bEnableTransitions`
    /// (стек растёт даже при раннем выходе). Rect — статический в C:
    /// `{0, buttons_width, 26, 51}` (51, не 52!). Индекс кнопки вне
    /// среза трактуется как NULL-указатель (в C `temp==NULL`).
    pub fn set_title_anim(
        ctx: &mut TransitionContext,
        buttons: &mut [PicButton],
        anim_state: AnimState,
        statics: &MenuStatics,
    ) {
        let button_idx: Option<usize> = match anim_state {
            AnimState::ToTitle => {
                if let Some(t) = ctx.temp {
                    Self::push_pbutton_stack(ctx, t);
                }
                ctx.temp
            }
            AnimState::ToButton => {
                if ctx.depth() == 0 {
                    return;
                }
                ctx.stack.last().copied()
            }
        };

        let idx = match button_idx {
            Some(i) => i,
            None => return,
        };
        let button = match buttons.get_mut(idx) {
            Some(b) => b,
            None => return,
        };
        if button.h_pic == 0 {
            return;
        }
        if !button.enable_transitions {
            return;
        }

        ctx.state = anim_state;

        button.title_lerp_quads[0].x = button.sc_pos.x as f32;
        button.title_lerp_quads[0].y = button.sc_pos.y as f32;
        button.title_lerp_quads[0].lx = button.sc_size.w as f32;
        button.title_lerp_quads[0].ly = button.sc_size.h as f32;

        ctx.initial_time = statics.real_time;
        ctx.current_trans_pic = button.trans_pic;
        ctx.current_trans_rect = WRect {
            left: 0,
            right: statics.buttons_width,
            top: 26,
            bottom: 51,
        };
        ctx.current_lerp_quads = button.title_lerp_quads;
    }

    /// C: `CMenuPicButton::RootChanged` (`PicButton.cpp:407`):
    /// forward — только `AS_TO_TITLE`; назад — `AS_TO_BUTTON`
    /// и следом `PopPButtonStack` (который зовёт `AS_TO_BUTTON`
    /// ещё раз — двойной вызов сохранён).
    pub fn root_changed(
        ctx: &mut TransitionContext,
        buttons: &mut [PicButton],
        statics: &MenuStatics,
        is_forward: bool,
    ) {
        if is_forward {
            Self::set_title_anim(ctx, buttons, AnimState::ToTitle, statics);
        } else {
            Self::set_title_anim(ctx, buttons, AnimState::ToButton, statics);
            Self::pop_pbutton_stack(ctx, buttons, statics);
        }
    }

    /// C: `CMenuPicButton::SetupTitleQuad` (`PicButton.cpp:457`):
    /// целевые квады из title-окна с масштабами `scaleX/scaleY`
    /// (умножение int×float в float-поле квада, без усечения),
    /// плюс синхронизация `s_CurrentLerpQuads[1]`.
    pub fn setup_title_quad(
        &mut self,
        ctx: &mut TransitionContext,
        statics: &MenuStatics,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
    ) {
        self.title_lerp_quads[1].x = x as f32 * statics.scale_x;
        self.title_lerp_quads[1].y = y as f32 * statics.scale_y;
        self.title_lerp_quads[1].lx = w as f32;
        self.title_lerp_quads[1].ly = h as f32;

        ctx.current_lerp_quads[1] = self.title_lerp_quads[1];
    }

    /// C: `CMenuPicButton::SetupTitleQuadForLast` (`PicButton.cpp:433`):
    /// делегирует кнопке на вершине стека; пустой стек/NULL — no-op.
    pub fn setup_title_quad_for_last(
        ctx: &mut TransitionContext,
        buttons: &mut [PicButton],
        statics: &MenuStatics,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
    ) {
        let top = match ctx.stack.last().copied() {
            Some(t) => t,
            None => return,
        };
        if let Some(b) = buttons.get_mut(top) {
            b.setup_title_quad(ctx, statics, x, y, w, h);
        }
    }

    /// C: `CMenuPicButton::SetTransPic` (`PicButton.cpp:467`):
    /// своя `TransPic` и глобальная `s_hCurrentTransPic`.
    pub fn set_trans_pic(&mut self, ctx: &mut TransitionContext, pic: HImage) {
        self.trans_pic = pic;
        ctx.current_trans_pic = self.trans_pic;
    }

    /// C: `CMenuPicButton::SetTransPicForLast` (`PicButton.cpp:445`):
    /// делегирует кнопке на вершине стека; пустой стек/NULL — no-op.
    pub fn set_trans_pic_for_last(
        ctx: &mut TransitionContext,
        buttons: &mut [PicButton],
        pic: HImage,
    ) {
        let top = match ctx.stack.last().copied() {
            Some(t) => t,
            None => return,
        };
        if let Some(b) = buttons.get_mut(top) {
            b.set_trans_pic(ctx, pic);
        }
    }

    /// C: `CMenuPicButton::DrawTitleAnim` (`PicButton.cpp:474`) с
    /// `TA_ALT_MODE2=1` и без `TA_ALT_MODE`: `frac >= 1.0` → сброс
    /// `s_hCurrentTransPic` и `true` (анимация завершена) — проверка
    /// раньше `ANIM_OUT`. `ANIM_OUT` → `false` (кадр ещё нужен).
    /// Нет переходной картинки → `false`. Иначе `PIC_Set(255,255,255)`
    /// и аддитивная отрисовка интерполированного квада целиком;
    /// float→int при передаче в хост — усечение.
    /// Возвращает `false`, пока анимация идёт.
    pub fn draw_title_anim(
        ctx: &mut TransitionContext,
        host: &mut dyn PicButtonHost,
        statics: &MenuStatics,
        window_anim: WindowAnimation,
    ) -> bool {
        let frac = Self::get_title_trans_fraction(ctx, statics);

        if frac >= 1.0 {
            ctx.current_trans_pic = 0;
            return true;
        }

        if window_anim == WindowAnimation::Out {
            return false;
        }

        if ctx.current_trans_pic == 0 {
            return false;
        }

        let c = match ctx.state {
            AnimState::ToTitle => {
                Self::lerp_quad(ctx.current_lerp_quads[0], ctx.current_lerp_quads[1], frac)
            }
            AnimState::ToButton => {
                Self::lerp_quad(ctx.current_lerp_quads[1], ctx.current_lerp_quads[0], frac)
            }
        };

        host.pic_set(ctx.current_trans_pic, 255, 255, 255, 255);
        host.pic_draw_additive(c.x as i32, c.y as i32, c.lx as i32, c.ly as i32);

        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[derive(Default)]
    struct MockHost {
        pic_sets: RefCell<Vec<(HImage, i32, i32, i32, i32)>>,
        draws_rect: RefCell<Vec<(i32, i32, i32, i32, WRect)>>,
        draws_full: RefCell<Vec<(i32, i32, i32, i32)>>,
        sounds: RefCell<Vec<String>>,
        events: RefCell<Vec<MenuEvent>>,
        text_colors: RefCell<Vec<(i32, i32, i32)>>,
        console_strings: RefCell<Vec<(Point, String)>>,
        strings: RefCell<Vec<(HFont, Point, Size, String, u32, i32, u32, u32)>>,
        char_height: i32,
        at_cursor: bool,
        load_result: HImage,
        loaded: RefCell<Vec<String>>,
    }

    impl MockHost {
        fn new() -> Self {
            MockHost {
                char_height: 16,
                load_result: 777,
                ..Default::default()
            }
        }
    }

    impl PicButtonHost for MockHost {
        fn pic_set(&mut self, pic: HImage, r: i32, g: i32, b: i32, a: i32) {
            self.pic_sets.borrow_mut().push((pic, r, g, b, a));
        }
        fn pic_draw_additive_rect(&mut self, x: i32, y: i32, w: i32, h: i32, rect: &WRect) {
            self.draws_rect.borrow_mut().push((x, y, w, h, *rect));
        }
        fn pic_draw_additive(&mut self, x: i32, y: i32, w: i32, h: i32) {
            self.draws_full.borrow_mut().push((x, y, w, h));
        }
        fn pic_load(&mut self, filename: &str) -> HImage {
            self.loaded.borrow_mut().push(filename.to_string());
            self.load_result
        }
        fn play_local_sound(&mut self, name: &str) {
            self.sounds.borrow_mut().push(name.to_string());
        }
        fn draw_set_text_color(&mut self, r: i32, g: i32, b: i32) {
            self.text_colors.borrow_mut().push((r, g, b));
        }
        fn draw_console_string(&mut self, coord: Point, text: &str) {
            self.console_strings
                .borrow_mut()
                .push((coord, text.to_string()));
        }
        fn console_char_height(&self) -> i32 {
            self.char_height
        }
        fn draw_string(
            &mut self,
            font: HFont,
            pos: Point,
            size: Size,
            text: &str,
            color: u32,
            char_h: i32,
            align: u32,
            flags: u32,
        ) {
            self.strings.borrow_mut().push((
                font,
                pos,
                size,
                text.to_string(),
                color,
                char_h,
                align,
                flags,
            ));
        }
        fn parent_item_at_cursor_is_self(&self) -> bool {
            self.at_cursor
        }
        fn on_event(&mut self, ev: MenuEvent) {
            self.events.borrow_mut().push(ev);
        }
    }

    fn statics() -> MenuStatics {
        let mut s = MenuStatics::default();
        s.buttons_width = 512;
        s.buttons_draw_width = 240;
        s.buttons_draw_height = 40;
        s.buttons_pics[EDefaultBtns::PcDone.as_i32() as usize] = 42;
        s
    }

    fn pic_button() -> PicButton {
        let mut b = PicButton::new();
        b.set_sc_pos(10, 20);
        b.set_sc_size(240, 40);
        b.h_pic = 42;
        b
    }

    #[test]
    fn ctor_defaults_match_cpp() {
        let b = PicButton::new();
        assert!(b.enable_transitions);
        assert_eq!(b.focus_animation, FocusAnimation::HighlightIfFocus);
        assert_eq!(b.flags, QMF_DROPSHADOW);
        assert_eq!(b.text_alignment, QM_TOPLEFT);
        assert_eq!(b.size, Size::new(UI_BUTTONS_WIDTH, UI_BUTTONS_HEIGHT));
        assert_eq!(b.h_pic, 0);
        assert_eq!(b.button_id(), 0);
        assert_eq!(b.old_state(), BUTTON_NOFOCUS);
        assert_eq!(b.last_focus_time, -512);
        assert!(!b.pulse);
        assert!(!b.is_roll_over());
        assert_eq!(b.trans_pic(), 0);
        assert_eq!(b.title_lerp_quads(), [Quad::default(), Quad::default()]);
    }

    #[test]
    fn key_predicates_match_utils_h() {
        assert!(is_enter(K_ENTER));
        assert!(is_enter(K_KP_ENTER));
        assert!(is_enter(K_A_BUTTON));
        assert!(!is_enter(27));
        assert!(is_left_mouse(K_MOUSE1));
        assert!(!is_left_mouse(K_ENTER));
    }

    #[test]
    fn key_down_enter_and_mouse_gating() {
        let mut host = MockHost::new();
        let mut b = PicButton::new();

        assert!(b.key_down(&mut host, K_ENTER));
        assert_eq!(*host.events.borrow(), vec![MenuEvent::Pressed]);

        // mouse-only блокирует Enter
        b.flags |= QMF_MOUSEONLY;
        assert!(!b.key_down(&mut host, K_ENTER));
        assert_eq!(host.events.borrow().len(), 1);

        // левая мышь требует mouse-focus
        assert!(!b.key_down(&mut host, K_MOUSE1));
        b.flags |= QMF_HASMOUSEFOCUS;
        assert!(b.key_down(&mut host, K_MOUSE1));

        // прочая клавиша — не handled
        assert!(!b.key_down(&mut host, 65));
    }

    #[test]
    fn key_up_sets_temp_event_before_sound_and_silent_suppresses() {
        let mut host = MockHost::new();
        let b = PicButton::new();
        let mut ctx = TransitionContext::new();

        assert!(b.key_up(&mut host, &mut ctx, 3, K_KP_ENTER));
        assert_eq!(ctx.temp, Some(3));
        assert_eq!(*host.events.borrow(), vec![MenuEvent::Released]);
        assert_eq!(*host.sounds.borrow(), vec![UI_SOUND_LAUNCH.to_string()]);

        // QMF_SILENT: событие и temp остаются, звука нет (BaseItem)
        let mut b2 = PicButton::new();
        b2.flags |= QMF_SILENT;
        let mut host2 = MockHost::new();
        let mut ctx2 = TransitionContext::new();
        assert!(!b2.key_up(&mut host2, &mut ctx2, 0, K_MOUSE1));
        assert!(b2.key_up(&mut host2, &mut ctx2, 0, K_ENTER));
        assert!(host2.sounds.borrow().is_empty());
        assert_eq!(*host2.events.borrow(), vec![MenuEvent::Released]);

        // мышь без фокуса — не срабатывает, temp не трогается
        let mut ctx3 = TransitionContext::new();
        let mut host3 = MockHost::new();
        assert!(!b.key_up(&mut host3, &mut ctx3, 9, K_MOUSE1));
        assert_eq!(ctx3.temp, None);
    }

    #[test]
    fn set_picture_id_bounds_and_sentinel() {
        let s = statics();
        let mut b = PicButton::new();

        b.set_picture_id(&s, -1);
        assert_eq!(b.h_pic(), 0);
        assert_eq!(b.button_id(), 0);

        b.set_picture_id(&s, PC_BUTTONCOUNT as i32 + 1);
        assert_eq!(b.h_pic(), 0);
        assert_eq!(b.button_id(), 0);

        // Сентинел проходит проверку C (строго >): hPic из-за границы
        // массива — порт даёт 0, button_id пишется.
        b.set_picture_id(&s, PC_BUTTONCOUNT as i32);
        assert_eq!(b.h_pic(), 0);
        assert_eq!(b.button_id(), PC_BUTTONCOUNT as i32);

        b.set_picture_id(&s, EDefaultBtns::PcDone.as_i32());
        assert_eq!(b.h_pic(), 42);
        assert_eq!(b.button_id(), EDefaultBtns::PcDone.as_i32());
    }

    #[test]
    fn set_picture_file_loads_without_touching_button_id() {
        let mut host = MockHost::new();
        let mut b = PicButton::new();
        b.set_picture_id(&statics(), EDefaultBtns::PcDone.as_i32());
        b.set_picture_file(&mut host, "gfx/shell/btn_custom");
        assert_eq!(b.h_pic(), 777);
        assert_eq!(b.button_id(), EDefaultBtns::PcDone.as_i32());
        assert_eq!(
            *host.loaded.borrow(),
            vec!["gfx/shell/btn_custom".to_string()]
        );
    }

    #[test]
    fn edefault_btns_roundtrip_and_count() {
        assert_eq!(EDefaultBtns::PcButtonCount.as_i32(), 71);
        assert_eq!(EDefaultBtns::from_i32(0), Some(EDefaultBtns::PcNewGame));
        assert_eq!(
            EDefaultBtns::from_i32(70),
            Some(EDefaultBtns::PcSpectateGames)
        );
        assert_eq!(EDefaultBtns::from_i32(-1), None);
        assert_eq!(EDefaultBtns::from_i32(72), None);
    }

    #[test]
    fn draw_focus_draws_focus_then_nofocus_rects_white_full_alpha() {
        let mut host = MockHost::new();
        let mut b = pic_button();
        b.flags |= QMF_HASKEYBOARDFOCUS;
        let mut s = statics();
        s.real_time = 1000;
        b.last_focus_time = 1000;
        let ctx = TransitionContext::new();

        b.draw(&mut host, &s, &ctx, 0);

        let sets = host.pic_sets.borrow();
        assert_eq!(sets.len(), 2);
        assert_eq!(sets[0], (42, 255, 255, 255, 255));
        assert_eq!(sets[1], (42, 255, 255, 255, 255));
        let draws = host.draws_rect.borrow();
        assert_eq!(draws.len(), 2);
        assert_eq!(
            (draws[0].0, draws[0].1, draws[0].2, draws[0].3),
            (10, 20, 240, 40)
        );
        assert_eq!(
            draws[0].4,
            WRect {
                left: 0,
                right: 512,
                top: 26,
                bottom: 52
            }
        );
        assert_eq!(
            draws[1].4,
            WRect {
                left: 0,
                right: 512,
                top: 0,
                bottom: 26
            }
        );
        // переход NOFOCUS -> FOCUS зафиксировал время фокуса
        assert_eq!(b.focus_start_time(), 1000);
        assert_eq!(b.old_state(), BUTTON_FOCUS);
    }

    #[test]
    fn draw_nofocus_fading_underlay_uses_a_from_last_focus() {
        let mut host = MockHost::new();
        let mut b = pic_button();
        let mut s = statics();
        s.real_time = 1000;
        // a = (512 - 0) >> 1 = 256 > 0 → подложка FOCUS, затем NOFOCUS
        b.last_focus_time = 1000;
        let ctx = TransitionContext::new();

        b.draw(&mut host, &s, &ctx, 0);

        let sets = host.pic_sets.borrow();
        assert_eq!(sets.len(), 2);
        assert_eq!(sets[0].4, 256);
        assert_eq!(sets[1].4, 255);
        let draws = host.draws_rect.borrow();
        assert_eq!(draws.len(), 2);
        assert_eq!(draws[0].4.top, 26); // focus rect первым
        assert_eq!(draws[1].4.top, 0); // nofocus rect
        assert_eq!(b.old_state(), BUTTON_NOFOCUS);
    }

    #[test]
    fn draw_nofocus_no_underlay_when_a_not_positive() {
        let mut host = MockHost::new();
        let mut b = pic_button();
        let mut s = statics();
        s.real_time = 5000;
        b.last_focus_time = 0; // a = (512-5000)>>1 < 0
        let ctx = TransitionContext::new();

        b.draw(&mut host, &s, &ctx, 0);
        assert_eq!(host.pic_sets.borrow().len(), 1);
        assert_eq!(host.draws_rect.borrow().len(), 1);
        assert_eq!(host.draws_rect.borrow()[0].4.top, 0);
    }

    #[test]
    fn draw_pressed_draws_pressed_rect_and_wins_over_focus() {
        let mut host = MockHost::new();
        let mut b = pic_button();
        b.flags |= QMF_HASMOUSEFOCUS | QMF_HASKEYBOARDFOCUS;
        b.pressed = true;
        let mut s = statics();
        s.real_time = 700;
        b.last_focus_time = 700;
        let ctx = TransitionContext::new();

        b.draw(&mut host, &s, &ctx, 0);
        assert_eq!(host.draws_rect.borrow().len(), 1);
        assert_eq!(
            host.draws_rect.borrow()[0].4,
            WRect {
                left: 0,
                right: 512,
                top: 52,
                bottom: 78
            }
        );
        assert_eq!(b.old_state(), BUTTON_PRESSED);
        assert_eq!(b.focus_start_time(), 700);
    }

    #[test]
    fn draw_pulse_alpha_at_time_zero_is_half() {
        let mut host = MockHost::new();
        let mut b = pic_button();
        b.pulse = true;
        let mut s = statics();
        s.real_time = 0;
        b.last_focus_time = 0; // a=256 → подложка тоже будет, отрезаем по последним вызовам
        let ctx = TransitionContext::new();

        b.draw(&mut host, &s, &ctx, 0);
        let sets = host.pic_sets.borrow();
        // Порядок: подложка (a=256), пульс (sin 0 → 127), затем второй
        // PIC_DrawAdditive без повторного PIC_Set (как в C).
        assert_eq!(sets.len(), 2);
        assert_eq!(sets[1], (42, 255, 255, 255, 127));
        let draws = host.draws_rect.borrow();
        assert_eq!(draws.len(), 3);
        assert_eq!(draws[1].4.top, 26);
        assert_eq!(draws[2].4.top, 0);
    }

    #[test]
    fn draw_grayed_pic_uses_dk_grey() {
        let mut host = MockHost::new();
        let mut b = pic_button();
        b.flags |= QMF_GRAYED;
        let mut s = statics();
        s.real_time = 0;
        b.last_focus_time = -100000; // a<0: без подложки, только основной rect
        let ctx = TransitionContext::new();

        b.draw(&mut host, &s, &ctx, 0);
        // 0x80404040 → r=g=b=64
        assert_eq!(host.pic_sets.borrow()[0], (42, 64, 64, 64, 255));
    }

    #[test]
    fn draw_stack_top_returns_early_after_status_text() {
        let mut host = MockHost::new();
        let mut b = pic_button();
        b.status_text = Some("hint".to_string());
        b.flags |= QMF_NOTIFY;
        let mut s = statics();
        s.real_time = 1000;
        s.scale_x = 2.0;
        let mut ctx = TransitionContext::new();
        ctx.stack.push(0);

        b.draw(&mut host, &s, &ctx, 0);

        // статус-текст отрисован: x = 10 + 290*2.0 = 590, y = 20 + 20 - 8 = 32
        assert_eq!(
            *host.console_strings.borrow(),
            vec![(Point::new(590, 32), "hint".to_string())]
        );
        assert_eq!(*host.text_colors.borrow(), vec![(127, 127, 127)]);
        // картинка не отрисована, iOldState не обновлён (return в C)
        assert!(host.draws_rect.borrow().is_empty());
        assert_eq!(b.old_state(), BUTTON_NOFOCUS);
    }

    #[test]
    fn draw_status_text_requires_notify_flag() {
        let mut host = MockHost::new();
        let mut b = pic_button();
        b.status_text = Some("hint".to_string());
        let s = statics();
        let ctx = TransitionContext::new();
        b.draw(&mut host, &s, &ctx, 0);
        assert!(host.console_strings.borrow().is_empty());
        assert!(host.text_colors.borrow().is_empty());
    }

    fn text_button() -> PicButton {
        let mut b = PicButton::new();
        b.flags = QMF_DROPSHADOW;
        b.h_pic = 0;
        b.name = "Play".to_string();
        b.color_base = 0xFF10_2030;
        b.color_focus = 0xFFFF_FF00;
        b.font = 5;
        b.sc_char_size = 12;
        b.set_sc_pos(1, 2);
        b.set_sc_size(100, 20);
        b
    }

    #[test]
    fn draw_text_grayed_early_return_keeps_old_state() {
        let mut host = MockHost::new();
        let mut b = text_button();
        b.flags |= QMF_GRAYED | QMF_HASMOUSEFOCUS;
        let mut s = statics();
        s.real_time = 100;
        let ctx = TransitionContext::new();

        b.draw(&mut host, &s, &ctx, 0);
        let strings = host.strings.borrow();
        assert_eq!(strings.len(), 1);
        assert_eq!(strings[0].3, "Play");
        assert_eq!(strings[0].4, UI_COLOR_DK_GREY_DEFAULT);
        // ETF_SHADOW (DROPSHADOW) | NOSIZELIMIT | FORCECOL
        assert_eq!(strings[0].7, ETF_SHADOW | ETF_NOSIZELIMIT | ETF_FORCECOL);
        assert_eq!(b.old_state(), BUTTON_NOFOCUS);
    }

    #[test]
    fn draw_text_no_cursor_draws_base_color_and_returns() {
        let mut host = MockHost::new(); // at_cursor = false по умолчанию
        let mut b = text_button();
        let s = statics();
        let ctx = TransitionContext::new();

        b.draw(&mut host, &s, &ctx, 0);
        let strings = host.strings.borrow();
        assert_eq!(strings.len(), 1);
        assert_eq!(strings[0].4, b.color_base);
        assert_eq!(b.old_state(), BUTTON_NOFOCUS);
    }

    #[test]
    fn draw_text_highlight_at_cursor_uses_focus_color() {
        let mut host = MockHost::new();
        host.at_cursor = true;
        let mut b = text_button();
        b.flags |= QMF_HASMOUSEFOCUS;
        let s = statics();
        let ctx = TransitionContext::new();

        b.draw(&mut host, &s, &ctx, 0);
        let strings = host.strings.borrow();
        assert_eq!(strings.len(), 1);
        assert_eq!(strings[0].4, b.color_focus);
        assert_eq!(strings[0].0, 5);
        assert_eq!(strings[0].5, 12);
        assert_eq!(b.old_state(), BUTTON_FOCUS);
    }

    #[test]
    fn draw_text_pulse_interpolates_color() {
        let mut host = MockHost::new();
        host.at_cursor = true;
        let mut b = text_button();
        b.focus_animation = FocusAnimation::PulseIfFocus;
        let mut s = statics();
        s.real_time = 0; // pulsar = 0.5
        let ctx = TransitionContext::new();

        b.draw(&mut host, &s, &ctx, 0);
        let strings = host.strings.borrow();
        assert_eq!(strings.len(), 1);
        // interp(0xFF102030, 0xFFFFFF00, 0.5):
        // r=(16+255)/2=135, g=(32+255)/2=143, b=(48+0)/2=24, a=255
        assert_eq!(strings[0].4, 0xFF87_8F18);
    }

    #[test]
    fn draw_text_no_focus_animation_draws_nothing_but_updates_state() {
        let mut host = MockHost::new();
        host.at_cursor = true;
        let mut b = text_button();
        b.focus_animation = FocusAnimation::NoFocusAnimation;
        b.flags |= QMF_HASMOUSEFOCUS;
        let s = statics();
        let ctx = TransitionContext::new();

        b.draw(&mut host, &s, &ctx, 0);
        assert!(host.strings.borrow().is_empty());
        assert_eq!(b.old_state(), BUTTON_FOCUS);
    }

    // ---- transition stack / animation ----

    fn transition_button(name: &str, x: i32, y: i32) -> PicButton {
        let mut b = PicButton::new();
        b.name = name.to_string();
        b.set_sc_pos(x, y);
        b.set_sc_size(240, 40);
        b.h_pic = 42;
        b
    }

    #[test]
    fn stack_push_dedupes_top_clear_and_last_text() {
        let mut ctx = TransitionContext::new();
        PicButton::push_pbutton_stack(&mut ctx, 1);
        PicButton::push_pbutton_stack(&mut ctx, 1); // дубль верха — игнор
        PicButton::push_pbutton_stack(&mut ctx, 2);
        assert_eq!(ctx.depth(), 2);
        assert!(ctx.top_is(2));

        let buttons = vec![
            transition_button("A", 0, 0),
            transition_button("B", 0, 0),
            transition_button("C", 0, 0),
        ];
        assert_eq!(PicButton::get_last_button_text(&ctx, &buttons), Some("C"));

        PicButton::clear_button_stack(&mut ctx);
        assert_eq!(ctx.depth(), 0);
        assert_eq!(PicButton::get_last_button_text(&ctx, &buttons), None);
    }

    #[test]
    fn stack_push_overflow_is_noop_not_panic() {
        let mut ctx = TransitionContext::new();
        for i in 0..UI_MAX_MENUDEPTH {
            PicButton::push_pbutton_stack(&mut ctx, i);
        }
        assert_eq!(ctx.depth(), UI_MAX_MENUDEPTH);
        PicButton::push_pbutton_stack(&mut ctx, 999);
        assert_eq!(ctx.depth(), UI_MAX_MENUDEPTH);
    }

    #[test]
    fn title_trans_fraction_clamps_only_above() {
        let mut ctx = TransitionContext::new();
        ctx.initial_time = 1000;
        let mut s = statics();
        s.real_time = 1100;
        assert_eq!(PicButton::get_title_trans_fraction(&ctx, &s), 0.5);
        s.real_time = 5000;
        assert_eq!(PicButton::get_title_trans_fraction(&ctx, &s), 1.0);
        s.real_time = 900; // назад во времени — C не клампит снизу
        assert_eq!(PicButton::get_title_trans_fraction(&ctx, &s), -0.5);
    }

    #[test]
    fn set_title_anim_to_title_pushes_temp_before_pic_check() {
        let mut s = statics();
        s.real_time = 1234;
        let mut buttons = vec![transition_button("A", 10, 20)];
        buttons[0].h_pic = 0; // ранний выход ПОСЛЕ пуша в C
        let mut ctx = TransitionContext::new();
        ctx.temp = Some(0);

        PicButton::set_title_anim(&mut ctx, &mut buttons, AnimState::ToTitle, &s);
        assert_eq!(ctx.depth(), 1);
        assert!(ctx.top_is(0));
        // transition не стартовал
        assert_eq!(ctx.state, AnimState::ToTitle); // и так был дефолт
        assert_eq!(ctx.initial_time, 0);
    }

    #[test]
    fn set_title_anim_to_title_disabled_transitions_still_pushes() {
        let mut s = statics();
        s.real_time = 55;
        let mut buttons = vec![transition_button("A", 10, 20)];
        buttons[0].enable_transitions = false;
        let mut ctx = TransitionContext::new();
        ctx.temp = Some(0);

        PicButton::set_title_anim(&mut ctx, &mut buttons, AnimState::ToTitle, &s);
        assert_eq!(ctx.depth(), 1);
        assert_eq!(ctx.initial_time, 0);
    }

    #[test]
    fn set_title_anim_to_title_happy_path_copies_quads_and_rect() {
        let mut s = statics();
        s.real_time = 777;
        s.buttons_width = 640;
        let mut buttons = vec![transition_button("A", 10, 20)];
        buttons[0].trans_pic = 99;
        let mut ctx = TransitionContext::new();
        ctx.temp = Some(0);

        PicButton::set_title_anim(&mut ctx, &mut buttons, AnimState::ToTitle, &s);

        assert_eq!(ctx.state, AnimState::ToTitle);
        assert_eq!(ctx.initial_time, 777);
        assert_eq!(ctx.current_trans_pic, 99);
        // статический rect в C: {0, buttons_width, 26, 51}
        assert_eq!(
            ctx.current_trans_rect,
            WRect {
                left: 0,
                right: 640,
                top: 26,
                bottom: 51
            }
        );
        assert_eq!(
            ctx.current_lerp_quads[0],
            Quad {
                x: 10.0,
                y: 20.0,
                lx: 240.0,
                ly: 40.0
            }
        );
        assert_eq!(buttons[0].title_lerp_quads()[0].lx, 240.0);
    }

    #[test]
    fn set_title_anim_to_button_empty_stack_is_noop() {
        let s = statics();
        let mut buttons = vec![transition_button("A", 0, 0)];
        let mut ctx = TransitionContext::new();
        PicButton::set_title_anim(&mut ctx, &mut buttons, AnimState::ToButton, &s);
        assert_eq!(ctx.depth(), 0);
        assert_eq!(ctx.initial_time, 0);
    }

    #[test]
    fn set_title_anim_null_temp_is_noop() {
        let s = statics();
        let mut buttons = vec![transition_button("A", 0, 0)];
        let mut ctx = TransitionContext::new();
        PicButton::set_title_anim(&mut ctx, &mut buttons, AnimState::ToTitle, &s);
        assert_eq!(ctx.depth(), 0);
        assert_eq!(ctx.initial_time, 0);
    }

    #[test]
    fn root_changed_backward_double_set_and_pop() {
        let mut s = statics();
        s.real_time = 300;
        let mut buttons = vec![transition_button("A", 10, 20)];
        buttons[0].trans_pic = 7;
        let mut ctx = TransitionContext::new();
        ctx.stack.push(0);
        ctx.state = AnimState::ToTitle;

        PicButton::root_changed(&mut ctx, &mut buttons, &s, false);

        // SetTitleAnim(TO_BUTTON) из RootChanged и из Pop — оба до pop;
        // стек пуст, анимация нацелена обратно на кнопку.
        assert_eq!(ctx.depth(), 0);
        assert_eq!(ctx.state, AnimState::ToButton);
        assert_eq!(ctx.initial_time, 300);
        assert_eq!(ctx.current_trans_pic, 7);
    }

    #[test]
    fn root_changed_forward_only_sets_title_anim() {
        let mut s = statics();
        s.real_time = 300;
        let mut buttons = vec![transition_button("A", 10, 20)];
        let mut ctx = TransitionContext::new();
        ctx.temp = Some(0);

        PicButton::root_changed(&mut ctx, &mut buttons, &s, true);
        assert_eq!(ctx.depth(), 1);
        assert_eq!(ctx.state, AnimState::ToTitle);
    }

    #[test]
    fn pop_empty_stack_is_noop() {
        let s = statics();
        let mut buttons = vec![transition_button("A", 0, 0)];
        let mut ctx = TransitionContext::new();
        PicButton::pop_pbutton_stack(&mut ctx, &mut buttons, &s);
        assert_eq!(ctx.depth(), 0);
        assert_eq!(ctx.initial_time, 0);
    }

    #[test]
    fn setup_title_quad_scales_and_syncs_current() {
        let mut s = statics();
        s.scale_x = 2.0;
        s.scale_y = 0.5;
        let mut b = transition_button("A", 0, 0);
        let mut ctx = TransitionContext::new();

        b.setup_title_quad(&mut ctx, &s, 100, 200, 50, 60);
        assert_eq!(
            b.title_lerp_quads()[1],
            Quad {
                x: 200.0,
                y: 100.0,
                lx: 50.0,
                ly: 60.0
            }
        );
        assert_eq!(ctx.current_lerp_quads[1], b.title_lerp_quads()[1]);
    }

    #[test]
    fn setup_title_quad_for_last_and_trans_pic_for_last() {
        let mut s = statics();
        s.scale_x = 3.0;
        let mut buttons = vec![transition_button("A", 0, 0), transition_button("B", 0, 0)];
        let mut ctx = TransitionContext::new();

        // пустой стек — no-op без паник
        PicButton::setup_title_quad_for_last(&mut ctx, &mut buttons, &s, 1, 2, 3, 4);
        PicButton::set_trans_pic_for_last(&mut ctx, &mut buttons, 5);
        assert_eq!(buttons[1].trans_pic(), 0);

        ctx.stack.push(1);
        PicButton::setup_title_quad_for_last(&mut ctx, &mut buttons, &s, 10, 0, 7, 8);
        assert_eq!(buttons[1].title_lerp_quads()[1].x, 30.0);
        assert_eq!(buttons[0].title_lerp_quads()[1].x, 0.0);

        PicButton::set_trans_pic_for_last(&mut ctx, &mut buttons, 123);
        assert_eq!(buttons[1].trans_pic(), 123);
        assert_eq!(ctx.current_trans_pic, 123);
    }

    #[test]
    fn set_trans_pic_instance_syncs_global() {
        let mut b = transition_button("A", 0, 0);
        let mut ctx = TransitionContext::new();
        b.set_trans_pic(&mut ctx, 44);
        assert_eq!(b.trans_pic(), 44);
        assert_eq!(ctx.current_trans_pic, 44);
    }

    #[test]
    fn lerp_quad_interpolates_all_fields() {
        let a = Quad {
            x: 0.0,
            y: 10.0,
            lx: 100.0,
            ly: 20.0,
        };
        let b = Quad {
            x: 10.0,
            y: 30.0,
            lx: 200.0,
            ly: 60.0,
        };
        assert_eq!(
            PicButton::lerp_quad(a, b, 0.25),
            Quad {
                x: 2.5,
                y: 15.0,
                lx: 125.0,
                ly: 30.0
            }
        );
        assert_eq!(PicButton::lerp_quad(a, b, 0.0), a);
        assert_eq!(PicButton::lerp_quad(a, b, 1.0), b);
    }

    fn anim_ctx(state: AnimState) -> TransitionContext {
        let mut ctx = TransitionContext::new();
        ctx.state = state;
        ctx.initial_time = 0;
        ctx.current_trans_pic = 99;
        ctx.current_lerp_quads = [
            Quad {
                x: 0.0,
                y: 0.0,
                lx: 100.0,
                ly: 40.0,
            },
            Quad {
                x: 100.0,
                y: 50.0,
                lx: 200.0,
                ly: 80.0,
            },
        ];
        ctx
    }

    #[test]
    fn draw_title_anim_done_clears_pic_and_returns_true() {
        let mut host = MockHost::new();
        let mut ctx = anim_ctx(AnimState::ToTitle);
        let mut s = statics();
        s.real_time = 200; // frac = 1.0
        assert!(PicButton::draw_title_anim(
            &mut ctx,
            &mut host,
            &s,
            WindowAnimation::No
        ));
        assert_eq!(ctx.current_trans_pic, 0);
        assert!(host.draws_full.borrow().is_empty());
    }

    #[test]
    fn draw_title_anim_out_returns_false_without_drawing() {
        let mut host = MockHost::new();
        let mut ctx = anim_ctx(AnimState::ToTitle);
        let mut s = statics();
        s.real_time = 50; // frac = 0.25 < 1
        assert!(!PicButton::draw_title_anim(
            &mut ctx,
            &mut host,
            &s,
            WindowAnimation::Out
        ));
        assert!(host.draws_full.borrow().is_empty());
        // картинка не сброшена — кадр ещё попросят
        assert_eq!(ctx.current_trans_pic, 99);
    }

    #[test]
    fn draw_title_anim_no_pic_waits() {
        let mut host = MockHost::new();
        let mut ctx = anim_ctx(AnimState::ToTitle);
        ctx.current_trans_pic = 0;
        let mut s = statics();
        s.real_time = 50;
        assert!(!PicButton::draw_title_anim(
            &mut ctx,
            &mut host,
            &s,
            WindowAnimation::No
        ));
        assert!(host.draws_full.borrow().is_empty());
    }

    #[test]
    fn draw_title_anim_to_title_lerps_forward_full_pic() {
        let mut host = MockHost::new();
        let mut ctx = anim_ctx(AnimState::ToTitle);
        let mut s = statics();
        s.real_time = 100; // frac = 0.5
        assert!(!PicButton::draw_title_anim(
            &mut ctx,
            &mut host,
            &s,
            WindowAnimation::No
        ));
        assert_eq!(host.pic_sets.borrow()[0], (99, 255, 255, 255, 255));
        // lerp([0,0,100,40] → [100,50,200,80], 0.5) = (50,25,150,60)
        assert_eq!(*host.draws_full.borrow(), vec![(50, 25, 150, 60)]);
        assert!(host.draws_rect.borrow().is_empty());
    }

    #[test]
    fn draw_title_anim_to_button_lerps_reverse() {
        let mut host = MockHost::new();
        let mut ctx = anim_ctx(AnimState::ToButton);
        let mut s = statics();
        s.real_time = 50; // frac = 0.25 → ближе к title-кваду
        assert!(!PicButton::draw_title_anim(
            &mut ctx,
            &mut host,
            &s,
            WindowAnimation::In
        ));
        // lerp([100,50,200,80] → [0,0,100,40], 0.25) = (75,37,175,70) truncate y
        assert_eq!(*host.draws_full.borrow(), vec![(75, 37, 175, 70)]);
    }

    #[test]
    fn interp_color_endpoints_and_unpack() {
        assert_eq!(interp_color(0xFF10_2030, 0xFFFF_FF00, 0.0), 0xFF10_2030);
        assert_eq!(interp_color(0xFF10_2030, 0xFFFF_FF00, 1.0), 0xFFFF_FF00);
        assert_eq!(unpack_rgb(0x8040_4040), (64, 64, 64));
        assert_eq!(unpack_rgb(0xFF7F_7F7F), (127, 127, 127));
    }
}
