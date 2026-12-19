//! Порт `xash3d/mainui/menus/InputDevices.cpp` (149 строк) —
//! `CMenuInputDevices`, меню устройств ввода (мышь/тач/джойстик/evdev).
//!
//! Оригинал целиком:
//! - `CMenuInputDevices : CMenuFramework("CMenuInputDevices")`, поля —
//!   `CMenuPicButton done, evdev` и `CMenuCheckBox mouse, touch, joystick`
//!   (cpp 32-49), один статик `uiInputDevices` (49);
//! - `GetConfig` (56-62): `LinkCvar` для трёх чекбоксов —
//!   `mouse -> "m_ignore"`, `touch -> "touch_enable"`,
//!   `joystick -> "joy_enable"` (у чекбокса `LinkCvar(name)` — это
//!   `CVAR_VALUE`: значение читается из cvar'а, `bChecked = !!float`);
//! - `SaveAndPopMenu` (64-70): `WriteCvar()` трёх чекбоксов в порядке
//!   mouse/touch/joystick, затем база (`ClientCmd(FALSE, "trysaveconfig\n")`
//!   + `Hide`, BaseWindow.cpp:80-84);
//! - `_Init` (78-133): `done` (`Done`/`Save changed and go back to the
//!   Customize Menu`, картинка `PC_DONE`, onReleased = SaveAndPopMenu,
//!   coord `72,680`); `mouse` (`Ignore mouse`, статус, `QMF_NOTIFY`,
//!   handler onChanged только `#ifndef __ANDROID__`: при установленном
//!   чекбоксе — статик `CMenuYesNoMessageBox(false)` с текстом
//!   `DISABLE_MOUSE_MESSAGE`, onNegative сбрасывает `mouse.bChecked`,
//!   `Show()`; coord `72,230`); `touch` (`Enable touch`, статус,
//!   `QMF_NOTIFY`, `72,280`); `joystick` (только имя-ключ
//!   `GameUI_JoystickLabel` и coord `72,330` — статуса и NOTIFY нет);
//!   `evdev` (имя/статус/`QMF_NOTIFY`/`72,380` всегда, но `AddItem(evdev)`
//!   — только `#ifdef __ANDROID__`; `onReleased.SetCommand(FALSE,
//!   "evdev_autodetect\n")` — т.е. выполнение на следующем кадре);
//!   порядок `AddItem`: `background`, `done`, `mouse`, `touch`,
//!   `joystick`, [`evdev`]. `banner.SetPicture(ART_BANNER)` и
//!   `AddItem(banner)` в оригинале закомментированы (80, 125) — не
//!   выполняются, константа [`ART_BANNER`] просто сохранена;
//! - `_VidInit` (136-139): только `GetConfig()`;
//! - `DrawAnimation` (37): безусловный `return true` (база не вызывается);
//! - `UI_InputDevices_Menu` (146-149): `uiInputDevices.Show()`.
//!
//! Движковые зависимости вынесены в локальные трейты ([`CvarOps`],
//! [`MenuWindowOps`], [`Localizer`]) и минимальные типы с пометкой
//! `dedup` — при сборке всего mainui они схлопнутся с настоящими
//! `EngFuncs`/`CEventCallback`/`CMenuYesNoMessageBox`/`L()`.
//! Колбэки C++, которые в этом файле привязаны к самому меню
//! (`VoidCb(&SaveAndPopMenu)`, `SetCommand`), представлены enum
//! [`ReleasedAction`], а handler мыши — [`MouseChangedAction`]:
//! замыкание с захватом `&mut self` в Rust-владельце виджетов не
//! выражается, а enum хранит ровно то, что присваивает оригинал.
//! Статик `uiInputDevices` заменён экземпляром у вызывающего +
//! свободной функцией [`ui_input_devices_menu`].

use std::ops::{Deref, DerefMut};

// ---------------------------------------------------------------------
// Константы оригинала
// ---------------------------------------------------------------------

/// `ART_BANNER` (cpp 30). В `_Init` используется только в закомментированной
/// строке `banner.SetPicture(ART_BANNER)` (cpp 80) — не выполняется.
pub const ART_BANNER: &str = "gfx/shell/head_advanced";
/// Имя меню в ctor базы: `CMenuFramework("CMenuInputDevices")` (cpp 43).
pub const MENU_NAME: &str = "CMenuInputDevices";
/// Cvar'ы из `GetConfig` (cpp 58-60).
pub const CVAR_MOUSE_IGNORE: &str = "m_ignore";
pub const CVAR_TOUCH_ENABLE: &str = "touch_enable";
pub const CVAR_JOY_ENABLE: &str = "joy_enable";
/// Команда базы в `SaveAndPopMenu` (BaseWindow.cpp:82) — dedup.
pub const TRYSAVECONFIG_COMMAND: &str = "trysaveconfig\n";
/// Команда кнопки evdev: `SetCommand(FALSE, "evdev_autodetect\n")` (cpp 122).
/// `FALSE` = не «сейчас», а `CmdExecuteNextFrameCb` -> `ClientCmd(FALSE, ..)`
/// (EventSystem.h:150-153) — dedup.
pub const EVDEV_COMMAND: &str = "evdev_autodetect\n";
/// Текст подтверждения отключения мыши (cpp 96-97): две C-строки
/// склеены без пробела после точки — сохранено как в оригинале.
pub const DISABLE_MOUSE_MESSAGE: &str = "If you do not have touchscreen, or joystick, you will not be able to play without mouse.Are you sure to disable mouse?";
/// Платформа сборки: `#ifdef __ANDROID__` (cpp 90, 130).
pub const IS_ANDROID: bool = cfg!(target_os = "android");

/// Координаты из `_Init` (cpp 85, 108, 113, 116, 121): все x = 72.
pub const DONE_COORD: (i32, i32) = (72, 680);
pub const MOUSE_COORD: (i32, i32) = (72, 230);
pub const TOUCH_COORD: (i32, i32) = (72, 280);
pub const JOYSTICK_COORD: (i32, i32) = (72, 330);
pub const EVDEV_COORD: (i32, i32) = (72, 380);

