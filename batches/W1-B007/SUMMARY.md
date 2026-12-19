# W1-B007 — cvardef.h

Порт `xash3d/common/cvardef.h` (38 строк) в standalone Rust crate `w1_b007` (edition 2021, zero deps, без `unsafe`).

## API

- Константы флагов (`c_int`, биты `1<<0` … `1<<9`, как в C):
  `FCVAR_ARCHIVE`, `FCVAR_USERINFO`, `FCVAR_SERVER`, `FCVAR_EXTDLL`, `FCVAR_CLIENTDLL`, `FCVAR_PROTECTED`, `FCVAR_SPONLY`, `FCVAR_PRINTABLEONLY`, `FCVAR_UNLOGGED`, `FCVAR_NOEXTRAWHITESPACE`.
- `cvar_t` (`#[repr(C)]`, `Debug`/`Default`/`Clone`/`Copy`/`PartialEq`), поля в C-порядке:
  - `name: *const c_char` — C `char *` (см. NEEDS про `*const`)
  - `string: *const c_char` — C `char *` (см. NEEDS про `*const`)
  - `flags: c_int` — битмаска `FCVAR_*`
  - `value: f32` — C `float`
  - `next: *mut cvar_t` — C `struct cvar_s *next` (следующий в списке, null — конец)
- `pub type cvar_s = cvar_t;` — оригинальный C struct-tag.

Функций/inline-хелперов в заголовке нет, поэтому конструкторы не добавлялись (только derived `Default` = нули/null). Include guard `CVARDEF_H` не портирован.

## NEEDS

- `name`/`string`: в C это мутабельные `char *` (NUL-terminated, владеет вызывающая сторона); по правилам батча портированы как `*const c_char` — размер/выравнивание/offset в `#[repr(C)]`layout от `*mut c_char` не отличаются. Интегратору: если скелет мутирует эти строки, нужен явный каст к `*mut c_char` на стороне вызова; lifetime и NUL-терминация типом не выражены (допустим null, как в `Default`/C-инициализации нулями).
- `next`: сырой указатель на следующий `cvar_t`, список null-терминирован; владением/утечками/циклами занимается вызывающая сторона (в C так же), в этом крейте никакой логики списка нет.
- Dedup: если в skeleton-крейте уже есть свой `cvar_t`/`FCVAR_*` — интегратор сливает (не держать два определения), этот крейт тогда не нужен как зависимость.
- Только `std::os::raw::{c_char, c_int}` (i8/i32 на Linux), внешних типов нет.

## Проверка

`cargo test` — 4 теста в `tests/port.rs`, все зелёные: значения/биты всех 10 флагов, layout (size 32 на 64-bit / 20 на 32-bit, align = align указателя, offsets 0/p/2p/2p+4/2p+8), `Default` = нули/null-указатели, smoke конструкции/копирования/связывания списка через `next`.
