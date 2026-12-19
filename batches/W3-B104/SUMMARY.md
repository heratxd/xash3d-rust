# W3-B104 — xash3d/loader/wine/heap.h

Порт одного заголовка (56 строк) в Rust, без зависимостей (ZERO deps).

## API

- Dedup-типы из `wine/windef.h`/`winbase.h` (локальные, помечены `dedup` в коде):
  `CHAR=c_char`, `WCHAR=u16`, `WORD=u16`, `UINT=u32`, `WIN_BOOL=i32`,
  `DWORD=u32`, `HANDLE=*mut c_void` (STRICT-форма `void*`; без STRICT в C это
  `UINT` — см. NEEDS), `LPVOID=*mut c_void`, `LPCVOID=*const c_void`,
  `LPSTR/LPCSTR`, `LPWSTR/LPCWSTR`, `SEGPTR=DWORD`.
- `hiword(l: DWORD) -> WORD` — C `#define HIWORD(l) ((WORD)((DWORD)(l) >> 16))`
  (dedup, windef.h); `hiword_ptr(ptr)` — тот же каст указателя к DWORD для
  SEGPTR-веток.
- Extern-глобалы (блок `unsafe extern "C"`, `static mut`):
  `SystemHeap: HANDLE`, `SegptrHeap: HANDLE`,
  `SystemHeapDescr: *mut SYSTEM_HEAP_DESCR`.
- Extern-функции heap.h: `HEAP_IsInsideHeap(HANDLE, DWORD, LPCVOID) -> i32`,
  `HEAP_GetSegptr(...) -> SEGPTR`, `HEAP_strdupA(...) -> LPSTR`,
  `HEAP_strdupW(...) -> LPWSTR`, `HEAP_strdupAtoW(...) -> LPWSTR`,
  `HEAP_strdupWtoA(...) -> LPSTR`.
- Extern-функции из `winbase.h` (нужны макросам, dedup):
  `HeapAlloc(HANDLE, DWORD, DWORD) -> LPVOID`,
  `HeapFree(HANDLE, DWORD, LPVOID) -> WIN_BOOL` (`WINAPI` не моделируется).
- `SYSTEM_HEAP_DESCR` — `#[repr(C)]`-структура, 6 полей `*mut c_void` в
  исходном порядке: `gdi, user, cursor, queue, win, root` (+ `Default` = все NULL).
- `SEGPTR_Get(ptr: LPCVOID) -> SEGPTR` — inline-аналог C:
  `HIWORD(ptr) ? HEAP_GetSegptr(SegptrHeap, 0, ptr) : (SEGPTR)ptr` (unsafe, контракт C).
- Макросы (`#[macro_export]`, имена как в C): `SEGPTR_ALLOC!(size)`,
  `SEGPTR_NEW!(type)`, `SEGPTR_STRDUP!(str)`, `SEGPTR_STRDUP_WtoA!(str)`
  (каст `(LPSTR)` ветки else сохранён), `SEGPTR_GET!(ptr)`, `SEGPTR_FREE!(ptr)`
  (возврат `WIN_BOOL`, 0 в else-ветке). В макрос-ветках `str`/`ptr`
  вычисляются один раз (в C — дважды; для чистых выражений эквивалентно).

Констант в исходнике нет (только include guard `MPLAYER_HEAP_H`,
`#include "config.h"`/`"winbase.h"`).

## NEEDS

- **dedup**: типы выше (`HANDLE` STRICT vs не-STRICT `UINT`, `DWORD=u32` при
  C `unsigned long`) — при интеграции заменить каноническими из skeleton-крейта;
  `HeapAlloc`/`HeapFree` — winbase.h, связать с реальной Wine-реализацией.
- Определения символов не портированы (в заголовке их нет): линковка должна
  предоставить оригинальные C-объекты лоадера — `SystemHeap`, `SegptrHeap`,
  `SystemHeapDescr`, 6×`HEAP_*`, `HeapAlloc`, `HeapFree`. Без линковки
  обращения к ним дадут undefined symbol; крейт компилируется как библиотека
  объявлений (макросы/`SEGPTR_Get` не вызываются в тестах именно из-за этого).
- Тесты (PASS 1): файлы только записаны, `cargo test` не запускался —
  проверка на стороне оркестратора. Тесты покрывают layout `SYSTEM_HEAP_DESCR`
  (офсеты 0..5×ptr) и `HIWORD`/`hiword_ptr` (включая усечение >32 бит как в C).

## Счётчики

- Структур: 1 (`SYSTEM_HEAP_DESCR`, repr(C), 6 полей).
- Констант: 0. Dedup-типов: 14. Extern-глобалов: 3. Extern-функций: 8 (6 heap.h + 2 winbase.h).
- Функций-хелперов: 3 (`hiword`, `hiword_ptr`, `SEGPTR_Get`). Макросов: 6 (`SEGPTR_*`).
- Тестов: 5.
