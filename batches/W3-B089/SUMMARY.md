# W3-B089 — xash3d/loader/loader.c + loader.h

Источник: `/home/heratxd/dev/xash3drust/xash3d/loader/loader.c` (62 строки) + `loader.h` (36 строк). Wine loader entry (MPlayer heritage): тонкие `__cdecl`->`__stdcall` обёртки над WinAPI с printf-логом.

Файлов: 3 (`Cargo.toml`, `src/lib.rs`, `SUMMARY.md`). Зависимостей: 0 (edition 2021).

## REALIZATION (Linux-бэкенд, поверх PASS 1)

Before: 9 методов трейта — паники-заглушки; 10 тестов (только фейк).
After: **0 заглушек** (grep по батчу пуст), 17 тестов зелёные (10 старых + 7 новых); дефолты трейта — WinAPI-ошибки (NULL/FALSE/0, profile-int -> default, profile-string -> копия def_val), не паники.

Конкретный `LinuxWineLoaderBackend` (в `src/lib.rs`, рядом с трейтом):

- `LoadLibraryA`/`GetProcAddress`/`FreeLibrary` — настоящий libc `dlopen(RTLD_NOW)`/`dlsym`/`dlclose` через FFI `extern "C"` (модуль `native_dl`, паттерн W3-B081, крейтов 0). Имя либы — как есть (soname/путь ELF, напр. `libm.so.6`); NULL-хэндл в GetProcAddress = `RTLD_DEFAULT`. Ошибка dlopen сохраняется в `last_error()` (текст `dlerror`).
- Реестр модулей (аналог `local_wm`): `HashMap<handle, Box<WineModRef>>` + вторичный ключ `base -> handle` (Linux: база из `dlinfo(RTLD_DI_LINKMAP)->l_addr`). `MODULE32_LookupHMODULE` ищет по реестру (хэндл или база), произвольные указатели не разыменовываются — честный NULL/FALSE вместо краша.
- `PE_FindFunctionName`: своего PE-парсера в батче нет (pe_image.c — другой батч, код не копировался) — реализован через `dladdr`: имя только при точном `dli_saddr == func` (как точный поиск по экспортам) и совпадении `dli_fbase` с базой зарегистрированного модуля. Нюанс: для IFUNC glibc `dli_sname` называет реализацию (`sin` -> `sinf64...`).
- Profile — настоящий INI-файл: `[app] key=value`, сравнение без регистра, `;`-комментарии; Write обновляет строку на месте / вставляет в секцию / дописывает секцию, возвращает 1 (битые имена/ошибки IO -> 0). Отличие от loader/win32.c: там Wine-хак через реестр `Software\IniFileMapping` (registry.c, другой батч) — здесь файловый разбор по WinAPI-семантике. Int — `atoi` как в оригинале.
- `LoadStringA` — шов: PE-ресурсы живут в resource.c (другой батч), Linux-бэкенд возвращает 0, буфер не тронут. Дефолт трейта — тоже 0.
- Не-Unix: load/getproc/free/lookup/pe_find возвращают NULL/FALSE/0 (INI-профиль работает везде, он чистый Rust).
- Smoke (Linux-тесты): dlopen libm -> dlsym `sin` -> lookup modref -> dladdr-имя начинается с `sin`; чужой модуль (libc) -> NULL; lookup по базе; несуществующая либа -> NULL + непустой `last_error`; INI write/read/update/case-insensitive.

## API done (REAL, pure logic)

Все 6 функций `loader.c` портированы дословно (точные лог-строки, включая опечатку `Loader_GetProcAdderss`; `dbg_printf` — только при `debug_assertions`, как `#ifdef DEBUG`):

