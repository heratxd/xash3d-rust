//! Порт `xash3d/mainui/EventSystem.{h,cpp}` (164 + 115 строк) —
//! система событий главного меню: `CEventCallback` (type-erased
//! колбэк одного из 4 видов + `pExtra`), перечисление событий меню
//! `menuEvent_e` и макросы привязки (`SET_EVENT`,
//! `DECLARE_EVENT_TO_ITEM_METHOD`).
//!
//! Диспатч (`operator()`) перенесён реально: `CB_OLD_EXTRA` зовёт
//! `cb(pSelf, pExtra)`, `CB_OLD_VOID` — `voidCb()`,
//! `CB_IH_EXTRA`/`CB_IH_VOID` — метод на `pSelf->Parent()`.
//! Отличия от C++ (безопасность Rust, семантика та же):
//! - union заменён enum'ом с `Option<fn>`; пустой/`Reset()`-колбэк
//!   и null-`pSelf`/null-parent — no-op вместо UB/крэша;
//! - `Reset()` как в оригинале НЕ трогает `pExtra`/`szName`;
//! - две null-перегрузки `operator=` (`size_t`/`void*`) слиты
//!   в `assign_null()`/`reset()`;
//! - командные колбэки (`CmdExecuteNowCb`/`CmdExecuteNextFrameCb`):
//!   в C это `EventCallback`, чья fn-identity ловится сравнением
//!   адресов; в Rust для детерминизма заведён внутренний variant
//!   `Command{execute_now}` (`callback_type()` по-прежнему
//!   `CB_OLD_EXTRA`, `as_event_callback()` отдаёт настоящий
//!   `cmd_execute_*_cb`). `EngFuncs::ClientCmd` идёт либо через
//!   глобальный handler (`register_client_cmd_handler`), либо
//!   через trait [`EngineFuncs`] в `call_with_engine`. Ручное
//!   присвоение `cmd_execute_*_cb` через `set_event` в
//!   `call_with_engine` уйдёт в глобальный handler (см. NEEDS).
//!
//! Интегратору: `CMenuBaseItem`/`CMenuItemsHolder`/`EngineFuncs` —
//! локальные минимальные типы, помечены `dedup` (реальные живут
//! в `controls/BaseItem.h`, `controls/ItemsHolder.h`, `Utils.h`).

#![allow(non_camel_case_types, non_snake_case, dead_code)]

use core::ffi::{c_char, c_int, c_void};
use std::cell::RefCell;

// ===================== dedup: минимальные зависимости =====================

/// dedup: минимальный `CMenuBaseItem` (реальный — `controls/BaseItem.h`).
/// Нужен только как `pSelf` в сигнатурах колбэков и источник parent'а
/// для IH-диспатча.
#[derive(Debug, Clone, Copy)]
pub struct CMenuBaseItem {
    parent: *mut CMenuItemsHolder,
}

impl CMenuBaseItem {
    pub fn new() -> Self {
        Self { parent: core::ptr::null_mut() }
    }

    pub fn with_parent(parent: *mut CMenuItemsHolder) -> Self {
        Self { parent }
    }

    /// C: `CMenuItemsHolder* Parent() const { return m_pParent; }`
    pub fn parent(&self) -> *mut CMenuItemsHolder {
        self.parent
    }

    pub fn set_parent(&mut self, parent: *mut CMenuItemsHolder) {
        self.parent = parent;
    }
}

impl Default for CMenuBaseItem {
    fn default() -> Self {
        Self::new()
    }
}

/// dedup: минимальный `CMenuItemsHolder` (реальный — `controls/ItemsHolder.h`,
/// наследник `CMenuBaseItem`). Здесь — непрозрачный `this` для IH-колбэков;
/// член-функции C++ `(CMenuItemsHolder::*)(void*)` сплющены в
/// `unsafe fn(*mut CMenuItemsHolder, *mut c_void)` (первый аргумент — `this`).
#[derive(Debug, Clone, Copy, Default)]
pub struct CMenuItemsHolder {
    _dedup_opaque: (),
}

impl CMenuItemsHolder {
    pub fn new() -> Self {
        Self { _dedup_opaque: () }
    }
}

/// dedup: доступ к родителю элемента (реальный `CMenuBaseItem::Parent()`).
/// `CEventCallback::call` требует `*mut CMenuBaseItem`, но generic-потребители
/// могут ходить через этот trait.
pub trait ItemParent {
    fn parent(&self) -> *mut CMenuItemsHolder;
}

