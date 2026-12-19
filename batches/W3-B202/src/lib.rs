//! Порт `xash3d/mainui/menus/VideoModes.cpp` (311 строк) — меню выбора
//! видеорежима (`CMenuVidModes` + модель списка `CMenuVidModesModel`):
//! список режимов от движка (`EngFuncs::GetModeString`), `SetConfig`
//! (применение режима/fullscreen/vsync + test-mode на 10 секунд при уходе
//! в fullscreen), `ApplyChanges`/`RevertChanges` (prev-состояние из cvar),
//! `Draw` с таймером test-mode, `_Init` раскладка контролов, `Precache`/`Menu`.
//!
//! Standalone: package `w3_b202`, edition 2021, ноль зависимостей.
//! Движок (`EngFuncs` + `gpGlobals->time` + `UI_IsXashFWGS`) — локальный
//! трейт [`VidModesEngine`]; виджеты фреймворка (`CMenuCheckBox`,
//! `CMenuTable`, `CMenuYesNoMessageBox`, `CMenuFramework`, баннер/фон) —
//! минимальные `dedup`-копии только с используемыми этим файлом
//! полями/методами (помечены `dedup` в коде и в SUMMARY.md).
//!
//! Сборка оригинала: ветки `#ifdef NEW_ENGINE_INTERFACE` (FWGS) —
//! `vid_setmode <mode>` / `vid_setmode <w> <h>` при `UI_IsXashFWGS()`,
//! иначе `vid_mode <mode>`; cvar vsync — `gl_vsync` вместо
//! `gl_swapInterval`; prevModeX/prevModeY из cvar `width`/`height`.
//! Вне `#ifdef` (старый интерфейс) — `vid_mode` всегда, vsync
//! `gl_swapInterval`, prevModeX/Y нет; здесь портирована FWGS-ветка,
//! выбор внутри неё — рантайм-проверка `UI_IsXashFWGS()` как в C.
//!
//! Сохранённые quirks оригинала:
//! - Цикл `Update`: `for (i = VID_MODES_POS; i < 64 - VID_MODES_POS; i++)`,
//!   т.е. индексы массива 2..62, движок запрашивается по индексам 0..60
//!   (фактически 0..59 при полном списке), `m_iNumModes = i` — первый
//!   null-индекс или 62. Слоты массива за `m_iNumModes` не зачищаются
//!   (stale-указатели в C; здесь stale-строки в фиксированном массиве).
//! - `GetCellText(line, column)` игнорирует `column` и не проверяет
//!   диапазон (в Rust — `None` вне массива/слота: отклонение, см. NEEDS).
//! - `SetConfig`: ветка fullscreen срабатывает при
//!   `prevFullscreen == windowed.bChecked` (дословно, включая случаи
//!   «full-screen уже был»/«windowed уже был» с повторной записью cvar);
//!   `testMode` взводится от смены режима только в fullscreen.
//! - `RevertChanges`: при откате FROM fullscreen сначала гасит
//!   `fullscreen`, меняет режим, и второй записи fullscreen нет;
//!   иначе режим, затем fullscreen.
//! - `Draw`: `(int)(timer - time)` — усечение к нулю, при остатке
//!   в (0,1) сообщение уже «0 seconds remaining», откат — на следующем
//!   кадре при остатке <= 0.

#![allow(dead_code)]

// --- Константы файла и заголовков (BtnsBMPTable.h / Framework.h) ---

/// `ART_BANNER` (`VideoModes.cpp:30`).
pub const ART_BANNER: &str = "gfx/shell/head_vidmodes";

/// dedup: `EDefaultBtns::PC_CANCEL = 14` (`BtnsBMPTable.h:35`).
pub const PC_CANCEL: i32 = 14;
/// dedup: `EDefaultBtns::PC_OK = 22` (`BtnsBMPTable.h:43`).
pub const PC_OK: i32 = 22;

/// dedup: `MAX_FRAMEWORK_PICBUTTONS` (`Framework.h:22`) — лимит
/// `CMenuFramework::AddButton` (в C при переполнении `Host_Error`+NULL;
/// здесь `add_button` возвращает `None`).
pub const MAX_FRAMEWORK_PICBUTTONS: usize = 16;

/// dedup: cvar vsync в ветке `NEW_ENGINE_INTERFACE` (`gl_vsync`);
/// в `#else` оригинала — `gl_swapInterval`.
pub const VSYNC_CVAR: &str = "gl_vsync";

/// Размер массива `m_szModes[64]` модели (`VideoModes.cpp:50`).
pub const MAX_MODES: i32 = 64;
/// Длительность test-mode, с (`testModeTimer = gpGlobals->time + 10.0f`).
pub const TEST_MODE_DURATION: f32 = 10.0;
/// Размер буфера `testModeMsg[256]`; `Draw` пишет через
/// `snprintf(msg, sizeof-1, ...)` — максимум 255 символов + NUL.
pub const TEST_MODE_MSG_SIZE: usize = 256;

/// Позиции/значения enum файла (`VideoModes.cpp:32-39`).
pub const VID_NOMODE: i32 = -2;
/// движковое значение «нет режима».
pub const VID_AUTOMODE: i32 = -1;
/// движковое значение «авто».
pub const VID_NOMODE_POS: i32 = 0;
/// позиция в массиве модели.
pub const VID_AUTOMODE_POS: i32 = 1;
/// позиция в массиве модели.
pub const VID_MODES_POS: i32 = 2;
/// с этой позиции в массиве начинаются движковые режимы.

fn bool_to_f32(v: bool) -> f32 {
    if v {
        1.0
    } else {
        0.0
    }
}

// --- dedup: примитивы BaseItem (Coord.h/Primitive.h) ---

pub use xtypes::{Point, Size};

/// dedup: `bound(min, num, max)` (`Primitive.h:29`) — тернарный кламп
/// как в макросe: `num >= min ? (num < max ? num : max) : min`.
/// (Именно его зовёт `CMenuTable::SetCurrentIndex` с max = rows —
/// индекс может стать равным rows, см. [`CMenuTable::set_current_index`].)
pub fn bound(min: i32, num: i32, max: i32) -> i32 {
    if num >= min {
        if num < max {
            num
        } else {
            max
        }
    } else {
        min
    }
}

/// dedup: минимальная база `CMenuBaseItem` — поля и методы, реально
/// используемые VideoModes.cpp и dedup-виджетами ниже: `pos`/`size`,
/// `szName`/`szStatusText`, `SetCoord`/`SetSize`/`SetRect`,
/// `SetNameAndStatus`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MenuBaseItem {
    pub pos: Point,
    pub size: Size,
    pub name: String,
    pub status_text: String,
}

