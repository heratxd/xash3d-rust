# W3-B221 — PASS 1: `utlvector.h` (1062 строки) → Rust

Источник: `/home/heratxd/dev/xash3drust/xash3d/mainui/miniutl/utlvector.h` (`CUtlVector<T,A=CUtlMemory<T>>`).
Крейт: `batches/W3-B221/` (package `w3_b221`, edition 2021, **ZERO deps**), один файл `src/lib.rs` (2427 строк, из них ~990 строк — юнит-тесты).

## Что сделано

- `CUtlVector<T>` — полный порт публичного API заголовка на безопасной `Vec<T>` + явно отслеживаемом состоянии аллокатора C++ (`allocation_count`, `grow_size`, маркеры внешнего буфера, fixed capacity): элементный доступ (`element/element_mut/head/tail/base` + `Index<i32/usize>`), `count/is_empty/is_valid_index/invalid_index`, вставки (head/tail/before/after, move- и ref/copy-формы, default- и copy-construct, множественные, `add_vector_to_tail`), `set_count/copy_array/assign/swap`, `ensure_capacity/ensure_count/num_allocated/set_grow_size`, поиск (`find/has_element`), сортированный поиск/вставка (`sorted_find/first/less_or_equal` + ctx-варианты, `sort`), удаления (`fast_remove/remove/find_and_*/remove_multiple/remove_multiple_from_tail/remove_all`), `purge/purge_and_delete_elements/compact`, `reverse`, `iter/iter_mut`, `Clone/Debug/Eq/FromIterator/Default/Drop`.
- Потомки: `CUtlVectorFixed<T, const MAX_SIZE>` (alloc всегда = MAX, рост паникует, `Compact` паникует, `SetGrowSize` no-op — как `CUtlMemoryFixed`), `CCopyableUtlVectorFixed`, `CCopyableUtlVector` (copy-ctor = `(0,0)` + `CopyArray`), `CUtlVectorAutoPurge<T>` (`Box<T>`, деструктор = `PurgeAndDeleteElements`), `CUtlStringList` (`Box<str>`, `copy_and_add_to_tail`, `sort_func` = `strcmp`, `sort_strings`).
- Макросы `FOR_EACH_VEC`/`FOR_EACH_VEC_BACK` → `for_each_vec!`/`for_each_vec_back!` (тело передаётся внутрь вызова — Rust не умеет «macro как префикс for», проверено минимальными rustc-примерами).
- `validate()` вместо `DBGFLAG_VALIDATE`/`CValidator`.

## Точные факторы роста (REAL, из `utlmemory.cpp:182-225`, не из головы)

`CUtlMemoryBase::Grow(num)` запрашивает `alloc + num` и пересчитывает через `UtlMemory_CalcNewAllocationCount(alloc, grow_size, requested, sizeof(T))` — портирован 1:1 как [`utl_memory_calc_new_allocation_count`] (i64-промежутки, сатурация на `i32::MAX`):

- `grow_size != 0`: `alloc = ((1 + ((new_size-1)/grow_size)) * grow_size)` — кратно grow_size.
- `grow_size == 0, alloc == 0`: `alloc = (31 + bytes_item) / bytes_item` (ZST → 256). Далее `max_step = max(1, 256MB/bytes_item)`, `while alloc < new_size { alloc += min(alloc, max_step) }` — удвоение с кэпом 256 МБ/шаг.

Примеры (проверены тестами): `i32` → 8,16,32...; `u8` → 32,64...; `u64` → 4,8,16...; growSize=4 → 4,8,12,16...; `EnsureCapacity` — **точно** `num`, `Compact` — точно `Count()`. `num_allocated()` возвращает отслеживаемое C++-число, не `Vec::capacity`.

## Отклонения (PASS 1, задокументированы в коде)

