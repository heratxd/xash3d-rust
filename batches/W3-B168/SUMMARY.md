# W3-B168 — mainui/font/BaseFontBackend.{h,cpp} (120 + 513 строк)

Портирован базовый бэкенд шрифта: абстрактный `CBaseFont` стал трейтом
`FontBackend`, его состояние — структурой `BaseFontCore`, движковые
зависимости — трейтом `FontEngine`. Глифовая/текстовая логика и
post-обработка пикселей — настоящие, без заглушек.

## API (src/lib.rs)

### Сделано (реальная логика)

- `FontBackend` (трейт вместо `CBaseFont`), обязательные методы =
  чисто виртуальные сабклассов: `create(...) -> bool`,
  `get_char_rgba(ch, pt, sz, rgba, draw_size)`,
  `get_char_abc_widths(ch) -> (a, b, c)`, `has_char(ch) -> bool`.
  Плюс обязательный доступ к ядру: `core()` / `core_mut()`.
- Дефолтные методы трейта (логика базового класса из `.cpp`):
  - `upload_glyphs_for_ranges(engine, ranges)` — упаковка глифов в
    BMP-атлас 256×256 («abscissa atlas»): строки, рост страницы в высоту
    (приоритет) и в ширину с переиспользованием `lines`, разворот по Y,
    копирование `height-1` строк, регистрация текстуры через
    `pic_load(name, bitmap, 0)`, выставление текстуры всем глифам с
    `texture == 0`, `ellipsis_wide = (a+b+c)('.') * 3`.
  - `draw_character(engine, ch, pt, char_h, color, force_additive) -> i32` —
    advance `a+b+c`, пробел без отрисовки, `pic_set` + `pic_draw_trans`/
    `pic_draw_additive` с `glyph.rect`, сдвиг `pt.x += a`.
  - `debug_draw(engine)` — текстура по имени + 3 рамки на глиф
    (красная — rect, зелёная — ABC, синяя — ascent-сдвиг).
  - `destroy(engine)` — тело `~CBaseFont` (`PIC_Free` по имени текстуры).
- `BaseFontCore` — все поля `CBaseFont` (`name:[32]` → `String` с обрезкой
  до 31 байта в `set_name`/`set_create_params`, `tall/weight/flags/
  font_height(m_iHeight)/max_char_width/ascent/additive/blur/brighten/
  scanline_offset/scanline_scale/outline_size/ellipsis_wide`) и
  `m_glyphs: CUtlRBTree` → `BTreeMap<i32, Glyph>` (inorder = по `ch`).
  - Геттеры дословно: `get_height() = font_height + blur + outline_size`,
    `get_efx_offset()`, `get_tall/get_name/get_ascent/get_max_char_width/
    get_flags/get_weight/get_ellipsis_wide`.
  - `is_equal_to(name, tall, weight, blur, flags)` — `stricmp` → ASCII-игнор регистра.
  - `texture_name_full()` / `get_texture_name(dst)` / `texture_name_capped(len)` —
    `GetTextureName`: аттрибуты `i`/`u`/`g{blur}{brighten:.2f}`/`o{n}`/`s{off}{scale:.2f}`,
    формат `{name}_{tall}_{weight}[_{attribs}]_font.bmp`, обрезка `snprintf(dst, len-1)`.
  - `set_create_params(...)` — общий кусок всех `Create()` сабклассов.
  - `free_texture(engine)` — `PIC_Free(texture_name)`.
  - Доступ к глифам: `glyph(ch)`, `insert_glyph()`, `glyph_count()`,
    `glyphs_inorder()`.
