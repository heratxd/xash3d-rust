//! PASS 1 port of `xash3d/mainui/miniutl/utlvector.h` (1062 lines, Valve
//! `CUtlVector<T,A=CUtlMemory<T>>`), plus the exact allocation arithmetic of
//! its allocator from `utlmemory.cpp` (`UtlMemory_CalcNewAllocationCount`,
//! lines 182-225), which the header delegates to via `m_Memory.Grow/EnsureCapacity/Purge`.
//!
//! # Exact grow factors (REAL, not Vec heuristics)
//!
//! `CUtlMemoryBase::Grow(num)` requests `old_alloc + num` and recomputes the
//! allocation count with [`utl_memory_calc_new_allocation_count`]:
//!
//! * `grow_size != 0`: `alloc = ((1 + ((new_size-1)/grow_size)) * grow_size)`
//!   (integer division, truncating toward zero like C).
//! * `grow_size == 0`: if `alloc == 0`, `alloc = (31 + bytes_item)/bytes_item`
//!   ("at least a cache line"; `bytes_item==0` (ZST) -> 256). Then
//!   `max_step = max(1, 256*1024*1024 / bytes_item)` (bytes_item==0 treated as 1)
//!   and `while alloc < new_size { alloc += min(alloc, max_step) }`
//!   (`#ifndef _XBOX` branch; doubling capped at 256 MB per step).
//!
//! Examples: `i32` (4 B) empty -> 8, 16, 32, 64...; `u8` -> 32, 64...;
//! `u64` (8 B) -> 4, 8, 16...; grow_size=4 -> 4, 8, 12, 16...
//! `EnsureCapacity` is different: it sets the allocation to *exactly* `num`.
//! `Purge(n)` (via `Compact`) shrinks to exactly `n`.
//!
//! [`CUtlVector::num_allocated`] returns this tracked C++ allocation count,
//! never `Vec::capacity` (Rust's Vec may over-allocate internally; that is
//! unobservable through this API and deliberately not reported).
//!
//! # Deviations forced by Rust (documented, PASS 1)
//!
//! * C++ `Assert`/`DbgAssert` are debug-only; here precondition violations
//!   (invalid index, negative sizes, growing an external/fixed buffer) panic
//!   always. Release C++ silently returned/continues into UB there.
//! * External buffers are *copied* into an owned `Vec` flagged external
//!   (no aliasing of the caller's memory). Grow/EnsureCapacity on external
//!   panic (C++ `Assert(0)` + return); `Purge`/`Compact` on external are
//!   silent no-ops for the allocation count, exactly like C++.
//! * `memmove`-based shifts become real `Vec` moves; element construction is
//!   `T::default()` / `Clone`. `GrowVector` (protected in C++, advancing
//!   `m_Size` over uninitialized slots) exists here only as a private
//!   allocation-ensuring helper; `len` only grows once elements are built.
//! * C++ has no copy constructor (protected); assignment goes through
//!   `CopyArray`. Rust adds a deep `Clone` mirroring `CCopyableUtlVector`'s
//!   copy constructor (`grow_size=0`, then copy elements).
//! * `Validate` under `DBGFLAG_VALIDATE` is reduced to [`CUtlVector::validate`]
//!   checking internal invariants; there is no `CValidator` in this crate.
//! * `PurgeAndDeleteElements` drops the element values themselves; this is a
//!   true "delete pointee" only for owning element types (`Box<U>`, `String`,
//!   `Rc<U>`...), which is the `CUtlVectorAutoPurge` use case. A plain
//!   `*mut U` element is just dropped (pointee leaked), unlike C++ `delete`.

use std::ops::{Deref, DerefMut, Index, IndexMut};

/// `CUtlMemoryBase::EXTERNAL_BUFFER_MARKER` (`utlmemory.h:96`).
pub const EXTERNAL_BUFFER_MARKER: i32 = -1;
/// `CUtlMemoryBase::EXTERNAL_CONST_BUFFER_MARKER` (`utlmemory.h:97`).
pub const EXTERNAL_CONST_BUFFER_MARKER: i32 = -2;

/// `UtlMemory_CalcNewAllocationCount` (`utlmemory.cpp:182`), exact integer
/// arithmetic. C++ `int` overflow is UB; here intermediate math is `i64`
/// and the result saturates at `i32::MAX`.
pub fn utl_memory_calc_new_allocation_count(
    mut allocation_count: i32,
    grow_size: i32,
    new_size: i32,
    bytes_item: i32,
) -> i32 {
    if grow_size != 0 {
        // C truncation toward zero is also Rust's i64 division semantics.
        let v = (1 + (new_size as i64 - 1) / grow_size as i64) * grow_size as i64;
        return v.clamp(i32::MIN as i64, i32::MAX as i64) as i32;
    }
    if allocation_count == 0 {
        if bytes_item > 0 {
            allocation_count = (31 + bytes_item) / bytes_item;
        } else {
            // AssertMsg1(false, ...) in C++; fallback there is 256.
            allocation_count = 256;
        }
    }
    let denom = if bytes_item > 0 { bytes_item as i64 } else { 1 };
    let max_grow_step = (256 * 1024 * 1024i64 / denom).max(1);
    let mut alloc = allocation_count as i64;
    while alloc < new_size as i64 {
        alloc += alloc.min(max_grow_step);
    }
    alloc.min(i32::MAX as i64) as i32
}

/// C `strcmp` semantics (values compared as `unsigned char`, implicit NUL
/// terminators; bytes after the first NUL in a `&str` are ignored, as they
/// cannot occur in a C string). Returns the byte difference, like C.
pub fn c_strcmp(a: &str, b: &str) -> i32 {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let mut i = 0usize;
    loop {
        let ca = a.get(i).copied().unwrap_or(0);
        let cb = b.get(i).copied().unwrap_or(0);
        if ca != cb {
            return ca as i32 - cb as i32;
        }
        if ca == 0 {
            return 0;
        }
        i += 1;
    }
}

/// `FOR_EACH_VEC(vecName, iteratorName)` (`utlvector.h:22`): forward index
/// loop `0..Count()`. Rust cannot use a macro as a statement prefix
/// (`for_each_vec!(v, i) { ... }` fails: a macro_rules fragment cannot end
/// a `for` header), so the body is passed in: `for_each_vec!(v, i, { ... })`.
/// The vector expression is evaluated once (C++ re-evaluates it every
/// iteration).
#[macro_export]
macro_rules! for_each_vec {
    ($vec:expr, $iter:ident, $body:block) => {
        for $iter in 0..$vec.count() $body
    };
}

/// `FOR_EACH_VEC_BACK(vecName, iteratorName)` (`utlvector.h:24`): reverse
/// index loop `Count()-1 ..= 0`. Body-in-invocation form, see
/// [`for_each_vec`].
#[macro_export]
macro_rules! for_each_vec_back {
    ($vec:expr, $iter:ident, $body:block) => {
        for $iter in (0..$vec.count()).rev() $body
    };
}

fn bytes_of<T>() -> i32 {
    std::mem::size_of::<T>() as i32
}

//-----------------------------------------------------------------------------
// CUtlVector<T, A = CUtlMemory<T>>
//-----------------------------------------------------------------------------
/// Growable array. `m_Memory` of the original is split into the element
/// storage plus the tracked allocator state (`allocation_count`, `grow_size`,
/// external markers, fixed capacity); `m_Size` is `size`
/// (invariant: `size == elems.len()`).
pub struct CUtlVector<T> {
    elems: Vec<T>,
    /// `CUtlMemoryBase::m_nAllocationCount` (ignored when `fixed_max` is set).
    allocation_count: i32,
    /// `CUtlMemoryBase::m_nGrowSize`; negative only for external buffers.
    grow_size: i32,
    /// `m_Size`.
    size: i32,
    /// `Some(MAX)` for `CUtlVectorFixed` (CUtlMemoryFixed: allocation is
    /// always MAX, Grow asserts, Purge() is a no-op, Purge(n) asserts).
    fixed_max: Option<i32>,
}

impl<T> CUtlVector<T> {
    /// `CUtlVector(int growSize = 0, int initSize = 0)`. Note `initSize` is
    /// the initial *allocation* count, not the element count: `Count()==0`,
    /// `NumAllocated()==initSize`.
    pub fn new(grow_size: i32, init_size: i32) -> Self {
        assert!(grow_size >= 0, "CUtlVector: growSize must be >= 0, got {grow_size}");
        assert!(init_size >= 0, "CUtlVector: initSize must be >= 0, got {init_size}");
        let mut elems = Vec::new();
        if init_size > 0 {
            elems
                .try_reserve_exact(init_size as usize)
                .expect("CUtlVector: initial allocation failed");
        }
        Self {
            elems,
            allocation_count: init_size,
            grow_size,
            size: 0,
            fixed_max: None,
        }
    }

    /// `CUtlVector(T* pMemory, int allocationCount, int numElements = 0)`:
    /// wraps externally supplied memory (`EXTERNAL_BUFFER_MARKER`). The
    /// memory is copied into owned storage (see crate docs); the allocation
    /// count and element count are taken verbatim.
    pub fn from_external_memory(p_memory: &[T], allocation_count: i32, num_elements: i32) -> Self
    where
        T: Clone,
    {
        assert!(allocation_count >= 0, "external allocationCount must be >= 0");
        assert!(
            num_elements >= 0 && num_elements <= allocation_count,
            "external numElements {num_elements} outside allocationCount {allocation_count}"
        );
        assert!(
            p_memory.len() >= num_elements as usize,
            "external buffer shorter than numElements"
        );
        Self {
            elems: p_memory[..num_elements as usize].to_vec(),
            allocation_count,
            grow_size: EXTERNAL_BUFFER_MARKER,
            size: num_elements,
            fixed_max: None,
        }
    }

    /// Two-argument form used by `CUtlVectorFixed`/`CCopyableUtlVector`
    /// constructors: `(pMemory, numElements)` is `allocationCount` here and
    /// the element count defaults to 0, exactly as in C++.
    pub fn from_external_memory_sized(p_memory: &[T], num_elements: i32) -> Self
    where
        T: Clone,
    {
        Self::from_external_memory(p_memory, num_elements, 0)
    }

    fn fixed_new(grow_size: i32, init_size: i32, max_size: usize) -> Self {
        assert!(grow_size >= 0, "CUtlVectorFixed: growSize must be >= 0");
        let max = max_size as i32;
        assert!(
            init_size == 0 || init_size == max,
            "CUtlVectorFixed: initSize must be 0 or MAX_SIZE ({max}), got {init_size}"
        );
        Self {
            elems: Vec::new(),
            allocation_count: max,
            grow_size,
            size: 0,
            fixed_max: Some(max),
        }
    }

    fn sync_size(&mut self) {
        // m_Size mirrors the live element count. (C++ GrowVector advances
        // m_Size over not-yet-constructed slots; here size only moves once
        // elements are actually inserted, so `size` is derived from len.)
        self.size = self.elems.len() as i32;
    }

    // ----- allocator (CUtlMemoryBase) emulation -----

    /// `IsExternallyAllocated()`: `m_nGrowSize < 0`.
    pub fn is_externally_allocated(&self) -> bool {
        self.grow_size < 0
    }

    /// `IsReadOnly()`: const external buffer. CUtlVector has no const-external
    /// constructor, so this is always false here, but kept for parity.
    pub fn is_read_only(&self) -> bool {
        self.grow_size == EXTERNAL_CONST_BUFFER_MARKER
    }

