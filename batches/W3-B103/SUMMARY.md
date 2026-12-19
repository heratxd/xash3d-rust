# W3-B103 — xash3d/loader/wine/elfdll.h

Порт одного заголовка (13 строк) в Rust, без зависимостей. В исходнике —
только include guard `MPLAYER_ELFDLL_H`, `#include "module.h"` и
`#include "windef.h"` и четыре объявления функций; констант и тел нет.

## API

Типы (dedup-алиасы из включённых заголовков, помечены `integrator: dedup`):

- `DWORD = c_ulong` — C `unsigned long` (`wine/windef.h:135`).
- `LPCSTR = *const c_char` — C `const CHAR *` (`wine/windef.h:201`, `CHAR` = `char`).
- `HINSTANCE16 = c_ushort` — C `unsigned short` (цепочка в `windef.h`:
  `UINT16` :342 → `HANDLE16` :345 → `DECLARE_HANDLE16(HINSTANCE)` :377).
- `WINE_MODREF` — `#[repr(C)]`-структура-заглушка с единственным полем
  `_private: [u8; 0]`; в `wine/module.h` это `struct wine_modref`, здесь
  используется только за указателем, полная структура не воспроизводится.

Extern-функции (блок `unsafe extern "C"`, имена и сигнатуры дословно):

- `ELFDLL_LoadLibraryExA(libname: LPCSTR, flags: DWORD) -> *mut WINE_MODREF`
- `ELFDLL_LoadModule16(libname: LPCSTR) -> HINSTANCE16`
- `ELFDLL_UnloadLibrary(wm: *mut WINE_MODREF)`
- `ELFDLL_dlopen(libname: *const c_char, flags: c_int) -> *mut c_void`
  (в C записан как `void *ELFDLL_dlopen(const char *libname, int flags)`)

Тесты (2): размеры dedup-алиасов сверены с underlying C-типами
(`DWORD`/`c_ulong`, `HINSTANCE16`/`c_ushort` = 2 байта, `LPCSTR` —
указатель); NULL-указатель `*mut WINE_MODREF` создаётся и проверяется
(`is_null`). Extern-функции в тестах не вызываются.

## NEEDS

- Определения функций не портированы (в заголовке их нет): линковка должна
  предоставить оригинальные C-объекты лоадера — `ELFDLL_LoadLibraryExA`,
  `ELFDLL_LoadModule16`, `ELFDLL_UnloadLibrary`, `ELFDLL_dlopen`
  (реализация — `xash3d/loader/elfdll.c`, батч W3-B085; там же свой
  минимальный `WineModref`/реестр — при интеграции свести с настоящим).
- `WINE_MODREF` здесь — непрозрачная заглушка: при интеграции заменить
  каноническим `struct wine_modref` из `wine/module.h` (поля
  `next`/`prev`/`type`/`binfmt`/`module`/`nDeps`/`deps`/`flags`/
  `refCount`/`filename`/`modname`/`short_filename`/`short_modname`).
- `DWORD`/`LPCSTR`/`HINSTANCE16` — dedup-алиасы из `wine/windef.h`:
  при интеграции оставить по одному каноническому определению.
- Без линковки с оригиналом обращения к extern-функциям дадут
  undefined symbol; сам крейт компилируется как библиотека объявлений.
- Тесты (PASS 1): файлы только записаны, `cargo test` не запускался —
  проверка на стороне оркестратора.
