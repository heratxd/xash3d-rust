# W2-B008 — `xash3d/engine/Sequence.h` + `engine/common/Sequence.c` → Rust (standalone crate `w2_b008`)

## Файлы
- `Cargo.toml` — package `w2_b008`, edition 2021, zero dependencies.
- `src/lib.rs` (2138 строк) — весь порт + unit-тесты.
- `tests/api.rs` (70 строк) — интеграционный тест публичного API.
- `SUMMARY.md` — этот файл.

## Источники
- `xash3d/engine/Sequence.h` (205 строк) — типы и декларации.
- `xash3d/engine/common/Sequence.c` (1781 строка) — реализация (пара по stem, проверено glob'ом).
- `engine/common/common.h:71` — значение `MAX_STRING=256` (dedup-константа).

## API done (REAL, без заглушек)
Типы (имена/поля/значения 1:1 с C):
- `ClientTextMessage` (+ алиас `client_textmessage_t`): effect, r1..a2 (u8), x/y, fadein/fadeout/holdtime/fxtime, p_name/p_message (`Option<String>` вместо `char*`); `default_client_message()` = static-дефолт C (-1 → 255).
- `SequenceCommandEnum` (`#[repr(i32)]`, Error=-1..ModifierTextChannel=22) + `as_i32/from_i32/is_modifier_value_range`.
- Биты `SEQUENCE_MODIFIER_*_BIT` (effect=1<<1 .. textchannel=1<<11).
- `SequenceCommandType` (Command=0/Modifier=1), `SequenceCommandMapping`, таблица `SEQUENCE_COMMAND_MAPPING_TABLE` (23 записи, порядок C).
- `SequenceCommandLine` (все поля C; `nextCommandLine` → порядок в `Vec`), `SequenceEntry` (`firstCommand` → `commands: Vec`, `nextEntry` → порядок в сторе), `SentenceEntry`, `SentenceGroupEntry` (+ алиасы в C-стиле).

Логика (вся, из Sequence.c):
- Lookup: `sequence_get_command_enum_for_name`, `sequence_is_command_a_modifier`.
- Defaults: `sequence_reset_defaults`, `sequence_write_defaults` (по битам), `sequence_bake_defaults`, `sequence_create_defaults_command`, `sequence_flatten_entry`.
- Лексика: `sequence_is_name_value_char`, `sequence_is_symbol`, `sequence_strip_comments[_bytes]`, `q_atoi/q_atof` (префиксная семантика).
- Entry: `sequence_calc_entry_duration/does_entry_contain_infinite_loop/is_entry_safe` (+ методы на `SequenceEntry`), `sequence_copy_command/list`.
- Парсер `.seq` целиком: комментарии (`//`, `/* */` с сохранением переводов строк), file-scope `$`-модификаторы, `%entry { ... }` (`#`-команды, `$`-модификаторы, `@macro`-gosub), `!Sentences { ... }`, построение групп предложений, проверка `IsEntrySafe` после entry, flatten после разбора. Ошибки — `SequenceParseError { message, line, file_name }` вместо `MsgDev(D_ERROR)`.
- Стор (`SequenceStore` = свёртка глобалов C): `get/get_entry_for_name` (case-insensitive, file-фильтр), `find_sentence_group`, `add_sentence_group/add_sentence_to_group`, `get_sentence_by_index` (алгоритм C дословно), `pick_sentence` (rng-замыкание = `Com_RandomLong`), `expand_gosubs_for_entry[_named]`, `flatten_all_entries`, `parse_buffer`, `parse_file/init/on_level_load` (loader-замыкание = `FS_LoadFile("sequences/%s.seq")`, отсутствующий файл = тихий Ok), `purge_entries`.
- `SimpleRng` — детерминированный xorshift-stand-in для `Com_RandomLong` (tests/seed).

## Stub / адаптации (помечены в коде)
- Стореровых `todo!()`, пустых тел нет. Адаптации вместо engine-зависимостей:
  - `FS_LoadFile` → `&dyn Fn(&str) -> Option<Vec<u8>>` в `parse_file/init/on_level_load`.
  - `Com_RandomLong` → `&mut dyn FnMut(i32,i32)->i32` в `pick_sentence`.
  - `Z_Malloc/Z_Free/copystring` → owned `String/Vec` (drop вместо free).
  - `MsgDev(D_ERROR)` (только лог в C, часто с последующим UB/крашем) → `Err` на первой ошибке; `postmodifier` до первой команды и пустая группа в pick — `Err`/None вместо краша.

## Сохранённые квирки C (задокументированы в module doc, покрыты тестами)
1. `ReadCommandData`: условие `>= EFFECT || <= TEXTCHANNEL` всегда истинно → каждая команда получает EFFECT_BIT.
2. `GetToken`: символ потребляет лишний следующий байт.
3. `ExpandAllGosubs` — мёртвый no-op (`isComplete=true` перед `while(!isComplete)`): gosub'ы при парсинге НЕ разворачиваются; работает ручной `expand_gosubs_for_entry`. После flatten ручной expand копирует уже-NOOP бывший SETDEFAULTS (фильтр только по SETDEFAULTS).
4. `ResetDefaults` не трогает commandType/sentenceName/fire/kill/modifierBitField.
5. Обычные `#`-команды имеют `command_type=0` (memset в C поле не ставится).
6. `$` внутри entry пишет в file-scope defaults → влияет на СЛЕДУЮЩИЙ entry (тест есть).
7. `PickSentence` игнорирует pickMethod.
8. `g_nonGlobalSentences` растёт от каждого предложения (и глобальных), убывает при purge.
9. `StripComments`: незакрытый `/*` протекает последним символом (цикл `while(*read && read[1])`).

## Тесты
`cargo test` в `batches/W2-B008/`: **31 passed, 0 failed** (28 unit в `src/lib.rs` + 3 integration в `tests/api.rs`, 0 doc-tests), без ворнингов. Покрыто: значения enum/битов, таблица lookup'ов, все defaults-функции, лексика/q_atoi/q_atof/strip-comments, duration/safety, flatten (incl. postmodifier-ошибка), сквозной парсинг sample-.seq, file-scope `$` между entries, repeat=-1 (safe/unsafe), ошибки парсера, sentences (группы/индексы/pick), gosub expand + no-op квирк + self/unknown ошибки, purge, init/on_level_load через loader.

## NEEDS (интегратору)
- Подключить loader к движковому `FS_LoadFile("sequences/…")` и rng к `Com_RandomLong` (или оставить `SimpleRng` только для тестов).
- Решить судьбу квирка 3: если нужен рабочий expand всех gosub'ов — вызывать `expand_gosubs_for_entry` циклами по entries ДО flatten (как задумано в C); текущая семантика `expand_all_gosubs` = no-op сохранена специально.
- Исполнитель sequences (клиентский код, потребляющий `Sequence_Get/PickSentence` результаты — в C вне этой пары файлов: `engine/common/common.c:524-541` только обёртки) в порт не входит; поля `SequenceCommandLine` готовы под него.
- Dedup при интеграции: `MAX_STRING` (256) и `qboolean` уже есть у движка; `q_atoi/q_atof` — движковые. Имена типов продублированы C-алиасами (`sequenceEntry_s` и т.д.) — при интеграции оставить один вариант.
