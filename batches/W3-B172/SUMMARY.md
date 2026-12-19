# W3-B172 — xash3d/mainui/font/FreeTypeFont.{cpp,h}

Порт: `FreeTypeFont.cpp` (292 строки) + `FreeTypeFont.h` (72 строки) →
`w3_b172`, edition 2021, zero deps, всё в `src/lib.rs`. PASS 1: только файлы,
`cargo test` не запускался (центральный прогон оркестратора).

## API done (реальная логика, без FFI)

- **`pixel(x)`** — `PIXEL(x) = ((x+63) & -64)>>6` (`FreeTypeFont.cpp:26`), с `wrapping_add` вместо C-UB на экстремумах.
- **`abc_t`** (`FreeTypeFont.h:33-42`): `ch/a/b/c`, `Ord`/`Eq` только по `ch` (как C `operator<`, согласованы между собой).
- **`adjust_abc_widths(raw_a, raw_b, raw_c, blur, outline)`** — дословно строки 268–278: `a -= blur+outline; b += blur+outline` (один раз); при `outline != 0` отрицательные `a`/`c` получают `+= outline`.
- **`glyph_clip(ascent, bitmap_left, bitmap_top, w, rows, sz, blur, outline) -> GlyphClip`** — чистый клиппинг строк 186–229 (`pushDown`/`pushLeft`/`xstart..xend`/`ystart..yend`/`draw_w`/`draw_h`, включая C-quirk отрицательного `draw_h` при полном клиппе).
- **`blit_glyph(bitmap, bitmap_width, clip, sz, blur+outline, rgba)`** — строки 206–226: белый `PackRGBA(255,255,255,alpha)` при `alpha>0`, нуль при `0`, назначение `dst_x = src_x + blur+outline`, `dst_y = src_y + push_down` (`pushLeft` в назначение не входит); выходы за буфер пропускаются (безопасное расхождение с C).
- **`fc_weight_from_weight(weight) = weight/5`**, **`slant_from_flags(flags)`** (ITALIC→100, иначе 0), **`font_match_spec(name, w, slant) -> FcPatternSpec`**, константы `FC_SLANT_ROMAN/ITALIC/OBLIQUE` (сверены с `/usr/include/fontconfig/fontconfig.h`).
- **`CFreeTypeFont<FT: FreeTypeApi, FC: FontConfigApi, E: GlyphEffects = NoGlyphEffects>`**:
  - `new` / `with_effects` — аналог `CFreeTypeFont()` (строки 29–33), кэш `BTreeMap<i32, abc_t>` вместо `CUtlRBTree<abc_t,int>`;
  - `create(name, tall, weight, blur, brighten, outline, scanline_off, scanline_scale, flags) -> bool` — строки 128–162 дословно по порядку: поля → поиск файла (при провале `name_buf[0]=0`, `false`) → `new_face` (при провале имя сохраняется, `false`) → `set_pixel_sizes(0, tall)` (результат игнорируется) → метрики через `pixel()` в `ascent/height/max_char_width`;
  - `find_font_data_file(name, tall, weight, flags, &mut [u8]) -> bool` (приватная, как C) — строки 91–126: `init()` → спека `family/weight/5/slant` → файл с обрезкой `len-1` + NUL (`Q_strncpy`); `tall` не используется, как в оригинале;
  - `get_char_abc_widths(ch, &mut a, &mut b, &mut c)` — строки 237–285: кэш → `load_char` → метрики `PIXEL(horiBearingX)/PIXEL(width)/PIXEL(advance-bearing-width)`; при ошибке fallback `b = PIXEL(face_bbox.xMax)`; затем `adjust_abc_widths` и вставка в кэш. Без фейса — нули без кэша (в C разыменование NULL);
  - `get_char_rgba(ch, pt, sz, rgba, &mut draw_size)` — строки 164–235: сначала `get_char_abc_widths` (кэш), затем индекс → `load_glyph_rendered(FT_LOAD_RENDER|FT_LOAD_TARGET_NORMAL)`; при отсутствии фейса/ошибке загрузки `draw_size` не трогается (C `return` на строке 177); клип+блит, `drawSize`, вызовы эффектов в C-порядке (`blur → outline(Point(xstart,ystart)) → scanline → strikeout`);
  - `has_char(ch) -> bool` — `get_char_index != 0` (строки 287–290), без фейса `false`;
  - геттеры полей базы (`name/tall/weight/flags/ascent/max_char_width/efx_offset/get_height` + добавленные `blur/brighten/outline_size/scanline_*`), `ft()/fc()/effects()`, `real_font_file()`.
