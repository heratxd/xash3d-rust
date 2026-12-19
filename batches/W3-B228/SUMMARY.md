# W3-B228 — `xash3d/vgui_support/utlmemory.h` (368 строк) → Rust (crate `w3_b228`)

Пакет `w3_b228`, edition 2021, ноль зависимостей. Правки только внутри `batches/W3-B228/`
(`Cargo.toml`, `src/lib.rs`, этот файл). Портирован **именно vgui_support-вариант**
`CUtlMemory` (не miniutl): в этом файле нет отдельного счётчика элементов.

## API — done (real, без заглушек)

### Свободные функции (placement helpers, строки 39–59)
- `construct<T: Default>(*mut T)` / `Construct` — C++ `new(p) T` (`ptr::write` + `T::default()`).
- `copy_construct<T: Clone>(*mut T, &T)` / `CopyConstruct` — C++ `new(p) T(src)` (`Clone` = copy ctor).
- `destruct<T>(*mut T)` / `Destruct` — `drop_in_place` + под `debug_assertions` заливка `0xDD`
  (аналог C++ `_DEBUG`-`memset(0xDD, sizeof(T))`).
- Добавка вне C++: `construct_with<T>(*mut T, T)` — для `T` без `Default`.
- Добавка вне C++: безопасные `MaybeUninit`-варианты `construct_uninit` /
  `copy_construct_uninit` / `destruct_uninit` (тот же `0xDD`-poison в debug).

### `CUtlMemory<T>` (поля с C++-именами, приватные)
`m_pMemory: *mut T`, `m_nAllocationCount: i32`, `m_nGrowSize: i32`;
константа `EXTERNAL_BUFFER_MARKER = -1` (в C++ приватный enum, здесь приватный assoc const).

- Конструкторы: `new()` = C++ `(0, 0)`; `new_with_sizes(n_grow_size, n_init_allocation_count)` —
  основной C++-конструктор (дефолты C++ переданы через `new()`), `malloc` только при `init != 0`;
  `from_external_buffer` / `new_external_buffer` / `new_external` (`unsafe`, три алиаса) — второй C++-конструктор, `grow_size := -1`; crate-level `EXTERNAL_BUFFER_MARKER = -1`.
  Реализован `Default` (= `new()`), ручной `Debug`.
- Деструктор: `Drop` → `purge()` (элементы **не** деструктятся — как в C++, вызывающий обязан
  сам вызвать `destruct` по сконструированным элементам до drop/purge).
- Доступ: `Index<i32>`/`IndexMut<i32>` (`operator[]`), `element` (const) / `element_mut` + алиас
  `Element` (mut); невалидный индекс — `panic` (в C++ `Assert(IsIdxValid)` здесь no-op + UB,
  Rust паникует только в UB-кейсе).
- `is_idx_valid`/`IsIdxValid` — `(i >= 0) && i < count`.
- `base()` / `base_const()` / `base_mut()` (+ соотв. C++ `Base()`); указатель может меняться после grow.
- `num_allocated`/`NumAllocated` и `count`/`Count` — **оба** возвращают `m_nAllocationCount`
  (фишка этого варианта: отдельного `m_nSize` нет).
- `grow(num)`/`Grow`, `grow_one()` (= C++-дефолт `Grow()` с `num = 1`): пустой → первая аллокация
  `(31 + sizeof(T))/sizeof(T)` (кэш-линия); дальше `+= grow_size` или удвоение при `grow_size == 0`.
- `ensure_capacity(num)`/`EnsureCapacity`: ровно `num`, без округления ростом; no-op если уже хватает.
- `purge`/`Purge`; `is_externally_allocated`/`IsExternallyAllocated`; `set_grow_size`/`SetGrowSize`;
  `set_external_buffer`/`SetExternalBuffer` (`unsafe fn`: внешняя память — контракт вызывающего,
  как у external-конструкторов). У каждого метода — snake_case + C++-алиас.
- Добавка вне C++: `grow_size()` — геттер `m_nGrowSize`.

### Семантика / квирки оригинала (сохранены)
- Аллокация — настоящий extern `malloc`/`realloc`/`free` (как в W3-B211): `Vec` намеренно нет,
  память неинициализирована, элементы конструирует вызывающий.
- `Purge()` на внешнем буфере — **полный no-op** (указатель и count не сбрасываются) ⇒ `Drop` внешний буфер не трогает.
- `Grow`/`EnsureCapacity` на внешнем буфере — безусловный `return` (паники нет: `Assert(0)` в этой
  сборке — пустой макрос из `vgui_main.h`, портирован только return).
- При неудаче `realloc` старый указатель сохраняется, а `m_nAllocationCount` уже обновлён (как в C++).
- `SetGrowSize(>= 0)` на внешнем буфере снимает маркер «external» — объект начинает «владеть»
  чужим указателем и зафри бы его (в C++ так же; в Rust это задокументировано как опасный кворк).
- Отклонения только в UB-кейсах C++: переполнение `i32` — `wrapping_add`; ZST в `Grow`
  (`(31+0)/0` — UB в C++) — берётся `requested ≥ 1`; невалидный индекс доступа — паника.
- `Assert(...)` портирован в `debug_assert!` (релиз — no-op, как пустой `Assert` в vgui_support).

## Stub / placeholders
Нет. Внешних типов файл не требует.

## Dep-типы (local, dedup)
- `Assert!` (macro_export → `debug_assert!`) — из `vgui_main.h` (`#define Assert(x)` пустой) /
  tier0 в других сборках; помечен `DEDUP` в doc-комментарии. Интегратору слить с центральным `Assert`.

## NEEDS
- Интегратору: dedup макроса `Assert!` с центральным (если центр хочет всегда-активный `assert!` —
  меняется только тело макроса). Слить этот `CUtlMemory` с возможными miniutl/центральными версиями —
  **не терять семантику именно этого файла**: `Count() == NumAllocated()`, `Purge()` внешнего буфера
  сохраняет count, `EnsureCapacity` выделяет ровно `num`, первая аллокация — кэш-линия.
- Проверить линковку extern `malloc`/`realloc`/`free` под целевой платформой центра (на Linux — libc от std; zero-deps сохранён).
- Потребитель `utlvector.h` (тот же каталог): обязан конструировать/деструктить элементы через
  `construct`/`copy_construct`/`destruct` и не держать `&T`/`base()` через `grow`/`ensure_capacity`.

## Тесты
`cargo test` локально — **зелёно: 17 passed, 0 failed** (17 unit в `src/lib.rs`, 0 doc; debug и release).
Покрыто: дефолтный/инициализирующий ctor'ы, рост кэш-линией и удвоением (i32: 8→16→32→64),
фикс. `grow_size` (u8: 32→35→38→50), `EnsureCapacity` ровно (5, потом 9), `Purge` owned + переиспользование,
внешний буфер (grow/ensure/purge/drop — no-op, массив вызывающего цел), `SetExternalBuffer` поверх owned,
алиас `new_external` + `Base()`, кворк `SetGrowSize` на внешнем, ZST-grow,
construct/copy/destruct на `i32` и `String` (включая `0xDD` в debug) и `MaybeUninit`-хелперы,
`Debug`/`Default`, паника при индексе вне диапазона.
Не покрыто тестом: ветка неудачного `realloc` (код 1-в-1 как C++, надёжно форсировать нечем).
