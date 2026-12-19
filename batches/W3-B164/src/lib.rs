//! Порт `xash3d/mainui/controls/Switch.h` (70 строк) +
//! `Switch.cpp` (267 строк) — `CMenuSwitch`, простой свитч в стиле Android 4.0+:
//! ряд сегментов одного контрола, ровно один активен, клик переключает
//! (циклически при `bMouseToggle`, либо по сегменту под курсором), значение
//! пишется в связанную cvar (`UpdateEditable` читает `GetCvarFloat`).
//!
//! Наследования в Rust нет: [`MenuSwitch`] содержит [`MenuEditable`]
//! (поле `base`, аналог `BaseClass`/`CMenuEditable`), а тот — [`MenuBaseItem`].
//! Вызовы движка/отрисовки (`EngFuncs::*`, `UI_DrawString/FillRect/...`,
//! `g_FontMgr.GetTextWideScaled`, `UI_CursorInRect`) вынесены в локальный
//! трейт [`SwitchBackend`]; дефолтная реализация `base_vid_init` в трейте
//! повторяет `CMenuBaseItem::VidInit` (CalcPosition/CalcSizes + SetDefault
//! базовых цветов) для случая без родителя (`m_pParent == NULL` — родительский
//! офсет в CalcPosition при этом в C++ не применяется, ветка точна).
//!
//! Зависимые типы повторены локально минимально и помечены `integrator: dedup`:
//! [`Point`]/[`Size`] (Primitive.h), [`CColor`] (Color.h), флаги `QMF_*`
//! (Primitive.h), `ETF_*` (BaseMenu.h), ключи `K_*` (engine/keydefs.h),
//! палитры `uiColor*`/`uiSoundGlow` (BaseMenu.cpp), [`MenuBaseItem`]/
//! [`MenuEditable`] — только наблюдаемые из Switch поля и методы.

#![allow(non_camel_case_types, non_snake_case)]


// ---------------------------------------------------------------------------
// dedup: Point / Size (mainui/Primitive.h:111-189), скейл — BaseMenu.cpp:134-142
// ---------------------------------------------------------------------------

/// dedup wave2D: `Point`/`Size` — канон `xtypes` (Primitive.h:111-189).
/// Локальные определения, `impl new`/`scale(&self,…)` и операторы
/// `Add`/`Sub`/`AddAssign`/`SubAssign` (Point) и `Add`/`Sub` (Size) удалены:
/// канонические тождественны (`scale(self,…)` — Copy, вызовы `pos.scale(..)`/
/// `size.scale(..)` без изменений; для `Size` канон даёт также
/// `AddAssign`/`SubAssign` — суперсет). Публичные имена — re-export.
pub use xtypes::{Point, Size};

// ---------------------------------------------------------------------------
// dedup: CColor (mainui/Color.h:20-75)
// ---------------------------------------------------------------------------

/// `class CColor` (Color.h:20-75): packed `rgba` + флаг `init`.
/// `SetDefault` ставит значение только если `!IsOk()` (Color.h:42-45) —
/// именно так Switch::VidInit заполняет свои четыре цвета.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CColor {
    /// `rgba` (Color.h:50, public).
    pub rgba: u32,
    init: bool,
}

impl Default for CColor {
    /// `CColor()` (Color.h:23): `rgba = 0`, `init = false`.
    fn default() -> Self {
        Self { rgba: 0, init: false }
    }
}

impl CColor {
    /// `CColor(unsigned int)` (Color.h:25).
    pub const fn new(rgba: u32) -> Self {
        Self { rgba, init: false }
    }

    /// `Set(unsigned int)` (Color.h:36-40): RGBA + `init = true`.
    pub fn set(&mut self, color: u32) {
        self.rgba = color;
        self.init = true;
    }

    /// `SetDefault(unsigned int)` (Color.h:42-45).
    pub fn set_default(&mut self, color: u32) {
        if !self.is_ok() {
            self.set(color);
        }
    }

    /// `IsOk()` (Color.h:48).
    pub fn is_ok(&self) -> bool {
        self.init
    }
}

impl From<u32> for CColor {
    /// `CColor(unsigned int)`.
    fn from(rgba: u32) -> Self {
        Self::new(rgba)
    }
}



// ---------------------------------------------------------------------------
// dedup: константы Primitive.h / BaseMenu.h / BaseMenu.cpp / keydefs.h
// ---------------------------------------------------------------------------

/// `UI_MAX_MENUITEMS` (BaseMenu.h:31) — размер массивов `m_szNames/m_Points/m_Sizes`.
pub const UI_MAX_MENUITEMS: usize = 64;

/// Флаги пунктов меню (Primitive.h:54-69, `BIT(n) = 1U << n`). Здесь — только
/// используемые в Switch.cpp/BaseItem-пути: GRAYED|INACTIVE|DROPSHADOW|SILENT|
/// HASMOUSEFOCUS|MOUSEONLY|NOTIFY (+ DISABLESCALING для Calc* в базе).
pub const QMF_GRAYED: u32 = 1 << 1;
/// `QMF_INACTIVE` (Primitive.h:55).
pub const QMF_INACTIVE: u32 = 1 << 2;
/// `QMF_DROPSHADOW` (Primitive.h:56) — ставится в ctor Switch (cpp:37).
pub const QMF_DROPSHADOW: u32 = 1 << 4;
/// `QMF_SILENT` (Primitive.h:57) — проверяется в `PlayLocalSound` (BaseItem.h:126-132).
pub const QMF_SILENT: u32 = 1 << 5;
/// `QMF_HASMOUSEFOCUS` (Primitive.h:58).
pub const QMF_HASMOUSEFOCUS: u32 = 1 << 6;
/// `QMF_MOUSEONLY` (Primitive.h:59).
pub const QMF_MOUSEONLY: u32 = 1 << 7;
/// `QMF_NOTIFY` (Primitive.h:60).
pub const QMF_NOTIFY: u32 = 1 << 9;
/// `QMF_DISABLESCAILING` (Primitive.h:64; в C++ опечатка в имени сохранена).
pub const QMF_DISABLESCAILING: u32 = 1 << 13;

/// `QMF_DISABLESCALING` — правильное написание того же бита.
pub const QMF_DISABLESCALING: u32 = QMF_DISABLESCAILING;

/// Выравнивание текста (Primitive.h:73-85). Нужны CENTER (ctor Switch) и
/// TOPLEFT (ctor базы).
pub const QM_CENTER: u32 = 0;
/// `QM_TOP` (Primitive.h:76).
pub const QM_TOP: u32 = 1 << 0;
/// `QM_LEFT` (Primitive.h:78).
pub const QM_LEFT: u32 = 1 << 2;
/// `QM_TOPLEFT = QM_TOP | QM_LEFT` (Primitive.h:81).
pub const QM_TOPLEFT: u32 = QM_TOP | QM_LEFT;

/// Флаги отрисовки текста (BaseMenu.h:176-182): `ETF_FORCECOL = BIT(0)`, `ETF_SHADOW = BIT(1)`.
pub const ETF_FORCECOL: u32 = 1 << 0;
/// `ETF_SHADOW`.
pub const ETF_SHADOW: u32 = 1 << 1;

/// Ключи (engine/keydefs.h:23,25,66,88,158).
pub const K_ENTER: i32 = 13;
/// `K_SPACE` (keydefs.h:25).
pub const K_SPACE: i32 = 32;
/// `K_KP_ENTER` (keydefs.h:66).
pub const K_KP_ENTER: i32 = 169;
/// `K_AUX1` (keydefs.h:88).
pub const K_AUX1: i32 = 207;
/// `K_MOUSE1` (keydefs.h:158).
pub const K_MOUSE1: i32 = 241;

/// Высоты шрифтов (FontRenderer.h:19,22,29 — ветка без CS16CLIENT).
pub const UI_SMALL_CHAR_HEIGHT: i32 = 20;
/// `UI_MED_CHAR_HEIGHT` (FontRenderer.h:22) — для DEFAULT/BOLD в SetCharSize.
pub const UI_MED_CHAR_HEIGHT: i32 = 26;
/// `UI_BIG_CHAR_HEIGHT` (FontRenderer.h:29).
pub const UI_BIG_CHAR_HEIGHT: i32 = 40;
/// `UI_CONSOLE_CHAR_HEIGHT` (FontRenderer.h:16) — дефолт backend'а.
pub const UI_CONSOLE_CHAR_HEIGHT: i32 = 18;

/// Размеры шрифтов (FontRenderer.h:32-46, ветка без CLIENT_DLL):
/// `QM_DEFAULTFONT=0, QM_SMALLFONT, QM_BIGFONT, QM_BOLDFONT`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum FontSize {
    /// `QM_DEFAULTFONT = 0`.
    Default = 0,
    /// `QM_SMALLFONT = 1`.
    Small = 1,
    /// `QM_BIGFONT = 2`.
    Big = 2,
    /// `QM_BOLDFONT = 3`.
    Bold = 3,
}

/// `QM_DEFAULTFONT`.
pub const QM_DEFAULTFONT: i32 = FontSize::Default as i32;
/// `QM_SMALLFONT`.
pub const QM_SMALLFONT: i32 = FontSize::Small as i32;
/// `QM_BIGFONT`.
pub const QM_BIGFONT: i32 = FontSize::Big as i32;
/// `QM_BOLDFONT` (Switch.cpp:29).
pub const QM_BOLDFONT: i32 = FontSize::Bold as i32;

