# W3-B154 — Field.cpp (574) + Field.h (78)

Порт в standalone-крейт `w3_b154` (edition 2021, zero deps), `src/lib.rs`, inline-тесты.
PASS 1: только файлы в `batches/W3-B154/`; центральный `cargo test` — за оркестратором
(локально проверено с target вне батча: 34 passed, `Cargo.lock` после прогона удалён).

## API сделано (REAL, дословно по C++)

- `MenuField` (= `CMenuField`): байтовый буфер `[u8; 256]` с NUL-терминацией,
  `cursor`/`scroll` — байтовые индексы, `i_max_length` (usable = max-1),
  `b_allow_colorstrings=true`, `b_hide_input`, `b_numbers_only`, `sz_background`,
  `size=200x32`, `i_flags|=QMF_DROPSHADOW`, `e_text_alignment=QM_CENTER`.
- `init()` — `iMaxLength++`, вне (1,256) → 255. `set_buffer()` — `Q_strncpy(256)`
  (усечение до 255), cursor в конец, scroll reverse-cut. `clear()` — memset+cursor/scroll=0.
- `key_down(key) -> bool`: Shift+Ins/KP_Ins=paste; Ins=toggle overstrike (только
  K_INS, не KP); Left/Right/Home/End/Backspace/Del — memmove + UtfMoveLeft/Right;
  K_MOUSE1 — позиционирование курсора по клику (left/right/center, snap на границу
  символа left→right, клампы к len; `handled=true` даже вне rect). При handled:
  `SetCvarString(buffer)` + `_Event(QM_CHANGED)`.
- `char_input(key)` — ввод одного байта: ctrl-v=paste (побайтно через Char,
  внешнее событие не эмитится), ctrl-c=clear+return, ctrl-a/home и ctrl-e/end
  (см. quirks), гейты `^` (если colorstrings запрещены), numbersOnly (только
  `0..9`), `key<32`; letter-case (upper/lower, ASCII); overstrike (замена символа
  целиком с memmove хвоста при смене байтовой длины) / insert; `cursor>len` →
  NUL + reverse-scroll. Финал: SetCvarString + QM_CHANGED.
- `paste()` — clipboard побайтно в `char_input` (как `Char(str[i])` в C).
- `vid_init()` — база → cursor=len → scroll reverse-cut → `iRealWidth` (порядок quirk).
- `_event(ev)` — GOTFOCUS: EnableTextInput(true); LOSTFOCUS: false + VidInit;
  IMRESIZED: originalY (scaled или raw при QMF_DISABLESCAILING, + parent Y если
  не absolute) > `scrHeight-100*scaleY` → clamp `sc_pos.y`, иначе VidInit;
  всегда в конце `base_event(ev)`.
- `draw()` — полный порт: status-notify справа (`DrawSetTextColor` из
  `uiColorHelp` + `DrawConsoleString`), offscreen-skip если нет
  QMF_HASKEYBOARDFOCUS (иначе сдвиг вверх), видимость курсора через prestep,
  маска `*` по завершённым UTF-символам при bHideInput, фон pic/fill+rect,
  имя поля слева сверху, grayed/unfocused ранние выходы, курсор `_`/байт 11
  (overstrike) с миганием `(realTime & 499) < 250`, highlight/pulse анимации
  (`PackAlpha(base, 255*(0.5+0.5*sin(realTime/75)))`).
- `update_editable()` — `Q_strncpy(buffer, GetCvarString(cvar_name), iMaxLength)`
  (курсор НЕ трогает). `key_value_data()` — `maxchars`/`NumericInputOnly`/`textHidden`
  через `atoi`, иначе backend-хук базы. `link_cvar()` — STRING-тип, force-update →
  UpdateCvar → SetOriginalString → UpdateEditable; Editable-подмножество
  (`set_cvar_string` с обрезкой CS_SIZE=64, `set_original_string`, `write_cvar`
  при bUpdateImmediately) реализовано на поле.