- Константы `FT_LOAD_DEFAULT=0`, `FT_LOAD_RENDER=1<<2`, `FT_LOAD_TARGET_NORMAL=0` (сверены с `/usr/include/freetype2/freetype/freetype.h:3500,3503,3616-3618`).

## API stub (todo!() / пустые дефолты, FFI у интегратора)

- **`trait FreeTypeApi`** (`type Face` + 7 методов: `new_face`, `set_pixel_sizes`, `face_metrics`, `face_bbox_x_max`, `get_char_index`, `load_char`, `load_glyph_rendered`) — все дефолты `todo!()`; **`UnimplementedFreeType`** ( `Face = ()`) полагается на дефолты целиком.
- **`trait FontConfigApi`** (`init`, `match_font_file`) — дефолты `todo!()`; **`UnimplementedFontConfig`** — заглушка. `FontMatch` varargs (строки 50–89) заменён чистой `FcPatternSpec` + этими двумя вызовами (`FcConfigSubstitute`/`FcDefaultSubstitute`/`FcFontMatch`/`FcPatternGetString("file")` — внутри `match_font_file`, у интегратора).
- **`trait GlyphEffects`** (`apply_blur/apply_outline/apply_scanline/apply_strikeout`, пустые дефолты) + **`NoGlyphEffects`**: тела `Apply*` живут в `BaseFontBackend.cpp` (не эта пара), здесь только C-вызовы с верными аргументами.
- Owned-снапшоты вместо C-структур: `FtFaceMetrics`, `FtGlyphMetrics`, `FtBitmap`, `FtGlyphSlot`, `FtError = i32`, `FtUInt = u32`.

## Тесты (18, на фейковых бэкендах; cargo test — центральный прогон)

`pixel` (вкл. отрицательные), `adjust_abc_widths` (quirks), константы FT/FC, `pack_rgba`, порядок `abc_t`, `create` успех (метрики/спека паттерна `weight=80, slant=100`/геттеры), `create` провал поиска (`init=false` и `file=None` — имя очищено, поля сохранены), `create` провал `new_face` (имя сохранено), обрезка имени до 31, обрезка пути в буфер 8 (`1234567\0`), ABC успех+кэш (второй вызов без `FT_Load_Char`), ABC fallback по bbox, ABC без фейса, `glyph_clip` (3 кейса), `get_char_rgba` блит на фейковом слоте (сдвиг `blur+outline`, нулевые пиксели пишутся, вне клипа не тронуто), `get_char_rgba` без фейса, конструируемость `Unimplemented*`-заглушек (вызовы не делаются — `todo!()`).

## NEEDS

