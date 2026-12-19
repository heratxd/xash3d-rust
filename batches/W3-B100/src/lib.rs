//! W3-B100 — порт `xash3d/loader/wine/basetsd.h` (152 строки,
//! модифицированная версия Wine `basetsd.h` из MPlayer loader).
//!
//! В оригинале — только `typedef`-ы и `#define`-константы, функций и
//! структур нет. `#include "config.h"` (строка 14) в этом заголовке
//! не используется: ни одного символа из него здесь не читается,
//! поэтому зависимость не портируется.
//!
//! ## Модели типов и ветки оригинала
//!
//! Заголовочный комментарий объясняет три модели:
//! - **ILP32** (Win32 и 32-битные Unix): `int`, `long`, указатель — по 32 бита;
//! - **LP64** (Linux/x86_64 и др. 64-битные Unix): `int` — 32 бита,
//!   `long` и указатель — по 64 бита;
//! - **P64 / LLP64** (Win64): `int` и `long` — по 32 бита, указатель — 64 бита.
//!
//! Модель-независимые typedef-ы фиксируют ширину явно (`LONG32`, `INT64`
//! и т.п.) и от модели хоста не зависят. Зависимая часть выбирается
//! макросом `_WIN64` (ветка [`win64`]) либо его отсутствием —
//! `FIXME: defined(_WIN32)` (ветка [`win32`], строки 127–147).
//!
//! В Rust эквивалент `_WIN64` — ширина указателя таргета:
//! top-level алиасы и константы ниже берут ветку `win64` при
//! `target_pointer_width = "64"` и ветку `win32` в противном случае
//! (шаблон `#else` оригинала) через `pub use`. На целевой платформе
//! этого порта — LP64/Linux x86_64 — активна ветка `win64`: размеры
//! совпадают с нативными `size_t`/`ssize_t` (`u64`/`i64`), а `long`
//! из-за P64-модели Win64 остаётся 32-битным там, где `$LONG32`-типы
//! это декларируют. Обе ветки сохранены целиком и безусловно
//! как модули [`win64`] и [`win32`] — точные ширины/константы каждой
//! можно проверять на любом таргете.
//!
//! ## Замечания о точности оригинала
//!
//! - `INT32`/`PINT32` в оригинале закомментированы (строки 72, 75) и
//!   здесь намеренно отсутствуют.
//! - Ветка `win64`: `UHALF_PTR` объявлен как `__int32` (строка 117) —
//!   знаковый, несмотря на префикс `U` и `MAXUHALF_PTR = 0xffffffff`.
//!   Портировано дословно: [`win64::UHALF_PTR`] = `i32`, а константа
//!   [`win64::MAXUHALF_PTR`] типизирована `u32` (в C это unsigned-литерал
//!   макроса, в знаковый `i32` значение `0xffffffff` не влезает).
//!   В ветке `win32` (строка 137) `UHALF_PTR` корректно `__uint16`.
//! - `MININT_PTR`/`MINHALF_PTR`: C-макросы — битовые шаблоны
//!   (`0x8000…`), в Rust заданы как `MIN`-константы целевого типа
//!   (тот же бит-шаблон при касте `as uN` в тестах; `to_bits()` есть
//!   только у float-типов).

#![allow(non_camel_case_types)]

// --- integrator: dedup — локальные примитивные алиасы ---
// Канон при центральной дедупликации: `i8/u8/i16/u16/i32/u32/i64/u64`
// (или `libc::c_*` мейн-крейта, где применимо). Здесь они локальные,
// потому что исходные `__int8`…`__uint64` — определения этого файла
// (строки 30–67; ветка `__INTEL_COMPILER` даёт те же ширины через
// `unsigned __intN`).

/// C: `typedef char __int8;` (plain `char` на x86/Linux знаковый → `i8`).
pub type __int8 = i8;
/// C: `typedef unsigned char __uint8;`
pub type __uint8 = u8;
/// C: `typedef short __int16;`
pub type __int16 = i16;
/// C: `typedef unsigned short __uint16;`
pub type __uint16 = u16;
/// C: `typedef int __int32;`
pub type __int32 = i32;
/// C: `typedef unsigned int __uint32;`
pub type __uint32 = u32;
/// C: `typedef long long __int64;`
pub type __int64 = i64;
/// C: `typedef unsigned long long __uint64;`
pub type __uint64 = u64;

