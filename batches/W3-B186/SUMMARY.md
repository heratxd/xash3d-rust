# W3-B186 — GameOptions.cpp → Rust (PASS 1, файлы только)

Источник: `xash3d/mainui/menus/GameOptions.cpp` (319 строк).
Крейт: `batches/W3-B186/`, package `w3_b186`, edition 2021, **zero deps**, `src/lib.rs`.

## API done — реальная логика меню целиком

- `CMenuGameOptions::new()` — `CMenuFramework("CMenuGameOptions")`, все контролы дефолтные (ctor-семантика SpinControl/CheckBox/Banner).
- `init(eng, GameOptionsConfig)` — `_Init()` 1:1: banner `gfx/shell/head_advoptions`; `fps_max` спин 20..500/20 rect(240,270,220,32); `sv_allow_download`(240,315); `cl_predict` по ветке `new_engine_interface` (`cl_nopred` «Disable predicting» / `cl_predict` «Predict movement», 240,365); `cl_lw`(240,415); `cl_maxpacket` 150..1550/50 (650,270) + auto-sentinel 40000 при init; `cl_maxpayload` 150..1550/50 (650,370) + auto при 0 (опечатки строк C сохранены); `cl_cmdrate` 20..60/5; `cl_updaterate` 20..100/5; `rate` 2500..90000/500 (все link CVAR_VALUE); `networkMode` лейбл (flags присваиванием INACTIVE|DROPSHADOW, `uiColorHelp`, QM_BIGFONT); пресеты rect 24x24 + имена; `cl_enable_splitcompress`(390,680), `cl_enable_split`(240,680); кнопки Done(PC_DONE,SaveCb)/GameUI_Cancel(PC_CANCEL,RestoreCb) с коордами Framework (72,230/280); порядок AddItem C (background, banner, кнопки, контролы); developer-гейты с ДВОЙНЫМ чтением `developer` и порогами NEW 1/2, OLD 3/4, включая переезд `rate` в (650,370).
- `set_network_mode(maxpacket,maxpayload,cmdrate,updaterate,rate)` — split=on/compress=off/пресеты off, значения спинов, `maxpayload==0`→display "auto".
- Обработчики `onChanged` (тела лямбд C): `maxpacket_on_changed` (150/1550→40000+auto, >1550→1500), `maxpayload_on_changed` (250/40050→0+auto, (0,250)→300), `normal/dsl/slowest_on_changed` (пресеты 1400/0/30/60/25000, 1200/1000/30/60/25000, 900/700/25/30/7500 + себе bChecked=true безусловно).
- `save_cb(eng)` — WriteCvar в порядке C (fps_max, allow_download, maxpacket, maxpayload, cmdrate, updaterate, rate, split, compress, cl_predict, cl_lw) + `save_and_pop_menu()`.
- `restore(eng)` — DiscardChanges в порядке C (cl_lw перед cl_predict); `restore_cb` = restore+hide; `key_down` — Escape(`K_ESCAPE|K_B_BUTTON`)→Restore, затем framework KeyDown.
- `ui_game_options_precache` (`PIC_Load(ART_BANNER)`), `ui_game_options_menu` (`Show()`), константа регистрации `MENU_GAMEOPTIONS="menu_gameoptions"` (ADD_MENU).
- 11 юнит-тестов в `lib.rs` (по заданию не гонялись — центральный cargo test оркестратора).

## Stub / dedup (зависимости локально, помечены `dedup` в коде)

- Трейт [`GameOptionsEngine`]: `get_cvar_float/string`, `cvar_set_value/string`, `pic_load`, `save_and_pop_menu`, `hide`, `show`, `framework_key_down`.
- Минимальные контролы (композиция вместо наследования): `MenuBaseItem` (имя/статус/pos/size/i_flags/colorBase u32/font/charSize, SetCoord/SetRect/SetCharSize/Hide/Show), `MenuEditable` (value/original+string ядро LinkCvar/Update/Reset/Write/Discard без onCvar*-хуков — в меню не ставятся), `CMenuSpinControl` (Setup/SetCurrentValue без клампа/Get/ForceDisplayString, display `{:.*}`), `CMenuCheckBox` (bChecked, LinkCvar=CVAR_VALUE, UpdateEditable перечитывает движок), `CMenuAction`, `CMenuBannerBitmap` (rect 72,72,736,128), сокращённый `CMenuFramework` (banner/items-теги/buttons с PC_DONE=19/PC_CANCEL=14, лимит 16→None вместо Host_Error).
- Константы: `QMF_*` (Primitive.h), `UI_COLOR_HELP=0xFF7F7F7F` (BaseMenu.cpp), `K_ESCAPE/K_B_BUTTON` + `is_escape` (keydefs.h/Utils.h), `EFontSizes` без CLIENT_DLL-сдвига (DEFAULTFONT=0/BIGFONT=2, charSize BIG=40), `Point/Size`.

## NEEDS (для сведения в общий крейт)

- Заменить dedup-контролы каноническими портами: SpinControl (W3-B154)/CheckBox (W3-B152)/Editable (W3-B153)/BaseItem/Framework (W3-B155)/BaseWindow (W3-B150)/Bitmap/Banner, Action, PicButton; `CColor` вместо `color_base: u32`.
- Реальный `EngFuncs` (cvar get/set, PIC_Load), `SaveAndPopMenu` (`trysaveconfig`), window-stack `Show/Hide/KeyDown` фреймворка; `L()`-локализация строк (здесь литеральные ключи, `GameUI_Cancel` — ключ).
- QM_DEFAULTFONT под CLIENT_DLL = 1 (BIGFONT=3, font=+1) — сверить ветку сборки; `NEW_ENGINE_INTERFACE` вынести в cfg/фичу центральной сборки вместо поля конфига.
- Глобалка `uiGameOptions` (синглтон интегратора) и регистрация `ADD_MENU`; программный `SetCurrentValue` должен по-прежнему НЕ дёргать onChanged (только QM_CHANGED от клавиш контролов).
- Quirk на заметку интегратору: `DiscardChanges` не обновляет виджет (cur/display/bChecked) — при слиянии с каноническим Editable эту семантику не «чинить» молча.
- Мёртвые места оригинала не портированы сознательно: `GetConfig()` (нет тела), чекбокс `hand`/`cl_righthand` (закомментирован).

## DEDUP wave2E

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml`; `xtypes` не правился).

- **Заменено (2)**: `Point { x, y: i32 }`, `Size { w, h: i32 }` (Coord.h/Primitive.h) — локальные определения, `impl new` и отдельные `impl Point/Size::ZERO` удалены, `pub use xtypes::{Point, Size};` (публичные имена сохранены). Канонические `new`/`ZERO` тождественны по сигнатуре/значению — вызовы `Point::new`/`Size::new`/`Point::ZERO`/`Size::ZERO` (в т.ч. в `MenuBaseItem::default`) без изменений.
- **Rect**: в файле отсутствует — мигрировать нечего. **KEPT локально: ничего** (beyond-canon impls/полей у Point/Size нет).
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup2e-W3-B186 cargo test`): `test result: ok. 11 passed; 0 failed; 0 ignored` (+ doctests `0 passed`). Baseline до миграции — тот же счётчик 11.
