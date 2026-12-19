# W3-B226 — порт `xash3d/ports/msvc6/psapi.h` (155 строк, MSVC6/Mach)

PASS 1: только файлы, тел функций нет. Крейт `w3_b226`, edition 2021, ноль зависимостей.
`src/lib.rs` — структуры/union как в исходнике (`repr(C)`), функции — сигнатуры `extern "system"`.

## API

| Категория | Количество | Комментарий |
|---|---|---|
| Структуры (хедерные) | 6 | `MODULEINFO`, `PSAPI_WS_WATCH_INFORMATION`, `PROCESS_MEMORY_COUNTERS` (10×DWORD), `PROCESS_MEMORY_COUNTERS_EX` (11×DWORD), `PERFORMANCE_INFORMATION` (14×DWORD), `PSAPI_WORKING_SET_INFORMATION` |
| Union (хедерные) | 1 | `PSAPI_WORKING_SET_BLOCK` — только поле `Flags`; анонимное битовое поле → геттеры/сеттеры `protection`/`share_count`/`shared`/`reserved`/`virtual_page` (+ `set_*`, обрезка по ширине) |
| Тег-алиасы `_…` | 7 | `_MODULEINFO`, `_PSAPI_WS_WATCH_INFORMATION`, `_PROCESS_MEMORY_COUNTERS`, `_PROCESS_MEMORY_COUNTERS_EX`, `_PERFORMANCE_INFORMATION`, `_PSAPI_WORKING_SET_BLOCK`, `_PSAPI_WORKING_SET_INFORMATION` |
| Указательные typedef-алиасы | 7 | `LPMODULEINFO`, `PPSAPI_*`, `PPROCESS_MEMORY_COUNTERS(_EX)`, `PPERFORMANCE_INFORMATION` — `*mut T` |
| Константы | 11 | `WIN32_WINNT_0501 = 0x0501` (порог из `#if` для `GetProcessImageFileNameA/W`) + 10 констант сдвигов/ширин битовых полей union (`PSAPI_WORKING_SET_BLOCK_*_SHIFT/WIDTH`, ширины 5/3/1/3/20) |
| Функции (сигнатуры) | 22 | все `WINAPI`-объявления строк 103–126 в исходном порядке, блок `extern "system"`; последние 2 (`GetProcessImageFileNameA/W`) в исходнике под `#if (_WIN32_WINNT >= 0x0501)`, здесь — безусловно с пометкой в doc-комментарии |
| Dedup-типы (windef/basetsd) | 12 | `CHAR`, `WCHAR`, `DWORD` (u32, LLP64), `BOOL` (i32), `ULONG_PTR` (usize, см. NEEDS-2), `HANDLE`, `HMODULE`, `PVOID`, `LPVOID`, `LPSTR`, `LPWSTR`, `LPDWORD` — локально, помечены `dedup` |

Итого `pub const`: 11, `pub type`: 26 (12 dedup + 7 тег-алиасов + 7 указательных).
Тестов: 6 (размеры/смещения структур, битовые поля union, layout working-set, порог 0x0501).
Экстерны в тестах не вызываются (символы PSAPI.DLL на Linux отсутствуют).

Особенности:
- Generic-имена из `#define` по `UNICODE` (`GetModuleBaseName`, `GetModuleFileNameEx`, `GetMappedFileName`, `GetDeviceDriverBaseName`, `GetDeviceDriverFileName`, `GetProcessImageFileName`) отдельной сущностью не заведены: объявлены оба варианта `...A`/`...W`.
- `#pragma GCC system_header`, include-guard `_PSAPI_H`, ветка `RC_INVOKED` — в Rust не перенесены (нет аналога).
- `WorkingSetInfo[1]` в `PSAPI_WORKING_SET_INFORMATION` — минимальный C-массив (реальный размер переменный); в Rust `[PSAPI_WORKING_SET_BLOCK; 1]`.

## NEEDS

1. **Dedup с windef/basetsd батчами**: все 12 dedup-типов локальны (`CHAR`/`WCHAR`/`DWORD`/`BOOL`/`ULONG_PTR`/`HANDLE`/`HMODULE`/`PVOID`/`LPVOID`/`LPSTR`/`LPWSTR`/`LPDWORD`), при общей сборке свести к каноническим.
2. **ULONG_PTR**: взят `usize` (LP64). В MSVC6-исходнике ветка `#if _MSC_VER == 1200` даёт `#define ULONG_PTR DWORD` (u32, строки 83–85) — то же, что современный 32-битный вариант. На 32-битном таргете `usize == u32`, расхождение только на 64-битном; выбрать/подтвердить при dedup (размеры `PSAPI_WORKING_SET_*` от этого зависят).
3. **Битовые поля union** `PSAPI_WORKING_SET_BLOCK` стабильно не выражаются: оставлен `Flags` + аксессоры; сдвиги Protection/ShareCount/Shared/Reserved/VirtualPage = 0/5/8/9/12 (распределение битов MSVC снизу вверх, суммарно 32 бита).
4. **Flexible array**: `WorkingSetInfo[1]` → `[…; 1]`; реальный буфер под `QueryWorkingSet` — переменного размера, на вызывающей стороне.
5. **Generic `…A/…W` имена** (макросы по `UNICODE`) не портированы как сущности — объявлены оба варианта; выбор по `UNICODE` — на вызывающей стороне.
6. **Условные объявления**: `_MSC_VER == 1200` (ULONG_PTR) и `_WIN32_WINNT >= 0x0501` (`GetProcessImageFileNameA/W` + generic-алиас) в Rust не гейтятся — порог вынесен в константу `WIN32_WINNT_0501`, функции объявлены безусловно.
7. **Линковка**: `extern "system"` без тел; вызовы требуют `Psapi.lib`/`psapi.dll` (Windows), на Linux-хосте символы отсутствуют (тесты экстерны не дёргают).
