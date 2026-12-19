# W3-B113 — poppack.h

## API / что это

Оригинал: `xash3d/loader/wine/poppack.h` (15 строк) — парный заголовок к `pshpack.h` из Wine/MPlayer.

Логика оригинала (целиком, без добавок):
- Если `MPLAYER_PSHPACK_H` не определён — `#error "Popping alignment isn't possible since no alignment has been pushed"` (стр. 13–15).
- Иначе `#undef MPLAYER_PSHPACK_H` (стр. 2) и восстановление выравнивания по веткам (стр. 4–11):
  - `__GNUC__` или `__SUNPRO_C`, не `__APPLE__`: `#pragma pack()` (пустой аргумент = снять последнее push-состояние).
  - `__SUNPRO_CC` или `__APPLE__`: `#warning "Assumes default alignment is 4"` + `#pragma pack(4)`.
  - Иначе, не `RC_INVOKED`: `#error "Restoration of the previous alignment isn't supported by the compiler"`.

В Rust эквивалента `#pragma pack(push/pop)` нет (нет стека push-ов; `#[repr(C, packed(n))]` задаётся на типе, а не восстанавливается прагмой). Поэтому порт — только документационные константы и комментарии, дословно повторяющие строки оригинала:

| Константа | Значение | Строки оригинала |
|---|---|---|
| `PUSHED_GUARD_MACRO` | `"MPLAYER_PSHPACK_H"` | 1–2 |
| `APPLE_SUNPRO_CC_PACK_ALIGNMENT` | `4` | 8 (`#pragma pack(4)`) |
| `APPLE_SUNPRO_CC_WARNING` | `"Assumes default alignment is 4"` | 7 |
| `UNSUPPORTED_COMPILER_ERROR` | `"Restoration of the previous alignment isn't supported by the compiler"` | 10 |
| `NO_PUSH_ERROR` | `"Popping alignment isn't possible since no alignment has been pushed"` | 14 |

Ветка `#pragma pack()` (стр. 5) представлена только в doc-комментарии в шапке `src/lib.rs` — числового значения у неё нет, выдумывать нечего.

Исполняемой логики, типов и макросов в оригинале нет; в порт ничего не добавлено сверх констант выше и одного теста, сверяющего их со строками оригинала.

## NEEDS

- Ничего. Заголовок чисто препроцессорный; потребителей в Rust-крейтах нет и не предвидится — это документальная заглушка для полноты порта `loader/wine/`.
- Если когда-нибудь понадобится реальное выравнивание структур Wine — это делается `#[repr(C, packed)]` на самих структурах (см. соседние батчи wine-заголовков), а не этим файлом.
