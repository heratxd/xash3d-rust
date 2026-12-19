# W3-B020 — gl_rsurf.c → Rust (PASS 1 + FIX PASS)

Источник: `xash3d/engine/client/gl_rsurf.c` (4011 строк) → крейт
`batches/W3-B020/` (`w3_b020`, edition 2021, 0 зависимостей, `src/lib.rs`).
FIX PASS: `cargo test` — 24 passed / 0 failed (было 21/3). Все три падения
оказались ошибками тестов, не кода; продакшн-код не тронут, сверено с C.

## Реализовано (данные, не заглушки)

| Группа | API (ключевое) |
|---|---|
| Константы/ошибки | `BLOCK_SIZE_MAX`, `SURF_*`, `K_RENDER_*`, `RsurfError` (Host_Error → Err) |
| Математика | `dot3/sub3/normalize3`, `plane_diff`, `box_on_plane_side`, `bound_poly` |
| DEDUP-типы BSP | `Plane`, `TextureDef`, `TexInfoDef`, `Surface`, `ExtraSurf`, `Model`, `BspNode/BspLeaf`, `GlPoly/PolyVert`, `DLight` — помечены `DEDUP`, указатели заменены индексами/смещениями |
| Полигоны | `surface_tex_coords`, `gl_build_polygon_from_surface` (+colinear elimination, счётчик), `gl_subdivide_surface`, `subdivide_polygon_r` (рекурсия по осям, центр+кольцо), `face_vertex_positions` (знаковые edges) |
| Текстурная анимация | `texture_random_tiling`, `texture_anim`, `texture_animation` (цепочки индексами, лимит 100) |
| Световые карты | `sample_counts`, `LightmapState::alloc_block/init_block/block_height` (точный порт цикла `LM_AllocBlock`, включая поведение `best`), `build_lightmap_blocklights/into`, `build_deluxe_*`, `add_dynamic_lights`, `set_cache_state`, `check_lightmap`, `BuildTextureGammaTable` |
| Загрузка карт | `lm_upload_block`, `lm_upload_dynamic_block`, `gl_create_surface_lightmap`, `gl_build_lightmaps`, `gl_rebuild_lightmaps`, `free_textures_until_zero`, `parse_deluxe_map`, `deluxe_filename` |
| Цепочки | `SurfaceChains` (texture/lightmap/dynamic/sky, `ChainRef=(model,surf)`), `plan_texture_chains`, `plan_water_chains`, `FullbrightStore`, `DetailStore` |
| Рисование (через трейт) | `draw_gl_poly` (+conveyor offsets), `draw_gl_poly_chain`, `render_fullbrights`, `render_details`, `classify_brush_poly`, `render_brush_poly`, `draw_texture_chains`, `draw_water_surfaces` |
| Fog/ortho | `surface_fog_color`, `gl_setup/reset_fog_color`, `OrthoBounds::set`, `cull_node_top_view` |
| Blend | `plan_blend_lightmaps` (alloc/flush по `newsurf`), `blend_lightmaps` (replay аллокатора + сборка байтов + upload) |
| Мир | `recursive_world_node`, `draw_world_top_view`, `draw_world_walk`, `draw_static_model`, `draw_static_brushes`, `apply_mark_leaves`, `combine_vis`, `vis_bit`, `collect/draw_triangle_outlines` |
| VBO | `generate_vbo` (сплиты USHRT_MAX, surfdata, fan len), `add_surf_to_vbo` (fan-индексы, dlightchain, decal lm), `fan_triangle_indices`, `draw_vbo` (draw_elements + сбросы), `clear_vbo`, `DecalData/add_decal_vbo/decal_vbo_decision` |
| MT-состояние | `MultiTexState::{disable,enable}_bump_state`, `set_decal_mode_state`, `setup_vbo_texture_state` (перестановки TMU как в C) |
| Прочее | `r_has_lightmap`, `surface_compare/sort_surfaces_far_to_near`, `conveyor_offsets` |

Свободных `pub fn` — 81 (+ методы impl). Тестов в файле — 24 (`#[test]`),
покрывают аллокатор, полигоны/subdivide, анимацию, свет/динамику/делюкс,
цепочки и планы, create/upload, рекурсию мира, PVS, VBO, fog, conveyor,
классификацию brush-poly, blend-flush, декали, TMU, интеграцию build_lightmaps.

