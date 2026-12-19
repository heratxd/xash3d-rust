//! Port of `xash3d/mainui/miniutl/utlmemory.h` (270 lines) +
//! `utlmemory.cpp` (384 lines): Valve Source `CUtlMemoryBase` /
//! `CUtlMemory<T>` / `CUtlMemoryFixed<T, SIZE>` growable allocator.
//!
//! Faithfulness notes / adaptations:
//! - Storage is `Vec<u8>`-backed (`Owned`) instead of `malloc`/`realloc`/`free`
//!   (`PvAlloc`/`PvRealloc`/`FreePv` from `miniutl.h:119-121` — dedup: local
//!   `Vec` resize/clear replaces them, no allocator dependency pulled in).
//!   Freshly grown bytes are zero-filled; C++ `malloc` leaves them garbage.
//! - Externally supplied memory is kept as a raw pointer + element count with
//!   the original negative grow-size markers (`-1` mutable external,
//!   `-2` const/read-only external), exactly as in C++. The caller must keep
//!   `num_elements * size_of::<T>()` bytes valid at that pointer for as long
//!   as the external buffer is attached.
//! - `Assert`/`DbgAssert` in `miniutl.h` map to `assert!`
//!   (`miniutl.h:90-91`): precondition violations panic instead of aborting.
//!   The one exception is the `nBytesItem <= 0` fallback in
//!   `UtlMemory_CalcNewAllocationCount` (originally `AssertMsg1(false, ...)`
//!   then `256`): sanitized to the plain `256` fallback in all build
//!   profiles so the pure function stays total and profile-independent.
//! - `Min`/`Max` (`miniutl.h:138-149`, dedup: `std::cmp::min`/`max`) and the
//!   `SWAP` template (`utlmemory.h:210-216`, local [`utl_swap`]) are local
//!   dedup copies. `UTLMEMORY_TRACK_ALLOC/FREE` tracking macros and
//!   `MEM_ALLOC_CREDIT_CLASS()` are no-ops here (track build off by default).
//! - `Validate` exists only under `DBGFLAG_VALIDATE` and needs the
//!   out-of-pair `CValidator` type, so it is a documented no-op stub.
//! - Copy construction/assignment are deleted in C++; the Rust types simply
//!   do not implement `Clone`/`Copy` ([`CUtlMemoryBase::detach`] is the
//!   ownership-transfer escape hatch, mirroring `Detach()`).

#![allow(non_snake_case)]

use std::marker::PhantomData;
use std::ops::{Index, IndexMut};
use std::ptr;

// ===========================================================================
// Local dedup helpers (from miniutl.h / utlmemory.h, not pulled as deps)
// ===========================================================================

/// `SWAP` template, `utlmemory.h:210-216` — dedup: local copy.
pub fn utl_swap<T>(a: &mut T, b: &mut T) {
    std::mem::swap(a, b);
}

/// Marker stored in `m_nGrowSize` for a mutable externally supplied buffer
/// (`utlmemory.h:96`).
pub const EXTERNAL_BUFFER_MARKER: i32 = -1;
/// Marker stored in `m_nGrowSize` for a const (read-only) externally supplied
/// buffer (`utlmemory.h:97`).
pub const EXTERNAL_CONST_BUFFER_MARKER: i32 = -2;

// ===========================================================================
// UtlMemory_CalcNewAllocationCount (utlmemory.cpp:182-225)
// ===========================================================================

