//! Порт `xash3d/vgui_support/utlrbtree.h` (1289 строк) — `CUtlRBTree`, PASS 1.
//!
//! Красно-чёрное дерево Valve/Source поверх собственного пула слотов
//! (`CUtlMemory<Node_t>` + free-list через `m_Right`/`m_Left == self`),
//! ключ целиком равен элементу, порядок задаёт внешний `LessFunc`.
//!
//! # Соответствие C++ → Rust
//! - `CUtlRBTree<T, I=unsigned short>` → [`CUtlRBTree<T, I=u16>`];
//!   `I` ограничен трейтом [`RbtreeIndex`] (unsigned int-типы; `u16` по умолчанию).
//! - `LessFunc_t` (`bool(*)(T const&, T const&)`) → [`LessFunc<T>`]
//!   (`Option<fn(&T,&T)->bool>` внутри).
//! - `CDefOps<T>::LessFunc` → [`default_less`] / [`CDefOps::less_func`]
//!   (`T: PartialOrd`); `StringLessThan`/`CaselessStringLessThan` →
//!   [`string_less_than`] / [`caseless_string_less_than`] (для `&str`).
//! - `SetDefLessFunc(tree)` → [`set_def_less_func`].
//! - `Element(i)`/`operator[]` (const/nonconst overload) →
//!   [`CUtlRBTree::element`] / [`CUtlRBTree::element_mut`] + `Index`/`IndexMut`.
//! - `Depth()` и `Depth(node)` (overload) → [`CUtlRBTree::tree_depth`] и
//!   [`CUtlRBTree::depth`] (`Depth(node)` — алиас-оригинал только для второй формы).
//! - `Insert(const T&)` → [`CUtlRBTree::insert`] (по значению; есть
//!   [`CUtlRBTree::insert_ref`] при `T: Clone`) и `Insert(pArray,n)` →
//!   [`CUtlRBTree::insert_slice`].
//! - Остальные методы — snake_case + `#[allow(non_snake_case)]`-алиасы с
//!   исходными именами (`Insert`, `Find`, `RemoveAll`, `FirstInorder`, …).
//! - `Links_t`/`Node_t`/`NodeColor_t` → [`Links`]/внутренний `Node`/[`NodeColor`].
//!   В C++ links/color/rotate/rebalance — `protected`; здесь они `pub`
//!   (в Rust нет наследников-подклассов в PASS 1), ядро дерева их использует 1:1.
//! - Конструктор `(growSize, initSize, lessfunc)` → [`CUtlRBTree::new`]:
//!   grow/init — только хинты ёмкости (в C++ ими рулит `CUtlMemory`, наружу не видны,
//!   кроме `MaxElement`, который считается от `m_TotalElements`, а не от ёмкости).
//!
//! # Сохранённые квирки оригинала (не «исправлены»)
//! - `InvalidIndex() == (I)~0` (`u16::MAX` по умолчанию); sentinel-узел
//!   `{left,right,parent = Invalid, tag = BLACK(1)}` (`s_Sentinel` в C++):
//!   отсюда `IsLeftChild(Invalid) == IsRightChild(Invalid) == true`,
//!   `IsLeaf(Invalid) == true`, `IsValidIndex(Invalid) == false`.
//! - Дубликаты: `FindInsertionPosition` — `less(insert, cur)` → влево, иначе
//!   (включая равные) → вправо; `Find` останавливается при
//!   `!less(search,cur) && !less(cur,search)`.
//! - `SetLessFunc`: второй вызов в C++ — `Assert(0)`. Здесь: если less уже задан,
//!   `debug_assert!` (паника в debug, игнор в release — как `Assert`).
//! - `PrevPreorder`: в C++ `Assert(0); return InvalidIndex();` — так же здесь.
//! - `FirstPostorder`/`NextPostorder`: БАГ оригинала в `if (LeftChild(i))`
//!   (индекс в C++ проверяется на ненулевость: левый ребёнок с индексом `0`
//!   «невидим», а `InvalidIndex()=65535` — «видим»). Повторён буквально:
//!   проверка `left != I::ZERO` вместо `left != Invalid` (есть тест).
//! - `IsValid()` в релизной сборке C++ почти ничего не проверяет (только
//!   `root < MaxElement` и `parent(root)==Invalid`, при `Count>0`); блок
//!   `UTLTREE_PARANOID` портирован в [`CUtlRBTree::is_valid_paranoid`].
//! - Free-list: `FreeNode` ставит `left=self` (маркер «не в дереве») и
//!   `right=старый m_FirstFree`, `RemoveAll` перестраивает список по возрастанию
//!   `0,1,2,…` — переиспользование слотов наблюдаемо через возвращаемые индексы.
//! - Переполнение `I` (для `u16` после 65535 вставок) в C++ — wrap счётчиков;
//!   здесь `wrapping_add_one/sub_one`, та же (битая) семантика, без тестов.
//!
//! # Отступления от C++ (безопасный Rust вместо UB)
//! - Нет `LessFunc` → в C++ `Assert(less)` в debug и вызов `NULL` в release;
//!   здесь `insert`/`find` паникуют с сообщением всегда.
//! - `Element(свободный/Invalid/OOB)` → panic вместо чтения мусора/UB;
//!   `IsValidIndex(OOB != Invalid)` → `false` (в C++ UB).
//! - `NewNode` всегда инициализирует links в `Invalid/RED` (в C++ — только
//!   под `_DEBUG`, в release — мусор до `LinkToParent`); данные — `T::default()`.
//! - `SetColor(Invalid, BLACK)` — no-op (sentinel и так чёрный); `RED` на
//!   Invalid не записывает константу-синтетику (в C++ это запись в `static const`).
//! - Копирование запрещено декларацией в C++ без реализации; здесь нет `Clone`.

use std::ops::{Index, IndexMut};
use std::marker::PhantomData;

// ---------------------------------------------------------------------------
// Index type
// ---------------------------------------------------------------------------

/// Тип индекса узла (`I` в C++). Оригинал — беззнаковый (`unsigned short`
/// по умолчанию); `InvalidIndex() == !0`, счётчики заворачиваются как в C++.
pub trait RbtreeIndex: Copy + Eq + Ord + std::fmt::Debug {
    /// `(I)~0`.
    const INVALID: Self;
    const ZERO: Self;
    const ONE: Self;
    fn from_usize(v: usize) -> Self;
    fn to_usize(self) -> usize;
    fn wrapping_add_one(self) -> Self;
    fn wrapping_sub_one(self) -> Self;
}

macro_rules! impl_rbtree_index {
    ($($t:ty),* $(,)?) => {$(
        impl RbtreeIndex for $t {
            const INVALID: Self = <$t>::MAX;
            const ZERO: Self = 0;
            const ONE: Self = 1;
            fn from_usize(v: usize) -> Self { v as $t }
            fn to_usize(self) -> usize { self as usize }
            fn wrapping_add_one(self) -> Self { self.wrapping_add(1) }
            fn wrapping_sub_one(self) -> Self { self.wrapping_sub(1) }
        }
    )*};
}
impl_rbtree_index!(u8, u16, u32, u64, usize);

// ---------------------------------------------------------------------------
// Less funcs (CDefOps / StringLessThan / CaselessStringLessThan)
// ---------------------------------------------------------------------------

/// `bool (*)(T const&, T const&)` — «первый строго меньше второго».
pub type LessFunc<T> = fn(&T, &T) -> bool;
/// Алиас исходного typedef-имени.
#[allow(non_camel_case_types)]
pub type LessFunc_t<T> = LessFunc<T>;

