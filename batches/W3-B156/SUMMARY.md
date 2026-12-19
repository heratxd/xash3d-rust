# W3-B156 — ItemsHolder.cpp (660) + ItemsHolder.h (105)

Порт `CMenuItemsHolder : public CMenuBaseItem` в Rust: standalone-крейт
`w3_b156`, edition 2021, ноль зависимостей, один `src/lib.rs`.
PASS 1: файлы только записаны, `cargo test` не запускался — центральный прогон у оркестратора.
FIX PASS (2026-12-12): центральный прогон 20 passed / 2 failed → после фикса
сетапа двух тестов 22 passed / 0 failed (`cargo test` GREEN). Прод-код не
менялся: `AddItem` (ItemsHolder.cpp:512) снимает
`QMF_HASMOUSEFOCUS|QMF_HIDDENBYPARENT`, и Rust повторял это верно — тесты
ошибочно ставили эти флаги до `add_item`. Теперь флаги выставляются после
добавления (состояние «получил фокус / скрыт родителем уже после AddItem»):
`mouse_move_invisible_item_with_focus_updates_last_focus`,
`draw_skips_hidden_and_border_clip_rect`.

## API (реальная логика, не стабы)

- `ItemsHolder<I: MenuItem>` — `class CMenuItemsHolder` (h:22). Поля cpp/h:
  `items` (`m_pItems`, h:91), `cursor`/`cursor_prev` (h:88-89, ctor cpp:24 — 0/0),
  `events` (h:94), `init`/`wrap_cursor=true`/`res_file` (h:96-99, cpp:25),
  `item_at_cursor_on_down` (h:102 priv), собственное подмножество базы
  (`flags`, `tag`/`szTag`, `sc_pos`/`m_scPos`, `sc_size`, `base_key_value_data`).
  - `new()`/`Default` — ctor (cpp:23-29).
  - Список: `add_item` (cpp:508-515: push, `parented=true`, снять
    `QMF_HASMOUSEFOCUS|QMF_HIDDENBYPARENT`, `init()`), `remove_item_at`
    (cpp:517-523). В C++ — по указателю/ссылке; здесь индекс + owned-возврат
    (владелец `Vec<I>` — вынужденное отступление от `CUtlVector<CMenuBaseItem*>`).
  - Доступы (h:60-76): `cursor()`, `cursor_prev()`, `item_count()`, `was_init()`,
    `get_item_by_index(i32)`, `item_at_cursor{,_mut}`/`item_at_cursor_prev{,_mut}`
    (cpp:397-419: вне диапазона или `QMF_INACTIVE` → `None`),
    `set_resource_filename(Option<&str>)`.
  - Курсор: `adjust_cursor(dir)` (cpp:347-395, goto-wrap развёрнут в loop:
    пропуск `!visible|QMF_INACTIVE|QMF_MOUSEONLY`, повторный выход →
    восстановить prev + `false`; wrap-состоялся → `wrap_cursor`),
    `set_cursor(new, notify)` (cpp:465-478) + `set_cursor_default` (notify=true, h:51),
    `set_cursor_to_item(idx, notify)` (cpp:441-451, индекс вместо ссылки),
    `cursor_moved()` (cpp:480-506: prev — `QM_LOSTFOCUS`+`pressed=false`,
    cur — `QM_GOTFOCUS`+restore pressed при равенстве `on_down`).
    Faithful-баг cpp сохранён: при `wrap_cursor=false` `AdjustCursor`
    возвращает `false`, но курсор уже стоит на завернувшемся элементе (тест есть).
  - `key(key, down, eng)` (cpp:31-155): dispatch айтему под курсором
    (down → запомнить `on_down`; up → только запомненный + `parented`),
    мышиные клавиши только внутри rect (`eng.cursor_in_rect`),
    `QMF_GRAYED|QMF_INACTIVE`-гейт, затем broadcast `QMF_EVENTSIGNOREFOCUS`
    всем кроме курсорного; `!down` → `false`; навигация
    UP/KP_UP/LEFT/KP_LEFT = −1, DOWN/KP_DOWN/RIGHT/KP_RIGHT/TAB = +1:
    `CursorMoved` → `PlayLocalSound(uiSoundMove)` → swap `QMF_HASKEYBOARDFOCUS`.
    `key_down`/`key_up` (cpp:157-165) — тонкие обёртки.
  - `char_input(ch)` (cpp:167-198): курсорный (visible, без grayed/inactive) +
    тот же broadcast.
  - `mouse_move(x, y, eng)` (cpp:200-260): обратный порядок; невидимый/inactive
    с `QMF_HASMOUSEFOCUS` — снять фокус вне rect / обновить `last_focus_time`
    внутри (ветка cpp:214-223); вне rect `MouseMove` айтема НЕ зовётся
    (short-circuit cpp:226); попадание → `SetCursor` (notify) + снять у prev
    `mouse|keyboard` фокусы + звук, себе — `HASMOUSEFOCUS`+время; `true`.
    Блок `if (!i)` после цикла (cpp:249-257) — мёртвый в C++ (`i==-1`):
    сохранён дословно + bounds-guard (в C++ при пустом списке там UB).
  - Жизненный цикл: `init(eng)` (cpp:262-274: один раз, `init=true` ДО хука,
    затем `LoadRES` если задан файл), `vid_init` (cpp:276-283: `_VidInit` →
    `calc_own_position/sizes` → `vid_init_items`), `reload` (cpp:285-289),
    broadcasts `toggle_inactive`/`set_inactive` (cpp:297-307, только айтемам —
    не холдеру), `calc_items_positions/sizes` (cpp:453-463), `draw(eng)`
    (cpp:309-329: skip `HIDDENBYPARENT`/невидимых, при `border_clip` —
    `draw_rectangle(pos, size, 0xFFFF0000)`, позиция читается после `Draw`),
    `think()` (cpp:331-337). `_Init`/`_VidInit` подклассов (h:82-83) —
    fn-хуки `set_init_hook`/`set_vid_init_hook`.
  - `find_item_by_tag(tag) -> Option<FindTarget>` (cpp:421-439): сначала
    собственный `szTag` холдера (`FindTarget::Holder` ≡ `this`), затем айтемы;
    `item_index_by_tag` — только айтемы. `get_position_offset()` → `sc_pos`
    (cpp:657-660), `is_window()` = `false` (h:48).
  - `key_value_data` холдера (cpp:652-655) → `base_key_value_data`
    (результат базы, setter `set_base_key_value_data`).
  - Именованные события: `register_named_event` (cpp:632-639,
    `debug_assert` на `ASSERT(name && ev)`), `find_event_by_name`
    (cpp:641-650, первый совпавший или `EventCallback::default()`).
  - `load_res(filename, eng)` (cpp:525-630): `RES_ExpectString` (cpp:525-548)
    дословно включая peek при `skip=false`; структура
    `Name { Tag { k v } … }`, неизвестный тег — пропуск блока с логом
    (cpp:614-618), тег холдера — в `base_key_value_data`, обрезанные блоки
    → `false`. Токенизатор — локальная реплика `COM_ParseFile`
    (engine/common/common.c:31-116: skip ws/`//`-комментов, quoted с `\"`,
    односимвольные `{}()'`,, слово до пробела/пунктуации).

