# W3-B210 — minbase_endian.h -> Rust

Источник: `xash3d/mainui/miniutl/minbase_endian.h` (187 строк).
Крейт: `batches/W3-B210/` (`w3_b210`, edition 2021, zero deps, `src/lib.rs`).

## API done (дословно из C++, bswap-семантика REAL)

Базовые свапы (шаблоны `WordSwapC`/`DWordSwapC`/`QWordSwapC`, строки 21-68;
`#define WordSwap/...` строки 70-72) — трейты + generic-функции:

- `WordSwapC` (impl `u16`, `i16`): `word_swap_c<T>(w)`, алиас `word_swap<T>`.
  Тело: `(temp << 8) | (temp >> 8)` == `swap_bytes()`.
- `DWordSwapC` (impl `u32`, `i32`, `f32`): `dword_swap_c<T>(dw)`, алиас `dword_swap<T>`.
  Тело: `__builtin_bswap32` == `swap_bytes()`; для `f32` — побитово через
  `to_bits().swap_bytes()` (именно так `BigFloat` применяет `DWordSwap` к float).
- `QWordSwapC` (impl `u64`, `i64`, `f64`): `qword_swap_c<T>(dw)`, алиас `qword_swap<T>`.
  Тело: `__builtin_bswap64` == `swap_bytes()`.

`Big*`/`Little*` конверсии (макросы LE/BE веток, строки 84-114, + runtime-fallback
#else ветка строки 120-131). На LE хосте `Big*` = swap, `Little*` = identity;
на BE — наоборот. В Rust обе ветки тождественно дают `to_be()`/`to_le()`:

- `big_int16(i16)`, `big_word(u16)`, `big_int32(i32)`, `big_dword(u32)`,
  `big_qword(u64)`, `big_float(f32)` (побитово: `from_bits(to_bits().to_be())`).
- `little_int16(i16)`, `little_word(u16)`, `little_int32(i32)`, `little_dword(u32)`,
  `little_qword(u64)`, `little_float(f32)`.

Load/Store little-endian (строки 135-185; BE-ветка — byte-reverse intrinsics
`__lwbrx/__stwbrx/__ldbrx/__stdbrx` (PS3) и `__loadwordbytereverse` и т.д.,
остальные — `LittleDWord(base[i])`). Итоговая семантика одна: значение из
памяти как little-endian == `to_le()` поверх хост-значения:

- `load_little_dword(&[u32], idx) -> u32`, `store_little_dword(&mut [u32], idx, u32)`.
- `load_little_int64(&[u64], idx) -> u64`, `store_little_int64(&mut [u64], idx, u64)` —
  в C++ есть только в BE-ветке (строки 146-154, 165-173); здесь безусловно.

Константы порядка байтов (строки 75-77): `LITTLE_ENDIAN = 4321`, `BIG_ENDIAN = 1234`,
`BYTE_ORDER` (по `cfg!(target_endian)`).

## API stub (dedup, локально в этом файле — НЕ настоящие кросс-крейтовые типы)

Помечены `dedup` в коде: type-алиасы `Int16`/`Uint16`/`Int32`/`Uint32`/`Int64`/`Uint64`
(`typedef` из `miniutl.h:171-178`) и константы `LITTLE_ENDIAN`/`BIG_ENDIAN`/`BYTE_ORDER`.

## NEEDS (на дедуп у оркестратора)

- Свести dedup-алиасы `Int16..Uint64` и константы `LITTLE_ENDIAN`/`BIG_ENDIAN`/
  `BYTE_ORDER` с общими типами miniutl-крейтов (имена в C++ — `int16`/`uint16`/…,
  здесь CamelCase-алиасы поверх примитивов `i16`/`u16`/…).
- NB баг исходника: generic BE-подветка `LoadLittleInt64`/`StoreLittleInt64`
  считает байтовое смещение как `nWordIndex<<2` (строки 167, 172) — для 64-бит
  должно быть `<<3`; PS3-подветка использует указательную арифметику верно.
  В Rust индекс — элемент слайса, баг не воспроизведён (семантика как у
  `__ldbrx/__stdbrx`).
- `QWordSwapC` в исходнике ассертит `sizeof(dw) == sizeof(uint64)` — всегда true
  (параметр уже `uint64` по типу макрос-вызова); воспроизводить нечего.
- Выход за границы в `load/store_*` — паника слайса вместо UB в C++.
- `LoadLittleInt64`/`StoreLittleInt64` на LE-хосте в C++ отсутствуют; в Rust
  доступны всегда (backend-agnostic). Если вызывающим нужны только dword —
  лишнего API не добавлялось сверх исходного набора имён.

## Counts

- Файлов: 3 (Cargo.toml, src/lib.rs, SUMMARY.md)
- Публичных API: 3 трейта (`WordSwapC`/`DWordSwapC`/`QWordSwapC`, 8 impl) +
  6 generic-функций (`*_swap_c` + алиасы `*_swap`) + 12 конверсии `big_*`/`little_*`
  + 4 load/store + 3 константы порядка байтов
- Тестов: 9 (`#[cfg(test)]` в lib.rs), локально зелёные
- dedup-типов: 6 type-алиасов + 3 константы
- Зависимостей crate: 0
