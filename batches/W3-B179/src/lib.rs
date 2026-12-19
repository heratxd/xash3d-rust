//! Порт `mainui/menus/ConnectionProgress.{h,cpp}` (CMenuConnectionProgress)
//! в Rust.
//!
//! Standalone: package `w3_b179`, edition 2021, ноль зависимостей.
//! Движок/UI/base-элементы — локальные `dedup`-типы и трейт
//! [`ConnectionEngine`] ниже; логика окна (состояния, обработчики
//! precache/stufftext/download, disconnect, клавиши, раскладка _VidInit,
//! команда `menu_connectionprogress`) перенесена дословно.
//!
//! Соответствие C++ → Rust:
//! - `CMenuConnectionProgress` → [`ConnectionProgress`]
//!   (база `CMenuBaseWindow` — композиция полей `rect`/`visible`/`i_flags`);
//! - `sTitleString[256]`/`sDownloadString[512]`/`sCommonString[512]` →
//!   `String` с той же усечённой семантикой `snprintf(.., sizeof-1)` /
//!   `Q_strncpy` (см. [`truncate_snprintf`] и [`ConnectionProgress::set_common_text`]);
//! - `CMenuProgressBar` → [`ProgressBar`] (dedup, логика из W3-B160);
//! - `CMenuPicButton` → [`PicButton`], `CMenuAction` → [`ActionItem`],
//!   `CMenuYesNoMessageBox` → [`YesNoDialog`],
//!   `CMenuBackgroundBitmap` → [`Background`];
//! - `L(...)` → `ConnectionEngine::localize`;
//! - `uiStatic.*` → геттеры/сеттер трейта (`ui_static_width`,
//!   `need_map_list_update` и т.д.).
//!
//! Глобальный инстанс `uiConnectionProgress` из C++ не воспроизводится:
//! интегратор владеет [`ConnectionProgress`] и передаёт его в
//! [`ui_connection_progress_f`] (аналог `ADD_COMMAND(menu_connectionprogress, ...)`).

// =====================================================================
// dedup: константы из BaseMenu.h / Primitive.h / FontRenderer.h / keydefs.h
// =====================================================================

/// dedup: `K_ESCAPE` (`engine/keydefs.h:24`).
pub const K_ESCAPE: i32 = 27;
/// Клавиша-обработчик консоли в `KeyDown`: `'~'` (cpp:134).
pub const KEY_TILDE: i32 = b'~' as i32;
/// Клавиша-обработчик disconnect в `KeyDown`: `'A'` (cpp:138).
pub const KEY_A: i32 = b'A' as i32;
/// dedup: `KEY_CONSOLE` — enum пункта назначения клавиш (`Primitive.h`).
pub const KEY_CONSOLE: i32 = 0;

/// dedup: `QMF_INACTIVE = BIT(2)` (`Primitive.h`).
pub const QMF_INACTIVE: u32 = 1 << 2;
/// dedup: `QMF_DROPSHADOW = BIT(4)` (`Primitive.h`).
pub const QMF_DROPSHADOW: u32 = 1 << 4;
/// dedup: `QMF_DIALOG = BIT(12)` (`Primitive.h`).
pub const QMF_DIALOG: u32 = 1 << 12;
/// dedup: `QMF_HIDDEN = BIT(31)` (`Primitive.h`) — здесь видимость ведётся
/// отдельным полем `visible`, константа для сверки флагов.
pub const QMF_HIDDEN: u32 = 1 << 31;

/// dedup: `QM_CENTER = 0` (`Primitive.h`, enum ETextAlignment).
pub const QM_CENTER: u32 = 0;

/// dedup: `QM_DEFAULTFONT` (`FontRenderer.h`, ветка без `CLIENT_DLL`).
pub const QM_DEFAULTFONT: i32 = 0;
/// dedup: `QM_SMALLFONT` (`FontRenderer.h`).
pub const QM_SMALLFONT: i32 = 1;
/// dedup: `QM_BIGFONT`.
pub const QM_BIGFONT: i32 = 2;
/// dedup: `QM_BOLDFONT`.
pub const QM_BOLDFONT: i32 = 3;

/// dedup: `UI_BUTTONS_WIDTH` (`BaseMenu.h:43`).
pub const UI_BUTTONS_WIDTH: i32 = 240;
/// dedup: `UI_BUTTONS_HEIGHT` (`BaseMenu.h:44`).
pub const UI_BUTTONS_HEIGHT: i32 = 40;

/// dedup: `uiPromptBgColor = 0xFF383838` (`BaseMenu.cpp:69`).
pub const UI_PROMPT_BG_COLOR: u32 = 0xFF38_3838;
/// dedup: `uiSoundOut` (`BaseMenu.cpp`, ветка без `CS16CLIENT`).
pub const UI_SOUND_OUT: &str = "media/launch_dnmenu1.wav";
/// dedup: `uiSoundLaunch` (`BaseMenu.cpp`, ветка без `CS16CLIENT`).
pub const UI_SOUND_LAUNCH: &str = "media/launch_select2.wav";

/// Имя консольной команды: `ADD_COMMAND(menu_connectionprogress, ...)`.
pub const COMMAND_NAME: &str = "menu_connectionprogress";

/// dedup: `PC_DISCONNECT` (`BtnsBMPTable.h`, enum EDefaultBtns: 54).
pub const PC_DISCONNECT: i32 = 54;
/// dedup: `PC_CONSOLE` (`BtnsBMPTable.h`: 55).
pub const PC_CONSOLE: i32 = 55;

/// dedup: `DLG_X = ((uiStatic.width - 640) / 2 - 192)` (`BaseMenu.h:134`),
/// целочисленное деление как в C.
pub fn dlg_x(ui_static_width: i32) -> i32 {
    (ui_static_width - 640) / 2 - 192
}

/// dedup: макрос `bound(min, x, max)` — дословно сравнениями, не `clamp`
/// (при NaN возвращает `x`, как макрос). Логика из W3-B160.
pub fn bound<T: PartialOrd + Copy>(min: T, x: T, max: T) -> T {
    if x < min {
        min
    } else if x > max {
        max
    } else {
        x
    }
}

// =====================================================================
// dedup: подсказки-трейты движка
// =====================================================================

/// dedup: все вызовы движка/фреймворка меню, которые делает этот файл
/// (`EngFuncs::*`, `UI_IsVisible`, навигация меню, `CL_IsActive`,
/// `UI_FillRect`, стек окон, `uiStatic`, `gpGlobals`, `CalcPosition/Sizes`
/// базы). Реализация — интегратор; в тестах — записывающий фейк.
/// Методы с пустыми дефолтами — точка расширения под будущие вызовы.
pub trait ConnectionEngine {
    /// `L(key)` (`Utils.h`): локализованная строка или сам ключ.
    fn localize(&mut self, key: &str) -> String {
        key.to_owned()
    }
    /// `EngFuncs::GetCvarFloat(name)`.
    fn get_cvar_float(&mut self, name: &str) -> f32 {
        let _ = name;
        0.0
    }
    /// `EngFuncs::CvarRegister(name, "0", 0)` из `ProgressBar::LinkCvar`.
    fn cvar_register(&mut self, name: &str, default_value: &str, flags: i32) {
        let _ = (name, default_value, flags);
    }
    /// `EngFuncs::ClientCmd(execute_now, cmd)`; `execute_now` — первый
    /// аргумент `TRUE`/`FALSE` у вызывающих мест C++.
    fn client_cmd(&mut self, execute_now: bool, cmd: &str);
    /// `PlayLocalSound(name)` (`Utils.h`).
    fn play_local_sound(&mut self, name: &str) {
        let _ = name;
    }
    /// `EngFuncs::KEY_SetDest(KEY_CONSOLE)`.
    fn key_set_dest_console(&mut self) {}
    /// `UI_IsVisible()` (меню видимо).
    fn ui_is_visible(&mut self) -> bool {
        false
    }
    /// `m_pStack->Current() == this` — окно является текущим в стеке.
    fn is_current_window(&mut self) -> bool {
        false
    }
    /// `UI_CloseMenu()`.
    fn close_menu(&mut self) {}
    /// `UI_SetActiveMenu(active)`.
    fn set_active_menu(&mut self, _active: bool) {}
    /// `UI_Main_Menu()`.
    fn main_menu(&mut self) {}
    /// `UI_ServerBrowser_Menu()`.
    fn server_browser_menu(&mut self) {}
    /// `UI_CreateGame_Menu()`.
    fn create_game_menu(&mut self) {}
    /// `CL_IsActive()` (клиент в игре/активен).
    fn cl_is_active(&mut self) -> bool {
        false
    }
    /// `UI_FillRect(x, y, w, h, color)` из `Draw`.
    fn fill_rect(&mut self, _x: i32, _y: i32, _w: i32, _h: i32, _color: u32) {}
    /// `CMenuBaseWindow::Draw()` — отрисовка базового окна после заливки.
    fn draw_base_window(&mut self) {}
    /// `gpGlobals->scrWidth`.
    fn screen_width(&mut self) -> i32 {
        0
    }
    /// `gpGlobals->scrHeight`.
    fn screen_height(&mut self) -> i32 {
        0
    }
    /// `uiStatic.width`.
    fn ui_static_width(&mut self) -> i32 {
        0
    }
    /// `uiStatic.xOffset`.
    fn ui_static_x_offset(&mut self) -> i32 {
        0
    }
    /// `uiStatic.yOffset`.
    fn ui_static_y_offset(&mut self) -> i32 {
        0
    }
    /// `uiStatic.needMapListUpdate = true` (установка из HandleDownload).
    fn set_need_map_list_update(&mut self, _value: bool) {}
    /// `CalcPosition()` базы в конце `_VidInit`.
    fn calc_position(&mut self) {}
    /// `CalcSizes()` базы в конце `_VidInit`.
    fn calc_sizes(&mut self) {}
    /// `CMenuItemsHolder::KeyDown(key)` — делегирование для клавиш,
    /// не обработанных окном (в т.ч. ветка `'A'` после HandleDisconnect).
    fn items_holder_key_down(&mut self, _key: i32) -> bool {
        false
    }
}

