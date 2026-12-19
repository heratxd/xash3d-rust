//! Порт `xash3d/ports/msvc6/stdint.h` (260 строк) — MSVC6-шим `stdint.h`
//! (Alexander Chemeris, ISO C9x / WG14/N1124), подключался только для
//! старых MSVC (`_MSC_VER < 1600`, т.е. до VS2010 со своим `<stdint.h>`)
//! и только без `XASH_SDL`.
//!
//! В Rust весь этот шим не нужен: примитивные `core` типы `i8..i64`/`u8..u64`
//! уже есть, а `isize`/`usize` — указательные. Крейт даёт лишь те же имена
//! типов и констант, что в заголовке, чтобы портированный код мог ссылаться
//! на `int32_t`, `INT32_MIN` и т.п.
//!
//! # Mapping table (C-имя -> Rust core)
//!
//! | C (stdint.h, MSVC6) | Rust | Примечание |
//!---|---|---|
//! | `int8_t`/`uint8_t` | `i8`/`u8` | exact-width |
//! | `int16_t`/`uint16_t` | `i16`/`u16` | exact-width |
//! | `int32_t`/`uint32_t` | `i32`/`u32` | exact-width |
//! | `int64_t`/`uint64_t` | `i64`/`u64` | exact-width (`__int64`) |
//! | `int_least{8,16,32,64}_t`, `uint_least*_t` | = exact | в шиме просто `typedef` exact |
//! | `int_fast{8,16,32,64}_t`, `uint_fast*_t` | = exact | в шиме просто `typedef` exact (НЕ fastest именно MSVC; на Linux/glibc fast-типы шире) |
//! | `intptr_t`/`uintptr_t` | `isize`/`usize` | `_WIN64`: i64/u64, иначе i32/u32; `isize/usize` совпадают на любом таргете |
//! | `intmax_t`/`uintmax_t` | `i64`/`u64` | greatest-width = 64 бит на MSVC |
//! | `INT*_MIN/MAX`, `UINT*_MAX` | `i8::MIN`, `u64::MAX` и т.д. | макросы `_I8_MIN`/`_UI64_MAX` MSVC = примитивные MIN/MAX Rust |
//! | `INTPTR_*`/`UINTPTR_MAX` | `isize::MIN/MAX`, `usize::MAX` | по ширине указателя |
//! | `INTMAX_*`/`UINTMAX_MAX` | `i64::MIN/MAX`, `u64::MAX` | |
//! | `PTRDIFF_MIN/MAX` | `isize::MIN/MAX` | `_WIN64` i64 / 32-бит i32 |
//! | `SIG_ATOMIC_MIN/MAX` | `i32::MIN/MAX` | `INT_MIN/INT_MAX` из `<limits.h>`; `sig_atomic_t` в Rust нет |
//! | `SIZE_MAX` | `usize::MAX` | |
//! | `WCHAR_MIN/MAX`, `WINT_MIN/MAX` | `0` / `u16::MAX` | как в шиме (`_UI16_MAX`); Windows wchar/wint = 16 бит. На Linux `wchar_t` — i32, `wint_t` — u32 (см. SUMMARY) |
//! | `INT8_C(v)` ... `UINT64_C(v)` | макросы `INT8_C!` ... | суффиксная лексема C (`val##i8`) -> `(v as i8)`; литерал и так выводится |
//! | `INTMAX_C`/`UINTMAX_C` | макросы = `INT64_C`/`UINT64_C` | с `#ifndef`-гарандами против boost |
//!
//! Не портировано (нет смысла в Rust): гарды `_MSC_VER`/`_WIN64`/`_W64`
//! (`__w64`), `#error "only with MSVC"`, обёртка `<wchar.h>` в `extern "C"`,
//! `__STDC_LIMIT_MACROS`/`__STDC_CONSTANT_MACROS` (в Rust всё безусловно,
//! `std`/`core` всегда доступны), ветка `_MSC_VER >= 1600` с системным
//! `<stdint.h>`, гард `XASH_SDL`.

