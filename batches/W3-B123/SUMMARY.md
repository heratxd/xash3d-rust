# W3-B123 — xash3d/loader/wine/winestring.h

Порт одного заголовка (15 строк) в Rust, без зависимостей. В исходнике —
только include guard `MPLAYER_WINESTRING_H`, `#include <strings.h>`,
`#include "windef.h"`, четыре объявления функций (тел нет) и один
макрос-алиас; констант и определений типов в самом файле нет.

## API

Типы (dedup-алиасы из включённого `wine/windef.h`, помечены `integrator: dedup`):

- `INT = c_int` — C `typedef int INT;` (`windef.h:132`).
- `CHAR = c_char` — C `typedef char CHAR;` (`windef.h:141`).
- `WCHAR = u16` — C `typedef unsigned short WCHAR;` (`windef.h:147`).
- `LPSTR = *mut CHAR` — C `typedef CHAR *LPSTR;` (`windef.h:199`).
- `LPCSTR = *const CHAR` — C `typedef const CHAR *LPCSTR;` (`windef.h:201`).
- `LPWSTR = *mut WCHAR` — C `typedef WCHAR *LPWSTR;` (`windef.h:203`).
- `LPCWSTR = *const WCHAR` — C `typedef const WCHAR *LPCWSTR;` (`windef.h:205`).

Extern-функции (блок `unsafe extern "C"`, имена и сигнатуры дословно;
имена параметров в C не заданы, `dest`/`src`/`count` — локальные имена
Rust-объявлений):

- `lstrcpyAtoW(dest: LPWSTR, src: LPCSTR) -> LPWSTR` — строка 8
- `lstrcpyWtoA(dest: LPSTR, src: LPCWSTR) -> LPSTR` — строка 9
- `lstrcpynAtoW(dest: LPWSTR, src: LPCSTR, count: INT) -> LPWSTR` — строка 10
- `lstrcpynWtoA(dest: LPSTR, src: LPCWSTR, count: INT) -> LPSTR` — строка 11
- `strncasecmp(s1: *const c_char, s2: *const c_char, n: usize) -> c_int` —
  цель макроса строки 13; сигнатура — из `<strings.h>` (строка 4 исходника,
  системный заголовок: `int strncasecmp(const char *, const char *, size_t)`).
  `lstrncmpiA` сохранён только как `#[doc(alias = "lstrncmpiA")]` — в C этот
  макрос символа не создаёт, отдельной функции `lstrncmpiA` нет.

`WINAPI` (`__stdcall`, `windef.h:101`) на x86_64 в `windef.h` пустой макрос
(ветка `#else`, строки 93–98), поэтому все функции — `extern "C"`.

Тесты (2): размеры dedup-алиасов сверены с underlying C-типами
(`INT`/`c_int` = 4 байта, `CHAR`/`c_char` = 1 байт, `WCHAR` = 2 байта,
LP*-типы — указатели); NULL-указатели всех четырёх LP*-типов создаются и
проверяются (`is_null`). Extern-функции в тестах не вызываются.

## NEEDS

- Определения функций не портированы (в заголовке их нет): линковка должна
  предоставить оригинальные C-объекты лоадера с символами `lstrcpyAtoW`,
  `lstrcpyWtoA`, `lstrcpynAtoW`, `lstrcpynWtoA` (реализации — вне этого
  заголовка, в дереве `loader/wine/` их тел нет).
- `strncasecmp` — из системной libc (`<strings.h>`); отдельной реализации
  `lstrncmpiA` не существует, потребители в Rust должны вызывать
  `strncasecmp` напрямую.
- `INT`/`CHAR`/`WCHAR`/`LPSTR`/`LPCSTR`/`LPWSTR`/`LPCWSTR` — dedup-алиасы
  из `wine/windef.h`: при интеграции оставить по одному каноническому
  определению.
- На i386 `WINAPI` = настоящий `__stdcall` — тогда объявлениям понадобился
  бы `extern "system"`/`stdcall`; порт сделан под фактическую сборку
  loader'а (x86_64, `__stdcall` пуст).
- Без линковки с оригиналом обращения к extern-функциям дадут
  undefined symbol; сам крейт компилируется как библиотека объявлений.
- Тесты (PASS 1): файлы только записаны, `cargo test` не запускался —
  проверка на стороне оркестратора.
