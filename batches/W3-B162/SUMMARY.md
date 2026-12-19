# W3-B162 — Slider.cpp (210) + Slider.h (69)

Порт в standalone-крейт `w3_b162` (edition 2021, zero deps), `src/lib.rs`, inline-тесты.
PASS 1: только файлы, `cargo test` центрально оркестратором.

## API сделано (REAL)

- `CMenuSlider::new()` — ctor дословно: `outline=6`, `size=200x14`,
  `range=1.0`, `QM_HIGHLIGHTIFFOCUS`, `QMF_DROPSHADOW`, `SetCharSize(QM_DEFAULTFONT)`
  (`font=fs+1`, charSize 26/20/40 по switch без default), поля min/max/cur/drawStep/
  numSteps/keepSlider = 0. Плоско свёрнуты поля `CMenuBaseItem` + `CMenuEditable`,
  нужные слайдеру (`sc_pos/sc_size/sc_ch_size`, цвета, `cvar_name/value/original`,
  `b_update_immediately`, `b_force_update`).
- `vid_init(backend)` — REAL: clamp `range<0.05 -> 0.05`; `color_base/focus
  SetDefault(uiColorWhite)` **до** `base_vid_init` (поэтому prompt-цвета базы —
  no-op, `init` уже true); `center_box.w=sc_size.w/5`, `h=sc_size.h-outline*2`;
  `num_steps=((max-min)/range+1) as i32`; `draw_step=(sc_size.w-outline-center_box.w)/num_steps`
  (f32, деление на 0 шагов даёт inf/NaN как в C++).
- Математика value↔pos дословно: `value_for_cursor_press` (origin `pos+outline+center.w`,
  полная ширина), `value_for_cursor_drag` (origin `pos+outline+center.w/2`, int-`w/2`),
  `steps_from_dist = floor(dist/draw_step) as i32`, `bound(min, steps*range+min, max)`,
  `slider_x_for_value` (`pos+outline/2 + (v-min)/(max-min)*(size.w-outline-center.w)`, усечение).
  Расхождение press/drag в оригинале сохранено и покрыто тестом (курсор 79: press=1.5, drag=2.5).
- `key_down` — REAL: мышь вне rect -> `keep=0,true`; внутри -> `keep=1`, press-математика,
  `SetCvarValue` + `QM_CHANGED`; стрелки -> шаг `±range`, на границе clamp+buzz **без**
  notify/events, ровно в границе — обычный notify+key-звук; прочие ключи -> `false`.
- `key_up` — REAL: всегда `true`; при `keep!=0` сначала notify, потом `keep=0` (любой ключ).
- `draw` — REAL, порядок вызовов как в C++: статус-текст при `szStatusText && QMF_NOTIFY`
  (`coord.x=pos.x+16*scaleX`, `y=pos.y+h/2-ConsoleCharHeight/2`, `UnpackRGB(uiColorHelp)`),
  drag внутри расширенного `(pos.x,pos.y-40,size.w,size.h+80)` включительно иначе `keep=0`,
  clamp cur, `DrawRectangleExt(...,uiInputBgColor,outline)`, `DrawPic(UI_SLIDER_MAIN)` цветом
  help только при `HIGHLIGHTIFFOCUS && is_item_at_cursor`, иначе white; `DrawString` имени на
  `y=pos.y-chSize*1.5`, флаги `ETF_SHADOW|ETF_FORCECOL`.
- Inline из Slider.h: `setup` (без clamp/пересчёта), `set_current_value` (тернарный clamp,
  NaN проходит насквозь — не `bound`), `get_current_value`, `set_keep_slider(i32)`;
  алиасы CamelCase (`Setup/SetCurrentValue/.../Draw`) для интегратора.
- `link_cvar` -> ветка `CVAR_VALUE` от `Editable::UpdateCvar`: `force`-обновление,
  `set_original_value` (`cvar_value=original`, `set_cvar_value`), затем `update_editable`.
  `set_cvar_value`: `cvar_value=v` -> `backend.on_cvar_change(v)` -> при
  `b_update_immediately` запись в движок. `update_editable`: `cur=backend.get_cvar_float(name)`
  без clamp/notify (clamp только в следующем `draw`).
- Хелперы: `bound` (C-макрос), `cursor_in_rect_xy` (UI_CursorInRect включительно), `unpack_rgb`;
  `play_local_sound` с проверкой `QMF_SILENT` (BaseItem.h).

## Stub / интеграция

- `trait SliderBackend` (локальная замена движка): курсор, `scale_x`,
  `console_character_height`, `get_cvar_float`, `cvar_set_value`, `on_cvar_change`,
  `event_changed`, `play_local_sound_raw`, `is_item_at_cursor`, геттеры цветов
  `color_white/color_help/input_bg_color` (дефолты = значения глобалок BaseMenu.cpp),
  draw-колбэки и `base_vid_init`. Все с no-op дефолтами; `NoopSliderBackend` — только математика.
- `base_vid_init` — stub-точка базы: интегратор реализует `CalcPosition/CalcSizes`
  (parent/scale/screen) + prompt-`SetDefault` цветов. Слайдерная часть `VidInit` реальная.
- Не портированы (вне этой пары, другие файлы): хуки `onCvarGet`/`onCvarWrite` из
  `Editable.cpp` (в `update_cvar`/`set_cvar_value` отсутствуют; `backend.on_cvar_change` —
  только `onCvarChange`), ветка `CVAR_STRING` в `UpdateCvar` (недостижима: Slider форсит
  `CVAR_VALUE`), `ResetCvar/DiscardChanges/WriteCvar` как публичные методы Editable.
