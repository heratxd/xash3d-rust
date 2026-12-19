# W1-B001 — `xash3d/common/backends.h` → Rust (crate `w1_b001`)

## Файлы
- `Cargo.toml` — package `w1_b001`, edition 2021, ноль зависимостей.
- `src/lib.rs` — порт модуля.
- `tests/api.rs` — интеграционные тесты.
- `SUMMARY.md` — этот файл.

## API: 17 `pub const i32`
Оригинал — только object-like `#define`; структур, enum'ов и функций нет,
внешних типов не требуется.

| Группа (C) | Константы (значение) |
|---|---|
| video (`XASH_VIDEO`) | `VIDEO_NULL`=0, `VIDEO_SDL`=1, `VIDEO_ANDROID`=2 |
| sound (`XASH_SOUND`) | `SOUND_NULL`=0, `SOUND_SDL`=1, `SOUND_OPENSLES`=2 |
| crashhandler (`XASH_CRASHHANDLER`) | `CRASHHANDLER_NULL`=0, `CRASHHANDLER_UCONTEXT`=1, `CRASHHANDLER_DBGHELP`=2, `CRASHHANDLER_WIN32`=3 |
| input (`XASH_INPUT`) | `INPUT_NULL`=0, `INPUT_SDL`=1, `INPUT_ANDROID`=2 |
| timer (`XASH_TIMER`) | `TIMER_NULL`=0 (not used), `TIMER_SDL`=1, `TIMER_LINUX`=2, `TIMER_WIN32`=3 |

C-имена сохранены в doc-комментариях (`/// C: \`NAME\``). Unsafe нет
(`#![forbid(unsafe_code)]`). Полнота проверена скриптом: 17 C-define ==
17 Rust-констант, missing=[], extra=[], mismatch=[].

## Тесты
`cargo test`: **6 passed, 0 failed** (0 unit, 6 интеграционных, 0 doc).

## NEEDS
none
