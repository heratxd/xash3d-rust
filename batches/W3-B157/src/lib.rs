//! Порт `xash3d/mainui/controls/MessageBox.{h,cpp}` (35 + 44 строки):
//! `CMenuMessageBox : public CMenuBaseWindow` — простое окно сообщения:
//! ctor помечает окно `QMF_INACTIVE`, `_Init` красит фон в `uiPromptBgColor`
//! и добавляет два пункта — `background` и текстовую метку `dlgMessage`
//! (центрированную, с тенью, на весь размер окна, координату (0, 0));
//! `SetMessage` ставит текст метки.
//!
//! Соответствие C++ -> Rust:
//! - Наследования нет: [`MenuMessageBox`] содержит подобъект
//!   `base: MenuBaseWindow` (класс — [`CMenuMessageBox`], `BaseClass` —
//!   [`BaseClass`], как в соседних батчах W3-B148/W3-B146). Поля базы
//!   (`iFlags`, `size`, `szName`, `background`, `m_bInit`, ...) лежат
//!   в [`MenuBaseWindow`], поля метки — в [`MenuAction`] (`dlg_message`,
//!   приватное поле класса в C++).
//! - `AddItem(item)` (`CMenuItemsHolder::AddItem`, ItemsHolder.cpp:508-515)
//!   в Rust не указатель: регистрация — [`MenuItemKind`] в списке
//!   `MenuBaseWindow` (порядок как в C++), а побочки (`m_pParent = this`,
//!   сброс `QMF_HASMOUSEFOCUS|QMF_HIDDENBYPARENT`, `item.Init()`) применены
//!   к самим объектам в `_init`. `Init()` обоих пунктов — no-op:
//!   `CMenuBaseItem::Init` пуст, а `CMenuAction`/`CMenuBackgroundBitmap`
//!   переопределяют только `VidInit`, не `Init`.
//! - Глобалка `uiPromptBgColor` (BaseMenu.cpp:69; перечитывается из
//!   colors.lst) приходит параметром в `init`/`_init`;
//!   [`UI_PROMPT_BG_COLOR`] — её значение по умолчанию.
//! - `const char*` (`szName` окна и метки, текст сообщения) — owned
//!   `String`/`&str`: NULL не представим (пустая строка,
//!   `set_message_opt(None)`), см. SUMMARY.md (NEEDS).

#![allow(non_camel_case_types, non_snake_case, dead_code)]

// ---------------------------------------------------------------------------
// Dedup: константы Primitive.h / FontRenderer.h / BaseMenu.cpp.
// Канонические версии — W3-B140 (Primitive) и BaseMenu; здесь только то,
// что реально читает MessageBox.cpp (и база в его ctor/_Init).
// ---------------------------------------------------------------------------

/// `QMF_INACTIVE = BIT(2)` — Disables any input (Primitive.h:55).
pub const QMF_INACTIVE: u32 = 1 << 2;
/// `QMF_DROPSHADOW = BIT(4)` (Primitive.h:56).
pub const QMF_DROPSHADOW: u32 = 1 << 4;
/// `QMF_HASMOUSEFOCUS = BIT(6)` (Primitive.h:58) — сбрасывается в `AddItem`.
pub const QMF_HASMOUSEFOCUS: u32 = 1 << 6;
/// `QMF_DISABLESCAILING = BIT(13)` (Primitive.h:64; орфография оригинала) —
/// ставится ctor'ом `CMenuBackgroundBitmap`.
pub const QMF_DISABLESCAILING: u32 = 1 << 13;
/// `QMF_HIDDENBYPARENT = BIT(30)` (Primitive.h:68) — сбрасывается в `AddItem`.
pub const QMF_HIDDENBYPARENT: u32 = 1 << 30;

/// `QM_CENTER = 0` (Primitive.h:75).
pub const QM_CENTER: u32 = 0;
/// `QM_TOPLEFT = QM_TOP|QM_LEFT = 1|4 = 5` (Primitive.h:81) — дефолт
/// выравнивания из ctor `CMenuBaseItem` (BaseItem.cpp:32).
pub const QM_TOPLEFT: u32 = (1 << 0) | (1 << 2);

/// `QM_DEFAULTFONT` (FontRenderer.h:37): `0` без `CLIENT_DLL`
/// (сборка mainui), `1` с ним. `SetCharSize` делает `font = fs + 1`.
pub const QM_DEFAULTFONT: i32 = 0;
/// `UI_MED_CHAR_HEIGHT = 26` (FontRenderer.h:22) — `charSize` для
/// `QM_DEFAULTFONT` (BaseItem.cpp:112).
pub const UI_MED_CHAR_HEIGHT: i32 = 26;

/// `uiPromptBgColor = 0xFF383838` (BaseMenu.cpp:69) — dialog background
/// color. В C++ — мутабельная глобалка (`UI_ParseColor` из colors.lst);
/// здесь — дефолт для [`MenuMessageBox::init_default`].
pub const UI_PROMPT_BG_COLOR: u32 = 0xFF38_3838;

/// `QM_DRAWNORMAL = 0` (Primitive.h:103) — рендер-режим по умолчанию
/// из ctor `CMenuBitmap` (Bitmap.cpp:27).
pub const QM_DRAWNORMAL: u32 = 0;

