# W3-B167 — YesNoMessageBox.cpp (263) + YesNoMessageBox.h (65)

Порт `CMenuYesNoMessageBox` в Rust: standalone-крейт `w3_b167`, edition 2021,
ноль зависимостей, `src/lib.rs`.
PASS 1: файлы только записаны, `cargo test` не запускался — центральный прогон у оркестратора.

## API сделано (done)

- `MenuYesNoMessageBox` (алиас `CMenuYesNoMessageBox`; `BaseClass = MenuBaseWindow`) —
  `class CMenuYesNoMessageBox : public CMenuBaseWindow` (h:25-63, cpp:25-263).
  Наследования нет: подобъект базы `base: MenuBaseWindow` + свои `dlg_message/yes/no`.
  - `new(alert)` / `new_non_alert()` / `Default` — ctor (cpp:25-67) дословно:
    база `"YesNoMessageBox"` -> в конце `szName = "CMenuYesNoMessageBox"`;
    `bAutoHide = true` (pub `auto_hide`), `iFlags |= QMF_DIALOG`;
    `dlgMessage1` = INACTIVE|DROPSHADOW + `QM_TOP`;
    yes x=298 (alert) / 188, no x=338, обе y=204, 120x40 (`UI_BUTTONS_WIDTH/2 x HEIGHT`);
    `bEnableTransitions = false` у обеих; `m_bSetYes/m_bSetNo = false`.
  - `init(backend)` — гард `CMenuItemsHolder::Init/WasInit` (ItemsHolder.cpp:262-274):
    `_Init` (cpp:74-97) выполняется один раз: дефолты `Ok/PC_OK`, `Cancel/PC_CANCEL`
    если не заданы; пустые callback'и -> `NoopCb`; `background.bForceColor` +
    `colorBase = uiPromptBgColor` (через backend); `AddItem` по порядку
    background/dlgMessage1/yes и (+no только если не alert).
    `init_items(backend)` — публичный доступ к телу `_Init` без гарда.
  - `vid_init(backend)` — `_VidInit` (cpp:104-115) дословно, без гарда:
    `SetRect(DLG_X + 192, 256, 640, 256)`, `pos += (uiStatic.xOffset, yOffset)`,
    `CalcPosition/CalcSizes`, `dlgMessage1.SetRect(0, 24, 640, 232)`,
    `SetCharSize(QM_DEFAULTFONT)` (=26). `DLG_X = (width - 640)/2 - 192`.
  - `draw(backend)` — `UI_FillRect(0,0,scrW,scrH,0x40000000)`, затем базовый Draw (cpp:122-126).
  - `key_down(backend, key)` — Escape: `Hide()` -> `onNegative(this)` -> `true`
    (база не зовётся); иначе `BaseClass::KeyDown(key)` как есть (cpp:133-144).
  - `set_message(msg)` — `dlgMessage1.szName = msg` (cpp:151-154).
  - `set_positive_button(msg, pic, extrawidth)` / `set_negative_button(...)` (cpp:161-180):
    x = (alert?298:188) - extra/2 / 338 + extra/2, ширина 120+extra, y=204, h=40;
    деление i32 trunc-toward-zero, как в C++ (проверено на extra=-21).
  - `highlight_choice(EHighlight)` — таблица cpp:187-198 (NO_HIGHLIGHT гасит обе,
    иначе пульсирует выбранная; у alert `no.bPulse` тоже ставится — как в C++):
    `EHighlight::{NoHighlight=0, HighlightYes, HighlightNo}` (h:38-43).
  - `release_yes()` / `release_no()` — тела `yes/no.onReleased` (cpp:43-61):
    `if bAutoHide Hide()` ДО вызова `onPositive/onNegative` соответственно.
  - `make_open_event()` -> `EventCallback::OpenCb` (cpp:200-203);
    `open_cb(target)` + свободный `toggle_inactive_internal_cb(target)` =
    `ToggleInactiveInternalCb` -> `ToggleVisibility` (cpp:211-224).
  - `show()/hide()/is_visible()/toggle_visibility()/set_visibility()` — делегирование
    в стаб базы (флаг `QMF_HIDDEN`, BaseItem.h:78-103; см. stub ниже).
  - Геттеры: `base/base_mut`, `name`, `flags`, `is_alert`, `is_set_yes/no`,
    `was_init`, `dlg_message(_mut)`, `message`, `yes(_mut)`, `no(_mut)`;
    pub-поля `on_positive/on_negative/auto_hide` — как public в C++ (h:49-54).
