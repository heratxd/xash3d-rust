//! Порт `xash3d/vgui_support/utlvector.h` (Valve `CUtlVector<T>` — growable
//! array с free list / стабильными индексами) в Rust.
//!
//! Standalone: package `w3_b230`, edition 2021, ноль зависимостей.
//!
//! Собственная логика файла перенесена дословно: ctor `(growSize, initSize)`
//! и ctor от внешней памяти, `operator[]`/`Element`, `Base`, `Count`/`Size`,
//! `IsValidIndex`/`InvalidIndex`, `AddToHead/Tail`, `InsertBefore/After`
//! (default- и copy-варианты), `AddMultipleToHead/Tail`,
//! `InsertMultipleBefore/After`, `SetSize/SetCount`, `CopyArray`,
//! `AddVectorToTail`, `Find/HasElement`, `EnsureCapacity/EnsureCount`,
//! `FastRemove/Remove/FindAndRemove/RemoveMultiple/RemoveAll`, `Purge`,
//! `PurgeAndDeleteElements`, `SetGrowSize`, protected `GrowVector` /
//! `ShiftElementsRight` / `ResetDbgInfo` (см. ниже про safe-адаптацию).
//!
//! Зависимость `utlmemory.h` (`CUtlMemory<T>`, `Construct`/`CopyConstruct`/
//! `Destruct`) локально повторена как dedup `CUtlMemory` с точной формулой
//! роста из `CUtlMemory::Grow`/`EnsureCapacity` (cache-line минимум
//! `(31 + sizeof(T)) / sizeof(T)`, затем удвоение или `+ growSize`), т.к.
//! `CUtlVector` держит `m_Memory` и `GrowVector` считает именно по
//! `NumAllocated()`. Placement new / `memmove` / `memcpy` / `Destruct` в
//! safe-Rust заменены операциями над `Vec<T>` (`insert`/`splice`/`remove`,
//! drop вместо `~T()`): наблюдаемая семантика (порядок элементов, счётчики,
//! `NumAllocated`, возврат индексов) та же, UB при провалах `Assert`
//! заменено на panic там, где C неопределён (см. SUMMARY).

use std::fmt;
use std::ops::{Index, IndexMut};

// --- dedup: CUtlMemory из utlmemory.h --------------------------------------

/// dedup: `CUtlMemory<T>` (`vgui_support/utlmemory.h`) — ровно та часть,
/// которую использует `CUtlVector`: счётчик аллокаций `m_nAllocationCount`,
/// `m_nGrowSize` (маркер внешней памяти `EXTERNAL_BUFFER_MARKER = -1`),
/// `Grow`, `EnsureCapacity`, `Purge`, `SetGrowSize`,
/// `IsExternallyAllocated`, `NumAllocated`/`Count`, `IsIdxValid`, `Base`.
/// В C память — сырой `malloc`/`realloc` без сконструированных элементов;
/// здесь constructed-префикс живёт в `Vec<T>` (`len` == число живых
/// элементов для `CUtlVector`, для standalone-памяти — число записанных),
/// остальное до `allocation_count` — зарезервированная ёмкость.
#[derive(Debug, Clone)]
pub struct CUtlMemory<T> {
    elements: Vec<T>,
    allocation_count: i32,
    grow_size: i32,
}

impl<T> Default for CUtlMemory<T> {
    fn default() -> Self {
        Self::new(0, 0)
    }
}

impl<T> CUtlMemory<T> {
    /// `EXTERNAL_BUFFER_MARKER = -1` (`utlmemory.h:113-116`).
    pub const EXTERNAL_BUFFER_MARKER: i32 = -1;

    /// Ctor `CUtlMemory(nGrowSize = 0, nInitAllocationCount = 0)`:
    /// `Assert((nGrowSize >= 0) && (nGrowSize != EXTERNAL_BUFFER_MARKER))`,
    /// при ненулевом initSize — `malloc(initSize * sizeof(T))`, элементов
    /// при этом не конструируется (`NumAllocated == initSize`).
    pub fn new(grow_size: i32, init_size: i32) -> Self {
        assert!(
            grow_size >= 0,
            "CUtlMemory: grow size must be >= 0 (EXTERNAL_BUFFER_MARKER is reserved)"
        );
        assert!(init_size >= 0, "CUtlMemory: init size must be >= 0");
        Self {
            elements: Vec::with_capacity(init_size as usize),
            allocation_count: init_size,
            grow_size,
        }
    }

    /// Ctor `CUtlMemory(T* pMemory, int numElements)` — память внешняя:
    /// `m_nGrowSize = EXTERNAL_BUFFER_MARKER`. Safe-аналог: сырой указатель
    /// не храним, запоминаем только ёмкость `numElements` внешней памяти
    /// (элементы при этом живут в нашем `Vec` — см. SUMMARY).
    pub fn with_external_memory(num_elements: i32) -> Self {
        assert!(num_elements >= 0, "CUtlMemory: external size must be >= 0");
        Self {
            elements: Vec::with_capacity(num_elements as usize),
            allocation_count: num_elements,
            grow_size: Self::EXTERNAL_BUFFER_MARKER,
        }
    }

    /// Alias имени ctor от внешней памяти.
    pub fn with_external_buffer_capacity(num_elements: i32) -> Self {
        Self::with_external_memory(num_elements)
    }

    /// `SetExternalBuffer(T* pMemory, int numElements)`: сначала `Purge()`,
    /// затем внешняя память на `numElements` и маркер `-1`.
    pub fn set_external_buffer_capacity(&mut self, num_elements: i32) {
        self.purge();
        assert!(num_elements >= 0, "CUtlMemory: external size must be >= 0");
        self.allocation_count = num_elements;
        self.grow_size = Self::EXTERNAL_BUFFER_MARKER;
        self.reserve_to_allocation();
    }

    /// `operator[](i)` / `Element(i)`: `Assert(IsIdxValid(i))`, т.е.
    /// `0 <= i < NumAllocated()`. В C чтение до `NumAllocated` при
    /// не сконструированном элементе — UB; здесь panic ещё и на
    /// не сконструированном слоте (`i >= len`).
    pub fn element(&self, i: i32) -> &T {
        assert!(
            self.is_idx_valid(i),
            "CUtlMemory::Element index out of range"
        );
        self.elements
            .get(i as usize)
            .expect("CUtlMemory::Element unconstructed slot")
    }

    /// `operator[](i)` / `Element(i)` (mutable вариант).
    pub fn element_mut(&mut self, i: i32) -> &mut T {
        assert!(
            self.is_idx_valid(i),
            "CUtlMemory::Element index out of range"
        );
        self.elements
            .get_mut(i as usize)
            .expect("CUtlMemory::Element unconstructed slot")
    }

    /// `IsIdxValid(i)`: `(i >= 0) && (i < m_nAllocationCount)`.
    pub fn is_idx_valid(&self, i: i32) -> bool {
        (i >= 0) && (i < self.allocation_count)
    }