// Глобальные палитры/звук (BaseMenu.cpp:60,68-77; значения по умолчанию —
// integrator: dedup, в C++ это мутабельные глобалы из colors.lst).
/// `uiSoundGlow` (BaseMenu.cpp:60).
pub const UI_SOUND_GLOW: &str = "media/launch_glow1.wav";
/// `uiSoundGlow` как `&'static str` в C++-терминах оригинала.
pub const uiSoundGlow: &str = UI_SOUND_GLOW;
/// `uiColorHelp` (BaseMenu.cpp:68).
pub const UI_COLOR_HELP: u32 = 0xFF7F7F7F;
/// `uiPromptTextColor` (BaseMenu.cpp:70).
pub const UI_PROMPT_TEXT_COLOR: u32 = 0xFFF0B418;
/// `uiPromptFocusColor` (BaseMenu.cpp:71).
pub const UI_PROMPT_FOCUS_COLOR: u32 = 0xFFFFFF00;
/// `uiInputFgColor` (BaseMenu.cpp:74).
pub const UI_INPUT_FG_COLOR: u32 = 0xFF555555;
/// `uiColorDkGrey` (BaseMenu.cpp:76).
pub const UI_COLOR_DK_GREY: u32 = 0x80404040;
/// `uiColorBlack` (BaseMenu.cpp:77).
pub const UI_COLOR_BLACK: u32 = 0x80000000;

/// `UnpackRGB(r, g, b, ulRGB)` (Utils.h:89-94) — возвращает `(r, g, b)`.
pub fn unpack_rgb(color: u32) -> (i32, i32, i32) {
    (
        ((color & 0xFF_0000) >> 16) as i32,
        ((color & 0xFF_00) >> 8) as i32,
        (color & 0xFF) as i32,
    )
}

// ---------------------------------------------------------------------------
// dedup: события меню (mainui/EventSystem.h:67-75)
// ---------------------------------------------------------------------------

/// `enum menuEvent_e` (EventSystem.h:67-75). Дискриминанты = значения C.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum MenuEvent {
    /// `QM_GOTFOCUS = 1`.
    GotFocus = 1,
    /// `QM_LOSTFOCUS = 2`.
    LostFocus = 2,
    /// `QM_RELEASED = 3`.
    Released = 3,
    /// `QM_CHANGED = 4`.
    Changed = 4,
    /// `QM_PRESSED = 5`.
    Pressed = 5,
    /// `QM_IMRESIZED = 6`.
    #[default]
    ImResized = 6,
}

/// `QM_RELEASED` как `i32`.
pub const QM_RELEASED: i32 = MenuEvent::Released as i32;
/// `QM_CHANGED` как `i32`.
pub const QM_CHANGED: i32 = MenuEvent::Changed as i32;
/// `QM_PRESSED` как `i32`.
pub const QM_PRESSED: i32 = MenuEvent::Pressed as i32;

// ---------------------------------------------------------------------------
// dedup: минимальный CMenuBaseItem (controls/BaseItem.h/.cpp — отдельный батч)
// ---------------------------------------------------------------------------

/// integrator: dedup with `CMenuBaseItem` (`mainui/controls/BaseItem.h/.cpp`).
///
/// Локальная минимальная копия только полей/методов, наблюдаемых из Switch:
/// `iFlags`, `pos`/`size` (+ scaled-версии `m_sc*`), `charSize`/`font`,
/// `szName`/`szStatusText`, `colorBase/colorFocus/colorStroke`,
/// `eTextAlignment`, `m_bPressed`; ctor повторяет BaseItem.cpp:23-45,
/// `SetSize/SetCoord/SetCharSize` — BaseItem.h:144-150 / BaseItem.cpp:100-121,
/// `CalcPosition/CalcSizes/VidInit` — BaseItem.cpp:60-68,154-220 **без
/// родительской ветки** (`m_pParent == NULL`, `IsAbsolutePositioned()==false`
/// по умолчанию: оффсет родителя в C++ применяется только при `m_pParent != NULL`).
/// Не моделируются: каллбэки `_Event` на саму базу (см. backend.event),
/// KeyValueData, parent/фокус-анимации.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuBaseItem {
    /// `iFlags` (BaseItem.h:164).
    pub i_flags: u32,
    /// `pos` (BaseItem.h:166) — не масштабированная позиция.
    pub pos: Point,
    /// `size` (BaseItem.h:167) — не масштабированный размер.
    pub size: Size,
    /// `charSize` (BaseItem.h:168).
    pub char_size: i32,
    /// `font` (BaseItem.h:181) — `HFont` handle (`EFontSizes + 1`, BaseItem.cpp:102).
    pub font: i32,
    /// `szName` (BaseItem.h:170; в C++ `const char*`, здесь owned `String`, ctor: `""`).
    pub name: String,
    /// `szStatusText` (BaseItem.h:171; в C++ `const char*`, здесь `Option<String>`).
    pub status_text: Option<String>,
    /// `colorBase` (BaseItem.h:174).
    pub color_base: CColor,
    /// `colorFocus` (BaseItem.h:175) — hover-подсветка сегментов в Switch::Draw.
    pub color_focus: CColor,
    /// `colorStroke` (BaseItem.h:184).
    pub color_stroke: CColor,
    /// `eTextAlignment` (BaseItem.h:177; в C++ `unsigned int`).
    pub text_alignment: u32,
    /// `m_scPos` (BaseItem.h:202, protected) — масштабированная позиция.
    pub scaled_pos: Point,
    /// `m_scSize` (BaseItem.h:203).
    pub scaled_size: Size,
    /// `m_scChSize` (BaseItem.h:204).
    pub scaled_char_size: i32,
    /// `m_bPressed` (BaseItem.h:198) — ставится/снимается в `_Event` (BaseItem.cpp:130-140).
    pub pressed: bool,
}

impl Default for MenuBaseItem {
    fn default() -> Self {
        Self::new()
    }
}

impl MenuBaseItem {
    /// `CMenuBaseItem()` (BaseItem.cpp:23-45) в наблюдаемой части:
    /// `SetNameAndStatus("", NULL)`, `SetCharSize(QM_DEFAULTFONT)`,
    /// `SetCoord(0,0)`, `SetSize(0,0)`, `iFlags = 0`,
    /// `eTextAlignment = QM_TOPLEFT`.
    pub fn new() -> Self {
        let mut item = Self {
            i_flags: 0,
            pos: Point::new(0, 0),
            size: Size::new(0, 0),
            char_size: 0,
            font: 0,
            name: String::new(),
            status_text: None,
            color_base: CColor::default(),
            color_focus: CColor::default(),
            color_stroke: CColor::default(),
            text_alignment: QM_TOPLEFT,
            scaled_pos: Point::new(0, 0),
            scaled_size: Size::new(0, 0),
            scaled_char_size: 0,
            pressed: false,
        };
        item.set_char_size(FontSize::Default);
        item
    }

    /// `SetCoord(x, y)` (BaseItem.h:144): `pos.x = x; pos.y = y`.
    pub fn set_coord(&mut self, x: i32, y: i32) {
        self.pos = Point::new(x, y);
    }

    /// `SetSize(w, h)` (BaseItem.h:145).
    pub fn set_size(&mut self, w: i32, h: i32) {
        self.size = Size::new(w, h);
    }

    /// `SetCharSize(fs)` (BaseItem.cpp:100-121): `font = fs + 1`; высота:
    /// DEFAULT/BOLD -> 26, SMALL -> 20, BIG -> 40.
    pub fn set_char_size(&mut self, fs: FontSize) {
        self.font = fs as i32 + 1;
        self.char_size = match fs {
            FontSize::Default | FontSize::Bold => UI_MED_CHAR_HEIGHT,
            FontSize::Small => UI_SMALL_CHAR_HEIGHT,
            FontSize::Big => UI_BIG_CHAR_HEIGHT,
        };
    }

    /// `SetNameAndStatus(name, status, tag = NULL)` (BaseItem.h:152-157)
    /// в части name/status (`szTag` не моделируется).
    pub fn set_name_and_status(&mut self, name: &str, status: Option<&str>) {
        self.name = name.to_string();
        self.status_text = status.map(str::to_string);
    }

    /// `IsPressed()` (BaseItem.h:161).
    pub fn is_pressed(&self) -> bool {
        self.pressed
    }

    /// `CalcPosition()` (BaseItem.cpp:154-186) без родителя:
    /// `m_scPos = pos` при DISABLESCALING, иначе `pos.Scale()`;
    /// отрицательные координаты — от правого/нижнего края экрана.
    pub fn calc_position(&mut self, scale_x: f32, scale_y: f32, screen_w: i32, screen_h: i32) {
        if self.i_flags & QMF_DISABLESCALING != 0 {
            self.scaled_pos = self.pos;
        } else {
            self.scaled_pos = self.pos.scale(scale_x, scale_y);
        }
        if self.scaled_pos.x < 0 {
            self.scaled_pos.x = screen_w + self.scaled_pos.x;
        }
        if self.scaled_pos.y < 0 {
            self.scaled_pos.y = screen_h + self.scaled_pos.y;
        }
        // m_pParent == NULL в standalone-порте: оффсет родителя не применяется.
    }

    /// `CalcSizes()` (BaseItem.cpp:188-220) без родителя.
    pub fn calc_sizes(&mut self, scale_x: f32, scale_y: f32, screen_w: i32, screen_h: i32) {
        self.scaled_char_size = self.char_size;
        if self.i_flags & QMF_DISABLESCALING != 0 {
            self.scaled_size = self.size;
        } else {
            self.scaled_size = self.size.scale(scale_x, scale_y);
            self.scaled_char_size = (self.scaled_char_size as f32 * scale_y) as i32;
        }
        if self.scaled_size.w < 0 {
            self.scaled_size.w = screen_w + self.scaled_size.w - self.scaled_pos.x;
        }
        if self.scaled_size.h < 0 {
            self.scaled_size.h = screen_h + self.scaled_size.h - self.scaled_pos.y;
        }
    }
}

