# W1-B038 — eiface.h → Rust standalone

Источник: `xash3d/engine/eiface.h` (503 строки).
Крейт: `batches/W1-B038/`, пакет `w1_b038`, edition 2021, ZERO deps.
Проверка: `cargo test` зелёный (inline-тесты в `src/lib.rs` + `tests/api_layout.rs`).

## API (портировано точно, `#[repr(C)]`)

- Константы (11): `INTERFACE_VERSION=140` (ветка `!HLDEMO_BUILD`),
  `NEW_DLL_FUNCTIONS_VERSION=1`, `MAX_LEVEL_CONNECTIONS=16`,
  `FENTTABLE_PLAYER/REMOVED/MOVEABLE/GLOBAL` (`0x8000_0000`/`0x4000_0000`/
  `0x2000_0000`/`0x1000_0000`, тип `u32` — бит-паттерн `flags`),
  `FTYPEDESC_GLOBAL/SAVE/KEY/FUNCTIONTABLE` (`0x0001/2/4/8`, тип `i16` = поле `flags`).
- Enum'ы (4, `#[repr(i32)]`, C enum = int): `ALERT_TYPE` (at_notice..at_logged, 0..5),
  `PRINT_TYPE` (0..2), `FORCE_TYPE` (0..3), `FIELDTYPE`/`_fieldtypes` (FIELD_FLOAT..FIELD_TYPECOUNT, 0..18).
- Структуры (10): `TraceResult` (10 полей), `CDStatus` (8), `enginefuncs_t`/`enginefuncs_s`
  (**158** полей), `KeyValueData`/`KeyValueData_s` (4), `LEVELLIST` (4), `ENTITYTABLE` (6),
  `SAVERESTOREDATA`/`saverestore_s` (17), `TYPEDESCRIPTION` (5),
  `DLL_FUNCTIONS` (**50** полей), `NEW_DLL_FUNCTIONS` (5).
  Итого function-pointer полей: 158 + 50 + 5 = **213**, все `Option<unsafe extern "C" fn(..)>`
  с точными сигнатурами C; `None` = NULL. На LP64 размеры таблиц: 1264 / 400 / 40 байт,
  проверено `offset_of!` в тестах (первое/среднее/последнее поля).
- Typedef'ы (4): `CRC32_t = c_ulong` (unsigned long), `NEW_DLL_FUNCTIONS_FN`,
  `APIFUNCTION`, `APIFUNCTION2` — прямые `unsafe extern "C" fn(..) -> i32`.
- Variadic: `pfnClientCommand`, `pfnAlertMessage`, `pfnEngineFprintf` — настоящие
  FFI `fn(..., ...)`; вложенные колбэки `pfnDeltaAddEncoder`/`pfnAddServerCommand` —
  `Option<unsafe extern "C" fn(..)>` параметром.
- Externs (2): `gEntityInterface`, `gNewDLLFunctions` — `pub static mut` с
  `EMPTY`=все `None` (см. Placeholders).
- LAYOUT-нюансы C сохранены: `pfnCreateBaseline` параметры `vec3_t` по значению
  после array-to-pointer adjustment — `*mut f32`; `pfnClientConnect` буфер
  `szRejectReason[128]` — `*mut c_char`; `long` — `c_long`, `unsigned long` — `c_ulong`,
  `char` — `c_char`, `short` — `i16`.
- SAFETY-договоры: все вызовы `Some(f)` — `unsafe`, контракты (non-null/живые указатели,
  NUL-строки, out-параметры, engine-owned возвращаемые строки, nullable-исключения)
  задокументированы в доккомментариях крейта и таблиц.

## Dedup-зависимости (локально минимально, помечены `integrator: dedup`)

- Полные: `byte=u8`, `vec_t=f32`, `Vec3{x,y,z:f32}` + `pub type vec3_t = Vec3`
  (12 байт, align 4, `From<[f32;3]>` обе стороны), `string_t=i32`,
  `qboolean` (`#[repr(i32)]` enum False/True + `FALSE`/`TRUE` + `From<bool>`).
