//! Порт `xash3d/mainui/controls/YesNoMessageBox.h` (65 строк) +
//! `YesNoMessageBox.cpp` (263 строки) — `CMenuYesNoMessageBox`.
//!
//! Простой универсальный диалог Yes/No (или одиночный Ok в alert-режиме):
//! затемняющий `Draw`, перехват Escape в `KeyDown` (Hide + onNegative),
//! кнопки yes/no с кастомными текстом/картинкой/шириной, подсветка выбора
//! и статическая команда `menu_showmessagebox` (`UI_ShowMessageBox`) с
//! отдельной веткой для сообщений про устройства ввода.
//!
//! Наследования в Rust нет: [`MenuYesNoMessageBox`] содержит подобъект базы
//! `base: MenuBaseWindow` (аналог `BaseClass` = `CMenuBaseWindow`) и
//! минимальные локальные копии дочерних элементов (`dlgMessage1`,
//! `yes`, `no`, `background`). Глобалы движка/GUI (`gpGlobals` размеры
//! экрана, `uiStatic.width/xOffset/yOffset`, `uiPromptBgColor`,
//! `UI_FillRect`, `EngFuncs::CmdArgv`, `UI_IsVisible/UI_Main_Menu/
//! UI_SetActiveMenu`, базовый `KeyDown/Draw`) вынесены в локальный трейт
//! [`YesNoBackend`]. Зависимые типы повторены минимально и помечены
//! `integrator: dedup` — заменить каноническими при интеграции (SUMMARY.md).

// ---------------------------------------------------------------------------
// dedup: размеры кнопок (BaseMenu.h:43-44), флаги (Primitive.h:54-69),
// выравнивание (Primitive.h:76), шрифты (FontRenderer.h:19-46)
// ---------------------------------------------------------------------------

/// `UI_BUTTONS_WIDTH` (BaseMenu.h:43).
pub const UI_BUTTONS_WIDTH: i32 = 240;
/// `UI_BUTTONS_HEIGHT` (BaseMenu.h:44).
pub const UI_BUTTONS_HEIGHT: i32 = 40;

/// `QMF_INACTIVE = BIT(2)` (Primitive.h:55).
pub const QMF_INACTIVE: u32 = 1 << 2;
/// `QMF_DROPSHADOW = BIT(4)` (Primitive.h:56).
pub const QMF_DROPSHADOW: u32 = 1 << 4;
/// `QMF_DIALOG = BIT(12)` (Primitive.h:63) — модальное окно.
pub const QMF_DIALOG: u32 = 1 << 12;
/// `QMF_HIDDEN = BIT(31)` (Primitive.h:69) — INTERNAL USE ONLY, ставят
/// Show/Hide/ToggleVisibility (BaseItem.h:78-96, минимальный стаб базы).
pub const QMF_HIDDEN: u32 = 1 << 31;

/// `QM_TOP = BIT(0)` (Primitive.h:76).
pub const QM_TOP: u32 = 1;

/// Шрифтовый размер `QM_DEFAULTFONT` (FontRenderer.h:37, ветка mainui без
/// `CLIENT_DLL`): значение 0, далее SMALL/BIG/BOLD по порядку enum.
/// integrator: dedup с каноническим `EFontSizes`.
pub const QM_DEFAULTFONT: i32 = 0;
/// `QM_SMALLFONT` (FontRenderer.h:39).
pub const QM_SMALLFONT: i32 = 1;
/// `QM_BIGFONT` (FontRenderer.h:40).
pub const QM_BIGFONT: i32 = 2;
/// `QM_BOLDFONT` (FontRenderer.h:41).
pub const QM_BOLDFONT: i32 = 3;

/// `UI_SMALL_CHAR_HEIGHT` (FontRenderer.h:19).
pub const UI_SMALL_CHAR_HEIGHT: i32 = 20;
/// `UI_MED_CHAR_HEIGHT` (FontRenderer.h:22).
pub const UI_MED_CHAR_HEIGHT: i32 = 26;
/// `UI_BIG_CHAR_HEIGHT` без `CS16CLIENT` (FontRenderer.h:29).
pub const UI_BIG_CHAR_HEIGHT: i32 = 40;

/// Дефолт `uiPromptBgColor = 0xFF383838` (BaseMenu.cpp:69) — фон диалога.
pub const DEFAULT_PROMPT_BG_COLOR: u32 = 0xFF38_3838;
/// Цвет затемнения в `Draw`: `UI_FillRect(..., 0x40000000)` (cpp:124).
pub const DIM_FILL_COLOR: u32 = 0x4000_0000;
/// `TRUE` (extdll_menu.h) — аргумент `UI_SetActiveMenu(TRUE)` (cpp:236).
pub const TRUE: i32 = 1;
/// Размер статичного буфера сообщения в `UI_ShowMessageBox`:
/// `static char msg[1024]` (cpp:228).
pub const MESSAGE_BUFFER_SIZE: usize = 1024;
/// Команда, регистрируемая `ADD_COMMAND(menu_showmessagebox, ...)` (cpp:263).
pub const SHOW_MESSAGE_BOX_COMMAND: &str = "menu_showmessagebox";

// ---------------------------------------------------------------------------
// dedup: клавиши Escape (engine/keydefs.h, mainui/Utils.h IsEscape)
// ---------------------------------------------------------------------------

/// `K_ESCAPE` (engine/keydefs.h:24).
pub const K_ESCAPE: i32 = 27;
/// `K_B_BUTTON` = `K_AUX2` (engine/keydefs.h:91-92).
pub const K_B_BUTTON: i32 = 208;

/// `UI::Key::IsEscape(key)`: `K_ESCAPE`, плюс `K_B_BUTTON` без
/// `XASH_DISABLE_FWGS_EXTENSIONS` (дефолтная сборка дерева, Utils.h:206-217).
pub fn is_escape(key: i32) -> bool {
    matches!(key, K_ESCAPE | K_B_BUTTON)
}

// ---------------------------------------------------------------------------
// dedup: геометрия BaseItem (Point/Size, BaseItem.h:166-167 + SetRect:146)
// ---------------------------------------------------------------------------

/// dedup wave2D: `Point`/`Size`/`Rect` — канон `xtypes` (Primitive.h).
/// Локальные определения удалены, публичные имена сохранены re-export'ом.
/// `Rect` был плоским `{x,y,w,h}` (layout тот же): конструирование — канон
/// `Rect::new(x,y,w,h)`, поля — `.pt.x/.pt.y/.sz.w/.sz.h` (flat-доступов в
/// файле не было); локальные `Rect::set_coord(x,y)`/`set_size(w,h)` заменены
/// канонными `set_coord(Point)`/`set_size(Size)` — единственный внутренний
/// вызов (`MenuPicButton::set_coord`) переписан на `Point::new(x,y)`,
/// вызовов `Rect::set_size` в файле не было.
pub use xtypes::{Point, Rect, Size};

// ---------------------------------------------------------------------------
// dedup: EDefaultBtns (BtnsBMPTable.h:19-93) — полная таблица картинок кнопок
// ---------------------------------------------------------------------------

/// `enum EDefaultBtns` (BtnsBMPTable.h:19-93); дискриминанты = значения C,
/// последний `PC_BUTTONCOUNT` — количество, не кнопка.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum EDefaultBtns {
    NewGame = 0,
    ResumeGame,
    HazardCourse,
    Config,
    LoadGame,
    SaveLoadGame,
    ViewReadme,
    Quit,
    Multiplayer,
    Easy,
    Medium,
    Difficult,
    SaveGame,
    LoadGame2,
    Cancel,
    GameOptions,
    Video,
    Audio,
    Controls,
    Done,
    Quickstart,
    UseDefaults,
    Ok,
    VidOpt,
    VidModes,
    AdvControls,
    OrderHl,
    Delete,
    InetGame,
    ChatRooms,
    LanGame,
    Customize,
    Skip,
    Exit,
    Connect,
    Refresh,
    Filter,
    Filter2,
    Create,
    CreateGame,
    ChatRooms2,
    ListRooms,
    Search,
    Servers,
    Join,
    Find,
    CreateRoom,
    JoinGame,
    SearchGames,
    FindGame,
    StartGame,
    ViewGameInfo,
    Update,
    AddServer,
    Disconnect,
    Console,
    ContentControl,
    Update2,
    VisitWon,
    Previews,
    AdvOpt,
    Pc3dinfoSite,
    CustomGame,
    Activate,
    Install,
    VisitWebSite,
    RefreshList,
    Deactivate,
    AdvOpt2,
    SpectateGame,
    SpectateGames,
    ButtonCount,
}

// ---------------------------------------------------------------------------
// dedup: минимальный CEventCallback (EventSystem.h:85-126, EventSystem.cpp)
// ---------------------------------------------------------------------------