#![allow(non_camel_case_types)]

//-----------------------------------------------------------------------------
// 7.18.1.1 Exact-width integer types (stdint.h:81-96)
//-----------------------------------------------------------------------------

/// `typedef signed char/__int8 int8_t`
pub type int8_t = i8;
/// `typedef signed short/__int16 int16_t`
pub type int16_t = i16;
/// `typedef signed int/__int32 int32_t`
pub type int32_t = i32;
/// `typedef signed __int64 int64_t`
pub type int64_t = i64;
/// `typedef unsigned char/__int8 uint8_t`
pub type uint8_t = u8;
/// `typedef unsigned short/__int16 uint16_t`
pub type uint16_t = u16;
/// `typedef unsigned int/__int32 uint32_t`
pub type uint32_t = u32;
/// `typedef unsigned __int64 uint64_t`
pub type uint64_t = u64;

//-----------------------------------------------------------------------------
// 7.18.1.2 Minimum-width integer types (stdint.h:100-107): typedef exact
//-----------------------------------------------------------------------------

/// `typedef int8_t int_least8_t`
pub type int_least8_t = int8_t;
/// `typedef int16_t int_least16_t`
pub type int_least16_t = int16_t;
/// `typedef int32_t int_least32_t`
pub type int_least32_t = int32_t;
/// `typedef int64_t int_least64_t`
pub type int_least64_t = int64_t;
/// `typedef uint8_t uint_least8_t`
pub type uint_least8_t = uint8_t;
/// `typedef uint16_t uint_least16_t`
pub type uint_least16_t = uint16_t;
/// `typedef uint32_t uint_least32_t`
pub type uint_least32_t = uint32_t;
/// `typedef uint64_t uint_least64_t`
pub type uint_least64_t = uint64_t;

//-----------------------------------------------------------------------------
// 7.18.1.3 Fastest minimum-width integer types (stdint.h:110-117): typedef exact
//-----------------------------------------------------------------------------

/// `typedef int8_t int_fast8_t`
pub type int_fast8_t = int8_t;
/// `typedef int16_t int_fast16_t`
pub type int_fast16_t = int16_t;
/// `typedef int32_t int_fast32_t`
pub type int_fast32_t = int32_t;
/// `typedef int64_t int_fast64_t`
pub type int_fast64_t = int64_t;
/// `typedef uint8_t uint_fast8_t`
pub type uint_fast8_t = uint8_t;
/// `typedef uint16_t uint_fast16_t`
pub type uint_fast16_t = uint16_t;
/// `typedef uint32_t uint_fast32_t`
pub type uint_fast32_t = uint32_t;
/// `typedef uint64_t uint_fast64_t`
pub type uint_fast64_t = uint64_t;

//-----------------------------------------------------------------------------
// 7.18.1.4 Integer types capable of holding object pointers (stdint.h:120-126)
//-----------------------------------------------------------------------------

/// `intptr_t`: `_WIN64` => i64, иначе i32. `isize` даёт то же на любом таргете.
pub type intptr_t = isize;
/// `uintptr_t`: `_WIN64` => u64, иначе u32.
pub type uintptr_t = usize;

//-----------------------------------------------------------------------------
// 7.18.1.5 Greatest-width integer types (stdint.h:129-130)
//-----------------------------------------------------------------------------

/// `typedef int64_t intmax_t`
pub type intmax_t = i64;
/// `typedef uint64_t uintmax_t`
pub type uintmax_t = u64;

//-----------------------------------------------------------------------------
// 7.18.2.1 Limits of exact-width integer types (stdint.h:138-149)
//-----------------------------------------------------------------------------

