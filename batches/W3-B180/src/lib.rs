//! Порт `mainui/menus/ConnectionWarning.{h,cpp}` (`CMenuConnectionWarning`) в Rust.
//!
//! Standalone: package `w3_b180`, edition 2021, ноль зависимостей.
//! Наследования в Rust нет: [`CMenuConnectionWarning`] содержит базовый
//! подобъект [`MenuBaseWindow`] (`CMenuBaseWindow : CMenuBaseWindow` в C —
//! `BaseWindow.h`), а элементы (`done`/`options`/`normal`/`dsl`/`slowest`/
//! `title`/`message`) — локальные `dedup`-типы ниже.
//!
//! События (`SET_EVENT`/`SET_EVENT_MULTI`/`VoidCb` в `_Init`) не хранятся
//! как замыкания с захватом родителя: тела обработчиков — методы окна
//! (`normal_on_changed`/`dsl_on_changed`/`slowest_on_changed`/
//! `done_on_released`/`options_on_released`), вызываемые при срабатывании
//! соответствующего контрола. Вызовы движка — трейт [`ConnectionWarningBackend`].

/// `QMF_GRAYED = BIT(1)` (`Primitive.h:54`).
pub const QMF_GRAYED: u32 = 1 << 1;
/// `QMF_INACTIVE = BIT(2)` (`Primitive.h:55`).
pub const QMF_INACTIVE: u32 = 1 << 2;
/// `QMF_DROPSHADOW = BIT(4)` (`Primitive.h:56`).
pub const QMF_DROPSHADOW: u32 = 1 << 4;
/// `QMF_DIALOG = BIT(12)` (`Primitive.h:63`).
pub const QMF_DIALOG: u32 = 1 << 12;
/// `QMF_DISABLESCAILING = BIT(13)` (`Primitive.h:64`).
pub const QMF_DISABLESCAILING: u32 = 1 << 13;
/// `QMF_HIDDEN = BIT(31)` (`Primitive.h:69`).
pub const QMF_HIDDEN: u32 = 1 << 31;

/// `QM_CENTER = 0` (`Primitive.h:75`).
pub const QM_CENTER: u32 = 0;
/// `QM_TOP = BIT(0)` (`Primitive.h:76`).
pub const QM_TOP: u32 = 1 << 0;
/// `QM_LEFT = BIT(2)` (`Primitive.h:78`).
pub const QM_LEFT: u32 = 1 << 2;
/// `QM_TOPLEFT = QM_TOP | QM_LEFT` (`Primitive.h:81`).
pub const QM_TOPLEFT: u32 = QM_TOP | QM_LEFT;

/// `UI_BUTTONS_WIDTH` (`BaseMenu.h:43`).
pub const UI_BUTTONS_WIDTH: i32 = 240;
/// `UI_BUTTONS_HEIGHT` (`BaseMenu.h:44`).
pub const UI_BUTTONS_HEIGHT: i32 = 40;

/// `uiPromptBgColor` (`BaseMenu.cpp:69`): dialog background color.
pub const UI_PROMPT_BG_COLOR: u32 = 0xFF38_3838;

/// `K_ESCAPE` (engine/keydefs.h).
pub const K_ESCAPE: i32 = 27;
/// `K_B_BUTTON` — геймпад B (`K_AUX2`, дефолтная сборка без
/// `XASH_DISABLE_FWGS_EXTENSIONS`).
pub const K_B_BUTTON: i32 = 208;

/// dedup: `UI::Key::IsEscape` (`Utils.h:206-217`): `K_ESCAPE`, плюс
/// `K_B_BUTTON` без `XASH_DISABLE_FWGS_EXTENSIONS` (дефолтная сборка дерева).
pub fn is_escape(key: i32) -> bool {
    match key {
        K_ESCAPE => true,
        K_B_BUTTON => true,
        _ => false,
    }
}

/// dedup: макрос `DLG_X` (`BaseMenu.h:134`):
/// `((uiStatic.width - 640) / 2 - 192)`, целочисленное деление как в C.
pub fn dlg_x(ui_width: i32) -> i32 {
    (ui_width - 640) / 2 - 192
}

/// dedup: срез `uiStatic_t` (`BaseMenu.h:74-128`), используемый
/// `_VidInit`: `width`, `xOffset`, `yOffset`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct UiStaticSnapshot {
    pub width: i32,
    pub x_offset: i32,
    pub y_offset: i32,
}

/// dedup: `EDefaultBtns` (`BtnsBMPTable.h:19-92`) — только значения,
/// используемые здесь: `PC_DONE = 19`, `PC_ADV_OPT = 60`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum EDefaultBtns {
    /// `PC_DONE = 19`.
    Done = 19,
    /// `PC_ADV_OPT = 60`.
    AdvOpt = 60,
}

/// `PC_DONE` (`BtnsBMPTable.h:40`).
pub const PC_DONE: EDefaultBtns = EDefaultBtns::Done;
/// `PC_ADV_OPT` (`BtnsBMPTable.h:81`).
pub const PC_ADV_OPT: EDefaultBtns = EDefaultBtns::AdvOpt;

/// DEDUP wave2E: `Coord.h`/`Primitive.h` `Point`/`Size` — канон `xtypes`.
/// Локальные `impl new` удалены: канонический `new` тождествен по сигнатуре
/// (const fn — суперсет). Доступы к полям без изменений.
pub use xtypes::{Point, Size};