    fn reserve_tracked(&mut self) {
        let want = (self.allocation_count.max(0) as usize).max(self.elems.len());
        let len = self.elems.len();
        if want > len {
            // Tracked count is authoritative; Vec capacity is not reported.
            let _ = self.elems.try_reserve_exact(want - len);
        }
    }

    /// `CUtlMemoryBase::Grow(num)`.
    fn memory_grow(&mut self, num: i32) {
        assert!(num > 0, "CUtlMemory::Grow: num must be > 0, got {num}");
        if self.fixed_max.is_some() {
            panic!("CUtlMemoryFixed::Grow: Assert(0) - fixed memory cannot grow");
        }
        if self.is_externally_allocated() {
            panic!("CUtlMemory::Grow: Assert(0) - cannot grow externally allocated memory");
        }
        let requested = self.allocation_count + num;
        self.allocation_count =
            utl_memory_calc_new_allocation_count(self.allocation_count, self.grow_size, requested, bytes_of::<T>());
        self.reserve_tracked();
    }

    /// `CUtlMemoryBase::EnsureCapacity(num)`: exact-size allocation.
    fn memory_ensure_capacity(&mut self, num: i32) {
        if let Some(max) = self.fixed_max {
            assert!(num <= max, "CUtlMemoryFixed::EnsureCapacity: num {num} > SIZE {max}");
            return;
        }
        if self.allocation_count >= num {
            return;
        }
        if self.is_externally_allocated() {
            panic!("CUtlMemory::EnsureCapacity: Assert(0) - external memory cannot grow");
        }
        self.allocation_count = num;
        self.reserve_tracked();
    }

    /// `CUtlMemoryBase::Purge()`: frees everything unless external/fixed.
    fn memory_purge_all(&mut self) {
        if self.fixed_max.is_some() || self.is_externally_allocated() {
            return;
        }
        self.allocation_count = 0;
        self.elems.shrink_to_fit();
    }

    /// `CUtlMemoryBase::Purge(numElements, bRealloc = true)`.
    fn memory_purge_n(&mut self, num_elements: i32, realloc: bool) {
        if self.fixed_max.is_some() {
            panic!("CUtlMemoryFixed::Purge(n): Assert(0) - not implemented for fixed memory");
        }
        assert!(num_elements >= 0, "CUtlMemory::Purge(n): n must be >= 0");
        if num_elements > self.allocation_count {
            // C++: Assert(...) then return. Debug-faithful panic.
            panic!(
                "CUtlMemory::Purge(n): n {num_elements} > allocationCount {} (grow request in disguise)",
                self.allocation_count
            );
        }
        if num_elements == 0 {
            self.memory_purge_all();
            return;
        }
        if self.is_externally_allocated() || num_elements == self.allocation_count {
            return;
        }
        self.allocation_count = num_elements;
        if realloc {
            self.elems.shrink_to_fit();
        }
    }

    /// `GrowVector(num = 1)` (protected in C++): grows the *allocation* so
    /// `Count()+num` fits. In C++ it also advances `m_Size` over
    /// uninitialized slots; here callers construct elements right after, so
    /// only the allocation is grown and `m_Size` follows the Vec length.
    pub(crate) fn grow_vector(&mut self, num: i32) {
        assert!(num >= 0, "GrowVector: num must be >= 0, got {num}");
        if self.size + num > self.num_allocated() {
            let diff = self.size + num - self.num_allocated();
            // For fixed memory num_allocated()==MAX and memory_grow panics.
            self.memory_grow(diff);
        }
    }

    // ----- element access -----

    /// `Count()`.
    pub fn count(&self) -> i32 {
        self.size
    }

    /// Rust convenience: element count as `usize`.
    pub fn len(&self) -> usize {
        self.elems.len()
    }

    /// `IsEmpty()`.
    pub fn is_empty(&self) -> bool {
        self.count() == 0
    }

    /// `IsValidIndex(i)`: `0 <= i < Count()`.
    pub fn is_valid_index(&self, i: i32) -> bool {
        i >= 0 && i < self.size
    }

    /// `InvalidIndex()`: always -1.
    pub const INVALID_INDEX: i32 = -1;

    /// `InvalidIndex()` as a function, mirroring the C++ static method.
    pub fn invalid_index() -> i32 {
        -1
    }

    fn assert_valid_index(&self, i: i32) {
        assert!(
            self.is_valid_index(i),
            "CUtlVector: index {i} invalid (Count={})",
            self.size
        );
    }

    /// `Element(i) const`.
    pub fn element(&self, i: i32) -> &T {
        self.assert_valid_index(i);
        &self.elems[i as usize]
    }

    /// `Element(i)` (mutable). Rust cannot overload on mutability, hence the
    /// `_mut` suffix; `v[i]` via `IndexMut` is the same operation.
    pub fn element_mut(&mut self, i: i32) -> &mut T {
        self.assert_valid_index(i);
        let idx = i as usize;
        &mut self.elems[idx]
    }

    /// `Head() const` (`DbgAssert(m_Size > 0)` in C++; panics when empty).
    pub fn head(&self) -> &T {
        assert!(self.size > 0, "CUtlVector::Head on empty vector");
        &self.elems[0]
    }

    /// `Head()` (mutable).
    pub fn head_mut(&mut self) -> &mut T {
        assert!(self.size > 0, "CUtlVector::Head on empty vector");
        &mut self.elems[0]
    }

    /// `Tail() const` (panics when empty).
    pub fn tail(&self) -> &T {
        assert!(self.size > 0, "CUtlVector::Tail on empty vector");
        &self.elems[self.elems.len() - 1]
    }

    /// `Tail()` (mutable).
    pub fn tail_mut(&mut self) -> &mut T {
        assert!(self.size > 0, "CUtlVector::Tail on empty vector");
        let last = self.elems.len() - 1;
        &mut self.elems[last]
    }

    /// `Base() const`: the contiguous element storage. (In C++ this pointer
    /// can be invalidated by adding elements; a Rust borrow cannot outlive
    /// a subsequent `&mut` call, which enforces the same rule safely.)
    pub fn base(&self) -> &[T] {
        &self.elems
    }

    /// `Base()` (mutable).
    pub fn base_mut(&mut self) -> &mut [T] {
        &mut self.elems
    }

