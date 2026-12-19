# W1-B035 — `xash3d/engine/cdll_exp.h` → Rust (standalone crate `w1_b035`)

Источник: `xash3d/engine/cdll_exp.h` (77 строк).
Крейт: `batches/W1-B035/`, package `w1_b035`, edition 2021, zero deps.

## API (`src/lib.rs`)

- `cldll_func_s` / алиас `cldll_func_t` — `#[repr(C)]`, таблица экспортов
  клиентской DLL: **48 полей** function-указателей, порядок и имена 1-в-1
  как в C (`// NOTE: ordering is important!` — сохранён; сверено скриптом:
  список полей C == список полей Rust, 48/48). Констант, макросов и
  inline-функций в заголовке нет.
- Все поля: `Option<unsafe extern "C" fn(..)>` с точными сигнатурами C
  (const-корректность указателей сохранена, `char`→`c_char`,
  `unsigned int`→`c_uint`, `double`→`f64`, `float`→`f32`, `int`→`i32`,
  `void*`→`*mut c_void`). Вызов — `unsafe`, SAFETY-контракт — в
  crate-документации и doc-комментарии структуры.
  Вложенные колбэки `pfnTempEntUpdate` (`Callback_AddVisibleEntity`,
  `Callback_TempEntPlaySound`) — тоже `Option<unsafe extern "C" fn(..)>`
  (в C могут быть `NULL`; ABI тот же).
- `Default` = все поля `None` (= C zeroed / NULL-таблица).
- Layout (64 бит): `size_of::<cldll_func_t>() == 384` (48×8), шаг полей 8,
  `pfnInitialize`@0 … `pfnLookEvent`@376; (32 бита): 192, шаг 4.

Нюанс ABI: `pfnClipMoveToEntity` в C объявлен с параметрами `vec3_t`
(`const vec3_t start, vec3_t mins, …`). Параметр-массив в C затухает
(array-to-pointer decay) в `vec_t*` — ср. эквивалент в `physint.h`:
`ClipMoveToEntity(..., const float *, float *, float *, const float *, ...)`.
Поэтому в Rust эти параметры — `*const vec_t` / `*mut vec_t`, а не
`vec3_t` по значению (иначе ABI разошёлся бы).

## Placeholders (dedup)

Базовые алиасы из `xash3d_types.h`/`mathlib.h` (помечены `integrator: dedup`):
`byte = u8`, `vec_t = f32`, `vec3_t = [vec_t; 3]`, `qboolean` —
`#[repr(C)]`-enum 4 байта (`False=0`, `True=1`, + `FALSE`/`TRUE` и
`From<bool>`/`From<qboolean> for bool`, как в соседних батчах).

Opaque-placeholder'ы (`#[repr(C)] struct { _private: [u8; 0] }`, все —
только за указателями в этом заголовке; полные определения — в своих
заголовках, интегратору заменить): **19 структур + 18 алиасов `_t`**:

- forward-declared в самом `cdll_exp.h` (строки 18–20): `tempent_s`,
  `engine_studio_api_s` (+`engine_studio_api_t`), `r_studio_interface_s`
  (+`r_studio_interface_t`);
- `cdll_int.h`: `cl_enginefuncs_s` (+`cl_enginefunc_t` — тег именно
  `cl_enginefuncs_s`, мн. число), `client_data_s` (+`client_data_t`,
  не путать с `clientdata_t`);
- `pm_defs.h`/`pmtrace.h`: `playermove_s` (+`playermove_t`), `physent_s`
  (+`physent_t`), `pmtrace_s` (+`pmtrace_t`);
- `common/usercmd.h`: `usercmd_s` (+`usercmd_t`);
- `common/ref_params.h`: `ref_params_s` (+`ref_params_t`);
- `common/cl_entity.h`: `cl_entity_s` (+`cl_entity_t`);
- `common/studio_event.h`: `mstudioevent_s` (+`mstudioevent_t`);
- `common/entity_state.h`: `local_state_s` (+`local_state_t`),
  `entity_state_s` (+`entity_state_t`), `clientdata_s` (+`clientdata_t`);
- `common/weaponinfo.h`: `weapon_data_s` (+`weapon_data_t`);
- `common/netadr.h`: `netadr_s` (+`netadr_t`);
- `common/render_api.h`: `render_api_s` (+`render_api_t`),
  `render_interface_s` (+`render_interface_t`).

Заполненные (не opaque) дефиниции зависимостей не вынесены: в этом
заголовке они нужны только как типы указателей, полные поля здесь не
referenced.

## Tests

`cargo test`: **8 passed, 0 failed** (6 unit в `src/lib.rs` + 2
интеграционных в `tests/api_callbacks.rs`, 0 doc-tests). Проверены:
C-layout (size 384/шаг 8/offsets поточечно, 32-бит ветка), базовые
алиасы и `qboolean`, `Default` = все `None`, присваивание и вызовы
`pfnInitialize`/`pfnRedraw`/`pfnVoiceStatus`/`pfnFrame`, вложенные
колбэки `pfnTempEntUpdate`, zero-size opaque-типов.

## NEEDS

- Интегратору: dedup всех opaque-placeholder'ов и базовых алиасов выше
  с настоящими определениями скелетного крейта (особое внимание:
  `usercmd_s` уже полностью портирован в батче `usercmd.h`;
  `qboolean` — единый enum-паттерн соседних батчей; `vec3_t` здесь
  `[f32; 3]`, если скелет держит структурный `Vec3` — заменить алиас,
  сигнатуру `pfnClipMoveToEntity` при этом НЕ менять: там decay в `vec_t*`).
- `tempent_s` алиаса `tempent_t` в C-заголовках не найдено — не заведён;
  если появится живой `typedef` в полном определении, добавить алиас.
- Других NEEDS нет: макросов/констант в файле нет, зависимости вне
  указателей не нужны.

## DEDUP wave1E

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml`).

- **Заменено (4 имени + 2 константы)**: `byte` (`u8`), `vec_t` (`f32`) — тождественны канону; `qboolean` — тот же 4-байтный `#[repr(C)]`-enum `False=0`/`True=1`, те же `From<bool>`/`From<qboolean> for bool`. Локальный enum и его `From`-impl'ы удалены. `FALSE`/`TRUE` — канонические `QFALSE`/`QTRUE` под исходными именами (`pub use xtypes::{QFALSE as FALSE, QTRUE as TRUE}`).
- **Оставлено локально (1)**: `vec3_t` — C-массив `[vec_t; 3]` против канонического struct `Vec3{x,y,z}` (сигнатура `pfnClipMoveToEntity` при этом, как и была, идёт через `*const`/`*mut vec_t` — decay сохранён).
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup-W1-B035 cargo test`): lib `test result: ok. 6 passed; 0 failed`, интеграционный `tests/api_callbacks.rs`: `test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out`, doc-tests 0 — итого **8 passed, 0 failed**.