    /// `Base()` — базовый адрес (в Rust — срез сконструированных элементов;
    /// может измениться при росте, как и в C).
    pub fn base(&self) -> &[T] {
        &self.elements
    }

    pub fn base_mut(&mut self) -> &mut [T] {
        &mut self.elements
    }

    /// `NumAllocated()`: `m_nAllocationCount`.
    pub fn num_allocated(&self) -> i32 {
        self.allocation_count
    }

    /// `Count()`: в `CUtlMemory` то же, что `NumAllocated()`.
    pub fn count(&self) -> i32 {
        self.allocation_count
    }

    /// `IsExternallyAllocated()`: `m_nGrowSize == EXTERNAL_BUFFER_MARKER`.
    pub fn is_externally_allocated(&self) -> bool {
        self.grow_size == Self::EXTERNAL_BUFFER_MARKER
    }

    /// Текущий `m_nGrowSize` (внешней памяти — `-1`).
    pub fn grow_size(&self) -> i32 {
        self.grow_size
    }

    /// `SetGrowSize(nSize)`: `Assert((nSize >= 0) && (nSize != MARKER))`.
    /// Как в C, запись перекрывает маркер внешней памяти (память
    /// становится «своей» для целей роста/`Purge`).
    pub fn set_grow_size(&mut self, size: i32) {
        assert!(
            size >= 0,
            "CUtlMemory::SetGrowSize size must be >= 0 (EXTERNAL_BUFFER_MARKER is reserved)"
        );
        self.grow_size = size;
    }

    fn reserve_to_allocation(&mut self) {
        let alloc = self.allocation_count.max(0) as usize;
        let len = self.elements.len();
        if alloc > len {
            self.elements.reserve_exact(alloc - len);
        }
    }

    /// `Grow(num = 1)` — дословно `utlmemory.h:266-314`: при внешней памяти
    /// `Assert(0)` (здесь panic, в C при выключенном Assert — тихий UB);
    /// запрос `allocation + num` добивается cache-line минимумом
    /// `(31 + sizeof(T)) / sizeof(T)` из нуля, дальше шагами `growSize`
    /// либо удвоением. `realloc`-failure в C игнорируется — здесь
    /// `reserve` паникует при OOM.
    pub fn grow(&mut self, num: i32) {
        assert!(num > 0, "CUtlMemory::Grow num must be > 0");
        assert!(
            !self.is_externally_allocated(),
            "CUtlMemory::Grow cannot grow externally allocated memory"
        );
        let requested = self
            .allocation_count
            .checked_add(num)
            .expect("CUtlMemory::Grow allocation overflow");
        while self.allocation_count < requested {
            if self.allocation_count != 0 {
                if self.grow_size != 0 {
                    self.allocation_count = self
                        .allocation_count
                        .checked_add(self.grow_size)
                        .expect("CUtlMemory::Grow allocation overflow");
                } else {
                    self.allocation_count = self
                        .allocation_count
                        .checked_mul(2)
                        .expect("CUtlMemory::Grow allocation overflow");
                }
            } else {
                // At least as big as a cache line (32 байта, как в C).
                let elem = core::mem::size_of::<T>().max(1);
                self.allocation_count = ((31 + elem) / elem) as i32;
            }
        }
        self.reserve_to_allocation();
    }

    /// `EnsureCapacity(num)`: уже хватает — ничего; внешняя память —
    /// `Assert(0)` (здесь panic); иначе `allocation = num` ровно (без
    /// правил роста) + `realloc`/`malloc`.
    pub fn ensure_capacity(&mut self, num: i32) {
        if self.allocation_count >= num {
            return;
        }
        assert!(
            !self.is_externally_allocated(),
            "CUtlMemory::EnsureCapacity cannot grow externally allocated memory"
        );
        assert!(num >= 0, "CUtlMemory::EnsureCapacity num must be >= 0");
        self.allocation_count = num;
        self.reserve_to_allocation();
    }

    /// `Purge()`: своя память — `free` + `allocation = 0`; внешняя —
    /// ничего (памятью владеет вызывающий). Здесь элементы при этом
    /// дропаются (`Vec::clear`) — в C сырой `free` деструкторы не зовёт.
    pub fn purge(&mut self) {
        if !self.is_externally_allocated() {
            self.elements.clear();
            self.allocation_count = 0;
            self.elements.shrink_to_fit();
        }
    }
}

// --- CUtlVector -------------------------------------------------------------

/// `CUtlVector<T>` (`utlvector.h:37-144`): growable array, элементы всегда
/// подряд, при вставках/удалениях могут переезжать (в C — `realloc` +
/// `memmove`, здесь — `Vec`), на элементы нельзя держать указатели —
/// адрес из [`CUtlVector::base`] при следующем росте недействителен.
///
/// Поля — как в C: `m_Memory: CUtlMemory<T>`, `m_Size: int` (число живых
/// элементов; в инварианте на границах публичных вызовов
/// `m_Size == m_Memory.elements.len()`), `m_pElements` — дебаг-зеркало
/// базы (`ResetDbgInfo` после каждого изменения аллокации).
pub struct CUtlVector<T> {
    memory: CUtlMemory<T>,
    size: i32,
    elements_ptr: *const T,
}

impl<T> fmt::Debug for CUtlVector<T>
where
    T: fmt::Debug,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CUtlVector")
            .field("elements", &self.memory.elements)
            .field("m_Size", &self.size)
            .field("NumAllocated", &self.memory.num_allocated())
            .field("grow_size", &self.memory.grow_size())
            .finish()
    }
}

impl<T> Default for CUtlVector<T> {
    /// `CUtlVector(growSize = 0, initSize = 0)`.
    fn default() -> Self {
        Self::new(0, 0)
    }
}

impl<T> CUtlVector<T> {
    // Ctor `CUtlVector(growSize = 0, initSize = 0)`:
    // `m_Memory(growSize, initSize), m_Size(0)` + `ResetDbgInfo()`.
    // `initSize` — это начальная *аллокация* памяти, не число элементов:
    // `Count() == 0`, `NumAllocated() == initSize`.
    pub fn new(grow_size: i32, init_size: i32) -> Self {
        let memory = CUtlMemory::new(grow_size, init_size);
        let mut v = Self {
            memory,
            size: 0,
            elements_ptr: core::ptr::null(),
        };
        v.reset_dbg_info();
        v
    }

    /// Ctor `CUtlVector(T* pMemory, int numElements)` — внешняя память
    /// на `numElements`, `m_Size(0)`. Safe-аналог: указатель не хранится,
    /// только ёмкость; элементы, добавленные в пределах ёмкости, живут
    /// в нашем `Vec`, а не в буфере вызывающего (см. SUMMARY). Рост
    /// такой памяти — panic (`Assert(0)` в `CUtlMemory::Grow`).
    pub fn with_external_memory(num_elements: i32) -> Self {
        let memory = CUtlMemory::with_external_memory(num_elements);
        let mut v = Self {
            memory,
            size: 0,
            elements_ptr: core::ptr::null(),
        };
        v.reset_dbg_info();
        v
    }

