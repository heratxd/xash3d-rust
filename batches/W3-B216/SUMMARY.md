# W3-B216 — utlmap.h -> Rust

Источник: `xash3d/mainui/miniutl/utlmap.h` (371 строка, `CUtlMap` + `CUtlOrderedMap`).
Крейт: `batches/W3-B216/` (`w3_b216`, edition 2021, zero deps, `src/lib.rs`).
PASS 1. Верифицировано локально (повторная диспетчеризация: либа уже была
на диске — проверена, а не переписана): `cargo test` (target в /tmp) —
**30 passed, 0 failed**; release build ок, warning'ов нет. Найдено и
починено при верификации:
1. тест не компилировался (E0502, `m[m.find(&1)] = 12`) — вынесен индекс;
2. настоящий баг: вставка/поиск в ПУСТУЮ карту без less-функции не
   паниковала (`partition_point` по пустому массиву less не вызывает),
   а в C `Assert(m_LessFunc)` в дереве безусловен — добавлен
   `require_less()` в `equal_range` (центр всех поисков);
3. `#[allow(non_camel_case_types)]` на `Node_t`/`CompareOperands_t`
   (имена дословно из C++).

FIX PASS (повторная верификация, снапшот на диске отличался от PASS 1):
`cargo test` падал с E0308 в тесте `randomized_ops_stay_valid`
(`present.insert(k, v)` ждал `Vec<i32>`, `Some(v)` ждал `&Vec<i32>`):
модель теста была объявлена мультисетом `BTreeMap<i32, Vec<i32>>`, а
`CUtlMap::insert` заменяет дубль (дубли — только `insert_with_dupes`),
остальные ветки теста написаны под уникальные ключи. Модель возвращена
к `BTreeMap<i32, i32>`; дополнительно в ветке `reinsert`: целевой ключ
(100..140) мог быть занят прежним reinsert'ом (дубли, расхождение
модели на step 189) — старое значение удаляется из карты и модели
перед `reinsert`. Итог: **34 passed, 0 failed**, release build ок,
warning'ов нет. Библиотечная часть не менялась — только тест.

Реализация (REAL, сортированный массив вместо RBTree по заданию):
`slots: Vec<Option<Node_t>>` (стабильные id слотов как аллокатор
`CUtlRBTree`: дырки после удалений, free-list LIFO, `RemoveAll` строит
free-list по возрастанию) + `sorted: Vec<i32>` (inorder-id). Поиски —
бинарный поиск (`partition_point`) по less-функции с логикой
`CUtlRBTree::{FindInsertionPosition,Find,FindFirst,FindClosest}`:
эквивалентность ключей = `!less(a,b) && !less(b,a)`.

## API done (C++ -> Rust, дословно по семантике)

- Типы: `CUtlMap<K,T,L=fn(&K,&K)->bool>` (I зафиксирован i32 = дефолт C
  и `CUtlOrderedMap`), `Node_t{key,elem}`, `CUtlOrderedMap<K,T>`
  (алиас с `def_less`), `CompareOperands_t` (битовые константы
  `K_EQUAL/K_GREATER_THAN/K_LESS_THAN/*_OR_EQUAL_TO`, `BitOr`, `contains`).
- Ctor'ы: `with_less_func(less)` = `CUtlMap(LessFunc_t)`,
  `with_grow_init_less(grow,init,Option<L>)` = `CUtlMap(grow,init,less=0)`
  (init — только ёмкость, `MaxElement` не трогает), `new_ordered`/
  `with_capacity_ordered`/`Default` для `CUtlOrderedMap`,
  `set_less_func` (только если не задана; повторный — no-op как
  `Assert(0)` в дереве, пересортировки нет), `has_less_func`/`less_func`.
- Доступ: `element`/`element_mut`/`key`/`key_mut`/`node`/`node_mut`
  (+`_checked` версии -> `Option`), `Index<i32>`/`IndexMut<i32>`
  (`operator[]`), `element_by_linear_index(+checked)` (storage-порядок
  слотов с пропуском дырок; вне диапазона — паника/`None` вместо UB в C).
- Размер/валидность: `count`/`len`/`is_empty`, `max_element` (слоты с
  дырками), `is_valid_index`, `is_valid_linear_index` (дословный quirk
  дерева: только `0<=i<Count`, живость слота не проверяет), `is_valid`
  (настоящая проверка сортировки/счётчиков/free-list), `invalid_index`/
  `INVALID_INDEX` = `INVALID_RBTREE_IDX` (-1), `grow_size`, `capacity`.
- Вставка: `insert` (дубль — замена узла целиком, как
  `Element(parent)=insert` в дереве, возврат существующего id),
  `insert_or_replace` = `insert`, `insert_key`/`insert_with_dupes_key`
  (перегрузки `Insert(key)`/`InsertWithDupes(key)` с `T: Default`),
  `insert_with_dupes` (после равных — спуск вправо), `find_or_insert`
  (есть — без обновления элемента, как в дереве).
