//! W3-B090 — порт `xash3d/loader/mangle.h` (40 строк, исходник из MPlayer, GPL).
//!
//! Оригинал (строки 28–38, всё остальное — лицензия и include guard):
//! ```c
//! #include "config.h"
//!
//! #if (__GNUC__ * 100 + __GNUC_MINOR__ >= 300)
//! #define attribute_used __attribute__((used))
//! #else
//! #define attribute_used
//! #endif
//!
//! #if ARCH_X86_64 && defined(PIC)
//! #define MANGLE(a) EXTERN_PREFIX #a "(%%rip)"
//! #else
//! #define MANGLE(a) EXTERN_PREFIX #a
//! #endif
//! ```
//!
//! Единственный потребитель в дереве: `loader/win32.c:4931` —
//! `MANGLE(exp_EH_prolog)":` внутри inline-asm строки `exp_EH_prolog_dummy`.
//! `attribute_used` в дереве нигде не используется (только определяется).
//!
//! Сопоставление с Rust:
//! - `MANGLE(a)` (stringify идентификатора + [`EXTERN_PREFIX`]) →
//!   [`mangle`] / параметрическая [`mangle_with`] + макрос [`MANGLE`].
//!   Ветка `(%rip)` добавляется ровно при `arch_x86_64 && pic`.
//! - `attribute_used` → предикат [`gcc_supports_attribute_used`]
//!   (та же арифметика `major*100+minor >= 300`) и константа
//!   [`ATTRIBUTE_USED`]; в Rust эквивалент — атрибут `#[used]` на static.
//!
//! Важная деталь: суффикс в C — литерал `(%%rip)`. Двойной `%` схлопывает
//! GCC при обработке asm-шаблона; Rust `core::arch::asm!` этого не делает.
//! Здесь сохранён именно C-текст ([`RIP_SUFFIX`]), см. NEEDS в SUMMARY.md.
//!
//! В дереве `loader/config.h` заданы только `EXTERN_PREFIX ""` и
//! `ARCH_X86_32 1` (`ARCH_X86_64` не определён → препроцессор подставляет 0),
//! поэтому фактический `MANGLE(a)` в этой сборке — просто имя без префикса.

/// DEDUP: `EXTERN_PREFIX` из `loader/config.h` (батч W3-B083) — пустой префикс.
pub const EXTERN_PREFIX: &str = "";

/// DEDUP: `ARCH_X86_32` из `loader/config.h` (батч W3-B083).
/// В `mangle.h` напрямую не читается, но это та самая конфигурация,
/// в которой `ARCH_X86_64` не определён.
pub const ARCH_X86_32: i32 = 1;

/// `ARCH_X86_64`: в `loader/config.h` не определён (в C подставлялся как 0).
/// Здесь производная от таргета компилятора; решает только вместе с [`PIC`].
pub const ARCH_X86_64: bool = cfg!(target_arch = "x86_64");

/// `defined(PIC)` из условия `#if ARCH_X86_64 && defined(PIC)`.
/// У стабильного Rust нет `cfg!(pic)`, поэтому по умолчанию `false`;
/// нужную сборку передают явно через [`mangle_with`].
pub const PIC: bool = false;

/// Суффикс ветки x86-64/PIC — дословно как в C: `(%%rip)`.
pub const RIP_SUFFIX: &str = "(%%rip)";

/// Предикат условия `#if (__GNUC__ * 100 + __GNUC_MINOR__ >= 300)`:
/// `__attribute__((used))` определён только начиная с GCC 3.0.
pub const fn gcc_supports_attribute_used(gnuc_major: u32, gnuc_minor: u32) -> bool {
    gnuc_major.wrapping_mul(100).wrapping_add(gnuc_minor) >= 300
}

/// `attribute_used` определён (не пуст). Для современных GCC/clang и
/// rustc это всегда `true`: эквивалент в Rust — `#[used]` на static-переменных
/// (атрибут используется на месте, макросом не выражается).
pub const ATTRIBUTE_USED: bool = true;

/// Точная параметрическая реплика обеих веток `MANGLE(a)`:
/// `EXTERN_PREFIX #a "(%%rip)"` при `arch_x86_64 && pic`, иначе `EXTERN_PREFIX #a`.
pub fn mangle_with(name: &str, extern_prefix: &str, arch_x86_64: bool, pic: bool) -> String {
    if arch_x86_64 && pic {
        format!("{}{}{}", extern_prefix, name, RIP_SUFFIX)
    } else {
        format!("{}{}", extern_prefix, name)
    }
}

/// `MANGLE(a)` с конфигурацией этого дерева: [`EXTERN_PREFIX`],
/// [`ARCH_X86_64`], [`PIC`]. При текущих константах — просто имя символа.
pub fn mangle(name: &str) -> String {
    mangle_with(name, EXTERN_PREFIX, ARCH_X86_64, PIC)
}

/// `MANGLE(a)` из `mangle.h`: идентификатор строкой ([`stringify`]), либо
/// готовое строковое имя; дальше — [`mangle`].
///
/// ```text
/// MANGLE(exp_EH_prolog)  // -> "exp_EH_prolog" при конфигурации дерева
/// ```
#[macro_export]
#[allow(non_snake_case)]
macro_rules! MANGLE {
    ($name:ident) => {
        $crate::mangle(stringify!($name))
    };
    ($name:expr) => {
        $crate::mangle($name)
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gcc_attribute_used_boundary() {
        assert!(!gcc_supports_attribute_used(2, 95));
        assert!(!gcc_supports_attribute_used(2, 99));
        assert!(gcc_supports_attribute_used(3, 0));
        assert!(gcc_supports_attribute_used(4, 0));
        // та же арифметика препроцессора: 2*100+100 >= 300
        assert!(gcc_supports_attribute_used(2, 100));
        assert!(ATTRIBUTE_USED);
    }

    #[test]
    fn mangle_plain_branch() {
        assert_eq!(mangle_with("exp_EH_prolog", "", false, false), "exp_EH_prolog");
        assert_eq!(mangle_with("exp_EH_prolog", "", true, false), "exp_EH_prolog");
        assert_eq!(mangle_with("exp_EH_prolog", "", false, true), "exp_EH_prolog");
        assert_eq!(mangle_with("wrapper", "_", false, true), "_wrapper");
    }

    #[test]
    fn mangle_rip_branch() {
        assert_eq!(mangle_with("exp_EH_prolog", "", true, true), "exp_EH_prolog(%%rip)");
        assert_eq!(mangle_with("wrapper", "_", true, true), "_wrapper(%%rip)");
    }

    #[test]
    fn mangle_default_matches_tree_config() {
        // EXTERN_PREFIX="", PIC=false -> суффикса нет на любом таргете.
        assert_eq!(mangle("exp_EH_prolog"), "exp_EH_prolog");
        assert_eq!(EXTERN_PREFIX, "");
        assert_eq!(ARCH_X86_32, 1);
        assert!(!PIC);
    }

    #[test]
    fn mangle_macro_ident_and_expr() {
        assert_eq!(crate::MANGLE!(exp_EH_prolog), "exp_EH_prolog");
        assert_eq!(crate::MANGLE!("wrapper"), "wrapper");
    }
}