// --- Всегда 32 бита, знаковые (строки 69–75) ---

/// C: `typedef __int32 LONG32;` (комментированный `INT32` не портируется).
pub type LONG32 = __int32;
/// C: `typedef LONG32 *PLONG32;` (комментированный `PINT32` не портируется).
pub type PLONG32 = *mut LONG32;

// --- Всегда 32 бита, беззнаковые (строки 77–85) ---

/// C: `typedef __uint32 ULONG32;`
pub type ULONG32 = __uint32;
/// C: `typedef __uint32 DWORD32;`
pub type DWORD32 = __uint32;
/// C: `typedef __uint32 UINT32;`
pub type UINT32 = __uint32;
/// C: `typedef ULONG32 *PULONG32;`
pub type PULONG32 = *mut ULONG32;
/// C: `typedef DWORD32 *PDWORD32;`
pub type PDWORD32 = *mut DWORD32;
/// C: `typedef UINT32 *PUINT32;`
pub type PUINT32 = *mut UINT32;

// --- Всегда 64 бита, знаковые (строки 87–93) ---

/// C: `typedef __int64 LONG64;`
pub type LONG64 = __int64;
/// C: `typedef __int64 INT64;`
pub type INT64 = __int64;
/// C: `typedef LONG64 *PLONG64;`
pub type PLONG64 = *mut LONG64;
/// C: `typedef INT64 *PINT64;`
pub type PINT64 = *mut INT64;

// --- Всегда 64 бита, беззнаковые (строки 95–103) ---

/// C: `typedef __uint64 ULONG64;`
pub type ULONG64 = __uint64;
/// C: `typedef __uint64 DWORD64;`
pub type DWORD64 = __uint64;
/// C: `typedef __uint64 UINT64;`
pub type UINT64 = __uint64;
/// C: `typedef ULONG64 *PULONG64;`
pub type PULONG64 = *mut ULONG64;
/// C: `typedef DWORD64 *PDWORD64;`
pub type PDWORD64 = *mut DWORD64;
/// C: `typedef UINT64 *PUINT64;`
pub type PUINT64 = *mut UINT64;

// --- Зависимые от модели: ветка `_WIN64` (строки 107–126) ---

/// Ветка `#ifdef _WIN64` целиком, без cfg: типы — как в оригинале
/// (указатель 64 бита, `HALF_PTR` — половина указателя, 32 бита).
pub mod win64 {
    use super::{__int32, __int64, __uint64};

    /// C: `typedef __int64 INT_PTR, *PINT_PTR;` (значение)
    pub type INT_PTR = __int64;
    /// C: `typedef __int64 INT_PTR, *PINT_PTR;` (указатель)
    pub type PINT_PTR = *mut INT_PTR;
    /// C: `typedef __uint64 UINT_PTR, *PUINT_PTR;` (значение)
    pub type UINT_PTR = __uint64;
    /// C: `typedef __uint64 UINT_PTR, *PUINT_PTR;` (указатель)
    pub type PUINT_PTR = *mut UINT_PTR;

    /// C: `#define MAXINT_PTR 0x7fffffffffffffff`
    pub const MAXINT_PTR: INT_PTR = INT_PTR::MAX;
    /// C: `#define MININT_PTR 0x8000000000000000` (бит-шаблон)
    pub const MININT_PTR: INT_PTR = INT_PTR::MIN;
    /// C: `#define MAXUINT_PTR 0xffffffffffffffff`
    pub const MAXUINT_PTR: UINT_PTR = UINT_PTR::MAX;

    /// C: `typedef __int32 HALF_PTR, *PHALF_PTR;` (значение)
    pub type HALF_PTR = __int32;
    /// C: `typedef __int32 HALF_PTR, *PHALF_PTR;` (указатель)
    pub type PHALF_PTR = *mut HALF_PTR;
    /// C: `typedef __int32 UHALF_PTR, *PUHALF_PTR;` — в оригинале именно
    /// знаковый `__int32` (строка 117), портировано дословно.
    pub type UHALF_PTR = __int32;
    /// C: `typedef __int32 UHALF_PTR, *PUHALF_PTR;` (указатель)
    pub type PUHALF_PTR = *mut UHALF_PTR;

