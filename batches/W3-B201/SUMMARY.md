# W3-B201 — Video.cpp -> Rust

Источник: `xash3d/mainui/menus/Video.cpp` (60 строк).
Крейт: `batches/W3-B201/` (`w3_b201`, edition 2021, zero deps, `src/lib.rs`).

## API done (дословно из C++)

- `ART_BANNER = "gfx/shell/head_video"` — константа из Video.cpp:25.
- `ui_video_precache(host)` — `EngFuncs::PIC_Load(ART_BANNER)` (Video.cpp:32-35).
- `ui_video_menu(video)` — `if (!WasInit()) { ... } video.Show()` (Video.cpp:43-59):
  banner по `ART_BANNER`, `AddItem(background)`, `AddItem(banner)`, три кнопки
  в исходном порядке:
  1. `Video options` / `Set video options such as screen size, gamma and image quality.`, `PC_VID_OPT`, -> `UI_VidOptions_Menu`, `QMF_NOTIFY`;
  2. `Video modes` / `Set video modes and configure 3D accelerators.`, `PC_VID_MODES`, -> `UI_VidModes_Menu`, `QMF_NOTIFY`;
  3. `Done` / `Go back to the previous menu`, `PC_DONE`, -> `Hide` (`VoidCb(&CMenuFramework::Hide)`), `QMF_NOTIFY`.
- `CMenuVideo::new()` — ctor `CMenuFramework("CMenuVideo")`; `init()` с гардом
  `WasInit()` (один раз), `show()`/`hide()`, `add_item()`, `add_button()`
  (dedup-семантика Framework: имя/статус, pic, flags, `SetCoord(72, 230+n*50)`,
  лимит `MAX_FRAMEWORK_PICBUTTONS` -> None вместо Host_Error).
- `activate_button(idx, host)` — диспетч `onReleased` по индексу; нет индекса — no-op.
- `MENU_VIDEO` (`cmd="menu_video"`) — `ADD_MENU(menu_video, UI_Video_Precache, UI_Video_Menu)` (Video.cpp:60).
- `ui_video()` — глобальный экземпляр вместо `static` внутри `UI_Video_Menu`
  (`OnceLock<Mutex<CMenuVideo>>`, std).

## API stub (dedup, локально в этом файле — НЕ настоящие кросс-крейтовые типы)

Помечены `dedup` в коде: `VideoHost` (трейт внешних вызовов: `pic_load`,
`ui_vid_options_menu`, `ui_vid_modes_menu`), `ButtonPic`
(`Default(i32)`/`Path(String)` — две перегрузки `AddButton`), `ButtonAction`
(`VidOptionsMenu`/`VidModesMenu`/`Hide`), `BannerBitmap`,
`BackgroundBitmap`, `CMenuPicButton`, `MenuItem`, константы `QMF_NOTIFY`
(BIT(9)=512), `MAX_FRAMEWORK_PICBUTTONS` (16), `PC_DONE` (19), `PC_VID_OPT` (23),
`PC_VID_MODES` (24, порядковые из `EDefaultBtns` в `BtnsBMPTable.h`).

## NEEDS (на дедуп у оркестратора)

- Свести dedup-типы с соседними меню-крейтами (Touch B197, Configuration B178 и др.):
  `VideoHost` ≈ общий `MenuHost`/`TouchHost`, `ButtonPic`/`ButtonAction`
  (здесь свои варианты `VidOptionsMenu`/`VidModesMenu`), `BannerBitmap`,
  `BackgroundBitmap`, `CMenuPicButton`, `MenuItem`, `MenuEntry`, `AddButton`/
  `AddItem`/`Show`/`Hide`, константы `QMF_NOTIFY`/`MAX_FRAMEWORK_PICBUTTONS`/`PC_*`.
- Реальный `UI_VidOptions_Menu` / `UI_VidModes_Menu` и `EngFuncs::PIC_Load`
  — за трейтом; в этом файле только вызовы.
- `L("...")` передан как есть (lookup по тем же строкам-ключам — внешняя локализация).

## Counts

- Файлов: 3 (Cargo.toml, src/lib.rs, SUMMARY.md)
- Публичных API: 1 константа C++ (`ART_BANNER`) + 2 функции (`ui_video_precache`, `ui_video_menu`) + `MENU_VIDEO`/`ui_video()` + `CMenuVideo` (new/init/show/hide/add_item/add_button/activate_button + геттеры)
- Тестов: 8 (`#[cfg(test)]` в lib.rs)
- dedup-типов: 7 (VideoHost, ButtonPic, ButtonAction, BannerBitmap, BackgroundBitmap, CMenuPicButton, MenuItem) + 5 констант deps
- Зависимостей crate: 0