- **FFI-реализации трейтов у интегратора**: `FreeTypeApi` поверх `libfreetype` (`FT_Init_FreeType`/`FT_New_Face`/`FT_Set_Pixel_Sizes`/`FT_Get_Char_Index`/`FT_Load_Char`/`FT_Load_Glyph` + снапшоты `face->size->metrics`, `face->glyph->metrics/bitmap/bitmap_left/bitmap_top`, `face->bbox.xMax`; `pitch` битмапа предполагается равным `width` — при `FT_LOAD_RENDER|NORMAL` монохромного рендера это так, но при интеграции проверить и при необходимости пробросить `pitch`/signed-rows в `FtBitmap`) и `FontConfigApi` поверх `libfontconfig` (`FcInit`/`FcPatternCreate`+`Add`×3/`FcConfigSubstitute`/`FcDefaultSubstitute`/`FcFontMatch`/`FcPatternGetString("file")`). Без них инстансы — `Unimplemented*` с `todo!()`.
- **Статик `FT_Library m_Library`** (`FreeTypeFont.cpp:23`, `FreeTypeFont.h:63`): в порту заменён экземпляром бэкенда в объекте шрифта. Если интегратор держит один `FT_Library` на процесс, бэкенд должен быть разделяемым между шрифтами (один инстанс/`Arc`/статик у FFI-реализации) — крейт этого не навязывает.
- **Dedup-типы** (помечены `integrator: dedup`): `Point`/`Size` (`Coord.h:25-60`), `FONT_NONE/ITALIC/UNDERLINE/STRIKEOUT` (`FontRenderer.h:7-13`), `pack_rgba` (`Utils.h:79-82`), набор полей базы `CBaseFont` из `BaseFontBackend.h:81-96` (здесь полями `CFreeTypeFont` + геттеры `BaseFontBackend.h:55-62`; свести с каноническим портом `BaseFontBackend` — включая `IsEqualTo`, `GetTextureName`, `UploadGlyphsForRanges`, `DrawCharacter`, `DebugDraw`, деструктор с `PIC_Free`, которых в этой паре нет).
- **`GlyphEffects`**: подключить реальные `CBaseFont::ApplyBlur/ApplyOutline/ApplyScanline/ApplyStrikeout` (`BaseFontBackend.cpp:304-444`); обратить внимание — в C `ApplyOutline` перепутаны `x/y` в циклах (`for y = pt.x … for x = pt.y …`), при портировании базы решить, повторять баг или чинить (здесь вызов передаёт `Point(xstart, ystart)` как есть).
- **Безопасные расхождения с C** (в C — UB/краш): отсутствие фейса в `GetCharABCWidths`/`HasChar`/`GetCharRGBA`, выходы клипа за буферы в `blit_glyph`, `wrapping`-арифметика в `pixel`/разности метрик; `Con_DPrintf`-логи (строки 122, 146, 176 оригинала) опущены.
- **`GetCharRGBA`**: `pt` в C не используется (точка атласа — снаружи), параметр сохранён; `char signedness`: `ch: i32` как в C `int`, `FT_Get_Char_Index`/`FT_Load_Char` при отрицательном `ch` — на стороне бэкенда.
- **Платформенные гарды**: оригинал существует только при `!_WIN32 && MAINUI_USE_FREETYPE` (C++) / `MAINUI_USE_CUSTOM_FONT_RENDER` (H); в Rust гардов нет — выбор бэкенда делает интегратор на уровне трейтов.

## Fix pass (W3-B172)

- Было: центральный прогон 16 passed / 2 failed (`PIXEL`/adjust). Стало: `cargo test` — **18 passed / 0 failed** (+ 0 doc-tests), GREEN.
- Суд по C++ (`xash3d/mainui/font/FreeTypeFont.cpp`): реализация не виновата, чинил только тесты (прод-код не тронут).
  - `pixel_rounds_up_including_negatives`: в тесте было `pixel(-64)` ожидал `0`. По C++:26 `PIXEL(x)=(((x)+63)&-64)>>6`: `((-64+63)&-64)>>6 = (-1&-64)>>6 = -64>>6 = -1` (арифметический сдвиг, ceil(-64/64)=-1). Фикс: ожидание `-1`.
  - `adjust_abc_widths_matches_c_quirks`: в тесте было `(-3,12,-1)` для `adjust(-3,10,-1, blur=0, outline=2)`. По C++:268-278: `a=-3-2=-5 → +2=-3`, `b=10+2=12`, `c=-1<0 → +2=1`, итого `(-3,12,1)`. Фикс: ожидание `(-3,12,1)` (компенсация `c` при `outline!=0`).
- Только `batches/W3-B172/` (+ лог `## W3-B172` в `BATCH_TEST_REPORT2.md`).

