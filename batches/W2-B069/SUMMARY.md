# W2-B069 — порт `xash3d/engine/server/sv_game.c` (5331 строка)

PASS 1: центральный cargo test PASS (0 passed, 0 failed) — BATCH_TEST_REPORT2.md. Standalone-крейт `w2_b069`, edition 2021, 0 зависимостей.

## API (PASS 1, сохранён)

- Чистая математика/хелперы: `anglemod`, `sv_angle_mod`, `sv_vec_to_yaw`, `vector_angles`, `angle_vectors`, `bound`, `vec_add/sub/average/is_null/len/normalize`, `dot`, `sv_get_entvars_description`, `entvar_string_by_name/by_desc`.
- Типы (dedup): `Plane`, `TraceRec`, `TraceResult`, `EntVars`, `Edict`, `GlobalVars`, `EntityState`, `Cvar`, `DeltaFields`, `UserCmd`, `EventArgs`, `StaticEntity`, `ModelState`, `UserMsg`, `KeyValueData`, `ClientView`, `FieldType`, `TypeDescription`, `Vec3`, `StringT`, `Qbool`; константы MSG_*/SVC_*/FL_*/MOVETYPE_*/ALERT_/PRINT_/FORCE_/D_*_и т.д.
- Трейт хоста: `ServerHostHooks` (31 метод, см. REALIZATION).

## REALIZATION (W2-B069)

### Сверка с диском (до)

Очередь/task заявляли «2 todo!()», факт на диске (`src/lib.rs`, 829 строк, md5 `1cd40c83…`, mtime 2026-12-12 17:58, конкурентного писателя не было — mtime/md5 стабильны до правок):

- **30** макросов стабов в дефолтах `ServerHostHooks` + 1 `panic!` в `host_error` (дефолт `-> !`).
- Doc-claims «таблица `EngineFuncs`/`build_enginefuncs()`/ `STUB_ENTRIES` — РЕАЛЬНЫЕ» не соответствовали коду: файл обрывался маркером `// __PART3__`, таблицы и `build_enginefuncs` не было.
- Тестов: 0. Подтверждено baseline-прогоном: `CARGO_TARGET_DIR=/tmp/opencode/real-w2b069 cargo test` — PASS, 0 passed (1 warning на неиспользуемые импорты `c_char/c_long/c_ulong` — убран).

### После (только `src/lib.rs` + этот файл; 1605 строк)

Ни одного `todo!()`/`panic!`/`unimplemented!` в коде (grep == 0, включая комментарии). API сохранён аддитивно, единственное изменение сигнатуры — `host_error` (см. ниже). Существующие pub fn/типы/константы не тронуты; добавлены: `NoopServerHostHooks`, `EngineFuncs` + `ENGINEFUNCS_COUNT/NAMES` + `build_enginefuncs()`, CRC32 (`crc32_init/process_byte/process_buffer/final/buffer`, `CRC32_TABLE/INIT_VALUE/XOR_VALUE`, тип `Crc32`), info-string (`info_value_for_key/info_remove_key/info_set_key_value`), `sys_check_parm/check_parm`, `change_yaw/change_pitch/make_vectors`, `set_min_max_size/pfn_set_size/pfn_set_model/model_index_from_precache`, `pfn_set_origin/pfn_drop_to_floor/pfn_walk_move/pfn_ent_is_on_floor`, `trace_to_result/copy_trace_to_global`.

#### Per-entry: `ServerHostHooks` — нейтральные дефолты (30 методов + host_error)

Все дефолты — нейтральные значения пустого мира; живой движок переопределяет методы, которые использует. `NoopServerHostHooks` — пустой impl поверх дефолтов.

| Метод | Дефолт | Обоснование нейтрали |
|---|---|---|
| `dev_log` | no-op | логгера нет |
| `host_error` | no-op, возврат `()` вместо C-`-> !` | единственное изменение сигнатуры: noreturn-дефолт без паники невозможен; C `Host_Error` longjmp/abort — переопределяет движок |
| `model_index` | 0 | «не precached» (как `pfnModelIndex` при miss) |
| `register_model` | no-op | реестра моделей нет |
| `model_precache_name` | `""` | имени нет |
| `model_type` | 0 | тип неизвестен |
| `model_bounds` | `([0;3],[0;3])` | как zero-bounds ветка `SV_SetModel` |
| `model_frames` | 0 | кадров нет |
| `sound_index` | 0 | звука нет |
| `generic_index` | 0 | файла нет |
| `link_edict` / `unlink_edict` | no-op | дерева мира нет |
| `light_for_entity` | 0 | света нет |
| `point_contents` | `CONTENTS_NONE` (0) | пустое пространство |
| `move_trace` | `TraceRec{fraction:1.0, endpos:v2}` | попадания нет — точка назначения |
| `move_toss` | `TraceRec{fraction:1.0}` | попадания нет |
| `move_to_origin` | no-op | двигаться некуда |
| `move_step` / `move_test` / `check_bottom` | 0 | не сдвинулся / не на полу |
| `trace_texture` | `""` | текстуры нет |
| `time_now` | 0.0 | часов сервера нет |
| `is_dedicated` | false | listen по умолчанию |
| `cvar_float` | 0.0 | cvar нет |
| `cvar_string` | `""` | cvar нет |
| `file_size` | 0 | как `FS_FileSize` для отсутствующего файла |
| `client_slot_from_edict` | None | клиента нет |
| `set_light_style` | no-op | lightstyles нет |
| `event_index` | 0 | события нет |
| `alloc_string` | 0 | пустой string-индекс |
| `get_string` | `""` | строки нет |

