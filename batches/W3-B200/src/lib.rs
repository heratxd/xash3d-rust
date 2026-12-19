//! Порт `mainui/menus/TouchOptions.cpp` (CMenuTouchOptions — меню Touch Options)
//! в Rust.
//!
//! Standalone: package `w3_b200`, edition 2021, ноль зависимостей.
//! Собственная логика файла (модель профилей/пресетов, Apply/Save/Delete/Reset,
//! состав и порядок `_Init`, координаты `_VidInit`) перенесена дословно;
//! движок (`EngFuncs`), фреймворк и контролы (`Slider`, `CheckBox`, `Table`,
//! `SpinControl`, `Field`, `PicButton`, `YesNoMessageBox`, `StringArrayModel`) —
//! локальные `dedup`-типы и трейт ниже (помечены `dedup`).

// --- Константы и dedup-типы зависимостей ---

/// `ART_BANNER` (`#define` в TouchOptions.cpp:32).
pub const ART_BANNER: &str = "gfx/shell/head_touch_options";

/// dedup: `BaseMenu.h` `#define UI_MAXGAMES 1024` — слотов для savegame/demos,
/// здесь размер массива `profileDesc[UI_MAXGAMES][95]`.
pub const UI_MAXGAMES: usize = 1024;

/// dedup: `Utils.h` `#define CS_SIZE 64` — размер одного config string
/// (`Q_strncpy(..., CS_SIZE)` для заголовков Presets:/Profiles:/default).
pub const CS_SIZE: usize = 64;

/// Ширина строки `profileDesc[][95]` из ctor `CProfiliesListModel`
/// (`CStringArrayModel((const char*)profileDesc, 95, 0)`: offset=95, count=0).
pub const PROFILE_DESC_SIZE: usize = 95;

/// dedup: `Field.h` `#define UI_MAX_FIELD_LINE 256` (`szBuffer[256]`).
pub const UI_MAX_FIELD_LINE: usize = 256;

/// dedup: `Primitive.h` `QMF_GRAYED = BIT(1)` — `CMenuBaseItem::SetGrayed`.
pub const QMF_GRAYED: i32 = 1 << 1;

// dedup: `BtnsBMPTable.h` `EDefaultBtns` — только id кнопок этого меню,
// значения enum порядковые с 0 (PC_DONE=19, PC_OK=22, PC_DELETE=27, PC_ACTIVATE=63).
pub const PC_DONE: i32 = 19;
pub const PC_OK: i32 = 22;
pub const PC_DELETE: i32 = 27;
pub const PC_ACTIVATE: i32 = 63;

/// dedup: `Utils.cpp` `COM_FileBase(in, out)` — "Extracts the base name of a
/// file (no path, no extension, assumes '/' as path separator)".
/// Логика байт-в-байт как в C (скан назад до '.'/разделителя, затем до
/// '/'/'\\'); пустая строка и вырожденный ".ext" (в C — UB) дают "".
pub fn com_file_base(input: &str) -> String {
    let bytes = input.as_bytes();
    let len = bytes.len();
    if len == 0 {
        return String::new();
    }
    let mut end = len as i32 - 1;
    while end > 0 && bytes[end as usize] != b'.' && bytes[end as usize] != b'/' && bytes[end as usize] != b'\\' {
        end -= 1;
    }
    if bytes[end as usize] != b'.' {
        end = len as i32 - 1;
    } else {
        end -= 1;
    }
    let mut start = len as i32 - 1;
    while start >= 0 && bytes[start as usize] != b'/' && bytes[start as usize] != b'\\' {
        start -= 1;
    }
    if start < 0 {
        start = 0;
    } else {
        start += 1;
    }
    if end < start {
        return String::new();
    }
    String::from_utf8_lossy(&bytes[start as usize..=end as usize]).into_owned()
}

/// dedup: `Utils.h` `Q_strncpy(dst, src, size)` — копирует не более `size-1`
/// символов (+NUL). Здесь — усечение строки до `size-1` символов.
fn q_strncpy(src: &str, size: usize) -> String {
    if size == 0 {
        return String::new();
    }
    src.chars().take(size - 1).collect()
}

/// Усечение до `max` символов (модель `snprintf(buf, N, ...)` / буферов char[N]
/// в C: в `profileDesc[95]` — 94, в `char[256]`/`char[512]` — 255/511).
fn truncate_chars(src: &str, max: usize) -> String {
    src.chars().take(max).collect()
}

/// dedup: картинка pic-кнопки — две перегрузки `SetPicture` в C:
/// по id из `EDefaultBtns` или по пути файла.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ButtonPic {
    Default(i32),
    Path(String),
}

impl ButtonPic {
    pub fn default_btn(id: i32) -> Self {
        ButtonPic::Default(id)
    }
    pub fn path(p: &str) -> Self {
        ButtonPic::Path(p.to_owned())
    }
}

/// dedup: реакция pic-кнопки (`CEventCallback onReleased` в C) — имя целевого
/// метода `CMenuTouchOptions`, а не `VoidCb(&CMenuTouchOptions::...)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PicAction {
    /// `done.onReleased = VoidCb(&CMenuTouchOptions::SaveAndPopMenu)`
    SaveAndPopMenu,
    /// `reset.onReleased = VoidCb(&CMenuTouchOptions::ResetMsgBox)`
    ResetMsgBox,
    /// `remove.onReleased = VoidCb(&CMenuTouchOptions::DeleteMsgBox)`
    DeleteMsgBox,
    /// `apply.onReleased = VoidCb(&CMenuTouchOptions::Apply)`
    Apply,
    /// `save.onReleased = VoidCb(&CMenuTouchOptions::Save)`
    Save,
}

/// dedup: `PositiveAction` для `msgBox.onPositive` (в C —
/// `VoidCb(&CMenuTouchOptions::ResetButtonsCb)` / `::DeleteProfileCb`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PositiveAction {
    ResetButtons,
    DeleteProfile,
}

/// dedup: `CMenuBannerBitmap` (`Bitmap.h`) — только `SetPicture(const char*)`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BannerBitmap {
    pub sz_pic: String,
}

impl BannerBitmap {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn set_picture(&mut self, pic: &str) {
        self.sz_pic = pic.to_owned();
    }
}

/// dedup: минимальный `CMenuBackgroundBitmap` — в TouchOptions.cpp только
/// сам факт `AddItem(background)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BackgroundBitmap;

/// dedup: минимальный `CMenuYesNoMessageBox` (`YesNoMessageBox.h`) — только
/// то, что дёргает TouchOptions.cpp: `SetMessage`, поле `onPositive`,
/// `SetPositiveButton`, `Link`, `Show`. `bAutoHide=true` как в ctor
/// (`YesNoMessageBox.cpp:27`); подтверждение в C — `Hide()` затем `onPositive`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CMenuYesNoMessageBox {
    pub message: String,
    pub on_positive: Option<PositiveAction>,
    /// Текст/картинка положительной кнопки из `SetPositiveButton`.
    pub positive_button_text: String,
    pub positive_button_pic: i32,
    /// `Link(CMenuItemsHolder*)` задал родителя — здесь всегда `this`.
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
    /// Ctor `CMenuYesNoMessageBox(bool alert = false)` — `msgBox` в
    /// `CMenuTouchOptions` создаётся с alert=false.
    pub fn new() -> Self {
        Self {
            message: String::new(),
            on_positive: None,
            positive_button_text: String::new(),
            positive_button_pic: 0,
            linked: false,
            open: false,
            b_auto_hide: true,
        }
    }
    /// `SetMessage(const char *msg)`.
    pub fn set_message(&mut self, msg: &str) {
        self.message = msg.to_owned();
    }
    /// `SetPositiveButton(msg, buttonPic, extrawidth = 0)`.
    pub fn set_positive_button(&mut self, msg: &str, pic: i32) {
        self.positive_button_text = msg.to_owned();
        self.positive_button_pic = pic;
    }
    /// `Link(CMenuItemsHolder *h)`: `m_pParent = h` (здесь всегда владеющее меню).
    pub fn link(&mut self) {
        self.linked = true;
    }
    /// `Show()` окна диалога (dedup — флаг `open`).
    pub fn show(&mut self) {
        self.open = true;
    }
    pub fn hide(&mut self) {
        self.open = false;
    }
}

/// dedup: `CMenuEditable::cvarType_e` (`Editable.h`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CvarType {
    /// `CVAR_STRING = 0`
    Str,
    /// `CVAR_VALUE`
    Value,
}

/// dedup: общее ядро `CMenuEditable` (`Editable.h`/`Editable.cpp`) — поля
/// `m_szCvarName`/`m_eType`/`m_flValue`/`m_flOriginalValue`/`m_szString`/
/// `m_szOriginalString`/`bUpdateImmediately` и дословные `LinkCvar`/`UpdateCvar`/
/// `SetOriginal{Value,String}`/`SetCvar{Value,String}`/`WriteCvar` (без
/// `onCvar*`-колбэков — в TouchOptions.cpp они не используются).
#[derive(Debug, Clone, PartialEq)]
pub struct EditableCore {
    pub cvar_name: String,
    pub cvar_type: CvarType,
    pub value: f32,
    pub original_value: f32,
    pub string: String,
    pub original_string: String,
    pub b_update_immediately: bool,
}

impl Default for EditableCore {
    fn default() -> Self {
        Self::new()
    }
}

impl EditableCore {
    pub fn new() -> Self {
        Self {
            cvar_name: String::new(),
            cvar_type: CvarType::Str,
            value: 0.0,
            original_value: 0.0,
            string: String::new(),
            original_string: String::new(),
            b_update_immediately: false,
        }
    }

    /// `SetCvarValue(float)`: `m_flValue = value`; при `bUpdateImmediately` —
    /// `WriteCvar()` сразу.
    pub fn set_cvar_value(&mut self, host: &mut dyn TouchOptionsHost, value: f32) {
        self.value = value;
        if self.b_update_immediately {
            self.write_cvar(host);
        }
    }

    /// `SetCvarString(const char*)`: `Q_strncpy(m_szString, s, CS_SIZE)`.
    pub fn set_cvar_string(&mut self, host: &mut dyn TouchOptionsHost, string: &str) {
        self.string = q_strncpy(string, CS_SIZE);
        if self.b_update_immediately {
            self.write_cvar(host);
        }
    }

    /// `SetOriginalValue(float)`: `m_flValue = m_flOriginalValue = val`, затем
    /// `SetCvarValue(m_flOriginalValue)`.
    pub fn set_original_value(&mut self, host: &mut dyn TouchOptionsHost, val: f32) {
        self.value = val;
        self.original_value = val;
        self.set_cvar_value(host, self.original_value);
    }

    /// `SetOriginalString(const char*)`: обе строки = `Q_strncpy(..., CS_SIZE)`,
    /// затем `SetCvarString(m_szOriginalString)`.
    pub fn set_original_string(&mut self, host: &mut dyn TouchOptionsHost, psz: &str) {
        let s = q_strncpy(psz, CS_SIZE);
        self.string = s.clone();
        self.original_string = s;
        let orig = self.original_string.clone();
        self.set_cvar_string(host, &orig);
    }