/// `CDefOps<T>::LessFunc`: `lhs < rhs` через `operator<`/`PartialOrd`.
pub fn default_less<T: PartialOrd>(lhs: &T, rhs: &T) -> bool {
    lhs < rhs
}

/// `CDefOps<T>` из оригинала (только статическая точка входа).
pub struct CDefOps<T>(PhantomData<T>);
impl<T: PartialOrd> CDefOps<T> {
    /// `CDefOps<T>::LessFunc`.
    pub fn less_func(lhs: &T, rhs: &T) -> bool {
        lhs < rhs
    }
    /// Алиас с исходным именем.
    #[allow(non_snake_case)]
    pub fn LessFunc(lhs: &T, rhs: &T) -> bool {
        lhs < rhs
    }
}

/// `StringLessThan`: `strcmp(lhs,rhs) < 0`. Сравнение — по байтам до первого
/// NUL включительно (`strcmp` не идёт дальше), т.е. обрезанные вручную строки
/// сравниваются как C-строки (вложенный `\0` в `&str` обрезает хвост).
fn until_nul(b: &[u8]) -> &[u8] {
    match b.iter().position(|&c| c == 0) {
        Some(p) => &b[..p],
        None => b,
    }
}
pub fn string_less_than(lhs: &&str, rhs: &&str) -> bool {
    until_nul(lhs.as_bytes()) < until_nul(rhs.as_bytes())
}
/// Алиас с исходным именем.
#[allow(non_snake_case)]
pub fn StringLessThan(lhs: &&str, rhs: &&str) -> bool {
    string_less_than(lhs, rhs)
}

/// `CaselessStringLessThan`: `strcasecmp(lhs,rhs) < 0` (ASCII-`tolower` по байтам,
/// сравнение уже свёрнутых байт; короче-префикс меньше).
pub fn caseless_string_less_than(lhs: &&str, rhs: &&str) -> bool {
    caseless_bytes_less(lhs.as_bytes(), rhs.as_bytes())
}
/// Алиас с исходным именем.
#[allow(non_snake_case)]
pub fn CaselessStringLessThan(lhs: &&str, rhs: &&str) -> bool {
    caseless_string_less_than(lhs, rhs)
}

fn caseless_bytes_less(a: &[u8], b: &[u8]) -> bool {
    // strcasecmp тоже останавливается на NUL.
    let a = until_nul(a);
    let b = until_nul(b);
    let n = a.len().min(b.len());
    for i in 0..n {
        let (x, y) = (a[i].to_ascii_lowercase(), b[i].to_ascii_lowercase());
        if x != y {
            return x < y;
        }
    }
    a.len() < b.len()
}

/// `SetDefLessFunc(tree)`: поставить дереву дефолтный less (`T: PartialOrd`).
/// Как и в C++, действует только если less ещё не задан (см. [`CUtlRBTree::set_less_func`]).
pub fn set_def_less_func<T: PartialOrd, I: RbtreeIndex>(tree: &mut CUtlRBTree<T, I>) {
    tree.set_less_func(default_less::<T>);
}
/// Алиас с исходным именем.
#[allow(non_snake_case)]
pub fn SetDefLessFunc<T: PartialOrd, I: RbtreeIndex>(tree: &mut CUtlRBTree<T, I>) {
    set_def_less_func(tree)
}

// ---------------------------------------------------------------------------
// Links / colors
// ---------------------------------------------------------------------------

/// Цвет узла. В C++ значения хранятся прямо в `Links_t::m_Tag` (`I`):
/// `RED = 0`, `BLACK = 1`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeColor {
    Red = 0,
    Black = 1,
}
/// Алиас исходного имени.
#[allow(non_camel_case_types)]
pub type NodeColor_t = NodeColor;

impl NodeColor {
    pub fn from_tag<I: RbtreeIndex>(tag: I) -> Self {
        if tag == I::ZERO { NodeColor::Red } else { NodeColor::Black }
    }
    pub fn to_tag<I: RbtreeIndex>(self) -> I {
        I::from_usize(self as usize)
    }
}

/// `Links_t` — связи узла. Sentinel: всё `Invalid`, `tag = BLACK`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Links<I: RbtreeIndex> {
    pub left: I,
    pub right: I,
    pub parent: I,
    pub tag: I,
}
/// Алиас исходного имени.
#[allow(non_camel_case_types)]
pub type Links_t<I> = Links<I>;

impl<I: RbtreeIndex> Links<I> {
    fn sentinel() -> Self {
        Links { left: I::INVALID, right: I::INVALID, parent: I::INVALID, tag: I::ONE }
    }
    fn fresh() -> Self {
        Links { left: I::INVALID, right: I::INVALID, parent: I::INVALID, tag: I::ZERO }
    }
}

#[derive(Debug)]
struct Node<T, I: RbtreeIndex> {
    data: Option<T>,
    links: Links<I>,
}

// ---------------------------------------------------------------------------
// CUtlRBTree
// ---------------------------------------------------------------------------

/// Красно-чёрное дерево (`CUtlRBTree<T, I>`, `I = u16` по умолчанию, как
/// `unsigned short` в оригинале).
#[allow(non_camel_case_types)]
#[derive(Debug)]
pub struct CUtlRBTree<T, I: RbtreeIndex = u16> {
    less_func: Option<LessFunc<T>>,
    elements: Vec<Node<T, I>>,
    root: I,
    num_elements: I,
    first_free: I,
    total_elements: I,
    /// Хинт из конструктора (в C++ — параметр `CUtlMemory`); на семантику не влияет.
    grow_size: i32,
}

/// Короткий алиас (Rust-стиль).
pub type CutlRbtree<T, I = u16> = CUtlRBTree<T, I>;

impl<T, I: RbtreeIndex> CUtlRBTree<T, I> {
    /// `CUtlRBTree(growSize, initSize, lessfunc)`.
    pub fn new(grow_size: i32, init_size: i32, less_func: Option<LessFunc<T>>) -> Self {
        let cap = if init_size > 0 { init_size as usize } else { 0 };
        CUtlRBTree {
            less_func,
            elements: Vec::with_capacity(cap),
            root: I::INVALID,
            num_elements: I::ZERO,
            first_free: I::INVALID,
            total_elements: I::ZERO,
            grow_size,
        }
    }

    /// Дерево без less-функции (как конструктор с `lessfunc = 0`).
    /// `insert`/`find` запаникуют, пока не вызовут [`Self::set_less_func`].
    pub fn without_less() -> Self {
        Self::new(0, 0, None)
    }

    /// Дерево с заданной less-функцией.
    pub fn with_less(less_func: LessFunc<T>) -> Self {
        Self::new(0, 0, Some(less_func))
    }

    /// `I = ~0`.
    pub fn invalid_index() -> I {
        I::INVALID
    }
    /// Алиас с исходным именем.
    #[allow(non_snake_case)]
    pub fn InvalidIndex() -> I {
        I::INVALID
    }

    // --- gets particular elements ------------------------------------------

    fn node_ref(&self, i: I) -> &Node<T, I> {
        self.elements
            .get(i.to_usize())
            .unwrap_or_else(|| panic!("CUtlRBTree: element index {} out of range (max {})", i.to_usize(), self.elements.len()))
    }
    fn node_mut(&mut self, i: I) -> &mut Node<T, I> {
        let n = self.elements.len();
        self.elements
            .get_mut(i.to_usize())
            .unwrap_or_else(|| panic!("CUtlRBTree: element index {} out of range (max {})", i.to_usize(), n))
    }

