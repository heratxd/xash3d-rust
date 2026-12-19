//! Порт `xash3d/loader/wine/winreg.h` (49 строк) — Win32 registry defines
//! из Wine/MPlayer loader'а.
//!
//! В оригинале только константы корневых ключей, две структуры провайдера
//! реестра (`VALENTA`/`VALENTW`) и typedef `REGSAM`. Объявлений функций
//! (`RegOpenKeyExA` и т.п.) в этом файле нет — они живут в `winbase.h` /
//! `loader/registry.h`, здесь не воспроизводятся.
//!
//! Закомментированный блок строк 10–20 (`SHELL_ERROR_*`, 0L..8L) в C не
//! активен и здесь намеренно отсутствует (как `INT32`/`PINT32` в W3-B100):
//! `SHELL_ERROR_SUCCESS=0`, `SHELL_ERROR_BADDB=1`, `SHELL_ERROR_BADKEY=2`,
//! `SHELL_ERROR_CANTOPEN=3`, `SHELL_ERROR_CANTREAD=4`,
//! `SHELL_ERROR_CANTWRITE=5`, `SHELL_ERROR_OUTOFMEMORY=6`,
//! `SHELL_ERROR_INVALID_PARAMETER=7`, `SHELL_ERROR_ACCESS_DENIED=8`.
//!
//! Зависимые типы из подключаемых `winbase.h`/`winnt.h` (фактические
//! определения — в `windef.h`/`basetsd.h` этого дерева) повторены локально
//! и помечены `integrator: dedup`: при слиянии заменить каноническими из
//! общего windef/libc-слоя мейн-крейта (см. NEEDS в SUMMARY.md).
//!
//! Модель ширины (как собирается сам loader на LP64 Linux):
//! - `DWORD` = `unsigned long` = `c_ulong` (windef.h:135), как в W3-B102/W3-B111;
//!   не путать с 32-битным Win32-`DWORD=u32` на границе к настоящим MS DLL.
//! - `HANDLE`/`HKEY`: ветка без `STRICT` в windef.h (`HANDLE`=`UINT`,
//!   `DECLARE_HANDLE(HKEY)` — просто алиас `HANDLE`). `STRICT` в дереве
//!   loader'а нигде не задаётся, поэтому портируется фактическая сборка.
//!   При `STRICT` `HKEY` был бы указателем на непрозрачную структуру.
//! - `DWORD_PTR`: в `basetsd.h` это `__uint64` при `_WIN64` (строка 125)
//!   и `__uint32` без него (строка 145); здесь — указательного размера
//!   `usize` (прокси по ширине указателя таргета, как top-level в W3-B100),
//!   при дедупликации заменить каноническим `DWORD_PTR` мейн-крейта.

#![allow(non_camel_case_types, non_snake_case, dead_code)]

use std::os::raw::{c_char, c_uint, c_ulong};

// =====================================================================
// dedup: типы из wine/windef.h, wine/basetsd.h, wine/winnt.h
// (локальные копии — integrator: dedup, заменить каноническими)
// =====================================================================

/// integrator: dedup with wine/windef.h — C: `typedef char CHAR;`
/// (windef.h:141).
pub type CHAR = c_char;

/// integrator: dedup with wine/windef.h — C: `typedef unsigned short WCHAR;`
/// (windef.h:147, UTF-16 code unit).
pub type WCHAR = u16;

/// integrator: dedup with wine/windef.h — C: `typedef unsigned int UINT;`
/// (windef.h:133).
pub type UINT = c_uint;

/// integrator: dedup with wine/windef.h — C: `typedef UINT HANDLE;`
/// в ветке без `STRICT` (windef.h:164; при `STRICT` это `VOID*`).
pub type HANDLE = UINT;

/// integrator: dedup with wine/windef.h — C: `DECLARE_HANDLE(HKEY);`
/// (windef.h:260) в ветке без `STRICT`, т.е. просто `HANDLE` (`u32`),
/// а не указатель. Макрос там же даёт `PHKEY`/`LPHKEY` — в `winreg.h`
/// не используются и здесь не вводятся. При `STRICT` `HKEY` был бы
/// `*mut HKEY__` (непрозрачная структура, windef.h:230).
pub type HKEY = HANDLE;

/// integrator: dedup with wine/windef.h — C: `typedef unsigned long DWORD;`
/// (windef.h:135). На LP64-Linux это `c_ulong` (8 байт), как компилируется
/// сам loader; на границе к 32-битной MS DLL Win32-`DWORD` — `u32`, см. NEEDS.
pub type DWORD = c_ulong;

/// integrator: dedup with wine/basetsd.h — C: `typedef __uint64 DWORD_PTR;`
/// при `_WIN64` (basetsd.h:125) / `__uint32 DWORD_PTR` без него
/// (basetsd.h:145). Здесь указательного размера (`usize`); канонический
/// вариант при дедупликации выбирает ветку по `_WIN64` мейн-крейта.
pub type DWORD_PTR = usize;

