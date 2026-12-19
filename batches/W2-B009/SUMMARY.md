# W2-B009 — `xash3d/engine/shake.h` → Rust (crate `w2_b009`)

Batch W2-B009: один файл `xash3d/engine/shake.h` (51 строка) портирован
в standalone crate `/home/heratxd/dev/xash3drust/batches/W2-B009/`
(package `w2_b009`, edition 2021, ZERO deps). Касался только
`batches/W2-B009/`.

## Файлы
- `Cargo.toml` — package `w2_b009`, edition 2021, ноль зависимостей.
- `src/lib.rs` — порт модуля (типы/константы/`extern`-глобалы).
- `tests/api.rs` — 6 интеграционных тестов.
- `SUMMARY.md` — этот файл.

## API

Заголовок — wire-структуры сетевых user-message'ей «ScreenShake» и
«ScreenFade», 5 флагов `FFADE_*` и 2 `extern int`-глобалы id сообщений.
Функций / макросов-функций в оригинале нет (FIXED-декодинг живёт в
`cl_parse.c`, сюда не перенесён). C-имена сохранены дословно
(`#![allow(non_camel_case_types, non_snake_case, non_upper_case_globals)]`).

| Сущность (C) | Rust |
|---|---|
| `typedef unsigned char byte;` (`xash3d_types.h`) | `pub type byte = u8;` — локально, `integrator: dedup with types.rs` |
| `extern int gmsgShake;` | `pub static mut gmsgShake: i32 = 0` |
| `extern int gmsgFade;` | `pub static mut gmsgFade: i32 = 0` |
| `FFADE_IN`/`FFADE_OUT`/`FFADE_MODULATE`/`FFADE_STAYOUT`/`FFADE_LONGFADE` | 5 × `pub const …: i16` = `0x0000`/`0x0001`/`0x0002`/`0x0004`/`0x0008` (тип `i16` = C `short fadeFlags`) |
| `ScreenShake { amplitude, duration, frequency: unsigned short }` | `#[repr(C)] pub struct ScreenShake` (3 × `u16`) |
| `ScreenFade { duration, holdTime: unsigned short; fadeFlags: short; r,g,b,a: byte }` | `#[repr(C)] pub struct ScreenFade` (`u16, u16, i16, byte×4`; поля `holdTime`/`fadeFlags` дословно) |

Derives у обеих структур: `Debug, Clone, Copy, Default, PartialEq, Eq, Hash`.
`Default` = C zero-init.

### Layout (проверен gcc, Linux x86_64, до записи тестов)
- `ScreenShake`: size 6, align 2; `amplitude`@0, `duration`@2, `frequency`@4.
  FIXED 4.12 (`amplitude`, `duration`), FIXED 8.8 (`frequency`).
- `ScreenFade`: size 10, align 2; `duration`@0, `holdTime`@2, `fadeFlags`@4,
  `r`@6, `g`@7, `b`@8, `a`@9. FIXED 4.12 (`duration`, `holdTime`).

### Зависимости
- `byte` — локальный алиас `u8`, помечен `integrator: dedup with types.rs`.
- `Vec3` / `vec3_t` в заголовке не встречается — не нужен.
- `unsafe` в `src/lib.rs` нет; `unsafe` только в тесте на `static mut`.

## Тесты
`cargo test`: **6 passed, 0 failed** (0 unit, 6 интеграционных, 0 doc),
ворнингов нет. Покрытие: значения/непересечение битов `FFADE_*`, layout
обеих структур (`size_of`/`align_of`/`offset_of!` против gcc),
`Default`-zero-init, roundtrip полей и флагов, zero-init и мутация
`gmsgShake`/`gmsgFade`.

## NEEDS
- `integrator: dedup with types.rs` — `byte`-алиас заменить каноническим
  типом main-crate при интеграции.
- `gmsgShake` / `gmsgFade`: в дереве `xash3d/` определений и использований,
  кроме объявления в самом `shake.h`, не нашлось (регистрация msg'ей идёт
  через `pfnHookUserMsg("ScreenShake"/"ScreenFade", …)` в `cl_game.c`) —
  интегратору решить владение: оставить `static mut i32` или завести в
  реестре user-message движка.
- `FFADE_*` портированы как `i16` под поле `fadeFlags: short`; если
  main-crate хранит флаги в `i32` (как runtime `screenfade_s`), значения
  совместимы, тип констант при интеграции уточнить.
