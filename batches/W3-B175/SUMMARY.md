# W3-B175 — WinAPIFont.cpp/.h → Rust (PASS 1, файлы только)

Источник: `xash3d/mainui/font/WinAPIFont.cpp` (335 строк) + `WinAPIFont.h` (78 строк).
Крейт: `batches/W3-B175/`, package `w3_b175`, edition 2021, **zero deps**, `src/lib.rs` (1570 строк).
Только эта папка тронута. Локально: `cargo test` (target в `/tmp`, `Cargo.lock` убран) — **8/8 passed**; центральный тест оркестратора позже.

## API done — CWinAPIFont, логика реальная (6/6 сущностей)

- `CWinAPIFont::new()/default()` — база `BaseFont` по умолчанию, пустой ABC-кэш (`CUtlRBTree` → `BTreeMap<i32, AbcT>`, порядок только по `ch`), handles = 0, `bitmap_size=[0,0]`, `buf` пуст.
- `font_enum_proc(&mut CWinAPIFont) -> 0` — ставит `m_b_found = true` (CALLBACK из C).
- `create(name, tall, weight, blur, brighten, outline, scanline_off, scanline_scale, flags, gdi, log) -> bool` — перенос дословно: `Q_strncpy` имени, `m_iTall = tall + 6`, `CreateCompatibleDC`, enum-проверка семейства (`m_bFound` → `Con_DPrintf "...: no font found"`), `CreateFontA(tall', 0,0,0, weight, italic/underline/strikeout из flags как bool, DEFAULT_CHARSET, OUT/CLIP_DEFAULT_PRECIS, PROOF_QUALITY, DEFAULT_PITCH|FF_DONTCARE, face)`, `SetMapMode(MM_TEXT)`/`SelectObject`/`SetTextAlign(TA_LEFT|TA_TOP|TA_UPDATECP)`, `GetTextMetrics` (failure → отдельный лог), `height = tmHeight + 2*outline`, `maxCharWidth/ascent`, `bitmapSize = [maxW + 2*outline, tmHeight + 2*outline]`, `BITMAPINFOHEADER{size=40, w, -h, 1, 32, BI_RGB}` → `CreateDIBSection(DIB_RGB_COLORS)` → `SelectObject`. Возвраты `false` — как в C (без cleanup).
- `get_char_abc_widths(gdi, ch) -> (a,b,c)` — кэш-хит без GDI; иначе `SelectObject` + `GetCharABCWidthsW`, при отказе `...A` (ленивое `or_else`, как `||` в C), при полном отказе `a=0, b=maxCharWidth, c=0`; коррекция `a -= blur+outline; b += blur+outline;` и при `outline!=0` отрицательные `a/c += outline`; запись в кэш уже скорректированных значений.
- `get_char_rgba(gdi, effects, ch, pt, sz, rgba) -> Size` — оба пути реальные:
  - glyph-путь: `GetGlyphOutline(GGO_GRAY8_BITMAP, MAT2{{1,0},{0,0},{0,0},{0,1}})`, буфер по `bytes_needed`, строки на DWORD-границе (`wide%4`), `pushDown = ascent - origin.y`, `xstart = blackBoxX>=b+2 ? (blackBoxX-b)/2 : 0`, `x = i-xstart+blur+outline`, `gray→RGBA: a=min(gray/64,1)`, `drawSize = {blackBoxX-xstart+2*outline+2*blur, blackBoxY}`.
  - fallback (DIB): `SetBkColor(black)/SetTextColor(white)/SetBkMode(OPAQUE)`, `MoveToEx` (underline → `(0,0)`, иначе `(-a,0)`), `ExtTextOutW(ch as u16)`, `SetBkMode(TRANSPARENT)`, кламп `wide/tall` по `bitmapSize`, копирование внутренней области (без рамки outline), таб → `rgb=0`, `alpha = r*0.34+g*0.55+b*0.11` (trunc), `drawSize = {wide+outline+2*blur, tall}` — `+outline`, не `*2`, как в C.
  - после обоих путей эффекты в порядке C: `ApplyBlur → ApplyOutline(Point(0,0)) → ApplyScanline → ApplyStrikeout`. Параметр `pt` игнорируется (как в C).
