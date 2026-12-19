//! BaseItem.h/.cpp -- base menu item (Xash3D mainui, a1batross, GPL-3.0-or-later)
//!
//! Порт `xash3d/mainui/controls/BaseItem.h` (209 строк) + `BaseItem.cpp`
//! (337 строк): базовый класс пункта меню `CMenuBaseItem`.
//!
//! # Адаптации (явно, не молча)
//! - Виртуальные методы C++ -> трейт [`MenuItem`] с default-реализациями,
//!   делегирующими в inherent-методы [`CMenuBaseItem`] (базовая логика).
//!   `CalcPosition`/`CalcSizes` в трейте диспетчеризуют виртуальный
//!   `IsAbsolutePositioned()` производного типа; inherent-версии на голом
//!   `CMenuBaseItem` всегда absolute=false (как база C++).
//!   `ToggleVisibility`/`SetVisibility` в трейте вызывают виртуальные
//!   `Show`/`Hide`/`IsVisible` (как inline в C++).
//! - Глобалы движка (`uiStatic.scaleX/Y`, `ScreenWidth/Height`,
//!   `uiPromptTextColor`, `uiPromptFocusColor`, `uiInputFgColor`)
//!   -> трейт [`UiGlobals`] + готовая структура [`MenuGlobals`] (DEDUP).
//!   Сигнатуры C++ без аргументов получают параметр `ctx: &dyn UiGlobals`.
//! - `EngFuncs::PlayLocalSound`, `CL_IsActive`, `Con_DPrintf` ->
//!   трейт [`EngineFuncs`] (DEDUP) + записывающий [`RecordingEngine`] для тестов.
//! - Родитель `CMenuItemsHolder* m_pParent` -> [`ItemsHolderLike`] (DEDUP)
//!   и сырой fat-pointer `Option<*const dyn ItemsHolderLike>` (как в C++:
//!   родитель обязан жить дольше потомка; `Parent()` разыменовывает его).
//!   Шаблонный `Parent<T>()` -> `ParentAs<T>()` с непроверяемым кастом (NEEDS).
//! - `szName/szStatusText/szTag` (`const char*`) -> `String`/`Option<String>`;
//!   `m_bAllocName` сохранён как флаг (в C++ он освобождает `szName` в
//!   деструкторе; в Rust владеет `String`, `Drop` не нужен).
//! - `CEventCallback` (DEDUP EventSystem.h): union-варианты
//!   (func/void/IH-функции-члены/команда) схлопнуты в один
//!   `Box<dyn FnMut(&mut CMenuBaseItem)>`; `pExtra` отброшен (NEEDS dedup).
//!   Вызов в `_Event` повторяет C++: callback временно забирается из поля
//!   (`mem::take`, аналог копирования `CEventCallback callback = onX;`)
//!   и кладётся обратно после вызова.
//! - `Point`/`Size`/`ETextAlignment`/`EFocusAnimation`/`ELetterCase`,
//!   флаги `QMF_*`, `EFontSizes`/`HFont`/высоты шрифтов, коды событий
//!   `QM_*` -- минимальные локальные копии из Primitive.h / FontRenderer.h /
//!   EventSystem.h, все помечены DEDUP. `Point::Scale()`/`Size::Scale()`
//!   берут скейл из [`UiGlobals`] вместо глобала `uiStatic`.
//!   Баг Primitive.h (`operator-(Point, Size)` складывает вместо вычитания
//!   и `Size::operator==` сравнивает только `w`) НЕ воспроизведён: корректные
//!   `Sub`/`Eq` -- это не наш файл, чиниться будет при dedup Primitive.
//! - `SetInactive(bool visible)`: имя параметра сохранено как в C++
//!   (вводит в заблуждение: `true` = выставить QMF_INACTIVE).
//! - Закомментированная ветка `command` в `KeyValueData` C++ не реализована
//!   (в оригинале это комментарий -- сохранён как комментарий и здесь).

#![allow(non_snake_case, non_camel_case_types, dead_code)]


// === DEDUP(Primitive.h): BIT / QMF_* / выравнивание текста =================
/// DEDUP(Primitive.h:54): `QMF_GRAYED`.
pub const QMF_GRAYED: u32 = 1 << 1;
/// DEDUP(Primitive.h:55): `QMF_INACTIVE`.
pub const QMF_INACTIVE: u32 = 1 << 2;
/// DEDUP(Primitive.h:57): `QMF_SILENT`.
pub const QMF_SILENT: u32 = 1 << 5;
/// DEDUP(Primitive.h:64): `QMF_DISABLESCAILING` (опечатка сохранена).
pub const QMF_DISABLESCAILING: u32 = 1 << 13;
/// DEDUP(Primitive.h:69): `QMF_HIDDEN`.
pub const QMF_HIDDEN: u32 = 1 << 31;

/// DEDUP(Primitive.h:75): `QM_CENTER`.
pub const QM_CENTER: u32 = 0;
/// DEDUP(Primitive.h:76): `QM_TOP`.
pub const QM_TOP: u32 = 1 << 0;
/// DEDUP(Primitive.h:77): `QM_BOTTOM`.
pub const QM_BOTTOM: u32 = 1 << 1;
/// DEDUP(Primitive.h:78): `QM_LEFT`.
pub const QM_LEFT: u32 = 1 << 2;
/// DEDUP(Primitive.h:79): `QM_RIGHT`.
pub const QM_RIGHT: u32 = 1 << 3;
/// DEDUP(Primitive.h:81): `QM_TOPLEFT`.
pub const QM_TOPLEFT: u32 = QM_TOP | QM_LEFT;
/// DEDUP(Primitive.h:82): `QM_TOPRIGHT`.
pub const QM_TOPRIGHT: u32 = QM_TOP | QM_RIGHT;
/// DEDUP(Primitive.h:83): `QM_BOTTOMLEFT`.
pub const QM_BOTTOMLEFT: u32 = QM_BOTTOM | QM_LEFT;
/// DEDUP(Primitive.h:84): `QM_BOTTOMRIGHT`.
pub const QM_BOTTOMRIGHT: u32 = QM_BOTTOM | QM_RIGHT;

/// DEDUP(Primitive.h:73): `ETextAlignment` -- в C++ битовый enum, поле
/// `eTextAlignment` имеет тип `unsigned int`, поэтому здесь алиас `u32`.
pub type ETextAlignment = u32;

/// DEDUP(Primitive.h:87-92): `EFocusAnimation`.
#[repr(i32)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EFocusAnimation {
    QM_NOFOCUSANIMATION = 0,
    QM_HIGHLIGHTIFFOCUS = 1,
    QM_PULSEIFFOCUS = 2,
}
impl Default for EFocusAnimation {
    fn default() -> Self {
        EFocusAnimation::QM_NOFOCUSANIMATION
    }
}

/// DEDUP(Primitive.h:94-99): `ELetterCase`.
#[repr(i32)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ELetterCase {
    QM_NOLETTERCASE = 0,
    QM_LOWERCASE = 1,
    QM_UPPERCASE = 2,
}
impl Default for ELetterCase {
    fn default() -> Self {
        ELetterCase::QM_NOLETTERCASE
    }
}

// === DEDUP(EventSystem.h): коды событий menuEvent_e =========================
/// DEDUP(EventSystem.h:69): `QM_GOTFOCUS`.
pub const QM_GOTFOCUS: i32 = 1;
/// DEDUP(EventSystem.h:70): `QM_LOSTFOCUS`.
pub const QM_LOSTFOCUS: i32 = 2;
/// DEDUP(EventSystem.h:71): `QM_RELEASED`.
pub const QM_RELEASED: i32 = 3;
/// DEDUP(EventSystem.h:72): `QM_CHANGED`.
pub const QM_CHANGED: i32 = 4;
/// DEDUP(EventSystem.h:73): `QM_PRESSED`.
pub const QM_PRESSED: i32 = 5;
/// DEDUP(EventSystem.h:74): `QM_IMRESIZED` (в `_Event` не обрабатывается).
pub const QM_IMRESIZED: i32 = 6;

