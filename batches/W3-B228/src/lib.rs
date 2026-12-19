//! PASS 1 port of `xash3d/vgui_support/utlmemory.h` (368 lines):
//! the **vgui_support variant** of `CUtlMemory<T>` — a growable array on a
//! single raw `malloc`/`realloc`/`free` buffer, *without* a separate
//! element count. This file's semantics, in particular:
//!
//! * `Count()` and `NumAllocated()` both return `m_nAllocationCount`
//!   (there is no `m_nSize` in this variant — allocation == capacity).
//! * `Purge()` on an externally allocated buffer is a **complete no-op**
//!   (pointer *and* count are kept), so `~CUtlMemory()` never frees it.
//! * `Grow()` growth: first allocation from empty is one cache line,
//!   `(31 + sizeof(T)) / sizeof(T)` elements; afterwards the count either
//!   doubles (`m_nGrowSize == 0`) or advances by `m_nGrowSize`.
//! * `EnsureCapacity(num)` allocates *exactly* `num`, no rounding.
//! * The buffer holds **uninitialised** elements: `malloc`/`realloc` do
//!   not construct `T`s. Construction is the caller's job via the free
//!   [`construct`] / [`copy_construct`] / [`destruct`] helpers (placement
//!   new / copy ctor / dtor in C++), exactly as in the header. Hence this
//!   port deliberately does **not** use `Vec<T>`.
//!
//! C++ `Assert(...)` checks become `debug_assert!` (see [`Assert!`]):
//! in release builds they are no-ops, matching the vgui_support build
//! where `vgui_main.h` defines `#define Assert(x)` (empty) — except that
//! the *early returns* guarded by `Assert(0)` in `Grow`/`EnsureCapacity`
//! for external buffers happen unconditionally, as in C++.
//! The one place Rust is stricter than the C++ no-op `Assert` is index
//! access (`operator[]`/`Element`): an invalid index panics instead of
//! invoking undefined behaviour (valid programs cannot observe this).
//!
//! Allocation goes through real extern `malloc`/`realloc`/`free`
//! (like the W3-B211 port): C `realloc` needs no old-size argument,
//! which `std::alloc::realloc` would require, and its failure semantics
//! (old block kept, `NULL` returned) are preserved bit-for-bit,
//! including the quirk that on `realloc` failure the new
//! `m_nAllocationCount` has *already* been stored.
//!
//! # DEDUP (local, integrator: merge with the central type on integration)
//! - [`Assert!`] — from `vgui_support/vgui_main.h` (`#define Assert(x)`
//!   empty) / tier0 `dbg.h` in other builds; mapped to `debug_assert!`.
//! No other dependency types: the header needs only `port.h` for `Assert`
//! and the C stdlib (`malloc`/`realloc`/`free`/`memset`).

#![allow(dead_code, non_snake_case)]

use core::ffi::c_void;
use core::fmt;
use core::mem::{size_of, MaybeUninit};
use core::ops::{Index, IndexMut};

/// C++ private-enum value `EXTERNAL_BUFFER_MARKER` (`m_nGrowSize` marker
/// for externally supplied memory), also exposed at crate level.
pub const EXTERNAL_BUFFER_MARKER: i32 = -1;

// ============================== DEDUP: Assert ==============================

/// DEDUP: C++ `Assert(cond)` (`vgui_main.h`: no-op; tier0 builds:
/// debug-only). Ported as `debug_assert!` — checked in debug builds,
/// compiled out in release, like the original.
#[macro_export]
macro_rules! Assert {
    ($cond:expr) => {
        debug_assert!($cond)
    };
}

// ============================== C allocation ==============================

extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn realloc(ptr: *mut c_void, size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
}

/// `count` elements of `T` in bytes, computed as the C code does:
/// `m_nAllocationCount * sizeof(T)` with unsigned wrap-around.
fn byte_size<T>(count: i32) -> usize {
    (count as usize).wrapping_mul(size_of::<T>())
}

// ==================== placement helpers (file lines 39-59) ====================

/// C++ `Construct<T>(pMemory)`: `new(pMemory) T` — default-construct
/// (value-initialise) a `T` in caller-provided storage.
///
/// # Safety
/// `p_memory` must point to writable, correctly aligned storage for one
/// `T` that does not currently hold a live `T` (or the old value must be
/// considered leaked, exactly as with placement new in C++).
pub unsafe fn construct<T: Default>(p_memory: *mut T) {
    unsafe { core::ptr::write(p_memory, T::default()) }
}