/// Callback в стиле `CEventCallback`, но без union'а указателей и без
/// `pExtra`: extra-данные = сам диалог, поэтому `Extra`/`OpenCb` получают
/// `&mut MenuYesNoMessageBox` в качестве цели вызова.
/// `OpenCb` — extra-вариант с `pExtra == this` из `MakeOpenEvent`
/// (при вызове цели обязан быть тот же бокс — см. `make_open_event`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventCallback {
    /// Нулевой callback после `Reset()`/ctor (`u.cb == 0`, `operator bool`
    /// = false). Вызов такого в C++ — вызов по нулевому указателю (UB);
    /// здесь — безопасный no-op (отступление ради безопасности).
    Empty,
    /// `CEventCallback::NoopCb` (EventSystem.h:126): пустой, но заданный.
    Noop,
    /// `CB_OLD_EXTRA`: `void (*)(CMenuBaseItem*, void*)` — здесь цель
    /// вызова это сам бокс (`pSelf` и `pExtra` в этом порте совпадают,
    /// как во всех использующих callback местах этого файла).
    Extra(fn(&mut MenuYesNoMessageBox)),
    /// `CB_OLD_VOID`: `void (*)()` — напр. `UI_InputDevices_Menu`
    /// (присвоение в cpp:248), вызывается без цели.
    Void(fn()),
    /// `CMenuYesNoMessageBox::OpenCb` с `pExtra == this`: тогглит видимость
    /// extra-бокса через `ToggleInactiveInternalCb` (cpp:211-224).
    OpenCb,
}

impl EventCallback {
    /// `operator bool()`: `Empty` — false, всё остальное — true
    /// (NoopCb — ненулевой указатель, поэтому true).
    pub fn is_set(&self) -> bool {
        !matches!(self, EventCallback::Empty)
    }

    /// `CEventCallback::operator()(pSelf)` (EventSystem.cpp:59-68):
    /// `CB_OLD_EXTRA` -> `cb(pSelf, pExtra)`, `CB_OLD_VOID` -> `voidCb()`.
    /// IH-варианты (`CB_IH_*`) в этом файле не используются и не моделируются.
    pub fn call_on(&self, target: &mut MenuYesNoMessageBox) {
        match *self {
            EventCallback::Empty | EventCallback::Noop => {}
            EventCallback::Extra(cb) => cb(target),
            EventCallback::Void(cb) => cb(),
            EventCallback::OpenCb => toggle_inactive_internal_cb(target),
        }
    }
}

impl Default for EventCallback {
    /// Ctor `CEventCallback()`: `type = CB_OLD_EXTRA`, union занулён (cpp:19-23).
    fn default() -> Self {
        EventCallback::Empty
    }
}

// ---------------------------------------------------------------------------
// dedup-стабы дочерних элементов: BackgroundBitmap, Action, PicButton
// ---------------------------------------------------------------------------

/// `CMenuBackgroundBitmap` — только поля, наблюдаемые из этого порта:
/// `bForceColor` и `colorBase` (задаются в `_Init`, cpp:88-89).
/// integrator: dedup with `CMenuBackgroundBitmap` (`BackgroundBitmap.h/.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MenuBackgroundBitmap {
    /// `bForceColor`.
    pub force_color: bool,
    /// `colorBase` (CColor/u32 в этом порте).
    pub color_base: u32,
}

/// `CMenuAction` (Action.h) — только `szName` (текст сообщения), `iFlags`,
/// `eTextAlignment`, rect и `charSize` (SetCharSize из BaseItem.cpp:100-121).
/// integrator: dedup with `CMenuAction` (`Action.h/.cpp`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuAction {
    name: String,
    flags: u32,
    text_alignment: u32,
    rect: Rect,
    char_size: i32,
}

impl MenuAction {
    /// Ctor `CMenuBaseItem`: `SetCharSize(QM_DEFAULTFONT)` (BaseItem.cpp:26).
    pub fn new() -> Self {
        let mut action = Self {
            name: String::new(),
            flags: 0,
            text_alignment: 0,
            rect: Rect::default(),
            char_size: 0,
        };
        action.set_char_size(QM_DEFAULTFONT);
        action
    }

    /// `szName`.
    pub fn name(&self) -> &str {
        &self.name
    }
    /// `iFlags`.
    pub fn flags(&self) -> u32 {
        self.flags
    }
    /// `eTextAlignment`.
    pub fn text_alignment(&self) -> u32 {
        self.text_alignment
    }
    /// Позиция+размер (`pos`/`size`).
    pub fn rect(&self) -> Rect {
        self.rect
    }
    /// `charSize` после `SetCharSize`.
    pub fn char_size(&self) -> i32 {
        self.char_size
    }

    pub fn set_name(&mut self, name: &str) {
        self.name = name.to_string();
    }
    pub fn set_flags(&mut self, flags: u32) {
        self.flags = flags;
    }
    pub fn set_text_alignment(&mut self, alignment: u32) {
        self.text_alignment = alignment;
    }
    /// `SetRect(x, y, w, h)` (BaseItem.h:146).
    pub fn set_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.rect = Rect::new(x, y, w, h);
    }
    /// `CMenuBaseItem::SetCharSize(fs)` (BaseItem.cpp:100-121): DEFAULT/BOLD ->
    /// `UI_MED_CHAR_HEIGHT`, SMALL -> 20, BIG -> 40 (без CS16CLIENT);
    /// неизвестный fs оставляет `charSize` как был (switch без default).
    pub fn set_char_size(&mut self, fs: i32) {
        match fs {
            QM_DEFAULTFONT | QM_BOLDFONT => self.char_size = UI_MED_CHAR_HEIGHT,
            QM_SMALLFONT => self.char_size = UI_SMALL_CHAR_HEIGHT,
            QM_BIGFONT => self.char_size = UI_BIG_CHAR_HEIGHT,
            _ => {}
        }
    }
}

impl Default for MenuAction {
    fn default() -> Self {
        Self::new()
    }
}

/// `CMenuPicButton` (PicButton.h) — только `szName`, rect, картинка
/// (`SetPicture(EDefaultBtns)`, PicButton.cpp:288), `bPulse` и
/// `bEnableTransitions` (ctor PicButton.cpp:31-55: transitions = true,
/// pulse = false, size = UI_BUTTONS_WIDTH x UI_BUTTONS_HEIGHT).
/// integrator: dedup with `CMenuPicButton` (`PicButton.h/.cpp`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuPicButton {
    name: String,
    rect: Rect,
    picture: Option<EDefaultBtns>,
    pulse: bool,
    enable_transitions: bool,
}

impl MenuPicButton {
    /// Ctor `CMenuPicButton()` (PicButton.cpp:31-55) в наблюдаемой части.
    pub fn new() -> Self {
        Self {
            name: String::new(),
            rect: Rect::new(0, 0, UI_BUTTONS_WIDTH, UI_BUTTONS_HEIGHT),
            picture: None,
            pulse: false,
            enable_transitions: true,
        }
    }

    /// `szName`.
    pub fn name(&self) -> &str {
        &self.name
    }
    /// Позиция+размер (`pos`/`size`).
    pub fn rect(&self) -> Rect {
        self.rect
    }
    /// Картинка, поставленная `SetPicture(EDefaultBtns)`; `None` = ещё не ставилась.
    pub fn picture(&self) -> Option<EDefaultBtns> {
        self.picture
    }
    /// `bPulse`.
    pub fn pulse(&self) -> bool {
        self.pulse
    }
    /// `bEnableTransitions`.
    pub fn enable_transitions(&self) -> bool {
        self.enable_transitions
    }

    pub fn set_name(&mut self, name: &str) {
        self.name = name.to_string();
    }
    /// `SetRect(x, y, w, h)` (BaseItem.h:146).
    pub fn set_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.rect = Rect::new(x, y, w, h);
    }
    /// `SetCoord(x, y)` (BaseItem.h:144): только позиция.
    pub fn set_coord(&mut self, x: i32, y: i32) {
        self.rect.set_coord(Point::new(x, y));
    }
    /// `SetPicture(EDefaultBtns ID)` (PicButton.h:43) в части запоминания id.
    pub fn set_picture(&mut self, picture: EDefaultBtns) {
        self.picture = Some(picture);
    }
    pub fn set_pulse(&mut self, pulse: bool) {
        self.pulse = pulse;
    }
    /// `bEnableTransitions` — ставится только ctor'ом бокса (cpp:44).
    pub fn set_enable_transitions(&mut self, transitions: bool) {
        self.enable_transitions = transitions;
    }
}

impl Default for MenuPicButton {
    fn default() -> Self {
        Self::new()
    }
}

/// Какая именно из добавляемых в `_Init` сущностей лежит в `ItemsHolder`.
/// Порядок = порядок `AddItem` (cpp:90-96), нужен только наблюдаемо.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HolderItem {
    /// `background`.
    Background,
    /// `dlgMessage1`.
    Message,
    /// `yes`.
    Yes,
    /// `no` (только если не alert).
    No,
}

// ---------------------------------------------------------------------------
// dedup: минимальный стаб CMenuBaseWindow (BaseWindow.h/.cpp — отдельный батч)
// ---------------------------------------------------------------------------

