# W2-B070 — sv_init.c → Rust (fix pass)

Пакет `w2_b070`, edition 2021, ZERO deps. Только `batches/W2-B070/`.
Исходник C: `xash3d/engine/server/sv_init.c`.

## Fix pass (было 16 passed / 1 failed → стало 17 / 0)

Падал только `deactivate_server_resets_globals_and_clamps`:
`left: 32, right: 40` (`src/lib.rs:1932` до фикса). Тест ставил
`sv_maxclients=40`, ожидал после `sv_deactivate_server` кламп cvar
`maxplayers=32`, но `globals.max_clients=40` и `num_entities=41`.

### Вердикт: прод-код НЕ отклоняется от C, тест противоречит C

Цепочка в оригинале:

1. `sv_main.c:963` — `sv_maxclients = Cvar_Get("maxplayers", "1",
   CVAR_LATCH|CVAR_SERVERNOTIFY, ...)`: `sv_maxclients` и `maxplayers` —
   **один и тот же** `convar_t`, а не два разных cvar.
2. `sv_init.c:421-422,432-434` (`SV_DeactivateServer`): сначала
   `if (sv_maxclients->integer > 32) Cvar_SetFloat("maxplayers", 32.0f);`,
   и только потом `maxClients = sv_maxclients->integer;
   numEntities = maxClients + 1;`
3. `cvar.c:728-736` `Cvar_SetFloat` → `cvar.c:550-552` `Cvar_Set` →
   `Cvar_Set2(..., force=true)`. Latch-ветка (`cvar.c:423-457`, отложенная
   запись при `host_serverstate != 0`) работает только при `!force`;
   при `force=true` значение пишется сразу в `string/value/integer`
   (`cvar.c:466-473,531-540`). Отброшенная гипотеза: латч здесь не
   срабатывает — `Cvar_SetFloat` не идёт через `Cvar_SetLatched`.

Итого в C после клампа `sv_maxclients->integer == 32` **до** чтения в
`maxClients`, поэтому корректные `maxClients=32`, `numEntities=33`.

Rust-код повторяет этот порядок (`sv_deactivate_server`, кламп на
`src/lib.rs:992-994` раньше присваивания на `:1002-1003`), а Mock
(`cvar_set_float` для `maxplayers` синкает `sv_maxclients`) честно
моделирует алиас одного cvar.

### Что изменено

Только тест `deactivate_server_resets_globals_and_clamps` в
`batches/W2-B070/src/lib.rs`: ожидания `40 → 32` (`max_clients`) и
`41 → 33` (`num_entities`) + комментарий со ссылками на C выше.
Прод-код не тронут.

## Проверка

- `cargo test` в `batches/W2-B070`: **17 passed; 0 failed** (было 16/1).

## REALIZATION PASS (W2-B070: швы `SvInitHost` — нейтральные дефолты)

Проверка диска до работы: `src/lib.rs` — 70 паникующих плейсхолдеров в
дефолтных телах трейта `SvInitHost` (+3 упоминания в доках), 17 тестов
зелёные. Все 70 заменены нейтральными дефолтами самих трейтов; сигнатуры
не менялись, API сохранён (`TodoSvInitHost` остался, добавлен алиас
`NeutralSvInitHost`).

Owned-логика sv_init.c была настоящей уже в порте и не переписывалась:
precache-таблицы (`sv_model/sound/event/generic_index`: dedupe
case-insensitive, `!`-префиксы, лимиты `MAX_*`, рассылки `svc_*` вне
`ss_loading`), `sv_entity_script` (свежесть `.ent` vs `.bsp`),
`sv_free_old_entities` (`FL_KILLME` + trim хвоста), `sv_create_baseline`,
`sv_activate_server` (6 спрайтов, settle-physics кадры, `ss_active`),
`sv_deactivate_server`, `sv_level_init`, `sv_spawn_server`
(wipe/restore, skill round/bound, сабмодели), `sv_init_game`
(deathmatch/teamplay/coop, `maxplayers`, backup, аллокации клиентов),
`sv_new_game`. Заменены только тела дефолтов швов:

| Шов | Нейтральный дефолт | Почему (C-вызывающие в файле) |
|---|---|---|
| cvar (`cvar_int/float/string/modified`) | `0` / `0.0` / `""` / `false` | отсутствующий cvar в C читается нулём/пустой строкой |
| cvar-сеттеры, консоль/лог/сеть/world void-хуки | no-op | side-effect швы движка (49 методов) |
| `host_error` | `panic!` | C `Host_Error` не возвращается (longjmp) — семантика, не заглушка |
| `is_dedicated` / `is_in_menu` / `double_time` / `get_string` | `false` / `false` / `0.0` / `""` | listen-сервер, не меню, пустой string pool |
| `fs_file_time` / `fs_load_file` | `None` | файла нет: `(size_t)-1` / NULL в C, entity script падает на внутренние |
| `load_world` | `LoadedWorld::default()` | пустой мир: checksum 0, без сабмоделей |
| `pfn_precache_model` / `transfer_consistency_info` | `0` / `0` | ничего не прекешировано/не перенесено |
| `load_game_state` | `false` | сейва нет => вызывающий спавнит из entity script |
| `load_progs` / `map_is_valid` | `true` / `true` | success-путь: вызывающие выходят при неудаче; нейтральный шов не ветирует, настоящий валидатор/загрузчик переопределяет |
| `game_dll` / `library_error` / `gameinfo_sp_entity` / `gameinfo_max_edicts` | `""` / `""` / `""` / `0` | game info не подключён |

Тесты (+3, всего 20): `neutral_host_defaults_are_empty_noop_and_success_paths`
(все дефолты, включая вызов каждого void-хука), 
`neutral_host_error_panics_like_c_host_error` (`#[should_panic]`),
`neutral_host_drives_owned_init_spawn_activate_flow` (end-to-end
`sv_new_game` на нейтральном хосте доходит до `ss_active`).

Проверка:

```
CARGO_TARGET_DIR=/tmp/opencode/real-w2b070b cargo test
# 20 passed; 0 failed (+ 0 doc-tests) — GREEN, без варнингов
# поиск паникующих плейсхолдер-макросов по src — пусто (0)
```

До realization: 70 плейсхолдеров в дефолтах `SvInitHost`, 17 тестов.
Остающееся: боевой движок переопределяет world/game/net/cvar/fs-хуки
по-настоящему; типы помечены `dedup` — интегратору сводить с общими.

## RUNTIME INTEGRATION (W2-B070: `RealSvInitHost`)

Добавлен конкретный `RealSvInitHost` (`src/lib.rs`, после нейтрального
хоста): все **70** методов трейта `SvInitHost` переопределены (0
унаследованных дефолтов), в прод-имплементации **0** `panic!`/`todo!`/
`unimplemented!`. Нейтральный `TodoSvInitHost`/`NeutralSvInitHost` и его
тесты не тронуты.

### Зависимости (path deps, только вызываемые API)

```
w2_b039 = { path = "../W2-B039" }   # CmdSystem: execute_string/cbuf/msg
w2_b043 = { path = "../W2-B043" }   # CvarSystem
w2_b045 = { path = "../W2-B045" }   # Filesystem
w2_b054 = { path = "../W2-B054" }   # load_brush_model/ModelRegistry
```
Cargo.lock: добавлено 4 пакета. НЕ подключены (проверено, API не ложится):
`w2_b076` (`SvWorld::Model` — собственный тип без BSP-загрузчика/конверсии
из `w2_b054::BrushModel`; `clear_world` в C — `SV_ClearWorld`, physics-links,
не модели), `w2_b069` (`EngineFuncs` — таблица для загрузчика DLL, ни один
хук `SvInitHost` её не потребляет; спавн/активации вызываемыми функциями
`w2_b069` не экспонирует).

### Делегировано соседям (реальные вызовы)

