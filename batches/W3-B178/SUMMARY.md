# W3-B178 — Configuration.cpp → Rust (PASS 1, файлы только)

Источник: `xash3d/mainui/menus/Configuration.cpp` (99 строк).
Крейт: `batches/W3-B178/`, package `w3_b178`, edition 2021, **zero deps**, `src/lib.rs`.

## API done — вся логика файла (4/4), реально

- `CMenuOptions::new()` — ctor `CMenuFramework("CMenuOptions")`, пустой `msgBox` (alert=false), `WasInit=false`.
- `init(host)` / `_init` — дословно строки 52–77: `banner.SetPicture(ART_BANNER)`; `msgBox.SetMessage("Check the Internet for updates?")`; `onPositive = UI_OpenUpdatePage(false, true)`; `msgBox.Link(this)`; `AddItem(background/banner)`; кнопки `Controls`/`GameUI_Audio`/`GameUI_Video` — все с `QMF_NOTIFY`; при `UI_IsXashFWGS()` — `Touch` и `GameUI_Joystick` (картинки-путями `PC_TOUCH`/`PC_GAMEPAD`, между Video и Update); `Update` → `msgBox.MakeOpenEvent()`; `Done` → `VoidCb(&CMenuOptions::Hide)`. Гвард `WasInit` как в `CMenuItemsHolder::Init` (повторный init — no-op).
- `show()` / `hide()` + `activate_button(idx, host)` — нажатие кнопки: диспетч в `UI_*_Menu` хоста, открытие msgBox, скрытие меню (Done).
- `ui_options_precache(host)` — `EngFuncs::PIC_Load(ART_BANNER)`; `ui_options_menu(opts)` — `uiOptions.Show()`; `ui_options()` — глобальный `static uiOptions` через `OnceLock<Mutex<..>>`; `MENU_OPTIONS` — `ADD_MENU(menu_options, …)`.
- Константы дословно: `ART_BANNER="gfx/shell/head_config"`, `QMF_NOTIFY=1<<9`, `PC_VIDEO=16/PC_AUDIO=17/PC_CONTROLS=18/PC_DONE=19/PC_UPDATE=52` (`BtnsBMPTable.h`), `PC_TOUCH`/`PC_GAMEPAD` пути.
- 10 юнит-тестов в `lib.rs` (по заданию PASS 1 не гонялись — центральный cargo test оркестратора).

## Stub / dedup (зависимости локально, помечены `dedup` в коде)

- Трейт `ConfigurationHost`: `pic_load` (`EngFuncs::PIC_Load`), `is_xash_fwgs` (`UI_IsXashFWGS`), `ui_{controls,audio,video,touch,gamepad}_menu`, `ui_open_update_page(engine, prefer_store)` (`BaseMenu.h`).
- `CMenuYesNoMessageBox` минимальный: `message`/`on_positive`/`linked`/`open` + `set_message`/`link`/`make_open_event`/`show`/`fire_positive`; без внутренних yes/no-кнопок, Draw/KeyDown.
- `CMenuFramework`/`CMenuBaseWindow`/`CMenuItemsHolder` — композиция полей в самом `CMenuOptions`: `name`/`background`/`banner`/`items`/`buttons`/`was_init`/`shown`; `add_item`/`add_button` повторяют семантику `Framework.cpp` (лимит 16 → `None` вместо `Host_Error`+NULL, `SetCoord(72, 230+n*50)`, `AddItem(btn)`), `CMenuPicButton` и `BannerBitmap` — только используемые поля/методы. `Show`/`Hide` — флаг видимости вместо window stack.
- Реакции кнопок — enum `ButtonAction` (имена `UI_*_Menu`/`OpenMsgBox`/`Hide`) вместо `CEventCallback`-указателей; `PositiveAction::OpenUpdatePage{false,true}` вместо лямбды `SET_EVENT`.
- `MenuEntry`/`MENU_OPTIONS` — dedup `CMenuEntry`+`ADD_MENU` (без связного списка меню).
- Строки `L("…")` переданы как есть (ключи/текст те же); резолв локализации — за общим крейтом.

## NEEDS (для сведения в общий крейт)

- Реальные `EngFuncs::PIC_Load`, `UI_IsXashFWGS`, `UI_*_Menu`, `UI_OpenUpdatePage`; настоящий наследованный `CMenuFramework` (наследование вместо композиции, `CMenuPicButton*` вместо индекса, `AddItem` указателями), `CMenuYesNoMessageBox` целиком (yes/no, `OpenCb`, автоскрытие), `CMenuEntry`-список и регистрация `menu_options`, window stack в `Show`/`Hide`, локализация `L()` — заменить dedup-стабы общими типами.
