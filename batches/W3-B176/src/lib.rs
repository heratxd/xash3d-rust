//! Порт `mainui/menus/AdvancedControls.cpp` (`CAdvancedControls`) в Rust.
//!
//! Standalone: package `w3_b176`, edition 2021, ноль зависимостей.
//! Движок/UI-виджеты/фреймворк — локальные `dedup`-типы и трейты ниже;
//! логика самого экрана (Init/GetConfig/PitchInvert/ToggleLookCheckboxes/
//! SaveAndPopMenu/Precache/Menu) перенесена дословно.

/// dedup: `ART_BANNER` из AdvancedControls.cpp:29.
pub const ART_BANNER: &str = "gfx/shell/head_advanced";

// --- dedup: примитивы из Primitive.h / Coord.h ---

/// DEDUP wave2E: `Point`/`Size` (`Coord.h`/`Primitive.h`) — канон `xtypes`.
/// Локальные `impl new` удалены: канонический `new` тождествен по сигнатуре
/// (const fn — суперсет). Доступы к полям без изменений.
pub use xtypes::{Point, Size};

/// dedup: `QMF_GRAYED = BIT(1)` (`Primitive.h:54`).
pub const QMF_GRAYED: u32 = 1 << 1;
/// dedup: `QMF_DROPSHADOW = BIT(4)` (`Primitive.h:56`); ставится ctor'ами
/// CheckBox/Slider.
pub const QMF_DROPSHADOW: u32 = 1 << 4;
/// dedup: `QMF_NOTIFY = BIT(9)` (`Primitive.h:60`) — draw notify at right.
pub const QMF_NOTIFY: u32 = 1 << 9;

/// dedup: `EDefaultBtns` (`BtnsBMPTable.h`) — здесь только используемый
/// экраном `PC_DONE = 19` (позиция в enum C дословно сохранена).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EDefaultBtns {
    Done = 19,
}

/// dedup: `PC_DONE` из `BtnsBMPTable.h:40`.
pub const PC_DONE: EDefaultBtns = EDefaultBtns::Done;

/// dedup: `kbutton_t` (`kbutton.h`) — экрану нужен только `state`
/// (проверка `state & 1` для `in_mlook`); поле `next` движка опущено.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct KButton {
    pub state: i32,
}

// --- dedup: минимальный CMenuBaseItem (BaseItem.h) ---

/// dedup: минимальная база `CMenuBaseItem` — поля и методы, реально
/// используемые AdvancedControls: `pos`/`size`, `iFlags`, `szName`/
/// `szStatusText`/`szTag`, `SetCoord`/`SetSize`/`SetRect`,
/// `SetNameAndStatus`, `SetGrayed` (установка/сброс `QMF_GRAYED`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MenuBaseItem {
    pub pos: Point,
    pub size: Size,
    pub i_flags: u32,
    pub name: String,
    pub status_text: String,
    pub tag: Option<String>,
}

impl MenuBaseItem {
    pub fn new() -> Self {
        Self::default()
    }
    /// `SetNameAndStatus(name, status, tag = NULL)` из BaseItem.h.
    pub fn set_name_and_status(&mut self, name: &str, status: &str) {
        self.name = name.to_owned();
        self.status_text = status.to_owned();
        self.tag = None;
    }
    /// `SetCoord(x, y)`.
    pub fn set_coord(&mut self, x: i32, y: i32) {
        self.pos = Point::new(x, y);
    }
    pub fn set_size(&mut self, w: i32, h: i32) {
        self.size = Size::new(w, h);
    }
    /// `SetRect(x, y, w, h)` = `SetCoord` + `SetSize`.
    pub fn set_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.set_coord(x, y);
        self.set_size(w, h);
    }
    /// `iFlags |= flag` (в C — прямое присваивание-поля).
    pub fn add_flag(&mut self, flag: u32) {
        self.i_flags |= flag;
    }
    pub fn has_flag(&self, flag: u32) -> bool {
        self.i_flags & flag != 0
    }
    /// `SetGrayed(bool)` из BaseItem.h: `|= QMF_GRAYED` / `&= ~QMF_GRAYED`.
    pub fn set_grayed(&mut self, grayed: bool) {
        if grayed {
            self.i_flags |= QMF_GRAYED;
        } else {
            self.i_flags &= !QMF_GRAYED;
        }
    }
    pub fn is_grayed(&self) -> bool {
        self.has_flag(QMF_GRAYED)
    }
}

// --- dedup: движковые вызовы за трейтами ---

/// dedup: `EngFuncs` (`enginecallback_menu.h`) + `CL_IsActive` — только
/// вызовы, используемые AdvancedControls.cpp и минимумом Editable.
/// `client_cmd(immediate, ..)` — `ClientCmd(FALSE, ..)` в C всегда
/// с `immediate = false`. `key_get_state` — `KEY_GetState(name)`,
/// возвращающий `kbutton_t*` (здесь — значение [`KButton`] или `None`).
pub trait EngFuncs {
    fn get_cvar_float(&mut self, name: &str) -> f32;
    fn get_cvar_string(&mut self, name: &str) -> String;
    fn cvar_set_value(&mut self, name: &str, value: f32);
    fn client_cmd(&mut self, immediate: bool, cmd: &str);
    fn key_get_state(&mut self, name: &str) -> Option<KButton>;
    fn pic_load(&mut self, path: &str);
    fn cl_is_active(&self) -> bool;
}

/// dedup: `UI_InputDevices_Menu()` (`BaseMenu.h:277`, тело в
/// `menus/InputDevices.cpp`) — действие кнопки `inputDev.onReleased`.
pub trait InputDevicesOpener {
    fn ui_input_devices_menu(&mut self);
}

/// dedup: минимальный `CMenuBitmap` (`Bitmap.h`) — база для баннера и фона;
/// экрану нужны только `szPic` и `SetPicture(const char*)`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CMenuBitmap {
    pub base: MenuBaseItem,
    pub picture: String,
}

impl CMenuBitmap {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn set_picture(&mut self, filename: &str) {
        self.picture = filename.to_owned();
    }
}

/// dedup: `CMenuBannerBitmap : public CMenuBitmap` (`Bitmap.h:64`),
/// поле `banner` класса `CMenuFramework`.
pub type CMenuBannerBitmap = CMenuBitmap;
/// dedup: `CMenuBackgroundBitmap : public CMenuBitmap`
/// (`BackgroundBitmap.h`), поле `background` класса `CMenuBaseWindow`.
pub type CMenuBackgroundBitmap = CMenuBitmap;

// --- dedup: CMenuEditable минимум (Editable.h/.cpp, тип CVAR_VALUE) ---

/// dedup: ядро `CMenuEditable` для `CVAR_VALUE`: имя cvar, `m_flValue`,
/// `m_flOriginalValue`, `bUpdateImmediately` (у статического инстанса
/// экрана в C — `false`, zero-init; ctor Editable его не ставит).
/// Методы — дословно `LinkCvar(name, CVAR_VALUE)`-цепочка
/// (`UpdateCvar` при `m_bForceUpdate` → `SetOriginalValue` →
/// `SetCvarValue`), `SetCvarValue`, `WriteCvar` без колбэков
/// `onCvarGet/onCvarChange/onCvarWrite` (в AdvancedControls их нет).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CMenuEditable {
    cvar_name: Option<String>,
    value: f32,
    original_value: f32,
    pub b_update_immediately: bool,
}

