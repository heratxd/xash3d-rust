# W3-B204 — Zoo.cpp -> Rust

Источник: `xash3d/mainui/menus/Zoo.cpp` (165 строк).
Крейт: `batches/W3-B204/` (`w3_b204`, edition 2021, zero deps, `src/lib.rs`).

## API done (дословно из C++)

- `PICS: [&str; 35]` — таблица `pics[]` (Zoo.cpp:89-126), порядок и пути
  `gfx/shell/head_*.tga` как в оригинале; `BMP_COUNT = 35` (`bmp[35]`, цикл `i < 35`).
- `CMenuZoo::new()` — ctor `CMenuFramework("Example")`; поля-члены с теми же
  именами: `ok_button`, `cancel_button`, `label1..4`, `entry1..5`, `bmp[35]`,
  `scroll_view`, `background`.
- `CMenuZoo::init(host)` — активная часть `_Init()` (Zoo.cpp:128-149):
  для каждого `i in 0..35`: `PIC_Load(pics[i])`, `SetBackground(pics[i])`,
  `iFlags |= QMF_DISABLESCAILING`, `szName = pics[i]`,
  `eFocusAnimation = QM_HIGHLIGHTIFFOCUS`, `colorFocus = PackRGBA(255,255,255,255)`,
  `colorBase = PackRGBA(128,128,128,255)`, координата `(0,0)` для `i=0`, иначе
  `(bmp[i-1].pos.x, bmp[i-1].pos.y + PIC_Height(pic_i))`, `scrollView.AddItem(bmp[i])`;
  затем `scrollView.SetRect(0,0,1024,768)`, `AddItem(background)`, `AddItem(scrollView)`.
  Без гарда от повторного вызова — как в C++.
- `CMenuZoo::vid_init()` — `_VidInit()` (Zoo.cpp:151-154), пустой.
- `ok_button_command()` / `cancel_button_command()` — статики
  `OKButtonCommand`/`CancelButtonCommand`: `Parent()->Hide()` (у нас метод
  на меню-родителе).
- `ui_zoo_precache()` — `UI_Zoo_Precache()` (пустой; `SetResourceFilename` закомментирован).
- `ui_zoo_menu(zoo)` — `UI_Zoo_Precache(); g_Zoo.Show();`; `ui_zoo_menu_global()` —
  то же для глобального `zoo()` (`OnceLock<Mutex<CMenuZoo>>` вместо `static g_Zoo`).
- `show()`/`hide()`/`is_visible()` — семантика `BaseItem` через `QMF_HIDDEN`.

Закомментированный блок `_Init` (Zoo.cpp:66-87: `CDKeyEntryDialog`, регистрация
`Ok`/`Cancel`, `SET_TAG_BY_MEMBER_NAME` для кнопок/лейблов/`Entry1..3`) НЕ
выполняется в оригинале и не портирован как код; члены класса сохранены полями,
но в список предметов не добавляются.

## API stub (dedup, локально в этом файле — НЕ настоящие кросс-крейтовые типы)

Помечены `dedup` в коде: трейт `ZooHost` (`pic_load`, `pic_height`),
`HImage = i32`, `Point`, `Size`, `pack_rgba`, `EFocusAnimation`,
`CMenuAction` (поля из Zoo.cpp + обе перегрузки `SetBackground`),
`CMenuField` (пустой, только факт члена), `BackgroundBitmap`, `MenuItem`,
`CMenuScrollView` (индексы в `bmp` вместо указателей на члены),
константы `QMF_DISABLESCAILING` (BIT(13)), `QMF_HIDDEN` (BIT(31)),
`UI_COLOR_WHITE` (0xFFFFFFFF).

## NEEDS (на дедуп у оркестратора)

- Свести dedup-типы с соседними меню-крейтами: `ZooHost` ≈ общий
  `EngFuncs`-трейт (`PIC_Load`/`PIC_Height` есть и в других меню),
  `CMenuAction`/`CMenuField`/`CMenuScrollView`/`BackgroundBitmap`,
  `MenuItem`/`AddItem`/`Show`/`Hide`, `Point`/`Size`, `PackRGBA`,
  `EFocusAnimation`, константы `QMF_*`/`uiColorWhite`.
- Контракт фреймворка: в C++ `UI_Zoo_Menu()` зовёт только `Show()`, а
  `_Init()` по контракту `CMenuFramework` дергается фреймворком при первом
  показе. В порте `init(host)` вынесен явно наружу; при дедупе решить, кто
  дёргает `_Init` (фреймворк vs прямой вызов) и нужен ли once-гард
  (в оригинале `_Init` гарда не имеет — при повторном вызове `AddItem`
  в C++ дублирует записи, здесь так же).
- Реальный `EngFuncs::PIC_Load`/`PIC_Height` — за трейтом; в этом файле
  только вызовы и арифметика координат.

## Fix pass (W3-B204)

- Было: центральный прогон 9 passed / 1 failed (`pics_table_matches_original_order_and_count`).
- Суд по C++ (`Zoo.cpp:120-123`): виноват тест, не либа. Таблица `PICS` в либе дословно совпадает с оригиналом; в тесте ошибочно стоял индекс 32 для `head_touch.tga` (по C++ это индекс 31, а [32] — `head_video.tga`).
- Фикс: только тест — `PICS[31] == head_touch.tga`, плюс закреплены соседние `[29..34]` (`touch_buttons`, `touch_options`, `touch`, `video`, `vidmodes`, `vidoptions`) по `Zoo.cpp:120-125`.
- Стало: `cargo test` — 10 passed / 0 failed.

## Counts

- Файлов: 3 (Cargo.toml, src/lib.rs, SUMMARY.md)
- Публичных API: 2 константы C++ (`PICS`, `BMP_COUNT`) + 3 функции
  (`ui_zoo_precache`, `ui_zoo_menu`, `ui_zoo_menu_global`/`zoo`)
  + `CMenuZoo` (new/init/vid_init/show/hide/is_visible/add_item/
  ok_button_command/cancel_button_command)
- Тестов: 10 (`#[cfg(test)]` в lib.rs)
- dedup-типов: 9 (ZooHost, Point, Size, EFocusAnimation, CMenuAction,
  CMenuField, BackgroundBitmap, MenuItem, CMenuScrollView) + HImage,
  pack_rgba и 3 константы deps
- Зависимостей crate: 0

## DEDUP wave2F

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml`; сам `xtypes` не правился).

- **Заменено (2)**: `Point { x, y: i32 }`, `Size { w, h: i32 }` — локальные определения удалены, `pub use xtypes::{Point, Size};` (публичные имена сохранены). Локальных `impl new` не было (только литералы `Point { x, y }`/`Size { w, h }`) — канон добавляет `new` как суперсет, литералы и доступы к полям без изменений. `Rect` в файле нет.
- **Оставлено локально**: ничего сверх канона.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup2f-W3-B204 cargo test`): `test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`). Baseline до миграции — тот же счётчик 10.
