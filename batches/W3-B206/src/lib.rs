//! Port of Valve `bitstring.h` / `bitstring.cpp` (miniutl) — arbitrary
//! length bit string.  Batch W3-B206, zero dependencies.
//!
//! Mapping C++ -> Rust (see SUMMARY.md for the full table):
//! - `CBitStringT<BASE_OPS>`  -> `CBitStringT<B: CBitStringBaseOps>`; the
//!   C++ ctor requirements on BASE_OPS become trait fns
//!   `zeroed_default` / `with_num_bits_ctor`.
//! - `CVariableBitStringBase` -> same name, keeps the single-int inline
//!   storage (`m_iBitStringStorage`) vs heap `m_pInt` duality exactly.
//! - `CFixedBitStringBase<N>` -> same name with `const NUM_BITS: i32`;
//!   storage is a `Vec<i32>` (const-generic array-length expressions are
//!   not stable), length `NUM_INTS` as in C++.
//! - `CBitString` / `CFixedBitString<N>` -> type aliases.
//! - Pointer out-params stay out-params: `and(&self, other, out: &mut Self)`
//!   etc.  Bitwise operators are NOT overloaded, exactly as in C++.
//!
//! `Assert(...)` -> `assert!(...)` (panics in every profile): bit-index
//! and operand-size contracts are enforced; out-of-range indexing that
//! was UB in C++ panics instead.
//!
//! Local dep stubs (marked DEP-LOCAL below, dedup against the central
//! `utlbuffer` / validator types when those land): `CUtlBuffer`,
//! `CValidator`.

use std::cell::UnsafeCell;
use std::io::Write;
use std::ops::{Deref, DerefMut};

// ---------------------------------------------------------------------------
// Constants (bitstring.h: LOG2_BITS_PER_INT / BITS_PER_INT)
// ---------------------------------------------------------------------------

pub const LOG2_BITS_PER_INT: i32 = 5;
pub const BITS_PER_INT: i32 = 32;

/// `g_BitStringEndMasks[]` (bitstring.cpp): mask of the *unused* high bits
/// of the last int, indexed by `numBits % 32`.  Entry `n` (1..=31) is
/// `0xFFFFFFFF << n`; entry 0 is 0.
pub const G_BIT_STRING_END_MASKS: [u32; 32] = [
    0x0000_0000, 0xFFFF_FFFE, 0xFFFF_FFFC, 0xFFFF_FFF8, 0xFFFF_FFF0, 0xFFFF_FFE0, 0xFFFF_FFC0,
    0xFFFF_FF80, 0xFFFF_FF00, 0xFFFF_FE00, 0xFFFF_FC00, 0xFFFF_F800, 0xFFFF_F000, 0xFFFF_E000,
    0xFFFF_C000, 0xFFFF_8000, 0xFFFF_0000, 0xFFFE_0000, 0xFFFC_0000, 0xFFF8_0000, 0xFFF0_0000,
    0xFFE0_0000, 0xFFC0_0000, 0xFF80_0000, 0xFF00_0000, 0xFE00_0000, 0xFC00_0000, 0xF800_0000,
    0xF000_0000, 0xE000_0000, 0xC000_0000, 0x8000_0000,
];

/// `GetEndMask(numBits)` = `g_BitStringEndMasks[numBits % BITS_PER_INT]`.
pub fn get_end_mask(num_bits: i32) -> u32 {
    assert!(num_bits >= 0, "Assert(numBits >= 0) in GetEndMask");
    G_BIT_STRING_END_MASKS[(num_bits % BITS_PER_INT) as usize]
}

/// `CalcNumIntsForBits(numBits)` = `(numBits + 31) / 32` (C++ truncating
/// division; Rust `/` on i32 truncates toward zero too).
pub fn calc_num_ints_for_bits(num_bits: i32) -> i32 {
    (num_bits + (BITS_PER_INT - 1)) / BITS_PER_INT
}

/// Macro `BitString_Bit(bitNum)` = `1 << (bitNum & 31)`.  Bits are built
/// in u32 and reinterpreted as i32, so bit 31 yields the `INT_MIN` bit
/// pattern instead of Rust's debug overflow panic on `1i32 << 31` (the
/// C++ shift there is UB but in practice produces that pattern).
pub fn bit_string_bit(bit_num: i32) -> i32 {
    (1u32 << ((bit_num & (BITS_PER_INT - 1)) as u32)) as i32
}

/// Macro `BitString_Int(bitNum)` = `bitNum >> LOG2_BITS_PER_INT`.
pub fn bit_string_int(bit_num: i32) -> i32 {
    bit_num >> LOG2_BITS_PER_INT
}

// ---------------------------------------------------------------------------
// DEP-LOCAL (dedup): minimal stand-in for Valve CUtlBuffer (utlbuffer.h).
// Only the surface bitstring.cpp uses: EnsureCapacity / TellPut / PutInt /
// GetInt, over a byte vec, little-endian (binary CUtlBuffer writes the
// native int; x86/x64 native order is LE).  Replace with the central type
// at dedup time; signatures of save/load below take this type by name.
// ---------------------------------------------------------------------------

pub struct CUtlBuffer {
    data: Vec<u8>,
    put_pos: usize,
    get_pos: usize,
}

impl CUtlBuffer {
    pub fn new() -> Self {
        Self {
            data: Vec::new(),
            put_pos: 0,
            get_pos: 0,
        }
    }

    /// `EnsureCapacity(n)` — grow allocation so `n` bytes fit (reserve
    /// only; logical length unchanged, as with the real buffer).
    pub fn ensure_capacity(&mut self, capacity: i32) {
        assert!(capacity >= 0, "Assert(capacity >= 0) in EnsureCapacity");
        let capacity = capacity as usize;
        if capacity > self.data.capacity() {
            self.data.reserve(capacity - self.data.len());
        }
    }

    /// `TellPut()` — current put cursor.
    pub fn tell_put(&self) -> i32 {
        self.put_pos as i32
    }

    /// `TellGet()` — current get cursor.
    pub fn tell_get(&self) -> i32 {
        self.get_pos as i32
    }

    /// `PutInt(v)` — write one int at the put cursor, advance by 4.
    pub fn put_int(&mut self, value: i32) {
        let bytes = value.to_le_bytes();
        let start = self.put_pos;
        if start + 4 > self.data.len() {
            self.data.resize(start + 4, 0);
        }
        self.data[start..start + 4].copy_from_slice(&bytes);
        self.put_pos += 4;
    }

    /// `GetInt()` — read one int at the get cursor, advance by 4.
    /// Panics if fewer than 4 bytes remain (C++ reads out of bounds).
    pub fn get_int(&mut self) -> i32 {
        assert!(
            self.get_pos + 4 <= self.data.len(),
            "CUtlBuffer::GetInt past end of buffer"
        );
        let mut bytes = [0u8; 4];
        bytes.copy_from_slice(&self.data[self.get_pos..self.get_pos + 4]);
        self.get_pos += 4;
        i32::from_le_bytes(bytes)
    }

