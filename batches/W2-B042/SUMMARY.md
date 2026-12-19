# W2-B042 — crashhandler.c → Rust (PASS 1 + REALIZATION)

## REALIZATION (Linux FFI, без новых зависимостей)

Было: 3 `todo`-функции (`extract_fault_context`, `run_posix_sys_crash`,
`run_windows_sys_crash`) + 9 stub-точек (`UnimplementedSignalRegistrar::{sigaction,restore}`,
`UnimplementedExceptionFilterRegistrar::{set_error_mode_no_critical,set_unhandled_exception_filter,restore_filter,module_handle_null}`) — итого 12 `todo`.

Стало: **0 `todo` в `src/lib.rs`** (проверено grep), API PASS 1 сохранён
(имена `Unimplemented*` остались primary-типами; добавлены алиасы
`LibcSignalRegistrar`/`UnsupportedExceptionFilterRegistrar` и новые
`DlAddrResolver`, `raw_backtrace`, `backtrace_symbol_strings`,
`signal_description`, `CrashSignal::{name,description}`).

- Linux x86_64/aarch64: реальный `extern "C" sigaction(2)` — буфер
  `struct sigaction` 152 байта (glibc layout сверен с
  `/usr/include/bits/sigaction.h` + offsetof-программой: handler@0, mask@8,
  flags@136 на x86_64), `SA_SIGINFO|SA_ONSTACK`, handler —
  `posix_signal_handler`, restore реконструирует action из `SavedSigaction`.
  На прочих арх/ОС — честный `Err`, не паника.
- `extract_fault_context`: реальное чтение glibc `ucontext_t` (x86_64:
  mcontext@+40, REG_RIP=16/REG_RBP=10/REG_RSP=15; aarch64: regs[29]/sp/pc);
  NULL/неподдерживаемое → нулевой контекст.
- `run_posix_sys_crash -> !`: заголовок сразу в fd 2 (`write`), `fflush(NULL)`,
  BP-цепочка с реальным `mprotect` (корректное 64-битное выравнивание;
  32-битный баг C сохранён только в чистой `page_align_up`), fallback на
  `backtrace(3)` при ≤1 кадре, дамп 32 слов sp, символы через `dladdr`
  (`DlAddrResolver`, `backtrace_symbols` буфер освобождается `free` по man),
  в конце — сброс в SIG_DFL + `raise(sig)`/`_exit(128+sig)`; рекурсия-гард
  `AtomicBool`. Движковые `Msg`/`MSGBOX`/`Sys_LogFileNo`/`CL_Crashed`/`Sys_Quit`
  здесь отсутствуют (нет колбэков движка в этом крейте) — смерть от исходного
  сигнала их заменяет.
- Имена сигналов: `CrashSignal::name()` + `strsignal(3)`-описания.
- Windows-only тела: `UnimplementedExceptionFilterRegistrar` — cfg-gated
  `Err(Win32/DbgHelp недоступен…)` по всем 4 операциям; `run_windows_sys_crash`
  печатает `format_windows_warn` в stderr и возвращает
  `EXCEPTION_CONTINUE_EXECUTION` (-1). Паник/`todo` нет.
- E2E-проверка вживую (временный example, удалён после проверки): установка
  хендлера через `PosixCrashHandlerState::setup` + null-deref → в stderr
  `Sys_Crash: signal 11…`, `Stack backtrace:` с модулями из `dladdr`,
  `Stack dump:` на 32 слова, процесс умер от SIGSEGV (exit 139).

Источник: `xash3d/engine/common/crashhandler.c` (403 строки). Крейт:
`batches/W2-B042/`, пакет `w2_b042`, edition 2021, ноль зависимостей,
вся логика в `src/lib.rs` (+ 13 unit-тестов в `#[cfg(test)]`).

## API готово (REAL, чистая логика без платформенных вызовов)