/// C++-имя базового класса (для traceability при интеграции).
pub type CMenuBaseItem = MenuBaseItem;

// ---------------------------------------------------------------------------
// dedup: минимальный CMenuEditable (controls/Editable.h/.cpp — отдельный батч)
// ---------------------------------------------------------------------------

/// `enum cvarType_e` (Editable.h:34-38): `CVAR_STRING = 0`, `CVAR_VALUE = 1`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum CvarType {
    /// `CVAR_STRING = 0` (дефолт ctor: `m_eType()` обнуляется, Editable.cpp:19).
    #[default]
    String = 0,
    /// `CVAR_VALUE = 1` — единственный тип, который ставит Switch::LinkCvar.
    Value = 1,
}

/// integrator: dedup with `CMenuEditable` (`mainui/controls/Editable.h/.cpp`).
///
/// Локальная минимальная копия: только поля/методы, наблюдаемые из Switch —
/// `m_szCvarName`, `m_eType`, `m_flValue`/`m_flOriginalValue`, `m_bForceUpdate`,
/// `bUpdateImmediately`; `LinkCvar(name, CVAR_VALUE)` (Editable.cpp:31-41),
/// `SetCvarValue` (50-56), `SetOriginalValue` (79-84), `WriteCvar` (141-152),
/// `ResetCvar` (126-133), `Reload` (43-48). Ветка `UpdateCvar` с `onCvarGet`
/// (Editable.cpp:90-94) и строковый путь (`CS_SIZE`-буферы, SetOriginalString)
/// не моделируются: Switch линкуется только как CVAR_VALUE (Switch.h:38-41).
/// Колбэки `onCvarChange/onCvarWrite` — уведомления [`SwitchBackend`]
/// (`on_cvar_change` / `write_cvar_value`); `onCvarGet` на интеграции — NEEDS.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuEditable {
    /// Базовый подобъект `CMenuBaseItem`.
    pub base: MenuBaseItem,
    /// `m_szCvarName` (Editable.h:82; в C++ `const char*`, здесь `Option<String>`).
    pub cvar_name: Option<String>,
    /// `m_eType` (Editable.h:83).
    pub cvar_type: CvarType,
    /// `m_flValue` (Editable.h:87).
    pub value: f32,
    /// `m_flOriginalValue` (Editable.h:87).
    pub original_value: f32,
    /// `bUpdateImmediately` (Editable.h:79). В C++ ctor его не инициализирует
    /// (Editable.cpp:18-24) — здесь безопасный `false`.
    pub b_update_immediately: bool,
    /// `m_bForceUpdate` (Editable.h:85, protected).
    pub force_update: bool,
}

impl Default for MenuEditable {
    fn default() -> Self {
        Self::new()
    }
}

impl MenuEditable {
    /// `CMenuEditable()` (Editable.cpp:18-24): все поля обнулены, тип — `CVAR_STRING`.
    pub fn new() -> Self {
        Self {
            base: MenuBaseItem::new(),
            cvar_name: None,
            cvar_type: CvarType::String,
            value: 0.0,
            original_value: 0.0,
            b_update_immediately: false,
            force_update: false,
        }
    }

    /// `CvarName()` (Editable.h:44), `None` = NULL в C++.
    pub fn cvar_name(&self) -> Option<&str> {
        self.cvar_name.as_deref()
    }

    /// `SetCvarValue(value)` (Editable.cpp:50-56): `m_flValue = value`;
    /// `onCvarChange` (если задан); при `bUpdateImmediately` — `WriteCvar()`.
    pub fn set_cvar_value<B: SwitchBackend>(&mut self, backend: &mut B, value: f32) {
        self.value = value;
        backend.on_cvar_change();
        if self.b_update_immediately {
            self.write_cvar_value(backend);
        }
    }

    /// `SetOriginalValue(val)` (Editable.cpp:79-84):
    /// `m_flValue = m_flOriginalValue = val`, затем `SetCvarValue(m_flOriginalValue)`.
    pub fn set_original_value<B: SwitchBackend>(&mut self, backend: &mut B, val: f32) {
        self.value = val;
        self.original_value = val;
        self.set_cvar_value(backend, self.original_value);
    }

    /// `WriteCvar()` (Editable.cpp:141-152) без `onCvarWrite`-колбэка:
    /// `EngFuncs::CvarSetValue(m_szCvarName, m_flValue)` (тип VALUE у Switch).
    pub fn write_cvar_value<B: SwitchBackend>(&mut self, backend: &mut B) {
        let name = self.cvar_name.clone().unwrap_or_default();
        backend.write_cvar_value(&name, self.value);
    }

    /// `ResetCvar()` (Editable.cpp:126-133) в ветке VALUE.
    pub fn reset_cvar<B: SwitchBackend>(&mut self, backend: &mut B) {
        let v = self.original_value;
        self.set_cvar_value(backend, v);
    }
}

/// C++-имя промежуточного базового класса.
pub type CMenuEditable = MenuEditable;

// ---------------------------------------------------------------------------
// Backend-шов: EngFuncs + g_FontMgr + UI_CursorInRect/UI_Draw* + BaseClass::VidInit
// ---------------------------------------------------------------------------

/// Окружение движка/отрисовки для [`MenuSwitch`].
///
/// Зеркалится из Switch.cpp: `EngFuncs::GetCvarFloat` (cpp:266),
/// `EngFuncs::CvarSetValue` через `WriteCvar` (Editable.cpp:149),
/// `EngFuncs::PlayLocalSound` через `PlayLocalSound` (BaseItem.h:126-132;
/// проверку `QMF_SILENT` делает сам порт), `_Event` -> колбэки меню
/// (BaseItem.cpp:123-145; `onReleasedClActive`-ветку и сам колбэк представляет
/// `event`), `g_FontMgr.GetTextWideScaled` (cpp:94,116),
/// `UI_CursorInRect` (cpp:68,248), `UI_DrawString/FillRect/DrawRectangle`
/// (cpp:205,239,254,261), `EngFuncs::DrawSetTextColor/DrawConsoleString/
/// ConsoleCharacterHeight` (cpp:212-218), `uiStatic.scaleX/scaleY` и
/// `ScreenWidth/ScreenHeight` в Calc* базы.
pub trait SwitchBackend {
    /// `g_FontMgr.GetTextWideScaled(font, text, char_size)` (cpp:94,116).
    /// `font` — handle из базы (`font = EFontSizes + 1`).
    fn text_wide_scaled(&mut self, font: i32, text: &str, char_size: i32) -> i32;

    /// `UI_CursorInRect(pos, size)` (BaseMenu.h:167-170 -> BaseMenu.cpp:149-156,
    /// границы включительно: курсор на `x + w` ещё внутри).
    fn cursor_in_rect(&mut self, pos: Point, size: Size) -> bool;

    /// `EngFuncs::GetCvarFloat(name)` (cpp:266; также Editable.cpp:111).
    fn get_cvar_float(&mut self, name: &str) -> f32;

    /// `onCvarChange` (Editable.cpp:54) — уведомление без передачи item'а.
    fn on_cvar_change(&mut self) {}

    /// `WriteCvar()` -> `EngFuncs::CvarSetValue(name, value)` (Editable.cpp:149);
    /// `onCvarWrite`-колбэк на интеграции сливается сюда же.
    fn write_cvar_value(&mut self, _name: &str, _value: f32) {}

    /// `_Event(ev)` — колбэк пункта меню (BaseItem.cpp:123-145). Флаг
    /// `m_bPressed` порт выставляет сам (Pressed -> true, Released -> false).
    fn event(&mut self, _ev: MenuEvent) {}

    /// `EngFuncs::PlayLocalSound(sound)` (BaseItem.h:131).
    fn play_local_sound(&mut self, _sound: &str) {}

    /// `UI_DrawString(font, pos, size, text, color, charH, justify, flags)` (cpp:205,240,255).
    #[allow(clippy::too_many_arguments)]
    fn draw_string(
        &mut self,
        _font: i32,
        _pos: Point,
        _size: Size,
        _text: &str,
        _color: u32,
        _char_h: i32,
        _alignment: u32,
        _flags: u32,
    ) {
    }

    /// `UI_FillRect(pos, size, color)` (cpp:239,254).
    fn fill_rect(&mut self, _pos: Point, _size: Size, _color: u32) {}

    /// `UI_DrawRectangle(pos, size, color)` (cpp:261).
    fn draw_rectangle(&mut self, _pos: Point, _size: Size, _color: u32) {}

    /// `EngFuncs::DrawSetTextColor(r, g, b)` (cpp:217).
    fn draw_set_text_color(&mut self, _r: i32, _g: i32, _b: i32) {}

    /// `EngFuncs::DrawConsoleString(coord, text)` (cpp:218).
    fn draw_console_string(&mut self, _pos: Point, _text: &str) {}

    /// `EngFuncs::ConsoleCharacterHeight()` (cpp:212). Дефолт — `UI_CONSOLE_CHAR_HEIGHT`.
    fn console_character_height(&mut self) -> i32 {
        UI_CONSOLE_CHAR_HEIGHT
    }

    /// `uiStatic.scaleX` (cpp:211,230; BaseMenu.cpp:134-142).
    fn scale_x(&self) -> f32 {
        1.0
    }

    /// `uiStatic.scaleY` (cpp:231).
    fn scale_y(&self) -> f32 {
        1.0
    }

    /// `ScreenWidth` — правый край для отрицательных координат в Calc*.
    fn screen_width(&self) -> i32 {
        640
    }

    /// `ScreenHeight` — нижний край для отрицательных координат в Calc*.
    fn screen_height(&self) -> i32 {
        480
    }