    /// Bytes written so far (local-stub helper for tests/inspection).
    pub fn len(&self) -> usize {
        self.data.len()
    }

    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.data
    }
}

impl Default for CUtlBuffer {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------
// DEP-LOCAL (dedup): minimal stand-in for Valve CValidator, used only by
// `CVariableBitStringBase::validate` under DBGFLAG_VALIDATE in C++.
// ---------------------------------------------------------------------------

pub struct CValidator {
    stack: Vec<(String, usize, String)>,
    claimed: Vec<usize>,
}

impl CValidator {
    pub fn new() -> Self {
        Self {
            stack: Vec::new(),
            claimed: Vec::new(),
        }
    }

    pub fn push(&mut self, name: &str, ptr: *const core::ffi::c_void, pch_name: &str) {
        self.stack
            .push((name.to_string(), ptr as usize, pch_name.to_string()));
    }

    pub fn claim_memory(&mut self, ptr: *const core::ffi::c_void) {
        self.claimed.push(ptr as usize);
    }

    pub fn pop(&mut self) {
        assert!(!self.stack.is_empty(), "CValidator::Pop on empty stack");
        self.stack.pop();
    }

    pub fn depth(&self) -> usize {
        self.stack.len()
    }

    pub fn claimed_count(&self) -> usize {
        self.claimed.len()
    }
}

impl Default for CValidator {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------
// Free functions from bitstring.cpp.  `Msg(...)` (Xash console print) maps
// to stdout writes in DebugPrintBitStringBits.
// ---------------------------------------------------------------------------

/// Prints each bit (ints in order, LSB first within an int) as `0`/`1`,
/// then a newline — exactly the `Msg("%d", ...)` sequence of the C++.
pub fn debug_print_bit_string_bits(p_ints: &[i32], n_ints: i32) {
    let mut out = String::new();
    for i in 0..n_ints {
        for j in 0..BITS_PER_INT {
            out.push(if p_ints[i as usize] & bit_string_bit(j) != 0 {
                '1'
            } else {
                '0'
            });
        }
    }
    out.push('\n');
    let stdout = std::io::stdout();
    let mut lock = stdout.lock();
    let _ = lock.write_all(out.as_bytes());
    let _ = lock.flush();
}

/// `SaveBitString(pInts, nInts, buf)`: EnsureCapacity(TellPut + 4*nInts),
/// then PutInt per int.
pub fn save_bit_string(p_ints: &[i32], n_ints: i32, buf: &mut CUtlBuffer) {
    buf.ensure_capacity(buf.tell_put() + 4 * n_ints);
    for i in 0..n_ints {
        buf.put_int(p_ints[i as usize]);
    }
}

/// `LoadBitString(pInts, nInts, buf)`: GetInt per int.
pub fn load_bit_string(p_ints: &mut [i32], n_ints: i32, buf: &mut CUtlBuffer) {
    for i in 0..n_ints {
        p_ints[i as usize] = buf.get_int();
    }
}

// ---------------------------------------------------------------------------
// Base-ops trait: the Rust form of the C++ template parameter BASE_OPS.
// C++ requires Size(), GetInts(), GetNumInts(), ValidateOperand() plus
// (implicitly) ctors; Resize/IsFixedSize/GetEndMask are used through the
// derived class the same way.  `clear/set_end_padding` are port-internal:
// they spell out the C++ `(const_cast<..>)->GetInts()[last] &= / |= ...`
// lines that mutate through a const pointer.
// ---------------------------------------------------------------------------

pub trait CBitStringBaseOps: Sized {
    /// C++ default ctor (`memset(this,0,...)` for variable; zeroing via
    /// template ClearAllBits for fixed).
    fn zeroed_default() -> Self;
    /// C++ ctor(int numBits) of the base (does not clear; the template
    /// ctor calls ClearAllBits right after).
    fn with_num_bits_ctor(num_bits: i32) -> Self;

    fn is_fixed_size(&self) -> bool;
    fn size(&self) -> i32;
    fn resize(&mut self, num_bits: i32);
    fn get_num_ints(&self) -> i32;
    fn get_ints(&self) -> &[i32];
    fn get_ints_mut(&mut self) -> &mut [i32];
    fn validate_operand(&self, operand: &Self);
    fn get_end_mask(&self) -> u32;
    /// `GetInts()[GetNumInts()-1] &= ~GetEndMask()` through a const ptr.
    fn clear_end_padding(&self);
    /// `GetInts()[GetNumInts()-1] |= GetEndMask()` through a const ptr.
    fn set_end_padding(&self);
}

// ---------------------------------------------------------------------------
// CVariableBitStringBase
//
// Storage duality preserved verbatim: m_numInts == 1 uses the inline
// m_iBitStringStorage, m_numInts > 1 uses the heap m_pInt, m_numInts == 0
// means "null" (GetInts() == NULL in C++; empty slice here).  The inner
// struct lives in an UnsafeCell so the const_cast padding mutations of
// IsAllClear/IsAllSet/... keep their `&self` signatures.
// ---------------------------------------------------------------------------

struct CVariableBitStringInner {
    m_num_bits: i32,
    m_num_ints: i32,
    m_i_bit_string_storage: i32,
    m_p_int: Option<Vec<i32>>,
}

impl CVariableBitStringInner {
    fn zeroed() -> Self {
        // CVariableBitStringBase() { memset(this, 0, sizeof(*this)); }
        Self {
            m_num_bits: 0,
            m_num_ints: 0,
            m_i_bit_string_storage: 0,
            m_p_int: None,
        }
    }

    fn get_ints(&self) -> &[i32] {
        if self.m_num_ints == 1 {
            std::slice::from_ref(&self.m_i_bit_string_storage)
        } else if self.m_num_ints > 1 {
            self.m_p_int.as_deref().unwrap_or(&[])
        } else {
            &[] // NULL in C++
        }
    }

    fn get_ints_mut(&mut self) -> &mut [i32] {
        if self.m_num_ints == 1 {
            std::slice::from_mut(&mut self.m_i_bit_string_storage)
        } else if self.m_num_ints > 1 {
            self.m_p_int.as_deref_mut().expect("invariant: m_pInt set when m_numInts > 1")
        } else {
            &mut []
        }
    }
}

pub struct CVariableBitStringBase {
    inner: UnsafeCell<CVariableBitStringInner>,
}

impl CVariableBitStringBase {
    /// CVariableBitStringBase() — all zero.
    pub fn new() -> Self {
        Self {
            inner: UnsafeCell::new(CVariableBitStringInner::zeroed()),
        }
    }

