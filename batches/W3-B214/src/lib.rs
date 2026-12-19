//! Порт `mainui/miniutl/utlhashmap.h` (807 строк) — `CUtlHashMap` в Rust.
//!
//! Standalone: package `w3_b214`, edition 2021, ноль зависимостей.
//!
//! Алгоритм перенесён дословно: бакеты power-of-two, инкрементальный рехаш при
//! росте (`IncrementalRehash`/`RehashNodesInBucket` + биты мигрированных
//! бакетов), узлы-векторы с free-list (кодировка `(-3)-i`), поиск с откатом по
//! старым бакетам (`Find`/`RemoveAt`), вставка в голову списка бакета.
//! Отличия вынужденные (Rust ownership):
//! - `Node_t { m_key, m_elem, m_iNextNode }` -> [`Node`] с `Option<K>`/`Option<T>`:
//!   `None` = unconstructed (между `InsertUnconstructed` и конструкцией elem)
//!   или destructed (free-узел). Доступ `element()`/`key()` на таком индексе —
//!   panic вместо чтения сырой памяти в C.
//! - Шаблоны-функторы `L`/`H` -> дженерики с границами `Fn(&K,&K)->bool` /
//!   `Fn(&K)->u32` (C++ `const operator()`); hash возвращает `u32`, как
//!   `HashFunctor::TargetType` в `generichash.h`.
//! - Перегрузки C++ сведены суффиксами: `Insert(k)`=`insert`,
//!   `Insert(k,v)`=`insert_value`, `InsertOrReplace(k)`=`insert_or_replace`,
//!   `InsertOrReplace(k,v)`=`insert_or_replace_value`,
//!   `FindOrInsert(k)`=`find_or_insert`, `FindOrInsert(k,v)`=`find_or_insert_value`.
//! - `FOR_EACH_HASHMAP` -> [`CUtlHashMap::iter`]/[`CUtlHashMap::iter_mut`]
//!   (тот же порядок: индекс по возрастанию, пропуская невалидные).
//! - `PurgeAndDeleteElements` (`delete` указателей) -> просто `purge()`: в Rust
//!   значения T владеемые, drop при purge эквивалентен.
//! - Переполнение `i32` (удвоения счётчиков бакетов, кодировка free-node) —
//!   `wrapping_*`, как сложившийся результат в C при выключенном UB-check;
//!   удвоение бакетов в `ensure_capacity` при переполнении сатурирует в
//!   `amount` (аллокация такого размера невозможна в любом случае).
//! - Границы в `CBitString` (dedup ниже): `get_bit` вне диапазона = `false`,
//!   `set_bit` расширяет хранилище; в C это Assert/UB. Внутренние пути карты
//!   в диапазон укладываются гардами из оригинала (`Find` останавливается перед
//!   `ModPowerOf2(hash, 0)`), добавлен только достижимый в C лишь как UB гард
//!   `c > 0` в циклах миграции/`RemoveAt`.

use std::fmt;
use std::hash::{Hash, Hasher};

/// dedup: `typedef int IndexType_t` (utlhashmap.h:41).
pub type IndexType = i32;
/// dedup: `IndexType_t` как в C++.
#[allow(non_camel_case_types)]
pub type IndexType_t = IndexType;

/// `CUtlHashMap::InvalidIndex()` (utlhashmap.h:96).
pub const INVALID_INDEX: IndexType = -1;

//-----------------------------------------------------------------------------
// dedup: basetypes::ModPowerOf2 / IsPowerOf2 (нет в дереве miniutl — берутся
// из basetypes движка; семантика ModPowerOf2(hash,0)==hash из комментария
// utlhashmap.h:499: `a & (0-1)`).
//-----------------------------------------------------------------------------

/// dedup: пространство `basetypes` из `basetypes.h` движка.
pub mod basetypes {
    use super::IndexType;

    /// dedup: `ModPowerOf2(a, b) = a & (b - 1)`; при `b == 0` даёт сам hash
    /// (по комментарию в `Find`, utlhashmap.h:499).
    pub fn mod_power_of_2(hash: u32, buckets: IndexType) -> IndexType {
        (hash as IndexType) & buckets.wrapping_sub(1)
    }

    /// dedup: `IsPowerOf2(x)`.
    pub fn is_power_of_2(x: IndexType) -> bool {
        let u = x as u32;
        u != 0 && (u & u.wrapping_sub(1)) == 0
    }
}

/// dedup: свободная обёртка, см. [`basetypes::mod_power_of_2`].
pub fn mod_power_of_2(hash: u32, buckets: IndexType) -> IndexType {
    basetypes::mod_power_of_2(hash, buckets)
}

/// dedup: свободная обёртка, см. [`basetypes::is_power_of_2`].
pub fn is_power_of_2(x: IndexType) -> bool {
    basetypes::is_power_of_2(x)
}

//-----------------------------------------------------------------------------
// dedup: CBitString (bitstring.h) — только Resize/GetBit/SetBit/ClearBit,
// нужные карте. Хранение Vec<bool> вместо int-массива (наблюдаемо то же).
//-----------------------------------------------------------------------------

/// dedup: минимальный `CBitString` (`bitstring.h:210`): `Resize` сохраняет
/// старые биты при росте и обнуляет новые, `Resize(0)` всё сбрасывает.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CBitString {
    bits: Vec<bool>,
}

impl CBitString {
    pub fn new() -> Self {
        Self::default()
    }
    /// `CVariableBitStringBase::Resize(numBits)`.
    pub fn resize(&mut self, num_bits: IndexType) {
        debug_assert!(num_bits >= 0);
        self.bits.resize(num_bits.max(0) as usize, false);
    }
    pub fn size(&self) -> IndexType {
        self.bits.len() as IndexType
    }
    /// `GetBit(bitNum)`. Вне диапазона в C — Assert/UB; здесь `false`.
    pub fn get_bit(&self, bit_num: IndexType) -> bool {
        if bit_num < 0 {
            return false;
        }
        self.bits.get(bit_num as usize).copied().unwrap_or(false)
    }
    /// `SetBit(bitNum)`. Вне диапазона хранилище расширяется (в C — Assert/UB).
    pub fn set_bit(&mut self, bit_num: IndexType) {
        if bit_num < 0 {
            return;
        }
        let i = bit_num as usize;
        if i >= self.bits.len() {
            self.bits.resize(i + 1, false);
        }
        self.bits[i] = true;
    }
    /// `ClearBit(bitNum)`.
    pub fn clear_bit(&mut self, bit_num: IndexType) {
        if bit_num < 0 {
            return;
        }
        if let Some(b) = self.bits.get_mut(bit_num as usize) {
            *b = false;
        }
    }
    /// `IsAllClear()` (упрощённо, без end-mask трюков bitstring.h:458).
    pub fn is_all_clear(&self) -> bool {
        self.bits.iter().all(|&b| !b)
    }
    pub fn swap(&mut self, other: &mut Self) {
        std::mem::swap(&mut self.bits, &mut other.bits);
    }
}

//-----------------------------------------------------------------------------
// dedup: CUtlMemory (utlmemory.h) + CUtlVector (utlvector.h) — минимальные
// версии ровно для двух полей карты: Count()==NumAllocated (слоты),
// Grow(num): at least allocated+num, EnsureCapacity, IsIdxValid, Purge, Swap.
//-----------------------------------------------------------------------------
//
/// dedup: узел карты, `Node_t` (utlhashmap.h:183): `m_key`/`m_elem`/
/// `m_iNextNode`. `None` у key/elem — unconstructed/destructed слот.
#[derive(Debug, Clone)]
pub struct Node<K, T> {
    /// `m_key` — `None`, пока слот не сконструирован / уже разрушен.
    pub key: Option<K>,
    /// `m_elem` — `None` между `InsertUnconstructed` и обёрткой, и у free-узлов.
    pub elem: Option<T>,
    /// `m_iNextNode`: следующий узел бакета, `INVALID_INDEX` в конце,
    /// или кодировка free-list (`FreeNodeIndexToID`), см. [`CUtlHashMap`].
    pub next_node: IndexType,
}

impl<K, T> Node<K, T> {
    /// Пустой (unconstructed) слот аллокации.
    pub fn empty() -> Self {
        Self {
            key: None,
            elem: None,
            next_node: INVALID_INDEX,
        }
    }
}

/// dedup: `CUtlMemory<Node_t>` (utlhashmap.h:191). `count()` — число
/// выделенных слотов (`m_nAllocationCount`), как `CUtlMemoryBase::Count`.
#[derive(Debug, Clone)]
pub struct CUtlMemory<T> {
    slots: Vec<T>,
}

