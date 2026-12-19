//! Порт `xash3d/mainui/menus/TouchButtons.cpp` (573 строки) —
//! `CMenuTouchButtons`: редактор тач-кнопок (`menu_touchbuttons`).
//!
//! Логика перенесена REAL: модель списка кнопок (`AddButtonToList` с гейтом
//! `gettingList`, `Q_strncpy`-обрезка в поля `[128]`, счётчик `m_iCount` из
//! `CStringArrayModel`), `Update` модели (`ClientCmd(TRUE,"")` +
//! `touch_list\n`), заполнение полей из выбранной строки `UpdateFields`
//! (цвета R/G/B/A в слайдеры, биты флагов в чекбоксы, текстура через
//! `PIC_Load` кроме пустой/`#...`), упаковка цвета `CMenuColor::Draw`,
//! превью `CMenuButtonPreview::Draw` (рамка `0xFFC0C0C0`/`0xFF808080`,
//! `PIC_Set` + additive/trans), `DeleteButton`/`ResetButtons`,
//! взаимоисключение SP/MP (`UpdateSP`/`UpdateMP`), `SaveButton`
//! (новая кнопка — `touch_addbutton`+`setflags`+`setcolor`, существующая —
//! `settexture`+`setcommand`+`setflags`+`setcolor`, команда экранируется
//! `Com_EscapeCommand(...,256)`), `BitMaskCb` чекбоксов
//! (`hide`/`additive`/`lock`/`precision`), диалог выбора текстуры
//! (7 паттернов, последний не заполнен — как в оригинале), `_Init`
//! (имена/статусы/картинки/маски/extra-команды Done/Cancel, порядок
//! `AddItem`), `_VidInit` (все координаты/прямоугольники, `fields_w`
//! с полом 205, `sliders_x = width-344`), `UI_TouchButtons_Precache/Menu/
//! GetButtonList` и stub-ветка `XASH_DISABLE_FWGS_EXTENSIONS`.
//!
//! Интегратору: всё движковое/фреймворковое — локальные минимальные типы
//! и трейт, помечены `dedup` (реальные живут в `engine/menu_int.h`,
//! `engine/mobility_int.h`, `mainui/BaseMenu.h`, `mainui/Primitive.h`,
//! `mainui/controls/{PicButton,Slider,Field,CheckBox,Table,
//! YesNoMessageBox,StringArrayModel,Bitmap}.h`, `mainui/menus/FileDialog.cpp`,
//! `mainui/Utils.cpp`): [`TouchButtonsEngine`], [`HIMAGE`], [`Point`]/[`Size`]/
//! [`Rect`], виджеты-состояния (`PicButtonState`/`SliderState`/
//! `CheckBoxState`/`FieldState`/`TableState`), [`FileDialogState`],
//! [`YesNoMessageBoxState`], `uiStatic.width` (параметр `vid_init`),
//! `L(...)` (строки хранятся как есть, ключи вида `GameUI_Save` не резолвятся).

#![allow(non_camel_case_types, non_snake_case, dead_code)]

/// dedup: `HIMAGE` = `int` (`engine/menu_int.h:23`).
pub type HIMAGE = i32;

// ===================== dedup: константы движка/меню =====================

/// dedup: `ART_BANNER` (`TouchButtons.cpp:33`).
pub const ART_BANNER: &str = "gfx/shell/head_touch_buttons";
/// dedup: `UI_MAXGAMES = 1024` (`BaseMenu.h:37`), слотов в модели.
pub const UI_MAXGAMES: usize = 1024;
/// dedup: размер `selectedName[256]`.
pub const SELECTED_NAME_CAP: usize = 256;
/// dedup: размеры полей записи модели `char[128]` (`TouchButtons.cpp:108-110`).
pub const ENTRY_FIELD_CAP: usize = 128;

/// dedup: `TOUCH_FL_HIDE = 1<<0` (`mobility_int.h:28`).
pub const TOUCH_FL_HIDE: u32 = 1 << 0;
/// dedup: `TOUCH_FL_NOEDIT = 1<<1` (`mobility_int.h:29`).
pub const TOUCH_FL_NOEDIT: u32 = 1 << 1;
/// dedup: `TOUCH_FL_CLIENT = 1<<2` (`mobility_int.h:30`).
pub const TOUCH_FL_CLIENT: u32 = 1 << 2;
/// dedup: `TOUCH_FL_MP = 1<<3` (`mobility_int.h:31`).
pub const TOUCH_FL_MP: u32 = 1 << 3;
/// dedup: `TOUCH_FL_SP = 1<<4` (`mobility_int.h:32`).
pub const TOUCH_FL_SP: u32 = 1 << 4;
/// dedup: `TOUCH_FL_DEF_SHOW = 1<<5` (`mobility_int.h:33`).
pub const TOUCH_FL_DEF_SHOW: u32 = 1 << 5;
/// dedup: `TOUCH_FL_DEF_HIDE = 1<<6` (`mobility_int.h:34`).
pub const TOUCH_FL_DEF_HIDE: u32 = 1 << 6;
/// dedup: `TOUCH_FL_DRAW_ADDITIVE = 1<<7` (`mobility_int.h:35`).
pub const TOUCH_FL_DRAW_ADDITIVE: u32 = 1 << 7;
/// dedup: `TOUCH_FL_STROKE = 1<<8` (`mobility_int.h:36`).
pub const TOUCH_FL_STROKE: u32 = 1 << 8;
/// dedup: `TOUCH_FL_PRECISION = 1<<9` (`mobility_int.h:37`).
pub const TOUCH_FL_PRECISION: u32 = 1 << 9;

/// dedup: `PC_CANCEL = 14` (`BtnsBMPTable.h:35`, индекс в таблице пик-бампов).
pub const PC_CANCEL: i32 = 14;
/// dedup: `PC_DONE = 19` (`BtnsBMPTable.h:40`).
pub const PC_DONE: i32 = 19;
/// dedup: `PC_DELETE = 27` (`BtnsBMPTable.h:48`).
pub const PC_DELETE: i32 = 27;

/// dedup: `QM_RIGHT = BIT(3)` (`Primitive.h:79`).
pub const QM_RIGHT: u32 = 1 << 3;
/// dedup: `QM_PULSEIFFOCUS = 2` (`Primitive.h:91`).
pub const QM_PULSEIFFOCUS: u32 = 2;

// ===================== dedup: минимальные типы геометрии =====================

pub use xtypes::{Point, Size, Rect};

// ===================== dedup: трейт движка =====================

/// dedup: движковые/фреймворковые операции меню (реально — `EngFuncs::*`,
/// `UI_FillRect`, `CMenuFramework::Show/Hide`, `UI_FileDialog_Menu`,
/// `UI_TouchEdit_Menu`). `client_cmd(execute, cmd)` = `EngFuncs::ClientCmd`:
/// `execute=true` — `TRUE` (немедленно выполнить Cbuf), `false` — `0`.
/// Синхронный в C++ колбэк `touch_list` -> [`ButtonListModel::add_button_to_list`]
/// интегратор маршрутизирует в глобальный `uiTouchButtons` сам (см. NEEDS).
pub trait TouchButtonsEngine {
    fn client_cmd(&mut self, execute: bool, cmd: &str);
    fn pic_load(&mut self, path: &str) -> HIMAGE;
    fn pic_set(&mut self, tex: HIMAGE, r: i32, g: i32, b: i32, a: i32);
    fn pic_draw_trans(&mut self, x: i32, y: i32, w: i32, h: i32);
    fn pic_draw_additive(&mut self, x: i32, y: i32, w: i32, h: i32);
    /// dedup: `UI_FillRect(x, y, w, h, color)`.
    fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32);
    /// dedup: `CMenuFramework::Show()` этого меню.
    fn show_menu(&mut self);
    /// dedup: `CMenuBaseItem::Parent()->Hide()` (`ExitMenuCb`).
    fn hide_menu(&mut self);
    /// dedup: `UI_FileDialog_Menu()` с заполненной глобалкой.
    fn open_file_dialog(&mut self, dialog: &FileDialogState);
    /// dedup: `UI_TouchEdit_Menu()` (кнопка Editor).
    fn open_touch_editor(&mut self);
    /// dedup: `EngFuncs::GetCvarFloat(name)` (нужен для `cmd_scripting`).
    fn get_cvar_float(&self, name: &str) -> f32;
}

/// dedup: `Com_EscapeCommand` (`Utils.cpp:601-625`) — REAL-вставка `\`
/// перед `"` и удвоение `$`, когда `scripting` (`(int)cmd_scripting != 0`),
/// с учётом бюджета `len` ровно как в C (проверка `len > 1` на входе
/// очередного символа; вложения внутри итерации могут увести `len` в 0,
/// но текущий символ дописывается).
pub fn com_escape_command(old: &str, len: usize, scripting: bool) -> String {
    let mut out = String::new();
    let mut remaining: i64 = len as i64;
    for c in old.chars() {
        if remaining <= 1 {
            break;
        }
        if c == '"' {
            out.push('\\');
            remaining -= 1;
        }
        if scripting && c == '$' {
            out.push('$');
            remaining -= 1;
        }
        out.push(c);
        remaining -= 1;
    }
    out
}

