# W3-B182 — mainui/menus/CreateGame.cpp (342 строки)

Крейт: `w3_b182`, edition 2021, ZERO deps, один `src/lib.rs` (~1340 строк с тестами).

## API готово (REAL)

- `MapListModel` (`CMenuMapListModel`): `get_columns()==2`, `get_rows()==num_items`,
  `get_cell_text(line, col)` (0 — имя, 1 — описание, иначе `None`),
  `update(...)` — полный порт: no-op без `needMapListUpdate`; короткое
  замыкание `!create_maps_list || load_file("maps.lst") == None` → Done
  grayed, `num_items=0`, `con_printf("Cmd_GetMapsList: can't open maps.lst\n")`,
  флаг НЕ сбрасывается; иначе слот 0 = `GameUI_RandomMap`, пары токенов
  имя/описание с обрезкой ячеек до 63 символов (`Q_strncpy(...,64)`, буферы
  `Vec<String>` на `UI_MAXGAMES=1024`), хвостовой токен без описания →
  описание=имя и `numMaps` не растёт (1:1 с C++), `!(numMaps-1)` → Done grayed,
  в конце `needMapListUpdate=false`.
- `CreateGameMenu::begin` (`CMenuCreateGame::Begin`): индекс из таблицы
  (`<0 || >UI_MAXGAMES` → no-op), слот 0 → `random_long(1, rows)`,
  `!is_map_valid` → no-op; при `host_serverstate != 0`:
  `host_end_game("end of the game")` при `maxplayers==1.0`, иначе
  `"starting new server"`; `deathmatch=1`, `defaultmap=<map>`,
  `sv_nat = public ? nat.checked : 0`; `WriteCvar` в порядке
  password→hostname→hltv→maxplayers; `play_background_track()` (NULL,NULL);
  dedicated: `write_server_config(servercfgfile)` +
  `change_instance("#<gamefolder>", "Starting dedicated server...\n")`;
  listen: `write_server_config(lservercfgfile)`, `client_cmd(true,
  "exec <lservercfgfile>\n")`, повторный `maxplayers=atoi(buffer)`,
  финальная команда `endgame;menu_connectionprogress localserver;wait;wait;wait;maxplayers {n};latch;map {escaped}\n`
  через `client_cmd(false, ...)` (`escaped` — `escape_command(map, 256)`).
