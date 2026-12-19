# W2-B040 — common.c / common.h — SUMMARY

Источник: `xash3d/engine/common/common.c` (611 строк) + `common.h` (1118 строк)
Крейт: `batches/W2-B040/` (`w2_b040`, edition 2021, zero deps, `src/lib.rs` + `tests/tests.rs`)
Проверка: `CARGO_TARGET_DIR=/tmp/opencode/real-w2b040 cargo test` — 15 тестов (6 исходных + 9 REALIZATION), все зелёные; прогон повторён 3× без флейков. См. секцию REALIZATION в конце.

## Что портировано

### Типы из common.h (repr(C), порядок полей как в C)
- **Структуры, определённые в самом заголовке: 12/12** — `gameinfo_t`, `sysinfo_t`,
  `MD5Context_t`, `host_redirect_t`, `soundlist_t`, `host_parm_t`, `bpc_desc_t`,
  `rgbdata_t`, `imgfilter_t`, `wavdata_t`, `autocomplete_list_t`, `field_t`.
- **Enum'ы заголовка: 14/14** — анонимный D_INFO..D_NOTE (константы),
  `instance_t`, `host_state`, `keydest_t`, `rdtype_t`, `messagelevel_t`, `netsrc_t`,
  `pixformat_t`, `ilFlags_t`, `imgFlags_t` (включая ROT180/ROT270 как комбинации),
  `pixfilter_t`, `flFlags_t`, `sndformat_t`, `slFlags_t`, `sndFlags_t`.
- **Константы**: все числовые/строковые `#define` заголовка (MAX_STRING, CS_SIZE,
  MAX_DECALS, DXT_ENCODE_*, INPUT_DEVICE_*, GAME_*, XASH_VERSION и т.д.; всего
  54 `pub const`, включая FALSE/TRUE и dedup-константы ниже).
  Не портированы как константы (и не нужны как значения): include-guards
  (`COMMON_H`, `FILE_T_DEFINED`, `FS_OFFSET_T_DEFINED`), платформенные атрибуты
  (`EXPORT`, `GAME_EXPORT`) и function-like макросы, завязанные на глобалы
  (`Z_Malloc/Z_Realloc/Z_Free` — host.mempool, `GI/FS_Gamedir/FS_Title` — SI.GameInfo;
  `Mod_AllowMaterials` портирован как чистое ядро `mod_allow_materials_logic`).
- **Глобалы заголовка**: `host`/`SI` как `static mut MaybeUninit` (BSS-семантика C),
  указатели `scr_width`…`host_xashds_hacks` (11 шт., NULL), `con_rect`, `svc_strings[256]`.
  `cmd_list[]` НЕ введён (нет пустого плейсхолдера — см. NEEDS).

### Функции common.c: 11 реализовано / 16 заглушек (были; заменены в REALIZATION, см. конец файла)
Реальные (поведение 1-в-1 с C):
- `COM_ParseFile` — токенизатор: пробелы, `//`-комментарии, quoted-строки с `\"`,
  одиночные `{ } ( ) ' ,`, регулярное слово до разделителя/EOF. Квирки сохранены:
  EOF при пропуске пробелов → `None` (C: NULL), а слово/quoted до EOF → `Some("")`
  (C: указатель на '\0'). Расхождение одно: нехватка токен-буфера обрезает токен
  вместо переполнения (отмечено в doc-комментарии).
- `COM_FixSlashes` — '\\' → '/' (комментарий в C врёт, код портирован как есть).
- `COM_MemFgets` — чтение строки из памяти включая '\n', лимит bufferSize-1.
- `pfnGetModelType` (NULL → mod_bad=-1), `pfnGetModelBounds` (NULL → нули).
- Career/tutor-стабы C как есть: `pfnIsCareerMatch`=0, `pfnGetTimesTutorMessageShown`=0,
  `pfnRegisterTutorMessageShown`/`pfnProcessTutorMessageDecayBuffer`/
  `pfnConstructTutorMessageDecayBuffer`/`pfnResetTutorMessageDecayData` — пустые.

Чистые хелперы из макросов заголовка (дополнительно, 9): `ColorIndex`, `IsColorString`,
`ImageDXT`, `LittleLong/LittleShort/LittleFloat` (+SW-варианты; на LE — тождество,
на BE — swap), `mod_allow_materials_logic`. Итого `pub fn`: 36 = 11 + 16 + 9.

