# W1-B037 — порт `xash3d/engine/customentity.h` на Rust

Источник: `xash3d/engine/customentity.h` (39 строк) → crate
`batches/W1-B037/`, пакет `w1_b037`, edition 2021, ноль зависимостей,
без `unsafe`. В файле только enum, `#define`-константы и два
function-like макроса; структур, функций и fn-pointer'ов нет вообще,
зависимых типов нет.

## API (`src/lib.rs`, 13 публичных имён)

- `BeamType` — `#[repr(i32)]` enum (размер/выравнивание = `c_int`, 4 байта):
  `BEAM_POINTS=0`, `BEAM_ENTPOINT=1`, `BEAM_ENTS=2`, `BEAM_HOSE=3`.
  В C enum анонимный (без тега) — имя `BeamType` придумано при порте.
  Методы: `ALL: [Self; 4]`, `as_c_int()`, `from_c_int(c_int) -> Option<Self>`
  (последний — конверсия из `rendermode & 0x0F`, в C `switch` без `default`);
  `Default = BEAM_POINTS`; `From<BeamType> for c_int`, `TryFrom<c_int>`.
- Плоские константы тех же имён как `c_int` (в C константы анонимного
  enum'а имеют тип `int`, вызывающий код сравнивает их с `int`-переменной):
  `BEAM_POINTS=0`, `BEAM_ENTPOINT=1`, `BEAM_ENTS=2`, `BEAM_HOSE=3`.
- Флаги `c_int`: `BEAM_FSINE=0x10`, `BEAM_FSOLID=0x20`,
  `BEAM_FSHADEIN=0x40`, `BEAM_FSHADEOUT=0x80` (старший полубайт `rendermode`).
- `beament_entity(x: c_int) -> c_int` — `x & 0xFFF`;
  `beament_attachment(x: c_int) -> c_int` — `(x >> 12) & 0xF`
  (`pub const fn`). Плюс одноимённые `#[macro_export]`-макросы
  `BEAMENT_ENTITY!` / `BEAMENT_ATTACHMENT!` — нетипизированные, как C.
  Include guard `CUSTOMENTITY_H` не портируется.

## NEEDS

- **Dedup флагов**: значения `BEAM_F*` численно совпадают с `FBEAM_*`
  из `xash3d/common/beamdef.h` (`FBEAM_SINENOISE=0x10`, `FBEAM_SOLID=0x20`,
  `FBEAM_SHADEIN=0x40`, `FBEAM_SHADEOUT=0x80`). Интегратору — оставить
  одно имя из пары на каждую маску.
- **Dedup enum-констант**: плоские `BEAM_* : c_int` и варианты
  `BeamType::BEAM_*` сосуществуют намеренно (совместимость с C `switch(int)`
  и типизированным Rust); при интеграции выбрать одно представление
  и удалить второе (значения идентичны, тесты фиксируют соответствие).
- Имя `BeamType` выдумано (анонимный enum в C) — переименовать при
  интеграции, если в скелете уже есть каноническое имя.

## Тесты

`cargo test`: **8 passed, 0 failed** (0 doc-тестов) — значения флагов
(маска 0xF0, биты по порядку), flat-константы ↔ enum, layout enum'а
(`size_of == size_of::<c_int>() == 4`), roundtrip `from_c_int`/`TryFrom`
+ отказ для `-1, 4, 0x0F, 0x10, MIN, MAX`, `beament_entity/attachment`
(границы 12 бит, encode→decode roundtrip, отрицательные входы),
`BEAMENT_*!`-макросы ↔ const fn (в т.ч. unsigned-типы), const-контекст.
