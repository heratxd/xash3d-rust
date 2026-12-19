# W3-B014 — gl_rlight.c (FIX PASS)

Источник: `xash3d/engine/client/gl_rlight.c` (553 строки)
Крейт: `w3_b014`, edition 2021, ZERO deps, `src/lib.rs` (PASS 1 найден на диске, достроены тесты + этот SUMMARY)

## Фикс E0277

- `Vec3: Default not satisfied` для `ExtraSurf` (derive на mins/maxs). Добавлен ручной `impl Default for Vec3` → `Vec3::ZERO` (как ручные Default у прочих dedup-типов файла). Derive у `ExtraSurf` не тронут.
- Попутно (нашлось при написании тестов): в `r_recursive_light_point` убран заглушечный блок, который прибавлял `gamma(r)` к `point_color[0]` до `r_recursive_light_point_sum` — в C такого двойного прибавления нет, сумма теперь дословно как в C: `gamma(channel) * lightstylevalue[style]`.

## API done (реальная логика, без заглушек)

- `r_animate_light` (C:38) — scale по `r_lighting_modulate` (overbright==2 → /1.6, r_vbo&&overbright → /1.5), fullbright/нет lightdata, advance времени при `!paused && frametime<=0.1`, ветки length 0/1/interp с wrap-индексом и lerp'ом.
- `r_mark_lights` (C:115) / `r_push_dlights` (C:164) / `r_count_dlights` (C:192) / `r_count_surface_dlights` (C:213) — рекурсия по арене узлов, PlaneDiff-отсечение по радиусу, BoundsAndSphereIntersect по extras, сброс dlightbits при смене кадра, cull через хоста.
- `r_recursive_light_point` (C:243) — спуск по BSP до пересечения с плоскостью, выборка из лайтмапа (s/t через texinfo.vecs, пропуск SKY/TURB, пустые samples → hit без цвета), сумма по стилям.
- `r_light_trace_filter` (C:321), `r_light_for_point` (C:334 — skycolor без movevars, fullbright без lightdata, extended-trace с матричной трансформацией, ambient-fallback bound, secondpass при чёрном результате, добавление динамических светов с нормализацией 255/max), `r_get_light_spot` (C:497), `r_light_dir` (C:507 — сумма dlights+elights без взвешивания).
- Хелперы mathlib: `bound_f32`, `plane_diff`, `bounds_and_sphere_intersect`, `matrix_create_from_entity`, `matrix_vector_itransform`.
- Тесты (16): Vec3 Default/ops (регрессия E0277), plane/bounds/matrix, animate (early-return, fullbright, length 0/1, overbright/vbo scale, interp+время), счётчики, trace-filter, mark/push lights (frame-сброс, far-side, cull), light_dir, light_for_point (WHITE/sky, ambient-fallback, lightmap-хит, dynamic-add), recursive lightpoint сэмплинг.

## NEEDS (вне файла / для дедупликации)

- Движковые сервисы за трейтом `LightHost`: cvar'ы (`r_lighting_modulate`, `gl_overbright`, `r_vbo`, `r_fullbright`, `cl_lightstyle_lerping`, `r_lighting_extended`, `r_lighting_ambient`, `r_dynamic`), `TextureToTexGamma` (gamma.c), `R_CullSphere` (GL-фрустум), movevars skycolor, расширенный `CL_PlayerTraceExt`+`CL_GetEntityByIndex`.
- Канон-типы при дедупликации: `vec3_t`, `color24`, `dlight_t`, `lightstyle_t`, `mplane_t`, `mtexinfo_t`, `msurface_t`, `mextrasurf_t`, `mnode_t`, `model_t` (+hulls[0]), `physent_t`, константы `MAX_DLIGHTS/MAX_ELIGHTS/MAX_LIGHTSTYLES/MAXLIGHTMAPS/SURF_DRAWSKY/SURF_DRAWTURB/SOLID_BSP`, `LM_SAMPLE_SIZE` (здесь параметр `lm_sample_size`).
- GL-вызовов в самом gl_rlight.c нет.

