# W3-B160 — ProgressBar.cpp/.h → Rust (PASS 1, файлы только)

Источник: `xash3d/mainui/controls/ProgressBar.cpp` (63 строки) + `ProgressBar.h` (35 строк).
Крейт: `batches/W3-B160/`, package `w3_b160`, edition 2021, **zero deps**, `src/lib.rs`.

## API done — 4/4 метода CMenuProgressBar, все реальные

- `CMenuProgressBar::new()` — `m_flMin=0, m_flMax=100, m_flValue=0, m_pCvar=NULL`, база по умолчанию.
- `link_cvar(cv_name, fl_min, fl_max, eng)` — `EngFuncs::CvarRegister(cvName, "0", 0)`, далее `max`, затем `min` (порядок C).
- `set_value(fl)` — кламп `[0,1]` двумя сравнениями (`>1→1`, `<0→0`; NaN проходит), `m_flValue=…`, сброс cvar (`m_pCvar=NULL`).
- `draw(ui)` / `draw_commands()` / `progress()` — при cvar: `bound(min, value, max)` нормировано `(p-min)/(max-min)` (в т.ч. деление на 0 как в C); иначе `m_flValue`. Команды в порядке C: фон `UI_FillRect(uiInputBgColor)` → полоса `w*progress` цветом `colorBase` (усечение `float→int` как в C) → `UI_DrawRectangle(uiInputFgColor)`.
- Аксессоры: `min()/max()/value()/has_cvar()/cvar()`, база `base` pub (`sc_pos/sc_size/color_base`).
- Константы цветов из `BaseMenu.cpp:73-74`: `UI_INPUT_BG_COLOR=0x80383838`, `UI_INPUT_FG_COLOR=0xFF555555`.
- 7 юнит-тестов в `lib.rs` (не гонялись по заданию — центральный cargo test оркестратора).

## Stub / dedup (зависимости локально, помечены `dedup` в коде)

- `Point{x,y:i32}`, `Size{w,h:i32}` — `Coord.h`; `CColor` (ядро: rgba/init/set/set_default/is_ok, без byte-обёрток r/g/b/a) — `Color.h`; `CvarT{name,string,flags,value}` (без `next`) — `common/cvardef.h`; `MenuBaseItem` (только `m_scPos/m_scSize/colorBase` + `set_rect`/геттеры) — `BaseItem.h`; `bound()` — макрос из common.
- За трейтами: `EngFuncs::cvar_register(name, "0", 0) -> Option<Rc<RefCell<CvarT>>>` (замена `cvar_t*` движка; запись/чтение `value` снаружи — через тот же handle), `UiDraw::{ui_fill_rect, ui_draw_rectangle}` + записывающий `RecordingUi`/`DrawCmd`.

## NEEDS (для сведения в общий крейт)

- Реальные `EngFuncs::CvarRegister`, `UI_FillRect`, `UI_DrawRectangle` (с `uiStatic.outlineWidth`), глобалы `uiInputBgColor/uiInputFgColor`, настоящий `CMenuBaseItem` (наследование вместо композиции `base`), `bound` — заменить dedup-стаubs на общие типы; cvar-указатель — на engine-handle.

## DEDUP wave2

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml`; сам `xtypes` не правился).

- **Заменено (2)**: `Point { x, y: i32 }`, `Size { w, h: i32 }` — локальные определения удалены, `pub use xtypes::{Point, Size};` (публичные имена сохранены). Локальный `impl new` у обоих удалён: канонический `new` тождествен по сигнатуре (`const fn` — суперсет). Доступы к полям `Point.x/y`, `Size.w/h` без изменений.
- **Rect**: в файле отсутствует (ни определения, ни flat-доступов) — мигрировать нечего.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup2-W3-B160 cargo test`): `test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`). Baseline до миграции — тот же счётчик 7.

## DEDUP wave2C

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` уже в `Cargo.toml` с wave2; сам `xtypes` не правился).

- **Заменено (0 новых)**: `Point { x, y: i32 }` / `Size { w, h: i32 }` мигрированы в wave2 (`pub use xtypes::{Point, Size};`, локальный `impl new` удалён там же). В wave2C перепроверено: локальных определений `Point`/`Size`/`Rect` и inherent-impl на них в файле нет; вызовов канонных `ZERO`/`scale`/`scale_with`/`add`/`sub`/`AddAssign`/`SubAssign`/`add_vertical`/`add_horizontal`/`is_inside`/`set`/`set_size`/`set_coord` (Point/Size/Rect) в файле нет — менять места вызова не требуется. Rect в файле отсутствует — мигрировать нечего.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup-W3-B160 cargo test`): `test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`). Baseline (wave2) — тот же счётчик 7.

## FULL MENU (2026-12-19)

Аудит против `controls/ProgressBar.cpp/.h`: REAL `CMenuProgressBar` (link_cvar порядок max->min, set_value clamp, draw фон/полоса/рамка). Стабы: dedup `CvarT/MenuBaseItem`, `EngFuncs::cvar_register`/`UiDraw` трейтами, `RecordingUi` только в тестах.

Изменений нет (аудит-only): в главном меню прогресс-баров нет (ConnectionProgress).

Тесты: `7 passed; 0 failed; 0 ignored` (baseline, `CARGO_TARGET_DIR=/tmp/opencode/rt-b160menu2 cargo test`).

Спека для W3-B127: `UiDraw` (UI_FillRect/UI_DrawRectangle) + `cvar_register` поверх движка. Для W2-B019: не нужен.
