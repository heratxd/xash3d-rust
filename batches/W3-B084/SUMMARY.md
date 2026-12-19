# W3-B084 — loader/debug.h

Порт: `/home/heratxd/dev/xash3drust/xash3d/loader/debug.h` (12 строк) → `w3_b084`, edition 2021, zero deps.

## API

- `pub const DEBUG: bool = cfg!(debug_assertions)` — аналог `#ifdef DEBUG`.
- `TRACE!(...)` (`#[macro_export]`, `#[allow(non_snake_case)]`) — аналог `TRACE`:
  при `debug_assertions` → `print!(...)` (аналог `printf`, без авто-`\n`), иначе → `{{}}` (no-op, аргументы отбрасываются).
- `trace!(...)` — snake_case алиас `TRACE!`, та же семантика.
- `dbg_printf!(...)` (`#[macro_export]`) — аналог `dbg_printf`, та же семантика.

Типов/const/функций в исходнике нет — только два макроса. Внешних зависимостей нет.

## NEEDS

- Нет: зависимостей (`dedup` типов не требуется), типов, extern.
- Решение по сопоставлению: C-`DEBUG` отображён на `cfg!(debug_assertions)` (стандартный debug-профиль cargo). Если оркестратор захочет управление фичей `debug` вместо `debug_assertions` — заменить `#[cfg(debug_assertions)]`/`#[cfg(not(...))]` на `#[cfg(feature = "debug")]` и добавить фичу в `Cargo.toml` (сейчас фич нет).
- `TRACE` в C — object-like макрос на идентификатор `printf` (можно было передать как значение функции); в Rust перенесён как function-like макрос — вызовы вида `TRACE("...", args)` покрыты, передача как function pointer не поддерживается (в Rust не нужна).