/// dedup: `Color.h` `CColor` — ядро: `rgba`, `init`, `Set`/`SetDefault`/`IsOk`,
/// конверсия в `u32`. Байтовые врапперы `r/g/b/a` здесь не нужны и опущены.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CColor {
    pub rgba: u32,
    init: bool,
}

impl Default for CColor {
    fn default() -> Self {
        Self { rgba: 0, init: false }
    }
}

impl From<u32> for CColor {
    /// Ctor `CColor(unsigned int)`: `init = false`.
    fn from(rgba: u32) -> Self {
        Self { rgba, init: false }
    }
}

impl From<CColor> for u32 {
    fn from(c: CColor) -> u32 {
        c.rgba
    }
}

impl CColor {
    /// Ctor `CColor()`: `rgba = 0, init = false`.
    pub fn new() -> Self {
        Self::default()
    }
    /// Ctor `CColor(rgba_)`: `rgba = rgba_, init = false`.
    pub fn new_rgba(rgba_: u32) -> Self {
        Self::from(rgba_)
    }
    pub fn set(&mut self, color: u32) {
        self.rgba = color;
        self.init = true;
    }
    pub fn set_default(&mut self, color: u32) {
        if !self.is_ok() {
            self.set(color);
        }
    }
    pub fn is_ok(&self) -> bool {
        self.init
    }
    pub fn as_u32(&self) -> u32 {
        self.rgba
    }
}

// --- dedup: базовый элемент окна и контролы ---

/// dedup: минимальная база `CMenuBaseItem` (`BaseItem.h/.cpp`) — только
/// поля и методы, используемые ConnectionWarning: `iFlags`, `pos`, `size`,
/// `szName` (owned `String` вместо `const char*`), `colorBase`,
/// `eTextAlignment`, `SetCoord`/`SetSize`/`SetRect`, `SetGrayed`,
/// `Show`/`Hide`/`IsVisible` (бит `QMF_HIDDEN`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuBaseItem {
    pub i_flags: u32,
    pub pos: Point,
    pub size: Size,
    pub sz_name: String,
    pub color_base: CColor,
    pub e_text_alignment: u32,
}

impl Default for MenuBaseItem {
    fn default() -> Self {
        Self::new()
    }
}

impl MenuBaseItem {
    /// Ctor `CMenuBaseItem()` (BaseItem.cpp:23-45): `szName=""`, pos/size 0,
    /// `iFlags=0`, `eTextAlignment=QM_TOPLEFT`.
    pub fn new() -> Self {
        Self {
            i_flags: 0,
            pos: Point::new(0, 0),
            size: Size::new(0, 0),
            sz_name: String::new(),
            color_base: CColor::default(),
            e_text_alignment: QM_TOPLEFT,
        }
    }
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
    /// `SetGrayed(bool)` (BaseItem.h:105-109): бит `QMF_GRAYED`.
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
    /// `Show()` (BaseItem.h:78): снять `QMF_HIDDEN`.
    pub fn show(&mut self) {
        self.i_flags &= !QMF_HIDDEN;
    }
    /// `Hide()` (BaseItem.h:83): поставить `QMF_HIDDEN`.
    pub fn hide(&mut self) {
        self.i_flags |= QMF_HIDDEN;
    }
    pub fn is_visible(&self) -> bool {
        self.i_flags & QMF_HIDDEN == 0
    }
}

/// dedup: `CMenuBackgroundBitmap` (`BackgroundBitmap.h:28-44`,
/// ctor `BackgroundBitmap.cpp:28-34`): база [`MenuBaseItem`] +
/// `bForceWON`/`bForceColor`, ctor-флаги `QMF_INACTIVE|QMF_DISABLESCAILING`.
/// Draw/VidInit фона — не этот батч.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuBackgroundBitmap {
    pub base: MenuBaseItem,
    pub b_force_won: bool,
    pub b_force_color: bool,
}

impl Default for MenuBackgroundBitmap {
    fn default() -> Self {
        Self::new()
    }
}

impl MenuBackgroundBitmap {
    pub fn new() -> Self {
        let mut base = MenuBaseItem::new();
        base.i_flags = QMF_INACTIVE | QMF_DISABLESCAILING;
        Self {
            base,
            b_force_won: false,
            b_force_color: false,
        }
    }
}

/// dedup: `CMenuPicButton` (`PicButton.h:33-97`, ctor `PicButton.cpp:31-55`):
/// база + картинка (`SetPicture(EDefaultBtns)` хранит id, загрузка `hPic`
/// не моделируется), `bEnableTransitions`. Ctor: `iFlags=QMF_DROPSHADOW`,
/// `eTextAlignment=QM_TOPLEFT`, `SetSize(240, 40)`, `bEnableTransitions=true`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuPicButton {
    pub base: MenuBaseItem,
    pub picture: Option<EDefaultBtns>,
    pub b_enable_transitions: bool,
}

impl Default for MenuPicButton {
    fn default() -> Self {
        Self::new()
    }
}