/// integrator: dedup with `CMenuBaseWindow` (`mainui/controls/BaseWindow.h/.cpp`).
///
/// Локальная минимальная копия: `szName`, `iFlags` (QMF_DIALOG/QMF_HIDDEN),
/// `pos`/`size` + scaled-копии, `background` (член BaseWindow.h:85) и список
/// добавленных item'ов. Видимость — как у `CMenuBaseWindow`: членство в стеке
/// окон (`on_stack`: `Show` = `m_pStack->Add(this)`, `Hide` = `Remove(this)`,
/// BaseWindow.cpp:31-73; `IsVisible` = `CWindowStack::IsVisible(this)`,
/// WindowSystem.cpp:61-74 — окно вне стека невидимо даже без `QMF_HIDDEN`),
/// плюс бит `QMF_HIDDEN` как в базовом `CMenuBaseItem` (BaseItem.h:78-96).
/// Транзишены и вызов Init/VidInit из `Show` стаб не моделирует (см. NEEDS).
/// `CalcPosition/CalcSizes` — тождественный стаб (scaled = pos/size),
/// без масштабирования под экран и родителя.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuBaseWindow {
    /// `szName` (в C — `const char*`, здесь owned `String`).
    name: String,
    /// `iFlags`.
    flags: u32,
    /// `pos`.
    pos: Point,
    /// `size`.
    size: Size,
    /// `m_scPos` (scaled-позиция; в стабе = `pos` после CalcPosition).
    scaled_pos: Point,
    /// `m_scSize` (scaled-размер; в стабе = `size` после CalcSizes).
    scaled_size: Size,
    /// `background` (BaseWindow.h:85).
    background: MenuBackgroundBitmap,
    ///Добавленные через `AddItem` item'ы по порядку.
    items: Vec<HolderItem>,
    /// Членство в стеке окон (`m_pStack`): ставится `Show` (`Add`),
    /// снимается `Hide` (`Remove`); ctor в стек не кладёт — свежий бокс
    /// невидим (BaseWindow.cpp:27,75-78; WindowSystem.cpp:61-74).
    on_stack: bool,
}

impl MenuBaseWindow {
    /// `CMenuBaseWindow(name)`: `szName = name` (BaseWindow.cpp:26).
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            flags: 0,
            pos: Point::default(),
            size: Size::default(),
            scaled_pos: Point::default(),
            scaled_size: Size::default(),
            background: MenuBackgroundBitmap::default(),
            items: Vec::new(),
            on_stack: false,
        }
    }

    /// `szName`.
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn set_name(&mut self, name: &str) {
        self.name = name.to_string();
    }
    /// `iFlags`.
    pub fn flags(&self) -> u32 {
        self.flags
    }
    pub fn set_flags(&mut self, flags: u32) {
        self.flags = flags;
    }
    /// `iFlags |= flag`.
    pub fn add_flags(&mut self, flag: u32) {
        self.flags |= flag;
    }
    /// `pos`.
    pub fn pos(&self) -> Point {
        self.pos
    }
    /// `size`.
    pub fn size(&self) -> Size {
        self.size
    }
    /// `m_scPos`.
    pub fn scaled_pos(&self) -> Point {
        self.scaled_pos
    }
    /// `m_scSize`.
    pub fn scaled_size(&self) -> Size {
        self.scaled_size
    }
    /// Прямоугольник окна (`pos`+`size`).
    pub fn rect(&self) -> Rect {
        Rect::new(self.pos.x, self.pos.y, self.size.w, self.size.h)
    }
    /// `background`.
    pub fn background(&self) -> &MenuBackgroundBitmap {
        &self.background
    }
    /// `background` (изменяемый).
    pub fn background_mut(&mut self) -> &mut MenuBackgroundBitmap {
        &mut self.background
    }
    /// Добавленные item'ы по порядку `AddItem`.
    pub fn items(&self) -> &[HolderItem] {
        &self.items
    }

    /// `SetRect(x, y, w, h)` (BaseItem.h:146).
    pub fn set_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.pos = Point { x, y };
        self.size = Size { w, h };
    }
    /// `AddItem(...)`: item добавлен в holder (здесь — запись порядка).
    pub fn add_item(&mut self, item: HolderItem) {
        self.items.push(item);
    }

    /// `IsVisible()`: `CMenuBaseWindow::IsVisible` (BaseWindow.cpp:75-78) =
    /// `CWindowStack::IsVisible(this)` (WindowSystem.cpp:61-74): окно обязано
    /// быть в стеке и не иметь `QMF_HIDDEN` (исключение «Current виден даже
    /// с HIDDEN» здесь не моделируется — стаб без настоящего стека).
    pub fn is_visible(&self) -> bool {
        self.on_stack && self.flags & QMF_HIDDEN == 0
    }
    /// `Show()`: `m_pStack->Add(this)` (BaseWindow.cpp:36) + `iFlags &=
    /// ~QMF_HIDDEN` (BaseItem.h:78). Стаб базы без Init/VidInit/транзишена.
    pub fn show(&mut self) {
        self.on_stack = true;
        self.flags &= !QMF_HIDDEN;
    }
    /// `Hide()`: `m_pStack->Remove(this)` (BaseWindow.cpp:71) + `iFlags |=
    /// QMF_HIDDEN` (BaseItem.h:83). Стаб базы без транзишена/звука.
    pub fn hide(&mut self) {
        self.on_stack = false;
        self.flags |= QMF_HIDDEN;
    }
    /// `SetVisibility(show)` (BaseItem.h:99-103).
    pub fn set_visibility(&mut self, show: bool) {
        if show {
            self.show();
        } else {
            self.hide();
        }
    }
    /// `ToggleVisibility()` (BaseItem.h:92-96).
    pub fn toggle_visibility(&mut self) {
        if self.is_visible() {
            self.hide();
        } else {
            self.show();
        }
    }

    /// `CalcPosition()` — стаб: `m_scPos = pos`
    /// (реально: масштабирование + wrap отрицательных координат,
    /// BaseItem.cpp:154-169; см. NEEDS).
    pub fn calc_position(&mut self) {
        self.scaled_pos = self.pos;
    }
    /// `CalcSizes()` — стаб: `m_scSize = size`.
    pub fn calc_sizes(&mut self) {
        self.scaled_size = self.size;
    }
}

/// C++-имя базового класса (для traceability при интеграции).
pub type CMenuBaseWindow = MenuBaseWindow;

// ---------------------------------------------------------------------------
// Backend-шов: движок и глобалы GUI
// ---------------------------------------------------------------------------

/// Окружение движка/глобалов для [`MenuYesNoMessageBox`].
///
/// В C++ это `UI_FillRect` + `gpGlobals->scrWidth/scrHeight` в `Draw`,
/// `uiPromptBgColor` в `_Init`, `uiStatic.width/xOffset/yOffset` и макрос
/// `DLG_X` в `_VidInit`, `BaseClass::KeyDown`/`BaseClass::Draw`,
/// `EngFuncs::CmdArgv(1)`, `UI_IsVisible`, `UI_Main_Menu`,
/// `UI_SetActiveMenu` в `UI_ShowMessageBox`.
/// Все методы имеют дефолт-заглушки, чтобы голый `NoopYesNoBackend` собирался;
/// поведение заглушек — не поведение движка (см. NEEDS).
pub trait YesNoBackend {
    /// `UI_FillRect(x, y, w, h, color)`.
    fn fill_rect(&mut self, _x: i32, _y: i32, _w: i32, _h: i32, _color: u32) {}

    /// `gpGlobals->scrWidth/scrHeight`.
    fn screen_size(&self) -> (i32, i32) {
        (0, 0)
    }

    /// `CMenuBaseWindow::Draw()` (`BaseClass::Draw`, BaseWindow.cpp:116-129).
    fn base_draw(&mut self) {}

    /// `CMenuBaseWindow::KeyDown(key)` (`BaseClass::KeyDown`, BaseWindow.cpp:93-106).
    fn base_key_down(&mut self, _key: i32) -> bool {
        false
    }

    /// Глобал `uiPromptBgColor` (BaseMenu.h:148; дефолт BaseMenu.cpp:69).
    fn prompt_bg_color(&self) -> u32 {
        DEFAULT_PROMPT_BG_COLOR
    }

    /// `uiStatic.width` (для `DLG_X`, BaseMenu.h:134).
    fn ui_width(&self) -> i32 {
        640
    }
    /// `uiStatic.xOffset` (BaseMenu.h:122).
    fn ui_x_offset(&self) -> i32 {
        0
    }
    /// `uiStatic.yOffset` (BaseMenu.h:122).
    fn ui_y_offset(&self) -> i32 {
        0
    }

    /// `EngFuncs::CmdArgv(index)` — здесь owned копия (в C — `const char*`).
    fn cmd_argv(&self, _index: i32) -> String {
        String::new()
    }

    /// `UI_IsVisible()` (Utils.h:63): меню активно.
    fn ui_is_visible(&self) -> bool {
        false
    }
    /// `UI_Main_Menu()` (BaseMenu.h:243).
    fn ui_main_menu(&mut self) {}
    /// `UI_SetActiveMenu(fActive)` (Utils.h:56).
    fn ui_set_active_menu(&mut self, _active: i32) {}
}