    /// `Element(i)` (mutable версия — [`Self::element_mut`]).
    pub fn element(&self, i: I) -> &T {
        self.node_ref(i)
            .data
            .as_ref()
            .unwrap_or_else(|| panic!("CUtlRBTree: Element({}) — свободный/не сконструированный узел", i.to_usize()))
    }
    /// `Element(i)` non-const.
    pub fn element_mut(&mut self, i: I) -> &mut T {
        self.node_mut(i)
            .data
            .as_mut()
            .unwrap_or_else(|| panic!("CUtlRBTree: Element({}) — свободный/не сконструированный узел", i.to_usize()))
    }
    /// Алиас с исходным именем (`Element` const-версия).
    #[allow(non_snake_case)]
    pub fn Element(&self, i: I) -> &T {
        self.element(i)
    }

    // --- accessors ----------------------------------------------------------

    /// `Root()`.
    pub fn root(&self) -> I {
        self.root
    }
    #[allow(non_snake_case)]
    pub fn Root(&self) -> I {
        self.root()
    }

    /// `Count()` — число элементов в дереве (как `unsigned int` m_NumElements).
    pub fn count(&self) -> usize {
        self.num_elements.to_usize()
    }
    #[allow(non_snake_case)]
    pub fn Count(&self) -> usize {
        self.count()
    }
    /// Удобство: `count() == 0` (нет в оригинале).
    pub fn is_empty(&self) -> bool {
        self.count() == 0
    }
    /// Удобство: `count()` (нет в оригинале).
    pub fn len(&self) -> usize {
        self.count()
    }
    /// Сохранённый `growSize` конструктора (нет публичного аналога в C++).
    pub fn grow_size(&self) -> i32 {
        self.grow_size
    }

    /// `MaxElement()` — всего выделено слотов (`m_TotalElements`, не ёмкость).
    pub fn max_element(&self) -> I {
        self.total_elements
    }
    #[allow(non_snake_case)]
    pub fn MaxElement(&self) -> I {
        self.max_element()
    }

    /// `Links(i)` const: для `Invalid` — sentinel (как `s_Sentinel`).
    pub fn links(&self, i: I) -> Links<I> {
        if i == I::INVALID {
            Links::sentinel()
        } else {
            self.node_ref(i).links
        }
    }
    fn links_mut(&mut self, i: I) -> &mut Links<I> {
        assert!(i != I::INVALID, "CUtlRBTree: Links(InvalidIndex) — Assert(i != InvalidIndex()) в оригинале");
        &mut self.node_mut(i).links
    }

    pub fn parent(&self, i: I) -> I {
        self.links(i).parent
    }
    pub fn left_child(&self, i: I) -> I {
        self.links(i).left
    }
    pub fn right_child(&self, i: I) -> I {
        self.links(i).right
    }
    #[allow(non_snake_case)]
    pub fn Parent(&self, i: I) -> I { self.parent(i) }
    #[allow(non_snake_case)]
    pub fn LeftChild(&self, i: I) -> I { self.left_child(i) }
    #[allow(non_snake_case)]
    pub fn RightChild(&self, i: I) -> I { self.right_child(i) }

    /// `LeftChild(Parent(i)) == i`. Квирк sentinel: для самого `Invalid` — `true`.
    pub fn is_left_child(&self, i: I) -> bool {
        self.left_child(self.parent(i)) == i
    }
    pub fn is_right_child(&self, i: I) -> bool {
        self.right_child(self.parent(i)) == i
    }
    #[allow(non_snake_case)]
    pub fn IsLeftChild(&self, i: I) -> bool { self.is_left_child(i) }
    #[allow(non_snake_case)]
    pub fn IsRightChild(&self, i: I) -> bool { self.is_right_child(i) }

    pub fn is_root(&self, i: I) -> bool {
        i == self.root
    }
    pub fn is_leaf(&self, i: I) -> bool {
        self.left_child(i) == I::INVALID && self.right_child(i) == I::INVALID
    }
    #[allow(non_snake_case)]
    pub fn IsRoot(&self, i: I) -> bool { self.is_root(i) }
    #[allow(non_snake_case)]
    pub fn IsLeaf(&self, i: I) -> bool { self.is_leaf(i) }

    /// `LeftChild(i) != i`; `false` для Invalid/свободных/OOB.
    pub fn is_valid_index(&self, i: I) -> bool {
        if i == I::INVALID || i.to_usize() >= self.elements.len() {
            return false;
        }
        self.left_child(i) != i
    }
    #[allow(non_snake_case)]
    pub fn IsValidIndex(&self, i: I) -> bool { self.is_valid_index(i) }

    /// Глубина поддерева (`Depth(node)`; `Depth(Invalid) == 0`).
    pub fn depth(&self, node: I) -> i32 {
        if node == I::INVALID {
            return 0;
        }
        let dr = self.depth(self.right_child(node));
        let dl = self.depth(self.left_child(node));
        dr.max(dl) + 1
    }
    /// `Depth()` — глубина всего дерева.
    pub fn tree_depth(&self) -> i32 {
        self.depth(self.root)
    }
    #[allow(non_snake_case)]
    pub fn Depth(&self, node: I) -> i32 {
        self.depth(node)
    }

    // --- color --------------------------------------------------------------

    pub fn is_red(&self, i: I) -> bool {
        self.links(i).tag == I::ZERO
    }
    pub fn is_black(&self, i: I) -> bool {
        self.links(i).tag == I::ONE // BLACK == 1, как в C++ (tag == BLACK)
    }
    #[allow(non_snake_case)]
    pub fn IsRed(&self, i: I) -> bool { self.is_red(i) }
    #[allow(non_snake_case)]
    pub fn IsBlack(&self, i: I) -> bool { self.is_black(i) }

    pub fn color(&self, i: I) -> NodeColor {
        NodeColor::from_tag(self.links(i).tag)
    }
    #[allow(non_snake_case)]
    pub fn Color(&self, i: I) -> NodeColor { self.color(i) }

    /// `SetColor`. Для Invalid: BLACK — no-op (sentinel изначально чёрный),
    /// RED — `debug_assert` + no-op (в C++ это запись в `static const s_Sentinel`).
    pub fn set_color(&mut self, i: I, c: NodeColor) {
        if i == I::INVALID {
            debug_assert_eq!(c, NodeColor::Black, "CUtlRBTree: SetColor(Invalid, RED)");
            return;
        }
        self.links_mut(i).tag = c.to_tag();
    }
    #[allow(non_snake_case)]
    pub fn SetColor(&mut self, i: I, c: NodeColor) { self.set_color(i, c) }

    fn set_parent(&mut self, i: I, parent: I) {
        self.links_mut(i).parent = parent;
    }
    fn set_left_child(&mut self, i: I, child: I) {
        self.links_mut(i).left = child;
    }
    fn set_right_child(&mut self, i: I, child: I) {
        self.links_mut(i).right = child;
    }

    // --- allocation ---------------------------------------------------------

    fn allocate_slot(&mut self, data: Option<T>) -> I {
        let new_elem: I;
        if self.first_free == I::INVALID {
            if self.elements.len() == self.total_elements.to_usize() {
                let links = Links { left: I::INVALID, right: I::INVALID, parent: I::INVALID, tag: I::ZERO };
                self.elements.push(Node { data: None, links });
            }
            new_elem = self.total_elements;
            self.total_elements = self.total_elements.wrapping_add_one();
        } else {
            new_elem = self.first_free;
            self.first_free = self.right_child(self.first_free);
        }
        let node = self.node_mut(new_elem);
        node.data = data;
        node.links = Links::fresh();
        new_elem
    }

