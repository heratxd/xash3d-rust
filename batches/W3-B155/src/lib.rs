//! Порт `xash3d/mainui/controls/Framework.cpp` (161 строка) +
//! `Framework.h` (57 строк) — `CMenuFramework`, базовое полноэкранное
//! корневое окно меню в WON-стиле.
//!
//! Оригинал целиком:
//! - ctor: `memset(m_apBtns, 0)`, `m_iBtnsNum = 0` (cpp 18-22);
//! - dtor: для каждой кнопки `RemoveItem(*btn); delete btn; btn = NULL` (24-32);
//! - `Show`: `CMenuPicButton::RootChanged(true)`, затем `BaseClass::Show()` (34-38);
//! - `Draw`: `BaseClass::Draw()`, затем статиками `statusFadeTime`/`lastItem`
//!   отслеживается смена `ItemAtCursor()`: новому item ставится
//!   `m_iLastFocusTime = uiStatic.realTime`, `statusFadeTime = realTime`;
//!   если у item есть `szStatusText` — рисуется по центру внизу экрана
//!   (`y = yOffset + 720*scaleY`) цветом `uiColorHelp` с alpha
//!   `bound(0, ((realTime-statusFadeTime)-100)*0.01f, 1)`, иначе
//!   `statusFadeTime = realTime` (40-75);
//! - `Hide`: `BaseClass::Hide()`, и если текущий в стеке — root,
//!   `CMenuPicButton::RootChanged(false)` (77-85);
//! - `Init`: сначала `BaseClass::Init()`, потом
//!   `pos = (xOffset, yOffset)`, `size = (width, 768)` (87-94);
//! - `VidInit`: наоборот — сначала pos/size, потом `BaseClass::VidInit()` (96-103);
//! - обе перегрузки `AddButton`: при `m_iBtnsNum >= MAX_FRAMEWORK_PICBUTTONS`
//!   `Host_Error("Too many pic buttons in framework!")` и `return NULL`;
//!   иначе `new CMenuPicButton`, `SetNameAndStatus`, `SetPicture`,
//!   `iFlags |= iFlags`, `onReleased = ...`, `SetCoord(72, 230 + n*50)`,
//!   `AddItem(btn)`, `m_apBtns[m_iBtnsNum++] = btn` (105-147);
//! - `DrawAnimation`: `b = CMenuBaseWindow::DrawAnimation()`; без
//!   `CS16CLIENT`, если `IsRoot()`, `b = CMenuPicButton::DrawTitleAnim(eTransitionType)`
//!   (150-160). `IsRoot()` всегда `true` (h 40).
//!
//! Движковые/базовые зависимости вынесены в локальные трейты
//! ([`BaseWindowOps`], [`PicButtonStatics`], [`EngineDraw`],
//! [`HostErrorSink`]) и минимальные типы с пометкой `dedup` — при
//! сборке всего mainui они схлопнутся с настоящими
//! `CMenuBaseWindow`/`CMenuPicButton`/`EngFuncs`/`uiStatic_t`.
//! Наследование C++ заменено композицией: `MenuFramework` владеет
//! `banner`, списком items и массивом кнопок; кнопки живут в общем
//! списке items (как `m_pItems` в `CMenuItemsHolder`), а `m_apBtns` —
//! индексы в него. Функция-статики `Draw` сохранены как
//! `thread_local!` (семантика «общие на все экземпляры»).

use std::cell::Cell;
use std::ops::{Deref, DerefMut};
use std::sync::atomic::{AtomicU64, Ordering};

// ---------------------------------------------------------------------
// Константы оригинала
// ---------------------------------------------------------------------

/// `MAX_FRAMEWORK_PICBUTTONS` (Framework.h:22).
pub const MAX_FRAMEWORK_PICBUTTONS: usize = 16;
/// Дефолтное имя ctor `CMenuFramework(const char *name = "Unnamed Framework")` (h:32).
pub const DEFAULT_FRAMEWORK_NAME: &str = "Unnamed Framework";
/// Высота корневого окна в `Init`/`VidInit`: `size.h = 768` (cpp 93, 101).
pub const FRAMEWORK_HEIGHT: i32 = 768;
/// X кнопок: `SetCoord(72, ...)` (cpp 119, 141).
pub const BUTTON_X: i32 = 72;
/// Y первой кнопки: `230 + m_iBtnsNum * 50` (cpp 119, 141).
pub const BUTTON_Y_BASE: i32 = 230;
/// Шаг Y кнопок (cpp 119, 141).
pub const BUTTON_Y_STEP: i32 = 50;
/// Сообщение `Host_Error` при переполнении (cpp 109, 131).
pub const TOO_MANY_PIC_BUTTONS_ERROR: &str = "Too many pic buttons in framework!";
/// Ветка `#ifndef CS16CLIENT` в `DrawAnimation` (cpp 154): порт собирается
/// без `CS16CLIENT`, т.е. title-анимация активна.
pub const CS16CLIENT: bool = false;
/// Логика статус-текста: задержка 100 мс и скорость 0.01 (cpp 63).
pub const STATUS_FADE_DELAY_MS: i32 = 100;
pub const STATUS_FADE_RATE: f32 = 0.01;
/// Y статус-текста: `uiStatic.yOffset + 720 * uiStatic.scaleY` (cpp 72).
pub const STATUS_TEXT_Y: i32 = 720;

/// Флаги `QMF_*` (Primitive.h:54-69) — dedup.
pub const QMF_INACTIVE: u32 = 1 << 2;
pub const QMF_DROPSHADOW: u32 = 1 << 4;
pub const QMF_HASMOUSEFOCUS: u32 = 1 << 6;
pub const QMF_HIDDENBYPARENT: u32 = 1 << 30;
pub const QMF_HIDDEN: u32 = 1 << 31;

/// Дефолт `uiColorHelp = 0xFF7F7F7F` (BaseMenu.cpp:68) — dedup.
pub const UI_COLOR_HELP_DEFAULT: u32 = 0xFF7F7F7F;
/// Баннер: `UI_BANNER_POSX/POSY/WIDTH/HEIGHT` (Bitmap.h:59-62) — dedup.
pub const UI_BANNER_POSX: i32 = 72;
pub const UI_BANNER_POSY: i32 = 72;
pub const UI_BANNER_WIDTH: i32 = 736;
pub const UI_BANNER_HEIGHT: i32 = 128;
/// Рендер-режим баннера `QM_DRAWADDITIVE` (Bitmap.h:74, Primitive.h:106) — dedup.
pub const QM_DRAWADDITIVE: u32 = 3;
/// Размеры pic-кнопки из её ctor: `SetSize(UI_BUTTONS_WIDTH, UI_BUTTONS_HEIGHT)`
/// (PicButton.cpp:47, BaseMenu.h:43-44) — dedup.
pub const UI_BUTTONS_WIDTH: i32 = 240;
pub const UI_BUTTONS_HEIGHT: i32 = 40;
/// `PC_BUTTONCOUNT` — число стандартных кнопок `btns_main.bmp`
/// (BtnsBMPTable.h:92; варианты 0..=70, итого 71) — dedup.
pub const PC_BUTTONCOUNT: i32 = 71;

