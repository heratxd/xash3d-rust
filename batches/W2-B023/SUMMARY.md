# W2-B023 — `xash3d/engine/client/cl_remap.c` (361 строка) → Rust (crate `w2_b023`)

Трогалась только `batches/W2-B023/`. Crate: `Cargo.toml` (package `w2_b023`, edition 2021, **0 зависимостей**),
`src/lib.rs`, `tests/api.rs`. `#![forbid(unsafe_code)]`.

## API портировано (REAL)

### Таблица ремапов (ядро файла)
- `RemapTable` — `clgame.remap_info[]` + `maxEntities`: слоты `0..=max_entities`, viewent = слот `max_entities` (`maxRemapInfos`).
- `RemapTable::slot_index` / `get_for_entity` / `get_for_entity_mut` / `get_slot` — `CL_GetRemapInfoForEntity` (NULL → `None`, viewent → `maxEntities`, иначе `curstate.number`; вне диапазона → `None` вместо UB).
- `alloc_remap_info` — `CL_AllocRemapInfo`: не-студийная модель / нет модели → освободить; `numtextures <= 0` → освободить; `phdr == NULL` → `MissedHeader`, существующая инфа **сохраняется**; иначе пересоздание при `!cmp || model_id != current` (с сохранённым short-circuit: `cmp` ложна при отсутствующей копии, поэтому доступ к модели безопасен), копия всех `mstudiotexture_t`, дублирование только `STUDIO_NF_COLORMAP`. Исходы: `AllocOutcome::{FreedNonStudio, FreedNoTextures, MissedHeader, Unchanged, Created}`.
- `update_remap_info` — `CL_UpdateRemapInfo`: нет инфы → `NoInfo`; кэшированные `short`-цвета равны запрошенным → `Unchanged`; иначе `CL_UpdateTexture` по всем колормапам и обновление кэша. Исходы: `UpdateOutcome::{NoInfo, Unchanged, Updated}`.
- `free_remap_info` / `RemapTable::free_slot` / `free_for_entity` / `clear_all_remaps` — `CL_FreeRemapInfo` / `CL_ClearAllRemaps` (освобождаются только колормап-копии).
- `cmp_studio_textures(numtexs, p1, p2)` — `CL_CmpStudioTextures`: NULL-списки → `false`; записи с флагом в **p1** пропускаются (асимметрия оригинала сохранена); короткие списки → `false` вместо OOB.

### Текстуры и палитра
- `duplicate_texture` — `CL_DuplicateTexture`: имя `#<entity>_<glt->name без '#'>`, загрузка с `TF_FORCE_COLOR`, тег `TexRemap`, новый индекс пишется в копию.
- `update_texture` — `CL_UpdateTexture`: имя оригинала `#<model-base>/<tex-base>.mdl` (`FS_StripExtension` + `FS_FileBase`, портированы как `strip_extension`/`file_base`), `GL_FindTexture == 0` → `NotFound`, повторная загрузка в тот же слот, проверка равенства индекса.
- `create_raw_texture_from_pixels` + `RawTexture` + `raw_texture_size` — `CL_CreateRawTextureFromPixels`: заголовок `#raw_remap_image.mdl` / `STUDIO_NF_COLORMAP` / `index=0` (статичный `pin.index` в C не выставляется), размер `80 + w*h + 768`, `to_bytes()` в C-раскладке (LE-поля).
- `palette_hue_replace` — построчный порт `Image_PaletteHueReplace` (`img_utils.c`): hue = `newHue*360/255`, сохранение value/saturation, пропуск чёрного (`maxcol==0`), диапазоны верха `[anim_min, anim_max]` и низа `[anim_max+1, anim_total]`.

### Константы (dedup)
`STUDIO_NF_COLORMAP=0x0008`, `TF_FORCE_COLOR=1<<17`, `TexType` (`texType_t`, `TexRemap=11`), `RAW_REMAP_IMAGE_NAME`, `PALETTE_SIZE=768`.

