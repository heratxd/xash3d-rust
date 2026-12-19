# W3-B086 — loader/ext.c (593) + ext.h (19)

Порт: `xash3d/loader/ext.c` + `ext.h` → crate `w3_b086`, edition 2021, zero deps, всё в `src/lib.rs`.

## Реализовано (pure logic, реально работает)

- Отладка-стабы: `dbg_header_err/warn/fixme/trace` → 0; `dbg_vprintf` → 0; `ldr__vprintf`/`__vprintf` (ext.h) — `print!` + 0.
- Куча/last-error: `GetProcessHeap` (=1), `GetLastError`/`SetLastError` (AtomicU32, C `static int last_error`).
- Строки (safe-ядра + unsafe C-обёртки): `lstrcmpiA`/`lstrcmpi_a`, `lstrcpynA`/`lstrcpyn_a` (strncpy с NUL-padding), `lstrlenA`/`lstrlen_a`, `lstrlenW`/`lstrlen_w`, `lstrcpynWtoA`/`lstrcpyn_w_to_a` (NUL копируется, break после), `wcsnicmp` (+`wcsnicmp_ptr`; ASCII-fold младшего байта, проверка `0xff00`), `IsBadReadPtr`.
- Копии строк: ядра `heap_strdup_a_core`, `heap_strdup_a_to_w_core`, `heap_strdup_w_to_a_core` (знаковое расширение `char` сохранено); `*_os`-указательные варианты через trait.
- Конверсии: `wide_char_to_multi_byte`/`WideCharToMultiByte`, `multi_byte_to_wide_char`/`MultiByteToWideChar` (srclen=-1 с включённым NUL, destlen=0 → srclen без записи в used_defch, усечение/знаковое расширение).
- `FILE_dommap`/`FILE_munmap`: полная логика с fallback (ENOEXEC/EINVAL → anon-reserve + `read` + `lseek`-восстановление + `mprotect`; запрет фейка shared-write) в `file_dommap_os`; `file_mapping_prot`.
- Реестры: `ExtState` (fm/vm как Vec head→tail) — `create_file_mapping_a_os`, `unmap_view_of_file_os` (сохранён C-баг: ищет только хвост, возвращает результат munmap), `open_file_mapping_a` (хвост→голова, strcmp), `virtual_alloc_os` (чистый `virtual_alloc_adjust`: 64K/page выравнивания, min 0x10000, проверки перекрытий, commit-into-reserved без смены state, wrong-address → munmap+errno=EINVAL), `virtual_free_os` (0 при успехе, -1 если не найдено). Свободные C-обёртки на thread_local-состоянии: `CreateFileMappingA`, `UnmapViewOfFile`, `OpenFileMappingA`, `VirtualAlloc`, `VirtualFree`.

## REALIZATION (W3-B086 pass): LinuxOs поверх libc, паники-заглушки убраны

- Трейт `Win32ExtOs` — форма та же; дефолты больше не паники, а ошибок-возвращающие заглушки (heap_alloc→null, mmap/mmap_anon→`MAP_FAILED`, read/munmap/mprotect/lseek→-1, page_size→4096, last_errno→0, heap_free/set_errno→no-op). `UnimplementedOs` (пустой impl) = эта заглушка, без паник на любой платформе.
- `#[cfg(unix)] pub struct LinuxOs` — настоящая реализация extern "C" libc без внешних крейтов: malloc/calloc (zero)/free, read, mmap (файловый) / mmap_anon (`flags|MAP_ANONYMOUS(0x20)`, fd=-1), munmap, mprotect, lseek, getpagesize→sysconf(_SC_PAGESIZE=30)→4096, errno через `__errno_location` (чтение/запись TLS). `off_t` типизирован по ширине указателя (i64/32-bit i32), `sysconf`→isize. Inherent-хелперы вне трейта: `heap_realloc` (realloc) и `pread` — в C-контракте HeapAlloc/FILE_dommap их не было (malloc/calloc; lseek+read), форма трейта сохранена.
- Свободные C-обёртки без OS-параметра (`HeapAlloc`, `HeapFree`, `ReadFile`, `HEAP_strdup*`, `FILE_dommap`, `FILE_munmap`, `CreateFileMappingA`, `UnmapViewOfFile`, `VirtualAlloc`, `VirtualFree`) идут через `default_ext_os()`: unix→`LinuxOs` (реальные сисколы), non-unix→`UnimplementedOs` (ошибки, не паники). `*_os`-варианты и `ExtState::*_os` принимают любой `&impl Win32ExtOs` (моки FakeOs в тестах — как раньше).
- Проверка: `cargo test` — 19 passed (12 старых моковых + 7 новых: stub-без-паник, linux heap alloc/zero/realloc/free, mmap_anon/mprotect/munmap+mprotect, errno roundtrip+EBADF, lseek/read/pread/mmap файла, свободные обёртки HeapAlloc/HEAP_strdupA/VirtualAlloc/Free против настоящих сисколов, ReadFile+CreateFileMappingA/UnmapViewOfFile на реальном файле). Дополнительно: `cargo check --target i686-unknown-linux-gnu|aarch64-linux-android` чисто; clippy exit 0 (23 старых warning missing_safety_doc и т.п. — не error).

## NEEDS (dedup / интеграция)

- Типы dedup (локально минимальные): `DWORD, UINT, INT, WIN_BOOL, HANDLE, LPVOID, LPCVOID, LPSTR, LPCSTR, WCHAR, LPWSTR, LPCWSTR, LPDWORD, SIZE_T, LPSECURITY_ATTRIBUTES, LPOVERLAPPED`; константы dedup: `PAGE_*`, `MEM_COMMIT/RESERVE`, `HEAP_ZERO_MEMORY`, `PROT_*`, `MAP_*`, `SEEK_*`, `ENOEXEC/EINVAL` — свести с windef/winbase-портами при интеграции.
- Интеграция `Win32ExtOs`: Linux-реализация готова (`LinuxOs`, см. REALIZATION выше); при слиянии с windef/winbase-портами оставить один OS-слой на батч и прокинуть его в `*_os`-варианты/`ExtState` там, где нужен не-дефолтный OS.
- Отклонения от C (безопасность): null-указатели в строковых функциях в guard-ветках дают 0/null вместо краша; safe-ядра клампят длины слайсов; `VirtAlloc.mapping_size` — `usize` вместо C `int`; адреса в `VirtualAlloc` — `usize` вместо 32-битного `(unsigned)` каста оригинала (loader был 32-битным).
- `ext.h` объявляет `__vprintf`, в .c определена `ldr__vprintf` — в порту обе ведут в одну функцию.
- `dbg_vprintf` принимает `std::fmt::Arguments` вместо `va_list`; `ldr__vprintf` — вместо `(format, ...)` (C-variadic в Rust не выразим).
