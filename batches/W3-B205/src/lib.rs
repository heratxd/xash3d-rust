//! Порт `mainui/menus/dynamic/ScriptMenu.cpp` (динамическое меню по `*.scr`) в Rust.
//!
//! Standalone: package `w3_b205`, edition 2021, ноль зависимостей.
//! Реальная логика файла перенесена дословно: построение страниц из
//! `scrvardef_t`-списка (CfgScript — чужой файл, здесь dedup-типы данных),
//! пагинация по высоте страницы, `IsItemFits`/`PrepareItem`/`Save`,
//! list-колбэки `ListItemCvarGetCb`/`WriteCb`, кеш `SetScriptConfig`,
//! `FlipMenu`, две статические инстанции и `UI_*`-точки входа.
//! Движок/виджеты фреймворка — локальные `dedup`-типы и трейты ниже
//! (помечены `dedup`); сведение с соседними крейтами — у оркестратора.

use std::sync::Mutex;

// --- Константы из ScriptMenu.cpp и заголовков зависимостей ---

/// `ART_BANNER_SERVER` (ScriptMenu.cpp:33).
pub const ART_BANNER_SERVER: &str = "gfx/shell/head_advoptions";
/// `ART_BANNER_USER` (ScriptMenu.cpp:34).
pub const ART_BANNER_USER: &str = "gfx/shell/head_gameopts";
/// `IGNORE_ALREADY_USED_CVARS 1` (ScriptMenu.cpp:35): hostname/sv_password/
/// maxplayers уже есть в других меню, их пропускаем.
pub const IGNORE_ALREADY_USED_CVARS: bool = true;
/// dedup: `Utils.h` `CS_SIZE` — длина поля `Field::iMaxLength` для T_STRING.
pub const CS_SIZE: usize = 64;
/// dedup: `Primitive.h` `QMF_GRAYED = BIT(1)`.
pub const QMF_GRAYED: i32 = 1 << 1;
/// dedup: `Primitive.h` `QMF_INACTIVE = BIT(2)`.
pub const QMF_INACTIVE: i32 = 1 << 2;
/// dedup: `Primitive.h` `QMF_MOUSEONLY = BIT(7)`.
pub const QMF_MOUSEONLY: i32 = 1 << 7;
/// dedup: `Primitive.h` `QMF_NOTIFY = BIT(9)`.
pub const QMF_NOTIFY: i32 = 1 << 9;
/// dedup: `BtnsBMPTable.h` `EDefaultBtns::PC_CANCEL` (порядковый enum = 14).
pub const PC_CANCEL: i32 = 14;
/// dedup: `BtnsBMPTable.h` `EDefaultBtns::PC_DONE` (порядковый enum = 19).
pub const PC_DONE: i32 = 19;
/// Путь серверного скрипта из `UI_LoadScriptConfig`.
pub const SERVER_SCRIPT_PATH: &str = "settings.scr";
/// Путь пользовательского скрипта из `UI_LoadScriptConfig`.
pub const USER_SCRIPT_PATH: &str = "user.scr";

/// Cvar-ы, пропускаемые при `IGNORE_ALREADY_USED_CVARS` (ScriptMenu.cpp:203-205,
/// сравнение `stricmp` — без учёта регистра).
const IGNORED_CVAR_NAMES: [&str; 3] = ["hostname", "sv_password", "maxplayers"];

// --- dedup: данные CFGScript.h (парсинг *.scr — другой файл/крейт) ---

/// dedup: `cvartype_t` из `CFGScript.h` (дискриминанты = значениям enum в C).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CvarType {
    None,
    Bool,
    Number,
    List,
    String,
}

impl CvarType {
    /// Численное значение C-enum (`T_NONE=0 .. T_STRING=4`).
    pub fn discriminant(self) -> i32 {
        match self {
            CvarType::None => 0,
            CvarType::Bool => 1,
            CvarType::Number => 2,
            CvarType::List => 3,
            CvarType::String => 4,
        }
    }
}

/// dedup: `scrvarlistentry_t` из `CFGScript.h` (звено списка `next`
/// заменено вектором в [`ScrVarList`]).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ScrVarListEntry {
    pub sz_name: String,
    pub fl_value: f32,
}

/// dedup: `scrvarlist_t` из `CFGScript.h`. Поля `pArray`/`pModel`
/// (готовый `CStringArrayModel` для UI) здесь — не данные, а представление:
/// имена берутся из `entries` ([`ScrVarList::names`]), модель виджета —
/// [`SpinControlState::list`].
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ScrVarList {
    pub entries: Vec<ScrVarListEntry>,
}

impl ScrVarList {
    /// `iCount`.
    pub fn count(&self) -> usize {
        self.entries.len()
    }
    /// Имена пунктов = содержимое `pArray`/`pModel` в C (`L(entry->szName)`).
    pub fn names(&self) -> Vec<&str> {
        self.entries.iter().map(|e| e.sz_name.as_str()).collect()
    }
}

/// dedup: `scrvarnumber_t` из `CFGScript.h`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ScrVarNumber {
    pub f_min: f32,
    pub f_max: f32,
}

/// dedup: union `number`/`list` из `scrvardef_t` в `CFGScript.h` — enum-вид
/// переменной; дискриминант даёт [`ScrVarDef::type_`].
#[derive(Debug, Clone, PartialEq)]
pub enum ScrVarKind {
    None,
    Bool,
    Number(ScrVarNumber),
    List(ScrVarList),
    String,
}

/// dedup: `scrvardef_t` из `CFGScript.h` (без `next` — список заменён `Vec`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ScrVarDef {
    pub flags: i32,
    pub name: String,
    pub value: String,
    pub desc: String,
    pub kind: ScrVarKind,
}

impl Default for ScrVarKind {
    fn default() -> Self {
        ScrVarKind::None
    }
}

impl ScrVarDef {
    /// Поле `type` в C.
    pub fn type_(&self) -> CvarType {
        match &self.kind {
            ScrVarKind::None => CvarType::None,
            ScrVarKind::Bool => CvarType::Bool,
            ScrVarKind::Number(_) => CvarType::Number,
            ScrVarKind::List(_) => CvarType::List,
            ScrVarKind::String => CvarType::String,
        }
    }
    /// Доступ к union-ветке `number`.
    pub fn number(&self) -> Option<&ScrVarNumber> {
        match &self.kind {
            ScrVarKind::Number(n) => Some(n),
            _ => None,
        }
    }
    /// Доступ к union-ветке `list` (тот самый `&var->list` из колбэков).
    pub fn list(&self) -> Option<&ScrVarList> {
        match &self.kind {
            ScrVarKind::List(l) => Some(l),
            _ => None,
        }
    }
}

// --- dedup: внешние вызовы движка/парсера за трейтами ---

/// dedup: всё, что ScriptMenu.cpp берёт из `EngFuncs`:
/// `CvarSetValue`, `CvarSetString` (через `CMenuEditable::WriteCvar`),
/// `GetCvarFloat`, `GetCvarString` (через `LinkCvar`/`UpdateCvar`).
pub trait EngineFuncs {
    fn cvar_set_value(&mut self, name: &str, value: f32);
    fn cvar_set_string(&mut self, name: &str, value: &str);
    fn get_cvar_float(&self, name: &str) -> f32;
    fn get_cvar_string(&self, name: &str) -> String {
        let _ = name;
        String::new()
    }
}

