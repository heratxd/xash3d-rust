# W3-B227 — порт `xash3d/ports/msvc6/stdint.h` (260 строк)

MSVC6-шим `stdint.h` (Chemeris, ISO C9x/WG14 N1124): для MSVC `< 1600`
(до VS2010), когда своего `<stdint.h>` ещё не было; файл целиком под
`#ifndef XASH_SDL` и `#error` без `_MSC_VER`. В Rust это не порт логики,
а таблица имён: типы = `core`-примитивы, лимиты = `MIN`/`MAX` примитивов,
`INT*_C`-макросы = макросы приведения.

## Что сделано (`src/lib.rs`, 0 зависимостей)

- Типы (28 alias'ов): exact (`int8_t`..`uint64_t`), least и fast
  (в шиме — typedef на exact, так и оставлено), `intptr_t`/`uintptr_t`,
  `intmax_t`/`uintmax_t`. Имена сохранены как в C (`#[allow(non_camel_case_types)]`).
- Лимиты-константы (51): exact, least, fast, `INTPTR_*`/`UINTPTR_MAX`,
  `INTMAX_*`/`UINTMAX_MAX`, `PTRDIFF_*`, `SIG_ATOMIC_*`, `SIZE_MAX`,
  `WCHAR_*`, `WINT_*`.
- Констант-макросы (10): `INT8_C!`..`UINT64_C!`, `INTMAX_C!`, `UINTMAX_C!`
  (в оригинале — склейка `val##i8`/`val##ui64`; здесь `(v as int8_t)` и т.п.).
- Тесты (6): размеры/тождество типов ядру, least=fast=exact,
  `intptr_t` = размер указателя, лимиты = `MIN`/`MAX` примитивов,
  макросы дают верное значение и тип.

## API mapping (C -> Rust vs std/core)

| C | Rust core | Комментарий |
|---|---|---|
| `int8_t`..`uint64_t` | `i8`..`u64` | exact-width, без изменений |
| `int_least{8..64}_t`, `uint_least*_t` | = exact | как `typedef` в шиме |
| `int_fast{8..64}_t`, `uint_fast*_t` | = exact | как `typedef` в шиме — см. NEEDS про Linux |
| `intptr_t` / `uintptr_t` | `isize` / `usize` | в шиме `_WIN64`=>i64/u64, иначе i32/u32; `isize/usize` совпадают всегда |
| `intmax_t` / `uintmax_t` | `i64` / `u64` | greatest на MSVC = 64 бита |
| `INT8_MIN`..`UINT64_MAX` | `i8::MIN`..`u64::MAX` | макросы `_I8_MIN`/`_UI64_MAX` MSVC = MIN/MAX Rust |
| `INT_LEAST*`, `INT_FAST*` | = exact-лимиты | как `#define` в шиме |
| `INTPTR_MIN/MAX`, `UINTPTR_MAX` | `isize::MIN/MAX`, `usize::MAX` | по ширине указателя |
| `INTMAX_*`, `UINTMAX_MAX` | `i64/u64` MIN/MAX | |
| `PTRDIFF_MIN/MAX` | `isize::MIN/MAX` | |
| `SIG_ATOMIC_MIN/MAX` | `i32::MIN/MAX` | `INT_MIN/INT_MAX` из `<limits.h>`; отдельного `sig_atomic_t` в Rust нет |
| `SIZE_MAX` | `usize::MAX` | |
| `WCHAR_MIN/MAX`, `WINT_MIN/MAX` | `0` / `u16::MAX` (`u16`) | Windows-faithful (`_UI16_MAX`); см. Linux ниже |
| `INT8_C(v)`..`UINT64_C(v)` | `INT8_C!(v)`.. | суффикс C -> `as`-приведение; тип литерала в Rust и так выводится |
| `INTMAX_C` / `UINTMAX_C` | `INT64_C!` / `UINT64_C!` | `#ifndef`-антиboost-гарды не нужны |

Не портировано (бессмысленно в Rust): гарды `_MSC_VER`/`_WIN64`/`_W64`,
`#error` "only MSVC", `extern "C"`-обёртка `<wchar.h>`, ветка
`_MSC_VER >= 1600` (системный `<stdint.h>`), `__STDC_LIMIT_MACROS` /
`__STDC_CONSTANT_MACROS` (в Rust лимиты и константы безусловны),
`XASH_SDL`-гард.

## Релевантность для Linux-таргета

Практически нулевая для сборки: на Linux `stdint.h` системный (glibc),
а в Rust `i8`..`u64`/`isize`/`usize` есть в `core` изначально — этот шим
существовал только чтобы дать MSVC6 то, что Linux/macOS давали всегда.
Крейт нужен лишь как слой совместимости имён для портированного кода,
ссылающегося на `int32_t`/`INT32_MIN` и т.п.

Отличия шима от Linux `<stdint.h>` (важно при интеграции на Linux):

- **fast-типы**: glibc на LP64 делает `int_fast16_t`/`int_fast32_t`
  = `long` (64 бита); в MSVC-шиме они равны exact. Этот порт повторяет
  шим, а не glibc.
- **`WCHAR_*`/`WINT_*`**: на Linux `wchar_t` — `i32` (UTF-32),
  `wint_t` — `u32`, максимумы `i32::MAX`/`u32::MAX`. Здесь оставлены
  Windows-значения `u16` (`0..=65535`) как в исходном шиме.
- **`SIG_ATOMIC_*`**: совпадает с Linux (`int` = i32) случайно, по MSVC.

## NEEDS

- Решение по `WCHAR_*`/`WINT_*` и fast-типам при слиянии в общий крейт:
  оставить Windows-faithful (как здесь) или сделать `cfg(windows)`-варианты
  с Linux-значениями `else`. Сейчас — faithful to source.
- При слиянии батчей проверить dedup имён `int8_t` и т.д. с соседними
  stdint/limits портами (другие батчи могут объявлять те же alias'ы) —
  при объединении в один крейт оставить один экземпляр.
- `intmax_t = i64`: на гипотетических 128-битных таргетах C дал бы i128;
  для x86_64/Windows/Linux это неактуально.
- FFI/зависимостей нет, `unsafe` нет. Центральный `cargo test` — за оркестратором (PASS 1: только файлы).
