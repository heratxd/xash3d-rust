# W2-B050 — `xash3d/engine/common/library.c/.h` → Rust (REALIZATION PASS)

## REALIZATION PASS: todo!() убран, DlopenLoader настоящий

Было: 12 вызовов `todo!()` в `src/lib.rs` (8 в `DlopenLoader`, 3 дефолта custom-веток трейта `LibLoader`, 1 в `memory_load_library()`); 22 теста зелёных, но реальный загрузчик паниковал при любом вызове.

Стало: `todo!()` нет вообще (`grep -c 'todo!'` = 0), `cargo test` — **25 passed / 0 failed** (22 старых + 3 новых), `CARGO_TARGET_DIR=/tmp/opencode/real-w2b050` (повторный прогон W2-B050 cleanup — с `CARGO_TARGET_DIR=/tmp/opencode/real-w2b050c`, тоже 25/0; код на диске уже был реальным, не перезаписан).

- **`DlopenLoader` на Unix — реальный** через самописный FFI-модуль `native_dl` (паттерн W3-B081, ноль крейтов): `#[cfg_attr(target_os = "linux", link(name = "dl"))] extern "C" { dlopen / dlsym / dlclose / dlerror / dladdr }`. `open` = `dlopen(path, RTLD_NOW)` (существующая константа крата, `as c_int`), `sym` = `dlsym` с предварительным сбросом pending-ошибки `dlerror()` (как в W3-B081), `close` = `dlclose` с гардом на 0-хэндл, `error` = `dlerror()` → `String` (NULL → `""`), `addr_of` = `dladdr` со своей `#[repr(C)] Dl_info` → `dli_sname`. Хэндлы/адреса как `usize`, 0 → `None`.
- **Вне Unix** (`#[cfg(not(unix))] impl LibLoader for DlopenLoader`): `open`/`sym` → `None`, `close` → no-op, `error` → `""`, `addr_of` → `None`. На этой машине windows-таргета нет — ветка не собиралась, только linux-хост (+ `cargo check --target aarch64-linux-android` для unix-ветки проходит).
- **Custom-ветки (Win32 MemoryModule / wine DLL_LOADER) НЕ реализованы и не паникуют**: дефолты `open_custom_memory`/`custom_sym`/`custom_close` в трейте сменены с `todo!()` на `None`/`None`/no-op; `DlopenLoader` их не переопределяет. Вызывающие ветки C сами превращают `None` в ошибку/NULL (например `load_unix`: `Failed to load DLL with DLL loader`) — раньше на этом пути был panic.
- **`memory_load_library()`**: валидация PE как раньше (те же C-ошибки), дальше вместо panic — `Err("MemoryLoadLibrary: in-memory PE loader not available in this build ({name}); use DlopenLoader on Linux/Unix")`. VirtualAlloc/VirtualCopy/BuildImportTable/DllEntry — Win32-специфика, вне объёма Linux-реализации; сигнатура сохранена.
- **API и логика не тронуты**: сигнатуры трейта и публичных функций, name-mangling, кэш с refcount, PE-парсинг — без изменений, только тела заглушек.
- **Новые тесты**: `dlopen_loader_real_libm` (только linux: настоящий `dlopen libm.so.6` + `dlsym sin`, отсутствующий символ → `None` + непустой `dlerror`, `dladdr` по адресу sin — имя с префиксом `sin`, на этом glibc это алиас `sinf64`; отсутствующая либа → `None`; 0-хэндл безопасен), `custom_defaults_are_noop_not_panic`, `memory_load_library_validates_then_errs` (битый вход — та же ошибка валидации, валидный PE — Err без паники).

Warnings при сборке — только прежние, не от этой правки: `dll_user_t` (non_camel_case_types) и unused import `HashSet` в lib-сборке (используется лишь в cfg(test) моках).

---

## FIX PASS (предыдущий проход)

Источник: `xash3d/engine/common/library.c` (1384 строки) / `library.h` (188 строк). Пакет `w2_b050` в `batches/W2-B050/`, тронута только эта папка (+ лог в `BATCH_TEST_REPORT2.md`). Для суда по `make_dll_user` дополнительно смотрел вызываемый из `library.c` `FS_FindLibrary` в `xash3d/engine/common/filesystem.c:3024-3089`.

## FIX PASS: было 18 passed / 4 failed → стало 22 / 0

Падавшие тесты (центральный прогон, `BATCH_TEST_REPORT2.md`): `relocations_and_protection`, `cache_unix_dll_loader_branch`, `cache_win32_encrypted_and_host_crashed`, `disk_finder_and_make_user`.

### Суд по C (реализация не виновата, чинил тесты)

Прод-код не тронут — правки только в `#[cfg(test)]` (тесты + `test_mocks`-логика тестов). Все 4 падения — неверные ожидания/сетапы тестов против C:

1. **`relocations_and_protection`** (left 4196, right 4352): тест ждал `0x1100`. По C `PerformBaseRelocation` (`library.c:660`) — `*patchAddrHL += delta`; в тесте по адресу `0x14` лежало `100`, дельта `0x1000` → `100 + 0x1000 = 0x1064` (4196), что и даёт реализация. Фикс: ожидание `0x1064`. Таблица `ProtectionFlags[executable][readable][writeable]` (`library.c:510-520`) и `PAGE_NOCACHE` в `FinalizeSections` (`library.c:604-606`) в реализации совпадают с C дословно, те проверки не менял.
2. **`cache_unix_dll_loader_branch`**: тест ждал `Library client.dll is encrypted. Cannot load`. Но `FS_FindLibrary` (`filesystem.c:3076-3085`) при `encrypted` ставит `custom_loader=true`, а Unix `Com_LoadLibrary` (`library.c:279-284`) проверяет `custom_loader` раньше DLL_LOADER-ветки (`library.c:286-294`). Через `FS_FindLibrary` зашифрованный `.dll` отклоняется как custom: `Custom library loader is not available. Extract library client.dll and fix gameinfo.txt!` — это и ждёт исправленный тест. Сама ветка `library.c:289-294` через `FS_FindLibrary` недостижима, поэтому дополнительно покрыта прямым `DllUser{custom_loader:false, encrypted:true}` в обход `make_dll_user` с исходной проверкой encrypted-строки.
3. **`cache_win32_encrypted_and_host_crashed`**: тест ждал `hold client.dll for debugging`. По C `Com_FreeLibrary` (`library.c:1329`) печатает `hold %s` по `hInst->dllName`, а `FS_FindLibrary` (`filesystem.c:3068`) пишет в `dllName` исходное имя как есть — здесь `load_library("client")` → `dll_name="client"`. Фикс: ожидание `hold client for debugging`.
4. **`disk_finder_and_make_user`**: тест для зашифрованного `client.dll` с диска ждал `full_path=root+"client.dll"` и `!custom_loader`. По C (`filesystem.c:3076-3085`) ветка `index<0 && !encrypted` — единственная с корнем и без custom; при `encrypted` вторая ветка: `fullPath=dllpath` (`"client.dll"`), `custom_loader=true`. Фикс: эти ожидания перевёрнуты под C, а потерянная проверка «корень+dllpath без custom» перенесена на незашифрованный `menu.so` из того же теста (`full_path=root+"menu.so"`, `!custom_loader`, `!encrypted`).

## Проверка

- До фикса (воспроизведено локально): `18 passed; 4 failed` — те же 4 теста, что в центральном логе.
- После фикса: `cargo test` — **22 passed; 0 failed; 0 ignored** (+ 0 doc-tests), GREEN.