/// Флаги `QMF_*` (Primitive.h:56-69) — dedup.
pub const QMF_DROPSHADOW: u32 = 1 << 4;
pub const QMF_HASMOUSEFOCUS: u32 = 1 << 6;
pub const QMF_NOTIFY: u32 = 1 << 9;
pub const QMF_HIDDENBYPARENT: u32 = 1 << 30;

/// `PC_DONE` (BtnsBMPTable.h:40) — dedup, в этом файле нужен только он.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum EDefaultBtns {
    Done = 19,
}
impl EDefaultBtns {
    pub fn as_i32(self) -> i32 {
        self as i32
    }
}

/// Картинки чекбокса из его ctor (CheckBox.h:23-27, CheckBox.cpp:26-30) — dedup.
pub const UI_CHECKBOX_EMPTY: &str = "gfx/shell/cb_empty";
pub const UI_CHECKBOX_GRAYED: &str = "gfx/shell/cb_disabled";
pub const UI_CHECKBOX_FOCUS: &str = "gfx/shell/cb_over";
pub const UI_CHECKBOX_PRESSED: &str = "gfx/shell/cb_down";
pub const UI_CHECKBOX_ENABLED: &str = "gfx/shell/cb_checked";
/// Размер чекбокса из ctor: `SetSize(32, 32)` (CheckBox.cpp:25) — dedup.
pub const CHECKBOX_SIZE: (i32, i32) = (32, 32);
/// Размер pic-кнопки из ctor: `SetSize(240, 40)` (PicButton.cpp:47) — dedup.
pub const PIC_BUTTON_SIZE: (i32, i32) = (240, 40);

// ---------------------------------------------------------------------
// Трейты движковых зависимостей (dedup)
// ---------------------------------------------------------------------

/// dedup: `L(const char*)` (MenuStrings.cpp:488-503) — поиск перевода,
/// при промахе возвращает исходную строку. [`IdentityLocalizer`] ниже —
/// тот самый fallback.
pub trait Localizer {
    fn localize(&self, key: &str) -> String;
}

/// `L()` без словаря: ключ как есть (включая `GameUI_JoystickLabel`).
#[derive(Clone, Copy, Debug, Default)]
pub struct IdentityLocalizer;
impl Localizer for IdentityLocalizer {
    fn localize(&self, key: &str) -> String {
        key.to_owned()
    }
}

/// dedup: срез `EngFuncs`, нужный файлу через `LinkCvar`/`WriteCvar`
/// (`GetCvarFloat`/`CvarSetValue`, Editable.cpp:111, 149).
pub trait CvarOps {
    fn get_cvar_float(&self, name: &str) -> f32;
    fn set_cvar_value(&mut self, name: &str, value: f32);
}

/// dedup: окно базы (`CMenuFramework`/`CMenuBaseWindow`): `Show`, `Hide`,
/// `ClientCmd` (нужны `UI_InputDevices_Menu`, `SaveAndPopMenu` и
/// команде evdev). Весь `Framework::Show` (RootChanged + Init/VidInit +
/// стек) — территория трейта, здесь только вызов целиком.
pub trait MenuWindowOps {
    fn show(&mut self);
    fn hide(&mut self);
    fn client_cmd(&mut self, execute_now: bool, command: &str);
}

/// Записывающий стаб [`MenuWindowOps`] со счётчиками и журналом команд.
#[derive(Clone, Debug, Default)]
pub struct RecordingWindowOps {
    pub shown: usize,
    pub hidden: usize,
    pub commands: Vec<(bool, String)>,
}
impl MenuWindowOps for RecordingWindowOps {
    fn show(&mut self) {
        self.shown += 1;
    }
    fn hide(&mut self) {
        self.hidden += 1;
    }
    fn client_cmd(&mut self, execute_now: bool, command: &str) {
        self.commands.push((execute_now, command.to_owned()));
    }
}

// ---------------------------------------------------------------------
// Минимальные типы виджетов (dedup: BaseItem.h / PicButton.h /
// CheckBox.h / Editable.h / BaseWindow.h background)
// ---------------------------------------------------------------------

pub use xtypes::{Point, Size};

/// dedup: `CMenuBaseItem` в объёме этого файла (BaseItem.h): поля
/// `iFlags`/`pos`/`size`/`szName`/`szStatusText` + `SetNameAndStatus`/
/// `SetCoord`. `None` у имени/статуса — начальный NULL-указатель C++;
/// присваивания вида `mouse.szName = L(..)` в оригинале пишутся в поле
/// напрямую, в порте — тоже в поле.
#[derive(Clone, Debug, Default)]
pub struct MenuBaseItem {
    pub i_flags: u32,
    pub pos: Point,
    pub size: Size,
    pub sz_name: Option<String>,
    pub sz_status_text: Option<String>,
}
impl MenuBaseItem {
    pub fn new() -> Self {
        Self::default()
    }
    /// `SetNameAndStatus(name, status)` (BaseItem.h:152-157, без тега).
    pub fn set_name_and_status(&mut self, name: Option<&str>, status: Option<&str>) {
        self.sz_name = name.map(str::to_owned);
        self.sz_status_text = status.map(str::to_owned);
    }
    /// `SetCoord(x, y)` (BaseItem.h:144).
    pub fn set_coord(&mut self, x: i32, y: i32) {
        self.pos = Point::new(x, y);
    }
    pub fn set_size(&mut self, w: i32, h: i32) {
        self.size = Size::new(w, h);
    }
}
pub type CMenuBaseItem = MenuBaseItem;

/// dedup: содержимое `CEventCallback` ровно в тех присваиваниях, что
/// делаются в этом файле: `VoidCb(&CMenuInputDevices::SaveAndPopMenu)`
/// (cpp 84, `done`) и `SetCommand(execute_now, cmd)` (cpp 122, `evdev`;
/// FALSE -> `ClientCmd(FALSE, cmd)` в следующем кадре, EventSystem.h:150).
#[derive(Clone, Debug, Default, PartialEq)]
pub enum ReleasedAction {
    #[default]
    None,
    SaveAndPopMenu,
    Command {
        execute_now: bool,
        command: String,
    },
}
impl ReleasedAction {
    /// `onReleased.SetCommand(execute_now, sz)` (EventSystem.cpp:100-104).
    pub fn set_command(execute_now: bool, command: &str) -> Self {
        ReleasedAction::Command {
            execute_now,
            command: command.to_owned(),
        }
    }
}

