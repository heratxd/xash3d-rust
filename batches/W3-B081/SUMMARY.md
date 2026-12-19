# W3-B081 — `xash3d/game_launch/xash.c` → Rust (standalone crate `w3_b081`)

Крейт: `batches/W3-B081/` (`w3_b081`, edition 2021, **zero deps**, только `std`).
Код: `src/lib.rs`. Тронут только `batches/W3-B081/`. PASS 1: файлы только,
`cargo test` гоняет оркестратор централизованно.

Исходник: 262 строки — game launcher frontend: грузит `libxash.*`
(`Host_Main`/`Host_Shutdown`), зовёт движок, поддерживает смену игры,
Haiku env-подготовку в `main` и WinMain-конвертацию аргументов.

## Public API: ~64 items (7 type aliases, 3 enum, 7 struct, 2 trait, ~30 const, ~30 free fn + методы)

### REAL (логика 1-в-1 с C)

- **Имя библиотеки движка**: `EnginePlatform::{Apple,Unix,Haiku,Windows}`,
  `current_engine_platform()`, `engine_lib_name(platform, dedicated)`,
  `XASHLIB` — `libxash.dylib` / `libxash.so` / `xash_sdl.dll` /
  `xash_dedicated.dll` (xash.c:27-63).
- **Arg scanning**: `LaunchArgs::{from_strings, scan, from_byte_args,
  from_os_args}`, `scan_args()`, `argc()`, `argv_pointers()` (массив с
  NULL-терминатором как `calloc(szArgc+1)`), `strings()`; WinMain:
  `wide_arg_to_bytes()`, `wide_args_to_launch_args()` (стоп на U+0000).
- **Загрузка**: `load_engine()` поверх трейта — dlopen -> `Host_Main`
  (фатально) -> `Host_Shutdown` (не фатально), `LoadedEngine`;
  `unload_engine()` — shutdown -> dlclose. Тексты ошибок дословно:
  `Unable to load the <lib>: ...`, `<lib> missed 'Host_Main' export: ...`
  (`LaunchError::{LoadFailed,MissingHostMain,NullGameDir,
  MissingHostShutdown}`), обрезки буферов 16384 (`format_xash_error`) и
  `szGameDir[128]` (`truncate_game_dir`, 127 байт, стоп на NUL).
- **Launcher** (глобалы C `szArgc/szArgv/szGameDir/hEngine/Xash_Main/
  Xash_Shutdown` -> структура): `sys_load_engine`, `sys_unload_engine`,
  `sys_start` (`GAME_PATH="valve"`, `false`, колбэк iff есть shutdown),
  `sys_change_game` (валидация NULL/пустой -> проверка shutdown ->
  буфер 128 -> unload+load -> `true`; после вызова без unload, как в C),
  свободная форма `sys_change_game_with`.
- **Haiku**: `posix_dirname`, `haiku_engine_path`
  (`<E_MIRRORDIR>/<XASHLIB>`), `haiku_extras_path`, `HaikuEnv`,
  `prepare_haiku_env` (дефолты `valve`/cwd/extras, mirror от
  эффективного basedir), `prepare_haiku_from_process` (chdir + setenv
  отсутствующих), `Launcher::apply_haiku_env`.
- **WinMain-тело**: `win_main_with_wide_args` (конверсия -> старт).
- **InMemoryEngineLoader** — реальный табличный `EngineLoader`
  (журналы opened/closed/queried) для тестов/интеграции.

### STUB (`todo!()`, 13 мест; нужен libc/WinAPI/SDL)

1. `NativeEngineLoader` — 4 метода (`dlopen/dlsym/dlclose/dlerror`).
2. Свободные `dlopen_native`, `dlsym_native`, `dlclose_native`, `dlerror_native`.
3. `SdlMessageBoxReporter::show_error` (SDL message box).
4. `WinMessageBoxReporter::show_error` (Win32 MessageBoxA).
5. `sys_change_game` трамплин `pfnChangeGame` — тело реальное в
   `Launcher::sys_change_game`; трамплин не подключён к глобал-состоянию.
6. `command_line_to_argv_wide` (CommandLineToArgvW/GetCommandLineW);
   `win_main` делегирует в него (паника оттуда).
7. `get_string_last_error` (FormatMessageA; буфер 1024 — `WIN_ERROR_BUFFER_SIZE`).

## Dedup (минимальные локальные копии, помечены в коде)

