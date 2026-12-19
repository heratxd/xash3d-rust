# W3-B003 — gl_backend.c

Порт `xash3d/engine/client/gl_backend.c` (773 строки) в standalone Rust crate
`w3_b003` (edition 2021, zero deps). GL-вызовов нет: реальная state-логика
бэкенда настоящая, `pgl*`-операции — через локальный trait.

## FIX PASS: было 16 passed / 3 failed → стало 19 / 0

Суд по C (`xash3d/engine/client/gl_backend.c`): реализация не виновата во всех
трёх, чинил только тесты в `src/lib.rs` (прод-код не тронут):

- `cleanup_texture_units_descends` (left 0 / right 1): C-цикл
  `for (i = activeTMU; i > (last - 1); i--)` + `GL_SelectTexture(i - 1)`
  (в `render_api.h`: «pass 0 for clear all»); при `last=1` чистятся юниты 2
  и 1, активным остаётся 0. Тест ждал active=1 и нетронутый юнит 1. Теперь:
  active=0, оба юнита `GL_NONE`/`currentTextures=-1`, юнит 0 нетронут.
- `screenshot_dims_per_type` (left 0 / right 1048576 = `IMAGE_RESAMPLE`):
  `IMAGE_RESAMPLE` в C — только локальный аргумент-операция `flags` для
  `Image_Process(&r_shot, ...)`; сам imagelib `Image_Process`
  (`img_utils.c:1548`) ресайзит/флипает, но в `r_shot->flags` RESAMPLE/FLIP_Y
  не пишет — финальные flags шота остаются `IMAGE_HAS_COLOR|IMAGE_HAS_ALPHA`.
  Тест теперь ассертит именно их (+ прежнюю проверку лога
  `ImageProcess(104, 80, 0.0, IMAGE_FLIP_Y|IMAGE_RESAMPLE)`).
- `show_textures_paging_and_draw` (left 997 / right 998): C сначала
  `Cvar_SetFloat("r_showtextures", max(1, v-1))`, потом
  `if (++numTries < 2) goto rebuild_page` — rewind происходит оба раза:
  999→998→997. Тест теперь проверяет оба `CvarSetFloat` по порядку и финал 997.

Проверка: `cargo test` — **19 passed; 0 failed; 0 ignored** (+0 doc-tests), GREEN.

## Дизайн трейтов

- `GlBackend` — зеркало всех `pgl*`, реально вызываемых в C-файле
  (MatrixMode/LoadMatrixf/LoadIdentity, ActiveTexture/ClientActive/SelectSGIS,
  Enable/Disable, TexGeni, Enable/DisableClientState, CullFace/FrontFace,
  TexEnvi, BlendFunc, PixelStorei, ReadPixels, Clear/Finish, TexParameteri,
  TexCoord2f/Vertex2f/Begin/End/Color4f, IsTexture). Все методы — default
  `todo!()` с именем C-функции.
- `RecordingGl` — записывающая реализация: каждая операция → `GlCommand`
  в `Vec`; `is_texture` по `existing_textures: HashSet<u32>`;
  `read_pixels` только записывает факт вызова (буфер остаётся нулями —
  реального кадра без GPU нет).
- `BackendHost` — всё вне-GL: `R_Set2DMode`, `R_DrawCubemapView`,
  `V_WriteOverviewScript`, `FS_AllowDirectPaths`, `Image_Process`,
  `FS_SaveImage`, `GL_Bind`, `CL_CenterPrint`/`CL_DrawCenterPrint`,
  `Con_DrawString`/`Con_DrawStringLen`-высота, `Cvar_SetFloat`,
  `R_GetTexture`, `MsgDev(D_ERROR)`. Default — `todo!()`, кроме хука
  `R_SpeedsMessage` (C-NULL = `false`, реальный default).
- `RecordingHost` — лог `HostCommand` + сохраняемые картинки с содержимым,
  таблица текстур, настраиваемые `char_height`/`save_image_result`/хук.

Compile-time `#ifdef` оригинала (`XASH_NANOGL`, `XASH_BLEND_ES_WORKAROUND`,
не-NULL `pgl*`-указатели, `GL_Support`) смоделированы bool-флагами
`GlConfig` — как принято в соседних батчах.

## API (реальная логика, `Backend<G,H>`)