/// dedup: `Q_strncpy(dst, src, sizeof dst)` для `char[cap]` — не более
/// `cap-1` символов (здесь — по символам; для путей/команд ASCII то же).
fn q_strncpy_into(dst: &mut String, src: &str, cap: usize) {
    *dst = src.chars().take(cap.saturating_sub(1)).collect();
}

// ===================== dedup: виджеты-состояния =====================

/// dedup: картинка `CMenuPicButton` — индекс `EDefaultBtns` или путь строкой.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Picture {
    #[default]
    None,
    Index(i32),
    Path(String),
}

/// dedup: `CMenuPicButton` (только используемые здесь поля; `onReleased`
/// представлено [`PicButtonState::action`] + `extra` = `onReleased.pExtra`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PicButtonState {
    pub name: String,
    pub status: String,
    pub picture: Picture,
    pub rect: Rect,
    pub extra: String,
    pub action: PicButtonAction,
}

/// dedup: привязки `onReleased` из `_Init`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PicButtonAction {
    #[default]
    None,
    /// `ExitMenuCb` с `pExtra` = команда выхода (`touch_writeconfig\n` и т.п.).
    ExitMenuCb,
    SaveButton,
    OpenFileDialog,
    TouchEditMenu,
    ResetMsgBox,
    RemoveMsgBox,
}
impl PicButtonState {
    pub fn set_name_and_status(&mut self, name: &str, status: &str) {
        self.name = name.to_string();
        self.status = status.to_string();
    }
    pub fn set_picture(&mut self, picture: Picture) {
        self.picture = picture;
    }
    pub fn set_coord(&mut self, x: i32, y: i32) {
        self.rect.set_coord(Point::new(x, y));
    }
    pub fn set_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.rect.set(x, y, w, h);
    }
}

/// dedup: `CMenuSlider` (`Slider.h`): `Setup(min,max,range)`,
/// `SetCurrentValue` с клампом в `[min,max]`, `GetCurrentValue() -> f32`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SliderState {
    pub name: &'static str,
    pub status: &'static str,
    pub focus_animation: u32,
    pub min_value: f32,
    pub max_value: f32,
    pub range: f32,
    pub cur_value: f32,
    pub rect: Rect,
}
impl SliderState {
    pub const fn new() -> Self {
        Self {
            name: "",
            status: "",
            focus_animation: 0,
            min_value: 0.0,
            max_value: 0.0,
            range: 0.0,
            cur_value: 0.0,
            rect: Rect::new(0, 0, 0, 0),
        }
    }
    pub fn setup(&mut self, min_value: f32, max_value: f32, range: f32) {
        self.min_value = min_value;
        self.max_value = max_value;
        self.range = range;
    }
    pub fn set_current_value(&mut self, cur_value: f32) {
        self.cur_value = if cur_value > self.max_value {
            self.max_value
        } else if cur_value < self.min_value {
            self.min_value
        } else {
            cur_value
        };
    }
    pub fn get_current_value(&self) -> f32 {
        self.cur_value
    }
    /// C: `(uint)GetCurrentValue()` — усечение float в целое.
    pub fn as_u32(&self) -> u32 {
        self.cur_value as u32
    }
    pub fn set_coord(&mut self, x: i32, y: i32) {
        self.rect.set_coord(Point::new(x, y));
    }
}

/// dedup: `CMenuCheckBox` (`CheckBox.h`): `bChecked`, `iMask`, `bInvertMask`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CheckBoxState {
    pub name: String,
    pub status: String,
    pub checked: bool,
    pub mask: u32,
    pub invert_mask: bool,
    pub rect: Rect,
}
impl CheckBoxState {
    pub fn set_name_and_status(&mut self, name: &str, status: &str) {
        self.name = name.to_string();
        self.status = status.to_string();
    }
    pub fn set_coord(&mut self, x: i32, y: i32) {
        self.rect.set_coord(Point::new(x, y));
    }
}

/// dedup: `CMenuCheckBox::BitMaskCb` (`CheckBox.h:65-77`), REAL:
/// `if (!bInvertMask == bChecked) *flags |= iMask; else *flags &= ~iMask;`
/// (`pExtra` — указатель на `curflags`).
pub fn bit_mask_cb(flags: &mut i32, mask: u32, checked: bool, invert_mask: bool) {
    if (!invert_mask) == checked {
        *flags |= mask as i32;
    } else {
        *flags &= !(mask as i32);
    }
}

/// dedup: `CMenuField` (`Field.h`): буфер с `iMaxLength`, `Clear()`,
/// `SetBuffer`/`GetBuffer`, `eTextAlignment`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FieldState {
    pub name: String,
    pub buffer: String,
    pub max_length: usize,
    pub text_alignment: u32,
}
impl FieldState {
    pub fn set_buffer(&mut self, s: &str) {
        if self.max_length > 0 {
            self.buffer = s.chars().take(self.max_length).collect();
        } else {
            self.buffer = s.to_string();
        }
    }
    pub fn get_buffer(&self) -> &str {
        &self.buffer
    }
    pub fn clear(&mut self) {
        self.buffer.clear();
    }
    // Геометрия полей в C++ — `m_scPos/m_scSize` базового айтема; здесь
    // хранится в `*_rect` полях `CMenuTouchButtons` (см. `_VidInit`).
}

/// dedup: `CMenuTable` (только индекс выбора и геометрия; модель — [`ButtonListModel`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TableState {
    pub rect: Rect,
    pub current_index: usize,
}
impl TableState {
    pub fn get_current_index(&self) -> usize {
        self.current_index
    }
    pub fn set_current_index(&mut self, i: usize) {
        self.current_index = i;
    }
    pub fn set_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.rect.set(x, y, w, h);
    }
}

/// dedup: `CBitmap`/`background` фреймворка (геометрию ставит интегратор).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BackgroundState {
    pub rect: Rect,
}

/// dedup: `CBitmap banner` из `CMenuFramework`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BannerState {
    pub picture: String,
    pub rect: Rect,
}
impl BannerState {
    pub fn set_picture(&mut self, path: &str) {
        self.picture = path.to_string();
    }
    pub fn set_coord(&mut self, x: i32, y: i32) {
        self.rect.set_coord(Point::new(x, y));
    }
}

/// dedup: вложенный `CMenuColor` (рисует прямоугольник цветом слайдеров).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ColorPreviewState {
    pub rect: Rect,
}

/// dedup: вложенный `CMenuButtonPreview` (рамка + текстура кнопки).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ButtonPreviewState {
    pub rect: Rect,
    pub texture_id: HIMAGE,
}

/// dedup: `uiFileDialogGlobal_t` (`FileDialog.cpp:31`, `menus/FileDialog.h`):
/// паттерны, `preview`, `valid`, результат выбора.
#[derive(Debug, Clone, PartialEq)]
pub struct FileDialogState {
    pub npatterns: usize,
    pub patterns: [String; 7],
    pub preview: bool,
    pub valid: bool,
    pub result: String,
}
impl Default for FileDialogState {
    fn default() -> Self {
        Self {
            npatterns: 0,
            patterns: std::array::from_fn(|_| String::new()),
            preview: false,
            valid: false,
            result: String::new(),
        }
    }
}

/// dedup: `CMenuYesNoMessageBox` — сообщение, видимость, положительный
/// колбэк (здесь enum вместо указателя на метод).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MsgBoxAction {
    #[default]
    None,
    DeleteButton,
    ResetButtons,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct YesNoMessageBoxState {
    pub message: String,
    pub visible: bool,
    pub on_positive: MsgBoxAction,
    pub linked: bool,
}
impl YesNoMessageBoxState {
    pub fn set_message(&mut self, msg: &str) {
        self.message = msg.to_string();
    }
    pub fn link(&mut self) {
        self.linked = true;
    }
    pub fn show(&mut self) {
        self.visible = true;
    }
    pub fn hide(&mut self) {
        self.visible = false;
    }
}

// ===================== модель списка кнопок =====================

/// REAL: запись `CButtonListModel::buttons[i]` (`TouchButtons.cpp:106-113`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TouchButtonEntry {
    pub name: String,
    pub texture: String,
    pub command: String,
    pub colors: [u8; 4],
    pub flags: i32,
}

