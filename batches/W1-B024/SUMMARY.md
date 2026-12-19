# W1-B024 — `xash3d/common/qfont.h` → Rust (crate `w1_b024`)

Источник: `xash3d/common/qfont.h` (38 строк, 1 константа, 2 структуры, без функций/глобалок).

## Файлы
- `Cargo.toml` — package `w1_b024`, edition 2021, ноль зависимостей.
- `src/lib.rs` — порт модуля.
- `tests/api.rs` — интеграционные тесты.
- `SUMMARY.md` — этот файл.

## API

| Сущность (C) | Rust | Layout |
|---|---|---|
| `#define NUM_GLYPHS 256` | `pub const NUM_GLYPHS: usize = 256` | — |
| `typedef struct { short startoffset; short charwidth; } charinfo` | `pub struct charinfo` (`#[repr(C)]`) | size 4, align 2; `startoffset: i16` @0, `charwidth: i16` @2 |
| `typedef struct qfont_s { ... } qfont_t` | `pub struct qfont_t` (`#[repr(C)]`) | size 1044, align 4, padding нет |

`qfont_t` поля в исходном порядке: `width: i32` @0, `height: i32` @4,
`rowcount: i32` @8, `rowheight: i32` @12,
`fontinfo: [charinfo; NUM_GLYPHS]` @16..1040, `data: [byte; 4]` @1040..1044.

- C-имена типов/полей сохранены (`charinfo`, `qfont_t`, `startoffset`, …),
  `short` → `i16`, `int` → `i32`.
- Derive: `Debug, Clone, Copy, PartialEq, Eq` у обеих структур.
  `Default` у `qfont_t` — ручная `impl` (C zero-init): derive не работает
  для `[charinfo; 256]` (массивы > 32 не реализуют `Default`).
- `unsafe` нет.

## Зависимости / dedup

- `byte` — локальный, из `xash3d/common/xash3d_types.h`
  (`typedef unsigned char byte`), помечен dedup:
  `pub type byte = u8;` Integrator: слить с общим типом в `types.rs`,
  локальную копию убрать.

## Тесты

`cargo test`: **6 passed, 0 failed** (0 unit, 6 интеграционных, 0 doc) —
константа/`byte`, size/align обеих структур, offsets всех полей,
`Default` = C zero-init, roundtrip полей (включая границы глифов 0/255).

## NEEDS

none

Заметка для integrator (не блокер): в C `data[4]` — плейсхолдер начала
хвостового буфера пикселей переменной длины (потребители читают из
файлового буфера со сдвигом `sizeof(qfont_t) - 4`, см.
`engine/common/imagelib/img_wad.c`); в Rust-порте оставлен фиксированный
`[byte; 4]` строго как в C-структуре, чтение хвоста — задача потребителя
по байтовому срезу.
