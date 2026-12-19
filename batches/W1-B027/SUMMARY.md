# W1-B027 — `xash3d/common/ref_params.h` → Rust (standalone crate `w1_b027`)

## Файлы
- `Cargo.toml` — package `w1_b027`, edition 2021, zero deps.
- `src/lib.rs` — порт + `#[cfg(test)]` тесты.
- `SUMMARY.md` — этот файл.

## API (11 именованных публичных элементов: 4 типа + 2 алиаса + enum/константы/заглушки — см. ниже)
- **2 основные структуры `#[repr(C)]`** (порядок/имена/типы полей 1-в-1 с C):
  - `ref_params_s` — **35 полей**: `vieworg/viewangles/forward/right/up: vec3_t`,
    `frametime/time: f32`, `intermission/paused/spectator/onground/waterlevel: i32`,
    `simvel/simorg/viewheight: vec3_t`, `idealpitch: f32`,
    `cl_viewangles: vec3_t`, `health: i32`, `crosshairangle: vec3_t`,
    `viewsize: f32`, `punchangle: vec3_t`,
    `maxclients/viewentity/playernum/max_entities/demoplayback/hardware/smoothing: i32`,
    `cmd: *mut usercmd_s`, `movevars: *mut movevars_s`,
    `viewport: [i32; 4]`, `nextView/onlyClientDraw: i32`, `fov_x/fov_y: f32`
    (Xash3D extension). Ручной `Default` (нули + null-указатели).
  - `ref_overview_s` — **9 полей**: `origin: vec3_t`, `rotated: qboolean`,
    `xLeft/xRight/xTop/xBottom/zFar/zNear/flZoom: f32`. Ручной `Default`.
  - Алиасы: `ref_params_t = ref_params_s`, `ref_overview_t = ref_overview_s`
    (C `typedef`).
- **Локальные зависимые типы (integrator: dedup, помечены в коде):**
  - `Vec3 { x, y, z: f32 }` (`#[repr(C)]`, `new()`, `Default`) и алиас `vec3_t = Vec3`
    — C `vec3_t` из `xash3d_types.h` (`float[3]`), на него ссылается заголовок.
  - `qboolean` — `#[repr(C)]` enum `False = 0 / True = 1` (4 байта, как C
    `enum { false, true }` из `xash3d_types.h`; C++-вариант — `int`, размер тот же)
    + константы `FALSE`/`TRUE` + `From<bool>`/`From<qboolean>`.
  - `usercmd_s`, `movevars_s` — opaque-заглушки (`_private: [u8; 0]`): в
    `ref_params.h` только за указателями (неполные типы), полные определения —
    в `common/usercmd.h` и `pm_shared/pm_movevars.h`.

Функций и макросов в исходнике нет; include guard не портируется.

## NEEDS (для интегратора)
- integrator: dedup `Vec3`/`vec3_t` → общий `mathlib::Vec3` основного крейта.
- integrator: dedup `qboolean` (+ `FALSE`/`TRUE`) → общий тип из `xash3d_types`
  основного крейта.
- integrator: заменить opaque `usercmd_s`/`movevars_s` реальными определениями
  (`common/usercmd.h`, `pm_shared/pm_movevars.h`); здесь только за указателями.
- Ничего блокирующего: layout и Default проверены тестами ниже.

## Проверка
- `cargo test`: **5 passed, 0 failed** (0 doc-tests).
  Покрыто: `Vec3`/`qboolean` (значения, `From`, `Default`), `Default`-smoke обеих
  структур (нули, null `cmd`/`movevars`, `viewport == [0; 4]`, `rotated == FALSE`),
  roundtrip всех полей `ref_params_s`/`ref_overview_s` (включая присвоение
  указателей на локальные `usercmd_s`/`movevars_s`), layout 64-bit:
  `size_of::<ref_params_s>() == 248` (offsets `frametime=60`, `simvel=88`,
  `idealpitch=124`, `cmd=200`, `movevars=208`, `viewport=216`, `fov_y=244`),
  `size_of::<ref_overview_s>() == 44` (`rotated=12`, `flZoom=40`),
  `size_of::<Vec3>() == 12`, `size_of::<qboolean>() == 4`.

## DEDUP wave1D

Добавлен `xtypes = { path = "../../xash3d-rs/xtypes" }` в `[dependencies]` (`Cargo.toml`).

### Replaced (5) — заменены одним `pub use xtypes::{Vec3, vec3_t, qboolean, QFALSE as FALSE, QTRUE as TRUE};`

- `Vec3` — локальная struct-определение (`{x,y,z}`, `new`) удалена; используются canon `Vec3::{new, ZERO, from_array, to_array}` и `From<[f32;3]>`/`From<Vec3> for [f32;3]`, `Index`/`IndexMut`. Локальных inherent-impl сверх канона не было.
- `vec3_t` — canon `pub type vec3_t = Vec3`.
- `qboolean` — локальный `#[repr(C)]` enum (`False=0`/`True=1`, derived `Default` через `#[default]`) идентичен канону (тот же 4-байтный `#[repr(C)]` enum, `Default=False` — в каноне ручной `impl Default`, семантика та же; те же `From<bool>`/`From<qboolean> for bool`); локальное определение и его `From`-impl'ы удалены.
- `FALSE` — канонический `QFALSE` под исходным именем (`pub use xtypes::QFALSE as FALSE`).
- `TRUE` — канонический `QTRUE` под исходным именем (`pub use xtypes::QTRUE as TRUE`).

### Kept (0)

- Нет: `vec3_t` здесь — struct-алиас (`= Vec3`), не array-indexed `[f32; 3]`; `qboolean` не `bool`/`i32`-алиас, а тот же enum, что в каноне — расхождений нет.

Примечание: opaque-заглушки `usercmd_s`/`movevars_s` оставлены локально — в каноне `xtypes` таких типов нет (не кандидаты на дедуп).

### Counts (verbatim)

- Replaced: 5 (`Vec3`, `vec3_t`, `qboolean`, `FALSE`, `TRUE`)
- Kept: 0 (`Vec3`, `vec3_t`, `qboolean`, `FALSE`, `TRUE` — все заменены)
- Tests: `cargo test` (с `CARGO_TARGET_DIR=/tmp/opencode/dedup-W1-B027`) — `5 passed; 0 failed; 0 ignored` (unit), `0 passed; 0 failed; 0 ignored` (doc-tests).
- Очищено: локальных `target/` нет (сборка в `/tmp/opencode/dedup-W1-B027`); `Cargo.lock` обновлён `cargo test` под `xtypes`.
