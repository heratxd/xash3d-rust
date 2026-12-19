# W3-B179 — mainui/menus/ConnectionProgress.cpp (392) + ConnectionProgress.h (24)

Источник: `xash3d/mainui/menus/ConnectionProgress.cpp/.h` — окно прогресса
подключения/загрузки к серверу.
Крейт: `batches/W3-B179/`, package `w3_b179`, edition 2021, **zero deps**,
`src/lib.rs`.

## API — сделано (REAL, дословно из C++)

- Enum-ы `EState` (None/Menu/Download/Connecting/Console = 0..4) и
  `ESource` (Console/ServerBrowser/CreateGame = 0..2) с `#[repr(i32)]`.
- `ConnectionProgress` (бывший `CMenuConnectionProgress : CMenuBaseWindow`,
  база — композиция `rect`/`visible`/`i_flags`): ctor (имя
  `"ConnectionProgress"`, `STATE_NONE`, `SOURCE_CONSOLE`, пустые строки),
  `show`/`hide`.
- Буферы `title_string[256]`/`download_string[512]`/`common_string[512]`
  как `String` с семантикой `snprintf(.., sizeof-1)` (макс. 254/510/510
  символов) и `Q_strncpy(..,512)` (макс. 511) — `truncate_snprintf`/`q_strncpy`.
- Обработчики: `handle_precache` (текст `GameUI_PrecachingResources`,
  `LinkCvar("scr_loading",0,100)`, → Connecting), `handle_stufftext`,
  `handle_download` (`strstr ".bsp"` → `needMapListUpdate`; строки
  `"Downloading %s \nfrom %s"` / `"%d of %d %s"` с `current+1`; формула
  прогресса `(float)cur/total + 0.01f/total * GetCvarFloat("scr_download")`;
  → Download), `set_common_text` (Q_strncpy), `set_server` (ветка
  CreateGame → `GameUI_StartingServer`, иначе
  `GameUI_EstablishingConnection <name>`; `SetValue(0)`).
- `key_down`: `K_ESCAPE` → диалог + `uiSoundOut` + true; `'~'` → обработчик
  кнопки консоли + `uiSoundLaunch` + true; `'A'` → `handle_disconnect` и
  **падение сквозь** в `items_holder_key_down` (возврат — его); иначе база.
- `handle_disconnect`: все ветки, включая квирки — `STATE_CONSOLE` только
  сбрасывает состояние; навигация `CloseMenu/SetActiveMenu(true)/MainMenu/
  ServerBrowserMenu[/CreateGameMenu]` только при видимости, текущем окне,
  `source != Console` и `state != Menu`; при `STATE_DOWNLOAD` после
  навигации `Show()` + ранний return (источник/текст не сбрасываются,
  хвостовой `VidInit` не выполняется); хвост — `GameUI_Disconnected`,
  `STATE_NONE`, `VidInit()`.
- `disconnect`: при Download сначала `ClientCmd(true,"http_clear\n")`,
  состояние Connecting, `handle_disconnect`; всегда в конце
  `ClientCmd(false,"cmd disconnect;endgame disconnect\n")`.
- Обработчики кнопок: console (`KEY_SetDest(KEY_CONSOLE)`, → Console/Console,
  `CloseMenu`, `SetActiveMenu(false)`), disconnectButton и положительный
  ответ диалога (→ `disconnect`), skip (`ClientCmd(true,"http_skip\n")`).
- `init` (`_Init`): `|=QMF_DIALOG`, фон `bForceColor`+`0xFF383838`, картинки
  PC_CONSOLE=55/PC_DISCONNECT=54, имена через локализацию, диалог
  `"Really disconnect?"` + `Link(this)`, title `QMF_INACTIVE|QMF_DROPSHADOW`
  + `QM_CENTER`, skip-команда, `downloadProgress.LinkCvar("scr_download",0,100)`,
  порядок `AddItem` (9 пунктов, `items: Vec<ItemKind>`).
- `vid_init` (`_VidInit`): высота 256 при Download, иначе 192; `DLG_X+192`
  (`dlg_x`, целочисленное деление) + `xOffset/yOffset`; курсор — кнопки
  (188/338, ширина 120), `developer != 0` прячет кнопку консоли, общий
  прогресс/текст, в Download — прогресс загрузки, skip и текст загрузки
  (rect-ы и Show/Hide дословно); `calc_position`/`calc_sizes` в конце.
- `draw`: сброс в `STATE_NONE`+`Hide` при `(state != Menu && CL_IsActive)`
  или `(None && текущий)`; иначе `FillRect` на весь экран
  (`0xFF000000` при None, иначе `0x40000000`) + отрисовка базы.
  `draw_animation` → true.
- `ui_connection_progress_f(w, args, eng)` — консольная команда
  `menu_connectionprogress` (единственный экспорт `.h`): все ветки
  `disconnect/dl/dlend/stufftext/precache/menu/localserver/changelevel/
  serverinfo` в C++-порядке, страж `STATE_CONSOLE` после `disconnect`,
  ранние return у `disconnect`/`dlend`, хвостовой `VidInit` для остальных
  и неизвестных. Хелперы `c_atoi`/`c_atof` с C-семантикой префикса.
