# W3-B169 — BitmapFont.cpp (121) + BitmapFont.h (43)

Порт одного класса `CBitmapFont : public CBaseFont` в Rust:
standalone-крейт `w3_b169`, edition 2021, ноль зависимостей, `src/lib.rs`.
PASS 1: файлы только записаны, `cargo test` не запускался — центральный прогон у оркестратора.

## API

- `BitmapFont` (алиас `CBitmapFont`) — `class CBitmapFont` (BitmapFont.h:21-41).
  Наследования в Rust нет: поле `base: BaseFont` — базовый подобъект
  `CBaseFont` (dedup-стаб ниже).
  - `new()` / `Default` — ctor (`CBitmapFont() : CBaseFont(), hImage(0)`, cpp:21).
  - `create(backend, menu_font_bmp, name, tall, weight, blur, brighten, outline_size, scanline_offset, scanline_scale, flags) -> bool`
    — `Create override` (cpp:24-49), дословно: `Q_strncpy(m_szName, name, 32)`;
    `m_iHeight = m_iTall = tall`, weight/flags/blur/brighten/outline/scanline* в базу;
    `m_iAscent = 0`, `m_iMaxCharWidth = 0`; `hImage = PIC_Load("#XASH_SYSTEMFONT_001.bmp", menufont_bmp, sizeof, 0)`;
    `iImageWidth/iImageHeight = PIC_Width/PIC_Height(hImage)` (и при `hImage == 0`);
    `GetCharABCWidths('.', a, m_iEllipsisWide, c)`, затем `m_iEllipsisWide *= 3`;
    возврат `hImage != 0`.
  - `get_char_abc_widths(ch) -> (a, b, c)` — (cpp:57-63): `(0, hImage ? m_iHeight/2 : 0, 0)`, `ch` игнорируется.
  - `has_char(ch) -> bool` — (cpp:65-71): ASCII `33..=126` или кириллица `0x0400..=0x045F`.
  - `draw_character(backend, ch, pt, char_h, color, force_additive) -> i32` — (cpp:79-121), дословно:
    ремап в код листа ([`glyph_code`]): А..Я -> `0xC0..`, отдельное `if` а..я -> `0xE0..`,
    иначе поиск по `table_cp1251` (привязка else и отсутствие break — как в C++);
    `PIC_Set(hImage, Red, Green, Blue, Alpha)`; rect 16x16 ([`glyph_rect`], `f32`-арифметика,
    усечение в int на присвоении, `bottom/right` от уже усечённых `top/left`);
    `PIC_DrawAdditive` при `force_additive`, иначе `PIC_DrawTrans` (аргументы `pt.x, pt.y, charH/2, charH, &rc`);
    возврат `charH/2`. `hImage` не проверяется (как в C++).
  - `get_char_rgba(...)`, `upload_glyphs_for_ranges(backend, range, range_size)` —
    стабы оригинала (`// stub!`, cpp:51-55, 73-77): только `Con_DPrintf("CBitmapFont::GetCharRGBA\n")` /
    `("CBitmapFont::UploadGlyphsForRanges\n")`, аргументы не трогаются.
  - `h_image()` / `image_width()` / `image_height()`, `base()`/`base_mut()` —
    derived-акцессоры приватных полей (BitmapFont.h:39-40) и подобъекта.
  - Делегирующие геттеры базы (BaseFontBackend.h:55-63,73): `get_height` (= tall+blur+outline),
    `get_tall`, `get_name`, `get_ascent`, `get_max_char_width`, `get_flags`, `get_weight`,
    `get_efx_offset`, `get_ellipsis_wide`.
- `BitmapFontBackend` — локальный шов окружения `EngFuncs`: `pic_load` (enginecallback_menu.h:37-38),
  `pic_width`/`pic_height` (43-46), `pic_set` (51), `pic_draw_trans`/`pic_draw_additive` (57-60),
  `con_dprintf`. `NoopBitmapFontBackend`: загрузка = 0, размеры 0, остальное no-op.
- Хелперы (выделены из DrawCharacter, оба `pub`): `glyph_code(ch)` (ремап cpp:83-93),
  `glyph_rect(code, image_w, image_h)` (cpp:100-113).
- Константы: `SYSTEM_FONT_NAME = "#XASH_SYSTEMFONT_001.bmp"` (cpp:41).

### Dedup-типы (локальные, `integrator: dedup`)

- `BaseFont` (алиас `CBaseFont`) — минимальная копия `CBaseFont`
  (BaseFontBackend.h:36-117, ctor BaseFontBackend.cpp:20-28): поля
  `name_buf[32]`, tall/weight/flags/height/max_char_width, ascent, additive,
  blur/brighten, scanline_offset/scale, outline_size, ellipsis_wide + геттеры
  `GetHeight/GetTall/GetName/GetAscent/GetMaxCharWidth/GetFlags/GetWeight/
  GetEfxOffset/GetEllipsisWide`. Методы базы вне BitmapFont (`IsEqualTo`,
  `DebugDraw`, `GetTextureName`, protected `Apply*`, реестр глифов) не моделируются.
