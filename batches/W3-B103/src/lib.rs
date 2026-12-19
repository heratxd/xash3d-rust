//! Порт `xash3d/loader/wine/elfdll.h` (13 строк).
//!
//! Исходник — только include guard `MPLAYER_ELFDLL_H`, `#include "module.h"`
//! и `#include "windef.h"` и четыре объявления функций (тел нет, определения —
//! в `xash3d/loader/elfdll.c`, другой батч). Здесь функции объявлены блоком
//! `unsafe extern "C"` с точными C-сигнатурами и именами.
//!
//! Типы из включённых заголовков — минимальные dedup-алиасы (см. NEEDS):
//! `DWORD`/`LPCSTR`/`HINSTANCE16` — из `wine/windef.h`, `WINE_MODREF` —
//! непрозрачный указательный тип из `wine/module.h` (`struct wine_modref`),
//! в этом файле выступающий только за указателем.

#![allow(non_snake_case, non_camel_case_types)]

use std::ffi::{c_char, c_int, c_ulong, c_ushort, c_void};

// =====================================================================
// dedup-типы из включённых заголовков (integrator: свести с каноническими)
// =====================================================================

/// integrator: dedup with `wine/windef.h` — C: `typedef unsigned long DWORD;`
/// (`unsigned long` хоста — `c_ulong`; LP64 Linux, как компилируется loader).
pub type DWORD = c_ulong;

/// integrator: dedup with `wine/windef.h` — C: `typedef const CHAR *LPCSTR;`
/// (`CHAR` = `char` = `c_char`).
pub type LPCSTR = *const c_char;

/// integrator: dedup with `wine/windef.h` — C: `typedef unsigned short UINT16;`,
/// `typedef UINT16 HANDLE16;`, `DECLARE_HANDLE16(HINSTANCE)` даёт
/// `typedef HANDLE16 HINSTANCE16;`.
pub type HINSTANCE16 = c_ushort;

/// integrator: dedup with `wine/module.h` — C: `typedef struct wine_modref
/// { ... } WINE_MODREF;`. В `elfdll.h` используется только за указателем,
/// полная структура здесь не воспроизводится: при интеграции заменить
/// каноническим определением из `module.h`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WINE_MODREF {
    pub _private: [u8; 0],
}

// =====================================================================
// Объявления функций (определения — в elfdll.c, см. шапку модуля)
// =====================================================================

unsafe extern "C" {
    /// C: `WINE_MODREF *ELFDLL_LoadLibraryExA(LPCSTR libname, DWORD flags);`
    pub fn ELFDLL_LoadLibraryExA(libname: LPCSTR, flags: DWORD) -> *mut WINE_MODREF;

    /// C: `HINSTANCE16 ELFDLL_LoadModule16(LPCSTR libname);`
    pub fn ELFDLL_LoadModule16(libname: LPCSTR) -> HINSTANCE16;

    /// C: `void ELFDLL_UnloadLibrary(WINE_MODREF *wm);`
    pub fn ELFDLL_UnloadLibrary(wm: *mut WINE_MODREF);

    /// C: `void *ELFDLL_dlopen(const char *libname, int flags);`
    pub fn ELFDLL_dlopen(libname: *const c_char, flags: c_int) -> *mut c_void;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::size_of;
    use std::ptr;

    #[test]
    fn dedup_alias_sizes() {
        // DWORD = unsigned long хоста, HINSTANCE16 = unsigned short,
        // LPCSTR — указатель; размеры сверены с underlying C-типами.
        assert_eq!(size_of::<DWORD>(), size_of::<c_ulong>());
        assert_eq!(size_of::<HINSTANCE16>(), size_of::<c_ushort>());
        assert_eq!(size_of::<HINSTANCE16>(), 2);
        assert_eq!(size_of::<LPCSTR>(), size_of::<*const c_char>());
    }

    #[test]
    fn wine_modref_null_pointer() {
        // WINE_MODREF в этом заголовке — только указательный тип (NULL = нет модуля).
        let wm: *mut WINE_MODREF = ptr::null_mut();
        assert!(wm.is_null());
    }
}