// ---------------------------------------------------------------------------
// Dedup: enum'ы базы окна (BaseWindow.h:42-47, WindowSystem/BaseMenu.h),
// идентичны соседним батчам (W3-B148).
// ---------------------------------------------------------------------------

/// `enum EAnimation` (BaseWindow.h:42-47).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(C)]
pub enum EAnimation {
    /// `ANIM_NO = 0` — no animation.
    #[default]
    AnimNo = 0,
    /// `ANIM_OUT = 1` — window closing animation.
    AnimOut = 1,
    /// `ANIM_IN = 2` — window showing animation.
    AnimIn = 2,
}

impl EAnimation {
    /// Числовое значение варианта (C `int`).
    pub fn as_i32(self) -> i32 {
        self as i32
    }
}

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
// Dedup: Point / Size / CColor / HFont (Primitive.h, Color.h — W3-B140/W3-B132).
// ---------------------------------------------------------------------------

/// dedup wave2: `Point`/`Size` — канон `xtypes` (Primitive.h). Локальный
/// `impl new` удалён: канонический `new` тождествен по сигнатуре; derived
/// `Eq` канона корректен (баг `Primitive.h:171` не воспроизводится).
pub use xtypes::{Point, Size};

/// C++: `typedef int HFont;` (FontRenderer.h:5) — dedup.
pub type HFont = i32;

/// C++: `class CColor` (Color.h) — минимальная версия (dedup,
/// канонический порт — W3-B132): только `rgba` + флаг `init`, `Set`
/// (`operator=`), `SetDefault`, `operator unsigned int`. Канальные
/// прокси `r/g/b/a` здесь не нужны и не повторены (NEEDS).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CColor {
    pub rgba: u32,
    init: bool,
}

impl CColor {
    /// `CColor()`: `rgba = 0`, `init = false`.
    pub const fn new() -> Self {
        Self { rgba: 0, init: false }
    }
    /// `CColor(unsigned int)`: слово как есть, `init` остаётся `false`.
    pub const fn from_rgba(rgba: u32) -> Self {
        Self { rgba, init: false }
    }
    /// `Set(color)`: `rgba = color; init = true;`
    pub fn set(&mut self, color: u32) {
        self.rgba = color;
        self.init = true;
    }
    /// `operator=(color)` -> [`set`](Self::set); возвращает присвоенное.
    pub fn assign(&mut self, color: u32) -> u32 {
        self.set(color);
        color
    }
    /// `SetDefault(color)`: [`set`](Self::set) только если не `IsOk()`.
    pub fn set_default(&mut self, color: u32) {
        if !self.is_ok() {
            self.set(color);
        }
    }
    /// `IsOk()`: флаг `init`.
    pub const fn is_ok(&self) -> bool {
        self.init
    }
    /// `operator unsigned int()`.
    pub const fn to_rgba(&self) -> u32 {
        self.rgba
    }
}

impl Default for CColor {
    fn default() -> Self {
        Self::new()
    }
}

impl From<u32> for CColor {
    fn from(rgba: u32) -> Self {
        Self::from_rgba(rgba)
    }
}

impl From<CColor> for u32 {
    fn from(c: CColor) -> u32 {
        c.rgba
    }
}

// ---------------------------------------------------------------------------
// Dedup: минимальный CMenuAction (controls/Action.h:22-46, BaseItem.h).
// Канонический порт — W3-B146; здесь только поля, наблюдаемые из
// MessageBox.cpp, с дефолтами ctor'ов CMenuBaseItem + CMenuAction.
// ---------------------------------------------------------------------------

