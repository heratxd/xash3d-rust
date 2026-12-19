//! Порт `mainui/miniutl/utlmap.h` (`CUtlMap`) в Rust.
//!
//! Standalone: package `w3_b216`, edition 2021, ноль зависимостей.
//!
//! В C++ `CUtlMap<K,T,I,L>` — тонкая обёртка над `CUtlRBTree<Node_t,I,CKeyLess>`
//! (Node_t = {key, elem}). Здесь дерево заменено отсортированным массивом
//! (binary-search semantics as C, см. задание):
//! - `slots: Vec<Option<Node_t>>` — хранилище по стабильным индексам слота,
//!   как аллокатор `CUtlRBTree`/`CUtlMemory`: удаление оставляет дырку,
//!   следующий `Insert` переиспользует слот из free-list (LIFO, как
//!   `m_FirstFree`); `MaxElement()` = всего слотов включая дырки;
//! - `sorted: Vec<i32>` — id слотов в inorder-порядке по less-функции;
//!   все поиски (`Find`, `Insert`, ...) идут бинарным поиском по этому
//!   массиву ровно с той же логикой, что в `CUtlRBTree::FindInsertionPosition`
//!   / `Find` / `FindFirst` / `FindClosest` (эквивалентность ключей =
//!   `!less(a,b) && !less(b,a)`).
//!
//! Отклонения от RBTree-формы (задокументированы, порядок/поиск совпадают):
//! - `GetRoot()` — средний элемент сортированного массива (корень
//!   сбалансированного представления), а не конкретный RB-узел;
//! - `Find()` при дубликатах возвращает первый inorder (в C — «высший в
//!   дереве, без гарантий порядка»); для первого есть отдельный `FindFirst`;
//! - `Validate(validator, name)` под `DBGFLAG_VALIDATE` не портирован
//!   (нет `CValidator`); его проверку инварианта несёт [`CUtlMap::is_valid`].
//! - вставка/удаление — O(n) сдвиг массива (поиск — O(log n)).

use std::cmp::Ordering;
use std::marker::PhantomData;
use std::ops::{BitOr, Index, IndexMut};

// --- dedup: типы-зависимости из `utlrbtree.h` (локально, в этот крейт) ---

/// dedup: `INVALID_RBTREE_IDX ((I)~0)` из `utlrbtree.h` при `I = int`.
pub const INVALID_RBTREE_IDX: i32 = -1;

/// dedup: `enum CompareOperands_t` из `utlrbtree.h` (для `FindClosest`) —
/// битовые флаги, как в C; комбинаторы `k_EGreaterThanOrEqualTo` и т.д.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(non_camel_case_types)] // имя как в C++ (`CompareOperands_t`)
pub struct CompareOperands_t(pub u32);

impl CompareOperands_t {
    /// `k_EEqual = 0x1`.
    pub const K_EQUAL: Self = Self(0x1);
    /// `k_EGreaterThan = 0x2`.
    pub const K_GREATER_THAN: Self = Self(0x2);
    /// `k_ELessThan = 0x4`.
    pub const K_LESS_THAN: Self = Self(0x4);
    /// `k_EGreaterThanOrEqualTo = k_EGreaterThan | k_EEqual`.
    pub const K_GREATER_THAN_OR_EQUAL_TO: Self = Self(0x2 | 0x1);
    /// `k_ELessThanOrEqualTo = k_ELessThan | k_EEqual`.
    pub const K_LESS_THAN_OR_EQUAL_TO: Self = Self(0x4 | 0x1);

    /// Все биты `other` выставлены в `self` (для одиночных флагов — проверка флага).
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }
    /// Включено ли точное совпадение (`k_EEqual`).
    pub const fn has_equal(self) -> bool {
        self.contains(Self::K_EQUAL)
    }
    /// Включён ли поиск строго большего (`k_EGreaterThan`).
    pub const fn has_greater(self) -> bool {
        self.contains(Self::K_GREATER_THAN)
    }
    /// Включён ли поиск строго меньшего (`k_ELessThan`).
    pub const fn has_less(self) -> bool {
        self.contains(Self::K_LESS_THAN)
    }
}

impl BitOr for CompareOperands_t {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

/// dedup: `CDefLess<T>` из `utlrbtree.h` — functor `lhs < rhs`.
/// В Rust `Fn` для своих типов на stable не реализуется, поэтому/
/// `CUtlOrderedMap` ниже использует [`def_less`] (fn-указатель);
/// `CDefLess` сохранён как dedup-тип с тем же смыслом (`less` = `operator()`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CDefLess<K>(PhantomData<K>);

impl<K> CDefLess<K> {
    pub fn new() -> Self {
        Self(PhantomData)
    }
    /// `operator()(lhs, rhs)`: `lhs < rhs`.
    pub fn less(&self, lhs: &K, rhs: &K) -> bool
    where
        K: PartialOrd,
    {
        lhs < rhs
    }
    /// `operator!()`: в C всегда `false` (функция задана).
    pub fn is_null(&self) -> bool {
        false
    }
}

impl<K> Default for CDefLess<K> {
    fn default() -> Self {
        Self::new()
    }
}

/// dedup: `CDefOps<T>::LessFunc` из `utlrbtree.h` — свободная форма
/// дефолтной less-функции (`lhs < rhs`), она же роль `CDefLess` как `L`.
pub fn def_less<K: PartialOrd>(lhs: &K, rhs: &K) -> bool {
    lhs < rhs
}

// --- Порт utlmap.h ---

/// `CUtlMap::Node_t` — пара ключ/элемент (`{ KeyType_t key; ElemType_t elem; }`).
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(non_camel_case_types)] // имя как в C++ (`Node_t`)
pub struct Node_t<K, T> {
    pub key: K,
    pub elem: T,
}

/// dedup: `CUtlRBTree::ProxyTypeIterateUnordered` — прокси «неупорядоченной»
/// итерации по слотам хранилища (в C — reinterpret_cast дерева): `Element(i)`
/// по id слота и `IteratorNext(i)` — следующий валидный слот по возрастанию id.
#[derive(Debug, Clone, Copy)]
pub struct ProxyTypeIterateUnordered<'a, K, T, L> {
    map: &'a CUtlMap<K, T, L>,
}

impl<'a, K, T, L> ProxyTypeIterateUnordered<'a, K, T, L> {
    /// `Element(i)` дерева (здесь — весь [`Node_t`] по id слота).
    pub fn element(&self, i: i32) -> &'a Node_t<K, T> {
        self.map.node(i)
    }
    /// `IteratorNext(i)`: первый валидный слот с id > i, иначе
    /// [`INVALID_RBTREE_IDX`]; `IteratorNext(INVALID)` — первый валидный слот.
    pub fn iterator_next(&self, i: i32) -> i32 {
        let mut j = i.saturating_add(1);
        while j < self.map.max_element() {
            if self.map.is_valid_index(j) {
                return j;
            }
            j += 1;
        }
        INVALID_RBTREE_IDX
    }
}

/// Мутабельная версия [`ProxyTypeIterateUnordered`]: `Element(i)` дерева
/// возвращает `T &` (здесь — `&mut Node_t` по id слота).
#[derive(Debug)]
pub struct ProxyTypeIterateUnorderedMut<'a, K, T, L> {
    map: &'a mut CUtlMap<K, T, L>,
}

impl<'a, K, T, L> ProxyTypeIterateUnorderedMut<'a, K, T, L> {
    /// `Element(i)` мутабельно. Возвращаемая ссылка живёт пока жив прокси:
    /// выдача через `&mut self` + ребилд лайфтайма от исходного `&'a mut` —
    /// стандартный приём для прокси-итераторов.
    pub fn element_mut(&mut self, i: i32) -> &mut Node_t<K, T>
    where
        K: 'a,
        T: 'a,
        L: 'a,
    {
        let map: &mut CUtlMap<K, T, L> = self.map;
        map.node_mut(i)
    }

    /// `Element(i)` (не мутабельная версия через тот же прокси).
    pub fn element(&self, i: i32) -> &Node_t<K, T> {
        self.map.node(i)
    }

    /// `IteratorNext(i)`: первый валидный слот с id > i.
    pub fn iterator_next(&self, i: i32) -> i32 {
        let mut j = i.saturating_add(1);
        while j < self.map.max_element() {
            if self.map.is_valid_index(j) {
                return j;
            }
            j += 1;
        }
        INVALID_RBTREE_IDX
    }
}