    /// `CMenuBaseItem::VidInit()` (BaseItem.cpp:60-68) без родителя:
    /// `CalcPosition()`, `CalcSizes()`, затем `SetDefault` для
    /// `colorBase/uiPromptTextColor`, `colorFocus/uiPromptFocusColor`,
    /// `colorStroke/uiInputFgColor`.
    fn base_vid_init(&mut self, base: &mut MenuBaseItem) {
        let (sx, sy, sw, sh) = (self.scale_x(), self.scale_y(), self.screen_width(), self.screen_height());
        base.calc_position(sx, sy, sw, sh);
        base.calc_sizes(sx, sy, sw, sh);
        base.color_base.set_default(UI_PROMPT_TEXT_COLOR);
        base.color_focus.set_default(UI_PROMPT_FOCUS_COLOR);
        base.color_stroke.set_default(UI_INPUT_FG_COLOR);
    }
}

/// Пустой backend: движок/отрисовка — no-op, курсор нигде, cvar = 0.0,
/// ширина текста = 0 (заглушка, не поведение `g_FontMgr`: сегменты при этом
/// делятся поровну за счёт guard'а на `sum == 0` в [`MenuSwitch::vid_init`]).
/// Масштаб/экран — поля (дефолт 1.0/1.0, 640x480) для Calc* базы.
#[derive(Clone, Copy, Debug)]
pub struct NoopSwitchBackend {
    pub scale_x: f32,
    pub scale_y: f32,
    pub screen_width: i32,
    pub screen_height: i32,
}

impl Default for NoopSwitchBackend {
    fn default() -> Self {
        Self {
            scale_x: 1.0,
            scale_y: 1.0,
            screen_width: 640,
            screen_height: 480,
        }
    }
}

impl SwitchBackend for NoopSwitchBackend {
    fn text_wide_scaled(&mut self, _font: i32, _text: &str, _char_size: i32) -> i32 {
        0
    }
    fn cursor_in_rect(&mut self, _pos: Point, _size: Size) -> bool {
        false
    }
    fn get_cvar_float(&mut self, _name: &str) -> f32 {
        0.0
    }
    fn scale_x(&self) -> f32 {
        self.scale_x
    }
    fn scale_y(&self) -> f32 {
        self.scale_y
    }
    fn screen_width(&self) -> i32 {
        self.screen_width
    }
    fn screen_height(&self) -> i32 {
        self.screen_height
    }
}

// ---------------------------------------------------------------------------
// CMenuSwitch (Switch.h:26-67, Switch.cpp)
// ---------------------------------------------------------------------------

/// `typedef CMenuEditable BaseClass;` (Switch.h:29).
pub type BaseClass = MenuEditable;

/// `class CMenuSwitch : public CMenuEditable` (Switch.h:26).
///
/// Композиция вместо наследования: поле `base` — базовый подобъект.
/// В C++ массивы `m_szNames[64]`/`m_Points[64]`/`m_Sizes[64]` — здесь `Vec`
/// длиной `switches_count()` (то же наблюдаемое поведение: слоты за пределами
/// числа свитчей не читаются; `AddSwitch` в C++ без проверки границ писал бы
/// за массив — порт лишние молча игнорирует, см. [`MenuSwitch::add_switch`]).
#[derive(Clone, Debug, PartialEq)]
pub struct MenuSwitch {
    /// Базовый подобъект `CMenuEditable` (`BaseClass`).
    pub base: MenuEditable,

    /// `bMouseToggle` (Switch.h:46): true — клик циклически `state+1`.
    pub b_mouse_toggle: bool,
    /// `bKeepToggleWidth` (Switch.h:47): true — сегменты равной ширины независимо от текста.
    pub b_keep_toggle_width: bool,
    /// `bChangeOnPressed` (Switch.h:48): менять состояние по нажатию, а не по отпусканию.
    pub b_change_on_pressed: bool,

    /// `iSelectColor` (Switch.h:50) — фон активного сегмента.
    pub select_color: CColor,
    /// `iBackgroundColor` (Switch.h:51) — фон неактивных сегментов.
    pub background_color: CColor,
    /// `iFgTextColor` (Switch.h:52) — текст активного сегмента.
    pub fg_text_color: CColor,
    /// `iBgTextColor` (Switch.h:53) — текст неактивных сегментов.
    pub bg_text_color: CColor,

    /// `fTextOffsetX` (Switch.h:55) — сдвиг текста сегментов (в ctor сброшен в 0).
    pub f_text_offset_x: f32,
    /// `fTextOffsetY` (Switch.h:56).
    pub f_text_offset_y: f32,

    /// `m_iState` (Switch.h:60, private).
    state: i32,
    /// `m_szNames[UI_MAX_MENUITEMS]` (Switch.h:62) + счётчик `m_iSwitches`.
    /// `None` — NULL-имя из C++ (VidInit тогда даёт сегменту равную долю).
    switches: Vec<Option<String>>,
    /// `m_Points[UI_MAX_MENUITEMS]` (Switch.h:63), параллельно `switches`.
    points: Vec<Point>,
    /// `m_Sizes[UI_MAX_MENUITEMS]` (Switch.h:64), параллельно `switches`.
    sizes: Vec<Size>,
    /// `m_scTextPos` (Switch.h:65) — позиция подписи перед свитчем.
    text_pos: Point,
    /// `m_scTextSize` (Switch.h:66) — размер подписи.
    text_size: Size,
}

impl Default for MenuSwitch {
    fn default() -> Self {
        Self::new()
    }
}

impl MenuSwitch {
    /// `CMenuSwitch()` (Switch.cpp:24-46) дословно по шагам базы:
    /// `bMouseToggle = true`, `bKeepToggleWidth = false`, `SetSize(220, 35)`,
    /// `SetCharSize(QM_BOLDFONT)`, офсеты текста 0, `eTextAlignment = QM_CENTER`,
    /// `iFlags |= QMF_DROPSHADOW`, `m_iState = m_iSwitches = 0`,
    /// массивы занулены, `bChangeOnPressed = false`.
    pub fn new() -> Self {
        let mut base = MenuEditable::new();
        base.base.set_size(220, 35);
        base.base.set_char_size(FontSize::Bold);
        base.base.text_alignment = QM_CENTER;
        base.base.i_flags |= QMF_DROPSHADOW;
        Self {
            base,
            b_mouse_toggle: true,
            b_keep_toggle_width: false,
            b_change_on_pressed: false,
            select_color: CColor::default(),
            background_color: CColor::default(),
            fg_text_color: CColor::default(),
            bg_text_color: CColor::default(),
            f_text_offset_x: 0.0,
            f_text_offset_y: 0.0,
            state: 0,
            switches: Vec::new(),
            points: Vec::new(),
            sizes: Vec::new(),
            text_pos: Point::default(),
            text_size: Size::default(),
        }
    }

    /// Базовый подобъект (`BaseClass` subobject).
    pub fn base(&self) -> &MenuEditable {
        &self.base
    }

    /// Базовый подобъект (изменяемый).
    pub fn base_mut(&mut self) -> &mut MenuEditable {
        &mut self.base
    }

    /// `int GetState()` (Switch.h:44) — `m_iState`.
    pub fn get_state(&self) -> i32 {
        self.state
    }

    /// Алиас `get_state` в Rust-стиле.
    pub fn state(&self) -> i32 {
        self.state
    }

    /// `m_iSwitches` — число сегментов.
    pub fn switches_count(&self) -> usize {
        self.switches.len()
    }

    /// `m_szNames[i]`: `Some(text)`, `None` при NULL-имени или выходе за границы.
    pub fn switch_name(&self, i: usize) -> Option<&str> {
        self.switches.get(i).and_then(|s| s.as_deref())
    }

    /// `m_Points[i]` после VidInit (дефолт — `(0,0)` до первого VidInit).
    pub fn switch_point(&self, i: usize) -> Option<Point> {
        self.points.get(i).copied()
    }

    /// `m_Sizes[i]` после VidInit.
    pub fn switch_size(&self, i: usize) -> Option<Size> {
        self.sizes.get(i).copied()
    }

    /// `m_scTextPos` после VidInit.
    pub fn text_pos(&self) -> Point {
        self.text_pos
    }

    /// `m_scTextSize` после VidInit.
    pub fn text_size(&self) -> Size {
        self.text_size
    }

    /// `void AddSwitch(const char *text)` (Switch.cpp:48-51):
    /// `m_szNames[m_iSwitches++] = text`.
    ///
    /// Расхождение вынужденное: в C++ нет проверки `UI_MAX_MENUITEMS` —
    /// 65-й свитч пишет за массив. Порт при полной ёмкости (64) лишнее
    /// молча игнорирует, счётчик не растёт.
    pub fn add_switch(&mut self, text: &str) {
        self.add_switch_opt(Some(text));
    }

    /// `AddSwitch` с NULL-текстом (`None`): в VidInit такой сегмент не
    /// измеряется шрифтом и получает равную долю ширины (cpp:93-95).
    pub fn add_switch_opt(&mut self, text: Option<&str>) {
        if self.switches.len() >= UI_MAX_MENUITEMS {
            return;
        }
        self.switches.push(text.map(str::to_string));
        self.points.push(Point::default());
        self.sizes.push(Size::default());
    }

    /// `int IsNewStateByMouseClick()` (Switch.cpp:53-76, private в C++):
    ///
    /// - `bMouseToggle`: `state = m_iState + 1`; если `>= m_iSwitches` — сброс в 0
    ///   (при 0 свитчей: `1 >= 0` -> 0).
    /// - иначе: по всем сегментам, если курсор в прямоугольнике сегмента И
    ///   сегмент не текущий — `state = i`. **Без break**: при перекрытии
    ///   побеждает последний совпавший (границы `UI_CursorInRect` включительно,
    ///   поэтому курсор ровно на стыке даёт последний сегмент).
    pub fn is_new_state_by_mouse_click<B: SwitchBackend>(&self, backend: &mut B) -> i32 {
        let mut state = self.state;
        if self.b_mouse_toggle {
            state += 1;
            if state >= self.switches.len() as i32 {
                state = 0;
            }
        } else {
            for i in 0..self.switches.len() {
                let in_rect = backend.cursor_in_rect(self.points[i], self.sizes[i]);
                if in_rect && self.state != i as i32 {
                    state = i as i32;
                }
            }
        }
        state
    }