// =====================================================================
// dedup: минимальные типы контролов
// =====================================================================

/// dedup: прямоугольник пункта (`BaseItem::pos` + `shSize`, `SetRect`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }
    /// `SetRect(x, y, w, h)` (`BaseItem.h`).
    pub fn set_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        *self = Rect::new(x, y, w, h);
    }
}

/// dedup: `CMenuProgressBar` (`controls/ProgressBar.{h,cpp}`, порт W3-B160).
/// Только то, что дёргает ConnectionProgress: `LinkCvar`, `SetValue`,
/// `SetRect`, `Show`/`Hide`. Связь с cvar — по имени (чтение через трейт
/// в [`ProgressBar::progress`]), а не `Rc<RefCell<cvar_t>>` как в W3-B160.
#[derive(Debug, Clone, PartialEq)]
pub struct ProgressBar {
    pub rect: Rect,
    pub visible: bool,
    min: f32,
    max: f32,
    value: f32,
    cvar_name: Option<String>,
}

impl Default for ProgressBar {
    fn default() -> Self {
        Self::new()
    }
}

impl ProgressBar {
    /// Ctor ProgressBar: `min=0, max=100, value=0, cvar=NULL`.
    pub fn new() -> Self {
        Self {
            rect: Rect::default(),
            visible: true,
            min: 0.0,
            max: 100.0,
            value: 0.0,
            cvar_name: None,
        }
    }

    /// `LinkCvar(name, flMin, flMax)`: регистрация cvar `"0"`, затем
    /// `max = flMax; min = flMin;` (порядок как в C).
    pub fn link_cvar(
        &mut self,
        cv_name: &str,
        fl_min: f32,
        fl_max: f32,
        eng: &mut dyn ConnectionEngine,
    ) {
        eng.cvar_register(cv_name, "0", 0);
        self.max = fl_max;
        self.min = fl_min;
        self.cvar_name = Some(cv_name.to_owned());
    }

    /// `SetValue(flValue)`: кламп двумя сравнениями в `[0, 1]`
    /// (NaN проходит как есть), затем `m_pCvar = NULL`.
    pub fn set_value(&mut self, fl_value: f32) {
        let mut fl_value = fl_value;
        if fl_value > 1.0 {
            fl_value = 1.0;
        }
        if fl_value < 0.0 {
            fl_value = 0.0;
        }
        self.value = fl_value;
        self.cvar_name = None;
    }

    /// Нормированный прогресс для отрисовки: при связанном cvar —
    /// `(bound(min, cvar, max) - min) / (max - min)`, иначе `m_flValue`.
    pub fn progress(&self, eng: &mut dyn ConnectionEngine) -> f32 {
        if let Some(name) = &self.cvar_name {
            let p = bound(self.min, eng.get_cvar_float(name), self.max);
            (p - self.min) / (self.max - self.min)
        } else {
            self.value
        }
    }

    pub fn set_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.rect.set_rect(x, y, w, h);
    }
    pub fn show(&mut self) {
        self.visible = true;
    }
    pub fn hide(&mut self) {
        self.visible = false;
    }
    pub fn min(&self) -> f32 {
        self.min
    }
    pub fn max(&self) -> f32 {
        self.max
    }
    pub fn value(&self) -> f32 {
        self.value
    }
    pub fn cvar_name(&self) -> Option<&str> {
        self.cvar_name.as_deref()
    }
    pub fn has_cvar(&self) -> bool {
        self.cvar_name.is_some()
    }
}

/// dedup: картинка-кнопки `EDefaultBtns` — только те значения,
/// что ставит этот файл (`PC_CONSOLE`/`PC_DISCONNECT`).
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefaultBtns {
    Disconnect = PC_DISCONNECT,
    Console = PC_CONSOLE,
}

impl DefaultBtns {
    pub fn id(self) -> i32 {
        self as i32
    }
}

/// dedup: `CMenuPicButton` (`controls/PicButton.h`) — поля, используемые
/// в этом файле: `SetPicture`, `szName`, `bEnableTransitions`, `SetRect`,
/// `Show`/`Hide`, команда кнопки (`SetCommand` у skipButton).
/// Обработчики `onReleased` — методами окна (см. `*_released` ниже).
#[derive(Debug, Clone, PartialEq)]
pub struct PicButton {
    pub picture: Option<DefaultBtns>,
    pub name: String,
    pub rect: Rect,
    pub visible: bool,
    pub enable_transitions: bool,
    /// `onReleased.SetCommand(execute_now, cmd)` — только skipButton.
    pub command: Option<(bool, String)>,
}

impl Default for PicButton {
    fn default() -> Self {
        Self {
            picture: None,
            name: String::new(),
            rect: Rect::default(),
            visible: true,
            enable_transitions: true,
            command: None,
        }
    }
}

impl PicButton {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn set_picture(&mut self, picture: DefaultBtns) {
        self.picture = Some(picture);
    }
    pub fn set_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.rect.set_rect(x, y, w, h);
    }
    pub fn show(&mut self) {
        self.visible = true;
    }
    pub fn hide(&mut self) {
        self.visible = false;
    }
}

/// dedup: `CMenuAction` (`controls/Action.h`) — `iFlags`,
/// `eTextAlignment`, `SetCharSize`, `SetRect`, `Show`/`Hide`.
/// Текст (`szName`) в C++ — указатель-алиас на строки окна
/// (`sTitleString`/`sDownloadString`/`sCommonString`); здесь текст
/// живёт в полях окна, а `ActionItem` хранит только раскладку/флаги.
#[derive(Debug, Clone, PartialEq)]
pub struct ActionItem {
    pub flags: u32,
    pub alignment: u32,
    pub char_size: i32,
    pub rect: Rect,
    pub visible: bool,
}

impl Default for ActionItem {
    fn default() -> Self {
        Self {
            flags: 0,
            alignment: QM_CENTER,
            char_size: QM_DEFAULTFONT,
            rect: Rect::default(),
            visible: true,
        }
    }
}

impl ActionItem {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn set_char_size(&mut self, font_size: i32) {
        self.char_size = font_size;
    }
    pub fn set_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.rect.set_rect(x, y, w, h);
    }
    pub fn show(&mut self) {
        self.visible = true;
    }
    pub fn hide(&mut self) {
        self.visible = false;
    }
}

/// dedup: `CMenuBackgroundBitmap` (`controls/BackgroundBitmap.h`) —
/// только `bForceColor` и `colorBase`, выставляемые в `_Init`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Background {
    pub force_color: bool,
    pub color_base: u32,
}

impl Background {
    pub fn new() -> Self {
        Self::default()
    }
}

/// dedup: `CMenuYesNoMessageBox` (`controls/YesNoMessageBox.h`) —
/// `SetMessage`, `Link(this)`, `Show`. `onPositive` в C++ —
/// `VoidCb(&CMenuConnectionProgress::Disconnect)`; здесь это метод окна
/// [`ConnectionProgress::dialog_positive`].
#[derive(Debug, Clone, PartialEq, Default)]
pub struct YesNoDialog {
    pub message: String,
    pub shown: bool,
    /// `dialog.Link(this)` выставляет связь с родителем-окном.
    pub linked: bool,
    pub parent_name: String,
}

impl YesNoDialog {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn set_message(&mut self, msg: &str) {
        self.message = msg.to_owned();
    }
    /// `Link(CMenuBaseWindow*)`.
    pub fn link(&mut self, parent_name: &str) {
        self.linked = true;
        self.parent_name = parent_name.to_owned();
    }
    pub fn show(&mut self) {
        self.shown = true;
    }
    pub fn hide(&mut self) {
        self.shown = false;
    }
}