| Группа | Куда | Детали |
|---|---|---|
| cvar get/set ×8 | `w2_b043` | `variable_integer/value/string`, `set_float`, `full_set`, `reset`; `modified` — `find().modified` + локальный cleared-set (в `w2_b043` нет публичного сброса флага); алиас `sv_maxclients`↔`maxplayers` (один convar в C) синкается сеттерами |
| `fs_file_time`, `fs_load_file` | `w2_b045` | `file_time` (`-1`→`None`), `load_file` (хвостовой NUL срезается) |
| `load_world` | `w2_b045`+`w2_b054` | байты по search path → `load_brush_model(LoadContext::for_world(), NoTextureLoader)`; мир кладётся в `ModelRegistry` под handle 1 (`Mod_Handle(1)`); `LoadedWorld{checksum, entities, numsubmodels}`; checksum — локальный порт `CRC32_MapFile` (`'HSAX'` в сингле, CRC по лампам кроме ENTITIES в МП, `pub fn map_file_checksum`) |
| `register_model`, `mod_free_unused` | `w2_b054` | `ModelRegistry::register_model` поверх `FsByteSource(&Filesystem)`; `free_unused` |
| `execute_string`, `cbuf_add_text`, `cbuf_insert_text`, `msg`, `msg_dev` | `w2_b039` (+`w2_b043`) | `CmdSystem` (`src_command`); `latch` → `CvarSystem::latched_f`; `exec <file>` → FS + `cbuf_execute`; изменения зеркала `MemoryCvars` тянутся обратно в `w2_b043` |
| `map_is_valid` | `w2_b045`+`w2_b054` | файл читается, BSP парсится, entities содержат `spawn_entity` (сильнее дефолтного `true`) |
| частично: `host_set_server_state`, `log_print_server_vars` | `w2_b043` | синк cvar `host_serverstate`; дамп `name = string` по реестру |

### Neutral-but-real / состояние хоста (без соседнего API в периметре)

- `load_progs` — success-путь по контракту трейта (запись попытки,
  `progs_loaded=true`, возврат `true`); `game_dll`/`gameinfo_max_edicts`/
  `gameinfo_sp_entity`/`library_error` — конфигурационные поля хоста
  (в `w2_b045` gameinfo-парсер заглушен, полей gamedll/max_edicts нет).
- Остальные game/net/physics/save-хуки ведут наблюдаемое состояние
  (`events`, счётчики, очереди `svc_*`, `spawned_entities`, пул строк):
  `host_error` (запись в `errors` + возврат, без panic — вызывающие
  отдают 0), `pfn_precache_model` (запись запроса, возврат 0: индекс
  прекеша живёт в `ServerInit`, обратки у хоста нет), `load_game_state`
  (`false` — вызывающий спавнит из entity script), `double_time`
  (реальный `SystemTime`), `is_dedicated`/`is_in_menu`/`get_string`/
  `physinfo_set_modified`/`transfer_consistency_info` — поля хоста.

### Тесты (+3, всего 23)

- `real_host_e2e_new_game_on_temp_gamedir`: временная gamedir, минимальная
  валидная HL-BSP (2 сабмодели) + `.ent`-патч; полный `sv_new_game` до
  `ss_active` (checksum МП, handle 1/регистрация `*1`, ent-текст в
  `spawn_entities`, physics=4, `server_activate(3,2)`, exec cfg → skill=3).
- `real_host_cvar_roundtrip_and_latch`: дефолты `sv_main.c`, алиас
  maxplayers, modified/clear, отложенный latch через `execute_string`.
- `real_host_load_world_errors_are_recorded_not_panicked`: мусорный и
  отсутствующий BSP — ошибки в `errors`, пустой мир, без паник.

Проверка:

```
CARGO_TARGET_DIR=/tmp/opencode/rt-w2b070 cargo test
# 23 passed; 0 failed (+ 0 doc-tests) — GREEN, без варнингов
```

## SERVER SPAWN FIX (W2-B070: цепочка на реальной карте `awp_lego_2`)

Контекст: W2-B046 `server_spawn_point()` (`sv_init_game -> sv_spawn_server ->
sv_level_init -> host.primary_player_spawn()`) вживую вернул `None` на
`awp_lego_2`. Периметр фикса — только W2-B070; W2-B046/W2-B019 не тронуты.

### Корневая причина `None` (две, в порядке цепочки)

1. **Гейт `svs.initialized` / проги (первый отказ в боевом фасаде).**
   `sv_init_game` ставит `svs.initialized = true` только после успешного
   `host.load_progs(...)` (`src/lib.rs:2262-2278`, затем `:2351`). У
   `RealSvInitHost` по умолчанию `allow_stub_progs=false`, а `game_dll_name`
   пуст (в W2-B046 `sv_game_dll_hint` по умолчанию `""`, сеттера боевого
   вызова в `server_spawn_point` нет): `probe_game_dll("")` возвращает
   ошибку «no game dll configured», `load_progs=false`, `sv_init_game`
   выходит без инициализации, `sv_spawn_server` возвращает `false`
   (`:2170-2172`), `primary_player_spawn` не вызывается. Это **не баг
   W2-B070**, а контракт: успешный dlopen без хендшейка тоже честно
   возвращает `false` (`:1369-1382`). Починить внутри W2-B070 нельзя без
   фейкового успеха — см. спеку вызова для W2-B046 ниже.