    /// Alias имени ctor от внешней памяти.
    pub fn with_external_buffer_capacity(num_elements: i32) -> Self {
        Self::with_external_memory(num_elements)
    }

    /// Protected ctor `CUtlVector(CUtlVector const& vec) { Assert(0); }`:
    /// копирование-конструктор в C запрещён. В Rust вместо него —
    /// [`Clone`] (глубокая копия, см. ручной `Clone` ниже) и
    /// [`CUtlVector::assign_from`] (аналог `operator=`).
    ///
    /// `ResetDbgInfo()` (`utlvector.h:152-155`): `m_pElements = m_Memory.Base()`.
    fn reset_dbg_info(&mut self) {
        self.elements_ptr = self.memory.elements.as_ptr();
    }

    /// Дебаг-зеркало `m_pElements`: сырой указатель на базу (может
    /// устареть при росте — как в C; никогда не разыменовывается здесь).
    pub fn dbg_elements_ptr(&self) -> *const T {
        self.elements_ptr
    }

    /// `operator[](i)` / `Element(i)`: `Assert(IsValidIndex(i))`.
    /// Здесь выход за `Count()` — panic (в C при выключенном Assert — UB).
    pub fn element(&self, i: i32) -> &T {
        assert!(
            self.is_valid_index(i),
            "CUtlVector::Element index out of range"
        );
        &self.memory.elements[i as usize]
    }

    /// `operator[](i)` / `Element(i)` (mutable вариант).
    pub fn element_mut(&mut self, i: i32) -> &mut T {
        assert!(
            self.is_valid_index(i),
            "CUtlVector::Element index out of range"
        );
        &mut self.memory.elements[i as usize]
    }

    /// `Base()` (const): база элементов, может измениться при росте.
    pub fn base(&self) -> &[T] {
        &self.memory.elements
    }

    /// `Base()`: база элементов (mutable).
    pub fn base_mut(&mut self) -> &mut [T] {
        &mut self.memory.elements
    }

    /// `Count()` / `Size()` (deprecated!) — дословно `m_Size`.
    pub fn count(&self) -> i32 {
        self.size
    }

    /// `Size()` — deprecated алиас `Count()` (как в C).
    pub fn size(&self) -> i32 {
        self.size
    }

    /// `IsValidIndex(i)`: `(i >= 0) && (i < m_Size)`.
    pub fn is_valid_index(&self, i: i32) -> bool {
        (i >= 0) && (i < self.size)
    }

    /// `InvalidIndex()`: `-1`.
    pub const fn invalid_index() -> i32 {
        -1
    }

    /// `m_Memory.NumAllocated()` — сколько элементов помещается без роста
    /// (в C метод вектора не выставлен наружу, но `GrowVector` им пользуется;
    /// здесь выставлен для наблюдаемости роста).
    pub fn num_allocated(&self) -> i32 {
        self.memory.num_allocated()
    }

    /// `m_Memory.IsExternallyAllocated()`.
    pub fn is_externally_allocated(&self) -> bool {
        self.memory.is_externally_allocated()
    }

    /// Текущий grow size памяти (`-1` — внешняя память).
    pub fn grow_size(&self) -> i32 {
        self.memory.grow_size()
    }

    /// `GrowVector(num = 1)` (protected): если
    /// `m_Size + num - 1 >= NumAllocated`, то
    /// `m_Memory.Grow(m_Size + num - NumAllocated)`; затем `m_Size += num`,
    /// `ResetDbgInfo()`. Здесь `m_Size` увеличивается до фактической
    /// вставки элементов вызывающим (на границах вызовов инвариант
    /// `m_Size == elements.len()` восстановлен).
    fn grow_vector(&mut self, num: i32) {
        assert!(num > 0, "CUtlVector::GrowVector num must be > 0");
        let needed_last = self
            .size
            .checked_add(num - 1)
            .expect("CUtlVector::GrowVector overflow");
        if needed_last >= self.memory.num_allocated() {
            let grow_by = self
                .size
                .checked_add(num)
                .expect("CUtlVector::GrowVector overflow")
                .checked_sub(self.memory.num_allocated())
                .expect("CUtlVector::GrowVector overflow");
            self.memory.grow(grow_by);
        }
        self.size = self
            .size
            .checked_add(num)
            .expect("CUtlVector::GrowVector overflow");
        self.reset_dbg_info();
    }

    /// `ShiftElementsRight(elem, num = 1)` (protected):
    /// `numToMove = m_Size - elem - num`, при `numToMove > 0 && num > 0` —
    /// `memmove(&Element(elem+num), &Element(elem), ...)`.
    /// Safe-аналог для `Vec`: gap из `num` вставляется в `elem`
    /// (`splice` пустым итератором с default-плейсхолдерами), сегмент
    /// сдвигается вправо; вызывающий затем конструирует gap (в C —
    /// placement new по битовым дублям после `memmove`).
    pub(crate) fn shift_elements_right(&mut self, elem: i32, num: i32)
    where
        T: Default,
    {
        assert!(
            self.is_valid_index(elem) || self.size == 0 || num == 0,
            "CUtlVector::ShiftElementsRight invalid element"
        );
        let num_to_move = self.size - elem - num;
        // В C при numToMove == 0 memmove пропускается, а gap потом
        // конструируется вызывающим в сырой памяти. В Vec плейсхолдеры
        // нужны в любом случае (в т.ч. вставка в хвост), поэтому splice
        // делается при num > 0 всегда.
        let _ = num_to_move;
        if num > 0 {
            let start = elem as usize;
            let defaults: Vec<T> = (0..num).map(|_| T::default()).collect();
            self.memory.elements.splice(start..start, defaults);
            self.reset_dbg_info();
        }
    }

    fn assert_insert_index(&self, elem: i32) {
        assert!(
            elem == self.count() || self.is_valid_index(elem),
            "CUtlVector insert index out of range"
        );
    }

    /// Общее ядро вставок с готовыми значениями: `Assert` индекса
    /// (`elem == Count() || IsValidIndex(elem)`, при `num == 0` — ранний
    /// выход в `InsertMultipleBefore`, индекс не проверяется), один
    /// `GrowVector(values.len())`, сдвиг + вставка одним `splice`.
    /// Возвращает `elem` (как C-методы вставки).
    fn insert_values_at(&mut self, elem: i32, values: Vec<T>) -> i32 {
        if values.is_empty() {
            return elem;
        }
        self.assert_insert_index(elem);
        let num = values.len() as i32;
        self.grow_vector(num);
        let start = elem as usize;
        self.memory.elements.splice(start..start, values);
        self.reset_dbg_info();
        elem
    }

    /// `InsertBefore(elem, src)` с owned-значением (аналог copy-ctor
    /// варианта, в Rust без лишнего клонирования): `GrowVector`,
    /// сдвиг вправо, `CopyConstruct(&Element(elem), src)`.
    pub fn insert_before_with(&mut self, elem: i32, value: T) -> i32 {
        self.insert_values_at(elem, vec![value])
    }