/// Convenience not in the C++ header: `new(pMemory) T(value)` via `write`.
/// Provided for `T`s without `Default`.
///
/// # Safety
/// Same contract as [`construct`].
pub unsafe fn construct_with<T>(p_memory: *mut T, value: T) {
    unsafe { core::ptr::write(p_memory, value) }
}

/// C++ `CopyConstruct<T>(pMemory, src)`: `new(pMemory) T(src)`.
/// Rust `Clone` stands in for the C++ copy constructor.
///
/// # Safety
/// Same contract as [`construct`]; `src` must be a valid `T`.
pub unsafe fn copy_construct<T: Clone>(p_memory: *mut T, src: &T) {
    unsafe { core::ptr::write(p_memory, src.clone()) }
}

/// C++ `Destruct<T>(pMemory)`: `pMemory->~T()`, plus — under `_DEBUG` —
/// `memset(pMemory, 0xDD, sizeof(T))`. The poison fill is kept under
/// Rust's `debug_assertions`, the direct analogue of `_DEBUG`.
///
/// # Safety
/// `p_memory` must point to a live, constructed `T`.
pub unsafe fn destruct<T>(p_memory: *mut T) {
    unsafe {
        core::ptr::drop_in_place(p_memory);
        #[cfg(debug_assertions)]
        core::ptr::write_bytes(p_memory as *mut u8, 0xDD, size_of::<T>());
    }
}

/// C++-name alias of [`construct`].
#[allow(non_snake_case)]
pub unsafe fn Construct<T: Default>(p_memory: *mut T) {
    unsafe { construct(p_memory) }
}

/// C++-name alias of [`copy_construct`].
#[allow(non_snake_case)]
pub unsafe fn CopyConstruct<T: Clone>(p_memory: *mut T, src: &T) {
    unsafe { copy_construct(p_memory, src) }
}

/// C++-name alias of [`destruct`].
#[allow(non_snake_case)]
pub unsafe fn Destruct<T>(p_memory: *mut T) {
    unsafe { destruct(p_memory) }
}

/// Safe `MaybeUninit` variant of [`construct`]: default-constructs `T`
/// in the slot and returns the live reference (downstream `CUtlVector`
/// style usage without raw pointers).
pub fn construct_uninit<T: Default>(slot: &mut MaybeUninit<T>) -> &mut T {
    slot.write(T::default())
}

/// Safe `MaybeUninit` variant of [`copy_construct`].
pub fn copy_construct_uninit<'a, T: Clone>(
    slot: &'a mut MaybeUninit<T>,
    src: &T,
) -> &'a mut T {
    slot.write(src.clone())
}

/// Safe `MaybeUninit` variant of [`destruct`]: drops the live `T` in the
/// slot (leaving it uninitialised again), with the same `0xDD` debug
/// poison fill as [`destruct`].
pub fn destruct_uninit<T>(slot: &mut MaybeUninit<T>) {
    // SAFETY: caller contract as for `destruct` — slot holds a live T.
    let value = unsafe { slot.assume_init_read() };
    drop(value);
    #[cfg(debug_assertions)]
    unsafe {
        core::ptr::write_bytes(slot.as_mut_ptr() as *mut u8, 0xDD, size_of::<T>());
    }
}

// ============================== CUtlMemory ==============================

/// C++ `template<class T> class CUtlMemory` (vgui_support variant).
///
/// Owns a raw `malloc`'d buffer of `m_nAllocationCount` (uninitialised)
/// `T`s, unless it was attached to external memory
/// (`EXTERNAL_BUFFER_MARKER == -1` in `m_nGrowSize`), in which case it
/// owns nothing and `purge`/drop leave the buffer untouched. The base
/// pointer can change on every [`grow`](Self::grow) /
/// [`ensure_capacity`](Self::ensure_capacity) — do not hold references
/// or pointers across those calls (the C++ header warns the same).
pub struct CUtlMemory<T> {
    m_pMemory: *mut T,
    m_nAllocationCount: i32,
    m_nGrowSize: i32,
}

impl<T> CUtlMemory<T> {
    /// C++ private `enum { EXTERNAL_BUFFER_MARKER = -1 }`: value of
    /// `m_nGrowSize` marking externally supplied memory.
    const EXTERNAL_BUFFER_MARKER: i32 = -1;

    /// C++ default constructor `CUtlMemory(0, 0)`: no allocation,
    /// doubling growth.
    pub fn new() -> Self {
        Self::new_with_sizes(0, 0)
    }

