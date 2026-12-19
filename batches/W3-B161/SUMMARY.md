# W3-B161 — порт `xash3d/mainui/controls/ScrollView.cpp` (164) + `ScrollView.h` (34)

Standalone-крейт `w3_b161`, edition 2021, ноль зависимостей. Только `batches/W3-B161/` (PASS 1: `cargo test` не запускался — центральный прогон у оркестратора).

## API (реализовано реально)

- `ScrollView<I: ScrollItem = BaseItemCore>` (порт `CMenuScrollView`):
  - `new()/Default` — дефолты базы (`pos/size=0`, stroke off/width 0) + `holding_mouse1=false`, как ctor C++.
  - `vid_init(host)` / алиас `VidInit` — полный порядок оригинала: `colorStroke.SetDefault(input_fg)` → базовый VidInit (свой CalcPosition/CalcSizes + `VidInit` каждого пункта со СТАРЫМ `m_iPos`) → `i_max=0; i_pos=0` → сумма `Σ (item.pos.y + item.size.h)` по ЛОГИЧЕСКИМ pos/size → `disable_scrolling = i_max < size.h` (логическая высота, строгое `<`) → `i_max = (i_max as f32 * scale_x) as i32` (verbatim `scaleX` на вертикаль).
  - `key_down(host, key)` / `KeyDown` — колесо/стрелки ∓20, PgUp/PgDn ∓100, `K_MOUSE1` — пустой case как в C++ (тело закомментировано); кламп `bound(0, new_pos, i_max - sc_size.h)`; при изменении: пересчёт пунктов (`vid_init` каждого по новому offset) + `holder_mouse_move(cursor)`; результат всегда `holder_key_down(key)`. При `disable_scrolling` — только holder.
  - `mouse_move(host, x, y)` / `MouseMove` — делегация holder'у.
  - `get_position_offset()` / `GetPositionOffset` — `Point(0, -i_pos) + sc_pos` (база ItemsHolder возвращает `m_scPos`).
  - `is_rect_visible(pt, sz)` — пересечение с `sc_pos/sc_size` по осям, `isrange` включительно с обеих сторон (verbatim).
  - `draw(host)` / `Draw` — захват/отпускание `KEY_IsDown(K_MOUSE1)` (holding-точка при захвате), drag: `new_pos -= (cursor_y - holding_point.y)/2` (деление к нулю), тот же bound, пересчёт без mouse-refresh, `holding_point` обновляется всегда внутри drag-ветки; stroke через `draw_rectangle_ext` при `b_draw_stroke`; расстановка/снятие `QMF_HIDDENBYPARENT` + счётчики drawn/skipped; `con_nprintf(drawn, skipped)`; `push_scissor` → отрисовка видимых пунктов (holder пропускает hidden) → `pop_scissor`.
  - Аксессоры: логические/render pos/size, флаги, stroke, пункты (`add_item/items/items_mut/item_count`), `scroll_pos/scroll_max/scrolling_disabled/holding_mouse1/holding_point`, сохранённые неиспользуемые поля скроллбара (`scroll_bar_position/size/scroll_bar_sliding` + сеттеры), `set_coord/set_size/set_rect`, `set_parent_offset`.
- `trait ScrollItem` + конкретный `BaseItemCore` (dedup-минимум `CMenuBaseItem`): `CalcPosition`/`CalcSizes` из `BaseItem.cpp` один в один — масштаб/`QMF_DISABLESCAILING`, negative-wrap от render-размера родителя (или экрана для absolute), `+= parent_offset` только не-absolute, negative-size wrap от `render_pos` после offset. `draw_count`/`vid_init_count` — spy-счётчики.
- `trait ScrollViewHost` (dedup-шов движка+ItemsHolder): курсор, `scale_x/scale_y`, `screen_size`, `input_fg_color`, `is_key_down`, `draw_rectangle_ext`, `push/pop_scissor`, `con_nprintf`, `holder_key_down` (default `false`), `holder_mouse_move` (default `true`) — всё параметрами вызывающих методов.
- `SimpleHost` — готовый стаб-хост: поля `uiStatic`, `mouse1_down`, настраиваемые holder-результаты, запись вызовов (`rect_calls/scissor_pushes/scissor_pops/nprintf_calls/holder_*_calls/events` в порядке rect→nprintf→push→pop).
- Типы/хелперы (dedup): `Point{x,y}`, `Size{w,h}` (+`scale_with/Scale`, Add/Sub), `bound/isrange` (семантика макросов, включая `min>max`), `CalcContext`, константы ключей `K_UPARROW=128/K_DOWNARROW=129/K_PGDN=149/K_PGUP=150/K_MWHEELDOWN=239/K_MWHEELUP=240/K_MOUSE1=241`, `QMF_DISABLESCAILING=1<<13`, `QMF_HIDDENBYPARENT=1<<30`, `Color=u32` + `UI_INPUT_FG_COLOR_DEFAULT=0xFF555555`.