- `ui_show_message_box(backend, state)` (cpp:226-263) + `ShowMessageBoxState` —
  статики `msg[1024]/msgBox(true)/msgBoxInputDev(false)/init` явной структурой:
  обрезка `CmdArgv(1)` до 1023 байт (`Q_strncpy`); если `!UI_IsVisible()` ->
  `UI_Main_Menu()` + `UI_SetActiveMenu(TRUE)`; ветка `strstr` по
  `"m_ignore"|"touch_enable"|"joy_enable"`: одноразово Ok(+100)/Config(-20),
  `onNegative = Void(UI_InputDevices_Menu)`, `yes.SetCoord(200,204)`, потом
  `SetMessage`/`Show` и повторный `SetCoord(200,204)`; иначе alert `SetMessage`/`Show`.
  Цепочка `Show -> Init/VidInit` (BaseWindow.cpp:33-34) развёрнута явно перед `show()`.
  Константа команды: `SHOW_MESSAGE_BOX_COMMAND = "menu_showmessagebox"` (cpp:263).
- `YesNoBackend` — локальный трейт движка/глобалов: `fill_rect`, `screen_size`,
  `base_draw`, `base_key_down`, `prompt_bg_color`, `ui_width/ui_x_offset/ui_y_offset`,
  `cmd_argv`, `ui_is_visible`, `ui_main_menu`, `ui_set_active_menu` (все с дефолт-заглушками).
  `NoopYesNoBackend` — голый пользователь дефолтов.
- `EventCallback` (dedup, EventSystem.h:85-126) — `Empty/Noop/Extra(fn)/Void(fn)/OpenCb`:
  `is_set()` = C++ `operator bool` (Noop — задан, Empty — нет), `call_on(target)` =
  `operator()` (CB_OLD_EXTRA/CB_OLD_VOID; IH-варианты здесь не нужны).
- Dedup-константы/типы: `UI_BUTTONS_WIDTH=240/HEIGHT=40` (BaseMenu.h:43-44),
  `QMF_INACTIVE/DROPSHADOW/DIALOG/HIDDEN`, `QM_TOP`, шрифты `QM_*`/высоты 20/26/40,
  `DEFAULT_PROMPT_BG_COLOR=0xFF383838`, `DIM_FILL_COLOR=0x4000_0000`, `TRUE=1`,
  `K_ESCAPE/K_B_BUTTON` + `is_escape`, полный `EDefaultBtns` (BtnsBMPTable.h:19-93,
  Ok=22, Cancel=14, Config=3, ButtonCount=71), `Point/Size/Rect`.

