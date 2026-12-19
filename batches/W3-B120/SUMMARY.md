# W3-B120 — xash3d/loader/wine/windef.h

Порт одного заголовка (628 строк) в Rust, пакет `w3_b120`, edition 2021,
ноль зависимостей. Только типы, константы и макросы-функции; тел/extern-функций
в оригинале нет.

Ветка сборки: LP64 (Linux x86_64), без `STRICT`, без `__i386__`.
Отсюда `long`/`unsigned long` — хостовые `c_long`/`c_ulong` (64 бита),
`HANDLE = UINT` (u32), `CALLBACK`/`WINAPI` — пустые макросы, поэтому
callback-типы — `unsafe extern "C" fn(...)`.

## API

### Константы (11)

- `FALSE` (0), `TRUE` (1), `NULL` (0) — тип `c_int` / `usize` для NULL.
- `_MAX_PATH` (260), `MAX_PATH` (260), `_MAX_DRIVE` (3), `_MAX_DIR` (256),
  `_MAX_FNAME` (255), `_MAX_EXT` (256) — `c_int`.
- `HFILE_ERROR` = `!0` как `HFILE` (u32), `HFILE_ERROR16` = `!0` как `HFILE16` (u16).

### Типы-алиасы (444)

Все `typedef` оригинала, посчитанные по группам:

- Стандартные данные и `HANDLE`/`LPHANDLE` (строки 131–168) — 21:
  `VOID`, `INT`, `UINT`, `WORD`, `DWORD`, `ULONG`, `BYTE`, `LONG`, `SHORT`,
  `USHORT`, `CHAR`, `UCHAR`, `SCODE`, `WCHAR`, `WIN_BOOL`, `DATE`, `DOUBLE`,
  `LONGLONG`, `ULONGLONG`, `HANDLE`, `LPHANDLE`.
  LP64-ширины: `DWORD`/`ULONG` = `c_ulong`, `LONG`/`SCODE` = `c_long`,
  `INT`/`UINT`/`WIN_BOOL` = `c_int`/`c_uint`, `WCHAR` = `c_ushort`.
- Целочисленные (171–183) — 13: `WPARAM`, `LPARAM`, `HRESULT`, `LRESULT`,
  `ATOM`, `CATCHBUF` (`[WORD; 9]`), `LPCATCHBUF`, `HHOOK`, `HMONITOR`,
  `LCID`, `LANGID`, `LCTYPE`, `FLOAT`.
- Указательные (187–220) + `SEGPTR` — 34: `PVOID`, `PCVOID`, `PCHAR`, `PUCHAR`,
  `PBYTE`, `PWORD`, `PUSHORT`, `PSHORT`, `PULONG`, `PLONG`, `PDWORD`, `LPSTR`,
  `PSTR`, `LPCSTR`, `PCSTR`, `LPWSTR`, `PWSTR`, `LPCWSTR`, `PCWSTR`, `LPBYTE`,
  `LPWORD`, `LPDWORD`, `LPLONG`, `LPVOID`, `LPCVOID`, `PINT`, `LPINT`, `PUINT`,
  `LPUINT`, `PFLOAT`, `LPFLOAT`, `PWIN_BOOL`, `LPWIN_BOOL`, `SEGPTR` (= `DWORD`).
- `DECLARE_HANDLE(a)` без STRICT (44 имени × 3: сам хэндл, `P<a>`, `LP<a>`) — 132:
  `HACMDRIVERID`, `HACMDRIVER`, `HACMOBJ`, `HACMSTREAM`, `HMETAFILEPICT`,
  `HACCEL`, `HBITMAP`, `HBRUSH`, `HCOLORSPACE`, `HCURSOR`, `HDC`, `HDROP`,
  `HDRVR`, `HDWP`, `HENHMETAFILE`, `HFILE`, `HFONT`, `HICON`, `HINSTANCE`,
  `HKEY`, `HMENU`, `HMETAFILE`, `HMIDI`, `HMIDIIN`, `HMIDIOUT`, `HMIDISTRM`,
  `HMIXER`, `HMIXEROBJ`, `HMMIO`, `HPALETTE`, `HPEN`, `HQUEUE`, `HRGN`, `HRSRC`,
  `HTASK`, `HWAVE`, `HWAVEIN`, `HWAVEOUT`, `HWINSTA`, `HDESK`, `HWND`, `HKL`,
  `HIC`, `HRASCONN` — каждый = `HANDLE` (u32).