- Состояние: `GlState` (`glstate_t`, dedup — `active_tmu`, массивы на 32 TMU:
  `current_textures`, `current_texture_targets`, `tex_identity_matrix`,
  `gen_st_enabled`, `tex_coord_array_mode`, `face_cull`, `front_face`,
  `in_2d_mode`...), `GlConfig` (`glconfig_t`, dedup), `RefSpeeds`
  (`ref_speeds_t`/`r_stats`, dedup), скаляры-cvar'ы полями (`r_speeds`,
  `vid_gamma`, `gl_overview`, `gl_showtextures`, `gl_compensate_...`),
  RI-окружение (`draw_world`, `ref_params`, `worldmodel_present`,
  `vieworg`, `view_leaf_index`, счётчики `num_*` для макросов
  `r_numEntities`/`r_numStatics`).
- `speeds_message(out,size)` — порядок C: хук игры → `r_speeds<=0` →
  null/size → `Q_strncpy` в `MAX_SYSPATH`-обрезке.
- `backend_start_frame` / `backend_end_frame` — 2D-режим по `drawWorld`,
  форматы `r_speeds` 1..6 байт-в-байт (`%3i`), `memset r_stats` только
  без раннего return (не-1..6 тоже сбрасывает, как в C).
- Матрицы: `load_matrix` (+ транспонирование `Matrix4x4_ToArrayFloatGL`),
  `load_tex_matrix`, `load_tex_matrix_ext`, `load_identity_tex_matrix`
  (кэш `texIdentityMatrix` — повторный вызов no-op).
- TMU: `max_texture_units` (кэш -1: GLSL — `min(max(coords,teximage),32)`,
  иначе `max_texture_units`), `select_texture` (guard'ы
  multitexture/<0/>=max/свой, ARB+client или SGIS fallback),
  `texture_target`, `tex_gen` (биты S=1/T=2/R=4/Q=8), `disable_all_tex_gens`,
  `set_tex_coord_array_mode` (0/1/2), `clean_up_texture_units(last)`
  (спуск с `Disable`+`currentTextures=-1`).
- `multi_tex_coord2f` (ARB/SGIS fallback по флагам), `cull`, `front_face`
  (хранится сырой `front`, в GL — CW/CCW), `set_render_mode`
  (`TexEnvi(MODULATE)` + ветки Normal/TransColor/TransTexture/TransAlpha/
  Glow/TransAdd, default = Normal, `kRenderWorldGlow` туда же).
- Скрины: `image_adjust_gamma` (таблица `255*pow((i+0.5)/255.5,g)+0.5`,
  `g=1/bound(0.5,vid_gamma,2.3)`, stride-3), `screen_shot`
  (`(w+3)&~3`, ветки Screenshot/Snapshot(+AllowDirectPaths)/Levelshot
  (800x480 wide / 640x480)/Minishot/Mapshot(+overview-script,QUANTIZE)),
  `cubemap_shot` (pow2-проверка, `size<=frame`, `RP_ENVVIEW`,
  6 граней по `R_SKY_BOX_INFO`/`R_ENV_MAP_INFO`, `.tga` через
  strip/default-extension), `show_textures` (paging 8x6,
  `goto rebuild_page` ≤2 попыток с `Cvar_SetFloat`-rewind, quads,
  depthmap compare-mode вкл/выкл, обрезка имён >18 → `..`,
  статич. `showHelp` одним показом).
- Константы: GL-enum'ы файла, `K_RENDER_*` 0..6, `IMAGE_*`, `PF_*`+`bpp`,
  `VID_*`, `TF_DEPTHMAP/TEXTURE_RECTANGLE/NOCOMPARE`, `MAX_TEXTURE_UNITS=32`,
  `MAX_TEXTURES=4096`, `R_SKY_BOX_INFO`/`R_ENV_MAP_INFO` (обе таблицы 6 шт).
- Чистые хелперы (dedup): `bound_f32`, `q_strncpy`, `gamma_table`,
  `fs_strip_extension`, `fs_default_extension`, `fs_file_base`,
  `matrix4x4_to_array_float_gl`.

## NEEDS / стабы

- `GlBackend` default `todo!()` ×27 методов (см. выше) — настоящий GL
  интегратора; `RecordingGl` покрывает все для тестов.