- C++ `Assert/DbgAssert` (debug-only; в release — UB/тихий return) → Rust `panic!` всегда.
- Внешний буфер **копируется** в owned `Vec` с маркером `EXTERNAL_BUFFER_MARKER` (нет алиасинга); рост/ensure на external паникуют, `Purge/Compact` на external — тихий no-op (как в C++). Const-external в `CUtlVector` конструктора не имел — маркер сохранён только для паритета.
- `GrowVector` (protected, `m_Size` поверх неинициализированных слотов) заменён приватным обеспечением аллокации; `m_Size == elems.len()` всегда.
- `CUtlVectorFixed` ctor `(T*, numElements)` в C++ безусловно `Assert(0)` → паника.
- `PurgeAndDeleteElements`: реальный delete указателей — только для владеющих типов (`Box<U>`); голый `*mut U` просто дропнется.
- Нет copy-ctor (в C++ protected): добавлен глубокий `Clone` (= copyable-варианты: grow 0, аллокация по правилам роста).
- Самодобавление (`add_vector_to_tail(&self)`) работает через снапшот (в C++ запрещёно ассертом).

## Проверка

- `cargo test` — **50 passed, 0 failed** (точные последовательности аллокаций для `i32/u8/u64/ZST/growSize/EnsureCapacity/Compact`, арифметика `CalcNewAllocationCount` включая 256MB-кэп, смена порядка деструкторов при shrink/remove_all, forward-порядок при purge_and_delete, sorted-семантика, паники на фиксированных/external/невалидных индексах).
- `cargo build --release` — чисто. Зависимостей нет.

## Не покрыто / честно

- Аллокатор `A` как параметр типа (`CUtlMemoryFixed` как A) не обобщён — поведение fixed вынесено в `fixed_max` внутри одного `CUtlVector` + враппер `CUtlVectorFixed` через `DerefMut`.
- `Validate/ValidateSelfAndElements` под `CValidator` не портированы (нет валидатора в крей capacityте).
- `_DEBUG`-мемсет `0xDD` в `ShiftElementsLeft` опущен.
- Константная проверка переполнения `elem+num` в `RemoveMultiple` — panic (в C++ UB).
- Поведение при `T` с побочными эффектами в `Clone/Default` при панике посреди вставки может отличаться от C++ (Rust без `memmove` — честнее, но не 1:1).

## FIX PASS — W3-B221: E0599 `no method num_allocated on CUtlVector`

- Лог (`BATCH_TEST_REPORT2.md`, блок W3-B221): `grow_vector` на строках 325–326 той сборки вызывал `self.num_allocated()` на `&mut CUtlVector<T>` — метода не было, `error[E0599]`, 0 тестов.
- Семантика по C++: `CUtlVector::NumAllocated()` (`utlvector.h:138`) → `m_Memory.NumAllocated()` → `m_nAllocationCount` (`utlmemory.cpp:158-161`); для `CUtlMemoryFixed` — всегда `SIZE` (`utlmemory.h:162`). Текущая реализация в `src/lib.rs:798` (`CUtlVector::num_allocated(&self) -> i32`, трекаемый `allocation_count`, для fixed — `fixed_max`, **не** `Vec::capacity`) и `CUtlVectorFixed::num_allocated` (`src/lib.rs:1333`, `MAX_SIZE`) этому соответствуют; в текущем дереве метод уже присутствует (вызовы `grow_vector` сейчас на строках 330–331 — лог от более ранней сборки, расхождение зафиксировано честно).
- Фикс-пасс: добавлен регрессионный тест `num_allocated_on_mut_ref_grow_vector_path` — вызов `num_allocated()` именно через `&mut CUtlVector<T>` и путь `add_to_tail` → `grow_vector`, проверка 0 → 8 → purge → 0, плюс fixed-случай `== SIZE`.
- Проверка с чистого билда (`cargo clean && cargo test`): **51 passed, 0 failed** (unit), doc-tests 0. Правки — только внутри `batches/W3-B221/` (`src/lib.rs`: +1 тест, `SUMMARY.md`: этот раздел).
