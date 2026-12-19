# W2-B041 — con_utils.c → Rust (PASS 1)

Источник: `xash3d/engine/common/con_utils.c` (1565 строк). Крейт: `batches/W2-B041/`,
package `w2_b041`, edition 2021, ноль зависимостей, один `src/lib.rs`.

## Что сделано

Чистая логика портирована по-настоящему; все движковые зависимости
(файловая система, реестры cmd/cvar, хост-состояние) вынесены в локальный
трейт `ConEngine` (помечен `dedup`). C-колбэки `Cmd_LookupCmds` /
`Cvar_LookupVars` с указателями на функции заменены owned-списками записей,
возвращаемыми трейтом. `cargo check` и `cargo check --tests` — чисто
(тесты PASS 1 не гонялись, только проверка компиляции).

API: 71 `pub fn` (включая методы `AutoCompleter`/`Field`) + трей `ConEngine`
(36 методов) + константы/типы. Стабов в самой портированной логике нет
(`todo!()` не используется); стаб — это все 36 дефолтных тел методов
`ConEngine` (пустые/None/false заглушки под центральный dedup).

## Таблица API

| C-оригинал | Rust | Статус |
|---|---|---|
| `DBG_AssertFunction` (`_DEBUG`) | `dbg_assert_function` | REAL (лог через `msg_dev`) |
| `Cmd_CheckName` | `cmd_check_name(argv0, name)` | REAL |
| `Con_AddCommandToList` | `AutoCompleter::add_to_list` | REAL (`@`-фильтр, кап `CON_MAXCMDS`, ci-префикс) |
| `Con_SortCmds` | `cmp_ci` / `AutoCompleter::sort_cmds` | REAL |
| `Con_PrintMatches` | `AutoCompleter::print_matches` | REAL |
| `ConcatRemaining` | `concat_remaining` | REAL (остаток после подстроки / перецитирование argv с пробелами) |
| `Con_CompleteCommand` | `con_complete_command` | REAL поверх `ConEngine` (токенизация, 2-й аргумент через dispatch, single/multi match, shortest match) |
| `Cmd_AutoComplete` | `cmd_auto_complete` | REAL (срез `\`/`/`, обрезка до `MAX_STRING-1`) |
| `Con_ClearAutoComplete` | `AutoCompleter::clear` + `con_clear_auto_complete` | REAL |
| `Cmd_GetMapList` | `cmd_get_map_list` | REAL поверх трейта: BSP-версия, gearbox/paranoia, `.ent` или lump, `message`/`mapversion`, заголовки движков |
| `Cmd_GetDemoList` / `Cmd_GetMovieList` / `Cmd_GetSavesList` / `Cmd_GetConfigList` / `Cmd_GetSoundList` / `Cmd_GetFilesList` / `Cmd_GetCustomList` | `cmd_get_*_list` | REAL (общий shell `complete_search_list`) |
| `Cmd_GetMusicList` | `cmd_get_music_list` | REAL, баг оригинала сохранён: фильтр `ext!="wav" \|\| ext!="mp3"` всегда истинен ⇒ 0 треков |
| `Cmd_GetItemsList` | `cmd_get_items_list` | REAL; dedicated-вариант свёрнут в пустой `items_path()` → `false` |
| `Cmd_GetTextureModes` / `Cmd_GetCdCommands` / `Cmd_GetGamesList` | `cmd_get_texture_modes`, `cmd_get_cd_commands`, `cmd_get_games_list` | REAL (`complete_from_candidates`, wildcard `*`) |
| `cmd_list[]` / `autocomplete_list_t` | `CMD_LIST`, `CompletionKind`, `dispatch_completion` | REAL (enum вместо fn-указателей, dedup) |
| `Cmd_CheckMapsList_R` / `Cmd_CheckMapsList` | `cmd_check_maps_list_r`, `cmd_check_maps_list` | REAL поверх трейта (генерация `maps.lst`, рекурсия gamedir→basedir, подсчёт спавнов) |
| `Cmd_WriteCvar` / `Cmd_WriteServerCvar` / `Cmd_WriteOpenGLCvar` / `Cmd_WriteRenderCvar` | `cmd_write_*_cvar` | REAL (форматы строк, пропуск phantom-cvar без desc) |
| `Cmd_WriteHelp` | `cmd_write_help` | REAL (пропуск phantom/пустых и `+`/`-` биндов) |
| `Cmd_WriteVariables` / `...Server...` / `...OpenGL...` / `...Render...` | `cmd_write_*_lines` + `cmd_write_*` (sink-вариант) | REAL |
| `CFG_END` (макрос) | `cfg_end` | REAL (проверка `written >= len+1-2`, ротация `.new/.bak`) |
| `Host_WriteConfig` | `host_write_config(e, dedicated)` + `host_write_config_dedicated` | REAL поверх трейта (вкл. faithfull `return` при незагруженном клиенте, пропускающий `NET_SaveMasters`) |
| `Host_WriteGameConfig` | `host_write_game_config` | REAL поверх трейта |
| `Host_WriteOpenGLConfig` / `Host_WriteVideoConfig` | `host_write_opengl_config`, `host_write_video_config` | REAL поверх трейта |
| `Key_EnumCmds_f` | `key_enum_cmds_f` | REAL поверх трейта |
| `Com_EscapeCommand` | `com_escape_command`, `com_escape_command_with` | REAL (`\"`, `$$` при scripting, бюджет `len`) |
| BSP-хелперы (части GetMapList/CheckMapsList_R) | `parse_bsp_header`, `bsp_lump_select`, `extra_is_paranoia`, `map_title` | REAL (pure) |
| Ent-парсинг (pure) | `parse_tokens`, `parse_ent_for_map_list`, `parse_ent_for_maps_list`, `q_atoi` | REAL (упрощённая токенизация в духе `COM_ParseFile`) |
| FS-хелперы | `file_extension`, `file_base`, `map_file_base`, `strip_extension`, `default_extension` | REAL-предположения (см. NEEDS) |
| Статич. `autocomlete_t con` | `AutoCompleter` | REAL (owned `Vec<String>` вместо `char*[4096]`) |
| `field_t` | `Field` | dedup-тип |

Движково-зависимые (стаб через дефолты трейта, список для dedup):
`Msg`/`MsgDev`, `Cmd_TokenizeString`/`Cmd_Argc`/`Cmd_Argv`, реестры
cmd/cvar, `FS_Search`, загрузка байтов/BSP/`.ent`, `FS_FileSize`,
`FS_WriteFile`, `FS_Open("w")`/`FS_Printf`/`FS_Close`/`FS_Delete`/
`FS_Rename`/`FS_FileExists`/`FS_AllowDirectPaths`, `Sys_CheckParm`,
`Q_timestamp`, `clgame.hInstance`/`cls.*`/`KB_Find`, `Key_WriteBindings`,
`SV_InitGameProgs`, `CSCR_WriteGameCVars`, `NET_SaveMasters`,
`Host_IsDedicated`, `SI.games`, `GI->mp_entity`, `con_gamemaps->integer`,
`clgame.itemspath`.

## NEEDS (для центрального dedup / PASS 2)

- Реальная реализация `ConEngine` поверх движка: все 36 дефолтов — заглушки.
- Типы `Field` (= `field_t`), `FileHandle` (= `file_t*`), уровни `D_NOTE`/
  `D_ERROR`/`at_error` сейчас строки — свести с общими типами движка.
- Проверить семантику `FS_FileBase` vs `FS_MapFileBase` и
  `FS_StripExtension`/`FS_DefaultExtension` по `filesystem.c` (здесь — правдоподобные аналоги).
- `FS_LoadFile` (`.ent`, `gamedironly=true`) и чтение BSP (открытие+`FS_Read`
  первых `MAX_SYSPATH` байт + seek в lump) сведены в один `fs_load_bytes`
  (целый файл) — при dedup может понадобиться range-чтение.
- `Cmd_TokenizeString` в тестах мока наивен (`split_whitespace`); реальный
  токенизатор с кавычками — движковый.
- C: `field_t.buffer` — `char[256]`, `Q_sprintf` в него без проверки длины;
  Rust `String` растёт. Обрезка до 255 есть только в `cmd_auto_complete`.
- `set_completed`/`cut_completed` режут по char-границам (C — по байтам);
  для не-ASCII путей возможна разница.
- `COM_ParseFile`-токенизатор упрощён: нет вложенных кавычек с эскейпами и
  прочих нюансов оригинала; `\r` обрабатывается как whitespace.
- В `Cmd_GetMapList` при отсутствующем `.ent`/lump C печатает
  `message="^1error^7"`, а при наличии ents без ключа `message` — пустую
  строку; повторено.
- `_DEBUG`-вариант `DBG_AssertFunction` в C есть только под `#ifdef _DEBUG`;
  в Rust функция всегда доступна.
