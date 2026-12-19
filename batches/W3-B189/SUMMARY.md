# W3-B189 — xash3d/mainui/menus/LoadGame.cpp → Rust

Порт одного файла (404 строки) в Rust, пакет `w3_b189`, edition 2021,
ноль зависимостей. Файлов: 3 (`Cargo.toml`, `src/lib.rs`, `SUMMARY.md`).

## REALIZATION (файловый бэкенд поверх PASS 1)

Before: 15 методов трейта, 14 дефолтов — паники-заглушки; 25 тестов (только фейк).
After: **0 заглушек** (grep по `src/lib.rs` и этому файлу пуст), **33 теста зелёные**
(25 прежних + 8 новых); дефолты трейта — нейтральные значения без паник
(пустой список, `0`, `(false, пустой комментарий)`, `false`-флаги,
`GAME_NORMAL`, no-op отрисовки/команд/`PIC_*`).

Конкретный `FsLoadGameBackend` (в `src/lib.rs`, рядом с трейтом; корень — gamedir,
относительные пути движка разрешаются от него через `fs_resolve`):

- `get_files_list(pattern, gamedironly)` — порт `pfnGetFilesList`/`FS_Search`:
  каталог до последнего разделителя, глоб по имени файла (`*`/`?`, без регистра —
  `glob_match`), только обычные файлы, результат отсортирован (`stringlistsort`),
  пути вида `save/<name>` с прямыми слешами; паттерн с ведущей пунктуацией — пустой
  список, как reject в `FS_Search`. Параметр переименован `sort` -> `gamedironly`
  (в C-вызове меню это третий аргумент `GetFilesList(..., TRUE)`), типы сигнатуры те же.
- `compare_file_time` — `mtime` через `std::fs::metadata`: -1/0/1, отсутствующий файл -> 0
  (как `*iCompare=0` в `COM_CompareFileTime`).
- `get_save_comment` — чтение файла + публичный чистый `parse_save_comment`
  (порт `SV_GetComment` из sv_save.c): заголовок `JSAV` (`SAVEGAME_HEADER`), версии
  (маркеры дословно: `<corrupted>`, `Gold Source <unsupported>` при 0x71,
  `<old version>`, `<unknown version>`), санити tokenCount/tokenSize, таблица токенов,
  блок GameHeader по формату писателя HLSDK `CSave::WriteFields`:
  `[i16 size=4][i16 token][i32 actualCount]`, далее записи полей
  `[i16 size][i16 token][data]` полными размерами (mapName 32 / comment 80 байт,
  NUL-паддинг; читатель C делает `pData += nFieldSize` от счётчика — ровно на первую
  запись); данные полей обрезаются на первом NUL (`Q_strncpy` в C-строку);
  префиксы `[quick]`/`[autosave]`, дата `%b%d %Y` и время `%H:%M` — из `mtime` файла
  (`localtime_r`/`strftime` FFI на Unix, UTC-календарь фолбэком); хвост `description+64`
  — игровое время по смещению `CS_SIZE+2*CS_TIME`. Отсутствующий файл ->
  `(false, пустой буфер)`, как `Q_strncpy(comment, "")` в C. Усечённый файл и индекс
  токена за таблицей -> `<corrupted>` вместо чтения за границей (в C — UB).
- `file_exists` — обычный файл под gamedir (паков/WAD движкового FS у бэкенда нет).
- Движковые хуки — шов трейта: `draw_pic`/`draw_rectangle`/`pic_load`/`pic_free`/
  `client_cmd`/`stop_background_track`/`close_menu` у бэкенда только записываются
  в журнальные поля (`draws`, `loaded_pics`, `freed_pics`, `commands`(immediate,cmd),
  `stop_bg_count`, `close_count`); `cl_is_active`/`gamemode`/`check_game_dll` —
  конфигурируемые поля, `localize` — таблица `translations` с фолбэком на ключ.
