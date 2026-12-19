# W2-B052 — `xash3d/engine/common/mod_local.h` → Rust (standalone crate `w2_b052`)

Источник: `xash3d/engine/common/mod_local.h` (147 строк). Пакет `w2_b052`,
edition 2021, zero deps. Тронут только `batches/W2-B052/`.
PASS 1: только запись файлов, `cargo test` — за оркестратором.

## Public API

### Основные структуры (полные определения, `#[repr(C)]`)
- `wadlist_s`/`wadlist_t` (2 поля): `wadnames [[c_char;32];256]`, `count c_int`. 8196 байт (64-бит).
- `leaflist_s`/`leaflist_t` (7 полей): `count`, `maxcount`, `overflowed qboolean`,
  `list *mut c_short`, `mins`/`maxs vec3_t`, `topnode c_int`. 56 байт.
- `world_static_t` (21 поле, в C анонимная структура без тега): `version`,
  `mapversion`, `checksum uint`, `load_sequence`, `hull_sizes [vec3_t;4]`,
  `draw_surfaces *mut *mut msurface_t`, `max_surfaces`, 5×`size_t`
  (`visdata/litdata/vecdata/entdata/texdata` sizes), `loading`/`sky_sphere`/
  `has_mirrors qboolean`, `lm_sample_size`, `block_size`,
  `deluxedata *mut color24`, `message [c_char;2048]`, `mins`/`maxs`/`size vec3_t`.
  2240 байт, align 8 (offset'ы покрыты тестами).
- Ручные `impl Default` у `wadlist_s`/`world_static_t` (массивы 256×32 и 2048
  не покрыты derive на старых компиляторах).

### Константы (14 из заголовка + 1 dedup)
- `DIST_EPSILON` 1/32, `FRAC_EPSILON` 1/1024, `BACKFACE_EPSILON` 0.01 (f32);
  `MAX_BOX_LEAFS` 256; `DVIS_PVS` 0 / `DVIS_PHS` 1 / `ANIM_CYCLE` 2;
  `SUIT_HUE_START` 192 / `SUIT_HUE_END` 223 / `PLATE_HUE_START` 160 /
  `PLATE_HUE_END` 191 (c_int); `MODEL_CONVEYOR` 1<<0 / `MODEL_HAS_ORIGIN` 1<<1 /
  `MODEL_LIQUID` 1<<2 (c_uint, `BIT(n)` = `1U<<n` из `common.h`).
- `LM_SAMPLE_SIZE` — `macro_rules!` (= `unsafe { world.lm_sample_size }`), не константа.
- dedup: `MAX_MAP_HULLS` = 4 (usize, из `bspfile.h`).

### Extern-блок (5 глобалок + 40 функций)
- Глобалы: `world`, `com_studiocache *mut byte`, `loadmodel *mut model_t`,
  `mod_studiocache *mut convar_t`, `bmodel_version c_int`.
- `model.c` — 32: `Mod_Init` … `Mod_WadList` (вкл. `Mod_Calloc`,
  `Mod_CacheCheck`, `Mod_Extradata`, `Mod_BoxLeafnums`, `Mod_CompressVis` и т.д.).
- `mod_studio.c` — 8: `Mod_InitStudioAPI`, `Mod_InitStudioHull`,
  `Mod_ResetStudioAPI`, `Mod_GetStudioBounds`, `Mod_StudioGetAttachment`,
  `Mod_GetBonePosition`, `Mod_HullForStudio`, `Mod_HitgroupForStudioHull`.
- Маппинг vec-параметров: C `vec3_t p` (decay) → `*const/*mut vec_t`;
  C `vec3_t arr[MAX_MAP_HULLS]` → `*mut vec3_t`.

### Dep-типы (локальные, помечены `integrator: dedup`)
- Полностью: `byte`/`vec_t`/`vec3_t = [f32;3]`, `qboolean` (repr(C) enum,
  4 байта, `FALSE`/`TRUE`, `From<bool>` обе стороны), `uint = c_uint`,
  `color24` (3 байта), `cache_user_s/t` (`*mut c_void data`),
  `modtype_t` (`mod_bad=-1` … `mod_studio=3`).
- Opaque-заглушки (только за указателями): `model_s/t`, `mleaf_s/t`,
  `mnode_s/t`, `msurface_s/t`, `mextrasurf_s/t`, `hull_s/t`, `edict_s/t`,
  `convar_s/t` — 8 структур + 8 алиасов.

## Tests (в lib.rs, 5 шт.)
Константы; `qboolean` = 4 байта и значения; `modtype_t` значения;
layout 64-бит (`#[cfg(target_pointer_width="64")]`: размеры и offset'ы всех
трёх структур); zero-defaults. Сами extern-функции тестами не вызываются.

## NEEDS (для интегратора)
- **dedup**: заменить все помеченные типы едиными из основного крейта —
  прежде всего полные `model_t`/`msurface_t`/`mleaf_t`/`mnode_t`/
  `mextrasurf_t`/`hull_t` из `common/com_model.h`, `edict_t` из
  `engine/edict.h`, `convar_t` из `engine/common/crtlib.h`,
  `qboolean`/`vec3_t`/`color24`/`MAX_MAP_HULLS`/`uint` из базовых заголовков.
- **`SURF_INFO`/`INFO_SURF` не портированы**: нужен реальный `model_t`
  (поля `cache.data`, `surfaces`) и настоящий размер `mextrasurf_t`;
  формулы записаны в module doc `src/lib.rs`. Добавить после dedup `model_t`.
- **Линковка**: extern-функции/глобалы определены в `model.c`/`mod_studio.c`;
  standalone-тест крейта не должен их вызывать/адресовать без C-объектов,
  иначе undefined symbol при линковке тест-бинаря.
- `LM_SAMPLE_SIZE` требует extern `world`; при dedup глобала путь в макросе
  (`$crate::world`) может потребовать правки.
