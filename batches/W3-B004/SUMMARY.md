# W3-B004 — порт gl_beams.c (PASS 1)

Источник: `xash3d/engine/client/gl_beams.c` (2228 строк) → `w3_b004`, edition 2021, zero deps, один `src/lib.rs`.
Cargo test по PASS 1 не гонялся (центральный прогон оркестратора).

## Сделано (реальная логика, без stub'ов)

- **Сегменты/полосы** (`generate_segs`, CL_DrawSegs): редукция числа сегментов по `width*1.414`, cap 64, `length*=0.01`, `vStep`, `fmod(freq*speed,1)`, sine-noise ветка (min 16 сегментов, `scale*=10`, длина пересчитана), shade-in/out brightness с clamp, смещение шумом по `perp1` либо `vup/vright` (SinCos), усреднение нормалей (`ComputeNormal` + fast-normalize), triangle-strip пары вершин `±width/2` с uv `(0/1, texcoord)`, цветами и нормалями.
- **Диск** (`generate_disk`, CL_DrawDisk), **цилиндр/тор** (`generate_cylinder`, CL_DrawCylinder: чёрная первая вершина, обе стороны), **кольцо** (`generate_ring`, CL_DrawRing: `segments*pi` cap `64*8`, перегенерация `FracNoise` каждые `segments/8`, экранные нормали), **лазер/hose** (`laser_fade`+`generate_laser`, CL_DrawLaser: abort при `dot>0`, fade по углу `pow10` и расстоянию `>30`, порог `1/255`).
- **Beam-follow лента** (`generate_beam_follow`, DrawBeamFollow, GL_TRIANGLES: порядок 6 вершин на частицу, byte-цвета по `(die-time)/amplitude`, последняя частица — чёрная пара) + спавн/дрейф частиц (`BeamPool::draw_beam_follow_geometry`, порог 32 units).
- **Шум**: `frac_noise` (рекурсивно, как C-указатели), `sine_noise`.
- **Управление лучами**: пул с free/active списками (`BeamPool::new/clear_beams/alloc_beam/free_beam`), `free_dead_trails`, `kill_dead_beams`/`beam_kill`, `beam_attempt_to_die` (FOREVER и живой follow-trail), `recompute_beam_endpoints`, `update_beam` (freq, шум при in-game, пересчёт delta/сегментов от amplitude, cull только для TE_BEAMPOINTS, fade `t`), `cull_beam` (bbox +1 при нулевом размере, mirror-эффекты EF_NOREFLECT/EF_REFLECTONLY), `process_active_beams` (solid-фильтр по fTrans + retire мёртвых).
- **Конструкторы**: `beam_ents/points/lightning/circle_points/ent_point/ring/follow/sprite` (все поля, `amplitude*10` где в C, FOREVER при `life==0`, `die+=life`, `BeamNormalizeColor`), серверные лучи (`beam_from_custom_entity`, `custom_beam_visible`, `CustomBeamList` cap 1024).
- **Парсинг**: `parse_view_beam` по всем TE_BEAM* (порядок чтения и масштабы байтов 0.1/0.01 как в C, включая расхождения frameRate/noise между типами; TE_BEAM/TE_BEAMHOSE → Obsolete без чтений) и `parse_line_file`/`add_line_file_beams`/`line_file_name` (.lin, параметры 99999/2/0/255/0, rgb 255,0,0).
- **Диспетч**: `draw_beam_geometry` (CL_DrawBeam без GL: frame по `frame+time*rate % frameCount`, rendermode по SOLID, fadein/out, масштаб `brightness/255 * 1/255`, switch по типам; TE_BEAMFOLLOW — отдельный метод пула).

Выходы геометрии — `VertexData { positions, normals, uvs, colors: Vec<f32> }` (RGBA на вершину), режим strip/triangles в поле `mode`.

## Stub / за trait (не todo!(), только интерфейсы)

- GL: `BeamGlSink` (`set_render_mode/bind_sprite/set_cull/begin/color4f/tex_coord2f/normal3f/vertex3f/end/shade_model`) + `submit_beam_geometry` подаёт готовую геометрию; `beam_render_state` отдаёт blend/alpha-test/tex-env флаги SetBeamRenderMode.
- Остальные внешние зависимости — замыкания/флаги в ctx: `world_to_screen`, `box_visible`/`cull_box`, `entity_position`, `random` (Com_RandomFloat), `model_is_sprite/frame_count`, `culled_pvs`, `ring_visible`, `follow_brightness`.

## Отличия от C (осознанные, задокументированы в коде)

- `beam_normalize_color` при max==0: в C `255/0=inf` → inf-компоненты; здесь белый (255,255,255).
- `generate_beam_follow` при `amplitude==0`: `div=0` вместо C `1/0=inf`.
- `draw_beam_geometry` при `frame_count<=0`: None вместо C-UB (модуль на 0).
- `process_active_beams`: Vec-удаление живых — C терял solid-пропущенные лучи из active из-за неподвижного `pPrev` при retire после skip.
- `vec_normalize_fast(0)` возвращает 0 вместо C-NaN (rsqrt(0)).

## NEEDS (для следующего пасса / оркестратора)

- Реальный `BeamGlSink` на pgl*/GL_Bind: `R_GetSpriteTexture`/`Mod_Handle`, порядок shade/cull/bind по каждому draw-методу (в submit единый порядок), `GL_Cull(GL_NONE/FRONT)` для цилиндра — флаг `cull_both_sides` в результате.
- `TriWorldToScreen`, `Mod_BoxVisible`/`Mod_GetCurrentVis`, `R_CullBox`+`RI.clipFlags`, PVS-проверка `CL_CullBeam(start,end,true)` в конструкторах.
- Энтити-доступ: `CL_GetEntityByIndex`, `pfnGetUserEntity` (отрицательные индексы), attachment[ ] (ensure), viewmodel-подмена в `compute_beam_ent_position` (передаётся готовый `viewent_origin`), `cl.playernum/thirdperson`.
- `Mod_GetType/Mod_GetFrames` (mod_bad/mod_sprite) → `ModelInfo`; `Com_RandomFloat` → движковый RNG в `random`.
- `CL_DefaultSprite` для результата `beam_sprite`; `FS_LoadFile`/`COM_ParseFile` для .lin (здесь строка + split_whitespace); `MsgDev`-логи (obsolete TE, too many beams, unknown type).
- `struct model_s *pFollowModel` опущен; частицы — собственный `Vec<Particle>` у луча + пул `free_trails` в `BeamPool` (в C общий пул `particle_t` со связным списком).
- Слияние типов с другими батчами (помечены `dedup`): Vec3+math хелперы, `beamdef.h` флаги/`Beam`, TE_*/kRender*/EF_* константы, customentity.h BEAMENT_*, `ViewBasis` (RI).

## Счётчики

- Файлов: 3 (Cargo.toml, src/lib.rs, SUMMARY.md).
- Публичных функций: 63; публичных типов (struct/enum/trait): 21.
- Тестов в `#[cfg(test)]`: 16 (сегменты/shade, диск, цилиндр, кольцо, laser-fade, normalize color, frac noise, пул/lifetime, custom beam, парсинг TE_BEAMPOINTS, .lin, update/fade, follow spawn, attachment, sink-submit).
