# W3-B163 — SpinControl (CMenuSpinControl)

Оригинал: `xash3d/mainui/controls/SpinControl.cpp` (369 строк) + `SpinControl.h` (71 строка).
Крейт: `batches/W3-B163/`, пакет `w3_b163`, edition 2021, zero deps, один `src/lib.rs` (1396 строк, из них ~510 — тесты).

## Сделано (реальная логика, не заглушки)

Конструктор и все методы класса — 1-в-1 по C++, включая порядки следования и граничные/бажные места:

- `new()` — дефолты из cpp:23-38: min=0, max=1, cur=0, range=0.1, precision=0, display="", фон=None, стрелки `UI_LEFTARROW`/`UI_LEFTARROWFOCUS`/`UI_RIGHTARROW`/`UI_RIGHTARROWFOCUS` (`gfx/shell/larrowdefault|larrowflyover|rarrowdefault|rarrowflyover`), `text_alignment=QM_CENTER`, `focus_animation=QM_HIGHLIGHTIFFOCUS`, `i_flags|=QMF_DROPSHADOW`.
- `vid_init()` — только спинная строка `colorBase.SetDefault(uiColorHelp)` (она в C++ идёт *перед* BaseClass::VidInit, поэтому Help побеждает базовый prompt-цвет; сам `SetDefault` — no-op, если цвет уже выставлен).
- `key_down(key, host)` — стрелки + KP-стрелки, блокировка при `QMF_MOUSEONLY`; хвост: `QM_PRESSED`, при не-buzz — `Display()`+`QM_CHANGED`, затем звук.
- `key_up(key, host)` — K_MOUSE1/K_MOUSE2 при `QMF_HASMOUSEFOCUS`, клик по левой/правой стрелке. Геометрия — *масштабированная* (`outline*2*scaleX/Y`, float→int trunc), `left.y` в плюс-минус как в C++ (минус `outline*scaleY`). Проверки `QMF_MOUSEONLY` здесь нет (как в оригинале). Хвост: `QM_RELEASED` (+`QM_CHANGED` при не-buzz).
- `move_left/move_right` (приватно) — шаг `range`, кламп на min/max, на границе buzz. Звук — enum `SpinSound::{Move,Buzz}` (C++ сравнивает *указатели* на `uiSoundMove`/`uiSoundBuzz`, не строки; значения `""` и `"media/launch_deny2.wav"` — BaseMenu.cpp:61,64).
- `draw(host)` — все ветки cpp:144-243 в исходном порядке вызовов: notify-текст справа при `QMF_NOTIFY` (цвет `UnpackRGB(uiColorHelp)`, x = pos.x+size.w+16*scaleX, y = pos.y+h/2−charHeight/2), подпись-имя слева (`y = pos.y − chSize*1.5`, `ETF_FORCECOL`, цвет Help), геометрия стрелок — *немасштабированная* (`outline` без scale), фон: картинка (`UI_COLOR_WHITE`) либо `fill(black)+rectangle(inputFg)`, далее grayed (тёмно-серый текст/стрелки, scissor, return), no-focus (colorBase, return), focus+highlight (colorFocus в центре, focus-стрелки по курсору), focus+pulse (`PackAlpha(colorBase, 255*(0.5+0.5*sin(realTime/75)))`), no-focus-animation — ничего после фона.
- `update_editable()` — `CVAR_STRING→SetCurrentValue(CvarString())`, `CVAR_VALUE→SetCurrentValue(CvarValue())` (кешированные значения Editable, не движок).
- `setup_range(min,max,range)` и `setup_model(model)` — обе перегрузки `Setup`: модельная даёт min=0, max=rows−1, range=1.
- `set_current_value(float)` — cur + `Display()`.
- `set_current_value_str(&str)` — поиск по модели `0..=(int)max` через `strcmp`; нашёл — cur=index+Display; не нашёл — cur=−1, строка в cvar-store и в display-буфер *без* Display(); нет модели — немедленный return (C++ ASSERT+проверка).
- `set_display_precision`, `force_display_string` (CS_SIZE-1 = 63 симв., как `Q_strncpy`/`snprintf` в буфер `char[64]`).
- `display()` (приватно) — без модели: `SetCvarValue(cur)` + `snprintf("%.*f")`; с моделью: текст `(int)cur`, зеркалирование по типу (`CVAR_STRING→SetCvarString(text)`, `CVAR_VALUE→SetCvarValue(cur)`). Отрицательный precision: C трактует как «не задана» (6 знаков) — повторено.
- Геттеры `get_current_value`, `get_current_string` (None без модели) + акцессоры своих полей (min/max/range/precision/display/background/стрелки/model).

Dedup-минимумы (помечены `dedup` в коде): `Point`/`Size` (Primitive.h), `Color` с `SetDefault` (Color.h), `cursor_in_rect` инклюзивная (BaseMenu.cpp:149-156), `unpack_rgb`/`pack_alpha` (Utils.h), константы цветов/звуков/клавиш (keydefs.h:130,131,163,165,241,243)/пиксов, `QMF_*`/`ETF_*`/`QM_*`, `FocusAnimation`/`MenuEvent`/`CvarType`. Трейт `BaseArrayModel { get_text, get_rows }` + финальные `get_cell_text`/`get_columns` (BaseArrayModel.h/BaseModel.h). Трейт `SpinControlHost` — все вызовы движка/отрисовки/`_Event`/`uiStatic` (курсор, scale, outline, realTime, console height, scissor, draw_string/pic/fill/rect, `is_item_at_cursor` вместо `m_pParent->ItemAtCursor()`).