/// Порядок `AddItem(...)` в `_Init` — наблюдаемая часть инициализации.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemKind {
    Background,
    ConsoleButton,
    DisconnectButton,
    DownloadProgress,
    CommonProgress,
    Title,
    SkipButton,
    DownloadText,
    CommonText,
}

// =====================================================================
// Порт: enum-ы окна (ConnectionProgress.cpp:30-44)
// =====================================================================

/// `EState` (cpp:30-37): `STATE_*` в порядке C++.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(i32)]
pub enum EState {
    #[default]
    None = 0,
    /// Do not hide when disconnected or in game.
    Menu = 1,
    /// Enlarge your connectionprogress window.
    Download = 2,
    /// Showing single progress.
    Connecting = 3,
    /// Do not show until state reset.
    Console = 4,
}

/// `ESource` (cpp:39-44): `SOURCE_*` в порядке C++.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(i32)]
pub enum ESource {
    #[default]
    Console = 0,
    ServerBrowser = 1,
    CreateGame = 2,
}

// =====================================================================
// Усечение строк: snprintf(.., sizeof-1) и Q_strncpy
// =====================================================================

/// Размер буфера `sTitleString[256]` (cpp:111).
pub const TITLE_STRING_SIZE: usize = 256;
/// Размер буфера `sDownloadString[512]` (cpp:112).
pub const DOWNLOAD_STRING_SIZE: usize = 512;
/// Размер буфера `sCommonString[512]` (cpp:113).
pub const COMMON_STRING_SIZE: usize = 512;

/// Усечение до `max_bytes` байт по границе символа (C++ режет по байтам;
/// для UTF-8 разница видна лишь на границе — здесь безопасный вариант).
pub fn truncate_bytes(s: &str, max_bytes: usize) -> String {
    if s.len() <= max_bytes {
        return s.to_owned();
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    s[..end].to_owned()
}

/// Семантика `snprintf(dst, sizeof(dst) - 1, fmt, ...)`: в буфер помещается
/// не более `buffer_size - 2` символов (остаётся место под NUL).
pub fn truncate_snprintf(s: &str, buffer_size: usize) -> String {
    truncate_bytes(s, buffer_size.saturating_sub(2))
}

/// Семантика `Q_strncpy(dst, src, sizeof(dst))` (`Utils.h:153`):
/// не более `buffer_size - 1` символов + NUL.
pub fn q_strncpy(s: &str, buffer_size: usize) -> String {
    truncate_bytes(s, buffer_size.saturating_sub(1))
}

/// Подстановка `%s` по порядку (форматы `Downloading %s \nfrom %s` и т.п.).
fn substitute_percent_s(fmt: &str, args: &[&str]) -> String {
    let mut out = String::new();
    let mut rest = fmt;
    for arg in args {
        match rest.find("%s") {
            Some(pos) => {
                out.push_str(&rest[..pos]);
                out.push_str(arg);
                rest = &rest[pos + 2..];
            }
            None => break,
        }
    }
    out.push_str(rest);
    out
}

/// C `atoi`: пропуск пробелов, знак, десятичные цифры до первой не-цифры;
/// нет цифр — 0.
pub fn c_atoi(s: &str) -> i32 {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() && matches!(bytes[i], b' ' | b'\t' | b'\n' | b'\r' | 0x0B | 0x0C) {
        i += 1;
    }
    let mut neg = false;
    if i < bytes.len() && (bytes[i] == b'-' || bytes[i] == b'+') {
        neg = bytes[i] == b'-';
        i += 1;
    }
    let mut value: i64 = 0;
    let mut any = false;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        value = value
            .wrapping_mul(10)
            .wrapping_add((bytes[i] - b'0') as i64);
        any = true;
        i += 1;
    }
    if !any {
        return 0;
    }
    let value = if neg { value.wrapping_neg() } else { value };
    value as i32
}

/// C `atof`: пропуск пробелов/знака, мантисса с опциональной точкой и
/// экспонента `e[+-]digits`; также `inf`/`nan` как в libc. Нет числа — 0.
pub fn c_atof(s: &str) -> f32 {
    let trimmed = s.trim_start_matches([' ', '\t', '\n', '\r', '\u{0B}', '\u{0C}']);
    let (sign, rest) = if let Some(r) = trimmed.strip_prefix('-') {
        (-1.0f32, r)
    } else if let Some(r) = trimmed.strip_prefix('+') {
        (1.0f32, r)
    } else {
        (1.0f32, trimmed)
    };
    let lower: String = rest
        .chars()
        .take(9)
        .collect::<String>()
        .to_ascii_lowercase();
    if lower.starts_with("inf") {
        return sign * f32::INFINITY;
    }
    if lower.starts_with("nan") {
        return f32::NAN;
    }
    let bytes = rest.as_bytes();
    let mut i = 0;
    let mut any_digit = false;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
        any_digit = true;
    }
    if i < bytes.len() && bytes[i] == b'.' {
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
            any_digit = true;
        }
    }
    if !any_digit {
        return 0.0;
    }
    if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
        let mut j = i + 1;
        if j < bytes.len() && (bytes[j] == b'-' || bytes[j] == b'+') {
            j += 1;
        }
        let exp_start = j;
        while j < bytes.len() && bytes[j].is_ascii_digit() {
            j += 1;
        }
        if j > exp_start {
            i = j;
        }
        // Иначе `e` без цифр не входит в число (как strtod).
    }
    rest[..i].parse::<f32>().map(|v| sign * v).unwrap_or(0.0)
}

// =====================================================================
// Порт: CMenuConnectionProgress (ConnectionProgress.cpp:46-392)
// =====================================================================

/// `CMenuConnectionProgress : public CMenuBaseWindow` (cpp:47-114).
/// Поля `m_iState`/`m_iSource` публичные как в C++; остальные в C++
/// приватны, здесь публичны для standalone-интеграции (отступление
/// задокументировано в SUMMARY.md).
#[derive(Debug, Clone)]
pub struct ConnectionProgress {
    /// `szName` базового окна ("ConnectionProgress", ctor cpp:123).
    pub name: String,
    /// `iFlags` окна (`|`= QMF_DIALOG в `_Init`).
    pub i_flags: u32,
    /// `pos` + размер окна (`SetRect` в `_VidInit`).
    pub rect: Rect,
    /// Видимость окна (`Show()`/`Hide()` базы → снятие/установка QMF_HIDDEN).
    pub visible: bool,
    /// Элементы в порядке `AddItem` из `_Init`.
    pub items: Vec<ItemKind>,

    pub state: EState,
    pub source: ESource,

    pub common_progress: ProgressBar,
    pub download_progress: ProgressBar,
    pub console_button: PicButton,
    pub disconnect_button: PicButton,
    pub skip_button: PicButton,
    pub dialog: YesNoDialog,
    pub title: ActionItem,
    pub download_text: ActionItem,
    pub common_text_item: ActionItem,
    pub background: Background,

    /// `sTitleString[256]`.
    pub title_string: String,
    /// `sDownloadString[512]`.
    pub download_string: String,
    /// `sCommonString[512]`.
    pub common_string: String,
}

impl Default for ConnectionProgress {
    fn default() -> Self {
        Self::new()
    }
}

impl ConnectionProgress {
    /// Ctor (cpp:118-124): пустые строки, `SOURCE_CONSOLE`, `STATE_NONE`,
    /// имя окна "ConnectionProgress".
    pub fn new() -> Self {
        Self {
            name: "ConnectionProgress".to_owned(),
            i_flags: 0,
            rect: Rect::default(),
            visible: false,
            items: Vec::new(),
            state: EState::None,
            source: ESource::Console,
            common_progress: ProgressBar::new(),
            download_progress: ProgressBar::new(),
            console_button: PicButton::new(),
            disconnect_button: PicButton::new(),
            skip_button: PicButton::new(),
            dialog: YesNoDialog::new(),
            title: ActionItem::new(),
            download_text: ActionItem::new(),
            common_text_item: ActionItem::new(),
            background: Background::new(),
            title_string: String::new(),
            download_string: String::new(),
            common_string: String::new(),
        }
    }

    /// `Show()` базового окна.
    pub fn show(&mut self) {
        self.visible = true;
    }

    /// `Hide()` базового окна.
    pub fn hide(&mut self) {
        self.visible = false;
    }

    /// `SetCommonText(pszText)` (cpp:79-83): `Q_strncpy` в буфер 512.
    pub fn set_common_text(&mut self, text: &str) {
        self.common_string = q_strncpy(text, COMMON_STRING_SIZE);
    }

    /// `HandlePrecache()` (cpp:58-63).
    pub fn handle_precache(&mut self, eng: &mut dyn ConnectionEngine) {
        let text = eng.localize("GameUI_PrecachingResources");
        self.set_common_text(&text);
        self.common_progress
            .link_cvar("scr_loading", 0.0, 100.0, eng);
        self.state = EState::Connecting;
    }