impl MenuPicButton {
    pub fn new() -> Self {
        let mut base = MenuBaseItem::new();
        base.i_flags = QMF_DROPSHADOW;
        base.e_text_alignment = QM_TOPLEFT;
        base.set_size(UI_BUTTONS_WIDTH, UI_BUTTONS_HEIGHT);
        Self {
            base,
            picture: None,
            b_enable_transitions: true,
        }
    }
    /// `SetPicture(EDefaultBtns ID)` — хранит id (в C также читает `hPic`).
    pub fn set_picture(&mut self, id: EDefaultBtns) {
        self.picture = Some(id);
    }
    pub fn set_grayed(&mut self, grayed: bool) {
        self.base.set_grayed(grayed);
    }
    pub fn is_grayed(&self) -> bool {
        self.base.is_grayed()
    }
    pub fn set_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.base.set_rect(x, y, w, h);
    }
    pub fn set_coord(&mut self, x: i32, y: i32) {
        self.base.set_coord(x, y);
    }
}

/// dedup: `CMenuCheckBox` (`CheckBox.h:29-83`, ctor `CheckBox.cpp:22-39`):
/// база + `bChecked`. Ctor: `SetSize(32, 32)`, `iFlags |= QMF_DROPSHADOW`,
/// `bChecked=false`. Картинки/`iMask` здесь не нужны и опущены.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuCheckBox {
    pub base: MenuBaseItem,
    pub b_checked: bool,
}

impl Default for MenuCheckBox {
    fn default() -> Self {
        Self::new()
    }
}

impl MenuCheckBox {
    pub fn new() -> Self {
        let mut base = MenuBaseItem::new();
        base.set_size(32, 32);
        base.i_flags |= QMF_DROPSHADOW;
        Self {
            base,
            b_checked: false,
        }
    }
    pub fn set_coord(&mut self, x: i32, y: i32) {
        self.base.set_coord(x, y);
    }
}

/// dedup: `CMenuAction` (`Action.h:22-46`, ctor `Action.cpp:23-28`):
/// база без собственных ctor-флагов; фон/`m_bLimitBySize` не нужны.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MenuAction {
    pub base: MenuBaseItem,
}

impl MenuAction {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn set_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.base.set_rect(x, y, w, h);
    }
}

/// dedup: позиция item'а в `m_pItems` окна — порядок вызовов `AddItem`
/// в `_Init` (ConnectionWarning.cpp:87-94).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ItemId {
    Background,
    Done,
    Options,
    Normal,
    Dsl,
    Slowest,
    Title,
    Message,
}

/// dedup: минимальная база `CMenuBaseWindow` (`BaseWindow.h:24-107`):
/// имя окна, `iFlags`/`pos`/`size` от `CMenuBaseItem`/`CMenuItemsHolder`,
/// поле `background` и порядок `AddItem`. Стек окон (`Show`/`Hide` через
/// `CWindowStack`), транзишены и `KeyDown` базы — не этот батч: `Show`/
/// `Hide` здесь — только бит `QMF_HIDDEN` из `CMenuBaseItem`, делегация
/// `KeyDown` — через backend.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuBaseWindow {
    pub name: String,
    pub i_flags: u32,
    pub pos: Point,
    pub size: Size,
    pub background: MenuBackgroundBitmap,
    /// Порядок `AddItem` (аналог `m_pItems`).
    pub items: Vec<ItemId>,
}

impl MenuBaseWindow {
    /// `CMenuBaseWindow(name)`: `szName = name`, пустой список элементов.
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            i_flags: 0,
            pos: Point::new(0, 0),
            size: Size::new(0, 0),
            background: MenuBackgroundBitmap::new(),
            items: Vec::new(),
        }
    }
    pub fn set_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.pos = Point::new(x, y);
        self.size = Size::new(w, h);
    }
    /// `AddItem(item)` — в этом порте: запись порядка.
    pub fn add_item(&mut self, item: ItemId) {
        self.items.push(item);
    }
    /// `Show()` базы-item (BaseItem.h:78); стек окон — dedup-шов.
    pub fn show(&mut self) {
        self.i_flags &= !QMF_HIDDEN;
    }
    /// `Hide()` базы-item (BaseItem.h:83); стек окон — dedup-шов.
    pub fn hide(&mut self) {
        self.i_flags |= QMF_HIDDEN;
    }
    pub fn is_visible(&self) -> bool {
        self.i_flags & QMF_HIDDEN == 0
    }
}

/// C++-имя базового класса (для traceability при интеграции).
pub type CMenuBaseWindow = MenuBaseWindow;

// --- dedup: внешнее окружение за трейтом ---

/// dedup: вызовы, которые ConnectionWarning делает наружу:
/// `EngFuncs::CvarSetValue`, `CMenuBaseWindow::KeyDown` (делегация),
/// `UI_GameOptions_Menu`, `UI_IsVisible`, `UI_Main_Menu`.
pub trait ConnectionWarningBackend {
    /// `EngFuncs::CvarSetValue(const char*, float)`.
    fn cvar_set_value(&mut self, name: &str, value: f32);
    /// `CMenuBaseWindow::KeyDown(key)` — результат делегации в `KeyDown`.
    fn base_key_down(&mut self, key: i32) -> bool;
    /// `UI_GameOptions_Menu()`.
    fn ui_game_options_menu(&mut self);
    /// `UI_IsVisible()`.
    fn ui_is_visible(&self) -> bool;
    /// `UI_Main_Menu()`.
    fn ui_main_menu(&mut self);
}

