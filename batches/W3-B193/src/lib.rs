//! Порт `xash3d/mainui/menus/PlayerIntroduceDialog.cpp` (108 строк) +
//! `PlayerIntroduceDialog.h` (23 строки) — диалог «представься»: ввод ника
//! игрока (поле `name`), при невалидном имени — вложенный alert-месседжбокс
//! `Please, choose another player name`, при валидном — запись cvar и
//! `SaveAndPopMenu()`.
//!
//! В C++ класс `CMenuPlayerIntroduceDialog` не экспортируется (`.h` — только
//! `UI_PlayerIntroduceDialog_Show(CMenuBaseWindow*)`), экземпляр — `static`
//! глобальный `uiIntroduceDialog`. В Rust синглтон владеет интегратор:
//! [`PlayerIntroduceDialog`] + свободная [`ui_player_introduce_dialog_show`]
//! с явным `&mut`-получателем вместо неявного глобала.
//!
//! Зависимости — локальные типы/трейты, помеченные `dedup` (интегратор
//! заменяет каноничными): `CMenuYesNoMessageBox` ([`YesNoMessageBox`]),
//! `CMenuField`/`CMenuEditable` ([`MenuField`]), `CMenuBaseWindow`-caller
//! ([`MenuWindow`]/[`StubWindow`]), `UI::Names::CheckIsNameValid`
//! ([`check_is_name_valid`] — перенесена логика `Utils.cpp:558` один в один),
//! `UI::Key::IsEscape/IsEnter` ([`is_escape`]/[`is_enter`], `Utils.h:206`),
//! ключи `keydefs.h`, `MAX_SCOREBOARDNAME` (`Utils.h:191` = 32), локализация
//! `L()` и движковые cvar/команды — за трейтом [`IntroduceHost`].
//!
//! Quirks оригинала сохранены (не «чинить»):
//! - производный `KeyDown` глотает Escape (`return true`), поэтому ветка
//!   Escape в базовом `CMenuYesNoMessageBox::KeyDown` (Hide + onNegative)
//!   через диалог недостижима;
//! - Enter при курсоре на поле вызывает `WriteOrDiscard()` и ВСЁ РАВНО
//!   проваливается в базовый `KeyDown`;
//! - порядок `_Init`: колбэки → `SetMessage(L("GameUI_PlayerName"))` →
//!   настройка поля → месседжбокс (`SetMessage`+`Link(this)`) →
//!   `bAutoHide=false` → `Link(this)` (сам себе родитель) → базовый `_Init`
//!   → `AddItem(name)` последним;
//! - ctor: внешнее окно `CMenuYesNoMessageBox(false)` (Yes+No), вложенный
//!   `msgBox(true)` (alert, одна кнопка Ok);
//! - лямбда onNegative в C++ безусловно разыменовывает `pCaller` — в Rust
//!   при `None` скрытие вызывающего пропускается (см. NEEDS).

#![allow(non_snake_case, dead_code)]

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

// --- Константы (dedup) ---

/// C: `#define MAX_SCOREBOARDNAME 32` (`Utils.h:191`, integrator: dedup).
pub const MAX_SCOREBOARDNAME: i32 = 32;

/// Коды клавиш (`engine/keydefs.h`, integrator: dedup).
pub mod keys {
    pub const K_ENTER: i32 = 13;
    pub const K_ESCAPE: i32 = 27;
    pub const K_KP_ENTER: i32 = 169;
    /// `K_A_BUTTON = K_AUX1` (207).
    pub const K_A_BUTTON: i32 = 207;
    /// `K_B_BUTTON = K_AUX2` (208).
    pub const K_B_BUTTON: i32 = 208;
}

/// C: `UI::Key::IsEscape` (`Utils.h:206-216`, integrator: dedup):
/// `K_ESCAPE`, а без `XASH_DISABLE_FWGS_EXTENSIONS` также `K_B_BUTTON`.
pub fn is_escape(key: i32) -> bool {
    matches!(key, keys::K_ESCAPE | keys::K_B_BUTTON)
}

/// C: `UI::Key::IsEnter` (`Utils.h:219-230`, integrator: dedup):
/// `K_ENTER`, `K_KP_ENTER`, а без `XASH_DISABLE_FWGS_EXTENSIONS` также
/// `K_A_BUTTON`.
pub fn is_enter(key: i32) -> bool {
    matches!(key, keys::K_ENTER | keys::K_KP_ENTER | keys::K_A_BUTTON)
}