    /// `WriteCvar()`: `CVAR_STRING` → `CvarSetString`, `CVAR_VALUE` →
    /// `CvarSetValue`. Пустое имя cvar (контрол ещё не `LinkCvar`-нут) — no-op
    /// (в C там `m_szCvarName == NULL`).
    pub fn write_cvar(&self, host: &mut dyn TouchOptionsHost) {
        if self.cvar_name.is_empty() {
            return;
        }
        match self.cvar_type {
            CvarType::Str => host.cvar_set_string(&self.cvar_name, &self.string),
            CvarType::Value => host.cvar_set_value(&self.cvar_name, self.value),
        }
    }

    /// Хвост `UpdateCvar()` c `m_bForceUpdate = force`: при расхождении с
    /// движком (или force) — `SetOriginal*`; возвращает `haveUpdate`
    /// (вызывающий затем зовёт производный `UpdateEditable`).
    pub fn update_cvar_from_engine(&mut self, host: &mut dyn TouchOptionsHost, force: bool) -> bool {
        match self.cvar_type {
            CvarType::Str => {
                let s = host.get_cvar_string(&self.cvar_name);
                if force || self.original_string != s {
                    self.set_original_string(host, &s);
                    true
                } else {
                    false
                }
            }
            CvarType::Value => {
                let val = host.get_cvar_float(&self.cvar_name);
                if force || self.original_value != val {
                    self.set_original_value(host, val);
                    true
                } else {
                    false
                }
            }
        }
    }
}

/// dedup: минимальный `CMenuSlider` (`Slider.h`/`Slider.cpp`) — поля и методы,
/// используемые TouchOptions.cpp. `LinkCvar(name)` фиксирует `CVAR_VALUE`;
/// `UpdateEditable()` в C перечитывает cvar из движка напрямую в `m_flCurValue`
/// (core `m_flValue` при этом НЕ трогает — сохранено как есть).
#[derive(Debug, Clone, PartialEq)]
pub struct CMenuSlider {
    pub sz_name: String,
    pub sz_status_text: String,
    pub core: EditableCore,
    pub min_value: f32,
    pub max_value: f32,
    pub range: f32,
    pub cur_value: f32,
    pub coord: (i32, i32),
}

impl Default for CMenuSlider {
    fn default() -> Self {
        Self::new()
    }
}

impl CMenuSlider {
    pub fn new() -> Self {
        Self {
            sz_name: String::new(),
            sz_status_text: String::new(),
            core: EditableCore::new(),
            min_value: 0.0,
            max_value: 0.0,
            range: 0.0,
            cur_value: 0.0,
            coord: (0, 0),
        }
    }
    /// `SetNameAndStatus(szName, szStatus)` (`BaseItem.h`).
    pub fn set_name_and_status(&mut self, name: &str, status: &str) {
        self.sz_name = name.to_owned();
        self.sz_status_text = status.to_owned();
    }
    /// `Setup(minValue, maxValue, range)`.
    pub fn setup(&mut self, min_value: f32, max_value: f32, range: f32) {
        self.min_value = min_value;
        self.max_value = max_value;
        self.range = range;
    }
    /// `LinkCvar(name)` → `CMenuEditable::LinkCvar(name, CVAR_VALUE)`:
    /// имя+тип, force-update из движка, затем `UpdateEditable()`.
    pub fn link_cvar(&mut self, host: &mut dyn TouchOptionsHost, name: &str) {
        self.core.cvar_name = name.to_owned();
        self.core.cvar_type = CvarType::Value;
        if self.core.update_cvar_from_engine(host, true) {
            self.update_editable(host);
        }
    }
    /// `UpdateEditable()`: `m_flCurValue = EngFuncs::GetCvarFloat(m_szCvarName)`.
    pub fn update_editable(&mut self, host: &mut dyn TouchOptionsHost) {
        if self.core.cvar_name.is_empty() {
            return;
        }
        self.cur_value = host.get_cvar_float(&self.core.cvar_name.clone());
    }
    /// `WriteCvar()` ядра (`CVAR_VALUE` от сохранённого `m_flValue`).
    pub fn write_cvar(&self, host: &mut dyn TouchOptionsHost) {
        self.core.write_cvar(host);
    }
    /// `SetCurrentValue(float)` (`Slider.h`): clamp в `[min, max]`, только
    /// `m_flCurValue` (в cvar не пишет — это делают Key-обработчики через
    /// `SetCvarValue`).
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
    pub fn set_coord(&mut self, x: i32, y: i32) {
        self.coord = (x, y);
    }
}

/// dedup: минимальный `CMenuCheckBox` (`CheckBox.h`/`CheckBox.cpp`).
/// `LinkCvar(name)` фиксирует `CVAR_VALUE`; `UpdateEditable()` в C:
/// `bChecked = !!EngFuncs::GetCvarFloat(m_szCvarName)`.
#[derive(Debug, Clone, PartialEq)]
pub struct CMenuCheckBox {
    pub sz_name: String,
    pub sz_status_text: String,
    pub core: EditableCore,
    pub b_checked: bool,
    pub coord: (i32, i32),
}

impl Default for CMenuCheckBox {
    fn default() -> Self {
        Self::new()
    }
}

impl CMenuCheckBox {
    pub fn new() -> Self {
        Self {
            sz_name: String::new(),
            sz_status_text: String::new(),
            core: EditableCore::new(),
            b_checked: false,
            coord: (0, 0),
        }
    }
    pub fn set_name_and_status(&mut self, name: &str, status: &str) {
        self.sz_name = name.to_owned();
        self.sz_status_text = status.to_owned();
    }
    /// `LinkCvar(name)` → `CVAR_VALUE` + force-update + `UpdateEditable()`.
    pub fn link_cvar(&mut self, host: &mut dyn TouchOptionsHost, name: &str) {
        self.core.cvar_name = name.to_owned();
        self.core.cvar_type = CvarType::Value;
        if self.core.update_cvar_from_engine(host, true) {
            self.update_editable(host);
        }
    }
    /// `UpdateEditable()`: `bChecked = !!GetCvarFloat(name)`.
    pub fn update_editable(&mut self, host: &mut dyn TouchOptionsHost) {
        if self.core.cvar_name.is_empty() {
            return;
        }
        self.b_checked = host.get_cvar_float(&self.core.cvar_name.clone()) != 0.0;
    }
    pub fn write_cvar(&self, host: &mut dyn TouchOptionsHost) {
        self.core.write_cvar(host);
    }
    /// Как Key-обработчики в C: `bChecked` + `SetCvarValue(bChecked)`.
    pub fn set_checked(&mut self, host: &mut dyn TouchOptionsHost, checked: bool) {
        self.b_checked = checked;
        let v = if checked { 1.0 } else { 0.0 };
        self.core.set_cvar_value(host, v);
    }
    pub fn set_coord(&mut self, x: i32, y: i32) {
        self.coord = (x, y);
    }
}

/// dedup: минимальный `CMenuSpinControl` (`SpinControl.h`/`SpinControl.cpp`) —
/// только float-вариант `Setup(float,float,float)`, который использует
/// TouchOptions.cpp. `UpdateEditable()` в C (CVAR_VALUE):
/// `SetCurrentValue(CvarValue())` — т.е. от сохранённого `m_flValue`, а НЕ
/// перечитыванием движка (сохранено как есть: после внешних команд движка
/// `GetConfig()` спин не освежает, в отличие от слайдеров/чекбоксов).
/// `SetCurrentValue(float)` зовёт `Display()`: без модели это
/// `SetCvarValue(m_flCurValue)` + `snprintf(m_szDisplay, "%.*f", precision)`,
/// precision по умолчанию 0.
#[derive(Debug, Clone, PartialEq)]
pub struct CMenuSpinControl {
    pub sz_name: String,
    pub sz_status_text: String,
    pub core: EditableCore,
    pub min_value: f32,
    pub max_value: f32,
    pub range: f32,
    pub cur_value: f32,
    pub float_precision: i32,
    pub display: String,
    pub coord: (i32, i32),
    pub size: (i32, i32),
}

impl Default for CMenuSpinControl {
    fn default() -> Self {
        Self::new()
    }
}

impl CMenuSpinControl {
    pub fn new() -> Self {
        Self {
            sz_name: String::new(),
            sz_status_text: String::new(),
            core: EditableCore::new(),
            min_value: 0.0,
            max_value: 1.0,
            range: 0.1,
            cur_value: 0.0,
            float_precision: 0,
            display: String::new(),
            coord: (0, 0),
            size: (0, 0),
        }
    }
    /// `Setup(minValue, maxValue, range)` (float-перегрузка).
    pub fn setup(&mut self, min_value: f32, max_value: f32, range: f32) {
        self.min_value = min_value;
        self.max_value = max_value;
        self.range = range;
    }
    /// `LinkCvar(name, type)` из `CMenuEditable` (у спина своей одноаргументной
    /// перегрузки нет): имя+тип, force-update, затем `UpdateEditable()`.
    pub fn link_cvar(&mut self, host: &mut dyn TouchOptionsHost, name: &str, cvar_type: CvarType) {
        self.core.cvar_name = name.to_owned();
        self.core.cvar_type = cvar_type;
        if self.core.update_cvar_from_engine(host, true) {
            self.update_editable(host);
        }
    }
    /// `UpdateEditable()`: CVAR_VALUE → `SetCurrentValue(CvarValue())`.
    pub fn update_editable(&mut self, host: &mut dyn TouchOptionsHost) {
        match self.core.cvar_type {
            CvarType::Value => {
                let v = self.core.value;
                self.set_current_value(host, v);
            }
            CvarType::Str => {
                // В этом меню спин только CVAR_VALUE; строковый путь модели
                // (требует m_pModel) здесь недостижим — как C без модели.
            }
        }
    }
    /// `SetCurrentValue(float)` + `Display()` без модели.
    pub fn set_current_value(&mut self, host: &mut dyn TouchOptionsHost, cur_value: f32) {
        self.cur_value = cur_value;
        self.core.set_cvar_value(host, cur_value);
        let formatted = if self.float_precision >= 0 {
            format!("{:.*}", self.float_precision as usize, self.cur_value)
        } else {
            format!("{}", self.cur_value)
        };
        self.display = q_strncpy(&formatted, CS_SIZE);
    }
    pub fn get_current_value(&self) -> f32 {
        self.cur_value
    }
    pub fn write_cvar(&self, host: &mut dyn TouchOptionsHost) {
        self.core.write_cvar(host);
    }
    /// `SetRect(x, y, w, h)` (`BaseItem.h`).
    pub fn set_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.coord = (x, y);
        self.size = (w, h);
    }
}

