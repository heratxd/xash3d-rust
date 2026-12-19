# W3-B202 — порт `xash3d/mainui/menus/VideoModes.cpp` → Rust (PASS 1, файлы только)

Источник: `xash3d/mainui/menus/VideoModes.cpp` (311 строк).
Крейт: `batches/W3-B202/`, package `w3_b202`, edition 2021, **zero deps**, `src/lib.rs` (~1850 строк с тестами).

## API done — вся логика файла, реально

- Константы дословно: `ART_BANNER="gfx/shell/head_vidmodes"`, `VID_NOMODE=-2`, `VID_AUTOMODE=-1`, `VID_NOMODE_POS=0`, `VID_AUTOMODE_POS=1`, `VID_MODES_POS=2`, массив модели `MAX_MODES=64`, test-mode `10.0` с, буфер сообщения 256 (запись до 255 символов). Dedup-константы: `PC_OK=22`, `PC_CANCEL=14` (`BtnsBMPTable.h`), `MAX_FRAMEWORK_PICBUTTONS=16`, `MAX_TABLE_COLUMNS=16`, cvar vsync `gl_vsync`.
- `CMenuVidModesModel`: `Update()` дословно (слоты 0/1 — `<Current window size>`/`<Desktop size>`; цикл `i=2; i<64-VID_MODES_POS` по `GetModeString(i-2)`, break на первом None, `num_modes=i` — кап 60 движковых режимов/rows=62, stale-слоты за rows не зачищаются, как массив указателей в C); `get_columns()=1`, `get_rows()`, `get_cell_text(line, column)` — column игнорируется.
- `CMenuVidModes`: ctor (`"CMenuVidModes"`, `test_mode_timer=0`, prev-поля/сообщение — zero-init статического `uiVidModes`); публичные поля C по именам — `windowed`, `vsync`, `vid_list`, `vid_list_model`, `test_mode_msg_box`, `prev_mode`, `prev_mode_x/y`, `prev_fullscreen`, `test_mode_timer`, `test_mode_msg`.
- `set_mode(mode)` / `set_mode_wh(w, h)`: FWGS → `vid_setmode <mode>\n` / `vid_setmode <w> <h>\n`, иначе `vid_mode <mode>\n`; всегда `ClientCmd(TRUE, ..)`.
- `set_config()` дословно: смена режима → `set_mode` (+testMode только в fullscreen); ветка `prevFullscreen == windowed.bChecked` → `CvarSetValue("fullscreen", !windowed)` (+testMode в fullscreen); всегда `vsync.WriteCvar()`; testMode → `msgBox.Show()` + `timer = time + 10.0`.
- `apply_changes()`: порядок cvar `vid_mode` → `fullscreen` (bool: `!= 0.0`) → `width` → `height`, float→int усечением.
- `revert_changes()` дословно: FROM fullscreen в windowed — сначала `fullscreen=prev` (при `prevFullscreen=true` запрос cvar короткозамкнут `&&` и не делается), затем режим (`vid_setmode prevW prevH` при FWGS / `set_mode(prevMode)` с повторной FWGS-проверкой), иначе fullscreen пишется после режима.
- `draw()`: при видимой msgBox — остаток `>0` → `Keep this resolution? %i seconds remaining` с `(int)`-усечением (остаток в (0,1) даёт «0 seconds remaining»), истёк → `RevertChanges()` + `Hide()`; затем `framework_draw` (dedup-хвост `CMenuFramework::Draw`).
- `_init()` дословно (приватная, зовётся из `init()` под гардом `WasInit`): баннер, `vidList.SetRect(360,230,-20,365)` + `SetupColumn(0, "GameUI_Resolution", 1.0)` + `SetModel` (Update модели), windowed (`360,620`, без LinkCvar), vsync (`360,670`, `LinkCvar("gl_vsync")`), msgBox (`SetMessage`, positive=ApplyChanges/negative=RevertChanges, `Link(this)`), items в порядке C: background, banner, Apply(`PC_OK`), Cancel(`PC_CANCEL`), windowed, vsync, vidList; кнопки — `SetCoord(72, 230+n*50)`, flags=0.
- Обработчики `onChanged` windowed/vidList (`SET_EVENT_MULTI`): в fullscreen индекс `< VID_AUTOMODE_POS` поднимается до `VID_AUTOMODE_POS`.
- `vid_init()`: при скрытой msgBox — `ApplyChanges()`, индекс `prevMode + VID_MODES_POS`, `windowed.bChecked = !prevFullscreen`; при видимой — prev-состояние не трогается.
- `activate_button(idx, eng)`: Apply → `set_config`, Cancel → `hide` (dedup-диспетчер `onReleased`).
- `ui_vid_modes_precache` (`PIC_Load(ART_BANNER)`), `ui_vid_modes_menu` (`Show`), глобальный `ui_vid_modes()` (`static uiVidModes` через `OnceLock<Mutex<..>>`), `MENU_VIDMODES` (`ADD_MENU(menu_vidmodes, …)`).

