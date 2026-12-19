//! Порт `xash3d/mainui/controls/CheckBox.{h,cpp}` (85 + 204 строки) —
//! `CMenuCheckBox : CMenuEditable`: чекбокс главного меню.
//!
//! Логика перенесена REAL: конструктор (дефолтные картинки/цвета/
//! `QM_HIGHLIGHTIFFOCUS`/`QMF_DROPSHADOW`), `VidInit` (позиция и размер
//! подписи), `KeyDown`/`KeyUp` (гейты `K_MOUSE1`/`K_ENTER`/`K_KP_ENTER`/
//! `K_AUX1`, переключение на press или release по `bChangeOnPressed`,
//! порядок `_Event` → `SetCvarValue` → звук), `Draw` (серая / без фокуса /
//! pressed / highlight / checked / empty ветки, статус-текст справа),
//! `UpdateEditable`, `LinkCvar(name)` → `CVAR_VALUE` и `BitMaskCb`.
//! Подмножество базового `CMenuEditable` (`SetCvarValue`/`WriteCvar`/
//! `UpdateCvar`/`ResetCvar`/`DiscardChanges`, value- и string-пути из
//! `Editable.cpp`) реализовано здесь же полями плоской структуры
//! (наследования в Rust нет) — см. NEEDS в SUMMARY.
//!
//! Интегратору: всё движковое/фреймворковое — локальные минимальные
//! типы и трейты, помечены `dedup` (реальные живут в
//! `mainui/Primitive.h`, `mainui/Color.h`, `mainui/BaseMenu.h`,
//! `mainui/EventSystem.h`, `mainui/controls/BaseItem.h`,
//! `mainui/controls/Editable.h`, `engine/keydefs.h`):
//! [`CheckBoxEngine`] (cvars, звук, события, колбэк-хуки editable),
//! [`CheckBoxRenderer`] (шрифт, `UI_DrawString`/`UI_DrawPic`,
//! консольные строки), [`Point`]/[`Size`], [`CColor`].

#![allow(non_camel_case_types, non_snake_case, dead_code)]

// ===================== dedup: константы движка/меню =====================

/// dedup: `UI_CHECKBOX_EMPTY` (`CheckBox.h`).
pub const UI_CHECKBOX_EMPTY: &str = "gfx/shell/cb_empty";
/// dedup: `UI_CHECKBOX_GRAYED` (`CheckBox.h`).
pub const UI_CHECKBOX_GRAYED: &str = "gfx/shell/cb_disabled";
/// dedup: `UI_CHECKBOX_FOCUS` (`CheckBox.h`).
pub const UI_CHECKBOX_FOCUS: &str = "gfx/shell/cb_over";
/// dedup: `UI_CHECKBOX_PRESSED` (`CheckBox.h`).
pub const UI_CHECKBOX_PRESSED: &str = "gfx/shell/cb_down";
/// dedup: `UI_CHECKBOX_ENABLED` (`CheckBox.h`).
pub const UI_CHECKBOX_ENABLED: &str = "gfx/shell/cb_checked";

/// dedup: `uiSoundGlow` (`BaseMenu.cpp:60`), звук переключения чекбокса.
pub const UI_SOUND_GLOW: &str = "media/launch_glow1.wav";
/// dedup: `uiColorWhite` (`BaseMenu.cpp:75`).
pub const UI_COLOR_WHITE: u32 = 0xFFFF_FFFF;
/// dedup: `uiColorHelp` (`BaseMenu.cpp:68`).
pub const UI_COLOR_HELP: u32 = 0xFF7F_7F7F;
/// dedup: `uiInputTextColor` (`BaseMenu.cpp:72`).
pub const UI_INPUT_TEXT_COLOR: u32 = 0xFFF0_B418;

/// dedup: коды клавиш из `engine/keydefs.h`.
pub const K_ENTER: i32 = 13;
/// dedup: `K_KP_ENTER` (`keydefs.h:66`).
pub const K_KP_ENTER: i32 = 169;
/// dedup: `K_AUX1` (`keydefs.h:88`).
pub const K_AUX1: i32 = 207;
/// dedup: `K_MOUSE1` (`keydefs.h:158`).
pub const K_MOUSE1: i32 = 241;

/// dedup: `QMF_GRAYED = BIT(1)` (`Primitive.h`).
pub const QMF_GRAYED: u32 = 1 << 1;
/// dedup: `QMF_SILENT = BIT(5)` — `PlayLocalSound` молчит (`BaseItem.h`).
pub const QMF_SILENT: u32 = 1 << 5;
/// dedup: `QMF_DROPSHADOW = BIT(4)`.
pub const QMF_DROPSHADOW: u32 = 1 << 4;
/// dedup: `QMF_HASMOUSEFOCUS = BIT(6)`.
pub const QMF_HASMOUSEFOCUS: u32 = 1 << 6;
/// dedup: `QMF_MOUSEONLY = BIT(7)`.
pub const QMF_MOUSEONLY: u32 = 1 << 7;
/// dedup: `QMF_NOTIFY = BIT(9)` — статус-текст справа (`CheckBox.cpp:141`).
pub const QMF_NOTIFY: u32 = 1 << 9;

/// dedup: `ETF_FORCECOL = BIT(0)` (`BaseMenu.h`, `ETextFlags`).
pub const ETF_FORCECOL: u32 = 1 << 0;
/// dedup: `ETF_SHADOW = BIT(1)`.
pub const ETF_SHADOW: u32 = 1 << 1;
/// dedup: `ETF_NOSIZELIMIT = BIT(2)`.
pub const ETF_NOSIZELIMIT: u32 = 1 << 2;

/// dedup: `QM_CENTER = 0` (`ETextAlignment`, `Primitive.h`).
pub const QM_CENTER: u32 = 0;
/// dedup: `QM_TOP = BIT(0)`.
pub const QM_TOP: u32 = 1 << 0;
/// dedup: `QM_BOTTOM = BIT(1)`.
pub const QM_BOTTOM: u32 = 1 << 1;
/// dedup: `QM_LEFT = BIT(2)`.
pub const QM_LEFT: u32 = 1 << 2;
/// dedup: `QM_RIGHT = BIT(3)`.
pub const QM_RIGHT: u32 = 1 << 3;
/// dedup: `QM_TOPLEFT = QM_TOP | QM_LEFT` — дефолт `eTextAlignment` у `CMenuBaseItem`.
pub const QM_TOPLEFT: u32 = QM_TOP | QM_LEFT;

/// dedup: `CS_SIZE = 64` (`Utils.h:188`), буферы string-cvar у `CMenuEditable`.
pub const CS_SIZE: usize = 64;

// ===================== dedup: минимальные типы =====================

// DEDUP wave2-retry: канон `xtypes::{Point, Size}` (Primitive.h):
// локальные `new`/`scale_with` идентичны каноническим.
pub use xtypes::{Point, Size};

/// dedup: минимальный `CColor` из `mainui/Color.h` (канонично — батч
/// W3-B132). Только то, что нужно чекбоксу: `Set`/`SetDefault`/`IsOk`/
/// `operator=(u32)`/`operator u32()`. Квирк оригинала сохранён:
/// конструкторы `init` НЕ ставят, ставит только `set`/`assign`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CColor {
    pub rgba: u32,
    init: bool,
}