- Поиск: `find`, `find_first`, `find_closest` (все критерии, O(log n)),
  `find_element(key,&default)`, `has_element`, `get`/`get_mut`.
- Удаление: `remove_at` (no-op на невалидном), `remove(key)->bool`,
  `remove_all` (память сохранена, free-list 0,1,2,...), `purge`,
  `purge_and_delete_elements` (в Rust элементы дропаются `purge`'ом).
- Итерация/навигация: `first_inorder`/`next_inorder`/`prev_inorder`/
  `last_inorder`, `prev_inorder_same_key`/`next_inorder_same_key`
  (дословно: сравнение ключа через `PartialEq`-`!=`, а не less-
  эквивалентность — quirk оригинала сохранён и покрыт тестом),
  `get_root`, `reinsert(key,i)` (Unlink+Link после равных, id стабилен),
  итераторы `iter_inorder` (FOR_EACH_MAP), `iter_fast` (FOR_EACH_MAP_FAST,
  записи — через `node(i)` по id), `iter_back`
  (FOR_EACH_MAP_BACK), `iter`/`iter_inorder_items`/`keys`/`values`,
  `IntoIterator for &CUtlMap`, `for_each_inorder_mut`,
  `iterate_unordered()` -> `ProxyTypeIterateUnordered{element,iterator_next}`.
- Обмен/ёмкость: `swap`, `ensure_capacity` (MaxElement не меняет),
  `cub_allocated` (байты `capacity * size_of::<Option<Node_t>>`,
  платформенно).

## API stub (dedup, локально в этом файле — НЕ настоящие кросс-крейтовые типы)

Помечены `dedup` в коде: `INVALID_RBTREE_IDX` (-1), `CompareOperands_t`,
`CDefLess<K>` (`less`/`is_null` = `operator()`/`operator!`; как `L` не
используется — `Fn` для своих типов на stable не реализуется, роль
`CDefLess` несёт fn-указатель [`def_less`]), `def_less`
(`CDefOps<T>::LessFunc`), `ProxyTypeIterateUnordered`
(`CUtlRBTree::ProxyTypeIterateUnordered`).

## NEEDS (на дедуп у оркестратора)

- Свести dedup-типы с будущим портом `utlrbtree.h`: `INVALID_RBTREE_IDX`,
  `CompareOperands_t`, `CDefLess`/`CDefOps`/`CDefLessReverse`/
  `CDefStringLess`/`StringLessThan` и др. (здесь портированы только
  реально используемые utlmap'ом: `CDefLess`-смысл через `def_less`).
- Если будет настоящий `CUtlRBTree`/`CUtlMemory`-порт: заменить
  slots+sorted внутренности на дерево, восстановив форму `GetRoot()`
  (сейчас — средний inorder) и выбор `Find` среди дублей (сейчас —
  первый inorder; в C — «высший в дереве» без гарантий).
- `Validate`/`ValidateSelfAndElements` под `DBGFLAG_VALIDATE`
  (`CValidator`, `CValidateHelper`) не портированы: нет валидатора;
  инвариант дерева проверяет `is_valid()`. При дедупе `CValidator` —
  добавить методы-обёртки.
- `AccessTree()` (protected доступ к `CUtlRBTree*`) не портирован —
  хранилище приватно; нужен только при настоящем RBTree-типе.
- `CubAllocated` — аппроксимация (размер `Option<Node_t>` ≠
  `sizeof(Node_t)` дерева, сортированный массив не учтён).
- Копия карты: в C copy ctor/assign запрещены (protected, не определены);
  здесь `Clone` выведен (идиоматично для Rust) — при строгой сверке
  с C++ либо убрать derive, либо оставить как осознанное отклонение.

## Counts

- Файлов: 3 (Cargo.toml, src/lib.rs, SUMMARY.md)
- Публичных API: ~55 методов/функций `CUtlMap`+`CUtlOrderedMap`
  (ctor'ы 4 + доступ 14 + размер/валидность 12 + вставка 6 + поиск 9 +
  удаление 5 + навигация/итерация 14, часть — алиасы checked/идиоматичные)
  + 5 типов (`CUtlMap`, `CUtlOrderedMap`, `Node_t`, `CompareOperands_t`,
  `CDefLess`) + 4 итератора + `ProxyTypeIterateUnordered` + `def_less`
- Тестов: 34 (`#[cfg(test)]` в lib.rs, вкл. 2 should_panic; FIX PASS:
  34 passed, release build ок, warning'ов нет)
- dedup-типов: 5 (`INVALID_RBTREE_IDX`, `CompareOperands_t`, `CDefLess`,
  `def_less`, `ProxyTypeIterateUnordered`)
- Зависимостей crate: 0