    /// `_Event(ev)` (BaseItem.cpp:123-145) в наблюдаемой части: ставит/снимает
    /// `m_bPressed` и зовёт колбэк (`backend.event`).
    fn emit_event<B: SwitchBackend>(&mut self, backend: &mut B, ev: MenuEvent) {
        match ev {
            MenuEvent::Pressed => self.base.base.pressed = true,
            MenuEvent::Released => self.base.base.pressed = false,
            _ => {}
        }
        backend.event(ev);
    }

    /// `PlayLocalSound(name)` (BaseItem.h:126-132): при `QMF_SILENT` — тишина.
    fn play_local_sound<B: SwitchBackend>(&self, backend: &mut B, sound: &str) {
        if self.base.base.i_flags & QMF_SILENT != 0 {
            return;
        }
        backend.play_local_sound(sound);
    }

    /// Общая ветка смены состояния из KeyUp/KeyDown (cpp:150-155 / 188-194):
    /// `m_iState = state; SetCvarValue(m_iState); _Event(QM_CHANGED); PlayLocalSound(sound)`.
    fn apply_new_state<B: SwitchBackend>(&mut self, backend: &mut B, state: i32, sound: &str) {
        self.state = state;
        let v = self.state as f32;
        self.base.set_cvar_value(backend, v);
        self.emit_event(backend, MenuEvent::Changed);
        self.play_local_sound(backend, sound);
    }

    /// `bool KeyUp(int key) override` (Switch.cpp:120-159) дословно:
    ///
    /// - `K_MOUSE1`: без `QMF_HASMOUSEFOCUS` — игнор; иначе новое состояние
    ///   по [`is_new_state_by_mouse_click`], при смене — звук задан;
    /// - `K_ENTER|K_KP_ENTER|K_SPACE|K_AUX1`: без `QMF_MOUSEONLY` — звук задан
    ///   (состояние при этом **не** меняется и не вычисляется);
    /// - если звук задан: `_Event(QM_RELEASED)`; при `haveNewState &&
    ///   !bChangeOnPressed` — смена состояния, `SetCvarValue`, `QM_CHANGED`, звук;
    /// - возврат: `sound != NULL`.
    pub fn key_up<B: SwitchBackend>(&mut self, backend: &mut B, key: i32) -> bool {
        let mut sound: Option<&'static str> = None;
        let mut have_new_state = false;
        let mut state = self.state;

        match key {
            K_MOUSE1 => {
                if self.base.base.i_flags & QMF_HASMOUSEFOCUS != 0 {
                    state = self.is_new_state_by_mouse_click(backend);
                    have_new_state = state != self.state;
                    if have_new_state {
                        sound = Some(UI_SOUND_GLOW);
                    }
                }
            }
            K_ENTER | K_KP_ENTER | K_SPACE | K_AUX1 => {
                if self.base.base.i_flags & QMF_MOUSEONLY == 0 {
                    sound = Some(UI_SOUND_GLOW);
                }
            }
            _ => {}
        }

        if let Some(sound) = sound {
            self.emit_event(backend, MenuEvent::Released);
            if have_new_state && !self.b_change_on_pressed {
                self.apply_new_state(backend, state, sound);
            }
        }

        sound.is_some()
    }

    /// `bool KeyDown(int key) override` (Switch.cpp:161-198) дословно, включая
    /// исходный квирк: в мышиной ветке `sound` **не выставляется** (cpp:169-175),
    /// поэтому клик мышью в KeyDown никогда не доходит до `QM_PRESSED`, не
    /// возвращает true и не меняет состояние — даже при `bChangeOnPressed`
    /// (смена по нажатию для мыши в оригинале мертва; работает только
    /// отпускание в KeyUp при `!bChangeOnPressed`). Клавиши Enter/Space/AUX1
    /// дают только `QM_PRESSED` и true, состояние не трогают.
    pub fn key_down<B: SwitchBackend>(&mut self, backend: &mut B, key: i32) -> bool {
        let mut sound: Option<&'static str> = None;
        let mut have_new_state = false;
        let mut state = self.state;

        match key {
            K_MOUSE1 => {
                if self.base.base.i_flags & QMF_HASMOUSEFOCUS != 0 {
                    state = self.is_new_state_by_mouse_click(backend);
                    have_new_state = state != self.state;
                    // NOTE: в оригинале здесь нет `sound = uiSoundGlow` (cpp:174) —
                    // квирк сохранён намеренно.
                }
            }
            K_ENTER | K_KP_ENTER | K_SPACE | K_AUX1 => {
                if self.base.base.i_flags & QMF_MOUSEONLY == 0 {
                    sound = Some(UI_SOUND_GLOW);
                }
            }
            _ => {}
        }

        if let Some(sound) = sound {
            self.emit_event(backend, MenuEvent::Pressed);
            if have_new_state && self.b_change_on_pressed {
                self.apply_new_state(backend, state, sound);
            }
        }

        sound.is_some()
    }

    /// `void VidInit() override` (Switch.cpp:78-118):
    ///
    /// 1. `SetDefault` четырёх цветов свитча из палитры (только если цвет ещё
    ///    не задан вручную): select=`uiPromptTextColor`, background=`uiColorBlack`,
    ///    fgText=`uiInputFgColor`, bgText=`uiPromptTextColor`;
    /// 2. `BaseClass::VidInit()` (backend.base_vid_init — CalcPosition/CalcSizes
    ///    + базовые цвета);
    /// 3. ширина сегмента: замер шрифтом для не-NULL имени при
    ///    `!bKeepToggleWidth`, иначе равная доля `m_scSize.w / m_iSwitches`;
    ///    затем сегменты пропорционально сумме ширин на всю ширину контрола,
    ///    встык от `m_scPos`;
    /// 4. подпись: `m_scTextPos = (m_scPos.x + m_scSize.w * 1.5, m_scPos.y)`,
    ///    размер — замером `szName` по ширине и `m_scChSize` по высоте.
    ///
    /// Guard: при `sum == 0` (пустые/нулевые замеры) C++ делил бы на ноль
    /// (fp -> int — UB); порт делит ширину поровну.
    pub fn vid_init<B: SwitchBackend>(&mut self, backend: &mut B) {
        self.select_color.set_default(UI_PROMPT_TEXT_COLOR);
        self.background_color.set_default(UI_COLOR_BLACK);
        self.fg_text_color.set_default(UI_INPUT_FG_COLOR);
        self.bg_text_color.set_default(UI_PROMPT_TEXT_COLOR);

        backend.base_vid_init(&mut self.base.base);

        let n = self.switches.len();
        let mut raw_sizes = vec![0i32; n];
        let mut sum: i32 = 0;
        for i in 0..n {
            raw_sizes[i] = if self.switches[i].is_some() && !self.b_keep_toggle_width {
                let font = self.base.base.font;
                let text = self.switches[i].as_deref().unwrap_or("");
                let ch = self.base.base.scaled_char_size;
                backend.text_wide_scaled(font, text, ch)
            } else {
                // (float)w / (float)n с усечением в int, как в C++ (cpp:95).
                (self.base.base.scaled_size.w as f32 / n as f32) as i32
            };
            sum += raw_sizes[i];
        }

        for i in 0..n {
            let frac = if sum != 0 {
                raw_sizes[i] as f32 / sum as f32
            } else {
                1.0 / n as f32
            };
            self.sizes[i].w = (self.base.base.scaled_size.w as f32 * frac) as i32;
            self.sizes[i].h = self.base.base.scaled_size.h;
            self.points[i] = self.base.base.scaled_pos;
            if i != 0 {
                let prev = self.points[i - 1];
                let prev_size = self.sizes[i - 1];
                self.points[i].x = prev.x + prev_size.w;
            }
        }

        self.text_pos = Point::new(
            (self.base.base.scaled_pos.x as f32 + self.base.base.scaled_size.w as f32 * 1.5) as i32,
            self.base.base.scaled_pos.y,
        );
        let font = self.base.base.font;
        let name = self.base.base.name.clone();
        let ch = self.base.base.scaled_char_size;
        self.text_size = Size::new(backend.text_wide_scaled(font, &name, ch), ch);
    }

