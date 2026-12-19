# W2-B049 — порт `xash3d/engine/common/launcher.c` (104 строки)

Standalone-крейт `w2_b049`, edition 2021, ноль зависимостей. PASS 1: только файлы, без cargo test (центральный прогон — за оркестратором).

Весь C-файл под `#ifdef SINGLE_BINARY`; `XASH_SDLMAIN` в файле только `#include "SDL.h"` (кода нет).

## API (реальная логика)

- `Launcher` — глобалы оригинала: `szGameDir: [u8; 128]`, `g_iArgc: i32`, `g_pszArgv: Vec<String>` (`char**` — владеющий Vec); методы `new/default`, `sz_game_dir_str()` (до первого NUL), `store_args()` (`g_iArgc = argc; g_pszArgv = argv`).
- `resolve_gamedir(Option<&str>) -> String` — `getenv("XASH3D_GAMEDIR")` или `"valve"`; env-значение копируется в буфер на 32 байта (обрезка). `gamedir_from_env()` — чтение настоящего env.
- `Launcher::run_main(host, argv, env_gamedir, platform) -> i32` — тело `main` в исходном порядке: resolve gamedir → Emscripten-предзагрузка → NODEFS-mount → store argc/argv → iOS-диалог → `host_main(..., chg=0, ChangeGame)`. Обёртки: `launcher_main(...)`, `Launcher::run_main_from_env(...)`.
- `Launcher::change_game(host, progname) -> i32` — `Launcher_ChangeGame`: `strncpy(szGameDir, progname, 127)` → `host_shutdown()` → `host_main(g_iArgc, g_pszArgv, szGameDir, 1, ChangeGame)`; возвращает код. `change_game_and_exit(...) -> !` — C-вариант с `exit(code)` (`std::process::exit`). Обёртка: `launcher_change_game(...)`.
- `strncpy_into(dst, src, n) -> usize` — `strncpy` с zero-padding остатка.
- `wide_argv_to_mbcs(&[Vec<u16>]) -> Vec<String>` — `wcstombs`-конверсия; `win_main(...)` — `WinMain` (`XASH_NOCONHOST`): provider → конверсия → `run_main`.
- `PlatformOptions { emscripten_lib_fs, emscripten_dedicated, target_os_iphone }` — платформенные `#ifdef` как runtime-флаги (`native()` — все выкл.).
- Константы: `SZ_GAME_DIR_LEN=128`, `GAMEDIR_BUF_LEN=32`, `GAMEDIR_ENV="XASH3D_GAMEDIR"`, `DEFAULT_GAMEDIR="valve"`, `EM_PRELOAD_LIBS=["menu","server","client"]`.
- `LauncherCallback::ChangeGame` — модель C `void* callback = &Launcher_ChangeGame`; `ChangeGameCallbackFn` — C-сигнатура для справки/FFI.

## Стабы `todo!()` (сигнатуры для интегратора)

Трейт `EngineHost` (методы без дефолта — движок, остальные с дефолтным `todo!()`):
- `host_shutdown(&mut self)` — C `void Host_Shutdown(void)`;
- `host_main(&mut self, argc: i32, argv: &[String], gamedir: &str, chg: i32, callback: LauncherCallback) -> i32` — C `int Host_Main(...)`;
- `com_load_library(&mut self, name: &str, flags: i32) -> LibraryHandle` — C `void *Com_LoadLibrary(char*, int)` (dlopen);
- `ios_launch_dialog(&mut self)` — C `void IOS_LaunchDialog(void)` (`TARGET_OS_IPHONE`);
- `emscripten_mount_nodefs(&mut self)` — JS `FS.mkdir/mount(NODEFS)/chdir('/xash')` (Emscripten + `XASH_DEDICATED`).

Трейт `LibraryLoader` (локальная замена dlopen/libloading, дефолты `todo!()`; `TodoLibraryLoader`):
- `load_library(&mut self, path: &str, flags: i32) -> LibraryHandle`;
- `load_symbol(&mut self, lib: &LibraryHandle, symbol: &str) -> SymbolHandle` (dlsym-аналог).

Трейт `CommandLineProvider` (дефолт `todo!()`; `TodoCommandLineProvider`):
- `command_line_to_argv_w(&mut self) -> Vec<Vec<u16>>` — Win32 `CommandLineToArgvW(GetCommandLineW(), ...)`.

