# W2-B058 — sys_con.c (246 lines) → Rust

Пакет `w2_b058`, edition 2021, ZERO deps. Только `batches/W2-B058/`.

## API done (REAL, pure logic)

- Константы: `MAX_SYSPATH=4096` (PATH_MAX), `TITLE_LEN/EVENT_NAME_LEN=64`, `LINE_BUF_LEN=1024`, `COLORIZED_LIMIT=4090`, разделитель = ровно 80 `=`.
- `strncpy_fixed` / `fixed_to_string` — семантика C `strncpy(.., N)`: ≤ N-1 байт + NUL.
- `event_name_for(HostState, change_game, finalmsg)` — `Sys_CloseLog`: `crashed` / `stopped with error` / `stopped` / `finalmsg`, с обрезкой до 63 байт.
- `log_mode(change_game)` → `"a"`/`"w"`; `start_banner` / `close_banner` — байт-в-байт баннеры `Sys_InitLog`/`Sys_CloseLog`.
- `init_log(&mut LogData, &InitLogParams) -> InitLogOutcome` — REAL ветвления: `-log && developer!=0` → `engine.log`; `logfileno=-1`; при неудаче `fopen` (абстрагирована `can_create_log`): `log_active=false`, `error="Sys_InitLog: can't create log file …\n"`, `warn="Failed to open log file …"`, баннер в файл не пишется; при успехе — `has_logfile=true`, `logfileno` из параметра, баннер в файл = stdout-баннеру.
- `close_log(...)` — REAL: stdout-баннер всегда, файловый только если `logfile` открыт, после — `has_logfile=false` (fclose+NULL).
- `print_log(&mut LogData, msg, &TmParts, colorize)` — REAL: короткий `[HH:MM:SS] ` только если `lastchar==0||'\n'` (до печати), полный `[YYYY:MM:DD|HH:MM:SS]` для файла по НОВОМУ `lastchar`; формат `"%s %s"` (ведущий пробел при пустом времени сохранён); `COLORIZE_CONSOLE`: `\x1b[34m{time}\x1b[0m{colored}\x1b[0m`.
- `colorize_console[/_bytes]` — REAL: `^digit` → ANSI через таблицу `q3ToAnsi[8]` (индекс `digit_char % 8`, значения `0,1,2,3,4,6,5,0`), лимит `len < 4090` на итерацию; `is_color_string_at` = макрос `IsColorString` из common.h.
- `sys_log_file_no` / `sys_log_file_no_with_flush` — REAL условие `if (logfileno) fflush` (0 — нет, -1 — да).
- `LineInput::feed_byte/feed_bytes` — REAL редактура-накопитель `Sys_Input`: байт по байту, завершение при `'\n'` (символ остаётся в строке, как в C) или `len > 1022`, сброс `len=0`. Расхождение: C пишет NUL в `line[1024]` (OOB для буфера 1024) — в Rust кламп, возвращаются накопленные байты.
- `sys_input(&mut LineInput, &O: StdinOps)` — REAL цикл `while ready { read_byte; feed }`.
- `destroy_console(Option<&mut dyn WconOps>)` — REAL сообщение `"Sys_DestroyConsole: Exiting!\n"` + вызов destroy.
- termios: `make_raw(&TermiosState)` — REAL битовая логика `cfmakeraw` (Linux константы `BRKINT/ICRNL/INPCK/ISTRIP/IXON`, `OPOST`, `CS8`, `ECHO/ICANON/IEXTEN/ISIG`, `VMIN=1/VTIME=0`); трейт `TermiosOps` с дефолтами `save_and_make_raw`/`restore` (REAL поверх get/set).

## Stub (todo!(), нужен libc / Win32)

- `LibcTermiosOps: TermiosOps` — `tcgetattr`/`tcsetattr` → `todo!("needs libc: …")`.
- `SelectStdinOps: StdinOps` — `select(1, stdin, {0,0})`/`read(0,…,1)` → `todo!("needs libc: …")`.
- `WconStub: WconOps` — `Wcon_Input`/`Wcon_DestroyConsole` → `todo!`.
- Файловый ввод-вывод лога (`fopen/fprintf/fflush/fclose/fileno`), `printf/fflush(stdout)`, `time/localtime/strftime`, `Sys_CheckParm`, `Q_buildnum/Q_buildos/Q_buildarch/Q_timestamp`, Android/IOS-хуки, `MsgDev/Sys_Warn` — абстрагированы параметрами/возвращаемым текстом (`InitLogParams`, `TmParts`, строковые timestamp/build-поля).

## dedup (минимальные локальные типы)

