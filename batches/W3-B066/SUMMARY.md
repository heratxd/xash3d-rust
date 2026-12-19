# W3-B066 — libmpg/sample.h (48 строк)

Header-only порт: sample-output округление `float`/`REAL` → `short`/`int16_t`.
Живая конфигурация сборки задана в `mpg123.h:44-45`: `ACCURATE_ROUNDING`
определён, `IEEE_FLOAT` закомментирован. Канонические функции ниже — ровно
эта REAL-ветка; неактивные ветки хедера тоже портированы под явными именами,
чтобы не менять семантику REAL.

## API (src/lib.rs, 5 функций, все `f32 -> i16`, `#[inline]`)

REAL-конфигурация (канонические):

- `real_to_short_accurate(x)` — `(short)((x) > 0.0 ? (x) + 0.5 : (x) - 0.5)`.
  Сложение `±0.5` делается в `f64`: в C литералы `0.0`/`0.5` — `double`,
  `float`-аргумент промоутится в `double` до сложения и truncating cast.
  `±0.5` округляется от нуля (`0.5 -> 1`, `-0.5 -> -1`).
- `real_to_short(x)` — при `ACCURATE_ROUNDING` это ровно
  `real_to_short_accurate(x)` (потребитель: `synth.c` `WRITE_SHORT_SAMPLE`,
  с пред-клиппингом в `[-32768, 32767]`).

Неактивные ветки (для полноты хедера, REAL-семантику не меняют):

- `ftoi16(x)` — IEEE_FLOAT-only `static _inline int16_t ftoi16(float)`:
  union-хак `x + 12582912.0f` (`2^23 + 2^22`) заменён на `f32::to_bits() as i32 as i16`
  (без `unsafe`). Комментарий хедера соблюдён: `±0.5 -> 0` (round-half-to-even
  на магической величине), `12345.67 -> 12346` (санити-чек из `mpg123.c`).
- `real_to_short_accurate_ieee(x)` — `REAL_TO_SHORT_ACCURATE` при `IEEE_FLOAT`, т.е. `ftoi16(x)`.
- `real_to_short_trunc(x)` — ветка без `ACCURATE_ROUNDING`: `(short)(x)`, truncation toward zero.

Расхождение C/Rust только вне диапазона: C-cast в `short` там UB, Rust `as`
насыщает; вызывающий `synth.c` клиппит до вызова, путь недостижим.

## NEEDS

- Нет: ZERO deps, внешних типов нет (только примитивы `f32`/`i16`), dedup-стабы не нужны.
- Потребителям (synth) понадобятся `real_to_short` / `real_to_short_accurate` как есть.
- Тесты: 7 инлайн-`#[test]` (accurate/±0.5/ftoi16/trunc); центральный `cargo test` — за оркестратором (PASS 1: файлы только).
