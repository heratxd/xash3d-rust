# W3-B164 — Switch.cpp (267) + Switch.h (70)

Порт одного класса `CMenuSwitch : public CMenuEditable` в Rust:
standalone-крейт `w3_b164`, edition 2021, ноль зависимостей, `src/lib.rs`.
PASS 1: файлы только записаны, `cargo test` не запускался — центральный прогон у оркестратора.

## API (реализовано реально)

- `MenuSwitch` (алиас `CMenuSwitch`) — `class CMenuSwitch` (Switch.h:26-67).
  Наследования в Rust нет: поле `base: MenuEditable` — базовый подобъект
  (`typedef CMenuEditable BaseClass`, алиас `BaseClass` на уровне модуля).
  Публичные поля повторяют Switch.h:46-56: `b_mouse_toggle`, `b_keep_toggle_width`,
  `b_change_on_pressed`, `select_color`, `background_color`, `fg_text_color`,
  `bg_text_color` (`CColor`), `f_text_offset_x/y`.
  - `new()`/`Default` — ctor (Switch.cpp:24-46): база, затем `SetSize(220,35)`,
    `SetCharSize(QM_BOLDFONT)` (font handle 4, высота 26), офсеты 0,
    `eTextAlignment = QM_CENTER`, `iFlags |= QMF_DROPSHADOW`, state/сегменты 0,
    `bMouseToggle=true`, `bKeepToggleWidth=false`, `bChangeOnPressed=false`.
  - `add_switch(text)` / `add_switch_opt(Option<&str>)` — `AddSwitch` (cpp:48-51);
    `None` = NULL-имя (VidInit даёт равную долю). Ёмкость — `UI_MAX_MENUITEMS=64`:
    в C++ 65-й свитч писал за массив (UB), порт лишнее молча игнорирует.
  - `get_state()`/`state()` — `GetState()` (h:44); `switches_count()`, `switch_name(i)`,
    `switch_point(i)`, `switch_size(i)`, `text_pos()`, `text_size()` — приватные
    массивы/поля Switch.h:59-66.
  - `is_new_state_by_mouse_click(backend)` — cpp:53-76: toggle-цикл `state+1` с
    обёрткой в 0 (при 0 свитчей → 0); сегментный режим — последний под курсором
    не-текущий сегмент, **без break** (стык сегментов из-за включительных границ
    `UI_CursorInRect` отдаёт последнему).
  - `key_up` (cpp:120-159) / `key_down` (cpp:161-198) — дословно, включая квирки
    оригинала: мышь только при `QMF_HASMOUSEFOCUS`; Enter/KP_ENTER/Space/AUX1 —
    только при `!(flag & QMF_MOUSEONLY)`, дают звук/Pressed/Released, но состояние
    **никогда не меняют**; в `KeyDown` мышиная ветка звук не ставит (cpp:174),
    поэтому клик по нажатию состояние не меняет даже при `bChangeOnPressed=true`
    (смена — только отпусканием при `!bChangeOnPressed`, порядок:
    Released → SetCvarValue → Changed → звук; звук — только при реальной смене).
  - `vid_init` (cpp:78-118): `SetDefault` четырёх цветов палитры (строка 80-83,
    ручные цвета не перезатираются) → `base_vid_init` (база) → ширина сегмента
    замером шрифта при не-NULL имени и `!bKeepToggleWidth`, иначе равная доля;
    сегменты пропорционально сумме, встык от `m_scPos`; подпись
    `x = m_scPos.x + (int)(m_scSize.w * 1.5)`. Guard: `sum==0` в C++ — деление
    на ноль/UB, порт делит поровну.
  - `draw` (cpp:200-262): подпись (`uiColorHelp`, FORCECOL, тень при DROPSHADOW),
    статус-строка при `szStatusText && QMF_NOTIFY` (x = pos + 250*scaleX,
    `UnpackRGB(uiColorHelp)` → DrawSetTextColor + DrawConsoleString),
    активный сегмент заливка select-цветом (при GRAYED — `uiColorDkGrey`),
    неактивный под курсором без GRAYED|INACTIVE — `colorFocus` + FORCECOL,
    офсеты текста применяются к строке, но не к заливке; финальная рамка
    `uiInputFgColor`. NULL-имя сегмента на границе backend — `""`.
  - `link_cvar` (h:38-41 → Editable.cpp:31-41, тип только `CVAR_VALUE`),
    `update_cvar` (Editable.cpp:86-124 в ветке VALUE, без `onCvarGet`-ветки),
    `update_editable` (cpp:264-267: `(int)GetCvarFloat(cvar_name)` с усечением),
    `reload`, `write_cvar`, `reset_cvar`, `discard_changes` — база Editable.
  - `_Event` (внутри порта): `m_bPressed` ставится на Pressed, снимается на
    Released; сам колбэк — `backend.event`. `PlayLocalSound`: при `QMF_SILENT` — тишина.
