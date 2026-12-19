//! Порт `xash3d/mainui/controls/Editable.{h,cpp}` (95 + 153 строки):
//! `CMenuEditable` — базовая привязка контрола к cvar движка.
//!
//! Это НЕ текстовый редактор: курсора/редактирования текста в исходнике нет
//! (курсор — у производных классов типа TextBox). Здесь только синхронизация
//! «движок <-> внутреннее значение контрола»:
//! - `LinkCvar(name, type)` — привязка + принудительное первичное чтение;
//! - `UpdateCvar()` — перечитать из движка, если изменилось (или force);
//! - `SetCvarString/Value` — поменять внутреннее значение (+`onCvarChange`,
//!   + запись в движок при `bUpdateImmediately`);
//! - `SetOriginalString/Value` — запомнить «эталон» от движка (ставит и
//!   текущее значение, и оригинальное);
//! - `ResetCvar()` — откат к эталону; `DiscardChanges()` = Reset + Write;
//! - `WriteCvar()` — отправить в движок (`onCvarWrite` перекрывает).
//!
//! Зависимости от движка (`EngFuncs::GetCvarString/GetCvarFloat/
//! CvarSetString/CvarSetValue`) вынесены в локальный трейт [`CvarEngine`],
//! движок передаётся параметром каждой операции.
//!
//! Отличия от C++ (семантика сохранена, детали — в `SUMMARY.md`):

//! - `CEventCallback` (указатель + `pExtra` + командные/IH-формы) сведён к
//!   `Box<dyn FnMut(&mut MenuEditable)>` (dedup с портом EventSystem,
//!   W3-B136); чистое виртуальное `UpdateEditable()` заменено полем
//!   `on_update_editable` (+ трейт [`EditableDerived`] и сеттер
//!   [`MenuEditable::set_derived`]).
//! - Базовый класс `CMenuBaseItem` — минимальная dedup-заглушка
//!   [`CMenuBaseItem`], вложена полем `base` (реальная — `controls/BaseItem.h`).
//! - `m_szString[CS_SIZE]`/`m_szOriginalString[CS_SIZE]` → `String`,
//!   обрезанная до `CS_SIZE-1` байт (NUL в C). Обрезка — по границе символа
//!   UTF-8 (C резала по байтам); проверка `string != m_szString` в C —
//!   сравнение указателей (практически всегда true), в Rust — по содержимому,
//!   что наблюдаемо эквивалентно (копирование того же текста — no-op).
//! - `m_szCvarName` (`const char*`, заимствованный) → `Option<String>`
//!   (owned clone). `None` ≡ NULL-указатель: `Reload()` при `None` no-op,
//!   а вызовы движка с отсутствующим именем идут с `""` (в C движку
//!   ушёл бы NULL — UB-угол).
//! - `bUpdateImmediately` в C++ нигде не инициализируется (неопределённое
//!   значение); здесь — `false` по умолчанию.
//! - Приватный `LinkCvar(name)` базового класса: `assert(("..."))` в C++ —
//!   указатель на литерал (всегда ненулевой), т.е. всегда true, тело пусто.
//!   В Rust — [`MenuEditable::link_cvar_name_only`]: no-op.
//! - `DECLARE_EVENT_TO_ITEM_METHOD(...)` (статики `WriteCvarCb` и т.д. с
//!   сигнатурой `(pSelf, pExtra)`) → свободные функции
//!   [`write_cvar_cb`]/[`discard_changes_cb`]/[`reset_cvar_cb`]/
//!   [`update_cvar_cb`]; движок вместо `pExtra`.

/// integrator: dedup with `mainui/Utils.h` — C: `#define CS_SIZE 64`.
pub const CS_SIZE: usize = 64;

/// Тип cvar контрола. C: `enum cvarType_e { CVAR_STRING = 0, CVAR_VALUE }`
/// (Editable.h:34-38); дефолт (`m_eType()` value-init) — `CVAR_STRING`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum CvarType {
    CvarString = 0,
    CvarValue = 1,
}