// === DEDUP(FontRenderer.h): HFont / высоты / EFontSizes =====================
/// DEDUP(FontRenderer.h:5): `typedef int HFont`.
pub type HFont = i32;
/// DEDUP(FontRenderer.h:19): `UI_SMALL_CHAR_HEIGHT`.
pub const UI_SMALL_CHAR_HEIGHT: i32 = 20;
/// DEDUP(FontRenderer.h:22): `UI_MED_CHAR_HEIGHT`.
pub const UI_MED_CHAR_HEIGHT: i32 = 26;
/// DEDUP(FontRenderer.h:29): `UI_BIG_CHAR_HEIGHT` (без CS16CLIENT).
pub const UI_BIG_CHAR_HEIGHT: i32 = 40;

/// DEDUP(FontRenderer.h:32-46): `EFontSizes`. Значения без `CLIENT_DLL`:
/// `QM_DEFAULTFONT=0`, дальше по порядку. `QM_LIGHTBLUR/QM_HEAVYBLUR`
/// существуют только под `MAINUI_RENDER_PICBUTTON_TEXT` в C++; здесь
/// включены всегда (в `SetCharSize` обрабатываются как default/bold).
#[repr(i32)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EFontSizes {
    QM_DEFAULTFONT = 0,
    QM_SMALLFONT = 1,
    QM_BIGFONT = 2,
    QM_BOLDFONT = 3,
    QM_LIGHTBLUR = 4,
    QM_HEAVYBLUR = 5,
}

// === DEDUP(BaseMenu.cpp): цвета по умолчанию =================================
/// DEDUP(BaseMenu.cpp:70): `uiPromptTextColor`.
pub const UI_PROMPT_TEXT_COLOR: u32 = 0xFFF0B418;
/// DEDUP(BaseMenu.cpp:71): `uiPromptFocusColor`.
pub const UI_PROMPT_FOCUS_COLOR: u32 = 0xFFFFFF00;
/// DEDUP(BaseMenu.cpp:74): `uiInputFgColor`.
pub const UI_INPUT_FG_COLOR: u32 = 0xFF555555;

// === DEDUP(BaseMenu.h / Utils.h / Primitive.h): глобалы uiStatic ============
/// DEDUP: доступное чтение глобалов меню (`uiStatic`, `ScreenWidth/Height`,
/// цвета по умолчанию) без глобального состояния.
pub trait UiGlobals {
    /// `ScreenWidth` (Utils.h:72) в пикселях.
    fn screen_width(&self) -> i32;
    /// `ScreenHeight` в пикселях.
    fn screen_height(&self) -> i32;
    /// `uiStatic.scaleX`.
    fn scale_x(&self) -> f32;
    /// `uiStatic.scaleY`.
    fn scale_y(&self) -> f32;
    /// `uiPromptTextColor`.
    fn prompt_text_color(&self) -> u32 {
        UI_PROMPT_TEXT_COLOR
    }
    /// `uiPromptFocusColor`.
    fn prompt_focus_color(&self) -> u32 {
        UI_PROMPT_FOCUS_COLOR
    }
    /// `uiInputFgColor`.
    fn input_fg_color(&self) -> u32 {
        UI_INPUT_FG_COLOR
    }
}

/// DEDUP: снимок подмножества `uiStatic_t` + размеров экрана (`gpGlobals`).
#[derive(Clone, Copy, Debug)]
pub struct MenuGlobals {
    pub screen_width: i32,
    pub screen_height: i32,
    pub scale_x: f32,
    pub scale_y: f32,
    pub prompt_text_color: u32,
    pub prompt_focus_color: u32,
    pub input_fg_color: u32,
}
impl Default for MenuGlobals {
    /// Экран 1024x768, масштаб 1.0, цвета -- константы BaseMenu.cpp выше.
    fn default() -> Self {
        MenuGlobals {
            screen_width: 1024,
            screen_height: 768,
            scale_x: 1.0,
            scale_y: 1.0,
            prompt_text_color: UI_PROMPT_TEXT_COLOR,
            prompt_focus_color: UI_PROMPT_FOCUS_COLOR,
            input_fg_color: UI_INPUT_FG_COLOR,
        }
    }
}
impl UiGlobals for MenuGlobals {
    fn screen_width(&self) -> i32 {
        self.screen_width
    }
    fn screen_height(&self) -> i32 {
        self.screen_height
    }
    fn scale_x(&self) -> f32 {
        self.scale_x
    }
    fn scale_y(&self) -> f32 {
        self.scale_y
    }
    fn prompt_text_color(&self) -> u32 {
        self.prompt_text_color
    }
    fn prompt_focus_color(&self) -> u32 {
        self.prompt_focus_color
    }
    fn input_fg_color(&self) -> u32 {
        self.input_fg_color
    }
}

// === DEDUP(Primitive.h): Point / Size ========================================
// DEDUP wave2-retry: канон `xtypes::{Point, Size}` (Primitive.h). Бывшие
// `Scale(&dyn UiGlobals)` -> `scale(ctx.scale_x(), ctx.scale_y())`,
// `AddVertical(&Size)`/`AddHorizontal(&Size)` -> `add_vertical(h)`/
// `add_horizontal(w)`, `Point+Size`/`Point+=Size` -> `Point+/-Point(w,h)`,
// `*f32`/`/f32` -> `scale(s, s)` / явное деление (orphan rule).
pub use xtypes::{Point, Size};

// === DEDUP(Color.h): CColor ==================================================
/// DEDUP(Color.h:20-75): `CColor`. Байты: b=0, g=1, r=2, a=3 (младший-первый).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CColor {
    pub rgba: u32,
    init: bool,
}
impl Default for CColor {
    fn default() -> Self {
        CColor { rgba: 0, init: false }
    }
}
impl CColor {
    /// DEDUP(Color.h:26): `CColor(unsigned int)` -- `init=false`.
    pub fn new(rgba: u32) -> Self {
        CColor { rgba, init: false }
    }
    /// DEDUP(Color.h:36-40): `Set`.
    pub fn Set(&mut self, color: u32) {
        self.rgba = color;
        self.init = true;
    }
    /// DEDUP(Color.h:42-45): `SetDefault` -- только если ещё не задано.
    pub fn SetDefault(&mut self, color: u32) {
        if !self.IsOk() {
            self.Set(color);
        }
    }
    /// DEDUP(Color.h:48): `IsOk`.
    pub fn IsOk(&self) -> bool {
        self.init
    }
    /// Красный байт (ColorWrap r, номер байта 2).
    pub fn r(&self) -> u32 {
        (self.rgba >> 16) & 0xff
    }
    /// Зелёный байт (номер 1).
    pub fn g(&self) -> u32 {
        (self.rgba >> 8) & 0xff
    }
    /// Синий байт (номер 0).
    pub fn b(&self) -> u32 {
        self.rgba & 0xff
    }
    /// Альфа-байт (номер 3).
    pub fn a(&self) -> u32 {
        (self.rgba >> 24) & 0xff
    }
}
impl From<u32> for CColor {
    /// Как конструктор C++ `CColor(unsigned)`: `init=false`.
    /// Присвоение через `Set` в C++ -- вызывайте `CColor::Set` явно.
    fn from(rgba: u32) -> Self {
        CColor::new(rgba)
    }
}

// === DEDUP(EngineFuncs): звук / CL_IsActive / Con_DPrintf ====================
/// DEDUP: подмножество `EngFuncs` + консольный лог, используемые BaseItem.
pub trait EngineFuncs {
    /// `EngFuncs::PlayLocalSound(name)`.
    fn play_local_sound(&mut self, name: &str);
    /// `CL_IsActive()`.
    fn cl_is_active(&self) -> bool {
        false
    }
    /// `Con_DPrintf(fmt, ...)` -- уже отформатированная строка.
    fn con_dprintf(&mut self, msg: &str) {
        let _ = msg;
    }
}

/// DEDUP: записывающий стаб движка (звуки и логи в векторы) -- для тестов
/// и как безопасный no-op движок по умолчанию.
#[derive(Clone, Debug, Default)]
pub struct RecordingEngine {
    pub sounds: Vec<String>,
    pub cl_active: bool,
    pub logs: Vec<String>,
}
impl RecordingEngine {
    pub fn new() -> Self {
        RecordingEngine::default()
    }
    pub fn with_cl_active(cl_active: bool) -> Self {
        RecordingEngine {
            cl_active,
            ..Default::default()
        }
    }
}
impl EngineFuncs for RecordingEngine {
    fn play_local_sound(&mut self, name: &str) {
        self.sounds.push(name.to_owned());
    }
    fn cl_is_active(&self) -> bool {
        self.cl_active
    }
    fn con_dprintf(&mut self, msg: &str) {
        self.logs.push(msg.to_owned());
    }
}

