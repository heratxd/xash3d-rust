# W3-B012 — `xash3d/engine/client/gl_mirror.c` (657 строк) → Rust (`w3_b012`, edition 2021, zero deps)

Порт строго внутри `batches/W3-B012/`: `Cargo.toml`, `src/lib.rs`, этот файл. FIX PASS (W3-B012): `cargo test` GREEN — 14 passed, 0 failed. Исправлено: E0308 `signbits_for_plane(plane.normal)` → `&plane.normal` (`src/lib.rs:795`); тест `misc_mathlib_helpers` — допуск `anglemod(370)` расширен до 0.01 (C-квантование `360/65536`, реальное значение 9.9976).

## REALIZATION (W3-B012 continuation)

`cargo test` GREEN — **19 passed, 0 failed** (`CARGO_TARGET_DIR=/tmp/opencode/real-w3b012`). Исполняемых `todo!()`/`unimplemented!()`: **0** (было 20 — дефолты trait `MirrorRenderer`). API и прежние 14 тестов сохранены; добавлено 5 тестов.

1. **Нейтральные дефолты trait** (стиль W3-B003 `GlBackend`): void-методы — no-op, `support_npot`/`cull_*` — `false` (безопасная ветка POW/без каттинга), `load_texture_internal`/`point_in_leaf` — `0`, `camera_offset` — `[0;3]`, `log_error` — вывод в stderr. Плюс пустой [`NullMirrorRenderer`] поверх дефолтов.
2. **`box_on_plane_side` — реальная математика здесь**: чистый `BoxOnPlaneSide` из `world.c` дословно (switch по `signbits` 0..7, sides 1/2/3); дефолт trait делегирует в него, а не в нейтраль.
3. **`RealMirrorGl` — конкретное GL FFI-подмножество** (стиль RealGl из W3-B003, `#[link(name="GL")]`, без крейтов): `glEnable/glTexGeni` (GL_TexGen OBJECT_LINEAR + кэш включённых S/T/R/Q), `glTexGenfv` (GL_OBJECT_PLANE), `glMatrixMode(GL_TEXTURE)+glLoadMatrixf` (транспонирование `matrix4x4_to_array_float_gl`, новый чистый хелпер), identity-texmatrix в спуске `clean_up_texture_units`, `glMatrixMode(GL_MODELVIEW)`, `glActiveTexture+glBindTexture`, `glCopyTexImage2D(GL_TEXTURE_2D,0,GL_RGB,…)` как в C, `glGenTextures/glTexImage2D` для пустой `*screen<i>`, NPOT — `glGetString(GL_EXTENSIONS)` поиск `GL_ARB_texture_non_power_of_two`. Реестр имя→id и тип текстуры (`HashMap`) — минимальный; точку интеграции с таблицей `GL_LoadTextureInternal`/`GL_SetTextureType` помечено в doc. Контекст не создаётся (текущий, от интегратора). Линковка проверена отдельным бинарём `/tmp/opencode/link_w3b012`: `ldd` → `libGL.so.1`, `nm -D` → `U glBindTexture/glCopyTexImage2D/glTexGenfv/glTexGeni/glTexImage2D/glGenTextures/glGetString/…`.
4. **`RecordingMirrorRenderer` + `MirrorGlCommand`**: запись всей GL-последовательности (`begin_draw_mirror`/`allocate_mirror_texture`/`end_draw_mirror`) для тестов без GPU; `load_texture_internal` дедуплицирует по имени.
5. **Швы сцены без паник**: `render_scene`, `cull_surface`/`cull_box`, `point_in_leaf`, `find_view_leaf`/`setup_frustum`/`mark_leaves`, `camera_offset` остаются нейтральными дефолтами — их реализует интегратор (gl_ref/BSP/клиент), здесь они только вызываются в правильной последовательности. Математика плоскостей и рекурсия сцены (`plane_for_mirror`, `recursive_mirror_node`, `find_bmodel_mirrors`, `find_mirrors`) были реальными и не менялись.
6. **Новые тесты**: `box_on_plane_side` front/back/straddle + ветка signbits=1, транспонирование в GL-порядок, нейтральные дефолты `NullMirrorRenderer`, recording-последовательность begin/end+allocate (4×TexGen/TexGenfv, dedup имени), маппинг RealMirrorGl-констант + конструктор без GL-вызовов.

## Реализовано (REAL, тестируемая математика/логика)

9 функций оригинала портированы один-в-один по алгоритму:

| C | Rust | Что реально |
|---|---|---|
| `R_PlaneForMirror` | `plane_for_mirror` | копия плоскости, `SURF_PLANEBACK`-инверсия (normal/dist), трансформ `Matrix4x4_TransformPositivePlane` матрицей entity (`CreateFromEntity` с углами или `vec3_origin`), иначе identity |
| `R_BeginDrawMirror` | `begin_draw_mirror` + `mirror_texture_matrix` | tex-матрица `T(0.5)·(S(0.5)·mirrormatrix)` через полноценные `Concat/ConcatScale/ConcatTranslate`; GL — через trait |
| `R_EndDrawMirror` | `end_draw_mirror` | порядок вызовов: cleanup units → MODELVIEW (через trait) |
| `R_AllocateMirrorTexture` | `allocate_mirror_texture` + `screen_texture_name` | лимит `MAX_MIRRORS=32` → лог + 0; слот `mirrorTextures[i]`, создание `*screen<i>` только при пустом слоте, `Screencopy`-тип, bind+copy viewport |
| `R_DrawMirrors` | `draw_mirrors` | dedup пассов по **сырой** плоскости (`dist`+`normal` поверхности, не трансформированной — как в C); отражение origin/forward/right/up (`-2·dot`), `VectorsAngles` + инверсия roll, `anglemod`; clipPlane/hash `frustum[5]` (`signbits`, `PLANE_NONAXIAL`, clipbit `1<<5`); pvsorigin world-ветка vs entity-matrix ветка; viewport NPOT/POW; `framecount` инкремент/восстановление; personal matrix (identity-entity → `worldviewProjection`, иначе ветка с перезаписью modelview — см. NEEDS); восстановление RI после пасса; чистка цепей и счётчиков |
| `R_RecursiveMirrorNode` | `recursive_mirror_node` | solid/visframe-гейты, clip по 6 плоскостям фрустума (`BoxOnPlaneSide`: 2=стоп, 1=снять бит), штамп `visframe` marks листа, front→surfaces(`SURF_REFLECT`, cull)→back |
| `R_FindBmodelMirrors` | `find_bmodel_mirrors` | static: identity objectMatrix + модельный cull-бокс, clipFlags пробрасываются; dynamic: rotated → `origin±radius`, иначе `origin+mins/maxs`; objectMatrix (углы/origin), `ent.visframe`, modelorg (ITransform или subtract), surface-cull с `clipFlags=0`; prepend в слот `num_mirror_entities`, промоушн dynamic при непустой цепи |
| `R_CheckEntitiesOnList` | `check_entities_on_list` | static → промоушн слота 0 в world → solid → trans; только `mod_brush` |
| `R_FindMirrors` | `find_mirrors` | все 5 guard-условий; thirdperson через `camera_offset` (pitch/yaw из cam, roll=0, `vieworg -= cam.roll·vpn`); базис `AngleVectors`; cull-оригины при `!lockcull`; hooks findviewleaf/frustum/markleaves; рекурсия мира + check-списки |

Чистые хелперы (dedup с mathlib/matrixlib/gl_rmath, формулы перенесены дословно):
vec3 ops, `vec_normalize`, `plane_diff`, `signbits_for_plane`, `nearest_pow`, `bound_i32`, `anglemod`,
`angle_vectors`, `vectors_angles`, `matrix_concat`, `matrix_concat_transforms`,
`matrix_create_translate/scale`, `matrix_concat_scale/translate`, `matrix_vector_transform/itransform`,
`matrix_transform_positive_plane`, `matrix_create_from_entity` (все 4 ветки roll/pitch/yaw/none).

Локальные минимальные типы (все помечены `dedup` в doc-комментариях):
`Vec3`, `Matrix4x4`, `Plane` (`mplane_t`), `Surface` (`msurface_t`+`mextrasurf_t` слиты),
`Entity` (срез `cl_entity_t`), `BModel` (срез `model_t`), `MirrorNode` (`mnode/mleaf`),
`WorldModel`, `RefParams`, `RefInstance` (срез `RI`), `MirrorEntity`, `MirrorContext` (срезы `tr`/`r_stats`/viewleaf).

## Stub / todo (GL и сцена — trait `MirrorRenderer`, все 20 методов по умолчанию `todo!()`)