/// `class CMenuAction : public CMenuBaseItem` (Action.h:22) — dedup-подмножество.
///
/// Дефолты `new()` — дословно ctor'ы: `CMenuBaseItem()`
/// (BaseItem.cpp:23-45: `szName=""`, `charSize` через
/// `SetCharSize(QM_DEFAULTFONT)` => `font = 1`, `char_size = 26`,
/// `eTextAlignment = QM_TOPLEFT`) и `CMenuAction()` (Action.cpp:23-28).
/// `m_bLimitBySize`/`bIgnoreColorstring` в C++ ctor не инициализируются
/// (мусор) — здесь `false`, как в W3-B146.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuAction {
    /// `CMenuBaseItem::iFlags`.
    pub i_flags: u32,
    /// `CMenuBaseItem::pos` (`SetCoord` пишет сюда).
    pub pos: Point,
    /// `CMenuBaseItem::size`.
    pub size: Size,
    /// `CMenuBaseItem::charSize`.
    pub char_size: i32,
    /// `CMenuBaseItem::font`.
    pub font: HFont,
    /// `CMenuBaseItem::szName` (в C++ может быть NULL; здесь строка,
    /// пустая = NULL-ish, см. NEEDS).
    pub sz_name: String,
    /// `CMenuBaseItem::szStatusText` (NULL -> `None`).
    pub sz_status_text: Option<String>,
    /// `CMenuBaseItem::szTag` (NULL -> `None`).
    pub sz_tag: Option<String>,
    /// `CMenuBaseItem::colorBase`.
    pub color_base: CColor,
    /// `CMenuBaseItem::colorFocus`.
    pub color_focus: CColor,
    /// `CMenuBaseItem::eTextAlignment` (сырой `unsigned int`, как в C++).
    pub e_text_alignment: u32,
    /// `CMenuBaseItem::eFocusAnimation` (сырой; `QM_NOFOCUSANIMATION = 0`).
    pub e_focus_animation: u32,
    /// `CMenuBaseItem::eLetterCase` (сырой; `QM_NOLETTERCASE = 0`).
    pub e_letter_case: u32,
    /// `CMenuBaseItem::bDrawStroke`.
    pub b_draw_stroke: bool,
    /// `CMenuBaseItem::colorStroke`.
    pub color_stroke: CColor,
    /// `CMenuBaseItem::iStrokeWidth`.
    pub i_stroke_width: i32,
    /// `CMenuBaseItem::m_scPos` (render-позиция; в ctor C++ не ставится).
    pub sc_pos: Point,
    /// `CMenuBaseItem::m_scSize` (render-размер; в ctor C++ не ставится).
    pub sc_size: Size,
    /// `CMenuBaseItem::m_scChSize` (в ctor C++ не ставится).
    pub sc_ch_size: i32,

    /// `CMenuAction::m_bLimitBySize` (public). В C++ ctor не инициализировано.
    pub m_b_limit_by_size: bool,
    /// `CMenuAction::bIgnoreColorstring` (public). В C++ ctor не инициализировано.
    pub b_ignore_colorstring: bool,

    /// `m_pParent != NULL` после `AddItem` (в C++ сам указатель на родителя).
    parent_set: bool,
}

impl Default for MenuAction {
    fn default() -> Self {
        Self::new()
    }
}

impl MenuAction {
    /// `CMenuAction() : CMenuBaseItem()` (Action.cpp:23-28 поверх
    /// BaseItem.cpp:23-45).
    pub fn new() -> Self {
        Self {
            i_flags: 0,
            pos: Point::default(),
            size: Size::default(),
            char_size: UI_MED_CHAR_HEIGHT,
            font: QM_DEFAULTFONT + 1,
            sz_name: String::new(),
            sz_status_text: None,
            sz_tag: None,
            color_base: CColor::new(),
            color_focus: CColor::new(),
            e_text_alignment: QM_TOPLEFT,
            e_focus_animation: 0,
            e_letter_case: 0,
            b_draw_stroke: false,
            color_stroke: CColor::new(),
            i_stroke_width: 0,
            sc_pos: Point::default(),
            sc_size: Size::default(),
            sc_ch_size: 0,
            m_b_limit_by_size: false,
            b_ignore_colorstring: false,
            parent_set: false,
        }
    }

    /// `CMenuBaseItem::SetCoord(x, y)` (BaseItem.h:144): `pos.x = x; pos.y = y;`
    pub fn set_coord(&mut self, x: i32, y: i32) {
        self.pos.x = x;
        self.pos.y = y;
    }

    /// То же, что [`set_coord`](Self::set_coord), под именем оригинала.
    pub fn SetCoord(&mut self, x: i32, y: i32) {
        self.set_coord(x, y);
    }

    /// `CMenuBaseItem::SetSize(w, h)` (BaseItem.h:145).
    pub fn set_size(&mut self, w: i32, h: i32) {
        self.size.w = w;
        self.size.h = h;
    }

    /// `m_pParent` выставлен (пункт добавлен в `CMenuItemsHolder` через `AddItem`).
    pub fn parent_set(&self) -> bool {
        self.parent_set
    }
}

/// C++-имя класса (для traceability при интеграции).
pub type CMenuAction = MenuAction;

// ---------------------------------------------------------------------------
// Dedup: минимальный CMenuBackgroundBitmap (controls/BackgroundBitmap.h:28-39,
// поверх CMenuBitmap/Bitmap.h:23-56 и CMenuBaseItem).
// ---------------------------------------------------------------------------

/// `class CMenuBackgroundBitmap : public CMenuBitmap` — dedup-подмножество:
/// только поля, наблюдаемые из MessageBox.cpp (`bForceColor`, `colorBase`
/// базы, `iFlags`) и дефолты ctor'ов.
///
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuBackgroundBitmap {
    /// `CMenuBaseItem::iFlags`.
    pub i_flags: u32,
    /// `CMenuBaseItem::pos`.
    pub pos: Point,
    /// `CMenuBaseItem::size`.
    pub size: Size,
    /// `CMenuBaseItem::charSize`.
    pub char_size: i32,
    /// `CMenuBaseItem::font`.
    pub font: HFont,
    /// `CMenuBaseItem::szName`.
    pub sz_name: String,
    /// `CMenuBaseItem::colorBase` (в `_Init` MessageBox: `= uiPromptBgColor`).
    pub color_base: CColor,
    /// `CMenuBaseItem::colorFocus`.
    pub color_focus: CColor,
    /// `CMenuBaseItem::eTextAlignment` (сырой `unsigned int`).
    pub e_text_alignment: u32,

    /// `CMenuBitmap::szPic` (NULL -> `None`).
    pub sz_pic: Option<String>,
    /// `CMenuBitmap::szFocusPic` (NULL -> `None`).
    pub sz_focus_pic: Option<String>,
    /// `CMenuBitmap::szPressPic` (NULL -> `None`).
    pub sz_press_pic: Option<String>,
    /// `CMenuBitmap::eRenderMode`.
    pub e_render_mode: u32,
    /// `CMenuBitmap::eFocusRenderMode`.
    pub e_focus_render_mode: u32,
    /// `CMenuBitmap::ePressRenderMode`.
    pub e_press_render_mode: u32,

    /// `CMenuBackgroundBitmap::bForceWON` (если true — `szPic`, а не Steam-bg).
    pub b_force_won: bool,
    /// `CMenuBackgroundBitmap::bForceColor` («dialogs should set this»);
    /// MessageBox::_Init ставит `true`.
    pub b_force_color: bool,

    /// `m_pParent != NULL` после `AddItem`.
    parent_set: bool,
}