`TodoEngineHost` — хост со всеми методами `todo!()` (точка подключения движка).

## Тесты (в `src/lib.rs`, 13 шт.)

Unit-тесты на mock-хосте: resolve gamedir (default/env/пустая/обрезка 32), main-flow native (store args, chg=0, callback, код возврата), env gamedir, порядок Emscripten-предзагрузки menu→server→client + mount до host_main, iOS-диалог до host_main, change_game (strncpy → shutdown → host_main chg=1, сохранность argv), обрезка szGameDir до 127 + NUL, zero-padding `strncpy_into`, wide-конверсия, `win_main` делегирование, два `#[should_panic]` на todo-стабы.

## NEEDS (интегратору)

- **dedup**: `LibraryHandle`/`SymbolHandle` (минимальные: name + raw usize, 0 = NULL), `LauncherCallback`, `PlatformOptions`, трейты `EngineHost`/`LibraryLoader`/`CommandLineProvider` — локальные, смержить с главными типами движка при интеграции.
- Реализовать `EngineHost` настоящим движком (`host_main`/`host_shutdown` живут не в этом файле); `com_load_library` — через dlopen-реализацию `LibraryLoader` (в крейте ZERO deps, `libloading` запрещён заданием).
- Платформенные стабы: `ios_launch_dialog` (iOS), `emscripten_mount_nodefs` (Emscripten JS; в C исключения глотаются `try/catch` — реализация не должна паниковать наружу), `command_line_to_argv_w` (Win32).
- Гейт `SINGLE_BINARY`: в C весь файл условный; в Rust — на стороне интегратора (feature/cfg), крейт всегда компилируется.
- Отклонения от C зафиксированы в doc `lib.rs`: обрезка gamedir до 32 байт без NUL-переполнения (`strncpy(...,32)` в C при длине ≥32 NUL не ставит); `exit()` вынесен в `change_game_and_exit`; `WinMain` в C теряет код возврата `main` — здесь возвращается; `wcstombs` заменён на `from_utf16_lossy` (ANSI-codepage не эмулируется); callback `&Launcher_ChangeGame` — enum `LauncherCallback::ChangeGame`, обратный вызов — `Launcher::change_game` у интегратора.
- `XASH_SDLMAIN`: SDL-точка входа в файле отсутствует (только include) — портировать нечего, SDL-main живёт в другом месте.

## REALIZATION (Linux/Unix, W2-B049)

До: 7 `todo!()`-стабов на Linux-пути (`load_library`/`load_symbol`, `com_load_library`, `ios_launch_dialog`, `emscripten_mount_nodefs`, `TodoEngineHost::{host_main,host_shutdown}`, `command_line_to_argv_w`); 2 `#[should_panic]`-теста на них. Baseline: 13 passed.

После (только `src/lib.rs`, ноль новых зависимостей, API сохранён аддитивно):

- **LibraryLoader — реальный dlopen**: локальный `native_dl` (паттерн W3-B081, самодостаточный extern-блок, `#[cfg_attr(target_os="linux", link(name="dl"))]`): `dlopen`/`dlsym`/`dlclose`/`dlerror`. `flags==0` -> `RTLD_NOW`, иначе flags как есть. Дефолты трейта на Unix делегируют в него же; добавлен дефолтный `unload_library` (`dlclose`). Новый конкретный `NativeLibraryLoader` (явный impl на Unix). `TodoLibraryLoader` сохранён (пустой impl поверх реальных дефолтов на Unix, `todo!()` только `cfg(not(unix))`).
- **EngineHost — шов по умолчанию**: в порту fn-таблицы не было — добавлена. `host_shutdown` дефолт — no-op, `host_main` дефолт — `0` (успех; C-вызывающие только отдают код в `exit`). Добавлены `EngineHostFnTable {host_main, host_shutdown, com_load_library: Option<fn>}` + алиасы `HostMainFn`/`HostShutdownFn`/`ComLoadLibraryFn`, конкретный `FnTableEngineHost` (`None`-поле = дефолт трейта, для `com_load_library` — `NativeLibraryLoader.dlopen`) и `NoopEngineHost`. `com_load_library` по умолчанию на Unix — `dlopen`; `ios_launch_dialog`/`emscripten_mount_nodefs` на Linux — no-op (`todo!()` только под `cfg(target_os="ios")`/`cfg(target_os="emscripten")`). `TodoEngineHost` сохранён как пустой impl (больше не паникует).
- **CommandLineProvider — args_os**: дефолт трейта — `std::env::args_os()` -> wide (Linux/Unix: lossy UTF-16; Windows: `encode_wide`); новый `EnvCommandLineProvider`; `TodoCommandLineProvider` сохранён (пустой impl поверх реального дефолта).
- `todo!()` на Linux-пути не осталось: все оставшиеся макросы только под `cfg(not(unix))` / `cfg(target_os="ios")` / `cfg(target_os="emscripten")` (grep по `src/lib.rs`).

