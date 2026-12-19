# W1-B042 — SUMMARY (сгенерирован оркестратором)

PASS 1 порт готов; FIX PASS W1-B042: cargo test GREEN (см. секцию FIX ниже).

Port of `xash3d/engine/common/net_encode.c` (2016 lines) + `net_encode.h` (124 lines): delta-compression of network messages (usercmd / event / movevars / clientdata / weapon_data / entity_state) over a bit buffer, exactly as in C (1 changed-bit per field, LSB-first bits, signed ints = low `n-1` bits + sign bit last, delta tables parsed from `delta.lst`, table sync via `svc_deltatable`).  Deviatio

## API
- функций (pub fn): 79 — BF_CheckOverflow, BF_Clear, BF_GetData, BF_ReadBitAngle, BF_ReadBitLong, BF_ReadByte, BF_ReadFloat, BF_ReadOneBit, BF_ReadSBitLong, BF_ReadString, BF_ReadStringExtBytes, BF_ReadUBitLong, BF_ReadWord, BF_SeekToBit, BF_WriteBitAngle, BF_WriteBitLong, BF_WriteByte, BF_WriteChar, BF_WriteFloat, BF_WriteOneBit, BF_WriteSBitLong, BF_WriteString, BF_WriteUBitLong, BF_WriteUBitLongExt, BF_WriteWord, COM_ParseFile, Delta_AddEncoder, Delta_AddField, Delta_ClampIntegerField, Delta_CompareField, Delta_CustomEncode, Delta_FindField, Delta_FindFieldInfo, Delta_FindStruct, Delta_FindStructByDelta, Delta_FindStructByEncoder, Delta_FindStructByIndex, Delta_IndexForFieldInfo, Delta_Init, Delta_InitClient
- типов (pub struct/enum/trait/type): 32 — Clientdata, Color24, DeltaEncodeFn, DeltaField, DeltaFieldInfo, DeltaInfo, DeltaState, EntityState, EventArgs, Movevars, ScriptParser, Sizebuf, Usercmd, WeaponData, byte, clientdata_t, color24, delta_field_t, delta_info_t, delta_t, entity_state_t, event_args_t, movevars_t, pfnDeltaEncode, qboolean, sizebuf_t, uint, usercmd_t, vec3_t, vec_t, weapon_data_t, word
- констант (pub const): 29

NEEDS: dedup локальных типов с skeleton crate при интеграции (помечены в коде).

## FIX (E0502, BATCH_TEST_REPORT2.md §W1-B042)

Исправлено (только `batches/W1-B042/`, `src/lib.rs` и публичный API не тронуты):

1. `examples/dbg.rs:22` — собственно E0502 `cannot borrow 'data' as immutable because it is also borrowed as mutable`: `Sizebuf::new(&mut data, ..)` держит `&mut data` в `bf.p_data`, а строка печатала `&data[..8]`. Заменено на `&bf.BF_GetData()[..8]` (`BF_GetData(&self) -> &[u8]` возвращает тот же `p_data`; семантика та же, паттерн уже использовался в тестах).
2. После починки компиляции тесты впервые дошли до запуска и вскрылись 2 бага в самих тестах (`tests/delta.rs`, либа права — `cargo run --example dbg` с той же логикой даёт `out health=75 attack=11`):
   - `clientdata_timewindow_8_and_float_trunc`, `event_velocity_auto_added`: отсутствовал `bf.BF_SeekToBit(0)` между write и read (`read_all_fields` курсор не перематывает; read с конца читал нули → копировался `from`). Добавлен seek в обоих тестах.
   - `event_velocity_auto_added`: в `to` не заполнялся `velocity[0]` (оставался 0.0 при `from`=3.0 → поле changed → read давал 0.0 вместо ожидаемых по комментарию теста unchanged-3.0). Добавлен `put_f32(&mut to, ov, 3.0)`.

Проверка (`cargo test` в `batches/W1-B042/`, дословно):

```
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

Итого 16 passed / 0 failed (6 unit в `src/lib.rs` + 10 в `tests/delta.rs`).

Остаточные стабы/NEEDS (без изменений): `delta_load_file_stub` — `todo!` (FS_LoadFile("delta.lst"), VFS-зависимость движка); `panic!` в `table_or_panic`/`MSG_WriteDeltaEntity` при неинициализированной/отсутствующей таблице (аналог C `Sys_Error`); dedup локальных типов (`Sizebuf`, алиасы `byte`/`word`/…) с skeleton crate при интеграции.

## REALIZATION (W1-B042 cleanup)

`todo!()` убран (единственный в батче), только `batches/W1-B042/`, публичный API сохранён:

- `src/lib.rs`: новый `pub fn delta_load_file(path: &str) -> Result<Vec<u8>, String>` — реальное `std::fs::read` (C: `FS_LoadFile(DELTA_PATH="delta.lst")` в `Delta_InitFields`, net_encode.c:743); ошибка чтения → `Err("DELTA_Load: couldn't load file <path>: <e>")` (C: `Sys_Error` на той же строке). Новый `DeltaState::Delta_InitFromFile(path, large_coord) -> Result<(), String>` — читает файл и парсит в существующие delta-структуры через `Delta_Init`/`Delta_InitFields`; при ошибке чтения `self` не тронут.
- `delta_load_file_stub(_path: &str) -> Vec<u8>` — сигнатура/имя без изменений, тело теперь реальное чтение через `delta_load_file`; на ошибке возвращает пустой Vec (инфоллибельная сигнатура не может передать Err; пустой скрипт = `Delta_Init(b"",..)`-дефолты). Никаких `todo!()`/`panic!` в загрузке файла.
- `tests/delta.rs`: +1 тест `delta_load_file_reads_script_and_missing_is_neutral` — пишет реальный `delta.lst` во временный файл, проверяет `delta_load_file` == скрипт, `delta_load_file_stub` == скрипт, `Delta_InitFromFile` заполняет `usercmd_t` (1 поле `msec`); отсутствующий файл → `Err` с `DELTA_Load: couldn't load file` / пустой Vec от стаба / `Err` от `Delta_InitFromFile`, без паники.

Проверка (`CARGO_TARGET_DIR=/tmp/opencode/real-w1b042 cargo test` в `batches/W1-B042/`):

```
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

Итого 17 passed / 0 failed (6 unit + 11 в `tests/delta.rs`, было 16). `grep todo!` по `src/ tests/ examples/` — пусто. Остальные NEEDS без изменений: `panic!` в `table_or_panic`/`MSG_WriteDeltaEntity` (C `Sys_Error`-аналоги), dedup локальных типов при интеграции.