/// REAL: `CButtonListModel : CStringArrayModel` (`TouchButtons.cpp:98-117`).
/// Фиксированный массив на `UI_MAXGAMES` слотов (как `buttons[UI_MAXGAMES]`
/// в C — протухшие слоты за `count` сохраняются между `Update`), `m_iCount`.
#[derive(Debug, Clone, PartialEq)]
pub struct ButtonListModel {
    pub buttons: [TouchButtonEntry; UI_MAXGAMES],
    pub count: usize,
    pub getting_list: bool,
    pub initialized: bool,
}
impl Default for ButtonListModel {
    fn default() -> Self {
        Self::new()
    }
}
impl ButtonListModel {
    pub fn new() -> Self {
        Self {
            buttons: std::array::from_fn(|_| TouchButtonEntry::default()),
            count: 0,
            getting_list: false,
            initialized: false,
        }
    }
    /// Количество строк для `CStringArrayModel` (`m_iCount`).
    pub fn len(&self) -> usize {
        self.count
    }
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }
    /// REAL (`TouchButtons.cpp:127-139`): молча выходит без `gettingList`;
    /// иначе `i = m_iCount++`, `Q_strncpy` в `[128]`, цвета/флаги копируются.
    /// Отличие: при `count >= UI_MAXGAMES` в C — выход за массив (UB);
    /// здесь запись игнорируется.
    pub fn add_button_to_list(
        &mut self,
        name: &str,
        texture: &str,
        command: &str,
        color: &[u8; 4],
        flags: i32,
    ) {
        if !self.getting_list {
            return;
        }
        if self.count >= UI_MAXGAMES {
            return;
        }
        let i = self.count;
        self.count += 1;
        q_strncpy_into(&mut self.buttons[i].name, name, ENTRY_FIELD_CAP);
        q_strncpy_into(&mut self.buttons[i].texture, texture, ENTRY_FIELD_CAP);
        q_strncpy_into(&mut self.buttons[i].command, command, ENTRY_FIELD_CAP);
        self.buttons[i].colors = *color;
        self.buttons[i].flags = flags;
    }

    /// REAL (`TouchButtons.cpp:148-160`): без `initialized` — no-op; иначе
    /// `m_iCount = 0`, `ClientCmd(TRUE, "")`, `gettingList = true`,
    /// `ClientCmd(TRUE, "touch_list\n")`, `gettingList = false`.
    /// Колбэки `AddTouchButtonToList` во время второй команды маршрутизирует
    /// интегратор (см. NEEDS); вручную их можно дёргать между фазами.
    pub fn update<E: TouchButtonsEngine>(&mut self, engine: &mut E) {
        if !self.initialized {
            return;
        }
        self.count = 0;
        engine.client_cmd(true, "");
        self.getting_list = true;
        engine.client_cmd(true, "touch_list\n");
        self.getting_list = false;
    }
}

/// dedup: `CStringArrayModel` строки для таблицы — `(name, texture, command)`
/// из записи; пусто за пределами `count` (сама C++-таблица читает массив).
impl ButtonListModel {
    pub fn row_strings(&self, i: usize) -> Option<(&str, &str, &str)> {
        let e = self.buttons.get(i)?;
        Some((&e.name, &e.texture, &e.command))
    }
}

// ===================== меню =====================

/// REAL: `CMenuTouchButtons : CMenuFramework` (`TouchButtons.cpp:35-122`).
/// Поля виджетов публичны (в C++ часть private, но интегратору удобнее).
#[derive(Debug, Clone, PartialEq)]
pub struct CMenuTouchButtons {
    pub textureid: HIMAGE,
    pub selected_name: String,
    pub curflags: i32,

    pub background: BackgroundState,
    pub banner: BannerState,

    pub done: PicButtonState,
    pub cancel: PicButtonState,
    pub reset: PicButtonState,
    pub remove: PicButtonState,
    pub save: PicButtonState,
    pub select: PicButtonState,
    pub editor: PicButtonState,

    pub red: SliderState,
    pub green: SliderState,
    pub blue: SliderState,
    pub alpha: SliderState,

    pub hide: CheckBoxState,
    pub sp: CheckBoxState,
    pub mp: CheckBoxState,
    pub lock: CheckBoxState,
    pub additive: CheckBoxState,
    pub precision: CheckBoxState,

    pub command: FieldState,
    pub texture: FieldState,
    pub name: FieldState,
    /// Геометрия полей (`FieldState` из dedup без rect) — из `_VidInit`.
    pub command_rect: Rect,
    pub texture_rect: Rect,
    pub name_rect: Rect,

    pub color: ColorPreviewState,
    pub preview: ButtonPreviewState,

    pub model: ButtonListModel,
    pub button_list: TableState,

    pub msg_box: YesNoMessageBoxState,
    pub file_dialog: FileDialogState,

    /// Порядок `AddItem(...)` из `_Init` (имена айтемов, для интегратора/тестов).
    pub items: Vec<&'static str>,
    pub shown: bool,
}

impl Default for CMenuTouchButtons {
    fn default() -> Self {
        Self::new()
    }
}

impl CMenuTouchButtons {
    /// REAL: конструктор `CMenuFramework("CMenuTouchButtons")` — только
    /// дефолтные состояния виджетов; вся настройка — в [`Self::init`] (`_Init`).
    pub fn new() -> Self {
        Self {
            textureid: 0,
            selected_name: String::new(),
            curflags: 0,
            background: BackgroundState::default(),
            banner: BannerState::default(),
            done: PicButtonState::default(),
            cancel: PicButtonState::default(),
            reset: PicButtonState::default(),
            remove: PicButtonState::default(),
            save: PicButtonState::default(),
            select: PicButtonState::default(),
            editor: PicButtonState::default(),
            red: SliderState::new(),
            green: SliderState::new(),
            blue: SliderState::new(),
            alpha: SliderState::new(),
            hide: CheckBoxState::default(),
            sp: CheckBoxState::default(),
            mp: CheckBoxState::default(),
            lock: CheckBoxState::default(),
            additive: CheckBoxState::default(),
            precision: CheckBoxState::default(),
            command: FieldState::default(),
            texture: FieldState::default(),
            name: FieldState::default(),
            command_rect: Rect::default(),
            texture_rect: Rect::default(),
            name_rect: Rect::default(),
            color: ColorPreviewState::default(),
            preview: ButtonPreviewState::default(),
            model: ButtonListModel::new(),
            button_list: TableState::default(),
            msg_box: YesNoMessageBoxState::default(),
            file_dialog: FileDialogState::default(),
            items: Vec::new(),
            shown: false,
        }
    }

    // ---------- модель / engine-колбэк ----------

    /// REAL: `AddTouchButtonToList` (`TouchButtons.cpp:142-145`) —
    /// движковый колбэк во время `touch_list`, пишет в модель синглтона.
    pub fn add_touch_button_to_list(
        &mut self,
        name: &str,
        texture: &str,
        command: &str,
        color: &[u8; 4],
        flags: i32,
    ) {
        self.model.add_button_to_list(name, texture, command, color, flags);
    }

    /// REAL: `CButtonListModel::Update()` через поле `model`.
    pub fn model_update<E: TouchButtonsEngine>(&mut self, engine: &mut E) {
        self.model.update(engine);
    }

    // ---------- отрисовка вложенных айтемов ----------

    /// REAL: `CMenuColor::Draw` (`TouchButtons.cpp:162-172`):
    /// `blue | green<<8 | red<<16 | alpha<<24`, `UI_FillRect(m_scPos, m_scSize, color)`.
    pub fn draw_color<E: TouchButtonsEngine>(&self, engine: &mut E) {
        let color: u32 = self.blue.as_u32()
            | (self.green.as_u32() << 8)
            | (self.red.as_u32() << 16)
            | (self.alpha.as_u32() << 24);
        engine.fill_rect(
            self.color.rect.pt.x,
            self.color.rect.pt.y,
            self.color.rect.sz.w,
            self.color.rect.sz.h,
            color,
        );
    }

    /// REAL: `CMenuButtonPreview::Draw` (`TouchButtons.cpp:174-194`):
    /// рамка `0xFFC0C0C0` на 2px наружу, заливка `0xFF808080`,
    /// `PIC_Set(textureId, r, g, b, a)`, additive- или trans-рисование.
    pub fn draw_preview<E: TouchButtonsEngine>(&self, engine: &mut E) {
        let (x, y, w, h) = (
            self.preview.rect.pt.x,
            self.preview.rect.pt.y,
            self.preview.rect.sz.w,
            self.preview.rect.sz.h,
        );
        engine.fill_rect(x - 2, y - 2, w + 4, h + 4, 0xFFC0C0C0);
        engine.fill_rect(x, y, w, h, 0xFF808080);
        engine.pic_set(
            self.preview.texture_id,
            self.red.get_current_value() as i32,
            self.green.get_current_value() as i32,
            self.blue.get_current_value() as i32,
            self.alpha.get_current_value() as i32,
        );
        if self.additive.checked {
            engine.pic_draw_additive(x, y, w, h);
        } else {
            engine.pic_draw_trans(x, y, w, h);
        }
    }

    // ---------- действия ----------

    /// REAL: `DeleteButton` (`TouchButtons.cpp:196-202`).
    pub fn delete_button<E: TouchButtonsEngine>(&mut self, engine: &mut E) {
        let cmd = format!("touch_removebutton \"{}\"\n", self.selected_name);
        engine.client_cmd(true, &cmd);
        self.model.update(engine);
    }

