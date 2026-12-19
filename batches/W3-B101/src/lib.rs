//! Порт `xash3d/loader/wine/debugtools.h` (71 строка) — Wine debug-канал:
//! классы сообщений (`DEBUG_CLASS`), биты флагов в `dbch_<channel>` и
//! C-объявления `debugstr_*` / `dbg_header_*` / `dbg_vprintf`.
//!
//! # Граница порта
//! - Заголовок содержит только объявления и макросы: тела `debugstr_an`,
//!   `dbg_header_*`, `dbg_vprintf` и т.д. живут в Wine `debugtools.c`
//!   (в дереве loader его нет) — здесь они объявлены блоком `extern "C"`
//!   с точными C-сигнатурами, как в `W3-B098`/`W3-B082`.
//! - `static inline debugstr_a/debugstr_w` портированы функциями
//!   (`#[inline]`, делегаты с константой `80` из оригинала).
//! - `#include <stdarg.h>` → локальный `va_list` (`dedup`, см. ниже);
//!   `#include "config.h"` в дереве `NO_TRACE_MSGS`/`NO_DEBUG_MSGS` не
//!   определяет (проверено по `xash3d/loader/config.h`), ветки выключения
//!   моделированы Cargo-feature `no_trace_msgs` / `no_debug_msgs`.
//! - `TRACE` сам по себе определён не здесь, а в соседнем
//!   `xash3d/loader/debug.h` (батч `W3-B084`): `printf` под `DEBUG`, иначе
//!   no-op. Здесь он локально воспроизведён с той же семантикой
//!   (`cfg!(debug_assertions)`, помечен `dedup`); `TRACE_`/`WARN_`/`FIXME_`
//!   и `WARN`/`FIXME` сворачиваются в него, `ERR_`/`ERR` — в безусловный
//!   `print!` (аналог `printf` оригинала).
//!
//! # Адаптации макросов к Rust
//! - Токен-пастинг C (`GET_DEBUGGING_##dbcl`, `dbch_##ch`) в стабильном
//!   `macro_rules!` недоступен. `GET_DEBUGGING!` диспетчеризуется по
//!   литеральным токенам (`trace`/`TRACE`/`DBCL_TRACE`, `warn`…, `err`…,
//!   `fixme`…) плюс общий arm с выражением `DEBUG_CLASS`.
//!   `DECLARE_DEBUG_CHANNEL!`/`DEFAULT_DEBUG_CHANNEL!` принимают полное
//!   имя идентификатора (`dbch_<ch>`), а не суффикс канала.
//! - C-вызовы вида `TRACE_(chan)("fmt", …)` в Rust не выразимы (макрос
//!   нельзя «применить» повторно), поэтому канальные варианты принимают
//!   аргументы сразу: `TRACE_!(chan, "fmt", …)`; канал игнорируется,
//!   как игнорируется `X` в оригинале.
//! - `TRACE_ON(X)`/`ERR_ON(X)` в C — `1` (int); макросы разворачиваются в
//!   литерал `1`, в Rust-условиях нужно `!= 0`.
//! - `dbch` всюду — `*const c_char` / `*mut c_char` (C-массив `char[]`
//!   распадается в указатель; `[0]` — первый байт с битами классов).

#![allow(non_snake_case, non_camel_case_types, non_upper_case_globals)]

use std::os::raw::{c_char, c_int, c_void};

// =====================================================================
// dedup: типы из windef.h / stdarg.h / соглашение о GUID
// =====================================================================

/// integrator: dedup with windef.h — C `WCHAR` (`unsigned short`, 16 бит).
pub type WCHAR = u16;
/// integrator: dedup with windef.h — C `LPCSTR` (`const CHAR *`).
pub type LPCSTR = *const c_char;
/// integrator: dedup with windef.h — C `LPCWSTR` (`const WCHAR *`).
pub type LPCWSTR = *const WCHAR;

/// integrator: dedup — `va_list` (`<stdarg.h>`) как opaque alias.
/// Точное представление платформенно (SysV — указатель на `__va_list_tag`,
/// MSVC — `char*`), везде один указатель; реальный разбор списка аргументов
/// обязан опираться на платформенное представление (как в `W2-B003`).
pub type va_list = *mut c_void;

