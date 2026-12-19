//! Порт `xash3d/mainui/menus/Gamepad.cpp` (296 строк) — меню настроек
//! геймпада (`CMenuGamePad`, WON-style `CMenuFramework`): слайдеры
//! чувствительности Side/Forward/Pitch/Yaw + чекбоксы инвертов, спин-
//! контролы привязки 6 осей к буквам `joy_axis_binding`.
//!
//! Реальная логика оригинала (вся, без stub-ов в самом файле):
//! - `GetConfig`: читает cvar-ы `joy_side/joy_forward/joy_pitch/joy_yaw`
//!   (модуль — в слайдер, знак `< 0.0` — в инверт) и `joy_axis_binding`
//!   (`Q_strncpy` в `char binding[7]`, т.е. первые 6 байт + `\0`-паддинг;
//!   `s/f/p/y/r/l` -> оси, всё прочее, включая `\0`, -> `JOY_AXIS_NULL`);
//! - `SaveAndPopMenu`: значения слайдеров, умноженные на `-1` при
//!   включённом инверте, обратно в cvar-ы; оси — обратно в буквы
//!   (`(int)GetCurrentValue()`: 0..5 -> `s f p y r l`, иначе `'0'`);
//!   затем базовый `SaveAndPopMenu` (`trysaveconfig` + Hide);
//! - `_Init`: баннер `gfx/shell/head_gamepad`, лейбл «Axis binding map»
//!   (центр, inactive|dropshadow, `uiColorHelp`), статик-модель
//!   `axisNames[7]`, Setup слайдеров `side/forward (0,1,0.1)`,
//!   `pitch/yaw (0,200,0.1)`, порядок `AddItem`/`AddButton` как в C++;
//! - `_VidInit`: раскладка координат по формулам оригинала
//!   (`sliderAlign = invSide.size.h - side.size.h` и т.д.) и `GetConfig`
//!   в конце;
//! - `UI_GamePad_Precache` (`PIC_Load` баннера), `UI_GamePad_Menu`
//!   (`Show`) и `ADD_MENU(menu_gamepad, ...)`.
//!
//! Движковые/базовые зависимости вынесены в локальный трейт
//! [`EngineFuncs`] (+ [`Localizer`] для `L()`) и минимальные типы
//! контролов с пометкой `dedup`: при сборке всего mainui они схлопнутся
//! с настоящими `CMenuSlider/CMenuCheckBox/CMenuSpinControl/
//! CMenuAction/CMenuFramework/EngFuncs`. Наследование C++ заменено
//! композицией: [`MenuGamePad`] владеет контролами напрямую, «список
//! items» — `Vec`[`MenuItemKind`], кнопки — `Vec`[`RecordedButton`].
//! Глобальный `static uiGamePad` заменён обычным экземпляром, который
//! потребитель держит сам; регистрация меню — константа [`MENU_GAMEPAD`]
//! вместо статической `CMenuEntry` из `ADD_MENU`.

use std::collections::HashMap;

// ---------------------------------------------------------------------
// Константы оригинала
// ---------------------------------------------------------------------

/// `ART_BANNER` (cpp 30).
pub const ART_BANNER: &str = "gfx/shell/head_gamepad";
/// Имя команды `ADD_MENU(menu_gamepad, ...)` (cpp 296) — строкой как в макросе.
pub const MENU_GAMEPAD_NAME: &str = "menu_gamepad";
/// Имя ctor базового фреймворка: `CMenuFramework("CMenuGamePad")` (cpp 57).
pub const GAMEPAD_FRAMEWORK_NAME: &str = "CMenuGamePad";

/// Cvar-ы оригинала (cpp 84-89, 177-181).
pub const CVAR_JOY_SIDE: &str = "joy_side";
pub const CVAR_JOY_FORWARD: &str = "joy_forward";
pub const CVAR_JOY_PITCH: &str = "joy_pitch";
pub const CVAR_JOY_YAW: &str = "joy_yaw";
pub const CVAR_JOY_AXIS_BINDING: &str = "joy_axis_binding";

/// Число биндящихся осей: `axisBind[6]`, цикл на 6 в обоих направлениях.
pub const AXIS_BIND_COUNT: usize = 6;
/// Размер `char binding[7]` (6 букв + `\0`).
pub const BINDING_BUF_SIZE: usize = 7;
/// Буква «не привязано» при сохранении (cpp 173, `default: binding[i]='0'`).
pub const UNBOUND_BINDING_CHAR: u8 = b'0';
/// Команда базового `CMenuBaseWindow::SaveAndPopMenu` (BaseWindow.cpp 82).
pub const TRYSAVECONFIG_CMD: &str = "trysaveconfig\n";

/// `CS_SIZE` из движка (common.h/Utils.h) — dedup. Размер `m_szDisplay`.
pub const CS_SIZE: usize = 64;

/// Флаги `QMF_*` (Primitive.h:54-69) — dedup, нужны только эти два.
pub const QMF_INACTIVE: u32 = 1 << 2;
pub const QMF_DROPSHADOW: u32 = 1 << 4;
/// `uiColorHelp = 0xFF7F7F7F` (BaseMenu.cpp:68) — dedup-дефолт снапшота.
pub const UI_COLOR_HELP_DEFAULT: u32 = 0xFF7F7F7F;

/// dedup: `BIT`-константы выравнивания из `enum ETextAlignment`
/// (Primitive.h:73-85). В этом файле используется только `QM_CENTER = 0`;
/// `QM_TOPLEFT` — дефолт ctor `CMenuBaseItem` (BaseItem.cpp 32).
pub const QM_CENTER: u32 = 0;
pub const QM_TOP: u32 = 1 << 0;
pub const QM_LEFT: u32 = 1 << 2;
pub const QM_TOPLEFT: u32 = QM_TOP | QM_LEFT;
/// Фокус-анимации (Primitive.h:87-92) — dedup.
pub const QM_NOFOCUSANIMATION: u32 = 0;
pub const QM_HIGHLIGHTIFFOCUS: u32 = 1;
/// `QM_DRAWADDITIVE` (Primitive.h:106) — dedup (ctor баннера).
pub const QM_DRAWADDITIVE: u32 = 3;
/// Высоты шрифтов `UI_MED_CHAR_HEIGHT/UI_SMALL_CHAR_HEIGHT/UI_BIG_CHAR_HEIGHT`
/// (FontRenderer.h:20-29) для `SetCharSize` — dedup.
pub const UI_MED_CHAR_HEIGHT: i32 = 26;
pub const UI_SMALL_CHAR_HEIGHT: i32 = 20;
pub const UI_BIG_CHAR_HEIGHT: i32 = 40;
/// Баннер: `UI_BANNER_POSX/POSY/WIDTH/HEIGHT` (Bitmap.h:59-62) — dedup.
pub const UI_BANNER_POSX: i32 = 72;
pub const UI_BANNER_POSY: i32 = 72;
pub const UI_BANNER_WIDTH: i32 = 736;
pub const UI_BANNER_HEIGHT: i32 = 128;

// ---------------------------------------------------------------------
// enum engineAxis_t (cpp 32-41) — dedup (канон: W3-B027 joyinput.c)
// ---------------------------------------------------------------------

/// Внутренняя ось движка. Значения — как в C++ `enum engineAxis_t`.
/// dedup: та же ось уже есть в B027 (`EngineAxis`, `#[repr(u8)]`) —
/// при слиянии оставить одну каноническую.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum EngineAxis {
    Side = 0,  // JOY_AXIS_SIDE
    Fwd = 1,   // JOY_AXIS_FWD
    Pitch = 2, // JOY_AXIS_PITCH
    Yaw = 3,   // JOY_AXIS_YAW
    Rt = 4,    // JOY_AXIS_RT
    Lt = 5,    // JOY_AXIS_LT
    #[default]
    Null = 6, // JOY_AXIS_NULL
}