impl ItemParent for CMenuBaseItem {
    fn parent(&self) -> *mut CMenuItemsHolder {
        self.parent
    }
}

/// dedup: движковый `EngFuncs::ClientCmd(bool execute_now, char *cmd)`
/// (реальный — в `Utils.h`/engine). Реализация — у интегратора.
pub trait EngineFuncs {
    fn client_cmd(&self, execute_now: bool, cmd: *const c_char);
}

/// Глобальный handler командного колбэка (аналог прямого вызова
/// `EngFuncs::ClientCmd` в `CmdExecuteNowCb`). Не зарегистрирован —
/// командные события молча no-op (в C счётчик команд просто шёл в движок).
type ClientCmdHandler = Box<dyn Fn(bool, *const c_char)>;

thread_local! {
    static CLIENT_CMD_HANDLER: RefCell<Option<ClientCmdHandler>> =
        const { RefCell::new(None) };
}

/// Зарегистрировать handler для `CmdExecuteNowCb`/`CmdExecuteNextFrameCb`
/// при вызове через `call()` (без явного `&dyn EngineFuncs`).
pub fn register_client_cmd_handler<F>(handler: F)
where
    F: Fn(bool, *const c_char) + 'static,
{
    CLIENT_CMD_HANDLER.with(|slot| {
        *slot.borrow_mut() = Some(Box::new(handler));
    });
}

/// Снять глобальный handler команд.
pub fn clear_client_cmd_handler() {
    CLIENT_CMD_HANDLER.with(|slot| {
        *slot.borrow_mut() = None;
    });
}

fn dispatch_client_cmd(execute_now: bool, cmd: *const c_char) {
    // take/replace: handler может реентерабельно диспатчить события.
    let handler = CLIENT_CMD_HANDLER.with(|slot| slot.borrow_mut().take());
    if let Some(handler) = handler {
        handler(execute_now, cmd);
        CLIENT_CMD_HANDLER.with(|slot| {
            let mut slot = slot.borrow_mut();
            if slot.is_none() {
                *slot = Some(handler);
            }
        });
    }
}

// ===================== menuEvent_e =====================

/// C: `enum menuEvent_e`. Написание `QM_IMRESIZED` — как в оригинале.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum MenuEvent {
    #[default]
    QM_GOTFOCUS = 1,
    QM_LOSTFOCUS = 2,
    QM_RELEASED = 3,
    QM_CHANGED = 4,
    QM_PRESSED = 5,
    QM_IMRESIZED = 6,
}

/// C-имя типа как алиас.
pub type menuEvent_e = MenuEvent;

impl MenuEvent {
    pub const ALL: [Self; 6] = [
        Self::QM_GOTFOCUS,
        Self::QM_LOSTFOCUS,
        Self::QM_RELEASED,
        Self::QM_CHANGED,
        Self::QM_PRESSED,
        Self::QM_IMRESIZED,
    ];

    pub fn as_i32(self) -> c_int {
        self as c_int
    }

    pub fn from_i32(v: c_int) -> Option<Self> {
        Self::ALL.iter().copied().find(|e| *e as c_int == v)
    }
}

// ===================== типы колбэков =====================

/// C: `typedef void (*EventCallback)(CMenuBaseItem*, void*)`.
pub type EventCallback = unsafe fn(*mut CMenuBaseItem, *mut c_void);

/// C: `typedef void (*VoidCallback)(void)`.
pub type VoidCallback = unsafe fn();

/// C: `typedef void (CMenuItemsHolder::*IHCallback)(void*)` —
/// member-pointer сплющен: первый аргумент — `this` (parent holder).
pub type IhCallback = unsafe fn(*mut CMenuItemsHolder, *mut c_void);

/// C: `typedef void (CMenuItemsHolder::*VoidIHCallback)()`.
pub type VoidIhCallback = unsafe fn(*mut CMenuItemsHolder);

/// C: приватный enum `type` внутри `CEventCallback` (значения verbatim).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum CallbackType {
    #[default]
    CB_OLD_EXTRA = 0,
    CB_OLD_VOID = 1,
    CB_IH_EXTRA = 2,
    CB_IH_VOID = 3,
}

impl CallbackType {
    pub fn as_i32(self) -> c_int {
        self as c_int
    }
}

