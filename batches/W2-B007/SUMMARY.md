# W2-B007 — `xash3d/engine/physint.h` (115 строк) → Rust (crate `w2_b007`)

## Файлы
- `Cargo.toml` — package `w2_b007`, edition 2021, ноль зависимостей.
- `src/lib.rs` — порт.
- `tests/api.rs` — 8 интеграционных тестов.
- `SUMMARY.md` — этот файл.

## API

### Константы (5, `c_int`)
`SV_PHYSICS_INTERFACE_VERSION`=6, `ADDRESS_OF_AREA`=8,
`SERVER_DEAD`=0, `SERVER_LOADING`=1, `SERVER_ACTIVE`=2.

### Собственные типы (`#[repr(C)]`, C-имена полей сохранены)
- `areanode_s` / алиас `areanode_t`: `axis: c_int` (-1 = leaf), `dist: c_float`,
  `children: [*mut areanode_s; 2]`, `trigger_edicts`/`solid_edicts`/`water_edicts: link_t`.
- `server_physics_api_s` / `server_physics_api_t` — 20 полей в C-порядке:
  19 × `Option<unsafe extern "C" fn(..)>` (`pfnLinkEdict`, `pfnGetServerTime`,
  `pfnGetFrameTime`, `pfnGetModel`, `pfnGetHeadnode`, `pfnServerState`,
  `pfnHost_Error` (variadic), `pfnDrawConsoleString`, `pfnDrawSetTextColor`,
  `pfnDrawConsoleStringLen`, `Con_NPrintf` (variadic), `Con_NXPrintf` (variadic),
  `pfnGetLightStyle`, `pfnUpdateFogSettings`, `pfnGetFilesList`,
  `pfnTraceSurface`, `pfnGetTextureData`, `pfnMemAlloc`, `pfnMemFree`)
  + `pTriAPI: *mut triangleapi_s` (между `pfnHost_Error` и `pfnDrawConsoleString`, как в C).
- `physics_interface_s` / `physics_interface_t` — `version: c_int` + 19 ×
  `Option<unsafe extern "C" fn(..)>` (`SV_CreateEntity`, `SV_PhysicsEntity`,
  `SV_LoadEntities`, `SV_UpdatePlayerBaseVelocity`, `SV_AllowSaveGame`,
  `SV_TriggerTouch`, `SV_CheckFeatures`, `DrawDebugTriangles`,
  `DrawNormalTriangles`, `DrawOrthoTriangles`, `ClipMoveToEntity`,
  `ClipPMoveToEntity`, `SV_EndFrame`, `pfnCreateEntitiesInTransitionList`,
  `pfnCreateEntitiesInRestoreList`, `pfnAllocString`, `pfnMakeString`,
  `pfnGetString`, `pfnRestoreDecal`).

SAFETY-контракт колбэков записан в doc-комментарии модуля: проверка на
`None`/NULL, валидность указателей, variadic-аргументы под формат, `qboolean` ≠ `bool`.

### Макросы → функции
- `struct_from_link::<T>(l: *mut link_s, member_offset: usize) -> *mut T` — порт
  `STRUCT_FROM_LINK(l, t, m)` (unsafe; смещение передаётся вызывающим, напр. через `offset_of!`).
- `edict_from_area(l: *mut link_s) -> *mut edict_s` — порт `EDICT_FROM_AREA(l)`,
  использует `ADDRESS_OF_AREA`=8 (unsafe).

### Зависимые типы — локально, integrator: dedup
- Реальные: `byte = u8`, `qboolean` (`#[repr(C)]` enum, 4 байта, `FALSE`/`TRUE`,
  `From<bool>` туда-обратно), `string_t = c_int` — из `xash3d_types.h`/`const.h`;
  `link_s`/`link_t` (`prev`/`next: *mut link_s`) — из `common/const.h`.
- Opaque (только за указателями, `_private: [u8; 0]`): `edict_s`/`edict_t`,
  `triangleapi_s`, `con_nprint_s`, `msurface_s`, `physent_s`,
  `pmtrace_s`/`pmtrace_t`, `trace_t`, `SAVERESTOREDATA`, `decallist_s` — всего 9 struct'ов.

Vec3/`vec3_t` не нужен: в файле все векторы — `const float *`/`float *`
(`pfnTraceSurface`, `ClipMoveToEntity`, `ClipPMoveToEntity`), сохранены как
`*const c_float`/`*mut c_float`.

## Тесты
`cargo test`: **8 passed, 0 failed** (0 unit, 8 интеграционных, 0 doc), без warnings.
Проверено: значения констант; layout `link_t`/`areanode_t` (72 байта на 64-бит:
axis@0, dist@4, children@8); size/offset'ы обеих interface-struct (20 указателей
каждая, ключевые поля по C-порядку); назначение и вызов реальных dummy-колбэков
(в т.ч. `pfnRestoreDecal` с `TRUE`/`FALSE`); roundtrip `edict_from_area`/
`struct_from_link` на контейнере с раскладкой `edict_t` (area@8).

## NEEDS
- integrator: dedup — `byte`, `qboolean`, `string_t`, `link_s`/`link_t` свести с каноническими;
  opaque `edict_s`, `triangleapi_s`, `con_nprint_s`, `msurface_s`, `physent_s`,
  `pmtrace_s`, `trace_t`, `SAVERESTOREDATA`, `decallist_s` заменить на реальные типы
  (особенно `trace_t` из `common/const.h` и `edict_s` из `engine/edict.h`).
- Поведение не портировалось (в хедере только интерфейс) — реализаций колбэков нет, только типы.
