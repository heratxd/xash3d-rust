# W3-B173 — порт stb_truetype.h (v1.17) на Rust

Источник: `xash3d/mainui/font/stb_truetype.h` (4566 строк).
Крейт: `w3_b173`, edition 2021, ноль зависимостей, один `src/lib.rs` (~3900 строк, из них ~700 — тесты).

## Проверка (PASS 1, локально)

- `cargo test`: **12 passed, 0 failed** (10 синтетических тестов на байт-в-байт собранном в тестах TTF + 2 условных на системных шрифтах Liberation Sans / C059, если файлы есть).
- Растеризация и SDF сверены с оригинальным C (`gcc`, тот же `.h`):
  - TT (`LiberationSans-Regular.ttf`): глифы `A o g j R @ 8` при 20px и 40px — **пиксели байт-в-байт совпали** с C v2 (14/14 комбинаций, включая размеры и xoff/yoff).
  - CFF (`C059-Roman.otf`, Type2): те же глифы и размеры — **байт-в-байт совпали** (14/14).
  - SDF (`LiberationSans`, `A o g`, 20px, padding=3, onedge=180, dist_scale=36) — **байт-в-байт совпал** (3/3).
  - Оговорка: в шапке C сказано, что v2-растеризатор завышает AA на перекрывающихся контурах; наш точный signed-coverage в таких местах может отличаться от C. На непересекающихся глифах (все проверенные) расхождений нет.

## API: сделано / частично / стабы

| C API | Rust | Статус |
|---|---|---|
| `stbtt_GetNumberOfFonts`, `GetFontOffsetForIndex` | `get_number_of_fonts`, `get_font_offset_for_index` (+ `is_font`, `find_table`) | готово (TTC v1/v2, plain TTF) |
| `stbtt_InitFont` (+ `stbtt_fontinfo`) | `FontInfo::new` / `init_font` | готово: таблицы head/hhea/hmtx/loca/glyf/kern/maxp/cmap, выбор cmap (MS BMP/full + Unicode platform), CFF-ветка (индексы, topdict, fdarray/fdselect) |
| `stbtt_FindGlyphIndex` | `FontInfo::find_glyph_index` | готово: cmap fmt 0/4/6/12/13. fmt 2 -> 0 (в C assert/TODO); неизвестный fmt -> 0 |
| `ScaleForPixelHeight`, `ScaleForMappingEmToPixels` | методы `scale_for_*` (+ free-обёртки) | готово, формулы 1:1 |
| `GetFontVMetrics`, `GetFontVMetricsOS2`, `GetFontBoundingBox` | `font_v_metrics`, `font_v_metrics_os2`, `font_bounding_box` | готово (OS/2 +68/70/72, head +36..42) |
| `GetGlyphHMetrics` / `GetCodepointHMetrics` | `glyph_h_metrics` / `codepoint_h_metrics` | готово (включая ветку glyph >= numLongHorMetrics) |
| `GetGlyphKernAdvance` / `GetCodepointKernAdvance` | `glyph_kern_advance` / `codepoint_kern_advance` | готово: kern-таблица, только 1-я подтаблица horizontal fmt0, бинарный поиск |
| `GetGlyphBox` / `GetCodepointBox`, `IsGlyphEmpty` | `glyph_box` / `codepoint_box`, `is_glyph_empty` | готово: TT по glyf-заголовку; CFF через charstring-bounds (пустой CFF-глиф -> Some((0,0,0,0)), как C возвращает 1 с нулями) |
| `GetGlyphShape` / `GetCodepointShape` (TT) | `glyph_shape_tt`, `glyph_shape`, `codepoint_shape` | готово: простые контуры (флаги/повторы/дельты), on/off-curve конверсия и закрытие контуров 1:1; compound (scale/xy-scale/2x2, XY args) с арифметикой оригинала |
| compound matching-point компонент | — | **частично**: компонент пропускается (в C TODO/assert), курсор и остальные компоненты обрабатываются корректно |
| `GetGlyphShape` (CFF/Type2) | `glyph_shape_t2`, `run_charstring` | готово: интерпретатор charstring (moveto/line/curve все варианты, flex/hflex/hflex1/flex1, callsubr/callgsubr/return, hintmask/cntrmask пропуск, stems), подстроки CID (fdselect fmt 0/3). Hinting игнорируется, как в C; flex-depth игнорируется, как в C |
| `stbtt__buf`, CFF dict/index helpers | `Buf`, `cff_get_index`, `cff_int`, `dict_get(_ints)`, `cff_index_get`, `get_subrs`/`get_subr` | готово |
| `GetGlyphBitmapBox(Subpixel)` / codepoint-варианты | `glyph_bitmap_box(_subpixel)`, `codepoint_bitmap_box(_subpixel)` | готово (floor/ceil как в C) |
| `GetCodepointBitmap` / `GetGlyphBitmap` (+ Subpixel) | `codepoint_bitmap(_subpixel)`, `glyph_bitmap(_subpixel)` -> `Option<GlyphBitmap>` | готово; None только при обоих scale==0 (в C NULL), пустой глиф -> Some с 0x0 (в C NULL-указатель с выставленными размерами) |
| `MakeCodepointBitmap` / `MakeGlyphBitmap` (+ Subpixel) | `make_*_bitmap(_subpixel)` | готово, клиппинг по out_w/out_h/stride |
| `Make*BitmapSubpixelPrefilter` | `make_*_bitmap_subpixel_prefilter` -> `(sub_x, sub_y)` | готово (+ `h_prefilter`, `v_prefilter`, `oversample_shift`) |
| `stbtt_Rasterize`, `FlattenCurves`, tesselate curve/cubic | `rasterize`, `flatten_curves` | готово: тесселяция 1:1; растеризатор — собственная точная реализация покрытия пикселя (рёбра режутся по строкам/столбцам, signed area, округление `abs*255+0.5` как в C), не копия active-edge v2. Проверено байт-в-байт на 28 комбинациях (см. выше) |
| `BakeFontBitmap`, `GetBakedQuad` | `bake_font_bitmap`, `get_baked_quad` | готово (та же «crappy» полка x/y=1) |
| Pack API: `PackBegin/End`, `PackSetOversampling`, `PackFontRange(s)`, `GatherRects`, `PackRects`, `RenderIntoRects`, `GetPackedQuad` | `PackContext::{new,pack_end,set_oversampling,gather_rects,pack_rects,render_into_rects,pack_font_ranges,pack_font_range}`, `get_packed_quad`, `PackRange`, `PackedChar`, `Rect` | готово; упаковщик — shelf-fallback из самого `.h` (`stbrp_pack_rects`, когда нет stb_rect_pack.h), не skyline stb_rect_pack: позиции rect'ов при внешней stb_rect_pack будут другими. `PackContext` владеет `pixels: Vec<u8>` (в C — внешний буфер), `pack_end` — no-op (Drop) |
| SDF: `GetGlyphSDF`, `GetCodepointSDF` | `glyph_sdf`, `codepoint_sdf` -> `Option<SdfBitmap>` | готово: аналитические дистанции до линий и квадратичных Безье, `solve_cubic`/`cuberoot`, `compute_crossings_x`, `ray_intersect_bezier` 1:1. Байт-в-байт с C на проверенных глифах |
| `FindMatchingFont`, `GetFontNameString`, `CompareUTF8toUTF16_bigendian` | `find_matching_font`, `FontInfo::font_name_string`, `compare_utf8_to_utf16_bigendian(_prefix)` | готово (matchpair/matches, macStyle-проверка, UTF-16BE суррогаты) |
| `FreeShape`, `FreeBitmap`, `FreeSDF` | — | не нужны: Rust Drop (Vec); отдельных функций нет |
| `stbtt__hheap`, active-edge v1/v2 внутренности; `STBTT_RASTERIZER_VERSION 1` | — | не портировано: заменено своим растеризатором; v1 не поддерживается |
| Allocator/userdata колбэки (`STBTT_malloc` и т.п.) | — | нет (Rust-аллокатор) |
| `todo!()`-стабы | — | **нет ни одного** (`grep todo!` по lib.rs — только упоминание в доккомментарии) |