/// integrator: dedup — в этом заголовке только forward-declaration
/// `struct GUID;` (неполный тип, используется лишь как `const GUID*`).
/// Полный layout взят канонический (16 байт, `f4` по смещению 8, как в
/// `W3-B082`); при слиянии заменить одним общим `GUID`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct GUID {
    pub f1: u32,
    pub f2: u16,
    pub f3: u16,
    pub f4: [u8; 8],
}

impl GUID {
    /// Пословная сборка как инициализаторы `GUID` в C (`{f1, f2, f3, f4}`).
    pub const fn new(f1: u32, f2: u16, f3: u16, f4: [u8; 8]) -> Self {
        Self { f1, f2, f3, f4 }
    }
}

// =====================================================================
// DEBUG_CLASS и биты в dbch[]
// =====================================================================

/// C: `enum DEBUG_CLASS { DBCL_FIXME, DBCL_ERR, DBCL_WARN, DBCL_TRACE, DBCL_COUNT };`
///
/// Значения/`#[repr(i32)]` — как int-enum в C. `DBCL_COUNT` — сентинел
/// (число реальных классов), не настоящий класс сообщений.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DEBUG_CLASS {
    DBCL_FIXME = 0,
    DBCL_ERR = 1,
    DBCL_WARN = 2,
    DBCL_TRACE = 3,
    DBCL_COUNT = 4,
}

impl DEBUG_CLASS {
    /// Бит флага класса в `dbch[0]`: C `1 << DBCL_*`.
    pub const fn mask(self) -> c_int {
        1 << (self as c_int)
    }
}

/// C: `GET_DEBUGGING_trace(dbch)` — `((dbch)[0] & (1 << DBCL_TRACE))`;
/// под `NO_TRACE_MSGS` (feature `no_trace_msgs`) — `0`.
///
/// # Safety
/// `dbch` обязан указывать на первый байт валидного `dbch_<channel>[]`.
pub unsafe fn get_debugging_trace(dbch: *const c_char) -> c_int {
    if cfg!(feature = "no_trace_msgs") {
        0
    } else {
        (*dbch as c_int) & DEBUG_CLASS::DBCL_TRACE.mask()
    }
}

/// C: `GET_DEBUGGING_warn(dbch)` — `((dbch)[0] & (1 << DBCL_WARN))`;
/// под `NO_DEBUG_MSGS` (feature `no_debug_msgs`) — `0`.
///
/// # Safety
/// См. [`get_debugging_trace`].
pub unsafe fn get_debugging_warn(dbch: *const c_char) -> c_int {
    if cfg!(feature = "no_debug_msgs") {
        0
    } else {
        (*dbch as c_int) & DEBUG_CLASS::DBCL_WARN.mask()
    }
}

/// C: `GET_DEBUGGING_fixme(dbch)` — `((dbch)[0] & (1 << DBCL_FIXME))`;
/// под `NO_DEBUG_MSGS` (feature `no_debug_msgs`) — `0`.
///
/// # Safety
/// См. [`get_debugging_trace`].
pub unsafe fn get_debugging_fixme(dbch: *const c_char) -> c_int {
    if cfg!(feature = "no_debug_msgs") {
        0
    } else {
        (*dbch as c_int) & DEBUG_CLASS::DBCL_FIXME.mask()
    }
}

/// C: `GET_DEBUGGING_err(dbch)` — `((dbch)[0] & (1 << DBCL_ERR))`
/// (безусловно, «define error macro regardless of what is configured»).
///
/// # Safety
/// См. [`get_debugging_trace`].
pub unsafe fn get_debugging_err(dbch: *const c_char) -> c_int {
    (*dbch as c_int) & DEBUG_CLASS::DBCL_ERR.mask()
}

/// Общий диспетчер C: `GET_DEBUGGING(dbcl, dbch)` (токен-пастинг заменён
/// параметром-enum; для литеральных токенов есть макрос [`GET_DEBUGGING!`]).
///
/// # Safety
/// См. [`get_debugging_trace`].
pub unsafe fn get_debugging(dbcl: DEBUG_CLASS, dbch: *const c_char) -> c_int {
    match dbcl {
        DEBUG_CLASS::DBCL_TRACE if cfg!(feature = "no_trace_msgs") => 0,
        DEBUG_CLASS::DBCL_WARN | DEBUG_CLASS::DBCL_FIXME
            if cfg!(feature = "no_debug_msgs") =>
        {
            0
        }
        _ => (*dbch as c_int) & dbcl.mask(),
    }
}

