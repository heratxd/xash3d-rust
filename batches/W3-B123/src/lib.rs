//! Порт `xash3d/loader/wine/winestring.h` (15 строк).
//!
//! Исходник — include guard `MPLAYER_WINESTRING_H`, `#include <strings.h>`,
//! `#include "windef.h"`, четыре объявления функций копирования строк
//! A<->W (тел нет, определения — вне этого заголовка) и один макрос-алиас.
//! Здесь функции объявлены блоком `unsafe extern "C"` с точными
//! C-сигнатурами и именами.
//!
//! Оригинал (строки 8-13, дословно):
//! ```text
//! LPWSTR WINAPI lstrcpyAtoW(LPWSTR,LPCSTR);
//! LPSTR  WINAPI lstrcpyWtoA(LPSTR,LPCWSTR);
//! LPWSTR WINAPI lstrcpynAtoW(LPWSTR,LPCSTR,INT);
//! LPSTR  WINAPI lstrcpynWtoA(LPSTR,LPCWSTR,INT);
//! #define lstrncmpiA strncasecmp
//! ```
//!
//! `WINAPI` (`__stdcall`, `wine/windef.h:101`) на x86_64 в `windef.h`
//! пустой макрос (ветка `#else` на строках 93-98), поэтому все функции —
//! `extern "C"` (на i386 понадобился бы `stdcall`).
//!
//! `#define lstrncmpiA strncasecmp` (строка 13) символа `lstrncmpiA` не
//! создаёт: в C это просто подстановка имени из `<strings.h>` (строка 4).
//! Поэтому ниже объявлена сама `strncasecmp`, а `lstrncmpiA` сохранён
//! только как doc-alias; отдельного символа `lstrncmpiA` нет.

#![allow(non_snake_case, non_camel_case_types)]

use std::ffi::{c_char, c_int};

// =====================================================================
// dedup-типы из включённого "windef.h" (integrator: свести с каноническими)
// =====================================================================

/// integrator: dedup with `wine/windef.h` — C: `typedef int INT;` (строка 132).
pub type INT = c_int;

/// integrator: dedup with `wine/windef.h` — C: `typedef char CHAR;` (строка 141).
pub type CHAR = c_char;

/// integrator: dedup with `wine/windef.h` — C: `typedef unsigned short WCHAR;`
/// (строка 147; «we really need 16 bit characters»).
pub type WCHAR = u16;

/// integrator: dedup with `wine/windef.h` — C: `typedef CHAR *LPSTR;` (строка 199).
pub type LPSTR = *mut CHAR;

/// integrator: dedup with `wine/windef.h` — C: `typedef const CHAR *LPCSTR;` (строка 201).
pub type LPCSTR = *const CHAR;

/// integrator: dedup with `wine/windef.h` — C: `typedef WCHAR *LPWSTR;` (строка 203).
pub type LPWSTR = *mut WCHAR;

/// integrator: dedup with `wine/windef.h` — C: `typedef const WCHAR *LPCWSTR;` (строка 205).
pub type LPCWSTR = *const WCHAR;

// =====================================================================
// Объявления функций (определения — вне заголовка, см. шапку модуля)
// Имена параметров в оригинале не заданы; dest/src/count — только
// локальные имена Rust-объявлений, на ABI не влияют.
// =====================================================================

unsafe extern "C" {
    /// C: `LPWSTR WINAPI lstrcpyAtoW(LPWSTR,LPCSTR);`
    pub fn lstrcpyAtoW(dest: LPWSTR, src: LPCSTR) -> LPWSTR;

    /// C: `LPSTR WINAPI lstrcpyWtoA(LPSTR,LPCWSTR);`
    pub fn lstrcpyWtoA(dest: LPSTR, src: LPCWSTR) -> LPSTR;

    /// C: `LPWSTR WINAPI lstrcpynAtoW(LPWSTR,LPCSTR,INT);`
    pub fn lstrcpynAtoW(dest: LPWSTR, src: LPCSTR, count: INT) -> LPWSTR;

    /// C: `LPSTR WINAPI lstrcpynWtoA(LPSTR,LPCWSTR,INT);`
    pub fn lstrcpynWtoA(dest: LPSTR, src: LPCWSTR, count: INT) -> LPSTR;

    /// C `<strings.h>`: `int strncasecmp(const char *s1, const char *s2, size_t n);`
    /// Цель макроса `#define lstrncmpiA strncasecmp` (строка 13 исходника).
    #[doc(alias = "lstrncmpiA")]
    pub fn strncasecmp(s1: *const c_char, s2: *const c_char, n: usize) -> c_int;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::size_of;
    use std::ptr;

    #[test]
    fn dedup_alias_sizes() {
        // INT = int, CHAR = char, WCHAR = unsigned short; LP* — указатели;
        // размеры сверены с underlying C-типами из windef.h.
        assert_eq!(size_of::<INT>(), size_of::<c_int>());
        assert_eq!(size_of::<INT>(), 4);
        assert_eq!(size_of::<CHAR>(), size_of::<c_char>());
        assert_eq!(size_of::<CHAR>(), 1);
        assert_eq!(size_of::<WCHAR>(), 2);
        assert_eq!(size_of::<LPSTR>(), size_of::<*mut c_char>());
        assert_eq!(size_of::<LPCSTR>(), size_of::<*const c_char>());
        assert_eq!(size_of::<LPWSTR>(), size_of::<*mut u16>());
        assert_eq!(size_of::<LPCWSTR>(), size_of::<*const u16>());
    }

    #[test]
    fn null_pointers() {
        // Все LP*-типы заголовка — указатели; NULL создаётся и проверяется.
        // Сами extern-функции в тестах не вызываются (линковка — на интеграторе).
        let a: LPWSTR = ptr::null_mut();
        let b: LPCSTR = ptr::null();
        let c: LPSTR = ptr::null_mut();
        let d: LPCWSTR = ptr::null();
        assert!(a.is_null() && b.is_null() && c.is_null() && d.is_null());
    }
}