// ---------------------------------------------------------------------
// Минимальные типы (dedup: Primitive.h / BaseMenu.h / BaseWindow.h /
// BtnsBMPTable.h). При интеграции заменить общими.
// ---------------------------------------------------------------------

/// dedup wave2: `Point`/`Size` — канон `xtypes` (Primitive.h). Локальный
/// `impl new` удалён: канонический `new` тождествен по сигнатуре (const fn).
pub use xtypes::{Point, Size};

/// dedup: `CMenuBaseWindow::EAnimation` (BaseWindow.h:42-47).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum EAnimation {
    #[default]
    AnimNo = 0,
    AnimOut = 1,
    AnimIn = 2,
}

/// dedup: срез `uiStatic_t` + `uiColorHelp` + `ScreenWidth`, нужных
/// этому файлу (BaseMenu.h:74-128, 147). Снапшот на вызов метода —
/// в оригинале это глобалы движка.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UiStaticSnapshot {
    pub real_time: i32,
    pub x_offset: i32,
    pub y_offset: i32,
    pub width: i32,
    pub scale_y: f32,
    pub screen_width: i32,
    pub ui_color_help: u32,
}
impl Default for UiStaticSnapshot {
    fn default() -> Self {
        Self {
            real_time: 0,
            x_offset: 0,
            y_offset: 0,
            width: 0,
            scale_y: 1.0,
            screen_width: 0,
            ui_color_help: UI_COLOR_HELP_DEFAULT,
        }
    }
}

/// dedup: `enum EDefaultBtns` (BtnsBMPTable.h:19-93), без финального
/// `PC_BUTTONCOUNT` (= [`PC_BUTTONCOUNT`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum EDefaultBtns {
    NewGame = 0,
    ResumeGame = 1,
    HazardCourse = 2,
    Config = 3,
    LoadGame = 4,
    SaveLoadGame = 5,
    ViewReadme = 6,
    Quit = 7,
    Multiplayer = 8,
    Easy = 9,
    Medium = 10,
    Difficult = 11,
    SaveGame = 12,
    LoadGame2 = 13,
    Cancel = 14,
    GameOptions = 15,
    Video = 16,
    Audio = 17,
    Controls = 18,
    Done = 19,
    Quickstart = 20,
    UseDefaults = 21,
    Ok = 22,
    VidOpt = 23,
    VidModes = 24,
    AdvControls = 25,
    OrderHl = 26,
    Delete = 27,
    InetGame = 28,
    ChatRooms = 29,
    LanGame = 30,
    Customize = 31,
    Skip = 32,
    Exit = 33,
    Connect = 34,
    Refresh = 35,
    Filter = 36,
    Filter2 = 37,
    Create = 38,
    CreateGame = 39,
    ChatRooms2 = 40,
    ListRooms = 41,
    Search = 42,
    Servers = 43,
    Join = 44,
    Find = 45,
    CreateRoom = 46,
    JoinGame = 47,
    SearchGames = 48,
    FindGame = 49,
    StartGame = 50,
    ViewGameInfo = 51,
    Update = 52,
    AddServer = 53,
    Disconnect = 54,
    Console = 55,
    ContentControl = 56,
    Update2 = 57,
    VisitWon = 58,
    Previews = 59,
    AdvOpt = 60,
    Info3dSite = 61,
    CustomGame = 62,
    Activate = 63,
    Install = 64,
    VisitWebSite = 65,
    RefreshList = 66,
    Deactivate = 67,
    AdvOpt2 = 68,
    SpectateGame = 69,
    SpectateGames = 70,
}
impl EDefaultBtns {
    pub fn as_i32(self) -> i32 {
        self as i32
    }
    pub fn from_i32(v: i32) -> Option<Self> {
        const ALL: &[EDefaultBtns] = &[
            EDefaultBtns::NewGame,
            EDefaultBtns::ResumeGame,
            EDefaultBtns::HazardCourse,
            EDefaultBtns::Config,
            EDefaultBtns::LoadGame,
            EDefaultBtns::SaveLoadGame,
            EDefaultBtns::ViewReadme,
            EDefaultBtns::Quit,
            EDefaultBtns::Multiplayer,
            EDefaultBtns::Easy,
            EDefaultBtns::Medium,
            EDefaultBtns::Difficult,
            EDefaultBtns::SaveGame,
            EDefaultBtns::LoadGame2,
            EDefaultBtns::Cancel,
            EDefaultBtns::GameOptions,
            EDefaultBtns::Video,
            EDefaultBtns::Audio,
            EDefaultBtns::Controls,
            EDefaultBtns::Done,
            EDefaultBtns::Quickstart,
            EDefaultBtns::UseDefaults,
            EDefaultBtns::Ok,
            EDefaultBtns::VidOpt,
            EDefaultBtns::VidModes,
            EDefaultBtns::AdvControls,
            EDefaultBtns::OrderHl,
            EDefaultBtns::Delete,
            EDefaultBtns::InetGame,
            EDefaultBtns::ChatRooms,
            EDefaultBtns::LanGame,
            EDefaultBtns::Customize,
            EDefaultBtns::Skip,
            EDefaultBtns::Exit,
            EDefaultBtns::Connect,
            EDefaultBtns::Refresh,
            EDefaultBtns::Filter,
            EDefaultBtns::Filter2,
            EDefaultBtns::Create,
            EDefaultBtns::CreateGame,
            EDefaultBtns::ChatRooms2,
            EDefaultBtns::ListRooms,
            EDefaultBtns::Search,
            EDefaultBtns::Servers,
            EDefaultBtns::Join,
            EDefaultBtns::Find,
            EDefaultBtns::CreateRoom,
            EDefaultBtns::JoinGame,
            EDefaultBtns::SearchGames,
            EDefaultBtns::FindGame,
            EDefaultBtns::StartGame,
            EDefaultBtns::ViewGameInfo,
            EDefaultBtns::Update,
            EDefaultBtns::AddServer,
            EDefaultBtns::Disconnect,
            EDefaultBtns::Console,
            EDefaultBtns::ContentControl,
            EDefaultBtns::Update2,
            EDefaultBtns::VisitWon,
            EDefaultBtns::Previews,
            EDefaultBtns::AdvOpt,
            EDefaultBtns::Info3dSite,
            EDefaultBtns::CustomGame,
            EDefaultBtns::Activate,
            EDefaultBtns::Install,
            EDefaultBtns::VisitWebSite,
            EDefaultBtns::RefreshList,
            EDefaultBtns::Deactivate,
            EDefaultBtns::AdvOpt2,
            EDefaultBtns::SpectateGame,
            EDefaultBtns::SpectateGames,
        ];
        ALL.iter().copied().find(|b| *b as i32 == v)
    }
}