    /// `FreeNode(i)`: деструкт данных, `left=self`, `right=m_FirstFree`,
    /// `m_FirstFree=i`. Из дерева НЕ вынимает и `Count` не трогает (как в C++).
    pub fn free_node(&mut self, i: I) {
        assert!(self.is_valid_index(i) && i != I::INVALID, "CUtlRBTree: FreeNode — Assert(IsValidIndex && i != Invalid)");
        self.node_mut(i).data = None;
        self.set_left_child(i, i);
        let old = self.first_free;
        self.set_right_child(i, old);
        self.first_free = i;
    }
    #[allow(non_snake_case)]
    pub fn FreeNode(&mut self, i: I) { self.free_node(i) }

    /// `SetLessFunc`: ставит только если ещё не задан; иначе `Assert(0)` оригинала —
    /// здесь `debug_assert` (в release вызов молча игнорируется, старый less остаётся).
    pub fn set_less_func(&mut self, func: LessFunc<T>) {
        if self.less_func.is_none() {
            self.less_func = Some(func);
        } else {
            debug_assert!(false, "CUtlRBTree: SetLessFunc при уже заданном less — Assert(0) в оригинале");
        }
    }
    #[allow(non_snake_case)]
    pub fn SetLessFunc(&mut self, func: LessFunc<T>) { self.set_less_func(func) }

    pub fn less_func(&self) -> Option<LessFunc<T>> {
        self.less_func
    }

    // --- rotations / rebalance (1:1) ---------------------------------------

    fn rotate_left(&mut self, elem: I) {
        let rightchild = self.right_child(elem);
        self.set_right_child(elem, self.left_child(rightchild));
        if self.left_child(rightchild) != I::INVALID {
            let lc = self.left_child(rightchild);
            self.set_parent(lc, elem);
        }
        if rightchild != I::INVALID {
            let p = self.parent(elem);
            self.set_parent(rightchild, p);
        }
        if !self.is_root(elem) {
            if self.is_left_child(elem) {
                let p = self.parent(elem);
                self.set_left_child(p, rightchild);
            } else {
                let p = self.parent(elem);
                self.set_right_child(p, rightchild);
            }
        } else {
            self.root = rightchild;
        }
        self.set_left_child(rightchild, elem);
        if elem != I::INVALID {
            self.set_parent(elem, rightchild);
        }
    }

    fn rotate_right(&mut self, elem: I) {
        let leftchild = self.left_child(elem);
        self.set_left_child(elem, self.right_child(leftchild));
        if self.right_child(leftchild) != I::INVALID {
            let rc = self.right_child(leftchild);
            self.set_parent(rc, elem);
        }
        if leftchild != I::INVALID {
            let p = self.parent(elem);
            self.set_parent(leftchild, p);
        }
        if !self.is_root(elem) {
            if self.is_right_child(elem) {
                let p = self.parent(elem);
                self.set_right_child(p, leftchild);
            } else {
                let p = self.parent(elem);
                self.set_left_child(p, leftchild);
            }
        } else {
            self.root = leftchild;
        }
        self.set_right_child(leftchild, elem);
        if elem != I::INVALID {
            self.set_parent(elem, leftchild);
        }
    }

    fn insert_rebalance(&mut self, mut elem: I) {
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
        let r = self.root;
        self.set_color(r, NodeColor::Black);
    }

