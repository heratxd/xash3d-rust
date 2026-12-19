# W3-B214 — utlhashmap.h → Rust (FIX PASS: verify on-disk)

Источник: `xash3d/mainui/miniutl/utlhashmap.h` (807 строк, Valve, index-based hash map).
Крейт: `batches/W3-B214/` (`w3_b214`, edition 2021, ZERO deps, один `src/lib.rs`, 1616 строк).
Трогнут только `batches/W3-B214/`; `src/lib.rs` в этом проходе НЕ переписывался
(порт уже собирался — ниже только приведение SUMMARY к фактическому API диска).

Проверка (FIX PASS, target в /tmp, локально в папке `target/` не создавался):

- `cargo test` (debug): **19 passed, 0 failed**; doc-tests 0.
- `cargo test --release`: **19 passed, 0 failed**; doc-tests 0.
- Старый лог `## W3-B214` в `BATCH_TEST_REPORT2.md` (FAIL, E0599 `element_mut`)
  был по более старому снапшоту; на текущем диске такой ошибки нет.

## Фактический API на диске (важно)

Имена ниже — дословно из `src/lib.rs`. В этой версии **нет** `insert_default`,
`hash_bucket_count`, `*_owned`, PascalCase-алиасов (`Insert`, `Element`, …),
трейтов `EqualityFunc`/`HashFunc`, макроса `for_each_hashmap!`,
`IntoIterator for &map`, `new_default`/`with_capacity_default`.
Актуальные имена: `insert` / `insert_value` / `bucket_count` (см. ниже).

- **`CUtlHashMap<K, T, L, H>`**, где `L: Fn(&K, &K) -> bool`,
  `H: Fn(&K) -> u32` — функторы C++ (`operator() const`) заданы напрямую
  границами на `Fn`, отдельными трейтов-объектов нет; замыкания и fn-указатели
  годятся как `L`/`H`. Hash возвращает `u32` (как `HashFunctor::TargetType`).
  - Ctor: `new(equality_func, hash_func)`, `with_capacity(expected, eq, hash)`;
    `Default` — только если `L: Default, H: Default`.
  - Удобство для `K: Eq + Hash`: `StdCUtlHashMap<K, T>` (=alias с
    `fn(&K,&K)->bool` / `fn(&K)->u32`), `new_std()` / `with_capacity_std(n)`;
    хешер внутри — локальный FNV-1a→u32, НЕ движковый `std::hash`.
  - Геттеры функторов: `equality_func()` / `hash_func()`.
- **Доступ по индексу**: `element` / `element_mut`, `key` / `key_mut`,
  имплы `Index<IndexType>` / `IndexMut<IndexType>` (= C++ `operator[]`).
  На unconstructed/destructed слоте (`elem`/`key == None`) — panic.
- **Счётчики/валидность**: `count()`, `max_element()` (high-water, не count),
  `bucket_count()` (= `m_vec_hash_buckets.count()`, диагностика/тесты),
  `is_valid_index(i)` (`0 <= i < max_element` и узел не в free-list;
  `Option`-поля здесь не проверяются), `invalid_index()` + константы
  `INVALID_INDEX = -1` (свободная и `CUtlHashMap::INVALID_INDEX`).
- **Вставки** (все by-ref, границы на модификаторах методов):
  - `insert(&key)` [`K: Clone, T: Default`] → `insert_or_replace(key)`
    (одноаргументная форма C: на дубликате элемент НЕ трогает);
  - `insert_value(&key, &insert)` [`K, T: Clone`] → `insert_or_replace_value`
    (на дубликате заменяет на месте);
  - `insert_or_replace(&key)` [`T: Default`] — та же одноаргументная
    «quirk»-семантика C++: дубликат не заменяет (покрыто тестом);
  - `insert_or_replace_value(&key, &insert)` — заменяет на дубликате;
  - `find_or_insert(&key)` [`T: Default`] / `find_or_insert_value(&key, &insert)` —
    существующий не меняют ни в одной арности;
  - `insert_with_dupes(&key, &insert)` — всегда новый узел в голову бакета;
  - приватный `insert_unconstructed(key, &mut existing, allow_dupes)` — ядро
    всех вставок (как в C: ensure_capacity/grow → incremental_rehash →
    миграция бакета ключа → поиск дубликата → alloc/link).
- **Поиск**: `find`, `find_exact` [`T: PartialEq`], `next_same_key`,
  `has_element`, `find_element(&key, &default) -> &T`.
- **Ёмкость/рехаш**: `ensure_capacity(amount)` (след. степень двойки бакетов,
  мин. 16; при переполнении i32 — сатурация в `amount`), приватные
  `incremental_rehash` (не больше одного непустого бакета за вызов) и
  `rehash_nodes_in_bucket`. Окно `[0, iFirst)` + биты мигрированных — как в C.
- **Удаление**: `remove_at(i)` (невалидный индекс: `debug_assert` + тихий
  return — в release паники нет), `remove(&key) -> bool`, `remove_all()`
  (бакеты/слоты остаются, `c_elements/max_element = 0`, `min_rehashed = bucket_count`),
  `purge()` (бакеты и узлы освобождены, `min_rehashed = -1`),
  `purge_and_delete_elements()` = `purge()` (T владеемый: drop эквивалентен `delete`).
- **`swap`** — бакеты/биты/узлы/free-list/счётчики; `m_equality_func` /
  `m_hash_func` НЕ свапаются (дырка оригинала сохранена).
