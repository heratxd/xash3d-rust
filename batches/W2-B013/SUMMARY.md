# W2-B013 — `xash3d/engine/warpsin.h` → Rust (standalone crate `w2_b013`)

## Файлы
- `Cargo.toml` — package `w2_b013`, edition 2021, zero dependencies.
- `src/lib.rs` — порт + `#[cfg(test)]` тесты.
- `SUMMARY.md` — этот файл.

## Что в исходнике
Файл (53 строки) — GPL-шапка Id Software (19 строк) + голый фрагмент-инициализатор:
256 `float`-значений (строки 22–53, по 8 в строке, последнее с висячей запятой).
Объявления, типов, макросов, include guard и директив в файле нет: в C это фрагмент,
включаемый внутрь `float r_turbsin[] = { #include "warpsin.h" };`
(`engine/client/gl_warp.c:63-66`, единственный includer; `grep warpsin` по `xash3d/` — только он).
Использование: `r_turbsin[(...) & 255]` (`gl_warp.c:613,614,622,625`), запись в таблицу нигде нет.
Семантика: `WARPSIN[i] ≈ 4·sin(2πi/256)`, округление до 6 знаков; хвостового индекса 256 нет — период замыкается маской `& 255`.

## Public API: 2 const
- `pub const WARPSIN: [f32; 256]` — все 256 значений дословно (токены сверены парсингом C↔Rust: 256/256, расхождений нет), порядок и формат C (`0.000000`, `-4.000000` и т.д.) сохранены.
- `pub const R_TURBSIN: [f32; 256] = WARPSIN;` — алиас под имя includer'а `r_turbsin`.

## Тесты
`cargo test` в крейте: **4 passed, 0 failed** (doc-tests 0).
- `dimensions_and_layout` — len=256, size=1024, align=4, `R_TURBSIN == WARPSIN`.
- `spot_check_exact_c_values` — индексы 0,1,7,8,63,64,65,127,128,129,191,192,255 дословно.
- `half_wave_antisymmetry` — `WARPSIN[i+128] == -WARPSIN[i]` для всех i<128.
- `matches_four_times_sin` — все 256 против `4·sin(2πi/256)` (f64) с допуском 1e-5 (C округлён до 6 знаков).

## NEEDS (for integrator)
- Типов/`#[repr(C)]`-структур и fn-указателей в исходнике нет — портировать нечего; dep-типы отсутствуют (dedup не требуется).
- Привязать `R_TURBSIN`/`WARPSIN` к месту использования в `gl_warp.c`: C объявляет таблицу не-const (`float r_turbsin[]`), в Rust выдан `const` — при встраивании, если понадобится мутабельность (в C она не используется), сделать `static`/`let mut`-копию у includer'а.
