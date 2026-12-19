# W3-B025 — gl_warp.c → Rust (PASS 1, только файлы)

Пакет `w3_b025`, edition 2021, ноль зависимостей. Источник: `xash3d/engine/client/gl_warp.c` (740 строк) + `xash3d/engine/warpsin.h`.

## Сделано (реальная математика, возвращает данные вершин)

| C | Rust |
|---|---|
| `r_turbsin[256]` (warpsin.h) | `R_TURBSIN` в `src/turbsin_data.rs` — перенесена скриптом из оригинала, 256 значений; `turbsin_index/turbsin` (`(int)x & 255`) |
| `EmitWaterPolys` (ядро) | `water_vertex` / `water_polys_data`: nv-дисплейсмент (160/171, ×0.8, ×waveHeight/32) и UV-warp (×0.125, TURBSCALE, /SUBDIVIDE_SIZE) 1-в-1; `emit_water_polys<G: WarpGl>` — та же эмиссия через трейт |
| `EmitSkyPolys` + `speedscale` | `sky_warp_vertex` / `sky_polys_data` (dir.z×3, масштаб 378/len только к x,y, UV/128), `sky_speed_scale` (`&= ~127`) |
| `R_DrawSkyChain`, `EmitSkyLayers` | `draw_sky_chain` / `emit_sky_layers` через `WarpGl` (слои solid×8 → alpha×16) |
| `DrawSkyPolygon` | `draw_sky_polygon`: доминирующая ось по сумме, проекция в s/t, расширение `SkyBounds` |
| `ClipSkyPolygon` | `clip_sky_polygon` (+`collect_clipped_sky_polygons`): 6 плоскостей `skyclip`, SIDE_ON в обе половины, интерполяция на пересечении; panic при `>MAX_CLIP_VERTS` (аналог `Host_Error`) |
| `MakeSkyVec` | `make_sky_vec`: `farclip>>1`, `st_to_vec`, кламп UV [1/512, 511/512], `t=1-t` |
| `R_ClearSkyBox`, `R_AddSkyBoxSurface` | `SkyBounds::clear` (±9999999), `add_sky_box_surface` (fastsky-early-return, skyangle force_full, вычитание cullorigin + клип) |
| `R_DrawSkyBox` геометрия | `sky_box_quads`: видимые грани, порядок углов оригинала, `R_SKY_TEX_ORDER`; `draw_sky_box<G>` — эмиссия через трейт |
| `CheckSkybox` | `check_skybox`: dds/tga/bmp × паттерны с/без `_`; faithful quirk — счётчик не сбрасывается между паттернами |
| `R_SetupSky` | `setup_sky`: `gfx/env/<name>`, strip ext, срез хвостового `_`, фолбэк на desert без рекурсии, две попытки загрузки; `SetupSkyResult::{Cleared,Loaded,Failed}` |
| `R_UnloadSkybox` | `SkyTextures::unload`: free всех ненулевых, `base_num=5800` |
| `R_InitSky` (попиксельно) | `init_sky_data`: правая половина (`buffer[i*w+j+height]` — faithful) → solid + средний цвет (делитель `h*h`), левая → alpha, индекс 0 → transpix; `init_sky` догружает через бэкенд. Невалидный ввод → `None` (в C был UB за границей буфера) |

Константы/таблицы: `MAX_CLIP_VERTS=64`, `TURBSCALE=256/2π`, `SKYCLIP`, `ST_TO_VEC`, `VEC_TO_ST`, `R_SKY_BOX_SUFFIX`, `R_SKY_TEX_ORDER`.

## Стабы / трейты (dedup при интеграции)

- `WarpGl` (помечен dedup): `pglBegin/End`, `pglTexCoord2f`, `GL_MultiTexCoord2f`, `pglVertex3f/fv`, `GL_Bind`, `GL_SetRenderMode`, `pglDisable/Enable`, `pglTexEnvi(REPLACE)`, `GL_ResetFogColor`, `GL_SetupFogColorForSurfaces`, `GL_LoadMatrix`, `R_LoadIdentity`, `glState.activeTMU`. Реализация — в рендере; в крейне только контракт + рекордер в тестах.
- `SkyBackend` (dedup): `FS_FileExists`, `GL_LoadTexture`, `GL_FreeTexture`, `GL_SetTextureType`, `GL_LoadTextureInternal`. Типы `TextureHandle=u32`, `SkyTextureType::{Cubemap,Brush}`, `GlPoly` (плоский `[f32;7]`, цепочка заменена срезом), `SkyBounds` (`RI.skyMins/skyMaxs[2][6]`), `Vec3`, `IndexedSkyImage`/`RgbaImage` (`rgbdata_t`).
- Матрица skyangle (`Matrix4x4_CreateRotate/ConcatTranslate/ConcatTransforms`, `RI.worldviewMatrix`) НЕ портирована: `DrawSkyBoxOpts.sky_angle_matrix: Option<[f32;16]>` считается вызывающим (dedup mathlib), трейт только грузит её и ставит `modelviewIdentity=false`.