    /// Rust iterator over immutable elements.
    pub fn iter(&self) -> std::slice::Iter<'_, T> {
        self.elems.iter()
    }

    /// Rust iterator over mutable elements.
    pub fn iter_mut(&mut self) -> std::slice::IterMut<'_, T> {
        self.elems.iter_mut()
    }

    // ----- insertion: default-constructed elements -----

    fn assert_insert_pos(&self, elem: i32) {
        assert!(
            elem == self.count() || self.is_valid_index(elem),
            "CUtlVector: insert position {elem} invalid (Count={})",
            self.size
        );
    }

    fn assert_src_not_in_self(&self, src: *const T, num: usize) {
        if num == 0 || self.elems.is_empty() || std::mem::size_of::<T>() == 0 {
            return;
        }
        let bytes = std::mem::size_of::<T>();
        let lo = self.elems.as_ptr() as usize;
        let hi = lo + self.elems.len() * bytes;
        let slo = src as usize;
        let shi = slo + num * bytes;
        assert!(
            shi <= lo || slo >= hi,
            "CUtlVector: source range overlaps the vector itself (reallocation would invalidate it)"
        );
    }

    /// `InsertBefore(elem)` (default constructor via `Construct`).
    pub fn insert_before_default(&mut self, elem: i32) -> i32
    where
        T: Default,
    {
        self.assert_insert_pos(elem);
        self.grow_vector(1);
        self.elems.insert(elem as usize, T::default());
        self.sync_size();
        elem
    }

    /// `InsertAfter(elem)` (default).
    pub fn insert_after_default(&mut self, elem: i32) -> i32
    where
        T: Default,
    {
        self.insert_before_default(elem.checked_add(1).expect("InsertAfter overflow"))
    }

    /// `AddToHead()` (default).
    pub fn add_to_head_default(&mut self) -> i32
    where
        T: Default,
    {
        self.insert_before_default(0)
    }

    /// `AddToTail()` (default).
    pub fn add_to_tail_default(&mut self) -> i32
    where
        T: Default,
    {
        let pos = self.size;
        self.insert_before_default(pos)
    }

    /// `AddToTailGetPtr()` (default element, mutable reference to it).
    pub fn add_to_tail_get_ptr(&mut self) -> &mut T
    where
        T: Default,
    {
        let idx = self.add_to_tail_default();
        self.element_mut(idx)
    }

    // ----- insertion: copy-constructed elements -----

    /// `InsertBefore(elem, src)` taking the value by move (Rust form of the
    /// C++ `const T&` + copy-construct).
    pub fn insert_before(&mut self, elem: i32, src: T) -> i32 {
        self.assert_insert_pos(elem);
        self.grow_vector(1);
        self.elems.insert(elem as usize, src);
        self.sync_size();
        elem
    }

    /// `InsertAfter(elem, src)` (by move).
    pub fn insert_after(&mut self, elem: i32, src: T) -> i32 {
        self.insert_before(elem.checked_add(1).expect("InsertAfter overflow"), src)
    }

    /// `AddToHead(src)` (by move).
    pub fn add_to_head(&mut self, src: T) -> i32 {
        self.insert_before(0, src)
    }

    /// `AddToTail(src)` (by move).
    pub fn add_to_tail(&mut self, src: T) -> i32 {
        let pos = self.size;
        self.insert_before(pos, src)
    }

    /// `InsertBefore(elem, const T&)` ref form (`CopyConstruct`); asserts the
    /// source does not point inside this vector, as C++ does.
    pub fn insert_before_copy(&mut self, elem: i32, src: &T) -> i32
    where
        T: Clone,
    {
        self.assert_src_not_in_self(src as *const T, 1);
        let v = src.clone();
        self.insert_before(elem, v)
    }

    /// `InsertAfter(elem, const T&)` ref form.
    pub fn insert_after_copy(&mut self, elem: i32, src: &T) -> i32
    where
        T: Clone,
    {
        self.insert_before_copy(elem.checked_add(1).expect("InsertAfter overflow"), src)
    }

    /// `AddToHead(const T&)` ref form.
    pub fn add_to_head_copy(&mut self, src: &T) -> i32
    where
        T: Clone,
    {
        self.insert_before_copy(0, src)
    }

    /// `AddToTail(const T&)` ref form.
    pub fn add_to_tail_copy(&mut self, src: &T) -> i32
    where
        T: Clone,
    {
        let pos = self.size;
        self.insert_before_copy(pos, src)
    }
    // ----- insertion: multiple elements -----

    fn insert_multiple_before_vec(&mut self, elem: i32, values: Vec<T>) -> i32 {
        let num = values.len() as i32;
        if num == 0 {
            return elem; // C++: returns before validating elem
        }
        self.assert_insert_pos(elem);
        self.grow_vector(num);
        let start = elem as usize;
        for (i, v) in values.into_iter().enumerate() {
            self.elems.insert(start + i, v);
        }
        self.sync_size();
        elem
    }

    /// `InsertMultipleBefore(elem, num, pToCopy)`: default-constructs `num`
    /// elements, then overwrites them from `p_to_copy[..num]` when given.
    /// `num == 0` returns `elem` without any validation, as in C++.
    pub fn insert_multiple_before(&mut self, elem: i32, num: i32, p_to_copy: Option<&[T]>) -> i32
    where
        T: Default + Clone,
    {
        if num == 0 {
            return elem;
        }
        assert!(num > 0, "InsertMultipleBefore: num must be >= 0, got {num}");
        let values: Vec<T> = match p_to_copy {
            Some(s) => {
                assert!(s.len() >= num as usize, "InsertMultipleBefore: source shorter than num");
                self.assert_src_not_in_self(s.as_ptr(), num as usize);
                s[..num as usize].to_vec()
            }
            None => (0..num).map(|_| T::default()).collect(),
        };
        self.insert_multiple_before_vec(elem, values)
    }

    /// `InsertMultipleBefore` default-only form.
    pub fn insert_multiple_before_default(&mut self, elem: i32, num: i32) -> i32
    where
        T: Default,
    {
        assert!(num >= 0, "InsertMultipleBefore: num must be >= 0, got {num}");
        let values: Vec<T> = (0..num).map(|_| T::default()).collect();
        self.insert_multiple_before_vec(elem, values)
    }

    /// `InsertMultipleBefore` with an explicit source slice.
    pub fn insert_multiple_before_copy(&mut self, elem: i32, num: i32, p_to_copy: &[T]) -> i32
    where
        T: Clone,
    {
        assert!(num >= 0, "InsertMultipleBefore: num must be >= 0, got {num}");
        assert!(p_to_copy.len() >= num as usize, "InsertMultipleBefore: source shorter than num");
        self.assert_src_not_in_self(p_to_copy.as_ptr(), num as usize);
        let values = p_to_copy[..num as usize].to_vec();
        self.insert_multiple_before_vec(elem, values)
    }

    /// `InsertMultipleAfter(elem, num, pToCopy)`.
    pub fn insert_multiple_after(&mut self, elem: i32, num: i32, p_to_copy: Option<&[T]>) -> i32
    where
        T: Default + Clone,
    {
        let pos = elem.checked_add(1).expect("InsertMultipleAfter overflow");
        self.insert_multiple_before(pos, num, p_to_copy)
    }

    /// `InsertMultipleAfter` default-only form.
    pub fn insert_multiple_after_default(&mut self, elem: i32, num: i32) -> i32
    where
        T: Default,
    {
        let pos = elem.checked_add(1).expect("InsertMultipleAfter overflow");
        self.insert_multiple_before_default(pos, num)
    }

    /// `InsertMultipleAfter` with an explicit source slice.
    pub fn insert_multiple_after_copy(&mut self, elem: i32, num: i32, p_to_copy: &[T]) -> i32
    where
        T: Clone,
    {
        let pos = elem.checked_add(1).expect("InsertMultipleAfter overflow");
        self.insert_multiple_before_copy(pos, num, p_to_copy)
    }

    /// `AddMultipleToHead(num)` (default-constructed at the head).
    pub fn add_multiple_to_head(&mut self, num: i32) -> i32
    where
        T: Default,
    {
        self.insert_multiple_before_default(0, num)
    }

    /// `AddMultipleToTail(num, pToCopy = NULL)`.
    pub fn add_multiple_to_tail(&mut self, num: i32, p_to_copy: Option<&[T]>) -> i32
    where
        T: Default + Clone,
    {
        let pos = self.size;
        self.insert_multiple_before(pos, num, p_to_copy)
    }

    /// `AddMultipleToTail(num)` default-only form.
    pub fn add_multiple_to_tail_default(&mut self, num: i32) -> i32
    where
        T: Default,
    {
        let pos = self.size;
        self.insert_multiple_before_default(pos, num)
    }

    /// `AddMultipleToTail(num, pToCopy)` slice form.
    pub fn add_multiple_to_tail_copy(&mut self, num: i32, p_to_copy: &[T]) -> i32
    where
        T: Clone,
    {
        let pos = self.size;
        self.insert_multiple_before_copy(pos, num, p_to_copy)
    }

    /// `AddVectorToTail(src)`. C++ asserts in debug if `src` is this vector
    /// (source-inside check in `AddMultipleToTail`); here the source is
    /// snapshotted first, so self-append works (extension, no UB).
    pub fn add_vector_to_tail(&mut self, src: &CUtlVector<T>) -> i32
    where
        T: Clone,
    {
        let values = src.elems.clone();
        let pos = self.size;
        self.insert_multiple_before_vec(pos, values)
    }

    // ----- count / capacity -----

    /// `SetCount(count)`: matches the element count exactly, adding
    /// default-constructed elements at the tail or removing from the tail.
    /// Shrinking destructs in C++ reverse order (`SetCount` walks the removed
    /// range backwards); `pop` preserves that order here.
    pub fn set_count(&mut self, count: i32)
    where
        T: Default,
    {
        if count > self.size {
            self.grow_vector(count - self.size);
            self.elems.resize_with(count as usize, T::default);
        } else if count >= 0 {
            while self.elems.len() > count as usize {
                let _ = self.elems.pop();
            }
        } else {
            panic!("CUtlVector::SetCount: count must be >= 0, got {count}");
        }
        self.sync_size();
    }

    /// `CopyArray(pArray, size)`: `SetCount(size)` then assign each element.
    pub fn copy_array(&mut self, p_array: &[T])
    where
        T: Clone + Default,
    {
        self.copy_array_sized(p_array, p_array.len() as i32);
    }

    /// `CopyArray(pArray, size)` with an explicit element count.
    pub fn copy_array_sized(&mut self, p_array: &[T], size: i32)
    where
        T: Clone + Default,
    {
        assert!(size >= 0, "CopyArray: size must be >= 0, got {size}");
        assert!(
            p_array.len() >= size as usize,
            "CopyArray: source shorter than size"
        );
        self.assert_src_not_in_self(p_array.as_ptr(), size as usize);
        self.set_count(size);
        for i in 0..size as usize {
            self.elems[i] = p_array[i].clone();
        }
    }

    /// `operator=`: `CopyArray(other.Base(), other.Count())`. Keeps this
    /// vector's grow size (and fixed/external allocator kind).
    pub fn assign(&mut self, other: &CUtlVector<T>)
    where
        T: Clone + Default,
    {
        // Snapshot first so assign-from-self cannot alias (the C++ range
        // assert forbids it; here it is simply a no-op-equivalent copy).
        if std::ptr::eq(self, other) {
            return;
        }
        self.copy_array(&other.elems);
    }

    /// `Swap(vec)`: swaps storage, allocation count, grow size (and the
    /// fixed-capacity flag; C++ cannot even instantiate `Swap` for
    /// `CUtlMemoryFixed`, which has no `Swap` method).
    pub fn swap(&mut self, vec: &mut CUtlVector<T>) {
        std::mem::swap(&mut self.elems, &mut vec.elems);
        std::mem::swap(&mut self.allocation_count, &mut vec.allocation_count);
        std::mem::swap(&mut self.grow_size, &mut vec.grow_size);
        std::mem::swap(&mut self.size, &mut vec.size);
        std::mem::swap(&mut self.fixed_max, &mut vec.fixed_max);
        debug_assert_eq!(self.size, self.elems.len() as i32);
        debug_assert_eq!(vec.size, vec.elems.len() as i32);
    }

    /// `EnsureCapacity(num)` (reaches `CUtlMemoryBase::EnsureCapacity`:
    /// allocation becomes *exactly* `num` when it grows).
    pub fn ensure_capacity(&mut self, num: i32) {
        self.memory_ensure_capacity(num);
    }

    /// `EnsureCount(num)`: adds default elements at the tail until
    /// `Count() >= num`.
    pub fn ensure_count(&mut self, num: i32)
    where
        T: Default,
    {
        if self.count() < num {
            self.add_multiple_to_tail_default(num - self.count());
        }
    }

    /// `NumAllocated()`. For fixed vectors this is always `MAX_SIZE`.
    pub fn num_allocated(&self) -> i32 {
        match self.fixed_max {
            Some(max) => max,
            None => self.allocation_count,
        }
    }

    /// Rust convenience alias for [`CUtlVector::num_allocated`] (tracked
    /// C++ allocation count, *not* `Vec::capacity`).
    pub fn capacity(&self) -> i32 {
        self.num_allocated()
    }

    /// `SetGrowSize(size)` (`CUtlMemoryBase::SetGrowSize` asserts
    /// `!IsExternallyAllocated() && size >= 0`).
    /// For `CUtlVectorFixed`, C++ `CUtlMemoryFixed::SetGrowSize` is a no-op.
    pub fn set_grow_size(&mut self, size: i32) {
        if self.fixed_max.is_some() {
            return;
        }
        assert!(!self.is_externally_allocated(), "SetGrowSize on externally allocated memory");
        assert!(size >= 0, "SetGrowSize: size must be >= 0, got {size}");
        self.grow_size = size;
    }

    /// Current `m_nGrowSize` (including external markers -1/-2).
    pub fn grow_size(&self) -> i32 {
        self.grow_size
    }
    // ----- search (needs operator==) -----

    /// `Find(src)`: first index equal to `src`, or `InvalidIndex()` (-1).
    pub fn find(&self, src: &T) -> i32
    where
        T: PartialEq,
    {
        for (i, e) in self.elems.iter().enumerate() {
            if e == src {
                return i as i32;
            }
        }
        Self::INVALID_INDEX
    }

    /// `HasElement(src)`.
    pub fn has_element(&self, src: &T) -> bool
    where
        T: PartialEq,
    {
        self.find(src) != Self::INVALID_INDEX
    }

    // ----- removal -----

    /// `FastRemove(elem)`: order not preserved; the last element is moved
    /// into the removed slot (`memcpy` in C++, `swap_remove` here).
    pub fn fast_remove(&mut self, elem: i32) {
        self.assert_valid_index(elem);
        self.elems.swap_remove(elem as usize);
        self.sync_size();
    }

    /// `Remove(elem)`: order preserved, elements shift left.
    pub fn remove(&mut self, elem: i32) {
        self.assert_valid_index(elem);
        let _ = self.elems.remove(elem as usize);
        self.sync_size();
    }

    /// `FindAndRemove(src)`: removes the first occurrence, preserving order.
    pub fn find_and_remove(&mut self, src: &T) -> bool
    where
        T: PartialEq,
    {
        let elem = self.find(src);
        if elem != Self::INVALID_INDEX {
            self.remove(elem);
            true
        } else {
            false
        }
    }

    /// `FindAndFastRemove(src)`: removes the first occurrence, order not
    /// preserved.
    pub fn find_and_fast_remove(&mut self, src: &T) -> bool
    where
        T: PartialEq,
    {
        let elem = self.find(src);
        if elem != Self::INVALID_INDEX {
            self.fast_remove(elem);
            true
        } else {
            false
        }
    }

    /// `RemoveMultiple(elem, num)`: order preserved. C++ destructs the range
    /// in reverse order, then shifts left; removing from the back of the
    /// range downwards reproduces that destructor order here.
    pub fn remove_multiple(&mut self, elem: i32, num: i32) {
        assert!(elem >= 0 && num >= 0, "RemoveMultiple: elem/num must be >= 0");
        let end = elem.checked_add(num).expect("RemoveMultiple: elem+num overflow");
        assert!(
            end <= self.count(),
            "RemoveMultiple: elem+num ({end}) > Count ({})",
            self.size
        );
        for idx in (elem..end).rev() {
            let _ = self.elems.remove(idx as usize);
        }
        self.sync_size();
    }

    /// `RemoveMultipleFromTail(num)`: `num` is clamped to `Count()`;
    /// `num < 0` hits the C++ assert branch and panics here.
    pub fn remove_multiple_from_tail(&mut self, num: i32) {
        let n_to_remove = self.size.min(num);
        if n_to_remove > 0 {
            for _ in 0..n_to_remove {
                let _ = self.elems.pop();
            }
            self.sync_size();
        } else {
            assert!(num >= 0, "RemoveMultipleFromTail: num must be >= 0, got {num}");
        }
    }

    /// `RemoveAll()`: destructs elements in reverse order, keeps the
    /// allocation. Rust alias: [`CUtlVector::clear`].
    pub fn remove_all(&mut self) {
        while self.elems.pop().is_some() {}
        self.size = 0;
    }

    /// Rust convenience alias for [`CUtlVector::remove_all`].
    pub fn clear(&mut self) {
        self.remove_all();
    }

    /// `Purge()`: `RemoveAll()` + free the allocation (external and fixed
    /// memory keep their allocation count, as in C++).
    pub fn purge(&mut self) {
        self.remove_all();
        self.memory_purge_all();
    }

    /// `PurgeAndDeleteElements()`: C++ loops `delete Element(i)` forward,
    /// then `Purge()`. Here each element value is dropped forward (a real
    /// pointee delete only for owning types such as `Box<U>`; see crate docs).
    pub fn purge_and_delete_elements(&mut self) {
        for e in self.elems.drain(..) {
            drop(e);
        }
        self.size = 0;
        self.memory_purge_all();
    }

    /// `Compact()`: `m_Memory.Purge(m_Size)` — shrinks the allocation to
    /// exactly `Count()`. External: silent no-op. Fixed: C++
    /// `CUtlMemoryFixed::Purge(n)` is `Assert(0)`, so this panics.
    pub fn compact(&mut self) {
        let n = self.size;
        self.memory_purge_n(n, true);
    }

    /// `Reverse()`: in-place reversal via swaps.
    pub fn reverse(&mut self) {
        self.elems.reverse();
    }

    // ----- sorted search / insert / sort -----
    //
    // The C++ overloads take `bool (*)(const T&, const T&[, void* pCtx])`
    // less-functions. Rust forms take a closure `Fn(&T, &T) -> bool`, or
    // `Fn(&T, &T, &Ctx) -> bool` plus an explicit context reference.

    /// `SortedFind(search, pfnLessFunc)`.
    pub fn sorted_find<F>(&self, search: &T, less: F) -> i32
    where
        F: Fn(&T, &T) -> bool,
    {
        sorted_find_core(&self.elems, search, &less)
    }

    /// `SortedFind(search, pfnLessFunc, pLessContext)`.
    pub fn sorted_find_ctx<C, F>(&self, search: &T, less: &F, ctx: &C) -> i32
    where
        F: Fn(&T, &T, &C) -> bool,
    {
        sorted_find_core(&self.elems, search, &|a: &T, b: &T| less(a, b, ctx))
    }

    /// `SortedFindFirst(search, pfnLessFunc, pLessContext)` (C++ only has the
    /// context overload; the plain form is added for symmetry).
    pub fn sorted_find_first<F>(&self, search: &T, less: F) -> i32
    where
        F: Fn(&T, &T) -> bool,
    {
        sorted_find_first_core(&self.elems, search, &less)
    }

    /// `SortedFindFirst(search, pfnLessFunc, pLessContext)`.
    pub fn sorted_find_first_ctx<C, F>(&self, search: &T, less: &F, ctx: &C) -> i32
    where
        F: Fn(&T, &T, &C) -> bool,
    {
        sorted_find_first_core(&self.elems, search, &|a: &T, b: &T| less(a, b, ctx))
    }

    /// `SortedFindLessOrEqual(search, pfnLessFunc, start, stop)` (range,
    /// `stop` inclusive).
    pub fn sorted_find_less_or_equal_range<F>(
        &self,
        search: &T,
        less: F,
        start: i32,
        stop: i32,
    ) -> i32
    where
        F: Fn(&T, &T) -> bool,
    {
        sorted_find_less_or_equal_core(&self.elems, search, &less, start, stop)
    }

    /// `SortedFindLessOrEqual(search, pfnLessFunc)` (whole vector).
    pub fn sorted_find_less_or_equal<F>(&self, search: &T, less: F) -> i32
    where
        F: Fn(&T, &T) -> bool,
    {
        self.sorted_find_less_or_equal_range(search, less, 0, self.count() - 1)
    }

    /// `SortedFindLessOrEqual(search, pfnLessFunc, pCtx, start, stop)`.
    pub fn sorted_find_less_or_equal_ctx_range<C, F>(
        &self,
        search: &T,
        less: &F,
        ctx: &C,
        start: i32,
        stop: i32,
    ) -> i32
    where
        F: Fn(&T, &T, &C) -> bool,
    {
        sorted_find_less_or_equal_core(&self.elems, search, &|a: &T, b: &T| less(a, b, ctx), start, stop)
    }

    /// `SortedFindLessOrEqual(search, pfnLessFunc, pCtx)` (whole vector).
    pub fn sorted_find_less_or_equal_ctx<C, F>(&self, search: &T, less: &F, ctx: &C) -> i32
    where
        F: Fn(&T, &T, &C) -> bool,
    {
        self.sorted_find_less_or_equal_ctx_range(search, less, ctx, 0, self.count() - 1)
    }

    /// `SortedInsert(src, pfnLessFunc)` (by move): inserts after the last
    /// element `<= src`, returns the insertion index.
    pub fn sorted_insert<F>(&mut self, src: T, less: F) -> i32
    where
        F: Fn(&T, &T) -> bool,
    {
        let pos = self.sorted_find_less_or_equal(&src, less) + 1;
        self.grow_vector(1);
        self.elems.insert(pos as usize, src);
        self.sync_size();
        pos
    }

    /// `SortedInsert(const T&, pfnLessFunc)` ref form.
    pub fn sorted_insert_copy<F>(&mut self, src: &T, less: F) -> i32
    where
        F: Fn(&T, &T) -> bool,
        T: Clone,
    {
        self.assert_src_not_in_self(src as *const T, 1);
        let v = src.clone();
        self.sorted_insert(v, less)
    }

    /// `SortedInsert(src, pfnLessFunc, pLessContext)` (by move).
    pub fn sorted_insert_ctx<C, F>(&mut self, src: T, less: &F, ctx: &C) -> i32
    where
        F: Fn(&T, &T, &C) -> bool,
    {
        let pos = self.sorted_find_less_or_equal_ctx(&src, less, ctx) + 1;
        self.grow_vector(1);
        self.elems.insert(pos as usize, src);
        self.sync_size();
        pos
    }

    /// `SortedInsert(const T&, pfnLessFunc, pLessContext)` ref form.
    pub fn sorted_insert_copy_ctx<C, F>(&mut self, src: &T, less: &F, ctx: &C) -> i32
    where
        F: Fn(&T, &T, &C) -> bool,
        T: Clone,
    {
        self.assert_src_not_in_self(src as *const T, 1);
        let v = src.clone();
        self.sorted_insert_ctx(v, less, ctx)
    }

    /// `Sort(pfnCompare)`: C++ calls libc `qsort` with a comparator returning
    /// -1/0/1. Here `sort_unstable_by` with that comparator (unstable, like
    /// qsort; equal-element order is unspecified in both).
    pub fn sort<F>(&mut self, compare: F)
    where
        F: Fn(&T, &T) -> i32,
    {
        if self.elems.len() <= 1 {
            return; // C++ would DbgAssert in Head() on an empty vector
        }
        self.elems
            .sort_unstable_by(|a, b| compare(a, b).cmp(&0));
    }

    /// `Validate` / `ValidateSelfAndElements` reduced to an invariant check
    /// (size matches storage, allocation covers size, grow size sane).
    /// There is no `CValidator` in this crate.
    pub fn validate(&self) -> bool {
        self.size == self.elems.len() as i32
            && self.size >= 0
            && self.num_allocated() >= self.size
            && (self.grow_size >= 0 || self.is_externally_allocated())
            && self.fixed_max.map_or(true, |m| m == self.allocation_count)
    }
}

