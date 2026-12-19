//! Порт (PASS 1) `xash3d/mainui/miniutl/utllinkedlist.h` (806 строк) —
//! `CUtlLinkedList<T, I>` на Rust, крейт `w3_b215`, ноль зависимостей.
//!
//! # Faithful («REAL») семантика C
//!
//! - Индексная арена: слоты `ListElem { element, previous, next }` лежат в
//!   `Vec<ListElem>`; личность узла — его индекс `I`, а не указатель.
//! - Свободные слоты связаны однонаправленным free-list через `next`
//!   (`m_FirstFree`), как в C: `AllocInternal` переиспользует голову
//!   free-list, `Free` вставляет удалённый слот в голову, `RemoveAll`
//!   перестраивает free-list от `0` вверх (стр. 600–629 оригинала).
//! - Сентинел отсоединённого (но живого) узла — `previous == next == elem`,
//!   multilist-узла — `previous == next == InvalidIndex()`; проверки
//!   `IsValidIndex`/`IsInList` повторяют C-формулы дословно (стр. 318–328),
//!   включая квирк multilist-узла (см. `alloc`).
//! - `LinkBefore`/`LinkAfter`/`Unlink`/`LinkToHead`/`LinkToTail` повторяют
//!   C-алгоритм по индексам построчно (стр. 636–764), включая разницу
//!   «LinkBefore анкандит всегда, LinkAfter — только если в списке» и
//!   `++m_ElementCount`/`--m_ElementCount` (здесь — wrapping, чтобы
//!   сохранить C-поведение даже на multilist-квёрках, где счёт может
//!   уйти в -1/вернуться в 0).
//! - `InsertBefore`/`InsertAfter`/`AddToHead`/`AddToTail` в двух C-вариантах
//!   (default-конструирование и copy-construct из `src`); `Find`,
//!   `FindAndRemove`, `RemoveFromHead`/`RemoveFromTail`, `Remove`,
//!   `RemoveAll`, `Purge`, `Swap`, `EnsureCapacity`, `NumAllocated`,
//!   голова/хвост/previous/next и inorder/iterator-хелперы — все как в C.
//!
//! # Безопасность (safe arena)
//!
//! Хранилище — безопасная арена на `Vec`: нет сырых указателей, нет
//! разыменований по индексам от вызывающего. Инвалидные индексы вместо
//! UB в C паникуют (C `Assert`/`DbgAssert` проверяли только в debug).
//! Элемент слота — `Option<T>`: `None` у свободного/ещё не
//! сконструированного слота (C там destructed-объект), доступ к такому
//! слоту через `element` — panic.
//!
//! # Локальный dedup: арена вместо `CUtlMemory<ListElem_t>`
//!
//! Оригинал поверх внутреннего `CUtlMemory<ListElem_t> m_Memory` ходит
//! только в `NumAllocated`/`Grow`/`EnsureCapacity`/`Purge`/`Swap`
//! (`utlmemory.h`/`utlmemory.cpp` — соседний батч, здесь НЕ дублируется
//! целиком). Ниже — локальный минимум-арена `ArenaMemory` (dedup):
//! `Vec<ListElem>` длиной `m_TotalElements` плюс отдельно ведёмый
//! `allocation_count` (= `m_Memory.NumAllocated()`, наблюдаемое значение)
//! и `grow_size`. Формулы роста повторяют
//! `UtlMemory_CalcNewAllocationCount` (`utlmemory.cpp:182–225`):
//! шаговый рост при `growSize > 0`, иначе от cache-line
//! `(31 + sizeof) / sizeof` с удвоением, кап 256 МБ за шаг.
//! `Vec::capacity` — внутренняя деталь и наружу не видна.
//!
//! # Отклонения, вынужденные Rust
//!
//! - `CUtlLinkedList(void* pMemory, int memsize)` с внешним буфером:
//!   сырого буфера в safe-арене нет, поэтому ctor2 превращается в
//!   фикс-ёмкость: `with_external_memory(memsize_bytes)` =
//!   `memsize / ElementSize()` слотов, `with_external_capacity(n)` —
//!   прямо число слотов. Внешняя арена не растёт: попытка аллокации
//!   сверх неё — panic (в C debug-`Assert(0)` + запись за буфер).
//!   `Purge()` на внешней арене, как в C, ёмкость не сбрасывает.
//! - `ElementSize()` — `size_of::<ListElem<T, I>>()` Rust-арены; из-за
//!   `Option<T>` это не байт-в-байт равно C `sizeof(ListElem_t)`.
//! - `PurgeAndDeleteElements()`: C делает `delete Element(i)` (предполагает
//!   `T` = указатель). Здесь элементы списка явно дропаются, затем
//!   `Purge()`; для `T = Box<U>`/`Rc<_>` эффект тот же, для сырого
//!   указателя дроп указателя ничего не удаляет (нужен вызывающему).
//! - `Validate*` существуют в C только под `DBGFLAG_VALIDATE` и требуют
//!   `CValidator` (чужой батч) — здесь no-op стабы с теми же именами.
//! - Перегрузки C по аргументам в Rust нет: default-варианты —
//!   `insert_before(before)` и т.п. (требуют `T: Default`, как C
//!   value-init), copy-варианты — `*_copied(&src)` (требуют `T: Clone`,
//!   как C copy-ctor), плюс Rust-вариант `*_owned(value)` без клона.
//! - `RemoveFromHead()`/`RemoveFromTail()` в C возвращают копию значения
//!   до `Remove`; здесь — тот же `T: Clone`-вариант плюс
//!   `*_owned()` без клона (значение забирается из слота до `Free`).
//! - `operator[]` — трейт `Index`/`IndexMut`; `Element`/`element` живут
//!   параллельно, как в C.
//! - Методы в C-написании (`Head`, `Next`, `AddToTail`, …) сохранены
//!   алиасами рядом с Rust-именами в snake_case.
//! - `m_pElements` (debug-зеркало базы) в Rust не нужен: базы-сырца нет.
//!
//! # Индексный тип `I`
//!
//! `template <class T, class I = int>`, `INVALID_LLIST_IDX = ((I)~0)`:
//! `-1` у знаковых, максимум у беззнаковых. В Rust это трейт
//! [`LinkedListIndex`] (реализован для всех примитивных целых):
//! [`CUtlLinkedList::INVALID_INDEX`] / `invalid_index()` — сентинел,
//! `index_from_usize` — конверсия счётчиков в `I` (panic при переполнении
//! вместо C `Error("CUtlLinkedList overflow!")`, стр. 392–395).

#![allow(non_snake_case, non_camel_case_types, dead_code)]

use core::fmt::Debug;
use core::ops::{Index, IndexMut};

// ===========================================================================
// Индексный тип I (шаблонный параметр, обычно int)
// ===========================================================================

/// `I` в `CUtlLinkedList<T, I>`: целочисленный индекс узла.
/// `INVALID` — C `((I)~0)`: -1 для знаковых, `MAX` для беззнаковых.
pub trait LinkedListIndex: Copy + Eq + Ord + Debug {
    /// `INVALID_LLIST_IDX` для этого `I`.
    const INVALID: Self;

    /// Конверсия внутреннего счётчика (`usize`) в индекс.
    /// Переполнение — panic «CUtlLinkedList overflow!» (C: `Error(...)`).
    fn from_usize(value: usize) -> Self;

    /// Обратно в `usize`; отрицательные (знаковые) индексы — `None`.
    fn to_usize(self) -> Option<usize>;
}

macro_rules! impl_linked_list_index_signed {
    ($($t:ty),* $(,)?) => {
        $(
            impl LinkedListIndex for $t {
                const INVALID: Self = -1;

                fn from_usize(value: usize) -> Self {
                    Self::try_from(value).expect("CUtlLinkedList overflow!")
                }

                fn to_usize(self) -> Option<usize> {
                    if self < 0 {
                        None
                    } else {
                        Some(self as usize)
                    }
                }
            }
        )*
    };
}

macro_rules! impl_linked_list_index_unsigned {
    ($($t:ty),* $(,)?) => {
        $(
            impl LinkedListIndex for $t {
                const INVALID: Self = Self::MAX;

                fn from_usize(value: usize) -> Self {
                    Self::try_from(value).expect("CUtlLinkedList overflow!")
                }

                fn to_usize(self) -> Option<usize> {
                    Some(self as usize)
                }
            }
        )*
    };
}

impl_linked_list_index_signed!(i8, i16, i32, i64, isize);
impl_linked_list_index_unsigned!(u8, u16, u32, u64, usize);

/// `INVALID_LLIST_IDX` для индекса по умолчанию (`I = i32`): `(i32)~0` == -1.
pub const INVALID_LLIST_IDX: i32 = -1;

// ===========================================================================
// ListElem_t (protected в C) и локальная арена вместо CUtlMemory (dedup)
// ===========================================================================

/// `ListElem_t`: элемент арены. В C `T m_Element; I m_Previous; I m_Next;`
/// (стр. 154–163). Здесь `element: Option<T>` — `None` после деструкции
/// (свободный слот) и до конструирования; `previous`/`next` — индексы
/// соседей или сентинелы по C-правилам (см. шапку модуля).
#[derive(Debug)]
pub struct ListElem<T, I> {
    element: Option<T>,
    previous: I,
    next: I,
}

/// dedup: минимум `CUtlMemory<ListElem<T, I>>` (`utlmemory.h/.cpp`),
/// нужный только `CUtlLinkedList`: `NumAllocated`, `Grow`, `EnsureCapacity`,
/// `Purge`, `Swap`. Длина `elems` == `m_TotalElements` списка;
/// `allocation_count` ведётся отдельно и равен C-`m_nAllocationCount`.
/// Полноценный порт `utlmemory` — соседний батч; при интеграции арену
/// заменить настоящим `CUtlMemory`.
#[derive(Debug)]
struct ArenaMemory<T, I> {
    elems: Vec<ListElem<T, I>>,
    allocation_count: usize,
    grow_size: i32,
}