/// Пустой backend: одни дефолты трейта. `base_key_down == false` и
/// `screen_size == (0,0)` — заглушки, а не поведение базы/движка.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoopYesNoBackend;

impl YesNoBackend for NoopYesNoBackend {}

// ---------------------------------------------------------------------------
// CMenuYesNoMessageBox (YesNoMessageBox.h:25-63, YesNoMessageBox.cpp:25-263)
// ---------------------------------------------------------------------------

/// `typedef CMenuBaseWindow BaseClass;` (YesNoMessageBox.h:28).
pub type BaseClass = MenuBaseWindow;

/// Подсветка выбора (YesNoMessageBox.h:38-43).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum EHighlight {
    /// `NO_HIGHLIGHT = 0`.
    #[default]
    NoHighlight = 0,
    /// `HIGHLIGHT_YES = 1`.
    HighlightYes = 1,
    /// `HIGHLIGHT_NO = 2`.
    HighlightNo = 2,
}

/// `class CMenuYesNoMessageBox : public CMenuBaseWindow` (YesNoMessageBox.h:25).
///
/// Композиция вместо наследования: `base` — базовый подобъект;
/// `dlg_message`/`yes`/`no` — private-члены оригинала (доступ только
/// геттерами здесь); `on_positive`/`on_negative`/`auto_hide` — public, как в C++.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuYesNoMessageBox {
    /// Базовый подобъект `CMenuBaseWindow` (`BaseClass`).
    base: MenuBaseWindow,
    /// `dlgMessage1` (private, YesNoMessageBox.h:58) — текст сообщения.
    dlg_message: MenuAction,
    /// `yes` (private, h:59).
    yes: MenuPicButton,
    /// `no` (private, h:60).
    no: MenuPicButton,
    /// `m_bSetYes` (private, h:61): `SetPositiveButton` уже звали явно.
    set_yes: bool,
    /// `m_bSetNo` (private, h:61).
    set_no: bool,
    /// `m_bIsAlert` (private, h:62): одиночная Ok-кнопка вместо Yes/No.
    is_alert: bool,
    /// Гард `CMenuItemsHolder::Init` (`m_bInit`/`WasInit`, ItemsHolder.cpp:262-274):
    /// `_Init` выполняется только один раз при первом `Init`/`Show`.
    was_init: bool,

    /// `onPositive` (public, h:49) — срабатывает при отпускании yes.
    pub on_positive: EventCallback,
    /// `onNegative` (public, h:50) — при отпускании no и на Escape.
    pub on_negative: EventCallback,
    /// `bAutoHide` (public, h:54): прятать диалог перед callback'ом кнопки.
    pub auto_hide: bool,
}

impl MenuYesNoMessageBox {
    /// `CMenuYesNoMessageBox(bool alert = false)` (cpp:25-67) дословно:
    /// база создаётся с именем `"YesNoMessageBox"`, `bAutoHide = true`,
    /// `iFlags |= QMF_DIALOG`, `dlgMessage1` = INACTIVE|DROPSHADOW + QM_TOP,
    /// yes в x=298 (alert) или 188, no в x=338 (y=204, 120x40 в обоих),
    /// транзишены кнопок выключены, в конце `szName` перезаписывается
    /// в `"CMenuYesNoMessageBox"`.
    ///
    /// Обработчики `yes.onReleased`/`no.onReleased` из оригинала
    /// (cpp:43-61, `pExtra = this`, тело — Hide-if-autoHide + callback)
    /// представлены методами [`Self::release_yes`]/[`Self::release_no`].
    pub fn new(alert: bool) -> Self {
        let mut base = MenuBaseWindow::new("YesNoMessageBox");
        base.add_flags(QMF_DIALOG); // iFlags |= QMF_DIALOG;

        let mut dlg_message = MenuAction::new();
        dlg_message.set_flags(QMF_INACTIVE | QMF_DROPSHADOW);
        dlg_message.set_text_alignment(QM_TOP);

        let mut yes = MenuPicButton::new();
        if alert {
            yes.set_rect(298, 204, UI_BUTTONS_WIDTH / 2, UI_BUTTONS_HEIGHT);
        } else {
            yes.set_rect(188, 204, UI_BUTTONS_WIDTH / 2, UI_BUTTONS_HEIGHT);
        }
        let mut no = MenuPicButton::new();
        no.set_rect(338, 204, UI_BUTTONS_WIDTH / 2, UI_BUTTONS_HEIGHT);

        // yes.onReleased.pExtra = no.onReleased.pExtra = this; (cpp:43)
        // — в этом порте extra не хранится, см. release_yes/release_no.
        yes.set_enable_transitions(false);
        no.set_enable_transitions(false);

        let mut this = Self {
            base,
            dlg_message,
            yes,
            no,
            set_yes: false,
            set_no: false,
            is_alert: alert,
            was_init: false,
            on_positive: EventCallback::Empty,
            on_negative: EventCallback::Empty,
            auto_hide: true,
        };
        // m_bSetYes = m_bSetNo = false; m_bIsAlert = alert; (cpp:63-64 — уже так)
        this.base.set_name("CMenuYesNoMessageBox"); // szName = "CMenuYesNoMessageBox"; (cpp:66)
        this
    }

    /// `CMenuYesNoMessageBox()` с `alert = false` (дефолт заголовка h:29).
    pub fn new_non_alert() -> Self {
        Self::new(false)
    }

    // --- доступ к подобъектам/полям ---------------------------------------

    /// Базовый подобъект (`BaseClass`).
    pub fn base(&self) -> &MenuBaseWindow {
        &self.base
    }
    /// Базовый подобъект (изменяемый).
    pub fn base_mut(&mut self) -> &mut MenuBaseWindow {
        &mut self.base
    }
    /// `szName` окна (после ctor — `"CMenuYesNoMessageBox"`).
    pub fn name(&self) -> &str {
        self.base.name()
    }
    /// `iFlags` окна.
    pub fn flags(&self) -> u32 {
        self.base.flags()
    }
    /// `m_bIsAlert`.
    pub fn is_alert(&self) -> bool {
        self.is_alert
    }
    /// `m_bSetYes`.
    pub fn is_set_yes(&self) -> bool {
        self.set_yes
    }
    /// `m_bSetNo`.
    pub fn is_set_no(&self) -> bool {
        self.set_no
    }
    /// `WasInit()` гарда Init (ItemsHolder.cpp:264) — `_Init` уже выполнялся.
    pub fn was_init(&self) -> bool {
        self.was_init
    }
    /// `dlgMessage1`.
    pub fn dlg_message(&self) -> &MenuAction {
        &self.dlg_message
    }
    /// `dlgMessage1` (изменяемый).
    pub fn dlg_message_mut(&mut self) -> &mut MenuAction {
        &mut self.dlg_message
    }
    /// Текст сообщения = `dlgMessage1.szName`.
    pub fn message(&self) -> &str {
        self.dlg_message.name()
    }
    /// `yes`.
    pub fn yes(&self) -> &MenuPicButton {
        &self.yes
    }
    /// `yes` (изменяемый; напр. `yes.SetCoord(200, 204)` в cpp:249).
    pub fn yes_mut(&mut self) -> &mut MenuPicButton {
        &mut self.yes
    }
    /// `no`.
    pub fn no(&self) -> &MenuPicButton {
        &self.no
    }
    /// `no` (изменяемый).
    pub fn no_mut(&mut self) -> &mut MenuPicButton {
        &mut self.no
    }

    // --- видимость (стаб базы, см. MenuBaseWindow) -------------------------

    /// `Show()` стаба базы: в стек окон + снять `QMF_HIDDEN`.
    /// Реальный `CMenuBaseWindow::Show` зовёт Init/VidInit и ставит в стек;
    /// здесь цепочку Init/VidInit при показе выполняет `ui_show_message_box`,
    /// а при интеграции с настоящей базой её вернёт базовый Show (NEEDS).
    pub fn show(&mut self) {
        self.base.show();
    }
    /// `Hide()` стаба базы: из стека окон + поставить `QMF_HIDDEN`.
    pub fn hide(&mut self) {
        self.base.hide();
    }
    /// `IsVisible()` стаба базы: в стеке и без `QMF_HIDDEN`
    /// (`CWindowStack::IsVisible`, WindowSystem.cpp:61-74).
    pub fn is_visible(&self) -> bool {
        self.base.is_visible()
    }
    /// `ToggleVisibility()` (BaseItem.h:92-96) через подобъект базы.
    pub fn toggle_visibility(&mut self) {
        self.base.toggle_visibility();
    }
    /// `SetVisibility(show)` (BaseItem.h:99-103).
    pub fn set_visibility(&mut self, show: bool) {
        self.base.set_visibility(show);
    }

    // --- Init / VidInit -----------------------------------------------------

    /// `CMenuItemsHolder::Init()` (ItemsHolder.cpp:262-274): `_Init`
    /// выполняется ровно один раз (гард `WasInit`).
    pub fn init<B: YesNoBackend>(&mut self, backend: &B) {
        if !self.was_init {
            self.was_init = true;
            self.init_items(backend);
        }
    }

