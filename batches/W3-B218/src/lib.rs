//! Порт `mainui/miniutl/utlpriorityqueue.h` (`CUtlPriorityQueue`) в Rust.
//!
//! Standalone: package `w3_b218`, edition 2021, ноль зависимостей.
//! Heap-семантика и компаратор перенесены дословно: голова кучи — элемент
//! с наибольшим приоритетом, `LessFunc(a, b)` = «a имеет меньший приоритет,
//! чем b» (`m_LessFunc(m_heap[index], m_heap[child])` в C продвигает
//! больший элемент вверх). `PercolateDown`/`PercolateUp` повторяют C
//! построчно, включая сравнение `m_LessFunc(m_heap[larger], m_heap[child])`
//! со вторым ребёнком и подъём равных элементов в `PercolateUp`
//! (`LessFunc == false` в обе стороны ⇒ swap с родителем).
//!
//! Зависимость `CUtlVector<T>` (`utlvector.h`) — локальный dedup-минимум
//! ниже (только то, что дёргает очередь); полноценный порт вектора —
//! соседний батч.

use std::marker::PhantomData;

// ===========================================================================
// dedup: CUtlVector<T> (utlvector.h) — только используемая очередь часть
// ===========================================================================

/// dedup: минимальный `CUtlVector<T, CUtlMemory<T>>` из `utlvector.h` —
/// лишь методы, нужные `CUtlPriorityQueue`: `Count`, `IsValidIndex`,
/// `InvalidIndex` (= -1), `Element`/`operator[]`, `AddToTail`,
/// `FastRemove`, `RemoveAll`, `Purge`. Внутреннее хранилище — `Vec<T>`:
/// `FastRemove` в C (memcpy последнего на место удалённого + `--m_Size`)
/// совпадает с `Vec::swap_remove` по наблюдаемому порядку.
/// `growSize`/`initSize` из ctor — только резерв ёмкости (`Vec` не умеет
/// шаговый рост как `CUtlMemory`, поэтому `grow_size` лишь подсказка
/// для `reserve` в [`CUtlVector::add_to_tail_owned`]).
#[derive(Debug, Clone)]
pub struct CUtlVector<T> {
    elems: Vec<T>,
    grow_size: i32,
}

impl<T> CUtlVector<T> {
    /// dedup: `CUtlVector(int growSize = 0, int initSize = 0)` —
    /// `m_Size = 0`, `initSize` уходит в аллокацию памяти. Отрицательные
    /// значения в Rust трактуются как 0 (в C — UB/Assert в `CUtlMemory`).
    pub fn new(grow_size: i32, init_size: i32) -> Self {
        let cap = if init_size > 0 { init_size as usize } else { 0 };
        Self {
            elems: Vec::with_capacity(cap),
            grow_size,
        }
    }

    /// dedup: владение внешним буфером — для ctor
    /// `CUtlVector(T* pMemory, int allocationCount, int numElements = 0)`
    /// очередь вызывает его как `m_heap(pMemory, numElements)`, т.е.
    /// аллокация = numElements, а `m_Size = 0`.
    pub fn from_vec(elems: Vec<T>) -> Self {
        Self {
            elems,
            grow_size: 0,
        }
    }

    /// dedup: пустой вектор с аллокацией под `capacity` элементов
    /// (точный equivalent ctor2 C при `m_Size = 0`).
    pub fn with_capacity_only(capacity: i32) -> Self {
        let cap = if capacity > 0 {
            capacity as usize
        } else {
            0
        };
        Self {
            elems: Vec::with_capacity(cap),
            grow_size: 0,
        }
    }

    /// dedup: `static int InvalidIndex()` — `-1`.
    pub const INVALID_INDEX: i32 = -1;

    /// dedup: шаги роста из ctor (`m_Memory` в C).
    pub fn grow_size(&self) -> i32 {
        self.grow_size
    }

    /// dedup: `Count()` — `m_Size` как C-`int`.
    pub fn count(&self) -> i32 {
        self.elems.len() as i32
    }

    /// dedup: `IsEmpty()`.
    pub fn is_empty(&self) -> bool {
        self.elems.is_empty()
    }

    /// dedup: ёмкость аллокации (в C — `m_Memory.NumAllocated()`).
    pub fn capacity(&self) -> usize {
        self.elems.capacity()
    }