/// C: `UI::Names::CheckIsNameValid` (`Utils.cpp:558-598`, integrator: dedup —
/// логика перенесена один в один, список запрещённых имён verbatim):
/// пустое имя невалидно; точные совпадения (`stricmp`, ASCII без регистра) с
/// `default`/`unnamed`/`Player`/`<Warrior> Player`/`Shinji` невалидны;
/// подстроки (`strstr`) `CSDuragiCOM`/`Nero Claudius` невалидны.
pub fn check_is_name_valid(name: &str) -> bool {
    if name.is_empty() {
        return false;
    }
    const PROHIBITED: &[(&str, bool)] = &[
        ("default", false),
        ("unnamed", false),
        ("Player", false),
        ("<Warrior> Player", false),
        ("Shinji", false),
        ("CSDuragiCOM", true),
        ("Nero Claudius", true),
    ];
    for &(prohibited, substring) in PROHIBITED {
        if substring {
            if name.contains(prohibited) {
                return false;
            }
        } else if name.eq_ignore_ascii_case(prohibited) {
            return false;
        }
    }
    true
}

// --- Локальные dep-типы (dedup) ---

/// Прямоугольник поля (`CMenuBaseItem::SetRect(x, y, w, h)`, integrator: dedup).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// Элементы окна-держателя (integrator: dedup — настоящие
/// background/dlgMessage1/yes/no из `YesNoMessageBox.cpp`, поле `name`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemKind {
    Background,
    DlgMessage,
    Yes,
    No,
    NameField,
}

/// Ссылка родителя `Link(holder)` (`CMenuBaseWindow/ItemsHolder`, dedup):
/// внешнему окну в `_Init` делается `Link(this)` — оно собственный родитель.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParentRef {
    None,
    SelfRef,
    OuterDialog,
}

/// Шов движка/локализации (integrator: dedup): `EngFuncs::GetCvarString`,
/// `EngFuncs::CvarSetString`, `EngFuncs::ClientCmd` (`SaveAndPopMenu`) и
/// `L()` (`Utils.h:146`) из `Utils.cpp`.
pub trait IntroduceHost {
    /// C: `L(key)` — локализация; по умолчанию тождество (ключ как есть).
    fn localize(&mut self, key: &str) -> String {
        key.to_string()
    }
    /// C: `EngFuncs::GetCvarString(name)`; отсутствующая cvar — пустая строка.
    fn get_cvar_string(&self, name: &str) -> String {
        let _ = name;
        String::new()
    }
    /// C: `EngFuncs::CvarSetString(name, value)` (`CMenuEditable::WriteCvar`).
    fn cvar_set_string(&mut self, name: &str, value: &str);
    /// C: `EngFuncs::ClientCmd(FALSE, cmd)` (`CMenuBaseWindow::SaveAndPopMenu`).
    fn client_cmd(&mut self, cmd: &str);
}

/// Записывающий стаб [`IntroduceHost`] для тестов/интегратора.
#[derive(Debug, Default)]
pub struct RecordingHost {
    pub cvars: HashMap<String, String>,
    pub writes: Vec<(String, String)>,
    pub commands: Vec<String>,
    pub localize_calls: Vec<String>,
    pub translations: HashMap<String, String>,
}

impl RecordingHost {
    pub fn new() -> Self {
        Self::default()
    }
}

impl IntroduceHost for RecordingHost {
    fn localize(&mut self, key: &str) -> String {
        self.localize_calls.push(key.to_string());
        self.translations
            .get(key)
            .cloned()
            .unwrap_or_else(|| key.to_string())
    }

    fn get_cvar_string(&self, name: &str) -> String {
        self.cvars.get(name).cloned().unwrap_or_default()
    }

    fn cvar_set_string(&mut self, name: &str, value: &str) {
        self.writes.push((name.to_string(), value.to_string()));
        self.cvars.insert(name.to_string(), value.to_string());
    }

    fn client_cmd(&mut self, cmd: &str) {
        self.commands.push(cmd.to_string());
    }
}

/// Поле ввода `CMenuField : CMenuEditable` (`Field.h`/`Editable.h`,
/// integrator: dedup) — только то, что использует этот диалог: буфер,
/// `bAllowColorstrings`, `iMaxLength`, rect, `LinkCvar`/`GetBuffer`/
/// `WriteCvar`. `LinkCvar` в C++ (`CVAR_STRING`) сразу грузит текущий
/// `GetCvarString` в буфер (force-update в `UpdateCvar`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuField {
    pub b_allow_colorstrings: bool,
    pub i_max_length: i32,
    pub rect: Rect,
    pub cvar_name: Option<String>,
    buffer: String,
    pub write_cvar_calls: usize,
}

impl Default for MenuField {
    fn default() -> Self {
        Self::new()
    }
}

impl MenuField {
    pub fn new() -> Self {
        Self {
            b_allow_colorstrings: false,
            i_max_length: 0,
            rect: Rect::default(),
            cvar_name: None,
            buffer: String::new(),
            write_cvar_calls: 0,
        }
    }