- `CreateGameMenu::init` (`_Init`): `needMapListUpdate=true`, баннер
  `ART_BANNER="gfx/shell/head_creategame"`; NAT («NAT»/
  «Use NAT Bypass instead of direct mode», `checked=true`); dedicated
  («Dedicated server»/«faster, but you can't join…»); HLTV
  («HLTV»/«Enable HLTV mode in Multiplayer», линковка `hltv`);
  adv-options серая при `!adv_server_options_available()`; Done
  (`GameUI_OK`, `PC_DONE`, открывает msgBox); таблица карт
  (`QM_SMALLFONT=1`, колонки `GameUI_Map`/`Title` по 0.5); hostname
  (max 28, cvar `hostname`); maxplayers (max 3, numbers-only, cvar
  `maxplayers`); password (max 16, center, hide, cvar `sv_password`);
  msgBox («Starting a new game will exit any current game, OK to exit?»,
  positive = Begin, linked); порядок `items`: background, banner,
  adv_options, done, cancel, host_name, max_clients, password,
  [dedicated_server — по флагу], nat, maps_list. HLTV в `items` НЕ
  добавляется (закомментирован в C++), но `WriteCvar` для него в `begin`
  сохраняется.
- Клампы `maxClients`: `max_clients_on_changed` (пустой буфер → no-op,
  ≤1 → «2», >32 → «32») и `max_clients_on_cvar_get` (пустой → atoi 0 →
  «16», ≤1 → «16», >32 → «32») — разные дефолты оригинала сохранены.
- `CreateGameMenu::vid_init` (`_VidInit`): nat (72,585), hidden при
  `public==0`; hltv (72,635); dedicated (72,685); mapsList rect
  (590,230,-20,465); поля rect (350,260/360/460,205,32).
- `reload` = `maps_list_model.update` с пробросом grayed в Done;
  `menu_entry`/`ui_create_game_menu` — гейт `GAME_SINGLEPLAYER_ONLY`;
  `ui_create_game_precache` — `pic_load(ART_BANNER)`.
- Хелперы: `c_atoi` (C `atoi`, насыщение вместо UB при переполнении),
  `dedicated_item_included()` (зеркало `#if !(Android/iPhone/Sailfish)`).
- Константы: `ART_BANNER`, `UI_MAXGAMES=1024`, `MAP_CELL_SIZE=64`,
  `UI_MAX_FIELD_LINE=256`, `QM_SMALLFONT=1`, `MENU_NAME="menu_creategame"`,
  `PC_DONE/PC_CANCEL/PC_ADV_OPT`, `GAME_*`.

## Dedup (минимальные локальные типы/трейт, помечены в коде)

- Трейт `CreateGameEngine` — все `EngFuncs::*` файла + `COM_LoadFile/ParseFile`,
  `Con_Printf`, `gMenu.m_gameinfo.gamefolder`, `UI_AdvServerOptions_IsAvailable`.
  `escape_command` — default-реализация байт-в-байт с
  `engine/common/con_utils.c:1540` (`"`→`\"`, scripting `$`→`$$`, бюджет `len`).
  `parse_file(data) -> Option<(token, consumed_bytes)>` — аналог
  `COM_ParseFile` с указателем-курсором (тело — `engine/common/common.c:31`).
- `MenuField`/`MenuCheckBox` (линковка cvar + `write_cvar` по
  `Editable.cpp:141`: строка для поля, float 0/1 для чекбокса),
  `MenuPicButton`, `MenuTable`+`TableColumn`, `MenuYesNoMessageBox`,
  `UiStatic` (только `need_map_list_update`), `GameMode`, `Rect`,
  `TextAlignment` — реальные живут в `controls/*`, `BaseMenu.h`, `Primitive.h`.
- `maps_description_ptr: Vec<String>` — поле класса C++ объявлено, но в
  файле не используется; сохранено для полноты (на дедупе можно выкинуть).

## Stub / отклонения

- Локализация `L("...")` не резолвится: в полях/модели лежат ключи как в
  C++ (`GameUI_RandomMap` и т.д.) — подстановка перевода на интеграторе.
- Каркас меню (`CMenuFramework`: `AddItem/AddButton/Show/Hide`, фон,
  рендер, события полей по вводу) не портируется: `items` — только
  порядок строк; `shown` — флаг. `onChanged/onCvarGet` — свободные
  функции, вызываемые каркасом.
- Безопасность вместо C++ UB: `item == UI_MAXGAMES` и
  `RandomLong(1, rows) == rows` (`Com_RandomLong` включительно) в C++
  читают ячейку за пределами занятых строк; здесь такой индекс → no-op
  (в C++ пустая ячейка всё равно упиралась в `!IsMapValid`). Пустой
  список (`rows < 1`) — no-op до `RandomLong`.
- `maps.lst` как `String` (C++ — байты + `COM_FreeFile`); не-UTF8 контент
  интегратор обязан сконвертировать до трейта.

## NEEDS

- Интегратору: импл `CreateGameEngine` поверх реального `EngFuncs`/
  `COM_*` движка, привязка событий Done→msgBox→`begin`, cancel→`hide`,
  `maxClients.onChanged/onCvarGet` из каркаса полей, `Reload` при
  `needMapListUpdate`.
- Дедуп: `CreateGameEngine` → общий `EngFuncs` порт (`Utils.h`);
  `MenuField/MenuCheckBox/MenuPicButton/MenuTable/MenuYesNoMessageBox/UiStatic/GameMode`
  → каноны из `controls/*` и `BaseMenu.h`; `parse_file`/`escape_command`
  → порты `common.c`/`con_utils.c`.
- Проверка: локально в /tmp-копии `cargo test` — 20 passed, 0 warnings;
  центральный `cargo test` оркестратора (PASS 1) — по месту.
