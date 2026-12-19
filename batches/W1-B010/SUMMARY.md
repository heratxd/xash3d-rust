# W1-B010 — порт `xash3d/common/engine_features.h`

Источник: `engine_features.h` (30 строк, только 9 `#define` вида `(1<<n)`,
n = 0..=8; фичи движка, включаемые модмейкером через колбэк
`SV_CheckFeatures`, в C — сырой `unsigned int` `host.features`).
Трогали только `batches/W1-B010/`. Крейт: пакет `w1_b010`, edition 2021,
zero deps, без `unsafe`. Зависимых типов нет, dedup не требуется.

## API (Rust, `src/lib.rs`)

| C | Rust |
|---|---|
| `ENGINE_WRITE_LARGE_COORD` … `ENGINE_THREADED_MAIN_LOOP` (9 шт.) | standalone `u32`-константы с теми же именами и значениями `(1<<0)`…`(1<<8)` |
| — (все биты сразу) | `ENGINE_FEATURES_ALL: u32 = 511` (`0x1FF`) |
| отдельный бит флага | `enum EngineFeature` (`#[repr(u32)]`, дискриминанты = C-константы): `WriteLargeCoord`, `BuildSurFMeshes`, `LoadDeluxeData`, `TransformTraceAabb`, `LargeLightmaps`, `CompensateQuakeBug`, `DisableHdTextures`, `ComputeStudioLerp`, `ThreadedMainLoop`; методы `bits()`, `bit_index()` (0..=8), `from_bits()` (только одиночный бит, иначе `None`), `name()` (имя C-константы), `flag()`, `ALL: [Self; 9]` |
| `host.features` (`unsigned int`) | `struct EngineFeatures(u32)`: ассоциированные константы с C-именами + `ALL`; `empty()`, `from_bits()`, `bits()`, `contains()`, `intersects()` (аналог `host.features & FLAG`), `has_feature()`, `insert()`/`remove()`/`toggle()` (возвращают «изменился ли набор»), `iter()` по включённым фичам в порядке бит |
| `&`, `\|` над флагами | `BitAnd`/`BitOr`/`BitXor` (+Assign), `From<EngineFeature>`, `From<EngineFeatures> for u32`, `FromIterator<EngineFeature>`, `EngineFeatureIter` |

## Семантика / отклонения

- Значения сохранены 1-в-1: биты 0..=8, у всех трёх слоёв (константы,
  enum-дискриминанты, `EngineFeatures`-константы) одни и те же числа —
  на это есть явные тесты.
- Неизвестные биты: C хранит результат `SV_CheckFeatures()` в `host.features`
  как есть, движок их просто не проверяет. Поэтому
  `EngineFeatures::from_bits()` ничего не обрезает, а `iter()` отдаёт только
  известные фичи. `Not` — тоже сырая инверсия всех 32 битов, как `~` в C,
  без маскирования по известным фичам.
- Опечатки комментариев C (`bulid`, `dedictated`) в доках исправлены,
  смысл комментариев сохранён у каждой константы.

## Тесты (13, все зелёные: 11 unit в `src/lib.rs` + 2 интеграционных в `tests/api.rs`)

Точные значения всех 9 констант и `ALL = 511`; биты — непересекающиеся
степени двойки по порядку; дискриминанты enum = C-константы; `from_bits`
enum отклоняет 0/комбинации/чужие биты; `contains`/`intersects`/
`has_feature`, аналог C-проверки `features & FLAG`; `insert`/`remove`/
`toggle` и их возвращаемое «изменился»; операторы `| & ^ !` против сырого
`u32`; `iter()` в порядке бит (полный и разрежённый наборы); неизвестные
биты сохраняются, но не итерируются; `Default` = пусто, сборка из
`EngineFeature` через `collect`.

## NEEDS

Нет. Файл самодостаточен: внешних типов нет. Сам колбэк `SV_CheckFeatures`
объявлен в другом файле (`engine/physint.h`) и в этот батч не входит —
потребитель просто оборачивает его `u32`-результат в
`EngineFeatures::from_bits()`.