/// Макрос `bound(min, num, max)` (Primitive.h:29) для `f32` — dedup.
pub fn bound_f32(min: f32, num: f32, max: f32) -> f32 {
    if num >= min {
        if num < max {
            num
        } else {
            max
        }
    } else {
        min
    }
}

/// `UnpackRGB(r, g, b, ulRGB)` (Utils.h:89-94) — dedup.
pub fn unpack_rgb(ul_rgb: u32) -> (i32, i32, i32) {
    let r = ((ul_rgb & 0xFF0000) >> 16) as i32;
    let g = ((ul_rgb & 0xFF00) >> 8) as i32;
    let b = (ul_rgb & 0xFF) as i32;
    (r, g, b)
}

// ---------------------------------------------------------------------
// Трейты движковых зависимостей (dedup).
// ---------------------------------------------------------------------

/// dedup: `CMenuBaseWindow`/`CMenuItemsHolder` как базовый класс
/// `CMenuFramework` (BaseWindow.h:24-58, ItemsHolder.h:22-75).
/// Конкретный [`DefaultBaseWindowOps`] ниже — заглушка со счётчиками.
pub trait BaseWindowOps {
    fn base_show(&mut self);
    fn base_hide(&mut self);
    fn base_draw(&mut self);
    fn base_init(&mut self);
    fn base_vid_init(&mut self);
    /// `CMenuBaseWindow::DrawAnimation()` (BaseWindow.h:54).
    fn base_draw_animation(&mut self) -> bool;
    /// `m_pStack->Current() && m_pStack->Current()->IsRoot()` (cpp 81):
    /// есть текущий в стеке и он root.
    fn stack_current_is_root(&self) -> bool;
}

/// dedup: статики `CMenuPicButton` (PicButton.h:49, 59).
pub trait PicButtonStatics {
    fn root_changed(&mut self, is_forward: bool);
    fn draw_title_anim(&mut self, anim: EAnimation) -> bool;
}

/// dedup: `EngFuncs::ConsoleStringLen/DrawSetTextColor/DrawConsoleString`
/// (используются только в `Framework::Draw`, cpp 66-72).
pub trait EngineDraw {
    fn console_string_len(&self, text: &str) -> i32;
    fn draw_set_text_color(&self, r: i32, g: i32, b: i32, a: i32);
    fn draw_console_string(&self, x: i32, y: i32, text: &str);
}

/// dedup: `Host_Error` (cpp 109, 131). В C++ после неё `return NULL`
/// недостижим (функция фатальна), в порте вызывающий возвращает `None`.
pub trait HostErrorSink {
    fn host_error(&mut self, msg: &str);
}

/// Заглушечный [`BaseWindowOps`]: счётчики вызовов и настраиваемые
/// `draw_animation_result`/`stack_current_is_root_result`. Реальный
/// `CMenuBaseWindow` при интеграции заменит его (см. NEEDS).
#[derive(Clone, Copy, Debug, Default)]
pub struct DefaultBaseWindowOps {
    pub show_count: usize,
    pub hide_count: usize,
    pub draw_count: usize,
    pub init_count: usize,
    pub vid_init_count: usize,
    pub draw_animation_count: usize,
    pub draw_animation_result: Option<bool>,
    pub stack_current_is_root_result: bool,
}
impl DefaultBaseWindowOps {
    pub fn new() -> Self {
        Self {
            draw_animation_result: Some(true),
            ..Default::default()
        }
    }
}
impl BaseWindowOps for DefaultBaseWindowOps {
    fn base_show(&mut self) {
        self.show_count += 1;
    }
    fn base_hide(&mut self) {
        self.hide_count += 1;
    }
    fn base_draw(&mut self) {
        self.draw_count += 1;
    }
    fn base_init(&mut self) {
        self.init_count += 1;
    }
    fn base_vid_init(&mut self) {
        self.vid_init_count += 1;
    }
    fn base_draw_animation(&mut self) -> bool {
        self.draw_animation_count += 1;
        self.draw_animation_result.unwrap_or(true)
    }
    fn stack_current_is_root(&self) -> bool {
        self.stack_current_is_root_result
    }
}

// ---------------------------------------------------------------------
// Базовый item и pic-кнопка (dedup: BaseItem.h / PicButton.h).
// ---------------------------------------------------------------------

static NEXT_ITEM_ID: AtomicU64 = AtomicU64::new(1);
fn fresh_item_id() -> u64 {
    NEXT_ITEM_ID.fetch_add(1, Ordering::Relaxed)
}

/// dedup: заглушка `CEventCallback` (EventSystem.h:85-119). В этом файле
/// колбэк только присваивается (`btn->onReleased = onReleased`, cpp 118,
/// 140) и никогда не вызывается, поэтому храним опциональный `FnMut()`.
/// Реальный тип при интеграции — из EventSystem (см. NEEDS).
pub struct EventCallback {
    inner: Option<Box<dyn FnMut()>>,
}
impl Default for EventCallback {
    fn default() -> Self {
        Self { inner: None }
    }
}
impl EventCallback {
    pub fn new<F: FnMut() + 'static>(f: F) -> Self {
        Self {
            inner: Some(Box::new(f)),
        }
    }
    pub fn is_some(&self) -> bool {
        self.inner.is_some()
    }
    pub fn is_none(&self) -> bool {
        self.inner.is_none()
    }
    pub fn call(&mut self) {
        if let Some(f) = self.inner.as_mut() {
            f();
        }
    }
}

/// dedup: `CMenuBaseItem` в объёме, нужном Framework (BaseItem.h:23-209):
/// поля `iFlags`, `pos`, `size`, `szName`, `szStatusText`, `szTag`,
/// `m_iLastFocusTime`, `onReleased` и сеттеры `SetNameAndStatus`/`SetCoord`.
/// `id` — замена прямого указателя для статиков в `Draw` (lastItem).
pub struct MenuBaseItem {
    pub id: u64,
    pub i_flags: u32,
    pub pos: Point,
    pub size: Size,
    pub char_size: i32,
    pub sz_name: Option<String>,
    pub sz_status_text: Option<String>,
    pub sz_tag: Option<String>,
    pub m_i_last_focus_time: i32,
    pub on_released: EventCallback,
}
impl Default for MenuBaseItem {
    fn default() -> Self {
        Self::new()
    }
}
impl MenuBaseItem {
    pub fn new() -> Self {
        Self {
            id: fresh_item_id(),
            i_flags: 0,
            pos: Point::default(),
            size: Size::default(),
            char_size: 0,
            sz_name: None,
            sz_status_text: None,
            sz_tag: None,
            m_i_last_focus_time: 0,
            on_released: EventCallback::default(),
        }
    }
    /// `SetNameAndStatus(name, status, tag = NULL)` (BaseItem.h:152-157).
    /// `None` соответствует нулевому `const char *`.
    pub fn set_name_and_status(&mut self, name: Option<&str>, status: Option<&str>) {
        self.set_name_and_status_with_tag(name, status, None);
    }
    pub fn set_name_and_status_with_tag(
        &mut self,
        name: Option<&str>,
        status: Option<&str>,
        tag: Option<&str>,
    ) {
        self.sz_name = name.map(str::to_owned);
        self.sz_status_text = status.map(str::to_owned);
        self.sz_tag = tag.map(str::to_owned);
    }
    /// `SetCoord(x, y)` (BaseItem.h:144).
    pub fn set_coord(&mut self, x: i32, y: i32) {
        self.pos = Point::new(x, y);
    }
    pub fn set_size(&mut self, w: i32, h: i32) {
        self.size = Size::new(w, h);
    }
    pub fn set_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.set_coord(x, y);
        self.set_size(w, h);
    }
    pub fn status_text(&self) -> Option<&str> {
        self.sz_status_text.as_deref()
    }
}
pub type CMenuBaseItem = MenuBaseItem;