fn sorted_find_core<T, F>(elems: &[T], search: &T, less: &F) -> i32
where
    F: Fn(&T, &T) -> bool,
{
    let (mut start, mut stop) = (0i32, elems.len() as i32 - 1);
    while start <= stop {
        let mid = (start + stop) >> 1;
        if less(&elems[mid as usize], search) {
            start = mid + 1;
        } else if less(search, &elems[mid as usize]) {
            stop = mid - 1;
        } else {
            return mid;
        }
    }
    CUtlVector::<T>::INVALID_INDEX
}

fn sorted_find_first_core<T, F>(elems: &[T], search: &T, less: &F) -> i32
where
    F: Fn(&T, &T) -> bool,
{
    let (mut start, mut stop) = (0i32, elems.len() as i32 - 1);
    while start <= stop {
        let mid = (start + stop) >> 1;
        if less(&elems[mid as usize], search) {
            start = mid + 1;
        } else if less(search, &elems[mid as usize]) {
            stop = mid - 1;
        } else if start == mid {
            return mid;
        } else {
            stop = mid; // C++ keeps looking left: stop = mid (not mid-1)
        }
    }
    CUtlVector::<T>::INVALID_INDEX
}

fn sorted_find_less_or_equal_core<T, F>(
    elems: &[T],
    search: &T,
    less: &F,
    mut start: i32,
    mut stop: i32,
) -> i32
where
    F: Fn(&T, &T) -> bool,
{
    while start <= stop {
        let mid = (start + stop) >> 1;
        if less(&elems[mid as usize], search) {
            start = mid + 1;
        } else if less(search, &elems[mid as usize]) {
            stop = mid - 1;
        } else if stop == mid {
            return mid;
        } else if mid == start {
            if stop > mid && less(search, &elems[(mid + 1) as usize]) {
                return mid;
            } else {
                return mid + 1;
            }
        } else {
            start = mid;
        }
    }
    stop
}
impl<T> Default for CUtlVector<T> {
    fn default() -> Self {
        Self::new(0, 0)
    }
}

impl<T> Drop for CUtlVector<T> {
    fn drop(&mut self) {
        // C++ destructor: Purge() -> RemoveAll() (reverse destructor order).
        while self.elems.pop().is_some() {}
        self.size = 0;
    }
}

/// Deep copy. The C++ copy constructor is protected (non-copyable); the
/// copyable variants copy-construct via `BaseClass(0,0)` + `CopyArray`, and
/// this `Clone` mirrors exactly that: grow size 0 (fixed vectors keep their
/// fixed capacity), allocation recomputed by the grow rules for the copied
/// count, elements cloned. An external source becomes owned growable memory.
impl<T> Clone for CUtlVector<T>
where
    T: Clone,
{
    fn clone(&self) -> Self {
        let allocation_count = if self.fixed_max.is_some() {
            self.allocation_count
        } else if self.elems.is_empty() {
            0
        } else {
            // SetCount(size) on a fresh (0,0) vector: GrowVector(size) ->
            // CalcNewAllocationCount(0, 0, size, bytes).
            utl_memory_calc_new_allocation_count(0, 0, self.size, bytes_of::<T>())
        };
        Self {
            elems: self.elems.clone(),
            allocation_count,
            grow_size: 0,
            size: self.size,
            fixed_max: self.fixed_max,
        }
    }
}