    /// CVariableBitStringBase(int numBits).  C++ asserts `numBits`
    /// (non-zero); negative values run into negative CalcNumInts /
    /// malloc(huge) UB there, so here any `numBits <= 0` panics.
    /// Storage is zero-filled (C++ mallocs uninitialized, but every
    /// caller immediately ClearAllBits/memsets — net effect identical).
    pub fn new_with_num_bits(num_bits: i32) -> Self {
        assert!(num_bits > 0, "Assert(numBits) in CVariableBitStringBase(int)");
        let mut this = Self::new();
        {
            let inner = this.inner.get_mut();
            inner.m_num_bits = num_bits;
            inner.m_num_ints = calc_num_ints_for_bits(num_bits);
            inner.m_p_int = None;
        }
        this.alloc_ints(this.inner().m_num_ints);
        this
    }

    fn inner(&self) -> &CVariableBitStringInner {
        unsafe { &*self.inner.get() }
    }

    /// Const-cast mutation path (padding masks in const methods).
    fn inner_ptr_mut(&self) -> &mut CVariableBitStringInner {
        unsafe { &mut *self.inner.get() }
    }

    pub fn is_fixed_size(&self) -> bool {
        false
    }

    pub fn size(&self) -> i32 {
        self.inner().m_num_bits
    }

    pub fn get_num_ints(&self) -> i32 {
        self.inner().m_num_ints
    }

    pub fn get_ints(&self) -> &[i32] {
        self.inner().get_ints()
    }

    pub fn get_ints_mut(&mut self) -> &mut [i32] {
        self.inner.get_mut().get_ints_mut()
    }

    pub fn get_end_mask(&self) -> u32 {
        crate::get_end_mask(self.size())
    }

    /// AllocInts(numInts) — Assert(!m_pInt); 0: nothing; 1: inline
    /// storage; >1: heap.
    fn alloc_ints(&mut self, num_ints: i32) {
        assert!(num_ints >= 0, "Assert(numInts >= 0) in AllocInts");
        let inner = self.inner.get_mut();
        assert!(inner.m_p_int.is_none(), "Assert(!m_pInt) in AllocInts");
        if num_ints == 0 {
            return;
        }
        if num_ints == 1 {
            inner.m_p_int = None; // use m_iBitStringStorage
            return;
        }
        inner.m_p_int = Some(vec![0; num_ints as usize]); // malloc in C++
    }

    /// ReallocInts(numInts) — transitions exactly as in bitstring.cpp.
    /// Does NOT update m_numInts (callers do), as in C++.
    fn realloc_ints(&mut self, num_ints: i32) {
        assert!(num_ints >= 0, "Assert(numInts >= 0) in ReallocInts");
        assert!(
            self.inner().m_num_ints >= 1,
            "Assert(GetInts()) in ReallocInts"
        );
        if num_ints == 0 {
            self.free_ints();
            return;
        }
        let inner = self.inner.get_mut();
        if inner.m_num_ints == 1 {
            // were using m_iBitStringStorage
            if num_ints != 1 {
                let mut heap = vec![0; num_ints as usize];
                heap[0] = inner.m_i_bit_string_storage;
                inner.m_p_int = Some(heap);
            }
            return;
        }
        if num_ints == 1 {
            inner.m_i_bit_string_storage = inner.m_p_int.as_ref().expect("invariant")[0];
            inner.m_p_int = None;
            return;
        }
        inner
            .m_p_int
            .as_mut()
            .expect("invariant")
            .resize(num_ints as usize, 0); // realloc in C++
    }

    /// FreeInts() — frees the heap array when m_numInts > 1; always
    /// nulls m_pInt (inline storage is left untouched, as in C++).
    fn free_ints(&mut self) {
        let inner = self.inner.get_mut();
        if inner.m_num_ints > 1 {
            inner.m_p_int = None; // free(m_pInt)
        }
        inner.m_p_int = None;
    }

    /// Resize(resizeNumBits) — logic ported line-by-line, including the
    /// quirks: the end mask is taken from the OLD size (m_numBits is
    /// updated last), newly added ints are zeroed from oldIntCount on,
    /// and shrinking to one int keeps the stale inline bits.
    pub fn resize(&mut self, resize_num_bits: i32) {
        assert!(resize_num_bits >= 0, "Assert(resizeNumBits >= 0) in Resize");

        let new_int_count = calc_num_ints_for_bits(resize_num_bits);
        if new_int_count != self.get_num_ints() {
            if self.inner().m_num_ints >= 1 {
                // GetInts() non-null (1 -> &storage, >1 -> heap)
                let old_int_count = self.inner().m_num_ints;
                self.realloc_ints(new_int_count);
                self.inner.get_mut().m_num_ints = new_int_count;

                if resize_num_bits >= self.size() {
                    // still the OLD size here; mask uses old end mask.
                    // new_int_count == 0 cannot occur in this branch
                    // (resize >= old size >= 1 implies new count >= 1).
                    if new_int_count > 0 {
                        let mask = self.get_end_mask() as i32;
                        let last = (new_int_count - 1) as usize;
                        self.get_ints_mut()[last] &= !mask;
                    }
                    if new_int_count > old_int_count {
                        let ints = self.get_ints_mut();
                        for slot in &mut ints[old_int_count as usize..] {
                            *slot = 0;
                        }
                    }
                }
            } else {
                self.alloc_ints(new_int_count);
                self.inner.get_mut().m_num_ints = new_int_count;
                for slot in self.get_ints_mut() {
                    *slot = 0;
                }
            }
        } else if resize_num_bits >= self.size() && self.inner().m_num_ints >= 1 {
            let mask = self.get_end_mask() as i32;
            let last = (self.get_num_ints() - 1) as usize;
            self.get_ints_mut()[last] &= !mask;
        }

        self.inner.get_mut().m_num_bits = resize_num_bits;
    }

    /// operator=(from): Resize(from.Size()) + memcpy.  (Rust has no
    /// assignment overload; `assign` is the operator= spelling.)
    pub fn assign(&mut self, from: &Self) {
        self.resize(from.size());
        if self.inner().m_num_ints >= 1 {
            let n = self.inner().m_num_ints as usize;
            let src: Vec<i32> = from.get_ints()[..n].to_vec();
            self.get_ints_mut()[..n].copy_from_slice(&src);
        }
    }

    /// ValidateOperand — Assert(Size() == operand.Size()).
    pub fn validate_operand(&self, operand: &Self) {
        assert_eq!(
            self.size(),
            operand.size(),
            "Assert(Size() == operand.Size()) in ValidateOperand"
        );
    }