- Трейт `MenuItem` (dedup-шов `CMenuBaseItem`, BaseItem.h): `flags{,_mut}` —
  единственный обязательный; дефолты — `is_visible` (:86), `toggle_inactive`
  (:63-66), `set_inactive` (:69-73, `true` ставит INACTIVE — параметр в C++
  назван `visible`), `play_local_sound` гейт `QMF_SILENT` (:126-132; сам звук —
  движковый no-op до переопределения типом), `mouse_move=true` (:60).
  Методы под все вызовы холдера: key/char/mouse/draw/think/reload/vid_init/init/
  calc_*/on_event/pressed/last_focus/parented/key_value_data/tag/render_pos/size.
- Трейт `EngineHooks` (dedup-шов глобалов): `cursor_in_rect` (`UI_CursorInRect`,
  BaseMenu.cpp:149-156), `real_time` (`uiStatic.realTime`), `border_clip`
  (`ui_borderclip->value`), `draw_rectangle` (`UI_DrawRectangle`),
  `load_file` (`EngFuncs::COM_LoadFile`), `debug_print` (`Con_DPrintf`).
  `StubEngineHooks` — нулевая реализация (курсор 0,0; файлов нет).
- `EventCallback` (dedup-минимум EventSystem.h:85-161): `sz_name`, `cb: ItemEventFn`,
  `extra`; `new`/`noop` (`NoopCb`)/`is_set` (`operator bool`).
- Dedup-константы/типы: `QMF_*` (Primitive.h:54-69, `BIT(n)=1<<n`),
  `QM_GOTFOCUS..QM_IMRESIZED` (EventSystem.h:69-75), `K_*` (keydefs.h:22-152),
  `is_mouse_key` (Utils.h:243-255), `pack_rgba`/`BORDER_CLIP_RGBA` (Utils.h:79-82),
  `Point`/`Size` (Primitive.h:111,154), `UI_SOUND_MOVE=""` (BaseMenu.cpp:64).

Тесты (22, в `#[cfg(test)]`): add/remove (parent, флаги, init), навигация
(skip hidden/inactive/mouseonly, wrap, TAB/KP/LEFT), wrap=false faithful-баг,
adjust на всех-невидимых, key dispatch + release-tracking, mouse-key bounds,
grayed-гейт, eventsignorefocus broadcast (key+char), cursor_moved
(focus-события + pressed-restore), set_cursor валидация, mouse_move hover и
невидимый-с-фокусом, draw+borderclip, broadcasts, find-by-tag (self-first),
named events, load_res happy/unknown-skip/self-tag/фэйлы, init-once+хуки,
пустой холдер.

## NEEDS

- `MenuItem`/`EngineHooks` — dedup-швы: при интеграции заменить каноническим
  портом `CMenuBaseItem` (BaseItem.h/.cpp) и движковыми глобалами
  (`uiStatic`, `EngFuncs`, `UI_DrawRectangle`). `StubEngineHooks` — заглушка,
  не поведение движка. `play_local_sound` по умолчанию молчит (гейт
  `QMF_SILENT` соблюдён) — звук шлёт конкретный тип айтема.