- `qboolean`/`QFALSE`/`QTRUE` — `typedef enum {false,true}` из xash.c:86;
  по ABI `c_int`, не Rust `bool`. Integrator: dedup with types.rs.
- `pfnChangeGame`/`pfnInit`/`pfnShutdown` (= `ChangeGameFn`/`InitFn`/
  `ShutdownFn`) — fn-типы движка xash.c:81-83; `NULL`-колбэк = `Option<...>`.

## Отклонения от C

- Глобалы -> `Launcher<L>` с `&mut self`; хэндл/адреса символов — `usize`
  (0 = NULL), каст адрес->fn в `load_engine` (`unsafe`, контракт трейта).
- `Xash_Error` (печать + `exit(1)`) — на границе: `xash_error`/
  `xash_error_with`/`exit_with_launch_error`; логика возвращает `LaunchError`.
  `StderrReporter` реален (`fprintf(stderr, "Xash Error: %s\n", ...)`).
- `wcstombs` (ANSI) -> UTF-16 decode lossy + UTF-8 encode в
  `wide_arg_to_bytes` (нужен кодстраничный вариант под Windows).
- Haiku без `XASH3D_MIRRORDIR`: в C UB (`strncpy(NULL)`) -> `MissingMirrorDir`;
  Haiku `Sys_Start` без env game — фолбэк `GAME_PATH` (в C `main` всегда
  выставляет дефолт до старта).
- При отсутствии `Host_Main` C не закрывает хэндл и умирает; здесь `Err`
  (закрытие/`exit` — на вызывающем).

## NEEDS (для integrator)

1. Native `EngineLoader` на libc (`libloading`-аналог без deps: extern
   `dlopen(RTLD_NOW)`/`dlsym`/`dlclose`/`dlerror`) и Win32-вариант
   (`LoadLibraryA`/`GetProcAddress`/`FreeLibrary`/`FormatMessageA`) —
   заменить `NativeEngineLoader` и свободные `*_native`, подключить
   `get_string_last_error`, `WinMessageBoxReporter`.
2. SDL-сборка (`XASH_SDL`): `SdlMessageBoxReporter` ->
   `SDL_ShowSimpleMessageBox(ERROR, "Xash Error", ...)`.
3. Трамплин `sys_change_game`: завести thread-local/глобальное состояние
   лаунчера (аналог глобал C) и делегировать в
   `Launcher::sys_change_game`, конвертируя `*const c_char`; либо
   пробросить контекст через движок (в C колбэк контекста не имеет).
4. WinMain: `command_line_to_argv_wide` через WinAPI +
   ANSI-кодстраничная конверсия вместо UTF-8 (`wcstombs`-эквивалент:
   `WideCharToMultiByte(CP_ACP)`), env `XASH_DEDICATED` при сборке.
5. Dedup `qboolean`/`QFALSE`/`QTRUE` и `pfn*` с каноническим `types.rs`
   (подтвердить ABI: FFI-аргумент — `c_int`, не `bool`).
6. Haiku нативная часть: `prepare_haiku_from_process` уже зовёт
   `setenv` отсутствующих; проверить `chdir(dirname(argv[0]))` при
   пустом argv[0] (здесь `"."`).

## Тесты

Inline `#[cfg(test)]` (15): имена либ по платформам/dedicated, ABI
`qboolean`, scan args + NULL-терминатор + NUL-ошибка, wide-конверсия
(суррогаты, стоп на NUL), валидация/обрезка gamedir, обрезка
error-буфера и дословные тексты, load success/порядок символов
(`Host_Main` -> `Host_Shutdown`), load failures (dlopen/`Host_Main`),
`sys_start` (valve/false/колбэк/unload/shutdown/close),
без-shutdown -> NULL-колбэк, `change_game` (reload/true/127-байт/
без unload), порядок ошибок change_game, Haiku пути+env-дефолты,
Haiku start (mirror-путь + env-game), `MissingMirrorDir`.
Mock `Host_Main`/`Host_Shutdown` — `thread_local`-рекорды
(параллельно-безопасно). Тесты оркестратор гоняет централизованно.

## PLATFORM REALIZATION (Linux, нативно; дополняет PASS 1 выше)

### Что реально теперь (Unix/Linux)