    /// `InsertAfter(elem, src)`: `InsertBefore(elem + 1, src)`.
    pub fn insert_after_with(&mut self, elem: i32, value: T) -> i32 {
        let at = elem
            .checked_add(1)
            .expect("CUtlVector::InsertAfter overflow");
        self.insert_before_with(at, value)
    }

    /// `AddToHead(src)`: `InsertBefore(0, src)`.
    pub fn add_to_head_with(&mut self, value: T) -> i32 {
        self.insert_before_with(0, value)
    }

    /// `AddToTail(src)`: `InsertBefore(m_Size, src)`.
    pub fn add_to_tail_with(&mut self, value: T) -> i32 {
        let at = self.size;
        self.insert_before_with(at, value)
    }

    /// Owned-вариант `InsertMultipleBefore(elem, num, pToInsert)`:
    /// `pToInsert` — уже готовые значения (их число и есть `num`).
    pub fn insert_multiple_before_owned(&mut self, elem: i32, values: Vec<T>) -> i32 {
        self.insert_values_at(elem, values)
    }

    /// Owned-вариант добавления нескольких в хвост.
    pub fn add_multiple_to_tail_owned(&mut self, values: Vec<T>) -> i32 {
        let at = self.size;
        self.insert_values_at(at, values)
    }

    /// `EnsureCapacity(num)`: `m_Memory.EnsureCapacity(num)` +
    /// `ResetDbgInfo()`. Число элементов не меняется.
    pub fn ensure_capacity(&mut self, num: i32) {
        self.memory.ensure_capacity(num);
        self.reset_dbg_info();
    }

    /// `SetGrowSize(size)`: `m_Memory.SetGrowSize(size)`.
    pub fn set_grow_size(&mut self, size: i32) {
        self.memory.set_grow_size(size);
    }

    /// `FastRemove(elem)` (`Assert(IsValidIndex(elem))`): деструкт
    /// элемента, последний копируется на его место (`memcpy`), `--m_Size`.
    /// Порядок не сохраняется; деструкт последнего при этом не зовётся
    /// (он «переехал»). Здесь — `Vec::swap_remove`.
    pub fn fast_remove(&mut self, elem: i32) {
        assert!(
            self.is_valid_index(elem),
            "CUtlVector::FastRemove invalid index"
        );
        self.memory.elements.swap_remove(elem as usize);
        self.size -= 1;
        self.reset_dbg_info();
    }

    /// `Remove(elem)`: деструкт, `ShiftElementsLeft(elem)`, `--m_Size`.
    /// Порядок сохраняется, элементы сдвигаются влево (`Vec::remove`).
    pub fn remove(&mut self, elem: i32) {
        assert!(
            self.is_valid_index(elem),
            "CUtlVector::Remove invalid index"
        );
        self.memory.elements.remove(elem as usize);
        self.size -= 1;
        self.reset_dbg_info();
    }

    /// `RemoveMultiple(elem, num)`: `Assert` индекса и `elem + num <= Count()`,
    /// деструкты с `elem + num - 1` вниз до `elem`, сдвиг влево,
    /// `m_Size -= num`. Здесь деструкты — в том же обратном порядке
    /// (повторные `remove` с хвоста диапазона), сдвиг — побочный эффект.
    pub fn remove_multiple(&mut self, elem: i32, num: i32) {
        assert!(
            self.is_valid_index(elem),
            "CUtlVector::RemoveMultiple invalid index"
        );
        assert!(
            elem.checked_add(num)
                .expect("CUtlVector::RemoveMultiple overflow")
                <= self.count(),
            "CUtlVector::RemoveMultiple range out of bounds"
        );
        let mut remaining = num;
        while remaining > 0 {
            let idx = elem + remaining - 1;
            self.memory.elements.remove(idx as usize);
            self.size -= 1;
            remaining -= 1;
        }
        self.reset_dbg_info();
    }

    /// `RemoveAll()`: деструкты с конца, `m_Size = 0`; память НЕ
    /// освобождается (`NumAllocated` сохраняется).
    pub fn remove_all(&mut self) {
        self.memory.elements.clear();
        self.size = 0;
        self.reset_dbg_info();
    }

    /// `Purge()`: `RemoveAll()` + `m_Memory.Purge()` + `ResetDbgInfo()`.
    /// Для своей памяти `NumAllocated` становится 0, для внешней —
    /// остаётся (памятью владеет вызывающий).
    pub fn purge(&mut self) {
        self.remove_all();
        self.memory.purge();
        self.reset_dbg_info();
    }
}

impl<T> Clone for CUtlVector<T>
where
    T: Clone,
{
    /// Rust-аналог запрещённого в C copy-ctor (`Assert(0)`): глубокая
    /// копия элементов и учёта аллокации (аллокация источника
    /// сохраняется, дебаг-указатель пересчитывается на свой буфер).
    fn clone(&self) -> Self {
        let mut v = Self {
            memory: self.memory.clone(),
            size: self.size,
            elements_ptr: core::ptr::null(),
        };
        v.reset_dbg_info();
        v
    }
}

impl<T> Index<usize> for CUtlVector<T> {
    /// `operator[](i)` (usize-индекс; границы дублируют панику среза Vec).
    type Output = T;
    fn index(&self, index: usize) -> &T {
        &self.memory.elements[index]
    }
}

impl<T> IndexMut<usize> for CUtlVector<T> {
    fn index_mut(&mut self, index: usize) -> &mut T {
        &mut self.memory.elements[index]
    }
}

// --- default-конструирование (варианты без src) -----------------------------

