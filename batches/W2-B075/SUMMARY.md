# W2-B075 — sv_save.c (fix pass)

## Результат

- База: 11 passed / 1 failed / 12 всего (`field_codec_game_header_roundtrip_and_get_comment`, `comment=<unknown version>`).
- После фикса: `cargo test` — **12 passed / 0 failed / 12 всего** (doc-tests: 0). Тест не менялся — он C не противоречит (`[quick]`-префикс, дата в `comment[CS_SIZE..]`, roundtrip `gh2 == gh` — как в C), чинен только код порта.

## Отклонения от C, найденные при сверке

1. **Имена полей.** Дескрипторы порта брали `field_name` из snake_case Rust-полей (`map_name`, `skill_level`, ...), а писатель пишет имя токеном в файл. В C имена — из TYPEDESCRIPTION (`mapName`, `comment`, `mapCount`; `skillLevel`, `entityCount`, ... — `gGameHeader`/`gSaveHeader`/`gAdjacency` в sv_save.c). `SV_GetComment` ищет именно `mapName` — поле не находилось, `name` пуст, итог `<unknown version>`. Это и был падающий тест.
2. **Конверт записи.** Порт выдумывал свой: `short recordSize(=1+поля), short token, byte count`. Настоящий `CSave::WriteFields` (hl.dll): `BufferHeader(pname, sizeof(int))` = `short 4, short token(pname)`, затем `int actualCount`, пустые поля не пишутся (`DataEmpty`); каждое поле — `BufferHeader(fieldName, size)` + payload.
3. **`SV_GetComment`.** Порт подгонял парсер под выдуманный конверт (`p += 1`). C делает `nNumberOfFields = (int)*pData; pData += nFieldSize` — пропуск int count целиком (первый short записи = 4).

## Что исправлено (только `src/lib.rs`)

- `fdesc_c!`: `field_name` = C-имя из TYPEDESCRIPTION, offset — по Rust-полю. Применено к GAME_HEADER_DESC, SAVE_HEADER_DESC, ADJACENCY_DESC (у LIGHTSTYLE/ETABLE/ENTVARS имена и так совпадали с C).
- `StandardFieldCodec::write_fields`: заголовок `(short 4, token)`, `i32 actualCount`, пустые поля пропускаются (аналог `DataEmpty`: payload из нулей; для FIELD_STRING — пустая строка, для FLOAT/TIME — нулевые биты).
- `StandardFieldCodec::read_fields`: `i32` count вместо `u8`, отсутствие поля = значение по умолчанию (как очистка приёмника в C), сопоставление имени поля — case-insensitive (как `stricmp` в `CRestore::ReadField`).
- `sv_get_comment`: `p += nFieldSize` как в C; проверка границы осталась только как защита от OOB на битом файле (в C там UB).

## Сознательно не тронуто (прежние отклонения, вне падавшего теста)

- Токены: порт выделяет индексы последовательно (`define_symbol_auto`), C — `TokenHash` по хэшу; таблица токенов в файле делает формат читаемым обоими сторонами, индексы могут отличаться.
- FIELD_STRING payload при TOKENIZE и ENTVARS PositionVector (landmark-сдвиг): как и раньше, NEEDS (в этих дескрипторах PositionVector нет; `EntvarsMini` — только строки).
- `read_fields` не сверяет имя записи с ожидаемым (C сравнивает хэш и перематывает назад); трейт возвращает `Vec<FieldValue>` без bool.

## Верификация

- `cargo test` в `batches/W2-B075`: 12 passed / 0 failed.
- Дополнительно интероп: вручную собранные байты в формате C `WriteFields` (count=2, пустой `mapCount` пропущен DLL-писателем) — `read_fields` и `sv_get_comment` их разобрали (1/1 отдельным прогоном; в постоянный набор тест не включён).
