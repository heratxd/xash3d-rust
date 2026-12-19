# W1-B019 — lightstyle.h

Источник: `xash3d/common/lightstyle.h` (29 строк, только одна struct, без констант/функций/глобалок).

## API (src/lib.rs)

- `lightstyle_t` — `#[repr(C)]`, 6 полей в исходном порядке:
  `pattern: [c_char; 256]`, `map: [f32; 256]`, `length: i32`, `value: f32`,
  `interp: qboolean`, `time: f32`.
  Размер 1296 байт, align 4, padding нет (offsets: pattern 0, map 256,
  length 1280, value 1284, interp 1288, time 1292). Комментарии из заголовка
  сохранены у полей `interp`/`time`. Ручной `Default` = C zero-init
  (derived не покрывает массивы > 32).
- Крейт: `w1_b019`, edition 2021, zero deps.

## Зависимости / dedup

- `qboolean` — локальный, из `xash3d/common/xash3d_types.h`, помечен dedup:
  `#[repr(C)] enum { False = 0, True = 1 }` (4 байта, как C-enum; C++-ветка
  `typedef int` совпадает по размеру) + `FALSE`/`TRUE` и `From<bool>` туда-обратно.
  Integrator: слить с общим типом в skeleton, локальную копию убрать.

## NEEDS
none

## DEDUP wave1D

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` в `[dependencies]`).

### Replaced (3) — заменены одним `pub use xtypes::{qboolean, QFALSE as FALSE, QTRUE as TRUE};`

- `qboolean` — локальный `#[repr(C)]` enum (`False=0`/`True=1`, derived `Default` через `#[default]`) идентичен канону (тот же 4-байтный `#[repr(C)]` enum, `Default=False` — в каноне ручной `impl Default`, семантика та же; те же `From<bool>`/`From<qboolean> for bool`); локальное определение и его `From`-impl'ы удалены.
- `FALSE` — канонический `QFALSE` под исходным именем (`pub use xtypes::QFALSE as FALSE`).
- `TRUE` — канонический `QTRUE` под исходным именем (`pub use xtypes::QTRUE as TRUE`).

### Kept (0)

- Нет: `qboolean` не `bool`/`i32`-алиас, а тот же enum, что в каноне — расхождений нет.

### Counts (verbatim)

- Replaced: 3 (`qboolean`, `FALSE`, `TRUE`)
- Kept: 0 (`qboolean`, `FALSE`, `TRUE` — все заменены; локальных canon-кандидатов не осталось)
- Tests: `cargo test` (с `CARGO_TARGET_DIR=/tmp/opencode/dedup-W1-B019`) — `0 passed; 0 failed; 0 ignored` (unit), `5 passed; 0 failed; 0 ignored` (integration), `0 passed; 0 failed; 0 ignored` (doc-tests).
- Очищено: локальных `target/` нет (сборка в `/tmp/opencode/dedup-W1-B019`); `Cargo.lock` обновлён `cargo test` под `xtypes`.
