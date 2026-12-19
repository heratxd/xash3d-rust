# W1-B028 — `xash3d/common/render_api.h` (262 строки) → Rust (crate `w1_b028`)

Пакет `w1_b028`, edition 2021, ноль зависимостей. Все правки — только внутри `batches/W1-B028/`.

## API

### Константы (68)
- `CL_RENDER_INTERFACE_VERSION = 35`, `MAX_STUDIO_DECALS = 4096`.
- `PARM_*` — 30 штук: `PARM_TEX_*` 1..=14, `PARM_WORLD_VERSION`..`PARM_REBUILD_GAMMA` 16..=31 (15 — reserved в C, отсутствует и в Rust).
- Skybox (anonymous C enum → `c_int`-константы): `SKYBOX_RIGHT`..`SKYBOX_DOWN` = 0..=5 (6 шт.).
- `texType_t` — `#[repr(C)]`-enum, 15 вариантов `TEX_INVALID`=0 .. `TEX_DEPTHMAP`=14, `#[default] TEX_INVALID`.
- `texFlags_t` — в C битмаска, поэтому `pub type texFlags_t = c_int` + 28 констант `TF_*` (`1<<0`..`1<<23`, бит 24 пропущен, далее `TF_ALPHACONTRAST=1<<25`, `TF_FLOAT=1<<26`, `TF_NOCOMPARE=1<<27`, `TF_FLOATDATA=1<<28`). Комбинации флагов представимы, ABI `int` сохранён.

### Структуры файла (4 + алиасы)
- `modelstate_t`/`modelstate_s` — `#[repr(C)]`, 12 байт (комментарий «12 bytes here» в C соблюдён): `sequence/frame: i16`, `blending: [u8;2]`, `controller: [u8;4]`, `body/skin: u8`.
- `decallist_t`/`decallist_s` — `#[repr(C)]`, 108 байт: `position: vec3_t`, `name: [c_char;64]`, `entityIndex: i16`, `depth/flags: u8`, `scale: f32`, `impactPlaneNormal: vec3_t`, `studio_state: modelstate_t`.
- `render_api_t`/`render_api_s` — `#[repr(C)]`, **55 полей**, порядок и сигнатуры точно как в C (проверено скриптом: порядок == C). Каждое поле — `Option<unsafe extern "C" fn(..)>` (`None` == C `NULL`, размер указателя сохранён; на 64 бита структура = 440 байт). Секции: Get renderer info (8), Set renderer info (4), Texture tools (8), Decals (3), AVIkit (7), glState (12, включая `GL_Reserved0..3`), Misc (13, включая `pfnMemAlloc/pfnMemFree/pfnGetFilesList` в самом конце — «only add to the end, version frozen at 35»).
- `render_interface_t`/`render_interface_s` — `#[repr(C)]`: `version: c_int` + **9 полей**-колбэков (`GL_RenderFrame`, `GL_BuildLightmaps`, `GL_OrthoBounds`, `R_StudioDecalShoot`, `R_CreateStudioDecalList`, `R_ClearStudioDecals`, `R_SpeedsMessage`, `R_DrawCubemapView`, `Mod_ProcessUserData`), тоже `Option<unsafe extern "C" fn(..)>` (на 64 бита = 80 байт).

### Variadic
`Host_Error: Option<unsafe extern "C" fn(*const c_char, ...)>` — тип variadic-указателя в стабильном Rust допустим; определять variadic-`extern "C" fn` нельзя (unstable `c_variadic`), поэтому fake в тестах не пишется — тип/offset поля проверены, вызов с аргументами — контракт вызывающего (документировано в SAFETY).

### SAFETY (кратко)
Вызывающий обязан проверять `Some(..)` перед вызовом и соблюдать C-контракты указателей (валидные C-строки, не-null буферы нужного объёма и т.д.); вызываемая сторона — C ABI. Полный текст — в doc-комментариях `src/lib.rs`.

## Placeholders / dep-типы (local minimal, integrator: dedup)

Полные-малые, инлайн из соседних заголовков (помечены `integrator: dedup`):
- `byte = u8`, `vec3_t = [f32; 3]`, `qboolean` (`#[repr(C)]`-enum `False=0/True=1` + `FALSE/TRUE`, `From<bool>` в обе стороны) — из `xash3d_types.h`;
- `color24 { r, g, b: u8 }` — из `const.h` (нужен только для `dlight_t`);
- `lightstyle_t` (1296 байт) — из `lightstyle.h`, полный;
- `dlight_t` (40 байт) — из `dlight.h`, полный.

Opaque-заглушки `[u8; 0]`, только за указателями в сигнатурах (10 типов):
`beam_s`/`BEAM`, `particle_s`/`particle_t` (typedef'ы из самого файла), `cl_entity_s`, `model_s`, `efrag_s`, `decal_s`, `msurface_s`, `mstudiotex_s`, `ref_overview_s`, `ref_params_s`. Реальные определения — у владельцев; при интеграции заменить dedup-ом.

Не портированы: function-like макросы `SURF_INFO(surf, mod)` / `INFO_SURF(surf, mod)` — требуют полных `mextrasurf_t`/`model_s` с полями `cache.data`/`surfaces` из `com_model.h` (не opaque); include-guard.

## NEEDS
- Интегратору: dedup opaque-типов и базовых типов (`byte`, `vec3_t`, `qboolean`, `color24`, `lightstyle_t`, `dlight_t`) с владельческими заголовками/скелетом.
- Если понадобятся `SURF_INFO/INFO_SURF` — портировать вместе с `com_model.h` (`model_s`/`mextrasurf_t`).

## Тесты
`cargo test` — **зелёно: 11 passed, 0 failed** (0 unit, 11 интеграционных в `tests/api.rs`, 0 doc). Покрыто: все значения `PARM_*`/`SKYBOX_*`/`TEX_*`/`TF_*` (включая пропуск бита 24 и 15-го PARM), layout/offset'ы `modelstate_t` (12), `decallist_t` (108), `lightstyle_t` (1296), `dlight_t` (40), `render_api_t` (55 указателей, spot-offset'ы первого/последнего), `render_interface_t` (version + 9), вызовы через `Some`-указатели (включая тройные указатели `GetBeamChains` и `NULL`-возвращающие studio/overview).

## DEDUP wave1E

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml`).

- **Заменено (2 имени + 2 константы)**: `byte` (`u8`) — тождественен канону; `qboolean` — тот же 4-байтный `#[repr(C)]`-enum `False=0`/`True=1`, `Default=False`, те же `From<bool>`/`From<qboolean> for bool`. Локальный enum, константы и `From`-impl'ы удалены; `FALSE`/`TRUE` сохранены как алиасы канонических `QFALSE`/`QTRUE` (`pub use xtypes::{QFALSE as FALSE, QTRUE as TRUE}`).
- **Оставлено локально (2)**: `vec3_t` — C-массив `[f32; 3]` против канонического struct `Vec3{x,y,z}` (поля `dlight_t.origin`/`decallist_t.position` инициализируются `[0.0; 3]`); `color24` — именованная struct `{r,g,b: u8}` против плоского алиаса `[u8; 3]` канона (доступ по полям `.r/.g/.b` в layout-тестах).
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup-W1-B028 cargo test`): lib 0, интеграционный `tests/api.rs`: `test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out`, doc-tests 0 — итого **11 passed, 0 failed**.