// === DEDUP(ItemsHolder.h): родитель ==========================================
/// DEDUP(ItemsHolder.h): то, что BaseItem требует от `CMenuItemsHolder`.
/// Реальный холдер портируется отдельным батчем; здесь только контракт.
pub trait ItemsHolderLike {
    /// `ItemAtCursor()`: текущий пункт или `None` (NULL в C++).
    fn ItemAtCursor(&self) -> Option<*const CMenuBaseItem>;
    /// `GetRenderSize()` унаследован от `CMenuBaseItem` (рендерный размер).
    fn GetRenderSize(&self) -> Size;
    /// `GetPositionOffset() const` (ItemsHolder.h:47).
    fn GetPositionOffset(&self) -> Point;
}

// === DEDUP(EventSystem.h): CEventCallback (упрощённо) ========================
/// DEDUP(EventSystem.h:85-161): `CEventCallback`.
///
/// В C++ это union из четырёх видов указателей + `pExtra` + имя команды.
/// Здесь один вид: замыкание `FnMut(&mut CMenuBaseItem)` (`pExtra` отброшен,
/// NEEDS при dedup с EventSystem). `operator bool` -> [`EventCallback::is_valid`]
/// (`NoopCb` в C++ ненулевой, поэтому `noop()` тоже valid).
pub struct EventCallback {
    inner: Option<Box<dyn FnMut(&mut CMenuBaseItem)>>,
}
impl Default for EventCallback {
    fn default() -> Self {
        EventCallback { inner: None }
    }
}
impl EventCallback {
    /// Пустой callback (NULL-указатель в C++).
    pub fn none() -> Self {
        EventCallback::default()
    }
    /// Как `CEventCallback(EventCallback)`.
    pub fn new<F>(f: F) -> Self
    where
        F: FnMut(&mut CMenuBaseItem) + 'static,
    {
        EventCallback {
            inner: Some(Box::new(f)),
        }
    }
    /// Аналог `CEventCallback::NoopCb` (EventSystem.h:126): валиден, ничего не делает.
    pub fn noop() -> Self {
        EventCallback::new(|_| {})
    }
    /// `operator bool` (EventSystem.h:98-108).
    pub fn is_valid(&self) -> bool {
        self.inner.is_some()
    }
    /// `Reset()`.
    pub fn Reset(&mut self) {
        self.inner = None;
    }
    /// `operator()(CMenuBaseItem*)` (EventSystem.h:110).
    pub fn call(&mut self, item: &mut CMenuBaseItem) {
        if let Some(f) = self.inner.as_mut() {
            f(item);
        }
    }
}

// === CMenuBaseItem ============================================================
/// C++ `class CMenuBaseItem` (BaseItem.h:23-205).
///
/// Публичные поля C++ сохранены публичными; `protected`-поля C++
/// (`m_pParent`, `m_bPressed`, `m_bAllocName`, `m_scPos/m_scSize/m_scChSize`)
/// -- `pub(crate)`, родитель прячется за акцессорами (друг `CMenuItemsHolder`
/// в C++ заменён публичным [`CMenuBaseItem::SetParent`]).
pub struct CMenuBaseItem {
    pub onGotFocus: EventCallback,
    pub onLostFocus: EventCallback,
    pub onReleased: EventCallback,
    pub onChanged: EventCallback,
    pub onPressed: EventCallback,
    /// Вызывается при released, только если задан И `CL_IsActive()` (BaseItem.h:141-142).
    pub onReleasedClActive: EventCallback,

    pub iFlags: u32,

    pub pos: Point,
    pub size: Size,
    pub charSize: i32,

    pub szName: String,
    pub szStatusText: Option<String>,
    /// Тег для поиска в res-файле.
    pub szTag: Option<String>,

    pub colorBase: CColor,
    pub colorFocus: CColor,

    pub eTextAlignment: ETextAlignment,
    pub eFocusAnimation: EFocusAnimation,
    pub eLetterCase: ELetterCase,

    pub font: HFont,

    pub bDrawStroke: bool,
    pub colorStroke: CColor,
    pub iStrokeWidth: i32,

    pub(crate) m_iLastFocusTime: i32,

    // protected в C++:
    m_pParent: Option<*const dyn ItemsHolderLike>,
    pub(crate) m_bPressed: bool,
    pub(crate) m_bAllocName: bool,
    pub(crate) m_scPos: Point,
    pub(crate) m_scSize: Size,
    pub(crate) m_scChSize: i32,
}

impl Default for CMenuBaseItem {
    fn default() -> Self {
        CMenuBaseItem::new()
    }
}

impl CMenuBaseItem {
    /// C++ конструктор (BaseItem.cpp:23-45) + деструктор (47-53):
    /// `delete[] szName` при `m_bAllocName` в Rust не нужен -- владеет `String`.
    pub fn new() -> Self {
        let mut item = CMenuBaseItem {
            onGotFocus: EventCallback::default(),
            onLostFocus: EventCallback::default(),
            onReleased: EventCallback::default(),
            onChanged: EventCallback::default(),
            onPressed: EventCallback::default(),
            onReleasedClActive: EventCallback::default(),
            iFlags: 0,
            pos: Point::new(0, 0),
            size: Size::new(0, 0),
            charSize: 0,
            szName: String::new(),
            szStatusText: None,
            szTag: None,
            colorBase: CColor::default(),
            colorFocus: CColor::default(),
            eTextAlignment: QM_TOPLEFT,
            eFocusAnimation: EFocusAnimation::QM_NOFOCUSANIMATION,
            eLetterCase: ELetterCase::QM_NOLETTERCASE,
            font: 0,
            bDrawStroke: false,
            colorStroke: CColor::default(),
            iStrokeWidth: 0,
            m_iLastFocusTime: 0,
            m_pParent: None,
            m_bPressed: false,
            m_bAllocName: false,
            m_scPos: Point::new(0, 0),
            m_scSize: Size::new(0, 0),
            m_scChSize: 0,
        };
        // Порядок конструктора C++:
        item.SetNameAndStatus("", None, None);
        item.SetCharSize(EFontSizes::QM_DEFAULTFONT);
        item.SetCoord(0, 0);
        item.SetSize(0, 0);
        item
    }

    /// BaseItem.cpp:55-58: пустой.
    pub fn Init(&mut self) {}

    /// BaseItem.cpp:60-68: `CalcPosition(); CalcSizes();` + цвета по умолчанию.
    /// В C++ глобалы; здесь `ctx` (порядок вызовов сохранён).
    pub fn VidInit(&mut self, ctx: &dyn UiGlobals) {
        self.CalcPosition(ctx);
        self.CalcSizes(ctx);
        self.colorBase.SetDefault(ctx.prompt_text_color());
        self.colorFocus.SetDefault(ctx.prompt_focus_color());
        self.colorStroke.SetDefault(ctx.input_fg_color());
    }

    /// BaseItem.cpp:70-73: пустой.
    pub fn Reload(&mut self) {}

    /// BaseItem.h:44-50: true, если обработан. База не обрабатывает.
    pub fn KeyUp(&mut self, _key: i32) -> bool {
        false
    }

    /// BaseItem.cpp:95-98: false.
    pub fn KeyDown(&mut self, _key: i32) -> bool {
        false
    }

    /// BaseItem.cpp:75-78: пустой.
    pub fn Draw(&mut self) {}

    /// BaseItem.cpp:80-83: пустой.
    pub fn Think(&mut self) {}

    /// BaseItem.cpp:85-88: пустой (спец клавиатурное событие для текста).
    pub fn Char(&mut self, _key: i32) {}

    /// BaseItem.h:60: inline, всегда true.
    pub fn MouseMove(&mut self, _x: i32, _y: i32) -> bool {
        true
    }

    /// BaseItem.h:63-66: `iFlags ^= QMF_INACTIVE`.
    pub fn ToggleInactive(&mut self) {
        self.iFlags ^= QMF_INACTIVE;
    }

