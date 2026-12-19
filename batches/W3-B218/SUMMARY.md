# W3-B218 — utlpriorityqueue.h → Rust

Источник: `xash3d/mainui/miniutl/utlpriorityqueue.h` (244 строки).
Крейт: `batches/W3-B218/` (package `w3_b218`, edition 2021, **zero deps**, только std).
Файлы: `Cargo.toml`, `src/lib.rs`, этот `SUMMARY.md`.

## Что сделано (REAL)

`CUtlPriorityQueue<T, L = fn(&T,&T)->bool, S = CDefUtlPriorityQueueSetIndexFunc<T>>` —
heap-семантика и компаратор перенесены дословно:

- голова кучи — элемент с наибольшим приоритетом; `L(a, b)` = «a меньше приоритетом, чем b»;
- `PercolateDown` — построчно как в C: левый ребёнок против текущего,
  правый — против `larger` (не против `index`), swap с большим ребёнком;
- `PercolateUp` — как в C, включая подъём равных элементов
  (`less == false` в обе стороны ⇒ swap с родителем);
- `Insert` / `RemoveAtHead` / `RemoveAt` / `RevaluateElement` / `Swap` —
  тот же порядок вызовов `SetIndexFunc::set_index` (при удалении сначала `-1`,
  затем индекс элемента, переехавшего из хвоста);
- `FastRemove` хвоста в dedup-векторе — `Vec::swap_remove` (тот же порядок, что memcpy в C).

API очереди — **done (22)**: `new`, `new_without_less_func`,
`with_preallocated_memory` (ctor2 C: ёмкость, размер 0),
`with_memory_contents` (Rust-вариант ctor2, без heapify — см. NEEDS),
`element_at_head`, `element`, `element_mut` (Rust-добавка),
`is_valid_index`, `count`, `len`, `is_empty`,
`insert` (`&T`, по C), `insert_owned` (без клона),
`remove_at_head`, `remove_at`, `revaluate_element`,
`set_less_func`, `less_func`, `remove_all`, `purge`,
`heap`, `heap_mut`.

Типы из файла — **done (4)**: `CUtlPriorityQueue`, трейт `SetIndexFunc<T>`
(адаптация статического `SetIndex`), `CDefUtlPriorityQueueSetIndexFunc<T>`
(пустой `set_index`), alias `LessFunc<T> = fn(&T,&T)->bool`.
Компаратор: `L: FnMut(&T,&T)->bool` (fn-указатели и замыкания, в т.ч. мутабельные),
хранится в `Option<L>`; `None` ≡ C-ый `LessFunc_t()` (nullptr) — операции,
которым он нужен, паникуют вместо UB вызова nullptr. Первая вставка
в пустую кучу компаратор не зовёт — как в C.

## dedup (локально, помечено в коде)

`CUtlVector<T>` из `utlvector.h` — только используемая очередью часть
(**19 методов/констант**): `new`/`from_vec`/`with_capacity_only`,
`INVALID_INDEX = -1`, `count`, `is_empty`, `capacity`, `grow_size`,
`is_valid_index`, `element`/`element_mut`, `add_to_tail`/`add_to_tail_owned`/
`add_to_tail_default`, `swap_elems`, `fast_remove`, `remove_all`, `purge`,
`ensure_capacity`. `growSize`/`initSize` — лишь подсказки ёмкости
(`Vec` не умеет шаговый рост `CUtlMemory`); отрицательные = 0.

## Stub

- `validate(&self, _validator_name)` — **stub no-op**: в C метод есть только
  под `#ifdef DBGFLAG_VALIDATE` и требует `CValidator` (не портирован).

## NEEDS / отклонения

- Полноценный `CUtlVector`/`CUtlMemory` — соседний батч; здесь dedup-минимум
  (нет `CopyArray`, `InsertBefore`, итераторов и т.д.). При слиянии батчей
  заменить локальный `CUtlVector` на общий, API очереди от этого не зависит.
- `with_memory_contents(Vec<T>)`: в C ctor2 `m_heap(pMemory, numElements)`
  оставляет `m_Size = 0` при аллокации `numElements`; точный equivalent —
  `with_preallocated_memory(num, less)`. Contents-вариант — удобство,
  элементы **не heapify-ятся** (порядок как дан; задокументировано в коде).
- Отрицательные индексы в `PercolateDown/Up`/`RevaluateElement` и пустая куча
  в `RemoveAtHead`/`ElementAtHead`: в C — UB/`DbgAssert`, в Rust — panic-assert.
  Индекс `>= Count()` в `RevaluateElement` — no-op, как в C.
- `IsValidIndex` в C объявлен не-const — в Rust `&self`, по смыслу эквивалентно.
- Смена компаратора (`set_less_func`) кучу не перестраивает — как в C.

## Тесты

В `src/lib.rs` — **17 тестов**: пустая куча, голова = max и drain по убыванию,
`insert` по ссылке, heap-свойство на 200 псевдослучайных вставок/удалений,
инвариант поля индекса после вставок/`RemoveAtHead`, `SetIndex(-1)` при
`RemoveAt` (через `Rc<Cell>`), `RevaluateElement` вверх/вниз после смены
приоритета, все ctor-варианты, `RemoveAll`/`Purge` и ёмкость, `set_less_func`
после ctor, `FnMut`-замыкание, дефолтный no-op `SetIndex`, 4 `should_panic`
(пустая голова, `RemoveAt` вне диапазона, пустой `ElementAtHead`,
вставка без компаратора), stub `validate`.

Cargo test в этом PASS не запускался (по заданию — центральный прогон оркестратора).

## Fix PASS — E0308 mismatched types

Только тест-код в `src/lib.rs`, продакшн-API и семантика не изменены:

- `tests::drain` обобщён до `drain<L, S>(q: &mut CUtlPriorityQueue<i32, L, S>)`
  с границами `L: FnMut(&i32, &i32) -> bool`, `S: SetIndexFunc<i32>` —
  раньше хелпер жёстко требовал дефолтный `L = fn(&i32, &i32) -> bool`,
  а тест `fnmut_closure_less_func_accepted` передаёт мутабельное замыкание
  (другой тип компаратора ⇒ E0308).
- В том же тесте `S` задан явно:
  `CUtlPriorityQueue<i32, _, CDefUtlPriorityQueueSetIndexFunc<i32>>`
  (иначе E0282: тип `S` не выводится после обобщения `drain`).

Проверка: `cargo test` — **17 passed, 0 failed** (17 unit, 0 doc-test;
3 прежних warning про неиспользуемое чтение `calls` в том же тесте сохранены).