pub const JOY_AXIS_SIDE: EngineAxis = EngineAxis::Side;
pub const JOY_AXIS_FWD: EngineAxis = EngineAxis::Fwd;
pub const JOY_AXIS_PITCH: EngineAxis = EngineAxis::Pitch;
pub const JOY_AXIS_YAW: EngineAxis = EngineAxis::Yaw;
pub const JOY_AXIS_RT: EngineAxis = EngineAxis::Rt;
pub const JOY_AXIS_LT: EngineAxis = EngineAxis::Lt;
pub const JOY_AXIS_NULL: EngineAxis = EngineAxis::Null;

impl EngineAxis {
    /// Все настоящие оси (без Null) в порядке enum.
    pub const ALL: [EngineAxis; AXIS_BIND_COUNT] = [
        EngineAxis::Side,
        EngineAxis::Fwd,
        EngineAxis::Pitch,
        EngineAxis::Yaw,
        EngineAxis::Rt,
        EngineAxis::Lt,
    ];
    /// Индекс в `axisNames[]` (для Null = 6).
    pub fn index(self) -> usize {
        self as usize
    }
    pub fn from_index(i: usize) -> Option<EngineAxis> {
        Some(match i {
            0 => EngineAxis::Side,
            1 => EngineAxis::Fwd,
            2 => EngineAxis::Pitch,
            3 => EngineAxis::Yaw,
            4 => EngineAxis::Rt,
            5 => EngineAxis::Lt,
            6 => EngineAxis::Null,
            _ => return None,
        })
    }
    /// Имя из `axisNames[]` (cpp 43-52).
    pub fn name(self) -> &'static str {
        AXIS_NAMES[self.index()]
    }
    /// Буква в `joy_axis_binding` при сохранении (cpp 167-172);
    /// для Null и любого «нет такой оси» — `'0'` (cpp 173).
    pub fn binding_char(self) -> u8 {
        match self {
            EngineAxis::Side => b's',
            EngineAxis::Fwd => b'f',
            EngineAxis::Pitch => b'p',
            EngineAxis::Yaw => b'y',
            EngineAxis::Rt => b'r',
            EngineAxis::Lt => b'l',
            EngineAxis::Null => UNBOUND_BINDING_CHAR,
        }
    }
}

/// `static const char *axisNames[7]` (cpp 43-52) — дословно, включая
/// последний `"NOT BOUND"` для `JOY_AXIS_NULL`.
pub const AXIS_NAMES: [&str; 7] = [
    "Side Movement",
    "Forward Movement",
    "Camera Vertical Turn",
    "Camera Horizontal Turn",
    "Right Trigger",
    "Left Trigger",
    "NOT BOUND",
];

/// Буква `joy_axis_binding` -> ось (switch в `GetConfig`, cpp 106-133).
/// Всё прочее (в т.ч. `b'\0'` от короткой строки и `'0'`) -> Null.
pub fn axis_from_binding_char(c: u8) -> EngineAxis {
    match c {
        b's' => EngineAxis::Side,
        b'f' => EngineAxis::Fwd,
        b'p' => EngineAxis::Pitch,
        b'y' => EngineAxis::Yaw,
        b'r' => EngineAxis::Rt,
        b'l' => EngineAxis::Lt,
        _ => EngineAxis::Null,
    }
}

/// Сырое float-значение спин-контрола -> буква привязки: как
/// `switch ((int)GetCurrentValue())` (cpp 165-175), т.е. усечение к нулю
/// и Num0..5 -> `s f p y r l`, всё остальное -> `'0'`.
/// Отклонение ради безопасности: NaN в C++ — UB каста (на x86 даёт
/// INT_MIN -> default `'0'`); здесь NaN явно даёт `'0'` вместо
/// Rust-семантики `NaN as i32 == 0` (дала бы `'s'`).
pub fn binding_char_for_axis_value(value: f32) -> u8 {
    if value.is_nan() {
        return UNBOUND_BINDING_CHAR;
    }
    match value as i32 {
        0 => b's',
        1 => b'f',
        2 => b'p',
        3 => b'y',
        4 => b'r',
        5 => b'l',
        _ => UNBOUND_BINDING_CHAR,
    }
}

/// `Q_strncpy(binding, src, 7)` в `char binding[7] = {0}` (cpp 82-84):
/// первые до 6 байт источника, остальное — нули. Байтовая операция,
/// как в C (многобайтные символы режутся по байтам).
pub fn q_strncpy_binding(src: &str) -> [u8; BINDING_BUF_SIZE] {
    let mut binding = [0u8; BINDING_BUF_SIZE];
    let n = src.as_bytes().len().min(AXIS_BIND_COUNT);
    binding[..n].copy_from_slice(&src.as_bytes()[..n]);
    binding
}

/// Парсинг `joy_axis_binding` в 6 осей (`GetConfig`-цикл cpp 102-134
/// без побочных эффектов на контролы). Короткая строка дополняется Null.
pub fn parse_binding_to_axes(src: &str) -> [EngineAxis; AXIS_BIND_COUNT] {
    let binding = q_strncpy_binding(src);
    let mut axes = [EngineAxis::Null; AXIS_BIND_COUNT];
    for (i, axis) in axes.iter_mut().enumerate() {
        *axis = axis_from_binding_char(binding[i]);
    }
    axes
}

/// Обратная сборка строки привязки при сохранении (cpp 163-175):
/// 6 букв из значений спин-контролов, `binding[6] == 0` в C — здесь
/// просто строка из 6 ASCII-байт.
pub fn axis_binding_string(values: [f32; AXIS_BIND_COUNT]) -> String {
    let mut out = String::with_capacity(AXIS_BIND_COUNT);
    for v in values {
        out.push(binding_char_for_axis_value(v) as char);
    }
    out
}

/// Знак чувствительности при сохранении: `if (inv) v *= -1` (cpp 148-161).
/// Буквально умножение — `-0.0` при инверте нуля сохраняется, как в C++.
pub fn signed_sensitivity(value: f32, invert: bool) -> f32 {
    let mut v = value;
    if invert {
        v *= -1.0;
    }
    v
}

// ---------------------------------------------------------------------
// Трейты движковых зависимостей (dedup)
// ---------------------------------------------------------------------

/// dedup: подмножество `EngFuncs` (enginecallback_menu.h), нужное этому
/// файлу: чтение/запись cvar-ов, загрузка картинки, `ClientCmd` базового
/// `SaveAndPopMenu`. В C++ `GetCvarString` возвращает `const char*`;
/// здесь — владеемая `String` (снимок C-строки на вызов).
pub trait EngineFuncs {
    fn get_cvar_string(&self, name: &str) -> String;
    fn get_cvar_float(&self, name: &str) -> f32;
    fn cvar_set_value(&mut self, name: &str, value: f32);
    fn cvar_set_string(&mut self, name: &str, value: &str);
    /// `EngFuncs::PIC_Load(path)` (`UI_GamePad_Precache`).
    fn pic_load(&mut self, path: &str);
    /// `EngFuncs::ClientCmd(force, cmd)` — нужен только базовому
    /// `SaveAndPopMenu` (`FALSE, "trysaveconfig\n"`, BaseWindow.cpp 82).
    fn client_cmd(&mut self, force: bool, cmd: &str);
}

/// dedup: `L()` (MenuStrings.cpp:488) — локализация строки меню.
/// Настоящая реализация ищет в словаре (со срезом ведущего `'#'`);
/// потребитель/интеграция подаёт свой вариант.
pub trait Localizer {
    fn l(&self, text: &str) -> String;
}

/// Заглушечная локализация: возвращает строку как есть.
#[derive(Clone, Copy, Debug, Default)]
pub struct IdentityLocalizer;
impl Localizer for IdentityLocalizer {
    fn l(&self, text: &str) -> String {
        text.to_owned()
    }
}