/// Итератор FOR_EACH_MAP: id слотов в inorder-порядке.
#[derive(Debug, Clone)]
pub struct MapInorderIter<'a, K, T, L> {
    map: &'a CUtlMap<K, T, L>,
    pos: usize,
}

impl<'a, K, T, L> Iterator for MapInorderIter<'a, K, T, L> {
    type Item = i32;
    fn next(&mut self) -> Option<i32> {
        let id = *self.map.sorted.get(self.pos)?;
        self.pos += 1;
        Some(id)
    }
}

/// Итератор inorder-записей: `(id слота, &key, &elem)`.
#[derive(Debug, Clone)]
pub struct MapInorderItems<'a, K, T, L> {
    map: &'a CUtlMap<K, T, L>,
    pos: usize,
}

impl<'a, K, T, L> Iterator for MapInorderItems<'a, K, T, L> {
    type Item = (i32, &'a K, &'a T);
    fn next(&mut self) -> Option<(i32, &'a K, &'a T)> {
        let id = *self.map.sorted.get(self.pos)?;
        self.pos += 1;
        let node = self.map.node(id);
        Some((id, &node.key, &node.elem))
    }
}

/// Итератор FOR_EACH_MAP_FAST: id валидных слотов по возрастанию (порядок не задан).
#[derive(Debug, Clone)]
pub struct MapFastIter<'a, K, T, L> {
    map: &'a CUtlMap<K, T, L>,
    next_slot: usize,
}

impl<'a, K, T, L> Iterator for MapFastIter<'a, K, T, L> {
    type Item = i32;
    fn next(&mut self) -> Option<i32> {
        while self.next_slot < self.map.slots.len() {
            let id = self.next_slot as i32;
            self.next_slot += 1;
            if self.map.is_valid_index(id) {
                return Some(id);
            }
        }
        None
    }
}

/// Итератор FOR_EACH_MAP_BACK: id слотов в обратном inorder-порядке.
#[derive(Debug, Clone)]
pub struct MapBackIter<'a, K, T, L> {
    map: &'a CUtlMap<K, T, L>,
    pos: usize,
}

impl<'a, K, T, L> Iterator for MapBackIter<'a, K, T, L> {
    type Item = i32;
    fn next(&mut self) -> Option<i32> {
        if self.pos == 0 {
            return None;
        }
        self.pos -= 1;
        Some(self.map.sorted[self.pos])
    }
}

/// `template <typename K, typename T, typename I = int,
/// typename L = bool (*)(const K &, const K &)> class CUtlMap`
/// — ассоциативный контейнер (в C — поверх `CUtlRBTree<Node_t,I,CKeyLess>`).
///
/// `I` зафиксирован в `i32` (дефолт C++ и `CUtlOrderedMap`); `L` — функция
/// «меньше» (`Fn(&K,&K)->bool`, эквивалентность ключей по двум вызовам, как
/// в C). Less-функция может отсутствовать (`Option<L>` = `lessfunc = 0` в C):
/// операции, требующие порядка, паникуют — зеркало `Assert(m_LessFunc)`.
#[derive(Debug, Clone)]
pub struct CUtlMap<K, T, L = fn(&K, &K) -> bool> {
    /// Хранилище по id слота (`CUtlMemory<Node_t>` дерева); дырки — `None`.
    slots: Vec<Option<Node_t<K, T>>>,
    /// Id слотов в inorder-порядке (замена связей RBTree).
    sorted: Vec<i32>,
    /// Free-list дерева (`m_FirstFree`): стек id; `pop` — как в `NewNode`.
    free_list: Vec<i32>,
    /// `CKeyLess::m_LessFunc`; `None` = `lessfunc = 0`.
    less_func: Option<L>,
    /// `growSize` ctor: только подсказка роста хранилища.
    grow_size: i32,
    /// `m_NumElements` дерева.
    live: usize,
}

impl<K, T, L> CUtlMap<K, T, L> {
    /// `CUtlMap::InvalidIndex()` = `INVALID_RBTREE_IDX`.
    pub const INVALID_INDEX: i32 = INVALID_RBTREE_IDX;

    /// `static IndexType_t InvalidIndex()`.
    pub fn invalid_index() -> i32 {
        INVALID_RBTREE_IDX
    }

    /// Ctor `CUtlMap(LessFunc_t lessfunc)`.
    pub fn with_less_func(less: L) -> Self {
        Self::with_grow_init_less(0, 0, Some(less))
    }

    /// Ctor `CUtlMap(growSize = 0, initSize = 0, lessfunc = 0)`.
    /// `initSize` — начальная ёмкость хранилища (`MaxElement()` от него НЕ
    /// растёт, как `CUtlMemory(grow, init)` в дереве).
    pub fn with_grow_init_less(grow_size: i32, init_size: i32, less: Option<L>) -> Self {
        let mut slots: Vec<Option<Node_t<K, T>>> = Vec::new();
        if init_size > 0 {
            slots.reserve(init_size as usize);
        }
        Self {
            slots,
            sorted: Vec::new(),
            free_list: Vec::new(),
            less_func: less,
            grow_size,
            live: 0,
        }
    }

    /// `SetLessFunc(func)`. Семантика дерева: задать можно только если ещё
    /// не задана; повторный вызов в C падает на `Assert(0)` и ничего не
    /// меняет (пересортировки нет) — здесь так же молча no-op.
    pub fn set_less_func(&mut self, func: L) {
        if self.less_func.is_none() {
            self.less_func = Some(func);
        }
    }

    /// Задана ли less-функция (`!CKeyLess(...)` в C, инверсия).
    pub fn has_less_func(&self) -> bool {
        self.less_func.is_some()
    }

    /// Текущая less-функция, если задана (`CKeyLess::m_LessFunc`).
    pub fn less_func(&self) -> Option<&L> {
        self.less_func.as_ref()
    }

    /// Сохранённый `growSize` ctor.
    pub fn grow_size(&self) -> i32 {
        self.grow_size
    }

    /// `Count()` — число живых элементов (`unsigned int` в C).
    pub fn count(&self) -> u32 {
        self.live as u32
    }

    /// То же, что [`CUtlMap::count`], в идиоматичном виде.
    pub fn len(&self) -> usize {
        self.live
    }

    /// Пуста ли карта.
    pub fn is_empty(&self) -> bool {
        self.live == 0
    }

    /// `MaxElement()` — всего слотов хранилища, включая дырки.
    pub fn max_element(&self) -> i32 {
        self.slots.len() as i32
    }

    /// `IsValidIndex(i)`: слот существует и жив.
    pub fn is_valid_index(&self, i: i32) -> bool {
        i >= 0 && (i as usize) < self.slots.len() && self.slots[i as usize].is_some()
    }

    /// `IsValidLinearIndex(i)` — дословно как в `CUtlRBTree`:
    /// `i >= 0 && i < Count()`. НЕ проверяет живость слота `i`
    /// (quirk оригинала: после удалений может быть true при invalid-слоте).
    pub fn is_valid_linear_index(&self, i: i32) -> bool {
        i >= 0 && (i as u32) < self.count()
    }

    /// `node(i)` = `m_Tree.Element(i)` карты (пара ключ/элемент).
    /// Паника на невалидном индексе (в C — unchecked доступ).
    pub fn node(&self, i: i32) -> &Node_t<K, T> {
        self.node_checked(i).expect("CUtlMap: invalid index")
    }

    /// `node(i).` проверяемая версия.
    pub fn node_checked(&self, i: i32) -> Option<&Node_t<K, T>> {
        if self.is_valid_index(i) {
            self.slots[i as usize].as_ref()
        } else {
            None
        }
    }

    /// Мутабельная версия [`CUtlMap::node`].
    pub fn node_mut(&mut self, i: i32) -> &mut Node_t<K, T> {
        self.node_checked_mut(i).expect("CUtlMap: invalid index")
    }

    /// Мутабельная проверяемая версия.
    pub fn node_checked_mut(&mut self, i: i32) -> Option<&mut Node_t<K, T>> {
        if self.is_valid_index(i) {
            self.slots[i as usize].as_mut()
        } else {
            None
        }
    }

    /// `Element(i)` / `operator[](i)`: элемент по id слота.
    pub fn element(&self, i: i32) -> &T {
        &self.node(i).elem
    }

    /// Проверяемая версия [`CUtlMap::element`].
    pub fn element_checked(&self, i: i32) -> Option<&T> {
        self.node_checked(i).map(|n| &n.elem)
    }