    /// BaseItem.h:69-73: прямой сет неактивности.
    /// Параметр в C++ назван `visible` (мисмеймер): `true` ставит флаг.
    pub fn SetInactive(&mut self, visible: bool) {
        if visible {
            self.iFlags |= QMF_INACTIVE;
        } else {
            self.iFlags &= !QMF_INACTIVE;
        }
    }

    /// BaseItem.h:78: снять `QMF_HIDDEN`.
    pub fn Show(&mut self) {
        self.iFlags &= !QMF_HIDDEN;
    }

    /// BaseItem.h:83: поставить `QMF_HIDDEN`.
    pub fn Hide(&mut self) {
        self.iFlags |= QMF_HIDDEN;
    }

    /// BaseItem.h:86: `!(iFlags & QMF_HIDDEN)`.
    pub fn IsVisible(&self) -> bool {
        self.iFlags & QMF_HIDDEN == 0
    }

    /// BaseItem.h:92-96 (inline, в C++ ходит в виртуальные Show/Hide;
    /// здесь inherent-версия для голой базы, виртуальная -- в [`MenuItem`]).
    pub fn ToggleVisibility(&mut self) {
        if self.IsVisible() {
            self.Hide();
        } else {
            self.Show();
        }
    }

    /// BaseItem.h:99-103.
    pub fn SetVisibility(&mut self, show: bool) {
        if show {
            self.Show();
        } else {
            self.Hide();
        }
    }

    /// BaseItem.h:105-109.
    pub fn SetGrayed(&mut self, grayed: bool) {
        if grayed {
            self.iFlags |= QMF_GRAYED;
        } else {
            self.iFlags &= !QMF_GRAYED;
        }
    }

    /// BaseItem.h:111-114.
    pub fn ToggleGrayed(&mut self) {
        self.iFlags ^= QMF_GRAYED;
    }

    /// BaseItem.cpp:147-152: `this == m_pParent->ItemAtCursor()`.
    pub fn IsCurrentSelected(&self) -> bool {
        match self.Parent() {
            Some(parent) => match parent.ItemAtCursor() {
                Some(p) => std::ptr::eq(p, self as *const CMenuBaseItem),
                None => false,
            },
            None => false,
        }
    }

    /// BaseItem.cpp:154-186. `absolute` -- виртуальный `IsAbsolutePositioned()`
    /// производного типа (inherent-версия базы всегда false, BaseItem.h:195).
    pub(crate) fn calc_position_impl(&mut self, absolute: bool, ctx: &dyn UiGlobals) {
        if self.iFlags & QMF_DISABLESCAILING != 0 {
            self.m_scPos = self.pos;
        } else {
            self.m_scPos = self.pos.scale(ctx.scale_x(), ctx.scale_y());
        }

        // Снимки родителя до мутации self (значения те же: родитель не трогаем).
        let parent = self.Parent();
        let parent_size = parent.map(|p| p.GetRenderSize());
        let parent_offset = parent.map(|p| p.GetPositionOffset());
        let use_parent = parent_size.is_some() && !absolute;

        if self.m_scPos.x < 0 {
            let base = match parent_size {
                Some(s) if use_parent => s.w,
                _ => ctx.screen_width(),
            };
            self.m_scPos.x = base + self.m_scPos.x;
        }
        if self.m_scPos.y < 0 {
            let base = match parent_size {
                Some(s) if use_parent => s.h,
                _ => ctx.screen_height(),
            };
            self.m_scPos.y = base + self.m_scPos.y;
        }

        if !absolute {
            if let Some(offset) = parent_offset {
                self.m_scPos += offset;
            }
        }
    }

    /// BaseItem.cpp:154-186 для голой базы (`IsAbsolutePositioned() == false`).
    pub fn CalcPosition(&mut self, ctx: &dyn UiGlobals) {
        self.calc_position_impl(false, ctx);
    }

    fn calc_sizes_impl(&mut self, absolute: bool, ctx: &dyn UiGlobals) {
        self.m_scChSize = self.charSize;
        if self.iFlags & QMF_DISABLESCAILING != 0 {
            self.m_scSize = self.size;
        } else {
            self.m_scSize = self.size.scale(ctx.scale_x(), ctx.scale_y());
            // C++: `m_scChSize *= uiStatic.scaleY` (int *= float, усечение).
            self.m_scChSize = (self.m_scChSize as f32 * ctx.scale_y()) as i32;
        }

        let parent_size = self.Parent().map(|p| p.GetRenderSize());
        let use_parent = parent_size.is_some() && !absolute;

        if self.m_scSize.w < 0 {
            let base = match parent_size {
                Some(s) if use_parent => s.w,
                _ => ctx.screen_width(),
            };
            self.m_scSize.w = base + self.m_scSize.w - self.m_scPos.x;
        }
        if self.m_scSize.h < 0 {
            let base = match parent_size {
                Some(s) if use_parent => s.h,
                _ => ctx.screen_height(),
            };
            self.m_scSize.h = base + self.m_scSize.h - self.m_scPos.y;
        }
    }

    /// BaseItem.cpp:188-220 для голой базы.
    pub fn CalcSizes(&mut self, ctx: &dyn UiGlobals) {
        self.calc_sizes_impl(false, ctx);
    }

    /// BaseItem.h:126-132: молчание по `QMF_SILENT`, иначе `PlayLocalSound`.
    pub fn PlayLocalSound(&mut self, engine: &mut dyn EngineFuncs, name: &str) {
        if self.iFlags & QMF_SILENT != 0 {
            return;
        }
        engine.play_local_sound(name);
    }

    /// BaseItem.h:144.
    pub fn SetCoord(&mut self, x: i32, y: i32) {
        self.pos.x = x;
        self.pos.y = y;
    }

    /// BaseItem.h:145.
    pub fn SetSize(&mut self, w: i32, h: i32) {
        self.size.w = w;
        self.size.h = h;
    }