impl<T> std::fmt::Debug for CUtlVector<T>
where
    T: std::fmt::Debug,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CUtlVector")
            .field("elems", &self.elems)
            .field("allocation_count", &self.num_allocated())
            .field("grow_size", &self.grow_size)
            .field("external", &self.is_externally_allocated())
            .finish()
    }
}

/// Element-wise equality only (allocation/grow state ignored; C++ defines
/// no `operator==` for the vector itself).
impl<T> PartialEq for CUtlVector<T>
where
    T: PartialEq,
{
    fn eq(&self, other: &Self) -> bool {
        self.elems == other.elems
    }
}

impl<T> Eq for CUtlVector<T> where T: Eq {}

impl<T> Index<i32> for CUtlVector<T> {
    type Output = T;
    fn index(&self, index: i32) -> &T {
        self.element(index)
    }
}

impl<T> IndexMut<i32> for CUtlVector<T> {
    fn index_mut(&mut self, index: i32) -> &mut T {
        self.element_mut(index)
    }
}

impl<T> Index<usize> for CUtlVector<T> {
    type Output = T;
    fn index(&self, index: usize) -> &T {
        let i = i32::try_from(index).expect("CUtlVector index overflow");
        self.element(i)
    }
}

impl<T> IndexMut<usize> for CUtlVector<T> {
    fn index_mut(&mut self, index: usize) -> &mut T {
        let i = i32::try_from(index).expect("CUtlVector index overflow");
        self.element_mut(i)
    }
}

impl<T> FromIterator<T> for CUtlVector<T> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        let mut v = Self::new(0, 0);
        for item in iter {
            v.add_to_tail(item);
        }
        v
    }
}

//-----------------------------------------------------------------------------
// CUtlVectorFixed<T, MAX_SIZE> / CCopyableUtlVectorFixed<T, MAX_SIZE>
//-----------------------------------------------------------------------------
/// `CUtlVectorFixed<T, MAX_SIZE>`: inherits `CUtlVector<T, CUtlMemoryFixed>`
/// in C++. delegating via `DerefMut` to an inner vector whose allocator is
/// fixed: `NumAllocated()` is always `MAX_SIZE`, growing panics, `Purge()`
/// keeps the (fixed) allocation, `Compact()` panics (`Assert(0)`), and
/// `SetGrowSize` is a no-op.
pub struct CUtlVectorFixed<T, const MAX_SIZE: usize> {
    inner: CUtlVector<T>,
}

impl<T, const MAX_SIZE: usize> CUtlVectorFixed<T, MAX_SIZE> {
    /// `CUtlVectorFixed(int growSize = 0, int initSize = 0)`; asserts
    /// `initSize == 0 || initSize == MAX_SIZE`.
    pub fn new(grow_size: i32, init_size: i32) -> Self {
        Self {
            inner: CUtlVector::fixed_new(grow_size, init_size, MAX_SIZE),
        }
    }

    /// `CUtlVectorFixed(T* pMemory, int numElements)`: the underlying
    /// `CUtlMemoryFixed(T*, int)` constructor is unconditionally `Assert(0)`
    /// and ignores the pointer (storage is the inline array), so this panics.
    pub fn from_external_memory(_p_memory: &[T], _num_elements: i32) -> Self {
        panic!("CUtlMemoryFixed external ctor: Assert(0) - fixed memory uses its inline storage");
    }

    /// `NumAllocated()` is always `MAX_SIZE` for fixed memory.
    pub fn num_allocated(&self) -> i32 {
        MAX_SIZE as i32
    }

    /// `EnsureCapacity(num)`: fixed memory only asserts `num <= MAX_SIZE`.
    pub fn ensure_capacity(&mut self, num: i32) {
        self.inner.ensure_capacity(num);
    }

    /// `Compact()`: fixed `Purge(n)` is `Assert(0)`; panics.
    pub fn compact(&mut self) {
        self.inner.compact();
    }

    /// `Purge()`: elements are removed; fixed allocation is unchanged.
    pub fn purge(&mut self) {
        self.inner.purge();
    }

    /// The fixed capacity.
    pub const fn max_size() -> usize {
        MAX_SIZE
    }
}

impl<T, const MAX_SIZE: usize> Default for CUtlVectorFixed<T, MAX_SIZE> {
    fn default() -> Self {
        Self::new(0, 0)
    }
}

impl<T, const MAX_SIZE: usize> Deref for CUtlVectorFixed<T, MAX_SIZE> {
    type Target = CUtlVector<T>;
    fn deref(&self) -> &CUtlVector<T> {
        &self.inner
    }
}

impl<T, const MAX_SIZE: usize> DerefMut for CUtlVectorFixed<T, MAX_SIZE> {
    fn deref_mut(&mut self) -> &mut CUtlVector<T> {
        &mut self.inner
    }
}

/// `CCopyableUtlVectorFixed<T, MAX_SIZE>`: fixed vector with a copy
/// constructor (`BaseClass(0,0)` + `CopyArray(vec.Base(), vec.Count())`).
pub struct CCopyableUtlVectorFixed<T, const MAX_SIZE: usize> {
    inner: CUtlVectorFixed<T, MAX_SIZE>,
}

impl<T, const MAX_SIZE: usize> CCopyableUtlVectorFixed<T, MAX_SIZE> {
    pub fn new(grow_size: i32, init_size: i32) -> Self {
        Self {
            inner: CUtlVectorFixed::new(grow_size, init_size),
        }
    }

    /// `CCopyableUtlVectorFixed(T* pMemory, int numElements)`: delegates to
    /// the fixed external ctor, which asserts/panics (see
    /// [`CUtlVectorFixed::from_external_memory`]).
    pub fn from_external_memory(p_memory: &[T], num_elements: i32) -> Self {
        let _ = CUtlVectorFixed::<T, MAX_SIZE>::from_external_memory(p_memory, num_elements);
        unreachable!()
    }

    /// Copy constructor: fresh `(0,0)` fixed vector + `CopyArray`.
    pub fn from_copy(other: &Self) -> Self
    where
        T: Clone + Default,
    {
        let mut v = Self::new(0, 0);
        v.inner.copy_array(other.inner.base());
        v
    }

    /// Copy-construct from a plain `CUtlVector` is not in C++ for the fixed
    /// class; this mirrors the same field-copy used by the copy ctor.
    pub fn from_vector(other: &CUtlVector<T>) -> Self
    where
        T: Clone + Default,
    {
        let mut v = Self::new(0, 0);
        v.inner.copy_array(other.base());
        v
    }
}

impl<T, const MAX_SIZE: usize> Clone for CCopyableUtlVectorFixed<T, MAX_SIZE>
where
    T: Clone + Default,
{
    fn clone(&self) -> Self {
        Self::from_copy(self)
    }
}

impl<T, const MAX_SIZE: usize> Default for CCopyableUtlVectorFixed<T, MAX_SIZE> {
    fn default() -> Self {
        Self::new(0, 0)
    }
}

impl<T, const MAX_SIZE: usize> Deref for CCopyableUtlVectorFixed<T, MAX_SIZE> {
    type Target = CUtlVectorFixed<T, MAX_SIZE>;
    fn deref(&self) -> &CUtlVectorFixed<T, MAX_SIZE> {
        &self.inner
    }
}

impl<T, const MAX_SIZE: usize> DerefMut for CCopyableUtlVectorFixed<T, MAX_SIZE> {
    fn deref_mut(&mut self) -> &mut CUtlVectorFixed<T, MAX_SIZE> {
        &mut self.inner
    }
}

//-----------------------------------------------------------------------------
// CCopyableUtlVector<T, A = CUtlMemory<T>>
//-----------------------------------------------------------------------------
/// `CCopyableUtlVector<T, A>`: copy-constructible `CUtlVector` (for nesting
/// a vector inside other containers). Rust has no allocator type parameter
/// in this port; the allocator is always the tracked `CUtlMemory` behaviour.
pub struct CCopyableUtlVector<T> {
    inner: CUtlVector<T>,
}

impl<T> CCopyableUtlVector<T> {
    pub fn new(grow_size: i32, init_size: i32) -> Self {
        Self {
            inner: CUtlVector::new(grow_size, init_size),
        }
    }

    /// `CCopyableUtlVector(T* pMemory, int numElements)`: external buffer,
    /// allocation = `numElements`, element count 0.
    pub fn from_external_memory(p_memory: &[T], num_elements: i32) -> Self
    where
        T: Clone,
    {
        Self {
            inner: CUtlVector::from_external_memory_sized(p_memory, num_elements),
        }
    }

    /// Copy constructor from another `CCopyableUtlVector`:
    /// `BaseClass(0,0)` + `CopyArray(vec.Base(), vec.Count())`.
    pub fn from_copy(other: &Self) -> Self
    where
        T: Clone + Default,
    {
        let mut v = Self::new(0, 0);
        v.inner.copy_array(other.inner.base());
        v
    }

    /// Copy constructor from a plain `CUtlVector` (C++ has this overload too).
    pub fn from_vector(other: &CUtlVector<T>) -> Self
    where
        T: Clone + Default,
    {
        let mut v = Self::new(0, 0);
        v.inner.copy_array(other.base());
        v
    }
}

impl<T> Clone for CCopyableUtlVector<T>
where
    T: Clone + Default,
{
    fn clone(&self) -> Self {
        Self::from_copy(self)
    }
}

impl<T> Default for CCopyableUtlVector<T> {
    fn default() -> Self {
        Self::new(0, 0)
    }
}

impl<T> Deref for CCopyableUtlVector<T> {
    type Target = CUtlVector<T>;
    fn deref(&self) -> &CUtlVector<T> {
        &self.inner
    }
}

impl<T> DerefMut for CCopyableUtlVector<T> {
    fn deref_mut(&mut self) -> &mut CUtlVector<T> {
        &mut self.inner
    }
}

impl<T> From<&CUtlVector<T>> for CCopyableUtlVector<T>
where
    T: Clone + Default,
{
    fn from(other: &CUtlVector<T>) -> Self {
        Self::from_vector(other)
    }
}

//-----------------------------------------------------------------------------
// CUtlVectorAutoPurge<T> / CUtlStringList
//-----------------------------------------------------------------------------
/// `CUtlVectorAutoPurge<T>`: a vector of owning pointers whose destructor
/// calls `PurgeAndDeleteElements()`. Rust form: elements are `Box<T>` and
/// dropping the wrapper drops every pointee (then the allocation).
pub struct CUtlVectorAutoPurge<T: ?Sized> {
    inner: CUtlVector<Box<T>>,
}

impl<T: ?Sized> CUtlVectorAutoPurge<T> {
    pub fn new(grow_size: i32, init_size: i32) -> Self {
        Self {
            inner: CUtlVector::new(grow_size, init_size),
        }
    }
}

impl<T: ?Sized> Default for CUtlVectorAutoPurge<T> {
    fn default() -> Self {
        Self::new(0, 0)
    }
}

impl<T: ?Sized> Drop for CUtlVectorAutoPurge<T> {
    fn drop(&mut self) {
        self.inner.purge_and_delete_elements();
    }
}

impl<T: ?Sized> Deref for CUtlVectorAutoPurge<T> {
    type Target = CUtlVector<Box<T>>;
    fn deref(&self) -> &CUtlVector<Box<T>> {
        &self.inner
    }
}

