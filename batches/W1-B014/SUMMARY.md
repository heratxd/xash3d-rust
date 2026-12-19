# W1-B014 — event_args.h

Порт `xash3d/common/event_args.h` (47 строк) в standalone Rust crate `w1_b014` (edition 2021, zero deps).

## API

- `FEVENT_ORIGIN: i32 = 1 << 0` — событие invoked with stated origin
- `FEVENT_ANGLES: i32 = 1 << 1` — событие invoked with stated angles
- `event_args_t` (`#[repr(C)]`, `Debug`/`Default`/`Clone`/`Copy`/`PartialEq`), порядок/типы точно как в C:
  - `flags: i32`, `entindex: i32`
  - `origin: [f32; 3]`, `angles: [f32; 3]`, `velocity: [f32; 3]`
  - `ducking: i32`, `fparam1/fparam2: f32`, `iparam1/iparam2: i32`, `bparam1/bparam2: i32`
- `event_args_s` — alias того же типа (имя тега структуры в C).

Layout как в C: size 72, align 4, offsets 0/4/8/20/32/44/48/52/56/60/64/68 — проверено тестами.

`create_event_args_t` в исходном файле отсутствует (функций в заголовке нет) — не выдумывался.

## NEEDS

none — внешних типов нет. `origin/angles/velocity` в C объявлены как `float[3]`, поэтому оставлены `[f32; 3]`, локальный `Vec3` не требуется (layout идентичен, в оригинале отдельной ссылки на него нет). Dedup-типов не требуется.

## Проверка

`cargo test` — 4 теста в `tests/port.rs` (константы, default-zero, layout size/align/offsets, значения/Copy), все зелёные.
