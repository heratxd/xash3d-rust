# W3-B011 — порт `xash3d/engine/client/gl_local.h` (724 строки)

Крейт: `batches/W3-B011/` (`w3_b011`, edition 2021, **zero deps**, только `std`).
Код: `src/lib.rs` (1808+ строк), тесты: inline (8) + `tests/api.rs` (2) = **10 тестов, `cargo test` зелёный** (проверено локально в PASS 1).
Тронут только `batches/W3-B011/`.

Файл — чисто декларационный (renderer-local объявления ref_gl): своих struct 8,
констант/enum 65 имён, extern-глобалов 83, прототипов функций 169 строк
(160 уникальных имён). Реализаций в файле нет — они в .c движка, здесь только
`extern "C"`-декларации с теми же именами символов.

## API: статус

### Реализовано (done)

| Что в C | Rust |
|---|---|
| `gltexture_t` | `GltextureT` repr(C), поля 1-в-1 (`name[256]c_char`, `srcWidth/Height,width,height:Word`, `cacheframe/target/texnum`, `format/encode:GLint`, `flags:TexFlagsT`, `fogParams:RgbaT`, `original:*mut RgbdataT`, `texType:byte`, `size:usize`, `x/y scale`, `nextHash`). `ZERO`/`Default` вручную (`[i8;256]` не Default) |
| `gl_entity_t` | `GlEntityT` repr(C) (`ent`, `chain:*mut MextraSurfT`), `ZERO` |
| `ref_instance_t` (анонимный) | `RefInstanceT` repr(C), все 43 поля по порядку (frustum `[MplaneT;6]`, матрицы `Matrix4x4`, `lightstylevalue/lightcache [256]`), `ZERO`/`Default` |
| `ref_globals_t` (анонимный) | `RefGlobalsT` repr(C), все поля (текстуры, entity-списки `[512]` ×5, счётчики, `deluxemap:*mut Color24`), `ZERO`/`Default` |
| `ref_speeds_t` | `RefSpeedsT` repr(C), 12 × `uint`, `ZERO` |
| `glconfig_t` | `GlconfigT` repr(C) (`extension:[byte;GL_EXTCOUNT]`, … `msaasamples`, `softwareGammaUpdate`, prev_*), `ZERO`/`Default` |
| `glstate_t` | `GlstateT` repr(C) (5 массивов × `MAX_TEXTURE_UNITS=32`), `ZERO`/`Default` |
| `glwstate_t` | `GlwstateT` repr(C) (`context: deps::GlContext` = `*mut c_void`; SDL-вариант `SDL_GLContext` — см. NEEDS), `ZERO`/`Default` |
| константы: `BLOCK_SIZE_DEFAULT/BLOCK_SIZE_MAX`, `MAX_TEXTURES/MAX_DETAIL_TEXTURES/MAX_LIGHTMAPS/SUBDIVIDE_SIZE/MAX_MIRRORS`, `NUMVERTEXNORMALS/SHADEDOT_QUANT` | `const` как в C (128/1024/4096/256/256/64/32/162/16) |
| `RP_*` (7) | `RP_NONE=0`, `RP_MIRRORVIEW=BIT(0)`…`RP_FLIPFRONTFACE=BIT(4)`, `RP_NONVIEWERREF=3`; плюс `bit(n)` |
| `TF_SKY/TF_FONT/TF_IMAGE/TF_DECAL` | комбинации битов render_api (посчитаны от `deps::TF_*`) |
| enum расширений GL (38 имён) | `GL_OPENGL_110=0` … `GL_SHADOW_EXT=36`, `GL_EXTCOUNT=37` |
| enum текстурных юнитов (7 имён) | `GL_KEEP_UNIT=-1`, `XASH_TEXTURE0..4`, `MAX_TEXTURE_UNITS=32` |
| extern-глобалы: `r_temppool, r_stats, r_lastRefdef, RI, tr, gldepthmin/max, r_viewleaf/r_oldviewleaf(/2), cl_dlights/cl_elights, cl_active_beams/free_beams/free_trails, glConfig, glState, glw_state` (19) | `extern "C" pub static` с теми же C-именами |
| extern cvar-указатели: `gl_*` (28) + `r_*` (29) + `mp_decals` + `vid_*` (6) = 64 | `extern "C" pub static *mut ConvarT` **и** снимок-структура `RendererCvars` (64 поля в порядке заголовка, `ALL_NULL`, `unsafe fn from_externs()`, `Default`) |
| прототипы gl_backend/gl_cull/gl_decals/gl_draw/gl_image/gl_mirror/gl_refrag/gl_rlight/gl_rmain/gl_rmath/gl_rmisc/gl_rsurf/gl_sprite/gl_studio/gl_warp/gl_rstrobe/gl_vidnt + renderer exports | **160 уникальных** `extern "C" pub fn` (см. ниже про дубли) |
| макросы `BLOCK_SIZE`, `RP_NORMALPASS()`, `R_StudioOpaque(e)`, `RP_LOCALCLIENT(e)`, `r_numEntities`, `r_numStatics` | чистые хелперы `block_size(world_block_size)`, `rp_normalpass(params)`, `r_studio_opaque(rendermode)`, `rp_localclient(has_local, local_index, e_index, e_entity_type)`, `r_num_entities(&RefGlobalsT)`, `r_num_statics(&RefSpeedsT)` |
| макрос `GL_CheckForErrors()` | `#[macro_export] GL_CheckForErrors!()` → `GL_CheckForErrors_(file!, line!)` |
| `cmatrix3x4/cmatrix4x4` (`vec4_t *const`) | только `cmatrix4x4` встречается в декларациях → `*const Vec4T`; `cmatrix3x4` не используется, отдельного типа нет |