impl<T> Default for CUtlMemory<T> {
    fn default() -> Self {
        Self { slots: Vec::new() }
    }
}

impl<K, T> CUtlMemory<Node<K, T>> {
    pub fn new() -> Self {
        Self::default()
    }
    /// `Count()` == `NumAllocated()`: выделенные слоты, не используемые узлы.
    pub fn count(&self) -> IndexType {
        self.slots.len() as IndexType
    }
    pub fn num_allocated(&self) -> IndexType {
        self.count()
    }
    /// `IsIdxValid(i)`: `0 <= i < NumAllocated`.
    pub fn is_idx_valid(&self, i: IndexType) -> bool {
        i >= 0 && i < self.count()
    }
    /// `EnsureCapacity(num)`: at least `num` слотов.
    pub fn ensure_capacity(&mut self, num: IndexType) {
        if num > self.count() {
            self.slots.resize_with(num as usize, Node::empty);
        }
    }
    /// `Grow(num)`: at least allocated + num слотов (Assert(num>0) в C).
    pub fn grow(&mut self, num: IndexType) {
        debug_assert!(num > 0);
        if num <= 0 {
            return;
        }
        let new_len = (self.count().wrapping_add(num)).max(0) as usize;
        self.slots.resize_with(new_len, Node::empty);
    }
    pub fn element(&self, i: IndexType) -> &Node<K, T> {
        self.slots
            .get(i as usize)
            .unwrap_or_else(|| panic!("CUtlMemory::Element: index {i} out of allocated range"))
    }
    pub fn element_mut(&mut self, i: IndexType) -> &mut Node<K, T> {
        self.slots
            .get_mut(i as usize)
            .unwrap_or_else(|| panic!("CUtlMemory::Element: index {i} out of allocated range"))
    }
    /// `Purge()`: освободить все слоты.
    pub fn purge(&mut self) {
        self.slots.clear();
    }
    /// `Swap`.
    pub fn swap(&mut self, other: &mut Self) {
        std::mem::swap(&mut self.slots, &mut other.slots);
    }
}

/// `HashBucket_t` (utlhashmap.h:174): `m_iNode` — голова списка бакета.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HashBucket {
    /// `m_iNode`, `INVALID_INDEX` = пуст.
    pub i_node: IndexType,
}

impl Default for HashBucket {
    fn default() -> Self {
        Self {
            i_node: INVALID_INDEX,
        }
    }
}

/// dedup: `CUtlVector<HashBucket_t>` (utlhashmap.h:178) — только Count,
/// AddMultipleToTail, Element, Purge, Swap из `utlvector.h`.
#[derive(Debug, Clone, Default)]
pub struct CUtlVector<T> {
    elements: Vec<T>,
}

impl CUtlVector<HashBucket> {
    pub fn new() -> Self {
        Self::default()
    }
    /// `Count()` вектора.
    pub fn count(&self) -> IndexType {
        self.elements.len() as IndexType
    }
    pub fn is_empty(&self) -> bool {
        self.elements.is_empty()
    }
    /// `AddMultipleToTail(num)`: возвращает индекс первого добавленного.
    /// Новые бакеты сразу с `INVALID_INDEX` (в C — default-construct + memset 0xFF
    /// вызывающим, utlhashmap.h:398).
    pub fn add_multiple_to_tail(&mut self, num: IndexType) -> IndexType {
        let first = self.count();
        if num > 0 {
            self.elements.resize(num as usize + first as usize, HashBucket::default());
        }
        first
    }
    pub fn element(&self, i: IndexType) -> &HashBucket {
        &self.elements[i as usize]
    }
    pub fn element_mut(&mut self, i: IndexType) -> &mut HashBucket {
        &mut self.elements[i as usize]
    }
    /// `Purge()`: освободить память.
    pub fn purge(&mut self) {
        self.elements.clear();
    }
    /// `Swap`.
    pub fn swap(&mut self, other: &mut Self) {
        std::mem::swap(&mut self.elements, &mut other.elements);
    }
}

//-----------------------------------------------------------------------------
// CUtlHashMap
//-----------------------------------------------------------------------------

/// Ассоциативный контейнер (utlhashmap.h:35): `K` ключ, `T` элемент,
/// `L` equality-функтор, `H` hash-функтор. Индексы стабильны, вставка может
/// перемещать слоты в памяти вектора (как в C — держать указатели нельзя,
/// только индексы).
pub struct CUtlHashMap<K, T, L, H> {
    /// `m_vecHashBuckets` (utlhashmap.h:178).
    m_vec_hash_buckets: CUtlVector<HashBucket>,
    /// `m_bitsMigratedBuckets` (utlhashmap.h:180).
    m_bits_migrated_buckets: CBitString,
    /// `m_memNodes` (utlhashmap.h:191).
    m_mem_nodes: CUtlMemory<Node<K, T>>,
    /// `m_iNodeFreeListHead` (utlhashmap.h:192).
    m_i_node_free_list_head: IndexType,
    /// `m_cElements` (utlhashmap.h:216).
    m_c_elements: IndexType,
    /// `m_nMaxElement` (utlhashmap.h:217): high-water mark индексов узлов.
    m_n_max_element: IndexType,
    /// `m_nMinRehashedBucket` (utlhashmap.h:218).
    m_n_min_rehashed_bucket: IndexType,
    /// `m_nMaxRehashedBucket` (utlhashmap.h:218).
    m_n_max_rehashed_bucket: IndexType,
    /// `m_EqualityFunc` (utlhashmap.h:219). В [`Self::swap`] НЕ свапается (как в C).
    m_equality_func: L,
    /// `m_HashFunc` (utlhashmap.h:220). В [`Self::swap`] НЕ свапается (как в C).
    m_hash_func: H,
}

