# W3-B198 — TouchButtons.cpp → Rust (PASS 1)

Источник: `xash3d/mainui/menus/TouchButtons.cpp` (573 строки)
Крейт: `w3_b198`, edition 2021, zero deps, `src/lib.rs` (1771 строка с тестами).

## DONE (REAL-логика)

- `ButtonListModel` / `TouchButtonEntry`: фиксированный массив на `UI_MAXGAMES=1024`,
  поля `[128]` с `Q_strncpy`-обрезкой (127 симв.), `colors[4]`, `flags`,
  гейт `getting_list` в `add_button_to_list`, счётчик `count` (`m_iCount`),
  `update`: `!initialized` → no-op; иначе сброс счётчика, `ClientCmd(true,"")`,
  `getting_list=true`, `ClientCmd(true,"touch_list\n")`, `getting_list=false`.
- `CMenuTouchButtons::update_fields`: выбранная строка → `selected_name` ([256]),
  слайдеры R/G/B/A из байтов цвета, `curflags` + 6 чекбоксов по битам
  `TOUCH_FL_*`, очистка поля имени, текстура+команда в поля, `update_texture`.
- `update_texture`: пусто или `#...` → `preview.texture_id=0`, иначе `pic_load`.
- `update_sp`/`update_mp`: взаимоисключение SP↔MP с гашением парного чекбокса.
- `bit_mask_cb` (`CheckBox.h:65`): `!invert == checked` → set/clear маски;
  хелперы `set_hide/additive/lock/precision_checked` (маски из `_Init`).
- `save_button`: `com_escape_command(cmd,256,scripting)` (`Utils.cpp:601`, `$`
  удваивается только при `(int)cmd_scripting != 0`, бюджет `len` как в C).
  Новое имя: `touch_addbutton`+`touch_setflags`+`touch_setcolor` (false,false,true),
  имя очищается; иначе `touch_settexture`+`touch_setcommand`+`touch_setflags`+
  `touch_setcolor`. В конце `model.update`.
- `delete_button` (`touch_removebutton`, true), `reset_buttons`
  (`touch_removeall` false + `touch_loaddefaults` true), оба + `model.update`.
- `draw_color`: `blue|green<<8|red<<16|alpha<<24` → `fill_rect` цвета.
- `draw_preview`: рамка `0xFFC0C0C0` (x-2,y-2,w+4,h+4), заливка `0xFF808080`,
  `pic_set(tex,r,g,b,a)`, `additive.checked ? pic_draw_additive : pic_draw_trans`.
- `open_file_dialog`: `npatterns=7`, заполнены только `[0..6)`
  (`touch/*.tga`, `touch_default/*.tga`, `gfx/touch/*`, `gfx/vgui/*`,
  `gfx/shell/*`, `*.tga`), `preview=true`, `valid=true` — баг оригинала сохранён.
- `file_dialog_callback[_with_result]`: успех → результат в поле текстуры + `update_texture`.
- `remove_msg_box`/`reset_msg_box`: тексты `Delete selected button?` /
  `Reset all buttons?`, `confirm_msg_box` диспатчит в delete/reset.
- `exit_menu_cb(cmd)`: `client_cmd(false,cmd)` + hide; `press_done`/`press_cancel`
  с extra `touch_writeconfig\n`/`touch_loadconfig\n`; `press_save/select/editor/reset/remove`.
- `init` (`_Init`): banner `ART_BANNER`, Done/Cancel (PC_DONE=19/PC_CANCEL=14),
  слайдеры 0..255 шаг 1 + `QM_PULSEIFFOCUS`, маски чекбоксов, картинки
  Save/Editor/Select/Reset (`gfx/shell/btn_touch_*`), поля с `iMaxLength=255`,
  `texture` выровнено `QM_RIGHT`, `update_fields` в конце, `msg_box.link`,
  порядок `AddItem` (25 айтемов) в `items`.
- `vid_init(width)` (`_VidInit`): все координаты 1-в-1, `sliders_x=width-344`,
  `fields_w=max(205, 205+width-1024)`, `SetCoord`/`SetRect` как в оригинале.
- Свободные: `ui_touch_buttons_precache` (`PIC_Load` баннера + `getting_list=false`),
  `ui_touch_buttons_menu` (get-list + show), `ui_touch_buttons_get_button_list`;
  stub-ветка `XASH_DISABLE_FWGS_EXTENSIONS`: `*_disabled_stub()` — пустые.
- Константы `TOUCH_FL_*` (mobility_int.h), `PC_*` (BtnsBMPTable.h), `HIMAGE=i32`.
- Юнит-тесты (21): флаги, escape, гейт/trunc/overflow модели (overflow в C — UB,
  здесь игнор), update-noop, init/порядок айтемов, vid_init на 800/1024/1400,
  update_fields (вкл. пустой список), SP/MP, BitMaskCb+invert, `#`-текстура,
  save new/existing/scripting, delete/reset, упаковка цвета+превью, file-dialog
  (включая пустой 7-й паттерн), msgbox, exit/done/cancel/editor, precache/menu, кламп слайдера.

## STUB / dedup (локальные минимальные типы, помечены `dedup` в коде)

- Трейт `TouchButtonsEngine` вместо `EngFuncs::*`/`UI_FillRect`/
  `UI_FileDialog_Menu`/`UI_TouchEdit_Menu`/`Show`/`Hide`/`GetCvarFloat`.