/// dedup: картинка `CMenuPicButton` — две перегрузки `SetPicture`
/// (PicButton.h:43-44, PicButton.cpp:288-305).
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

/// dedup: `CMenuPicButton` в объёме Framework (PicButton.h:33-59).
/// Ctor PicButton.cpp:31-55: `bEnableTransitions = true`,
/// `iFlags = QMF_DROPSHADOW`, `m_iLastFocusTime = -512`, `bPulse = false`,
/// `SetSize(240, 40)`, `button_id = 0`.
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
        base.m_i_last_focus_time = -512;
        base.set_size(UI_BUTTONS_WIDTH, UI_BUTTONS_HEIGHT);
        Self {
            base,
            picture: ButtonPicture::default(),
            button_id: 0,
            b_enable_transitions: true,
            b_pulse: false,
        }
    }
    /// `SetPicture(EDefaultBtns ID)` (PicButton.cpp:288-298).
    /// Загрузка `hPic = uiStatic.buttonsPics[ID]` — движковая часть (NEEDS).
    pub fn set_picture_default(&mut self, id: EDefaultBtns) {
        self.button_id = id.as_i32();
        self.picture = ButtonPicture::Default(id);
    }
    /// `SetPicture(const char *filename)` (PicButton.cpp:300-305):
    /// `hPic = EngFuncs::PIC_Load(filename)` — движковая часть (NEEDS).
    pub fn set_picture_path(&mut self, filename: &str) {
        self.picture = ButtonPicture::Path(filename.to_owned());
    }
}
impl Deref for PicButton {
    type Target = MenuBaseItem;
    fn deref(&self) -> &MenuBaseItem {
        &self.base
    }
}
impl DerefMut for PicButton {
    fn deref_mut(&mut self) -> &mut MenuBaseItem {
        &mut self.base
    }
}
pub type CMenuPicButton = PicButton;

/// dedup: `CMenuBannerBitmap` (Bitmap.h:64-80): ctor ставит
/// `iFlags = QMF_INACTIVE`, `QM_BIGFONT`, rect `(72, 72, 736, 128)`,
/// `QM_DRAWADDITIVE`; `SetInactive`/`ToggleInactive` — пустые оверрайды.
pub struct MenuBannerBitmap {
    pub base: MenuBaseItem,
    pub render_mode: u32,
}
impl Default for MenuBannerBitmap {
    fn default() -> Self {
        Self::new()
    }
}
impl MenuBannerBitmap {
    pub fn new() -> Self {
        let mut base = MenuBaseItem::new();
        base.i_flags = QMF_INACTIVE;
        base.set_rect(
            UI_BANNER_POSX,
            UI_BANNER_POSY,
            UI_BANNER_WIDTH,
            UI_BANNER_HEIGHT,
        );
        Self {
            base,
            render_mode: QM_DRAWADDITIVE,
        }
    }
    /// Оверрайд Bitmap.h:78 — намеренно пустой.
    pub fn set_inactive(&mut self, _visible: bool) {}
    /// Оверрайд Bitmap.h:79 — намеренно пустой.
    pub fn toggle_inactive(&mut self) {}
}
pub type CMenuBannerBitmap = MenuBannerBitmap;

/// Один item в списке холдера: либо pic-кнопка, либо прочий item.
/// В C++ это единая иерархия `CMenuBaseItem*`; здесь enum вместо
/// trait-object, чтобы `AddButton` мог вернуть `&mut PicButton`.
pub enum MenuItem {
    Generic(MenuBaseItem),
    PicButton(Box<PicButton>),
}
impl MenuItem {
    pub fn base(&self) -> &MenuBaseItem {
        match self {
            MenuItem::Generic(b) => b,
            MenuItem::PicButton(b) => &b.base,
        }
    }
    pub fn base_mut(&mut self) -> &mut MenuBaseItem {
        match self {
            MenuItem::Generic(b) => b,
            MenuItem::PicButton(b) => &mut b.base,
        }
    }
    pub fn id(&self) -> u64 {
        self.base().id
    }
    pub fn status_text(&self) -> Option<&str> {
        self.base().status_text()
    }
    pub fn as_pic_button(&self) -> Option<&PicButton> {
        match self {
            MenuItem::PicButton(b) => Some(b),
            MenuItem::Generic(_) => None,
        }
    }
    pub fn as_pic_button_mut(&mut self) -> Option<&mut PicButton> {
        match self {
            MenuItem::PicButton(b) => Some(b),
            MenuItem::Generic(_) => None,
        }
    }
}

// ---------------------------------------------------------------------
// Статики Draw (cpp 42-43): `static int statusFadeTime; static
// CMenuBaseItem *lastItem;` — общие для всех экземпляров, поэтому
// thread_local; lastItem представлен id item'а.
// ---------------------------------------------------------------------

thread_local! {
    static STATUS_FADE_TIME: Cell<i32> = Cell::new(0);
    static LAST_ITEM_ID: Cell<Option<u64>> = Cell::new(None);
}

/// Сброс статиков `Draw` к исходному состоянию (cpp 42-43: `0`/`NULL`).
/// Нужен тестам; в оригинале эквивалента нет.
pub fn reset_draw_statics() {
    STATUS_FADE_TIME.with(|c| c.set(0));
    LAST_ITEM_ID.with(|c| c.set(None));
}

/// Alpha статус-текста из cpp 63:
/// `bound(0, (((realTime - statusFadeTime) - 100) * 0.01f), 1)`.
pub fn status_alpha(real_time: i32, status_fade_time: i32) -> f32 {
    bound_f32(
        0.0,
        ((real_time - status_fade_time - STATUS_FADE_DELAY_MS) as f32) * STATUS_FADE_RATE,
        1.0,
    )
}

// ---------------------------------------------------------------------
// CMenuFramework
// ---------------------------------------------------------------------

