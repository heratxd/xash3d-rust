# W3-B016 — `xash3d/engine/client/gl_rmath.c` (326 строк)

Порт renderer mathlib в standalone crate `w3_b016` (edition 2021, ZERO deps, `#![forbid(unsafe_code)]`). Только `batches/W3-B016/`. Вся математика — реальная, `f32` exact (порядок операций и сложений сохранён 1-в-1).

## API done (16/16 функций C — реальная логика)

| C | Rust | Что делает |
|---|---|---|
| `V_CalcFov` | `v_calc_fov(&mut f32, width, height) -> f32` (+ `v_calc_fov_logged(..., demo_playback, logs)`) | вертикальный FOV из горизонтального: `x = width / tan(DEG2RAD(fov_x)*0.5)`, `2*RAD2DEG(atan(height/x))`; плохой FOV вне `[1,170]` → сброс в `90.0` |
| `V_AdjustFov` | `v_adjust_fov(&mut fov_x, &mut fov_y, width, height, lock_x)` (+ `v_adjust_fov_logged`) | 4:3/5:4 — ранний выход; `lock_x` — только `fov_y` по формуле C 1-в-1; иначе `y=V_CalcFov(fov_x,640,480)`, `fov_x=V_CalcFov(y,height,width)`, `fov_x` не уменьшается ниже исходного (иначе `fov_y=y`) |
| `Matrix4x4_Concat` | `matrix4x4_concat(&mut out, &in1, &in2)` | произведение матриц, все 16 элементов развёрнуты как в C (тот же порядок 4 слагаемых) |
| `Matrix4x4_CreateProjection` | `matrix4x4_create_projection(&mut out, x_max, x_min, y_max, y_min, z_near, z_far)` | перспективная проекция (quake orientation), все 16 элементов |
| `Matrix4x4_CreateOrtho` | `matrix4x4_create_ortho(&mut out, x_left, x_right, y_bottom, y_top, z_near, z_far)` | ортографическая проекция, все 16 элементов |
| `Matrix4x4_CreateModelview` | `matrix4x4_create_modelview(&mut out)` | modelview-переориентация quake→GL |
| `Matrix4x4_ToArrayFloatGL` | `matrix4x4_to_array_float_gl(&in, &mut [f32;16])` | column-major GL-массив |
| `Matrix4x4_FromArrayFloatGL` | `matrix4x4_from_array_float_gl(&mut out, &[f32;16])` | обратная GL-конверсия |
| `Matrix4x4_CreateTranslate` | `matrix4x4_create_translate(&mut out, x, y, z)` | трансляция |
| `Matrix4x4_CreateRotate` | `matrix4x4_create_rotate(&mut out, angle, x, y, z)` | поворот вокруг оси; ось нормируется (`len!=0` → `1/sqrt(len)`, нулевая ось — quirk оригинала сохранён), `angle *= -M_PI/180`, `SinCos` |
| `Matrix4x4_CreateScale` | `matrix4x4_create_scale(&mut out, x)` | равномерный масштаб |
| `Matrix4x4_CreateScale3` | `matrix4x4_create_scale3(&mut out, x, y, z)` | масштаб по осям |
| `Matrix4x4_ConcatTranslate` | `matrix4x4_concat_translate(&mut out, x, y, z)` | `out = out * Translate` (через `matrix4x4_copy`) |
| `Matrix4x4_ConcatRotate` | `matrix4x4_concat_rotate(&mut out, angle, x, y, z)` | `out = out * Rotate` |
| `Matrix4x4_ConcatScale` | `matrix4x4_concat_scale(&mut out, x)` | `out = out * Scale` |
| `Matrix4x4_ConcatScale3` | `matrix4x4_concat_scale3(&mut out, x, y, z)` | `out = out * Scale3` |

Хелперы (dedup, реальные): `deg2rad`, `rad2deg` (макросы `DEG2RAD`/`RAD2DEG`), `sin_cos` (`SinCos`), `matrix4x4_copy` (макрос `Matrix4x4_Copy`).

## Типы (dedup, локально в crate)

- `Vec3 { x, y, z: f32 }` (`#[repr(C)]`, `Index`/`IndexMut` как `vec3_t`) + алиас `vec3_t = Vec3` — **dedup-to-skeleton**: в `gl_rmath.c` векторы не используются, тип заведён как общий локальный вектор каркаса; при интеграции заменить на общий `Vec3` скелета.
- `Matrix4x4 = [[f32;4];4]`, алиасы `matrix4x4` / `cmatrix4x4` (имена из C) — dedup `matrix4x4`/`cmatrix4x4` из `mathlib.h`.
- Константы: `M_PI`, `M_PI2` (dedup `mathlib.h`), `MATRIX4X4_IDENTITY` (dedup `matrix4x4_identity`).