    /// C++ `CUtlMemory(int nGrowSize = 0, int nInitAllocationCount = 0)`:
    /// stores both sizes and, if `n_init_allocation_count != 0`,
    /// `malloc`s that many (uninitialised) elements. On allocation
    /// failure the pointer stays null and the count is kept, as in C++.
    pub fn new_with_sizes(n_grow_size: i32, n_init_allocation_count: i32) -> Self {
        crate::Assert!((n_grow_size >= 0) && (n_grow_size != Self::EXTERNAL_BUFFER_MARKER));
        let mut mem = CUtlMemory {
            m_pMemory: core::ptr::null_mut(),
            m_nAllocationCount: n_init_allocation_count,
            m_nGrowSize: n_grow_size,
        };
        if mem.m_nAllocationCount != 0 {
            mem.m_pMemory = unsafe { malloc(byte_size::<T>(mem.m_nAllocationCount)) as *mut T };
        }
        mem
    }

    /// C++ `CUtlMemory(T* pMemory, int numElements)`: attaches to
    /// external memory; `m_nGrowSize` becomes `EXTERNAL_BUFFER_MARKER`.
    ///
    /// # Safety
    /// The caller keeps ownership of `p_memory` (this object will never
    /// free or grow it) and must keep it valid, correctly aligned and
    /// large enough for `num_elements` `T`s while attached.
    pub unsafe fn from_external_buffer(p_memory: *mut T, num_elements: i32) -> Self {
        CUtlMemory {
            m_pMemory: p_memory,
            m_nAllocationCount: num_elements,
            m_nGrowSize: Self::EXTERNAL_BUFFER_MARKER,
        }
    }

    /// Alias of [`from_external_buffer`](Self::from_external_buffer).
    ///
    /// # Safety
    /// Same contract as `from_external_buffer`.
    pub unsafe fn new_external_buffer(p_memory: *mut T, num_elements: i32) -> Self {
        unsafe { Self::from_external_buffer(p_memory, num_elements) }
    }

    /// Alias of [`from_external_buffer`](Self::from_external_buffer)
    /// (name matching the miniutl-variant port, W3-B217).
    ///
    /// # Safety
    /// Same contract as `from_external_buffer`.
    pub unsafe fn new_external(p_memory: *mut T, num_elements: i32) -> Self {
        unsafe { Self::from_external_buffer(p_memory, num_elements) }
    }

    /// `SetExternalBuffer(pMemory, numElements)`: `Purge()`s any owned
    /// buffer, then attaches to external memory (`m_nGrowSize` becomes
    /// the external marker). A previously attached external buffer is
    /// simply forgotten, never freed. See
    /// [`from_external_buffer`](Self::from_external_buffer) for the
    /// caller's obligations.
    ///
    /// # Safety
    /// Same contract as [`from_external_buffer`](Self::from_external_buffer):
    /// `p_memory` must stay valid, aligned and large enough for
    /// `num_elements` `T`s while attached.
    pub unsafe fn set_external_buffer(&mut self, p_memory: *mut T, num_elements: i32) {
        self.purge();
        self.m_pMemory = p_memory;
        self.m_nAllocationCount = num_elements;
        self.m_nGrowSize = Self::EXTERNAL_BUFFER_MARKER;
    }

    /// C++-name alias of [`set_external_buffer`](Self::set_external_buffer).
    ///
    /// # Safety
    /// Same contract as `set_external_buffer`.
    #[allow(non_snake_case)]
    pub unsafe fn SetExternalBuffer(&mut self, p_memory: *mut T, num_elements: i32) {
        unsafe { self.set_external_buffer(p_memory, num_elements) }
    }

    /// `Element(i)` / `operator[](i)` (const version): the `i`-th
    /// element. Panics if `i` is not [`is_idx_valid`](Self::is_idx_valid)
    /// (C++ `Assert(IsIdxValid(i))` is a no-op in this build and invalid
    /// access is UB there; a Rust panic replaces the UB case only).
    ///
    /// As in C++, the element must have been constructed by the caller
    /// ([`construct`]/[`copy_construct`]) — the memory is uninitialised
    /// after allocation/growth.
    pub fn element(&self, i: i32) -> &T {
        assert!(
            self.is_idx_valid(i),
            "CUtlMemory::Element: index {i} out of [0, {})",
            self.m_nAllocationCount
        );
        unsafe { &*self.m_pMemory.add(i as usize) }
    }