    /// Мутабельная версия [`CUtlMap::element`].
    pub fn element_mut(&mut self, i: i32) -> &mut T {
        &mut self.node_mut(i).elem
    }

    /// Мутабельная проверяемая версия.
    pub fn element_checked_mut(&mut self, i: i32) -> Option<&mut T> {
        self.node_checked_mut(i).map(|n| &mut n.elem)
    }

    /// `Key(i)`: ключ по id слота.
    pub fn key(&self, i: i32) -> &K {
        &self.node(i).key
    }

    /// Проверяемая версия [`CUtlMap::key`].
    pub fn key_checked(&self, i: i32) -> Option<&K> {
        self.node_checked(i).map(|n| &n.key)
    }

    /// Мутабельная версия [`CUtlMap::key`] (после смены ключа нужен
    /// [`CUtlMap::reinsert`], как в C).
    pub fn key_mut(&mut self, i: i32) -> &mut K {
        &mut self.node_mut(i).key
    }

    /// `ElementByLinearIndex(i)`: элемент по линейному (storage-)порядку —
    /// i-й живой слот по возрастанию id (как обход `FOR_EACH_MAP_FAST`).
    /// В C при выходе за диапазон — чтение за границей; здесь паника,
    /// проверяемая версия — [`CUtlMap::element_by_linear_index_checked`].
    pub fn element_by_linear_index(&self, i: i32) -> &T {
        self.element_by_linear_index_checked(i)
            .expect("CUtlMap: invalid linear index")
    }

    /// Проверяемая версия линейного доступа.
    pub fn element_by_linear_index_checked(&self, i: i32) -> Option<&T> {
        if i < 0 {
            return None;
        }
        let mut seen = 0usize;
        for slot in self.slots.iter().filter_map(|s| s.as_ref()) {
            if seen == i as usize {
                return Some(&slot.elem);
            }
            seen += 1;
        }
        None
    }

    /// `ElementByLinearIndex(i)` мутабельно (не-const перегрузка дерева).
    pub fn element_by_linear_index_mut(&mut self, i: i32) -> &mut T {
        self.element_by_linear_index_checked_mut(i)
            .expect("CUtlMap: invalid linear index")
    }

    /// Проверяемая мутабельная версия линейного доступа.
    pub fn element_by_linear_index_checked_mut(&mut self, i: i32) -> Option<&mut T> {
        if i < 0 {
            return None;
        }
        let mut seen = 0usize;
        for slot in self.slots.iter_mut().filter_map(|s| s.as_mut()) {
            if seen == i as usize {
                return Some(&mut slot.elem);
            }
            seen += 1;
        }
        None
    }

    /// Позиция живого слота в inorder-массиве.
    ///
    /// Линейный поиск, НЕ бинарный по ключу: навигация дерева в C —
    /// структурная (ссылки), поэтому работает и после смены ключа через
    /// [`CUtlMap::key_mut`] без [`CUtlMap::reinsert`] — а именно этот
    /// паттерн (`Key(i) = ...; Reinsert(...)`) требует сначала найти
    /// слот при уже изменённом ключе, когда массив временно не отсортирован.
    fn position_of_slot(&self, slot: i32) -> Option<usize> {
        if !self.is_valid_index(slot) {
            return None;
        }
        self.sorted.iter().position(|&s| s == slot)
    }

    /// `RemoveAll()`: все элементы удалены, память (слоты) сохранена —
    /// `MaxElement()` не меняется, слоты уходят в free-list в порядке
    /// возрастания id (как построение free-list в `CUtlRBTree::RemoveAll`).
    pub fn remove_all(&mut self) {
        for slot in self.slots.iter_mut() {
            *slot = None;
        }
        self.sorted.clear();
        self.free_list.clear();
        for id in (0..self.slots.len()).rev() {
            self.free_list.push(id as i32);
        }
        self.live = 0;
    }

    /// `Purge()`: `RemoveAll()` + освободить хранилище (`MaxElement() == 0`).
    pub fn purge(&mut self) {
        self.remove_all();
        self.slots.clear();
        self.slots.shrink_to_fit();
        self.sorted.shrink_to_fit();
        self.free_list.clear();
    }

    /// `PurgeAndDeleteElements()`: в C — `delete` каждого элемента-указателя
    /// и `Purge()`. В Rust владение у карты: элементы дропаются в `purge()`.
    pub fn purge_and_delete_elements(&mut self) {
        self.purge();
    }

    /// `EnsureCapacity(num)`: ёмкость хранилища не меньше `num` слотов;
    /// `MaxElement()` не меняет (как `CUtlMemory::EnsureCapacity`).
    pub fn ensure_capacity(&mut self, num: i32) {
        if num > 0 {
            let need = (num as usize).saturating_sub(self.slots.capacity());
            if need > 0 {
                self.slots.reserve(need);
            }
        }
    }

    /// `CubAllocated()`: байты хранилища слотов; в C —
    /// `capacity * sizeof(Node_t)`, в Rust размер `Option<Node_t>`
    /// платформенный; сортированный массив индексов не учитывается.
    pub fn cub_allocated(&self) -> i32 {
        let bytes = self.slots.capacity() * std::mem::size_of::<Option<Node_t<K, T>>>();
        i32::try_from(bytes).unwrap_or(i32::MAX)
    }

    /// Ёмкость хранилища в слотах (для тестов/диагностики).
    pub fn capacity(&self) -> usize {
        self.slots.capacity()
    }

    /// `Swap(that)`: обмен содержимым и less-функциями.
    pub fn swap(&mut self, that: &mut CUtlMap<K, T, L>) {
        std::mem::swap(&mut self.slots, &mut that.slots);
        std::mem::swap(&mut self.sorted, &mut that.sorted);
        std::mem::swap(&mut self.free_list, &mut that.free_list);
        std::mem::swap(&mut self.less_func, &mut that.less_func);
        std::mem::swap(&mut self.grow_size, &mut that.grow_size);
        std::mem::swap(&mut self.live, &mut that.live);
    }

    /// `RemoveAt(i)`: удалить слот; невалидный индекс — no-op (гард дерева).
    /// Порядок дерева не использует (Unlink структурный) — less не нужен.
    pub fn remove_at(&mut self, i: i32) {
        if !self.is_valid_index(i) {
            return;
        }
        if let Some(pos) = self.position_of_slot(i) {
            self.sorted.remove(pos);
        }
        self.slots[i as usize] = None;
        self.free_list.push(i);
        self.live -= 1;
    }

