# W0-B006 — `xash3d/common/wrect.h` → Rust (standalone крейт `w0_b006`)

Исходник: `xash3d/common/wrect.h` (29 строк). Крейт: `batches/W0-B006/`,
пакет `w0_b006`, edition 2021, ноль зависимостей.

## API (2 типа, `src/lib.rs`)

- `wrect_t` — `#[repr(C)]`, поля в C-порядке: `left: i32, right: i32, top: i32, bottom: i32`
  (C: `int left, right, top, bottom;`).
- `rectf_t` — `#[repr(C)]`, поля в C-порядке: `x: f32, y: f32, w: f32, h: f32`
  (C: `float x, y, w, h;`).

Оба: `Debug, Default, Clone, Copy, PartialEq` (+ `Eq` у `wrect_t`; у `rectf_t` без `Eq` — `f32`).
Функций, констант и макросов в заголовке нет; include guard `WRECT_H` не перенесён.
Поведение не выдумывалось — только точные структуры.

## Тесты

`cargo test`: **5 passed, 0 failed** (+ 0 doc-tests). Проверены: значения и порядок полей
(включая `offset_of!` 0/4/8/12), `Default` = нули, размер/выравнивание C-layout
(16 байт / align 4 у обоих), Copy-семантика.

## NEEDS

Нет (none). Интегратору при желании — дедуп с уже существующими определениями
этих типов в основном крейте, если таковые появятся (в исходном заголовке зависимостей нет).