impl MenuBaseItem {
    pub fn new() -> Self {
        Self::default()
    }
    /// `SetNameAndStatus(name, status)` из BaseItem.h.
    pub fn set_name_and_status(&mut self, name: &str, status: &str) {
        self.name = name.to_owned();
        self.status_text = status.to_owned();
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
}

// --- dedup: движковое окружение за трейтом ---

/// dedup: всё, что VideoModes.cpp берёт снаружи: `EngFuncs::GetModeString`,
/// `ClientCmd(TRUE, ..)`, `CvarSetValue`, `GetCvarFloat`, `PIC_Load`
/// (`enginecallback_menu.h`), `UI_IsXashFWGS()` (`BaseMenu.h`) и
/// `gpGlobals->time` (секунды). `framework_draw` — дефолтный no-op
/// placeholder для `CMenuFramework::Draw()` в хвосте `CMenuVidModes::Draw`
/// (отрисовка items/banner/background — чужой батч; интегратор переопределяет).
pub trait VidModesEngine {
    /// `EngFuncs::GetModeString(mode)` — строка режима или None (NULL в C).
    fn get_mode_string(&mut self, mode: i32) -> Option<String>;
    /// `EngFuncs::ClientCmd(immediate, cmd)`.
    fn client_cmd(&mut self, immediate: bool, cmd: &str);
    /// `EngFuncs::CvarSetValue(name, value)`.
    fn cvar_set_value(&mut self, name: &str, value: f32);
    /// `EngFuncs::GetCvarFloat(name)`.
    fn get_cvar_float(&mut self, name: &str) -> f32;
    /// `UI_IsXashFWGS(void)`.
    fn is_xash_fwgs(&self) -> bool;
    /// `gpGlobals->time` (секунды).
    fn time(&self) -> f32;
    /// `EngFuncs::PIC_Load(path)`.
    fn pic_load(&mut self, path: &str);
    /// dedup: `CMenuFramework::Draw()` — хвост `CMenuVidModes::Draw`.
    /// По умолчанию no-op (в C рисует весь фреймворк одним вызовом).
    fn framework_draw(&mut self) {}
}

// --- dedup: CMenuBitmap / баннер / фон ---

/// dedup: минимальный `CMenuBitmap` (`Bitmap.h`) — только `szPic` и
/// `SetPicture(const char*)`, что нужно баннеру этого меню.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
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

/// dedup: `CMenuBannerBitmap : public CMenuBitmap` (`Bitmap.h`), поле
/// `banner` класса `CMenuFramework`.
pub type CMenuBannerBitmap = CMenuBitmap;
/// dedup: `CMenuBackgroundBitmap : public CMenuBitmap`
/// (`BackgroundBitmap.h`), поле `background` класса `CMenuBaseWindow`.
pub type CMenuBackgroundBitmap = CMenuBitmap;

// --- dedup: CMenuCheckBox минимум (CheckBox.h/.cpp, Editable.cpp) ---

/// dedup: `CMenuCheckBox : public CMenuEditable` — только используемое
/// VideoModes.cpp: публичное `bChecked`, `SetNameAndStatus`, `SetCoord`,
/// `LinkCvar(name)` (→ `CVAR_VALUE`: force-update → `SetOriginalValue` →
/// `UpdateEditable`: `bChecked = !!GetCvarFloat(name)`), `WriteCvar()`
/// (→ `CvarSetValue(name, m_flValue)`; без `onCvarWrite`).
/// Ctor как в C: size 32x32, `bChecked = false`,
/// `bUpdateImmediately = false` (zero-init статического инстанса),
/// `m_flValue = m_flOriginalValue = 0`. Картинки `cb_*`, звук и
/// `KeyUp`-переключение не перенесены; [`Self::toggle`] повторяет
/// `KeyUp`-путь без `!bChangeOnPressed` только по состоянию/своему
/// значению (без звука/`QM_CHANGED` — события у экрана это
/// `windowed/vidList.onChanged`, их зовёт интегратор/тест явно).
#[derive(Debug, Clone, PartialEq)]
pub struct CMenuCheckBox {
    pub base: MenuBaseItem,
    /// `bChecked` (публичное поле в C).
    pub b_checked: bool,
    /// `bUpdateImmediately` (Editable; у статического инстанса false).
    pub b_update_immediately: bool,
    cvar_name: Option<String>,
    value: f32,
    original_value: f32,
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
        Self {
            base,
            b_checked: false,
            b_update_immediately: false,
            cvar_name: None,
            value: 0.0,
            original_value: 0.0,
        }
    }
    pub fn set_name_and_status(&mut self, name: &str, status: &str) {
        self.base.set_name_and_status(name, status);
    }
    pub fn set_coord(&mut self, x: i32, y: i32) {
        self.base.set_coord(x, y);
    }
    pub fn cvar_name(&self) -> Option<&str> {
        self.cvar_name.as_deref()
    }
    /// `m_flValue` (Editable::CvarValue).
    pub fn cvar_value(&self) -> f32 {
        self.value
    }
    pub fn original_value(&self) -> f32 {
        self.original_value
    }
    /// `LinkCvar(name)` (CheckBox.h): `CVAR_VALUE` + `UpdateEditable`.
    /// Цепочка Editable.cpp дословно: имя → `m_bForceUpdate` →
    /// `UpdateCvar` (`GetCvarFloat` → `SetOriginalValue` → `SetCvarValue`)
    /// → `UpdateEditable` (`bChecked = !!GetCvarFloat(name)`, второй
    /// запрос cvar как в C).
    pub fn link_cvar(&mut self, name: &str, eng: &mut dyn VidModesEngine) {
        self.cvar_name = Some(name.to_owned());
        let val = eng.get_cvar_float(name);
        self.set_original_value(val, eng);
        self.update_editable(eng);
    }
    /// `SetOriginalValue(val)`: `m_flValue = m_flOriginalValue = val`,
    /// затем `SetCvarValue(m_flOriginalValue)`.
    pub fn set_original_value(&mut self, val: f32, eng: &mut dyn VidModesEngine) {
        self.value = val;
        self.original_value = val;
        self.set_cvar_value(self.original_value, eng);
    }
    /// `SetCvarValue(value)`: `m_flValue = value`; при
    /// `bUpdateImmediately` — сразу `WriteCvar()` в движок.
    pub fn set_cvar_value(&mut self, value: f32, eng: &mut dyn VidModesEngine) {
        self.value = value;
        if self.b_update_immediately {
            self.write_cvar(eng);
        }
    }
    /// `UpdateEditable()`: `bChecked = !!EngFuncs::GetCvarFloat(name)`.
    pub fn update_editable(&mut self, eng: &mut dyn VidModesEngine) {
        if let Some(name) = self.cvar_name.clone() {
            self.b_checked = eng.get_cvar_float(&name) != 0.0;
        }
    }
    /// `WriteCvar()` без `onCvarWrite`: `CvarSetValue(name, m_flValue)`.
    /// Без связанного имени в C — NULL-именованный вызов движка; здесь no-op.
    pub fn write_cvar(&self, eng: &mut dyn VidModesEngine) {
        if let Some(name) = &self.cvar_name {
            eng.cvar_set_value(name, self.value);
        }
    }
    /// Переключение как в `KeyUp` при `!bChangeOnPressed` (без звука/
    /// фокуса): `bChecked = !bChecked`, `SetCvarValue(bChecked)`.
    /// При `bUpdateImmediately=false` в движок сразу ничего не пишется —
    /// именно поэтому `CMenuVidModes::SetConfig` зовёт `vsync.WriteCvar()`.
    pub fn toggle(&mut self, eng: &mut dyn VidModesEngine) {
        self.b_checked = !self.b_checked;
        let v = bool_to_f32(self.b_checked);
        self.set_cvar_value(v, eng);
    }
}

// --- dedup: CMenuTable минимум (Table.h/.cpp) ---

/// dedup: колонка `CMenuTable` (`Table.h:145-149`): шапка, ширина
/// (доля/`flWidth`), `fStaticWidth`.
#[derive(Debug, Clone, PartialEq)]
pub struct TableColumn {
    pub header_text: String,
    pub width: f32,
    pub fixed: bool,
}

/// dedup: `MAX_TABLE_COLUMNS` (`Table.h:23`) — гвард `SetupColumn`.
pub const MAX_TABLE_COLUMNS: i32 = 16;

/// dedup: минимальный `CMenuTable : public CMenuBaseItem` — только
/// используемое VideoModes.cpp: `SetRect`, `SetupColumn(0, .., 1.0)`,
/// `SetModel(model)` (→ `model.Update()`), `GetCurrentIndex()`,
/// `SetCurrentIndex(idx)` с дословной семантикой `Table.cpp:155-174`
/// (bound по `GetRows()` — здесь snapshot строк на момент `SetModel`,
/// т.к. в Rust модель владеет меню отдельным полем, а не указателем;
/// `iTopItem`/`iNumRows` воспроизводятся, `iNumRows=0` до VidInit таблицы).
/// Отрисовка, ключи, скролл — порт Table (W3-B165), в этот файл не входят.
#[derive(Debug, Clone, PartialEq)]
pub struct CMenuTable {
    pub base: MenuBaseItem,
    columns: Vec<TableColumn>,
    current_index: i32,
    top_item: i32,
    num_rows: i32,
    model_rows: i32,
    has_model: bool,
}

impl Default for CMenuTable {
    fn default() -> Self {
        Self::new()
    }
}

impl CMenuTable {
    pub fn new() -> Self {
        Self {
            base: MenuBaseItem::new(),
            columns: Vec::new(),
            current_index: 0,
            top_item: 0,
            num_rows: 0,
            model_rows: 0,
            has_model: false,
        }
    }
    /// `SetRect(x, y, w, h)`.
    pub fn set_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.base.set_rect(x, y, w, h);
    }
    /// `SetupColumn(num, text, width, fixed=false)` = `SetHeaderText` +
    /// `SetColumnWidth`; вне `[0, MAX_TABLE_COLUMNS)` — молча игнорируется,
    /// как гвард в Table.h.
    pub fn setup_column(&mut self, num: i32, text: &str, width: f32) {
        self.setup_column_ex(num, text, width, false);
    }
    pub fn setup_column_ex(&mut self, num: i32, text: &str, width: f32, fixed: bool) {
        if num < 0 || num >= MAX_TABLE_COLUMNS {
            return;
        }
        let idx = num as usize;
        while self.columns.len() <= idx {
            self.columns.push(TableColumn {
                header_text: String::new(),
                width: 0.0,
                fixed: false,
            });
        }
        self.columns[idx] = TableColumn {
            header_text: text.to_owned(),
            width,
            fixed,
        };
    }
    pub fn columns(&self) -> &[TableColumn] {
        &self.columns
    }
    /// `SetModel(model)`: `m_pModel = model; m_pModel->Update();`
    /// (dedup: дополнительно снимок `GetRows()` для bound в
    /// `SetCurrentIndex` — в C таблица читает живую модель-указатель).
    pub fn set_model(&mut self, model: &mut CMenuVidModesModel, eng: &mut dyn VidModesEngine) {
        model.update(eng);
        self.model_rows = model.get_rows();
        self.has_model = true;
    }
    /// Обновить snapshot строк (dedup-сантехника владельца модели:
    /// меню зовёт перед `SetCurrentIndex` в `_VidInit`, где C читала
    /// живую модель).
    pub fn sync_model_rows(&mut self, rows: i32) {
        self.model_rows = rows;
    }
    pub fn has_model(&self) -> bool {
        self.has_model
    }
    pub fn model_rows(&self) -> i32 {
        self.model_rows
    }
    /// `GetCurrentIndex()` → `iCurItem`.
    pub fn get_current_index(&self) -> i32 {
        self.current_index
    }
    pub fn top_item(&self) -> i32 {
        self.top_item
    }
    /// `iNumRows` (видимых строк после VidInit таблицы) — dedup-поле
    /// для ветки `SetCurrentIndex`; VideoModes.cpp само его не ставит.
    pub fn set_num_rows(&mut self, num_rows: i32) {
        self.num_rows = num_rows;
    }
    pub fn num_rows(&self) -> i32 {
        self.num_rows
    }
    /// `SetCurrentIndex(idx)` (`Table.cpp:155-174`) дословно, кроме
    /// источника строк (snapshot вместо живой модели):
    /// `iCurItem = bound(0, idx, GetRows())` — внимание, max = rows,
    /// не rows-1: индекс может встать на один за последней строкой.
    pub fn set_current_index(&mut self, idx: i32) {
        self.current_index = bound(0, idx, self.model_rows);
        if self.current_index < self.top_item {
            self.top_item = self.current_index;
        }
        if self.num_rows != 0 {
            if self.current_index > self.top_item + self.num_rows - 1 {
                self.top_item = self.current_index - self.num_rows + 1;
            }
            if self.top_item > self.model_rows - self.num_rows {
                self.top_item = self.model_rows - self.num_rows;
            }
            if self.top_item < 0 {
                self.top_item = 0;
            }
        } else {
            self.top_item = 0;
        }
    }
}

