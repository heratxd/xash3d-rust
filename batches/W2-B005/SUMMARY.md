# W2-B005 — `xash3d/engine/menu_int.h` → Rust (crate `w2_b005`)

Источник: `xash3d/engine/menu_int.h` (204 строки, интерфейс engine ↔ menu).

## Файлы
- `Cargo.toml` — package `w2_b005`, edition 2021, ноль зависимостей.
- `src/lib.rs` — порт модуля.
- `tests/menu_int.rs` — интеграционные тесты.
- `SUMMARY.md` — этот файл.

## API

| Сущность (C) | Rust | Примечания |
|---|---|---|
| `typedef int HIMAGE` | `pub type HIMAGE = c_int` | |
| `PIC_NEAREST / PIC_KEEP_RGBDATA / PIC_NOFLIP_TGA / PIC_KEEP_8BIT` | `pub const …: u32 = 1<<0..3` | 4 константы |
| `ui_globalvars_t` (10 полей) | `pub struct ui_globalvars_t` (`#[repr(C)]`) | size 160: `time` f32 @0, `frametime` @4, `scrWidth` @8, `scrHeight` @12, `maxClients` @16, `developer` @20, `demoplayback` @24, `demorecording` @28, `demoname: [c_char;64]` @32, `maptitle: [c_char;64]` @96 |
| `ui_enginefuncs_t` (81 поле) | `pub struct ui_enginefuncs_t` (`#[repr(C)]`) | все поля `Option<unsafe extern "C" fn(…)>` в исходном порядке; size = 81×указатель |
| `ui_textfuncs_t` (4 поля) | `pub struct ui_textfuncs_t` (`#[repr(C)]`) | size = 4×указатель |
| `UI_FUNCTIONS` (16 полей, анонимная struct в C) | `pub struct UI_FUNCTIONS` (`#[repr(C)]`) | size = 16×указатель |
| `MENUAPI` | `pub type MENUAPI = unsafe extern "C" fn(*mut UI_FUNCTIONS, *mut ui_enginefuncs_t, *mut ui_globalvars_t) -> c_int` | |
| `UITEXTAPI` | `pub type UITEXTAPI = unsafe extern "C" fn(*mut ui_textfuncs_t) -> c_int` | |
| `ADDTOUCHBUTTONTOLIST` | `pub type ADDTOUCHBUTTONTOLIST = unsafe extern "C" fn(*const c_char, *const c_char, *const c_char, *mut c_uchar, c_int)` | |
| `PLATFORM_UPDATE_PAGE`, `GENERIC_UPDATE_PAGE` | `pub const …: &str` + удобные `…_C: &[u8]` с NUL (не из C) | |

- Имена типов/полей сохранены как в C (`pfnPIC_Load`, `Con_Printf`,
  `scrWidth`, …; crate-level `#![allow(non_snake_case, non_camel_case_types)]`).
  Дополнительно: CamelCase-алиасы (`UiGlobalvars` и т.п.) и алиасы на
  C-теги структур (`ui_globalvars_s`, `wrect_s`, …).
- SAFETY (документация крейта и каждой таблицы): вызов колбэков —
  `unsafe`; `None` = NULL в C; вызывающий гарантирует сигнатуру,
  валидность/живучесть всех указателей и NUL-терминированность строк,
  для вариадиков (`Con_Printf`, `Con_DPrintf`, `Con_NPrintf`,
  `Con_NXPrintf`, `pfnHostError`) — соответствие аргументов формату.
- Подпись `pfnAddCommand`: вложенный `void (*)(void)` → `Option<unsafe extern "C" fn()>`.
- `long` → `c_long`, `size_t` → `usize`, `byte*` → `*mut byte`,
  `GAMEINFO**` → `*mut *mut GAMEINFO`, `char**` → `*mut *mut c_char`.
- `Default`: таблицы — все `None`; `GAMEINFO`/`ui_globalvars_t` — ручной
  C zero-init (`core::mem::zeroed`, массивы >32 не реализуют `Default` в derive).
  У таблиц нет `PartialEq` (предупреждения про сравнения fn-указателей).
- `unsafe` в самом порте — только из-за fn-указателей/`zeroed`-Default
  (см. выше); собственной логики нет.

## Зависимости / dedup (локально, integrator: dedup)

Полные определения (layout сверен тестами):
- `byte = u8` — `common/xash3d_types.h`.
- `wrect_t` — `common/wrect.h` (size 16).
- `cvar_t` — `common/cvardef.h` (`name/string/flags/value/next`).
- `GAMEINFO` — `common/gameinfo.h` (size 980; поле `type` — `r#type`).
- `netadrtype_t` + `netadr_t` — `common/netadr.h` (size 20; передаётся
  по значению в `pfnClientJoin`/`pfnAddServerToList`, layout критичен;
  поле `type` — `r#type`).
- `con_nprint_t` — `common/con_nprint.h` (size 20).

## Placeholders (opaque, НЕ настоящие определения)

- `cl_entity_s` (+ алиас `cl_entity_t`) — `common/cl_entity.h`.
- `ref_params_s` (+ алиас `ref_params_t`) — `common/ref_params.h`.

В `menu_int.h` встречаются только за указателями (`cl_entity_s*`,
`const ref_params_s*`), поэтому оставлены `#[repr(C)]`-заглушками
`{ _private: [u8; 0] }`: размер 0, полям НЕ соответствует C.
Годятся только как типы указателей в сигнатурах таблиц.
Integrator: заменить на полные определения из своих батчей.

## Тесты

`cargo test`: **11 passed, 0 failed** (0 unit, 11 интеграционных, 0 doc):
- константы `PIC_*`/страниц, `HIMAGE`/`byte`;
- layout `ui_globalvars_t` (все offset, size 160), `wrect_t`, `netadr_t`
  (+ значения `NA_*`), `GAMEINFO` (все offset, size 980), `con_nprint_t`,
  `cvar_t` (cfg 64-bit);
- размеры таблиц = число полей × указатель и offset первого/последнего
  полей (`ui_enginefuncs_t` 81, `ui_textfuncs_t` 4, `UI_FUNCTIONS` 16);
- `Default` таблиц = все `None`;
- вызовы dummy-колбэков через таблицы и алиасы `MENUAPI`/`UITEXTAPI`/
  `ADDTOUCHBUTTONTOLIST`.

Порядок/имена полей `ui_enginefuncs_t` дополнительно сверены скриптом
с C-заголовком (81/81, точная последовательность; nested `(*function)`
в `pfnAddCommand` — параметр, не поле). Вариадик в тесте: стабильный
Rust не позволяет *определять* C-variadic функции (unstable #44930) —
dummy сделан transmute обычного fn-указателя в variadic-тип поля.

## NEEDS

- **integrator: dedup** — `byte`, `wrect_t`, `cvar_t`, `GAMEINFO`,
  `netadrtype_t`/`netadr_t`, `con_nprint_t` против основных определений
  в скелете; оставить один источник (здесь локальные копии полные).
- **integrator: dedup** — заменить opaque `cl_entity_s`, `ref_params_s`
  полными определениями из их батчей.
- Замечание: `c_long` в `pfnPIC_Load`/`pfnRandomLong` — платформенный
  (`long` в C; LP64 = i64 на Linux x86_64), как в оригинале.