    /// dedup: `IsValidIndex(i)` — `(i >= 0) && (i < m_Size)`.
    pub fn is_valid_index(&self, i: i32) -> bool {
        i >= 0 && (i as usize) < self.elems.len()
    }

    /// dedup: `Element(i)` / `operator[](i)`. В C — `DbgAssert` +
    /// разыменование; в Rust — panic.
    pub fn element(&self, i: i32) -> &T {
        assert!(
            self.is_valid_index(i),
            "CUtlVector::Element: IsValidIndex({i}) failed (count={})",
            self.count()
        );
        &self.elems[i as usize]
    }

    /// dedup: `Element(i)` (mutable) / `operator[](i)`.
    pub fn element_mut(&mut self, i: i32) -> &mut T {
        assert!(
            self.is_valid_index(i),
            "CUtlVector::Element: IsValidIndex({i}) failed (count={})",
            self.count()
        );
        &mut self.elems[i as usize]
    }

    /// dedup: `AddToTail(const T& src)` — push копии, возвращает индекс.
    pub fn add_to_tail(&mut self, src: &T) -> i32
    where
        T: Clone,
    {
        self.add_to_tail_owned(src.clone())
    }

    /// dedup: `AddToTail()` (default-конструирование) + присваивание —
    /// в одном push значения; возвращает индекс хвоста.
    pub fn add_to_tail_owned(&mut self, value: T) -> i32 {
        if self.elems.len() == self.elems.capacity() && self.grow_size > 0 {
            self.elems.reserve(self.grow_size as usize);
        }
        self.elems.push(value);
        (self.elems.len() - 1) as i32
    }

    /// dedup: `AddToTail()` с default-элементом (C-вариант без src;
    /// очереди он нужен лишь как пара к присваиванию в `Insert`).
    pub fn add_to_tail_default(&mut self) -> i32
    where
        T: Default,
    {
        self.add_to_tail_owned(T::default())
    }

    /// dedup: `swap` двух элементов по индексам (примитив для `Swap` очереди).
    pub fn swap_elems(&mut self, i: i32, j: i32) {
        assert!(self.is_valid_index(i), "CUtlVector::swap_elems: index {i}");
        assert!(self.is_valid_index(j), "CUtlVector::swap_elems: index {j}");
        self.elems.swap(i as usize, j as usize);
    }

    /// dedup: `FastRemove(elem)` — порядок не сохраняется: последний
    /// элемент memcpy-ится на место `elem`, `m_Size` уменьшается.
    /// В Rust — `Vec::swap_remove` (тот же наблюдаемый порядок).
    pub fn fast_remove(&mut self, elem: i32) {
        assert!(
            self.is_valid_index(elem),
            "CUtlVector::FastRemove: IsValidIndex({elem}) failed"
        );
        self.elems.swap_remove(elem as usize);
    }

    /// dedup: `RemoveAll()` — элементы уничтожаются, память НЕ освобождается.
    pub fn remove_all(&mut self) {
        self.elems.clear();
    }

    /// dedup: `Purge()` — `RemoveAll()` + освобождение памяти.
    pub fn purge(&mut self) {
        self.elems.clear();
        self.elems.shrink_to_fit();
    }

    /// dedup: `EnsureCapacity(int num)` (используется косвенно через ctor).
    pub fn ensure_capacity(&mut self, num: i32) {
        if num > 0 && (num as usize) > self.elems.len() {
            self.elems.reserve(num as usize - self.elems.len());
        }
    }
}

// ===========================================================================
// SetIndexFunc (CDefUtlPriorityQueueSetIndexFunc<T>) и LessFunc
// ===========================================================================

/// Адаптация параметра `SetIndexFunc` шаблона C: статический
/// `SetIndex(T &heapElement, int nNewIndex)`. В C это класс со статическим
/// методом; в Rust — трейт без `self` (вызов `S::set_index(...)`).
/// Индекс пишется в элемент при каждом swap/вставке/удалении, а при
/// удалении элементу ставится [`CUtlVector::INVALID_INDEX`] (`-1`).
pub trait SetIndexFunc<T> {
    fn set_index(element: &mut T, new_index: i32);
}

/// `CDefUtlPriorityQueueSetIndexFunc<T>` из заголовка — пустой `SetIndex`.
#[derive(Debug, Clone, Copy)]
pub struct CDefUtlPriorityQueueSetIndexFunc<T> {
    _marker: PhantomData<fn() -> T>,
}

