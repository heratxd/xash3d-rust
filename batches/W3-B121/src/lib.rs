//! Порт `xash3d/loader/wine/windows.h` (30 строк) — umbrella-заголовок.
//!
//! Оригинал ничего не определяет, кроме include guard и списка
//! `#include` (строки 4–16): он тянет одиннадцать Win32/Wine-заголовков
//! одним файлом. Rust-аналога `#include` нет, поэтому include-лист
//! зеркалится как документированная карта модулей: отдельные константы
//! `*_H` на каждый заголовок плюс срез [`INCLUDED_HEADERS`] в исходном
//! порядке. Содержимое самих заголовков здесь не дублируется.
//!
//! Единственные типы, объявленные прямо в этом файле, находятся в блоке
//! `#if 0` (строки 18–28) и в оригинале не компилируются; они перенесены
//! как есть (см. [`KANJISTRUCT`]) и помечены отключёнными.
//!
//! Оригинал (verbatim):
//! ```text
//! #ifndef MPLAYER_WINDOWS_H
//! #define MPLAYER_WINDOWS_H
//!
//! #include "windef.h"
//! #include "winbase.h"
//! #include "winuser.h"
//! #include "shell.h"
//! #include "winreg.h"
//! #include "winnetwk.h"
//! #include "winver.h"
//! #include "lzexpand.h"
//! #include "shellapi.h"
//! #include "ole2.h"
//! #include "winnls.h"
//! #include "objbase.h"
//! #include "winspool.h"
//!
//! #if 0
//!   Where does this belong? Nobody uses this stuff anyway.
//! typedef struct {
//! 	BYTE i;  /* much more .... */
//! } KANJISTRUCT;
//! typedef KANJISTRUCT *LPKANJISTRUCT;
//! typedef KANJISTRUCT *NPKANJISTRUCT;
//! typedef KANJISTRUCT *PKANJISTRUCT;
//!
//! #endif /* 0 */
//!
//! #endif /* MPLAYER_WINDOWS_H */
//! ```

/// Include guard оригинала (строки 1–2, 30): `#ifndef MPLAYER_WINDOWS_H`.
pub const GUARD_MACRO: &str = "MPLAYER_WINDOWS_H";

/// `#include "windef.h"` (строка 4).
pub const WINDEF_H: &str = "windef.h";
/// `#include "winbase.h"` (строка 5).
pub const WINBASE_H: &str = "winbase.h";
/// `#include "winuser.h"` (строка 6).
pub const WINUSER_H: &str = "winuser.h";
/// `#include "shell.h"` (строка 7) — не `shellapi.h`, оба есть в списке.
pub const SHELL_H: &str = "shell.h";
/// `#include "winreg.h"` (строка 8).
pub const WINREG_H: &str = "winreg.h";
/// `#include "winnetwk.h"` (строка 9).
pub const WINNETWK_H: &str = "winnetwk.h";
/// `#include "winver.h"` (строка 10).
pub const WINVER_H: &str = "winver.h";
/// `#include "lzexpand.h"` (строка 11).
pub const LZEXPAND_H: &str = "lzexpand.h";
/// `#include "shellapi.h"` (строка 12).
pub const SHELLAPI_H: &str = "shellapi.h";
/// `#include "ole2.h"` (строка 13).
pub const OLE2_H: &str = "ole2.h";
/// `#include "winnls.h"` (строка 14).
pub const WINNLS_H: &str = "winnls.h";
/// `#include "objbase.h"` (строка 15).
pub const OBJBASE_H: &str = "objbase.h";
/// `#include "winspool.h"` (строка 16).
pub const WINSPOOL_H: &str = "winspool.h";

/// Карта модулей: все `#include` оригинала (строки 4–16) в исходном
/// порядке. Исполняемой логики у umbrella-заголовка нет — это только
/// документированный порядок подключения.
pub const INCLUDED_HEADERS: &[&str] = &[
    WINDEF_H,
    WINBASE_H,
    WINUSER_H,
    SHELL_H,
    WINREG_H,
    WINNETWK_H,
    WINVER_H,
    LZEXPAND_H,
    SHELLAPI_H,
    OLE2_H,
    WINNLS_H,
    OBJBASE_H,
    WINSPOOL_H,
];

/// Число заголовков в [`INCLUDED_HEADERS`] (строки 4–16 оригинала).
pub const INCLUDED_HEADER_COUNT: usize = INCLUDED_HEADERS.len();

/// Комментарий отключённого блока (строка 19, внутри `#if 0`).
pub const DISABLED_KANJI_COMMENT: &str =
    "Where does this belong? Nobody uses this stuff anyway.";

