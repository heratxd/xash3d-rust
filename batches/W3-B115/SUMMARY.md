# W3-B115 — pshpack2.h

## API / что это

Оригинал: `xash3d/loader/wine/pshpack2.h` (12 строк) — packing pragma
заголовок Wine/MPlayer: push выравнивания 2 (`#pragma pack(2)`) для
последующих структур, парный к `poppack.h` (W3-B113).

Логика оригинала (целиком, без добавок):

- Include guard `MPLAYER_PSHPACK_H` со значением `2` (стр. 1–2).
- `__GNUC__` / `__SUNPRO_C` / `__SUNPRO_CC` — ветка OK, но прагма
  закомментирована: `//#pragma pack(2)` (стр. 4–5), т.е. реального push
  этот файл не делает.
- Иначе, не `RC_INVOKED` — `#error "2 as alignment isn't supported by the
  compiler"` (стр. 6–7).
- Повторное включение при уже определённом `MPLAYER_PSHPACK_H` —
  `#else` + `#error "Nested pushing of alignment isn't supported by the
  compiler"` (стр. 10–11): nested push не поддерживается.

В Rust эквивалента `#pragma pack(push)` нет (нет стека push-ов;
`#[repr(C, packed(2))]` задаётся на самом типе). Поэтому порт — только
документационные константы и header-комментарий с дословным оригиналом:

| Константа | Значение | Строки оригинала |
|---|---|---|
| `PACK_VALUE` | `2` (`usize`) | 5 (`#pragma pack(2)`) + 2 (значение guard) |
| `GUARD_MACRO` | `"MPLAYER_PSHPACK_H"` | 1–2, 10 |
| `GUARD_VALUE` | `2` (`usize`) | 2 |
| `SUPPORTED_COMPILER_MACROS` | `["__GNUC__", "__SUNPRO_C", "__SUNPRO_CC"]` | 4 |
| `PRAGMA_TEXT` | `"#pragma pack(2)"` | 5 |
| `PRAGMA_IS_COMMENTED_OUT` | `true` | 5 (`//` перед прагмой) |
| `RC_INVOKED_MACRO` | `"RC_INVOKED"` | 6 |
| `UNSUPPORTED_COMPILER_ERROR` | `"2 as alignment isn't supported by the compiler"` | 7 |
| `NESTED_PUSH_ERROR` | `"Nested pushing of alignment isn't supported by the compiler"` | 11 |

Типов, функций и макросов в оригинале нет — в порт ничего сверх
констант выше и одного теста, сверяющего их со строками оригинала, не
добавлено. ZERO deps, edition 2021, пакет `w3_b115`.

## NEEDS

- Ничего. Заголовок чисто препроцессорный; потребителей в Rust-крейтах
  нет — документальная заглушка для полноты порта `loader/wine/`.
- Если когда-нибудь понадобится реальное выравнивание структур Wine —
  это `#[repr(C, packed(2))]` на самих структурах, а не этот файл.
- Тесты (PASS 1): файлы только записаны, `cargo test` не запускался —
  проверка на стороне оркестратора.