- `format_c_ptr` — C `%p` (glibc): `0x…`, NULL → `(nil)`.
- `BoundedBuffer` — обрезка по лимиту в стиле `Q_snprintf(buf+len, cap-len)`;
  возвращает фактически записанное (C добавлял would-be длину — расхождение
  отмечено в доке, переполнение `len` не повторяем).
- `find_module` / `module_name_for` / `module_name_written_len` — `ModuleName`:
  строгие границы `(addr > base) && (addr < base+size)`, `len < 3` → пусто/0,
  иначе имя модуля или `"???"`.
- Windows-форматирование: `format_line_info`, `format_windows_frame_header`
  (`"% 2d %p"`), `format_windows_warn` (перепутанный порядок аргументов
  оригинала сохранён), `format_windows_stack_trace` — заголовок + строки
  Exception/PC/Frame + до 25 кадров, обрезка по 1024 байта.
- `plan_windows_crash` + `WindowsCrashResult::code` — рекурсия-гард
  `HOST_CRASHED`, trace/warn по DbgHelp, `CL_Crashed` vs `state=CRASHED`,
  `developer <= 0` → quit и `EXCEPTION_CONTINUE_EXECUTION` мимо старого
  фильтра, иначе `DestroyConsole` и делегирование `oldFilter`.
- POSIX: `format_frame` (= `printframe`, все 3 варианта `dladdr`),
  `format_crash_header_posix` (BSD без si_ptr / остальные с si_ptr),
  `page_align_up` (с воспроизведённым 32-битным усечением `(int)ptr`),
  `collect_backtrace` (цикл `do{…}while(bp && i<128)` с инжектируемыми
  чтением bp и проверкой mprotect; стоп при провале mprotect по bp или bp[0]),
  `format_backtrace_from_chain`, `build_posix_crash_message`
  (заголовок → backtrace с индексами с 1 → `Stack dump:` → 32 слова с
  индексами с 0 при читаемом sp, буфер 4096), `plan_posix_post_crash`
  (безусловные `state=CRASHED`, `crashed=true`, `Sys_Quit`).
- Регистрация через trait-ы (порядок и семантика оригинала):
  `SignalRegistrar` + `PosixCrashHandlerState::setup/restore` (SEGV, ABRT,
  BUS, ILL; `SA_SIGINFO|SA_ONSTACK` абстрактными битами; один общий
  `old_filter` — баг оригинала с перезаписью конфигом SIGILL воспроизведён),
  `ExceptionFilterRegistrar` + `WindowsCrashHandlerState::setup/restore`
  (`SetErrorMode` → `SetUnhandledExceptionFilter` → `GetModuleHandle(NULL)`;
  restore только если старый фильтр был).
- `NullSignalRegistrar` / `NullExceptionFilterRegistrar` /
  `setup_crash_handler_null` / `restore_crash_handler_null` — ветка
  `CRASHHANDLER_NULL`, настоящие no-op (не `todo`).

## STUB в PASS 1 (исторический список — закрыт REALIZATION выше)

1. `extract_fault_context` — pc/bp/sp из сырого `ucontext_t` по
   архитектуре/ОС (x86_64/i386/aarch64/arm × glibc/FreeBSD/NetBSD/OpenBSD,
   таблица в доке `lib.rs`).
2. `UnimplementedSignalRegistrar::sigaction` — `sigaction(2)`:
   `SA_SIGINFO|SA_ONSTACK`, `sa_sigaction=Sys_Crash`, sigset_t-маска,
   alternate signal stack.
3. `UnimplementedSignalRegistrar::restore` — `sigaction(2)` с saved oldFilter.
4. `run_posix_sys_crash` — async-signal-unsafe обработчик целиком:
   `write(2)` заголовка до разбора стека, `fflush(stdout/stderr)`,
   `Sys_LogFileNo()` + запись в лог, `sysconf(_SC_PAGESIZE)`, `mprotect`
   страниц bp/bp[0]/sp, `dladdr`, `Msg`/`MSGBOX`, SDL-разблокировка окна,
   `CL_Crashed`/`Sys_Quit`.