- `Loader_LoadLibrary<B>(backend, name: &CStr) -> *mut c_void` — `println!` + делегирование.
- `Loader_GetProcAddress<B>(backend, hndl, name) -> *mut c_void` — dbg-log + делегирование.
- `Loader_FreeLibrary<B>(backend, hndl)` — `println!` + делегирование (BOOL отброшен, как в C).
- `Loader_GetDllHandle<B>(backend, hndl) -> *mut WineModRef` — dbg-log + lookup.
- `Loader_GetFuncName<B>(backend, hndl, func) -> *const c_char` — ветвление: lookup NULL => NULL без вызова find; иначе `PE_FindFunctionName`.
- `Loader_GetFuncName_int<B>(backend, wm, func) -> *const c_char` — без lookup и без NULL-check: всегда find, `printf` результата (`%p` = `func`), возврат. NULL-результат печатается как `(null)` (helper `cstr_or_null`, как glibc `%s`).

Декларации из `loader.h` (определения — в `win32.c`/`resource.c`, чужие батчи; здесь только делегирующие обёртки за трейтом):

- `GetPrivateProfileIntA_<B>(backend, appname, keyname, default_value: INT, filename) -> UINT`
- `GetPrivateProfileStringA_<B>(backend, appname, keyname, def_val, dest: LPSTR, len: UINT, filename) -> INT`
- `WritePrivateProfileStringA_<B>(backend, appname, keyname, string, filename) -> INT`
- `LoadStringA<B>(backend, instance: HINSTANCE, resource_id: UINT, buffer: LPSTR, buflen: INT) -> INT`
- `local_wm: static mut *mut ModRefList` — только объявление `extern modref_list*` (инициализация NULL, определение в module.c — другой батч).

## Stub (trait `WineLoaderBackend`, исходное состояние PASS 1; см. REALIZATION выше)

9 OS/Wine-методов, реальную привязку пишет интегратор (PASS 2):

1. `load_library_a` — `LoadLibraryA`
2. `get_proc_address` — `GetProcAddress`
3. `free_library` — `FreeLibrary`
4. `lookup_hmodule` — `MODULE32_LookupHMODULE` (wine/module.c)
5. `pe_find_function_name` — `PE_FindFunctionName` (wine/pe_image.c)
6. `get_private_profile_int_a` — определение в win32.c (другой батч)
7. `get_private_profile_string_a` — win32.c
8. `write_private_profile_string_a` — win32.c
9. `load_string_a` — resource.c

## Типы (dedup, минимальные)

- `INT=i32`, `UINT=u32`, `HINSTANCE`/`HMODULE`=`*mut c_void`, `LPSTR=*mut c_char`, `LPCSTR=*const c_char` — dedup with windef.h.
- `WineModRef { module: HMODULE }` (`#[repr(C)]`, `new()`) — dedup with wine/module.h `WINE_MODREF`: минимальное подмножество, в loader.c структура — непрозрачный токен для `PE_FindFunctionName`.
- `ModRefList { wm, next, prev }` (`#[repr(C)]`) — dedup with wine/module.h `modref_list`, порядок/типы полей как в C.

## NEEDS

- Интегратор: реализовать `WineLoaderBackend` поверх Wine (stdcall-граница при олицетворении оригинальных DLL-вызовов не моделируется — `WINAPI` снят).
- Dedup при центральной склейке: `INT/UINT/HINSTANCE/HMODULE/LPSTR/LPCSTR`, `WineModRef`, `ModRefList` заменить каноническими из wine/единых типов; `local_wm` склеить с определением из module.c (здесь только `extern`-объявление).
- `GetPrivateProfile*`/`LoadStringA`: реализации — батчи win32.c/resource.c; при склейке не дублировать сигнатуры.

## Проверка

PASS 1: 10 unit-тестов с фейковым бэкендом (делегирование всех обёрток, NULL-ветка `Loader_GetFuncName` без вызова find, безусловный `Loader_GetFuncName_int`, `(null)`-печать, запись в dest-буфер profile-string, `local_wm == NULL`, поля `ModRefList`).

REALIZATION: `CARGO_TARGET_DIR=/tmp/opencode/real-w3b089 cargo test` — **17 passed, 0 failed** (10 старых + дефолты-шов, dlopen/dlsym/dladdr roundtrip на libm, чужой модуль, lookup по базе, битые указатели без краша, LoadString шов, INI roundtrip). Артефакты сборки — только в `/tmp/opencode/real-w3b089`, в батче не остаются.
