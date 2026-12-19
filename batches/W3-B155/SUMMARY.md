# W3-B155 — Framework.cpp (161) + Framework.h (57)

Оригинал: `xash3d/mainui/controls/Framework.{cpp,h}` — `CMenuFramework`,
базовое полноэкранное корневое (WON-style) окно меню, наследник
`CMenuBaseWindow`. Крейт: `batches/W3-B155/`, пакет `w3_b155`,
edition 2021, ZERO deps, только `src/lib.rs` (+ этот SUMMARY).

## Сделано (done) — реальная логика оригинала

| API | Оригинал | Что портировано |
|---|---|---|
| `MenuFramework::new/with_name/with_name_opt` | h:32, cpp 18-22 | имя по умолчанию `"Unnamed Framework"`, `btns_num = 0`, кнопки = пустой массив индексов (`memset`) |
| `Drop for MenuFramework` | cpp 24-32 | для каждой кнопки RemoveItem + удаление, в обратном порядке индексов |
| `show(pic, base)` | cpp 34-38 | `RootChanged(true)` строго перед `Base::Show` |
| `draw(ui, eng, base)` | cpp 40-75 | `Base::Draw`; статики `statusFadeTime`/`lastItem` (thread_local, lastItem = id item'а); смена item'а → `m_iLastFocusTime = realTime`, `statusFadeTime = realTime`; статус-текст: alpha `bound(0, ((rt-fade)-100)*0.01, 1)`, цвет `uiColorHelp` через `unpack_rgb`, `x = (ScreenWidth-len)*0.5`, `y = yOffset + 720*scaleY`; нет статуса/нет item'а → `statusFadeTime = realTime` |
| `hide(pic, base)` | cpp 77-85 | `Base::Hide`, затем при root-текущем в стеке `RootChanged(false)` |
| `init(ui, base)` | cpp 87-94 | сначала база, потом `pos=(xOffset,yOffset)`, `size=(width,768)` |
| `vid_init(ui, base)` | cpp 96-103 | **наоборот**: pos/size сначала, потом база |
| `is_root()` | h:40 | всегда `true` |
| `add_button(...)` (EDefaultBtns) | h:42-43, cpp 105-125 | переполнение 16 → `HostErrorSink::host_error("Too many pic buttons in framework!")` + `None` (cpp NULL); иначе SetNameAndStatus, SetPicture, `iFlags |= flags`, onReleased, `SetCoord(72, 230+n*50)`, AddItem, `m_apBtns[n++]` |
| `add_button_with_path(...)` | h:45-46, cpp 127-147 | то же с картинкой по пути |
| `draw_animation(pic, base)` | cpp 150-160 | результат базы; без `CS16CLIENT`, т.к. `IsRoot()` всегда true → `DrawTitleAnim(eTransitionType)` (константа `CS16CLIENT=false`) |
| поле `banner: MenuBannerBitmap` | h:50 | dedup-минималка из Bitmap.h: ctor rect `(72,72,736,128)`, `QMF_INACTIVE`, `QM_DRAWADDITIVE`; пустые оверрайды SetInactive/ToggleInactive |

Вспомогательно (нужно для faithful Draw/AddButton, dedup): `Point`/`Size`,
`UiStaticSnapshot` (срез `uiStatic_t`+`uiColorHelp`+`ScreenWidth`),
`EDefaultBtns` целиком (71 вариант, `PC_BUTTONCOUNT = 71`),
`EAnimation`, `MenuBaseItem` (SetNameAndStatus/SetCoord/поля),
`PicButton` с ctor PicButton.cpp:31-55 (`QMF_DROPSHADOW`, `-512`,
240x40, `bEnableTransitions`), `item_at_cursor*` с семантикой
ItemsHolder.cpp:397-407 (вне диапазона/`QMF_INACTIVE` → None),
`status_alpha`, `unpack_rgb`, `bound_f32`, `add_generic_item`,
алиасы `CMenuFramework/CMenuPicButton/CMenuBaseItem/CMenuBannerBitmap`.

Движок — локальные трейты (dedup): `BaseWindowOps` (Show/Hide/Draw/
Init/VidInit/DrawAnimation + `stack_current_is_root`), `PicButtonStatics`
(`root_changed`, `draw_title_anim`), `EngineDraw`
(`console_string_len`, `draw_set_text_color`, `draw_console_string`),
`HostErrorSink`. Есть заглушечный `DefaultBaseWindowOps` со счётчиками.

Композиция вместо наследования: кнопки одновременно в общем списке
`items` (аналог `m_pItems`) и индексируются `buttons[0..16]`
(аналог `m_apBtns`). Возврат `add_button` — `Option<&mut PicButton>`
(аналог указателя/`NULL`).

Тесты в `#[cfg(test)]` (12): ctor/баннер, обе `AddButton`, переполнение
и текст Host_Error, порядок Show/Hide и условие root, Init/VidInit,
DrawAnimation-override, Draw (fade 0→0.5→1.0, центровка, цвет, без
статуса/курсора), inactive-курсор, alpha/unpack/EDefaultBtns, Drop.

## Stub (реализовано как заглушка, не оригинал)

- `DefaultBaseWindowOps` — счётчики вместо настоящего
  `CMenuBaseWindow`/`CMenuItemsHolder` (Draw/Init/VidInit/стек окон).
- `EventCallback` — `Option<Box<dyn FnMut()>>` вместо `CEventCallback`
  из EventSystem.h; в Framework колбэк только присваивается.
- `PicButton::set_picture_*` — хранит id/путь; загрузки `hPic`
  (`uiStatic.buttonsPics[]` / `PIC_Load`) нет.
- `set_cursor` — только присваивание, без нотификаций фокуса
  `SetCursor` из ItemsHolder.
- `MenuBannerBitmap` — только ctor-состояние и пустые оверрайды;
  Draw/VidInit баннера не портированы (это Bitmap.cpp).

## NEEDS

- При интеграции mainui заменить dedup-типы общими: `Point`/`Size`/
  `QMF_*`/`bound`/`UnpackRGB` (Primitive.h/Utils.h), `uiStatic_t`+
  `uiColorHelp` (BaseMenu.h), `EDefaultBtns` (BtnsBMPTable.h),
  `EAnimation` (BaseWindow.h), `CMenuBaseItem/CMenuPicButton/
  CMenuBannerBitmap/CEventCallback` (BaseItem.h/PicButton.h/
  Bitmap.h/EventSystem.h), `CMenuBaseWindow`+стек+ItemsHolder
  (BaseWindow.h/ItemsHolder.h), `EngFuncs`/`Host_Error`.
- Подключить загрузку картинок кнопок (`buttonsPics[ID]`, `PIC_Load`)
  и настоящий `CEventCallback` (вызов `operator()(item)`), а также
  `Item::Init()` в `add_generic_item` (AddItem в C++ его зовёт).
- Проверить `ScreenWidth`: в оригинале это глобал движка
  (gpGlobals->scrWidth обёртка), здесь поле снапшота.
- Тесты (PASS 1): файлы только записаны, `cargo test` не запускался —
  проверка на стороне оркестратора.

## FIX PASS W3-B155 — E0499 (cannot borrow mock as mutable more than once)

- Причина: тесты `show_hide_order_and_root_condition` и
  `draw_animation_root_overrides_with_title_anim` передавали один
  `OrderMock` двумя `&mut` аргументами
  (`f.show(&mut mock, &mut mock)` и т.п., 4 места).
- Фикс (только тесты, продакшн-API `show/hide/draw_animation` не тронут):
  pic- и base-мок теперь разные экземпляры `OrderMock` с общим
  `log: Rc<RefCell<Vec<String>>>` (клон Rc). Поля `root`/`title_result`/
  `last_anim` выставлены на соответствующей стороне. Семантика проверок
  порядка вызовов и значений не изменилась.
- Проверка: `cargo test` — 12 passed, 0 failed, 0 ignored
  (doc-tests: 0). GREEN.

## DEDUP wave2

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml`; сам `xtypes` не правился).

- **Заменено (2)**: `Point { x, y: i32 }`, `Size { w, h: i32 }` — локальные определения удалены, `pub use xtypes::{Point, Size};` (публичные имена сохранены). Локальный `impl new` у обоих удалён: канонический `new` тождествен по сигнатуре (`const fn` — суперсет). Доступы к полям `Point.x/y`, `Size.w/h` без изменений (поля канона те же).
- **Rect**: в файле отсутствует (ни определения, ни flat-доступов) — мигрировать нечего.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup2-W3-B155 cargo test`): `test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`). Baseline до миграции — тот же счётчик 12.