impl Default for MenuBackgroundBitmap {
    fn default() -> Self {
        Self::new()
    }
}

impl MenuBackgroundBitmap {
    /// `CMenuBackgroundBitmap() : CMenuBitmap()` (BackgroundBitmap.cpp:28-34
    /// поверх Bitmap.cpp:24-28 и BaseItem.cpp:23-45): картинки нет,
    /// рендер-режимы `QM_DRAWNORMAL`, `iFlags = QMF_INACTIVE|QMF_DISABLESCAILING`.
    pub fn new() -> Self {
        Self {
            i_flags: QMF_INACTIVE | QMF_DISABLESCAILING,
            pos: Point::default(),
            size: Size::default(),
            char_size: UI_MED_CHAR_HEIGHT,
            font: QM_DEFAULTFONT + 1,
            sz_name: String::new(),
            color_base: CColor::new(),
            color_focus: CColor::new(),
            e_text_alignment: QM_TOPLEFT,
            sz_pic: None,
            sz_focus_pic: None,
            sz_press_pic: None,
            e_render_mode: QM_DRAWNORMAL,
            e_focus_render_mode: QM_DRAWNORMAL,
            e_press_render_mode: QM_DRAWNORMAL,
            b_force_won: false,
            b_force_color: false,
            parent_set: false,
        }
    }

    /// `m_pParent` выставлен (пункт добавлен через `AddItem`).
    pub fn parent_set(&self) -> bool {
        self.parent_set
    }

    /// `CMenuBaseItem::SetCoord(x, y)` (BaseItem.h:144).
    pub fn set_coord(&mut self, x: i32, y: i32) {
        self.pos.x = x;
        self.pos.y = y;
    }

    /// `CMenuBaseItem::SetSize(w, h)` (BaseItem.h:145).
    pub fn set_size(&mut self, w: i32, h: i32) {
        self.size.w = w;
        self.size.h = h;
    }
}

/// C++-имя класса (для traceability при интеграции).
pub type CMenuBackgroundBitmap = MenuBackgroundBitmap;

// ---------------------------------------------------------------------------
// Dedup: минимальный CMenuBaseWindow (controls/BaseWindow.h:24-107,
// поверх CMenuItemsHolder/ItemsHolder.h и CMenuBaseItem).
// Канонический порт BaseWindow — отдельный батч; здесь — то, что нужно
// MessageBox: поля базы пункта, `background`, список пунктов, `m_bInit`,
// стек окон и транзишен.
// ---------------------------------------------------------------------------

/// Какой пункт зарегистрирован в `CMenuItemsHolder::m_pItems`.
///
/// В C++ там сырые указатели на пункты; здесь — идентичность пункта
/// внутри [`MenuMessageBox`] (порядок списка = порядок `AddItem`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MenuItemKind {
    /// Поле `background` базового окна (`CMenuBackgroundBitmap`).
    Background,
    /// Приватная метка `CMenuMessageBox::dlgMessage` ([`MenuAction`]).
    DlgMessage,
}

/// `class CMenuBaseWindow : public CMenuItemsHolder` (BaseWindow.h:24) —
/// dedup-подмножество.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuBaseWindow {
    /// `CMenuBaseItem::iFlags` (ctor MessageBox: `|= QMF_INACTIVE`).
    pub i_flags: u32,
    /// `CMenuBaseItem::pos`.
    pub pos: Point,
    /// `CMenuBaseItem::size` (в `_Init` MessageBox копируется в метку).
    pub size: Size,
    /// `CMenuBaseItem::charSize`.
    pub char_size: i32,
    /// `CMenuBaseItem::font`.
    pub font: HFont,
    /// `CMenuBaseItem::szName` (ставится в ctor BaseWindow.cpp:26).
    pub sz_name: String,
    /// `CMenuBaseItem::szStatusText` (NULL -> `None`).
    pub sz_status_text: Option<String>,
    /// `CMenuBaseItem::szTag` (NULL -> `None`).
    pub sz_tag: Option<String>,
    /// `CMenuBaseItem::colorBase`.
    pub color_base: CColor,
    /// `CMenuBaseItem::colorFocus`.
    pub color_focus: CColor,
    /// `CMenuBaseItem::eTextAlignment` (сырой `unsigned int`).
    pub e_text_alignment: u32,

    /// `CMenuItemsHolder::m_pItems` (protected в C++; доступ — [`items`](Self::items)).
    items: Vec<MenuItemKind>,
    /// `CMenuItemsHolder::m_bInit` (ctor ItemsHolder.cpp:25: `false`).
    was_init: bool,
    /// `CMenuItemsHolder::m_iCursor` (`0` в ctor, ItemsHolder.cpp:24).
    cursor: i32,
    /// `CMenuItemsHolder::m_iCursorPrev` (`0` в ctor).
    cursor_prev: i32,

    /// `CMenuBaseWindow::bAllowDrag` (public; ctor: `false`, BaseWindow.cpp:24).
    pub b_allow_drag: bool,
    /// `CMenuBaseWindow::eTransitionType` (public; ctor зовёт `DisableTransition()`).
    pub e_transition_type: EAnimation,
    /// `CMenuBaseWindow::background` (public, BaseWindow.h:85).
    pub background: MenuBackgroundBitmap,

    /// `CMenuBaseWindow::m_bHolding` (protected; ctor: `false`).
    holding: bool,
    /// `CMenuBaseWindow::m_pStack` (protected): здесь — [`WindowStackId`].
    stack: WindowStackId,
}

