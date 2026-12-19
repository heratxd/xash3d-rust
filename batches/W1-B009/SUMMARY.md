# W1-B009 — dlight.h

Порт `xash3d/common/dlight.h` (31 строка) в standalone Rust crate `w1_b009` (edition 2021, zero deps).

## API (src/lib.rs)

Основной тип — `#[repr(C)]`, порядок/типы полей как в C:

- `dlight_s` / алиас `dlight_t` (`Debug`/`Default`/`Clone`/`Copy`/`PartialEq`):
  - `origin: vec3_t` — позиция света
  - `radius: f32`
  - `color: color24`
  - `die: f32` — stop lighting after this time
  - `decay: f32` — drop this each second
  - `minlight: f32` — don't add when contributing less
  - `key: i32`
  - `dark: qboolean` — subtracts light instead of adding

Layout как в C: size 40, align 4, offsets origin 0 / radius 12 / color 16 / die 20 (1 байт padding после `color24`) / decay 24 / minlight 28 / key 32 / dark 36 — проверено тестами.

Функций, констант и макросов в исходном заголовке нет (только include guard `DLIGHT_H`, не портирован).

## Зависимости / dedup (локально, минимально)

- `Vec3` (`x/y/z: f32`, `#[repr(C)]`, `new()`, `From<[f32;3]>`/`Into<[f32;3]>`) + `pub type vec3_t = Vec3` — из `vec_t vec3_t[3]` (`mathlib.h`/`xash3d_types.h`); size 12, align 4.
- `color24` (`r/g/b: byte`, `#[repr(C)]`) — из `const.h` (`typedef struct { byte r,g,b; } color24`); size 3, align 1.
- `byte = u8` — из `xash3d_types.h`.
- `qboolean` (`#[repr(C)]` enum `False=0`/`True=1`, `Default=False`, константы `FALSE`/`TRUE`, `From<bool>`↔`bool`) — из `xash3d_types.h` (C: `enum {false,true}`, 4 байта); сохранён размер 4, чтобы layout совпадал с C.

## NEEDS

- Dedup при интеграции: свернуть локальные `Vec3`/`vec3_t`, `color24`, `byte`, `qboolean`/`FALSE`/`TRUE` в общие типы скелета (не держать отдельными копиями в `w1_b009`).
- Функциональных NEEDS нет: внешних вызовов/данных файл не требует.

## Проверка

`cargo test` — 6 тестов в `tests/port.rs`, все зелёные (значения, offsets, layout size/align, defaults, copy/mutation, Vec3-конверсии).

## DEDUP wave1

- Добавлено в `Cargo.toml`: `xtypes = { path = "../../xash3d-rs/xtypes" }`.
- Заменены на `pub use xtypes::{byte, qboolean, Vec3, vec3_t};`
  (identical shape: `byte=u8`; `qboolean` repr(C) enum False=0/True=1, 4B;
  `Vec3{x,y,z:f32}` repr(C), `vec3_t = Vec3`): локальные `byte`, `qboolean`
  (+`From<bool>`/`From<qboolean> for bool` — есть в xtypes), `Vec3`,
  `vec3_t` удалены. Константы `FALSE`/`TRUE` сохранены как алиасы
  `xtypes::QFALSE`/`QTRUE` (публичные имена без изменений).
- Kept-local: `color24` (struct) — reason: канонический xtypes
  `color24 = [u8; 3]` (массив `[u8;3]`) семантически отличается от локальной
  C-структуры `{byte r, g, b}`: код/тесты используют поля `.r/.g/.b` и
  struct literals, массив этого дать не может; размер/align те же (3/1),
  но форма другая — не форсилась.
- Нюанс: канонический `Vec3` не имеет `new()`/`From<[f32;3]>` (orphan rule);
  тестовые ссылки в `tests/port.rs` переписаны на литералы/компоненты,
  число тестов не изменилось.
- Проверка: `CARGO_TARGET_DIR=/tmp/opencode/dedup-W1-B009 cargo test` —
  **6 passed, 0 failed, 0 ignored** (tests/port.rs; unit: 0 passed;
  doc-tests: 0 passed).
