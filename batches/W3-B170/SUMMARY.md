# W3-B170 — mainui/font/FontManager.{cpp,h}

Порт: `xash3d/mainui/font/FontManager.cpp` (534) + `FontManager.h` (86) → `w3_b170`, edition 2021, zero deps, только `src/lib.rs`. PASS 1: только файлы, `cargo test` не запускался (центральный прогон оркестратора).

## API done (реальная логика, не стабы)

- `FontManager` (реестр `Vec<Option<Box<dyn BaseFont>>>`, хендл = индекс+1, null-слот вместо NULL): `new`/`new_with_options` (capacity 4 = `EnsureCapacity(4)`), `vid_init`, `delete_all_fonts`, `delete_font`, `get_ifont_from_handle`, `get_ellipsis_wide`, `get_char_abc_wide`, `get_character_width` (C++ private → `pub(crate)`), `get_character_width_scaled`, `get_font_by_name`, `get_font_tall`, `get_font_ascent`, `get_font_underlined`, `get_text_size`, `get_text_height`, `get_text_height_ext`, `cut_text`, `get_text_wide_scaled`, `draw_character`, `debug_draw`, `upload_texture_for_font`, `Drop` = C++ dtor. Все 20 публичных + 3 приватных метода C++-класса отображены.
- `VidInit` дословно: пересборка при `prevScale == 0` или `|scale - prev| > 0.1` (порог только без `SCALE_FONTS` — как препроцессор в оригинале), дефолтные шрифты `Trebuchet MS`/`Tahoma` весов 500/1000 по `QM_*`, обрезанный по float→int tall, консольный с `SetOutlineSize(1)` без force-handle, blur-шрифты 2/1.0 и 8/1.75 под флагом. `prevScale`: C++ function-static → поле экземпляра.
- `FontBuilder` (из FontRenderer.h, `Create` — в FontManager.cpp): ctor, `set_blur_params`, `set_outline_size`, `set_scanline_params`, `set_flags`, `set_handle_num` (C++ private → `pub(crate)`), `create(mgr)`. Логика создания дословно: дедуп (`IsEqualTo`: stricmp+ tall/weight/blur/flags) только при `force_handle == 0`; первичный бэкенд фабрики → при отказе битмапный `"Bitmap Font"` → при отказе обоих `-1`; `UploadTextureForFont` + лог `Rendering %s(%i, %i) took %f seconds` через `Sys_DoubleTime`/`Con_DPrintf` фабрики; форсированная замена — swap-remove (`FastRemove`) + insert-before.
- Текстовые метрики по байтам с состоянием `UtfProcessChar`: пропуск `^N` (байты +2, `i` в `GetTextSize` не растёт), `size`-лимит по байтовому счётчику, `\n` в `GetTextSize` не стартует строку если последний, в `CutText` прямой ход делает `pos++`+break после `\n`, обратный ход снимает символы слева, `stopAtWhitespace` возвращает последнюю пробельную позицию. `CutText` → `CutTextResult{index, wide, remaining}` вместо out-указателей; `GetTextSize` → `(wide, tall)`; `GetCharABCWide` → тройка. Текст режется по первому NUL (C-строка).
- Константы: `FONT_*` (0/1/2/4), UI-размеры (6 высот/ширин дословно), `QM_DEFAULTFONT..QM_HEAVYBLUR` (0..5, ветка без `CLIENT_DLL` и с picbutton), `DEFAULT_MENUFONT/CONFONT/WEIGHT` (десктоп; Android — cfg), `TABLE_CP1251[64]` из Utils.cpp дословно, `UPLOAD_RANGES` (33..126 / cp1251-sequence 64 / 0x0400..0x045F).
- `UtfDecoder` — полная автоматная реплика FWGS-`Con_UtfProcessChar` (reset/0xF8/2-3-4 байта/stray continuation), `con_utf_process_char_cp1251` — `#else`-ветка; `is_color_string`, `stricmp` — локальные реплики макросов Utils.h.
- Тесты: 18 шт. в `src/lib.rs` (мок-бэкенд буква=10/пробел=5/точка=3 и мок-фабрика с отказом первичного/битмапного и логом): UTF-декодер (ascii/2/3-байт/мусор/обрезка), константы и диапазоны, дедуп билдера только при force=0, фолбэк на Bitmap + полый отказ `-1`, forced-replacement `[A,New,C]`, сеттеры+`get_height=tall+efx`, метрики и невалидные хендлы, `GetTextSize` (многострочность/хвостовой `\n`/цвета/size/UTF-8/NUL), `CutText` вперёд/whitespace/`\n`/обратно, `GetTextHeightExt`, scaled при обоих флагах `SCALE_FONTS`, `VidInit` (хендлы 1..5, порог 0.1, tall при scale 1.2, picbutton-blur 5/6/7, guard при SCALE_FONTS).

## Сохранённые баги C++ (осознанно, с комментариями в коде)

- `GetFontByName` возвращает 0-based индекс, не хендл — тест закрепляет (`"tahoma"` → 0).
- `GetTextHeight`: `height += height` на каждый `\n` (20 → 40 → 80).
- Forced-путь билдера возвращает индекс `InsertBefore` без `+1` (тест: return 1 при фактическом слоте 2-го хендла).
- Дедуп билдера только при `force_handle == 0`; при дефолтном `-1` всегда создаётся новый.

## Stub / за трейтами (интегратору)

