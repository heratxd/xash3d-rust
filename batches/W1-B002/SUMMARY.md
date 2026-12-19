# W1-B002 — `xash3d/common/beamdef.h` → Rust (standalone crate `w1_b002`)

## Файлы
- `Cargo.toml` — package `w1_b002`, edition 2021, zero deps.
- `src/lib.rs` — порт + `#[cfg(test)]` тесты.
- `SUMMARY.md` — этот файл.

## API (18 публичных элементов)
- **12 `pub const` (FBEAM_*, все `u32`)** — hex-значения точно как в C:
  `STARTENTITY 0x1`, `ENDENTITY 0x2`, `FADEIN 0x4`, `FADEOUT 0x8`,
  `SINENOISE 0x10`, `SOLID 0x20`, `SHADEIN 0x40`, `SHADEOUT 0x80`,
  `STARTVISIBLE 0x10000000`, `ENDVISIBLE 0x20000000`,
  `ISACTIVE 0x40000000`, `FOREVER 0x80000000`. Тип `u32`, т.к.
  `0x80000000` в `i32` не влезает; поле `flags` осталось C-`int` (`i32`),
  с флагами сочетается через `flags as u32`.
- **1 основная структура `beam_s` (`#[repr(C)]`)** — все 25 полей в исходном
  порядке и с исходными именами: `next: *mut beam_s`,
  `r#type: i32` (C-`type`, ключевое слово в Rust), `flags: i32`,
  `source/target/delta: Vec3`, `t/freq/die/width/amplitude/r/g/b/brightness/
  speed/frameRate/frame: f32`, `segments/startEntity/endEntity/modelIndex/
  frameCount: i32`, `pFollowModel: *mut model_s`,
  `particles: *mut particle_s`. Ручной `Default` (нули + null-указатели).
- **Локальные зависимые типы (3 структуры + 2 алиаса; всего структур в крейне 4, включая `beam_s`):**
  - `Vec3 { x, y, z: f32 }` (`#[repr(C)]`, `new()`) и алиас `vec3_t = Vec3`.
  - `model_s`, `particle_s` — opaque заглушки (`_private: [u8; 0]`),
    в C неполные типы, в `beamdef.h` только за указателями.
  - `BEAM = beam_s` — алиас (`typedef` из `common/render_api.h`).

## NEEDS (для интегратора)
- integrator: dedup `Vec3`/`vec3_t` → общий `mathlib::Vec3` основного крейта.
- integrator: dedup `BEAM`, `model_s`, `particle_s` → реальные определения
  владеющих модулей (здесь opaque/алиас, помечены в коде).
- Поле `type` в Rust — `r#type`.
- Флаги `FBEAM_*` — `u32`; при записи в `beam_s.flags: i32` нужен `as i32`.

## Проверка
- `cargo test`: **5 passed, 0 failed** (0 doc-tests).
  Покрыто: все 12 значений констант, комбинации флагов, `Default`
  (нули/null), roundtrip всех полей, `Vec3`/алиасы, layout 64-bit
  (`size_of::<beam_s>() == 136`, offsets `next=0`, `flags=12`,
  `source=16`, `t=52`, `frameCount=116`, `particles=128`).

## DEDUP wave1

- Добавлено в `Cargo.toml`: `xtypes = { path = "../../xash3d-rs/xtypes" }`.
- Заменены на `pub use xtypes::{Vec3, vec3_t};` (identical shape:
  `Vec3{x,y,z:f32}` repr(C), `vec3_t = Vec3`): локальные `Vec3`,
  `vec3_t` удалены.
- Kept-local: нет. Нюанс: канонический `Vec3` не имеет `new()`;
  тестовые ссылки переписаны на литералы `Vec3{x:..,y:..,z:..}`.
- Проверка: `CARGO_TARGET_DIR=/tmp/opencode/dedup-W1-B002 cargo test` —
  **5 passed, 0 failed, 0 ignored** (doc-tests: 0 passed).