2. **FS-путь мира (второй отказ, виден даже при снятом гейте 1).**
   `RealSvInitHost::load_world` читал карту только через
   `fs.load_file("maps/<name>.bsp")`. ФС фасада W2-B046 `sibling_fs()`
   при пустом `loaded_gamefolder` (хост построен до `fs_load_game_info`)
   содержит лишь basedir=root + plain-path root — gamedir `cstrike/` не
   зарегистрирован, `load_file` промахивается, хост возвращает пустой
   `LoadedWorld` (entities = `""`, numsubmodels = 0, ошибка только в
   `errors`). Дальше: `sv_entity_script` отдаёт пустые
   `worldmodel.entities`, `spawn_entities` парсит пустой текст,
   `spawned_player_spawns` пуст, `primary_player_spawn() == None`.
   Воспроизведено интеграционным тестом на реальном BSP до фикса
   (сценарий A: `allow_stub_progs=true`, FS без gamedir → `None`;
   сценарий B с gamedir → работал и до фикса).

Остальные звенья проверены и невиновны: чексумма (`map_file_checksum`,
не ноль на карте), `sv_level_init` load_game=false ветка (спасает
`reset_global_state` + `sv_entity_script` + `spawn_entities`), парсер
`player_spawns_from_entities` на реальном тексте (origin
`"-352 -992 64"`, classname `info_player_start` — находится),
`primary_player_spawn` (первый `info_player_start`).

### Фикс (только W2-B070)

- `RealSvInitHost::world_game_dir_candidates()` — корни из полей FS хоста
  (`basedir`, `rootdir`, `gamedir`, plain-пути search path + родители);
  кандидаты — сами корни и подкаталоги с `liblist.gam` по имени. Семантика
  как `world_game_dir_candidates` в W2-B019.
- `RealSvInitHost::read_world_map_direct(path)` — прямой `std::fs::read`
  по `<кандидат>/<path>` (как `read_world_map_direct` в W2-B019).
- `RealSvInitHost::world_file_bytes(path)` — сначала FS
  (`load_file_with_size`, размер без хвостового NUL), при промахе — прямой
  fallback. Используется в `load_world` и `map_is_valid` (был только
  `fs.load_file`).
- `.ent`-патч (`fs_load_file`/`fs_file_time` в `sv_entity_script`) не
  тронут: fallback карты байт-точный, патч остаётся FS-семантикой.

### Интеграционный тест

`tests/server_spawn_awp_lego.rs` (новый, +1 тест): путь из env
`AWP_LEGO_BSP` или `CS16_DIR/cstrike/maps/awp_lego_2.bsp` /
`CS16_DIR/maps/awp_lego_2.bsp` (как W2-B074 `player_physics_bsp.rs`; нет
файла — skip). Строит `RealSvInitHost` с FS в точности как W2-B046
`sibling_fs`, прогоняет `sv_init_game + sv_spawn_server + sv_level_init`
для `awp_lego_2`, утверждает `primary_player_spawn.is_some()`, classname
`info_player_start`, origin ≈ [-352, -992, 64], непустые
`worldmodel.entities`, ненулевой checksum. Сценарии: A — FS без gamedir
(гейт 2, fallback), B — FS с gamedir (штатный путь), C — прямой
`load_world` на FS без gamedir.

### Спека вызова для W2-B046 (`server_spawn_point`)

Чтобы цепочка поднялась вживую, фасаду до/внутри `server_spawn_point`
нужно (W2-B046 не правился в этом проходе — это контракт):

1. `host.game_dll_name` ← из gameinfo (`gamedll`); без него `load_progs`
   честно падает и `initialized` не ставится.
2. Реальный хендшейк игровой DLL (GiveFnptrsToDll -> GetEntityAPI2/
   GetEntityAPI -> GetNewDLLFunctions -> pfnGameInit) с живым
   `EngineFuncs` (W2-B069) — либо, только для headless-спавна без DLL,
   явный `host.allow_stub_progs = true` (диагностический путь; `pfnSpawn`
   при этом НЕ зовётся, спавн — парсинг entity-текста).
3. `loaded_gamefolder` = `cstrike` до конструирования sv-хоста — желательно
   (штатный FS-путь); после фикса W2-B070 карта находится fallback'ом и
   без него, но `.ent`-патч при этом не применится.