/// C: `SET_DEBUGGING(dbcl, dbch, on)` —
/// `(on) ? ((dbch)[0] |= 1 << dbcl) : ((dbch)[0] &= ~(1 << dbcl))`.
/// Безусловно (от `NO_*_MSGS` не зависит). Возвращает новое значение
/// `dbch[0]`, как присваивающее выражение в тернарнике оригинала.
///
/// # Safety
/// `dbch` обязан указывать на первый байт валидного `dbch_<channel>[]`.
pub unsafe fn set_debugging(dbcl: DEBUG_CLASS, dbch: *mut c_char, on: bool) -> c_char {
    let mask = dbcl.mask() as c_char;
    if on {
        *dbch |= mask;
    } else {
        *dbch &= !mask;
    }
    *dbch
}

// =====================================================================
// GET_DEBUGGING_* / GET_DEBUGGING / SET_DEBUGGING как макросы
// =====================================================================

/// `GET_DEBUGGING_trace(dbch)`; под `no_trace_msgs` — `0` (аргумент не
/// вычисляется, как в C-препроцессоре).
#[cfg(not(feature = "no_trace_msgs"))]
#[macro_export]
macro_rules! GET_DEBUGGING_trace {
    ($dbch:expr) => {
        unsafe { $crate::get_debugging_trace($dbch) }
    };
}
#[cfg(feature = "no_trace_msgs")]
#[macro_export]
macro_rules! GET_DEBUGGING_trace {
    ($dbch:expr) => {
        0
    };
}

/// `GET_DEBUGGING_warn(dbch)`; под `no_debug_msgs` — `0` (аргумент не
/// вычисляется, как в C-препроцессоре).
#[cfg(not(feature = "no_debug_msgs"))]
#[macro_export]
macro_rules! GET_DEBUGGING_warn {
    ($dbch:expr) => {
        unsafe { $crate::get_debugging_warn($dbch) }
    };
}
#[cfg(feature = "no_debug_msgs")]
#[macro_export]
macro_rules! GET_DEBUGGING_warn {
    ($dbch:expr) => {
        0
    };
}

/// `GET_DEBUGGING_fixme(dbch)`; под `no_debug_msgs` — `0` (аргумент не
/// вычисляется, как в C-препроцессоре).
#[cfg(not(feature = "no_debug_msgs"))]
#[macro_export]
macro_rules! GET_DEBUGGING_fixme {
    ($dbch:expr) => {
        unsafe { $crate::get_debugging_fixme($dbch) }
    };
}
#[cfg(feature = "no_debug_msgs")]
#[macro_export]
macro_rules! GET_DEBUGGING_fixme {
    ($dbch:expr) => {
        0
    };
}

/// `GET_DEBUGGING_err(dbch)` — безусловно, как в оригинале.
#[macro_export]
macro_rules! GET_DEBUGGING_err {
    ($dbch:expr) => {
        unsafe { $crate::get_debugging_err($dbch) }
    };
}

/// `GET_DEBUGGING(dbcl, dbch)`: `dbcl` — литеральный токен суффикса
/// (`trace`/`TRACE`/`DBCL_TRACE`, `warn`…, `err`…, `fixme`…) либо
/// выражение типа [`DEBUG_CLASS`] (последний arm).
#[macro_export]
macro_rules! GET_DEBUGGING {
    (trace, $dbch:expr) => {
        $crate::GET_DEBUGGING_trace!($dbch)
    };
    (TRACE, $dbch:expr) => {
        $crate::GET_DEBUGGING_trace!($dbch)
    };
    (DBCL_TRACE, $dbch:expr) => {
        $crate::GET_DEBUGGING_trace!($dbch)
    };
    (err, $dbch:expr) => {
        $crate::GET_DEBUGGING_err!($dbch)
    };
    (ERR, $dbch:expr) => {
        $crate::GET_DEBUGGING_err!($dbch)
    };
    (DBCL_ERR, $dbch:expr) => {
        $crate::GET_DEBUGGING_err!($dbch)
    };
    (warn, $dbch:expr) => {
        $crate::GET_DEBUGGING_warn!($dbch)
    };
    (WARN, $dbch:expr) => {
        $crate::GET_DEBUGGING_warn!($dbch)
    };
    (DBCL_WARN, $dbch:expr) => {
        $crate::GET_DEBUGGING_warn!($dbch)
    };
    (fixme, $dbch:expr) => {
        $crate::GET_DEBUGGING_fixme!($dbch)
    };
    (FIXME, $dbch:expr) => {
        $crate::GET_DEBUGGING_fixme!($dbch)
    };
    (DBCL_FIXME, $dbch:expr) => {
        $crate::GET_DEBUGGING_fixme!($dbch)
    };
    ($dbcl:expr, $dbch:expr) => {
        unsafe { $crate::get_debugging($dbcl, $dbch) }
    };
}

