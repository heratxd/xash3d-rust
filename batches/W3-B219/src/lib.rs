//! Порт `xash3d/mainui/miniutl/utlrbtree.h` (2089 строк, Valve CUtlRBTree) на Rust.
//! PASS 1: arena-faithful реализация, ноль зависимостей.
//!
//! # Соответствие оригиналу
//!
//! * `CUtlRBTree<T, I = int, L, E>` — красно-чёрное дерево на арене
//!   (`Vec<Node>` = `CUtlMemory<Node_t>`), индексы слотов как в C++:
//!   освобождённые узлы лежат в free-list (`left == self` — маркер «не в дереве»,
//!   `right` — следующий свободный), `NewNode` переиспользует первый свободный.
//! * `Links_t {left, right, parent, tag}` (`tag` = цвет, RED=0/BLACK=1),
//!   сентинел для `INVALID_RBTREE_IDX = -1` (чёрный, все ссылки invalid) —
//!   как `m_Sentinel` в базовом классе.
//! * Алгоритмы `_RotateLeft/_RotateRight/_InsertRebalance/_RemoveRebalance/
//!   _Unlink/_LinkToParent` перенесены строка-в-строку (CLRS-вариант с relink
//!   преемника вместо копирования данных), включая вызовы листенера баланса.
//! * `L` (less-func) — трейтом [`LessFunc`]: замыкания/указатели функций
//!   удовлетворяют ему автоматически (blanket impl для `Fn`), плюс готовые
//!   `CDefLess`, `CDefLessReverse`, `CDefStringLess`, `CDefCaselessStringLess`.
//! * `E` (balance listener) — трейтом [`BalanceListener`] с пустыми дефолтами;
//!   [`CDefRBTreeBalanceListener`] — no-op, [`RBTreeBalanceListener`] форвардит
//!   в опциональную цель (аналог `CRBTreeBalanceListener<T*>`).
//!
//! # Сознательные отклонения / исправленные баги оригинала
//!
//! 1. Индексный тип `I` зафиксирован как `i32` (дефолт шаблона в C++ — `int`);
//!    generic по `I` в Rust дал бы только трение с unsigned-вариантами.
//! 2. Записи цвета/родителя в `INVALID` — no-op (чтения — через чёрный
//!    сентинел). В C++ не-константный `_Links(INVALID)` ассертится, а в
//!    release это запись по адресу `base - sizeof(Node)` (UB); некоторые
//!    пути `_RemoveRebalance` формально туда попадают.
//! 3. `_Unlink` в оригинале НЕ вызывает `_RemoveRebalance`, когда
//!    `x == INVALID` (guard стр. 1327): удаление чёрного листа не
//!    восстанавливает black-height — баг оригинала (NIL без индекса не
//!    хранит parent). Здесь дырка обслуживается `remove_rebalance_hole`:
//!    та же схема CLRS/оригинала, но (parent, is_left) передаются явно,
//!    а красный брат обрабатывается зеркальной веткой оригинала. Без нуля
//!    на этой ветке black-height расходится уже на 900/1000 удалений.
//! 4. `NextPostorder` в C++ не компилируется при инстанцировании
//!    (обёртка не передаёт `i` в `_NextPostorder`), а `_FirstPostorder`/
//!    `_NextPostorder` трактуют индекс как bool (`if (_LeftChild(i))`:
//!    INVALID=-1 истинен, 0 ложен). Реализована задуманная логика
//!    (`!= INVALID`).
//! 5. `PrevPreorder` в C++ — `Assert(0); return INVALID`. Здесь panic
//!    с тем же смыслом.
//! 6. `SetLessFunc` при уже заданной функции в C++ `Assert(0)` («re-sort
//!    the tree»). Здесь panic; задать можно только один раз (как в ctor).
//! 7. `BDiffRBTrees`: условие цикла оригинала
//!    `... || (bStopOnFirstDifference && bDiffer)` зацикливается при
//!    `bStopOnFirstDifference && bDiffer` (третий член всегда истинен).
//!    Реализована намеренная семантика: стоп на первом различии.
//! 8. `bConstructElement`/`Construct`/`CopyConstruct`/`Destruct` из C++
//!    в Rust — `Option<T>` в слоте: `None` = не сконструирован/свободен,
//!    `Insert(value)` кладёт `Some(value)`. `new_node(true)`/`insert_at(..,true)`
//!    на generic `T` не могут создать значение (нужен `T: Default`) — есть
//!    отдельные `new_node_constructed`/`insert_at_constructed` для `T: Default`.
//! 9. Рост арены (`CUtlMemory`): при `grow_size == 0` первая аллокация —
//!    1 элемент, далее удвоение; при `grow_size > 0` — шаг `grow_size`
//!    (по комментарию в ctor'е `CUtlRBTree`). `NumAllocated` — логический
//!    счётчик аллокаций, `CubAllocated = num_allocated * size_of::<Node<T>>()`.
//! 10. Имена методов — snake_case (Rust), типы/константы — оригинальные.
//!    `ElementByLinearIndex` вне диапазона в C++ читает за границей; здесь panic.

use std::cmp::Ordering;
use std::collections::VecDeque;
use std::fmt::Debug;
use std::marker::PhantomData;
use std::ops::{Index as OpsIndex, Not};

// ============================================================================
// Индексы, цвета, флаги FindClosest
// ============================================================================

/// Индекс узла в арене (шаблонный параметр `I` в C++ по умолчанию — `int`).
pub type Index = i32;

/// `INVALID_RBTREE_IDX ((I)~0)`
pub const INVALID_RBTREE_IDX: Index = -1;
/// Алиас в стиле Rust.
pub const INVALID_INDEX: Index = INVALID_RBTREE_IDX;

/// `CUtlRBTreeInternal::NodeColor_t` (RED=0, BLACK=1; хранится в `Links_t::m_Tag`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum NodeColor {
    Red = 0,
    Black = 1,
}

impl NodeColor {
    pub fn from_tag(tag: Index) -> Self {
        if tag == 0 {
            NodeColor::Red
        } else {
            NodeColor::Black
        }
    }
    pub fn to_tag(self) -> Index {
        self as Index
    }
    pub fn is_red(self) -> bool {
        matches!(self, NodeColor::Red)
    }
    pub fn is_black(self) -> bool {
        matches!(self, NodeColor::Black)
    }
}

/// `CompareOperands_t` — битовые флаги для `FindClosest`.
pub type CompareOperands = u32;
#[allow(non_upper_case_globals)]
pub const k_EEqual: CompareOperands = 0x1;
#[allow(non_upper_case_globals)]
pub const k_EGreaterThan: CompareOperands = 0x2;
#[allow(non_upper_case_globals)]
pub const k_ELessThan: CompareOperands = 0x4;
#[allow(non_upper_case_globals)]
pub const k_EGreaterThanOrEqualTo: CompareOperands = k_EGreaterThan | k_EEqual;
#[allow(non_upper_case_globals)]
pub const k_ELessThanOrEqualTo: CompareOperands = k_ELessThan | k_EEqual;

/// `CUtlRBTreeInternal::Links_t<I>` — связи узла (и сентинела).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Links {
    pub left: Index,
    pub right: Index,
    pub parent: Index,
    /// Цвет: RED=0 / BLACK=1 (как `m_Tag` типа `I` в C++).
    pub tag: Index,
}

impl Links {
    /// Сентинел: все ссылки invalid, тэг BLACK.
    pub fn sentinel() -> Self {
        Links {
            left: INVALID_RBTREE_IDX,
            right: INVALID_RBTREE_IDX,
            parent: INVALID_RBTREE_IDX,
            tag: NodeColor::Black.to_tag(),
        }
    }
    /// Свежий узел при аллокации слота.
    pub fn fresh() -> Self {
        Links {
            left: INVALID_RBTREE_IDX,
            right: INVALID_RBTREE_IDX,
            parent: INVALID_RBTREE_IDX,
            tag: NodeColor::Black.to_tag(),
        }
    }
    pub fn color(&self) -> NodeColor {
        NodeColor::from_tag(self.tag)
    }
}

/// Внутреннее пространство имён оригинала (для совместимости путей).
pub mod internal {
    pub use super::{Links, NodeColor};
}

// ============================================================================
// Less-функции: CDefOps / CDefLess / строковые компараторы
// ============================================================================

/// Аналог шаблонного параметра `L`: возвращает true, если `lhs` «меньше» `rhs`.
pub trait LessFunc<T> {
    fn less(&self, lhs: &T, rhs: &T) -> bool;
}

/// Любая замыкалка / указатель функции `Fn(&T,&T)->bool` — валидный LessFunc
/// (дефолтный параметр `L` в C++ — указатель функции).
impl<T, F> LessFunc<T> for F
where
    F: Fn(&T, &T) -> bool,
{
    fn less(&self, lhs: &T, rhs: &T) -> bool {
        self(lhs, rhs)
    }
}

/// `CDefOps<T>::LessFunc` / `LessFuncCtx`.
pub fn def_less<T: PartialOrd>(lhs: &T, rhs: &T) -> bool {
    lhs < rhs
}

/// Вариант с контекстом: контекст игнорируется (как `CDefOps::LessFuncCtx`).
pub fn def_less_ctx<T: PartialOrd>(lhs: &T, rhs: &T, _ctx: *mut std::ffi::c_void) -> bool {
    lhs < rhs
}

/// `CDefLess<T>` — компаратор `<` (конструктор с `int` в C++ игнорирует аргумент).
#[derive(Debug, Clone, Copy, Default)]
pub struct CDefLess<T> {
    _phantom: PhantomData<T>,
}
impl<T> CDefLess<T> {
    pub fn new() -> Self {
        CDefLess { _phantom: PhantomData }
    }
    pub fn new_with_ignored(_i: i32) -> Self {
        Self::new()
    }
    /// `operator!()` оригинала всегда false.
    pub fn always_valid(&self) -> bool {
        false // operator!() оригинала всегда false
    }
}
impl<T: PartialOrd> LessFunc<T> for CDefLess<T> {
    fn less(&self, lhs: &T, rhs: &T) -> bool {
        lhs < rhs
    }
}
impl<T> Not for CDefLess<T> {
    type Output = bool;
    fn not(self) -> bool {
        false
    }
}

/// `CDefLessReverse<T>` — компаратор `>`.
#[derive(Debug, Clone, Copy, Default)]
pub struct CDefLessReverse<T> {
    _phantom: PhantomData<T>,
}
impl<T> CDefLessReverse<T> {
    pub fn new() -> Self {
        CDefLessReverse { _phantom: PhantomData }
    }
    pub fn new_with_ignored(_i: i32) -> Self {
        Self::new()
    }
}
impl<T: PartialOrd> LessFunc<T> for CDefLessReverse<T> {
    fn less(&self, lhs: &T, rhs: &T) -> bool {
        lhs > rhs
    }
}
impl<T> Not for CDefLessReverse<T> {
    type Output = bool;
    fn not(self) -> bool {
        false
    }
}

/// `CDefLessPtr<T>` — разыменовывает указатели. В Rust указатель — ссылка `&T`
/// (**отклонение**: `*const T` требовал бы unsafe на каждый вызов).
#[derive(Debug, Clone, Copy, Default)]
pub struct CDefLessPtr<T> {
    _phantom: PhantomData<T>,
}
impl<T> CDefLessPtr<T> {
    pub fn new() -> Self {
        CDefLessPtr { _phantom: PhantomData }
    }
    pub fn new_with_ignored(_i: i32) -> Self {
        Self::new()
    }
}
impl<T: PartialOrd> LessFunc<&T> for CDefLessPtr<T> {
    fn less(&self, lhs: &&T, rhs: &&T) -> bool {
        **lhs < **rhs
    }
}
impl<T> Not for CDefLessPtr<T> {
    type Output = bool;
    fn not(self) -> bool {
        false
    }
}

// --- строковые компараторы (V_strcmp / V_stricmp) --------------------------

/// Сравнение как `strcmp`: побайтово до первого NUL или конца.
fn cmp_c_bytes(a: &[u8], b: &[u8]) -> Ordering {
    let mut i = 0;
    loop {
        let ca = if i < a.len() { a[i] } else { 0 };
        let cb = if i < b.len() { b[i] } else { 0 };
        if ca != cb {
            return ca.cmp(&cb);
        }
        if ca == 0 {
            return Ordering::Equal;
        }
        i += 1;
    }
}

fn lower_byte(c: u8) -> u8 {
    if c.is_ascii_uppercase() {
        c + (b'a' - b'A')
    } else {
        c
    }
}

