# W0-B003 — kbutton.h

Источник: `xash3d/common/kbutton.h` (18 строк). Крейт: `w0_b003`, edition 2021, zero deps.

## API

- `kbutton_s` — `#[repr(C)]`, `Clone/Copy/Debug/Default/PartialEq/Eq`:
  - `down: [i32; 2]` — key nums holding it down (C `int down[2]`, offset 0)
  - `state: i32` — low bit is down state (C `int state`, offset 8)
  - `size_of = 12`, `align_of = 4`; `Default` = нули, как C zero-init
- `kbutton_t = kbutton_s` — алиас C typedef

Функций и макросов в исходнике нет, поведение не invent-илось. Include guard не портирован.

## NEEDS

none — внешних типов/зависимостей не требуется, только примитивы Rust (`i32` = C `int`).

## Проверка

`cargo test` — green: 3 unit-теста (`src/lib.rs`) + 1 integration-тест (`tests/api.rs`) = 4 passed.
