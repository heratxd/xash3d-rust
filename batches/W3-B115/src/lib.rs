//! Порт `xash3d/loader/wine/pshpack2.h` (12 строк).
//!
//! Packing pragma header: парный к `poppack.h` и остальным `pshpack*.h`
//! заголовок Wine/MPlayer, должен был делать `#pragma pack(2)` — push
//! выравнивания 2 для последующих структур.
//!
//! ВАЖНО: в этом файле прагма закомментирована (`//#pragma pack(2)`,
//! строка 5), поэтому на поддерживаемом компиляторе заголовок фактически
//! только ставит include guard. Rust-аналога `#pragma pack(push)` нет
//! (нет стека push-ов; `#[repr(C, packed(2))]` задаётся на самом типе),
//! поэтому порт — только документационные константы и комментарии,
//! дословно повторяющие строки оригинала. Исполняемой логики нет.
//!
//! Оригинал (verbatim logic):
//! ```text
//! #ifndef MPLAYER_PSHPACK_H
//! #define MPLAYER_PSHPACK_H 2
//!
//! #if defined(__GNUC__) || defined(__SUNPRO_C) || defined(__SUNPRO_CC)
//! //#pragma pack(2)
//! #elif !defined(RC_INVOKED)
//! #error "2 as alignment isn't supported by the compiler"
//! #endif /* defined(__GNUC__) || defined(__SUNPRO_CC) ; !defined(RC_INVOKED) */
//!
//! #else /* MPLAYER_PSHPACK_H */
//! #error "Nested pushing of alignment isn't supported by the compiler"
//! #endif /* MPLAYER_PSHPACK_H */
//! ```

/// Значение выравнивания из `#pragma pack(2)` (строка 5; в оригинале
/// прагма закомментирована) — одновременно значение include guard
/// `#define MPLAYER_PSHPACK_H 2` (строка 2).
pub const PACK_VALUE: usize = 2;

/// Include guard из оригинала (строки 1–2, 10).
///
/// В C: первое включение определяет `MPLAYER_PSHPACK_H` (= [`PACK_VALUE`]),
/// повторное включение без `poppack.h` между ними попадает в `#else`
/// (строки 10–11) и даёт [`NESTED_PUSH_ERROR`].
pub const GUARD_MACRO: &str = "MPLAYER_PSHPACK_H";

/// Значение include guard из оригинала: `#define MPLAYER_PSHPACK_H 2`
/// (строка 2) — совпадает с [`PACK_VALUE`].
pub const GUARD_VALUE: usize = 2;

/// Макросы компиляторов, для которых ветка строки 4 проходит без ошибки:
/// `defined(__GNUC__) || defined(__SUNPRO_C) || defined(__SUNPRO_CC)`.
pub const SUPPORTED_COMPILER_MACROS: &[&str] = &["__GNUC__", "__SUNPRO_C", "__SUNPRO_CC"];

/// Текст прагмы из строки 5: `//#pragma pack(2)` (закомментирован).
pub const PRAGMA_TEXT: &str = "#pragma pack(2)";

/// Прагма в оригинале закомментирована (`//` в строке 5), т.е. реального
/// push выравнивания файл не делает; константы выше — только документация.
pub const PRAGMA_IS_COMMENTED_OUT: bool = true;

/// Макрос-исключение из строки 6: `#elif !defined(RC_INVOKED)` — при
/// `RC_INVOKED` (ресурсный компилятор) ошибка неподдерживаемого
/// компилятора не выдаётся.
pub const RC_INVOKED_MACRO: &str = "RC_INVOKED";

/// Ошибка строки 7: выдаётся, если компилятор не из
/// [`SUPPORTED_COMPILER_MACROS`] и `RC_INVOKED` не определён.
pub const UNSUPPORTED_COMPILER_ERROR: &str =
    "2 as alignment isn't supported by the compiler";

/// Ошибка строки 11: выдаётся при повторном включении, когда
/// [`GUARD_MACRO`] уже определён (nested push без промежуточного pop).
pub const NESTED_PUSH_ERROR: &str =
    "Nested pushing of alignment isn't supported by the compiler";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_match_original_lines() {
        assert_eq!(PACK_VALUE, 2);
        assert_eq!(GUARD_MACRO, "MPLAYER_PSHPACK_H");
        assert_eq!(GUARD_VALUE, 2);
        // Строка 2: значение guard совпадает с выравниванием.
        assert_eq!(GUARD_VALUE, PACK_VALUE);
        assert_eq!(
            SUPPORTED_COMPILER_MACROS,
            &["__GNUC__", "__SUNPRO_C", "__SUNPRO_CC"]
        );
        assert_eq!(PRAGMA_TEXT, "#pragma pack(2)");
        assert!(PRAGMA_IS_COMMENTED_OUT);
        assert_eq!(RC_INVOKED_MACRO, "RC_INVOKED");
        assert_eq!(
            UNSUPPORTED_COMPILER_ERROR,
            "2 as alignment isn't supported by the compiler"
        );
        assert_eq!(
            NESTED_PUSH_ERROR,
            "Nested pushing of alignment isn't supported by the compiler"
        );
    }
}