    /// C: `SetRect(x, y, w, h)` базовой кнопки/итема.
    pub fn set_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.rect = Rect { x, y, w, h };
    }

    /// C: `CMenuField::LinkCvar(name)` → `CMenuEditable::LinkCvar(name,
    /// CVAR_STRING)`: имя cvar + загрузка буфера из движка.
    pub fn link_cvar(&mut self, name: &str, host: &mut dyn IntroduceHost) {
        self.cvar_name = Some(name.to_string());
        self.buffer = host.get_cvar_string(name);
    }

    /// C: `LinkCvar` (алиас под исходное имя).
    pub fn LinkCvar(&mut self, name: &str, host: &mut dyn IntroduceHost) {
        self.link_cvar(name, host);
    }

    /// C: `GetBuffer()` → `szBuffer`.
    pub fn get_buffer(&self) -> &str {
        &self.buffer
    }

    /// C: `GetBuffer()` (алиас под исходное имя).
    pub fn GetBuffer(&self) -> &str {
        self.get_buffer()
    }

    /// Установка буфера (C: `CMenuField::SetBuffer` из `Field.h`, dedup;
    /// диалогом не используется — нужно хосту/тестам для ввода имени).
    pub fn set_buffer(&mut self, buffer: &str) {
        self.buffer = buffer.to_string();
    }

    /// C: `CMenuEditable::WriteCvar()` для `CVAR_STRING`:
    /// `EngFuncs::CvarSetString(m_szCvarName, m_szString)`.
    /// В C++ без `LinkCvar` имя пустое и вызов бессмыслен; здесь — no-op.
    pub fn write_cvar(&mut self, host: &mut dyn IntroduceHost) {
        self.write_cvar_calls += 1;
        if let Some(cvar_name) = self.cvar_name.clone() {
            let value = self.buffer.clone();
            host.cvar_set_string(&cvar_name, &value);
        }
    }

    /// C: `WriteCvar()` (алиас под исходное имя).
    pub fn WriteCvar(&mut self, host: &mut dyn IntroduceHost) {
        self.write_cvar(host);
    }
}

/// Окно-вызыватель `CMenuBaseWindow* pCaller` (integrator: dedup —
/// настоящий `CMenuBaseWindow` из `BaseWindow.h`).
pub trait MenuWindow {
    fn hide(&mut self);
    fn show(&mut self);
    fn is_visible(&self) -> bool;
}

/// Заглушка окна со счётчиками (integrator: dedup).
#[derive(Debug, Default)]
pub struct StubWindow {
    pub visible: bool,
    pub hide_count: usize,
    pub show_count: usize,
}

impl StubWindow {
    pub fn new() -> Self {
        Self::default()
    }
}

impl MenuWindow for StubWindow {
    fn hide(&mut self) {
        self.visible = false;
        self.hide_count += 1;
    }
    fn show(&mut self) {
        self.visible = true;
        self.show_count += 1;
    }
    fn is_visible(&self) -> bool {
        self.visible
    }
}

/// Ссылка на вызывающее окно (замена `CMenuBaseWindow*`, dedup).
pub type CallerRef = Rc<RefCell<dyn MenuWindow>>;

/// Месседжбокс `CMenuYesNoMessageBox : CMenuBaseWindow`
/// (`YesNoMessageBox.h`/`.cpp`, integrator: dedup) — только поверхность,
/// нужная этому диалогу: `alert`, `bAutoHide` (ctor ставит `true`),
/// `SetMessage`, `Link`, `Show`/`Hide`, базовый `_Init` (кнопки Ok/Cancel
/// по умолчанию + порядок `AddItem`), флаги назначенных колбэков.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YesNoMessageBox {
    pub alert: bool,
    pub b_auto_hide: bool,
    pub message: String,
    pub positive_button: String,
    pub negative_button: String,
    /// C: `m_bSetYes` (после `SetPositiveButton`).
    pub yes_button_set: bool,
    /// C: `m_bSetNo` (после `SetNegativeButton`).
    pub no_button_set: bool,
    // C: onPositive/onNegative — здесь флаги назначения; поведение
    // колбэков внешнего окна живёт методами диалога on_positive/on_negative.
    pub on_positive_assigned: bool,
    pub on_negative_assigned: bool,
    pub visible: bool,
    pub show_count: usize,
    pub hide_count: usize,
    pub parent: ParentRef,
    pub items: Vec<ItemKind>,
}

impl YesNoMessageBox {
    /// C: `CMenuYesNoMessageBox(bool alert = false)`:
    /// `bAutoHide = true`, `m_bIsAlert = alert`, `szName = "CMenuYesNoMessageBox"`.
    pub fn new(alert: bool) -> Self {
        Self {
            alert,
            b_auto_hide: true,
            message: String::new(),
            positive_button: String::new(),
            negative_button: String::new(),
            yes_button_set: false,
            no_button_set: false,
            on_positive_assigned: false,
            on_negative_assigned: false,
            visible: false,
            show_count: 0,
            hide_count: 0,
            parent: ParentRef::None,
            items: Vec::new(),
        }
    }