impl<T> SetIndexFunc<T> for CDefUtlPriorityQueueSetIndexFunc<T> {
    #[inline]
    fn set_index(_element: &mut T, _new_index: i32) {}
}

/// Тип компаратора по умолчанию в C: `bool (*)(T const&, T const&)`.
/// Возвращает true, если первый аргумент имеет МЕНЬШИЙ приоритет,
/// чем второй; такие элементы сортируются к хвосту, голова кучи —
/// элемент с наибольшим приоритетом.
pub type LessFunc<T> = fn(&T, &T) -> bool;

// ===========================================================================
// CUtlPriorityQueue<T, L = LessFunc<T>, S = CDef...<T>>
// ===========================================================================

/// `CUtlPriorityQueue<T, LessFunc_t = bool(*)(T const&, T const&),
/// SetIndexFunc = CDefUtlPriorityQueueSetIndexFunc<T>>`.
///
/// Компаратор хранится как `Option<L>` (`None` ≡ C-ый `LessFunc_t()`,
/// т.е. nullptr): операции, которым компаратор нужен, в этом случае
/// паникуют — в C вызов nullptr был бы UB. `L: FnMut(&T, &T) -> bool`
/// обобщает C `bool(*)(...)`: подходят и fn-указатели, и замыкания
/// (в т.ч. мутабельные).
#[derive(Debug, Clone)]
pub struct CUtlPriorityQueue<
    T,
    L = fn(&T, &T) -> bool,
    S = CDefUtlPriorityQueueSetIndexFunc<T>,
> {
    /// `CUtlVector<T> m_heap` (protected в C; здесь — приватное поле +
    /// [`CUtlPriorityQueue::heap`] / [`CUtlPriorityQueue::heap_mut`]).
    heap: CUtlVector<T>,
    /// `LessFunc_t m_LessFunc`.
    less_func: Option<L>,
    _set_index: PhantomData<fn() -> S>,
}

impl<T, L, S> CUtlPriorityQueue<T, L, S> {
    /// ctor1: `CUtlPriorityQueue(int growSize = 0, int initSize = 0,
    /// LessFunc_t lessfunc = LessFunc_t())`. `grow_size`/`init_size` —
    /// только подсказки ёмкости (см. dedup [`CUtlVector::new`]).
    pub fn new(grow_size: i32, init_size: i32, less_func: L) -> Self {
        Self {
            heap: CUtlVector::new(grow_size, init_size),
            less_func: Some(less_func),
            _set_index: PhantomData,
        }
    }

    /// ctor1 без компаратора (`lessfunc = LessFunc_t()`, nullptr в C):
    /// работать начнёт после [`CUtlPriorityQueue::set_less_func`];
    /// операции с компаратором до этого паникуют (в C — вызов nullptr).
    pub fn new_without_less_func(grow_size: i32, init_size: i32) -> Self {
        Self {
            heap: CUtlVector::new(grow_size, init_size),
            less_func: None,
            _set_index: PhantomData,
        }
    }

    /// ctor2: `CUtlPriorityQueue(T *pMemory, int numElements,
    /// LessFunc_t lessfunc = LessFunc_t())`. Вызов в C
    /// `m_heap(pMemory, numElements)` означает: чужая аллокация на
    /// `numElements` слотов, `m_Size = 0` (см. `utlvector.h:47,239`).
    /// Здесь — пустая куча с ёмкостью `num_elements`.
    pub fn with_preallocated_memory(num_elements: i32, less_func: L) -> Self {
        Self {
            heap: CUtlVector::with_capacity_only(num_elements),
            less_func: Some(less_func),
            _set_index: PhantomData,
        }
    }

    /// Удобный Rust-вариант ctor2: куча владеет готовым `Vec<T>`
    /// как содержимым (длина = `elements.len()`). Отклонение от C:
    /// элементы НЕ heapify-ятся — как и в C ctor2, порядок массива
    /// сохраняется как есть; валидную кучу из верных данных собирайте
    /// через [`CUtlPriorityQueue::insert_owned`].
    pub fn with_memory_contents(elements: Vec<T>, less_func: L) -> Self {
        Self {
            heap: CUtlVector::from_vec(elements),
            less_func: Some(less_func),
            _set_index: PhantomData,
        }
    }