/// dedup: минимальный `CMenuField` (`Field.h`/`Field.cpp`) — только то, что
/// дёргает TouchOptions.cpp: `szName`, `iMaxLength`, `GetBuffer()`, `Clear()`,
/// `SetRect`. `UpdateEditable()` в C: `Q_strncpy(szBuffer, GetCvarString,
/// iMaxLength)`; `Clear()`: обнуление буфера и курсора.
#[derive(Debug, Clone, PartialEq)]
pub struct CMenuField {
    pub sz_name: String,
    pub core: EditableCore,
    pub buffer: String,
    pub i_max_length: i32,
    pub i_cursor: i32,
    pub i_scroll: i32,
    pub coord: (i32, i32),
    pub size: (i32, i32),
}

impl Default for CMenuField {
    fn default() -> Self {
        Self::new()
    }
}

impl CMenuField {
    pub fn new() -> Self {
        Self {
            sz_name: String::new(),
            core: EditableCore::new(),
            buffer: String::new(),
            i_max_length: 0,
            i_cursor: 0,
            i_scroll: 0,
            coord: (0, 0),
            size: (0, 0),
        }
    }
    /// `LinkCvar(name)` → `CVAR_STRING` + force-update + `UpdateEditable()`
    /// (в TouchOptions.cpp не вызывается; поле не связано с cvar).
    pub fn link_cvar(&mut self, host: &mut dyn TouchOptionsHost, name: &str) {
        self.core.cvar_name = name.to_owned();
        self.core.cvar_type = CvarType::Str;
        if self.core.update_cvar_from_engine(host, true) {
            self.update_editable(host);
        }
    }
    /// `UpdateEditable()`: `Q_strncpy(szBuffer, GetCvarString(name), iMaxLength)`.
    pub fn update_editable(&mut self, host: &mut dyn TouchOptionsHost) {
        if self.core.cvar_name.is_empty() || self.i_max_length <= 0 {
            return;
        }
        let v = host.get_cvar_string(&self.core.cvar_name.clone());
        self.buffer = q_strncpy(&v, self.i_max_length as usize);
    }
    /// `GetBuffer()`.
    pub fn get_buffer(&self) -> &str {
        &self.buffer
    }
    /// `SetBuffer(buffer)`: `Q_strncpy(szBuffer, buffer, UI_MAX_FIELD_LINE)`,
    /// курсор в конец (без `CutText`-скролла — dedup).
    pub fn set_buffer(&mut self, buffer: &str) {
        self.buffer = q_strncpy(buffer, UI_MAX_FIELD_LINE);
        self.i_cursor = self.buffer.chars().count() as i32;
        self.i_scroll = 0;
    }
    /// `Clear()`: `memset(szBuffer, 0, UI_MAX_FIELD_LINE)`, курсор/скролл в 0.
    pub fn clear(&mut self) {
        self.buffer.clear();
        self.i_cursor = 0;
        self.i_scroll = 0;
    }
    pub fn set_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.coord = (x, y);
        self.size = (w, h);
    }
}

/// dedup: минимальный `CMenuPicButton` (`PicButton.h`) — поля, выставляемые
/// в TouchOptions.cpp: имя/статус, картинка, `SetGrayed`, `onReleased`,
/// координаты и `size.w`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CMenuPicButton {
    pub sz_name: String,
    pub sz_status_text: String,
    pub pic: ButtonPic,
    pub flags: i32,
    pub on_released: Option<PicAction>,
    pub coord: (i32, i32),
    pub size: (i32, i32),
}

impl Default for CMenuPicButton {
    fn default() -> Self {
        Self::new()
    }
}

impl CMenuPicButton {
    pub fn new() -> Self {
        Self {
            sz_name: String::new(),
            sz_status_text: String::new(),
            pic: ButtonPic::Default(0),
            flags: 0,
            on_released: None,
            coord: (0, 0),
            size: (0, 0),
        }
    }
    pub fn set_name_and_status(&mut self, name: &str, status: &str) {
        self.sz_name = name.to_owned();
        self.sz_status_text = status.to_owned();
    }
    pub fn set_picture_default(&mut self, id: i32) {
        self.pic = ButtonPic::default_btn(id);
    }
    pub fn set_picture_path(&mut self, path: &str) {
        self.pic = ButtonPic::path(path);
    }
    /// `SetGrayed(bool)` (`BaseItem.h`): бит `QMF_GRAYED` в `iFlags`.
    pub fn set_grayed(&mut self, grayed: bool) {
        if grayed {
            self.flags |= QMF_GRAYED;
        } else {
            self.flags &= !QMF_GRAYED;
        }
    }
    pub fn is_grayed(&self) -> bool {
        self.flags & QMF_GRAYED != 0
    }
    pub fn set_coord(&mut self, x: i32, y: i32) {
        self.coord = (x, y);
    }
}

/// dedup: минимальный `CMenuTable` (`Table.h`) — только то, что использует
/// TouchOptions.cpp: `SetModel` (в C зовёт `model->Update()`), `GetCurrentIndex`,
/// `SetCurrentIndex` (`bound(0, idx, model->GetRows())` из `Table.cpp` —
/// верхняя граница включительно, как в C), `SetRect`, `onChanged`.
/// Вызов `onChanged` при смене выделения — обязанность владеющего меню
/// (указатель на него таблице не передаётся).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CMenuTable {
    pub current_index: i32,
    pub coord: (i32, i32),
    pub size: (i32, i32),
    pub has_model: bool,
    pub on_changed_update_profilies: bool,
}

impl Default for CMenuTable {
    fn default() -> Self {
        Self::new()
    }
}

impl CMenuTable {
    pub fn new() -> Self {
        Self {
            current_index: 0,
            coord: (0, 0),
            size: (0, 0),
            has_model: false,
            on_changed_update_profilies: false,
        }
    }
    /// `SetModel(model)`: в C — `m_pModel = model; m_pModel->Update();`
    /// (сам `Update()` делает владеющее меню, см. `CMenuTouchOptions::_init`).
    pub fn set_model(&mut self) {
        self.has_model = true;
    }
    pub fn get_current_index(&self) -> i32 {
        self.current_index
    }
    /// `SetCurrentIndex(idx)`: `iCurItem = bound(0, idx, rows)`; `rows` —
    /// `m_pModel->GetRows()` (`m_iCount` модели).
    pub fn set_current_index(&mut self, idx: i32, rows: i32) {
        self.current_index = if idx < 0 {
            0
        } else if idx > rows {
            rows
        } else {
            idx
        };
    }
    pub fn set_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.coord = (x, y);
        self.size = (w, h);
    }
}

// --- dedup: внешние вызовы движка за трейтом ---

/// dedup: всё, что TouchOptions.cpp берёт снаружи через `EngFuncs`.
/// Имена/сигнатуры один-в-один с C-вызовами в этом файле.
pub trait TouchOptionsHost {
    /// `EngFuncs::GetFilesList(pattern, &numFiles, searchPath)` — список файлов.
    fn get_files_list(&mut self, pattern: &str, search_path: bool) -> Vec<String>;
    /// `EngFuncs::GetCvarString(name)`
    fn get_cvar_string(&mut self, name: &str) -> String;
    /// `EngFuncs::GetCvarFloat(name)` (нужен `CMenuEditable::UpdateCvar` контролов)
    fn get_cvar_float(&mut self, name: &str) -> f32;
    /// `EngFuncs::CvarSetString(name, value)`
    fn cvar_set_string(&mut self, name: &str, value: &str);
    /// `EngFuncs::CvarSetValue(name, value)` (нужен `CMenuEditable::WriteCvar`)
    fn cvar_set_value(&mut self, name: &str, value: f32);
    /// `EngFuncs::ClientCmd(immediate, command)`
    fn client_cmd(&mut self, immediate: bool, command: &str);
    /// `EngFuncs::FileExists(filename, searchPath)`
    fn file_exists(&mut self, filename: &str, search_path: bool) -> bool;
    /// `EngFuncs::PIC_Load(picturename)`
    fn pic_load(&mut self, path: &str);
}

// --- Порт TouchOptions.cpp ---

/// `CMenuTouchOptions::CProfiliesListModel : public CStringArrayModel`
/// (TouchOptions.cpp:55-64). База `CStringArrayModel(const char* str, int offset,
/// int count)` (`StringArrayModel.h:18-23`): здесь offset=95 (ширина строки),
/// count=0 до первого `Update()`; `m_iCount` ставит `Update()`.
#[derive(Debug, Clone, PartialEq)]
pub struct CProfiliesListModel {
    /// `char profileDesc[UI_MAXGAMES][95]`.
    pub profile_desc: Vec<String>,
    pub i_highlight: i32,
    pub first_profile: i32,
    /// `m_iCount` из `CStringArrayModel`/`CMenuBaseArrayModel`.
    pub m_i_count: i32,
    /// `m_iOffset` из `CStringArrayModel` (95 из ctor).
    pub m_i_offset: i32,
}

impl Default for CProfiliesListModel {
    fn default() -> Self {
        Self::new()
    }
}

impl CProfiliesListModel {
    /// Ctor: `CStringArrayModel((const char*)profileDesc, 95, 0)`.
    pub fn new() -> Self {
        Self {
            profile_desc: vec![String::new(); UI_MAXGAMES],
            i_highlight: 0,
            first_profile: 0,
            m_i_count: 0,
            m_i_offset: PROFILE_DESC_SIZE as i32,
        }
    }

    /// `GetText(int line) { return profileDesc[line]; }` (переопределение
    /// `CStringArrayModel::GetText`, без проверки границ в C; здесь OOB → "",
    /// чтобы не было UB).
    pub fn get_text(&self, line: i32) -> &str {
        if line < 0 || line as usize >= self.profile_desc.len() {
            return "";
        }
        &self.profile_desc[line as usize]
    }

    /// `GetRows() { return m_iCount; }` из `CStringArrayModel`.
    pub fn get_rows(&self) -> i32 {
        self.m_i_count
    }

    /// Запись `profileDesc[idx]` с защитой от выхода за `UI_MAXGAMES`
    /// (в C при переполнении массива — UB; здесь запись пропускается,
    /// счётчики в `update` идут как в C).
    fn set_desc(&mut self, idx: i32, value: String) {
        if idx < 0 || idx as usize >= self.profile_desc.len() {
            return;
        }
        self.profile_desc[idx as usize] = value;
    }

