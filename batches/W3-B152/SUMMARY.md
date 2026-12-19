# W3-B152 — порт `xash3d/mainui/controls/CheckBox.{cpp,h}` (204 + 85 строк)

Крейт: `w3_b152`, edition 2021, ZERO deps, только `batches/W3-B152/`
(`Cargo.toml`, `src/lib.rs`, `SUMMARY.md`). PASS 1: записаны только
файлы, центральный `cargo test` — за оркестратором.
FIX PASS (2026-12-12): центральный прогон 20 passed / 2 failed → стало
22 passed / 0 failed (`cargo test` GREEN). Прод-код не менялся — виноваты
были тесты, сверено с C++: (1) `draw_text_flags_shadow_only_with_dropshadow`
ожидал `fl=6` без dropshadow, но по `BaseMenu.h:176-181`
`ETF_FORCECOL=BIT(0)=1`, `ETF_NOSIZELIMIT=BIT(2)=4` → `4|1=5`
(`CheckBox.cpp:137`); (2) `draw_focused_variants` после `key_up` ожидал
checked, но `KeyUp` при `!bChangeOnPressed` тогглит `bChecked`
(`CheckBox.cpp:81-84`) — тест теперь фиксирует тоггл и сам восстанавливает
`b_checked=true` для ветки `QM_NOFOCUSANIMATION`.

## API done (REAL)

- `CMenuCheckBox` (плоская структура: поля `CMenuBaseItem` +
  `CMenuEditable`, используемые парой, сплющены — наследования нет):
  - `new()`/`Default` — 1:1 конструктор: `SetCharSize(QM_DEFAULTFONT)`
    (font=1, charSize=26), `SetSize(32,32)`, картинки
    `cb_empty/cb_over/cb_down/cb_checked/cb_disabled`,
    `b_checked=false`, `e_focus_animation=QM_HIGHLIGHTIFFOCUS`,
    `i_flags|=QMF_DROPSHADOW`, `b_change_on_pressed=false`,
    `color_base=color_focus=uiColorWhite` (через `assign`, `init=true`),
    `i_mask=0`, `b_invert_mask=false`, `e_text_alignment=QM_TOPLEFT`.
  - `set_picture(empty, focus, press, check, grayed)` — порядок
    параметров как в C++.
  - `vid_init(renderer)`: `color_text.set_default(uiColorHelp)`,
    `m_sc_text_pos = (m_scPos.x + m_scSize.w*1.5f, m_scPos.y)`
    (усечение float→int как в C++), `m_sc_text_size.w =
    GetTextWideScaled(...)`, `.h = m_scChSize`.
  - `key_up(key, engine) -> bool` / `key_down(key, engine) -> bool` —
    общий гейт: `K_MOUSE1` только при `QMF_HASMOUSEFOCUS`,
    `K_ENTER|K_KP_ENTER|K_AUX1` только без `QMF_MOUSEONLY`, звук
    `uiSoundGlow`; KeyUp: `_Event(QM_RELEASED)` → при
    `!b_change_on_pressed` toggle + `SetCvarValue` + `_Event(QM_CHANGED)` +
    звук; KeyDown зеркально (`QM_PRESSED`, `b_change_on_pressed`).
    Возврат = гейт сработал. `_Event` ставит `m_b_pressed`
    (pressed=true / released=false) до диспатча — как `BaseItem::_Event`.
    `PlayLocalSound` гейтится `QMF_SILENT` (переключение при этом всё
    равно происходит, как в оригинале).
  - `draw(renderer, is_current_selected)`: подпись всегда
    (`ETF_NOSIZELIMIT|ETF_FORCECOL`, `ETF_SHADOW` при дроп-шадови);
    статус при `szStatusText && QMF_NOTIFY` — x = `290*scaleX+pos.x`
    при непустом имени, иначе `size.w + 16*scaleX + pos.x`,
    y = `pos.y + size.h/2 - ConsoleCharacterHeight()/2`, цвет
    `UnpackRGB(uiColorHelp)`; далее ветки: `QMF_GRAYED` → серая
    картинка белым и return; «нет фокуса» (`MOUSEONLY` без мыши ИЛИ
    не выбран курсором) → empty/check цветом `color_base`;
    focused: pressed → press-пикча; `HIGHLIGHTIFFOCUS`+checked →
    press-пикча + focus-пикча аддитивно `uiInputTextColor`,
    unchecked → focus-пикча `color_focus`; иначе checked→check,
    иначе→empty.
  - `update_editable(engine)`: `b_checked = GetCvarFloat(cvar_name) != 0.0`.
  - `bit_mask_cb(&mut u32)` + свободная `bit_mask_cb_value(...)` —
    дословно `!bInvertMask == bChecked ? |= iMask : &= ~iMask`.
  - Подмножество `CMenuEditable` (REAL, value+string): `link_cvar`
    (форсит `CVAR_VALUE`) / `link_cvar_typed`, `reload`,
    `set_cvar_value`/`set_cvar_string` (обрезка до `CS_SIZE-1`=63),
    `set_original_value/string`, `update_cvar` (с сохранённым квирком:
    при `onCvarGet` `haveUpdate=false` → `UpdateEditable` не зовётся),
    `reset_cvar`, `write_cvar` (хук `onCvarWrite` подавляет запись
    в движок), `discard_changes`; акцессоры `cvar_name/value/string/type`,
    `is_pressed`, `set_grayed/toggle_grayed`, `set_char_size`
    (фонт `fs+1`, высоты 26/20/40), `set_coord/size/rect`,
    `set_name_and_status`, сеттеры масштабированных полей.
