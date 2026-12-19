# W1-B006 — con_nprint.h

Порт `xash3d/common/con_nprint.h` (25 строк) в standalone Rust crate `w1_b006` (edition 2021, zero deps).

## API

- `con_nprint_t` (`#[repr(C)]`, `Debug`/`Default`/`Clone`/`Copy`/`PartialEq`):
  - `index: i32` — Row #
  - `time_to_live: f32` — секунд до исчезновения
  - `color: [f32; 3]` — RGB (0.0 -> 1.0)

Функций, констант и макросов в исходном заголовке нет (только include guard `CON_NPRINT_H`, не портирован). Layout как в C: size 20, align 4, offsets 0/4/8 — проверено тестами.

## NEEDS

none — внешних типов/зависимостей нет, локальных dedup-типов не требуется.

## Проверка

`cargo test` — 4 теста в `tests/port.rs`, все зелёные.
