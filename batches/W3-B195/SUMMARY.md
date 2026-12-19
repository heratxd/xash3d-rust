# W3-B195 — `xash3d/mainui/menus/SaveLoad.cpp` → Rust (standalone crate `w3_b195`)

## Files
- `Cargo.toml` — package `w3_b195`, edition 2021, zero dependencies.
- `src/lib.rs` — порт + `#[cfg(test)]` (12 тестов).
- `SUMMARY.md` — этот файл.

## Public API: 32 top-level item
- **19 `pub const`**: `ART_BANNER` ("gfx/shell/head_saveload", свой файл) +
  dedup-константы: `MAX_HINT_TEXT=512`, `QMF_INACTIVE=1<<2`, `QMF_NOTIFY=1<<9`,
  `GAME_NORMAL/GAME_SINGLEPLAYER_ONLY/GAME_MULTIPLAYER_ONLY=0/1/2`,
  `PC_LOAD_GAME=4`/`PC_SAVE_GAME=12`/`PC_DONE=19` (порядковые из
  `EDefaultBtns`), `MAX_FRAMEWORK_PICBUTTONS=16`,
  `QM_DEFAULTFONT/QM_SMALLFONT/QM_BIGFONT/QM_BOLDFONT=0/1/2/3` (без
  `CLIENT_DLL`), `UI_SMALL/MED/BIG_CHAR_HEIGHT=20/26/40` (BIG — ветка без
  `CS16CLIENT`; в C под `CS16CLIENT` было бы 50).
- **9 типов**: `ButtonAction` (LoadGameMenu/SaveGameMenu/Hide — сюда
  сворачиваются `UI_LoadGame_Menu`/`UI_SaveGame_Menu`/`VoidCb(&Hide)`),
  `BannerBitmap`, `BackgroundBitmap`, `CMenuAction`, `CMenuPicButton`,
  `MenuItem` (Background/Banner/Button(n)/HintMessage) — все dedup,
  только поля, которые дёргает SaveLoad.cpp; `SaveLoadHost` (трейт, ниже);
  `CMenuSaveLoad`; `MenuEntry`.
- **4 `pub fn`**: `format_hint_text`, `ui_save_load` (глобальный
  `static uiSaveLoad` через `OnceLock<Mutex<..>>`), `ui_save_load_precache`,
  `ui_save_load_menu` + `MENU_SAVELOAD` (`ADD_MENU(menu_saveload, ...)`).

## Реальная логика (done, дословно по C)
- `CMenuSaveLoad` ctor: имя `"CMenuSaveLoad"`; поля `hint_message`/`hint_text`.
- `_Init` (SaveLoad.cpp:47-69) в исходном порядке: `snprintf` подсказки
  `"During play, you can quickly save your game by pressing %s.\nLoad this
  game again by pressing %s."` по `KEY_GetKey("save quick")` /
  `KEY_GetKey("load quick")` + `KeynumToString`; `banner.SetPicture(ART_BANNER)`;
  `hintMessage`: `QMF_INACTIVE`, `colorBase=uiColorHelp`,
  `SetCharSize(QM_SMALLFONT)`, `szName=hintText`, `SetCoord(360,480)`;
  `AddItem(background)`, `AddItem(banner)`, три `AddButton` с `QMF_NOTIFY` —
  Load (`GameUI_LoadGame`/`GameUI_LoadGameHelp`, PC_LOAD_GAME, 72,230),
  Save (`GameUI_SaveGame`/`GameUI_SaveGameHelp`, PC_SAVE_GAME, 72,280),
  Done (`Done`/`Go back to the Main menu`, PC_DONE, Hide, 72,330);
  `AddItem(hintMessage)`. Координаты кнопок — dedup-формула
  `CMenuFramework::AddButton`: `SetCoord(72, 230 + n*50)`.
- `format_hint_text`: семантика `snprintf` — обрезка до `MAX_HINT_TEXT-1=511`
  байт; разрез дополнительно доводится до границы `char` (в C байтовый,
  имена клавиш ASCII — расхождения нет).