    /// REAL: `ResetButtons` (`TouchButtons.cpp:204-209`).
    pub fn reset_buttons<E: TouchButtonsEngine>(&mut self, engine: &mut E) {
        engine.client_cmd(false, "touch_removeall\n");
        engine.client_cmd(true, "touch_loaddefaults\n");
        self.model.update(engine);
    }

    /// REAL: `UpdateFields` (`TouchButtons.cpp:211-234`). В C++ индекс берётся
    /// из таблицы напрямую (`buttons[i]`, i=0 при пустом списке — нулии
    /// из статической инициализации); здесь — тот же фиксированный массив,
    /// поэтому запись для любого `i < UI_MAXGAMES` существует (пустая, если
    /// список ещё не заполнялся). Индекс вне массива трактуется как пустая
    /// запись (в C++ это было бы UB).
    pub fn update_fields<E: TouchButtonsEngine>(&mut self, engine: &mut E) {
        let i = self.button_list.get_current_index();
        let entry = self
            .model
            .buttons
            .get(i)
            .cloned()
            .unwrap_or_default();

        q_strncpy_into(&mut self.selected_name, &entry.name, SELECTED_NAME_CAP);
        self.red.set_current_value(entry.colors[0] as f32);
        self.green.set_current_value(entry.colors[1] as f32);
        self.blue.set_current_value(entry.colors[2] as f32);
        self.alpha.set_current_value(entry.colors[3] as f32);

        self.curflags = entry.flags;
        self.mp.checked = self.curflags as u32 & TOUCH_FL_MP != 0;
        self.sp.checked = self.curflags as u32 & TOUCH_FL_SP != 0;
        self.lock.checked = self.curflags as u32 & TOUCH_FL_NOEDIT != 0;
        self.hide.checked = self.curflags as u32 & TOUCH_FL_HIDE != 0;
        self.additive.checked = self.curflags as u32 & TOUCH_FL_DRAW_ADDITIVE != 0;
        self.precision.checked = self.curflags as u32 & TOUCH_FL_PRECISION != 0;

        self.name.clear();
        self.texture.set_buffer(&entry.texture);
        let texture_buf = self.texture.get_buffer().to_string();
        self.update_texture_with(&texture_buf, engine);

        self.command.set_buffer(&entry.command);
    }

    /// REAL: `OpenFileDialog` (`TouchButtons.cpp:236-252`).
    /// Баг оригинала сохранён: `npatterns = 7`, заполнены только `[0..6)`.
    pub fn open_file_dialog<E: TouchButtonsEngine>(&mut self, engine: &mut E) {
        self.file_dialog.npatterns = 7;
        self.file_dialog.patterns[0] = "touch/*.tga".to_string();
        self.file_dialog.patterns[1] = "touch_default/*.tga".to_string();
        self.file_dialog.patterns[2] = "gfx/touch/*".to_string();
        self.file_dialog.patterns[3] = "gfx/vgui/*".to_string();
        self.file_dialog.patterns[4] = "gfx/shell/*".to_string();
        self.file_dialog.patterns[5] = "*.tga".to_string();
        self.file_dialog.preview = true;
        self.file_dialog.valid = true;
        let dialog = self.file_dialog.clone();
        engine.open_file_dialog(&dialog);
    }

    /// REAL: `UpdateTexture` (`TouchButtons.cpp:254-261`): пустой буфер или
    /// `#...` (цвет/подпись) -> `textureId = 0`, иначе `PIC_Load(buf)`.
    pub fn update_texture<E: TouchButtonsEngine>(&mut self, engine: &mut E) {
        let buf = self.texture.get_buffer().to_string();
        self.update_texture_with(&buf, engine);
    }

    fn update_texture_with<E: TouchButtonsEngine>(&mut self, buf: &str, engine: &mut E) {
        if !buf.is_empty() && !buf.starts_with('#') {
            self.preview.texture_id = engine.pic_load(buf);
        } else {
            self.preview.texture_id = 0;
        }
    }

    /// REAL: `UpdateSP` (`TouchButtons.cpp:263-275`): SP включён -> ставим
    /// `TOUCH_FL_SP`, снимаем `TOUCH_FL_MP` и гасим чекбокс MP; выключен ->
    /// снимаем только `TOUCH_FL_SP`.
    pub fn update_sp(&mut self) {
        if self.sp.checked {
            self.curflags |= TOUCH_FL_SP as i32;
            self.curflags &= !(TOUCH_FL_MP as i32);
            self.mp.checked = false;
        } else {
            self.curflags &= !(TOUCH_FL_SP as i32);
        }
    }

    /// REAL: `UpdateMP` (`TouchButtons.cpp:277-289`), зеркально `UpdateSP`.
    pub fn update_mp(&mut self) {
        if self.mp.checked {
            self.curflags |= TOUCH_FL_MP as i32;
            self.curflags &= !(TOUCH_FL_SP as i32);
            self.sp.checked = false;
        } else {
            self.curflags &= !(TOUCH_FL_MP as i32);
        }
    }

    /// Хелпер UI-слоя: пользователь переключил SP -> `onChanged = UpdateSP`.
    pub fn set_sp_checked(&mut self, checked: bool) {
        self.sp.checked = checked;
        self.update_sp();
    }
    /// Хелпер UI-слоя: пользователь переключил MP -> `onChanged = UpdateMP`.
    pub fn set_mp_checked(&mut self, checked: bool) {
        self.mp.checked = checked;
        self.update_mp();
    }

    /// Хелперы UI-слоя для `BitMaskCb`-чекбоксов: переключить чекбокс и
    /// применить его маску к `curflags` (как `hide.onChanged.pExtra = &curflags`).
    pub fn set_hide_checked(&mut self, checked: bool) {
        self.hide.checked = checked;
        let (mask, inv) = (self.hide.mask, self.hide.invert_mask);
        bit_mask_cb(&mut self.curflags, mask, checked, inv);
    }
    pub fn set_additive_checked(&mut self, checked: bool) {
        self.additive.checked = checked;
        let (mask, inv) = (self.additive.mask, self.additive.invert_mask);
        bit_mask_cb(&mut self.curflags, mask, checked, inv);
    }
    pub fn set_lock_checked(&mut self, checked: bool) {
        self.lock.checked = checked;
        let (mask, inv) = (self.lock.mask, self.lock.invert_mask);
        bit_mask_cb(&mut self.curflags, mask, checked, inv);
    }
    pub fn set_precision_checked(&mut self, checked: bool) {
        self.precision.checked = checked;
        let (mask, inv) = (self.precision.mask, self.precision.invert_mask);
        bit_mask_cb(&mut self.curflags, mask, checked, inv);
    }

    /// REAL: `SaveButton` (`TouchButtons.cpp:291-332`). Непустое поле
    /// `name` — новая кнопка (`touch_addbutton` + setflags + setcolor,
    /// `touch_addbutton`/`setflags` с `execute=false`, `setcolor` — `true`),
    /// поле очищается; иначе правятся `selectedName` (settexture +
    /// setcommand + setflags + setcolor). В конце — `model.Update()`.
    pub fn save_button<E: TouchButtonsEngine>(&mut self, engine: &mut E) {
        let scripting = engine.get_cvar_float("cmd_scripting") as i32 != 0;
        let cmd = com_escape_command(self.command.get_buffer(), 256, scripting);
        let (r, g, b, a) = (
            self.red.as_u32(),
            self.green.as_u32(),
            self.blue.as_u32(),
            self.alpha.as_u32(),
        );

        if !self.name.get_buffer().is_empty() {
            let new_name = self.name.get_buffer().to_string();
            let texture = self.texture.get_buffer().to_string();
            engine.client_cmd(
                false,
                &format!("touch_addbutton \"{new_name}\" \"{texture}\" \"{cmd}\"\n"),
            );
            engine.client_cmd(
                false,
                &format!("touch_setflags \"{new_name}\" {}\n", self.curflags),
            );
            engine.client_cmd(
                true,
                &format!("touch_setcolor \"{new_name}\" {r} {g} {b} {a}\n"),
            );
            self.name.clear();
        } else {
            let selected = self.selected_name.clone();
            let texture = self.texture.get_buffer().to_string();
            engine.client_cmd(
                false,
                &format!("touch_settexture \"{selected}\" \"{texture}\"\n"),
            );
            engine.client_cmd(
                false,
                &format!("touch_setcommand \"{selected}\" \"{cmd}\"\n"),
            );
            engine.client_cmd(
                false,
                &format!("touch_setflags \"{selected}\" {}\n", self.curflags),
            );
            engine.client_cmd(
                true,
                &format!("touch_setcolor \"{selected}\" {r} {g} {b} {a}\n"),
            );
        }

        self.model.update(engine);
    }

    /// REAL: `RemoveMsgBox` (`TouchButtons.cpp:334-339`).
    pub fn remove_msg_box(&mut self) {
        self.msg_box.set_message("Delete selected button?");
        self.msg_box.on_positive = MsgBoxAction::DeleteButton;
        self.msg_box.show();
    }