    /// BaseItem.h:146.
    pub fn SetRect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.SetCoord(x, y);
        self.SetSize(w, h);
    }

    /// BaseItem.h:147.
    pub fn GetRenderPosition(&self) -> Point {
        self.m_scPos
    }

    /// BaseItem.h:148.
    pub fn GetRenderSize(&self) -> Size {
        self.m_scSize
    }

    /// Геттер `m_scChSize` (в C++ поля protected, читают производные классы;
    /// здесь публичный доступ вместо наследования).
    pub fn GetScaledCharSize(&self) -> i32 {
        self.m_scChSize
    }

    /// BaseItem.cpp:100-121.
    pub fn SetCharSize(&mut self, fs: EFontSizes) {
        // "It's guaranteed that handles will match font sizes"
        self.font = fs as i32 + 1;
        match fs {
            // QM_LIGHTBLUR/QM_HEAVYBLUR -- только под MAINUI_RENDER_PICBUTTON_TEXT в C++.
            EFontSizes::QM_DEFAULTFONT
            | EFontSizes::QM_BOLDFONT
            | EFontSizes::QM_LIGHTBLUR
            | EFontSizes::QM_HEAVYBLUR => {
                self.charSize = UI_MED_CHAR_HEIGHT;
            }
            EFontSizes::QM_SMALLFONT => {
                self.charSize = UI_SMALL_CHAR_HEIGHT;
            }
            EFontSizes::QM_BIGFONT => {
                self.charSize = UI_BIG_CHAR_HEIGHT;
            }
        }
    }

    /// BaseItem.h:152-157. `status`/`tag` nullable в C++ -> `Option`.
    pub fn SetNameAndStatus(&mut self, name: &str, status: Option<&str>, tag: Option<&str>) {
        self.szName = name.to_owned();
        self.szStatusText = status.map(|s| s.to_owned());
        self.szTag = tag.map(|s| s.to_owned());
    }

    /// BaseItem.h:159: `m_pParent`. SAFETY-контракт как в C++: родитель
    /// должен жить дольше потомка и не переезжать (сырой указатель).
    pub fn Parent(&self) -> Option<&dyn ItemsHolderLike> {
        // SAFETY: контракт жизненного цикла -- см. SetParent.
        self.m_pParent.map(|p| unsafe { &*p })
    }

    /// Аналог шаблонного `Parent<T>()` (BaseItem.h:160): непроверяемый каст
    /// указателя родителя к `T`, как `(T*)m_pParent` в C++. NEEDS: при dedup
    /// заменить настоящим типом холдера.
    pub fn ParentAs<T>(&self) -> Option<&T> {
        self.m_pParent.map(|p| {
            let raw = p as *const u8 as *const T;
            // SAFETY: вызывающий обязан гарантировать T -- как каст в C++.
            unsafe { &*raw }
        })
    }

    /// Установка родителя (в C++ это делает друг `CMenuItemsHolder`).
    /// Родитель обязан жить дольше потомка и не переезжать.
    pub fn SetParent(&mut self, parent: Option<&dyn ItemsHolderLike>) {
        // Сырой указатель стирает lifetime ровно как в C++: вызывающий
        // гарантирует, что холдер живёт дольше потомка и не переезжает.
        self.m_pParent = parent.map(|p| unsafe {
            std::mem::transmute::<&dyn ItemsHolderLike, *const dyn ItemsHolderLike>(p)
        });
    }

    /// BaseItem.h:161.
    pub fn IsPressed(&self) -> bool {
        self.m_bPressed
    }

    /// BaseItem.h:162.
    pub fn LastFocusTime(&self) -> i32 {
        self.m_iLastFocusTime
    }

    /// Сеттер `m_iLastFocusTime` (NEEDS: в C++ поле protected, ставят
    /// производные/холдер; публичный сеттер вместо наследования).
    pub fn SetLastFocusTime(&mut self, t: i32) {
        self.m_iLastFocusTime = t;
    }

    /// BaseItem.h:195: база никогда не абсолютна.
    pub fn IsAbsolutePositioned(&self) -> bool {
        false
    }

    /// BaseItem.cpp:123-145.
    ///
    /// `QM_PRESSED` ставит `m_bPressed` ДО callback; `QM_RELEASED` снимает
    /// ДО callback. Для released: `onReleasedClActive`, только если он задан
    /// (валиден) И `CL_IsActive()` -- short-circuit сохранён, движок при
    /// невалидном callback не опрашивается.
    pub fn _Event(&mut self, ev: i32, engine: &mut dyn EngineFuncs) {
        // Аналог `CEventCallback callback = onX; switch...` в C++:
        // mem::take забирает callback, вызов, затем кладём обратно.
        let mut released_to_cl = false;
        let mut callback: Option<EventCallback> = match ev {
            QM_CHANGED => Some(std::mem::take(&mut self.onChanged)),
            QM_PRESSED => {
                self.m_bPressed = true;
                Some(std::mem::take(&mut self.onPressed))
            }
            QM_GOTFOCUS => Some(std::mem::take(&mut self.onGotFocus)),
            QM_LOSTFOCUS => Some(std::mem::take(&mut self.onLostFocus)),
            QM_RELEASED => {
                released_to_cl =
                    self.onReleasedClActive.is_valid() && engine.cl_is_active();
                self.m_bPressed = false;
                if released_to_cl {
                    Some(std::mem::take(&mut self.onReleasedClActive))
                } else {
                    Some(std::mem::take(&mut self.onReleased))
                }
            }
            _ => None,
        };

        if let Some(cb) = callback.as_mut() {
            if cb.is_valid() {
                cb.call(self);
            }
        }

        if let Some(cb) = callback.take() {
            match ev {
                QM_CHANGED => self.onChanged = cb,
                QM_PRESSED => self.onPressed = cb,
                QM_GOTFOCUS => self.onGotFocus = cb,
                QM_LOSTFOCUS => self.onLostFocus = cb,
                QM_RELEASED => {
                    if released_to_cl {
                        self.onReleasedClActive = cb;
                    } else {
                        self.onReleased = cb;
                    }
                }
                _ => {}
            }
        }
    }

    /// BaseItem.cpp:225-337. Всегда возвращает `true` (включая неизвестные ключи).
    pub fn KeyValueData(&mut self, key: &str, data: &str, engine: &mut dyn EngineFuncs) -> bool {
        // we need to remap position, because resource files are keep screen at 640x480
        const REMAP_RATIO: f32 = 1.6;

        if key == "xpos" {
            let coord = if let Some(rest) = data.strip_prefix('c') {
                // center
                320 + atoi(rest)
            } else {
                let c = atoi(data);
                if c < 0 {
                    c + 640
                } else {
                    c
                }
            };
            self.pos.x = (coord as f32 * REMAP_RATIO) as i32;
        } else if key == "ypos" {
            let coord = if let Some(rest) = data.strip_prefix('c') {
                // center
                240 + atoi(rest)
            } else {
                let c = atoi(data);
                if c < 0 {
                    c + 480
                } else {
                    c
                }
            };
            self.pos.y = (coord as f32 * REMAP_RATIO) as i32;
        } else if key == "wide" {
            self.size.w = (atoi(data) as f32 * REMAP_RATIO) as i32;
        } else if key == "tall" {
            self.size.h = (atoi(data) as f32 * REMAP_RATIO) as i32;
        } else if key == "visible" {
            self.SetVisibility(atoi(data) != 0);
        } else if key == "enabled" {
            let enabled = atoi(data) != 0;
            self.SetInactive(!enabled);
            self.SetGrayed(!enabled);
        } else if key == "labelText" {
            /* В C++ закомментированная ветка локализации:
            if( *data == '#')
            {
                szName = Localize( data + 1 );
                if( szName == data + 1 ) // not localized
                {
                    m_bAllocName = true;
                }
            }
            else*/
            self.m_bAllocName = true;
            self.szName = data.to_owned();
        } else if key == "textAlignment" {
            if data == "west" {
                self.eTextAlignment = QM_LEFT;
            } else if data == "east" {
                self.eTextAlignment = QM_RIGHT;
            } else {
                engine.con_dprintf(&format!("KeyValueData: unknown textAlignment {}\n", data));
            }
        }
        // Ветка "command" в C++ полностью закомментирована -- здесь также нет.
        // TODO (C++): nomulti, nosingle, nosteam

        true
    }
}

/// C `atoi`: пропуск пробелов, необязательный знак, десятичные цифры;
/// нет цифр -> 0. Переполнение насыщается (в C++ UB, здесь -- по ТЗ порта).
fn atoi(s: &str) -> i32 {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() && (b[i] as char).is_ascii_whitespace() {
        i += 1;
    }
    let mut neg = false;
    if i < b.len() && (b[i] == b'-' || b[i] == b'+') {
        neg = b[i] == b'-';
        i += 1;
    }
    let mut v: i64 = 0;
    while i < b.len() && b[i].is_ascii_digit() {
        v = v * 10 + (b[i] - b'0') as i64;
        if v > (i32::MAX as i64) + 1 {
            v = (i32::MAX as i64) + 1;
            break;
        }
        i += 1;
    }
    if neg {
        (-v) as i32
    } else {
        v.min(i32::MAX as i64) as i32
    }
}

// === Виртуальный интерфейс (аналог virtual в C++) ============================
/// Аналог виртуальных методов `CMenuBaseItem` (BaseItem.h).
///
/// Производный тип владеет `CMenuBaseItem` (композиция вместо наследования)
/// и реализует `base()`/`base_mut()`; остальные методы по умолчанию
/// делегируют в базовую реализацию. Переопределение любого метода =
/// переопределение соответствующего `virtual` в C++.
pub trait MenuItem {
    fn base(&self) -> &CMenuBaseItem;
    fn base_mut(&mut self) -> &mut CMenuBaseItem;