- `byte = u8`, `HIMAGE = i32`, `Point {x,y}`, `Size {w,h}`, `WRect {left,right,top,bottom}`,
  `CharRange {ch_min,ch_max,sequence:&[i32],size}` — Coord.h / Primitive.h / wrect.h /
  BaseFontBackend.h:28-34.
- `red/green/blue/alpha(color)` — макросы Utils.h:74-77; `q_strncpy` — Utils.h:153+
  (копия не более size-1 байт + NUL, возврат — число скопированных байт).
- `TABLE_CP1251: [i32; 64]` (+ алиас `table_cp1251`) — verbatim Utils.cpp:413-422.

Тесты (13): ctor-нули и ABC без картинки, Create-успех (поля, PIC_Load-аргументы, ellipsis),
Create-провал (размер всё равно запрашивается с 0), усечение имени до 31 байта,
таблица has_char, ABC для любой ch, оба стаба (только dprintf, drawSize/rgba не тронуты),
glyph_code (кириллица верх/низ, cp1251-индексы, неизвестный Unicode),
glyph_rect 16x16, DrawCharacter ASCII/Additive-верхняя-кириллица/без-Create,
color-макросы, noop-backend, q_strncpy.

## NEEDS

- `menu_font_bmp` передаётся параметром `create`: в C это compile-time
  `menufont_bmp` (menufont.h, 32888 байт) — отдельный батч W3-B138
  (`MENU_FONT_BMP`). Интегратор подставляет `&MENU_FONT_BMP`; здесь массив
  не дублируется.
- `BaseFont` — dedup-стаб `CBaseFont`: заменить полным каноническим портом
  BaseFontBackend.h/.cpp (свой батч), сохранив поля/геттеры и семантику
  `GetHeight = m_iHeight + blur + outline`.
- Backend-шов `BitmapFontBackend` при интеграции подключить к реальным
  `EngFuncs::PIC_Load/PIC_Width/PIC_Height/PIC_Set/PIC_DrawTrans/PIC_DrawAdditive`
  и `Con_DPrintf`. `NoopBitmapFontBackend` — заглушка окружения, не поведение.
- `byte`/`HIMAGE`/`Point`/`Size`/`WRect`/`CharRange`/`red..alpha`/`q_strncpy`/
  `TABLE_CP1251` — dedup-копии (Coord.h, Primitive.h, wrect.h, Utils.h/.cpp,
  menu_int.h, extdll_menu.h): свести с общими модулями.
- Расхождения с C++ (все — неинициализированные поля, в Rust нули):
  ctor `CBaseFont` не инициализирует `m_iScanlineOffset/m_iScanlineScale/
  m_iOutlineSize/m_bAdditive`; ctor `CBitmapFont` — `iImageWidth/iImageHeight`.
  Наблюдаемо только до первого Create; Create их всегда перезаписывает
  (кроме `m_bAdditive` — его никто не читает вне базы).
- Имя шрифта: в C `char[32]` режется по байтам (`Q_strncpy`); `get_name`
  здесь `Cow<str>` (lossy при рваной UTF-8-границе) — имена ASCII, неважно.
- `get_char_rgba`: C-параметр `byte *rgba` там nullable — здесь `&mut [u8]`
  (стаб параметр игнорирует); `drawSize` по ссылке не трогается, как в C++.
- `CharRange.sequence`: `const int*` в C заменён срезом `&[i32]` (+ lifetime `'a`).
- `src/lib.rs` — один файл; `cargo test` (PASS 1) не запускался.

## СЧЁТ

- Источник: BitmapFont.h 43 строки + BitmapFont.cpp 121 строка
  (из них код: класс, ctor/dtor, Create, GetCharRGBA, GetCharABCWidths,
  HasChar, UploadGlyphsForRanges, DrawCharacter — 8 сущностей).
- Порт: 1 класс (`BitmapFont`) + 1 dedup-стаб базы (`BaseFont`) + 1 трейт +
  5 dedup-структур/typedef + 2 хелпера из DrawCharacter + 13 тестов;
  публичных имён ~45.

## DEDUP wave2D

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml`; сам `xtypes` не правился).

- **Заменено (2)**: `Point { x, y: i32 }`, `Size { w, h: i32 }` — локальные определения и `impl new` удалены, `pub use xtypes::{Point, Size};` (канон тождествен, `const fn` — суперсет).
- **Kept (0)**: ничего сверх канона не оставлено. **Rect**: в файле отсутствует (есть `WRect{left,right,top,bottom}` из `wrect.h` — не `Rect` канона, не тронут) — мигрировать нечего.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup-W3-B169 cargo test`): `test result: ok. 16 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`). Baseline до миграции — тот же счётчик 16.