/// integrator: dedup with wine/windef.h — C: `typedef CHAR *LPSTR;`
/// (windef.h:199). `CHAR` — `c_char`, т.е. `*mut c_char`.
pub type LPSTR = *mut CHAR;

/// integrator: dedup with wine/windef.h — C: `typedef WCHAR *LPWSTR;`
/// (windef.h:203). `WCHAR` — `u16`, т.е. `*mut u16`.
pub type LPWSTR = *mut WCHAR;

/// integrator: dedup with wine/winnt.h — C: `typedef DWORD ACCESS_MASK;`
/// (winnt.h:2074).
pub type ACCESS_MASK = DWORD;

// =====================================================================
// Корневые ключи реестра — winreg.h:22-28
// =====================================================================

/// C: `#define HKEY_CLASSES_ROOT ((HKEY) 0x80000000)` (winreg.h:22).
pub const HKEY_CLASSES_ROOT: HKEY = 0x8000_0000;
/// C: `#define HKEY_CURRENT_USER ((HKEY) 0x80000001)` (winreg.h:23).
pub const HKEY_CURRENT_USER: HKEY = 0x8000_0001;
/// C: `#define HKEY_LOCAL_MACHINE ((HKEY) 0x80000002)` (winreg.h:24).
pub const HKEY_LOCAL_MACHINE: HKEY = 0x8000_0002;
/// C: `#define HKEY_USERS ((HKEY) 0x80000003)` (winreg.h:25).
pub const HKEY_USERS: HKEY = 0x8000_0003;
/// C: `#define HKEY_PERFORMANCE_DATA ((HKEY) 0x80000004)` (winreg.h:26).
pub const HKEY_PERFORMANCE_DATA: HKEY = 0x8000_0004;
/// C: `#define HKEY_CURRENT_CONFIG ((HKEY) 0x80000005)` (winreg.h:27).
pub const HKEY_CURRENT_CONFIG: HKEY = 0x8000_0005;
/// C: `#define HKEY_DYN_DATA ((HKEY) 0x80000006)` (winreg.h:28).
pub const HKEY_DYN_DATA: HKEY = 0x8000_0006;

// =====================================================================
// Структуры провайдера реестра — winreg.h:33-45
// =====================================================================

/// C: `typedef struct value_entA { LPSTR ve_valuename; DWORD ve_valuelen;
/// DWORD_PTR ve_valueptr; DWORD ve_type; } VALENTA, *PVALENTA;`
/// (winreg.h:33-38; тег структуры — `value_entA`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VALENTA {
    /// C: `LPSTR ve_valuename;`
    pub ve_valuename: LPSTR,
    /// C: `DWORD ve_valuelen;`
    pub ve_valuelen: DWORD,
    /// C: `DWORD_PTR ve_valueptr;`
    pub ve_valueptr: DWORD_PTR,
    /// C: `DWORD ve_type;`
    pub ve_type: DWORD,
}

/// C: `*PVALENTA` (winreg.h:38).
pub type PVALENTA = *mut VALENTA;

/// C: `typedef struct value_entW { LPWSTR ve_valuename; DWORD ve_valuelen;
/// DWORD_PTR ve_valueptr; DWORD ve_type; } VALENTW, *PVALENTW;`
/// (winreg.h:40-45; тег структуры — `value_entW`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VALENTW {
    /// C: `LPWSTR ve_valuename;`
    pub ve_valuename: LPWSTR,
    /// C: `DWORD ve_valuelen;`
    pub ve_valuelen: DWORD,
    /// C: `DWORD_PTR ve_valueptr;`
    pub ve_valueptr: DWORD_PTR,
    /// C: `DWORD ve_type;`
    pub ve_type: DWORD,
}

/// C: `*PVALENTW` (winreg.h:45).
pub type PVALENTW = *mut VALENTW;

// =====================================================================
// REGSAM — winreg.h:47
// =====================================================================