## Типы dedup (минимальные, под замену настоящими при слиянии батчей)
- `MStudioTexture` — `mstudiotexture_t` (`#[repr(C)]`, 80 байт, `name[64]` с `name_str`/`set_name`).
- `Texture` — обрезанный `texture_t`: `width/height`, `gl_texturenum`, `anim_min/anim_max/anim_total`, `pixels`, `palette[768]`.
- `StudioModel` — срез `model_t`: `id` (вместо указателя в `info->model`), `is_studio` (`mod_studio`), `name`, `textures`.
- `EntityRef` — срез `cl_entity_t`: `number` + `is_viewent` (указатель `&clgame.viewent`).
- `RemapInfo` — `remap_info_t`: `Vec<MStudioTexture>` вместо блока `sizeof(remap_info_t)+N*sizeof(...)`, цвета `i16`, `model_id`.
- Трейт `RemapBackend` вместо движка: `texture_name` (`R_GetTexture`), `find_texture` (`GL_FindTexture`), `load_texture` (`GL_LoadTexture`), `load_image_ok` (`FS_LoadImage != NULL`), `load_texture_internal`, `set_texture_type`, `free_texture`.

## STUB / не портировано
- `Image_SetMDLPointer` (глобальный указатель imagelib на пиксели) — нет эквивалента: пиксели едут внутри `RawTexture`.
- Статичный `pin` — имя выставляется всегда (в C один раз, но никогда не меняется).
- `XASH_DEDICATED`-гард, `RI.currententity/currentmodel`, `clgame.*`, `Mem_Alloc/Free`, `MsgDev` — заменены параметрами/трейтом; dedicated-сборке тут просто нечего делать.

## Отклонения от C (безопасность, на валидных данных результат тот же)
- C мутирует исходную палитру и восстанавливает из бэкапа (а на пути `FS_LoadImage`-фейла в `CL_UpdateTexture` — **не** восстанавливает, утечка мутации). Порт работает на копии в `RawTexture`, исходник не тронут.
- `ASSERT(tx != NULL)` / `ASSERT(index == ptexture->index)` → `RemapError::{TextureNotFound, TextureNameNotFound, LoadImageFailed, IndexMismatch}`.
- Ошибка `update_texture` прерывает `update_remap_info` до записи кэша цветов (C: лог, цикл продолжается, цвета записываются).
- Индексы палитры клипятся к `0..=255`, номера сущностей вне таблицы → `None`.
- `clear_all_remaps` не освобождает сам массив слотов (таблица переиспользуема).

## NEEDS
- При слиянии заменить dedup-типы и `RemapBackend` настоящими `mstudiotexture_t`/`texture_t`/`model_t`/`cl_entity_t` и GL/FS-обвязкой движка; подать `RI.currententity->curstate.number` для viewent вместо переданного `entity_number`.
- Если нужен байт-в-байт аплоад в imagelib — добавить `Image_SetMDLPointer`-эквивалент и парсинг `RawTexture` в `rgbdata_t` в GL-батче.

## Тесты
`cargo test`: **27 passed, 0 failed** (0 unit, 27 интеграционных в `tests/api.rs`, 0 doc).
Покрыто: cmp (NULL, пропуск колормапов, асимметрия флага, неравенство, короткий список), слоты (viewent, границы, NULL), hue-replace (красный→зелёный/синий, чёрный пропуск, серый), raw-текстура (шапка/размер/диапазоны/нетронутый исходник), duplicate (имя `#N_...`, `TF_FORCE_COLOR`, `TEX_REMAP`), alloc-переходы (create/unchanged/смена модели/смена plain-индекса/не-студия/без текстур/нет шапки), update (not-found, load-image fail, index mismatch, кэш цветов), free/clear (только колормапы), `file_base`/`strip_extension`.