## Стаби/упрощения (честно)

- Подмножество `CMenuEditable` (нужно спину): поля `cvar_type/cvar_value_store/cvar_string_store/cvar_name`, `cvar_value()/cvar_string()/get_cvar_type()/set_cvar_value()/set_cvar_string()` двигают только кеш. `link_cvar()` — **стаб**: только сохраняет имя+тип, без `UpdateCvar()` из движка.
- `StringListModel` (owned `Vec<String>`) — минимальный dedup-тип вместо настоящего `CStringArrayModel` (параллельный .h/.cpp, не этот батч); out-of-range возвращает `""` (у оригинала `Con_Printf` + off-by-one `line > m_iCount`).
- `set_background()` — Rust-only сеттер: в C++ сеттера нет, `m_szBackground` навсегда NULL, ветка картинки в Draw мертва; сеттер добавлен только чтобы ветка была достижима/тестируема.
- C++ владеет моделью указателем (non-owning); Rust `setup_model` забирает владение (`MenuSpinControl<M: BaseArrayModel>`), `model()/model_mut()` дают доступ.
- `ASSERT` в Display — `debug_assert!` (диапазон cur); в `set_current_value_str` — ранний return без модели.

## NEEDS (на дедуп с соседними батчами)

- `CMenuBaseItem::VidInit` (CalcPosition/CalcSizes/*m_scPos/m_scSize/m_scChSize*/базовые цвета) — поля выставляются снаружи через pub-поля `sc_pos/sc_size/sc_ch_size`; `font` — непрозрачный `u32`.
- Диспатч `_Event` в колбэки (`onPressed/onChanged/onReleased`) и `PlayLocalSound` движка — только sink в `SpinControlHost` (гейт `QMF_SILENT` сохранён в контроле).
- `CMenuEditable` целиком: `UpdateCvar`/вытягивание из движка, `onCvarChange`, `bUpdateImmediately→WriteCvar`, original-значения, `ResetCvar/DiscardChanges` — не портированы (не нужны спину сверх кеша).
- Реальные `UI_Draw*`/`UI_CursorInRect`/`UI::Scissor`/`EngFuncs::*` и глобалы `uiStatic`/`uiColor*` (BaseMenu) — за трейтом хоста; константы цветов — значения по умолчанию из BaseMenu.cpp:68-77.
- `sinf` vs `f32::sin` в pulse — расхождение на уровне ULP, на цвет не влияет.

## Проверка

23 юнит-теста в `src/lib.rs` (PASS 1: написаны, не запускались — центральный `cargo test` за оркестратором): дефолты ctor, vid_init-семантика SetDefault, move-клампы/buzz на границах, MOUSEONLY, SILENT, KeyUp-геометрия (границы включительно, scale 2×1.5), setup_model+поиск строки (hit/miss/no-model), форматирование float (precision 2/0/отрицательный), зеркалирование по типу cvar в модельном Display, update_editable (оба типа), усечение ForceDisplayString до 63, все ветки Draw (grayed/no-focus/highlight/pulse-time0/background/no-animation/notify+подпись) на записывающем хосте, хелперы cursor/color, финальные методы модели, приватные move_left/right.

## Счёт

Файлов: 3 (`Cargo.toml`, `src/lib.rs`, `SUMMARY.md`). Публичных методов/функций: 44 `pub fn` + трейты `BaseArrayModel` (4 метода), `SpinControlHost` (17 методов) + 5 enum + хост-структуры. Тестов: 23.

## FIX PASS W3-B163 — literal out of range for i32

- `0xAABBCCDD` → `0xAABBCCDDu32` в 4 `format!`-ассертах (`src/lib.rs:1269,1270,1287,1288`). Цвет в C и в порте — `u32` (`Color.rgba`, `draw_pic(color: u32)`), поэтому суффикс `u32`, а не каст к `i32` (тот менял бы `{:#010x}`-вывод и не матчился бы с записанным хостом).
- После компиляции вскрылись 2 ранее не запускавшихся падавших теста; реализация не тронута, тесты приведены к C++: `key_up_buzz_at_bound…` — курсор 100→101 (KeyUp `left.x = m_scPos.x + UI_OUTLINE_WIDTH*scaleX`, SpinControl.cpp:109-110; 100 — геометрия Draw, не KeyUp), `update_editable_pulls…` — добавлен `cvar_type = CvarValue` перед `set_cvar_value` (дефолт — `CVAR_STRING`, свитч в UpdateEditable cpp:277-288).
- `cargo test` GREEN: 23 passed, 0 failed (doc-tests 0). Счёт не изменился: файлов 3, `pub fn` 44, тестов 23; `src/lib.rs` 1397 строк (+1 строка в тесте).

## DEDUP wave2D

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml`; сам `xtypes` не правился).

- **Заменено (2)**: `Point { x, y: i32 }`, `Size { w, h: i32 }` — локальные определения удалены, `pub use xtypes::{Point, Size};` (публичные имена сохранены). Локальных impl на `Point`/`Size` не было (голые структуры). Доступы к полям и литералы `Point{x,y}`/`Size{w,h}` без изменений.
- **Kept (0)**: ничего сверх канона не оставлено. **Rect**: в файле отсутствует (ни определения, ни flat-доступов) — мигрировать нечего.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup-W3-B163 cargo test`): `test result: ok. 23 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`). Baseline до миграции — тот же счётчик 23.