- Post-обработка буфера глифа (protected в C++, здесь на ядре; `rgba` — срез,
  работа идёт по `w*h*4` байтам):
  - `apply_blur` + `get_blur_value_for_pixel` — гауссово распределение
    `(1/sqrt(2*3.14*sigma2)) * 2.7^(-val²/(2*sigma2)) * brighten`,
    `sigma2 = (0.5*blur)²`, результат только в альфу (`rgb = 255`),
    `alpha = min((int)(accum + 0.5), 255)`. **Баг оригинала сохранён**:
    верхняя граница окна исключена (`x < min(px+blur, w)`), индекс
    распределения пробегает только `[0, 2*blur)`.
  - `apply_outline` — обводка чёрным вокруг непрозрачных пикселей.
    **Баги оригинала сохранены**: старт строк — `pt.x`, столбцов — `pt.y`
    (перепутаны); сосед проверяется по `[0]/[1]/[3]` (канал B игнорируется);
    `src[3] = -1` → 255. Ранний `break` после установки пикселя эквивалентен
    полному скану в C (значения те же).
  - `apply_scanline` — строки, не кратные `scanline_offset`, `rgb *= scale`
    (через f32, усечение), только при `offset >= 2`.
  - `apply_strikeout` — строка `h*0.5` целиком `(127,127,127,255)` при `FONT_STRIKEOUT`.
- `CharRange<'a>` (`charRange_t`): `new_range(min, max)` /
  `from_sequence(&[i32])`, `size()`, `char_at(i)`; `sequence+size` из C
  заменены срезом (длина среза = `size`).
- `Glyph` (`glyph_t`): `ch/texture:HImage/rect:WRect`, `Ord/Eq` только по `ch`
  (как `operator<`); дефолт `texture = 0`, `rect = нулевой`.
- Хелперы цвета из `Utils.h`: `pack_rgba` / `unpack_rgba -> (r,g,b,a)`.

### dedup (локальные минимальные копии, заменить каноничными при интеграции)

- `FontEngine` — трейт на `EngFuncs::PIC_Load(×2)/PIC_Free/PIC_Width/
  PIC_Height/PIC_Set/PIC_DrawTrans/PIC_DrawAdditive`, `Con_DPrintf`
  (строка предформатирована), `UI_DrawRectangleExt`. Методы `pic_draw_trans`
  принимает `Option<WRect>` (`None` = перегрузка без `prc`, как в C++-обёртках).
- `BmpAtlas` — минимум `CBMP` (`BMPUtils.h`): заголовок `bmp_t` (54 байта,
  LE), `new(w,h)`, `increase(w,h)` (строки со сдвигом `new_h-old_h`, `assert`
  на рост), `width/height/file_size/bitmap/texture_data(_mut)`. Отличие от C:
  новый буфер полностью нулевой (в оригинале `memset` только на 4 байта —
  баг `sizeof(bhdr.bitmapDataSize)`), плюс проверка границ при копировании.
- `Point`/`Size` (Coord.h/Primitive.h), `WRect` (wrect.h, порядок полей
  `left,right,top,bottom`), `HImage = i32` (menu_int.h).
- Константы: `FONT_NONE/ITALIC/UNDERLINE/STRIKEOUT` (FontRenderer.h),
  `QM_TOP/BOTTOM/LEFT/RIGHT/QM_DEFAULT` (Primitive.h/BaseMenu.h),
  `MAX_PAGE_SIZE = 256`, `BMP_HEADER_SIZE = 54`.

### Тесты (в файле, 17 шт., не запускались — PASS 1)

Имена текстур (plain/attribs/обрезка `snprintf`), `is_equal_to`, высота с efx,
обрезка имени до 31, pack/unpack, `CharRange`, scanline/strikeout, blur
(точные значения угла/центра с исключающей границей), outline (включая тест
на перепутанные `pt.x/pt.y`), заголовок BMP и `increase`, upload атласа
(rect глифов, регистрация, ellipsis, пиксели в BMP — захват данных моком),
`draw_character` (advance/пробел/отсутствующий глиф/аддитив), `debug_draw`
(3 рамки × глиф, цвета/флаги) + `destroy`, inorder-порядок глифов.

## NEEDS

