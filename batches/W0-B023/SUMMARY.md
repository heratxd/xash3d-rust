# W0-B023 — `xash3d/pm_shared/pm_movevars.h` (54 строки) → Rust (`w0_b023`)

## Файлы
- `Cargo.toml` — package `w0_b023`, edition 2021, zero deps.
- `src/lib.rs` — порт + тесты (`#[cfg(test)]`).
- `SUMMARY.md` — этот файл.
Трогалась только `batches/W0-B023/`.

## API
- `movevars_t` (`#[repr(C)]`, alias `movevars_s`) — 33 поля, порядок/типы как в C:
  29×`f32` (`gravity`…`waveHeight`, `rollangle/rollspeed`, `skycolor_*`,
  `skyvec_*`, `wateralpha`, `skydir_*`, `skyangle`), `footsteps: qboolean`,
  `skyName: [c_char; 32]`, `features/fog_settings: i32`.
  Размер **160 байт**, align **4**, padding нет.
- `movevars_t::zeroed()` (`const fn`) + derived `Default` — C zero-init
  (`{0}`/memset 0): все поля 0, `footsteps=false`, `skyName=[0;32]`.
- `pub static mut movevars: movevars_t` — порт C `extern movevars_t movevars;` (zero-init).
- `qboolean` (integrator: dedup) — локальный `#[repr(C)]` enum `False=0/True=1`
  из `xash3d_types.h`, 4 байта как C `enum{false,true}`; + `FALSE`/`TRUE`, `From<bool>`/`From<qboolean>`.
- `Vec3` не нужен: в заголовке нет `vec3_t` — `skyvec_*`/`skydir_*` отдельные `f32`, оставлены как есть.

## Тесты
`cargo test`: **4 passed, 0 failed** (0 doc-test), без warning'ов.
- `size_align_qboolean`: `size=160`, `align=4`, `qboolean=4`, значения 0/1.
- `field_offsets`: `gravity=0, waveHeight=60, footsteps=64, skyName=68, rollangle=100, skyvec_x=120, features=132, fog_settings=136, wateralpha=140, skydir_x=144, skyangle=156`.
- `default_is_c_zero_init`: `Default == zeroed()`, все поля нули.
- `fields_roundtrip`: запись/чтение полей + zero-init глобалки `movevars`.

## NEEDS (интегратору)
- Dedup локальный `qboolean` с `types.rs` (в main-crate версии могут разойтись; нужен именно repr(C)-вариант на 4 байта, bool-алиас ломает layout).
- Решить владение глобалкой `movevars` (`static mut` — прямой порт extern; в main-crate может лежать в состоянии движка).
- Больше NEEDS нет.
## DEDUP wave1C

Добавлен `xtypes = { path = "../../xash3d-rs/xtypes" }` в `[dependencies]` (`Cargo.toml`).

### Replaced (1) — заменён одним `pub use xtypes::{qboolean, QFALSE, QTRUE};`

- `qboolean` — локальный `#[repr(C)] enum {False=0, True=1}` + impl `From<bool>`/`From<qboolean> for bool` удалены; canon даёт тот же repr(C) enum (4 байта), `Default` (False), `From<bool>`/`From<qboolean> for bool`, методы `new`/`as_bool`/`from_i32`/`as_i32`. Layout `movevars_t` (160 байт, align 4, `footsteps` @64) тестами подтверждён без изменений.

### Aliased (2)

- `FALSE` → `pub const FALSE: qboolean = QFALSE;`
- `TRUE` → `pub const TRUE: qboolean = QTRUE;`

### Kept (0) + reason

- Нет.

### Counts (verbatim)

- Replaced: 1 (`qboolean`)
- Aliased: 2 (`FALSE`, `TRUE` → `QFALSE`/`QTRUE`)
- Kept: 0
- Tests: `cargo test` (с `CARGO_TARGET_DIR=/tmp/opencode/dedup-W0-B023`) — `4 passed; 0 failed; 0 ignored` (unit), `0 passed; 0 failed` (doc-tests). Совпадает с исходными 4/0.
- Очищено: локальные `target/` и `Cargo.lock` удалены.
