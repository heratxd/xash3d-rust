# W3-B192 — NewGame.cpp (145 строк)

Оригинал: `xash3d/mainui/menus/NewGame.cpp` — меню `CMenuNewGame`:
выбор сложности новой игры (Easy/Medium/Hard) с Yes/No-подтверждением.
Крейт: `batches/W3-B192/`, пакет `w3_b192`, edition 2021, ZERO deps,
только `src/lib.rs` (+ этот SUMMARY).

## Сделано (done) — реальная логика оригинала

| API | Оригинал | Что портировано |
|---|---|---|
| `start_game_cb(skill, eng)` / `MenuNewGame::start_game_cb` | cpp 54-69 | условие `host_serverstate != 0.0 && maxplayers > 1.0` → `HostEndGame("end of the game")`; далее строго в порядке cvar `skill`, `deathmatch=0`, `teamplay=0`, `pausable=1`, `maxplayers=1`, `coop=0`; `PlayBackgroundTrack(None, None)`; `ClientCmd(false, "newgame\n")` |
| `MenuNewGame::new` | cpp 33 | база-framework с именем `"CMenuNewGame"`, пустые колбэки сложности и msgBox |
| `MenuNewGame::init` (`_Init`) | cpp 84-112 | `AddItem(background)`, `AddItem(banner)`, `banner.SetPicture(ART_BANNER)`; колбэки сложности 1.0/2.0/3.0 (`SKILL_EASY/NORMAL/HARD`); кнопки Easy/Medium/Hard (`GameUI_Easy`/`StringsList_200`/`PC_EASY=9` и т.д.) с `QMF_NOTIFY` и `onReleased = <skill>Callback`; у каждой `onReleasedClActive = ShowDialogCb` с extra = её колбэк; Cancel (`GameUI_Cancel`, статус `"Go back to the Main menu"`, `PC_CANCEL=14`, колбэк `Hide`); `msgBox.SetMessage(L("StringsList_240"))`, `HighlightChoice(HIGHLIGHT_NO)`, `Link(this)` |
| `MenuNewGame::show_dialog_cb(extra)` | cpp 71-77 | `msgBox.onPositive = extra.clone()`, `msgBox.Show()` (родитель `pSelf->Parent()` заменён самим `self`) |
| `ui_new_game_precache(eng)` | cpp 119-122 | `PIC_Load(ART_BANNER)` |
| `ui_new_game_menu(menu, eng, gameinfo)` | cpp 129-144 | multiplayer-only или `!CheckGameDll()` → `Skipped` (short-circuit `||` сохранён: при multiplayer-only `CheckGameDll` не зовётся); ветка `GFL_NOSKILLS` — за `GFL_NOSKILLS_ENABLED=false` (в дереве макрос не определён, ветка вырезана препроцессором) → при включённом гейте `StartGameCb(1.0)`; иначе `Show()` → `Shown` |
| `MENU_NEWGAME_ENTRY` | cpp 145 `ADD_MENU` | `cmd="menu_newgame"`, precache/show — те же функции (dedup `CMenuEntry`) |
| `with_ui_new_game` / `ui_new_game_menu_instance` | cpp 47 `static uiNewGame` | `thread_local!`-аналог глобального экземпляра |
| `YesNoMessageBox::highlight_choice` | YesNoMessageBox.cpp:187-198 (dedup) | пульс кнопок: `HIGHLIGHT_YES/NO` — только выбранная, `NO_HIGHLIGHT` — ни одна; нужно для faithful `_Init` |

Вспомогательно: `invoke_event_callback` (вызов по `CallbackKind`:
`StartGame`/`Hide`/`ShowDialog` с extra) и `MenuNewGame::press_positive`
(«Yes» в msgBox → `onPositive`) — в оригинале живут внутри
`CEventCallback`/`CMenuYesNoMessageBox`, здесь вынесены для связки
диалога со стартом игры.

Движок — локальный трейт `EngineFuncs` (dedup): `get_cvar_float`,
`cvar_set_value`, `host_end_game`, `play_background_track`,
`client_cmd`, `check_game_dll`, `pic_load`. Композиция вместо
наследования: `MenuNewGame` владеет минимальными `MenuFramework`
(имя, `banner`, background, список buttons/items, счётчики Show/Hide),
`PicButton`, `BannerBitmap`, `YesNoMessageBox` — все dedup.

Тесты в `#[cfg(test)]` (9): порядок/значения StartGameCb без
HostEndGame, условие HostEndGame (включая границу `maxplayers==1`
и дробное truthy serverstate), полная структура `_Init` (порядок
items, имена/статусы/картинки/флаги, колбэки и extra, Cancel,
msgBox), цепочка Hard → диалог → «Yes» → старт с skill=3, Cancel →
Hide, исходы `UI_NewGame_Menu` + short-circuit подсчёт вызовов
`CheckGameDll`, precache + запись `ADD_MENU`, пульс HighlightChoice,
глобальный экземпляр.

## Stub (реализовано как заглушка, не оригинал)

- `MenuFramework::show/hide`, `YesNoMessageBox::show` — счётчики
  вместо настоящего стека окон (`CMenuBaseWindow::Show/Hide`,
  анимации, `RootChanged` и т.п. from Framework.cpp — чужой батч).
- `EventCallback` — enum `CallbackKind` + `p_extra: Option<Box<…>>`
  вместо union `CEventCallback` (EventSystem.h) с указателями на
  функции и `VoidCb/IHCallback`-вариантами; `operator()` сведён к
  `invoke_event_callback`.
- `l(key)` — тождество: хранятся ключи локализации
  (`GameUI_Easy`, `StringsList_200`, …), настоящего `L()`/`MenuStrings`
  нет.
- `BannerBitmap::set_picture` только хранит путь (как и `SetPicture`
  в Bitmap.h); загрузка картинки — отдельно в precache через
  `pic_load`, в моках это просто лог.
- `GameInfo` — срез из двух полей (`gamemode`, `flags`) вместо
  полного `GAMEINFO`/`gMenu.m_gameinfo`.
- `GFL_NOSKILLS = 1<<1` — гипотеза dedup (в дереве определён только
  `GFL_NOMODELS=(1<<0)` в gameinfo.h:19); ветка всё равно мертва при
  `GFL_NOSKILLS_ENABLED=false`, как и `#ifdef` в оригинале.

## NEEDS

- При интеграции mainui заменить dedup-типы общими: `EDefaultBtns`
  (BtnsBMPTable.h), `QMF_NOTIFY`/`GameMode` (Primitive.h),
  `CEventCallback` (EventSystem.h), `CMenuFramework`/`CMenuPicButton`/
  `CMenuBannerBitmap`/`CMenuBackgroundBitmap` (Framework.h/PicButton.h/
  Bitmap.h/BaseWindow.h), `CMenuYesNoMessageBox` (YesNoMessageBox.h),
  `GAMEINFO` + `gMenu` (gameinfo.h/BaseMenu.h), `EngFuncs`, `L()`
  (Utils.h/MenuStrings).
- Подключить настоящий `L()` — сейчас в кнопки/сообщение попадают
  ключи, а не переведённые строки оригинала.
- Проверить значение бита `GFL_NOSKILLS` и собирать ли ветку вообще:
  в текущем дереве макрос не определён нигде, кроме этого `#ifdef`.
- Реальный `CMenuFramework::Show/Hide` и стек окон вместо счётчиков;
  `msgBox` должен линковаться в настоящее окно, а не по имени.
- Тесты (PASS 1): файлы только записаны, `cargo test` не запускался —
  проверка на стороне оркестратора.