fn cmp_c_bytes_caseless(a: &[u8], b: &[u8]) -> Ordering {
    let mut i = 0;
    loop {
        let ca = lower_byte(if i < a.len() { a[i] } else { 0 });
        let cb = lower_byte(if i < b.len() { b[i] } else { 0 });
        if ca != cb {
            return ca.cmp(&cb);
        }
        if ca == 0 {
            return Ordering::Equal;
        }
        i += 1;
    }
}

/// `StringLessThan` / `V_strcmp(lhs,rhs) < 0`.
pub fn string_less_than(lhs: &str, rhs: &str) -> bool {
    cmp_c_bytes(lhs.as_bytes(), rhs.as_bytes()) == Ordering::Less
}

/// `CaselessStringLessThan` / `V_stricmp(lhs,rhs) < 0` (ASCII-регистр).
pub fn caseless_string_less_than(lhs: &str, rhs: &str) -> bool {
    cmp_c_bytes_caseless(lhs.as_bytes(), rhs.as_bytes()) == Ordering::Less
}

/// `CaselessStringLessThanIgnoreSlashes` — строка-в-строку с оригинала:
/// `/` и `\` эквивалентны, буквы a-z переводятся в A-Z, остальное как есть.
pub fn caseless_string_less_than_ignore_slashes(lhs: &str, rhs: &str) -> bool {
    let a = lhs.as_bytes();
    let b = rhs.as_bytes();
    let (mut pa, mut pb) = (0usize, 0usize);
    while pa < a.len() && pb < b.len() && a[pa] != 0 && b[pb] != 0 {
        let mut ca = a[pa];
        let mut cb = b[pb];
        if ca == b'/' || ca == b'\\' {
            if cb != b'/' && cb != b'\\' {
                return b'/' < cb;
            }
        } else {
            if (b'a'..=b'z').contains(&ca) {
                ca = b'A' + (ca - b'a');
            }
            if (b'a'..=b'z').contains(&cb) {
                cb = b'A' + (cb - b'a');
            }
            if ca > cb {
                return false;
            } else if ca < cb {
                return true;
            }
        }
        pa += 1;
        pb += 1;
    }
    let enda = pa >= a.len() || a[pa] == 0;
    let endb = pb >= b.len() || b[pb] == 0;
    if enda != endb {
        return enda; // если pa короче — «less»
    }
    false
}

/// `CDefStringLess` для ключей `&str`.
#[derive(Debug, Clone, Copy, Default)]
pub struct CDefStringLess;
impl CDefStringLess {
    pub fn new() -> Self {
        CDefStringLess
    }
    pub fn new_with_ignored(_i: i32) -> Self {
        CDefStringLess
    }
}
impl LessFunc<&str> for CDefStringLess {
    fn less(&self, lhs: &&str, rhs: &&str) -> bool {
        string_less_than(lhs, rhs)
    }
}
impl LessFunc<String> for CDefStringLess {
    fn less(&self, lhs: &String, rhs: &String) -> bool {
        string_less_than(lhs, rhs)
    }
}
impl Not for CDefStringLess {
    type Output = bool;
    fn not(self) -> bool {
        false
    }
}

/// `CDefCaselessStringLess` для ключей `&str` / `String`.
#[derive(Debug, Clone, Copy, Default)]
pub struct CDefCaselessStringLess;
impl CDefCaselessStringLess {
    pub fn new() -> Self {
        CDefCaselessStringLess
    }
    pub fn new_with_ignored(_i: i32) -> Self {
        CDefCaselessStringLess
    }
}
impl LessFunc<&str> for CDefCaselessStringLess {
    fn less(&self, lhs: &&str, rhs: &&str) -> bool {
        caseless_string_less_than(lhs, rhs)
    }
}
impl LessFunc<String> for CDefCaselessStringLess {
    fn less(&self, lhs: &String, rhs: &String) -> bool {
        caseless_string_less_than(lhs, rhs)
    }
}
impl Not for CDefCaselessStringLess {
    type Output = bool;
    fn not(self) -> bool {
        false
    }
}

// ============================================================================
// Balance listener: CDefRBTreeBalanceListener / CRBTreeBalanceListener
// ============================================================================

/// Аналог `E` (`m_data`): события поворотов/линков. Все методы пустые по умолчанию.
pub trait BalanceListener {
    fn on_rotate_left(&mut self, _node: Index, _right_node: Index) {}
    fn on_rotate_right(&mut self, _node: Index, _left_node: Index) {}
    fn on_link_to_parent(&mut self, _node: Index) {}
    fn on_pre_unlink(&mut self, _node: Index) {}
    fn on_relink_successor(&mut self, _node: Index) {}
}

/// `CDefRBTreeBalanceListener<I>` — пустой листенер.
#[derive(Debug, Clone, Copy, Default)]
pub struct CDefRBTreeBalanceListener;
impl BalanceListener for CDefRBTreeBalanceListener {}

/// `CRBTreeBalanceListener<T>` — форвардит события в `Option<Target>`
/// (если цель задана), как `m_pTarget` в оригинале.
#[derive(Debug, Clone, Copy, Default)]
pub struct RBTreeBalanceListener<Target: BalanceListener> {
    pub target: Option<Target>,
}
impl<Target: BalanceListener> RBTreeBalanceListener<Target> {
    pub fn new() -> Self {
        RBTreeBalanceListener { target: None }
    }
    pub fn with_target(target: Target) -> Self {
        RBTreeBalanceListener { target: Some(target) }
    }
}
impl<Target: BalanceListener> BalanceListener for RBTreeBalanceListener<Target> {
    fn on_rotate_left(&mut self, node: Index, right: Index) {
        if let Some(t) = self.target.as_mut() {
            t.on_rotate_left(node, right);
        }
    }
    fn on_rotate_right(&mut self, node: Index, left: Index) {
        if let Some(t) = self.target.as_mut() {
            t.on_rotate_right(node, left);
        }
    }
    fn on_link_to_parent(&mut self, node: Index) {
        if let Some(t) = self.target.as_mut() {
            t.on_link_to_parent(node);
        }
    }
    fn on_pre_unlink(&mut self, node: Index) {
        if let Some(t) = self.target.as_mut() {
            t.on_pre_unlink(node);
        }
    }
    fn on_relink_successor(&mut self, node: Index) {
        if let Some(t) = self.target.as_mut() {
            t.on_relink_successor(node);
        }
    }
}

// ============================================================================
// Узел арены и CUtlRBTree
// ============================================================================

/// `Node_t { Links_t; T m_Data; }`. `data == None` — слот не сконструирован
/// (свободен или `bConstructElement == false`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node<T> {
    pub links: Links,
    pub data: Option<T>,
}
impl<T> Node<T> {
    pub fn new() -> Self {
        Node { links: Links::fresh(), data: None }
    }
}

/// Красно-чёрное дерево на арене. `L` по умолчанию — указатель функции
/// `bool(*)(const T&,const T&)`; здесь роль играет `fn(&T,&T)->bool`
/// (и любая замыкалка через blanket `LessFunc`).
pub struct CUtlRBTree<T, L = fn(&T, &T) -> bool, E = CDefRBTreeBalanceListener> {
    /// `m_Sentinel` базы.
    sentinel: Links,
    root: Index,
    num_elements: Index,
    first_free: Index,
    total_elements: Index,
    /// `m_Elements` (`CUtlMemory<Node_t>`): длина Vec = `total_elements`.
    elements: Vec<Node<T>>,
    /// Логический `NumAllocated` памяти арены.
    num_allocated: Index,
    grow_size: Index,
    /// `m_LessFunc` (может быть None — ctor «только листенер»).
    less_func: Option<L>,
    /// `m_data` базы (листенер).
    listener: E,
}

impl<T, L, E> CUtlRBTree<T, L, E> {
    fn blank(listener: E, less: Option<L>) -> Self {
        CUtlRBTree {
            sentinel: Links::sentinel(),
            root: INVALID_RBTREE_IDX,
            num_elements: 0,
            first_free: INVALID_RBTREE_IDX,
            total_elements: 0,
            elements: Vec::new(),
            num_allocated: 0,
            grow_size: 0,
            less_func: less,
            listener,
        }
    }

    /// `CUtlRBTree(growSize, initSize, lessfunc)`.
    pub fn new_with(grow_size: i32, init_size: i32, less: L) -> Self
    where
        E: Default,
    {
        let mut t = Self::blank(E::default(), Some(less));
        t.init_arena(grow_size, init_size);
        t
    }

    /// `CUtlRBTree(lessfunc)`.
    pub fn with_less(less: L) -> Self
    where
        E: Default,
    {
        Self::new_with(0, 0, less)
    }

    /// `CUtlRBTree(eventListener)` — less-функция не задана (`NULL`).
    pub fn with_listener(listener: E) -> Self {
        Self::blank(listener, None)
    }

    /// Пустое дерево без less-функции (задать позже через `set_less_func`).
    pub fn empty() -> Self
    where
        E: Default,
    {
        Self::blank(E::default(), None)
    }

    fn init_arena(&mut self, grow_size: i32, init_size: i32) {
        assert!(grow_size >= 0, "CUtlRBTree: growSize < 0");
        assert!(init_size >= 0, "CUtlRBTree: initSize < 0");
        self.grow_size = grow_size;
        if init_size > 0 {
            self.num_allocated = init_size;
            self.elements.reserve(init_size as usize);
        }
    }

    // --- рост арены (CUtlMemory::Grow / EnsureCapacity / Purge) -----------

    fn grow_step(&self) -> Index {
        if self.grow_size > 0 {
            self.grow_size
        } else if self.num_allocated <= 0 {
            1
        } else {
            self.num_allocated
        }
    }

    /// `Grow(num=1)`: аллокация вырастает минимум на `num` элементов.
    fn grow_memory(&mut self, num: Index) {
        let target = self.num_allocated + num.max(1);
        while self.num_allocated < target {
            self.num_allocated += self.grow_step();
        }
        let cap = self.num_allocated as usize;
        if self.elements.capacity() < cap {
            self.elements.reserve(cap - self.elements.len());
        }
    }

    /// `EnsureCapacity(num)`: не менее `num` слотов размещено.
    pub fn ensure_capacity(&mut self, num: i32) {
        if num > self.num_allocated {
            while self.num_allocated < num {
                self.num_allocated += self.grow_step().max(1);
            }
            let cap = self.num_allocated as usize;
            if self.elements.capacity() < cap {
                self.elements.reserve(cap - self.elements.len());
            }
        }
    }

    pub fn set_grow_size(&mut self, size: i32) {
        assert!(size >= 0, "CUtlMemory::SetGrowSize: size < 0");
        self.grow_size = size;
    }
    pub fn grow_size(&self) -> i32 {
        self.grow_size
    }
}

impl<T: Ord> CUtlRBTree<T, fn(&T, &T) -> bool, CDefRBTreeBalanceListener> {
    /// Дерево с дефолтным `<` (`SetDefLessFunc` / `DefLessFunc(T)`).
    pub fn with_default_less(grow_size: i32, init_size: i32) -> Self {
        Self::new_with(grow_size, init_size, def_less::<T>)
    }
    /// Дефолтное пустое дерево с `<`.
    pub fn new_default() -> Self {
        Self::with_default_less(0, 0)
    }
}

impl<T> Default for CUtlRBTree<T, fn(&T, &T) -> bool, CDefRBTreeBalanceListener> {
    fn default() -> Self {
        Self::blank(CDefRBTreeBalanceListener, None)
    }
}

// --- базовые акцессоры / сентинел ------------------------------------------
impl<T, L, E> CUtlRBTree<T, L, E> {
    /// `_Links(i) const`: INVALID → сентинел.
    fn links(&self, i: Index) -> &Links {
        if i == INVALID_RBTREE_IDX {
            &self.sentinel
        } else {
            &self.elements[i as usize].links
        }
    }
    fn set_parent(&mut self, i: Index, parent: Index) {
        if i != INVALID_RBTREE_IDX {
            self.elements[i as usize].links.parent = parent;
        }
    }
    fn set_left(&mut self, i: Index, child: Index) {
        if i != INVALID_RBTREE_IDX {
            self.elements[i as usize].links.left = child;
        }
    }
    fn set_right(&mut self, i: Index, child: Index) {
        if i != INVALID_RBTREE_IDX {
            self.elements[i as usize].links.right = child;
        }
    }
    fn set_color(&mut self, i: Index, c: NodeColor) {
        if i != INVALID_RBTREE_IDX {
            self.elements[i as usize].links.tag = c.to_tag();
        }
    }
    fn color(&self, i: Index) -> NodeColor {
        self.links(i).color()
    }
    fn is_red(&self, i: Index) -> bool {
        self.links(i).tag == NodeColor::Red.to_tag()
    }
    fn is_black(&self, i: Index) -> bool {
        self.links(i).tag == NodeColor::Black.to_tag()
    }