/// dedup: `CSCR_LoadDefaultCVars` / `CSCR_FreeList` из `CFGScript.cpp`.
/// Возвращавшийся в C связный список заменён `Vec`; пустой список
/// соответствует `NULL`-головы в C (см. [`CMenuScriptConfig::set_script_config`]).
pub trait ScriptLoader {
    fn load_default_cvars(&mut self, path: &str) -> Vec<ScrVarDef>;
    /// `CSCR_FreeList(list)` — по умолчанию просто дропает список.
    fn free_list(&mut self, vars: Vec<ScrVarDef>) {
        drop(vars);
    }
}

// --- dedup: минимальные типы виджетов/фреймворка ---

pub use xtypes::{Rect, Size};

/// dedup: `QM_SMALLFONT` (`FontRenderer.h`) — размер шрифта editable-ов.
/// Остальные размеры фреймворку здесь не нужны.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CharSize {
    #[default]
    Default,
    SmallFont,
}

/// dedup: `CMenuEditable::cvarType_e` (`CVAR_VALUE`/`CVAR_STRING`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CvarLinkType {
    Value,
    String,
}

/// dedup: минимальный `CMenuBannerBitmap` (`Bitmap.h`) — только
/// `SetPicture(const char*)`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BannerBitmap {
    pub sz_pic: String,
}

impl BannerBitmap {
    pub fn new() -> Self {
        Self::default()
    }
    /// `SetPicture(pic, focusPic = NULL, pressPic = NULL)`.
    pub fn set_picture(&mut self, pic: &str) {
        self.sz_pic = pic.to_owned();
    }
}

/// dedup: минимальный `CMenuSpinControl` / его numeric-setup:
/// `Setup(fMin, fMax, fStep)`, `Setup(pModel)` для списков (ветка `list`),
/// `GetCurrentValue`/`SetCurrentValue` (= `m_flValue` базового editable),
/// `SetInactive`. Реальная отрисовка/клавиши — другой крейт.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SpinControlState {
    pub rect: Rect,
    pub flags: i32,
    pub f_min: f32,
    pub f_max: f32,
    pub f_step: f32,
    pub cur_value: f32,
    pub inactive: bool,
    /// Для T_LIST-спинов: тот же список, что в C лежит в `var->list`
    /// и передаётся колбэкам как `pExtra` (здесь — клон в виджете).
    pub list: Option<ScrVarList>,
}

impl SpinControlState {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn set_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.rect.set(x, y, w, h);
    }
    /// `Setup(fMin, fMax, fStep)`.
    pub fn setup(&mut self, f_min: f32, f_max: f32, f_step: f32) {
        self.f_min = f_min;
        self.f_max = f_max;
        self.f_step = f_step;
        self.list = None;
    }
    /// `Setup(pModel)` — списочный вариант (модель = тот же `ScrVarList`).
    pub fn setup_list(&mut self, list: ScrVarList) {
        self.list = Some(list);
    }
    pub fn set_inactive(&mut self, inactive: bool) {
        self.inactive = inactive;
    }
    pub fn set_current_value(&mut self, value: f32) {
        self.cur_value = value;
    }
    pub fn get_current_value(&self) -> f32 {
        self.cur_value
    }
}

/// dedup: вид editable-виджета (`CMenuCheckBox`/`CMenuSpinControl`/
/// `CMenuField` в `_Init`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditableKind {
    CheckBox,
    SpinControl,
    Field,
}

/// dedup: минимальный `CMenuEditable` — поля и методы, которыми пользуется
/// ScriptMenu.cpp: `LinkCvar`/`WriteCvar` (включая dispatch в onCvarGet/
/// onCvarWrite через list-ветку), `SetSize`, `SetCoord`, `SetCharSize`,
/// `iFlags`, `szStatusText`, `Show`. `UpdateCvar` повторяет
/// `Editable.cpp`: при наличии list-колбэка — он, иначе чтение cvar
/// движка по `cvar_type` при линковке.
#[derive(Debug, Clone, PartialEq)]
pub struct CMenuEditable {
    pub kind: EditableKind,
    pub cvar_name: String,
    pub cvar_type: CvarLinkType,
    pub status_text: String,
    pub size: Size,
    pub coord: (i32, i32),
    pub flags: i32,
    pub char_size: CharSize,
    /// `Field::iMaxLength` (только для `EditableKind::Field`).
    pub max_length: usize,
    /// Состояние спина, если виджет — `CMenuSpinControl`.
    pub spin: Option<SpinControlState>,
    /// `m_flValue`.
    pub fl_value: f32,
    /// `m_szString`.
    pub sz_string: String,
    pub visible: bool,
}

impl CMenuEditable {
    pub fn new(kind: EditableKind) -> Self {
        let spin = if kind == EditableKind::SpinControl {
            Some(SpinControlState::new())
        } else {
            None
        };
        Self {
            kind,
            cvar_name: String::new(),
            cvar_type: CvarLinkType::Value,
            status_text: String::new(),
            size: Size::default(),
            coord: (0, 0),
            flags: 0,
            char_size: CharSize::default(),
            max_length: 0,
            spin,
            fl_value: 0.0,
            sz_string: String::new(),
            visible: false,
        }
    }

    pub fn set_size(&mut self, w: i32, h: i32) {
        self.size = Size { w, h };
    }
    pub fn set_coord(&mut self, x: i32, y: i32) {
        self.coord = (x, y);
    }
    pub fn show(&mut self) {
        self.visible = true;
    }
    pub fn hide(&mut self) {
        self.visible = false;
    }

    /// `CMenuEditable::SetCvarValue`: `m_flValue = value` (+ `onCvarChange`/
    /// immediate-write фреймворка здесь не моделируются).
    pub fn set_cvar_value(&mut self, value: f32) {
        self.fl_value = value;
        if let Some(spin) = &mut self.spin {
            spin.cur_value = value;
        }
    }
    /// `GetCurrentValue()` спина: тот же `m_flValue`.
    pub fn get_current_value(&self) -> f32 {
        self.fl_value
    }
    /// `CMenuEditable::SetCvarString` с обрезкой `Q_strncpy(..., CS_SIZE)`.
    pub fn set_cvar_string(&mut self, string: &str) {
        self.sz_string = string.chars().take(CS_SIZE - 1).collect();
    }

    /// `LinkCvar(name, type)`: сохранить имя/тип и `UpdateCvar()` с force.
    pub fn link_cvar(&mut self, name: &str, cvar_type: CvarLinkType, engine: &mut dyn EngineFuncs) {
        self.cvar_name = name.to_owned();
        self.cvar_type = cvar_type;
        self.update_cvar(engine);
    }