Заглушки (engine/FS-bound; заменены в REALIZATION):
`COM_FileSize`, `COM_AddAppDirectoryToSearchPath`, `COM_ExpandFilename`, `Cache_Check`
(нужен Mem_IsAllocatedExt), `COM_LoadFileForMe`, `COM_LoadFile`, `COM_FreeFile`
(free malloc-буфера без libc не воспроизводится честно), `pfnCvar_RegisterVariable`,
`pfnCVarGetPointer`, `pfnAddClientCommand`, `Con_Printf`, `Con_DPrintf` (varargs),
`COM_CompareFileTime`, `pfnGetGameDir` (глобальный GI), `pfnSequenceGet`,
`pfnSequencePickSentence`.

## Dedup-типы (локально, под теми же именами — интегратору смержить)

Полные формы (layout совпадает с источником):
- `byte`/`word`/`vec_t`/`vec3_t`/`rgba_t`/`qboolean` (repr(C)-enum, 4 байта) — xash3d_types.h/const.h
- `fs_offset_t` = i64 (off_t, 64-бит Linux), `HANDLE`/`HINSTANCE` = *mut c_void — port.h
- `netadr_t`/`netadrtype_t` — netadr.h
- `rectf_t` — wrect.h
- `cvar_t` — cvardef.h; `convar_t`, `xcommand_t` — crtlib.h
- `cache_user_t` — com_model.h (только поле data)
- Константы: `PATH_MAX`=4096 (glibc; в MSVC-ветке common.h тоже 4096),
  `MAX_MAP_HULLS`=4 (bspfile.h), `NUM_AMBIENTS`=4 (com_model.h),
  `ENGINE_DISABLE_HDTEXTURES`=(1<<6) (engine_features.h)

Частичные/непрозрачные (layout НЕ полный — заменить при интеграции):
- `model_t`/`modtype_t` — com_model.h: только `type`/`mins`/`maxs`, нужные common.c
- `jmp_buf` — `[u64; 25]` (glibc x86_64 ≈ 200 байт), размер оценочный
- `file_t`/`wfile_t`/`stream_t`/`decallist_s` — непрозрачные zero-sized

## NEEDS (интегратору)
1. Сверить размер `jmp_buf` с целевой платформой — от него зависят оффсеты `host_parm_t` после `abortframe`.
2. Заменить частичный `model_t` полной формой из com_model.h; непрозрачные `file_t`/`stream_t`/`decallist_s` — полными из filesystem/com_model-батчей.
3. Декларации функций чужих модулей из common.h (filesystem.c, network.c, imagelib,
   soundlib, host.c, cl/sv и т.д.) не портированы — это API соответствующих батчей.
4. Реализовать trait `CommonEngine` (см. REALIZATION) поверх настоящих FS/cvar/cmd/mempool/Sequence/Sys и зарегистрировать через `set_common_engine`; для `Con_Printf/Con_DPrintf` с раскрытием формата нужен variadic-совместимый API (нынешняя сигнатура без va_list печатает текст как есть).
5. `cmd_list` (autocomplete-таблица из console.c) — ввести при порте console.c.
6. Ветка `XASH_SDL` в `host_parm_t` (hWnd: SDL_Window*) не портирована — оставлен `void*`, как в не-SDL ветке.

## Тесты (tests/tests.rs, 6 шт.)
- `const_spot_checks` — значения констант и дискриминанты enum всех групп.
- `size_smoke` — размеры MD5Context_t (88), field_t, bpc_desc_t, imgfilter_t, netadr_t (20), rectf_t, qboolean; align 8 у soundlist/rgbdata/wavdata; оффсеты gameinfo/MD5/field.
- `parse_file_basics`, `fix_slashes_and_memfgets`, `helpers_and_model`, `defaults_are_zero`.
- REALIZATION (+9): `file_size_and_add_app_dir_real`, `expand_filename_real`, `cache_check_and_free_file_real`, `load_file_real_and_hooks`, `cvar_and_cmd_real`, `con_printf_gates_real`, `compare_file_time_real`, `game_dir_and_sequence_real`, `legacy_guards_and_engine_registration`.

## REALIZATION (W2-B040: замена всех заглушек реальными телами)