impl CColor {
    pub const fn new() -> Self {
        Self { rgba: 0, init: false }
    }
    pub const fn from_rgba(rgba: u32) -> Self {
        Self { rgba, init: false }
    }
    /// C: `Set(color)` — `rgba = color; init = true`.
    pub fn set(&mut self, color: u32) {
        self.rgba = color;
        self.init = true;
    }
    /// C: `operator=(color)` — `Set` + возврат полного входного значения.
    pub fn assign(&mut self, color: u32) -> u32 {
        self.set(color);
        color
    }
    /// C: `SetDefault(color)` — только если `!IsOk()`.
    pub fn set_default(&mut self, color: u32) {
        if !self.is_ok() {
            self.set(color);
        }
    }
    /// C: `IsOk()`.
    pub fn is_ok(&self) -> bool {
        self.init
    }
    /// C: `operator unsigned int()`.
    pub fn to_rgba(&self) -> u32 {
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

/// dedup: `typedef int HFont` (`font/FontRenderer.h:5`).
pub type HFont = i32;
/// dedup: `UI_MED_CHAR_HEIGHT = 26` (`FontRenderer.h:22`).
pub const UI_MED_CHAR_HEIGHT: i32 = 26;
/// dedup: `UI_SMALL_CHAR_HEIGHT = 20` (`FontRenderer.h:19`).
pub const UI_SMALL_CHAR_HEIGHT: i32 = 20;
/// dedup: `UI_BIG_CHAR_HEIGHT = 40` без `CS16CLIENT` (`FontRenderer.h:28`).
pub const UI_BIG_CHAR_HEIGHT: i32 = 40;

/// dedup: `EFontSizes` из `FontRenderer.h` (ветка без `CLIENT_DLL`:
/// `QM_DEFAULTFONT = 0`; под `CLIENT_DLL` в C++ он равен 1 — см. NEEDS).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum EFontSizes {
    #[default]
    QM_DEFAULTFONT = 0,
    QM_SMALLFONT = 1,
    QM_BIGFONT = 2,
    QM_BOLDFONT = 3,
}

/// dedup: `EFocusAnimation` из `Primitive.h`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum EFocusAnimation {
    #[default]
    QM_NOFOCUSANIMATION = 0,
    QM_HIGHLIGHTIFFOCUS = 1,
    QM_PULSEIFFOCUS = 2,
}

/// dedup: `ERenderMode` из `Primitive.h` (в чекбоксе нужны
/// `QM_DRAWNORMAL` и `QM_DRAWADDITIVE`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ERenderMode {
    #[default]
    QM_DRAWNORMAL = 0,
    QM_DRAWHOLES = 1,
    QM_DRAWTRANS = 2,
    QM_DRAWADDITIVE = 3,
}

/// dedup: `menuEvent_e` из `EventSystem.h`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MenuEvent {
    QM_GOTFOCUS = 1,
    QM_LOSTFOCUS = 2,
    QM_RELEASED = 3,
    QM_CHANGED = 4,
    QM_PRESSED = 5,
    QM_IMRESIZED = 6,
}

/// dedup: `CMenuEditable::cvarType_e` из `Editable.h`.
/// Нулевое значение enum'а — `CVAR_STRING` (конструктор editable
/// инициализирует `m_eType()` нулём — квирк сохранён).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum CvarType {
    #[default]
    CVAR_STRING = 0,
    CVAR_VALUE = 1,
}

/// dedup: `UnpackRGB(r, g, b, color)` из `Utils.h:89` —
/// `(color & 0xFF0000) >> 16`, `>> 8`, `>> 0`.
pub fn unpack_rgb(color: u32) -> (i32, i32, i32) {
    (
        ((color & 0xFF_0000) >> 16) as i32,
        ((color & 0xFF00) >> 8) as i32,
        (color & 0xFF) as i32,
    )
}

// ===================== dedup: трейты движка =====================

/// dedup: движковая половина зависимостей чекбокса — `EngFuncs`
/// (`GetCvarFloat`/`GetCvarString`/`CvarSetValue`/`CvarSetString`/
/// `PlayLocalSound`) плюс диспатч событий и колбэк-хуки базового
/// `CMenuEditable` (`onCvarChange`/`onCvarWrite`/`onCvarGet`).
/// Все методы с дефолтами: интегратор переопределяет нужные;
/// дефолт хука `false`/no-op = колбэка в C++ нет.
pub trait CheckBoxEngine {
    /// C: `EngFuncs::GetCvarFloat(name)`.
    fn get_cvar_float(&mut self, _name: &str) -> f32 {
        0.0
    }
    /// C: `EngFuncs::GetCvarString(name)`.
    fn get_cvar_string(&mut self, _name: &str) -> String {
        String::new()
    }
    /// C: `EngFuncs::CvarSetValue(name, value)` — ветка `WriteCvar`
    /// без `onCvarWrite`.
    fn cvar_set_value(&mut self, _name: &str, _value: f32) {}
    /// C: `EngFuncs::CvarSetString(name, string)`.
    fn cvar_set_string(&mut self, _name: &str, _value: &str) {}
    /// C: `EngFuncs::PlayLocalSound(name)` (гейт `QMF_SILENT` —
    /// внутри чекбокса, как `CMenuBaseItem::PlayLocalSound`).
    fn play_local_sound(&mut self, _name: &str) {}
    /// C: диспатч `_Event(ev)` в колбэки `onPressed`/`onReleased`/
    /// `onChanged`/… (флаг `m_bPressed` ставит сам чекбокс до вызова,
    /// как `_Event` в `BaseItem.cpp`). Выбор `onReleasedClActive`
    /// при активном клиенте — за интегратором.
    fn emit_event(&mut self, _ev: MenuEvent) {}
    /// Хук `onCvarChange` (value-путь `SetCvarValue`); no-op = колбэка нет.
    fn on_cvar_value_change(&mut self, _value: f32) {}
    /// Хук `onCvarChange` (string-путь `SetCvarString`).
    fn on_cvar_string_change(&mut self, _value: &str) {}
    /// Хук `onCvarWrite` (`WriteCvar`): `true` = кастомный колбэк
    /// обработал запись, движковый `cvar_set_value` НЕ зовётся.
    fn on_cvar_write_value(&mut self, _name: &str, _value: f32) -> bool {
        false
    }
    /// Хук `onCvarWrite` (string-путь).
    fn on_cvar_write_string(&mut self, _name: &str, _value: &str) -> bool {
        false
    }
    /// Хук `onCvarGet`: `true` = кастомный колбэк обработал
    /// `UpdateCvar` (в C++ при этом `haveUpdate = false` и
    /// `UpdateEditable` НЕ вызывается — квирк оригинала).
    fn on_cvar_get(&mut self) -> bool {
        false
    }
}

/// dedup: рендер-половина — `g_FontMgr.GetTextWideScaled`,
/// `UI_DrawString`, `UI_DrawPic`, `EngFuncs::ConsoleCharacterHeight`/
/// `DrawSetTextColor`/`DrawConsoleString` и `uiStatic.scaleX`.
pub trait CheckBoxRenderer {
    /// C: `g_FontMgr.GetTextWideScaled(font, text, char_h)`.
    fn text_wide_scaled(&mut self, font: HFont, text: &str, char_h: i32) -> i32;
    /// C: `UI_DrawString(font, pos, size, text, color, char_h, align, flags)`.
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
    );
    /// C: `UI_DrawPic(pos, size, color, pic, mode)`.
    fn draw_pic(&mut self, pos: Point, size: Size, color: u32, pic: &str, mode: ERenderMode);
    /// C: `EngFuncs::ConsoleCharacterHeight()`.
    fn console_character_height(&mut self) -> i32;
    /// C: `EngFuncs::DrawSetTextColor(r, g, b)`.
    fn draw_set_text_color(&mut self, r: i32, g: i32, b: i32);
    /// C: `EngFuncs::DrawConsoleString(coord, text)`.
    fn draw_console_string(&mut self, pos: Point, text: &str);
    /// C: `uiStatic.scaleX`.
    fn scale_x(&self) -> f32;
}

/// Stub-приёмник движка: все вызовы — дефолты трейта (cvar = 0.0).
/// Для headless-тестов/интеграции без движка; логика чекбокса
/// от выбора приёмника не зависит.
pub struct NullEngine;

impl CheckBoxEngine for NullEngine {}

/// Stub-приёмник рендера: ничего не рисует, ширина текста 0,
/// высота консоли 0, `scaleX = 1.0`.
pub struct NullRenderer;