    /// `CMenuEditable::UpdateCvar`: list-колбэк `onCvarGet`, если задан,
    /// иначе чтение значения cvar из движка по типу линковки.
    pub fn update_cvar(&mut self, engine: &mut dyn EngineFuncs) {
        let list = self
            .spin
            .as_ref()
            .and_then(|s| s.list.clone());
        if let Some(list) = list {
            list_item_cvar_get_cb(self, &list, engine);
            return;
        }
        match self.cvar_type {
            CvarLinkType::String => {
                let value = engine.get_cvar_string(&self.cvar_name);
                self.set_cvar_string(&value);
            }
            CvarLinkType::Value => {
                let value = engine.get_cvar_float(&self.cvar_name);
                self.set_cvar_value(value);
            }
        }
    }

    /// `CMenuEditable::WriteCvar`: `onCvarWrite`-колбэк для списков,
    /// иначе запись значения напрямую в cvar.
    pub fn write_cvar(&self, engine: &mut dyn EngineFuncs) {
        if let Some(spin) = &self.spin {
            if let Some(list) = &spin.list {
                list_item_cvar_write_cb(self, list, engine);
                return;
            }
        }
        match self.cvar_type {
            CvarLinkType::String => engine.cvar_set_string(&self.cvar_name, &self.sz_string),
            CvarLinkType::Value => engine.cvar_set_value(&self.cvar_name, self.fl_value),
        }
    }
}

/// `CMenuScriptConfig::ListItemCvarWriteCb` (ScriptMenu.cpp:141-151):
/// индекс = `(int)self->GetCurrentValue()`, значение — `entry->flValue`.
/// В C выход за конец списка — UB; здесь guard (no-op).
pub fn list_item_cvar_write_cb(
    item: &CMenuEditable,
    list: &ScrVarList,
    engine: &mut dyn EngineFuncs,
) {
    let entry_num = item.get_current_value() as i32;
    if entry_num < 0 {
        return;
    }
    if let Some(entry) = list.entries.get(entry_num as usize) {
        engine.cvar_set_value(&item.cvar_name, entry.fl_value);
    }
}

/// `CMenuScriptConfig::ListItemCvarGetCb` (ScriptMenu.cpp:153-171): найти
/// пункт списка с `flValue == GetCvarFloat(name)` и выбрать его индекс;
/// совпадения нет — значение не трогаем (в C `entry == NULL`).
pub fn list_item_cvar_get_cb(
    item: &mut CMenuEditable,
    list: &ScrVarList,
    engine: &dyn EngineFuncs,
) {
    let value = engine.get_cvar_float(&item.cvar_name);
    for (i, entry) in list.entries.iter().enumerate() {
        if entry.fl_value == value {
            item.set_cvar_value(i as f32);
            break;
        }
    }
}

// --- Порт ScriptMenu.cpp ---

/// `CMenuScriptConfigPage : CMenuItemsHolder` (ScriptMenu.cpp:37-50, 89-124).
#[derive(Debug, Clone, PartialEq)]
pub struct CMenuScriptConfigPage {
    pub rect: Rect,
    pub flags: i32,
    pub visible: bool,
    /// `m_bWrapCursor = false` — "Don't cycle in page".
    pub wrap_cursor: bool,
    /// `m_pItems` (здесь только editable-ы).
    pub items: Vec<CMenuEditable>,
    /// `m_iCurrentHeight`.
    current_height: i32,
    /// `m_iPadding`.
    padding: i32,
}

impl Default for CMenuScriptConfigPage {
    fn default() -> Self {
        Self::new()
    }
}

impl CMenuScriptConfigPage {
    /// Ctor (ScriptMenu.cpp:89-95): `m_bWrapCursor=false`, высота 0,
    /// паддинг 16, `SetRect(360, 230, 660, 440)` — `_Init` потом
    /// переопределяет rect первой/своих страниц.
    pub fn new() -> Self {
        Self {
            rect: Rect::new(360, 230, 660, 440),
            flags: 0,
            visible: false,
            wrap_cursor: false,
            items: Vec::new(),
            current_height: 0,
            padding: 16,
        }
    }

    pub fn set_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.rect.set(x, y, w, h);
    }
    pub fn show(&mut self) {
        self.visible = true;
    }
    pub fn hide(&mut self) {
        self.visible = false;
    }
    pub fn current_height(&self) -> i32 {
        self.current_height
    }
    pub fn padding(&self) -> i32 {
        self.padding
    }

    /// `IsItemFits` (ScriptMenu.cpp:105-110): влезает ли предмет ещё на
    /// этой странице (`>= size.h` — уже нет).
    pub fn is_item_fits(&self, item: &CMenuEditable) -> bool {
        if self.current_height + item.size.h + self.padding >= self.rect.sz.h {
            return false;
        }
        true
    }

    /// `PrepareItem` (ScriptMenu.cpp:112-116): координата `(0,
    /// m_iCurrentHeight)`, высота сдвигается на `item.h + padding`.
    pub fn prepare_item(&mut self, item: &mut CMenuEditable) {
        item.set_coord(0, self.current_height);
        self.current_height += item.size.h + self.padding;
    }

    pub fn add_item(&mut self, item: CMenuEditable) {
        self.items.push(item);
    }

    /// `Save` (ScriptMenu.cpp:118-124): `WriteCvar()` по всем предметам.
    pub fn save(&self, engine: &mut dyn EngineFuncs) {
        for item in &self.items {
            item.write_cvar(engine);
        }
    }
}

/// dedup: действие кнопок `_Init` (`VoidCb` в C) — имя, а не замыкание.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScriptButtonAction {
    /// `VoidCb(&CMenuScriptConfig::SaveAndPopMenu)` — кнопка Done.
    SaveAndPopMenu,
    /// `VoidCb(&CMenuScriptConfig::Hide)` — кнопка Cancel.
    Hide,
}

/// dedup: `CMenuPicButton`, добавленный `AddButton` фреймворка.
#[derive(Debug, Clone, PartialEq)]
pub struct MenuButton {
    pub sz_name: String,
    pub sz_status: String,
    /// Идентификатор `PC_*` из `EDefaultBtns`.
    pub pic: i32,
    pub on_released: ScriptButtonAction,
    pub flags: i32,
}

/// dedup: запись `m_pItems` фреймворка — только то, что нужно для
/// индексов страниц (`m_iPagesIndex`/`m_iPagesCount` в C).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameworkItem {
    Background,
    Banner,
    Button(usize),
    PageSelector,
    /// Индекс страницы в `pages`.
    Page(usize),
}