/// dedup: `CMenuPicButton` в объёме файла (PicButton.h/.cpp:31-55):
/// ctor ставит `iFlags = QMF_DROPSHADOW`, размер 240x40; здесь нужны
/// только `SetNameAndStatus`, `SetPicture(PC_DONE)`, `SetCoord`,
/// `onReleased`. Загрузка `hPic` из `uiStatic.buttonsPics[]` — движок (NEEDS).
#[derive(Clone, Debug)]
pub struct PicButton {
    pub base: MenuBaseItem,
    pub picture: Option<EDefaultBtns>,
    pub button_id: i32,
    pub on_released: ReleasedAction,
}
impl Default for PicButton {
    fn default() -> Self {
        Self::new()
    }
}
impl PicButton {
    pub fn new() -> Self {
        let mut base = MenuBaseItem::new();
        base.i_flags = QMF_DROPSHADOW;
        base.set_size(PIC_BUTTON_SIZE.0, PIC_BUTTON_SIZE.1);
        Self {
            base,
            picture: None,
            button_id: 0,
            on_released: ReleasedAction::None,
        }
    }
    /// `SetPicture(EDefaultBtns ID)` (PicButton.cpp:288-298).
    pub fn set_picture(&mut self, id: EDefaultBtns) {
        self.button_id = id.as_i32();
        self.picture = Some(id);
    }
}
impl Deref for PicButton {
    type Target = MenuBaseItem;
    fn deref(&self) -> &MenuBaseItem {
        &self.base
    }
}
impl DerefMut for PicButton {
    fn deref_mut(&mut self) -> &mut MenuBaseItem {
        &mut self.base
    }
}
pub type CMenuPicButton = PicButton;

/// dedup: handler `mouse.onChanged` из cpp 91-105 (`#ifndef __ANDROID__`).
/// `ConfirmDisableMouse` — ламбда «если чекбокс установлен, показать
/// YesNo и по негативу снять флаг»; диспетч — [`MenuInputDevices::dispatch_mouse_on_changed`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MouseChangedAction {
    #[default]
    None,
    ConfirmDisableMouse,
}

/// dedup: `CMenuCheckBox` в объёме файла (CheckBox.h:29-83,
/// Editable.h/.cpp): ctor (CheckBox.cpp:22-39) — размер 32x32, картинки
/// по умолчанию, `bChecked = false`, `iFlags |= QMF_DROPSHADOW`;
/// `LinkCvar(name)` — `CVAR_VALUE` (CheckBox.h:40-43): имя запоминается,
/// force-update читает `GetCvarFloat`, ставит original/value и
/// `bChecked = !!value` (Editable.cpp:31-41, 109-123; CheckBox.cpp:201-204);
/// `WriteCvar()` — `CvarSetValue(name, m_flValue)` (Editable.cpp:141-152).
/// Поле `cvar_value` — `m_flValue`: именно его пишет `WriteCvar`,
/// прямые присваивания `bChecked` его НЕ обновляют (см. handler мыши).
#[derive(Clone, Debug)]
pub struct CheckBox {
    pub base: MenuBaseItem,
    pub b_checked: bool,
    pub sz_empty_pic: &'static str,
    pub sz_focus_pic: &'static str,
    pub sz_press_pic: &'static str,
    pub sz_check_pic: &'static str,
    pub sz_grayed_pic: &'static str,
    pub cvar_name: Option<String>,
    pub cvar_value: f32,
    pub cvar_original_value: f32,
    pub on_changed: MouseChangedAction,
}
impl Default for CheckBox {
    fn default() -> Self {
        Self::new()
    }
}
impl CheckBox {
    pub fn new() -> Self {
        let mut base = MenuBaseItem::new();
        base.i_flags |= QMF_DROPSHADOW;
        base.set_size(CHECKBOX_SIZE.0, CHECKBOX_SIZE.1);
        let mut cb = Self {
            base,
            b_checked: false,
            sz_empty_pic: UI_CHECKBOX_EMPTY,
            sz_focus_pic: UI_CHECKBOX_FOCUS,
            sz_press_pic: UI_CHECKBOX_PRESSED,
            sz_check_pic: UI_CHECKBOX_ENABLED,
            sz_grayed_pic: UI_CHECKBOX_GRAYED,
            cvar_name: None,
            cvar_value: 0.0,
            cvar_original_value: 0.0,
            on_changed: MouseChangedAction::None,
        };
        // Порядок аргументов SetPicture в ctor (CheckBox.cpp:26-30) —
        // empty, focus, pressed, check, grayed; здесь те же значения.
        cb.set_picture(
            UI_CHECKBOX_EMPTY,
            UI_CHECKBOX_FOCUS,
            UI_CHECKBOX_PRESSED,
            UI_CHECKBOX_ENABLED,
            UI_CHECKBOX_GRAYED,
        );
        cb
    }
    /// `SetPicture(empty, focus, press, check, grayed)` (CheckBox.h:45-52).
    pub fn set_picture(
        &mut self,
        empty: &'static str,
        focus: &'static str,
        press: &'static str,
        check: &'static str,
        grayed: &'static str,
    ) {
        self.sz_empty_pic = empty;
        self.sz_focus_pic = focus;
        self.sz_press_pic = press;
        self.sz_check_pic = check;
        self.sz_grayed_pic = grayed;
    }
    /// `LinkCvar(name)` чекбокса = `CMenuEditable::LinkCvar(name, CVAR_VALUE)`
    /// (CheckBox.h:40-43, Editable.cpp:31-41): force-update + `UpdateEditable`.
    pub fn link_cvar(&mut self, name: &str, cvars: &dyn CvarOps) {
        self.cvar_name = Some(name.to_owned());
        let val = cvars.get_cvar_float(name);
        // SetOriginalValue(val): m_flValue = m_flOriginalValue = val (Editable.cpp:79-84).
        self.cvar_value = val;
        self.cvar_original_value = val;
        // UpdateEditable (CheckBox.cpp:201-204): повторное чтение того же cvar'а.
        self.b_checked = cvars.get_cvar_float(name) != 0.0;
    }
    /// `WriteCvar()` без `onCvarWrite`: `CvarSetValue(m_szCvarName, m_flValue)`
    /// (Editable.cpp:141-152). У нелинкованного чекбокса в C++ имя —
    /// пустая строка (`m_szCvarName` нуль-инициализирован), запись идёт
    /// по `""`; в реальном флоу `_VidInit -> GetConfig` линкует все три
    /// до любого `Done`, здесь это сохранено как есть.
    pub fn write_cvar(&self, cvars: &mut dyn CvarOps) {
        let name = self.cvar_name.as_deref().unwrap_or("");
        cvars.set_cvar_value(name, self.cvar_value);
    }
}
impl Deref for CheckBox {
    type Target = MenuBaseItem;
    fn deref(&self) -> &MenuBaseItem {
        &self.base
    }
}
impl DerefMut for CheckBox {
    fn deref_mut(&mut self) -> &mut MenuBaseItem {
        &mut self.base
    }
}
pub type CMenuCheckBox = CheckBox;

