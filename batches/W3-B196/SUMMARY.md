# W3-B196 — xash3d/mainui/menus/ServerBrowser.cpp → Rust (PASS 1)

Источник: `xash3d/mainui/menus/ServerBrowser.cpp` (646 строк).
Цель: `batches/W3-B196/` (пакет `w3_b196`, edition 2021, ноль зависимостей, `src/lib.rs`).
PASS 1: только записаны файлы, `cargo test` не запускался — проверка на стороне оркестратора.

## API (done — реальная логика 1:1 с C)

- Константы: `ART_BANNER_INET/LAN/LOCK`, `MENU_LANGAME/MENU_INTERNETGAMES/MENU_RESETPING_CMD`,
  `NUM_COLUMNS=5`, колонки `COL_LOCK..COL_PING`, `TABLE_COLUMNS` (ширины 32/0.40/0.25/100/120, fixed-флаги из `_Init`),
  `GAME_LIST_RECT`, `PASSWORD_FIELD_RECT`, `PASSWORD_MAX_LENGTH=16`.
- `Server` (порт `server_t`): `adr, info, ping, name, mapname, clientsstr, pingstr, have_password, is_legacy`
  + компараторы `name/map/client/ping_cmp_ascend|descend`, `num_clients()`.
- `GameListModel` (порт `CMenuGameListModel`): `columns/rows`, `cell_type`, `cell_text`,
  `cell_colors` (legacy: alpha `*0.7`, force — packed RGBA), `is_have_password`,
  `flush(engine_time)`, `sort(column, ascend) -> bool` (с сохранённой C-причудой:
  колонка 0 → false, но `sorting_column` остаётся 0), `update() -> bool` (перегенерация
  из info + ре-сортировка; пинг/legacy-делёж НЕ пересчитываются), `add_server_to_list`
  (dedup по целой info stricmp; `ping=bound(0, now-refresh, 9.999)`, legacy → `/2`),
  `on_activate_entry(line) -> Option<Server>`.
- `ServerBrowser` (порт `CMenuServerBrowser`): `set_lan_only`, `reset_ping`, `clear_list`,
  `refresh_list` (LAN `localservers`; интернет-гейт 1000/4000мс при `cl_nat`, поджатие
  refresh к +20000), `draw` (авто-refresh +20000, снятие серости Refresh),
  `connect -> ConnectOutcome::{PasswordPrompt, Joined}` (refreshTime += 999999,
  `password=""` без пароля, `ClientJoin` + `menu_connectionprogress menu server`),
  `ask_password_positive/negative`, `join_game` (по `current_index`),
  `create_game` (`public=0/1` по lan_only + `ui_create_game_menu`),
  `nat_or_direct_changed` (WriteCvar `cl_nat`, ClearList, RefreshList),
  `init` (Create серая без server.dll, цвета свитча), `vid_init` (баннер/статус/свитч, таймеры +500),
  `show` (flush, DisableSorting, Join серая), `add_server_to_list` (фильтр `gamedir`,
  гейты init/visible; Join ungrayed даже при дубле — как в C), `update`,
  табличная сортировка `set_table_sorting_column/disable_sorting` (семантика `CMenuTable::SetSortingColumn`).
- Свободные точки входа: `ui_server_browser_precache` (PIC_Load обоих баннеров),
  `ui_server_browser_menu` (singleplayer-only игнор; демка+`cl_background` → bookkeeping → `stop`),
  `ui_internet_games_menu`, `ui_lan_game_menu`, `ui_add_server_to_list` (гейт `initialized`),
  `ui_menu_reset_ping` (Con_Printf + ResetPing).
- Хелперы: `info_value_for_key` (порт `engine/common/infostring.c:85`, ключи регистрозависимы,
  стоп на `\`/`\n`), `stricmp_c`, `color_stricmp_c` (порт `mainui/Utils.cpp:80`, пропуск `^<digit>`),
  `atoi_c`, `bound_f`, `dim_alpha`.
- `EngineEnv` (trait, dedup): `double_time/engine_time/real_time_ms`, cvar get/set,
  `client_cmd/client_join/pic_load`, `check_game_dll`, `game_folder`,
  `gamemode_singleplayer_only`, `demo_playback`, `demo_stop_bookkeeping`,
  `prompt_text_color`, `input_fg_color`, `ui_create_game_menu`, `con_printf`.
  Минимальные dedup-типы: `NetAdr/NetAdrType` (`common/netadr.h`, repr(C), 20 байт),
  `CellType` (`mainui/model/BaseModel.h`), константы `UI_PROMPT_TEXT_COLOR_DEFAULT=0xFFF0B418`,
  `UI_INPUT_FG_COLOR_DEFAULT=0xFF555555`.

Тесты (в `src/lib.rs`, 16 шт.): парсинг info (включая `\n`, пустые пары, регистр ключа),
atoi/stricmp/color-stricmp, add (поля, пинг, legacy `/2`, bound 9.999, dedup, обрезка 63/255),
все сортировки + причудa колонки 0, update+ресортировка, ячейки/цвета legacy,
гейты браузера, refresh LAN/интернет/throttle/draw, connect без пароля и с паролем
(prompt/positive/negative), init/vid_init/show, create/nat, свободные точки входа, layout NetAdr.

## Stub

- Виджеты `CMenuFramework/CMenuTable/CMenuSwitch/CMenuField/CMenuYesNoMessageBox/CMenuPicButton`
  и баннер/фон: заменены состоянием (`*_grayed`, `current_index`, `table_sorting_column`,
  `password`, `nat_is_nat`, `banner`, `create_game_status`, `nat_visible`, `waiting_password`,
  `pending_server`) и константами геометрии/заголовков. Отрисовка, ввод с клавиатуры/мыши,
  `L()`-локализация, `PC_*`-пиктограммы кнопок, msgbox «Join a network game will exit…»
  не портированы (кнопка «View game info» в C и так `NoopCb` + TODO).
- Поле пароля: `set_password_input` обрезает до 16 символов; остальное поведение
  `CMenuField` (ввод, hide) — stub.

## NEEDS

- dedup при склейке: `NetAdr/NetAdrType` → общий `netadr`; `CellType` → общий `ECellType`;
  `EngineEnv` → реальные EngFuncs (`Sys_DoubleTime`, `gpGlobals->time`, `uiStatic.realTime`,
  cvar-доступ, `ClientCmd/ClientJoin/PIC_Load/CheckGameDll`), `uiPromptTextColor/uiInputFgColor`
  из `BaseMenu`, `gMenu.m_gameinfo`, `UI_CreateGame_Menu`, `Con_Printf`.
  `demo_stop_bookkeeping` должен внутри делать `m_iOldMenuDepth = menu.Count(); m_fDemosPlayed = true`.
- UI-фреймворк: прицепить `ServerBrowser` к `CMenuFramework` (кнопки Join/Create/Refresh/Done,
  таблица с `TABLE_COLUMNS`, свитч `cl_nat`, msgbox'ы Join/Password, поле пароля) — в C это `_Init`.
- Отклонения от C (осознанные): выход за границы строки в `cell_text/on_activate_entry` → `None`
  вместо UB; `sort_by` стабильна (C `qsort` — нет), порядок равных ключей может отличаться;
  обрезка строк по символам, а не по байтам (на границе UTF-8 возможен сдвиг на символ).
  Две шкалы времени в C сохранены как есть: пинг — `Sys_DoubleTime`, `Flush` — `gpGlobals->time`.