/// Записывающая реализация [`ConnectionWarningBackend`] для тестов.
#[derive(Debug, Default)]
pub struct RecordingConnectionWarningBackend {
    /// Вызовы `CvarSetValue` в порядке C.
    pub cvar_calls: Vec<(String, f32)>,
    /// Прочие вызовы (`base_key_down(n)`, меню) в порядке вызовов.
    pub events: Vec<String>,
    pub base_key_down_result: bool,
    pub visible: bool,
}

impl RecordingConnectionWarningBackend {
    pub fn new() -> Self {
        Self::default()
    }
}

impl ConnectionWarningBackend for RecordingConnectionWarningBackend {
    fn cvar_set_value(&mut self, name: &str, value: f32) {
        self.cvar_calls.push((name.to_owned(), value));
    }
    fn base_key_down(&mut self, key: i32) -> bool {
        self.events.push(format!("base_key_down({key})"));
        self.base_key_down_result
    }
    fn ui_game_options_menu(&mut self) {
        self.events.push("UI_GameOptions_Menu".to_owned());
    }
    fn ui_is_visible(&self) -> bool {
        self.visible
    }
    fn ui_main_menu(&mut self) {
        self.events.push("UI_Main_Menu".to_owned());
    }
}

// --- Порт ConnectionWarning.cpp/.h ---

/// `enum EPresets` (ConnectionWarning.cpp:7). Дискриминанты = значения C.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(i32)]
pub enum EPresets {
    /// `EPRESET_NORMAL = 0`.
    #[default]
    Normal = 0,
    /// `EPRESET_DSL = 1`.
    Dsl = 1,
    /// `EPRESET_SLOW = 2`.
    Slow = 2,
    /// `EPRESET_LAST = 3` — размер таблицы пресетов, не валидный пресет.
    Last = 3,
}

/// `EPRESET_NORMAL` (ConnectionWarning.cpp:7).
pub const EPRESET_NORMAL: EPresets = EPresets::Normal;
/// `EPRESET_DSL` (ConnectionWarning.cpp:7).
pub const EPRESET_DSL: EPresets = EPresets::Dsl;
/// `EPRESET_SLOW` (ConnectionWarning.cpp:7).
pub const EPRESET_SLOW: EPresets = EPresets::Slow;
/// `EPRESET_LAST` (ConnectionWarning.cpp:7).
pub const EPRESET_LAST: EPresets = EPresets::Last;

/// Одна строка таблицы `presets` (ConnectionWarning.cpp:106-118).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NetworkPreset {
    pub cl_maxpacket: f32,
    pub cl_maxpayload: f32,
    pub cl_cmdrate: f32,
    pub cl_updaterate: f32,
    pub rate: f32,
}

/// Таблица пресетов из `WriteSettings` (ConnectionWarning.cpp:113-118),
/// порядок полей: `cl_maxpacket, cl_maxpayload, cl_cmdrate, cl_updaterate, rate`.
pub const PRESETS: [NetworkPreset; EPRESET_LAST as usize] = [
    NetworkPreset {
        cl_maxpacket: 1400.0,
        cl_maxpayload: 0.0,
        cl_cmdrate: 30.0,
        cl_updaterate: 60.0,
        rate: 25000.0,
    },
    NetworkPreset {
        cl_maxpacket: 1200.0,
        cl_maxpayload: 1000.0,
        cl_cmdrate: 30.0,
        cl_updaterate: 60.0,
        rate: 25000.0,
    },
    NetworkPreset {
        cl_maxpacket: 900.0,
        cl_maxpayload: 700.0,
        cl_cmdrate: 25.0,
        cl_updaterate: 30.0,
        rate: 7500.0,
    },
];

impl EPresets {
    /// `presets[preset]` как в C: индексация массива, `EPRESET_LAST`
    /// выходит за границу (в C — UB/OOB, здесь — panic индексации).
    pub fn values(self) -> NetworkPreset {
        PRESETS[self as usize]
    }
}

/// `class CMenuConnectionWarning : public CMenuBaseWindow`
/// (ConnectionWarning.cpp:9-27). Композиция вместо наследования:
/// поле `base` — базовый подобъект.
///
/// В C++ это `static` экземпляр `uiConnectionWarning`; здесь экземпляр
/// создаёт и владеет интегратор ([`ui_connection_warning_f`] принимает
/// `&mut` на него).
#[derive(Debug, Clone)]
pub struct CMenuConnectionWarning {
    /// Базовый подобъект `CMenuBaseWindow` (`background`, `iFlags`,
    /// `pos`/`size`, `AddItem`-порядок).
    pub base: MenuBaseWindow,
    /// `CMenuPicButton done` — public в C (ConnectionWarning.cpp:22).
    pub done: MenuPicButton,
    /// `CMenuPicButton options` — private в C.
    options: MenuPicButton,
    /// `CMenuCheckBox normal` — private в C.
    normal: MenuCheckBox,
    /// `CMenuCheckBox dsl` — private в C.
    dsl: MenuCheckBox,
    /// `CMenuCheckBox slowest` — private в C.
    slowest: MenuCheckBox,
    /// `CMenuAction title` — private в C.
    title: MenuAction,
    /// `CMenuAction message` — private в C.
    message: MenuAction,
}

