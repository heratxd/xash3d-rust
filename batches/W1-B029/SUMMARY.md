# W1-B029 — `xash3d/common/screenfade.h` → Rust (standalone crate `w1_b029`)

## Файлы
- `Cargo.toml` — package `w1_b029`, edition 2021, zero deps.
- `src/lib.rs` — порт + inline `#[cfg(test)]` smoke-тесты (size/default).
- `tests/screenfade.rs` — интеграционные тесты.
- `SUMMARY.md` — этот файл.

## API (5 публичных элементов)
- **`screenfade_s` (`#[repr(C)]`, derive Debug/Default/Clone/Copy/PartialEq)** —
  все 9 полей в C-порядке, с C-именами и типами:
  `fadeSpeed/fadeEnd/fadeTotalEnd/fadeReset: f32`,
  `fader/fadeg/fadeb/fadealpha: byte`,
  `fadeFlags: i32`.
  Layout: size 24, align 4; offsets `fadeSpeed=0, fadeEnd=4, fadeTotalEnd=8,
  fadeReset=12, fader=16, fadeg=17, fadeb=18, fadealpha=19, fadeFlags=20`.
- **`screenfade_t`** — алиас `screenfade_s` (C: `typedef struct screenfade_s ... screenfade_t`).
- **`byte = u8`** — локальный алиас C-`byte`, помечен `integrator: dedup`.
- **`screenfade_s::new(...)`** — `const fn`, все 9 полей аргументами в C-порядке.
- **`rgba()` / `set_rgba([byte; 4])`** — массивный вид `[r, g, b, a]` fade-цвета.
  Внимание: в C поля-массива `rgba` **нет** — цвет задан четырьмя отдельными
  полями `fader/fadeg/fadeb/fadealpha`; они сохранены как в оригинале, массив
  даёт только аксессор (layout от этого не меняется).

Констант, макросов и функций в исходном заголовке нет — портировать нечего.

## NEEDS (для интегратора)
- integrator: dedup `byte` → общий тип основного крейта (здесь локальный `u8`, помечен в коде).
- Имена полей сохранены C-стилем (`fadeSpeed` и т.д., `#![allow(non_snake_case)]`) —
  при интеграции по желанию переименовать в snake_case одним проходом по потребителям.

## Проверка
- `cargo test`: **6 passed, 0 failed** (0 doc-tests, без warning'ов).
  Покрыто: layout (size 24 / align 4 / все 9 offsets), `Default` = все нули,
  roundtrip всех полей через `new`, roundtrip `rgba()`/`set_rgba()`,
  `byte == u8`, struct literal + Copy.