4. `sv_max_edicts_hint` > 0 (gameinfo `max_edicts`): сейчас дефолт 0 →
   `baselines_len=0`, на спавн не влияет, но ломает бейзлайны.

### Остаточные заглушки

- `pfnSpawn` игровой DLL НЕ вызывается: `RealSvInitHost::spawn_entities`
  только парсит entity-текст в `spawned_player_spawns` (аллокация edict'ов
  и `pfnSpawn` — периметр DLL-хендшейка, `load_progs` см. выше).
- `pfn_precache_model` возвращает 0 (индекс прекеша живёт в `ServerInit`),
  `server_activate`/`server_deactivate`/`reset_global_state` и прочие
  game/net/physics-хуки ведут только наблюдаемое состояние хоста.
- `load_game_state` всегда `false` (сейв-подсистема вне периметра) —
  вызывающий спавнит из entity script, что для новой игры и нужно.

### Проверка

```
CARGO_TARGET_DIR=/tmp/opencode/rt-w2b070spawn cargo test
# 23 passed; 0 failed (lib) + 1 passed; 0 failed (tests/server_spawn_awp_lego)
# + 0 doc-tests — GREEN, без варнингов
CS16_DIR=/home/heratxd/cs16base CARGO_TARGET_DIR=/tmp/opencode/rt-w2b070spawn cargo test
# тот же итог: интеграционный тест реально грузит awp_lego_2.bsp
# (без CS16_DIR — SKIP, тест проходит пустым)
```

Baseline до фикса: `23 passed; 0 failed`. После фикса: lib 23 passed,
интеграционный +1 passed (с картой — реальная загрузка; без env — skip).
`Cargo.lock`/`target` в батче удалены (проверено `git status`).

## PFNSPAWN LIVE

Пункт «`pfnSpawn` НЕ вызывается» в «Остаточных заглушках» выше —
**superseded** этим разделом.

`RealSvInitHost::spawn_entities` после парсинга (если DLL хендшейкнута
через `handshake_live_game_dll` в `load_progs`, W2-B069) зовёт живой
`spawn_live_entities` по C `SV_SpawnEntities`/`SV_LoadFromFile`/
`SV_ParseEdict` (sv_game.c:4930-5150):

1. `SpawnState` пул (`max_edicts` хоста, мин. 16); ДО спавна выставляются
   `globals.max_entities/max_clients/mapname/time` и
   **`globals.p_string_base`** = арена пула (C `SV_AllocStringPool`;
   без неё `STRING(i)` в DLL = NULL+i → краш, см. W2-B069 PFNSPAWN).
2. Spawn-тела enginefuncs ставятся на host-таблицу И на DLL-копию
   `g_engfuncs` (`install_spawn_enginefuncs_with_dll_copy`, dlsym
   `g_engfuncs`), `SpawnState.globals` = та же `CGlobalVars`.
3. Worldspawn первым, пресеты C:5130-5133 (`modelindex=1`,
   `model=MAKE_STRING(world)`, `SOLID_BSP`, `MOVETYPE_PUSH`).
4. Per-entity как C: alloc edict → `classname=ALLOC_STRING` →
   per-class spawn по `dlsym(classname)` (`SV_AllocPrivateData`:984) →
   если free/FL_KILLME — пропуск KV+pfnSpawn (C:4984) → пары через
   `pfnKeyValue` (angle→angles, light→light_level, wad/classname skip)
   → `pfnSpawn(ent)`; `-1` без FL_KILLME → free+inhibited (C:5076).
   После всех: world origin/angles clear (C:5091-5092).
   Счётчики на хосте: `pfn_spawn_calls`, `spawned_edict_count`,
   `spawn_inhibited`, `spawned_worldspawn_classname`,
   `live_player_start_origin`, доступ `live_edict(i)`/`live_edict_classname(i)`.

Dep-edges: `w2_b069` добавлен в Cargo.toml (был только `w3_b081`).

Тест `tests/pfnspawn_live_cs.rs` (живой): хендшейк →
`sv_spawn_server`/`sv_level_init` на `awp_lego_2` (`CS16_DIR`, нет —
skip) → assert pfnSpawn/pfnKeyValue/pfnGameInit != 0, edicts ≥ 2,
worldspawn classname, `info_player_start` origin [-352,-992,64] в живых
edict'ах, хиты precache_model/alloc_string > 0.