    /// C: `SetMessage(msg)` → `dlgMessage1.szName = msg`.
    pub fn set_message(&mut self, msg: String) {
        self.message = msg;
    }

    /// C: `SetMessage` (алиас под исходное имя).
    pub fn SetMessage(&mut self, msg: String) {
        self.set_message(msg);
    }

    /// C: `Link(holder)` → `m_pParent = holder`.
    pub fn link(&mut self, parent: ParentRef) {
        self.parent = parent;
    }

    /// C: `Show()` (окно в стеке; здесь — флаг + счётчик).
    pub fn show(&mut self) {
        self.visible = true;
        self.show_count += 1;
    }

    /// C: `Show()` (алиас под исходное имя).
    pub fn Show(&mut self) {
        self.show();
    }

    /// C: `Hide()` (окно из стека; здесь — флаг + счётчик).
    pub fn hide(&mut self) {
        self.visible = false;
        self.hide_count += 1;
    }

    /// C: `Hide()` (алиас под исходное имя).
    pub fn Hide(&mut self) {
        self.hide();
    }

    /// C: `CMenuYesNoMessageBox::_Init()` (dedup — настоящая реализация в
    /// своём батче): `Ok`/`Cancel`, если кнопки не заданы; колбэки без
    /// назначения — Noop; `AddItem(background)`, `AddItem(dlgMessage1)`,
    /// `AddItem(yes)`, а для не-alert — `AddItem(no)`.
    pub fn init(&mut self) {
        if !self.yes_button_set {
            self.positive_button = "Ok".to_string();
        }
        if !self.no_button_set {
            self.negative_button = "Cancel".to_string();
        }
        self.items.push(ItemKind::Background);
        self.items.push(ItemKind::DlgMessage);
        self.items.push(ItemKind::Yes);
        if !self.alert {
            self.items.push(ItemKind::No);
        }
    }
}

// --- Диалог (сам порт) ---

/// Порт `CMenuPlayerIntroduceDialog : CMenuYesNoMessageBox` (`static`,
/// класс в заголовке не экспортируется). Поле `name` и вложенный `msgBox` —
/// приватные в C++; здесь pub-доступ для интегратора/тестов, логика та же.
pub struct PlayerIntroduceDialog {
    /// База `CMenuYesNoMessageBox(false)` (внешнее окно Yes+No).
    pub base: YesNoMessageBox,
    /// Вложенный `CMenuYesNoMessageBox msgBox(true)` (alert, одна кнопка).
    pub msg_box: YesNoMessageBox,
    /// Приватное поле `CMenuField name`.
    pub name: MenuField,
    /// C: `CMenuBaseWindow *pCaller` (публичное).
    pub p_caller: Option<CallerRef>,
    /// Курсорный итем держателя: `ItemAtCursor() == &name` —
    /// `Self::cursor_item == Some(ItemKind::NameField)` (навигация курсора —
    /// `CMenuItemsHolder`, integrator: dedup).
    pub cursor_item: Option<ItemKind>,
    /// Результат `CMenuItemsHolder::KeyDown` (база базы), куда делегирует
    /// базовый `KeyDown` для не-Escape клавиш (integrator: dedup).
    pub holder_key_down_result: bool,
    /// Сколько раз дошёл вызов до базового `KeyDown` (spy для тестов).
    pub base_key_down_calls: usize,
}

impl std::fmt::Debug for PlayerIntroduceDialog {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PlayerIntroduceDialog")
            .field("base", &self.base)
            .field("msg_box", &self.msg_box)
            .field("name", &self.name)
            // `dyn MenuWindow` не реализует Debug — только факт наличия.
            .field("p_caller", &self.p_caller.is_some())
            .field("cursor_item", &self.cursor_item)
            .field("holder_key_down_result", &self.holder_key_down_result)
            .field("base_key_down_calls", &self.base_key_down_calls)
            .finish()
    }
}

/// C: `CMenuPlayerIntroduceDialog` (алиас под исходное имя).
pub type CMenuPlayerIntroduceDialog = PlayerIntroduceDialog;

impl Default for PlayerIntroduceDialog {
    fn default() -> Self {
        Self::new()
    }
}

impl PlayerIntroduceDialog {
    /// C: ctor `CMenuPlayerIntroduceDialog() : CMenuYesNoMessageBox(false),
    /// msgBox(true) {}`.
    pub fn new() -> Self {
        Self {
            base: YesNoMessageBox::new(false),
            msg_box: YesNoMessageBox::new(true),
            name: MenuField::new(),
            p_caller: None,
            cursor_item: None,
            holder_key_down_result: false,
            base_key_down_calls: 0,
        }
    }