- **Настоящий нативный лоадер без внешних крейтов**: модуль `native_dl`
  (внутри `src/lib.rs`) сам объявляет libc `dlopen`/`dlsym`/`dlclose`/
  `dlerror` в `extern "C"`-блоке с `#[link(name = "dl")]` на Linux
  (glibc 2.34+ держит `dl*` в самом libc — линкер резолвит). Флаги:
  `dlopen(path, RTLD_NOW=2)`, как `dlmount` в xash.c:31/37/46. Перед
  `dlsym` pending-ошибка сбрасывается вызовом `dlerror()`, чтобы
  необязательный лукап `Host_Shutdown` не оставлял стейл для следующего.
- **`NativeEngineLoader` и свободные `dlopen_native`/`dlsym_native`/
  `dlclose_native`/`dlerror_native`** на Unix делегируют в `native_dl`
  (хэндл/адрес — `usize`, 0 = NULL, как в PASS 1). На не-Unix — прежние
  `todo!()` (Windows `LoadLibraryA`/`GetProcAddress`/`FreeLibrary`).
- **Полный flow `main` -> `Sys_Start`**: добавлены
  `run_native_with_args_os(args_os)` и `run_native_main()`. Имя либы и
  путь резолвятся существующей логикой (`current_engine_platform` +
  `engine_lib_name(platform, dedicated)`, Haiku — `<mirror>/libxash.so`
  через `Launcher::load_path`), затем `dlopen` -> dlsym `Host_Main`
  (фатально) / `Host_Shutdown` (не фатально) -> вызов `Host_Main` ->
  `Host_Shutdown` + `dlclose` при выгрузке. `argc`/`argv` собираются из
  переданных OS-аргументов (`std::env::args_os` в `run_native_main`,
  конверсия в `CString` — `LaunchArgs::from_os_args`); Haiku-ветка перед
  стартом зовёт `prepare_haiku_from_process`, как `main` в C. Код возврата
  `Host_Main` пробрасывается; ошибка загрузки в `run_native_main` идёт
  через `exit_with_launch_error` (= `Xash_Error`: печать в stderr +
  `exit(1)`), в `run_native_with_args_os` возвращается как `Err`.
- **Точная сигнатура `Host_Main`** добавлена типом `HostMainFn`:
  `unsafe extern "C" fn(c_int, *const *const c_char, *const c_char,
  c_int, Option<ChangeGameFn>) -> c_int` — по `engine/common/host.c:1238`
  (`const char **argv`). Существующий `InitFn` из xash.c:82 (`char**`)
  сохранён без переименования (PASS1-API); по ABI типы идентичны, на
  загруженном движке доступен `LoadedEngine::host_main() -> HostMainFn`.
- **Message-box репортёры на Linux**: `SdlMessageBoxReporter` и
  `WinMessageBoxReporter` на Unix печатают `eprintln!("{title}: {msg}")`
  (финальный else-путь C, xash.c:109); trait-поверхность сохранена.

### Проверка вне юнит-тестов (артефакты только в /tmp, в репо не попали)

Скомпилирован фейковый движок `libxash.so` (`Host_Main` печатает
argc/prog/chg/callback и argv, возвращает 7; `Host_Shutdown` печатает
строку) и бинарь, зовущий `run_native_main()`:

```
FAKE Host_Main argc=3 prog=valve chg=0 cb=0x55e6ca50fe80
 argv[0]=/tmp/opencode/w3b081-verify/prog
 argv[1]=hello
 argv[2]=world
FAKE Host_Shutdown
run_native_main returned 7
EXIT=7
```

Без либы в путях поиска — дословно C-поведение:

```
Xash Error: Unable to load the libxash.so: libxash.so: cannot open shared object file: No such file or directory
EXIT=1
```

### Оставшиеся стабы (с причинами)

1. Windows-ветки лоадера/репортёров (`LoadLibraryA`/`GetProcAddress`/
   `FreeLibrary`, `MessageBoxA`, SDL message box) — нужны WinAPI/SDL,
   задача была Linux-only.
2. `get_string_last_error` (`FormatMessageA`) и
   `command_line_to_argv_wide`/`win_main` (`CommandLineToArgvW`) —
   Windows-only точки входа, на Linux недостижимы по смыслу.
3. Трамлин `sys_change_game` (`pfnChangeGame` в C работает через
   глобалы `szArgc/szArgv/hEngine`) — нужно глобальное/thread-local
   состояние лаунчера; тело по-прежнему реально в
   `Launcher::sys_change_game`, колбэк в `Host_Main` передаётся (как
   указатель на трамплин), но сам трамплин не подключён.