- Константы: `K_ESCAPE=27`, флаги `QMF_INACTIVE/DROPSHADOW/DIALOG/HIDDEN`,
  `QM_DEFAULTFONT=0/SMALLFONT=1`, `UI_BUTTONS_WIDTH/HEIGHT=240/40`,
  `UI_PROMPT_BG_COLOR`, звуки (не-CS16CLIENT ветка `BaseMenu.cpp`),
  `COMMAND_NAME`, размеры буферов.

## Движок за трейтом (dedup)

- `ConnectionEngine` — все вызовы движка/фреймворка этого файла:
  `L()->localize`, `GetCvarFloat`, `CvarRegister("0")`, `ClientCmd`,
  `PlayLocalSound`, `KEY_SetDest(KEY_CONSOLE)`, `UI_IsVisible`, «текущий в
  стеке», навигация меню, `CL_IsActive`, `UI_FillRect`, `gpGlobals`
  (scrWidth/Height), `uiStatic` (width/xOffset/yOffset/needMapListUpdate),
  `CalcPosition/CalcSizes`, делегирование `ItemsHolder::KeyDown`.
- Dedup-контролы в файле: `ProgressBar` (логика из W3-B160; связь с cvar по
  имени, читается через трейт), `PicButton` (картинка/имя/команда skip),
  `ActionItem` (флаги/выравнивание/шрифт/rect; текст — алиас на строки окна,
  как указатель `szName` в C++), `Background`, `YesNoDialog`,
  `Rect`/`DefaultBtns`/`ItemKind`, `bound`, `dlg_x`.

## Stub / отклонения

- Глобальный `static uiConnectionProgress` (cpp:116) не портирован:
  интегратор владеет инстансом и передаёт в `ui_connection_progress_f`;
  `ADD_COMMAND` заменён на `COMMAND_NAME` + свободную функцию.
- Базовый `CMenuBaseWindow`/`CMenuItemsHolder`: наследование заменено
  композицией; `CalcPosition/CalcSizes/VidInit`-обёртка и отрисовка базы —
  хуки трейта; `KeyDown` базы — `items_holder_key_down`.
- Поля, приватные в C++ (кнопки, строки, прогрессы), в Rust публичны —
  standalone-доступ для интегратора/тестов.
- `snprintf` режет по байтам; Rust-вариант режет по границе символа
  (расхождение только на многобайтных символах у самой границы).
- Звуки/`QM_DEFAULTFONT` — не-CS16CLIENT ветки `BaseMenu.cpp`/`FontRenderer.h`.
- Скрытие самого диалога после положительного ответа — за фреймворком
  `YesNoMessageBox` (dedup), здесь `dialog_positive` только зовёт `disconnect`.

## NEEDS

- Подключить реальные `CMenuBaseWindow`/`ItemsHolder`, `PicButton`,
  `YesNoMessageBox`, `BackgroundBitmap`, локализацию `L` и `uiStatic`/
  `gpGlobals` — заменить dedup-типы каноном (см. W3-B160 и др. порты mainui).
- Зарегистрировать команду `menu_connectionprogress` на инстансе окна и
  пробросить `CmdArgv/CmdArgc` движка в `ui_connection_progress_f`.
- Решить CS16CLIENT-вариант звуков/шрифта под целевую сборку.

## Тесты

`#[cfg(test)]` в `src/lib.rs` (21 тест): ctor и значения enum, усечение
254/510/511, precache/stufftext (кламп, сброс cvar), download (флаг .bsp,
строки, формула 0.375, деление на 0), set_server (обе ветки), клавиши
(Esc/`~`/`A`-падение сквозь), все ветки handle_disconnect (None/Console/
навигация/Download-early-return/пропуск навигации), disconnect
(http_clear только в Download), init (поля + порядок AddItem + skip),
vid_init-раскладки 192 и 256 (rect-ы дословно, developer прячет кнопку),
`dlg_x`, draw-ветки и цвета заливки, диспетчер команды (disconnect/dl/
dlend/stufftext/precache/menu/localserver/changelevel/serverinfo/unknown,
страж Console), `c_atoi`/`c_atof`, константы.
Центральный `cargo test` — за оркестратором (PASS 1: только файлы).

## FIX PASS (W3-B179, E0308)

- Лог `BATCH_TEST_REPORT2.md` ## W3-B179: `error[E0308]` в `src/lib.rs:320-321`
  — дискриминанты `DefaultBtns::Disconnect/Console` (`PC_DISCONNECT`/`PC_CONSOLE`,
  `i32`) не совпадали с дефолтным `repr(isize)` enum-а.
- Фикс (минимальный, C-семантика сохранена — C++ `EDefaultBtns` это `int`):
  добавлен `#[repr(i32)]` на `DefaultBtns`, как уже было у `EState`/`ESource`;
  значения 54/55 и `id() -> i32` без изменений.
- Попутно убран warning `unused import HashMap`: импорт перенесён из корня
  модуля в `#[cfg(test)] mod tests` (в не-тестовой сборке не используется).
- Проверка: `cargo test` в `batches/W3-B179` — **21 passed; 0 failed**,
  0 ignored, doc-tests 0 passed; warning-ов нет.