impl CheckBoxRenderer for NullRenderer {
    fn text_wide_scaled(&mut self, _font: HFont, _text: &str, _char_h: i32) -> i32 {
        0
    }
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
    fn draw_pic(&mut self, _pos: Point, _size: Size, _color: u32, _pic: &str, _mode: ERenderMode) {}
    fn console_character_height(&mut self) -> i32 {
        0
    }
    fn draw_set_text_color(&mut self, _r: i32, _g: i32, _b: i32) {}
    fn draw_console_string(&mut self, _pos: Point, _text: &str) {}
    fn scale_x(&self) -> f32 {
        1.0
    }
}

// ===================== CMenuCheckBox =====================

/// C: `class CMenuCheckBox : public CMenuEditable`.
/// Поля базовых `CMenuBaseItem`/`CMenuEditable`, нужные паре
/// `CheckBox.{h,cpp}`, сплющены сюда (наследования нет); публичные
/// поля оригинала — публичные, `m_`-поля — приватные с акцессорами.
pub struct CMenuCheckBox {
    // --- поля самого чекбокса (CheckBox.h, public) ---
    pub b_checked: bool,
    pub b_invert_mask: bool,
    pub b_change_on_pressed: bool,
    pub sz_empty_pic: String,
    pub sz_focus_pic: String,
    pub sz_press_pic: String,
    pub sz_check_pic: String,
    /// Картинка при `QMF_GRAYED`.
    pub sz_grayed_pic: String,
    /// Используется только для `BitMaskCb`.
    pub i_mask: u32,
    pub color_text: CColor,

    // --- сплющенный CMenuBaseItem (то, что трогает CheckBox.cpp) ---
    pub i_flags: u32,
    pub pos: Point,
    pub size: Size,
    pub char_size: i32,
    pub sz_name: String,
    /// C: `szStatusText` (`NULL` — нет текста).
    pub sz_status_text: Option<String>,
    pub color_base: CColor,
    pub color_focus: CColor,
    pub e_text_alignment: u32,
    pub e_focus_animation: EFocusAnimation,
    pub font: HFont,

    // --- сплющенный CMenuEditable ---
    /// C: `bUpdateImmediately`.
    pub b_update_immediately: bool,

    // --- приватное чекбокса ---
    m_sc_text_pos: Point,
    m_sc_text_size: Size,

    // --- приватное/protected базы ---
    m_sc_pos: Point,
    m_sc_size: Size,
    m_sc_ch_size: i32,
    m_b_pressed: bool,
    cvar_name: Option<String>,
    cvar_type: CvarType,
    m_b_force_update: bool,
    cvar_string: String,
    cvar_original_string: String,
    cvar_value: f32,
    cvar_original_value: f32,
}

impl CMenuCheckBox {
    /// C: `CMenuCheckBox::CMenuCheckBox()` — цепочка конструкторов
    /// базы (`SetNameAndStatus("", NULL)`, `SetCharSize(QM_DEFAULTFONT)`,
    /// нули) + тело чекбокса.
    pub fn new() -> Self {
        let mut this = Self {
            b_checked: false,
            b_invert_mask: false,
            b_change_on_pressed: false,
            sz_empty_pic: String::new(),
            sz_focus_pic: String::new(),
            sz_press_pic: String::new(),
            sz_check_pic: String::new(),
            sz_grayed_pic: String::new(),
            i_mask: 0,
            color_text: CColor::new(),
            i_flags: 0,
            pos: Point::new(0, 0),
            size: Size::new(0, 0),
            char_size: 0,
            sz_name: String::new(),
            sz_status_text: None,
            color_base: CColor::new(),
            color_focus: CColor::new(),
            e_text_alignment: QM_TOPLEFT,
            e_focus_animation: EFocusAnimation::QM_NOFOCUSANIMATION,
            font: 0,
            b_update_immediately: false,
            m_sc_text_pos: Point::default(),
            m_sc_text_size: Size::default(),
            m_sc_pos: Point::default(),
            m_sc_size: Size::default(),
            m_sc_ch_size: 0,
            m_b_pressed: false,
            cvar_name: None,
            cvar_type: CvarType::CVAR_STRING,
            m_b_force_update: false,
            cvar_string: String::new(),
            cvar_original_string: String::new(),
            cvar_value: 0.0,
            cvar_original_value: 0.0,
        };
        this.set_char_size(EFontSizes::QM_DEFAULTFONT);
        this.set_size(32, 32);
        this.set_picture(
            UI_CHECKBOX_EMPTY,
            UI_CHECKBOX_FOCUS,
            UI_CHECKBOX_PRESSED,
            UI_CHECKBOX_ENABLED,
            UI_CHECKBOX_GRAYED,
        );
        this.b_checked = false;
        this.e_focus_animation = EFocusAnimation::QM_HIGHLIGHTIFFOCUS;
        this.i_flags |= QMF_DROPSHADOW;
        this.b_change_on_pressed = false;
        this.color_base.assign(UI_COLOR_WHITE);
        this.color_focus.assign(UI_COLOR_WHITE);
        this.i_mask = 0;
        this.b_invert_mask = false;
        this
    }

    /// C: `SetPicture(empty, focus, press, check, grayed)` (`CheckBox.h`).
    /// Порядок параметров — как в оригинале.
    pub fn set_picture(&mut self, empty: &str, focus: &str, press: &str, check: &str, grayed: &str) {
        self.sz_empty_pic = empty.to_owned();
        self.sz_focus_pic = focus.to_owned();
        self.sz_press_pic = press.to_owned();
        self.sz_check_pic = check.to_owned();
        self.sz_grayed_pic = grayed.to_owned();
    }

    // ---------- сплющенная база: CMenuBaseItem ----------

    /// C: `SetCharSize(fs)` из `BaseItem.cpp`:
    /// `font = fs + 1`; высота символа по размеру шрифта.
    pub fn set_char_size(&mut self, fs: EFontSizes) {
        self.font = fs as i32 + 1;
        self.char_size = match fs {
            EFontSizes::QM_DEFAULTFONT | EFontSizes::QM_BOLDFONT => UI_MED_CHAR_HEIGHT,
            EFontSizes::QM_SMALLFONT => UI_SMALL_CHAR_HEIGHT,
            EFontSizes::QM_BIGFONT => UI_BIG_CHAR_HEIGHT,
        };
    }

    /// C: `SetCoord(x, y)`.
    pub fn set_coord(&mut self, x: i32, y: i32) {
        self.pos = Point::new(x, y);
    }

    /// C: `SetSize(w, h)` — несомбируемые (unscaled) размеры.
    pub fn set_size(&mut self, w: i32, h: i32) {
        self.size = Size::new(w, h);
    }