impl MenuBaseWindow {
    /// `CMenuBaseWindow(name) : CMenuItemsHolder()` (BaseWindow.cpp:22-29
    /// поверх ItemsHolder.cpp:23-29 и BaseItem.cpp:23-45):
    /// `bAllowDrag = false`, `m_bHolding = false`, `szName = name`,
    /// `m_pStack = &uiStatic.menu`, `DisableTransition()`.
    pub fn new(name: &str) -> Self {
        let mut w = Self {
            i_flags: 0,
            pos: Point::default(),
            size: Size::default(),
            char_size: UI_MED_CHAR_HEIGHT,
            font: QM_DEFAULTFONT + 1,
            sz_name: name.to_string(),
            sz_status_text: None,
            sz_tag: None,
            color_base: CColor::new(),
            color_focus: CColor::new(),
            e_text_alignment: QM_TOPLEFT,
            items: Vec::new(),
            was_init: false,
            cursor: 0,
            cursor_prev: 0,
            b_allow_drag: false,
            e_transition_type: EAnimation::AnimNo,
            background: MenuBackgroundBitmap::new(),
            holding: false,
            stack: WindowStackId::Menu,
        };
        w.disable_transition(); // DisableTransition() (BaseWindow.cpp:28) — повторно AnimNo
        w
    }

    /// `szName`.
    pub fn name(&self) -> &str {
        &self.sz_name
    }

    /// `CMenuBaseWindow::WindowStack()` (BaseWindow.h:87-90) — `m_pStack`.
    pub fn window_stack(&self) -> WindowStackId {
        self.stack
    }

    /// `CMenuItemsHolder::WasInit()` (ItemsHolder.h:74) — `m_bInit`.
    pub fn was_init(&self) -> bool {
        self.was_init
    }

    /// Зарегистрированные пункты (`m_pItems`) в порядке `AddItem`.
    pub fn items(&self) -> &[MenuItemKind] {
        &self.items
    }

    /// `CMenuItemsHolder::ItemCount()` (ItemsHolder.h:73).
    pub fn item_count(&self) -> usize {
        self.items.len()
    }

    /// `CMenuItemsHolder::GetCursor()` (ItemsHolder.h:71).
    pub fn cursor(&self) -> i32 {
        self.cursor
    }

    /// `CMenuItemsHolder::GetCursorPrev()` (ItemsHolder.h:72).
    pub fn cursor_prev(&self) -> i32 {
        self.cursor_prev
    }

    /// `CMenuBaseWindow::DisableTransition()` (BaseWindow.h:65):
    /// `eTransitionType = ANIM_NO`.
    pub fn disable_transition(&mut self) {
        self.e_transition_type = EAnimation::AnimNo;
    }

    /// Регистрация пункта: `m_pItems.AddToTail(&item)` — первая строка
    /// `CMenuItemsHolder::AddItem` (ItemsHolder.cpp:510). Остальные побочки
    /// `AddItem` (`m_pParent`, сброс флагов, `Init()`) вызывающий применяет
    /// к самому объекту пункта, как в [`MenuMessageBox::_init`].
    pub fn add_item(&mut self, kind: MenuItemKind) {
        self.items.push(kind);
    }

    /// То же, что [`add_item`](Self::add_item), под именем оригинала.
    pub fn AddItem(&mut self, kind: MenuItemKind) {
        self.add_item(kind);
    }

    /// `CMenuBaseItem::SetCoord(x, y)` (BaseItem.h:144).
    pub fn set_coord(&mut self, x: i32, y: i32) {
        self.pos.x = x;
        self.pos.y = y;
    }

    /// `CMenuBaseItem::SetSize(w, h)` (BaseItem.h:145).
    pub fn set_size(&mut self, w: i32, h: i32) {
        self.size.w = w;
        self.size.h = h;
    }
}

/// C++-имя базового класса (для traceability при интеграции).
pub type CMenuBaseWindow = MenuBaseWindow;