/// `CMenuScriptConfig : CMenuFramework` (ScriptMenu.cpp:52-87).
/// `m_pVars` публичен в C — здесь поле `vars` тоже публично.
#[derive(Debug, Clone)]
pub struct CMenuScriptConfig {
    /// Имя из ctor `CMenuFramework("ScriptConfig")`.
    pub name: String,
    /// `banner` из `CMenuFramework`.
    pub banner: BannerBitmap,
    /// `szName` окна (заголовок, ставится `UI_*`-функциями).
    pub sz_name: String,
    /// `m_pVars` — `None` = NULL-голова списка в C.
    pub vars: Option<Vec<ScrVarDef>>,
    /// `m_szConfig` (путь последнего `SetScriptConfig`).
    config: Option<String>,
    /// `m_iVarsCount` (out-параметр `CSCR_LoadDefaultCVars`).
    vars_count: usize,
    /// Страницы конфига (`m_pItems[m_iPagesIndex .. +m_iPagesCount]` в C).
    pages: Vec<CMenuScriptConfigPage>,
    /// `m_iPagesIndex` — позиция первого Page в `items`.
    pages_index: usize,
    /// `m_iPagesCount`.
    pages_count: usize,
    /// `m_iCurrentPage`.
    current_page: usize,
    /// `pageSelector` — спин страниц (1-based, как в `_Init`).
    pub page_selector: SpinControlState,
    /// Кнопки Done/Cancel из `_Init`.
    buttons: Vec<MenuButton>,
    /// `m_pItems` фреймворка (dedup-упрощение до [`FrameworkItem`]).
    items: Vec<FrameworkItem>,
    /// `WasInit()` базового фреймворка (guard `_Init` при `Show`).
    was_init: bool,
    /// Видимость окна (dedup `Show`/`Hide` — стек окон).
    shown: bool,
}

impl Default for CMenuScriptConfig {
    fn default() -> Self {
        Self::new()
    }
}

impl CMenuScriptConfig {
    /// Ctor (ScriptMenu.cpp:126-130): всё занулено, `m_pVars = NULL`.
    pub fn new() -> Self {
        Self {
            name: "ScriptConfig".to_owned(),
            banner: BannerBitmap::new(),
            sz_name: String::new(),
            vars: None,
            config: None,
            vars_count: 0,
            pages: Vec::new(),
            pages_index: 0,
            pages_count: 0,
            current_page: 0,
            page_selector: SpinControlState::new(),
            buttons: Vec::new(),
            items: Vec::new(),
            was_init: false,
            shown: false,
        }
    }

    pub fn config_path(&self) -> Option<&str> {
        self.config.as_deref()
    }
    pub fn vars_count(&self) -> usize {
        self.vars_count
    }
    pub fn pages(&self) -> &[CMenuScriptConfigPage] {
        &self.pages
    }
    pub fn pages_index(&self) -> usize {
        self.pages_index
    }
    pub fn pages_count(&self) -> usize {
        self.pages_count
    }
    pub fn current_page(&self) -> usize {
        self.current_page
    }
    pub fn buttons(&self) -> &[MenuButton] {
        &self.buttons
    }
    pub fn items(&self) -> &[FrameworkItem] {
        &self.items
    }
    pub fn was_init(&self) -> bool {
        self.was_init
    }
    pub fn is_shown(&self) -> bool {
        self.shown
    }
    /// `UI_*_IsAvailable`: `m_pVars != NULL`.
    pub fn is_available(&self) -> bool {
        self.vars.is_some()
    }

    /// dedup: `CMenuFramework::AddButton(name, status, pic, cb)` —
    /// новый `MenuButton` + запись в `items`.
    pub fn add_button(
        &mut self,
        name: &str,
        status: &str,
        pic: i32,
        action: ScriptButtonAction,
    ) -> usize {
        let index = self.buttons.len();
        self.buttons.push(MenuButton {
            sz_name: name.to_owned(),
            sz_status: status.to_owned(),
            pic,
            on_released: action,
            flags: 0,
        });
        self.items.push(FrameworkItem::Button(index));
        index
    }

    /// dedup: нажатие кнопки по индексу — выполнить её `onReleased`.
    /// Done -> [`Self::save_and_pop_menu`], Cancel -> [`Self::hide`].
    pub fn activate_button(&mut self, index: usize, engine: &mut dyn EngineFuncs) {
        let Some(button) = self.buttons.get(index) else {
            return;
        };
        match button.on_released {
            ScriptButtonAction::SaveAndPopMenu => self.save_and_pop_menu(engine),
            ScriptButtonAction::Hide => self.hide(),
        }
    }

    /// `_Init` под гардом `WasInit()` фреймворка (Show вызывает один раз).
    pub fn init(&mut self, engine: &mut dyn EngineFuncs) {
        if !self.was_init {
            self.was_init = true;
            self._init(engine);
        }
    }

    /// dedup: `CMenuFramework::Show` — при первом показе `_Init`, затем виден.
    pub fn show(&mut self, engine: &mut dyn EngineFuncs) {
        self.init(engine);
        self.shown = true;
    }

    /// dedup: `CMenuFramework::Hide`.
    pub fn hide(&mut self) {
        self.shown = false;
    }

    /// `_Init` (ScriptMenu.cpp:173-292) — дословно, включая rect-ы страниц,
    /// порядок кнопок и сброс флагов (у страниц со второй — без MOUSEONLY).
    fn _init(&mut self, engine: &mut dyn EngineFuncs) {
        self.items.push(FrameworkItem::Background);
        self.items.push(FrameworkItem::Banner);
        self.add_button(
            "Done",
            "Save and Go back to previous menu",
            PC_DONE,
            ScriptButtonAction::SaveAndPopMenu,
        );
        self.add_button(
            "GameUI_Cancel",
            "Go back to previous menu",
            PC_CANCEL,
            ScriptButtonAction::Hide,
        );

        let Some(vars) = self.vars.clone() else {
            return;
        };

        self.page_selector.set_rect(780, 180, 160, 32);
        self.items.push(FrameworkItem::PageSelector);

        let mut page = CMenuScriptConfigPage::new();
        page.set_rect(340, 255, 660, 500);
        page.flags &= !(QMF_GRAYED | QMF_INACTIVE | QMF_MOUSEONLY);
        page.show();
        self.current_page = 0;
        self.pages_count = 1;
        self.pages_index = self.items.len();
        self.items.push(FrameworkItem::Page(0));
        self.pages.push(page);

        for var in &vars {
            // IGNORE_ALREADY_USED_CVARS: hostname/sv_password/maxplayers.
            if IGNORE_ALREADY_USED_CVARS
                && IGNORED_CVAR_NAMES
                    .iter()
                    .any(|ignored| var.name.eq_ignore_ascii_case(ignored))
            {
                continue;
            }

            let (mut editable, link_type) = match &var.kind {
                ScrVarKind::Bool => (
                    CMenuEditable::new(EditableKind::CheckBox),
                    CvarLinkType::Value,
                ),
                ScrVarKind::Number(number) => {
                    let f_min = if number.f_min == -1.0 { -9999.0 } else { number.f_min };
                    let f_max = if number.f_max == -1.0 { 9999.0 } else { number.f_max };
                    let mut editable = CMenuEditable::new(EditableKind::SpinControl);
                    let mut spin = SpinControlState::new();
                    spin.setup(f_min, f_max, 1.0);
                    editable.spin = Some(spin);
                    (editable, CvarLinkType::Value)
                }
                ScrVarKind::String => {
                    let mut editable = CMenuEditable::new(EditableKind::Field);
                    editable.max_length = CS_SIZE;
                    (editable, CvarLinkType::String)
                }
                ScrVarKind::List(list) => {
                    let mut editable = CMenuEditable::new(EditableKind::SpinControl);
                    let mut spin = SpinControlState::new();
                    spin.setup_list(list.clone());
                    editable.spin = Some(spin);
                    (editable, CvarLinkType::Value)
                }
                ScrVarKind::None => continue,
            };

            if var.type_() != CvarType::Bool {
                editable.set_size(300, 32);
            }

            editable.flags |= QMF_NOTIFY;
            // editable->szName = var->name; — закомментирован в C.
            editable.status_text = var.desc.clone(); // L(var->desc) — lookup снаружи
            editable.char_size = CharSize::SmallFont;
            editable.link_cvar(&var.name, link_type, engine);
            editable.flags &= !(QMF_GRAYED | QMF_INACTIVE | QMF_MOUSEONLY);
            editable.show();

            // create new page
            if !self.pages.last().unwrap().is_item_fits(&editable) {
                let mut new_page = CMenuScriptConfigPage::new();
                new_page.hide();
                new_page.flags &= !(QMF_GRAYED | QMF_INACTIVE);
                new_page.set_rect(340, 255, 660, 440);
                self.pages_count += 1;
                let page_index = self.pages.len();
                self.pages.push(new_page);
                self.items.push(FrameworkItem::Page(page_index));
            }

            let page = self.pages.last_mut().unwrap();
            page.prepare_item(&mut editable);
            page.add_item(editable);
        }

        self.page_selector.set_inactive(false);
        self.page_selector.setup(1.0, self.pages_count as f32, 1.0);
        self.page_selector.set_current_value(1.0);
        // pageSelector.onChanged = VoidCb(&CMenuScriptConfig::FlipMenu)
    }

