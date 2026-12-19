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

### Baseline (DLL HANDSHAKE, до): `CARGO_TARGET_DIR=/tmp/opencode/rt-w2b069dll cargo test` — **GREEN, 10 passed / 0 failed** (0 doc-tests). Артефакт baseline в крейт не писался.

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

## DLL HANDSHAKE (SV_LoadProgs, sv_game.c:5183-5331)

### Аудит до

- `build_enginefuncs()`: **14** живых слотов адресами чистых тел — 9 `pfnVecToYaw`, 10 `pfnVecToAngles`, 12 `pfnChangeYaw`, 13 `pfnChangePitch`, 19 `pfnMakeVectors`, 20 `pfnAngleVectors`, 86 `pfnCRC32_Init`, 87 `pfnCRC32_ProcessBuffer`, 88 `pfnCRC32_ProcessByte`, 89 `pfnCRC32_Final`, 107 `pfnInfoKeyValue`, 108 `pfnSetKeyValue`, 118 `pfnInfo_RemoveKey`, 157 `CheckParm`. Остальные **144** — NULL до адаптера интегратора (полный список — в таблице «Per-entry» выше; `unfilled_names()` перечисляет ровно их).
- `DLL_FUNCTIONS`/`NEW_DLL_FUNCTIONS` в порте отсутствовали.
- `GlobalVars` — Rust-проекция полей sv_game.c, **НЕ** byte-layout `globalvars_t` (progdefs.h): пропущены `frametime/force_retouch/mapname/startspot/deathmatch/coop/teamplay/serverflags/found_secrets/changelevel/cdAudioTrack/pStringBase/pSaveData/vecLandmarkOffset`, `Vec3` вместо `[f32;3]`, `trace_ent` представлен `trace_ent_index: c_int`. Передавать DLL его нельзя.
- C-ход SV_LoadProgs: `Com_LoadLibrary` → resolve `GetEntityAPI/GetEntityAPI2/GetNewDLLFunctions` (нет обоих API = fail) → `GiveFnptrsToDll(&gpEngfuncs, svgame.globals)` → `GetNewDLLFunctions(&dllFuncs2, &1)` (опц.) → `GetEntityAPI2(&dllFuncs, &140)` с фолбэком `GetEntityAPI(&dllFuncs, 140)` → `pfnGameInit()` → `SV_InitClientMove`. `GiveFnptrsToDll` — **void** (`sv_game.c:38-41`), возврата int нет.
- Экспорты cs_amd64.so (ReGameDLL): `GiveFnptrsToDll@@REGAMEDLL_ABI_1.0`, `GetEntityAPI@@…`, `_Z13GetEntityAPI2P13DLL_FUNCTIONSPi@@…` (mangled!), `GetNewDLLFunctions@@…`. Прямого `GetEntityAPI2` нет — нужен mangled-фолбэк.

### Что реализовано (`src/lib.rs`, аддитивно; `build_enginefuncs`/прежние тесты не тронуты)

- `CGlobalVars` — byte-faithful `globalvars_t` (progdefs.h): `#[repr(C)]`, 31 поле в порядке заголовка, `string_t = c_int`, на 64-bit Linux **size 192**, `trace_ent` оффсет **120**, `max_entities` **156**, `vec_landmark_offset` **176** (assert в тесте `cglobalvars_layout_is_byte_faithful`; платформа — 64-bit: `target_pointer_width=64`).
- `DllFunctionsRaw` (50 слов, `DLL_FUNCTIONS`, eiface.h:396-478) + `DLL_FUNCTIONS_NAMES` + аксессоры `pfn_game_init/pfn_spawn/pfn_think/pfn_client_connect/pfn_server_activate/pfn_start_frame/pfn_get_game_description`; `NewDllFunctionsRaw` (5 слов, `NEW_DLL_FUNCTIONS`, eiface.h:485-494) + `NEW_DLL_FUNCTIONS_NAMES`.
- FFI-типы: `GiveFnptrsFn = unsafe extern "C" fn(*mut EngineFuncs, *mut CGlobalVars)` (void в C), `GetEntityApiFn(*mut DllFunctionsRaw, c_int) -> c_int`, `GetEntityApi2Fn(*mut DllFunctionsRaw, *mut c_int) -> c_int`, `GetNewDllFunctionsFn(*mut NewDllFunctionsRaw, *mut c_int) -> c_int`, `GameInitFn = unsafe extern "C" fn()`, `GetGameDescriptionFn`, `SpawnFn`, `ThinkFn`.
- `stub_enginefuncs_table()` — все **158/158** слотов живые: 14 чистых из `build_enginefuncs()` + нейтральные стабы (возврат 0/`0.0f`-биты/указатель в статический 1024-байт буфер/4096-байт fat-buffer, счётчики хитов в `STUB_HITS`) на 144 host-bound. Единая форма стабов `extern "C" fn(usize×8) -> usize` — ABI-безопасна для void/f32/ptr-возвратов на x86_64 SysV (return в RAX/XMM0).
- `handshake_game_dll(handle: usize, call_game_init: bool) -> Result<GameDllHandshake, HandshakeError>` — порядок C: dlsym 4 экспортов (`GetEntityAPI2` — с mangled-фолбэком `_Z13GetEntityAPI2P13DLL_FUNCTIONSPi`) → `GiveFnptrsToDll` → `GetNewDLLFunctions` (если есть) → `GetEntityAPI2`, фолбэк `GetEntityAPI` → проверка `pfnGameInit != 0` → опц. `pfnGameInit()`. Таблицы — в `Box` (адрес стабилен, как `gpEngfuncs/gpGlobals`); хэндл НЕ закрывается (владение у вызывающего). `HandShakeError`: `NullHandle/MissingGiveFnptrsToDll/MissingEntityApi/GameInitNull(+GiveFnptrsReturnedZero — задел)`.
- `handshake_game_dll_at_path(path, call_game_init)` — dlopen через `w3_b081::dlopen_native` → хендшейк; при ошибке хэндл закрывается сам.
- Cargo.toml батча: добавлена зависимость `w3_b081 = { path = "../W3-B081" }` (dlopen/dlsym/dlclose_native).