/// dedup: `UtlMemory_CalcNewAllocationCount` (`utlmemory.cpp:182-225`),
/// только ветки `num`/`growSize`, ходящие из linked list (`Grow(1)`).
fn calc_new_allocation_count(
    allocation_count: usize,
    grow_size: i32,
    new_size: usize,
    bytes_item: usize,
) -> usize {
    if grow_size > 0 {
        let g = grow_size as usize;
        // ((1 + ((nNewSize - 1) / nGrowSize)) * nGrowSize)
        (1 + ((new_size - 1) / g)).saturating_mul(g)
    } else if grow_size == 0 {
        let mut count = allocation_count;
        if count == 0 {
            if bytes_item > 0 {
                // хотя бы cache line: (31 + nBytesItem) / nBytesItem
                count = (31 + bytes_item) / bytes_item;
            } else {
                count = 256; // C fallback (для ListElem недостижим: prev/next)
            }
        }
        let max_grow_step = if bytes_item > 0 {
            core::cmp::max(1, 256 * 1024 * 1024 / bytes_item)
        } else {
            1
        };
        while count < new_size {
            count = count.saturating_add(core::cmp::min(count, max_grow_step));
        }
        count
    } else {
        // Внешняя арена: в C Grow() на ней — Assert(0) в debug.
        panic!("CUtlMemory: cannot grow externally allocated memory")
    }
}

impl<T, I: LinkedListIndex> ArenaMemory<T, I> {
    fn is_externally_allocated(&self) -> bool {
        // EXTERNAL_BUFFER_MARKER = -1 (utlmemory.h:96)
        self.grow_size < 0
    }

    fn num_allocated(&self) -> usize {
        self.allocation_count
    }

    /// `CUtlMemoryBase::Grow(num = 1)`: не меньше `allocation_count + num`.
    fn grow(&mut self, num: usize, bytes_item: usize) {
        assert!(num > 0, "CUtlMemory::Grow: num > 0");
        assert!(
            !self.is_externally_allocated(),
            "CUtlMemoryBase::Grow: externally allocated memory cannot grow"
        );
        let requested = self.allocation_count.saturating_add(num);
        self.allocation_count =
            calc_new_allocation_count(self.allocation_count, self.grow_size, requested, bytes_item);
    }

    /// `CUtlMemoryBase::EnsureCapacity(num)`: ровно `num`, если больше.
    fn ensure_capacity(&mut self, num: i32) {
        if num > 0 && (num as usize) > self.allocation_count {
            assert!(
                !self.is_externally_allocated(),
                "CUtlMemoryBase::EnsureCapacity: externally allocated memory cannot grow"
            );
            self.allocation_count = num as usize;
        }
    }

    /// `CUtlMemoryBase::Purge()`: внутренняя арена освобождается и
    /// `m_nAllocationCount = 0`; внешняя — no-op по ёмкости (слоты
    /// списка при этом сбрасывает вызывающий `CUtlLinkedList::Purge`).
    fn purge(&mut self) {
        self.elems.clear();
        if !self.is_externally_allocated() {
            self.allocation_count = 0;
            self.elems.shrink_to_fit();
        }
    }

    /// `CUtlMemoryBase::Swap`.
    fn swap(&mut self, other: &mut Self) {
        core::mem::swap(&mut self.elems, &mut other.elems);
        core::mem::swap(&mut self.allocation_count, &mut other.allocation_count);
        core::mem::swap(&mut self.grow_size, &mut other.grow_size);
    }
}

// ===========================================================================
// CUtlLinkedList<T, I = i32>
// ===========================================================================

/// `CUtlLinkedList<T, I>` (стр. 40–192 оригинала). Поля C:
/// `m_Memory` → `memory` (dedup-арена выше), `m_Head`/`m_Tail`/
/// `m_FirstFree`, `m_ElementCount` (число в списке), `m_TotalElements`
/// (= длина арены, ведём через `memory.elems.len()`), `m_pElements`
/// отброшен (debug-сырца нет). Копирование запрещено, как в C
/// (нет `Clone`/`Copy`; `Swap` — единственный «перенос» между списками).
#[derive(Debug)]
pub struct CUtlLinkedList<T, I = i32>
where
    I: LinkedListIndex,
{
    memory: ArenaMemory<T, I>,
    head: I,
    tail: I,
    first_free: I,
    element_count: usize,
}

impl<T, I: LinkedListIndex> CUtlLinkedList<T, I> {
    /// `INVALID_LLIST_IDX` для этого `I`.
    pub const INVALID_INDEX: I = I::INVALID;

    /// `static I InvalidIndex()`. В Rust — метод экземпляра (C-макросы
    /// `FOR_EACH_LL` зовут его через экземпляр); статически доступен
    /// как [`CUtlLinkedList::INVALID_INDEX`].
    pub fn invalid_index(&self) -> I {
        I::INVALID
    }

    /// `static size_t ElementSize()` — размер слота Rust-арены
    /// (C: `sizeof(ListElem_t)`; расхождение из-за `Option<T>` — см. шапку).
    pub const fn element_size() -> usize {
        core::mem::size_of::<ListElem<T, I>>()
    }

    /// `ElementSize()` в C-написании.
    pub const fn ElementSize() -> usize {
        Self::element_size()
    }

    /// `InvalidIndex()` в C-написании.
    pub fn InvalidIndex(&self) -> I {
        self.invalid_index()
    }

    /// ctor1: `CUtlLinkedList(int growSize = 0, int initSize = 0)` +
    /// `ConstructList()`. В C `growSize < 0` — debug-`Assert`; здесь panic.
    /// `init_size` уходит только в `NumAllocated` (арена растёт по факту).
    pub fn new(grow_size: i32, init_size: i32) -> Self {
        assert!(grow_size >= 0, "CUtlMemory: nGrowSize >= 0 ({grow_size})");
        assert!(init_size >= 0, "CUtlMemory: nInitSize >= 0 ({init_size})");
        Self {
            memory: ArenaMemory {
                elems: Vec::new(),
                allocation_count: init_size as usize,
                grow_size,
            },
            head: I::INVALID,
            tail: I::INVALID,
            first_free: I::INVALID,
            element_count: 0,
        }
    }

    /// ctor2-адаптация: внешняя арена на `capacity` слотов
    /// (`m_nGrowSize = EXTERNAL_BUFFER_MARKER`, `NumAllocated == capacity`).
    /// Буфером не владеет и не растёт (см. шапку). C-ctor берёт
    /// `memsize / sizeof(ListElem_t)` — это `with_external_memory` ниже.
    pub fn with_external_capacity(capacity: usize) -> Self {
        Self {
            memory: ArenaMemory {
                elems: Vec::new(),
                allocation_count: capacity,
                grow_size: -1,
            },
            head: I::INVALID,
            tail: I::INVALID,
            first_free: I::INVALID,
            element_count: 0,
        }
    }

    /// ctor2 как в C: `CUtlLinkedList(void* pMemory, int memsize)` →
    /// ёмкость `memsize / ElementSize()` слотов фикс-арены.
    pub fn with_external_memory(memsize_bytes: usize) -> Self {
        let capacity = memsize_bytes / Self::element_size();
        Self::with_external_capacity(capacity)
    }

    // -- Внутренние доступы (C protected: InternalElement/ResetDbgInfo) ----

    fn slot_index(&self, i: I, ctx: &str) -> usize {
        let idx = i
            .to_usize()
            .unwrap_or_else(|| panic!("CUtlLinkedList::{ctx}: invalid index {i:?}"));
        assert!(
            idx < self.memory.elems.len(),
            "CUtlLinkedList::{ctx}: index {i:?} out of range (total={})",
            self.memory.elems.len()
        );
        idx
    }

    /// C `InternalElement(i)` (protected).
    fn internal_element(&self, i: I) -> &ListElem<T, I> {
        let idx = self.slot_index(i, "InternalElement");
        &self.memory.elems[idx]
    }

    /// C `InternalElement(i)` (protected, mutable).
    fn internal_element_mut(&mut self, i: I) -> &mut ListElem<T, I> {
        let idx = self.slot_index(i, "InternalElement");
        &mut self.memory.elems[idx]
    }

    fn raw_previous(&self, i: I) -> I {
        self.internal_element(i).previous
    }

    fn raw_next(&self, i: I) -> I {
        self.internal_element(i).next
    }

    // -- Элементы -----------------------------------------------------------

    /// `Element(i) const`: в C разыменование сырого слота. Здесь panic,
    /// если слота нет или элемент уже деструктирован (свободный слот).
    pub fn element(&self, i: I) -> &T {
        match self.internal_element(i).element.as_ref() {
            Some(e) => e,
            None => panic!("CUtlLinkedList::Element: index {i:?} has no live element (free slot)"),
        }
    }

    /// `Element(i)` (mutable).
    pub fn element_mut(&mut self, i: I) -> &mut T {
        match self.internal_element_mut(i).element.as_mut() {
            Some(e) => e,
            None => panic!("CUtlLinkedList::Element: index {i:?} has no live element (free slot)"),
        }
    }

    /// `Element(i)` в C-написании.
    pub fn Element(&self, i: I) -> &T {
        self.element(i)
    }

    /// `Element(i)` (mutable) в C-написании.
    pub fn ElementMut(&mut self, i: I) -> &mut T {
        self.element_mut(i)
    }

    /// Rust-обёртка поверх C: `Some`, только если индекс валиден и
    /// элемент жив (C предпочитает разыменование + `IsValidIndex` снаружи).
    pub fn get(&self, i: I) -> Option<&T> {
        if !self.is_valid_index(i) {
            return None;
        }
        self.internal_element(i).element.as_ref()
    }

    /// `get` (mutable).
    pub fn get_mut(&mut self, i: I) -> Option<&mut T> {
        if !self.is_valid_index(i) {
            return None;
        }
        self.internal_element_mut(i).element.as_mut()
    }

    // -- Статистика ----------------------------------------------------------

    /// `Count()` — `m_ElementCount` как C-`int` (wrap при C-квёрках).
    pub fn count(&self) -> i32 {
        self.element_count as i32
    }

    /// `Count()` в C-написании.
    pub fn Count(&self) -> i32 {
        self.count()
    }

    /// `NumAllocated()` — `m_Memory.NumAllocated()` (ёмкость арены).
    pub fn num_allocated(&self) -> i32 {
        self.memory.num_allocated() as i32
    }

    /// `NumAllocated()` в C-написании.
    pub fn NumAllocated(&self) -> i32 {
        self.num_allocated()
    }

    /// `MaxElementIndex()` — `m_TotalElements` (высший домен слотов).
    pub fn max_element_index(&self) -> I {
        I::from_usize(self.memory.elems.len())
    }

    /// `MaxElementIndex()` в C-написании.
    pub fn MaxElementIndex(&self) -> I {
        self.max_element_index()
    }

    /// `m_TotalElements` геттером (protected-поле C; = длина арены).
    pub fn total_elements(&self) -> usize {
        self.memory.elems.len()
    }

