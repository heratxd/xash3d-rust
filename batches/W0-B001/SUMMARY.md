# W0-B001 — `xash3d/common/const.h` → Rust (standalone crate `w0_b001`)

## Files
- `Cargo.toml` — package `w0_b001`, edition 2021, zero dependencies.
- `src/lib.rs` — ported module + `#[cfg(test)]` tests.
- `SUMMARY.md` — this file.

## Public API count: 290 items
- **277 `pub const`**: all 248 active C `#define` constants + 29 values from
  the two anonymous C enums.
  - `(1U << n)` flags → `u32 = 1 << n` (FL_*, FTRACE_*, EF_NOREFLECT…,
    IN_*).
  - Plain C `int` values → `i32` (decimal preserved; hex preserved exactly,
    e.g. `BREAK_TYPEMASK = 0x4F`, `BREAK_2 = 0x80`).
  - `(float)` ATTN_* / `VOL_NORM` → `f32` (`ATTN_NORM 0.8`, `ATTN_IDLE 2.0`,
    `ATTN_STATIC 1.25`, `ATTN_NONE 0.0`, `VOL_NORM 1.0`).
  - Aliases kept as aliases: `BOUNCE_GLASS = BREAK_GLASS`,
    `BOUNCE_CONCRETE = BREAK_CONCRETE`, etc.
  - Enums: `kRender*` → `K_RENDER_*` (7 values, 0..=6),
    `kRenderFx*` → `K_RENDER_FX_*` (22 values, 0..=21), `i32`.
- **7 `pub type` aliases**: `byte`, `vec_t`, `vec3_t`, `qboolean`
  (from included `xash3d_types.h`, only ones the structs need) +
  `func_t`, `string_t`, `word` (tail of `const.h` itself). All marked
  `integrator: dedup with types.rs`.
- **6 `pub struct`**: `color24`, `colorVec`, `link_t`, `edict_t` (opaque),
  `plane_t`, `trace_t` — `#[repr(C)]`, C field order/types preserved;
  manual `Default` (null pointers) for `link_t`/`trace_t`.

Completeness verified by script: all 248 active C defines present in
Rust with numerically equal values (missing=[], mismatch=[]).

## Skipped macros
- `CONST_H` — include guard, not a constant.
- `MOVETYPE_ANGLENOCLIP` (1), `MOVETYPE_ANGLECLIP` (2) — commented out in
  C (`//#define`); not ported (would invent disabled API).
- Function-like macros: **none exist** in `const.h` (verified — no
  `#define NAME(...)`), so nothing skipped for that reason.
- `#include "xash3d_types.h"` directive itself — replaced by the four
  local aliases listed above.
- Trailing C comments describing TE_* wire payload layouts — prose only,
  no code content; dropped (values/comments of the constants retained
  via `/// C: \`NAME\`` doc lines and group headers).

## Tests
`cargo test` in the batch crate: **5 passed, 0 failed** (plus 0 doc-tests).
Spot values: first groups (`FL_FLY`, `FL_DORMANT = 0x8000_0000`, the
27/28 bit gap before `FL_CUSTOMENTITY = 1 << 29`, `MOVETYPE_WALK = 3`),
effects/temp-entities (`TE_KILLBEAM = 99`, `TE_USERTRACER = 127`,
`TEFIRE_FLAG_ADDITIVE = 32`), last groups (`CONTENTS_LADDER = -16`,
`CONTENT_FOG = -19`, `CHAN_BOT = 501`, `BREAK_TYPEMASK = 0x4F`,
`BOUNCE_*` aliases), rendering enums (0..=6, 0..=21), tail structs.

## NEEDS (for integrator)
- Dedup local aliases `byte`/`vec_t`/`vec3_t`/`qboolean`/`func_t`/
  `string_t`/`word` with `types.rs` (marked in code). Note: main-crate
  `vec3_t = mathlib::Vec3`, local standalone `vec3_t = [f32; 3]` (C def).
- `edict_t` is an opaque placeholder (incomplete in C); the real
  definition belongs to the owning edict module — `trace_t.ent` points
  to it. Swap in the real type at integration.
- `link_t.prev/next` are raw `*mut link_t` as in C; owning module must
  decide the safe linked-list API (no unsafe was needed for this port).
- The existing `xash3d-rs/src/consts.rs` subset of `const.h` (missing
  e.g. `TE_BEAM`, TE 100–127, `TEFIRE_FLAG_*`, `BOUNCE_*`, and the tail
  structs) duplicates names/values from this port verbatim — integrator
  can replace that section with this file's contents.

## DEDUP wave1

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml`).

- **Заменено (4)**: `byte`, `vec_t`, `string_t`, `word` — тождественны канону (`u8`/`f32`/`i32`/`u16`); локальные алиасы удалены, имена сохранены реэкспортом (`string_t`/`word` переехали из хвостового блока в верхний `pub use`).
- **Оставлено локально (5)**: `vec3_t` (C-массив `[vec_t; 3]`, используется `plane_t`/`trace_t`, против канонического struct `Vec3{x,y,z}`); `qboolean` (`bool` против 4-байтного `#[repr(C)]`-enum канона; `trace_t` использует его как `bool`); `func_t` (в каноне отсутствует); `color24` (именованная struct `{r,g,b}` против плоского `[u8; 3]`); `colorVec` (в каноне отсутствует).
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup-W0-B001 cargo test`): `test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`).