/// Внутреннее хранилище union'а C (`u`) как enum с Option (null = пустой слот).
/// `Command` — внутреннее представление командных колбэков C
/// (`CmdExecuteNowCb`/`CmdExecuteNextFrameCb` как `EventCallback`
/// с командой в `pExtra`); внешне виден как `CB_OLD_EXTRA`.
#[derive(Debug, Clone, Copy)]
enum CallbackStorage {
    OldExtra(Option<EventCallback>),
    OldVoid(Option<VoidCallback>),
    IhExtra(Option<IhCallback>),
    IhVoid(Option<VoidIhCallback>),
    Command { execute_now: bool },
}

// ===================== CEventCallback =====================

/// C: `class CEventCallback`. Публичный `pExtra` — как в оригинале;
/// `type`/`u`/`szName` приватны (`szName` когда-то читал friend
/// `CMenuItemsHolder::FindEventByName` — здесь `name_ptr()`/`name_matches()`).
#[derive(Debug, Clone, Copy)]
pub struct CEventCallback {
    pub p_extra: *mut c_void,
    storage: CallbackStorage,
    sz_name: *const c_char,
}

impl Default for CEventCallback {
    /// C: `CEventCallback()` — `pExtra=0`, `type=CB_OLD_EXTRA`, слот обнулён.
    fn default() -> Self {
        Self {
            p_extra: core::ptr::null_mut(),
            storage: CallbackStorage::OldExtra(None),
            sz_name: core::ptr::null(),
        }
    }
}

impl CEventCallback {
    pub fn new() -> Self {
        Self::default()
    }

    /// C: `CEventCallback(EventCallback cb, void *ex = 0)`.
    pub fn new_event(cb: EventCallback, ex: *mut c_void) -> Self {
        Self {
            p_extra: ex,
            storage: CallbackStorage::OldExtra(Some(cb)),
            sz_name: core::ptr::null(),
        }
    }

    /// C: `CEventCallback(VoidCallback cb)`.
    pub fn new_void(cb: VoidCallback) -> Self {
        Self {
            p_extra: core::ptr::null_mut(),
            storage: CallbackStorage::OldVoid(Some(cb)),
            sz_name: core::ptr::null(),
        }
    }

    /// C: `CEventCallback(IHCallback cb, void *ex = 0)`.
    pub fn new_ih(cb: IhCallback, ex: *mut c_void) -> Self {
        Self {
            p_extra: ex,
            storage: CallbackStorage::IhExtra(Some(cb)),
            sz_name: core::ptr::null(),
        }
    }

    /// C: `CEventCallback(VoidIHCallback cb)`.
    pub fn new_void_ih(cb: VoidIhCallback) -> Self {
        Self {
            p_extra: core::ptr::null_mut(),
            storage: CallbackStorage::IhVoid(Some(cb)),
            sz_name: core::ptr::null(),
        }
    }

    /// C: `CEventCallback(int execute_now, const char *sz)` →
    /// `SetCommand(execute_now, sz)`. В C этот конструктор не
    /// инициализирует `szName` (остаётся мусор) — здесь null.
    pub fn new_command(execute_now: c_int, sz: *const c_char) -> Self {
        let mut ev = Self {
            p_extra: core::ptr::null_mut(),
            storage: CallbackStorage::OldExtra(None),
            sz_name: core::ptr::null(),
        };
        ev.set_command(execute_now, sz);
        ev
    }

    /// C: `operator bool()` — ненулевой слот текущего вида.
    pub fn is_set(&self) -> bool {
        match self.storage {
            CallbackStorage::OldExtra(cb) => cb.is_some(),
            CallbackStorage::OldVoid(cb) => cb.is_some(),
            CallbackStorage::IhExtra(cb) => cb.is_some(),
            CallbackStorage::IhVoid(cb) => cb.is_some(),
            // В C командный слот = непустой CmdExecute*Cb.
            CallbackStorage::Command { .. } => true,
        }
    }

    /// Текущий `type` (C приватный enum, значения 0..=3).
    pub fn callback_type(&self) -> CallbackType {
        match self.storage {
            CallbackStorage::OldExtra(_) | CallbackStorage::Command { .. } => {
                CallbackType::CB_OLD_EXTRA
            }
            CallbackStorage::OldVoid(_) => CallbackType::CB_OLD_VOID,
            CallbackStorage::IhExtra(_) => CallbackType::CB_IH_EXTRA,
            CallbackStorage::IhVoid(_) => CallbackType::CB_IH_VOID,
        }
    }

    // ---- геттеры слотов (None, если текущий вид другой) ----

