//! Порт `xash3d/mainui/extdll_menu.h` (85 строк; внутри — guard
//! `EXTDLL_H`, подпись «extdll.h - must be included into the all ui files»).
//!
//! Перенесено точно содержимое самого файла: базовые `typedef`
//! (`cmpfunc`, `BOOL`, `qboolean`, `byte`, `uint`, `uint32`) и
//! макросы `FALSE`/`TRUE`. Структур, enum и функций в файле нет,
//! поэтому `#[repr(C)]` здесь неприменим; единственный fn-указатель
//! (`cmpfunc`) — `extern "C"`, обёрнут в `Option` по fn-pointer
//! правилу: `None` соответствует NULL в C.
//!
//! `#include "menu_int.h"` (строка 83) НЕ портируется повторно:
//! этот заголовок уже портирован отдельным батчем `W2-B005`
//! (crate `w2_b005`) — integrator: dedup. Собственные typedef'ы
//! этого файла на типы из `menu_int.h` не ссылаются, поэтому
//! локальных заглушек для них не нужно.
//!
//! Не портируются (не API): `EXPORT` (`__declspec(dllexport)`),
//! MSVC `#pragma warning`, шимы `final`/`constexpr`/`override` для
//! старых MSVC, `#undef bound`, include'ы C-runtime
//! (`assert.h`/`string.h`/`stdio.h`/`stdlib.h`/`math.h`/`ctype.h`)
//! и платформенные алиасы `stricmp`/`strnicmp`/`snprintf` —
//! см. NEEDS в `SUMMARY.md`.

#![allow(non_camel_case_types, non_snake_case, dead_code)]

use core::ffi::{c_int, c_uint, c_void};

// --- Базовые typedef'ы (строки 76-81) ---

/// C: `typedef int (*cmpfunc)( const void *a, const void *b );`
///
/// Компаратор для `qsort`-подобных вызовов. `None` = NULL в C.
///
/// SAFETY: вызов — `unsafe` (см. [`cmpfunc`]): указатели должны
/// быть валидны на время вызова, как в C.
pub type cmpfunc = Option<unsafe extern "C" fn(*const c_void, *const c_void) -> c_int>;

/// C: `typedef int BOOL;` (integrator: dedup с общими определениями
/// `BOOL` в других батчах).
pub type BOOL = c_int;

/// C: `typedef int qboolean;` (integrator: dedup).
pub type qboolean = c_int;

/// C: `typedef unsigned char byte;` (integrator: dedup с общим `byte`).
pub type byte = u8;

/// C: `typedef unsigned int uint;` (integrator: dedup).
pub type uint = c_uint;

/// C: `typedef unsigned int uint32; //!!!` (integrator: dedup).
/// В C это именно `unsigned int` (пометка `//!!!` в оригинале);
/// на целевой платформе он 32-битный, поэтому здесь `u32`.
pub type uint32 = u32;

// --- Булевы макросы (строки 59-65) ---

/// C: `#define FALSE 0` (если не задан ранее).
pub const FALSE: c_int = 0;

/// C: `#define TRUE (!FALSE)` — т.е. 1 (если не задан ранее).
/// В C `!` — логическое НЕ, поэтому `!0 == 1`; в Rust `!` на `c_int`
/// — побитовое НЕ (`!0 == -1`), повторять его дословно нельзя:
/// `(FALSE == 0) as c_int` даёт именно логическое отрицание.
pub const TRUE: c_int = (FALSE == 0) as c_int;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typedef_sizes_match_c() {
        assert_eq!(core::mem::size_of::<BOOL>(), 4);
        assert_eq!(core::mem::size_of::<qboolean>(), 4);
        assert_eq!(core::mem::size_of::<byte>(), 1);
        assert_eq!(core::mem::size_of::<uint>(), 4);
        assert_eq!(core::mem::size_of::<uint32>(), 4);
        assert_eq!(core::mem::align_of::<uint32>(), 4);
        // Option<fn> — один указатель (NULL = None).
        assert_eq!(
            core::mem::size_of::<cmpfunc>(),
            core::mem::size_of::<*const c_void>()
        );
    }

    #[test]
    fn false_true_verbatim() {
        assert_eq!(FALSE, 0);
        assert_eq!(TRUE, 1);
        // C: `!FALSE` — логическое НЕ над 0, т.е. 1; Rust `!FALSE`
        // на `c_int` — побитовое НЕ (-1), так сравнивать нельзя.
        assert_eq!(TRUE, (FALSE == 0) as c_int);
        assert_ne!(TRUE, !FALSE);
    }

    #[test]
    fn cmpfunc_accepts_none_and_some() {
        unsafe extern "C" fn always_equal(
            _a: *const c_void,
            _b: *const c_void,
        ) -> c_int {
            0
        }

        let none_cmp: cmpfunc = None;
        assert!(none_cmp.is_none());

        let some_cmp: cmpfunc = Some(always_equal);
        let f = some_cmp.expect("Some(cmpfunc)");
        // SAFETY: тестовая функция игнорирует указатели.
        assert_eq!(unsafe { f(core::ptr::null(), core::ptr::null()) }, 0);
    }
}