## Stub / dedup (зависимости локально, помечены `dedup` в коде)

- Трейт `VidModesEngine`: `get_mode_string`/`client_cmd`/`cvar_set_value`/`get_cvar_float`/`pic_load` (`EngFuncs::*`), `is_xash_fwgs` (`UI_IsXashFWGS`), `time` (`gpGlobals->time`), `framework_draw` (дефолт no-op, хвост `CMenuFramework::Draw`).
- `CMenuCheckBox` минимум: `b_checked`, имя/коord, `LinkCvar`/`UpdateEditable`/`WriteCvar`/`SetCvarValue` по Editable.cpp (`CVAR_VALUE`, `bUpdateImmediately=false` — поэтому `SetConfig` зовёт `WriteCvar` явно), `toggle()` без звука/`QM_CHANGED`.
- `CMenuTable` минимум: rect, `SetupColumn` (гвард 0..16), `SetModel`→`Update`, `Get/SetCurrentIndex` с дословной семантикой `Table.cpp:155` (`bound(0, idx, rows)` — индекс может встать на `rows`, quirk сохранён; `iTopItem`/`iNumRows` воспроизводятся). Модель в Rust владеется меню отдельным полем, поэтому таблица держит snapshot `model_rows` на момент `SetModel`/`_vid_init` (`sync_model_rows`) вместо живого указателя.
- `CMenuYesNoMessageBox` минимум: `message`/`on_positive`/`on_negative`/`linked`/`open`/`b_auto_hide=true` + `set_message`/`link`/`show`/`hide`/`is_visible`. В C `SetMessage` алиасит буфер `testModeMsg` меню; здесь копия, синхронизируется при каждой записи в `draw`. Порядок кнопок «Hide → callback» — методами меню `test_mode_positive`/`test_mode_negative` (no-op при скрытой коробке).
- `CMenuFramework`/`BaseWindow` — композиция полей в самом меню: `name`/`background`/`banner`/`items`/`buttons`/`was_init`/`shown`; `add_button` повторяет `Framework.cpp` (лимит 16 → `None` вместо `Host_Error`+NULL, `SetCoord(72,230+n*50)`, `AddItem`). `Show`/`Hide` — флаг вместо window stack. `CMenuPicButton` — только используемые поля. `BackgroundBitmap`/`BannerBitmap` — `CMenuBitmap` с `picture`+`SetPicture`.
- Реакции кнопок/msgBox — enum `ButtonAction::{SetConfig,Hide}` / `MsgBoxAction::{ApplyChanges,RevertChanges}` вместо `CEventCallback`-указателей/`VoidCb`.
- `MenuEntry`/`MENU_VIDMODES` — dedup `CMenuEntry`+`ADD_MENU` (без связного списка меню).
- Строки `L("...")` переданы как есть; резолв локализации — за общим крейтом.
- Хелпер `bound` (`Primitive.h`), `Point`/`Size`/`MenuBaseItem` — минимальные dedup-копии.