    /// `void _Init() override` (cpp:74-97) дословно:
    /// дефолтные Ok/Cancel, если кнопки не заданы явно; пустые callback'и
    /// заменяются на `NoopCb`; фону — `bForceColor` + `uiPromptBgColor`;
    /// item'ы добавляются в порядке background, dlgMessage1, yes и
    /// (только не-alert) no.
    pub fn init_items<B: YesNoBackend>(&mut self, backend: &B) {
        if !self.set_yes {
            self.set_positive_button("Ok", EDefaultBtns::Ok, 0);
        }

        if !self.set_no {
            self.set_negative_button("Cancel", EDefaultBtns::Cancel, 0);
        }

        if !self.on_negative.is_set() {
            self.on_negative = EventCallback::Noop;
        }

        if !self.on_positive.is_set() {
            self.on_positive = EventCallback::Noop;
        }

        self.base.background.force_color = true; // background.bForceColor = true;
        self.base.background.color_base = backend.prompt_bg_color();

        self.base.add_item(HolderItem::Background);
        self.base.add_item(HolderItem::Message);
        self.base.add_item(HolderItem::Yes);

        // alert dialog has single OK button
        if !self.is_alert {
            self.base.add_item(HolderItem::No);
        }
    }

    /// `void _VidInit() override` (cpp:104-115) дословно:
    /// `SetRect(DLG_X + 192, 256, 640, 256)`, сдвиг на `uiStatic` offsets,
    /// `CalcPosition()`/`CalcSizes()`, сообщение в (0, 24, 640, 232)
    /// с `QM_DEFAULTFONT`. `DLG_X = (uiStatic.width - 640) / 2 - 192`
    /// (BaseMenu.h:134); деление — trunc toward zero, как в C++ и в Rust для i32.
    /// В отличие от `_Init`, гарда нет: `_VidInit` зовётся при каждом Show.
    pub fn vid_init<B: YesNoBackend>(&mut self, backend: &B) {
        let dlg_x = (backend.ui_width() - 640) / 2 - 192;
        self.base.set_rect(dlg_x + 192, 256, 640, 256);
        self.base.pos.x += backend.ui_x_offset();
        self.base.pos.y += backend.ui_y_offset();
        self.base.calc_position();
        self.base.calc_sizes();

        self.dlg_message.set_rect(0, 24, 640, 256 - 24);
        self.dlg_message.set_char_size(QM_DEFAULTFONT);
    }

    // --- Draw / Key ---------------------------------------------------------

    /// `void Draw() override` (cpp:122-126): сначала полноэкранное
    /// затемнение `UI_FillRect(0, 0, scrWidth, scrHeight, 0x40000000)`,
    /// затем `CMenuBaseWindow::Draw()`.
    pub fn draw<B: YesNoBackend>(&mut self, backend: &mut B) {
        let (scr_width, scr_height) = backend.screen_size();
        backend.fill_rect(0, 0, scr_width, scr_height, DIM_FILL_COLOR);
        backend.base_draw();
    }

    /// `bool KeyDown(int key) override` (cpp:133-144): Escape ->
    /// `Hide()`, `onNegative(this)`, возврат `true`; иначе —
    /// `BaseClass::KeyDown(key)` как есть.
    pub fn key_down<B: YesNoBackend>(&mut self, backend: &mut B, key: i32) -> bool {
        if is_escape(key) {
            self.hide();
            let on_negative = self.on_negative;
            on_negative.call_on(self);
            return true;
        }

        backend.base_key_down(key)
    }

    // --- Настройка сообщения и кнопок ---------------------------------------

    /// `SetMessage(msg)`: `dlgMessage1.szName = msg` (cpp:151-154).
    pub fn set_message(&mut self, msg: &str) {
        self.dlg_message.set_name(msg);
    }

    /// `SetPositiveButton(msg, buttonPic, extrawidth = 0)` (cpp:161-167):
    /// x = (alert ? 298 : 188) - extrawidth/2, ширина = 120 + extrawidth.
    pub fn set_positive_button(&mut self, msg: &str, button_pic: EDefaultBtns, extrawidth: i32) {
        self.set_yes = true;
        self.yes.set_name(msg);
        self.yes.set_picture(button_pic);
        self.yes.set_rect(
            (if self.is_alert { 298 } else { 188 }) - extrawidth / 2,
            204,
            UI_BUTTONS_WIDTH / 2 + extrawidth,
            UI_BUTTONS_HEIGHT,
        );
    }

    /// `SetNegativeButton(msg, buttonPic, extrawidth = 0)` (cpp:174-180):
    /// x = 338 + extrawidth/2, ширина = 120 + extrawidth.
    pub fn set_negative_button(&mut self, msg: &str, button_pic: EDefaultBtns, extrawidth: i32) {
        self.set_no = true;
        self.no.set_name(msg);
        self.no.set_picture(button_pic);
        self.no.set_rect(
            338 + extrawidth / 2,
            204,
            UI_BUTTONS_WIDTH / 2 + extrawidth,
            UI_BUTTONS_HEIGHT,
        );
    }

    /// `HighlightChoice(ch)` (cpp:187-198): NO_HIGHLIGHT гасит обе кнопки,
    /// иначе пульсирует только выбранная. Поле `no.bPulse` ставится даже
    /// у alert-диалога, где кнопка не добавляется в holder — как в C++.
    pub fn highlight_choice(&mut self, choice: EHighlight) {
        if choice == EHighlight::NoHighlight {
            self.yes.set_pulse(false);
            self.no.set_pulse(false);
        } else {
            self.yes.set_pulse(choice == EHighlight::HighlightYes);
            self.no.set_pulse(choice == EHighlight::HighlightNo);
        }
    }

    // --- Обработчики отпускания кнопок (cpp:46-61) ---------------------------

    /// Тело `yes.onReleased` (SET_EVENT_MULTI, cpp:46-53):
    /// если `bAutoHide` — `Hide()`, затем `onPositive(this)`.
    pub fn release_yes(&mut self) {
        if self.auto_hide {
            self.hide();
        }
        let on_positive = self.on_positive;
        on_positive.call_on(self);
    }

    /// Тело `no.onReleased` (SET_EVENT_MULTI, cpp:55-61):
    /// если `bAutoHide` — `Hide()`, затем `onNegative(this)`.
    pub fn release_no(&mut self) {
        if self.auto_hide {
            self.hide();
        }
        let on_negative = self.on_negative;
        on_negative.call_on(self);
    }

    // --- Open-событие ---------------------------------------------------------

    /// `MakeOpenEvent()`: `CEventCallback(OpenCb, this)` (cpp:200-203).
    ///
    /// В C++ extra-указатель на этот бокс хранится в самом callback'е;
    /// здесь безопасной копии указателя нет, поэтому [`EventCallback::OpenCb`]
    /// при `call_on(target)` тогглит `target` — вызывающий обязан передать
    /// тот же бокс, который создал событие (см. NEEDS).
    pub fn make_open_event(&self) -> EventCallback {
        EventCallback::OpenCb
    }

    /// `static void OpenCb(CMenuBaseItem*, void *pExtra)` (cpp:211-214):
    /// делегирует в `ToggleInactiveInternalCb(pExtra, NULL)`.
    pub fn open_cb(target: &mut MenuYesNoMessageBox) {
        toggle_inactive_internal_cb(target);
    }
}

impl Default for MenuYesNoMessageBox {
    /// Как `CMenuYesNoMessageBox()` без аргумента: `alert = false`.
    fn default() -> Self {
        Self::new(false)
    }
}

/// C++-имя класса (для traceability при интеграции).
pub type CMenuYesNoMessageBox = MenuYesNoMessageBox;

/// `static void ToggleInactiveInternalCb(CMenuBaseItem *pSelf, void*)`
/// (cpp:221-224): `pSelf->ToggleVisibility()`. Цель — extra-бокс
/// (в `OpenCb` это указатель из `pExtra`, не сам эмиттер события).
pub fn toggle_inactive_internal_cb(target: &mut MenuYesNoMessageBox) {
    target.toggle_visibility();
}

// ---------------------------------------------------------------------------
// UI_ShowMessageBox (cpp:226-263) + статики команды menu_showmessagebox
// ---------------------------------------------------------------------------

/// `UI_InputDevices_Menu()` (BaseMenu.h:277, InputDevices.cpp:146) —
/// dedup-заглушка для присваивания в `onNegative` (cpp:248).
/// integrator: заменить реальным портом меню устройств ввода (свой батч);
/// в standalone-крейте это no-op и его вызов из callback ничем не наблюдаем.
pub fn ui_input_devices_menu() {}