- Трейт `BaseFont` (dedup с `CBaseFont`): `create`, `get_char_abc_widths`, `has_char`, `upload_glyphs_for_ranges`, `draw_character`, `debug_draw`, геттеры; дефолты `efx_offset = blur+outline`, `ellipsis_wide = 0`, `is_equal_to` (реплика CBaseFont). Реальные бэкенды FreeType/STB/WinAPI/Bitmap, глиф-атлас и `PIC_Load`/`PIC_Free` — не этот батч.
- Трейт `FontFactory`: `create_font`/`create_bitmap_font` (выбор бэкенда `#ifdef`'ами C++ делает интегратор), `double_time` (дефолт 0.0), `con_dprintf` (дефолт тишина). `FT_Init/FreeType` в ctor C++ — обязанность фабрики.
- Трейт `UiStaticFonts` + минимальный `UiStatic` (только `scale_y` + 7 шрифтовых полей): dedup с `uiStatic_t` BaseMenu.h.

## NEEDS

- Интегратору: свести dedup-типы (`HFont`, `Point`, `CharRange`, `TABLE_CP1251`, `UI_*`-константы, `UiStatic`, `UtfDecoder`, `stricmp`/`is_color_string`) с каноном мейн-крейта; особенно `QM_*` — здесь ветка без `CLIENT_DLL` (0..3), для клиентской DLL канон +1.
- Глобалка `g_FontMgr` не перенесена: интегратор создаёт один `FontManager` (напр. в своём статике/контексте) и прокидывает в `FontBuilder::create`. `prev_scale` в C++ — function-static `VidInit`, здесь поле: при нескольких менеджерах поведение разойдётся.
- Безопасные отступления от UB оригинала (задокументированы в шапке lib.rs): `DeleteFont` чистит слот `hFont-1` вместо C++ `m_Fonts[hFont]` (off-by-one с затиранием чужого указателя и висячим поинтером; в Rust чужой шрифт при этом НЕ теряется); `DebugDraw`/`GetFontByName` при null-слоте — no-op/пропуск вместо null-deref; деление на `tall==0` в scaled-версиях — guard 0 вместо UB; неинициализированные в C++ `m_fBrighten`/`m_fScanlineScale` билдера — детерминированные 0.0.
- Платформенные ветки: `DEFAULT_*` и `SCALE_FONTS` в C++ также зависят от `CS16CLIENT`, iOS/Sailfish, `MAINUI_FONT_SCALE` (CMake-дефолт OFF у обоих) — здесь только `target_os="android"` cfg; CS16CLIENT-строки (`RobotoCondensed`/`DroidSans`/1000) при необходимости добавит интегратор. `MAINUI_RENDER_PICBUTTON_TEXT` и `SCALE_FONTS` — рантайм-флаги менеджера (дефолт `false`, как дефолты CMake), а не cfg __off-класса: значения по умолчанию те же.
- `Size` из Primitive.h не портирован (менеджеру не нужен; понадобится порту бэкенда `GetCharRGBA`). Бэкенд-нотация `sequence`-диапазонов: `UploadGlyphsForRanges` берёт `chMax-chMin` символов (верхняя граница эксклюзивна на стороне бэкенда) — семантика бэкенда, менеджер только передаёт диапазоны.
- `CutText` вне C++: на раннем выходе C++ не трогает `*width`; Rust возвращает `wide=0`.

Счётчики: C++ API менеджера+билдера ~26 методов → Rust `FontManager` 27 pub (+4 `pub(crate)`) и `FontBuilder` 16 pub (+1 `pub(crate)`); тесты 18; стабы — 3 трейта (`BaseFont`/`FontFactory`/`UiStaticFonts`) вместо бэкендов/движка.

## FIX PASS — lifetime may not live long enough

- `get_ifont_from_handle_mut`: возврат `&mut dyn BaseFont` не компилировался — `&mut` инвариантен по pointee, поэтому `dyn + 'static` (тип `Box<dyn BaseFont>` в реестре) нельзя урезать до lifetime заимствования `&mut self` (ни `'_`, ни именованный `'a` не помогли). Минимальный фикс без изменения публичного API и `FontManager` (без lifetime-параметра у структуры): приватный хелпер теперь возвращает `Option<&mut Box<dyn BaseFont>>`, вызывающий код разыменовывает `&mut **f` в свободную `upload_texture_for_font(&mut dyn BaseFont)`. Семантика та же — тот же боксовый объект, pointee остаётся `'static`.
- Попутная блокирующая ошибка компиляции E0596: `FontManager::upload_texture_for_font(&self)` звал mut-хелпер (`upload_glyphs_for_ranges(&mut self)`); ресивер сменён на `&mut self` — это и есть исходная семантика загрузки текстуры. Внутренних вызывающих метода нет (билдер использует свободную функцию на owned-`Box`), тесты не затронуты.
- После снятия блокировки компиляции вскрылся ранее не запускавшийся тест `cut_text_reverse`: ожидание `wide == 25` не соответствовало C++ (`FontManager.cpp:336-366`: проход 2 останавливается при `wide == 30`, `*wide = 30`, возвращается `whiteSpacePos = 3`). Исправлено ожидание теста на 30 (с комментарием); код `CutText` не менялся.
- Проверка: `cargo test` — 18 passed, 0 failed, 0 ignored (+ 0 doc-tests). Изменены только `src/lib.rs` и этот `SUMMARY.md`.

## DEDUP wave2D

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml`; сам `xtypes` не правился).

- **Заменено (1)**: `Point { x, y: i32 }` — локальное определение, `impl new` и операторы `Add`/`Sub`/`AddAssign`/`SubAssign` удалены, `pub use xtypes::Point;` (канон тождествен). `use std::ops::{Add, AddAssign, Sub, SubAssign}` удалён (других использований не было).
- **Kept (0)**: ничего сверх канона не оставлено. `Size`/`Rect` в файле отсутствовали и не добавлялись (re-export только `Point`).
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup-W3-B170 cargo test`): `test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`). Baseline до миграции — тот же счётчик 18.