/// Computes the next allocation count, verbatim port of
/// `UtlMemory_CalcNewAllocationCount` (non-_XBOX doubling branch, the branch
/// compiled for this code base; the `_XBOX` 9/8-growth branch at
/// `utlmemory.cpp:214-219` is excluded).
///
/// - `n_grow_size != 0`: round `n_new_size` up to a multiple of the grow size:
///   `((1 + ((n_new_size - 1) / n_grow_size)) * n_grow_size)`.
/// - `n_grow_size == 0`: exponential growth by doubling, at most 256 MiB per
///   step. From zero the first allocation is sized to at least one cache
///   line: `(31 + n_bytes_item) / n_bytes_item` elements (or 256 when
///   `n_bytes_item <= 0`, the original impossible-but-guard fallback).
pub fn utl_memory_calc_new_allocation_count(
    n_allocation_count: i32,
    n_grow_size: i32,
    n_new_size: i32,
    n_bytes_item: i32,
) -> i32 {
    // i64 intermediates: the original overflows i32 (UB) on huge requests;
    // saturate to i32::MAX instead of wrapping/panicking.
    let mut alloc = n_allocation_count as i64;
    if n_grow_size != 0 {
        let grow = n_grow_size as i64;
        alloc = (1 + ((n_new_size as i64 - 1) / grow)) * grow;
    } else {
        if alloc == 0 {
            if n_bytes_item > 0 {
                // At least one cache line.
                alloc = (31 + n_bytes_item as i64) / n_bytes_item as i64;
            } else {
                // Original: AssertMsg1(false, "nBytesItem is %d ...") + 256.
                // Sanitized to the bare fallback (see module docs).
                alloc = 256;
            }
        }
        // Cap growth to avoid high-end doubling insanity (1 GB -> 2 GB).
        let denom = if n_bytes_item > 0 { n_bytes_item as i64 } else { 1 };
        let max_grow_step = std::cmp::max(1, 256 * 1024 * 1024 / denom);
        while alloc < n_new_size as i64 {
            alloc += std::cmp::min(alloc, max_grow_step);
        }
    }
    alloc.clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

/// PascalCase alias of [`utl_memory_calc_new_allocation_count`], exact
/// original name `UtlMemory_CalcNewAllocationCount`.
#[allow(non_snake_case)]
pub fn UtlMemory_CalcNewAllocationCount(
    n_allocation_count: i32,
    n_grow_size: i32,
    n_new_size: i32,
    n_bytes_item: i32,
) -> i32 {
    utl_memory_calc_new_allocation_count(
        n_allocation_count,
        n_grow_size,
        n_new_size,
        n_bytes_item,
    )
}

// ===========================================================================
// CUtlMemoryBase (utlmemory.h:38-104, utlmemory.cpp:11-384)
// ===========================================================================

/// Backing store: owned `Vec<u8>` (capacity in bytes =
/// allocation_count * size_of_element, possibly physically longer after a
/// non-reallocating purge shrink), an external raw pointer, or null.
enum Storage {
    Owned(Vec<u8>),
    External(*mut u8),
    None,
}

/// Untyped growable memory block. `m_pMemory` in C++ becomes the
/// [`Storage`] enum; `m_nAllocationCount` / `m_nGrowSize` /
/// `m_unSizeOfElements` keep their original names, types and semantics.
pub struct CUtlMemoryBase {
    /// `m_unSizeOfElements` — `sizeof(T)` of the original instantiation.
    pub m_un_size_of_elements: u32,
    storage: Storage,
    /// `m_nAllocationCount` — number of allocated elements (capacity).
    pub m_n_allocation_count: i32,
    /// `m_nGrowSize` — 0 = doubling, >0 = fixed step, <0 = external marker.
    pub m_n_grow_size: i32,
}

impl CUtlMemoryBase {
    pub const EXTERNAL_BUFFER_MARKER: i32 = EXTERNAL_BUFFER_MARKER;
    pub const EXTERNAL_CONST_BUFFER_MARKER: i32 = EXTERNAL_CONST_BUFFER_MARKER;

    /// Owning constructor (`utlmemory.cpp:11-21`):
    /// `CUtlMemoryBase(nSizeOfType, nGrowSize = 0, nInitAllocationCount = 0)`.
    /// Allocates `n_init_allocation_count` zero-filled elements up front.
    pub fn new(n_size_of_type: i32, n_grow_size: i32, n_init_allocation_count: i32) -> Self {
        assert!(n_size_of_type > 0, "m_unSizeOfElements must be > 0");
        assert!(n_grow_size >= 0, "nGrowSize must be >= 0");
        assert!(
            n_init_allocation_count >= 0,
            "nInitAllocationCount must be >= 0 (C++ would malloc a huge size)"
        );
        let elem = n_size_of_type as u32;
        let storage = if n_init_allocation_count > 0 {
            Storage::Owned(vec![
                0u8;
                n_init_allocation_count as usize * elem as usize
            ])
        } else {
            Storage::None
        };
        CUtlMemoryBase {
            m_un_size_of_elements: elem,
            storage,
            m_n_allocation_count: n_init_allocation_count,
            m_n_grow_size: n_grow_size,
        }
    }

    /// External mutable-buffer constructor (`utlmemory.cpp:24-30`):
    /// `CUtlMemoryBase(nSizeOfType, void* pMemory, numElements)`.
    ///
    /// # Safety
    /// `p_memory` must point to `num_elements * n_size_of_type` writable
    /// bytes for the whole lifetime of the returned value (or be null when
    /// `num_elements == 0`). The memory is never freed by this type.
    pub unsafe fn new_external(
        n_size_of_type: i32,
        p_memory: *mut u8,
        num_elements: i32,
    ) -> Self {
        assert!(n_size_of_type > 0, "m_unSizeOfElements must be > 0");
        CUtlMemoryBase {
            m_un_size_of_elements: n_size_of_type as u32,
            storage: Storage::External(p_memory),
            m_n_allocation_count: num_elements,
            m_n_grow_size: EXTERNAL_BUFFER_MARKER,
        }
    }

    /// External const-buffer constructor (`utlmemory.cpp:33-39`):
    /// `CUtlMemoryBase(nSizeOfType, const void* pMemory, numElements)`.
    /// The pointer is cast to `*mut u8` exactly like the C++ `const_cast`;
    /// read-only-ness is enforced by [`Self::is_read_only`] checks on the
    /// typed wrapper's mutating accessors.
    ///
    /// # Safety
    /// Same validity contract as [`Self::new_external`].
    pub unsafe fn new_external_const(
        n_size_of_type: i32,
        p_memory: *const u8,
        num_elements: i32,
    ) -> Self {
        assert!(n_size_of_type > 0, "m_unSizeOfElements must be > 0");
        CUtlMemoryBase {
            m_un_size_of_elements: n_size_of_type as u32,
            storage: Storage::External(p_memory as *mut u8),
            m_n_allocation_count: num_elements,
            m_n_grow_size: EXTERNAL_CONST_BUFFER_MARKER,
        }
    }

    // -- field accessors ----------------------------------------------------

    pub fn size_of_element(&self) -> u32 {
        self.m_un_size_of_elements
    }
    pub fn allocation_count(&self) -> i32 {
        self.m_n_allocation_count
    }
    pub fn grow_size(&self) -> i32 {
        self.m_n_grow_size
    }
    /// Current raw base pointer, or null when no memory is attached
    /// (`m_pMemory`). For owned storage this is the `Vec<u8>` buffer.
    pub fn base_ptr(&mut self) -> *mut u8 {
        match &mut self.storage {
            Storage::Owned(v) => v.as_mut_ptr(),
            Storage::External(p) => *p,
            Storage::None => ptr::null_mut(),
        }
    }
    /// Const counterpart of [`Self::base_ptr`].
    pub fn base_ptr_const(&self) -> *const u8 {
        match &self.storage {
            Storage::Owned(v) => v.as_ptr(),
            Storage::External(p) => *p,
            Storage::None => ptr::null(),
        }
    }
    /// Whole owned byte buffer (`None` for external/null storage). Length is
    /// the physical buffer length, which may exceed
    /// `cub_allocated()` after `purge(num, false)`.
    pub fn owned_bytes(&self) -> Option<&[u8]> {
        match &self.storage {
            Storage::Owned(v) => Some(v.as_slice()),
            _ => None,
        }
    }

    // -- queries (utlmemory.h:48,63-66; cpp:132-176) ------------------------

    /// `IsIdxValid(i)`: `0 <= i < allocation_count`.
    pub fn is_idx_valid(&self, i: i32) -> bool {
        i >= 0 && i < self.m_n_allocation_count
    }
    #[allow(non_snake_case)]
    pub fn IsIdxValid(&self, i: i32) -> bool {
        self.is_idx_valid(i)
    }

    /// `IsExternallyAllocated()`: `m_nGrowSize < 0`.
    pub fn is_externally_allocated(&self) -> bool {
        self.m_n_grow_size < 0
    }
    #[allow(non_snake_case)]
    pub fn IsExternallyAllocated(&self) -> bool {
        self.is_externally_allocated()
    }

    /// `IsReadOnly()`: `m_nGrowSize == EXTERNAL_CONST_BUFFER_MARKER`.
    pub fn is_read_only(&self) -> bool {
        self.m_n_grow_size == EXTERNAL_CONST_BUFFER_MARKER
    }
    #[allow(non_snake_case)]
    pub fn IsReadOnly(&self) -> bool {
        self.is_read_only()
    }

    /// `NumAllocated()`.
    pub fn num_allocated(&self) -> i32 {
        self.m_n_allocation_count
    }
    #[allow(non_snake_case)]
    pub fn NumAllocated(&self) -> i32 {
        self.num_allocated()
    }

    /// `Count()` — same value as [`Self::num_allocated`] in the original.
    pub fn count(&self) -> i32 {
        self.m_n_allocation_count
    }
    #[allow(non_snake_case)]
    pub fn Count(&self) -> i32 {
        self.count()
    }

    /// `CubAllocated()`: `m_nAllocationCount * m_unSizeOfElements`.
    pub fn cub_allocated(&self) -> i32 {
        self.m_n_allocation_count * self.m_un_size_of_elements as i32
    }
    #[allow(non_snake_case)]
    pub fn CubAllocated(&self) -> i32 {
        self.cub_allocated()
    }

    // -- swap / detach (utlmemory.cpp:50-71) --------------------------------

    /// `Swap(mem)` — fast field swap; asserts element sizes match.
    pub fn swap(&mut self, mem: &mut CUtlMemoryBase) {
        assert_eq!(
            self.m_un_size_of_elements, mem.m_un_size_of_elements,
            "CUtlMemoryBase::Swap requires matching element sizes"
        );
        utl_swap(&mut self.m_n_grow_size, &mut mem.m_n_grow_size);
        std::mem::swap(&mut self.storage, &mut mem.storage);
        utl_swap(
            &mut self.m_n_allocation_count,
            &mut mem.m_n_allocation_count,
        );
        utl_swap(
            &mut self.m_un_size_of_elements,
            &mut mem.m_un_size_of_elements,
        );
    }
    #[allow(non_snake_case)]
    pub fn Swap(&mut self, mem: &mut CUtlMemoryBase) {
        self.swap(mem)
    }

    /// `Detach()` — zeroes the allocation count, nulls the pointer and
    /// returns the old pointer. For owned storage the `Vec` allocation is
    /// leaked (ownership passes to the caller, who must reconstruct it via
    /// `Vec::from_raw_parts(ptr, len, cap)` — same caveat as `free()`ing a
    /// detached `malloc` block, except the capacity must be recovered too).
    /// Prefer the typed wrapper's byte access before detaching.
    pub fn detach(&mut self) -> *mut u8 {
        self.m_n_allocation_count = 0;
        match std::mem::replace(&mut self.storage, Storage::None) {
            Storage::Owned(mut v) => {
                let p = v.as_mut_ptr();
                std::mem::forget(v);
                p
            }
            Storage::External(p) => p,
            Storage::None => ptr::null_mut(),
        }
    }
    #[allow(non_snake_case)]
    pub fn Detach(&mut self) -> *mut u8 {
        self.detach()
    }

    // -- external buffers (utlmemory.cpp:77-126) ----------------------------

    /// `ConvertToGrowableMemory(nGrowSize)` — copies an external buffer into
    /// freshly owned storage and makes it growable. No-op when not external.
    /// A null external pointer with a positive count yields zero-filled
    /// bytes (C++ would `memcpy` from null — UB — so this is sanitized).
    pub fn convert_to_growable_memory(&mut self, n_grow_size: i32) {
        if !self.is_externally_allocated() {
            return;
        }
        self.m_n_grow_size = n_grow_size;
        if self.m_n_allocation_count > 0 {
            let bytes = self.cub_allocated();
            let src = self.base_ptr_const();
            let mut owned = vec![0u8; bytes.max(0) as usize];
            if !src.is_null() && bytes > 0 {
                // SAFETY: external contract guarantees `bytes` valid bytes.
                unsafe {
                    ptr::copy_nonoverlapping(src, owned.as_mut_ptr(), bytes as usize);
                }
            }
            self.storage = Storage::Owned(owned);
        } else {
            self.storage = Storage::None;
        }
    }
    #[allow(non_snake_case)]
    pub fn ConvertToGrowableMemory(&mut self, n_grow_size: i32) {
        self.convert_to_growable_memory(n_grow_size)
    }

    /// `SetExternalBuffer(void*, int)` — purges owned memory first, then
    /// attaches the external mutable buffer (marker `-1`).
    ///
    /// # Safety
    /// Same validity contract as [`Self::new_external`].
    pub unsafe fn set_external_buffer(&mut self, p_memory: *mut u8, num_elements: i32) {
        self.purge();
        self.storage = Storage::External(p_memory);
        self.m_n_allocation_count = num_elements;
        self.m_n_grow_size = EXTERNAL_BUFFER_MARKER;
    }

    /// `SetExternalBuffer(const void*, int)` — const overload (marker `-2`).
    ///
    /// # Safety
    /// Same validity contract as [`Self::new_external_const`].
    pub unsafe fn set_external_buffer_const(
        &mut self,
        p_memory: *const u8,
        num_elements: i32,
    ) {
        self.purge();
        self.storage = Storage::External(p_memory as *mut u8);
        self.m_n_allocation_count = num_elements;
        self.m_n_grow_size = EXTERNAL_CONST_BUFFER_MARKER;
    }

    /// `SetGrowSize(nSize)` — asserts the buffer is not external and
    /// `nSize >= 0`, then stores the new grow size.
    pub fn set_grow_size(&mut self, n_size: i32) {
        assert!(
            !self.is_externally_allocated(),
            "SetGrowSize on externally allocated memory"
        );
        assert!(n_size >= 0, "grow size must be >= 0");
        self.m_n_grow_size = n_size;
    }
    #[allow(non_snake_case)]
    pub fn SetGrowSize(&mut self, n_size: i32) {
        self.set_grow_size(n_size)
    }

    // -- grow / ensure / purge (utlmemory.cpp:228-363) ----------------------

    /// Resizes owned storage to `count` elements and records the new
    /// allocation count (the `PvAlloc`/`PvRealloc` step of the original).
    /// Existing bytes are preserved up to the smaller length, exactly like
    /// `realloc`; new bytes are zero-filled.
    fn realloc_to(&mut self, count: i32) {
        self.m_n_allocation_count = count;
        let bytes = (count.max(0) as usize) * (self.m_un_size_of_elements as usize);
        match &mut self.storage {
            Storage::Owned(v) => v.resize(bytes, 0),
            Storage::None => {
                self.storage = Storage::Owned(vec![0u8; bytes]);
            }
            Storage::External(_) => unreachable!("realloc_to on external storage"),
        }
    }

    /// `Grow(num = 1)` — ensures at least `allocation_count + num` elements
    /// are allocated, using the grow rules in `m_nGrowSize`
    /// ([`utl_memory_calc_new_allocation_count`]). Panics on external
    /// buffers (original: `Assert(0); return;`).
    pub fn grow(&mut self, num: i32) {
        assert!(num > 0, "CUtlMemoryBase::Grow requires num > 0");
        assert!(
            !self.is_externally_allocated(),
            "Can't grow a buffer whose memory was externally allocated"
        );
        let requested = self.m_n_allocation_count + num;
        let new_count = utl_memory_calc_new_allocation_count(
            self.m_n_allocation_count,
            self.m_n_grow_size,
            requested,
            self.m_un_size_of_elements as i32,
        );
        self.realloc_to(new_count);
    }
    /// `Grow()` with the original default argument `num = 1`.
    pub fn grow_one(&mut self) {
        self.grow(1)
    }
    #[allow(non_snake_case)]
    pub fn Grow(&mut self, num: i32) {
        self.grow(num)
    }

    /// `EnsureCapacity(num)` — grows to *exactly* `num` elements (no grow
    /// rounding) when the current allocation count is smaller. No-op when
    /// capacity already suffices — including on external buffers.
    pub fn ensure_capacity(&mut self, num: i32) {
        if self.m_n_allocation_count >= num {
            return;
        }
        assert!(
            !self.is_externally_allocated(),
            "Can't grow a buffer whose memory was externally allocated"
        );
        assert!(num >= 0, "EnsureCapacity requires num >= 0");
        self.realloc_to(num);
    }
    #[allow(non_snake_case)]
    pub fn EnsureCapacity(&mut self, num: i32) {
        self.ensure_capacity(num)
    }

    /// `Purge()` — frees owned memory and zeroes the allocation count.
    /// On external buffers this is a silent no-op (count and pointer are
    /// left untouched), exactly as in the original.
    pub fn purge(&mut self) {
        if !self.is_externally_allocated() {
            self.storage = Storage::None;
            self.m_n_allocation_count = 0;
        }
    }
    #[allow(non_snake_case)]
    pub fn Purge(&mut self) {
        self.purge()
    }

    /// `Purge(numElements, bRealloc = true)` — keeps only the first
    /// `num_elements` allocations.
    ///
    /// - `num_elements > allocation_count`: asserts (original behaviour).
    /// - `num_elements == 0`: full [`Self::purge`].
    /// - external buffer: silent no-op.
    /// - `num_elements == allocation_count`: no-op.
    /// - `b_realloc`: physically shrink the buffer to `num_elements`.
    /// - otherwise: only the recorded count shrinks; the owned bytes stay
    ///   allocated (the original skips the `realloc`).
    pub fn purge_elements(&mut self, num_elements: i32, b_realloc: bool) {
        assert!(num_elements >= 0, "Purge requires numElements >= 0");
        if num_elements > self.m_n_allocation_count {
            assert!(
                num_elements <= self.m_n_allocation_count,
                "Purge beyond allocation count is a grow in disguise"
            );
            return;
        }
        if num_elements == 0 {
            self.purge();
            return;
        }
        if self.is_externally_allocated() {
            return;
        }
        if num_elements == self.m_n_allocation_count {
            return;
        }
        assert!(
            !matches!(self.storage, Storage::None),
            "allocation count non-zero but memory is null"
        );
        if b_realloc {
            self.realloc_to(num_elements);
        } else {
            self.m_n_allocation_count = num_elements;
        }
    }
    /// `Purge(numElements)` with the original default `bRealloc = true`.
    pub fn purge_keep(&mut self, num_elements: i32) {
        self.purge_elements(num_elements, true)
    }
    #[allow(non_snake_case)]
    pub fn PurgeElements(&mut self, num_elements: i32, b_realloc: bool) {
        self.purge_elements(num_elements, b_realloc)
    }

    /// `Validate(CValidator&, const char*)` — compiled only under
    /// `DBGFLAG_VALIDATE` (`utlmemory.cpp:369-384`) and dependent on the
    /// out-of-pair `CValidator` type. STUB: present for API parity, no-op.
    pub fn validate(&self) {}
}

// ===========================================================================
// CUtlMemory<T> (utlmemory.h:106-130, 191-266)
// ===========================================================================

/// Typed growable memory. Composition over [`CUtlMemoryBase`] (Rust has no
/// inheritance); element access reinterprets the base byte buffer as `T`
/// exactly like the C++ casts. `operator[]`/`Element(i)` become
/// [`Self::element`]/[`Self::element_mut`] plus `Index<i32>`/`Index<usize>`.
/// Copy construction/assignment are deleted in C++ — no `Clone`/`Copy` here.
pub struct CUtlMemory<T> {
    base: CUtlMemoryBase,
    _marker: PhantomData<T>,
}

impl<T> CUtlMemory<T> {
    /// `CUtlMemory(nGrowSize = 0, nInitSize = 0)` (`utlmemory.h:192-195`).
    pub fn new(n_grow_size: i32, n_init_size: i32) -> Self {
        CUtlMemory {
            base: CUtlMemoryBase::new(
                std::mem::size_of::<T>() as i32,
                n_grow_size,
                n_init_size,
            ),
            _marker: PhantomData,
        }
    }

    /// `CUtlMemory(T* pMemory, int numElements)` (`utlmemory.h:198-201`).
    ///
    /// # Safety
    /// Same contract as [`CUtlMemoryBase::new_external`] for `T`.
    pub unsafe fn new_external(p_memory: *mut T, num_elements: i32) -> Self {
        CUtlMemory {
            base: CUtlMemoryBase::new_external(
                std::mem::size_of::<T>() as i32,
                p_memory as *mut u8,
                num_elements,
            ),
            _marker: PhantomData,
        }
    }

    /// `CUtlMemory(const T* pMemory, int numElements)` (`utlmemory.h:204-207`).
    ///
    /// # Safety
    /// Same contract as [`CUtlMemoryBase::new_external_const`] for `T`.
    pub unsafe fn new_external_const(p_memory: *const T, num_elements: i32) -> Self {
        CUtlMemory {
            base: CUtlMemoryBase::new_external_const(
                std::mem::size_of::<T>() as i32,
                p_memory as *const u8,
                num_elements,
            ),
            _marker: PhantomData,
        }
    }

    /// Access to the underlying untyped base (composition adaptation).
    pub fn memory_base(&self) -> &CUtlMemoryBase {
        &self.base
    }
    pub fn memory_base_mut(&mut self) -> &mut CUtlMemoryBase {
        &mut self.base
    }

    // Delegated base API ----------------------------------------------------

    pub fn is_idx_valid(&self, i: i32) -> bool {
        self.base.is_idx_valid(i)
    }
    pub fn num_allocated(&self) -> i32 {
        self.base.num_allocated()
    }
    pub fn count(&self) -> i32 {
        self.base.count()
    }
    pub fn cub_allocated(&self) -> i32 {
        self.base.cub_allocated()
    }
    pub fn is_externally_allocated(&self) -> bool {
        self.base.is_externally_allocated()
    }
    pub fn is_read_only(&self) -> bool {
        self.base.is_read_only()
    }
    pub fn grow(&mut self, num: i32) {
        self.base.grow(num)
    }
    pub fn grow_one(&mut self) {
        self.base.grow_one()
    }
    pub fn ensure_capacity(&mut self, num: i32) {
        self.base.ensure_capacity(num)
    }
    pub fn purge(&mut self) {
        self.base.purge()
    }
    pub fn purge_elements(&mut self, num_elements: i32, b_realloc: bool) {
        self.base.purge_elements(num_elements, b_realloc)
    }
    pub fn purge_keep(&mut self, num_elements: i32) {
        self.base.purge_keep(num_elements)
    }
    pub fn set_grow_size(&mut self, size: i32) {
        self.base.set_grow_size(size)
    }
    pub fn swap(&mut self, mem: &mut CUtlMemory<T>) {
        self.base.swap(&mut mem.base)
    }
    /// `Detach()` — returns the old base pointer as `*mut T`.
    pub fn detach(&mut self) -> *mut T {
        self.base.detach() as *mut T
    }
    pub fn convert_to_growable_memory(&mut self, n_grow_size: i32) {
        self.base.convert_to_growable_memory(n_grow_size)
    }
    /// `SetExternalBuffer(T*, int)`.
    ///
    /// # Safety
    /// Same contract as [`CUtlMemoryBase::set_external_buffer`] for `T`.
    pub unsafe fn set_external_buffer(&mut self, p_memory: *mut T, num_elements: i32) {
        self.base
            .set_external_buffer(p_memory as *mut u8, num_elements)
    }
    /// `SetExternalBuffer(const T*, int)`.
    ///
    /// # Safety
    /// Same contract as [`CUtlMemoryBase::set_external_buffer_const`].
    pub unsafe fn set_external_buffer_const(
        &mut self,
        p_memory: *const T,
        num_elements: i32,
    ) {
        self.base
            .set_external_buffer_const(p_memory as *const u8, num_elements)
    }

    // Element access (utlmemory.h:222-266) ----------------------------------

    /// `Base()` const — base pointer, may be null. Can change when the
    /// buffer grows (original warning applies verbatim).
    pub fn base(&self) -> *const T {
        self.base.base_ptr_const() as *const T
    }
    /// `Base()` mut — base pointer, may be null.
    pub fn base_mut(&mut self) -> *mut T {
        self.base.base_ptr() as *mut T
    }
    #[allow(non_snake_case)]
    pub fn Base(&mut self) -> *mut T {
        self.base_mut()
    }

    /// `Element(i) const` / `operator[](i) const`: asserts `IsIdxValid(i)`.
    pub fn element(&self, i: i32) -> &T {
        assert!(self.base.is_idx_valid(i), "CUtlMemory index out of range");
        // SAFETY: index validated against the allocation count; the buffer
        // holds allocation_count * sizeof(T) bytes (owned Vec<u8> from the
        // global allocator is max-aligned in practice; external buffers are
        // the caller's contract). The reference is tied to &self.
        unsafe { &*(self.base().add(i as usize)) }
    }
    /// `Element(i)` mut / `operator[](i)`: additionally asserts the buffer
    /// is not read-only (`DbgAssert(!IsReadOnly())`).
    pub fn element_mut(&mut self, i: i32) -> &mut T {
        assert!(!self.base.is_read_only(), "CUtlMemory read-only buffer");
        assert!(self.base.is_idx_valid(i), "CUtlMemory index out of range");
        // SAFETY: as in element(); &mut self guarantees exclusive access.
        unsafe { &mut *(self.base_mut().add(i as usize)) }
    }
    #[allow(non_snake_case)]
    pub fn Element(&self, i: i32) -> &T {
        self.element(i)
    }

    pub fn validate(&self) {
        self.base.validate()
    }
}

impl<T> Default for CUtlMemory<T> {
    /// Adaptation of the all-defaults C++ invocation `CUtlMemory<>()`.
    fn default() -> Self {
        Self::new(0, 0)
    }
}

impl<T> Index<i32> for CUtlMemory<T> {
    type Output = T;
    fn index(&self, i: i32) -> &T {
        self.element(i)
    }
}
impl<T> IndexMut<i32> for CUtlMemory<T> {
    fn index_mut(&mut self, i: i32) -> &mut T {
        self.element_mut(i)
    }
}
impl<T> Index<usize> for CUtlMemory<T> {
    type Output = T;
    fn index(&self, i: usize) -> &T {
        self.element(i as i32)
    }
}
impl<T> IndexMut<usize> for CUtlMemory<T> {
    fn index_mut(&mut self, i: usize) -> &mut T {
        self.element_mut(i as i32)
    }
}

// ===========================================================================
// CUtlMemoryFixed<T, SIZE> (utlmemory.h:137-185)
// ===========================================================================

/// Fixed-capacity memory: inline `uint8 m_Memory[SIZE * sizeof(T)]` in C++,
/// here a preallocated zero-filled `Vec<u8>` of the same byte size (Rust
/// const generics cannot spell `SIZE * size_of::<T>()` as an array length
/// without unstable `generic_const_exprs`). Growing, external attachment and
/// shrinking are `Assert(0)` in the original and panic here.
pub struct CUtlMemoryFixed<T, const SIZE: usize> {
    memory: Vec<u8>,
    _marker: PhantomData<T>,
}

impl<T, const SIZE: usize> CUtlMemoryFixed<T, SIZE> {
    /// `CUtlMemoryFixed(nGrowSize = 0, nInitSize = 0)` — asserts
    /// `nInitSize == 0 || nInitSize == SIZE`; the grow size is otherwise
    /// ignored, as in the original.
    pub fn new(_n_grow_size: i32, n_init_size: i32) -> Self {
        assert!(
            n_init_size == 0 || n_init_size as usize == SIZE,
            "CUtlMemoryFixed init size must be 0 or SIZE"
        );
        CUtlMemoryFixed {
            memory: vec![0u8; SIZE * std::mem::size_of::<T>()],
            _marker: PhantomData,
        }
    }

    /// `CUtlMemoryFixed(T* pMemory, int numElements)` — the original is
    /// `Assert(0)` (external attachment unsupported); panics likewise.
    pub fn new_external(_p_memory: *mut T, _num_elements: i32) -> Self {
        assert!(false, "CUtlMemoryFixed does not support external buffers");
        unreachable!()
    }

    /// `IsIdxValid(i)`: `0 <= i < SIZE`.
    pub fn is_idx_valid(&self, i: i32) -> bool {
        i >= 0 && (i as usize) < SIZE
    }
    #[allow(non_snake_case)]
    pub fn IsIdxValid(&self, i: i32) -> bool {
        self.is_idx_valid(i)
    }

    /// `Base()` const.
    pub fn base(&self) -> *const T {
        self.memory.as_ptr() as *const T
    }
    /// `Base()` mut.
    pub fn base_mut(&mut self) -> *mut T {
        self.memory.as_mut_ptr() as *mut T
    }
    #[allow(non_snake_case)]
    pub fn Base(&mut self) -> *mut T {
        self.base_mut()
    }

    /// `Element(i) const` / `operator[](i) const`.
    pub fn element(&self, i: i32) -> &T {
        assert!(self.is_idx_valid(i), "CUtlMemoryFixed index out of range");
        // SAFETY: index validated; buffer holds SIZE * sizeof(T) bytes.
        unsafe { &*(self.base().add(i as usize)) }
    }
    /// `Element(i)` mut / `operator[](i)`.
    pub fn element_mut(&mut self, i: i32) -> &mut T {
        assert!(self.is_idx_valid(i), "CUtlMemoryFixed index out of range");
        // SAFETY: as in element(); &mut self guarantees exclusive access.
        unsafe { &mut *(self.base_mut().add(i as usize)) }
    }
    #[allow(non_snake_case)]
    pub fn Element(&self, i: i32) -> &T {
        self.element(i)
    }

    /// `SetExternalBuffer(T*, int)` — `Assert(0)` in the original; panics.
    pub fn set_external_buffer(&mut self, _p_memory: *mut T, _num_elements: i32) {
        assert!(false, "CUtlMemoryFixed does not support external buffers");
    }

    /// `NumAllocated()` — always `SIZE`.
    pub fn num_allocated(&self) -> i32 {
        SIZE as i32
    }
    #[allow(non_snake_case)]
    pub fn NumAllocated(&self) -> i32 {
        self.num_allocated()
    }
    /// `Count()` — always `SIZE`.
    pub fn count(&self) -> i32 {
        SIZE as i32
    }
    #[allow(non_snake_case)]
    pub fn Count(&self) -> i32 {
        self.count()
    }

    /// `Grow(num = 1)` — `Assert(0)` in the original; panics.
    pub fn grow(&mut self, _num: i32) {
        assert!(false, "CUtlMemoryFixed cannot grow");
    }
    pub fn grow_one(&mut self) {
        self.grow(1)
    }

    /// `EnsureCapacity(num)` — asserts `num <= SIZE`, otherwise no-op.
    pub fn ensure_capacity(&mut self, num: i32) {
        assert!(
            num <= SIZE as i32,
            "CUtlMemoryFixed capacity exceeds SIZE"
        );
    }
    #[allow(non_snake_case)]
    pub fn EnsureCapacity(&mut self, num: i32) {
        self.ensure_capacity(num)
    }

    /// `Purge()` — no-op in the original (fixed storage never freed).
    pub fn purge(&mut self) {}
    #[allow(non_snake_case)]
    pub fn Purge(&mut self) {
        self.purge()
    }

    /// `Purge(numElements, bRealloc)` — NOT IMPLEMENTED in the original
    /// (`Assert(0)`); panics likewise.
    pub fn purge_elements(&mut self, _num_elements: i32, _b_realloc: bool) {
        assert!(false, "CUtlMemoryFixed::Purge(num) is not implemented");
    }

    /// `IsExternallyAllocated()` — always `false`.
    pub fn is_externally_allocated(&self) -> bool {
        false
    }

    /// `SetGrowSize(size)` — no-op in the original.
    pub fn set_grow_size(&mut self, _size: i32) {}
    #[allow(non_snake_case)]
    pub fn SetGrowSize(&mut self, size: i32) {
        self.set_grow_size(size)
    }
}

impl<T, const SIZE: usize> Default for CUtlMemoryFixed<T, SIZE> {
    fn default() -> Self {
        Self::new(0, 0)
    }
}

impl<T, const SIZE: usize> Index<i32> for CUtlMemoryFixed<T, SIZE> {
    type Output = T;
    fn index(&self, i: i32) -> &T {
        self.element(i)
    }
}
impl<T, const SIZE: usize> IndexMut<i32> for CUtlMemoryFixed<T, SIZE> {
    fn index_mut(&mut self, i: i32) -> &mut T {
        self.element_mut(i)
    }
}
impl<T, const SIZE: usize> Index<usize> for CUtlMemoryFixed<T, SIZE> {
    type Output = T;
    fn index(&self, i: usize) -> &T {
        self.element(i as i32)
    }
}
impl<T, const SIZE: usize> IndexMut<usize> for CUtlMemoryFixed<T, SIZE> {
    fn index_mut(&mut self, i: usize) -> &mut T {
        self.element_mut(i as i32)
    }
}

// ===========================================================================
// Tests
// ===========================================================================

#[cfg(test)]
mod tests {
    use super::*;

    // -- UtlMemory_CalcNewAllocationCount -----------------------------------

    #[test]
    fn calc_fixed_grow_size_rounds_up() {
        // ((1 + ((new-1)/grow)) * grow)
        assert_eq!(utl_memory_calc_new_allocation_count(0, 10, 1, 4), 10);
        assert_eq!(utl_memory_calc_new_allocation_count(0, 10, 10, 4), 10);
        assert_eq!(utl_memory_calc_new_allocation_count(0, 10, 11, 4), 20);
        assert_eq!(utl_memory_calc_new_allocation_count(0, 10, 25, 4), 30);
        // Existing allocation count is ignored on this path.
        assert_eq!(utl_memory_calc_new_allocation_count(999, 10, 25, 4), 30);
        assert_eq!(UtlMemory_CalcNewAllocationCount(0, 10, 25, 4), 30);
    }

    #[test]
    fn calc_zero_grow_from_zero_cache_line() {
        // (31 + 4) / 4 = 8 elements minimum.
        assert_eq!(utl_memory_calc_new_allocation_count(0, 0, 1, 4), 8);
        assert_eq!(utl_memory_calc_new_allocation_count(0, 0, 8, 4), 8);
        // (31 + 32) / 32 = 1.
        assert_eq!(utl_memory_calc_new_allocation_count(0, 0, 1, 32), 1);
    }

    #[test]
    fn calc_zero_grow_doubles() {
        assert_eq!(utl_memory_calc_new_allocation_count(8, 0, 9, 4), 16);
        assert_eq!(utl_memory_calc_new_allocation_count(8, 0, 100, 4), 128);
        assert_eq!(utl_memory_calc_new_allocation_count(128, 0, 129, 4), 256);
        // Already big enough: unchanged.
        assert_eq!(utl_memory_calc_new_allocation_count(128, 0, 128, 4), 128);
    }

    #[test]
    fn calc_zero_grow_step_capped_at_256mib() {
        // bytes_item = 1 -> max step 256 MiB = 268435456 elements.
        // 300_000_000 + 268_435_456 = 568_435_456 < 600_000_000
        // + 268_435_456 again = 836_870_912.
        assert_eq!(
            utl_memory_calc_new_allocation_count(300_000_000, 0, 600_000_000, 1),
            836_870_912
        );
    }

    #[test]
    fn calc_bad_bytes_item_fallback() {
        // nBytesItem <= 0 with alloc == 0 -> 256 (original AssertMsg1 path).
        assert_eq!(utl_memory_calc_new_allocation_count(0, 0, 10, 0), 256);
        assert_eq!(utl_memory_calc_new_allocation_count(0, 0, 10, -3), 256);
    }

    // -- CUtlMemoryBase: construction / queries -----------------------------

    #[test]
    fn base_init_allocation() {
        let m = CUtlMemoryBase::new(4, 0, 5);
        assert_eq!(m.num_allocated(), 5);
        assert_eq!(m.count(), 5);
        assert_eq!(m.cub_allocated(), 20);
        assert_eq!(m.size_of_element(), 4);
        assert_eq!(m.grow_size(), 0);
        assert!(!m.base_ptr_const().is_null());
        assert_eq!(m.owned_bytes().unwrap().len(), 20);
        assert!(m.is_idx_valid(0) && m.is_idx_valid(4));
        assert!(!m.is_idx_valid(5) && !m.is_idx_valid(-1));
    }

    #[test]
    fn base_zero_init_is_null() {
        let m = CUtlMemoryBase::new(4, 0, 0);
        assert_eq!(m.num_allocated(), 0);
        assert!(m.base_ptr_const().is_null());
    }

    #[test]
    #[should_panic]
    fn base_zero_element_size_panics() {
        let _ = CUtlMemoryBase::new(0, 0, 0);
    }

    #[test]
    #[should_panic]
    fn base_negative_grow_size_ctor_panics() {
        let _ = CUtlMemoryBase::new(4, -1, 0);
    }

    // -- Grow / EnsureCapacity ----------------------------------------------

    #[test]
    fn base_grow_doubling() {
        let mut m = CUtlMemoryBase::new(4, 0, 0);
        m.grow(1);
        assert_eq!(m.num_allocated(), 8); // cache-line minimum
        m.grow(1); // request 9
        assert_eq!(m.num_allocated(), 16);
        m.grow(100); // request 116 -> 128
        assert_eq!(m.num_allocated(), 128);
        assert_eq!(m.cub_allocated(), 512);
        assert_eq!(m.owned_bytes().unwrap().len(), 512);
    }

    #[test]
    fn base_grow_fixed_step() {
        let mut m = CUtlMemoryBase::new(4, 10, 0);
        m.grow(1);
        assert_eq!(m.num_allocated(), 10);
        m.grow(1); // request 11 -> 20
        assert_eq!(m.num_allocated(), 20);
        m.grow(25); // request 45 -> 50
        assert_eq!(m.num_allocated(), 50);
    }

    #[test]
    fn base_grow_preserves_bytes() {
        let mut m = CUtlMemoryBase::new(1, 0, 4);
        m.owned_bytes_mut()[0] = 0xAB;
        m.owned_bytes_mut()[3] = 0xCD;
        m.grow(100);
        let b = m.owned_bytes().unwrap();
        assert_eq!(b[0], 0xAB);
        assert_eq!(b[3], 0xCD);
    }

    #[test]
    fn base_ensure_capacity_exact() {
        let mut m = CUtlMemoryBase::new(4, 0, 0);
        m.ensure_capacity(7);
        assert_eq!(m.num_allocated(), 7); // exact, no grow rounding
        assert_eq!(m.owned_bytes().unwrap().len(), 28);
        m.ensure_capacity(3); // already enough: no-op
        assert_eq!(m.num_allocated(), 7);
        m.ensure_capacity(7);
        assert_eq!(m.num_allocated(), 7);
    }

    #[test]
    #[should_panic]
    fn base_grow_nonpositive_panics() {
        let mut m = CUtlMemoryBase::new(4, 0, 0);
        m.grow(0);
    }

    // -- Purge ---------------------------------------------------------------

    #[test]
    fn base_purge_full() {
        let mut m = CUtlMemoryBase::new(4, 0, 8);
        m.purge();
        assert_eq!(m.num_allocated(), 0);
        assert!(m.base_ptr_const().is_null());
        m.purge(); // idempotent on empty owned
        assert_eq!(m.num_allocated(), 0);
    }

    #[test]
    fn base_purge_elements_realloc() {
        let mut m = CUtlMemoryBase::new(1, 0, 8);
        m.owned_bytes_mut()[7] = 0xEE;
        m.purge_elements(3, true);
        assert_eq!(m.num_allocated(), 3);
        assert_eq!(m.owned_bytes().unwrap().len(), 3);
        m.purge_elements(3, true); // same count: no-op
        assert_eq!(m.num_allocated(), 3);
        m.purge_elements(0, true); // -> full purge
        assert_eq!(m.num_allocated(), 0);
        assert!(m.base_ptr_const().is_null());
    }

    #[test]
    fn base_purge_elements_no_realloc_keeps_bytes() {
        let mut m = CUtlMemoryBase::new(1, 0, 8);
        m.owned_bytes_mut()[5] = 0x77;
        m.purge_elements(2, false);
        assert_eq!(m.num_allocated(), 2);
        // Physical buffer untouched (original skips realloc).
        assert_eq!(m.owned_bytes().unwrap().len(), 8);
        assert_eq!(m.owned_bytes().unwrap()[5], 0x77);
    }

    #[test]
    #[should_panic]
    fn base_purge_beyond_count_panics() {
        let mut m = CUtlMemoryBase::new(4, 0, 2);
        m.purge_elements(3, true);
    }

    #[test]
    #[should_panic]
    fn base_purge_negative_panics() {
        let mut m = CUtlMemoryBase::new(4, 0, 2);
        m.purge_elements(-1, true);
    }

    // -- External buffers ----------------------------------------------------

    #[test]
    #[allow(unused_assignments)]
    fn base_external_mut_and_const_markers() {
        let mut buf = [1u8, 2, 3, 4, 5, 6, 7, 8];
        let m = unsafe {
            CUtlMemoryBase::new_external(4, buf.as_mut_ptr(), 2)
        };
        assert!(m.is_externally_allocated());
        assert!(!m.is_read_only());
        assert_eq!(m.num_allocated(), 2);
        assert_eq!(m.cub_allocated(), 8);
        assert_eq!(m.base_ptr_const(), buf.as_ptr());

        let cm = unsafe { CUtlMemoryBase::new_external_const(4, buf.as_ptr(), 2) };
        assert!(cm.is_externally_allocated());
        assert!(cm.is_read_only());
        assert_eq!(cm.grow_size(), EXTERNAL_CONST_BUFFER_MARKER);

        // Purge on external: silent no-op, count/pointer preserved.
        let mut m2 = unsafe { CUtlMemoryBase::new_external(4, buf.as_mut_ptr(), 2) };
        m2.purge();
        assert_eq!(m2.num_allocated(), 2);
        assert_eq!(m2.base_ptr_const(), buf.as_ptr());
        m2.purge_elements(1, true); // external shrink also silent
        assert_eq!(m2.num_allocated(), 2);
        buf[0] = 9; // still attached to caller memory
        assert_eq!(unsafe { *m2.base_ptr_const() }, 9);
    }

    #[test]
    fn base_external_ensure_capacity_noop_when_enough() {
        let mut buf = [0u8; 8];
        let mut m = unsafe { CUtlMemoryBase::new_external(4, buf.as_mut_ptr(), 2) };
        m.ensure_capacity(2); // early return precedes the external assert
        assert_eq!(m.num_allocated(), 2);
    }

    #[test]
    #[should_panic]
    fn base_external_grow_panics() {
        let mut buf = [0u8; 8];
        let mut m = unsafe { CUtlMemoryBase::new_external(4, buf.as_mut_ptr(), 2) };
        m.grow(1);
    }

    #[test]
    #[should_panic]
    fn base_external_ensure_capacity_grow_panics() {
        let mut buf = [0u8; 8];
        let mut m = unsafe { CUtlMemoryBase::new_external(4, buf.as_mut_ptr(), 2) };
        m.ensure_capacity(3);
    }

    #[test]
    #[should_panic]
    fn base_set_grow_size_external_panics() {
        let mut buf = [0u8; 8];
        let mut m = unsafe { CUtlMemoryBase::new_external(4, buf.as_mut_ptr(), 2) };
        m.set_grow_size(16);
    }

    #[test]
    fn base_convert_to_growable_copies() {
        let src = [10u8, 20, 30, 40];
        let mut m = unsafe { CUtlMemoryBase::new_external_const(1, src.as_ptr(), 4) };
        m.convert_to_growable_memory(0);
        assert!(!m.is_externally_allocated());
        assert!(!m.is_read_only());
        assert_eq!(m.num_allocated(), 4);
        assert_eq!(m.owned_bytes().unwrap(), &src[..]);
        m.grow(1); // now growable: request 5 -> cache-line calc from 4 -> 8
        assert_eq!(m.num_allocated(), 8);
        assert_eq!(&m.owned_bytes().unwrap()[..4], &src[..]);

        // No-op on already-owned memory.
        let mut owned = CUtlMemoryBase::new(1, 5, 2);
        owned.convert_to_growable_memory(9);
        assert_eq!(owned.grow_size(), 5);
        assert_eq!(owned.num_allocated(), 2);
    }

    #[test]
    fn base_set_external_buffer_replaces_owned() {
        let mut m = CUtlMemoryBase::new(1, 0, 4);
        assert!(m.owned_bytes().is_some());
        let mut buf = [5u8, 6, 7];
        unsafe { m.set_external_buffer(buf.as_mut_ptr(), 3) };
        assert!(m.is_externally_allocated());
        assert!(!m.is_read_only());
        assert_eq!(m.num_allocated(), 3);
        assert!(m.owned_bytes().is_none());

        unsafe { m.set_external_buffer_const(buf.as_ptr(), 3) };
        assert!(m.is_read_only());
        assert_eq!(m.grow_size(), EXTERNAL_CONST_BUFFER_MARKER);
    }

    // -- Swap / Detach / SetGrowSize ----------------------------------------

    #[test]
    fn base_swap_exchanges_state() {
        let mut a = CUtlMemoryBase::new(4, 10, 2);
        let mut b = CUtlMemoryBase::new(4, 0, 5);
        a.owned_bytes_mut()[0] = 0x11;
        b.owned_bytes_mut()[0] = 0x22;
        a.swap(&mut b);
        assert_eq!(a.num_allocated(), 5);
        assert_eq!(a.grow_size(), 0);
        assert_eq!(a.owned_bytes().unwrap()[0], 0x22);
        assert_eq!(b.num_allocated(), 2);
        assert_eq!(b.grow_size(), 10);
        assert_eq!(b.owned_bytes().unwrap()[0], 0x11);
    }

    #[test]
    #[should_panic]
    fn base_swap_mismatched_element_size_panics() {
        let mut a = CUtlMemoryBase::new(4, 0, 1);
        let mut b = CUtlMemoryBase::new(8, 0, 1);
        a.swap(&mut b);
    }

    #[test]
    fn base_detach_owned_and_external() {
        let mut m = CUtlMemoryBase::new(1, 0, 4);
        m.owned_bytes_mut()[2] = 0x5A;
        let p = m.detach();
        assert_eq!(m.num_allocated(), 0);
        assert!(m.base_ptr_const().is_null());
        assert_eq!(unsafe { *p.add(2) }, 0x5A);
        // `p` intentionally leaked here (test-local); see detach() docs.

        let mut buf = [1u8, 2, 3, 4];
        let mut e = unsafe { CUtlMemoryBase::new_external(1, buf.as_mut_ptr(), 4) };
        assert_eq!(e.detach(), buf.as_mut_ptr());
        assert_eq!(e.num_allocated(), 0);
    }

    #[test]
    fn base_set_grow_size_affects_grow() {
        let mut m = CUtlMemoryBase::new(4, 0, 0);
        m.set_grow_size(10);
        assert_eq!(m.grow_size(), 10);
        m.grow(1);
        assert_eq!(m.num_allocated(), 10);
    }

    // -- CUtlMemory<T> --------------------------------------------------------

    #[test]
    fn typed_new_element_and_index_access() {
        let mut m: CUtlMemory<i32> = CUtlMemory::new(0, 4);
        assert_eq!(m.num_allocated(), 4);
        assert_eq!(m.cub_allocated(), 16);
        for i in 0..4 {
            *m.element_mut(i) = i * 10;
        }
        assert_eq!(*m.element(2), 20);
        assert_eq!(m[3], 30);
        m[0] = -1;
        assert_eq!(*m.element(0), -1);
        assert!(m.is_idx_valid(3));
        assert!(!m.is_idx_valid(4));
        assert!(!m.is_idx_valid(-1));
        assert_eq!(m.count(), 4);
        assert!(!m.is_externally_allocated() && !m.is_read_only());
    }

    #[test]
    #[should_panic]
    fn typed_element_out_of_range_panics() {
        let m: CUtlMemory<i32> = CUtlMemory::new(0, 2);
        let _ = m.element(2);
    }

    #[test]
    fn typed_grow_preserves_values() {
        let mut m: CUtlMemory<u32> = CUtlMemory::new(0, 0);
        m.grow_one(); // 8 cache-line elements for u32 too: (31+4)/4
        assert_eq!(m.num_allocated(), 8);
        for i in 0..8i32 {
            m[i] = (i * i) as u32;
        }
        m.grow(100);
        assert_eq!(m.num_allocated(), 128);
        assert_eq!(m[7], 49u32);
        m.ensure_capacity(200);
        assert_eq!(m.num_allocated(), 200);
        m.purge_elements(4, true);
        assert_eq!(m.num_allocated(), 4);
        assert_eq!(m[3], 9u32);
        m.purge();
        assert_eq!(m.num_allocated(), 0);
        assert!(m.base().is_null());
    }

    #[test]
    fn typed_external_mut_and_const() {
        let mut backing = [100u32, 200, 300];
        let mut m = unsafe { CUtlMemory::new_external(backing.as_mut_ptr(), 3) };
        assert!(m.is_externally_allocated() && !m.is_read_only());
        assert_eq!(m.element(1), &200);
        m[2] = 333u32;
        assert_eq!(backing[2], 333);
        assert_eq!(m.base(), backing.as_ptr() as *const u32);
        // SAFETY of the raw base write is the caller's; mirror C++ Base().
        unsafe { *m.base_mut() = 111 };
        assert_eq!(backing[0], 111);

        let cm = unsafe { CUtlMemory::new_external_const(backing.as_ptr(), 3) };
        assert!(cm.is_read_only());
        assert_eq!(cm[1], 200u32); // const access fine
    }

    #[test]
    #[should_panic]
    fn typed_readonly_element_mut_panics() {
        let backing = [1u32, 2, 3];
        let mut cm = unsafe { CUtlMemory::new_external_const(backing.as_ptr(), 3) };
        cm.element_mut(0);
    }

    #[test]
    fn typed_convert_detach_swap() {
        let mut src = [7u16, 8, 9];
        let mut m = unsafe { CUtlMemory::new_external_const(src.as_ptr(), 3) };
        m.convert_to_growable_memory(0);
        assert!(!m.is_externally_allocated());
        assert_eq!(m[2], 9u16);
        m.grow(1);
        assert!(m.num_allocated() >= 4);
        assert_eq!(m[0], 7u16);

        let mut a: CUtlMemory<u16> = CUtlMemory::new(0, 2);
        let mut b: CUtlMemory<u16> = CUtlMemory::new(0, 5);
        a[0] = 42u16;
        a.swap(&mut b);
        assert_eq!(a.num_allocated(), 5);
        assert_eq!(b[0], 42u16);

        unsafe { a.set_external_buffer(src.as_mut_ptr(), 3) };
        assert_eq!(a.detach() as *mut u16, src.as_mut_ptr());
        assert_eq!(a.num_allocated(), 0);
    }

    #[test]
    fn typed_set_external_buffer_const_overload() {
        let src = [3u8, 4];
        let mut m: CUtlMemory<u8> = CUtlMemory::new(0, 8);
        unsafe { m.set_external_buffer_const(src.as_ptr(), 2) };
        assert!(m.is_read_only());
        assert_eq!(m[1], 4u8);
        m.purge(); // external: silent no-op
        assert_eq!(m.num_allocated(), 2);
    }

    // -- CUtlMemoryFixed<T, SIZE> ---------------------------------------------

    #[test]
    fn fixed_basic_access_and_size() {
        let mut f: CUtlMemoryFixed<i32, 4> = CUtlMemoryFixed::new(0, 0);
        assert_eq!(f.num_allocated(), 4);
        assert_eq!(f.count(), 4);
        assert!(!f.is_externally_allocated());
        assert!(f.is_idx_valid(3));
        assert!(!f.is_idx_valid(4) && !f.is_idx_valid(-1));
        for i in 0..4 {
            *f.element_mut(i) = i + 1;
        }
        assert_eq!(f[2], 3);
        f[0] = -5;
        assert_eq!(*f.element(0), -5);
        assert!(!f.base().is_null());

        // nInitSize == SIZE also accepted.
        let _g: CUtlMemoryFixed<i32, 4> = CUtlMemoryFixed::new(7, 4);
        f.set_grow_size(123); // no-op, must not panic
        f.purge(); // no-op, must not panic
        assert_eq!(f[0], -5);
        f.ensure_capacity(4); // <= SIZE: ok
        f.ensure_capacity(0);
    }

    #[test]
    #[should_panic]
    fn fixed_bad_init_size_panics() {
        let _f: CUtlMemoryFixed<i32, 4> = CUtlMemoryFixed::new(0, 3);
    }

    #[test]
    #[should_panic]
    fn fixed_grow_panics() {
        let mut f: CUtlMemoryFixed<i32, 4> = CUtlMemoryFixed::new(0, 0);
        f.grow(1);
    }

    #[test]
    #[should_panic]
    fn fixed_ensure_capacity_beyond_size_panics() {
        let mut f: CUtlMemoryFixed<i32, 4> = CUtlMemoryFixed::new(0, 0);
        f.ensure_capacity(5);
    }

    #[test]
    #[should_panic]
    fn fixed_purge_elements_panics() {
        let mut f: CUtlMemoryFixed<i32, 4> = CUtlMemoryFixed::new(0, 0);
        f.purge_elements(2, true);
    }

    #[test]
    #[should_panic]
    fn fixed_set_external_buffer_panics() {
        let mut f: CUtlMemoryFixed<i32, 4> = CUtlMemoryFixed::new(0, 0);
        let mut x = 1i32;
        f.set_external_buffer(&mut x, 1);
    }

    #[test]
    #[should_panic]
    fn fixed_new_external_panics() {
        let mut x = 1i32;
        let _f: CUtlMemoryFixed<i32, 4> = CUtlMemoryFixed::new_external(&mut x, 1);
    }

    #[test]
    fn markers_and_swap_helper() {
        assert_eq!(EXTERNAL_BUFFER_MARKER, -1);
        assert_eq!(EXTERNAL_CONST_BUFFER_MARKER, -2);
        assert_eq!(CUtlMemoryBase::EXTERNAL_BUFFER_MARKER, -1);
        assert_eq!(CUtlMemoryBase::EXTERNAL_CONST_BUFFER_MARKER, -2);
        let (mut a, mut b) = (1i32, 2i32);
        utl_swap(&mut a, &mut b);
        assert_eq!((a, b), (2, 1));
    }

    // Test-only helper mirroring direct m_pMemory byte writes in C++ tests.
    trait OwnedBytesMut {
        fn owned_bytes_mut(&mut self) -> &mut [u8];
    }
    impl OwnedBytesMut for CUtlMemoryBase {
        fn owned_bytes_mut(&mut self) -> &mut [u8] {
            match &mut self.storage {
                Storage::Owned(v) => v.as_mut_slice(),
                _ => panic!("not owned storage"),
            }
        }
    }
}