impl<T> CUtlVector<T>
where
    T: Default,
{
    /// `AddToHead()`: `InsertBefore(0)`, элемент — default.
    pub fn add_to_head(&mut self) -> i32 {
        self.insert_before(0)
    }

    /// `AddToTail()`: `InsertBefore(m_Size)`, элемент — default.
    pub fn add_to_tail(&mut self) -> i32 {
        self.insert_before(self.size)
    }

    /// `InsertAfter(elem)`: `InsertBefore(elem + 1)`.
    pub fn insert_after(&mut self, elem: i32) -> i32 {
        let at = elem
            .checked_add(1)
            .expect("CUtlVector::InsertAfter overflow");
        self.insert_before(at)
    }

    /// `InsertBefore(elem)`: `Assert((elem == Count()) || IsValidIndex(elem))`,
    /// `GrowVector`, `ShiftElementsRight(elem)`, `Construct(&Element(elem))`.
    pub fn insert_before(&mut self, elem: i32) -> i32 {
        self.insert_multiple_before(elem, 1)
    }

    /// `AddMultipleToHead(num)`: `InsertMultipleBefore(0, num)`.
    pub fn add_multiple_to_head(&mut self, num: i32) -> i32 {
        self.insert_multiple_before(0, num)
    }

    /// `AddMultipleToTail(num, pToCopy = NULL)`: `InsertMultipleBefore(m_Size, num, pToCopy)`;
    /// здесь вариант без копирования (копия — [`CUtlVector::add_multiple_to_tail_with_copy`]
    /// и [`CUtlVector::add_multiple_to_tail_opt`]).
    pub fn add_multiple_to_tail(&mut self, num: i32) -> i32 {
        let at = self.size;
        self.insert_multiple_before(at, num)
    }

    /// `InsertMultipleAfter(elem, num)`: `InsertMultipleBefore(elem + 1, num)`
    /// (в C у этого варианта нет `pToCopy` — сохранено).
    pub fn insert_multiple_after(&mut self, elem: i32, num: i32) -> i32 {
        // num == 0 в C возвращается из InsertMultipleBefore до Assert;
        // elem+1 при этом не вычисляется значимо, но overflow всё же ловим.
        let at = elem
            .checked_add(1)
            .expect("CUtlVector::InsertMultipleAfter overflow");
        self.insert_multiple_before(at, num)
    }

    /// `InsertMultipleBefore(elem, num, pToInsert = NULL)` без копирования:
    /// при `num == 0` — ранний `return elem` (индекс даже не проверяется,
    /// как в C); иначе `Assert` индекса, `GrowVector(num)`,
    /// `ShiftElementsRight(elem, num)`, затем `Construct` каждого нового.
    /// Отрицательный `num` в C — UB, здесь panic.
    pub fn insert_multiple_before(&mut self, elem: i32, num: i32) -> i32 {
        if num == 0 {
            return elem;
        }
        assert!(num > 0, "CUtlVector::InsertMultipleBefore num must be >= 0");
        self.assert_insert_index(elem);
        self.grow_vector(num);
        self.shift_elements_right(elem, num);
        // Manual loop вместо `clone_from`: этот impl ограничен только
        // `T: Default` (без `Clone`), поэтому `Clone::clone_from` здесь недоступен.
        let start = elem as usize;
        for slot in &mut self.memory.elements[start..start + num as usize] {
            *slot = T::default();
        }
        elem
    }

    /// `SetCount(count)`: `RemoveAll()` + `AddMultipleToTail(count)`
    /// (новые элементы — default). Память не освобождается сверх роста.
    pub fn set_count(&mut self, count: i32) {
        assert!(count >= 0, "CUtlVector::SetCount count must be >= 0");
        self.remove_all();
        self.add_multiple_to_tail(count);
    }

    /// `SetSize(size)`: `SetCount(size)`.
    pub fn set_size(&mut self, size: i32) {
        self.set_count(size);
    }

    /// `EnsureCount(num)`: если `Count() < num` — `AddMultipleToTail(num - Count())`.
    pub fn ensure_count(&mut self, num: i32) {
        if self.count() < num {
            let extra = num - self.count();
            self.add_multiple_to_tail(extra);
        }
    }
}

// --- copy-варианты (T: Clone) ------------------------------------------------

impl<T> CUtlVector<T>
where
    T: Clone,
{
    /// `InsertBefore(elem, src)`: `GrowVector`, сдвиг, `CopyConstruct`.
    pub fn insert_before_clone(&mut self, elem: i32, src: &T) -> i32 {
        self.insert_before_with(elem, src.clone())
    }

    /// `InsertAfter(elem, src)`.
    pub fn insert_after_clone(&mut self, elem: i32, src: &T) -> i32 {
        let at = elem
            .checked_add(1)
            .expect("CUtlVector::InsertAfter overflow");
        self.insert_before_clone(at, src)
    }

    /// `AddToHead(src)`.
    pub fn add_to_head_clone(&mut self, src: &T) -> i32 {
        self.insert_before_clone(0, src)
    }

    /// `AddToTail(src)`.
    pub fn add_to_tail_clone(&mut self, src: &T) -> i32 {
        let at = self.size;
        self.insert_before_clone(at, src)
    }

    /// `InsertMultipleBefore(elem, num, pToInsert)` с копированием первых
    /// `num` элементов среза (в C `pToInsert` обязан быть массивом длины
    /// `num`; короткий срез здесь — panic вместо чтения за границей).
    /// При `num == 0` — ранний `return elem`, как в C.
    pub fn insert_multiple_before_with_copy(&mut self, elem: i32, num: i32, src: &[T]) -> i32 {
        if num == 0 {
            return elem;
        }
        assert!(num > 0, "CUtlVector::InsertMultipleBefore num must be >= 0");
        assert!(
            (src.len() as i32) >= num,
            "CUtlVector::InsertMultipleBefore source slice shorter than num"
        );
        let values: Vec<T> = src[..num as usize].to_vec();
        self.insert_values_at(elem, values)
    }

    /// `AddMultipleToTail(num, pToCopy)` с копированием.
    pub fn add_multiple_to_tail_with_copy(&mut self, num: i32, src: &[T]) -> i32 {
        let at = self.size;
        self.insert_multiple_before_with_copy(at, num, src)
    }

    /// `CopyArray(pArray, size)`: `SetSize(size)`, затем поэлементное
    /// присваивание. Здесь одним `insert` после `RemoveAll` — тот же
    /// наблюдаемый результат и тот же один `GrowVector(size)`.
    pub fn copy_array(&mut self, src: &[T]) {
        let values = src.to_vec();
        self.remove_all();
        self.insert_values_at(0, values);
    }

    /// `operator=(other)`: `CopyArray(other.Base(), other.Count())`.
    /// Работает и при самосприсваивании (значения предварительно клонируются).
    pub fn assign_from(&mut self, other: &CUtlVector<T>) {
        let values = other.memory.elements.clone();
        self.remove_all();
        self.insert_values_at(0, values);
    }

    /// `AddVectorToTail(src)`: место в хвосте (`AddMultipleToTail`),
    /// поэлементное копирование, возврат базы (`Count()` до добавления).
    /// Значения клонируются заранее, поэтому рост вектора не ломает чтение
    /// источника (в C при `src == self` чтение идёт уже по выросшему вектору).
    pub fn add_vector_to_tail(&mut self, src: &CUtlVector<T>) -> i32 {
        let values = src.memory.elements.clone();
        let base = self.count();
        self.insert_values_at(base, values);
        base
    }
}

impl<T> CUtlVector<T>
where
    T: Clone + Default,
{
    /// `InsertMultipleBefore(elem, num, pToInsert)` с опциональной копией —
    /// полная сигнатура C с `pToInsert = NULL` по умолчанию:
    /// `None` — только default-конструирование, `Some(slice)` — копия.
    pub fn insert_multiple_before_opt(&mut self, elem: i32, num: i32, src: Option<&[T]>) -> i32 {
        match src {
            Some(slice) => self.insert_multiple_before_with_copy(elem, num, slice),
            None => self.insert_multiple_before(elem, num),
        }
    }

    /// `AddMultipleToTail(num, pToCopy)` — полная сигнатура C.
    pub fn add_multiple_to_tail_opt(&mut self, num: i32, src: Option<&[T]>) -> i32 {
        let at = self.size;
        self.insert_multiple_before_opt(at, num, src)
    }
}