// --- dedup: CMenuYesNoMessageBox минимум (YesNoMessageBox.h/.cpp) ---

/// dedup: цель `onPositive`/`onNegative` (`CEventCallback` в C:
/// `VoidCb(&CMenuVidModes::ApplyChanges)` / `..::RevertChanges`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MsgBoxAction {
    ApplyChanges,
    RevertChanges,
}

/// dedup: минимальный `CMenuYesNoMessageBox : public CMenuBaseWindow` —
/// только используемое VideoModes.cpp: `SetMessage`, поля
/// `onPositive`/`onNegative`, `Link(this)`, `Show()`/`Hide()`/
/// `IsVisible()`. Ctor как в C: `bAutoHide = true`, `alert=false`.
/// В C `SetMessage(testModeMsg)` хранит указатель на буфер меню
/// (алиас: `Draw` обновляет текст одной записью в буфер); здесь
/// `message` — копия, синхронизируется в `draw` меню при каждой
/// записи testModeMsg (эффект тот же). Внутренние yes/no-кнопки,
/// `Draw`/`KeyDown` окна — порт YesNoMessageBox, сюда не перенесены;
/// порядок «Hide, затем callback» кнопок воспроизведён методами
/// `test_mode_positive`/`test_mode_negative` самого меню.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CMenuYesNoMessageBox {
    pub message: String,
    pub on_positive: Option<MsgBoxAction>,
    pub on_negative: Option<MsgBoxAction>,
    /// `Link(CMenuItemsHolder*)` — здесь всегда владеющее меню.
    pub linked: bool,
    pub open: bool,
    pub b_auto_hide: bool,
}

impl Default for CMenuYesNoMessageBox {
    fn default() -> Self {
        Self::new()
    }
}

impl CMenuYesNoMessageBox {
    pub fn new() -> Self {
        Self {
            message: String::new(),
            on_positive: None,
            on_negative: None,
            linked: false,
            open: false,
            b_auto_hide: true,
        }
    }
    /// `SetMessage(const char *msg)` → `dlgMessage1.szName = msg`.
    pub fn set_message(&mut self, msg: &str) {
        self.message = msg.to_owned();
    }
    /// `Link(CMenuItemsHolder *h)` (`m_pParent = h`): родитель здесь
    /// всегда владеющее `CMenuVidModes` — храним только факт связи.
    pub fn link(&mut self) {
        self.linked = true;
    }
    /// Открыть диалог (dedup `OpenCb`).
    pub fn show(&mut self) {
        self.open = true;
    }
    pub fn hide(&mut self) {
        self.open = false;
    }
    pub fn is_visible(&self) -> bool {
        self.open
    }
}

// --- dedup: CMenuPicButton / кнопки фреймворка ---

/// dedup: действие кнопки (`CEventCallback onReleased` в C):
/// `VoidCb(&CMenuVidModes::SetConfig)` у Apply,
/// `VoidCb(&CMenuVidModes::Hide)` у Cancel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonAction {
    SetConfig,
    Hide,
}

/// dedup: минимальный `CMenuPicButton` (`PicButton.h`) — поля, которые
/// выставляет `CMenuFramework::AddButton` и зовёт этот экран:
/// `SetNameAndStatus`, `SetPicture(EDefaultBtns)`, `iFlags`, `onReleased`,
/// `SetCoord`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CMenuPicButton {
    pub base: MenuBaseItem,
    pub pic_id: i32,
    pub on_released: ButtonAction,
    pub flags: i32,
}

impl CMenuPicButton {
    pub fn new() -> Self {
        Self {
            base: MenuBaseItem::new(),
            pic_id: 0,
            on_released: ButtonAction::Hide,
            flags: 0,
        }
    }
    pub fn set_name_and_status(&mut self, name: &str, status: &str) {
        self.base.set_name_and_status(name, status);
    }
    pub fn set_picture_id(&mut self, id: i32) {
        self.pic_id = id;
    }
    pub fn set_coord(&mut self, x: i32, y: i32) {
        self.base.set_coord(x, y);
    }
}

/// dedup: элемент в списке `CMenuItemsHolder::m_pItems` в порядке
/// `AddItem` из `_Init` (в C — сырые указатели на виджеты).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuItem {
    Background,
    Banner,
    Button(usize),
    Windowed,
    Vsync,
    VidList,
}

// ---------------------------------------------------------------------------
// CMenuVidModesModel (VideoModes.cpp:41-51, 94-108)
// ---------------------------------------------------------------------------

/// Порт `CMenuVidModesModel : public CMenuBaseModel`: строки списка
/// видеорежимов, `m_szModes[64]` + `m_iNumModes`.
/// Статически (global `uiVidModes`) в C всё zero-init: указатели NULL,
/// `m_iNumModes = 0` — здесь пустые слоты/`rows = 0` до первого `Update`.
#[derive(Debug, Clone, PartialEq)]
pub struct CMenuVidModesModel {
    modes: [Option<String>; MAX_MODES as usize],
    num_modes: i32,
}

impl Default for CMenuVidModesModel {
    fn default() -> Self {
        Self::new()
    }
}

impl CMenuVidModesModel {
    pub fn new() -> Self {
        Self {
            modes: std::array::from_fn(|_| None),
            num_modes: 0,
        }
    }

    /// `CMenuVidModesModel::Update()` (`UI_VidModes_GetModesList`) —
    /// дословно: слоты 0/1 — `L("<Current window size>")` /
    /// `L("<Desktop size>")`; далее `i` от `VID_MODES_POS` пока
    /// `i < 64 - VID_MODES_POS`, `EngFuncs::GetModeString(i - VID_MODES_POS)`,
    /// break на первом NULL; `m_iNumModes = i`. Строки `L("...")`
    /// переданы как есть (локализация — за общим крейтом).
    /// Слоты за `num_modes` не зачищаются (как указатели в C).
    pub fn update(&mut self, eng: &mut dyn VidModesEngine) {
        self.modes[VID_NOMODE_POS as usize] = Some("<Current window size>".to_owned());
        self.modes[VID_AUTOMODE_POS as usize] = Some("<Desktop size>".to_owned());

        let mut i: i32 = VID_MODES_POS;
        while i < MAX_MODES - VID_MODES_POS {
            match eng.get_mode_string(i - VID_MODES_POS) {
                Some(mode) => {
                    self.modes[i as usize] = Some(mode);
                    i += 1;
                }
                None => break,
            }
        }
        self.num_modes = i;
    }

    /// `GetColumns() const { return 1; }`.
    pub const fn get_columns(&self) -> i32 {
        1
    }
    /// `GetRows() const { return m_iNumModes; }`.
    pub const fn get_rows(&self) -> i32 {
        self.num_modes
    }
    /// `GetCellText(line, column)` → `m_szModes[line]`: `column`
    /// игнорируется. В C индекс не проверяется (UB/мусор за границами,
    /// stale-указатели за rows); здесь — `None` для line вне `[0,64)`
    /// или пустого слота, stale-слоты внутри массива возвращаются как в C.
    pub fn get_cell_text(&self, line: i32, _column: i32) -> Option<&str> {
        if line < 0 {
            return None;
        }
        self.modes
            .get(line as usize)
            .and_then(|slot| slot.as_deref())
    }
    /// Сырой слот массива `m_szModes[line]` (для интегратора/тестов).
    pub fn mode_at(&self, line: i32) -> Option<&str> {
        self.get_cell_text(line, 0)
    }
}

// ---------------------------------------------------------------------------
// CMenuVidModes (VideoModes.cpp:53-86, 110-290)
// ---------------------------------------------------------------------------

/// Порт `CMenuVidModes : public CMenuFramework`. База
/// `CMenuFramework`/`CMenuBaseWindow` — композиция dedup-полей:
/// `name` (`"CMenuVidModes"` из ctor), `background`, `banner`, список
/// `items`/`buttons`, `was_init` (гвард `CMenuItemsHolder::Init`),
/// `shown` (dedup window stack). Публичные члены C сохранены по именам:
/// `windowed`, `vsync`, `vid_list`, `vid_list_model`, `test_mode_msg_box`,
/// `prev_mode`, `prev_mode_x`, `prev_mode_y`, `prev_fullscreen`,
/// `test_mode_timer`, `test_mode_msg`.
#[derive(Debug, Clone, PartialEq)]
pub struct CMenuVidModes {
    pub name: String,
    pub background: CMenuBackgroundBitmap,
    pub banner: CMenuBannerBitmap,
    pub windowed: CMenuCheckBox,
    pub vsync: CMenuCheckBox,
    pub vid_list: CMenuTable,
    pub vid_list_model: CMenuVidModesModel,
    pub test_mode_msg_box: CMenuYesNoMessageBox,
    /// `prevMode` (engine vid_mode; статический zero-init = 0).
    pub prev_mode: i32,
    /// `prevModeX` (`width`, `#ifdef NEW_ENGINE_INTERFACE`).
    pub prev_mode_x: i32,
    /// `prevModeY` (`height`, `#ifdef NEW_ENGINE_INTERFACE`).
    pub prev_mode_y: i32,
    /// `prevFullscreen` (bool из `GetCvarFloat("fullscreen")`).
    pub prev_fullscreen: bool,
    /// `testModeTimer` (`gpGlobals->time` дедлайн; ctor ставит 0).
    pub test_mode_timer: f32,
    /// `testModeMsg[256]` (строка; Draw клампит длину до 255 символов).
    pub test_mode_msg: String,

    items: Vec<MenuItem>,
    buttons: Vec<CMenuPicButton>,
    was_init: bool,
    shown: bool,
}

impl Default for CMenuVidModes {
    fn default() -> Self {
        Self::new()
    }
}

