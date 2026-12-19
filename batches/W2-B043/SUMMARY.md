# W2-B043 — cvar.c → Rust (PASS 1)

Источник: `xash3d/engine/common/cvar.c` (1363 строки). Типы/флаги — из
`engine/common/crtlib.h` (`convar_t`, `cvar_flags_t`, BIT 0..20); сам
`cvardef.h` в снапшоте отсутствует как отдельный файл (подключается из
crtlib.h:97, лежит рядом с gamedll-интерфейсом). `Q_atoi`/`Q_atof` —
верные порты из `crtlib.c` (hex `0x`, символьный литерал `'c`, только
пробелы как leading whitespace).

## Сделано (ядро, не стаб)

- `Cvar` — аналог `convar_t`: name/string/flags/value + engine-часть
  (integer, modified, reset_string, latched_string, description).
  Все 21 флага CVAR_* константами `i32`.
- `CvarSystem { map: HashMap<lowercase, Cvar>, order: Vec<String> }` —
  реестр; `order` сортирован по strcmp, как список в C (вставка
  бинарным поиском). Find — case-insensitive (Q_stricmp, ASCII).
- `get` (Cvar_Get): валидация info-имён/значений, проверка конфликта с
  командой, ветка существующей (EXTDLL fast-path, USER_CREATED→reset,
  or-flags, единственный непустой reset, применение латча через set2,
  обновление description) и ветка новой переменной (modified=true).
- `register_variable` (Cvar_RegisterVariable): захват слота существующей
  не-EXTDLL (строка сохраняется), отказ при повторном EXTDLL и при
  конфликте с командой, установка CVAR_EXTDLL.
- `set2` (Cvar_Set2) целиком: валидация имени, автосоздание
  (force→0, иначе USER_CREATED), None→reset/"0" для dll, READ_ONLY/
  GLCONFIG/INIT отказы, LATCH (host_serverstate) и LATCH_VIDEO защёлки,
  CHEAT+sv_cheats, PRINTABLEONLY-чистка с фолбэком "default",
  сброс латча при force, пометка сентиилов @userinfo/@physinfo/
  @serverinfo/@renderinfo, dll-ветка без integer/modified.
  Обёртки `set` (force), `set_latched`, `reset`, `set_float`
  ("%i"/"%f" как в C), `full_set`, `direct_set` (отказы по флагам,
  integer/modified не трогает — как в C).
- `lookup_vars` (Cvar_LookupVars + setpair_t): режим буфера (3-й аргумент
  колбэка = opaque buffer) и режим описаний ("game cvar" для EXTDLL,
  иначе description или "user cvar"). `info_string` — хелпер в духе
  Cvar_Userinfo/Serverinfo/Physicinfo из infostring.c (`\key\value`).
- `set_cheat_state`, `latched_f`, `latched_video_f` — с той же
 disable/latch-хореографией, что в C (восстановление reset + сохранение
  старого значения в latched).
- Консольные команды: `command` (печать/сет), `toggle_f`, `set_f`
  (join хвоста argv, кап 80 байт с багgy `strlen(arg+1)` как в C),
  `setu_f`/`setp_f`/`sets_f`/`seta_f` (seta форсит description
  "user archive cvar"), `setr_f`, `setgl_f`, `reset_f`,
  `list_f`/`cvar_list_string` (колонки флагов байт-в-байт, скрытые
  `@`-переменные считаются в total, префикс или `*`/`?`-паттерн через
  локальный `match_pattern` — аналог matchpattern_with_separator с
  пустыми сепараторами), `restart_f` (unsetall: сброс + удаление
  USER_CREATED), `unlink_f`/`unlink` (гейты host_gameloaded/
  host_clientloaded).
- `init` (Cvar_Init): очистка, сентиилы @userinfo/@physinfo/@serverinfo/
  @renderinfo (READ_ONLY), регистрация 15 команд через хост
  (`INIT_COMMANDS`, список доступен через `registered_commands()`).
- `write_variables` (Cvar_WriteVariables): **реконструкция** — в
  снапшоте есть только декларация (crtlib.h:118), определения нет.
  Формат: `seta "name" "value"` для CVAR_ARCHIVE с описанием
  (правило «без описания не сохраняем» из Cvar_SetA_f).
- Зависимости консоли/cmd — локальный трейт `ConsoleHost`
  (`cmd_exists`, `msg`, `add_command`) + `NoopHost`. Хостовое состояние
  (sv_cheats, host_serverstate, host_gameloaded, host_clientloaded)
  читается из самого реестра, как в C.
- `thread_local! DEFAULT_CVAR` + `with_default` и свободные обёртки
  `default_init`/`cvar_get`/`cvar_set`/`cvar_variable_*` — зеркало
  C-глобалок (`cvar_vars`, `userinfo`…).

## Стабы / упрощения

- Возвращаемые значения вместо указателей: `get`/`set2`/`set`/`full_set`
  возвращают `bool` «переменная существует после операции»; дальше —
  `find(name)`. `direct_set` возвращает `applied`.
- EXTDLL-переменные: engine-поля (integer/reset/latched) в C-структуре
  gamedll отсутствуют и не поддерживаются; здесь они присутствуют в
  `Cvar`, но все dll-пути их не обновляют (как в C). `register_variable`
  принимает owned `Cvar` — будущий дедуп с общим типом `cvar_t`
  (первые 5 полей из cvardef.h).
- `unlink_f`: в C освобождается только строка gamedll-структуры
  (сама память принадлежит dll); здесь запись удаляется целиком.
- Имена с `\0`/не-ASCII: strcmp/stricmp в C — байтовые; lowercase-ключ
  делается ASCII-only `to_ascii_lowercase`, сортировка `order` — по
  байтам UTF-8 (для ASCII идентично).
- `set_cheat_state`/`latched_f` при отсутствии `sv_cheats` — no-op
  (в C ASSERT + разыменование).

## NEEDS (от оркестратора/соседних батчей)

- Дедуп типов: `cvar_t` (cvardef.h, shared ABI с gamedll/clientdll) —
  кандидат на общий крейт типов; `setpair_t`-колбэк и
  `matchpattern_with_separator` (common.c) — дедуп с cmd/common батчами.
- Интеграция `ConsoleHost` с реальным cmd/console крейтом
  (Cmd_Exists/Cmd_AddCommand/Msg/MsgDev); `init` должен вызываться
  при старте движка, сентиилы тогда живы для всех set-путей.
- `Cvar_WriteVariables` подтвердить по месту вызова в полном дереве
  (в этом снапшоте определения нет) + политика записи
  CVAR_RENDERINFO/CVAR_GLCONFIG в opengl.cfg (в cvar.c её нет).
- `Info_SetValueForKey`-семантика для `info_string` (экранирование
  `\`, `*`-ключи) — сейчас только пропуск `*` и прямая сборка
  `\key\value`; каноничный вариант — в infostring-батче.
- Проверка расхождений %f-формата: `set_float` использует Rust
  `{:.6}` (≈ C `%f`); при интеграционных тестах сверить байт-в-байт.

## Проверка

`cargo test` в крейтете: 13 unit-тестов, все зелёные, 0 варнингов
(register+get, reset-семантика, user-created+unsetall, latch/video,
cheat-состояние, read-only/init/printable/direct-set, register_variable,
сентиилы+info_string, консольные команды+cvarlist, валидация+cmd-clash,
Q_atoi/Q_atof/match_pattern, lookup_vars, thread_local default).

Файлов тронуто: только `batches/W2-B043/` (Cargo.toml, src/lib.rs, SUMMARY.md).
