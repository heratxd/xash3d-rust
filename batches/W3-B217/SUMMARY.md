# W3-B217 — utlmemory.h (270) + utlmemory.cpp (384)

## Что портировано

`CUtlMemoryBase` / `CUtlMemory<T>` / `CUtlMemoryFixed<T, SIZE>` — growable-аллокатор
Valve Source в мини-`miniutl`. Хранилище owned — `Vec<u8>` (capacity в байтах =
`allocation_count * size_of_element`), external — сырой указатель + count с
оригинальными маркерами grow-size `-1` (mut) / `-2` (const). Ноль зависимостей.

## API done (REAL)

### Свободные функции / константы
- `utl_memory_calc_new_allocation_count(alloc, grow, new_size, bytes_item)`
  + алиас `UtlMemory_CalcNewAllocationCount` — дословно cpp:182-225, не-Xbox
  ветка: фиксированный шаг `((1+((new-1)/grow))*grow)`; при grow=0 удвоение
  с потолком шага 256 MiB, минимум — одна cache line `(31+bytes)/bytes`
  с нуля, fallback 256 при `bytes<=0`.
- `EXTERNAL_BUFFER_MARKER = -1`, `EXTERNAL_CONST_BUFFER_MARKER = -2`
  (свободные + ассоциированные у `CUtlMemoryBase`).
- `utl_swap` — локальная копия `SWAP` (h:210-216), dedup.

### CUtlMemoryBase (REAL, Vec-backed)
- Конструкторы: `new(size, grow=0, init=0)`, `new_external(*mut u8)` (unsafe),
  `new_external_const(*const u8)` (unsafe) — cpp:11-39.
- `is_idx_valid`, `is_externally_allocated` (grow<0), `is_read_only` (grow==-2).
- `set_external_buffer` / `set_external_buffer_const` (unsafe; сначала `purge()`),
  `convert_to_growable_memory` (копирует байты external в owned Vec; no-op если не external).
- `swap` (assert равного размера элемента), `detach` -> `*mut u8`
  (owned: Vec ликаетcя caller'у, count=0, ptr=null — как malloc detach).
- `set_grow_size` (assert !external, >=0); `num_allocated`/`count`/`cub_allocated`.
- `grow(num)` / `grow_one()`: `alloc+num` через calc-функцию, байты сохраняются
  (realloc-семантика), external → panic (оригинал `Assert(0)`).
- `ensure_capacity(num)`: точно `num` без округления; no-op если хватает —
  в т.ч. на external; рост на external → panic.
- `purge()`: owned → free + count=0; external → тихий no-op (count/ptr целы).
- `purge_elements(num, b_realloc)` / `purge_keep(num)`: `num>alloc` → assert/panic,
  `num==0` → полный purge, external → тихий no-op, `num==alloc` → no-op;
  realloc=true физически ужимает Vec, false — только count (байты остаются).
- Поля `m_un_size_of_elements: u32`, `m_n_allocation_count: i32`,
  `m_n_grow_size: i32` публичны под оригинальными именами; PascalCase-алиасы
  всех методов (`Grow`, `Purge`, `IsIdxValid`, …) рядом со snake_case.

### CUtlMemory<T> (REAL, композиция над CUtlMemoryBase)
- `new(grow, init)`, `new_external(*mut T)`, `new_external_const(*const T)` (unsafe).
- `element(i32)` / `element_mut(i32)` + `Index`/`IndexMut` для `i32` и `usize`
  (аналог `operator[]`/`Element`); mut-доступ assert'ит `!is_read_only()`.
- `base()` -> `*const T`, `base_mut()`/`Base()` -> `*mut T` (может быть null,
  указатель может инвалидироваться при grow — как в C++).
- Делегирование всего base-API: grow/ensure_capacity/purge/purge_elements/
  set_grow_size/swap/detach/convert_to_growable_memory/set_external_buffer{,_const}/запросы;
  доступ к базе — `memory_base()`/`memory_base_mut()`; `Default` = `new(0,0)`.

### CUtlMemoryFixed<T, SIZE> (REAL)
- `new(grow, init)` — assert `init==0 || init==SIZE`; байты `SIZE*sizeof(T)`
  предвыделены нулями (Vec вместо inline-массива: `SIZE*sizeof(T)` как длина
  массива требует unstable generic_const_exprs).
- `is_idx_valid` (`0<=i<SIZE`), `base`/`base_mut`, `element`/`element_mut` + Index.
- `num_allocated`/`count` == SIZE; `ensure_capacity` assert `num<=SIZE`;
  `purge()` no-op; `is_externally_allocated()` == false; `set_grow_size` no-op.
- `Assert(0)`-оригиналы → panic: `new_external`, `set_external_buffer`,
  `grow`, `purge_elements` (в C++ помечен NOT IMPLEMENTED).

## STUB / не портировано
- `validate()` — exists only under `DBGFLAG_VALIDATE` (cpp:369-384) и требует
  внешний `CValidator`; оставлен no-op stub ради паритета API.
- `_XBOX`-ветка роста (9/8) в calc — исключена (конфиг сборки не-Xbox).
- `UTLMEMORY_TRACK_ALLOC/FREE`, `MEM_ALLOC_CREDIT_CLASS()` — no-op макросы
  в нетрек-сборке оригинала, не портированы.

## Dedup (локально, помечено в коде)
Зависимости из `miniutl.h` не тянутся крейтом, а локально помечены `dedup`:
`PvAlloc/PvRealloc/FreePv` (malloc/realloc/free) → `Vec` resize/clear;
`Min/Max` → `std::cmp::min/max`; `SWAP` → `utl_swap`; `Assert/DbgAssert` →
`assert!`; `uint8/uint32` → примитивы std. При централизованной дедупликации
эти локальные копии заменяются на общие типы — публичный API от этого не зависит,
кроме имён полей `m_*` (сохранены как в C++).

## Отступления от C++ (все задокументированы в lib.rs)
- Свежевыделенные байты занулены (в C++ — мусор malloc).
- `Assert`-нарушения паникуют вместо abort.
- `nBytesItem<=0` fallback: голый 256 без assert (иначе debug-тесты падают).
- Отрицательные count в owned-конструкторе/ensure — panic вместо huge malloc.
- Null external ptr + count>0 при конвертации → нули вместо UB memcpy.

## NEEDS
- Ничего блокирующего. Замечания на будущее:
  - `detach()` на owned отдаёт `*mut u8` без capacity — восстановить Vec
    снаружи сложно (нужен `from_raw_parts` с той же capacity); кому нужен
    возврат владения — читать байты до detach либо держать `cub_allocated`.
  - External-контракт unsafe: caller обязан держать
    `num_elements * sizeof(T)` байт валидными весь срок аттача.
  - Выравнивание T>1 в owned Vec<u8> полагается на выравнивание глобального
    аллокатора (на практике max-aligned) — в C++ это `malloc`.
  - Если центральная дедупликация даст общий `CUtlMemoryBase`, этот локальный
    тип — кандидат на замену; `CUtlMemory<T>` тогда пересаживается композицией.

## Проверка
- `cargo test` (локально, таргет в /tmp): **45 passed, 0 failed**
  (calc: 5, base: 24, typed: 6, fixed: 8, misc: 2; из них 12 should_panic).
  Cargo.lock после локального прогона удалён.