## DEDUP wave1G

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml` по правилу волны; в коде не используется, см. ниже).

- **Заменено (0)**: тождественных канону локальных определений нет; код не менялся.
- **Оставлено локально (2)**:
  - `Vec3` — struct `{x,y,z: f32}` без `#[repr(C)]`, derive без `Default` (ручной `Default` → `ZERO`), плюс extra-impls, которых нет у канона: inherent `dot`/`length`/`is_null`/`normalized`/`lerp` и trait `Add`/`Sub`/`Mul<f32>` (на чужой тип downstream их не повесить — orphan rule; арифметика `+`/`-`/`*f32` используется по всему файлу и в `lerp`/`normalized`), `Index` с иной семантикой (`_ => &z`, т.е. любой `i>=2` — `z`, без panic; `IndexMut` нет) против канонического panic при `i>=3`. Канонические `ZERO`/`new` локально идентичны, но тип целиком не дедуплируется из-за extra-impls.
  - `Color24` — именованная struct `{r,g,b: u8}` с `WHITE`/`BLACK`/`new` (поля `.r/.g/.b` — в выборке лайтмапа) против плоского канонического `color24 = [u8; 3]`; имя также отличается регистром (`Color24` ≠ `color24`).
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup1G-W3-B014 cargo test`): `test result: ok. 16 passed; 0 failed; 0 ignored`, doc-tests `0 passed` — как в baseline.
- Артефакты: локального `target/` нет (цель в `/tmp`).

## DEDUP Vec3

Переопределяет решение wave1G о Vec3: канонический `xtypes::Vec3` теперь покрывает все локальные extra-impls.

- **Зависимость**: `xtypes = { path = "../../xash3d-rs/xtypes" }` уже стояла в `Cargo.toml` (wave1G), не менялась; в `Cargo.lock` есть `xtypes`.
- **Удалено локальное**: `struct Vec3 {x,y,z}` (без `#[repr(C)]`, derive без `Default` + ручной `Default`→`ZERO`), inherent `ZERO`/`new`/`dot`/`length`/`is_null`/`normalized`/`lerp(frac, end)`, `Index`-wrap (`_ => &z`, без `IndexMut`), `Add`/`Sub`/`Mul<f32>` → заменено на `pub use xtypes::{Vec3, vec3_t};`.
- **Канон даёт взамен**: `new`/`ZERO`/`from_array`/`to_array`/`From<[f32;3]>`/`Index`/`IndexMut` + `dot`/`length`/`length_xy`/`is_null`/`is_null2`/`normalized`/`normalize_in_place`/`lerp(end, frac)`/`ma`/`negated`/`to_point` + `Add`/`Sub`/`Mul<f32>`/`Div<f32>`/`Neg`/`AddAssign`/`SubAssign`/`MulAssign` (+ derived `Default`).
- **`lerp` arg order**: локальный был `lerp(frac, end)`, канонический — `lerp(end, frac)`. Переписаны 2 вызова: прод (`r_recursive_light_point`: `start.lerp(frac, end)` → `start.lerp(end, frac)`) и тест `vec3_ops` (`a.lerp(0.5, b)` → `a.lerp(b, 0.5)`), результат тот же (значение — `new(2.5, 3.5, 4.5)`).
- **`Index` out-of-range**: прежний локальный возвращал `&z` на любом `i>=2`, канон паникует. Прод-code wrap не использует — только ограждённые `0..=2`: `plane_diff` (`typ < 3`) и `matrix_create_from_entity` (`angles[PITCH/YAW/ROLL]` = 0/1/2). Единственный потребитель wrap — тест `a[99] == 3.0`: сохранён локальный helper `vec3_at_or_z(v, i) -> f32` (`i>=2 => z`, задокументирован) и тест переведён на него.
- **Осталось локально (kept-local, 2)**:
  - `Color24 {r,g,b: u8}` + `WHITE`/`BLACK`/`new` — канонический `color24 = [u8; 3]` несовместим с полями `.r/.g/.b` (выборка лайтмапа, `dl.color.r` и т.п.), не дедуплицирован.
  - `vec3_at_or_z` (1 helper-fn) — legacy Index-wrap только для теста выше.
- **Тесты**: `CARGO_TARGET_DIR=/tmp/opencode/dedup-W3-B014 cargo test` → `16 passed; 0 failed; 0 ignored`, doc-tests `0 passed`. Варнинги только из `xtypes` (26 naming), от `w3_b014` — нет.
- **Артефакты**: локального `target/` в батче нет (цель в `/tmp/opencode/dedup-W3-B014`, после прогона не в репозитории).