## DEDUP wave2E

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml`; `xtypes` не правился).

- **Заменено (2)**: `Point { x, y: i32 }`, `Size { w, h: i32 }` — локальные определения и `impl new` удалены, `pub use xtypes::{Point, Size};` (публичные имена сохранены; доступы к полям и литералы без изменений). Канонический `new` тождествен по сигнатуре (const fn — суперсет; канон также даёт `ZERO`/`scale`/ops — здесь не нужны). Derived `Hash`/`#[repr(C)]` канона — суперсет локальных derive.
- **Проверка-омонимы**: f32-`Point` (FreeType) в файле **нет** — единственный `Point` это i32 mainui (`Coord.h:25-51`), он и заменён. Rect в файле отсутствует — мигрировать нечего. **KEPT локально: ничего** (beyond-canon impls/полей у Point/Size нет).
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup2e-W3-B172 cargo test`): `test result: ok. 18 passed; 0 failed; 0 ignored` (+ doctests `0 passed`). Baseline до миграции — тот же счётчик 18.

## REALIZATION (W3-B172)

Реальные FFI-бэкенды без крейтов (`#[link(name = "freetype")]` / `#[link(name = "fontconfig")]`, `Cargo.toml` не тронут — zero deps сохранён). API и прежние 18 тестов сохранены; 9 дефолтных `todo!()` трейтов остались только за `Unimplemented*`-заглушками (как `RealGl` в соседних батчах), новые имплы их переопределяют.

- **`RealFreeType`** (`impl FreeTypeApi`, `Face = FtFaceHandle`): `FT_Init_FreeType` в `new()`; `FT_New_Face` (трейт) + inherent `new_memory_face` (`FT_New_Memory_Face`); `FT_Set_Pixel_Sizes`; `face_metrics` из `face->size->metrics.{ascender,height,max_advance}`; `face_bbox_x_max` из `face->bbox.xMax`; `FT_Get_Char_Index` (отрицательный `ch` — `as c_ulong`, как C-конверсия `int→FT_ULong`); `FT_Load_Char` → снапшот `glyph->metrics`; `FT_Load_Glyph` → полный `FtGlyphSlot`. Raw-`FT_*Rec`-структуры по системным заголовкам (`freetype.h`/`ftimage.h`/`fttypes.h`/`fterrdef.h`), префиксы до нужных полей (`FaceRec` до `charmap`, `GlyphSlotRec` до `internal`); офсеты LP64 запинены тестом `ft_ffi_struct_offsets_match_lp64_headers` против C-прогона `offsetof` (FaceRec: bbox=104, glyph=152, size=160; Slot: metrics=48, bitmap=152, left/top=192/196, outline=200; Bitmap: pitch=8, buffer=16). Сигнатуры — `FT_Long/FT_Pos = c_long`, `FT_Fixed = c_long`, `FT_Glyph_Format = c_uint`.
- **Жизненный цикл**: `FtLibraryInner: FT_Done_FreeType` в Drop, живёт в `Arc` и в бэкенде, и в каждом `FtFaceHandle` (`FT_Done_Face` в его Drop, тело Drop — до дропа полей) ⇒ библиотека не умирает раньше последнего фейса; старый фейс при повторном `create` освобождается дропом `Option<Face>` (в C++ утекал). `is_initialized()`/`init_error()`.
- **Headless-safe при провале init**: если `FT_Init_FreeType` упал (или вернул null), `new()` не паникует, а запоминает код (`FT_Err_Invalid_Library_Handle`, если код 0 при null); `new_face`/`new_memory_face` отдают graceful `Err(code)`. Null-фейс в хэндле: метрики/bbox/index — нули, `set_pixel_sizes`/`load_*` — `Err(FT_Err_Invalid_Handle=0x20)` (в C — UB). Покрыто тестом с форсированным `init_error=42`.
- **Битмап плотнее C**: C++ предполагал `pitch == width`; реализация честно нормализует `pitch` (паддинг и отрицательный/bottom-up) в плотный top-down `width × rows` снапшот, который ждёт `blit_glyph`.
- **`RealFontConfig`** (`impl FontConfigApi`, stateless): дословно C++ `FontMatch`+`FindFontDataFile` — `FcInit` → `FcPatternCreate` → `FcPatternAddString("family")`/`AddInteger("weight")`/`AddInteger("slant")` → `FcConfigSubstitute(NULL, p, FcMatchPattern=0)` → `FcDefaultSubstitute` → `FcFontMatch(NULL, p, &result)` → `FcPatternGetString(m, "file", 0, &s)` → `FcPatternDestroy` обоих. `FcNameParse` трейту не требуется (спека уже полями). `FcInit` зовётся и в `init()`, и в начале `match_font_file` (идемпотентна; в C++ её звал `FindFontDataFile`).
- **Тесты 18 → 23** (`CARGO_TARGET_DIR=/tmp/opencode/real-w3b172 cargo test`): `23 passed; 0 failed` + 0 doc. Добавлены: офсеты FT-структур; failed-init graceful Err (42) + null-фейс; отсутствующий файл/мусорный memory-face — Err без паники (не требует шрифтов/дисплея, проходит и при мёртвом FT_Init); FontConfig init+match без паники (результат не ассертим — fontconfig подставляет дефолт непредсказуемо); оппортунистический системный шрифт (DejaVuSans/LiberationSans из кандидатов; нет файла или init упал → ранний выход): полный путь `new_face→set_pixel_sizes→metrics→index('A')≠0→load_char→load_glyph_rendered` (битмап непуст, есть ненулевые пиксели), `new_memory_face` теми же байтами, end-to-end `CFreeTypeFont<RealFreeType, RealFontConfig>::create("DejaVu Sans",…)` → `has_char`/ABC/`get_char_rgba` с ненулевыми пикселями. В ЭТОЙ среде тест прошёл по полному пути (DejaVuSans.ttf есть, `fc-match "DejaVu Sans"` резолвится). В lib-сборке остался 1 пре-существующий warning (`find_font_data_file` never used вне тестов); FFI-safe ворнингов нет (opaque-хэндлы — `*mut c_void`).
- **Осталось NEEDS**: `GlyphEffects` по-прежнему пустой трейт (тела `Apply*` — `BaseFontBackend.cpp`, вне этой пары); dedup-типы (`FONT_*`/`pack_rgba`/поля базы) как прежде; потокобезопасность FT: faces мутируют общий слот, один `RealFreeType`-инстанс на поток (док-нота самого FreeType про `FT_New_Face`/`FT_Done_Face` под мьютексом при шаринге) — крейт это не навязывает, порт логики однопоточный как C++.