    /// `Element(i)` / `operator[](i)` (mutable version). Same contract
    /// and panic behaviour as [`element`](Self::element).
    pub fn element_mut(&mut self, i: i32) -> &mut T {
        assert!(
            self.is_idx_valid(i),
            "CUtlMemory::Element: index {i} out of [0, {})",
            self.m_nAllocationCount
        );
        unsafe { &mut *self.m_pMemory.add(i as usize) }
    }

    /// C++-name alias of [`element_mut`](Self::element_mut) — the version
    /// reached through a non-const C++ object.
    #[allow(non_snake_case)]
    pub fn Element(&mut self, i: i32) -> &mut T {
        self.element_mut(i)
    }

    /// `IsIdxValid(i)`: `(i >= 0) && (i < m_nAllocationCount)`.
    pub fn is_idx_valid(&self, i: i32) -> bool {
        (i >= 0) && (i < self.m_nAllocationCount)
    }

    /// C++-name alias of [`is_idx_valid`](Self::is_idx_valid).
    #[allow(non_snake_case)]
    pub fn IsIdxValid(&self, i: i32) -> bool {
        self.is_idx_valid(i)
    }

    /// `Base()` (non-const): base address, null when nothing was ever
    /// allocated. Can change when elements are added — re-fetch after
    /// every grow. Dereferencing it is unsafe and governed by the same
    /// construction contract as [`element`](Self::element).
    pub fn base(&self) -> *mut T {
        self.m_pMemory
    }

    /// `Base() const`: base address as `*const T`.
    pub fn base_const(&self) -> *const T {
        self.m_pMemory as *const T
    }

    /// `Base()` through `&mut self`.
    pub fn base_mut(&mut self) -> *mut T {
        self.m_pMemory
    }

    /// C++-name alias of [`base_mut`](Self::base_mut) (non-const `Base()`).
    #[allow(non_snake_case)]
    pub fn Base(&mut self) -> *mut T {
        self.base_mut()
    }

    /// `NumAllocated()`: `m_nAllocationCount`.
    pub fn num_allocated(&self) -> i32 {
        self.m_nAllocationCount
    }

    /// C++-name alias of [`num_allocated`](Self::num_allocated).
    #[allow(non_snake_case)]
    pub fn NumAllocated(&self) -> i32 {
        self.num_allocated()
    }

    /// `Count()`: in this vgui_support variant also simply
    /// `m_nAllocationCount` (identical to [`num_allocated`](Self::num_allocated);
    /// there is no separate size).
    pub fn count(&self) -> i32 {
        self.m_nAllocationCount
    }

    /// C++-name alias of [`count`](Self::count).
    #[allow(non_snake_case)]
    pub fn Count(&self) -> i32 {
        self.count()
    }

    /// `m_nGrowSize` getter (not in the C++ header; useful to observe
    /// the external marker and `set_grow_size` effects).
    pub fn grow_size(&self) -> i32 {
        self.m_nGrowSize
    }

    /// `Grow(num)` — grows so that at least `allocated + num` elements
    /// are allocated, applying the growth rules:
    /// empty → one cache line, `(31 + sizeof(T)) / sizeof(T)`;
    /// otherwise `+= m_nGrowSize`, or doubling when `m_nGrowSize == 0`.
    /// On an externally allocated buffer this is a no-op (C++:
    /// `Assert(0); return;`).
    ///
    /// The C++ default `num = 1` is [`grow_one`](Self::grow_one).
    pub fn grow(&mut self, num: i32) {
        crate::Assert!(num > 0);

        if self.is_externally_allocated() {
            // Can't grow a buffer whose memory was externally allocated.
            // C++: `Assert(0); return;` — `Assert` is the empty
            // `vgui_main.h` macro in this build, so only the return is
            // ported (a debug_assert!(false) would panic where the C++
            // no-op Assert simply returns; the return is unconditional).
            return;
        }

        // Make sure we have at least numallocated + num allocations.
        // (wrapping: i32 overflow is UB in C++, wrap-around in release
        // Rust; debug overflow panics would diverge from C++.)
        let n_allocation_requested = self.m_nAllocationCount.wrapping_add(num);
        while self.m_nAllocationCount < n_allocation_requested {
            if self.m_nAllocationCount != 0 {
                if self.m_nGrowSize != 0 {
                    self.m_nAllocationCount =
                        self.m_nAllocationCount.wrapping_add(self.m_nGrowSize);
                } else {
                    let cur = self.m_nAllocationCount;
                    self.m_nAllocationCount = cur.wrapping_add(cur);
                }
            } else {
                // Compute an allocation which is at least as big as a
                // cache line... (For zero-sized T the C++ integer
                // division by sizeof(T)==0 is UB; Rust deviation: fall
                // back to the requested count, at least 1.)
                let elem = size_of::<T>();
                self.m_nAllocationCount = if elem == 0 {
                    if n_allocation_requested > 1 {
                        n_allocation_requested
                    } else {
                        1
                    }
                } else {
                    ((31 + elem) / elem) as i32
                };
                crate::Assert!(self.m_nAllocationCount != 0);
            }
        }

        self.realloc_or_malloc();
    }

