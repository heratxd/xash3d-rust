# W3-B138 — `xash3d/mainui/menufont.h` → Rust (крейт `w3_b138`)

## Файлы
- `Cargo.toml` — package `w3_b138`, edition 2021, ноль зависимостей.
- `src/lib.rs` — порт + derived-хелперы + `#[cfg(test)]` (4 теста).
- `SUMMARY.md` — этот файл.

## Что в оригинале
Файл (2552 строки по `wc -l`) содержит **ровно один символ**:
`const byte menufont_bmp[]` — полный встроенный BMP-файл. Больше ничего:
нет типов, функций, инлайнов, макросов (кроме include guard `MENUFONT_H`).
Единственное использование в C-дереве — `mainui/font/BitmapFont.cpp:41`:
`EngFuncs::PIC_Load("#XASH_SYSTEMFONT_001.bmp", menufont_bmp, sizeof(menufont_bmp), 0)`.

## Данные (verbatim, сгенерированы скриптом из C, не перепечатаны вручную)
- `MENU_FONT_BMP: [byte; 32888]` — все 32888 байт побайтово как в C.
  Проверка скриптом: длина 32888, `equal == True`, расхождений нет.
  SHA-256: `7c95c3d3db385ec747f3b6c0d1132521f410af545c97b00384ad6ca9ec1449fd`.
  Контрольные суммы (в тестах): сумма байт = 1812579, xor = 37, ненулевых = 11764.
- `menufont_bmp` — verbatim-алиас (`&MENU_FONT_BMP`, `#[allow(non_upper_case_globals)]`).
- `MENU_FONT_BMP_LEN = 32888` (= C `sizeof(menufont_bmp)` = поле `bfSize`).

### Структура встроенного BMP (поля реально присутствуют в данных)
| Поле | Смещение | Значение |
|---|---|---|
| `bfSize` | 2 | 32888 |
| `bfOffBits` (pixel data) | 10 | 118 (14 file hdr + 40 DIB + 64 палитра) |
| `biSize` | 14 | 40 (`BITMAPINFOHEADER`) |
| `biWidth` / `biHeight` | 18 / 22 | 256 / 256 |
| `biPlanes` / `biBitCount` | 26 / 28 | 1 / 4 |
| `biCompression` | 30 | 0 (BI_RGB) |
| `biSizeImage` | 34 | 32770 (как в файле; 32768 пикселей + 2 хвостовых байта — сохранены verbatim, не «исправлять») |
| `biXPelsPerMeter` / `biYPelsPerMeter` | 38 / 42 | 2834 / 2834 |
| `biClrUsed` / `biClrImportant` | 46 / 50 | 0 / 0 |

Палитра: 16 записей `RGBQUAD` по 4 байта (серая шкала `0x11*k`), пиксели: 32770 байт.

## Public API: 26 верхнеуровневых `pub` (3 — прямой порт, 23 — derived)
Прямой порт C-символа:
- 2 const-массива/ссылки: `MENU_FONT_BMP`, `menufont_bmp` (+ `MENU_FONT_BMP_LEN = 32888`);
- 1 type alias: `byte = u8` (тип элемента C-массива; в самом `menufont.h`
  определения `byte` нет — оно из `xash3d_types.h`, помечено `integrator: dedup`).

Derived-хелперы (в C их нет; честно помечены в доках, ничего лишнего не выдумывают):
- 2 struct: `MenuFontBmpHeader` (13 полей заголовка BMP), `MenuFontGlyphRect` (left/top/right/bottom);
- 9 const: `MENU_FONT_BMP_HEADER`, `MENU_FONT_WIDTH`/`MENU_FONT_HEIGHT` (256),
  `MENU_FONT_BITS_PER_PIXEL` (4), `MENU_FONT_DATA_OFFSET` (118), `MENU_FONT_PIXEL_DATA`,
  `MENU_FONT_GLYPH_COLUMNS`/`MENU_FONT_GLYPH_ROWS` (16), `MENU_FONT_GLYPH_CELL_PIXELS` (16);
- 11 fn: `parse_menu_font_bmp_header`, `embedded_menu_font_bmp_header` (const),
  `is_menu_font_bmp`, `bmp_pixel_data`, `menu_font_pixel_data` (const), `bmp_palette_entry`,
  `menu_font_palette_entry` (const), `glyph_column` (`code & 15`),
  `glyph_row` (`code >> 4`), `glyph_rect`, `glyph_rect_normalized`
  (формула `BitmapFont.cpp`: `col = (ch&15)*0.0625 + 0.5/256`, `size = 0.0625 - 1/256`).

Сетка глифов 16×16 — из места использования (`BitmapFont::DrawCharacter`);
хелперы принимают сырой код листа `u8` (0..=255).

## Тесты
`cargo test` в копии крейта в `/tmp/opencode/w3b138-check` (чтобы не мусорить
в самом крейте на PASS 1): **4 passed, 0 failed**, 0 doc-тестов.
Проверено: длина/магия `BM`/алиас-указатель/сумма/xor, все поля заголовка,
палитра (0, 1, 15, граница 16), pixel data (32770), глифы `0x41`/`0xFF`/нормализованный rect `0x00`.
Первая попытка компиляции нашла реальную ошибку (const range-index не стабилен) —
заменено на const `split_at`, после чего зелёно. Центральный прогон — за оркестратором.

## NEEDS (интегратору)
- Дедуп `byte` с `types.rs` главного крейта (помечено в коде).
- Загрузка BMP в движок (`PIC_Load("#XASH_SYSTEMFONT_001.bmp", …)`) — не в этом
  заголовке; интегратор передаёт `&MENU_FONT_BMP` и `MENU_FONT_BMP_LEN`.
- CP1251-ремап символов и кириллица (`BitmapFont.cpp:79-93`, `table_cp1251`) —
  НЕ в `menufont.h`, здесь не портированы; глиф-хелперы берут уже готовый код листа.
  Портировать в модуле BitmapFont.
- `biHeight` положителен (bottom-up BMP); ректы даются в имидж-координатах как
  считает `BitmapFont.cpp` (row от верха листа) — ориентация при загрузке через
  `PIC_Load` должна совпасть с движковой.
- `biSizeImage = 32770` при ожидаемых 32768 — как в оригинале, verbatim.

## MAINUI MENU (2026-12-19, аудит)

Аудит против `menufont.h`: REAL — один символ `menufont_bmp` (встроенный
BMP листа меню-шрифта) + глиф-хелперы. Заглушек нет; CP1251-ремап НЕ
здесь (BitmapFont.cpp — шрифт-батчи вне scope).
Интегратор: `PIC_Load("#XASH_SYSTEMFONT_001.bmp", &MENU_FONT_BMP, LEN)`
через W3-B135 `EngFuncs::PIC_Load`, глиф-ректы — BitmapFont (W2-B046 конchars).
Тесты: `4 passed; 0 failed; 0 ignored` (baseline).

