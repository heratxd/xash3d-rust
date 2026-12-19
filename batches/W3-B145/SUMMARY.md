# W3-B145 — xash3d/mainui/WindowSystem.cpp (345) + WindowSystem.h (61)

Порт `CWindowStack`: стек меню-окон главного/клиентского меню. Логика
`Add`/`Remove`/`Update`/`VidInit` перенесена дословно, включая квирки
(ниже). Зависимостей ноль; движок и `CMenuBaseWindow` — локальные трейты.

## API (done, REAL)

`src/lib.rs`:

- `WindowStack<W: MenuWindow>` — `CWindowStack` (`WindowSystem.h:24-59`):
  - `new()` / `new_main_menu()` — обычный стек / `uiStatic.menu`
    (`this == &uiStatic.menu` -> поле `is_main_menu: bool`);
  - `current()` (`Current`, `None` вместо `NULL`), `is_active()`
    (`IsActive`), `count()` (`Count`), `clean()` (`Clean`);
  - `add(menu, env, ui)` (`Add`, стр. 229-263): ранний return на
    `menu == Current()`; `root -> root` даёт старому окну `ANIM_OUT`;
    окно уже в стеке — только перестановка `active` + снять `QMF_CLOSING`;
    иначе push в хвост. Main-menu хак: `firstDraw=1`,
    `enterSound = time + 0.15`, `KEY_SetDest(KEY_MENU)`;
  - `remove(menu, env, ui)` (`Remove`, стр. 265-316): окно не удаляется,
    ставится `QMF_CLOSING`, активным становится верхнее не-закрывающееся
    (root -> root даёт `ANIM_IN`); если стек пуст/содержит минимум
    (main — 1) — `UI_CloseMenu()` при `CL_IsActive()` иначе
    `KEY_SetDest(KEY_CONSOLE)`; demos-хак (`ClientCmd(FALSE, "demos\n")`
    при совпадении глубины) сохранён; `Con_DPrintf` при отсутствующем
    окне — без прерывания выполнения, как в C++;
  - `is_visible(menu)` (`IsVisible`, стр. 61-74): current видимо всегда,
    иначе — не `QMF_HIDDEN` и есть в стеке;
  - `vid_init(called_once)` (`VidInit`, стр. 21-59): курсоры сохраняются
    только при `calledOnce` и `0 < cursor < count` / `0 < cursorPrev <
    count`, после `VidInit+Reload` восстанавливаются `SetCursor(prev,
    false)` затем `SetCursor(cur, false)`;
  - `update(env)` (`Update`, стр. 76-227): think всем окнам в обратном
    порядке; draw-list собирается от активного вниз — анимируемые всегда,
    закрывающиеся помечаются на снос и чистятся, `QMF_HIDDEN`
    пропускаются, maximized останавливает поиск ниже себя, целиком
    покрытое уже нарисованным окном (`Rect::is_inside`) пропускается;
    затем физический снос закрывающихся и отрисовка в обратном порядке
    с обеими ветками анимации (`> ANIM_OUT` на своём ходу, `== ANIM_OUT`
    на ходу окна ниже); опциональная отладочная печать стека
    (`ui_show_window_stack`): заголовок + строки `+`/`-`, цвета
    белый/зелёный активный/красный закрывающийся, root без отступа;
  - события: `key_up_event`/`key_down_event`/`char_event`/`mouse_event`/
    `input_method_resized` — форвард только в `Current()`, последний
    шлёт `QM_IMRESIZED` элементу под курсором;
  - экстра-геттеры (в C++ поля приватны): `active_index()`, `windows()`,
    `is_main_menu()`.
