# W2-B057

PASS 1 порт. Центральный cargo test: PASS (0 passed, 0 failed) — BATCH_TEST_REPORT2.md.

Порт `xash3d/engine/common/Sequence.c` (1781 строка) + `engine/Sequence.h` (205 строк) — парсер скриптовых последовательностей `.seq` (CS:CZDS): entry-блоки `%name { ... }` с командами `#pause/#text/#sound/#gosub/...` и модификаторами `$speaker=...`, глобальные данные `!Sentences { ... }`, sentence-группы, expand gosub, flatten defaults, purge при 

## API
- pub fn: 67 — Q_atof, Q_atoi, Sequence_AddCommandLineToEntry, Sequence_AddSentenceGroup, Sequence_AddSentenceToGroup, Sequence_BakeDefaults, Sequence_CalcEntryDuration, Sequence_ConfirmCarriageReturnOrSymbol, Sequence_CopyCommand, Sequence_CopyCommandList, Sequence_CreateDefaultsCommand, Sequence_DoesEntryContainInfiniteLoop, Sequence_ExpandAllGosubs, Sequence_ExpandGosubsForEntry, Sequence_FindSentenceGroup, Sequence_FlattenAllEntries, Sequence_FlattenEntry, Sequence_FreeCommand, Sequence_FreeEntry, Sequence_FreeSentence, Sequence_FreeSentenceGroup, Sequence_FreeSentenceGroupEntries, Sequence_Get, Sequence_GetCommandEnumForName, Sequence_GetEntryForName, Sequence_GetLine, Sequence_GetNameValueString, Sequence_GetSentenceByIndex, Sequence_GetSymbol, Sequence_GetToken, Sequence_Init, Sequence_IsCommandAModifier, Sequence_IsEntrySafe, Sequence_IsNameValueChar, Sequence_IsSymbol
- pub типов: 13 — SequenceEngineHooks, SequenceScanner, SequenceState, byte, client_textmessage_t, qboolean, sentenceEntry_s, sentenceGroupEntry_s, sequenceCommandEnum_e, sequenceCommandLine_s, sequenceCommandMapping_s, sequenceCommandType_e, sequenceEntry_s
- pub const: 14
- todo!() в коде: 0 (REALIZATION, см. ниже; на входе фактически было 3 — все в дефолтах `SequenceEngineHooks`)

NEEDS: dedup локальных типов с остальными батчами при интеграции (помечены в коде); движковые зависимости — за трейтами.

## REALIZATION (W2-B057)

- Проверка диска перед правкой: хэш `src/lib.rs` до/после чтения совпал
  (`6015a218…`), `SUMMARY.md` не менялся — конкурентного писателя не было.
- Все оставшиеся заглушки были только в дефолтах трейта `SequenceEngineHooks`
  (3 тела; в PASS 1 значилось 2). Заменены нейтральными реальными дефолтами,
  сигнатуры трейта и публичный API не тронуты:
  - `load_sequence_file` -> `None` (файл не найден: `Sequence_ParseFile`/`Sequence_Init`/`Sequence_OnLevelLoad` тихо возвращают `Ok`, как C при неудачном `FS_LoadFile`);
  - `random_long(min, _max)` -> `min` (детерминированно и всегда в включительном диапазоне при `min <= max`; `Sequence_PickSentence` с дефолтом берёт первое предложение);
  - `log_info` -> тихий no-op.
- Собственная логика секвенсора уже была реальной и не менялась: парсер `.seq`,
  очередь команд записи, `Sequence_CalcEntryDuration` (сумма `delay`),
  `Sequence_IsEntrySafe`/`Sequence_DoesEntryContainInfiniteLoop` (тайминг
  бесконечного повтора), expand gosub, flatten, purge.
- Добавлены unit-тесты (было 0): нейтральные дефолты хуков без паники,
  `Init`/`ParseFile`/`OnLevelLoad` с дефолтными хуками = no-op `Ok`,
  `PickSentence` с дефолтом = первое предложение, тайминг/infinite-loop на
  синтетических записях, разбор реального буфера `%timed { #pause=1.25 #pause=0.75 }` -> duration 2.0.
- Проверка: `CARGO_TARGET_DIR=/tmp/opencode/real-w2b057 cargo test` — GREEN,
  5 passed / 0 failed (doc-tests 0). `todo!`/`unimplemented!`/`panic!` в `src/lib.rs`: 0.
