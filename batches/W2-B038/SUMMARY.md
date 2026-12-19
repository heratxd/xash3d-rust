# W2-B038 — `xash3d/engine/common/cfgscript.c` → Rust (standalone crate `w2_b038`)

## Файлы
- `Cargo.toml` — package `w2_b038`, edition 2021, zero dependencies.
- `src/lib.rs` (1062 строки, после `cargo fmt`) — порт + `#[cfg(test)]` тесты.
- `SUMMARY.md` — этот файл. Трогалась только `batches/W2-B038/`.

## Что в исходнике (361 строка)
Парсер «Valve script»-конфигов: `VERSION 1 / DESCRIPTION INFO_OPTIONS|SERVER_OPTIONS { cvar { desc { TYPE … } { default } [SetInfo] } … }`.
Функций 6: `CSCR_ExpectString`, `CSCR_ParseType`, `CSCR_ParseSingleCvar`, `CSCR_ParseHeader`,
`CSCR_WriteGameCVars` (пишет `set`/`setu` в gamesettings.cfg), `CSCR_LoadDefaultCVars` (`Cvar_Get` на каждый cvar).
Условных/циклических директив самого конфига в файле нет — «conditionals/loops» из шаблона задания
здесь это C-`switch` по типу cvar (BOOL/NUMBER/LIST/STRING) и циклы по cvar-элементам и LIST-элементам.

## Public API (done, всё реально, без заглушек)
Типы/константы (часть — **dedup**, см. NEEDS):
- `MAX_STRING=256`, `CVAR_ARCHIVE=1<<0`, `CVAR_USERINFO=1<<1`, `CVAR_SERVERNOTIFY=1<<2` — dedup из `common.h`/`crtlib.h`.
- `CvarType` (`None=0, Bool, Number, List, String`) + `NAMES` (`cvartypes[]`), `as_str`, `from_i32`.
- `HeaderKind::{InfoOptions, ServerOptions}`.
- `ScrVarDef` — `scrvardef_t` 1-в-1 (`flags/name/value/desc/f_min/f_max/var_type/f_handled`), плюс добавка `list_items`.
- `CvarInfo{flags, string}` — dedup-подмножество `convar_t` (только нужные этому файлу поля).
- `q_stricmp` (dedup), `q_atof` (dedup: префиксный `atof`).

Парсер (реальный):
- `ParserState{text,pos,token,filename,header,errors}` + `new/buf/offset`.
- `next_token()` — dedup-порт `COM_ParseFile` (`common.c:31`): whitespace/`//`-комментарии, `"…"` с `\"`, одиночные `{}()',`, слово до разделителя; `None` на EOF.
- `expect_string(expect,skip,error)` — `CSCR_ExpectString` с peek-семантикой (`skip=false` ⇒ курсор не сдвигается при несовпадении, это load-bearing для всех вызовов).
- `parse_type`, `parse_single_cvar`, `parse_header` (+ свободные обёртки `cscr_*` под C-имена).
- `parse_script(text,filename)` / `parse_script_bytes(bytes,filename)` → `ScriptParseResult{vars,count,success,header,errors,offset,token,extra_tokens}` — чистый парсинг без хоста.

Executor через хост:
- `trait CfgScriptHost { read_file, find_cvar, cvar_get, write_text, msg_error, msg_info }` — все движковые зависимости (`FS_LoadFile`/`Cvar_FindVar`/`Cvar_Get`/`FS_Printf`/`MsgDev`); консольного exec в файле нет, sink'ом вывода служит `write_text`.
- `cscr_write_game_cvars(host, file) -> i32` — заголовок `// declared in …:`, фильтр `SERVERNOTIFY|ARCHIVE`, `setu` при `SetInfo`/`CVAR_USERINFO`, иначе `set`; count включает пропущенные/не-найденные, как в C.
- `cscr_load_default_cvars(host, file) -> i32` — `cvar_get(name,value,flags,desc)` по мере парсинга.

## Faithful-нюансы C (сохранены)
- Peek в `ExpectString`/`ParseType`/`SetInfo`: несовпадение с `skip=false` не двигает курсор, токен перечитывается.
- `count > 1024` проверяется после `count++` ⇒ максимум 1025 cvar, потом `extra_tokens` и `success=false`.
- После цикла — проверка лишних токенов; успех = отсутствие остатка (на EOF-обрыве обрезанный скрипт получает `success=true` при непустых `errors` — C-квок, см. тесты).
- Текст `"Failed to\tparse header!"` с табом-опечаткой оригинала.
- Ошибки парсера копятся в `errors` (тексты как в C) и форвардятся хосту концом executor'а.

## Отличия по безопасности (осознанные)
- `LIST`: элементы в C выбрасываются пустым `while` — здесь собираются в `list_items` (на executor не влияет); на EOF цикл рвётся вместо C-бесконечного цикла на NULL-буфере.
- Токены длиннее 255 символов обрезаются (в C — переполнение `token[MAX_STRING]`).
- `q_atof`: hex-float `strtod` не воспроизводится; байты ≥128 в токенах мапятся как Latin-1.

## Тесты
`cargo test`: **19 passed, 0 failed** (doc-tests 0). Образец — полный cfg со всеми 4 типами + `SetInfo`:
- парсер: все типы/defaults/`fMin/fMax`/`SetInfo`, case-insensitive заголовок `SERVER_OPTIONS`, плохие `VERSION`/`DESCRIPTION`, плохой тип, extra tokens после финал-`}`, обрезанный cvar (частичный count), незакрытый LIST (не виснет);
- токенайзер: кавычки/`\"`, комментарии, разделители `{}()',`, незакрытая кавычка на EOF, peek-семантика, обрезка токена до 255, `q_atof`-префиксы (`1abc`→1, `-2.5e2rest`→-250);
- потолок: генерация 1030 cvar ⇒ count=1025, `extra_tokens`;
- executor (mock-хост): `cvar_get`-вызовы по порядку, `set`/`setu`-вывод и фильтр archive/servernote, отсутствующий/пустой файл ⇒ 0 без логов.

## NEEDS (for integrator)
- **dedup-замена**: `CvarInfo`, флаги `CVAR_*`, `MAX_STRING`, `q_atof`, `q_stricmp` и токенайзер `next_token` (порт `COM_ParseFile`) — заменить общими типами движка при встраивании, не дублировать.
- Реализовать `CfgScriptHost`: `read_file` ← `FS_LoadFile` (missing/empty ⇒ `None`), `find_cvar` ← `Cvar_FindVar`, `cvar_get` ← `Cvar_Get`, `write_text` ← `FS_Printf` в открытый cfg, `msg_*` ← `MsgDev`.
- Учесть C-квок `success=true` при EOF-обрыве (контролировать по `errors`/count, если нужен строгий режим).
- Поле `fHandled` в C мёртвое (нигде не читается) — оставлено для совместимости структуры.