/// `INT8_MIN` (`(int8_t)_I8_MIN`)
pub const INT8_MIN: int8_t = i8::MIN;
/// `INT8_MAX` (`_I8_MAX`)
pub const INT8_MAX: int8_t = i8::MAX;
/// `INT16_MIN`
pub const INT16_MIN: int16_t = i16::MIN;
/// `INT16_MAX`
pub const INT16_MAX: int16_t = i16::MAX;
/// `INT32_MIN`
pub const INT32_MIN: int32_t = i32::MIN;
/// `INT32_MAX`
pub const INT32_MAX: int32_t = i32::MAX;
/// `INT64_MIN`
pub const INT64_MIN: int64_t = i64::MIN;
/// `INT64_MAX`
pub const INT64_MAX: int64_t = i64::MAX;
/// `UINT8_MAX`
pub const UINT8_MAX: uint8_t = u8::MAX;
/// `UINT16_MAX`
pub const UINT16_MAX: uint16_t = u16::MAX;
/// `UINT32_MAX`
pub const UINT32_MAX: uint32_t = u32::MAX;
/// `UINT64_MAX`
pub const UINT64_MAX: uint64_t = u64::MAX;

//-----------------------------------------------------------------------------
// 7.18.2.2 Limits of minimum-width integer types (stdint.h:152-163): = exact
//-----------------------------------------------------------------------------

/// `INT_LEAST8_MIN` = `INT8_MIN`
pub const INT_LEAST8_MIN: int_least8_t = INT8_MIN;
/// `INT_LEAST8_MAX` = `INT8_MAX`
pub const INT_LEAST8_MAX: int_least8_t = INT8_MAX;
/// `INT_LEAST16_MIN` = `INT16_MIN`
pub const INT_LEAST16_MIN: int_least16_t = INT16_MIN;
/// `INT_LEAST16_MAX` = `INT16_MAX`
pub const INT_LEAST16_MAX: int_least16_t = INT16_MAX;
/// `INT_LEAST32_MIN` = `INT32_MIN`
pub const INT_LEAST32_MIN: int_least32_t = INT32_MIN;
/// `INT_LEAST32_MAX` = `INT32_MAX`
pub const INT_LEAST32_MAX: int_least32_t = INT32_MAX;
/// `INT_LEAST64_MIN` = `INT64_MIN`
pub const INT_LEAST64_MIN: int_least64_t = INT64_MIN;
/// `INT_LEAST64_MAX` = `INT64_MAX`
pub const INT_LEAST64_MAX: int_least64_t = INT64_MAX;
/// `UINT_LEAST8_MAX` = `UINT8_MAX`
pub const UINT_LEAST8_MAX: uint_least8_t = UINT8_MAX;
/// `UINT_LEAST16_MAX` = `UINT16_MAX`
pub const UINT_LEAST16_MAX: uint16_t = UINT16_MAX;
/// `UINT_LEAST32_MAX` = `UINT32_MAX`
pub const UINT_LEAST32_MAX: uint_least32_t = UINT32_MAX;
/// `UINT_LEAST64_MAX` = `UINT64_MAX`
pub const UINT_LEAST64_MAX: uint_least64_t = UINT64_MAX;

//-----------------------------------------------------------------------------
// 7.18.2.3 Limits of fastest minimum-width integer types (stdint.h:166-177)
//-----------------------------------------------------------------------------