    pub fn as_event_callback(&self) -> Option<EventCallback> {
        match self.storage {
            CallbackStorage::OldExtra(cb) => cb,
            CallbackStorage::Command { execute_now: true } => {
                Some(Self::cmd_execute_now_cb)
            }
            CallbackStorage::Command { execute_now: false } => {
                Some(Self::cmd_execute_next_frame_cb)
            }
            _ => None,
        }
    }

    pub fn as_void_callback(&self) -> Option<VoidCallback> {
        if let CallbackStorage::OldVoid(cb) = self.storage { cb } else { None }
    }

    pub fn as_ih_callback(&self) -> Option<IhCallback> {
        if let CallbackStorage::IhExtra(cb) = self.storage { cb } else { None }
    }

    pub fn as_void_ih_callback(&self) -> Option<VoidIhCallback> {
        if let CallbackStorage::IhVoid(cb) = self.storage { cb } else { None }
    }

    pub fn name_ptr(&self) -> *const c_char {
        self.sz_name
    }

    /// Аналог friend-записи `szName` в `CMenuItemsHolder::RegisterNamedEvent`.
    pub fn set_name_ptr(&mut self, name: *const c_char) {
        self.sz_name = name;
    }

    /// Сравнение имени для поиска по имени (аналог логики
    /// `FindEventByName`): оба не-null и строки равны; null != null.
    pub fn name_matches(&self, name: *const c_char) -> bool {
        if self.sz_name.is_null() || name.is_null() {
            return false;
        }
        // SAFETY: оба указателя ненулевые; вызывающий гарантирует
        // NUL-терминированность (как в C контракт `const char*`).
        unsafe {
            let a = core::ffi::CStr::from_ptr(self.sz_name);
            let b = core::ffi::CStr::from_ptr(name);
            a == b
        }
    }

    // ---- оператор() : реальный диспатч ----

    /// C: `void operator()(CMenuBaseItem *pSelf)`.
    ///
    /// # Safety
    /// `p_self` обязан быть валидным (или null — тогда no-op); для
    /// IH-видов `p_self->Parent()` обязан быть валидным holder'ом
    /// (null-parent — no-op вместо UB оригинала). Колбэки — `unsafe fn`,
    /// их контракты на `p_self`/`p_extra` лежат на вызывающем.
    pub unsafe fn call(&self, p_self: *mut CMenuBaseItem) {
        if p_self.is_null() {
            return;
        }
        match self.storage {
            CallbackStorage::OldExtra(Some(cb)) => unsafe { cb(p_self, self.p_extra) },
            CallbackStorage::OldExtra(None) => {}
            CallbackStorage::OldVoid(Some(cb)) => unsafe { cb() },
            CallbackStorage::OldVoid(None) => {}
            CallbackStorage::IhExtra(Some(cb)) => {
                let parent = unsafe { (*p_self).parent() };
                if !parent.is_null() {
                    unsafe { cb(parent, self.p_extra) };
                }
            }
            CallbackStorage::IhExtra(None) => {}
            CallbackStorage::IhVoid(Some(cb)) => {
                let parent = unsafe { (*p_self).parent() };
                if !parent.is_null() {
                    unsafe { cb(parent) };
                }
            }
            CallbackStorage::IhVoid(None) => {}
            CallbackStorage::Command { execute_now } => {
                dispatch_client_cmd(execute_now, self.p_extra as *const c_char)
            }
        }
    }

    /// `call()` с явным движком: командные события
    /// (`set_command`/`new_command`) идут в `engine.client_cmd(...)`
    /// напрямую, остальные виды диспатчатся как в `call()`.
    /// Вручную присвоенные через `set_event` `cmd_execute_*_cb`
    /// здесь НЕ распознаются (идут в глобальный handler через `call()`).
    ///
    /// # Safety
    /// Тот же контракт, что у `call()`.
    pub unsafe fn call_with_engine(
        &self,
        p_self: *mut CMenuBaseItem,
        engine: &dyn EngineFuncs,
    ) {
        if let CallbackStorage::Command { execute_now } = self.storage {
            engine.client_cmd(execute_now, self.p_extra as *const c_char);
            return;
        }
        unsafe { self.call(p_self) }
    }

    // ---- operator= (возвращают присвоенное значение, как в C) ----

    /// C: `EventCallback operator=(EventCallback cb)` (ставит `CB_OLD_EXTRA`).
    pub fn set_event(&mut self, cb: EventCallback) -> EventCallback {
        self.storage = CallbackStorage::OldExtra(Some(cb));
        cb
    }