impl CMenuEditable {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn cvar_name(&self) -> Option<&str> {
        self.cvar_name.as_deref()
    }
    /// `CvarValue()` — `m_flValue` (не текущее значение виджета).
    pub fn cvar_value(&self) -> f32 {
        self.value
    }
    pub fn original_value(&self) -> f32 {
        self.original_value
    }
    /// Часть `LinkCvar(name, CVAR_VALUE)`: имя + `m_bForceUpdate = true`
    /// + `UpdateCvar()` + `m_bForceUpdate = false`. Возвращает значение
    /// cvar из движка; вызывающий виджет затем зовёт свой
    /// `UpdateEditable` (как в C после `SetOriginalValue`).
    fn link_cvar_force(&mut self, name: &str, eng: &mut dyn EngFuncs) -> f32 {
        self.cvar_name = Some(name.to_owned());
        let val = eng.get_cvar_float(name);
        self.set_original_value(val, eng);
        val
    }
    /// `SetOriginalValue(val)`: `m_flValue = m_flOriginalValue = val`,
    /// затем `SetCvarValue(m_flOriginalValue)`.
    pub fn set_original_value(&mut self, val: f32, eng: &mut dyn EngFuncs) {
        self.value = val;
        self.original_value = val;
        self.set_cvar_value(self.original_value, eng);
    }
    /// `SetCvarValue(value)`: `m_flValue = value`; при
    /// `bUpdateImmediately` — сразу `WriteCvar()` в движок.
    pub fn set_cvar_value(&mut self, value: f32, eng: &mut dyn EngFuncs) {
        self.value = value;
        if self.b_update_immediately {
            self.write_cvar(eng);
        }
    }
    /// `WriteCvar()` без `onCvarWrite`: `CvarSetValue(name, m_flValue)`.
    /// Без связанного имени в C ассертится/не вызывается — здесь no-op.
    pub fn write_cvar(&self, eng: &mut dyn EngFuncs) {
        if let Some(name) = &self.cvar_name {
            eng.cvar_set_value(name, self.value);
        }
    }
}

// --- dedup: CMenuCheckBox минимум (CheckBox.h/.cpp) ---

/// dedup: `CMenuCheckBox : public CMenuEditable` — ctor как в C
/// (size 32x32, `bChecked = false`, `QMF_DROPSHADOW`, картинки cb_*),
/// `LinkCvar(name)` → `CVAR_VALUE`, `UpdateEditable()`:
/// `bChecked = !!GetCvarFloat(name)`, `WriteCvar` из Editable.
/// `KeyUp`-семантика переключения — [`Self::toggle`].
#[derive(Debug, Clone, PartialEq)]
pub struct CMenuCheckBox {
    pub base: MenuBaseItem,
    pub editable: CMenuEditable,
    /// `bChecked` (public в C; GetConfig пишет поле напрямую).
    pub b_checked: bool,
    pub b_invert_mask: bool,
    pub b_change_on_pressed: bool,
    pub empty_pic: String,
    pub focus_pic: String,
    pub press_pic: String,
    pub check_pic: String,
    pub grayed_pic: String,
    pub i_mask: u32,
}

impl Default for CMenuCheckBox {
    fn default() -> Self {
        Self::new()
    }
}

impl CMenuCheckBox {
    pub fn new() -> Self {
        let mut base = MenuBaseItem::new();
        base.set_size(32, 32);
        base.add_flag(QMF_DROPSHADOW);
        Self {
            base,
            editable: CMenuEditable::new(),
            b_checked: false,
            b_invert_mask: false,
            b_change_on_pressed: false,
            empty_pic: "gfx/shell/cb_empty".to_owned(),
            focus_pic: "gfx/shell/cb_over".to_owned(),
            press_pic: "gfx/shell/cb_down".to_owned(),
            check_pic: "gfx/shell/cb_checked".to_owned(),
            grayed_pic: "gfx/shell/cb_disabled".to_owned(),
            i_mask: 0,
        }
    }
    /// `LinkCvar(name)` (CheckBox.h): `CVAR_VALUE` + `UpdateEditable`.
    pub fn link_cvar(&mut self, name: &str, eng: &mut dyn EngFuncs) {
        self.editable.link_cvar_force(name, eng);
        self.update_editable(eng);
    }
    /// `UpdateEditable()`: `bChecked = !!GetCvarFloat(m_szCvarName)`
    /// (в Rust `!= 0.0` эквивалентно `!!` и для NaN).
    pub fn update_editable(&mut self, eng: &mut dyn EngFuncs) {
        if let Some(name) = self.editable.cvar_name().map(str::to_owned) {
            self.b_checked = eng.get_cvar_float(&name) != 0.0;
        }
    }
    pub fn write_cvar(&self, eng: &mut dyn EngFuncs) {
        self.editable.write_cvar(eng);
    }
    pub fn set_cvar_value(&mut self, value: f32, eng: &mut dyn EngFuncs) {
        self.editable.set_cvar_value(value, eng);
    }
    /// Переключение как в `KeyUp` при `!bChangeOnPressed` (без звука/
    /// фокуса — внешняя часть виджета): `bChecked = !bChecked`,
    /// `SetCvarValue(bChecked)`; событие `QM_CHANGED` после этого
    /// диспетчер экрана (`on_invert_mouse_changed` и т.д.).
    pub fn toggle(&mut self, eng: &mut dyn EngFuncs) {
        self.b_checked = !self.b_checked;
        let v = if self.b_checked { 1.0 } else { 0.0 };
        self.editable.set_cvar_value(v, eng);
    }
    pub fn set_name_and_status(&mut self, name: &str, status: &str) {
        self.base.set_name_and_status(name, status);
    }
    pub fn set_coord(&mut self, x: i32, y: i32) {
        self.base.set_coord(x, y);
    }
    pub fn set_grayed(&mut self, grayed: bool) {
        self.base.set_grayed(grayed);
    }
    pub fn is_grayed(&self) -> bool {
        self.base.is_grayed()
    }
}

// --- dedup: CMenuSlider минимум (Slider.h/.cpp) ---

/// dedup: `CMenuSlider : public CMenuEditable` — ctor как в C
/// (size `200 x (2 + 6*2)`, `m_flRange = 1.0`, `QMF_DROPSHADOW`),
/// `Setup(min, max, range)`, `SetCurrentValue` тернарным клампом,
/// `LinkCvar` → `CVAR_VALUE`, `UpdateEditable()`: `m_flCurValue =
/// GetCvarFloat(name)`, `WriteCvar` из Editable.
#[derive(Debug, Clone, PartialEq)]
pub struct CMenuSlider {
    pub base: MenuBaseItem,
    pub editable: CMenuEditable,
    min_value: f32,
    max_value: f32,
    cur_value: f32,
    range: f32,
    pub i_keep_slider: i32,
    pub slider_outline_width: i32,
}