// --- поиск (T: PartialEq) -----------------------------------------------------

impl<T> CUtlVector<T>
where
    T: PartialEq,
{
    /// `Find(src)`: первый индекс с `Element(i) == src`, иначе `-1`
    /// (`InvalidIndex()`).
    pub fn find(&self, src: &T) -> i32 {
        for (i, e) in self.memory.elements.iter().enumerate() {
            if *e == *src {
                return i as i32;
            }
        }
        Self::invalid_index()
    }

    /// `HasElement(src)`: `Find(src) >= 0` (в C метод не const — здесь const).
    pub fn has_element(&self, src: &T) -> bool {
        self.find(src) >= 0
    }

    /// `FindAndRemove(src)`: первое вхождение, удаление со сдвигом;
    /// нет такого — ничего.
    pub fn find_and_remove(&mut self, src: &T) {
        let elem = self.find(src);
        if elem != -1 {
            self.remove(elem);
        }
    }
}

// --- PurgeAndDeleteElements для heap-элементов --------------------------------

impl<T> CUtlVector<Box<T>> {
    /// `PurgeAndDeleteElements()`: `delete Element(i)` для каждого, затем
    /// `Purge()`. В C `T` здесь — указательный тип; в Rust heap-элементы —
    /// `Box<U>`, `Purge` (drop вектора `Box`-ов) их и удаляет.
    pub fn purge_and_delete_elements(&mut self) {
        self.purge();
    }
}