    /// `Init()` (BaseItem.cpp:55-58).
    fn Init(&mut self) {
        self.base_mut().Init();
    }
    /// `VidInit()`: диспетчеризует виртуальные CalcPosition/CalcSizes.
    fn VidInit(&mut self, ctx: &dyn UiGlobals) {
        self.CalcPosition(ctx);
        self.CalcSizes(ctx);
        let b = self.base_mut();
        b.colorBase.SetDefault(ctx.prompt_text_color());
        b.colorFocus.SetDefault(ctx.prompt_focus_color());
        b.colorStroke.SetDefault(ctx.input_fg_color());
    }
    /// `Reload()` (BaseItem.cpp:70-73).
    fn Reload(&mut self) {
        self.base_mut().Reload();
    }
    /// `KeyUp` (BaseItem.cpp:90-93).
    fn KeyUp(&mut self, key: i32) -> bool {
        self.base_mut().KeyUp(key)
    }
    /// `KeyDown` (BaseItem.cpp:95-98).
    fn KeyDown(&mut self, key: i32) -> bool {
        self.base_mut().KeyDown(key)
    }
    /// `Draw()` (BaseItem.cpp:75-78).
    fn Draw(&mut self) {
        self.base_mut().Draw();
    }
    /// `Think()` (BaseItem.cpp:80-83).
    fn Think(&mut self) {
        self.base_mut().Think();
    }
    /// `Char()` (BaseItem.cpp:85-88).
    fn Char(&mut self, key: i32) {
        self.base_mut().Char(key);
    }
    /// `MouseMove()` (BaseItem.h:60): true.
    fn MouseMove(&mut self, x: i32, y: i32) -> bool {
        self.base_mut().MouseMove(x, y)
    }
    /// `ToggleInactive()` (BaseItem.h:63-66).
    fn ToggleInactive(&mut self) {
        self.base_mut().ToggleInactive();
    }
    /// `SetInactive()` (BaseItem.h:69-73).
    fn SetInactive(&mut self, visible: bool) {
        self.base_mut().SetInactive(visible);
    }
    /// `Show()` (BaseItem.h:78).
    fn Show(&mut self) {
        self.base_mut().Show();
    }
    /// `Hide()` (BaseItem.h:83).
    fn Hide(&mut self) {
        self.base_mut().Hide();
    }
    /// `IsVisible()` (BaseItem.h:86).
    fn IsVisible(&self) -> bool {
        self.base().IsVisible()
    }
    /// `ToggleVisibility()` (BaseItem.h:92-96): виртуальные Show/Hide/IsVisible.
    fn ToggleVisibility(&mut self) {
        if self.IsVisible() {
            self.Hide();
        } else {
            self.Show();
        }
    }
    /// `SetVisibility()` (BaseItem.h:99-103): виртуальные Show/Hide.
    fn SetVisibility(&mut self, show: bool) {
        if show {
            self.Show();
        } else {
            self.Hide();
        }
    }
    /// `KeyValueData()` (BaseItem.cpp:225-337).
    fn KeyValueData(&mut self, key: &str, data: &str, engine: &mut dyn EngineFuncs) -> bool {
        self.base_mut().KeyValueData(key, data, engine)
    }
    /// `_Event()` (BaseItem.cpp:123-145).
    fn _Event(&mut self, ev: i32, engine: &mut dyn EngineFuncs) {
        self.base_mut()._Event(ev, engine);
    }
    /// `IsAbsolutePositioned()` (BaseItem.h:195): false.
    fn IsAbsolutePositioned(&self) -> bool {
        false
    }
    /// `CalcPosition()` (BaseItem.cpp:154-186) с виртуальным absolute.
    fn CalcPosition(&mut self, ctx: &dyn UiGlobals) {
        let absolute = self.IsAbsolutePositioned();
        self.base_mut().calc_position_impl(absolute, ctx);
    }
    /// `CalcSizes()` (BaseItem.cpp:188-220) с виртуальным absolute.
    fn CalcSizes(&mut self, ctx: &dyn UiGlobals) {
        let absolute = self.IsAbsolutePositioned();
        self.base_mut().calc_sizes_impl(absolute, ctx);
    }
}

