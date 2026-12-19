# W3-B082 — xash3d/loader/com.h (81 строка)

MPlayer-ский COM-эмулятор для loader-а: заголовок без тел и без inline —
только `GUID`, два `extern const GUID`, `GETCLASSOBJECT`, две vtable-пары
(`IUnknown`, `IClassFactory`) и 5 объявлений функций.

## API готово (реально, `src/lib.rs`)

- `GUID` (`#[repr(C)]`: `f1: u32`, `f2/f3: u16`, `f4: [u8; 8]`; 16 байт,
  align 4, `f4` по смещению 8) + `GUID::new` (пословный инициализатор как в C).
  **integrator: dedup** — локальный тип: тот же `GUID` под гвардией
  `GUID_TYPE` живёт в wine-заголовках (`wine/mmreg.h:64-72`, через
  `winnt.h`/`objbase.h`, подключаемые в `win32.c` до `com.h`); layout
  идентичен, при интеграции оставить один.
- `IID_IUnknown` / `IID_IClassFactory` + алиасы `MP_IID_IUnknown` /
  `MP_IID_IClassFactory` (реальные C-имена символов после
  `#define IID_* MP_IID_*`). Значения — из определений `loader/win32.c:3545-3554`:
  `{0,0,0,{c0,00,00,00,00,00,00,46}}` и `{1,0,0,{там же}}`.
- `GETCLASSOBJECT` = `Option<unsafe extern "C" fn(*mut GUID, *const GUID, *mut *mut c_void) -> c_long>`
  (в C без `STDCALL`; `Option` — потому что `RegisterComClass` проверяет `!gcs`).
- `IUnknown { vt: *mut IUnknown_vt }`, `IClassFactory { vt: *mut IClassFactory_vt }`
  и обе vtable-структуры с полями/порядком оригинала (`QueryInterface`/`AddRef`/
  `Release` [+ `CreateInstance`]); в `IClassFactory_vt` первые три `this` —
  `*mut IUnknown`, как в C, не `IClassFactory`. Fn-указатели — `Option<...>`
  (nullable, как принято в старших батчах).
- Объявления `extern "C"` с точными сигнатурами и C-именами:
  `RegisterComClass`/`UnregisterComClass` (`*const GUID`, `GETCLASSOBJECT`) -> `c_int`;
  `CoCreateInstance` (`*mut GUID` — в оригинале не-const!, `*mut IUnknown`,
  `c_long`, `*const GUID`, `*mut *mut c_void`) -> `c_long`;
  `CoTaskMemAlloc(c_ulong) -> *mut c_void`; `CoTaskMemFree(*mut c_void)`.
  `long`/`unsigned long`/`int` — `c_long`/`c_ulong`/`c_int` хоста (LP64).
- `STDCALL` свёрнут в `extern "C"`: на x86_64-Linux `__stdcall__` — no-op,
  обе ветки `#ifdef WIN32_LOADER` дают одну сигнатуру. `#include "config.h"`
  типами в файле не используется (ни одного символа оттуда ком.h не берёт).

## NEEDS

- Тела функций — не в этом файле: `win32.c` (`CoTaskMemAlloc/Free` 3481/3485,
  `Register/UnregisterComClass` 3498/3508 поверх `com_object_table`,
  `CoCreateInstance` 3570). Крейт несёт только декларации: вызовы
  резолвятся линкером после подключения C-`win32.c` или порта этих тел.
- Dedup `GUID` с wine-заголовками loader-а (см. выше) на интеграции.
- Тонка к настоящий 32-битным MS DLL: `STDCALL`, 32-битный `LONG` (=i32)
  против хостового `c_long` (=i64 на LP64) и `ldt_keeper/wrapper` — это
  слой thunk-моста loader-а, здесь не моделируется; на границе нужен
  truncate/extend по правилам вызываемой DLL.
- Проверка компиляции — центральной `cargo test` оркестратора (PASS 1).