impl Default for CvarType {
    fn default() -> Self {
        CvarType::CvarString
    }
}

/// integrator: dedup — C-имя варианта `CVAR_STRING`.
pub const CVAR_STRING: CvarType = CvarType::CvarString;
/// integrator: dedup — C-имя варианта `CVAR_VALUE`.
pub const CVAR_VALUE: CvarType = CvarType::CvarValue;

// =====================================================================
// dedup: минимальные зависимости (интегратор сводит с каноническими)
// =====================================================================

/// dedup: минимальный `CMenuBaseItem` (реальный — `controls/BaseItem.h`,
/// порт — отдельный батч). `CMenuEditable` от него наследуется, но своих
/// полей базы не использует; здесь — пустой композитный якорь.
#[derive(Debug, Clone, Copy, Default)]
pub struct CMenuBaseItem {
    _private: (),
}

impl CMenuBaseItem {
    pub fn new() -> Self {
        Self { _private: () }
    }
}

/// Локальный трейт движка cvar (stub-интерфейс интеграции):
/// `EngFuncs::GetCvarString/GetCvarFloat/CvarSetString/CvarSetValue`.
pub trait CvarEngine {
    /// `EngFuncs::GetCvarString(name)`.
    fn get_cvar_string(&mut self, name: &str) -> String;
    /// `EngFuncs::GetCvarFloat(name)`.
    fn get_cvar_float(&mut self, name: &str) -> f32;
    /// `EngFuncs::CvarSetString(name, value)`.
    fn set_cvar_string(&mut self, name: &str, value: &str);
    /// `EngFuncs::CvarSetValue(name, value)`.
    fn set_cvar_value(&mut self, name: &str, value: f32);
}

/// Пустой движок: чтения — `""`/`0.0`, записи теряются.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoopCvarEngine;

impl CvarEngine for NoopCvarEngine {
    fn get_cvar_string(&mut self, _name: &str) -> String {
        String::new()
    }
    fn get_cvar_float(&mut self, _name: &str) -> f32 {
        0.0
    }
    fn set_cvar_string(&mut self, _name: &str, _value: &str) {}
    fn set_cvar_value(&mut self, _name: &str, _value: f32) {}
}

/// integrator: dedup with `CEventCallback` (`mainui/EventSystem.h`, порт
/// W3-B136). Минимальная форма: колбэк получает только сам контрол
/// (`pExtra`, командные и IH-формы C++ здесь не воспроизводятся).
/// `None` ≡ пустой `CEventCallback` (`operator bool` == false).
pub type EditableCallback = Box<dyn FnMut(&mut MenuEditable)>;

/// Производный класс в C++ переопределяет чисто виртуальный
/// `UpdateEditable()`. В Rust это трейт; экземпляр ставится через
/// [`MenuEditable::set_derived`] (или поле `on_update_editable` напрямую).
pub trait EditableDerived {
    /// C: `virtual void UpdateEditable() = 0;`
    fn update_editable(&mut self, item: &mut MenuEditable);
}

/// `Q_strncpy(dst, src, CS_SIZE)` + `dst[CS_SIZE-1] = 0`: не более
/// `CS_SIZE-1` байт, обрезка по границе символа (отличие от C — см. шапку).
fn truncate_cs(s: &str) -> String {
    let max = CS_SIZE - 1;
    if s.len() <= max {
        return s.to_owned();
    }
    let mut end = max;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    s[..end].to_owned()
}

// =====================================================================
// CMenuEditable
// =====================================================================

/// Порт `CMenuEditable` (наследник `CMenuBaseItem`, здесь — поле `base`).
pub struct MenuEditable {
    /// dedup: база `CMenuBaseItem` (см. [`CMenuBaseItem`]).
    pub base: CMenuBaseItem,