Проверка (baseline с незакоммиченным черновиком предшественника →
финал): baseline lib `23 passed; 0 failed`, live-тест — **SIGSEGV**
(11) на func_ladder (ordinal string-pool, см. W2-B069 PFNSPAWN LIVE #1);
после фикса pure-слотов — ещё SIGSEGV в `CBaseDoor::Spawn ->
pfnMakeVectors` (W2-B069 #2). Финал:

```
CS16_DIR=/home/heratxd/cs16base CARGO_TARGET_DIR=/tmp/opencode/rt-w2b070spawn4 cargo test
# lib: 23 passed; 0 failed
# tests/pfnspawn_live_cs: 1 passed — PFNSPAWN events:
#   pfn_spawn_calls=313 spawned=313 inhibited=0 worldspawn="worldspawn"
#   live_start=Some([-352.0, -992.0, 64.0])
#   enginefuncs hits: precache_model=121 precache_sound=156
#   cvar_register=0 alloc_string=51 sz_from_index=0
# tests/server_spawn_awp_lego: 1 passed; doc-tests 0 — GREEN
```

`sz_from_index=0` при живых спавнах подтверждает: CS идёт через
`pStringBase`-арифметику, не через `pfnSzFromIndex`. Без `CS16_DIR`
live-тест скипается и проходит пустым. `Cargo.lock` в батче удалён;
`target/` — внешний (`CARGO_TARGET_DIR` в /tmp/opencode).

## ENGINEFUNCS LIVE (B070 сторона)

Пункт «`pfn_precache_model` возвращает 0» выше — superseded: тела
живые в W2-B069 (`install_live_enginefuncs`), хендшейк резервирует
entity-хэш-таблицу legacy `GetEntityAPI` после API2 (иначе
`pfnServerActivate` SIGFPE в `CaseInsensitiveHash` div-by-zero).

Проверка:
```
CS16_DIR=/home/heratxd/cs16base CARGO_TARGET_DIR=/tmp/opencode/rt-w2b070live2 cargo test
# lib: 23 passed; 0 failed
# tests/pfnspawn_live_cs: 1 passed — PFNSPAWN events:
#   pfn_spawn_calls=313 spawned=50 inhibited=263 worldspawn="worldspawn"
#   live_start=Some([-352.0, -992.0, 64.0])
#   enginefuncs hits: precache_model=93 precache_sound=156
#   cvar_register=0 alloc_string=49 sz_from_index=0
# tests/server_spawn_awp_lego: 1 passed; doc-tests 0 — GREEN
```
`spawned=50` честно: `CLight::Spawn` удаляет 225 светов без
`targetname` живым `REMOVE_ENTITY` (см. W2-B069 ENGINEFUNCS LIVE).

## VARIADIC+EXECUTE (W2-B070 сторона)

Baseline до: `CARGO_TARGET_DIR=/tmp/opencode/rt-w2b070var cargo test` — GREEN, 23 lib + 1 pfnspawn + 1 server_spawn.

- **spawncount**: `spawn_live_entities` в начале после существующего state инкрементит `SpawnState.spawncount` (`bump_spawncount()`, W2-B069); при первом спавне (пул только создаётся) инкремент после создания не делается — интегратор с фасада при спавне без этого пути ставит сам. Гейт `pfnChangeLevel` в W2-B069 читает это поле.
- **ServerExecute**: новый `RealSvInitHost::execute_server_commands() -> usize` — дренирует `SpawnState.server_commands` + pending `server_executed_commands` (от тел pfnServerExecute W2-B069) и исполняет каждую строку через `execute_string` (CmdSystem w2_b039, как штатный путь консоли); событие `server_execute:executed=N`. Вызывается автоматически в конце `spawn_live_entities`. Без spawn_state — 0.

Тест `server_execute_drains_queue_through_cmd_system` (новый, +1): очередь из 3 cvar-команд + 1 через живой pfnServerExecute → все 4 применены консолью (skill/deathmatch/coop/sv_cheats), списки пусты, `server_executed_count=3`, повторный drain — 0.

Проверка: `CARGO_TARGET_DIR=/tmp/opencode/rt-w2b070var cargo test` — GREEN, 24 lib + 1 pfnspawn + 1 server_spawn passed / 0 failed (+0 doc).

#### NEEDS (VARIADIC+EXECUTE, интегратору)

- При спавне минуя `spawn_live_entities` интегратор обязан: `st.bump_spawncount()` + после спавн-фазы `host.execute_server_commands()`.
