# W3-B188 — InputDevices.cpp (149 строк)

Оригинал: `xash3d/mainui/menus/InputDevices.cpp` — `CMenuInputDevices`,
меню устройств ввода. Крейт: `batches/W3-B188/`, пакет `w3_b188`,
edition 2021, ZERO deps, только `src/lib.rs` (+ этот SUMMARY).

## Сделано (done) — реальная логика оригинала

| API | Оригинал | Что портировано |
|---|---|---|
| `MenuInputDevices::new()` | cpp 43-47 | база `"CMenuInputDevices"`; pic-кнопки `done`/`evdev` (ctor: `QMF_DROPSHADOW`, 240×40), чекбоксы `mouse`/`touch`/`joystick` (ctor: `QMF_DROPSHADOW`, 32×32, `bChecked=false`, 5 картинок `cb_*` по умолчанию) |
| `get_config(cvars)` | cpp 56-62 | `LinkCvar` в порядке: `m_ignore`, `touch_enable`, `joy_enable` (чекбокс: `CVAR_VALUE`, force-update → `cvar_value = cvar_original_value = GetCvarFloat`, `bChecked = !!float`) |
| `vid_init(cvars)` | cpp 136-139 | только `GetConfig()` |
| `save_and_pop_menu(cvars, window)` | cpp 64-70 + BaseWindow.cpp:80-84 | `WriteCvar` строго mouse→touch→joystick (`CvarSetValue(name, m_flValue)`), затем `client_cmd(false, "trysaveconfig\n")`, затем `hide()` |
| `init(loc)` / `init_platform(loc, android)` | cpp 78-133 | все имена/статусы через `Localizer` (аналог `L()`): `done` (`Done` / `Save changed and go back to the Customize Menu`, `PC_DONE=19`, `on_released=SaveAndPopMenu`, `72,680`); `mouse` (`Ignore mouse`, статус, `QMF_NOTIFY`, `72,230`); `touch` (`Enable touch`, статус, `QMF_NOTIFY`, `72,280`); `joystick` (только ключ `GameUI_JoystickLabel`, `72,330` — без статуса/`QMF_NOTIFY`, как в оригинале); `evdev` (имя/статус/`QMF_NOTIFY`/`72,380`/`SetCommand(FALSE,"evdev_autodetect\n")` — всегда). Порядок `AddItem`: `background, done, mouse, touch, joystick` (+`evdev` только Android), с очисткой `QMF_HASMOUSEFOCUS\|QMF_HIDDENBYPARENT` (ItemsHolder.cpp:512) |
| `dispatch_mouse_on_changed(loc, msgbox)` | cpp 90-106 (`#ifndef __ANDROID__`) | handler взведён (`MouseChangedAction::ConfirmDisableMouse`) только не-Android; при `bChecked`: `msgbox.set_message(localize(DISABLE_MOUSE_MESSAGE))` (склейка cpp 96-97 без пробела после точки), `on_negative=UncheckMouse`, `show()` |
| `YesNoMessageBox::trigger_on_negative(menu)` | cpp 98-101 | `menu.mouse.b_checked = false` — и только это |
| `release_done(...)` / `release_evdev(...)` | cpp 84, 122 | диспетч [`ReleasedAction`]: `done` → `SaveAndPopMenu`; `evdev` → `client_cmd(false, "evdev_autodetect\n")` и ничего больше |
| `draw_animation()` | cpp 37 | безусловный `true` (база не вызывается) |
| `ui_input_devices_menu(menu, window)` | cpp 146-149 | `menu.show(window)`; статик `uiInputDevices` (cpp 49) заменён экземпляром вызывающего |
| `add_item`/`items`/`was_init` | ItemsHolder.cpp:508-515, 262-274 | порядок items + одноразовость `_Init` (гард `was_init`, повторный init — no-op без дублей) |

Платформа: `#ifdef __ANDROID__` → `IS_ANDROID = cfg!(target_os = "android")`
для `init`, плюс явный `init_platform(loc, android)` для тестовой ветки.
Закомментированные в оригинале `banner.SetPicture(ART_BANNER)` (cpp 80)
и `AddItem(banner)` (125) — не выполняются и здесь; константа
`ART_BANNER` сохранена.

