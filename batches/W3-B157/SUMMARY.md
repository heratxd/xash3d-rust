# W3-B157 — MessageBox.cpp (44) + MessageBox.h (35)

Порт одного класса `CMenuMessageBox : public CMenuBaseWindow` в Rust:
standalone-крейт `w3_b157`, edition 2021, ноль зависимостей, `src/lib.rs`.
PASS 1: файлы только записаны, `cargo test` не запускался — центральный прогон у оркестратора.

## API

Done (MessageBox.cpp/.h — всё, дословно в том же порядке операций):

- `MenuMessageBox` (алиас `CMenuMessageBox`) — класс (MessageBox.h:21-33).
  Наследования в Rust нет: поле `base: MenuBaseWindow` — базовый подобъект
  (`typedef CMenuBaseWindow BaseClass`, алиас `BaseClass` на уровне модуля);
  приватная метка — поле `dlg_message: MenuAction` (MessageBox.h:32).
  - `new(name)` / `with_name(name)` / `with_default_name()` / `Default` — ctor
    (MessageBox.h:26 дефолт `"Unnamed MessageBox"`, MessageBox.cpp:22-25):
    сначала `MenuBaseWindow::new(name)`, затем `iFlags |= QMF_INACTIVE` (именно
    `|=`, не присваивание). `DEFAULT_NAME = "Unnamed MessageBox"`.
  - `init(ui_prompt_bg_color)` / `Init(..)` / `init_default()` — унаследованный
    `CMenuItemsHolder::Init()` (ItemsHolder.cpp:262-274): при `!WasInit()` ставит
    `m_bInit = true` и зовёт `_init`; повторный `Init()` — no-op.
    `init_default()` берёт [`UI_PROMPT_BG_COLOR`].
  - `_init(ui_prompt_bg_color)` / `_Init(..)` — override (MessageBox.cpp:27-39), дословно:
    `background.bForceColor = true`; `background.colorBase = uiPromptBgColor`
    (`operator=` -> `CColor::assign/Set`, флаг `init` взводится);
    `dlgMessage.eTextAlignment = QM_CENTER`; `dlgMessage.iFlags = QMF_INACTIVE|QMF_DROPSHADOW`
    (присваивание, не `|=`); `dlgMessage.SetCoord(0, 0)`; `dlgMessage.size = size`
    (снапшот размера окна на момент `_Init`);
    `AddItem(background); AddItem(dlgMessage);` — регистрация в порядке C++ плюс
    побочки `AddItem` (ItemsHolder.cpp:508-515): `m_pParent = this`, сброс
    `QMF_HASMOUSEFOCUS|QMF_HIDDENBYPARENT`, `item.Init()` (no-op: `CMenuBaseItem::Init`
    пуст, `CMenuAction`/`CMenuBackgroundBitmap` его не переопределяют).
    Прямой `_init` в обход `init` повторно добавляет пункты — как в C++.
  - `set_message(&str)` / `SetMessage(&str)` — `SetMessage` (MessageBox.cpp:41-44):
    `dlgMessage.szName = sz`. `set_message_opt(Option<&str>)` — NULL-вариант
    (`SetMessage(NULL)` -> пустая строка, см. NEEDS). `message_text()` — текущий текст.
  - Доступ: `base()`/`base_mut()`, `dlg_message()`/`dlg_message_mut()` (приватная метка),
    `background()`/`background_mut()`, `name()`, `i_flags()`, `size()`, `set_coord/set_size`
    (унаследованные поля/инлайны `CMenuBaseItem`).

Dedup-локальные (`integrator: dedup`, только наблюдаемое из этой пары):

- `MenuBaseWindow` (алиас `CMenuBaseWindow`) — подмножество `CMenuBaseWindow : CMenuItemsHolder`:
  поля базы пункта (`i_flags/pos/size/char_size/font/sz_name/sz_status_text/sz_tag/color_base/color_focus/e_text_alignment`),
  `background: MenuBackgroundBitmap` (public в BaseWindow.h:85), `b_allow_drag`,
  `e_transition_type: EAnimation::{AnimNo=0,AnimOut=1,AnimIn=2}`, стек `WindowStackId::{Menu,Client}`,
  список пунктов `items: Vec<MenuItemKind>` (`Background`/`DlgMessage`, порядок `AddItem`),
  `was_init/cursor/cursor_prev/holding`. Ctor повторяет BaseWindow.cpp:22-29 + ItemsHolder.cpp:23-29 +
  BaseItem.cpp:23-45: `szName = name`, `m_pStack = &uiStatic.menu`, `DisableTransition()`, `bAllowDrag/m_bHolding = false`.
  Методы: `add_item/AddItem(kind)` (только регистрация-`AddToTail`), `items()/item_count()`,
  `was_init()`, `window_stack()`, `disable_transition()`, `set_coord/set_size`.