- Владение: указатели C++ → индексы/`Vec<I>`. `m_pItemAtCursorOnDown` —
  индекс: после `remove` ниже курсора down/up-адресация может указать
  на другой айтем (в C++ указатель точен). Ключевое поведение (release только
  получившему down + `parented`-проверка) сохранено при неизменном составе.
  `SetCursorToItem`/`RemoveItem` принимают индекс вместо `CMenuBaseItem&`.
- `ItemsHolder` сам не реализует `MenuItem`: его Key/Mouse/Draw требуют
  `EngineHooks` параметром (в C++ глобалы). Для вложенных холдеров
  интегратору нужен вариант трейта с контекстом движка.
- `calc_own_position`/`calc_own_sizes` — no-op: логика
  `CMenuBaseItem::CalcPosition/CalcSizes` (BaseItem.cpp) — другой батч;
  `sc_pos`/`sc_size` пока задаются снаружи (`set_position`/`set_render_size`).
- `_Init`/`_VidInit` — fn-хуки вместо виртуальных методов подклассов;
  собственная (`this`) ветка `LoadRES` идёт в `base_key_value_data`
  (результат `BaseClass::KeyValueData`, по умолчанию `false`).
- `EventCallback` — минимум: union из 4 видов колбэков EventSystem.h здесь
  схлопнут в `Option<ItemEventFn>`; при интеграции заменить каноническим портом.
- Токенизатор: реплика `COM_ParseFile` убрана из движка (dedup); буфер
  `token[1024]` из C++ не эмулируется (в C++ переполнение — UB, не поведение).
- `set_cursor(new, notify)` + отдельный `set_cursor_default`: в Rust нет
  default-аргументов — сигнатура h:51 разделена на две.
- `QMF_HIDDEN=BIT(31)` — знаковый бит u32, ок; все проверки — через `& != 0`.
- `src/lib.rs` — один файл; FIX PASS: `cargo test` — 22 passed / 0 failed.

## СЧЁТ

- Источник: ItemsHolder.h 105 строк + ItemsHolder.cpp 660 строк.
- Порт: 1 класс (`ItemsHolder`) + 2 трейта-шара + `EventCallback`/`FindTarget`/
  `StubEngineHooks` + константы/типы + `ResParser` + 22 теста; публичных имён ~55.

## DEDUP wave2

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml`; сам `xtypes` не правился).

- **Заменено (2)**: `Point { x, y: i32 }`, `Size { w, h: i32 }` — локальные определения удалены, `pub use xtypes::{Point, Size};` (публичные имена сохранены). Локальный `impl new` у обоих удалён: канонический `new` тождествен по сигнатуре. Доступы к полям `Point.x/y`, `Size.w/h` без изменений.
- **Rect**: в файле отсутствует (ни определения, ни flat-доступов) — мигрировать нечего.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup2-W3-B156 cargo test`): `test result: ok. 22 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`). Baseline до миграции — тот же счётчик 22.

## DEDUP wave2C

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` уже в `Cargo.toml` с wave2; сам `xtypes` не правился).

- **Заменено (0 новых)**: `Point { x, y: i32 }` / `Size { w, h: i32 }` мигрированы в wave2 (`pub use xtypes::{Point, Size};`, локальный `impl new` удалён там же). В wave2C перепроверено: локальных определений `Point`/`Size`/`Rect` и inherent-impl на них в файле нет; вызовов канонных `ZERO`/`scale`/`scale_with`/`add`/`sub`/`AddAssign`/`SubAssign`/`add_vertical`/`add_horizontal`/`is_inside`/`set`/`set_size`/`set_coord` (Point/Size/Rect) в файле нет — менять места вызова не требуется. Rect в файле отсутствует — мигрировать нечего.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup-W3-B156 cargo test`): `test result: ok. 22 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`). Baseline (wave2) — тот же счётчик 22.

## FULL MENU (2026-12-19)

Аудит против `controls/ItemsHolder.cpp/.h`: REAL курсор (AdjustCursor wrap, SetCursor, CursorMoved фокус-звуки), Key dispatch (down/up по on_down, grayed/inactive гейт, broadcast IGNOREOCUS, навигация стрелки/TAB), Char, MouseMove (обратный порядок, HASMOUSEFOCUS), Init/VidInit/Reload, Draw (hidden/hiddenbyparent skip + borderclip).

Изменений нет (аудит-only): W3-B190 `adjust_cursor/mouse_move/draw` — recording-подмножества этой семантики (wrap=true дефолт, skip inactive/mouseonly/hidden); полный dispatch (grayed-broadcast, on_down-up) — при dedup с этим портом.

Тесты: `22 passed; 0 failed; 0 ignored` (baseline, `CARGO_TARGET_DIR=/tmp/opencode/rt-b156menu2 cargo test`).

Спека для W3-B127: подключить ItemsHolder как держателя items CMenuMain (cursor/cursor_prev, HASKEYBOARD/HASMOUSE focus swap, borderclip). Для W2-B019: не нужен.