/// dedup: что делает `msgbox.onNegative` из cpp 98-101
/// (`uiInputDevices.mouse.bChecked = false`) — и только это: `m_flValue`
/// чекбокса ламбда не трогает (quirk оригинала, см. SUMMARY.md/NEEDS).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MouseNegativeAction {
    #[default]
    None,
    UncheckMouse,
}

/// dedup: `CMenuYesNoMessageBox` в объёме cpp 95-103 (YesNoMessageBox.h:25-63):
/// ctor с `alert=false`, `SetMessage`, `onNegative`, `Show()`. Рисование/
/// кнопки Yes/No — тело чужого файла, здесь только состояние и показы.
#[derive(Clone, Debug, Default)]
pub struct YesNoMessageBox {
    pub m_b_is_alert: bool,
    pub message: Option<String>,
    pub on_negative: MouseNegativeAction,
    pub show_count: usize,
}
impl YesNoMessageBox {
    /// `CMenuYesNoMessageBox(bool alert = false)` (cpp 95: `msgbox(false)`).
    pub fn new(alert: bool) -> Self {
        Self {
            m_b_is_alert: alert,
            ..Default::default()
        }
    }
    /// `SetMessage(const char *msg)` (YesNoMessageBox.h:35).
    pub fn set_message(&mut self, msg: &str) {
        self.message = Some(msg.to_owned());
    }
    /// `Show()` окна сообщения (cpp 103).
    pub fn show(&mut self) {
        self.show_count += 1;
    }
    /// Вызов `onNegative` (клик «No»): тело ламбды cpp 99-101.
    pub fn trigger_on_negative(&mut self, menu: &mut MenuInputDevices) {
        if self.on_negative == MouseNegativeAction::UncheckMouse {
            menu.mouse.b_checked = false;
        }
    }
}
pub type CMenuYesNoMessageBox = YesNoMessageBox;

/// dedup: поле `background` базы (`CMenuBackgroundBitmap`, BaseWindow.h:85).
/// В этом файле только `AddItem(background)` (cpp 124) — маркер порядка.
#[derive(Clone, Copy, Debug, Default)]
pub struct BackgroundBitmap;
pub type CMenuBackgroundBitmap = BackgroundBitmap;

/// Один элемент списка меню — аналог указателя в `m_pItems`
/// (ItemsHolder): виджеты меню живут полями [`MenuInputDevices`],
/// список хранит порядок `AddItem`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuItemRef {
    Background,
    Done,
    Mouse,
    Touch,
    Joystick,
    Evdev,
}

// ---------------------------------------------------------------------
// CMenuInputDevices
// ---------------------------------------------------------------------

/// `CMenuInputDevices : CMenuFramework` (cpp 32-47), композиция вместо
/// наследования: поля-виджеты те же (`done`/`evdev` — pic-кнопки,
/// `mouse`/`touch`/`joystick` — чекбоксы), `background` — поле базы.
pub struct MenuInputDevices {
    pub name: String,
    pub background: BackgroundBitmap,
    pub done: PicButton,
    pub evdev: PicButton,
    pub mouse: CheckBox,
    pub touch: CheckBox,
    pub joystick: CheckBox,
    items: Vec<MenuItemRef>,
    /// Аналог `WasInit()` холдера (ItemsHolder.cpp:262-274): `_Init`
    /// выполняется один раз, повторный `Show` не плодит дубли `AddItem`.
    was_init: bool,
}
pub type CMenuInputDevices = MenuInputDevices;

impl MenuInputDevices {
    /// `CMenuInputDevices()` (cpp 43): база с именем `"CMenuInputDevices"`.
    pub fn new() -> Self {
        Self {
            name: MENU_NAME.to_owned(),
            background: BackgroundBitmap,
            done: PicButton::new(),
            evdev: PicButton::new(),
            mouse: CheckBox::new(),
            touch: CheckBox::new(),
            joystick: CheckBox::new(),
            items: Vec::new(),
            was_init: false,
        }
    }

    /// `DrawAnimation() override { return true; }` (cpp 37) — базу не зовёт.
    pub fn draw_animation(&self) -> bool {
        true
    }

    /// Список items в порядке `AddItem` (`m_pItems` холдера).
    pub fn items(&self) -> &[MenuItemRef] {
        &self.items
    }
    pub fn was_init(&self) -> bool {
        self.was_init
    }

    /// `CMenuItemsHolder::AddItem(item&)` (ItemsHolder.cpp:508-515):
    /// в хвост списка, сброс `QMF_HASMOUSEFOCUS | QMF_HIDDENBYPARENT`,
    /// `item->Init()` здесь не моделируется (NEEDS, dedup).
    pub fn add_item(&mut self, item: MenuItemRef) {
        fn clear_flags(base: &mut MenuBaseItem) {
            base.i_flags &= !(QMF_HASMOUSEFOCUS | QMF_HIDDENBYPARENT);
        }
        match item {
            MenuItemRef::Background => {}
            MenuItemRef::Done => clear_flags(&mut self.done.base),
            MenuItemRef::Evdev => clear_flags(&mut self.evdev.base),
            MenuItemRef::Mouse => clear_flags(&mut self.mouse.base),
            MenuItemRef::Touch => clear_flags(&mut self.touch.base),
            MenuItemRef::Joystick => clear_flags(&mut self.joystick.base),
        }
        self.items.push(item);
    }