    /// C: `CEventCallback onCvarWrite` — вызван при финальной записи;
    /// если задан, движок в `WriteCvar` не трогается.
    pub on_cvar_write: Option<EditableCallback>,
    /// C: `CEventCallback onCvarChange` — вызван при любом изменении
    /// внутреннего значения (`SetCvarString`/`SetCvarValue` и через них).
    pub on_cvar_change: Option<EditableCallback>,
    /// C: `CEventCallback onCvarGet` — если задан, `UpdateCvar` зовёт его
    /// вместо чтения движка и НЕ вызывает `UpdateEditable` (FIXME в C++:
    /// «add return values to events»).
    pub on_cvar_get: Option<EditableCallback>,

    /// Аналог чисто виртуального `UpdateEditable()`: no-op, пока производный
    /// класс не поставит свой хук (поле или [`MenuEditable::set_derived`]).
    pub on_update_editable: Option<EditableCallback>,

    /// C: `bool bUpdateImmediately` — писать в движок сразу при
    /// `SetCvarString/Value`. В C++ поле не инициализировано; здесь false.
    pub b_update_immediately: bool,

    // protected в C++ (m_szCvarName / m_eType / m_bForceUpdate / буферы / float)
    cvar_name: Option<String>,
    cvar_type: CvarType,
    force_update: bool,
    sz_string: String,
    sz_original_string: String,
    fl_value: f32,
    fl_original_value: f32,
}

impl Default for MenuEditable {
    fn default() -> Self {
        Self::new()
    }
}

impl MenuEditable {
    /// C: конструктор (все поля value-init/0, колбэки пусты).
    pub fn new() -> Self {
        Self {
            base: CMenuBaseItem::new(),
            on_cvar_write: None,
            on_cvar_change: None,
            on_cvar_get: None,
            on_update_editable: None,
            b_update_immediately: false,
            cvar_name: None,
            cvar_type: CvarType::CvarString,
            force_update: false,
            sz_string: String::new(),
            sz_original_string: String::new(),
            fl_value: 0.0,
            fl_original_value: 0.0,
        }
    }

    /// Поставить производный объект (аналог переопределения `UpdateEditable`).
    pub fn set_derived<D>(&mut self, mut derived: D)
    where
        D: EditableDerived + 'static,
    {
        self.on_update_editable =
            Some(Box::new(move |item: &mut MenuEditable| derived.update_editable(item)));
    }

    // -- getters (Editable.h:44-47; NULL-name → None вместо *const c_char) --

    /// C: `CvarName()` (`m_szCvarName`, NULL до `LinkCvar`).
    pub fn cvar_name(&self) -> Option<&str> {
        self.cvar_name.as_deref()
    }
    /// C: `CvarValue()`.
    pub fn cvar_value(&self) -> f32 {
        self.fl_value
    }
    /// C: `CvarString()`.
    pub fn cvar_string(&self) -> &str {
        &self.sz_string
    }
    /// C: `CvarType()`.
    pub fn cvar_type(&self) -> CvarType {
        self.cvar_type
    }
    /// `m_szOriginalString` (protected в C++ — здесь публичный геттер,
    /// производность в Rust заменена композицией/колбэками).
    pub fn original_string(&self) -> &str {
        &self.sz_original_string
    }
    /// `m_flOriginalValue` (protected в C++ — здесь публичный геттер).
    pub fn original_value(&self) -> f32 {
        self.fl_original_value
    }

    /// Имя для движка; отсутствующее имя — `""` (в C ушёл бы NULL).
    fn engine_cvar_name(&self) -> &str {
        self.cvar_name.as_deref().unwrap_or("")
    }

    // -- колбэки: слот временно вынимается, чтобы передать &mut self --

    fn fire_change(&mut self) {
        if let Some(mut cb) = self.on_cvar_change.take() {
            cb(self);
            self.on_cvar_change = Some(cb);
        }
    }

    fn fire_update_editable(&mut self) {
        if let Some(mut cb) = self.on_update_editable.take() {
            cb(self);
            self.on_update_editable = Some(cb);
        }
    }