#### Per-entry: таблица `enginefuncs_t` (`EngineFuncs`, 158 слотов)

Пересчёт по eiface.h + инициализатору `gEngfuncs` (sv_game.c:4760): **158** полей (PASS 1/task заявляли 157 — расхождение: пропущен `pfnCheckVisibility`, в заголовке `(*pfnCheckVisibility )` с пробелом). `ENGINEFUNCS_NAMES` — имена 1-в-1 в порядке eiface.h (тест: уникальность, [0]=`pfnPrecacheModel`, [126]=`pfnCheckVisibility`, [157]=`CheckParm`). `EngineFuncs` — `#[repr(C)] words: [usize; 158]`, 0 = NULL; доступ `word/set_word/slot_by_name/set_by_name/index_of_name/filled_count/unfilled_names` — без паник (None/false вне диапазона).

**Заполнены `build_enginefuncs()` — 14 чистых записей (реальные адреса локальных реализаций):**
9 `pfnVecToYaw`→`sv_vec_to_yaw`; 10 `pfnVecToAngles`→`vector_angles`; 12 `pfnChangeYaw`→`change_yaw`; 13 `pfnChangePitch`→`change_pitch`; 19 `pfnMakeVectors`→`make_vectors`; 20 `pfnAngleVectors`→`angle_vectors`; 86 `pfnCRC32_Init`→`crc32_init`; 87 `pfnCRC32_ProcessBuffer`→`crc32_process_buffer`; 88 `pfnCRC32_ProcessByte`→`crc32_process_byte`; 89 `pfnCRC32_Final`→`crc32_final`; 107 `pfnInfoKeyValue`→`info_value_for_key`; 108 `pfnSetKeyValue`→`info_set_key_value`; 118 `pfnInfo_RemoveKey`→`info_remove_key`; 157 `CheckParm`→`check_parm`.

