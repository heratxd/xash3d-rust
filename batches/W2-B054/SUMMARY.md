# W2-B054 — порт `xash3d/engine/common/model.c` (3361 строк) → Rust

Пакет `w2_b054`, edition 2021, **ноль зависимостей**, один `src/lib.rs` (2251 строка).
PASS 1: написаны только файлы в `batches/W2-B054/`. Центральный `cargo test` — за оркестратором.

Проверка на месте: `cargo test` — **13 passed, 0 failed**, предупреждений нет
(ручной BSP-конструктор в тестах: треугольник, 1 нода, 2 листа, 3 текстуры с анимацией).

## API: сделано (REAL, байт-в-байт по bspfile.h)

| Группа | Что портировано |
|---|---|
| Диск-структуры | `parse_dheader` (15 лампов), `parse_dheader31` (17), `parse_dextrahdr` (XASH), `Dlump::slice`, `parse_dmodel/dplane/dnode/dleaf/dclipnode/dtexinfo/dface`, `MipTex::parse` — все LE, размеры-константы = C `sizeof` (124/140/64/24/28/20/40…) |
| Загрузка BSP | `load_brush_model` в порядке C: entities↔planes с BlueShift-свопом (`fileofs<=1024 && filelen%20==0`), HL-alpha правило (mapversion 220 + RGB → v30), vertexes/edges/surfedges, текстуры (mip-заголовки, `*default` при ofs=-1, нижний регистр имени, `miptex_i` для пустых, анимации `+0..9/a..j` и `-detail` секвенсинг с `anim_total/min/max/next/alternate`), lighting (Q1: expand gray→RGB; HL/XT: RGB-триплеты), visibility (только world), texinfo (mipadjust по длине vecs[0..3]), faces (флаги по имени текстуры: sky/`*`/`!`/water/laser/scroll/`{scroll`/reflect/`{`/TEX_SPECIAL, PLANEBACK, bounds+extents, lightofs→индекс Color24), marksurfaces, leafs (+underwater-мутация флагов поверхностей), nodes (children node/leaf, парентинг итеративно), clipnodes и clipnodes31 (hulls 1–3, `clip_mins/maxs`+`hull_sizes` из контекста), submodels (mins−1/maxs+1, origin-average для i>0 при loading, truncate >1024), hull0 из нод (`Mod_MakeHull0`), хвост по сабмоделям (bounds/radius/numleafs/флаги CONVEYOR·LIQUID·HAS_ORIGIN, SURF_WATERCSG, `find_model_origin` по entities) |
| Дерево/доступ | `point_in_leaf`, `mod_leaf_point_contents`, `point_leafnum`, `ambient_levels`, `box_leafnums` (topnode/overflowed как в C), `box_visible`, `plane_diff`, `box_on_plane_side` (аксиально + generic по signbits из world.c) |
| Vis | `compress_vis`/`decompress_vis` (RLE, кап 255), `leaf_pvs`/`leaf_phs`, `calc_phs` (полный алгоритм PAS: OR-строки видимых, ре-компрессия, офсеты по листьям) |
| Учёт | `setup_hulls` (CM_HULLMINS/MAXS), `usage_level` (пороги 80/95/99.9), `array_usage`/`glob_usage`, `bsp_file_sizes` (таблица + total, XT clipnodes ×3 лимит) |
| Диспатч | `classify_magic`/`magic_of`: IDST→Studio, IDSP→Sprite, IDPO→Alias, 28–31→Brush; `LoadedModel::Brush/External` |
| Реестр | `ModelRegistry`: `find_name` (`!`-стрип, слэши, case-insens, needload-продление), `for_name`, `load_model` (FS через `ByteSource`), `register_model`, `handle`, `get_type`/`get_frames`/`get_bounds`, `free_unused`, `clear_all(keep_player)`, `modellist` |
| Прочее | Entities-токенизатор (кавычки, `//`-комментарии, NUL-терминатор как C-строка): wadlist (`;`-split + `file_base`), mapversion, message; `find_model_origin`; studio-cache пул (`calloc`/`cache_check`/`load_cache_file` с нормализацией имени); deluxemap `.dlit` (QLIT v1, сверка размера с litdatasize) через `ByteSource` при `ctx.load_deluxe` |
| Хуки (dedup-трейты) | `ByteSource` (+ `MemSource`), `TextureLoader::load_mip` (сырой mip → gl-номер; `NoTextureLoader` = 0) |

