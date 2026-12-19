# W2-B060 — порт `xash3d/engine/common/titles.c` (372 строки)

Standalone-крейт `w2_b060`, edition 2021, ноль зависимостей. PASS 1: только файлы, `cargo test` не запускался (центральный прогон — за оркестратором).

Важно: это НЕ музыка/треки. `titles.c` — парсер `titles.txt`: HUD text-messages (`client_textmessage_t`), блоки текста `{ ... }` и директивы `$position/$effect/$fxtime/$color/$color2/$fadein/$fadeout/$holdtime`.

## Files
- `Cargo.toml` — package `w2_b060`, edition 2021, zero deps.
- `src/lib.rs` — порт + 24 unit-теста (1160 строк).
- `SUMMARY.md` — этот файл.
- (`Cargo.lock` уже был в каталоге на момент продолжения после рестарта сервера; не тронут.)

## API done (реальная логика, без стабов)
Топ-левел публичных сущностей: **37** (7 const, 2 type alias, 2 enum, 7 struct, 2 trait, 17 free fn) + методы.

- Константы: `MAX_MESSAGES=2048`, `MSGFILE_NAME=0`, `MSGFILE_TEXT=1`, `NAME_HEAP_SIZE=32768`, `NAME_HEAP_LIMIT=16384` (проверка в C именно 16384, не 32768), `LINE_BUF_SIZE=512`, `TEMP_FLOATS_LEN=8`.
- `ClientTextMessage` (= alias `client_textmessage_t`) — поля `client_textmessage_t` из `cdll_int.h` в C-порядке; `p_name`/`p_message` — owned `String` вместо `const char*` в heap'ах; `Default` = занулённый `gMessageParms`.
- Хелперы как в C: `is_comment` (None/пустая/`//` — комментарий), `is_start_of_text`, `is_end_of_text`, `is_white_space` (только `' '\t'\r'\n'`), `skip_space`, `skip_text`, `parse_floats` (сначала пропуск токена, недостающие — нули, успех), `trim_space` + `trim_space_into`, `is_token` (префикс после 1-го символа: `$positionXYZ` матчит `position`).
- `parse_directive(parms, text, logger)` — все 8 директив в C-порядке (`color2` раньше `color`); `$fadeout`/`$holdtime` парсят 3 числа, используют `[0]`; неизвестный токен → `D_ERROR "unknown token: %s\n"`, строка поглощается; цвета — `(int)` + wrap в `byte`.
- Зависимости портированы по-настоящему, локально: `q_atof` (из `crtlib.c`: hex, `'A'`, знак, десятичная логика с последней точкой) и `com_mem_fgets` (из `common.c`: до `bufferSize-1` байт / до `\n` включительно).
- `cl_text_message_parse(data, parms, titles, logger) -> TextMessageParseStatus` — тело `CL_TextMessageParse` (`#ifndef XASH_DEDICATED`): режимы NAME/TEXT, чанки по 511 байт, проверка name-heap `>16384`, кумулятивные параметры, дословные диагностики (unexpected `}`/`{` с номером строки, parsed N), лимит 2048 с `D_WARN` и break. Успех заменяет `titles` (0 сообщений → пустой), ошибки — ранний `Aborted` без трогания `titles` (как C `return`).
- Текст: отложенный C-string extract из мутабельной копии мемфайла (аналог `pMemFile[lastLinePos-1]=0` + финального strcpy) — повторяет C-баг пустого сообщения (`"{\n}\n"` → текст `}\n...` до следующего NUL) и CRLF (`\r` сохраняется).
- `TitlesParser<L=VecTitlesLogger>` — состояние `gMessageParms`+`clgame.titles`+логгер: `with_logger`, `new` (VecTitlesLogger), `parse_directive`, `cl_text_message_parse`, `init_titles`; свободная обёртка `parse_titles(data) -> TitlesParser`.
- Компаньоны из вызывающего `cl_game.c` (не из `titles.c`, помечены в doc): `find_title` (аналог цикла поиска `CL_TextMessageGet`, case-insensitive first match) и `load_titles`/`init_titles` (аналог `CL_InitTitles`: сначала очистить старые titles, потом файл+парсинг).

## FS / движковые зависимости (трейты, НЕ todo!())
- `TitlesFileSystem { exists, read }` — замена `FS_LoadFile`: `StdFileSystem` (настоящий `std::fs::exists/read`) и `MemoryFileSystem` (HashMap, для тестов) — обе реализации рабочие.
- `TitlesLogger { log, error, warn, note }` — замена `MsgDev(D_*)`: `VecTitlesLogger` (собирает `LogEntry{level,message}`) и `NullTitlesLogger` рабочие. Уровни `MsgLevel::{Warn=2,Error=3,Note=5}` = C `D_WARN/D_ERROR/D_NOTE`.
- **`todo!()` в крейте нет**: Mem_Alloc/clgame.titles заменены owned Vec, звук в файле отсутствует, FS и лог имеют рабочие адаптеры.

## Тесты (24 шт., в src/lib.rs)
comment/brace/skip/trim (вкл. `trim_space_into` + обрезку), `q_atof` (hex/char/точки), `parse_floats` (пропуск токена, zero-fill), `is_token` prefix, все директивы + wrap цветов + unknown token, полный парсинг 2 сообщений с кумулятивностью, stray name перезапись, директива в тексте = литерал, abort на `}`/`{` с сохранением старых titles и номерами строк, пустой/незакрытый ввод, баг пустого сообщения, CRLF, резка длинных строк по 511, MAX_MESSAGES=2048, name-heap overflow, чанки `com_mem_fgets`, `find_title`, memory-FS load, std-FS roundtrip (temp-файл), коды уровней.

## NEEDS (интегратору)
- **dedup**: `byte`, `ClientTextMessage`/`client_textmessage_t`, `MsgLevel`, трейты `TitlesLogger`/`TitlesFileSystem`, `q_atof` (свернуть с батчем crtlib), `com_mem_fgets` (свернуть с батчем common.c) — минимальные локальные, смержить с главными типами.
- `ClientTextMessage`: у интегратора решить owned `String` vs C-указатели/`&str`-арены; `a1/a2` директивами не задаются никогда.
- Глобал `gMessageParms` → поле `TitlesParser.message_parms` (или static); при повторном парсинге параметры НЕ сбрасываются (как в C).
- Реализовать `TitlesLogger` поверх настоящего `MsgDev`; `TitlesFileSystem` — поверх движковой VFS (`FS_LoadFile`), `StdFileSystem` годится только для прямых путей.
- Гейт `XASH_DEDICATED`: в C `CL_TextMessageParse` отсутствует на dedicated — в Rust это feature/cfg на стороне интегратора, крейт всегда компилируется.
- Отклонения зафиксированы в doc `lib.rs`: невалидный UTF-8 → `from_utf8_lossy` (в C сырые байты); длина имени для name-heap считается в байтах lossy-строки; первое безымянное сообщение даёт `""` (в C — неинициализированный стек); `float->i32` насыщается (в C UB при переполнении); `trim_space_into` обрезает вместо UB-переполнения; `parse_floats` клампит count под длину слайса.
