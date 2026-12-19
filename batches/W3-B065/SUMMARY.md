# W3-B065 — `xash3d/engine/common/soundlib/libmpg/reader.c` + `reader.h` → Rust (FIX PASS)

Источник: `xash3d/engine/common/soundlib/libmpg/reader.c` (895 строк) + `reader.h` (131 строка). Пакет `w3_b065` в `batches/W3-B065/`, один `src/lib.rs`. Тронута только эта папка (+ лог в `BATCH_TEST_REPORT2.md`).

## FIX PASS: было 16 passed / 5 failed → стало 21 / 0

Падавшие тесты (центральный прогон):

- `bc_add_give_across_buffers` — `chain_buffers().len()`: left 1, right 3.
- `bc_forget_shifts_fileoff_and_pools` — `fileoff`: left 0, right 4.
- `feed_forget_compacts` — `fileoff`: left 0, right 4.
- `nonseekable_seekbuffer_switches_to_buffered` — `fileoff`: left 0, right 50.
- `seek_frame_with_hooks` — `tell()`: left 12, right 8.

### Суд по C (реализация не виновата, чинил тесты; прод-код не тронут)

Все пять функций в Rust дословно повторяют C, расходились ожидания тестов:

- `bc_append`/`bc_alloc` (`reader.c:74-91,160-178`): пустой пул → `buffy_new(size, bufblock)`, т.е. `realsize = max(size, bufblock)`; из пула буфер берётся как есть, size — только хинт. Поэтому голый `bc_add(10)` при `bufblock=4` — **один** 10-байтный buffy, а не цепочка 4+4+2 (это же подтверждает проходящий `bc_append_rejects_nonpositive`: `append(8)` → `realsize=8`). Фикс сетапа: `b.reset()` (= C `bc_reset`→`bc_fill_pool`) предзаполняет пул 4-байтными buffy — дальше все исходные ассерты как были.
- `bc_forget` (`reader.c:302-323`): сносит только buffy, **целиком** лежащие ниже `pos` (`pos >= b->size`), но `firstpos = pos` ставит безусловно. Частично пройденный buffy не режется. Отсюда `bc_forget…`: сетап как выше (пул из одного 4-байтного buffy); `feed_forget_compacts`: `bc_poolsize` по `reader.h` только записывает параметры — в пуле остаются `feed_init`-овские 5×4096, поэтому сделан `cleanup()` + `fill_pool()` (= C `bc_cleanup`+`bc_fill_pool`) и пул реально стал 2×4.
- `nonseekable_seekbuffer…`: `buffered_fullread` (`reader.c:409-447`) тянет один 4096-байтный чанк одним buffy; при `pos=50` forget ничего не сносит (`fileoff=0`, `firstpos=50`). Тест переписан под C-к quirк + доведён до настоящего дропа: `skip` до 4096 → forget сносит buffy (`fileoff=4096`, пул 1) → остаток читается корректно.
- `seek_frame_with_hooks`: `stream_seek_frame` (`reader.c:542-583`) ставит `num = preframe-1`, цикл `while (num < newframe) read_frame`; `read_frame` (`parse.c:1008`) делает `num++ // 0 for first frame`. При `preframe=0, newframe=2` читаются фреймы 0,1,2 — 3×4 байта, `tell()=12`. Исправлено ожидание 8→12 с комментом.

## Проверка

- До фикса (воспроизведено локально): `16 passed; 5 failed` — совпало с центральным.
- После фикса: `cargo test` — **21 passed; 0 failed; 0 ignored** (+ 0 doc-tests), GREEN. Изменены только `#[cfg(test)]`-модули в `src/lib.rs`.

## NEEDS (без изменений, как было)

- `open_stream(fr, path, fd)` в C только объявлен в `reader.h`; путь реконструирован, borrowed-fd ветка в Rust не предлагается.
- `feed_forget` в C только объявлен; реализован как `buffered_forget` (vtable forget feed/buf-stream).
- `stream_seek_frame` без хуков (`frame_index_find`/`read_frame` из frame.c/parse.c) — заглушка `MPG123_ERR`; полная логика — в `seek_frame_with` с замыканиями.
- Кастомные C function pointers → трейт `HandleIo` / `Box<dyn ReadSeek>`; `-2` от alloc-failure не воспроизводится (Rust аллоцирует с абортом).