    /// `Grow()` with the C++ default argument: `grow(1)`.
    pub fn grow_one(&mut self) {
        self.grow(1);
    }

    /// C++-name alias of [`grow`](Self::grow).
    #[allow(non_snake_case)]
    pub fn Grow(&mut self, num: i32) {
        self.grow(num);
    }

    /// `EnsureCapacity(num)`: makes sure at least `num` elements are
    /// allocated — allocating **exactly** `num` (no growth rounding).
    /// No-op when already large enough, and on external buffers.
    pub fn ensure_capacity(&mut self, num: i32) {
        if self.m_nAllocationCount >= num {
            return;
        }

        if self.is_externally_allocated() {
            // Can't grow a buffer whose memory was externally allocated.
            // C++: `Assert(0); return;` — see `grow` for why only the
            // (unconditional) return is ported.
            return;
        }

        self.m_nAllocationCount = num;
        self.realloc_or_malloc();
    }

    /// C++-name alias of [`ensure_capacity`](Self::ensure_capacity).
    #[allow(non_snake_case)]
    pub fn EnsureCapacity(&mut self, num: i32) {
        self.ensure_capacity(num);
    }

    /// `Purge()`: frees the owned buffer and zeroes the allocation
    /// count. On an externally allocated buffer this is a **complete
    /// no-op** — pointer and count are preserved (faithful quirk:
    /// `SetExternalBuffer` onto an external buffer therefore does not
    /// reset the count before overwriting it, and the destructor does
    /// not touch external memory).
    pub fn purge(&mut self) {
        if !self.is_externally_allocated() {
            if !self.m_pMemory.is_null() {
                unsafe { free(self.m_pMemory as *mut c_void) };
                self.m_pMemory = core::ptr::null_mut();
            }
            self.m_nAllocationCount = 0;
        }
    }

    /// C++-name alias of [`purge`](Self::purge).
    #[allow(non_snake_case)]
    pub fn Purge(&mut self) {
        self.purge();
    }

    /// `IsExternallyAllocated()`: `m_nGrowSize == EXTERNAL_BUFFER_MARKER`.
    pub fn is_externally_allocated(&self) -> bool {
        self.m_nGrowSize == Self::EXTERNAL_BUFFER_MARKER
    }

    /// C++-name alias of [`is_externally_allocated`](Self::is_externally_allocated).
    #[allow(non_snake_case)]
    pub fn IsExternallyAllocated(&self) -> bool {
        self.is_externally_allocated()
    }

    /// `SetGrowSize(nSize)`: sets the growth increment (0 = doubling).
    ///
    /// Faithful quirk: calling this on an externally allocated buffer
    /// with a non-negative size clears the external marker — the object
    /// then *owns* (and would `free`/drop) the external pointer, as in
    /// C++. Callers must not do that with non-`malloc`'d memory.
    pub fn set_grow_size(&mut self, n_size: i32) {
        crate::Assert!((n_size >= 0) && (n_size != Self::EXTERNAL_BUFFER_MARKER));
        self.m_nGrowSize = n_size;
    }

    /// C++-name alias of [`set_grow_size`](Self::set_grow_size).
    #[allow(non_snake_case)]
    pub fn SetGrowSize(&mut self, n_size: i32) {
        self.set_grow_size(n_size);
    }

    /// Shared tail of `Grow`/`EnsureCapacity` (header lines 301-313 /
    /// 334-346): `realloc` the existing block, or `malloc` when null.
    /// On `realloc` failure returns with the old pointer kept and
    /// `m_nAllocationCount` already updated — the C++ quirk, preserved.
    fn realloc_or_malloc(&mut self) {
        if !self.m_pMemory.is_null() {
            let p_temp_memory =
                unsafe { realloc(self.m_pMemory as *mut c_void, byte_size::<T>(self.m_nAllocationCount)) as *mut T };
            if p_temp_memory.is_null() {
                return;
            }
            self.m_pMemory = p_temp_memory;
        } else {
            self.m_pMemory =
                unsafe { malloc(byte_size::<T>(self.m_nAllocationCount)) as *mut T };
        }
    }
}