impl CMenuVidModes {
    /// Ctor: `CMenuVidModes() : CMenuFramework("CMenuVidModes") { testModeTimer = 0; }`.
    /// Остальные скаляры — zero-init статического `uiVidModes` в C:
    /// `prevMode = prevModeX = prevModeY = 0`, `prevFullscreen = false`,
    /// `testModeMsg = ""`; виджеты — их дефолтные ctor.
    pub fn new() -> Self {
        Self {
            name: "CMenuVidModes".to_owned(),
            background: CMenuBackgroundBitmap::default(),
            banner: CMenuBannerBitmap::default(),
            windowed: CMenuCheckBox::new(),
            vsync: CMenuCheckBox::new(),
            vid_list: CMenuTable::new(),
            vid_list_model: CMenuVidModesModel::new(),
            test_mode_msg_box: CMenuYesNoMessageBox::new(),
            prev_mode: 0,
            prev_mode_x: 0,
            prev_mode_y: 0,
            prev_fullscreen: false,
            test_mode_timer: 0.0,
            test_mode_msg: String::new(),
            items: Vec::new(),
            buttons: Vec::new(),
            was_init: false,
            shown: false,
        }
    }

    /// dedup: `CMenuItemsHolder::Init()` (final): `_Init()` — один раз
    /// (`if (!WasInit()) { m_bInit = true; _Init(); }`).
    pub fn init(&mut self, eng: &mut dyn VidModesEngine) {
        if !self.was_init {
            self.was_init = true;
            self._init(eng);
        }
    }

    /// `CMenuVidModes::_Init()` — дословно строки 237-279.
    /// Строки `L("...")` переданы как есть.
    /// Обработчики `windowed.onChanged`/`vidList.onChanged`
    /// (`SET_EVENT_MULTI` в C) — телами в
    /// [`Self::on_windowed_changed`]/[`Self::on_vid_list_changed`];
    /// `AddButton`-действия — [`ButtonAction`].
    fn _init(&mut self, eng: &mut dyn VidModesEngine) {
        self.banner.set_picture(ART_BANNER);

        self.vid_list.set_rect(360, 230, -20, 365);
        self.vid_list.setup_column(0, "GameUI_Resolution", 1.0);
        // C: vidList.SetModel(&vidListModel) — Update() + живой указатель.
        self.vid_list_model.update(eng);
        let rows = self.vid_list_model.get_rows();
        self.vid_list.sync_model_rows(rows);
        // has_model у dedup-таблицы ставится в set_model; выставляем здесь,
        // т.к. моделью владеет меню (см. CMenuTable::set_model).
        self.vid_list.has_model = true;

        self.windowed
            .set_name_and_status("GameUI_Windowed", "GameUI_Windowed");
        self.windowed.set_coord(360, 620);
        // windowed.onChanged: см. on_windowed_changed.

        self.vsync
            .set_name_and_status("GameUI_VSync", "GameUI_VSync");
        self.vsync.set_coord(360, 670);
        // NEW_ENGINE_INTERFACE: vsync.LinkCvar("gl_vsync")
        self.vsync.link_cvar(VSYNC_CVAR, eng);

        // C: testModeMsgBox.SetMessage(testModeMsg) — указатель на буфер
        // меню (на момент Init там пустая строка статического объекта).
        let initial_msg = self.test_mode_msg.clone();
        self.test_mode_msg_box.set_message(&initial_msg);
        self.test_mode_msg_box.on_positive = Some(MsgBoxAction::ApplyChanges);
        self.test_mode_msg_box.on_negative = Some(MsgBoxAction::RevertChanges);
        self.test_mode_msg_box.link();

        self.add_item(MenuItem::Background);
        self.add_item(MenuItem::Banner);
        self.add_button(
            "GameUI_Apply",
            "Apply changes",
            PC_OK,
            ButtonAction::SetConfig,
        );
        self.add_button(
            "GameUI_Cancel",
            "Return back to previous menu",
            PC_CANCEL,
            ButtonAction::Hide,
        );
        self.add_item(MenuItem::Windowed);
        self.add_item(MenuItem::Vsync);
        self.add_item(MenuItem::VidList);
    }

    /// dedup: `CMenuItemsHolder::AddItem`.
    pub fn add_item(&mut self, item: MenuItem) {
        self.items.push(item);
    }

    /// dedup: `CMenuFramework::AddButton(name, status, picId, onReleased)`
    /// (iFlags по умолчанию 0): новый `CMenuPicButton`,
    /// `SetNameAndStatus`, `SetPicture`, `iFlags |= 0`, `onReleased`,
    /// `SetCoord(72, 230 + n*50)`, `AddItem(btn)`. При переполнении
    /// `MAX_FRAMEWORK_PICBUTTONS` в C — `Host_Error` и NULL; здесь `None`.
    pub fn add_button(
        &mut self,
        name: &str,
        status: &str,
        pic_id: i32,
        action: ButtonAction,
    ) -> Option<usize> {
        if self.buttons.len() >= MAX_FRAMEWORK_PICBUTTONS {
            return None;
        }
        let index = self.buttons.len();
        let mut btn = CMenuPicButton::new();
        btn.set_name_and_status(name, status);
        btn.set_picture_id(pic_id);
        btn.on_released = action;
        btn.set_coord(72, 230 + index as i32 * 50);
        self.buttons.push(btn);
        self.add_item(MenuItem::Button(index));
        Some(index)
    }

    pub fn items(&self) -> &[MenuItem] {
        &self.items
    }
    pub fn buttons(&self) -> &[CMenuPicButton] {
        &self.buttons
    }
    pub fn was_init(&self) -> bool {
        self.was_init
    }
    pub fn is_shown(&self) -> bool {
        self.shown
    }

    /// dedup: `CMenuFramework::Show`/`CMenuBaseWindow::Show` — показ
    /// через window stack; здесь только флаг видимости.
    pub fn show(&mut self) {
        self.shown = true;
    }
    /// dedup: `CMenuFramework::Hide` (действие кнопки Cancel в C).
    pub fn hide(&mut self) {
        self.shown = false;
    }

    /// Нажатие pic-кнопки по индексу: выполнить её `onReleased`
    /// (Apply → `SetConfig`, Cancel → `Hide`). Несуществующий индекс —
    /// no-op, не паника.
    pub fn activate_button(&mut self, index: usize, eng: &mut dyn VidModesEngine) {
        let Some(btn) = self.buttons.get(index) else {
            return;
        };
        match btn.on_released {
            ButtonAction::SetConfig => self.set_config(eng),
            ButtonAction::Hide => self.hide(),
        }
    }

    /// Тело `windowed.onChanged` (`SET_EVENT_MULTI`, строки 247-251):
    /// в fullscreen (`!bChecked`) индекс ниже `VID_AUTOMODE_POS`
    /// поднимается до `VID_AUTOMODE_POS`.
    pub fn on_windowed_changed(&mut self) {
        self.enforce_automode_when_fullscreen();
    }

    /// Тело `vidList.onChanged` (`SET_EVENT_MULTI`, строки 253-257) —
    /// та же проверка, что у `windowed.onChanged`.
    pub fn on_vid_list_changed(&mut self) {
        self.enforce_automode_when_fullscreen();
    }

    fn enforce_automode_when_fullscreen(&mut self) {
        if !self.windowed.b_checked && self.vid_list.get_current_index() < VID_AUTOMODE_POS {
            // dedup: C читает живые rows модели; здесь snapshot обновлён
            // в _init/_vid_init (sync_model_rows перед set_current_index
            // в _vid_init; обработчики при смене выделения модель не трогают).
            self.vid_list.set_current_index(VID_AUTOMODE_POS);
        }
    }

    /// `SetMode(int w, int h)` (`#ifdef NEW_ENGINE_INTERFACE`, строки
    /// 111-117): `ClientCmd(TRUE, "vid_setmode %i %i\n")`.
    /// В C перегрузка того же имени; в Rust — `set_mode_wh`.
    pub fn set_mode_wh(&self, w: i32, h: i32, eng: &mut dyn VidModesEngine) {
        let cmd = format!("vid_setmode {w} {h}\n");
        eng.client_cmd(true, &cmd);
    }

    /// `SetMode(int mode)` (строки 120-139): при `UI_IsXashFWGS()` —
    /// `vid_setmode <mode>`, иначе `vid_mode <mode>`; всегда
    /// `ClientCmd(TRUE, ..)`. (Вне NEW_ENGINE_INTERFACE всегда `vid_mode`.)
    pub fn set_mode(&self, mode: i32, eng: &mut dyn VidModesEngine) {
        let cmd = if eng.is_xash_fwgs() {
            format!("vid_setmode {mode}\n")
        } else {
            format!("vid_mode {mode}\n")
        };
        eng.client_cmd(true, &cmd);
    }

    /// `CMenuVidModes::SetConfig()` (строки 146-172) — дословно:
    /// смена режима/фулскрина, всегда `vsync.WriteCvar()`, при
    /// `testMode` — показать msgBox и дедлайн `time + 10.0`.
    pub fn set_config(&mut self, eng: &mut dyn VidModesEngine) {
        let mut test_mode = false;
        if self.prev_mode != self.vid_list.get_current_index() - VID_MODES_POS {
            let mode = self.vid_list.get_current_index() - VID_MODES_POS;
            self.set_mode(mode, eng);

            // have changed resolution, but enable test mode only in fullscreen
            test_mode |= !self.windowed.b_checked;
        }

        if self.prev_fullscreen == self.windowed.b_checked {
            eng.cvar_set_value("fullscreen", bool_to_f32(!self.windowed.b_checked));

            // moved to fullscreen, enable test mode
            test_mode |= !self.windowed.b_checked;
        }

        self.vsync.write_cvar(eng);

        if test_mode {
            self.test_mode_msg_box.show();
            self.test_mode_timer = eng.time() + TEST_MODE_DURATION; // ten seconds should be enough
        }
    }