impl<T: ?Sized> DerefMut for CUtlVectorAutoPurge<T> {
    fn deref_mut(&mut self) -> &mut CUtlVector<Box<T>> {
        &mut self.inner
    }
}

/// `CUtlStringList`: dynamically allocated strings, freed in the destructor.
/// C++ stores `char*`; here `Box<str>` (the clone-and-own equivalent).
pub struct CUtlStringList {
    inner: CUtlVectorAutoPurge<str>,
}

impl CUtlStringList {
    pub fn new(grow_size: i32, init_size: i32) -> Self {
        Self {
            inner: CUtlVectorAutoPurge::new(grow_size, init_size),
        }
    }

    /// `CopyAndAddToTail(pString)`: clones the string to the tail.
    pub fn copy_and_add_to_tail(&mut self, p_string: &str) -> i32 {
        let owned: Box<str> = Box::from(p_string);
        self.inner.add_to_tail(owned)
    }

    /// `SortFunc(sz1, sz2)`: `strcmp(*sz1, *sz2)`.
    pub fn sort_func(a: &Box<str>, b: &Box<str>) -> i32 {
        c_strcmp(a, b)
    }

    /// Sort with `SortFunc` through `CUtlVector::Sort` (C `qsort` over
    /// `strcmp`); here `sort_unstable_by`.
    pub fn sort_strings(&mut self) {
        self.inner.sort(Self::sort_func);
    }
}

impl Default for CUtlStringList {
    fn default() -> Self {
        Self::new(0, 0)
    }
}

impl Deref for CUtlStringList {
    type Target = CUtlVectorAutoPurge<str>;
    fn deref(&self) -> &CUtlVectorAutoPurge<str> {
        &self.inner
    }
}

impl DerefMut for CUtlStringList {
    fn deref_mut(&mut self) -> &mut CUtlVectorAutoPurge<str> {
        &mut self.inner
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    fn less_i32(a: &i32, b: &i32) -> bool {
        a < b
    }

    #[derive(Clone)]
    struct Tracked {
        id: i32,
        log: Rc<RefCell<Vec<i32>>>,
    }

    impl Tracked {
        fn new(id: i32, log: &Rc<RefCell<Vec<i32>>>) -> Self {
            Self {
                id,
                log: log.clone(),
            }
        }
    }

    impl Default for Tracked {
        fn default() -> Self {
            Self {
                id: -1,
                log: Rc::new(RefCell::new(Vec::new())),
            }
        }
    }

    impl Drop for Tracked {
        fn drop(&mut self) {
            self.log.borrow_mut().push(self.id);
        }
    }

    fn vec123() -> CUtlVector<i32> {
        let mut v = CUtlVector::new(0, 0);
        v.add_to_tail(1);
        v.add_to_tail(2);
        v.add_to_tail(3);
        v
    }

    // ----- exact allocation arithmetic (utlmemory.cpp:182) -----

    #[test]
    fn calc_new_allocation_count_exact() {
        // grow_size == 0, alloc == 0: (31 + bytes) / bytes
        assert_eq!(utl_memory_calc_new_allocation_count(0, 0, 1, 4), 8);
        assert_eq!(utl_memory_calc_new_allocation_count(0, 0, 1, 1), 32);
        assert_eq!(utl_memory_calc_new_allocation_count(0, 0, 1, 8), 4);
        assert_eq!(utl_memory_calc_new_allocation_count(0, 0, 1, 16), 2);
        assert_eq!(utl_memory_calc_new_allocation_count(0, 0, 1, 2), 16);
        assert_eq!(utl_memory_calc_new_allocation_count(0, 0, 1, 3), 11);
        assert_eq!(utl_memory_calc_new_allocation_count(0, 0, 1, 24), 2);
        // doubling
        assert_eq!(utl_memory_calc_new_allocation_count(8, 0, 9, 4), 16);
        assert_eq!(utl_memory_calc_new_allocation_count(7, 0, 8, 4), 14);
        assert_eq!(utl_memory_calc_new_allocation_count(10, 0, 11, 4), 20);
        // bytes_item == 0 fallback: 256, then doubling
        assert_eq!(utl_memory_calc_new_allocation_count(0, 0, 5, 0), 256);
        assert_eq!(utl_memory_calc_new_allocation_count(256, 0, 300, 0), 512);
        // 256 MB cap per step: max_step = 256*1024*1024 / 1
        assert_eq!(
            utl_memory_calc_new_allocation_count(300_000_000, 0, 700_000_000, 1),
            836_870_912
        );
        // grow_size != 0: ((1 + ((new-1)/grow)) * grow), old alloc ignored
        assert_eq!(utl_memory_calc_new_allocation_count(0, 4, 1, 4), 4);
        assert_eq!(utl_memory_calc_new_allocation_count(4, 4, 5, 4), 8);
        assert_eq!(utl_memory_calc_new_allocation_count(999, 4, 9, 4), 12);
        assert_eq!(utl_memory_calc_new_allocation_count(0, 8, 17, 1), 24);
        assert_eq!(utl_memory_calc_new_allocation_count(0, 8, 16, 1), 16);
    }

    #[test]
    fn grow_sequence_i32() {
        let mut v = CUtlVector::<i32>::new(0, 0);
        assert_eq!(v.num_allocated(), 0);
        v.add_to_tail(0);
        assert_eq!(v.num_allocated(), 8); // (31+4)/4
        for i in 1..8 {
            v.add_to_tail(i);
        }
        assert_eq!(v.num_allocated(), 8);
        v.add_to_tail(8);
        assert_eq!(v.num_allocated(), 16);
        for i in 9..16 {
            v.add_to_tail(i);
        }
        assert_eq!(v.num_allocated(), 16);
        v.add_to_tail(16);
        assert_eq!(v.num_allocated(), 32);
        assert!(v.validate());
    }

    #[test]
    fn grow_sequence_u8_and_u64() {
        let mut v = CUtlVector::<u8>::new(0, 0);
        v.add_to_tail(0);
        assert_eq!(v.num_allocated(), 32); // (31+1)/1
        for _ in 1..32 {
            v.add_to_tail(0);
        }
        v.add_to_tail(0);
        assert_eq!(v.num_allocated(), 64);

        let mut w = CUtlVector::<u64>::new(0, 0);
        w.add_to_tail(0);
        assert_eq!(w.num_allocated(), 4); // (31+8)/8
        for _ in 1..4 {
            w.add_to_tail(0);
        }
        assert_eq!(w.num_allocated(), 4);
        w.add_to_tail(0);
        assert_eq!(w.num_allocated(), 8);
        for _ in 5..8 {
            w.add_to_tail(0);
        }
        w.add_to_tail(0);
        assert_eq!(w.num_allocated(), 16);
    }

    #[test]
    fn grow_sequence_fixed_grow_size() {
        let mut v = CUtlVector::<i32>::new(4, 0);
        v.add_to_tail(0);
        assert_eq!(v.num_allocated(), 4);
        for _ in 1..4 {
            v.add_to_tail(0);
        }
        v.add_to_tail(0);
        assert_eq!(v.num_allocated(), 8);
        for _ in 5..8 {
            v.add_to_tail(0);
        }
        v.add_to_tail(0);
        assert_eq!(v.num_allocated(), 12);
        for _ in 9..12 {
            v.add_to_tail(0);
        }
        v.add_to_tail(0);
        assert_eq!(v.num_allocated(), 16);
    }

    #[test]
    fn init_size_is_allocation_not_count() {
        let mut v = CUtlVector::<i32>::new(0, 16);
        assert_eq!(v.count(), 0);
        assert_eq!(v.num_allocated(), 16);
        for _ in 0..16 {
            v.add_to_tail(0);
        }
        assert_eq!(v.num_allocated(), 16);
        v.add_to_tail(0);
        assert_eq!(v.num_allocated(), 32);
    }

    #[test]
    fn num_allocated_on_mut_ref_grow_vector_path() {
        // W3-B221 regression (E0599, BATCH_TEST_REPORT2): `grow_vector`
        // calls `self.num_allocated()` on `&mut CUtlVector<T>`. C++:
        // `CUtlVector::NumAllocated()` -> `m_Memory.NumAllocated()` ->
        // `m_nAllocationCount` (utlmemory.cpp:158); fixed memory always SIZE.
        let mut v = CUtlVector::<i32>::new(0, 0);
        let mv: &mut CUtlVector<i32> = &mut v;
        assert_eq!(mv.num_allocated(), 0);
        mv.add_to_tail(1); // through grow_vector -> num_allocated
        assert_eq!(mv.num_allocated(), 8); // (31+4)/4, tracked count
        assert_eq!(mv.count(), 1);
        mv.purge();
        assert_eq!(mv.num_allocated(), 0);

        let mut fixed = CUtlVectorFixed::<i32, 4>::new(0, 0);
        let mf: &mut CUtlVectorFixed<i32, 4> = &mut fixed;
        assert_eq!(mf.num_allocated(), 4); // CUtlMemoryFixed::NumAllocated == SIZE
    }

    #[test]
    fn ensure_capacity_is_exact() {
        let mut v = CUtlVector::<i32>::new(0, 0);
        v.ensure_capacity(10);
        assert_eq!(v.num_allocated(), 10); // exact, not CalcNewAllocationCount
        assert_eq!(v.count(), 0);
        v.ensure_capacity(5);
        assert_eq!(v.num_allocated(), 10);
        for _ in 0..10 {
            v.add_to_tail(0);
        }
        assert_eq!(v.num_allocated(), 10);
        v.add_to_tail(0); // Grow(1): requested 11 -> doubling from 10
        assert_eq!(v.num_allocated(), 20);
    }

    #[test]
    fn ensure_capacity_with_grow_size() {
        let mut v = CUtlVector::<i32>::new(4, 0);
        v.ensure_capacity(10);
        assert_eq!(v.num_allocated(), 10);
        for _ in 0..10 {
            v.add_to_tail(0);
        }
        v.add_to_tail(0); // Grow(1): requested 11, grow 4 -> 12
        assert_eq!(v.num_allocated(), 12);
    }

    #[test]
    fn zst_growth_fallback_256() {
        let mut v = CUtlVector::<()>::new(0, 0);
        v.add_to_tail_default();
        assert_eq!(v.num_allocated(), 256);
        assert_eq!(v.count(), 1);
    }

    #[test]
    fn set_count_allocation_and_defaults() {
        let mut v = CUtlVector::<i32>::new(0, 0);
        v.set_count(9); // Grow(9): 0 -> 8 -> 16
        assert_eq!(v.count(), 9);
        assert_eq!(v.num_allocated(), 16);
        assert_eq!(v.base(), [0; 9]);
        v.set_count(3);
        assert_eq!(v.count(), 3);
        assert_eq!(v.num_allocated(), 16); // shrink does not free
        v.set_count(0);
        assert_eq!(v.num_allocated(), 16);
    }

    #[test]
    fn set_count_shrink_destructs_reverse() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let mut v = CUtlVector::<Tracked>::new(0, 0);
        for i in 0..4 {
            v.add_to_tail(Tracked::new(i, &log));
        }
        v.set_count(1);
        assert_eq!(*log.borrow(), vec![3, 2, 1]);
        assert_eq!(v.count(), 1);
    }