    // -- setup / lifecycle --

    /// C: `LinkCvar(name, type)` — сохранить имя/тип, force-read из движка.
    /// `m_bForceUpdate` сбрасывается после `UpdateCvar` (внутри не сбрасывается).
    pub fn link_cvar(&mut self, name: &str, ty: CvarType, engine: &mut dyn CvarEngine) {
        self.cvar_name = Some(name.to_owned());
        self.cvar_type = ty;
        self.force_update = true;
        self.update_cvar(engine);
        self.force_update = false;
    }

    /// C: приватный виртуальный `LinkCvar(name)` — шорткат производных
    /// однотипных контролов. Базовая реализация пуста: тело —
    /// `assert(("Derivative class does not implement..."))`, где аргумент —
    /// указатель на строковый литерал (всегда истинно). No-op.
    pub fn link_cvar_name_only(&mut self, _name: &str) {}

    /// C: `Reload()` — если имя задано, перечитать cvar из движка.
    /// Пустая строка `""` — заданное имя (в C ненулевой указатель).
    pub fn reload(&mut self, engine: &mut dyn CvarEngine) {
        if self.cvar_name.is_some() {
            self.update_cvar(engine);
        }
    }

    // -- setters внутреннего значения --

    /// C: `SetCvarValue(value)` — значение; всегда `onCvarChange`;
    /// при `bUpdateImmediately` — сразу `WriteCvar`. В движок сам не пишет
    /// (кроме immediate-пути).
    pub fn set_cvar_value(&mut self, value: f32, engine: &mut dyn CvarEngine) {
        self.fl_value = value;
        self.fire_change();
        if self.b_update_immediately {
            self.write_cvar(engine);
        }
    }

    /// C: `SetCvarString(string)` — если строка изменилась, скопировать
    /// (обрезка CS_SIZE); `onCvarChange` — безусловно; immediate → Write.
    pub fn set_cvar_string(&mut self, string: &str, engine: &mut dyn CvarEngine) {
        if string != self.sz_string {
            self.sz_string = truncate_cs(string);
        }
        self.fire_change();
        if self.b_update_immediately {
            self.write_cvar(engine);
        }
    }

    /// C: `SetOriginalString(psz)` — текущая строка = новая (обрезка),
    /// эталон = текущая, затем `SetCvarString(эталон)` (поэтому ещё раз
    /// `onCvarChange`/+immediate-write, несмотря на равенство строк).
    pub fn set_original_string(&mut self, psz: &str, engine: &mut dyn CvarEngine) {
        self.sz_string = truncate_cs(psz);
        self.sz_original_string = truncate_cs(&self.sz_string.clone());
        let original = self.sz_original_string.clone();
        self.set_cvar_string(&original, engine);
    }

    /// C: `SetOriginalValue(val)` — текущее = эталон = val, затем
    /// `SetCvarValue(эталон)` (всегда `onCvarChange`).
    pub fn set_original_value(&mut self, val: f32, engine: &mut dyn CvarEngine) {
        self.fl_value = val;
        self.fl_original_value = val;
        self.set_cvar_value(self.fl_original_value, engine);
    }

    // -- синхронизация с движком --