/// Состояние статиков `UI_ShowMessageBox` (cpp:228-258):
/// `static char msg[1024]`, `static CMenuYesNoMessageBox msgBox(true)`,
/// `static CMenuYesNoMessageBox msgBoxInputDev(false)` и `static bool init`.
/// В Rust статики заменены явной структурой состояния, которую держит
/// интегратор/команда; поведение веток — один в один (см. `ui_show_message_box`).
#[derive(Clone, Debug, PartialEq)]
pub struct ShowMessageBoxState {
    /// Статичный alert-бокс `msgBox(true)` (cpp:229).
    alert_box: MenuYesNoMessageBox,
    /// Статичный input-devices-бокс `msgBoxInputDev(false)` (cpp:241).
    input_dev_box: MenuYesNoMessageBox,
    /// `static bool init` (cpp:242): одноразовая настройка input-dev-бокса.
    input_dev_init: bool,
    /// `static char msg[1024]` (cpp:228) — обрезанный `CmdArgv(1)`.
    msg: String,
}

impl ShowMessageBoxState {
    /// Статики в исходном состоянии: оба бокса сконструированы, init ещё не было.
    pub fn new() -> Self {
        Self {
            alert_box: MenuYesNoMessageBox::new(true),
            input_dev_box: MenuYesNoMessageBox::new(false),
            input_dev_init: false,
            msg: String::new(),
        }
    }

    /// Статичный alert-бокс.
    pub fn alert_box(&self) -> &MenuYesNoMessageBox {
        &self.alert_box
    }
    /// Статичный alert-бокс (изменяемый).
    pub fn alert_box_mut(&mut self) -> &mut MenuYesNoMessageBox {
        &mut self.alert_box
    }
    /// Статичный input-devices-бокс.
    pub fn input_dev_box(&self) -> &MenuYesNoMessageBox {
        &self.input_dev_box
    }
    /// Статичный input-devices-бокс (изменяемый).
    pub fn input_dev_box_mut(&mut self) -> &mut MenuYesNoMessageBox {
        &mut self.input_dev_box
    }
    /// Флаг одноразовой настройки input-dev-бокса (`static bool init`).
    pub fn input_dev_init(&self) -> bool {
        self.input_dev_init
    }
    /// Буфер `msg` (обрезанный CmdArgv(1) последнего вызова).
    pub fn msg(&self) -> &str {
        &self.msg
    }
}

impl Default for ShowMessageBoxState {
    fn default() -> Self {
        Self::new()
    }
}

/// `Q_strncpy(msg, src, sizeof msg)` в буфер на `MESSAGE_BUFFER_SIZE` байт:
/// копируется максимум `size - 1` байт (плюс терминальный NUL).
/// C режет по байтам; здесь режем по границам char (для ASCII — идентично).
fn q_strncpy_buffer(src: &str, capacity: usize) -> String {
    if capacity == 0 {
        return String::new();
    }
    let max_bytes = capacity - 1;
    let mut out = String::new();
    for ch in src.chars() {
        if out.len() + ch.len_utf8() > max_bytes {
            break;
        }
        out.push(ch);
    }
    out
}