- `MenuAction` (алиас `CMenuAction`) — подмножество `CMenuAction : CMenuBaseItem`:
  поля базы, реально трогаемые MessageBox (`i_flags/pos/size/sz_name/e_text_alignment/...`)
  + публичные `m_b_limit_by_size/b_ignore_colorstring` (в C++ ctor не инициализированы —
  здесь `false`, как в W3-B146). Ctor = BaseItem.cpp:23-45 + Action.cpp:23-28:
  `sz_name = ""`, `font = QM_DEFAULTFONT+1 = 1`, `char_size = UI_MED_CHAR_HEIGHT = 26`,
  `e_text_alignment = QM_TOPLEFT` (внимание: стаб W3-B146 здесь ставит `0/0/0` — расхождение, см. NEEDS).
- `MenuBackgroundBitmap` (алиас `CMenuBackgroundBitmap`) — подмножество поверх `CMenuBitmap`:
  ctor (BackgroundBitmap.cpp:28-34 поверх Bitmap.cpp:24-28): `i_flags = QMF_INACTIVE|QMF_DISABLESCAILING`,
  `b_force_won = b_force_color = false`, картинки `None`, рендер-режимы `QM_DRAWNORMAL`.
- `CColor` — минимальный (W3-B146-форма): `rgba` + `init`, `new/from_rgba/set/assign/set_default/is_ok/to_rgba`;
  `Point{ x,y }`/`Size{ w,h }` (корректный `PartialEq`); `HFont = i32`.
- Константы: `QMF_INACTIVE=1<<2`, `QMF_DROPSHADOW=1<<4`, `QMF_HASMOUSEFOCUS=1<<6`,
  `QMF_DISABLESCAILING=1<<13`, `QMF_HIDDENBYPARENT=1<<30`; `QM_CENTER=0`, `QM_TOPLEFT=5`;
  `QM_DEFAULTFONT=0` (без `CLIENT_DLL`, FontRenderer.h:37), `UI_MED_CHAR_HEIGHT=26`;
  `UI_PROMPT_BG_COLOR=0xFF383838` (BaseMenu.cpp:69); `QM_DRAWNORMAL=0`.

Stub: рендера в паре нет — `Draw/VidInit` пунктов сюда не входят и не моделируются
(швы движка для них живут в батчах Action/Bitmap/BackgroundBitmap); `LoadRES`-ветка
`ItemsHolder::Init` не моделируется (MessageBox res-файл не ставит).

Тесты (10, в `src/lib.rs`): ctor (дефолтное/явное имя, `|=`-флаг), ctor базы (стек Menu,
`bAllowDrag`, транзишен, фон-ctor), дефолты метки (`TOPLEFT/font=1/char=26`), `_Init` целиком
(фон-цвет+`bForceColor`, центр/флаги/(0,0)/размер метки, порядок пунктов, `parent_set`, `was_init`),
кастомный `uiPromptBgColor`, guard `Init` vs прямой `_init` (дубли пунктов), снапшот размера метки,
сброс `AddItem`-битов у фона, варианты `SetMessage` (`&str`/алиас/`Option`/None).

## NEEDS

