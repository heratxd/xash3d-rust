# W3-B215 — miniutl/utllinkedlist.h → Rust (PASS 1)

Источник: `xash3d/mainui/miniutl/utllinkedlist.h` (806 строк, Valve 1996–2005).
Крейт: `batches/W3-B215/` (`w3_b215`, edition 2021, ZERO deps, `src/lib.rs`).
Трогнут только `batches/W3-B215/`. Локально прогнан `cargo test` (debug + release):
**34 passed, 0 failed** (центральный прогон PASS 2 всё равно подтвердит).

`CUtlLinkedList<T, I = int>` — индексная арена: узлы идентифицируются
индексом `I`, свободные слоты связаны free-list через `m_Next`, отсоединённый
живой узел помечается `prev == next == self`. Порт — **faithful («REAL»)**
по алгоритмам оригинала и **safe**: хранилище — `Vec<ListElem>` арены,
никаких сырых указателей/разыменований по индексам снаружи; инвалидные
индексы вместо C-UB паникуют. Элемент слота — `Option<T>` (`None` = слот
деструктирован/`Construct` ещё не было); деструкторы элементов вызываются
ровно один раз (`Free`/`RemoveAll`/`Purge`, `Drop` списка = `RemoveAll`).

## API (done, REAL)

`src/lib.rs`:

- **Тип индекса:** трейт `LinkedListIndex` (все примитивные целые):
  `INVALID` = C `((I)~0)` (для `i32` — `-1`), `from_usize` (panic
  «CUtlLinkedList overflow!» при переполнении, как `Error(...)` в C,
  стр. 392–395), `to_usize`. Константа `INVALID_LLIST_IDX: i32 = -1`.
- **`CUtlLinkedList<T, I = i32>`** (`I: LinkedListIndex` в bound структуры):
  - статика: `INVALID_INDEX`, `invalid_index()` (метод экземпляра — C-вызовы
    и макросы зовут через экземпляр), `element_size()`/`ElementSize()`;
  - ctor1 `new(grow_size, init_size)` (отрицательные — panic, C debug-Assert;
    `init_size` только в `NumAllocated`), `Default` = (0, 0);
    ctor2-адаптации: `with_external_capacity(n)` и `with_external_memory(bytes)`
    (`bytes / ElementSize()`, фикс-арена, не растёт — см. «Отклонения»);
  - доступ: `element`/`element_mut` (+ `Element`/`ElementMut`),
    `operator[]` через `Index`/`IndexMut`, `get`/`get_mut` (`Option`);
  - статистика: `count()`, `num_allocated()`, `max_element_index()`,
    `total_elements()`, `first_free()`, `grow_size()`, `index_from_usize()`,
    `is_empty()`;
  - обход: `head()`/`first()`/`tail()`, `previous()`/`next()` (panic на
    невалидном индексе), `cu_tl_linked_list_head/tail()`, inorder- и
    iterator-хелперы (`first_inorder`, `next_inorder`, `iterator_next`,
    `iterator_prev` с веткой `INVALID → Tail()`, стр. 134);
  - валидность дословно: `is_valid_index` =
    `i < total && i >= 0 && (prev != i || next == i)` (стр. 318–322),
    `is_in_list` = границы + `prev != i` сырцом (стр. 325–328; публичный
    `previous` на свободном слоте паникует, release-C возвращает `false`);
  - ёмкость/очистка: `ensure_capacity` (ровно num), `purge`,
    `purge_and_delete_elements`;
  - аллокация: `alloc(multilist)` (`T: Default`, `Construct`),
    `alloc_owned(value, multilist)`, `free(elem)` (`Unlink` + дроп +
    голова free-list), `remove(elem)` = `free`;
  - вставки owned: `insert_before_owned`/`insert_after_owned`/
    `add_to_head_owned`/`add_to_tail_owned`;
  - вставки default (`T: Default`): `insert_before`/`insert_after`/
    `add_to_head`/`add_to_tail` (C `AddToHead()` = `InsertAfter(Invalid)`);
  - вставки copy (`T: Clone`): `insert_before_copied`/`insert_after_copied`/
    `add_to_head_copied`/`add_to_tail_copied`;
  - поиск (`T: PartialEq`): `find`, `find_and_remove`;
  - удаления с головы/хвоста: `remove_from_head/tail` (`T: Clone`, копия
    до удаления — как C), `remove_from_head_owned/tail_owned` (без клона);
  - `remove_all` дословно (стр. 600–629): free-list перестраивается от 0,
    `m_TotalElements`/`NumAllocated` не трогаются;
  - модификации списка дословно по индексам: `link_before` (анкандит всегда),
    `link_after` (анкандит только если в списке), `unlink`, `link_to_head`,
    `link_to_tail`; счётчик — wrapping (C-квёрк multilist: инкремент/декремент
    могут уйти через 0 — см. тест);
  - `swap(other)` — память + все поля;
  - C-написания рядом с snake_case у всех методов (`Head`, `Next`,
    `AddToTail`, `FindAndRemove`, `RemoveAll`, `Purge`, `Unlink`, …);
  - `validate`/`validate_self_and_elements` — no-op стабы (в C только под
    `DBGFLAG_VALIDATE`, требуют `CValidator` — чужой батч).