/// Голая база тоже `MenuItem` (все переопределения = базовые).
impl MenuItem for CMenuBaseItem {
    fn base(&self) -> &CMenuBaseItem {
        self
    }
    fn base_mut(&mut self) -> &mut CMenuBaseItem {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    fn ctx640() -> MenuGlobals {
        MenuGlobals {
            screen_width: 640,
            screen_height: 480,
            scale_x: 1.0,
            scale_y: 1.0,
            ..Default::default()
        }
    }

    /// DEDUP-тестовый холдер: `ItemsHolderLike` без пунктов.
    struct FakeHolder {
        render_size: Size,
        offset: Point,
        cursor_item: Option<*const CMenuBaseItem>,
    }
    impl ItemsHolderLike for FakeHolder {
        fn ItemAtCursor(&self) -> Option<*const CMenuBaseItem> {
            self.cursor_item
        }
        fn GetRenderSize(&self) -> Size {
            self.render_size
        }
        fn GetPositionOffset(&self) -> Point {
            self.offset
        }
    }

    /// Производный пункт: абсолютное позиционирование + свои клавиши/Show.
    struct DerivedItem {
        base: CMenuBaseItem,
        shows: i32,
    }
    impl MenuItem for DerivedItem {
        fn base(&self) -> &CMenuBaseItem {
            &self.base
        }
        fn base_mut(&mut self) -> &mut CMenuBaseItem {
            &mut self.base
        }
        fn IsAbsolutePositioned(&self) -> bool {
            true
        }
        fn KeyDown(&mut self, _key: i32) -> bool {
            true
        }
        fn Show(&mut self) {
            self.shows += 1;
            self.base.Show();
        }
    }

    #[test]
    fn ctor_defaults_match_cpp() {
        let it = CMenuBaseItem::new();
        assert_eq!(it.szName, "");
        assert_eq!(it.szStatusText, None);
        assert_eq!(it.szTag, None);
        assert_eq!(it.iFlags, 0);
        assert_eq!(it.eTextAlignment, QM_TOPLEFT);
        assert_eq!(it.eFocusAnimation, EFocusAnimation::QM_NOFOCUSANIMATION);
        assert_eq!(it.eLetterCase, ELetterCase::QM_NOLETTERCASE);
        assert!(!it.bDrawStroke);
        assert_eq!(it.iStrokeWidth, 0);
        assert_eq!(it.LastFocusTime(), 0);
        assert!(!it.IsPressed());
        assert!(it.Parent().is_none());
        assert!(!it.m_bAllocName);
        // SetCharSize(QM_DEFAULTFONT) в конструкторе:
        assert_eq!(it.charSize, UI_MED_CHAR_HEIGHT);
        assert_eq!(it.font, 1); // QM_DEFAULTFONT(0) + 1
        assert_eq!(it.pos, Point::new(0, 0));
        assert_eq!(it.size, Size::new(0, 0));
        assert!(it.IsVisible());
    }

    #[test]
    fn flag_toggles_and_setters() {
        let mut it = CMenuBaseItem::new();
        it.ToggleInactive();
        assert_ne!(it.iFlags & QMF_INACTIVE, 0);
        it.ToggleInactive();
        assert_eq!(it.iFlags & QMF_INACTIVE, 0);
        it.SetInactive(true);
        assert_ne!(it.iFlags & QMF_INACTIVE, 0);
        it.SetInactive(false);
        assert_eq!(it.iFlags & QMF_INACTIVE, 0);

        it.Hide();
        assert!(!it.IsVisible());
        it.ToggleVisibility();
        assert!(it.IsVisible());
        it.SetVisibility(false);
        assert!(!it.IsVisible());
        it.SetVisibility(true);
        assert!(it.IsVisible());

        it.ToggleGrayed();
        assert_ne!(it.iFlags & QMF_GRAYED, 0);
        it.SetGrayed(false);
        assert_eq!(it.iFlags & QMF_GRAYED, 0);
        it.SetGrayed(true);
        assert_ne!(it.iFlags & QMF_GRAYED, 0);
    }

    #[test]
    fn set_char_size_all_fonts() {
        let mut it = CMenuBaseItem::new();
        it.SetCharSize(EFontSizes::QM_SMALLFONT);
        assert_eq!((it.font, it.charSize), (2, UI_SMALL_CHAR_HEIGHT));
        it.SetCharSize(EFontSizes::QM_BIGFONT);
        assert_eq!((it.font, it.charSize), (3, UI_BIG_CHAR_HEIGHT));
        it.SetCharSize(EFontSizes::QM_BOLDFONT);
        assert_eq!((it.font, it.charSize), (4, UI_MED_CHAR_HEIGHT));
        it.SetCharSize(EFontSizes::QM_LIGHTBLUR);
        assert_eq!((it.font, it.charSize), (5, UI_MED_CHAR_HEIGHT));
        it.SetCharSize(EFontSizes::QM_HEAVYBLUR);
        assert_eq!((it.font, it.charSize), (6, UI_MED_CHAR_HEIGHT));
    }

    #[test]
    fn coord_size_rect_and_name_status() {
        let mut it = CMenuBaseItem::new();
        it.SetCoord(3, 4);
        assert_eq!(it.pos, Point::new(3, 4));
        it.SetSize(50, 60);
        assert_eq!(it.size, Size::new(50, 60));
        it.SetRect(1, 2, 30, 40);
        assert_eq!(it.pos, Point::new(1, 2));
        assert_eq!(it.size, Size::new(30, 40));
        it.SetNameAndStatus("main", Some("status"), Some("tag1"));
        assert_eq!(it.szName, "main");
        assert_eq!(it.szStatusText.as_deref(), Some("status"));
        assert_eq!(it.szTag.as_deref(), Some("tag1"));
        it.SetNameAndStatus("x", None, None);
        assert_eq!(it.szName, "x");
        assert_eq!(it.szStatusText, None);
        assert_eq!(it.szTag, None);
    }

    #[test]
    fn base_event_stubs() {
        let mut it = CMenuBaseItem::new();
        it.Init();
        it.Reload();
        it.Draw();
        it.Think();
        it.Char(65);
        assert!(!it.KeyUp(1));
        assert!(!it.KeyDown(2));
        assert!(it.MouseMove(10, 10));
    }

    #[test]
    fn play_local_sound_respects_silent() {
        let mut it = CMenuBaseItem::new();
        let mut eng = RecordingEngine::new();
        it.PlayLocalSound(&mut eng, "common/talk.wav");
        assert_eq!(eng.sounds, vec!["common/talk.wav".to_string()]);
        it.iFlags |= QMF_SILENT;
        it.PlayLocalSound(&mut eng, "ui/null.wav");
        assert_eq!(eng.sounds.len(), 1);
    }

    #[test]
    fn event_changed_pressed_released_and_putback() {
        let mut it = CMenuBaseItem::new();
        let mut eng = RecordingEngine::new();
        let changed = Rc::new(Cell::new(0));
        let c = changed.clone();
        it.onChanged = EventCallback::new(move |_| c.set(c.get() + 1));
        let pressed_seen = Rc::new(Cell::new(false));
        let p = pressed_seen.clone();
        it.onPressed = EventCallback::new(move |item| p.set(item.IsPressed()));
        let released_seen = Rc::new(Cell::new(true));
        let r = released_seen.clone();
        it.onReleased = EventCallback::new(move |item| r.set(item.IsPressed()));

        it._Event(QM_CHANGED, &mut eng);
        it._Event(QM_CHANGED, &mut eng); // callback вернулся в поле
        assert_eq!(changed.get(), 2);

        it._Event(QM_PRESSED, &mut eng);
        assert!(pressed_seen.get()); // m_bPressed выставлен до callback
        assert!(it.IsPressed());

        it._Event(QM_RELEASED, &mut eng);
        assert!(!released_seen.get()); // снят до callback
        assert!(!it.IsPressed());
    }

    #[test]
    fn event_focus_callbacks_and_unknown() {
        let mut it = CMenuBaseItem::new();
        let mut eng = RecordingEngine::new();
        let got = Rc::new(Cell::new(0));
        let g = got.clone();
        it.onGotFocus = EventCallback::new(move |_| g.set(g.get() + 1));
        let lost = Rc::new(Cell::new(0));
        let l = lost.clone();
        it.onLostFocus = EventCallback::new(move |_| l.set(l.get() + 1));
        it._Event(QM_GOTFOCUS, &mut eng);
        it._Event(QM_LOSTFOCUS, &mut eng);
        it._Event(QM_IMRESIZED, &mut eng); // в C++ switch не обрабатывает
        it._Event(999, &mut eng);
        assert_eq!((got.get(), lost.get()), (1, 1));
        // noop валиден, default -- нет (operator bool):
        assert!(EventCallback::noop().is_valid());
        assert!(!EventCallback::default().is_valid());
    }

    #[test]
    fn event_released_cl_active_priority_and_fallback() {
        let mut it = CMenuBaseItem::new();
        let hits = Rc::new(RefCell::new(Vec::<&'static str>::new()));
        let h1 = hits.clone();
        it.onReleased = EventCallback::new(move |_| h1.borrow_mut().push("plain"));
        let h2 = hits.clone();
        it.onReleasedClActive = EventCallback::new(move |_| h2.borrow_mut().push("cl"));

        let mut active = RecordingEngine::with_cl_active(true);
        it._Event(QM_RELEASED, &mut active);
        assert_eq!(hits.borrow().as_slice(), ["cl"]);

        // cl_active-callback всё ещё на месте (put-back):
        it._Event(QM_RELEASED, &mut active);
        assert_eq!(hits.borrow().as_slice(), ["cl", "cl"]);

        let mut inactive = RecordingEngine::with_cl_active(false);
        it._Event(QM_RELEASED, &mut inactive);
        assert_eq!(hits.borrow().as_slice(), ["cl", "cl", "plain"]);

        // Без onReleasedClActive даже при активном клиенте -- обычный onReleased:
        let hits2 = Rc::new(Cell::new(0));
        let h3 = hits2.clone();
        it.onReleasedClActive.Reset();
        it.onReleased = EventCallback::new(move |_| h3.set(h3.get() + 1));
        it._Event(QM_RELEASED, &mut active);
        assert_eq!(hits2.get(), 1);
    }

    #[test]
    fn calc_position_scaling_and_disabled() {
        let ctx2 = MenuGlobals {
            scale_x: 2.0,
            scale_y: 3.0,
            ..ctx640()
        };
        let mut it = CMenuBaseItem::new();
        it.SetCoord(10, 7);
        it.CalcPosition(&ctx2);
        assert_eq!(it.GetRenderPosition(), Point::new(20, 21));

        it.iFlags |= QMF_DISABLESCAILING;
        it.CalcPosition(&ctx2);
        assert_eq!(it.GetRenderPosition(), Point::new(10, 7)); // без масштаба
    }

    #[test]
    fn calc_position_negative_screen_base() {
        let mut it = CMenuBaseItem::new();
        it.SetCoord(-10, -5);
        it.CalcPosition(&ctx640());
        assert_eq!(it.GetRenderPosition(), Point::new(630, 475));
    }

    #[test]
    fn calc_position_parent_and_offset() {
        let holder = FakeHolder {
            render_size: Size::new(200, 100),
            offset: Point::new(5, 7),
            cursor_item: None,
        };
        let mut it = CMenuBaseItem::new();
        it.SetParent(Some(&holder));
        it.SetCoord(-10, -5);
        it.CalcPosition(&ctx640());
        // x: 200 + (-10) + offset 5 = 195; y: 100 + (-5) + 7 = 102
        assert_eq!(it.GetRenderPosition(), Point::new(195, 102));
    }

    #[test]
    fn calc_sizes_scaling_negative_and_disabled() {
        let ctx = ctx640();
        let mut it = CMenuBaseItem::new();
        it.SetCoord(100, 50);
        it.SetSize(-10, -20);
        it.CalcPosition(&ctx);
        it.CalcSizes(&ctx);
        // w: 640 + (-10) - 100 = 530; h: 480 + (-20) - 50 = 410
        assert_eq!(it.GetRenderSize(), Size::new(530, 410));
        assert_eq!(it.GetScaledCharSize(), UI_MED_CHAR_HEIGHT); // scale 1.0

        let ctx2 = MenuGlobals {
            scale_x: 2.0,
            scale_y: 2.0,
            ..ctx640()
        };
        let mut it2 = CMenuBaseItem::new();
        it2.SetCoord(10, 10);
        it2.SetSize(25, 25);
        it2.CalcPosition(&ctx2);
        it2.CalcSizes(&ctx2);
        assert_eq!(it2.GetRenderSize(), Size::new(50, 50));
        assert_eq!(it2.GetScaledCharSize(), 52); // 26 * 2.0

        it2.iFlags |= QMF_DISABLESCAILING;
        it2.CalcSizes(&ctx2);
        assert_eq!(it2.GetRenderSize(), Size::new(25, 25));
        assert_eq!(it2.GetScaledCharSize(), 26); // не масштабируется
    }

    #[test]
    fn calc_sizes_parent_base() {
        let holder = FakeHolder {
            render_size: Size::new(200, 100),
            offset: Point::new(0, 0),
            cursor_item: None,
        };
        let ctx = ctx640();
        let mut it = CMenuBaseItem::new();
        it.SetParent(Some(&holder));
        it.SetCoord(20, 10);
        it.SetSize(-5, -5);
        it.CalcPosition(&ctx);
        it.CalcSizes(&ctx);
        // w: 200 - 5 - 20 = 175; h: 100 - 5 - 10 = 85
        assert_eq!(it.GetRenderSize(), Size::new(175, 85));
    }

    #[test]
    fn vid_init_colors_set_default_only() {
        let ctx = MenuGlobals {
            scale_x: 2.0,
            scale_y: 2.0,
            ..ctx640()
        };
        let mut it = CMenuBaseItem::new();
        it.SetRect(10, 10, 20, 20);
        it.colorBase.Set(0x11223344); // уже задан -- SetDefault не тронет
        it.VidInit(&ctx);
        assert_eq!(it.colorBase.rgba, 0x11223344);
        assert_eq!(it.colorFocus.rgba, UI_PROMPT_FOCUS_COLOR);
        assert_eq!(it.colorStroke.rgba, UI_INPUT_FG_COLOR);
        assert!(it.colorFocus.IsOk() && it.colorStroke.IsOk());
        assert_eq!(it.GetRenderPosition(), Point::new(20, 20)); // CalcPosition в VidInit
        assert_eq!(it.GetRenderSize(), Size::new(40, 40));
    }

    #[test]
    fn key_value_data_geometry() {
        let mut eng = RecordingEngine::new();
        let mut it = CMenuBaseItem::new();
        // center: 'c' + offset от 320; 330 * 1.6 = 528
        assert!(it.KeyValueData("xpos", "c10", &mut eng));
        assert_eq!(it.pos.x, 528);
        // plain: 100 * 1.6 = 160
        assert!(it.KeyValueData("xpos", "100", &mut eng));
        assert_eq!(it.pos.x, 160);
        // negative: (-10 + 640) * 1.6 = 630 * 1.6 = 1008
        assert!(it.KeyValueData("xpos", "-10", &mut eng));
        assert_eq!(it.pos.x, 1008);
        // junk atoi -> 0
        assert!(it.KeyValueData("xpos", "junk", &mut eng));
        assert_eq!(it.pos.x, 0);

        // ypos center: (240 - 40) * 1.6 = 320
        assert!(it.KeyValueData("ypos", "c-40", &mut eng));
        assert_eq!(it.pos.y, 320);
        // ypos negative: (-20 + 480) * 1.6 = 460 * 1.6 = 736
        assert!(it.KeyValueData("ypos", "-20", &mut eng));
        assert_eq!(it.pos.y, 736);

        assert!(it.KeyValueData("wide", "50", &mut eng));
        assert_eq!(it.size.w, 80);
        assert!(it.KeyValueData("tall", "25", &mut eng));
        assert_eq!(it.size.h, 40);
        assert!(eng.logs.is_empty());
    }

    #[test]
    fn key_value_data_visible_enabled_label_alignment() {
        let mut eng = RecordingEngine::new();
        let mut it = CMenuBaseItem::new();

        it.KeyValueData("visible", "0", &mut eng);
        assert!(!it.IsVisible());
        it.KeyValueData("visible", "1", &mut eng);
        assert!(it.IsVisible());

        it.KeyValueData("enabled", "0", &mut eng);
        assert_ne!(it.iFlags & QMF_INACTIVE, 0);
        assert_ne!(it.iFlags & QMF_GRAYED, 0);
        it.KeyValueData("enabled", "1", &mut eng);
        assert_eq!(it.iFlags & (QMF_INACTIVE | QMF_GRAYED), 0);

        it.KeyValueData("labelText", "Play", &mut eng);
        assert_eq!(it.szName, "Play");
        assert!(it.m_bAllocName);

        it.KeyValueData("textAlignment", "west", &mut eng);
        assert_eq!(it.eTextAlignment, QM_LEFT);
        it.KeyValueData("textAlignment", "east", &mut eng);
        assert_eq!(it.eTextAlignment, QM_RIGHT);
        it.KeyValueData("textAlignment", "center", &mut eng);
        assert_eq!(it.eTextAlignment, QM_RIGHT); // не изменился
        assert_eq!(eng.logs.len(), 1);
        assert!(eng.logs[0].contains("unknown textAlignment center"));

        // Неизвестный ключ -- всё равно true (как в C++ return true в конце).
        assert!(it.KeyValueData("nosuch", "1", &mut eng));
    }

    #[test]
    fn is_current_selected_via_parent() {
        let mut it = Box::new(CMenuBaseItem::new());
        assert!(!it.IsCurrentSelected()); // нет родителя

        let ptr = &*it as *const CMenuBaseItem;
        let holder = FakeHolder {
            render_size: Size::new(0, 0),
            offset: Point::new(0, 0),
            cursor_item: Some(ptr),
        };
        it.SetParent(Some(&holder));
        assert!(it.IsCurrentSelected());

        let holder2 = FakeHolder {
            render_size: Size::new(0, 0),
            offset: Point::new(0, 0),
            cursor_item: None,
        };
        it.SetParent(Some(&holder2));
        assert!(!it.IsCurrentSelected());
    }

    #[test]
    fn derived_trait_dispatch() {
        let ctx = ctx640();
        let holder = FakeHolder {
            render_size: Size::new(200, 100),
            offset: Point::new(5, 7),
            cursor_item: None,
        };
        let mut it = DerivedItem {
            base: CMenuBaseItem::new(),
            shows: 0,
        };
        it.base.SetParent(Some(&holder));
        it.base.SetCoord(-10, 5);

        // Виртуальный IsAbsolutePositioned: экранная база, без offset родителя.
        MenuItem::CalcPosition(&mut it, &ctx);
        assert_eq!(it.base.GetRenderPosition(), Point::new(630, 5));

        // Виртуальный KeyDown производного.
        assert!(MenuItem::KeyDown(&mut it, 13));

        // Виртуальный Show через ToggleVisibility (trait-диспетч):
        it.base.Hide();
        MenuItem::ToggleVisibility(&mut it);
        assert_eq!(it.shows, 1);
        assert!(it.base.IsVisible());
    }

    #[test]
    fn color_set_default_semantics() {
        let mut c = CColor::new(0x01020304);
        assert!(!c.IsOk());
        c.SetDefault(0xAABBCCDD); // init=false -> применится
        assert_eq!(c.rgba, 0xAABBCCDD);
        c.SetDefault(0x00000000); // уже init -> нет
        assert_eq!(c.rgba, 0xAABBCCDD);
        // байты: a=AA r=BB g=CC b=DD
        assert_eq!((c.a(), c.r(), c.g(), c.b()), (0xAA, 0xBB, 0xCC, 0xDD));
        c.Set(0x00000000);
        assert_eq!(c.rgba, 0);
        assert!(c.IsOk());
    }

    #[test]
    fn atoi_cpp_semantics() {
        assert_eq!(atoi("0"), 0);
        assert_eq!(atoi("42"), 42);
        assert_eq!(atoi("  -17xyz"), -17);
        assert_eq!(atoi("+8"), 8);
        assert_eq!(atoi(""), 0);
        assert_eq!(atoi("c10"), 0); // 'c' -- не цифра (в xpos режется strip_prefix)
        assert_eq!(atoi("  "), 0);
    }

    #[test]
    fn point_size_ops_and_scale() {
        let mut p = Point::new(1, 2) + Point::new(3, 4);
        assert_eq!(p, Point::new(4, 6));
        p += Point::new(10, 20);
        assert_eq!(p, Point::new(14, 26));
        p -= Point::new(4, 6);
        assert_eq!(p, Point::new(10, 20));
        assert_eq!(p.scale(0.5, 0.5), Point::new(5, 10));
        assert_eq!(Point::new((p.x as f32 / 2.0) as i32, (p.y as f32 / 2.0) as i32), Point::new(5, 10));
        let s = Size::new(10, 20).add_vertical(5);
        assert_eq!(s, Size::new(10, 25));
        assert_eq!(Size::new(10, 20).add_horizontal(1), Size::new(11, 20));
        let ctx = MenuGlobals { scale_x: 2.0, scale_y: 0.5, ..Default::default() };
        assert_eq!(Point::new(10, 10).scale(ctx.scale_x(), ctx.scale_y()), Point::new(20, 5));
        assert_eq!(Size::new(10, 10).scale(ctx.scale_x(), ctx.scale_y()), Size::new(20, 5));
    }
}