impl Default for CMenuSlider {
    fn default() -> Self {
        Self::new()
    }
}

impl CMenuSlider {
    pub fn new() -> Self {
        let mut base = MenuBaseItem::new();
        base.set_size(200, 2 + 6 * 2);
        base.add_flag(QMF_DROPSHADOW);
        Self {
            base,
            editable: CMenuEditable::new(),
            min_value: 0.0,
            max_value: 0.0,
            cur_value: 0.0,
            range: 1.0,
            i_keep_slider: 0,
            slider_outline_width: 6,
        }
    }
    /// `Setup(float minValue, float maxValue, float range)`.
    pub fn setup(&mut self, min_value: f32, max_value: f32, range: f32) {
        self.min_value = min_value;
        self.max_value = max_value;
        self.range = range;
    }
    pub fn min_value(&self) -> f32 {
        self.min_value
    }
    pub fn max_value(&self) -> f32 {
        self.max_value
    }
    pub fn range(&self) -> f32 {
        self.range
    }
    /// `SetCurrentValue(float)`: `> max -> max`, `< min -> min`, иначе как есть.
    pub fn set_current_value(&mut self, cur_value: f32) {
        self.cur_value = if cur_value > self.max_value {
            self.max_value
        } else if cur_value < self.min_value {
            self.min_value
        } else {
            cur_value
        };
    }
    /// `GetCurrentValue()`.
    pub fn get_current_value(&self) -> f32 {
        self.cur_value
    }
    /// `LinkCvar(name)` (Slider.h): `CVAR_VALUE` + `UpdateEditable`.
    pub fn link_cvar(&mut self, name: &str, eng: &mut dyn EngFuncs) {
        self.editable.link_cvar_force(name, eng);
        self.update_editable(eng);
    }
    /// `UpdateEditable()`: `m_flCurValue = GetCvarFloat(m_szCvarName)`.
    pub fn update_editable(&mut self, eng: &mut dyn EngFuncs) {
        if let Some(name) = self.editable.cvar_name().map(str::to_owned) {
            self.cur_value = eng.get_cvar_float(&name);
        }
    }
    pub fn write_cvar(&self, eng: &mut dyn EngFuncs) {
        self.editable.write_cvar(eng);
    }
    pub fn set_cvar_value(&mut self, value: f32, eng: &mut dyn EngFuncs) {
        self.editable.set_cvar_value(value, eng);
    }
    /// Синхронизация как в `KeyDown` слайдера: `SetCvarValue(m_flCurValue)`.
    pub fn apply_current_value(&mut self, eng: &mut dyn EngFuncs) {
        let v = self.cur_value;
        self.editable.set_cvar_value(v, eng);
    }
    pub fn set_name_and_status(&mut self, name: &str, status: &str) {
        self.base.set_name_and_status(name, status);
    }
    pub fn set_coord(&mut self, x: i32, y: i32) {
        self.base.set_coord(x, y);
    }
}

// --- dedup: CMenuPicButton минимум (PicButton.h) ---

/// dedup: действие `onReleased`-колбэка кнопки экрана. В C это
/// `VoidCb(&CAdvancedControls::SaveAndPopMenu)` у `done` и
/// `UI_InputDevices_Menu` у `inputDev`; здесь — значение поля,
/// диспетчер экрана зовёт соответствующий метод.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PicButtonAction {
    #[default]
    None,
    SaveAndPopMenu,
    InputDevicesMenu,
}

/// dedup: `CMenuPicButton : public CMenuBaseItem` — только используемое
/// экраном: `SetNameAndStatus`, `SetPicture(EDefaultBtns)`, `SetCoord`,
/// `SetGrayed`, поле `onReleased` (см. [`PicButtonAction`]).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CMenuPicButton {
    pub base: MenuBaseItem,
    pub picture_id: Option<EDefaultBtns>,
    pub picture_path: Option<String>,
    pub on_released: PicButtonAction,
}

impl CMenuPicButton {
    pub fn new() -> Self {
        Self::default()
    }
    /// `SetPicture(EDefaultBtns ID)`.
    pub fn set_picture_id(&mut self, id: EDefaultBtns) {
        self.picture_id = Some(id);
        self.picture_path = None;
    }
    /// `SetPicture(const char *filename)`.
    pub fn set_picture_path(&mut self, filename: &str) {
        self.picture_path = Some(filename.to_owned());
        self.picture_id = None;
    }
    pub fn set_name_and_status(&mut self, name: &str, status: &str) {
        self.base.set_name_and_status(name, status);
    }
    pub fn set_coord(&mut self, x: i32, y: i32) {
        self.base.set_coord(x, y);
    }
    pub fn set_grayed(&mut self, grayed: bool) {
        self.base.set_grayed(grayed);
    }
    pub fn is_grayed(&self) -> bool {
        self.base.is_grayed()
    }
}

// --- dedup: CMenuFramework минимум (Framework.h + BaseWindow) ---

/// dedup: идентификатор элемента экрана в порядке `AddItem` из `_Init`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuItemId {
    Background,
    Banner,
    Done,
    InputDev,
    Crosshair,
    InvertMouse,
    MouseLook,
    LookSpring,
    LookStrafe,
    LookFilter,
    AutoAim,
    Sensitivity,
}

/// dedup: `CMenuFramework : public CMenuBaseWindow` — только поля
/// `background`/`banner`, имя окна, список `AddItem` и методы
/// `Show`/`Hide`/`SaveAndPopMenu` (BaseWindow.cpp: `ClientCmd(FALSE,
/// "trysaveconfig\n")` + `Hide()`). Стек окон/анимации — за пределами
/// этого файла, здесь `shown`/`popped` флаги состояния.
#[derive(Debug, Clone, PartialEq)]
pub struct CMenuFramework {
    pub name: String,
    pub background: CMenuBackgroundBitmap,
    pub banner: CMenuBannerBitmap,
    pub items: Vec<MenuItemId>,
    pub shown: bool,
    pub popped: bool,
}

impl CMenuFramework {
    /// `CMenuFramework(const char *name)`.
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            background: CMenuBackgroundBitmap::new(),
            banner: CMenuBannerBitmap::new(),
            items: Vec::new(),
            shown: false,
            popped: false,
        }
    }
    /// `AddItem(item)`: порядок добавления = порядок отрисовки.
    pub fn add_item(&mut self, item: MenuItemId) {
        self.items.push(item);
    }
    /// `Show()` (Framework.cpp/BasWindow.cpp): окно на стеке, видно.
    pub fn show(&mut self) {
        self.shown = true;
        self.popped = false;
    }
    /// `Hide()`: снятие со стека (звук/анимация окна — вне файла).
    pub fn hide(&mut self) {
        self.shown = false;
        self.popped = true;
    }
    /// `CMenuBaseWindow::SaveAndPopMenu()`: `trysaveconfig` + `Hide()`.
    pub fn save_and_pop_menu(&mut self, eng: &mut dyn EngFuncs) {
        eng.client_cmd(false, "trysaveconfig\n");
        self.hide();
    }
}