## Stub / нет в оригинале

- Поля скроллбара `m_scScrollBarPos/m_scScrollBarSize/m_bScrollBarSliding` — в C++ только объявлены, нигде не читаются/пишутся (отрисовки скроллбара нет): сохранены полями с аксессорами, логики нет — как в оригинале.
- `SimpleHost` — не движок, а записывающий стаб (отрисовка rect/scissor — на стороне интегратора).
- Leaf-`draw()` конкретного пункта — в `BaseItemCore` только счётчик (конкретные контролы вне этого порта).
- Свои поля ScrollView в C++ не инициализируются ctor'ом (живут до первого `VidInit`); здесь — нули/`false`, расхождение только до первого `vid_init`.

## NEEDS (dedup / интегратору)

- **Dedup типы**: `Point/Size` (канонический `Primitive.h`, батч W3-B140: там `Size==` багнутый — сравнивает только `w`; здесь `PartialEq` выведен корректно, на скролл не влияет), `bound/isrange`, `QMF_*`, коды клавиш (`keydefs.h`), `Color`/`CColor::SetDefault` (`Color.h`), `uiStatic` (`BaseMenu.h`: cursor/scaleX/scaleY), `ScreenWidth/ScreenHeight`.
- **Base-классы**: настоящий `CMenuBaseItem` (CalcPosition/CalcSizes при слиянии — заменить `BaseItemCore`, не дублировать) и `CMenuItemsHolder` (навигация курсора в `KeyDown`/`MouseMove`, `Draw` с пропуском `QMF_HIDDENBYPARENT`, `GetPositionOffset=m_scPos`, `VidInitItems`) — сейчас швы `ScrollViewHost::holder_*`; собственный CalcPosition вью упрощён до «без родителя» (`parent_offset` сеттером): цепочку `m_pParent` (окно→вью, absolute-разметка, negative-wrap от родителя вью) интегратор прокидывает через `parent_offset`/`screen_size`.
- **Движок**: `EngFuncs::KEY_IsDown`, `UI_DrawRectangleExt`, `UI::Scissor::Push/PopScissor` (`Scissor.h`/`Scissor.cpp`), `Con_NPrintf` — за трейтом `ScrollViewHost`.
- **Цвета пунктов**: `CMenuBaseItem::VidInit` ставит также `colorBase/colorFocus/colorStroke` пункта (`uiPromptTextColor` и т.д.) — на скролл- математику не влияет, в `BaseItemCore::vid_init` опущено.
- **Quirks verbatim (не «чинить» без решения)**: `i_max *= scaleX`; disable по логической `size.h` строгим `<`; сброс `i_pos` после базового VidInit (stale render пунктов); `bound` при `i_max - sc_size.h < 0` даёт отрицательный `i_pos`; пустой `K_MOUSE1` в KeyDown; `holding_point` не обновляется при disabled-scrolling drag-ветке; overscrolling — TODO оригинала, не реализован (в C++ тоже нет).
- Rust-отличия: деление `scale`/`/2` — к нулю как в C++; `(i_max as f32 * scale_x) as i32` — усечение как `(int)(...)` в C++ (`m_iMax *= uiStatic.scaleX` с `int` LHS); деление на 0 и NaN-масштаб в C++ — UB, в Rust насыщение `as i32`.

## Тесты (в `src/lib.rs`, 18 шт.)