/// `typedef CMenuBaseWindow BaseClass;` (MessageBox.h:24) — на уровне модуля,
/// как в W3-B148.
pub type BaseClass = MenuBaseWindow;

// ---------------------------------------------------------------------------
// CMenuMessageBox (MessageBox.h:21-33, MessageBox.cpp:22-44)
// ---------------------------------------------------------------------------

/// `class CMenuMessageBox : public CMenuBaseWindow` (MessageBox.h:21-33).
///
/// Композиция вместо наследования: поле `base` — базовый подобъект
/// ([`MenuBaseWindow`]), поле `dlg_message` — приватная метка
/// `CMenuAction dlgMessage` (MessageBox.h:32).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuMessageBox {
    /// Базовый подобъект `CMenuBaseWindow` (`BaseClass` subobject).
    base: MenuBaseWindow,
    /// `CMenuAction dlgMessage;` (private, MessageBox.h:32).
    dlg_message: MenuAction,
}

impl MenuMessageBox {
    /// Дефолтное имя из заголовка: `name = "Unnamed MessageBox"` (MessageBox.h:26).
    pub const DEFAULT_NAME: &'static str = "Unnamed MessageBox";

    /// `CMenuMessageBox(name) : BaseClass(name) { iFlags |= QMF_INACTIVE; }`
    /// (MessageBox.cpp:22-25). Именно `|=`: биты базы не сбрасываются
    /// (ctor базы ставит `iFlags = 0`, итог — ровно `QMF_INACTIVE`).
    pub fn new(name: &str) -> Self {
        let mut base = MenuBaseWindow::new(name);
        base.i_flags |= QMF_INACTIVE;
        Self {
            base,
            dlg_message: MenuAction::new(),
        }
    }

    /// То же, что [`new`](Self::new) (явное имя — алиас ctor'а с аргументом).
    pub fn with_name(name: &str) -> Self {
        Self::new(name)
    }

    /// `CMenuMessageBox()` с дефолтным именем `"Unnamed MessageBox"`.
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

    /// `iFlags` базового окна (унаследованное поле `CMenuBaseItem`).
    pub fn i_flags(&self) -> u32 {
        self.base.i_flags
    }

    /// `size` базового окна (унаследованное поле `CMenuBaseItem`).
    pub fn size(&self) -> Size {
        self.base.size
    }

    /// `background` базового окна (public-поле `CMenuBaseWindow`, BaseWindow.h:85).
    pub fn background(&self) -> &MenuBackgroundBitmap {
        &self.base.background
    }

    /// `background` базового окна (изменяемый).
    pub fn background_mut(&mut self) -> &mut MenuBackgroundBitmap {
        &mut self.base.background
    }

    /// Приватная метка `dlgMessage` (MessageBox.h:32).
    pub fn dlg_message(&self) -> &MenuAction {
        &self.dlg_message
    }

    /// Приватная метка `dlgMessage` (изменяемая).
    pub fn dlg_message_mut(&mut self) -> &mut MenuAction {
        &mut self.dlg_message
    }

    /// Текущий текст метки (`dlgMessage.szName`).
    pub fn message_text(&self) -> &str {
        &self.dlg_message.sz_name
    }

    /// `CMenuBaseItem::SetCoord(x, y)` окна (унаследовано).
    pub fn set_coord(&mut self, x: i32, y: i32) {
        self.base.set_coord(x, y);
    }

    /// `CMenuBaseItem::SetSize(w, h)` окна (унаследовано).
    pub fn set_size(&mut self, w: i32, h: i32) {
        self.base.set_size(w, h);
    }

    /// `void SetMessage(const char *sz)` (MessageBox.cpp:41-44):
    /// `dlgMessage.szName = sz;` — plain присваивание без копирования
    /// в C++ (указатель); здесь — owned `String`-копия.
    pub fn set_message(&mut self, sz: &str) {
        self.dlg_message.sz_name = sz.to_string();
    }

    /// То же, что [`set_message`](Self::set_message), под именем оригинала.
    pub fn SetMessage(&mut self, sz: &str) {
        self.set_message(sz);
    }

    /// `SetMessage(NULL)`-вариант: в C++ `szName = NULL`, здесь —
    /// пустая строка (NULL не представим в owned-модели, см. NEEDS).
    pub fn set_message_opt(&mut self, sz: Option<&str>) {
        self.dlg_message.sz_name = sz.map(str::to_string).unwrap_or_default();
    }

    /// `CMenuItemsHolder::Init()` (ItemsHolder.cpp:262-274) поверх
    /// переопределённого `_Init`: при `!WasInit()` — `m_bInit = true`,
    /// `_Init()`, (ветка `LoadRES` по `m_szResFile` здесь не моделируется:
    /// MessageBox её не ставит). Повторный `Init()` — no-op.
    ///
    /// `ui_prompt_bg_color` — текущее значение глобалки `uiPromptBgColor`.
    pub fn init(&mut self, ui_prompt_bg_color: u32) {
        if !self.base.was_init() {
            self.base.was_init = true;
            self._init(ui_prompt_bg_color);
        }
    }

    /// То же, что [`init`](Self::init), под именем оригинала.
    pub fn Init(&mut self, ui_prompt_bg_color: u32) {
        self.init(ui_prompt_bg_color);
    }