- **Dedup → скелет:** `MenuBaseWindow` заменить полным каноническим портом `CMenuBaseWindow`
  (BaseWindow.h/.cpp, свой батч; стаб W3-B148 знает только `name/stack` — поля `background/items/was_init/i_flags/size` оттуда не покрыты).
  `MenuAction` — портом W3-B146 (его `new()` расходится с BaseItem.cpp: `char_size/font/e_text_alignment = 0/0/0`
  вместо `26/1/QM_TOPLEFT` — при слиянии брать значения C++ ctor'ов, здесь они дословные).
  `MenuBackgroundBitmap` — своим батчем (в паре нужен только ctor + `bForceColor/colorBase`).
  `CColor` — W3-B132 (здесь урезана: нет канальных прокси `r/g/b/a`); `Point/Size/QMF_*/QM_*` — W3-B140
  (там `ETextAlignment`-enum и багнутый `Size::PartialEq` (игнорирует `h`) — здесь `u32`-сырьё и корректный `Eq`).
  `WindowStackId/EAnimation` — совпадают с W3-B148/B140, свести в одно определение.
- **`uiPromptBgColor` — мутабельная глобалка** (BaseMenu.cpp:69, `UI_ParseColor` из colors.lst:997):
  здесь параметр `init/_init`; перечитывание конфига и хранение глобалки — на стороне интегратора,
  дефолт [`UI_PROMPT_BG_COLOR`] = `0xFF383838`.
- **Имена/текст:** в C++ `const char* szName` (может быть NULL, не владеет, без копирования) —
  здесь owned `String`/`&str`: `SetMessage` копирует, NULL не представим (`set_message_opt(None)` -> `""`).
  Идентичность указателей и lifetime не сохраняются.
- **Указатели пунктов и родителя:** `m_pItems` в C++ — сырые указатели на `background`/`dlgMessage`,
  `m_pParent = this` — обратная ссылка. Здесь: регистрация enum'ом [`MenuItemKind`] в порядке `AddItem`
  + флаг `parent_set` на самих пунктах. При интеграции заменить указателями/индексами скелетного `ItemsHolder`;
  побочки `AddItem` (сброс двух битов, `Init()`) переносить вместе с заменой `add_item`.
- **Наследованные методы базы не портированы** (вне пары): `Show/Hide/Draw/KeyUp/KeyDown/Think/MouseMove/
  KeyValueData/IsMaximized/Link/EnableTransition/SaveAndPopMenu` окна, `VidInit/Draw/Key*` пунктов,
  курсорная логика `ItemsHolder` (`AdjustCursor`, `ItemAtCursor`, ...), `LoadRES`.
  Рендер движка (`UI_DrawString/UI_FillRect/UI_DrawPic`, `g_FontMgr`) принадлежит портам пунктов — там и за локальным трейтом.
- **`QM_DEFAULTFONT` зависит от `#ifdef CLIENT_DLL`** (FontRenderer.h:34-38): взята ветка mainui (`0`, `font = 1`);
  при сборке с `CLIENT_DLL` интегратору поправить константу.
- `src/lib.rs` — один файл; `cargo test` (PASS 1) не запускался.

## СЧЁТ

- Источник: MessageBox.h 35 строк + MessageBox.cpp 44 строки (из них код: ctor, `_Init`, `SetMessage` — 3 сущности класса).
- Порт: 1 класс (`MenuMessageBox`) + 3 dedup-подмножества базы (`MenuBaseWindow`/`MenuAction`/`MenuBackgroundBitmap`)
  + `CColor`/`Point`/`Size` + 3 enum (`EAnimation`/`WindowStackId`/`MenuItemKind`) + 10 констант + 10 тестов; публичных имён ~55 (с алиасами C++-имён и CamelCase-обёртками).

## DEDUP wave2

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml`; сам `xtypes` не правился).

- **Заменено (2)**: `Point { x, y: i32 }`, `Size { w, h: i32 }` — локальные определения удалены, `pub use xtypes::{Point, Size};` (публичные имена сохранены). Локальный `impl new` у обоих удалён: канонический `new` тождествен по сигнатуре. Derived `Eq/Hash` канона совпадают с локальными; баг `Primitive.h:171` (`w==a.w && w==a.w`) каноном не воспроизводится. Доступы к полям без изменений.
- **Rect**: в файле отсутствует (ни определения, ни flat-доступов) — мигрировать нечего.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup2-W3-B157 cargo test`): `test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`). Baseline до миграции — тот же счётчик 10.

## DEDUP wave2C

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` уже в `Cargo.toml` с wave2; сам `xtypes` не правился).

- **Заменено (0 новых)**: `Point { x, y: i32 }` / `Size { w, h: i32 }` мигрированы в wave2 (`pub use xtypes::{Point, Size};`, локальный `impl new` удалён там же). В wave2C перепроверено: локальных определений `Point`/`Size`/`Rect` и inherent-impl на них в файле нет; вызовов канонных `ZERO`/`scale`/`scale_with`/`add`/`sub`/`AddAssign`/`SubAssign`/`add_vertical`/`add_horizontal`/`is_inside`/`set`/`set_size`/`set_coord` (Point/Size/Rect) в файле нет — менять места вызова не требуется. Rect в файле отсутствует — мигрировать нечего. `set_coord(x,y)`/`set_size(w,h)` на `MenuAction`/`MenuBaseWindow` — свои методы GUI-классов (аргументы `i32`), не `Rect::set_coord(Point)` канона, не тронуты.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup-W3-B157 cargo test`): `test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`). Baseline (wave2) — тот же счётчик 10.

## FULL MENU (2026-12-19)

Аудит против `controls/MessageBox.cpp/.h`: REAL `CMenuMessageBox` (ctor INACTIVE, _Init prompt-bg + CENTER label, SetMessage). Стаб/dedup: локальные `MenuBaseWindow/MenuAction/MenuBackgroundBitmap` подмножества.

Изменений нет (аудит-only): диалоги главного меню — `CMenuYesNoMessageBox` (отдельный порт, в W3-B190 dedup-тип с on_positive/bAutoHide).

Тесты: `10 passed; 0 failed; 0 ignored` (baseline, `CARGO_TARGET_DIR=/tmp/opencode/rt-b157menu2 cargo test`).

Спека для W3-B127: YesNo — отдельный юнит; MessageBox dedup свести с каноном. Для W2-B019: не нужен.