    /// `m_FirstFree` геттером (protected-поле C; голова free-list).
    pub fn first_free(&self) -> I {
        self.first_free
    }

    /// `growSize` арены геттером (для ctor2 внешней — -1 маркер).
    pub fn grow_size(&self) -> i32 {
        self.memory.grow_size
    }

    /// Конверсия счётчика в `I` (нужна макросам FOR_EACH_* и тестам).
    pub fn index_from_usize(&self, value: usize) -> I {
        I::from_usize(value)
    }

    /// `IsEmpty()` — `Head() == InvalidIndex()`.
    pub fn is_empty(&self) -> bool {
        self.head == I::INVALID
    }

    /// `IsEmpty()` в C-написании.
    pub fn IsEmpty(&self) -> bool {
        self.is_empty()
    }

    // -- Обход ---------------------------------------------------------------

    /// `Head()`.
    pub fn head(&self) -> I {
        self.head
    }

    /// `Head()` в C-написании.
    pub fn Head(&self) -> I {
        self.head()
    }

    /// `First()` — то же, что `Head()`.
    pub fn first(&self) -> I {
        self.head
    }

    /// `First()` в C-написании.
    pub fn First(&self) -> I {
        self.first()
    }

    /// `Tail()`.
    pub fn tail(&self) -> I {
        self.tail
    }

    /// `Tail()` в C-написании.
    pub fn Tail(&self) -> I {
        self.tail()
    }

    /// `CUtlLinkedListHead()` — страж макросов `FOR_EACH_LL` (стр. 149).
    pub fn cu_tl_linked_list_head(&self) -> I {
        self.head()
    }

    /// `CUtlLinkedListTail()` — страж макросов `FOR_EACH_LL_BACK` (стр. 150).
    pub fn cu_tl_linked_list_tail(&self) -> I {
        self.tail()
    }

    /// `CUtlLinkedListHead()` в C-написании.
    pub fn CUtlLinkedListHead(&self) -> I {
        self.cu_tl_linked_list_head()
    }

    /// `CUtlLinkedListTail()` в C-написании.
    pub fn CUtlLinkedListTail(&self) -> I {
        self.cu_tl_linked_list_tail()
    }

    /// `Previous(i)`: C — `DbgAssert(IsValidIndex(i))` + поле. Здесь panic
    /// на невалидном индексе (безопасная арена).
    pub fn previous(&self, i: I) -> I {
        assert!(
            self.is_valid_index(i),
            "CUtlLinkedList::Previous: invalid index {i:?}"
        );
        self.raw_previous(i)
    }

    /// `Previous(i)` в C-написании.
    pub fn Previous(&self, i: I) -> I {
        self.previous(i)
    }

    /// `Next(i)`: C — `DbgAssertMsg1(IsValidIndex(i), ...)` + поле.
    pub fn next(&self, i: I) -> I {
        assert!(
            self.is_valid_index(i),
            "CUtlLinkedList::Next: invalid index {i:?}"
        );
        self.raw_next(i)
    }

    /// `Next(i)` в C-написании.
    pub fn Next(&self, i: I) -> I {
        self.next(i)
    }

    /// `FirstInorder()` — `First()` (для `FOR_EACH_MAP`).
    pub fn first_inorder(&self) -> I {
        self.first()
    }

    /// `FirstInorder()` в C-написании.
    pub fn FirstInorder(&self) -> I {
        self.first_inorder()
    }

    /// `NextInorder(i)` — `Next(i)`.
    pub fn next_inorder(&self, i: I) -> I {
        self.next(i)
    }

    /// `NextInorder(i)` в C-написании.
    pub fn NextInorder(&self, i: I) -> I {
        self.next_inorder(i)
    }

    /// `IteratorNext(i)` — `Next(i)`.
    pub fn iterator_next(&self, i: I) -> I {
        self.next(i)
    }

    /// `IteratorNext(i)` в C-написании.
    pub fn IteratorNext(&self, i: I) -> I {
        self.iterator_next(i)
    }

    /// `IteratorPrev(i)`: `i == INVALID` → `Tail()`, иначе `Previous(i)`.
    pub fn iterator_prev(&self, i: I) -> I {
        if i == I::INVALID {
            self.tail()
        } else {
            self.previous(i)
        }
    }

    /// `IteratorPrev(i)` в C-написании.
    pub fn IteratorPrev(&self, i: I) -> I {
        self.iterator_prev(i)
    }

    // -- Валидность -----------------------------------------------------------

    /// `IsValidIndex(i)` дословно (стр. 318–322):
    /// `(i < m_TotalElements) && (i >= 0) && ((prev != i) || (next == i))`.
    pub fn is_valid_index(&self, i: I) -> bool {
        let Some(idx) = i.to_usize() else {
            return false;
        };
        if idx >= self.memory.elems.len() {
            return false;
        }
        let e = &self.memory.elems[idx];
        (e.previous != i) || (e.next == i)
    }

    /// `IsValidIndex(i)` в C-написании.
    pub fn IsValidIndex(&self, i: I) -> bool {
        self.is_valid_index(i)
    }

    /// `IsInList(i)` дословно (стр. 325–328): границы + `Previous(i) != i`.
    /// Читает поле сырцом: публичный `previous` на свободном слоте паникует
    /// (debug-assert C), а release-C возвращает `false` — берём release.
    pub fn is_in_list(&self, i: I) -> bool {
        let Some(idx) = i.to_usize() else {
            return false;
        };
        idx < self.memory.elems.len() && self.memory.elems[idx].previous != i
    }

    /// `IsInList(i)` в C-написании.
    pub fn IsInList(&self, i: I) -> bool {
        self.is_in_list(i)
    }

    // -- Ёмкость / очистка -----------------------------------------------------

    /// `EnsureCapacity(num)` → `m_Memory.EnsureCapacity(num)` (ровно num).
    pub fn ensure_capacity(&mut self, num: i32) {
        self.memory.ensure_capacity(num);
    }

    /// `EnsureCapacity(num)` в C-написании.
    pub fn EnsureCapacity(&mut self, num: i32) {
        self.ensure_capacity(num)
    }

    /// `Purge()`: `RemoveAll()` + `m_Memory.Purge()` + сброс free-list
    /// и `m_TotalElements = 0` (в C явно; здесь длину арены чистит purge).
    pub fn purge(&mut self) {
        self.remove_all();
        self.memory.purge();
        self.first_free = I::INVALID;
    }

    /// `Purge()` в C-написании.
    pub fn Purge(&mut self) {
        self.purge()
    }

    /// `PurgeAndDeleteElements()` (стр. 359–369): обход списка с явным
    /// дропом каждого элемента, затем `Purge()`. Отличие от C `delete` —
    /// см. шапку модуля.
    pub fn purge_and_delete_elements(&mut self) {
        let mut i = self.head();
        while i != I::INVALID {
            let next = self.next(i);
            let taken = self.internal_element_mut(i).element.take();
            drop(taken);
            i = next;
        }
        self.purge();
    }

    /// `PurgeAndDeleteElements()` в C-написании.
    pub fn PurgeAndDeleteElements(&mut self) {
        self.purge_and_delete_elements()
    }

    // -- Аллокация слотов (C protected AllocInternal + public Alloc/Free) ----

    /// `AllocInternal(multilist)` (protected, стр. 376–411): берёт слот
    /// из free-list или наращивает арену (`Grow(1)` при
    /// `m_TotalElements == NumAllocated()`); ставит сентинелы:
    /// обычный узел — `prev == next == elem`, multilist — оба `INVALID`.
    /// Элемент здесь ещё не сконструирован (`None`), как и в C.
    fn alloc_internal(&mut self, multilist: bool) -> I {
        let elem: I;
        if self.first_free == I::INVALID {
            if self.memory.elems.len() == self.memory.num_allocated() {
                let bytes_item = Self::element_size();
                self.memory.grow(1, bytes_item);
            }
            elem = I::from_usize(self.memory.elems.len());
            // C: ++m_TotalElements; if (elem == InvalidIndex()) Error(...)
            assert!(
                elem != I::INVALID,
                "CUtlLinkedList::AllocInternal: overflow (elem == InvalidIndex)"
            );
            let sentinel = if multilist { I::INVALID } else { elem };
            self.memory.elems.push(ListElem {
                element: None,
                previous: sentinel,
                next: sentinel,
            });
        } else {
            elem = self.first_free;
            self.first_free = self.raw_next(elem);
            let slot = self.internal_element_mut(elem);
            let sentinel = if multilist { I::INVALID } else { elem };
            slot.previous = sentinel;
            slot.next = sentinel;
        }
        elem
    }

    /// `AllocInternal` в C-написании (protected в C — здесь виден только
    /// внутри крейта; публичный путь — `alloc`/`alloc_owned`).
    fn AllocInternal(&mut self, multilist: bool) -> I {
        self.alloc_internal(multilist)
    }

    /// `Alloc(multilist = false)` + `Construct` (default-элемент).
    /// Квирк C: multilist-узел формально «в списке»
    /// (`IsInList`: `prev == INVALID != elem`), но счётчик не тронут.
    pub fn alloc_owned(&mut self, element: T, multilist: bool) -> I {
        let elem = self.alloc_internal(multilist);
        self.internal_element_mut(elem).element = Some(element);
        elem
    }

    /// `Free(elem)` (стр. 423–432): `Unlink`, деструкция элемента,
    /// слот — в голову free-list.
    pub fn free(&mut self, elem: I) {
        assert!(
            self.is_valid_index(elem),
            "CUtlLinkedList::Free: Assert IsValidIndex({elem:?}) failed"
        );
        self.unlink(elem);
        // Destruct(&internalElem.m_Element)
        let taken = self.internal_element_mut(elem).element.take();
        drop(taken);
        let old_first_free = self.first_free;
        self.internal_element_mut(elem).next = old_first_free;
        self.first_free = elem;
    }

    /// `Free(elem)` в C-написании.
    pub fn Free(&mut self, elem: I) {
        self.free(elem)
    }

    // -- Вставки (alloc + link + construct) ----------------------------------

    /// `InsertBefore(before, value)` ядро всех owned-вариантов:
    /// `AllocInternal` → `LinkBefore` → положить значение (C: после линка).
    fn insert_before_value(&mut self, before: I, value: T) -> I {
        let new_node = self.alloc_internal(false);
        self.link_before(before, new_node);
        self.internal_element_mut(new_node).element = Some(value);
        new_node
    }