/// Запись одного `CvarSetValue`/`CvarSetString` — для записывающего движка.
#[derive(Clone, Debug, PartialEq)]
pub enum CvarSet {
    Value(String, f32),
    Str(String, String),
}

/// Простейший записывающий [`EngineFuncs`]: cvar-ы в HashMap, все
/// записи/загрузки/команды — в журналы для проверки. Реальный движок
/// при интеграции заменит его (см. NEEDS).
#[derive(Clone, Debug, Default)]
pub struct RecordingEngineFuncs {
    pub floats: HashMap<String, f32>,
    pub strings: HashMap<String, String>,
    pub sets: Vec<CvarSet>,
    pub pics_loaded: Vec<String>,
    pub cmds: Vec<(bool, String)>,
}
impl RecordingEngineFuncs {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn with_float(mut self, name: &str, value: f32) -> Self {
        self.floats.insert(name.to_owned(), value);
        self
    }
    pub fn with_string(mut self, name: &str, value: &str) -> Self {
        self.strings.insert(name.to_owned(), value.to_owned());
        self
    }
}
impl EngineFuncs for RecordingEngineFuncs {
    fn get_cvar_string(&self, name: &str) -> String {
        self.strings.get(name).cloned().unwrap_or_default()
    }
    fn get_cvar_float(&self, name: &str) -> f32 {
        self.floats.get(name).copied().unwrap_or(0.0)
    }
    fn cvar_set_value(&mut self, name: &str, value: f32) {
        self.floats.insert(name.to_owned(), value);
        self.sets.push(CvarSet::Value(name.to_owned(), value));
    }
    fn cvar_set_string(&mut self, name: &str, value: &str) {
        self.strings.insert(name.to_owned(), value.to_owned());
        self.sets.push(CvarSet::Str(name.to_owned(), value.to_owned()));
    }
    fn pic_load(&mut self, path: &str) {
        self.pics_loaded.push(path.to_owned());
    }
    fn client_cmd(&mut self, force: bool, cmd: &str) {
        self.cmds.push((force, cmd.to_owned()));
    }
}

// ---------------------------------------------------------------------
// Минимальные типы контролов (dedup). Поля/ctor-дефолты — из
// BaseItem.cpp / Slider.cpp / CheckBox.cpp / SpinControl.cpp /
// Action.cpp / Bitmap.h; Draw/Key/VidInit самих контролов не
// портируются (это их файлы) — только состояние, нужное Gamepad.cpp.
// ---------------------------------------------------------------------

pub use xtypes::{Point, Size};

/// dedup: `enum EFontSizes` (FontRenderer.h:32-46), ветка без
/// `CLIENT_DLL` (`QM_DEFAULTFONT = 0`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum EFontSizes {
    #[default]
    DefaultFont = 0,
    SmallFont = 1,
    BigFont = 2,
    BoldFont = 3,
}
pub const QM_DEFAULTFONT: EFontSizes = EFontSizes::DefaultFont;
pub const QM_SMALLFONT: EFontSizes = EFontSizes::SmallFont;
pub const QM_BIGFONT: EFontSizes = EFontSizes::BigFont;
pub const QM_BOLDFONT: EFontSizes = EFontSizes::BoldFont;

/// dedup: `CMenuBaseItem` в объёме, нужном Gamepad.cpp (BaseItem.h:23-209):
/// ctor (BaseItem.cpp 23-45) — name `""`, status `None`, `QM_DEFAULTFONT`,
/// pos/size нули, выравнивание `QM_TOPLEFT`, фокус-анимации нет.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuBaseItem {
    pub i_flags: u32,
    pub pos: Point,
    pub size: Size,
    pub char_size: i32,
    /// `font = fs + 1` из `SetCharSize` (BaseItem.cpp 102).
    pub font: i32,
    pub sz_name: String,
    pub sz_status_text: Option<String>,
    pub color_base: u32,
    pub e_text_alignment: u32,
    pub e_focus_animation: u32,
}
impl MenuBaseItem {
    pub fn new() -> Self {
        let mut item = Self {
            i_flags: 0,
            pos: Point::default(),
            size: Size::default(),
            char_size: 0,
            font: 0,
            sz_name: String::new(),
            sz_status_text: None,
            color_base: 0,
            e_text_alignment: QM_TOPLEFT,
            e_focus_animation: QM_NOFOCUSANIMATION,
        };
        item.set_char_size(QM_DEFAULTFONT);
        item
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
    /// `SetCharSize` (BaseItem.cpp 100-121): DEFAULT/BOLD -> MED(26),
    /// SMALL -> 20, BIG -> 40; сам `size` не трогает.
    pub fn set_char_size(&mut self, fs: EFontSizes) {
        self.font = fs as i32 + 1;
        self.char_size = match fs {
            EFontSizes::DefaultFont | EFontSizes::BoldFont => UI_MED_CHAR_HEIGHT,
            EFontSizes::SmallFont => UI_SMALL_CHAR_HEIGHT,
            EFontSizes::BigFont => UI_BIG_CHAR_HEIGHT,
        };
    }
    pub fn set_name_and_status(&mut self, name: &str, status: &str) {
        self.sz_name = name.to_owned();
        self.sz_status_text = Some(status.to_owned());
    }
}
impl Default for MenuBaseItem {
    fn default() -> Self {
        Self::new()
    }
}

/// dedup: `CMenuSlider` (Slider.h:24-67 + ctor Slider.cpp 22-37):
/// size `200 x (2 + 6*2)`, range 1.0, `QMF_DROPSHADOW`, highlight-focus.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuSlider {
    pub base: MenuBaseItem,
    pub min_value: f32,
    pub max_value: f32,
    pub cur_value: f32,
    pub range: f32,
    /// `m_iSliderOutlineWidth = 6` (Slider.cpp 25).
    pub slider_outline_width: i32,
}
impl MenuSlider {
    pub fn new() -> Self {
        let mut base = MenuBaseItem::new();
        base.set_size(200, 2 + 6 * 2);
        base.e_focus_animation = QM_HIGHLIGHTIFFOCUS;
        base.i_flags |= QMF_DROPSHADOW;
        Self {
            base,
            min_value: 0.0,
            max_value: 0.0,
            cur_value: 0.0,
            range: 1.0,
            slider_outline_width: 6,
        }
    }
    /// `Setup(min, max, range)` (Slider.h 40-45).
    pub fn setup(&mut self, min_value: f32, max_value: f32, range: f32) {
        self.min_value = min_value;
        self.max_value = max_value;
        self.range = range;
    }
    /// `SetCurrentValue` (Slider.h 46-50): кламп в `[min, max]`.
    pub fn set_current_value(&mut self, cur_value: f32) {
        self.cur_value = if cur_value > self.max_value {
            self.max_value
        } else if cur_value < self.min_value {
            self.min_value
        } else {
            cur_value
        };
    }
    /// `GetCurrentValue` (Slider.h 52).
    pub fn get_current_value(&self) -> f32 {
        self.cur_value
    }
    pub fn set_name_and_status(&mut self, name: &str, status: &str) {
        self.base.set_name_and_status(name, status);
    }
}
impl Default for MenuSlider {
    fn default() -> Self {
        Self::new()
    }
}