## Стабы: GL и внешние подсистемы

| Трейт | Статус |
|---|---|
| `GlBackend` (23 метода: fog/bind/select/tex_sub_image/load_internal/set_type/free/begin/end/tex_coord/vertex/enable/disable/blend_func/tex_env/depth_mask/depth_func/color4f/color4ub/polygon_mode/bind_buffer/delete_buffer/draw_elements) | `TodoGl` = `todo!()` на каждый метод; `RecordingGl` пишет вызовы (для тестов) |
| `SurfaceHooks` (11 методов: `cull_surface`, `emit_water_polys`, `emit_sky_layers`, `draw_surface_decals`, `store_efrags`, `mark_lights`, `begin/end_draw_mirror`, `decal_setup_verts`, `draw_sky_chain`, `add_sky_box_surface`) | дефолты no-op/false; `NullHooks` считает вызовы |

## NEEDS (честно)

1. **Реальный GL-бэкенд**: маппинг `pgl*`; pointer-setup VBO
   (vertex/texcoord offsets), генерация/загрузка буферов в `R_GenerateVBO`,
   GL-проходы `R_DrawLightmappedVBO` (dlight-индексы/tc, декали в dlight),
   `R_AdditionalPasses`, bump/detail TMU-вызовы в `R_Enable/DisableDetail/Bump`,
   `R_SetLightmap`, `R_SetDecalMode`, `R_SetupVBOTexture`.
2. **`R_DrawVBO` упрощён**: нет перебинда массивов при `next`-сплитах,
   decal-прохода нет (головы чистятся), dlight-проход не рисуется
   (цепочка очищается). Индексы/данные настоящие.
3. **Хуки**: `R_CullSurface` (gl_cull), `EmitWaterPolys/EmitSkyLayers`,
   skybox (gl_warp), `DrawSurfaceDecals/R_DecalSetupVerts` (gl_decals),
   mirror (gl_mirror), `R_MarkLights` (gl_rlight), `R_StoreEfrags`
   (gl_refrag), `Mod_LeafPVS`, `R_AnimateLight`, `Mod_BuildSurfacePolygons`
   (в `gl_create_surface_lightmap` пропущен), `R_LoadIdentity`,
   `GL_SetRenderMode`, rotate/translate entity + `Matrix4x4_VectorITransform`
   (локальные ориджины dlight считает вызывающий — `DynLightCall`),
   FS-сравнение/загрузка `.dlit` (есть только парсер).
4. **`R_DrawBrushModel` целиком не собран**: есть куски (cull-параметр,
   сортировка, classify/render, blend), но entity-сетап (матрицы, rendermode
   GL, mark-lights цикл, `R_CullBox`) — на вызывающем. В `R_DrawWorld` нет
   `R_ClearSkyBox/R_DrawFog/R_DrawSkyBox` (хуков нет).
5. **DEDUP-слияние**: заменить локальные BSP-типы центральными из com_model;
   `GlPoly.next/chain` слиты в `Vec<GlPoly>` (subdivide-порядок — завершения
   рекурсии, в C prepend); fullbright в C шарит `next` мутацией — здесь клон;
   кросс-модельные цепочки — `ChainRef`, но планы текстур проверяют turb
   только для model==0.
6. **Отклонения/гарды**: нулевой размер текстуры → `Err` вместо div0;
   `styles[4]` OOB в `R_CheckLightMap` прикрыт; colinear при `len<=2`
   не удаляется; `generate_vbo` — один проход вместо двух (порядок тот же);
   поверхность без полигонов пропускается вместо разыменования NULL;
   conveyor-ветка ширины текстуры в `gl_build_polygon_from_surface` опущена.
7. **RebuildInPlace в `add_surf_to_vbo`**: в C `R_CheckLightMap` грузит карту
   на месте; здесь ветка считается не-динамической (индексы строятся),
   загрузку делает вызывающий/`render_brush_poly`.

## FIX PASS (центральный 21/3 → 24/0)

Все три сверены с C; реализация совпадала с оригиналом, правил тесты:

1. `allocator_last_valid_spot_quirk` — `LM_AllocBlock` (gl_rsurf.c:594):
   второе окно 16×16 при занятых колонках 0..16 уходит в x=16 (целиком
   нулевое окно, `best2=0` → `best=0`), а не стэкается в (0,16); дальше
   `allocated>=best` (0) ломает все окна. Исправлены ожидание и
   `block_height` (16, не 32).
2. `texture_animation_walks` — `R_TextureAnim` (gl_rsurf.c:438): после
   `alternate_anims`-подстановки C читает `anim_total` уже у *новой*
   текстуры и при 0 возвращает её сразу. Лоадер `Mod_LoadTextures`
   (model.c:1053,1068) ставит `anim_total` каждому кадру; в фикстуре у
   t3 он отсутствовал. Добавлен `t3.anim_total = 2` — alt-голова проходит
   диапазон 1..2 мимо при relative=0 и уходит по `anim_next` на t2.
3. `recursive_world_walk_order` — `R_RecursiveWorldNode` (gl_rsurf.c:3348):
   front-first рекурсия пушит surf3 (дочерний узел), затем surf1 (корень);
   C prepend-ит в `texturechain`, поэтому обход от головы — [1, 3], не
   хронологический [3, 1]. Rust (`push_texture` = insert(0)) точен.

Итог: `cargo test` в `batches/W3-B020` — 24 passed, 0 failed.

## REALIZATION PASS W3-B020 (GL-бэкенд)

Перед правкой проверены мтаймы (12.12, стабильны при повторной проверке —
конкурентного писателя нет). Факт на диске отличался от постановки
«2 todo!()»: исполняемых `todo!()` было **23** — все в `TodoGl`
(`grep 'todo!'` давал 25 с двумя текстовыми упоминаниями в комментариях).
После: **0**.

Сделано (только `batches/W3-B020/src/lib.rs`, API trait'а и тестов не ломает):

- `GlBackend`: нейтральные тела по умолчанию (void → no-op,
  `load_texture_internal` → `0`); паник нет нигде в файле.
- `NoopGl` — пустой нейтр. бэкенд на дефолтах trait'а; `TodoGl` — алиас
  на него (`pub type TodoGl = NoopGl`, старое имя сохранено).
- `RealGl` — конкретный OpenGL через FFI (`extern "C" #[link(name="GL")]`,
  стиль `batches/W3-B003`): `glFogfv(GL_FOG_COLOR)` (alpha добивается до 1),
  `glActiveTexture(GL_TEXTURE0+tmu)`, `glBindTexture` (при `texnum<=0` —
  `default_texture`, аналог `tr.defaultTexture`), `glTexSubImage2D`/
  `glTexImage2D` в `GL_RGBA/GL_UNSIGNED_BYTE` (как `LM_UploadBlock` в C),
  `glGenTextures`/`glDeleteTextures` с локальной книгой типов/имён
  (`set_texture_type`/`texture_type`), `glBegin(GL_POLYGON)/glEnd`,
  `glTexCoord2f/glVertex3fv`, enable/disable/blend/tex-env/depth/color/
  polygon-mode по строковым именам (маппинги `gl_cap_enum`/`gl_blend_enum`/
  `gl_tex_env_enum`/`gl_depth_func_enum`/`gl_polygon_mode_enum`;
  неизвестное имя — no-op), `glBindBuffer(GL_ARRAY_BUFFER)`,
  `glDeleteBuffers`, `glDrawElements(GL_TRIANGLES, GL_UNSIGNED_SHORT)`,
  `glGetError`. Контекст не создаётся (интегратор); мипмапы/`GL_LoadTextureInternal`
  целиком не воспроизводятся (LINEAR + CLAMP_TO_EDGE) — это честное подмножество.
- Тесты: +3 (`noop_gl_is_neutral_and_never_panics`,
  `gl_name_enums_match_c_values`, `real_gl_bookkeeping_without_context`;
  GL-функции в тестах не вызываются — нет контекста).

Итог: `CARGO_TARGET_DIR=/tmp/opencode/real-w3b020 cargo test` — **27 passed / 0 failed**
(было 24/0); `grep -c 'todo!'` = 0. Артефакты сборки в батче отсутствуют
(target жил вне, удалён после прогона).