/// `CMenuFramework : CMenuBaseWindow` (Framework.h:27-55), композиция
/// вместо наследования. Поле `banner` — `CMenuBannerBitmap banner` (h:53);
/// `m_apBtns`/`m_iBtnsNum` — `buttons`/`btns_num` (h:53-54);
/// `pos`/`size`/`iFlags`/`eTransitionType`/`m_iCursor` унаследованы
/// от `CMenuBaseItem`/`CMenuBaseWindow`/`CMenuItemsHolder` (dedup).
pub struct MenuFramework {
    pub name: String,
    pub pos: Point,
    pub size: Size,
    pub i_flags: u32,
    pub e_transition_type: EAnimation,
    pub banner: MenuBannerBitmap,
    items: Vec<MenuItem>,
    buttons: [Option<usize>; MAX_FRAMEWORK_PICBUTTONS],
    btns_num: usize,
    cursor: i32,
}
pub type CMenuFramework = MenuFramework;

impl MenuFramework {
    /// `CMenuFramework(const char *name = "Unnamed Framework")` (h:32, cpp 18):
    /// `memset(m_apBtns, 0)`, `m_iBtnsNum = 0`.
    pub fn new() -> Self {
        Self::with_name(DEFAULT_FRAMEWORK_NAME)
    }
    pub fn with_name(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            pos: Point::default(),
            size: Size::default(),
            i_flags: 0,
            e_transition_type: EAnimation::AnimNo,
            banner: MenuBannerBitmap::new(),
            items: Vec::new(),
            buttons: [None; MAX_FRAMEWORK_PICBUTTONS],
            btns_num: 0,
            cursor: 0,
        }
    }
    /// `CMenuFramework(const char *name)` с возможным NULL: `None`
    /// откатывается к дефолтному имени (в C++ NULL просто сохранился бы).
    pub fn with_name_opt(name: Option<&str>) -> Self {
        Self::with_name(name.unwrap_or(DEFAULT_FRAMEWORK_NAME))
    }

    /// `bool IsRoot() override { return true; }` (h:40).
    pub fn is_root(&self) -> bool {
        true
    }

    // --- Доступ к items/buttons (dedup: CMenuItemsHolder) ---

    pub fn item_count(&self) -> usize {
        self.items.len()
    }
    pub fn btns_num(&self) -> usize {
        self.btns_num
    }
    /// Индекс item'а кнопки № `i` в общем списке items (`m_apBtns[i]`).
    pub fn button_item_index(&self, i: usize) -> Option<usize> {
        if i < self.btns_num {
            self.buttons[i]
        } else {
            None
        }
    }
    pub fn button(&self, i: usize) -> Option<&PicButton> {
        let idx = self.button_item_index(i)?;
        self.items.get(idx).and_then(MenuItem::as_pic_button)
    }
    pub fn button_mut(&mut self, i: usize) -> Option<&mut PicButton> {
        let idx = self.button_item_index(i)?;
        self.items.get_mut(idx).and_then(MenuItem::as_pic_button_mut)
    }
    pub fn cursor(&self) -> i32 {
        self.cursor
    }
    /// Упрощённый `SetCursor` (ItemsHolder.h:51) — только присваивание;
    /// нотификация фокуса здесь не портируется (NEEDS, dedup).
    pub fn set_cursor(&mut self, new_cursor: i32) {
        self.cursor = new_cursor;
    }

    /// `AddItem(CMenuBaseItem*)` (ItemsHolder.h:70, .cpp:508-515):
    /// `AddToTail`, очистить `QMF_HASMOUSEFOCUS|QMF_HIDDENBYPARENT`,
    /// затем `item->Init()` (для generic-item Init — хук вызывающего,
    /// здесь не вызывается; см. NEEDS). Возвращает индекс item'а.
    pub fn add_generic_item(&mut self, mut item: MenuBaseItem) -> usize {
        item.i_flags &= !(QMF_HASMOUSEFOCUS | QMF_HIDDENBYPARENT);
        self.items.push(MenuItem::Generic(item));
        self.items.len() - 1
    }

    /// `ItemAtCursor()` (ItemsHolder.cpp:397-407): вне диапазона или
    /// `QMF_INACTIVE` — NULL.
    pub fn item_at_cursor_index(&self) -> Option<usize> {
        if self.cursor < 0 || self.cursor as usize >= self.items.len() {
            return None;
        }
        let idx = self.cursor as usize;
        if self.items[idx].base().i_flags & QMF_INACTIVE != 0 {
            return None;
        }
        Some(idx)
    }
    pub fn item_at_cursor(&self) -> Option<&MenuItem> {
        self.item_at_cursor_index().map(|idx| &self.items[idx])
    }
    pub fn item_at_cursor_mut(&mut self) -> Option<&mut MenuItem> {
        let idx = self.item_at_cursor_index()?;
        Some(&mut self.items[idx])
    }

    /// `RemoveItem` по индексу (ItemsHolder.cpp:517-523): убрать из
    /// списка (parent := NULL в Rust не моделируется).
    fn remove_item_at(&mut self, idx: usize) -> Option<MenuItem> {
        if idx < self.items.len() {
            Some(self.items.remove(idx))
        } else {
            None
        }
    }

    // --- Виртуальные методы ---

    /// `Show()` (cpp 34-38): сначала `RootChanged(true)`, потом база.
    pub fn show(&mut self, pic: &mut dyn PicButtonStatics, base: &mut dyn BaseWindowOps) {
        pic.root_changed(true);
        base.base_show();
    }

    /// `Draw()` (cpp 40-75), см. доктрину модуля. `ui` — снапшот
    /// `uiStatic`/`uiColorHelp`/`ScreenWidth` на этот кадр.
    pub fn draw(
        &mut self,
        ui: &UiStaticSnapshot,
        eng: &dyn EngineDraw,
        base: &mut dyn BaseWindowOps,
    ) {
        base.base_draw();

        let item_idx = self.item_at_cursor_index();
        let item_id = item_idx.map(|idx| self.items[idx].id());
        let last_item = LAST_ITEM_ID.with(|c| c.get());
        let mut status_fade_time = STATUS_FADE_TIME.with(|c| c.get());

        if item_id != last_item {
            if let Some(idx) = item_idx {
                self.items[idx].base_mut().m_i_last_focus_time = ui.real_time;
            }
            status_fade_time = ui.real_time;
            LAST_ITEM_ID.with(|c| c.set(item_id));
        }

        // Условие как в оригинале: item && item == lastItem && statusText.
        let status_text: Option<String> = match item_idx {
            Some(idx)
                if LAST_ITEM_ID.with(|c| c.get()) == item_id =>
            {
                self.items[idx].status_text().map(str::to_owned)
            }
            _ => None,
        };

        if let Some(status_text) = status_text {
            let alpha = status_alpha(ui.real_time, status_fade_time);
            let len = eng.console_string_len(&status_text);
            let (r, g, b) = unpack_rgb(ui.ui_color_help);
            eng.draw_set_text_color(r, g, b, (alpha * 255.0) as i32);
            // x = (ScreenWidth - len) * 0.5 — centering (cpp 70).
            let x = ((ui.screen_width - len) as f32 * 0.5) as i32;
            let y = (ui.y_offset as f32 + STATUS_TEXT_Y as f32 * ui.scale_y) as i32;
            eng.draw_console_string(x, y, &status_text);
        } else {
            status_fade_time = ui.real_time;
        }
        STATUS_FADE_TIME.with(|c| c.set(status_fade_time));
    }

    /// `Hide()` (cpp 77-85): сначала база, потом при root-текущемwnd
    /// в стеке — `RootChanged(false)`.
    pub fn hide(&mut self, pic: &mut dyn PicButtonStatics, base: &mut dyn BaseWindowOps) {
        base.base_hide();
        if base.stack_current_is_root() {
            pic.root_changed(false);
        }
    }

    /// `Init()` (cpp 87-94): база ПЕРВОЙ, затем pos/size из uiStatic.
    pub fn init(&mut self, ui: &UiStaticSnapshot, base: &mut dyn BaseWindowOps) {
        base.base_init();
        self.pos = Point::new(ui.x_offset, ui.y_offset);
        self.size = Size::new(ui.width, FRAMEWORK_HEIGHT);
    }

    /// `VidInit()` (cpp 96-103): pos/size ПЕРВЫМИ, затем база.
    pub fn vid_init(&mut self, ui: &UiStaticSnapshot, base: &mut dyn BaseWindowOps) {
        self.pos = Point::new(ui.x_offset, ui.y_offset);
        self.size = Size::new(ui.width, FRAMEWORK_HEIGHT);
        base.base_vid_init();
    }

    /// `DrawAnimation()` (cpp 150-160): без `CS16CLIENT`, при `IsRoot()`
    /// (всегда true) результат базы заменяется `DrawTitleAnim(eTransitionType)`.
    pub fn draw_animation(
        &mut self,
        pic: &mut dyn PicButtonStatics,
        base: &mut dyn BaseWindowOps,
    ) -> bool {
        let mut b = base.base_draw_animation();
        if !CS16CLIENT && self.is_root() {
            b = pic.draw_title_anim(self.e_transition_type);
        }
        b
    }

    // --- AddButton (cpp 105-147) ---

    fn add_button_inner(
        &mut self,
        name: Option<&str>,
        status: Option<&str>,
        picture: ButtonPicture,
        on_released: EventCallback,
        i_flags: u32,
        host: &mut dyn HostErrorSink,
    ) -> Option<&mut PicButton> {
        if self.btns_num >= MAX_FRAMEWORK_PICBUTTONS {
            host.host_error(TOO_MANY_PIC_BUTTONS_ERROR);
            return None;
        }

        let mut btn = PicButton::new();
        btn.set_name_and_status(name, status);
        match &picture {
            ButtonPicture::Default(id) => btn.set_picture_default(*id),
            ButtonPicture::Path(path) => btn.set_picture_path(path),
        }
        btn.i_flags |= i_flags;
        btn.on_released = on_released;
        btn.set_coord(BUTTON_X, BUTTON_Y_BASE + self.btns_num as i32 * BUTTON_Y_STEP);

        // AddItem(btn): в хвост списка, сброс двух флагов (ItemsHolder.cpp:508-515).
        btn.i_flags &= !(QMF_HASMOUSEFOCUS | QMF_HIDDENBYPARENT);
        self.items.push(MenuItem::PicButton(Box::new(btn)));
        let idx = self.items.len() - 1;
        self.buttons[self.btns_num] = Some(idx);
        self.btns_num += 1;

        match &mut self.items[idx] {
            MenuItem::PicButton(b) => Some(&mut **b),
            MenuItem::Generic(_) => None,
        }
    }

    /// `AddButton(szName, szStatus, EDefaultBtns, onReleased = ..., iFlags = 0)`
    /// (h:42-43, cpp 105-125). NULL-строки — `None`.
    pub fn add_button(
        &mut self,
        sz_name: Option<&str>,
        sz_status: Option<&str>,
        button_pic_id: EDefaultBtns,
        on_released: EventCallback,
        i_flags: u32,
        host: &mut dyn HostErrorSink,
    ) -> Option<&mut PicButton> {
        self.add_button_inner(
            sz_name,
            sz_status,
            ButtonPicture::Default(button_pic_id),
            on_released,
            i_flags,
            host,
        )
    }

    /// `AddButton(szName, szStatus, szButtonPath, onReleased = ..., iFlags = 0)`
    /// (h:45-46, cpp 127-147).
    pub fn add_button_with_path(
        &mut self,
        sz_name: Option<&str>,
        sz_status: Option<&str>,
        sz_button_path: &str,
        on_released: EventCallback,
        i_flags: u32,
        host: &mut dyn HostErrorSink,
    ) -> Option<&mut PicButton> {
        self.add_button_inner(
            sz_name,
            sz_status,
            ButtonPicture::Path(sz_button_path.to_owned()),
            on_released,
            i_flags,
            host,
        )
    }
}