Runtime-типы (`MPlane`, `MNode`, `MLeaf`, `MSurface`, `MTexInfo`, `TextureInfo`,
`SubModel`, `Hull`, `BrushModel`, `WorldInfo`) — локальные минимальные копии
помечены `dedup` (канонические — в com_model.h); у `MNode/MLeaf` ссылки на
`com_model.h`-указатели заменены индексами/`TreeRef`, `marksurfaces` — индексами
поверхностей, `compressed_vis/pas` — офсетами в `visdata`/`pas_data`.

## Stub / НЕ портировано

| Место | Статус |
|---|---|
| `gl_upload_texture()` | РЕАЛИЗОВАНО в REALIZATION PASS ниже (декод miptex → RGBA + GL FFI сабсет через `GlTextureBackend`; HQ/wad/sky/luma/normal резолв выше mip-байтов остаётся за вызывающим лоадером) |
| `mod_tesselate_polygon()` | РЕАЛИЗОВАНО в REALIZATION PASS ниже (`build_polygon_mesh`/`subdivide_polygon`/`build_surface_polygons`/`tessellate_polygon`; no-arg сигнатура сохранена как compat-shim) |
| Студия/спрайт/alias загрузчики | Диспатч есть, `LoadedModel::External{kind, raw_len}` — тела в `mod_studio.c`/`sprite.c`, не в этом файле; в C `model.c` алиаса в свитче вообще нет (unknown format) |
| `Mod_LoadWorld` (checksum CRC32, load_sequence, сброс studio-сабмоделей/brush-моделей) | Частично: реестр умеет find/load/free_unused/clear_all; CRC32 и world-перезагрузка — за оркестратором |
| `Mod_Init/Shutdown`, cvars, консольные команды, `Mod_FreeModel` по типам, `Mod_ProcessUserData` колбэк клиента | Нет (host/FS/render окружение); `clear_user_data` — пустой хук |
| `Mod_Extradata` | Всегда `None` (studio extradata — в stub-загрузчике) |

## Отклонения от C (осознанные)

- `Host_Error` → `ModError` (fanny-lump, bad version, нет нод/листьев/плоскостей…). Нефатальные `Host_MapDesignError` C (по умолчанию не фатален) сохранены как truncate/skip там, где C восстанавливается (submodels >1024, bad anim texture, missing frame).
- Texinfo: `miptex == numtextures` в C — OOB-чтение; здесь строгая ошибка `BadMiptex` (кроме случая пустого текстурного лампа — индекс 0 с пустым именем).
- Lighting HL при `filelen%3 != 0`: паддинг нулями последней тройки (C копирует сырые байты в color24-массив).
- `prev_lm_sample_size == 0` в контексте отключает проверку «can't mix sample sizes» для standalone-bmodel'ей (в C глобальный `world.lm_sample_size`).
- WATERCSG для PLANE_Z: проверка `info->mins[2] == bm->mins[2]+1` пересчитывается из bounds поверхности (без mextrasurf) — та же величина в тестах не покрыта веткой reflect.
- `EntitiesInfo` парсится дважды при loading (wadlist) — косметика PASS 1.
- `BoxOnPlaneSide` generic-ветка портирована из world.c по signbits (в model.c это макрос).

## NEEDS (для оркестратора / следующих пассов)

1. Реальный `TextureLoader` → GL (internal mip size формула уже есть: `MipTex::internal_size`), sky-сфера, luma/normal/HQ-материалы, `tr.defaultTexture` маппинг.
2. Tessellation-меши (`mod_tesselate_polygon`) + `msurface_t`/`mextrasurf_t` каноника при дедупе.
3. Studio/sprite загрузчики и `Mod_Extradata`, studio cache инвалидация.
4. `Mod_LoadWorld` целиком: CRC32 карты, `world.load_sequence`, сброс `com_models[1]=world`.
5. GI hull bounds по умолчанию: сейчас `LoadContext::default` берёт CM_HULLMINS/MAXS; настоящие `gameinfo_s.client_mins/maxs[1..3]` должен подать вызывающий.
6. Центральный `cargo test` по всему воркспейсу; сверка на реальном .bsp (в тестах только hand-built минимальный BSP).

## FIX PASS (центральный лог: E0425 `ModelKind`)