    /// `InsertAfter(after, value)` — ядро owned-вариантов.
    fn insert_after_value(&mut self, after: I, value: T) -> I {
        let new_node = self.alloc_internal(false);
        self.link_after(after, new_node);
        self.internal_element_mut(new_node).element = Some(value);
        new_node
    }

    /// `InsertBefore(before, T src)` Rust-вариант по владению
    /// (C-копия — `insert_before_copied`).
    pub fn insert_before_owned(&mut self, before: I, value: T) -> I {
        self.insert_before_value(before, value)
    }

    /// `InsertAfter(after, T src)` Rust-вариант по владению.
    pub fn insert_after_owned(&mut self, after: I, value: T) -> I {
        self.insert_after_value(after, value)
    }

    /// `AddToHead(T src)` по владению = `InsertAfter(InvalidIndex, value)`.
    pub fn add_to_head_owned(&mut self, value: T) -> I {
        self.insert_after_owned(I::INVALID, value)
    }

    /// `AddToTail(T src)` по владению = `InsertBefore(InvalidIndex, value)`.
    pub fn add_to_tail_owned(&mut self, value: T) -> I {
        self.insert_before_owned(I::INVALID, value)
    }

    /// `AddToHead(value)` по владению в C-написании.
    pub fn AddToHeadOwned(&mut self, value: T) -> I {
        self.add_to_head_owned(value)
    }

    /// `AddToTail(value)` по владению в C-написании.
    pub fn AddToTailOwned(&mut self, value: T) -> I {
        self.add_to_tail_owned(value)
    }

    /// `RemoveFromHead()` без клона (Rust-вариант): значение забирается
    /// из слота, затем слот освобождается как в `Free`/`Remove`.
    pub fn remove_from_head_owned(&mut self) -> T {
        let head = self.head();
        assert!(
            self.is_valid_index(head),
            "CUtlLinkedList::RemoveFromHead: empty list (Head is invalid)"
        );
        let value = self
            .internal_element_mut(head)
            .element
            .take()
            .expect("CUtlLinkedList::RemoveFromHead: head element is destructed");
        self.free(head);
        value
    }

    /// `RemoveFromHead()` без клона в C-написании.
    pub fn RemoveFromHeadOwned(&mut self) -> T {
        self.remove_from_head_owned()
    }

    /// `RemoveFromTail()` без клона (Rust-вариант).
    pub fn remove_from_tail_owned(&mut self) -> T {
        let tail = self.tail();
        assert!(
            self.is_valid_index(tail),
            "CUtlLinkedList::RemoveFromTail: empty list (Tail is invalid)"
        );
        let value = self
            .internal_element_mut(tail)
            .element
            .take()
            .expect("CUtlLinkedList::RemoveFromTail: tail element is destructed");
        self.free(tail);
        value
    }

    /// `RemoveFromTail()` без клона в C-написании.
    pub fn RemoveFromTailOwned(&mut self) -> T {
        self.remove_from_tail_owned()
    }

    // -- Удаления ---------------------------------------------------------------

    /// `Remove(elem)` = `Free(elem)`.
    pub fn remove(&mut self, elem: I) {
        self.free(elem)
    }

    /// `Remove(elem)` в C-написании.
    pub fn Remove(&mut self, elem: I) {
        self.remove(elem)
    }

    /// `RemoveAll()` дословно (стр. 600–629): все слоты — в free-list
    /// (цепочка от 0), живые элементы деструктятся, `m_FirstFree = 0`,
    /// голова/хвост — `InvalidIndex`, счётчик 0; ёмкость/`m_TotalElements`
    /// не трогаются.
    pub fn remove_all(&mut self) {
        let total = self.memory.elems.len();
        if total == 0 {
            return;
        }
        let mut prev = I::INVALID;
        for idx in (0..total).rev() {
            let i = I::from_usize(idx);
            if self.is_valid_index(i) {
                let taken = self.internal_element_mut(i).element.take();
                drop(taken);
            }
            self.internal_element_mut(i).next = prev;
            self.internal_element_mut(i).previous = i;
            prev = i;
        }
        self.first_free = I::from_usize(0);
        self.head = I::INVALID;
        self.tail = I::INVALID;
        self.element_count = 0;
    }

    /// `RemoveAll()` в C-написании.
    pub fn RemoveAll(&mut self) {
        self.remove_all()
    }

    // -- Модификация списка (link/unlink) ---------------------------------------

    /// `LinkBefore(before, elem)` дословно (стр. 636–673): анкандит
    /// всегда (внутри `Unlink` — проверка), при `before == INVALID`
    /// новый хвост, иначе — после `before.previous`.
    pub fn link_before(&mut self, before: I, elem: I) {
        assert!(
            self.is_valid_index(elem),
            "CUtlLinkedList::LinkBefore: Assert IsValidIndex(elem={elem:?}) failed"
        );
        self.unlink(elem);

        self.internal_element_mut(elem).next = before;

        if before == I::INVALID {
            let tail = self.tail;
            self.internal_element_mut(elem).previous = tail;
            self.tail = elem;
        } else {
            assert!(
                self.is_in_list(before),
                "CUtlLinkedList::LinkBefore: Assert IsInList(before={before:?}) failed"
            );
            let before_previous = self.internal_element(before).previous;
            self.internal_element_mut(elem).previous = before_previous;
            self.internal_element_mut(before).previous = elem;
        }

        let new_previous = self.internal_element(elem).previous;
        if new_previous == I::INVALID {
            self.head = elem;
        } else {
            self.internal_element_mut(new_previous).next = elem;
        }

        self.element_count = self.element_count.wrapping_add(1);
    }

    /// `LinkBefore(before, elem)` в C-написании.
    pub fn LinkBefore(&mut self, before: I, elem: I) {
        self.link_before(before, elem)
    }

    /// `LinkAfter(after, elem)` дословно (стр. 675–712): анкандит только
    /// если узел в списке; при `after == INVALID` — новый головной.
    pub fn link_after(&mut self, after: I, elem: I) {
        assert!(
            self.is_valid_index(elem),
            "CUtlLinkedList::LinkAfter: Assert IsValidIndex(elem={elem:?}) failed"
        );
        if self.is_in_list(elem) {
            self.unlink(elem);
        }

        self.internal_element_mut(elem).previous = after;
        if after == I::INVALID {
            let head = self.head;
            self.internal_element_mut(elem).next = head;
            self.head = elem;
        } else {
            assert!(
                self.is_in_list(after),
                "CUtlLinkedList::LinkAfter: Assert IsInList(after={after:?}) failed"
            );
            let after_next = self.internal_element(after).next;
            self.internal_element_mut(elem).next = after_next;
            self.internal_element_mut(after).next = elem;
        }

        let new_next = self.internal_element(elem).next;
        if new_next == I::INVALID {
            self.tail = elem;
        } else {
            self.internal_element_mut(new_next).previous = elem;
        }

        self.element_count = self.element_count.wrapping_add(1);
    }

    /// `LinkAfter(after, elem)` в C-написании.
    pub fn LinkAfter(&mut self, after: I, elem: I) {
        self.link_after(after, elem)
    }

    /// `Unlink(elem)` дословно (стр. 714–752): работает, только если
    /// узел в списке; после — `prev == next == elem` (не в списке и не
    /// в free-list), счётчик минус один.
    pub fn unlink(&mut self, elem: I) {
        assert!(
            self.is_valid_index(elem),
            "CUtlLinkedList::Unlink: Assert IsValidIndex(elem={elem:?}) failed"
        );
        if self.is_in_list(elem) {
            let previous = self.internal_element(elem).previous;
            let next = self.internal_element(elem).next;

            if previous != I::INVALID {
                self.internal_element_mut(previous).next = next;
            } else {
                self.head = next;
            }

            if next != I::INVALID {
                self.internal_element_mut(next).previous = previous;
            } else {
                self.tail = previous;
            }

            self.internal_element_mut(elem).previous = elem;
            self.internal_element_mut(elem).next = elem;

            self.element_count = self.element_count.wrapping_sub(1);
        }
    }

    /// `Unlink(elem)` в C-написании.
    pub fn Unlink(&mut self, elem: I) {
        self.unlink(elem)
    }

    /// `LinkToHead(elem)` = `LinkAfter(InvalidIndex, elem)`.
    pub fn link_to_head(&mut self, elem: I) {
        self.link_after(I::INVALID, elem)
    }

    /// `LinkToHead(elem)` в C-написании.
    pub fn LinkToHead(&mut self, elem: I) {
        self.link_to_head(elem)
    }

    /// `LinkToTail(elem)` = `LinkBefore(InvalidIndex, elem)`.
    pub fn link_to_tail(&mut self, elem: I) {
        self.link_before(I::INVALID, elem)
    }

    /// `LinkToTail(elem)` в C-написании.
    pub fn LinkToTail(&mut self, elem: I) {
        self.link_to_tail(elem)
    }

    // -- Swap ---------------------------------------------------------------------

    /// `Swap(list)`: память и все поля меняются местами (стр. 485–497).
    pub fn swap(&mut self, other: &mut Self) {
        self.memory.swap(&mut other.memory);
        core::mem::swap(&mut self.head, &mut other.head);
        core::mem::swap(&mut self.tail, &mut other.tail);
        core::mem::swap(&mut self.first_free, &mut other.first_free);
        core::mem::swap(&mut self.element_count, &mut other.element_count);
    }

    /// `Swap(list)` в C-написании.
    pub fn Swap(&mut self, other: &mut Self) {
        self.swap(other)
    }

    // -- Validate (только DBGFLAG_VALIDATE в C) ----------------------------------

    /// stub: `Validate(CValidator&, const char*)` под `DBGFLAG_VALIDATE`;
    /// `CValidator` — чужой батч, валидация не выполняется.
    pub fn validate(&self, _validator_name: &str) {}

    /// stub: `Validate` в C-написании.
    pub fn Validate(&self, validator_name: &str) {
        self.validate(validator_name)
    }

    /// stub: `ValidateSelfAndElements(CValidator&, const char*)`.
    pub fn validate_self_and_elements(&self, _validator_name: &str) {}

    /// stub: `ValidateSelfAndElements` в C-написании.
    pub fn ValidateSelfAndElements(&self, validator_name: &str) {
        self.validate_self_and_elements(validator_name)
    }
}

impl<T, I: LinkedListIndex> Default for CUtlLinkedList<T, I> {
    /// Ctor по умолчанию: `growSize = 0`, `initSize = 0`.
    fn default() -> Self {
        Self::new(0, 0)
    }
}