    /// `void Draw() override` (Switch.cpp:200-262): подпись контрола
    /// (`szName` в `m_scTextPos`, `uiColorHelp`, FORCECOL), опциональная
    /// статус-строка справа при `QMF_NOTIFY`, сегменты (активный — заливка
    /// select-цветом и fg-текст; неактивный — фон/текст, под курсором и без
    /// GRAYED|INACTIVE — `colorFocus` + FORCECOL) и рамка `uiInputFgColor`.
    /// NULL-имя сегмента на границе backend'а — пустая строка.
    pub fn draw<B: SwitchBackend>(&self, backend: &mut B) {
        let font = self.base.base.font;
        let ch = self.base.base.scaled_char_size;
        let alignment = self.base.base.text_alignment;
        let flags = self.base.base.i_flags;

        let textflags: u32 = if flags & QMF_DROPSHADOW != 0 { ETF_SHADOW } else { 0 };

        let mut select_color = self.select_color.rgba;
        backend.draw_string(
            font,
            self.text_pos,
            self.text_size,
            &self.base.base.name.clone(),
            UI_COLOR_HELP,
            ch,
            alignment,
            textflags | ETF_FORCECOL,
        );

        if let Some(status) = &self.base.base.status_text {
            if flags & QMF_NOTIFY != 0 {
                let coord = Point::new(
                    (self.base.base.scaled_pos.x as f32 + 250.0 * backend.scale_x()) as i32,
                    self.base.base.scaled_pos.y + self.base.base.scaled_size.h / 2
                        - backend.console_character_height() / 2,
                );
                let (r, g, b) = unpack_rgb(UI_COLOR_HELP);
                backend.draw_set_text_color(r, g, b);
                backend.draw_console_string(coord, status);
            }
        }

        if flags & QMF_GRAYED != 0 {
            select_color = UI_COLOR_DK_GREY;
        }

        for i in 0..self.switches.len() {
            let mut pt = self.points[i];
            pt.x += (self.f_text_offset_x * backend.scale_x()) as i32;
            pt.y += (self.f_text_offset_y * backend.scale_y()) as i32;

            let text = self.switches[i].as_deref().unwrap_or("");
            if self.state == i as i32 {
                let tempflags = textflags | ETF_FORCECOL;
                backend.fill_rect(self.points[i], self.sizes[i], select_color);
                backend.draw_string(
                    font,
                    pt,
                    self.sizes[i],
                    text,
                    self.fg_text_color.rgba,
                    ch,
                    alignment,
                    tempflags,
                );
            } else {
                let mut bg_color = self.background_color.rgba;
                let text_color = self.bg_text_color.rgba;
                let mut tempflags = textflags;
                let hover = backend.cursor_in_rect(self.points[i], self.sizes[i]);
                if hover && flags & (QMF_GRAYED | QMF_INACTIVE) == 0 {
                    bg_color = self.base.base.color_focus.rgba;
                    tempflags |= ETF_FORCECOL;
                }
                backend.fill_rect(self.points[i], self.sizes[i], bg_color);
                backend.draw_string(font, pt, self.sizes[i], text, text_color, ch, alignment, tempflags);
            }
        }

        backend.draw_rectangle(
            self.base.base.scaled_pos,
            self.base.base.scaled_size,
            UI_INPUT_FG_COLOR,
        );
    }

    /// `void LinkCvar(const char *name) override` (Switch.h:38-41) ->
    /// `CMenuEditable::LinkCvar(name, CVAR_VALUE)` (Editable.cpp:31-41):
    /// имя + тип, `m_bForceUpdate = true`, `UpdateCvar()`, сброс флага.
    pub fn link_cvar<B: SwitchBackend>(&mut self, backend: &mut B, name: &str) {
        self.base.cvar_name = Some(name.to_string());
        self.base.cvar_type = CvarType::Value;
        self.base.force_update = true;
        self.update_cvar(backend);
        self.base.force_update = false;
    }

    /// `CMenuEditable::UpdateCvar()` (Editable.cpp:86-124) в ветке VALUE
    /// (без `onCvarGet`-колбэка — NEEDS): при force или изменении исходного
    /// значения — `SetOriginalValue`, затем `UpdateEditable()`.
    pub fn update_cvar<B: SwitchBackend>(&mut self, backend: &mut B) {
        let mut have_update = self.base.force_update;
        match self.base.cvar_type {
            CvarType::Value => {
                let name = self.base.cvar_name.clone().unwrap_or_default();
                let val = backend.get_cvar_float(&name);
                if self.base.force_update || self.base.original_value != val {
                    self.base.set_original_value(backend, val);
                    have_update = true;
                }
            }
            CvarType::String => {
                // Switch линкуется только как CVAR_VALUE (Switch.h:40);
                // строковая ветка базы здесь недостижима через публичный API.
            }
        }
        if have_update {
            self.update_editable(backend);
        }
    }

    /// `Reload()` базы (Editable.cpp:43-48): при заданном имени — `UpdateCvar()`.
    pub fn reload<B: SwitchBackend>(&mut self, backend: &mut B) {
        if self.base.cvar_name.is_some() {
            self.update_cvar(backend);
        }
    }

    /// `WriteCvar()` базы (Editable.cpp:141-152) в ветке VALUE.
    pub fn write_cvar<B: SwitchBackend>(&mut self, backend: &mut B) {
        let name = self.base.cvar_name.clone().unwrap_or_default();
        let v = self.base.value;
        backend.write_cvar_value(&name, v);
    }

    /// `ResetCvar()` базы (Editable.cpp:126-133) в ветке VALUE.
    pub fn reset_cvar<B: SwitchBackend>(&mut self, backend: &mut B) {
        let v = self.base.original_value;
        self.base.set_cvar_value(backend, v);
    }

    /// `DiscardChanges()` базы (Editable.cpp:135-139): `ResetCvar(); WriteCvar();`
    pub fn discard_changes<B: SwitchBackend>(&mut self, backend: &mut B) {
        self.reset_cvar(backend);
        self.write_cvar(backend);
    }

    /// `void UpdateEditable() override` (Switch.cpp:264-267):
    /// `m_iState = EngFuncs::GetCvarFloat(m_szCvarName)` — float в int с усечением.
    /// Без имени (NULL в C++) — пустая строка на границе backend'а.
    pub fn update_editable<B: SwitchBackend>(&mut self, backend: &mut B) {
        let name = self.base.cvar_name.clone().unwrap_or_default();
        self.state = backend.get_cvar_float(&name) as i32;
    }
}

/// C++-имя класса (для traceability при интеграции).
pub type CMenuSwitch = MenuSwitch;

#[cfg(test)]
mod tests {
    use super::*;

    /// Записывающий backend: события/звук/cvar — в `events`, отрисовка — в `draws`.
    /// Ширина текста: `len * char_size`; курсор — включительные границы (BaseMenu.cpp:149-156).
    #[derive(Default)]
    struct Rec {
        events: Vec<String>,
        draws: Vec<String>,
        cursor: Option<Point>,
        cvar: f32,
        cvar_reads: usize,
        writes: Vec<(String, f32)>,
    }

    impl Rec {
        fn new(cvar: f32) -> Self {
            Self {
                cvar,
                ..Default::default()
            }
        }
    }

    impl SwitchBackend for Rec {
        fn text_wide_scaled(&mut self, _font: i32, text: &str, char_size: i32) -> i32 {
            text.chars().count() as i32 * char_size
        }
        fn cursor_in_rect(&mut self, pos: Point, size: Size) -> bool {
            match self.cursor {
                Some(c) => {
                    c.x >= pos.x && c.x <= pos.x + size.w && c.y >= pos.y && c.y <= pos.y + size.h
                }
                None => false,
            }
        }
        fn get_cvar_float(&mut self, _name: &str) -> f32 {
            self.cvar_reads += 1;
            self.cvar
        }
        fn on_cvar_change(&mut self) {
            self.events.push("cvar_change".to_string());
        }
        fn write_cvar_value(&mut self, name: &str, value: f32) {
            self.writes.push((name.to_string(), value));
            self.events.push(format!("write_cvar({name},{value})"));
        }
        fn event(&mut self, ev: MenuEvent) {
            self.events.push(format!("event({ev:?})"));
        }
        fn play_local_sound(&mut self, sound: &str) {
            self.events.push(format!("sound({sound})"));
        }
        fn draw_string(
            &mut self,
            _font: i32,
            pos: Point,
            size: Size,
            text: &str,
            color: u32,
            _char_h: i32,
            _alignment: u32,
            flags: u32,
        ) {
            self.draws.push(format!(
                "string(text={text:?} pos={}x{} size={}x{} col={color:08x} flags={flags})",
                pos.x, pos.y, size.w, size.h
            ));
        }
        fn fill_rect(&mut self, pos: Point, size: Size, color: u32) {
            self.draws.push(format!(
                "fill(pos={}x{} size={}x{} col={color:08x})",
                pos.x, pos.y, size.w, size.h
            ));
        }
        fn draw_rectangle(&mut self, pos: Point, size: Size, color: u32) {
            self.draws.push(format!(
                "rect(pos={}x{} size={}x{} col={color:08x})",
                pos.x, pos.y, size.w, size.h
            ));
        }
        fn draw_set_text_color(&mut self, r: i32, g: i32, b: i32) {
            self.draws.push(format!("set_text_color({r},{g},{b})"));
        }
        fn draw_console_string(&mut self, pos: Point, text: &str) {
            self.draws.push(format!("console_string({text:?}@{},{})", pos.x, pos.y));
        }
    }

    fn switch_with(names: &[&str]) -> MenuSwitch {
        let mut w = MenuSwitch::new();
        for n in names {
            w.add_switch(n);
        }
        w
    }

    fn focused(names: &[&str]) -> MenuSwitch {
        let mut w = switch_with(names);
        w.base.base.i_flags |= QMF_HASMOUSEFOCUS;
        w
    }

    #[test]
    fn ctor_defaults_match_cpp() {
        let w = MenuSwitch::new();
        assert!(w.b_mouse_toggle);
        assert!(!w.b_keep_toggle_width);
        assert!(!w.b_change_on_pressed);
        assert_eq!(w.base.base.size, Size::new(220, 35));
        assert_eq!(w.base.base.font, QM_BOLDFONT + 1); // 4
        assert_eq!(w.base.base.char_size, UI_MED_CHAR_HEIGHT); // 26
        assert_eq!(w.f_text_offset_x, 0.0);
        assert_eq!(w.f_text_offset_y, 0.0);
        assert_eq!(w.base.base.text_alignment, QM_CENTER);
        assert_ne!(w.base.base.i_flags & QMF_DROPSHADOW, 0);
        assert_eq!(w.get_state(), 0);
        assert_eq!(w.switches_count(), 0);
        assert_eq!(w.base.base.name, "");
        assert_eq!(w.base.base.status_text, None);
        for c in [w.select_color, w.background_color, w.fg_text_color, w.bg_text_color] {
            assert_eq!(c.rgba, 0);
            assert!(!c.is_ok());
        }
        assert_eq!(MenuSwitch::default(), w);
    }