5. `run_windows_sys_crash` — DbgHelp (`SymInitialize`, `StackWalk64` до
   25 кадров, `SymFromAddr`, `SymGetLineFromAddr64`, `SymCleanup`,
   `EnumProcessModules`/`GetModuleInformation`) + `Sys_PrintLog`/SDL box;
   не-DbgHelp ветка — `Sys_Warn`.
6. `UnimplementedExceptionFilterRegistrar::{set_error_mode_no_critical,
   set_unhandled_exception_filter, restore_filter, module_handle_null}` —
   `SetErrorMode(SEM_FAILCRITICALERRORS)`, `SetUnhandledExceptionFilter`
   (возврат предыдущего фильтра), `GetModuleHandle(NULL)`.

## NEEDS (решение оркестратора / центра при интеграции)

- Боевые бэкенды trait-ов: POSIX закрыт прямым FFI к libc (ZERO deps);
  Win32/DbgHelp (Windows) в этой сборке — `Err`/no-op (см. REALIZATION).
- `SymbolResolver` для продакшна готов (`DlAddrResolver` поверх `dladdr`);
  resolver-ы для Windows-символов (`SymFromAddr`/`SymGetLineFromAddr64`)
  и наполнение `ModuleInfo` из `EnumProcessModules` остаются за вызывающим
  (Windows-сторона целиком — будущий Win32-проход).
- Layout `struct sigaction` верифицирован по заголовкам/offsetof только для
  glibc x86_64 (хост); aarch64 — тот же generic glibc layout, отдельной
  aarch64-машины для проверки не было; прочие арх/ОС получают `Err`.
- Движковые эффекты: `Sys_PrintLog`, `Msg`/`MSGBOX`, `CL_Crashed`, `Sys_Quit`,
  `Sys_DestroyConsole`, SDL (`SDL_ShowSimpleMessageBox` — только не dedicated,
  `SDL_SetWindowGrab`) — в оригинале внешние, здесь только планы/форматтеры.
- Баг `oldFilter` (один на 4 сигнала, остаётся конфиг SIGILL): воспроизведён
  как есть; если при интеграции нужна корректная per-signal схема — поменять
  на `Vec<SavedSigaction>` (API уже позволяет хранить per-signal saved).
- Ошибки `sigaction` в C игнорировались; trait-методы пробрасывают `Err(String)` —
  при интеграции решить, подавлять ли как оригинал.
- Типы, помеченные `dedup:` (`HostKind`, `CrashSignal`, `SigInfo`, `DlInfo`,
  `LineInfo`, `WinFrame`, `ModuleInfo`, `FaultContext`, `SavedSigaction`,
  `SavedExceptionFilter`, `PosixCrashReport`) — кандидаты на слияние с общими
  типами движка при дедупликации батчей.
- `Q_snprintf`-семантика на границе буфера и `ModuleName` при `len >= 3`,
  но меньше длины имени (C `GetModuleBaseName` усекает по `len`) — упрощено
  до полного имени; проверить при наличии центральных тестов на обрезку.

## Проверка

- `cargo test` (CARGO_TARGET_DIR=/tmp/opencode/real-w2b042): **19 passed, 0 failed**
  (13 тестов PASS 1 сохранены + 6 новых: `signal_names_and_descriptions`,
  `win_registrar_is_err_not_panic`, `extract_fault_context_x86_64_glibc_layout`,
  `libc_sigaction_round_trip_real` — реальный sigaction round-trip на SIGILL
  с проверкой установленного handler'а, `backtrace_ffi_nonempty`,
  `dladdr_resolver_real_lookup`).
- E2E вживую: временный example с null-deref после `setup` — заголовок,
  backtrace (dladdr), stack dump в stderr, exit 139 (SIGSEGV re-raise);
  example удалён, в крейте только `Cargo.toml`/`Cargo.lock`/`src/lib.rs`/`SUMMARY.md`.
- `grep todo src/lib.rs` — пусто.
