# W3-B180 — ConnectionWarning.cpp/.h → Rust (PASS 1, файлы только)

Источник: `xash3d/mainui/menus/ConnectionWarning.cpp` (139 строк) + `ConnectionWarning.h` (6 строк).
Крейт: `batches/W3-B180/`, package `w3_b180`, edition 2021, **zero deps**, `src/lib.rs`.

## API done — 5/5 методов `CMenuConnectionWarning` + свободная функция из .h, вся логика реальная

| API | Оригинал | Что портировано |
|---|---|---|
| `CMenuConnectionWarning::new()` | cpp:12 | базовый `MenuBaseWindow("ConnectionWarning")`, контролы — своими ctor |
| `init()` (`_Init`) | cpp:39-95 | `iFlags\|=QMF_DIALOG`; `background.bForceColor=true`, `colorBase=uiPromptBgColor`; имена/`SetCoord(20,140/200/260)` чекбоксов; `done`: `PC_DONE`, «Done», grayed, `SetRect(410,320,W/2,H)`, `bEnableTransitions=false`; `options`: `PC_ADV_OPT`, «Adv Options», `SetRect(154,320,W,H)`, без транзишенов; `title`: `INACTIVE\|DROPSHADOW`, `QM_CENTER`, `SetRect(0,16,640,20)`; `message`: `INACTIVE`, 2-строчный текст, `SetRect(20,60,600,32)`; `AddItem` в порядке C (background, done, options, normal, dsl, slowest, title, message) |
| `vid_init(ui_static)` (`_VidInit`) | cpp:97-102 | `SetRect(DLG_X+192,192,640,384)`, `pos += (xOffset,yOffset)`; `DLG_X=(width-640)/2-192` — свободная `dlg_x()` |
| `key_down(eng,key)` | cpp:29-37 | Escape (`K_ESCAPE`/`K_B_BUTTON`, без FWGS-расширений) → `true` без базы; иначе делегация `base_key_down` |
| `write_settings(preset, eng)` | cpp:104-131 | таблица 3 пресетов дословно (`1400/0/30/60/25000`, `1200/1000/30/60/25000`, `900/700/25/30/7500`), 5×`CvarSetValue` в порядке C, эксклюзивные `bChecked`, `done.SetGrayed(false)`; `EPRESET_LAST` — panic индексации (в C — OOB) |
| `ui_connection_warning_f(window, eng)` | h:4, cpp:133-138 | `!UI_IsVisible → UI_Main_Menu()`, затем `Show()`; константа команды `menu_connectionwarning` (cpp:139) |

События `_Init` — телами-методами окна (замыканий с захватом родителя нет):
`normal_on_changed`/`dsl_on_changed`/`slowest_on_changed` → `write_settings` своим пресетом;
`done_on_released` → `hide()` (`VoidCb(&Hide)`);
`options_on_released` → `UI_GameOptions_Menu()` затем `done.SetGrayed(false)` (`SET_EVENT_MULTI`, порядок сохранён).

9 юнит-тестов в `lib.rs` (по заданию не гонялись — центральный `cargo test` оркестратора):
ctor-дефолты контрол, `_Init` (флаги/фон/имена/координаты/rect'ы/картинки/порядок AddItem),
`_VidInit`/`dlg_x`, все 3 пресета + OOB на `EPRESET_LAST`, обработчики чекбоксов,
`done`/`options`-released, `KeyDown`, `UI_ConnectionWarning_f`, константы/`is_escape`.

## Stub / dedup (зависимости локально, помечены `dedup` в коде)

- База окна: `MenuBaseWindow` (имя/`iFlags`/`pos`/`size`/`background`/`items`-порядок; `Show`/`Hide` — только бит `QMF_HIDDEN` `CMenuBaseItem`, без `CWindowStack`) — `BaseWindow.h`/`ItemsHolder.h`; `MenuBaseItem` — `BaseItem.h` (поля, употребляемые здесь: `SetCoord/SetRect/SetGrayed/Show/Hide`, ctor-дефолты `QM_TOPLEFT`).
- Контролы (ctor-состояние из своих .cpp, без Draw/Key): `MenuPicButton` (`PicButton.h/.cpp`: `QMF_DROPSHADOW`, 240×40, `bEnableTransitions=true`; `set_picture` хранит id, `hPic` не грузится), `MenuCheckBox` (`CheckBox.h/.cpp`: 32×32, `bChecked=false`, `|QMF_DROPSHADOW`; картинки/`iMask` опущены), `MenuAction` (`Action.h`, только база), `MenuBackgroundBitmap` (`BackgroundBitmap.h/.cpp`: `INACTIVE|DISABLESCAILING`, `bForceColor=false`).
- Типы/константы: `Point`/`Size`, `CColor` (ядро без byte-обёрток), `EDefaultBtns` только `PC_DONE=19`/`PC_ADV_OPT=60`, `QMF_*`/`QM_*`, `UI_BUTTONS_WIDTH=240`/`HEIGHT=40`, `UI_PROMPT_BG_COLOR=0xFF383838` (`BaseMenu.cpp:69`), `UiStaticSnapshot{width,x_offset,y_offset}` + `dlg_x`, `K_ESCAPE=27`/`K_B_BUTTON=208` + `is_escape`, `L(str)` — тождественно (строка как есть).
- За трейтом [`ConnectionWarningBackend`]: `cvar_set_value`, `base_key_down`, `ui_game_options_menu`, `ui_is_visible`, `ui_main_menu` + записывающий `RecordingConnectionWarningBackend` (pub, для тестов/интегратора). Экземпляр-статик `uiConnectionWarning` — `&mut`-параметр `ui_connection_warning_f`.

## NEEDS (для сведения в общий крейт)

- Реальные `CMenuBaseWindow`+стек окон+`CMenuItemsHolder` (`Show`/`Hide`/`KeyDown`/`AddItem`), `CMenuBaseItem`/`CMenuPicButton`/`CMenuCheckBox`/`CMenuAction`/`CMenuBackgroundBitmap` (наследование вместо композиции `base`, загрузка `hPic`/`PIC_Load`, Draw/VidInit контролов), `CEventCallback` с привязкой `SET_EVENT`/`SET_EVENT_MULTI`/`VoidCb` к родителю (вместо диспатч-методов окна) — заменить dedup-стаubs общими.
- Реальные `EngFuncs::CvarSetValue`, `UI_GameOptions_Menu`/`UI_IsVisible`/`UI_Main_Menu`, глобалы `uiStatic`/`uiPromptBgColor`, макрос `DLG_X`, регистрация команды `menu_connectionwarning` (`ADD_COMMAND`/`CMenuEntry`), `L()`-локализация.

## DEDUP wave2E

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml`; `xtypes` не правился).

- **Заменено (2)**: `Point { x, y: i32 }`, `Size { w, h: i32 }` (Coord.h/Primitive.h) — локальные определения и `impl new` удалены, `pub use xtypes::{Point, Size};` (публичные имена сохранены). Канонический `new` тождествен по сигнатуре (const fn — суперсет). Доступы к полям без изменений.
- **Rect**: в файле отсутствует — мигрировать нечего. **KEPT локально: ничего** (beyond-canon impls/полей у Point/Size нет).
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup2e-W3-B180 cargo test`): `test result: ok. 15 passed; 0 failed; 0 ignored` (+ doctests `0 passed`). Baseline до миграции — тот же счётчик 15.
