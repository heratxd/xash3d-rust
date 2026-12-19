# W3-B208 — generichash.h -> Rust

Источник: `xash3d/mainui/miniutl/generichash.h` (186 строк).
Крейт: `batches/W3-B208/` (`w3_b208`, edition 2021, zero deps, `src/lib.rs`).

## API done (REAL, дословно из C++)

- `murmur_hash3_32_len(key, len, seed, caseless)` + `murmur_hash3_32(key, seed, caseless)`
  (объявлены generichash.h:29; реализация в заголовке отсутствует —
  написана по каноническому MurmurHash3 x86_32 Austin Appleby с
  valve'овским caseless: маска `0xDFDFDFDF | ((caseless as u32) - 1)`
  на каждый блок и хвост; `false` -> `0xFFFFFFFF`, `true` -> `0xDFDFDFDF`).
- `murmur_hash3_128_array(key, seed) -> [u8; 16]` + `murmur_hash3_128(key, seed, out)`
  (generichash.h:30; канонический x86_128, 4×u32 LE; C-вариант с `int len` —
  обёртка `MurmurHash3_128`, отрицательный/выходящий len — assert вместо UB).
- `fmix32` = тело `HashInt` (финализация MurmurHash3).
- `hash_string_len` / `hash_string_caseless_len` (generichash.h:32-40, сид 1047)
  + срезовые `hash_string` / `hash_string_caseless` + `hash_str` / `hash_str_caseless`.
- `hash_string_cstr` / `hash_string_caseless_cstr` + `cstr_len` — перегрузки
  `HashString(const char*)` (generichash.h:43-51, strlen-семантика до NUL);
  в C вырезаны при `_MINIMUM_BUILD_`, в Rust есть безусловно (CRT нет).
- `hash_string_c_ptr` / `hash_string_caseless_c_ptr` (unsafe) — те же перегрузки
  по сырому `*const c_char`, нужны специализациям функторов ниже.
- `hash_int` / `hash_int64` (generichash.h:54-99) дословно; ветка
  `_MSC_VER && _M_IX86 && _MINIMUM_BUILD_` в `HashInt64` — только обход
  CRT-сдвига на 32 битах, в Rust не нужна (`h >> 32`).
- `hash_bytes_auto(bytes)` — ядро `HashItemAsBytes` (generichash.h:103-113):
  4 байта -> `HashInt(LE)`, 8 байт -> `HashInt64(LE)`, иначе MurmurHash3_32(сид 1047).
- `hash_item_as_bytes` / `hash_item` — generichash.h:104-130; C-ный
  `COMPILE_TIME_ASSERT(is_integral || is_enum || is_pointer)` выражен
  трейтом `GenericHashItem` (без реализации тип не скомпилируется).
- `hash_item_as_bytes_raw` (unsafe) — дословный C-путь по сырой памяти
  объекта (`MurmurHash3_32(&item, sizeof(item), 1047)` + реинтерпретации).
- C-имена-обёртки: `MurmurHash3_32`, `MurmurHash3_128`, `HashString`,
  `HashStringCaseless`, `HashInt`, `HashInt64`, `HashItem`, `HashItemAsBytes`.
- Константа `HASH_STRING_SEED = 1047`.

## Generic hash functors (generichash.h:133-182)

- Трейт `HashFunctor<Key> { type TargetType; fn hash; fn call }` —
  `call` = C++ `operator()(...) const`, `TargetType = u32` в каждой реализации.
- `HashFunctorDefault<T>` — общий `HashFunctor<T>` через `hash_item`
  (трейт `GenericHashItem` вместо static_assert).
- `HashFunctorUnpaddedStructure<T>` — generichash.h:173-181: хэш по сырым
  байтам (`hash_item_as_bytes_raw`), без integral-ограничения.
- `HashFunctorCharPtr` / `HashFunctorConstCharPtr` — специализации
  `HashFunctor<char*>` / `HashFunctor<const char*>` (generichash.h:144-162):
  хэш содержимого строки, не адреса. В Rust специализаций нет — отдельные
  структуры; `HashFunctorDefault<*const c_char>` хэширует адрес (важно для потребителя).
- `HashFunctorStringCaseless` (generichash.h:164-171): для C-указателей —
  caseless + strlen, для срезов/`str`/`String` — caseless по всем байтам.
- `GenericHashItem` реализован для 12 целочисленных типов, `bool`, `char`,
  `f32`, `f64`, `[u8]`, `[u8; N]`, `str`, `String`, `Vec<u8>`, `*const T`, `*mut T`
  (23 impl; указатель: 4 байта -> HashInt, 8 -> HashInt64, как C).
  Для enum — ручная реализация (дискриминант -> LE-байты), есть тест-пример.
- Caseless-семантика как в Valve: маска сбрасывает бит 5 у любого байта,
  включая пробел/цифры — это не «правильный» toupper (зафиксировано тестом).

## API stub (dedup, локально — НЕ настоящие кросс-крейтовые типы)

- `uint32 = u32`, `uint64 = u64`, `uint8 = u8` — dedup из `miniutl.h:169-178`
  (в C это typedef'ы поверх `<stdint.h>`).
- Собственно стабов нет: весь файл — самодостаточная хэш-логика, внешних
  вызовов нет. `PearsonHash` упомянут только в комментарии заголовка
  (строки 9-12) — кода в этом файле нет.

## NEEDS (на дедуп у оркестратора)

- Свести `uint32/uint64/uint8` с соседними miniutl-крейтами (utlstring,
  utlhashmap и др. тоже будут их заводить локально).
- Потребитель `CUtlHashMap` (utlhashmap.h): договориться про шейп
  `HashFunctor`-трейта (`TargetType` + `call`/`hash`) и про то, что
  строковые ключи обязаны брать `HashFunctorCharPtr`/`HashFunctorConstCharPtr`/
  `HashFunctorStringCaseless`, а не `HashFunctorDefault` (тот хэширует адрес).
- `HashItemAsBytes` в C реинтерпретирует нативную память (x86 = LE);
  порт всегда читает LE — значения совпадают с x86-оригиналом на любом хосте,
  с BE-хостом C-оригинал бы разошёлся (осознанно).
- `hash_item_as_bytes_raw` для паддящихся структур читает паддинг как C;
  вызывающий обязан гарантировать инициализированность всех байт.
- PearsonHash (pearsonshash.h) — отдельный файл/батч, здесь его нет.

## Counts

- Файлов: 3 (Cargo.toml, src/lib.rs, SUMMARY.md)
- Публичных API: 1 константа (`HASH_STRING_SEED`) + 22 snake_case функции
  (в т.ч. 2 unsafe) + 8 C-имён-обёрток + 3 dedup-алиаса типов
  + 2 трейта (`GenericHashItem`, `HashFunctor`) + 5 структур-функторов
  (`HashFunctorDefault`, `HashFunctorUnpaddedStructure`, `HashFunctorCharPtr`,
  `HashFunctorConstCharPtr`, `HashFunctorStringCaseless`)
  + 23 impl `GenericHashItem` + 14 impl `HashFunctor`
- Тестов: 10 (`#[cfg(test)]` в lib.rs)
- dedup-типов: 3 (`uint32`, `uint64`, `uint8`)
- Зависимостей crate: 0

## Проверка (PASS 1)

- `rustc --edition 2021 --test` по src/lib.rs: 10/10 тестов ok.
- Кросс-чек Rust vs независимая Python-реализация MurmurHash3 x86_32/x86_128:
  334 случая (4 сида × caseless on/off × длины 0..40 + 6 значений HashInt64) — все совпали.