    /// C++ const_cast padding ops, exposed for the template methods.
    pub fn clear_end_padding(&self) {
        let mask = self.get_end_mask() as i32;
        let inner = self.inner_ptr_mut();
        if inner.m_num_ints > 0 {
            let last = (inner.m_num_ints - 1) as usize;
            inner.get_ints_mut()[last] &= !mask;
        }
        // m_numInts == 0: C++ indexes [-1] (UB); here it is a no-op.
    }

    pub fn set_end_padding(&self) {
        let mask = self.get_end_mask() as i32;
        let inner = self.inner_ptr_mut();
        if inner.m_num_ints > 0 {
            let last = (inner.m_num_ints - 1) as usize;
            inner.get_ints_mut()[last] |= mask;
        }
    }

    /// `Validate` exists in C++ only under DBGFLAG_VALIDATE; mirrored
    /// with cfg(debug_assertions).
    #[cfg(debug_assertions)]
    pub fn validate(&self, validator: &mut CValidator, pch_name: &str) {
        validator.push(
            "CVariableBitStringBase",
            self as *const Self as *const core::ffi::c_void,
            pch_name,
        );
        let inner = self.inner();
        if inner.m_num_ints > 1 {
            if let Some(heap) = &inner.m_p_int {
                validator.claim_memory(heap.as_ptr() as *const core::ffi::c_void);
            }
        }
        validator.pop();
    }
}

impl Default for CVariableBitStringBase {
    fn default() -> Self {
        Self::new()
    }
}

/// Copy ctor: bit-for-bit the C++ one — empty source yields a zeroed
/// object; otherwise alloc + memcpy (inline storage for 1 int).
impl Clone for CVariableBitStringBase {
    fn clone(&self) -> Self {
        let from = self.inner();
        if from.m_num_ints != 0 {
            let mut out = Self::new();
            {
                let inner = out.inner.get_mut();
                inner.m_num_bits = from.m_num_bits;
                inner.m_num_ints = from.m_num_ints;
                inner.m_p_int = None;
            }
            out.alloc_ints(from.m_num_ints);
            if from.m_num_ints == 1 {
                out.inner.get_mut().m_i_bit_string_storage = from.m_i_bit_string_storage;
            } else {
                let src = from
                    .m_p_int
                    .as_ref()
                    .expect("invariant: m_pInt set when m_numInts > 1");
                out.inner.get_mut().m_p_int.as_mut().unwrap().copy_from_slice(src);
            }
            out
        } else {
            Self::new()
        }
    }
}

impl Drop for CVariableBitStringBase {
    fn drop(&mut self) {
        self.free_ints(); // ~CVariableBitStringBase
    }
}

impl CBitStringBaseOps for CVariableBitStringBase {
    fn zeroed_default() -> Self {
        Self::new()
    }

    fn with_num_bits_ctor(num_bits: i32) -> Self {
        Self::new_with_num_bits(num_bits)
    }

    fn is_fixed_size(&self) -> bool {
        Self::is_fixed_size(self)
    }

    fn size(&self) -> i32 {
        Self::size(self)
    }

    fn resize(&mut self, num_bits: i32) {
        Self::resize(self, num_bits)
    }

    fn get_num_ints(&self) -> i32 {
        Self::get_num_ints(self)
    }

    fn get_ints(&self) -> &[i32] {
        Self::get_ints(self)
    }

    fn get_ints_mut(&mut self) -> &mut [i32] {
        Self::get_ints_mut(self)
    }

    fn validate_operand(&self, operand: &Self) {
        Self::validate_operand(self, operand)
    }

    fn get_end_mask(&self) -> u32 {
        Self::get_end_mask(self)
    }

    fn clear_end_padding(&self) {
        Self::clear_end_padding(self)
    }

    fn set_end_padding(&self) {
        Self::set_end_padding(self)
    }
}

// ---------------------------------------------------------------------------
// CFixedBitStringBase<NUM_BITS>
//
// BitCountToEndMask_t<k>::MASK for k = 0..31 is exactly
// G_BIT_STRING_END_MASKS[k] (verified against the specializations in the
// header), so GetEndMask is the shared table lookup.  Storage is a Vec
// of NUM_INTS ints (C++: fixed array); UnsafeCell keeps the template's
// &self padding mutations signature-identical.
// ---------------------------------------------------------------------------

pub struct CFixedBitStringBase<const NUM_BITS: i32> {
    m_ints: UnsafeCell<Vec<i32>>,
}

impl<const NUM_BITS: i32> CFixedBitStringBase<NUM_BITS> {
    pub const NUM_INTS: i32 = (NUM_BITS + (BITS_PER_INT - 1)) / BITS_PER_INT;

    /// C++ default ctor body is empty (array uninitialized); the
    /// template ctor zero-fills via ClearAllBits.  Here storage starts
    /// zeroed — same observable state after construction.
    pub fn new() -> Self {
        assert!(NUM_BITS >= 0, "Assert(NUM_BITS >= 0) in CFixedBitStringBase");
        Self {
            m_ints: UnsafeCell::new(vec![0; Self::NUM_INTS as usize]),
        }
    }

    /// CFixedBitStringBase(int numBits) — Assert(numBits == NUM_BITS).
    pub fn new_with_num_bits(num_bits: i32) -> Self {
        assert_eq!(
            num_bits, NUM_BITS,
            "Assert(numBits == NUM_BITS) in CFixedBitStringBase(int)"
        );
        Self::new()
    }

    fn ints(&self) -> &[i32] {
        unsafe { &*self.m_ints.get() }
    }

    fn ints_ptr_mut(&self) -> &mut [i32] {
        unsafe { &mut *self.m_ints.get() }
    }

    pub fn is_fixed_size(&self) -> bool {
        true
    }

    pub fn size(&self) -> i32 {
        NUM_BITS
    }

    /// Resize — Assert(numBits == NUM_BITS), no-op (syntactic parity).
    pub fn resize(&mut self, num_bits: i32) {
        assert_eq!(
            num_bits, NUM_BITS,
            "Assert(numBits == NUM_BITS) in CFixedBitStringBase::Resize"
        );
    }

    pub fn get_num_ints(&self) -> i32 {
        Self::NUM_INTS
    }

    pub fn get_ints(&self) -> &[i32] {
        self.ints()
    }

    pub fn get_ints_mut(&mut self) -> &mut [i32] {
        self.m_ints.get_mut().as_mut_slice()
    }

    /// ValidateOperand — no-op (the compiler enforces it statically).
    pub fn validate_operand(&self, _operand: &Self) {}

    pub fn get_end_mask(&self) -> u32 {
        // BitCountToEndMask_t<NUM_BITS % 32>::MASK == table entry.
        crate::get_end_mask(NUM_BITS)
    }

    pub fn clear_end_padding(&self) {
        let mask = self.get_end_mask() as i32;
        let ints = self.ints_ptr_mut();
        if let Some(last) = ints.last_mut() {
            *last &= !mask;
        }
    }