/// dedup: `CMenuCheckBox` (CheckBox.h:29-83 + ctor CheckBox.cpp 22-39):
/// size 32x32, `QMF_DROPSHADOW`, не выставлен, картинки `UI_CHECKBOX_*`.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuCheckBox {
    pub base: MenuBaseItem,
    pub b_checked: bool,
    pub b_invert_mask: bool,
    pub b_change_on_pressed: bool,
    pub sz_empty_pic: &'static str,
    pub sz_focus_pic: &'static str,
    pub sz_press_pic: &'static str,
    pub sz_check_pic: &'static str,
    pub sz_grayed_pic: &'static str,
    pub i_mask: u32,
}
impl MenuCheckBox {
    pub fn new() -> Self {
        let mut base = MenuBaseItem::new();
        base.set_size(32, 32);
        base.e_focus_animation = QM_HIGHLIGHTIFFOCUS;
        base.i_flags |= QMF_DROPSHADOW;
        Self {
            base,
            b_checked: false,
            b_invert_mask: false,
            b_change_on_pressed: false,
            sz_empty_pic: "gfx/shell/cb_empty",
            sz_focus_pic: "gfx/shell/cb_over",
            sz_press_pic: "gfx/shell/cb_down",
            sz_check_pic: "gfx/shell/cb_checked",
            sz_grayed_pic: "gfx/shell/cb_disabled",
            i_mask: 0,
        }
    }
    pub fn set_name_and_status(&mut self, name: &str, status: &str) {
        self.base.set_name_and_status(name, status);
    }
    pub fn is_checked(&self) -> bool {
        self.b_checked
    }
}
impl Default for MenuCheckBox {
    fn default() -> Self {
        Self::new()
    }
}

/// dedup: `CStringArrayModel` из указателей (StringArrayModel.h:11-16, 28-43)
/// в объёме, нужном здесь (`GetText`/`GetRows`).
#[derive(Clone, Debug, PartialEq)]
pub struct CStringArrayModel {
    pub rows: Vec<&'static str>,
}
impl CStringArrayModel {
    pub fn new(rows: &[&'static str]) -> Self {
        Self {
            rows: rows.to_vec(),
        }
    }
    pub fn get_rows(&self) -> i32 {
        self.rows.len() as i32
    }
    /// `GetText(line)`: в C++ выход за диапазон — `Con_Printf` + `""`,
    /// но проверка там `line > m_iCount` (не `>=`), т.е. `line == count`
    /// читает за границей массива (UB). Здесь `line >= count` тоже
    /// возвращает `""` — единственное осознанное отклонение, в штатном
    /// диапазоне 0..=6 поведение совпадает.
    pub fn get_text(&self, line: i32) -> &str {
        if line < 0 || line as usize >= self.rows.len() {
            return "";
        }
        self.rows[line as usize]
    }
}

/// `Q_strncpy(dst, src, CS_SIZE)` для `m_szDisplay[CS_SIZE]`
/// (SpinControl.cpp 368): не более 63 байт + `\0`.
fn force_display_truncate(text: &str) -> String {
    let mut out = String::new();
    for ch in text.chars() {
        if out.len() + ch.len_utf8() > CS_SIZE - 1 {
            break;
        }
        out.push(ch);
    }
    out
}

/// dedup: `CMenuSpinControl` (SpinControl.h:24-69 + ctor
/// SpinControl.cpp 23-38, `Setup`/`SetCurrentValue(float)`/`Display`/
/// `ForceDisplayString` там же). Только float-перегрузка нужна
/// Gamepad.cpp; string-перегрузка не портирована (NEEDS).
#[derive(Clone, Debug, PartialEq)]
pub struct MenuSpinControl {
    pub base: MenuBaseItem,
    pub min_value: f32,
    pub max_value: f32,
    pub cur_value: f32,
    pub range: f32,
    pub model: Option<CStringArrayModel>,
    pub float_precision: i16,
    /// `m_szDisplay[CS_SIZE]`.
    pub display: String,
}
impl MenuSpinControl {
    pub fn new() -> Self {
        let mut base = MenuBaseItem::new();
        base.e_text_alignment = QM_CENTER;
        base.e_focus_animation = QM_HIGHLIGHTIFFOCUS;
        base.i_flags |= QMF_DROPSHADOW;
        Self {
            base,
            min_value: 0.0,
            max_value: 1.0,
            cur_value: 0.0,
            range: 0.1,
            model: None,
            float_precision: 0,
            display: String::new(),
        }
    }
    /// `Setup(CMenuBaseArrayModel*)` (SpinControl.cpp 297-303):
    /// min 0, max `GetRows()-1`, range 1. В C++ — сырой указатель на
    /// общую модель; здесь модель клонируется (статические строки).
    pub fn setup_model(&mut self, model: CStringArrayModel) {
        self.max_value = model.get_rows() as f32 - 1.0;
        self.min_value = 0.0;
        self.range = 1.0;
        self.model = Some(model);
    }
    /// `Setup(float, float, float)` (SpinControl.cpp 290-295).
    pub fn setup_values(&mut self, min_value: f32, max_value: f32, range: f32) {
        self.min_value = min_value;
        self.max_value = max_value;
        self.range = range;
    }
    /// `SetCurrentValue(float)` (SpinControl.cpp 305-309): БЕЗ клампа,
    /// сразу `Display()`.
    pub fn set_current_value(&mut self, cur_value: f32) {
        self.cur_value = cur_value;
        self.display_current();
    }
    /// `GetCurrentValue` (SpinControl.h 45).
    pub fn get_current_value(&self) -> f32 {
        self.cur_value
    }
    /// `ForceDisplayString` (SpinControl.cpp 366-369).
    pub fn force_display_string(&mut self, display: &str) {
        self.display = force_display_truncate(display);
    }
    /// `Display` (SpinControl.cpp 343-364) в части m_szDisplay:
    /// с моделью — `GetText((int)cur)` (ASSERT диапазона в C++ —
    /// `debug_assert` здесь); без модели — `"%.*f"`.
    fn display_current(&mut self) {
        if self.model.is_none() {
            let prec = self.float_precision.max(0) as usize;
            self.display = format!("{:.*}", prec, self.cur_value);
            return;
        }
        debug_assert!(
            self.cur_value >= self.min_value && self.cur_value <= self.max_value,
            "SpinControl::Display: cur_value вне [min,max]"
        );
        let text = self
            .model
            .as_ref()
            .map(|m| m.get_text(self.cur_value as i32).to_owned())
            .unwrap_or_default();
        self.display = force_display_truncate(&text);
    }
}
impl Default for MenuSpinControl {
    fn default() -> Self {
        Self::new()
    }
}

/// dedup: `CMenuAction` (Action.h:22-46 + ctor Action.cpp 23-29).
/// В C++ `m_bLimitBySize`/`bIgnoreColorstring` ctor-ом не инициализируются;
/// здесь — `false` (Rust требует инициализации).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MenuAction {
    pub base: MenuBaseItem,
    pub m_b_limit_by_size: bool,
    pub b_ignore_colorstring: bool,
}
impl MenuAction {
    pub fn new() -> Self {
        Self {
            base: MenuBaseItem::new(),
            m_b_limit_by_size: false,
            b_ignore_colorstring: false,
        }
    }
}

/// dedup: `CMenuBannerBitmap` (Bitmap.h:64-80): ctor — rect
/// `(72,72,736,128)`, `iFlags = QMF_INACTIVE` (присваивание),
/// `QM_BIGFONT`, рендер `QM_DRAWADDITIVE`.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuBannerBitmap {
    pub base: MenuBaseItem,
    pub sz_pic: Option<String>,
    pub sz_focus_pic: Option<String>,
    pub sz_press_pic: Option<String>,
    pub e_render_mode: u32,
}
impl MenuBannerBitmap {
    pub fn new() -> Self {
        let mut base = MenuBaseItem::new();
        base.i_flags = QMF_INACTIVE;
        base.set_char_size(QM_BIGFONT);
        base.set_rect(UI_BANNER_POSX, UI_BANNER_POSY, UI_BANNER_WIDTH, UI_BANNER_HEIGHT);
        Self {
            base,
            sz_pic: None,
            sz_focus_pic: None,
            sz_press_pic: None,
            e_render_mode: QM_DRAWADDITIVE,
        }
    }
    /// Однострочная перегрузка `SetPicture(pic)` (Bitmap.h 34-39).
    pub fn set_picture(&mut self, pic: &str) {
        self.sz_pic = Some(pic.to_owned());
        self.sz_focus_pic = None;
        self.sz_press_pic = None;
    }
}
impl Default for MenuBannerBitmap {
    fn default() -> Self {
        Self::new()
    }
}