impl<K, T, L, H> CUtlHashMap<K, T, L, H>
where
    L: Fn(&K, &K) -> bool,
    H: Fn(&K) -> u32,
{
    /// `CUtlHashMap::InvalidIndex()` (utlhashmap.h:96).
    pub const INVALID_INDEX: IndexType = -1;

    /// `InvalidIndex()` (utlhashmap.h:96).
    pub fn invalid_index() -> IndexType {
        INVALID_INDEX
    }

    /// Ctor по умолчанию (utlhashmap.h:45): пустая карта, бакетов нет.
    pub fn new(equality_func: L, hash_func: H) -> Self {
        Self {
            m_vec_hash_buckets: CUtlVector::new(),
            m_bits_migrated_buckets: CBitString::new(),
            m_mem_nodes: CUtlMemory::new(),
            m_i_node_free_list_head: INVALID_INDEX,
            m_c_elements: 0,
            m_n_max_element: 0,
            m_n_min_rehashed_bucket: INVALID_INDEX,
            m_n_max_rehashed_bucket: INVALID_INDEX,
            m_equality_func: equality_func,
            m_hash_func: hash_func,
        }
    }

    /// Ctor с ожидаемым размером (utlhashmap.h:54): затем `EnsureCapacity`.
    pub fn with_capacity(c_elements_expected: IndexType, equality_func: L, hash_func: H) -> Self {
        let mut map = Self::new(equality_func, hash_func);
        map.ensure_capacity(c_elements_expected);
        map
    }

    /// Функтор равенства (`m_EqualityFunc`, protected в C — здесь геттер).
    pub fn equality_func(&self) -> &L {
        &self.m_equality_func
    }
    /// Функтор хеша (`m_HashFunc`, protected в C — здесь геттер).
    pub fn hash_func(&self) -> &H {
        &self.m_hash_func
    }

    // --- элементы по индексу (utlhashmap.h:79-84) ---

    /// `Element(i)` / `operator[](i)`: элемент узла `i`.
    /// Паника на невалидном/unconstructed индексе (в C — UB/Assert).
    pub fn element(&self, i: IndexType) -> &T {
        self.m_mem_nodes
            .element(i)
            .elem
            .as_ref()
            .unwrap_or_else(|| panic!("CUtlHashMap::Element: index {i} has no constructed element"))
    }
    /// `Element(i)` мутабельно.
    pub fn element_mut(&mut self, i: IndexType) -> &mut T {
        self.m_mem_nodes
            .element_mut(i)
            .elem
            .as_mut()
            .unwrap_or_else(|| panic!("CUtlHashMap::Element: index {i} has no constructed element"))
    }
    /// `Key(i)`.
    pub fn key(&self, i: IndexType) -> &K {
        self.m_mem_nodes
            .element(i)
            .key
            .as_ref()
            .unwrap_or_else(|| panic!("CUtlHashMap::Key: index {i} has no constructed key"))
    }
    /// `Key(i)` мутабельно.
    pub fn key_mut(&mut self, i: IndexType) -> &mut K {
        self.m_mem_nodes
            .element_mut(i)
            .key
            .as_mut()
            .unwrap_or_else(|| panic!("CUtlHashMap::Key: index {i} has no constructed key"))
    }

    /// `Count()` (utlhashmap.h:87).
    pub fn count(&self) -> IndexType {
        self.m_c_elements
    }
    /// `MaxElement()` (utlhashmap.h:90): high-water mark, не число элементов.
    pub fn max_element(&self) -> IndexType {
        self.m_n_max_element
    }
    /// Число бакетов (`m_vecHashBuckets.Count()`, protected в C;
    /// добавлен для диагностики/тестов).
    pub fn bucket_count(&self) -> IndexType {
        self.m_vec_hash_buckets.count()
    }
    /// `IsValidIndex(i)` (utlhashmap.h:93): узел существует и сконструирован
    /// (не в free-list).
    pub fn is_valid_index(&self, i: IndexType) -> bool {
        i >= 0
            && i < self.m_n_max_element
            && !Self::is_free_node_id(self.m_mem_nodes.element(i).next_node)
    }

    // --- кодировка free-list (utlhashmap.h:162-164) ---

    fn free_node_id_to_index(i: IndexType) -> IndexType {
        (0i32).wrapping_sub(i).wrapping_sub(3)
    }
    fn free_node_index_to_id(i: IndexType) -> IndexType {
        (-3i32).wrapping_sub(i)
    }
    fn is_free_node_id(i: IndexType) -> bool {
        i < INVALID_INDEX
    }

    // --- вставки (utlhashmap.h:98-111, 229-374) ---

    /// `Insert(key)` -> `InsertOrReplace(key)` (utlhashmap.h:99).
    pub fn insert(&mut self, key: &K) -> IndexType
    where
        K: Clone,
        T: Default,
    {
        self.insert_or_replace(key)
    }

    /// `Insert(key, insert)` -> `InsertOrReplace(key, insert)` (utlhashmap.h:100):
    /// на дубликате заменяет элемент.
    pub fn insert_value(&mut self, key: &K, insert: &T) -> IndexType
    where
        K: Clone,
        T: Clone,
    {
        self.insert_or_replace_value(key, insert)
    }

    /// `FindOrInsert(key)` (utlhashmap.h:298): default-элемент при вставке,
    /// без изменений если ключ уже есть.
    pub fn find_or_insert(&mut self, key: &K) -> IndexType
    where
        K: Clone,
        T: Default,
    {
        let mut existing = INVALID_INDEX;
        let inserted = self.insert_unconstructed(key, &mut existing, false);
        if inserted != INVALID_INDEX {
            self.m_mem_nodes.element_mut(inserted).elem = Some(T::default());
            return inserted;
        }
        existing
    }

    /// `FindOrInsert(key, insert)` (utlhashmap.h:315): без изменений если уже есть.
    pub fn find_or_insert_value(&mut self, key: &K, insert: &T) -> IndexType
    where
        K: Clone,
        T: Clone,
    {
        let mut existing = INVALID_INDEX;
        let inserted = self.insert_unconstructed(key, &mut existing, false);
        if inserted != INVALID_INDEX {
            self.m_mem_nodes.element_mut(inserted).elem = Some(insert.clone());
            return inserted;
        }
        existing
    }

    /// `InsertOrReplace(key)` (utlhashmap.h:332). ВНИМАНИЕ: как и в C, при
    /// существующем ключе элемент НЕ заменяется (default-конструирование
    /// только у нового узла) — по факту совпадает с [`Self::find_or_insert`];
    /// заменяет только двухаргументная версия ниже (utlhashmap.h:358).
    pub fn insert_or_replace(&mut self, key: &K) -> IndexType
    where
        K: Clone,
        T: Default,
    {
        let mut existing = INVALID_INDEX;
        let inserted = self.insert_unconstructed(key, &mut existing, false);
        if inserted != INVALID_INDEX {
            self.m_mem_nodes.element_mut(inserted).elem = Some(T::default());
            return inserted;
        }
        existing
    }

    /// `InsertOrReplace(key, insert)` (utlhashmap.h:349): на дубликате
    /// присваивает `m_elem = insert`.
    pub fn insert_or_replace_value(&mut self, key: &K, insert: &T) -> IndexType
    where
        K: Clone,
        T: Clone,
    {
        let mut existing = INVALID_INDEX;
        let inserted = self.insert_unconstructed(key, &mut existing, false);
        if inserted != INVALID_INDEX {
            self.m_mem_nodes.element_mut(inserted).elem = Some(insert.clone());
            return inserted;
        }
        self.m_mem_nodes.element_mut(existing).elem = Some(insert.clone());
        existing
    }

    /// `InsertWithDupes(key, insert)` (utlhashmap.h:366): всегда новый узел,
    /// в голову списка бакета — `Find` потом вернёт самый свежий дубликат.
    pub fn insert_with_dupes(&mut self, key: &K, insert: &T) -> IndexType
    where
        K: Clone,
        T: Clone,
    {
        let mut dummy_existing = INVALID_INDEX;
        let inserted = self.insert_unconstructed(key, &mut dummy_existing, true);
        if inserted != INVALID_INDEX {
            self.m_mem_nodes.element_mut(inserted).elem = Some(insert.clone());
        }
        inserted
    }

    /// `InsertUnconstructed` (utlhashmap.h:229, protected в C). `existing`
    /// всегда пишется (в C — только если указатель не null; вызывающие внутри
    /// карты, кроме `InsertWithDupes`, передают свой локальный).
    fn insert_unconstructed(
        &mut self,
        key: &K,
        existing: &mut IndexType,
        allow_dupes: bool,
    ) -> IndexType
    where
        K: Clone,
    {
        // make sure we have room in the hash table
        if self.m_c_elements >= self.m_vec_hash_buckets.count() {
            let want = (self.m_vec_hash_buckets.count().wrapping_mul(2)).max(16);
            self.ensure_capacity(want);
        }
        if self.m_c_elements >= self.m_mem_nodes.count() {
            let grow_by = self.m_mem_nodes.count().wrapping_mul(2);
            self.m_mem_nodes.grow(grow_by);
        }

        // rehash incrementally
        self.incremental_rehash();

        // hash the item
        let hash = (self.m_hash_func)(key);

        // migrate data forward, if necessary
        let mut c_buckets_to_mod_against = self.m_vec_hash_buckets.count() >> 1;
        let mut i_bucket = basetypes::mod_power_of_2(hash, c_buckets_to_mod_against);
        debug_assert!(self.m_n_min_rehashed_bucket > 0); // IncrementalRehash предотвращает
        while i_bucket >= self.m_n_min_rehashed_bucket
            && c_buckets_to_mod_against > 0
            && !self.m_bits_migrated_buckets.get_bit(i_bucket)
        {
            self.rehash_nodes_in_bucket(i_bucket);
            c_buckets_to_mod_against >>= 1;
            i_bucket = basetypes::mod_power_of_2(hash, c_buckets_to_mod_against);
        }

        // return existing node without insert, if duplicates are not permitted
        if !allow_dupes && self.m_c_elements != 0 {
            let i_bucket2 =
                basetypes::mod_power_of_2(hash, self.m_vec_hash_buckets.count());
            let i_node = self.find_in_bucket(i_bucket2, key);
            *existing = i_node;
            if i_node != INVALID_INDEX {
                return INVALID_INDEX;
            }
        }

        // make an item (m_elem намеренно unconstructed)
        let i_new_node = self.alloc_node();
        self.m_mem_nodes.element_mut(i_new_node).next_node = INVALID_INDEX;
        self.m_mem_nodes.element_mut(i_new_node).key = Some(key.clone());

        let i_bucket = basetypes::mod_power_of_2(hash, self.m_vec_hash_buckets.count());
        self.link_node_into_bucket(i_bucket, i_new_node);

        *existing = INVALID_INDEX;
        i_new_node
    }

    // --- поиск (utlhashmap.h:113-133, 481-584) ---

    /// `Find(key)` (utlhashmap.h:482): текущий бакет, затем откат по старым
    /// (ещё не мигрированным) бакетам с `ModPowerOf2(hash, count/2^k)`.
    pub fn find(&self, key: &K) -> IndexType {
        if self.m_c_elements == 0 {
            return INVALID_INDEX;
        }
        let hash = (self.m_hash_func)(key);
        let mut c_buckets_to_mod_against = self.m_vec_hash_buckets.count();
        let i_bucket = basetypes::mod_power_of_2(hash, c_buckets_to_mod_against);
        let i_node = self.find_in_bucket(i_bucket, key);
        if i_node != INVALID_INDEX {
            return i_node;
        }
        // stop before calling ModPowerOf2(hash, 0) (utlhashmap.h:499)
        let c_min_buckets_to_mod_against = 1.max(self.m_n_min_rehashed_bucket);
        c_buckets_to_mod_against >>= 1;
        while c_buckets_to_mod_against >= c_min_buckets_to_mod_against {
            let i_bucket = basetypes::mod_power_of_2(hash, c_buckets_to_mod_against);
            if !self.m_bits_migrated_buckets.get_bit(i_bucket) {
                let i_node2 = self.find_in_bucket(i_bucket, key);
                if i_node2 != INVALID_INDEX {
                    return i_node2;
                }
            }
            c_buckets_to_mod_against >>= 1;
        }
        INVALID_INDEX
    }

    /// `FindExact(key, elem)` (utlhashmap.h:526): точное совпадение ключ+значение
    /// среди дубликатов. Требуется `T: PartialEq` (`elem == m_elem` в C).
    pub fn find_exact(&self, key: &K, elem: &T) -> IndexType
    where
        T: PartialEq,
    {
        let mut i_node = self.find(key);
        while i_node != INVALID_INDEX {
            if elem == self.element(i_node) {
                return i_node;
            }
            i_node = self.next_same_key(i_node);
        }
        INVALID_INDEX
    }

    /// `NextSameKey(i)` (utlhashmap.h:543): следующий с тем же ключом после `i`
    /// по списку его бакета m_iNextNode-цепочки.
    pub fn next_same_key(&self, i: IndexType) -> IndexType {
        if self.m_mem_nodes.is_idx_valid(i) {
            let Some(key) = self.m_mem_nodes.element(i).key.as_ref() else {
                return INVALID_INDEX;
            };
            let mut i_node = self.m_mem_nodes.element(i).next_node;
            debug_assert!(i_node < self.m_n_max_element);
            while i_node != INVALID_INDEX {
                if let Some(other) = self.m_mem_nodes.element(i_node).key.as_ref() {
                    // equality check: порядок аргументов как в C (исходный ключ, узел)
                    if (self.m_equality_func)(key, other) {
                        return i_node;
                    }
                }
                i_node = self.m_mem_nodes.element(i_node).next_node;
            }
        }
        INVALID_INDEX
    }

    /// `HasElement(key)` (utlhashmap.h:123).
    pub fn has_element(&self, key: &K) -> bool {
        self.find(key) != INVALID_INDEX
    }

    /// `FindElement(key, defaultValue)` (utlhashmap.h:127).
    pub fn find_element<'a>(&'a self, key: &K, default_value: &'a T) -> &'a T {
        let i = self.find(key);
        if i == INVALID_INDEX {
            return default_value;
        }
        self.element(i)
    }

    /// `FindInBucket` (utlhashmap.h:567).
    fn find_in_bucket(&self, i_bucket: IndexType, key: &K) -> IndexType {
        let mut i_node = self.m_vec_hash_buckets.element(i_bucket).i_node;
        if i_node != INVALID_INDEX {
            debug_assert!(i_node < self.m_n_max_element);
            while i_node != INVALID_INDEX {
                if let Some(node_key) = self.m_mem_nodes.element(i_node).key.as_ref() {
                    // equality check: (искомый, узел) как в C
                    if (self.m_equality_func)(key, node_key) {
                        return i_node;
                    }
                }
                i_node = self.m_mem_nodes.element(i_node).next_node;
            }
        }
        INVALID_INDEX
    }

    // --- ёмкость / рехаш (utlhashmap.h:125, 380-416, 759-788) ---

    /// `EnsureCapacity(amount)` (utlhashmap.h:381): слоты узлов + бакеты до
    /// следующего power-of-two >= amount (минимум 16), сброс диапазона рехаша.
    pub fn ensure_capacity(&mut self, amount: IndexType) {
        self.m_mem_nodes.ensure_capacity(amount);
        if amount <= self.m_vec_hash_buckets.count() {
            return;
        }
        let mut c_buckets_needed = 16.max(self.m_vec_hash_buckets.count());
        while c_buckets_needed < amount {
            match c_buckets_needed.checked_mul(2) {
                Some(v) => c_buckets_needed = v,
                None => {
                    // переполнение i32 в C — UB; сатурируем в amount
                    c_buckets_needed = amount;
                    break;
                }
            }
        }
        let grow = c_buckets_needed - self.m_vec_hash_buckets.count();
        let i_first = self.m_vec_hash_buckets.add_multiple_to_tail(grow);
        // новые бакеты уже INVALID_INDEX (в C — memset 0xFF, utlhashmap.h:398)
        debug_assert!(basetypes::is_power_of_2(self.m_vec_hash_buckets.count()));
        self.m_n_min_rehashed_bucket = 0;
        self.m_n_max_rehashed_bucket = i_first;
        if self.m_c_elements > 0 {
            self.m_bits_migrated_buckets.resize(0);
            self.m_bits_migrated_buckets.resize(self.m_vec_hash_buckets.count());
        } else {
            // no elements - no rehashing
            self.m_n_min_rehashed_bucket = self.m_vec_hash_buckets.count();
        }
    }

    /// `IncrementalRehash()` (utlhashmap.h:759): один непустой бакет за вызов.
    fn incremental_rehash(&mut self) {
        if self.m_n_min_rehashed_bucket < self.m_n_max_rehashed_bucket {
            while self.m_n_min_rehashed_bucket < self.m_n_max_rehashed_bucket {
                let b = self.m_n_min_rehashed_bucket;
                if self.m_vec_hash_buckets.element(b).i_node != INVALID_INDEX
                    && !self.m_bits_migrated_buckets.get_bit(b)
                {
                    self.rehash_nodes_in_bucket(b);
                    self.m_n_min_rehashed_bucket = self.m_n_min_rehashed_bucket.wrapping_add(1);
                    break;
                }
                self.m_n_min_rehashed_bucket = self.m_n_min_rehashed_bucket.wrapping_add(1);
            }
            if self.m_n_min_rehashed_bucket >= self.m_n_max_rehashed_bucket {
                self.m_n_min_rehashed_bucket = self.m_vec_hash_buckets.count();
                self.m_n_max_rehashed_bucket = INVALID_INDEX;
                self.m_bits_migrated_buckets.resize(0);
            }
        }
    }

    /// `RehashNodesInBucket(iBucketSrc)` (utlhashmap.h:445).
    fn rehash_nodes_in_bucket(&mut self, i_bucket_src: IndexType) {
        self.m_bits_migrated_buckets.set_bit(i_bucket_src);
        let mut i_node = self.m_vec_hash_buckets.element(i_bucket_src).i_node;
        while i_node != INVALID_INDEX {
            let i_node_next = self.m_mem_nodes.element(i_node).next_node;
            debug_assert!(i_node_next != i_node);
            let hash = (self.m_hash_func)(
                self.m_mem_nodes
                    .element(i_node)
                    .key
                    .as_ref()
                    .unwrap_or_else(|| panic!("CUtlHashMap: unconstructed key in bucket rehash")),
            );
            let i_bucket_dest =
                basetypes::mod_power_of_2(hash, self.m_vec_hash_buckets.count());
            if i_bucket_dest != i_bucket_src {
                self.unlink_node_from_bucket(i_bucket_src, i_node);
                self.link_node_into_bucket(i_bucket_dest, i_node);
            }
            i_node = i_node_next;
        }
    }

    // --- узлы/бакеты (utlhashmap.h:423-438, 591-628) ---

    /// `AllocNode()` (utlhashmap.h:423): новый индекс или из free-list.
    fn alloc_node(&mut self) -> IndexType {
        if self.m_c_elements == self.m_n_max_element {
            self.m_c_elements = self.m_c_elements.wrapping_add(1);
            let i = self.m_n_max_element;
            self.m_n_max_element = self.m_n_max_element.wrapping_add(1);
            return i;
        }
        debug_assert!(self.m_i_node_free_list_head != INVALID_INDEX);
        let i_new_node = self.m_i_node_free_list_head;
        self.m_i_node_free_list_head =
            Self::free_node_id_to_index(self.m_mem_nodes.element(i_new_node).next_node);
        self.m_c_elements = self.m_c_elements.wrapping_add(1);
        i_new_node
    }

    /// `LinkNodeIntoBucket` (utlhashmap.h:591): в голову списка.
    fn link_node_into_bucket(&mut self, i_bucket: IndexType, i_new_node: IndexType) {
        self.m_mem_nodes.element_mut(i_new_node).next_node =
            self.m_vec_hash_buckets.element(i_bucket).i_node;
        self.m_vec_hash_buckets.element_mut(i_bucket).i_node = i_new_node;
    }

    /// `UnlinkNodeFromBucket` (utlhashmap.h:603).
    fn unlink_node_from_bucket(&mut self, i_bucket: IndexType, i_node_to_unlink: IndexType) {
        let i_node_next = self.m_mem_nodes.element(i_node_to_unlink).next_node;
        let mut i_node = self.m_vec_hash_buckets.element(i_bucket).i_node;
        if i_node == i_node_to_unlink {
            self.m_vec_hash_buckets.element_mut(i_bucket).i_node = i_node_next;
            return;
        }
        while i_node != INVALID_INDEX {
            if self.m_mem_nodes.element(i_node).next_node == i_node_to_unlink {
                self.m_mem_nodes.element_mut(i_node).next_node = i_node_next;
                return;
            }
            i_node = self.m_mem_nodes.element(i_node).next_node;
        }
        debug_assert!(false, "CUtlHashMap: node not found in bucket to unlink");
    }

    // --- удаление (utlhashmap.h:135-148, 634-752) ---

    /// `RemoveAt(i)` (utlhashmap.h:635). Невалидный индекс: в C Assert+return;
    /// здесь `debug_assert` + return.
    pub fn remove_at(&mut self, i: IndexType) {
        if !self.is_valid_index(i) {
            debug_assert!(false, "CUtlHashMap::RemoveAt: invalid index {i}");
            return;
        }
        let hash = (self.m_hash_func)(
            self.m_mem_nodes
                .element(i)
                .key
                .as_ref()
                .unwrap_or_else(|| panic!("CUtlHashMap::RemoveAt: unconstructed key")),
        );
        let mut c_buckets_to_mod_against = self.m_vec_hash_buckets.count();
        let i_bucket = basetypes::mod_power_of_2(hash, c_buckets_to_mod_against);
        if self.remove_node_from_bucket(i_bucket, i) {
            return;
        }
        // wasn't found; look in older buckets (гард c>0 добавлен: при
        // m_nMinRehashedBucket==0 цикл в C дошёл бы до ModPowerOf2(hash,0))
        c_buckets_to_mod_against >>= 1;
        while c_buckets_to_mod_against >= self.m_n_min_rehashed_bucket
            && c_buckets_to_mod_against > 0
        {
            let i_bucket = basetypes::mod_power_of_2(hash, c_buckets_to_mod_against);
            if !self.m_bits_migrated_buckets.get_bit(i_bucket)
                && self.remove_node_from_bucket(i_bucket, i)
            {
                return;
            }
            c_buckets_to_mod_against >>= 1;
        }
        debug_assert!(false, "CUtlHashMap::RemoveAt: node not found in any bucket");
    }

    /// `RemoveNodeFromBucket` (utlhashmap.h:674): unlink, Destruct key/elem
    /// (здесь — `= None`, drop), в free-list, count--.
    fn remove_node_from_bucket(&mut self, i_bucket: IndexType, i_node_to_remove: IndexType) -> bool {
        let mut i_node = self.m_vec_hash_buckets.element(i_bucket).i_node;
        while i_node != INVALID_INDEX {
            if i_node_to_remove == i_node {
                self.unlink_node_from_bucket(i_bucket, i_node_to_remove);
                self.m_mem_nodes.element_mut(i_node).key = None;
                self.m_mem_nodes.element_mut(i_node).elem = None;
                let free_id = Self::free_node_index_to_id(self.m_i_node_free_list_head);
                self.m_mem_nodes.element_mut(i_node).next_node = free_id;
                self.m_i_node_free_list_head = i_node;
                self.m_c_elements = self.m_c_elements.wrapping_sub(1);
                if self.m_c_elements == 0 {
                    self.m_n_min_rehashed_bucket = self.m_vec_hash_buckets.count();
                }
                return true;
            }
            i_node = self.m_mem_nodes.element(i_node).next_node;
        }
        false
    }

    /// `Remove(key)` (utlhashmap.h:136): первый совпавший по `Find`.
    pub fn remove(&mut self, key: &K) -> bool {
        let i_map = self.find(key);
        if i_map != INVALID_INDEX {
            self.remove_at(i_map);
            return true;
        }
        false
    }

    /// `RemoveAll()` (utlhashmap.h:708): destruct всех, слоты/бакеты остаются,
    /// но при пустой карте (count==0) в C — полный no-op (сбросы только внутри if).
    pub fn remove_all(&mut self) {
        if self.m_c_elements > 0 {
            let mut i = 0;
            while i < self.m_n_max_element {
                if self.is_valid_index(i) {
                    self.m_mem_nodes.element_mut(i).key = None;
                    self.m_mem_nodes.element_mut(i).elem = None;
                }
                i = i.wrapping_add(1);
            }
            self.m_c_elements = 0;
            self.m_n_max_element = 0;
            self.m_i_node_free_list_head = INVALID_INDEX;
            self.m_n_min_rehashed_bucket = self.m_vec_hash_buckets.count();
            self.m_n_max_rehashed_bucket = INVALID_INDEX;
            self.m_bits_migrated_buckets.resize(0);
            for b in 0..self.m_vec_hash_buckets.count() {
                self.m_vec_hash_buckets.element_mut(b).i_node = INVALID_INDEX;
            }
        }
    }

    /// `Purge()` (utlhashmap.h:733): destruct всех + освободить бакеты и узлы.
    pub fn purge(&mut self) {
        if self.m_c_elements > 0 {
            let mut i = 0;
            while i < self.m_n_max_element {
                if self.is_valid_index(i) {
                    self.m_mem_nodes.element_mut(i).key = None;
                    self.m_mem_nodes.element_mut(i).elem = None;
                }
                i = i.wrapping_add(1);
            }
        }
        self.m_c_elements = 0;
        self.m_n_max_element = 0;
        self.m_i_node_free_list_head = INVALID_INDEX;
        self.m_n_min_rehashed_bucket = INVALID_INDEX;
        self.m_n_max_rehashed_bucket = INVALID_INDEX;
        self.m_bits_migrated_buckets.resize(0);
        self.m_vec_hash_buckets.purge();
        self.m_mem_nodes.purge();
    }

    /// `PurgeAndDeleteElements()` (utlhashmap.h:150): в C `delete` каждого
    /// элемента-указателя + `Purge`. В Rust T владеемый — drop в `purge`
    /// эквивалентен (для `Box<U>` освободит и pointee).
    pub fn purge_and_delete_elements(&mut self) {
        self.purge();
    }

    /// `Swap(that)` (utlhashmap.h:795): свапает всё, КРОМЕ функторов
    /// (в C предп.), — как в оригинале.
    pub fn swap(&mut self, that: &mut Self) {
        self.m_vec_hash_buckets.swap(&mut that.m_vec_hash_buckets);
        self.m_bits_migrated_buckets
            .swap(&mut that.m_bits_migrated_buckets);
        self.m_mem_nodes.swap(&mut that.m_mem_nodes);
        std::mem::swap(
            &mut self.m_i_node_free_list_head,
            &mut that.m_i_node_free_list_head,
        );
        std::mem::swap(&mut self.m_c_elements, &mut that.m_c_elements);
        std::mem::swap(&mut self.m_n_max_element, &mut that.m_n_max_element);
        std::mem::swap(
            &mut self.m_n_min_rehashed_bucket,
            &mut that.m_n_min_rehashed_bucket,
        );
        std::mem::swap(
            &mut self.m_n_max_rehashed_bucket,
            &mut that.m_n_max_rehashed_bucket,
        );
    }

    /// `CopyFullHashMap(target)` (utlhashmap.h:69): `target.RemoveAll()`, затем
    /// `Insert` каждой пары в индексном порядке. Клоны заранее: итерация по
    /// `self` под `&mut target` в Rust иначе не собирается; при `target is self`
    /// в C получается пустая карта (RemoveAll до итерации) — сохранено явно.
    pub fn copy_full_hash_map(&self, target: &mut Self)
    where
        K: Clone,
        T: Clone,
    {
        if std::ptr::eq(self as *const Self, target as *const Self) {
            target.remove_all();
            return;
        }
        let entries: Vec<(K, T)> = self
            .iter()
            .map(|(_, k, v)| (k.clone(), v.clone()))
            .collect();
        target.remove_all();
        for (k, v) in &entries {
            target.insert_value(k, v);
        }
    }

    // --- итерация: FOR_EACH_HASHMAP (utlhashmap.h:18), IterateKeyElemProxyAlias ---

    /// `IterateKeyElemProxyAlias::IteratorNext` (utlhashmap.h:210):
    /// следующий валидный индекс строго после `i`, или -1.
    pub fn iterator_next(&self, i: IndexType) -> IndexType {
        let mut i = i.wrapping_add(1);
        while i < self.m_n_max_element {
            if self.is_valid_index(i) {
                return i;
            }
            i = i.wrapping_add(1);
        }
        INVALID_INDEX
    }

    /// Прокси-алиас в духе `IterateKeyElemProxyAlias` (utlhashmap.h:196).
    pub fn proxy_alias(&self) -> IterateKeyElemProxyAlias<'_, K, T, L, H> {
        IterateKeyElemProxyAlias::new(self)
    }

    /// Эквивалент `FOR_EACH_HASHMAP`: `(index, &key, &elem)` по возрастанию
    /// индекса, невалидные пропущены.
    pub fn iter(&self) -> HashMapIter<'_, K, T, L, H> {
        HashMapIter {
            map: self,
            cursor: 0,
        }
    }
    /// Мутабельный эквивалент `FOR_EACH_HASHMAP`.
    pub fn iter_mut(&mut self) -> HashMapIterMut<'_, K, T> {
        let max = self.m_n_max_element.max(0) as usize;
        HashMapIterMut {
            nodes: &mut self.m_mem_nodes.slots[..max],
            cursor: 0,
        }
    }
    /// Ключи в индексном порядке (пропуская невалидные).
    pub fn keys(&self) -> impl Iterator<Item = &K> + '_ {
        self.iter().map(|(_, k, _)| k)
    }
    /// Элементы в индексном порядке (пропуская невалидные).
    pub fn elems(&self) -> impl Iterator<Item = &T> + '_ {
        self.iter().map(|(_, _, v)| v)
    }
}