    /// [`init`](Self::init) с дефолтным цветом [`UI_PROMPT_BG_COLOR`].
    pub fn init_default(&mut self) {
        self.init(UI_PROMPT_BG_COLOR);
    }

    /// `void CMenuMessageBox::_Init() override` (MessageBox.cpp:27-39) —
    /// дословно, в том же порядке:
    ///
    /// 1. `background.bForceColor = true;`
    /// 2. `background.colorBase = uiPromptBgColor;` (`operator=` -> `Set`)
    /// 3. `dlgMessage.eTextAlignment = QM_CENTER;`
    /// 4. `dlgMessage.iFlags = QMF_INACTIVE|QMF_DROPSHADOW;` (присваивание, не `|=`)
    /// 5. `dlgMessage.SetCoord(0, 0);`
    /// 6. `dlgMessage.size = size;` (снапшот размера окна на момент `_Init`)
    /// 7. `AddItem(background); AddItem(dlgMessage);`
    ///
    /// Прямой вызов в обход [`init`](Self::init) (как внутренний вызов
    /// `_Init()` из `Init()` в C++) повторно добавит пункты — верность оригиналу.
    pub fn _init(&mut self, ui_prompt_bg_color: u32) {
        self.base.background.b_force_color = true;
        self.base.background.color_base.assign(ui_prompt_bg_color);

        self.dlg_message.e_text_alignment = QM_CENTER;
        self.dlg_message.i_flags = QMF_INACTIVE | QMF_DROPSHADOW;
        self.dlg_message.set_coord(0, 0);
        self.dlg_message.size = self.base.size;

        // AddItem(background) (ItemsHolder.cpp:508-515): регистрация +
        // m_pParent = this, сброс HASMOUSEFOCUS|HIDDENBYPARENT, Init() (no-op).
        self.base.background.parent_set = true;
        self.base.background.i_flags &= !(QMF_HASMOUSEFOCUS | QMF_HIDDENBYPARENT);
        self.base.add_item(MenuItemKind::Background);

        // AddItem(dlgMessage): те же побочки на самой метке.
        self.dlg_message.parent_set = true;
        self.dlg_message.i_flags &= !(QMF_HASMOUSEFOCUS | QMF_HIDDENBYPARENT);
        self.base.add_item(MenuItemKind::DlgMessage);
    }

    /// То же, что [`_init`](Self::_init), под именем оригинала.
    pub fn _Init(&mut self, ui_prompt_bg_color: u32) {
        self._init(ui_prompt_bg_color);
    }
}

impl Default for MenuMessageBox {
    /// Как `CMenuMessageBox()` без аргумента: имя `"Unnamed MessageBox"`.
    fn default() -> Self {
        Self::with_default_name()
    }
}