- Новые тесты (8): нейтральные дефолты трейта без паник; листинг+сравнение+exists
  по реальным файлам и модель поверх них (новые сверху); смещения полей комментария
  и хвост игрового времени на 71-символьном описании; все маркерные ветки парсера
  (bad header, GoldSource, old/future version, missing GameHeader, нет полей,
  усечение, quick/autosave, отсутствующий файл); полный флоу меню (save/load/delete)
  поверх реальных файлов с журналом команд; превью по реальному bmp; граничные
  паттерны и глоб; `fs_resolve`/локализация.
- Проверка: `CARGO_TARGET_DIR=/tmp/opencode/real-w3b189 cargo test` ->
  `33 passed; 0 failed` (+ 0 doc), GREEN. Локальных артефактов в батче нет.

## API done (REAL, чистая логика)

- `SavesListModel` (`CMenuSavesListModel`): `update` — полный порт:
  `get_files_list("save/*.sav", true)`, сортировка компаратором
  `COM_CompareSaves` (= `CompareFileTime(b, a)`, новые сверху),
  строка нового сейва при `is_save_mode && CL_IsActive()`
  (`GameUI_SaveGame_New/Current/NewSavedGame`), поля comment-буфера по
  смещениям `CS_SIZE`/`CS_SIZE+CS_TIME`/`CS_SIZE+2*CS_TIME`, ветка
  провала `GetSaveComment` (маркер `<CORRUPTED>` и т.п. в ячейку 0,
  пустой буфер — пустая строка, счётчик строк съедается как `i++`
  в for C++), кап `UI_MAXGAMES`, grayed кнопок load/save/remove и
  превью первого сейва (при пустом первом — превью не трогается,
  как в оригинале). `get_columns`=3, `get_rows`, `get_cell_text`,
  `get_alignment_for_column` (колонка 2 — `QM_RIGHT`).
- `SavePreview` (`CMenuSavePreview`, `QMF_INACTIVE`): `draw` —
  `save/<name>.bmp` (буфер 128) при наличии файла, иначе фолбэк
  `"{GRAF001"` с `QM_DRAWADDITIVE`, затем рамка `UI_DRAWRECTANGLE`-цветом.
- `MenuLoadGame` (`uiLoadGame`): `init` (координаты 72×230/280/330,
  колонки таблицы 0.30/0.55/0.15, rect 360,230,-20,465, `QM_SMALLFONT`,
  сообщение диалога, rect превью, порядок AddItem), `set_save_mode`
  (баннер head_save/head_load, видимость save/load, имя
  `CMenuSaveGame`/`CMenuLoadGame`), `update_list`, `update_game`
  (первая строка в save-режиме: remove grayed, превью сброшено),
  `load_game` (`StopBackgroundTrack` + `load "<name>"` + close),
  `save_game` (`PIC_Free` bmp перед `save "<name>"` + close),
  `delete_game`/`confirm_delete` (`killsave` с immediate=true,
  `PIC_Free`, перечитать список), `show`/`hide`/`cancel`,
  `on_delete_entry` (показ msgBox).
- Свободные функции: `ui_load_game_precache` (SAVE затем LOAD),
  `ui_load_save_game_menu` (multiplayer-only и нет game DLL — игнор,
  порядок gamemode -> CheckGameDll сохранён), `ui_load_game_menu`,
  `ui_save_game_menu`; `MENU_REGISTRATIONS` по двум `ADD_MENU`.
- Хелперы: `com_file_base` (порт из Utils.cpp), `trunc_to_c_buffer`
  (Q_strncpy/snprintf-усечение), `SaveComment` (буфер 256:
  `field(offset)`, `from_marker`, `from_fields(name,date,time,gametime)`).

## Stub (trait `LoadGameBackend`, исходное состояние PASS 1; см. REALIZATION выше)