    /// `SetScriptConfig` (ScriptMenu.cpp:294-320). Блок `#if 0` про
    /// `earlyInit`/регистрацию cvar-ов в C мёртв и не портируется.
    pub fn set_script_config(
        &mut self,
        path: &str,
        early_init: bool,
        loader: &mut dyn ScriptLoader,
    ) {
        let _ = early_init; // тело под #if 0 в оригинале

        if let (Some(current), Some(_)) = (&self.config, &self.vars) {
            if current.eq_ignore_ascii_case(path) {
                return; // do nothing
            }
        }

        self.config = Some(path.to_owned());

        if let Some(old_vars) = self.vars.take() {
            loader.free_list(old_vars);
        }

        let loaded = loader.load_default_cvars(path);
        self.vars_count = loaded.len();
        // Пустой результат = NULL-голова списка в C.
        self.vars = if loaded.is_empty() { None } else { Some(loaded) };
    }

    /// `FlipMenu` (ScriptMenu.cpp:322-333): индекс = значение селектора - 1,
    /// старая страница Hide, новая Show. В C индекс не проверяется (UB при
    /// мусоре); здесь guard — выход за диапазон = no-op.
    pub fn flip_menu(&mut self) {
        let new_index = self.page_selector.get_current_value() as i32 - 1;
        if new_index < 0 {
            return;
        }
        let new_index = new_index as usize;
        if new_index >= self.pages.len() || self.current_page >= self.pages.len() {
            return;
        }
        self.pages[self.current_page].hide();
        self.pages[new_index].show();
        self.current_page = new_index;
    }

    /// `SaveAndPopMenu` (ScriptMenu.cpp:60-66): `Save()` по всем страницам
    /// (в C — `m_pItems[m_iPagesIndex .. +m_iPagesCount]`), затем PopMenu.
    pub fn save_and_pop_menu(&mut self, engine: &mut dyn EngineFuncs) {
        for page in &self.pages {
            page.save(engine);
        }
        self.hide();
    }
}

/// Две статичные инстанции ScriptMenu.cpp:335-336 — здесь один держатель
/// вместо `static CMenuScriptConfig staticServerOptions/staticUserOptions`.
#[derive(Debug, Default)]
pub struct ScriptMenus {
    pub server: CMenuScriptConfig,
    pub user: CMenuScriptConfig,
}

impl ScriptMenus {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn adv_server_options_menu(&mut self, engine: &mut dyn EngineFuncs) {
        ui_adv_server_options_menu(self, engine);
    }
    pub fn adv_user_options_menu(&mut self, engine: &mut dyn EngineFuncs) {
        ui_adv_user_options_menu(self, engine);
    }
    pub fn load_script_config(&mut self, loader: &mut dyn ScriptLoader) {
        ui_load_script_config(self, loader);
    }
    pub fn adv_user_options_is_available(&self) -> bool {
        ui_adv_user_options_is_available(self)
    }
    pub fn adv_server_options_is_available(&self) -> bool {
        ui_adv_server_options_is_available(self)
    }
}

/// Глобальные инстанции вместо двух file-static в C.
pub fn script_menus() -> &'static Mutex<ScriptMenus> {
    static SCRIPT_MENUS: std::sync::OnceLock<Mutex<ScriptMenus>> = std::sync::OnceLock::new();
    SCRIPT_MENUS.get_or_init(|| Mutex::new(ScriptMenus::new()))
}

/*
=================
UI_AdvServerOptions_Menu
=================
*/
/// `UI_AdvServerOptions_Menu` (ScriptMenu.cpp:338-343).
///
/// ВНИМАНИЕ, верность оригиналу: в C строка `staticUserOptions.szName =
/// L("Server Options")` (строка 341) ставит заголовок именно
/// *пользовательской* инстанции, а не серверной — баг оригинала,
/// сохранён как есть.
pub fn ui_adv_server_options_menu(menus: &mut ScriptMenus, engine: &mut dyn EngineFuncs) {
    menus.server.banner.set_picture(ART_BANNER_SERVER);
    menus.user.sz_name = "Server Options".to_owned(); // BUG оригинала: не server!
    menus.server.show(engine);
}

/*
=================
UI_AdvUserOptions_Menu
=================
*/
/// `UI_AdvUserOptions_Menu` (ScriptMenu.cpp:345-350).
pub fn ui_adv_user_options_menu(menus: &mut ScriptMenus, engine: &mut dyn EngineFuncs) {
    menus.user.banner.set_picture(ART_BANNER_USER);
    menus.user.sz_name = "GameUI_MultiplayerAdvanced".to_owned();
    menus.user.show(engine);
}

/*
=================
UI_LoadScriptConfig
=================
*/
/// `UI_LoadScriptConfig` (ScriptMenu.cpp:352-357): "yes, create cvars if needed".
pub fn ui_load_script_config(menus: &mut ScriptMenus, loader: &mut dyn ScriptLoader) {
    menus
        .server
        .set_script_config(SERVER_SCRIPT_PATH, true, loader);
    menus.user.set_script_config(USER_SCRIPT_PATH, true, loader);
}

/// `UI_AdvUserOptions_IsAvailable` (ScriptMenu.cpp:359-362).
pub fn ui_adv_user_options_is_available(menus: &ScriptMenus) -> bool {
    menus.user.is_available()
}