- `CMenuAction::set_char_size` — dedup `CMenuBaseItem::SetCharSize`:
  `font=fs+1`; DEFAULT/BOLD→26, SMALL→20, BIG→40; неизвестный fs высоту
  не меняет (в C нет `default`).
- `_Init` однократно: `init()` под гейтом `was_init` (`CMenuItemsHolder::Init`).
- `UI_SaveLoad_Precache` = `PIC_Load(ART_BANNER)`.
- `UI_SaveLoad_Menu`: при `gamemode == GAME_MULTIPLAYER_ONLY` — return без
  показа; иначе `Show()`.
- `activate_button(n, host)`: dispatch по `onReleased`; вне диапазона — no-op.
- `add_button` при переполнении `MAX_FRAMEWORK_PICBUTTONS` возвращает `None`
  (в C — `Host_Error`+`NULL`).

## Stub / dedup (не реальный движок)
- `SaveLoadHost` — все внешние вызовы: `key_get_key`, `keynum_to_string`,
  `pic_load`, `ui_color_help` (глобалка `uiColorHelp`, значение — у хоста),
  `gamemode` (`gMenu.m_gameinfo.gamemode`), `ui_load_game_menu`,
  `ui_save_game_menu`.
- `L("...")` — строки переданы как есть (lookup по тем же ключам, в т.ч.
  `GameUI_*`); сама локализация — долг интегратора.
- `BannerBitmap`/`BackgroundBitmap`/`CMenuPicButton`/`MenuItem`/`MenuEntry` —
  минимальные dedup-структуры фреймворка; показ/скрытие окна — только флаг
  `shown` без window stack/анимаций.
- `ui_save_load_menu(menu, host)` принимает экземпляр явно (глобальный
  `ui_save_load()` — тот же `CMenuSaveLoad` через `Mutex` у вызывающего),
  как в соседних батчах меню.

## Тесты
`cargo test` локально (PASS 1, центральный прогон — за оркестратором):
**12 passed, 0 failed**. Покрыто: значения констант; ctor-дефолты (вкл.
`SetCharSize(QM_DEFAULTFONT)` в ctor базы); текст подсказки с F5/F9 из
хоста; содержимое/порядок `_Init` (баннер, флаги, цвет, шрифт 20px,
координаты 360,480, порядок items, имена/статусы/пики/действия/координаты
всех трёх кнопок); идемпотентность `init`; precache; гейт
`GAME_MULTIPLAYER_ONLY` (и показ для NORMAL/SINGLEPLAYER_ONLY);
dispatch кнопок + no-op по несуществующему индексу; лимит
`MAX_FRAMEWORK_PICBUTTONS`; обрезка `format_hint_text` под snprintf-буфер;
маппинг `set_char_size` incl. неизвестный fs; `MENU_SAVELOAD.cmd`/
precache/show через fn-указатели; доступность глобалки.

## NEEDS (для интегратора)
- Dedup: `BannerBitmap`, `BackgroundBitmap`, `CMenuAction`, `CMenuPicButton`,
  `MenuItem`, `MenuEntry`, константы `QMF_*`/`GAME_*`/`PC_*`/`QM_*`/
  `UI_*_CHAR_HEIGHT`/`MAX_FRAMEWORK_PICBUTTONS`/`MAX_HINT_TEXT` — свести с
  общими крейтами фреймворка/меню (помечены `dedup` в коде). Значения
  `QM_SMALLFONT=1` и `UI_BIG_CHAR_HEIGHT=40` зависят от веток `CLIENT_DLL`/
  `CS16CLIENT` в C — при сборке тех веток пересчитать.
- Реализовать `SaveLoadHost`: `KEY_GetKey`/`KeynumToString`, `PIC_Load`,
  живую глобалку `uiColorHelp`, `gMenu.m_gameinfo.gamemode`,
  `UI_LoadGame_Menu`/`UI_SaveGame_Menu`.
- Подключить `L(...)`-локализацию по переданным ключам строк.
- Зарегистрировать `MENU_SAVELOAD` в общем списке `CMenuEntry`.