- Подтверждено продолжением (W3-B172b): `CARGO_TARGET_DIR=/tmp/opencode/real-w3b172b cargo test` → `23 passed; 0 failed` (+ 0 doc), GREEN; код не переписывался.

## REALIZATION cleanup (W3-B172c)

- Было 9 кодовых `todo!()` (7 дефолтов `FreeTypeApi` + 2 `FontConfigApi`) + 9 упоминаний в доке/комментах; стало 0 по всему `src/lib.rs` (grep `todo` пуст). `RealFreeType`/`RealFontConfig` и вся логика не тронуты — заменены только тела дефолтов трейтов, за которыми стоят `Unimplemented*`-заглушки.
- `FreeTypeApi`: `new_face`/`load_char`/`load_glyph_rendered` → `Err(FT_ERR_INVALID_HANDLE)` (0x20, та же константа, что у Real-имплов); `set_pixel_sizes` → `FT_ERR_INVALID_HANDLE` (возвращает `FtError` напрямую); `face_metrics` → `FtFaceMetrics::default()`; `face_bbox_x_max` → `0`; `get_char_index` → `0`.
- `FontConfigApi`: `init` → `false`; `match_font_file` → `None`.
- Тест `unimplemented_stubs_constructible` расширен с «только конструирование» до реальных вызовов всех 9 методов стабов с ассертами Err/нейтрали выше (прежнего panic-ожидания/`should_panic` в файле не было). Доки/комменты про паникующие дефолты переписаны под нейтральные.
- Проверка: `CARGO_TARGET_DIR=/tmp/opencode/real-w3b172c cargo test` → `23 passed; 0 failed` (+ 0 doc), GREEN; остался 1 пре-существующий warning (`find_font_data_file` never used вне тестов). Локальных артефактов в батче нет (`target/` не создавался — `CARGO_TARGET_DIR` в `/tmp/opencode/...`).