- **`ListElem<T, I>`** (protected `ListElem_t` в C): `element`, `previous`,
  `next` приватные, поля наружу не отданы; сентинелы: обычный узел
  `prev == next == elem`, multilist — оба `INVALID`.
- **Макросы обхода** (стр. 21–31): `FOR_EACH_LL!`/`for_each_ll!`,
  `FOR_EACH_LL_BACK!`/`for_each_ll_back!`, `FOR_EACH_LL_FAST!`/`for_each_ll_fast!`
  (тело — блок третьим аргументом; `continue` в теле `FOR_EACH_LL` НЕ делает
  шаг, в отличие от C for-цикла — задокументировано в докстринге).

## dedup (локальный, НЕ полный порт соседей)

- **Арена вместо `CUtlMemory<ListElem_t>`:** оригинал ходит в `m_Memory`
  только за `NumAllocated`/`Grow`/`EnsureCapacity`/`Purge`/`Swap`
  (`utlmemory.h/.cpp` — отдельный батч, целиком сюда не перенесён; по
  INVENTORY это B212, в момент порта креата ещё нет). Локальный минимум
  `ArenaMemory<T, I>`: `Vec<ListElem>` длиной `m_TotalElements` + отдельно
  `allocation_count` (= наблюдаемый `NumAllocated`) + `grow_size`.
  Формулы роста повторяют `UtlMemory_CalcNewAllocationCount`
  (`utlmemory.cpp:182–225`): шаговый при `growSize > 0`
  (`((1 + (req-1)/grow) * grow)`), иначе cache-line `(31+sizeof)/sizeof`
  с удвоением и капом 256 МБ/шаг. При интеграции — заменить настоящим
  `CUtlMemory` из батча utlmemory.
- `miniutl.h` (Assert-макросы, `Construct`/`Destruct`, `SWAP`) здесь не
  импортируется — ноль зависимостей PASS 1; при интеграции аллокация/
  деструкция слота ляжет на те же хелперы из W3-B211.

## Отклонения / NEEDS

1. **ctor2 внешней памяти:** safe-арене сырой буфер не нужен/невозможен —
   `with_external_memory(bytes)` даёт фикс-ёмкость `bytes / ElementSize()`
   слотов (`grow_size = -1` маркер). Внешняя арена не растёт (panic при
   переполнении; C — debug-`Assert(0)` + запись за буфер). `Purge()` на
   внешней арене, как в C, ёмкость не сбрасывает (тест покрывает).
2. **`ElementSize()`** — `size_of::<ListElem<T, I>>()` Rust-арены, не
   байт-в-байт равен C `sizeof(ListElem_t)` (причина — `Option<T>`).
3. **`PurgeAndDeleteElements()`:** C делает `delete Element(i)` (подразумевает
   `T` = указатель). Здесь элементы списка явно дропаются, затем `Purge()`;
   для `T = Box<U>`/`Rc<_>` эффект тот же; отсоединённые живые узлы этот
   цикл не видит никто — их деструктит `Purge → RemoveAll` (как в C).
4. **Перегрузок в Rust нет:** C-пары `InsertBefore(I)`/`InsertBefore(I, T)`
   разведены суффиксами: default — без суффикса (`T: Default`, C value-init),
   copy — `*_copied(&src)` (`T: Clone`, C copy-ctor), по владению —
   `*_owned(value)`. Аналогично `Alloc` → `alloc`/`alloc_owned`.
5. **`RemoveFromHead/Tail`:** C возвращает копию; здесь дословно
   (`T: Clone`) + `*_owned` без клона (значение забирается до `Free`).
