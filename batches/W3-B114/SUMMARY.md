# W3-B114 — pshpack1.h

## API / что это

Оригинал: `xash3d/loader/wine/pshpack1.h` (12 строк) — заголовок Wine/MPlayer, «push»-часть пары с `poppack.h` (см. W3-B113): задаёт выравнивание 1 для последующих определений.

Логика оригинала (целиком, без добавок):
- Guard: `#ifndef MPLAYER_PSHPACK_H` / `#define MPLAYER_PSHPACK_H 1` (стр. 1–2).
- `__GNUC__` или `__SUNPRO_C` или `__SUNPRO_CC`: `//#pragma pack(1)` (стр. 4–5) — **прагма в оригинале закомментирована**, то есть фактического действия на этой ветке нет.
- Иначе, не `RC_INVOKED`: `#error "1 as alignment isn't supported by the compiler"` (стр. 6–7). При определённом `RC_INVOKED` ошибки нет.
- Вложенный include (guard уже определён): `#error "Nested pushing of alignment isn't supported by the compiler"` (стр. 10–12).

В Rust эквивалента `#pragma pack(push)` нет (нет глобального состояния упаковки и стека push-ов; упаковка задаётся на типе — `#[repr(C, packed(1))]`). Поэтому порт — только документационные константы и комментарии, дословно повторяющие строки оригинала:

| Константа | Значение | Строки оригинала |
|---|---|---|
| `GUARD_MACRO` | `"MPLAYER_PSHPACK_H"` | 1–2 |
| `PACK_VALUE` | `1` | 2 (значение `#define`) и 5 (аргумент `#pragma pack(1)`) |
| `UNSUPPORTED_COMPILER_ERROR` | `"1 as alignment isn't supported by the compiler"` | 7 |
| `NESTED_PUSH_ERROR` | `"Nested pushing of alignment isn't supported by the compiler"` | 11 |

Совпадение значения `#define` и аргумента прагмы (оба `1`) отражено в одном `PACK_VALUE` с пояснением в doc-комментарии — отдельных констант под каждую строку не заводилось.

Исполняемой логики, типов и макросов в оригинале нет; в порт ничего не добавлено сверх констант выше и одного теста, сверяющего их со строками оригинала.

## NEEDS

- Ничего. Заголовок чисто препроцессорный; потребителей в Rust-крейтах нет и не предвидится — документальная заглушка для полноты порта `loader/wine/` (парный к W3-B113 `poppack.h`).
- Если когда-нибудь понадобится реальное выравнивание структур Wine — это делается `#[repr(C, packed(1))]` на самих структурах, а не этим файлом.
