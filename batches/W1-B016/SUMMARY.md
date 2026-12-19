# W1-B016 — gameinfo.h

Порт `xash3d/common/gameinfo.h` (49 строк) в standalone Rust crate `w1_b016` (edition 2021, zero deps).

## API

- `GFL_NOMODELS: i32 = 1 << 0` — C `#define GFL_NOMODELS (1<<0)`.
- `GAMEINFO` (`#[repr(C)]`, `Debug`/`Clone`/`Copy`/`PartialEq`/`Eq`, ручной `Default` = все нули):
  - `gamefolder: [i8; 64]`, `startmap: [i8; 64]`, `trainmap: [i8; 64]`, `title: [i8; 64]`, `version: [i8; 14]` — filesystem info
  - `flags: i16` (C `short`)
  - `game_url: [i8; 256]`, `update_url: [i8; 256]`, `r#type: [i8; 64]` (C `type`, keyword Rust), `date: [i8; 64]`, `size: [i8; 64]` — about mod info
  - `gamemode: i32` (C `int`)

Layout как в C: size 980, align 4, без паддинга; offsets: gamefolder 0, startmap 64, trainmap 128, title 192, version 256, flags 270, game_url 272, update_url 528, type 784, date 848, size 912, gamemode 976 — проверено тестами (`offset_of!`).

Функций в заголовке нет, только include guard `GAMEINFO_H` (не портирован). Ручной `impl Default`: derive не работает для `[i8; 64]`/`[i8; 256]` (`Default` у массивов только до 32), default — полностью нулевая структура.

## NEEDS

none — внешних типов/зависимостей нет, локальных dedup-типов не требуется.

## Проверка

`cargo test` — 6 тестов в `tests/port.rs`, все зелёные.