/// `SET_DEBUGGING(dbcl, dbch, on)`: `dbcl` — [`DEBUG_CLASS`],
/// `dbch` — `*mut c_char`, `on` — `bool` (в C — любой int).
#[macro_export]
macro_rules! SET_DEBUGGING {
    ($dbcl:expr, $dbch:expr, $on:expr) => {
        unsafe { $crate::set_debugging($dbcl, $dbch, $on) }
    };
}

// =====================================================================
// Объявления функций (определения — Wine debugtools.c, вне заголовка)
// =====================================================================

unsafe extern "C" {
    /// C: `LPCSTR debugstr_an( LPCSTR s, int n );`
    pub fn debugstr_an(s: LPCSTR, n: c_int) -> LPCSTR;
    /// C: `LPCSTR debugstr_wn( LPCWSTR s, int n );`
    pub fn debugstr_wn(s: LPCWSTR, n: c_int) -> LPCSTR;
    /// C: `LPCSTR debugres_a( LPCSTR res );`
    pub fn debugres_a(res: LPCSTR) -> LPCSTR;
    /// C: `LPCSTR debugres_w( LPCWSTR res );`
    pub fn debugres_w(res: LPCWSTR) -> LPCSTR;
    /// C: `LPCSTR debugstr_guid( const struct GUID *id );`
    pub fn debugstr_guid(id: *const GUID) -> LPCSTR;
    /// C: `LPCSTR debugstr_hex_dump( const void *ptr, int len );`
    pub fn debugstr_hex_dump(ptr: *const c_void, len: c_int) -> LPCSTR;
    /// C: `int dbg_header_err( const char *dbg_channel, const char *func );`
    pub fn dbg_header_err(dbg_channel: *const c_char, func: *const c_char) -> c_int;
    /// C: `int dbg_header_warn( const char *dbg_channel, const char *func );`
    pub fn dbg_header_warn(dbg_channel: *const c_char, func: *const c_char) -> c_int;
    /// C: `int dbg_header_fixme( const char *dbg_channel, const char *func );`
    pub fn dbg_header_fixme(dbg_channel: *const c_char, func: *const c_char) -> c_int;
    /// C: `int dbg_header_trace( const char *dbg_channel, const char *func );`
    pub fn dbg_header_trace(dbg_channel: *const c_char, func: *const c_char) -> c_int;
    /// C: `int dbg_vprintf( const char *format, va_list args );`
    pub fn dbg_vprintf(format: *const c_char, args: va_list) -> c_int;
}

/// C: `static inline LPCSTR debugstr_a( LPCSTR s ) { return debugstr_an( s, 80 ); }`
///
/// # Safety
/// Как у [`debugstr_an`]: `s` — валидная NUL-терминированная строка либо
/// обрабатывается реализацией как в C; возвращённая строка живёт лишь
/// до следующего вызова (переиспользуемый буфер, см. комментарий в C).
#[inline]
pub unsafe fn debugstr_a(s: LPCSTR) -> LPCSTR {
    debugstr_an(s, 80)
}

/// C: `static inline LPCSTR debugstr_w( LPCWSTR s ) { return debugstr_wn( s, 80 ); }`
///
/// # Safety
/// См. [`debugstr_a`].
#[inline]
pub unsafe fn debugstr_w(s: LPCWSTR) -> LPCSTR {
    debugstr_wn(s, 80)
}

// =====================================================================
// TRACE-группа: TRACE из loader/debug.h + сворачивание в него
// =====================================================================

/// integrator: dedup with loader/debug.h (батч `W3-B084`) — `TRACE`:
/// в debug-сборке `printf`-аналог (`print!`), иначе no-op (аргументы
/// выбрасываются, как в C при неопределённом `DEBUG`).
#[cfg(debug_assertions)]
#[macro_export]
macro_rules! TRACE {
    ($($t:tt)*) => {
        print!($($t)*)
    };
}
#[cfg(not(debug_assertions))]
#[macro_export]
macro_rules! TRACE {
    ($($t:tt)*) => {{}};
}