impl<K, T, L, H> Default for CUtlHashMap<K, T, L, H>
where
    L: Fn(&K, &K) -> bool + Default,
    H: Fn(&K) -> u32 + Default,
{
    fn default() -> Self {
        Self::new(L::default(), H::default())
    }
}

impl<K: fmt::Debug, T: fmt::Debug, L: fmt::Debug, H: fmt::Debug> fmt::Debug
    for CUtlHashMap<K, T, L, H>
where
    L: Fn(&K, &K) -> bool,
    H: Fn(&K) -> u32,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let entries: Vec<(IndexType, &K, &T)> = self.iter().collect();
        f.debug_struct("CUtlHashMap")
            .field("count", &self.m_c_elements)
            .field("max_element", &self.m_n_max_element)
            .field("bucket_count", &self.m_vec_hash_buckets.count())
            .field("entries", &entries)
            .finish()
    }
}

/// `operator[](i)` (utlhashmap.h:81): элемент по индексу.
impl<K, T, L, H> std::ops::Index<IndexType> for CUtlHashMap<K, T, L, H> {
    type Output = T;
    fn index(&self, i: IndexType) -> &T {
        self.m_mem_nodes
            .element(i)
            .elem
            .as_ref()
            .unwrap_or_else(|| panic!("CUtlHashMap::operator[]: index {i} has no constructed element"))
    }
}
/// `operator[](i)` мутабельно.
impl<K, T, L, H> std::ops::IndexMut<IndexType> for CUtlHashMap<K, T, L, H> {
    fn index_mut(&mut self, i: IndexType) -> &mut T {
        self.m_mem_nodes
            .element_mut(i)
            .elem
            .as_mut()
            .unwrap_or_else(|| panic!("CUtlHashMap::operator[]: index {i} has no constructed element"))
    }
}