    /// C: `VoidCallback operator=(VoidCallback cb)` (`CB_OLD_VOID`).
    pub fn set_void(&mut self, cb: VoidCallback) -> VoidCallback {
        self.storage = CallbackStorage::OldVoid(Some(cb));
        cb
    }

    /// C: `IHCallback operator=(IHCallback cb)` (`CB_IH_EXTRA`).
    pub fn set_ih(&mut self, cb: IhCallback) -> IhCallback {
        self.storage = CallbackStorage::IhExtra(Some(cb));
        cb
    }

    /// C: `VoidIHCallback operator=(VoidIHCallback cb)` (`CB_IH_VOID`).
    pub fn set_void_ih(&mut self, cb: VoidIhCallback) -> VoidIhCallback {
        self.storage = CallbackStorage::IhVoid(Some(cb));
        cb
    }

    /// C: `Reset()` — `type=CB_OLD_EXTRA`, `u.cb=0`.
    /// ВНИМАНИЕ: как в оригинале, `pExtra` и `szName` НЕ сбрасываются.
    pub fn reset(&mut self) {
        self.storage = CallbackStorage::OldExtra(None);
    }

    /// C: обе null-перегрузки `operator=(size_t null)` и
    /// `operator=(void *null)` — `Reset()` и возврат null.
    /// В Rust перегрузки неразличимы, поэтому одна функция.
    pub fn assign_null(&mut self) -> *mut c_void {
        self.reset();
        core::ptr::null_mut()
    }

    /// C: `SetCommand(int execute_now, const char *sz)` —
    /// `execute_now ? CmdExecuteNowCb : CmdExecuteNextFrameCb`,
    /// `pExtra = (void*)sz`. `szName` не трогается.
    pub fn set_command(&mut self, execute_now: c_int, sz: *const c_char) {
        // C: execute_now ? CmdExecuteNowCb : CmdExecuteNextFrameCb
        // (в Rust — внутренний Command-variant, внешне CB_OLD_EXTRA).
        self.storage = CallbackStorage::Command { execute_now: execute_now != 0 };
        self.p_extra = sz as *mut c_void;
    }

    // ---- статические колбэки ----

    /// C: `static void NoopCb(CMenuBaseItem*, void*) {}`.
    pub unsafe fn noop_cb(_p_self: *mut CMenuBaseItem, _p_extra: *mut c_void) {}

    /// `NoopCb`, присвоенный через `operator=(EventCallback)`.
    pub fn noop(extra: *mut c_void) -> Self {
        Self::new_event(Self::noop_cb, extra)
    }

    /// C: `static void CmdExecuteNextFrameCb(...)` →
    /// `EngFuncs::ClientCmd(FALSE, (char*)pExtra)`.
    pub unsafe fn cmd_execute_next_frame_cb(
        _p_self: *mut CMenuBaseItem,
        p_extra: *mut c_void,
    ) {
        dispatch_client_cmd(false, p_extra as *const c_char);
    }

    /// C: `static void CmdExecuteNowCb(...)` →
    /// `EngFuncs::ClientCmd(TRUE, (char*)pExtra)`.
    pub unsafe fn cmd_execute_now_cb(_p_self: *mut CMenuBaseItem, p_extra: *mut c_void) {
        dispatch_client_cmd(true, p_extra as *const c_char);
    }
}

/// C: `CEventCallback::NoopCb` как свободная константа для присвоений.
pub const NOOP_CB: EventCallback = CEventCallback::noop_cb;

// ===================== макросы привязки =====================

/// Аналог C `SET_EVENT_MULTI(event, callback)`: блок с параметрами
/// `|pSelf, pExtra|` (не захватывающая лямбда в C) превращается
/// в именованную `unsafe fn`, присвоенную через `set_event`.
/// Блок может быть простым выражением-последовательностью в `{}`.
///
/// # Пример
/// ```ignore
/// set_event_multi!(item.onPressed, |p_self, p_extra| { /* ... */ });
/// ```
#[macro_export]
macro_rules! set_event_multi {
    ($event:expr, |$p_self:ident, $p_extra:ident| $body:block) => {{
        unsafe fn __event_cb(
            $p_self: *mut $crate::CMenuBaseItem,
            $p_extra: *mut ::core::ffi::c_void,
        ) $body
        $event.set_event(__event_cb)
    }};
}

/// Аналог C `SET_EVENT(event, callback)` (однострочный вариант:
/// одно выражение вместо блока; имена параметров задаются вызывающим,
/// иначе гигиена `macro_rules!` не даст увидеть `p_self`/`p_extra`).
#[macro_export]
macro_rules! set_event {
    ($event:expr, |$p_self:ident, $p_extra:ident| $cb:expr) => {
        $crate::set_event_multi!($event, |$p_self, $p_extra| { $cb; })
    };
}

