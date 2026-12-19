# W3-B137 — порт `xash3d/mainui/extdll_menu.h` (85 строк)

Standalone-крейт `w3_b137`, edition 2021, ноль зависимостей. Файлы только в `batches/W3-B137/` (PASS 1: `cargo test` не запускался — центральный прогон у оркестратора).

FIX PASS (2026-12-12): центральный прогон 2 passed / 1 failed (`false_true_verbatim`: TRUE=-1 вместо 1) → после фикса `cargo test` GREEN, 3 passed / 0 failed (+0 doc-test). Причина и фикс — ниже, в строке про `TRUE`.

В файле — guard `EXTDLL_H` и подпись «must be included into the all ui files»: это базовый преамбула-заголовок mainui, а не интерфейс меню (сам интерфейс — `menu_int.h`, строка 83 include).

## API

- `cmpfunc` (строка 76): `pub type cmpfunc = Option<unsafe extern "C" fn(*const c_void, *const c_void) -> c_int>` — C `typedef int (*cmpfunc)( const void *a, const void *b )`; `None` = NULL (fn-pointer правило), вызов `unsafe`.
- `BOOL = c_int` (строка 77) — C `typedef int BOOL`.
- `qboolean = c_int` (строка 78) — C `typedef int qboolean` (отдельный алиас, тот же базовый тип).
- `byte = u8` (строка 79) — C `typedef unsigned char byte`.
- `uint = c_uint` (строка 80) — C `typedef unsigned int uint`.
- `uint32 = u32` (строка 81) — C `typedef unsigned int uint32; //!!!`; на целевой платформе `unsigned int` 32-битный, имя типа фиксирует ширину.
- `FALSE: c_int = 0` (строка 60), `TRUE: c_int = (FALSE == 0) as c_int` (= 1, строки 64-65: C `#define TRUE (!FALSE)`). FIX: дословный Rust `!FALSE` на `c_int` — побитовое НЕ, даёт -1, а в C `!` логическое (`!0 == 1`); тест на `TRUE == 1` был прав, виновата реализация (и вторая строка теста, повторявшая `!FALSE`).

Структур, enum, функций и статических таблиц в файле нет — `#[repr(C)]` неприменим (6 typedef'ов + 2 константы, всего 8 публичных имён).

## NEEDS

- `#include "menu_int.h"` (строка 83) не портируется повторно: уже портирован батчем `W2-B005` (crate `w2_b005`, `engine/menu_int.h`). Интегратору: типы из `menu_int.h` брать оттуда (dedup). Собственные typedef'ы этого файла на них не ссылаются, локальных заглушек не вводилось. Базовые алиасы (`byte`, `BOOL`, `uint` и т.д.) помечены `integrator: dedup` — свести с общими определениями других батчей в один.
- `EXPORT` (`__declspec(dllexport)` на Win32, пустой иначе, строки 19-23) не портируется: в Rust экспорты — `#[no_mangle]`/`pub extern "C"`, решать потребителю.
- Платформенные алиасы `stricmp`/`strnicmp`/`snprintf` (строки 68-73: `strcasecmp`/`strncasecmp` вне Win32, `_stricmp`/`_strnicmp`/`_snprintf` на Win32) не портируются при нуле зависимостей (нет libc) — интегратор маппит на свой libc-биндинг.
- MSVC-шимы не портируются: `#pragma warning(disable: …)` (строки 28-34), `MY_COMPILER_SUCKS` → пустые `final`/`constexpr`/`override` (строки 36-53), `#undef bound` (55-57), include'ы C-runtime `assert.h`/`string.h`/`stdio.h`/`stdlib.h`/`math.h`/`ctype.h` (41-46).
- `cmpfunc`: вызов только `unsafe`, указатели `a`/`b` валидны на время вызова (контракт `qsort` в C).

## MAINUI MENU (2026-12-19, аудит)

Аудит против `extdll_menu.h`: REAL базовые typedef'ы (byte/BOOL/uint/
cmpfunc). Заглушек нет; `#include menu_int.h` не портируется повторно
(канон W2-B005). Интегратор: libc-адаптер для stricmp/snprintf по месту.
Тесты: `3 passed; 0 failed; 0 ignored` (baseline).