    /// `HandleStufftext(flProgress, pszText)` (cpp:64-69).
    pub fn handle_stufftext(&mut self, fl_progress: f32, text: &str) {
        self.set_common_text(text);
        self.common_progress.set_value(fl_progress);
        self.state = EState::Connecting;
    }

    /// `HandleDownload(...)` (cpp:70-78).
    ///
    /// Формула прогресса дословно: `(float)iCurrent/iTotal +
    /// 0.01f / iTotal * GetCvarFloat("scr_download")` (деление на ноль
    /// при `iTotal == 0` даёт inf/NaN как в C, затем кламп `SetValue`).
    pub fn handle_download(
        &mut self,
        file_name: &str,
        server_name: &str,
        current: i32,
        total: i32,
        comment: &str,
        eng: &mut dyn ConnectionEngine,
    ) {
        if file_name.contains(".bsp") {
            eng.set_need_map_list_update(true);
        }
        let fmt = eng.localize("Downloading %s \nfrom %s");
        let formatted = substitute_percent_s(&fmt, &[file_name, server_name]);
        self.download_string = truncate_snprintf(&formatted, DOWNLOAD_STRING_SIZE);
        let common = format!("{} of {} {}", current + 1, total, comment);
        self.common_string = truncate_snprintf(&common, COMMON_STRING_SIZE);
        self.state = EState::Download;
        let progress = current as f32 / total as f32
            + 0.01f32 / total as f32 * eng.get_cvar_float("scr_download");
        self.common_progress.set_value(progress);
    }

    /// `SetServer(pszName)` (cpp:84-97): для `SOURCE_CREATEGAME` заголовок —
    /// "GameUI_StartingServer", иначе "GameUI_EstablishingConnection <name>"
    /// (`snprintf` в буфер 256 → максимум 254 символа); прогресс сброс в 0.
    pub fn set_server(&mut self, server_name: &str, eng: &mut dyn ConnectionEngine) {
        if self.source == ESource::CreateGame {
            let text = eng.localize("GameUI_StartingServer");
            self.title_string = truncate_snprintf(&text, TITLE_STRING_SIZE);
        } else {
            let head = eng.localize("GameUI_EstablishingConnection");
            let formatted = format!("{} {}", head, server_name);
            self.title_string = truncate_snprintf(&formatted, TITLE_STRING_SIZE);
        }
        self.common_progress.set_value(0.0);
    }

    /// `KeyDown(key)` (cpp:126-145).
    ///
    /// - `K_ESCAPE`: показать диалог подтверждения, звук `uiSoundOut`, true;
    /// - `'~'`: обработчик кнопки консоли, звук `uiSoundLaunch`, true;
    /// - `'A'`: `HandleDisconnect()` и **падение сквозь** в
    ///   `CMenuItemsHolder::KeyDown` (возврат — его результат);
    /// - иначе делегирование базе.
    pub fn key_down(&mut self, key: i32, eng: &mut dyn ConnectionEngine) -> bool {
        match key {
            K_ESCAPE => {
                self.dialog.show();
                eng.play_local_sound(UI_SOUND_OUT);
                true
            }
            KEY_TILDE => {
                self.console_button_released(eng);
                eng.play_local_sound(UI_SOUND_LAUNCH);
                true
            }
            KEY_A => {
                self.handle_disconnect(eng);
                eng.items_holder_key_down(key)
            }
            _ => eng.items_holder_key_down(key),
        }
    }

    /// Обработчик `consoleButton.onReleased` (cpp:205-213):
    /// `KEY_SetDest(KEY_CONSOLE)`, состояние/источник в консоль,
    /// закрыть меню и деактивировать активное меню.
    pub fn console_button_released(&mut self, eng: &mut dyn ConnectionEngine) {
        eng.key_set_dest_console();
        self.state = EState::Console;
        self.source = ESource::Console;
        eng.close_menu();
        eng.set_active_menu(false);
    }

    /// Обработчик кнопки skip: `SetCommand(TRUE, "http_skip\n")` (cpp:230).
    pub fn skip_button_released(&mut self, eng: &mut dyn ConnectionEngine) {
        eng.client_cmd(true, "http_skip\n");
    }

    /// `disconnectButton.onReleased` / `dialog.onPositive` →
    /// [`ConnectionProgress::disconnect`] (cpp:218, 223).
    pub fn disconnect_button_released(&mut self, eng: &mut dyn ConnectionEngine) {
        self.disconnect(eng);
    }

    /// Положительный ответ диалога (cpp:223): тот же `Disconnect`.
    pub fn dialog_positive(&mut self, eng: &mut dyn ConnectionEngine) {
        self.disconnect(eng);
    }

    /// `Disconnect()` (cpp:184-194).
    pub fn disconnect(&mut self, eng: &mut dyn ConnectionEngine) {
        if self.state == EState::Download {
            eng.client_cmd(true, "http_clear\n");
            self.state = EState::Connecting;
            self.handle_disconnect(eng);
        }
        eng.client_cmd(false, "cmd disconnect;endgame disconnect\n");
    }

    /// `HandleDisconnect()` (cpp:147-182).
    ///
    /// Квирки сохранены: ветка `STATE_CONSOLE` только сбрасывает состояние;
    /// при `STATE_DOWNLOAD`+`SOURCE_CREATEGAME` после навигации окно
    /// показывается снова и функция **возвращает раньше времени**
    /// (источник и текст не сбрасываются, хвост с `VidInit` не выполняется).
    pub fn handle_disconnect(&mut self, eng: &mut dyn ConnectionEngine) {
        if self.state == EState::None {
            return;
        }

        if self.state == EState::Console {
            self.state = EState::None;
            return;
        }

        if eng.ui_is_visible() && eng.is_current_window() {
            self.hide();
            if self.source != ESource::Console && self.state != EState::Menu {
                eng.close_menu();
                eng.set_active_menu(true);
                eng.main_menu();
                eng.server_browser_menu();
                if self.source == ESource::CreateGame {
                    eng.create_game_menu();
                }
                if self.state == EState::Download {
                    self.show();
                    return;
                }
                self.source = ESource::Console;
            }
        }

        let text = eng.localize("GameUI_Disconnected");
        self.set_common_text(&text);
        self.state = EState::None;
        self.vid_init(eng);
    }

    /// `_Init()` (cpp:196-248).
    pub fn init(&mut self, eng: &mut dyn ConnectionEngine) {
        self.i_flags |= QMF_DIALOG;

        self.background.force_color = true;
        self.background.color_base = UI_PROMPT_BG_COLOR;

        self.console_button.set_picture(DefaultBtns::Console);
        self.console_button.name = eng.localize("GameUI_Console");
        self.console_button.enable_transitions = false;

        self.disconnect_button.set_picture(DefaultBtns::Disconnect);
        self.disconnect_button.name = eng.localize("GameUI_GameMenu_Disconnect");
        self.disconnect_button.enable_transitions = false;

        let msg = eng.localize("Really disconnect?");
        self.dialog.set_message(&msg);
        let parent = self.name.clone();
        self.dialog.link(&parent);

        self.title.flags = QMF_INACTIVE | QMF_DROPSHADOW;
        self.title.alignment = QM_CENTER;

        self.skip_button.name = eng.localize("Skip");
        self.skip_button.command = Some((true, "http_skip\n".to_owned()));
        self.skip_button.enable_transitions = false;

        self.download_text.flags = QMF_INACTIVE;
        self.common_text_item.flags = QMF_INACTIVE;

        self.download_progress
            .link_cvar("scr_download", 0.0, 100.0, eng);

        self.items = vec![
            ItemKind::Background,
            ItemKind::ConsoleButton,
            ItemKind::DisconnectButton,
            ItemKind::DownloadProgress,
            ItemKind::CommonProgress,
            ItemKind::Title,
            ItemKind::SkipButton,
            ItemKind::DownloadText,
            ItemKind::CommonText,
        ];
    }