    /// `Count()` — `m_heap.Count()` как C-`int`.
    pub fn count(&self) -> i32 {
        self.heap.count()
    }

    /// Rust-удобство поверх `Count()`: число элементов как `usize`.
    pub fn len(&self) -> usize {
        self.heap.count() as usize
    }

    /// Rust-удобство: `Count() == 0`.
    pub fn is_empty(&self) -> bool {
        self.heap.is_empty()
    }

    /// `IsValidIndex(int index)` — в C объявлен не-const, делегирует
    /// `m_heap.IsValidIndex(index)`; здесь `&self` (эквивалент по смыслу).
    pub fn is_valid_index(&self, index: i32) -> bool {
        self.heap.is_valid_index(index)
    }

    /// `ElementAtHead()` — `m_heap.Element(0)`. На пустой куче в C —
    /// UB после `DbgAssert`; в Rust — panic.
    pub fn element_at_head(&self) -> &T {
        assert!(
            self.is_valid_index(0),
            "CUtlPriorityQueue::ElementAtHead: heap is empty (count=0)"
        );
        self.heap.element(0)
    }

    /// `Element(int index)` — `m_heap.Element(index)` (const).
    pub fn element(&self, index: i32) -> &T {
        self.heap.element(index)
    }

    /// Rust-добавка поверх C (там публичного mutable-доступа нет,
    /// только protected `m_heap`): элемент по индексу для сценария
    /// «изменил приоритет → [`CUtlPriorityQueue::revaluate_element`]».
    pub fn element_mut(&mut self, index: i32) -> &mut T {
        self.heap.element_mut(index)
    }

    /// Доступ к внутренней куче (protected `m_heap` в C).
    pub fn heap(&self) -> &CUtlVector<T> {
        &self.heap
    }

    /// Доступ к внутренней куче (protected `m_heap` в C).
    pub fn heap_mut(&mut self) -> &mut CUtlVector<T> {
        &mut self.heap
    }

    /// `SetLessFunc(LessFunc_t func)` — `m_LessFunc = lessfunc`.
    /// После смены компаратора куча сама НЕ перестраивается (как в C).
    pub fn set_less_func(&mut self, func: L) {
        self.less_func = Some(func);
    }

    /// Текущий компаратор (`None` ≡ C-ый nullptr `LessFunc_t()`).
    pub fn less_func(&self) -> Option<&L> {
        self.less_func.as_ref()
    }

    /// `RemoveAll()` — `m_heap.RemoveAll()`, память не освобождается.
    pub fn remove_all(&mut self) {
        self.heap.remove_all();
    }

    /// `Purge()` — `m_heap.Purge()`, память освобождается.
    pub fn purge(&mut self) {
        self.heap.purge();
    }

    /// stub: `Validate(CValidator&, const char*)` существует в C только
    /// под `#ifdef DBGFLAG_VALIDATE` и требует `CValidator` (dedup вне
    /// этого батча). Здесь — no-op с тем же именем/аргументом-ключом;
    /// валидация кучи НЕ выполняется.
    pub fn validate(&self, _validator_name: &str) {
        // stub (DBGFLAG_VALIDATE): CValidator не портирован.
    }
}