Задание заявляло 18 заглушек; по факту grep по `src/lib.rs` до правки находил
**16** функций с маркером заглушки (список ниже — полный, «18» в задании завышено).
Заменены все 16; в `src/lib.rs` и `tests/tests.rs` маркеров не осталось (0 совпадений).
Исходные сигнатуры (сырые указатели, как в C) сохранены 1-в-1; каждая функция
имеет также вариант `*_with(engine: &dyn CommonEngine, ...)`, куда можно подать
любой движок без глобала. Legacy без суффикса делегирует в
`common_engine()` = зарегистрированный через `set_common_engine` движок или
`NoopCommonEngine`.

**Шлюз**: `pub trait CommonEngine` (19 методов, все с дефолтами = C-семантика
отсутствующей подсистемы, без паник): `fs_file_size`→0 (инициализатор `length`
в FS_FileSize), `fs_file_time`→-1, `fs_get_disk_path`/`fs_load_file`/`cvar_get`/
`cvar_find_var`/`sequence_*`→NULL, `mem_is_allocated_ext`→false, `developer`→0
(BSS `host.developer` до инициализации), `root_dir`→пусто, `game_folder`→None,
остальные (add_game_directory, mem_free, cmd_add_client_command, sys_print, msg,
msg_dev, sys_break) — пустые. Добавлены константы: `CVAR_CLIENTDLL=BIT(4)`
(crtlib.h), `FS_NOWRITE_PATH=1<<1`, `FS_CUSTOM_PATH=1<<3` (fs_int.h),
`CON_PRINTF_BUFFER_SIZE=16384`.

**По функциям** (тело сверено с common.c/host.c/filesystem.c построчно):

1. `COM_FileSize` — `FS_FileSize(filename,false)` через шлюз, возврат сужен до
   `c_int` как в C. NULL-имя уходит в шлюз как `None` (в C NULL-чека нет).
2. `COM_AddAppDirectoryToSearchPath` — NULL base/app → `MsgDev(D_ERROR,
   "COM_AddDirectorySearchPath: bad directory or appname\n")` (строка как в C);
   иначе `Q_snprintf(dir[256], "%s/")` (Q_strncpy-обрезка) +
   `FS_AddGameDirectory(dir, FS_CUSTOM_PATH|FS_NOWRITE_PATH)`. Пустая строка base
   (не NULL) проходит, как в C → dir="/".
3. `COM_ExpandFilename` — гварды `!fileName || !*fileName || !out || size<=0`→0;
   `FS_GetDiskPath` нет→0; `result = rootdir + "/" + path`; проверка ровно
   `len > size`→0 (квирк C при `len==size`: Q_strncpy режет последний символ —
   сохранён и покрыт тестом); `Q_strncpy(out,result,size)`, return 1.
4. `Cache_Check` — `!c->data`→NULL; `!Mem_IsAllocatedExt(mempool,data)`→NULL;
   иначе data. NULL `c` в C крашится — здесь NULL (безопасный гвард).
5. `COM_LoadFileForMe` — пустое имя → `*pLength=0`,NULL; Q_strncpy в `string[256]`,
   `COM_FixSlashes`, `FS_LoadFile(name,&len,false)`, `*pLength=len` (и при провале);
   буфер → libc `malloc(len+1)`, memcpy, `file[len]=0`, оригинал освобождается
   через шлюз `mem_free` (Mem_Free-семантика zone.c — на интеграторе).
   None от шлюза = NULL + длина 0 (fail-путь FS_LoadFile/W_LoadFile).
6. `COM_LoadFile` — то же + `ASSERT(usehunk==5)`: при нарушении шлюз получает
   `sys_break("assert failed at engine/common/common.c:320\n")`, выполнение
   продолжается (fatal-поведение Sys_Break — реализация движка).
7. `COM_FreeFile` — настоящий libc `free(buffer)` (объявлен `extern "C"`, как
   `malloc` выше): NULL — no-op; принимает malloc-совместимые указатели
   (результат пп.5–6 — именно такой).
8. `pfnCvar_RegisterVariable` — `Cvar_Get(name,value,flags|CVAR_CLIENTDLL,
   "client cvar")` через шлюз (флаг и описание — как в C, покрыто тестом).
9. `pfnCVarGetPointer` — `Cvar_FindVar(name)` через шлюз, проброс как есть.
10. `pfnAddClientCommand` — `!cmd || !*cmd`→0; иначе `Cmd_AddClientCommand` + 1
    (func=None легитимен, NOTE из C про форвард серверу сохранён в доке).
