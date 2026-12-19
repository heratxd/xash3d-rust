# W1-B022 — `xash3d/common/pmtrace.h` → Rust (standalone crate `w1_b022`)

Источник: `xash3d/common/pmtrace.h` (41 строка). Крейт: `w1_b022`, edition 2021, zero deps.
Только типы, функций/макросов в оригинале нет. Все структуры — `#[repr(C)]`, порядок/типы/имена полей 1:1 как в C.

## API (src/lib.rs)

### Основные типы из pmtrace.h (2 структуры + 1 алиас)

- `pmplane_t` — `normal: vec3_t`, `dist: f32`. Размер 16, align 4; offsets: `normal=0`, `dist=12`.
- `pmtrace_t` — поля в исходном порядке:
  `allsolid/startsolid/inopen/inwater: qboolean`, `fraction: f32`, `endpos: vec3_t`,
  `plane: pmplane_t`, `ent: i32`, `deltavelocity: vec3_t`, `hitgroup: i32`.
  Размер 68, align 4; offsets: `allsolid=0, startsolid=4, inopen=8, inwater=12, fraction=16,
  endpos=20, plane=32, ent=48, deltavelocity=52, hitgroup=64`.
- `pmtrace_s` — алиас `pmtrace_t` (C tag-имя `struct pmtrace_s`).

### Зависимые типы (integrator: dedup, локальные копии)

- `Vec3 { x, y, z: f32 }` (`#[repr(C)]`, `Vec3::new()`, размер 12) и алиас `vec3_t = Vec3`
  — C `typedef vec_t vec3_t[3]`.
- `qboolean` — `#[repr(C)]` enum `{ False=0, True=1 }` + константы `FALSE`/`TRUE` +
  `From<bool>`/`From<qboolean> for bool`. В C это `enum { false, true }`, в C++ — `int`:
  оба 4 байта, layout сохранён точно (алиас `bool` сжал бы поля до 1 байта и уменьшил бы
  `pmtrace_t` с 68 байт).

Все типы: `Debug, Clone, Copy, PartialEq, Default` (`qboolean` дополнительно `Eq, Hash`).
`Default` — нули/`False` везде.

Итого публичных элементов: 3 структуры (`Vec3`, `pmplane_t`, `pmtrace_t`), 1 enum
(`qboolean`), 2 type-алиаса (`vec3_t`, `pmtrace_s`), 2 константы (`FALSE`, `TRUE`), 1 метод (`Vec3::new`).

## NEEDS

- integrator: dedup `Vec3`/`vec3_t` → общий `mathlib::Vec3` основного крейта.
- integrator: dedup `qboolean`/`FALSE`/`TRUE` → общий тип из `xash3d_types.h` основного крейта
  (важно: именно 4-байтовый вариант, не `bool`, иначе layout `pmtrace_t` разъедется с C).
- Больше ничего: внешних зависимостей и функций в заголовке нет.

## Проверка

- `cargo test`: **6 passed, 0 failed** (0 unit, 6 integration в `tests/smoke.rs`, 0 doc-tests).
- Покрыто: layout `Vec3` (12, offsets 0/4/8), `qboolean` (4 байта, значения 0/1, конверсии),
  `pmplane_t` (16), `pmtrace_t` (68, все 10 offsets, align 4), `Default` (нули/`False`),
  roundtrip всех полей, алиасы `vec3_t`/`pmtrace_s`.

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

### Counts (verbatim)

- Replaced: 5 (`Vec3`, `vec3_t`, `qboolean`, `FALSE`, `TRUE`)
- Kept: 0 (`Vec3`, `vec3_t`, `qboolean`, `FALSE`, `TRUE` — все заменены)
- Tests: `cargo test` (с `CARGO_TARGET_DIR=/tmp/opencode/dedup-W1-B022`) — `0 passed; 0 failed; 0 ignored` (unit), `6 passed; 0 failed; 0 ignored` (integration), `0 passed; 0 failed; 0 ignored` (doc-tests).
- Очищено: локальных `target/` нет (сборка в `/tmp/opencode/dedup-W1-B022`); `Cargo.lock` обновлён `cargo test` под `xtypes`.