    /// `CMenuVidModes::ApplyChanges()` (строки 174-182): prev-состояние
    /// из cvar — `vid_mode`, `fullscreen` (bool: float != 0), затем
    /// `width`/`height` (NEW_ENGINE_INTERFACE). Присваивание float→int
    /// в C — усечение к нулю, как `as i32` здесь.
    pub fn apply_changes(&mut self, eng: &mut dyn VidModesEngine) {
        self.prev_mode = eng.get_cvar_float("vid_mode") as i32;
        self.prev_fullscreen = eng.get_cvar_float("fullscreen") != 0.0;
        self.prev_mode_x = eng.get_cvar_float("width") as i32;
        self.prev_mode_y = eng.get_cvar_float("height") as i32;
    }

    /// `CMenuVidModes::RevertChanges()` (строки 184-212) — дословно:
    /// FROM fullscreen TO windowed сначала гасит `fullscreen` в prev,
    /// затем режим (`vid_setmode <prevW> <prevH>` при FWGS, иначе
    /// `SetMode(prevMode)` — с повторной проверкой FWGS внутри),
    /// и только если fullscreen не трогали — пишет его в prev после.
    /// При `prevFullscreen == true` первая проверка короткозамкнута
    /// (`&&` в C): `GetCvarFloat("fullscreen")` не запрашивается.
    pub fn revert_changes(&mut self, eng: &mut dyn VidModesEngine) {
        let mut fullscreen_changed = false;

        // if we switched FROM fullscreen TO windowed, then we must get rid of fullscreen mode
        // so we can easily change the window size, without jerking display mode
        if !self.prev_fullscreen && eng.get_cvar_float("fullscreen") != 0.0 {
            eng.cvar_set_value("fullscreen", bool_to_f32(self.prev_fullscreen));
            fullscreen_changed = true;
        }

        if eng.is_xash_fwgs() {
            let (w, h) = (self.prev_mode_x, self.prev_mode_y);
            self.set_mode_wh(w, h, eng);
        } else {
            let mode = self.prev_mode;
            self.set_mode(mode, eng);
        }

        // otherwise, we better to set window size at first, then switch TO fullscreen
        if !fullscreen_changed {
            let prev = self.prev_fullscreen;
            eng.cvar_set_value("fullscreen", bool_to_f32(prev));
        }
    }

    /// `CMenuVidModes::Draw()` (строки 214-230) — дословно логика
    /// test-mode, затем dedup `CMenuFramework::Draw()` через
    /// [`VidModesEngine::framework_draw`] (по умолчанию no-op):
    /// пока msgBox виден и `timer - time > 0` — сообщение
    /// `Keep this resolution? %i seconds remaining` с `(int)`-усечением;
    /// истёк — `RevertChanges()` + `Hide()`.
    pub fn draw(&mut self, eng: &mut dyn VidModesEngine) {
        if self.test_mode_msg_box.is_visible() {
            let remaining = self.test_mode_timer - eng.time();
            if remaining > 0.0 {
                // snprintf(testModeMsg, sizeof(testModeMsg)-1, L(...), (int)remaining);
                // testModeMsg[sizeof-1] = 0;
                let msg = format!(
                    "Keep this resolution? {} seconds remaining",
                    remaining as i32
                );
                self.set_test_mode_msg(msg);
            } else {
                self.revert_changes(eng);
                self.test_mode_msg_box.hide();
            }
        }
        eng.framework_draw();
    }

    /// Запись в `testModeMsg[256]` с клампом `sizeof-1` из `Draw`
    /// (255 символов; режется по границе символа) + синхронизация
    /// копии в msgBox (dedup алиаса `SetMessage(testModeMsg)` в C).
    fn set_test_mode_msg(&mut self, msg: String) {
        let mut msg = msg;
        let max = TEST_MODE_MSG_SIZE - 1;
        if msg.len() > max {
            let mut cut = max;
            while !msg.is_char_boundary(cut) {
                cut -= 1;
            }
            msg.truncate(cut);
        }
        self.test_mode_msg_box.set_message(&msg);
        self.test_mode_msg = msg;
    }

    /// dedup: `CMenuVidModes::_VidInit()` (строки 281-290) — логика
    /// дословно: пока test-mode msgBox не виден, prev-значения не
    /// перезатираются поверх test-режима — `ApplyChanges()`, индекс
    /// таблицы `prevMode + VID_MODES_POS`, `windowed.bChecked =
    /// !prevFullscreen`. (В C это protected `_VidInit` фреймворка;
    /// здесь публичный `vid_init`-аналог, зовётся интегратором из
    /// `VidInit` держателя.)
    pub fn vid_init(&mut self, eng: &mut dyn VidModesEngine) {
        self._vid_init(eng);
    }

    fn _vid_init(&mut self, eng: &mut dyn VidModesEngine) {
        // don't overwrite prev values
        if !self.test_mode_msg_box.is_visible() {
            self.apply_changes(eng);
            // dedup: C SetCurrentIndex читает живые rows модели;
            // здесь snapshot перед установкой индекса.
            let rows = self.vid_list_model.get_rows();
            self.vid_list.sync_model_rows(rows);
            let idx = self.prev_mode + VID_MODES_POS;
            self.vid_list.set_current_index(idx);
            self.windowed.b_checked = !self.prev_fullscreen;
        }
    }

    /// dedup: нажатие «Yes» test-mode msgBox (`YesNoMessageBox.cpp`:
    /// `if (bAutoHide) Hide(); onPositive();` где onPositive =
    /// `ApplyChanges`). Работает только при видимой коробке
    /// (кнопки скрытой недоступны).
    pub fn test_mode_positive(&mut self, eng: &mut dyn VidModesEngine) {
        if !self.test_mode_msg_box.is_visible() {
            return;
        }
        if self.test_mode_msg_box.b_auto_hide {
            self.test_mode_msg_box.hide();
        }
        match self.test_mode_msg_box.on_positive {
            Some(MsgBoxAction::ApplyChanges) => self.apply_changes(eng),
            Some(MsgBoxAction::RevertChanges) => self.revert_changes(eng),
            None => {}
        }
    }

    /// dedup: нажатие «No» test-mode msgBox (аналогично
    /// `Hide(); onNegative();`, onNegative = `RevertChanges`).
    pub fn test_mode_negative(&mut self, eng: &mut dyn VidModesEngine) {
        if !self.test_mode_msg_box.is_visible() {
            return;
        }
        if self.test_mode_msg_box.b_auto_hide {
            self.test_mode_msg_box.hide();
        }
        match self.test_mode_msg_box.on_negative {
            Some(MsgBoxAction::ApplyChanges) => self.apply_changes(eng),
            Some(MsgBoxAction::RevertChanges) => self.revert_changes(eng),
            None => {}
        }
    }
}

/// `static CMenuVidModes uiVidModes;` (`VideoModes.cpp:86`) — глобальный
/// экземпляр меню. В Rust — `OnceLock<Mutex<..>>` (zero deps, std).
pub fn ui_vid_modes() -> &'static std::sync::Mutex<CMenuVidModes> {
    static UI_VID_MODES: std::sync::OnceLock<std::sync::Mutex<CMenuVidModes>> =
        std::sync::OnceLock::new();
    UI_VID_MODES.get_or_init(|| std::sync::Mutex::new(CMenuVidModes::new()))
}

/*
=================
UI_VidModes_Precache
=================
*/
/// `UI_VidModes_Precache`: `EngFuncs::PIC_Load( ART_BANNER );`
pub fn ui_vid_modes_precache(eng: &mut dyn VidModesEngine) {
    eng.pic_load(ART_BANNER);
}

/*
=================
UI_VidModes_Menu
=================
*/
/// `UI_VidModes_Menu`: `uiVidModes.Show();` — здесь для переданного
/// экземпляра (глобальный `ui_vid_modes()` — та же семантика через lock).
pub fn ui_vid_modes_menu(menu: &mut CMenuVidModes) {
    menu.show();
}

/// dedup: `CMenuEntry` + `ADD_MENU(menu_vidmodes, UI_VidModes_Precache,
/// UI_VidModes_Menu)` (`BaseMenu.h`) — регистрация команды меню;
/// сам список `CMenuEntry` принадлежит общему крейту меню.
pub struct MenuEntry {
    pub cmd: &'static str,
    pub precache: fn(&mut dyn VidModesEngine),
    pub show: fn(&mut CMenuVidModes),
}

