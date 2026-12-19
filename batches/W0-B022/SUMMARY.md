# W0-B022 — `xash3d/pm_shared/pm_materials.h` → Rust (standalone crate `w0_b022`)

## Файлы
- `Cargo.toml` — package `w0_b022`, edition 2021, zero dependencies.
- `src/lib.rs` — портированный модуль + `#[cfg(test)]` тесты.
- `SUMMARY.md` — этот файл.

## API: 12 `pub const` (1 + 11)
- `CBTEXTURENAMEMAX: i32 = 13` — C: `13` («only load first n chars of name»).
- Типы текстур `CHAR_TEX_* : u8` — C char-литералы → Rust byte-литералы, значения точь-в-точь:
  - `CHAR_TEX_CONCRETE = b'C'`, `CHAR_TEX_METAL = b'M'`, `CHAR_TEX_DIRT = b'D'`,
    `CHAR_TEX_VENT = b'V'`, `CHAR_TEX_GRATE = b'G'`, `CHAR_TEX_TILE = b'T'`,
    `CHAR_TEX_SLOSH = b'S'`, `CHAR_TEX_WOOD = b'W'`, `CHAR_TEX_COMPUTER = b'P'`,
    `CHAR_TEX_GLASS = b'Y'`, `CHAR_TEX_FLESH = b'F'`.

В исходнике нет enum/struct/func — только эти 12 `#define` и include guard
`PM_MATERIALS_H` (не константа, не портируется). Полнота: все 12 активных
C-определений присутствуют со значениями, равными C.

## Тесты
`cargo test` в крейту: **3 passed, 0 failed** (0 doc-tests).
Проверены: точное значение `13`, все 11 символов по одной букве, их
различность и ASCII-верхний регистр, ASCII-коды (`'C' = 67`, `'F' = 70`).

## NEEDS
none.
