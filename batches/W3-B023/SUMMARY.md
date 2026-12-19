# W3-B023 — gl_studio.c → Rust (PASS 1)

Источник: `xash3d/engine/client/gl_studio.c` (4149 строк, ~55 функций).
Крейт: `w3_b023`, edition 2021, **ZERO deps**, один `src/lib.rs`.
Локально: `cargo test` — **31 passed, 0 failed** (25 PASS 1 + 6 REALIZATION; центральный прогон — оркестратор). Было 15 вызовов todo-макроса (14 в трейтах GlBackend + 1 в `CullBackend for ()`; grep по `todo!` давал 19 с упоминаниями в комментариях) — стало **0**.

## Что реально работает (CPU, покрыто тестами)

| Область | Функции C | Rust |
|---|---|---|
| Мат. база | AngleQuaternion, QuaternionSlerp, Matrix3x4_* (Concat/FromOriginQuat/CreateFromEntity/Vector*), AngleVectors, InterpolateAngles, RadiusFromBounds, HalfToFloat | `angle_quaternion`, `quaternion_slerp`, `concat_transforms`, `matrix_from_origin_quat`, `matrix_create_from_entity`, `mat_vec_*`, `angle_vectors`, `interpolate_angles`, `radius_from_bounds`, `half_to_float` |
| Кости | CalcBoneAdj, CalcBonePosition, CalcBoneQuaterion, SlerpBones, CalcRotations, EstimateFrame, EstimateInterpolant, PlayerBlend | `calc_bone_adj`, `calc_bone_position`, `calc_bone_quaternion`, `slerp_bones`, `calc_rotations`, `studio_estimate_frame`, `studio_estimate_interpolant`, `studio_player_blend` — span-арифметика mstudioanimvalue досуловна (включая баг RLOOP `pcontroller[j]` из C) |
| SetupBones | StudioSetupBones (blend 2/4, prev-seq crossfade 0.2с, gait-ноги), StudioMergeBones, StudioSaveBones, StudioFxTransform, StudioSetUpTransform | `setup_bones` (целиком: бленды+prevseq+gait LEGS_BONES+матрицы иерархии), `merge_bones`, `save_bones`/`BoneCache`, `fx_transform` (Explode реален, Distort/Hologram — через `RandomSource`), `studio_setup_transform` |
| Вершины | DrawPoints CPU-часть: трансформ вершин/нормалей, свет по нормалям, chrome | `transform_vertices` (affine skinning матрицами костей), `prepare_draw_points`, `studio_setup_chrome`, `studio_lighting`, `setup_lighting`, `studio_dynamic_light_impl` (dyn+entity, баг EntityLight `vec=org-origin` сохранён) |
| Меши | StudioDrawMesh: декод tricmds (strip/fan), MeshCompare, sort, render-планы | `build_mesh_from_tricmds` → `BuiltMesh{verts,coords,colors,elems}` (+UV_COORDS half-float, chrome-сдвиг), `mesh_compare`/`sort_meshes`, `mesh_render_plan` |
| Прочее CPU | ComputeBBox, ExtractBbox, BodyVariations, TexName, SetupModel, CalcAttachments, ClientEvents-фильтр, EstimateGait/ProcessGait, DeformShadow, DrawHulls/Bones/Attachments геометрия, LoadHeader-валидация, merge T.mdl арифметика, static-hack | `compute_bbox`, `extract_bbox`, `body_variations`, `studio_tex_name`, `setup_model`, `calc_attachments`, `due_client_events`/`client_events_start`, `estimate_gait`/`process_gait`, `deform_shadow`, `hull_corners`/`prepare_hulls`/`bone_segments`/`attachment_axes`, `validate_studio_header_bytes`, `merged_texture_offsets`, `mark_static_if_needed` |
| Состояние | глобалы файла, R_StudioInit alias-scale, SetHeader/SetChromeOrigin/SetRemapColors/SetCullState | `StudioRenderer` (все статики одним struct'ом), `alias_scales`, `STUDIO_CVARS[8]`, методы `on_set_header`/`set_chrome_origin`/`save_bones`/`draw_points_cpu` (end-to-end: субмодель→`BuiltMesh` по мешам) |

## REALIZATION: GL FFI + frustum-cull (бывшие todo — все заменены телами)

| C | Реализация |
|---|---|
| Все `pgl*`, GL_Bind, SetRenderMode, DepthMask | `RealStudioGl` (алиас `RealGl`, стиль W3-B003): `#[link(name="GL")] extern "C"`, 29 символов libGL. bind с фолбэком `default_texture`, free через `glDeleteTextures`, depthmask, `GL_SetRenderMode` через чистый `render_mode_gl_state(mode)->(blend,alpha_test,blendfunc)` (покрыт тестом). Дефолты трейта — no-op Null-шов; `RecordingGl` сохранён для тестов и переопределяет всё |
| R_StudioSetupRenderer / RestoreRenderer | `RealStudioGl::{setup,restore}_renderer`: clamp rendermode, SMOOTH+FRONT-cull при backface, `glAlphaFunc(GL_GREATER,0)`, depthmask по условию C (`draw_trans && mode!=TransAdd`), REPLACE+FLAT в restore, flip front-face через поле состояния `front_face_cw` |
| Отрисовка BuiltMesh (modern + legacy) | `draw_triangles`: client arrays (vertex/texcoord/color pointers по длинам массивов) + `glDrawElements(GL_TRIANGLES, UNSIGNED_SHORT)`; `draw_triangles_legacy`: immediate `glBegin/glTexCoord2f/glColor4ub/glVertex3fv/glEnd` по уже триангулированным elems. `draw_lines`/`draw_points` — Begin(LINES/POINTS) |
| GL_StudioDrawShadow, DrawPlanarShadow, RenderShadow | `draw_planar_shadow`: vertex-array + DrawElements, stencil по полю `planar_stencil` (=glState.stencilEnabled); `draw_shadow_quad`: ядро R_StudioRenderShadow (blend/modulate/black, QUADS с угловыми texcoord, сброс) без TriSpriteTexture — привязку спрайта делает интегратор. Деформация вершин — `deform_shadow` (как было) |
| R_StudioLoadTexture (materials/*.tga...) | `load_texture`: TGA-декодер `decode_tga_rgba` (тип 2/3, 24/32/8bpp, bottom-up флип, RLE/cmap → None) + `glGenTextures/glTexParameteri/glTexImage2D(RGBA)`, провал → `default_texture`. Встроенный .mdl-путь (`Image_SetMDLPointer`, палитровые пиксели с w/h из StudioTexture, DM_Base/remap) в трейтовом шве без w/h недоступен — подключает интегратор |
| R_StudioGetAnim ветка seqgroup≠0 (FS_LoadFile) | дефолт трейта и `RealStudioGl`: настоящее `std::fs::read(path)` (тест на реальном файле); VFS движка переопределяет снаружи |
| R_CullModel (frustum) | `FrustumCull{planes,clip_flags,nocull}`: `cull_sphere` = R_CullSphere дословно (граница `<=`), `cull_box` = R_CullBox (дальний угол по знакам нормали, эквивалент switch signbits 0..7), `nocull` = r_nocull; `cull_model` повторяет C-путь (только сфера, mins/maxs не используются). Для `()` — безопасный дефолт `false` (не отсекать) |
| Контекст / линковка | Контекст создаёт интегратор (glX/EGL/SDL), тесты GL-вызовы не дёргают. Проверено: все 29 undefined gl-символов rlib резолвятся в libGL (`nm -D`), отдельный линкчек-бинарь с RealStudioGl получает NEEDED libGL.so.1 |

## NEEDS (интеграция)

1. **DEDUP-типы**: `StudioHeader/StudioBone/StudioSeqDesc/StudioSubModel/StudioMesh/StudioTexture/EntityLite/PlayerInfoLite/AlightLite/DynLightLite` — минимальные дубли studio.h/cl_entity.h для автономности. Слить с центральным парсером .mdl: сырые offsets (boneindex/seqindex/animindex…), seqgroups, transitions, pivots сейчас потеряны; `blends: Vec<BlendData>` предполагает предзагруженный seqgroup 0.
2. **Верхнеуровневый флоу не собран**: `R_StudioDrawModel/DrawPlayer/DrawStudioModelInternal/R_DrawViewModel/R_RunViewmodelEvents` (flags STUDIO_RENDER/EVENTS, himodels body=255/helmet body=1, weapon merge, viewmodel depth-range hack, follow-entities рекурсия, `CL_AllocRemapInfo`, `R_ComputeFxBlend`) — куски есть (`setup_bones`+`merge_bones`+gait+lighting), сборку делать в движке. Таблица `gStudioAPI` сохранена списком `STUDIO_API_FUNCS[46]` для сверки; `pfn*` колбэки (GetCurrentEntity/ViewEntity/PlayerInfo/GetViewInfo/GetEngineTimes/GetModelCounters/chrome-sprite) — реализовывать на стороне движка поверх `StudioRenderer`.
3. **Движковые зависимости, вынесенные параметрами**: `R_LightForPoint` (ambient приходит `Option<[u8;3]>`), `CL_PointContents`→`bone0_in_solid: bool`, `R_LightDir`/`CL_TraceLine` (shadow impact/dir не портированы — `g_shadowTrace/g_mvShadowVec` только хранение), `mouthopen` — параметр (в `EntityLite` нет поля mouth), `R_StudioOpaque` — в `draw_points_cpu` жёстко `opaque=true` (влияет только на ветку TRANSPARENT→TransAlpha).
4. **SAFETY-отличия от C** (осознанные): span при `total==0` — break вместо бесконечного цикла; `parent>=i` — root-fallback вместо чтения неинициализированной матрицы; `setup_model` клампит `bodypart==numbodyparts` (в C `>` вместо `>=` — чтение мусора); `BuiltMesh` при >MAXARRAYVERTS ставит `truncated` вместо ASSERT; в `process_gait` estimate-gait инлайнен без renderframe-guard'а `estimate_gait` (вызывающий код в DrawPlayer выставляет renderframe отдельно — проверить при сборке флоу).
5. **CreateFromEntity**: 4 ветки C (roll/pitch/yaw/identity) свёрнуты в одну полную формулу — математически эквивалентна, но побитово может отличаться в последних ulp от yaw/pitch-спецветок.
6. `RemapColors`/remap-текстуры (`STUDIO_NF_COLORMAP`, CL_GetRemapInfoForEntity) — только хранение top/bottom + `do_remap`; сама перекраска — движок/шейдер.

## Итог

- Реально: весь костный/блендинг пайплайн с трансформом вершин, кеш костей, CPU-декод мешей, освещение (ambient+lambert+дин./entity), bbox/gait/chrome/attachments/events/shadow-deform — ~70% файла по объёму логики.
- GL/движок: `pgl*` через `RealStudioGl`, загрузки текстур (TGA-путь) и seqgroup FS, shadow-pass, frustum-cull реализованы; остался top-level draw-флоу (сборка в движке, п.2 NEEDS) и .mdl-палитровая загрузка текстур на стороне интегратора.

## ENTITY RENDER (2026-12-19, аудит для W2-B018→W3-B023)

Проверка входa: `draw_studio_entity(renderer, header, e: &mut EntityLite, gl: &mut dyn GlBackend, time, fullbright, rng)` уже принимает
EntityLite-подобный ввод (`origin/angles/sequence/frame/animtime/
framerate/blending/controller/skin/body/renderamt/rendermode/renderfx/
effects/colormap/movetype/rendercolor/number/weaponmodel/gaitsequence` +
latched prev*). Адаптер из W2-B018 (`ClEntity::to_entity_lite()` →
`EntityLiteLite` с теми же полями + modelindex) живёт в W2-B018; настоящий
`EntityLite` собирается конструктором полей вызывающим (1:1, тест в
W2-B018/tests/entity_render.rs). `modelindex` у EntityLite нет — резолв
модели по нему делает интегратор W2-B019 и передаёт готовый header.

Тесты: synthetic .mdl/entity путь уже был (synth_mdl_parses_and_draws_
offset_by_origin, real_cs_player_mdl_...) — зелёные до и после
(33 passed, 0 failed). Новых правок в W3-B023 не потребовалось.

Интегратору (W2-B019): каждый кадр — parse once при загрузке модели,
затем на сущность `W2-B018::ClEntity::to_entity_lite()` →
`w3_b023::draw_studio_entity(&mut renderer, &header, &mut el, gl_backend, time, false, &mut rng)`.

## WEAPONS/HUD (2026-12-19, аудит viewent-веток; правок в W3-B023 не было)

Аудит `is_viewent`-веток против C `gl_studio.c` — все на месте и реальны:
`cull_studio_model` (lefthand-hide, gl_studio.c:483), `studio_setup_transform`
(инверсия столбца 1 при lefthand, :577), `StudioRenderer::set_remap_colors`
(viewent→player colors, :2801-2807). `draw_studio_entity` не гейтит по
`is_viewent` — в C гейты `R_DrawViewModel` (thirdperson/health/viewentity/
model) решает вызывающий; клиентский setup (`V_SetupRefDef` + `CL_WeaponAnim`
+ гейты + `HudState` + загрузка `v_*.mdl`) добавлен в W2-B018
(`setup_viewent_frame`/`viewent_to_entity_lite`/`load_viewmodel_*`), см.
`batches/W2-B018/SUMMARY.md` §WEAPONS/HUD. Остаётся несобранным только
top-level `R_DrawViewModel`/`R_RunViewmodelEvents` (depth-range hack,
STUDIO_EVENTS-путь) — по-прежнему сборка интегратора (NEEDS п.2 выше);
`draw_studio_entity` для viewmodel-кадра уже достаточен при открытых гейтах.

Тесты: `CARGO_TARGET_DIR=/tmp/opencode/rt-w3b023hud cargo test` — 33 passed,
0 failed (без изменений; baseline и после одинаковы).
