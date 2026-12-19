# W3-B165 — Table.cpp/Table.h → Rust (PASS 1)

Источник: `xash3d/mainui/controls/Table.cpp` (808 строк) + `Table.h` (193).
Крейт: `batches/W3-B165/` (`w3_b165`, edition 2021, ZERO deps, `src/lib.rs`).
cargo test по ТЗ не гонялся (PASS 1, центральный прогон у оркестратора);
файл прогнан только через rustfmt (парсинг).

## Done (реальная логика, не стабы)

- `MenuTable<M: TableModel>` — все поля Table.h: заголовки/колонки (16, bounds-проверки
  как в C++), fixed/dynamic ширины, суммы flFixedSumm (×scaleX в VidInit)/flDynamicSumm,
  картинки стрелок (дефолты UI_UPARROW*/UI_DOWNARROW*), фон, сортировка
  (-1 = нет сортировки; SetSortingColumn/SwapOrder/DisableSorting с семантикой
  «Sort()==false → -1», disable → column=-1, ascend=true), iTopItem/iNumRows,
  highlight/curItem, sliding, геометрия header/box/arrows.
- `vid_init(env)`: iNumRows=(h-2*stroke)/char_h-1, автоширина 1/cols при width==0,
  header_h=char_h*1.75, arrow=24*scale (или 0 без скроллбара), позиции стрелок
  с framed-веткой, SetDefault-цвета (black/help/inputFg/inputText), outlineWidth
  при stroke==0. Quirk «adjust top только при iCurItem==0» сохранён.
- `move_view` — дословно с C++ quirk `iTopItem < abs(delta)` (шаг назад из середины
  сбрасывает в 0 и возвращает false); `move_cursor`; `set_current_index` —
  `bound(0, idx, rows)` включительно (индекс == rows допустим, как в C++).
- `key_down`: HOME/END/PGDN(+2)/PGUP(−2, как в C++)/стрелки/колесо мыши,
  DEL/BACKSPACE/AUX30 → on_delete_entry, K_MOUSE1: клик по треку скроллбара
  (ADAMIX) → sliding; scroll-to-current при !noscroll.
- `key_up`: K_MOUSE1 — стрелки MoveView(±5)+звук, клик по строке (starty..endy,
  переход/смена, двойной клик <200мс → on_activate_entry, m_iLastItemMouseChange),
  клик по заголовку при bAllowSorting → set/swap сортировки (цикл без break, как в C++);
  ENTER/AUX1/AUX31/AUX32 → on_activate_entry; sliding=false в начале.
  Возврат `TableKeyResult{handled, sound}`: handled⇔sound.is_some(),
  changed_event ⇔ sound Move/Null (C++ `_Event(QM_CHANGED)` при sound!=Buzz).
- `draw(env, sink)` полностью по Table.cpp: пересчёт iNumRows с cap по rows,
  highlight по курсору, фон (pic или fill, framed-ветка header+box),
  рамка header (LEFT|TOP|RIGHT) и box (flags=0) нужным цветом по фокусу,
  step/sbar size две ветки ADAMIX, drag-скролл по box и по ползунку
  (static ac_y → поля drag_accum_box/drag_accum_sbar, cursor_dy потребляется),
  подложка трека, sliding-логика (условие C++ дословно, включая `|| (dist/2)<(ch/2)`),
  стрелки (grayed/focus/pulse/highlight, focused-картинки при ItemAtCursor),
  строки под scissor: цвета/заливки selColor=PackRGB(80,56,24), highlight 0x80383838,
  grayed/inactive-ветки.
- `draw_line_header` (const char** вариант): fill, ширины колонок, null-заголовки
  (шаг p.x+=sz.w выполняется и при continue, как в for-цикле C++), иконка
  сортировки UI_ASCEND/UI_DESCEND additive (pos.y += font_ascent, ascend ещё −pic.h,
  текст сдвигается на pic.w), ETF_SHADOW/ETF_FORCECOL.
- `draw_line_row` (int line вариант): line/cell colors (перезапись textColor
  «текущей» колонки распространяется на следующие, как в C++), wrapped →
  без ETF_NOSIZELIMIT, CELL_TEXT через draw_string; картинки
  Default/Additive/Trans/Holes: scale=char_h/pic.h, выравнивание
  center/right, custom color → unpack_rgba иначе белый, отсутствующая
  картинка (pic_size=None) → пропуск строки-ячейки.
- Хелперы: pack_rgb/pack_rgba/pack_alpha/unpack_rgba, MenuColor (SetDefault/is_ok),
  Point/Size (+Scale/mul_f/add_vertical), cursor_in_rect (границы включительно, BaseMenu.cpp).
- Тесты (16): ctor-дефолты, bounds заголовков/ширин, геометрия VidInit,
  fixed_summ×scaleX и column_pixel_width, move_cursor/move_view(quirk),
  set_current_index (inclusive rows), сортировка supported/unsupported/swap/disable,
  key_down навигация+delete, key_up enter, мышь: строка+double-click,
  заголовок-sort-toggle, трек скроллбара→sliding, draw smoke (заголовки+8×3 строк,
  selColor, scissor), image-cell additive+center+scale, header sort-icon shift,
  set_model→update.