    #[test]
    fn add_multiple_allocations() {
        let mut v = CUtlVector::<i32>::new(0, 0);
        v.add_multiple_to_tail_default(10); // Grow(10): 0 -> 8 -> 16
        assert_eq!(v.count(), 10);
        assert_eq!(v.num_allocated(), 16);

        let mut w = CUtlVector::<i32>::new(0, 0);
        assert_eq!(w.add_multiple_to_head(3), 0);
        assert_eq!(w.base(), [0, 0, 0]);
        assert_eq!(w.num_allocated(), 8);
    }

    #[test]
    fn copy_array_allocation_and_assign_keeps_grow() {
        let mut v = CUtlVector::<i32>::new(4, 0);
        v.copy_array(&[7, 8, 9]); // SetCount(3) with grow 4 -> alloc 4
        assert_eq!(v.base(), [7, 8, 9]);
        assert_eq!(v.num_allocated(), 4);
        assert_eq!(v.grow_size(), 4);

        let src = vec123();
        let mut d = CUtlVector::<i32>::new(4, 0);
        d.assign(&src);
        assert_eq!(d.count(), 3);
        assert_eq!(d.num_allocated(), 4);
        assert_eq!(d.grow_size(), 4);
    }

    // ----- element access / insertion semantics -----

    #[test]
    fn element_access() {
        let mut v = vec123();
        assert_eq!(v.count(), 3);
        assert_eq!(v.len(), 3);
        assert!(!v.is_empty());
        assert_eq!(CUtlVector::<i32>::invalid_index(), -1);
        assert_eq!(CUtlVector::<i32>::INVALID_INDEX, -1);
        assert!(v.is_valid_index(0) && v.is_valid_index(2));
        assert!(!v.is_valid_index(3) && !v.is_valid_index(-1));
        assert_eq!(v.element(1), &2);
        assert_eq!(v[1], 2);
        assert_eq!(v.head(), &1);
        assert_eq!(v.tail(), &3);
        v[1] = 20;
        *v.head_mut() = 10;
        *v.tail_mut() = 30;
        assert_eq!(v.base(), [10, 20, 30]);
        assert_eq!(v.base(), v.iter().copied().collect::<Vec<_>>().as_slice());
    }

    #[test]
    fn head_tail_work_on_single() {
        let mut v = CUtlVector::<i32>::new(0, 0);
        assert!(v.is_empty());
        v.add_to_tail(42);
        assert_eq!(*v.head(), 42);
        assert_eq!(*v.tail(), 42);
    }

    #[test]
    #[should_panic]
    fn head_on_empty_panics() {
        let v = CUtlVector::<i32>::new(0, 0);
        let _ = v.head();
    }

    #[test]
    #[should_panic]
    fn invalid_element_index_panics() {
        let v = vec123();
        let _ = v.element(3);
    }

    #[test]
    fn insertions_return_index() {
        let mut v = CUtlVector::<i32>::new(0, 0);
        assert_eq!(v.add_to_tail(2), 0);
        assert_eq!(v.add_to_head(1), 0);
        assert_eq!(v.add_to_tail(4), 2);
        assert_eq!(v.insert_after(2, 5), 3);
        assert_eq!(v.insert_before(2, 3), 2);
        assert_eq!(v.base(), [1, 2, 3, 4, 5]);
        // default-constructed forms
        let mut w = CUtlVector::<i32>::new(0, 0);
        assert_eq!(w.add_to_tail_default(), 0);
        assert_eq!(w.add_to_head_default(), 0);
        assert_eq!(w.insert_before_default(2), 2); // append at Count()
        assert_eq!(w.insert_after_default(0), 1);
        assert_eq!(w.base(), [0, 0, 0, 0]);
        // ref/copy forms
        let mut u = CUtlVector::<i32>::new(0, 0);
        let x = 7;
        assert_eq!(u.add_to_tail_copy(&x), 0);
        assert_eq!(u.add_to_head_copy(&x), 0);
        assert_eq!(u.insert_after_copy(0, &x), 1);
        assert_eq!(u.base(), [7, 7, 7]);
        // AddToTailGetPtr
        let mut g = CUtlVector::<i32>::new(0, 0);
        *g.add_to_tail_get_ptr() = 42;
        assert_eq!(g.base(), [42]);
    }

    #[test]
    #[should_panic]
    fn insert_before_past_end_panics() {
        let mut v = vec123();
        v.insert_before(4, 0);
    }

    #[test]
    fn insert_multiple_forms() {
        let mut v = vec123();
        assert_eq!(v.insert_multiple_before(1, 2, Some(&[8, 9][..])), 1);
        assert_eq!(v.base(), [1, 8, 9, 2, 3]);
        assert_eq!(v.insert_multiple_after(4, 1, Some(&[10][..])), 5);
        assert_eq!(v.base(), [1, 8, 9, 2, 3, 10]);
        assert_eq!(v.add_multiple_to_tail(2, None), 6);
        assert_eq!(v.tail(), &0);
        assert_eq!(v.add_multiple_to_tail_copy(1, &[11]), 8);
        assert_eq!(v.tail(), &11);
        // num == 0: C++ returns elem without validating it
        assert_eq!(v.insert_multiple_before(999, 0, None), 999);
        assert_eq!(v.count(), 9);
    }

    #[test]
    fn add_vector_to_tail_and_swap() {
        let mut a = CUtlVector::<i32>::new(4, 0);
        a.add_to_tail(10);
        let mut b = CUtlVector::<i32>::new(0, 0);
        b.add_to_tail(20);
        b.add_to_tail(21);
        assert_eq!(a.add_vector_to_tail(&b), 1);
        assert_eq!(a.base(), [10, 20, 21]);

        let mut x = CUtlVector::<i32>::new(4, 0);
        x.add_to_tail(10); // alloc 4, grow 4
        let mut y = CUtlVector::<i32>::new(0, 0);
        y.add_to_tail(20); // alloc 8, grow 0
        x.swap(&mut y);
        assert_eq!(x.base(), [20]);
        assert_eq!(x.num_allocated(), 8);
        assert_eq!(x.grow_size(), 0);
        assert_eq!(y.base(), [10]);
        assert_eq!(y.num_allocated(), 4);
        assert_eq!(y.grow_size(), 4);
    }

    #[test]
    fn ensure_count_and_set_grow_size() {
        let mut v = CUtlVector::<i32>::new(0, 0);
        v.ensure_count(5);
        assert_eq!(v.count(), 5);
        assert_eq!(v.num_allocated(), 8);
        v.ensure_count(3);
        assert_eq!(v.count(), 5);
        v.set_grow_size(4);
        assert_eq!(v.grow_size(), 4);
        assert_eq!(v.num_allocated(), 8);
    }

    // ----- find / remove -----

    #[test]
    fn find_and_has_element() {
        let v = vec123();
        assert_eq!(v.find(&2), 1);
        assert_eq!(v.find(&99), -1);
        assert!(v.has_element(&3));
        assert!(!v.has_element(&99));
        let empty = CUtlVector::<i32>::new(0, 0);
        assert_eq!(empty.find(&1), -1);
    }

    #[test]
    fn removals() {
        let mut v = CUtlVector::<i32>::new(0, 0);
        for i in [1, 2, 3, 4] {
            v.add_to_tail(i);
        }
        v.fast_remove(1); // last element moves into slot 1
        assert_eq!(v.base(), [1, 4, 3]);
        v.remove(0);
        assert_eq!(v.base(), [4, 3]);
        assert!(v.find_and_remove(&3));
        assert_eq!(v.base(), [4]);
        assert!(!v.find_and_remove(&3));

        let mut w = CUtlVector::<i32>::new(0, 0);
        for i in [1, 2, 3, 4] {
            w.add_to_tail(i);
        }
        assert!(w.find_and_fast_remove(&2));
        assert_eq!(w.base(), [1, 4, 3]);
        assert!(!w.find_and_fast_remove(&2));
    }

    #[test]
    fn remove_multiple_and_from_tail() {
        let mut v = CUtlVector::<i32>::new(0, 0);
        for i in 0..5 {
            v.add_to_tail(i);
        }
        v.remove_multiple(1, 2);
        assert_eq!(v.base(), [0, 3, 4]);
        v.remove_multiple(3, 0); // elem == Count() with num 0 is fine
        assert_eq!(v.count(), 3);
        v.remove_multiple_from_tail(99); // clamped
        assert_eq!(v.count(), 0);
        assert_eq!(v.num_allocated(), 8); // allocation kept
    }

    #[test]
    #[should_panic]
    fn remove_multiple_from_tail_negative_panics() {
        let mut v = vec123();
        v.remove_multiple_from_tail(-1);
    }

    #[test]
    #[should_panic]
    fn remove_multiple_overflow_panics() {
        let mut v = vec123();
        v.remove_multiple(2, 5);
    }