    /// `GetConfig()` (cpp 56-62).
    pub fn get_config(&mut self, cvars: &dyn CvarOps) {
        self.mouse.link_cvar(CVAR_MOUSE_IGNORE, cvars);
        self.touch.link_cvar(CVAR_TOUCH_ENABLE, cvars);
        self.joystick.link_cvar(CVAR_JOY_ENABLE, cvars);
    }

    /// `_VidInit()` (cpp 136-139): `GetConfig()` — и ничего больше.
    /// (Позиция/размер фреймворка и CalcPosition холдера — их вызовы.)
    pub fn vid_init(&mut self, cvars: &dyn CvarOps) {
        self.get_config(cvars);
    }

    /// `SaveAndPopMenu()` (cpp 64-70): три `WriteCvar` в порядке
    /// mouse/touch/joystick, затем `CMenuFramework::SaveAndPopMenu()`
    /// (= BaseWindow: `ClientCmd(FALSE, "trysaveconfig\n")` + `Hide()`).
    pub fn save_and_pop_menu(
        &mut self,
        cvars: &mut dyn CvarOps,
        window: &mut dyn MenuWindowOps,
    ) {
        self.mouse.write_cvar(cvars);
        self.touch.write_cvar(cvars);
        self.joystick.write_cvar(cvars);
        window.client_cmd(false, TRYSAVECONFIG_COMMAND);
        window.hide();
    }

    /// `_Init()` (cpp 78-133) для текущей платформы (`__ANDROID__` —
    /// `cfg!(target_os = "android")`).
    pub fn init(&mut self, loc: &dyn Localizer) {
        self.init_platform(loc, IS_ANDROID);
    }

    /// `_Init()` с явным признаком Android (аналог `#ifdef __ANDROID__`,
    /// cpp 90, 130) — для тестов ветки и не-Android сборок.
    /// Гарантия одноразовости — `was_init` (см. поле).
    pub fn init_platform(&mut self, loc: &dyn Localizer, android: bool) {
        if self.was_init {
            return;
        }
        self.was_init = true;

        // banner.SetPicture(ART_BANNER); — закомментировано в оригинале (cpp 80).

        // done (cpp 82-85)
        let done_name = loc.localize("Done");
        let done_status = loc.localize("Save changed and go back to the Customize Menu");
        self.done.set_name_and_status(Some(&done_name), Some(&done_status));
        self.done.set_picture(EDefaultBtns::Done); // PC_DONE
        self.done.on_released = ReleasedAction::SaveAndPopMenu;
        self.done.set_coord(DONE_COORD.0, DONE_COORD.1);

        // mouse (cpp 87-108)
        self.mouse.sz_name = Some(loc.localize("Ignore mouse"));
        self.mouse.sz_status_text =
            Some(loc.localize("Need for some servers. Will disable mouse in menu too"));
        self.mouse.i_flags |= QMF_NOTIFY;
        if !android {
            // #ifndef __ANDROID__: mouse.onChanged = ламбда cpp 91-105.
            self.mouse.on_changed = MouseChangedAction::ConfirmDisableMouse;
        }
        self.mouse.set_coord(MOUSE_COORD.0, MOUSE_COORD.1);

        // touch (cpp 110-113)
        self.touch.sz_name = Some(loc.localize("Enable touch"));
        self.touch.sz_status_text = Some(loc.localize("On-screen controls for touchscreen"));
        self.touch.i_flags |= QMF_NOTIFY;
        self.touch.set_coord(TOUCH_COORD.0, TOUCH_COORD.1);

        // joystick (cpp 115-116): только имя (ключ локализации) и координата.
        self.joystick.sz_name = Some(loc.localize("GameUI_JoystickLabel"));
        self.joystick.set_coord(JOYSTICK_COORD.0, JOYSTICK_COORD.1);

        // evdev (cpp 118-122): настраивается всегда, добавляется ниже условно.
        self.evdev.sz_name = Some(loc.localize("Evdev input (root)"));
        self.evdev.sz_status_text =
            Some(loc.localize("Press this to enable full mouse and keyboard control on Android"));
        self.evdev.i_flags |= QMF_NOTIFY;
        self.evdev.set_coord(EVDEV_COORD.0, EVDEV_COORD.1);
        self.evdev.on_released = ReleasedAction::set_command(false, EVDEV_COMMAND);

        // AddItem(...) (cpp 124-132); AddItem(banner) закомментирован.
        self.add_item(MenuItemRef::Background);
        self.add_item(MenuItemRef::Done);
        self.add_item(MenuItemRef::Mouse);
        self.add_item(MenuItemRef::Touch);
        self.add_item(MenuItemRef::Joystick);
        if android {
            self.add_item(MenuItemRef::Evdev);
        }
    }

    /// Тело ламбды `mouse.onChanged` (cpp 91-105): вызывается при событии
    /// QM_CHANGED чекбокса мыши. Без handler'а (`None`, Android) или при
    /// снятом чекбоксе — пусто; иначе статик-msgbox получает текст,
    /// onNegative (= снять `bChecked`) и `Show()`.
    /// В оригинале msgbox — `static` внутри ламбды (cpp 95), здесь его
    /// состояние живёт у вызывающего.
    /// Возвращает `true`, если диалог показан.
    pub fn dispatch_mouse_on_changed(
        &mut self,
        loc: &dyn Localizer,
        msgbox: &mut YesNoMessageBox,
    ) -> bool {
        if self.mouse.on_changed != MouseChangedAction::ConfirmDisableMouse {
            return false;
        }
        if !self.mouse.b_checked {
            return false;
        }
        let msg = loc.localize(DISABLE_MOUSE_MESSAGE);
        msgbox.set_message(&msg);
        msgbox.on_negative = MouseNegativeAction::UncheckMouse;
        msgbox.show();
        true
    }