- `trait MenuWindow` (dedup) — поверхность `CMenuBaseWindow` +
  наследников, дёргаемая отсюда: `i_flags(_mut)`, `transition(_mut)`,
  `enable_transition`/`disable_transition` (дефолты как в
  `BaseWindow.h:65`/`BaseWindow.cpp:182`), `sz_name`, `is_root`
  (дефолт `false`), `is_maximized`, `render_position/size`,
  `vid_init`, `reload`, `get/set_cursor(_prev)`, `item_count`,
  `think`, `draw`, `draw_animation`, `key_up/key_down/char_event/
  mouse_move`, `item_at_cursor -> Option<&mut dyn MenuItem>`;
  `WindowRef<W> = Rc<RefCell<W>>` вместо `CMenuBaseWindow*`.
- `trait MenuItem::event` (dedup) — `_Event(int)` элемента под курсором.
- `trait WindowSystemEnv` (dedup) + `NoopEnv`: `time` (`gpGlobals->time`),
  `key_set_dest` (`EngFuncs::KEY_SetDest`), `client_is_active`
  (`CL_IsActive`), `close_menu` (`UI_CloseMenu`), `client_cmd`
  (`EngFuncs::ClientCmd`), `con_dprintf` (`Con_DPrintf`),
  `show_window_stack` (cvar `ui_show_window_stack`), `con_nx_printf`
  (`Con_NXPrintf` с полями `con_nprint_t`);
  `UiStaticSlice` (dedup-срез `uiStatic`): `first_draw`, `enter_sound`,
  `demos_played`, `old_menu_depth`.
- Типы (dedup, из `Primitive.h`/`EventSystem.h`/`BaseWindow.h`):
  `Point`, `Size`, `Rect` (+ `is_inside`), `QMF_CLOSING` (1<<29),
  `QMF_HIDDEN` (1<<31), `QM_IMRESIZED` (6), `KeyDest`
  (Console/Game/Menu), `Animation` (AnimNo/AnimOut/AnimIn, порядок
  значим для `> ANIM_OUT`).

## STUB

- Тела самих окон (`draw`, `think`, `draw_animation`, `is_maximized`,
  курсоры...) здесь не реализованы — это трейт `MenuWindow`;
  в тестах их играет локальный `MockWindow`.
- `NoopEnv` — пустое окружение (только логика стека); реальный движок
  не подключён.
- `enable_transition` по умолчанию ставит только тип; в оригинале ещё
  `m_iTransitionStartTime = uiStatic.realTime` — делать в реализации окна.

## NEEDS

- Интегратор: реализовать `MenuWindow` для настоящего `CMenuBaseWindow`
  (привязка к `ItemsHolder`/`BaseItem`), `WindowSystemEnv` поверх
  `EngFuncs`/`gpGlobals`/`Con_NXPrintf`/cvar `ui_show_window_stack`,
  `UiStaticSlice` слить с настоящим `uiStatic`; dedup-типы
  `Point`/`Size`/`Rect`/`KeyDest`/флаги заменить общими
  (канонические — в `Primitive.h`).
- `CUtlLinkedList` имеет стабильные id элементов, здесь — позиции в
  `Vec`: при сносе в `update` `active` сдвигается на число удалённых
  ниже него (эквивалент по `current()`); если интегратор захочет
  внешние стабильные id — заменить модель хранения.
- В C++ `Update` разыменовывает `Current()` без проверки (при непустом
  стеке `active` валиден по инварианту `Add`/`Remove`); здесь — мягкий
  `return` при `None`.
- Тесты (PASS 1): файлы только записаны, `cargo test` не запускался —
  проверка на стороне оркестратора. Тестов 21: пустой стек/clean, add
  (append/closing/ребилд active/квирк `Add(Current())`), root->root
  `ANIM_OUT`, main-menu хак (только main-стек), remove (closing+ANIM_IN,
  последний в main: close vs console, not-in-stack лог, demos-хак),
  is_visible (все ветки), vid_init (restore при calledOnce/валидных,
  без restore при false и при cursor==0), update (maximized current,
  region-test, maximized middle, closing-sweep со сдвигом active,
  hidden vs transition, анимации IN/OUT по одному разу, debug-печать),
  форвард событий только в current, `QM_IMRESIZED`, `Rect::is_inside`.