    fn remove_rebalance(&mut self, mut elem: I) {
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
                    if sibling != I::INVALID {
                        self.set_color(sibling, NodeColor::Red);
                    }
                    elem = parent;
                } else {
                    if self.is_black(self.right_child(sibling)) {
                        let lc = self.left_child(sibling);
                        self.set_color(lc, NodeColor::Black);
                        self.set_color(sibling, NodeColor::Red);
                        self.rotate_right(sibling);
                        parent = self.parent(elem);
                        sibling = self.right_child(parent);
                    }
                    let pc = self.color(parent);
                    self.set_color(sibling, pc);
                    self.set_color(parent, NodeColor::Black);
                    let rc = self.right_child(sibling);
                    self.set_color(rc, NodeColor::Black);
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
                    if sibling != I::INVALID {
                        self.set_color(sibling, NodeColor::Red);
                    }
                    elem = parent;
                } else {
                    if self.is_black(self.left_child(sibling)) {
                        let rc = self.right_child(sibling);
                        self.set_color(rc, NodeColor::Black);
                        self.set_color(sibling, NodeColor::Red);
                        self.rotate_left(sibling);
                        parent = self.parent(elem);
                        sibling = self.left_child(parent);
                    }
                    let pc = self.color(parent);
                    self.set_color(sibling, pc);
                    self.set_color(parent, NodeColor::Black);
                    let lc = self.left_child(sibling);
                    self.set_color(lc, NodeColor::Black);
                    self.rotate_right(parent);
                    elem = self.root;
                }
            }
        }
        self.set_color(elem, NodeColor::Black);
    }

    fn link_to_parent(&mut self, i: I, parent: I, is_left: bool) {
        {
            let e = self.links_mut(i);
            e.parent = parent;
            e.left = I::INVALID;
            e.right = I::INVALID;
            e.tag = I::ZERO; // RED
        }
        if parent != I::INVALID {
            if is_left {
                self.set_left_child(parent, i);
            } else {
                self.set_right_child(parent, i);
            }
        } else {
            self.root = i;
        }
        self.insert_rebalance(i);
        debug_assert!(self.is_valid(), "CUtlRBTree: IsValid после LinkToParent");
    }

    fn insert_at(&mut self, parent: I, leftchild: bool, data: Option<T>) -> I {
        let i = self.allocate_slot(data);
        self.link_to_parent(i, parent, leftchild);
        self.num_elements = self.num_elements.wrapping_add_one();
        i
    }

    fn find_insertion_position(&self, insert: &T) -> (I, bool) {
        let less = self
            .less_func
            .unwrap_or_else(|| panic!("CUtlRBTree: m_LessFunc is NULL — Assert в оригинале"));
        let mut current = self.root;
        let mut parent = I::INVALID;
        let mut leftchild = false;
        while current != I::INVALID {
            parent = current;
            if less(insert, self.element(current)) {
                leftchild = true;
                current = self.left_child(current);
            } else {
                leftchild = false;
                current = self.right_child(current);
            }
        }
        (parent, leftchild)
    }

    fn unlink(&mut self, elem: I) {
        if elem != I::INVALID {
            let x: I;
            let mut y: I;
            if self.left_child(elem) == I::INVALID || self.right_child(elem) == I::INVALID {
                y = elem;
            } else {
                y = self.right_child(elem);
                while self.left_child(y) != I::INVALID {
                    y = self.left_child(y);
                }
            }
            if self.left_child(y) != I::INVALID {
                x = self.left_child(y);
            } else {
                x = self.right_child(y);
            }
            if x != I::INVALID {
                let py = self.parent(y);
                self.set_parent(x, py);
            }
            if !self.is_root(y) {
                if self.is_left_child(y) {
                    let py = self.parent(y);
                    self.set_left_child(py, x);
                } else {
                    let py = self.parent(y);
                    self.set_right_child(py, x);
                }
            } else {
                self.root = x;
            }

            let ycolor = self.color(y);
            if y != elem {
                let pe = self.parent(elem);
                self.set_parent(y, pe);
                let rc = self.right_child(elem);
                self.set_right_child(y, rc);
                let lc = self.left_child(elem);
                self.set_left_child(y, lc);

                if !self.is_root(elem) {
                    if self.is_left_child(elem) {
                        let pe2 = self.parent(elem);
                        self.set_left_child(pe2, y);
                    } else {
                        let pe2 = self.parent(elem);
                        self.set_right_child(pe2, y);
                    }
                } else {
                    self.root = y;
                }

                if self.left_child(y) != I::INVALID {
                    let l = self.left_child(y);
                    self.set_parent(l, y);
                }
                if self.right_child(y) != I::INVALID {
                    let r = self.right_child(y);
                    self.set_parent(r, y);
                }

                let ce = self.color(elem);
                self.set_color(y, ce);
            }

            if x != I::INVALID && ycolor == NodeColor::Black {
                self.remove_rebalance(x);
            }
        }
    }

    fn link(&mut self, elem: I) {
        if elem != I::INVALID {
            let (parent, leftchild) = self.find_insertion_position(self.element(elem));
            self.link_to_parent(elem, parent, leftchild);
        }
    }

    // --- insert / find ------------------------------------------------------

    /// `Insert(const T&)`: поиск позиции, новый узел, копия данных (по значению).
    pub fn insert(&mut self, insert: T) -> I {
        let (parent, leftchild) = self.find_insertion_position(&insert);
        self.insert_at(parent, leftchild, Some(insert))
    }
    /// Алиас с исходным именем.
    #[allow(non_snake_case)]
    pub fn Insert(&mut self, insert: T) -> I {
        self.insert(insert)
    }

    /// `Insert(pArray, nItems)`.
    pub fn insert_slice(&mut self, items: &[T]) where T: Clone {
        for it in items {
            self.insert(it.clone());
        }
    }
    /// Алиас с исходным именем.
    #[allow(non_snake_case)]
    pub fn InsertArray(&mut self, items: &[T]) where T: Clone {
        self.insert_slice(items)
    }

    /// `Find(search)`: индекс равного (первого на пути поиска) или `InvalidIndex()`.
    pub fn find(&self, search: &T) -> I {
        let less = self
            .less_func
            .unwrap_or_else(|| panic!("CUtlRBTree: m_LessFunc is NULL — Assert в оригинале"));
        let mut current = self.root;
        while current != I::INVALID {
            if less(search, self.element(current)) {
                current = self.left_child(current);
            } else if less(self.element(current), search) {
                current = self.right_child(current);
            } else {
                break;
            }
        }
        current
    }
    #[allow(non_snake_case)]
    pub fn Find(&self, search: &T) -> I {
        self.find(search)
    }

    // --- remove -------------------------------------------------------------

    /// `RemoveAt(elem)`: `Unlink` + `FreeNode` + `--Count`; Invalid — no-op.
    pub fn remove_at(&mut self, elem: I) {
        if elem != I::INVALID {
            self.unlink(elem);
            self.free_node(elem);
            self.num_elements = self.num_elements.wrapping_sub_one();
        }
    }
    #[allow(non_snake_case)]
    pub fn RemoveAt(&mut self, elem: I) { self.remove_at(elem) }

    /// `Remove(search)`: `true`, если нашли и удалили.
    pub fn remove(&mut self, search: &T) -> bool {
        let node = self.find(search);
        if node != I::INVALID {
            self.remove_at(node);
            true
        } else {
            false
        }
    }
    #[allow(non_snake_case)]
    pub fn Remove(&mut self, search: &T) -> bool { self.remove(search) }

    /// `RemoveAll()`: все слоты — в free-list по возрастанию индекса.
    pub fn remove_all(&mut self) {
        let total = self.total_elements.to_usize();
        let mut prev = I::INVALID;
        for i in (0..total).rev() {
            let idx = I::from_usize(i);
            if self.is_valid_index(idx) {
                let n = self.node_mut(idx);
                n.data = None;
            }
            if idx.to_usize() < self.elements.len() {
                self.set_right_child(idx, prev);
                self.set_left_child(idx, idx);
            }
            prev = idx;
        }
        self.first_free = if self.total_elements != I::ZERO { I::ZERO } else { I::INVALID };
        self.root = I::INVALID;
        self.num_elements = I::ZERO;
    }
    #[allow(non_snake_case)]
    pub fn RemoveAll(&mut self) { self.remove_all() }

    /// `Reinsert(elem)`: после смены ключа — `Unlink` + `Link`.
    pub fn reinsert(&mut self, elem: I) {
        self.unlink(elem);
        self.link(elem);
    }
    #[allow(non_snake_case)]
    pub fn Reinsert(&mut self, elem: I) { self.reinsert(elem) }

    // --- iteration ----------------------------------------------------------

    pub fn first_inorder(&self) -> I {
        let mut i = self.root;
        while self.left_child(i) != I::INVALID {
            i = self.left_child(i);
        }
        i
    }
    pub fn next_inorder(&self, mut i: I) -> I {
        debug_assert!(self.is_valid_index(i), "CUtlRBTree: NextInorder Assert(IsValidIndex)");
        if self.right_child(i) != I::INVALID {
            i = self.right_child(i);
            while self.left_child(i) != I::INVALID {
                i = self.left_child(i);
            }
            return i;
        }
        let mut parent = self.parent(i);
        while self.is_right_child(i) {
            i = parent;
            if i == I::INVALID {
                break;
            }
            parent = self.parent(i);
        }
        parent
    }
    pub fn prev_inorder(&self, mut i: I) -> I {
        debug_assert!(self.is_valid_index(i), "CUtlRBTree: PrevInorder Assert(IsValidIndex)");
        if self.left_child(i) != I::INVALID {
            i = self.left_child(i);
            while self.right_child(i) != I::INVALID {
                i = self.right_child(i);
            }
            return i;
        }
        let mut parent = self.parent(i);
        while self.is_left_child(i) {
            i = parent;
            if i == I::INVALID {
                break;
            }
            parent = self.parent(i);
        }
        parent
    }
    pub fn last_inorder(&self) -> I {
        let mut i = self.root;
        while self.right_child(i) != I::INVALID {
            i = self.right_child(i);
        }
        i
    }
    pub fn first_preorder(&self) -> I {
        self.root
    }
    pub fn next_preorder(&self, mut i: I) -> I {
        if self.left_child(i) != I::INVALID {
            return self.left_child(i);
        }
        if self.right_child(i) != I::INVALID {
            return self.right_child(i);
        }
        let mut parent = self.parent(i);
        while parent != I::INVALID {
            if self.is_left_child(i) && self.right_child(parent) != I::INVALID {
                return self.right_child(parent);
            }
            i = parent;
            parent = self.parent(parent);
        }
        I::INVALID
    }
    /// `PrevPreorder`: не реализован в оригинале (`Assert(0)` + Invalid).
    pub fn prev_preorder(&self, _i: I) -> I {
        debug_assert!(false, "CUtlRBTree: PrevPreorder not implemented (Assert(0) в оригинале)");
        I::INVALID
    }
    pub fn last_preorder(&self) -> I {
        let mut i = self.root;
        loop {
            while self.right_child(i) != I::INVALID {
                i = self.right_child(i);
            }
            if self.left_child(i) != I::INVALID {
                i = self.left_child(i);
            } else {
                break;
            }
        }
        i
    }
    /// `FirstPostorder` — с багом оригинала `if (LeftChild(i))` (см. шапку).
    pub fn first_postorder(&self) -> I {
        let mut i = self.root;
        while !self.is_leaf(i) {
            // БУГ оригинала: проверка на ненулевость индекса, не на Invalid.
            if self.left_child(i) != I::ZERO {
                i = self.left_child(i);
            } else {
                i = self.right_child(i);
            }
        }
        i
    }
    /// `NextPostorder` — с тем же багом оригинала при спуске в правое поддерево.
    pub fn next_postorder(&self, i: I) -> I {
        let parent = self.parent(i);
        if parent == I::INVALID {
            return I::INVALID;
        }
        if self.is_right_child(i) {
            return parent;
        }
        if self.right_child(parent) == I::INVALID {
            return parent;
        }
        let mut n = self.right_child(parent);
        while !self.is_leaf(n) {
            if self.left_child(n) != I::ZERO {
                n = self.left_child(n);
            } else {
                n = self.right_child(n);
            }
        }
        n
    }

    #[allow(non_snake_case)]
    pub fn FirstInorder(&self) -> I { self.first_inorder() }
    #[allow(non_snake_case)]
    pub fn NextInorder(&self, i: I) -> I { self.next_inorder(i) }
    #[allow(non_snake_case)]
    pub fn PrevInorder(&self, i: I) -> I { self.prev_inorder(i) }
    #[allow(non_snake_case)]
    pub fn LastInorder(&self) -> I { self.last_inorder() }
    #[allow(non_snake_case)]
    pub fn FirstPreorder(&self) -> I { self.first_preorder() }
    #[allow(non_snake_case)]
    pub fn NextPreorder(&self, i: I) -> I { self.next_preorder(i) }
    #[allow(non_snake_case)]
    pub fn PrevPreorder(&self, i: I) -> I { self.prev_preorder(i) }
    #[allow(non_snake_case)]
    pub fn LastPreorder(&self) -> I { self.last_preorder() }
    #[allow(non_snake_case)]
    pub fn FirstPostorder(&self) -> I { self.first_postorder() }
    #[allow(non_snake_case)]
    pub fn NextPostorder(&self, i: I) -> I { self.next_postorder(i) }

    /// Индексы в inorder-обходе (удобство для тестов/потребителей; в C++ — цикл
    /// `FirstInorder`/`NextInorder` вручную).
    pub fn inorder_indices(&self) -> Vec<I> {
        let mut out = Vec::with_capacity(self.count());
        let mut i = self.first_inorder();
        while i != I::INVALID {
            out.push(i);
            i = self.next_inorder(i);
        }
        out
    }

    // --- validity -----------------------------------------------------------

    /// `IsValid()` как в релизе C++ (без `UTLTREE_PARANOID`): при пустом дереве
    /// всегда `true`, иначе только `root < MaxElement && parent(root)==Invalid`.
    pub fn is_valid(&self) -> bool {
        if self.count() == 0 {
            return true;
        }
        if self.root >= self.max_element() || self.parent(self.root) != I::INVALID {
            return false;
        }
        true
    }
    #[allow(non_snake_case)]
    pub fn IsValid(&self) -> bool { self.is_valid() }

    /// Блок `UTLTREE_PARANOID` из `IsValid()` в C++: free-list, родительские
    /// связи, «красный под красным», счётчики свободных. В C++ в release не
    /// компилируется вовсе; здесь — всегда доступная полная проверка.
    pub fn is_valid_paranoid(&self) -> bool {
        if !self.is_valid() {
            return false;
        }
        if self.count() == 0 {
            // В C++ при Count()==0 ранний return true — paranoid-блок не выполняется.
            return true;
        }
        let max = self.max_element().to_usize();
        // free list
        let mut num_free = 0usize;
        let mut curr = self.first_free;
        while curr != I::INVALID {
            if curr.to_usize() >= self.elements.len() {
                return false;
            }
            num_free += 1;
            curr = self.right_child(curr);
            if curr.to_usize() > max && curr != I::INVALID {
                return false;
            }
        }
        if max as i64 - num_free as i64 != self.count() as i64 {
            return false;
        }
        let mut num_free2 = 0usize;
        for c in 0..max {
            let cur = I::from_usize(c);
            if !self.is_valid_index(cur) {
                num_free2 += 1;
            } else {
                let right = self.right_child(cur);
                let left = self.left_child(cur);
                if right == left && right != I::INVALID {
                    return false;
                }
                if right != I::INVALID {
                    if !self.is_valid_index(right) || self.parent(right) != cur {
                        return false;
                    }
                    if self.is_red(cur) && self.is_red(right) {
                        return false;
                    }
                }
                if left != I::INVALID {
                    if !self.is_valid_index(left) || self.parent(left) != cur {
                        return false;
                    }
                    if self.is_red(cur) && self.is_red(left) {
                        return false;
                    }
                }
            }
        }
        num_free2 == num_free
    }
}