## Локальные трейты/типы (dedup — интегратор заменит общими)

- `TableModel` = CMenuBaseModel (model/BaseModel.h): update/columns/rows/cell_text
  обязательные; on_delete/on_activate/alignment(QM_LEFT)/cell_type(TEXT)/
  line_color/cell_colors/is_wrapped(true)/sort(false) с дефолтами C++.
  `ECellType` → `CellType` (repr i32, порядок C++). `GetLineColor/GetCellColors`
  → `Option<(color, force)>`.
- `TableDrawSink` = PIC_*/UI_FillRect/UI_DrawString/UI_DrawPic/
  UI_DrawRectangleExt/Scissor: pic_size(name)->Option<Size> объединяет
  PIC_Load+PIC_Size (None = не загрузилась); draw_image = PIC_Set+PIC_Draw*,
  `ImageDrawMode` = ERenderMode (Default/Additive/Trans/Holes).
- `TableEnv` = uiStatic/g_FontMgr/g_bCursorDown/cursorDY: курсор, real_time_ms,
  font_ascent, is_item_at_cursor (this==parent.ItemAtCursor()), scale_x/y,
  outline_width.
- Константы-дубли (dedup): keydefs.h (K_*), Primitive.h (QMF_*/QM_*/ETF_*/
  EFocusAnimation), BaseMenu.h (UI_UPARROW*/UI_ASCEND/DESCEND, UI_PULSE_DIVISOR),
  BaseMenu.cpp цвета (uiColorBlack/Help/White/DkGrey, uiInputFg/TextColor) и
  звуки → `TableSound::{Move,Buzz,Null}` (uiSoundMove/uiSoundNull оба "" в C++).

## Отступления от C++ (безопасность Rust, поведение при валидной модели идентично)

- Нет модели: C++ разыменовывает NULL (краш); здесь rows=cols=0, no-op в key/draw.
- Колонок модели >16: C++ пишет за массив columns[16]; здесь clamp до 16.
- char_h==0 / dynamic_summ==0 / pic.h==0: защита от деления на 0 (вместо 0/UB).
- `m_bAscend` в C++ ctor не инициализируется — здесь false.
- Статические `ac_y` в Draw → поля экземпляра (две независимые ветки сохранены).
- Заголовки/фон/картинки хранятся String (C++ const char*), cell_text — &str модели.

## NEEDS (от интегратора/движка)

- Реализация `TableDrawSink` на движке (PIC_*, fill/string/rect/scissor) и
  `TableEnv` из uiStatic; шрифт QM_SMALLFONT в char_h (C++ ставит SetCharSize
  в ctor базы — здесь char_h задаёт сеттер set_frame).
- Dedup: свести константы K_*/QMF_*/QM_*/ETF_*/цвета/UI_* картинки к общим
  типам крейта меню, MenuColor/Point/Size — к общим Color/Coord.
- Звуки: TableSound::{Move,Buzz,Null} → реальные uiSound* (Move и Null сейчас
  оба ""; Buzz = launch_deny2.wav).
- Проверить при интеграции: flags=0 у draw_rectangle_ext для box — в движке
  это «все стороны» (дефолт UI_DrawRectangleExt), sink должен так трактовать.
- Pulse-цвет зависит от реального времени — при интеграционной проверке
  сравнивать с допуском/фиксированным real_time.

## FIX PASS (2026-12-12)

Было 16 passed / 1 failed → стало 17 passed / 0 failed (`cargo test` GREEN).
Суд по C++ (`xash3d/mainui/controls/Table.cpp:99-105`): реализация не виновата,
чинил тест. `downArrow.y = upArrow.y + h - arrow.h + 2*stroke` считается ДО
`upArrow.y += headerSize.h` (сдвигается только up), т.е. при pos.y=20,
stroke=2, h=100, arrow=24: 18+100-24+4=98. Тест ошибочно ждал
`35+100-24+4=115` (брал уже сдвинутый upArrow.y=35). Фикс: только
`vid_init_geometry` — ожидание 98 с пояснением; прод-код не тронут.

## DEDUP wave2D

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml`; сам `xtypes` не правился).

- **Заменено (2)**: `Point { x, y: i32 }`, `Size { w, h: i32 }` — локальные определения и `impl new`/`scale(&self,…)` удалены, `pub use xtypes::{Point, Size};` (канон тождествен, `const fn new` — суперсет).
- **Kept (0)**: ничего сверх канона не оставлено. Сверхканонные по имени/сигнатуре методы переписаны на канон в местах вызова (не оставлены локально): `Size::mul_f(s)` (2 вызова: `pic0.mul_f(..)`, `pic_size.mul_f(scale)`) → `scale(s, s)`; `Size::add_vertical(a: Size)` (1 вызов) → канон `add_vertical(a.h)` (`i32`). **Rect**: в файле отсутствует — мигрировать нечего.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup-W3-B165 cargo test`): `test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`). Baseline до миграции — тот же счётчик 17.