## NEEDS от интегратора

1. Реализовать `WarpGl` и `SkyBackend` на реальном рендере/FS (текстурный пул, `skyboxTextures`, `solid/alpha`).
2. Поставить `DrawSkyBoxOpts.sky_angle_matrix` (поворот по `skydir` × `-vieworg` × worldview) и `farclip/cullorigin/fog_custom` из `RI`/`movevars`.
3. Адаптеры `msurface_t → &[GlPoly]` (цепочка `texturechain` для `R_DrawSkyChain`), часы `cl.time`, `RI.currentWaveHeight`, `r_fastsky`.
4. `R_InitSky`: привязка `mip_t`/WAD-чтения и размера с кастомной палитрой (+768/+2 байта, `HLBSP_VERSION`) — здесь только чистая конверсия уже загруженного indexed-образа.
5. `MsgDev(D_ERROR, ...)` сообщения SetupSky — заменить логом интегратора (исчезли как наблюдаемый эффект; поведение Failed/Cleared сохранено).
6. `FS_StripExtension` — своя реализация по последнему `.` в последнем компоненте пути; сверить с движковой на краевых случаях.

## Проверка

Юнит-тесты в `lib.rs` (turbsin, water при wave=0 и wave≠0, speedscale wrap, sky warp, MakeSkyVec center/clamp, DrawSkyPolygon axis, клиппинг front/straddle, fastsky/skyangle, InitSky split+average на 4×2, quirk CheckSkybox, порядок GL-вызовов water+skybox рекордером). По PASS 1 cargo не запускался — прогон за оркестратором.

## SKYBOX

Аудит против `xash3d/engine/client/gl_warp.c` + интеграционных мест (`w3_b020` `SurfaceHooks`/`GlBackend`, `W2-B019::draw_world_frame_with`):

