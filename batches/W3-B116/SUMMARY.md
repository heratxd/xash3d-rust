# W3-B116 — pshpack4.h

## API / что это

Оригинал: `xash3d/loader/wine/pshpack4.h` (14 строк) — packing pragma заголовок Wine/MPlayer, парный к `poppack.h` (W3-B113) и `pshpack2.h` (W3-B115).

Логика оригинала (целиком, без добавок):
- `#ifndef MPLAYER_PSHPACK_H` / `#define MPLAYER_PSHPACK_H 4` (стр. 1–2) — include guard, значение = выравнивание.
- `__GNUC__` или `__SUNPRO_CC` (стр. 4): `//#pragma pack(4)` (стр. 5, закомментирована).
- `__SUNPRO_C` (стр. 6): `//#pragma pack()` (стр. 7, пустой аргумент, тоже закомментирована) — отличие от `pshpack2.h`, где `__SUNPRO_C` входит в первую ветку.
- Иначе, не `RC_INVOKED` (стр. 8): `#error "4 as alignment isn't supported by the compiler"` (стр. 9).
- Повторное включение без pop (стр. 12–13): `#error "Nested pushing of alignment isn't supported by the compiler"`.

В Rust эквивалента `#pragma pack(push)` нет (нет стека push-ов; `#[repr(C, packed(4))]` задаётся на самом типе), а прагмы в оригинале закомментированы, поэтому порт — только документационные константы и комментарии, дословно повторяющие строки оригинала:

| Константа | Значение | Строки оригинала |
|---|---|---|
| `PACK_VALUE` | `4` | 2, 5 (`#pragma pack(4)`) |
| `GUARD_MACRO` | `"MPLAYER_PSHPACK_H"` | 1–2, 12 |
| `GUARD_VALUE` | `4` | 2 |
| `SUPPORTED_COMPILER_MACROS` | `["__GNUC__", "__SUNPRO_CC"]` | 4 |
| `FALLBACK_COMPILER_MACROS` | `["__SUNPRO_C"]` | 6 |
| `PRAGMA_TEXT` | `"#pragma pack(4)"` | 5 |
| `FALLBACK_PRAGMA_TEXT` | `"#pragma pack()"` | 7 |
| `PRAGMA_IS_COMMENTED_OUT` | `true` | 5, 7 |
| `RC_INVOKED_MACRO` | `"RC_INVOKED"` | 8 |
| `UNSUPPORTED_COMPILER_ERROR` | `"4 as alignment isn't supported by the compiler"` | 9 |
| `NESTED_PUSH_ERROR` | `"Nested pushing of alignment isn't supported by the compiler"` | 13 |

Исполняемой логики, типов и макросов в оригинале нет; в порт ничего не добавлено сверх констант выше и одного теста, сверяющего их со строками оригинала.

## NEEDS

- Ничего. Заголовок чисто препроцессорный; потребителей в Rust-крейтах нет и не предвидится — документальная заглушка для полноты порта `loader/wine/`.
- Если когда-нибудь понадобится реальное выравнивание структур Wine — это делается `#[repr(C, packed(4))]` на самих структурах (см. соседние батчи wine-заголовков), а не этим файлом.
