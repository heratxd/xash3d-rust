# W3-B091 — loader/mmap_anon.c + mmap_anon.h

Порт: `/home/heratxd/dev/xash3drust/xash3d/loader/mmap_anon.c` (84 строки) + `mmap_anon.h` (26 строк) → `w3_b091`, edition 2021, zero deps. PASS 1: только файлы. REALIZATION (W3-B091): реальный Linux-бэкенд через `extern "C"` FFI в libc, `cargo test` GREEN (13 passed, `/tmp/opencode/real-w3b091/test.log`).

## API done

- `mmap_anon_with<B: MmapBackend>(backend, style, consts, addr, len, prot, flags, offset) -> *mut c_void` (unsafe) — вся логика оригинала по-настоящему: `flags = (flags & ~MAP_SHARED) | MAP_PRIVATE`, BSD-ветка `mmap(..., flags|MAP_ANONYMOUS, -1, offset)`, SysV-ветка `open("/dev/zero", O_RDWR)` → при `fd < 0` `perror(...)` + `return NULL` (не `MAP_FAILED`), иначе `mmap(..., fd, ...)` + безусловный `close(fd)`.
- Pure flags-логика: `force_private_flags`, `with_anonymous_flag`, `prepare_flags` (private всегда; anonymous только в BSD-стиле).
- Pure size/align: `align_up_checked` (checked, `align==0`/overflow → `None`), `is_aligned`, `offset_is_page_aligned`, `len_is_mappable` (`len > 0`). В `mmap_anon_with` намеренно не enforce-ятся — как в C, проброс ядру/`MAP_FAILED`.
- Типы/константы: `OffT`/`Prot`/`MmapFlags`/`MmapPtr` (dedup, помечены), `MmapConsts { shared, private, anonymous }` + `MmapConsts::linux()` (0x01/0x02/0x20) и `LINUX_MAP_*`, `AnonStyle::{AnonymousFlag, DevZero}` + `from_has_map_anonymous`, `DEV_ZERO_PATH`, `OPEN_DEV_ZERO_ERROR_PREFIX` (точный C-стринг), `PAGE_SIZE_DEFAULT = 4096` (dedup), `map_failed()`/`is_map_failed()` (`(void*)-1`).
- Тесты (12, в `src/lib.rs`): нормализация flags на фейковых константах, BSD-ветка (один вызов, flags 0x821), SysV happy-path (open→map→close, fd=7), SysV open-fail (perror-строка дословно, `NULL`, нет map/close), SysV map-fail (close всё равно), сентинел `MAP_FAILED`, align-математика/overflow/предикаты.

## REALIZATION — реальный Linux-бэкенд (все 6 заглушек убраны)

- `LinuxMmapBackend` (`#[cfg(unix)]`, без крейта `libc`): `extern "C"` FFI `mmap`/`munmap`/`mprotect`/`open`(variadic)/`close`/`perror`/`sysconf` с `#[link_name]`. Реализует все 5 методов трейта по-настоящему: BSD — `mmap(addr,len,prot,flags,-1,offset)`, SysV — `open("/dev/zero", O_RDWR)` → `mmap(...,fd,...)` → `close(fd)`, `perror` через `CString`. Плюс inherent `munmap`/`mprotect`/`page_size`.
- Трейт `MmapBackend`: дефолтов больше нет, все 5 методов обязательные (сигнатуры сохранены); `StubMmapBackend` сохранён по имени, методы — явный `panic!`. Мок-тесты не тронуты.
- `mmap_anon` (C-сигнатура): на Linux = `mmap_anon_with(LinuxMmapBackend, AnonymousFlag, MmapConsts::linux(), …)` — force-private + BSD-семантика `mmap(NULL,size,PROT_READ|PROT_WRITE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0)`; вне Linux/unix — `MAP_FAILED` вместо паники.
- `page_size()`: `sysconf(_SC_PAGESIZE=30)` FFI на Linux, `<=0`/не-unix → фолбэк `PAGE_SIZE_DEFAULT=4096` (как C). Новые константы: `PROT_READ/WRITE/EXEC`, `LINUX_O_RDWR`, `LINUX_SC_PAGESIZE` (сверены с системными хидерами/gcc).
- Тест: +1 реальный `real_mmap_mprotect_munmap_smoke` (`#[cfg(unix)]`): mmap с `MAP_SHARED` на входе (force-private) → запись/нулевая страница → `mprotect(PROT_READ)` → `munmap`, все rc=0. SysV-ветка дополнительно проверена разовым example-прогоном (open/mmap-fd/close по-настоящему, `page_size=4096`), файл после проверки удалён.

## NEEDS (осталось интегратору)

- Dedup-кандидаты (помечены в коде `integrator: dedup`): `off_t`/`Prot`/`flags`/`void*` → libc-типы мейн-крейта; `MAP_*`/`PROT_*`/`PAGE_SIZE` → платформенный слой мейн-крейта.
- Ветка «нет `MAP_SHARED`/`MAP_PRIVATE`»: в C нормализация тогда пропускается; порт всегда передаёт константы — если платформа их не даёт, интегратор задаёт `shared == private` (no-op) либо вводит отдельный стиль.
- Не-Linux unix: `LinuxMmapBackend` компилируется, но `mmap_anon` (свободная функция) там возвращает `MAP_FAILED` — интегратор подставляет свои `MmapConsts`/`AnonStyle` через `mmap_anon_with`.
