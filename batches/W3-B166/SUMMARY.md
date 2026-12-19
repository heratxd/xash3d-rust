# W3-B166 — TabView.cpp/TabView.h -> Rust

Источник: `xash3d/mainui/controls/TabView.cpp` (110 стр.) + `TabView.h` (48 стр.)
Crate: `batches/W3-B166/` (`w3_b166`, edition 2021, zero deps, `src/lib.rs`).
Пас 1: только файлы; центральный `cargo test` — за оркестратором.

## DONE (реальная логика, не стабы)

- `CMenuTabView::new/Default` — ctor C++ дословно (порядок базы включён):
  `m_bWrapCursor=true`, `SetCharSize(QM_BOLDFONT)` (font=4, charSize=26),
  `eTextAlignment=QM_CENTER` (поверх дефолта базы `QM_TOPLEFT`);
  холдер: `m_iCursor=0`, `m_iCursorPrev=0`, `m_bInit=false`.
- `set_char_size(fs)` — дословный `CMenuBaseItem::SetCharSize`
  (BaseItem.cpp:100-121): `font = fs+1`, charSize 26/20/40 по размеру.
- `get_position_offset` — `m_scPos` + `y += (int)(m_scChSize * 1.5f)`
  (float-сложение с усечением, как `int += float` в C++).
- `vid_init(engine)` — полная логика `CMenuTabView::VidInit` в исходном
  порядке: `CalcPosition(); CalcSizes(); _VidInit(); VidInitItems();`
  (НЕ порядок `CMenuItemsHolder::VidInit`), затем
  `m_szTab.w = m_scSize.w / Count` (int-деление), `m_szTab.h = (int)(m_scChSize*1.5f)`.
- `vid_init_items(engine)` — дословный `CMenuItemsHolder::VidInitItems`
  (проход `VidInit()` по айтемам).
- `draw_tab` (private в C++) — полная логика: дефолт текст
  `uiInputTextColor`/заливка `uiColorBlack`; `selected && !highlighted`
  -> `uiInputBgColor`/`uiInputFgColor`; `highlighted` -> текст
  `uiPromptFocusColor` при чёрной заливке; `QMF_DROPSHADOW` ->
  `ETF_SHADOW`; сепаратор справа (кроме последнего таба):
  `x=pt.x+tab.w, y=pt.y-outline, w=outline, h=tab.h+2*outline`, цвет `uiColorHelp`.
- `draw(engine, ui)` — полная логика `Draw`: рамка `UI_DrawRectangle`
  первой; табы слева направо (`isEnd`/`isHighlighted=UI_CursorInRect`/
  `isSelected=i==m_iCursor`); линия `outline` во всю ширину под табами;
  заливка контента чёрным; контент айтема под курсором между
  `PushScissor`/`PopScissor`. Вне-диапазонный курсор — без ножниц/контента.
  Content-offset/size — float `*1.5f` с усечением, как в C++.
- `set_tab_name(idx, name)` — inline из хедера: невалидный индекс = no-op.
- `add_tab_item(item, name)` — `AddItem` + `SetTabName(count-1, name)`.
- `add_item(item)` — дословный `CMenuItemsHolder::AddItem`
  (ItemsHolder.cpp:508-515) минус бэкпоинтер: чистка
  `QMF_HASMOUSEFOCUS|QMF_HIDDENBYPARENT` + `Init()` айтема.
- Аксессоры холдера из ItemsHolder.h: `item_count`, `get_cursor`,
  `get_cursor_prev`, `was_init`, `get_item_by_index` (`None` = NULL).
- C++-имена продублированы алиасами: `VidInit`, `Draw`,
  `GetPositionOffset`, `SetTabName`, `AddTabItem`, `AddItem`.

## STUB / dedup (локальные минимальные типы, помечены в коде)

- `Point`, `Size`, `HFont`, `EFontSizes`, `UI_*_CHAR_HEIGHT`, константы
  `QMF_*`/`ETF_*`, дефолты цветов — каноника в соседних батчах
  (Primitive.h=W3-B140, FontRenderer.h, BaseMenu.h/cpp). NB: `Size`
  здесь с честным `PartialEq` (канон W3-B140 повторяет баг `==` только по `w`).