    #[test]
    fn add_switch_caps_at_ui_max_menuitems() {
        // В C++ переполнение — UB; порт молча игнорирует лишнее.
        let mut w = MenuSwitch::new();
        for i in 0..(UI_MAX_MENUITEMS + 10) {
            w.add_switch(&format!("s{i}"));
        }
        assert_eq!(w.switches_count(), UI_MAX_MENUITEMS);
        assert_eq!(w.switch_name(0), Some("s0"));
        assert_eq!(w.switch_name(UI_MAX_MENUITEMS - 1), Some("s63"));
        assert_eq!(w.switch_name(UI_MAX_MENUITEMS), None);
    }

    #[test]
    fn vid_init_proportional_segments_and_label() {
        // Ширина Rec: len * char_size(26). "On"=52, "Off"=78, sum=130 -> 0.4/0.6 от 220.
        let mut w = switch_with(&["On", "Off"]);
        w.base.base.set_coord(10, 20);
        let mut rec = Rec::default();
        w.vid_init(&mut rec);

        assert_eq!(w.switch_size(0), Some(Size::new(88, 35)));
        assert_eq!(w.switch_size(1), Some(Size::new(132, 35)));
        assert_eq!(w.switch_point(0), Some(Point::new(10, 20)));
        assert_eq!(w.switch_point(1), Some(Point::new(98, 20)));
        // Подпись: x = 10 + (int)(220 * 1.5) = 340, y = 10..20; szName "" -> w=0, h=26.
        assert_eq!(w.text_pos(), Point::new(340, 20));
        assert_eq!(w.text_size(), Size::new(0, 26));
        // SetDefault из палитры:
        assert_eq!(w.select_color.rgba, UI_PROMPT_TEXT_COLOR);
        assert_eq!(w.background_color.rgba, UI_COLOR_BLACK);
        assert_eq!(w.fg_text_color.rgba, UI_INPUT_FG_COLOR);
        assert_eq!(w.bg_text_color.rgba, UI_PROMPT_TEXT_COLOR);
        assert!(w.select_color.is_ok());
    }

    #[test]
    fn vid_init_keep_width_and_null_name_give_equal_shares() {
        let mut w = switch_with(&["LongNameHere", "X"]);
        w.b_keep_toggle_width = true;
        let mut rec = Rec::default();
        w.vid_init(&mut rec);
        assert_eq!(w.switch_size(0), Some(Size::new(110, 35)));
        assert_eq!(w.switch_size(1), Some(Size::new(110, 35)));

        // NULL-имя: доля = 220/2 = 110 напрямую, "AA" = 52; sum=162.
        let mut w2 = MenuSwitch::new();
        w2.add_switch("AA");
        w2.add_switch_opt(None);
        let mut rec2 = Rec::default();
        w2.vid_init(&mut rec2);
        assert_eq!(w2.switch_name(1), None);
        assert_eq!(w2.switch_size(0).unwrap().w, (220.0f32 * (52.0 / 162.0)) as i32);
        assert_eq!(w2.switch_size(1).unwrap().w, (220.0f32 * (110.0 / 162.0)) as i32);
    }

    #[test]
    fn vid_init_respects_preset_colors_and_zero_switches_do_not_panic() {
        let mut w = MenuSwitch::new();
        w.select_color.set(0x12345678);
        let mut rec = Rec::default();
        w.vid_init(&mut rec); // 0 свитчей: циклы пустые, sum==0 недостижим
        assert_eq!(w.select_color.rgba, 0x12345678); // SetDefault не перезатёр
        assert_eq!(w.background_color.rgba, UI_COLOR_BLACK);
        assert_eq!(w.switches_count(), 0);
    }

    #[test]
    fn mouse_toggle_cycles_and_wraps() {
        let mut w = switch_with(&["A", "B", "C"]);
        let mut rec = Rec::default();
        for expected in [1, 2, 0, 1] {
            let got = w.is_new_state_by_mouse_click(&mut rec);
            assert_eq!(got, expected);
            w.state = got;
        }
        // state за диапазоном: 5 + 1 >= 3 -> 0
        w.state = 5;
        assert_eq!(w.is_new_state_by_mouse_click(&mut rec), 0);
        // 0 свитчей: 0+1 >= 0 -> 0
        let empty = MenuSwitch::new();
        assert_eq!(empty.is_new_state_by_mouse_click(&mut rec), 0);
    }

    #[test]
    fn segmented_click_picks_segment_last_match_wins_on_border() {
        let mut w = switch_with(&["On", "Off"]);
        w.b_mouse_toggle = false;
        w.base.base.set_coord(10, 20);
        let mut rec = Rec::default();
        w.vid_init(&mut rec);
        // сегменты: [10..98], [98..230] (границы включительно)
        rec.cursor = Some(Point::new(150, 30));
        assert_eq!(w.is_new_state_by_mouse_click(&mut rec), 1);
        rec.cursor = Some(Point::new(50, 30));
        assert_eq!(w.is_new_state_by_mouse_click(&mut rec), 0); // state == 0 уже
        w.state = 1;
        assert_eq!(w.is_new_state_by_mouse_click(&mut rec), 0);
        // ровно на стыке x=98 попадают оба сегмента -> второй перезаписывает (нет break)
        w.state = 0;
        rec.cursor = Some(Point::new(98, 30));
        assert_eq!(w.is_new_state_by_mouse_click(&mut rec), 1);
        // вне всех прямоугольников — состояние как есть
        w.state = 1;
        rec.cursor = Some(Point::new(500, 500));
        assert_eq!(w.is_new_state_by_mouse_click(&mut rec), 1);
    }

    #[test]
    fn key_up_mouse_changes_on_release_by_default() {
        let mut w = focused(&["Off", "On"]);
        let mut rec = Rec::new(0.0);
        assert!(w.key_up(&mut rec, K_MOUSE1));
        assert_eq!(w.get_state(), 1);
        // cpp:148-154: Released -> SetCvarValue(on_cvar_change) -> Changed -> звук
        assert_eq!(
            rec.events,
            [
                "event(Released)",
                "cvar_change",
                "event(Changed)",
                "sound(media/launch_glow1.wav)"
            ]
        );
        assert_eq!(w.base.value, 1.0);
        assert!(!w.base.base.pressed);
        assert!(rec.writes.is_empty()); // bUpdateImmediately=false: в движок не пишет
    }

    #[test]
    fn key_up_mouse_without_focus_is_ignored() {
        let mut w = switch_with(&["Off", "On"]); // без HASMOUSEFOCUS
        let mut rec = Rec::default();
        assert!(!w.key_up(&mut rec, K_MOUSE1));
        assert_eq!(w.get_state(), 0);
        assert!(rec.events.is_empty());
    }

    #[test]
    fn key_down_mouse_never_fires_quirk() {
        // Исходный баг cpp:169-175: в KeyDown мышиной ветке sound не ставится.
        for change_on_pressed in [false, true] {
            let mut w = focused(&["Off", "On"]);
            w.b_change_on_pressed = change_on_pressed;
            let mut rec = Rec::default();
            assert!(!w.key_down(&mut rec, K_MOUSE1), "change_on_pressed={change_on_pressed}");
            assert_eq!(w.get_state(), 0);
            assert!(rec.events.is_empty());
            assert!(!w.base.base.pressed);
        }
    }

    #[test]
    fn key_up_mouse_with_change_on_pressed_releases_without_change() {
        // cpp:149: haveNewState && !bChangeOnPressed — при true отпускание
        // даёт только QM_RELEASED (и true), смену должен был дать KeyDown,
        // но там sound==NULL (см. предыдущий тест).
        let mut w = focused(&["Off", "On"]);
        w.b_change_on_pressed = true;
        let mut rec = Rec::default();
        assert!(w.key_up(&mut rec, K_MOUSE1));
        assert_eq!(w.get_state(), 0);
        assert_eq!(rec.events, ["event(Released)"]);
    }

    #[test]
    fn keyboard_enter_space_emit_events_but_never_change_state() {
        let mut w = switch_with(&["Off", "On"]);
        let mut rec = Rec::default();
        assert!(w.key_down(&mut rec, K_ENTER));
        assert!(w.base.base.is_pressed());
        assert!(w.key_up(&mut rec, K_KP_ENTER));
        assert!(!w.base.base.is_pressed());
        assert!(w.key_down(&mut rec, K_SPACE));
        assert!(w.key_up(&mut rec, K_AUX1));
        assert_eq!(w.get_state(), 0);
        assert_eq!(
            rec.events,
            ["event(Pressed)", "event(Released)", "event(Pressed)", "event(Released)"]
        );
        // MOUSEONLY глушит клавиши полностью:
        w.base.base.i_flags |= QMF_MOUSEONLY;
        rec.events.clear();
        assert!(!w.key_down(&mut rec, K_ENTER));
        assert!(!w.key_up(&mut rec, K_SPACE));
        assert!(rec.events.is_empty());
        // прочие клавиши игнорятся:
        assert!(!w.key_down(&mut rec, 999));
    }