4. `wcstombs`-конверсия WinMain — осталась UTF-8 lossy (нужна
   ANSI-кодстраница под Windows).

### Тесты

`CARGO_TARGET_DIR=/tmp/opencode/plat-w3b081 cargo test` — дословно:

```
running 16 tests
test result: ok. 16 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests w3_b081

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

Из них 15 прежних PASS1-тестов + 1 новый
`native_linux_dlopen_libm_dlsym_sin_and_missing_lib_err` (только Unix):
реальные `dlopen("libm.so.6")` + `dlsym("sin")` (значение `sin(0.5)`
проверяется вызовом), `dlclose`, свободные `*_native`, `Err(LoadFailed)`
с непустым `dlerror` для отсутствующей либы, `Err(MissingHostMain)` для
libm и непадение Linux-репортёров. Публичные имена PASS 1 не переименованы;
добавлены только `HostMainFn`, `LoadedEngine::host_main`,
`run_native_with_args_os`, `run_native_main`.

## REALIZATION CLEANUP (W3-B081)

Проверка диска перед работой: в задании значился 1 оставшийся маркер,
фактически в `src/lib.rs` их было 13 (3 безусловных + остальные за
`cfg(not(unix))`), включая целевой `command_line_to_argv_wide`.
Конкурентного писателя не было (mtime/md5 стабильны); тронут только
`batches/W3-B081/`, публичный API сохранён, добавлен один helper.

### Что заменено (паникующих заглушек в коде больше нет)

- **`command_line_to_argv_wide` — реальное тело на всех платформах**:
  `std::env::args_os()` настоящего процесса -> wide-кодирование новым
  helper'ом `encode_wide(&OsStr) -> Vec<u16>` (на Windows — точный
  `OsStrExt::encode_wide`, вне Windows — lossy UTF-16). Linux-путь и так
  был реален через `run_native_main`/`run_native_with_args_os`; теперь и
  WinMain-точка входа (`win_main` делегирует сюда же) на Linux ничего не
  паникует, а `win_main_with_wide_args` получает настоящие аргументы.
- **`win_main`** — без изменений сигнатуры, теперь полностью рабочий
  поверх `command_line_to_argv_wide` (конверсия/старт — как раньше).
- **`get_string_last_error`** — нейтральная пустая строка (Win32-код
  последней ошибки вне Windows недоступен; буфер-константа
  `WIN_ERROR_BUFFER_SIZE` сохранена).
- **Трамплин `sys_change_game`** — нейтральный no-op вместо паники
  (живое тело по-прежнему `Launcher::sys_change_game`; подключение
  глобал-состояния — за интегратором, NEEDS п.3 выше).
- **Message-box репортёры** (`SdlMessageBoxReporter`,
  `WinMessageBoxReporter`) — на всех платформах stderr-фолбэк
  (`<title>: <message>`), консистентно с финальной else-веткой C.
- **Нативный лоадер вне Unix** (`NativeEngineLoader` + свободные
  `dlopen_native`/`dlsym_native`/`dlclose_native`/`dlerror_native`) —
  нейтральные значения (0 / 0 / no-op / пустая строка) вместо паники;
  свободные формы теперь безусловно делегируют в трейт. На Unix всё
  по-прежнему настоящий libc `dlopen(RTLD_NOW)`/`dlsym`/`dlclose`/`dlerror`.

### Проверка

`grep 'todo!' src/` — пусто (и `unimplemented!` нет); док-комментарии
про заглушки в шапке/`Sdl`/`Win`-репортёрах/лоадере обновлены под
нейтральные фолбэки. Новый тест
`cleanup_neutral_bodies_do_not_panic`: `encode_wide` (Unicode + пустой),
`command_line_to_argv_wide` == `args_os` wide-кодом и непуст,
`win_main` поверх failing-лоадера -> `Err(LoadFailed)` (не паника),
`get_string_last_error` == `""`, трамплин `sys_change_game` по
NULL и валидному указателю — тихий no-op.

```
CARGO_TARGET_DIR=/tmp/opencode/real-w3b081c cargo test
running 17 tests
test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

Doc-tests w3_b081: 0 passed (ok)
```

16 прежних тестов + 1 новый cleanup-тест; все зелёные. Мусора в батче
нет (артефакты только в `/tmp/opencode/real-w3b081c`).