    /// `Count()`
    pub fn count(&self) -> u32 {
        self.num_elements as u32
    }
    /// `MaxElement()` — размер арены (всего слотов, включая свободные).
    #[allow(non_snake_case)]
    pub fn MaxElement(&self) -> Index {
        self.total_elements
    }
    pub fn max_element(&self) -> Index {
        self.total_elements
    }
    /// `Root()`
    pub fn root(&self) -> Index {
        self.root
    }
    /// `IsRoot(i)`
    #[allow(non_snake_case)]
    pub fn IsRoot(&self, i: Index) -> bool {
        i == self.root
    }
    pub fn is_root(&self, i: Index) -> bool {
        i == self.root
    }
    /// `InvalidIndex()`
    #[allow(non_snake_case)]
    pub fn InvalidIndex() -> Index {
        INVALID_RBTREE_IDX
    }
    pub fn invalid_index() -> Index {
        INVALID_RBTREE_IDX
    }
    /// Первый свободный слот (`m_FirstFree`, в C++ protected).
    pub fn first_free(&self) -> Index {
        self.first_free
    }
    /// `NumAllocated()`
    pub fn num_allocated(&self) -> u32 {
        self.num_allocated as u32
    }
    /// `CubAllocated()` = NumAllocated * sizeof(Node).
    #[allow(non_snake_case)]
    pub fn CubAllocated(&self) -> usize {
        self.num_allocated as usize * std::mem::size_of::<Node<T>>()
    }
    pub fn cub_allocated(&self) -> usize {
        self.CubAllocated()
    }
    /// Все слоты арены (для container-on-top сценариев).
    pub fn nodes(&self) -> &[Node<T>] {
        &self.elements
    }
    pub fn is_empty(&self) -> bool {
        self.num_elements == 0
    }

    /// `Parent(i)`
    pub fn parent(&self, i: Index) -> Index {
        self.links(i).parent
    }
    /// `LeftChild(i)`
    pub fn left_child(&self, i: Index) -> Index {
        self.links(i).left
    }
    /// `RightChild(i)`
    pub fn right_child(&self, i: Index) -> Index {
        self.links(i).right
    }
    /// `IsLeftChild(i)`: `_LeftChild(_Parent(i)) == i` (для корня — false).
    pub fn is_left_child(&self, i: Index) -> bool {
        self.left_child(self.parent(i)) == i
    }
    /// `IsRightChild(i)`
    pub fn is_right_child(&self, i: Index) -> bool {
        self.right_child(self.parent(i)) == i
    }
    /// `IsLeaf(i)`
    pub fn is_leaf(&self, i: Index) -> bool {
        self.left_child(i) == INVALID_RBTREE_IDX && self.right_child(i) == INVALID_RBTREE_IDX
    }
    /// `_IsValidIndex`: в границах и `left != i` (не свободен).
    pub fn is_valid_index(&self, i: Index) -> bool {
        if i == INVALID_RBTREE_IDX || i < 0 || i >= self.total_elements {
            return false;
        }
        self.left_child(i) != i
    }
    /// `IsValidLinearIndex(i)`: `0 <= i < Count()`.
    pub fn is_valid_linear_index(&self, i: Index) -> bool {
        i >= 0 && i < self.count() as Index
    }
    /// Цвет узла (`_Color`); INVALID → BLACK (сентинел).
    pub fn node_color(&self, i: Index) -> NodeColor {
        self.color(i)
    }
    /// Листенер (доступ для container-on-top).
    pub fn listener(&self) -> &E {
        &self.listener
    }
    pub fn listener_mut(&mut self) -> &mut E {
        &mut self.listener
    }
    pub fn has_less_func(&self) -> bool {
        self.less_func.is_some()
    }
}

// --- элементы ---------------------------------------------------------------
impl<T, L, E> CUtlRBTree<T, L, E> {
    /// `Element(i)` — panic, если слот свободен/не сконструирован.
    pub fn element(&self, i: Index) -> &T {
        match self.elements.get(i as usize).and_then(|n| n.data.as_ref()) {
            Some(v) => v,
            None => panic!("CUtlRBTree::Element: индекс {i} невалиден или слот не сконструирован"),
        }
    }
    pub fn element_mut(&mut self, i: Index) -> &mut T {
        match self.elements.get_mut(i as usize).and_then(|n| n.data.as_mut()) {
            Some(v) => v,
            None => panic!("CUtlRBTree::Element: индекс {i} невалиден или слот не сконструирован"),
        }
    }
    /// Записать значение в слот, полученный из `new_node(false)`/`insert_at`.
    pub fn set_element(&mut self, i: Index, value: T) {
        self.elements[i as usize].data = Some(value);
    }
    /// `ElementByLinearIndex(i)` — i-й валидный слот в линейном порядке арены.
    pub fn element_by_linear_index(&self, i: Index) -> &T {
        let idx = self.linear_index_of(i);
        self.element(idx)
    }
    pub fn element_by_linear_index_mut(&mut self, i: Index) -> &mut T {
        let idx = self.linear_index_of(i);
        self.element_mut(idx)
    }
    fn linear_index_of(&self, i: Index) -> Index {
        let mut seen: Index = 0;
        let mut iterator: Index = 0;
        while iterator < self.total_elements {
            if self.is_valid_index(iterator) {
                if seen == i {
                    break;
                }
                seen += 1;
            }
            iterator += 1;
        }
        iterator
    }
}

impl<T, L, E> OpsIndex<Index> for CUtlRBTree<T, L, E> {
    type Output = T;
    fn index(&self, i: Index) -> &T {
        self.element(i)
    }
}

// --- аллокация слотов: NewNode / FreeNode -----------------------------------
impl<T, L, E> CUtlRBTree<T, L, E> {
    /// `NewNode(bConstructElement)`: свободный слот из списка или новый.
    /// `b_construct=true` на generic `T` эквивалентен false (см. шапку,
    /// отклонение 8): значение кладёт вызывающий через `set_element`.
    pub fn new_node(&mut self, _b_construct_element: bool) -> Index {
        let new_elem: Index;
        if self.first_free == INVALID_RBTREE_IDX {
            if self.num_allocated == self.total_elements {
                self.grow_memory(1);
            }
            new_elem = self.total_elements;
            self.total_elements += 1;
            self.elements.push(Node::new());
        } else {
            new_elem = self.first_free;
            self.first_free = self.right_child(self.first_free);
        }
        new_elem
    }

    /// `FreeNode(i)`: destruct + в голову free-list. Счётчик НЕ трогает
    /// (это делает `RemoveAt`), как в оригинале.
    pub fn free_node(&mut self, i: Index) {
        assert!(self.is_valid_index(i), "CUtlRBTree::FreeNode: невалидный индекс {i}");
        self.elements[i as usize].data = None;
        self.set_left(i, i);
        self.set_right(i, self.first_free);
        self.first_free = i;
    }
}

impl<T: Default, L, E> CUtlRBTree<T, L, E> {
    /// `NewNode(true)` с настоящим конструированием значения.
    pub fn new_node_constructed(&mut self) -> Index {
        let i = self.new_node(false);
        self.elements[i as usize].data = Some(T::default());
        i
    }
    /// `InsertAt(parent, leftchild, true)`.
    pub fn insert_at_constructed(&mut self, parent: Index, leftchild: bool) -> Index
    where
        E: BalanceListener,
    {
        let i = self.new_node_constructed();
        self.link_to_parent(i, parent, leftchild);
        self.num_elements += 1;
        i
    }
}