Движок — локальные трейты (dedup): `Localizer` (+ `IdentityLocalizer` =
fallback `L()`), `CvarOps` (`GetCvarFloat`/`CvarSetValue`), `MenuWindowOps`
(`Show`/`Hide`/`ClientCmd`) + записывающий `RecordingWindowOps`.
Минимальные dedup-типы: `MenuBaseItem`, `PicButton`, `CheckBox`
(включая `link_cvar`/`write_cvar` семантику Editable), `YesNoMessageBox`,
`BackgroundBitmap`, `Point`/`Size`, `EDefaultBtns` (только `Done=19`),
`QMF_*`, `ReleasedAction`/`MouseChangedAction`/`MouseNegativeAction`
(enum вместо `CEventCallback` — замыкание с `&mut self` в Rust-владельце
не выражается, enum хранит ровно присваивания оригинала).

Тесты в `#[cfg(test)]` (9): ctor-дефолты виджетов; init не-Android
(имена/локализация, координаты, флаги, картинка, экшены, порядок items,
повторный init); init Android (evdev добавлен, handler мыши мёртв);
`vid_init`/`LinkCvar` (имена, `!!value`, порядок чтений); `SaveAndPopMenu`
(порядок записей + `trysaveconfig` + `hide` в общем журнале);
`release_done`/`release_evdev`; поток мыши (показ по checked, негатив);
ключ сообщения через локализатор; `UI_InputDevices_Menu`.

## Stub / dedup (не оригинал, а шов)

- `MenuWindowOps::show/hide` — `Framework::Show` целиком
  (RootChanged, Init→`_Init`, VidInit→`_VidInit`, Reload, стек,
  курсор) ушёл за трейт; `hide` — тоже (звук ANIM_OUT в BaseWindow).
- `YesNoMessageBox` — только состояние (`message`/`on_negative`/
  `show_count`); отрисовка, кнопки Yes/No, `HighlightChoice` — файл
  YesNoMessageBox.cpp, не этот.
- `PicButton::set_picture` хранит id; загрузка `hPic` из
  `uiStatic.buttonsPics[]` — движок.
- `add_item` не вызывает `item->Init()` (ItemsHolder.cpp:514, dedup).
- `BackgroundBitmap` — маркер порядка `AddItem(background)` без состояния.
- `CheckBox::link_cvar` читает cvar дважды (force-update +
  `UpdateEditable`) — как в C++ (Editable.cpp:38, CheckBox.cpp:203);
  `onCvarGet`/`onCvarWrite`/`bUpdateImmediately` не моделируются.

## NEEDS

- **Quirk оригинала (Repair: NO, не чинен):** негатив msgbox
  (cpp 99-101) ставит только `mouse.bChecked = false`, но НЕ обновляет
  `m_flValue` чекбокса, который выставил `SetCvarValue` при тоггле
  (CheckBox.cpp:83-84). Последующий `Done -> WriteCvar` запишет
  старое значение — «отмена отключения мыши» в оригинале не
  персистится. Порт повторяет 1-в-1 (тест это ассертит); нужно
  решение при интеграции, чинить ли.
- При интеграции заменить dedup общими: `CMenuBaseItem`/`CMenuPicButton`/
  `CMenuCheckBox`/`CEventCallback` (BaseItem/PicButton/CheckBox/EventSystem),
  `CMenuYesNoMessageBox`, `EDefaultBtns` целиком (BtnsBMPTable.h),
  `L()` (MenuStrings.cpp:488; учтите: он срезает ведущий `#` ключа),
  `EngFuncs` (`GetCvarFloat`/`CvarSetValue`/`ClientCmd`), `QMF_*`/`Point`/`Size`.
- Подключить настоящий `Framework::Show/Hide` за `MenuWindowOps`
  и загрузку картинки `PC_DONE`; завести единый статик-экземпляр
  меню (в C++ это `uiInputDevices`, cpp 49).
- Нелинкованный чекбокс: `write_cvar` пишет по имени `""`
  (как пустой `m_szCvarName` в C++) — в реальном флоу недостижимо
  (`_VidInit -> GetConfig` линкует все три до `Done`).
- Тесты (PASS 1): файлы только записаны, `cargo test` не запускался —
  проверка на стороне оркестратора.

## DEDUP wave2F

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml`; сам `xtypes` не правился).

- **Заменено (2)**: `Point { x, y: i32 }`, `Size { w, h: i32 }` — локальные определения удалены, `pub use xtypes::{Point, Size};` (публичные имена сохранены). Локальный `impl new` у обоих удалён: канонический `new` тождествен по сигнатуре. Доступы к полям `Point.x/y`, `Size.w/h` без изменений. `Rect` в файле нет.
- **Оставлено локально**: ничего сверх канона — методов на `Point`/`Size` кроме `new` не было; обёртки с собственными `set_coord`/`set_size` не тронуты.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup2f-W3-B188 cargo test`): `test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`). Baseline до миграции — тот же счётчик 9.