    /// `CProfiliesListModel::Update()` — дословно строки 92-136.
    /// `L("...")` переданы как есть (ключи/текст те же). `COM_FileBase` в C
    /// пишет без ограничения в строку шириной 95 — здесь усекается до 94
    /// символов (`Q_strncpy`-семантика буфера).
    pub fn update(&mut self, host: &mut dyn TouchOptionsHost) {
        let mut i: i32 = 0;
        let mut j: usize = 0;

        self.set_desc(i, q_strncpy("Presets:", CS_SIZE));
        i += 1;

        let filenames = host.get_files_list("touch_presets/*.cfg", true);
        let num_files = filenames.len();
        while j < num_files {
            if i >= UI_MAXGAMES as i32 {
                break;
            }
            let base = com_file_base(&filenames[j]);
            self.set_desc(i, truncate_chars(&base, PROFILE_DESC_SIZE - 1));
            i += 1;
            j += 1;
        }

        // Overwrite "Presets:" line if there is no presets
        if i == 1 {
            i = 0;
        }

        let filenames = host.get_files_list("touch_profiles/*.cfg", true);
        let num_files = filenames.len();
        j = 0;
        let curprofile = host.get_cvar_string("touch_config_file");

        self.set_desc(i, q_strncpy("Profiles:", CS_SIZE));
        i += 1;

        self.set_desc(i, q_strncpy("default", CS_SIZE));

        self.i_highlight = i;
        self.first_profile = i;
        i += 1;

        while j < num_files {
            if i >= UI_MAXGAMES as i32 {
                break;
            }
            let base = com_file_base(&filenames[j]);
            self.set_desc(i, truncate_chars(&base, PROFILE_DESC_SIZE - 1));
            // В C сравнение с полным путём файла (не с filebase), как есть.
            if filenames[j] == curprofile {
                self.i_highlight = i;
            }
            i += 1;
            j += 1;
        }

        self.m_i_count = i;
    }
}

/// dedup: запись в списке предметов `CMenuItemsHolder` (`m_pItems`) — порядок
/// `AddItem(...)` в `_Init` (в C хранится сырой указатель на предмет).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuItem {
    Background,
    Banner,
    Done,
    LookX,
    LookY,
    MoveX,
    MoveY,
    Reset,
    Profiles,
    Save,
    ProfileName,
    Remove,
    Apply,
    Grid,
    GridSize,
    Enable,
    Nomouse,
    Acceleration,
    Power,
    Multiplier,
    Exponent,
}

/// `static CMenuTouchOptions uiTouchOptions;` — класс TouchOptions.cpp:34-90.
/// База `CMenuFramework`/`CMenuBaseWindow`/`CMenuItemsHolder` — композиция
/// dedup-полей; члены контролов и `model`/`msgBox` — как в C.
#[derive(Debug, Clone)]
pub struct CMenuTouchOptions {
    /// Имя из ctor `CMenuFramework("CMenuTouchOptions")`.
    pub name: String,
    /// `background` из `CMenuBaseWindow`.
    pub background: BackgroundBitmap,
    /// `banner` из `CMenuFramework`.
    pub banner: BannerBitmap,
    /// `model` (CProfiliesListModel) — TouchOptions.cpp:64.
    pub model: CProfiliesListModel,
    pub done: CMenuPicButton,
    pub look_x: CMenuSlider,
    pub look_y: CMenuSlider,
    pub move_x: CMenuSlider,
    pub move_y: CMenuSlider,
    pub enable: CMenuCheckBox,
    pub grid: CMenuCheckBox,
    pub nomouse: CMenuCheckBox,
    pub reset: CMenuPicButton,
    pub save: CMenuPicButton,
    pub remove: CMenuPicButton,
    pub apply: CMenuPicButton,
    pub profilename: CMenuField,
    pub profiles: CMenuTable,
    pub gridsize: CMenuSpinControl,
    pub acceleration: CMenuCheckBox,
    pub power: CMenuSlider,
    pub multiplier: CMenuSlider,
    pub exponent: CMenuSlider,
    /// prompt dialog (`CMenuYesNoMessageBox msgBox`).
    pub msg_box: CMenuYesNoMessageBox,
    /// `m_pItems` из `CMenuItemsHolder` (упрощённо до [`MenuItem`]).
    items: Vec<MenuItem>,
    /// `m_bInit` / `WasInit()` из `CMenuItemsHolder`.
    was_init: bool,
    /// Видимость окна (dedup `CMenuBaseWindow::Show`/`Hide` — стек окон).
    shown: bool,
}

impl Default for CMenuTouchOptions {
    fn default() -> Self {
        Self::new()
    }
}

impl CMenuTouchOptions {
    /// Ctor: `CMenuTouchOptions() : CMenuFramework("CMenuTouchOptions") { }`.
    pub fn new() -> Self {
        Self {
            name: "CMenuTouchOptions".to_owned(),
            background: BackgroundBitmap,
            banner: BannerBitmap::new(),
            model: CProfiliesListModel::new(),
            done: CMenuPicButton::new(),
            look_x: CMenuSlider::new(),
            look_y: CMenuSlider::new(),
            move_x: CMenuSlider::new(),
            move_y: CMenuSlider::new(),
            enable: CMenuCheckBox::new(),
            grid: CMenuCheckBox::new(),
            nomouse: CMenuCheckBox::new(),
            reset: CMenuPicButton::new(),
            save: CMenuPicButton::new(),
            remove: CMenuPicButton::new(),
            apply: CMenuPicButton::new(),
            profilename: CMenuField::new(),
            profiles: CMenuTable::new(),
            gridsize: CMenuSpinControl::new(),
            acceleration: CMenuCheckBox::new(),
            power: CMenuSlider::new(),
            multiplier: CMenuSlider::new(),
            exponent: CMenuSlider::new(),
            msg_box: CMenuYesNoMessageBox::new(),
            items: Vec::new(),
            was_init: false,
            shown: false,
        }
    }

    /// `CMenuItemsHolder::Init()` (final): `_Init()` — один раз, при первом Init.
    pub fn init(&mut self, host: &mut dyn TouchOptionsHost) {
        if !self.was_init {
            self.was_init = true;
            self._init(host);
        }
    }

    /// dedup: `CMenuItemsHolder::AddItem(...)`.
    pub fn add_item(&mut self, item: MenuItem) {
        self.items.push(item);
    }

    /// dedup: `CMenuFramework::Show` — показ через window stack; здесь флаг.
    pub fn show(&mut self) {
        self.shown = true;
    }

    /// dedup: `CMenuFramework::Hide`.
    pub fn hide(&mut self) {
        self.shown = false;
    }

    /// dedup: `CMenuFramework::SaveAndPopMenu()` — сохранить и закрыть окно
    /// (pop из стека окон сведён к флагу `shown`).
    pub fn save_and_pop_menu_framework(&mut self) {
        self.hide();
    }

    pub fn was_init(&self) -> bool {
        self.was_init
    }
    pub fn is_shown(&self) -> bool {
        self.shown
    }
    pub fn items(&self) -> &[MenuItem] {
        &self.items
    }

    /// `profiles.SetCurrentIndex(idx)` из C — с clamp таблицы по
    /// `model.GetRows()` (см. [`CMenuTable::set_current_index`]).
    pub fn profiles_set_current_index(&mut self, idx: i32) {
        let rows = self.model.get_rows();
        self.profiles.set_current_index(idx, rows);
    }

    /// `SaveAndPopMenu()` (TouchOptions.cpp:143-159): `WriteCvar()` каждого
    /// контрола в исходном порядке, затем базовый `SaveAndPopMenu`.
    pub fn save_and_pop_menu(&mut self, host: &mut dyn TouchOptionsHost) {
        self.grid.write_cvar(host);
        self.gridsize.write_cvar(host);
        self.look_x.write_cvar(host);
        self.look_y.write_cvar(host);
        self.move_x.write_cvar(host);
        self.move_y.write_cvar(host);
        self.enable.write_cvar(host);
        self.nomouse.write_cvar(host);
        self.acceleration.write_cvar(host);
        self.power.write_cvar(host);
        self.multiplier.write_cvar(host);
        self.exponent.write_cvar(host);

        self.save_and_pop_menu_framework();
    }

    /// `GetConfig()` (161-175): `UpdateEditable()` каждого контрола в исходном
    /// порядке (gridsize-спин при этом берёт сохранённое значение — см.
    /// [`CMenuSpinControl::update_editable`]).
    pub fn get_config(&mut self, host: &mut dyn TouchOptionsHost) {
        self.grid.update_editable(host);
        self.gridsize.update_editable(host);
        self.look_x.update_editable(host);
        self.look_y.update_editable(host);
        self.move_x.update_editable(host);
        self.move_y.update_editable(host);
        self.enable.update_editable(host);
        self.nomouse.update_editable(host);
        self.acceleration.update_editable(host);
        self.power.update_editable(host);
        self.multiplier.update_editable(host);
        self.exponent.update_editable(host);
    }

    /// `ResetMsgBox()` (177-182).
    pub fn reset_msg_box(&mut self) {
        self.msg_box.set_message("Reset sensitivity options?");
        self.msg_box.on_positive = Some(PositiveAction::ResetButtons);
        self.msg_box.show();
    }

    /// `DeleteMsgBox()` (184-189).
    pub fn delete_msg_box(&mut self) {
        self.msg_box.set_message("Delete selected profile?");
        self.msg_box.on_positive = Some(PositiveAction::DeleteProfile);
        self.msg_box.show();
    }

    /// Подтверждение msgBox (dedup `CMenuYesNoMessageBox::KeyDown` на "Yes"):
    /// при `bAutoHide` сначала `Hide()`, затем `onPositive`.
    pub fn msg_box_fire_positive(&mut self, host: &mut dyn TouchOptionsHost) {
        if self.msg_box.b_auto_hide {
            self.msg_box.hide();
        }
        match self.msg_box.on_positive {
            Some(PositiveAction::ResetButtons) => self.reset_buttons_cb(host),
            Some(PositiveAction::DeleteProfile) => self.delete_profile_cb(host),
            None => {}
        }
    }

    /// `Apply()` (191-237) — дословно, включая усечения `snprintf(..., 256)`
    /// (команды `exec` с `profileDesc[i]` — filebase без расширения) и цикл
    /// подбора свободного имени `... (new).cfg`.
    pub fn apply(&mut self, host: &mut dyn TouchOptionsHost) {
        let i = self.profiles.get_current_index();

        // preset selected
        if i > 0 && i < self.model.first_profile - 1 {
            let mut curconfig = host.get_cvar_string("touch_config_file");
            let preset = self.model.get_text(i).to_owned();
            let command = truncate_chars(&format!("exec \"touch_presets/{preset}\"\n"), 255);
            host.client_cmd(true, &command);

            while host.file_exists(&curconfig.clone(), true) {
                let filebase = truncate_chars(&com_file_base(&curconfig), 255);
                let copystring = format!("touch_profiles/{filebase} (new).cfg");
                // C: if( snprintf( copystring, 256, ... ) > 255 ) break;
                if copystring.len() > 255 {
                    break;
                }
                host.cvar_set_string("touch_config_file", &copystring);
                curconfig = host.get_cvar_string("touch_config_file");
            }
        } else if i == self.model.first_profile {
            host.client_cmd(true, "exec touch.cfg\n");
        } else if i > self.model.first_profile {
            let profile = self.model.get_text(i).to_owned();
            let command = truncate_chars(&format!("exec \"touch_profiles/{profile}\"\n"), 255);
            host.client_cmd(true, &command);
        }

        // try save config
        host.client_cmd(true, "touch_writeconfig\n");

        // check if it failed ant reset profile to default if it is
        let cur = host.get_cvar_string("touch_config_file");
        if !host.file_exists(&cur, true) {
            host.cvar_set_string("touch_config_file", "touch.cfg");
            let first = self.model.first_profile;
            self.profiles_set_current_index(first);
        }
        self.model.update(host);
        self.get_config(host);
    }