## DEDUP wave2C

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` уже в `Cargo.toml` с wave2; сам `xtypes` не правился).

- **Заменено (0 новых)**: `Point { x, y: i32 }` / `Size { w, h: i32 }` мигрированы в wave2 (`pub use xtypes::{Point, Size};`, локальный `impl new` удалён там же). В wave2C перепроверено: локальных определений `Point`/`Size`/`Rect` и inherent-impl на них в файле нет; вызовов канонных `ZERO`/`scale`/`scale_with`/`add`/`sub`/`AddAssign`/`SubAssign`/`add_vertical`/`add_horizontal`/`is_inside`/`set`/`set_size`/`set_coord` (Point/Size/Rect) в файле нет — менять места вызова не требуется. Rect в файле отсутствует — мигрировать нечего. `set_coord(x,y)`/`set_size(w,h)` на `MenuBaseItem` (не `Rect::set_coord(Point)`) — свои методы GUI-класса, не тронуты.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup-W3-B155 cargo test`): `test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`). Baseline (wave2) — тот же счётчик 12.

## FULL MENU (2026-12-19)

Аудит против `controls/Framework.cpp/.h`: REAL `CMenuFramework` (Show RootChanged->Base, Draw status fade/center/yOffset+720*scaleY/uiColorHelp, Hide root-условие, Init/VidInit порядок, AddButton 16-кап+Host_Error, DrawAnimation title-anim). Стабы: `DefaultBaseWindowOps` счётчики вместо BaseWindow/ItemsHolder, `EventCallback=Box<dyn FnMut()>`, PicButton без загрузки hPic.

Изменений нет (аудит-only): W3-B190 `draw_status` повторяет Framework Draw-формулу; root_changed/title_anim при интеграции — статики W3-B158.

Тесты: `12 passed; 0 failed; 0 ignored` (baseline, `CARGO_TARGET_DIR=/tmp/opencode/rt-b155menu2 cargo test`).

Спека для W3-B127: `BaseWindowOps/PicButtonStatics/EngineDraw` поверх `UiBackend`+W3-B150/W3-B156; `UiStaticSnapshot` заполнить (realTime/xOffset/yOffset/scaleX/Y/screen). Для W2-B019: не нужен напрямую.