/// `ADD_MENU( menu_vidmodes, UI_VidModes_Precache, UI_VidModes_Menu );`
pub const MENU_VIDMODES: MenuEntry = MenuEntry {
    cmd: "menu_vidmodes",
    precache: ui_vid_modes_precache,
    show: ui_vid_modes_menu,
};

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// Записывающий движок: cvar-сторадж, список режимов, fwgs/time
    /// настраиваемы, каждый вызов — строкой в `calls` по порядку.
    #[derive(Debug)]
    struct MockEngine {
        calls: Vec<String>,
        modes: Vec<Option<String>>,
        cvars: HashMap<String, f32>,
        fwgs: bool,
        time: f32,
    }

    impl MockEngine {
        fn new(modes: &[&str], cvars: &[(&str, f32)], fwgs: bool, time: f32) -> Self {
            Self {
                calls: Vec::new(),
                modes: modes.iter().map(|s| Some(s.to_string())).collect(),
                cvars: cvars.iter().map(|(k, v)| (k.to_string(), *v)).collect(),
                fwgs,
                time,
            }
        }
        fn joined(&self) -> String {
            self.calls.join("|")
        }
        fn clear(&mut self) {
            self.calls.clear();
        }
    }

    impl VidModesEngine for MockEngine {
        fn get_mode_string(&mut self, mode: i32) -> Option<String> {
            self.calls.push(format!("mode_string:{mode}"));
            usize::try_from(mode)
                .ok()
                .and_then(|i| self.modes.get(i))
                .cloned()
                .flatten()
        }
        fn client_cmd(&mut self, immediate: bool, cmd: &str) {
            self.calls.push(format!("client_cmd:{immediate}:{cmd:?}"));
        }
        fn cvar_set_value(&mut self, name: &str, value: f32) {
            self.calls.push(format!("cvar_set:{name}={value}"));
            self.cvars.insert(name.to_owned(), value);
        }
        fn get_cvar_float(&mut self, name: &str) -> f32 {
            self.calls.push(format!("get_cvar:{name}"));
            self.cvars.get(name).copied().unwrap_or(0.0)
        }
        fn is_xash_fwgs(&self) -> bool {
            self.fwgs
        }
        fn time(&self) -> f32 {
            self.time
        }
        fn pic_load(&mut self, path: &str) {
            self.calls.push(format!("pic_load:{path}"));
        }
        fn framework_draw(&mut self) {
            self.calls.push("framework_draw".to_owned());
        }
    }

    /// Меню после Init (calls очищены): режимы по умолчанию — 3 шт.
    /// (rows = 2 + 3 = 5), gl_vsync = 1 (vsync linked+checked), время 100.
    fn initialized(fwgs: bool) -> (CMenuVidModes, MockEngine) {
        let mut eng = MockEngine::new(
            &["800x600", "1024x768", "1280x1024"],
            &[("gl_vsync", 1.0)],
            fwgs,
            100.0,
        );
        let mut menu = CMenuVidModes::new();
        menu.init(&mut eng);
        eng.clear();
        (menu, eng)
    }

    #[test]
    fn constants_match_cpp() {
        assert_eq!(ART_BANNER, "gfx/shell/head_vidmodes");
        assert_eq!(VID_NOMODE, -2);
        assert_eq!(VID_AUTOMODE, -1);
        assert_eq!(VID_NOMODE_POS, 0);
        assert_eq!(VID_AUTOMODE_POS, 1);
        assert_eq!(VID_MODES_POS, 2);
        assert_eq!(PC_OK, 22);
        assert_eq!(PC_CANCEL, 14);
        assert_eq!(MAX_MODES, 64);
        assert_eq!(VSYNC_CVAR, "gl_vsync");
    }

    #[test]
    fn model_update_with_no_engine_modes_rows_two() {
        let mut eng = MockEngine::new(&[], &[], false, 0.0);
        let mut model = CMenuVidModesModel::new();
        // До Update: rows=0, ячейки None (zero-init статики в C).
        assert_eq!(model.get_rows(), 0);
        assert_eq!(model.get_cell_text(0, 0), None);

        model.update(&mut eng);
        assert_eq!(model.get_columns(), 1);
        assert_eq!(model.get_rows(), 2);
        assert_eq!(model.get_cell_text(0, 0), Some("<Current window size>"));
        assert_eq!(model.get_cell_text(1, 0), Some("<Desktop size>"));
        // column игнорируется; вне диапазона — None (в C UB).
        assert_eq!(model.get_cell_text(0, 999), Some("<Current window size>"));
        assert_eq!(model.get_cell_text(1, -7), Some("<Desktop size>"));
        assert_eq!(model.get_cell_text(2, 0), None);
        assert_eq!(model.get_cell_text(-1, 0), None);
        assert_eq!(model.get_cell_text(64, 0), None);
        // Первый же GetModeString(0) вернул NULL — break на i=2.
        assert_eq!(eng.calls, vec!["mode_string:0".to_owned()]);
    }

    #[test]
    fn model_update_stops_at_first_null() {
        // Режимы: index0, index1 есть, index2 — None (дыра): дальше
        // движок не опрашивается, "X" в список не попадает.
        let mut eng2 = MockEngine::new(&["800x600", "1024x768"], &[], false, 0.0);
        eng2.modes = vec![
            Some("800x600".into()),
            Some("1024x768".into()),
            None,
            Some("X".into()),
        ];
        let mut model = CMenuVidModesModel::new();
        model.update(&mut eng2);
        assert_eq!(model.get_rows(), 4); // i=4: слоты 0,1,2,3
        assert_eq!(model.get_cell_text(2, 0), Some("800x600"));
        assert_eq!(model.get_cell_text(3, 0), Some("1024x768"));
        assert_eq!(model.get_cell_text(4, 0), None);
        assert_eq!(
            eng2.calls,
            vec![
                "mode_string:0".to_owned(),
                "mode_string:1".to_owned(),
                "mode_string:2".to_owned()
            ]
        );
    }

    #[test]
    fn model_update_caps_at_60_engine_modes_rows_62() {
        let owned: Vec<String> = (0..100).map(|i| format!("mode{i}")).collect();
        let refs: Vec<&str> = owned.iter().map(|s| s.as_str()).collect();
        let mut eng = MockEngine::new(&refs, &[], false, 0.0);
        let mut model = CMenuVidModesModel::new();
        model.update(&mut eng);
        // Цикл: i < 64-2=62 — движок опрошен по 0..59, rows=62.
        assert_eq!(model.get_rows(), 62);
        assert_eq!(model.get_cell_text(61, 0), Some("mode59"));
        assert_eq!(model.get_cell_text(2, 0), Some("mode0"));
        assert_eq!(eng.calls.len(), 60);
        assert_eq!(eng.calls[0], "mode_string:0");
        assert_eq!(eng.calls[59], "mode_string:59");
    }

    #[test]
    fn model_update_retains_stale_slots_beyond_rows_like_c_array() {
        let mut eng = MockEngine::new(&["a", "b"], &[], false, 0.0);
        let mut model = CMenuVidModesModel::new();
        model.update(&mut eng);
        assert_eq!(model.get_rows(), 4);
        // Второй Update с меньшим списком: слоты за rows не зачищаются.
        let mut eng2 = MockEngine::new(&["x"], &[], false, 0.0);
        model.update(&mut eng2);
        assert_eq!(model.get_rows(), 3);
        assert_eq!(model.get_cell_text(2, 0), Some("x"));
        assert_eq!(model.get_cell_text(3, 0), Some("b")); // stale, как указатель в C
    }

    #[test]
    fn ctor_defaults() {
        let menu = CMenuVidModes::new();
        assert_eq!(menu.name, "CMenuVidModes");
        assert_eq!(menu.test_mode_timer, 0.0);
        assert_eq!(menu.prev_mode, 0);
        assert_eq!(menu.prev_mode_x, 0);
        assert_eq!(menu.prev_mode_y, 0);
        assert!(!menu.prev_fullscreen);
        assert_eq!(menu.test_mode_msg, "");
        assert!(!menu.windowed.b_checked);
        assert_eq!(menu.windowed.base.size, Size::new(32, 32));
        assert!(!menu.was_init());
        assert!(!menu.is_shown());
        assert!(menu.buttons().is_empty());
        assert!(menu.items().is_empty());
        assert_eq!(menu.banner.picture, "");
        assert!(!menu.test_mode_msg_box.is_visible());
        assert_eq!(CMenuVidModes::default().name, "CMenuVidModes");
    }

    #[test]
    fn init_layout_matches_cpp() {
        let (menu, _eng) = initialized(false);
        assert!(menu.was_init());
        assert_eq!(menu.banner.picture, ART_BANNER);

        // vidList: rect (360,230,-20,365), колонка 0 "GameUI_Resolution" 1.0
        assert_eq!(menu.vid_list.base.pos, Point::new(360, 230));
        assert_eq!(menu.vid_list.base.size, Size::new(-20, 365));
        assert_eq!(menu.vid_list.columns().len(), 1);
        assert_eq!(menu.vid_list.columns()[0].header_text, "GameUI_Resolution");
        assert_eq!(menu.vid_list.columns()[0].width, 1.0);
        assert!(!menu.vid_list.columns()[0].fixed);
        assert_eq!(menu.vid_list.model_rows(), 5); // SetModel -> Update: 2 + 3 режима
        assert!(menu.vid_list.has_model());
        assert_eq!(menu.vid_list_model.get_rows(), 5);

        // windowed
        assert_eq!(menu.windowed.base.name, "GameUI_Windowed");
        assert_eq!(menu.windowed.base.status_text, "GameUI_Windowed");
        assert_eq!(menu.windowed.base.pos, Point::new(360, 620));
        assert_eq!(menu.windowed.cvar_name(), None); // windowed НЕ линкован в C

        // vsync: линк gl_vsync -> bChecked из cvar=1.0
        assert_eq!(menu.vsync.base.name, "GameUI_VSync");
        assert_eq!(menu.vsync.base.pos, Point::new(360, 670));
        assert_eq!(menu.vsync.cvar_name(), Some("gl_vsync"));
        assert!(menu.vsync.b_checked);
        assert_eq!(menu.vsync.cvar_value(), 1.0);

        // testModeMsgBox
        assert_eq!(menu.test_mode_msg_box.message, "");
        assert_eq!(
            menu.test_mode_msg_box.on_positive,
            Some(MsgBoxAction::ApplyChanges)
        );
        assert_eq!(
            menu.test_mode_msg_box.on_negative,
            Some(MsgBoxAction::RevertChanges)
        );
        assert!(menu.test_mode_msg_box.linked);
        assert!(menu.test_mode_msg_box.b_auto_hide);

        // Кнопки Apply/Cancel: PC_OK/PC_CANCEL, iFlags=0, coord AddButton.
        assert_eq!(menu.buttons().len(), 2);
        assert_eq!(menu.buttons()[0].base.name, "GameUI_Apply");
        assert_eq!(menu.buttons()[0].base.status_text, "Apply changes");
        assert_eq!(menu.buttons()[0].pic_id, PC_OK);
        assert_eq!(menu.buttons()[0].on_released, ButtonAction::SetConfig);
        assert_eq!(menu.buttons()[0].flags, 0);
        assert_eq!(menu.buttons()[0].base.pos, Point::new(72, 230));
        assert_eq!(menu.buttons()[1].base.name, "GameUI_Cancel");
        assert_eq!(
            menu.buttons()[1].base.status_text,
            "Return back to previous menu"
        );
        assert_eq!(menu.buttons()[1].pic_id, PC_CANCEL);
        assert_eq!(menu.buttons()[1].on_released, ButtonAction::Hide);
        assert_eq!(menu.buttons()[1].base.pos, Point::new(72, 280));

        // Порядок items: background, banner, Apply, Cancel, windowed, vsync, vidList.
        assert_eq!(
            menu.items(),
            &[
                MenuItem::Background,
                MenuItem::Banner,
                MenuItem::Button(0),
                MenuItem::Button(1),
                MenuItem::Windowed,
                MenuItem::Vsync,
                MenuItem::VidList,
            ]
        );
    }

    #[test]
    fn init_is_idempotent() {
        let (mut menu, mut eng) = initialized(false);
        menu.init(&mut eng);
        menu.init(&mut eng);
        assert_eq!(menu.buttons().len(), 2);
        assert_eq!(menu.items().len(), 7);
        // Повторный init модель не переопрашивает.
        assert!(eng.calls.is_empty(), "calls: {}", eng.joined());
    }

    #[test]
    fn set_mode_fwgs_vs_legacy_and_wh() {
        let menu = CMenuVidModes::new();
        let mut fwgs = MockEngine::new(&[], &[], true, 0.0);
        menu.set_mode(3, &mut fwgs);
        menu.set_mode_wh(1920, 1080, &mut fwgs);
        assert_eq!(
            fwgs.joined(),
            "client_cmd:true:\"vid_setmode 3\\n\"|client_cmd:true:\"vid_setmode 1920 1080\\n\""
        );

        let mut legacy = MockEngine::new(&[], &[], false, 0.0);
        menu.set_mode(-1, &mut legacy);
        menu.set_mode_wh(800, 600, &mut legacy);
        // set_mode_wh команду не выбирает — всегда vid_setmode w h.
        assert_eq!(
            legacy.joined(),
            "client_cmd:true:\"vid_mode -1\\n\"|client_cmd:true:\"vid_setmode 800 600\\n\""
        );
    }

    #[test]
    fn set_config_no_changes_only_writes_vsync() {
        let (mut menu, mut eng) = initialized(false);
        menu.prev_mode = 1; // индекс 3 (1024x768)
        menu.prev_fullscreen = false;
        menu.windowed.b_checked = true; // prev(false) != checked(true) -> fullscreen-ветки нет
        menu.vid_list.set_current_index(3);
        menu.set_config(&mut eng);
        assert_eq!(eng.joined(), "cvar_set:gl_vsync=1");
        assert!(!menu.test_mode_msg_box.is_visible());
    }

    #[test]
    fn set_config_mode_change_windowed_no_testmode() {
        let (mut menu, mut eng) = initialized(false);
        menu.prev_mode = 0;
        menu.prev_fullscreen = false;
        menu.windowed.b_checked = true;
        menu.vid_list.set_current_index(4); // engine mode 2 != prev 0
        menu.set_config(&mut eng);
        assert_eq!(
            eng.joined(),
            "client_cmd:true:\"vid_mode 2\\n\"|cvar_set:gl_vsync=1"
        );
        assert!(!menu.test_mode_msg_box.is_visible());
    }

    #[test]
    fn set_config_mode_change_and_fullscreen_on_shows_testmode() {
        let (mut menu, mut eng) = initialized(false);
        menu.prev_mode = 0;
        menu.prev_fullscreen = false; // == windowed(false) -> fullscreen ветка
        menu.windowed.b_checked = false;
        menu.vid_list.set_current_index(3); // engine mode 1
        menu.set_config(&mut eng);
        assert_eq!(
            eng.joined(),
            "client_cmd:true:\"vid_mode 1\\n\"|cvar_set:fullscreen=1|cvar_set:gl_vsync=1"
        );
        assert!(menu.test_mode_msg_box.is_visible());
        assert_eq!(menu.test_mode_timer, 110.0); // time(100) + 10.0
    }

    #[test]
    fn set_config_only_fullscreen_off_no_testmode() {
        let (mut menu, mut eng) = initialized(false);
        menu.prev_mode = 1;
        menu.prev_fullscreen = true; // == windowed(true) -> ветка есть, testMode |= !true = false
        menu.windowed.b_checked = true;
        menu.vid_list.set_current_index(3); // mode тот же
        menu.set_config(&mut eng);
        assert_eq!(eng.joined(), "cvar_set:fullscreen=0|cvar_set:gl_vsync=1");
        assert!(!menu.test_mode_msg_box.is_visible());
    }

    #[test]
    fn set_config_only_fullscreen_on_shows_testmode() {
        let (mut menu, mut eng) = initialized(false);
        menu.prev_mode = 1;
        menu.prev_fullscreen = false; // == windowed(false)
        menu.windowed.b_checked = false;
        menu.vid_list.set_current_index(3); // mode тот же
        menu.set_config(&mut eng);
        assert_eq!(eng.joined(), "cvar_set:fullscreen=1|cvar_set:gl_vsync=1");
        assert!(menu.test_mode_msg_box.is_visible());
        assert_eq!(menu.test_mode_timer, 110.0);
    }

    #[test]
    fn set_config_mode_change_fullscreen_already_on() {
        // prevFullscreen=true, windowed=false: условие равенства ложно —
        // fullscreen НЕ переписывается, но testMode от смены режима взводится.
        let (mut menu, mut eng) = initialized(true);
        menu.prev_mode = 0;
        menu.prev_fullscreen = true;
        menu.windowed.b_checked = false;
        menu.vid_list.set_current_index(4); // engine mode 2
        menu.set_config(&mut eng);
        assert_eq!(
            eng.joined(),
            "client_cmd:true:\"vid_setmode 2\\n\"|cvar_set:gl_vsync=1"
        );
        assert!(menu.test_mode_msg_box.is_visible());
    }

    #[test]
    fn apply_changes_reads_cvars_in_c_order_with_truncation() {
        let (mut menu, mut eng) = initialized(false);
        eng.cvars.insert("vid_mode".into(), -1.7);
        eng.cvars.insert("fullscreen".into(), 0.25);
        eng.cvars.insert("width".into(), 1920.9);
        eng.cvars.insert("height".into(), 1080.0);
        menu.apply_changes(&mut eng);
        assert_eq!(menu.prev_mode, -1); // (int)-1.7 trunc к нулю
        assert!(menu.prev_fullscreen); // float != 0 -> true
        assert_eq!(menu.prev_mode_x, 1920);
        assert_eq!(menu.prev_mode_y, 1080);
        assert_eq!(
            eng.joined(),
            "get_cvar:vid_mode|get_cvar:fullscreen|get_cvar:width|get_cvar:height"
        );
    }

    #[test]
    fn revert_from_fullscreen_fwgs_gasit_fullscreen_first_no_second_write() {
        let (mut menu, mut eng) = initialized(true);
        menu.prev_fullscreen = false; // были windowed
        menu.prev_mode_x = 1920;
        menu.prev_mode_y = 1080;
        eng.cvars.insert("fullscreen".into(), 1.0); // сейчас fullscreen
        menu.revert_changes(&mut eng);
        assert_eq!(
            eng.joined(),
            "get_cvar:fullscreen|cvar_set:fullscreen=0|client_cmd:true:\"vid_setmode 1920 1080\\n\""
        );
    }

    #[test]
    fn revert_legacy_writes_fullscreen_after_mode() {
        let (mut menu, mut eng) = initialized(false);
        menu.prev_fullscreen = true;
        menu.prev_mode = 3;
        eng.cvars.insert("fullscreen".into(), 1.0);
        menu.revert_changes(&mut eng);
        // prevFullscreen=true: && short-circuit — GetCvarFloat("fullscreen") не зовётся.
        assert_eq!(
            eng.joined(),
            "client_cmd:true:\"vid_mode 3\\n\"|cvar_set:fullscreen=1"
        );
    }

    #[test]
    fn revert_no_fullscreen_change_still_writes_fullscreen_last() {
        // prev windowed, сейчас уже windowed (0.0): первой записи нет,
        // режим, затем (избыточная в C) запись fullscreen=prev в конце.
        let (mut menu, mut eng) = initialized(true);
        menu.prev_fullscreen = false;
        menu.prev_mode_x = 800;
        menu.prev_mode_y = 600;
        eng.cvars.insert("fullscreen".into(), 0.0);
        menu.revert_changes(&mut eng);
        assert_eq!(
            eng.joined(),
            "get_cvar:fullscreen|client_cmd:true:\"vid_setmode 800 600\\n\"|cvar_set:fullscreen=0"
        );
    }

    #[test]
    fn draw_countdown_message_then_framework_draw() {
        let (mut menu, mut eng) = initialized(false);
        menu.test_mode_msg_box.show();
        menu.test_mode_timer = 119.5; // time=100 -> осталось 19.5 -> (int)19
        menu.draw(&mut eng);
        assert_eq!(
            menu.test_mode_msg,
            "Keep this resolution? 19 seconds remaining"
        );
        // dedup алиас SetMessage(testModeMsg): копия msgBox синхронизирована.
        assert_eq!(
            menu.test_mode_msg_box.message,
            "Keep this resolution? 19 seconds remaining"
        );
        assert_eq!(eng.joined(), "framework_draw");
        assert!(menu.test_mode_msg_box.is_visible());

        // Остаток в (0,1): сообщение «0 seconds remaining», отката ещё нет.
        eng.clear();
        menu.test_mode_timer = 100.5;
        menu.draw(&mut eng);
        assert_eq!(
            menu.test_mode_msg,
            "Keep this resolution? 0 seconds remaining"
        );
        assert_eq!(eng.joined(), "framework_draw");
    }

    #[test]
    fn draw_timeout_reverts_and_hides_before_framework_draw() {
        let (mut menu, mut eng) = initialized(false);
        menu.prev_mode = 2;
        menu.prev_fullscreen = true;
        eng.cvars.insert("fullscreen".into(), 1.0);
        menu.test_mode_msg_box.show();
        menu.test_mode_timer = 100.0; // timer-time == 0 -> не > 0
        menu.draw(&mut eng);
        assert!(!menu.test_mode_msg_box.is_visible());
        assert_eq!(
            eng.joined(),
            "client_cmd:true:\"vid_mode 2\\n\"|cvar_set:fullscreen=1|framework_draw"
        );
    }

    #[test]
    fn draw_without_msgbox_only_framework() {
        let (mut menu, mut eng) = initialized(false);
        menu.test_mode_timer = -1000.0; // давно истёк, но коробка скрыта
        menu.draw(&mut eng);
        assert_eq!(eng.joined(), "framework_draw");
        assert_eq!(menu.test_mode_msg, "");
    }

    #[test]
    fn vid_init_applies_prev_state_when_msgbox_hidden() {
        let (mut menu, mut eng) = initialized(false);
        eng.cvars.insert("vid_mode".into(), -1.0); // AUTOMODE -> index 1
        eng.cvars.insert("fullscreen".into(), 0.0);
        eng.cvars.insert("width".into(), 1600.0);
        eng.cvars.insert("height".into(), 900.0);
        menu.vid_list.set_current_index(4);
        menu.windowed.b_checked = true;
        menu.vid_init(&mut eng);
        assert_eq!(menu.prev_mode, -1);
        assert_eq!(menu.vid_list.get_current_index(), VID_AUTOMODE_POS);
        assert!(menu.windowed.b_checked); // !prevFullscreen(!false)=true
        assert_eq!(
            eng.joined(),
            "get_cvar:vid_mode|get_cvar:fullscreen|get_cvar:width|get_cvar:height"
        );
    }

    #[test]
    fn vid_init_bound_quirk_index_can_equal_rows() {
        // Table::SetCurrentIndex: bound(0, idx, rows) — max=rows, не rows-1.
        let (mut menu, mut eng) = initialized(false); // rows=5
        eng.cvars.insert("vid_mode".into(), 100.0);
        eng.cvars.insert("fullscreen".into(), 1.0);
        menu.vid_init(&mut eng);
        assert_eq!(menu.prev_mode, 100);
        assert_eq!(menu.vid_list.get_current_index(), 5); // == rows (quirk C++)
        assert!(!menu.windowed.b_checked); // !prevFullscreen(true)=false
    }

    #[test]
    fn vid_init_keeps_everything_when_msgbox_visible() {
        let (mut menu, mut eng) = initialized(false);
        menu.prev_mode = 7;
        menu.prev_fullscreen = true;
        menu.vid_list.set_current_index(4);
        menu.windowed.b_checked = true;
        menu.test_mode_msg_box.show();
        menu.vid_init(&mut eng);
        assert_eq!(menu.prev_mode, 7);
        assert!(menu.prev_fullscreen);
        assert_eq!(menu.vid_list.get_current_index(), 4);
        assert!(menu.windowed.b_checked);
        assert!(eng.calls.is_empty(), "calls: {}", eng.joined());
    }

    #[test]
    fn on_changed_handlers_raise_to_automode_only_in_fullscreen() {
        let (mut menu, _eng) = initialized(false);
        // windowed=false (fullscreen), index 0 (NOMODE) -> 1 (AUTOMODE)
        menu.windowed.b_checked = false;
        menu.vid_list.set_current_index(0);
        menu.on_windowed_changed();
        assert_eq!(menu.vid_list.get_current_index(), VID_AUTOMODE_POS);

        // index уже >= 1 — без изменений (vidList.onChanged)
        menu.vid_list.set_current_index(3);
        menu.on_vid_list_changed();
        assert_eq!(menu.vid_list.get_current_index(), 3);

        // windowed=true — обработчик не вмешивается даже на индексе 0
        menu.windowed.b_checked = true;
        menu.vid_list.set_current_index(0);
        menu.on_windowed_changed();
        menu.on_vid_list_changed();
        assert_eq!(menu.vid_list.get_current_index(), 0);
    }

    #[test]
    fn checkbox_link_toggle_write_cvar_semantics() {
        let mut cb = CMenuCheckBox::new();
        let mut eng = MockEngine::new(&[], &[("gl_vsync", 0.0)], false, 0.0);
        cb.link_cvar("gl_vsync", &mut eng);
        assert!(!cb.b_checked);
        assert_eq!(cb.cvar_value(), 0.0);
        assert_eq!(cb.original_value(), 0.0);
        // LinkCvar в C: GetCvarFloat (UpdateCvar) + GetCvarFloat (UpdateEditable).
        assert_eq!(eng.joined(), "get_cvar:gl_vsync|get_cvar:gl_vsync");

        eng.clear();
        cb.toggle(&mut eng); // bChecked=true, SetCvarValue(1), НЕ пишет (не immediate)
        assert!(cb.b_checked);
        assert_eq!(cb.cvar_value(), 1.0);
        assert!(eng.calls.is_empty());

        cb.write_cvar(&mut eng); // то, что зовёт SetConfig у vsync
        assert_eq!(eng.joined(), "cvar_set:gl_vsync=1");

        eng.clear();
        eng.cvars.insert("gl_vsync".into(), 0.0);
        cb.update_editable(&mut eng);
        assert!(!cb.b_checked);
    }

    #[test]
    fn table_setup_column_guard_and_set_model_updates() {
        let mut table = CMenuTable::new();
        table.setup_column(16, "nope", 1.0); // вне [0,16) — игнор как в Table.h
        table.setup_column(-1, "nope", 1.0);
        assert!(table.columns().is_empty());
        table.setup_column(0, "GameUI_Resolution", 1.0);
        assert_eq!(table.columns()[0].header_text, "GameUI_Resolution");

        let mut model = CMenuVidModesModel::new();
        let mut eng = MockEngine::new(&["800x600"], &[], false, 0.0);
        table.set_model(&mut model, &mut eng);
        assert_eq!(model.get_rows(), 3);
        assert_eq!(table.model_rows(), 3);
        assert!(table.has_model());

        // bound: верхний кламп — rows (quirk), нижний — 0.
        table.set_current_index(999);
        assert_eq!(table.get_current_index(), 3);
        table.set_current_index(-5);
        assert_eq!(table.get_current_index(), 0);
    }

    #[test]
    fn msgbox_positive_negative_hide_then_apply_or_revert() {
        let (mut menu, mut eng) = initialized(false);
        eng.cvars.insert("vid_mode".into(), 5.0);
        eng.cvars.insert("fullscreen".into(), 1.0);
        eng.cvars.insert("width".into(), 1920.0);
        eng.cvars.insert("height".into(), 1080.0);
        menu.test_mode_msg_box.show();
        menu.test_mode_positive(&mut eng);
        assert!(!menu.test_mode_msg_box.is_visible());
        assert_eq!(menu.prev_mode, 5);
        assert_eq!(
            eng.joined(),
            "get_cvar:vid_mode|get_cvar:fullscreen|get_cvar:width|get_cvar:height"
        );

        // Скрытая коробка: кнопки недоступны — no-op.
        eng.clear();
        menu.test_mode_positive(&mut eng);
        menu.test_mode_negative(&mut eng);
        assert!(eng.calls.is_empty());

        // Negative -> RevertChanges (legacy здесь: fwgs=false).
        menu.prev_fullscreen = true;
        menu.prev_mode = 5;
        eng.cvars.insert("fullscreen".into(), 1.0);
        menu.test_mode_msg_box.show();
        menu.test_mode_negative(&mut eng);
        assert!(!menu.test_mode_msg_box.is_visible());
        assert_eq!(
            eng.joined(),
            "client_cmd:true:\"vid_mode 5\\n\"|cvar_set:fullscreen=1"
        );
    }

    #[test]
    fn activate_buttons_apply_and_cancel() {
        let (mut menu, mut eng) = initialized(false);
        menu.show();
        menu.prev_mode = 0;
        menu.prev_fullscreen = false;
        menu.windowed.b_checked = true;
        menu.vid_list.set_current_index(3); // mode 1 != prev -> SetConfig
        menu.activate_button(0, &mut eng);
        assert_eq!(
            eng.joined(),
            "client_cmd:true:\"vid_mode 1\\n\"|cvar_set:gl_vsync=1"
        );
        assert!(menu.is_shown());

        eng.clear();
        menu.activate_button(1, &mut eng); // Cancel -> Hide
        assert!(!menu.is_shown());
        assert!(eng.calls.is_empty());

        // Несуществующий индекс — no-op.
        menu.activate_button(usize::MAX, &mut eng);
        assert!(eng.calls.is_empty());
    }

    #[test]
    fn precache_and_menu_entry() {
        let mut eng = MockEngine::new(&[], &[], false, 0.0);
        ui_vid_modes_precache(&mut eng);
        assert_eq!(eng.joined(), format!("pic_load:{ART_BANNER}"));

        assert_eq!(MENU_VIDMODES.cmd, "menu_vidmodes");
        let mut menu = CMenuVidModes::new();
        (MENU_VIDMODES.show)(&mut menu);
        assert!(menu.is_shown());
        ui_vid_modes_menu(&mut menu);
        assert!(menu.is_shown());
    }

    #[test]
    fn global_instance_is_same() {
        let a = ui_vid_modes();
        let b = ui_vid_modes();
        assert!(std::ptr::eq(a, b));
    }
}