impl<T> Default for CUtlMemory<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Drop for CUtlMemory<T> {
    /// `~CUtlMemory()`: `Purge()` (no-op for external buffers).
    /// Elements are *not* destructed — freeing raw memory only,
    /// exactly like the C++ destructor. Callers who constructed
    /// elements must [`destruct`] them first.
    fn drop(&mut self) {
        self.purge();
    }
}

impl<T> fmt::Debug for CUtlMemory<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CUtlMemory")
            .field("m_pMemory", &self.m_pMemory)
            .field("m_nAllocationCount", &self.m_nAllocationCount)
            .field("m_nGrowSize", &self.m_nGrowSize)
            .finish()
    }
}

/// C++ `operator[](int i)` (const) -> [`element`](CUtlMemory::element).
impl<T> Index<i32> for CUtlMemory<T> {
    type Output = T;
    fn index(&self, i: i32) -> &T {
        self.element(i)
    }
}

/// C++ `operator[](int i)` (non-const) -> [`element_mut`](CUtlMemory::element_mut).
impl<T> IndexMut<i32> for CUtlMemory<T> {
    fn index_mut(&mut self, i: i32) -> &mut T {
        self.element_mut(i)
    }
}

// ============================== tests ==============================

#[cfg(test)]
mod tests {
    use super::*;
    use core::mem::MaybeUninit;

    /// Write an (uninitialised) slot without creating a reference to it.
    unsafe fn write_at<T>(mem: &CUtlMemory<T>, i: i32, v: T) {
        unsafe { core::ptr::write(mem.base().add(i as usize), v) }
    }

    #[test]
    fn default_ctor_is_empty_and_owned() {
        let mem: CUtlMemory<i32> = CUtlMemory::new();
        assert_eq!(mem.num_allocated(), 0);
        assert_eq!(mem.count(), 0);
        assert!(mem.base().is_null());
        assert!(mem.base_const().is_null());
        assert!(!mem.is_externally_allocated());
        assert_eq!(mem.grow_size(), 0);
        assert!(!mem.is_idx_valid(0));
        assert!(!mem.is_idx_valid(-1));
    }

    #[test]
    fn init_ctor_allocates_uninitialised() {
        let mut mem: CUtlMemory<i32> = CUtlMemory::new_with_sizes(7, 4);
        assert_eq!(mem.num_allocated(), 4);
        assert_eq!(mem.Count(), 4); // this variant: Count == NumAllocated
        assert_eq!(mem.grow_size(), 7);
        assert!(!mem.base().is_null());
        assert!(mem.IsIdxValid(3) && !mem.IsIdxValid(4) && !mem.IsIdxValid(-1));
        unsafe { write_at(&mem, 3, 99) };
        assert_eq!(mem.element(3), &99);
        assert_eq!(mem[3], 99);
        mem[0] = 5; // IndexMut on uninit slot: assignment only writes
        assert_eq!(*mem.element_mut(0), 5);
        assert_eq!(*mem.Element(0), 5);
    }

    #[test]
    fn grow_from_empty_uses_cache_line_then_doubles() {
        let mut mem: CUtlMemory<i32> = CUtlMemory::new_with_sizes(0, 0);
        mem.Grow(1); // (31 + 4) / 4 = 8
        assert_eq!(mem.NumAllocated(), 8);
        for i in 0..8 {
            unsafe { write_at(&mem, i, i * 10) };
        }
        mem.grow(1); // 8 -> 16 (doubling)
        assert_eq!(mem.num_allocated(), 16);
        for i in 0..8 {
            assert_eq!(mem.element(i), &(i * 10)); // realloc preserved bytes
        }
        mem.grow_one();
        assert_eq!(mem.num_allocated(), 32);
        mem.grow(17); // requested 49: 32 -> 64
        assert_eq!(mem.num_allocated(), 64);
        assert!(mem.is_idx_valid(63) && !mem.is_idx_valid(64));
    }