    /// `IterateUnordered()` — прокси нерегулярной итерации по слотам.
    pub fn iterate_unordered(&self) -> ProxyTypeIterateUnordered<'_, K, T, L> {
        ProxyTypeIterateUnordered { map: self }
    }

    /// Мутабельный `IterateUnordered()`.
    pub fn iterate_unordered_mut(&mut self) -> ProxyTypeIterateUnorderedMut<'_, K, T, L> {
        ProxyTypeIterateUnorderedMut { map: self }
    }

    /// `FirstInorder()` (структурно — less не нужен).
    pub fn first_inorder(&self) -> i32 {
        self.sorted.first().copied().unwrap_or(INVALID_RBTREE_IDX)
    }

    /// `LastInorder()` (структурно — less не нужен).
    pub fn last_inorder(&self) -> i32 {
        self.sorted.last().copied().unwrap_or(INVALID_RBTREE_IDX)
    }

    /// `NextInorder(i)`; невалидный `i` — `INVALID` (в C `DbgAssert`).
    /// Структурная навигация: less не требуется (ссылки дерева в C).
    pub fn next_inorder(&self, i: i32) -> i32 {
        match self.position_of_slot(i) {
            Some(pos) if pos + 1 < self.sorted.len() => self.sorted[pos + 1],
            _ => INVALID_RBTREE_IDX,
        }
    }

    /// `PrevInorder(i)`; невалидный `i` — `INVALID` (в C `DbgAssert`).
    pub fn prev_inorder(&self, i: i32) -> i32 {
        match self.position_of_slot(i) {
            Some(pos) if pos > 0 => self.sorted[pos - 1],
            _ => INVALID_RBTREE_IDX,
        }
    }

    /// `GetRoot()` = `m_Tree.Root()`. Отклонение: RB-форма не воспроизводится,
    /// корень — средний inorder-элемент.
    pub fn get_root(&self) -> i32 {
        if self.sorted.is_empty() {
            INVALID_RBTREE_IDX
        } else {
            self.sorted[self.sorted.len() / 2]
        }
    }

    /// FOR_EACH_MAP: id слотов в inorder.
    pub fn iter_inorder(&self) -> MapInorderIter<'_, K, T, L> {
        MapInorderIter {
            map: self,
            pos: 0,
        }
    }

    /// Inorder-записи `(id, &key, &elem)`.
    pub fn iter_inorder_items(&self) -> MapInorderItems<'_, K, T, L> {
        MapInorderItems {
            map: self,
            pos: 0,
        }
    }

    /// `iter()` — идиоматичный алиас inorder-записей (`IntoIterator for &CUtlMap` — то же).
    pub fn iter(&self) -> MapInorderItems<'_, K, T, L> {
        self.iter_inorder_items()
    }

    /// FOR_EACH_MAP_FAST: id валидных слотов по возрастанию id (порядок не inorder).
    pub fn iter_fast(&self) -> MapFastIter<'_, K, T, L> {
        MapFastIter {
            map: self,
            next_slot: 0,
        }
    }

    /// FOR_EACH_MAP_BACK: id слотов в обратном inorder.
    pub fn iter_back(&self) -> MapBackIter<'_, K, T, L> {
        MapBackIter {
            map: self,
            pos: self.sorted.len(),
        }
    }

    /// Ключи в inorder-порядке.
    pub fn keys<'a>(&'a self) -> impl Iterator<Item = &'a K> + 'a {
        self.iter_inorder_items().map(|(_, k, _)| k)
    }

    /// Элементы в inorder-порядке.
    pub fn values<'a>(&'a self) -> impl Iterator<Item = &'a T> + 'a {
        self.iter_inorder_items().map(|(_, _, v)| v)
    }

    /// Обход мутабельно по inorder без exposing `&mut`-итератора
    /// (в C — `Element(i) = ...` после навигации по индексам).
    pub fn for_each_inorder_mut(&mut self, mut f: impl FnMut(i32, &mut K, &mut T))
    where
        L: Fn(&K, &K) -> bool,
    {
        let ids = self.sorted.clone();
        for id in ids {
            let node = self.slots[id as usize].as_mut().expect("CUtlMap: sorted slot");
            f(id, &mut node.key, &mut node.elem);
        }
    }

    /// Аллокатор слота дерева: сначала free-list (LIFO), иначе новый слот
    /// в конце (`m_TotalElements++`); рост — с подсказкой `grow_size`.
    fn alloc_slot(&mut self, node: Node_t<K, T>) -> i32 {
        if let Some(id) = self.free_list.pop() {
            self.slots[id as usize] = Some(node);
            return id;
        }
        if self.grow_size > 0 && self.slots.len() >= self.slots.capacity() {
            self.slots.reserve(self.grow_size as usize);
        }
        self.slots.push(Some(node));
        (self.slots.len() - 1) as i32
    }
}

impl<K, T, L> Index<i32> for CUtlMap<K, T, L> {
    type Output = T;
    /// `operator[](i)` = `Element(i)`.
    fn index(&self, i: i32) -> &T {
        self.element(i)
    }
}

impl<K, T, L> IndexMut<i32> for CUtlMap<K, T, L> {
    fn index_mut(&mut self, i: i32) -> &mut T {
        self.element_mut(i)
    }
}

impl<'a, K, T, L> IntoIterator for &'a CUtlMap<K, T, L> {
    type Item = (i32, &'a K, &'a T);
    type IntoIter = MapInorderItems<'a, K, T, L>;
    fn into_iter(self) -> MapInorderItems<'a, K, T, L> {
        self.iter_inorder_items()
    }
}

impl<K, T, L: Fn(&K, &K) -> bool> CUtlMap<K, T, L> {
    /// `CKeyLess::operator()` по ключам; паника без less-функции —
    /// зеркало `Assert(m_LessFunc)` в поиске/вставке дерева.
    fn less_key(&self, a: &K, b: &K) -> bool {
        match &self.less_func {
            Some(f) => f(a, b),
            None => panic!("CUtlMap: less func not set (use with_less_func/SetLessFunc)"),
        }
    }

    /// Безусловная проверка наличия less-функции (зеркало `Assert(m_LessFunc)`).
    fn require_less(&self) {
        if self.less_func.is_none() {
            panic!("CUtlMap: less func not set (use with_less_func/SetLessFunc)");
        }
    }

    /// Трёхстороннее сравнение по двум less-вызовам (как все поиски дерева).
    fn cmp_keys(&self, a: &K, b: &K) -> Ordering {
        if self.less_key(a, b) {
            Ordering::Less
        } else if self.less_key(b, a) {
            Ordering::Greater
        } else {
            Ordering::Equal
        }
    }

    fn slot_key(&self, slot: i32) -> &K {
        &self.slots[slot as usize]
            .as_ref()
            .expect("CUtlMap: sorted slot")
            .key
    }

    /// Диапазон `[lo, hi)` в `sorted` с ключами, эквивалентными `key`
    /// (бинарный поиск: первый не-меньший / первый больший).
    fn equal_range(&self, key: &K) -> (usize, usize) {
        // `Assert(m_LessFunc)` в дереве безусловен (даже на пустом дереве);
        // без проверки partition_point по пустому массиву less не вызовет.
        self.require_less();
        let lo = self
            .sorted
            .partition_point(|&slot| self.less_key(self.slot_key(slot), key));
        let hi = self
            .sorted
            .partition_point(|&slot| !self.less_key(key, self.slot_key(slot)));
        (lo, hi)
    }

    /// Ядро `CUtlRBTree::Insert(node, bInsertDuplicates)`:
    /// дубль без права дублей — замена узла целиком (`Element(parent) = insert`,
    /// т.е. меняется и ключ) и возврат существующего индекса;
    /// новый ключ — вставка в `lo`, дубль с правом — в `hi` (после равных,
    /// как спуск вправо в дереве при `bCheckForDuplicates = false`).
    fn insert_node(&mut self, node: Node_t<K, T>, allow_dupes: bool) -> i32 {
        let (lo, hi) = self.equal_range(&node.key);
        if lo < hi && !allow_dupes {
            let id = self.sorted[lo];
            self.slots[id as usize] = Some(node);
            return id;
        }
        let pos = if allow_dupes { hi } else { lo };
        let id = self.alloc_slot(node);
        self.sorted.insert(pos, id);
        self.live += 1;
        id
    }

    /// `Insert(key, insert)`: вставляет в порядке; если ключ уже есть —
    /// заменяет элемент (и ключ) на месте (комментарий в C:
    /// «Insert already provides InsertOrReplace behavior»).
    pub fn insert(&mut self, key: K, elem: T) -> i32 {
        self.insert_node(Node_t { key, elem }, false)
    }

    /// `Insert(key)`: вставляет ключ с default-элементом.
    pub fn insert_key(&mut self, key: K) -> i32
    where
        T: Default,
    {
        self.insert_node(
            Node_t {
                key,
                elem: T::default(),
            },
            false,
        )
    }

    /// `InsertWithDupes(key, insert)`: всегда новый слот, после равных ключей.
    pub fn insert_with_dupes(&mut self, key: K, elem: T) -> i32 {
        self.insert_node(Node_t { key, elem }, true)
    }

    /// `InsertWithDupes(key)`: новый слот с default-элементом.
    pub fn insert_with_dupes_key(&mut self, key: K) -> i32
    where
        T: Default,
    {
        self.insert_node(
            Node_t {
                key,
                elem: T::default(),
            },
            true,
        )
    }

    /// `InsertOrReplace(key, insert)` = `Insert(key, insert)` (комментарий в C).
    pub fn insert_or_replace(&mut self, key: K, elem: T) -> i32 {
        self.insert(key, elem)
    }

    /// `FindOrInsert(key, insert)`: есть ключ — вернуть существующий слот
    /// БЕЗ обновления элемента; нет — вставить.
    pub fn find_or_insert(&mut self, key: K, elem: T) -> i32 {
        let (lo, hi) = self.equal_range(&key);
        if lo < hi {
            return self.sorted[lo];
        }
        let id = self.alloc_slot(Node_t { key, elem });
        self.sorted.insert(lo, id);
        self.live += 1;
        id
    }

    /// `HasElement(key)`.
    pub fn has_element(&self, key: &K) -> bool {
        self.find(key) != INVALID_RBTREE_IDX
    }

    /// `Find(key)`. Отклонение: при дублях — первый inorder (в C дерево
    /// отдаёт «высший» без гарантий; см. [`CUtlMap::find_first`]).
    pub fn find(&self, key: &K) -> i32 {
        self.find_first(key)
    }