    /// `Save()` (239-251): `char name[512]`, затем `touch_writeconfig`,
    /// `model.Update()`, `profilename.Clear()`.
    pub fn save(&mut self, host: &mut dyn TouchOptionsHost) {
        if !self.profilename.get_buffer().is_empty() {
            let name = format!("touch_profiles/{}.cfg", self.profilename.get_buffer());
            let name = truncate_chars(&name, 511);
            host.cvar_set_string("touch_config_file", &name);
        }
        host.client_cmd(true, "touch_writeconfig\n");
        self.model.update(host);
        self.profilename.clear();
    }

    /// `UpdateProfilies()` (253-272) — дословно, включая то, что после
    /// `profiles.SetCurrentIndex(idx + 1)` проверка `isCurrent` использует
    /// значение до переноса (как в C).
    pub fn update_profilies(&mut self, host: &mut dyn TouchOptionsHost) {
        let idx = self.profiles.get_current_index();

        let cur_cvar = host.get_cvar_string("touch_config_file");
        let curprofile = truncate_chars(&com_file_base(&cur_cvar), 255);
        let is_current = curprofile == self.model.get_text(idx);

        // Scrolllist changed, update available options
        self.remove.set_grayed(true);
        if idx > self.model.first_profile && !is_current {
            self.remove.set_grayed(false);
        }

        self.apply.set_grayed(false);
        if idx == 0 || idx == self.model.first_profile - 1 {
            self.profiles_set_current_index(idx + 1);
        }
        if is_current {
            self.apply.set_grayed(true);
        }
    }

    /// `DeleteProfileCb()` (274-285). NB: `UpdateProfilies()` после удаления
    /// в C НЕ вызывается — сохранено как есть.
    pub fn delete_profile_cb(&mut self, host: &mut dyn TouchOptionsHost) {
        if self.profiles.get_current_index() <= self.model.first_profile {
            return;
        }
        let idx = self.profiles.get_current_index();
        let desc = self.model.get_text(idx).to_owned();
        let command = truncate_chars(&format!("touch_deleteprofile \"{desc}\"\n"), 255);
        host.client_cmd(true, &command);

        self.model.update(host);
    }

    /// `ResetButtonsCb()` (287-301): те же 10 команд в том же порядке
    /// (последняя — с immediate=TRUE), затем `GetConfig()`.
    pub fn reset_buttons_cb(&mut self, host: &mut dyn TouchOptionsHost) {
        host.client_cmd(false, "touch_pitch 90\n");
        host.client_cmd(false, "touch_yaw 120\n");
        host.client_cmd(false, "touch_forwardzone 0.06\n");
        host.client_cmd(false, "touch_sidezone 0.06\n");
        host.client_cmd(false, "touch_grid 1\n");
        host.client_cmd(false, "touch_grid_count 50\n");
        host.client_cmd(false, "touch_nonlinear_look 0\n");
        host.client_cmd(false, "touch_pow_factor 1.3\n");
        host.client_cmd(false, "touch_pow_mult 400\n");
        host.client_cmd(true, "touch_exp_mult 0\n");

        self.get_config(host);
    }

    /// Нажатие pic-кнопки: выполнить её `onReleased` (dedup `VoidCb`-указателей).
    pub fn activate(&mut self, action: PicAction, host: &mut dyn TouchOptionsHost) {
        match action {
            PicAction::SaveAndPopMenu => self.save_and_pop_menu(host),
            PicAction::ResetMsgBox => self.reset_msg_box(),
            PicAction::DeleteMsgBox => self.delete_msg_box(),
            PicAction::Apply => self.apply(host),
            PicAction::Save => self.save(host),
        }
    }

    /// `CMenuTouchOptions::_Init()` — дословно строки 308-407.
    /// Строки `L("...")` переданы как есть.
    fn _init(&mut self, host: &mut dyn TouchOptionsHost) {
        self.banner.set_picture(ART_BANNER);

        self.done.set_name_and_status("Done", "Go back to the Touch Menu");
        self.done.set_picture_default(PC_DONE);
        self.done.on_released = Some(PicAction::SaveAndPopMenu);

        self.look_x.set_name_and_status("Look X", "Horizontal look sensitivity");
        self.look_x.setup(50.0, 500.0, 5.0);
        self.look_x.link_cvar(host, "touch_yaw");

        self.look_y.set_name_and_status("Look Y", "Vertical look sensitivity");
        self.look_y.setup(50.0, 500.0, 5.0);
        self.look_y.link_cvar(host, "touch_pitch");

        self.move_x.set_name_and_status("Side", "Side move sensitivity");
        self.move_x.setup(0.02, 1.0, 0.05);
        self.move_x.link_cvar(host, "touch_sidezone");

        self.move_y.set_name_and_status("Forward", "Forward move sensitivity");
        self.move_y.setup(0.02, 1.0, 0.05);
        self.move_y.link_cvar(host, "touch_forwardzone");

        self.gridsize.sz_status_text = "Set grid size".to_owned();
        self.gridsize.setup(25.0, 100.0, 5.0);
        self.gridsize

            .link_cvar(host, "touch_grid_count", CvarType::Value);

        self.grid.set_name_and_status("Grid", "Enable or disable grid");
        self.grid.link_cvar(host, "touch_grid_enable");

        self.enable
            .set_name_and_status("Enable touch", "Enable or disable touch controls");
        self.enable.link_cvar(host, "touch_enable");

        self.nomouse.set_name_and_status("Ignore Mouse", "Ignore mouse input");
        self.nomouse.link_cvar(host, "m_ignore");

        self.acceleration
            .set_name_and_status("Enable acceleration", "Nonlinear looking (touch_nonlinear_look)");
        self.acceleration.link_cvar(host, "touch_nonlinear_look");

        self.power
            .set_name_and_status("Power factor", "Power acceleration factor (touch_pow_factor)");
        self.power.setup(1.0, 1.7, 0.05);
        self.power.link_cvar(host, "touch_pow_factor");

        self.multiplier
            .set_name_and_status("Power multiplier", "Pre-multiplier for pow (touch_pow_mult)");
        self.multiplier.setup(100.0, 1000.0, 1.0);
        self.multiplier.link_cvar(host, "touch_pow_mult");

        self.exponent
            .set_name_and_status("Exponent", "Exponent factor, more agressive (touch_exp_mult)");
        self.exponent.setup(0.0, 100.0, 1.0);
        self.exponent.link_cvar(host, "touch_exp_mult");

        // profiles.SetModel(&model) — в C это сразу зовёт model->Update().
        self.profiles.set_model();
        self.model.update(host);
        self.update_profilies(host);
        self.profiles.on_changed_update_profilies = true;

        self.profilename.sz_name = "New Profile:".to_owned();
        self.profilename.i_max_length = 16;

        self.reset.set_name_and_status("Reset", "Reset sensitivity settings");
        self.reset.set_picture_path("gfx/shell/btn_touch_reset");
        self.reset.on_released = Some(PicAction::ResetMsgBox);

        self.remove.set_name_and_status("Delete", "Delete saved game");
        self.remove.set_picture_default(PC_DELETE);
        self.remove.on_released = Some(PicAction::DeleteMsgBox);

        self.apply.set_name_and_status("Activate", "Apply selected profile");
        self.apply.set_picture_default(PC_ACTIVATE);
        self.apply.on_released = Some(PicAction::Apply);

        self.save.set_name_and_status("GameUI_Save", "Save new profile");
        self.save.set_picture_path("gfx/shell/btn_touch_save");
        self.save.on_released = Some(PicAction::Save);

        self.msg_box.set_positive_button("GameUI_OK", PC_OK);
        self.msg_box.link();

        self.add_item(MenuItem::Background);
        self.add_item(MenuItem::Banner);
        self.add_item(MenuItem::Done);
        self.add_item(MenuItem::LookX);
        self.add_item(MenuItem::LookY);
        self.add_item(MenuItem::MoveX);
        self.add_item(MenuItem::MoveY);
        self.add_item(MenuItem::Reset);
        self.add_item(MenuItem::Profiles);
        self.add_item(MenuItem::Save);
        self.add_item(MenuItem::ProfileName);
        self.add_item(MenuItem::Remove);
        self.add_item(MenuItem::Apply);
        self.add_item(MenuItem::Grid);
        self.add_item(MenuItem::GridSize);
        self.add_item(MenuItem::Enable);
        self.add_item(MenuItem::Nomouse);
        self.add_item(MenuItem::Acceleration);
        self.add_item(MenuItem::Power);
        self.add_item(MenuItem::Multiplier);
        self.add_item(MenuItem::Exponent);
    }

    /// `CMenuTouchOptions::_VidInit()` — дословно строки 409-441.
    /// `uiStatic.width` в C — ширина экрана; здесь параметр `ui_width`.
    pub fn vid_init(&mut self, ui_width: i32) {
        let sliders_x = 72;
        let sliders_w = 210;
        let profile_x = 330;
        let profile_w = 320 + ui_width - 1024;
        let other_x = 680 + ui_width - 1024;

        self.look_x.set_coord(sliders_x, 280);
        self.look_y.set_coord(sliders_x, 340);
        self.move_x.set_coord(sliders_x, 400);
        self.move_y.set_coord(sliders_x, 460);
        self.gridsize.set_rect(sliders_x, 580, sliders_w, 30);
        self.grid.set_coord(sliders_x, 520);
        self.done.set_coord(sliders_x, 680);
        self.reset.set_coord(sliders_x, 630);

        self.profiles.set_rect(profile_x, 230, profile_w, 270);
        self.profilename.set_rect(profile_x, 610, 205, 32);
        self.save.set_coord(profile_x + 220, 610);
        self.remove.set_coord(profile_x + profile_w - 120, 510);
        self.remove.size.0 = 100;
        self.apply.set_coord(profile_x + 30, 510);
        self.apply.size.0 = 120;

        self.enable.set_coord(other_x, 255);
        self.nomouse.set_coord(other_x, 305);
        self.acceleration.set_coord(other_x, 355);
        self.power.set_coord(other_x, 455);
        self.multiplier.set_coord(other_x, 555);
        self.exponent.set_coord(other_x, 655);
    }
}

/// `static CMenuTouchOptions uiTouchOptions;` (TouchOptions.cpp:90) —
/// глобальный экземпляр меню. В Rust — `OnceLock<Mutex<..>>` (zero deps, std).
pub fn ui_touch_options() -> &'static std::sync::Mutex<CMenuTouchOptions> {
    static UI_TOUCH_OPTIONS: std::sync::OnceLock<std::sync::Mutex<CMenuTouchOptions>> =
        std::sync::OnceLock::new();
    UI_TOUCH_OPTIONS.get_or_init(|| std::sync::Mutex::new(CMenuTouchOptions::new()))
}

