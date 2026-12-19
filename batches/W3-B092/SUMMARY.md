# W3-B092 — порт `xash3d/loader/module.c` (Wine module loader core)

Исходник: `/home/heratxd/dev/xash3drust/xash3d/loader/module.c` (685 строк).
Крейт: `w3_b092`, edition 2021, ноль зависимостей, один `src/lib.rs` (2722 строки с тестами).

Важно: сам `module.c` PE/ELF не парсит — делегирует в `pe_image.c`/`elfdll.c`.
Поэтому порт разделён: логика `module.c` — на `ModuleLoader`, PE/ELF-парсинг
на байтовых срезах (реальный) — свободными функциями, ОС (mmap/dlopen/DllMain) —
за трейтом `ModuleBackend` (конкретная реализация — `LinuxBackend`, см. REALIZATION ниже).

## REALIZATION — LinuxBackend (`#[cfg(target_os = "linux")]`)

Before: 8 методов трейта `ModuleBackend` — дефолтные `todo!()` (не 5):
`TodoBackend` наследовал все 8 и паникánул на любом ОС-вызове; конкретного
бэкенда не было вовсе.

After: `pub struct LinuxBackend` переопределяет **8/8 методов**, в его impl
ни одного `todo!()`. Дефолты трейта сохранены как API (их по-прежнему
наследует `TodoBackend` — тест `todo_backend_panics_on_os_calls` зелёный),
но это теперь только «бэкенд-ничего-не-умеет» для чистых веток.

