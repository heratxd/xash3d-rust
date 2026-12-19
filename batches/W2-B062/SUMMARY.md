# W2-B062 — zone.c → Rust (PASS 1)

Порт одного файла: `xash3d/engine/common/zone.c` (472 строки, DarkPlaces zone
allocator) → `batches/W2-B062/` (package `w2_b062`, edition 2021, zero deps,
`src/lib.rs`, 1759 строк включая 15 тестов).

## Что портировано

* **Пулы (`mempool_t`)**: глобальная цепочка `poolchain` (новые первыми),
  `totalsize` / `realsize` / `lastchecksize`, имя[64] (обрезка до 63 +
  `Q_strncpy`-семантика), sentinel'ы 1/2 (`0xDEADF00D`), filename/fileline
  места создания. `_Mem_AllocPool` → `Zone::alloc_pool`.
* **Блоки (`memheader_t`)**: двусвязный список на пул с вставкой в голову,
  `size`, `pool`, `clump`, filename/fileline аллокации, sentinel1 в
  метаданных + sentinel2-байт `0xDF` в арене сразу после данных.
* **Clump'ы (`memclump_t`)**: `MEMCLUMPSIZE=64000`, `MEMUNIT=8`,
  `MEMBITS=8000`, bitmap `[u32; 250]`, `blocksinuse`, `largestavailable`,
  sentinel'ы `0xABADCAFE`, цепочка пула (новые — в конец, как обход
  `clumpchainpointer` в C).
* **Alloc**: `size<4096` — clumping: `needed=(56+size+4+7)/8` юнитов,
  first-fit поиск свободного прогона (структура цикла как в C, включая
  `endbit=MEMBITS-needed`), при неудаче — обновление `largestavailable`,
  нет подходящего clump'а → новый clump из арены (realsize += 65032).
  `size>=4096` — big-аллокация вне clump'ов (realsize += 56+size+4).
  Данные обнуляются (Q_memset), `size==0` → None (C: NULL).
* **Free**: проверка sentinel1/sentinel2 → unlink → `totalsize-=size`;
  clump: очистка бит, при `blocksinuse==0` unlink clump'а + отравление
  региона `0xBF` + realsize -= clump; иначе `largestavailable =
  MEMBITS-blocksinuse` (как в C). Big: realsize -= header+size+4, отравление.
  Двойное освобождение / несвязная цепочка → ошибка (C: Sys_Error).
* **Realloc**: `size==0` → старый блок; тот же размер → тот же блок; иначе
  alloc + `copy_within(min(old,new))` + free старого (усечение при shrink —
  как в C).
* **EmptyPool / FreePool** (тег-семантика): освобождение всех блоков пула;
  FreePool — unlink из глобальной цепочки до освобождения блоков, слот
  `&mut Option<PoolId>` обнуляется (зеркало `byte**`), None = no-op.