    /// C: `ItemAtCursor() == &name`.
    pub fn item_at_cursor_is_name(&self) -> bool {
        self.cursor_item == Some(ItemKind::NameField)
    }

    /// Элементы окна (базовые из `_Init` + `name` последним).
    pub fn items(&self) -> &[ItemKind] {
        &self.base.items
    }

    /// C: `Show()` — базовое окно в стеке (флаг + счётчик в [`YesNoMessageBox`]).
    pub fn show(&mut self) {
        self.base.show();
    }

    /// C: `Show()` (алиас под исходное имя).
    pub fn Show(&mut self) {
        self.show();
    }

    /// C: `Hide()`.
    pub fn hide(&mut self) {
        self.base.hide();
    }

    /// C: `Hide()` (алиас под исходное имя).
    pub fn Hide(&mut self) {
        self.hide();
    }

    /// C: `CMenuBaseWindow::SaveAndPopMenu()` (`BaseWindow.cpp:80`, dedup):
    /// `EngFuncs::ClientCmd(FALSE, "trysaveconfig\n")`, затем `Hide()`.
    pub fn save_and_pop_menu(&mut self, host: &mut dyn IntroduceHost) {
        host.client_cmd("trysaveconfig\n");
        self.hide();
    }

    /// C: `WriteOrDiscard()` — дословно логика оригинала (`cpp:47-58`).
    pub fn write_or_discard(&mut self, host: &mut dyn IntroduceHost) {
        if !check_is_name_valid(self.name.get_buffer()) {
            self.msg_box.show();
        } else {
            self.name.write_cvar(host);
            self.save_and_pop_menu(host);
        }
    }

    /// C: `WriteOrDiscard()` (алиас под исходное имя).
    pub fn WriteOrDiscard(&mut self, host: &mut dyn IntroduceHost) {
        self.write_or_discard(host);
    }

    /// Колбэк положительной кнопки: C: `onPositive = VoidCb(WriteOrDiscard)`
    /// (назначается в `_Init`); автоскрытие базы (`if (bAutoHide) Hide()`
    /// перед колбэком в обработчике кнопки Yes) — в `YesNoMessageBox`, здесь
    /// только тело колбэка.
    pub fn on_positive(&mut self, host: &mut dyn IntroduceHost) {
        self.write_or_discard(host);
    }

    /// Колбэк отрицательной кнопки: C: лямбда `SET_EVENT_MULTI(onNegative,
    /// { self->Hide(); self->pCaller->Hide(); })` (`cpp:78-83`).
    /// В C++ `pCaller` разыменовывается безусловно (UB при null); здесь при
    /// `None` скрытие вызывающего пропускается.
    pub fn on_negative(&mut self) {
        self.hide();
        if let Some(caller) = &self.p_caller {
            caller.borrow_mut().hide();
        }
    }

    /// C: `CMenuYesNoMessageBox::KeyDown(key)` (база этого диалога, dedup):
    /// Escape → `Hide(); onNegative(this); return true;`, иначе делегирует
    /// `CMenuItemsHolder::KeyDown`. Через производный [`Self::key_down`]
    /// ветка Escape недостижима (перехвачена раньше) — сохранена для
    /// прямого вызова базы.
    pub fn base_key_down(&mut self, key: i32) -> bool {
        self.base_key_down_calls += 1;
        if is_escape(key) {
            self.base.hide();
            self.on_negative();
            return true;
        }
        self.holder_key_down_result
    }

    /// C: `KeyDown(int key)` — дословно (`cpp:60-73`), включая fallthrough
    /// в базовый `KeyDown` после Enter-с-`WriteOrDiscard`.
    pub fn key_down(&mut self, key: i32, host: &mut dyn IntroduceHost) -> bool {
        if is_escape(key) {
            return true; // handled
        }

        if is_enter(key) && self.item_at_cursor_is_name() {
            self.write_or_discard(host);
        }

        self.base_key_down(key)
    }

    /// C: `KeyDown(int key)` (алиас под исходное имя).
    pub fn KeyDown(&mut self, key: i32, host: &mut dyn IntroduceHost) -> bool {
        self.key_down(key, host)
    }