    pub fn set_end_padding(&self) {
        let mask = self.get_end_mask() as i32;
        let ints = self.ints_ptr_mut();
        if let Some(last) = ints.last_mut() {
            *last |= mask;
        }
    }
}

impl<const NUM_BITS: i32> Default for CFixedBitStringBase<NUM_BITS> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const NUM_BITS: i32> Clone for CFixedBitStringBase<NUM_BITS> {
    fn clone(&self) -> Self {
        Self {
            m_ints: UnsafeCell::new(self.ints().to_vec()),
        }
    }
}

impl<const NUM_BITS: i32> CBitStringBaseOps for CFixedBitStringBase<NUM_BITS> {
    fn zeroed_default() -> Self {
        Self::new()
    }

    fn with_num_bits_ctor(num_bits: i32) -> Self {
        Self::new_with_num_bits(num_bits)
    }

    fn is_fixed_size(&self) -> bool {
        Self::is_fixed_size(self)
    }

    fn size(&self) -> i32 {
        Self::size(self)
    }

    fn resize(&mut self, num_bits: i32) {
        Self::resize(self, num_bits)
    }

    fn get_num_ints(&self) -> i32 {
        Self::get_num_ints(self)
    }

    fn get_ints(&self) -> &[i32] {
        Self::get_ints(self)
    }

    fn get_ints_mut(&mut self) -> &mut [i32] {
        Self::get_ints_mut(self)
    }

    fn validate_operand(&self, operand: &Self) {
        Self::validate_operand(self, operand)
    }

    fn get_end_mask(&self) -> u32 {
        Self::get_end_mask(self)
    }

    fn clear_end_padding(&self) {
        Self::clear_end_padding(self)
    }

    fn set_end_padding(&self) {
        Self::set_end_padding(self)
    }
}

// ---------------------------------------------------------------------------
// CBitStringT<BASE_OPS> — the operations.  Loops run in reverse exactly
// as in C++ (per-element independent, so order is unobservable, but kept
// for fidelity).  XOR deliberately does NOT ValidateOperand — the C++
// source omits it there (And/Or/Not/Copy do validate).
// ---------------------------------------------------------------------------

pub struct CBitStringT<B: CBitStringBaseOps> {
    base: B,
}

impl<B: CBitStringBaseOps> CBitStringT<B> {
    /// CBitStringT() — then ClearAllBits().
    pub fn new() -> Self {
        let mut this = Self {
            base: B::zeroed_default(),
        };
        this.clear_all_bits();
        this
    }

    /// CBitStringT(int numBits) — base ctor, then ClearAllBits().
    pub fn new_with_num_bits(num_bits: i32) -> Self {
        let mut this = Self {
            base: B::with_num_bits_ctor(num_bits),
        };
        this.clear_all_bits();
        this
    }

    pub fn base(&self) -> &B {
        &self.base
    }

    pub fn base_mut(&mut self) -> &mut B {
        &mut self.base
    }

    pub fn into_base(self) -> B {
        self.base
    }

    // -- base passthroughs (public inheritance in C++).  Note: variable
    //    base's GetEndMask is protected in C++; widened to pub here, as
    //    fixed base's already is ("for test code").

    pub fn is_fixed_size(&self) -> bool {
        self.base.is_fixed_size()
    }

    pub fn size(&self) -> i32 {
        self.base.size()
    }

    pub fn resize(&mut self, num_bits: i32) {
        self.base.resize(num_bits)
    }

    pub fn get_num_ints(&self) -> i32 {
        self.base.get_num_ints()
    }

    pub fn get_ints(&self) -> &[i32] {
        self.base.get_ints()
    }

    pub fn get_ints_mut(&mut self) -> &mut [i32] {
        self.base.get_ints_mut()
    }

    pub fn get_end_mask(&self) -> u32 {
        self.base.get_end_mask()
    }

    // -- bit access (Assert(0 <= bitNum < Size())) --

    pub fn get_bit(&self, bit_num: i32) -> bool {
        assert!(
            bit_num >= 0 && bit_num < self.base.size(),
            "Assert(bitNum in [0, Size())) in GetBit"
        );
        let p_int = &self.base.get_ints()[bit_string_int(bit_num) as usize];
        (*p_int & bit_string_bit(bit_num)) != 0
    }

    pub fn set_bit(&mut self, bit_num: i32) {
        assert!(
            bit_num >= 0 && bit_num < self.base.size(),
            "Assert(bitNum in [0, Size())) in SetBit"
        );
        let idx = bit_string_int(bit_num) as usize;
        self.base.get_ints_mut()[idx] |= bit_string_bit(bit_num);
    }

    pub fn clear_bit(&mut self, bit_num: i32) {
        assert!(
            bit_num >= 0 && bit_num < self.base.size(),
            "Assert(bitNum in [0, Size())) in ClearBit"
        );
        let idx = bit_string_int(bit_num) as usize;
        self.base.get_ints_mut()[idx] &= !bit_string_bit(bit_num);
    }

    // -- whole-string ops (out-param style, as in C++).  As in C++ the
    //    pointers may alias; in safe Rust `out: &mut Self` cannot alias
    //    `&self`/`&other` at the call site — borrow-rule divergence,
    //    in-place use must go through fresh locals or get_ints_mut. --

    /// `A & B -> out` (note: C++ header spells the arg `andStr`,
    /// the .cpp `addStr`; one operand either way).
    pub fn and(&self, and_str: &Self, out: &mut Self) {
        self.base.validate_operand(&and_str.base);
        self.base.validate_operand(&out.base);
        for i in (0..self.base.get_num_ints()).rev() {
            out.base.get_ints_mut()[i as usize] =
                self.base.get_ints()[i as usize] & and_str.base.get_ints()[i as usize];
        }
    }

    pub fn or(&self, or_str: &Self, out: &mut Self) {
        self.base.validate_operand(&or_str.base);
        self.base.validate_operand(&out.base);
        for i in (0..self.base.get_num_ints()).rev() {
            out.base.get_ints_mut()[i as usize] =
                self.base.get_ints()[i as usize] | or_str.base.get_ints()[i as usize];
        }
    }

    /// XOR — C++ omits ValidateOperand here; preserved.  A shorter
    /// operand panics on indexing (C++: OOB read UB); extra ints of a
    /// longer operand are ignored (loop bound is `this`).
    pub fn xor(&self, xor_str: &Self, out: &mut Self) {
        for i in (0..self.base.get_num_ints()).rev() {
            out.base.get_ints_mut()[i as usize] =
                self.base.get_ints()[i as usize] ^ xor_str.base.get_ints()[i as usize];
        }
    }