// --- повороты и ребалансы (строка-в-строку с _Rotate*/_InsertRebalance/...) -
impl<T, L, E> CUtlRBTree<T, L, E>
where
    E: BalanceListener,
{
    /// `_RotateLeft`
    fn rotate_left(&mut self, elem: Index) {
        let rightchild = self.right_child(elem);
        self.set_right(elem, self.left_child(rightchild));
        if self.left_child(rightchild) != INVALID_RBTREE_IDX {
            self.set_parent(self.left_child(rightchild), elem);
        }
        if rightchild != INVALID_RBTREE_IDX {
            self.set_parent(rightchild, self.parent(elem));
        }
        if !self.is_root(elem) {
            if self.is_left_child(elem) {
                self.set_left(self.parent(elem), rightchild);
            } else {
                self.set_right(self.parent(elem), rightchild);
            }
        } else {
            self.root = rightchild;
        }
        self.set_left(rightchild, elem);
        if elem != INVALID_RBTREE_IDX {
            self.set_parent(elem, rightchild);
        }
        self.listener.on_rotate_left(elem, rightchild);
    }

    /// `_RotateRight`
    fn rotate_right(&mut self, elem: Index) {
        let leftchild = self.left_child(elem);
        self.set_left(elem, self.right_child(leftchild));
        if self.right_child(leftchild) != INVALID_RBTREE_IDX {
            self.set_parent(self.right_child(leftchild), elem);
        }
        if leftchild != INVALID_RBTREE_IDX {
            self.set_parent(leftchild, self.parent(elem));
        }
        if !self.is_root(elem) {
            if self.is_right_child(elem) {
                self.set_right(self.parent(elem), leftchild);
            } else {
                self.set_left(self.parent(elem), leftchild);
            }
        } else {
            self.root = leftchild;
        }
        self.set_right(leftchild, elem);
        if elem != INVALID_RBTREE_IDX {
            self.set_parent(elem, leftchild);
        }
        self.listener.on_rotate_right(elem, leftchild);
    }

    /// `_InsertRebalance`
    fn insert_rebalance(&mut self, mut elem: Index) {
        while !self.is_root(elem) && self.color(self.parent(elem)) == NodeColor::Red {
            let mut parent = self.parent(elem);
            let mut grandparent = self.parent(parent);
            if self.is_left_child(parent) {
                let uncle = self.right_child(grandparent);
                if self.is_red(uncle) {
                    self.set_color(parent, NodeColor::Black);
                    self.set_color(uncle, NodeColor::Black);
                    self.set_color(grandparent, NodeColor::Red);
                    elem = grandparent;
                } else {
                    if self.is_right_child(elem) {
                        elem = parent;
                        self.rotate_left(elem);
                        parent = self.parent(elem);
                        grandparent = self.parent(parent);
                    }
                    self.set_color(parent, NodeColor::Black);
                    self.set_color(grandparent, NodeColor::Red);
                    self.rotate_right(grandparent);
                }
            } else {
                let uncle = self.left_child(grandparent);
                if self.is_red(uncle) {
                    self.set_color(parent, NodeColor::Black);
                    self.set_color(uncle, NodeColor::Black);
                    self.set_color(grandparent, NodeColor::Red);
                    elem = grandparent;
                } else {
                    if self.is_left_child(elem) {
                        elem = parent;
                        self.rotate_right(parent);
                        parent = self.parent(elem);
                        grandparent = self.parent(parent);
                    }
                    self.set_color(parent, NodeColor::Black);
                    self.set_color(grandparent, NodeColor::Red);
                    self.rotate_left(grandparent);
                }
            }
        }
        self.set_color(self.root, NodeColor::Black);
    }

    /// `_RemoveRebalance` (вызывается только для валидного `elem`).
    fn remove_rebalance(&mut self, mut elem: Index) {
        while elem != self.root && self.is_black(elem) {
            let mut parent = self.parent(elem);
            if elem == self.left_child(parent) {
                let mut sibling = self.right_child(parent);
                if self.is_red(sibling) {
                    self.set_color(sibling, NodeColor::Black);
                    self.set_color(parent, NodeColor::Red);
                    self.rotate_left(parent);
                    parent = self.parent(elem);
                    sibling = self.right_child(parent);
                }
                if self.is_black(self.left_child(sibling)) && self.is_black(self.right_child(sibling)) {
                    if sibling != INVALID_RBTREE_IDX {
                        self.set_color(sibling, NodeColor::Red);
                    }
                    elem = parent;
                } else {
                    if self.is_black(self.right_child(sibling)) {
                        self.set_color(self.left_child(sibling), NodeColor::Black);
                        self.set_color(sibling, NodeColor::Red);
                        self.rotate_right(sibling);
                        parent = self.parent(elem);
                        sibling = self.right_child(parent);
                    }
                    self.set_color(sibling, self.color(parent));
                    self.set_color(parent, NodeColor::Black);
                    self.set_color(self.right_child(sibling), NodeColor::Black);
                    self.rotate_left(parent);
                    elem = self.root;
                }
            } else {
                let mut sibling = self.left_child(parent);
                if self.is_red(sibling) {
                    self.set_color(sibling, NodeColor::Black);
                    self.set_color(parent, NodeColor::Red);
                    self.rotate_right(parent);
                    parent = self.parent(elem);
                    sibling = self.left_child(parent);
                }
                if self.is_black(self.right_child(sibling)) && self.is_black(self.left_child(sibling)) {
                    if sibling != INVALID_RBTREE_IDX {
                        self.set_color(sibling, NodeColor::Red);
                    }
                    elem = parent;
                } else {
                    if self.is_black(self.left_child(sibling)) {
                        self.set_color(self.right_child(sibling), NodeColor::Black);
                        self.set_color(sibling, NodeColor::Red);
                        self.rotate_left(sibling);
                        parent = self.parent(elem);
                        sibling = self.left_child(parent);
                    }
                    self.set_color(sibling, self.color(parent));
                    self.set_color(parent, NodeColor::Black);
                    self.set_color(self.left_child(sibling), NodeColor::Black);
                    self.rotate_right(parent);
                    elem = self.root;
                }
            }
        }
        self.set_color(elem, NodeColor::Black);
    }

    /// Восстановление инвариантов при удалении чёрного узла, у которого
    /// замещающий ребёнок `x == NIL`. В C++ этот случай пропущен: guard
    /// строки 1327 `x != INVALID && ycolor == BLACK` не даёт вызвать
    /// `_RemoveRebalance`, и black-height не восстанавливается.
    ///
    /// Алгоритм — тот же `remove_rebalance`, но с явными (parent, is_left)
    /// дырки вместо «x — реальный узел»: NIL не имеет индекса, parent'а и
    /// цвета-red. Ветка sibling=RED берётся зеркально из оригинала
    /// (recolor sibling→BLACK, parent→RED, rotate) — для настоящего x
    /// работает, для дырки обязательна: без неё после ротации sibling-чёрный
    /// с красным дальним ребёнком даёт red-red.
    fn remove_rebalance_hole(&mut self, mut parent: Index, mut x_is_left: bool) {
        // x_node — реальный узел, несущий двойной чёрный (поднимается по дереву);
        // None = дырка всё ещё NIL.
        let mut x_node: Option<Index> = None;
        while parent != INVALID_RBTREE_IDX {
            if x_is_left {
                let mut sibling = self.right_child(parent);
                if self.is_red(sibling) {
                    self.set_color(sibling, NodeColor::Black);
                    self.set_color(parent, NodeColor::Red);
                    self.rotate_left(parent);
                    sibling = self.right_child(parent);
                }
                if self.is_black(self.left_child(sibling)) && self.is_black(self.right_child(sibling)) {
                    if sibling != INVALID_RBTREE_IDX {
                        self.set_color(sibling, NodeColor::Red);
                    }
                    x_node = Some(parent);
                    if self.is_red(parent) {
                        // Двойной чёрный поглощается красным родителем
                        // (как условие цикла в remove_rebalance): он
                        // почернеет в конце, дальше не поднимаемся.
                        parent = INVALID_RBTREE_IDX;
                    } else {
                        let p = parent;
                        x_is_left = self.is_left_child(p);
                        parent = self.parent(p);
                    }
                } else {
                    if self.is_black(self.right_child(sibling)) {
                        self.set_color(self.left_child(sibling), NodeColor::Black);
                        self.set_color(sibling, NodeColor::Red);
                        self.rotate_right(sibling);
                        sibling = self.right_child(parent);
                    }
                    self.set_color(sibling, self.color(parent));
                    self.set_color(parent, NodeColor::Black);
                    self.set_color(self.right_child(sibling), NodeColor::Black);
                    self.rotate_left(parent);
                    x_node = Some(self.root);
                    parent = INVALID_RBTREE_IDX;
                }
            } else {
                let mut sibling = self.left_child(parent);
                if self.is_red(sibling) {
                    self.set_color(sibling, NodeColor::Black);
                    self.set_color(parent, NodeColor::Red);
                    self.rotate_right(parent);
                    sibling = self.left_child(parent);
                }
                if self.is_black(self.right_child(sibling)) && self.is_black(self.left_child(sibling)) {
                    if sibling != INVALID_RBTREE_IDX {
                        self.set_color(sibling, NodeColor::Red);
                    }
                    x_node = Some(parent);
                    if self.is_red(parent) {
                        // Как в левой ветке: красный родитель поглощает
                        // двойной чёрный и чернеет в конце функции.
                        parent = INVALID_RBTREE_IDX;
                    } else {
                        let p = parent;
                        x_is_left = self.is_left_child(p);
                        parent = self.parent(p);
                    }
                } else {
                    if self.is_black(self.left_child(sibling)) {
                        self.set_color(self.right_child(sibling), NodeColor::Black);
                        self.set_color(sibling, NodeColor::Red);
                        self.rotate_left(sibling);
                        sibling = self.left_child(parent);
                    }
                    self.set_color(sibling, self.color(parent));
                    self.set_color(parent, NodeColor::Black);
                    self.set_color(self.left_child(sibling), NodeColor::Black);
                    self.rotate_right(parent);
                    x_node = Some(self.root);
                    parent = INVALID_RBTREE_IDX;
                }
            }
        }
        if let Some(n) = x_node {
            self.set_color(n, NodeColor::Black);
        }
    }

    /// `_LinkToParent`
    pub fn link_to_parent(&mut self, i: Index, parent: Index, is_left: bool) {
        {
            let e = &mut self.elements[i as usize].links;
            e.parent = parent;
            e.left = INVALID_RBTREE_IDX;
            e.right = INVALID_RBTREE_IDX;
            e.tag = NodeColor::Red.to_tag();
        }
        if parent != INVALID_RBTREE_IDX {
            if is_left {
                self.set_left(parent, i);
            } else {
                self.set_right(parent, i);
            }
        } else {
            self.root = i;
        }
        self.listener.on_link_to_parent(i);
        self.insert_rebalance(i);
        debug_assert!(self.is_valid(), "CUtlRBTree::_LinkToParent: дерево невалидно");
    }

    /// `_Unlink` — строка-в-строку, включая relink преемника `y` на место `elem`.
    fn unlink(&mut self, elem: Index) {
        assert!(self.is_valid_index(elem), "CUtlRBTree::_Unlink: невалидный индекс");
        if !self.is_valid_index(elem) {
            return;
        }
        let y: Index;
        if self.left_child(elem) == INVALID_RBTREE_IDX || self.right_child(elem) == INVALID_RBTREE_IDX {
            y = elem;
        } else {
            let mut yy = self.right_child(elem);
            while self.left_child(yy) != INVALID_RBTREE_IDX {
                yy = self.left_child(yy);
            }
            y = yy;
        }
        self.listener.on_pre_unlink(y);

        // Контекст «дырки» для NIL-хвоста ребаланса (см. remove_rebalance):
        // родитель y и сторона до splice'а.
        let y_parent_pre = self.parent(y);
        let y_is_left_pre = self.is_left_child(y);
        let y_is_root_pre = self.is_root(y);

        let x = if self.left_child(y) != INVALID_RBTREE_IDX {
            self.left_child(y)
        } else {
            self.right_child(y)
        };

        if x != INVALID_RBTREE_IDX {
            self.set_parent(x, self.parent(y));
        }
        if !self.is_root(y) {
            if self.is_left_child(y) {
                self.set_left(self.parent(y), x);
            } else {
                self.set_right(self.parent(y), x);
            }
        } else {
            self.root = x;
        }

        let ycolor = self.color(y);
        if y != elem {
            let e_parent = self.parent(elem);
            let e_right = self.right_child(elem);
            let e_left = self.left_child(elem);
            let e_color = self.color(elem);
            let e_is_root = self.is_root(elem);
            let e_is_left = self.is_left_child(elem);
            self.set_parent(y, e_parent);
            self.set_right(y, e_right);
            self.set_left(y, e_left);
            if !e_is_root {
                if e_is_left {
                    self.set_left(e_parent, y);
                } else {
                    self.set_right(e_parent, y);
                }
            } else {
                self.root = y;
            }
            if self.left_child(y) != INVALID_RBTREE_IDX {
                self.set_parent(self.left_child(y), y);
            }
            if self.right_child(y) != INVALID_RBTREE_IDX {
                self.set_parent(self.right_child(y), y);
            }
            self.set_color(y, e_color);
            self.listener.on_relink_successor(y);
        }

        if ycolor == NodeColor::Black {
            if x != INVALID_RBTREE_IDX {
                self.remove_rebalance(x);
            } else if y == elem {
                // Дырка — NIL на месте elem (лист/один ребёнок).
                if !y_is_root_pre {
                    self.remove_rebalance_hole(y_parent_pre, y_is_left_pre);
                }
            } else if y_parent_pre == elem {
                // Преемник — прямой правый ребёнок elem: после relink
                // дырка — правое NIL на месте y.
                self.remove_rebalance_hole(y, false);
            } else if y_parent_pre != INVALID_RBTREE_IDX {
                // Преемник вынут из-под своего родителя (всегда левый потомок).
                self.remove_rebalance_hole(y_parent_pre, y_is_left_pre);
            }
        }
    }
}

// --- вставка / поиск (нужна less-функция) -----------------------------------
impl<T, L, E> CUtlRBTree<T, L, E>
where
    L: LessFunc<T>,
{
    fn less(&self, lhs: &T, rhs: &T) -> bool {
        match self.less_func.as_ref() {
            Some(f) => f.less(lhs, rhs),
            None => panic!("CUtlRBTree: less-функция не задана (Assert(m_LessFunc))"),
        }
    }

    /// `SetLessFunc`: задать можно только если ещё не задана.
    pub fn set_less_func(&mut self, func: L) {
        if self.less_func.is_none() {
            self.less_func = Some(func);
        } else {
            panic!("CUtlRBTree::SetLessFunc: уже задана; re-sort дерева не реализован (Assert(0))");
        }
    }

    /// `FindInsertionPosition` — возвращает (parent, leftchild, isDuplicate).
    pub fn find_insertion_position(
        &self,
        insert: &T,
        b_check_for_duplicates: bool,
    ) -> (Index, bool, bool) {
        let mut current = self.root;
        let mut parent = INVALID_RBTREE_IDX;
        let mut leftchild = false;
        let mut is_duplicate = false;
        while current != INVALID_RBTREE_IDX {
            parent = current;
            if self.less(insert, self.element(current)) {
                leftchild = true;
                current = self.left_child(current);
            } else if b_check_for_duplicates && !self.less(self.element(current), insert) {
                leftchild = false;
                is_duplicate = true;
                current = INVALID_RBTREE_IDX;
            } else {
                leftchild = false;
                current = self.right_child(current);
            }
        }
        (parent, leftchild, is_duplicate)
    }

    /// `InsertAt(parent, leftchild, bConstructElement)` — слот без значения.
    pub fn insert_at(&mut self, parent: Index, leftchild: bool, _b_construct: bool) -> Index
    where
        E: BalanceListener,
    {
        let i = self.new_node(_b_construct);
        self.link_to_parent(i, parent, leftchild);
        self.num_elements += 1;
        i
    }

    /// `Insert(insert, bInsertDuplicates=true)`: при дубликате и
    /// `b_insert_duplicates=false` значение обновляется на месте.
    pub fn insert(&mut self, insert: T, b_insert_duplicates: bool) -> Index
    where
        E: BalanceListener,
    {
        let (parent, leftchild, is_duplicate) =
            self.find_insertion_position(&insert, !b_insert_duplicates);
        if !is_duplicate || b_insert_duplicates {
            let n = self.insert_at(parent, leftchild, false);
            self.set_element(n, insert);
            n
        } else {
            self.set_element(parent, insert);
            parent
        }
    }

    /// `InsertIfNotFound`: дубликат → INVALID (значение не обновляется).
    pub fn insert_if_not_found(&mut self, insert: T) -> Index
    where
        E: BalanceListener,
    {
        let (parent, leftchild, is_duplicate) = self.find_insertion_position(&insert, true);
        if !is_duplicate {
            let n = self.insert_at(parent, leftchild, false);
            self.set_element(n, insert);
            n
        } else {
            INVALID_RBTREE_IDX
        }
    }

    /// `FindOrInsert`: дубликат → существующий индекс без обновления.
    pub fn find_or_insert(&mut self, insert: T) -> Index
    where
        E: BalanceListener,
    {
        let (parent, leftchild, is_duplicate) = self.find_insertion_position(&insert, true);
        if !is_duplicate {
            let n = self.insert_at(parent, leftchild, false);
            self.set_element(n, insert);
            n
        } else {
            parent
        }
    }

    /// Вставка массива (клон-семантика C++ `Insert(const T*, int, bool)`).
    pub fn insert_array_cloned(&mut self, items: &[T], b_insert_duplicates: bool)
    where
        T: Clone,
        E: BalanceListener,
    {
        for it in items {
            self.insert(it.clone(), b_insert_duplicates);
        }
    }

    /// `Find(search)`
    pub fn find(&self, search: &T) -> Index {
        let mut current = self.root;
        while current != INVALID_RBTREE_IDX {
            if self.less(search, self.element(current)) {
                current = self.left_child(current);
            } else if self.less(self.element(current), search) {
                current = self.right_child(current);
            } else {
                break;
            }
        }
        current
    }

    /// `FindFirst(search)` — первый inorder среди дубликатов.
    pub fn find_first(&self, search: &T) -> Index {
        let mut current = self.root;
        let mut best = INVALID_RBTREE_IDX;
        while current != INVALID_RBTREE_IDX {
            if self.less(search, self.element(current)) {
                current = self.left_child(current);
            } else if self.less(self.element(current), search) {
                current = self.right_child(current);
            } else {
                best = current;
                current = self.left_child(current);
            }
        }
        best
    }

    /// `FindClosest(search, criteria)` — ближайший >= / <= / == по флагам.
    pub fn find_closest(&self, search: &T, criteria: CompareOperands) -> Index {
        debug_assert!(
            (criteria & (k_EGreaterThan | k_ELessThan)) ^ (k_EGreaterThan | k_ELessThan) != 0,
            "FindClosest: одновременно > и < запрещены (Assert)"
        );
        let mut current = self.root;
        let mut best = INVALID_RBTREE_IDX;
        while current != INVALID_RBTREE_IDX {
            if self.less(search, self.element(current)) {
                if criteria & k_EGreaterThan != 0 {
                    best = current;
                }
                current = self.left_child(current);
            } else if self.less(self.element(current), search) {
                if criteria & k_ELessThan != 0 {
                    best = current;
                }
                current = self.right_child(current);
            } else if criteria & k_EEqual != 0 {
                best = current;
                break;
            } else if criteria & k_EGreaterThan != 0 {
                current = self.right_child(current);
            } else if criteria & k_ELessThan != 0 {
                current = self.left_child(current);
            }
        }
        best
    }

    /// `HasElement(search)`
    pub fn has_element(&self, search: &T) -> bool {
        self.find(search) != INVALID_RBTREE_IDX
    }

}