    /// C: `SetRect(x, y, w, h)`.
    pub fn set_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.set_coord(x, y);
        self.set_size(w, h);
    }

    /// C: `SetNameAndStatus(name, status, tag)` (tag чекбоксу не нужен).
    pub fn set_name_and_status(&mut self, name: &str, status: Option<&str>) {
        self.sz_name = name.to_owned();
        self.sz_status_text = status.map(str::to_owned);
    }

    /// C: `IsPressed()`.
    pub fn is_pressed(&self) -> bool {
        self.m_b_pressed
    }

    /// C: `SetGrayed(grayed)` (`BaseItem.h`).
    pub fn set_grayed(&mut self, grayed: bool) {
        if grayed {
            self.i_flags |= QMF_GRAYED;
        } else {
            self.i_flags &= !QMF_GRAYED;
        }
    }

    /// C: `ToggleGrayed()`.
    pub fn toggle_grayed(&mut self) {
        self.i_flags ^= QMF_GRAYED;
    }

    /// Масштабированная позиция (`m_scPos`): выставляет фреймворк
    /// (`CalcPosition` базы — dedup, см. NEEDS).
    pub fn set_scaled_pos(&mut self, pos: Point) {
        self.m_sc_pos = pos;
    }
    /// C: `GetRenderPosition()`.
    pub fn scaled_pos(&self) -> Point {
        self.m_sc_pos
    }
    /// Масштабированный размер (`m_scSize`): выставляет фреймворк
    /// (`CalcSizes` базы — dedup, см. NEEDS).
    pub fn set_scaled_size(&mut self, size: Size) {
        self.m_sc_size = size;
    }
    /// C: `GetRenderSize()`.
    pub fn scaled_size(&self) -> Size {
        self.m_sc_size
    }
    /// Масштабированный размер символа (`m_scChSize`): `CalcSizes`.
    pub fn set_scaled_char_size(&mut self, ch: i32) {
        self.m_sc_ch_size = ch;
    }
    pub fn scaled_char_size(&self) -> i32 {
        self.m_sc_ch_size
    }
    /// Выставить `m_bPressed` напрямую (фреймворк/тесты внешнего
    /// драйвера нажатия; штатно флаг ставят `_Event` pressed/released).
    pub fn set_pressed(&mut self, pressed: bool) {
        self.m_b_pressed = pressed;
    }

    // ---------- сплющенная база: CMenuEditable ----------

    /// C: `CvarName()`.
    pub fn cvar_name(&self) -> Option<&str> {
        self.cvar_name.as_deref()
    }
    /// C: `CvarValue()`.
    pub fn cvar_value(&self) -> f32 {
        self.cvar_value
    }
    /// C: `CvarString()`.
    pub fn cvar_string(&self) -> &str {
        &self.cvar_string
    }
    /// C: `CvarType()`.
    pub fn cvar_type(&self) -> CvarType {
        self.cvar_type
    }

    fn cvar_name_str(&self) -> &str {
        // C++ при незалинкованном cvar передаёт NULL в движок (UB);
        // здесь — пустая строка (см. NEEDS).
        self.cvar_name.as_deref().unwrap_or("")
    }

    /// C: `CheckBox::LinkCvar(name)` → `Editable::LinkCvar(name, CVAR_VALUE)`.
    pub fn link_cvar(&mut self, name: &str, engine: &mut dyn CheckBoxEngine) {
        self.link_cvar_typed(name, CvarType::CVAR_VALUE, engine);
    }

    /// C: `CMenuEditable::LinkCvar(name, type)` (`Editable.cpp:31`):
    /// `m_bForceUpdate = true; UpdateCvar(); m_bForceUpdate = false`.
    pub fn link_cvar_typed(&mut self, name: &str, ty: CvarType, engine: &mut dyn CheckBoxEngine) {
        self.cvar_name = Some(name.to_owned());
        self.cvar_type = ty;
        self.m_b_force_update = true;
        self.update_cvar(engine);
        self.m_b_force_update = false;
    }

    /// C: `CMenuEditable::Reload()`: если cvar залинкован — `UpdateCvar()`.
    pub fn reload(&mut self, engine: &mut dyn CheckBoxEngine) {
        if self.cvar_name.is_some() {
            self.update_cvar(engine);
        }
    }

    /// C: `SetCvarValue(float)` (`Editable.cpp:50`): значение +
    /// `onCvarChange` + (только при `bUpdateImmediately`) `WriteCvar`.
    /// В движок напрямую НЕ пишет.
    pub fn set_cvar_value(&mut self, value: f32, engine: &mut dyn CheckBoxEngine) {
        self.cvar_value = value;
        engine.on_cvar_value_change(value);
        if self.b_update_immediately {
            self.write_cvar(engine);
        }
    }

    /// C: `SetCvarString(string)` (`Editable.cpp:58`): `Q_strncpy`
    /// в `CS_SIZE` (обрезка до 63 символов), `onCvarChange`,
    /// немедленная запись при `bUpdateImmediately`.
    pub fn set_cvar_string(&mut self, string: &str, engine: &mut dyn CheckBoxEngine) {
        if self.cvar_string != string {
            self.cvar_string = trunc_cs(string);
        }
        engine.on_cvar_string_change(&self.cvar_string.clone());
        if self.b_update_immediately {
            self.write_cvar(engine);
        }
    }

    /// C: `SetOriginalString(psz)` (`Editable.cpp:70`):
    /// текущее = оригинальное, затем `SetCvarString(original)`.
    pub fn set_original_string(&mut self, psz: &str, engine: &mut dyn CheckBoxEngine) {
        self.cvar_string = trunc_cs(psz);
        self.cvar_original_string = self.cvar_string.clone();
        let orig = self.cvar_original_string.clone();
        self.set_cvar_string(&orig, engine);
    }

    /// C: `SetOriginalValue(val)` (`Editable.cpp:79`):
    /// `m_flValue = m_flOriginalValue = val; SetCvarValue(original)`.
    pub fn set_original_value(&mut self, val: f32, engine: &mut dyn CheckBoxEngine) {
        self.cvar_value = val;
        self.cvar_original_value = val;
        self.set_cvar_value(self.cvar_original_value, engine);
    }

    /// C: `UpdateCvar()` (`Editable.cpp:86`), value- и string-ветки.
    /// Квирк сохранён: при наличии `onCvarGet` кастомный хук зовётся,
    /// `haveUpdate` сбрасывается в `false`, и `UpdateEditable` НЕ
    /// вызывается (помечен `FIXME` уже в оригинале).
    pub fn update_cvar(&mut self, engine: &mut dyn CheckBoxEngine) {
        let mut have_update = self.m_b_force_update;
        if engine.on_cvar_get() {
            have_update = false;
        } else {
            match self.cvar_type {
                CvarType::CVAR_STRING => {
                    let name = self.cvar_name_str().to_owned();
                    let s = engine.get_cvar_string(&name);
                    if self.m_b_force_update || self.cvar_original_string != s {
                        self.set_original_string(&s, engine);
                        have_update = true;
                    }
                }
                CvarType::CVAR_VALUE => {
                    let name = self.cvar_name_str().to_owned();
                    let val = engine.get_cvar_float(&name);
                    if self.m_b_force_update || self.cvar_original_value != val {
                        self.set_original_value(val, engine);
                        have_update = true;
                    }
                }
            }
        }
        if have_update {
            self.update_editable(engine);
        }
    }

    /// C: `ResetCvar()` (`Editable.cpp:126`).
    pub fn reset_cvar(&mut self, engine: &mut dyn CheckBoxEngine) {
        match self.cvar_type {
            CvarType::CVAR_STRING => {
                let orig = self.cvar_original_string.clone();
                self.set_cvar_string(&orig, engine);
            }
            CvarType::CVAR_VALUE => self.set_cvar_value(self.cvar_original_value, engine),
        }
    }

    /// C: `DiscardChanges()`: `ResetCvar()` + `WriteCvar()`.
    pub fn discard_changes(&mut self, engine: &mut dyn CheckBoxEngine) {
        self.reset_cvar(engine);
        self.write_cvar(engine);
    }

    /// C: `WriteCvar()` (`Editable.cpp:141`): `onCvarWrite`, если есть;
    /// иначе движок: `CvarSetString`/`CvarSetValue` по типу.
    pub fn write_cvar(&mut self, engine: &mut dyn CheckBoxEngine) {
        let name = self.cvar_name_str().to_owned();
        match self.cvar_type {
            CvarType::CVAR_STRING => {
                let value = self.cvar_string.clone();
                if !engine.on_cvar_write_string(&name, &value) {
                    engine.cvar_set_string(&name, &value);
                }
            }
            CvarType::CVAR_VALUE => {
                let value = self.cvar_value;
                if !engine.on_cvar_write_value(&name, value) {
                    engine.cvar_set_value(&name, value);
                }
            }
        }
    }

    // ---------- внутренности чекбокса ----------

    /// C: `CMenuBaseItem::_Event(ev)` (`BaseItem.cpp:123`) в части,
    /// видимой чекбоксу: `QM_PRESSED` ставит `m_bPressed = true`,
    /// `QM_RELEASED` сбрасывает, затем диспатч колбэка (`emit_event`).
    fn event(&mut self, engine: &mut dyn CheckBoxEngine, ev: MenuEvent) {
        match ev {
            MenuEvent::QM_PRESSED => self.m_b_pressed = true,
            MenuEvent::QM_RELEASED => self.m_b_pressed = false,
            _ => {}
        }
        engine.emit_event(ev);
    }

    /// C: `CMenuBaseItem::PlayLocalSound(name)`: тишина при `QMF_SILENT`.
    fn play_local_sound(&self, engine: &mut dyn CheckBoxEngine, name: &str) {
        if self.i_flags & QMF_SILENT != 0 {
            return;
        }
        engine.play_local_sound(name);
    }

    /// Гейт активации, общий у `KeyDown`/`KeyUp` в оригинале:
    /// мышь — только при `QMF_HASMOUSEFOCUS`, клавиатура — только
    /// без `QMF_MOUSEONLY`; успех = звук `uiSoundGlow`.
    fn activation_sound(&self, key: i32) -> Option<&'static str> {
        match key {
            K_MOUSE1 => {
                if self.i_flags & QMF_HASMOUSEFOCUS == 0 {
                    return None;
                }
                Some(UI_SOUND_GLOW)
            }
            K_ENTER | K_KP_ENTER | K_AUX1 => {
                if self.i_flags & QMF_MOUSEONLY != 0 {
                    return None;
                }
                Some(UI_SOUND_GLOW)
            }
            _ => None,
        }
    }

    /// C: `CMenuCheckBox::VidInit()` (`CheckBox.cpp:46`):
    /// `colorText.SetDefault(uiColorHelp)`, базовая часть
    /// (`CalcPosition`/`CalcSizes` — dedup, масштабированные поля
    /// выставляет фреймворк до вызова), подпись правее картинки:
    /// `x = m_scPos.x + m_scSize.w * 1.5f`, размер — по шрифту.
    pub fn vid_init(&mut self, renderer: &mut dyn CheckBoxRenderer) {
        self.color_text.set_default(UI_COLOR_HELP);
        self.m_sc_text_pos = Point::new(
            (self.m_sc_pos.x as f32 + self.m_sc_size.w as f32 * 1.5) as i32,
            self.m_sc_pos.y,
        );
        self.m_sc_text_size.w =
            renderer.text_wide_scaled(self.font, &self.sz_name, self.m_sc_ch_size);
        self.m_sc_text_size.h = self.m_sc_ch_size;
    }

    /// C: приватные `m_scTextPos`/`m_scTextSize` — акцессоры для интегратора.
    pub fn text_pos(&self) -> Point {
        self.m_sc_text_pos
    }
    pub fn text_size(&self) -> Size {
        self.m_sc_text_size
    }

    /// C: `CMenuCheckBox::KeyUp(key)` (`CheckBox.cpp:57`): событие
    /// `QM_RELEASED` всегда при срабатывании гейта; переключение —
    /// только при `!bChangeOnPressed` (применить на отпускании),
    /// затем `SetCvarValue`, `QM_CHANGED` и звук (только когда
    /// значение реально сменилось). Возврат — «зазвучал ли» гейт.
    pub fn key_up(&mut self, key: i32, engine: &mut dyn CheckBoxEngine) -> bool {
        let sound = self.activation_sound(key);
        if let Some(sound) = sound {
            self.event(engine, MenuEvent::QM_RELEASED);
            if !self.b_change_on_pressed {
                self.b_checked = !self.b_checked;
                self.set_cvar_value(self.b_checked as i32 as f32, engine);
                self.event(engine, MenuEvent::QM_CHANGED);
                self.play_local_sound(engine, sound);
            }
        }
        sound.is_some()
    }

    /// C: `CMenuCheckBox::KeyDown(key)` (`CheckBox.cpp:93`): зеркально —
    /// `QM_PRESSED`, переключение только при `bChangeOnPressed`.
    pub fn key_down(&mut self, key: i32, engine: &mut dyn CheckBoxEngine) -> bool {
        let sound = self.activation_sound(key);
        if let Some(sound) = sound {
            self.event(engine, MenuEvent::QM_PRESSED);
            if self.b_change_on_pressed {
                self.b_checked = !self.b_checked;
                self.set_cvar_value(self.b_checked as i32 as f32, engine);
                self.event(engine, MenuEvent::QM_CHANGED);
                self.play_local_sound(engine, sound);
            }
        }
        sound.is_some()
    }

    /// C: `CMenuCheckBox::UpdateEditable()` (`CheckBox.cpp:201`):
    /// `bChecked = !!EngFuncs::GetCvarFloat(m_szCvarName)`.
    pub fn update_editable(&mut self, engine: &mut dyn CheckBoxEngine) {
        let name = self.cvar_name_str().to_owned();
        self.b_checked = engine.get_cvar_float(&name) != 0.0;
    }

    /// C: статический `CMenuCheckBox::BitMaskCb(pSelf, pExtra)`
    /// (`CheckBox.h:65`), дословно:
    /// `if (!bInvertMask == bChecked) *extra |= iMask else *extra &= ~iMask`
    /// (эквивалентно: бит выставлен ⇔ `bChecked != bInvertMask`).
    pub fn bit_mask_cb(&self, extra: &mut u32) {
        if (!self.b_invert_mask) == self.b_checked {
            *extra |= self.i_mask;
        } else {
            *extra &= !self.i_mask;
        }
    }

    /// C: `CMenuCheckBox::Draw()` (`CheckBox.cpp:135`).
    ///
    /// `is_current_selected` — замена проверки
    /// `this != m_pParent->ItemAtCursor()`: вызывающий (фреймворк,
    /// dedup) передаёт `self == parent.ItemAtCursor()`
    /// (без родителя C++ разыменовывает null — здесь просто `false`).
    pub fn draw(&self, renderer: &mut dyn CheckBoxRenderer, is_current_selected: bool) {
        let textflags = (if self.i_flags & QMF_DROPSHADOW != 0 {
            ETF_SHADOW
        } else {
            0
        }) | ETF_NOSIZELIMIT
            | ETF_FORCECOL;

        renderer.draw_string(
            self.font,
            self.m_sc_text_pos,
            self.m_sc_text_size,
            &self.sz_name,
            self.color_text.to_rgba(),
            self.m_sc_ch_size,
            self.e_text_alignment,
            textflags,
        );

        if let Some(status) = &self.sz_status_text {
            if self.i_flags & QMF_NOTIFY != 0 {
                let scale_x = renderer.scale_x();
                let mut coord_x = if !self.sz_name.is_empty() {
                    (290.0 * scale_x) as i32
                } else {
                    (self.m_sc_size.w as f32 + 16.0 * scale_x) as i32
                };
                coord_x += self.m_sc_pos.x;
                let coord_y = self.m_sc_pos.y + self.m_sc_size.h / 2
                    - renderer.console_character_height() / 2;
                let (r, g, b) = unpack_rgb(UI_COLOR_HELP);
                renderer.draw_set_text_color(r, g, b);
                renderer.draw_console_string(Point::new(coord_x, coord_y), status);
            }
        }

        if self.i_flags & QMF_GRAYED != 0 {
            renderer.draw_pic(
                self.m_sc_pos,
                self.m_sc_size,
                UI_COLOR_WHITE,
                &self.sz_grayed_pic,
                ERenderMode::QM_DRAWNORMAL,
            );
            return;
        }

        let no_focus = (self.i_flags & QMF_MOUSEONLY != 0
            && self.i_flags & QMF_HASMOUSEFOCUS == 0)
            || !is_current_selected;
        if no_focus {
            if !self.b_checked {
                renderer.draw_pic(
                    self.m_sc_pos,
                    self.m_sc_size,
                    self.color_base.to_rgba(),
                    &self.sz_empty_pic,
                    ERenderMode::QM_DRAWNORMAL,
                );
            } else {
                renderer.draw_pic(
                    self.m_sc_pos,
                    self.m_sc_size,
                    self.color_base.to_rgba(),
                    &self.sz_check_pic,
                    ERenderMode::QM_DRAWNORMAL,
                );
            }
            return;
        }

        if self.m_b_pressed {
            renderer.draw_pic(
                self.m_sc_pos,
                self.m_sc_size,
                self.color_base.to_rgba(),
                &self.sz_press_pic,
                ERenderMode::QM_DRAWNORMAL,
            );
        } else if self.e_focus_animation == EFocusAnimation::QM_HIGHLIGHTIFFOCUS {
            if self.b_checked {
                // Две текстуры: pressed обычным цветом + focus аддитивно
                // «чуть оранжевым» (`uiInputTextColor`) — как в оригинале.
                renderer.draw_pic(
                    self.m_sc_pos,
                    self.m_sc_size,
                    self.color_base.to_rgba(),
                    &self.sz_press_pic,
                    ERenderMode::QM_DRAWNORMAL,
                );
                renderer.draw_pic(
                    self.m_sc_pos,
                    self.m_sc_size,
                    UI_INPUT_TEXT_COLOR,
                    &self.sz_focus_pic,
                    ERenderMode::QM_DRAWADDITIVE,
                );
            } else {
                renderer.draw_pic(
                    self.m_sc_pos,
                    self.m_sc_size,
                    self.color_focus.to_rgba(),
                    &self.sz_focus_pic,
                    ERenderMode::QM_DRAWNORMAL,
                );
            }
        } else if self.b_checked {
            renderer.draw_pic(
                self.m_sc_pos,
                self.m_sc_size,
                self.color_base.to_rgba(),
                &self.sz_check_pic,
                ERenderMode::QM_DRAWNORMAL,
            );
        } else {
            renderer.draw_pic(
                self.m_sc_pos,
                self.m_sc_size,
                self.color_base.to_rgba(),
                &self.sz_empty_pic,
                ERenderMode::QM_DRAWNORMAL,
            );
        }
    }
}