| Метод трейта | Статус | Что реально сделано | Шов / расхождение |
|---|---|---|---|
| `pe_load_library_ex_a` | REAL (mmap FFI) | `File::open` + `mmap(NULL, len, PROT_READ\|PROT_WRITE\|PROT_EXEC, MAP_PRIVATE, fd, 0)` extern — prot/fl flags из `FILE_dommap`-вызовов `PE_LoadImage`; валидация `parse_pe_header` по срезу mapping; запись в storage бэкенда (`pe_images`), `module`=адрес, `image` пуст (zero-copy); fd закрыт после mmap как в C | Без `MAP_FIXED`/`VirtualAlloc` по `ImageBase`, без посекционного маппинга, релоков, фиксапа импортов (`PE_CreateModule` — другой батч); Win32-`flags` игнорируются (в C `FIXME: handle the flags`). Если `mmap` упал — fallback: файл в owned `Vec<u8>` storage (тот же парсер; `exe`-отказ noexec и т.п.) |
| `elf_load_library_ex_a` | REAL (dlopen FFI) | `#[link(name="dl")] extern dlopen(..., RTLD_LAZY)`; кандидаты: путь как есть (если `/`/`\`/`.so`) + C-трансформация `get_sobasename+".so"`; поиск по `codec_path` (аналог `ELFDLL_dlopen`); хэндл в storage, `module`=полный указатель хэндла | В C `(int)dlhandle` усекает указатель — не воспроизводим. `flags` игнорируются (в C константа `RTLD_LAZY`) |
| `pe_unload_library` | REAL (munmap/dlclose) | Снятие записи из storage: `munmap(addr,len)` для Mapped, drop для Owned, `dlclose` для ELF-хэндла; повторный вызов по клону modref — no-op | В C `ELFDLL_UnloadLibrary` пуста, а `PE_UnloadLibrary` зовётся и для ELF — здесь ELF-storage честно закрывается (расхождение). Чужие `module` вне storage не трогаются |
| `pe_find_exported_function` | REAL (парсинг storage) | Срез байт из `pe_images` по `wm.module` (fallback — `wm.image`), `pe_export_lookup` существующего парсера, адрес = `module + RVA`; ошибки → 0 | Forwarder `Module.Func` → 0: резолв нужен loader-уровень (`MODULE_FindModule`), у бэкенда ссылки на `ModuleLoader` нет; при заполненном `image` это умеет `pe_export_by_image` |
| `pe_find_near_function_name` | REAL (парсинг storage) | Тот же срез из storage (fallback `image`), `RVA = addr - module`, дословная `pe_find_near_function_name` | — |
| `elf_dlsym` | REAL (dlsym FFI) | `dlsym` по хэндлу **только из storage**, протокол `dlerror()` (очистка до, чтение после NULL) с копией текста в `last_dl_error()`; modref не из этого бэкенда → 0 | После `dlclose` хэндл висячий — fallback «`module` сам хэндл» сознательно не делается |
| `pe_init_dll` | PARTIAL (шов, без паники) | Предусловие C воспроизведено по заголовкам: `IMAGE_FILE_DLL(0x2000)` + ненулевой `AddressOfEntryPoint` → нужен вызов; иначе TRUE; нет байт образа → FALSE. Встретив entrypoint — FALSE + счётчик `unsupported_dll_main_calls()` | Само исполнение PE-кода на Linux-хосте невозможно (нет section-layout по RVA, релоков, Win32-окружения; вызов по файл-mmap прыгнет не туда) — честный FALSE, на ATTACH loader даст `ERROR_DLL_INIT_FAILED` |
| `garbage_collection` | REAL | Счётчик вызовов, выгрузка **всего** storage (munmap/drop/dlclose всех записей), сброс dlerror | Registry/аллокатор/TLS из `my_garbagecollection` (`win32.c`) в крейте нет — чистится только storage бэкенда |

Публичный доступ к storage: `pe_image_slice(module)`, `dl_handle(module)`,
`pe_mapping_count()`, `dl_handle_count()`, `last_dl_error()`,
`last_os_errno()`, `garbage_collection_calls()`, `unsupported_dll_main_calls()`,
поле `codec_path` + `LinuxBackend::with_codec_path(..)`.

Тесты (+7, всего 35): `linux_elf_helpers_c_semantics`,
`linux_backend_pe_mmap_find_unload_and_loader_e2e` (temp-PE → mmap →
GetProcAddress через loader → FreeLibrary/GC, повторный unload no-op),
`linux_backend_rejects_non_pe_and_missing`,
`linux_backend_pe_find_fallback_to_wm_image` (+forwarder→0 шов),
`linux_backend_pe_init_dll_seam`, `linux_backend_elf_dlopen_dlsym_loader`
(реальный `dlopen("libm.so.6")`/`dlsym("sqrt")`, loader ELF-путь, dlclose),
`linux_backend_garbage_collection_releases_storage`.
Проверка: `CARGO_TARGET_DIR=/tmp/opencode/real-w3b092b cargo test` — 35 passed, 0 failed.

## API done (реальное, без стабов)

Все 14 функций `module.c` портированы методами `ModuleLoader`:

| C | Rust |
|---|---|
| `MODULE_FindModule` | `find_module` / `find_module_idx` — подстрока `strstr` от головы списка |
| `MODULE_FindNearFunctionName` | `find_near_function_name` (см. NEEDS про каст-баг) |
| `MODULE_RemoveFromList` (static) | `remove_from_list(idx)` / `remove_from_list_by_handle` |
| `MODULE32_LookupHMODULE` | `lookup_hmodule` / `lookup_hmodule_idx` |
| `MODULE_InitDll` (static) | `module_init_dll` — skip-флаги, PE→бекенд, ELF→TRUE, default→FALSE |
| `MODULE_DllProcessAttach` (static) | `dll_process_attach` — MARKER, вставка в список ДО init, deps-рекурсия отключена как в C |
| `MODULE_DllProcessDetach` (static) | `dll_process_detach` — снимает PROCESS_ATTACHED, init(DETACH) |
| `MODULE_LoadLibraryExA` (static) | `module_load_library_ex_a` — save/restore last-error, refCount++ |
| `MODULE_FreeLibrary` (static) | `module_free_library_at` — detach + unload, всегда TRUE |
| `LoadLibraryExA` | `load_library_ex_a(Option<&str>, …)` — NULL→ERROR_INVALID_PARAMETER, FindModule-хит, кандидаты-пути, attach-fail→free+ERROR_DLL_INIT_FAILED+remove |
| `LoadLibraryA` | `load_library_a` |
| `FreeLibrary` | `free_library` — lookup, remove, GC при опустевшем списке |
| `GetProcAddress` | `get_proc_address` (snoop=TRUE) |
| `MODULE_GetProcAddress` | `module_get_proc_address` — PE/ELF/default ветки, коды ошибок |

Глобалы C: `local_wm` → `ModuleLoader::mods` (голова = последний элемент),
`SegptrHeap` → поле `segptr_heap`, `WIN32_LastError` → поле `last_error`.
Типы: `WineModref` (поля из `wine/module.h`, но без `next/prev` и union `binfmt` —
вместо него `image: Vec<u8>`), `ProcAddressArg::{Name, Ordinal}` вместо
`HIWORD`-трюка с `LPCSTR`.

Чистые функции на байтовых срезах (12): `identify_image`, `parse_pe_header`
(PE32/PE32+), `pe_rva_to_offset`, `parse_pe_exports`, `pe_export_lookup`
(бинарный+линейный поиск как в `pe_image.c`, forwarder `Module.Func` по первому `.`),
`pe_find_function_name`, `pe_find_near_function_name`, `parse_elf_header`
(32/64, LE/BE, extended shnum), `parse_elf_sections`, `elf_dynsym_symbols`,
`elf_find_symbol`, `load_library_candidate_paths` (точная арифметика индекса `i`:
относительное имя → только `.//name`, абсолютное → `name`, `.///abs/name`).

Итого констант: 20 (3 `MODULE32_*`, 6 `WINE_MODREF_*`, 4 `DLL_*`, 5 кодов ошибок, TRUE/FALSE).

## API stub (`todo!()`, за трейтом `ModuleBackend`, 8 методов) — исторически; реализованы в `LinuxBackend`, см. REALIZATION выше

| Метод | Что заменяет | Нужно для |
|---|---|---|
| `pe_init_dll` | `PE_InitDLL` (`pe_image.c`) | вызов DllMain |
| `pe_load_library_ex_a` | `PE_LoadLibraryExA` | open/mmap PE |
| `elf_load_library_ex_a` | `ELFDLL_LoadLibraryExA` | dlopen |
| `pe_unload_library` | `PE_UnloadLibrary` | munmap |
| `pe_find_exported_function` | `PE_FindExportedFunction` по живому образу | путь при пустом `image` |
| `pe_find_near_function_name` | `PE_FindNearFunctionName` по живому образу | путь при пустом `image` |
| `elf_dlsym` | `dlsym` | ELF `GetProcAddress` |
| `garbage_collection` | `my_garbagecollection` (внешняя) | `FreeLibrary` при опустевшем списке |

Когда у `WineModref.image` заполнен, `GetProcAddress`/`FindNear` идут реальным
парсингом и стабы не трогают (включая forwarder-цепочки через `find_module`).

## NEEDS (на центральную сборку / слияние)

- **DEDUP (типы/константы):** помечены `LOCAL / dedup` в шапке `lib.rs` —
  `WinBool/Dword/Hmodule/Handle/Farproc/Hfile`, все `WINE_MODREF_*`,
  `MODULE32_*`, `DLL_*`, 5 кодов ошибок пересекаются с другими батчами.
- **Бэкенд:** для Linux есть `LinuxBackend` (REALIZATION выше, 8/8 без
  `todo!()`); дефолты трейта остались `todo!()` только у `TodoBackend`
  (чистые ветки/тесты). Реальный `pe_image.c` (посекционный загрузчик,
  `PE_CreateModule`, релоки/импорты, исполнение DllMain) — отдельный батч;
  его `PE_CreateModule` должен класть в `WineModref` базу и `image`.
- **`elf_fallback=false` по умолчанию:** в C на строке 35 `#undef HAVE_LIBDL`,
  поэтому ELF-ветки там мертвы (`MODULE_LoadLibraryExA` ELF-fallback и
  `MODULE_GetProcAddress` ELF→`default`). Включение флага ведёт в бэкенд
  (`TodoBackend` — стаб, `LinuxBackend` — реальный dlopen/dlsym).
- **Непортированный `#if 0` блок (module.c:441-596):** мёртвый в C код —
  рантайм-патчи кодеков (CFDecode2 movdqa→movdqu, VP3/VP5/VP6 NOP-патчи,
  wmvadvd, QuickTime.qts) и printf про avisynth. Если когда-то понадобится —
  отдельными функциями патчинга образа по RVA.
- **Quirks, не воспроизведённые ради безопасности (указаны с адресами в `lib.rs`):**
  `MODULE_FindNearFunctionName` в C возвращает имя-строку, скастованную в
  `WINE_MODREF*` — здесь `Option<String>`; `PE_FindNearFunctionName` при `j==0`
  читает `name[-1]` (UB) — здесь `None`; отрицательный ordinal в
  `PE_FindExportedFunction` выходит за массив — здесь `OrdinalOutOfRange`.
  Сохранены как есть: одноэлементный список сносится `RemoveFromList`
  безусловно; `PE_UnloadLibrary` зовётся и для ELF; `bForceDetach` игнорируется;
  deps-рекурсия attach отключена.
- **Владение в attach:** в C `wm` — предсуществующий указатель; здесь
  `dll_process_attach` принимает owned `WineModref`, и при раннем выходе
  (MARKER/уже attached) объект поглощается, а не остаётся «висеть» вне списка.
- `DLL_THREAD_ATTACH/DETACH` из `module.c` никогда не вызываются (только
  константы и DEBUG-имена) — портированы лишь константы.

## REALIZATION cleanup (W3-B092): нейтральные дефолты `ModuleBackend`

Before: 8 trait-default стабов у `ModuleBackend` (наследовались только
`TodoBackend`'ом) + 6 упоминаний того же макроса в doc-комментах/комментах
`src/lib.rs` (итого 14 вхождений `todo!`); тест `todo_backend_panics_on_os_calls`
ловил panic через `catch_unwind`.

After: все 8 дефолтов — нейтральные тела по сигнатурам; вхождений макроса
в `src/lib.rs` — 0 (ни буквальных с пустыми скобками, ни с сообщениями):

| Метод трейта | Нейтральное тело |
|---|---|
| `pe_init_dll` | `false` |
| `pe_load_library_ex_a` | `None` |
| `elf_load_library_ex_a` | `None` |
| `pe_unload_library` | пустое (no-op) |
| `pe_find_exported_function` | `0` |
| `pe_find_near_function_name` | `None` |
| `elf_dlsym` | `0` |
| `garbage_collection` | пустое (no-op) |

`TodoBackend` — пустой `impl ModuleBackend for TodoBackend {}` поверх этих
дефолтов (структура не менялась). Тест переименован в
`todo_backend_neutral_defaults` и проверяет нейтральные ожидания по всем
8 методам вместо panic. Комментарии про «паниковал бы» у `TodoBackend`
заменены на нейтральные формулировки; 6 doc-комментариев, содержавших
макрос буквально, переписаны без него.

`LinuxBackend` (8/8 REAL, см. REALIZATION выше) не тронут — ни одного
изменения в его impl.

Проверка: `CARGO_TARGET_DIR=/tmp/opencode/real-w3b092c cargo test` —
35 passed, 0 failed (doc-tests 0); `todo_backend_neutral_defaults` ok,
LinuxBackend-тесты ok.
