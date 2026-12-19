# W3-B197 — Touch.cpp -> Rust

Источник: `xash3d/mainui/menus/Touch.cpp` (63 строки).
Крейт: `batches/W3-B197/` (`w3_b197`, edition 2021, zero deps, `src/lib.rs`).

## API done (дословно из C++)

- `ART_BANNER = "gfx/shell/head_touch"` — константа из Touch.cpp:25.
- `ui_touch_precache(host)` — `EngFuncs::PIC_Load(ART_BANNER)` (Touch.cpp:32-35).
- `ui_touch_menu(touch)` — `if (!WasInit()) { ... } touch.Show()` (Touch.cpp:42-62):
  banner по `ART_BANNER`, `AddItem(background)`, `AddItem(banner)`, три кнопки
  в исходном порядке:
  1. `Touch options` / `Touch sensitivity and profile options`, pic-path
     `gfx/shell/btn_touch_options`, -> `UI_TouchOptions_Menu`, `QMF_NOTIFY`;
  2. `Touch buttons` / `Add, remove, edit touch buttons`, pic-path
     `gfx/shell/btn_touch_buttons`, -> `UI_TouchButtons_Menu`, `QMF_NOTIFY`;
  3. `Done` / `Go back to the previous menu`, `PC_DONE`, -> `Hide` (`VoidCb(&CMenuFramework::Hide)`), `QMF_NOTIFY`.
- `CMenuTouch::new()` — ctor `CMenuFramework("CMenuTouch")`; `init()` с гардом
  `WasInit()` (один раз), `show()`/`hide()`, `add_item()`, `add_button()`
  (dedup-семантика Framework: имя/статус, pic, flags, `SetCoord(72, 230+n*50)`,
  лимит `MAX_FRAMEWORK_PICBUTTONS` -> None вместо Host_Error).
- `activate_button(idx, host)` — диспетч `onReleased` по индексу; нет индекса — no-op.
- `MENU_TOUCH` (`cmd="menu_touch"`) — `ADD_MENU(menu_touch, UI_Touch_Precache, UI_Touch_Menu)` (Touch.cpp:63).
- `ui_touch()` — глобальный экземпляр вместо `static` внутри `UI_Touch_Menu`
  (`OnceLock<Mutex<CMenuTouch>>`, std).

## API stub (dedup, локально в этом файле — НЕ настоящие кросс-крейтовые типы)

Помечены `dedup` в коде: `TouchHost` (трейт внешних вызовов: `pic_load`,
`ui_touch_options_menu`, `ui_touch_buttons_menu`), `ButtonPic`
(`Default(i32)`/`Path(String)` — две перегрузки `AddButton`), `ButtonAction`
(`TouchOptionsMenu`/`TouchButtonsMenu`/`Hide`), `BannerBitmap`,
`BackgroundBitmap`, `CMenuPicButton`, `MenuItem`, константы `QMF_NOTIFY`
(BIT(9)=512), `MAX_FRAMEWORK_PICBUTTONS` (16), `PC_DONE` (19, порядковый из
`EDefaultBtns` в `BtnsBMPTable.h`).

## NEEDS (на дедуп у оркестратора)

- Свести dedup-типы с соседними меню-крейтами (Configuration B178 и др.):
  `TouchHost` ≈ общий `MenuHost`/`ConfigurationHost`, `ButtonPic`/`ButtonAction`
  (здесь свои варианты `TouchOptionsMenu`/`TouchButtonsMenu`), `BannerBitmap`,
  `BackgroundBitmap`, `CMenuPicButton`, `MenuItem`, `MenuEntry`, `AddButton`/
  `AddItem`/`Show`/`Hide`, константы `QMF_NOTIFY`/`MAX_FRAMEWORK_PICBUTTONS`/`PC_DONE`.
- Реальный `UI_TouchOptions_Menu` / `UI_TouchButtons_Menu` и `EngFuncs::PIC_Load`
  — за трейтом; в этом файле только вызовы.
- `L("...")` передан как есть (lookup по тем же строкам-ключам — внешняя локализация).

## Counts

- Файлов: 3 (Cargo.toml, src/lib.rs, SUMMARY.md)
- Публичных API: 1 константа C++ (`ART_BANNER`) + 2 функции (`ui_touch_precache`, `ui_touch_menu`) + `MENU_TOUCH`/`ui_touch()` + `CMenuTouch` (new/init/show/hide/add_item/add_button/activate_button + геттеры)
- Тестов: 8 (`#[cfg(test)]` в lib.rs)
- dedup-типов: 7 (TouchHost, ButtonPic, ButtonAction, BannerBitmap, BackgroundBitmap, CMenuPicButton, MenuItem) + 3 константы deps
- Зависимостей crate: 0