**Что было.** Геометрия куба/клиппинг/`R_AddSkyBoxSurface`/`R_DrawSkyChain` в PASS 1 уже портированы честно (куб: `sky_box_quads` → `draw_sky_box` через трейт `WarpGl`, углы/UV/порядок граней 1-в-1 с C). Дырки были интеграционные, поэтому в боевом пути небо никогда не рисовалось:
1. `WarpGl` не стыковался с `w3_b020::GlBackend` (у B020 `bind_texture(i32,i32)`, строковые cap'ы, только `begin_polygon`; нет `GL_QUADS`, матриц, depth-Letc) — моста не было.
2. Не было depth-обёртки: C-семантика «куб после мира, на дальней плоскости» (`R_DrawWorld`: `if (skychain) R_DrawSkyBox()` после `R_DrawTextureChains`+blend; `MakeSkyVec` ставит вершины на `farclip>>1`) требовала от вызывающего оставленного `GL_LEQUAL` — в B025 это нигде не было выражено.
3. Не было кадрового коллектора под B020-хуки: `SurfaceHooks::add_sky_box_surface(idx)` не получает ни модели, ни GL, а `W2-B019` передавал `NullHooks` → bounds оставались ±9999999 → 0 граней даже при вызове draw.
4. Не было входа «6 id текстур + vieworg» и задокументированного порядка id; `add_sky_box_surface` принимал только B025-`GlPoly` (у B020 свой `GlPoly`, совпадают лишь по `[f32;7]` вершинам).

**Что реализовано (только W3-B025):**
- `SkyBoxCollector` — жизненный цикл кадра: `begin_frame(vieworg)` (= `R_ClearSkyBox` + новый центр), `on_surface_verts(&[&[[f32;7]]])` / `on_surface(&[GlPoly])` (= `R_AddSkyBoxSurface` по одной sky-поверхности, счётчик `seen_surfaces`), `draw` / `draw_depth_equal` / `draw_020` (0 и ноль GL, если за кадр не скормлена ни одна поверхность — C-гард `if (skychain)`).
- `add_sky_box_surface_verts` — тот же `R_AddSkyBoxSurface` по срезам вершин (форма `w3_b020::Surface.polys[i].verts`); старый `add_sky_box_surface` делегирует в него.
- Depth: в `WarpGl` добавлены дефолтные `depth_func_equal`/`depth_func_lequal`/`depth_mask` (старые имплементации не ломаются); `draw_sky_box_depth_equal` и `SkyBoxCollector::draw_depth_equal` оборачивают эмиссию в `depth_mask(false)`+`GL_EQUAL` … `depth_mask(true)`+`GL_LEQUAL`. Faithful `draw_sky_box` (без depth, как C) сохранён, теперь возвращает число граней.
- Прямые входы: `draw_sky_box_with_tex_ids(gl, bounds, &storage6, farclip, cullorigin, fog_custom)`, `draw_sky_box_full_with_tex_ids(...)` (форс 6 граней/24 вершины без bounds), `sky_box_full_quads(farclip, cullorigin)`.
- Мост на B020: трейт `Sky020Gl` (подмножество `w3_b020::GlBackend` с теми же сигнатурами, все методы дефолтные), `Sky020Adapter` (`Sky020Gl` → `WarpGl`: cap'ы строками, `GL_QUADS`/`GL_POLYGON` → `begin_polygon`, replace → `tex_env_mode("GL_REPLACE")`, depth → `depth_func("GL_EQUAL"/"GL_LEQUAL")`/`depth_mask`; no-op: матрицы/`load_identity`/render-modes — skyangle через адаптер не поддержан), `draw_sky_box_020(gl, bounds, &[i32;6], farclip, cullorigin, fog_custom, depth_equal)`.
- Порядок текстур зафиксирован кодом+тестами: storage = `[rt,bk,lf,ft,up,dn]` (`R_SKY_BOX_SUFFIX`, как `SkyTextures.skybox[]`); грань по оси: 0(+x)→rt, 1(−x)→lf, 2(+y)→bk, 3(−y)→ft, 4(+z)→up, 5(−z)→dn (`SKY_AXIS_SUFFIX`, `sky_tex_for_axis`, `R_SKY_TEX_ORDER=[0,2,1,3,4,5]`). Конверсии: `sky_storage_from_ft_first([ft,bk,rt,lf,up,dn])`, `sky_storage_from_i32([i32;6])`, `tex_handle_from_i32`/`tex_i32_from_handle`.
- Sky-sphere путь по сырым вершинам: `draw_sky_chain_verts` / `emit_sky_polys_verts` (solid×8 → alpha×16, как C `R_DrawSkyChain`).

**Спецификация подключения для W2-B019 (интегратор, вне этого батча):**
1. Текстуры (один раз на карту/skyname): имена `gfx/env/grnplsnt{rt,bk,lf,ft,up,dn}.tga` — проверено, все 6 файлов есть в `cstrike/gfx/env/`. Декод TGA: в W3-B042 самого TGA-кодека НЕТ (там `ImageCodec`-трейт + реестр форматов `img_tga.c` — другой батч; `fs_load_image` диспатчит по расширению, если интегратор зарегистрирует кодек). Интегратор: декодирует 6 сторон (imagelib B042 + TGA-кодек своего батча, либо свой кодек) → RGBA8 → `w3_b020::GlBackend::load_texture_internal(name, w, h, &rgba)` → i32-номера. Массив хранить в storage-порядке `[rt,bk,lf,ft,up,dn]`; грузил пачкой `[ft,bk,rt,lf,up,dn]` — переложить `sky_storage_from_ft_first` (u32-вариант) или руками. Альтернатива — `w3_b025::setup_sky` со своим `SkyBackend` (имена/фолбэк на desert уже внутри).
2. Кадр (`draw_world_frame_with`): заменить `NullHooks` своим хуком `SurfaceHooks`, внутри — `SkyBoxCollector::new(refdef.vieworg, 4096, false, 0.0)` (farclip как в frustum; skyangle у awp_lego_2 = 0). Перед walk: `collector.begin_frame(refdef.vieworg)`. В `add_sky_box_surface(idx)`: хук сам резолвит `model.surfaces[idx].polys` (хук создаётся рядом с моделью; B020 не даёт модель в хук) и зовёт `collector.on_surface_verts(&polys.iter().map(|p| p.verts.as_slice()).collect::<Vec<_>>())`. `skytexturenum: -1, sky_sphere: false` в env оставить как есть (куб ≠ сфера; `draw_sky_chain`/`emit_sky_layers` хука в мировом пути не нужны).
3. После `draw_texture_chains` (+ blend lightmaps, как C `R_DrawWorld`): обёртка newtype над переданным `gl` —
   `struct Wrap<'a,G: w3_b020::GlBackend>(&'a mut G); impl<G: w3_b020::GlBackend> w3_b025::Sky020Gl for Wrap<'_,G> { /* forward 10 методов в gl */ }`
   — и вызов: `collector.draw_020(&mut Wrap(gl), &sky_tex_i32_storage, false, true)` (fog_custom=false, depth_equal=true). После — `surface_chains.clear_sky()` (аналог C `skychain = NULL`; B020 сам sky-цепочку не чистит).
4. Fallback, если walk не дал sky-поверхностей, а текстуры загружены: `draw_sky_box_020(&mut Wrap(gl), &bounds_forced, &ids, 4096, refdef.vieworg, false, true)` где bounds от `SkyBounds::default()` + `force_full()` — или чистый `sky_box_full_quads(4096, refdef.vieworg)` для своих VBO.

**Проверка:** baseline до правок 15 тестов; после (+7 новых: полный куб 6 граней/24 вершины/bind-порядок, ft-first маппинг, коллектор+гард пустого кадра, verts-эквивалентность, depth-equal обёртка, B020-адаптер, sky-chain verts) — 22 passed. Команда: `CARGO_TARGET_DIR=/tmp/opencode/rt-w3b025sky cargo test` в `batches/W3-B025/`.