Тесты (21): ctor alert/default (прямоугольники, флаги, транзишены, сообщение),
init (дефолты/порядок item'ов/Noop/фон, alert без No, сохранение предзаданных
кнопок+callback'ов, гард от дублей), vid_init (DLG_X при width 1024/640 + offsets),
extrawidth-математика (вкл. -21 trunc), таблица HighlightChoice, Escape/B-button
(порядок Hide->callback доказан повторным show в callback'е; база не зовётся),
прочие ключи -> база как есть, release yes/no с autoHide true/false и после init (Noop),
Void-callback, OpenCb/toggle туда-сюда, Draw (порядок fill->base),
SetMessage, UI_ShowMessageBox: alert-ветка + повторный вызов при видимом меню,
input-devices-ветка для всех трёх триггеров (Config -20 -> x=328 w=100, SetCoord 200),
второй вызов input-ветки (setup не перезаписан, SetCoord повторён),
обрезка CmdArgv до 1023 байт, дискриминанты enum'ов, is_escape + Noop-backend.

## Stub (не настоящее поведение, только шов)

- `MenuBaseWindow` (dedup-стаб `CMenuBaseWindow`): `name/flags/pos/size`,
  `background` (только `force_color/color_base`), список item'ов по порядку `AddItem`,
  членство в стеке окон `on_stack` (видимость — `CWindowStack::IsVisible`, см. FIX PASS),
  `calc_position/calc_sizes` — тождество (scaled = pos/size).
- `MenuAction` (dedup `CMenuAction`): только name/flags/alignment/rect/char_size;
  `set_char_size` повторяет BaseItem.cpp:100-121 (без CS16CLIENT ветки BIG=40).
- `MenuPicButton` (dedup `CMenuPicButton`): только name/rect/picture(id)/pulse/enable_transitions;
  ctor-части PicButton.cpp:31-55 (size 240x40, transitions=true, pulse=false).
- `ui_input_devices_menu()` — dedup no-op для `Void`-присвоения cpp:248.
- `YesNoBackend` дефолты: `base_key_down=false`, `screen_size=(0,0)`, `ui_width=640`,
  offsets 0, `cmd_argv=""`, `ui_is_visible=false`, остальные вызовы — no-op.
  `NoopYesNoBackend` целиком на дефолтах (кроме `prompt_bg_color` = реальный дефолт 0xFF383838).

## NEEDS

- `MenuBaseWindow` — dedup-стаб: заменить полным портом `CMenuBaseWindow`
  (BaseWindow.h/.cpp): реальный `Show` = Init + VidInit + Reload + постановка в
  `m_pStack` + транзишен ANIM_IN (+ звук при Hide со стека menu), `IsVisible` =
  принадлежность стеку; здесь `on_stack` + бит `QMF_HIDDEN` (без настоящего стека,
  транзишенов и Init/VidInit из базового Show). После замены убрать явную
  цепочку init+vid_init в `ui_show_message_box` (её сделает базовый Show).
  `CalcPosition/CalcSizes` стаба — без масштабирования/родителя/screen-wrap
  (BaseItem.cpp:154+): подключить канонический расчёт.
- `MenuAction`/`MenuPicButton`/`MenuBackgroundBitmap` — dedup-стабы: свести с
  каноническими портами Action/PicButton/BackgroundBitmap (Draw, анимации,
  загрузки картинок, фокусы здесь не моделируются; `picture` хранит только id enum'а).
- `EDefaultBtns` — полная локальная копия таблицы BtnsBMPTable.h: dedup с общим модулем.
- `EventCallback` — упрощение union'а CEventCallback: нет `pExtra` (extra = сам бокс)
  и нет IH-вариантов; `OpenCb` без хранимого указателя: `call_on` обязан получить тот же
  бокс, что создал `make_open_event()` (в C++ extra — `this` независимо от эмиттера).
  Вызов `Empty` в C++ — вызов по NULL (UB); здесь no-op, полагаемся на `_Init` -> Noop.
  При интеграции с реальным EventSystem заменить тип целиком, сохранив `is_set` семантику.
- `ui_input_devices_menu` — подключить реальный порт InputDevices.cpp:146
  (меню устройств ввода), сейчас no-op: клик Config в standalone ничего не делает
  (кроме autoHide, если он включён).
- `YesNoBackend` — при интеграции подключить настоящий движок: `UI_FillRect`,
  `gpGlobals` размеры, дефолты `prompt_bg_color/ui_width/offsets/cmd_argv/ui_is_visible`
  трейта — заглушки для тестов; реальный `uiPromptBgColor` может перезаписывать RES.
- `ShowMessageBoxState` вместо C++-статиков: интегратор держит один экземпляр и
  регистрирует `menu_showmessagebox`; `Q_strncpy` здесь режет по границам char
  (C режет по байтам — для не-ASCII на границе возможно расхождение на полсимвола).
- Имена строк: в C++ `const char*` без владения (NULL представим); здесь owned `String`.
- `src/lib.rs` — один файл; `cargo test` (PASS 1) не запускался.

## СЧЁТ

- Источник: YesNoMessageBox.h 65 строк + YesNoMessageBox.cpp 263 строки
  (класс + 11 методов + 2 статики-команды/свободные функции = 14 сущностей).
- Порт: 1 основной класс + стаб базы + 3 dedup-стаба item'ов + трейт backend +
  1 enum callback'ов + state команды + ~20 dedup-констант; публичных имён ~80; тестов 21.

## FIX PASS (2026-12-12)

Центральный прогон: 19 passed / 2 failed → стало 21 passed / 0 failed (`cargo test` GREEN,
doc-tests 0). Только `batches/W3-B167/` (+ лог `## W3-B167` в `BATCH_TEST_REPORT2.md`).

Суд по C++ (`xash3d/mainui/controls/BaseWindow.cpp:31-78`, `WindowSystem.cpp:61-74,229-263`,
`BaseItem.h:78-103`): виноват стаб базы, тесты про невидимость свежего бокса были правы.
`CMenuBaseWindow::IsVisible` = `CWindowStack::IsVisible(this)` — окно вне стека невидимо
даже без `QMF_HIDDEN`; `Show` = `m_pStack->Add`, `Hide` = `Remove`. В стабе видимость
считалась только по биту `QMF_HIDDEN`, который ctor не ставит, поэтому оба бокса
`ShowMessageBoxState` были «видимы» с рождения и падали
`show_message_box_alert_branch` (`!input_dev_box().is_visible()`) и
`show_message_box_input_devices_branch` (`!alert_box().is_visible()`).

Фикс (прод): `MenuBaseWindow` получил поле `on_stack` (ctor = false, `iFlags` не тронуты —
в C++ после ctor там только `QMF_DIALOG`); `show()` = `on_stack=true` + снять `QMF_HIDDEN`,
`hide()` = `on_stack=false` + поставить `QMF_HIDDEN`, `is_visible()` = `on_stack && !QMF_HIDDEN`
(исключение «Current виден даже с HIDDEN» из WindowSystem.cpp:63 в стабе без стека не
моделируется). Фикс (тесты): `make_open_event_toggles_visibility_both_ways` перевёрнут под
C++ (свежий бокс невидим, первый toggle показывает); в `ctor_alert_true` добавлен ассерт
начальной невидимости; в `show_message_box_alert_branch` исправлено ожидание числа item'ов
alert-бокса 4 → 3 (`_Init`: background/dlgMessage1/yes, `no` только для не-alert,
YesNoMessageBox.cpp:90-96 — этот ассерт раньше маскировался падением выше).

## DEDUP wave2D

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml`; сам `xtypes` не правился).

- **Заменено (3)**: `Point { x, y: i32 }`, `Size { w, h: i32 }`, `Rect` (был плоским `{x,y,w,h}`, layout тот же) — все локальные определения удалены, `pub use xtypes::{Point, Rect, Size};`. Конструирование `Rect::new(x,y,w,h)` и `Rect::default()` — без изменений (канон тождествен); flat-доступов `rect.x/.y/.w/.h` в файле не было (только равенство с `Rect::new` в тестах), переписывать на `.pt.x/.pt.y/.sz.w/.sz.h` было нечего.
- **Kept (0)**: ничего сверх канона не оставлено. Локальные `Rect::set_coord(x,y)`/`set_size(w,h)` заменены канонными `set_coord(Point)`/`set_size(Size)`: единственный внутренний вызов — `MenuPicButton::set_coord: self.rect.set_coord(x, y)` — переписан на `self.rect.set_coord(Point::new(x, y))` (сама сигнатура `MenuPicButton::set_coord(x,y)` — метод item'а, не `Rect`, не тронута); вызовов `Rect::set_size` в файле не было.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup-W3-B167 cargo test`): `test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`). Baseline до миграции — тот же счётчик 21.