    /// C: `_Init()` — дословно (`cpp:75-102`), порядок вызовов сохранён:
    /// колбэки, сообщение, поле ника, вложенный месседжбокс,
    /// `bAutoHide=false`, `Link(this)`, базовый `_Init`, `AddItem(name)`.
    pub fn init(&mut self, host: &mut dyn IntroduceHost) {
        self.base.on_positive_assigned = true;
        self.base.on_negative_assigned = true;

        let message = host.localize("GameUI_PlayerName");
        self.base.set_message(message);

        self.name.b_allow_colorstrings = true;
        self.name.set_rect(188, 140, 270, 32);
        self.name.link_cvar("name", host);
        self.name.i_max_length = MAX_SCOREBOARDNAME;

        let please_choose = host.localize("Please, choose another player name");
        self.msg_box.set_message(please_choose);
        self.msg_box.link(ParentRef::OuterDialog);

        // don't close automatically
        self.base.b_auto_hide = false;
        self.base.link(ParentRef::SelfRef); // i am my own son

        // CMenuYesNoMessageBox::_Init()
        self.base.init();

        // AddItem(name)
        self.base.items.push(ItemKind::NameField);
    }

    /// C: `_Init()` (алиас под исходное имя).
    pub fn _Init(&mut self, host: &mut dyn IntroduceHost) {
        self.init(host);
    }
}

/// C: `void UI_PlayerIntroduceDialog_Show(CMenuBaseWindow *pCaller)`
/// (`PlayerIntroduceDialog.h:23`, `cpp:104-108`): сохранить вызывающего и
/// показать (static) диалог. В Rust экземпляр передаётся явно.
pub fn ui_player_introduce_dialog_show(dialog: &mut PlayerIntroduceDialog, p_caller: CallerRef) {
    dialog.p_caller = Some(p_caller);
    dialog.show();
}