    /// REAL: `ResetMsgBox` (`TouchButtons.cpp:341-346`).
    pub fn reset_msg_box(&mut self) {
        self.msg_box.set_message("Reset all buttons?");
        self.msg_box.on_positive = MsgBoxAction::ResetButtons;
        self.msg_box.show();
    }

    /// dedup: нажатие «положительной» кнопки `YesNoMessageBox` — скрыть
    /// диалог и выполнить назначенный `onPositive`.
    pub fn confirm_msg_box<E: TouchButtonsEngine>(&mut self, engine: &mut E) {
        let action = self.msg_box.on_positive;
        self.msg_box.hide();
        match action {
            MsgBoxAction::DeleteButton => self.delete_button(engine),
            MsgBoxAction::ResetButtons => self.reset_buttons(engine),
            MsgBoxAction::None => {}
        }
    }

    /// REAL: `FileDialogCallback` (`TouchButtons.cpp:348-355`): на успехе —
    /// результат диалога в поле текстуры + `UpdateTexture`.
    pub fn file_dialog_callback<E: TouchButtonsEngine>(&mut self, engine: &mut E, success: bool) {
        if success {
            let result = self.file_dialog.result.clone();
            self.texture.set_buffer(&result);
            self.update_texture(engine);
        }
    }

    /// Вариант с явным результатом (C++ читает глобалку `uiFileDialogGlobal.result`).
    pub fn file_dialog_callback_with_result<E: TouchButtonsEngine>(
        &mut self,
        engine: &mut E,
        success: bool,
        result: &str,
    ) {
        self.file_dialog.result = result.to_string();
        self.file_dialog_callback(engine, success);
    }

    /// REAL: `ExitMenuCb` (`TouchButtons.cpp:357-363`):
    /// `ClientCmd(0, cmd); Parent()->Hide()`.
    pub fn exit_menu_cb<E: TouchButtonsEngine>(&mut self, engine: &mut E, cmd: &str) {
        engine.client_cmd(false, cmd);
        engine.hide_menu();
        self.shown = false;
    }

    /// dedup: `onReleased` кнопок Done/Cancel — `ExitMenuCb` с их `pExtra`.
    pub fn press_done<E: TouchButtonsEngine>(&mut self, engine: &mut E) {
        let cmd = self.done.extra.clone();
        self.exit_menu_cb(engine, &cmd);
    }
    pub fn press_cancel<E: TouchButtonsEngine>(&mut self, engine: &mut E) {
        let cmd = self.cancel.extra.clone();
        self.exit_menu_cb(engine, &cmd);
    }
    /// dedup: `onReleased` кнопки Save.
    pub fn press_save<E: TouchButtonsEngine>(&mut self, engine: &mut E) {
        self.save_button(engine);
    }
    /// dedup: `onReleased` кнопки Select.
    pub fn press_select<E: TouchButtonsEngine>(&mut self, engine: &mut E) {
        self.open_file_dialog(engine);
    }
    /// dedup: `onReleased` кнопки Editor (`UI_TouchEdit_Menu`).
    pub fn press_editor<E: TouchButtonsEngine>(&mut self, engine: &mut E) {
        engine.open_touch_editor();
    }
    /// dedup: `onReleased` кнопки Reset.
    pub fn press_reset(&mut self) {
        self.reset_msg_box();
    }
    /// dedup: `onReleased` кнопки Remove/Delete.
    pub fn press_remove(&mut self) {
        self.remove_msg_box();
    }

    // ---------- _Init / _VidInit ----------

    /// REAL: `_Init` (`TouchButtons.cpp:370-492`), включая `UpdateFields()`
    /// в конце и порядок `AddItem`. Строки `L(...)` хранятся как есть.
    pub fn init<E: TouchButtonsEngine>(&mut self, engine: &mut E) {
        self.model.initialized = true;

        self.banner.set_picture(ART_BANNER);

        self.done
            .set_name_and_status("Done", "Save changes and go back to the Touch Menu");
        self.done.set_picture(Picture::Index(PC_DONE));
        self.done.action = PicButtonAction::ExitMenuCb;
        self.done.extra = "touch_writeconfig\n".to_string();

        self.cancel.set_name_and_status(
            "GameUI_Cancel",
            "Discard changes and go back to the Touch Menu",
        );
        self.cancel.set_picture(Picture::Index(PC_CANCEL));
        self.cancel.action = PicButtonAction::ExitMenuCb;
        self.cancel.extra = "touch_loadconfig\n".to_string();

        self.red.focus_animation = QM_PULSEIFFOCUS;
        self.red.set_name_and_status_pub("Red:", "Texture red channel");
        self.red.setup(0.0, 255.0, 1.0);

        self.green.focus_animation = QM_PULSEIFFOCUS;
        self.green.set_name_and_status_pub("Green:", "Texture green channel");
        self.green.setup(0.0, 255.0, 1.0);

        self.blue.focus_animation = QM_PULSEIFFOCUS;
        self.blue.set_name_and_status_pub("Blue:", "Texture blue channel");
        self.blue.setup(0.0, 255.0, 1.0);

        self.alpha.focus_animation = QM_PULSEIFFOCUS;
        self.alpha.set_name_and_status_pub("Alpha:", "Texture alpha channel");
        self.alpha.setup(0.0, 255.0, 1.0);

        self.hide
            .set_name_and_status("Hide", "Show/hide button");
        self.hide.mask = TOUCH_FL_HIDE;
        // hide.onChanged = BitMaskCb, pExtra = &curflags

        self.additive
            .set_name_and_status("Additive", "Set button additive draw mode");
        self.additive.mask = TOUCH_FL_DRAW_ADDITIVE;

        self.mp
            .set_name_and_status("MP", "Show button only in multiplayer");
        // mp.onChanged = VoidCb(UpdateMP)

        self.sp
            .set_name_and_status("SP", "Show button only in singleplayer");
        // sp.onChanged = VoidCb(UpdateSP)

        self.lock
            .set_name_and_status("Lock", "Lock button editing");
        self.lock.mask = TOUCH_FL_NOEDIT;

        self.precision
            .set_name_and_status("Look precision", "Increase look precision");
        self.precision.mask = TOUCH_FL_PRECISION;

        self.save
            .set_name_and_status("GameUI_Save", "Save as new button");
        self.save.set_picture(Picture::Path("gfx/shell/btn_touch_save".to_string()));
        self.save.action = PicButtonAction::SaveButton;

        self.editor
            .set_name_and_status("Editor", "Open interactive editor");
        self.editor
            .set_picture(Picture::Path("gfx/shell/btn_touch_editor".to_string()));
        self.editor.action = PicButtonAction::TouchEditMenu;

        self.select
            .set_name_and_status("Select", "Select texture from list");
        self.select
            .set_picture(Picture::Path("gfx/shell/btn_touch_select".to_string()));
        self.select.action = PicButtonAction::OpenFileDialog;

        self.name.name = "New Button:".to_string();
        self.name.max_length = 255;

        self.command.name = "Command:".to_string();
        self.command.max_length = 255;

        self.texture.name = "Texture:".to_string();
        self.texture.max_length = 255;
        // texture.onChanged = VoidCb(UpdateTexture)
        self.texture.text_alignment = QM_RIGHT;

        self.reset
            .set_name_and_status("Reset", "Reset touch to default state");
        self.reset
            .set_picture(Picture::Path("gfx/shell/btn_touch_reset".to_string()));
        self.reset.action = PicButtonAction::ResetMsgBox;

        self.remove
            .set_name_and_status("Delete", "Delete selected button");
        self.remove.set_picture(Picture::Index(PC_DELETE));
        self.remove.action = PicButtonAction::RemoveMsgBox;

        // buttonList.SetModel(&model); buttonList.onChanged = UpdateFields
        self.update_fields(engine);
        self.msg_box.link();

        self.items = vec![
            "background", "remove", "reset", "done", "cancel", "red", "green", "blue",
            "alpha", "hide", "additive", "precision", "sp", "mp", "lock", "buttonList",
            "save", "select", "editor", "banner", "color", "preview", "command",
            "texture", "name",
        ];
    }

    /// REAL: `_VidInit` (`TouchButtons.cpp:494-531`). `width` — dedup:
    /// `uiStatic.width` (глобалка фреймворка у интегратора).
    pub fn vid_init(&mut self, width: i32) {
        let sliders_x = width - 344;
        let mut fields_w = 205 + width - 1024;
        if fields_w < 205 {
            fields_w = 205;
        }

        self.banner.set_coord(72, 0);
        self.done.set_coord(72, 550);
        self.cancel.set_coord(72, 600);

        self.red.set_coord(sliders_x, 150);
        self.green.set_coord(sliders_x, 210);
        self.blue.set_coord(sliders_x, 270);
        self.alpha.set_coord(sliders_x, 330);

        self.additive.set_coord(650, 470);

        self.mp.set_coord(400, 420);
        self.sp.set_coord(160 - 72 + 400, 420);
        self.lock.set_coord(256 - 72 + 400, 420);
        self.hide.set_coord(384 - 72 + 400, 420);

        self.precision.set_coord(400, 470);
        self.button_list.set_rect(72, 135, 300, 395);

        self.save.set_rect(384 - 42 + 320, 550, 130, 50);
        self.editor.set_rect(384 - 42 + 320, 600, 130, 50);
        self.select.set_rect(400 + fields_w - 95, 300, 150, 50);

        self.name_rect.set(400, 550, 205, 32);
        self.command_rect.set(400, 150, fields_w, 32);
        self.texture_rect.set(400, 250, fields_w, 32);
        self.color.rect.set(sliders_x + 120, 360, 70, 50);
        self.preview.rect.set(400, 300, 70, 70);

        self.reset.set_rect(384 - 72 + 480, 600, 130, 50);
        self.remove.set_rect(384 - 72 + 480, 550, 130, 50);
    }
}