* **Проверки**: `Mem_Check` (три прохода: пулы → заголовки → clump'ы),
  `Mem_CheckHeaderSentinels`, `Mem_IsAllocated[Ext]`, `Mem_CheckFilename`
  (NULL/нет NUL в 128 символах → `"<corrupted>"`).
* **Печать**: `Mem_PrintStats` / `Mem_PrintList(min)` → `String`
  (цветовые `^3/^7` сохранены), `Q_memprint` портирован (`q_memprint`,
  float-семантика `Q_pretifymem(val,2)`: >1Mb→Mb, >1Kb→Kb, иначе bytes).
* **Фрагментация** (`pool_frags` — дополнение, в C отдельной статистики нет):
  число clump'ов/блоков/big-блоков, свободные юниты, число свободных
  прогонов и самый большой прогон по bitmap'ам.

## API (безопасный, основной)

* `Zone::new()` — инстанс аллокатора (арена + пулы + clump'ы + блоки).
* `alloc_pool(name, file, line) -> PoolId`, `create_pool(name)`.
* `try_mem_alloc(pool, size, file, line) -> Result<Option<BlockId>, ZoneError>`
  и паникующая обёртка `mem_alloc` (Sys_Error-семантика); `alloc(pool, size)`.
* `z_malloc(pool, size, file, line) -> Option<Offset>` (Z_Malloc-стиль,
  возвращает смещение данных в арене); макросы `z_malloc!(zone, pool, size)`,
  `z_alloc_pool!(zone, name)` с `file!()/line!()`.
* `try_free_block / mem_free / free(BlockId)`, `try_free_offset / free_offset(Offset)`.
* `try_realloc / realloc` (по BlockId), `try_realloc_offset` (по Offset'ам).
* `try_empty_pool / empty_pool`, `try_mem_free_pool / mem_free_pool(&mut Option<PoolId>)`.
* `is_allocated(pool: Option<PoolId>, block)`, `is_allocated_offset`,
  `mem_is_allocated_ext`, `try_check / check`, `try_check_header_sentinels`.
* Доступ к данным: `block_data / block_data_mut(BlockId)`,
  `data_slice / data_slice_mut(Offset)`, `block_info`, `pool_info`,
  `clump_info`, `data_offset`, `block_size`, `pool_blocks` (голова первой),
  `pool_clumps`, `pools_chain`, `pool_name`, `arena()`, `global_stats()`,
  `print_stats() -> String`, `print_list(min) -> String`.
* Ошибки: `ZoneError` (UnknownPool/Block, NullData, InvalidOffset,
  NotAllocatedOrDoubleFree, TrashedHeader/Clump/PoolSentinel1/2,
  PoolAlreadyFree, InvalidClumpAddress) + `sys_error()` = panic с текстом
  Sys_Error.

## Raw unsafe API (зеркало C)

`mem_alloc_raw(pool,size,file,line) -> *mut u8` (null при size 0),
`mem_free_raw(ptr,file,line)` (null → паника, как `_Mem_Free`),
`mem_realloc_raw(pool,ptr,size,file,line) -> *mut u8`, `raw_offset_of`,
`raw_ptr_at`. Указатели указывают внутрь арены и инвалидируются следующей
аллокацией, расширяющей арену (Vec realloc) — между вызовами хранить
`Offset`, не указатель. Пул сырым указателем не адресуется: только `PoolId`.

## Дизайн / отклонения от C

1. **Арена вместо malloc**: payload'ы, block-байты clump'ов и sentinel2
   живут в owned `Vec<u8>`; C-указатели → `PoolId`/`BlockId`/`ClumpId`/
   `Offset` (usize-индексы/смещения). Метаданные — `Vec<Pool/Clump/Block>`
   с `prev/next`-индексами вместо указателей.
2. **Теги = пулы**: у блока в C нет поля tag, тег — `pool` в заголовке
   (`Z_Malloc` = аллокация в `host.mempool`). Здесь тег — явный `PoolId`;
   освобождение по тегу — `empty_pool`/`mem_free_pool`.
3. **Sys_Error → Result + panic-обёртки**: fallible `try_*` методы не
   паникуют; C-имена-обёртки паникуют с тем же текстом.
4. **Глобальное состояние → инстанс**: `poolchain` в C глобальный; здесь
   `Zone` владеет цепочкой. Глобального синглтона нет.
5. **Freed-регионы не возвращаются арене**: отравляются `0xBF` (как
   `Q_memset(…,0xBF)` перед `free` в C) и остаются в арене — free-list'а
   нет, id пулов/блоков/clump'ов не переиспользуются (записи помечаются
   `live=false`).
6. **Баг оригинала исправлен**: в C `if (largest < j - i) largest = j - i;`
   при `i >= j` всегда ≤ 0, т.е. largest остаётся 0 и подсказка зануляется.
   Здесь считается реальный свободный прогон. На размещение блоков
   (first-fit) не влияет.
7. **`Msg` → `String`**: `print_stats`/`print_list` возвращают строку;
   `print_list` по-прежнему мутирует `lastchecksize`. Дельта в C считается
   беззнаково и печатается как `%li` — здесь знаково (sanity).
8. **Размеры C-структур** для `realsize` зафиксированы по x86_64:
   `HEADER_BYTES=56`, `POOL_BYTES=144`, `CLUMP_BYTES=65032`.
9. Имя пула обрезается по символам (Rust `String`), в C — по байтам
   `Q_strncpy`; для ASCII идентично.

## NEEDS (доработка при интеграции)

* Free-list/переиспользование freed-регионов арены (сейчас арена только
  растёт; clump 64000 байт на каждый новый clump, отравленные регионы не
  переиспользуются) — если память критична, нужен пул регионов или
  `Vec`-на-clump вместо одной арены.
* Интеграция с остальным движком: C-вызывающие места (`Z_Malloc`, макросы
  `Mem_Alloc(pool,size)` из crtlib.h, `host.mempool`) ожидают сырые
  указатели; при встраивании нужен адаптер `mem_alloc_raw` +
  `thread_local`/глобальный `Zone` и политики на время `realloc` арены
  (указатели через аллокации не хранить).
* `Sys_Error` в движке не только паникует: при интеграции panic-обёртки
  заменить на `Host_Error`/longjmp-эквивалент или оставить panic=abort
  в зависимости от политики Rust-порта движка.
* `Mem_PrintList`/`Mem_PrintStats` в C пишут в консоль движка (`Msg`);
  здесь возвращают `String` — вызывающий код должен вывести сам.
* `fileline` в C — `uint` в заголовке/`int` в сигнатурах; здесь `i32`
  (для line!() достаточно; расхождение только при line > i32::MAX).

## Тесты (15, в src/lib.rs)

zeroed payload + sentinel2 + realsize clump'а; first-fit переиспользование
освобождённого фрагмента; порог 4095(clump)/4096(big) + realsize big;
size=0→None и realloc (same/0/grow/shrink/None); double-free и порча
sentinel1/sentinel2/clump/pool (Try_* Err + try_check); Empty/FreePool
тег-семантика и глобальная цепочка; 200 блоков по 1000 байт через несколько
clump'ов; print_list дельта/lastchecksize + print_stats; check_filename;
q_memprint; обрезка имени пула до 63; offset API + макросы; raw roundtrip
(alloc/write/realloc/free, null realloc); panic double-free; unknown pool.