    /// C: `#define MAXHALF_PTR 0x7fffffff`
    pub const MAXHALF_PTR: HALF_PTR = HALF_PTR::MAX;
    /// C: `#define MINHALF_PTR 0x80000000` (бит-шаблон для `i32`)
    pub const MINHALF_PTR: HALF_PTR = HALF_PTR::MIN;
    /// C: `#define MAXUHALF_PTR 0xffffffff` — unsigned-литерал макроса;
    /// типизирован `u32`, т.к. в знаковый [`UHALF_PTR`] не помещается.
    pub const MAXUHALF_PTR: u32 = u32::MAX;

    /// C: `typedef __int64 LONG_PTR, *PLONG_PTR;` (значение)
    pub type LONG_PTR = __int64;
    /// C: `typedef __int64 LONG_PTR, *PLONG_PTR;` (указатель)
    pub type PLONG_PTR = *mut LONG_PTR;
    /// C: `typedef __uint64 ULONG_PTR, *PULONG_PTR;` (значение)
    pub type ULONG_PTR = __uint64;
    /// C: `typedef __uint64 ULONG_PTR, *PULONG_PTR;` (указатель)
    pub type PULONG_PTR = *mut ULONG_PTR;
    /// C: `typedef __uint64 DWORD_PTR, *PDWORD_PTR;` (значение)
    pub type DWORD_PTR = __uint64;
    /// C: `typedef __uint64 DWORD_PTR, *PDWORD_PTR;` (указатель)
    pub type PDWORD_PTR = *mut DWORD_PTR;
}

// --- Зависимые от модели: ветка без `_WIN64` (строки 127–146) ---

/// Ветка `#else /* FIXME: defined(_WIN32) */` целиком, без cfg:
/// указатель 32 бита, `HALF_PTR` — 16 бит.
pub mod win32 {
    use super::{__int16, __int32, __uint16, __uint32};

    /// C: `typedef __int32 INT_PTR, *PINT_PTR;` (значение)
    pub type INT_PTR = __int32;
    /// C: `typedef __int32 INT_PTR, *PINT_PTR;` (указатель)
    pub type PINT_PTR = *mut INT_PTR;
    /// C: `typedef __uint32 UINT_PTR, *PUINT_PTR;` (значение)
    pub type UINT_PTR = __uint32;
    /// C: `typedef __uint32 UINT_PTR, *PUINT_PTR;` (указатель)
    pub type PUINT_PTR = *mut UINT_PTR;

    /// C: `#define MAXINT_PTR 0x7fffffff`
    pub const MAXINT_PTR: INT_PTR = INT_PTR::MAX;
    /// C: `#define MININT_PTR 0x80000000` (бит-шаблон)
    pub const MININT_PTR: INT_PTR = INT_PTR::MIN;
    /// C: `#define MAXUINT_PTR 0xffffffff`
    pub const MAXUINT_PTR: UINT_PTR = UINT_PTR::MAX;

    /// C: `typedef __int16 HALF_PTR, *PHALF_PTR;` (значение)
    pub type HALF_PTR = __int16;
    /// C: `typedef __int16 HALF_PTR, *PHALF_PTR;` (указатель)
    pub type PHALF_PTR = *mut HALF_PTR;
    /// C: `typedef __uint16 UHALF_PTR, *PUHALF_PTR;` (значение)
    pub type UHALF_PTR = __uint16;
    /// C: `typedef __uint16 UHALF_PTR, *PUHALF_PTR;` (указатель)
    pub type PUHALF_PTR = *mut UHALF_PTR;

    /// C: `#define MAXUHALF_PTR 0xffff`
    pub const MAXUHALF_PTR: UHALF_PTR = UHALF_PTR::MAX;
    /// C: `#define MAXHALF_PTR 0x7fff`
    pub const MAXHALF_PTR: HALF_PTR = HALF_PTR::MAX;
    /// C: `#define MINHALF_PTR 0x8000` (бит-шаблон для `i16`)
    pub const MINHALF_PTR: HALF_PTR = HALF_PTR::MIN;

