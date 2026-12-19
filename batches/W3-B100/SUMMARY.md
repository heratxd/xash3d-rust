# W3-B100 — xash3d/loader/wine/basetsd.h

Источник: `/home/heratxd/dev/xash3drust/xash3d/loader/wine/basetsd.h` (152 строки, модифицированная версия Wine `basetsd.h` из MPlayer).
Файлов: 3 (`Cargo.toml`, `src/lib.rs`, `SUMMARY.md`). Зависимостей: 0. FIX PASS: `cargo test` GREEN (5 passed, 0 failed).

В оригинале нет функций и структур — только `typedef`-ы и `#define`-константы. `#include "config.h"` (строка 14) не используется ни одним символом заголовка и не портируется.

## API

- Примитивы (строки 30–67, ветка `__INTEL_COMPILER` даёт те же ширины): `__int8`=`i8`, `__uint8`=`u8`, `__int16`=`i16`, `__uint16`=`u16`, `__int32`=`i32`, `__uint32`=`u32`, `__int64`=`i64`, `__uint64`=`u64` — integrator: dedup, локальные (канон — `iN/uN` или `libc::c_*` мейн-крейта). Plain `char` на x86/Linux знаковый → `i8`.
- Всегда 32 бита (строки 69–85): `LONG32`/`PLONG32`, `ULONG32`/`DWORD32`/`UINT32` + `*mut`-aliases `PULONG32`/`PDWORD32`/`PUINT32`. Закомментированные в оригинале `INT32`/`PINT32` (строки 72, 75) намеренно отсутствуют — дословно как в оригинале.
- Всегда 64 бита (строки 87–103): `LONG64`/`INT64` + `PLONG64`/`PINT64`; `ULONG64`/`DWORD64`/`UINT64` + `PULONG64`/`PDWORD64`/`PUINT64`.
- Ветка `_WIN64` (строки 107–126) — модуль `win64`, безусловно: `INT_PTR`/`PINT_PTR`=`i64`/`*mut`, `UINT_PTR`/`PUINT_PTR`=`u64`, `LONG_PTR`=`i64`, `ULONG_PTR`/`DWORD_PTR`=`u64` (+указатели); `HALF_PTR`/`UHALF_PTR`=`i32` (обе, строка 116–117); константы `MAXINT_PTR`=`i64::MAX`, `MININT_PTR`=`i64::MIN` (бит `0x8000…`), `MAXUINT_PTR`=`u64::MAX`, `MAXHALF_PTR`=`i32::MAX`, `MINHALF_PTR`=`i32::MIN` (бит `0x80000000`), `MAXUHALF_PTR: u32 = u32::MAX` (`0xffffffff`; unsigned-литерал макроса, см. NEEDS).
- Ветка без `_WIN64` (строки 127–146, `FIXME: defined(_WIN32)`) — модуль `win32`, безусловно: `INT_PTR`=`i32`, `UINT_PTR`=`u32`, `LONG_PTR`=`i32`, `ULONG_PTR`/`DWORD_PTR`=`u32` (+указатели); `HALF_PTR`=`i16`, `UHALF_PTR`=`u16`; константы `MAXINT_PTR`=`i32::MAX`, `MININT_PTR`=`i32::MIN`, `MAXUINT_PTR`=`u32::MAX`, `MAXUHALF_PTR`=`u16::MAX`, `MAXHALF_PTR`=`i16::MAX`, `MINHALF_PTR`=`i16::MIN` (бит `0x8000`).
- Top-level (выбор ветки): `INT_PTR`, `PINT_PTR`, `UINT_PTR`, `PUINT_PTR`, `HALF_PTR`, `PHALF_PTR`, `UHALF_PTR`, `PUHALF_PTR`, `LONG_PTR`, `PLONG_PTR`, `ULONG_PTR`, `PULONG_PTR`, `DWORD_PTR`, `PDWORD_PTR` и константы `MAXINT_PTR`, `MININT_PTR`, `MAXUINT_PTR`, `MAXHALF_PTR`, `MINHALF_PTR`, `MAXUHALF_PTR` — re-export из `win64` при `target_pointer_width = "64"`, иначе из `win32` (аналог `#ifdef _WIN64`/`#else`).
- После ветвления (строки 149–150): `SSIZE_T`=`INT_PTR` + `PSSIZE_T`, `SIZE_T`=`UINT_PTR` + `PSIZE_T`.

Модели: ILP32=Win32/32-бит Unix; LP64=Linux x86_64 (`int` 32, `long`/указатель 64); P64/LLP64=Win64 (`int`/`long` 32, указатель 64). На целевой LP64/Linux-платформе активна ветка `win64`, и размеры top-level `SIZE_T`/`SSIZE_T` совпадают с нативными `usize`/`isize`; ветка `win32` доступна модулем `win32` для проверки/эмуляции 32-битной модели на любом таргете.

Итого: 44 top-level type-alias (включая `*mut`-алиасы и выбранную ветку) + обе ветки целиком в модулях (14 типов + 6 констант каждая), 6 top-level констант, 0 функций.

## NEEDS

- Dedup при центральной дедупликации: примитивы `__int8…__uint64` и все алиасы (`LONG32…`, `SIZE_T`/`SSIZE_T` → `usize`/`isize` по размеру) заменить каноническими типами мейн-крейта/libc, если они там уже есть; помечены `integrator: dedup` в коде.
- Дословная странность оригинала: в ветке `_WIN64` `UHALF_PTR` — знаковый `__int32` (строка 117) при `MAXUHALF_PTR = 0xffffffff`. Сохранено как есть (`UHALF_PTR=i32`, константа типизирована `u32`); интегратору решить, чинить ли до `__uint32` в потребителях.
- `MININT_PTR`/`MINHALF_PTR` в C — положительные hex-литералы битовых шаблонов; в Rust это `MIN`-константы целевых типов (совпадение проверяется кастом `as u64/u32/u16` в тестах; `to_bits()` в Rust есть только у float-типов — E0599 для `i32/i16/i64`, FIX PASS заменён кастом с тем же бит-шаблоном).
- `config.h` не нужен: заголовок из него ничего не берёт.
- Тесты: 5 шт., `cargo test` GREEN после FIX PASS (было 4×E0599 `to_bits` на `i64/i32/i16` в тестах `win64_branch_exact`/`win32_branch_exact` — заменены на `as u64/u32/u16`). Тесты покрывают ширины примитивов/всегда-32/64, обе ветки (`win64`/`win32`) целиком и соответствие top-level ширине указателя таргета.