## NEEDS (для сведения в общий крейт)

- Реальные `EngFuncs::GetModeString/ClientCmd/CvarSetValue/GetCvarFloat/PIC_Load`, `UI_IsXashFWGS`, `gpGlobals->time`; настоящий `CMenuFramework`/`CMenuBaseWindow` (наследование вместо композиции, `AddItem` указателями, window stack в `Show`/`Hide`, `CMenuFramework::Draw` целиком).
- Заменить dedup-виджеты канонами: `CMenuCheckBox` (W3-B152: картинки `cb_*`, KeyUp/KeyDown со звуком и `QM_CHANGED`), `CMenuTable`+`CMenuBaseModel` (W3-B165: живая модель вместо snapshot `model_rows`, отрисовка/скролл), `CMenuYesNoMessageBox` целиком (yes/no-кнопки, `Draw`/`KeyDown`, Escape→`Hide+onNegative`), `MenuBaseItem`/`Point`/`Size`/`bound` — по одному определению.
- Ветка без `NEW_ENGINE_INTERFACE` (не-FWGS сборка): `vid_mode` всегда, vsync-cvar `gl_swapInterval` вместо `gl_vsync`, нет `prevModeX/Y` и `set_mode_wh` — сейчас портирована FWGS-ветка, выбор режима — рантайм `is_xash_fwgs()` как в C под `#ifdef`.
- Отклонения ради безопасности Rust: `get_cell_text` вне `[0,64)`/пустой слот → `None` вместо UB/NULL-указателя в C (stale-слоты внутри массива возвращаются как в C); `WriteCvar` без связанного имени — no-op вместо вызова движка с NULL; `add_button` при переполнении — `None` вместо `Host_Error`.

## Тесты (inline; локально 32/32 ok — `cargo test` с внешним `--target-dir`, центральный прогон у оркестратора)

32 теста: константы; модель (пустой список/rows=2, break на первом NULL, кап 60 режимов/rows=62, stale-слоты, column игнорируется, границы); ctor-дефолты; `_Init` раскладка целиком (rect/колонка/windowed/vsync-link/msgBox/кнопки/items) + идемпотентность гарда; `set_mode` FWGS/legacy + `set_mode_wh`; `set_config` ×6 (нет изменений/vsync-only, режим в windowed, режим+fullscreen→testMode, только fullscreen off/on, режим при уже-включённом fullscreen); `apply_changes` порядок+усечение; `revert_changes` ×3 (FWGS FROM-fullscreen без второй записи, legacy с записью после, no-change с избыточной записью); `draw` ×3 (countdown+«0 seconds», timeout→revert+hide до framework_draw, скрытая коробка); `vid_init` ×3 (применение prev, bound-quirk index==rows, видимая коробка — без перезаписи); onChanged-гард; чекбокс LinkCvar/toggle/WriteCvar; таблица (SetupColumn-гвард, SetModel→Update, bound); msgBox positive/negative (Hide→callback, скрытая — no-op); `activate_button` Apply/Cancel; precache/menu-entry/глобальный инстанс.

## DEDUP wave2F

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml`; сам `xtypes` не правился).

- **Заменено (2)**: `Point { x, y: i32 }`, `Size { w, h: i32 }` — локальные определения удалены, `pub use xtypes::{Point, Size};` (публичные имена сохранены). Локальные `impl new` (были `const fn`, канон — тоже `const fn`, тождественны) удалены. Доступы к полям `Point.x/y`, `Size.w/h` без изменений. `Rect` в файле нет.
- **Оставлено локально**: ничего сверх канона — методов на `Point`/`Size` кроме `new` не было; обёртки с собственными `set_coord`/`set_size`/`set_rect` не тронуты.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup2f-W3-B202 cargo test`): `test result: ok. 32 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`). Baseline до миграции — тот же счётчик 32.
