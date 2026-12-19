# W3-B191 — Multiplayer.cpp → Rust

Источник: `xash3d/mainui/menus/Multiplayer.cpp` (118 строк).
Крейт: `batches/W3-B191/`, package `w3_b191`, edition 2021, zero deps, один `src/lib.rs`.

## API done (REAL)

- `ART_BANNER = "gfx/shell/head_multi"`, `YES_NO_MESSAGE` (дословно, с опечаткой `recomended` и `^5`), `MENU_MULTIPLAYER_NAME = "menu_multiplayer"`, `QMF_NOTIFY = BIT(9)`.
- `CMenuMultiplayer::new()` — имя окна `"CMenuMultiplayer"`, пустой список items, msgBox скрыт.
- `CMenuMultiplayer::init()` (`_Init`): Background, Banner(ART_BANNER), 5 кнопок в исходном порядке — Internet (`PC_INET_GAME`→InternetGames), LAN (`PC_LAN_GAME`→LanGame), Customize (`PC_CUSTOMIZE`→PlayerSetup), Controls (`PC_CONTROLS`→Controls), Done (`PC_DONE`→Hide); у всех label/status/pic/action/flags=`QMF_NOTIFY` дословно из C++. Закомментированная кнопка Spectate не добавляется (как в оригинале). Затем msgBox: message, `GameUI_OK`/`PC_OK`, `GameUI_Cancel`/`PC_CANCEL`, `HIGHLIGHT_YES`, `link()`.
- `ask_predict_enable()` = `msgBox.Show()`; `show()`/`hide()`/`is_shown()` — минимум базы `CMenuFramework`.
- `on_msg_box_positive(engine)`: hide (bAutoHide) → `CvarSetValue("cl_predict", 1.0)` → `CvarSetValue("menu_mp_firsttime", 0.0)` → `show_player_introduce_dialog()` — порядок как в `SET_EVENT_MULTI(onPositive)`.
- `on_msg_box_negative(engine)`: hide → `menu_mp_firsttime=0` → introduce; `cl_predict` не трогается.
- `ui_multiplayer_precache(engine)` = `PIC_Load(ART_BANNER)`.
- `ui_multiplayer_menu(menu, engine) -> MenuEntryOutcome` (`BlockedSingleplayerOnly`/`ShownPredictPrompt`/`ShownPlayerIntroduce`/`ShownPlain`): ранний выход при `GAME_SINGLEPLAYER_ONLY`; иначе `Show()`; ветка 1: `menu_mp_firsttime != 0 && cl_predict == 0` → `AskPredictEnable`; ветка 2 (else-if, имя/cvar-string не читаются при ветке 1): `!CheckIsNameValid(GetCvarString("name"))` → introduce.
- `YesNoMessageBoxState` (dedup): `set_message`/`set_positive_button`/`set_negative_button`/`highlight_choice`/`show`/`hide`/`link`, поля message/labels/pics/highlight/visible/linked; Default = OK/Cancel, NO_HIGHLIGHT.
- Тесты (13): ctor/init структура кнопок, конфиг msgBox, precache, blocked singleplayer, обе ветки menu + короткое замыкание else-if, plain, positive (порядок set/introduce), negative (без cl_predict), hide, NullEngine, дискриминанты enum/флагов.

## API stub (dedup, интегратор заменяет каноническим)

- `MultiplayerEngine` (trait, `dedup`): `game_mode`, `get_cvar_float`, `get_cvar_string`, `cvar_set_value`, `pic_load`, `check_is_name_valid`, `show_player_introduce_dialog`. `NullEngine` — stub-приёмник (normal, float 0, имя валидно).
- `GameMode::{GAME_NORMAL=0, GAME_SINGLEPLAYER_ONLY=1, GAME_MULTIPLAYER_ONLY=2}`, `EDefaultBtns` (только используемые картинки, дискриминанты из `BtnsBMPTable.h`, вкл. `PC_SPECTATE_GAMES=70` для закомментированной строки), `HighlightChoice::{NO_HIGHLIGHT=0, HIGHLIGHT_YES=1, HIGHLIGHT_NO=2}`, `QMF_NOTIFY`/`QMF_GRAYED`, `MenuButtonAction` (теги колбэков `UI_*_Menu`/`Hide`), `MenuItem::{Background, Banner, Button}`, `ButtonSpec`.

## NEEDS

- Статический экземпляр `uiMultiPlayer` и регистрация `ADD_MENU(menu_multiplayer, Precache, Menu)` — у интегратора (в Rust нет глобального мутабельного синглтона из коробки; `MENU_MULTIPLAYER_NAME` + свободные функции для этого готовы).
- Фреймворк `CMenuFramework` (список items, `AddButton`/`AddItem`, Show/Hide, background/banner виджеты, диспатч кнопок по `MenuButtonAction` в `UI_InternetGames_Menu`/`UI_LanGame_Menu`/`UI_PlayerSetup_Menu`/`UI_Controls_Menu`/`Hide`) — dedup, интегратор.
- Реальный `CMenuYesNoMessageBox` (draw/key/_Init, `bAutoHide`: hide перед `onPositive`/`onNegative`, Escape→Hide+onNegative) — батч YesNoMessageBox; здесь только состояние + тела колбэков этого файла.
- `UI_PlayerIntroduceDialog_Show(&uiMultiPlayer)` — trait-вызов без caller-аргумента; интегратор подставляет свой `uiMultiPlayer` (PlayerIntroduceDialog.h).
- `UI::Names::CheckIsNameValid` (Utils.cpp) и `EngFuncs` (`GetCvar*`/`CvarSetValue`/`PIC_Load`), `gMenu.m_gameinfo.gamemode` — за трейтом `MultiplayerEngine`.
- `L(...)` — строки здесь ключи как есть (`"Internet game"`, `"GameUI_OK"`…); локализацию резолвит интегратор.
- `_Init` вызывается однократно фреймворком: повторный `init()` задвоит items (как `AddItem` в C++ без очистки) — поведение сохранено намеренно.