impl<T, L, S> CUtlPriorityQueue<T, L, S>
where
    L: FnMut(&T, &T) -> bool,
    S: SetIndexFunc<T>,
{
    /// Вызов компаратора по двум индексам кучи (аналог прямых
    /// `m_LessFunc(m_heap[a], m_heap[b])` в C). `None`-компаратор —
    /// panic (C вызывал бы nullptr).
    fn less(&mut self, a: i32, b: i32) -> bool {
        let func = self.less_func.as_mut().expect(
            "CUtlPriorityQueue: LessFunc is null (LessFunc_t()); \
             construct with a comparator or call set_less_func() first",
        );
        func(self.heap.element(a), self.heap.element(b))
    }

    /// `Swap(int index1, int index2)` (protected в C): tmp-swap +
    /// `SetIndexFunc::SetIndex` для обоих индексов (в этом порядке).
    fn swap_elements(&mut self, index1: i32, index2: i32) {
        self.heap.swap_elems(index1, index2);
        S::set_index(self.heap.element_mut(index1), index1);
        S::set_index(self.heap.element_mut(index2), index2);
    }

    /// `PercolateDown(int index)` (protected в C) — дословно:
    /// `child = ((index+1)*2)-1`, сначала проверяется левый ребёнок
    /// против текущего, затем правый — против `larger` (не против
    /// `index`), swap с большим ребёнком, пока `larger != index`.
    /// Отрицательный индекс в C — UB; здесь panic-assert.
    fn percolate_down(&mut self, mut index: i32) -> i32 {
        assert!(index >= 0, "CUtlPriorityQueue::PercolateDown: index {index} < 0");
        let count = self.count();
        let half = count / 2;
        let mut larger = index;
        while index < half {
            let mut child = ((index + 1) * 2) - 1;
            if child < count && self.less(index, child) {
                larger = child;
            }
            child += 1;
            if child < count && self.less(larger, child) {
                larger = child;
            }
            if larger == index {
                break;
            }
            self.swap_elements(index, larger);
            index = larger;
        }
        index
    }

    /// `PercolateUp(int index)` (protected в C) — дословно:
    /// `index >= Count()` ⇒ return; пока `index != 0`:
    /// `parent = ((index+1)/2)-1`; `LessFunc(elem, parent)` ⇒ break;
    /// иначе swap с родителем и подъём.
    /// Отрицательный индекс в C — UB; здесь panic-assert.
    fn percolate_up(&mut self, mut index: i32) -> i32 {
        assert!(index >= 0, "CUtlPriorityQueue::PercolateUp: index {index} < 0");
        if index >= self.count() {
            return index;
        }
        while index != 0 {
            let parent = ((index + 1) / 2) - 1;
            if self.less(index, parent) {
                break;
            }
            self.swap_elements(parent, index);
            index = parent;
        }
        index
    }

    fn insert_owned_inner(&mut self, element: T) {
        let index = self.heap.add_to_tail_owned(element);
        S::set_index(self.heap.element_mut(index), index);
        self.percolate_up(index);
    }

    /// `Insert(T const& element)`: `AddToTail` + присваивание +
    /// `SetIndex(index)` + `PercolateUp(index)`. Требует `T: Clone`
    /// (копия в хвост — как присваивание в C).
    pub fn insert(&mut self, element: &T)
    where
        T: Clone,
    {
        self.insert_owned_inner(element.clone());
    }

    /// Rust-вариант `Insert` без клона: значение по владению,
    /// остальное идентично (`AddToTail` + `SetIndex` + `PercolateUp`).
    pub fn insert_owned(&mut self, element: T) {
        self.insert_owned_inner(element);
    }

    /// `RemoveAtHead()` — `SetIndex(heap[0], InvalidIndex)`,
    /// `FastRemove(0)`, если куча непуста `SetIndex(heap[0], 0)`,
    /// затем `PercolateDown(0)`. Пустая куча: в C `Assert` на
    /// `m_heap[0]`/`FastRemove`; здесь panic-assert до любых действий.
    pub fn remove_at_head(&mut self) {
        assert!(
            self.is_valid_index(0),
            "CUtlPriorityQueue::RemoveAtHead: heap is empty (Assert IsValidIndex(0))"
        );
        S::set_index(
            self.heap.element_mut(0),
            CUtlVector::<T>::INVALID_INDEX,
        );
        self.heap.fast_remove(0);
        if self.count() > 0 {
            S::set_index(self.heap.element_mut(0), 0);
        }
        self.percolate_down(0);
    }

    /// `RemoveAt(int index)` — `Assert(IsValidIndex(index))`,
    /// `SetIndex(heap[index], InvalidIndex)`, `FastRemove(index)`,
    /// если `index < Count()` — `SetIndex(heap[index], index)`,
    /// затем `RevaluateElement(index)`.
    pub fn remove_at(&mut self, index: i32) {
        assert!(
            self.is_valid_index(index),
            "CUtlPriorityQueue::RemoveAt: Assert IsValidIndex({index}) failed (count={})",
            self.count()
        );
        S::set_index(
            self.heap.element_mut(index),
            CUtlVector::<T>::INVALID_INDEX,
        );
        self.heap.fast_remove(index);
        if index < self.count() {
            S::set_index(self.heap.element_mut(index), index);
        }
        self.revaluate_element(index);
    }

    /// `RevaluateElement(int index)`: `PercolateDown`, и если индекс
    /// не сдвинулся — `PercolateUp` (элемент мог стать больше родителя).
    /// Индекс за концом кучи (`>= Count()`, напр. после удаления хвоста)
    /// — no-op точно как в C; отрицательный — panic (в C UB).
    pub fn revaluate_element(&mut self, n_starting_index: i32) {
        assert!(
            n_starting_index >= 0,
            "CUtlPriorityQueue::RevaluateElement: index {n_starting_index} < 0"
        );
        let index = self.percolate_down(n_starting_index);
        if index == n_starting_index {
            self.percolate_up(index);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    /// Очередь i32 с max-heap компаратором и дефолтным (no-op) SetIndex.
    fn max_queue() -> CUtlPriorityQueue<i32> {
        CUtlPriorityQueue::new(0, 0, |a: &i32, b: &i32| a < b)
    }

    /// Проверка heap-свойства для i32-кучи: родитель >= каждого ребёнка.
    fn assert_heap_property(q: &CUtlPriorityQueue<i32>) {
        for parent in 0..q.count() {
            for child in [2 * parent + 1, 2 * parent + 2] {
                if q.is_valid_index(child) {
                    assert!(
                        q.element(parent) >= q.element(child),
                        "heap property violated: parent[{parent}]={} < child[{child}]={}",
                        q.element(parent),
                        q.element(child)
                    );
                }
            }
        }
    }

    fn drain<L, S>(q: &mut CUtlPriorityQueue<i32, L, S>) -> Vec<i32>
    where
        L: FnMut(&i32, &i32) -> bool,
        S: SetIndexFunc<i32>,
    {
        let mut out = Vec::new();
        while q.count() > 0 {
            out.push(*q.element_at_head());
            q.remove_at_head();
        }
        out
    }

    #[test]
    fn empty_queue_basics() {
        let q = max_queue();
        assert_eq!(q.count(), 0);
        assert_eq!(q.len(), 0);
        assert!(q.is_empty());
        assert!(!q.is_valid_index(0));
        assert!(!q.is_valid_index(-1));
        assert_eq!(CUtlVector::<i32>::INVALID_INDEX, -1);
        assert!(q.less_func().is_some());
    }

    #[test]
    fn insert_head_is_greatest_and_drain_descending() {
        let mut q = max_queue();
        for v in [3, 1, 4, 1, 5, 9, 2, 6] {
            q.insert_owned(v);
        }
        assert_eq!(q.count(), 8);
        assert_eq!(*q.element_at_head(), 9);
        assert_heap_property(&q);
        assert_eq!(drain(&mut q), vec![9, 6, 5, 4, 3, 2, 1, 1]);
        assert!(q.is_empty());
    }

    #[test]
    fn insert_by_ref_clones_and_source_reusable() {
        let mut q = max_queue();
        let v = 42;
        q.insert(&v);
        q.insert(&v);
        assert_eq!(v, 42);
        assert_eq!(q.count(), 2);
        assert_eq!(*q.element_at_head(), 42);
        assert_eq!(drain(&mut q), vec![42, 42]);
    }

    #[test]
    fn heap_property_after_pseudorandom_ops() {
        let mut q = max_queue();
        let mut state: u32 = 0x1234_5678;
        let mut next = move || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 16) as i32 % 1000
        };
        for _ in 0..200 {
            q.insert_owned(next());
            assert_heap_property(&q);
        }
        for _ in 0..120 {
            q.remove_at_head();
            assert_heap_property(&q);
        }
        assert_eq!(q.count(), 80);
        let out = drain(&mut q);
        assert!(out.windows(2).all(|w| w[0] >= w[1]));
    }

    // --- Элементы с полем индекса и кастомным SetIndexFunc ---

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    struct Elem {
        prio: i32,
        id: i32,
        index: i32,
    }

    struct ElemSetIndex;
    impl SetIndexFunc<Elem> for ElemSetIndex {
        fn set_index(e: &mut Elem, idx: i32) {
            e.index = idx;
        }
    }

    type ElemQueue = CUtlPriorityQueue<Elem, fn(&Elem, &Elem) -> bool, ElemSetIndex>;

    fn less_elem(a: &Elem, b: &Elem) -> bool {
        a.prio < b.prio
    }

    fn elem_queue() -> ElemQueue {
        CUtlPriorityQueue::new(0, 0, less_elem)
    }

    fn assert_index_invariant(q: &ElemQueue) {
        for i in 0..q.count() {
            assert_eq!(q.element(i).index, i, "index field mismatch at {i}");
        }
    }

    fn assert_elem_heap_property(q: &ElemQueue) {
        for parent in 0..q.count() {
            for child in [2 * parent + 1, 2 * parent + 2] {
                if q.is_valid_index(child) {
                    assert!(q.element(parent).prio >= q.element(child).prio);
                }
            }
        }
    }

    #[test]
    fn set_index_invariant_after_inserts_and_remove_at_head() {
        let mut q = elem_queue();
        for (id, prio) in [(0, 5), (1, 1), (2, 9), (3, 3), (4, 7)] {
            q.insert(&Elem {
                prio,
                id,
                index: -99,
            });
            assert_index_invariant(&q);
            assert_elem_heap_property(&q);
        }
        assert_eq!(q.element_at_head().id, 2); // prio 9 — наибольший
        q.remove_at_head();
        assert_index_invariant(&q);
        assert_elem_heap_property(&q);
        assert_eq!(q.element_at_head().prio, 7);
    }

    // SharedElem делит Rc<Cell> индекса с клоном в куче: SetIndex(-1)
    // перед FastRemove наблюдаем на удержанном клоне удалённого.
    #[derive(Debug, Clone)]
    struct SharedElem {
        prio: i32,
        id: i32,
        index: Rc<Cell<i32>>,
    }

    struct SharedSetIndex;
    impl SetIndexFunc<SharedElem> for SharedSetIndex {
        fn set_index(e: &mut SharedElem, idx: i32) {
            e.index.set(idx);
        }
    }

    type SharedQueue =
        CUtlPriorityQueue<SharedElem, fn(&SharedElem, &SharedElem) -> bool, SharedSetIndex>;

    fn less_shared(a: &SharedElem, b: &SharedElem) -> bool {
        a.prio < b.prio
    }

    #[test]
    fn remove_at_rebalances_and_sets_invalid_index() {
        let mut q: SharedQueue = CUtlPriorityQueue::new(0, 0, less_shared);
        let mut originals: Vec<SharedElem> = Vec::new();
        for (id, prio) in [(0, 10), (1, 40), (2, 20), (3, 30), (4, 50)] {
            let e = SharedElem {
                prio,
                id,
                index: Rc::new(Cell::new(-99)),
            };
            q.insert(&e);
            originals.push(e);
        }
        let pos = (0..q.count()).find(|&i| q.element(i).id == 2).unwrap();
        let removed_clone = originals[2].clone();
        q.remove_at(pos);
        assert_eq!(removed_clone.index.get(), -1);
        assert_eq!(q.count(), 4);
        for i in 0..q.count() {
            assert_eq!(q.element(i).index.get(), i);
        }
        for parent in 0..q.count() {
            for child in [2 * parent + 1, 2 * parent + 2] {
                if q.is_valid_index(child) {
                    assert!(q.element(parent).prio >= q.element(child).prio);
                }
            }
        }
        assert_eq!(q.element_at_head().id, 4);
    }

    #[test]
    fn revaluate_element_after_priority_change() {
        let mut q = elem_queue();
        for (id, prio) in [(0, 1), (1, 2), (2, 3), (3, 4)] {
            q.insert(&Elem {
                prio,
                id,
                index: -99,
            });
        }
        // Поднимаем самый слабый элемент наверх через PercolateUp-ветку.
        let pos = (0..q.count()).find(|&i| q.element(i).id == 0).unwrap();
        q.heap_mut().element_mut(pos).prio = 100;
        q.revaluate_element(pos);
        assert_eq!(q.element_at_head().id, 0);
        assert_elem_heap_property(&q);
        assert_index_invariant(&q);

        // Опускаем голову: RevaluateElement(0) уводит её вниз (PercolateDown).
        q.heap_mut().element_mut(0).prio = -100;
        q.revaluate_element(0);
        assert_eq!(q.element_at_head().prio, 4);
        assert_elem_heap_property(&q);
        assert_index_invariant(&q);
    }

    #[test]
    fn ctors_grow_init_and_memory_variants() {
        // grow/init — только ёмкость; отрицательные = 0.
        let q: CUtlPriorityQueue<i32> = CUtlPriorityQueue::new(-3, -1, |a, b| a < b);
        assert_eq!(q.count(), 0);
        assert_eq!(q.heap().capacity(), 0);
        assert_eq!(q.heap().grow_size(), -3);
        let q2: CUtlPriorityQueue<i32> = CUtlPriorityQueue::new(4, 8, |a, b| a < b);
        assert!(q2.heap().capacity() >= 8);

        // ctor2 по C: аллокация numElements, размер 0.
        let q3: CUtlPriorityQueue<i32> =
            CUtlPriorityQueue::with_preallocated_memory(6, |a, b| a < b);
        assert_eq!(q3.count(), 0);
        assert!(q3.heap().capacity() >= 6);

        // Rust-вариант: содержимое как есть, БЕЗ heapify (как ctor2 в C).
        let mut q4: CUtlPriorityQueue<i32> =
            CUtlPriorityQueue::with_memory_contents(vec![1, 2, 3], |a, b| a < b);
        assert_eq!(q4.count(), 3);
        assert_eq!(*q4.element_at_head(), 1);
        q4.insert_owned(4);
        assert_eq!(*q4.element_at_head(), 4);
    }

    #[test]
    fn remove_all_keeps_capacity_purge_frees() {
        let mut q = max_queue();
        for v in 0..32 {
            q.insert_owned(v);
        }
        let cap_before = q.heap().capacity();
        assert!(cap_before >= 32);
        q.remove_all();
        assert_eq!(q.count(), 0);
        assert_eq!(q.heap().capacity(), cap_before);
        for v in 0..32 {
            q.insert_owned(v);
        }
        q.purge();
        assert_eq!(q.count(), 0);
        assert!(q.heap().capacity() < cap_before);
    }

    #[test]
    fn set_less_func_after_ctor_enables_ops() {
        let mut q: CUtlPriorityQueue<i32> = CUtlPriorityQueue::new_without_less_func(0, 0);
        assert!(q.less_func().is_none());
        q.set_less_func(|a: &i32, b: &i32| a < b);
        q.insert_owned(1);
        q.insert_owned(5);
        assert_eq!(*q.element_at_head(), 5);
    }

    #[test]
    fn fnmut_closure_less_func_accepted() {
        // Мутабельный захват компилируется только при FnMut-границе:
        // это и есть проверка, что компаратор не ограничен Fn.
        let mut calls = 0usize;
        let mut q: CUtlPriorityQueue<i32, _, CDefUtlPriorityQueueSetIndexFunc<i32>> =
            CUtlPriorityQueue::new(0, 0, move |a: &i32, b: &i32| {
                calls += 1;
                a < b
            });
        for v in [2, 7, 1] {
            q.insert_owned(v);
        }
        assert_eq!(drain(&mut q), vec![7, 2, 1]);
    }

    #[test]
    fn default_set_index_is_noop_and_queue_usable() {
        let mut q = max_queue();
        q.insert_owned(10);
        q.remove_at_head();
        assert!(q.is_empty());
    }

    #[test]
    #[should_panic(expected = "RemoveAtHead")]
    fn remove_at_head_on_empty_panics() {
        let mut q = max_queue();
        q.remove_at_head();
    }

    #[test]
    #[should_panic(expected = "RemoveAt")]
    fn remove_at_out_of_range_panics() {
        let mut q = max_queue();
        q.insert_owned(1);
        q.remove_at(5);
    }

    #[test]
    #[should_panic(expected = "ElementAtHead")]
    fn element_at_head_on_empty_panics() {
        let q = max_queue();
        let _ = q.element_at_head();
    }

    #[test]
    #[should_panic(expected = "LessFunc")]
    fn insert_without_less_func_panics_when_comparator_needed() {
        let mut q: CUtlPriorityQueue<i32> = CUtlPriorityQueue::new_without_less_func(0, 0);
        q.insert_owned(1); // PercolateUp(0) компаратор не зовёт — как в C
        q.insert_owned(2); // а здесь зовёт: nullptr в C, panic в Rust
    }

    #[test]
    fn validate_stub_is_noop() {
        let mut q = max_queue();
        q.insert_owned(1);
        q.validate("m_heap"); // stub: не паникует, ничего не проверяет
        assert_eq!(q.count(), 1);
    }
}