- Поля баз `CMenuBaseItem`/`CMenuItemsHolder` лежат плоско в
  `CMenuTabView` (только реально используемые в TabView.cpp +
  холдер-поля, нужные интегратору).
- `trait TabItem` — минимальное подмножество `CMenuBaseItem`:
  `sz_name`/`set_sz_name`, `flags_mut`, `init`/`vid_init` (дефолт пустой
  = BaseItem.cpp), `draw`. Владеет `Box<dyn TabItem>` вместо
  `CUtlVector<CMenuBaseItem*>`.
- `trait TabViewEngine` — движок+база: `UI_FillRect` (обе перегрузки),
  `UI_DrawString`, `UI_DrawRectangle`, `UI_CursorInRect`,
  `UI::Scissor::Push/PopScissor`, `calc_position`/`calc_sizes`
  (`CMenuBaseItem`, нужен родитель+`uiStatic`+экран), `_vid_init`
  (хук холдера, дефолт пустой как в C++). Реального рендера нет —
  интеграция оркестратора.
- Глобалы — `UiGlobals` параметром: `outline_width` (=`UI_OUTLINE_WIDTH`,
  дефолт 4 из BaseMenu.cpp:1099) и 6 цветов с дефолтами BaseMenu.cpp:68-77.

## NEEDS

1. **Квирк сохранён**: `vid_init` при 0 айтемов делит на `Count()==0`
   (C++ UB/SIGFPE, Rust panic). Интегратор обязан добавлять табы до
   `VidInit` (как в оригиналах меню) либо чинить осознанно - тогда же
   убрать `#[should_panic]` тест.
2. **Бэкпоинтер родителя не хранится**: `AddItem` в C++ ставит
   `item.m_pParent = this`; владение `Box` делает это ненужным внутри
   TabView, но айтемы, читающие `Parent()` (напр. `CalcPosition`
   относительных детей), при интеграции должны получать родителя
   другим путём (канон `CMenuItemsHolder` решит).
3. `szName: const char*` -> `String` (пустая = NULL-ish); NULL-имя таба
   `UI_DrawString` в C++ не определено — интегратор следит за непустыми.
4. Курсор: в крейте `m_i_cursor` — публичное поле; настоящий
   `SetCursor`/`AdjustCursor`/`CursorMoved` (+фокусы/`_Event`) живут в
   батче `ItemsHolder` — при dedup заменить прямой доступ на вызовы базы.
5. `QM_DEFAULTFONT=0` — не-`CLIENT_DLL` вариант; при `CLIENT_DLL` сдвиг
   enum на 1 (FontRenderer.h:34-38) — выбор за интегратором.
6. `UI_BIG_CHAR_HEIGHT=40` — не-`CS16CLIENT` вариант (иначе 50).
7. При dedup: `calc_position`/`calc_sizes`/`_vid_init` трейта и сам
   `TabViewEngine` заменить каноническими `CMenuBaseItem`/
   `CMenuItemsHolder`/движковым слоем соседних батчей.

## Тесты (в `src/lib.rs`, `#[cfg(test)]`)

14 тестов с MockEngine (лог вызовов) + TestItem: ctor-дефолты,
`set_char_size` по размерам, `get_position_offset` (чёт/нечёт 1.5f),
`vid_init` порядок+`m_szTab`, panic при 0 айтемов,
`set_tab_name` valid/invalid, `add_tab_item`/`add_item` (имя последнего,
чистка флагов), `draw_tab` цвета (selected/highlighted/plain,
selected+highlighted), сепараторы+DROPSHADOW, контент
(линия<фон, scissor вокруг только выбранного), курсор вне диапазона,
float-усечение content-offset/size, дефолты `UiGlobals`.

## DEDUP wave2D

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml`; сам `xtypes` не правился).

- **Заменено (2)**: `Point { x, y: i32 }`, `Size { w, h: i32 }` — локальные определения и `impl new` удалены, `pub use xtypes::{Point, Size};` (канон тождествен по полям/`new`). Derived `Eq`/`Hash` канона честные по обоим полям — баг `Primitive.h:171` (`Size ==` только по `w`) не воспроизводится, как и в локальной копии.
- **Kept (0)**: ничего сверх канона не оставлено. **Rect**: в файле отсутствует — мигрировать нечего.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup-W3-B166 cargo test`): `test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`). Baseline до миграции — тот же счётчик 14.