## Stub

- Нет. `todo!()`/заглушек нет: все 16 функций и хелперы реализованы реально.
- `MsgDev(D_ERROR, "V_CalcFov: bad fov %g!")` + `cls.demoplayback` → параметр `demo_playback` и sink `logs: &mut Vec<String>` в `*_logged`-вариантах; базовые `v_calc_fov`/`v_adjust_fov` молча клампят плохой FOV в `90.0` как C без лога. Формат строки — Rust `{}` вместо `%g`.

## NEEDS (интегратору)

1. Подключить лог: вместо `*_logged`/`logs` — вывод движкового `MsgDev` в местах вызовов; прокинуть `cls.demoplayback` в `demo_playback`.
2. Dedup-сведение с скелетом: `Vec3`/`vec3_t`, `Matrix4x4`/`matrix4x4`/`cmatrix4x4`, `M_PI`/`M_PI2`/`MATRIX4X4_IDENTITY`, `deg2rad`/`rad2deg`/`sin_cos`/`matrix4x4_copy` — заменить на общие типы/хелперы `mathlib`.
3. Точность: в C ветка `lock_x` в `V_AdjustFov` и тригонометрия в `V_CalcFov` частично считаются в `double` (промоушен от литералов `360.0`/функций `tan`/`atan`); здесь везде чистый `f32` по задаче «f32 exact» — расхождение с C ≤ ~1 ulp в этих местах. Если нужен бит-в-бит с C — пересчитать `lock_x` и trig-вызовы через `f64` с кастом к `f32`.
4. Гард `#ifndef XASH_DEDICATED` в Rust не нужен (crate клиентский); при помещении в общий скелет — гейтить фичей.
5. Алиасинг: `matrix4x4_concat` в Rust не допускает `out` == `in1`/`in2` (borrow rules, результат считается в локальный буфер); в C такой вызов портил данные построчной записью — в коде вызывающих мест это не полагалось на алиасинг.

## Проверка

`tests/port.rs` — 26 тестов: Vec3/alias, deg/rad-константы, `V_CalcFov` (квадрат=90, уже окно, кламп плохих значений, границы 1/170, лог только при `!demo`), `V_AdjustFov` (4:3/5:4 early-return в т.ч. с `lock_x`, формула `lock_x`, unlock-инварианты, кламп плохого входа), матрицы (identity-concat, суммирование трансляций, projection/ortho/modelview entries, GL roundtrip+порядок, translate/scale/scale3, rotate 0°/90°/ненормированная ось/нулевая ось, concat* на identity, Scale∘Translate, copy).

## DEDUP wave1G

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml`).

- **Заменено (2)**: `Vec3`, `vec3_t` — тождественны канону (`Vec3{x,y,z: f32}` `#[repr(C)]`, `vec3_t = Vec3`); локальные struct/алиас и impl'ы (`new`, `from_array`, `to_array`, `Index`, `IndexMut`) удалены → `pub use xtypes::{Vec3, vec3_t};` Используются canon `Vec3::{new, ZERO, from_array, to_array}`, `From<[f32; 3]>`/`From<Vec3> for [f32; 3]`, `Index`/`IndexMut`. Нюансы: локальные `from_array`/`to_array` были `const fn`, у канона — обычные `fn` (все вызовы в крейте/тестах не в const-контексте); текст panic канонического `Index` без индекса (`Vec3 index out of range` вместо `...: {i}`), поведение при `0..3`/вне — прежнее. Импорт `core::ops::{Index, IndexMut}` удалён за ненадобностью.
- **Оставлено локально (3)**: `Matrix4x4` — вложенный `[[f32; 4]; 4]` против плоского канонического `matrix4x4 = [f32; 16]` (вся матричная арифметика индексирует `[r][c]`); `matrix4x4` и `cmatrix4x4` — алиасы этого nested-типа под C-именами (канон даёт только плоский `matrix4x4`).
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup1G-W3-B016 cargo test`): `test result: ok. 26 passed; 0 failed; 0 ignored`, doc-tests `0 passed` — как в baseline.
- Артефакты: локального `target/` нет (цель в `/tmp`).
