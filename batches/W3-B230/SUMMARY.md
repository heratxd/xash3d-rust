# W3-B230 — utlvector.h (605) → Rust

Порт `xash3d/vgui_support/utlvector.h` (`CUtlVector<T>`, Valve) в standalone
crate `w3_b230` (edition 2021, ноль зависимостей): `src/lib.rs` (1347 строк,
~35 тестов в `#[cfg(test)]`). PASS 1 — только файлы, `cargo test` не запускался.

## API done (REAL)

**Локальный dedup `CUtlMemory<T>`** (зависимость из `utlmemory.h`, помечен
`dedup` в шапке): `new(grow, init)`, `with_external_memory(n)` (+alias
`with_external_buffer_capacity`), `set_external_buffer_capacity`,
`element{,_mut}`, `is_idx_valid`, `base{,_mut}`, `num_allocated`, `count`,
`is_externally_allocated`, `grow_size`, `set_grow_size`, `grow`,
`ensure_capacity`, `purge`, `EXTERNAL_BUFFER_MARKER = -1`. Grow-семантика
дословно по C: из нуля — `(31 + sizeof(T)) / sizeof(T)` слотов (u8→32,
i32→8, u64→4), дальше `+growSize` или удвоение до `>= alloc+num`;
`EnsureCapacity` — ровно `num`.

**`CUtlVector<T>`**: ctor'ы `new(growSize, initSize)` (initSize = аллокация,
`Count()==0`) и `with_external_memory(n)`; `element{,_mut}`, `base{,_mut}`,
`count`/`size`, `is_valid_index`, `invalid_index`, `num_allocated`,
`is_externally_allocated`, `grow_size`, `dbg_elements_ptr` (ResetDbgInfo);
доступы через `Index<usize>`.
- Default-варианты (`T: Default`): `add_to_head/tail`, `insert_before/after`,
  `add_multiple_to_head/tail`, `insert_multiple_before/after`, `set_count`,
  `set_size`, `ensure_count`.
- Owned-варианты (без Clone/Default): `add_to_tail_with`, `add_to_head_with`,
  `insert_before_with`, `insert_after_with`, `insert_multiple_before_owned`,
  `add_multiple_to_tail_owned`.
- Clone-варианты (`T: Clone`): `add_to_tail_clone`, `add_to_head_clone`,
  `insert_before_clone`, `insert_after_clone`,
  `insert_multiple_before_with_copy`, `add_multiple_to_tail_with_copy`,
  `*_opt` (`Option<&[T]>`, полная C-сигнатура) в `T: Clone + Default`.
- `copy_array(&[T])`, `assign_from` (≈`operator=`), `add_vector_to_tail`,
  ручной `Clone` (глубокая копия с сохранением аллокации источника).
- Поиск (`T: PartialEq`): `find`, `has_element`, `find_and_remove`.
- Удаления: `fast_remove` (swap с последним), `remove`,
  `remove_multiple` (drop в обратном порядке, как C), `remove_all`, `purge`.
- `ensure_capacity` (точно), `set_grow_size`.
- `purge_and_delete_elements` — специализация `CUtlVector<Box<T>>`.

Protected в C: `grow_vector` (private, с точным условием роста
`size+num-1 >= NumAllocated`), `shift_elements_right` (`pub(crate)`),
`reset_dbg_info` (private). Тесты покрывают: cache-line/удвоение/fixed
growSize/ensureCapacity-exact, off-by-one GrowVector, все вставки (в т.ч.
`InsertMultipleBefore(num==0)` ранний возврат без проверки индекса),
удаления и порядок drop'ов, SetSize/CopyArray/assign/AddVectorToTail,
external-память (ёмкость, purge no-op, рост → panic), Box purge-and-delete,
`String`-цикл.

## Отклонения (stub/адаптация)