### Layout таблиц

- `enginefuncs_t`: 158 pointer-sized слотов, порядок `ENGINEFUNCS_NAMES` (eiface.h:102-278), 1264 байта на 64-bit.
- `DLL_FUNCTIONS`: 50 pointer-sized слотов (eiface.h), 400 байт на 64-bit; артефакт на cs_amd64.so: заполнены все 50 (0..49), слова 50..55 пробы = NULL — таблица кончается после `pfnAllowLagCompensation` (idx 49).
- `NEW_DLL_FUNCTIONS`: 5 слотов, 40 байт; на cs_amd64.so живы `pfnOnFreeEntPrivateData`, `pfnGameShutdown`; `pfnShouldCollide = NULL`.
- `globalvars_t`: 192 байта (см. выше).

### Живой прогон (cs_amd64.so, только чтение)

**ДОХОДИТ до `pfnGameInit` — ДА.** Два независимых проба (C-стенд вне крейта + Rust-тест `handshake_live_cs_dll_reaches_game_init`):

- Множество имён слотов из этого `ENGINEFUNCS_NAMES` не имеет никакого эффекта — таблица заполнена по индексам стабов.

- `GetEntityAPI2` ret=1, версия осталась 140; `GetNewDLLFunctions` ret=1, версия 1; `dllapi.pfnGameInit/pfnSpawn/pfnThink/pfnClientConnect != 0`; после `pfnGameInit()` процесс жив, `pfnGetGameDescription()` вернул читаемую строку.
- С NULL-таблицей (все слоты 0) тот же стенд сегфолтился в `pfnGameInit` (exit 139) — стабы обязательны до первого вызова GameInit.
- `pfnGameInit` cs_amd64.so трогает ровно 8 enginefuncs-слотов: **39 `pfnServerCommand`, 40 `pfnServerExecute`, 56 `pfnCVarRegister`, 81 `pfnServerPrint`, 99 `pfnGetGameDir`, 115 `pfnIsDedicatedServer`, 116 `pfnCVarGetPointer`, 140 `pfnAddServerCommand`** (per-slot distinct-стабы в C-пробе; Rust-тест assert'ит те же 8 по хитам).
- DLL при загрузке печатает в stderr `Error: …/filesystem_stdio.so: cannot open shared object file` — статический инициализатор ReGameDLL ищет filesystem_stdio.so рядом; на хендшейк не влияет (лог, не abort).
- Блокеров нет. Не сделано (вне батча): `Mod_InitStudioAPI`, `SV_InitPhysicsAPI`, `SV_InitClientMove`, аллокация edicts/`maxEntities`/`maxClients` в globals (C:5298-5328) — это пост-хендшейк работа движка, интегратор ставит `globals.max_entities/max_clients` сам до `pfnServerActivate`.

### Спека для интегратора (W2-B070 `load_progs`)

Вызывать из `load_progs` (после `probe_game_dll` / вместо неё):

```rust
use w2_b069::{handshake_game_dll, handshake_game_dll_at_path, GameDllHandshake};
// game_dll_handle уже открыт w3_b081::dlopen_native (как сейчас в probe_game_dll):
let hs: GameDllHandshake = unsafe { handshake_game_dll(handle, /*call_game_init*/ false)? };
// call_game_init=true допустим только после замены 144 стабов живыми
// телами поверх ServerHostHooks; таблицы=&hs.enginefuncs / &hs.globals,
// dllapi=&hs.dllapi (pfn_game_init/pfn_spawn/pfn_think/pfn_client_connect…),
// newdll=&hs.newdll; хэндл НЕ закрывать до шатдауна игры (dlclose в unload_progs).
```

- Ошибка хендшейка (`HandshakeError`) — честный `false` из `load_progs` с логом; `MissingGiveFnptrsToDll`/`MissingEntityApi` — битая DLL.
- До `pfnGameInit()` интегратор обязан: (1) заменить стабы слотов 144 host-bound живыми адаптерами (или подтвердить, что нейтральные дефолты достаточны для его мира); (2) выставить `hs.globals.max_entities/max_clients` (C:5307-5308); (3) аллоцировать edicts. После — `hs.dllapi.pfn_server_activate(edicts, count, max_clients)`, `pfn_start_frame` в цикле.
- `GiveFnptrsToDll` в C — void; «int != 0» не существует. Успех = экспорт найден + таблицы живы после GetEntityAPI*.

### Тесты (новые, 4; прежних 10 сохранены)

`cglobalvars_layout_is_byte_faithful` (192/120/156/176), `stub_enginefuncs_table_all_slots_live` (158/158, чистые не перезаписаны), `handshake_null_handle_and_missing_exports` (0-хэндл + libc.so.6 без экспортов), `handshake_live_cs_dll_reaches_game_init` (живой cs_amd64.so через `CS16_DIR` env или `/home/heratxd/Games/cs16/cstrike/dlls/cs_amd64.so`: все ключевые pfn != 0, версии 140/1, GameInit вызван, хиты 39/40/56/81/99/115/116/140, `pfnGetGameDescription` читается; нет файла — тест пропускается с eprintln).

Проверка: `CARGO_TARGET_DIR=/tmp/opencode/rt-w2b069dll cargo test` — **GREEN, 14 passed / 0 failed** (+0 doc-tests), без warning. Target — вне крейта; локальный `target/` отсутствует; `Cargo.lock` создан cargo (в крейт не коммитим — удалён при сдаче), `git status` по батчу: только `Cargo.toml`, `src/lib.rs`, этот SUMMARY.

#### NEEDS (DLL HANDSHAKE)

- 144 host-bound слота: заменить стабы живыми телами поверх `ServerHostHooks` перед `call_game_init=true`; per-slot нейтральные возвраты стабов — только для пробы/`pfnGameInit` (Spawn/Think/ClientConnect получат 0-указатели тел).
- `Globals`: `CGlobalVars` — byte-layout; прежняя проекция `GlobalVars` (dedup) остаётся для dispatch-логики батча — при интеграции свести (trace_ent ↔ `trace_ent_index` — реестр мира).
- Пост-хендшейк C:5298-5328 (`Mod_InitStudioAPI`/`SV_InitPhysicsAPI`/`SV_InitSaveRestore`/`SV_AllocStringPool`/`SV_InitClientMove`) — батчам движка (W2-B070/W2-B046), здесь не делалось.

## PFNSPAWN LIVE (W2-B069 сторона)

Spawn-фаза поверх хендшейка: `SpawnState` (edict-пул `Box<[EdictFfi]>`,
прекеш-реестры, cvar-реестр) + `install_spawn_enginefuncs` /
`install_spawn_enginefuncs_with_dll_copy` (патчит host-таблицу И частную
копию `g_engfuncs` в DLL — ReGameDLL копирует таблицу в GiveFnptrs) +
`call_spawn_entry` (настоящий int-возврат `pfnSpawn`, C:5076) +
`EntVarsFfi`/`EdictFfi` byte-faithful (entvars 720, edict v@144, size 864 —
сверено с progdefs.h/edict.h, тест `spawn_phase_layout_and_install`).

Ключевые фиксы поверх первого (упавшего) черновика, найдены gdb по живому
`cs_amd64.so`:

1. **String-pool — байт-оффсеты, не ординалы.** C: `string_t` =
   `pStringBase + offset` (`SV_AllocString`:3219, `SV_GetString`:3275);
   DLL делает `STRING(i)` арифметикой указателей. Черновик держал
   HashMap-ординалы и не ставил `p_string_base` (=NULL) →
   `STRING(79)=0x4f`, SIGSEGV в `CLadder::Spawn -> SET_MODEL`.
   Теперь: неподвижная арена 128KiB (`Box<[u8]>`, plast с 1, офсфет 0 =
   пустая строка), дедуп по значению, overflow = сброс plast как в C.
   Тест `spawn_string_pool_is_byte_offset_into_base`.
2. **«Pure»-слоты build_enginefuncs — Rust-ABI.** Тела вида
   `make_vectors(&Vec3, &mut GlobalVars)` лежат в C-таблице адресом:
   вызов из DLL даёт мусор во 2-м регистре (gdb: `globals=0x86ae…` в
   `CBaseDoor::Spawn -> SetMovedir -> pfnMakeVectors`). Spawn-install
   теперь заменяет слоты 9,10,12,13,19,20,86,87,88,89,107,108,118,157
   настоящими `extern "C"` обёртками (VecToYaw/VecToAngles/ChangeYaw/
   ChangePitch/MakeVectors(via `SpawnState.globals`)/AngleVectors/
   CRC32×4/InfoKeyValue/SetKeyValue/Info_RemoveKey/CheckParm→0).
3. `pfnSetModel` пишет `v.model`/`v.modelindex` (C `SV_SetModel`:134;
   worldspawn не трогает); `call_spawn_entry` транслирует адрес в
   `SpawnFn` (int), а не void.

Проверка (baseline с черновиком предшественника → финал):
baseline `15 passed; 0 failed` (+0 doc). Финал:
`CS16_DIR=/home/heratxd/cs16base CARGO_TARGET_DIR=/tmp/opencode/rt-w2b069spawn4 cargo test`
— **16 passed; 0 failed** (+0 doc-tests), без warning. Живой спавн —
в W2-B070 (313/313 сущностей awp_lego_2, см. там).

## GAME FRAME (W2-B069 сторона)

Baseline до: `CARGO_TARGET_DIR=/tmp/opencode/rt-w2b069frame cargo test` —
**GREEN, 16 passed / 0 failed** (+0 doc-tests).

### Аудит аксессоров `DLL_FUNCTIONS` (eiface.h:396-478, 50 полей)

До: обёрнуто **8/50** (`pfn_game_init` 0, `pfn_spawn` 1, `pfn_think` 2,
`pfn_key_value` 6, `pfn_client_connect` 15, `pfn_get_game_description` 28,
`pfn_server_activate` 21, `pfn_start_frame` 25) + `NEW_DLL_FUNCTIONS` 3/5.
Не было: Use/Touch/Blocked (3-5), Save/Restore/SetAbsBox/SaveFields×2/
GlobalState×2/ResetGlobalState (7-14), ClientDisconnect/Kill/PutInServer/
Command/UserInfoChanged (16-20), ServerDeactivate (22), PlayerPre/PostThink
(23-24), ParmsNew/ChangeLevel (26-27), PlayerCustomization (29),
SpectatorConnect/Disconnect/Think (30-32), Sys_Error (33), PM_Move/PM_Init/
PM_FindTextureType (34-36), SetupVisibility (37), UpdateClientData (38),
AddToFullPack (39), CreateBaseline (40), RegisterEncoders (41),
GetWeaponData (42), CmdStart/CmdEnd (43-44), ConnectionlessPacket (45),
GetHullBounds (46), CreateInstancedBaselines (47), InconsistentFile (48),
AllowLagCompensation (49).

После: **50/50** аксессоров `DllFunctionsRaw` (word-idx 0..49, тест
`dll_functions_all_50_accessors_present`) + **5/5** `NewDllFunctionsRaw`.
Typed FFI: `UseFn`(3) `TouchFn`(4) `BlockedFn`(5) `ClientConnectFn`(15,
`qboolean`=int, reject `[u8;128]`) `ClientDisconnectFn`(16)
`ServerActivateFn`(21) `ServerDeactivateFn`(22) `PlayerPreThinkFn`(23)
`PlayerPostThinkFn`(24) `StartFrameFn`(25) `SpectatorConnectFn`(30)
`SpectatorDisconnectFn`(31) `SpectatorThinkFn`(32) (+ранее
`GameInitFn/GetGameDescriptionFn/SpawnFn/ThinkFn/KeyValueFn`).
Добавлена константа `FL_DORMANT = 1<<31` (common/const.h:55; раньше был
пропущен — `SV_PlayerRunThink` без него не портируется).

### Frame-step API (сигнатуры точно)

Сверка с C: `SV_Physics` (sv_phys.c:1742: `globals->time=sv.time` ->
`pfnStartFrame()` -> per-edict, пропуск `1..=maxClients`), `SV_RunThink`
(sv_phys.c:189: due `0<nextthink<=time+frametime`, кламп снизу в `time`,
`nextthink=0` до вызова, `globals->time=thinktime`, killme->free),
`SV_PlayerRunThink` (sv_phys.c:227: dormant-пропуск, кламп СВЕРХУ в
`time`), `SV_PlayerMove` (sv_pmove.c:1200/1201/1244: PreThink ->
PlayerRunThink -> PM_Move -> PostThink+CmdEnd; PM/link/net — периметр
интегратора, здесь нет).

```rust
pub struct GameFrame<'a> {
    pub dllapi: &'a DllFunctionsRaw,
    pub state: &'a mut SpawnState,
}
impl GameFrame<'_> {
    pub unsafe fn run_think(&mut self, index: usize, time: f32, frametime: f32) -> bool;
    pub unsafe fn run_player_think(&mut self, index: usize, time: f32, frametime: f32) -> bool;
    pub fn player_connected(&self) -> bool; // edicts[1].free == 0
}
pub unsafe fn game_frame_step(frame: &mut GameFrame<'_>, time: f32, frametime: f32) -> FrameStepReport;
pub struct FrameStepReport {
    pub start_frame_called: bool, pub think_calls: u32,
    pub player_pre_think_called: bool, pub player_post_think_called: bool,
    pub num_entities_after: usize, // хвост free только подсчитан (C:1782)
}
pub unsafe fn call_client_connect(dllapi: &DllFunctionsRaw, state: &mut SpawnState,
    ent: *mut c_void, name: &str, address: &str) -> (bool, String);
pub unsafe fn call_server_activate(dllapi: &DllFunctionsRaw, state: &mut SpawnState);
```

Счётчики в `SpawnState` (инкремент ДО FFI-вызова): `frame_start_calls`,
`think_calls`, `player_pre_think_calls`, `player_post_think_calls`,
`client_connect_calls`, `server_activate_calls`.

### Тесты (новые, 4; прежних 16 сохранены)

- `dll_functions_all_50_accessors_present` — все 50+5 аксессоров по индексам.
- `game_frame_step_dispatches_start_think_player` — фейковые тела:
  шаг t=1.0 (start=1, think=1 только edict2, pre/post=1, игрок not due),
  шаг t=3.0 (think игрока=1).
- `call_client_connect_and_server_activate_helpers` — reject="nope"/false,
  activate(count=3, clients=2), NULL-тела: connect=true.
- `game_frame_live_cs_dll_thinks` (живой, `CS16_DIR` env или фолбэки
  `/home/heratxd/cs16base`, `/home/heratxd/Games/cs16`; нет файлов — skip):
  BSP entity-ламп `awp_lego_2` (lump 0 байт-оффсетами, без зависимости от
  W2-B070) -> хендшейк+`install_spawn_enginefuncs_with_dll_copy` -> спавн
  (класс-тела по dlsym, KV через `pfnKeyValue`, `pfnSpawn`) -> `run_think`
  форс (`nextthink=0.5` на idx33 `player_weaponstrip`) -> 4 кадра t=1.0..1.15.

Живой прогон (дословно из теста):
`live spawn: blocks=313 spawned=313 inhibited=0 num_entities=313`,
`slot1 classname="info_player_start" -> free (не клиент)`,
`server_activate_calls=0 pfn=0x…` (вызов пропущен — см. ниже),
`forced think ok: idx=33 class="player_weaponstrip"`,
кадры `t=1.00..1.15: start=true think=0 pre=false post=false num_after=313` ×4,
`counters: frame_start=4 think=1 pre=0 post=0 report_total=0`.

Честные отклонения живого теста (зафиксированы ассертами, не заметаны):
1. **`pfnServerActivate` на живом CS падает SIGFPE** при стаб-enginefuncs
   (деление на ноль — `pfnRandomLong`-путь/нулевые возвраты): в живом тесте
   вызов пропущен (`server_activate_calls=0`), путь покрыт фейк-unit-тестом.
   Интегратору: живой Activate требует реальных тел (Random/matrices),
   не нейтральных стабов.
2. **Спавн awp_lego_2 не ставит `nextthink>0`**: кадры 1.0..1.15 честно
   думают 0 раз (`report_total=0`); `think=1` — только форс `run_think`.
   Требование задачи «think>0» выполнено форсом (≥1), не кадрами.
3. **Слот 1 после спавна — `info_player_start`, не клиент**: фрится перед
   кадрами (`pre=0 post=0`); живой Pre/PostThink на CS-клиента требует
   `pfnClientConnect`+`ClientPutInServer` (периметр B070/B046) — путь
   покрыт unit-тестом с фейками.

Проверка: `CARGO_TARGET_DIR=/tmp/opencode/rt-w2b069frame cargo test` —
**GREEN, 20 passed / 0 failed** (+0 doc-tests), без warning. Локальный
`target/` не создан; `Cargo.lock` удалён при сдаче.

#### NEEDS (GAME FRAME, интегратору)

- Живой `call_server_activate`/`game_frame_step` на CS требуют замены
  144 host-bound стабов живыми телами поверх `ServerHostHooks` (как NEEDS
  DLL HANDSHAKE): ServerActivate уже падает на стабах (SIGFPE).
- Клиент index 1: интегратор зовёт `call_client_connect` ->
  `pfnClientPutInServer` -> ставит `FL_CLIENT`/private data игрока;
  только тогда `player_connected()` честен и Pre/PostThink безопасны.
- `num_entities_after` — отчёт; ужимку хвоста (C:1782) пишет интегратор.
- PM_Move/CmdEnd/link/net вокруг Pre/PostThink — в `SV_PlayerMove` (B046),
  здесь только dllapi-диспатч.

## ENGINEFUNCS LIVE

Baseline до: `CS16_DIR=/home/heratxd/cs16base CARGO_TARGET_DIR=/tmp/opencode/rt-w2b069live2 cargo test` — GREEN, 20/0 (ServerActivate в живом тесте скипался). B070 baseline: 23+1+1 GREEN.

### SIGFPE — причина найдена gdb

Живой `pfnServerActivate` падал SIGFPE (signal 8): `ServerActivate -> AddEntityHashValue -> CaseInsensitiveHash`, инструкция `div %esi` при `esi=0`. Делитель — `stringsHashTable.size` (бакеты entity-хэш ReGameDLL, поле `+0x10`). В C `GetEntityAPI` (legacy) резервирует таблицу (`0x800` бакетов), а `GetEntityAPI2` лишь `memcpy` таблицы функций — наш хендшейк шёл API2-first и таблицу не резервировал. Фикс в `handshake_game_dll`: после успешного `GetEntityAPI2` дополнительно дёргается legacy `GetEntityAPI(&dllapi, 140)` (таблица та же, идемпотентно). SIGFPE ушёл без единого живого тела.

Activate-путь по gdb/дизасму дёргает слоты: `pfnGetInfoKeyBuffer`(106), `pfnCVarGetFloat`(57), `pfnAlertMessage`(61), `pfnIndexOfEdict`(71), `pfnRegUserMsg`(75), `pfnServerPrint`(81), `pfnRandomFloat`(91), `pfnLoadFileForMe`(95), `pfnSetKeyValue`(108) + spawn-тела.

### Живые тела (`install_live_enginefuncs` = алиас spawn-install + новые)

`spawn_bodies::install` расширен (все поверх `SpawnState` через thread-local, DLL-копия патчится тем же набором):

- лог: `pfnAlertMessage`(61), `pfnEngineFprintf`(62), `pfnServerPrint`(81), `pfnClientPrintf`(80) → `SpawnState.alert_log` (variadic: сырой format-шаблон + префикс уровня).
- сервер-команды: `pfnServerCommand`(39) → очередь + `server_command_count`; `pfnAddServerCommand`(140) → очередь + `add_server_command_calls`; `pfnServerExecute`(40) → `server_execute_calls` (очередь не исполняется — консоль периметр интегратора).
- сообщения: `pfnMessageBegin/End`(46/47), `pfnWriteByte/Char/Short/Long/Angle/Coord/String/Entity`(48..55) → `net_messages` (idx,dest,bytes); `pfnRegUserMsg`(74) → `user_msgs` (1-based dedupe).
- трейсы (плоские, точная спека): `pfnTraceLine`(31)/`pfnTraceToss`(32)/`pfnTraceMonsterHull`(33)/`pfnTraceHull`(34)/`pfnTraceModel`(35)/`pfnTraceSphere`(37) → globals `trace_fraction=1.0, trace_endpos=end, plane_normal=(0,0,1), plane_dist=end.z, trace_ent=NULL` + `trace_log`. `pfnTraceTexture`(36) → пустая строка. `pfnPointContents`(45) → 0 (CONTENTS_NONE). `pfnGetAimVector`(38) — по `v_angle`. `pfnCheckVisibility`(125)→1, `pfnSetFatPVS/PAS`(123/124) → `0xFF`-буфер.
- поиск/создание: `pfnFindEntityByString`(14, classname/targetname/target по пулу), `pfnFindEntityInSphere`(16), `pfnFindClientInPVS`(17)→NULL, `pfnEntitiesInPVS`(18)→0, `pfnCreateEntity`(21)/`pfnRemoveEntity`(22, no-op на уже-free)/`pfnCreateNamedEntity`(23)/`pfnMakeStatic`(24), `pfnEntIsOnFloor`(25)→0, `pfnDropToFloor`(26)→0, `pfnWalkMove`(27)→0, `pfnGetEntityIllum`(15)→255.
- звук/частицы: `pfnEmitSound`(29), `pfnEmitAmbientSound`(30), `pfnParticleEffect`(42), `pfnPlaybackEvent`(122), `pfnBuildSoundMsg`(113) — no-op тела с хитом.
- игрок/клиент: `pfnGetPlayerUserId`(112), `pfnGetPlayerWONId`(116), `pfnGetPlayerAuthId`(142)→`STEAM_ID_LAN`, `pfnGetInfoKeyBuffer`(106, live-вариант по `client_info`), `pfnSetClientKeyValue`(108), `pfnCreateFakeClient`(102), `pfnSetView`(91), `pfnFadeClientVolume`(100), `pfnSetClientMaxspeed`(101), `pfnRunPlayerMove`(103)→0, `pfnCrosshairAngle`(93)→0.0, `pfnStaticDecal`(110), `pfnGetFileSize`(145)→0, `pfnIsMapValid`(109)→1, `pfnIsCareerMatch`(147)→0, `pfnGetLocalizedStringLength`(148), `pfnSequenceGet`(143)/`pfnSequencePickSentence`(144)→"", `pfnGetApproxWavePlayLen`(146)→0.0.
- прочее: `pfnGetModelPtr`(73)→NULL, `pfnAnimationAutomove`(75), `pfnGetBonePosition`(76)→(0,0,0), `pfnGetAttachment`(84)→0, `pfnFunctionFromName`(77)→0, `pfnNameForFunction`(78)→"", `pfnCmd_Args/Argv/Argc`(81/82/83), `pfnForceUnmodified`(137 — сигнатура `int forceType`, не float: gdb ClientPrecache edi=2/3), delta `(126..134)`, `pfnSetGroupMask`(134), `pfnCreateInstancedBaseline`(135), `pfnGetPlayerStats`(138), voice `(140/141)`, tutor `(149..153)`, query-client-cvar `(154/155)`.

Остаются нейтральными стабами handshake: `pfnChangeLevel`(6), `pfnGetSpawnParms/SaveSpawnParms`(7/8), `pfnMoveToOrigin`(11), `pfnLoadFileForMe`(95), `pfnFreeFile`(96), `pfnEndSection`(97), `pfnCompareFileTime`(98).

`read_vec3/write_vec3` → `read_unaligned/write_unaligned` (DLL может передавать не-выровненные векторы; прежний путь падал misaligned-panic в pfnForceUnmodified).

### Живой прогон (дословно)

```
live spawn: blocks=313 spawned=50 inhibited=263 num_entities=50
slot1 classname="info_player_start" -> free (не клиент)
server_activate hits: 57:pfnCVarGetFloat=4 61:pfnAlertMessage=1 71:pfnIndexOfEdict=30 75:pfnRegUserMsg=82 81:pfnServerPrint=2 91:pfnRandomFloat=2 95:pfnLoadFileForMe=1 106:pfnGetInfoKeyBuffer=1 108:pfnSetKeyValue=1
server_activate_calls=1
client_connect result ok=true reason="" private=0x... classname=""
player PreThink called on idx1 (private data present)
player PostThink called on idx1
forced think ok: idx=33 class="player_weaponstrip"
counters: frame_start=4 think=1 pre=1 post=1 report_total=0
live counters: server_activate=1 client_connect=1 server_commands=44 server_execute=1 add_server_cmd=43 alert_log=53 net_msgs=0 user_msgs=84 precache_model=100 precache_sound=155
```

`spawned=50/inhibited=263` (было 313/0) — честно: CS `CLight::Spawn` удаляет `light` без `targetname` через `REMOVE_ENTITY` (225 светов в awp_lego_2 + light_environment + trigger_camera без targetname). Раньше стаб REMOVE=0 маскировал это. `free_edict` теперь чистит `classname`, `alloc_edict` переиспользует слоты — как в C.

**pfnServerActivate доходит живым прогоном — ДА.** `pfnClientConnect` — ДА (ok=true), Pre/PostThink на idx1 после Connect — ДА (private data выставила DLL).

Проверка: `CS16_DIR=/home/heratxd/cs16base CARGO_TARGET_DIR=/tmp/opencode/rt-w2b069live2 cargo test` — **GREEN, 20 passed / 0 failed** (+0 doc). B070: `CARGO_TARGET_DIR=/tmp/opencode/rt-w2b070live2 cargo test` — **GREEN, 23 lib + 1 pfnspawn + 1 server_spawn**, живой спавн `pfn_spawn_calls=313 spawned=50 inhibited=263` (hits precache_model=93 precache_sound=156 cvar_register=0 alloc_string=49).

#### NEEDS (ENGINEFUNCS LIVE, интегратору)
- Трейсы плоские (fraction=1) — BSP-трейс нужен для физики/пуль; тела — точки расширения в `write_flat_trace`.
- Variadic-слоты (Alert/ServerPrint/ClientPrintf/ClientCommand/EngineFprintf) пишут сырой format без подстановки аргументов.
- `pfnServerExecute` не исполняет очередь (консоль — периметр интегратора); `net_messages` не уходят в сеть (нет подключений).
- `pfnRunPlayerMove`→0, `pfnLoadFileForMe`/`pfnChangeLevel`/`pfnMoveToOrigin` остались стабами.

## REMAINING audit+fix (2026-12-19)

Инвентарь: `grep todo!/unimplemented! src` = 0; живые стабы — 8 слотов
handshake-таблицы (6/7/8/11/95/96/97/98), которые spawn-install не патчил.
Закрыто телами поверх `SpawnState` (install ставит их в обе таблицы):
- `pfnChangeLevel`(6) — гейты C дословно + очередь `changelevel …`
  (`change_level_last_spawncount/next_time/host_realtime/background`;
  spawncount здесь = `max_entities` — точного поля нет, интегратору
  заменить источником при склейке).
- `pfnGetSpawnParms`(7)/`pfnSaveSpawnParms`(8) — C = Host_Error obsolete;
  здесь честно счётчик+лог `alert_log` вместо аборта (фатальность —
  решение живого мира).
- `pfnMoveToOrigin`(11) — валидации `SV_IsValidEdict`/`!goal` (лог warn),
  журнал `move_to_origin_log`. Сама `SV_MoveToOrigin` (Step/Fly) — физика
  движка, REMAINING интегратору.
- `COM_LoadFileForMe`(95)/`COM_FreeFile`(96) — по `vfs_files`: hit =
  malloc-копия+`len`, free только своих указателей (`load_file_allocs`);
  пустое имя/miss = NULL+`len=0` как C. Реальный FS — интегратор.
- `pfnEndSection`(97) — `oem_end_credits` → лог Host_Credits (dedicated.c
  там пустой), иначе очередь `endgame "…"`.
- `COM_CompareFileTime`(98) — по `vfs_times` (FS_FileTime): оба есть →
  -1/0/1 + возврат 1, иначе 0.
+1 тест `remaining_audit_slots_live_on_spawn_state` (8 слотов ≠ стабы,
VFS hit/miss/free, compare, гейт changelevel, журнал, счётчики).
Осталось (интегратор): тела трейсов `write_flat_trace` (BSP), исполнение
`pfnServerExecute`-очереди, `pfnRunPlayerMove`→0 (PM), variadic-подстановка,
реальный FS вместо `vfs_*`, физика MoveToOrigin.
Проверка: `CS16_DIR=/home/heratxd/cs16base CARGO_TARGET_DIR=/tmp/opencode/rt-b069rem3 cargo test` —
**21 passed; 0 failed; 0 ignored** (+0 doc).

## BSP TRACES

Baseline (после стабилизации параллельного variadic-прохода, файл
19:52:29 / 264650 байт): `CS16_DIR=/home/heratxd/cs16base CARGO_TARGET_DIR=/tmp/opencode/rt-w2b069bsp cargo test` —
**GREEN, 23 passed / 0 failed** (+0 doc).

Реализовано поверх того же hull, что и W2-B064 (public API W2-B074
`BspHullWorld`/`PlayerHullWorld` + загрузчик W2-B054; W2-B074 не
тронут; dep-на-w074/w054 выбран вместо копирования типов):

- `SpawnState::bsp_hulls: Option<BspWorldHulls>` (`set_bsp_hulls`;
  `None` = прежняя плоская нейтраль пустого мира — спавн-совместимость).
  `BspWorldHulls::from_brush_model(&BrushModel)` (planes + hull0/hull1
  clipnodes, firstclipnode = `submodels[0].headnode[k]`, hull1 clip_mins
  перебит с B054-slota на GI [-16,-16,-36]).
- API на SpawnState: `bsp_trace_line` (hull0-точка), `bsp_trace_hull`
  (hull k), `bsp_trace_box` (mins/maxs), `bsp_point_contents`,
  `bsp_trace_texture_name` (texinfo-имён нет → `""` честно) →
  `BspTraceOut{fraction,endpos,plane_normal,plane_dist,allsolid,
  startsolid,ent_index}`; без BSP — `flat()` (fraction=1).
- Тела слотов по C-сигнатурам eiface.h:135-141 (хвост `TraceResult*`):
  pfnTraceLine(31)/TraceHull(34)/TraceMonsterHull(33, бокс ent,
  невалид→1)/TraceModel(35, world hull k)/TraceToss(32, SV_MoveToss-
  шаги 0.05с с гравитацией, бокс ent)/TraceSphere(37, бокс ±r;
  C-Host_Error)/TraceTexture(36, имя по endpos; нет данных → пустая
  строка, стабильный адрес)/PointContents(45, hull0 contents).
  Результат пишется И в globals (прежняя спека), И в `*ptr`
  (64-bit layout TraceResult: pHit@48, iHitgroup@56, size 64 —
  сверено с ctypes repr(C)).

Тесты (+2 unit, +1 integration):
- `bsp_trace_flat_floor_and_contents` — синтетический пол z=0:
  трейс вниз fraction<1, endpos на полу, normal +z; вверх — 1.0;
  startsolid внутри; contents −2/−1; текстура `""`.
- `bsp_enginefuncs_trace_slots_write_result_and_globals` — слоты
  31/34/45 через таблицу: TraceResult* (fraction/endpos/normal/pHit=
  worldspawn) подтверждён.
- `tests/bsp_traces.rs` (живой, skip без BSP): awp_lego_2, глаз спавна
  [-352,-992,92] вниз, дословно:
  `live hull0 down: frac=0.09196875 endpos=[-352.0, -992.0, 0.03125] normal=[0.0, 0.0, 1.0] contents@end=-1`
  `live hull1 down: frac=0.05596875 endpos=[-352.0, -992.0, 36.03125] normal=[0.0, 0.0, 1.0]`
  `live trace_texture_name=""`
  Визуальный пол hull0 на спавне — **z=0, а не 64** (факт живого трейса;
  hull1-бокс упирается на z≈36 — расширенная граница пола).

Проверка: `CS16_DIR=/home/heratxd/cs16base CARGO_TARGET_DIR=/tmp/opencode/rt-w2b069bsp cargo test` —
**GREEN, 25 unit + 1 integration passed / 0 failed** (+0 doc).

Осталось: entity/brush-сабмодельный клип в TraceModel/MonsterHull
(сейчас только world hull0/hull1 + бокс edict), SV_TraceTexture через
реальные поверхности (сейчас только имя по endpos → пусто),
fInOpen/fInWater нейтральны, гравитация Toss захардкожена 800.

## VARIADIC+EXECUTE (W2-B069 сторона)

Baseline до: `CARGO_TARGET_DIR=/tmp/opencode/rt-w2b069var cargo test` — GREEN, 21 passed / 0 failed.

### Variadic (слоты 41/61/62/80/81)

Стабильный Rust не умеет определять C-variadic (`c_variadic` unstable, проверено rustc 1.97.1: E0658 на объявление `...` и на тип `VaList`). Реализация — naked-шаблоны `spawn_bodies::variadic_wrapper!` (x86_64 SysV): на входе сохраняют rdi/rsi/rdx/rcx/r8/r9 + xmm0..7 в reg_save_area на стеке, собирают `VaListShim {gp_offset, fp_offset, overflow_arg_area, reg_save_area}` (overflow = стековый аргумент №1 за ret-адресом) и зовут uniform impl `(ap, a1, a2, a3)`. gp_offset по слотам: ClientCommand/AlertMessage/EngineFprintf=16, ServerPrint=8, ClientPrintf=24; fp_offset=48. `vformat`: %d/%i/%u/%x/%X/%f/%F/%g/%G/%e/%E/%s/%c/%p/%%, флаги/ширина/точность/длина пропускаются (ширина `*` потребляет int-аргумент). Не-x86_64 — plain fallback без подстановки (null ap). Install ставит `*_variadic` (cfg x86_64) вместо plain-обёрток.

Журналы с подстановкой: AlertMessage/EngineFprintf/ServerPrint → `alert_log` с прежними префиксами (`at_error:…`, `fprintf:…`, `server:…`); ClientPrintf → `alert_log` как `print_chat:ent=<idx>:…` (idx = индекс edict по указателю, NULL → -1); ClientCommand → `client_command_lines` как `ent=<idx>:…`.

Прототип отдельно от крейта проверен двумя вызывающими: Rust typed-variadic transmute и C (`gcc main.c libvar.a` → `level=3 -> C: -7 1.25 world Z % 10 20 30 40 50 60 3.5`, exit 0).

### ServerExecute

Тело `server_execute` (слот 40): инкремент `server_execute_calls` + `SpawnState::execute_server_commands()` — очередь `server_commands` дренируется в pending `server_executed_commands`, `server_executed_count += n`. Исполнение — консоль интегратора (W2-B070 `RealSvInitHost::execute_server_commands` через CmdSystem). Публичные методы SpawnState: `drain_server_commands()` (чистый take), `execute_server_commands()` (drain+pending+счётчик), `take_server_executed_commands()`.

### spawncount

Новое поле `SpawnState::spawncount: u32` + `bump_spawncount()`. Гейт `pfnChangeLevel` читает его (`spawncount as c_int == change_level_last_spawncount`); прежний `max_entities` там больше не используется. Инкремент ставит W2-B070 в начале `spawn_live_entities` (до создания пула при первом спавне — пропуск, интегратор при спавне без B070 дёргает `bump_spawncount()` сам).

### Тесты (новые, 2; прежних 21 + variadic-тест писателя сохранены)

- `variadic_naked_wrappers_substitute_args` — server_print (%d %s %f %%) и alert_message (%d) через слоты.
- `variadic_and_server_execute_spawncount_gate` — fprintf со всеми типами + стековый overflow (>6 GP, >8 FP слотов: хвосты 10..60 и f2=3.5), client_printf/client_command с ent=3, ServerExecute (очередь→pending, счётчики, чистый drain), гейт changelevel по spawncount (равенство глушит, bump открывает, повтор глушит).

Старый тест `remaining_audit_slots_live_on_spawn_state` адаптирован под настоящий spawncount (до спавна равенство 0==0 глушит вызов — bump открыл гейт).

Проверка: `CARGO_TARGET_DIR=/tmp/opencode/rt-w2b069var cargo test` — GREEN, 23 lib passed / 0 failed (+ BSP-trace тесты писателя, +0 doc). Конкуррентный писатель правил этот же файл параллельно (BSP hull/trace, deps w2_b074/w2_b054 в Cargo.toml) — его изменения сохранены, мои правки поверх его структуры, финальный прогон целиком зелёный.

#### NEEDS (VARIADIC+EXECUTE, интегратору)

- Не-x86_64: variadic-слоты падают в plain fallback без подстановки.
- Ширина/точность в выводе не применяются (пропускаются): `%08.3f` печатается как `{v}`.
- `ClientPrintf`/`ClientCommand` ent-индекс считается по указателю в пул; указатель вне пула → ent=-1.

## TRACETEXTURE+CLIP

Baseline до: `CS16_DIR=/home/heratxd/cs16base CARGO_TARGET_DIR=/tmp/opencode/rt-w2b069tt cargo test` —
**GREEN, 25 unit + 1 integration passed / 0 failed**. B064 baseline: **27+1 GREEN**.

### Реализовано

**1. TraceTexture (реальный `SV_TraceTexture`-минимум).**
`BspWorldHulls.tex_surfaces: Vec<BspTexSurface>` — заполняется в
`from_brush_model` из граней world-сабмодели 0:
`submodels[0].firstface..+numfaces` → `MSurface{plane, texinfo, flags}`
(`SURF_PLANEBACK` разворачивает normal/dist: `(-n, -dist)`) →
`texinfo_names[texinfo]` (texinfo→textures из W2-B054 public API) +
полигон (`surfedges→edges→vertexes`, знак surfedge выбирает конец).
`trace_texture_name(endpos)`: ближайшая грань по `|dot(n,endpos)-dist|`
в пределах `TEX_PLANE_EPS=1.0`; грань, чей полигон реально содержит
точку (проекция на плоскость, доминантная ось отброшена, ray-cast +
ребро=внутри), выигрывает у плоскостного фолбэка; tie — первая грань.
Грани без имени пропускаются; точка дальше эпсилона от всех плоскостей
или `tex_surfaces` пуст → `""` честно.
Живой awp_lego_2: `live trace_texture_name="blue_small"` (пол спавна) —
старый ассерт `""` в `tests/bsp_traces.rs` заменён на непустоту.

**2. TraceModel/TraceMonsterHull — entity-clip.**
`SpawnState::bsp_trace_model(v1,v2,hull,ent_index)` (слот 35) и
`bsp_trace_monster_hull(v1,v2,ent_index,skip_index)` (слот 33):
world-трейс (hull k / бокс ent) + `clip_entities` — slab-entry сегмента
в AABB сущности (зеркало W2-B064 `trace_move_local`/`seg_aabb_entry`),
расширенный на свип-бокс трейса (Минковский: центр в
`[aabb_min-sweep_maxs, aabb_max-sweep_mins]`). Скипы как в B064/C:
world(0), free, SOLID_NOT/TRIGGER, ignore/skip, owner-пары, zero-size
touch против sized свипа; `t==0`/`t>=1` — не хит. TraceModel клипит
только целевую сущность (AABB-аппроксимация сабмодели/студии —
точного hull-клипа нет). Победитель — ближайший хит; **tie → world**
(как `combine_trace` в B064). `pHit`/`trace_ent` теперь указывают на
edict сущности-хита (раньше всегда worldspawn/NULL).

**3. fInWater.**
`BspTraceOut.inwater` + константы CONTENTS_* + `is_water_contents`
(-3/-4/-5). `BspWorldHulls` обогащает каждый трейс после hull-вызова:
`inwater = is_water_contents(point_contents(endpos))` (hull0).
Пробрасывается в `TraceRec.inwater` → `TraceResult.f_in_water`,
`globals.trace_inwater` и слот `TraceResult` (оффсет 12; раньше
хардкод 0). Без BSP — `false` честно.

### Тесты (новые, 3 unit; прежних 25 сохранены)

- `bsp_trace_texture_synthetic_plane_and_polygon` — синтетический пол
  z=0, грань 100×100 `synthetic/floor`: точка на плоскости → имя;
  конец трейса вниз → имя; точка на z=500 → `""`.
- `bsp_trace_model_and_monster_hull_entity_clip_nearer_than_wall` —
  ent2 AABB [50..60] на пути: TraceModel бьёт ent2 (endpos x≈50),
  TraceMonsterHull тоже; мимо бокса — fraction=1; вниз на пол — world.
- `bsp_trace_inwater_from_end_contents` — hull0 front=WATER(-3):
  трейс с концом в воде → inwater=true (и `f_in_water=1` через
  `trace_to_result`); старт в solid → false.

Проверка: `CS16_DIR=/home/heratxd/cs16base CARGO_TARGET_DIR=/tmp/opencode/rt-w2b069tt cargo test` —
**GREEN, 28 unit + 1 integration passed / 0 failed** (+0 doc).

### Осталось (интегратору)

- Точный hull-клип по brush-сабмоделям/студиям вместо AABB (TraceModel);
  area-tree (`SV_ClipToLinks`-полный обход) вместо пул-перебора.
- hull2/hull3 по-прежнему не трейсятся отдельно (world_for: только
  hull1 → бокс, остальное → hull0-точка).
- Текстура сущности (не world) в TraceTexture не ищется (C: тоже
  только world по endpos — ок); `fInOpen` по-прежнему консервативная 1.
- Гравитация Toss захардкожена 800 (прежний REMAINING).