/// `Link`/`Reinsert` для `T: Clone`: в C++ `Link` читает `Element(elem)` по
/// const& и ищет позицию, не владея значением; в Rust глубокий поиск по
/// ссылке на элемент внутри дерева сделал бы borrow невозможным, поэтому
/// значение клонируется на время поиска (семантика та же).
impl<T, L, E> CUtlRBTree<T, L, E>
where
    T: Clone,
    L: LessFunc<T>,
    E: BalanceListener,
{
    /// `Link(elem)` — перелинковать элемент после смены ключа.
    pub fn link(&mut self, elem: Index) {
        if elem != INVALID_RBTREE_IDX {
            let value = self.element(elem).clone();
            let (parent, leftchild, _dup) = self.find_insertion_position(&value, false);
            self.link_to_parent(elem, parent, leftchild);
        }
    }
    /// `Reinsert(elem)` = Unlink + Link.
    pub fn reinsert(&mut self, elem: Index) {
        self.unlink(elem);
        self.link(elem);
    }
}

// --- удаление / очистка -----------------------------------------------------
impl<T, L, E> CUtlRBTree<T, L, E>
where
    E: BalanceListener,
{
    /// `RemoveAt(i)`
    pub fn remove_at(&mut self, elem: Index) {
        assert!(self.is_valid_index(elem), "CUtlRBTree::RemoveAt: невалидный индекс");
        if self.is_valid_index(elem) {
            self.unlink(elem);
            self.free_node(elem);
            self.num_elements -= 1;
        }
    }

    /// `Remove(search)`
    pub fn remove(&mut self, search: &T) -> bool
    where
        L: LessFunc<T>,
    {
        let node = self.find(search);
        if node != INVALID_RBTREE_IDX {
            self.remove_at(node);
            true
        } else {
            false
        }
    }

    /// `RemoveAll()` — строка-в-строку: обратный проход по слотам,
    /// free-list получается упорядоченным 0,1,2,...
    pub fn remove_all(&mut self) {
        let mut prev = INVALID_RBTREE_IDX;
        let mut i = self.total_elements - 1;
        while i >= 0 {
            let idx = i;
            if self.is_valid_index(idx) {
                self.elements[idx as usize].data = None;
            }
            self.set_right(idx, prev);
            self.set_left(idx, idx);
            prev = idx;
            i -= 1;
        }
        self.first_free = if self.total_elements != 0 { 0 } else { INVALID_RBTREE_IDX };
        self.root = INVALID_RBTREE_IDX;
        self.num_elements = 0;
    }

    /// `Purge()` — RemoveAll + освободить память арены.
    pub fn purge(&mut self) {
        self.remove_all();
        self.first_free = INVALID_RBTREE_IDX;
        self.total_elements = 0;
        self.elements.clear();
        self.elements.shrink_to_fit();
        self.num_allocated = 0;
    }

    /// `Swap(that)` — обмен арены, less, связей-счётчиков и листенера.
    pub fn swap(&mut self, that: &mut Self) {
        std::mem::swap(&mut self.elements, &mut that.elements);
        std::mem::swap(&mut self.less_func, &mut that.less_func);
        std::mem::swap(&mut self.root, &mut that.root);
        std::mem::swap(&mut self.num_elements, &mut that.num_elements);
        std::mem::swap(&mut self.first_free, &mut that.first_free);
        std::mem::swap(&mut self.total_elements, &mut that.total_elements);
        std::mem::swap(&mut self.sentinel, &mut that.sentinel);
        std::mem::swap(&mut self.listener, &mut that.listener);
        std::mem::swap(&mut self.num_allocated, &mut that.num_allocated);
        std::mem::swap(&mut self.grow_size, &mut that.grow_size);
    }
}

// --- итерация (inorder/preorder/postorder) ----------------------------------
impl<T, L, E> CUtlRBTree<T, L, E> {
    /// `_FirstInorder`
    pub fn first_inorder(&self) -> Index {
        let mut i = self.root;
        while self.left_child(i) != INVALID_RBTREE_IDX {
            i = self.left_child(i);
        }
        i
    }
    /// `_NextInorder`
    pub fn next_inorder(&self, mut i: Index) -> Index {
        debug_assert!(self.is_valid_index(i), "NextInorder: невалидный индекс");
        if self.right_child(i) != INVALID_RBTREE_IDX {
            i = self.right_child(i);
            while self.left_child(i) != INVALID_RBTREE_IDX {
                i = self.left_child(i);
            }
            return i;
        }
        let mut parent = self.parent(i);
        while self.is_right_child(i) {
            i = parent;
            if i == INVALID_RBTREE_IDX {
                break;
            }
            parent = self.parent(i);
        }
        parent
    }
    /// `_PrevInorder`
    pub fn prev_inorder(&self, mut i: Index) -> Index {
        debug_assert!(self.is_valid_index(i), "PrevInorder: невалидный индекс");
        if self.left_child(i) != INVALID_RBTREE_IDX {
            i = self.left_child(i);
            while self.right_child(i) != INVALID_RBTREE_IDX {
                i = self.right_child(i);
            }
            return i;
        }
        let mut parent = self.parent(i);
        while self.is_left_child(i) {
            i = parent;
            if i == INVALID_RBTREE_IDX {
                break;
            }
            parent = self.parent(i);
        }
        parent
    }
    /// `_LastInorder`
    pub fn last_inorder(&self) -> Index {
        let mut i = self.root;
        while self.right_child(i) != INVALID_RBTREE_IDX {
            i = self.right_child(i);
        }
        i
    }
    /// `FirstPreorder()` = root
    pub fn first_preorder(&self) -> Index {
        self.root
    }
    /// `_NextPreorder`
    pub fn next_preorder(&self, i: Index) -> Index {
        if self.left_child(i) != INVALID_RBTREE_IDX {
            return self.left_child(i);
        }
        if self.right_child(i) != INVALID_RBTREE_IDX {
            return self.right_child(i);
        }
        let mut parent = self.parent(i);
        let mut cur = i;
        while parent != INVALID_RBTREE_IDX {
            if self.is_left_child(cur) && self.right_child(parent) != INVALID_RBTREE_IDX {
                return self.right_child(parent);
            }
            cur = parent;
            parent = self.parent(parent);
        }
        INVALID_RBTREE_IDX
    }
    /// `PrevPreorder` — в C++ `Assert(0)`; здесь panic.
    pub fn prev_preorder(&self, _i: Index) -> Index {
        panic!("CUtlRBTree::PrevPreorder: не реализован (Assert(0) в оригинале)")
    }
    /// `_LastPreorder`
    pub fn last_preorder(&self) -> Index {
        let mut i = self.root;
        loop {
            while self.right_child(i) != INVALID_RBTREE_IDX {
                i = self.right_child(i);
            }
            if self.left_child(i) != INVALID_RBTREE_IDX {
                i = self.left_child(i);
            } else {
                break;
            }
        }
        i
    }
    /// `_FirstPostorder` (исправлена bool-проверка оригинала, см. шапку п.4).
    pub fn first_postorder(&self) -> Index {
        let mut i = self.root;
        while !self.is_leaf(i) {
            if self.left_child(i) != INVALID_RBTREE_IDX {
                i = self.left_child(i);
            } else {
                i = self.right_child(i);
            }
        }
        i
    }
    /// `_NextPostorder` (исправлены обе ошибки оригинала, см. шапку п.4).
    pub fn next_postorder(&self, i: Index) -> Index {
        let parent = self.parent(i);
        if parent == INVALID_RBTREE_IDX {
            return INVALID_RBTREE_IDX;
        }
        if self.is_right_child(i) {
            return parent;
        }
        if self.right_child(parent) == INVALID_RBTREE_IDX {
            return parent;
        }
        let mut cur = self.right_child(parent);
        while !self.is_leaf(cur) {
            if self.left_child(cur) != INVALID_RBTREE_IDX {
                cur = self.left_child(cur);
            } else {
                cur = self.right_child(cur);
            }
        }
        cur
    }

    /// `IteratorNext(i)` = NextInorder
    pub fn iterator_next(&self, i: Index) -> Index {
        self.next_inorder(i)
    }
    /// `IteratorPrev(i)`: INVALID → LastInorder, иначе PrevInorder.
    pub fn iterator_prev(&self, i: Index) -> Index {
        if i == INVALID_RBTREE_IDX {
            self.last_inorder()
        } else {
            self.prev_inorder(i)
        }
    }

    /// `Depth(node)` — рекурсивно, как в оригинале.
    pub fn depth_of(&self, node: Index) -> i32 {
        if node == INVALID_RBTREE_IDX {
            return 0;
        }
        let dr = self.depth_of(self.right_child(node));
        let dl = self.depth_of(self.left_child(node));
        dr.max(dl) + 1
    }
    /// `Depth()` — глубина от корня.
    pub fn depth(&self) -> i32 {
        self.depth_of(self.root)
    }

    /// `IsValid()` — не-параноидная версия оригинала (по умолчанию в C++):
    /// пустое дерево валидно; корень в границах и без родителя.
    pub fn is_valid(&self) -> bool {
        if self.count() == 0 {
            return true;
        }
        if self.root >= self.total_elements || self.parent(self.root) != INVALID_RBTREE_IDX {
            return false;
        }
        true
    }

    /// `UTLTREE_PARANOID`-ветка `_IsValid` — полная проверка:
    /// free-list, счётчики, parent-ссылки детей, «красное-красное»,
    /// `right != left` для живых узлов.
    pub fn is_valid_paranoid(&self) -> bool {
        if !self.is_valid() {
            return false;
        }
        if self.count() == 0 {
            return true;
        }
        // free list
        let mut num_free: i32 = 0;
        let mut curr = self.first_free;
        while curr != INVALID_RBTREE_IDX {
            num_free += 1;
            if curr < 0 || curr >= self.total_elements {
                return false;
            }
            curr = self.right_child(curr);
        }
        if self.total_elements - num_free != self.num_elements {
            return false;
        }
        let mut num_free2: i32 = 0;
        let mut c: Index = 0;
        while c < self.total_elements {
            if !self.is_valid_index(c) {
                num_free2 += 1;
            } else {
                let right = self.right_child(c);
                let left = self.left_child(c);
                if right == left && right != INVALID_RBTREE_IDX {
                    return false;
                }
                if right != INVALID_RBTREE_IDX {
                    if !self.is_valid_index(right) || self.parent(right) != c {
                        return false;
                    }
                    if self.is_red(c) && self.is_red(right) {
                        return false;
                    }
                }
                if left != INVALID_RBTREE_IDX {
                    if !self.is_valid_index(left) || self.parent(left) != c {
                        return false;
                    }
                    if self.is_red(c) && self.is_red(left) {
                        return false;
                    }
                }
            }
            c += 1;
        }
        num_free2 == num_free
    }