## FIX PASS (2026-12-12): 19 passed / 2 failed -> 21 passed / 0 failed

Суд по C++ (`xash3d/mainui/WindowSystem.cpp`): реализация не виновата,
чинил только тестовый мок. Прод-`update` дословно повторяет оригинал:
сборка draw-list — `transition` раньше `QMF_CLOSING`/`QMF_HIDDEN`
(стр. 96-112); отрисовка задом наперёд — `> ANIM_OUT` на своём ходу,
`AnimNo` -> `Draw`, окно `ANIM_OUT` анимируется на ходу предыдущего
окна draw-list (стр. 158-181).

Падали `update_hidden_skipped_transition_drawn` (left 1, right 0 на
`count("draw")` у AnimOut-окна) и
`update_animation_in_finishes_and_draws_out_animates_once` (left 2,
right 1 на `count("draw")` у AnimIn-окна): мок считал записи лога по
префиксу, поэтому `"draw"` матчил и `"draw_animation"` — AnimIn-окно
давало 1+1=2, AnimOut-окно давало 1 вместо 0. Фикс: `MockWindow::count`
теперь считает точное совпадение или префикс с `:` (параметризованные
`set_cursor:...` сохранены), прод-код не тронут.

```
test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
   Doc-tests w3_b145
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## DEDUP wave2

Канон: `xash3d-rs/xtypes` (`Point{x:i32,y:i32}`, `Size{w,h}`, `Rect{pt,sz}`); зависимость `xtypes = { path = "../../xash3d-rs/xtypes" }` добавлена в `Cargo.toml`. `xtypes` и фасад не тронуты.

- **Заменено (2)**: `Point`, `Size` — локальные `pub struct` + impl с единственным методом `new()` (идентичен каноническому) удалены, заменены на `pub use xtypes::{Point, Size};`.
- **Оставлено локально (1)**:
  - `Rect { pt, sz }` — kept-local: has inherent impls `new(pt, sz)` (у канона это `from_point_size(pt, sz)`, а `new` — `(x, y, w, h)`) и `is_inside(&Rect)` (нужен region-тесту в `Update`). Поля локального `Rect` теперь используют импортированные `xtypes::{Point, Size}`.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup-W3-B145 cargo test`): `test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`).

## DEDUP wave2-retry

Канон: `xash3d-rs/xtypes` (`Point{x:i32,y:i32}`, `Size{w,h}` — заменены в wave2; `Rect{pt,sz}` — в этом проходе).

- **Заменено (1)**: `Rect` — локальное определение удалено, `pub use xtypes::{Point, Rect, Size};`.
- **Оставлено локально (0 типов, 1 хелпер)**: `pub fn rect_contains(outer: &Rect, inner: &Rect) -> bool` — бывший `Rect::is_inside(&Rect)` (`Primitive.h:201-212`, wrapping-арифметика и включительные границы сохранены дословно); у канона `Rect::is_inside` принимает `Point`.
- **Смаплено на канон**: `Rect::new(pt, sz)` -> `Rect::from_point_size(pt, sz)` (6 мест: 2 внутренних + 4 в тесте `rect_is_inside_contains_inclusive`); `x.is_inside(&y)` -> `rect_contains(&x, &y)` (1 внутренний вызов + 4 assert'а теста).
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup-W3-B145 cargo test`): `test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`).

## MAINUI MENU (2026-12-19, аудит)

Аудит против `WindowSystem.cpp/.h`: REAL логика стека CWindowStack
(Add/Remove/Update/VidInit с квирками анимаций). Заглушки: тела окон —
трейт `MenuWindow` (в тестах MockWindow), `NoopEnv` без движка.
Интегратор: реализовать `MenuWindow` для настоящего `CMenuBaseWindow`
(ItemsHolder B156 — вне scope; фасад B127 использует свой SimpleWindowStack
до неё, свести к этому при интеграции).
Тесты: `21 passed; 0 failed; 0 ignored` (baseline).

