# W3-B010 — gl_image.c → Rust (FIX PASS + REALIZATION)

Источник: `xash3d/engine/client/gl_image.c` (4623 строки).
Крейт: `w3_b010`, edition 2021, ZERO deps, `src/lib.rs`.
Состояние: **REALIZATION, `cargo test` GREEN — 23 passed, 0 failed** (doc-tests: 0). todo/unimplemented-макросы: **0** (было 15 исполняемых: 10 дефолтов `GlBackend` + 2 декодера + studio/remap/filter).

## REALIZATION (W3-B010 continuation)

1. **GL — конкретный FFI** (`RealGl`, стиль W3-B003): поднабор
   `extern "C" #[link(name="GL")]` — Active/ClientActiveTexture, Enable/
   Disable, Bind/DeleteTextures, TexParameter{i,f,fv}, Hint/GetError,
   TexImage{1D,2D,3D}, TexSubImage{1D,2D,3D}, CompressedTex{Sub}Image{1D,2D,3D}.
   Маппинг 1-в-1 с C `GL_TextureImage`/`GL_TextureImageDXT` (cube →
   `GL_TEXTURE_CUBE_MAP_POSITIVE_X_ARB+side`, sub → SubImage*, compressed →
   размер = `data.len()`), `generate_mipmaps` = C SGIS-путь
   (Hint + TexParameteri(GENERATE_MIPMAP_SGIS, TRUE) + GetError-reset).
   Контекст не создаётся — текущий, от интегратора (документировано).
   Линковка проверена отдельным бинарём: `ldd` → libGL.so.1, `nm -D` →
   символы glTexImage2D/glCompressedTexImage2D/glBindTexture/… (лог:
   `/tmp/opencode/real-w3b010b`).
2. **Трейт-шов без паники**: дефолты `GlBackend` — пустые no-op (документировано);
   `NullGlBackend` (логика без GPU), `TodoGlBackend` — deprecated алиас на него
   (API PASS 1 сохранён), `RecordingGlBackend`+`RecordedUpload` — pub-запись
   запросов для тестов/интегратора.
3. **Remap реальный в батче**: `palette_hue_replace`/`image_remap`
   (Image_RemapInternal из img_utils.c дословно: suit 192–223 / plate
   160–191, Indexed32→палитра 24), `process_texture` remap-ветка больше не
   падает; провал remap = неизменённая загрузка, как в C `Image_Process`.
4. **Фильтр реальный в батче**: `image_apply_filter`+`FILTER_KERNELS`
   (Image_ApplyFilter из img_utils.c: 5×5 wrap, factor/bias, grayscale,
   TexEnv-blend симуляция, альфа цела; C-масштаб grayscale сохранён).
   Подключён в upload-пути вместо заглушки; DXT → false без мутации
   (в C там DecompressInternal — гард задокументирован).
5. **Фикс уровней мипов**: программные мипы шли все с `level: 0` — в
   реальном GL перезаписывали бы базу; теперь 1,2,… как `mipLevel` в C.
6. **Декодеры/студия — швы без паники**: `JpegDecoder`/`TodoDecoder` →
   `Err(UnsupportedFormat)` (точка подключения libjpeg; в C JPG-пути нет),
   `parse_studio_skin` без buf → `None` (NEEDS FS_Open .mdl). Тест
   `dispatch_jpeg_goes_to_decoder` переписан под Result-контракт; добавлены
   тесты null/recording-upload (уровни мипов), remap-диапазонов, фильтра.

## Что было (BATCH_TEST_REPORT2.md, `## W3-B010`)

`could not compile due to 3 previous errors` (+ overflow в тесте = 4).

## Исправления FIX PASS (минимальные, только `batches/W3-B010/`)

Компиляция (4 ошибки из лога):

1. `E0308` `force_rgba` (стр. 212): `UnsupportedFormat(&str)` → `.to_string()` (вариант хранит `String`).
2. `E0506` `build_mipmap` (стр. 1137/1156): замыкание `get` захватывало `buf` и мешало записи
   `buf[o+c]`. Заменено на свободную локальную `fn getv(buf, i, c)` — вызовы без захвата.
3. `E0499` `upload_texture` (стр. 3870): `tex = &mut self.slots[idx]` жил через цикл сторон,
   а после требовался второй mut-borrow `self.slots[idx].size += texsize`. Введён кэш
   `tex_flags_loop = tex.flags` перед циклом; внутри цикла только он. Borrow заканчивается до цикла.
4. `arithmetic_overflow` в тесте (стр. 4632): `(0 + 100 + 200 + 40) / 4` в `u8` → `((0u16 + …) / 4) as u8`.

Тесты (2 падения после оживления компиляции — порт верен, чинены фикстуры/ожидания, сверено с C):

5. `create_texture_and_builtin_default`: в C `(y<8)^(x<8)` в точке (0,0) — `false` →
   `0xFF000000` (чёрный), маджента `0xFFFF00FF` — в (8,0). Ожидание теста было перевёрнуто;
   теперь проверяются обе точки.
6. `script_add_program`: `RgbData::new_rgba` не выставляет `flags`, поэтому
   `calc_texture_samples(0)=1` на обеих картинках и `samples=1` вопреки ожидаемым 3.
   Реальный `FS_LoadImage` (LoadTGA) таким пикселям ставит `IMAGE_HAS_COLOR`.
   Фикстура переведена на `rgba_pic(…, IMAGE_HAS_COLOR)` — порт не тронут.

## Осталось (warning, не ошибки)

9 warnings в lib / 11 в lib test: лишние скобки, `mut` без нужды, unused `tflags`,
`Cursor::remaining`/`LoadCtx` dead code, non-snake-case хелпер. На GREEN не влияют.

## Заглушки оригинала (как в PASS 1; REALIZATION выше сняла все паники)

Остались швы без паник (не заглушки с паникой): JPG — `Decoder`/`JpegDecoder`
возвращает `Err` (libjpeg не подключён; в C JPG-пути нет), файловый путь
studio-skin без буфера — `None` (NEEDS FS_Open .mdl), DXT-декомпрессия в
фильтре — `false`. Блок image-program в C мёртв (`#if 0`), здесь портирован
живыми чистыми функциями.