    /// `~this -> out` over ALL ints — padding bits become 1 (no mask).
    pub fn not(&self, out: &mut Self) {
        self.base.validate_operand(&out.base);
        for i in (0..self.base.get_num_ints()).rev() {
            out.base.get_ints_mut()[i as usize] = !self.base.get_ints()[i as usize];
        }
    }

    /// Copy into out (Assert(out != this)); only GetNumInts() ints are
    /// copied — a longer out keeps its tail, a shorter one panics.
    pub fn copy(&self, out: &mut Self) {
        self.base.validate_operand(&out.base);
        assert!(
            !std::ptr::eq(self as *const Self, out as *const Self),
            "Assert(out != this) in Copy"
        );
        let n = self.base.get_num_ints() as usize;
        out.base.get_ints_mut()[..n].copy_from_slice(&self.base.get_ints()[..n]);
    }

    /// All bits zero?  Side effect (const_cast in C++): padding bits of
    /// the last int are cleared first, persistently.  Empty (0 ints):
    /// C++ indexes [-1] (UB); here vacuously true.
    pub fn is_all_clear(&self) -> bool {
        self.base.clear_end_padding();
        for i in (0..self.base.get_num_ints()).rev() {
            if self.base.get_ints()[i as usize] != 0 {
                return false;
            }
        }
        true
    }

    /// All bits one?  Side effect: padding bits of the last int are
    /// SET first, persistently.  Empty: vacuously true (see above).
    pub fn is_all_set(&self) -> bool {
        self.base.set_end_padding();
        for i in (0..self.base.get_num_ints()).rev() {
            if self.base.get_ints()[i as usize] != !0 {
                return false;
            }
        }
        true
    }

    /// Sets all stored bits (padding included — memset 0xff over all
    /// ints); no-op when there is no storage (GetInts() == NULL).
    pub fn set_all_bits(&mut self) {
        for slot in self.base.get_ints_mut() {
            *slot = !0;
        }
    }

    pub fn clear_all_bits(&mut self) {
        for slot in self.base.get_ints_mut() {
            *slot = 0;
        }
    }

    pub fn debug_print_bits(&self) {
        self.base.clear_end_padding();
        crate::debug_print_bit_string_bits(self.base.get_ints(), self.base.get_num_ints());
    }

    pub fn save_bit_string(&self, buf: &mut CUtlBuffer) {
        self.base.clear_end_padding();
        crate::save_bit_string(self.base.get_ints(), self.base.get_num_ints(), buf);
    }

    pub fn load_bit_string(&mut self, buf: &mut CUtlBuffer) {
        self.base.clear_end_padding();
        let n = self.base.get_num_ints();
        crate::load_bit_string(self.base.get_ints_mut(), n, buf);
    }
}

impl<B: CBitStringBaseOps> Default for CBitStringT<B> {
    fn default() -> Self {
        Self::new()
    }
}

impl<B: CBitStringBaseOps + Clone> Clone for CBitStringT<B> {
    fn clone(&self) -> Self {
        // Implicit C++ copy ctor: copies the base (deep for variable).
        Self {
            base: self.base.clone(),
        }
    }
}

impl<B: CBitStringBaseOps> Deref for CBitStringT<B> {
    type Target = B;
    fn deref(&self) -> &B {
        &self.base
    }
}

impl<B: CBitStringBaseOps> DerefMut for CBitStringT<B> {
    fn deref_mut(&mut self) -> &mut B {
        &mut self.base
    }
}

// ---------------------------------------------------------------------------
// The classes clients actually use.  (C++ derives instead of typedefs to
// allow forward declarations; type aliases expose the same constructors
// and methods, which is all a Rust client can observe.)
// ---------------------------------------------------------------------------

pub type CBitString = CBitStringT<CVariableBitStringBase>;
pub type CFixedBitString<const NUM_BITS: i32> = CBitStringT<CFixedBitStringBase<NUM_BITS>>;

// NOTE (specialization): C++ hand-unrolls And/IsAllClear/Copy for
// CFixedBitStringBase<128> (AI conditions).  The generic loops above are
// semantically identical for 128 bits (end mask is 0, so the generic
// IsAllClear's padding mask is a no-op; fixed ValidateOperand is a
// no-op; Copy's out!=this assert is the only difference, and safe Rust
// references cannot alias anyway).  Rust has no stable specialization,
// so the generic path serves CFixedBitString<128> too — tested below.

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn end_masks_match_formula_and_shift() {
        assert_eq!(G_BIT_STRING_END_MASKS.len(), 32);
        for n in 0..32i32 {
            let expect = if n == 0 { 0 } else { u32::MAX << n };
            assert_eq!(G_BIT_STRING_END_MASKS[n as usize], expect, "mask {n}");
            assert_eq!(get_end_mask(n), expect);
            assert_eq!(get_end_mask(n + 32), expect);
        }
        assert_eq!(get_end_mask(128), 0);
    }

    #[test]
    fn calc_num_ints_boundaries() {
        assert_eq!(calc_num_ints_for_bits(0), 0);
        assert_eq!(calc_num_ints_for_bits(1), 1);
        assert_eq!(calc_num_ints_for_bits(31), 1);
        assert_eq!(calc_num_ints_for_bits(32), 1);
        assert_eq!(calc_num_ints_for_bits(33), 2);
        assert_eq!(calc_num_ints_for_bits(64), 2);
        assert_eq!(calc_num_ints_for_bits(128), 4);
    }

    #[test]
    fn bit_macros_as_fns() {
        assert_eq!(bit_string_bit(0), 1);
        assert_eq!(bit_string_bit(31), i32::MIN);
        assert_eq!(bit_string_bit(32), 1);
        assert_eq!(bit_string_int(0), 0);
        assert_eq!(bit_string_int(31), 0);
        assert_eq!(bit_string_int(32), 1);
        assert_eq!(bit_string_int(127), 3);
    }

    #[test]
    fn variable_default_is_empty() {
        let bs = CBitString::new();
        assert_eq!(bs.size(), 0);
        assert_eq!(bs.get_num_ints(), 0);
        assert!(bs.get_ints().is_empty());
        assert!(!bs.is_fixed_size());
        // C++ UB territory (index -1); defined here as vacuous truth.
        assert!(bs.is_all_clear());
        assert!(bs.is_all_set());
        let mut bs = bs;
        bs.set_all_bits(); // no-op, GetInts() == NULL guard
        bs.clear_all_bits();
    }

    #[test]
    #[should_panic]
    fn variable_ctor_zero_panics() {
        let _ = CBitString::new_with_num_bits(0);
    }

    #[test]
    #[should_panic]
    fn variable_ctor_negative_panics() {
        let _ = CBitString::new_with_num_bits(-5);
    }

