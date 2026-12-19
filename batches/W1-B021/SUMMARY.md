# W1-B021 — particledef.h

Источник: `xash3d/common/particledef.h` (54 строки) → крейт `w1_b021`,
edition 2021, zero deps, `src/lib.rs` + `tests/api.rs`.

## API

Типы (все `#[repr(C)]`, pub-поля, `Default`, порядок как в C):

- `ptype_t` — enum из 12 вариантов, значения 0..=11 в исходном порядке:
  `pt_static=0` (default), `pt_grav`, `pt_slowgrav`, `pt_fire`,
  `pt_explode`, `pt_explode2`, `pt_blob`, `pt_blob2`, `pt_vox_slowgrav`,
  `pt_vox_grav`, `pt_clientcustom=10`, `pt_tracer=11`. Размер 4 байта (как C enum).
- `particle_s` — поля в исходном порядке:
  `org: vec3_t`, `color: i16`, `packedColor: i16`,
  `next: *mut particle_s`, `vel: vec3_t`, `ramp: f32`, `die: f32`,
  `r#type: ptype_t` (C `type` — ключевое слово в Rust),
  `deathfunc: Option<unsafe extern "C" fn(*mut particle_s)>`,
  `callback: Option<unsafe extern "C" fn(*mut particle_s, f32)>`,
  `context: u8`.
  Callback-поля в C nullable → `Option<..>` (тот же размер указателя).
  `short`→`i16`, `float`→`f32`, `unsigned char`→`u8`.
  PartialEq не выведен (fn-pointer поля), остальное — `Debug/Clone/Copy/Default`.
- `particle_t` — алиас `particle_s`.

Лейаут (сверен компиляцией настоящего заголовка `cc -std=gnu17`):
x86_64 — `particle_s` 72 байта, офсеты org=0, color=12, packedColor=14,
next=16, vel=24, ramp=36, die=40, type=44, deathfunc=48, callback=56,
context=64; 32-bit — 56 байт, vel=20, ramp=32, die=36, type=40,
deathfunc=44, callback=48, context=52. Тесты assert'ят оба варианта
(гейт по `target_pointer_width`).

## Inlined dep types (integrator: dedup)

- Vec3: локальный `pub struct Vec3 { x, y, z: f32 }` + `pub type vec3_t = Vec3`
  (в C `vec3_t` — `float[3]`; в этом заголовке тип не определён, приходит
  извне) — integrator заменит на скелетный Vec3.
- `particle_t`: алиас из `common/render_api.h`
  (`typedef struct particle_s particle_t;`) — в самом `particledef.h`
  такого typedef нет, добавлен для совместимости с остальным кодом.

## Verification

`cargo test` — зелёно: 9 passed, 0 failed (7 unit в `src/lib.rs` +
2 external в `tests/api.rs`): размеры/офсеты 64/32-bit, значения
enum 0..=11, default-smoke (нули, null-next, `None`-колбэки,
`pt_static`), roundtrip полей + связный список через `next` +
реальный вызов обоих колбэков.

## NEEDS

- Блокирующих нет. Integrator: дедупнуть локальные `Vec3`/`vec3_t` в
  скелетный Vec3; алиас `particle_t` сверить с батчем `render_api.h`;
  opaque-заглушку `particle_s` в W1-B002 (beamdef.h, только за
  указателем) заменить настоящим `particle_s` отсюда.

## DEDUP wave1D

Добавлен `xtypes = { path = "../../xash3d-rs/xtypes" }` в `[dependencies]` (`Cargo.toml`).

### Replaced (2) — заменены одним `pub use xtypes::{Vec3, vec3_t};`

- `Vec3` — локальная struct-определение (`{x,y,z}`, `new`) удалена; используются canon `Vec3::{new, ZERO, from_array, to_array}` и `From<[f32;3]>`/`From<Vec3> for [f32;3]`, `Index`/`IndexMut`. Локальных inherent-impl сверх канона не было.
- `vec3_t` — canon `pub type vec3_t = Vec3`.

### Kept (0)

- Нет: `vec3_t` здесь — struct-алиас (`= Vec3`), не array-indexed `[f32; 3]`; расхождений с каноном нет.

Примечание: `particle_t = particle_s` оставлен локально — в каноне `xtypes` такого типа нет (не кандидат на дедуп).

### Counts (verbatim)

- Replaced: 2 (`Vec3`, `vec3_t`)
- Kept: 0 (`Vec3`, `vec3_t` — все заменены) + `particle_t` (нет в каноне)
- Tests: `cargo test` (с `CARGO_TARGET_DIR=/tmp/opencode/dedup-W1-B021`) — `7 passed; 0 failed; 0 ignored` (unit), `2 passed; 0 failed; 0 ignored` (integration), `0 passed; 0 failed; 0 ignored` (doc-tests).
- Очищено: локальных `target/` нет (сборка в `/tmp/opencode/dedup-W1-B021`); `Cargo.lock` обновлён `cargo test` под `xtypes`.