- `SwitchBackend` — локальный шов: `text_wide_scaled` (`g_FontMgr.GetTextWideScaled`),
  `cursor_in_rect` (`UI_CursorInRect`, включительные границы), `get_cvar_float` /
  `write_cvar_value` (`EngFuncs`, через Editable), `on_cvar_change`,
  `event`, `play_local_sound`, `draw_string/fill_rect/draw_rectangle`,
  `draw_set_text_color`, `draw_console_string`, `console_character_height`
  (дефолт 18), `scale_x/scale_y`, `screen_width/height` и дефолтный
  `base_vid_init` = `CMenuBaseItem::VidInit` без родителя (CalcPosition/CalcSizes
  + SetDefault базовых цветов). `NoopSwitchBackend`: всё no-op, курсор — нигде,
  cvar — 0.0, ширина текста 0 (сегменты делятся поровну за счёт guard'а).
- Dedup-локальные (`integrator: dedup`): `Point`/`Size` + `scale()` (Primitive.h,
  BaseMenu.cpp:134-142), `CColor` (Color.h, Set/SetDefault/IsOk), флаги `QMF_*`
  (Primitive.h:54-69, здесь используемые + DISABLESCALING), `ETF_FORCECOL/SHADOW`
  (BaseMenu.h:176-182), выравнивания `QM_CENTER/TOP/LEFT/TOPLEFT`, ключи `K_*`
  (engine/keydefs.h:23,25,66,88,158), высоты шрифтов/`QM_*FONT` (FontRenderer.h),
  палитры `UI_COLOR_*`/`UI_PROMPT_*`/`UI_INPUT_FG_COLOR` и `UI_SOUND_GLOW`
  (BaseMenu.cpp:60,68-77 — значения по умолчанию мутабельных глобалов),
  `unpack_rgb` (Utils.h:89-94), `MenuEvent` (EventSystem.h:67-75, repr i32),
  `MenuBaseItem` (только наблюдаемое из Switch + ctor/SetCharSize/Calc* без родителя),
  `MenuEditable` (только ветка VALUE: cvar-имя/тип/значения, SetCvarValue,
  SetOriginalValue, Write/Reset), `CvarType` (Editable.h:34-38).

Тесты (22): ctor-дефолты; cap 64; VidInit пропорции (88/132 от 220), keep-width,
NULL-имя, preset-цвета, 0 свитчей; toggle-цикл и обёртка; сегментный клик и
стык-«последний выигрывает»; KeyUp-мышь смена по отпусканию (порядок событий),
без фокуса — игнор; KeyDown-мышь — квирк «никогда не срабатывает» (оба режима);
KeyUp при `bChangeOnPressed` — только Released; клавиатура — события без смены
состояния, MOUSEONLY глушит; клик по текущему сегменту — false без событий;
UpdateEditable-усечение (2.7→2, -1.9→-1); LinkCvar/UpdateCvar (force, двойное
чтение cvar, без повторного UpdateEditable); bUpdateImmediately → запись в
движок после onCvarChange; QMF_SILENT; Draw (подпись/статус/hover/grayed/рамка,
офсеты текста не для заливки); DiscardChanges; noop-backend; константы заголовков.

## NEEDS

- `MenuBaseItem`/`MenuEditable` — dedup-стабы: заменить каноническими портами
  (BaseItem.h/.cpp, Editable.h/.cpp — свои батчи), сохранив семантику полей.
  Не моделируются: родитель (`m_pParent`/офсет в CalcPosition, ветка точна только
  для `NULL`), `_Event`-колбэки как поля (`onPressed/onReleased/...`,
  `onReleasedClActive`+`CL_IsActive` в Released), KeyValueData, строковая ветка
  Editable (`CS_SIZE`-буферы), `onCvarGet`-ветка UpdateCvar (Editable.cpp:90-94) —
  на интеграции подключить; `onCvarWrite` сейчас слит с `write_cvar_value`.
- `SwitchBackend` — шов на движок: при интеграции подключить реальные
  `EngFuncs`/`g_FontMgr`/`UI_CursorInRect`/`UI_Draw*`. `NoopSwitchBackend` —
  заглушка (ширина текста 0, курсор нигде, cvar 0.0), не поведение движка.
- Палитры `UI_*`/`UI_SOUND_GLOW` — dedup-копии дефолтных значений мутабельных
  глобалов BaseMenu.cpp (могут меняться из colors.lst): свести с общими модулями.
- Имена: в C++ `const char*` (может быть NULL, не владеет) — здесь owned
  `String`/`Option<String>`; `szTag` базы не моделируется. В C++ `bUpdateImmediately`
  ctor Editable не инициализирует — здесь `false`.
- Вынужденные расхождения вместо UB: `AddSwitch` за пределом 64 и деление на
  `sum==0` в VidInit (см. выше).
- `src/lib.rs` — один файл; `cargo test` (PASS 1) не запускался.

## СЧЁТ

- Источник: Switch.h 70 строк + Switch.cpp 267 строк (класс, ctor, AddSwitch,
  IsNewStateByMouseClick, VidInit, KeyUp, KeyDown, Draw, UpdateEditable, LinkCvar).
- Порт: 1 класс (`MenuSwitch`) + 2 dedup-стаба базы + 1 трейт + 1 noop-backend +
  2 enum + 22 теста; публичных имён ~55.

## DEDUP wave2D

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml`; сам `xtypes` не правился).

- **Заменено (2)**: `Point { x, y: i32 }`, `Size { w, h: i32 }` — локальные определения удалены, `pub use xtypes::{Point, Size};`. Удалены локальные `impl new`/`scale(&self,…)` и операторы `Add`/`Sub`/`AddAssign`/`SubAssign` (Point), `Add`/`Sub` (Size): канон тождествен по сигнатурам/семантике (`scale(self,…)` — Copy, оба вызова `pos.scale(..)`/`size.scale(..)` без изменений; канон для `Size` дополнительно даёт `AddAssign`/`SubAssign` — суперсет). `use std::ops::{Add, AddAssign, Sub, SubAssign}` удалён (других использований не было).
- **Kept (0)**: ничего сверх канона не оставлено. **Rect**: в файле отсутствует — мигрировать нечего. (`set_coord(x,y)`/`set_size(w,h)` в файле — методы `MenuBaseItem`, не `Point`/`Size`/`Rect`, не тронуты.)
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup-W3-B164 cargo test`): `test result: ok. 22 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`). Baseline до миграции — тот же счётчик 22.