impl SliderState {
    /// dedup: `CMenuEditable::SetNameAndStatus` для слайдеров (в C++ поля
    /// `szName`/`szStatus` базового айтема).
    pub fn set_name_and_status_pub(&mut self, name: &'static str, status: &'static str) {
        self.name = name;
        self.status = status;
    }
}

// ===================== свободные функции (ADD_MENU) =====================

/// REAL: `UI_TouchButtons_Precache` (`TouchButtons.cpp:538-542`):
/// `PIC_Load(ART_BANNER)`, `model.gettingList = false`.
pub fn ui_touch_buttons_precache<E: TouchButtonsEngine>(
    menu: &mut CMenuTouchButtons,
    engine: &mut E,
) {
    engine.pic_load(ART_BANNER);
    menu.model.getting_list = false;
}

/// REAL: `UI_TouchButtons_GetButtonList` (`TouchButtons.cpp:555-558`).
pub fn ui_touch_buttons_get_button_list<E: TouchButtonsEngine>(
    menu: &mut CMenuTouchButtons,
    engine: &mut E,
) {
    menu.model.update(engine);
}

/// REAL: `UI_TouchButtons_Menu` (`TouchButtons.cpp:549-553`):
/// `UI_TouchButtons_GetButtonList(); uiTouchButtons.Show();`
pub fn ui_touch_buttons_menu<E: TouchButtonsEngine>(
    menu: &mut CMenuTouchButtons,
    engine: &mut E,
) {
    ui_touch_buttons_get_button_list(menu, engine);
    engine.show_menu();
    menu.shown = true;
}

/// REAL: stub-ветка `#else // XASH_DISABLE_FWGS_EXTENSIONS`
/// (`TouchButtons.cpp:561-571`): `UI_TouchButtons_Menu` — пустая.
pub fn ui_touch_buttons_menu_disabled_stub() {}

/// REAL: stub-ветка `#else`: `UI_TouchButtons_GetButtonList` — пустая.
pub fn ui_touch_buttons_get_button_list_disabled_stub() {}