- Свободные хелперы движка (dedup): `utf_move_left/right` (Con_UtfMove*,
  pos±1 без UTF-8 и полный state-machine декодер `UtfProcessor` =
  Con_UtfProcessCharForce без codepage), `color_strlen` (Utils.cpp, с его багом),
  `is_color_string`, `q_strncpy`, `atoi`, `unpack_rgb`/`pack_alpha`.
- `trait FieldBackend` (дефолтные `cut_text`/`get_text_wide_scaled` повторяют
  FontManager.cpp, включая SCALE_FONTS-масштаб и пропуск `^N`) +
  `trait FieldRender`. Готовая stub-реализация — `FixedFontBackend`
  (моноширинный шрифт, in-memory cvar/clipboard/keys/overstrike, запись DrawCall).
- C-имена сохранены алиасами: `Init/VidInit/KeyDown/Char/Draw/Paste/Clear/
  SetBuffer/UpdateEditable/KeyValueData/LinkCvar/_Event`.

## QUIRK'и оригинала сохранены (не «чинить» при dedup без решения)

1. Ctrl-A/Ctrl-E: ставят home/end, но НЕ return — в буфер вставляется байт
   0x01/0x05 (гейт `key<32` — элемент else-if цепочки, пропускается).
2. Ctrl-V/Ctrl-C: `changed=true`, но финальных SetCvarString/_Event на внешнем
   уровне нет (ранний return по `key<32`); у paste события эмитят вложенные Char'ы.
3. `VidInit`/`SetBuffer`: scroll считается по СТАРОМУ `iRealWidth` (при первом
   вызове 0 → scroll 0), `iRealWidth` пересчитывается после.
4. `K_RIGHTARROW`: относительный `maxIdx` (от `buf+iScroll`) сравнивается
   с абсолютным курсором.
5. `K_MOUSE1`: `iCursor = charpos + iScroll` (старый scroll, не newScroll);
   `remaining` перезаписывается вторым CutText. Клик вне поля — handled=true.
6. Backspace сдвигает scroll на один символ всегда (не только если scroll>cursor);
   `Char`-флаг `changed` выставляется, но нигде не читается.
7. `ColorStrlen`: `p++` до `UtfProcessChar(*p)` — первый символ не считается
   (`"ab"→1`, `"a"→0`); в Draw результат мёртвого начального `x` не используется.
8. `SetCvarString` сравнивает указатели (`string != m_szString`) — в C почти
   всегда копия+колбэк; здесь всегда. Cvar-строка режется CS_SIZE=64.
9. `m_bOverrideOverstrike` в C не инициализируется конструктором (мусор) и
   нигде не выставляется (только закомментированный TODO) — здесь `false`.
10. `UpdateEditable` усекает по `iMaxLength` как size для Q_strncpy (влезает
    max-1 символов), курсор/scroll не двигает. Отсутствие истории ввода в
    Field.cpp нет (история — консоль движка, не этот контрол).

## Stub / интеграция

- `FieldBackend`/`FieldRender` — локальные замены EngFuncs/g_FontMgr/uiStatic/
  gpGlobals/UI_Draw*/Host_Error (Host_Error по умолчанию panic! с тем же текстом).
  Реализаций движка в крейт нет; `FixedFontBackend` — только для тестов/стаба.
- `base_vid_init`/`base_event`/`base_key_value_data`/`on_cvar_change/write/get` —
  хуки CMenuBaseItem/CMenuEditable (dedup-батчи BaseItem/Editable): интегратор
  зовёт свои CalcPosition/CalcSizes и dispatch колбэков.
- `parent_render_y`/`absolute_positioned`/`is_item_at_cursor`, цвета
  `color_help/white/dk_grey`, `input_bg/fg_color` — поля-инжекции вместо
  глобалок/parent-указателя; выставляет интегратор (в Draw без родителя C
  разыменовывал бы null — здесь просто флаг).

## NEEDS (dedup)

- **dedup**: `Point`/`Size` — минимальные копии из Primitive.h (канон — W3-B140);
  константы `QMF_*`/`QM_*`/`ETF_*`/`LetterCase`/`FocusAnimation`/коды клавиш
  `K_*`/события `QM_*` — копии Primitive.h/BaseMenu.h/EventSystem.h/keydefs.h;
  при слиянии заменить общими определениями, значения совпадают 1:1.