    /// Неупорядоченная итерация по слотам арены (аналог `ProxyTypeIterateUnordered`).
    pub fn iterate_unordered(&self) -> ProxyTypeIterateUnordered<'_, T, L, E> {
        ProxyTypeIterateUnordered { tree: self }
    }
    /// Inorder-итератор по индексам.
    pub fn inorder_iter(&self) -> InorderIter<'_, T, L, E> {
        let first = if self.count() == 0 { INVALID_RBTREE_IDX } else { self.first_inorder() };
        InorderIter { tree: self, current: first }
    }
    /// Preorder-итератор по индексам.
    pub fn preorder_iter(&self) -> PreorderIter<'_, T, L, E> {
        let first = if self.count() == 0 { INVALID_RBTREE_IDX } else { self.first_preorder() };
        PreorderIter { tree: self, current: first }
    }
    /// Postorder-итератор по индексам.
    pub fn postorder_iter(&self) -> PostorderIter<'_, T, L, E> {
        let first = if self.count() == 0 { INVALID_RBTREE_IDX } else { self.first_postorder() };
        PostorderIter { tree: self, current: first }
    }
    /// Значения в inorder-порядке (клон, если `T: Clone` — через collect вызывающего).
    pub fn inorder_indices(&self) -> Vec<Index> {
        let mut v = Vec::with_capacity(self.count() as usize);
        let mut cur = if self.count() == 0 { INVALID_RBTREE_IDX } else { self.first_inorder() };
        while cur != INVALID_RBTREE_IDX {
            v.push(cur);
            cur = self.next_inorder(cur);
        }
        v
    }
}

// --- proxy / итераторы -------------------------------------------------------

/// `ProxyTypeIterateUnordered`: в C++ это reinterpret_cast дерева; здесь
/// честная ссылка на дерево с той же семантикой (скан слотов по возрастанию).
pub struct ProxyTypeIterateUnordered<'a, T, L, E> {
    tree: &'a CUtlRBTree<T, L, E>,
}
impl<'a, T, L, E> ProxyTypeIterateUnordered<'a, T, L, E> {
    pub fn element(&self, i: Index) -> &T {
        self.tree.element(i)
    }
    pub fn iterator_next(&self, mut i: Index) -> Index {
        while {
            i += 1;
            i < self.tree.max_element()
        } {
            if self.tree.is_valid_index(i) {
                return i;
            }
        }
        INVALID_RBTREE_IDX
    }
}

pub struct InorderIter<'a, T, L, E> {
    tree: &'a CUtlRBTree<T, L, E>,
    current: Index,
}
impl<'a, T, L, E> Iterator for InorderIter<'a, T, L, E> {
    type Item = Index;
    fn next(&mut self) -> Option<Index> {
        if self.current == INVALID_RBTREE_IDX {
            return None;
        }
        let cur = self.current;
        self.current = self.tree.next_inorder(cur);
        Some(cur)
    }
}

pub struct PreorderIter<'a, T, L, E> {
    tree: &'a CUtlRBTree<T, L, E>,
    current: Index,
}
impl<'a, T, L, E> Iterator for PreorderIter<'a, T, L, E> {
    type Item = Index;
    fn next(&mut self) -> Option<Index> {
        if self.current == INVALID_RBTREE_IDX {
            return None;
        }
        let cur = self.current;
        self.current = self.tree.next_preorder(cur);
        Some(cur)
    }
}

pub struct PostorderIter<'a, T, L, E> {
    tree: &'a CUtlRBTree<T, L, E>,
    current: Index,
}
impl<'a, T, L, E> Iterator for PostorderIter<'a, T, L, E> {
    type Item = Index;
    fn next(&mut self) -> Option<Index> {
        if self.current == INVALID_RBTREE_IDX {
            return None;
        }
        let cur = self.current;
        self.current = self.tree.next_postorder(cur);
        Some(cur)
    }
}

// --- operator= / Clone / BDiffRBTrees ---------------------------------------
impl<T, L, E> CUtlRBTree<T, L, E>
where
    T: Clone,
    L: LessFunc<T>,
    E: BalanceListener,
{
    /// `operator=`: RemoveAll + EnsureCapacity + less другого дерева +
    /// пере-вставка всех элементов в линейном порядке слотов.
    /// (Листенер, как в C++, не копируется.)
    pub fn copy_from(&mut self, other: &Self)
    where
        L: Clone,
    {
        self.remove_all();
        self.ensure_capacity(other.count() as i32);
        self.less_func = other.less_func.clone();
        let mut i: Index = 0;
        while i < other.max_element() {
            if !other.is_valid_index(i) {
                i += 1;
                continue;
            }
            let v = other.element(i).clone();
            self.insert(v, true);
            i += 1;
        }
    }

    /// `BDiffRBTrees(base, compare, additions, deletions)`:
    /// multiset-слияние по inorder; additions = есть в compare, нет в base;
    /// deletions = есть в base, нет в compare. Без выходных деревьев —
    /// стоп на первом различии (с исправлением цикла оригинала, п.7).
    pub fn b_diff_rb_trees(
        base: &Self,
        compare: &Self,
        mut additions: Option<&mut Self>,
        mut deletions: Option<&mut Self>,
    ) -> bool
    where
        L: Clone,
    {
        let stop_on_first = additions.is_none() && deletions.is_none();
        if stop_on_first && base.count() != compare.count() {
            return true;
        }
        let base_less = base
            .less_func
            .as_ref()
            .expect("BDiffRBTrees: less-функция base не задана (Assert)")
            .clone();
        if let Some(a) = additions.as_deref_mut() {
            if a.less_func.is_none() {
                let _ = &base_less;
                a.less_func = Some(base_less.clone());
            }
        }
        if let Some(d) = deletions.as_deref_mut() {
            if d.less_func.is_none() {
                d.less_func = Some(base_less.clone());
            }
        }

        let base_vals: Vec<T> = base.inorder_indices().iter().map(|&i| base.element(i).clone()).collect();
        let comp_vals: Vec<T> =
            compare.inorder_indices().iter().map(|&i| compare.element(i).clone()).collect();

        let mut i = 0usize;
        let mut j = 0usize;
        let mut differ = false;
        while i < base_vals.len() || j < comp_vals.len() {
            let pb = base_vals.get(i);
            let pc = comp_vals.get(j);
            if pc.is_some() && pb.is_none_or(|b| base_less.less(pc.unwrap(), b)) {
                if let Some(a) = additions.as_deref_mut() {
                    a.insert(pc.unwrap().clone(), true);
                }
                differ = true;
                j += 1;
            } else if pb.is_some() && pc.is_none_or(|c| base_less.less(pb.unwrap(), c)) {
                if let Some(d) = deletions.as_deref_mut() {
                    d.insert(pb.unwrap().clone(), true);
                }
                differ = true;
                i += 1;
            } else {
                i += 1;
                j += 1;
            }
            if differ && stop_on_first {
                break;
            }
        }
        differ
    }

    /// CamelCase-алиас оригинала.
    #[allow(non_snake_case)]
    pub fn BDiffRBTrees(
        base: &Self,
        compare: &Self,
        additions: Option<&mut Self>,
        deletions: Option<&mut Self>,
    ) -> bool
    where
        L: Clone,
    {
        Self::b_diff_rb_trees(base, compare, additions, deletions)
    }
}

impl<T, L, E> Clone for CUtlRBTree<T, L, E>
where
    T: Clone,
    L: Clone,
    E: Clone,
{
    /// Глубокая копия арены как есть (слоты/индексы сохраняются —
    /// в отличие от `operator=`, который пере-вставляет).
    fn clone(&self) -> Self {
        CUtlRBTree {
            sentinel: self.sentinel,
            root: self.root,
            num_elements: self.num_elements,
            first_free: self.first_free,
            total_elements: self.total_elements,
            elements: self.elements.clone(),
            num_allocated: self.num_allocated,
            grow_size: self.grow_size,
            less_func: self.less_func.clone(),
            listener: self.listener.clone(),
        }
    }
}

impl<T: Debug, L, E> Debug for CUtlRBTree<T, L, E> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CUtlRBTree")
            .field("count", &self.count())
            .field("root", &self.root)
            .field("inorder", &self.inorder_indices())
            .finish()
    }
}