// --- dedup: отрисовка за трейтом ---

/// Одна команда отрисовки элемента экрана. Собственного `Draw` у
/// `CAdvancedControls` в C нет (рисуют виджеты фреймворка), поэтому
/// здесь фиксируется снимок элемента в порядке `AddItem`.
#[derive(Debug, Clone, PartialEq)]
pub enum DrawCmd {
    Background { picture: String },
    Banner { picture: String },
    PicButton {
        id: MenuItemId,
        pos: Point,
        size: Size,
        name: String,
        status_text: String,
        flags: u32,
        picture_id: Option<EDefaultBtns>,
        picture_path: Option<String>,
    },
    CheckBox {
        id: MenuItemId,
        pos: Point,
        size: Size,
        name: String,
        status_text: String,
        flags: u32,
        checked: bool,
    },
    Slider {
        id: MenuItemId,
        pos: Point,
        size: Size,
        name: String,
        status_text: String,
        flags: u32,
        cur_value: f32,
        min_value: f32,
        max_value: f32,
    },
}

/// dedup: отрисовка экрана за трейтом (в C — `Draw` виджетов
/// `CMenuFramework`/`CMenuBaseItem` через `EngFuncs`/`UI_Draw*`).
pub trait UiDraw {
    fn draw_item(&mut self, cmd: &DrawCmd);
}

/// Записывающая реализация [`UiDraw`] для тестов и разбора команд.
#[derive(Debug, Default)]
pub struct RecordingUi {
    pub calls: Vec<DrawCmd>,
}

impl RecordingUi {
    pub fn new() -> Self {
        Self::default()
    }
}

impl UiDraw for RecordingUi {
    fn draw_item(&mut self, cmd: &DrawCmd) {
        self.calls.push(cmd.clone());
    }
}

// --- Порт AdvancedControls.cpp: CAdvancedControls ---

/// `CAdvancedControls : public CMenuFramework` (AdvancedControls.cpp:31).
/// База — композиция [`CMenuFramework`] вместо наследования; поля
/// виджетов — как объявлены в C (`done`, `inputDev`, чекбоксы, слайдер).
#[derive(Debug, Clone, PartialEq)]
pub struct CAdvancedControls {
    /// База `CMenuFramework` (`background`, `banner`, `AddItem`, …).
    pub framework: CMenuFramework,
    pub done: CMenuPicButton,
    pub input_dev: CMenuPicButton,
    pub crosshair: CMenuCheckBox,
    pub invert_mouse: CMenuCheckBox,
    pub mouse_look: CMenuCheckBox,
    pub look_spring: CMenuCheckBox,
    pub look_strafe: CMenuCheckBox,
    pub look_filter: CMenuCheckBox,
    pub autoaim: CMenuCheckBox,
    pub sensitivity: CMenuSlider,
}

impl Default for CAdvancedControls {
    fn default() -> Self {
        Self::new()
    }
}

impl CAdvancedControls {
    /// Ctor: `CMenuFramework("CAdvancedControls")`, виджеты по умолчанию.
    pub fn new() -> Self {
        Self {
            framework: CMenuFramework::new("CAdvancedControls"),
            done: CMenuPicButton::new(),
            input_dev: CMenuPicButton::new(),
            crosshair: CMenuCheckBox::new(),
            invert_mouse: CMenuCheckBox::new(),
            mouse_look: CMenuCheckBox::new(),
            look_spring: CMenuCheckBox::new(),
            look_strafe: CMenuCheckBox::new(),
            look_filter: CMenuCheckBox::new(),
            autoaim: CMenuCheckBox::new(),
            sensitivity: CMenuSlider::new(),
        }
    }

    /// `_Init()` (`UI_AdvControls_Init`, AdvancedControls.cpp:144):
    /// баннер, имена/статусы/флаги/координаты всех виджетов в порядке C,
    /// `sensitivity.Setup(0.0, 20.0, 0.1)`, серость `inputDev` при
    /// `CL_IsActive() && !GetCvarFloat("host_serverstate")`, затем
    /// `AddItem` в порядке: background, banner, done, inputDev,
    /// crosshair, invertMouse, mouseLook, lookSpring, lookStrafe,
    /// lookFilter, autoaim, sensitivity.
    /// Колбэки C: `done.onReleased = SaveAndPopMenu`,
    /// `invertMouse.onChanged = PitchInvert`,
    /// `mouseLook.onChanged = ToggleLookCheckboxes(true)`,
    /// `inputDev.onReleased = UI_InputDevices_Menu` — см.
    /// [`Self::press_done`], [`Self::press_input_dev`],
    /// [`Self::toggle_invert_mouse`], [`Self::toggle_mouse_look`].
    /// Строки `L(..)` — ключи локализации, хранятся как есть.
    pub fn init(&mut self, eng: &mut dyn EngFuncs) {
        self.framework.banner.set_picture(ART_BANNER);

        self.done.set_name_and_status(
            "Done",
            "save changed and go back to the Customize Menu",
        );
        self.done.set_picture_id(PC_DONE);
        self.done.on_released = PicButtonAction::SaveAndPopMenu;
        self.done.set_coord(72, 680);

        self.crosshair
            .set_name_and_status("Crosshair", "Enable the weapon aiming crosshair");
        self.crosshair.base.add_flag(QMF_NOTIFY);
        self.crosshair.set_coord(72, 280);

        self.invert_mouse
            .set_name_and_status("GameUI_ReverseMouse", "GameUI_ReverseMouseLabel");
        self.invert_mouse.base.add_flag(QMF_NOTIFY);
        self.invert_mouse.set_coord(72, 330);

        self.mouse_look
            .set_name_and_status("GameUI_MouseLook", "GameUI_MouseLookLabel");
        self.mouse_look.base.add_flag(QMF_NOTIFY);
        self.mouse_look.set_coord(72, 380);

        self.look_spring.set_name_and_status(
            "Look spring",
            "Causes the screen to 'spring' back to looking straight ahead when you move forward",
        );
        self.look_spring.base.add_flag(QMF_NOTIFY);
        self.look_spring.set_coord(72, 430);

        self.look_strafe.set_name_and_status(
            "Look strafe",
            "In combination with your mouse look modifier, causes left-right movements to strafe instead of turn",
        );
        self.look_strafe.base.add_flag(QMF_NOTIFY);
        self.look_strafe.set_coord(72, 480);

        self.look_filter
            .set_name_and_status("GameUI_MouseFilter", "GameUI_MouseFilterLabel");
        self.look_filter.base.add_flag(QMF_NOTIFY);
        self.look_filter.set_coord(72, 530);

        self.autoaim
            .set_name_and_status("GameUI_AutoAim", "GameUI_AutoaimLabel");
        self.autoaim.base.add_flag(QMF_NOTIFY);
        self.autoaim.set_coord(72, 580);

        self.sensitivity.set_name_and_status(
            "GameUI_MouseSensitivity",
            "Set in-game mouse sensitivity",
        );
        self.sensitivity.setup(0.0, 20.0, 0.1);
        self.sensitivity.set_coord(72, 660);

        self.input_dev
            .set_name_and_status("Input devices", "Toggle mouse, touch controls");
        self.input_dev.on_released = PicButtonAction::InputDevicesMenu;
        self.input_dev.base.add_flag(QMF_NOTIFY);
        if eng.cl_is_active() && eng.get_cvar_float("host_serverstate") == 0.0 {
            self.input_dev.set_grayed(true);
        }
        self.input_dev.set_coord(72, 230);

        self.framework.add_item(MenuItemId::Background);
        self.framework.add_item(MenuItemId::Banner);
        self.framework.add_item(MenuItemId::Done);
        self.framework.add_item(MenuItemId::InputDev);
        self.framework.add_item(MenuItemId::Crosshair);
        self.framework.add_item(MenuItemId::InvertMouse);
        self.framework.add_item(MenuItemId::MouseLook);
        self.framework.add_item(MenuItemId::LookSpring);
        self.framework.add_item(MenuItemId::LookStrafe);
        self.framework.add_item(MenuItemId::LookFilter);
        self.framework.add_item(MenuItemId::AutoAim);
        self.framework.add_item(MenuItemId::Sensitivity);
    }

