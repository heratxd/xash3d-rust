# W3-B007 — gl_draw.c → Rust (PASS 1, файлы только; cargo test — оркестратор)

Источник: `xash3d/engine/client/gl_draw.c` (283 строки, 8 функций). Крейт: `w3_b007`, edition 2021, zero deps, `src/lib.rs`.

## Сделано REAL (геометрия/математика, не стабы)

- Квады в порядке `GL_QUADS` оригинала (лев-верх, прав-верх, прав-низ, лев-низ):
  `stretch_pic_quad` (StretchPic), `tile_clear_quad` (TileClear: UV = пиксель/srcSize,
  вещественное деление как в C), `stretch_raw_quad` (полный UV 0..1), `Quad::to_triangles`
  + `QUAD_INDICES=[0,1,2,0,2,3]`.
- Целые размеры: `nearest_pow` (порт `NearestPOW` из mathlib.c, вкл. `<=0→1`, down/up),
  `bound` (кламп).
- Планы загрузки РЕАЛЬНО по C-логике: `plan_stretch_raw` (без NPOT: cols вниз/rows вверх,
  ресемпл при несовпадении), `plan_upload_stretch_raw` (без NPOT: NearestPOW по
  запрошенным width/height; с NPOT: `bound(128,size,max)`), проверка `max_2d_texture_size`
  после резолюции → `DrawError::ExceedsMax2dTextureSize` (в C — `Host_Error`).
- `r_get_texture_parms` / `r_get_sprite_parms` / `r_get_sprite_texture` — 1:1 семантика
  (Option-выходы; спрайт: ранний выход при не-спрайта, `cache.data` проверяется только
  в GetSpriteTexture, как в C).
- Тонкие обёртки с реальным возвратом квада: `r_draw_stretch_pic`, `r_draw_tile_clear`,
  `r_draw_stretch_raw` (sub-image при совпадении размера+dirty, TexImage при ресайзе,
  размеры в исходе обновляются независимо от dirty — как мутация `tex->width` в C),
  `r_upload_stretch_raw` (bind KEEP_UNIT, формат текстуры, filter после обновления размера).
- `R_Set2DMode`: `GlState2D` + `r_set_2d_mode` — enable no-op если уже в 2D,
  ortho `(0,w,h,0,-99999,99999)` (`ortho_for_screen`), disable всегда выполняет
  восстановление (как в C, без ранней проверки).
- 15 юнит-тестов в `lib.rs` (PASS 1 не гонялись по заданию — центральный cargo test).
  Проверяют: порядок вершин/UV, tile-математику, nearest_pow/bound, оба плана,
  error-limit, parm-выходы, спрайты, sub/image/resample пути, KEEP_UNIT+filter,
  идемпотентность 2D-enable и ortho значения.

## Стаб/DEDUP-поверхность (локальные трейты, настоящий GL — у потребителей)

- `GlBackend` (23 метода, все вызовы GL файла): bind/render-mode/color, NPOT/max-size,
  resample, tex sub/image/filter, blend/alpha/env, viewport/matrix/ortho/cull/depth,
  load 3D-матриц. Immediate-mode эмиттент (`pglBegin/Vertex2f`) не моделируется —
  бэкенд получает только сайд-эффекты, квад возвращает вызывающий код.
- `TextureProvider`/`SpriteProvider` + минимальные `TextureInfo` (подмножество
  `gltexture_t`: srcWidth/srcHeight/width/height/format), `SpriteModelInfo`/
  `SpriteFrameInfo` (подмножества `model_t`/`mspriteframe_t`). Все помечены `DEDUP`.
- Глобалы C заменены параметрами: `cls.tileImage`, `tr.cinTexture`, `glConfig`,
  `glState`, `RI.*` — аргументы/состояние вызывающего.

## NEEDS (для центральной интеграции)

- Реальный `GlBackend` на движковый GL (bind units `XASH_TEXTURE0`/`GL_KEEP_UNIT`,
  BGRA source format в TexImage — в трейтах опущен, только internal format);
  связывание `TextureProvider` с реестром текстур (`R_GetTexture`), `SpriteProvider`
  с `R_GetSpriteFrame` (время 0.0 как в C).
- Тест `draw_stretch_raw_resamples_without_npot` ждёт resample-буфер `64*64*4` байт
  от фейка — реальный `GL_ResampleTexture` должен давать BGRA того же размера.
- Отклонения от C задокументированы в коде: нет текстуры → `None`/`Err` вместо
  разыменования NULL; переполнение лимита → `DrawError` вместо `Host_Error`;
  `nearest_pow` на i64 (C — UB-сдвиг int на огромных размерах).