    #[test]
    fn grow_with_fixed_grow_size() {
        let mut mem: CUtlMemory<u8> = CUtlMemory::new_with_sizes(3, 0);
        mem.grow(1); // cache line for u8: (31 + 1) / 1 = 32
        assert_eq!(mem.num_allocated(), 32);
        mem.grow(1); // 32 + 3 = 35 >= 33 requested
        assert_eq!(mem.num_allocated(), 35);
        mem.grow(1);
        assert_eq!(mem.num_allocated(), 38);
        mem.grow(10); // requested 48: 38 -> 41 -> 44 -> 47 -> 50
        assert_eq!(mem.num_allocated(), 50);
    }

    #[test]
    fn ensure_capacity_allocates_exactly() {
        let mut mem: CUtlMemory<i32> = CUtlMemory::new();
        mem.EnsureCapacity(5);
        assert_eq!(mem.num_allocated(), 5); // exact, no cache-line rounding
        assert!(!mem.base().is_null());
        unsafe { write_at(&mem, 4, 44) };
        mem.ensure_capacity(3); // already bigger: no-op
        assert_eq!(mem.num_allocated(), 5);
        mem.ensure_capacity(-2); // 5 >= -2: no-op
        assert_eq!(mem.num_allocated(), 5);
        mem.ensure_capacity(9);
        assert_eq!(mem.num_allocated(), 9);
        assert_eq!(mem.element(4), &44);
    }

    #[test]
    fn purge_owned_frees_and_resets_then_reusable() {
        let mut mem: CUtlMemory<i32> = CUtlMemory::new_with_sizes(0, 2);
        mem.Purge();
        assert_eq!(mem.num_allocated(), 0);
        assert_eq!(mem.count(), 0);
        assert!(mem.base().is_null());
        mem.grow(1); // from empty again: cache line
        assert_eq!(mem.num_allocated(), 8);
    }

    #[test]
    fn external_buffer_grow_and_purge_are_noops() {
        let mut arr = [10i32, 20, 30, 40];
        let arr_ptr = arr.as_mut_ptr();
        {
            let mut mem: CUtlMemory<i32> =
                unsafe { CUtlMemory::from_external_buffer(arr_ptr, 4) };
            assert!(mem.IsExternallyAllocated());
            assert_eq!(mem.grow_size(), -1);
            assert_eq!(mem.num_allocated(), 4);
            assert_eq!(mem.base(), arr_ptr);
            assert_eq!(mem.base_const(), arr_ptr as *const i32);
            assert_eq!(mem.element(2), &30);
            mem.grow(1); // external: Assert(0); return;
            assert_eq!(mem.num_allocated(), 4);
            assert_eq!(mem.base(), arr_ptr);
            mem.ensure_capacity(100); // external: no-op
            assert_eq!(mem.num_allocated(), 4);
            mem.purge(); // external: complete no-op (quirk)
            assert_eq!(mem.num_allocated(), 4);
            assert_eq!(mem.base(), arr_ptr);
            mem.Purge();
            assert_eq!(mem.num_allocated(), 4);
            // drop at scope end must not free the caller's array
        }
        assert_eq!(arr, [10, 20, 30, 40]);
        arr[0] = 11;
        assert_eq!(arr[0], 11);
    }

    #[test]
    fn set_external_buffer_replaces_owned() {
        let mut mem: CUtlMemory<i32> = CUtlMemory::new_with_sizes(0, 16);
        let owned = mem.base();
        assert!(!owned.is_null());
        let mut arr = [1i32, 2, 3];
        unsafe { mem.SetExternalBuffer(arr.as_mut_ptr(), 3) };
        assert!(mem.is_externally_allocated());
        assert_eq!(mem.num_allocated(), 3);
        assert_eq!(mem.base(), arr.as_mut_ptr());
        assert_eq!(mem.element(1), &2);
        // owned block was freed by purge() inside SetExternalBuffer:
        // (observable only as: no double-free on drop — purge is a
        // no-op now that the buffer is external, drop likewise.)
        mem.purge();
        assert_eq!(mem.num_allocated(), 3);
        assert_eq!(arr, [1, 2, 3]);
    }

    #[test]
    fn set_grow_size_clears_external_marker_quirk() {
        // Faithful C++ quirk: SetGrowSize(>=0) on an external buffer
        // flips it to "owned". We must NOT purge/drop it afterwards
        // (that would free the caller's array — UB, as in C++), so the
        // object is forgotten.
        let mut arr = [7i32, 8];
        let mut mem: CUtlMemory<i32> =
            unsafe { CUtlMemory::from_external_buffer(arr.as_mut_ptr(), 2) };
        assert!(mem.is_externally_allocated());
        mem.SetGrowSize(2);
        assert!(!mem.is_externally_allocated());
        assert_eq!(mem.grow_size(), 2);
        core::mem::forget(mem);
        assert_eq!(arr, [7, 8]);
    }

