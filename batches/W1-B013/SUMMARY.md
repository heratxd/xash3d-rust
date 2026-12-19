# W1-B013 — `xash3d/common/event_api.h` → Rust (standalone `w1_b013`)

## API
- **1 константа**: `EVENT_API_VERSION: c_int = 1`.
- **1 структура** `event_api_t` (`#[repr(C)]`, alias `event_api_s = event_api_t`):
  поле `version: c_int` + **26 function-pointer полей** — 21 из
  Valve-оригинала (`EV_PlaySound` … `EV_KillEvents`) + 5 Xash3D extension
  (`EV_IndexForEvent`, `EV_EventForIndex`, `EV_PlayerTraceExt`,
  `EV_SoundForIndex`, `EV_TraceSurface`). Порядок/типы/const-ness как в C.
- Каждый fn-pointer → `Option<unsafe extern "C" fn(...)>` (nullable в C);
  nested-callback `pfnIgnore` в `EV_PlayerTraceExt` — тоже `Option<...>`.
  SAFETY-требования к вызывающему — в doc-комментарии модуля.
- Маппинг: `int→c_int`, `float→c_float`, `unsigned short→c_ushort`,
  `const char*→*const c_char`, `float*→*mut c_float`.
- **4 opaque dep-типа** (+ `_t`-alias к каждому): `pmtrace_s`,
  `physent_s`, `edict_s`, `msurface_s` — нужны только за указателями.
- Итого публичных items: 11 (1 const, 5 struct, 5 type alias);
  полей структуры: 27.

## Placeholders
- `pmtrace_s`, `physent_s`, `edict_s`, `msurface_s` — локальные
  минимальные `#[repr(C)]`-заглушки с `_private: [u8; 0]`
  (помечены `integrator: dedup`); полные определения — в владельческих
  заголовках (`pmtrace.h`, `pm_defs.h` physent, `const.h` edict и т.д.).
- `PartialEq` для `event_api_t` не выведен (сравнение fn-указателей
  бессмысленно — `unpredictable_function_pointer_comparisons`).

## Tests
- `cargo test`: **5 passed, 0 failed** (0 unit, 5 integration в
  `tests/api.rs`, 0 doc).
- Проверено: константа, `Default` (version=0, все 26 полей `None`),
  layout 64-bit (size=216, offsets version=0/PlaySound=8/KillEvents=168/
  IndexForEvent=176/PlayerTraceExt=192/TraceSurface=208) и 32-bit ветка,
  назначение+вызов колбэков incl. nested `pfnIgnore`.
- C-layout сверен `cc` против оригинального заголовка: size=216,
  те же оффсеты — совпадает.

## NEEDS (integrator)
- Dedup opaque-заглушек `pmtrace_s/physent_s/edict_s/msurface_s`
  (+ `_t`-aliases) с владельческими модулями; подменить реальные типы
  без изменения сигнатур полей здесь.
- Решить, оставлять ли nested `pfnIgnore` как `Option<...>` (сейчас так,
  как nullable в C) при интеграции с `playermove`-аналогией (W0-B020).
- Вызывающие места обязаны следовать SAFETY из модуля: проверка `Some`,
  валидные C-строки/векторы на время вызова.
