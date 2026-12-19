# W1-B026 — `xash3d/common/r_studioint.h` → Rust (crate `w1_b026`)

## Файлы
- `Cargo.toml` — package `w1_b026`, edition 2021, ноль зависимостей.
- `src/lib.rs` — порт модуля.
- `tests/api.rs` — интеграционные тесты.
- `SUMMARY.md` — этот файл.

## API
Оригинал (154 строки): 2 константы версий + 4 `#[repr(C)]` структуры-таблицы
колбэков. Все function-pointer поля — `Option<unsafe extern "C" fn(...)>`
(C nullable-указатель; размер указателя сохранён). Имена полей, порядок,
типы и const-ness — точно как в C.

| C-структура | Rust | Полей |
|---|---|---|
| `engine_studio_api_s/t` | `engine_studio_api_t` (+ alias `engine_studio_api_s`) | 46 fn ptr |
| `server_studio_api_s/t` | `server_studio_api_t` (+ alias `server_studio_api_s`) | 4 fn ptr |
| `r_studio_interface_s/t` | `r_studio_interface_t` (+ alias `r_studio_interface_s`) | `version: c_int` + 2 fn ptr |
| `sv_blending_interface_s/t` | `sv_blending_interface_t` (+ alias `sv_blending_interface_s`) | `version: c_int` + 1 fn ptr |

Итого fn-pointer полей: **53** (46+4+2+1) — сверено скриптом с C
(`(*Name)` в заголовке), missing=[].

Константы: `STUDIO_INTERFACE_VERSION = 1`, `SV_BLENDING_INTERFACE_VERSION = 1` (`c_int`).

Маппинги: `int→c_int`, `float→c_float`, `double→c_double`, `size_t→usize`,
`char*→*mut c_char`, `const char*→*const c_char`, `void*→*mut c_void`,
`**int→*mut *mut c_int`, `float****→*mut *mut *mut *mut c_float` и т.д.

`SV_StudioSetupBones`: C-параметры `const vec3_t angles/origin` затухают
в указатель (`const vec_t*`), поэтому в Rust — `*const vec3_t` (тот же ABI,
что у C-реализации в `mod_studio.c`). Остальные параметры — как в C.

## Placeholders (integrator: dedup)
- **Opaque-ссылочные заглушки** (8, нужны только за указателями, полные
  определения — в владельческих заголовках): `cache_user_s`, `model_s`,
  `cl_entity_s`, `player_info_s`, `entity_state_s`, `cvar_s`, `alight_s`,
  `edict_s` (+ `_t`-aliases: `cache_user_t`, `model_t`, `cl_entity_t`,
  `player_info_t`, `entity_state_t`, `cvar_t`, `alight_t`, `edict_t`).
- **Локальные базовые типы** (`xash3d_types.h`, dedup): `byte = u8`,
  `vec_t = f32`, `matrix3x4 = [f32; 12]` (C: `vec_t matrix3x4[3][4]`,
  плоская row-major запись; в самом `r_studioint.h` напрямую не используется —
  там `float****`/`float***`), `Vec3 { x, y, z }` (`#[repr(C)]`, 12 байт) +
  `vec3_t = Vec3`.
- SAFETY-контракт колбэков описан в doc-комментарии модуля: проверка `Some`,
  валидные C-строки и не-null out-указатели, живые dep-структуры на время вызова.

## Тесты
`cargo test`: **6 passed, 0 failed** (0 unit, 6 интеграционных, 0 doc).
Покрытие: значения констант, `default` = все `None`/`version=0` (все 53 поля
перечислены явно), layout на 64/32 бита (46/4/2+1 указателей, смещения
`version`/первого/последнего полей), assign+call для `Mem_Calloc`,
`GetTimes`, `StudioCheckBBox`, `StudioDrawModel/Player`, `SV_StudioSetupBones`,
pointer-size opaque-заглушек и alias'ов, размер `Vec3`/`matrix3x4`.

## NEEDS
- none (блокирующих). Интегратору: заменить 8 opaque-заглушек и локальные
  `byte/vec_t/vec3_t/Vec3/matrix3x4` на реальные типы скелета (dedup),
  поля структур при этом не меняются.

## DEDUP wave1D

Добавлен `xtypes = { path = "../../xash3d-rs/xtypes" }` в `[dependencies]` (`Cargo.toml`).

### Replaced (5) — заменены одним `pub use xtypes::{byte, matrix3x4, vec_t, Vec3, vec3_t};`

- `byte` — `u8`, идентичен канону.
- `vec_t` — `f32`, идентичен канону.
- `matrix3x4` — `[f32; 12]` (flat, row-major), идентичен канону; локальный тип уже был плоским (не nested `[[f32; 4]; 3]`), nested-vs-flat расхождения нет; тесты используют `[0.0; 12]` / `m.len() == 12`.
- `Vec3` — локальная struct-определение (`{x,y,z}`, `new`) удалена; используются canon `Vec3::{new, ZERO, from_array, to_array}` и `From<[f32;3]>`/`From<Vec3> for [f32;3]`, `Index`/`IndexMut`. Локальных inherent-impl сверх канона не было.
- `vec3_t` — canon `pub type vec3_t = Vec3` (здесь struct-алиас, не array-indexed `[f32; 3]`).

### Kept (0)

- Нет: расхождений с каноном нет (в т.ч. `matrix3x4` flat-vs-flat, `vec3_t` struct-vs-struct).

Примечание: opaque-заглушки (`cache_user_s`/`model_s`/`cl_entity_s`/`player_info_s`/`entity_state_s`/`cvar_s`/`alight_s`/`edict_s`) оставлены локально — в каноне `xtypes` таких типов нет (не кандидаты на дедуп).

### Counts (verbatim)

- Replaced: 5 (`byte`, `vec_t`, `matrix3x4`, `Vec3`, `vec3_t`)
- Kept: 0 (`byte`, `vec_t`, `matrix3x4`, `Vec3`, `vec3_t` — все заменены)
- Tests: `cargo test` (с `CARGO_TARGET_DIR=/tmp/opencode/dedup-W1-B026`) — `0 passed; 0 failed; 0 ignored` (unit), `6 passed; 0 failed; 0 ignored` (integration), `0 passed; 0 failed; 0 ignored` (doc-tests).
- Очищено: локальных `target/` нет (сборка в `/tmp/opencode/dedup-W1-B026`); `Cargo.lock` обновлён `cargo test` под `xtypes`.