/// C: `typedef ACCESS_MASK REGSAM;` (winreg.h:47; `ACCESS_MASK` — winnt.h:2074).
pub type REGSAM = ACCESS_MASK;

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{align_of, size_of, offset_of};

    #[test]
    fn hkey_constants_exact_and_sequential() {
        assert_eq!(HKEY_CLASSES_ROOT, 0x8000_0000);
        assert_eq!(HKEY_CURRENT_USER, 0x8000_0001);
        assert_eq!(HKEY_LOCAL_MACHINE, 0x8000_0002);
        assert_eq!(HKEY_USERS, 0x8000_0003);
        assert_eq!(HKEY_PERFORMANCE_DATA, 0x8000_0004);
        assert_eq!(HKEY_CURRENT_CONFIG, 0x8000_0005);
        assert_eq!(HKEY_DYN_DATA, 0x8000_0006);
        // Порядок оригинала (winreg.h:22-28): шаги по 1 от HKEY_CLASSES_ROOT.
        let roots = [
            HKEY_CLASSES_ROOT,
            HKEY_CURRENT_USER,
            HKEY_LOCAL_MACHINE,
            HKEY_USERS,
            HKEY_PERFORMANCE_DATA,
            HKEY_CURRENT_CONFIG,
            HKEY_DYN_DATA,
        ];
        for (i, &h) in roots.iter().enumerate() {
            assert_eq!(h, HKEY_CLASSES_ROOT + i as HKEY);
        }
    }

    #[test]
    fn dedup_aliases_match_windef_model() {
        // Без STRICT: HKEY = HANDLE = UINT = c_uint; REGSAM = ACCESS_MASK = DWORD.
        assert_eq!(size_of::<HKEY>(), size_of::<UINT>());
        assert_eq!(size_of::<HANDLE>(), size_of::<c_uint>());
        assert_eq!(size_of::<REGSAM>(), size_of::<DWORD>());
        assert_eq!(size_of::<ACCESS_MASK>(), size_of::<DWORD>());
        assert_eq!(size_of::<DWORD>(), size_of::<c_ulong>());
        assert_eq!(size_of::<CHAR>(), size_of::<c_char>());
        assert_eq!(size_of::<WCHAR>(), 2);
        assert_eq!(size_of::<LPSTR>(), size_of::<usize>());
        assert_eq!(size_of::<LPWSTR>(), size_of::<usize>());
        assert_eq!(size_of::<DWORD_PTR>(), size_of::<usize>());
        assert_eq!(size_of::<PVALENTA>(), size_of::<*mut VALENTA>());
        assert_eq!(size_of::<PVALENTW>(), size_of::<*mut VALENTW>());
    }

    #[test]
    fn valenta_layout_field_order() {
        assert_eq!(offset_of!(VALENTA, ve_valuename), 0);
        assert!(offset_of!(VALENTA, ve_valuelen) > offset_of!(VALENTA, ve_valuename));
        assert!(offset_of!(VALENTA, ve_valueptr) > offset_of!(VALENTA, ve_valuelen));
        assert!(offset_of!(VALENTA, ve_type) > offset_of!(VALENTA, ve_valueptr));
        // A- и W-варианты отличаются только типом ve_valuename (LPSTR/LPWSTR —
        // оба указатели): layout обязан совпадать.
        assert_eq!(size_of::<VALENTA>(), size_of::<VALENTW>());
        assert_eq!(align_of::<VALENTA>(), align_of::<VALENTW>());
        assert_eq!(
            offset_of!(VALENTA, ve_valuelen),
            offset_of!(VALENTW, ve_valuelen)
        );
        assert_eq!(
            offset_of!(VALENTA, ve_valueptr),
            offset_of!(VALENTW, ve_valueptr)
        );
        assert_eq!(offset_of!(VALENTA, ve_type), offset_of!(VALENTW, ve_type));
    }

    #[test]
    fn valent_layout_exact_on_lp64() {
        // LP64 Linux x86_64: DWORD=c_ulong (8), DWORD_PTR=usize (8),
        // указатель (8) -> поля на 0/8/16/24, размер 32, выравнивание 8.
        #[cfg(all(target_os = "linux", target_pointer_width = "64"))]
        {
            assert_eq!(offset_of!(VALENTA, ve_valuename), 0);
            assert_eq!(offset_of!(VALENTA, ve_valuelen), 8);
            assert_eq!(offset_of!(VALENTA, ve_valueptr), 16);
            assert_eq!(offset_of!(VALENTA, ve_type), 24);
            assert_eq!(size_of::<VALENTA>(), 32);
            assert_eq!(align_of::<VALENTA>(), 8);
            assert_eq!(offset_of!(VALENTW, ve_valuename), 0);
            assert_eq!(offset_of!(VALENTW, ve_valuelen), 8);
            assert_eq!(offset_of!(VALENTW, ve_valueptr), 16);
            assert_eq!(offset_of!(VALENTW, ve_type), 24);
            assert_eq!(size_of::<VALENTW>(), 32);
            assert_eq!(align_of::<VALENTW>(), 8);
        }
    }

    #[test]
    fn valent_default_is_zeroed() {
        let a = VALENTA::default();
        assert!(a.ve_valuename.is_null());
        assert_eq!(a.ve_valuelen, 0);
        assert_eq!(a.ve_valueptr, 0);
        assert_eq!(a.ve_type, 0);
        let w = VALENTW::default();
        assert!(w.ve_valuename.is_null());
        assert_eq!(w.ve_valuelen, 0);
        assert_eq!(w.ve_valueptr, 0);
        assert_eq!(w.ve_type, 0);
    }
}