6. **`m_pElements`** (debug-зеркало базы, стр. 190–191) отброшен — сырой
   базы нет; `ResetDbgInfo` не портирован.
7. **NEEDS интегратору:**
   - заменить `ArenaMemory` настоящим `CUtlMemory<ListElem>` (батч
     utlmemory.h/.cpp), когда появится; наблюдаемая семантика при этом
     не должна измениться (growth-формулы уже совпадают);
   - `Validate*` подключить к будущему `CValidator` (сейчас no-op стабы);
   - потребители: `WindowSystem.h:20,56` (`CUtlLinkedList<CMenuBaseWindow *> stack`)
     — в W3-B145 стек окна пока на `Vec` с позициями (там уже записан
     NEEDS про стабильные id); при интеграции `CWindowStack` можно
     пересадить на этот тип;
   - вызовы C с не-`i32` индексом (обычно `unsigned short`) мапятся на
     `CUtlLinkedList<T, u16>` и т.п. — все примитивные целые поддержаны.
8. **Тесты (PASS 1, прогнаны локально):** 34 теста — пустой список,
   add head/tail (default/copied/owned, String), не-Clone элементы,
   remove head/tail/middle + возвращённые значения, LIFO-переиспользование
   free-list со стабильными индексами, `RemoveAll` (цепочка от 0, память
   не тронута), `Purge`, точный `EnsureCapacity` (+ удвоение на 11-м),
   growSize-шаговая формула, initSize-только-NumAllocated, find/
   findAndRemove, alloc-отсоединение + link/unlink-манипуляции,
   multilist-сентинелы + счётчик-квёрк, swap, iterator-хелперы,
   `u16`-индекс (инвалид = 65535), макросы обхода (fwd/back/fast с дырой
   в арене), деструкторы ровно один раз (Free/RemoveAll/PurgeAndDelete/
   Drop списка), внешняя арена (фикс + purge сохраняет ёмкость + panic
   на переполнении), panic-ветки (free-слот, пустой remove-from-head,
   отрицательные grow/init), `operator[]`/`get`.

## FIX PASS (центральный прогон 23/1 → локально 37/0)

- Центральный лог (`BATCH_TEST_REPORT2.md`, `## W3-B215 log (tail)`):
  **23 passed / 1 failed**, падал `tests::free_slot_reuse_lifo` —
  `panicked at src/lib.rs:339: Previous: invalid index 1`. Это был
  прежний снимок файла (24 теста, другие имена); на момент FIX PASS
  в крейте уже 34 теста и локально `34 passed` (debug+release).
- Суд по C++ (`xash3d/mainui/miniutl/utllinkedlist.h:299-328, 423-432`;
  `miniutl.h:91`): `Previous`/`Next` ассертят `IsValidIndex(i)`
  (`DbgAssert` = безусловный `assert`), а освобождённый слот невалиден
  (`m_Previous == self`, `m_Next == прежняя голова free-list`) —
  паника на `Previous(free)` в Rust корректна. Прод-код при этом не
  виноват: внутренние link/unlink-пути ходят в поля сырцом
  (`internal_element`), `IsInList` тоже читает `m_Previous` сырцом
  (release-C), публичный `previous()` на свободных слотах внутри
  крейта не вызывается. Менять прод не стал — досверен с C++ построчно
  (LinkBefore/LinkAfter/Unlink/Free/RemoveAll/AllocInternal/рост арены).
- Добавлены только тесты (+3, итого 37):
  `free_slot_reuse_lifo` — точный центральный сценарий: free слота 1,
  `!IsValidIndex && !IsInList` без паники, `Previous(1)` — panic,
  живые forward/backward обходы, LIFO-reuse `3 -> 1`, после reuse
  `Previous(1)`/`Next(предшественник)` корректны;
  `previous_on_free_slot_panics` — симметрично существующему
  `next_on_free_slot_panics`; `free_reuse_against_model` —
  детерминированный LCG-oracle на 600 шагов (add head/tail,
  insert before/after, remove/RemoveFromHead/RemoveFromTail,
  RemoveAll/Purge) со сверкой forward/backward/count/head/tail/
  `IsValidIndex`/`IsInList`/`Previous`/`Next` по каждому слоту после
  каждого шага.
- Итог: `cargo test` (debug, release, `--test-threads=1`) —
  **37 passed, 0 failed**. Трогнут только `batches/W3-B215/`
  (+ лог в `BATCH_TEST_REPORT2.md`).