/// C: `UI_PlayerIntroduceDialog_Show` (алиас под исходное имя).
pub fn UI_PlayerIntroduceDialog_Show(dialog: &mut PlayerIntroduceDialog, p_caller: CallerRef) {
    ui_player_introduce_dialog_show(dialog, p_caller);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn host_with_name(name: &str) -> RecordingHost {
        let mut host = RecordingHost::new();
        host.cvars.insert("name".to_string(), name.to_string());
        host
    }

    fn caller() -> Rc<RefCell<StubWindow>> {
        Rc::new(RefCell::new(StubWindow::new()))
    }

    #[test]
    fn ctor_defaults_match_cpp() {
        let dlg = PlayerIntroduceDialog::new();
        assert!(!dlg.base.alert);
        assert!(dlg.base.b_auto_hide); // базовый ctor ставит true
        assert!(dlg.msg_box.alert);
        assert!(dlg.msg_box.b_auto_hide);
        assert!(dlg.p_caller.is_none());
        assert!(!dlg.name.b_allow_colorstrings);
        assert_eq!(dlg.name.i_max_length, 0);
        assert_eq!(dlg.name.get_buffer(), "");
        assert_eq!(dlg.name.cvar_name, None);
    }

    #[test]
    fn init_state_and_order() {
        let mut host = host_with_name("ExistingNick");
        let mut dlg = PlayerIntroduceDialog::new();
        dlg.init(&mut host);

        assert_eq!(dlg.base.message, "GameUI_PlayerName");
        assert_eq!(dlg.msg_box.message, "Please, choose another player name");
        assert_eq!(
            host.localize_calls,
            ["GameUI_PlayerName", "Please, choose another player name"]
        );

        assert!(dlg.name.b_allow_colorstrings);
        assert_eq!(
            dlg.name.rect,
            Rect {
                x: 188,
                y: 140,
                w: 270,
                h: 32
            }
        );
        assert_eq!(dlg.name.cvar_name.as_deref(), Some("name"));
        assert_eq!(dlg.name.get_buffer(), "ExistingNick"); // LinkCvar грузит из cvar
        assert_eq!(dlg.name.i_max_length, MAX_SCOREBOARDNAME);
        assert_eq!(MAX_SCOREBOARDNAME, 32);

        assert!(!dlg.base.b_auto_hide); // don't close automatically
        assert_eq!(dlg.base.parent, ParentRef::SelfRef); // Link(this)
        assert_eq!(dlg.msg_box.parent, ParentRef::OuterDialog); // msgBox.Link(this)
        assert!(dlg.base.on_positive_assigned);
        assert!(dlg.base.on_negative_assigned);
        assert_eq!(dlg.base.positive_button, "Ok");
        assert_eq!(dlg.base.negative_button, "Cancel");
        assert_eq!(
            dlg.items().to_vec(),
            vec![
                ItemKind::Background,
                ItemKind::DlgMessage,
                ItemKind::Yes,
                ItemKind::No,
                ItemKind::NameField,
            ]
        );
    }

    #[test]
    fn init_uses_localized_messages() {
        let mut host = host_with_name("Nick");
        host.translations
            .insert("GameUI_PlayerName".into(), "Имя игрока".into());
        host.translations.insert(
            "Please, choose another player name".into(),
            "Выбери другое имя".into(),
        );
        let mut dlg = PlayerIntroduceDialog::new();
        dlg.init(&mut host);
        assert_eq!(dlg.base.message, "Имя игрока");
        assert_eq!(dlg.msg_box.message, "Выбери другое имя");
    }

    #[test]
    fn check_is_name_valid_table() {
        assert!(check_is_name_valid("Alice"));
        assert!(check_is_name_valid("Player1")); // точное "Player" — нет
        assert!(check_is_name_valid("^1Bob"));
        assert!(!check_is_name_valid(""));
        assert!(!check_is_name_valid("default"));
        assert!(!check_is_name_valid("DEFAULT"));
        assert!(!check_is_name_valid("Unnamed"));
        assert!(!check_is_name_valid("Player"));
        assert!(!check_is_name_valid("player"));
        assert!(!check_is_name_valid("<Warrior> Player"));
        assert!(!check_is_name_valid("Shinji"));
        assert!(!check_is_name_valid("xxCSDuragiCOMyy")); // подстрока
        assert!(!check_is_name_valid("a Nero Claudius b")); // подстрока
    }

    #[test]
    fn write_or_discard_valid_writes_cvar_and_saves() {
        let mut host = host_with_name("Alice");
        let mut dlg = PlayerIntroduceDialog::new();
        dlg.init(&mut host);
        dlg.show();
        assert!(dlg.base.visible);

        dlg.write_or_discard(&mut host);

        assert_eq!(host.writes, [("name".to_string(), "Alice".to_string())]);
        assert_eq!(host.cvars.get("name").map(|s| s.as_str()), Some("Alice"));
        assert_eq!(host.commands, ["trysaveconfig\n"]); // SaveAndPopMenu
        assert!(!dlg.base.visible); // SaveAndPopMenu прячет окно
        assert_eq!(dlg.msg_box.show_count, 0);
        assert_eq!(dlg.name.write_cvar_calls, 1);
    }

    #[test]
    fn write_or_discard_invalid_shows_msg_box() {
        for invalid in ["", "Player", "xxNero Claudiusy"] {
            let mut host = host_with_name(invalid);
            let mut dlg = PlayerIntroduceDialog::new();
            dlg.init(&mut host);
            dlg.show();

            dlg.write_or_discard(&mut host);

            assert_eq!(dlg.msg_box.show_count, 1, "name={invalid:?}");
            assert!(dlg.msg_box.visible);
            assert!(host.writes.is_empty(), "name={invalid:?}");
            assert!(host.commands.is_empty(), "name={invalid:?}");
            assert!(dlg.base.visible); // окно не закрылось
            assert_eq!(dlg.name.write_cvar_calls, 0);
        }
    }

    #[test]
    fn key_down_escape_swallowed_by_derived() {
        let mut host = host_with_name("Alice");
        let mut dlg = PlayerIntroduceDialog::new();
        dlg.init(&mut host);
        dlg.show();
        let c = caller();
        dlg.p_caller = Some(c.clone());

        assert!(dlg.key_down(keys::K_ESCAPE, &mut host));
        assert!(dlg.key_down(keys::K_B_BUTTON, &mut host));

        // производный KeyDown проглотил Escape: ни базы, ни Hide/onNegative
        assert_eq!(dlg.base_key_down_calls, 0);
        assert!(dlg.base.visible);
        assert_eq!(dlg.base.hide_count, 0);
        assert_eq!(c.borrow().hide_count, 0);
        assert!(host.writes.is_empty());
    }

    #[test]
    fn base_key_down_escape_hides_and_calls_negative() {
        // Недостижимая через диалог ветка базы сохранена для прямого вызова.
        let mut host = host_with_name("Alice");
        let mut dlg = PlayerIntroduceDialog::new();
        dlg.init(&mut host);
        dlg.show();
        let c = caller();
        c.borrow_mut().visible = true;
        dlg.p_caller = Some(c.clone());

        assert!(dlg.base_key_down(keys::K_ESCAPE));

        assert_eq!(dlg.base_key_down_calls, 1);
        assert!(!dlg.base.visible);
        // Hide() в базе + Hide() в onNegative-лямбде вызывающего диалога
        assert_eq!(dlg.base.hide_count, 2);
        assert_eq!(c.borrow().hide_count, 1);
        assert!(!c.borrow().visible);
    }

    #[test]
    fn key_down_enter_on_name_writes_and_falls_through() {
        let mut host = host_with_name("Alice");
        let mut dlg = PlayerIntroduceDialog::new();
        dlg.init(&mut host);
        dlg.show();
        dlg.cursor_item = Some(ItemKind::NameField);
        dlg.holder_key_down_result = true;

        assert!(dlg.key_down(keys::K_ENTER, &mut host));

        assert_eq!(host.writes, [("name".to_string(), "Alice".to_string())]);
        assert_eq!(host.commands, ["trysaveconfig\n"]);
        assert_eq!(dlg.base_key_down_calls, 1); // fallthrough в базу
    }

    #[test]
    fn key_down_enter_invalid_name_shows_msg_box_and_falls_through() {
        let mut host = host_with_name("Player");
        let mut dlg = PlayerIntroduceDialog::new();
        dlg.init(&mut host);
        dlg.show();
        dlg.cursor_item = Some(ItemKind::NameField);
        dlg.holder_key_down_result = false;

        assert!(!dlg.key_down(keys::K_A_BUTTON, &mut host));

        assert_eq!(dlg.msg_box.show_count, 1);
        assert!(host.writes.is_empty());
        assert_eq!(dlg.base_key_down_calls, 1);
    }

    #[test]
    fn key_down_enter_not_on_name_does_not_write() {
        let mut host = host_with_name("Alice");
        let mut dlg = PlayerIntroduceDialog::new();
        dlg.init(&mut host);
        dlg.show();
        dlg.cursor_item = Some(ItemKind::Yes);
        dlg.holder_key_down_result = true;

        assert!(dlg.key_down(keys::K_KP_ENTER, &mut host));

        assert!(host.writes.is_empty());
        assert_eq!(dlg.msg_box.show_count, 0);
        assert_eq!(dlg.base_key_down_calls, 1);
    }

    #[test]
    fn key_down_other_key_delegates_to_base() {
        let mut host = host_with_name("Alice");
        let mut dlg = PlayerIntroduceDialog::new();
        dlg.init(&mut host);
        dlg.cursor_item = Some(ItemKind::NameField);
        dlg.holder_key_down_result = false;

        assert!(!dlg.key_down(65 /* 'a' */, &mut host));
        assert_eq!(dlg.base_key_down_calls, 1);
        assert!(host.writes.is_empty());
    }

    #[test]
    fn on_negative_hides_self_then_caller() {
        let mut host = host_with_name("Alice");
        let mut dlg = PlayerIntroduceDialog::new();
        dlg.init(&mut host);
        dlg.show();
        let c = caller();
        c.borrow_mut().visible = true;
        dlg.p_caller = Some(c.clone());

        dlg.on_negative();

        assert!(!dlg.base.visible);
        assert_eq!(dlg.base.hide_count, 1);
        assert_eq!(c.borrow().hide_count, 1);
        assert!(!c.borrow().visible);
    }

    #[test]
    fn on_negative_without_caller_does_not_panic() {
        let mut dlg = PlayerIntroduceDialog::new();
        dlg.show();
        dlg.on_negative(); // C++ разыменовал бы null; Rust — только себя
        assert!(!dlg.base.visible);
    }

    #[test]
    fn on_positive_is_write_or_discard() {
        let mut host = host_with_name("Bob");
        let mut dlg = PlayerIntroduceDialog::new();
        dlg.init(&mut host);
        dlg.show();
        dlg.on_positive(&mut host);
        assert_eq!(host.writes, [("name".to_string(), "Bob".to_string())]);
        assert!(!dlg.base.visible);
    }

    #[test]
    fn show_function_sets_caller_and_shows() {
        let mut dlg = PlayerIntroduceDialog::new();
        let c = caller();
        ui_player_introduce_dialog_show(&mut dlg, c.clone());
        assert!(dlg.p_caller.is_some());
        assert!(dlg.base.visible);
        assert_eq!(dlg.base.show_count, 1);
        // вызывающий не показывается/не скрывается самой функцией Show
        assert_eq!(c.borrow().show_count, 0);
        assert_eq!(c.borrow().hide_count, 0);
    }

    #[test]
    fn key_helpers_tables() {
        assert!(is_escape(keys::K_ESCAPE));
        assert!(is_escape(keys::K_B_BUTTON));
        assert!(!is_escape(keys::K_ENTER));
        assert!(is_enter(keys::K_ENTER));
        assert!(is_enter(keys::K_KP_ENTER));
        assert!(is_enter(keys::K_A_BUTTON));
        assert!(!is_enter(keys::K_ESCAPE));
        assert!(!is_enter(65));
    }

    #[test]
    fn field_link_cvar_and_write_cvar_roundtrip() {
        let mut host = host_with_name("Old");
        let mut field = MenuField::new();
        field.link_cvar("name", &mut host);
        assert_eq!(field.get_buffer(), "Old");
        field.set_buffer("NewNick");
        assert_eq!(field.GetBuffer(), "NewNick");
        field.WriteCvar(&mut host);
        assert_eq!(host.cvars.get("name").map(|s| s.as_str()), Some("NewNick"));
        assert_eq!(field.write_cvar_calls, 1);
    }
}
