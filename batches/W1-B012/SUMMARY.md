# W1-B012 — `xash3d/common/entity_types.h` → Rust (crate `w1_b012`)

## Файлы
- `Cargo.toml` — package `w1_b012`, edition 2021, ноль зависимостей.
- `src/lib.rs` — порт модуля.
- `tests/api.rs` — интеграционные тесты.
- `SUMMARY.md` — этот файл.

## API: 5 `pub const i32`
Оригинал — только object-like `#define`; структур, enum'ов, typedef'ов
и функций нет, внешних типов не требуется. Поле-потребитель в C —
`entityState_t.entityType` типа `int`, поэтому тип констант `i32`.

| Константа (C) | Значение |
|---|---|
| `ET_NORMAL` | 0 |
| `ET_PLAYER` | 1 |
| `ET_TEMPENTITY` | 2 |
| `ET_BEAM` | 3 |
| `ET_FRAGMENTED` | 4 (BMODEL or SPRITE that was split across BSP nodes) |

C-имена сохранены в doc-комментариях (`/// C: \`NAME\``). Unsafe нет
(`#![forbid(unsafe_code)]`). Include guard `ENTITY_TYPES_H` не перенесён.
Полнота проверена скриптом: 5 C-define == 5 Rust-констант,
missing=[], extra=[], mismatch=[].

## Тесты
`cargo test`: **2 passed, 0 failed** (0 unit, 2 интеграционных, 0 doc).

## NEEDS
none