impl<T: Default, I: LinkedListIndex> CUtlLinkedList<T, I> {
    /// `Alloc(multilist)` + `Construct(&Element(elem))` (default-значение).
    pub fn alloc(&mut self, multilist: bool) -> I {
        let elem = self.alloc_internal(multilist);
        self.internal_element_mut(elem).element = Some(T::default());
        elem
    }

    /// `Alloc(multilist)` в C-написании.
    pub fn Alloc(&mut self, multilist: bool) -> I {
        self.alloc(multilist)
    }

    /// `InsertBefore(before)` (default-конструирование после линка).
    pub fn insert_before(&mut self, before: I) -> I {
        let new_node = self.alloc_internal(false);
        self.link_before(before, new_node);
        self.internal_element_mut(new_node).element = Some(T::default());
        new_node
    }

    /// `InsertBefore(before)` в C-написании.
    pub fn InsertBefore(&mut self, before: I) -> I {
        self.insert_before(before)
    }

    /// `InsertAfter(after)` (default-конструирование после линка).
    pub fn insert_after(&mut self, after: I) -> I {
        let new_node = self.alloc_internal(false);
        self.link_after(after, new_node);
        self.internal_element_mut(new_node).element = Some(T::default());
        new_node
    }

    /// `InsertAfter(after)` в C-написании.
    pub fn InsertAfter(&mut self, after: I) -> I {
        self.insert_after(after)
    }

    /// `AddToHead()` = `InsertAfter(InvalidIndex)`.
    pub fn add_to_head(&mut self) -> I {
        self.insert_after(I::INVALID)
    }

    /// `AddToHead()` в C-написании.
    pub fn AddToHead(&mut self) -> I {
        self.add_to_head()
    }

    /// `AddToTail()` = `InsertBefore(InvalidIndex)`.
    pub fn add_to_tail(&mut self) -> I {
        self.insert_before(I::INVALID)
    }

    /// `AddToTail()` в C-написании.
    pub fn AddToTail(&mut self) -> I {
        self.add_to_tail()
    }
}

impl<T: Clone, I: LinkedListIndex> CUtlLinkedList<T, I> {
    /// `InsertBefore(before, src)` (copy-construct после линка).
    pub fn insert_before_copied(&mut self, before: I, src: &T) -> I {
        let new_node = self.alloc_internal(false);
        self.link_before(before, new_node);
        self.internal_element_mut(new_node).element = Some(src.clone());
        new_node
    }

    /// `InsertBefore(before, src)` в C-написании.
    pub fn InsertBeforeCopied(&mut self, before: I, src: &T) -> I {
        self.insert_before_copied(before, src)
    }

    /// `InsertAfter(after, src)` (copy-construct после линка).
    pub fn insert_after_copied(&mut self, after: I, src: &T) -> I {
        let new_node = self.alloc_internal(false);
        self.link_after(after, new_node);
        self.internal_element_mut(new_node).element = Some(src.clone());
        new_node
    }

    /// `InsertAfter(after, src)` в C-написании.
    pub fn InsertAfterCopied(&mut self, after: I, src: &T) -> I {
        self.insert_after_copied(after, src)
    }

    /// `AddToHead(src)`.
    pub fn add_to_head_copied(&mut self, src: &T) -> I {
        self.insert_after_copied(I::INVALID, src)
    }

    /// `AddToHead(src)` в C-написании (`AddToHead` без src — default-версия выше).
    pub fn AddToHeadCopied(&mut self, src: &T) -> I {
        self.add_to_head_copied(src)
    }

    /// `AddToTail(src)`.
    pub fn add_to_tail_copied(&mut self, src: &T) -> I {
        self.insert_before_copied(I::INVALID, src)
    }

    /// `AddToTail(src)` в C-написании (`AddToTail` без src — default-версия выше).
    pub fn AddToTailCopied(&mut self, src: &T) -> I {
        self.add_to_tail_copied(src)
    }

    /// `RemoveFromHead()`: C копия значения, затем `Remove(Head())`.
    pub fn remove_from_head(&mut self) -> T {
        let head = self.head();
        assert!(
            self.is_valid_index(head),
            "CUtlLinkedList::RemoveFromHead: empty list (Head is invalid)"
        );
        let value = self.element(head).clone();
        self.remove(head);
        value
    }

    /// `RemoveFromHead()` в C-написании.
    pub fn RemoveFromHead(&mut self) -> T {
        self.remove_from_head()
    }

    /// `RemoveFromTail()`: C копия значения, затем `Remove(Tail())`.
    pub fn remove_from_tail(&mut self) -> T {
        let tail = self.tail();
        assert!(
            self.is_valid_index(tail),
            "CUtlLinkedList::RemoveFromTail: empty list (Tail is invalid)"
        );
        let value = self.element(tail).clone();
        self.remove(tail);
        value
    }

    /// `RemoveFromTail()` в C-написании.
    pub fn RemoveFromTail(&mut self) -> T {
        self.remove_from_tail()
    }
}

impl<T: PartialEq, I: LinkedListIndex> CUtlLinkedList<T, I> {
    /// `Find(src)`: линейный поиск от головы, `InvalidIndex` если нет.
    pub fn find(&self, src: &T) -> I {
        let mut i = self.head();
        while i != I::INVALID {
            if self.element(i) == src {
                return i;
            }
            i = self.next(i);
        }
        I::INVALID
    }

    /// `Find(src)` в C-написании.
    pub fn Find(&self, src: &T) -> I {
        self.find(src)
    }

    /// `FindAndRemove(src)`: нашёл — удалил и `true`, иначе `false`.
    pub fn find_and_remove(&mut self, src: &T) -> bool {
        let i = self.find(src);
        if i == I::INVALID {
            false
        } else {
            self.remove(i);
            true
        }
    }

    /// `FindAndRemove(src)` в C-написании.
    pub fn FindAndRemove(&mut self, src: &T) -> bool {
        self.find_and_remove(src)
    }
}

impl<T, I: LinkedListIndex> Index<I> for CUtlLinkedList<T, I> {
    /// `operator[](i) const` → `Element(i)`.
    type Output = T;

    fn index(&self, i: I) -> &T {
        self.element(i)
    }
}

impl<T, I: LinkedListIndex> IndexMut<I> for CUtlLinkedList<T, I> {
    /// `operator[](i)` → `Element(i)`.
    fn index_mut(&mut self, i: I) -> &mut T {
        self.element_mut(i)
    }
}

impl<T, I: LinkedListIndex> Drop for CUtlLinkedList<T, I> {
    /// `~CUtlLinkedList()` — `RemoveAll()` (стр. 215–219).
    fn drop(&mut self) {
        self.remove_all();
    }
}

// ===========================================================================
// Макросы обхода (стр. 21–31 оригинала)
// ===========================================================================

/// `FOR_EACH_LL(list, i)` — от головы к хвосту через `Next`.
/// Rust-адаптация: тело — блок `{ ... }` третьим аргументом;
/// `continue` внутри тела не пройдёт шаг `next` (в C for-цикл пройдёт) —
/// используйте `break`/флаги либо `FOR_EACH_LL_FAST!`.
#[macro_export]
macro_rules! FOR_EACH_LL {
    ($list:expr, $iter:ident, $body:block) => {{
        let mut $iter = ($list).cu_tl_linked_list_head();
        while $iter != ($list).invalid_index() {
            $body;
            $iter = ($list).next($iter);
        }
    }};
}

/// `FOR_EACH_LL` в snake-написании (тот же проход).
#[macro_export]
macro_rules! for_each_ll {
    ($list:expr, $iter:ident, $body:block) => {
        $crate::FOR_EACH_LL!($list, $iter, $body)
    };
}

/// `FOR_EACH_LL_BACK(list, i)` — от хвоста к голове через `Previous`.
#[macro_export]
macro_rules! FOR_EACH_LL_BACK {
    ($list:expr, $iter:ident, $body:block) => {{
        let mut $iter = ($list).cu_tl_linked_list_tail();
        while $iter != ($list).invalid_index() {
            $body;
            $iter = ($list).previous($iter);
        }
    }};
}

/// `for_each_ll_back` — snake-авариант `FOR_EACH_LL_BACK!`.
#[macro_export]
macro_rules! for_each_ll_back {
    ($list:expr, $iter:ident, $body:block) => {
        $crate::FOR_EACH_LL_BACK!($list, $iter, $body)
    };
}

/// `FOR_EACH_LL_FAST(list, i)` — по всем слотам `0..MaxElementIndex`,
/// пропуская невалидные (`IsValidIndex == false`). Порядок — по
/// индексам арены, а не по ссылкам списка.
#[macro_export]
macro_rules! FOR_EACH_LL_FAST {
    ($list:expr, $iter:ident, $body:block) => {{
        let __total = ($list).total_elements();
        for __idx in 0..__total {
            let $iter = ($list).index_from_usize(__idx);
            if !($list).is_valid_index($iter) {
                continue;
            }
            $body;
        }
    }};
}