/// C: `#define WARN TRACE` — свёртка в [`TRACE!`].
#[macro_export]
macro_rules! WARN {
    ($($t:tt)*) => {
        $crate::TRACE!($($t)*)
    };
}

/// C: `#define FIXME TRACE` — свёртка в [`TRACE!`].
#[macro_export]
macro_rules! FIXME {
    ($($t:tt)*) => {
        $crate::TRACE!($($t)*)
    };
}

/// C: `#define TRACE_(X) TRACE` — канал `X` отбрасывается; в Rust
/// аргументы передаются сразу после канала: `TRACE_!(chan, "fmt", …)`.
#[macro_export]
macro_rules! TRACE_ {
    ($ch:ident, $($t:tt)*) => {
        $crate::TRACE!($($t)*)
    };
}

/// C: `#define WARN_(X) TRACE` — канал отбрасывается (см. [`TRACE_!`]).
#[macro_export]
macro_rules! WARN_ {
    ($ch:ident, $($t:tt)*) => {
        $crate::TRACE!($($t)*)
    };
}

/// C: `#define FIXME_(X) TRACE` — канал отбрасывается (см. [`TRACE_!`]).
#[macro_export]
macro_rules! FIXME_ {
    ($ch:ident, $($t:tt)*) => {
        $crate::TRACE!($($t)*)
    };
}

/// C: `#define ERR printf` — безусловная печать (аналог `printf`).
#[macro_export]
macro_rules! ERR {
    ($($t:tt)*) => {
        print!($($t)*)
    };
}

/// C: `#define ERR_(X) printf` — канал отбрасывается, печать безусловна
/// (см. форму вызова у [`TRACE_!`]).
#[macro_export]
macro_rules! ERR_ {
    ($ch:ident, $($t:tt)*) => {
        print!($($t)*)
    };
}

/// C: `#define TRACE_ON(X) 1` — всегда `1`; в Rust-условии: `!= 0`.
#[macro_export]
macro_rules! TRACE_ON {
    ($ch:ident) => {
        1
    };
    ($ch:expr) => {
        1
    };
}

/// C: `#define ERR_ON(X) 1` — всегда `1`; в Rust-условии: `!= 0`.
#[macro_export]
macro_rules! ERR_ON {
    ($ch:ident) => {
        1
    };
    ($ch:expr) => {
        1
    };
}

// =====================================================================
// Объявление каналов
// =====================================================================

/// Sync-обёртка для `__dbch_default` из [`DEFAULT_DEBUG_CHANNEL!`]:
/// голый `*const c_char` не `Sync`, а `static` обязан им быть (E0277).
/// Семантика та же — хранит адрес канала; разыменование по-прежнему
/// требует `unsafe` на стороне читателя. Обёртка лишь разрешает
/// разделять сам указатель между потоками, не сам `dbch[]`.
#[repr(transparent)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DbchDefaultPtr(pub *const c_char);

// SAFETY: указатель общий неизменяемый (`*const`); запись в канал идёт
// только через `unsafe`-доступы к самому `dbch_<ch>[]` извне.
// Разделять/передавать значение указателя между потоками безопасно.
unsafe impl Send for DbchDefaultPtr {}
unsafe impl Sync for DbchDefaultPtr {}

impl DbchDefaultPtr {
    /// Обёртка вокруг адреса канала.
    pub const fn new(ptr: *const c_char) -> Self {
        Self(ptr)
    }

    /// Исходный указатель на первый байт канала.
    pub const fn as_ptr(self) -> *const c_char {
        self.0
    }
}

/// C: `#define DECLARE_DEBUG_CHANNEL(ch) extern char dbch_##ch[];`
/// Токен-пастинга нет: аргумент — полное имя (`dbch_<ch>`), неполный
/// массив C-массива представлен `[c_char; 0]` (адрес первого элемента —
/// тот же, что у C-массива).
#[macro_export]
macro_rules! DECLARE_DEBUG_CHANNEL {
    ($name:ident) => {
        extern "C" {
            pub static mut $name: [::std::os::raw::c_char; 0];
        }
    };
}

