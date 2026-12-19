# W1-B036 — `xash3d/engine/cdll_int.h` → Rust (crate `w1_b036`)

## Файлы
- `Cargo.toml` — package `w1_b036`, edition 2021, ноль зависимостей.
- `src/lib.rs` — порт модуля.
- `tests/port.rs` — интеграционные тесты (13 тестов).
- `SUMMARY.md` — этот файл.

## API
Оригинал (312 строк): интерфейс client-DLL. Перенесено полностью,
порядок полей и сигнатуры — точно как в C (сверено скриптом:
134/134 поля `cl_enginefunc_t` в C-порядке).

- Константы (4): `MAX_ALIAS_NAME`=32 (`usize`, длина массива),
  `SCRINFO_SCREENFLASH`=1, `SCRINFO_STRETCHED`=2,
  `CLDLL_INTERFACE_VERSION`=7 (все три последние — `c_int`).
- Typedef-скаляры: `HSPRITE`=`c_int`; dep-база из
  `const.h`/`xash3d_types.h`: `byte`=`u8`,
  `vec_t`=`c_float`, `vec3_t`=`[f32; 3]` (+ алиас `Vec3`),
  `qboolean`=`c_int` (C++ `typedef int qboolean` / C-enum —
  представление `int` у обоих).
- Callback-typedef'ы: `pfnUserMsgHook`
  (`unsafe extern "C" fn(*const c_char, c_int, *mut c_void) -> c_int`)
  и два анонимных в C: `pfnVoidCallback` (аргумент `pfnAddCommand`),
  `pfnEventCallback` (аргумент `pfnHookEvent`), с SAFETY-доков.
- Структуры (7, все `#[repr(C)]`, + tag-name алиасы `*_s`):
  `cmdalias_t` (`next`/`name[32]`/`value`), `SCREENINFO`
  (5×`c_int` + `charWidths[256]: [c_short; 256]`),
  `client_data_t` (`origin`/`viewangles: vec3_t`, `iWeaponBits`, `fov`),
  `client_sprite_t` (`szName[64]`, `szSprite[64]`, `hspr`, `iRes`, `rc`),
  `client_textmessage_t` (effect, 8 байт цветов, 6×`c_float`, 2 указателя),
  `hud_player_info_t` (указатели, `ping: c_short`, 3×`byte`,
  `topcolor`/`bottomcolor: c_short`, `m_nSteamID: u64`),
  `cl_enginefunc_t` — **134 поля**: 128 fn-указателей
  `Option<unsafe extern "C" fn(…)>` c C-именами + 6 сырых указателей
  под-API (`pTriAPI`, `pEfxAPI`, `pEventAPI`, `pDemoAPI`, `pNetAPI`,
  `pVoiceTweak`). Размер = 134 × размер указателя (1072 байта на 64-bit).
- Маппинг: `int`→`c_int`, `short`→`c_short`,
  `unsigned short`→`c_ushort`, `unsigned int`→`c_uint`,
  `float`→`c_float`, `double`→`c_double`, `char`→`c_char`;
  const-ность указателей сохранена декларативно (`*const`/`*mut`).
  Decay параметров-массивов: `VGui_ViewportPaintBackground(int[4])` →
  `*mut c_int`, `GetPlayerUniqueID(char[16])` → `*mut c_char`
  (C-adjusted параметр — указатель; вызывающему нужен буфер 16 байт).
  Unspecified `()` у `Con_IsVisible`/`VGui_GetPanel` → `()`.
  Variadic `Con_Printf`/`Con_DPrintf`/`Con_NPrintf`/`Con_NXPrintf`
  сохранены как `extern "C" fn(…, …)`.
  SAFETY-контракт (проверка `Some`, валидность/NUL-терминированность
  строк и out-указателей на время вызова, без паник через FFI) —
  в crate-level doc.

## Placeholders (dedup)
- Opaque-заглушки `#[repr(C)] struct { _private: [u8; 0] }`
  (15 шт., помечены `integrator: dedup`, нужны только за указателями):
  `cl_entity_s`, `pmtrace_s`, `model_s`, `cvar_s`, `edict_s`,
  `event_args_s`, `screenfade_s`, `tagPOINT`, `con_nprint_s`,
  `triangleapi_s`, `efx_api_s`, `event_api_s`, `demo_api_s`,
  `net_api_s`, `IVoiceTweak_s`.
- `wrect_t`/`wrect_s` — локальная полная копия из `wrect.h`
  (4×`c_int`), помечена `integrator: dedup`.
- `byte`/`vec_t`/`vec3_t`/`qboolean` — локальные typedef'ы из
  `xash3d_types.h`, помечены `integrator: dedup`.

## Тесты
`cargo test`: **13 passed, 0 failed** (0 unit, 13 интеграционных, 0 doc).
Покрытие: значения 4 констант; размеры скалярных typedef'ов;
layout всех 7 структур (`offset_of!` по ключевым полям, абсолютные
размеры на 64-bit: `SCREENINFO`=532, `client_data_t`=32,
`client_sprite_t`=152, `client_textmessage_t`=56,
`hud_player_info_t`=40, `cmdalias_t`=48, `cl_enginefunc_t`=1072);
`cl_enginefunc_t`: размер 134×ptr, смещения полей-под-API и крайних
полей; `Default` — все колбэки `None`, указатели под-API null;
нулевой размер opaque-заглушек; конструирование структур.

## NEEDS
- Интегратор: заменить 15 opaque dedup-заглушек и локальные
  `wrect_t`/`vec3_t`/`byte`/`qboolean` реальными определениями
  (`com_model.h` → `model_t`, `cl_entity.h` → `cl_entity_s`,
  `pmtrace.h` → `pmtrace_s`, `triangleapi.h` → `triangleapi_t`
  (W1-B031), efx/event/demo/net/voice-тик под-API, `cvar_s`,
  `edict_s`, `event_args_s`, `screenfade_s`, `con_nprint_s`,
  Win32 `tagPOINT`); при этом сигнатуры в `cl_enginefunc_t`
  не менять — все dep-типы встречаются только за указателями.
- Больше ничего: variadic и decay-особенности уже отражены в типах.

## DEDUP wave1E

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml`).

- **Заменено (2 имени)**: `byte` (`u8`), `vec_t` — тождественны канону (локальный `vec_t = c_float`, на LP64 Linux это тот же `f32`, что канонический). Локальные typedef'ы удалены → `pub use xtypes::{byte, vec_t};`.
- **Оставлено локально (3)**: `vec3_t` — C-массив `[vec_t; 3]` против канонического struct `Vec3{x,y,z}`; `Vec3` — алиас этого массива (`= vec3_t`), не struct канона; `qboolean` — плоский алиас `c_int` (любое i32-значение, сигнатуры колбэков `GetPlayerUniqueID`/`pfnSetMouseEnable` ждут int), а не канонический enum — замена на enum молча сменила бы публичный тип сигнатур.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup-W1-B036 cargo test`): lib 0, интеграционный `tests/port.rs`: `test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out`, doc-tests 0 — итого **13 passed, 0 failed**.