//-----------------------------------------------------------------------------
// IterateKeyElemProxyAlias (utlhashmap.h:196-213)
//-----------------------------------------------------------------------------

/// Вид узла для прокси (в C — `IteratorNode_t { K key; T elem; }`,
/// алиасится reinterpret_cast'ом на `Node_t`; здесь — ссылки, layout-free).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IteratorNode<'a, K, T> {
    /// `key` из `IteratorNode_t`.
    pub key: &'a K,
    /// `elem` из `IteratorNode_t`.
    pub elem: &'a T,
}

/// `IterateKeyElemProxyAlias` (utlhashmap.h:196): прокси к узлам карты.
pub struct IterateKeyElemProxyAlias<'a, K, T, L, H> {
    map: &'a CUtlHashMap<K, T, L, H>,
}

impl<'a, K, T, L, H> IterateKeyElemProxyAlias<'a, K, T, L, H>
where
    L: Fn(&K, &K) -> bool,
    H: Fn(&K) -> u32,
{
    pub fn new(map: &'a CUtlHashMap<K, T, L, H>) -> Self {
        Self { map }
    }
    /// `Element(i)` прокси: `(key, elem)` узла.
    pub fn element(&self, i: IndexType) -> IteratorNode<'a, K, T> {
        IteratorNode {
            key: self.map.key(i),
            elem: self.map.element(i),
        }
    }
    /// `IteratorNext(i)` (utlhashmap.h:210).
    pub fn iterator_next(&self, i: IndexType) -> IndexType {
        self.map.iterator_next(i)
    }
}