// --- тесты ---------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    struct Tracked(Rc<Cell<i32>>);
    impl Drop for Tracked {
        fn drop(&mut self) {
            self.0.set(self.0.get() + 1);
        }
    }

    #[test]
    fn new_defaults_empty() {
        let v: CUtlVector<i32> = CUtlVector::new(0, 0);
        assert_eq!(v.count(), 0);
        assert_eq!(v.size(), 0);
        assert_eq!(v.num_allocated(), 0);
        assert!(v.base().is_empty());
        assert!(!v.is_valid_index(0));
        assert_eq!(CUtlVector::<i32>::invalid_index(), -1);
        assert!(!v.is_externally_allocated());
    }

    #[test]
    fn init_size_is_allocation_not_count() {
        let mut v: CUtlVector<i32> = CUtlVector::new(0, 16);
        assert_eq!(v.count(), 0);
        assert_eq!(v.num_allocated(), 16);
        // Первые 16 влезают без роста.
        for i in 0..16 {
            assert_eq!(v.add_to_tail_with(i), i);
        }
        assert_eq!(v.num_allocated(), 16);
        assert_eq!(v.base(), &(0..16).collect::<Vec<_>>()[..]);
        v.add_to_tail_with(16);
        assert_eq!(v.num_allocated(), 32); // Grow(1): 16 -> удвоение
    }

    #[test]
    fn growth_cacheline_then_doubling_i32() {
        let mut v: CUtlVector<i32> = CUtlVector::new(0, 0);
        v.add_to_tail_with(0);
        // (31 + 4) / 4 = 8
        assert_eq!(v.num_allocated(), 8);
        for _ in 1..8 {
            v.add_to_tail_with(0);
        }
        assert_eq!(v.num_allocated(), 8);
        v.add_to_tail_with(0); // 9-й
        assert_eq!(v.num_allocated(), 16);
        for _ in 9..16 {
            v.add_to_tail_with(0);
        }
        v.add_to_tail_with(0); // 17-й
        assert_eq!(v.num_allocated(), 32);
        assert_eq!(v.count(), 17);
    }

    #[test]
    fn growth_fixed_grow_size() {
        let mut v: CUtlVector<i32> = CUtlVector::new(4, 0);
        v.add_to_tail_with(0);
        assert_eq!(v.num_allocated(), 8); // cache-line из нуля, growSize не участвует
        for _ in 1..8 {
            v.add_to_tail_with(0);
        }
        v.add_to_tail_with(0); // 9-й: Grow(1) -> 8+4
        assert_eq!(v.num_allocated(), 12);
        for _ in 9..12 {
            v.add_to_tail_with(0);
        }
        v.add_to_tail_with(0); // 13-й: 12+4
        assert_eq!(v.num_allocated(), 16);
    }

    #[test]
    fn growth_cacheline_u8_is_32() {
        let mut v: CUtlVector<u8> = CUtlVector::new(0, 0);
        v.add_to_tail_with(1);
        assert_eq!(v.num_allocated(), 32); // (31+1)/1
    }

    #[test]
    fn growth_add_multiple_one_grow() {
        let mut v: CUtlVector<i32> = CUtlVector::new(0, 0);
        assert_eq!(v.add_multiple_to_tail(20), 0);
        // GrowVector(20) -> Grow(20): 0 -> 8 -> 16 -> 32
        assert_eq!(v.num_allocated(), 32);
        assert_eq!(v.count(), 20);
        assert!(v.base().iter().all(|&x| x == 0));
    }

    #[test]
    fn add_head_tail_insert_before_after_defaults() {
        let mut v: CUtlVector<i32> = CUtlVector::new(0, 0);
        assert_eq!(v.add_to_tail(), 0);
        assert_eq!(v.add_to_head(), 0);
        assert_eq!(v.base(), &[0, 0][..]);
        v[0] = 1;
        v[1] = 3;
        assert_eq!(v.insert_after(0), 1);
        v[1] = 2;
        assert_eq!(v.base(), &[1, 2, 3][..]);
        assert_eq!(v.insert_before(3), 3); // вставка в конец разрешена
        assert_eq!(v.count(), 4);
    }

    #[test]
    fn insert_with_owned_and_clone_positions() {
        let mut v: CUtlVector<String> = CUtlVector::new(0, 0);
        assert_eq!(v.add_to_tail_with("b".to_string()), 0);
        assert_eq!(v.add_to_head_with("a".to_string()), 0);
        assert_eq!(v.add_to_tail_clone(&"d".to_string()), 2);
        assert_eq!(v.insert_after_with(1, "c".to_string()), 2);
        assert_eq!(v.insert_before_clone(0, &"0".to_string()), 0);
        assert_eq!(
            v.base(),
            &[
                "0".to_string(),
                "a".to_string(),
                "b".to_string(),
                "c".to_string(),
                "d".to_string()
            ][..]
        );
    }

    #[test]
    fn insert_owned_non_clone_type() {
        struct NoClone(i32);
        let mut v: CUtlVector<NoClone> = CUtlVector::new(0, 0);
        v.add_to_tail_with(NoClone(1));
        v.insert_before_with(0, NoClone(0));
        assert_eq!(v.element(0).0, 0);
        assert_eq!(v.element(1).0, 1);
        v.fast_remove(0);
        assert_eq!(v.element(0).0, 1);
    }

    #[test]
    fn add_multiple_head_tail_and_insert_multiple_after() {
        let mut v: CUtlVector<i32> = CUtlVector::new(0, 0);
        v.add_to_tail_with(9);
        assert_eq!(v.add_multiple_to_head(2), 0);
        assert_eq!(v.base(), &[0, 0, 9][..]);
        assert_eq!(v.add_multiple_to_tail(2), 3);
        assert_eq!(v.base(), &[0, 0, 9, 0, 0][..]);
        assert_eq!(v.insert_multiple_after(2, 1), 3);
        assert_eq!(v.count(), 6);
        assert_eq!(v.element(5), &0);
    }

    #[test]
    fn insert_multiple_before_zero_returns_elem_without_check() {
        let mut v: CUtlVector<i32> = CUtlVector::new(0, 0);
        // C: num == 0 -> return elem до Assert.
        assert_eq!(v.insert_multiple_before(999, 0), 999);
        assert_eq!(v.count(), 0);
    }

    #[test]
    fn insert_multiple_with_copy_first_num_only() {
        let mut v: CUtlVector<i32> = CUtlVector::new(0, 0);
        v.add_to_tail_with(0);
        assert_eq!(v.insert_multiple_before_with_copy(0, 2, &[7, 8, 9]), 0);
        assert_eq!(v.base(), &[7, 8, 0][..]);
        let mut w: CUtlVector<i32> = CUtlVector::new(0, 0);
        assert_eq!(w.add_multiple_to_tail_opt(2, Some(&[5, 6, 7])), 0);
        assert_eq!(w.base(), &[5, 6][..]);
        let mut u: CUtlVector<i32> = CUtlVector::new(0, 0);
        assert_eq!(u.add_multiple_to_tail_opt(2, None), 0);
        assert_eq!(u.base(), &[0, 0][..]);
    }

    #[test]
    #[should_panic(expected = "source slice shorter than num")]
    fn insert_multiple_with_copy_short_slice_panics() {
        let mut v: CUtlVector<i32> = CUtlVector::new(0, 0);
        v.insert_multiple_before_with_copy(0, 3, &[1, 2]);
    }

    #[test]
    fn set_count_and_set_size() {
        let mut v: CUtlVector<i32> = CUtlVector::new(0, 0);
        v.add_multiple_to_tail_owned(vec![1, 2, 3]);
        v.set_count(3);
        assert_eq!(v.base(), &[0, 0, 0][..]);
        let alloc_after_3 = v.num_allocated();
        v.set_size(1);
        assert_eq!(v.base(), &[0][..]);
        assert_eq!(v.num_allocated(), alloc_after_3); // память не освобождается
        v.set_size(0);
        assert_eq!(v.count(), 0);
        assert_eq!(v.num_allocated(), alloc_after_3);
    }

    #[test]
    fn copy_array_assign_and_add_vector_to_tail() {
        let mut v: CUtlVector<i32> = CUtlVector::new(0, 0);
        v.add_to_tail_with(99);
        v.copy_array(&[4, 5]);
        assert_eq!(v.base(), &[4, 5][..]);

        let mut src: CUtlVector<i32> = CUtlVector::new(0, 0);
        src.copy_array(&[7, 8, 9]);
        v.assign_from(&src);
        assert_eq!(v.base(), &[7, 8, 9][..]);

        assert_eq!(v.add_vector_to_tail(&src), 3);
        assert_eq!(v.base(), &[7, 8, 9, 7, 8, 9][..]);

        // Самодобавление через временный клон (safe-Rust не даст &s и &mut s
        // одновременно; значения внутри всё равно клонируются заранее).
        let mut s: CUtlVector<i32> = CUtlVector::new(0, 0);
        s.copy_array(&[1, 2]);
        assert_eq!(s.add_vector_to_tail(&s.clone()), 2);
        assert_eq!(s.base(), &[1, 2, 1, 2][..]);
        let snapshot = s.clone();
        s.assign_from(&snapshot);
        assert_eq!(s.base(), &[1, 2, 1, 2][..]);
    }

    #[test]
    fn ensure_capacity_exact_and_ensure_count() {
        let mut v: CUtlVector<i32> = CUtlVector::new(0, 0);
        v.ensure_capacity(100);
        assert_eq!(v.num_allocated(), 100); // ровно, без правил роста
        assert_eq!(v.count(), 0);
        v.ensure_capacity(50); // уже хватает
        assert_eq!(v.num_allocated(), 100);
        v.ensure_count(3);
        assert_eq!(v.base(), &[0, 0, 0][..]);
        v.ensure_count(2); // меньше текущего — ничего
        assert_eq!(v.count(), 3);
    }

    #[test]
    fn find_has_and_invalid() {
        let mut v: CUtlVector<i32> = CUtlVector::new(0, 0);
        v.copy_array(&[10, 20, 20, 30]);
        assert_eq!(v.find(&20), 1); // первое вхождение
        assert_eq!(v.find(&99), CUtlVector::<i32>::invalid_index());
        assert!(v.has_element(&30));
        assert!(!v.has_element(&99));
    }

    #[test]
    fn fast_remove_swaps_last_remove_shifts() {
        let mut v: CUtlVector<i32> = CUtlVector::new(0, 0);
        v.copy_array(&[1, 2, 3, 4]);
        v.fast_remove(0);
        assert_eq!(v.base(), &[4, 2, 3][..]); // последний на месте 0
        v.remove(0);
        assert_eq!(v.base(), &[2, 3][..]); // сдвиг влево, порядок сохранён
        v.fast_remove(1); // последний сам по себе
        assert_eq!(v.base(), &[2][..]);
    }

    #[test]
    fn remove_multiple_and_find_and_remove() {
        let mut v: CUtlVector<i32> = CUtlVector::new(0, 0);
        v.copy_array(&[1, 2, 3, 4, 5]);
        v.remove_multiple(1, 2);
        assert_eq!(v.base(), &[1, 4, 5][..]);
        v.find_and_remove(&4);
        assert_eq!(v.base(), &[1, 5][..]);
        v.find_and_remove(&42); // нет такого — no-op
        assert_eq!(v.base(), &[1, 5][..]);
    }

    #[test]
    fn remove_all_keeps_allocation_purge_frees() {
        let mut v: CUtlVector<i32> = CUtlVector::new(0, 0);
        v.copy_array(&[1, 2, 3]);
        let alloc = v.num_allocated();
        v.remove_all();
        assert_eq!(v.count(), 0);
        assert_eq!(v.num_allocated(), alloc);
        v.add_to_tail_with(7);
        v.purge();
        assert_eq!(v.count(), 0);
        assert_eq!(v.num_allocated(), 0);
        assert!(v.base().is_empty());
        // После purge рост снова с cache-line.
        v.add_to_tail_with(1);
        assert_eq!(v.num_allocated(), 8);
    }

    #[test]
    fn purge_and_delete_elements_box() {
        let mut v: CUtlVector<Box<i32>> = CUtlVector::new(0, 0);
        v.add_to_tail_with(Box::new(1));
        v.add_to_tail_with(Box::new(2));
        assert_eq!(**v.element(1), 2);
        v.purge_and_delete_elements();
        assert_eq!(v.count(), 0);
        assert_eq!(v.num_allocated(), 0);
    }

    #[test]
    fn external_memory_capacity_and_growth_panic() {
        let mut v: CUtlVector<i32> = CUtlVector::with_external_memory(4);
        assert!(v.is_externally_allocated());
        assert_eq!(v.num_allocated(), 4);
        assert_eq!(v.count(), 0);
        for i in 0..4 {
            v.add_to_tail_with(i);
        }
        v.ensure_capacity(4); // хватает — без паники и на внешней памяти
        assert_eq!(v.base(), &[0, 1, 2, 3][..]);
        // Purge внешней памяти аллокацию не трогает.
        v.purge();
        assert_eq!(v.count(), 0);
        assert_eq!(v.num_allocated(), 4);
        assert!(v.is_externally_allocated());
    }

    #[test]
    #[should_panic(expected = "cannot grow externally allocated")]
    fn external_memory_growth_panics() {
        let mut v: CUtlVector<i32> = CUtlVector::with_external_memory(1);
        v.add_to_tail_with(1);
        v.add_to_tail_with(2); // GrowVector -> Grow на внешней памяти
    }

    #[test]
    #[should_panic(expected = "cannot grow externally allocated")]
    fn external_ensure_capacity_beyond_panics() {
        let mut v: CUtlVector<i32> = CUtlVector::with_external_memory(2);
        v.ensure_capacity(3);
    }

    #[test]
    fn set_grow_size_changes_subsequent_growth() {
        let mut v: CUtlVector<i32> = CUtlVector::new(0, 0);
        v.add_to_tail_with(0);
        assert_eq!(v.num_allocated(), 8);
        v.set_grow_size(3);
        assert_eq!(v.grow_size(), 3);
        for _ in 1..8 {
            v.add_to_tail_with(0);
        }
        v.add_to_tail_with(0); // 9-й: 8+3
        assert_eq!(v.num_allocated(), 11);
        v.set_grow_size(0); // обратно к удвоению
        for _ in 9..11 {
            v.add_to_tail_with(0);
        }
        v.add_to_tail_with(0); // 12-й: Grow(1): 11 -> 22
        assert_eq!(v.num_allocated(), 22);
    }

    #[test]
    #[should_panic(expected = "must be >= 0")]
    fn set_grow_size_negative_panics() {
        let mut v: CUtlVector<i32> = CUtlVector::new(0, 0);
        v.set_grow_size(-1);
    }

    #[test]
    fn element_and_index_mutation_and_bounds() {
        let mut v: CUtlVector<i32> = CUtlVector::new(0, 0);
        v.copy_array(&[1, 2, 3]);
        assert_eq!(v.element(2), &3);
        *v.element_mut(0) = 10;
        v[1] = 20;
        assert_eq!(v.base(), &[10, 20, 3][..]);
        assert!(v.is_valid_index(0) && v.is_valid_index(2));
        assert!(!v.is_valid_index(3) && !v.is_valid_index(-1));
        assert_eq!(v.dbg_elements_ptr(), v.base().as_ptr());
    }

    #[test]
    #[should_panic(expected = "index out of range")]
    fn element_out_of_range_panics() {
        let v: CUtlVector<i32> = CUtlVector::new(0, 0);
        let _ = v.element(0);
    }

    #[test]
    #[should_panic(expected = "insert index out of range")]
    fn insert_before_beyond_end_panics() {
        let mut v: CUtlVector<i32> = CUtlVector::new(0, 0);
        v.add_to_tail_with(1);
        v.insert_before_with(5, 2);
    }

    #[test]
    fn clone_is_deep_and_preserves_allocation() {
        let mut v: CUtlVector<i32> = CUtlVector::new(0, 0);
        v.copy_array(&[1, 2, 3]);
        let mut c = v.clone();
        assert_eq!(c.base(), &[1, 2, 3][..]);
        assert_eq!(c.num_allocated(), v.num_allocated());
        c[0] = 99;
        c.add_to_tail_with(4);
        assert_eq!(v.base(), &[1, 2, 3][..]); // оригинал не тронут
        assert_eq!(c.dbg_elements_ptr(), c.base().as_ptr());
    }

    #[test]
    fn remove_all_drops_elements() {
        let counter = Rc::new(Cell::new(0));
        let mut v: CUtlVector<Tracked> = CUtlVector::new(0, 0);
        for _ in 0..3 {
            v.add_to_tail_with(Tracked(counter.clone()));
        }
        v.remove_all();
        assert_eq!(counter.get(), 3); // RemoveAll деструктит каждый элемент
        assert_eq!(v.count(), 0);
    }

    #[test]
    fn remove_multiple_drops_in_reverse() {
        let counter = Rc::new(Cell::new(0));
        let mut v: CUtlVector<Tracked> = CUtlVector::new(0, 0);
        for _ in 0..4 {
            v.add_to_tail_with(Tracked(counter.clone()));
        }
        v.remove_multiple(1, 2);
        assert_eq!(counter.get(), 2);
        v.remove_all();
        assert_eq!(counter.get(), 4);
    }

    #[test]
    fn memory_dedup_standalone_growth_and_purge() {
        let mut m: CUtlMemory<i32> = CUtlMemory::new(0, 0);
        assert_eq!(m.num_allocated(), 0);
        m.grow(1);
        assert_eq!(m.num_allocated(), 8);
        m.ensure_capacity(100);
        assert_eq!(m.num_allocated(), 100);
        assert_eq!(m.count(), 100);
        assert!(m.is_idx_valid(99) && !m.is_idx_valid(100) && !m.is_idx_valid(-1));
        m.purge();
        assert_eq!(m.num_allocated(), 0);

        let mut ext: CUtlMemory<i32> = CUtlMemory::with_external_memory(6);
        assert!(ext.is_externally_allocated());
        assert_eq!(ext.grow_size(), CUtlMemory::<i32>::EXTERNAL_BUFFER_MARKER);
        ext.purge();
        assert_eq!(ext.num_allocated(), 6); // внешняя память purge не трогает
        ext.set_external_buffer_capacity(3);
        assert_eq!(ext.num_allocated(), 3);
    }

    #[test]
    #[should_panic(expected = "num must be > 0")]
    fn memory_grow_zero_panics() {
        let mut m: CUtlMemory<i32> = CUtlMemory::new(0, 0);
        m.grow(0);
    }

    #[test]
    fn string_elements_full_cycle() {
        let mut v: CUtlVector<String> = CUtlVector::new(0, 0);
        v.add_to_tail_clone(&"alpha".to_string());
        v.add_to_tail_clone(&"beta".to_string());
        assert_eq!(v.find(&"beta".to_string()), 1);
        v.find_and_remove(&"alpha".to_string());
        assert_eq!(v.base(), &["beta".to_string()][..]);
    }
}