/// `for_each_ll_fast` — snake-авариант `FOR_EACH_LL_FAST!`.
#[macro_export]
macro_rules! for_each_ll_fast {
    ($list:expr, $iter:ident, $body:block) => {
        $crate::FOR_EACH_LL_FAST!($list, $iter, $body)
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    type IntList = CUtlLinkedList<i32>;

    fn collect_forward(list: &IntList) -> Vec<i32> {
        let mut out = Vec::new();
        let mut i = list.head();
        while i != IntList::INVALID_INDEX {
            out.push(*list.element(i));
            i = list.next(i);
        }
        out
    }

    fn collect_backward(list: &IntList) -> Vec<i32> {
        let mut out = Vec::new();
        let mut i = list.tail();
        while i != IntList::INVALID_INDEX {
            out.push(*list.element(i));
            i = list.previous(i);
        }
        out
    }

    #[test]
    fn empty_list_basics() {
        let list: IntList = CUtlLinkedList::new(0, 0);
        assert_eq!(IntList::INVALID_INDEX, -1);
        assert_eq!(list.invalid_index(), INVALID_LLIST_IDX);
        assert_eq!(list.head(), -1);
        assert_eq!(list.first(), -1);
        assert_eq!(list.tail(), -1);
        assert_eq!(list.cu_tl_linked_list_head(), -1);
        assert_eq!(list.cu_tl_linked_list_tail(), -1);
        assert!(list.is_empty());
        assert_eq!(list.count(), 0);
        assert_eq!(list.max_element_index(), 0);
        assert_eq!(list.num_allocated(), 0);
        assert_eq!(list.total_elements(), 0);
        assert_eq!(list.first_free(), -1);
        assert!(!list.is_valid_index(0));
        assert!(!list.is_valid_index(-1));
        assert!(!list.is_in_list(0));
        assert_eq!(list.get(0), None);
        // C-написания.
        assert_eq!(list.Count(), 0);
        assert!(list.IsEmpty());
        assert_eq!(list.MaxElementIndex(), 0);
    }

    #[test]
    fn add_to_head_and_tail_default_values() {
        let mut list: IntList = CUtlLinkedList::default();
        let a = list.add_to_tail(); // 0
        let b = list.add_to_tail(); // 1
        let c = list.add_to_head(); // 2, встанет головой
        assert_eq!((a, b, c), (0, 1, 2));
        list[c] = 30;
        list[a] = 10;
        list[b] = 20;
        assert_eq!(collect_forward(&list), vec![30, 10, 20]);
        assert_eq!(collect_backward(&list), vec![20, 10, 30]);
        assert_eq!(list.head(), c);
        assert_eq!(list.tail(), b);
        assert_eq!(list.first(), c);
        assert_eq!(list.count(), 3);
        assert!(!list.is_empty());
        assert_eq!(list.previous(c), -1);
        assert_eq!(list.next(b), -1);
        assert_eq!(list.previous(a), c);
        assert_eq!(list.next(a), b);
        assert!(list.is_in_list(a) && list.is_valid_index(a));
    }

    #[test]
    fn add_copied_and_owned_and_insert_positions() {
        let mut list: CUtlLinkedList<String> = CUtlLinkedList::new(0, 0);
        let src = String::from("mid");
        let mid = list.add_to_tail_copied(&src);
        assert_eq!(src, "mid"); // источник не тронут (копия)
        let head = list.add_to_head_copied(&String::from("head"));
        let tail = list.add_to_tail_owned(String::from("tail"));
        let before_mid = list.insert_before_copied(mid, &String::from("before-mid"));
        let after_mid = list.insert_after_copied(mid, &String::from("after-mid"));
        // before == head и after == tail — как Insert* на краях.
        let new_head = list.insert_before(head); // без src — нужен String: Default есть
        list.element_mut(new_head).clear();
        list.element_mut(new_head).push_str("new-head");
        let new_tail = list.insert_after_owned(tail, String::from("new-tail"));
        let vals: Vec<&str> = {
            let mut v = Vec::new();
            let mut i = list.head();
            while i != CUtlLinkedList::<String>::INVALID_INDEX {
                v.push(list.element(i).as_str());
                i = list.next(i);
            }
            v
        };
        assert_eq!(
            vals,
            vec![
                "new-head",
                "head",
                "before-mid",
                "mid",
                "after-mid",
                "tail",
                "new-tail"
            ]
        );
        assert_eq!(list.count(), 7);
        assert_eq!(list.head(), new_head);
        assert_eq!(list.tail(), new_tail);
        assert_eq!(before_mid, 3);
        assert_eq!(after_mid, 4);
    }

    #[test]
    fn non_clone_element_owned_paths() {
        struct NoClone {
            v: i32,
        }
        let mut list: CUtlLinkedList<NoClone> = CUtlLinkedList::new(0, 0);
        let a = list.add_to_tail_owned(NoClone { v: 1 });
        let b = list.add_to_tail_owned(NoClone { v: 2 });
        list.add_to_head_owned(NoClone { v: 0 });
        assert_eq!(list.element(a).v, 1);
        let removed = list.remove_from_tail_owned();
        assert_eq!(removed.v, 2);
        assert_eq!(list.tail(), a);
        let removed_head = list.remove_from_head_owned();
        assert_eq!(removed_head.v, 0);
        assert_eq!(list.count(), 1);
        let _ = b;
    }

    #[test]
    fn insert_invalid_endpoint_and_invalid_element_panic() {
        let mut list: IntList = CUtlLinkedList::new(0, 0);
        list.add_to_tail_owned(1);
        // before/after не INVALID и не в списке — C Assert IsInList.
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            list.insert_before_owned(999, 2)
        }));
        assert!(r.is_err());
    }

    #[test]
    fn remove_head_tail_middle_and_return_values() {
        let mut list: IntList = CUtlLinkedList::new(0, 0);
        for v in [10, 20, 30, 40] {
            list.add_to_tail_copied(&v);
        }
        // RemoveFromHead/Tail — копия до удаления (C).
        assert_eq!(list.remove_from_head(), 10);
        assert_eq!(list.remove_from_tail(), 40);
        assert_eq!(collect_forward(&list), vec![20, 30]);
        list.remove(list.head());
        assert_eq!(collect_forward(&list), vec![30]);
        assert_eq!(list.count(), 1);
        // Последний узел: голова == хвост == он же.
        let only = list.head();
        assert_eq!(only, list.tail());
        list.remove(only);
        assert!(list.is_empty());
        assert_eq!(list.count(), 0);
        assert_eq!(list.head(), -1);
        assert_eq!(list.tail(), -1);
    }

    #[test]
    fn free_list_reuse_is_lifo_and_stable_indices() {
        let mut list: IntList = CUtlLinkedList::new(0, 0);
        let i0 = list.add_to_tail_owned(0);
        let i1 = list.add_to_tail_owned(1);
        let i2 = list.add_to_tail_owned(2);
        let i3 = list.add_to_tail_owned(3);
        assert_eq!([i0, i1, i2, i3], [0, 1, 2, 3]);
        list.remove(i1);
        list.remove(i3);
        assert_eq!(list.first_free(), i3);
        // Free-list голова — последний освобождённый (3), за ним 1.
        let r1 = list.add_to_tail_owned(30);
        let r2 = list.add_to_tail_owned(10);
        assert_eq!(r1, 3);
        assert_eq!(r2, 1);
        // Индексы стабильны: 0 и 2 прежние, порядок списка — по линкам.
        assert_eq!(collect_forward(&list), vec![0, 2, 30, 10]);
        assert_eq!(list[0], 0);
        assert_eq!(list[2], 2);
        assert_eq!(list.count(), 4);
        assert_eq!(list.max_element_index(), 4);
    }

    #[test]
    fn free_slot_reuse_lifo() {
        // Регрессия центрального PASS 2 (23/1): `free_slot_reuse_lifo`
        // падал с `CUtlLinkedList::Previous: invalid index 1`.
        // По C++ (utllinkedlist.h:299-310, 318-322, 423-432):
        // `Previous`/`Next` ассертят `IsValidIndex` (DbgAssert = assert,
        // miniutl.h:91), а освобождённый слот невалиден
        // (`m_Previous == self`, `m_Next == m_FirstFree`), т.е.
        // `Previous(free)` обязан паниковать — но ни один живой обход
        // (forward/backward) и ни одна вставка после переиспользования
        // слота 1 не должны до него дотягиваться.
        let mut list: IntList = CUtlLinkedList::new(0, 0);
        let i0 = list.add_to_tail_owned(0);
        let i1 = list.add_to_tail_owned(1);
        let i2 = list.add_to_tail_owned(2);
        let i3 = list.add_to_tail_owned(3);
        assert_eq!([i0, i1, i2, i3], [0, 1, 2, 3]);

        list.remove(i1); // слот 1 — в голове free-list
        assert!(!list.is_valid_index(i1));
        // `IsInList` читает `m_Previous` сырцом (release-C, стр. 325-328):
        // свободного слота в списке нет, и это не паника.
        assert!(!list.is_in_list(i1));
        // `Previous(free)` — DbgAssert в C++, здесь panic (как `Next`).
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            list.previous(i1)
        }));
        assert!(r.is_err());
        // Живые обходы слот 1 не трогают.
        assert_eq!(collect_forward(&list), vec![0, 2, 3]);
        assert_eq!(collect_backward(&list), vec![3, 2, 0]);

        list.remove(i3); // free-list: 3 -> 1 (LIFO)
        assert_eq!(list.first_free(), i3);
        let r1 = list.add_to_tail_owned(30);
        let r2 = list.add_to_tail_owned(10); // переиспользован центральный слот 1
        assert_eq!((r1, r2), (i3, i1));
        // Теперь слот 1 жив и в списке: Previous(1) обязан работать.
        assert!(list.is_valid_index(r2) && list.is_in_list(r2));
        assert_eq!(list.previous(r2), r1);
        assert_eq!(list.next(r1), r2);
        assert_eq!(collect_forward(&list), vec![0, 2, 30, 10]);
        assert_eq!(collect_backward(&list), vec![10, 30, 2, 0]);
        assert_eq!(list.count(), 4);
    }

    #[test]
    fn free_reuse_against_model() {
        // Детерминированный oracle: случайные (LCG) add/remove/link-операции
        // сверяются с Vec-моделью после каждого шага, включая forward/backward
        // обходы через Next/Previous по переиспользованным слотам.
        let mut list: IntList = CUtlLinkedList::new(0, 0);
        let mut model: Vec<(i32, i32)> = Vec::new(); // (index, value) в порядке списка
        let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut next_val: i32 = 0;
        for _step in 0..600 {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let op = ((state >> 33) % 10) as usize;
            let pick = ((state >> 20) as usize) as i32;
            match op {
                0 | 1 => {
                    let idx = list.add_to_tail_owned(next_val);
                    model.push((idx, next_val));
                    next_val += 1;
                }
                2 => {
                    let idx = list.add_to_head_owned(next_val);
                    model.insert(0, (idx, next_val));
                    next_val += 1;
                }
                3 | 4 if !model.is_empty() => {
                    let pos = (pick.unsigned_abs() as usize) % model.len();
                    let (idx, _) = model.remove(pos);
                    list.remove(idx);
                    assert!(!list.is_valid_index(idx));
                    assert!(!list.is_in_list(idx));
                }
                5 if !model.is_empty() => {
                    let (_, v) = model.remove(0);
                    assert_eq!(list.remove_from_head_owned(), v);
                }
                6 if !model.is_empty() => {
                    let (_, v) = model.pop().unwrap();
                    assert_eq!(list.remove_from_tail_owned(), v);
                }
                7 if !model.is_empty() => {
                    let pos = (pick.unsigned_abs() as usize) % model.len();
                    let idx = list.insert_before_owned(model[pos].0, next_val);
                    model.insert(pos, (idx, next_val));
                    next_val += 1;
                }
                8 if !model.is_empty() => {
                    let pos = (pick.unsigned_abs() as usize) % model.len();
                    let idx = list.insert_after_owned(model[pos].0, next_val);
                    model.insert(pos + 1, (idx, next_val));
                    next_val += 1;
                }
                9 => {
                    if ((state >> 40) & 1) == 0 {
                        list.remove_all();
                    } else {
                        list.purge();
                        assert_eq!(list.total_elements(), 0);
                    }
                    model.clear();
                }
                _ => {}
            }
            // Сверка после каждого шага.
            let fwd: Vec<i32> = model.iter().map(|&(_, v)| v).collect();
            assert_eq!(collect_forward(&list), fwd);
            let mut bwd = fwd.clone();
            bwd.reverse();
            assert_eq!(collect_backward(&list), bwd);
            assert_eq!(list.count(), model.len() as i32);
            match (model.first(), model.last()) {
                (Some(&(_, _)), _) => {
                    assert_eq!(list.head(), model[0].0);
                    assert_eq!(list.tail(), model[model.len() - 1].0);
                }
                _ => assert!(list.is_empty()),
            }
            for (k, &(idx, _)) in model.iter().enumerate() {
                assert!(list.is_valid_index(idx) && list.is_in_list(idx));
                assert_eq!(list.previous(idx), if k == 0 { -1 } else { model[k - 1].0 });
                assert_eq!(
                    list.next(idx),
                    if k + 1 == model.len() { -1 } else { model[k + 1].0 }
                );
            }
            for slot in 0..list.total_elements() as i32 {
                if !model.iter().any(|&(idx, _)| idx == slot) {
                    assert!(!list.is_valid_index(slot), "free slot {slot} valid");
                    assert!(!list.is_in_list(slot), "free slot {slot} in list");
                }
            }
        }
    }

    #[test]
    fn remove_all_rebuilds_free_list_from_zero() {
        let mut list: IntList = CUtlLinkedList::new(0, 0);
        for v in [5, 6, 7] {
            list.add_to_tail_owned(v);
        }
        let allocated_before = list.num_allocated();
        list.remove_all();
        assert_eq!(list.count(), 0);
        assert!(list.is_empty());
        assert_eq!(list.head(), -1);
        assert_eq!(list.tail(), -1);
        assert_eq!(list.first_free(), 0);
        assert_eq!(list.max_element_index(), 3); // total не сброшен
        assert_eq!(list.num_allocated(), allocated_before); // память не тронута
        for i in 0..3 {
            assert!(!list.is_valid_index(i), "slot {i} must be free");
            assert!(!list.is_in_list(i));
        }
        // RemoveAll-цепочка: 0 -> 1 -> 2.
        assert_eq!(list.add_to_tail_owned(50), 0);
        assert_eq!(list.add_to_tail_owned(51), 1);
        assert_eq!(list.add_to_tail_owned(52), 2);
        assert_eq!(collect_forward(&list), vec![50, 51, 52]);
    }

    #[test]
    fn purge_frees_memory_and_resets_total() {
        let mut list: IntList = CUtlLinkedList::new(4, 0);
        for v in 0..6 {
            list.add_to_tail_owned(v);
        }
        assert!(list.num_allocated() >= 6);
        list.purge();
        assert_eq!(list.num_allocated(), 0);
        assert_eq!(list.max_element_index(), 0);
        assert_eq!(list.count(), 0);
        assert_eq!(list.first_free(), -1);
        // Дальше — свежий рост по growSize=4.
        let i = list.add_to_tail_owned(42);
        assert_eq!(i, 0);
        assert_eq!(list.num_allocated(), 4);
        assert_eq!(list.grow_size(), 4);
    }

    #[test]
    fn ensure_capacity_is_exact_and_does_not_touch_total() {
        let mut list: IntList = CUtlLinkedList::new(0, 0);
        list.ensure_capacity(10);
        assert_eq!(list.num_allocated(), 10);
        assert_eq!(list.max_element_index(), 0);
        assert_eq!(list.count(), 0);
        list.ensure_capacity(3); // не ужимает
        assert_eq!(list.num_allocated(), 10);
        list.ensure_capacity(-5); // как C при num <= count — no-op
        assert_eq!(list.num_allocated(), 10);
        for v in 0..10 {
            list.add_to_tail_owned(v);
        }
        assert_eq!(list.num_allocated(), 10);
        list.add_to_tail_owned(10); // 11-й — Grow(1) от 10, удвоение
        assert_eq!(list.num_allocated(), 20);
    }

    #[test]
    fn grow_size_step_formula() {
        // growSize=4: AllocInternal Grow(1) — ((1+((req-1)/4))*4).
        let mut list: IntList = CUtlLinkedList::new(4, 0);
        list.add_to_tail_owned(1);
        assert_eq!(list.num_allocated(), 4);
        for v in 2..=4 {
            list.add_to_tail_owned(v);
        }
        assert_eq!(list.num_allocated(), 4);
        list.add_to_tail_owned(5);
        assert_eq!(list.num_allocated(), 8);
    }

    #[test]
    fn init_size_only_sets_num_allocated() {
        let list: IntList = CUtlLinkedList::new(0, 7);
        assert_eq!(list.num_allocated(), 7);
        assert_eq!(list.max_element_index(), 0);
        assert_eq!(list.count(), 0);
    }

    #[test]
    fn find_and_find_and_remove() {
        let mut list: IntList = CUtlLinkedList::new(0, 0);
        for v in [3, 1, 4, 1, 5] {
            list.add_to_tail_owned(v);
        }
        assert_eq!(list.find(&4), 2);
        assert_eq!(list.find(&1), 1); // первый подходящий от головы
        assert_eq!(list.find(&99), -1);
        assert!(list.find_and_remove(&4));
        assert_eq!(collect_forward(&list), vec![3, 1, 1, 5]);
        assert!(!list.find_and_remove(&4));
        assert_eq!(list.count(), 4);
        assert!(list.FindAndRemove(&3));
        assert_eq!(list.head(), 1);
    }

    #[test]
    fn alloc_detached_and_link_unlink_manipulation() {
        let mut list: IntList = CUtlLinkedList::new(0, 0);
        let a = list.alloc(false);
        let b = list.alloc(false);
        let c = list.alloc(false);
        // AllocInternal без multilist: prev == next == self — валиден,
        // но не в списке (стр. 403–404); счётчик не тронут.
        for (idx, v) in [(a, 100), (b, 200), (c, 300)] {
            list.element_mut(idx).clone_from(&v);
            // element_mut выше уже положил значение; присваиваем по idx.
            list[idx] = v;
            assert!(list.is_valid_index(idx));
            assert!(!list.is_in_list(idx));
            assert_eq!(list.previous(idx), idx);
            assert_eq!(list.next(idx), idx);
        }
        assert_eq!(list.count(), 0);
        list.link_to_tail(a);
        list.link_to_tail(b);
        list.link_to_head(c);
        assert_eq!(collect_forward(&list), vec![300, 100, 200]);
        assert_eq!(list.count(), 3);

        // Unlink в середину обратно отсоединяет, элемент жив.
        list.unlink(a);
        assert_eq!(collect_forward(&list), vec![300, 200]);
        assert_eq!(list.count(), 2);
        assert!(!list.is_in_list(a));
        assert!(list.is_valid_index(a));
        assert_eq!(list[a], 100);
        assert_eq!(list.previous(a), a);

        // LinkBefore/LinkAfter произвольными узлами.
        let d = list.alloc_owned(400, false);
        assert_eq!(d, 3);
        list.link_after(c, d); // после головы
        assert_eq!(collect_forward(&list), vec![300, 400, 200]);
        let e = list.alloc_owned(250, false);
        list.link_before(b, e); // перед b (хвостом)
        assert_eq!(collect_forward(&list), vec![300, 400, 250, 200]);
        assert_eq!(list.count(), 4);
        // Повторный link того же узла пере ставит его в хвост.
        list.link_to_tail(d);
        assert_eq!(collect_forward(&list), vec![300, 250, 200, 400]);
        assert_eq!(list.count(), 4);
    }

    #[test]
    fn multilist_alloc_sentinels_and_count_quirk() {
        let mut list: IntList = CUtlLinkedList::new(0, 0);
        let m = list.alloc(true);
        list[m] = 7;
        // Multilist: prev == next == INVALID (стр. 405–406).
        assert!(list.is_valid_index(m));
        // Квирк C: IsInList = (prev != i) — INVALID != m, формально true.
        assert!(list.is_in_list(m));
        assert_eq!(list.previous(m), -1);
        assert_eq!(list.next(m), -1);
        assert_eq!(list.count(), 0); // Alloc счётчик не трогает

        // Привязка multilist-узла в (формально) пустой список:
        // Unlink внутри LinkBefore видит prev=INVALID как голову,
        // счётчик: --0 -> -1 (wrap), ++ -> 0. Дословный C-алгоритм.
        list.link_to_tail(m);
        assert_eq!(collect_forward(&list), vec![7]);
        assert_eq!(list.head(), m);
        assert_eq!(list.tail(), m);
        assert_eq!(list.count(), 0);
    }

    #[test]
    fn swap_exchanges_everything() {
        let mut a: IntList = CUtlLinkedList::new(4, 0);
        let mut b: IntList = CUtlLinkedList::new(8, 0);
        a.add_to_tail_owned(1);
        a.add_to_tail_owned(2);
        b.add_to_tail_owned(9);
        a.swap(&mut b);
        assert_eq!(collect_forward(&a), vec![9]);
        assert_eq!(collect_forward(&b), vec![1, 2]);
        assert_eq!(a.count(), 1);
        assert_eq!(b.count(), 2);
        assert_eq!(a.grow_size(), 8); // память тоже поменялась
        assert_eq!(b.grow_size(), 4);
        assert_eq!(a.max_element_index(), 1);
        assert_eq!(b.max_element_index(), 2);
        b.Swap(&mut a);
        assert_eq!(collect_forward(&a), vec![1, 2]);
    }

    #[test]
    fn iterator_helpers() {
        let mut list: IntList = CUtlLinkedList::new(0, 0);
        for v in [10, 20, 30] {
            list.add_to_tail_owned(v);
        }
        assert_eq!(list.first_inorder(), list.head());
        assert_eq!(list.next_inorder(list.head()), 1);
        assert_eq!(list.iterator_next(1), 2);
        assert_eq!(list.iterator_next(2), -1);
        // IteratorPrev(INVALID) — хвост (стр. 134).
        assert_eq!(list.iterator_prev(-1), list.tail());
        assert_eq!(list.iterator_prev(2), 1);
        assert_eq!(list.iterator_prev(list.head()), -1);
        assert_eq!(list.FirstInorder(), list.head());
        assert_eq!(list.IteratorPrev(-1), list.tail());
    }

    #[test]
    fn unsigned_short_index_type() {
        type SmallList = CUtlLinkedList<i32, u16>;
        let mut list: SmallList = CUtlLinkedList::new(0, 0);
        assert_eq!(SmallList::INVALID_INDEX, u16::MAX);
        assert_eq!(list.invalid_index(), 65535);
        let a = list.add_to_tail_owned(10);
        let b = list.add_to_tail_owned(20);
        assert_eq!((a, b), (0, 1));
        assert_eq!(list.head(), 0);
        assert_eq!(list.tail(), 1);
        assert_eq!(list.max_element_index(), 2);
        assert_eq!(list.next(a), 1);
        assert_eq!(list.previous(b), 0);
        list.remove(a);
        let c = list.add_to_tail_owned(30);
        assert_eq!(c, 0); // переиспользован слот 0
        assert_eq!(list.head(), 1);
        assert_eq!(list.next(1), 0);
        assert_eq!(list.count(), 2);
    }

    #[test]
    fn traversal_macros() {
        let mut list: IntList = CUtlLinkedList::new(0, 0);
        for v in [1, 2, 3, 4] {
            list.add_to_tail_owned(v);
        }
        list.remove(1); // дыра в арене: индекс 1 свободен

        let mut fwd = Vec::new();
        crate::FOR_EACH_LL!(list, i, {
            fwd.push(*list.element(i));
        });
        assert_eq!(fwd, vec![1, 3, 4]);

        let mut back = Vec::new();
        crate::for_each_ll_back!(list, i, {
            back.push(*list.element(i));
        });
        assert_eq!(back, vec![4, 3, 1]);

        // FAST — по слотам арены, только валидные, порядок по индексам.
        let mut fast = Vec::new();
        crate::FOR_EACH_LL_FAST!(list, i, {
            fast.push(i);
        });
        assert_eq!(fast, vec![0, 2, 3]);

        let mut fast2 = Vec::new();
        crate::for_each_ll_fast!(list, i, {
            fast2.push(*list.element(i));
        });
        assert_eq!(fast2, vec![1, 3, 4]);
    }

    #[derive(Debug)]
    struct DropCounter {
        value: i32,
        drops: Rc<Cell<usize>>,
    }

    impl Drop for DropCounter {
        fn drop(&mut self) {
            self.drops.set(self.drops.get() + 1);
        }
    }

    fn counter(value: i32, drops: &Rc<Cell<usize>>) -> DropCounter {
        DropCounter {
            value,
            drops: Rc::clone(drops),
        }
    }

    #[test]
    fn element_destructors_run_exactly_once() {
        let drops = Rc::new(Cell::new(0usize));
        {
            let mut list: CUtlLinkedList<DropCounter> = CUtlLinkedList::new(0, 0);
            let a = list.add_to_tail_owned(counter(1, &drops));
            list.add_to_tail_owned(counter(2, &drops));
            let _c = list.add_to_tail_owned(counter(3, &drops));
            list.remove(a);
            assert_eq!(drops.get(), 1);
            list.remove_all();
            assert_eq!(drops.get(), 3); // a уже мёртв — без дубля
                                        // Слоты переиспользуются, элементы — новые.
            let reused = list.add_to_tail_owned(counter(4, &drops));
            assert_eq!(reused, 0);
            assert_eq!(list.element(reused).value, 4);
        }
        // Drop списка — RemoveAll: живой элемент (4) дропнут один раз.
        assert_eq!(drops.get(), 4);
    }

    #[test]
    fn purge_and_delete_elements_drops_listed_then_rest() {
        let drops = Rc::new(Cell::new(0usize));
        let mut list: CUtlLinkedList<DropCounter> = CUtlLinkedList::new(0, 0);
        list.add_to_tail_owned(counter(1, &drops));
        list.add_to_tail_owned(counter(2, &drops));
        // Отсоединённый живой узел: в C-цикле не удаляется (не в списке),
        // но Purge -> RemoveAll его деструктит.
        let _detached = list.alloc_owned(counter(3, &drops), false);
        list.purge_and_delete_elements();
        assert_eq!(drops.get(), 3);
        assert_eq!(list.count(), 0);
        assert_eq!(list.num_allocated(), 0);
        assert_eq!(list.max_element_index(), 0);
    }

    #[test]
    fn drop_of_list_remove_all_remaining() {
        let drops = Rc::new(Cell::new(0usize));
        {
            let mut list: CUtlLinkedList<DropCounter> = CUtlLinkedList::new(0, 0);
            list.add_to_tail_owned(counter(1, &drops));
            list.add_to_tail_owned(counter(2, &drops));
            assert_eq!(drops.get(), 0);
        } // ~CUtlLinkedList -> RemoveAll
        assert_eq!(drops.get(), 2);
    }

    #[test]
    fn remove_from_head_owned_moves_out_without_clone() {
        let mut list: IntList = CUtlLinkedList::new(0, 0);
        list.add_to_tail_owned(11);
        list.add_to_tail_owned(22);
        assert_eq!(list.remove_from_head_owned(), 11);
        assert_eq!(list.remove_from_tail_owned(), 22);
        assert!(list.is_empty());
    }

    #[test]
    fn external_capacity_arena_fixed_and_purge_keeps_capacity() {
        let mut list: IntList = CUtlLinkedList::with_external_capacity(2);
        assert_eq!(list.num_allocated(), 2);
        assert_eq!(list.grow_size(), -1);
        list.add_to_tail_owned(1);
        list.add_to_tail_owned(2);
        assert_eq!(collect_forward(&list), vec![1, 2]);
        list.purge();
        // C: CUtlMemoryBase::Purge на внешней памяти — no-op по ёмкости,
        // но m_TotalElements списка сброшен.
        assert_eq!(list.num_allocated(), 2);
        assert_eq!(list.max_element_index(), 0);
        assert_eq!(list.add_to_tail_owned(3), 0);
        assert_eq!(list.add_to_tail_owned(4), 1);
    }

    #[test]
    #[should_panic(expected = "externally allocated")]
    fn external_capacity_overflow_panics() {
        let mut list: IntList = CUtlLinkedList::with_external_capacity(2);
        list.add_to_tail_owned(1);
        list.add_to_tail_owned(2);
        list.add_to_tail_owned(3);
    }

    #[test]
    fn external_memory_bytes_ctor2() {
        let bytes = IntList::element_size() * 3;
        let mut list: IntList = CUtlLinkedList::with_external_memory(bytes);
        assert_eq!(list.num_allocated(), 3);
        assert_eq!(IntList::ElementSize(), IntList::element_size());
        assert!(IntList::element_size() > 0);
        list.add_to_tail_owned(1);
        list.add_to_tail_owned(2);
        list.add_to_tail_owned(3);
        assert_eq!(list.count(), 3);
    }

    #[test]
    #[should_panic(expected = "Element")]
    fn element_on_free_slot_panics() {
        let mut list: IntList = CUtlLinkedList::new(0, 0);
        let i = list.add_to_tail_owned(1);
        list.remove(i);
        let _ = list.element(i);
    }

    #[test]
    #[should_panic(expected = "Previous")]
    fn previous_on_free_slot_panics() {
        // C++: Previous — DbgAssert(IsValidIndex(i)) (utllinkedlist.h:301);
        // освобождённый слот невалиден, симметрично next_on_free_slot_panics.
        let mut list: IntList = CUtlLinkedList::new(0, 0);
        let i = list.add_to_tail_owned(1);
        list.remove(i);
        let _ = list.previous(i);
    }

    #[test]
    #[should_panic(expected = "Next")]
    fn next_on_free_slot_panics() {
        let mut list: IntList = CUtlLinkedList::new(0, 0);
        let i = list.add_to_tail_owned(1);
        list.remove(i);
        let _ = list.next(i);
    }

    #[test]
    #[should_panic(expected = "RemoveFromHead")]
    fn remove_from_head_on_empty_panics() {
        let mut list: IntList = CUtlLinkedList::new(0, 0);
        let _ = list.remove_from_head();
    }

    #[test]
    #[should_panic(expected = "nGrowSize")]
    fn negative_grow_size_panics() {
        let _list: IntList = CUtlLinkedList::new(-1, 0);
    }

    #[test]
    #[should_panic(expected = "nInitSize")]
    fn negative_init_size_panics() {
        let _list: IntList = CUtlLinkedList::new(0, -1);
    }

    #[test]
    fn index_operator_and_get() {
        let mut list: IntList = CUtlLinkedList::new(0, 0);
        let a = list.add_to_tail_owned(42);
        assert_eq!(list[a], 42);
        list[a] += 8;
        assert_eq!(list.element(a), &50);
        assert_eq!(list.get(a), Some(&50));
        assert_eq!(list.get(999), None);
        assert_eq!(list.get(-1), None);
        *list.get_mut(a).unwrap() = 51;
        assert_eq!(list[a], 51);
        assert!(list.get_mut(999).is_none());
    }

    #[test]
    fn c_named_aliases_smoke() {
        let mut list: IntList = CUtlLinkedList::new(0, 0);
        let a = list.AddToTail();
        list.ElementMut(a).clone_from(&5);
        let b = list.AddToHeadCopied(&6);
        assert_eq!(list.Head(), b);
        assert_eq!(list.Tail(), a);
        assert_eq!(list.Next(b), a);
        assert_eq!(list.Previous(a), b);
        assert_eq!(list.Find(&5), a);
        assert_eq!(list.RemoveFromHead(), 6);
        assert_eq!(list.Count(), 1);
        list.LinkToTail(a);
        list.Unlink(a);
        assert_eq!(list.Count(), 0);
        list.LinkToHead(a);
        assert_eq!(list.Count(), 1);
        list.Free(a);
        assert!(list.IsEmpty());
        list.EnsureCapacity(4);
        assert_eq!(list.NumAllocated(), 4);
        list.validate("m_Memory");
        list.ValidateSelfAndElements("stack");
    }

    #[test]
    fn get_on_detached_alloc() {
        let mut list: IntList = CUtlLinkedList::new(0, 0);
        let idx = list.alloc(false);
        // Alloc сконструировал default 0 — слот валиден вне списка.
        assert_eq!(list.get(idx), Some(&0));
        list.element_mut(idx).clone_from(&9);
        assert_eq!(list[idx], 9);
    }
}
