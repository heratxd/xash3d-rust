# W3-B184 — CustomGame.cpp (208)

Оригинал: `xash3d/mainui/menus/CustomGame.cpp` — меню «Custom Game»
(список модов, Activate / Visit web site / Done). Крейт:
`batches/W3-B184/`, пакет `w3_b184`, edition 2021, ZERO deps, только
`src/lib.rs` (+ этот SUMMARY).

## Сделано (done) — реальная логика оригинала

| API | Оригинал | Что портировано |
|---|---|---|
| `MenuModListModel::update(eng)` | cpp 106-137 | `get_games_list`; на мод: dir/website/type/version/size через `q_strncpy`, заголовок с веткой обрезки, size: `size[0] && atoi(size)!=0` иначе `"0.0 Mb"`; `m_i_num_items = numGames` (кламп к 512, см. ниже) |
| `get_columns/get_rows/get_cell_text` + `BaseModelOps` | cpp 37-42, BaseModel.h:36-52 | 4 колонки; строки = `m_i_num_items`; ячейка = `modsDescription[line][column]` (C-строка до NUL); `sort` по умолчанию `false` (BaseModel.h:52) |
| `change_game(eng, extra)` / `MenuCustomGame::change_game` | cpp 74-79 | `ClientCmd(FALSE, "game %s\n")`; буфер `cmd[128]` эмулирован обрезкой до 127 символов |
| `go_to_site(eng, extra)` / `go2_site` | cpp 81-86 | `if (url[0]) ShellExecute(url, NULL, false)`; пустой/`None` — no-op |
| `MenuCustomGame::update_extras(current)` | cpp 88-99 | `load.pExtra=modsDir[i]`, `load` серый при `stricmp(dir, current)==0`; `go2url.pExtra=modsWebSites[i]`, серый при пустом; `msgBox.onPositive.pExtra=modsDir[i]` |
| `MenuCustomGame::init(eng)` (`_Init`) | cpp 144-183 | баннер `gfx/shell/head_custom`; items background/banner/load/go2url/done/modList в исходном порядке; три кнопки с `L()`-именами/статусами и `PC_ACTIVATE/PC_VISIT_WEB_SITE/PC_DONE`; `load.onReleasedClActive=MakeOpenEvent()`; таблица: `onChanged=UpdateExtras`, колонки `GameUI_Type/.20 Name/.50 Ver/.15 Size/.15`, `SetModel→Update()`, `SetRect(360,230,-20,465)`; msgbox `"Leave current game?"`, `onPositive=ChangeGame`, `Link(this)`; поиск текущего мода (`stricmp`): `SetCurrentIndex` + `UpdateExtras`, только при совпадении |
| `load_released[_route](eng, client_active)` | cpp 151-152 + BaseItem.cpp:137-139 | активный клиент → `onReleasedClActive` (msgbox opened), иначе `onReleased` (`ChangeGame` с `pExtra`) |
| `msg_box_positive_released(eng)` | cpp 98, 168 | `ChangeGame` с `onPositive.pExtra` |
| `go2url_released(eng)` / `done_released()` | cpp 154-157 | `Go2Site` с `pExtra` / `Hide` |
| `ui_custom_game_precache(eng)` | cpp 190-193 | `PIC_Load(ART_BANNER)` |
| `ui_custom_game_menu(menu, eng)` | cpp 200-207 | гейт `host_allow_changegame == 0.0` → return (NaN — truthy, как в C), иначе `Show()` |
| `ui_custom_game_global()` + `MENU_CUSTOMGAME` | cpp 72, 208 | статик `uiCustomGame` → `OnceLock<Mutex<..>>`; `ADD_MENU(menu_customgame,…)` → `MenuEntry{cmd,precache,show}` (dedup) |

Вспомогательно (dedup, нужное файлу): `GameInfo` (gameinfo.h целиком,
`type`→`mod_type`, char-массивы→`String`), `CustomGameEngine` трейт
(`EngFuncs` + `gMenu.m_gameinfo.gamefolder` + `L()`), `q_strncpy[_n]`
(Utils.h:153), `stricmp`/`c_atoi` (CRT), `color_strlen` (Utils.cpp:120:
пропуск `^<digit>` + точная эмуляция автомата `Con_UtfProcessChar` со
сдвигом-байт-багом — для UTF-8 это `visible-1`), `bound_i32`
(Primitive.h:29), `PicButtonState` (SetGrayed через `QMF_GRAYED=BIT(1)`,
ctor-флаг `QMF_DROPSHADOW`), `YesNoMessageBoxState`,
`MenuTableState` (`SetupColumn` с проверкой `[0,16)`, `SetCurrentIndex =
bound(0, idx, GetRows())` — Table.cpp:157, верхняя граница `rows`),
`MenuFrameworkState` (имя/баннер/items/show/hide), алиасы
`CMenuCustomGame/CMenuModListModel/CMenuPicButton/CMenuYesNoMessageBox/
CMenuTable/CMenuFramework/GAMEINFO`, константы `ART_BANNER`, `MAX_MODS=512`,
размеров ячеек 64/256/32, `PC_DONE=19/PC_ACTIVATE=63/PC_VISIT_WEB_SITE=65`.