    /// C: `UpdateCvar()` — при заданном `onCvarGet` зовёт только его
    /// (`haveUpdate` форсится в false); иначе читает движок по типу и при
    /// force/расхождении ставит эталон (через `SetOriginal*`) и помечает
    /// haveUpdate. В конце, если haveUpdate, — `UpdateEditable()`.
    /// `m_bForceUpdate` здесь НЕ сбрасывается (только в `LinkCvar`).
    pub fn update_cvar(&mut self, engine: &mut dyn CvarEngine) {
        let mut have_update = self.force_update;

        if self.on_cvar_get.is_some() {
            if let Some(mut cb) = self.on_cvar_get.take() {
                cb(self);
                self.on_cvar_get = Some(cb);
            }
            have_update = false; // FIXME в C++: add return values to events
        } else {
            match self.cvar_type {
                CvarType::CvarString => {
                    let name = self.engine_cvar_name().to_owned();
                    let s = engine.get_cvar_string(&name);
                    if self.force_update || self.sz_original_string != s {
                        self.set_original_string(&s, engine);
                        have_update = true;
                    }
                }
                CvarType::CvarValue => {
                    let name = self.engine_cvar_name().to_owned();
                    let val = engine.get_cvar_float(&name);
                    if self.force_update || self.fl_original_value != val {
                        self.set_original_value(val, engine);
                        have_update = true;
                    }
                }
            }
        }

        if have_update {
            self.fire_update_editable();
        }
    }

    /// C: `ResetCvar()` — откат внутреннего значения к эталону
    /// (`onCvarChange`, immediate-write как обычно).
    pub fn reset_cvar(&mut self, engine: &mut dyn CvarEngine) {
        match self.cvar_type {
            CvarType::CvarString => {
                let original = self.sz_original_string.clone();
                self.set_cvar_string(&original, engine);
            }
            CvarType::CvarValue => {
                self.set_cvar_value(self.fl_original_value, engine);
            }
        }
    }

    /// C: `DiscardChanges()` — `ResetCvar()` + безусловный `WriteCvar()`.
    pub fn discard_changes(&mut self, engine: &mut dyn CvarEngine) {
        self.reset_cvar(engine);
        self.write_cvar(engine);
    }

    /// C: `WriteCvar()` — заданный `onCvarWrite` полностью перехватывает
    /// запись (движок не трогается); иначе пишет по типу в движок.
    pub fn write_cvar(&mut self, engine: &mut dyn CvarEngine) {
        if self.on_cvar_write.is_some() {
            if let Some(mut cb) = self.on_cvar_write.take() {
                cb(self);
                self.on_cvar_write = Some(cb);
            }
            return;
        }
        let name = self.engine_cvar_name().to_owned();
        match self.cvar_type {
            CvarType::CvarString => {
                let value = self.sz_string.clone();
                engine.set_cvar_string(&name, &value);
            }
            CvarType::CvarValue => {
                engine.set_cvar_value(&name, self.fl_value);
            }
        }
    }
}

// =====================================================================
// DECLARE_EVENT_TO_ITEM_METHOD (Editable.h:74-77): статики `*Cb`,
// зовут метод на элементе. В C++ сигнатура (pSelf, pExtra); здесь
// второй параметр — движок. integrator: dedup с EventSystem (W3-B136).
// =====================================================================

/// C: `WriteCvarCb(pSelf, _)` → `WriteCvar()`.
pub fn write_cvar_cb(item: &mut MenuEditable, engine: &mut dyn CvarEngine) {
    item.write_cvar(engine);
}

/// C: `DiscardChangesCb(pSelf, _)` → `DiscardChanges()`.
pub fn discard_changes_cb(item: &mut MenuEditable, engine: &mut dyn CvarEngine) {
    item.discard_changes(engine);
}

/// C: `ResetCvarCb(pSelf, _)` → `ResetCvar()`.
pub fn reset_cvar_cb(item: &mut MenuEditable, engine: &mut dyn CvarEngine) {
    item.reset_cvar(engine);
}