    #[test]
    fn remove_all_reverse_order_and_keeps_allocation() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let mut v = CUtlVector::<Tracked>::new(0, 0);
        for i in 0..3 {
            v.add_to_tail(Tracked::new(i, &log));
        }
        let alloc = v.num_allocated();
        v.remove_all();
        assert_eq!(*log.borrow(), vec![2, 1, 0]);
        assert_eq!(v.count(), 0);
        assert_eq!(v.num_allocated(), alloc);
    }

    #[test]
    fn purge_and_compact() {
        let mut v = vec123();
        assert_eq!(v.num_allocated(), 8);
        v.compact();
        assert_eq!(v.num_allocated(), 3); // exactly Count()
        assert_eq!(v.base(), [1, 2, 3]);
        v.add_to_tail(4); // Grow(1) from alloc 3 -> 6
        assert_eq!(v.num_allocated(), 6);

        v.purge();
        assert_eq!(v.count(), 0);
        assert_eq!(v.num_allocated(), 0);
        v.add_to_tail(7); // fresh allocation again: 8 for i32
        assert_eq!(v.num_allocated(), 8);

        let mut e = CUtlVector::<i32>::new(0, 0);
        e.add_to_tail_default();
        e.compact();
        assert_eq!(e.num_allocated(), 1);
        e.purge();
        assert_eq!(e.num_allocated(), 0);
    }

    #[test]
    fn purge_and_delete_elements_forward_order() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let mut v = CUtlVector::<Box<Tracked>>::new(0, 0);
        for i in 0..3 {
            v.add_to_tail(Box::new(Tracked::new(i, &log)));
        }
        v.purge_and_delete_elements();
        assert_eq!(*log.borrow(), vec![0, 1, 2]); // C++ delete loop is forward
        assert_eq!(v.count(), 0);
        assert_eq!(v.num_allocated(), 0);
    }

    #[test]
    fn reverse_and_reverse_empty() {
        let mut v = vec123();
        v.add_to_tail(4);
        v.reverse();
        assert_eq!(v.base(), [4, 3, 2, 1]);
        let mut e = CUtlVector::<i32>::new(0, 0);
        e.reverse();
        assert_eq!(e.count(), 0);
    }

    #[test]
    fn macros_for_each() {
        let v = vec123();
        let mut sum = 0;
        crate::for_each_vec!(v, i, {
            sum += v.element(i);
        });
        assert_eq!(sum, 6);
        let mut sum_back = 0;
        let mut order = Vec::new();
        crate::for_each_vec_back!(v, i, {
            sum_back += v.element(i);
            order.push(i);
        });
        assert_eq!(sum_back, 6);
        assert_eq!(order, vec![2, 1, 0]);
    }

    // ----- sorted operations -----

    #[test]
    fn sorted_find_family() {
        let mut v = CUtlVector::<i32>::new(0, 0);
        for i in [1, 2, 2, 2, 3] {
            v.add_to_tail(i);
        }
        assert_eq!(v.sorted_find(&2, less_i32), 2); // some match
        assert_eq!(v.sorted_find(&99, less_i32), -1);
        assert_eq!(v.sorted_find_first(&2, less_i32), 1);
        assert_eq!(v.sorted_find_first(&1, less_i32), 0);
        assert_eq!(v.sorted_find_first(&3, less_i32), 4);
        assert_eq!(v.sorted_find_first(&0, less_i32), -1);
        assert_eq!(v.sorted_find_less_or_equal(&2, less_i32), 3); // last <= 2
        assert_eq!(v.sorted_find_less_or_equal(&1, less_i32), 0);
        assert_eq!(v.sorted_find_less_or_equal(&3, less_i32), 4);
        assert_eq!(v.sorted_find_less_or_equal(&0, less_i32), -1);
        assert_eq!(v.sorted_find_less_or_equal(&99, less_i32), 4);
        // range form, stop inclusive
        assert_eq!(v.sorted_find_less_or_equal_range(&2, less_i32, 0, 2), 2);
        // ctx forms
        let lt_ctx = |a: &i32, b: &i32, _ctx: &i32| a < b;
        assert_eq!(v.sorted_find_ctx(&2, &lt_ctx, &0), 2);
        assert_eq!(v.sorted_find_first_ctx(&2, &lt_ctx, &0), 1);
        assert_eq!(v.sorted_find_less_or_equal_ctx(&2, &lt_ctx, &0), 3);
        assert_eq!(v.sorted_find_less_or_equal_ctx_range(&2, &lt_ctx, &0, 0, 4), 3);

        let empty = CUtlVector::<i32>::new(0, 0);
        assert_eq!(empty.sorted_find(&1, less_i32), -1);
        assert_eq!(empty.sorted_find_less_or_equal(&1, less_i32), -1);
        assert_eq!(empty.sorted_find_first(&1, less_i32), -1);
    }

    #[test]
    fn sorted_insert_positions() {
        let mut v = CUtlVector::<i32>::new(0, 0);
        for i in [1, 3, 5] {
            v.add_to_tail(i);
        }
        assert_eq!(v.sorted_insert_copy(&4, less_i32), 2);
        assert_eq!(v.base(), [1, 3, 4, 5]);
        assert_eq!(v.sorted_insert_copy(&0, less_i32), 0);
        // vector is now [0,1,3,4,5], inserting 9 goes after the last element
        assert_eq!(v.sorted_insert(9, less_i32), 5);
        assert_eq!(v.sorted_insert_copy(&3, less_i32), 3); // after existing 3
        assert_eq!(v.base(), [0, 1, 3, 3, 4, 5, 9]);

        let lt_ctx = |a: &i32, b: &i32, _c: &i32| a < b;
        assert_eq!(v.sorted_insert_copy_ctx(&6, &lt_ctx, &0), 6);
        assert_eq!(v.base(), [0, 1, 3, 3, 4, 5, 6, 9]);

        let mut e = CUtlVector::<i32>::new(0, 0);
        assert_eq!(e.sorted_insert(5, less_i32), 0);
        assert_eq!(e.base(), [5]);
    }

    #[test]
    fn sort_with_compare() {
        let mut v = CUtlVector::<i32>::new(0, 0);
        for i in [5, 1, 4, 2, 3] {
            v.add_to_tail(i);
        }
        v.sort(|a, b| a.cmp(b) as i32);
        assert_eq!(v.base(), [1, 2, 3, 4, 5]);
        v.sort(|a, b| b.cmp(a) as i32);
        assert_eq!(v.base(), [5, 4, 3, 2, 1]);
        let mut e = CUtlVector::<i32>::new(0, 0);
        e.sort(|a, b| a.cmp(b) as i32); // no-op on empty
        assert_eq!(e.count(), 0);
    }

    // ----- clone / copyable -----

    #[test]
    fn clone_mirrors_copy_ctor_grow_zero() {
        let mut v = CUtlVector::<i32>::new(99, 0);
        for i in 1..=3 {
            v.add_to_tail(i);
        }
        assert_eq!(v.num_allocated(), 99);
        let c = v.clone();
        assert_eq!(c.base(), [1, 2, 3]);
        assert_eq!(c.grow_size(), 0);
        assert_eq!(c.num_allocated(), 8); // Calc(0,0,3,4)
        assert_eq!(c, v); // element-wise equality
    }

    #[test]
    fn copyable_vector_copy_ctor() {
        let mut v = CCopyableUtlVector::<i32>::new(99, 0);
        for i in 1..=3 {
            v.add_to_tail(i);
        }
        let c = v.clone();
        assert_eq!(c.base(), [1, 2, 3]);
        assert_eq!(c.grow_size(), 0);
        assert_eq!(c.num_allocated(), 8);

        let plain = vec123();
        let f = CCopyableUtlVector::<i32>::from_vector(&plain);
        assert_eq!(f.base(), [1, 2, 3]);
        let f2 = CCopyableUtlVector::<i32>::from_copy(&f);
        assert_eq!(f2.base(), [1, 2, 3]);
    }

    #[test]
    fn from_iterator() {
        let v: CUtlVector<i32> = [1, 2, 3].into_iter().collect();
        assert_eq!(v.base(), [1, 2, 3]);
        assert_eq!(v.num_allocated(), 8);
        assert!(v.validate());
    }

    // ----- external buffer -----

    #[test]
    fn external_buffer_basics_and_purge() {
        let data = [1, 2, 3];
        let mut v = CUtlVector::<i32>::from_external_memory(&data, 10, 3);
        assert_eq!(v.count(), 3);
        assert_eq!(v.num_allocated(), 10);
        assert!(v.is_externally_allocated());
        assert_eq!(v.grow_size(), EXTERNAL_BUFFER_MARKER);
        assert_eq!(v.base(), [1, 2, 3]);
        v.add_to_tail(4); // within external allocation: fine
        assert_eq!(v.base(), [1, 2, 3, 4]);
        v.compact(); // external Purge(n): silent no-op
        assert_eq!(v.num_allocated(), 10);
        v.purge(); // elements removed, external allocation kept
        assert_eq!(v.count(), 0);
        assert_eq!(v.num_allocated(), 10);
        assert!(v.validate());
    }

    #[test]
    #[should_panic]
    fn external_grow_panics() {
        let data = [1, 2, 3];
        let mut v = CUtlVector::<i32>::from_external_memory(&data, 3, 3);
        v.add_to_tail(4); // CUtlMemory::Grow on external: Assert(0)
    }

    #[test]
    #[should_panic]
    fn external_set_grow_size_panics() {
        let data = [1];
        let mut v = CUtlVector::<i32>::from_external_memory(&data, 1, 1);
        v.set_grow_size(4);
    }

    #[test]
    fn external_two_arg_form_count_zero() {
        let data = [5, 6, 7];
        let v = CUtlVector::<i32>::from_external_memory_sized(&data, 3);
        assert_eq!(v.count(), 0);
        assert_eq!(v.num_allocated(), 3);
    }

    // ----- fixed -----

    #[test]
    fn fixed_capacity_always_max() {
        let mut v = CUtlVectorFixed::<i32, 4>::new(0, 0);
        assert_eq!(v.num_allocated(), 4);
        assert_eq!(CUtlVectorFixed::<i32, 4>::max_size(), 4);
        for i in 0..4 {
            v.add_to_tail(i);
        }
        assert_eq!(v.count(), 4);
        assert_eq!(v.num_allocated(), 4);
        v.remove(0);
        assert_eq!(v.count(), 3);
        v.ensure_capacity(4);
        assert_eq!(v.num_allocated(), 4);
        v.purge(); // fixed Purge(): allocation unchanged
        assert_eq!(v.count(), 0);
        assert_eq!(v.num_allocated(), 4);
        v.add_to_tail(9);
        assert_eq!(v.base(), [9]);
        assert!(v.validate());
    }

    #[test]
    fn fixed_set_grow_size_is_noop() {
        let mut v = CUtlVectorFixed::<i32, 4>::new(7, 0);
        v.set_grow_size(99); // CUtlMemoryFixed::SetGrowSize {}
        assert_eq!(v.grow_size(), 7);
    }

    #[test]
    #[should_panic]
    fn fixed_overflow_panics() {
        let mut v = CUtlVectorFixed::<i32, 2>::new(0, 0);
        v.add_to_tail(1);
        v.add_to_tail(2);
        v.add_to_tail(3); // Grow on fixed memory: Assert(0)
    }

    #[test]
    #[should_panic]
    fn fixed_bad_init_size_panics() {
        let _v = CUtlVectorFixed::<i32, 4>::new(0, 3);
    }

    #[test]
    #[should_panic]
    fn fixed_compact_panics() {
        let mut v = CUtlVectorFixed::<i32, 4>::new(0, 0);
        v.add_to_tail(1);
        v.compact(); // CUtlMemoryFixed::Purge(n) is Assert(0)
    }

    #[test]
    fn copyable_fixed_clone() {
        let mut v = CCopyableUtlVectorFixed::<i32, 4>::new(0, 0);
        v.add_to_tail(1);
        v.add_to_tail(2);
        let c = v.clone();
        assert_eq!(c.base(), [1, 2]);
        assert_eq!(c.num_allocated(), 4);
    }

    // ----- auto purge / string list -----

    #[test]
    fn auto_purge_drops_pointees() {
        let log = Rc::new(RefCell::new(Vec::new()));
        {
            let mut ap = CUtlVectorAutoPurge::<Tracked>::new(0, 0);
            ap.add_to_tail(Box::new(Tracked::new(0, &log)));
            ap.add_to_tail(Box::new(Tracked::new(1, &log)));
            assert!(log.borrow().is_empty());
        }
        assert_eq!(*log.borrow(), vec![0, 1]);
    }

    #[test]
    fn c_strcmp_exact() {
        assert_eq!(c_strcmp("apple", "banana"), b'a' as i32 - b'b' as i32);
        assert_eq!(c_strcmp("banana", "apple"), b'b' as i32 - b'a' as i32);
        assert_eq!(c_strcmp("same", "same"), 0);
        assert_eq!(c_strcmp("a", "aa"), 0 - b'a' as i32);
        assert_eq!(c_strcmp("aa", "a"), b'a' as i32);
        assert_eq!(c_strcmp("", ""), 0);
        assert_eq!(c_strcmp("a\0x", "a\0y"), 0); // stops at NUL, like C
    }

    #[test]
    fn string_list_copy_add_and_sort() {
        let mut list = CUtlStringList::new(0, 0);
        list.copy_and_add_to_tail("banana");
        list.copy_and_add_to_tail("apple");
        list.copy_and_add_to_tail("cherry");
        assert_eq!(list.count(), 3);
        let mut probe = CUtlVector::<Box<str>>::new(0, 0);
        probe.add_multiple_to_tail_default(3);
        assert_eq!(list.num_allocated(), probe.num_allocated());
        assert_eq!(CUtlStringList::sort_func(&list[0], &list[0]), 0);
        assert_eq!(CUtlStringList::sort_func(&list[0], &list[1]), b'b' as i32 - b'a' as i32);
        list.sort_strings();
        let got: Vec<String> = list.base().iter().map(|s| s.to_string()).collect();
        assert_eq!(got, vec!["apple", "banana", "cherry"]);
    }
}



