//! Порт `xash3d/loader/wine/pshpack4.h` (14 строк).
//!
//! Packing pragma header: парный к `poppack.h` и остальным `pshpack*.h`
//! заголовок Wine/MPlayer, должен был делать `#pragma pack(4)` — push
//! выравнивания 4 для последующих структур.
//!
//! ВАЖНО: в этом файле прагмы закомментированы (`//#pragma pack(4)`,
//! строка 5, и `//#pragma pack()`, строка 7), поэтому на поддерживаемом
//! компиляторе заголовок фактически только ставит include guard.
//! Rust-аналога `#pragma pack(push)` нет (нет стека push-ов;
//! `#[repr(C, packed(4))]` задаётся на самом типе), поэтому порт —
//! только документационные константы и комментарии, дословно
//! повторяющие строки оригинала. Исполняемой логики нет.
//!
//! Оригинал (verbatim logic):
//! ```text
//! #ifndef MPLAYER_PSHPACK_H
//! #define MPLAYER_PSHPACK_H 4
//!
//! #if defined(__GNUC__) || defined(__SUNPRO_CC)
//! //#pragma pack(4)
//! #elif defined(__SUNPRO_C)
//! //#pragma pack()
//! #elif !defined(RC_INVOKED)
//! #error "4 as alignment isn't supported by the compiler"
//! #endif /* defined(__GNUC__) || defined(__SUNPRO_CC) ; !defined(RC_INVOKED) */
//!
//! #else /* MPLAYER_PSHPACK_H */
//! #error "Nested pushing of alignment isn't supported by the compiler"
//! #endif /* MPLAYER_PSHPACK_H */
//! ```

/// Значение выравнивания из `#pragma pack(4)` (строка 5; в оригинале
/// прагма закомментирована) — одновременно значение include guard
/// `#define MPLAYER_PSHPACK_H 4` (строка 2).
pub const PACK_VALUE: usize = 4;

/// Include guard из оригинала (строки 1–2, 12).
///
/// В C: первое включение определяет `MPLAYER_PSHPACK_H` (= [`PACK_VALUE`]),
/// повторное включение без `poppack.h` между ними попадает в `#else`
/// (строки 12–13) и даёт [`NESTED_PUSH_ERROR`].
pub const GUARD_MACRO: &str = "MPLAYER_PSHPACK_H";

/// Значение include guard из оригинала: `#define MPLAYER_PSHPACK_H 4`
/// (строка 2) — совпадает с [`PACK_VALUE`].
pub const GUARD_VALUE: usize = 4;

/// Макросы компиляторов первой ветки (строка 4):
/// `defined(__GNUC__) || defined(__SUNPRO_CC)` — для них должна была
/// применяться `#pragma pack(4)` (строка 5, закомментирована).
pub const SUPPORTED_COMPILER_MACROS: &[&str] = &["__GNUC__", "__SUNPRO_CC"];

/// Макрос второй ветки (строка 6): `defined(__SUNPRO_C)` — для него
/// вместо `pack(4)` шла (закомментированная) `#pragma pack()` (строка 7).
pub const FALLBACK_COMPILER_MACROS: &[&str] = &["__SUNPRO_C"];

/// Текст прагмы из строки 5: `//#pragma pack(4)` (закомментирован).
pub const PRAGMA_TEXT: &str = "#pragma pack(4)";

/// Текст прагмы второй ветки из строки 7: `//#pragma pack()`
/// (пустой аргумент, закомментирован).
pub const FALLBACK_PRAGMA_TEXT: &str = "#pragma pack()";

/// Прагмы в оригинале закомментированы (`//` в строках 5 и 7), т.е.
/// реального push выравнивания файл не делает; константы выше —
/// только документация.
pub const PRAGMA_IS_COMMENTED_OUT: bool = true;

/// Макрос-исключение из строки 8: `#elif !defined(RC_INVOKED)` — при
/// `RC_INVOKED` (ресурсный компилятор) ошибка неподдерживаемого
/// компилятора не выдаётся.
pub const RC_INVOKED_MACRO: &str = "RC_INVOKED";

/// Ошибка строки 9: выдаётся, если компилятор не из
/// [`SUPPORTED_COMPILER_MACROS`] / [`FALLBACK_COMPILER_MACROS`]
/// и `RC_INVOKED` не определён.
pub const UNSUPPORTED_COMPILER_ERROR: &str =
    "4 as alignment isn't supported by the compiler";

/// Ошибка строки 13: выдаётся при повторном включении, когда
/// [`GUARD_MACRO`] уже определён (nested push без промежуточного pop).
pub const NESTED_PUSH_ERROR: &str =
    "Nested pushing of alignment isn't supported by the compiler";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_match_original_lines() {
        assert_eq!(PACK_VALUE, 4);
        assert_eq!(GUARD_MACRO, "MPLAYER_PSHPACK_H");
        assert_eq!(GUARD_VALUE, 4);
        // Строка 2: значение guard совпадает с выравниванием.
        assert_eq!(GUARD_VALUE, PACK_VALUE);
        assert_eq!(SUPPORTED_COMPILER_MACROS, &["__GNUC__", "__SUNPRO_CC"]);
        assert_eq!(FALLBACK_COMPILER_MACROS, &["__SUNPRO_C"]);
        assert_eq!(PRAGMA_TEXT, "#pragma pack(4)");
        assert_eq!(FALLBACK_PRAGMA_TEXT, "#pragma pack()");
        assert!(PRAGMA_IS_COMMENTED_OUT);
        assert_eq!(RC_INVOKED_MACRO, "RC_INVOKED");
        assert_eq!(
            UNSUPPORTED_COMPILER_ERROR,
            "4 as alignment isn't supported by the compiler"
        );
        assert_eq!(
            NESTED_PUSH_ERROR,
            "Nested pushing of alignment isn't supported by the compiler"
        );
    }
}