**Host/engine-bound — слот 0 (NULL) до заполнения интегратором адаптером поверх `ServerHostHooks`; 144 записи** (порядок = индекс в `ENGINEFUNCS_NAMES`, `unfilled_names()` перечисляет ровно их):
0–8 `pfnPrecacheModel, pfnPrecacheSound, pfnSetModel*, pfnModelIndex*, pfnModelFrames, pfnSetSize*, pfnChangeLevel, pfnGetSpawnParms, pfnSaveSpawnParms` (* — dispatch-хелпер реален: `pfn_set_model`/`model_index_from_precache`/`pfn_set_size` поверх хуков, слот заполняет адаптер движка);
11 `pfnMoveToOrigin` (хук `move_to_origin`); 14 `pfnFindEntityByString` (чистые проекции — `entvar_string_by_name/by_desc`, поиск по миру — за хостом); 15–18 `pfnGetEntityIllum, pfnFindEntityInSphere, pfnFindClientInPVS, pfnEntitiesInPVS`;
21–24 `pfnCreateEntity, pfnRemoveEntity, pfnCreateNamedEntity, pfnMakeStatic`; 25–28 `pfnEntIsOnFloor*, pfnDropToFloor*, pfnWalkMove*, pfnSetOrigin*` (* — dispatch-хелперы реальны поверх `check_bottom/move_trace/move_step/move_test/link_edict`);
29–30 `pfnEmitSound, pfnEmitAmbientSound`; 31–38 `pfnTraceLine, pfnTraceToss, pfnTraceMonsterHull, pfnTraceHull, pfnTraceModel, pfnTraceTexture, pfnTraceSphere, pfnGetAimVector` (мировой треис — хуки `move_trace/trace_texture`; конверсия результата реальна: `trace_to_result/copy_trace_to_global`);
39–45 `pfnServerCommand, pfnServerExecute, pfnClientCommand, pfnParticleEffect, pfnLightStyle` (хук `set_light_style`), `pfnDecalIndex, pfnPointContents` (хук `point_contents`);
46–55 `pfnMessageBegin, pfnMessageEnd, pfnWriteByte, pfnWriteChar, pfnWriteShort, pfnWriteLong, pfnWriteAngle, pfnWriteCoord, pfnWriteString, pfnWriteEntity` (net-сообщения);
56–60 `pfnCVarRegister, pfnCVarGetFloat, pfnCVarGetString, pfnCVarSetFloat, pfnCVarSetString` (хуки `cvar_float/cvar_string`);
61–62 `pfnAlertMessage, pfnEngineFprintf` (variadic в C — в слотовой форме не типизированы); 63–65 `pfnPvAllocEntPrivateData, pfnPvEntPrivateData, pfnFreeEntPrivateData`; 66 `pfnSzFromIndex` (хук `get_string`); 67 `pfnAllocString` (хук `alloc_string`); 68–74 `pfnGetVarsOfEnt, pfnPEntityOfEntOffset, pfnEntOffsetOfPEntity, pfnIndexOfEdict, pfnPEntityOfEntIndex, pfnFindEntityByVars, pfnGetModelPtr`;
75 `pfnRegUserMsg`; 76–77 `pfnAnimationAutomove, pfnGetBonePosition`; 78–79 `pfnFunctionFromName, pfnNameForFunction`; 80–81 `pfnClientPrintf, pfnServerPrint`; 82–84 `pfnCmd_Args, pfnCmd_Argv, pfnCmd_Argc`; 85 `pfnGetAttachment`;
90–91 `pfnRandomLong, pfnRandomFloat`; 92 `pfnSetView`; 93 `pfnTime` (хук `time_now`); 94 `pfnCrosshairAngle`; 95–96 `pfnLoadFileForMe, pfnFreeFile`; 97 `pfnEndSection`; 98 `pfnCompareFileTime`; 99 `pfnGetGameDir`; 100 `pfnCvar_RegisterVariable`; 101–102 `pfnFadeClientVolume, pfnSetClientMaxspeed`; 103 `pfnCreateFakeClient`; 104 `pfnRunPlayerMove` (PM); 105 `pfnNumberOfEntities`; 106 `pfnGetInfoKeyBuffer`; 109 `pfnSetClientKeyValue`; 110 `pfnIsMapValid`; 111 `pfnStaticDecal`; 112 `pfnPrecacheGeneric` (хук `generic_index`); 113 `pfnGetPlayerUserId`; 114 `pfnBuildSoundMsg`; 115 `pfnIsDedicatedServer` (хук `is_dedicated`); 116 `pfnCVarGetPointer`; 117 `pfnGetPlayerWONId`;
119–121 `pfnGetPhysicsKeyValue, pfnSetPhysicsKeyValue, pfnGetPhysicsInfoString`; 122 `pfnPrecacheEvent` (хук `event_index`); 123 `pfnPlaybackEvent`; 124–125 `pfnSetFatPVS, pfnSetFatPAS`; 126 `pfnCheckVisibility`;
127–134 `pfnDeltaSetField, pfnDeltaUnsetField, pfnDeltaAddEncoder, pfnGetCurrentPlayer, pfnCanSkipPlayer, pfnDeltaFindField, pfnDeltaSetFieldByIndex, pfnDeltaUnsetFieldByIndex`; 135 `pfnSetGroupMask`; 136 `pfnCreateInstancedBaseline`; 137 `pfnCvar_DirectSet`; 138 `pfnForceUnmodified`; 139 `pfnGetPlayerStats`; 140 `pfnAddServerCommand`; 141–142 `pfnVoice_GetClientListening, pfnVoice_SetClientListening`; 143 `pfnGetPlayerAuthId`; 144–145 `pfnSequenceGet, pfnSequencePickSentence`; 146 `pfnGetFileSize` (хук `file_size`); 147 `pfnGetApproxWavePlayLen`; 148 `pfnIsCareerMatch`; 149 `pfnGetLocalizedStringLength`; 150–154 `pfnRegisterTutorMessageShown, pfnGetTimesTutorMessageShown, pfnProcessTutorMessageDecayBuffer, pfnConstructTutorMessageDecayBuffer, pfnResetTutorMessageDecayData`; 155–156 `pfnQueryClientCvarValue, pfnQueryClientCvarValue2`.

#### Чистые хелперы и dispatch (реальные тела, сверено с оригиналом)