/// `INT_FAST8_MIN` = `INT8_MIN`
pub const INT_FAST8_MIN: int_fast8_t = INT8_MIN;
/// `INT_FAST8_MAX` = `INT8_MAX`
pub const INT_FAST8_MAX: int_fast8_t = INT8_MAX;
/// `INT_FAST16_MIN` = `INT16_MIN`
pub const INT_FAST16_MIN: int_fast16_t = INT16_MIN;
/// `INT_FAST16_MAX` = `INT16_MAX`
pub const INT_FAST16_MAX: int_fast16_t = INT16_MAX;
/// `INT_FAST32_MIN` = `INT32_MIN`
pub const INT_FAST32_MIN: int_fast32_t = INT32_MIN;
/// `INT_FAST32_MAX` = `INT32_MAX`
pub const INT_FAST32_MAX: int_fast32_t = INT32_MAX;
/// `INT_FAST64_MIN` = `INT64_MIN`
pub const INT_FAST64_MIN: int_fast64_t = INT64_MIN;
/// `INT_FAST64_MAX` = `INT64_MAX`
pub const INT_FAST64_MAX: int_fast64_t = INT64_MAX;
/// `UINT_FAST8_MAX` = `UINT8_MAX`
pub const UINT_FAST8_MAX: uint_fast8_t = UINT8_MAX;
/// `UINT_FAST16_MAX` = `UINT16_MAX`
pub const UINT_FAST16_MAX: uint_fast16_t = UINT16_MAX;
/// `UINT_FAST32_MAX` = `UINT32_MAX`
pub const UINT_FAST32_MAX: uint_fast32_t = UINT32_MAX;
/// `UINT_FAST64_MAX` = `UINT64_MAX`
pub const UINT_FAST64_MAX: uint_fast64_t = UINT64_MAX;

//-----------------------------------------------------------------------------
// 7.18.2.4 Limits of integer types capable of holding object pointers
// (stdint.h:180-188)
//-----------------------------------------------------------------------------

/// `INTPTR_MIN`: `_WIN64` => `INT64_MIN`, иначе `INT32_MIN`; здесь `isize::MIN`.
pub const INTPTR_MIN: intptr_t = isize::MIN;
/// `INTPTR_MAX`
pub const INTPTR_MAX: intptr_t = isize::MAX;
/// `UINTPTR_MAX`
pub const UINTPTR_MAX: uintptr_t = usize::MAX;

//-----------------------------------------------------------------------------
// 7.18.2.5 Limits of greatest-width integer types (stdint.h:191-193)
//-----------------------------------------------------------------------------

/// `INTMAX_MIN` = `INT64_MIN`
pub const INTMAX_MIN: intmax_t = INT64_MIN;
/// `INTMAX_MAX` = `INT64_MAX`
pub const INTMAX_MAX: intmax_t = INT64_MAX;
/// `UINTMAX_MAX` = `UINT64_MAX`
pub const UINTMAX_MAX: uintmax_t = UINT64_MAX;

//-----------------------------------------------------------------------------
// 7.18.3 Limits of other integer types (stdint.h:198-225)
//-----------------------------------------------------------------------------

/// `PTRDIFF_MIN`: `_WIN64` => `_I64_MIN`, иначе `_I32_MIN`; здесь `isize::MIN`.
pub const PTRDIFF_MIN: isize = isize::MIN;
/// `PTRDIFF_MAX`
pub const PTRDIFF_MAX: isize = isize::MAX;
/// `SIG_ATOMIC_MIN` = `INT_MIN` (`<limits.h>`); в Rust `sig_atomic_t` нет, MSVC/Linux `int` = i32.
pub const SIG_ATOMIC_MIN: i32 = i32::MIN;
/// `SIG_ATOMIC_MAX` = `INT_MAX`
pub const SIG_ATOMIC_MAX: i32 = i32::MAX;
/// `SIZE_MAX`: `_WIN64` => `_UI64_MAX`, иначе `_UI32_MAX`; здесь `usize::MAX`.
pub const SIZE_MAX: usize = usize::MAX;
/// `WCHAR_MIN` = 0 (Windows `wchar_t` беззнаковый 16-бит). На Linux `wchar_t` — i32, см. SUMMARY.
pub const WCHAR_MIN: u16 = u16::MIN;
/// `WCHAR_MAX` = `_UI16_MAX`
pub const WCHAR_MAX: u16 = u16::MAX;
/// `WINT_MIN` = 0 (Windows `wint_t` = 16 бит). На Linux `wint_t` — u32, см. SUMMARY.
pub const WINT_MIN: u16 = u16::MIN;
/// `WINT_MAX` = `_UI16_MAX`
pub const WINT_MAX: u16 = u16::MAX;