/// C++-имя класса (для traceability при интеграции).
pub type CMenuMessageBox = MenuMessageBox;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ctor_default_name_and_inactive_flag() {
        let w = MenuMessageBox::with_default_name();
        assert_eq!(w.name(), "Unnamed MessageBox");
        assert_eq!(MenuMessageBox::DEFAULT_NAME, "Unnamed MessageBox");
        // ctor базы ставит iFlags = 0, тело ctor'а MessageBox делает |=.
        assert_eq!(w.i_flags(), QMF_INACTIVE);
        assert_eq!(w.base().i_flags, QMF_INACTIVE);
        // До Init метка — дефолт CMenuAction/CMenuBaseItem.
        assert!(!w.dlg_message().parent_set());
        assert_eq!(w.base().item_count(), 0);
        assert!(!w.base().was_init());
        // Default = ctor без аргумента.
        assert_eq!(MenuMessageBox::default(), w);
    }

    #[test]
    fn ctor_explicit_name_and_with_name_alias() {
        let w = MenuMessageBox::new("Error");
        assert_eq!(w.name(), "Error");
        assert_eq!(w.base().name(), "Error");
        assert_eq!(w.base().window_stack(), WindowStackId::Menu);
        assert_eq!(MenuMessageBox::with_name("Error"), w);
    }

    #[test]
    fn base_window_ctor_defaults() {
        let b = MenuBaseWindow::new("W");
        assert_eq!(b.name(), "W");
        assert_eq!(b.window_stack(), WindowStackId::Menu);
        assert!(!b.b_allow_drag);
        assert_eq!(b.e_transition_type, EAnimation::AnimNo);
        assert_eq!(b.e_transition_type.as_i32(), 0);
        assert_eq!((b.cursor(), b.cursor_prev()), (0, 0));
        // BackgroundBitmap ctor: QMF_INACTIVE|QMF_DISABLESCAILING, без принуждения цвета.
        assert_eq!(b.background.i_flags, QMF_INACTIVE | QMF_DISABLESCAILING);
        assert!(!b.background.b_force_won);
        assert!(!b.background.b_force_color);
        assert_eq!(b.background.sz_pic, None);
    }

    #[test]
    fn item_defaults_match_baseitem_and_action_ctors() {
        let a = MenuAction::new();
        assert_eq!(a.i_flags, 0);
        assert_eq!(a.sz_name, "");
        assert_eq!(a.font, QM_DEFAULTFONT + 1);
        assert_eq!(a.char_size, UI_MED_CHAR_HEIGHT);
        assert_eq!(a.e_text_alignment, QM_TOPLEFT);
        let mut a = a;
        a.SetCoord(3, 4);
        assert_eq!(a.pos, Point::new(3, 4));
    }

    #[test]
    fn init_sets_background_dlg_and_registers_items_in_order() {
        let mut w = MenuMessageBox::with_default_name();
        w.base_mut().size = Size::new(640, 480);
        w.init_default();

        // background: bForceColor + uiPromptBgColor (дефолт глобалки).
        assert!(w.background().b_force_color);
        assert_eq!(w.background().color_base.rgba, 0xFF38_3838);
        assert_eq!(w.background().color_base.to_rgba(), UI_PROMPT_BG_COLOR);
        assert!(w.background().color_base.is_ok()); // operator= -> Set

        // dlgMessage: центр, INACTIVE|DROPSHADOW (присваивание), (0,0), размер окна.
        let dlg = w.dlg_message();
        assert_eq!(dlg.e_text_alignment, QM_CENTER);
        assert_eq!(dlg.i_flags, QMF_INACTIVE | QMF_DROPSHADOW);
        assert_eq!(dlg.pos, Point::new(0, 0));
        assert_eq!(dlg.size, Size::new(640, 480));

        // AddItem(background); AddItem(dlgMessage) — порядок и побочки.
        assert_eq!(
            w.base().items(),
            &[MenuItemKind::Background, MenuItemKind::DlgMessage]
        );
        assert_eq!(w.base().item_count(), 2);
        assert!(w.background().parent_set());
        assert!(w.dlg_message().parent_set());
        assert!(w.base().was_init());
    }

    #[test]
    fn init_uses_passed_prompt_bg_color_global() {
        let mut w = MenuMessageBox::new("X");
        w.init(0x1122_3344);
        assert_eq!(w.background().color_base.rgba, 0x1122_3344);
        assert!(w.background().b_force_color);
    }

    #[test]
    fn init_guard_blocks_second_init_but_direct_init_duplicates() {
        let mut w = MenuMessageBox::with_default_name();
        w.init_default();
        // Повторный Init(): no-op (m_bInit уже true) — ни цвета, ни пунктов.
        w.init(0xDEAD_BEEF);
        w.Init(0xDEAD_BEEF);
        assert_eq!(w.background().color_base.rgba, UI_PROMPT_BG_COLOR);
        assert_eq!(w.base().item_count(), 2);
        // Прямой _Init (виртуальный вызов внутри Init в C++) — без защиты:
        // пункты добавятся повторно, как в оригинале.
        w._init(0xDEAD_BEEF);
        assert_eq!(w.background().color_base.rgba, 0xDEAD_BEEF);
        assert_eq!(w.base().item_count(), 4);
        assert_eq!(w.base().items()[2], MenuItemKind::Background);
        assert_eq!(w.base().items()[3], MenuItemKind::DlgMessage);
    }

    #[test]
    fn dlg_size_is_snapshot_of_window_size_at_init_time() {
        let mut w = MenuMessageBox::with_default_name();
        w.set_size(320, 200);
        w.init_default();
        assert_eq!(w.dlg_message().size, Size::new(320, 200));
        // Поздний ресайз окна метку не двигает: в _Init было `dlgMessage.size = size`.
        w.set_size(800, 600);
        w.base_mut().pos = Point::new(9, 9);
        assert_eq!(w.size(), Size::new(800, 600));
        assert_eq!(w.dlg_message().size, Size::new(320, 200));
    }

    #[test]
    fn additem_clears_background_focus_bits_but_keeps_ctor_flags() {
        let mut w = MenuMessageBox::with_default_name();
        // Взведём биты, которые AddItem сбрасывает (ItemsHolder.cpp:512).
        w.background_mut().i_flags |= QMF_HASMOUSEFOCUS | QMF_HIDDENBYPARENT;
        w.init_default();
        // Остались только ctor'ные INACTIVE|DISABLESCAILING фона.
        assert_eq!(
            w.background().i_flags,
            QMF_INACTIVE | QMF_DISABLESCAILING
        );
        // У метки iFlags в _Init присвоены заново — чужих битов не было и нет.
        assert_eq!(w.dlg_message().i_flags, QMF_INACTIVE | QMF_DROPSHADOW);
    }

    #[test]
    fn set_message_variants() {
        let mut w = MenuMessageBox::with_default_name();
        assert_eq!(w.message_text(), "");

        w.set_message("Server is full");
        assert_eq!(w.message_text(), "Server is full");
        assert_eq!(w.dlg_message().sz_name, "Server is full");

        // CamelCase-алиас оригинала.
        w.SetMessage("Second");
        assert_eq!(w.message_text(), "Second");

        // Some/None-форма: None моделирует SetMessage(NULL) -> szName = NULL.
        w.set_message_opt(Some("Third"));
        assert_eq!(w.message_text(), "Third");
        w.set_message_opt(None);
        assert_eq!(w.message_text(), "");
        assert_eq!(w.dlg_message().sz_name, "");
    }
}