impl Default for CMenuConnectionWarning {
    fn default() -> Self {
        Self::new()
    }
}

impl CMenuConnectionWarning {
    /// Ctor: `CMenuBaseWindow("ConnectionWarning")`, все контролы —
    /// своими ctor по умолчанию.
    pub fn new() -> Self {
        Self {
            base: MenuBaseWindow::new("ConnectionWarning"),
            done: MenuPicButton::new(),
            options: MenuPicButton::new(),
            normal: MenuCheckBox::new(),
            dsl: MenuCheckBox::new(),
            slowest: MenuCheckBox::new(),
            title: MenuAction::new(),
            message: MenuAction::new(),
        }
    }

    /// `_Init()` (ConnectionWarning.cpp:39-95) — дословно, кроме привязки
    /// событий: тела `SET_EVENT`/`SET_EVENT_MULTI`/`VoidCb` вынесены в
    /// методы `*_on_changed`/`*_on_released` (см. ниже), `L(str)` —
    /// тождественная локализация (строка как есть).
    pub fn init(&mut self) {
        self.base.i_flags |= QMF_DIALOG;

        self.base.background.b_force_color = true;
        self.base.background.base.color_base = CColor::new_rgba(UI_PROMPT_BG_COLOR);

        self.normal.base.sz_name = "Normal internet connection".to_owned();
        self.normal.set_coord(20, 140);
        // SET_EVENT(normal.onChanged, ...WriteSettings(EPRESET_NORMAL))
        //   -> normal_on_changed

        self.dsl.base.sz_name = "DSL or PPTP with limited packet size".to_owned();
        self.dsl.set_coord(20, 200);
        // SET_EVENT(dsl.onChanged, ...WriteSettings(EPRESET_DSL)) -> dsl_on_changed

        self.slowest.base.sz_name = "Slow connection mode (64kbps)".to_owned();
        self.slowest.set_coord(20, 260);
        // SET_EVENT(slowest.onChanged, ...WriteSettings(EPRESET_SLOW))
        //   -> slowest_on_changed

        self.done.set_picture(PC_DONE);
        self.done.base.sz_name = "Done".to_owned();
        self.done.set_grayed(true);
        self.done.set_rect(410, 320, UI_BUTTONS_WIDTH / 2, UI_BUTTONS_HEIGHT);
        // done.onReleased = VoidCb(&CMenuConnectionWarning::Hide) -> done_on_released
        self.done.b_enable_transitions = false;

        self.options.set_picture(PC_ADV_OPT);
        self.options.base.sz_name = "Adv Options".to_owned();
        // SET_EVENT_MULTI(options.onReleased,
        //   { UI_GameOptions_Menu(); done.SetGrayed(false); })
        //   -> options_on_released
        self.options.set_rect(154, 320, UI_BUTTONS_WIDTH, UI_BUTTONS_HEIGHT);
        self.options.b_enable_transitions = false;

        self.title.base.i_flags = QMF_INACTIVE | QMF_DROPSHADOW;
        self.title.base.e_text_alignment = QM_CENTER;
        self.title.base.sz_name = "Connection problem".to_owned();
        self.title.set_rect(0, 16, 640, 20);

        self.message.base.i_flags = QMF_INACTIVE;
        self.message.base.sz_name =
            "Too many lost packets while connecting!\nPlease select network settings".to_owned();
        self.message.set_rect(20, 60, 600, 32);

        self.base.add_item(ItemId::Background);
        self.base.add_item(ItemId::Done);
        self.base.add_item(ItemId::Options);
        self.base.add_item(ItemId::Normal);
        self.base.add_item(ItemId::Dsl);
        self.base.add_item(ItemId::Slowest);
        self.base.add_item(ItemId::Title);
        self.base.add_item(ItemId::Message);
    }

    /// `_VidInit()` (ConnectionWarning.cpp:97-102): `SetRect(DLG_X + 192,
    /// 192, 640, 384)`, затем `pos += uiStatic` offsets. `uiStatic` —
    /// срез [`UiStaticSnapshot`] (dedup).
    pub fn vid_init(&mut self, ui_static: &UiStaticSnapshot) {
        self.base
            .set_rect(dlg_x(ui_static.width) + 192, 192, 640, 384);
        self.base.pos.x += ui_static.x_offset;
        self.base.pos.y += ui_static.y_offset;
    }

    /// `KeyDown(int key)` (ConnectionWarning.cpp:29-37): Escape —
    /// `true` (handled), база при этом не зовётся; иначе —
    /// `CMenuBaseWindow::KeyDown(key)`.
    pub fn key_down(
        &mut self,
        eng: &mut dyn ConnectionWarningBackend,
        key: i32,
    ) -> bool {
        if is_escape(key) {
            return true; // handled
        }

        eng.base_key_down(key)
    }