impl<T, I: RbtreeIndex> Default for CUtlRBTree<T, I> {
    fn default() -> Self {
        Self::new(0, 0, None)
    }
}

impl<T, I: RbtreeIndex> CUtlRBTree<T, I> {
    /// Дерево с дефолтным less (`T: PartialOrd`, эквивалент `SetDefLessFunc`).
    pub fn with_default_less() -> Self
    where
        T: PartialOrd,
    {
        Self::with_less(default_less::<T>)
    }

    /// `Insert(const T&)` по ссылке — требует `Clone` (копия в C++).
    pub fn insert_ref(&mut self, insert: &T) -> I
    where
        T: Clone,
    {
        self.insert(insert.clone())
    }
}

impl<T: Default, I: RbtreeIndex> CUtlRBTree<T, I> {
    /// `NewNode()`: слот с `T::default()`; reuse из free-list если есть.
    /// В C++ дерево при этом НЕ меняется (узел не подключён до `LinkToParent`).
    pub fn new_node(&mut self) -> I {
        self.allocate_slot(Some(T::default()))
    }
    #[allow(non_snake_case)]
    pub fn NewNode(&mut self) -> I {
        self.new_node()
    }
}

impl<T, I: RbtreeIndex> Index<I> for CUtlRBTree<T, I> {
    type Output = T;
    fn index(&self, i: I) -> &T {
        self.element(i)
    }
}
impl<T, I: RbtreeIndex> IndexMut<I> for CUtlRBTree<T, I> {
    fn index_mut(&mut self, i: I) -> &mut T {
        self.element_mut(i)
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------
#[cfg(test)]
mod tests {
    use super::*;

    fn tree(vals: &[i32]) -> CUtlRBTree<i32> {
        let mut t = CUtlRBTree::with_default_less();
        for &v in vals {
            t.insert(v);
        }
        t
    }

    fn inorder_vals<T, I: RbtreeIndex>(t: &CUtlRBTree<T, I>) -> Vec<T>
    where
        T: Clone,
    {
        t.inorder_indices().iter().map(|&i| t.element(i).clone()).collect()
    }

    fn lcg(mut s: u32) -> impl FnMut() -> u32 {
        move || {
            s = s.wrapping_mul(1664525).wrapping_add(1013904223);
            s >> 8
        }
    }

    // preorder по публичным связям (эталон для First/Next/LastPreorder)
    fn preorder_by_links(t: &CUtlRBTree<i32>) -> Vec<u16> {
        fn walk(t: &CUtlRBTree<i32>, i: u16, out: &mut Vec<u16>) {
            if i == CUtlRBTree::<i32>::invalid_index() { return; }
            out.push(i);
            walk(t, t.left_child(i), out);
            walk(t, t.right_child(i), out);
        }
        let mut v = Vec::new();
        walk(t, t.root(), &mut v);
        v
    }

    #[test]
    fn empty_tree() {
        let t: CUtlRBTree<i32> = CUtlRBTree::with_default_less();
        let inv = CUtlRBTree::<i32>::invalid_index();
        assert_eq!(inv, u16::MAX);
        assert_eq!(t.count(), 0);
        assert_eq!(t.root(), inv);
        assert_eq!(t.max_element(), 0);
        assert_eq!(t.tree_depth(), 0);
        assert_eq!(t.depth(inv), 0);
        assert_eq!(t.first_inorder(), inv);
        assert_eq!(t.last_inorder(), inv);
        assert_eq!(t.first_preorder(), inv);
        assert_eq!(t.find(&42), inv);
        assert!(t.is_valid());
        assert!(t.is_valid_paranoid());
        // sentinel-квирки
        assert!(t.is_left_child(inv));
        assert!(t.is_right_child(inv));
        assert!(t.is_leaf(inv));
        assert!(!t.is_valid_index(inv));
        assert!(!t.is_valid_index(7)); // OOB → false (в C++ UB)
        assert!(t.is_black(inv)); // sentinel tag == BLACK
        assert_eq!(t.color(inv), NodeColor::Black);
    }

    #[test]
    fn insert_find_inorder_sorted_and_balanced() {
        let mut vals: Vec<i32> = (0..100).collect();
        let mut rnd = lcg(12345);
        // детерминированная перестановка Фишера–Йетса
        for i in (1..vals.len()).rev() {
            let j = (rnd() as usize) % (i + 1);
            vals.swap(i, j);
        }
        let mut t: CUtlRBTree<i32> = CUtlRBTree::with_default_less();
        for &v in &vals {
            t.insert(v);
            assert!(t.is_valid_paranoid(), "после вставки {v}");
        }
        assert_eq!(t.count(), 100);
        assert_eq!(t.max_element(), 100);
        assert_eq!(inorder_vals(&t), (0..100).collect::<Vec<_>>());
        for v in 0..100 {
            let idx = t.find(&v);
            assert_ne!(idx, CUtlRBTree::<i32>::invalid_index());
            assert_eq!(t[idx], v);
            assert_eq!(t.element(idx), &v);
        }
        assert_eq!(t.find(&1000), CUtlRBTree::<i32>::invalid_index());
        // RB-глубина: <= 2*log2(n+1)
        assert!(t.tree_depth() <= 14, "depth={}", t.tree_depth());
        assert_eq!(t.tree_depth(), t.depth(t.root()));
        // PrevInorder — обратная цепочка
        let mut back = Vec::new();
        let mut i = t.last_inorder();
        while i != CUtlRBTree::<i32>::invalid_index() {
            back.push(t[i]);
            i = t.prev_inorder(i);
        }
        assert_eq!(back, (0..100).rev().collect::<Vec<_>>());
        // preorder-цепочка совпадает с обходом по связям
        let mut pre = Vec::new();
        let mut i = t.first_preorder();
        while i != CUtlRBTree::<i32>::invalid_index() {
            pre.push(i);
            i = t.next_preorder(i);
        }
        assert_eq!(pre, preorder_by_links(&t));
        assert_eq!(t.last_preorder(), *pre.last().unwrap());
        assert_eq!(t.first_inorder(), t.inorder_indices()[0]);
    }

    #[test]
    fn ascending_and_descending() {
        let asc = tree(&(1..=50).collect::<Vec<_>>());
        assert_eq!(inorder_vals(&asc), (1..=50).collect::<Vec<_>>());
        assert!(asc.is_valid_paranoid());
        let desc = tree(&(1..=50).rev().collect::<Vec<_>>());
        assert_eq!(inorder_vals(&desc), (1..=50).collect::<Vec<_>>());
        assert!(desc.is_valid_paranoid());
        assert!(asc.tree_depth() <= 12);
    }

    #[test]
    fn remove_each_keeps_model() {
        let mut rnd = lcg(999);
        let vals: Vec<i32> = (0..60).collect();
        let mut order = vals.clone();
        for i in (1..order.len()).rev() {
            let j = (rnd() as usize) % (i + 1);
            order.swap(i, j);
        }
        let mut t = tree(&vals);
        let mut model: Vec<i32> = vals.clone();
        for &v in &order {
            assert!(t.remove(&v), "remove {v}");
            model.retain(|&x| x != v);
            assert_eq!(inorder_vals(&t), model, "после удаления {v}");
            assert!(t.is_valid_paranoid(), "paranoid после удаления {v}");
            assert_eq!(t.find(&v), CUtlRBTree::<i32>::invalid_index());
            assert_eq!(t.count(), model.len());
        }
        assert_eq!(t.count(), 0);
        assert_eq!(t.root(), CUtlRBTree::<i32>::invalid_index());
        assert!(!t.remove(&12345));
        // max_element не уменьшился от удалений
        assert_eq!(t.max_element(), 60);
    }

    #[test]
    fn remove_at_and_free_list_reuse() {
        let mut t = tree(&[10, 20, 30]);
        assert_eq!(t.max_element(), 3);
        // индексы выдаются в порядке вставки
        let i20 = t.find(&20);
        t.remove_at(i20);
        assert!(!t.is_valid_index(i20));
        assert_eq!(t.count(), 2);
        let reused = t.insert(25);
        assert_eq!(reused, i20, "первый свободный слот переиспользуется");
        assert_eq!(t.max_element(), 3);
        assert_eq!(inorder_vals(&t), vec![10, 25, 30]);
        // RemoveAt(Invalid) — no-op
        t.remove_at(CUtlRBTree::<i32>::invalid_index());
        assert_eq!(t.count(), 3);
    }

    #[test]
    fn remove_all_reuses_in_order() {
        let mut t = tree(&[5, 3, 8, 1, 4]);
        t.remove_all();
        assert_eq!(t.count(), 0);
        assert_eq!(t.root(), CUtlRBTree::<i32>::invalid_index());
        assert!(t.is_valid());
        for i in 0..5u16 {
            assert!(!t.is_valid_index(i));
        }
        // free-list после RemoveAll: 0,1,2,3,4
        let a = t.insert(100);
        let b = t.insert(50);
        let c = t.insert(150);
        assert_eq!((a, b, c), (0, 1, 2));
        assert_eq!(inorder_vals(&t), vec![50, 100, 150]);
        assert!(t.is_valid_paranoid());
    }

    #[test]
    fn duplicates_go_right() {
        let mut t = tree(&[7, 7, 7, 7]);
        assert_eq!(t.count(), 4);
        assert_eq!(inorder_vals(&t), vec![7, 7, 7, 7]);
        assert_ne!(t.find(&7), CUtlRBTree::<i32>::invalid_index());
        assert!(t.remove(&7));
        assert_eq!(t.count(), 3);
        assert!(t.is_valid_paranoid());
    }

    #[test]
    fn postorder_simple_chain() {
        // 2(root=0), 1(1), 3(2): постпорядок 1,2,0
        let t = tree(&[2, 1, 3]);
        let mut chain = Vec::new();
        let mut i = t.first_postorder();
        while i != CUtlRBTree::<i32>::invalid_index() {
            chain.push(t[i]);
            i = t.next_postorder(i);
        }
        assert_eq!(chain, vec![1, 3, 2]);
    }

    #[test]
    fn postorder_original_bug_left_child_zero() {
        // Вставки 1,2,3: после ребаланса root=узел(2), left=узел(1)=индекс 0.
        // C++ `if (LeftChild(i))` видит 0 как false и уходит вправо →
        // FirstPostorder возвращает значение 3, а не 1. Квирк повторён буквально.
        let t = tree(&[1, 2, 3]);
        assert_eq!(t[t.left_child(t.root())], 1);
        assert_eq!(t.left_child(t.root()), 0);
        assert_eq!(t[t.first_postorder()], 3, "баг оригинала: left==0 пропущен");
    }

    #[test]
    fn insert_slice_and_ref() {
        let mut t: CUtlRBTree<i32> = CUtlRBTree::with_default_less();
        t.insert_slice(&[9, 4, 6, 4]);
        assert_eq!(inorder_vals(&t), vec![4, 4, 6, 9]);
        let v = 42;
        let idx = t.insert_ref(&v);
        assert_eq!(t[idx], 42);
    }

    #[test]
    fn strings_and_caseless() {
        let mut t: CUtlRBTree<&str> = CUtlRBTree::with_less(string_less_than);
        for s in ["pear", "apple", "kiwi"] {
            t.insert(s);
        }
        assert_eq!(inorder_vals(&t), vec!["apple", "kiwi", "pear"]);
        assert_ne!(t.find(&"kiwi"), CUtlRBTree::<&str>::invalid_index());
        assert_eq!(t.find(&"plum"), CUtlRBTree::<&str>::invalid_index());

        let mut ci: CUtlRBTree<&str> = CUtlRBTree::with_less(caseless_string_less_than);
        for s in ["banana", "Apple", "cherry", "apricot"] {
            ci.insert(s);
        }
        assert_eq!(inorder_vals(&ci), vec!["Apple", "apricot", "banana", "cherry"]);
        assert_ne!(ci.find(&"APPLE"), CUtlRBTree::<&str>::invalid_index());
        assert_ne!(ci.find(&"BaNaNa"), CUtlRBTree::<&str>::invalid_index());
        assert_eq!(ci.find(&"durian"), CUtlRBTree::<&str>::invalid_index());
        // caseless именно ASCII-порядок свёрнутых байт
        assert!(caseless_string_less_than(&"abc", &"ABD"));
        assert!(!caseless_string_less_than(&"ABD", &"abc"));
        assert!(string_less_than(&"abc", &"abd"));
        // strcmp/strcasecmp останавливаются на NUL
        assert!(!string_less_than(&"a\0z", &"a"));
        assert!(!string_less_than(&"a", &"a\0z"));
        assert!(string_less_than(&"a\0z", &"ab"));
        assert!(!caseless_string_less_than(&"A\0z", &"a"));
    }

    #[test]
    fn set_def_less_func_via_free_fn() {
        let mut t: CUtlRBTree<i32> = CUtlRBTree::default();
        set_def_less_func(&mut t);
        t.insert(3);
        t.insert(1);
        assert_eq!(inorder_vals(&t), vec![1, 3]);
    }

    #[test]
    fn new_with_explicit_less_and_grow_hint() {
        let mut t = CUtlRBTree::<i32>::new(8, 16, Some(default_less::<i32>));
        assert_eq!(t.grow_size(), 8);
        t.insert(2);
        t.insert(1);
        assert_eq!(inorder_vals(&t), vec![1, 2]);
    }

    #[test]
    #[should_panic(expected = "m_LessFunc is NULL")]
    fn insert_without_less_panics() {
        let mut t: CUtlRBTree<i32> = CUtlRBTree::default();
        t.insert(1);
    }

    #[test]
    #[should_panic(expected = "m_LessFunc is NULL")]
    fn find_without_less_panics() {
        let t: CUtlRBTree<i32> = CUtlRBTree::default();
        let _ = t.find(&1);
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "SetLessFunc")]
    fn second_set_less_func_asserts_in_debug() {
        let mut t: CUtlRBTree<i32> = CUtlRBTree::with_default_less();
        t.set_less_func(|a: &i32, b: &i32| b < a);
    }

    #[test]
    fn new_node_free_node_cycle() {
        let mut t: CUtlRBTree<i32> = CUtlRBTree::with_default_less();
        let n = t.new_node();
        assert_eq!(n, 0);
        assert_eq!(t[n], 0); // T::default()
        assert!(t.is_valid_index(n));
        t.free_node(n);
        assert!(!t.is_valid_index(n));
        let n2 = t.new_node();
        assert_eq!(n2, n);
    }

    #[test]
    fn reinsert_after_key_change() {
        // ключ — .0, payload — .1; less только по ключу
        fn less(a: &(i32, i32), b: &(i32, i32)) -> bool { a.0 < b.0 }
        let mut t: CUtlRBTree<(i32, i32)> = CUtlRBTree::with_less(less);
        t.insert((10, 100));
        t.insert((20, 200));
        t.insert((30, 300));
        let idx = t.find(&(10, 0));
        assert_ne!(idx, CUtlRBTree::<(i32, i32)>::invalid_index());
        t.element_mut(idx).0 = 25; // ключ больше не на месте
        t.reinsert(idx);
        let keys: Vec<i32> = inorder_vals(&t).iter().map(|x| x.0).collect();
        assert_eq!(keys, vec![20, 25, 30]);
        assert_ne!(t.find(&(25, 999)), CUtlRBTree::<(i32, i32)>::invalid_index());
        assert_eq!(t.find(&(10, 100)), CUtlRBTree::<(i32, i32)>::invalid_index());
        assert!(t.is_valid_paranoid());
    }

    #[test]
    fn index_type_u32() {
        let mut t: CUtlRBTree<i32, u32> = CUtlRBTree::with_default_less();
        assert_eq!(CUtlRBTree::<i32, u32>::invalid_index(), u32::MAX);
        for v in [3, 1, 2] {
            t.insert(v);
        }
        assert_eq!(t.count(), 3);
        assert_eq!(t.max_element(), 3u32);
        assert_ne!(t.find(&2), u32::MAX);
        assert!(t.is_valid_paranoid());
    }

    #[test]
    fn camel_case_aliases_smoke() {
        let mut t: CUtlRBTree<i32> = CUtlRBTree::new(0, 0, Some(default_less::<i32>));
        let a = t.Insert(5);
        t.Insert(3);
        assert_eq!(t.Count(), 2);
        assert_eq!(t.Root(), a);
        assert_eq!(t.Element(a), &5);
        assert_eq!(t.Parent(a), CUtlRBTree::<i32>::InvalidIndex());
        assert!(t.IsRoot(a));
        assert!(t.IsValid());
        assert_ne!(t.Find(&3), CUtlRBTree::<i32>::InvalidIndex());
        assert_eq!(t.FirstInorder(), t.Find(&3));
        assert_eq!(t.LastInorder(), a);
        assert_eq!(t.Depth(a), t.tree_depth());
        assert!(t.Remove(&5));
        t.RemoveAll();
        assert_eq!(t.Count(), 0);
    }

    #[test]
    fn interleaved_stress_vs_sorted_model() {
        let mut rnd = lcg(424242);
        let mut t: CUtlRBTree<i32> = CUtlRBTree::with_default_less();
        let mut model: Vec<i32> = Vec::new();
        for step in 0..500 {
            let v = (rnd() % 80) as i32;
            if step % 3 == 2 && !model.is_empty() {
                let victim = model[(rnd() as usize) % model.len()];
                assert!(t.remove(&victim), "шаг {step}: remove {victim}");
                let pos = model.iter().position(|&x| x == victim).unwrap();
                model.remove(pos);
            } else {
                t.insert(v);
                let pos = model.iter().position(|&x| x >= v).unwrap_or(model.len());
                model.insert(pos, v);
            }
            assert_eq!(inorder_vals(&t), model, "шаг {step}");
            if step % 50 == 0 {
                assert!(t.is_valid_paranoid(), "шаг {step}");
            }
        }
        assert!(t.is_valid_paranoid());
        assert_eq!(t.count(), model.len());
        for &v in &model {
            assert_ne!(t.find(&v), CUtlRBTree::<i32>::invalid_index());
        }
    }

    #[test]
    fn structural_accessors() {
        let t = tree(&[2, 1, 3]);
        let r = t.root();
        assert_eq!(t[r], 2);
        assert!(t.is_root(r));
        assert!(!t.is_leaf(r));
        let l = t.left_child(r);
        let rr = t.right_child(r);
        assert_eq!(t[l], 1);
        assert_eq!(t[rr], 3);
        assert!(t.is_left_child(l));
        assert!(t.is_right_child(rr));
        assert!(t.is_leaf(l) && t.is_leaf(rr));
        assert_eq!(t.parent(l), r);
        assert_eq!(t.tree_depth(), 2);
        assert_eq!(t.depth(l), 1);
        assert!(t.is_red(l) && t.is_black(r));
        assert_eq!(t.color(r), NodeColor::Black);
    }
}