11. `Con_Printf` — гейт `developer <= 0`→return; обрезка до 16383 байт
    (Q_vsnprintf в `char[16384]`); `Sys_Print`. **Отклонение по сигнатуре:**
    сохранённый прототип без varargs — `%`-спецификации НЕ раскрываются,
    формат уходит как литеральный текст (в C там va_list).
12. `Con_DPrintf` — гейт `developer < D_INFO`; далее как п.11.
13. `COM_CompareFileTime` (+ новый чистый `host_compare_file_time` из host.c:
    `<`→-1, `>`→1, `==`→0) — `*iCompare=0` первым (NULL iCompare: запись
    пропущена, в C крэш); оба имени не-NULL → `FS_FileTime×2` (сужение до int
    как в C), любой -1→return 0 с iCompare=0; иначе iCompare=compare, return 1.
14. `pfnGetGameDir` — NULL out→return; `Q_strcpy(out, GI->gamefolder)`: folder
    из шлюза (None → буфер не тронут; в C при NULL GI — крэш). Глобалы `host`/`SI`
    legacy-функции не читают (в Rust это MaybeUninit; BSS-нуль = дефолты шлюза) —
    интегратор реализует `developer/root_dir/game_folder` поверх них.
15. `pfnSequenceGet` — `Msg("Sequence_Get: file %s, entry %s\n")` (NULL → glibc
    `(null)`), затем `Sequence_Get` через шлюз, результат проброшен.
16. `pfnSequencePickSentence` — `Msg("Sequence_PickSentence: group %s,
    pickMethod %i\n")` (i — десятичный, как printf), затем
    `Sequence_PickSentence(group, method, picked)`; picked проброшен как есть.

**Отклонения от C** (все — только там, где C даёт UB/крэш, валидное поведение
идентично): усечение `result` в п.3 до MAX_SYSPATH-1 (в C Q_sprintf переполнил бы
`char[MAX_SYSPATH]`); NULL-гварды пп.4,13,14 и NULL-формат в пп.11–12 (пустой
текст вместо крэша в vsnprintf); отрицательная длина/malloc-fail в пп.5–6 → NULL
вместо UB; п.6 продолжает после sys_break (fatal решает реализация шлюза);
пп.11–12 без раскрытия формата (нет va_list в сохранённой сигнатуре).

**NEEDS интегратору** (заменяет п.4 выше): реализовать `CommonEngine` поверх
настоящих FS (filesystem.c), Cvar/Cmd (cvar.c/cmd.c), Mem_Free/Mem_IsAllocatedExt
(zone.c), Sequence (Sequence.c), Sys_Print/Msg/MsgDev/Sys_Break (system.c),
`host.developer`/`host.rootdir`, `SI.GameInfo->gamefolder`; зарегистрировать
`set_common_engine` при старте. `fs_load_file` обязан отдавать буфер, который
потом примет `mem_free` этого же движка; результат COM_LoadFile* — libc malloc,
освобождается COM_FreeFile.

## RUNTIME (W2-B040: concrete RealCommonEngine поверх сиблингов)

Добавлен `pub struct RealCommonEngine` (src/lib.rs, секция RUNTIME) —
реализация `CommonEngine` (19 методов) делегированием настоящим сиблингам.
Трейт — `&self`, сиблинги требуют `&mut self` → каждый владелец за `Mutex`
(lock-poison не паникует, берётся inner); `todo!`/`panic!`/`unimplemented!`
в impl и тестах: 0 совпадений (grep по src/lib.rs и tests/tests.rs).
`NoopCommonEngine` и дефолты трейта не тронуты (совместимость сохранена).

**Подключённые зависимости** (path-deps в Cargo.toml, только те, что реально
вызываются; Cargo.lock обновлён — 4 пакета):

| dep | крейт | делегированные методы |
|---|---|---|
| `w2_b045` | `Filesystem` | `fs_file_size`, `fs_add_game_directory`, `fs_get_disk_path`, `fs_load_file`, `fs_file_time` (все с `gamedironly=false`, как `FS_*(…, false)` в common.c) |
| `w2_b043` | `CvarSystem` | `cvar_get` (через `get` + хост-мост: `cmd_exists`→W2-B039, `msg`→stderr, `add_command`→W2-B039), `cvar_find_var` (`find`) |
| `w2_b039` | `CmdSystem` | `cmd_add_client_command` (`add_client_command`; `xcommand_t` заворачивается в замыкание, `None` — пустое тело) |
| `w2_b057` | `SequenceState` | `sequence_get`, `sequence_pick_sentence` (хуки — нейтральные дефолты трейта сиблинга: файл не найден, `random_long=min`) |