    /// `WriteSettings(const EPresets preset)` (ConnectionWarning.cpp:104-131):
    /// пять `CvarSetValue` в порядке C, затем взаимно-исключающие
    /// `bChecked` чекбоксов и `done.SetGrayed(false)`.
    pub fn write_settings(
        &mut self,
        preset: EPresets,
        eng: &mut dyn ConnectionWarningBackend,
    ) {
        let preset_values = preset.values();
        eng.cvar_set_value("cl_maxpacket", preset_values.cl_maxpacket);
        eng.cvar_set_value("cl_maxpayload", preset_values.cl_maxpayload);
        eng.cvar_set_value("cl_cmdrate", preset_values.cl_cmdrate);
        eng.cvar_set_value("cl_updaterate", preset_values.cl_updaterate);
        eng.cvar_set_value("rate", preset_values.rate);

        self.normal.b_checked = preset == EPRESET_NORMAL;
        self.dsl.b_checked = preset == EPRESET_DSL;
        self.slowest.b_checked = preset == EPRESET_SLOW;

        self.done.set_grayed(false);
    }

    // --- тела событий из _Init (SET_EVENT / SET_EVENT_MULTI / VoidCb) ---

    /// `normal.onChanged`: `WriteSettings(EPRESET_NORMAL)`.
    pub fn normal_on_changed(&mut self, eng: &mut dyn ConnectionWarningBackend) {
        self.write_settings(EPRESET_NORMAL, eng);
    }

    /// `dsl.onChanged`: `WriteSettings(EPRESET_DSL)`.
    pub fn dsl_on_changed(&mut self, eng: &mut dyn ConnectionWarningBackend) {
        self.write_settings(EPRESET_DSL, eng);
    }

    /// `slowest.onChanged`: `WriteSettings(EPRESET_SLOW)`.
    pub fn slowest_on_changed(&mut self, eng: &mut dyn ConnectionWarningBackend) {
        self.write_settings(EPRESET_SLOW, eng);
    }

    /// `done.onReleased = VoidCb(&CMenuConnectionWarning::Hide)`.
    pub fn done_on_released(&mut self) {
        self.hide();
    }

    /// `options.onReleased` (`SET_EVENT_MULTI`): сначала
    /// `UI_GameOptions_Menu()`, затем `done.SetGrayed(false)`.
    pub fn options_on_released(&mut self, eng: &mut dyn ConnectionWarningBackend) {
        eng.ui_game_options_menu();
        self.done.set_grayed(false);
    }

    // --- поверхность базового окна (dedup, см. MenuBaseWindow) ---

    pub fn show(&mut self) {
        self.base.show();
    }
    pub fn hide(&mut self) {
        self.base.hide();
    }
    pub fn is_visible(&self) -> bool {
        self.base.is_visible()
    }

    // --- доступы к private-полям C ---

    pub fn options(&self) -> &MenuPicButton {
        &self.options
    }
    pub fn options_mut(&mut self) -> &mut MenuPicButton {
        &mut self.options
    }
    pub fn normal(&self) -> &MenuCheckBox {
        &self.normal
    }
    pub fn normal_mut(&mut self) -> &mut MenuCheckBox {
        &mut self.normal
    }
    pub fn dsl(&self) -> &MenuCheckBox {
        &self.dsl
    }
    pub fn dsl_mut(&mut self) -> &mut MenuCheckBox {
        &mut self.dsl
    }
    pub fn slowest(&self) -> &MenuCheckBox {
        &self.slowest
    }
    pub fn slowest_mut(&mut self) -> &mut MenuCheckBox {
        &mut self.slowest
    }
    pub fn title(&self) -> &MenuAction {
        &self.title
    }
    pub fn title_mut(&mut self) -> &mut MenuAction {
        &mut self.title
    }
    pub fn message(&self) -> &MenuAction {
        &self.message
    }
    pub fn message_mut(&mut self) -> &mut MenuAction {
        &mut self.message
    }
}

/// Имя команды `ADD_COMMAND(menu_connectionwarning, ...)`
/// (ConnectionWarning.cpp:139); регистрация — у интегратора.
pub const MENU_CONNECTIONWARNING_COMMAND: &str = "menu_connectionwarning";