    /// `FindFirst(key)`: первый inorder среди эквивалентных ключей.
    pub fn find_first(&self, key: &K) -> i32 {
        let (lo, hi) = self.equal_range(key);
        if lo < hi {
            self.sorted[lo]
        } else {
            INVALID_RBTREE_IDX
        }
    }

    /// `FindClosest(key, criteria)`: первый элемент по критерию за O(log n)
    /// (логика обхода дерева из `CUtlRBTree::FindClosest` на диапазонах):
    /// equal->первый равный, GE->равный или первый больший, LE->равный или
    /// последний меньший, GT-only->первый больший (строго; равный пропускается),
    /// LT-only->последний меньший. `criteria == 0` в C зацикливается —
    /// здесь `INVALID_INDEX`. GT|LT одновременно в C запрещён assert'ом —
    /// здесь определённо: больший, иначе меньший.
    pub fn find_closest(&self, key: &K, criteria: CompareOperands_t) -> i32 {
        let (lo, hi) = self.equal_range(key);
        if criteria.has_equal() && lo < hi {
            return self.sorted[lo];
        }
        let want_gt = criteria.has_greater();
        let want_lt = criteria.has_less();
        if want_gt && !want_lt {
            return if hi < self.sorted.len() {
                self.sorted[hi]
            } else {
                INVALID_RBTREE_IDX
            };
        }
        if want_lt && !want_gt {
            return if lo > 0 {
                self.sorted[lo - 1]
            } else {
                INVALID_RBTREE_IDX
            };
        }
        if want_gt && want_lt {
            if hi < self.sorted.len() {
                return self.sorted[hi];
            }
            if lo > 0 {
                return self.sorted[lo - 1];
            }
        }
        INVALID_RBTREE_IDX
    }

    /// `FindElement(key, defaultValue)`: элемент или default.
    pub fn find_element<'a>(&'a self, key: &K, default_value: &'a T) -> &'a T {
        match self.find(key) {
            INVALID_RBTREE_IDX => default_value,
            i => self.element(i),
        }
    }

    /// `get(key)`: элемент по ключу или `None` (идиоматичная форма FindElement).
    pub fn get(&self, key: &K) -> Option<&T> {
        self.element_checked(self.find(key))
    }

    /// Мутабельный `get` по ключу.
    pub fn get_mut(&mut self, key: &K) -> Option<&mut T> {
        let i = self.find(key);
        self.element_checked_mut(i)
    }

    /// `Remove(key)`: удалить первое inorder-вхождение; был ли элемент.
    pub fn remove(&mut self, key: &K) -> bool {
        let i = self.find(key);
        if i == INVALID_RBTREE_IDX {
            false
        } else {
            self.remove_at(i);
            true
        }
    }

    /// `Reinsert(key, i)`: сменить ключ слота и переставить его в порядке
    /// (в дереве — `Unlink`+`Link` с `bCheckForDuplicates=false`: после равных).
    /// Невалидный `i` — no-op. Id слота не меняется.
    pub fn reinsert(&mut self, key: K, i: i32) {
        if !self.is_valid_index(i) {
            return;
        }
        let pos = match self.position_of_slot(i) {
            Some(p) => p,
            None => return,
        };
        self.sorted.remove(pos);
        self.slots[i as usize]
            .as_mut()
            .expect("CUtlMap: valid slot")
            .key = key;
        let hi = {
            let k = &self.slots[i as usize]
                .as_ref()
                .expect("CUtlMap: valid slot")
                .key;
            self.equal_range(k).1
        };
        self.sorted.insert(hi, i);
    }

    /// `IsValid()`: проверка инвариантов (сортировка по less, счётчики,
    /// уникальность id, free-list). Замена дерева + `Validate` из C —
    /// здесь настоящая проверка, а не `true`.
    pub fn is_valid(&self) -> bool {
        if self.live != self.sorted.len() {
            return false;
        }
        let live_in_slots = self.slots.iter().filter(|s| s.is_some()).count();
        if live_in_slots != self.sorted.len() {
            return false;
        }
        if self.free_list.len() + live_in_slots != self.slots.len() {
            return false;
        }
        for &id in &self.free_list {
            if id < 0 || (id as usize) >= self.slots.len() || self.slots[id as usize].is_some() {
                return false;
            }
        }
        let mut ids = self.sorted.clone();
        ids.sort_unstable();
        if ids.windows(2).any(|w| w[0] == w[1]) {
            return false;
        }
        if ids.iter().any(|&id| !self.is_valid_index(id)) {
            return false;
        }
        if self.less_func.is_none() {
            return self.sorted.is_empty();
        }
        // Неубывание по less: следующий не меньше предыдущего.
        for w in self.sorted.windows(2) {
            let a = self.slot_key(w[0]);
            let b = self.slot_key(w[1]);
            if self.cmp_keys(b, a) == Ordering::Less {
                return false;
            }
        }
        true
    }
}

impl<K: PartialEq, T, L: Fn(&K, &K) -> bool> CUtlMap<K, T, L> {
    /// `PrevInorderSameKey(i)`: дословно как в C — сравнение соседнего ключа
    /// оператором `!=` ключа (а НЕ эквивалентность по less): при less,
    /// склеивающем разные ключи (напр. регистронезависимой), даёт `INVALID`.
    pub fn prev_inorder_same_key(&self, i: i32) -> i32 {
        let prev = self.prev_inorder(i);
        if !self.is_valid_index(prev) {
            return INVALID_RBTREE_IDX;
        }
        if self.key(prev) != self.key(i) {
            return INVALID_RBTREE_IDX;
        }
        prev
    }

    /// `NextInorderSameKey(i)`: та же quirk-семантика с `!=` ключа.
    pub fn next_inorder_same_key(&self, i: i32) -> i32 {
        let next = self.next_inorder(i);
        if !self.is_valid_index(next) {
            return INVALID_RBTREE_IDX;
        }
        if self.key(next) != self.key(i) {
            return INVALID_RBTREE_IDX;
        }
        next
    }
}

/// `CUtlOrderedMap<K,T>` из utlmap.h: `CUtlMap<K,T,int,CDefLess<K>>` —
/// тот же тип с дефолтной less по `operator<` ([`def_less`]/`CDefLess`).
pub type CUtlOrderedMap<K, T> = CUtlMap<K, T, fn(&K, &K) -> bool>;

impl<K: PartialOrd, T> CUtlMap<K, T, fn(&K, &K) -> bool> {
    /// `CUtlOrderedMap` с дефолтной less-функцией (порядок по `K: PartialOrd`).
    pub fn new_ordered() -> Self {
        Self::with_less_func(def_less::<K>)
    }

    /// `CUtlOrderedMap` с начальной ёмкостью хранилища.
    pub fn with_capacity_ordered(capacity: usize) -> Self {
        Self::with_grow_init_less(0, capacity as i32, Some(def_less::<K>))
    }
}

