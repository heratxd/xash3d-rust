# W2-B053 — engine/common/mod_studio.c (1290 строк C)

## Найденное состояние (до фикса)
- `src/lib.rs` уже был полный PASS1-порт: 2931 строка, ~102 КБ, не огрызок.
  SUMMARY.md отсутствовал (предыдущая попытка оставила только код).
- `cargo test` падал с 2 ошибками компиляции, 0 тестов запускалось:
  1. `E0506` в `swap_i16_range` (бывшая строка 2351): `buf[off]=b[1]` при живом borrowed `b = slice_at(buf, off, 2)?`.
  2. `argument never used` в `seqgroup_file_path`: формат `"{}/{}{}.mdl"` на 4 аргумента (не хватало одного `{}`) — тот же проход, без этого не компилируется.

## Что сделано (минимальный фикс, PASS1 переписывать не потребовалось)
- `swap_i16_range`: как в соседнем `swap_i32_range` — скопировать байты в локальный `tmp` и `copy_from_slice`, borrowed-срез после этого не держится.
- Формат пути seqgroup: `"{}/{}{}{}.mdl"` (соответствует C `"%s/%s%i%i.mdl"`).

## Что внутри порта
- ByteSource-трейт `ByteSource::load_file` вместо FS/env движка; локальные dedup-типы (Plane, ClipNode, Hull, EntState, HullOptions).
- LE-парсеры byte-exact: header, seqhdr, bone, bonecontroller, hitbox, seqgroup, pivot, seqdesc, attachment, bodypart, texture, submodel, mesh, anim offsets; `StudioModel::parse_with_name`, seqgroup-кэш `anim_location`, подмодели/pivots.
- Чистая логика: CalcBoneAdj/Quaternion/Position/Rotations, EstimateFrame, SlerpBones, SetupBones (`StudioContext`), hull'ы хитбоксов, кэш студийных расчётов, ComputeBounds/GetStudioBounds, BE-swap (`studio_big_endian_bytes`, `StudioModel::big_endian`), blending API (builtin).
- Математика dedup-копиями: bound, angle_quaternion, quaternion_slerp, vector_angles, Matrix3x4*.

## NEEDS / стабы (todo!)
- `ServerStudioApi::new` — `todo!`: engine-колбэки Mod_Calloc/Mod_CacheCheck/Mod_LoadCacheFile/Mod_Extradata (dedup с model-cache при интеграции).
- `init_studio_api` — `todo!`: Com_GetProcAddress(Server_GetBlendingInterface) + регистрация gStudioAPI (game dll glue).
- GL/render-части оригинала в этом файле нет; рендер-сторона студии — за пределами mod_studio.c.

## Проверка
- `cargo test`: **11 passed; 0 failed** (+ 0 doc-tests). Тесты: parse_header_and_tables, calc_adj_and_position, slerp_and_quaternion, estimate_frame_looping_and_clamp, setup_bones_identity, hull_init_and_planes, compute_bounds_from_verts, seqgroup_path_and_anim_location, attach_and_bone_position_guards, big_endian_swaps_header, bad_ident_rejected.
- Осталось 3 старых warning (unused_parens x2 в vector_angles, unused_mut в parse_header) — компиляцию/тесты не ломают, в рамках минимального фикса не трогал.

## REALIZATION (W2-B053, доведён до конца)

До: 2 стаба (`ServerStudioApi::new`, `init_studio_api`, раздел NEEDS выше устарел) + упоминание в doc-комментарии файла. После: стабов 0 (`grep 'todo!' src/lib.rs` — пусто), сигнатуры `ServerStudioApi::new/Default`, `init_studio_api() -> BlendingInterface`, `reset_studio_api()`, поля `version` у обеих структур и все 11 старых тестов сохранены.

- `CacheUser` (dedup `cache_user_t`, com_model.h) + реальные тела по `engine/common/model.c`: `mod_calloc` (number<=0/size==0 -> None, иначе нулевой блок number*size), `mod_cache_check` (пустой блок -> None), `mod_load_cache_file` + `normalize_cache_path` (дословно C: срезать `!`, `\`->`/`, lowercase; неудача не трогает `data`), `mod_extradata` (студийная модель -> `&model.data`). У owned-`Vec` нет эвикции мемпула, поэтому Cache_Check отдаёт данные, пока блок непуст.
- `ServerStudioApi` — таблица fn-указателей `gStudioAPI` (`Mem_Calloc`/`Cache_Check`/`LoadCacheFile`/`Mod_Extradata`, алиасы `ModCallocFn`/`CacheCheckFn`/`LoadCacheFileFn`/`ModExtradataFn`); `new()` присваивает прямые указатели на реализации этого крейта, методы `calloc/cache_check/load_cache_file/extradata` зовут через таблицу.
- `FsByteSource` — конкретная реализация `ByteSource` на `std::fs::read(root.join(path))` (C: `FS_LoadFile`), ошибка -> `StudioError::LoadFailed`.
- `init_studio_api` — как C, но без dlopen: `Com_GetProcAddress` заменён прямым fn-указателем `server_get_blending_interface` (`ServerBlendingInterfaceFn`); хендшейк проверяет версию и неизменность таблицы (подменённый указатель -> отказ), при отказе — откат к `BUILTIN_BLENDING_INTERFACE`. Builtin-setup вынесен в fn-указатель `BUILTIN_STUDIO_SETUP_BONES` (`sv_studio_setup_bones` -> `StudioContext::setup_bones`).
- Проверка: `CARGO_TARGET_DIR=/tmp/opencode/real-w2b053 cargo test` — **14 passed; 0 failed** (11 старых + 3 новых: `server_studio_api_table_and_cache_ops`, `fs_byte_source_reads_real_file` — реальный temp-файл через std::fs, `init_and_reset_studio_api` — хендшейк/отказ/builtin-fn). Осталось ровно те же 3 дореализационных warning.
- Независимая перепроверка (W2-B053 cleanup): `grep 'todo!|panic!|unimplemented!' src/lib.rs` — пусто; `CARGO_TARGET_DIR=/tmp/opencode/real-w2b053c cargo test` — **14 passed; 0 failed** (exit 0). До: 2 `todo!` на диске при старте проверки; после: 0.
