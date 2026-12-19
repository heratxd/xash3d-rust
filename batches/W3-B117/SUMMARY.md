# W3-B117 — pshpack8.h

## API / что это

Оригинал: `xash3d/loader/wine/pshpack8.h` (12 строк) — заголовок push-выравнивания (pack 8) из Wine/MPlayer, пара к `poppack.h` (W3-B113).

Логика оригинала (целиком, без добавок):
- Если `MPLAYER_PSHPACK_H` не определён: `#define MPLAYER_PSHPACK_H 8` (стр. 2), затем:
  - `#if 0` (стр. 4) отключает закомментированную `//#pragma pack(8)` (стр. 5) — пра́гма никогда не применяется.
  - `#elif !defined(RC_INVOKED)`: `#error "8 as alignment is not supported"` (стр. 7). При определённом `RC_INVOKED` заголовок — тихий no-op.
- Иначе (`MPLAYER_PSHPACK_H` уже определён, вложенный push): `#error "Nested pushing of alignment isn't supported by the compiler"` (стр. 11).

В Rust эквивалента `#pragma pack(push)` нет (`#[repr(C, packed(n))]` задаётся на типе, а не восстанавливается прагмой), поэтому порт — только документационные константы и комментарии, дословно повторяющие строки оригинала:

| Константа | Значение | Строки оригинала |
|---|---|---|
| `GUARD_MACRO` | `"MPLAYER_PSHPACK_H"` | 1–2 |
| `PACK_VALUE` | `8` | 2 (`#define ... 8`), 5 (`//#pragma pack(8)`) |
| `UNSUPPORTED_ALIGNMENT_ERROR` | `"8 as alignment is not supported"` | 7 |
| `NESTED_PUSH_ERROR` | `"Nested pushing of alignment isn't supported by the compiler"` | 11 |

Ветки `#if 0` / `RC_INVOKED` представлены только в doc-комментарии в шапке `src/lib.rs`.

Исполняемой логики, типов и макросов в оригинале нет; в порт ничего не добавлено сверх констант выше и одного теста, сверяющего их со строками оригинала.

## NEEDS

- Ничего. Заголовок чисто препроцессорный; потребителей в Rust-крейтах нет и не предвидится — документальная заглушка для полноты порта `loader/wine/`.
- Если когда-нибудь понадобится реальное выравнивание структур Wine — это делается `#[repr(C, packed(8))]` на самих структурах, а не этим файлом.