/// dedup-минимум: `CMenuBackgroundBitmap background` из
/// `CMenuBaseWindow` (BaseWindow.h:85). В Gamepad.cpp фон только
/// добавляется в items; его ctor/Draw — отдельный файл (NEEDS).
#[derive(Clone, Debug, PartialEq)]
pub struct MenuBackgroundBitmap {
    pub base: MenuBaseItem,
}
impl MenuBackgroundBitmap {
    pub fn new() -> Self {
        Self {
            base: MenuBaseItem::new(),
        }
    }
}
impl Default for MenuBackgroundBitmap {
    fn default() -> Self {
        Self::new()
    }
}

/// dedup-минимум: варианты `EDefaultBtns` (BtnsBMPTable.h:19-93),
/// используемые этим файлом. Полная таблица 0..=70 — канон B155,
/// здесь только нужные два значения (Controls=18, Done=19).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum EDefaultBtns {
    Controls = 18, // PC_CONTROLS
    Done = 19,     // PC_DONE
}
pub const PC_CONTROLS: EDefaultBtns = EDefaultBtns::Controls;
pub const PC_DONE: EDefaultBtns = EDefaultBtns::Done;

/// Колбэк кнопки `AddButton` в C++ (`CEventCallback`): здесь — enum.
/// `ControlsMenu` = функция `UI_Controls_Menu` (Controls.cpp),
/// `SaveAndPopMenu` = `VoidCb(&CMenuGamePad::SaveAndPopMenu)` (cpp 229).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonCallback {
    ControlsMenu,
    SaveAndPopMenu,
}

/// Запись одной `AddButton` (cpp 228-229): имя/статус уже локализованы.
#[derive(Clone, Debug, PartialEq)]
pub struct RecordedButton {
    pub name: String,
    pub status: String,
    pub button: EDefaultBtns,
    pub callback: ButtonCallback,
}

/// Порядок `AddItem` в `_Init` (cpp 226-242) как enum — аналог
/// указателей `m_pItems` у `CMenuItemsHolder`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuItemKind {
    Background,
    Banner,
    Button(usize),
    AxisBind(usize),
    Side,
    InvSide,
    Forward,
    InvFwd,
    Pitch,
    InvPitch,
    Yaw,
    InvYaw,
    AxisBindLabel,
}

// ---------------------------------------------------------------------
// CMenuGamePad (cpp 54-296)
// ---------------------------------------------------------------------

/// Меню настроек геймпада. В C++ — `static ... uiGamePad` наследник
/// `CMenuFramework` с приватными контролами; здесь поля публичные
/// (как принято в портах батчей) — пользовательские правки симулируются
/// `set_current_value`/`b_checked` напрямую, как в C++ через виджеты.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuGamePad {
    /// Имя из ctor `CMenuFramework("CMenuGamePad")`.
    pub name: String,
    pub banner: MenuBannerBitmap,
    pub background: MenuBackgroundBitmap,
    pub side: MenuSlider,
    pub forward: MenuSlider,
    pub pitch: MenuSlider,
    pub yaw: MenuSlider,
    pub inv_side: MenuCheckBox,
    pub inv_forward: MenuCheckBox,
    pub inv_pitch: MenuCheckBox,
    pub inv_yaw: MenuCheckBox,
    pub axis_bind: [MenuSpinControl; AXIS_BIND_COUNT],
    pub axis_bind_label: MenuAction,
    /// Порядок добавления items (`AddItem`, cpp 226-242).
    pub items: Vec<MenuItemKind>,
    /// Кнопки фреймворка (`m_apBtns`), только Controls и Done.
    pub buttons: Vec<RecordedButton>,
    /// `Show()`/`Hide()` как флаг видимости (стек окон — dedup).
    pub shown: bool,
    /// Снапшот глобала `uiColorHelp` (дефолт [`UI_COLOR_HELP_DEFAULT`]);
    /// `_Init` присваивает его в `axisBind_label.colorBase`, как в C++.
    pub ui_color_help: u32,
    /// Счётчик вызовов базового `SaveAndPopMenu` (stub-учёт).
    pub base_save_and_pop_count: usize,
}

impl MenuGamePad {
    pub fn new() -> Self {
        Self {
            name: GAMEPAD_FRAMEWORK_NAME.to_owned(),
            banner: MenuBannerBitmap::new(),
            background: MenuBackgroundBitmap::new(),
            side: MenuSlider::new(),
            forward: MenuSlider::new(),
            pitch: MenuSlider::new(),
            yaw: MenuSlider::new(),
            inv_side: MenuCheckBox::new(),
            inv_forward: MenuCheckBox::new(),
            inv_pitch: MenuCheckBox::new(),
            inv_yaw: MenuCheckBox::new(),
            axis_bind: std::array::from_fn(|_| MenuSpinControl::new()),
            axis_bind_label: MenuAction::new(),
            items: Vec::new(),
            buttons: Vec::new(),
            shown: false,
            ui_color_help: UI_COLOR_HELP_DEFAULT,
            base_save_and_pop_count: 0,
        }
    }

    fn add_item(&mut self, kind: MenuItemKind) {
        self.items.push(kind);
    }

    /// `CMenuFramework::AddButton` в объёме этого файла (cpp 228-229);
    /// лимит 16 кнопок и `Host_Error` — на стороне фреймворка (B155).
    fn add_button(
        &mut self,
        name: String,
        status: String,
        button: EDefaultBtns,
        callback: ButtonCallback,
    ) -> usize {
        let idx = self.buttons.len();
        self.buttons.push(RecordedButton {
            name,
            status,
            button,
            callback,
        });
        self.items.push(MenuItemKind::Button(idx));
        idx
    }

    /// `_Init` (cpp 191-243). Как и в C++, повторный вызов не очищает
    /// items (в штатном жизненном цикле _Init зовётся один раз).
    pub fn init(&mut self, loc: &dyn Localizer) {
        // static CStringArrayModel model(axisNames, ARRAYSIZE(axisNames));
        let model = CStringArrayModel::new(&AXIS_NAMES);

        self.banner.set_picture(ART_BANNER);

        self.axis_bind_label.base.e_text_alignment = QM_CENTER;
        self.axis_bind_label.base.i_flags = QMF_INACTIVE | QMF_DROPSHADOW;
        self.axis_bind_label.base.color_base = self.ui_color_help;
        self.axis_bind_label.base.sz_name = loc.l("Axis binding map");

        // В C++ здесь цикл с y = 230, y += 50 — значение нигде не
        // используется (мёртвый остаток раскладки). Сохранено как есть.
        let mut y = 230;
        for bind in self.axis_bind.iter_mut() {
            bind.base.sz_status_text = Some(loc.l("Set axis binding"));
            bind.setup_model(model.clone());
            y += 50;
        }
        let _ = y;

        self.side.setup(0.0, 1.0, 0.1);
        self.side
            .set_name_and_status(&loc.l("Side"), &loc.l("Side movement sensitity"));
        self.inv_side
            .set_name_and_status(&loc.l("Invert"), &loc.l("Invert side movement axis"));

        self.forward.setup(0.0, 1.0, 0.1);
        self.forward
            .set_name_and_status(&loc.l("Forward"), &loc.l("Forward movement sensitivity"));
        self.inv_forward
            .set_name_and_status(&loc.l("Invert"), &loc.l("Invert forward movement axis"));

        self.pitch.setup(0.0, 200.0, 0.1);
        self.pitch
            .set_name_and_status(&loc.l("Pitch"), &loc.l("Pitch rotating sensitivity"));
        self.inv_pitch
            .set_name_and_status(&loc.l("Invert"), &loc.l("Invert pitch axis"));

        self.yaw.setup(0.0, 200.0, 0.1);
        self.yaw
            .set_name_and_status(&loc.l("Yaw"), &loc.l("Yaw rotating sensitivity"));
        self.inv_yaw
            .set_name_and_status(&loc.l("Invert"), &loc.l("Invert yaw axis"));

        self.add_item(MenuItemKind::Background);
        self.add_item(MenuItemKind::Banner);
        let controls_name = loc.l("Controls");
        let controls_status = loc.l("Change keyboard and mouse settings");
        self.add_button(controls_name, controls_status, PC_CONTROLS, ButtonCallback::ControlsMenu);
        let done_name = loc.l("Done");
        let done_status = loc.l("Go back to the Configuration Menu");
        self.add_button(done_name, done_status, PC_DONE, ButtonCallback::SaveAndPopMenu);
        for i in 0..AXIS_BIND_COUNT {
            self.add_item(MenuItemKind::AxisBind(i));
        }
        self.add_item(MenuItemKind::Side);
        self.add_item(MenuItemKind::InvSide);
        self.add_item(MenuItemKind::Forward);
        self.add_item(MenuItemKind::InvFwd);
        self.add_item(MenuItemKind::Pitch);
        self.add_item(MenuItemKind::InvPitch);
        self.add_item(MenuItemKind::Yaw);
        self.add_item(MenuItemKind::InvYaw);
        self.add_item(MenuItemKind::AxisBindLabel);
    }