## Сознательные отклонения от C (безопасность/идиоматичность)

- Все чтения из файла защищены: выход за границы даёт 0 вместо UB (C падал/UB на битых файлах).
- Рекурсия compound ограничена глубиной 32 (в C — без лимита; самоссылающийся глиф убьёт стек в C).
- Защитные ветки там, где C читает «до» начала таблицы (numLongHorMetrics==0, отрицательные индексы глифов, hmtx/loca за EOF).
- FlattenCurves: двухпроходная схема C схлопнута в один проход (результат тот же).
- `h_prefilter`/`v_prefilter`: ветки switch (2..5) схлопнуты в общий цикл; хвост, где C ассертил нули, обрабатывается общим циклом (результат тот же при нулевом хвосте).

## NEEDS (что докрутить, если понадобится)

1. **Compound matching-point**: восстановить координаты компонента по номерам точек предыдущего компонента (в оригинале это TODO; встречается редко).
2. **cmap format 2** (high-byte CJK): не реализован, как и в C.
3. **Перекрывающиеся контуры**: если критична байт-в-байт совместимость с v2 именно на самопересекающихся глифах — портировать `stbtt__rasterize_sorted_edges` v2 один в один (сейчас поведение «правильнее» C, но отличается).
4. **Реальный stb_rect_pack** вместо shelf-fallback, если нужна плотность атласов как у skyline-упаковки.
5. Не тестировано на: настоящем TTC из поставки ОС (тест только синтетический), Apple `true`-шрифтах и variable fonts (VF-таблицы оригиналом не поддерживаются — как и в C), глифах с matching-point compound.
6. Системные шрифты в тестах ищутся по фиксированным путям дистрибутива (`/usr/share/fonts/liberation/...`, `/usr/share/fonts/gsfonts/...`); на другой машине тесты просто пропускаются (синтетический TTF самодостаточен).

## Файлы

- `Cargo.toml` — пакет `w3_b173`, edition 2021, без зависимостей.
- `src/lib.rs` — весь порт + тесты.
- `SUMMARY.md` — этот файл.