- Трейты (dedup): `CheckBoxEngine` — `get_cvar_float/string`,
  `cvar_set_value/string`, `play_local_sound`, `emit_event`,
  хуки `on_cvar_value/string_change`, `on_cvar_write_value/string`
  (bool = обработан), `on_cvar_get` (bool); все методы с дефолтами,
  есть `NullEngine`. `CheckBoxRenderer` — `text_wide_scaled`,
  `draw_string`, `draw_pic`, `console_character_height`,
  `draw_set_text_color`, `draw_console_string`, `scale_x`; есть
  `NullRenderer` (stub-приёмник: рисует ничего, ширина 0, scaleX=1.0).
- Константы/типы (dedup): картинки `UI_CHECKBOX_*`, `UI_SOUND_GLOW`,
  цвета `UI_COLOR_WHITE/HELP`, `UI_INPUT_TEXT_COLOR`, ключи
  `K_ENTER/K_KP_ENTER/K_AUX1/K_MOUSE1`, `QMF_*`, `ETF_*`, `QM_*`
  выравнивания, `CS_SIZE`; enum'ы `EFontSizes`, `EFocusAnimation`,
  `ERenderMode`, `MenuEvent` (1..6), `CvarType` (нуль = `CVAR_STRING`,
  как value-init базы); `Point`/`Size`, минимальный `CColor`
  (`set/set_default/is_ok/assign/to_rgba`, квирк `init=false` у
  конструкторов), `unpack_rgb`, `HFont=i32`.
- Тесты: 22 в `#[cfg(test)]` — конструктор, гейты клавиш/мыши,
  порядок событий+звука, silent, changeOnPressed, update/link_cvar
  (включая квирк `onCvarGet`), immediate-write и хук записи,
  таблица `BitMaskCb`, геометрия `VidInit`, все ветки `Draw`
  (grayed/no-focus/highlight/pressed/no-highlight, статус-позиции,
  textflags), `SetPicture`, string-cvar с обрезкой, `UnpackRGB`.

## Stub / отклонения

- `NullEngine`/`NullRenderer` — заглушки-приёмники (логика чекбокса
  не stub); реальный рендер/движок — за интегратором.
- Колбэк-хуки editable идут через трейт движка и не получают
  `&mut CMenuCheckBox` (в C++ — `callback(this)`): интегратор,
  которому нужен мутирующий доступ из `onCvarChange/Get/Write`,
  адаптирует сигнатуры при dedup.