    /// Диспетч `onReleased` pic-кнопки по сохранённому [`ReleasedAction`]
    /// (EventSystem.cpp:59-68): SaveAndPopMenu — метод этого меню,
    /// Command — `ClientCmd(execute_now, cmd)`.
    fn dispatch_released(
        &mut self,
        action: ReleasedAction,
        cvars: &mut dyn CvarOps,
        window: &mut dyn MenuWindowOps,
    ) {
        match action {
            ReleasedAction::None => {}
            ReleasedAction::SaveAndPopMenu => self.save_and_pop_menu(cvars, window),
            ReleasedAction::Command {
                execute_now,
                command,
            } => window.client_cmd(execute_now, &command),
        }
    }

    /// Событие released кнопки `done` (VoidCb(&SaveAndPopMenu), cpp 84).
    pub fn release_done(
        &mut self,
        cvars: &mut dyn CvarOps,
        window: &mut dyn MenuWindowOps,
    ) {
        let action = self.done.on_released.clone();
        self.dispatch_released(action, cvars, window);
    }

    /// Событие released кнопки `evdev` (SetCommand(FALSE,..), cpp 122).
    pub fn release_evdev(
        &mut self,
        cvars: &mut dyn CvarOps,
        window: &mut dyn MenuWindowOps,
    ) {
        let action = self.evdev.on_released.clone();
        self.dispatch_released(action, cvars, window);
    }

    /// `CMenuFramework::Show()` целиком — за трейтом (cpp 148,
    /// `uiInputDevices.Show()`; внутри: RootChanged, Init->[ _Init ],
    /// VidInit->[ _VidInit ], Reload, добавление в стек).
    pub fn show(&mut self, window: &mut dyn MenuWindowOps) {
        window.show();
    }
}
impl Default for MenuInputDevices {
    fn default() -> Self {
        Self::new()
    }
}