/// `CMenuYesNoMessageBox::UI_ShowMessageBox()` (cpp:226-263), дословно по веткам:
///
/// 1. `msg = CmdArgv(1)` обрезанный до 1023 байт (`Q_strncpy` в `char[1024]`).
/// 2. Если меню невидимо: `UI_Main_Menu()` + `UI_SetActiveMenu(TRUE)`.
/// 3. Если в msg есть `"m_ignore"`, `"touch_enable"` или `"joy_enable"`
///    (`strstr`): одноразово настроить input-dev-бокс — Ok(+100) /
///    Config(-20), `onNegative = UI_InputDevices_Menu`, yes в (200, 204);
///    затем `SetMessage(msg)`, `Show()`, и снова `yes.SetCoord(200, 204)`; return.
/// 4. Иначе: alert-бокс `SetMessage(msg)`, `Show()`.
///
/// `Show()` реального окна зовёт Init/VidInit (BaseWindow.cpp:31-35) —
/// в порте эта цепочка развёрнута явно (`init` с гардом + `vid_init`),
/// потому что стаб базы [`MenuYesNoMessageBox::show`] только ставит видимость.
/// `ADD_COMMAND(menu_showmessagebox, ...)` (cpp:263) — за интегратором,
/// имя команды — [`SHOW_MESSAGE_BOX_COMMAND`].
pub fn ui_show_message_box<B: YesNoBackend>(backend: &mut B, state: &mut ShowMessageBoxState) {
    let argv1 = backend.cmd_argv(1);
    let msg = q_strncpy_buffer(&argv1, MESSAGE_BUFFER_SIZE);
    state.msg = msg.clone();

    if !backend.ui_is_visible() {
        backend.ui_main_menu();
        backend.ui_set_active_menu(TRUE);
    }

    if msg.contains("m_ignore") || msg.contains("touch_enable") || msg.contains("joy_enable") {
        if !state.input_dev_init {
            state
                .input_dev_box
                .set_positive_button("Ok", EDefaultBtns::Ok, 100);
            state
                .input_dev_box
                .set_negative_button("Config", EDefaultBtns::Config, -20);
            state.input_dev_box.on_negative = EventCallback::Void(ui_input_devices_menu);
            state.input_dev_box.yes_mut().set_coord(200, 204);

            state.input_dev_init = true;
        }

        state.input_dev_box.set_message(&msg);
        // C++ Show() -> Init()/VidInit() окна (BaseWindow.cpp:33-34).
        state.input_dev_box.init(backend);
        state.input_dev_box.vid_init(backend);
        state.input_dev_box.show();
        state.input_dev_box.yes_mut().set_coord(200, 204);
        return;
    }

    state.alert_box.set_message(&msg);
    // C++ Show() -> Init()/VidInit() окна (BaseWindow.cpp:33-34).
    state.alert_box.init(backend);
    state.alert_box.vid_init(backend);
    state.alert_box.show();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    /// Записывающий backend: порядок/аргументы швов движка и глобалов.
    struct Rec {
        events: Vec<String>,
        argv: String,
        visible: bool,
        base_result: bool,
        width: i32,
        prompt: u32,
        x_offset: i32,
        y_offset: i32,
        screen: (i32, i32),
    }

    impl Rec {
        fn new(argv: &str) -> Self {
            Self {
                events: Vec::new(),
                argv: argv.to_string(),
                visible: false,
                base_result: false,
                width: 1024,
                prompt: 0xFF11_2233,
                x_offset: 10,
                y_offset: 5,
                screen: (800, 600),
            }
        }
    }

    impl YesNoBackend for Rec {
        fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32) {
            self.events.push(format!("fill_rect({x},{y},{w},{h},0x{color:08x})"));
        }
        fn screen_size(&self) -> (i32, i32) {
            self.screen
        }
        fn base_draw(&mut self) {
            self.events.push("base_draw".to_string());
        }
        fn base_key_down(&mut self, key: i32) -> bool {
            self.events.push(format!("base_key_down({key})"));
            self.base_result
        }
        fn prompt_bg_color(&self) -> u32 {
            self.prompt
        }
        fn ui_width(&self) -> i32 {
            self.width
        }
        fn ui_x_offset(&self) -> i32 {
            self.x_offset
        }
        fn ui_y_offset(&self) -> i32 {
            self.y_offset
        }
        fn cmd_argv(&self, index: i32) -> String {
            self.events_arg(index);
            self.argv.clone()
        }
        fn ui_is_visible(&self) -> bool {
            self.visible
        }
        fn ui_main_menu(&mut self) {
            self.events.push("ui_main_menu".to_string());
        }
        fn ui_set_active_menu(&mut self, active: i32) {
            self.events.push(format!("ui_set_active_menu({active})"));
        }
    }

    impl Rec {
        fn events_arg(&self, _index: i32) {}
    }

    // Callback-фишки: fn-указатели не захватывают среду, поэтому маркером
    // служит состояние самого бокса (pulse/видимость).

    /// Пульс + повторный Show: доказывает, что Hide был ДО callback'а.
    fn pulse_and_show(b: &mut MenuYesNoMessageBox) {
        b.yes_mut().set_pulse(true);
        b.show();
    }
    /// Пульс на no-кнопке (виден только факт вызова).
    fn pulse_no(b: &mut MenuYesNoMessageBox) {
        b.no_mut().set_pulse(true);
    }
    fn preset_cb(_b: &mut MenuYesNoMessageBox) {}

    static VOID_HIT: AtomicBool = AtomicBool::new(false);
    fn void_hit() {
        VOID_HIT.store(true, Ordering::SeqCst);
    }

    #[test]
    fn ctor_alert_true() {
        let b = MenuYesNoMessageBox::new(true);
        // База создана как "YesNoMessageBox", в конце ctor перезаписана (cpp:25,66).
        assert_eq!(b.name(), "CMenuYesNoMessageBox");
        assert_eq!(b.flags(), QMF_DIALOG);
        // Свежий бокс не в стеке окон — невидим, хотя QMF_HIDDEN не стоит
        // (BaseWindow.cpp:75-78; WindowSystem.cpp:61-74).
        assert!(!b.is_visible());
        assert!(b.auto_hide);
        assert!(b.is_alert);
        assert!(!b.is_set_yes() && !b.is_set_no());
        assert!(!b.on_positive.is_set() && !b.on_negative.is_set());
        assert_eq!(b.yes().rect(), Rect::new(298, 204, 120, 40));
        assert_eq!(b.no().rect(), Rect::new(338, 204, 120, 40));
        assert!(!b.yes().enable_transitions() && !b.no().enable_transitions());
        assert!(!b.yes().pulse() && !b.no().pulse());
        assert_eq!(b.yes().picture(), None);
        let d = b.dlg_message();
        assert_eq!(d.flags(), QMF_INACTIVE | QMF_DROPSHADOW);
        assert_eq!(d.text_alignment(), QM_TOP);
    }

    #[test]
    fn ctor_default_is_non_alert_yes_at_188() {
        let b = MenuYesNoMessageBox::default();
        assert!(!b.is_alert);
        assert_eq!(b, MenuYesNoMessageBox::new(false));
        assert_eq!(b, MenuYesNoMessageBox::new_non_alert());
        assert_eq!(b.yes().rect(), Rect::new(188, 204, 120, 40));
        assert_eq!(b.no().rect(), Rect::new(338, 204, 120, 40));
        // Кнопки PicButton по ctor'у: size 240x40 до SetRect — здесь уже SetRect.
        assert_eq!(b.yes().name(), "");
    }

    #[test]
    fn init_installs_ok_cancel_noop_bg_and_items() {
        let rec = Rec::new("");
        let mut b = MenuYesNoMessageBox::new(false);
        b.init(&rec);
        assert!(b.was_init());
        assert!(b.is_set_yes() && b.is_set_no());
        assert_eq!(b.yes().name(), "Ok");
        assert_eq!(b.yes().picture(), Some(EDefaultBtns::Ok));
        assert_eq!(b.yes().rect(), Rect::new(188, 204, 120, 40));
        assert_eq!(b.no().name(), "Cancel");
        assert_eq!(b.no().picture(), Some(EDefaultBtns::Cancel));
        assert_eq!(b.no().rect(), Rect::new(338, 204, 120, 40));
        assert_eq!(b.on_positive, EventCallback::Noop);
        assert_eq!(b.on_negative, EventCallback::Noop);
        assert!(b.base().background().force_color);
        assert_eq!(b.base().background().color_base, 0xFF11_2233);
        assert_eq!(
            b.base().items(),
            [
                HolderItem::Background,
                HolderItem::Message,
                HolderItem::Yes,
                HolderItem::No
            ]
        );
    }

    #[test]
    fn init_alert_has_no_no_item_but_defaults_both_buttons() {
        let rec = Rec::new("");
        let mut b = MenuYesNoMessageBox::new(true);
        b.init(&rec);
        // _Init ставит дефолты обеим кнопкам, но no в holder не добавляется.
        assert_eq!(b.no().name(), "Cancel");
        assert_eq!(
            b.base().items(),
            [HolderItem::Background, HolderItem::Message, HolderItem::Yes]
        );
        assert_eq!(b.yes().rect(), Rect::new(298, 204, 120, 40));
    }

    #[test]
    fn init_preserves_preset_buttons_and_callbacks_and_is_guarded() {
        let rec = Rec::new("");
        let mut b = MenuYesNoMessageBox::new(false);
        b.set_positive_button("Yeah", EDefaultBtns::Done, 100);
        b.set_negative_button("Config", EDefaultBtns::Config, -20);
        b.on_positive = EventCallback::Extra(preset_cb);
        b.on_negative = EventCallback::Extra(pulse_no);
        b.init(&rec);
        // Предзаданные кнопки/callback'и не перезаписаны дефолтами/Noop.
        assert_eq!(b.yes().name(), "Yeah");
        assert_eq!(b.yes().rect(), Rect::new(188 - 50, 204, 220, 40));
        assert_eq!(b.no().name(), "Config");
        assert_eq!(b.no().rect(), Rect::new(338 - 10, 204, 100, 40));
        assert_eq!(b.on_positive, EventCallback::Extra(preset_cb));
        assert_eq!(b.on_negative, EventCallback::Extra(pulse_no));
        // Второй init — гард ItemsHolder::Init: item'ы не дублируются.
        b.init(&rec);
        assert_eq!(b.base().items().len(), 4);
    }

    #[test]
    fn vid_init_places_dialog_and_message() {
        let mut rec = Rec::new(""); // width=1024, offsets=(10,5)
        let mut b = MenuYesNoMessageBox::new(false);
        b.vid_init(&rec);
        // DLG_X = (1024-640)/2 - 192 = 0; SetRect(0+192, 256, 640, 256);
        // pos += (10, 5) -> (202, 261); CalcPosition/CalcSizes стаба: scaled = pos/size.
        assert_eq!(b.base().rect(), Rect::new(202, 261, 640, 256));
        assert_eq!(b.base().scaled_pos(), Point { x: 202, y: 261 });
        assert_eq!(b.base().scaled_size(), Size { w: 640, h: 256 });
        assert_eq!(b.dlg_message().rect(), Rect::new(0, 24, 640, 232));
        assert_eq!(b.dlg_message().char_size(), UI_MED_CHAR_HEIGHT);

        // width=640, offsets=0: DLG_X = -192, x = 0.
        rec.width = 640;
        rec.x_offset = 0;
        rec.y_offset = 0;
        b.vid_init(&rec);
        assert_eq!(b.base().rect(), Rect::new(0, 256, 640, 256));
    }

    #[test]
    fn set_buttons_extrawidth_math_including_odd_negative() {
        let mut b = MenuYesNoMessageBox::new(false);
        b.set_positive_button("Ok", EDefaultBtns::Ok, 100);
        assert_eq!(b.yes().rect(), Rect::new(138, 204, 220, 40));
        // -21/2 = -10 в trunc-делениb C++ (и Rust i32): x = 338 + (-10), w = 99.
        b.set_negative_button("Config", EDefaultBtns::Config, -21);
        assert_eq!(b.no().rect(), Rect::new(328, 204, 99, 40));
        assert!(b.is_set_yes() && b.is_set_no());
        assert_eq!(b.no().picture(), Some(EDefaultBtns::Config));
        // У alert-базы positive-база x=298.
        let mut a = MenuYesNoMessageBox::new(true);
        a.set_positive_button("Ok", EDefaultBtns::Ok, 0);
        assert_eq!(a.yes().rect(), Rect::new(298, 204, 120, 40));
    }

    #[test]
    fn highlight_choice_table() {
        let mut b = MenuYesNoMessageBox::new(false);
        b.highlight_choice(EHighlight::HighlightYes);
        assert!(b.yes().pulse() && !b.no().pulse());
        b.highlight_choice(EHighlight::HighlightNo);
        assert!(!b.yes().pulse() && b.no().pulse());
        b.highlight_choice(EHighlight::NoHighlight);
        assert!(!b.yes().pulse() && !b.no().pulse());
        // У alert no не в holder'е, но поле bPulse всё равно ставится (cpp:195-196).
        let mut a = MenuYesNoMessageBox::new(true);
        a.highlight_choice(EHighlight::HighlightNo);
        assert!(!a.yes().pulse() && a.no().pulse());
    }

    #[test]
    fn key_down_escape_hides_then_calls_negative_and_returns_true() {
        let mut rec = Rec::new("");
        let mut b = MenuYesNoMessageBox::new(false);
        b.on_negative = EventCallback::Extra(pulse_and_show);
        b.show();
        assert!(b.key_down(&mut rec, K_ESCAPE));
        // pulse_and_show повторно показал бокс — значит Hide был до callback'а,
        // а порядок Hide->onNegative в cpp:137-138 сохранён.
        assert!(b.yes().pulse());
        assert!(b.is_visible());
        // Базовый KeyDown в escape-ветке не зовётся.
        assert!(rec.events.is_empty());

        // K_B_BUTTON тоже Escape (FWGS-ветка IsEscape).
        b.hide();
        b.yes_mut().set_pulse(false);
        assert!(b.key_down(&mut rec, K_B_BUTTON));
        assert!(b.yes().pulse() && b.is_visible());
        assert!(rec.events.is_empty());
    }

    #[test]
    fn key_down_other_goes_to_base_verbatim() {
        let mut rec = Rec::new("");
        let mut b = MenuYesNoMessageBox::new(false);
        b.on_negative = EventCallback::Extra(pulse_no);
        b.show();
        rec.base_result = true;
        assert!(b.key_down(&mut rec, b'a' as i32));
        rec.base_result = false;
        assert!(!b.key_down(&mut rec, 0));
        assert_eq!(rec.events, ["base_key_down(97)", "base_key_down(0)"]);
        // Ни Hide, ни onNegative на обычном ключе не срабатывают.
        assert!(!b.no().pulse());
        assert!(b.is_visible());
    }

    #[test]
    fn release_yes_no_autohide_order_and_callbacks() {
        // autoHide=true: Hide ДО callback'а (pulse_and_show снова показывает).
        let mut b = MenuYesNoMessageBox::new(false);
        b.on_positive = EventCallback::Extra(pulse_and_show);
        b.on_negative = EventCallback::Extra(pulse_no);
        b.show();
        b.release_yes();
        assert!(b.yes().pulse() && b.is_visible());

        // autoHide=false: остаётся видимым, callback всё равно зовётся.
        let mut b2 = MenuYesNoMessageBox::new(false);
        b2.auto_hide = false;
        b2.on_negative = EventCallback::Extra(pulse_no);
        b2.show();
        b2.release_no();
        assert!(b2.no().pulse() && b2.is_visible());

        // После init callback'и — Noop: отпускание только прячет.
        let rec = Rec::new("");
        let mut b3 = MenuYesNoMessageBox::new(false);
        b3.init(&rec);
        b3.show();
        b3.release_yes();
        assert!(!b3.is_visible());
        assert!(!b3.yes().pulse());
    }

    #[test]
    fn void_callback_variant_invokes_without_target() {
        VOID_HIT.store(false, Ordering::SeqCst);
        let mut b = MenuYesNoMessageBox::new(false);
        b.on_negative = EventCallback::Void(void_hit);
        b.auto_hide = false;
        b.release_no();
        assert!(VOID_HIT.load(Ordering::SeqCst));
        assert!(EventCallback::Void(void_hit).is_set());
        assert!(!EventCallback::Empty.is_set());
        assert!(EventCallback::Noop.is_set());
    }

    #[test]
    fn make_open_event_toggles_visibility_both_ways() {
        let mut b = MenuYesNoMessageBox::new(false);
        let ev = b.make_open_event();
        assert_eq!(ev, EventCallback::OpenCb);
        assert!(ev.is_set());
        // Свежий бокс не в стеке окон — невидим (BaseWindow.cpp:75-78;
        // WindowSystem.cpp:61-74), первый ToggleVisibility его показывает.
        assert!(!b.is_visible());
        ev.call_on(&mut b);
        assert!(b.is_visible());
        ev.call_on(&mut b);
        assert!(!b.is_visible());
        // Статическая OpenCb — тот же toggle extra-бокса (cpp:211-224).
        MenuYesNoMessageBox::open_cb(&mut b);
        assert!(b.is_visible());
        toggle_inactive_internal_cb(&mut b);
        assert!(!b.is_visible());
    }

    #[test]
    fn draw_fills_dim_then_base_draw() {
        let mut rec = Rec::new("");
        let mut b = MenuYesNoMessageBox::new(false);
        b.draw(&mut rec);
        assert_eq!(
            rec.events,
            ["fill_rect(0,0,800,600,0x40000000)", "base_draw"]
        );
    }

    #[test]
    fn set_message_goes_to_dlg_message_name() {
        let mut b = MenuYesNoMessageBox::new(false);
        b.set_message("Are you sure?");
        assert_eq!(b.message(), "Are you sure?");
        assert_eq!(b.dlg_message().name(), "Are you sure?");
    }

    #[test]
    fn show_message_box_alert_branch() {
        let mut rec = Rec::new("hello world");
        let mut state = ShowMessageBoxState::new();
        ui_show_message_box(&mut rec, &mut state);
        // Меню было невидимо: Main_Menu, затем SetActiveMenu(TRUE=1) (cpp:233-237).
        assert_eq!(rec.events, ["ui_main_menu", "ui_set_active_menu(1)"]);
        assert_eq!(state.msg(), "hello world");
        let b = state.alert_box();
        assert_eq!(b.message(), "hello world");
        assert!(b.is_visible());
        // Show() в C++ тянет Init/VidInit: дефолты Ok и геометрия на месте.
        assert_eq!(b.yes().name(), "Ok");
        assert_eq!(b.base().rect(), Rect::new(202, 261, 640, 256));
        assert!(!state.input_dev_box().is_visible());
        assert!(!state.input_dev_init());

        // Второй вызов при видимом меню: Main/SetActive больше не зовутся,
        // Init не дублирует item'ы, сообщение обновляется.
        rec.events.clear();
        rec.visible = true;
        rec.argv = "second".to_string();
        ui_show_message_box(&mut rec, &mut state);
        assert!(rec.events.is_empty());
        assert_eq!(state.alert_box().message(), "second");
        // Alert-бокс: background/dlgMessage1/yes — без no (cpp:90-96),
        // повторный Init item'ы не дублирует.
        assert_eq!(state.alert_box().base().items().len(), 3);
    }

    #[test]
    fn show_message_box_input_devices_branch() {
        for trigger in ["m_ignore", "touch_enable", "joy_enable"] {
            let argv = format!("pre {trigger} post");
            let mut rec = Rec::new(&argv);
            rec.visible = true; // чтобы не мешался Main_Menu-шум
            let mut state = ShowMessageBoxState::new();
            ui_show_message_box(&mut rec, &mut state);
            assert!(state.input_dev_init(), "trigger={trigger}");
            let b = state.input_dev_box();
            assert_eq!(b.message(), argv);
            assert!(b.is_visible());
            // Одноразовая настройка (cpp:246-249), затем SetCoord(200,204) ещё раз (cpp:256):
            // ширина от +100 осталась, позиция перебита на 200.
            assert_eq!(b.yes().name(), "Ok");
            assert_eq!(b.yes().picture(), Some(EDefaultBtns::Ok));
            assert_eq!(b.yes().rect(), Rect::new(200, 204, 220, 40));
            assert_eq!(b.no().name(), "Config");
            assert_eq!(b.no().picture(), Some(EDefaultBtns::Config));
            assert_eq!(b.no().rect(), Rect::new(328, 204, 100, 40));
            assert_eq!(
                b.on_negative,
                EventCallback::Void(ui_input_devices_menu)
            );
            // Alert-бокс в этой ветке не показывается и не инициализируется.
            assert!(!state.alert_box().is_visible());
            assert_eq!(state.alert_box().message(), "");
        }
    }

    #[test]
    fn show_message_box_input_branch_second_call_keeps_setup_reapplies_coord() {
        let mut rec = Rec::new("m_ignore");
        rec.visible = true;
        let mut state = ShowMessageBoxState::new();
        ui_show_message_box(&mut rec, &mut state);
        // Портим yes.name и позицию — второй вызов init-пропускает, но SetCoord(200,204) в конце повторяется (cpp:249,256).
        state.input_dev_box_mut().yes_mut().set_name("Custom");
        state.input_dev_box_mut().yes_mut().set_coord(1, 2);
        rec.argv = "touch_enable again".to_string();
        ui_show_message_box(&mut rec, &mut state);
        let b = state.input_dev_box();
        assert_eq!(b.message(), "touch_enable again");
        assert_eq!(b.yes().name(), "Custom"); // одноразовый init не перезаписал
        assert_eq!(b.yes().rect(), Rect::new(200, 204, 220, 40));
        assert!(b.is_visible());
    }

    #[test]
    fn show_message_box_truncates_to_1023_bytes() {
        let long = "x".repeat(2000);
        let mut rec = Rec::new(&long);
        rec.visible = true;
        let mut state = ShowMessageBoxState::new();
        ui_show_message_box(&mut rec, &mut state);
        assert_eq!(state.msg().len(), 1023);
        assert_eq!(state.alert_box().message().len(), 1023);
    }

    #[test]
    fn enum_discriminants_match_c_tables() {
        assert_eq!(EDefaultBtns::Config as i32, 3);
        assert_eq!(EDefaultBtns::Cancel as i32, 14);
        assert_eq!(EDefaultBtns::Ok as i32, 22);
        assert_eq!(EDefaultBtns::ButtonCount as i32, 71);
        assert_eq!(EHighlight::NoHighlight as i32, 0);
        assert_eq!(EHighlight::HighlightYes as i32, 1);
        assert_eq!(EHighlight::HighlightNo as i32, 2);
        assert_eq!(EHighlight::default(), EHighlight::NoHighlight);
        assert_eq!(UI_BUTTONS_WIDTH / 2, 120);
        assert_eq!(SHOW_MESSAGE_BOX_COMMAND, "menu_showmessagebox");
    }

    #[test]
    fn is_escape_table_and_noop_backend() {
        assert!(is_escape(K_ESCAPE));
        assert!(is_escape(K_B_BUTTON));
        assert!(!is_escape(b'a' as i32));
        assert!(!is_escape(0));

        let mut noop = NoopYesNoBackend;
        let mut b = MenuYesNoMessageBox::new(false);
        b.init(&noop);
        assert_eq!(b.base().background().color_base, DEFAULT_PROMPT_BG_COLOR);
        b.show();
        // Escape через noop: Hide + NoopCb, возврат true.
        assert!(b.key_down(&mut noop, K_ESCAPE));
        assert!(!b.is_visible());
        // Обычный ключ у заглушки базы — false.
        assert!(!b.key_down(&mut noop, b'a' as i32));
        // cmd_argv заглушки — пусто: сообщение станет пустым, ветка alert.
        let mut state = ShowMessageBoxState::new();
        ui_show_message_box(&mut noop, &mut state);
        assert_eq!(state.alert_box().message(), "");
        assert!(state.alert_box().is_visible());
    }
}
