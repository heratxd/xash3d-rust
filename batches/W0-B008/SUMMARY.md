# W0-B008 — `xash3d/engine/anorms.h` → Rust (standalone crate `w0_b008`)

## Файлы
- `Cargo.toml` — package `w0_b008`, edition 2021, zero dependencies.
- `src/lib.rs` — таблица + `#[cfg(test)]` тесты.
- `SUMMARY.md` — этот файл.

## Что в C
Сам заголовок — голый фрагмент списка инициализации (162 строки `{x, y, z}`,
строки 16–177), без собственного объявления. Подключается в
`xash3d/engine/client/gl_rpart.c:40-43` как
`static const float cl_avertexnormals[NUMVERTEXNORMALS][3]`, где
`NUMVERTEXNORMALS == 162` (`gl_local.h:42`). Строки — предвычисленные
единичные направления (скорости частиц / усреднённые нормали вершин).

## API / данные (3 const, 0 функций)
- `pub const NUMVERTEXNORMALS: usize = 162`
- `pub const CL_AVERTEXNORMALS: [[f32; 3]; NUMVERTEXNORMALS]` — основная таблица:
  162 вектора × 3 `f32` = 486 floats, 1944 байта. Десятичные литералы
  перенесены дословно из C (проверено скриптом: все 162 строки совпали
  по тексту с C). Повторяющиеся строки из C-таблицы сохранены как есть,
  без дедупликации.
- `pub const ANORMS: [[f32; 3]; NUMVERTEXNORMALS]` — алиас той же таблицы
  под именем заголовка.

## Тесты
`cargo test`: **3 passed, 0 failed** (0 doc-tests).
- `table_length_matches_c` — `NUMVERTEXNORMALS == 162`, `.len() == 162`, размер 1944 байта.
- `spot_checks` — 9 строк по индексам: 0 (`-0.525731, 0, 0.850651`), 5 (`+Z`),
  6, 32 (`+Y`), 52 (`+X`), 84 (`-Z`), 104 (`-Y`), 143 (`-X`), 161 (последняя).
- `rows_are_unit_length` — все строки единичные с точностью 1e-5
  (C-литералы округлены до 6 знаков).

## NEEDS (интегратору)
- Логических NEEDS нет. Единственное: `NUMVERTEXNORMALS` в главном крейте
  может уже существовать от порта `gl_local.h` — тогда дедуплицировать
  (здесь он локальный, standalone); `ANORMS`-алиас при интеграции можно убрать.