/// `UI_InputDevices_Menu()` (cpp 146-149): `uiInputDevices.Show()`.
/// Статик оригинала заменён экземпляром у вызывающего.
pub fn ui_input_devices_menu(menu: &mut MenuInputDevices, window: &mut dyn MenuWindowOps) {
    menu.show(window);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::rc::Rc;

    type Log = Rc<RefCell<Vec<String>>>;

    fn new_log() -> Log {
        Rc::new(RefCell::new(Vec::new()))
    }

    /// Мок cvar'ов с общим журналом (для проверок порядка между трейтами).
    struct MockCvars {
        values: HashMap<String, f32>,
        log: Log,
    }
    impl MockCvars {
        fn new(log: Log, pairs: &[(&str, f32)]) -> Self {
            Self {
                values: pairs.iter().map(|(k, v)| (k.to_string(), *v)).collect(),
                log,
            }
        }
    }
    impl CvarOps for MockCvars {
        fn get_cvar_float(&self, name: &str) -> f32 {
            self.log.borrow_mut().push(format!("get:{name}"));
            *self.values.get(name).unwrap()
        }
        fn set_cvar_value(&mut self, name: &str, value: f32) {
            self.log
                .borrow_mut()
                .push(format!("set:{name}={value}"));
            self.values.insert(name.to_owned(), value);
        }
    }

    /// Оконный мок в тот же журнал, что и MockCvars.
    struct MockWindow {
        log: Log,
    }
    impl MenuWindowOps for MockWindow {
        fn show(&mut self) {
            self.log.borrow_mut().push("show".to_owned());
        }
        fn hide(&mut self) {
            self.log.borrow_mut().push("hide".to_owned());
        }
        fn client_cmd(&mut self, execute_now: bool, command: &str) {
            self.log
                .borrow_mut()
                .push(format!("cmd:{execute_now}:{command}"));
        }
    }

    /// Локализатор-словарь: отсутствующий ключ — сам ключ (fallback `L`),
    /// все запрошенные ключи запоминаются.
    #[derive(Default)]
    struct DictLocalizer {
        dict: HashMap<String, String>,
        asked: RefCell<Vec<String>>,
    }
    impl DictLocalizer {
        fn new(pairs: &[(&str, &str)]) -> Self {
            Self {
                dict: pairs
                    .iter()
                    .map(|(k, v)| (k.to_string(), v.to_string()))
                    .collect(),
                asked: RefCell::new(Vec::new()),
            }
        }
    }
    impl Localizer for DictLocalizer {
        fn localize(&self, key: &str) -> String {
            self.asked.borrow_mut().push(key.to_owned());
            self.dict.get(key).cloned().unwrap_or_else(|| key.to_owned())
        }
    }

    #[test]
    fn ctor_defaults_match_cpp_widgets() {
        let m = MenuInputDevices::new();
        assert_eq!(m.name, "CMenuInputDevices"); // cpp 43
        assert!(m.items().is_empty() && !m.was_init());
        assert!(m.draw_animation()); // cpp 37

        // PicButton ctor: DROPSHADOW, 240x40 (PicButton.cpp:35,47).
        for btn in [&m.done, &m.evdev] {
            assert_eq!(btn.i_flags, QMF_DROPSHADOW);
            assert_eq!(btn.size, Size::new(240, 40));
            assert_eq!(btn.on_released, ReleasedAction::None);
            assert!(btn.sz_name.is_none() && btn.sz_status_text.is_none());
        }
        // CheckBox ctor: DROPSHADOW, 32x32, unchecked, картинки (CheckBox.cpp:24-38).
        for cb in [&m.mouse, &m.touch, &m.joystick] {
            assert_eq!(cb.i_flags, QMF_DROPSHADOW);
            assert_eq!(cb.size, Size::new(32, 32));
            assert!(!cb.b_checked);
            assert_eq!(cb.sz_empty_pic, UI_CHECKBOX_EMPTY);
            assert_eq!(cb.sz_focus_pic, UI_CHECKBOX_FOCUS);
            assert_eq!(cb.sz_press_pic, UI_CHECKBOX_PRESSED);
            assert_eq!(cb.sz_check_pic, UI_CHECKBOX_ENABLED);
            assert_eq!(cb.sz_grayed_pic, UI_CHECKBOX_GRAYED);
            assert_eq!(cb.on_changed, MouseChangedAction::None);
            assert!(cb.cvar_name.is_none());
        }
    }

    #[test]
    fn init_non_android_layout_names_flags_and_items() {
        let loc = DictLocalizer::new(&[
            ("Done", "Готово"),
            ("GameUI_JoystickLabel", "Джойстик"),
        ]);
        let mut m = MenuInputDevices::new();
        m.init_platform(&loc, false);

        // done (cpp 82-85): локализация применена, картинка PC_DONE=19.
        assert_eq!(m.done.sz_name.as_deref(), Some("Готово"));
        assert_eq!(
            m.done.sz_status_text.as_deref(),
            Some("Save changed and go back to the Customize Menu")
        );
        assert_eq!(m.done.picture, Some(EDefaultBtns::Done));
        assert_eq!(m.done.button_id, 19);
        assert_eq!(m.done.pos, Point::new(72, 680));
        assert_eq!(m.done.on_released, ReleasedAction::SaveAndPopMenu);

        // mouse (cpp 87-108): NOTIFY, handler взведён (не Android), 72,230.
        assert_eq!(m.mouse.sz_name.as_deref(), Some("Ignore mouse"));
        assert_eq!(
            m.mouse.sz_status_text.as_deref(),
            Some("Need for some servers. Will disable mouse in menu too")
        );
        assert_eq!(m.mouse.i_flags, QMF_DROPSHADOW | QMF_NOTIFY);
        assert_eq!(m.mouse.on_changed, MouseChangedAction::ConfirmDisableMouse);
        assert_eq!(m.mouse.pos, Point::new(72, 230));

        // touch (cpp 110-113).
        assert_eq!(m.touch.sz_name.as_deref(), Some("Enable touch"));
        assert_eq!(
            m.touch.sz_status_text.as_deref(),
            Some("On-screen controls for touchscreen")
        );
        assert_eq!(m.touch.i_flags, QMF_DROPSHADOW | QMF_NOTIFY);
        assert_eq!(m.touch.pos, Point::new(72, 280));
        assert_eq!(m.touch.on_changed, MouseChangedAction::None);

        // joystick (cpp 115-116): имя переведено вложенным ключом, статуса
        // и NOTIFY нет.
        assert_eq!(m.joystick.sz_name.as_deref(), Some("Джойстик"));
        assert!(m.joystick.sz_status_text.is_none());
        assert_eq!(m.joystick.i_flags, QMF_DROPSHADOW);
        assert_eq!(m.joystick.pos, Point::new(72, 330));

        // evdev настроен всегда (cpp 118-122), но не добавлен (не Android).
        assert_eq!(m.evdev.sz_name.as_deref(), Some("Evdev input (root)"));
        assert_eq!(
            m.evdev.sz_status_text.as_deref(),
            Some("Press this to enable full mouse and keyboard control on Android")
        );
        assert_eq!(m.evdev.i_flags, QMF_DROPSHADOW | QMF_NOTIFY);
        assert_eq!(m.evdev.pos, Point::new(72, 380));
        assert_eq!(
            m.evdev.on_released,
            ReleasedAction::Command {
                execute_now: false,
                command: "evdev_autodetect\n".to_owned(),
            }
        );
        assert_eq!(
            m.items(),
            &[
                MenuItemRef::Background,
                MenuItemRef::Done,
                MenuItemRef::Mouse,
                MenuItemRef::Touch,
                MenuItemRef::Joystick,
            ]
        );

        // Повторный _Init — no-op (WasInit холдера), дубли AddItem не плодятся.
        m.init_platform(&loc, false);
        assert_eq!(m.items().len(), 5);
    }

    #[test]
    fn init_android_adds_evdev_and_disarms_mouse_handler() {
        let mut m = MenuInputDevices::new();
        m.init_platform(&IdentityLocalizer, true);

        // #ifdef __ANDROID__: evdev в списке последним (cpp 130-132)...
        assert_eq!(m.items().len(), 6);
        assert_eq!(m.items()[5], MenuItemRef::Evdev);
        // ...а handler мыши не взведён (#ifndef __ANDROID__, cpp 90-106):
        // даже установленный чекбокс диалог не показывает.
        assert_eq!(m.mouse.on_changed, MouseChangedAction::None);
        m.mouse.b_checked = true;
        let mut msgbox = YesNoMessageBox::new(false);
        assert!(!m.dispatch_mouse_on_changed(&IdentityLocalizer, &mut msgbox));
        assert_eq!(msgbox.show_count, 0);
    }

    #[test]
    fn vid_init_links_cvars_and_sets_checked() {
        // _VidInit -> GetConfig (cpp 136-139, 56-62).
        let log = new_log();
        let mut cvars = MockCvars::new(
            log.clone(),
            &[
                (CVAR_MOUSE_IGNORE, 1.0),
                (CVAR_TOUCH_ENABLE, 0.0),
                (CVAR_JOY_ENABLE, 2.5),
            ],
        );
        let mut m = MenuInputDevices::new();
        m.vid_init(&cvars);

        assert_eq!(m.mouse.cvar_name.as_deref(), Some("m_ignore"));
        assert_eq!(m.touch.cvar_name.as_deref(), Some("touch_enable"));
        assert_eq!(m.joystick.cvar_name.as_deref(), Some("joy_enable"));
        // LinkCvar(CVAR_VALUE): value = original = cvar, bChecked = !!value.
        assert!(m.mouse.b_checked && m.mouse.cvar_value == 1.0);
        assert!(!m.touch.b_checked && m.touch.cvar_value == 0.0);
        assert!(m.joystick.b_checked && m.joystick.cvar_value == 2.5); // !!2.5
        assert_eq!(
            m.joystick.cvar_original_value, 2.5,
            "SetOriginalValue в force-update (Editable.cpp:79-84)"
        );
        // Порядок линковки — строго как GetConfig (cpp 58-60); каждый
        // LinkCvar читает cvar дважды (force-update + UpdateEditable).
        assert_eq!(
            *log.borrow(),
            vec![
                "get:m_ignore",
                "get:m_ignore",
                "get:touch_enable",
                "get:touch_enable",
                "get:joy_enable",
                "get:joy_enable",
            ]
        );
        let _ = &mut cvars;
    }

    #[test]
    fn save_and_pop_menu_writes_in_order_then_base() {
        // cpp 64-70 + BaseWindow.cpp:80-84 (trysaveconfig, Hide).
        let log = new_log();
        let mut cvars = MockCvars::new(
            log.clone(),
            &[
                (CVAR_MOUSE_IGNORE, 1.0),
                (CVAR_TOUCH_ENABLE, 0.0),
                (CVAR_JOY_ENABLE, 1.0),
            ],
        );
        let mut win = MockWindow {
            log: log.clone(),
        };
        let mut m = MenuInputDevices::new();
        m.vid_init(&cvars);
        log.borrow_mut().clear();

        // Пользователь снял мышь/джойстик в UI: KeyUp чекбокса ставит
        // bChecked и SetCvarValue (m_flValue) — здесь те же поля.
        m.mouse.cvar_value = 0.0;
        m.touch.cvar_value = 1.0;
        m.save_and_pop_menu(&mut cvars, &mut win);

        assert_eq!(
            *log.borrow(),
            vec![
                "set:m_ignore=0",
                "set:touch_enable=1",
                "set:joy_enable=1",
                "cmd:false:trysaveconfig\n",
                "hide",
            ]
        );
        assert_eq!(cvars.values["m_ignore"], 0.0);
        assert_eq!(cvars.values["touch_enable"], 1.0);
    }

    #[test]
    fn release_done_is_save_and_pop_release_evdev_is_cmd_only() {
        let loc = IdentityLocalizer;
        let mut m = MenuInputDevices::new();
        m.init_platform(&loc, true);
        m.mouse.link_cvar(
            CVAR_MOUSE_IGNORE,
            &MockCvars::new(new_log(), &[(CVAR_MOUSE_IGNORE, 1.0)]),
        );

        // done.onReleased = VoidCb(&SaveAndPopMenu) (cpp 84).
        let log = new_log();
        let mut cvars = MockCvars::new(log.clone(), &[]);
        let mut win = RecordingWindowOps::default();
        let mut mock_win = MockWindow { log: log.clone() };
        m.release_done(&mut cvars, &mut mock_win);
        assert_eq!(
            *log.borrow(),
            vec![
                "set:m_ignore=1",
                // touch/joystick не линкованы: как в C++ (пустое
                // m_szCvarName), WriteCvar пишет по имени "".
                "set:=0",
                "set:=0",
                "cmd:false:trysaveconfig\n",
                "hide",
            ]
        );
        assert_eq!(win.shown, 0);

        // evdev.onReleased.SetCommand(FALSE, "evdev_autodetect\n") (cpp 122):
        // только команда следующему кадру, без записей cvar'ов и Hide.
        let log2 = new_log();
        let mut cvars2 = MockCvars::new(log2.clone(), &[]);
        let mut win2 = MockWindow { log: log2.clone() };
        m.release_evdev(&mut cvars2, &mut win2);
        assert_eq!(*log2.borrow(), vec!["cmd:false:evdev_autodetect\n"]);
    }

    #[test]
    fn mouse_checked_shows_yesno_and_negative_unchecks_only_flag() {
        let mut m = MenuInputDevices::new();
        m.init_platform(&IdentityLocalizer, false);
        let mut msgbox = YesNoMessageBox::new(false); // cpp 95: static msgbox(false)
        assert!(!msgbox.m_b_is_alert);

        // Снятый чекбокс — ламбда тела не выполняет (cpp 93).
        assert!(!m.dispatch_mouse_on_changed(&IdentityLocalizer, &mut msgbox));
        assert_eq!(msgbox.show_count, 0);
        assert!(msgbox.message.is_none());

        // Установленный (KeyUp уже поставил m_flValue=1 через SetCvarValue):
        m.mouse.b_checked = true;
        m.mouse.cvar_value = 1.0;
        assert!(m.dispatch_mouse_on_changed(&IdentityLocalizer, &mut msgbox));
        assert_eq!(msgbox.show_count, 1); // Show() (cpp 103)
        assert_eq!(
            msgbox.message.as_deref(),
            Some(DISABLE_MOUSE_MESSAGE),
            "строки cpp 96-97 склеены без пробела после точки"
        );
        assert_eq!(msgbox.on_negative, MouseNegativeAction::UncheckMouse);

        // Негатив (cpp 99-101): только bChecked — quirk оригинала:
        // m_flValue остаётся 1, и последующий WriteCvar запишет её же.
        msgbox.trigger_on_negative(&mut m);
        assert!(!m.mouse.b_checked);
        assert_eq!(
            m.mouse.cvar_value, 1.0,
            "quirk: onNegative не обновляет m_flValue (Repair: NO, см. NEEDS)"
        );
    }

    #[test]
    fn mouse_message_goes_through_localizer_with_exact_key() {
        let loc = DictLocalizer::new(&[(DISABLE_MOUSE_MESSAGE, "Точно отключить мышь?")]);
        let mut m = MenuInputDevices::new();
        m.init_platform(&loc, false);
        m.mouse.b_checked = true;

        let mut msgbox = YesNoMessageBox::new(false);
        assert!(m.dispatch_mouse_on_changed(&loc, &mut msgbox));
        assert_eq!(msgbox.message.as_deref(), Some("Точно отключить мышь?"));
        // L() в ламбде вызывается ровно с ключом cpp 96-97 (последний запрос).
        let asked = loc.asked.borrow();
        assert_eq!(asked.last().map(String::as_str), Some(DISABLE_MOUSE_MESSAGE));
    }

    #[test]
    fn ui_input_devices_menu_shows() {
        // UI_InputDevices_Menu: uiInputDevices.Show() (cpp 146-149).
        let mut m = MenuInputDevices::new();
        let mut win = RecordingWindowOps::default();
        ui_input_devices_menu(&mut m, &mut win);
        assert_eq!(win.shown, 1);
        assert_eq!(win.hidden, 0);
        assert!(win.commands.is_empty());
    }
}