impl Default for MenuFramework {
    fn default() -> Self {
        Self::new()
    }
}

/// `~CMenuFramework()` (cpp 24-32): для каждой кнопки
/// `RemoveItem(*btn); delete btn; btn = NULL` — здесь удаление из
/// списка items в обратном порядке (индексы не плывут), затем Box
/// кнопки уничтожается вместе с item.
impl Drop for MenuFramework {
    fn drop(&mut self) {
        let mut indices: Vec<usize> = self.buttons[..self.btns_num]
            .iter()
            .filter_map(|o| *o)
            .collect();
        indices.sort_by(|a, b| b.cmp(a));
        for idx in indices {
            let _removed = self.remove_item_at(idx);
        }
        self.buttons = [None; MAX_FRAMEWORK_PICBUTTONS];
        self.btns_num = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Default)]
    struct MockHost {
        errors: Vec<String>,
    }
    impl HostErrorSink for MockHost {
        fn host_error(&mut self, msg: &str) {
            self.errors.push(msg.to_owned());
        }
    }

    /// Мок, пишущий порядок вызовов и в pic-статики, и в базу.
    #[derive(Default)]
    struct OrderMock {
        log: Rc<RefCell<Vec<String>>>,
        root: bool,
        title_result: bool,
        last_anim: Option<EAnimation>,
    }
    impl PicButtonStatics for OrderMock {
        fn root_changed(&mut self, forward: bool) {
            self.log.borrow_mut().push(format!("root_changed:{forward}"));
        }
        fn draw_title_anim(&mut self, anim: EAnimation) -> bool {
            self.log.borrow_mut().push("draw_title_anim".to_owned());
            self.last_anim = Some(anim);
            self.title_result
        }
    }
    impl BaseWindowOps for OrderMock {
        fn base_show(&mut self) {
            self.log.borrow_mut().push("base_show".to_owned());
        }
        fn base_hide(&mut self) {
            self.log.borrow_mut().push("base_hide".to_owned());
        }
        fn base_draw(&mut self) {
            self.log.borrow_mut().push("base_draw".to_owned());
        }
        fn base_init(&mut self) {
            self.log.borrow_mut().push("base_init".to_owned());
        }
        fn base_vid_init(&mut self) {
            self.log.borrow_mut().push("base_vid_init".to_owned());
        }
        fn base_draw_animation(&mut self) -> bool {
            self.log.borrow_mut().push("base_draw_animation".to_owned());
            true
        }
        fn stack_current_is_root(&self) -> bool {
            self.root
        }
    }

    #[derive(Default)]
    struct MockEng {
        calls: RefCell<Vec<String>>,
    }
    impl MockEng {
        fn new() -> Self {
            Self::default()
        }
    }
    impl EngineDraw for MockEng {
        fn console_string_len(&self, text: &str) -> i32 {
            // 10px на символ — только для предсказуемого x в тестах.
            text.chars().count() as i32 * 10
        }
        fn draw_set_text_color(&self, r: i32, g: i32, b: i32, a: i32) {
            self.calls
                .borrow_mut()
                .push(format!("color:{r},{g},{b},{a}"));
        }
        fn draw_console_string(&self, x: i32, y: i32, text: &str) {
            self.calls
                .borrow_mut()
                .push(format!("str:{x},{y}:{text}"));
        }
    }

    fn ui(real_time: i32) -> UiStaticSnapshot {
        UiStaticSnapshot {
            real_time,
            x_offset: 5,
            y_offset: 7,
            width: 1024,
            scale_y: 1.5,
            screen_width: 800,
            ui_color_help: 0xFF112233,
        }
    }

    #[test]
    fn ctor_defaults_and_banner() {
        let f = MenuFramework::new();
        assert_eq!(f.name, "Unnamed Framework");
        assert_eq!(f.btns_num(), 0);
        assert_eq!(f.item_count(), 0);
        assert!(f.is_root()); // h:40
        // BannerBitmap ctor: rect, INACTIVE, DRAWADDITIVE (Bitmap.h:69-75).
        assert_eq!(f.banner.base.pos, Point::new(72, 72));
        assert_eq!(f.banner.base.size, Size::new(736, 128));
        assert_eq!(f.banner.base.i_flags, QMF_INACTIVE);
        assert_eq!(f.banner.render_mode, QM_DRAWADDITIVE);
        // Пустые оверрайды Bitmap.h:78-79 ничего не меняют.
        let mut f = f;
        f.banner.toggle_inactive();
        f.banner.set_inactive(false);
        assert_eq!(f.banner.base.i_flags, QMF_INACTIVE);
        assert_eq!(MenuFramework::with_name_opt(None).name, "Unnamed Framework");
    }

    #[test]
    fn add_button_default_layout_flags_picture() {
        let mut f = MenuFramework::new();
        let mut host = MockHost::default();
        let btn = f
            .add_button(
                Some("New Game"),
                Some("Start"),
                EDefaultBtns::NewGame,
                EventCallback::default(),
                0x10,
                &mut host,
            )
            .unwrap();
        // PicButton ctor + AddButton: DROPSHADOW | passed 0x10, coord 72,230.
        assert_eq!(btn.i_flags, QMF_DROPSHADOW | 0x10);
        assert_eq!(btn.pos, Point::new(72, 230));
        assert_eq!(btn.size, Size::new(UI_BUTTONS_WIDTH, UI_BUTTONS_HEIGHT));
        assert_eq!(btn.m_i_last_focus_time, -512);
        assert!(btn.b_enable_transitions && !btn.b_pulse);
        assert_eq!(btn.picture, ButtonPicture::Default(EDefaultBtns::NewGame));
        assert_eq!(btn.button_id, 0);
        assert_eq!(btn.sz_name.as_deref(), Some("New Game"));
        assert_eq!(btn.sz_status_text.as_deref(), Some("Start"));
        assert_eq!(f.btns_num(), 1);
        assert_eq!(f.item_count(), 1);
        assert!(host.errors.is_empty());

        let btn2 = f
            .add_button(
                Some("Quit"),
                None,
                EDefaultBtns::Quit,
                EventCallback::new(|| {}),
                0,
                &mut host,
            )
            .unwrap();
        assert_eq!(btn2.pos, Point::new(72, 280)); // 230 + 1*50
        assert_eq!(btn2.button_id, EDefaultBtns::Quit.as_i32());
        assert!(btn2.on_released.is_some());
        assert_eq!(f.btns_num(), 2);
    }

    #[test]
    fn add_button_with_path() {
        let mut f = MenuFramework::new();
        let mut host = MockHost::default();
        let btn = f
            .add_button_with_path(
                Some("Pad"),
                Some("Gamepad"),
                "gfx/shell/btn_gamepad",
                EventCallback::default(),
                0,
                &mut host,
            )
            .unwrap();
        assert_eq!(
            btn.picture,
            ButtonPicture::Path("gfx/shell/btn_gamepad".to_owned())
        );
        assert_eq!(f.btns_num(), 1);
    }

    #[test]
    fn add_button_overflow_host_error_then_none() {
        let mut f = MenuFramework::new();
        let mut host = MockHost::default();
        for _ in 0..MAX_FRAMEWORK_PICBUTTONS {
            assert!(f
                .add_button(
                    None,
                    None,
                    EDefaultBtns::Ok,
                    EventCallback::default(),
                    0,
                    &mut host,
                )
                .is_some());
        }
        assert_eq!(f.btns_num(), 16);
        assert_eq!(f.button(15).unwrap().pos, Point::new(72, 230 + 15 * 50));
        assert!(
            f.add_button(
                None,
                None,
                EDefaultBtns::Ok,
                EventCallback::default(),
                0,
                &mut host,
            )
            .is_none()
        );
        assert_eq!(host.errors, vec!["Too many pic buttons in framework!"]);
        assert_eq!(f.btns_num(), 16);
    }

    #[test]
    fn show_hide_order_and_root_condition() {
        // Show: RootChanged(true) строго перед BaseClass::Show (cpp 34-38).
        // E0499-fix: pic- и base-мок — разные экземпляры с общим log (Rc),
        // иначе один объект нельзя занять двумя &mut dyn аргументами.
        let mut f = MenuFramework::new();
        let log = Rc::new(RefCell::new(Vec::new()));
        let mut pic = OrderMock {
            log: log.clone(),
            ..Default::default()
        };
        let mut base = OrderMock {
            log: log.clone(),
            ..Default::default()
        };
        f.show(&mut pic, &mut base);
        assert_eq!(
            *log.borrow(),
            vec!["root_changed:true".to_owned(), "base_show".to_owned()]
        );

        // Hide при root-текущем: база, затем RootChanged(false) (cpp 77-85).
        let log = Rc::new(RefCell::new(Vec::new()));
        let mut pic = OrderMock {
            log: log.clone(),
            ..Default::default()
        };
        let mut base = OrderMock {
            log: log.clone(),
            root: true,
            ..Default::default()
        };
        f.hide(&mut pic, &mut base);
        assert_eq!(
            *log.borrow(),
            vec!["base_hide".to_owned(), "root_changed:false".to_owned()]
        );

        // Hide без root: только база.
        let log = Rc::new(RefCell::new(Vec::new()));
        let mut pic = OrderMock {
            log: log.clone(),
            ..Default::default()
        };
        let mut base = OrderMock {
            log: log.clone(),
            ..Default::default()
        };
        f.hide(&mut pic, &mut base);
        assert_eq!(*log.borrow(), vec!["base_hide".to_owned()]);
    }

    #[test]
    fn init_and_vid_init_set_pos_size() {
        let snapshot = ui(0);
        let mut f = MenuFramework::new();
        let mut base = DefaultBaseWindowOps::new();
        f.init(&snapshot, &mut base);
        assert_eq!(f.pos, Point::new(5, 7));
        assert_eq!(f.size, Size::new(1024, FRAMEWORK_HEIGHT));
        assert_eq!(base.init_count, 1);

        let mut f2 = MenuFramework::new();
        f2.vid_init(&snapshot, &mut base);
        assert_eq!(f2.pos, Point::new(5, 7));
        assert_eq!(f2.size, Size::new(1024, FRAMEWORK_HEIGHT));
        assert_eq!(base.vid_init_count, 1);
    }

    #[test]
    fn draw_animation_root_overrides_with_title_anim() {
        let mut f = MenuFramework::new();
        f.e_transition_type = EAnimation::AnimIn;
        // E0499-fix: pic/base — разные экземпляры с общим log (см. show_hide_*).
        let log = Rc::new(RefCell::new(Vec::new()));
        let mut pic = OrderMock {
            log: log.clone(),
            title_result: false,
            ..Default::default()
        };
        let mut base = OrderMock {
            log: log.clone(),
            ..Default::default()
        };
        // База возвращает true, но IsRoot() => результат DrawTitleAnim (cpp 154-156).
        assert!(!f.draw_animation(&mut pic, &mut base));
        assert_eq!(pic.last_anim, Some(EAnimation::AnimIn));
        assert_eq!(
            *log.borrow(),
            vec![
                "base_draw_animation".to_owned(),
                "draw_title_anim".to_owned()
            ]
        );
    }

    #[test]
    fn draw_status_text_fade_and_centering() {
        reset_draw_statics();
        let mut f = MenuFramework::new();
        let mut host = MockHost::default();
        f.add_button(
            Some("New"),
            Some("Hello"),
            EDefaultBtns::NewGame,
            EventCallback::default(),
            0,
            &mut host,
        )
        .unwrap();
        f.set_cursor(0);
        let eng = MockEng::new();
        let mut base = DefaultBaseWindowOps::new();

        // Кадр смены фокуса (realTime=1000): lastFocus=1000, fade=1000,
        // alpha = bound(0, (0-100)*0.01, 1) = 0.
        let snap = ui(1000);
        f.draw(&snap, &eng, &mut base);
        assert_eq!(base.draw_count, 1);
        assert_eq!(f.button(0).unwrap().m_i_last_focus_time, 1000);
        // len=50 => x=(800-50)*0.5=375; y=7+720*1.5=1087; цвет 0x112233.
        assert_eq!(
            *eng.calls.borrow(),
            vec![
                "color:17,34,51,0".to_owned(),
                "str:375,1087:Hello".to_owned()
            ]
        );

        // Тот же item, realTime=1200: alpha=((200-100)*0.01)=1.0 => a=255;
        // lastFocus не обновляется (item тот же — cpp 51-57).
        let snap = ui(1200);
        f.draw(&snap, &eng, &mut base);
        let calls = eng.calls.borrow();
        assert_eq!(calls[2], "color:17,34,51,255");
        assert_eq!(calls[3], "str:375,1087:Hello");
        drop(calls);
        assert_eq!(f.button(0).unwrap().m_i_last_focus_time, 1000);
    }

    #[test]
    fn draw_without_status_or_cursor_draws_nothing() {
        reset_draw_statics();
        let mut f = MenuFramework::new();
        let mut host = MockHost::default();
        // Статус NULL (cpp 61): статус-текст не рисуется.
        f.add_button(
            Some("NoStatus"),
            None,
            EDefaultBtns::Ok,
            EventCallback::default(),
            0,
            &mut host,
        )
        .unwrap();
        let eng = MockEng::new();
        let mut base = DefaultBaseWindowOps::new();
        f.set_cursor(0);
        f.draw(&ui(500), &eng, &mut base);
        assert!(eng.calls.borrow().is_empty());

        // Курсор вне списка: ItemAtCursor() = NULL, тоже ничего.
        f.set_cursor(-1);
        f.draw(&ui(600), &eng, &mut base);
        assert!(eng.calls.borrow().is_empty());
        assert_eq!(base.draw_count, 2);
    }

    #[test]
    fn item_at_cursor_inactive_and_bounds() {
        // ItemsHolder.cpp:397-407 (dedup, но поведение нужно Draw).
        let mut f = MenuFramework::new();
        let mut item = MenuBaseItem::new();
        item.i_flags = QMF_INACTIVE;
        item.set_name_and_status(Some("x"), Some("s"));
        let idx = f.add_generic_item(item);
        assert_eq!(idx, 0);
        f.set_cursor(0);
        assert!(f.item_at_cursor().is_none());
        assert!(f.item_at_cursor_index().is_none());
        f.set_cursor(99);
        assert!(f.item_at_cursor().is_none());
    }

    #[test]
    fn alpha_and_unpack_and_default_btns() {
        assert_eq!(status_alpha(1000, 1000), 0.0); // (0-100)*0.01 < 0
        assert_eq!(status_alpha(1150, 1000), 0.5); // (150-100)*0.01
        assert_eq!(status_alpha(1200, 1000), 1.0); // (200-100)*0.01
        assert_eq!(status_alpha(5000, 1000), 1.0); // clamp сверху (cpp 63)
        assert_eq!(unpack_rgb(0xFF7F7F7F), (127, 127, 127));
        assert_eq!(unpack_rgb(0xFF112233), (0x11, 0x22, 0x33));
        assert_eq!(EDefaultBtns::from_i32(0), Some(EDefaultBtns::NewGame));
        assert_eq!(EDefaultBtns::from_i32(70), Some(EDefaultBtns::SpectateGames));
        assert_eq!(EDefaultBtns::from_i32(PC_BUTTONCOUNT), None);
        assert_eq!(EDefaultBtns::from_i32(-1), None);
    }

    #[test]
    fn drop_removes_buttons_without_panic() {
        let mut host = MockHost::default();
        {
            let mut f = MenuFramework::new();
            for _ in 0..3 {
                f.add_button(
                    Some("b"),
                    Some("s"),
                    EDefaultBtns::Ok,
                    EventCallback::default(),
                    0,
                    &mut host,
                )
                .unwrap();
            }
            assert_eq!(f.item_count(), 3);
        } // Drop: RemoveItem+delete каждой кнопки (cpp 24-32).
    }
}
