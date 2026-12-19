# W2-B071 — порт `xash3d/engine/server/sv_log.c` (231 строка)

Standalone-крейт `w2_b071`, edition 2021, ноль зависимостей. PASS 1: только
файлы; `cargo test` запускает оркестратор (здесь проверена лишь компиляция
тестового бинаря через `rustc --edition 2021 --test` — чисто, без warnings).

## API (реализовано реально, не стабы)

Контекст `SvLog { log: server_log_t, cvars: LogCvars, sv_maxclients: i32 }`
(= глобалы `svs.log` + 4 cvar файла + внешний `sv_maxclients->integer`):

- `log_init_cvars()` / `SvLog::log_init_cvars()` + `LOG_CVAR_SPECS[4]` —
  `mp_logfile=1`, `mp_logecho=1`, `sv_log_singleplayer=0`, `sv_log_onefile=0`,
  все `CVAR_ARCHIVE`, тексты help дословно из C (сама регистрация — NEEDS).
- `SvLog::log_printf(env, format_args!(...))` (+ `log_printf_str`) —
  префикс `L %02i/%02i/%04i - %02i:%02i:%02i: `, усечение до `MAX_SYSPATH-1`
  как `Q_snprintf`; ранний выход без `active`/`network_logging`; сеть —
  payload `"log %s"`; консоль/файл — только при
  `active && (sv_maxclients > 1 || sv_log_singleplayer != 0)`, внутри гейты
  `mp_logecho` / `mp_logfile`+`file.is_some()`.
- `log_print_server_vars` — только при `active`, дамп cvar с `FCVAR_SERVER`:
  `Server cvars start\n` / `Server cvar "%s" = "%s"\n` / `Server cvars end\n`.
- `log_close` — `Log file closed\n` в ещё открытый файл → drop sink'а → `None`.
- `log_open` — дословно: no-op при `!active` или (`sv_log_onefile` и файл
  открыт); `mp_logfile==0` → `Server logging data to console.\n`; иначе
  `log_close`, база `logs/L%02i%02i` (fallback при пустом/`:`/`..` в
  `logsdir`), перебор `0..1000` (`%s%03i.log`, `COM_FixSlashes`), проба `"r"` →
  `"w"`, `Log file started (file "%s") (game "%s") (version "%i/%s/%d")\n`,
  ранний return после попытки `"w"`, при исчерпании —
  `Unable to open logfiles under %s\nLogging disabled\n` + `active=false`.
- `sv_set_log_address_f(env, args)` — все ветки/сообщения дословно
  (usage+`current:`, bad port при `Q_atoi()==0`, empty ip, unresolvable,
  успех → `network_logging=true`).
- `sv_server_log_f(env, fs, args)` — usage + `currently/not currently logging`,
  unknown parameter, `on` (регистронезависимо, `Q_stricmp`) → `active=true`
  + `log_open`, `off` → `log_close` + `Server logging disabled.\n` +
  `active=false`; структура `else if` как в C (off при неактивном — тихо).

Трейты/адаптеры:

- `ByteSink` (байтовая запись; ошибка игнорируется как `FS_Printf`),
  `StdFileSink` (реальный `std::fs::File`), `VecByteSink` (память).
- `LogFileSystem { open_read, open_write }` + реальный `StdLogFs`
  (`File::open` / create+truncate). `FS_Close` = drop.
- `LogEnv` — все внешние зависимости движка: `con_print`,
  `net_out_of_band_print` (`NS_SERVER`, payload уже с `"log "`),
  `adr_to_string`/`string_to_adr`, `cvar_variable_string`, `server_cvars`,
  `now_local`, `game_folder`, `buildnum`.
- Чистые помощники (реальная логика): `format_log_prefix`, `format_log_line`,
  `truncate_to_buffer`, `com_fix_slashes` (+`_in_place`), `q_atoi` (1:1
  crtlib: пробелы, `-`, hex, `'x`, десятичные; wrapping), `q_stricmp`,
  `logsdir_is_invalid`, `log_file_base`, `tm_from_epoch_utc` (UTC-конвертер,
  см. NEEDS про localtime).
- Тесты: 33 unit-теста в `src/lib.rs` (mock `TestEnv`/`TestFs` на
  `Rc<RefCell<Vec<u8>>>` + реальный roundtrip `StdLogFs` во временный каталог).

Типы (integrator: dedup): `qboolean` — `#[repr(C)]` 4 Б как в C (+`FALSE`/
`TRUE`, `From<bool>` в обе стороны); `server_log_t` из `server.h` (файл —
`Option<Box<dyn ByteSink>>`); `netadr_t` минимальный (только `text`);
`TmParts` = поля `struct tm`; константы `MAX_SYSPATH=4096`,
`PROTOCOL_VERSION=48`, `XASH_VERSION="0.19.3"`, `CVAR_ARCHIVE=1<<0`,
`FCVAR_SERVER=1<<2`, `MAX_LOG_FILES=1000`. `ServerCvar` — минимальный срез `cvar_t`.

## NEEDS (интегратору)

- **dedup** `qboolean`, `netadr_t`, `TmParts`, константы, `ServerCvar`,
  а также `q_atoi`/`q_stricmp`/`com_fix_slashes` (при дедупликации заменить
  общими реализациями; поведение совпадает, включая `+5 → 0` в `Q_atoi`).
- **Регистрация cvar**: `Log_InitCvars` здесь — только дефолты +
  `LOG_CVAR_SPECS`; в главном крейте нужно `Cvar_Get` по спецификациям и
  копирование живых `integer` в `LogCvars` (и `sv_maxclients` в поле `SvLog`).
- **`LogEnv` в главном крейте**: `Con_Printf`,
  `Netchan_OutOfBandPrint(NS_SERVER, …)`, `NET_AdrToString`/`NET_StringToAdr`
  (настоящий `netadr_t`), список cvar, `Cvar_VariableString`, `GI->gamefolder`,
  `Q_buildnum`.
- **`now_local`**: нужен реальный `localtime` (с TZ). `tm_from_epoch_utc` —
  только UTC-утилита, не замена.
- Формат усечения: C режет по байтам (может рвать UTF-8); здесь — по границе
  символа ≤ `size-1`. Для ASCII-строк лога идентично.