`tex_gen` (GL_TexGen S/T/R/Q), `tex_genfv` (pglTexGenfv OBJECT_PLANE), `load_tex_matrix` (GL_LoadTexMatrix),
`clean_up_texture_units`, `set_matrix_mode_modelview`, `bind_texture` (GL_Bind),
`copy_tex_image2d` (pglCopyTexImage2D), `load_texture_internal` (GL_LoadTextureInternal, dropped rgbdata-поля),
`set_texture_type` (GL_SetTextureType TEX_SCREENCOPY), `render_scene` (R_RenderScene),
`support_npot` (GL_ARB_TEXTURE_NPOT_EXT), `cull_surface` (R_CullSurface), `cull_box` (R_CullBox),
`box_on_plane_side` (BoxOnPlaneSide), `point_in_leaf` (Mod_PointInLeaf), `find_view_leaf`, `setup_frustum`,
`mark_leaves`, `camera_offset` (CL_CameraOffset), `log_error` (MsgDev D_ERROR).

ENUMы trait: `TexGenCoord::{S,T,R,Q}`, `TexGenMode::ObjectLinear`, `TextureKind::ScreenCopy`.

## Тесты (в `src/lib.rs`, `#[cfg(test)]`, 14 шт., FIX PASS: все проходят)

plane identity / PLANEBACK / translated entity (dist 5→15) / yaw90-поворот нормали,
`compute_mirror_view` (origin+forward), tex-матрица identity (diag .5, сдвиг .5),
viewport NPOT/POW/нижние границы, хелперы (NearestPOW/signbits/anglemod/VectorsAngles/AngleVectors),
allocate лимит+создание, `draw_mirrors` dedup (2 поверхности одна плоскость → 1 рендер, framecount восстановлен),
recursive node (лист-штамп + collect reflect), find_bmodel static→world-промоушн, dynamic→visframe+промоушн,
begin/end GL-вызовы на моке.

## NEEDS (integrator)

1. **Dedup типов**: `Vec3/Matrix4x4/Plane/Entity/BModel/RefInstance` слить с владельцами `mathlib.h`/`matrixlib.c`/`gl_rmath.c`/`com_model.h`/`gl_local.h`; `Surface` — расщепить обратно на `msurface_t`+`mextrasurf_t` если нужен алиасинг `SURF_INFO` (сейчас цепи держат **клоны** поверхностей, в C — указатели на те же extrasurf; мутации `mirrormatrix/texturenum` при интеграции должны писаться в модельные поверхности).
2. **Реализовать `MirrorRenderer`** — после REALIZATION (см. выше) GL-подмножество уже даёт `RealMirrorGl`, `BoxOnPlaneSide` реальный; интегратору остаются швы сцены: `R_RenderScene`, cull по BSP/`R_CullSurface`/`R_CullBox`, `Mod_PointInLeaf` → id листа, frustum/markleaves, реестр текстур `GL_LoadTextureInternal`/`GL_SetTextureType`, GL-контекст. ⚠ `render_scene(&RefInstance)` принимает `&` — в C рендер пишет матрицы (`projection/modelview/worldview/worldviewProjection`) обратно в глобальный `RI`, а `draw_mirrors` читает их из ctx; интегратору нужно либо пробрасывать матрицы назад в ctx, либо расширить сигнатуру.
3. **Сохранённые квирки C** (не «чинить» без отдельного решения): else-ветка personal matrix перезаписывает `RI.modelviewMatrix` через `ConcatTransforms(worldview, mirrormatrix)` и тут же использует новое значение в `Concat(projection, modelview)`; dedup-`continue` не восстанавливает RI; `Matrix4x4_ConcatTransforms` в C не пишет строку 3 — в Rust identity (влияет только на строку 3 матрицы).
4. Глобалки вне файла: `r_oldviewleaf/r_viewleaf/r_viewleaf2` сведены в поля ctx (`view_leaf/view_leaf2`, `None` после draw); `tr.modelorg`, `r_stats.c_mirror_passes` — поля ctx; `clgame.entities` — флаг `is_world` слота + `world_entity` параметром; списки entity (static/solid/trans) и `worldmodel` передаются явно вместо глобалок `tr`/`cl`.
5. Константы сверить при dedup: `SURF_REFLECT=1<<31` (u32), `SURF_PLANEBACK=1<<1`, `RP_*` биты 0/2/3, `MAX_MIRRORS=32`, `CONTENTS_SOLID=-2`, `PLANE_NONAXIAL=3`.

## Итог

657 строк C → 9 портированных функций + 13 vec/math + 10 matrix хелперов REAL; после REALIZATION: 0 `todo!()`, GL-подмножество через `RealMirrorGl` FFI, сцена — нейтральные дефолты trait с швом интегратора; 19 unit-тестов, `cargo test` GREEN (19 passed, 0 failed).