- Взаимозаменяемые хэндлы — 6: `HMODULE` (= `HINSTANCE`), `HGDIOBJ`, `HGLOBAL`,
  `HLOCAL`, `GLOBALHANDLE`, `LOCALHANDLE` (= `HANDLE`).
- Callback-типы 32 бит (298–322) — 19: `DATEFMT_ENUMPROCA/W`, `DLGPROC`,
  `DRIVERPROC`, `EDITWORDBREAKPROCA/W`, `FARPROC`, `PROC`, `GRAYSTRINGPROC`,
  `HOOKPROC`, `PROPENUMPROCA/W`, `PROPENUMPROCEXA/W`, `TIMEFMT_ENUMPROCA/W`,
  `TIMERPROC`, `WNDENUMPROC`, `WNDPROC` — все `unsafe extern "C" fn(...)`
  с точными сигнатурами оригинала.
- Секция windef16, базовые (341–350) — 8: `INT16`, `UINT16`, `WIN_BOOL16`,
  `HANDLE16`, `LPHANDLE16`, `WPARAM16`, `LPINT16`, `LPUINT16`.
- `DECLARE_HANDLE16(a)` (44 имени × 4: `<a>16`, `P<a>16`, `NP<a>16`, `LP<a>16`) — 176,
  тот же список имён с суффиксом `16`, каждый = `HANDLE16` (u16).
- `HMODULE16` (= `HINSTANCE16`), `HGDIOBJ16`, `HGLOBAL16`, `HLOCAL16` — 4.
- Callback-типы 16 бит (437–448) — 11: `DRIVERPROC16`, `DLGPROC16`,
  `EDITWORDBREAKPROC16`, `FARPROC16`, `PROC16`, `GRAYSTRINGPROC16`,
  `HOOKPROC16`, `PROPENUMPROC16`, `TIMERPROC16`, `WNDENUMPROC16`, `WNDPROC16`.
  Тонкости оригинала сохранены: у `EDITWORDBREAKPROC16` первый параметр —
  32-битный `LPSTR`; у `PROPENUMPROC16` второй — `SEGPTR`.
- Указательные алиасы структур + `SIZEL` — 20 (см. структуры ниже):
  `PSIZE16`, `LPSIZE16`, `PPOINT16`, `LPPOINT16`, `LPRECT16` (обратите внимание:
  `PRECT16` в оригинале нет), `PSIZE`, `LPSIZE`, `SIZEL`, `PSIZEL`, `LPSIZEL`,
  `PPOINT`, `LPPOINT`, `PPOINTS`, `LPPOINTS`, `PRECT`, `LPRECT`, `LPCRECT`,
  `PRECTL`, `LPRECTL`, `LPCRECTL`.

### Структуры (9, все `#[repr(C)]`)

- 16 бит: `SIZE16 { cx, cy: INT16 }`, `POINT16 { x, y: INT16 }`,
  `RECT16 { left, top, right, bottom: INT16 }`.
- 32 бита: `SIZE { cx, cy: INT }`, `POINT { x, y: LONG }`,
  `POINTL { x, y: LONG }` (указательных алиасов в оригинале нет),
  `POINTS { x, y: SHORT }`, `RECT { left, top, right, bottom: SHORT }`
  (C `short`), `RECTL { left, top, right, bottom: LONG }`.
- `SIZEL` — алиас `SIZE`, отдельной структуры не создаёт.

### Макросы-функции (34)