/// Итератор `FOR_EACH_HASHMAP` (utlhashmap.h:18): индекс по возрастанию.
pub struct HashMapIter<'a, K, T, L, H> {
    map: &'a CUtlHashMap<K, T, L, H>,
    cursor: IndexType,
}

impl<'a, K, T, L, H> Iterator for HashMapIter<'a, K, T, L, H>
where
    L: Fn(&K, &K) -> bool,
    H: Fn(&K) -> u32,
{
    type Item = (IndexType, &'a K, &'a T);
    fn next(&mut self) -> Option<Self::Item> {
        while self.cursor < self.map.m_n_max_element {
            let i = self.cursor;
            self.cursor = self.cursor.wrapping_add(1);
            if self.map.is_valid_index(i) {
                return Some((i, self.map.key(i), self.map.element(i)));
            }
        }
        None
    }
}

/// Мутабельный итератор `FOR_EACH_HASHMAP`. Внутренне — остаток среза слотов
/// (обрезан до `max_element` при создании), потребляемый `split_first_mut`:
/// это единственный safe-способ отдать `(&'a mut K, &'a mut T)` из `next(&mut self)`.
pub struct HashMapIterMut<'a, K, T> {
    nodes: &'a mut [Node<K, T>],
    cursor: IndexType,
}

impl<'a, K, T> Iterator for HashMapIterMut<'a, K, T> {
    type Item = (IndexType, &'a mut K, &'a mut T);
    fn next(&mut self) -> Option<Self::Item> {
        loop {
            let (node, rest) = std::mem::take(&mut self.nodes).split_first_mut()?;
            self.nodes = rest;
            let idx = self.cursor;
            self.cursor = self.cursor.wrapping_add(1);
            if node.next_node >= INVALID_INDEX {
                let key = node
                    .key
                    .as_mut()
                    .unwrap_or_else(|| panic!("CUtlHashMap iter_mut: unconstructed key at {idx}"));
                let elem = node
                    .elem
                    .as_mut()
                    .unwrap_or_else(|| panic!("CUtlHashMap iter_mut: unconstructed element at {idx}"));
                return Some((idx, key, elem));
            }
        }
    }
}

//-----------------------------------------------------------------------------
// Удобный конструктор для K: Eq + Hash (в C такого нет: функторы обязательны;
// C++ std::hash упомянут в комментарии utlhashmap.h:27). Хешер — детерминированный
// FNV-1a локально, НЕ эквивалент std::hash движка; только для удобства.
//-----------------------------------------------------------------------------

/// Карта с функторами-ссылками на `==` и [`std_hash`].
pub type StdCUtlHashMap<K, T> = CUtlHashMap<K, T, fn(&K, &K) -> bool, fn(&K) -> u32>;

/// dedup: детерминированный FNV-1a 64 -> u32 (fold). Не C++-шный hash.
fn std_hash<K: Hash>(key: &K) -> u32 {
    struct FnvHasher(u64);
    impl Hasher for FnvHasher {
        fn finish(&self) -> u64 {
            self.0
        }
        fn write(&mut self, bytes: &[u8]) {
            let mut h = self.0;
            for &b in bytes {
                h ^= b as u64;
                h = h.wrapping_mul(0x100_0000_01b3);
            }
            self.0 = h;
        }
    }
    let mut hasher = FnvHasher(0xcbf2_9ce4_8422_2325);
    key.hash(&mut hasher);
    let h = hasher.finish();
    ((h >> 32) as u32) ^ (h as u32)
}