- **dedup**: `cut_text`/`get_text_wide_scaled` дефолты в `FieldBackend` — это
  логика FontManager.cpp; при интеграции backend поверх настоящего FontManager
  переопределяет методы, дефолт нужен только стабам. `font_tall<=0` в дефолте
  трактуется как масштаб 1 (stub-контракт, в CPF высота шрифта всегда > 0);
  height<=0 в C давал деление на ноль (UB) — здесь без масштаба.
- **dedup**: `UtfProcessor`/`utf_move_*`/`color_strlen`/`q_strncpy`/`atoi` —
  копии движковых (console.c/Utils); `m_szString`-семантика Editable (CS_SIZE)
  сохранена локально на поле.
- Интегратору: один backend на UI-поток; перед `draw` выставить
  `is_item_at_cursor`/`sc_*` (CalcPosition/CalcSizes из BaseItem-батча) и цвета;
  `char_size`/`font` — из SetCharSize базового класса (здесь 0 до выставления).

## Тесты (34 inline)

ctor/init-границы, vid_init-quirk, insert/mid/backspace/del, home/end/left/right,
unhandled key, UTF-8 шаги курсора + не-UTF8 режим, overstrike (+toggle Ins,
мультибайтная замена), max-length, numbersOnly/^ гейты, ctrl-c/v, ctrl-a/e quirk,
Shift+Ins paste, letter-case, right-arrow scroll quirk, mouse-click
(left/center/вне rect), KeyValueData+atoi, link_cvar/update_editable усечение,
set_buffer 255, focus-события, IMRESIZED clamp/vid_init (+DISABLESCAILING),
draw (focus/blink-фазы/overstrike-курсор, grayed/unfocused/background,
hide-mask по символам, scroll-окно, status-notify, pulse alpha=127@rt=0,
highlight, offscreen-skip), color_strlen quirk, cut_text fwd/rev/цвета,
utf-хелперы границы, clear, immediate cvar write.

## DEDUP wave2

- Итог: **kept-local: impls**.
- `Point`/`Size` оставлены локально: inherent impl за пределами канона (`ZERO` у обоих, `scale_with()` у `Point`) — orphan rule. В `lib.rs` у `Point` оставлена пометка `kept-local: impls`. `Rect` в батче нет.
- В `Cargo.toml` добавлена зависимость `xtypes = { path = "../../xash3d-rs/xtypes" }`.
- Проверка: `CARGO_TARGET_DIR=/tmp/opencode/dedup2b-W3-B154 cargo test` — `34 passed; 0 failed` (+ doc-tests 0).

## DEDUP wave2-retry

Канон: `xash3d-rs/xtypes` (`Point{x:i32,y:i32}`, `Size{w,h}`).

- **Заменено (2)**: `Point`, `Size` — локальные определения удалены, `pub use xtypes::{Point, Size};`. Локальные `ZERO`/`new`/`scale_with` идентичны каноническим (единственный call-site `self.pos.scale_with(...)` без изменений).
- **Оставлено локально (0)**: нет.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup-W3-B154 cargo test`): `test result: ok. 34 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`).

## FULL MENU (2026-12-19)

Аудит против `controls/Field.cpp/.h`: REAL `CMenuField` (буфер 256, key_down/char/paste, vid_init, draw с курсором/маской, link_cvar STRING). Стаб: `FixedFontBackend` — готовая stub-реализация шрифта/рендера для тестов.

Изменений нет (аудит-only): главное меню полей ввода не содержит (PlayerSetup/ServerBrowser).

Тесты: `34 passed; 0 failed; 0 ignored` (baseline, `CARGO_TARGET_DIR=/tmp/opencode/rt-b154menu2 cargo test`).

Спека для W3-B127: `FieldBackend/FieldRender` поверх `FontBackend+UiBackend` (cut_text/get_text_wide_scaled — FontManager). Для W2-B019: не нужен.