- `has_char(ch) -> true` — всегда (как в C).
- Чистые хелперы (без GDI, покрыты тестами): `q_strncpy`, `dword_aligned_stride`, `glyph_xstart`, `grayscale_to_rgba`, `luminance_alpha`, `abc_fallback`, `adjust_abc_widths`, `rgb`.
- Геттеры базы/полей: `get_height/get_tall/get_name/get_ascent/get_max_char_width/get_flags/get_weight/get_efx_offset/get_ellipsis_wide`, `h_font/h_dc/h_dib/bitmap_size/buf/buf_mut/abc_cache_len/abc_cache_get/clear_abc_cache`.

## Stub — трейты с `todo!()`-дефолтами (21 метод)

- `trait WinGdi` (16 методов, все по умолчанию `todo!("Win32 GDI: …")`, реальной Win32-реализации нет): `create_compatible_dc`, `enum_font_families_ex(dc, &LogFontA, callback)`, `create_font_a` (14 аргументов как в C), `set_map_mode`, `select_object`, `set_text_align`, `get_text_metrics`, `create_dib_section -> (HBitmap, Vec<u8>)`, `get_char_abc_widths_w/a`, `get_glyph_outline(..., Option<&mut [u8]>)`, `set_bk_color`, `set_text_color`, `set_bk_mode`, `move_to_ex`, `ext_text_out_w(dc, dib, &[u16])` — `dib`-слайс моделирует общий `m_pBuf` (в C ExtTextOutW пишет в биты DIB напрямую).
- `trait FontEffects` (4 метода, `todo!()`): `apply_blur(blur, brighten, sz, rgba)`, `apply_outline(outline, pt, sz, rgba)`, `apply_scanline(offset, scale, sz, rgba)`, `apply_strikeout(flags, sz, rgba)` — это `CBaseFont::Apply*` чужого батча, состояние шрифта передано явно.
- `trait DebugLog` (1 метод, `todo!()`): `con_dprintf` — движковый `Con_DPrintf`.
- Тесты (8 шт.) гоняют фейковый `FakeGdi` + записывающий `RecEffects`/`RecLog` внутри `#[cfg(test)]` — только переопределённые методы.

## dedup — минимальные локальные типы (помечены `dedup` в коде)

- `Point{x,y}`, `Size{w,h}` — Coord.h; `BaseFont` — подмножество `CBaseFont` (только поля, нужные WinAPIFont + геттеры; без `m_glyphs`/атласа/DrawCharacter); `AbcT{ch,a,b,c}` (+ `Ord` только по `ch`, как `operator<`); `LogFontA{charset, pitch_and_family, face_name[32]}` — только используемые поля LOGFONTA; `BitmapInfoHeader` — целиком (`#[repr(C)]`, 40 байт); `TextMetric{height, max_char_width, ascent}`, `GlyphMetrics{black_box_x/y, origin_x/y}`, `GlyphOutline`, `Mat2` + `MAT2_IDENTITY`, `AbcWidths`; константы `FONT_*`, Win32 (`DEFAULT_CHARSET, PROOF_QUALITY, MM_TEXT, TA_*, GGO_GRAY8_BITMAP=6, BI_RGB, DIB_RGB_COLORS, OPAQUE/TRANSPARENT`); handles — `usize` (0 = NULL).

## NEEDS (для сведения в общий крейт)