- Виджеты-состояния `PicButtonState`/`SliderState`/`CheckBoxState`/`FieldState`/
  `TableState`/`BannerState`/`BackgroundState`/`ColorPreviewState`/
  `ButtonPreviewState` вместо классов фреймворка; `Picture::{Index,Path}` —
  `PC_*`-индексы vs строковые пути.
- `Rect`/`Point`/`Size` — склейка `m_scPos`+`m_scSize`; размер после
  `SetCoord` останется 0 (считает фреймворк интегратора).
- `FileDialogState` вместо глобалки `uiFileDialogGlobal`, `YesNoMessageBoxState`
  с enum-экшеном вместо `VoidCb`-указателей; `L(...)` — строки как есть.
- `uiStatic.width` — параметр `vid_init(width)`.

## NEEDS (интегратор)

1. Синхронный колбэк `touch_list`: в C++ `ClientCmd(TRUE,"touch_list\n")`
   синхронно вызывает `AddTouchButtonToList` в глобальный `uiTouchButtons`.
   В Rust движок при выполнении этой команды должен (вне заимствования меню)
   дёрнуть `CMenuTouchButtons::add_touch_button_to_list` на глобалку/синглтон;
   голый `model.update(engine)` сам записи не получит (в тестах это
   симулируется вручную установкой `getting_list`).
2. Реальные виджеты: заменить `*State` на канонические `CMenuPicButton`/
   `CMenuSlider`/`CMenuCheckBox`/`CMenuField`/`CMenuTable`/`CMenuYesNoMessageBox`/
   `CStringArrayModel` из соседних батчей (dedup), подключить события
   `onChanged`/`onReleased` к хелперам `set_*_checked`, `press_*`, `confirm_msg_box`.
3. `ADD_MENU(menu_touchbuttons, ...)` — зарегистрировать precache/menu;
   при сборке без FWGS-ext — stub-функции.
4. Геометрия фреймворка: `SetCoord` у кнопок/слайдеров/чекбоксов должен
   дополниться размерами (`CalcSizes` в базовых классах).
5. Слияние `Point`/`Size`/`Rect`, `HIMAGE`, `PC_*`, `QM_*` с каноническими
   определениями других батчей.

## FIX PASS (2026-12-12)

Было 20 passed / 1 failed → стало 21 passed / 0 failed (`cargo test` в `batches/W3-B198/`, doc-tests 0). Только `batches/W3-B198/` (+ лог `## W3-B198` в `BATCH_TEST_REPORT2.md`), прод-код не тронут — чинил тест.

Суд по C++: реализация не виновата. `UpdateSP`/`UpdateMP` (`TouchButtons.cpp:263-289`) один в один как в Rust (`update_sp`/`update_mp`): checked → set свой бит, clear парного, `mp/sp.bChecked=false`; unchecked → clear только свой бит. Падал `sp_mp_mutually_exclusive` на финальном `assert_ne!(curflags & TOUCH_FL_HIDE, 0)` (left 0 / right 0, `src/lib.rs:1501`): `menu_with_entry()` кладёт запись в модель, но не зовёт `update_fields`, поэтому `curflags` остался 0 от `_Init` на пустой модели — биту HIDE неоткуда взяться. В C++ эти колбэки — `onChanged` после `UpdateFields` (`TouchButtons.cpp:211-234`, `curflags = buttons[i].iFlags` на строке 221; в `_Init` `update_fields` зовётся в конце). Фикс теста: перед переключениями вызвать `m.update_fields(&mut e)` и добавить precondition-assert на HIDE; все остальные ассерты (SP↔MP взаимоисключение, прочие биты не трогаются) сохранены как были.

## DEDUP wave2F

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml`; сам `xtypes` не правился).

- **Заменено (3)**: `Point { x, y: i32 }`, `Size { w, h: i32 }`, плоский `Rect { x, y, w, h }` → канон `Rect { pt, sz }` (`pub use xtypes::{Point, Size, Rect};`, локальные `impl new` удалены). Вызовы `Rect::new(x, y, w, h)`/`Rect::default()` без изменений.
- **Flat → pt/sz**: чтения `.rect.x/.y` → `.rect.pt.x/.pt.y` (4+2), `.rect.w/.h` → `.rect.sz.w/.sz.h` (2+2, в т.ч. `draw_color`/`draw_preview`), в тестах `command_rect.w` → `command_rect.sz.w` (2), `red.rect.x`/`select.rect.x` → `.pt.x`.
- **Beyond-canon (заменены каноном/полями, не сохранены как методы на `Rect`)**: `Rect::pos()` → поле `.pt` (11 мест в тестах); `Rect::size()` удалён (вызовов в файле не было); делегаты обёрток `self.rect.set_coord(x, y)` (4) → канон `set_coord(Point::new(x, y))`, `self.rect.set_rect(x, y, w, h)` и `name_rect/command_rect/texture_rect/color.rect/preview.rect.set_rect(...)` (всего 7) → канон `set(x, y, w, h)`. Сигнатуры собственных `set_coord`/`set_rect` у обёрток (`PicButtonState`/`SliderState`/`CheckBoxState`/`BannerState`/`TableState`) не изменились — поменялась только внутренняя делегация на `Rect`.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup2f-W3-B198 cargo test`): `test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`). Baseline до миграции — тот же счётчик 21.