- **Сабклассы отдельным батчами**: FreeType/Stb/BMP/WinAPI шрифты реализуют
  `FontBackend` (встроить `BaseFontCore`, `create` через `set_create_params` +
  свои `font_height/max_char_width/ascent`, `get_char_rgba` со своей логикой
  и вызовом `core.apply_*`). Здесь только трейт + мок в тестах.
- **dedup `FontEngine`** → привязка к настоящему `ui_enginefuncs_t`/
  `EngFuncs` (PIC_* через `pfnPIC_*`, `UI_DrawRectangleExt`, `Con_DPrintf`);
  сигнатуры трейта используют `Point/Size/WRect` и предформатированную
  строку для `Con_DPrintf` — интегратор адаптирует. Локальные
  `Point/Size/WRect/HImage/BmpAtlas` заменить каноничными типами движка и
  общим `CBMP`.
- **`SCALE_FONTS = false`**: в C++ ветки масштабирования в `draw_character`
  существуют только в мобильной сборке (`__ANDROID__`/`TARGET_OS_IPHONE`/
  `__SAILFISH__`/`MAINUI_FONT_SCALE`). Константа переключает те же ветки
  (`factor = char_h / get_tall()`, округление `+0.5` сохранено). Мобильной
  интеграции нужно выставить `true` — тогда ветки оживут без правок логики.
- **Отклонения от C++ (безопасные, задокументированы в коде)**: конструктор
  зануляет `scanline_offset/scale/outline_size/additive` (в оригинале они
  не инициализированы до `Create()` — UB); проверки границ срезов в
  `apply_*`/`upload_*` вместо голых указателей; `insert_glyph` заменяет
  дубль по `ch` (RB-tree в C++ при дублях ведёт себя иначе; пересекающихся
  диапазонов на практике нет); `lines[line]` при росте в ширину — через
  `get()` вместо UB при пустом списке; `stricmp` — только ASCII.
- **Деструктор**: явный `destroy(engine)`/`free_texture(engine)` вместо
  `Drop` — движок ядру недоступен; интегратор зовёт при удалении бэкенда.
- Cargo не запускался (PASS 1 — центральный тест у оркестратора).

---

## FIX PASS (W3-B168) — E0506 cannot assign to `data[_]` because it is borrowed

- Причина (`write_bmp_header`, `src/lib.rs:159-176` до фикса): замыкания
  `put_u32`/`put_u16` оба мутабельно захватывали `data` на всё время
  использования (E0524), требовали `mut`-привязки (E0596), а прямые
  `data[0] = b'B'` / `data[1] = b'M'` между ними — E0503/E0506.
- Фикс (минимальный, семантика та же): замыкания заменены локальными
  `fn put_u32(data: &mut [u8], off, v)` / `fn put_u16(data: &mut [u8], off, v)`,
  вызовы — `put_u32(data, off, v)` / `put_u16(data, off, v)`. Порядок и
  значения записей BMP-заголовка не изменились, прямых доступов к `data`
  во время заимствований больше нет. Плюс снят лишний `mut` у `core0`
  в тесте blur (предупреждение `unused_mut`).
- Проверка: `cargo test` — **17 passed; 0 failed; 0 ignored** (+0 doc-tests),
  без предупреждений.

## DEDUP wave2D

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml`; сам `xtypes` не правился).

- **Заменено (2)**: `Point { x, y: i32 }`, `Size { w, h: i32 }` — локальные определения и `impl new` удалены, `pub use xtypes::{Point, Size};` (канон тождествен, `const fn` и `Hash` — суперсет).
- **Kept (0)**: ничего сверх канона не оставлено. **Rect**: в файле отсутствует (есть `WRect{left,right,top,bottom}` из `wrect.h` — не `Rect` канона, не тронут) — мигрировать нечего.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup-W3-B168 cargo test`): `test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`). Baseline до миграции — тот же счётчик 17.