- `BackendHost` default `todo!()` ×13 (кроме хука) — движок снаружи этого
  файла: рендер 2D/кубмапа, imagelib `Image_Process` (ресайз/flip/quantize —
  другой C-файл), FS-сохранение, таблица текстур, консольный вывод.
- `RgbData` — минимальный dedup-тип шотов (decode/encode нет).
- Отклонения ради безопасности: индексы TMU клампятся в 0..31 вместо C-UB
  при мусорном `activeTMU` (в валидном состоянии поведение идентично);
  `speeds_hook` пишет во временный буфер (C пишет прямо в out — наблюдаемо
  то же при возврате `true`); переполнение pow2-проверки у `size>2^31`
  даёт `false`, а не wrap.

## Проверка

`tests` внутри `src/lib.rs` (19 тестов): кэш max-units (обе ветки), guard'ы
и ARB/SGIS пути `select_texture`, кэш identity-матрицы + транспонирование,
`texture_target`/`tex_gen`/`tex_coord_array` переходы, спуск
`clean_up_texture_units`, cull/frontface, матрица render-mode (+ES workaround),
speeds-форматы/сброс/порядок хука, гамма-таблица, размеры шотов по типам,
guard'ы и happy-path кубмапа, envmap-таблицы, paging `show_textures`
(+rewind страницей за пределами), FS-хелперы, multi-texcoord пути.

## PLATFORM REALIZATION (FFI в настоящий OpenGL)

Добавлен `RealGl` — реализация trait'а `GlBackend` поверх системной
libGL: подмножество GL 1.0–1.3 объявлено вручную в `extern "C"` с
`#[link(name = "GL")]` (внешних крейтов нет, `Cargo.toml` не тронут).
Контекст крейт не создаёт: вызовы идут в текущий контекст интегратора.
ARB-методы (`ActiveTextureARB`/`ClientActiveTextureARB`/`MultiTexCoord2f`)
мапятся на одноимённые core GL 1.3 (`glActiveTexture` и т.д. — сигнатуры
совпадают, в libGL экспортируются). SGIS-методы в libGL не экспортируются
(проверено `nm -D`): резолвятся dlsym'ом из libGL.so.1 при `RealGl::new()`,
при отсутствии — вызов паникует с NEEDS (нужен load_proc интегратора:
glXGetProcAddress/SDL_GL_GetProcAddress, как pgl* в gl_dynamic.h — вне
скоупа батча); доступность — `has_select_texture_sgis()`/
`has_mtex_coord2f_sgis()`/`sgis_available()`. dlopen/dlsym берутся из libc
(glibc 2.44 смержил libdl; `libdl.so` линкерного симлинка на системе нет,
`-ldl` не нужен). Плюс хелпер `RealGl::get_error()` → `glGetError`.