Дублирующиеся в C ре-декларации сведены в одну (в Rust дубли недопустимы):
`R_DrawMirrors`, `R_Init`, `R_Shutdown`, `VID_CheckChanges`, `GL_LoadTexture`,
`GL_FreeImage`, `GL_SetRenderMode`, `R_ClearScene`, `R_CullBox` — 9 лишних строк,
169 прототип-строк → 160 имён.

Параметры-массивы C (`vec3_t`, `vec4_t`, `matrix4x4`, `float[16]`) затухают в указатели:
входные — `*const Vec3T/Vec4T`, выходные — `*mut Vec3T/Vec4T`. В частности все
`Matrix4x4_*` принимают `*mut/*const Vec4T` (ABI совпадает с `*mut Matrix4x4`).

### Частично / stub

Нет `todo!()`. Функции не реализованы: это `extern "C"`-декларации, линк — с
объектами ref_gl движка. Ссылаться на extern-статики в тестах нельзя без линковки
(поэтому тесты их не трогают, только типы/константы/хелперы).

### Не портировано (нет в логике файла)

- `#include "wadfile.h"` (середина файла) — символов из него этот заголовок не использует; include просто не нужен.
- `XASH_NANOGL` `#undef GL_TEXTURE_3D_EXT/GL_VERTEX_SHADER_EXT` — только препроцессорные undef внешних GL-токенов.
- `XASH_SDL` ветка `SDL_GLContext context` в `glwstate_t` — заменена `*mut c_void` (см. NEEDS).

## Dep-типы (локально в `deps`, помечены dedup)

Полные зеркала (repr(C), с `ZERO` где уместно): `Color24` (const.h), `MplaneT`
(com_model.h), `DlightT` (dlight.h), `RefParamsT` (ref_params.h, `cmd/movevars` — непрозрачные указатели), `ImgfilterT` (common.h, `flags` в C — `flFlags_t`, здесь `i32`), `ConvarT` (crtlib.h) — 6 шт.
Непрозрачные (только указатели): `ClEntityT, ModelT, MsurfaceT, MleafT, MnodeT, EfragT, DecalT, RgbdataT, MspriteframeT, GlpolyT, MipS, TextureS, BeamS, ParticleS, MstudiotexS, UsercmdS, MovevarsS` (17 в `deps`) + `MextraSurfT` (корень, поле `chain` в `GlEntityT`) = 18.
Скалярные алиасы: `Byte/Word/Uint/Qboolean(+QFALSE/QTRUE), VecT/Vec3T/Vec4T/Matrix4x4/RgbaT, GLenum/GLboolean/GLint/GLuint/GLfloat, TexFlagsT, GlContext` — 16. Константы deps: `TF_*` (27 из render_api.h), `MAX_VISIBLE_PACKET=512, MAX_DLIGHTS=32, MAX_ELIGHTS=64, MAX_LIGHTSTYLES=256` (protocol.h), `ET_PLAYER=1`, `K_RENDER_NORMAL=0/K_RENDER_TRANS_ALPHA=4` (const.h).
C-имена типов продублированы алиасами в корне (`gltexture_t`, `ref_instance_t`, … `vec3_t`, `matrix4x4` и т.п.).

## NEEDS

- **Dedup при слиянии:** заменить все типы из `deps` (+ `MextraSurfT`) каноническими из батчей com_model / cl_entity,entity_state / render_api (texFlags_t, TF_*) / ref_params / protocol (MAX_*) / dlight / crtlib (convar_t) / common (rgbdata_t, imgfilter_t) / gl_export (GL-typedef'ы) / const.h (color24, word, BIT, kRender*), entity_types (ET_PLAYER). Полные зеркала при этом должны совпасть побайтно.
- **`MextraSurfT`**: в движке это `mextrasurf_t` (com_model.h); здесь непрозрачная заглушка — канонический тип нужен для поля `GlEntityT.chain`.
- **SDL**: при `XASH_SDL` поле `GlwstateT.context` должно быть `SDL_GLContext` (указатель на SDL_GLContext); сейчас `*mut c_void` (не-SDL ветка C — `void*`, совпадает).
- **Линк:** extern-статики (83) и функции (160) требуют объектов ref_gl движка; для линковки теста с ними нужны определения или линк с .o.
- **Макросы, дёргающие поля `cl_entity`:** `R_StudioOpaque/RP_LOCALCLIENT` здесь — чистые хелперы по примитивам; при каноническом `ClEntityT` добавить методы-обёртки над полями `curstate.rendermode/entityType/index`.
- **`BLOCK_SIZE`**: макрос на `world.block_size` (глобал `worldmodel`/`world` не из этого файла) — хелпер `block_size(v)`; при слиянии можно повесить на канонический аксессор.
- `cmatrix3x4` объявлен в C `#define`, но в этом файле не используется — не портирован.

## Счётчики

- Файл: `src/lib.rs` 1843 строки; `tests/api.rs` 23 строки.
- Своих repr(C) struct: 8 (+ `RendererCvars`, + `MextraSurfT` непрозрачный).
- Констант своих: 65 имён (38 enum расширений + 7 enum юнитов + 9 лимитов + 7 RP_* + 4 TF_*).
- Extern-статиков: 83 (19 глобалов + 64 cvar).
- Функций: 160 уникальных `extern "C"` прототипов (169 строк деклараций в C, 9 дублей схлопнуто).
- Хелперов: 7 (`bit, block_size, rp_normalpass, r_studio_opaque, rp_localclient, r_num_entities, r_num_statics`) + макрос `GL_CheckForErrors!`.
- Тестов: 10 (8 unit + 2 integration), все зелёные.