/// `UI_ConnectionWarning_f()` (ConnectionWarning.h:4,
/// ConnectionWarning.cpp:133-138): если меню не видно — сначала
/// `UI_Main_Menu()`, затем `uiConnectionWarning.Show()`.
/// Экземпляр окна (`uiConnectionWarning` в C) передаёт интегратор.
pub fn ui_connection_warning_f(
    window: &mut CMenuConnectionWarning,
    eng: &mut dyn ConnectionWarningBackend,
) {
    if !eng.ui_is_visible() {
        eng.ui_main_menu();
    }
    window.show();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window() -> CMenuConnectionWarning {
        let mut w = CMenuConnectionWarning::new();
        w.init();
        w
    }

    #[test]
    fn ctor_name_and_control_defaults_before_init() {
        let w = CMenuConnectionWarning::new();
        assert_eq!(w.base.name, "ConnectionWarning");
        assert_eq!(w.base.i_flags, 0); // QMF_DIALOG ставит только _Init
        assert!(w.base.items.is_empty());
        // PicButton ctor: inactive-transitions пока true, размер 240x40.
        assert!(w.done.b_enable_transitions);
        assert_eq!(w.done.base.size, Size::new(240, 40));
        assert_eq!(w.done.base.i_flags, QMF_DROPSHADOW);
        assert_eq!(w.done.picture, None);
        // CheckBox ctor: 32x32, unchecked, DROPSHADOW.
        assert!(!w.normal().b_checked);
        assert_eq!(w.normal().base.size, Size::new(32, 32));
        assert_eq!(w.normal().base.i_flags, QMF_DROPSHADOW);
        // Background ctor.
        assert!(!w.base.background.b_force_color);
        assert_eq!(
            w.base.background.base.i_flags,
            QMF_INACTIVE | QMF_DISABLESCAILING
        );
    }

    #[test]
    fn init_dialog_flags_background_and_names_coords() {
        let w = window();
        assert_eq!(w.base.i_flags & QMF_DIALOG, QMF_DIALOG);
        assert!(w.base.background.b_force_color);
        assert_eq!(w.base.background.base.color_base.as_u32(), UI_PROMPT_BG_COLOR);
        assert_eq!(UI_PROMPT_BG_COLOR, 0xFF38_3838);

        assert_eq!(w.normal().base.sz_name, "Normal internet connection");
        assert_eq!(w.normal().base.pos, Point::new(20, 140));
        assert_eq!(w.dsl().base.sz_name, "DSL or PPTP with limited packet size");
        assert_eq!(w.dsl().base.pos, Point::new(20, 200));
        assert_eq!(w.slowest().base.sz_name, "Slow connection mode (64kbps)");
        assert_eq!(w.slowest().base.pos, Point::new(20, 260));
    }

    #[test]
    fn init_done_and_options_rects_pictures_grayed_transitions() {
        let w = window();
        assert_eq!(w.done.picture, Some(PC_DONE));
        assert_eq!(EDefaultBtns::Done as i32, 19);
        assert_eq!(w.done.base.sz_name, "Done");
        assert!(w.done.is_grayed()); // SetGrayed(true) в _Init
        assert_eq!(w.done.base.pos, Point::new(410, 320));
        assert_eq!(w.done.base.size, Size::new(UI_BUTTONS_WIDTH / 2, UI_BUTTONS_HEIGHT));
        assert!(!w.done.b_enable_transitions);

        assert_eq!(w.options().picture, Some(PC_ADV_OPT));
        assert_eq!(EDefaultBtns::AdvOpt as i32, 60);
        assert_eq!(w.options().base.sz_name, "Adv Options");
        assert_eq!(w.options().base.pos, Point::new(154, 320));
        assert_eq!(w.options().base.size, Size::new(UI_BUTTONS_WIDTH, UI_BUTTONS_HEIGHT));
        assert!(!w.options().b_enable_transitions);
        assert!(!w.options().is_grayed());
    }

    #[test]
    fn init_title_message_flags_align_and_rects() {
        let w = window();
        assert_eq!(w.title().base.i_flags, QMF_INACTIVE | QMF_DROPSHADOW);
        assert_eq!(w.title().base.e_text_alignment, QM_CENTER);
        assert_eq!(w.title().base.sz_name, "Connection problem");
        assert_eq!(w.title().base.pos, Point::new(0, 16));
        assert_eq!(w.title().base.size, Size::new(640, 20));

        assert_eq!(w.message().base.i_flags, QMF_INACTIVE);
        assert_eq!(
            w.message().base.sz_name,
            "Too many lost packets while connecting!\nPlease select network settings"
        );
        assert_eq!(w.message().base.pos, Point::new(20, 60));
        assert_eq!(w.message().base.size, Size::new(600, 32));
    }

    #[test]
    fn init_add_item_order_matches_c() {
        let w = window();
        assert_eq!(
            w.base.items,
            vec![
                ItemId::Background,
                ItemId::Done,
                ItemId::Options,
                ItemId::Normal,
                ItemId::Dsl,
                ItemId::Slowest,
                ItemId::Title,
                ItemId::Message,
            ]
        );
    }

    #[test]
    fn vid_init_rect_and_offsets() {
        assert_eq!(dlg_x(1024), 0); // (1024-640)/2-192
        assert_eq!(dlg_x(640), -192);
        assert_eq!(dlg_x(1000), -12); // (1000-640)/2-192

        let mut w = window();
        w.vid_init(&UiStaticSnapshot {
            width: 1024,
            x_offset: 10,
            y_offset: 20,
        });
        // SetRect(DLG_X+192=192, 192, 640, 384), pos += (10, 20)
        assert_eq!(w.base.pos, Point::new(202, 212));
        assert_eq!(w.base.size, Size::new(640, 384));
    }

    #[test]
    fn write_settings_normal_exact_cvars_checks_and_ungrays() {
        let mut w = window();
        assert!(w.done.is_grayed());
        let mut eng = RecordingConnectionWarningBackend::new();
        w.write_settings(EPRESET_NORMAL, &mut eng);
        assert_eq!(
            eng.cvar_calls,
            vec![
                ("cl_maxpacket".to_owned(), 1400.0),
                ("cl_maxpayload".to_owned(), 0.0),
                ("cl_cmdrate".to_owned(), 30.0),
                ("cl_updaterate".to_owned(), 60.0),
                ("rate".to_owned(), 25000.0),
            ]
        );
        assert!(w.normal().b_checked);
        assert!(!w.dsl().b_checked);
        assert!(!w.slowest().b_checked);
        assert!(!w.done.is_grayed());
    }

    #[test]
    fn write_settings_dsl_and_slow_tables() {
        let mut w = window();
        let mut eng = RecordingConnectionWarningBackend::new();
        w.write_settings(EPRESET_DSL, &mut eng);
        assert_eq!(
            eng.cvar_calls,
            vec![
                ("cl_maxpacket".to_owned(), 1200.0),
                ("cl_maxpayload".to_owned(), 1000.0),
                ("cl_cmdrate".to_owned(), 30.0),
                ("cl_updaterate".to_owned(), 60.0),
                ("rate".to_owned(), 25000.0),
            ]
        );
        assert!(!w.normal().b_checked && w.dsl().b_checked && !w.slowest().b_checked);

        let mut eng2 = RecordingConnectionWarningBackend::new();
        w.write_settings(EPRESET_SLOW, &mut eng2);
        assert_eq!(
            eng2.cvar_calls,
            vec![
                ("cl_maxpacket".to_owned(), 900.0),
                ("cl_maxpayload".to_owned(), 700.0),
                ("cl_cmdrate".to_owned(), 25.0),
                ("cl_updaterate".to_owned(), 30.0),
                ("rate".to_owned(), 7500.0),
            ]
        );
        assert!(!w.normal().b_checked && !w.dsl().b_checked && w.slowest().b_checked);
    }

    #[test]
    #[should_panic]
    fn write_settings_last_panics_like_c_oob_index() {
        let mut w = window();
        let mut eng = RecordingConnectionWarningBackend::new();
        w.write_settings(EPRESET_LAST, &mut eng);
    }

    #[test]
    fn checkbox_changed_handlers_write_their_preset() {
        let mut w = window();
        let mut eng = RecordingConnectionWarningBackend::new();
        w.dsl_on_changed(&mut eng);
        assert!(w.dsl().b_checked);
        assert_eq!(eng.cvar_calls[0], ("cl_maxpacket".to_owned(), 1200.0));

        let mut eng2 = RecordingConnectionWarningBackend::new();
        w.normal_on_changed(&mut eng2);
        assert!(w.normal().b_checked && !w.dsl().b_checked);
        assert_eq!(eng2.cvar_calls[4], ("rate".to_owned(), 25000.0));

        let mut eng3 = RecordingConnectionWarningBackend::new();
        w.slowest_on_changed(&mut eng3);
        assert!(w.slowest().b_checked);
        assert_eq!(eng3.cvar_calls[4], ("rate".to_owned(), 7500.0));
    }

    #[test]
    fn done_on_released_hides() {
        let mut w = window();
        assert!(w.is_visible());
        w.done_on_released();
        assert!(!w.is_visible());
        assert_ne!(w.base.i_flags & QMF_HIDDEN, 0);
        w.show();
        assert!(w.is_visible());
    }

    #[test]
    fn options_on_released_calls_game_options_then_ungrays_done() {
        let mut w = window();
        assert!(w.done.is_grayed());
        let mut eng = RecordingConnectionWarningBackend::new();
        w.options_on_released(&mut eng);
        assert_eq!(eng.events, vec!["UI_GameOptions_Menu".to_owned()]);
        assert!(!w.done.is_grayed());
    }

    #[test]
    fn key_down_escape_handled_without_base_other_keys_delegate() {
        let mut w = window();
        let mut eng = RecordingConnectionWarningBackend::new();
        assert!(w.key_down(&mut eng, K_ESCAPE));
        assert!(w.key_down(&mut eng, K_B_BUTTON));
        assert!(eng.events.is_empty()); // база не звалась

        eng.base_key_down_result = true;
        assert!(w.key_down(&mut eng, b'a' as i32));
        eng.base_key_down_result = false;
        assert!(!w.key_down(&mut eng, b'a' as i32));
        assert_eq!(
            eng.events,
            vec!["base_key_down(97)".to_owned(), "base_key_down(97)".to_owned()]
        );
    }

    #[test]
    fn ui_connection_warning_f_main_menu_only_when_not_visible() {
        let mut w = window();
        w.hide();
        let mut eng = RecordingConnectionWarningBackend::new();
        eng.visible = false;
        ui_connection_warning_f(&mut w, &mut eng);
        assert_eq!(eng.events, vec!["UI_Main_Menu".to_owned()]);
        assert!(w.is_visible()); // Show()

        let mut eng2 = RecordingConnectionWarningBackend::new();
        eng2.visible = true;
        ui_connection_warning_f(&mut w, &mut eng2);
        assert!(eng2.events.is_empty());
        assert!(w.is_visible());
    }

    #[test]
    fn constants_and_escape_table() {
        assert_eq!(EPRESET_NORMAL as i32, 0);
        assert_eq!(EPRESET_DSL as i32, 1);
        assert_eq!(EPRESET_SLOW as i32, 2);
        assert_eq!(EPRESET_LAST as i32, 3);
        assert_eq!(PRESETS.len(), 3);
        assert_eq!(UI_BUTTONS_WIDTH, 240);
        assert_eq!(UI_BUTTONS_HEIGHT, 40);
        assert_eq!(MENU_CONNECTIONWARNING_COMMAND, "menu_connectionwarning");
        assert!(is_escape(K_ESCAPE));
        assert!(is_escape(K_B_BUTTON));
        assert!(!is_escape(b'a' as i32));
        assert!(!is_escape(0));
    }
}