    /// `_VidInit()`: только `GetConfig()`.
    pub fn vid_init(&mut self, eng: &mut dyn EngFuncs) {
        self.get_config(eng);
    }

    /// `GetConfig()` (AdvancedControls.cpp:66): `invertMouse.bChecked =
    /// true` только при `m_pitch < 0` (без else — как в C, поле пишется
    /// напрямую, `m_flValue` не синхронизируется); `mouseLook` — по
    /// `KEY_GetState("in_mlook")`: есть кнопка → `state & 1`, нет →
    /// `SetGrayed(true)` + `bChecked = true`; линковка cvar'ов в порядке
    /// C; финал — `ToggleLookCheckboxes(false)`.
    pub fn get_config(&mut self, eng: &mut dyn EngFuncs) {
        if eng.get_cvar_float("m_pitch") < 0.0 {
            self.invert_mouse.b_checked = true;
        }

        match eng.key_get_state("in_mlook") {
            Some(mlook) => {
                self.mouse_look.b_checked = mlook.state & 1 != 0;
            }
            None => {
                self.mouse_look.set_grayed(true);
                self.mouse_look.b_checked = true;
            }
        }

        self.crosshair.link_cvar("crosshair", eng);
        self.look_spring.link_cvar("lookspring", eng);
        self.look_strafe.link_cvar("lookstrafe", eng);
        self.look_filter.link_cvar("look_filter", eng);

        self.autoaim.link_cvar("sv_aim", eng);
        self.sensitivity.link_cvar("sensitivity", eng);

        self.toggle_look_checkboxes(false, eng);
    }

    /// `PitchInvert()` (AdvancedControls.cpp:98): знак `m_pitch`
    /// приводится к состоянию `invertMouse.bChecked` (`-m_pitch`),
    /// только при несовпадении знаков; `m_pitch == 0` не трогается.
    pub fn pitch_invert(&mut self, eng: &mut dyn EngFuncs) {
        let invert = self.invert_mouse.b_checked;
        let m_pitch = eng.get_cvar_float("m_pitch");
        if (invert && m_pitch > 0.0) || (!invert && m_pitch < 0.0) {
            eng.cvar_set_value("m_pitch", -m_pitch);
        }
    }

    /// `ToggleLookCheckboxes(bool write)` (AdvancedControls.cpp:109):
    /// `lookSpring`/`lookStrafe` серые при включённом `mouseLook`;
    /// при `write` — `ClientCmd(FALSE, "+mlook\nbind _force_write\n")`
    /// или `"-mlook\nbind _force_write\n"`.
    pub fn toggle_look_checkboxes(&mut self, write: bool, eng: &mut dyn EngFuncs) {
        let checked = self.mouse_look.b_checked;
        self.look_spring.set_grayed(checked);
        self.look_strafe.set_grayed(checked);

        if write {
            if checked {
                eng.client_cmd(false, "+mlook\nbind _force_write\n");
            } else {
                eng.client_cmd(false, "-mlook\nbind _force_write\n");
            }
        }
    }

    /// `SaveAndPopMenu()` (AdvancedControls.cpp:123): `WriteCvar` в
    /// порядке C (crosshair, lookSpring, lookStrafe, lookFilter, затем
    /// `m_filter` только если `GetCvarString("m_filter")[0] != 0` —
    /// значение `lookFilter.bChecked` как float, autoaim, sensitivity),
    /// `ToggleLookCheckboxes(true)`, база
    /// `CMenuFramework::SaveAndPopMenu()`.
    pub fn save_and_pop_menu(&mut self, eng: &mut dyn EngFuncs) {
        self.crosshair.write_cvar(eng);
        self.look_spring.write_cvar(eng);
        self.look_strafe.write_cvar(eng);
        self.look_filter.write_cvar(eng);
        if !eng.get_cvar_string("m_filter").is_empty() {
            let v = if self.look_filter.b_checked { 1.0 } else { 0.0 };
            eng.cvar_set_value("m_filter", v);
        }
        self.autoaim.write_cvar(eng);
        self.sensitivity.write_cvar(eng);

        self.toggle_look_checkboxes(true, eng);

        self.framework.save_and_pop_menu(eng);
    }

    // --- диспетчеры колбэков C (onReleased/onChanged) ---

    /// `done.onReleased = VoidCb(&CAdvancedControls::SaveAndPopMenu)`.
    pub fn press_done(&mut self, eng: &mut dyn EngFuncs) {
        if self.done.on_released == PicButtonAction::SaveAndPopMenu {
            self.save_and_pop_menu(eng);
        }
    }

    /// `inputDev.onReleased = UI_InputDevices_Menu`.
    pub fn press_input_dev(&mut self, opener: &mut dyn InputDevicesOpener) {
        if self.input_dev.on_released == PicButtonAction::InputDevicesMenu {
            opener.ui_input_devices_menu();
        }
    }

    /// Переключение `invertMouse` как в `CMenuCheckBox::KeyUp` (без
    /// звука/фокуса): `toggle` + `QM_CHANGED` → `PitchInvert`.
    pub fn toggle_invert_mouse(&mut self, eng: &mut dyn EngFuncs) {
        self.invert_mouse.toggle(eng);
        self.pitch_invert(eng);
    }

    /// Переключение `mouseLook`: `toggle` + `QM_CHANGED` →
    /// `ToggleLookCheckboxes(true)` (SET_EVENT в `_Init`).
    pub fn toggle_mouse_look(&mut self, eng: &mut dyn EngFuncs) {
        self.mouse_look.toggle(eng);
        self.toggle_look_checkboxes(true, eng);
    }

    /// `Show()` базы `CMenuFramework`.
    pub fn show(&mut self) {
        self.framework.show();
    }