VidInit-математика (scaleX на вертикаль, render пунктов), disable strict-`<` по логической высоте, offset, шаги/кламп KeyDown + holder-passthrough + mouse-refresh, disabled-ветка, quirk сброса `i_pos` после base-VidInit, bound-quirk при отрицательном max, `IsRectVisible` на границах, negative-wrap/disable-scaling/absolute пунктов, drag (захват, ∓, усечение /2 на нечётной отрицательной дельте, отпускание), drag при disabled, Draw (флаги/счётчики/stroke/scissor/nprintf-порядок/пропуск hidden), Draw без stroke, делегация MouseMove, generic `ScrollItem`-spy, поля скроллбара, примитивы bound/isrange.

## FIX PASS W3-B161 — E0283 (ScrollView<_>)

- Было: `cargo test` — 2× E0283 `type annotations needed for ScrollView<_>` в `src/lib.rs` (тесты `is_rect_visible_overlap_inclusive_edges`, `scrollbar_fields_preserved_unused`): `ScrollView::new()` без пунктов/потребителя типа `I` — дефолт `= BaseItemCore` в вывод типа не подставляется.
- Фикс (минимальный turbofish, семантика та же — `BaseItemCore` и есть дефолт): в обоих местах `ScrollView::new()` → `ScrollView::<BaseItemCore>::new()`. Остальные 11 вызовов не тронуты (тип выводится через `add_item`/`ScrollView<SpyItem>`).
- Стало: `cargo test` GREEN — 18 passed, 0 failed, 0 ignored (doc-tests 0). Изменены только `src/lib.rs` (2 строки) и этот файл.

## DEDUP wave2

Канон: `xash3d-rs/xtypes` (сам `xtypes` не правился; зависимость в этот батч НЕ добавлялась — мигрировать нечего, неиспользуемая dep не нужна).

- **Заменено (0)**: ничего — по правилу волны при наличии inherent-impl локальные типы оставлены как есть.
- **Оставлено локально (2)**: `Point { x, y: i32 }` и `Size { w, h: i32 }` — поверх них inherent `scale_with`/`Scale` и операторы (`Add`/`Sub`/`AddAssign`/`SubAssign<Point>`, `Add`/`Sub<Size>`); на чужом типе `xtypes` такие impl невозможны (orphan rule), а в каноне этих методов нет. Поля совпадают с каноном — при появлении `scale_with`/операторов в `xtypes` миграция станет механической.
- **Rect**: в файле отсутствует — мигрировать нечего.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup2-W3-B161 cargo test`): `test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`). Код не менялся, счётчик = baseline.

## DEDUP wave2C

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml` в этой волне; сам `xtypes` не правился).

- **Заменено (2)**: `Point { x, y: i32 }`, `Size { w, h: i32 }` — локальные определения удалены, `pub use xtypes::{Point, Size};` (публичные имена сохранены). В wave2 батч был оставлен локально именно из-за inherent-impl поверх полей; теперь канон их покрывает, поэтому локальные `impl` удалены: `new` (канонический `const fn` — суперсет), `scale_with(&self, ...)` (канонический alias `scale_with(self, ...)`; `scale_with == scale`, `Point`/`Size` — `Copy`, вызовы на полях `pos`/`size` в `vid_init`/`calc_*` не меняются), `Add`/`Sub<Point>`, `AddAssign`/`SubAssign<Point>`, `Add`/`Sub<Size>` (канон даёт также `AddAssign`/`SubAssign<Size>` — суперсет, локально их не было). CamelCase-алиас `Scale` в каноне отсутствует — удалён вместе с impl; вызовов `.Scale(` в файле не было. Derived `Eq` канона корректен (баг `Primitive.h:171` не воспроизводится, как и в локальной копии). Заодно удалён ставший ненужным `use std::ops::{Add, AddAssign, Sub, SubAssign};` (операторный синтаксис импорта не требует). Доступы к полям `Point.x/y`, `Size.w/h` без изменений.
- **Rect**: в файле отсутствует — мигрировать нечего.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup-W3-B161 cargo test`): `test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`). Baseline до миграции — тот же счётчик 18.