/// Аналог C `DECLARE_NAMED_EVENT_TO_ITEM_METHOD(className, method, eventName)`:
/// статическая `unsafe fn eventNameCb(pSelf, _)` =
/// `((className*)pSelf)->method()`. `pSelf` в C реально указывает
/// на объект-derived-класса, поэтому каст обратно к `$class`.
#[macro_export]
macro_rules! declare_named_event_to_item_method {
    ($class:ty, $method:ident, $event_name:ident) => {
        unsafe fn $event_name(
            p_self: *mut $crate::CMenuBaseItem,
            _p_extra: *mut ::core::ffi::c_void,
        ) {
            unsafe { &mut *p_self.cast::<$class>() }.$method();
        }
    };
}

/// Аналог C `DECLARE_EVENT_TO_ITEM_METHOD(className, method)`
/// (имя колбэка = имя метода; развёрнуто напрямую — item-макрос
/// не может делегировать в другой item-макрос без `;`).
#[macro_export]
macro_rules! declare_event_to_item_method {
    ($class:ty, $method:ident) => {
        unsafe fn $method(
            p_self: *mut $crate::CMenuBaseItem,
            _p_extra: *mut ::core::ffi::c_void,
        ) {
            unsafe { &mut *p_self.cast::<$class>() }.$method();
        }
    };
}