15 методов за трейтом; файловую часть реализует `FsLoadGameBackend`
(`get_files_list`, `compare_file_time`, `get_save_comment`, `file_exists`,
`localize` — таблица), движковые хуки остаются швом интегратора:
`draw_pic`, `draw_rectangle`, `client_cmd`, `stop_background_track`,
`pic_free`, `pic_load`, `close_menu` (у бэкенда — журналы вызовов),
`cl_is_active`, `check_game_dll`, `gamemode` (у бэкенда — поля состояния).
Дефолты трейта нейтральные, без паник; `localize` по умолчанию — ключ как есть.
`NullLoadGameBackend` — явные no-op/дефолты для смоука.

## Типы (dedup, минимальные)

- `Point`/`Size`/`Rect`, `ERenderMode`+`QM_*`, `QM_LEFT/RIGHT`,
  `QMF_GRAYED/INACTIVE`, `QM_SMALLFONT`, `GAME_*`, `PC_LOAD_GAME/
  SAVE_GAME/CANCEL/DELETE`, `UI_COLOR_WHITE`/`UI_INPUT_FG_COLOR`,
  `UI_MAXGAMES`, `MAX_HINT_TEXT`, `CS_SIZE`/`CS_TIME` — dedup с
  Primitive.h/BaseMenu.h/Utils.h/BtnsBMPTable.h.
- `PicButton`, `Banner`, `YesNoMessageBox`, `Table`/`TableColumn` —
  минимальные локальные виджеты фреймворка (свои батчи: PicButton.h,
  Table.h, YesNoMessageBox.h), только используемые этим меню поля/сеттеры.

## NEEDS

- Интегратор: движковую привязку поверх EngFuncs (`ClientCmd`/`PIC_Load`/
  `PIC_Free`/`CheckGameDll`, `UI_DrawPic`/`UI_DrawRectangle`/`UI_CloseMenu`,
  `EngFuncs::StopBackgroundTrack`, `CL_IsActive`,
  `gMenu.m_gameinfo.gamemode`, `L()` — у `FsLoadGameBackend` это поля
  состояния и журналы, подменяются/расширяются при склейке);
  файловый листинг/чтение уже даёт `FsLoadGameBackend`;
  колбэки кнопок фреймворка (`onPressed/onReleased/onChanged`) подключить
  к методам меню.
- Dedup при центральной склейке: все типы выше заменить каноническими;
  `Table.szName = hintText` (алиас в C++) не воспроизведён — hint
  хранит `MenuLoadGame.hint_text`.
- Отклонения: статические массивы очищаются на каждый `Update`
  (stale `saveName[0]` в оригинале не воспроизведён); выход за границы
  — пустая строка/no-op вместо UB; `strcpy` -> усечение до буфера;
  `qsort` -> стабильный `sort_by`.

## Проверка

33 unit-теста: 25 прежних с фейковым бэкендом (сортировка newest-first, ячейки по
смещениям, corrupted/empty-ветки, save-mode row, кап 1024, усечение,
init-layout, все три команды с порядком вызовов, превью ×4 случая,
precache, обе точки входа ×игнор-ветки, регистрации, NullBackend smoke)
+ 8 новых на `FsLoadGameBackend` (см. REALIZATION).
`cargo test` (таргет в /tmp/opencode/real-w3b189): 33 passed.

## DEDUP wave2F

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml`; сам `xtypes` не правился).

- **Заменено (3)**: `Point { x, y: i32 }`, `Size { w, h: i32 }` — как обычно (`pub use xtypes::{Point, Size, Rect};`, локальные `impl new` удалены, канон тождествен). Плоский `Rect { x, y, w, h }` мигрирован на канон `Rect { pt, sz }`: вызовы `Rect::new(x, y, w, h)` без изменений (сигнатура канона та же); ширина `-20` таблицы сейвов сохранена в значениях вызовов.
- **Beyond-canon (удалено, не перенесено)**: локальные акцессоры `Rect::pos()`/`Rect::size()` — в каноне отсутствуют (есть поля `.pt`/`.sz`); внутри файла вызовов ни у одного из них нет, поэтому просто удалены вместе с impl-блоком `Rect`.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup2f-W3-B189 cargo test`): `test result: ok. 25 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`). Baseline до миграции — тот же счётчик 25.