- Реальный `Win32Gdi: WinGdi` (`#[cfg(windows)]`, windows-sys/winapi в интеграционном крейте): все 16 вызовов, живой HWND/DC-контекст, `EnumFontFamiliesExA` с настоящим колбэком, ANSI-вызовы `CreateFontA/EnumFontFamiliesExA` (имя — обрезанные `Q_strncpy` байты ANSI, не UTF-8 `String`: текущий `face_name_str()` — lossy, передаче в трейт стоит перейти на `&[u8]`), время жизни DIB-битов без копии в `Vec` (сейчас владение битами у шрифта — дизайнерский костыль PASS 1), `GetGlyphOutline` с wchar-конверсией, `ExtTextOutW` в DIB.
- Заменить `FontEffects`-стабы на реальные `CBaseFont::Apply*` из BaseFontBackend-батча (включая известный баг базы `pt.x/pt.y` в ApplyOutline — он там, не здесь); `BaseFont`-dedup → настоящий базовый тип (glyph-атлас, `DrawCharacter`, `UploadGlyphsForRanges`, `IsEqualTo`, `GetTextureName` здесь не портированы — зона базы).
- `Con_DPrintf` — реальный лог движка.
- Cleanup: в C DC/HFONT/HBITMAP никогда не освобождаются, деструктор пуст (утечка на каждый шрифт) — решить в интеграции (DeleteDC/DeleteObject в Drop или осознанно сохранить паритет). Пути отказа в Create тоже без cleanup, как в C.
- Безопасные отклонения от C (зафиксированы комментариями): `m_b_found` zero-init + сброс перед enum (в C поле публичное и неинициализировано в ctor); в glyph/fallback-путях добавлены проверки `x>=0 && y>=0` и границ буферов `lpbuf/m_pBuf/rgba` — в C их нет (UB).

## DEDUP wave2E

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml`; `xtypes` не правился).

- **Заменено (2)**: `Point { x, y: i32 }`, `Size { w, h: i32 }` (Coord.h) — локальные определения и `impl new` удалены, `pub use xtypes::{Point, Size};` (публичные имена сохранены). Канонический `new` тождествен по сигнатуре (const fn — суперсет). Доступы к полям без изменений.
- **Rect**: в файле отсутствует — мигрировать нечего. **KEPT локально: ничего** (beyond-canon impls/полей у Point/Size нет).
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup2e-W3-B175 cargo test`): `test result: ok. 8 passed; 0 failed; 0 ignored` (+ doctests `0 passed`). Baseline до миграции — тот же счётчик 8.

## REALIZATION (W3-B175 pass, только эта папка)

WinAPI font backend — Windows-only в оригинале. Конкретика по платформам: `#[cfg(windows)]` — реальный FFI, `#[cfg(not(windows))]` — [`UnsupportedWinGdi`] с `Err(Unsupported)`. Сигнатуры трейтов и публичный API **не менялись** (FakeGdi в тестах переопределяет все методы, 8 старых тестов без правок зелёны); Err-семантика добавлена рядом: `GdiError::{Unsupported, Failed(&'static str)}`, `GdiResult<T>`, `ERR_UNSUPPORTED`, `UnsupportedWinGdi::last_error()/unsupported()`, алиас `DefaultGdi` (= Win32Gdi на Windows, = UnsupportedWinGdi иначе). В legacy-кодировке трейта Err = sentinel `0`/`None`/пусто.

Дефолтные тела трейтов — нейтральные sentinel'ы (колбэк enum не зовётся, DIB не трогается), поэтому голый `impl WinGdi for X {}` больше не паникует, а `create()` штатно возвращает `false`. `FontEffects` (4) и `DebugLog` (1) — нейтральные no-op дефолты (пиксели/сообщения не трогают; реальные Apply*/Con_DPrintf — чужие батчи движка).

### Per method: WinGdi (16) — Windows FFI / не-Windows Err / дефолт трейта

