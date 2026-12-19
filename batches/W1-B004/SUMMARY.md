# W1-B004 — порт `xash3d/common/cl_entity.h` (105 строк)

Крейт `w1_b004`, edition 2021, ZERO deps. `cargo test` — 8 passed
(size/default/offset smoke, x86_64).

## API (всё `#[repr(C)]`, порядок полей как в C)

Собственные типы `cl_entity.h`:

- `efrag_t` (= алиас `efrag_s`) — 4 указателя: `leaf`, `leafnext`, `entity`, `entnext`.
- `mouth_t` — `mouthopen: byte`, `sndcount: byte`, `sndavg: i32` (8 байт).
- `latchedvars_t` — 9 полей 1-в-1 (52 байта).
- `position_history_t` — `animtime`, `origin`, `angles` (28 байт).
- `cl_entity_t` (= алиас `cl_entity_s`) — все 20 полей 1-в-1:
  `index`, `player`, `baseline`/`prevstate`/`curstate`, `current_position`,
  `ph: [position_history_t; HISTORY_MAX]`, `mouth`, `latched`, `lastmove`,
  `origin`, `angles`, `attachment: [vec3_t; 4]`, `trivial_accept`,
  `model`, `efrag`, `topnode`, `syncbase`, `visframe`, `cvFloorColor` (3016 байт).
- Константы: `HISTORY_MAX = 64`, `HISTORY_MASK = 63` (тип `usize` — нужен для длины массива).

Зависимость, реально referenced (`entity_state.h`, integrator: dedup):

- `entity_state_t` (= `entity_state_s`) — перенесён целиком, все поля 1-в-1
  (`short` → `i16`, `spectator: qboolean`), 340 байт.
- Константы `ENTITY_NORMAL = 1<<0`, `ENTITY_BEAM = 1<<1` (поля `entityType`).

Базовые типы (integrator: dedup, из `xash3d_types.h`/`mathlib.h`/`const.h`):

- `byte = u8`, `vec_t = f32`, `vec3_t = [f32; 3]`.
- `qboolean` — `#[repr(C)]`-enum `False = 0 / True = 1` (4 байта, как C-enum/`int`),
  НЕ `bool`: иначе поплыли бы layout `player`/`spectator` и все offset'ы.
  Плюс `FALSE`/`TRUE` и `From<bool>`↔`From<qboolean>`.
- `color24 { r, g, b: byte }`, `colorVec { r, g, b, a: c_uint }` (из `const.h`).

Проверка точна: размеры и spot-offset'ы сверены с `gcc -std=c11`
(sizeof/offsetof по реплике заголовков) и зашиты в `tests/api.rs`.

## Function-указатели / unsafe

- В `cl_entity.h` function-указателей **нет** (проверено по исходнику):
  `Option<unsafe extern "C" fn>` / opaque fn-alias'ы не понадобились.
- В крейте `#![forbid(unsafe_code)]`. Указатели в полях — `*mut _` как типы;
  разыменование — на вызывающем (как в C), в этом крейте отсутствует.

## Placeholders (integrator: dedup)

Только за указателями, полные определения — в других заголовках:

- `mleaf_s` — поле `efrag_t.leaf`.
- `model_s` — поле `cl_entity_t.model`.
- `mnode_s` — поле `cl_entity_t.topnode`.

Все три — ZST-struct с `_private: [u8; 0]`; размер указателей от этого
не зависит, layout `cl_entity_t`/`efrag_t` точен.

## NEEDS (интегратору)

- НЕ перенесён `event_args_t`/`FEVENT_*` из `event_args.h`: заголовок
  подключён в C, но в `cl_entity.h` не referenced ни одним полем
  (правило «только referenced типы»). Если потребителю файла он нужен —
  добавить отдельно.
- Не перенесены `clientdata_t`, `local_state_t` из `entity_state.h`
  (тоже не referenced в `cl_entity.h`).
- Заменить локальные `byte`/`vec3_t`/`qboolean`/`color24`/`colorVec`/
  `entity_state_t` на общие типы крейта (все помечены `integrator: dedup`),
  opaque `mleaf_s`/`model_s`/`mnode_s` — на реальные.
- `cl_entity_t: Default` реализован вручную: derived нельзя —
  `[position_history_t; 64]` не реализует `Default` в std (лимит 32).

## DEDUP wave1

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml`).

- **Заменено (5 имён)**: `byte`, `vec_t`, `qboolean` — тождественны канону (тот же 4-байтный `#[repr(C)]`-enum `False=0`/`True=1`, те же `From<bool>`/`From<qboolean> for bool`); локальный enum и его `From`-impl'ы удалены. `FALSE`/`TRUE` — канонические `QFALSE`/`QTRUE` под исходными именами (`pub use xtypes::{QFALSE as FALSE, QTRUE as TRUE}`).
- **Оставлено локально (3)**: `vec3_t` (C-массив `[vec_t; 3]` против канонического struct `Vec3{x,y,z}`); `color24` (именованная struct `{r,g,b}` против плоского `[u8; 3]` канона); `colorVec` (в каноне отсутствует).
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup-W1-B004 cargo test`): lib `test result: ok. 0 passed; 0 failed`, интеграционный `tests/api.rs`: `test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out`.
