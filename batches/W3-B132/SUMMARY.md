# W3-B132 — mainui/Color.h + Color.cpp

Источник: `xash3d/mainui/Color.h` (77 строк); `Color.cpp` (14 строк) — только
GPL-баннер, логики нет (класс целиком inline в хедере).
Крейт: `w3_b132`, edition 2021, ZERO deps, `src/lib.rs`.

## API — сделано (REAL)

- `CColor { pub rgba: u32 }` + приватный `init: bool` — 1:1 с C++:
  - `CColor::new()` — `rgba=0, init=false`;
  - `CColor::from_rgba(u32)` — `init=false` **(квирк C++ сохранён:
    конструктор `init` не ставит, только `Set`/`operator=` ставят)**;
  - `to_rgba()` / `From<CColor> for u32` — `operator unsigned int()`;
  - `assign(u32) -> u32` — `operator=`: `Set` + возврат **полного**
    (немаскированного) значения;
  - `set(u32)` — `Set`: `rgba=color; init=true`;
  - `set_default(u32)` — `SetDefault`: только если `!IsOk()`;
  - `is_ok()` — `IsOk()` (флаг `init`).
- `ColorWrap<'a>` — порт приватного вложенного `CColor::ColorWrap`
  (`pub` только потому, что возвращается из публичных методов; в C++
  доступ — через `friend`):
  - `new(byte, &mut u32)`, `byte()`;
  - `get()` — `operator unsigned int()`: `(rgba >> byte*8) & 0xff`;
  - `set(value) -> u32` — `operator=`: маска `& 0xff`, запись байта с
    сохранением остальных, возврат замаскированного значения;
  - `PartialEq<u32>`, `From<ColorWrap> for u32`.
- Канальные акцессоры `CColor`: прокси-методы `r()`/`g()`/`b()`/`a()`
  (номера байт как в C++: `r=2, g=1, b=0, a=3`, т.е.
  `rgba = a<<24|r<<16|g<<8|b`), чтение `get_r/get_g/get_b/get_a`,
  запись `set_r/set_g/set_b/set_a` (= `color.r = v` в C++).
  **Квирк сохранён:** запись через прокси `init` НЕ трогает — только
  `set`/`assign` всего слова.
- Свободные хелперы `color_channel(rgba, byte)` / `color_set_channel(&mut rgba, byte, value)`
  — та же байтовая логика без прокси.
- Константы `BYTE_B=0, BYTE_G=1, BYTE_R=2, BYTE_A=3`.
- Трейты: `Debug, Clone, Copy, PartialEq, Eq, Default, From<u32>` (тот же
  `init=false` квирк).

## Dedup-трейты / локальные типы

- Внешних зависимостей нет. Локально помечены `dedup`:
  - `Byte = u8` — канон `byte` из движка (в C++ номер байта в `ColorWrap`);
  - `u32` вместо `unsigned int` — канон движкового uint-типа.

## Stub / отклонения

- Логика — не stub, вся REAL. Stub-ов нет.
- C++ поля `const ColorWrap r,g,b,a` (self-referential: прокси хранит
  ссылку на `rgba` владельца) в безопасном Rust полями быть не могут —
  заменены методами `r()/g()/b()/a()`, возвращающими `ColorWrap`,
  заимствующий `&mut self.rgba`. Синтаксис `color.r = v` заменён на
  `color.set_r(v)` / `color.r().set(v)`, чтение `color.r` — на
  `color.get_r()` / `color.r().get()`.
- `ColorWrap` с `byte > 3`: в C++ сдвиг `byte*8 >= 32` — UB; в порте —
  `assert` (паника). В штатном использовании байты только 0..=3.
- Прямая запись в публичное поле `rgba` (как в C++) по-прежнему возможна
  и, как в C++, `init` не ставит.

## NEEDS

- При дедупликации: заменить `Byte`-алиас и `u32` на канонические
  движковые `byte`/uint-типы; прокси-тип при необходимости свернуть в
  общий `ColorWrap` канона.
- Вызывающие места mainui (поля `CColor` в `Action.h`, `BaseItem.h`,
  `CheckBox.h`, `Table.h`, `Switch.h`, `PlayerModelView.h`) при порте
  переписать на `get_*`/`set_*` методы.

## Тесты

`#[cfg(test)]` в `src/lib.rs` (9 тестов): дефолт, квирк `init=false` у
конструкторов (+ `set_default` перезаписывает), раскладка байт
`b/g/r/a`, `set`/`assign`/`set_default`, маска и сохранение соседних
байт прокси, round-trip прокси, свободные хелперы, отказ при `byte>3`.
Центральный `cargo test` — за оркестратором (PASS 1: только файлы).

## DEDUP wave1

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml`).

- **Заменено (1)**: `Byte` — локальный алиас `u8` заменён на `pub use xtypes::byte as Byte;` (исходное публичное имя `Byte` сохранено, тип тождествен каноническому `byte=u8`).
- **Оставлено локально (0)**: других дублей канонических типов в файле нет (`BYTE_B/G/R/A` — channel-номера `u8`, а не типы; `CColor`/`ColorWrap` — собственные типы, в каноне отсутствуют).
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup-W3-B132 cargo test`): `test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`).

## MAINUI MENU (2026-12-19, аудит)

Аудит против `Color.h/.cpp`: REAL всё (CColor rgba+init квирк, прокси
`ColorWrap`→методы get/set). Заглушек нет; `Color.cpp` — только баннер.
Интегратор: dedup `byte` с каноном; вызывающие места переписать на
`get_*`/`set_*`.
Тесты: `9 passed; 0 failed; 0 ignored` (baseline).