//-----------------------------------------------------------------------------
// 7.18.4.1 Macros for minimum-width integer constants (stdint.h:236-244)
// 7.18.4.2 Macros for greatest-width integer constants (stdint.h:249-254)
//-----------------------------------------------------------------------------

/// `INT8_C(val)` = `val##i8`. В Rust суффикс не нужен: приведение к `int8_t`.
#[macro_export]
macro_rules! INT8_C {
    ($val:expr) => {
        $val as $crate::int8_t
    };
}
/// `INT16_C(val)` = `val##i16`
#[macro_export]
macro_rules! INT16_C {
    ($val:expr) => {
        $val as $crate::int16_t
    };
}
/// `INT32_C(val)` = `val##i32`
#[macro_export]
macro_rules! INT32_C {
    ($val:expr) => {
        $val as $crate::int32_t
    };
}
/// `INT64_C(val)` = `val##i64`
#[macro_export]
macro_rules! INT64_C {
    ($val:expr) => {
        $val as $crate::int64_t
    };
}
/// `UINT8_C(val)` = `val##ui8`
#[macro_export]
macro_rules! UINT8_C {
    ($val:expr) => {
        $val as $crate::uint8_t
    };
}
/// `UINT16_C(val)` = `val##ui16`
#[macro_export]
macro_rules! UINT16_C {
    ($val:expr) => {
        $val as $crate::uint16_t
    };
}
/// `UINT32_C(val)` = `val##ui32`
#[macro_export]
macro_rules! UINT32_C {
    ($val:expr) => {
        $val as $crate::uint32_t
    };
}
/// `UINT64_C(val)` = `val##ui64`
#[macro_export]
macro_rules! UINT64_C {
    ($val:expr) => {
        $val as $crate::uint64_t
    };
}
/// `INTMAX_C` = `INT64_C` (с `#ifndef`-гардами в оригинале)
#[macro_export]
macro_rules! INTMAX_C {
    ($val:expr) => {
        $crate::INT64_C!($val)
    };
}
/// `UINTMAX_C` = `UINT64_C`
#[macro_export]
macro_rules! UINTMAX_C {
    ($val:expr) => {
        $crate::UINT64_C!($val)
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    fn same<T>(_: T) {}

    #[test]
    fn exact_types_are_core() {
        same::<int8_t>(0i8);
        same::<int16_t>(0i16);
        same::<int32_t>(0i32);
        same::<int64_t>(0i64);
        same::<uint8_t>(0u8);
        same::<uint16_t>(0u16);
        same::<uint32_t>(0u32);
        same::<uint64_t>(0u64);
        assert_eq!(core::mem::size_of::<int8_t>(), 1);
        assert_eq!(core::mem::size_of::<int16_t>(), 2);
        assert_eq!(core::mem::size_of::<int32_t>(), 4);
        assert_eq!(core::mem::size_of::<int64_t>(), 8);
        assert_eq!(core::mem::size_of::<uint64_t>(), 8);
    }

    #[test]
    fn least_and_fast_alias_exact() {
        // В шиме least/fast — чистые typedef exact-типов.
        same::<int_least8_t>(0i8);
        same::<int_least16_t>(0i16);
        same::<int_least32_t>(0i32);
        same::<int_least64_t>(0i64);
        same::<uint_least8_t>(0u8);
        same::<uint_least64_t>(0u64);
        same::<int_fast8_t>(0i8);
        same::<int_fast16_t>(0i16);
        same::<int_fast32_t>(0i32);
        same::<int_fast64_t>(0i64);
        same::<uint_fast8_t>(0u8);
        same::<uint_fast64_t>(0u64);
        assert_eq!(INT_LEAST8_MIN, INT8_MIN);
        assert_eq!(INT_LEAST32_MAX, INT32_MAX);
        assert_eq!(UINT_LEAST64_MAX, UINT64_MAX);
        assert_eq!(INT_FAST16_MIN, INT16_MIN);
        assert_eq!(INT_FAST64_MAX, INT64_MAX);
        assert_eq!(UINT_FAST8_MAX, UINT8_MAX);
    }

    #[test]
    fn pointer_and_max_types() {
        same::<intptr_t>(0isize);
        same::<uintptr_t>(0usize);
        same::<intmax_t>(0i64);
        same::<uintmax_t>(0u64);
        assert_eq!(core::mem::size_of::<intptr_t>(), core::mem::size_of::<usize>());
        assert_eq!(core::mem::size_of::<uintptr_t>(), core::mem::size_of::<usize>());
        assert_eq!(core::mem::size_of::<intptr_t>(), core::mem::size_of::<*const u8>());
    }

    #[test]
    fn exact_limits_match_primitives() {
        assert_eq!(INT8_MIN, i8::MIN);
        assert_eq!(INT8_MAX, i8::MAX);
        assert_eq!(INT16_MIN, i16::MIN);
        assert_eq!(INT16_MAX, i16::MAX);
        assert_eq!(INT32_MIN, i32::MIN);
        assert_eq!(INT32_MAX, i32::MAX);
        assert_eq!(INT64_MIN, i64::MIN);
        assert_eq!(INT64_MAX, i64::MAX);
        assert_eq!(UINT8_MAX, u8::MAX);
        assert_eq!(UINT16_MAX, u16::MAX);
        assert_eq!(UINT32_MAX, u32::MAX);
        assert_eq!(UINT64_MAX, u64::MAX);
        assert_eq!((UINT8_MAX, UINT16_MAX), (255u8, 65535u16));
    }

    #[test]
    fn other_limits() {
        assert_eq!(INTPTR_MIN, isize::MIN);
        assert_eq!(INTPTR_MAX, isize::MAX);
        assert_eq!(UINTPTR_MAX, usize::MAX);
        assert_eq!(INTMAX_MIN, i64::MIN);
        assert_eq!(INTMAX_MAX, i64::MAX);
        assert_eq!(UINTMAX_MAX, u64::MAX);
        assert_eq!(PTRDIFF_MIN, isize::MIN);
        assert_eq!(PTRDIFF_MAX, isize::MAX);
        assert_eq!(SIG_ATOMIC_MIN, i32::MIN);
        assert_eq!(SIG_ATOMIC_MAX, i32::MAX);
        assert_eq!(SIZE_MAX, usize::MAX);
        // Windows-faithful: _UI16_MAX (stdint.h:221,225)
        assert_eq!(WCHAR_MIN, 0);
        assert_eq!(WCHAR_MAX, 65535);
        assert_eq!(WINT_MIN, 0);
        assert_eq!(WINT_MAX, 65535);
    }

    #[test]
    fn constant_macros() {
        assert_eq!(INT8_C!(-128), i8::MIN);
        assert_eq!(INT8_C!(127), i8::MAX);
        assert_eq!(INT16_C!(-32768), i16::MIN);
        assert_eq!(INT32_C!(42), 42i32);
        assert_eq!(INT64_C!(0x7fff_ffff_ffff_ffff), i64::MAX);
        assert_eq!(UINT8_C!(255), u8::MAX);
        assert_eq!(UINT16_C!(65535), u16::MAX);
        assert_eq!(UINT32_C!(0xffff_ffff), u32::MAX);
        assert_eq!(UINT64_C!(0xffff_ffff_ffff_ffff), u64::MAX);
        assert_eq!(INTMAX_C!(-1), -1i64);
        assert_eq!(UINTMAX_C!(1), 1u64);
        // тип результата именно именованный, а не литерал
        same::<int8_t>(INT8_C!(5));
        same::<uint64_t>(UINT64_C!(5));
        same::<intmax_t>(INTMAX_C!(5));
    }
}