    /// `_VidInit` (cpp 245-275) + финальный `GetConfig()`.
    /// Высоты берутся из живых `size.h` контролов, как в C++:
    /// `invSide.size.h` (ctor чекбокса = 32), `side.size.h` (ctor
    /// слайдера = 14) — формулы не захардкожены.
    pub fn vid_init(&mut self, eng: &dyn EngineFuncs, loc: &dyn Localizer) {
        self.axis_bind_label.base.set_coord(360, 230);
        self.axis_bind_label.base.set_char_size(QM_SMALLFONT);

        let bind_height = self.inv_side.base.size.h;
        let mut y = 280;
        for bind in self.axis_bind.iter_mut() {
            bind.base.set_rect(360, y, 256, bind_height);
            bind.base.set_char_size(QM_SMALLFONT);
            y += 50;
        }

        let slider_align = self.inv_side.base.size.h - self.side.base.size.h;

        self.side.base.set_coord(630, 280 + slider_align);
        self.side.base.set_char_size(QM_SMALLFONT);
        self.inv_side.base.set_coord(850, 280);

        self.forward.base.set_coord(630, 330 + slider_align);
        self.forward.base.set_char_size(QM_SMALLFONT);
        self.inv_forward.base.set_coord(850, 330);

        self.pitch.base.set_coord(630, 380 + slider_align);
        self.pitch.base.set_char_size(QM_SMALLFONT);
        self.inv_pitch.base.set_coord(850, 380);

        self.yaw.base.set_coord(630, 430 + slider_align);
        self.yaw.base.set_char_size(QM_SMALLFONT);
        self.inv_yaw.base.set_coord(850, 430);

        self.get_config(eng, loc);
    }

    /// `GetConfig` (cpp 79-135).
    pub fn get_config(&mut self, eng: &dyn EngineFuncs, loc: &dyn Localizer) {
        let binding = q_strncpy_binding(&eng.get_cvar_string(CVAR_JOY_AXIS_BINDING));

        let side = eng.get_cvar_float(CVAR_JOY_SIDE);
        let forward = eng.get_cvar_float(CVAR_JOY_FORWARD);
        let pitch = eng.get_cvar_float(CVAR_JOY_PITCH);
        let yaw = eng.get_cvar_float(CVAR_JOY_YAW);

        self.side.set_current_value(side.abs());
        self.forward.set_current_value(forward.abs());
        self.pitch.set_current_value(pitch.abs());
        self.yaw.set_current_value(yaw.abs());

        self.inv_side.b_checked = side < 0.0;
        self.inv_forward.b_checked = forward < 0.0;
        self.inv_pitch.b_checked = pitch < 0.0;
        self.inv_yaw.b_checked = yaw < 0.0;

        // «I made a monster...» (cpp 101): сначала ForceDisplayString
        // локализованным именем, затем SetCurrentValue — его Display()
        // перезаписывает m_szDisplay сырым текстом модели. Порядок и
        // итоговый результат сохранены 1:1.
        for i in 0..AXIS_BIND_COUNT {
            let axis = axis_from_binding_char(binding[i]);
            self.axis_bind[i].force_display_string(&loc.l(axis.name()));
            self.axis_bind[i].set_current_value(axis.index() as f32);
        }
    }

    /// `SaveAndPopMenu` (cpp 142-184): сначала все записи в cvar-ы
    /// (`joy_side`, `joy_forward`, `joy_pitch`, `joy_yaw`,
    /// `joy_axis_binding` — в этом порядке), затем базовый метод.
    pub fn save_and_pop_menu(&mut self, eng: &mut dyn EngineFuncs) {
        let side = signed_sensitivity(self.side.get_current_value(), self.inv_side.b_checked);
        let forward =
            signed_sensitivity(self.forward.get_current_value(), self.inv_forward.b_checked);
        let pitch = signed_sensitivity(self.pitch.get_current_value(), self.inv_pitch.b_checked);
        let yaw = signed_sensitivity(self.yaw.get_current_value(), self.inv_yaw.b_checked);

        let mut values = [0.0f32; AXIS_BIND_COUNT];
        for (slot, bind) in values.iter_mut().zip(self.axis_bind.iter()) {
            *slot = bind.get_current_value();
        }
        let binding = axis_binding_string(values);

        eng.cvar_set_value(CVAR_JOY_SIDE, side);
        eng.cvar_set_value(CVAR_JOY_FORWARD, forward);
        eng.cvar_set_value(CVAR_JOY_PITCH, pitch);
        eng.cvar_set_value(CVAR_JOY_YAW, yaw);
        eng.cvar_set_string(CVAR_JOY_AXIS_BINDING, &binding);

        self.base_save_and_pop_menu(eng);
    }

    /// `CMenuFramework::SaveAndPopMenu` -> `CMenuBaseWindow::SaveAndPopMenu`
    /// (BaseWindow.cpp 80-84): `ClientCmd(FALSE, "trysaveconfig\n")` + `Hide()`.
    /// Стек окон и анимация закрытия — dedup (B155/BaseWindow), здесь
    /// только команда движку и флаг `shown`.
    fn base_save_and_pop_menu(&mut self, eng: &mut dyn EngineFuncs) {
        eng.client_cmd(false, TRYSAVECONFIG_CMD);
        self.hide();
        self.base_save_and_pop_count += 1;
    }

    /// `UI_GamePad_Menu` -> `uiGamePad.Show()` (cpp 292-295);
    /// `CMenuFramework::Show` (RootChanged + стек) — dedup-минимум.
    pub fn show(&mut self) {
        self.shown = true;
    }

    /// `Hide()` базового окна в объёме флага (см. выше).
    pub fn hide(&mut self) {
        self.shown = false;
    }

    pub fn is_shown(&self) -> bool {
        self.shown
    }
}

impl Default for MenuGamePad {
    fn default() -> Self {
        Self::new()
    }
}

/// dedup-алиасы под C++-имена (как в соседних батчах mainui).
pub type CMenuGamePad = MenuGamePad;
pub type CMenuFramework = MenuGamePad;
pub type CMenuSlider = MenuSlider;
pub type CMenuCheckBox = MenuCheckBox;
pub type CMenuSpinControl = MenuSpinControl;
pub type CMenuAction = MenuAction;
pub type CMenuBaseItem = MenuBaseItem;
pub type CMenuBannerBitmap = MenuBannerBitmap;
// `CStringArrayModel` сам назван как в C++ — алиас не нужен.
pub type CMenuBackgroundBitmap = MenuBackgroundBitmap;
pub type EngineAxisT = EngineAxis;

/// `UI_GamePad_Precache` (cpp 282-285): `PIC_Load(ART_BANNER)`.
pub fn ui_gamepad_precache(eng: &mut dyn EngineFuncs) {
    eng.pic_load(ART_BANNER);
}