    /// Команды отрисовки в порядке `AddItem` (собственного `Draw` у
    /// экрана в C нет — рисуют виджеты фреймворка).
    pub fn draw_commands(&self) -> Vec<DrawCmd> {
        self.framework
            .items
            .iter()
            .map(|id| self.item_command(*id))
            .collect()
    }

    fn item_command(&self, id: MenuItemId) -> DrawCmd {
        match id {
            MenuItemId::Background => DrawCmd::Background {
                picture: self.framework.background.picture.clone(),
            },
            MenuItemId::Banner => DrawCmd::Banner {
                picture: self.framework.banner.picture.clone(),
            },
            MenuItemId::Done => pic_cmd(id, &self.done),
            MenuItemId::InputDev => pic_cmd(id, &self.input_dev),
            MenuItemId::Crosshair => check_cmd(id, &self.crosshair),
            MenuItemId::InvertMouse => check_cmd(id, &self.invert_mouse),
            MenuItemId::MouseLook => check_cmd(id, &self.mouse_look),
            MenuItemId::LookSpring => check_cmd(id, &self.look_spring),
            MenuItemId::LookStrafe => check_cmd(id, &self.look_strafe),
            MenuItemId::LookFilter => check_cmd(id, &self.look_filter),
            MenuItemId::AutoAim => check_cmd(id, &self.autoaim),
            MenuItemId::Sensitivity => DrawCmd::Slider {
                id,
                pos: self.sensitivity.base.pos,
                size: self.sensitivity.base.size,
                name: self.sensitivity.base.name.clone(),
                status_text: self.sensitivity.base.status_text.clone(),
                flags: self.sensitivity.base.i_flags,
                cur_value: self.sensitivity.get_current_value(),
                min_value: self.sensitivity.min_value(),
                max_value: self.sensitivity.max_value(),
            },
        }
    }

    /// `Draw` виджетов фреймворка через [`UiDraw`] в порядке `AddItem`.
    pub fn draw(&self, ui: &mut dyn UiDraw) {
        for cmd in self.draw_commands() {
            ui.draw_item(&cmd);
        }
    }
}

fn pic_cmd(id: MenuItemId, b: &CMenuPicButton) -> DrawCmd {
    DrawCmd::PicButton {
        id,
        pos: b.base.pos,
        size: b.base.size,
        name: b.base.name.clone(),
        status_text: b.base.status_text.clone(),
        flags: b.base.i_flags,
        picture_id: b.picture_id,
        picture_path: b.picture_path.clone(),
    }
}

fn check_cmd(id: MenuItemId, c: &CMenuCheckBox) -> DrawCmd {
    DrawCmd::CheckBox {
        id,
        pos: c.base.pos,
        size: c.base.size,
        name: c.base.name.clone(),
        status_text: c.base.status_text.clone(),
        flags: c.base.i_flags,
        checked: c.b_checked,
    }
}

/// `UI_AdvControls_Precache()` (AdvancedControls.cpp:221):
/// `EngFuncs::PIC_Load(ART_BANNER)`.
pub fn ui_adv_controls_precache(eng: &mut dyn EngFuncs) {
    eng.pic_load(ART_BANNER);
}

/// `UI_AdvControls_Menu()` (AdvancedControls.cpp:231): `uiAdvControls.Show()`.
pub fn ui_adv_controls_menu(screen: &mut CAdvancedControls) {
    screen.show();
}