impl Default for CMenuCheckBox {
    fn default() -> Self {
        Self::new()
    }
}

/// Свободная форма `BitMaskCb` — та же формула, что метод выше
/// (удобна, когда `pSelf`/`pExtra` живут вне объекта чекбокса).
pub fn bit_mask_cb_value(checked: bool, invert_mask: bool, mask: u32, extra: &mut u32) {
    if (!invert_mask) == checked {
        *extra |= mask;
    } else {
        *extra &= !mask;
    }
}

/// C: обрезка `Q_strncpy(dst, src, CS_SIZE)` — максимум `CS_SIZE - 1`
/// символов (+ нуль-терминатор в C++ не храним).
fn trunc_cs(s: &str) -> String {
    s.chars().take(CS_SIZE - 1).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Записывающий движок: журнал вызовов в порядке следования.
    #[derive(Default)]
    struct Rec {
        log: Vec<String>,
        cvar_float: f32,
        cvar_string: String,
        get_hook: bool,
    }

    impl CheckBoxEngine for Rec {
        fn get_cvar_float(&mut self, _name: &str) -> f32 {
            self.cvar_float
        }
        fn get_cvar_string(&mut self, _name: &str) -> String {
            self.cvar_string.clone()
        }
        fn cvar_set_value(&mut self, name: &str, value: f32) {
            self.log.push(format!("set_value:{name}={value}"));
        }
        fn cvar_set_string(&mut self, name: &str, value: &str) {
            self.log.push(format!("set_string:{name}={value}"));
        }
        fn play_local_sound(&mut self, name: &str) {
            self.log.push(format!("sound:{name}"));
        }
        fn emit_event(&mut self, ev: MenuEvent) {
            self.log.push(format!("event:{ev:?}"));
        }
        fn on_cvar_value_change(&mut self, value: f32) {
            self.log.push(format!("cvar_change:{value}"));
        }
        fn on_cvar_string_change(&mut self, value: &str) {
            self.log.push(format!("cvar_change_str:{value}"));
        }
        fn on_cvar_get(&mut self) -> bool {
            self.get_hook
        }
    }

    /// Записывающий рендерер.
    struct RecR {
        log: Vec<String>,
        wide: i32,
        console_h: i32,
        scale_x: f32,
    }

    impl RecR {
        fn new() -> Self {
            Self { log: Vec::new(), wide: 77, console_h: 16, scale_x: 2.0 }
        }
    }

    impl CheckBoxRenderer for RecR {
        fn text_wide_scaled(&mut self, _font: HFont, _text: &str, _char_h: i32) -> i32 {
            self.wide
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
            let (px, py, w, h) = (pos.x, pos.y, size.w, size.h);
            self.log.push(format!(
                "str:f{font}@{px},{py}/{w}x{h} '{text}' col={color:#010x} ch={char_h} al={align} fl={flags}"
            ));
        }
        fn draw_pic(&mut self, _pos: Point, _size: Size, color: u32, pic: &str, mode: ERenderMode) {
            self.log.push(format!("pic:{pic} col={color:#010x} mode={mode:?}"));
        }
        fn console_character_height(&mut self) -> i32 {
            self.console_h
        }
        fn draw_set_text_color(&mut self, r: i32, g: i32, b: i32) {
            self.log.push(format!("textcolor:{r},{g},{b}"));
        }
        fn draw_console_string(&mut self, pos: Point, text: &str) {
            self.log.push(format!("console:{}@{},{} ", text, pos.x, pos.y).trim_end().to_owned());
        }
        fn scale_x(&self) -> f32 {
            self.scale_x
        }
    }

    fn checkbox_at() -> CMenuCheckBox {
        let mut cb = CMenuCheckBox::new();
        cb.set_scaled_pos(Point::new(10, 20));
        cb.set_scaled_size(Size::new(32, 32));
        cb.set_scaled_char_size(26);
        cb
    }

    #[test]
    fn ctor_defaults() {
        let cb = CMenuCheckBox::new();
        assert!(!cb.b_checked);
        assert!(!cb.b_invert_mask);
        assert!(!cb.b_change_on_pressed);
        assert_eq!(cb.i_mask, 0);
        assert_eq!(cb.sz_empty_pic, "gfx/shell/cb_empty");
        assert_eq!(cb.sz_focus_pic, "gfx/shell/cb_over");
        assert_eq!(cb.sz_press_pic, "gfx/shell/cb_down");
        assert_eq!(cb.sz_check_pic, "gfx/shell/cb_checked");
        assert_eq!(cb.sz_grayed_pic, "gfx/shell/cb_disabled");
        assert_eq!(cb.e_focus_animation, EFocusAnimation::QM_HIGHLIGHTIFFOCUS);
        assert_ne!(cb.i_flags & QMF_DROPSHADOW, 0);
        assert_eq!(cb.color_base.to_rgba(), UI_COLOR_WHITE);
        assert!(cb.color_base.is_ok()); // operator= ставит init
        assert_eq!(cb.color_focus.to_rgba(), UI_COLOR_WHITE);
        assert_eq!(cb.size, Size::new(32, 32));
        assert_eq!(cb.font, 1); // QM_DEFAULTFONT(0) + 1
        assert_eq!(cb.char_size, UI_MED_CHAR_HEIGHT);
        assert_eq!(cb.e_text_alignment, QM_TOPLEFT);
        assert_eq!(cb.cvar_type(), CvarType::CVAR_STRING); // нуль enum'а базы
        assert_eq!(cb.color_text.to_rgba(), 0);
        assert!(!cb.color_text.is_ok());
    }

    #[test]
    fn key_up_enter_toggles_on_release_order() {
        let mut cb = CMenuCheckBox::new();
        let mut e = Rec::default();
        assert!(cb.key_up(K_ENTER, &mut e));
        assert!(cb.b_checked);
        assert_eq!(cb.cvar_value(), 1.0);
        assert_eq!(
            e.log,
            [
                "event:QM_RELEASED",
                "cvar_change:1",
                "event:QM_CHANGED",
                "sound:media/launch_glow1.wav",
            ]
        );
        // второе отпускание — обратно в false / 0.0
        assert!(cb.key_up(K_KP_ENTER, &mut e));
        assert!(!cb.b_checked);
        assert_eq!(cb.cvar_value(), 0.0);
    }

    #[test]
    fn key_down_does_not_toggle_by_default() {
        let mut cb = CMenuCheckBox::new();
        let mut e = Rec::default();
        assert!(cb.key_down(K_ENTER, &mut e));
        assert!(!cb.b_checked); // применён только на отпускании
        assert!(cb.is_pressed()); // _Event(QM_PRESSED) ставит m_bPressed
        assert_eq!(e.log, ["event:QM_PRESSED"]);
    }

    #[test]
    fn change_on_pressed_toggles_on_down_only() {
        let mut cb = CMenuCheckBox::new();
        cb.b_change_on_pressed = true;
        let mut e = Rec::default();
        assert!(cb.key_down(K_AUX1, &mut e));
        assert!(cb.b_checked);
        assert_eq!(
            e.log,
            [
                "event:QM_PRESSED",
                "cvar_change:1",
                "event:QM_CHANGED",
                "sound:media/launch_glow1.wav",
            ]
        );
        e.log.clear();
        assert!(cb.key_up(K_AUX1, &mut e));
        assert!(cb.b_checked); // на отпускании второго переключения нет
        assert!(!cb.is_pressed());
        assert_eq!(e.log, ["event:QM_RELEASED"]);
    }

    #[test]
    fn mouse_gate_requires_mouse_focus() {
        let mut cb = CMenuCheckBox::new();
        let mut e = Rec::default();
        assert!(!cb.key_up(K_MOUSE1, &mut e));
        assert!(!cb.key_down(K_MOUSE1, &mut e));
        assert!(e.log.is_empty());
        assert!(!cb.b_checked);
        cb.i_flags |= QMF_HASMOUSEFOCUS;
        assert!(cb.key_up(K_MOUSE1, &mut e));
        assert!(cb.b_checked);
    }

    #[test]
    fn mouseonly_blocks_keyboard_not_mouse() {
        let mut cb = CMenuCheckBox::new();
        cb.i_flags |= QMF_MOUSEONLY | QMF_HASMOUSEFOCUS;
        let mut e = Rec::default();
        assert!(!cb.key_up(K_ENTER, &mut e));
        assert!(!cb.key_down(K_KP_ENTER, &mut e));
        assert!(e.log.is_empty());
        assert!(cb.key_up(K_MOUSE1, &mut e));
        assert!(cb.b_checked);
        // посторонняя клавиша — игнор
        assert!(!cb.key_up(999, &mut e));
    }

    #[test]
    fn silent_suppresses_sound_but_toggles() {
        let mut cb = CMenuCheckBox::new();
        cb.i_flags |= QMF_SILENT;
        let mut e = Rec::default();
        assert!(cb.key_up(K_ENTER, &mut e));
        assert!(cb.b_checked);
        assert!(!e.log.iter().any(|s| s.starts_with("sound:")));
    }

    #[test]
    fn update_editable_from_cvar_float() {
        let mut cb = CMenuCheckBox::new();
        let mut e = Rec { cvar_float: 2.5, ..Default::default() };
        cb.update_editable(&mut e);
        assert!(cb.b_checked); // !!2.5
        e.cvar_float = 0.0;
        cb.update_editable(&mut e);
        assert!(!cb.b_checked);
        e.cvar_float = -1.0;
        cb.update_editable(&mut e);
        assert!(cb.b_checked);
    }

    #[test]
    fn link_cvar_forces_value_type_and_updates() {
        let mut cb = CMenuCheckBox::new();
        let mut e = Rec { cvar_float: 1.0, ..Default::default() };
        cb.link_cvar("some_cvar", &mut e);
        assert_eq!(cb.cvar_type(), CvarType::CVAR_VALUE);
        assert_eq!(cb.cvar_name(), Some("some_cvar"));
        assert!(cb.b_checked); // force-update -> UpdateEditable
        assert_eq!(cb.cvar_value(), 1.0);
        // без force и без изменений движка UpdateEditable не дёргается:
        e.cvar_float = 0.0;
        cb.update_cvar(&mut e); // orig(1) != val(0) -> обновит
        assert!(!cb.b_checked);
    }

    #[test]
    fn update_cvar_get_hook_quirk_skips_update_editable() {
        // onCvarGet есть -> haveUpdate=false -> UpdateEditable не вызывается
        let mut cb = CMenuCheckBox::new();
        let mut e = Rec { cvar_float: 1.0, get_hook: true, ..Default::default() };
        cb.link_cvar("c", &mut e);
        assert!(!cb.b_checked);
    }

    #[test]
    fn set_cvar_value_immediate_write() {
        let mut cb = CMenuCheckBox::new();
        cb.link_cvar_typed("c", CvarType::CVAR_VALUE, &mut NullEngine);
        let mut e = Rec::default();
        cb.set_cvar_value(1.0, &mut e);
        assert!(!e.log.iter().any(|s| s.starts_with("set_value:"))); // в движок не пишет
        cb.b_update_immediately = true;
        cb.set_cvar_value(0.0, &mut e);
        assert!(e.log.iter().any(|s| s == "set_value:c=0"));
    }

    #[test]
    fn write_cvar_hook_suppresses_engine_set() {
        struct Hook;
        impl CheckBoxEngine for Hook {
            fn cvar_set_value(&mut self, _n: &str, _v: f32) {
                panic!("engine set must not be called when onCvarWrite hook handled it");
            }
            fn on_cvar_write_value(&mut self, _n: &str, _v: f32) -> bool {
                true
            }
        }
        let mut cb = CMenuCheckBox::new();
        cb.link_cvar_typed("c", CvarType::CVAR_VALUE, &mut NullEngine);
        cb.set_cvar_value(1.0, &mut Hook);
        cb.b_update_immediately = true;
        cb.discard_changes(&mut Hook); // reset (orig=0) + write via hook
        assert_eq!(cb.cvar_value(), 0.0);
    }

    #[test]
    fn bit_mask_cb_truth_table() {
        // бит ставится ⇔ bChecked != bInvertMask
        for (checked, invert, expect_set) in [
            (true, false, true),
            (false, false, false),
            (true, true, false),
            (false, true, true),
        ] {
            let mut cb = CMenuCheckBox::new();
            cb.b_checked = checked;
            cb.b_invert_mask = invert;
            cb.i_mask = 0b1010;
            let mut extra = 0u32;
            cb.bit_mask_cb(&mut extra);
            assert_eq!(extra & 0b1010 != 0, expect_set, "checked={checked} invert={invert}");
            if !expect_set {
                let mut extra = 0xFFFFu32;
                cb.bit_mask_cb(&mut extra);
                assert_eq!(extra & 0b1010, 0);
                assert_eq!(extra & !0b1010, 0xFFFF & !0b1010);
            }
            // свободная форма совпадает
            let mut a = 0xFFFFu32;
            bit_mask_cb_value(checked, invert, 0b1010, &mut a);
            let mut b = 0xFFFFu32;
            cb.bit_mask_cb(&mut b);
            assert_eq!(a, b);
        }
    }

    #[test]
    fn vid_init_text_geometry_and_color() {
        let mut cb = checkbox_at();
        cb.set_name_and_status("ABCD", None);
        let mut r = RecR::new();
        cb.vid_init(&mut r);
        // x = 10 + 32*1.5 = 58, y = m_scPos.y = 20
        assert_eq!(cb.text_pos(), Point::new(58, 20));
        assert_eq!(cb.text_size(), Size::new(77, 26));
        assert_eq!(cb.color_text.to_rgba(), UI_COLOR_HELP);
        assert!(cb.color_text.is_ok());
        // SetDefault второй раз не перезатирает выставленный цвет
        cb.color_text.assign(0xFF00_0000);
        cb.vid_init(&mut r);
        assert_eq!(cb.color_text.to_rgba(), 0xFF00_0000);
    }

    #[test]
    fn draw_grayed_pic_white_and_returns() {
        let mut cb = checkbox_at();
        cb.set_name_and_status("N", None);
        cb.vid_init(&mut RecR::new());
        cb.b_checked = true;
        cb.set_grayed(true);
        let mut r = RecR::new();
        cb.draw(&mut r, true);
        assert!(r.log[0].starts_with("str:"));
        assert_eq!(r.log.len(), 2);
        assert!(r.log[1].starts_with("pic:gfx/shell/cb_disabled"));
        assert!(r.log[1].contains("col=0xffffffff"));
    }

    #[test]
    fn draw_no_focus_empty_or_check() {
        let mut cb = checkbox_at();
        cb.vid_init(&mut RecR::new());
        let mut r = RecR::new();
        cb.draw(&mut r, false); // не выбран курсором
        assert!(r.log[1].starts_with("pic:gfx/shell/cb_empty"));
        cb.b_checked = true;
        let mut r = RecR::new();
        cb.draw(&mut r, false);
        assert!(r.log[1].starts_with("pic:gfx/shell/cb_checked"));
        // mouseonly без мыши — тоже «без фокуса», даже если выбран
        cb.i_flags |= QMF_MOUSEONLY;
        let mut r = RecR::new();
        cb.draw(&mut r, true);
        assert!(r.log[1].starts_with("pic:gfx/shell/cb_checked"));
    }

    #[test]
    fn draw_focused_variants() {
        let mut cb = checkbox_at();
        cb.vid_init(&mut RecR::new());
        // unchecked + highlight -> focus pic цветом colorFocus
        let mut r = RecR::new();
        cb.draw(&mut r, true);
        assert!(r.log[1].starts_with("pic:gfx/shell/cb_over"), "{:?}", r.log);
        // checked + highlight -> pressed (colorBase) + focus аддитивно uiInputTextColor
        cb.b_checked = true;
        let mut r = RecR::new();
        cb.draw(&mut r, true);
        assert!(r.log[1].starts_with("pic:gfx/shell/cb_down"), "{:?}", r.log);
        assert!(r.log[2].starts_with("pic:gfx/shell/cb_over"), "{:?}", r.log);
        assert!(r.log[2].contains("mode=QM_DRAWADDITIVE"));
        assert!(r.log[2].contains(&format!("col={UI_INPUT_TEXT_COLOR:#010x}")));
        // pressed (через KeyDown) перекрывает всё
        let mut e = Rec::default();
        assert!(cb.key_down(K_ENTER, &mut e));
        let mut r = RecR::new();
        cb.draw(&mut r, true);
        assert_eq!(r.log.len(), 2);
        assert!(r.log[1].starts_with("pic:gfx/shell/cb_down"));
        // без highlight-анимации: checked -> check, unchecked -> empty
        cb.key_up(K_ENTER, &mut e); // отпустил: pressed сброшен, но при
        // !bChangeOnPressed KeyUp ещё и тогглит bChecked (CheckBox.cpp:81-84)
        assert!(!cb.b_checked);
        cb.b_checked = true; // восстановить для ветки checked ниже
        cb.e_focus_animation = EFocusAnimation::QM_NOFOCUSANIMATION;
        let mut r = RecR::new();
        cb.draw(&mut r, true);
        assert!(r.log[1].starts_with("pic:gfx/shell/cb_checked"));
        cb.b_checked = false;
        let mut r = RecR::new();
        cb.draw(&mut r, true);
        assert!(r.log[1].starts_with("pic:gfx/shell/cb_empty"));
    }

    #[test]
    fn draw_status_notify_positions() {
        // имя непустое: x = 290*scaleX + pos.x = 580+10; y = 20 + 32/2 - 16/2 = 28
        let mut cb = checkbox_at();
        cb.set_name_and_status("Name", Some("hint"));
        cb.i_flags |= QMF_NOTIFY;
        cb.vid_init(&mut RecR::new());
        let mut r = RecR::new();
        cb.draw(&mut r, false);
        assert!(r.log.iter().any(|s| s == "textcolor:127,127,127"), "{:?}", r.log);
        assert!(r.log.iter().any(|s| s == "console:hint@590,28"), "{:?}", r.log);
        // имя пустое: x = size.w + 16*scaleX + pos.x = 32+32+10 = 74
        let mut cb = checkbox_at();
        cb.set_name_and_status("", Some("hint"));
        cb.i_flags |= QMF_NOTIFY;
        cb.vid_init(&mut RecR::new());
        let mut r = RecR::new();
        cb.draw(&mut r, false);
        assert!(r.log.iter().any(|s| s == "console:hint@74,28"), "{:?}", r.log);
        // без QMF_NOTIFY статус не рисуется
        let mut cb = checkbox_at();
        cb.set_name_and_status("Name", Some("hint"));
        cb.vid_init(&mut RecR::new());
        let mut r = RecR::new();
        cb.draw(&mut r, false);
        assert!(!r.log.iter().any(|s| s.starts_with("console:")));
    }

    #[test]
    fn draw_text_flags_shadow_only_with_dropshadow() {
        let mut cb = checkbox_at();
        cb.vid_init(&mut RecR::new());
        let mut r = RecR::new();
        cb.draw(&mut r, false); // DROPSHADOW в конструкторе -> ETF_SHADOW|NOSIZELIMIT|FORCECOL = 1|2|4=7
        assert!(r.log[0].ends_with("fl=7"), "{:?}", r.log);
        cb.i_flags &= !QMF_DROPSHADOW;
        let mut r = RecR::new();
        cb.draw(&mut r, false);
        // BaseMenu.h: FORCECOL=BIT(0)=1, NOSIZELIMIT=BIT(2)=4 -> 4|1=5 (без SHADOW=2)
        assert!(r.log[0].ends_with("fl=5"), "{:?}", r.log); // NOSIZELIMIT|FORCECOL
    }

    #[test]
    fn set_picture_custom() {
        let mut cb = CMenuCheckBox::new();
        cb.set_picture("e", "f", "p", "c", "g");
        assert_eq!(cb.sz_empty_pic, "e");
        assert_eq!(cb.sz_focus_pic, "f");
        assert_eq!(cb.sz_press_pic, "p");
        assert_eq!(cb.sz_check_pic, "c");
        assert_eq!(cb.sz_grayed_pic, "g");
    }

    #[test]
    fn string_cvar_path_and_truncation() {
        let mut cb = CMenuCheckBox::new();
        let mut e = Rec { cvar_string: "hello".into(), ..Default::default() };
        cb.link_cvar_typed("s", CvarType::CVAR_STRING, &mut e);
        assert_eq!(cb.cvar_string(), "hello");
        let long = "x".repeat(100);
        cb.set_cvar_string(&long, &mut e);
        assert_eq!(cb.cvar_string().chars().count(), CS_SIZE - 1);
        cb.reset_cvar(&mut e);
        assert_eq!(cb.cvar_string(), "hello");
    }

    #[test]
    fn unpack_rgb_matches_utils_h() {
        assert_eq!(unpack_rgb(UI_COLOR_HELP), (127, 127, 127));
        assert_eq!(unpack_rgb(0xFFF0_B418), (240, 180, 24));
        assert_eq!(unpack_rgb(0x0000_00FF), (0, 0, 255));
    }
}
