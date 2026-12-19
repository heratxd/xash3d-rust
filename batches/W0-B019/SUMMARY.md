# W0-B019 — порт `xash3d/pm_shared/pm_debug.h` на Rust

Standalone crate `w0_b019` (edition 2021, ноль зависимостей, без `unsafe`),
порт одного файла `xash3d/pm_shared/pm_debug.h` (23 строки).

## Что в оригинале

Только объявления четырёх функций отладочного рисования, тел в этом дереве
нет (upstream `pm_debug.c` рисует через колбэки движка — их здесь нет):

- `void PM_ViewEntity(void);`
- `void PM_DrawBBox(vec3_t mins, vec3_t maxs, vec3_t origin, int pcolor, float life);`
- `void PM_ParticleLine(vec3_t start, vec3_t end, int pcolor, float life, float vert);`
- `void PM_ShowClipBox(void);`

Констант и макросов в файле нет.

## API (`src/lib.rs`)

- Типы (C-имена, как в `common/mathlib.h`): `vec_t = f32`, `vec3_t = [vec_t; 3]`.
  Параметр `vec3_t` в C затухает в `vec_t*`; в Rust — `[f32; 3]` по значению.
- Трейт [`PmDebug`](src/lib.rs) с методами `pm_view_entity`, `pm_draw_bbox`,
  `pm_particle_line`, `pm_show_clip_box` — сигнатуры 1-в-1 с C
  (`int` → `i32`, `float` → `f32`), реализация — на интеграторе.
- Свободные обёртки с точными C-именами: `PM_ViewEntity(&mut D)`,
  `PM_DrawBBox(&mut D, mins, maxs, origin, pcolor, life)`,
  `PM_ParticleLine(&mut D, start, end, pcolor, life, vert)`,
  `PM_ShowClipBox(&mut D)` — делегируют в трейт без изменений аргументов.
  Работают и с `dyn PmDebug`.

Поведение не выдумывается: библиотека тел функций не содержит, только
объявления трейтом/обёртками.

## Тесты

`cargo test`: 6 тестов в `src/lib.rs`, все зелёные. Записывающий мок
реализует `PmDebug` и проверяет проброс аргументов дословно (включая
отрицательные/дробные числа и порядок вызовов), работу через
`dyn PmDebug` и размер `vec3_t`.

## NEEDS

- NEEDS: реализация тел — интегратор должен реализовать `PmDebug` через
  колбэки движка (upstream `pm_debug.c` в этом дереве отсутствует;
  нужны `pmove->pfnPM_Particle` и аналоги).
- Dedup: `vec_t`/`vec3_t` пересекаются с типами скелета (см. W0-B007) —
  при интеграции оставить один вариант в общем модуле типов.
## DEDUP wave1C

Добавлен `xtypes = { path = "../../xash3d-rs/xtypes" }` в `[dependencies]` (`Cargo.toml`).

### Replaced (1) — заменён одним `pub use xtypes::{vec_t};`

- `vec_t` — `f32`, идентичен канону; локальный `pub type vec_t = f32;` удалён.

### Kept (1) + reason

- `vec3_t = [vec_t; 3]` — KEPT: canon `vec3_t = Vec3{x,y,z}` (struct) против локального `[f32; 3]`; сигнатуры трейта и тесты используют array-literals (`[-1.5, -2.0, 0.25]`, `[0.0; 3]`) и `assert_eq!` с массивами (`v[0] + v[1] + v[2]`) — struct канона с такими вызовами несовместим. Локальный алиас теперь раскрывается через canon `vec_t`.

### Counts (verbatim)

- Replaced: 1 (`vec_t`)
- Kept: 1 (`vec3_t`)
- Tests: `cargo test` (с `CARGO_TARGET_DIR=/tmp/opencode/dedup-W0-B019`) — `6 passed; 0 failed; 0 ignored` (unit), `0 passed; 0 failed` (doc-tests). Совпадает с исходными 6/0.
- Очищено: локальные `target/` и `Cargo.lock` удалены.