    /// `_VidInit()` (cpp:250-299). Вызывается из [`Self::handle_disconnect`]
    /// и из диспетчера команды; в C++ это `VidInit()` базы, который вдобавок
    /// пересчитывает позиции (`CalcPosition`/`CalcSizes` в конце `_VidInit`).
    pub fn vid_init(&mut self, eng: &mut dyn ConnectionEngine) {
        let dlg_h = if self.state == EState::Download {
            256
        } else {
            192
        };
        let dlg_y = 768 / 2 - dlg_h / 2;
        let mut cursor = dlg_h;

        self.rect
            .set_rect(dlg_x(eng.ui_static_width()) + 192, dlg_y, 640, dlg_h);
        let x_off = eng.ui_static_x_offset();
        let y_off = eng.ui_static_y_offset();
        self.rect.x += x_off;
        self.rect.y += y_off;

        self.title.set_char_size(QM_DEFAULTFONT);
        self.title.set_rect(0, 16, 640, 20);

        cursor -= 44;
        self.console_button
            .set_rect(188, cursor, UI_BUTTONS_WIDTH / 2, UI_BUTTONS_HEIGHT);
        self.disconnect_button
            .set_rect(338, cursor, UI_BUTTONS_WIDTH / 2, UI_BUTTONS_HEIGHT);

        if eng.get_cvar_float("developer") != 0.0 {
            self.console_button.hide();
        }

        cursor -= 30;
        self.common_progress.set_rect(20, cursor, 600, 20);

        cursor -= 50;
        self.common_text_item.set_char_size(QM_SMALLFONT);
        self.common_text_item.set_rect(20, cursor, 500, 40);

        if self.state == EState::Download {
            cursor -= 30;
            self.download_progress.show();
            self.download_progress.set_rect(20, cursor, 500, 20);
            self.skip_button
                .set_rect(540, cursor, UI_BUTTONS_WIDTH / 2, UI_BUTTONS_HEIGHT);
            self.skip_button.show();

            cursor -= 50;
            self.download_text.show();
            self.download_text.set_char_size(QM_SMALLFONT);
            self.download_text.set_rect(20, cursor, 500, 40);
        } else {
            self.download_progress.hide();
            self.skip_button.hide();
            self.download_text.hide();
        }

        eng.calc_position();
        eng.calc_sizes();
    }

    /// `DrawAnimation()` (cpp:301-305): анимации нет.
    pub fn draw_animation(&self) -> bool {
        true
    }

    /// `Draw()` (cpp:307-317): при активном клиенте (кроме `STATE_MENU`)
    /// или при `STATE_NONE` в вершине стека — сброс в `STATE_NONE`,
    /// `Hide()` и выход без заливки; иначе заливка на весь экран
    /// (полупрозрачная или непрозрачная при `STATE_NONE`) и отрисовка базы.
    pub fn draw(&mut self, eng: &mut dyn ConnectionEngine) {
        if (self.state != EState::Menu && eng.cl_is_active())
            || (self.state == EState::None && eng.is_current_window())
        {
            self.state = EState::None;
            self.hide();
            return;
        }
        let (w, h) = (eng.screen_width(), eng.screen_height());
        let color = if self.state == EState::None {
            0xFF00_0000
        } else {
            0x4000_0000
        };
        eng.fill_rect(0, 0, w, h, color);
        eng.draw_base_window();
    }
}

/// `UI_ConnectionProgress_f()` (cpp:320-392) — тело консольной команды
/// `menu_connectionprogress`. `args` — полный argv движка:
/// `args[0]` — имя команды, `args[1]` — подкоманда; отсутствующие
/// аргументы трактуются как `""`/`0` (в C++ это гарантировал движок).
///
/// Порядок веток и ранние `return` у `disconnect`/`dlend` (без хвостового
/// `VidInit`) сохранены; страж `STATE_CONSOLE` стоит после `disconnect`,
/// как в C++.
pub fn ui_connection_progress_f(
    win: &mut ConnectionProgress,
    args: &[&str],
    eng: &mut dyn ConnectionEngine,
) {
    let arg = |i: usize| args.get(i).copied().unwrap_or("");
    let cmd = arg(1);

    if cmd == "disconnect" {
        win.handle_disconnect(eng);
        return;
    }

    if win.state == EState::Console {
        return;
    }

    if cmd == "dl" {
        let file = arg(2).to_owned();
        let server = arg(3).to_owned();
        let current = c_atoi(arg(4));
        let total = c_atoi(arg(5));
        let comment = arg(6).to_owned();
        win.handle_download(&file, &server, current, total, &comment, eng);
    } else if cmd == "dlend" {
        win.state = EState::Connecting;
        win.handle_disconnect(eng);
        return;
    } else if cmd == "stufftext" {
        let progress = c_atof(arg(2));
        let text = arg(3).to_owned();
        win.handle_stufftext(progress, &text);
    } else if cmd == "precache" {
        win.handle_precache(eng);
    } else if cmd == "menu" {
        win.state = EState::Menu;
        win.source = ESource::ServerBrowser;
        if args.len() > 2 {
            let server = arg(2).to_owned();
            win.set_server(&server, eng);
        }
        let text = eng.localize("GameUI_EstablishingConnection");
        win.set_common_text(&text);
        win.show();
    } else if cmd == "localserver" {
        win.state = EState::Menu;
        win.source = ESource::CreateGame;
        win.set_server("", eng);
        let text = eng.localize("GameUI_StartingServer");
        win.set_common_text(&text);
        win.show();
    } else if cmd == "changelevel" {
        win.state = EState::Menu;
        let text = eng.localize("Changing level on server");
        win.set_common_text(&text);
        win.show();
    } else if cmd == "serverinfo" {
        if args.len() > 2 {
            let server = arg(2).to_owned();
            win.set_server(&server, eng);
        }
        win.state = EState::Connecting;
        let text = eng.localize("GameUI_ParseServerInfo");
        win.set_common_text(&text);
        win.show();
    }

    win.vid_init(eng);
}