    #[test]
    fn set_grow_size_changes_growth() {
        let mut mem: CUtlMemory<i32> = CUtlMemory::new_with_sizes(0, 8);
        mem.set_grow_size(4);
        assert_eq!(mem.grow_size(), 4);
        mem.grow(1); // 8 + 4 = 12 >= 9
        assert_eq!(mem.num_allocated(), 12);
    }

    #[test]
    fn zst_grow_does_not_divide_by_zero() {
        // C++: (31 + 0) / 0 is UB. Documented Rust deviation: the
        // requested count (at least 1) is used; malloc(0) block freed
        // normally by purge/drop.
        let mut mem: CUtlMemory<()> = CUtlMemory::new();
        mem.grow(1);
        assert!(mem.num_allocated() >= 1);
        assert!(mem.is_idx_valid(0));
    }

    #[test]
    fn construct_copy_construct_destruct_scalars() {
        let mut storage = [MaybeUninit::<i32>::uninit(); 1];
        let p = storage.as_mut_ptr() as *mut i32;
        unsafe {
            construct(p);
            assert_eq!(*p, 0);
            destruct(p);
            copy_construct(p, &42);
            assert_eq!(*p, 42);
            Destruct(p);
        }
    }

    #[test]
    fn construct_copy_construct_destruct_string() {
        let mut s1 = [MaybeUninit::<String>::uninit()];
        let mut s2 = [MaybeUninit::<String>::uninit()];
        let p1 = s1.as_mut_ptr() as *mut String;
        let p2 = s2.as_mut_ptr() as *mut String;
        unsafe {
            Construct(p1);
            (*p1).push_str("hello");
            CopyConstruct(p2, &*p1);
            assert_eq!(*p2, "hello");
            assert_eq!(*p1, "hello"); // clone: source intact
            destruct(p1);
            #[cfg(debug_assertions)]
            {
                // _DEBUG memset(0xDD) analogue
                let bytes = core::slice::from_raw_parts(p1 as *const u8, size_of::<String>());
                assert!(bytes.iter().all(|&b| b == 0xDD));
            }
            destruct(p2);
        }
    }

    #[test]
    fn debug_format_and_default() {
        let mem: CUtlMemory<i32> = CUtlMemory::default();
        let s = format!("{mem:?}");
        assert!(s.contains("CUtlMemory"));
        assert!(s.contains("m_nAllocationCount: 0"));
        assert!(s.contains("m_nGrowSize: 0"));
    }

    #[test]
    fn new_external_alias_and_base_pascal() {
        let mut arr = [5i32, 6];
        let mut mem: CUtlMemory<i32> =
            unsafe { CUtlMemory::new_external(arr.as_mut_ptr(), 2) };
        assert!(mem.IsExternallyAllocated());
        assert_eq!(mem.grow_size(), EXTERNAL_BUFFER_MARKER);
        assert_eq!(mem.Base(), arr.as_mut_ptr());
        assert_eq!(mem.element(1), &6);
        mem.grow(1); // external no-op, still attached to caller array
        assert_eq!(arr, [5, 6]);
    }

    #[test]
    fn uninit_helpers_construct_copy_destruct_string() {
        let mut a = MaybeUninit::<String>::uninit();
        let mut b = MaybeUninit::<String>::uninit();
        construct_uninit(&mut a).push('x');
        // SAFETY: both slots hold live Strings at these points.
        unsafe {
            copy_construct_uninit(&mut b, a.assume_init_ref());
            assert_eq!(b.assume_init_ref(), "x");
        }
        destruct_uninit(&mut a);
        #[cfg(debug_assertions)]
        {
            let bytes = unsafe {
                core::slice::from_raw_parts(a.as_ptr().cast::<u8>(), size_of::<String>())
            };
            assert!(bytes.iter().all(|&x| x == 0xDD));
        }
        destruct_uninit(&mut b);
    }

    #[test]
    #[should_panic]
    fn element_out_of_bounds_panics_instead_of_ub() {
        let mem: CUtlMemory<i32> = CUtlMemory::new_with_sizes(0, 2);
        let _ = mem.element(2);
    }
}