| Метод трейта | `Win32Gdi` (cfg windows): extern "system" gdi32 | `UnsupportedWinGdi` (cfg not windows) |
|---|---|---|
| `create_compatible_dc` | `CreateCompatibleDC(NULL)` → handle as usize (0 при NULL) | fail→0 |
| `enum_font_families_ex` | `EnumFontFamiliesExA` + трамлин `win_font_enum_proc` (LPARAM = addr `*mut dyn FnMut()`, возвращает 0 как C) | fail→0, колбэк не зовётся |
| `create_font_a` | `CreateFontA` (14 арг. как в C, BOOL→i32, имя — байты до NUL + NUL) → None при NULL | fail→None |
| `set_map_mode` | `SetMapMode` | fail, no-op |
| `select_object` | `SelectObject` → previous as usize | fail→0 |
| `set_text_align` | `SetTextAlign(mode as u32)` | fail, no-op |
| `get_text_metrics` | `GetTextMetricsA` в полный `TextMetricWin` → маппинг height/max_char_width/ascent; 0→None | fail→None |
| `create_dib_section` | `CreateDIBSection` (BITMAPINFO из заголовка трейта), биты секции копируются в Vec; pointer/len секции кэшируются для ext-copy-back; NULL→(0,[]) | fail→(0,[]) |
| `get_char_abc_widths_w` | `GetCharABCWidthsW` → AbcWin→AbcWidths; 0→None | fail→None |
| `get_char_abc_widths_a` | `GetCharABCWidthsA`, аналогично | fail→None |
| `get_glyph_outline` | `GetGlyphOutlineW` (C: GetGlyphOutline при UNICODE), MAT2→Mat2Win, буфер как есть; `u32::MAX→-1` (fallback у caller'а) | fail→GlyphOutline::default |
| `set_bk_color` | `SetBkColor` → previous COLORREF | fail→0 |
| `set_text_color` | `SetTextColor` → previous COLORREF | fail→0 |
| `set_bk_mode` | `SetBkMode(mode as i32)` → previous | fail→0 |
| `move_to_ex` | `MoveToEx(..., NULL)` | fail, no-op |
| `ext_text_out_w` | `ExtTextOutW(dc,0,0,0,NULL,text,len,NULL)` в выбранную DIB-секцию, затем свежие биты секции копируются обратно в `dib`-слайс вызывающего | fail, DIB не тронут |

Дополнительно на Windows (хелперы, трейту не нужны): `create_font_indirect_a` — `CreateFontIndirectA` из полного `LogFontAWin`; `delete_object` — `DeleteObject`; `delete_dc` — `DeleteDC` (в C все три текут; освобождение здесь явное, на интеграции). Полные repr(C)-структуры `LogFontAWin/TextMetricWin/GlyphMetricsWin/Mat2Win/AbcWin/PointWin/BitmapInfoWin` лежат в приватном `mod win32_ffi` под `#[link(name="gdi32")]`, задокументированы per-struct.

### Per method: FontEffects (4) + DebugLog (1)

`apply_blur/apply_outline/apply_scanline/apply_strikeout` — дефолт no-op (RGBA не меняется), `con_dprintf` — дефолт no-op. Реальные тела — BaseFontBackend/движок, здесь нейтраль зафиксирована тестом `trait_defaults_are_neutral_and_do_not_panic`.

### Проверка

- Было: 21 стаб с паникой (16 WinGdi + 4 FontEffects + 1 DebugLog), тестов 8. Стало: **0** (grep по `src/lib.rs` — ни одного), тестов **10/10** (`CARGO_TARGET_DIR=/tmp/opencode/real-w3b175 cargo test`: 8 старых + `trait_defaults_are_neutral_and_do_not_panic` + `unsupported_backend_reports_err_and_create_fails_cleanly` под cfg not(windows)).
- Windows-код на Linux не компилируется (cfg вырезан), но проверен: rustfmt парсит весь файл; дополнительно типчек на трансформированной копии (`cfg(windows)`→`cfg(all())`) в /tmp — `cargo check` ok. Реальный windows-target не установлен, линковка с gdi32 не проверялась.
- Нерешённые NEEDS интеграции (без изменений с PASS 1): ANSI-имя в trait всё ещё `&str` (lossy из `face_name_str()`); кэш dib_bits в Win32Gdi жив, пока интеграция не вызовет delete_object; реальные Apply*/Con_DPrintf — чужие батчи.