/// dedup-зеркало статика C `static CAdvancedControls uiAdvControls;`
/// (AdvancedControls.cpp:59) для `ADD_MENU(menu_advcontrols, ..)`.
pub fn global_adv_controls() -> &'static std::sync::Mutex<CAdvancedControls> {
    static GLOBAL: std::sync::OnceLock<std::sync::Mutex<CAdvancedControls>> =
        std::sync::OnceLock::new();
    GLOBAL.get_or_init(|| std::sync::Mutex::new(CAdvancedControls::new()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// Тестовый движок: cvar-карты + запись команд/установок.
    #[derive(Default)]
    struct TestEng {
        floats: HashMap<String, f32>,
        strings: HashMap<String, String>,
        sets: Vec<(String, f32)>,
        cmds: Vec<(bool, String)>,
        pics: Vec<String>,
        mlook: Option<i32>,
        cl_active: bool,
    }

    impl TestEng {
        fn with_cvars(pairs: &[(&str, f32)]) -> Self {
            let mut e = Self::default();
            for (k, v) in pairs {
                e.floats.insert(k.to_string(), *v);
            }
            e
        }
    }

    impl EngFuncs for TestEng {
        fn get_cvar_float(&mut self, name: &str) -> f32 {
            *self.floats.get(name).unwrap_or(&0.0)
        }
        fn get_cvar_string(&mut self, name: &str) -> String {
            self.strings.get(name).cloned().unwrap_or_default()
        }
        fn cvar_set_value(&mut self, name: &str, value: f32) {
            self.sets.push((name.to_owned(), value));
            self.floats.insert(name.to_owned(), value);
        }
        fn client_cmd(&mut self, immediate: bool, cmd: &str) {
            self.cmds.push((immediate, cmd.to_owned()));
        }
        fn key_get_state(&mut self, name: &str) -> Option<KButton> {
            assert_eq!(name, "in_mlook");
            self.mlook.map(|state| KButton { state })
        }
        fn pic_load(&mut self, path: &str) {
            self.pics.push(path.to_owned());
        }
        fn cl_is_active(&self) -> bool {
            self.cl_active
        }
    }

    #[derive(Default)]
    struct RecordingOpener {
        calls: u32,
    }

    impl InputDevicesOpener for RecordingOpener {
        fn ui_input_devices_menu(&mut self) {
            self.calls += 1;
        }
    }

    fn screen_with(eng: &mut TestEng) -> CAdvancedControls {
        let mut s = CAdvancedControls::new();
        s.init(eng);
        s
    }

    #[test]
    fn init_layout_and_item_order() {
        let mut eng = TestEng::default();
        let s = screen_with(&mut eng);

        assert_eq!(s.framework.name, "CAdvancedControls");
        assert_eq!(s.framework.banner.picture, ART_BANNER);
        assert_eq!(s.done.base.name, "Done");
        assert_eq!(
            s.done.base.status_text,
            "save changed and go back to the Customize Menu"
        );
        assert_eq!(s.done.picture_id, Some(PC_DONE));
        assert_eq!(EDefaultBtns::Done as i32, 19);
        assert_eq!(s.done.on_released, PicButtonAction::SaveAndPopMenu);

        // Координаты из _Init дословно.
        let coords: Vec<(String, Point)> = vec![
            ("inputDev".into(), s.input_dev.base.pos),
            ("crosshair".into(), s.crosshair.base.pos),
            ("invertMouse".into(), s.invert_mouse.base.pos),
            ("mouseLook".into(), s.mouse_look.base.pos),
            ("lookSpring".into(), s.look_spring.base.pos),
            ("lookStrafe".into(), s.look_strafe.base.pos),
            ("lookFilter".into(), s.look_filter.base.pos),
            ("autoaim".into(), s.autoaim.base.pos),
            ("sensitivity".into(), s.sensitivity.base.pos),
            ("done".into(), s.done.base.pos),
        ];
        assert_eq!(
            coords,
            vec![
                ("inputDev".into(), Point::new(72, 230)),
                ("crosshair".into(), Point::new(72, 280)),
                ("invertMouse".into(), Point::new(72, 330)),
                ("mouseLook".into(), Point::new(72, 380)),
                ("lookSpring".into(), Point::new(72, 430)),
                ("lookStrafe".into(), Point::new(72, 480)),
                ("lookFilter".into(), Point::new(72, 530)),
                ("autoaim".into(), Point::new(72, 580)),
                ("sensitivity".into(), Point::new(72, 660)),
                ("done".into(), Point::new(72, 680)),
            ]
        );

        // QMF_NOTIFY: все чекбоксы + inputDev; у done и sensitivity нет.
        for c in [
            &s.crosshair,
            &s.invert_mouse,
            &s.mouse_look,
            &s.look_spring,
            &s.look_strafe,
            &s.look_filter,
            &s.autoaim,
        ] {
            assert!(c.base.has_flag(QMF_NOTIFY), "{}", c.base.name);
        }
        assert!(s.input_dev.base.has_flag(QMF_NOTIFY));
        assert!(!s.done.base.has_flag(QMF_NOTIFY));
        assert!(!s.sensitivity.base.has_flag(QMF_NOTIFY));

        assert_eq!(s.sensitivity.base.name, "GameUI_MouseSensitivity");
        assert_eq!(s.sensitivity.min_value(), 0.0);
        assert_eq!(s.sensitivity.max_value(), 20.0);
        assert_eq!(s.sensitivity.range(), 0.1);
        assert_eq!(s.input_dev.on_released, PicButtonAction::InputDevicesMenu);
        assert_eq!(s.invert_mouse.base.name, "GameUI_ReverseMouse");
        assert_eq!(s.mouse_look.base.name, "GameUI_MouseLook");
        assert_eq!(s.autoaim.base.name, "GameUI_AutoAim");

        assert_eq!(
            s.framework.items,
            vec![
                MenuItemId::Background,
                MenuItemId::Banner,
                MenuItemId::Done,
                MenuItemId::InputDev,
                MenuItemId::Crosshair,
                MenuItemId::InvertMouse,
                MenuItemId::MouseLook,
                MenuItemId::LookSpring,
                MenuItemId::LookStrafe,
                MenuItemId::LookFilter,
                MenuItemId::AutoAim,
                MenuItemId::Sensitivity,
            ]
        );
    }

    #[test]
    fn init_input_dev_grayed_only_when_cl_active_and_no_server() {
        let mut eng = TestEng { cl_active: true, ..Default::default() };
        let s = screen_with(&mut eng);
        assert!(s.input_dev.is_grayed()); // host_serverstate = 0

        let mut eng = TestEng::with_cvars(&[("host_serverstate", 1.0)]);
        eng.cl_active = true;
        let s = screen_with(&mut eng);
        assert!(!s.input_dev.is_grayed());

        let mut eng = TestEng::default(); // CL неактивен
        let s = screen_with(&mut eng);
        assert!(!s.input_dev.is_grayed());
    }

    #[test]
    fn get_config_mlook_state_sets_checked_and_grays_spring_strafe() {
        let mut eng = TestEng::with_cvars(&[
            ("m_pitch", -0.5),
            ("crosshair", 1.0),
            ("lookspring", 0.0),
            ("lookstrafe", 1.0),
            ("look_filter", 0.0),
            ("sv_aim", 1.0),
            ("sensitivity", 3.5),
        ]);
        eng.mlook = Some(1);
        let mut s = screen_with(&mut eng);
        s.vid_init(&mut eng);

        assert!(s.invert_mouse.b_checked); // m_pitch < 0
        assert!(s.mouse_look.b_checked); // state & 1
        assert!(s.look_spring.is_grayed()); // ToggleLookCheckboxes(false)
        assert!(s.look_strafe.is_grayed());
        assert!(s.crosshair.b_checked);
        assert!(!s.look_spring.b_checked);
        assert!(s.look_strafe.b_checked);
        assert!(!s.look_filter.b_checked);
        assert!(s.autoaim.b_checked);
        assert_eq!(s.sensitivity.get_current_value(), 3.5);
        // Линковка: имена cvar и m_flValue (Editable).
        assert_eq!(s.crosshair.editable.cvar_name(), Some("crosshair"));
        assert_eq!(s.look_filter.editable.cvar_name(), Some("look_filter"));
        assert_eq!(s.autoaim.editable.cvar_name(), Some("sv_aim"));
        assert_eq!(s.sensitivity.editable.cvar_name(), Some("sensitivity"));
        assert_eq!(s.sensitivity.editable.cvar_value(), 3.5);
        // invert/mouseLook в C не линкуются.
        assert_eq!(s.invert_mouse.editable.cvar_name(), None);
        assert_eq!(s.mouse_look.editable.cvar_name(), None);
        // write=false: команд не было.
        assert!(eng.cmds.is_empty());
    }

    #[test]
    fn get_config_mlook_off_and_missing() {
        // Кнопка есть, state без бита 1: mouseLook выкл, spring/strafe активны.
        let mut eng = TestEng::with_cvars(&[("m_pitch", 0.5)]);
        eng.mlook = Some(0);
        let mut s = screen_with(&mut eng);
        s.get_config(&mut eng);
        assert!(!s.invert_mouse.b_checked); // m_pitch >= 0: ветки нет
        assert!(!s.mouse_look.b_checked);
        assert!(!s.look_spring.is_grayed());
        assert!(!s.look_strafe.is_grayed());

        // Кнопки нет (KEY_GetState = NULL): grayed + checked.
        let mut eng = TestEng::with_cvars(&[("m_pitch", 0.5)]);
        eng.mlook = None;
        let mut s = screen_with(&mut eng);
        s.get_config(&mut eng);
        assert!(s.mouse_look.is_grayed());
        assert!(s.mouse_look.b_checked);
        assert!(s.look_spring.is_grayed());
    }

    #[test]
    fn pitch_invert_matrix() {
        let cases: &[(bool, f32, Option<f32>)] = &[
            (true, 0.5, Some(-0.5)),
            (true, -0.5, None),
            (false, -0.5, Some(0.5)),
            (false, 0.5, None),
            (true, 0.0, None),
            (false, 0.0, None),
        ];
        for &(checked, pitch, expect) in cases {
            let mut eng = TestEng::with_cvars(&[("m_pitch", pitch)]);
            let mut s = CAdvancedControls::new();
            s.invert_mouse.b_checked = checked;
            s.pitch_invert(&mut eng);
            match expect {
                Some(v) => assert_eq!(eng.sets, vec![("m_pitch".to_owned(), v)]),
                None => assert!(eng.sets.is_empty(), "checked={checked} pitch={pitch}"),
            }
        }
    }

    #[test]
    fn toggle_look_checkboxes_write_commands() {
        let mut eng = TestEng::default();
        let mut s = CAdvancedControls::new();

        s.mouse_look.b_checked = true;
        s.toggle_look_checkboxes(true, &mut eng);
        assert!(s.look_spring.is_grayed() && s.look_strafe.is_grayed());

        s.mouse_look.b_checked = false;
        s.toggle_look_checkboxes(true, &mut eng);
        assert!(!s.look_spring.is_grayed() && !s.look_strafe.is_grayed());

        s.mouse_look.b_checked = true;
        s.toggle_look_checkboxes(false, &mut eng);
        assert_eq!(
            eng.cmds,
            vec![
                (false, "+mlook\nbind _force_write\n".to_owned()),
                (false, "-mlook\nbind _force_write\n".to_owned()),
            ]
        );
    }

    #[test]
    fn save_and_pop_menu_order_and_mfilter_guard() {
        let mut eng = TestEng::with_cvars(&[
            ("crosshair", 0.0),
            ("lookspring", 0.0),
            ("lookstrafe", 0.0),
            ("look_filter", 0.0),
            ("m_filter", 0.0),
            ("sv_aim", 0.0),
            ("sensitivity", 2.0),
        ]);
        eng.strings.insert("m_filter".to_owned(), "1".to_owned());
        eng.mlook = Some(1);
        let mut s = screen_with(&mut eng);
        s.get_config(&mut eng);

        // Переключения как KeyUp чекбоксов: value синхронизируется,
        // в движок пишется только на WriteCvar.
        s.crosshair.toggle(&mut eng);
        s.look_filter.toggle(&mut eng);
        assert!(eng.sets.is_empty());
        s.sensitivity.set_current_value(4.0);
        s.sensitivity.apply_current_value(&mut eng);

        s.press_done(&mut eng);
        assert_eq!(
            eng.sets,
            vec![
                ("crosshair".to_owned(), 1.0),
                ("lookspring".to_owned(), 0.0),
                ("lookstrafe".to_owned(), 0.0),
                ("look_filter".to_owned(), 1.0),
                ("m_filter".to_owned(), 1.0), // строка m_filter непуста
                ("sv_aim".to_owned(), 0.0),
                ("sensitivity".to_owned(), 4.0),
            ]
        );
        assert_eq!(
            eng.cmds,
            vec![
                (false, "+mlook\nbind _force_write\n".to_owned()),
                (false, "trysaveconfig\n".to_owned()),
            ]
        );
        assert!(!s.framework.shown && s.framework.popped);

        // Пустая строка m_filter: ветка пропускается (как в C).
        let mut eng2 = TestEng::with_cvars(&[("sensitivity", 2.0)]);
        eng2.mlook = Some(0);
        let mut s2 = screen_with(&mut eng2);
        s2.get_config(&mut eng2);
        s2.save_and_pop_menu(&mut eng2);
        assert!(!eng2.sets.iter().any(|(n, _)| n == "m_filter"));
        assert_eq!(
            eng2.sets,
            vec![
                ("crosshair".to_owned(), 0.0),
                ("lookspring".to_owned(), 0.0),
                ("lookstrafe".to_owned(), 0.0),
                ("look_filter".to_owned(), 0.0),
                ("sv_aim".to_owned(), 0.0),
                ("sensitivity".to_owned(), 2.0),
            ]
        );
        assert_eq!(
            eng2.cmds,
            vec![
                (false, "-mlook\nbind _force_write\n".to_owned()),
                (false, "trysaveconfig\n".to_owned()),
            ]
        );
    }

    #[test]
    fn on_changed_dispatch_invert_and_mouselook() {
        let mut eng = TestEng::with_cvars(&[("m_pitch", 0.5)]);
        eng.mlook = Some(0);
        let mut s = screen_with(&mut eng);
        s.get_config(&mut eng);

        // Включил ReverseMouse при m_pitch > 0 -> знак перевёрнут.
        s.toggle_invert_mouse(&mut eng);
        assert_eq!(eng.sets, vec![("m_pitch".to_owned(), -0.5)]);

        // Включил MouseLook -> +mlook и spring/strafe серые.
        s.toggle_mouse_look(&mut eng);
        assert!(s.mouse_look.b_checked);
        assert!(s.look_spring.is_grayed());
        assert_eq!(eng.cmds, vec![(false, "+mlook\nbind _force_write\n".to_owned())]);
    }

    #[test]
    fn precache_menu_show_and_input_dev_action() {
        let mut eng = TestEng::default();
        ui_adv_controls_precache(&mut eng);
        assert_eq!(eng.pics, vec![ART_BANNER.to_owned()]);

        let mut s = screen_with(&mut eng);
        ui_adv_controls_menu(&mut s);
        assert!(s.framework.shown);

        let mut opener = RecordingOpener::default();
        s.press_input_dev(&mut opener);
        assert_eq!(opener.calls, 1);
    }

    #[test]
    fn draw_commands_follow_additem_order() {
        let mut eng = TestEng::with_cvars(&[("crosshair", 1.0)]);
        eng.mlook = Some(1);
        let mut s = screen_with(&mut eng);
        s.get_config(&mut eng);

        let cmds = s.draw_commands();
        assert_eq!(cmds.len(), 12);
        assert_eq!(cmds[0], DrawCmd::Background { picture: String::new() });
        assert_eq!(
            cmds[1],
            DrawCmd::Banner { picture: ART_BANNER.to_owned() }
        );
        match &cmds[2] {
            DrawCmd::PicButton { id, picture_id, .. } => {
                assert_eq!(*id, MenuItemId::Done);
                assert_eq!(*picture_id, Some(PC_DONE));
            }
            other => panic!("ожидалась Done-кнопка, получено {other:?}"),
        }
        match &cmds[4] {
            DrawCmd::CheckBox { id, checked, .. } => {
                assert_eq!(*id, MenuItemId::Crosshair);
                assert!(*checked);
            }
            other => panic!("ожидался Crosshair, получено {other:?}"),
        }
        match &cmds[11] {
            DrawCmd::Slider { id, min_value, max_value, .. } => {
                assert_eq!(*id, MenuItemId::Sensitivity);
                assert_eq!((*min_value, *max_value), (0.0, 20.0));
            }
            other => panic!("ожидался Sensitivity, получено {other:?}"),
        }

        let mut ui = RecordingUi::new();
        s.draw(&mut ui);
        assert_eq!(ui.calls, cmds);
    }

    #[test]
    fn slider_set_current_value_clamps_and_checkbox_ctor_defaults() {
        let mut sl = CMenuSlider::new();
        sl.setup(0.0, 20.0, 0.1);
        sl.set_current_value(25.0);
        assert_eq!(sl.get_current_value(), 20.0);
        sl.set_current_value(-1.0);
        assert_eq!(sl.get_current_value(), 0.0);
        sl.set_current_value(3.5);
        assert_eq!(sl.get_current_value(), 3.5);

        let cb = CMenuCheckBox::new();
        assert!(!cb.b_checked);
        assert_eq!(cb.base.size, Size::new(32, 32));
        assert!(cb.base.has_flag(QMF_DROPSHADOW));
        assert_eq!(cb.check_pic, "gfx/shell/cb_checked");
    }
}