- `draw(..., is_current_selected: bool)` заменяет
  `this != m_pParent->ItemAtCursor()`; без родителя C++ разыменовывает
  null (UB), здесь — просто «не выбран».
- Незалинкованный cvar: C++ передаёт `NULL` в `GetCvarFloat`
  (UB), здесь — пустое имя.

## NEEDS

- **Dedup типы**: `Point`/`Size` — канон W3-B140 (там `Size::operator==`
  игнорирует `h`; здесь корректный `==` — заменить каноническим,
  тесты на баг не завязаны); `CColor` — канон W3-B132 (здесь урезана
  до `rgba/set/set_default/is_ok`); `EFocusAnimation`/`ERenderMode`/
  `QMF_*`/`ETF_*`/`MenuEvent`/`EFontSizes`/`HFont`/`unpack_rgb`/
  цвета-и-ключи — каноны `Primitive.h`, `EventSystem.h`,
  `FontRenderer.h`, `Utils.h`, `BaseMenu.*`, `keydefs.h`; трейты
  `CheckBoxEngine`/`CheckBoxRenderer` слить с общими
  `EngFuncs`/рендер-трейтами интегратора.
- **`VidInit` базы**: `CalcPosition`/`CalcSizes` (`BaseItem.cpp`) и
  дефолты цветов базы не портированы (живут вне пары; нужны
  `uiStatic.scaleX/Y`, parent-offset, screen size) — фреймворк
  выставляет `m_scPos/m_scSize/m_scChSize` сеттерами до `vid_init`
  (в конструкторе чекбокса они нули, как `Point()/Size()` в C++).
- **`QM_DEFAULTFONT`**: здесь ветка без `CLIENT_DLL` (=0, font=1);
  под `CLIENT_DLL` в C++ он равен 1 (font=2) — интегратор сверяет
  со своей сборкой mainui.
- **События**: `_Event(QM_RELEASED)` в C++ выбирает
  `onReleasedClActive`, если активен клиент (`CL_IsActive`) —
  решение за `emit_event` интегратора.
- **Картинки/имена**: `const char*` оригинала → owned `String`
  (`Option<String>` для `szStatusText=NULL`); при dedup на
  интернированные строки интегратор может заменить на `&'static str`.

## DEDUP wave2

- Итог: **kept-local: impls**.
- `Point`/`Size` оставлены локально: inherent impl за пределами канона (`scale_with()` у обоих типов) — orphan rule. В `lib.rs` у `Point` оставлена пометка `kept-local: impls`. `Rect` в батче нет.
- В `Cargo.toml` добавлена зависимость `xtypes = { path = "../../xash3d-rs/xtypes" }`.
- Проверка: `CARGO_TARGET_DIR=/tmp/opencode/dedup2b-W3-B152 cargo test` — `22 passed; 0 failed` (+ doc-tests 0).

## DEDUP wave2-retry

Канон: `xash3d-rs/xtypes` (`Point{x:i32,y:i32}`, `Size{w,h}`).

- **Заменено (2)**: `Point`, `Size` — локальные определения удалены, `pub use xtypes::{Point, Size};`. Локальные `new`/`scale_with` идентичны каноническим (`scale_with(self, f32, f32)` у обоих); вызовов `scale_with` в файле не было.
- **Оставлено локально (0)**: нет.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup-W3-B152 cargo test`): `test result: ok. 22 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`).

## FULL MENU (2026-12-19)

Аудит против `controls/CheckBox.cpp/.h`: REAL `CMenuCheckBox` (ctor 32x32, vid_init text-pos, key_up/down toggle+SetCvarValue+звук, draw подпись+статус). В главном меню не используется (Configuration-экраны).-Стабы: только швы renderer/engine трейтами.

Изменений нет (аудит-only, вне FULL MENU периметра).

Тесты: `22 passed; 0 failed; 0 ignored` (baseline, `CARGO_TARGET_DIR=/tmp/opencode/rt-b152menu2 cargo test`).

Спека для W3-B127: при интеграции экранов Configuration подключить renderer-трейт к `UiBackend::draw_string`. Для W2-B019: не нужен.