Итого делегировано сиблингам: **10/19** методов. Свои реальные (не сиблинг,
но не нейтральные заглушки): **9/19** — `mem_is_allocated_ext`/`mem_free`
(реестр `ptr→len` буферов `fs_load_file`: `mem_free` освобождает только свой
`Box<[u8]>`, чужой указатель — no-op), `sys_print`/`msg` → stdout,
`msg_dev`/`sys_break` → stderr (гейт developer — как портировано, в
`Con_Printf_with`/`Con_DPrintf_with` поверх `developer()`),
`developer`/`root_dir`/`game_folder` — конструкторные поля
(`with_developer`/`with_root_dir`/`with_game_folder`, по умолчанию 0/пусто/None).

**Не подключены** (сознательно, по факту API):
- `w2_b062` (zone): API — `Offset`/`BlockId` поверх арены-`Vec`, не сырые
  указатели трейта; указатели арены нестабильны при росте. Шов
  `Mem_IsAllocatedExt`/`Mem_Free` для буферов этого движка закрыт своим
  реестром выше; zone-аллокации хоста `RealCommonEngine` не видит (NEEDS хосту).
- `w2_b038` (cfgscript): ни один метод трейта на него не маппится;
  `COM_ParseFile` уже реален в этом крейте.

**Нюансы синдикации cvar**: W2-B043 хранит owned `Cvar` (String-поля),
а трейту нужен `*mut cvar_t` repr(C) этого крейта. `RealCommonEngine`
держит стабильные shadow-`Box<cvar_t>` по имени: каждое обращение
перечитывает в синдикацию name/string (утёкшие NUL-буферы, не освобождаются —
указатели обязаны жить дольше чтений), flags, value из сиблинга; повторный
find/get возвращает тот же указатель. Семантика W2-B043 сохранена как есть
(проверено тестом: повторная регистрация существующей не меняет строку;
имя существующей команды отклоняется `Cvar_Get` → NULL).

**Sequence**: get/pick делегированы; возвращаемый указатель — на запись
внутри `SequenceState` (валиден до следующего изменения списка, как
C-указатель `Sequence_Get`). Движок `.seq`-файлы сам не грузит: хост
парсит через хуки W2-B057 и передаёт готовое состояние
(`with_sequence_state`); пустое состояние → NULL, как нейтральный дефолт.

**Конструкторы**: `RealCommonEngine::new()` (пустой FS, developer=0),
билдеры `with_developer`/`with_root_dir`/`with_game_folder`/
`with_filesystem`/`with_sequence_state`; хелперы хосту `cvar_variable_string`,
`cmd_exists`. Регистрация в хосте — как раньше: `set_common_engine` требует
`&'static dyn CommonEngine` (хост утекает/держит статик сам).

**Тесты** (добавлено 6: 2 unit в src/lib.rs + 4 интеграционных в tests/tests.rs):
- `real_engine_tests::real_sequence_pick_and_get_delegate` — W2-B057 get/pick по-настоящему (picked=0 → первое предложение, отсутствующая группа → NULL+0),
- `real_engine_tests::real_mem_registry_roundtrip` — mem_free NULL/чужого без паники,
- `real_engine_cvar_cmd_roundtrip` — register через `pfnCvar_RegisterVariable_with`=42, read back тем же указателем + `cvar_variable_string`, `+rtjump` через W2-B039, конфликт cvar↔command → NULL,
- `real_engine_filesystem_load_and_expand` — temp-gamedir: `COM_AddAppDirectoryToSearchPath` → `COM_FileSize`=10 → `COM_LoadFile` байты+NUL → `COM_ExpandFilename` → `pfnGetGameDir`="valve",
- `real_engine_compare_file_time_sanity` — mtime через `touch -d @…`: -1/1/0 и missing→0/cmp=0,
- `real_engine_developer_gate_and_prints` — гейт developer 0/2, все четыре печати без паники.

Проверка: `CARGO_TARGET_DIR=/tmp/opencode/rt-w2b040 cargo test` —
**GREEN, verbatim**: lib unit `2 passed; 0 failed`, integration `19 passed;
0 failed`, doc-tests `0 passed; 0 failed` (итого 21 passed; прежние 15
интеграционных сохранены). Warnings: 0. Артефакты в батче не оставлены
(target в /tmp, temp-gamedir тестами убираются).