- Причина: `ModError::ExternalLoader { kind: ModelKind }` (`src/lib.rs:209`) ссылался на несуществующий тип; везде в файле тип называется `ModType` (C `modtype_t`, com_model.h:38-45).
- Фикс: у определения добавлен алиас `pub type ModelKind = ModType;` — использования не тронуты, `ExternalLoader` уже на `ModType`.
- Заодно перепроверены остальные ошибки того же лога: паттерн `28|Q1BSP_VERSION as u32|...` заменён литералами `28|29|30|31`, `[0u32;3].concat()` заменён циклом — в файле уже были исправлены, повторная проверка это подтвердила.
- Проверка: `cargo test` в `batches/W2-B054/` — **13 passed, 0 failed, 0 ignored** (doc-tests 0). Изменены только `src/lib.rs` (+2 строки) и этот SUMMARY.

## REALIZATION PASS (W2-B054)

До: **2× `todo!()`** (`gl_upload_texture`, `mod_tesselate_polygon`; в задании пасса было указано «1» — на диске оказалось два, заменены оба). После: `grep -c 'todo!|panic!|unimplemented!' src/lib.rs` = **0/0/0**, `cargo test` (CARGO_TARGET_DIR=/tmp/opencode/real-w2b054) — **20 passed** (13 старых сохранены + 7 новых), предупреждений нет. Изменены только `src/lib.rs` и этот SUMMARY; публичный API сохранён (обе старые сигнатуры на месте, всё новое — аддитивно).

- **GL upload (стиль W3-B003).** Новый трейт `GlTextureBackend` (нейтральные дефолты: gen→0, void→no-op) + `NullTextureGl` + записывающий `RecordingTextureGl` (команды `GlTextureCommand`) + `RealGlTextures` — конкретный FFI-сабсет `#[link(name="GL")]` (glGenTextures/glBindTexture/glTexParameteri/glTexImage2D/glDeleteTextures/glGetError; символы подтверждены в rlib как undefined `U gl*`). `decode_miptex_rgba(name, raw)` — реальный CPU-декод miptex по `Image_LoadMIP`: level-0 индексы по `offsets[0]`, HL custom palette (u16=256 + 768B после всех мипов) при наличии, `{`-текстуры: индекс 255 → alpha 0; битой вход → `None`, без паник. `upload_miptex_rgba` — оркестрация C internal-mip пути (gen/bind/LINEAR+REPEAT/texImage level0, 0 при битом мипе). Адаптер `BackendTextureLoader<B: GlTextureBackend>` реализует существующий `TextureLoader` (RefCell + try_borrow_mut, рентерабельный вход → 0 вместо паники). Легаси `gl_upload_texture(name, raw)` делегирует в `RealGlTextures` и требует текущий GL-контекст (как C `GL_LoadTexture`) — в тестах не вызывается.
- **Tessellation.** `TessVertex`/`TessMesh` (поля `glvert_t`); `surface_polygon_verts` (surfedges→позиции, знак края как в C, кап `MAX_SIDE_VERTS`), `build_polygon_mesh` (`Mod_BuildPolygon`: fan, tangent-space с PLANEBACK-негацией, ST/LM по C-формулам, color 0xFF), `subdivide_polygon` (`Mod_SubdividePolygon`: рекурсивные разрезы по снапнутой середине осей при запасе ≥8, интерполяция точек пересечения, leaf-пиксели → centre-fan формат `Mod_ConvertSurface`, u16-лимит → `BadEdge` вместо Host_Error), `build_surface_polygons` (ветка water/sky как в C), `tessellate_polygon` (C-bound tessSize [8,256]; NaN/не конечный → 64). Методы на `BrushModel`. No-arg `mod_tesselate_polygon()` — документированный compat-shim: у C-версии нет бес-параметрной формы (нужны surf+model), реальная работа в `tessellate_polygon`.
- **Отклонения realization:** Q1-мипы без встроенной палитры разворачиваются в grayscale (палитры Q1/HL живут в имагелибе, не здесь; HL custom palette используется дословно); `MSurface` в этом порту без `light_s/light_t` → блок-оригинал LM = 0; загружается только mip level 0 под LINEAR (генерация мипов — отдельная задача рендерера); sky-ветка в `build_surface_polygons` гейтится только `sky_sphere` (поля `world.loading` в `WorldInfo` нет — оно на `LoadContext` в момент загрузки).
- **Тесты (+7):** decode grayscale/`{`-alpha, custom palette, битый вход→None; upload через Recording (команды Gen/Bind/TexImage) и Null (→0); `BackendTextureLoader` сквозь `load_brush_model` (hand-BSP: 1-й mip декодируется в gl=1, обрезанные хвосты → 0); `build_polygon_mesh` по C-формулам (позиции/normal/tangent/binormal/ST); tessellate на 8.0 режет 16-треугольник (индексы в пределах, NaN/1e9 не падают); reversed-edge направления.
