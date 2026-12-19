# W0-B007 — xash3d_types.h port

Source: `xash3d/common/xash3d_types.h` (33 lines, leaf, no deps).
Crate: `batches/W0-B007/`, package `w0_b007`, edition 2021, zero deps, no `unsafe`.

## Public API (`src/lib.rs`)

Type aliases (original C names preserved):

- `byte` = `u8` — C `unsigned char`
- `sound_t` = `i32` — C `int`
- `vec_t` = `f32` — C `float`
- `vec2_t` = `[vec_t; 2]`
- `vec3_t` = `[vec_t; 3]`
- `vec4_t` = `[vec_t; 4]`
- `quat_t` = `[vec_t; 4]`
- `rgba_t` = `[byte; 4]`
- `rgb_t` = `[byte; 3]`
- `matrix3x4` = `[[vec_t; 4]; 3]`
- `matrix4x4` = `[[vec_t; 4]; 4]`
- `qboolean` = `bool` — C enum `{false, true}` / C++ `int`
- `integer64` = `u64` — C `unsigned long long` / SDL `Uint64`
- `longtime_t` = `integer64`

Constants:

- `FALSE: qboolean = false` — C enum variant `false` (0)
- `TRUE: qboolean = true` — C enum variant `true` (1)

## NEEDS

- Dedup vs skeleton crate: integrator must merge these aliases into the skeleton's common types module (do not keep a separate `w0_b007` dependency if the skeleton already defines `byte`/`vec_t`/`vec3_t`/`qboolean`/`integer64` etc.).
- `qboolean` representation: ported as Rust `bool` (C enum only has 0/1; C++ `int` branch collapsed). If the skeleton defines `qboolean` as `i32` (C++ branch) or a `#[repr(C)]` enum, integrator must pick one representation and drop the other; `FALSE`/`TRUE` constants map to `0`/`1` either way.
- `integer64`: MSVC6 branch `__int64` is *signed* and was NOT ported; SDL `Uint64` and fallback `unsigned long long` branches (unsigned) map to `u64`. If the integrator targets MSVC6 semantics, switch to `i64`.

## DEDUP wave1

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml`). Локальные определения удалены, имена сохранены через `pub use xtypes::{...}`.

- **Заменено (8)**: `byte`, `vec_t`, `vec2_t`, `vec4_t`, `quat_t`, `rgba_t`, `rgb_t`, `integer64` — тождественны канону (`u8`/`f32`/`[f32;2]`/`[f32;4]`/`[f32;4]`/`[u8;4]`/`[u8;3]`/`u64`).
- **Оставлено локально (7 имён)**: `sound_t` (C `int`=`i32` против канонического `u8` — другая signedness/размер); `vec3_t` (C-массив `[vec_t; 3]` против канонического struct `Vec3{x,y,z}`); `matrix3x4`/`matrix4x4` (вложенные `[[vec_t;4];3]`/`[[vec_t;4];4]` против плоских `[f32;12]`/`[f32;16]` — другая индексация); `qboolean`+`FALSE`/`TRUE` (`bool` против 4-байтного `#[repr(C)]`-enum канона); `longtime_t` (`=integer64`=`u64` против канонического `i64`).
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup-W0-B007 cargo test`): `test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`).
