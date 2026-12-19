# W1-B003 — bspfile.h

Источник: `xash3d/common/bspfile.h` (247 строк). Крейт: `w1_b003`, edition 2021, zero deps, только `batches/W1-B003/`.

## API

- Константы: 71 `pub const` — все `#define` и анонимный enum из C 1-в-1 по значениям:
  версии (`Q1BSP_VERSION=29`, `HLBSP_VERSION=30`, `XTBSP_VERSION=31`), magic
  (`IDEXTRAHEADER=0x48534158` "XASH" LE, `IDDELUXEMAPHEADER=0x54494C51` "QLIT" LE),
  `ANGLE_UP/DOWN`, лимиты `MAX_MAP_*` (18 шт., `MAX_MAP_TEXINFO = MAX_MAP_FACES`),
  флаги `SURF_*` (10 шт.) + `TEX_SPECIAL`, `LM_STYLES`/`LS_*`, lump-индексы
  `LUMP_*` + `HEADER_LUMPS=15`/`HEADER_LUMPS_31=17`/`LUMP_CLIPNODES2/3`/`EXTRA_LUMPS=8`,
  ambient-константы `AMBIENT_WATER..NUM_AMBIENTS` (C enum → константы, как принято в батчах).
  Типы: `SURF_*`/`TEX_SPECIAL` — `u32` (C `BIT(n)=1U<<n`, `SURF_REFLECT=1<<31`);
  `LS_*` — `u8` (значения в `byte`-массиве `styles`); константы-размеры массивов
  (`MAX_MAP_HULLS`, `LM_STYLES`, `HEADER_LUMPS`, `HEADER_LUMPS_31`, `EXTRA_LUMPS`,
  `NUM_AMBIENTS`) — `usize`; остальные — `i32`.
- Структуры: 14 `#[repr(C)]` с именами C typedef-ов, порядок полей сохранён:
  `dlump_t`, `dheader31_t`, `dextrahdr_t`, `dheader_t`, `dmodel_t`, `dmiptexlump_t`,
  `dvertex_t`, `dplane_t`, `dnode_t`, `dleaf_t`, `dclipnode_t`, `dtexinfo_t`,
  `dedge_t`, `dface_t`. Все — `Clone/Copy/Debug/Default/PartialEq`
  (+`Eq` где нет `f32`); `Default` = нули (C zero-init).
  Поле `dplane_t.type` в Rust — `r#type` (raw identifier, имя в C то же).
- Алиасы: `dmarkface_t = word`, `dsurfedge_t = i32`.

## Размеры vs C (int=4, short=2, float=4; LP64)

Зафиксированы `size_of`/`offset_of!` в тестах; паддинг C и `repr(C)` совпадает
(естественное выравнивание, «дыр» в этих структурах нет):

| struct | size | struct | size |
|---|---|---|---|
| `dlump_t` | 8 | `dleaf_t` | 28 |
| `dheader_t` | 124 (4+15·8) | `dclipnode_t` | 8 |
| `dheader31_t` | 140 (4+17·8) | `dtexinfo_t` | 40 |
| `dextrahdr_t` | 72 (8+8·8) | `dedge_t` | 4 (align 2) |
| `dmodel_t` | 64 | `dface_t` | 20 |
| `dmiptexlump_t` | 20 | `dmarkface_t`/`dsurfedge_t` | 2/4 |
| `dvertex_t` | 12 | `dplane_t`/`dnode_t` | 20/24 |

Ключевые offsets: `dmodel_t.headnode=36`, `dplane_t.dist=12/type=16`,
`dnode_t.mins=8/firstface=20/numfaces=22`, `dleaf_t.ambient_level=24`,
`dtexinfo_t.miptex=32/flags=36`, `dface_t.firstedge=4/styles=12/lightofs=16`.

## NEEDS (dedup)

- Локальные минимальные алиасы (4): `byte=u8` (`xash3d_types.h`), `word=u16`
  (`const.h:745`), `vec_t=f32`, `vec3_t=[f32;3]` (`xash3d_types.h`/`mathlib.h`).
  При интеграции в общий крейт заменить на общие типы, не дублировать.
- Больше зависимостей нет: только примитивы Rust.

## Проверка

`cargo test` — green: 4 unit-теста (`src/lib.rs`: размеры/align/offset, Default-zero,
magic+флаги) + 4 integration-теста (`tests/api.rs`) = 8 passed.

## DEDUP wave1D

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` в `[dependencies]`,
`pub use xtypes::{byte, vec_t, word};` в `src/lib.rs`).

### Replaced (3) — заменены одним `pub use xtypes::{byte, vec_t, word};`

- `byte` — `u8`, идентичен канону.
- `vec_t` — `f32`, идентичен канону.
- `word` — `u16`, идентичен канону.

### Kept (1) + reason

- `vec3_t = [f32; 3]` — KEPT: canon `vec3_t` is the `Vec3` struct, while this BSP format uses
  `[f32; 3]` array semantics (array literals/indexing in fields & tests, напр. `dvertex_t.point[2]`,
  `dmodel_t.mins/maxs/origin: vec3_t` как массивы) — vec3_t array-indexed → KEEP local.

Примечание: `dmarkface_t = word` / `dsurfedge_t = i32` оставлены локально — это батч-специфичные
алиасы поверх канонического `word`, в каноне `xtypes` таких имён нет (не кандидаты на дедуп).

### Counts (verbatim)

- Replaced: 3 (`byte`, `vec_t`, `word`)
- Kept: 1 (`vec3_t`) + `dmarkface_t`/`dsurfedge_t` (нет в каноне)
- Tests: `cargo test` (с `CARGO_TARGET_DIR=/tmp/opencode/dedup-W1-B003`) — `4 passed; 0 failed; 0 ignored` (unit), `4 passed; 0 failed; 0 ignored` (integration), `0 passed; 0 failed; 0 ignored` (doc-tests).
- Очищено: локальных `target/` нет (сборка в `/tmp/opencode/dedup-W1-B003`); `Cargo.lock` обновлён `cargo test` под `xtypes`.