    /// C: `typedef __int32 LONG_PTR, *PLONG_PTR;` (значение)
    pub type LONG_PTR = __int32;
    /// C: `typedef __int32 LONG_PTR, *PLONG_PTR;` (указатель)
    pub type PLONG_PTR = *mut LONG_PTR;
    /// C: `typedef __uint32 ULONG_PTR, *PULONG_PTR;` (значение)
    pub type ULONG_PTR = __uint32;
    /// C: `typedef __uint32 ULONG_PTR, *PULONG_PTR;` (указатель)
    pub type PULONG_PTR = *mut ULONG_PTR;
    /// C: `typedef __uint32 DWORD_PTR, *PDWORD_PTR;` (значение)
    pub type DWORD_PTR = __uint32;
    /// C: `typedef __uint32 DWORD_PTR, *PDWORD_PTR;` (указатель)
    pub type PDWORD_PTR = *mut DWORD_PTR;
}

// --- Top-level: выбор ветки по ширине указателя таргета ---
// Аналог `#ifdef _WIN64` / `#else`: 64-битный таргет (LP64/Linux
// x86_64, P64/Win64) берёт ветку `win64`, любой иной — `win32`.

#[cfg(target_pointer_width = "64")]
pub use win64::{
    DWORD_PTR, HALF_PTR, INT_PTR, LONG_PTR, MAXHALF_PTR, MAXINT_PTR, MAXUHALF_PTR, MAXUINT_PTR,
    MINHALF_PTR, MININT_PTR, PDWORD_PTR, PHALF_PTR, PINT_PTR, PLONG_PTR, PUHALF_PTR, PUINT_PTR,
    PULONG_PTR, UHALF_PTR, UINT_PTR, ULONG_PTR,
};

#[cfg(not(target_pointer_width = "64"))]
pub use win32::{
    DWORD_PTR, HALF_PTR, INT_PTR, LONG_PTR, MAXHALF_PTR, MAXINT_PTR, MAXUHALF_PTR, MAXUINT_PTR,
    MINHALF_PTR, MININT_PTR, PDWORD_PTR, PHALF_PTR, PINT_PTR, PLONG_PTR, PUHALF_PTR, PUINT_PTR,
    PULONG_PTR, UHALF_PTR, UINT_PTR, ULONG_PTR,
};

// --- После ветвления (строки 149–150) ---