/// Блок `#if 0` … `#endif /* 0 */` (строки 18, 28): в оригинале выключен,
/// типы [`KANJISTRUCT`]/[`LPKANJISTRUCT`]/[`NPKANJISTRUCT`]/[`PKANJISTRUCT`]
/// не компилируются и никем не используются.
pub const KANJI_BLOCK_IS_DISABLED: bool = true;

// dedup: BYTE из включённого `windef.h` (строка 137 там: `unsigned char`).
/// integrator: dedup with `wine/windef.h` — C: `typedef unsigned char BYTE;`
#[allow(non_camel_case_types)]
pub type BYTE = u8;

/// `typedef struct { BYTE i; /* much more .... */ } KANJISTRUCT;`
/// (строки 20–22) — в оригинале под `#if 0`, т.е. не компилируется;
/// перенесён для полноты. Комментарий `/* much more .... */` означает,
/// что в оригинале структура неполна: только поле `i`, больше полей нет.
#[allow(non_camel_case_types)]
#[repr(C)]
pub struct KANJISTRUCT {
    /// `BYTE i;` (строка 21).
    pub i: BYTE,
}

/// `typedef KANJISTRUCT *LPKANJISTRUCT;` (строка 23; блок `#if 0`).
#[allow(non_camel_case_types)]
pub type LPKANJISTRUCT = *mut KANJISTRUCT;

/// `typedef KANJISTRUCT *NPKANJISTRUCT;` (строка 24; блок `#if 0`).
#[allow(non_camel_case_types)]
pub type NPKANJISTRUCT = *mut KANJISTRUCT;

/// `typedef KANJISTRUCT *PKANJISTRUCT;` (строка 25; блок `#if 0`).
#[allow(non_camel_case_types)]
pub type PKANJISTRUCT = *mut KANJISTRUCT;

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::size_of;
    use std::ptr::null_mut;

    #[test]
    fn include_list_matches_original_order() {
        assert_eq!(GUARD_MACRO, "MPLAYER_WINDOWS_H");
        assert_eq!(INCLUDED_HEADER_COUNT, 13);
        assert_eq!(
            INCLUDED_HEADERS,
            &[
                "windef.h",
                "winbase.h",
                "winuser.h",
                "shell.h",
                "winreg.h",
                "winnetwk.h",
                "winver.h",
                "lzexpand.h",
                "shellapi.h",
                "ole2.h",
                "winnls.h",
                "objbase.h",
                "winspool.h",
            ]
        );
        // Отдельные константы совпадают со срезом по позициям (строки 4–16).
        assert_eq!(WINDEF_H, INCLUDED_HEADERS[0]);
        assert_eq!(WINBASE_H, INCLUDED_HEADERS[1]);
        assert_eq!(WINUSER_H, INCLUDED_HEADERS[2]);
        assert_eq!(SHELL_H, INCLUDED_HEADERS[3]);
        assert_eq!(WINREG_H, INCLUDED_HEADERS[4]);
        assert_eq!(WINNETWK_H, INCLUDED_HEADERS[5]);
        assert_eq!(WINVER_H, INCLUDED_HEADERS[6]);
        assert_eq!(LZEXPAND_H, INCLUDED_HEADERS[7]);
        assert_eq!(SHELLAPI_H, INCLUDED_HEADERS[8]);
        assert_eq!(OLE2_H, INCLUDED_HEADERS[9]);
        assert_eq!(WINNLS_H, INCLUDED_HEADERS[10]);
        assert_eq!(OBJBASE_H, INCLUDED_HEADERS[11]);
        assert_eq!(WINSPOOL_H, INCLUDED_HEADERS[12]);
    }

    #[test]
    fn disabled_kanji_block_matches_original() {
        assert!(KANJI_BLOCK_IS_DISABLED);
        assert_eq!(
            DISABLED_KANJI_COMMENT,
            "Where does this belong? Nobody uses this stuff anyway."
        );
        // Единственное поле — BYTE i (строка 21), размер не выдуман.
        assert_eq!(size_of::<KANJISTRUCT>(), size_of::<BYTE>());
        let mut k: KANJISTRUCT = KANJISTRUCT { i: 0xAB };
        assert_eq!(k.i, 0xAB);
        // Указательные typedef-алиасы (строки 23–25) принимают указатель.
        let lp: LPKANJISTRUCT = &mut k;
        let np: NPKANJISTRUCT = &mut k;
        let p: PKANJISTRUCT = &mut k;
        assert!(!lp.is_null() && !np.is_null() && !p.is_null());
        let none_lp: LPKANJISTRUCT = null_mut();
        let none_np: NPKANJISTRUCT = null_mut();
        let none_p: PKANJISTRUCT = null_mut();
        assert!(none_lp.is_null() && none_np.is_null() && none_p.is_null());
    }
}
