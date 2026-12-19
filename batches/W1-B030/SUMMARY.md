# W1-B030 — порт `xash3d/common/studio_event.h`

Источник: `studio_event.h` (27 строк). Тouched only: `batches/W1-B030/`.
Крейт `w1_b030`, edition 2021, zero deps, `src/lib.rs` + `tests/port.rs`.

## API

| C | Rust |
|---|---|
| `typedef struct mstudioevent_s { int frame; int event; int type; char options[64]; } mstudioevent_t;` | `#[repr(C)] pub struct mstudioevent_t { frame: i32, event: i32, r#type: i32, options: [i8; 64] }` |

- `int` → `i32`, `char[64]` → `[i8; 64]` (C `char` знаковый на целевой
  платформе, элемент 1 байт; layout от выбора i8/u8 не меняется).
- Поле `type` — ключевое слово Rust, пишется как `r#type`.
- Производные: `Debug, Clone, Copy, PartialEq, Eq`; `Default` реализован
  вручную (std даёт `Default` только для массивов до 32 элементов) —
  все поля нулевые, как C zero-init.
- Layout: size 76, align 4; offsets — `frame` 0, `event` 4, `type` 8,
  `options` 12 (без паддинга).
- Констант и функций в заголовке нет; include guard (`STUDIO_EVENT_H`)
  не портирован. Внешних/зависимых типов нет — dedup не требуется.

## Тесты (6, все зелёные)

`tests/port.rs`: size/align (76/4), offsets всех полей, длина `options`
(64), `Default` = все нули, `Copy`/мутация полей, отрицательные значения.

## NEEDS

none
