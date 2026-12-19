# W2-B044 — dedicated.c → Rust (PASS, fix pass)

Источник: `xash3d/engine/common/dedicated.c` (732 строки, целиком под
`#ifdef XASH_DEDICATED`).
Крейт: `batches/W2-B044/` (`w2_b044`, edition 2021, zero deps:
`src/lib.rs` 1321 строка + `tests/api.rs` 590 строк).
Проверка: `cargo clean && cargo test` — **23 passed, 0 failed**
(0 unit-тестов в lib, 23 в `tests/api.rs`, 0 doc-тестов), GREEN.

## Что портировано

- `svc_strings[256]`: 64 ненулевых имени (`svc_bad`..`svc_unused63`),
  остальное `None` (аналог C `NULL`); `svc_string_name()` — `None` вне 0..64.
- Статус-предикаты dedicated: `CL_IsInGame() == TRUE`, остальные
  (`CL_Active`, `CL_IsInMenu`, `CL_IsInConsole`, `CL_IsIntermission`,
  `CL_IsPlaybackDemo`, `CL_DisableVisibility`, `CL_IsBackgroundDemo`,
  `CL_IsBackgroundMap`) — `FALSE`; снимок `DedicatedStatus` + `to_line()`.
- No-op заглушки дословно как в C: блок dedicated.c:135-294
  (`Con_Print`, `CL_Init`, `Key_Init`, sound/draw/decals/crash-стабы и т.п.,
  константные возвраты `0`/`FALSE`/`NULL` сохранены), draw-заглушки
  (`pfnDraw*`, dedicated.c:495-508) и хвостовые (`R_FindTexFilter`,
  `CL_Crashed`, `CL_WarnLostSplitPacket`). Вариадики `Con_NPrintf`/
  `Con_NXPrintf` потеряны (только фиксированные аргументы).
- `Host_InputFrame() -> Cbuf_Execute()`: делегировано в трейт
  `CommandBufferSink`. ВАЖНО: stdin-цикла в самом `dedicated.c` нет
  (чтение терминала — платформенный слой движка), поэтому шов сделан
  трейтами `InputLinesSource` / `PrintSink` / `CommandSink` +
  `VecInputSource`/`VecPrintSink`/`NullPrintSink`/`NoopCommandBuffer`;
  `DedicatedFrontEnd` (построчный цикл + статус-строка) — тонкий клей
  поверх них, не дословный порт отсутствующего кода.
- `BoundPoly` / `SubdividePolygon_r` / `GL_SubdivideSurface`
  (dedicated.c:309-493): рекурсивное разрезание warp-поверхностей по
  границам, кратным `SUBDIVIDE_SIZE=64`, с запасом 8; на терминале —
  `glpoly_t` с центроидом в `verts[0]` (owned `Vec`, голова списка =
  `polys[0]`). C-`Host_Error` про too-many-verts стал возвращаемым
  `SubdivideError::TooManyVerts` (абортить решает интегратор).
- Studio (dedicated.c:510-635): `R_StudioLoadHeader` (проверка
  `STUDIO_VERSION=10`, ошибка значением `StudioLoadError`),
  `R_StudioBodyVariations` (произведение `nummodels` по bodypart),
  `Mod_LoadStudioModel` / `Mod_UnloadStudioModel`. Квирки C сохранены:
  приёмник — `loadmodel`, а не `mod` (параметр `mod` — только имя для
  ошибки); `mempool`/`type=mod_studio` выставляются ДО проверки
  заголовка и остаются при ошибке; static-хак (1 seqgroup/1 seq/1 bone,
  `numframes` ∈ {1,30} → `STUDIO_STATIC` в копии seqdesc); `loaded`
  сначала `false`, в конце `true`.
- Sprite (dedicated.c:637-717): `Mod_LoadSpriteModel` /
  `Mod_UnloadSpriteModel`. Квирки сохранены: `type=mod_sprite` ДО
  проверок ident/version; кадры не грузятся, в конце загрузки
  `psprite->numframes = 0`, а `mod->numframes` остаётся из заголовка;
  bounds делятся целочисленно (см. fix ниже).

## Fix pass (E0308 из центрального лога)

В `Mod_LoadSpriteModel` (`src/lib.rs:1276-1281`) поля `model.mins/maxs`
— `f32` (`vec3_t`), а `bounds0`/`bounds1` — `c_int`. В C
`dedicated.c:682-685` выполняется целочисленное деление
`LittleLong(pin.bounds[i]) / 2` с неявным int→float преобразованием
при присваивании. Минимальный фикс без изменения семантики — каст
после целочисленного деления на всех шести присваиваниях:

```rust
model.mins[0] = (-bounds0 / 2) as f32;
model.mins[1] = (-bounds0 / 2) as f32;
model.maxs[0] = (bounds0 / 2) as f32;
model.maxs[1] = (bounds0 / 2) as f32;
model.mins[2] = (-bounds1 / 2) as f32;
model.maxs[2] = (bounds1 / 2) as f32;
```

Семантика C сохранена в точности: сначала int-деление (усечение для
нечётных bounds), потом конверсия в `f32` — НЕ `bounds as f32 / 2.0`.
Тесты семантику не меняли (проверяют в т.ч. `bounds=100/50` →
`±50.0`/`±25.0`).

## Dedup-типы (локально, под теми же именами — интегратору смержить)

`qboolean` (repr(C)-enum, 4 байта) + `FALSE`/`TRUE`, `byte`, `vec_t`,
`vec3_t`, `fs_offset_t` (= `c_long`), `modtype_t`, `Model`/`model_t`,
`msurface_t`, `glpoly_t`, `mtexinfo_t`/`texture_t`, `mvertex_t`,
`medge_t`, `world_static_t` (макросы `LM_SAMPLE_SIZE`/`BLOCK_SIZE`),
`studiohdr_t` (244 Б), `mstudiobodyparts_t` (76 Б), `mstudioseqdesc_t`
(176 Б), `dsprite_t` (40 Б), `msprite_t` (28 Б, без `frames[1]`);
opaque `soundlist_t`/`decallist_s`/`con_nprint_s`/`imgfilter_t`;
`RadiusFromBounds` (из `mathlib.c`).

## Отступления от C (безопасность Rust)

- Fatal `Host_Error` при too-many-verts → `SubdivideError`.
- `R_StudioLoadHeader`/`Mod_LoadSpriteModel`: плохие заголовки —
  возвращаемые `StudioLoadError`/`SpriteLoadError` вместо `NULL`/fatal;
  короткие буферы проверяются на длину вместо UB.
- Variadic `Con_NPrintf`/`Con_NXPrintf` — без `...`-аргументов.

## Тесты (tests/api.rs, 23 шт.)

svc_strings/status-предикаты; константные возвраты всех заглушек;
`Host_InputFrame` → `Cbuf_Execute`, `parse_console_line`, front-end
цикл и статус; `BoundPoly`, `SubdividePolygon_r` (малый квад /
TURB / большой квад с разрезанием / too-many ошибка),
`GL_SubdivideSurface` из рёбер; layout заголовков (sizeof/offsetof);
`RadiusFromBounds`; studio (версия, variations, happy+static-хак,
ошибка с сохранением type/mempool, unload-гейты); sprite (happy с
bounds ±50/±25 и `psprite.numframes==0`, wrong id/version с квирком
type, truncated, unload-гейты).