/// `UI_GamePad_Menu` (cpp 292-295): `uiGamePad.Show()`.
pub fn ui_gamepad_menu(menu: &mut MenuGamePad) {
    menu.show();
}

/// dedup: `CMenuEntry` из `ADD_MENU(menu_gamepad, UI_GamePad_Precache,
/// UI_GamePad_Menu)` (cpp 296, BaseMenu.h 236-237). Настоящий реестр
/// меню при интеграции заменит эту константу.
#[derive(Clone, Copy, Debug)]
pub struct MenuEntry {
    pub name: &'static str,
    pub precache: fn(&mut dyn EngineFuncs),
    pub show: fn(&mut MenuGamePad),
}

/// Статическая запись меню, аналог `ADD_MENU(menu_gamepad, ...)`.
pub const MENU_GAMEPAD: MenuEntry = MenuEntry {
    name: MENU_GAMEPAD_NAME,
    precache: ui_gamepad_precache,
    show: ui_gamepad_menu,
};

// ---------------------------------------------------------------------
// Тесты
// ---------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn engine_with(side: f32, fwd: f32, pitch: f32, yaw: f32, binding: &str) -> RecordingEngineFuncs {
        RecordingEngineFuncs::new()
            .with_float(CVAR_JOY_SIDE, side)
            .with_float(CVAR_JOY_FORWARD, fwd)
            .with_float(CVAR_JOY_PITCH, pitch)
            .with_float(CVAR_JOY_YAW, yaw)
            .with_string(CVAR_JOY_AXIS_BINDING, binding)
    }

    fn initialized() -> MenuGamePad {
        let mut menu = MenuGamePad::new();
        menu.init(&IdentityLocalizer);
        menu
    }

    #[test]
    fn axis_enum_and_names_match_cpp() {
        assert_eq!(JOY_AXIS_SIDE.index(), 0);
        assert_eq!(JOY_AXIS_FWD.index(), 1);
        assert_eq!(JOY_AXIS_PITCH.index(), 2);
        assert_eq!(JOY_AXIS_YAW.index(), 3);
        assert_eq!(JOY_AXIS_RT.index(), 4);
        assert_eq!(JOY_AXIS_LT.index(), 5);
        assert_eq!(JOY_AXIS_NULL.index(), 6);
        assert_eq!(AXIS_NAMES[JOY_AXIS_NULL.index()], "NOT BOUND");
        assert_eq!(JOY_AXIS_PITCH.name(), "Camera Vertical Turn");
        assert_eq!(PC_CONTROLS as i32, 18);
        assert_eq!(PC_DONE as i32, 19);
    }

    #[test]
    fn binding_char_roundtrip_and_defaults() {
        assert_eq!(axis_from_binding_char(b's'), JOY_AXIS_SIDE);
        assert_eq!(axis_from_binding_char(b'l'), JOY_AXIS_LT);
        assert_eq!(axis_from_binding_char(b'0'), JOY_AXIS_NULL);
        assert_eq!(axis_from_binding_char(0), JOY_AXIS_NULL);
        assert_eq!(axis_from_binding_char(b'x'), JOY_AXIS_NULL);

        assert_eq!(binding_char_for_axis_value(0.0), b's');
        assert_eq!(binding_char_for_axis_value(5.9), b'l'); // (int) усекает
        assert_eq!(binding_char_for_axis_value(2.5), b'p');
        assert_eq!(binding_char_for_axis_value(6.0), b'0');
        assert_eq!(binding_char_for_axis_value(-1.0), b'0');
        assert_eq!(binding_char_for_axis_value(f32::NAN), b'0');

        assert_eq!(
            parse_binding_to_axes("sfpyrl"),
            [
                JOY_AXIS_SIDE,
                JOY_AXIS_FWD,
                JOY_AXIS_PITCH,
                JOY_AXIS_YAW,
                JOY_AXIS_RT,
                JOY_AXIS_LT
            ]
        );
        assert_eq!(parse_binding_to_axes("r")[0], JOY_AXIS_RT);
        assert_eq!(parse_binding_to_axes("r")[1], JOY_AXIS_NULL);
        assert_eq!(parse_binding_to_axes(""), [JOY_AXIS_NULL; 6]);
        assert_eq!(parse_binding_to_axes("sfpyrlEXTRA"), parse_binding_to_axes("sfpyrl"));
        assert_eq!(axis_binding_string([0.0, 1.0, 2.0, 3.0, 4.0, 5.0]), "sfpyrl");
        assert_eq!(axis_binding_string([6.0; 6]), "000000");
    }

    #[test]
    fn q_strncpy_binding_truncates_to_six_bytes() {
        let b = q_strncpy_binding("sfpyrl");
        assert_eq!(&b, b"sfpyrl\0");
        let b = q_strncpy_binding("sfpyrlEXTRA");
        assert_eq!(&b, b"sfpyrl\0");
        let b = q_strncpy_binding("p");
        assert_eq!(&b, b"p\0\0\0\0\0\0");
    }

    #[test]
    fn get_config_abs_and_invert_signs() {
        let mut menu = initialized();
        let eng = engine_with(-0.5, 2.0, -150.0, 0.0, "sfpyrl");
        menu.get_config(&eng, &IdentityLocalizer);
        assert_eq!(menu.side.get_current_value(), 0.5);
        // forward клампится слайдером в max=1.0 (Setup(0,1,0.1))
        assert_eq!(menu.forward.get_current_value(), 1.0);
        assert_eq!(menu.pitch.get_current_value(), 150.0);
        assert_eq!(menu.yaw.get_current_value(), 0.0);
        assert!(menu.inv_side.is_checked());
        assert!(!menu.inv_forward.is_checked());
        assert!(menu.inv_pitch.is_checked());
        assert!(!menu.inv_yaw.is_checked());
    }

    #[test]
    fn get_config_binding_displays_and_values() {
        let mut menu = initialized();
        let eng = engine_with(0.1, 0.2, 3.0, 4.0, "lpr0xs");
        menu.get_config(&eng, &IdentityLocalizer);
        let got: Vec<(f32, &str)> = menu
            .axis_bind
            .iter()
            .map(|b| (b.get_current_value(), b.display.as_str()))
            .collect();
        assert_eq!(
            got,
            vec![
                (5.0, "Left Trigger"),
                (2.0, "Camera Vertical Turn"),
                (4.0, "Right Trigger"),
                (6.0, "NOT BOUND"), // '0' -> default
                (6.0, "NOT BOUND"), // 'x' -> default
                (0.0, "Side Movement"),
            ]
        );
    }

    #[test]
    fn get_config_force_display_is_overwritten_by_model() {
        // Квирк C++: ForceDisplayString(L(name)) сразу перезаписывается
        // Display() внутри SetCurrentValue сырым текстом модели.
        struct Upper;
        impl Localizer for Upper {
            fn l(&self, text: &str) -> String {
                format!("LOC:{text}")
            }
        }
        let mut menu = MenuGamePad::new();
        menu.init(&Upper);
        let eng = engine_with(0.0, 0.0, 0.0, 0.0, "s");
        menu.get_config(&eng, &Upper);
        assert_eq!(menu.axis_bind[0].display, "Side Movement");
        assert_eq!(menu.axis_bind[1].display, "NOT BOUND");
    }

    #[test]
    fn save_writes_signed_cvars_and_binding_in_order() {
        let mut menu = initialized();
        let mut eng = engine_with(0.0, 0.0, 0.0, 0.0, "");
        menu.side.set_current_value(0.25);
        menu.inv_side.b_checked = true;
        menu.forward.set_current_value(0.75);
        menu.pitch.set_current_value(120.0);
        menu.inv_pitch.b_checked = true;
        menu.yaw.set_current_value(0.0);
        menu.inv_yaw.b_checked = true; // 0 * -1 = -0.0, как в C++
        for (i, bind) in menu.axis_bind.iter_mut().enumerate() {
            bind.set_current_value(i as f32);
        }
        menu.axis_bind[3].set_current_value(6.0); // JOY_AXIS_NULL -> '0'
        menu.show();
        menu.save_and_pop_menu(&mut eng);

        assert_eq!(eng.floats[CVAR_JOY_SIDE], -0.25);
        assert_eq!(eng.floats[CVAR_JOY_FORWARD], 0.75);
        assert_eq!(eng.floats[CVAR_JOY_PITCH], -120.0);
        assert_eq!(eng.floats[CVAR_JOY_YAW].to_bits(), (-0.0f32).to_bits());
        assert_eq!(eng.strings[CVAR_JOY_AXIS_BINDING], "sfp0rl");
        assert_eq!(
            eng.sets,
            vec![
                CvarSet::Value(CVAR_JOY_SIDE.to_owned(), -0.25),
                CvarSet::Value(CVAR_JOY_FORWARD.to_owned(), 0.75),
                CvarSet::Value(CVAR_JOY_PITCH.to_owned(), -120.0),
                CvarSet::Value(CVAR_JOY_YAW.to_owned(), -0.0),
                CvarSet::Str(CVAR_JOY_AXIS_BINDING.to_owned(), "sfp0rl".to_owned()),
            ]
        );
        // база: trysaveconfig + hide
        assert_eq!(eng.cmds, vec![(false, TRYSAVECONFIG_CMD.to_owned())]);
        assert!(!menu.is_shown());
        assert_eq!(menu.base_save_and_pop_count, 1);
    }

    #[test]
    fn init_order_names_ranges_and_label() {
        let menu = initialized();
        assert_eq!(menu.name, "CMenuGamePad");
        assert_eq!(menu.banner.sz_pic.as_deref(), Some(ART_BANNER));
        assert_eq!(
            menu.items,
            vec![
                MenuItemKind::Background,
                MenuItemKind::Banner,
                MenuItemKind::Button(0),
                MenuItemKind::Button(1),
                MenuItemKind::AxisBind(0),
                MenuItemKind::AxisBind(1),
                MenuItemKind::AxisBind(2),
                MenuItemKind::AxisBind(3),
                MenuItemKind::AxisBind(4),
                MenuItemKind::AxisBind(5),
                MenuItemKind::Side,
                MenuItemKind::InvSide,
                MenuItemKind::Forward,
                MenuItemKind::InvFwd,
                MenuItemKind::Pitch,
                MenuItemKind::InvPitch,
                MenuItemKind::Yaw,
                MenuItemKind::InvYaw,
                MenuItemKind::AxisBindLabel,
            ]
        );
        assert_eq!(menu.buttons.len(), 2);
        assert_eq!(menu.buttons[0].name, "Controls");
        assert_eq!(menu.buttons[0].status, "Change keyboard and mouse settings");
        assert_eq!(menu.buttons[0].button, PC_CONTROLS);
        assert_eq!(menu.buttons[0].callback, ButtonCallback::ControlsMenu);
        assert_eq!(menu.buttons[1].name, "Done");
        assert_eq!(menu.buttons[1].status, "Go back to the Configuration Menu");
        assert_eq!(menu.buttons[1].button, PC_DONE);
        assert_eq!(menu.buttons[1].callback, ButtonCallback::SaveAndPopMenu);

        assert_eq!((menu.side.min_value, menu.side.max_value, menu.side.range), (0.0, 1.0, 0.1));
        assert_eq!((menu.pitch.min_value, menu.pitch.max_value, menu.pitch.range), (0.0, 200.0, 0.1));
        // опечатка оригинала сохранена дословно (cpp 211)
        assert_eq!(menu.side.base.sz_name, "Side");
        assert_eq!(menu.side.base.sz_status_text.as_deref(), Some("Side movement sensitity"));

        let bind = &menu.axis_bind[0];
        assert_eq!(bind.base.sz_status_text.as_deref(), Some("Set axis binding"));
        assert_eq!(bind.max_value, 6.0);
        assert_eq!(bind.model.as_ref().unwrap().get_rows(), 7);
        assert_eq!(bind.model.as_ref().unwrap().get_text(6), "NOT BOUND");
        assert_eq!(bind.model.as_ref().unwrap().get_text(7), "");

        let label = &menu.axis_bind_label.base;
        assert_eq!(label.sz_name, "Axis binding map");
        assert_eq!(label.e_text_alignment, QM_CENTER);
        assert_eq!(label.i_flags, QMF_INACTIVE | QMF_DROPSHADOW);
        assert_eq!(label.color_base, UI_COLOR_HELP_DEFAULT);
    }

    #[test]
    fn vid_init_layout_formulas_and_get_config() {
        let mut menu = initialized();
        let eng = engine_with(-0.5, 0.0, 0.0, 0.0, "f");
        menu.vid_init(&eng, &IdentityLocalizer);

        assert_eq!(menu.axis_bind_label.base.pos, Point::new(360, 230));
        assert_eq!(menu.axis_bind_label.base.char_size, UI_SMALL_CHAR_HEIGHT);
        for (i, bind) in menu.axis_bind.iter().enumerate() {
            // высота rect = invSide.size.h (32 из ctor чекбокса)
            assert_eq!(bind.base.pos, Point::new(360, 280 + 50 * i as i32));
            assert_eq!(bind.base.size, Size::new(256, 32));
            assert_eq!(bind.base.char_size, UI_SMALL_CHAR_HEIGHT);
        }
        // sliderAlign = 32 - 14 = 18
        assert_eq!(menu.side.base.pos, Point::new(630, 298));
        assert_eq!(menu.inv_side.base.pos, Point::new(850, 280));
        assert_eq!(menu.forward.base.pos, Point::new(630, 348));
        assert_eq!(menu.inv_forward.base.pos, Point::new(850, 330));
        assert_eq!(menu.pitch.base.pos, Point::new(630, 398));
        assert_eq!(menu.inv_pitch.base.pos, Point::new(850, 380));
        assert_eq!(menu.yaw.base.pos, Point::new(630, 448));
        assert_eq!(menu.inv_yaw.base.pos, Point::new(850, 430));
        // GetConfig вызван в конце _VidInit
        assert_eq!(menu.side.get_current_value(), 0.5);
        assert!(menu.inv_side.is_checked());
        assert_eq!(menu.axis_bind[0].get_current_value(), 1.0);
    }

    #[test]
    fn precache_menu_entry_and_show() {
        let mut eng = RecordingEngineFuncs::new();
        ui_gamepad_precache(&mut eng);
        assert_eq!(eng.pics_loaded, vec![ART_BANNER.to_owned()]);
        assert_eq!(MENU_GAMEPAD.name, "menu_gamepad");
        (MENU_GAMEPAD.precache)(&mut eng);
        assert_eq!(eng.pics_loaded.len(), 2);

        let mut menu = MenuGamePad::new();
        (MENU_GAMEPAD.show)(&mut menu);
        assert!(menu.is_shown());
    }

    #[test]
    fn slider_clamps_and_spin_without_model_formats() {
        let mut slider = MenuSlider::new();
        slider.setup(0.0, 1.0, 0.1);
        slider.set_current_value(5.0);
        assert_eq!(slider.get_current_value(), 1.0);
        slider.set_current_value(-5.0);
        assert_eq!(slider.get_current_value(), 0.0);
        slider.set_current_value(0.4);
        assert_eq!(slider.get_current_value(), 0.4);

        // ctor-дефолты, влияющие на _VidInit-раскладку
        assert_eq!(slider.base.size, Size::new(200, 14));
        assert_eq!(MenuCheckBox::new().base.size, Size::new(32, 32));

        let mut spin = MenuSpinControl::new();
        spin.set_current_value(1.6);
        assert_eq!(spin.display, "2"); // "%.*f" при precision=0
    }
}