/// `UI_AdvServerOptions_IsAvailable` (ScriptMenu.cpp:364-367).
pub fn ui_adv_server_options_is_available(menus: &ScriptMenus) -> bool {
    menus.server.is_available()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// Записывающий движок: фиксирует каждый вызов по порядку.
    #[derive(Debug, Default)]
    struct RecordingEngine {
        floats: HashMap<String, f32>,
        strings: HashMap<String, String>,
        calls: Vec<String>,
    }

    impl RecordingEngine {
        fn with_float(name: &str, value: f32) -> Self {
            let mut engine = Self::default();
            engine.floats.insert(name.to_owned(), value);
            engine
        }
    }

    impl EngineFuncs for RecordingEngine {
        fn cvar_set_value(&mut self, name: &str, value: f32) {
            self.calls.push(format!("set_value:{name}={value}"));
            self.floats.insert(name.to_owned(), value);
        }
        fn cvar_set_string(&mut self, name: &str, value: &str) {
            self.calls.push(format!("set_string:{name}={value}"));
            self.strings.insert(name.to_owned(), value.to_owned());
        }
        fn get_cvar_float(&self, name: &str) -> f32 {
            *self.floats.get(name).unwrap_or(&0.0)
        }
        fn get_cvar_string(&self, name: &str) -> String {
            self.strings.get(name).cloned().unwrap_or_default()
        }
    }

    /// Фейковый загрузчик *.scr: отдаёт заготовленные списки по пути,
    /// пишет историю загрузок и освобождений (`CSCR_FreeList`).
    #[derive(Debug, Default)]
    struct FakeLoader {
        by_path: HashMap<String, Vec<ScrVarDef>>,
        loads: Vec<String>,
        freed: Vec<usize>,
    }

    impl FakeLoader {
        fn with(path: &str, vars: Vec<ScrVarDef>) -> Self {
            let mut loader = Self::default();
            loader.by_path.insert(path.to_owned(), vars);
            loader
        }
    }

    impl ScriptLoader for FakeLoader {
        fn load_default_cvars(&mut self, path: &str) -> Vec<ScrVarDef> {
            self.loads.push(path.to_owned());
            self.by_path.get(path).cloned().unwrap_or_default()
        }
        fn free_list(&mut self, vars: Vec<ScrVarDef>) {
            self.freed.push(vars.len());
        }
    }

    fn var(name: &str, kind: ScrVarKind) -> ScrVarDef {
        ScrVarDef {
            flags: 0,
            name: name.to_owned(),
            value: String::new(),
            desc: format!("desc-{name}"),
            kind,
        }
    }

    fn list_kind(entries: &[(&str, f32)]) -> ScrVarKind {
        ScrVarKind::List(ScrVarList {
            entries: entries
                .iter()
                .map(|(name, value)| ScrVarListEntry {
                    sz_name: (*name).to_owned(),
                    fl_value: *value,
                })
                .collect(),
        })
    }

    fn menu_with_vars(vars: Vec<ScrVarDef>, engine: &mut RecordingEngine) -> CMenuScriptConfig {
        let mut loader = FakeLoader::with("settings.scr", vars);
        let mut menu = CMenuScriptConfig::new();
        menu.set_script_config("settings.scr", false, &mut loader);
        menu.init(engine);
        menu
    }

    #[test]
    fn ctor_and_page_defaults() {
        let menu = CMenuScriptConfig::new();
        assert_eq!(menu.name, "ScriptConfig");
        assert!(menu.vars.is_none());
        assert_eq!(menu.vars_count(), 0);
        assert_eq!(menu.pages_count(), 0);
        assert!(!menu.is_available());
        assert!(!menu.is_shown());

        let page = CMenuScriptConfigPage::new();
        assert_eq!(page.rect, Rect::new(360, 230, 660, 440));
        assert_eq!(page.padding(), 16);
        assert_eq!(page.current_height(), 0);
        assert!(!page.wrap_cursor);
        assert!(!page.visible);
    }

    #[test]
    fn page_is_item_fits_and_prepare_item() {
        let mut page = CMenuScriptConfigPage::new();
        page.set_rect(0, 0, 660, 100);
        let mut item = CMenuEditable::new(EditableKind::Field);
        item.set_size(300, 32);

        assert!(page.is_item_fits(&item)); // 0+32+16=48 < 100
        page.prepare_item(&mut item);
        assert_eq!(item.coord, (0, 0));
        assert_eq!(page.current_height(), 48);

        let mut item2 = CMenuEditable::new(EditableKind::Field);
        item2.set_size(300, 32);
        assert!(page.is_item_fits(&item2)); // 48+32+16=96 < 100
        page.prepare_item(&mut item2);
        assert_eq!(item2.coord, (0, 48));
        assert_eq!(page.current_height(), 96);

        assert!(!page.is_item_fits(&item2)); // 96+32+16 >= 100

        // Ровно граница: 0+84+16=100 >= 100 — не влезает.
        let fresh = CMenuScriptConfigPage::new();
        let mut page2 = fresh;
        page2.set_rect(0, 0, 660, 100);
        let mut tall = CMenuEditable::new(EditableKind::Field);
        tall.set_size(300, 84);
        assert!(!page2.is_item_fits(&tall));
    }

    #[test]
    fn set_script_config_cache_free_and_reload_on_empty() {
        let vars = vec![
            var("a", ScrVarKind::Bool),
            var("b", ScrVarKind::String),
        ];
        let mut loader = FakeLoader::with("Settings.SCR", vars);
        let mut menu = CMenuScriptConfig::new();

        menu.set_script_config("Settings.SCR", true, &mut loader);
        assert_eq!(loader.loads.len(), 1);
        assert_eq!(menu.vars_count(), 2);
        assert!(menu.is_available());

        // Тот же путь (иной регистр) при живом m_pVars — no-op.
        menu.set_script_config("settings.scr", true, &mut loader);
        assert_eq!(loader.loads.len(), 1);
        assert!(loader.freed.is_empty());

        // Новый путь — старый список освобождён, новый загружен (пусто = NULL).
        menu.set_script_config("empty.scr", true, &mut loader);
        assert_eq!(loader.freed, vec![2]);
        assert_eq!(menu.vars_count(), 0);
        assert!(!menu.is_available());
        assert_eq!(menu.config_path(), Some("empty.scr"));

        // vars == None: кеш не срабатывает, тот же путь грузится снова.
        menu.set_script_config("empty.scr", true, &mut loader);
        assert_eq!(
            loader.loads,
            vec!["Settings.SCR".to_owned(), "empty.scr".to_owned(), "empty.scr".to_owned()]
        );
    }

    #[test]
    fn init_without_vars_adds_only_done_cancel() {
        let mut engine = RecordingEngine::default();
        let mut menu = CMenuScriptConfig::new();
        menu.init(&mut engine);

        assert_eq!(menu.pages().len(), 0);
        assert_eq!(menu.pages_count(), 0);
        let names: Vec<&str> = menu.buttons().iter().map(|b| b.sz_name.as_str()).collect();
        assert_eq!(names, vec!["Done", "GameUI_Cancel"]);
        assert_eq!(menu.buttons()[0].pic, PC_DONE);
        assert_eq!(menu.buttons()[0].on_released, ScriptButtonAction::SaveAndPopMenu);
        assert_eq!(menu.buttons()[0].sz_status, "Save and Go back to previous menu");
        assert_eq!(menu.buttons()[1].pic, PC_CANCEL);
        assert_eq!(menu.buttons()[1].on_released, ScriptButtonAction::Hide);
        assert_eq!(menu.buttons()[1].sz_status, "Go back to previous menu");
        assert_eq!(
            menu.items(),
            &[
                FrameworkItem::Background,
                FrameworkItem::Banner,
                FrameworkItem::Button(0),
                FrameworkItem::Button(1),
            ]
        );
        // _Init вызван один раз: повторный init ничего не добавляет.
        menu.init(&mut engine);
        assert_eq!(menu.buttons().len(), 2);
        assert_eq!(menu.items().len(), 4);
    }

    #[test]
    fn init_builds_editables_by_type_and_skips_ignored() {
        let mut engine = RecordingEngine::default();
        engine.floats.insert("cl_flag".to_owned(), 1.0);
        engine.floats.insert("rate".to_owned(), 3.5);
        engine.floats.insert("volume".to_owned(), 7.0);
        engine.floats.insert("quality".to_owned(), 20.0);
        engine
            .strings
            .insert("player_name".to_owned(), "hello".to_owned());

        let vars = vec![
            var("hostname", ScrVarKind::String),      // ignored
            var("SV_PASSWORD", ScrVarKind::String),   // ignored, иной регистр
            var("MaxPlayers", ScrVarKind::Number(ScrVarNumber { f_min: 1.0, f_max: 32.0 })),
            var("cl_flag", ScrVarKind::Bool),
            var("rate", ScrVarKind::Number(ScrVarNumber { f_min: -1.0, f_max: -1.0 })),
            var("volume", ScrVarKind::Number(ScrVarNumber { f_min: 0.0, f_max: 10.0 })),
            var("player_name", ScrVarKind::String),
            var("quality", list_kind(&[("Low", 0.0), ("Med", 10.0), ("High", 20.0)])),
            var("broken", ScrVarKind::None),          // default: continue
        ];
        let menu = menu_with_vars(vars, &mut engine);

        assert_eq!(menu.pages().len(), 1);
        assert_eq!(menu.pages_index(), 5); // background,banner,2 кнопки,pageSelector
        assert_eq!(menu.pages_count(), 1);
        let items = &menu.pages()[0].items;
        assert_eq!(items.len(), 5);

        // T_BOOL -> CheckBox/CVAR_VALUE, размер не трогается (не 300x32).
        assert_eq!(items[0].kind, EditableKind::CheckBox);
        assert_eq!(items[0].cvar_type, CvarLinkType::Value);
        assert_eq!(items[0].size, Size::default());
        assert_eq!(items[0].fl_value, 1.0);

        // T_NUMBER с min/max == -1 -> -9999/9999, шаг 1.
        assert_eq!(items[1].kind, EditableKind::SpinControl);
        let spin = items[1].spin.as_ref().unwrap();
        assert_eq!((spin.f_min, spin.f_max, spin.f_step), (-9999.0, 9999.0, 1.0));
        assert_eq!(items[1].fl_value, 3.5);
        assert_eq!(items[1].size, Size { w: 300, h: 32 });

        // T_NUMBER с явными границами.
        let spin = items[2].spin.as_ref().unwrap();
        assert_eq!((spin.f_min, spin.f_max), (0.0, 10.0));
        assert_eq!(items[2].fl_value, 7.0);

        // T_STRING -> Field/CVAR_STRING, iMaxLength = CS_SIZE, значение из движка.
        assert_eq!(items[3].kind, EditableKind::Field);
        assert_eq!(items[3].cvar_type, CvarLinkType::String);
        assert_eq!(items[3].max_length, CS_SIZE);
        assert_eq!(items[3].sz_string, "hello");

        // T_LIST -> Spin с моделью; onCvarGet выбрал индекс по значению 20.
        assert_eq!(items[4].kind, EditableKind::SpinControl);
        let spin = items[4].spin.as_ref().unwrap();
        let list = spin.list.as_ref().unwrap();
        assert_eq!(list.names(), vec!["Low", "Med", "High"]);
        assert_eq!(items[4].fl_value, 2.0);
        assert_eq!(items[4].get_current_value(), 2.0);

        // Общие выставления _Init по всем editable-ам.
        for item in items {
            assert_eq!(item.flags & QMF_NOTIFY, QMF_NOTIFY);
            assert_eq!(item.flags & (QMF_GRAYED | QMF_INACTIVE | QMF_MOUSEONLY), 0);
            assert_eq!(item.char_size, CharSize::SmallFont);
            assert!(item.visible);
            assert_eq!(item.status_text, format!("desc-{}", item.cvar_name));
        }

        // Селектор страниц: rect, неактивен снят, Setup(1, 1, 1), value=1.
        assert_eq!(menu.page_selector.rect, Rect::new(780, 180, 160, 32));
        assert!(!menu.page_selector.inactive);
        assert_eq!(menu.page_selector.f_max, 1.0);
        assert_eq!(menu.page_selector.get_current_value(), 1.0);
    }

    #[test]
    fn init_paginates_10_9_6() {
        let mut engine = RecordingEngine::default();
        let vars: Vec<ScrVarDef> = (0..25)
            .map(|i| var(&format!("str_{i}"), ScrVarKind::String))
            .collect();
        let menu = menu_with_vars(vars, &mut engine);

        // Шаг строки 32+16=48. Страница 1 (h=500): 10 шт, далее (h=440): 9 шт.
        assert_eq!(menu.pages_count(), 3);
        let counts: Vec<usize> = menu.pages().iter().map(|p| p.items.len()).collect();
        assert_eq!(counts, vec![10, 9, 6]);
        assert_eq!(menu.pages_index(), 5);
        assert_eq!(menu.items().len(), 8); // 5 базовых + 3 страницы

        assert_eq!(menu.pages()[0].rect, Rect::new(340, 255, 660, 500));
        assert_eq!(menu.pages()[1].rect, Rect::new(340, 255, 660, 440));
        assert_eq!(menu.pages()[2].rect, Rect::new(340, 255, 660, 440));
        assert!(menu.pages()[0].visible);
        assert!(!menu.pages()[1].visible);
        assert!(!menu.pages()[2].visible);

        // Координаты сбрасываются на каждой странице.
        assert_eq!(menu.pages()[0].items[1].coord, (0, 48));
        assert_eq!(menu.pages()[1].items[0].coord, (0, 0));
        assert_eq!(menu.pages()[1].items[1].coord, (0, 48));
        assert_eq!(menu.pages()[2].items[0].coord, (0, 0));
    }

    #[test]
    fn flip_menu_switches_pages_and_guards_range() {
        let mut engine = RecordingEngine::default();
        let vars: Vec<ScrVarDef> = (0..12)
            .map(|i| var(&format!("s{i}"), ScrVarKind::String))
            .collect();
        let mut menu = menu_with_vars(vars, &mut engine);
        assert_eq!(menu.pages().len(), 2);
        assert_eq!(menu.current_page(), 0);

        menu.page_selector.set_current_value(2.0);
        menu.flip_menu();
        assert_eq!(menu.current_page(), 1);
        assert!(!menu.pages()[0].visible);
        assert!(menu.pages()[1].visible);

        menu.page_selector.set_current_value(1.0);
        menu.flip_menu();
        assert_eq!(menu.current_page(), 0);
        assert!(menu.pages()[0].visible);
        assert!(!menu.pages()[1].visible);

        // Вне диапазона: в C — UB, здесь no-op без паники и без смены страниц.
        menu.page_selector.set_current_value(99.0);
        menu.flip_menu();
        assert_eq!(menu.current_page(), 0);
        assert!(menu.pages()[0].visible);
    }

    #[test]
    fn list_callbacks_write_and_get() {
        let list = ScrVarList {
            entries: vec![
                ScrVarListEntry { sz_name: "Low".to_owned(), fl_value: 0.0 },
                ScrVarListEntry { sz_name: "Med".to_owned(), fl_value: 10.0 },
                ScrVarListEntry { sz_name: "High".to_owned(), fl_value: 20.0 },
            ],
        };
        let mut engine = RecordingEngine::with_float("quality", 10.0);
        let mut item = CMenuEditable::new(EditableKind::SpinControl);
        let mut spin = SpinControlState::new();
        spin.setup_list(list.clone());
        item.spin = Some(spin);
        item.cvar_name = "quality".to_owned();
        item.cvar_type = CvarLinkType::Value;

        // GetCb: значение 10 -> индекс 1.
        list_item_cvar_get_cb(&mut item, &list, &engine);
        assert_eq!(item.get_current_value(), 1.0);

        // GetCb без совпадения: значение не меняется.
        engine.floats.insert("quality".to_owned(), 42.0);
        list_item_cvar_get_cb(&mut item, &list, &engine);
        assert_eq!(item.get_current_value(), 1.0);

        // WriteCb: индекс 2 -> flValue 20, а не сырой индекс.
        item.set_cvar_value(2.0);
        list_item_cvar_write_cb(&item, &list, &mut engine);
        assert_eq!(engine.calls, vec!["set_value:quality=20"]);

        // WriteCvar того же editable диспетчит в тот же WriteCb.
        item.set_cvar_value(0.0);
        item.write_cvar(&mut engine);
        assert_eq!(
            engine.calls,
            vec!["set_value:quality=20", "set_value:quality=0"]
        );
    }

    #[test]
    fn save_and_pop_menu_writes_all_in_order_and_hides() {
        let mut engine = RecordingEngine::default();
        let vars = vec![
            var("b_flag", ScrVarKind::Bool),
            var("n_num", ScrVarKind::Number(ScrVarNumber { f_min: 0.0, f_max: 100.0 })),
            var("s_str", ScrVarKind::String),
        ];
        let mut menu = menu_with_vars(vars, &mut engine);
        menu.show(&mut engine);
        assert!(menu.is_shown());

        menu.pages[0].items[0].set_cvar_value(1.0);
        menu.pages[0].items[1].set_cvar_value(7.0);
        menu.pages[0].items[2].set_cvar_string(&"abc".to_owned());

        engine.calls.clear();
        menu.save_and_pop_menu(&mut engine);
        assert_eq!(
            engine.calls,
            vec![
                "set_value:b_flag=1",
                "set_value:n_num=7",
                "set_string:s_str=abc",
            ]
        );
        assert!(!menu.is_shown()); // PopMenu после Save

        // Cancel-кнопка — просто Hide, без записи.
        menu.show(&mut engine);
        engine.calls.clear();
        let cancel = menu
            .buttons()
            .iter()
            .position(|b| b.pic == PC_CANCEL)
            .unwrap();
        menu.activate_button(cancel, &mut engine);
        assert!(engine.calls.is_empty());
        assert!(!menu.is_shown());
    }

    #[test]
    fn ui_load_and_adv_menus_banners_availability_and_faithful_name_bug() {
        let mut loader = FakeLoader::default();
        loader.by_path.insert(
            SERVER_SCRIPT_PATH.to_owned(),
            vec![var("sv_flag", ScrVarKind::Bool)],
        );
        loader.by_path.insert(
            USER_SCRIPT_PATH.to_owned(),
            vec![var("cl_flag", ScrVarKind::Bool)],
        );
        let mut menus = ScriptMenus::new();
        let mut engine = RecordingEngine::default();

        assert!(!ui_adv_server_options_is_available(&menus));
        assert!(!ui_adv_user_options_is_available(&menus));

        ui_load_script_config(&mut menus, &mut loader);
        assert_eq!(loader.loads, vec!["settings.scr", "user.scr"]);
        assert!(ui_adv_server_options_is_available(&menus));
        assert!(ui_adv_user_options_is_available(&menus));

        ui_adv_server_options_menu(&mut menus, &mut engine);
        assert_eq!(menus.server.banner.sz_pic, ART_BANNER_SERVER);
        assert!(menus.server.is_shown());
        // Верность оригиналу (ScriptMenu.cpp:341): заголовок ставится
        // пользовательской инстанции, серверная остаётся без заголовка.
        assert_eq!(menus.user.sz_name, "Server Options");
        assert_eq!(menus.server.sz_name, "");

        ui_adv_user_options_menu(&mut menus, &mut engine);
        assert_eq!(menus.user.banner.sz_pic, ART_BANNER_USER);
        assert_eq!(menus.user.sz_name, "GameUI_MultiplayerAdvanced");
        assert!(menus.user.is_shown());
    }

    #[test]
    fn scrvardef_accessors_match_cfg_script_union() {
        let number = var("n", ScrVarKind::Number(ScrVarNumber { f_min: 1.0, f_max: 2.0 }));
        assert_eq!(number.type_(), CvarType::Number);
        assert_eq!(number.type_().discriminant(), 2);
        assert_eq!(number.number().unwrap().f_max, 2.0);
        assert!(number.list().is_none());

        let list_var = var("l", list_kind(&[("A", 1.0), ("B", 2.0)]));
        assert_eq!(list_var.type_(), CvarType::List);
        assert_eq!(list_var.list().unwrap().count(), 2);
        assert_eq!(list_var.list().unwrap().names(), vec!["A", "B"]);
        assert!(list_var.number().is_none());

        assert_eq!(var("b", ScrVarKind::Bool).type_().discriminant(), 1);
        assert_eq!(var("s", ScrVarKind::String).type_().discriminant(), 4);
        assert_eq!(ScrVarDef::default().type_(), CvarType::None);
    }

    #[test]
    fn constants_match_cpp() {
        assert_eq!(ART_BANNER_SERVER, "gfx/shell/head_advoptions");
        assert_eq!(ART_BANNER_USER, "gfx/shell/head_gameopts");
        assert!(IGNORE_ALREADY_USED_CVARS);
        assert_eq!(CS_SIZE, 64);
        assert_eq!(QMF_GRAYED, 1 << 1);
        assert_eq!(QMF_INACTIVE, 1 << 2);
        assert_eq!(QMF_MOUSEONLY, 1 << 7);
        assert_eq!(QMF_NOTIFY, 1 << 9);
        assert_eq!(PC_CANCEL, 14);
        assert_eq!(PC_DONE, 19);
    }
}