impl<K: PartialOrd, T> Default for CUtlMap<K, T, fn(&K, &K) -> bool> {
    fn default() -> Self {
        Self::new_ordered()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asc_map() -> CUtlMap<i32, i32, fn(&i32, &i32) -> bool> {
        CUtlMap::with_less_func(def_less::<i32>)
    }

    fn greater(a: &i32, b: &i32) -> bool {
        a > b
    }

    fn caseless_less(a: &String, b: &String) -> bool {
        a.to_ascii_lowercase() < b.to_ascii_lowercase()
    }

    #[test]
    fn empty_map_defaults() {
        let m = asc_map();
        assert_eq!(m.count(), 0);
        assert_eq!(m.len(), 0);
        assert!(m.is_empty());
        assert_eq!(m.max_element(), 0);
        assert_eq!(CUtlMap::<i32, i32>::invalid_index(), -1);
        assert_eq!(CUtlMap::<i32, i32>::INVALID_INDEX, INVALID_RBTREE_IDX);
        assert_eq!(m.first_inorder(), INVALID_RBTREE_IDX);
        assert_eq!(m.last_inorder(), INVALID_RBTREE_IDX);
        assert_eq!(m.get_root(), INVALID_RBTREE_IDX);
        assert_eq!(m.find(&1), INVALID_RBTREE_IDX);
        assert!(!m.has_element(&1));
        assert!(m.is_valid());
        assert!(!m.is_valid_index(0));
        assert!(!m.is_valid_linear_index(0));
        assert_eq!(m.iter_inorder().count(), 0);
    }

    #[test]
    fn insert_inorder_sorted_and_find() {
        let mut m = asc_map();
        let i30 = m.insert(30, 300);
        let i10 = m.insert(10, 100);
        let i20 = m.insert(20, 200);
        assert_eq!(m.count(), 3);
        assert_eq!(m.max_element(), 3);
        // inorder-ключи отсортированы, независимо от порядка вставки
        let keys: Vec<i32> = m.keys().copied().collect();
        assert_eq!(keys, vec![10, 20, 30]);
        assert_eq!(m.find(&10), i10);
        assert_eq!(m.find(&20), i20);
        assert_eq!(m.find(&30), i30);
        assert_eq!(m.element(i10), &100);
        assert_eq!(m.key(i30), &30);
        assert_eq!(m[i20], 200);
        assert!(m.has_element(&20));
        assert!(!m.has_element(&21));
        assert_eq!(m.first_inorder(), i10);
        assert_eq!(m.last_inorder(), i30);
        assert_eq!(m.next_inorder(i10), i20);
        assert_eq!(m.next_inorder(i20), i30);
        assert_eq!(m.next_inorder(i30), INVALID_RBTREE_IDX);
        assert_eq!(m.prev_inorder(i30), i20);
        assert_eq!(m.prev_inorder(i10), INVALID_RBTREE_IDX);
        assert_eq!(m.next_inorder(INVALID_RBTREE_IDX), INVALID_RBTREE_IDX);
        assert!(m.is_valid());
    }

    #[test]
    fn slot_index_stable_across_inserts() {
        // Ключевое отличие от «индекс = позиция в векторе»: id слота в C
        // не меняется от вставок меньших ключей.
        let mut m = asc_map();
        let i20 = m.insert(20, 200);
        let i5 = m.insert(5, 50);
        let i40 = m.insert(40, 400);
        assert_eq!(m.key(i20), &20);
        assert_eq!(m.element(i20), &200);
        assert_eq!(m.key(i5), &5);
        assert_eq!(m.key(i40), &40);
        m.remove_at(i5);
        assert_eq!(m.key(i20), &20);
        assert_eq!(m.max_element(), 3); // дырка учитывается
        assert!(!m.is_valid_index(i5));
        assert!(m.is_valid());
    }

    #[test]
    fn insert_duplicate_replaces_in_place() {
        let mut m = asc_map();
        let i = m.insert(10, 100);
        let again = m.insert(10, 111);
        assert_eq!(again, i);
        assert_eq!(m.count(), 1);
        assert_eq!(m.max_element(), 1);
        assert_eq!(m.element(i), &111);
        // InsertOrReplace — тот же путь
        assert_eq!(m.insert_or_replace(10, 222), i);
        assert_eq!(m.element(i), &222);
        assert_eq!(m.count(), 1);
        assert!(m.is_valid());
    }

    #[test]
    fn find_or_insert_does_not_replace_existing() {
        let mut m = asc_map();
        let i = m.find_or_insert(10, 100);
        assert_eq!(m.find_or_insert(10, 999), i);
        assert_eq!(m.element(i), &100); // НЕ обновлён, как FindOrInsert дерева
        assert_eq!(m.count(), 1);
        let j = m.find_or_insert(20, 200);
        assert_ne!(j, i);
        assert_eq!(m.count(), 2);
        assert!(m.is_valid());
    }

    #[test]
    fn insert_with_dupes_and_same_key_navigation() {
        let mut m = asc_map();
        let a = m.insert_with_dupes(5, 50);
        let b = m.insert_with_dupes(5, 51);
        let c = m.insert_with_dupes(5, 52);
        let d = m.insert_with_dupes(9, 90);
        assert_eq!(m.count(), 4);
        // dupes идут после равных: inorder a,b,c,d
        assert_eq!(m.find_first(&5), a);
        assert_eq!(m.find(&5), a);
        assert_eq!(m.next_inorder_same_key(a), b);
        assert_eq!(m.next_inorder_same_key(b), c);
        assert_eq!(m.next_inorder_same_key(c), INVALID_RBTREE_IDX); // следующий — 9
        assert_eq!(m.prev_inorder_same_key(c), b);
        assert_eq!(m.prev_inorder_same_key(b), a);
        assert_eq!(m.prev_inorder_same_key(a), INVALID_RBTREE_IDX);
        assert_eq!(m.next_inorder_same_key(d), INVALID_RBTREE_IDX);
        // обычный Insert при дублях заменяет первый inorder
        assert_eq!(m.insert(5, 500), a);
        assert_eq!(m.element(a), &500);
        assert_eq!(m.count(), 4);
        assert!(m.is_valid());
    }

    #[test]
    fn same_key_uses_partial_eq_not_less_equivalence() {
        // Quirk оригинала: Prev/NextInorderSameKey сравнивают ключи через !=,
        // а не эквивалентность по less. Caseless less склеивает "A"/"a",
        // но PartialEq их различает -> INVALID.
        let mut m: CUtlMap<String, i32, fn(&String, &String) -> bool> =
            CUtlMap::with_less_func(caseless_less);
        let a = m.insert_with_dupes("A".to_owned(), 1);
        let b = m.insert_with_dupes("a".to_owned(), 2);
        assert_eq!(m.find_first(&"a".to_owned()), a);
        assert_eq!(m.next_inorder(a), b);
        assert_eq!(m.next_inorder_same_key(a), INVALID_RBTREE_IDX);
        assert_eq!(m.prev_inorder_same_key(b), INVALID_RBTREE_IDX);
        assert!(m.is_valid());
    }

    #[test]
    fn find_closest_all_criteria() {
        let mut m = asc_map();
        let mut idx = [0i32; 3];
        for (n, k) in [10, 20, 30].iter().enumerate() {
            idx[n] = m.insert(*k, *k);
        }
        let ge = CompareOperands_t::K_GREATER_THAN_OR_EQUAL_TO;
        let le = CompareOperands_t::K_LESS_THAN_OR_EQUAL_TO;
        // точное совпадение
        assert_eq!(
            m.find_closest(&20, CompareOperands_t::K_EQUAL),
            idx[1]
        );
        assert_eq!(m.find_closest(&20, ge), idx[1]);
        assert_eq!(m.find_closest(&20, le), idx[1]);
        // строго больший/меньший пропускают равный
        assert_eq!(
            m.find_closest(&20, CompareOperands_t::K_GREATER_THAN),
            idx[2]
        );
        assert_eq!(
            m.find_closest(&20, CompareOperands_t::K_LESS_THAN),
            idx[0]
        );
        // между ключами
        assert_eq!(m.find_closest(&25, ge), idx[2]);
        assert_eq!(m.find_closest(&25, le), idx[1]);
        assert_eq!(
            m.find_closest(&25, CompareOperands_t::K_EQUAL),
            INVALID_RBTREE_IDX
        );
        // за краями
        assert_eq!(
            m.find_closest(&5, CompareOperands_t::K_LESS_THAN),
            INVALID_RBTREE_IDX
        );
        assert_eq!(
            m.find_closest(&35, CompareOperands_t::K_GREATER_THAN),
            INVALID_RBTREE_IDX
        );
        assert_eq!(m.find_closest(&20, CompareOperands_t(0)), INVALID_RBTREE_IDX);
        // константы-значения как в enum C
        assert_eq!(CompareOperands_t::K_EQUAL.0, 0x1);
        assert_eq!(CompareOperands_t::K_GREATER_THAN.0, 0x2);
        assert_eq!(CompareOperands_t::K_LESS_THAN.0, 0x4);
        assert_eq!(CompareOperands_t::K_GREATER_THAN_OR_EQUAL_TO.0, 0x3);
        assert_eq!(CompareOperands_t::K_LESS_THAN_OR_EQUAL_TO.0, 0x5);
        assert_eq!(
            (CompareOperands_t::K_GREATER_THAN | CompareOperands_t::K_EQUAL),
            ge
        );
    }

    #[test]
    fn remove_by_key_and_at_holes_and_free_reuse() {
        let mut m = asc_map();
        let a = m.insert(10, 100);
        let b = m.insert(20, 200);
        let c = m.insert(30, 300);
        assert!(m.remove(&20));
        assert!(!m.remove(&20));
        assert_eq!(m.count(), 2);
        assert_eq!(m.max_element(), 3);
        assert!(!m.is_valid_index(b));
        assert_eq!(m.key(a), &10);
        assert_eq!(m.key(c), &30);
        // remove_at невалидного — no-op
        m.remove_at(b);
        m.remove_at(INVALID_RBTREE_IDX);
        assert_eq!(m.count(), 2);
        // следующий Insert переиспользует освободившийся слот (free-list)
        let d = m.insert(40, 400);
        assert_eq!(d, b);
        assert_eq!(m.max_element(), 3);
        assert_eq!(m.count(), 3);
        let keys: Vec<i32> = m.keys().copied().collect();
        assert_eq!(keys, vec![10, 30, 40]);
        assert!(m.is_valid());
    }

    #[test]
    fn free_list_is_lifo_like_tree() {
        let mut m = asc_map();
        let a = m.insert(1, 10);
        let b = m.insert(2, 20);
        let c = m.insert(3, 30);
        m.remove_at(b);
        m.remove_at(c);
        // LIFO: последний освобождённый (c) переиспользуется первым
        assert_eq!(m.insert(4, 40), c);
        assert_eq!(m.insert(5, 50), b);
        assert_eq!(m.key(a), &1);
        assert!(m.is_valid());
    }

    #[test]
    fn element_by_linear_index_skips_holes_and_quirk() {
        let mut m = asc_map();
        let s0 = m.insert(30, 300); // слот 0
        let s1 = m.insert(10, 100); // слот 1
        let s2 = m.insert(20, 200); // слот 2
        assert_eq!((s0, s1, s2), (0, 1, 2));
        // linear-порядок = порядок слотов, НЕ inorder
        assert_eq!(m.element_by_linear_index(0), &300);
        assert_eq!(m.element_by_linear_index(1), &100);
        assert_eq!(m.element_by_linear_index(2), &200);
        m.remove_at(s1);
        assert_eq!(m.element_by_linear_index(1), &200);
        assert_eq!(m.element_by_linear_index_checked(2), None);
        assert_eq!(m.element_by_linear_index_checked(-1), None);
        // quirk IsValidLinearIndex: 1 < Count(2) -> true, хотя слот 1 мёртв
        assert!(m.is_valid_linear_index(1));
        assert!(!m.is_valid_index(1));
        assert!(!m.is_valid_linear_index(2));
    }

    #[test]
    #[should_panic(expected = "invalid linear index")]
    fn element_by_linear_index_out_of_range_panics() {
        let mut m = asc_map();
        m.insert(1, 10);
        let _ = m.element_by_linear_index(5);
    }

    #[test]
    fn remove_all_keeps_capacity_and_reuses_slot_zero() {
        let mut m = asc_map();
        m.insert(2, 20);
        m.insert(1, 10);
        m.insert(3, 30);
        m.remove_all();
        assert_eq!(m.count(), 0);
        assert_eq!(m.max_element(), 3); // память сохранена, как в C
        assert!(m.is_valid());
        assert_eq!(m.insert(9, 90), 0); // free-list после RemoveAll: 0,1,2
        assert_eq!(m.insert(8, 80), 1);
        assert!(m.is_valid());
    }

    #[test]
    fn purge_frees_storage() {
        let mut m = asc_map();
        m.insert(2, 20);
        m.insert(1, 10);
        m.purge_and_delete_elements();
        assert_eq!(m.count(), 0);
        assert_eq!(m.max_element(), 0);
        assert!(m.is_valid());
        assert_eq!(m.insert(5, 50), 0);
    }

    #[test]
    fn purge_and_delete_box_elements() {
        let mut m: CUtlOrderedMap<i32, Box<i32>> = CUtlOrderedMap::new_ordered();
        m.insert(1, Box::new(10));
        m.insert(2, Box::new(20));
        m.purge_and_delete_elements(); // Box'ы дропнуты purge'ом
        assert_eq!(m.count(), 0);
        assert_eq!(m.max_element(), 0);
    }

    #[test]
    fn reinsert_moves_element_keeps_slot() {
        let mut m = asc_map();
        let a = m.insert(1, 100);
        m.insert(2, 200);
        m.insert(3, 300);
        m.reinsert(4, a);
        assert_eq!(m.find(&1), INVALID_RBTREE_IDX);
        assert_eq!(m.find(&4), a);
        assert_eq!(m.element(a), &100);
        let keys: Vec<i32> = m.keys().copied().collect();
        assert_eq!(keys, vec![2, 3, 4]);
        // паттерн C: поменять ключ через Key(i), затем Reinsert
        let b = m.find(&2);
        *m.key_mut(b) = 0;
        m.reinsert(0, b);
        let keys: Vec<i32> = m.keys().copied().collect();
        assert_eq!(keys, vec![0, 3, 4]);
        m.reinsert(9, INVALID_RBTREE_IDX); // no-op, не паника
        assert!(m.is_valid());
    }

    #[test]
    fn insert_key_only_uses_default_elem() {
        let mut m = asc_map();
        let i = m.insert_key(7);
        assert_eq!(m.element(i), &0);
        let j = m.insert_with_dupes_key(7);
        assert_ne!(j, i);
        assert_eq!(m.element(j), &0);
        assert_eq!(m.count(), 2);
    }

    #[test]
    fn find_element_default_and_get_mut() {
        let mut m = asc_map();
        m.insert(1, 10);
        let default = -1;
        assert_eq!(*m.find_element(&1, &default), 10);
        assert_eq!(*m.find_element(&99, &default), -1);
        *m.get_mut(&1).unwrap() = 11;
        assert_eq!(m.element(m.find(&1)), &11);
        assert!(m.get_mut(&99).is_none());
        let idx1 = m.find(&1);
        m[idx1] = 12; // IndexMut / operator[]
        assert_eq!(m.get(&1), Some(&12));
        assert_eq!(m.element_checked(INVALID_RBTREE_IDX), None);
        assert_eq!(m.key_checked(123), None);
    }

    #[test]
    fn swap_exchanges_contents_and_less() {
        let mut a = asc_map();
        a.insert(1, 10);
        let mut b = asc_map();
        b.insert(2, 20);
        b.insert(3, 30);
        a.swap(&mut b);
        assert_eq!(a.count(), 2);
        assert_eq!(a.keys().copied().collect::<Vec<_>>(), vec![2, 3]);
        assert_eq!(b.count(), 1);
        assert_eq!(b.key(b.find_first(&1)), &1);
        assert!(a.is_valid() && b.is_valid());
    }

    #[test]
    fn custom_less_descending() {
        let mut m: CUtlMap<i32, i32, fn(&i32, &i32) -> bool> = CUtlMap::with_less_func(greater);
        m.insert(1, 10);
        m.insert(3, 30);
        m.insert(2, 20);
        let keys: Vec<i32> = m.keys().copied().collect();
        assert_eq!(keys, vec![3, 2, 1]);
        assert_eq!(m.element(m.find(&2)), &20);
        assert_eq!(*m.key(m.first_inorder()), 3);
        assert!(m.is_valid());
    }

    #[test]
    fn ordered_map_default_less() {
        let mut m: CUtlOrderedMap<String, i32> = CUtlOrderedMap::default();
        m.insert("b".to_owned(), 2);
        m.insert("a".to_owned(), 1);
        m.insert("c".to_owned(), 3);
        let keys: Vec<&str> = m.keys().map(|s| s.as_str()).collect();
        assert_eq!(keys, vec!["a", "b", "c"]);
        assert_eq!(m.get(&"b".to_owned()), Some(&2));
        // CDefLess как dedup-тип: operator() и operator!()
        let less: CDefLess<i32> = CDefLess::new();
        assert!(less.less(&1, &2));
        assert!(!less.less(&2, &1));
        assert!(!less.is_null());
        assert!(def_less(&1, &2));
        assert!(m.is_valid());
    }

    #[test]
    fn closure_less_func() {
        let mut m = CUtlMap::with_less_func(|a: &i32, b: &i32| a < b);
        m.insert(2, 20);
        m.insert(1, 10);
        assert_eq!(m.keys().copied().collect::<Vec<_>>(), vec![1, 2]);
        assert!(m.is_valid());
    }

    #[test]
    fn no_less_func_panics_until_set_and_second_set_is_noop() {
        let mut m: CUtlMap<i32, i32, fn(&i32, &i32) -> bool> =
            CUtlMap::with_grow_init_less(0, 0, None);
        assert!(!m.has_less_func());
        assert_eq!(m.count(), 0); // счётчики без less работают
        assert!(m.is_valid());
        m.set_less_func(def_less::<i32>);
        assert!(m.has_less_func());
        m.insert(2, 20);
        m.insert(1, 10);
        // второй SetLessFunc: в C Assert(0), функция не меняется
        m.set_less_func(greater);
        m.insert(3, 30);
        assert_eq!(m.keys().copied().collect::<Vec<_>>(), vec![1, 2, 3]);
        assert!(m.is_valid());
    }

    #[test]
    #[should_panic(expected = "less func not set")]
    fn insert_without_less_func_panics() {
        let mut m: CUtlMap<i32, i32, fn(&i32, &i32) -> bool> =
            CUtlMap::with_grow_init_less(0, 0, None);
        let _ = m.insert(1, 10);
    }

    #[test]
    fn ensure_capacity_does_not_change_max_element() {
        let mut m = asc_map();
        m.ensure_capacity(64);
        assert_eq!(m.max_element(), 0);
        assert!(m.capacity() >= 64);
        assert!(m.cub_allocated() > 0);
        let min = 64 * std::mem::size_of::<Option<Node_t<i32, i32>>>() as i32;
        assert!(m.cub_allocated() >= min);
        m.insert(1, 10);
        assert_eq!(m.max_element(), 1);
        assert!(m.is_valid());
    }

    #[test]
    fn iterators_inorder_fast_back_and_proxy() {
        let mut m = asc_map();
        let a = m.insert(30, 300);
        let b = m.insert(10, 100);
        let c = m.insert(20, 200);
        m.remove_at(b); // дырка в слоте 1
        assert_eq!(m.iter_inorder().collect::<Vec<_>>(), vec![c, a]);
        assert_eq!(m.iter_back().collect::<Vec<_>>(), vec![a, c]);
        assert_eq!(m.iter_fast().collect::<Vec<_>>(), vec![a, c]);
        let items: Vec<(i32, i32, i32)> =
            m.iter().map(|(i, k, v)| (i, *k, *v)).collect();
        assert_eq!(items, vec![(c, 20, 200), (a, 30, 300)]);
        let via_ref: Vec<i32> = (&m).into_iter().map(|(_, k, _)| *k).collect();
        assert_eq!(via_ref, vec![20, 30]);
        // ProxyTypeIterateUnordered
        let proxy = m.iterate_unordered();
        assert_eq!(proxy.iterator_next(INVALID_RBTREE_IDX), a);
        assert_eq!(proxy.iterator_next(a), c);
        assert_eq!(proxy.iterator_next(c), INVALID_RBTREE_IDX);
        assert_eq!(proxy.element(c).key, 20);
        assert_eq!(proxy.element(a).elem, 300);
        assert!(m.is_valid());
    }

    #[test]
    fn for_each_inorder_mut_updates_values() {
        let mut m = asc_map();
        m.insert(2, 20);
        m.insert(1, 10);
        m.for_each_inorder_mut(|_i, _k, v| *v += 1);
        assert_eq!(m.get(&1), Some(&11));
        assert_eq!(m.get(&2), Some(&21));
        assert!(m.is_valid());
    }

    #[test]
    fn get_root_is_middle_inorder() {
        let mut m = asc_map();
        assert_eq!(m.get_root(), INVALID_RBTREE_IDX);
        let a = m.insert(10, 100);
        let b = m.insert(20, 200);
        let c = m.insert(30, 300);
        assert_eq!(m.get_root(), b);
        assert_eq!(m.key(a), &10);
        assert_eq!(m.key(c), &30);
    }

    #[test]
    fn mixed_operations_stay_valid() {
        let mut m = asc_map();
        for k in [5, 3, 9, 1, 7, 3, 5] {
            m.insert(k, k * 10);
        }
        assert_eq!(m.count(), 5);
        assert!(m.is_valid());
        assert!(m.remove(&3));
        assert!(m.remove(&5));
        assert_eq!(m.count(), 3);
        assert!(m.is_valid());
        m.insert_with_dupes(7, 70);
        m.insert_with_dupes(7, 71);
        assert_eq!(m.count(), 5);
        assert!(m.is_valid());
        let keys: Vec<i32> = m.keys().copied().collect();
        assert_eq!(keys, vec![1, 7, 7, 7, 9]);
        assert_eq!(m.get(&7), Some(&70)); // первый inorder среди дублей
    }

    #[test]
    fn reinsert_after_key_mutation_finds_slot() {
        // Паттерн C: Key(i) меняется БЕЗ reinsert, затем Reinsert(key, i).
        // Позиция слота ищется структурно, а не бинарным поиском по ключу
        // (массив в этот момент не отсортирован) — иначе потеря слота.
        let mut m = asc_map();
        m.insert(10, 100);
        m.insert(20, 200);
        m.insert(30, 300);
        let i20 = m.find(&20);
        *m.key_mut(i20) = 40; // ещё не в порядке
        m.reinsert(40, i20);
        assert_eq!(m.keys().copied().collect::<Vec<_>>(), vec![10, 30, 40]);
        assert_eq!(m.element(i20), &200);
        assert!(m.is_valid());
    }

    #[test]
    fn navigation_is_structural_after_key_mutation() {
        // NextInorder/PrevInorder в C — по ссылкам дерева: работают даже
        // когда ключ уже сменён, но Reinsert ещё не сделан.
        let mut m = asc_map();
        m.insert(10, 100);
        let i20 = m.insert(20, 200);
        let i30 = m.insert(30, 300);
        *m.key_mut(i20) = 99;
        assert_eq!(m.next_inorder(i20), i30);
        assert_eq!(m.key(m.prev_inorder(i20)), &10);
        m.reinsert(99, i20);
        assert_eq!(m.last_inorder(), i20);
    }

    #[test]
    fn linear_index_mut_and_unordered_mut_proxy() {
        let mut m = asc_map();
        let a = m.insert(5, 50);
        m.insert(4, 40);
        *m.element_by_linear_index_mut(0) = 51;
        assert_eq!(m.element(a), &51);
        assert_eq!(m.element_by_linear_index_checked_mut(7), None);
        {
            let mut proxy = m.iterate_unordered_mut();
            assert_eq!(proxy.iterator_next(INVALID_RBTREE_IDX), a);
            proxy.element_mut(a).elem = 52;
            assert_eq!(proxy.element(a).key, 5);
        }
        assert_eq!(m.element(a), &52);
        assert!(m.is_valid());
    }

    #[test]
    fn randomized_ops_stay_valid() {
        // Детерминированный LCG: смешанные insert/remove/reinsert/remove_all
        // с проверкой инвариантов после каждой операции.
        let mut m = asc_map();
        let mut state: u64 = 0x2545F4914F6CDD1D;
        let mut next = move || {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (state >> 33) as u32
        };
        // Модель: ключ -> значение. Insert заменяет дубль, ключи уникальны
        // (reinsert в занятый ключ предварительно удаляет старое, ветка 7).
        let mut present: std::collections::BTreeMap<i32, i32> = Default::default();
        for step in 0..400 {
            match next() % 10 {
                0..=4 => {
                    let k = (next() % 40) as i32;
                    let v = (next() % 1000) as i32;
                    m.insert(k, v);
                    present.insert(k, v);
                }
                5..=6 => {
                    let k = (next() % 40) as i32;
                    m.remove(&k);
                    present.remove(&k);
                }
                7 => {
                    let k = (next() % 40) as i32;
                    if let Some(&v) = present.get(&k) {
                        let i = m.find(&k);
                        let nk = 100 + (next() % 40) as i32;
                        // Reinsert создаёт дубли; целевой ключ ещё может быть
                        // занят прежним reinsert'ом — удаляем старое, чтобы
                        // модель уникальных ключей не расходилась с картой.
                        m.remove(&nk);
                        present.remove(&nk);
                        m.reinsert(nk, i);
                        present.remove(&k);
                        present.insert(nk, v);
                    }
                }
                8 => {
                    for (k, v) in present.iter() {
                        assert_eq!(m.get(k), Some(v), "step {step} key {k}");
                    }
                    assert_eq!(m.count() as usize, present.len(), "step {step}");
                }
                _ => {
                    if next() % 7 == 0 {
                        m.remove_all();
                        present.clear();
                    }
                }
            }
            assert!(m.is_valid(), "invalid after step {step}");
        }
    }

    #[test]
    fn node_access_and_mutation() {
        let mut m = asc_map();
        let i = m.insert(4, 40);
        assert_eq!(m.node(i), &Node_t { key: 4, elem: 40 });
        m.node_mut(i).elem = 41;
        assert_eq!(m.element(i), &41);
        assert_eq!(m.node_checked(999), None);
        assert_eq!(m.node_checked_mut(-1), None);
        assert!(matches!(m.node_checked(i), Some(n) if n.key == 4));
    }
}
