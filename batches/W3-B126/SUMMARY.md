# W3-B126 — loader/wine/winuser.h → Rust (PASS 1)

Источник: `xash3d/loader/wine/winuser.h` (2922 строки, Wine/MPlayer USER).
Цель: `batches/W3-B126/` — пакет `w3_b126`, edition 2021, zero deps, один `src/lib.rs` (4767 строк).
PASS 1: только записаны файлы, `cargo test` не запускался (центральный прогон оркестратора).
Статическая самопроверка генератором: дублей pub-имён нет, все ссылки констант разрешены, баланс скобок в коде сходится.

## API counts (что портировано)

| Категория | Число |
|---|---|
| Структуры `#[repr(C)]` | 62 |
| из них `#[repr(C, packed)]` (есть поля `WINE_PACKED`) | 3 — `WINDOWPLACEMENT`, `DRAWITEMSTRUCT`, `DRAGINFO` |
| Указательные typedef-алиасы из структур (`*LP...`/`*P...`) | 65 (`pub type LPFOO = *mut FOO`) |
| Прочие typedef | 34 = 16 generic `DECL_WINELIB_TYPE_AW` + 4 generic `WINELIB_NAME_AW` (типы) + 11 явных (`LPCMENUINFO`, `MENUTEMPLATE`, `LPMENUTEMPLATE`, 8×`DLGTEMPLATE*`/`DLGITEMTEMPLATE*` A/W) + 3 callback |
| Callback-типы | 3 — `DRAWSTATEPROC`, `MSGBOXCALLBACK`, `MONITORENUMPROC` (+ dedup `WNDPROC`) |
| `#define`-константы (эмиттировано) | 1770 (из 1776 строк `#define` с значением: минус 2 дубля и 4 тип-алиаса `WINELIB_NAME_AW`) |
| из них generic `WINELIB_NAME_AW` = A-вариант | 21 (`IDI_APPLICATION`…`IDC_HELP`) |
| Дубли в оригинале, пропущены | 2 — `SPI_SETDRAGFULLWINDOWS`, `SPI_GETDRAGFULLWINDOWS` (каждый определён дважды: строки 2107–2108 и 2127–2128) |
| extern-функции | 5 — `SYSTEM_KillSystemTimer`, `GetSysColorPen`, `LoadMessageA`, `LoadMessageW`, `ScreenSwitchEnable16` |
| Хелперы макросов | 2 — `POINTSTOPOINT`, `POINTTOPOINTS` (функции) |
| dedup-типы из `windef.h` (локально) | ~40 алиасов + `POINT`/`POINTS`/`POINT16`/`RECT` (структуры) + `TRUE`/`FALSE`/`UINT_MAX` |

Типы констант: `u32` — 1585, `i32` — 101 (отрицательные и семейства `HT*`/`WH_*`/`GW_*`/`GWL_*`/`GWW_*`/`DWL_*`/`GCL_*`/`GCW_*`/`DISP_CHANGE_*`/`IDHOT_*`), `LPSTR` — 43, `LPWSTR` — 21, `HBITMAP` — 11, `HWND` — 6, прочие — остаток.
Касты в оригинале: `((HWND)...)` → `HWND` (=`c_uint`, non-STRICT), `-1` → `0xFFFF_FFFF`; `((HBITMAP)...` аналогично; `MAKEINTRESOURCEA/W(n)` → `n as LPSTR/LPWSTR`; `WC_DIALOG` → `0x8002 as LPSTR`; `CW_USEDEFAULT` → `INT = -2147483648`; `WHEEL_PAGESCROLL` → `UINT_MAX`.

## Ключевые решения (отступления от буквы оригинала)

1. **Модель данных — как W3-B102** (non-STRICT ветка `windef.h` этого дерева): `HANDLE = UINT = c_uint`, `DWORD = c_ulong`, `LONG/LPARAM/LRESULT = c_long`, `WPARAM = UINT`, `WIN_BOOL = c_int`. STRICT нигде не определён. На LP64 `long` 64-битный → структуры с `LONG`/`DWORD` шире Win32-ABI (см. NEEDS: у W3-B118 выбрана противоположная i32-модель).
2. **Упаковка**: `#include "pshpack1.h"` (стр. 9) — прагма в этом дереве закомментирована (`//#pragma pack(1)`), глобальной pack(1) нет → обычный `#[repr(C)]`. Только структуры с `WINE_PACKED`-полями — `#[repr(C, packed)]`, без derive (ссылки на поля packed невалидны).
3. **Generic A/W-имена**: в `windef.h` этого дерева `DECL_WINELIB_TYPE_AW` — пустой макрос, `WINELIB_NAME_AW` — ошибочный токен «must_be_suffixed». Как в W3-B118 generic сделан алиасом на A-вариант (16 типов + 21 константа + 4 тип-алиаса диалоговых шаблонов). Это расхождение с буквальной сборкой loader'а, помечено в шапке `lib.rs`.
4. **Макрос-алиасы конца файла** (строки 2895–2908: `EnumTaskWindows→EnumThreadWindows`, `OemToAnsi→OemToChar`, `AnsiToOem→CharToOem` и т.д.) символов не создают: целевые функции в этом заголовке не объявлены. В Rust — только комментарий со списком, без invented-сигнатур.
5. `POINTSTOPOINT`/`POINTTOPOINTS` — обычные функции (сигнатуры invented, задокументированы): `pts: u32` биты / `POINT -> u32`.

## NEEDS

- **Dedup windef**: все помеченные `dedup(windef.h)` типы заменить каноническими при слиянии; заодно решить единую модель `HANDLE` (указатель STRICT vs `UINT`) и ширину `LONG`/`DWORD` (LP64 `c_long/c_ulong` здесь vs Win32 i32/u32 у W3-B118) — размеры `POINT`/`MSG`/`WINDOWPLACEMENT` и т.д. от этого зависят.
- **Generic AW-имена** (п.3 выше): на дедупе решить — оставить A-алиасы или убрать в пользу буквального no-op/error-token оригинала.
- **extern-линковка**: `GetSysColorPen`/`LoadMessageA/W` — USER32; `SYSTEM_KillSystemTimer` (SYSTEM.3) и `ScreenSwitchEnable16` — внутренние Wine-16-битные символы, в USER32 их нет. Нужен `#[link]`/cfg у интегратора или исключение внутренних из линковки.
- **Packed-структуры**: `WINDOWPLACEMENT`/`DRAWITEMSTRUCT`/`DRAGINFO` — поля читать только копированием (`addr_of!`/чтение по значению), derive нет.
- В оригинале объявлены только эти 5 функций — остальной Win32 USER API (`CreateWindow`, `MessageBox`, …) в этом обрезанном MPlayer-заголовке отсутствует как класс; портировать неоткуда.
- `MENUTEMPLATE = VOID` (`c_void`) — неполный тип, только для алиасов вида `LPMENUTEMPLATE = *mut PVOID`.