/// C: `UpdateCvarCb(pSelf, _)` → `UpdateCvar()`.
pub fn update_cvar_cb(item: &mut MenuEditable, engine: &mut dyn CvarEngine) {
    item.update_cvar(engine);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::collections::HashMap;
    use std::rc::Rc;

    #[derive(Debug, PartialEq)]
    enum Write {
        Str(String, String),
        Val(String, f32),
    }

    #[derive(Default)]
    struct FakeEngine {
        strings: HashMap<String, String>,
        floats: HashMap<String, f32>,
        writes: Vec<Write>,
        reads_string: usize,
        reads_float: usize,
    }

    impl FakeEngine {
        fn new() -> Self {
            Self::default()
        }
        fn set_str(&mut self, name: &str, v: &str) {
            self.strings.insert(name.to_owned(), v.to_owned());
        }
        fn set_float(&mut self, name: &str, v: f32) {
            self.floats.insert(name.to_owned(), v);
        }
    }

    impl CvarEngine for FakeEngine {
        fn get_cvar_string(&mut self, name: &str) -> String {
            self.reads_string += 1;
            self.strings.get(name).cloned().unwrap_or_default()
        }
        fn get_cvar_float(&mut self, name: &str) -> f32 {
            self.reads_float += 1;
            self.floats.get(name).copied().unwrap_or(0.0)
        }
        fn set_cvar_string(&mut self, name: &str, value: &str) {
            self.writes.push(Write::Str(name.to_owned(), value.to_owned()));
            self.strings.insert(name.to_owned(), value.to_owned());
        }
        fn set_cvar_value(&mut self, name: &str, value: f32) {
            self.writes.push(Write::Val(name.to_owned(), value));
            self.floats.insert(name.to_owned(), value);
        }
    }

    fn counter() -> Rc<Cell<i32>> {
        Rc::new(Cell::new(0))
    }

    #[test]
    fn defaults_and_reload_without_name_is_noop() {
        let mut item = MenuEditable::new();
        let mut eng = FakeEngine::new();
        assert_eq!(item.cvar_name(), None);
        assert_eq!(item.cvar_type(), CvarType::CvarString);
        assert_eq!(item.cvar_string(), "");
        assert_eq!(item.original_string(), "");
        assert_eq!(item.cvar_value(), 0.0);
        assert_eq!(item.original_value(), 0.0);
        assert!(!item.b_update_immediately);
        item.reload(&mut eng);
        assert_eq!(eng.reads_string, 0);
        assert_eq!(eng.reads_float, 0);
    }

    #[test]
    fn link_cvar_string_reads_engine_and_fires_update_editable() {
        let updates = counter();
        let changes = counter();
        let u = updates.clone();
        let c = changes.clone();
        let mut item = MenuEditable::new();
        item.on_update_editable = Some(Box::new(move |_| u.set(u.get() + 1)));
        item.on_cvar_change = Some(Box::new(move |_| c.set(c.get() + 1)));

        let mut eng = FakeEngine::new();
        eng.set_str("name", "hello");
        item.link_cvar("name", CvarType::CvarString, &mut eng);

        assert_eq!(item.cvar_name(), Some("name"));
        assert_eq!(item.cvar_string(), "hello");
        assert_eq!(item.original_string(), "hello");
        assert_eq!(updates.get(), 1);
        // SetOriginalString -> SetCvarString всегда зовёт onCvarChange.
        assert_eq!(changes.get(), 1);
        assert!(!item.force_update);
        assert!(eng.writes.is_empty()); // без immediate в движок не пишет
    }

    #[test]
    fn link_cvar_value_reads_engine_float() {
        let mut item = MenuEditable::new();
        let mut eng = FakeEngine::new();
        eng.set_float("vol", 2.5);
        item.link_cvar("vol", CVAR_VALUE, &mut eng);
        assert_eq!(item.cvar_value(), 2.5);
        assert_eq!(item.original_value(), 2.5);
        assert_eq!(eng.reads_float, 1);
    }

    #[test]
    fn update_cvar_no_change_no_hooks_then_external_change() {
        let updates = counter();
        let u = updates.clone();
        let mut item = MenuEditable::new();
        item.on_update_editable = Some(Box::new(move |_| u.set(u.get() + 1)));
        let mut eng = FakeEngine::new();
        eng.set_str("s", "a");
        item.link_cvar("s", CvarType::CvarString, &mut eng);
        assert_eq!(updates.get(), 1);

        item.update_cvar(&mut eng); // движок не менялся
        assert_eq!(updates.get(), 1);

        eng.set_str("s", "b");
        item.update_cvar(&mut eng);
        assert_eq!(updates.get(), 2);
        assert_eq!(item.cvar_string(), "b");
        assert_eq!(item.original_string(), "b");
    }

    #[test]
    fn update_cvar_float_exact_compare() {
        let mut item = MenuEditable::new();
        let mut eng = FakeEngine::new();
        eng.set_float("f", 1.0);
        item.link_cvar("f", CvarType::CvarValue, &mut eng);
        item.set_cvar_value(5.0, &mut eng);
        item.update_cvar(&mut eng); // тот же float в движке: эталон не тронут
        assert_eq!(item.cvar_value(), 5.0);
        assert_eq!(item.original_value(), 1.0);
        eng.set_float("f", 1.0 + f32::EPSILON);
        item.update_cvar(&mut eng);
        assert_eq!(item.original_value(), 1.0 + f32::EPSILON);
        assert_eq!(item.cvar_value(), 1.0 + f32::EPSILON);
    }

    #[test]
    fn on_cvar_get_overrides_engine_and_suppresses_update_editable() {
        let updates = counter();
        let u = updates.clone();
        let mut item = MenuEditable::new();
        item.on_update_editable = Some(Box::new(move |_| u.set(u.get() + 1)));
        item.on_cvar_get = Some(Box::new(|it: &mut MenuEditable| {
            let mut noop = NoopCvarEngine;
            it.set_cvar_value(9.0, &mut noop);
        }));
        let mut eng = FakeEngine::new();
        eng.set_float("x", 3.0);
        item.link_cvar("x", CvarType::CvarValue, &mut eng); // force=true внутри
        assert_eq!(eng.reads_float, 0); // движок не читался вообще
        assert_eq!(item.cvar_value(), 9.0);
        assert_eq!(updates.get(), 0); // haveUpdate форсится в false
    }

    #[test]
    fn set_cvar_string_truncates_to_cs_size_minus_nul() {
        let mut item = MenuEditable::new();
        let mut eng = NoopCvarEngine;
        let long = "a".repeat(100);
        item.set_cvar_string(&long, &mut eng);
        assert_eq!(item.cvar_string().len(), CS_SIZE - 1);
        // Мультибайт: обрезка по границе символа (≤63 байт).
        let multi = "é".repeat(40); // 80 байт
        item.set_cvar_string(&multi, &mut eng);
        assert_eq!(item.cvar_string().len(), 62);
        assert_eq!(item.cvar_string().chars().count(), 31);
    }

    #[test]
    fn change_callback_fires_unconditionally() {
        let changes = counter();
        let c = changes.clone();
        let mut item = MenuEditable::new();
        item.on_cvar_change = Some(Box::new(move |_| c.set(c.get() + 1)));
        let mut eng = NoopCvarEngine;
        item.set_cvar_string("same", &mut eng);
        item.set_cvar_string("same", &mut eng); // та же строка: всё равно cb
        item.set_cvar_value(1.0, &mut eng);
        item.set_cvar_value(1.0, &mut eng); // float: проверки != нет вовсе
        assert_eq!(changes.get(), 4);
    }

    #[test]
    fn immediate_update_writes_to_engine() {
        let mut item = MenuEditable::new();
        item.b_update_immediately = true;
        let mut eng = FakeEngine::new();
        item.link_cvar("s", CvarType::CvarString, &mut eng);
        eng.writes.clear();
        item.set_cvar_string("new", &mut eng);
        item.set_cvar_value(4.0, &mut eng); // тип всё ещё STRING: пишет строку!
        assert_eq!(
            eng.writes,
            vec![
                Write::Str("s".to_owned(), "new".to_owned()),
                Write::Str("s".to_owned(), "new".to_owned()),
            ]
        );
    }

    #[test]
    fn write_cvar_callback_intercepts_engine_write() {
        let writes_cb = counter();
        let w = writes_cb.clone();
        let mut item = MenuEditable::new();
        item.on_cvar_write = Some(Box::new(move |_| w.set(w.get() + 1)));
        let mut eng = FakeEngine::new();
        item.link_cvar("s", CvarType::CvarString, &mut eng);
        item.set_cvar_string("v", &mut eng);
        item.write_cvar(&mut eng);
        assert_eq!(writes_cb.get(), 1);
        assert!(eng.writes.is_empty());
    }

    #[test]
    fn reset_and_discard_changes() {
        let mut item = MenuEditable::new();
        let mut eng = FakeEngine::new();
        eng.set_str("s", "orig");
        item.link_cvar("s", CvarType::CvarString, &mut eng);
        item.set_cvar_string("edited", &mut eng);
        item.reset_cvar(&mut eng);
        assert_eq!(item.cvar_string(), "orig");
        assert!(eng.writes.is_empty()); // Reset без immediate не пишет

        item.set_cvar_string("edited2", &mut eng);
        item.discard_changes(&mut eng); // Reset + Write
        assert_eq!(item.cvar_string(), "orig");
        assert_eq!(eng.writes, vec![Write::Str("s".to_owned(), "orig".to_owned())]);
        assert_eq!(eng.strings.get("s").map(String::as_str), Some("orig"));
    }

    #[test]
    fn reload_pulls_new_engine_value_only_when_linked() {
        let mut item = MenuEditable::new();
        let mut eng = FakeEngine::new();
        eng.set_str("s", "one");
        item.link_cvar("s", CvarType::CvarString, &mut eng);
        eng.set_str("s", "two");
        item.reload(&mut eng);
        assert_eq!(item.cvar_string(), "two");
        assert_eq!(item.original_string(), "two");
    }

    #[test]
    fn link_cvar_name_only_is_noop() {
        let mut item = MenuEditable::new();
        let mut eng = NoopCvarEngine;
        item.link_cvar_name_only("whatever");
        assert_eq!(item.cvar_name(), None);
        assert_eq!(item.cvar_type(), CvarType::CvarString);
        assert_eq!(item.cvar_string(), "");
        let _ = &mut eng;
    }

    #[test]
    fn set_derived_trait_hook_and_event_cb_helpers() {
        struct Derived {
            seen: Rc<Cell<i32>>,
        }
        impl EditableDerived for Derived {
            fn update_editable(&mut self, _item: &mut MenuEditable) {
                self.seen.set(self.seen.get() + 1);
            }
        }
        let seen = counter();
        let mut item = MenuEditable::new();
        item.set_derived(Derived { seen: seen.clone() });
        let mut eng = FakeEngine::new();
        eng.set_float("f", 7.0);
        item.link_cvar("f", CvarType::CvarValue, &mut eng);
        assert_eq!(seen.get(), 1);

        // update_cvar_cb / write_cvar_cb — аналоги DECLARE_EVENT_TO_ITEM_METHOD.
        eng.set_float("f", 8.0);
        update_cvar_cb(&mut item, &mut eng);
        assert_eq!(item.cvar_value(), 8.0);
        assert_eq!(seen.get(), 2);
        write_cvar_cb(&mut item, &mut eng);
        assert_eq!(eng.writes.last(), Some(&Write::Val("f".to_owned(), 8.0)));
        reset_cvar_cb(&mut item, &mut eng);
        discard_changes_cb(&mut item, &mut eng);
        assert_eq!(*eng.writes.last().unwrap(), Write::Val("f".to_owned(), 8.0));
    }

    #[test]
    fn truncate_cs_boundaries() {
        assert_eq!(truncate_cs(""), "");
        assert_eq!(truncate_cs(&"b".repeat(CS_SIZE - 1)).len(), CS_SIZE - 1);
        assert_eq!(truncate_cs(&"b".repeat(CS_SIZE)).len(), CS_SIZE - 1);
    }
}