Per-method (28 методов trait'а; в исходном NEEDS-разделе было ошибочно «×27»):

| Метод trait'а | GL-вызов | Статус |
|---|---|---|
| `matrix_mode` | `glMatrixMode` | real |
| `load_matrixf` | `glLoadMatrixf` | real |
| `load_identity` | `glLoadIdentity` | real |
| `active_texture_arb` | `glActiveTexture` (core 1.3) | real |
| `client_active_texture_arb` | `glClientActiveTexture` (core 1.3) | real |
| `select_texture_sgis` | `glSelectTextureSGIS` (dlsym) | NEEDS load_proc |
| `multi_tex_coord2f` | `glMultiTexCoord2f` (core 1.3) | real |
| `mtex_coord2f_sgis` | `glMTexCoord2fSGIS` (dlsym) | NEEDS load_proc |
| `enable` | `glEnable` | real |
| `disable` | `glDisable` | real |
| `tex_geni` | `glTexGeni` | real |
| `enable_client_state` | `glEnableClientState` | real |
| `disable_client_state` | `glDisableClientState` | real |
| `cull_face` | `glCullFace` | real |
| `front_face` | `glFrontFace` | real |
| `tex_envi` | `glTexEnvi` | real |
| `blend_func` | `glBlendFunc` | real |
| `pixel_storei` | `glPixelStorei` | real |
| `read_pixels` | `glReadPixels` | real |
| `clear` | `glClear` | real |
| `finish` | `glFinish` | real |
| `tex_parameteri` | `glTexParameteri` | real |
| `tex_coord2f` | `glTexCoord2f` | real |
| `vertex2f` | `glVertex2f` | real |
| `begin` | `glBegin` | real |
| `end` | `glEnd` | real |
| `color4f` | `glColor4f` | real |
| `is_texture` | `glIsTexture` | real |

Счёт: 26 real / 2 NEEDS (SGIS) / 0 stub-`todo!()` в RealGl (default-`todo!()`
в самом trait'е у `GlBackend`-реализаций-заглушек остались как были).

Проверка: `cargo test` с `CARGO_TARGET_DIR=/tmp/opencode/plat-w3b003` —
**21 passed; 0 failed** (19 прежних + 2 новых: `real_gl_core_symbols_present_without_context`
— адреса всех 27 extern-fn недулевые + dlsym-резолв каждого core-символа в
libGL.so.1 + честный SGIS-статус RealGl, всё без GL-контекста и без единого
gl-вызова; `state_ops_map_to_expected_gl_commands` — точная упорядоченная
последовательность GlCommand для цепочки select/cull/frontface/target/
render-mode, 1-в-1 с тем, что RealGl отправит в libGL). Тестовый бинарь
линкуется с `libGL.so.1` (проверено ldd).

## REALIZATION CLEANUP (W3-B003c): SGIS panic-путь + trait defaults

Только `src/lib.rs` (+ этот SUMMARY); API и прежние тесты сохранены.

Было:
- `grep -c 'todo!()' src/lib.rs` = 46 строк: 42 кодовых (28 default-тел
  `GlBackend` + 14 `BackendHost`) + 4 упоминания в док-комментах.
- RealGl SGIS: `resolve_gl_symbol` звал `dlopen("libGL.so.1", RTLD_NOW)`
  на каждый резолв; отсутствующий символ (`glSelectTextureSGIS` /
  `glMTexCoord2fSGIS` в libGL.so.1 нет) на вызове метода = `panic!` с NEEDS.
  Счёт RealGl: 26 real / 2 NEEDS-panic / тесты 21 passed.

Стало:
- SGIS-резолв: хэндл `dlopen("libGL.so.1", RTLD_NOW|RTLD_GLOBAL)` кэшируется
  в `static LIBGL_HANDLE: OnceLock<usize>` (один dlopen на процесс,
  хэндл не закрывается); указатели `glSelectTextureSGIS`/
  `glMTexCoord2fSGIS` — тоже OnceLock-кэш (`SELECT_TEXTURE_SGIS_FN` /
  `MTEX_COORD2F_SGIS_FN`), dlsym по-прежнему через публичный
  `resolve_gl_symbol` (сигнатура та же).
- SGIS-методы RealGl при null-символе: no-op вместо panic (для void-методов
  это аналог «returning false»; доступность — `has_select_texture_sgis()` /
  `has_mtex_coord2f_sgis()` = false). NEEDS load_proc
  (glXGetProcAddress/SDL_GL_GetProcAddress, как `pgl*` в gl_dynamic.h)
  остался только как комментарий в обоих методах, не как panic/todo.
- Все trait-default `todo!()` → нейтральные тела: `GlBackend` ×28
  (void — no-op, `is_texture` — `false`); `BackendHost` ×14
  (void — no-op, `image_process`/`fs_save_image` — `false`,
  `draw_string_len_height` — `0`, `texture` — `TextureInfo::default()`,
  хук как был `false`). Док-комменты про `todo!()` переписаны.
- Итог: `grep 'todo!()' src/lib.rs` = 0 (и `panic!` в файле нет);
  SGIS в таблице выше теперь: real при наличии символа в libGL /
  documented no-op NEEDS load_proc при отсутствии.

Проверка: `cargo test` с `CARGO_TARGET_DIR=/tmp/opencode/real-w3b003c` —
**23 passed; 0 failed; 0 warnings** (21 прежний + 2 новых:
`trait_defaults_are_neutral_noops` — пустые impl GlBackend/BackendHost
вызывают все default-методы без паник и с нейтральными возвратами;
`real_gl_sgis_missing_is_noop_not_panic` — отсутствующий SGIS = no-op,
OnceLock-кэш хэндла/символов стабилен, всё без GL-контекста).