/*
=================
UI_TouchOptions_Precache
=================
*/
/// `UI_TouchOptions_Precache`: `EngFuncs::PIC_Load( ART_BANNER );`
pub fn ui_touch_options_precache(host: &mut dyn TouchOptionsHost) {
    host.pic_load(ART_BANNER);
}

/*
=================
UI_TouchOptions_Menu
=================
*/
/// `UI_TouchOptions_Menu`: `uiTouchOptions.Show();` — здесь для переданного
/// экземпляра (глобальный `ui_touch_options()` — та же семантика через lock).
pub fn ui_touch_options_menu(opts: &mut CMenuTouchOptions) {
    opts.show();
}

/// dedup: `CMenuEntry` + `ADD_MENU(menu_touchoptions, UI_TouchOptions_Precache,
/// UI_TouchOptions_Menu)` (`BaseMenu.h`) — регистрация команды меню;
/// сам список `CMenuEntry` принадлежит общему крейту меню.
pub struct MenuEntry {
    pub cmd: &'static str,
    pub precache: fn(&mut dyn TouchOptionsHost),
    pub show: fn(&mut CMenuTouchOptions),
}

/// `ADD_MENU( menu_touchoptions, UI_TouchOptions_Precache, UI_TouchOptions_Menu );`
pub const MENU_TOUCH_OPTIONS: MenuEntry = MenuEntry {
    cmd: "menu_touchoptions",
    precache: ui_touch_options_precache,
    show: ui_touch_options_menu,
};

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashMap, HashSet};

    /// Моделирующий движок хост. `client_cmd` исполняет простые
    /// `touch_* <float>` / `m_ignore <float>` команды и `touch_writeconfig`
    /// (при `writeconfig_creates` — файл текущего `touch_config_file`
    /// появляется, как после настоящей записи конфигурации).
    #[derive(Debug)]
    struct MockHost {
        files_presets: Vec<String>,
        files_profiles: Vec<String>,
        existing: HashSet<String>,
        floats: HashMap<String, f32>,
        strings: HashMap<String, String>,
        writeconfig_creates: bool,
        calls: Vec<String>,
    }

    impl Default for MockHost {
        fn default() -> Self {
            let mut strings = HashMap::new();
            strings.insert("touch_config_file".to_owned(), "touch.cfg".to_owned());
            Self {
                files_presets: Vec::new(),
                files_profiles: Vec::new(),
                existing: HashSet::new(),
                floats: HashMap::new(),
                strings,
                writeconfig_creates: true,
                calls: Vec::new(),
            }
        }
    }

    impl MockHost {
        fn new_presets_profiles() -> Self {
            let mut h = Self::default();
            h.files_presets = vec![
                "touch_presets/alpha.cfg".to_owned(),
                "touch_presets/beta.cfg".to_owned(),
            ];
            h.files_profiles = vec![
                "touch_profiles/foo.cfg".to_owned(),
                "touch_profiles/bar.cfg".to_owned(),
            ];
            h.floats.insert("touch_yaw".to_owned(), 120.0);
            h.floats.insert("touch_pitch".to_owned(), 90.0);
            h.floats.insert("touch_sidezone".to_owned(), 0.06);
            h.floats.insert("touch_forwardzone".to_owned(), 0.06);
            h.floats.insert("touch_grid_count".to_owned(), 42.0);
            h.floats.insert("touch_grid_enable".to_owned(), 1.0);
            h.floats.insert("touch_enable".to_owned(), 1.0);
            h.floats.insert("touch_pow_factor".to_owned(), 1.3);
            h.floats.insert("touch_pow_mult".to_owned(), 400.0);
            h
        }
        fn has(&self, needle: &str) -> bool {
            self.calls.iter().any(|c| c.contains(needle))
        }
        fn clear_calls(&mut self) {
            self.calls.clear();
        }
    }

    impl TouchOptionsHost for MockHost {
        fn get_files_list(&mut self, pattern: &str, search_path: bool) -> Vec<String> {
            self.calls
                .push(format!("get_files_list:{pattern}:{}", search_path as i32));
            match pattern {
                "touch_presets/*.cfg" => self.files_presets.clone(),
                "touch_profiles/*.cfg" => self.files_profiles.clone(),
                _ => Vec::new(),
            }
        }
        fn get_cvar_string(&mut self, name: &str) -> String {
            self.calls.push(format!("get_cvar_string:{name}"));
            self.strings.get(name).cloned().unwrap_or_default()
        }
        fn get_cvar_float(&mut self, name: &str) -> f32 {
            self.calls.push(format!("get_cvar_float:{name}"));
            self.floats.get(name).copied().unwrap_or(0.0)
        }
        fn cvar_set_string(&mut self, name: &str, value: &str) {
            self.calls.push(format!("cvar_set_string:{name}={value}"));
            self.strings.insert(name.to_owned(), value.to_owned());
        }
        fn cvar_set_value(&mut self, name: &str, value: f32) {
            self.calls.push(format!("cvar_set_value:{name}={value}"));
            self.floats.insert(name.to_owned(), value);
        }
        fn client_cmd(&mut self, immediate: bool, command: &str) {
            self.calls
                .push(format!("client_cmd:{}:{command:?}", immediate as i32));
            let trimmed = command.trim();
            if trimmed == "touch_writeconfig" && self.writeconfig_creates {
                if let Some(cur) = self.strings.get("touch_config_file").cloned() {
                    self.existing.insert(cur);
                }
            }
            let mut parts = trimmed.split_whitespace();
            if let (Some(var), Some(val)) = (parts.next(), parts.next()) {
                if (var.starts_with("touch_") || var == "m_ignore") && !var.starts_with("touch_delete") {
                    if let Ok(v) = val.parse::<f32>() {
                        self.floats.insert(var.to_owned(), v);
                    }
                }
            }
        }
        fn file_exists(&mut self, filename: &str, search_path: bool) -> bool {
            self.calls
                .push(format!("file_exists:{filename}:{}", search_path as i32));
            self.existing.contains(filename)
        }
        fn pic_load(&mut self, path: &str) {
            self.calls.push(format!("pic_load:{path}"));
        }
    }

    fn initialized() -> (CMenuTouchOptions, MockHost) {
        let mut host = MockHost::new_presets_profiles();
        let mut opts = CMenuTouchOptions::new();
        opts.init(&mut host);
        (opts, host)
    }

    fn descs(model: &CProfiliesListModel) -> Vec<&str> {
        (0..model.get_rows())
            .map(|i| model.get_text(i))
            .collect::<Vec<_>>()
    }

    #[test]
    fn ctor_defaults() {
        let opts = CMenuTouchOptions::new();
        assert_eq!(opts.name, "CMenuTouchOptions");
        assert!(!opts.was_init());
        assert!(!opts.is_shown());
        assert!(opts.items().is_empty());
        assert_eq!(opts.banner.sz_pic, "");
        assert_eq!(opts.model.profile_desc.len(), UI_MAXGAMES);
        assert_eq!(opts.model.m_i_count, 0);
        assert_eq!(opts.model.m_i_offset, 95);
        assert_eq!(opts.profilename.i_max_length, 0);
        assert!(opts.msg_box.b_auto_hide);
        assert_eq!(opts.msg_box.on_positive, None);
    }

    #[test]
    fn model_update_with_presets_and_profiles() {
        let mut host = MockHost::new_presets_profiles();
        host.strings
            .insert("touch_config_file".to_owned(), "touch_profiles/bar.cfg".to_owned());
        let mut model = CProfiliesListModel::new();
        model.update(&mut host);
        assert_eq!(
            descs(&model),
            vec!["Presets:", "alpha", "beta", "Profiles:", "default", "foo", "bar"]
        );
        assert_eq!(model.first_profile, 4);
        assert_eq!(model.i_highlight, 6); // полный путь bar.cfg == curprofile
        assert_eq!(model.get_rows(), 7);
        assert_eq!(model.get_text(-1), "");
        assert_eq!(model.get_text(1024), "");
        // Порядок GetFilesList как в C.
        let list_calls: Vec<&String> = host
            .calls
            .iter()
            .filter(|c| c.starts_with("get_files_list:"))
            .collect();
        assert_eq!(list_calls.len(), 2);
        assert!(list_calls[0].contains("touch_presets/*.cfg:1"));
        assert!(list_calls[1].contains("touch_profiles/*.cfg:1"));
    }

    #[test]
    fn model_update_without_presets_overwrites_presets_line() {
        let mut host = MockHost::new_presets_profiles();
        host.files_presets.clear();
        host.existing.insert("touch.cfg".to_owned());
        // curprofile не совпадает ни с одним файлом -> highlight на default.
        let mut model = CProfiliesListModel::new();
        model.update(&mut host);
        assert_eq!(descs(&model), vec!["Profiles:", "default", "foo", "bar"]);
        assert_eq!(model.first_profile, 1);
        assert_eq!(model.i_highlight, 1);
        assert_eq!(model.get_rows(), 4);
    }

    #[test]
    fn model_update_no_files_at_all() {
        let mut host = MockHost::default();
        let mut model = CProfiliesListModel::new();
        model.update(&mut host);
        assert_eq!(descs(&model), vec!["Profiles:", "default"]);
        assert_eq!(model.first_profile, 1);
        assert_eq!(model.i_highlight, 1);
        assert_eq!(model.get_rows(), 2);
    }

    #[test]
    fn com_file_base_matches_utils_cpp() {
        assert_eq!(com_file_base("touch_profiles/foo.cfg"), "foo");
        assert_eq!(com_file_base("foo.cfg"), "foo");
        assert_eq!(com_file_base("foo"), "foo");
        assert_eq!(com_file_base("touch.cfg"), "touch");
        assert_eq!(com_file_base("a/b.c.d"), "b.c");
        assert_eq!(com_file_base("dir\\win.cfg"), "win");
        assert_eq!(com_file_base("a/b/noext"), "noext");
        assert_eq!(com_file_base(""), "");
    }

    #[test]
    fn init_defaults_links_and_items_order() {
        let (opts, host) = initialized();
        assert!(opts.was_init());
        assert_eq!(opts.banner.sz_pic, ART_BANNER);

        // Слайдеры: имена/статусы/setup/линки дословно.
        assert_eq!((opts.look_x.sz_name.as_str(), opts.look_x.core.cvar_name.as_str()), ("Look X", "touch_yaw"));
        assert_eq!(opts.look_x.sz_status_text, "Horizontal look sensitivity");
        assert_eq!((opts.look_x.min_value, opts.look_x.max_value, opts.look_x.range), (50.0, 500.0, 5.0));
        assert_eq!(opts.look_x.cur_value, 120.0);
        assert_eq!(opts.look_x.core.cvar_type, CvarType::Value);
        assert_eq!(opts.look_y.core.cvar_name, "touch_pitch");
        assert_eq!(opts.look_y.cur_value, 90.0);
        assert_eq!(opts.move_x.sz_name, "Side");
        assert_eq!(opts.move_x.core.cvar_name, "touch_sidezone");
        assert_eq!((opts.move_x.min_value, opts.move_x.max_value, opts.move_x.range), (0.02, 1.0, 0.05));
        assert_eq!(opts.move_y.sz_name, "Forward");
        assert_eq!(opts.move_y.core.cvar_name, "touch_forwardzone");

        // Спин gridsize: только szStatusText напрямую, CVAR_VALUE явно.
        assert_eq!(opts.gridsize.sz_status_text, "Set grid size");
        assert_eq!(opts.gridsize.sz_name, "");
        assert_eq!(opts.gridsize.core.cvar_name, "touch_grid_count");
        assert_eq!(opts.gridsize.core.cvar_type, CvarType::Value);
        assert_eq!((opts.gridsize.min_value, opts.gridsize.max_value, opts.gridsize.range), (25.0, 100.0, 5.0));
        assert_eq!(opts.gridsize.cur_value, 42.0);
        assert_eq!(opts.gridsize.display, "42");

        assert_eq!(opts.grid.core.cvar_name, "touch_grid_enable");
        assert!(opts.grid.b_checked);
        assert_eq!(opts.enable.core.cvar_name, "touch_enable");
        assert_eq!(opts.nomouse.core.cvar_name, "m_ignore");
        assert_eq!(opts.acceleration.core.cvar_name, "touch_nonlinear_look");
        assert_eq!(opts.power.core.cvar_name, "touch_pow_factor");
        assert_eq!((opts.power.min_value, opts.power.max_value, opts.power.range), (1.0, 1.7, 0.05));
        assert_eq!(opts.multiplier.core.cvar_name, "touch_pow_mult");
        assert_eq!((opts.multiplier.min_value, opts.multiplier.max_value, opts.multiplier.range), (100.0, 1000.0, 1.0));
        assert_eq!(opts.exponent.core.cvar_name, "touch_exp_mult");
        assert_eq!(opts.exponent.sz_status_text, "Exponent factor, more agressive (touch_exp_mult)");

        // LinkCvar во время _Init читал cvar в исходном порядке; слайдеры и
        // чекбоксы перечитывают движок ещё раз в UpdateEditable (спин — нет,
        // он берёт сохранённое значение), как в оригинале.
        let float_calls: Vec<&String> = host
            .calls
            .iter()
            .filter(|c| c.starts_with("get_cvar_float:"))
            .collect();
        let linked: Vec<&str> = float_calls.iter().map(|c| c.strip_prefix("get_cvar_float:").unwrap()).collect();
        assert_eq!(
            linked,
            vec![
                "touch_yaw", "touch_yaw", "touch_pitch", "touch_pitch",
                "touch_sidezone", "touch_sidezone", "touch_forwardzone", "touch_forwardzone",
                "touch_grid_count", "touch_grid_enable", "touch_grid_enable",
                "touch_enable", "touch_enable", "m_ignore", "m_ignore",
                "touch_nonlinear_look", "touch_nonlinear_look",
                "touch_pow_factor", "touch_pow_factor", "touch_pow_mult", "touch_pow_mult",
                "touch_exp_mult", "touch_exp_mult",
            ]
        );

        // Модель загружена через SetModel, UpdateProfilies с индекса 0 перенёс на 1.
        assert!(opts.profiles.has_model);
        assert!(opts.profiles.on_changed_update_profilies);
        assert_eq!(opts.model.first_profile, 4);
        assert_eq!(opts.profiles.get_current_index(), 1);

        assert_eq!(opts.profilename.sz_name, "New Profile:");
        assert_eq!(opts.profilename.i_max_length, 16);

        // Pic-кнопки.
        assert_eq!(opts.done.sz_name, "Done");
        assert_eq!(opts.done.sz_status_text, "Go back to the Touch Menu");
        assert_eq!(opts.done.pic, ButtonPic::Default(PC_DONE));
        assert_eq!(opts.done.on_released, Some(PicAction::SaveAndPopMenu));
        assert_eq!(opts.reset.pic, ButtonPic::Path("gfx/shell/btn_touch_reset".to_owned()));
        assert_eq!(opts.reset.on_released, Some(PicAction::ResetMsgBox));
        assert_eq!(opts.remove.pic, ButtonPic::Default(PC_DELETE));
        assert_eq!(opts.remove.sz_status_text, "Delete saved game");
        assert_eq!(opts.apply.pic, ButtonPic::Default(PC_ACTIVATE));
        assert_eq!(opts.apply.on_released, Some(PicAction::Apply));
        assert_eq!(opts.save.sz_name, "GameUI_Save");
        assert_eq!(opts.save.pic, ButtonPic::Path("gfx/shell/btn_touch_save".to_owned()));

        assert_eq!(opts.msg_box.positive_button_text, "GameUI_OK");
        assert_eq!(opts.msg_box.positive_button_pic, PC_OK);
        assert!(opts.msg_box.linked);

        assert_eq!(
            opts.items(),
            &[
                MenuItem::Background, MenuItem::Banner, MenuItem::Done, MenuItem::LookX,
                MenuItem::LookY, MenuItem::MoveX, MenuItem::MoveY, MenuItem::Reset,
                MenuItem::Profiles, MenuItem::Save, MenuItem::ProfileName, MenuItem::Remove,
                MenuItem::Apply, MenuItem::Grid, MenuItem::GridSize, MenuItem::Enable,
                MenuItem::Nomouse, MenuItem::Acceleration, MenuItem::Power,
                MenuItem::Multiplier, MenuItem::Exponent,
            ]
        );
    }

    #[test]
    fn init_is_idempotent() {
        let (mut opts, mut host) = initialized();
        let n = opts.items().len();
        host.clear_calls();
        opts.init(&mut host);
        assert_eq!(opts.items().len(), n);
        assert!(host.calls.is_empty());
    }

    #[test]
    fn vid_init_width_1024() {
        let mut opts = CMenuTouchOptions::new();
        opts.vid_init(1024);
        assert_eq!(opts.look_x.coord, (72, 280));
        assert_eq!(opts.look_y.coord, (72, 340));
        assert_eq!(opts.move_x.coord, (72, 400));
        assert_eq!(opts.move_y.coord, (72, 460));
        assert_eq!(opts.gridsize.coord, (72, 580));
        assert_eq!(opts.gridsize.size, (210, 30));
        assert_eq!(opts.grid.coord, (72, 520));
        assert_eq!(opts.done.coord, (72, 680));
        assert_eq!(opts.reset.coord, (72, 630));
        assert_eq!(opts.profiles.coord, (330, 230));
        assert_eq!(opts.profiles.size, (320, 270));
        assert_eq!(opts.profilename.coord, (330, 610));
        assert_eq!(opts.profilename.size, (205, 32));
        assert_eq!(opts.save.coord, (550, 610));
        assert_eq!(opts.remove.coord, (530, 510));
        assert_eq!(opts.remove.size.0, 100);
        assert_eq!(opts.apply.coord, (360, 510));
        assert_eq!(opts.apply.size.0, 120);
        assert_eq!(opts.enable.coord, (680, 255));
        assert_eq!(opts.nomouse.coord, (680, 305));
        assert_eq!(opts.acceleration.coord, (680, 355));
        assert_eq!(opts.power.coord, (680, 455));
        assert_eq!(opts.multiplier.coord, (680, 555));
        assert_eq!(opts.exponent.coord, (680, 655));
    }

    #[test]
    fn vid_init_scales_with_ui_width() {
        let mut opts = CMenuTouchOptions::new();
        opts.vid_init(1280); // profile_w = 576, other_x = 936
        assert_eq!(opts.profiles.size, (576, 270));
        assert_eq!(opts.remove.coord, (786, 510));
        assert_eq!(opts.enable.coord, (936, 255));
        assert_eq!(opts.exponent.coord, (936, 655));
        assert_eq!(opts.look_x.coord, (72, 280));
    }

    #[test]
    fn save_and_pop_menu_writes_cvars_in_c_order_then_hides() {
        let (mut opts, mut host) = initialized();
        opts.show();
        opts.grid.core.value = 1.0;
        opts.gridsize.core.value = 50.0;
        opts.look_x.core.value = 120.0;
        opts.look_y.core.value = 90.0;
        opts.move_x.core.value = 0.06;
        opts.move_y.core.value = 0.07;
        opts.enable.core.value = 1.0;
        opts.nomouse.core.value = 0.0;
        opts.acceleration.core.value = 1.0;
        opts.power.core.value = 1.3;
        opts.multiplier.core.value = 400.0;
        opts.exponent.core.value = 5.0;
        host.clear_calls();
        opts.save_and_pop_menu(&mut host);
        let writes: Vec<&String> = host
            .calls
            .iter()
            .filter(|c| c.starts_with("cvar_set_value:"))
            .collect();
        assert_eq!(
            writes,
            vec![
                "cvar_set_value:touch_grid_enable=1",
                "cvar_set_value:touch_grid_count=50",
                "cvar_set_value:touch_yaw=120",
                "cvar_set_value:touch_pitch=90",
                "cvar_set_value:touch_sidezone=0.06",
                "cvar_set_value:touch_forwardzone=0.07",
                "cvar_set_value:touch_enable=1",
                "cvar_set_value:m_ignore=0",
                "cvar_set_value:touch_nonlinear_look=1",
                "cvar_set_value:touch_pow_factor=1.3",
                "cvar_set_value:touch_pow_mult=400",
                "cvar_set_value:touch_exp_mult=5",
            ]
        );
        assert!(!opts.is_shown());
    }

    #[test]
    fn get_config_refreshes_sliders_and_checkboxes_from_engine() {
        let (mut opts, mut host) = initialized();
        host.floats.insert("touch_yaw".to_owned(), 222.0);
        host.floats.insert("touch_grid_enable".to_owned(), 0.0);
        host.floats.insert("touch_grid_count".to_owned(), 77.0);
        host.clear_calls();
        opts.get_config(&mut host);
        // Слайдер/чекбокс перечитывают движок в UpdateEditable.
        assert_eq!(opts.look_x.cur_value, 222.0);
        assert!(!opts.grid.b_checked);
        // Спин — от сохранённого m_flValue (42 при LinkCvar), как в C:
        // внешнее изменение cvar GetConfig не подхватывает.
        assert_eq!(opts.gridsize.cur_value, 42.0);
        // Порядок UpdateEditable как в C: grid, gridsize(без чтения), lookX...
        let reads: Vec<&String> = host
            .calls
            .iter()
            .filter(|c| c.starts_with("get_cvar_float:"))
            .collect();
        assert_eq!(reads[0], "get_cvar_float:touch_grid_enable");
        assert_eq!(reads[1], "get_cvar_float:touch_yaw");
    }

    #[test]
    fn reset_buttons_cb_sends_ten_commands_then_get_config() {
        let (mut opts, mut host) = initialized();
        host.clear_calls();
        opts.reset_buttons_cb(&mut host);
        let cmds: Vec<&String> = host
            .calls
            .iter()
            .filter(|c| c.starts_with("client_cmd:"))
            .collect();
        assert_eq!(cmds.len(), 10);
        assert!(cmds[0].contains("client_cmd:0:\"touch_pitch 90\\n\""));
        assert!(cmds[1].contains("touch_yaw 120"));
        assert!(cmds[2].contains("touch_forwardzone 0.06"));
        assert!(cmds[3].contains("touch_sidezone 0.06"));
        assert!(cmds[4].contains("touch_grid 1"));
        assert!(cmds[5].contains("touch_grid_count 50"));
        assert!(cmds[6].contains("touch_nonlinear_look 0"));
        assert!(cmds[7].contains("touch_pow_factor 1.3"));
        assert!(cmds[8].contains("touch_pow_mult 400"));
        assert!(cmds[9].contains("client_cmd:1:\"touch_exp_mult 0\\n\""));
        // GetConfig после команд: слайдеры подхватили новые значения движка.
        assert_eq!(opts.look_y.cur_value, 90.0); // touch_pitch
        assert_eq!(opts.look_x.cur_value, 120.0); // touch_yaw
        assert_eq!(opts.move_y.cur_value, 0.06); // touch_forwardzone
        assert_eq!(opts.move_x.cur_value, 0.06); // touch_sidezone
        assert!(opts.grid.b_checked); // touch_grid 1 -> touch_grid_enable не тронут, был 1
    }

    #[test]
    fn reset_and_delete_msg_boxes_then_fire_positive() {
        let (mut opts, mut host) = initialized();
        opts.reset_msg_box();
        assert_eq!(opts.msg_box.message, "Reset sensitivity options?");
        assert_eq!(opts.msg_box.on_positive, Some(PositiveAction::ResetButtons));
        assert!(opts.msg_box.open);
        host.clear_calls();
        opts.msg_box_fire_positive(&mut host);
        assert!(!opts.msg_box.open); // bAutoHide: сначала Hide
        assert!(host.has("touch_pitch 90"));

        // Delete: индекс 0 (после init =1) <= firstProfile(4) -> cb no-op.
        opts.profiles_set_current_index(5); // foo, > first
        opts.delete_msg_box();
        assert_eq!(opts.msg_box.message, "Delete selected profile?");
        assert_eq!(opts.msg_box.on_positive, Some(PositiveAction::DeleteProfile));
        host.clear_calls();
        opts.msg_box_fire_positive(&mut host);
        assert!(host.has("touch_deleteprofile \\\"foo\\\""));
    }

    #[test]
    fn update_profilies_graying_and_header_skip() {
        let (mut opts, mut host) = initialized();
        // curprofile = touch.cfg -> filebase "touch"; ни один desc не равен.
        // idx = Profiles: header (first-1 = 3) -> индекс станет 4, apply не серая.
        opts.profiles_set_current_index(3);
        opts.update_profilies(&mut host);
        assert_eq!(opts.profiles.get_current_index(), 4);
        assert!(!opts.apply.is_grayed());
        assert!(opts.remove.is_grayed());

        // idx > first, не текущий -> remove активна, apply активна.
        opts.profiles_set_current_index(5); // foo
        opts.update_profilies(&mut host);
        assert!(!opts.remove.is_grayed());
        assert!(!opts.apply.is_grayed());

        // Текущий профиль: cvar указывает на foo.cfg -> apply серая, remove серая.
        host.strings
            .insert("touch_config_file".to_owned(), "touch_profiles/foo.cfg".to_owned());
        opts.update_profilies(&mut host);
        assert!(opts.apply.is_grayed());
        assert!(opts.remove.is_grayed());
        assert_eq!(opts.apply.flags & QMF_GRAYED, QMF_GRAYED);
    }

    #[test]
    fn apply_preset_execs_and_picks_new_name() {
        let (mut opts, mut host) = initialized();
        host.existing.insert("touch.cfg".to_owned());
        opts.profiles_set_current_index(1); // alpha preset, firstProfile=4
        host.clear_calls();
        opts.apply(&mut host);
        assert!(host.has("client_cmd:1:\"exec \\\"touch_presets/alpha\\\"\\n\""));
        // Цикл: touch.cfg существует -> touch (new).cfg не существует -> стоп,
        // writeconfig создаёт файл, финальная проверка проходит без reset.
        assert!(host.has("cvar_set_string:touch_config_file=touch_profiles/touch (new).cfg"));
        assert!(host.has("client_cmd:1:\"touch_writeconfig\\n\""));
        assert_eq!(
            host.strings.get("touch_config_file").unwrap(),
            "touch_profiles/touch (new).cfg"
        );
        assert_eq!(opts.profiles.get_current_index(), 1); // индекс пресета не сброшен
        // GetConfig вызван в конце (чтения cvar есть).
        assert!(host.has("get_cvar_float:touch_yaw"));
    }

    #[test]
    fn apply_default_and_profile_and_header() {
        let (mut opts, mut host) = initialized();
        host.existing.insert("touch.cfg".to_owned());

        // default (idx == firstProfile)
        opts.profiles_set_current_index(4);
        host.clear_calls();
        opts.apply(&mut host);
        assert!(host.has("exec touch.cfg\\n"));
        assert!(host.has("touch_writeconfig"));

        // profile (idx > firstProfile): filebase без расширения, как в C.
        opts.profiles_set_current_index(6); // bar
        host.clear_calls();
        opts.apply(&mut host);
        assert!(host.has("exec \\\"touch_profiles/bar\\\"\\n"));

        // header Profiles: (idx == firstProfile-1) — exec нет, только writeconfig.
        opts.profiles_set_current_index(3);
        host.clear_calls();
        opts.apply(&mut host);
        assert!(!host.has("exec"));
        assert!(host.has("touch_writeconfig"));

        // idx == 0 (Presets:) — тоже без exec.
        opts.profiles_set_current_index(0);
        host.clear_calls();
        opts.apply(&mut host);
        assert!(!host.has("exec"));
    }

    #[test]
    fn apply_failed_writeconfig_resets_to_default() {
        let (mut opts, mut host) = initialized();
        host.writeconfig_creates = false;
        host.existing.clear(); // touch.cfg не существует как файл
        opts.profiles_set_current_index(4); // default
        host.clear_calls();
        opts.apply(&mut host);
        assert!(host.has("exec touch.cfg\\n"));
        assert!(host.has("cvar_set_string:touch_config_file=touch.cfg"));
        assert_eq!(opts.profiles.get_current_index(), opts.model.first_profile);
    }

    #[test]
    fn save_with_name_and_without_name() {
        let (mut opts, mut host) = initialized();
        opts.profilename.set_buffer("myprof");
        host.clear_calls();
        opts.save(&mut host);
        assert!(host.has("cvar_set_string:touch_config_file=touch_profiles/myprof.cfg"));
        assert!(host.has("client_cmd:1:\"touch_writeconfig\\n\""));
        assert_eq!(opts.profilename.get_buffer(), ""); // Clear() в конце Save
        assert!(host.has("get_files_list:touch_presets/*.cfg:1")); // model.Update()

        // Пустое имя: cvar не трогаем, но writeconfig всё равно идёт.
        host.strings
            .insert("touch_config_file".to_owned(), "keep.cfg".to_owned());
        host.clear_calls();
        opts.save(&mut host);
        assert!(!host.has("cvar_set_string:touch_config_file"));
        assert_eq!(host.strings.get("touch_config_file").unwrap(), "keep.cfg");
        assert!(host.has("touch_writeconfig"));
    }

    #[test]
    fn delete_profile_cb_guard_and_command() {
        let (mut opts, mut host) = initialized();
        // idx <= firstProfile -> return без единого вызова движка.
        opts.profiles_set_current_index(opts.model.first_profile);
        host.clear_calls();
        opts.delete_profile_cb(&mut host);
        assert!(host.calls.is_empty());

        opts.profiles_set_current_index(6); // bar
        host.clear_calls();
        opts.delete_profile_cb(&mut host);
        assert!(host.has("client_cmd:1:\"touch_deleteprofile \\\"bar\\\"\\n\""));
        assert!(host.has("get_files_list:touch_profiles/*.cfg:1")); // model.Update()
        // UpdateProfilies в C после удаления не зовётся — get_cvar_string
        // от UpdateProfilies был бы после команды; чтения cvar-файла от
        // model.Update достаточно, отдельной проверки не делаем.
    }

    #[test]
    fn field_buffer_and_clear() {
        let mut f = CMenuField::new();
        f.set_buffer("hello");
        assert_eq!(f.get_buffer(), "hello");
        assert_eq!(f.i_cursor, 5);
        f.clear();
        assert_eq!(f.get_buffer(), "");
        assert_eq!(f.i_cursor, 0);
        assert_eq!(f.i_scroll, 0);
    }

    #[test]
    fn activate_dispatches_pic_actions() {
        let (mut opts, mut host) = initialized();
        opts.activate(PicAction::ResetMsgBox, &mut host);
        assert!(opts.msg_box.open);
        opts.activate(PicAction::DeleteMsgBox, &mut host);
        assert_eq!(opts.msg_box.on_positive, Some(PositiveAction::DeleteProfile));
        opts.show();
        opts.activate(PicAction::SaveAndPopMenu, &mut host);
        assert!(!opts.is_shown());
    }

    #[test]
    fn precache_and_menu_entry() {
        let mut host = MockHost::default();
        ui_touch_options_precache(&mut host);
        assert_eq!(host.calls, vec![format!("pic_load:{ART_BANNER}")]);
        assert_eq!(MENU_TOUCH_OPTIONS.cmd, "menu_touchoptions");
        let mut opts = CMenuTouchOptions::new();
        (MENU_TOUCH_OPTIONS.show)(&mut opts);
        assert!(opts.is_shown());
    }

    #[test]
    fn constants_match_cpp_headers() {
        assert_eq!(ART_BANNER, "gfx/shell/head_touch_options");
        assert_eq!(UI_MAXGAMES, 1024);
        assert_eq!(CS_SIZE, 64);
        assert_eq!(PROFILE_DESC_SIZE, 95);
        assert_eq!(UI_MAX_FIELD_LINE, 256);
        assert_eq!(QMF_GRAYED, 1 << 1);
        assert_eq!((PC_DONE, PC_OK, PC_DELETE, PC_ACTIVATE), (19, 22, 27, 63));
    }

    #[test]
    fn slider_set_current_value_clamps_like_header() {
        let mut s = CMenuSlider::new();
        s.setup(50.0, 500.0, 5.0);
        s.set_current_value(10.0);
        assert_eq!(s.cur_value, 50.0);
        s.set_current_value(9999.0);
        assert_eq!(s.cur_value, 500.0);
        s.set_current_value(120.0);
        assert_eq!(s.get_current_value(), 120.0);
    }
}