/// Утилита из тестов источника: очередь для обхода (не из оригинала, helper).
#[doc(hidden)]
pub fn _unused(_q: VecDeque<Index>) {}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn default_tree(vals: &[i32]) -> CUtlRBTree<i32> {
        let mut t = CUtlRBTree::with_default_less(0, 0);
        for &v in vals {
            t.insert(v, true);
        }
        t
    }

    fn inorder_vals<T, L, E>(t: &CUtlRBTree<T, L, E>) -> Vec<Index> {
        t.inorder_iter().collect()
    }

    #[derive(Default, Clone, Debug)]
    struct CountingListener {
        rot_left: usize,
        rot_right: usize,
        links: usize,
        pre_unlink: usize,
        relink: usize,
    }
    impl BalanceListener for CountingListener {
        fn on_rotate_left(&mut self, _n: Index, _r: Index) {
            self.rot_left += 1;
        }
        fn on_rotate_right(&mut self, _n: Index, _l: Index) {
            self.rot_right += 1;
        }
        fn on_link_to_parent(&mut self, _n: Index) {
            self.links += 1;
        }
        fn on_pre_unlink(&mut self, _n: Index) {
            self.pre_unlink += 1;
        }
        fn on_relink_successor(&mut self, _n: Index) {
            self.relink += 1;
        }
    }

    struct Lcg(u64);
    impl Lcg {
        fn next(&mut self) -> u64 {
            self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            self.0 >> 33
        }
    }

    // --- базовая функциональность -------------------------------------------

    #[test]
    fn empty_tree() {
        let t: CUtlRBTree<i32> = CUtlRBTree::with_default_less(0, 0);
        assert_eq!(t.count(), 0);
        assert_eq!(t.root(), INVALID_RBTREE_IDX);
        assert_eq!(t.first_inorder(), INVALID_RBTREE_IDX);
        assert_eq!(t.last_inorder(), INVALID_RBTREE_IDX);
        assert_eq!(t.depth(), 0);
        assert!(t.is_valid() && t.is_valid_paranoid());
        assert_eq!(t.find(&5), INVALID_RBTREE_IDX);
    }

    #[test]
    fn insert_find_inorder_sorted() {
        let t = default_tree(&[5, 3, 8, 1, 4, 7, 9, 2, 6, 0]);
        assert_eq!(t.count(), 10);
        let vals: Vec<i32> = t.inorder_iter().map(|i| t[i]).collect();
        assert_eq!(vals, vec![0, 1, 2, 3, 4, 5, 6, 7, 8, 9]);
        for v in 0..10 {
            assert_ne!(t.find(&v), INVALID_RBTREE_IDX);
            assert!(t.has_element(&v));
        }
        assert_eq!(t.find(&42), INVALID_RBTREE_IDX);
        assert!(t.is_valid_paranoid());
        // prev inorder обратен next
        let mut rev = vec![];
        let mut cur = t.last_inorder();
        while cur != INVALID_RBTREE_IDX {
            rev.push(t[cur]);
            cur = t.prev_inorder(cur);
        }
        assert_eq!(rev, vec![9, 8, 7, 6, 5, 4, 3, 2, 1, 0]);
        // iterator_prev(INVALID) = last
        assert_eq!(t.iterator_prev(INVALID_RBTREE_IDX), t.last_inorder());
        assert_eq!(t.iterator_next(t.first_inorder()), t.next_inorder(t.first_inorder()));
    }

    #[test]
    fn root_black_and_no_red_red() {
        let t = default_tree(&[10, 5, 15, 3, 7, 12, 18, 1, 4, 6, 8, 11, 13, 17, 20]);
        assert_eq!(t.node_color(t.root()), NodeColor::Black);
        assert!(t.is_valid_paranoid());
        assert!(t.depth() <= 6, "глубина {}, ожидалась логарифмическая", t.depth());
    }

    #[test]
    fn duplicates_semantics() {
        let t = default_tree(&[5, 5, 5, 3, 3]);
        assert_eq!(t.count(), 5);
        let first = t.find_first(&5);
        assert_ne!(first, INVALID_RBTREE_IDX);
        assert_eq!(t.element(first), &5);
        // first inorder среди дубликатов: prev от него уже не 5
        let p = t.prev_inorder(first);
        assert!(p == INVALID_RBTREE_IDX || t.element(p) != &5);

        // insert без дубликатов обновляет значение на месте.
        // (ключи-строки: видно обновление)
        let mut ts: CUtlRBTree<String, fn(&String, &String) -> bool> =
            CUtlRBTree::with_default_less(0, 0);
        ts.insert("b".to_string(), true);
        let idx = ts.insert("a".to_string(), true);
        let idx2 = ts.insert("a".to_string(), false);
        assert_eq!(idx, idx2);
        assert_eq!(ts.count(), 2);

        // InsertIfNotFound / FindOrInsert
        let mut u = default_tree(&[1, 2, 3]);
        assert_eq!(u.insert_if_not_found(2), INVALID_RBTREE_IDX);
        assert_eq!(u.count(), 3);
        let n = u.insert_if_not_found(4);
        assert_ne!(n, INVALID_RBTREE_IDX);
        assert_eq!(u.count(), 4);
        let fe = u.find_or_insert(3);
        assert_eq!(u.element(fe), &3);
        assert_eq!(u.count(), 4);
        let ne = u.find_or_insert(9);
        assert_eq!(u.element(ne), &9);
        assert_eq!(u.count(), 5);
    }

    #[test]
    fn insert_array_and_remove() {
        let mut t: CUtlRBTree<i32> = CUtlRBTree::with_default_less(0, 0);
        t.insert_array_cloned(&[4, 2, 6, 1, 3, 5, 7], true);
        assert_eq!(t.count(), 7);
        assert!(t.remove(&4));
        assert!(!t.remove(&4));
        assert!(!t.has_element(&4));
        let vals: Vec<i32> = t.inorder_iter().map(|i| t[i]).collect();
        assert_eq!(vals, vec![1, 2, 3, 5, 6, 7]);
        assert!(t.is_valid_paranoid());
        // remove_at по индексу
        let f = t.first_inorder();
        t.remove_at(f);
        assert_eq!(t.count(), 5);
        assert!(t.is_valid_paranoid());
    }

    #[test]
    fn find_closest_criteria() {
        let t = default_tree(&[10, 20, 30, 40, 50]);
        // >= 25 -> 30
        let i = t.find_closest(&25, k_EGreaterThanOrEqualTo);
        assert_eq!(t.element(i), &30);
        // <= 25 -> 20
        let i = t.find_closest(&25, k_ELessThanOrEqualTo);
        assert_eq!(t.element(i), &20);
        // строго > с точным попаданием пропускает равное
        let i = t.find_closest(&30, k_EGreaterThan);
        assert_eq!(t.element(i), &40);
        // строго < с точным попаданием
        let i = t.find_closest(&30, k_ELessThan);
        assert_eq!(t.element(i), &20);
        // == несуществующее -> INVALID
        assert_eq!(t.find_closest(&25, k_EEqual), INVALID_RBTREE_IDX);
        assert_eq!(t.element(t.find_closest(&30, k_EEqual)), &30);
    }

    #[test]
    fn traversal_pre_post() {
        let t = default_tree(&[8, 4, 12, 2, 6, 10, 14, 1, 3, 5, 7, 9, 11, 13, 15]);
        let pre: Vec<i32> = t.preorder_iter().map(|i| t[i]).collect();
        assert_eq!(pre.len(), 15);
        assert_eq!(pre[0], t[t.root()]);
        // last preorder достижим
        let last = t.last_preorder();
        assert!(t.is_valid_index(last));
        let mut cnt = 1;
        let mut cur = t.first_preorder();
        while cur != last {
            cur = t.next_preorder(cur);
            assert_ne!(cur, INVALID_RBTREE_IDX);
            cnt += 1;
        }
        assert_eq!(cnt, 15);
        // postorder: корень последний, все 15 уникальны
        let post: Vec<i32> = t.postorder_iter().map(|i| t[i]).collect();
        assert_eq!(post.len(), 15);
        assert_eq!(*post.last().unwrap(), t[t.root()]);
        let mut sorted = post.clone();
        sorted.sort();
        assert_eq!(sorted, (1..=15).collect::<Vec<_>>());
        // first postorder — лист
        assert!(t.is_leaf(t.first_postorder()));
    }

    #[test]
    fn free_list_reuse_and_remove_all_order() {
        let mut t = default_tree(&[1, 2, 3, 4, 5]);
        let victim = t.find(&3);
        t.remove_at(victim);
        // удалённый слот помечен left == self
        assert!(!t.is_valid_index(victim));
        // NewNode переиспользует именно его (голова free-list)
        let reused = t.new_node(false);
        assert_eq!(reused, victim);
        t.set_element(reused, 99);
        // RemoveAll: free-list упорядочен 0,1,2,...
        t.remove_all();
        assert_eq!(t.count(), 0);
        assert_eq!(t.first_free(), 0);
        assert_eq!(t.right_child(0), 1);
        assert_eq!(t.right_child(1), 2);
        assert!(t.is_valid());
        // повторное наполнение снова идёт по слотам 0.. (NewNode берёт голову)
        let a = t.new_node(false);
        assert_eq!(a, 0);
    }

    #[test]
    fn purge_releases_arena() {
        let mut t = default_tree(&[1, 2, 3, 4, 5, 6, 7, 8]);
        assert!(t.num_allocated() > 0);
        t.purge();
        assert_eq!(t.count(), 0);
        assert_eq!(t.max_element(), 0);
        assert_eq!(t.num_allocated(), 0);
        assert_eq!(t.first_free(), INVALID_RBTREE_IDX);
        t.insert(10, true);
        assert_eq!(t.count(), 1);
    }

    #[test]
    fn growth_first_alloc_one_then_double() {
        let mut t: CUtlRBTree<i32> = CUtlRBTree::with_default_less(0, 0);
        assert_eq!(t.num_allocated(), 0);
        t.insert(1, true);
        assert_eq!(t.num_allocated(), 1);
        t.insert(2, true);
        assert_eq!(t.num_allocated(), 2);
        t.insert(3, true);
        assert_eq!(t.num_allocated(), 4);
        t.ensure_capacity(20);
        assert!(t.num_allocated() >= 20);
        assert!(t.CubAllocated() >= 20 * std::mem::size_of::<Node<i32>>());
    }

    #[test]
    fn grow_size_step() {
        let mut t: CUtlRBTree<i32> = CUtlRBTree::with_default_less(3, 0);
        t.insert(1, true);
        assert_eq!(t.num_allocated(), 3);
    }

    #[test]
    fn swap_and_copy_from() {
        let mut a = default_tree(&[1, 2, 3]);
        let mut b = default_tree(&[9, 8]);
        a.swap(&mut b);
        let va: Vec<i32> = a.inorder_iter().map(|i| a[i]).collect();
        let vb: Vec<i32> = b.inorder_iter().map(|i| b[i]).collect();
        assert_eq!(va, vec![8, 9]);
        assert_eq!(vb, vec![1, 2, 3]);

        let mut c = default_tree(&[100]);
        c.copy_from(&a);
        let vc: Vec<i32> = c.inorder_iter().map(|i| c[i]).collect();
        assert_eq!(vc, vec![8, 9]);
        assert!(c.is_valid_paranoid());
    }

    #[test]
    fn clone_keeps_indices() {
        let a = default_tree(&[5, 1, 9, 3]);
        let b = a.clone();
        assert_eq!(b.count(), a.count());
        assert_eq!(b.root(), a.root());
        for i in a.inorder_iter() {
            assert_eq!(b.element(i), a.element(i));
        }
    }

    #[test]
    fn bdiff_additions_deletions() {
        let base = default_tree(&[1, 2, 3, 4]);
        let comp = default_tree(&[2, 3, 5, 6]);
        let mut add: CUtlRBTree<i32> = CUtlRBTree::with_default_less(0, 0);
        let mut del: CUtlRBTree<i32> = CUtlRBTree::with_default_less(0, 0);
        let differs = CUtlRBTree::b_diff_rb_trees(&base, &comp, Some(&mut add), Some(&mut del));
        assert!(differs);
        let va: Vec<i32> = add.inorder_iter().map(|i| add[i]).collect();
        let vd: Vec<i32> = del.inorder_iter().map(|i| del[i]).collect();
        assert_eq!(va, vec![5, 6]);
        assert_eq!(vd, vec![1, 4]);
        // без выходных деревьев
        assert!(CUtlRBTree::b_diff_rb_trees(&base, &comp, None, None));
        let same1 = default_tree(&[7, 8]);
        let same2 = default_tree(&[8, 7]);
        assert!(!CUtlRBTree::b_diff_rb_trees(&same1, &same2, None, None));
    }

    #[test]
    fn listener_events_fire() {
        let listener = CountingListener::default();
        let mut t: CUtlRBTree<i32, fn(&i32, &i32) -> bool, CountingListener> =
            CUtlRBTree::with_listener(listener);
        t.set_less_func(|a: &i32, b: &i32| a < b);
        for v in [5, 3, 8, 1, 4, 7, 9, 2, 6, 0, 11, 10, 12] {
            t.insert(v, true);
        }
        assert!(t.listener().links >= 13);
        let victim = t.find(&5);
        t.remove_at(victim);
        assert_eq!(t.listener().pre_unlink, 1);
        // relink преемника — только когда у удаляемого два ребёнка и преемник другой
        assert_eq!(t.listener().links, 13);
        assert!(t.is_valid_paranoid());
    }

    #[test]
    fn forward_listener_to_target() {
        let inner = CountingListener::default();
        let fwd = RBTreeBalanceListener::with_target(inner);
        let mut t: CUtlRBTree<i32, fn(&i32, &i32) -> bool, RBTreeBalanceListener<CountingListener>> =
            CUtlRBTree::with_listener(fwd);
        t.set_less_func(|a: &i32, b: &i32| a < b);
        for v in [2, 1, 3] {
            t.insert(v, true);
        }
        assert_eq!(t.listener().target.as_ref().unwrap().links, 3);
        // пустой форвардер не падает
        let empty_fwd: RBTreeBalanceListener<CountingListener> = RBTreeBalanceListener::new();
        let mut t2: CUtlRBTree<i32, fn(&i32, &i32) -> bool, RBTreeBalanceListener<CountingListener>> =
            CUtlRBTree::with_listener(empty_fwd);
        t2.set_less_func(|a: &i32, b: &i32| a < b);
        t2.insert(1, true);
        assert_eq!(t2.count(), 1);
    }

    #[test]
    fn reinsert_after_key_mutation() {
        let mut t = default_tree(&[1, 2, 3, 4, 5, 6, 7]);
        let idx = t.find(&2);
        *t.element_mut(idx) = 100;
        t.reinsert(idx);
        let vals: Vec<i32> = t.inorder_iter().map(|i| t[i]).collect();
        assert_eq!(vals, vec![1, 3, 4, 5, 6, 7, 100]);
        assert!(t.is_valid_paranoid());
    }

    #[test]
    fn linear_index_and_unordered_proxy() {
        let t = default_tree(&[30, 10, 20, 40]);
        // linear index в порядке слотов = порядке вставки тут (нет удалений)
        for k in 0..t.count() as Index {
            assert!(t.is_valid_linear_index(k));
        }
        assert!(!t.is_valid_linear_index(-1));
        assert!(!t.is_valid_linear_index(4));
        let first_linear = t.element_by_linear_index(0);
        assert_eq!(*first_linear, 30);
        // unordered proxy: следующие валидные слоты
        let proxy = t.iterate_unordered();
        let mut seen = Vec::new();
        let mut cur = INVALID_RBTREE_IDX;
        loop {
            cur = proxy.iterator_next(cur);
            if cur == INVALID_RBTREE_IDX {
                break;
            }
            seen.push(*proxy.element(cur));
        }
        assert_eq!(seen.len(), 4);
    }

    #[test]
    fn custom_less_reverse_order() {
        let mut t: CUtlRBTree<i32, CDefLessReverse<i32>> =
            CUtlRBTree::with_less(CDefLessReverse::new());
        for v in [1, 2, 3, 4] {
            t.insert(v, true);
        }
        let vals: Vec<i32> = t.inorder_iter().map(|i| t[i]).collect();
        assert_eq!(vals, vec![4, 3, 2, 1]);
        assert!(t.find(&2) != INVALID_RBTREE_IDX);
        assert!(t.is_valid_paranoid());
    }

    #[test]
    fn def_less_struct_and_fn_ptr() {
        let mut t: CUtlRBTree<i32, CDefLess<i32>> = CUtlRBTree::with_less(CDefLess::new());
        for v in [3, 1, 2] {
            t.insert(v, true);
        }
        assert_eq!(t.inorder_iter().map(|i| t[i]).collect::<Vec<_>>(), vec![1, 2, 3]);
        assert_eq!(CDefLess::<i32>::new().always_valid(), false); // operator! == false
    }

    #[test]
    fn string_trees() {
        let mut t: CUtlRBTree<&str, CDefStringLess> = CUtlRBTree::with_less(CDefStringLess::new());
        for s in ["pear", "apple", "kiwi"] {
            t.insert(s, true);
        }
        let vals: Vec<&str> = t.inorder_iter().map(|i| t[i]).collect();
        assert_eq!(vals, vec!["apple", "kiwi", "pear"]);

        let mut tc: CUtlRBTree<&str, CDefCaselessStringLess> =
            CUtlRBTree::with_less(CDefCaselessStringLess::new());
        for s in ["banana", "Apple", "cherry"] {
            tc.insert(s, true);
        }
        let vals: Vec<&str> = tc.inorder_iter().map(|i| tc[i]).collect();
        assert_eq!(vals, vec!["Apple", "banana", "cherry"]);
        assert!(tc.has_element(&"APPLE"));
    }

    #[test]
    fn string_less_helpers() {
        assert!(string_less_than("abc", "abd"));
        assert!(!string_less_than("abd", "abc"));
        assert!(caseless_string_less_than("apple", "Banana"));
        assert!(!caseless_string_less_than("Banana", "apple"));
        // ignore slashes: a/b == a\b по порядку (не less в обе стороны)
        assert!(!caseless_string_less_than_ignore_slashes("a/b", "a\\b"));
        assert!(!caseless_string_less_than_ignore_slashes("a\\b", "a/b"));
        assert!(caseless_string_less_than_ignore_slashes("dir/file", "dir/gile"));
        assert!(caseless_string_less_than_ignore_slashes("ab", "abc"));
        assert!(!caseless_string_less_than_ignore_slashes("abc", "ab"));
    }

    #[test]
    fn insert_at_container_style() {
        // Сценарий «container on top»: FindInsertionPosition + InsertAt + set.
        let mut t = default_tree(&[10, 20, 30]);
        let (parent, leftchild, dup) = t.find_insertion_position(&25, true);
        assert!(!dup);
        let n = t.insert_at(parent, leftchild, false);
        t.set_element(n, 25);
        let vals: Vec<i32> = t.inorder_iter().map(|i| t[i]).collect();
        assert_eq!(vals, vec![10, 20, 25, 30]);
        assert!(t.is_valid_paranoid());
    }

    #[test]
    fn stress_insert_remove_invariants() {
        let mut rng = Lcg(0x1234_5678_9abc_def0);
        let mut t: CUtlRBTree<i32> = CUtlRBTree::with_default_less(0, 0);
        // мультисэт: Insert(..., true) разрешает дубликаты значений
        let mut counts: std::collections::BTreeMap<i32, usize> = std::collections::BTreeMap::new();
        let mut total = 0usize;
        for step in 0..3000 {
            if step % 3 == 2 {
                let k = (rng.next() % 400) as i32;
                let was = counts.get(&k).copied().unwrap_or(0);
                let removed = t.remove(&k);
                assert_eq!(removed, was > 0, "step {step} remove {k}");
                if was > 0 {
                    if was == 1 { counts.remove(&k); } else { counts.insert(k, was - 1); }
                    total -= 1;
                }
            } else {
                let k = (rng.next() % 400) as i32;
                t.insert(k, true);
                *counts.entry(k).or_insert(0) += 1;
                total += 1;
            }
            assert_eq!(t.count() as usize, total, "step {step}");
            assert!(t.is_valid_paranoid(), "step {step}: параноидная валидность");
            if step % 97 == 0 {
                let vals: Vec<i32> = t.inorder_iter().map(|i| t[i]).collect();
                assert!(vals.windows(2).all(|w| w[0] <= w[1]), "step {step}: inorder не отсортирован");
                let mut expect: Vec<i32> = Vec::new();
                for (k, c) in &counts { for _ in 0..*c { expect.push(*k); } }
                assert_eq!(vals, expect, "step {step}");
            }
        }
    }




    #[test]
    fn diag_remove2_dump() {
        let mut t3 = default_tree(&[8,4,12,2,6,10,14,1,3,5,7,9,11,13,15]);
        for v in [1,3,5,7,9,11,13,15] { t3.remove(&v); }
        fn dump<T: std::fmt::Debug + Clone + PartialEq, L, E>(t: &CUtlRBTree<T, L, E>, n: Index, ind: &str) {
            if n == INVALID_RBTREE_IDX { return; }
            println!("{ind}{n} val={:?} col={:?} parent={} L={} R={}", t.element(n), t.node_color(n), t.parent(n), t.left_child(n), t.right_child(n));
            dump(t, t.left_child(n), &format!("{ind}  "));
            dump(t, t.right_child(n), &format!("{ind}  "));
        }
        let idx2 = t3.find(&2);
        println!("узел 2: idx={idx2} col={:?} parent={} L={} R={}", t3.node_color(idx2), t3.parent(idx2), t3.left_child(idx2), t3.right_child(idx2));
        println!("root={} val={:?}", t3.root(), t3.element(t3.root()));
        dump(&t3, t3.root(), "");
        t3.remove(&2);
        println!("--- после remove 2: valid_paranoid={}", t3.is_valid_paranoid());
        dump(&t3, t3.root(), "");
        // free list
        let mut cur = t3.first_free();
        print!("free-list:");
        while cur != INVALID_RBTREE_IDX { print!(" {cur}"); cur = t3.right_child(cur); }
        println!();
        let _ = (idx2,);
    }

    #[test]
    fn diag_single_removals() {
        fn bh<T, L, E>(t: &CUtlRBTree<T, L, E>, n: Index) -> Option<i32> {
            if n == INVALID_RBTREE_IDX { return Some(1); }
            let l = bh(t, t.left_child(n))?;
            let r = bh(t, t.right_child(n))?;
            if l != r { return None; }
            Some(l + if t.node_color(n) == NodeColor::Black { 1 } else { 0 })
        }
        for trial in 0..40 {
            let mut rng = Lcg(1000+trial);
            let vals: Vec<i32> = (0..31).map(|_| (rng.next()%500) as i32).collect();
            for v in vals {
                let mut t = default_tree(&[8,4,12,2,6,10,14,1,3,5,7,9,11,13,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31]);
                let idx = t.find(&v);
                if idx==INVALID_RBTREE_IDX { continue; }
                let col = t.node_color(idx);
                let lc = t.left_child(idx); let rc = t.right_child(idx);
                let before = bh(&t, t.root());
                t.remove_at(idx);
                let after = bh(&t, t.root());
                if before.is_some() && after.is_none() {
                    // классифицируем: сколько детей, цвет
                    let nkids = (lc!=INVALID_RBTREE_IDX) as i32 + (rc!=INVALID_RBTREE_IDX) as i32;
                    println!("trial {trial} val {v}: цвет={col:?} детей={nkids} bh {before:?}->{after:?} valid={}", t.is_valid_paranoid());
                }
                let _ = v;
            }
        }
    }

    #[test]
    fn diag_first_break() {
        fn bh<T, L, E>(t: &CUtlRBTree<T, L, E>, n: Index) -> Option<i32> {
            if n == INVALID_RBTREE_IDX { return Some(1); }
            let l = bh(t, t.left_child(n))?;
            let r = bh(t, t.right_child(n))?;
            if l != r { return None; }
            Some(l + if t.node_color(n) == NodeColor::Black { 1 } else { 0 })
        }
        // только вставки (случайные)
        let mut rng = Lcg(99);
        let mut t: CUtlRBTree<i32> = CUtlRBTree::with_default_less(0, 0);
        let mut bad_ins = None;
        for step in 0..800 {
            let k = (rng.next() % 200) as i32;
            t.insert(k, true);
            if bh(&t, t.root()).is_none() && bad_ins.is_none() { bad_ins = Some((step, k)); }
        }
        println!("только вставки: первое нарушение bh = {:?}", bad_ins);
        // вставки отсортированные
        let mut t2: CUtlRBTree<i32> = CUtlRBTree::with_default_less(0, 0);
        let mut bad2 = None;
        for k in 0..500 {
            t2.insert(k, true);
            if bh(&t2, t2.root()).is_none() && bad2.is_none() { bad2 = Some(k); }
        }
        println!("сортированные вставки: первое нарушение bh = {:?}", bad2);
        // удаление одного листа
        let mut t3 = default_tree(&[8,4,12,2,6,10,14,1,3,5,7,9,11,13,15]);
        println!("bh до удалений: {:?}", bh(&t3, t3.root()));
        for v in [1,3,5,7,9,11,13,15,2,6,10,14,4,12,8] {
            t3.remove(&v);
            println!("после remove {v}: bh={:?} count={} valid={}", bh(&t3, t3.root()), t3.count(), t3.is_valid_paranoid());
        }
    }

    #[test]
    fn black_height_diagnostic() {
        // Диагностика (не жёсткий assert_inv ниже): считаем расхождения black-height.
        fn bh<T, L, E>(t: &CUtlRBTree<T, L, E>, n: Index) -> Option<i32> {
            if n == INVALID_RBTREE_IDX { return Some(1); } // NIL чёрный
            let l = bh(t, t.left_child(n))?;
            let r = bh(t, t.right_child(n))?;
            if l != r { return None; }
            Some(l + if t.node_color(n) == NodeColor::Black { 1 } else { 0 })
        }
        let mut rng = Lcg(99);
        let mut t: CUtlRBTree<i32> = CUtlRBTree::with_default_less(0, 0);
        let mut bad = 0;
        for step in 0..800 {
            if step % 3 == 2 {
                let k = (rng.next() % 200) as i32;
                t.remove(&k);
            } else {
                t.insert((rng.next() % 200) as i32, true);
            }
            if bh(&t, t.root()).is_none() { bad += 1; }
        }
        println!("black-height нарушений на шагах: {bad}/800");
    }

    #[test]
    fn stress_remove_all_sorted() {
        // Последовательная вставка в уже отсортированном порядке —
        // худший случай для несбалансированного BST.
        let mut t: CUtlRBTree<i32> = CUtlRBTree::with_default_less(0, 0);
        for v in 0..500 {
            t.insert(v, true);
        }
        assert!(t.depth() <= 18, "глубина {} > 2*log2(501)", t.depth());
        assert!(t.is_valid_paranoid());
        for v in (0..500).step_by(2) {
            assert!(t.remove(&v));
            assert!(t.is_valid_paranoid(), "после удаления {v}");
        }
        let vals: Vec<i32> = t.inorder_iter().map(|i| t[i]).collect();
        assert_eq!(vals.len(), 250);
        assert!(vals.windows(2).all(|w| w[0] < w[1]));
        assert!(t.is_valid_paranoid());
    }

    #[test]
    fn subtree_accessors() {
        let t = default_tree(&[20, 10, 30, 5, 15, 25, 35]);
        let r = t.root();
        assert!(t.is_root(r));
        assert_eq!(t.parent(r), INVALID_RBTREE_IDX);
        let l = t.left_child(r);
        let rr = t.right_child(r);
        assert_ne!(l, INVALID_RBTREE_IDX);
        assert_ne!(rr, INVALID_RBTREE_IDX);
        assert!(t.is_left_child(l));
        assert!(t.is_right_child(rr));
        assert_eq!(t.parent(l), r);
        // глубина поддерева = глубина родителя минус ...
        assert_eq!(t.depth_of(INVALID_RBTREE_IDX), 0);
        assert!(t.depth_of(r) >= 2);
        // sentinel-семантика
        assert_eq!(t.left_child(INVALID_RBTREE_IDX), INVALID_RBTREE_IDX);
        assert_eq!(t.node_color(INVALID_RBTREE_IDX), NodeColor::Black);
        assert!(!t.is_valid_index(INVALID_RBTREE_IDX));
    }

    #[test]
    fn set_less_only_once() {
        let mut t: CUtlRBTree<i32> = CUtlRBTree::empty();
        assert!(!t.has_less_func());
        t.set_less_func(|a: &i32, b: &i32| a < b);
        assert!(t.has_less_func());
        let cell = Cell::new(false);
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            t.set_less_func(|a: &i32, b: &i32| a < b);
            cell.set(true);
        }));
        assert!(result.is_err());
        assert!(!cell.get());
    }

    #[test]
    fn prev_preorder_panics() {
        let t = default_tree(&[1, 2, 3]);
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _ = t.prev_preorder(t.root());
        }));
        assert!(r.is_err());
    }

    #[test]
    fn default_trait_empty() {
        let t: CUtlRBTree<i32> = Default::default();
        assert_eq!(t.count(), 0);
        assert!(!t.has_less_func());
    }

    #[test]
    fn inorder_indices_len_matches_count() {
        let t = default_tree(&[9, 4, 6, 2, 8]);
        assert_eq!(t.inorder_indices().len(), 5);
        let _ = inorder_vals(&t);
    }
}