// ===================== тесты (реальный диспатч) =====================

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    static VOID_CALLS: AtomicUsize = AtomicUsize::new(0);
    static IH_VOID_HOLDER: AtomicUsize = AtomicUsize::new(0);

    unsafe fn inc_extra(_p: *mut CMenuBaseItem, extra: *mut c_void) {
        unsafe { *(extra as *mut i32) += 1 };
    }

    unsafe fn inc_void() {
        VOID_CALLS.fetch_add(1, Ordering::SeqCst);
    }

    unsafe fn inc_ih_extra(_holder: *mut CMenuItemsHolder, extra: *mut c_void) {
        unsafe { *(extra as *mut i32) += 10 };
    }

    unsafe fn inc_ih_void(_holder: *mut CMenuItemsHolder) {
        IH_VOID_HOLDER.fetch_add(1, Ordering::SeqCst);
    }

    fn cstr(s: &str) -> *const c_char {
        // Тестовые строки живут в статик-подобных CString'ах вызывающего теста;
        // здесь для коротких литералов используем утечку через Box::leak —
        // допустимо в unit-тестах.
        let boxed = std::ffi::CString::new(s).unwrap().into_boxed_c_str();
        let ptr = boxed.as_ptr();
        Box::leak(boxed);
        ptr
    }

    #[derive(Default)]
    struct FakeEngine {
        calls: Arc<Mutex<Vec<(bool, String)>>>,
    }

    impl EngineFuncs for FakeEngine {
        fn client_cmd(&self, execute_now: bool, cmd: *const c_char) {
            let s = if cmd.is_null() {
                String::new()
            } else {
                unsafe { std::ffi::CStr::from_ptr(cmd) }.to_string_lossy().into_owned()
            };
            self.calls.lock().unwrap().push((execute_now, s));
        }
    }

    #[test]
    fn menu_event_values() {
        assert_eq!(MenuEvent::QM_GOTFOCUS.as_i32(), 1);
        assert_eq!(MenuEvent::QM_LOSTFOCUS.as_i32(), 2);
        assert_eq!(MenuEvent::QM_RELEASED.as_i32(), 3);
        assert_eq!(MenuEvent::QM_CHANGED.as_i32(), 4);
        assert_eq!(MenuEvent::QM_PRESSED.as_i32(), 5);
        assert_eq!(MenuEvent::QM_IMRESIZED.as_i32(), 6);
        assert_eq!(MenuEvent::from_i32(1), Some(MenuEvent::QM_GOTFOCUS));
        assert_eq!(MenuEvent::from_i32(6), Some(MenuEvent::QM_IMRESIZED));
        assert_eq!(MenuEvent::from_i32(0), None);
        assert_eq!(MenuEvent::from_i32(7), None);
        assert_eq!(CallbackType::CB_OLD_EXTRA.as_i32(), 0);
        assert_eq!(CallbackType::CB_OLD_VOID.as_i32(), 1);
        assert_eq!(CallbackType::CB_IH_EXTRA.as_i32(), 2);
        assert_eq!(CallbackType::CB_IH_VOID.as_i32(), 3);
    }

    #[test]
    fn default_and_reset_semantics() {
        let mut ev = CEventCallback::new();
        assert!(!ev.is_set()); // operator bool: cb == NULL
        assert_eq!(ev.callback_type(), CallbackType::CB_OLD_EXTRA);
        assert!(ev.p_extra.is_null());
        assert!(ev.name_ptr().is_null());

        ev.set_event(inc_extra);
        assert!(ev.is_set());
        let mut counter: i32 = 0;
        ev.p_extra = &mut counter as *mut i32 as *mut c_void;
        let mut item = CMenuBaseItem::new();
        unsafe { ev.call(&mut item) };
        assert_eq!(counter, 1);

        ev.reset();
        assert!(!ev.is_set());
        assert_eq!(ev.callback_type(), CallbackType::CB_OLD_EXTRA);
        // Reset() в C НЕ трогает pExtra — проверяем верность оригиналу.
        assert_eq!(ev.p_extra, &mut counter as *mut i32 as *mut c_void);
        unsafe { ev.call(&mut item) }; // no-op, не крэш
        assert_eq!(counter, 1);

        assert!(ev.assign_null().is_null());
        assert!(!ev.is_set());
    }

    #[test]
    fn dispatch_old_extra_and_old_void() {
        let mut counter: i32 = 0;
        let mut item = CMenuBaseItem::new();

        let ev = CEventCallback::new_event(inc_extra, &mut counter as *mut i32 as *mut c_void);
        assert_eq!(ev.callback_type(), CallbackType::CB_OLD_EXTRA);
        unsafe { ev.call(&mut item) };
        unsafe { ev.call(&mut item) };
        assert_eq!(counter, 2);

        let before = VOID_CALLS.load(Ordering::SeqCst);
        let ev2 = CEventCallback::new_void(inc_void);
        assert!(ev2.is_set());
        unsafe { ev2.call(&mut item) };
        assert_eq!(VOID_CALLS.load(Ordering::SeqCst), before + 1);
    }

    #[test]
    fn dispatch_ih_via_parent() {
        let mut holder = CMenuItemsHolder::new();
        let mut item = CMenuBaseItem::with_parent(&mut holder);
        let mut counter: i32 = 0;

        let ev = CEventCallback::new_ih(inc_ih_extra, &mut counter as *mut i32 as *mut c_void);
        assert_eq!(ev.callback_type(), CallbackType::CB_IH_EXTRA);
        unsafe { ev.call(&mut item) };
        assert_eq!(counter, 10);

        let before = IH_VOID_HOLDER.load(Ordering::SeqCst);
        let ev2 = CEventCallback::new_void_ih(inc_ih_void);
        assert_eq!(ev2.callback_type(), CallbackType::CB_IH_VOID);
        unsafe { ev2.call(&mut item) };
        assert_eq!(IH_VOID_HOLDER.load(Ordering::SeqCst), before + 1);

        // null-parent: no-op вместо UB оригинала.
        let orphan = CMenuBaseItem::new();
        let mut orphan_mut = orphan;
        unsafe { ev.call(&mut orphan_mut) };
        assert_eq!(counter, 10);
    }

    #[test]
    fn assignment_operators_switch_type() {
        let mut ev = CEventCallback::new();
        assert_eq!(ev.set_event(inc_extra) as *const () as usize, inc_extra as *const () as usize);
        assert_eq!(ev.callback_type(), CallbackType::CB_OLD_EXTRA);
        assert_eq!(ev.set_void(inc_void) as *const () as usize, inc_void as *const () as usize);
        assert_eq!(ev.callback_type(), CallbackType::CB_OLD_VOID);
        assert!(ev.as_event_callback().is_none());
        assert!(ev.as_void_callback().is_some());
        assert_eq!(ev.set_ih(inc_ih_extra) as *const () as usize, inc_ih_extra as *const () as usize);
        assert_eq!(ev.callback_type(), CallbackType::CB_IH_EXTRA);
        assert_eq!(ev.set_void_ih(inc_ih_void) as *const () as usize, inc_ih_void as *const () as usize);
        assert_eq!(ev.callback_type(), CallbackType::CB_IH_VOID);
        assert!(ev.as_void_ih_callback().is_some());
    }

    #[test]
    fn command_via_engine_trait() {
        let engine = FakeEngine::default();
        let mut item = CMenuBaseItem::new();

        let now = CEventCallback::new_command(1, cstr("quit"));
        assert_eq!(now.callback_type(), CallbackType::CB_OLD_EXTRA);
        assert!(now.is_set());
        unsafe { now.call_with_engine(&mut item, &engine) };

        let next = CEventCallback::new_command(0, cstr("disconnect"));
        unsafe { next.call_with_engine(&mut item, &engine) };

        // Любой ненулевой execute_now — now (тернарный оператор в C).
        let neg = CEventCallback::new_command(-5, cstr("echo hi"));
        unsafe { neg.call_with_engine(&mut item, &engine) };

        let calls = engine.calls.lock().unwrap().clone();
        assert_eq!(
            calls,
            vec![
                (true, "quit".to_string()),
                (false, "disconnect".to_string()),
                (true, "echo hi".to_string()),
            ]
        );
    }

    #[test]
    fn command_via_global_handler() {
        clear_client_cmd_handler();
        let seen: Arc<Mutex<Vec<(bool, String)>>> = Arc::new(Mutex::new(Vec::new()));
        let seen2 = Arc::clone(&seen);
        register_client_cmd_handler(move |execute_now: bool, cmd: *const c_char| {
            let s = unsafe { std::ffi::CStr::from_ptr(cmd) }.to_string_lossy().into_owned();
            seen2.lock().unwrap().push((execute_now, s));
        });
        let mut item = CMenuBaseItem::new();
        let ev = CEventCallback::new_command(0, cstr("nextframe_cmd"));
        unsafe { ev.call(&mut item) };
        let ev2 = CEventCallback::new_command(1, cstr("now_cmd"));
        unsafe { ev2.call(&mut item) };
        clear_client_cmd_handler();
        assert_eq!(
            *seen.lock().unwrap(),
            vec![(false, "nextframe_cmd".to_string()), (true, "now_cmd".to_string())]
        );
    }

    #[test]
    fn set_command_preserves_name_and_extra() {
        let mut ev = CEventCallback::new();
        ev.set_name_ptr(cstr("onPressed"));
        ev.set_command(1, cstr("quit"));
        assert!(ev.name_matches(cstr("onPressed")));
        assert!(!ev.name_matches(cstr("onChanged")));
        assert!(!ev.name_matches(core::ptr::null()));
        // pExtra указывает на строку команды.
        let s = unsafe { std::ffi::CStr::from_ptr(ev.p_extra as *const c_char) };
        assert_eq!(s.to_str().unwrap(), "quit");
    }

    #[test]
    fn noop_does_not_crash() {
        let mut item = CMenuBaseItem::new();
        let ev = CEventCallback::noop(core::ptr::null_mut());
        assert!(ev.is_set());
        unsafe { ev.call(&mut item) };
        let ev2 = CEventCallback::new_event(NOOP_CB, core::ptr::null_mut());
        unsafe { ev2.call(&mut item) };
        // null pSelf — no-op.
        unsafe { ev.call(core::ptr::null_mut()) };
    }

    struct MyItem {
        bumps: i32,
    }

    impl MyItem {
        fn bump(&mut self) {
            self.bumps += 1;
        }
    }

    declare_event_to_item_method!(MyItem, bump);

    #[test]
    fn declare_macro_and_set_event_macro() {
        let mut my = MyItem { bumps: 0 };
        let ptr = &mut my as *mut MyItem as *mut CMenuBaseItem;
        let ev = CEventCallback::new_event(bump, core::ptr::null_mut());
        unsafe { ev.call(ptr) };
        assert_eq!(my.bumps, 1);

        // SET_EVENT_MULTI-аналог: блок |pSelf, pExtra| { ... }
        let mut ev2 = CEventCallback::new();
        let mut counter: i32 = 41;
        set_event_multi!(ev2, |_p_self, p_extra| {
            unsafe { *(p_extra as *mut i32) += 1 };
        });
        ev2.p_extra = &mut counter as *mut i32 as *mut c_void;
        let mut item = CMenuBaseItem::new();
        unsafe { ev2.call(&mut item) };
        assert_eq!(counter, 42);

        // SET_EVENT-аналог: одно выражение с явными именами параметров.
        let mut ev3 = CEventCallback::new();
        set_event!(ev3, |_p_self, p_extra| unsafe { *(p_extra as *mut i32) = 7 });
        ev3.p_extra = &mut counter as *mut i32 as *mut c_void;
        unsafe { ev3.call(&mut item) };
        assert_eq!(counter, 7);
    }
}