    #[test]
    fn segmented_click_on_current_segment_returns_false_on_key_up() {
        // cpp:132-134: haveNewState=false -> sound==NULL -> нет даже Released.
        let mut w = focused(&["On", "Off"]);
        w.b_mouse_toggle = false;
        w.base.base.set_coord(0, 0);
        let mut rec = Rec::default();
        w.vid_init(&mut rec);
        rec.cursor = Some(Point::new(10, 5)); // внутри текущего сегмента 0
        assert!(!w.key_up(&mut rec, K_MOUSE1));
        assert_eq!(w.get_state(), 0);
        assert!(rec.events.is_empty());
        // клик по сегменту 1 меняет состояние на отпускании:
        rec.cursor = Some(Point::new(200, 5));
        assert!(w.key_up(&mut rec, K_MOUSE1));
        assert_eq!(w.get_state(), 1);
    }

    #[test]
    fn update_editable_truncates_cvar_float_to_int() {
        let mut w = switch_with(&["A", "B", "C"]);
        w.base.cvar_name = Some("test_cvar".to_string());
        let mut rec = Rec::new(2.7);
        w.update_editable(&mut rec);
        assert_eq!(w.get_state(), 2);
        rec.cvar = -1.9;
        w.update_editable(&mut rec);
        assert_eq!(w.get_state(), -1); // усечение к нулю, как (int) в C++
    }

    #[test]
    fn link_cvar_value_sets_original_value_and_state() {
        let mut w = switch_with(&["A", "B"]);
        let mut rec = Rec::new(1.0);
        w.link_cvar(&mut rec, "my_cvar");
        assert_eq!(w.base.cvar_name(), Some("my_cvar"));
        assert_eq!(w.base.cvar_type, CvarType::Value);
        assert!(!w.base.force_update);
        assert_eq!(w.base.original_value, 1.0);
        assert_eq!(w.base.value, 1.0);
        assert_eq!(w.get_state(), 1);
        // SetOriginalValue -> SetCvarValue -> onCvarChange (1 раз)
        assert_eq!(rec.events, ["cvar_change"]);
        // GetCvarFloat читается дважды: UpdateCvar + UpdateEditable (cpp:266)
        assert_eq!(rec.cvar_reads, 2);
        // повторный update_cvar без изменения cvar — без UpdateEditable
        rec.cvar_reads = 0;
        w.update_cvar(&mut rec);
        assert_eq!(rec.cvar_reads, 1);
        assert_eq!(rec.events.len(), 1);
        assert_eq!(w.get_state(), 1);
    }

    #[test]
    fn set_cvar_immediately_writes_to_engine_backend() {
        let mut w = focused(&["Off", "On"]);
        w.base.b_update_immediately = true;
        w.base.cvar_name = Some("flag".to_string());
        let mut rec = Rec::default();
        assert!(w.key_up(&mut rec, K_MOUSE1));
        assert_eq!(rec.writes, [("flag".to_string(), 1.0)]);
        // порядок Editable.cpp:54-55: onCvarChange, затем WriteCvar
        assert_eq!(
            rec.events,
            [
                "event(Released)",
                "cvar_change",
                "write_cvar(flag,1)",
                "event(Changed)",
                "sound(media/launch_glow1.wav)"
            ]
        );
    }

    #[test]
    fn silent_flag_suppresses_sound_but_not_change_or_return() {
        let mut w = focused(&["Off", "On"]);
        w.base.base.i_flags |= QMF_SILENT;
        let mut rec = Rec::default();
        assert!(w.key_up(&mut rec, K_MOUSE1)); // sound!=NULL в C++ -> true
        assert_eq!(w.get_state(), 1);
        assert_eq!(rec.events, ["event(Released)", "cvar_change", "event(Changed)"]);
    }

    #[test]
    fn draw_selected_unselected_hover_grayed_and_status() {
        let mut w = switch_with(&["On", "Off"]);
        w.base.base.set_coord(10, 20);
        w.base.base.set_name_and_status("Mode", Some("hint"));
        w.base.base.i_flags |= QMF_NOTIFY;
        let mut rec = Rec::default();
        w.vid_init(&mut rec);
        rec.draws.clear();
        rec.cursor = Some(Point::new(150, 30)); // hover на сегменте 1

        w.draw(&mut rec);
        // Подпись "Mode" в text_pos (10+330=340), uiColorHelp, FORCECOL|SHADOW (DROPSHADOW из ctor)
        assert!(rec.draws.iter().any(|d| d.contains("text=\"Mode\" pos=340x20")), "{:?}", rec.draws);
        // Статус: x=10+250*1.0=260, y=20+35/2-18/2=28; цвет — UnpackRGB(uiColorHelp)
        let (r, g, b) = unpack_rgb(UI_COLOR_HELP);
        assert!(rec.draws.iter().any(|d| d == &format!("set_text_color({r},{g},{b})")));
        assert!(rec.draws.iter().any(|d| d.contains("console_string(\"hint\"@260,28)")), "{:?}", rec.draws);
        // Активный сегмент 0: заливка select (prompt text), текст fg
        assert!(rec.draws.iter().any(|d| d.contains(&format!("fill(pos=10x20 size=88x35 col={UI_PROMPT_TEXT_COLOR:08x})"))), "{:?}", rec.draws);
        assert!(rec.draws.iter().any(|d| d.contains(&format!("text=\"On\" pos=10x20 size=88x35 col={UI_INPUT_FG_COLOR:08x}"))), "{:?}", rec.draws);
        // Неактивный сегмент 1 под курсором: фон colorFocus (prompt focus из базы), FORCECOL
        assert!(rec.draws.iter().any(|d| d.contains(&format!("fill(pos=98x20 size=132x35 col={UI_PROMPT_FOCUS_COLOR:08x})"))), "{:?}", rec.draws);
        // Рамка контрола — uiInputFgColor
        assert!(rec.draws.iter().any(|d| d.contains(&format!("rect(pos=10x20 size=220x35 col={UI_INPUT_FG_COLOR:08x})"))));

        // Grayed: активный сегмент красится в uiColorDkGrey, hover-подсветка отключена
        w.base.base.i_flags |= QMF_GRAYED;
        rec.draws.clear();
        w.draw(&mut rec);
        assert!(rec.draws.iter().any(|d| d.contains(&format!("fill(pos=10x20 size=88x35 col={UI_COLOR_DK_GREY:08x})"))));
        assert!(rec.draws.iter().any(|d| d.contains(&format!("fill(pos=98x20 size=132x35 col={UI_COLOR_BLACK:08x})"))), "{:?}", rec.draws);
    }

    #[test]
    fn draw_status_only_with_notify_and_text_offsets_apply_to_text_not_fill() {
        let mut w = switch_with(&["On", "Off"]);
        w.base.base.set_coord(0, 0);
        w.base.base.set_name_and_status("L", Some("s")); // без QMF_NOTIFY
        let mut rec = Rec::default();
        w.vid_init(&mut rec);
        rec.draws.clear();
        w.f_text_offset_x = 5.0;
        w.f_text_offset_y = 3.0;
        w.draw(&mut rec);
        assert!(!rec.draws.iter().any(|d| d.contains("console_string")), "{:?}", rec.draws);
        // Текст сегмента сдвинут на (5,3), заливка — по исходной точке сегмента
        assert!(rec.draws.iter().any(|d| d.contains("text=\"On\" pos=5x3")), "{:?}", rec.draws);
        assert!(rec.draws.iter().any(|d| d.starts_with("fill(pos=0x0")), "{:?}", rec.draws);
    }

    #[test]
    fn discard_changes_resets_and_writes() {
        let mut w = switch_with(&["A", "B"]);
        let mut rec = Rec::new(1.0);
        w.link_cvar(&mut rec, "c");
        rec.cvar = 0.0;
        w.base.set_cvar_value(&mut rec, 0.0); // «изменили» значение локально
        assert_eq!(w.base.value, 0.0);
        rec.events.clear();
        rec.writes.clear();
        w.discard_changes(&mut rec);
        assert_eq!(w.base.value, 1.0); // ResetCvar -> original
        assert_eq!(rec.writes, [("c".to_string(), 1.0)]); // WriteCvar
    }

    #[test]
    fn noop_backend_is_safe_default() {
        let mut w = switch_with(&["On", "Off"]);
        let mut noop = NoopSwitchBackend::default();
        w.vid_init(&mut noop);
        // noop ширина текста 0 -> guard sum==0 -> равные доли
        assert_eq!(w.switch_size(0), Some(Size::new(110, 35)));
        w.base.base.i_flags |= QMF_HASMOUSEFOCUS;
        assert!(w.key_up(&mut noop, K_MOUSE1)); // toggle 0->1, звук/ивент — no-op
        assert_eq!(w.get_state(), 1);
        w.draw(&mut noop); // ничего не рисует, не паникует
        w.update_editable(&mut noop); // cvar 0.0
        assert_eq!(w.get_state(), 0);
    }

    #[test]
    fn constants_match_c_headers() {
        assert_eq!(K_ENTER, 13);
        assert_eq!(K_SPACE, 32);
        assert_eq!(K_KP_ENTER, 169);
        assert_eq!(K_AUX1, 207);
        assert_eq!(K_MOUSE1, 241);
        assert_eq!(QMF_GRAYED, 1 << 1);
        assert_eq!(QMF_DROPSHADOW, 1 << 4);
        assert_eq!(QMF_HASMOUSEFOCUS, 1 << 6);
        assert_eq!(QMF_MOUSEONLY, 1 << 7);
        assert_eq!(QMF_NOTIFY, 1 << 9);
        assert_eq!(ETF_FORCECOL, 1);
        assert_eq!(ETF_SHADOW, 2);
        assert_eq!(QM_CENTER, 0);
        assert_eq!(MenuEvent::Released as i32, 3);
        assert_eq!(MenuEvent::Changed as i32, 4);
        assert_eq!(MenuEvent::Pressed as i32, 5);
        assert_eq!(CvarType::String as i32, 0);
        assert_eq!(CvarType::Value as i32, 1);
        assert_eq!(unpack_rgb(0xFF7F7F7F), (127, 127, 127));
    }
}