- **`copy_full_hash_map(target)`** [`K: Clone, T: Clone`]: `target.remove_all()`,
  затем `insert_value` каждой пары в индексном порядке; при `target is self`
  в C получается пустая карта — сохранено явно.
- **Итерация** (`FOR_EACH_HASHMAP`): `iter()` → `HashMapIter`
  (`(IndexType, &K, &T)` по возрастанию индекса, невалидные пропущены),
  `iter_mut()` → `HashMapIterMut`, `keys()` / `elems()`, `iterator_next(i)`,
  `proxy_alias()` → `IterateKeyElemProxyAlias` с `element(i) -> IteratorNode`
  (`IteratorNode { key: &K, elem: &T }`, borrowed-аналог C-алиасинга) и
  `iterator_next(i)`. Макроса и `IntoIterator` в этой версии нет.
- **Free-list**: кодировка 1-в-1 — свободный узел несёт `FreeNodeIndexToID(head)
  = -3-head` (< -1 ⇒ `IsFreeNodeID`), `alloc_node` сначала отдаёт дырку,
  `remove_node_from_bucket` при опустошении ставит `min_rehashed = buckets.count`.
- **Drop**: явного `Drop`-импла у `CUtlHashMap` нет — поля дропаются как обычно;
  `purge`/`remove_*` при `= None` дропают ключи/элементы в той же точке, что C `Destruct`.

## Типы и dedup-минимумы (НЕ полноценные порты соседей)

- `IndexType = i32` (+ alias `IndexType_t`), `HashBucket { i_node }`,
  `Node<K, T> { key: Option<K>, elem: Option<T>, next_node }`
  (`None` = unconstructed между InsertUnconstructed и обёрткой / destructed free-узел).
- `basetypes::{mod_power_of_2, is_power_of_2}` + свободные обёртки тех же имён:
  `mod_power_of_2(hash, 0) == hash as i32` (по комментарию utlhashmap.h:499).
- `CBitString` ← `bitstring.h`: хранение `Vec<bool>`; `resize` / `size` /
  `get_bit` (вне диапазона `false`) / `set_bit` (вне диапазона расширяет) /
  `clear_bit` / `is_all_clear` / `swap`. Полный порт — W3-B206.
- `CUtlMemory<T>` ← `utlmemory.h`: generic `Vec<T>` слотов, импл —
  только `CUtlMemory<Node<K, T>>`: `count` (= число выделенных слотов) /
  `num_allocated` / `is_idx_valid` / `ensure_capacity` / `grow` /
  `element` / `element_mut` / `purge` / `swap`. Полный порт — W3-B217.
- `CUtlVector<HashBucket>` ← `utlvector.h`: только специализация под бакеты —
  `count` / `is_empty` / `add_multiple_to_tail` / `element` / `element_mut` /
  `purge` / `swap`.

## Отклонения safe-Rust (кратко)

- Неконструированный элемент: `Option<T> = None` (+ `Option<K>` у ключа);
  доступ через `element`/`key` на таком индексе паникует вместо UB в C.
- Перегрузки C разведены суффиксом `_value` для двухаргументных форм;
  одноаргументные default-формы — `insert` / `insert_or_replace` / `find_or_insert`
  с `T: Default`. Владелических (`*_owned`) форм нет — всё by-ref + `Clone`.
- `PurgeAndDeleteElements` = `purge()` (drop владельца).
- Санитизация: поиск по бакету вне диапазона в `find` останавливается перед
  `ModPowerOf2(hash, 0)`; в `remove_at` добавлен гард `c > 0`;
  `next_same_key` на free/unconstructed узле → `INVALID_INDEX`.
- `FindElement` — один lifetime `'a` на `&self` и на default.
- `CopyFullHashMap` требует `K: Clone, T: Clone`; `FindExact` — `T: PartialEq`.

## NEEDS

- При интеграции заменить dedup `CBitString`/`CUtlMemory`/`CUtlVector` на
  центральные порты (W3-B206, W3-B217, батч utlvector) — сигнатуры карты не меняются.
- Колсайтам определить `L`/`H` для конкретных ключей; строковые/хеш-функторы
  из generichash-порта (W3-B208) адаптировать под `Fn`-границы этой версии.
- Если внешней интеграции нужны именно имена `insert_default` /
  `hash_bucket_count` — их в этой версии нет (есть `insert` / `bucket_count`);
  добавлять алиасы отдельным решением, не в этом FIX PASS.

## Тесты (19, все в `src/lib.rs`)

`empty_map_basics`, `insert_find_and_accessors`,
`insert_value_replaces_but_find_or_insert_does_not`,
`insert_or_replace_one_arg_quirk_like_cpp`, `dupes_chain_find_and_find_exact`,
`remove_and_free_list_reuse` (переиспользование именно удалённого индекса,
`max_element` неизменен), `remove_at_and_remove_all_keep_buckets`,
`growth_and_incremental_rehash_many_keys` (250 ключей),
`constant_hash_all_collisions` (60 ключей, hash = 0),
`ensure_capacity_bucket_sizes`, `purge_clears_everything_and_restarts`,
`purge_and_delete_elements_drops`, `swap_exchanges_contents`,
`copy_full_hash_map_copies_and_clears_target`,
`iter_skips_free_and_mut_works_and_proxy_alias`,
`basetypes_mod_power_of_2_and_is_power_of_2`, `free_node_encoding_roundtrip`,
`bitstring_dedup_resize_semantics`, `new_std_convenience_string_keys`.
Локально: debug 19/19, release 19/19, doc-tests 0.