    #[test]
    fn variable_bit_access_including_bit31_and_32() {
        let mut bs = CBitString::new_with_num_bits(40);
        assert_eq!(bs.get_num_ints(), 2);
        assert!(bs.is_all_clear());

        bs.set_bit(0);
        bs.set_bit(31);
        bs.set_bit(32);
        bs.set_bit(39);
        assert!(bs.get_bit(0) && bs.get_bit(31) && bs.get_bit(32) && bs.get_bit(39));
        assert!(!bs.get_bit(1) && !bs.get_bit(38));
        assert_eq!(bs.get_ints()[0] as u32, 0x8000_0001);
        assert_eq!(bs.get_ints()[1] as u32, 0x0000_0081);

        bs.clear_bit(31);
        bs.clear_bit(0);
        assert!(!bs.get_bit(31) && !bs.get_bit(0));
        assert!(bs.get_bit(32) && bs.get_bit(39));
    }

    #[test]
    #[should_panic]
    fn get_bit_out_of_range_panics() {
        let bs = CBitString::new_with_num_bits(40);
        let _ = bs.get_bit(40);
    }

    #[test]
    #[should_panic]
    fn set_bit_negative_panics() {
        let mut bs = CBitString::new_with_num_bits(40);
        bs.set_bit(-1);
    }

    #[test]
    fn set_all_and_clear_all_fill_padding_too() {
        let mut bs = CBitString::new_with_num_bits(40);
        bs.set_all_bits(); // memset 0xff over both ints
        assert_eq!(bs.get_ints(), &[!0, !0]);
        assert!(bs.is_all_set());
        assert!(!bs.is_all_clear());
        bs.clear_all_bits();
        assert_eq!(bs.get_ints(), &[0, 0]);
        assert!(bs.is_all_clear());
    }

    #[test]
    fn is_all_clear_masks_padding_persistently() {
        let mut bs = CBitString::new_with_num_bits(5);
        bs.get_ints_mut()[0] = get_end_mask(5) as i32; // only padding bits set
        assert!(bs.is_all_clear());
        assert_eq!(bs.get_ints()[0], 0); // side effect stuck
    }

    #[test]
    fn is_all_set_sets_padding_persistently() {
        let mut bs = CBitString::new_with_num_bits(5);
        for b in 0..5 {
            bs.set_bit(b);
        }
        assert!(bs.is_all_set());
        assert_eq!(bs.get_ints()[0], !0); // padding now set too
        bs.clear_bit(2);
        assert!(!bs.is_all_set());
    }

    #[test]
    fn and_or_xor_not_copy_out_params() {
        let mut a = CBitString::new_with_num_bits(64);
        let mut b = CBitString::new_with_num_bits(64);
        for bit in [0, 2, 31, 32] {
            a.set_bit(bit);
        }
        for bit in [2, 3, 32, 33] {
            b.set_bit(bit);
        }

        let mut out = CBitString::new_with_num_bits(64);
        a.and(&b, &mut out);
        assert!(out.get_bit(2) && out.get_bit(32));
        assert!(!out.get_bit(0) && !out.get_bit(3) && !out.get_bit(31) && !out.get_bit(33));

        a.or(&b, &mut out);
        for bit in [0, 2, 3, 31, 32, 33] {
            assert!(out.get_bit(bit), "or bit {bit}");
        }
        assert!(!out.get_bit(1) && !out.get_bit(63));

        let mut out2 = CBitString::new_with_num_bits(64);
        a.xor(&b, &mut out2);
        for bit in [0, 3, 31, 33] {
            assert!(out2.get_bit(bit), "xor bit {bit}");
        }
        assert!(!out2.get_bit(2) && !out2.get_bit(32));

        a.not(&mut out2); // no validate on xor, but not() validates out
        assert!(!out2.get_bit(0) && !out2.get_bit(2));
        assert!(out2.get_bit(1) && out2.get_bit(63));
        assert_eq!(out2.get_ints()[0] as u32, !(0x8000_0005u32));

        let mut dst = CBitString::new_with_num_bits(64);
        a.copy(&mut dst);
        assert_eq!(dst.get_ints(), a.get_ints());
        dst.clear_bit(0);
        assert!(a.get_bit(0)); // deep copy
    }

    #[test]
    fn not_does_not_mask_padding() {
        let z = CBitString::new_with_num_bits(40);
        let mut out = CBitString::new_with_num_bits(40);
        z.not(&mut out);
        assert_eq!(out.get_ints(), &[!0, !0]); // padding bits became 1
    }

    #[test]
    #[should_panic]
    fn and_mismatched_sizes_panics_on_validate() {
        let a = CBitString::new_with_num_bits(64);
        let b = CBitString::new_with_num_bits(32);
        let mut out = CBitString::new_with_num_bits(64);
        a.and(&b, &mut out);
    }

    #[test]
    #[should_panic]
    fn xor_skips_validate_and_panics_on_index() {
        // xor() has no ValidateOperand in C++: with a shorter operand
        // the loop bound (this=64 bits -> int 1) reads past b's storage.
        let a = CBitString::new_with_num_bits(64);
        let b = CBitString::new_with_num_bits(32);
        let mut out = CBitString::new_with_num_bits(64);
        a.xor(&b, &mut out);
    }

    #[test]
    fn xor_longer_operand_tail_ignored() {
        let mut a = CBitString::new_with_num_bits(32);
        a.set_bit(0);
        let mut b = CBitString::new_with_num_bits(64);
        b.set_bit(0);
        b.set_bit(40);
        let mut out = CBitString::new_with_num_bits(32);
        a.xor(&b, &mut out); // no panic, no validate
        assert_eq!(out.get_ints(), &[0]);
    }

    #[test]
    fn resize_grow_across_ints_keeps_and_zeroes() {
        let mut bs = CBitString::new_with_num_bits(32);
        bs.set_bit(0);
        bs.set_bit(31);
        bs.resize(64);
        assert_eq!(bs.size(), 64);
        assert_eq!(bs.get_num_ints(), 2);
        assert!(bs.get_bit(0) && bs.get_bit(31));
        assert_eq!(bs.get_ints()[1], 0);
        bs.set_bit(63);
        assert!(bs.get_bit(63));
    }

    #[test]
    fn resize_grow_same_int_count_masks_old_padding() {
        let mut bs = CBitString::new_with_num_bits(40);
        bs.set_all_bits(); // last int = !0, padding set
        bs.resize(48); // same int count, growing: mask w/ OLD end mask
        assert_eq!(bs.size(), 48);
        assert_eq!(bs.get_ints()[1] as u32, 0x0000_00FF); // bits 40..48 cleared
        assert!(bs.get_bit(39));
    }

    #[test]
    fn resize_shrink_to_one_int_uses_inline_storage() {
        let mut bs = CBitString::new_with_num_bits(64);
        bs.set_bit(0);
        bs.set_bit(40);
        bs.resize(32);
        assert_eq!(bs.get_num_ints(), 1);
        assert_eq!(bs.get_ints().len(), 1);
        assert!(bs.get_bit(0));
        bs.set_bit(31);
        assert!(bs.get_bit(31));
    }