- **Память — `Vec<T>`, не raw malloc/realloc.** `CUtlMemory` хранит
  constructed-префикс в `Vec` + отдельный счётчик аллокации; `Base()` →
  срез `&[T]`/`&mut [T]` (не `*mut T`). Смысл/идентичность указателя
  вызывающему не отдаётся — вне вектора указатель держать всё равно нельзя
  (doc C).
- **Внешний буфер — только ёмкость, без указателя** (`with_external_memory(n)`):
  элементы живут в собственном `Vec`, в буфер вызывающего не пишутся
  (алиасинг C не воспроизведён — нужен `unsafe`-вариант на raw-памяти,
  см. NEEDS).
- `Construct` gap'а в multi-insert: вставка делается дефолтами + `splice`,
  затем каждый слот перезаписывается `T::default()` (лишний default-drop
  на слот, наблюдаемо лишь для side-effect'ных `Default`).
- `remove_all` дропает через `Vec::clear` (порядок drop'ов не гарантирован
  std, счётчик = size) вместо обратного `Destruct`-цикла C;
  `remove_multiple` дропает в обратном порядке повторными `remove`.
- `Clone` вектора сохраняет аллокацию источника (в C copy-ctor запрещён
  `Assert(0)` — это Rust-добавка, не порт); `assign_from` не возвращает
  `&mut Self` (в C `operator=` возвращает `*this`).
- `Assert` → `assert!` всегда (в release C — no-op и UB дальше); отрицательные
  `num/size`, короткий срез в multi-copy, рост внешнего буфера → panic.
  Self-assign/self-add безопасны (значения клонируются заранее; в C — UB-чтение).
- `PurgeAndDeleteElements` — только `Box<T>`; сырые указатели (`*mut U`) —
  см. NEEDS. `ElemType<T>`-typedef и `Construct/CopyConstruct/Destruct`
  хелперы из utlmemory.h не экспортируются (в Vec-варианте не нужны).

## NEEDS

1. **Raw-вариант внешнего буфера**: `CUtlVector(T* pMemory, int n)` +
   `SetExternalBuffer` с настоящим алиасингом (запись в память вызывающего,
   `Base()` как `*mut T`) — нужен, только если вызывающий код реально
   передаёт внешний буфер (в vgui_support использований внешнего ctor'а
   с алиасингом в портируемых файлах не видно).
2. `purge_and_delete_elements` для `*mut U`/`*const U` через `Box::from_raw`
   (специализация на сырых указателях) — если тип элемента вектора у
   потребителя указательный.
3. **dedup-интеграция**: `CUtlMemory` при слиянии батчей заменить
   каноническим портом `utlmemory.h` (если появится отдельный батч на него);
   имена `*_with`/`*_clone`/`*_owned` — Rust-развод перегрузок, при
   интеграции сверить с принятой в проекте нотацией.

## Counts

- Исходник: 605 строк; Rust: 1349 строк (из них ~460 — тесты).
- Методы CUtlVector из C: 0 пропущено (все 30+ публичных + 3 protected).
- Тесты: 35 (точные alloc-трассы роста, вставки/удаления, external, Box).

## FIX PASS (E0599 clone_from)

- Было: `error[E0599]: no method named clone_from found for &mut T` в
  `insert_multiple_before` (`self.element_mut(idx).clone_from(&T::default())`).
  Причина: этот impl ограничен только `T: Default`, без `Clone`, поэтому
  `Clone::clone_from` недоступен; добавлять `+ Clone` в bound нельзя —
  сузит публичный API для Default-only типов.
- Фикс: ручной цикл по срезу gap'а после `shift_elements_right` —
  `for slot in &mut self.memory.elements[start..start + num as usize] { *slot = T::default(); }`
  (`clone_from_slice` тоже требует `Clone`, поэтому не применим).
- Попутно в том же логе была вторая ошибка теста `purge_and_delete_elements_box`
  (E0308, `*v.element(1)` для `Box<i32>`) — в файле уже исправлена на `**v.element(1)`.
- Проверка: `cargo test` — 35 passed / 0 failed, doc-tests 0 passed / 0 failed.