- UB/неопределённости C++ заменены определённым Rust-поведением (задокументировано в коде):
  float->int переполнение и деление на 0 в `slider_x`/`steps_from_dist` насыщают (`as i32`);
  `b_update_immediately` в ctor Editable не инициализируется — здесь честный `false`.

## NEEDS

- **dedup**: минимальные копии — `Point/Size` (Primitive.h; баг `Size::==` не воспроизведён,
  в Slider не используется), `CColor` без ColorWrap (Color.h), `CvarType` (Editable.h),
  `EFocusAnimation`/`QM_*` выравнивания/`QMF_*`/`ETF_*` (Primitive.h/BaseMenu.h), `K_LEFTARROW/
  K_RIGHTARROW/K_MOUSE1` (engine/keydefs.h), `QM_CHANGED=4` (EventSystem.h), `QM_DEFAULTFONT=0`
  (ветка без CLIENT_DLL, FontRenderer.h), цвета/звуки по умолчанию (BaseMenu.cpp — рантайм-
  конфиг может их менять, поэтому через backend-геттеры), `HFont=i32`.
- Интегратору: `SliderBackend` поверх `EngFuncs`/`UI_*`/`uiStatic`; `is_item_at_cursor` —
  `false` при отсутствии родителя (в C++ `m_pParent->ItemAtCursor()` разыменовывается);
  `base_vid_init` — Calc* базы; при необходимости пробросить `onCvarGet/onCvarWrite`
  и `ResetCvar/DiscardChanges` из пары Editable.

## Тесты (18 inline, не запускались в PASS 1)

ctor-дефолты; set_char_size (все ветки + неизвестный fs); vid_init (шаги/центр/кламп range/
цвета расставлены до базы); setup без пересчёта + set_current_value clamp/NaN; чистая
математика press-vs-drag/floor/slider_x; bound+cursor_in_rect(включительно)+unpack_rgb;
CColor set_default; key_up (только при keep, порядок notify->сброс); стрелки влево/вправо/
границы/buzz-без-notify; мышь press + вне rect; QMF_SILENT; draw базовая (rect/pic/string,
фокус-цвет и анимация off); draw статус-текст (NOTIFY on/off); drag внутри расширенного rect
(notify перед отрисовкой); drag снаружи (release без notify); update_editable без clamp ->
draw clamp'ит; link_cvar immediate/non-immediate (порядок change->engine set); NoopBackend.

## FIX PASS (2026-12-12)

Было: 17 passed / 1 failed -> стало: 18 passed / 0 failed (`cargo test` GREEN).
Централь жаловалась на `draw_drag_inside_expanded_rect_updates_before_draw`
(left: 0, right: 1 на `keep_slider`).

Суд по C++ реализация не виновата, чинил только тесты. В оригинале
(`xash3d/mainui/controls/Slider.cpp:168`) drag-ректангл:
`UI_CursorInRect(m_scPos.x, m_scPos.y - 40, m_scSize.w, m_scSize.h + 80)`,
а `UI_CursorInRect` (`xash3d/mainui/BaseMenu.cpp:149-156`) включительно:
снаружи только при `cursorY > y + h`. При sc_pos.y=20, sc_size.h=14:
верх = -20, высота = 94, нижняя граница включительно = 74. Тест же ставил
`cursor_y=84` с ошибочным комментарием «..114» (20+14+80 — забыт сдвиг
верха на -40), т.е. по C++ курсор был снаружи и keep сбрасывался правомерно.
Фикс в тестах: inside — `cursor_y=74` (точная нижняя граница, все ассерты
прежней силы); outside — `cursor_y=75` вместо 115 (на 1 ниже границы,
коммент-расчёт исправлен). Прод-код не тронут.

## DEDUP wave2

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml`; сам `xtypes` не правился).

- **Заменено (2)**: `Point { x, y: i32 }`, `Size { w, h: i32 }` — локальные определения удалены, `pub use xtypes::{Point, Size};` (публичные имена сохранены). Локальный `impl new` у обоих удалён: канонический `new` тождествен по сигнатуре (`const fn` — суперсет); derived `Eq` канона корректен (баг `Primitive.h:171` не воспроизводится — как и было в локальной копии). Доступы к полям без изменений.
- **Rect**: в файле отсутствует (ни определения, ни flat-доступов) — мигрировать нечего.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup2-W3-B162 cargo test`): `test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`). Baseline до миграции — тот же счётчик 18.

## DEDUP wave2C

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` уже в `Cargo.toml` с wave2; сам `xtypes` не правился).

- **Заменено (0 новых)**: `Point { x, y: i32 }` / `Size { w, h: i32 }` мигрированы в wave2 (`pub use xtypes::{Point, Size};`, локальный `impl new` удалён там же). В wave2C перепроверено: локальных определений `Point`/`Size`/`Rect` и inherent-impl на них в файле нет; вызовов канонных `ZERO`/`scale`/`scale_with`/`add`/`sub`/`AddAssign`/`SubAssign`/`add_vertical`/`add_horizontal`/`is_inside`/`set`/`set_size`/`set_coord` (Point/Size/Rect) в файле нет — менять места вызова не требуется. Rect в файле отсутствует — мигрировать нечего.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup-W3-B162 cargo test`): `test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`). Baseline (wave2) — тот же счётчик 18.