- `HostState` (значения `host_state` из common.h, repr i32 0..7) — dedup.
- `TmParts` (поля `struct tm`, используемые в `strftime`) — dedup.
- `TermiosState` — локальная замена `libc::termios` — dedup.
- `DevLevel {Note, Error}` (`D_NOTE`/`D_ERROR`) — dedup, пока только для полноты.
- Глобалка `static LogData s_ld` → владение вызывающим (`&mut LogData`); `static lastchar` → поле `LogData::lastchar`.

## NEEDS

- libc-обёртки: `select/read` (fd 0, timeout 0), `tcgetattr/tcsetattr`, `fopen/fprintf/fflush/fclose/fileno`, `time/localtime`.
- Подключить реальные `Q_buildnum/buildos/buildarch/timestamp(TIME_FULL)`, `Sys_CheckParm("-log")`, `host.{developer,change_game,state,finalmsg}` и `MsgDev/Sys_Warn` на центральном этапе.
- Решить судьбу OOB-записи в C при `len==1023` (в Rust — кламп, см. выше) и UB C при пустом `pMsg` в `Sys_PrintLog` (в Rust `last_char_of("")==0`).
- termios в самом `sys_con.c` НЕТ (это stdout/log + select-ввод); `TermiosOps` добавлен по брифу батча как точка расширения.

## Проверка

- `cargo test` локально: 17 passed (баннеры 80 `=`, event names+обрезка, init_log все ветки, print_log времена/lastchar/пустой msg, colorize все коды `^0..^9`+литеральный `^`, line overflow на 1023, make_raw биты, termios save/restore на фейке, destroy msg). Центральный прогон — за оркестратором.

## REALIZATION (W2-B058 cleanup, 2026-12-14)

Было: 6 кодовых `todo!()` в `src/lib.rs` (`SelectStdinOps`×2, `WconStub`×2, `LibcTermiosOps`×2) + 17 тестов. Стало: 0 `todo!()` (`grep -c 'todo!' src/lib.rs` = 0), 21 тест, все зелёные. API и старые тесты сохранены без изменений; правки только в `batches/W2-B058/src/lib.rs` и этом файле, ZERO deps как было.

- `LibcTermiosOps` — REAL на Linux (`#[cfg(all(unix, target_os = "linux"))]`): `extern "C"` `tcgetattr`/`tcsetattr` + `__errno_location`, ошибка возвращается как `Err(errno)`. `TermiosState` получил `#[repr(C)]` — layout совпадает с C `struct termios` (glibc/musl, проверено по хедерам и тестом: 60 байт, `c_cc` @17, `c_ispeed/c_ospeed` @52/56), поэтому указатель на него передаётся в сисколлы напрямую. Не-Linux: нейтральный `Err(-1)`.
- `SelectStdinOps` — REAL на Linux: `select(fd+1, &rfds, NULL, NULL, {0,0})` (`fd_set` 1024 бита = 16×`c_long` на LP64 / 32 на ILP32, таймаут пересоздаётся на каждый вызов, как реинит `tv` в C) + `read(0, &byte, 1) == 1`. Приватные `select_ready_fd`/`read_byte_fd` параметризованы fd ради тестируемости; публичный тип по-прежнему fd 0. Не-Linux: `false`/`None`.
- `WconStub` — нейтральная реализация вместо паники: `Wcon_Input`/`Wcon_DestroyConsole` в C существуют только под `XASH_W32CON`, на Linux их нет, поэтому `input() -> None` (как C-`return NULL` без `XASH_W32CON`) и `destroy_console()` — no-op. Имя типа сохранено для совместимости API.
- Новые тесты (+4, итого 21): layout `TermiosState` vs Linux `termios`; `tcgetattr/tcsetattr` на fd=-1 → `Err(EBADF=9)`; на реальной pipe → `Err(ENOTTY=25)`; select/read round-trip через настоящую pipe (`sys_input` собирает `"AB\n"`, пустая pipe не готова, после дренирования снова не готова) — без tty и без захвата stdin тест-раннера; нейтральность `WconStub`.
- Проверка: `CARGO_TARGET_DIR=/tmp/opencode/real-w2b058 cargo test` → 21 passed, 0 failed (также с `</dev/null`). Clippy: 3 предсуществующих ворнинга (ручной `Default` у `TermiosState`, reassign-after-default в старых тестах), новых нет.
- Осталось абстракцией (не `todo!()`, вне scope этого клинапа): файловый I/O лога (`fopen/fprintf/fflush/fclose/fileno`), `printf/fflush(stdout)`, `time/localtime/strftime`, `Sys_CheckParm`, `Q_buildnum/...`, `MsgDev/Sys_Warn` — как и раньше, через параметры/возвращаемый текст.
