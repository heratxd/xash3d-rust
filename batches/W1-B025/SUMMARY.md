# W1-B025 — `xash3d/common/r_efx.h` → Rust (standalone `w1_b025`)

Порт `r_efx.h` (195 строк) в crate `w1_b025` (edition 2021, zero deps), только типы/константы заголовка, функций в нём нет.

## API (src/lib.rs)

- **24 константы** (`c_int`): `TENTPRIORITY_LOW=0`, `TENTPRIORITY_HIGH=1` +
  22 флага `FTENT_*` (`FTENT_NONE=0x00000000` … `FTENT_SCALE=0x00100000`,
  далее последовательные степени двойки, значения 1:1 как в C).
- **`TEMPENTITY`** (`#[repr(C)]`, alias `tempent_s = TEMPENTITY`) — 16 полей,
  порядок/типы как в C: `flags/die/frameMax/x/y/z/fadeSpeed/bounceFactor/hitSound/
  hitcallback/callback/next/priority/clientIndex/tentOffset/entity`.
  `hitcallback: Option<unsafe extern "C" fn(*mut TEMPENTITY, *mut pmtrace_s)>`,
  `callback: Option<unsafe extern "C" fn(*mut TEMPENTITY, c_float, c_float)>`,
  `next: *mut TEMPENTITY`, `clientIndex: c_short`, `tentOffset: vec3_t`,
  `entity: cl_entity_t`. `Debug`/`Clone`/`Copy`/`Default` (без `PartialEq` —
  сравнение fn-указателей бессмысленно).
- **`efx_api_t`** (`#[repr(C)]`, alias `efx_api_s = efx_api_t`) — **74 function-pointer поля**
  (`R_AllocParticle` … `R_FireCustomDecal`), каждое
  `Option<unsafe extern "C" fn(...)>`; typedef-колбэков в C нет, alias'ы
  для сигнатур не вводились — сигнатуры inline в полях, порядок/типы/const-ness как в C
  (`float*→*mut c_float`, `char*→*mut c_char`, `char flags→c_char`,
  `unsigned char→c_uchar`, `short→c_short`, `int*→*mut c_int`).
  Nested-колбэки-параметры (`R_AllocParticle`, `R_Projectile.hitcallback`,
  `R_UserTracerParticle.deathfunc`, `CL_TentEntAllocCustom.callback`) — тоже `Option<...>`
  (в C могут быть NULL). SAFETY-требования — в doc-комментарии модуля.
- **Vec3 локально**: `pub struct Vec3 { x, y, z: f32 }` (`#[repr(C)]`, `new()`,
  `From<[f32;3]>`/`Into<[f32;3]>`) + `pub type vec3_t = Vec3` (dedup, size 12, align 4).
- Итого публичных items: **40** (24 const, 9 struct, 7 type alias).
  Полей: `TEMPENTITY` — 16, `efx_api_t` — 74.

Layout (64-bit, проверено тестами): `efx_api_t` size 592 (74×8), align 8,
offsets `R_AllocParticle=0`, `R_Projectile=208`, `Draw_DecalIndex=408`,
`R_BeamCirclePoints=448`, `CL_AllocDlight=512`, `R_FireCustomDecal=584`.
`TEMPENTITY` offsets до `entity` как в C (`flags=0`, `hitSound=32`,
`hitcallback=40`, `next=56`, `priority=64`, `clientIndex=68`, `tentOffset=72`,
`entity=84`), size 88/align 8 — но см. placeholder `cl_entity_t` ниже.

## Placeholders (dedup)

- **6 opaque dep-типов** (`#[repr(C)]`, `_private: [u8; 0]`, помечены `integrator: dedup`):
  `particle_s` (+`particle_t`), `beam_s` (+`BEAM`), `dlight_s` (+`dlight_t`),
  `cl_entity_s` (+`cl_entity_t`), `model_s`, `pmtrace_s` — нужны только за указателями,
  полные определения — в `particledef.h`/`beamdef.h`/`dlight.h`/`cl_entity.h`.
- `Vec3`/`vec3_t` — локальный минимальный вариант (dedup с `mathlib.h`/`xash3d_types.h`).
- **`cl_entity_t entity` в `TEMPENTITY` идёт по значению** — из-за zero-size заглушки
  размер `TEMPENTITY` (88) меньше C-оригинала; offsets полей до `entity` включительно
  от этого не страдают, но size должен быть пересчитан при подстановке реального типа.
- Закомментированный в C блок `gTracerColors[]` (reference only) не портирован — в C это комментарий.

## NEEDS (integrator)

- Dedup: свернуть 6 opaque-типов (+`_t`/`BEAM` aliases) и `Vec3`/`vec3_t` с владельческими
  модулями; подставить реальный `cl_entity_t` в `TEMPENTITY` и пересчитать size.
- Подтвердить `Option<...>` для nested-колбэков-параметров (сейчас так, как nullable в C).
- Вызывающие места обязаны следовать SAFETY из модуля: проверка `Some`, валидные
  векторы/строки/указатели на время вызова.

## Проверка

- `cargo test` — **7 passed, 0 failed** (0 unit, 7 integration в `tests/port.rs`, 0 doc):
  значения всех 24 констант, layout 64-bit (`TEMPENTITY`/`efx_api_t` offsets+size/align),
  `Vec3` layout/конверсии, `Default`-smoke (`TEMPENTITY` нули/NULL/`None`,
  `efx_api_t` spot-check `None`), назначение+вызов колбэков (`R_BlobExplosion`,
  `R_AllocParticle` с nested callback, `TEMPENTITY.hitcallback`).

## DEDUP wave1D

Добавлен `xtypes = { path = "../../xash3d-rs/xtypes" }` в `[dependencies]` (`Cargo.toml`).

### Replaced (2) — заменены одним `pub use xtypes::{Vec3, vec3_t};`

- `Vec3` — локальная struct-определение (`{x,y,z}`, `new`, обе `From<[f32;3]>`/`From<Vec3> for [f32;3]`) удалена; используются canon `Vec3::{new, ZERO, from_array, to_array}`, `From<[f32;3]>`/`From<Vec3> for [f32;3]`, `Index`/`IndexMut` (локальные `From`-impl'ы 1-в-1 повторяли канон). Локальных inherent-impl сверх канона не было.
- `vec3_t` — canon `pub type vec3_t = Vec3`.

### Kept (0)

- Нет: `vec3_t` здесь — struct-алиас (`= Vec3`), не array-indexed `[f32; 3]`; расхождений с каноном нет.

Примечание: opaque-заглушки `particle_s`/`beam_s`/`dlight_s`/`cl_entity_s`/`model_s`/`pmtrace_s` и их алиасы оставлены локально — в каноне `xtypes` таких типов нет (не кандидаты на дедуп).

### Counts (verbatim)

- Replaced: 2 (`Vec3`, `vec3_t`)
- Kept: 0 (`Vec3`, `vec3_t` — все заменены)
- Tests: `cargo test` (с `CARGO_TARGET_DIR=/tmp/opencode/dedup-W1-B025`) — `0 passed; 0 failed; 0 ignored` (unit), `7 passed; 0 failed; 0 ignored` (integration), `0 passed; 0 failed; 0 ignored` (doc-tests).
- Очищено: локальных `target/` нет (сборка в `/tmp/opencode/dedup-W1-B025`); `Cargo.lock` обновлён `cargo test` под `xtypes`.