    #[test]
    fn resize_to_zero_and_back_zeroes_stale_storage() {
        let mut bs = CBitString::new_with_num_bits(20);
        bs.set_all_bits();
        bs.resize(0);
        assert_eq!(bs.size(), 0);
        assert_eq!(bs.get_num_ints(), 0);
        assert!(bs.get_ints().is_empty());
        bs.resize(16); // AllocInts(1) + memset 0 — stale inline bits gone
        assert_eq!(bs.size(), 16);
        assert_eq!(bs.get_ints(), &[0]);
        assert!(bs.is_all_clear());
    }

    #[test]
    fn resize_from_default_allocates_zeroed() {
        let mut bs = CBitString::new();
        bs.resize(40);
        assert_eq!(bs.get_num_ints(), 2);
        assert_eq!(bs.get_ints(), &[0, 0]);
    }

    #[test]
    fn clone_and_assign_variable() {
        let mut a = CBitString::new_with_num_bits(64);
        a.set_bit(0);
        a.set_bit(63);

        let mut c = a.clone(); // copy ctor path (heap)
        c.clear_bit(0);
        c.set_bit(1);
        assert!(a.get_bit(0) && !a.get_bit(1));

        let mut d = CBitString::new_with_num_bits(32);
        d.assign(&a); // operator= : Resize(64) + memcpy
        assert_eq!(d.size(), 64);
        assert_eq!(d.get_ints(), a.get_ints());

        let empty = CBitString::new();
        let e = empty.clone(); // copy ctor of empty -> zeroed
        assert_eq!(e.size(), 0);
        assert!(e.get_ints().is_empty());

        let mut f = CBitString::new_with_num_bits(32);
        f.set_bit(3);
        f.assign(&empty); // Resize(0), no memcpy
        assert_eq!(f.size(), 0);
        assert!(f.get_ints().is_empty());
    }

    #[test]
    fn clone_single_int_inline() {
        let mut a = CBitString::new_with_num_bits(5);
        a.set_bit(4);
        let c = a.clone();
        assert_eq!(c.get_ints(), &[1 << 4]);
    }

    #[test]
    fn save_load_roundtrip_method_and_free_fns() {
        let mut bs = CBitString::new_with_num_bits(40);
        for bit in [0, 31, 32, 39] {
            bs.set_bit(bit);
        }
        let mut buf = CUtlBuffer::new();
        bs.save_bit_string(&mut buf);
        assert_eq!(buf.tell_put(), 8);
        assert_eq!(buf.len(), 8);

        let mut back = CBitString::new_with_num_bits(40);
        back.load_bit_string(&mut buf);
        assert_eq!(back.get_ints(), bs.get_ints());

        // free-function form on raw slices
        let mut buf2 = CUtlBuffer::new();
        save_bit_string(&[1, -1], 2, &mut buf2);
        let mut arr = [0i32, 0];
        load_bit_string(&mut arr, 2, &mut buf2);
        assert_eq!(arr, [1, -1]);
    }

    #[test]
    fn save_masks_padding_before_writing() {
        let mut bs = CBitString::new_with_num_bits(5);
        bs.set_all_bits(); // padding set in storage
        let mut buf = CUtlBuffer::new();
        bs.save_bit_string(&mut buf); // template clears padding first
        assert_eq!(bs.get_ints()[0], 0x1F);
        let mut back = CBitString::new_with_num_bits(5);
        back.load_bit_string(&mut buf);
        assert_eq!(back.get_ints(), &[0x1F]);
    }

    #[test]
    fn debug_print_bits_runs() {
        let mut bs = CBitString::new_with_num_bits(5);
        bs.set_bit(0);
        bs.set_bit(4);
        bs.debug_print_bits(); // stdout, captured by the test harness
        debug_print_bit_string_bits(&[!0], 1);
    }

    #[test]
    fn fixed_128_specialization_equivalent_paths() {
        let mut a = CFixedBitString::<128>::new_with_num_bits(128);
        assert!(a.is_fixed_size());
        assert_eq!(a.size(), 128);
        assert_eq!(a.get_num_ints(), 4);
        assert!(a.is_all_clear());
        a.set_bit(0);
        a.set_bit(127);
        assert!(!a.is_all_clear());

        let mut b = CFixedBitString::<128>::new(); // like CFixedBitString()
        b.set_bit(127);
        b.set_bit(64);
        let mut out = CFixedBitString::<128>::new();
        a.and(&b, &mut out); // specialization-equivalent generic path
        assert!(out.get_bit(127) && !out.get_bit(0) && !out.get_bit(64));

        let mut dst = CFixedBitString::<128>::new();
        a.copy(&mut dst);
        assert_eq!(dst.get_ints(), a.get_ints());
        assert!(dst.get_bit(0) && dst.get_bit(127));
    }

    #[test]
    fn fixed_small_end_mask_and_is_all_set() {
        let mut bs = CFixedBitString::<5>::new_with_num_bits(5);
        assert_eq!(bs.get_num_ints(), 1);
        assert_eq!(bs.get_end_mask(), 0xFFFF_FFE0);
        for bit in 0..5 {
            bs.set_bit(bit);
        }
        assert!(bs.is_all_set());
        assert_eq!(bs.get_ints()[0], !0);
    }

    #[test]
    fn fixed_resize_same_size_is_noop() {
        let mut bs = CFixedBitString::<64>::new();
        bs.set_bit(3);
        bs.resize(64);
        assert!(bs.get_bit(3));
    }

    #[test]
    #[should_panic]
    fn fixed_resize_other_size_panics() {
        let mut bs = CFixedBitString::<64>::new();
        bs.resize(32);
    }

    #[test]
    #[should_panic]
    fn fixed_ctor_wrong_num_bits_panics() {
        let _ = CFixedBitString::<128>::new_with_num_bits(64);
    }

    #[test]
    fn fixed_clone_is_deep() {
        let mut a = CFixedBitString::<64>::new();
        a.set_bit(10);
        let mut c = a.clone();
        c.clear_bit(10);
        assert!(a.get_bit(10));
    }

    #[cfg(debug_assertions)]
    #[test]
    fn validate_claims_heap_for_multi_int() {
        let bs = CBitString::new_with_num_bits(64);
        let mut validator = CValidator::new();
        bs.base().validate(&mut validator, "test_bs");
        assert_eq!(validator.depth(), 0);
        assert_eq!(validator.claimed_count(), 1);

        let one = CBitString::new_with_num_bits(5);
        one.base().validate(&mut validator, "inline_bs");
        assert_eq!(validator.claimed_count(), 1); // inline: nothing claimed
    }
}
