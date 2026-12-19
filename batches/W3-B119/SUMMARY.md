# W3-B119 — порт `xash3d/loader/wine/winbase.h` (1777 строк)

PASS 1: только файлы, тел функций нет. Крейт `w3_b119`, edition 2021, ноль зависимостей.
`src/lib.rs` — 2036 строк. Проверка: локально `cargo test` — 5 тестов ok (target вне батча).

## Что портировано

| Категория | Количество | Комментарий |
|---|---|---|
| Структуры (хедерные) | 44 | `repr(C, packed(1))` — регион `pshpack1.h`…`poppack.h` (строки 7–1075) |
| Union (хедерные) | 4 | `DEBUG_EVENT_U`, `PROCESS_HEAP_ENTRY_Foo`, `SYSTEM_INFO_DUMMYUNIONNAME`, `LDT_ENTRY_HighWord` |
| Callback-typedefs (хедерные) | 14 | `LPTHREAD_START_ROUTINE`, `CODEPAGE/LOCALE_ENUMPROC*`, `ENUMRES*`, `LPPROGRESS_ROUTINE`, `PAPCFUNC`, `PTIMERAPCROUTINE` |
| Pointer/generic/tag-алиасы типов | 37+1 | `WIN32_FIND_DATA`, `STARTUPINFO`, `OSVERSIONINFO`, `*ENUMPROC`, `LP*`/`P*` для всех структур, теги `WIN32_FILE_ATTRIBUTES_DATA`, `DllVersionInfo`, алиас `GET_FILEEX_INFO_LEVELS` (+константа `GetFileExInfoStandard=0`) |
| Константы из `#define` | 455 | 444 сгенерировано парсером + 9 ручных (`INVALID_HANDLE_VALUE[_16]`, `STD_*_HANDLE`, `PURGE_TXABORT`, `PURGE_RXABORT`, `GET_CURRENT_*_HANDLE`) + `CRITICAL_SECTION_INIT` + `GetFileExInfoStandard` |
| Функции (сигнатуры) | 524 | все `WINAPI`-объявления, блок `extern "system"`; сверено скриптом 1-в-1 с исходником (missing/extra — пусто) |
| Dedup consts (winnt) | 56 | `STATUS_*` (29), `THREAD_BASE_PRIORITY_*` (4), `TOKEN_INFORMATION_CLASS` (10), `SECURITY_IMPERSONATION_LEVEL` (4), `SID_NAME_USE` (8), `EXCEPTION_MAXIMUM_PARAMETERS` (1) |
| Dedup типы (windef/winnt/basetsd) | 82 алиаса + 11 структур + 2 union | скаляры, хэндлы (вкл. `*16`), `EXCEPTION_RECORD`, `LARGE/ULARGE_INTEGER`, `SID`, `ACL`, `SECURITY_DESCRIPTOR`, `GENERIC_MAPPING`, `PRIVILEGE_SET`/`LUID`, `CONTEXT`, `DATEFMT/TIMEFMT_ENUMPROC*`, `FARPROC` |

Итого `pub const` в файле: 511, `pub type`: 134.

Особенности:
- Битовые поля `DCB` и `LDT_ENTRY.Bits` → одно `DWORD`-поле + геттеры-аксессоры с исходными именами/ширинами (`fBinary`…`fDummy2`, `BaseMid`…`BaseHi`); порядок битов LE снизу вверх.
- `MAKEINTRESOURCEA/W` → `const fn`; `RT_*A/W` и generic `RT_*` (=A-вариант) — константы-указатели интовых значений.
- `DECL_WINELIB_TYPE_AW(...)` для типов → generic-алиас на A-вариант.
- `ExitProcess`/`ExitThread` (`WINE_NORETURN`) → возврат `!`.
- Типы констант: `u32` по умолчанию, `i32` для отрицательных и `THREAD_*` (эвристика по литералу/ссылке); дубли `NORMAL/IDLE/HIGH/REALTIME_PRIORITY_CLASS` в исходнике (дважды) дедуплицированы.

## NEEDS (честно, не доделано / требует сведения)

1. **Dedup с windef/winnt/basetsd батчами**: все dedup-типы/константы локальны, при общей сборке свести к каноническим (скаляры, `HANDLE` и др. хэндлы, `EXCEPTION_RECORD`, `LARGE_INTEGER`, SID/ACL/SECURITY_DESCRIPTOR, `STATUS_*`, `THREAD_BASE_PRIORITY_*`, enum-алиасы).
2. **ULONG_PTR**: взят `usize` (LP64); 32-битная ветка basetsd дала бы `u32` — выбрать при dedup.
3. **CONTEXT**: opaque-заглушка; в winnt.h он архитектуро-зависим (x86/AMD64/…).
4. **Flexible arrays**: `SID.SubAuthority[1]`, `PRIVILEGE_SET.Privilege[ANYSIZE_ARRAY]` → `[…; 1]`.
5. **AW-функции**: 119 generic-имён (`#define Foo WINELIB_NAME_AW(Foo)`) отдельной сущностью не заведены — объявлены оба варианта `FooA`/`FooW`; выбор по `UNICODE` — на вызывающей стороне. Сюда же тайпо исходника: макрос `GetFileattributesEx` (строка 1284, строчная `a`) и переопределение `WritePrivateProfileSection` вместо `WriteProfileSection` (строка 1719) — проигнорированы как баги.
6. **Function-like макросы (13)** не портированы как сущности, кроме `MAKEINTRESOURCEA/W`: `DefineHandleTable`, `FreeModule`, `FreeProcInstance`, `GetFreeSpace`, `LockSegment`, `MakeProcInstance`, `SetSwapAreaSize`, `UnlockSegment`, `Yield32` (no-op/устаревшие). Макросы `GetCurrentProcess()`/`GetCurrentThread()` (строки 1774–1775) → константы `GET_CURRENT_*_HANDLE`, т.к. имена заняты extern-функциями.
7. **Rtl-алиасы**: `FillMemory`/`MoveMemory`/`ZeroMemory`/`CopyMemory` → `Rtl*` из соседних заголовков, в winbase.h не определены — не портированы.
8. **Packed(1) на 64-битном хосте**: размеры структур с указателями на x86_64 не совпадут с 32-битным Wine-таргетом (ожидаемо для всех батчей).
9. **Баг Wine сохранён**: `ULARGE_INTEGER.QuadPart: LONGLONG` (не ULONGLONG) — как в winnt.h.
10. В исходнике нет `ReadConsoleOutputCharacterW` (только `A` + generic-макрос) — сохранено как есть.