// =====================================================================
// Тесты
// =====================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Debug, Default)]
    struct FakeEngine {
        events: Vec<String>,
        cvars: HashMap<String, f32>,
        localize_map: HashMap<String, String>,
        ui_visible: bool,
        is_current: bool,
        cl_active: bool,
        screen_w: i32,
        screen_h: i32,
        static_width: i32,
        x_offset: i32,
        y_offset: i32,
        need_map_list_update: bool,
        holder_key_result: bool,
    }

    impl FakeEngine {
        fn new() -> Self {
            Self {
                screen_w: 800,
                screen_h: 600,
                static_width: 1024,
                x_offset: 10,
                y_offset: 5,
                ..Self::default()
            }
        }
        fn count(&self, prefix: &str) -> usize {
            self.events.iter().filter(|e| e.starts_with(prefix)).count()
        }
        fn clear(&mut self) {
            self.events.clear();
        }
    }

    impl ConnectionEngine for FakeEngine {
        fn localize(&mut self, key: &str) -> String {
            self.localize_map
                .get(key)
                .cloned()
                .unwrap_or_else(|| key.to_owned())
        }
        fn get_cvar_float(&mut self, name: &str) -> f32 {
            *self.cvars.get(name).unwrap_or(&0.0)
        }
        fn cvar_register(&mut self, name: &str, default_value: &str, flags: i32) {
            self.events.push(format!(
                "cvar_register:{}:{}:{}",
                name, default_value, flags
            ));
            self.cvars
                .entry(name.to_owned())
                .or_insert_with(|| default_value.parse().unwrap_or(0.0));
        }
        fn client_cmd(&mut self, execute_now: bool, cmd: &str) {
            self.events
                .push(format!("client_cmd:{}:{:?}", execute_now, cmd));
        }
        fn play_local_sound(&mut self, name: &str) {
            self.events.push(format!("sound:{}", name));
        }
        fn key_set_dest_console(&mut self) {
            self.events.push("key_set_dest_console".to_owned());
        }
        fn ui_is_visible(&mut self) -> bool {
            self.ui_visible
        }
        fn is_current_window(&mut self) -> bool {
            self.is_current
        }
        fn close_menu(&mut self) {
            self.events.push("close_menu".to_owned());
        }
        fn set_active_menu(&mut self, active: bool) {
            self.events.push(format!("set_active_menu:{}", active));
        }
        fn main_menu(&mut self) {
            self.events.push("main_menu".to_owned());
        }
        fn server_browser_menu(&mut self) {
            self.events.push("server_browser_menu".to_owned());
        }
        fn create_game_menu(&mut self) {
            self.events.push("create_game_menu".to_owned());
        }
        fn cl_is_active(&mut self) -> bool {
            self.cl_active
        }
        fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32) {
            self.events
                .push(format!("fill_rect:{}:{}:{}:{}:{:#010x}", x, y, w, h, color));
        }
        fn draw_base_window(&mut self) {
            self.events.push("draw_base_window".to_owned());
        }
        fn screen_width(&mut self) -> i32 {
            self.screen_w
        }
        fn screen_height(&mut self) -> i32 {
            self.screen_h
        }
        fn ui_static_width(&mut self) -> i32 {
            self.static_width
        }
        fn ui_static_x_offset(&mut self) -> i32 {
            self.x_offset
        }
        fn ui_static_y_offset(&mut self) -> i32 {
            self.y_offset
        }
        fn set_need_map_list_update(&mut self, value: bool) {
            self.need_map_list_update = value;
            self.events.push(format!("need_map_list_update:{}", value));
        }
        fn calc_position(&mut self) {
            self.events.push("calc_position".to_owned());
        }
        fn calc_sizes(&mut self) {
            self.events.push("calc_sizes".to_owned());
        }
        fn items_holder_key_down(&mut self, key: i32) -> bool {
            self.events.push(format!("holder_key_down:{}", key));
            self.holder_key_result
        }
    }

    fn win(state: EState, source: ESource) -> ConnectionProgress {
        let mut w = ConnectionProgress::new();
        w.state = state;
        w.source = source;
        w
    }

    #[test]
    fn ctor_and_enum_values() {
        let w = ConnectionProgress::new();
        assert_eq!(w.name, "ConnectionProgress");
        assert_eq!(w.state, EState::None);
        assert_eq!(w.source, ESource::Console);
        assert!(w.title_string.is_empty());
        assert!(w.download_string.is_empty());
        assert!(w.common_string.is_empty());
        assert!(!w.visible);
        assert_eq!(EState::None as i32, 0);
        assert_eq!(EState::Menu as i32, 1);
        assert_eq!(EState::Download as i32, 2);
        assert_eq!(EState::Connecting as i32, 3);
        assert_eq!(EState::Console as i32, 4);
        assert_eq!(ESource::Console as i32, 0);
        assert_eq!(ESource::ServerBrowser as i32, 1);
        assert_eq!(ESource::CreateGame as i32, 2);
        assert_eq!(
            (TITLE_STRING_SIZE, DOWNLOAD_STRING_SIZE, COMMON_STRING_SIZE),
            (256, 512, 512)
        );
        assert!(w.draw_animation());
    }

    #[test]
    fn string_truncation_matches_cpp_buffers() {
        let mut w = ConnectionProgress::new();
        // SetCommonText: Q_strncpy(.., 512) -> максимум 511 символ.
        w.set_common_text(&"a".repeat(600));
        assert_eq!(w.common_string.len(), 511);
        w.set_common_text("short");
        assert_eq!(w.common_string, "short");

        // SetServer: snprintf(.., 255) -> максимум 254 символа.
        let mut eng = FakeEngine::new();
        w.source = ESource::ServerBrowser;
        w.set_server(&"s".repeat(300), &mut eng);
        assert_eq!(w.title_string.len(), 254);
        assert!(w.title_string.starts_with("GameUI_EstablishingConnection "));
        assert_eq!(w.common_progress.value(), 0.0);

        // HandleDownload common: snprintf(.., 511) -> максимум 510.
        let mut eng2 = FakeEngine::new();
        let mut w2 = ConnectionProgress::new();
        w2.handle_download("f", "srv", 0, 1, &"c".repeat(600), &mut eng2);
        assert_eq!(w2.common_string.len(), 510);
    }

    #[test]
    fn handle_precache_and_stufftext() {
        let mut eng = FakeEngine::new();
        eng.cvars.insert("scr_loading".to_owned(), 50.0);
        let mut w = ConnectionProgress::new();
        w.handle_precache(&mut eng);
        assert_eq!(w.common_string, "GameUI_PrecachingResources");
        assert_eq!(w.state, EState::Connecting);
        assert_eq!(w.common_progress.cvar_name(), Some("scr_loading"));
        assert_eq!(
            (w.common_progress.min(), w.common_progress.max()),
            (0.0, 100.0)
        );
        assert_eq!(w.common_progress.progress(&mut eng), 0.5);
        assert!(eng
            .events
            .contains(&"cvar_register:scr_loading:0:0".to_owned()));

        w.handle_stufftext(1.7, "loading");
        assert_eq!(w.common_string, "loading");
        assert_eq!(w.common_progress.value(), 1.0);
        assert!(!w.common_progress.has_cvar(), "SetValue сбрасывает cvar");
        assert_eq!(w.state, EState::Connecting);
        w.handle_stufftext(-2.0, "neg");
        assert_eq!(w.common_progress.value(), 0.0);
    }

    #[test]
    fn handle_download_bsp_flag_strings_and_formula() {
        let mut eng = FakeEngine::new();
        eng.cvars.insert("scr_download".to_owned(), 50.0);
        let mut w = ConnectionProgress::new();
        w.handle_download("maps/de_dust.bsp", "srv1", 1, 4, "bytes", &mut eng);
        assert!(eng.need_map_list_update);
        // Формат C++: "Downloading %s \nfrom %s" — пробел перед \n.
        assert_eq!(
            w.download_string,
            "Downloading maps/de_dust.bsp \nfrom srv1"
        );
        assert_eq!(w.common_string, "2 of 4 bytes");
        assert_eq!(w.state, EState::Download);
        // 1/4 + 0.01/4*50 = 0.25 + 0.125 = 0.375
        assert!((w.common_progress.value() - 0.375).abs() < 1e-6);

        let mut eng2 = FakeEngine::new();
        let mut w2 = ConnectionProgress::new();
        w2.handle_download("readme.txt", "srv", 0, 2, "", &mut eng2);
        assert!(!eng2.need_map_list_update, "без .bsp флаг не ставится");
        assert_eq!(w2.common_string, "1 of 2 ");

        // iTotal == 0: деление float -> inf/NaN как в C, кламп SetValue.
        let mut eng3 = FakeEngine::new();
        eng3.cvars.insert("scr_download".to_owned(), 10.0);
        let mut w3 = ConnectionProgress::new();
        w3.handle_download("f", "s", 1, 0, "c", &mut eng3);
        assert_eq!(w3.common_progress.value(), 1.0);
    }

    #[test]
    fn set_server_create_game_branch() {
        let mut eng = FakeEngine::new();
        let mut w = win(EState::Menu, ESource::CreateGame);
        w.common_progress.set_value(0.9);
        w.set_server("ignored", &mut eng);
        assert_eq!(w.title_string, "GameUI_StartingServer");
        assert_eq!(w.common_progress.value(), 0.0);

        let mut w2 = win(EState::Menu, ESource::ServerBrowser);
        w2.set_server("myserver", &mut eng);
        assert_eq!(w2.title_string, "GameUI_EstablishingConnection myserver");
    }

    #[test]
    fn key_down_escape_tilde_and_fallthrough() {
        let mut eng = FakeEngine::new();
        let mut w = ConnectionProgress::new();
        assert!(w.key_down(K_ESCAPE, &mut eng));
        assert!(w.dialog.shown);
        assert_eq!(eng.events, vec![format!("sound:{}", UI_SOUND_OUT)]);

        let mut eng = FakeEngine::new();
        let mut w = ConnectionProgress::new();
        assert!(w.key_down(b'~' as i32, &mut eng));
        assert_eq!(w.state, EState::Console);
        assert_eq!(w.source, ESource::Console);
        assert_eq!(
            eng.events,
            vec![
                "key_set_dest_console".to_owned(),
                "close_menu".to_owned(),
                "set_active_menu:false".to_owned(),
                format!("sound:{}", UI_SOUND_LAUNCH),
            ]
        );

        // 'A': HandleDisconnect, затем возврат базы (не true безусловно).
        let mut eng = FakeEngine::new();
        eng.holder_key_result = true;
        let mut w = win(EState::Connecting, ESource::Console);
        assert!(w.key_down(b'A' as i32, &mut eng));
        assert_eq!(w.state, EState::None);
        assert!(eng
            .events
            .contains(&format!("holder_key_down:{}", b'A' as i32)));

        let mut eng = FakeEngine::new();
        eng.holder_key_result = false;
        let mut w = ConnectionProgress::new();
        assert!(!w.key_down(b'x' as i32, &mut eng));
        assert_eq!(eng.events, vec![format!("holder_key_down:{}", b'x' as i32)]);
    }

    #[test]
    fn handle_disconnect_none_and_console_branches() {
        let mut eng = FakeEngine::new();
        let mut w = win(EState::None, ESource::ServerBrowser);
        w.set_common_text("keep");
        eng.clear();
        w.handle_disconnect(&mut eng);
        assert_eq!(w.common_string, "keep");
        assert_eq!(eng.count("calc_position"), 0);

        let mut w = win(EState::Console, ESource::ServerBrowser);
        w.handle_disconnect(&mut eng);
        assert_eq!(w.state, EState::None);
        assert_eq!(w.source, ESource::ServerBrowser, "источник не трогается");
        assert_eq!(eng.count("calc_position"), 0, "VidInit в этой ветке нет");
    }

    #[test]
    fn handle_disconnect_navigates_from_serverbrowser() {
        let mut eng = FakeEngine::new();
        eng.ui_visible = true;
        eng.is_current = true;
        let mut w = win(EState::Connecting, ESource::ServerBrowser);
        w.show();
        w.handle_disconnect(&mut eng);
        assert!(!w.visible, "Hide() в начале ветки");
        assert_eq!(w.source, ESource::Console);
        assert_eq!(w.state, EState::None);
        assert_eq!(w.common_string, "GameUI_Disconnected");
        assert_eq!(eng.count("calc_position"), 1);
        let nav: Vec<&str> = eng
            .events
            .iter()
            .filter(|e| {
                [
                    "close_menu",
                    "set_active_menu:true",
                    "main_menu",
                    "server_browser_menu",
                    "create_game_menu",
                ]
                .contains(&e.as_str())
            })
            .map(|s| s.as_str())
            .collect();
        assert_eq!(
            nav,
            vec![
                "close_menu",
                "set_active_menu:true",
                "main_menu",
                "server_browser_menu"
            ]
        );
    }

    #[test]
    fn handle_disconnect_download_create_game_early_return() {
        let mut eng = FakeEngine::new();
        eng.ui_visible = true;
        eng.is_current = true;
        let mut w = win(EState::Download, ESource::CreateGame);
        w.set_common_text("before");
        w.handle_disconnect(&mut eng);
        // После навигации окно снова показано; return до сброса состояния.
        assert!(w.visible);
        assert_eq!(w.state, EState::Download);
        assert_eq!(w.source, ESource::CreateGame);
        assert_eq!(w.common_string, "before");
        assert!(eng.events.contains(&"create_game_menu".to_owned()));
        assert_eq!(
            eng.count("calc_position"),
            0,
            "хвостовой VidInit не выполняется"
        );
    }

    #[test]
    fn handle_disconnect_skips_navigation_when_not_current_source_console_or_menu() {
        // Меню не видимо: навигации нет, но хвост (текст/состояние/VidInit) есть.
        let mut eng = FakeEngine::new();
        let mut w = win(EState::Connecting, ESource::ServerBrowser);
        w.handle_disconnect(&mut eng);
        assert_eq!(eng.count("close_menu"), 0);
        assert_eq!(w.state, EState::None);
        assert_eq!(w.common_string, "GameUI_Disconnected");
        assert_eq!(eng.count("calc_position"), 1);

        // SOURCE_CONSOLE: Hide() есть, навигации нет.
        let mut eng = FakeEngine::new();
        eng.ui_visible = true;
        eng.is_current = true;
        let mut w = win(EState::Connecting, ESource::Console);
        w.show();
        w.handle_disconnect(&mut eng);
        assert!(!w.visible);
        assert_eq!(eng.count("close_menu"), 0);

        // STATE_MENU: навигации нет даже для serverbrowser.
        let mut eng = FakeEngine::new();
        eng.ui_visible = true;
        eng.is_current = true;
        let mut w = win(EState::Menu, ESource::ServerBrowser);
        w.handle_disconnect(&mut eng);
        assert_eq!(eng.count("close_menu"), 0);
        assert_eq!(w.source, ESource::ServerBrowser);
        assert_eq!(w.state, EState::None);
    }

    #[test]
    fn disconnect_clears_http_only_in_download() {
        let mut eng = FakeEngine::new();
        let mut w = win(EState::Download, ESource::Console);
        w.disconnect(&mut eng);
        let cmds: Vec<&str> = eng
            .events
            .iter()
            .filter(|e| e.starts_with("client_cmd"))
            .map(|s| s.as_str())
            .collect();
        assert_eq!(
            cmds,
            vec![
                "client_cmd:true:\"http_clear\\n\"",
                "client_cmd:false:\"cmd disconnect;endgame disconnect\\n\""
            ]
        );
        // Внутри handle_disconnect состояние успело стать Connecting, затем None.
        assert_eq!(w.state, EState::None);

        let mut eng = FakeEngine::new();
        let mut w = win(EState::Connecting, ESource::Console);
        w.disconnect(&mut eng);
        assert_eq!(eng.count("client_cmd:true"), 0);
        assert_eq!(eng.count("client_cmd:false"), 1);
        assert_eq!(
            w.state,
            EState::Connecting,
            "без download состояние не трогается"
        );
    }

    #[test]
    fn init_sets_all_fields_and_item_order() {
        let mut eng = FakeEngine::new();
        let mut w = ConnectionProgress::new();
        w.init(&mut eng);
        assert_eq!(w.i_flags & QMF_DIALOG, QMF_DIALOG);
        assert!(w.background.force_color);
        assert_eq!(w.background.color_base, UI_PROMPT_BG_COLOR);
        assert_eq!(w.console_button.picture, Some(DefaultBtns::Console));
        assert_eq!(w.console_button.picture.unwrap().id(), PC_CONSOLE);
        assert_eq!(w.disconnect_button.picture.unwrap().id(), PC_DISCONNECT);
        assert_eq!(w.console_button.name, "GameUI_Console");
        assert_eq!(w.disconnect_button.name, "GameUI_GameMenu_Disconnect");
        assert!(!w.console_button.enable_transitions);
        assert!(!w.disconnect_button.enable_transitions);
        assert!(!w.skip_button.enable_transitions);
        assert_eq!(w.dialog.message, "Really disconnect?");
        assert!(w.dialog.linked);
        assert_eq!(w.dialog.parent_name, "ConnectionProgress");
        assert_eq!(w.title.flags, QMF_INACTIVE | QMF_DROPSHADOW);
        assert_eq!(w.title.alignment, QM_CENTER);
        assert_eq!(w.skip_button.name, "Skip");
        assert_eq!(
            w.skip_button.command,
            Some((true, "http_skip\n".to_owned()))
        );
        assert_eq!(w.download_text.flags, QMF_INACTIVE);
        assert_eq!(w.common_text_item.flags, QMF_INACTIVE);
        assert_eq!(w.download_progress.cvar_name(), Some("scr_download"));
        assert_eq!(
            (w.download_progress.min(), w.download_progress.max()),
            (0.0, 100.0)
        );
        assert!(eng
            .events
            .contains(&"cvar_register:scr_download:0:0".to_owned()));
        assert_eq!(
            w.items,
            vec![
                ItemKind::Background,
                ItemKind::ConsoleButton,
                ItemKind::DisconnectButton,
                ItemKind::DownloadProgress,
                ItemKind::CommonProgress,
                ItemKind::Title,
                ItemKind::SkipButton,
                ItemKind::DownloadText,
                ItemKind::CommonText,
            ]
        );
        w.skip_button_released(&mut eng);
        assert!(eng
            .events
            .contains(&"client_cmd:true:\"http_skip\\n\"".to_owned()));
    }

    #[test]
    fn vid_init_layout_connecting_192() {
        let mut eng = FakeEngine::new();
        let mut w = win(EState::Connecting, ESource::Console);
        w.vid_init(&mut eng);
        // width=1024: DLG_X=(1024-640)/2-192=0; rect.x=0+192+10, y=384-96+5.
        assert_eq!(w.rect, Rect::new(202, 293, 640, 192));
        assert_eq!(w.title.rect, Rect::new(0, 16, 640, 20));
        assert_eq!(w.title.char_size, QM_DEFAULTFONT);
        // cursor: 192-44=148 кнопки; -30=118 прогресс; -50=68 текст.
        assert_eq!(w.console_button.rect, Rect::new(188, 148, 120, 40));
        assert_eq!(w.disconnect_button.rect, Rect::new(338, 148, 120, 40));
        assert!(w.console_button.visible, "developer=0: кнопка не прячется");
        assert_eq!(w.common_progress.rect, Rect::new(20, 118, 600, 20));
        assert_eq!(w.common_text_item.rect, Rect::new(20, 68, 500, 40));
        assert_eq!(w.common_text_item.char_size, QM_SMALLFONT);
        assert!(!w.download_progress.visible);
        assert!(!w.skip_button.visible);
        assert!(!w.download_text.visible);
        assert_eq!(eng.count("calc_position"), 1);
        assert_eq!(eng.count("calc_sizes"), 1);
    }

    #[test]
    fn vid_init_layout_download_256_and_developer_hides_console() {
        let mut eng = FakeEngine::new();
        eng.cvars.insert("developer".to_owned(), 1.0);
        let mut w = win(EState::Download, ESource::Console);
        w.vid_init(&mut eng);
        // dlg_h=256: y=384-128+5=261; cursor 256-44=212; -30=182; -50=132;
        // download: -30=102 прогресс/skip; -50=52 текст.
        assert_eq!(w.rect, Rect::new(202, 261, 640, 256));
        assert_eq!(w.console_button.rect.y, 212);
        assert!(
            !w.console_button.visible,
            "developer!=0 прячет кнопку консоли"
        );
        assert_eq!(w.common_progress.rect, Rect::new(20, 182, 600, 20));
        assert_eq!(w.common_text_item.rect, Rect::new(20, 132, 500, 40));
        assert!(w.download_progress.visible);
        assert_eq!(w.download_progress.rect, Rect::new(20, 102, 500, 20));
        assert!(w.skip_button.visible);
        assert_eq!(w.skip_button.rect, Rect::new(540, 102, 120, 40));
        assert!(w.download_text.visible);
        assert_eq!(w.download_text.rect, Rect::new(20, 52, 500, 40));
        assert_eq!(w.download_text.char_size, QM_SMALLFONT);
    }

    #[test]
    fn dlg_x_formula() {
        assert_eq!(dlg_x(1024), 0);
        assert_eq!(dlg_x(640), -192);
        assert_eq!(dlg_x(800), -112);
    }

    #[test]
    fn draw_branches_and_fill_colors() {
        // STATE_MENU + активный клиент: заливка 0x40000000 и база.
        let mut eng = FakeEngine::new();
        eng.cl_active = true;
        let mut w = win(EState::Menu, ESource::Console);
        w.draw(&mut eng);
        assert_eq!(w.state, EState::Menu);
        assert!(eng
            .events
            .contains(&"fill_rect:0:0:800:600:0x40000000".to_owned()));
        assert!(eng.events.contains(&"draw_base_window".to_owned()));

        // Не MENU + активный клиент: сброс в NONE, Hide, без заливки.
        let mut eng = FakeEngine::new();
        eng.cl_active = true;
        let mut w = win(EState::Connecting, ESource::Console);
        w.show();
        w.draw(&mut eng);
        assert_eq!(w.state, EState::None);
        assert!(!w.visible);
        assert_eq!(eng.count("fill_rect"), 0);

        // NONE + текущий в стеке: то же.
        let mut eng = FakeEngine::new();
        eng.is_current = true;
        let mut w = win(EState::None, ESource::Console);
        w.show();
        w.draw(&mut eng);
        assert!(!w.visible);
        assert_eq!(eng.count("fill_rect"), 0);

        // NONE, не текущий, клиент неактивен: непрозрачная заливка.
        let mut eng = FakeEngine::new();
        let mut w = win(EState::None, ESource::Console);
        w.draw(&mut eng);
        assert!(eng
            .events
            .contains(&"fill_rect:0:0:800:600:0xff000000".to_owned()));
    }

    #[test]
    fn dispatch_disconnect_and_console_guard_early_returns() {
        // disconnect при STATE_CONSOLE: страж НЕ срабатывает (проверка раньше).
        let mut eng = FakeEngine::new();
        let mut w = win(EState::Console, ESource::Console);
        ui_connection_progress_f(&mut w, &["menu_connectionprogress", "disconnect"], &mut eng);
        assert_eq!(w.state, EState::None);
        assert_eq!(eng.count("calc_position"), 0, "ранний return без VidInit");

        // Остальные команды при STATE_CONSOLE игнорируются полностью.
        let mut eng = FakeEngine::new();
        let mut w = win(EState::Console, ESource::Console);
        ui_connection_progress_f(&mut w, &["menu_connectionprogress", "precache"], &mut eng);
        assert_eq!(w.state, EState::Console);
        assert_eq!(eng.count("calc_position"), 0);
        assert_eq!(eng.count("cvar_register"), 0);
    }

    #[test]
    fn dispatch_dl_dlend_stufftext_precache() {
        let mut eng = FakeEngine::new();
        eng.cvars.insert("scr_download".to_owned(), 50.0);
        let mut w = ConnectionProgress::new();
        ui_connection_progress_f(
            &mut w,
            &[
                "menu_connectionprogress",
                "dl",
                "m.bsp",
                "srv",
                "1",
                "4",
                "bytes",
            ],
            &mut eng,
        );
        assert_eq!(w.state, EState::Download);
        assert!(eng.need_map_list_update);
        assert!((w.common_progress.value() - 0.375).abs() < 1e-6);
        assert_eq!(eng.count("calc_position"), 1);

        // dlend: Connecting -> HandleDisconnect (ui не видимо) -> NONE, один VidInit.
        let mut eng = FakeEngine::new();
        let mut w = win(EState::Download, ESource::Console);
        ui_connection_progress_f(&mut w, &["menu_connectionprogress", "dlend"], &mut eng);
        assert_eq!(w.state, EState::None);
        assert_eq!(w.common_string, "GameUI_Disconnected");
        assert_eq!(eng.count("calc_position"), 1);

        let mut eng = FakeEngine::new();
        let mut w = ConnectionProgress::new();
        ui_connection_progress_f(
            &mut w,
            &["menu_connectionprogress", "stufftext", "0.5", "hello"],
            &mut eng,
        );
        assert_eq!(w.common_string, "hello");
        assert_eq!(w.common_progress.value(), 0.5);
        assert_eq!(w.state, EState::Connecting);

        let mut eng = FakeEngine::new();
        eng.cvars.insert("scr_loading".to_owned(), 25.0);
        let mut w = ConnectionProgress::new();
        ui_connection_progress_f(&mut w, &["menu_connectionprogress", "precache"], &mut eng);
        assert_eq!(w.common_progress.cvar_name(), Some("scr_loading"));
        assert_eq!(w.common_progress.progress(&mut eng), 0.25);
    }

    #[test]
    fn dispatch_menu_localserver_changelevel_serverinfo_and_unknown() {
        let mut eng = FakeEngine::new();
        let mut w = ConnectionProgress::new();
        ui_connection_progress_f(
            &mut w,
            &["menu_connectionprogress", "menu", "srv1"],
            &mut eng,
        );
        assert_eq!(w.state, EState::Menu);
        assert_eq!(w.source, ESource::ServerBrowser);
        assert_eq!(w.title_string, "GameUI_EstablishingConnection srv1");
        assert_eq!(w.common_string, "GameUI_EstablishingConnection");
        assert!(w.visible);
        assert_eq!(eng.count("calc_position"), 1);

        // menu без аргумента сервера: SetServer не вызывается.
        let mut eng = FakeEngine::new();
        let mut w = ConnectionProgress::new();
        ui_connection_progress_f(&mut w, &["menu_connectionprogress", "menu"], &mut eng);
        assert_eq!(w.title_string, "");
        assert_eq!(w.state, EState::Menu);

        let mut eng = FakeEngine::new();
        let mut w = ConnectionProgress::new();
        ui_connection_progress_f(
            &mut w,
            &["menu_connectionprogress", "localserver"],
            &mut eng,
        );
        assert_eq!(w.source, ESource::CreateGame);
        assert_eq!(w.title_string, "GameUI_StartingServer");
        assert_eq!(w.common_string, "GameUI_StartingServer");
        assert_eq!(w.state, EState::Menu);

        // changelevel не меняет источник.
        let mut eng = FakeEngine::new();
        let mut w = win(EState::Connecting, ESource::ServerBrowser);
        ui_connection_progress_f(
            &mut w,
            &["menu_connectionprogress", "changelevel"],
            &mut eng,
        );
        assert_eq!(w.source, ESource::ServerBrowser);
        assert_eq!(w.common_string, "Changing level on server");
        assert_eq!(w.state, EState::Menu);

        // serverinfo без argv[2]: только состояние/текст.
        let mut eng = FakeEngine::new();
        let mut w = ConnectionProgress::new();
        ui_connection_progress_f(&mut w, &["menu_connectionprogress", "serverinfo"], &mut eng);
        assert_eq!(w.state, EState::Connecting);
        assert_eq!(w.common_string, "GameUI_ParseServerInfo");
        assert_eq!(w.title_string, "");

        let mut eng = FakeEngine::new();
        let mut w = ConnectionProgress::new();
        w.set_server("old", &mut eng);
        ui_connection_progress_f(
            &mut w,
            &["menu_connectionprogress", "serverinfo", "new"],
            &mut eng,
        );
        assert_eq!(w.title_string, "GameUI_EstablishingConnection new");

        // Неизвестная подкоманда: только хвостовой VidInit.
        let mut eng = FakeEngine::new();
        let mut w = ConnectionProgress::new();
        ui_connection_progress_f(&mut w, &["menu_connectionprogress", "zzz"], &mut eng);
        assert_eq!(eng.count("calc_position"), 1);
        assert_eq!(w.state, EState::None);
    }

    #[test]
    fn c_atoi_atof_semantics() {
        assert_eq!(c_atoi("42"), 42);
        assert_eq!(c_atoi("  -17x"), -17);
        assert_eq!(c_atoi("+9"), 9);
        assert_eq!(c_atoi("abc"), 0);
        assert_eq!(c_atoi(""), 0);
        assert_eq!(c_atoi("-"), 0);

        assert_eq!(c_atof("0.5"), 0.5);
        assert_eq!(c_atof("  -1.25e2rest"), -125.0);
        assert_eq!(c_atof("3."), 3.0);
        assert_eq!(c_atof(".5"), 0.5);
        assert_eq!(c_atof("1e"), 1.0);
        assert_eq!(c_atof("abc"), 0.0);
        assert_eq!(c_atof(""), 0.0);
        assert_eq!(c_atof("-inf"), f32::NEG_INFINITY);
        assert!(c_atof("nan").is_nan());
    }

    #[test]
    fn constants_match_basemenu_cpp() {
        assert_eq!(UI_PROMPT_BG_COLOR, 0xFF38_3838);
        assert_eq!(UI_SOUND_OUT, "media/launch_dnmenu1.wav");
        assert_eq!(UI_SOUND_LAUNCH, "media/launch_select2.wav");
        assert_eq!(COMMAND_NAME, "menu_connectionprogress");
        assert_eq!((UI_BUTTONS_WIDTH, UI_BUTTONS_HEIGHT), (240, 40));
        assert_eq!((QMF_INACTIVE, QMF_DROPSHADOW, QMF_DIALOG), (4, 16, 4096));
        assert_eq!((QM_DEFAULTFONT, QM_SMALLFONT), (0, 1));
    }
}
