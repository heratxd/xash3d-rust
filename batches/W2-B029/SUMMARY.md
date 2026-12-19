# W2-B029 — `xash3d/engine/client/gamma.c` → Rust (standalone crate `w2_b029`)

## Файлы
- `Cargo.toml` — package `w2_b029`, edition 2021, zero deps.
- `src/lib.rs` — порт + inline `#[cfg(test)]` тесты.
- `tests/gamma.rs` — интеграционные тесты.
- `SUMMARY.md` — этот файл.

## Что в оригинале
Только таблицы, без OS-ramp: `BuildGammaTable(gamma, texGamma)` заполняет
статические `gammatable[256]` и `texgammatable[256]`, аксессоры
`TextureToGamma`/`TextureToTexGamma` их читают. Вызовов `SetDeviceGammaRamp`/
SDL/XRandR в файле (и в `vid_*`-потребителях) нет — grep пуст.

## API (10 публичных элементов)
- **`GammaTables` (`#[repr(C)]`, Debug/Clone/Copy/PartialEq/Eq, ручной Default)**
  — C-статики одной структурой; поля C-именами, публичные:
  `gammatable: [u8; 256]`, `texgammatable: [u8; 256]`. `new()`/`Default` = нули,
  как C `static` до первого билда.
- **`GammaTables::build_gamma_table(&mut self, gamma: f32, texGamma: f32)`** —
  C `BuildGammaTable` 1:1: clamp gamma в `[1.8, 7.0]`, texGamma в `[1.0, 15.0]`
  (литералы из `gamma.c:34`); tex-таблица `trunc(255*(i/255)^(texGamma/gamma))`,
  gamma-таблица `trunc(255*(i/255)^(2.2/texGamma) + 0.5)`. Промежуточные типы
  как в C: `i/255.f` и показатели — `f32`, сам `pow` — `f64`.
- **`build_gamma_table(gamma, texGamma) -> GammaTables`** — свободная обёртка
  «свежие таблицы одним вызовом».
- **`texture_to_gamma(b)` / `texture_to_tex_gamma(b)`** — аксессоры полей.
- **Константы:** `MIN_GAMMA=1.8`, `MAX_GAMMA=7.0` (`common.h:1101-1102`),
  `MIN_TEX_GAMMA=1.0`, `MAX_TEX_GAMMA=15.0`.
- **`byte = u8`** — локальный алиас, `integrator: dedup`.
- **`trait GammaRamp { fn apply_ramp(&self, &GammaTables) -> bool }`** —
  шов под платформенный ramp. Default-impl: no-op, `false` (таблица посчитана,
  OS-вызова нет). **`NoOpGammaRamp`** — готовый default-бэкенд.
- **`build_and_apply(&ramp, gamma, texGamma) -> (GammaTables, bool)`** —
  билд + применение через трейт.

## Точность
`bound()` повторён пословно по макросам `mathlib.h:119-121`, включая NaN
(даёт верхнюю границу) — `f32::clamp` так не делает. Spot-значения в тестах
сверены с реальным gcc-сборком исходной C-формулы; дополнительно проверено
полное совпадение: 9 комбинаций параметров × 2 таблицы × 256 значений —
0 расхождений с C.

## NEEDS (для интегратора)
- integrator: dedup `byte` → общий тип основного крейта.
- OS gamma-ramp в порт не входит (в оригинале его нет): платформенный
  `apply_ramp` (Win32/XRandR/SDL) интегратор пишет сам поверх `GammaTables`
  либо оставляет `NoOpGammaRamp` (софтверная коррекция таблицами — как сейчас).
- Глобальное состояние: C-статики заменены `GammaTables`; единый инстанс
  (аналог прежних статиков) держит владелец/рендерер, потребители
  (`gl_image`, `gl_rmain`, `gl_rlight` и др.) ходят через аксессоры.
- Имена полей/параметров C-стилем (`texgammatable`, `texGamma`) — при желании
  переименовать одним проходом по потребителям.

## Проверка
- `cargo test`: **16 passed, 0 failed** (9 unit + 7 integration, 0 doc-tests,
  без warning'ов). Покрыто: zero-init, spot-таблицы vs C (2.2/2.2 identity,
  1.8/1.8, 1.0/1.0-clamp, вне-диапазонные клампы, 2.5/2.0), монотонность и
  концы 0/255, эквивалентности клампов, NaN/+inf/−inf в `bound`, rebuild,
  default no-op ramp и кастомный `GammaRamp` через трейт.