impl<K, T> CUtlHashMap<K, T, fn(&K, &K) -> bool, fn(&K) -> u32>
where
    K: Eq + Hash,
{
    /// Пустая карта `K: Eq + Hash` (удобство; в C функторы обязательны).
    pub fn new_std() -> Self {
        Self::new(|a: &K, b: &K| a == b, |k: &K| std_hash(k))
    }
    /// Как [`Self::with_capacity`], но с Eq/Hash функторами.
    pub fn with_capacity_std(c_elements_expected: IndexType) -> Self {
        let mut map = Self::new_std();
        map.ensure_capacity(c_elements_expected);
        map
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eq_i32(a: &i32, b: &i32) -> bool {
        a == b
    }
    fn hash_i32(k: &i32) -> u32 {
        (*k as u32).wrapping_mul(0x9E37_79B1)
    }
    fn hash_zero(_: &i32) -> u32 {
        0
    }

    type MapSS = CUtlHashMap<i32, String, fn(&i32, &i32) -> bool, fn(&i32) -> u32>;

    fn new_map() -> MapSS {
        CUtlHashMap::new(eq_i32, hash_i32)
    }

    #[test]
    fn empty_map_basics() {
        let mut m = new_map();
        assert_eq!(m.count(), 0);
        assert_eq!(m.max_element(), 0);
        assert_eq!(m.bucket_count(), 0);
        assert_eq!(CUtlHashMap::<i32, String, fn(&i32, &i32) -> bool, fn(&i32) -> u32>::invalid_index(), -1);
        assert_eq!(m.find(&1), INVALID_INDEX);
        assert!(!m.has_element(&1));
        assert!(!m.remove(&1));
        assert!(!m.is_valid_index(0));
        assert!(!m.is_valid_index(-1));
        assert_eq!(m.iter().count(), 0);
        assert_eq!(m.iterator_next(-1), INVALID_INDEX);
        assert_eq!(m.next_same_key(0), INVALID_INDEX);
        m.remove_all();
        m.purge();
        assert_eq!(m.count(), 0);
    }

    #[test]
    fn insert_find_and_accessors() {
        let mut m = new_map();
        let i = m.insert_value(&10, &"ten".to_owned());
        assert_eq!(i, 0);
        let j = m.find_or_insert_value(&20, &"twenty".to_owned());
        assert_eq!(j, 1);
        assert_eq!(m.count(), 2);
        assert_eq!(m.max_element(), 2);
        assert_eq!(m.find(&10), i);
        assert_eq!(m.key(i), &10);
        assert_eq!(m.element(i), "ten");
        assert_eq!(m[i], "ten"); // operator[]
        m[i] = "TEN".to_owned();
        assert_eq!(m.element(i), "TEN");
        // key_mut меняет ключ на месте; смена ключа ломает hash-инвариант
        // (как и в C, где Key() отдаёт мутабельную ссылку) — возвращаем обратно.
        *m.key_mut(j) = 21;
        assert_eq!(m.key(j), &21);
        *m.key_mut(j) = 20;
        assert_eq!(m.find(&20), j);
        assert!(m.is_valid_index(i));
        assert!(m.has_element(&20));
        // FindElement: default при отсутствии (utlhashmap.h:127)
        let def = "none".to_owned();
        assert_eq!(m.find_element(&999, &def), &def);
        assert_eq!(m.find_element(&20, &def), "twenty");
    }

    #[test]
    fn insert_value_replaces_but_find_or_insert_does_not() {
        let mut m = new_map();
        let a = m.insert_value(&1, &"one".to_owned());
        let b = m.insert_value(&1, &"uno".to_owned());
        assert_eq!(a, b);
        assert_eq!(m.count(), 1);
        assert_eq!(m.element(a), "uno");

        let c = m.find_or_insert_value(&1, &"ignored".to_owned());
        assert_eq!(c, a);
        assert_eq!(m.count(), 1);
        assert_eq!(m.element(a), "uno");

        // Insert(key) = FindOrInsert-подобный default: на дубликате не трогает.
        let d = m.insert(&1);
        assert_eq!(d, a);
        assert_eq!(m.element(a), "uno");
    }

    #[test]
    fn insert_or_replace_one_arg_quirk_like_cpp() {
        // utlhashmap.h:332-342: InsertOrReplace(key) при дубликате НЕ заменяет
        // элемент (в отличие от двухаргументной версии, :358).
        let mut m = new_map();
        let a = m.insert_value(&7, &"seven".to_owned());
        let b = m.insert_or_replace(&7);
        assert_eq!(a, b);
        assert_eq!(m.element(a), "seven");
        let c = m.insert_or_replace_value(&7, &"sieben".to_owned());
        assert_eq!(c, a);
        assert_eq!(m.element(a), "sieben");
        // Новый ключ через одноаргументный путь получает Default.
        let d = m.insert_or_replace(&8);
        assert_eq!(m.element(d), "");
    }

    #[test]
    fn dupes_chain_find_and_find_exact() {
        let mut m = new_map();
        let i1 = m.insert_with_dupes(&5, &"a".to_owned());
        let i2 = m.insert_with_dupes(&5, &"b".to_owned());
        let i3 = m.insert_with_dupes(&5, &"c".to_owned());
        assert_eq!(m.count(), 3);
        assert_ne!(i1, i2);
        assert_ne!(i2, i3);
        // Link в голову бакета -> Find находит последний вставленный.
        assert_eq!(m.find(&5), i3);
        assert_eq!(m.find_element(&5, &String::new()), "c");
        // Цепочка NextSameKey идёт по m_iNextNode: c -> b -> a -> INVALID.
        // (в C NextSameKey не проверяет i < m_nMaxElement, только IsIdxValid(allocated))
        assert_eq!(m.next_same_key(i3), i2);
        assert_eq!(m.next_same_key(i2), i1);
        assert_eq!(m.next_same_key(i1), INVALID_INDEX);
        assert_eq!(m.find_exact(&5, &"b".to_owned()), i2);
        assert_eq!(m.find_exact(&5, &"z".to_owned()), INVALID_INDEX);
        assert_eq!(m.find_exact(&6, &"a".to_owned()), INVALID_INDEX);
    }

    #[test]
    fn remove_and_free_list_reuse() {
        let mut m = new_map();
        let i0 = m.insert_value(&10, &"x".to_owned());
        let i1 = m.insert_value(&20, &"y".to_owned());
        let i2 = m.insert_value(&30, &"z".to_owned());
        assert_eq!((i0, i1, i2), (0, 1, 2));
        assert!(m.remove(&20));
        assert_eq!(m.count(), 2);
        assert_eq!(m.find(&20), INVALID_INDEX);
        assert!(!m.is_valid_index(i1));
        assert!(!m.remove(&20));
        assert_eq!(m.max_element(), 3);
        // AllocNode берёт голову free-list — тот самый освобождённый индекс.
        let i3 = m.insert_value(&40, &"w".to_owned());
        assert_eq!(i3, i1);
        assert_eq!(m.count(), 3);
        assert_eq!(m.max_element(), 3);
        assert_eq!(m.find(&40), i1);
    }

    #[test]
    fn remove_at_and_remove_all_keep_buckets() {
        let mut m = new_map();
        for k in 0..20 {
            m.insert_value(&k, &k.to_string());
        }
        let buckets_before = m.bucket_count();
        assert!(buckets_before >= 16);
        let i7 = m.find(&7);
        assert_ne!(i7, INVALID_INDEX);
        m.remove_at(i7);
        assert_eq!(m.find(&7), INVALID_INDEX);
        assert_eq!(m.count(), 19);
        m.remove_all();
        assert_eq!(m.count(), 0);
        assert_eq!(m.max_element(), 0);
        assert_eq!(m.bucket_count(), buckets_before); // RemoveAll бакеты не освобождает
        assert_eq!(m.find(&0), INVALID_INDEX);
        // После RemoveAll индексы начинаются заново, вставка работает.
        let i = m.insert_value(&100, &"hundred".to_owned());
        assert_eq!(i, 0);
        assert_eq!(m.element(0), "hundred");
    }

    #[test]
    fn growth_and_incremental_rehash_many_keys() {
        let mut m = new_map();
        for k in 0..250i32 {
            let idx = m.insert_value(&k, &format!("v{k}"));
            assert_eq!(idx, k); // без удалений аллокация идёт по порядку
        }
        assert_eq!(m.count(), 250);
        assert!(m.bucket_count() >= 256);
        for k in 0..250i32 {
            let i = m.find(&k);
            assert_ne!(i, INVALID_INDEX, "key {k}");
            assert_eq!(m.key(i), &k);
            assert_eq!(m.element(i), &format!("v{k}"));
        }
        // iter(): индексный порядок FOR_EACH_HASHMAP, все 250 на месте.
        let idxs: Vec<i32> = m.iter().map(|(i, _, _)| i).collect();
        let expect: Vec<i32> = (0..250).collect();
        assert_eq!(idxs, expect);
        let sum: i32 = m.keys().sum();
        assert_eq!(sum, (0..250i32).sum::<i32>());
        assert_eq!(m.elems().count(), 250);
    }

    #[test]
    fn constant_hash_all_collisions() {
        let mut m: CUtlHashMap<i32, i32, fn(&i32, &i32) -> bool, fn(&i32) -> u32> =
            CUtlHashMap::new(eq_i32, hash_zero);
        for k in 0..60 {
            m.insert_value(&k, &k);
        }
        assert_eq!(m.count(), 60);
        for k in 0..60 {
            assert!(m.has_element(&k), "key {k}");
        }
        for k in (0..60).step_by(2) {
            assert!(m.remove(&k));
        }
        assert_eq!(m.count(), 30);
        for k in 0..60 {
            assert_eq!(m.has_element(&k), k % 2 == 1, "key {k}");
        }
    }

    #[test]
    fn ensure_capacity_bucket_sizes() {
        let m: MapSS = CUtlHashMap::with_capacity(100, eq_i32, hash_i32);
        assert_eq!(m.bucket_count(), 128);
        assert_eq!(m.count(), 0);
        assert_eq!(m.m_mem_nodes.count(), 100);
        let m2: MapSS = CUtlHashMap::with_capacity(16, eq_i32, hash_i32);
        assert_eq!(m2.bucket_count(), 16);
        let mut m3 = new_map();
        m3.ensure_capacity(17);
        assert_eq!(m3.bucket_count(), 32);
        m3.ensure_capacity(1); // меньше текущего — no-op по бакетам
        assert_eq!(m3.bucket_count(), 32);
    }

    #[test]
    fn purge_clears_everything_and_restarts() {
        let mut m = new_map();
        for k in 0..10 {
            m.insert_value(&k, &k.to_string());
        }
        m.purge();
        assert_eq!(m.count(), 0);
        assert_eq!(m.max_element(), 0);
        assert_eq!(m.bucket_count(), 0);
        assert_eq!(m.m_mem_nodes.count(), 0);
        let i = m.insert_value(&1, &"one".to_owned());
        assert_eq!(i, 0);
        assert_eq!(m.find(&1), 0);
    }

    #[test]
    fn purge_and_delete_elements_drops() {
        let mut m: CUtlHashMap<i32, Box<i32>, fn(&i32, &i32) -> bool, fn(&i32) -> u32> =
            CUtlHashMap::new(eq_i32, hash_i32);
        m.insert_value(&1, &Box::new(42));
        m.insert_value(&2, &Box::new(43));
        assert_eq!(m.count(), 2);
        m.purge_and_delete_elements();
        assert_eq!(m.count(), 0);
        assert_eq!(m.bucket_count(), 0);
    }

    #[test]
    fn swap_exchanges_contents() {
        let mut a = new_map();
        let mut b = new_map();
        a.insert_value(&1, &"a1".to_owned());
        b.insert_value(&2, &"b2".to_owned());
        b.insert_value(&3, &"b3".to_owned());
        a.swap(&mut b);
        assert_eq!(a.count(), 2);
        assert_eq!(b.count(), 1);
        assert_eq!(a.element(a.find(&2)), "b2");
        assert_eq!(b.element(b.find(&1)), "a1");
        assert_eq!(a.find(&1), INVALID_INDEX);
    }

    #[test]
    fn copy_full_hash_map_copies_and_clears_target() {
        let mut src = new_map();
        for k in 0..30 {
            src.insert_value(&k, &format!("v{k}"));
        }
        let mut dst = new_map();
        dst.insert_value(&999, &"junk".to_owned());
        src.copy_full_hash_map(&mut dst);
        assert_eq!(dst.count(), 30);
        assert_eq!(dst.find(&999), INVALID_INDEX);
        for k in 0..30 {
            assert!(dst.has_element(&k), "key {k}");
        }
        // источник не тронут
        assert_eq!(src.count(), 30);
    }

    #[test]
    fn iter_skips_free_and_mut_works_and_proxy_alias() {
        let mut m = new_map();
        for k in 0..5 {
            m.insert_value(&k, &format!("v{k}"));
        }
        m.remove(&2);
        let idxs: Vec<i32> = m.iter().map(|(i, _, _)| i).collect();
        assert_eq!(idxs, vec![0, 1, 3, 4]);
        // iterator_next / прокси
        assert_eq!(m.iterator_next(1), 3);
        assert_eq!(m.iterator_next(4), INVALID_INDEX);
        let proxy = m.proxy_alias();
        let node = proxy.element(3);
        assert_eq!(node.key, &3);
        assert_eq!(node.elem, "v3");
        assert_eq!(proxy.iterator_next(0), 1);
        // iter_mut
        for (_, k, v) in m.iter_mut() {
            *v = format!("K{k}");
        }
        assert_eq!(m.element(m.find(&3)), "K3");
        assert_eq!(m.find(&2), INVALID_INDEX);
    }

    #[test]
    fn basetypes_mod_power_of_2_and_is_power_of_2() {
        assert_eq!(basetypes::mod_power_of_2(0xABCD, 16), 0xD);
        assert_eq!(basetypes::mod_power_of_2(0xABCD, 256), 0xCD);
        // ModPowerOf2(hash, 0) == hash как i32 (комментарий utlhashmap.h:499)
        assert_eq!(basetypes::mod_power_of_2(0x8000_0000, 0), i32::MIN);
        assert_eq!(basetypes::mod_power_of_2(42, 0), 42);
        assert!(basetypes::is_power_of_2(16));
        assert!(basetypes::is_power_of_2(1));
        assert!(!basetypes::is_power_of_2(0));
        assert!(!basetypes::is_power_of_2(18));
    }

    #[test]
    fn free_node_encoding_roundtrip() {
        // FreeNodeIndexToID / FreeNodeIDToIndex (utlhashmap.h:162-164)
        for idx in [0, 1, 5, 100] {
            let id = CUtlHashMap::<i32, String, fn(&i32, &i32) -> bool, fn(&i32) -> u32>::free_node_index_to_id(idx);
            assert!(id < INVALID_INDEX);
            assert_eq!(
                CUtlHashMap::<i32, String, fn(&i32, &i32) -> bool, fn(&i32) -> u32>::free_node_id_to_index(id),
                idx
            );
        }
        // -1 (пустой free-list head) кодируется в -2, тоже free-ID
        let id = CUtlHashMap::<i32, String, fn(&i32, &i32) -> bool, fn(&i32) -> u32>::free_node_index_to_id(-1);
        assert_eq!(id, -2);
        assert!(CUtlHashMap::<i32, String, fn(&i32, &i32) -> bool, fn(&i32) -> u32>::is_free_node_id(id));
        assert_eq!(
            CUtlHashMap::<i32, String, fn(&i32, &i32) -> bool, fn(&i32) -> u32>::free_node_id_to_index(id),
            INVALID_INDEX
        );
        assert!(!CUtlHashMap::<i32, String, fn(&i32, &i32) -> bool, fn(&i32) -> u32>::is_free_node_id(-1));
    }

    #[test]
    fn bitstring_dedup_resize_semantics() {
        let mut bits = CBitString::new();
        assert!(!bits.get_bit(0));
        bits.resize(16);
        bits.set_bit(3);
        bits.set_bit(15);
        assert!(bits.get_bit(3) && bits.get_bit(15));
        bits.resize(4); // урезание
        assert_eq!(bits.size(), 4);
        assert!(bits.get_bit(3));
        assert!(!bits.get_bit(15));
        bits.resize(0);
        assert!(!bits.get_bit(3));
        bits.resize(8); // Resize(0)->Resize(N): всё сброшено
        assert!(bits.is_all_clear());
    }

    #[test]
    fn new_std_convenience_string_keys() {
        let mut m: StdCUtlHashMap<String, i32> = CUtlHashMap::new_std();
        m.insert_value(&"alpha".to_owned(), &1);
        m.insert_value(&"beta".to_owned(), &2);
        assert_eq!(m.element(m.find(&"alpha".to_owned())), &1);
        assert!(m.has_element(&"beta".to_owned()));
        let m2: StdCUtlHashMap<String, i32> = CUtlHashMap::with_capacity_std(50);
        assert_eq!(m2.bucket_count(), 64);
    }
}
