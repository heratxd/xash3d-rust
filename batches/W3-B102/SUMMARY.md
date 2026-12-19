# W3-B102 — xash3d/loader/wine/driver.h

Порт одного заголовка (110 строк) в Rust, пакет `w3_b102`, edition 2021,
ноль зависимостей. Только `#[repr(C)]`-структуры, константы и extern-объявления.

## API

### Константы (41)

- `MMSYSERR_BASE` (=0) и `MMSYSERR_NOERROR`…`MMSYSERR_LASTERROR` (0–11, с шагом 1;
  `LASTERROR` == `INVALPARAM` == 11) — тип `u32`.
- `DRV_LOAD`(0x1), `DRV_ENABLE`(0x2), `DRV_OPEN`(0x3), `DRV_CLOSE`(0x4),
  `DRV_DISABLE`(0x5), `DRV_FREE`(0x6), `DRV_CONFIGURE`(0x7),
  `DRV_QUERYCONFIGURE`(0x8), `DRV_INSTALL`(0x9), `DRV_REMOVE`(0xA),
  `DRV_EXITSESSION`(0xB), `DRV_EXITAPPLICATION`(0xC), `DRV_POWER`(0xF;
  0xD/0xE в оригинале отсутствуют — не выдумывал), `DRV_RESERVED`(0x0800),
  `DRV_USER`(0x4000) — `u32`.
- `DRVCNF_CANCEL`(0)/`DRVCNF_OK`(1)/`DRVCNF_RESTART`(2),
  `DRVEA_NORMALEXIT`(1)/`DRVEA_ABNORMALEXIT`(2), `DRV_SUCCESS`(1)/`DRV_FAILURE`(0),
  `GND_FIRSTINSTANCEONLY`(0x1)/`GND_FORWARD`(0)/`GND_REVERSE`(0x2) — `u32`.
- `WINE_GDF_EXIST`(0x80000000), `WINE_GDF_16BIT`(0x10000000) — тип `DWORD`
  (тип возврата `GetDriverFlags`).

### Структуры (3) + указатели (3)

- `DRVCONFIGINFO16 { dwDCISize: DWORD, lpszDCISectionName: LPCSTR, lpszDCIAliasName: LPCSTR }`,
  алиас `LPDRVCONFIGINFO16 = *mut DRVCONFIGINFO16`.
- `DRVCONFIGINFO { dwDCISize: DWORD, lpszDCISectionName: LPCWSTR, lpszDCIAliasName: LPCWSTR }`,
  алиас `LPDRVCONFIGINFO`.
- `DRIVERINFOSTRUCT16 { length: UINT16, hDriver: HDRVR16, hModule: HINSTANCE16, szAliasName: [CHAR; 128] }`
  (размер 134, выравнивание 2, поля по смещениям 0/2/4/6), алиас
  `LPDRIVERINFOSTRUCT16`.

### Функции (12, блок `extern "C"`)

`DefDriverProc16`, `DefDriverProc`, `OpenDriver16`, `OpenDriverA`, `OpenDriverW`,
`CloseDriver16`, `CloseDriver`, `SendDriverMessage16`, `SendDriverMessage`,
`GetDriverModuleHandle16`, `GetDriverModuleHandle`, `GetDriverFlags` —
с точными C-сигнатурами (имена параметров как в оригинале) из `driver.h:83-103`.
`WINAPI` (`__stdcall`) на x86_64 в `windef.h` — пустой макрос, поэтому
везде `extern "C"`. Символа `OpenDriver` нет: `#define OpenDriver
WINELIB_NAME_AW(OpenDriver)` в этом дереве раскрывается в заведомо ошибочный
токен и заставляет выбрать суффикс `_A`/`_W`.

### Dedup-типы (17, локальные копии из wine/windef.h, помечены `integrator: dedup`)

`DWORD`=c_ulong (`unsigned long`), `UINT`=c_uint, `CHAR`=c_char, `WCHAR`=u16,
`LPCSTR`=`*const CHAR`, `LPCWSTR`=`*const WCHAR`, `LPARAM`=`LRESULT`=c_long,
`UINT16`=u16, `HANDLE`=UINT (ветка без `STRICT`), `HDRVR`=`HINSTANCE`=`HANDLE`,
`HMODULE`=`HINSTANCE`, `HANDLE16`=UINT16, `HDRVR16`=`HINSTANCE16`=`HANDLE16`,
`HMODULE16`=`HINSTANCE16`.

## NEEDS

- **Определения функций не портированы** (в заголовке их нет): линковка
  должна предоставить оригинальный Wine `driver.c` (в этом дереве .c-файлов
  wine/ нет) — 12 символов выше. Без неё обращения к ним дадут undefined
  symbol; сам крейт — библиотека объявлений (+ тесты на константы/layout).
- **Dedup**: 17 типов из `windef.h`/`windef16.h` повторены локально; при
  слиянии заменить каноническими из общего windef-порта (особое внимание —
  `HANDLE`: здесь не-STRICT `u32`, в STRICT-портах может оказаться
  указателем на непрозрачную структуру).
- **Ширина `long`/`unsigned long`**: `DWORD`/`LPARAM`/`LRESULT` — хостовые
  `c_ulong`/`c_long` (LP64 Linux x86_64, как собирается loader). На целевой
  Win32-границе (LLP64) и i386 те же C-типы 32-битные: `DRVCONFIGINFO{,16}`
  и сигнатуры с `DWORD`/`LPARAM` на этой границе уже. Интегратор решает,
  нужен ли 32-битный вариант (или `extern "stdcall"` под i386, где
  `__stdcall` в windef.h не пустой).
- Тесты (PASS 1): файлы только записаны, `cargo test` не запускался —
  проверка на стороне оркестратора.

## FIX PASS — E0277 `[i8; 128]: Default` not satisfied

- **Причина**: `#[derive(Default)]` на `DRIVERINFOSTRUCT16` требовал
  `Default` для `[CHAR; 128]` (`CHAR = c_char = i8`), а в std он
  реализован только для массивов длиной ≤32.
- **Фикс** (только `src/lib.rs`): `Default` убран из derive именно этой
  структуры, добавлен минимальный ручной `impl Default` с той же
  семантикой derive: `length`/`hDriver`/`hModule` = 0,
  `szAliasName: [0; 128]`. Остальные derive/структуры/константы и
  сигнатуры не тронуты; layout не изменился.
- **Проверка**: `cargo test` — GREEN, **7 passed; 0 failed; 0 ignored**
  (+ 0 doc-tests). Существующий тест `driverinfostruct16_layout`
  по-прежнему использует `DRIVERINFOSTRUCT16::default()`.