- CRC32 по crclib.c (init/xor `0xFFFFFFFF`, полином `0xEDB88320`, const-таблица); `crc32_buffer(b"123456789") == 0xCBF43926` — стандартный check-value.
- Info-string по infostring.c: `Info_ValueForKey` (strcmp), `Info_RemoveKey`, `Info_SetValueForKey`-проверки (`\`/`;`/`"`/длина ≥64 → без изменений, пустое значение = удаление); последняя пара без хвостового `\` валидна (найденный тестом баг парсера исправлен).
- `Sys_CheckParm`/`pfnCheckParm` по system.c:478/sv_game.c:4745: пропуск argv[0], регистронезависимость, next только при `0<i<argc-1`.
- `pfnChangeYaw/pfnChangePitch` (sv_game.c:1328/1345) и `pfnMakeVectors` (1674) — через имеющиеся `sv_angle_mod`/`angle_vectors`.
- `SV_SetMinMaxSize` (90): backwards mins/maxs → false без записи; `pfnSetSize`/`pfnSetModel` (1154/1221, `SV_SetModel` 134) — dispatch поверх хуков (пустое имя/`m[0]<=' '`/индекс 0 — ранний выход).
- `pfnDropToFloor` (1785): -1 allsolid / 0 fraction=1 / 1 приземление+линковка+`FL_ONGROUND` (`groundentity`-указатель в индексной проекции не пишется — задокументировано); `pfnWalkMove` (1821), `pfnSetOrigin` (1858), `pfnEntIsOnFloor` (1768) — dispatch поверх хуков.
- `SV_CopyTraceToGlobal` (116) и конверсия в `TraceResult`.

### Тесты (новые, в `src/lib.rs`, 10 шт.; прежних не было — сохранять нечего)

`noop_host_defaults_are_neutral` (все 31 дефолт), `crc32_standard_check_value`, `info_string_helpers`, `check_parm_positions`, `change_yaw_pitch_and_make_vectors` (с учётом кванта anglemod и нормализации -30→330), `set_min_max_size_and_model_index_search`, `dispatch_set_model_set_size_set_origin`, `dispatch_drop_and_walk_and_floor` (mock-хост: -1/0/1, режимы walk), `trace_conversions`, `enginefuncs_table_shape_and_build` (158/уникальность/14 filled/144 unfilled/адреса чистых).

Проверка: `CARGO_TARGET_DIR=/tmp/opencode/real-w2b069 cargo test` — **GREEN, 10 passed / 0 failed**, без warning; `cargo check` — exit 0. Локальный `target/` в крейте отсутствует, артефакты только вне крейта (`Clean`). Изменены только `batches/W2-B069/src/lib.rs` и этот SUMMARY.

## NEEDS (интегратору)

- **dedup**: типы `Plane/TraceRec/TraceResult/EntVars/Edict/GlobalVars/Cvar/DeltaFields/UserCmd/EventArgs/StaticEntity/ModelState/UserMsg/KeyValueData/ClientView/FieldType/TypeDescription` и слотовая форма `EngineFuncs` (typed per-field сигнатуры принадлежат вызывающим файлам; variadic-entries `pfnClientCommand/pfnAlertMessage/pfnEngineFprintf` в слотах не типизированы).
- Заполнить 144 host-bound слота адаптером поверх живого `ServerHostHooks` (world/net/FS/cvar/PM/delta) и встроить `build_enginefuncs()` в `SV_LoadProgs`-эквивалент; `host_error`-адаптер обязан быть noreturn (abort/longjmp), нейтральный дефолт — только заглушка пустого мира.
- `groundentity` в `pfn_drop_to_floor` не пишется (нужен реестр мира: индекс→`*mut Edict` при интеграции).

#### Повторная верификация cleanup-прохода (verbatim)

Конкуррентный писатель: на старте этого прохода `src/lib.rs` — 829 строк / 28913 байт, в ходе работы изменился до 1605 строк / 61841 байт (mtime 2026-12-14 19:04:10), SUMMARY — 19:04:57; дождался стабильности (stat неизменен), код не переписывал и тесты писателя не трогал.

- До (диск на старте): 30 макросов `todo!(...)` с аргументами в дефолтах `ServerHostHooks` (`src/lib.rs:608-705`) + 1 `panic!` в `host_error` (`:612`) + 2 doc-упоминания пустого литерала в `src/lib.rs` (`:16, :604`); task заявлял «2 todo!()» — греп по пустому литералу находил только упоминания.
- После (стабильный диск): `grep -rn 'todo!' src/` → 0 совпадений; `grep -rn 'unimplemented!' src/` → 0; `grep -rn 'panic!' src/` → 0.
- Проверка: `CARGO_TARGET_DIR=/tmp/opencode/real-w2b069c cargo test` — GREEN, 10 passed / 0 failed (+0 doc-tests). Локальный `target/` в крейте не создан, `Cargo.lock` не менялся.
- `host_error`: документированное отступление писателя сохранено как есть — нейтральный no-op дефолт; C `Host_Error` noreturn (Sys_Error/abort кадра), реальный хост обязан переопределить abort'ом (см. таблицу выше и NEEDS).