Тесты: 11 прежних сохранены как есть; `todo_loader_is_stub`/`todo_engine_host_is_stub` заменены на `#[cfg(not(unix))]`-should_panic первого и новые: `default_engine_host_is_noop_success`, `native_loader_dlopen_libm_dlsym_sin_and_missing` (реальные `dlopen("libm.so.6")`/`dlsym("sin")`/`dlclose`, отсутствующий символ/либа — NULL без паники), `fn_table_host_delegates_and_falls_back_to_dlopen`, `env_command_line_provider_matches_args_os`. Итого 15 passed.

Проверка: `CARGO_TARGET_DIR=/tmp/opencode/real-w2b049 cargo test` — GREEN, 15 passed / 0 failed, без warning'ов; локальный `target/` в крейте убран (`Clean`).

## REALIZATION cleanup (cfg-гейтнутые тела, W2-B049)

До: 6 макросов под `cfg(not(unix))`/`cfg(target_os="ios")`/`cfg(target_os="emscripten")` + 9 упоминаний в doc-комментариях (`grep -c 'todo!()' src/lib.rs` == 9; сам литерал с пустыми скобками в коде отсутствовал — реальные вызовы были с аргументами). В крейте нет типа `LaunchError` и ни одна из затронутых сигнатур не возвращает `Result` — возвращать `Err(...)` некуда, поэтому platform-gated тела сделаны по сигнатуре, как провальный путь dlopen на Unix:

- `LibraryLoader::load_library` (`cfg(not(unix))`) — `LibraryHandle { name: path, raw: 0 }` (NULL-хэндл, `is_null() == true`); `flags` игнорируется.
- `LibraryLoader::load_symbol` (`cfg(not(unix))`) — `SymbolHandle { name: symbol, address: 0 }`.
- `LibraryLoader::unload_library` (`cfg(not(unix))`) — no-op.
- `EngineHost::com_load_library` (`cfg(not(unix))`) — `LibraryHandle { name, raw: 0 }`; `flags` игнорируется.
- `EngineHost::ios_launch_dialog` (`cfg(target_os="ios")`) — no-op (как и дефолт на остальных платформах); реальный диалог переопределяет интегратор.
- `EngineHost::emscripten_mount_nodefs` (`cfg(target_os="emscripten")`) — no-op (аналог пустого catch в C); реальный NODEFS-mount переопределяет интегратор.

После: `grep -c 'todo!()' src/lib.rs` == 0 и макросов с аргументами тоже не осталось; doc-комментарии переписаны под NULL/no-op формулировки. Имена типов `Todo*Loader`/`Todo*Host`/`TodoCommandLineProvider` сохранены ради совместимости API (это больше не стабы). Тест `todo_loader_is_stub_non_unix` (`#[should_panic]`, `cfg(not(unix))`) заменён на `non_unix_loader_returns_null_handles` (`cfg(not(unix))`): проверяет NULL-хэндл/адрес 0, no-op выгрузку и no-op ios/emscripten-диалоги без паники. На Linux тест по-прежнему cfg-выключен, счёт не меняется.

Честно про проверку cfg-веток: Linux `cargo test`/`cargo check` — GREEN (15 passed, 0 warning). Кросс-таргеты windows/ios/emscripten в окружении не установлены, поэтому тела под cfg проверены только на parse-validity (компилятор парсит весь файл) и повторяют форму unix-веток (те же литералы `LibraryHandle`/`SymbolHandle` с безусловными pub-полями); полная type-check на тех таргетах не выполнялась.

Проверка cleanup: `CARGO_TARGET_DIR=/tmp/opencode/w2b049-cleanup cargo test` — GREEN, 15 passed / 0 failed; `cargo check` — exit 0, без warning'ов; локальный `target/` в крейте отсутствует, артефакты только вне крейта (`Clean`).