- Opaque (только указатели, `_opaque: ()`): `edict_s`/`edict_t`, `entvars_s`/`entvars_t`,
  `cvar_s`/`cvar_t`, `delta_s`, `entity_state_s`/`entity_state_t`,
  `customization_s`/`customization_t`, `playermove_s`, `clientdata_s`,
  `weapon_data_s`/`weapon_data_t`, `usercmd_s`, `netadr_s`/`netadr_t`, `FILE` (stdio).

## Placeholders

- Opaque-типы выше (12 структурных имён): полные определения не портированы,
  в этом заголовке они нужны только указателями; размер/align placeholder'а — 0/1,
  по значению ни один из них в сигнатурах eiface.h не передаётся.
- `gEntityInterface` / `gNewDLLFunctions`: standalone-определения нулями вместо
  настоящих extern-символов движка (иначе тесты не слинкуются без движка).
- Не портированы: `#define DLLEXPORT` (__stdcall на _WIN32 — нужен cfg/вызовы по месту),
  ветка `HLDEMO_BUILD` (`INTERFACE_VERSION=001`), макросы `_FIELD`/`DEFINE_FIELD`/
  `DEFINE_ARRAY`/`DEFINE_ENTITY_FIELD`/`DEFINE_ENTITY_GLOBAL_FIELD`/`DEFINE_GLOBAL_FIELD`,
  `offsetof`, `ARRAYSIZE` (в Rust — `core::mem::offset_of!` и статические таблицы
  `TYPEDESCRIPTION` собирает интегратор), include guard.
- Реализаций функций нет и не должно быть: заголовок — только интерфейс.

## NEEDS (интегратору)

- Dedup opaque-типов с настоящими определениями: `edict_t`/`entvars_t` (progdefs.h),
  `cvar_t` (cvardef.h), `delta_s`, `entity_state_s`, `customization_t`,
  `playermove_s`, `clientdata_s`, `weapon_data_s` (weaponinfo.h), `usercmd_s`,
  `netadr_t` (netadr.h), `FILE` (libc stdio), `Vec3`/`qboolean`/`byte`/`string_t` — с общ. типами скелета.
- Заменить статические placeholder'ы `gEntityInterface`/`gNewDLLFunctions` на
  настоящие extern-символы движка/game DLL при линковке.
- Проверить на 32-bit/Windows: `c_long`/`c_ulong`/`c_char` разрядность и знаковость,
  `DLLEXPORT`/stdcall на Win32 x86, `qboolean` enum vs инт в C++-сборке.
- Помнить заморозку ABI: новые функции — только в конец `enginefuncs_t`
  (комментарий в C: INTERFACE_VERSION frozen), `DLL_FUNCTIONS` — аналогично.

## DEDUP wave1E

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml`).

- **Заменено (6 имён + 2 константы)**: `byte` (`u8`), `vec_t` (`f32`), `string_t` (`i32`) — тождественны канону; `Vec3` — тот же `#[repr(C)] Vec3{x,y,z: f32}` с `new()` и `From<[f32; 3]>` в обе стороны (у канона это уже есть), `vec3_t = Vec3`; `qboolean` — тот же enum `False=0`/`True=1` (4 байта, `Default=False`, `From<bool>`↔`From<qboolean> for bool`), локальный `#[repr(i32)]` нормализован к каноническому `#[repr(C)]` (размер прежний — `size_of::<qboolean>() == 4` покрыт тестами). Локальные определения и impl'ы удалены, `FALSE`/`TRUE` — `QFALSE`/`QTRUE` под исходными именами.
- **Оставлено локально**: нет (не-канонические opaque-типы не тронуты — их в xtypes нет).
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup-W1-B038 cargo test`): lib `test result: ok. 6 passed; 0 failed`, интеграционный `tests/api_layout.rs`: `test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out`, doc-tests 0 — итого **8 passed, 0 failed**.