/// C: `#define DEFAULT_DEBUG_CHANNEL(ch) extern char dbch_##ch[]; \
/// static char * const __dbch_default = dbch_##ch;`
/// Как и в C, имя `__dbch_default` одно на область видимости (один
/// default-канал на модуль). Аргумент — полное имя `dbch_<ch>`.
/// FIX (E0277): значение хранится в [`DbchDefaultPtr`] — открытой
/// `Sync`-обёртке над тем же `*const c_char`; читать через `.as_ptr()`
/// (или `.0`), сам адрес и момент инициализации не изменились.
#[macro_export]
macro_rules! DEFAULT_DEBUG_CHANNEL {
    ($name:ident) => {
        extern "C" {
            pub static mut $name: [::std::os::raw::c_char; 0];
        }
        #[allow(non_upper_case_globals)]
        static __dbch_default: $crate::DbchDefaultPtr =
            $crate::DbchDefaultPtr::new(
                ::std::ptr::addr_of!($name) as *const ::std::os::raw::c_char,
            );
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::size_of;

    // Определение символа канала для DEFAULT_DEBUG_CHANNEL!: extern-
    // объявление макроса ссылается на символ `dbch_defchan`, здесь он
    // предоставлен (только в тестовой сборке).
    #[no_mangle]
    #[allow(non_upper_case_globals)]
    pub static mut dbch_defchan: [c_char; 1] = [8];

    #[allow(dead_code)]
    mod chans {
        crate::DECLARE_DEBUG_CHANNEL!(dbch_testchan);
    }

    mod defchan {
        crate::DEFAULT_DEBUG_CHANNEL!(dbch_defchan);

        pub fn default_ptr() -> *const std::os::raw::c_char {
            __dbch_default.as_ptr()
        }
    }

    #[test]
    fn debug_class_values_and_masks() {
        assert_eq!(DEBUG_CLASS::DBCL_FIXME as c_int, 0);
        assert_eq!(DEBUG_CLASS::DBCL_ERR as c_int, 1);
        assert_eq!(DEBUG_CLASS::DBCL_WARN as c_int, 2);
        assert_eq!(DEBUG_CLASS::DBCL_TRACE as c_int, 3);
        assert_eq!(DEBUG_CLASS::DBCL_COUNT as c_int, 4);
        assert_eq!(size_of::<DEBUG_CLASS>(), size_of::<c_int>());
        assert_eq!(DEBUG_CLASS::DBCL_FIXME.mask(), 1);
        assert_eq!(DEBUG_CLASS::DBCL_ERR.mask(), 2);
        assert_eq!(DEBUG_CLASS::DBCL_WARN.mask(), 4);
        assert_eq!(DEBUG_CLASS::DBCL_TRACE.mask(), 8);
    }

    fn expected_trace_bit() -> c_int {
        if cfg!(feature = "no_trace_msgs") { 0 } else { 8 }
    }
    fn expected_debug_bit(bit: c_int) -> c_int {
        if cfg!(feature = "no_debug_msgs") { 0 } else { bit }
    }

    #[test]
    fn getters_read_bits_of_first_byte() {
        // Все четыре бита выставлены.
        let ch: c_char = 0b1111;
        let p = &ch as *const c_char;
        // SAFETY: p указывает на живую локальную переменную.
        unsafe {
            assert_eq!(get_debugging_trace(p), expected_trace_bit());
            assert_eq!(get_debugging_warn(p), expected_debug_bit(4));
            assert_eq!(get_debugging_fixme(p), expected_debug_bit(1));
            assert_eq!(get_debugging_err(p), 2);
            assert_eq!(get_debugging(DEBUG_CLASS::DBCL_ERR, p), 2);
            assert_eq!(
                get_debugging(DEBUG_CLASS::DBCL_TRACE, p),
                expected_trace_bit()
            );
        }
        let zero: c_char = 0;
        let pz = &zero as *const c_char;
        // SAFETY: см. выше.
        unsafe {
            assert_eq!(get_debugging_trace(pz), 0);
            assert_eq!(get_debugging_warn(pz), 0);
            assert_eq!(get_debugging_fixme(pz), 0);
            assert_eq!(get_debugging_err(pz), 0);
        }
    }

    #[test]
    fn set_debugging_toggles_bits_and_returns_new_byte() {
        let mut ch: c_char = 0;
        let p = &mut ch as *mut c_char;
        // SAFETY: p указывает на живую локальную переменную.
        unsafe {
            assert_eq!(set_debugging(DEBUG_CLASS::DBCL_TRACE, p, true), 8);
            assert_eq!(set_debugging(DEBUG_CLASS::DBCL_WARN, p, true), 12);
            assert_eq!(set_debugging(DEBUG_CLASS::DBCL_ERR, p, true), 14);
            assert_eq!(set_debugging(DEBUG_CLASS::DBCL_TRACE, p, false), 6);
            assert_eq!(ch, 6);
            // Повторное снятие уже снятого бита — no-op.
            assert_eq!(set_debugging(DEBUG_CLASS::DBCL_TRACE, p, false), 6);
        }
    }

    #[test]
    fn get_set_macros_and_dispatch() {
        let mut ch: c_char = 0;
        let p = &mut ch as *mut c_char;
        // SAFETY: p указывает на живую локальную переменную; макросы
        // сами оборачивают вызовы в unsafe-блоки.
        unsafe {
            assert_eq!(crate::SET_DEBUGGING!(DEBUG_CLASS::DBCL_TRACE, p, true), 8);
            assert_eq!(crate::GET_DEBUGGING_trace!(p), expected_trace_bit());
            assert_eq!(crate::GET_DEBUGGING_warn!(p), 0);
            assert_eq!(crate::GET_DEBUGGING_fixme!(p), 0);
            assert_eq!(crate::GET_DEBUGGING_err!(p), 0);
            // Литеральные токены (суффикс / верх регистр / имя варианта).
            assert_eq!(crate::GET_DEBUGGING!(trace, p), expected_trace_bit());
            assert_eq!(crate::GET_DEBUGGING!(TRACE, p), expected_trace_bit());
            assert_eq!(
                crate::GET_DEBUGGING!(DBCL_TRACE, p),
                expected_trace_bit()
            );
            assert_eq!(crate::GET_DEBUGGING!(err, p), 0);
            assert_eq!(crate::GET_DEBUGGING!(warn, p), 0);
            assert_eq!(crate::GET_DEBUGGING!(fixme, p), 0);
            // Общий arm с выражением DEBUG_CLASS.
            assert_eq!(
                crate::GET_DEBUGGING!(DEBUG_CLASS::DBCL_TRACE, p),
                expected_trace_bit()
            );
            assert_eq!(crate::SET_DEBUGGING!(DEBUG_CLASS::DBCL_TRACE, p, false), 0);
            assert_eq!(ch, 0);
        }
    }

    #[test]
    fn trace_on_err_on_are_one() {
        assert_eq!(crate::TRACE_ON!(somechan), 1);
        assert_eq!(crate::ERR_ON!(otherchan), 1);
        assert!(crate::TRACE_ON!(somechan) != 0);
    }

    #[test]
    fn log_macros_expand() {
        crate::TRACE!("trace {}", 1);
        crate::TRACE_!(somechan, "trace_ {}", 2);
        crate::WARN!("warn {}", 3);
        crate::WARN_!(somechan, "warn_ {}", 4);
        crate::FIXME!("fixme {}", 5);
        crate::FIXME_!(somechan, "fixme_ {}", 6);
        crate::ERR!("err {}", 7);
        crate::ERR_!(somechan, "err_ {}", 8);
    }

    #[test]
    fn default_debug_channel_macro_points_at_channel() {
        // FIX E0277: обёртка `static`-совместима и не меняет layout.
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<DbchDefaultPtr>();
        assert_eq!(size_of::<DbchDefaultPtr>(), size_of::<*const c_char>());
        let p = defchan::default_ptr();
        let expect =
            // SAFETY: dbch_defchan — живой статик этого теста.
            unsafe { std::ptr::addr_of!(dbch_defchan) as *const c_char };
        assert_eq!(p, expect);
        // SAFETY: p указывает на dbch_defchan ([8]).
        assert_eq!(unsafe { *p }, 8);
        // Канал из DECLARE_DEBUG_CHANNEL! только объявлен (см. mod chans):
        // символ не определён и не адресуется — иначе понадобился бы свой
        // #[no_mangle]-дефайн, как у dbch_defchan выше.
    }

    #[test]
    fn dedup_types_layout() {
        assert_eq!(size_of::<GUID>(), 16);
        assert_eq!(size_of::<va_list>(), size_of::<usize>());
        assert_eq!(size_of::<WCHAR>(), 2);
        let g = GUID::new(1, 2, 3, [4; 8]);
        assert_eq!(g.f4[0], 4);
    }
}