/// C: `typedef INT_PTR SSIZE_T, *PSSIZE_T;` (значение).
/// integrator: dedup — по размеру равен `isize` на любом таргете.
pub type SSIZE_T = INT_PTR;
/// C: `typedef INT_PTR SSIZE_T, *PSSIZE_T;` (указатель)
pub type PSSIZE_T = *mut SSIZE_T;
/// C: `typedef UINT_PTR SIZE_T, *PSIZE_T;` (значение).
/// integrator: dedup — по размеру равен `usize` на любом таргете.
pub type SIZE_T = UINT_PTR;
/// C: `typedef UINT_PTR SIZE_T, *PSIZE_T;` (указатель)
pub type PSIZE_T = *mut SIZE_T;

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{align_of, size_of};

    #[test]
    fn primitive_widths() {
        assert_eq!(size_of::<__int8>(), 1);
        assert_eq!(size_of::<__uint8>(), 1);
        assert_eq!(size_of::<__int16>(), 2);
        assert_eq!(size_of::<__uint16>(), 2);
        assert_eq!(size_of::<__int32>(), 4);
        assert_eq!(size_of::<__uint32>(), 4);
        assert_eq!(size_of::<__int64>(), 8);
        assert_eq!(size_of::<__uint64>(), 8);
    }

    #[test]
    fn always_widths() {
        assert_eq!(size_of::<LONG32>(), 4);
        assert_eq!(size_of::<ULONG32>(), 4);
        assert_eq!(size_of::<DWORD32>(), 4);
        assert_eq!(size_of::<UINT32>(), 4);
        assert_eq!(size_of::<LONG64>(), 8);
        assert_eq!(size_of::<INT64>(), 8);
        assert_eq!(size_of::<ULONG64>(), 8);
        assert_eq!(size_of::<DWORD64>(), 8);
        assert_eq!(size_of::<UINT64>(), 8);
        // указательные алиасы всегда равны указателю хоста
        let ptr = size_of::<*const ()>();
        for s in [
            size_of::<PLONG32>(),
            size_of::<PULONG32>(),
            size_of::<PDWORD32>(),
            size_of::<PUINT32>(),
            size_of::<PLONG64>(),
            size_of::<PINT64>(),
            size_of::<PULONG64>(),
            size_of::<PDWORD64>(),
            size_of::<PUINT64>(),
        ] {
            assert_eq!(s, ptr);
        }
    }

    #[test]
    fn win64_branch_exact() {
        assert_eq!(size_of::<win64::INT_PTR>(), 8);
        assert_eq!(size_of::<win64::UINT_PTR>(), 8);
        assert_eq!(size_of::<win64::LONG_PTR>(), 8);
        assert_eq!(size_of::<win64::ULONG_PTR>(), 8);
        assert_eq!(size_of::<win64::DWORD_PTR>(), 8);
        assert_eq!(size_of::<win64::HALF_PTR>(), 4);
        assert_eq!(size_of::<win64::UHALF_PTR>(), 4);
        assert_eq!(win64::MAXINT_PTR as u64, 0x7fff_ffff_ffff_ffff);
        assert_eq!(win64::MININT_PTR as u64, 0x8000_0000_0000_0000);
        assert_eq!(win64::MAXUINT_PTR, 0xffff_ffff_ffff_ffff);
        assert_eq!(win64::MAXHALF_PTR, 0x7fff_ffff);
        assert_eq!(win64::MINHALF_PTR as u32, 0x8000_0000);
        assert_eq!(win64::MAXUHALF_PTR, 0xffff_ffff);
        // дословно из оригинала: знаковый UHALF_PTR не вмещает свой MAX
        assert!(win64::MAXUHALF_PTR > (i32::MAX as u32));
    }

    #[test]
    fn win32_branch_exact() {
        assert_eq!(size_of::<win32::INT_PTR>(), 4);
        assert_eq!(size_of::<win32::UINT_PTR>(), 4);
        assert_eq!(size_of::<win32::LONG_PTR>(), 4);
        assert_eq!(size_of::<win32::ULONG_PTR>(), 4);
        assert_eq!(size_of::<win32::DWORD_PTR>(), 4);
        assert_eq!(size_of::<win32::HALF_PTR>(), 2);
        assert_eq!(size_of::<win32::UHALF_PTR>(), 2);
        assert_eq!(win32::MAXINT_PTR as u32, 0x7fff_ffff);
        assert_eq!(win32::MININT_PTR as u32, 0x8000_0000);
        assert_eq!(win32::MAXUINT_PTR, 0xffff_ffff);
        assert_eq!(win32::MAXUHALF_PTR, 0xffff);
        assert_eq!(win32::MAXHALF_PTR, 0x7fff);
        assert_eq!(win32::MINHALF_PTR as u16, 0x8000);
    }

    #[test]
    fn top_level_matches_pointer_width() {
        // SIZE_T/SSIZE_T равны usize/isize по размеру на любом таргете,
        // INT_PTR — указателю хоста.
        assert_eq!(size_of::<SIZE_T>(), size_of::<usize>());
        assert_eq!(size_of::<SSIZE_T>(), size_of::<isize>());
        assert_eq!(size_of::<INT_PTR>(), size_of::<*const ()>());
        assert_eq!(size_of::<UINT_PTR>(), size_of::<*const ()>());
        assert_eq!(align_of::<SSIZE_T>(), align_of::<isize>());
        #[cfg(target_pointer_width = "64")]
        {
            // LP64/Linux x86_64: активна ветка win64
            assert_eq!(size_of::<INT_PTR>(), 8);
            assert_eq!(size_of::<SIZE_T>(), 8);
            assert_eq!(size_of::<SSIZE_T>(), 8);
            assert_eq!(size_of::<HALF_PTR>(), 4);
            assert_eq!(MAXUINT_PTR, u64::MAX);
        }
        #[cfg(not(target_pointer_width = "64"))]
        {
            assert_eq!(size_of::<INT_PTR>(), 4);
            assert_eq!(size_of::<HALF_PTR>(), 2);
            assert_eq!(MAXUINT_PTR, u32::MAX);
        }
    }
}