- Split/make: `LOBYTE`, `HIBYTE`, `LOWORD`, `HIWORD`, `SLOWORD`, `SHIWORD`,
  `MAKEWORD`, `MAKELONG`, `MAKELPARAM`, `MAKEWPARAM`, `MAKELRESULT`,
  `MAKEINTATOM`, `SELECTOROF`, `OFFSETOF` — 14.
- Set/add: `SET_LOWORD`, `SET_LOBYTE`, `SET_HIBYTE`, `ADD_LOWORD` — 4
  (принимают `&mut DWORD`, возвращают void, как присваивание в C).
- Доступ по указателю (активная ветка `#if 1`): `PUT_WORD`, `GET_WORD`,
  `PUT_DWORD`, `GET_DWORD` — 4, все `unsafe fn(*mut/*const _)`.
- `__max`, `__min`, `max`, `min` — 4, generic `T: PartialOrd`.
- Конверсии: `CONV_SIZE16TO32`, `CONV_SIZE32TO16`, `CONV_POINT16TO32`,
  `CONV_POINT32TO16`, `CONV_RECT16TO32`, `CONV_RECT32TO16` — 6,
  `unsafe fn` с указателями как макросы `(s32)->cx = ...`.
- `MAKEPOINT16`, `MAKEPOINTS` — 2: переинтерпретация младших 4 байт `LPARAM`.

Итого публичных элемента: 444 алиаса + 9 структур + 11 констант + 34 функции = 498.

## NEEDS

- **Dedup**: внешних зависимостей у файла нет (`config.h` типов, используемых
  ниже, не вносит), все 444 алиаса определены локально — это канонический
  windef-набор. В других батчах те же имена (`DWORD`, `HANDLE`, `LPARAM` и
  т.д.) помечены `integrator: dedup`; при слиянии их локальные копии заменяются
  определениями этого крейта. Типы, помеченные dedup внутри этого файла, не
  нужны: документ-канон — сам этот порт.
- **LP64**: `DWORD`/`ULONG`/`LONG`/`LPARAM`/`HRESULT`/`LRESULT`/`SEGPTR` на
  хосте 64-битны (`c_ulong`/`c_long`). На границе Win32/LLP64 и i386 те же
  C-имена 32-битны; структуры `POINT`/`RECTL` и сигнатуры с `LPARAM`/`DWORD`
  на той границе уже. Макросы `HIWORD`/`SET_LOWORD` и т.п. по смыслу работают
  с младшими 32 битами маски `0xffff0000` и от ширины хоста не зависят,
  но `MAKELONG` на LP64 собирает значение в 64-битном `DWORD` до каста в `LONG`.
- **STRICT не портирована**: в STRICT-ветке `HANDLE` — `VOID*`, а
  `DECLARE_HANDLE(a)` — указатель на непрозрачную `struct a__ { int unused; }`.
  Порт фиксирует фактическую сборку loader'а без STRICT (хэндлы = u32/u16).
  Если понадобится STRICT, переделываются все 132 + 176 handle-алиасов.
- **Calling conventions**: на не-i386 `__stdcall`/`__cdecl`/`CALLBACK`/`WINAPI`
  и др. (список — в шапке `src/lib.rs`) пустые макросы; отдельных Rust-элементов
  им не соответствует, callback-типы — `extern "C"`. На i386 понадобился бы
  `extern "stdcall"`. Пустые `DECL_WINELIB_TYPE_AW(...)` в оригинале не создают
  суффиксных алиасов (`DATEFMT_ENUMPROC` и т.п. нет — только `_A`/`_W` типы).
- **Макросы, потерявшие часть семантики**: `min`/`max` в C по несколько раз
  вычисляют аргументы (побочные эффекты в аргументах не повторяются в Rust);
  `MAKEPOINT16`/`MAKEPOINTS` — overlay в младшие байты, корректен для
  little-endian хоста (как loader); `NULL` — `usize` 0, а не типизированный
  null-указатель (для указателей — `std::ptr::null()` узла).
- Тесты (PASS 1): файлы только записаны, `cargo test` не запускался —
  проверка на стороне оркестратора (центральный прогон).