Баг-фор-баг (observable): обрезка заголовка при `ColorStrlen>31` —
`Q_strncpy(dst,title,28)` кладёт NUL в `[27]`, точки пишутся в `[28..30]`
уже после NUL, поэтому как C-строка виден 27-символьный префикс без точек
(сырые байты в `mods_description` сохраняются и тестятся). Из-за сдвига в
`ColorStrlen` порог срабатывает с 33 видимых символов; 32-символьный
заголовок уходит в else-ветку и режется до 31.

Тесты в `#[cfg(test)]` (11): маппинг полей/ячеек и фолбэк размера,
atoi-квирки (`0.5 Mb`→фолбэк, `-3`/`+7` проходят), обрезка `Q_strncpy`
(63/255/31), `color_strlen`+точка-баг (32 vs 33, сырые `...` в буфере,
цветной заголовок), кламп 600→512, полный `_Init` (баннер, items-порядок,
кнопки/пикчи/колбэки, колонки с `L:`, rect, msgbox, выбор текущего мода
с другим регистром), `_Init` без совпадения (extras остаются `None`),
`update_extras` после смены индекса + bound-семантика таблицы,
`ChangeGame/Go2Site` (пустой/None URL, обрезанная команда 127),
маршруты released (msgbox при активном клиенте, `ChangeGame` без,
`onPositive`, `go2url`, Done→Hide), precache/гейт cvar (0/1/NaN) и
регистрация `menu_customgame`.

## Stub (реализовано как заглушка, не оригинал)

- `MenuFrameworkState/MenuTableState/YesNoMessageBoxState/PicButtonState` —
  только состояние и проводка этого файла; настоящие `CMenuFramework`
  (стек окон, Show/Hide-анимации, `AddItem`/`Item::Init`), `CMenuTable`
  (Draw/Key/scrollbar/sorting), `CMenuYesNoMessageBox` (yes/no-кнопки,
  `ToggleInactive`, Draw/KeyDown) — отдельные порты (dedup/NEEDS).
- `msg_box.opened` — bool-маркер открытия вместо `QMF_INACTIVE`-окна;
  `msg_box_positive_released` не скрывает msgbox (внутренняя логика
  YesNoMessageBox). `MenuTableState.on_changed_registered` — маркер
  вместо живого `CEventCallback`; вызов делает `update_extras` вручную.
- `pExtra` — клоны `String`, сделанные в `UpdateExtras`, вместо указателей
  на ячейки массива модели (алиас намеренно не сохранён).
- `PicButtonState.picture` — только `EDefaultBtns`-id; загрузка
  `buttonsPics[ID]`, звук/фокус/гейтинг серых кнопок в `_Event` — dedup.
- `done` хранится полем, хотя в C++ результат `AddButton` выброшен
  (только для наблюдаемости в тестах).
- `localize` — через трейт; ключи `L(...)` в `_Init` передаются как есть.

## NEEDS

- При интеграции mainui заменить dedup-типы общими: `GameInfo`
  (gameinfo.h; решить судьбу фиксированных размеров char-массивов на
  границе движка — сейчас обрезка только в модели), `EngFuncs`/`gMenu`
  (`GetGamesList` возвращает `**GAMEINFO`: нужен конвертер в `Vec<GameInfo>`,
  `ClientCmd`/`ShellExecute`/`PIC_Load`/`GetCvarFloat`, `L()` из
  MenuStrings), `CMenuBaseModel` (BaseModel.h), `CMenuFramework`/
  `CMenuTable`/`CMenuYesNoMessageBox`/`CMenuPicButton`/`CEventCallback`
  (controls/*), `QMF_*`/`bound`/`PC_*` (Primitive.h/BtnsBMPTable.h),
  `ColorStrlen`/`Q_strncpy`/`stricmp`/`atoi` (Utils.h/Utils.cpp).
- Подключить настоящий `CMenuItemsHolder::AddItem` (порядок items,
  `item->Init()`) и диспетчер `_Event(QM_RELEASED)`; `load_released_route`
  тогда станет не нужен как публичный API.
- Явное расхождение с C++: `numGames > MAX_MODS` клампится вместо
  переполнения статических массивов; вне-диапазонные `GetCellText`
  возвращают `""` вместо UB; `pExtra=NULL` не крашит.
- После `Update()` в C++ `pExtra` кнопок указывают на перезаписанные
  ячейки; в порте это клоны на момент `UpdateExtras` — при интеграции
  на настоящем `CEventCallback` вернуть указатели или обновлять extras
  при каждом `Update`.
- Тесты (PASS 1): файлы только записаны, `cargo test` не запускался —
  проверка на стороне оркестратора.
