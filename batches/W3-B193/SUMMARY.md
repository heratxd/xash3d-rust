# W3-B193 — порт `xash3d/mainui/menus/PlayerIntroduceDialog.cpp` (108) + `.h` (23)

Standalone-крейт `w3_b193`, edition 2021, ноль зависимостей. Только `batches/W3-B193/` (PASS 1: `cargo test` не запускался — центральный прогон у оркестратора).

## API done (реально, логика один в один)

- `PlayerIntroduceDialog` (= `CMenuPlayerIntroduceDialog`, алиас сохранён): ctor `new()` — база `YesNoMessageBox(false)` + вложенный `msg_box(true)` (alert).
- `init(host)` / `_Init` — verbatim порядок `cpp:75-102`: `onPositive=VoidCb(WriteOrDiscard)`, `onNegative`=hide-self+hide-caller, `SetMessage(L("GameUI_PlayerName"))`, `name.bAllowColorstrings=true`, `SetRect(188,140,270,32)`, `LinkCvar("name")` (буфер грузится из cvar), `iMaxLength=MAX_SCOREBOARDNAME(32)`, `msgBox.SetMessage(L("Please, choose another player name"))` + `msgBox.Link(this)`, `bAutoHide=false`, `Link(this)`, базовый `_Init()`, `AddItem(name)` последним. Алиасы: `WriteOrDiscard`, `KeyDown`.
- `write_or_discard(host)` — невалидно (`check_is_name_valid`) → `msgBox.Show()`; валидно → `name.WriteCvar()` + `SaveAndPopMenu()` (`trysaveconfig\n` + Hide).
- `key_down(key, host)` — Escape глотается (`true`, без базы); Enter при `ItemAtCursor()==&name` → `WriteOrDiscard()` и fallthrough в базовый `KeyDown`; прочие клавиши — сразу в базу.
- `base_key_down(key)` (dedup-база): Escape → Hide + `on_negative` (через диалог недостижимо — quirk сохранён), иначе — результат `ItemsHolder::KeyDown`.
- `on_positive(host)` (= `WriteOrDiscard`), `on_negative()` (hide self, hide `p_caller`).
- `ui_player_introduce_dialog_show(dialog, p_caller)` / `UI_PlayerIntroduceDialog_Show` — `pCaller=…; Show()` (static-глобал заменён явным получателем).
- Реально перенесённые хелперы (dedup): `check_is_name_valid` (список/семантика `Utils.cpp:558` verbatim), `is_escape`/`is_enter` (`Utils.h:206`), константы ключей `K_ENTER=13/K_ESCAPE=27/K_KP_ENTER=169/K_A_BUTTON=207/K_B_BUTTON=208`, `MAX_SCOREBOARDNAME=32`.
- Тесты: 18 шт. в `src/lib.rs` (не гонялись по заданию).

## Stub / dedup (локально, помечены в коде)

- `YesNoMessageBox` (dedup `YesNoMessageBox.h/.cpp`): `alert`, `b_auto_hide=true` из ctor, `SetMessage`, `Link` (`ParentRef`), `Show/Hide` счётчики, базовый `init()` (Ok/Cancel + порядок AddItem: background/dlgMessage1/yes/[no]); колбэки представлены флагами `on_positive_assigned/on_negative_assigned`, поведение — методами диалога.
- `MenuField` (dedup `CMenuField`/`CMenuEditable`): буфер, rect, `LinkCvar`/`GetBuffer`/`WriteCvar`, `b_allow_colorstrings`, `i_max_length`.
- `MenuWindow`/`StubWindow`/`CallerRef` (dedup `CMenuBaseWindow* pCaller`): Hide/Show/is_visible + счётчики.
- `IntroduceHost`/`RecordingHost` (dedup): `L()`-локализация (default — тождество), `GetCvarString`, `CvarSetString`, `ClientCmd` — записывающий стаб с картами/журналами.
- Курсор держателя — `cursor_item: Option<ItemKind>` (навигация `CMenuItemsHolder` вне этого порта); результат держателя — `holder_key_down_result`.

## NEEDS (интегратору)

- Свести dedup-типы с каноничными: настоящий `CMenuYesNoMessageBox` (кнопки/колбэки/`KeyDown`, свой батч), `CMenuField`/`CMenuEditable` (рендер, `_Event`, `SetBuffer` с `Q_strncpy`-семантикой), `CMenuBaseWindow`+стек окон (`Show/Hide/SaveAndPopMenu`/`Link`/`ItemAtCursor`, `ItemsHolder` AddItem/курсор), `UI::Names::CheckIsNameValid` (Utils), `UI::Key::*`+`keydefs.h`, `MAX_SCOREBOARDNAME`, `L()`/кастомные строки, `EngFuncs` cvar/cmd.
- Static-синглтон `uiIntroduceDialog`: интегратор владеет экземпляром (или `OnceLock<Mutex<…>>`); `pCaller` — `Rc<dyn MenuWindow>` заменить на живой указатель окна.
- Обработчик кнопок Yes/No базы (`if (bAutoHide) Hide(); onPositive/onNegative(this)` из `YesNoMessageBox.cpp`) — в батче YesNoMessageBox; здесь `on_positive/on_negative` — только тела колбэков. Внешнее окно: `bAutoHide=false` после `_Init` (авто-Hide при нажатии не происходит).
- Отклонение вынужденное: onNegative при `pCaller=None` в C++ — null-deref (UB); в Rust скрытие вызывающего пропускается.
- `msgBox._Init()`/показ через стек окон — работа фреймворка; здесь вложенный бокс только `SetMessage+Link+Show` (флаг/счётчик).

## FIX PASS W3-B193 — E0277 `dyn MenuWindow` не `Debug`

- Причина: `#[derive(Debug)]` на `PlayerIntroduceDialog` падал на поле `p_caller: Option<CallerRef>`, где `CallerRef = Rc<RefCell<dyn MenuWindow>>`.
- Фикс: убран derive, добавлен ручной `impl Debug for PlayerIntroduceDialog` — печатает все поля, для `p_caller` только `is_some()`; `dyn MenuWindow` не трогается, поведение не меняется.
- Проверка: `cargo test` — GREEN, 18 passed / 0 failed / 0 ignored (doc-tests: 0).