// ===================== тесты =====================

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockEngine {
        cmds: Vec<(bool, String)>,
        pics_loaded: Vec<String>,
        pic_sets: Vec<(HIMAGE, i32, i32, i32, i32)>,
        draws_trans: Vec<(i32, i32, i32, i32)>,
        draws_additive: Vec<(i32, i32, i32, i32)>,
        fills: Vec<(i32, i32, i32, i32, u32)>,
        shown: bool,
        hidden: bool,
        editor_opened: bool,
        dialog: Option<FileDialogState>,
        scripting: f32,
        next_pic: HIMAGE,
    }
    impl MockEngine {
        fn cmd_strings(&self) -> Vec<&str> {
            self.cmds.iter().map(|c| c.1.as_str()).collect()
        }
    }
    impl TouchButtonsEngine for MockEngine {
        fn client_cmd(&mut self, execute: bool, cmd: &str) {
            self.cmds.push((execute, cmd.to_string()));
        }
        fn pic_load(&mut self, path: &str) -> HIMAGE {
            self.pics_loaded.push(path.to_string());
            self.next_pic += 1;
            self.next_pic
        }
        fn pic_set(&mut self, tex: HIMAGE, r: i32, g: i32, b: i32, a: i32) {
            self.pic_sets.push((tex, r, g, b, a));
        }
        fn pic_draw_trans(&mut self, x: i32, y: i32, w: i32, h: i32) {
            self.draws_trans.push((x, y, w, h));
        }
        fn pic_draw_additive(&mut self, x: i32, y: i32, w: i32, h: i32) {
            self.draws_additive.push((x, y, w, h));
        }
        fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32) {
            self.fills.push((x, y, w, h, color));
        }
        fn show_menu(&mut self) {
            self.shown = true;
        }
        fn hide_menu(&mut self) {
            self.hidden = true;
        }
        fn open_file_dialog(&mut self, dialog: &FileDialogState) {
            self.dialog = Some(dialog.clone());
        }
        fn open_touch_editor(&mut self) {
            self.editor_opened = true;
        }
        fn get_cvar_float(&self, _name: &str) -> f32 {
            self.scripting
        }
    }

    fn menu_with_entry() -> (CMenuTouchButtons, MockEngine) {
        let mut m = CMenuTouchButtons::new();
        let mut e = MockEngine::default();
        m.init(&mut e);
        // симулируем ответ touch_list: getting=true, одна кнопка, getting=false
        m.model.getting_list = true;
        m.add_touch_button_to_list(
            "jump",
            "touch_default/jump.tga",
            "+jump",
            &[10, 20, 30, 40],
            (TOUCH_FL_MP | TOUCH_FL_HIDE | TOUCH_FL_DRAW_ADDITIVE) as i32,
        );
        m.model.getting_list = false;
        e.cmds.clear();
        e.pics_loaded.clear();
        (m, e)
    }

    #[test]
    fn flag_constants_match_mobility_int() {
        assert_eq!(TOUCH_FL_HIDE, 1 << 0);
        assert_eq!(TOUCH_FL_NOEDIT, 1 << 1);
        assert_eq!(TOUCH_FL_CLIENT, 1 << 2);
        assert_eq!(TOUCH_FL_MP, 1 << 3);
        assert_eq!(TOUCH_FL_SP, 1 << 4);
        assert_eq!(TOUCH_FL_DEF_SHOW, 1 << 5);
        assert_eq!(TOUCH_FL_DEF_HIDE, 1 << 6);
        assert_eq!(TOUCH_FL_DRAW_ADDITIVE, 1 << 7);
        assert_eq!(TOUCH_FL_STROKE, 1 << 8);
        assert_eq!(TOUCH_FL_PRECISION, 1 << 9);
        assert_eq!(UI_MAXGAMES, 1024);
        assert_eq!(PC_CANCEL, 14);
        assert_eq!(PC_DONE, 19);
        assert_eq!(PC_DELETE, 27);
        assert_eq!(ART_BANNER, "gfx/shell/head_touch_buttons");
    }

    #[test]
    fn escape_command_quotes_scripting_and_len() {
        assert_eq!(com_escape_command("say \"hi\"", 256, false), "say \\\"hi\\\"");
        assert_eq!(com_escape_command("$me", 256, true), "$$me");
        assert_eq!(com_escape_command("$me", 256, false), "$me");
        assert_eq!(com_escape_command("", 256, true), "");
        // бюджет len: на входе очередного символа нужно remaining > 1
        assert_eq!(com_escape_command("abcd", 3, false), "ab");
        assert_eq!(com_escape_command("abcd", 1, false), "");
        // кавычка внутри бюджета съедает 1 на бэкслеш, символ дописывается
        assert_eq!(com_escape_command("\"x", 3, false), "\\\"");
    }

    #[test]
    fn model_add_gated_by_getting_list_and_truncates() {
        let mut model = ButtonListModel::new();
        model.add_button_to_list("a", "b", "c", &[1, 2, 3, 4], 7);
        assert_eq!(model.count, 0, "без gettingList — игнор");

        model.getting_list = true;
        let long = "x".repeat(200);
        model.add_button_to_list(&long, "tex", "cmd", &[9, 8, 7, 6], -3);
        assert_eq!(model.count, 1);
        assert_eq!(model.buttons[0].name.chars().count(), 127);
        assert_eq!(model.buttons[0].texture, "tex");
        assert_eq!(model.buttons[0].colors, [9, 8, 7, 6]);
        assert_eq!(model.buttons[0].flags, -3);

        // переполнение: 1024-я запись ок, дальше — молча игнор (в C — UB)
        for i in 0..2000 {
            model.add_button_to_list("n", "t", "c", &[0, 0, 0, 0], i);
        }
        assert_eq!(model.count, UI_MAXGAMES);
    }

    #[test]
    fn model_update_requires_initialized_and_issues_commands() {
        let mut model = ButtonListModel::new();
        let mut e = MockEngine::default();
        model.update(&mut e);
        assert!(e.cmds.is_empty(), "без initialized — no-op");

        model.initialized = true;
        model.count = 5;
        model.update(&mut e);
        assert_eq!(e.cmds, vec![(true, "".to_string()), (true, "touch_list\n".to_string())]);
        assert_eq!(model.count, 0);
        assert!(!model.getting_list);
    }

    #[test]
    fn init_sets_widgets_and_item_order() {
        let mut m = CMenuTouchButtons::new();
        let mut e = MockEngine::default();
        m.init(&mut e);

        assert!(m.model.initialized);
        assert_eq!(m.banner.picture, ART_BANNER);
        assert_eq!(m.done.extra, "touch_writeconfig\n");
        assert_eq!(m.cancel.extra, "touch_loadconfig\n");
        assert_eq!(m.done.picture, Picture::Index(PC_DONE));
        assert_eq!(m.cancel.picture, Picture::Index(PC_CANCEL));
        assert_eq!(m.remove.picture, Picture::Index(PC_DELETE));
        assert_eq!(m.red.name, "Red:");
        assert_eq!(m.red.focus_animation, QM_PULSEIFFOCUS);
        assert_eq!((m.red.min_value, m.red.max_value, m.red.range), (0.0, 255.0, 1.0));
        assert_eq!(m.hide.mask, TOUCH_FL_HIDE);
        assert_eq!(m.additive.mask, TOUCH_FL_DRAW_ADDITIVE);
        assert_eq!(m.lock.mask, TOUCH_FL_NOEDIT);
        assert_eq!(m.precision.mask, TOUCH_FL_PRECISION);
        assert_eq!(m.name.name, "New Button:");
        assert_eq!(m.name.max_length, 255);
        assert_eq!(m.texture.text_alignment, QM_RIGHT);
        assert_eq!(m.save.picture, Picture::Path("gfx/shell/btn_touch_save".to_string()));
        assert_eq!(m.editor.action, PicButtonAction::TouchEditMenu);
        assert!(m.msg_box.linked);

        assert_eq!(
            m.items,
            vec![
                "background", "remove", "reset", "done", "cancel", "red", "green", "blue",
                "alpha", "hide", "additive", "precision", "sp", "mp", "lock", "buttonList",
                "save", "select", "editor", "banner", "color", "preview", "command",
                "texture", "name",
            ]
        );
    }

    #[test]
    fn vid_init_coordinates() {
        let mut m = CMenuTouchButtons::new();
        m.vid_init(1024);
        // width=1024: sliders_x=680, fields_w=205
        assert_eq!(m.banner.rect.pt, Point::new(72, 0));
        assert_eq!(m.done.rect.pt, Point::new(72, 550));
        assert_eq!(m.cancel.rect.pt, Point::new(72, 600));
        assert_eq!(m.red.rect.pt, Point::new(680, 150));
        assert_eq!(m.alpha.rect.pt, Point::new(680, 330));
        assert_eq!(m.additive.rect.pt, Point::new(650, 470));
        assert_eq!(m.mp.rect.pt, Point::new(400, 420));
        assert_eq!(m.sp.rect.pt, Point::new(488, 420));
        assert_eq!(m.lock.rect.pt, Point::new(584, 420));
        assert_eq!(m.hide.rect.pt, Point::new(712, 420));
        assert_eq!(m.precision.rect.pt, Point::new(400, 470));
        assert_eq!(m.button_list.rect, Rect::new(72, 135, 300, 395));
        assert_eq!(m.save.rect, Rect::new(662, 550, 130, 50));
        assert_eq!(m.editor.rect, Rect::new(662, 600, 130, 50));
        assert_eq!(m.select.rect, Rect::new(510, 300, 150, 50)); // 400+205-95
        assert_eq!(m.name_rect, Rect::new(400, 550, 205, 32));
        assert_eq!(m.command_rect, Rect::new(400, 150, 205, 32));
        assert_eq!(m.texture_rect, Rect::new(400, 250, 205, 32));
        assert_eq!(m.color.rect, Rect::new(800, 360, 70, 50));
        assert_eq!(m.preview.rect, Rect::new(400, 300, 70, 70));
        assert_eq!(m.reset.rect, Rect::new(792, 600, 130, 50));
        assert_eq!(m.remove.rect, Rect::new(792, 550, 130, 50));

        // узкий экран: fields_w упирается в пол 205
        m.vid_init(800);
        assert_eq!(m.command_rect.sz.w, 205);
        assert_eq!(m.red.rect.pt.x, 800 - 344);

        // широкий: fields_w растёт
        m.vid_init(1400);
        assert_eq!(m.command_rect.sz.w, 205 + 1400 - 1024);
        assert_eq!(m.select.rect.pt.x, 400 + (205 + 1400 - 1024) - 95);
    }

    #[test]
    fn update_fields_from_entry() {
        let (mut m, mut e) = menu_with_entry();
        m.update_fields(&mut e);

        assert_eq!(m.selected_name, "jump");
        assert_eq!(m.red.get_current_value(), 10.0);
        assert_eq!(m.green.get_current_value(), 20.0);
        assert_eq!(m.blue.get_current_value(), 30.0);
        assert_eq!(m.alpha.get_current_value(), 40.0);
        assert_eq!(m.curflags, (TOUCH_FL_MP | TOUCH_FL_HIDE | TOUCH_FL_DRAW_ADDITIVE) as i32);
        assert!(m.mp.checked);
        assert!(!m.sp.checked);
        assert!(!m.lock.checked);
        assert!(m.hide.checked);
        assert!(m.additive.checked);
        assert!(!m.precision.checked);
        assert!(m.name.get_buffer().is_empty(), "имя новой кнопки очищается");
        assert_eq!(m.texture.get_buffer(), "touch_default/jump.tga");
        assert_eq!(e.pics_loaded, vec!["touch_default/jump.tga".to_string()]);
        assert_ne!(m.preview.texture_id, 0);
        assert_eq!(m.command.get_buffer(), "+jump");
    }

    #[test]
    fn update_fields_empty_list_is_zero_entry() {
        // _Init дёргает UpdateFields при пустой модели: C читает нулевой слот.
        let mut m = CMenuTouchButtons::new();
        let mut e = MockEngine::default();
        m.init(&mut e);
        assert_eq!(m.selected_name, "");
        assert_eq!(m.curflags, 0);
        assert_eq!(m.preview.texture_id, 0);
        assert!(e.pics_loaded.is_empty());
    }

    #[test]
    fn sp_mp_mutually_exclusive() {
        let (mut m, mut e) = menu_with_entry();
        // В C++ UpdateSP/UpdateMP — onChanged после UpdateFields
        // (TouchButtons.cpp:221: curflags = buttons[i].iFlags), поэтому
        // сначала загружаем запись (MP|HIDE|ADDITIVE) в curflags/чекбоксы.
        m.update_fields(&mut e);
        assert_ne!(m.curflags & TOUCH_FL_HIDE as i32, 0);
        m.set_sp_checked(true);
        assert_eq!(m.curflags & TOUCH_FL_MP as i32, 0);
        assert_ne!(m.curflags & TOUCH_FL_SP as i32, 0);
        assert!(!m.mp.checked);

        m.set_mp_checked(true);
        assert_eq!(m.curflags & TOUCH_FL_SP as i32, 0);
        assert_ne!(m.curflags & TOUCH_FL_MP as i32, 0);
        assert!(!m.sp.checked);

        m.set_mp_checked(false);
        assert_eq!(m.curflags & TOUCH_FL_MP as i32, 0);
        m.set_sp_checked(false);
        assert_eq!(m.curflags & TOUCH_FL_SP as i32, 0);
        // прочие биты не трогаются
        assert_ne!(m.curflags & TOUCH_FL_HIDE as i32, 0);
    }

    #[test]
    fn bitmask_checkboxes_drive_curflags() {
        // BitMaskCb напрямую, включая invert
        let mut flags: i32 = 0;
        bit_mask_cb(&mut flags, TOUCH_FL_HIDE, true, false);
        assert_eq!(flags as u32 & TOUCH_FL_HIDE, TOUCH_FL_HIDE);
        bit_mask_cb(&mut flags, TOUCH_FL_HIDE, false, false);
        assert_eq!(flags as u32 & TOUCH_FL_HIDE, 0);
        bit_mask_cb(&mut flags, TOUCH_FL_HIDE, false, true);
        assert_eq!(flags as u32 & TOUCH_FL_HIDE, TOUCH_FL_HIDE);
        bit_mask_cb(&mut flags, TOUCH_FL_HIDE, true, true);
        assert_eq!(flags as u32 & TOUCH_FL_HIDE, 0);

        let (mut m, _e) = menu_with_entry();
        m.curflags = 0;
        m.set_hide_checked(true);
        m.set_precision_checked(true);
        assert_eq!(
            m.curflags as u32,
            TOUCH_FL_HIDE | TOUCH_FL_PRECISION
        );
        m.set_hide_checked(false);
        assert_eq!(m.curflags as u32, TOUCH_FL_PRECISION);
    }

    #[test]
    fn update_texture_hash_and_empty_give_zero() {
        let (mut m, mut e) = menu_with_entry();
        m.texture.set_buffer("#Close and save");
        m.update_texture(&mut e);
        assert_eq!(m.preview.texture_id, 0);

        m.texture.set_buffer("");
        m.update_texture(&mut e);
        assert_eq!(m.preview.texture_id, 0);
        assert!(e.pics_loaded.is_empty());

        m.texture.set_buffer("gfx/touch/a.tga");
        m.update_texture(&mut e);
        assert_eq!(e.pics_loaded, vec!["gfx/touch/a.tga".to_string()]);
        assert_ne!(m.preview.texture_id, 0);
    }

    #[test]
    fn save_existing_button_commands() {
        let (mut m, mut e) = menu_with_entry();
        m.update_fields(&mut e);
        e.cmds.clear();
        m.command.set_buffer("say \"hi\"");
        m.save_button(&mut e);

        assert_eq!(
            e.cmds,
            vec![
                (false, "touch_settexture \"jump\" \"touch_default/jump.tga\"\n".to_string()),
                (false, "touch_setcommand \"jump\" \"say \\\"hi\\\"\"\n".to_string()),
                (false, format!("touch_setflags \"jump\" {}\n", m.curflags)),
                (true, "touch_setcolor \"jump\" 10 20 30 40\n".to_string()),
                // model.Update()
                (true, "".to_string()),
                (true, "touch_list\n".to_string()),
            ]
        );
    }

    #[test]
    fn save_new_button_commands_and_clears_name() {
        let (mut m, mut e) = menu_with_entry();
        m.update_fields(&mut e);
        e.cmds.clear();
        m.name.set_buffer("newbtn");
        m.save_button(&mut e);

        assert_eq!(
            e.cmds,
            vec![
                (false, "touch_addbutton \"newbtn\" \"touch_default/jump.tga\" \"+jump\"\n".to_string()),
                (false, format!("touch_setflags \"newbtn\" {}\n", m.curflags)),
                (true, "touch_setcolor \"newbtn\" 10 20 30 40\n".to_string()),
                (true, "".to_string()),
                (true, "touch_list\n".to_string()),
            ]
        );
        assert!(m.name.get_buffer().is_empty());
    }

    #[test]
    fn save_escapes_dollar_only_with_scripting() {
        let (mut m, mut e) = menu_with_entry();
        m.update_fields(&mut e);
        m.command.set_buffer("echo $x");
        e.scripting = 1.0;
        e.cmds.clear();
        m.save_button(&mut e);
        assert!(e.cmd_strings().iter().any(|c| c.contains("\"echo $$x\""))); // cmd экранирован при scripting=1
    }

    #[test]
    fn delete_and_reset_commands() {
        let (mut m, mut e) = menu_with_entry();
        m.update_fields(&mut e);
        e.cmds.clear();
        m.delete_button(&mut e);
        assert_eq!(
            e.cmds,
            vec![
                (true, "touch_removebutton \"jump\"\n".to_string()),
                (true, "".to_string()),
                (true, "touch_list\n".to_string()),
            ]
        );

        e.cmds.clear();
        m.reset_buttons(&mut e);
        assert_eq!(
            e.cmds,
            vec![
                (false, "touch_removeall\n".to_string()),
                (true, "touch_loaddefaults\n".to_string()),
                (true, "".to_string()),
                (true, "touch_list\n".to_string()),
            ]
        );
    }

    #[test]
    fn color_packing_and_preview_draw() {
        let (mut m, mut e) = menu_with_entry();
        m.update_fields(&mut e);
        m.vid_init(1024);
        e.fills.clear();

        m.draw_color(&mut e);
        // blue=30 | green=20<<8 | red=10<<16 | alpha=40<<24
        let expected: u32 = 30 | (20 << 8) | (10 << 16) | (40 << 24);
        assert_eq!(e.fills, vec![(800, 360, 70, 50, expected)]);

        e.fills.clear();
        e.pic_sets.clear();
        m.draw_preview(&mut e);
        assert_eq!(
            e.fills,
            vec![
                (398, 298, 74, 74, 0xFFC0C0C0),
                (400, 300, 70, 70, 0xFF808080),
            ]
        );
        assert_eq!(e.pic_sets.len(), 1);
        assert_eq!(
            (e.pic_sets[0].1, e.pic_sets[0].2, e.pic_sets[0].3, e.pic_sets[0].4),
            (10, 20, 30, 40)
        );
        // additive включён флагом записи -> PIC_DrawAdditive, не Trans
        assert_eq!(e.draws_additive, vec![(400, 300, 70, 70)]);
        assert!(e.draws_trans.is_empty());

        m.set_additive_checked(false);
        e.draws_additive.clear();
        m.draw_preview(&mut e);
        assert_eq!(e.draws_trans, vec![(400, 300, 70, 70)]);
        assert!(e.draws_additive.is_empty());
    }

    #[test]
    fn file_dialog_patterns_and_callback() {
        let (mut m, mut e) = menu_with_entry();
        m.open_file_dialog(&mut e);
        let d = e.dialog.clone().expect("dialog opened");
        assert_eq!(d.npatterns, 7);
        assert_eq!(d.patterns[0], "touch/*.tga");
        assert_eq!(d.patterns[1], "touch_default/*.tga");
        assert_eq!(d.patterns[2], "gfx/touch/*");
        assert_eq!(d.patterns[3], "gfx/vgui/*");
        assert_eq!(d.patterns[4], "gfx/shell/*");
        assert_eq!(d.patterns[5], "*.tga");
        assert_eq!(d.patterns[6], "", "оригинал: 7 заявлено, 6 заполнено");
        assert!(d.preview && d.valid);

        e.pics_loaded.clear();
        m.file_dialog_callback_with_result(&mut e, true, "touch/new.tga");
        assert_eq!(m.texture.get_buffer(), "touch/new.tga");
        assert_eq!(e.pics_loaded, vec!["touch/new.tga".to_string()]);

        m.file_dialog_callback_with_result(&mut e, false, "touch/other.tga");
        assert_eq!(m.texture.get_buffer(), "touch/new.tga", "без успеха — без изменений");
    }

    #[test]
    fn msg_boxes_dispatch() {
        let (mut m, mut e) = menu_with_entry();
        m.update_fields(&mut e);

        m.remove_msg_box();
        assert_eq!(m.msg_box.message, "Delete selected button?");
        assert!(m.msg_box.visible);
        e.cmds.clear();
        m.confirm_msg_box(&mut e);
        assert!(!m.msg_box.visible);
        assert!(e.cmd_strings().contains(&"touch_removebutton \"jump\"\n"));

        m.reset_msg_box();
        assert_eq!(m.msg_box.message, "Reset all buttons?");
        e.cmds.clear();
        m.confirm_msg_box(&mut e);
        assert!(e.cmd_strings().contains(&"touch_removeall\n"));
        assert!(e.cmd_strings().contains(&"touch_loaddefaults\n"));
    }

    #[test]
    fn exit_done_cancel_editor_and_presses() {
        let (mut m, mut e) = menu_with_entry();
        m.shown = true;
        m.press_done(&mut e);
        assert_eq!(e.cmds, vec![(false, "touch_writeconfig\n".to_string())]);
        assert!(e.hidden && !m.shown);

        e.cmds.clear();
        e.hidden = false;
        m.press_cancel(&mut e);
        assert_eq!(e.cmds, vec![(false, "touch_loadconfig\n".to_string())]);
        assert!(e.hidden);

        m.press_editor(&mut e);
        assert!(e.editor_opened);

        m.press_save(&mut e);
        assert!(e.cmds.iter().any(|c| c.1.starts_with("touch_settexture")));

        m.press_reset();
        assert_eq!(m.msg_box.on_positive, MsgBoxAction::ResetButtons);
        m.press_remove();
        assert_eq!(m.msg_box.on_positive, MsgBoxAction::DeleteButton);
    }

    #[test]
    fn precache_menu_and_get_button_list() {
        let mut m = CMenuTouchButtons::new();
        let mut e = MockEngine::default();
        m.model.initialized = true;
        m.model.getting_list = true;

        ui_touch_buttons_precache(&mut m, &mut e);
        assert_eq!(e.pics_loaded, vec![ART_BANNER.to_string()]);
        assert!(!m.model.getting_list);

        ui_touch_buttons_menu(&mut m, &mut e);
        assert!(e.shown && m.shown);
        assert_eq!(
            e.cmds,
            vec![(true, "".to_string()), (true, "touch_list\n".to_string())]
        );

        ui_touch_buttons_menu_disabled_stub();
        ui_touch_buttons_get_button_list_disabled_stub();
    }

    #[test]
    fn slider_clamps_like_c() {
        let mut s = SliderState::new();
        s.setup(0.0, 255.0, 1.0);
        s.set_current_value(300.0);
        assert_eq!(s.get_current_value(), 255.0);
        s.set_current_value(-5.0);
        assert_eq!(s.get_current_value(), 0.0);
        s.set_current_value(12.9);
        assert_eq!(s.as_u32(), 12);
    }
}
