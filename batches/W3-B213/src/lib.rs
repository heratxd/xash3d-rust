//! Port (PASS 1) of `xash3d/mainui/miniutl/utlbuffer.h` (802 lines) +
//! `utlbuffer.cpp` (1900 lines), Valve, 1996-2005.
//!
//! `CUtlBuffer` — serialization/deserialization buffer: binary and text modes,
//! independent get/put cursors, geometric/fixed growth via an internal
//! `CUtlMemory<uint8>` equivalent, endian-aware typed I/O, delimited-string
//! char conversions, tabs pretty-printing, CRLF conversion, `Scanf`/`Printf`.
//!
//! # Local dedup types (NEEDS, zero-deps crate)
//!
//! - `UtlMemoryU8` — minimal faithful stand-in for `CUtlMemory<uint8>`
//!   (`utlmemory.h/.cpp`, separate batch): owned `Vec<u8>` whose length is the
//!   allocation count, external `*mut u8` (grow-marker -1), external const
//!   `*const u8` (marker -2). Growth replicates
//!   `UtlMemory_CalcNewAllocationCount` (fixed step, or doubling capped at
//!   256 MiB/step from a 32-byte first alloc). Replace with the real
//!   `CUtlMemory` when its batch lands; `TakeOwnershipOfMemory` /
//!   `ReleaseToMemory` are typed against this stand-in.
//! - `CNumStr` text formatting (`fmtstr.h`, separate batch) is inlined as
//!   Rust `Display` (see deviations).
//! - `CUtlString` (`utlstring.h`) — `copy_to_string(&mut String)` instead.
//! - Endian helpers (`minbase_endian.h`): `LittleWord`/`BigWord`/… on the
//!   target = `to_le_bytes`/`to_be_bytes` conversion at encode/decode time,
//!   which is exactly what the C macros compute on any host.
//!
//! # Deviations from C (documented, PASS 1)
//!
//! 1. `va_list` has no equivalent: `Printf(Arguments)` takes
//!    `core::fmt::Arguments` (Rust `{}` placeholders, not C `%d`);
//!    `VaPrintf` is the same. Output is truncated to 2047 bytes like the C
//!    `char temp[2048]` + `vsnprintf`.
//! 2. `Scanf(fmt, ...)` -> `va_scanf(fmt, &mut [ScanTarget])`. Targets are
//!    typed enum refs; `%c %i %d %x %u %f %s` as in C, plus `%lld/%llu`
//!    (in C those hit `default: Assert(0)` and returned — a latent bug that
//!    also made text `GetInt64/GetUnsignedInt64` return garbage; here they
//!    work). Mismatched/exhausted targets stop the scan (C: UB).
//! 3. Text floats: C `CNumStr` uses `%.18g` (0.0+ -> "0", 1.0 -> "1");
//!    Rust `Display` is shortest-round-trip ("0.1" not "0.10000000000000001").
//!    Round-trips through the scanner to the same value. Parsing accepts
//!    the longest valid numeric prefix (like `strtol/strtod`), including
//!    `inf`/`nan` words; hex floats are not recognized.
//! 4. `CUtlCharConversion::FindConversion` generic variant: C does
//!    `V_strcmp(pString, replacement)` (exact match against a NUL-terminated
//!    subject, which is wrong for streaming peeks); Rust does a prefix match
//!    over `&[u8]`, the streaming-correct reading. The CString variant keeps
//!    the C single-byte reverse table verbatim.
//! 5. Nullable C strings become `&str` (plus `*_opt(Option<&str>)` where the
//!    C null path had defined meaning). `'\0'` bytes inside a Rust `&str`
//!    are written/read as ordinary bytes; `put_string` in binary mode
//!    appends the terminating NUL exactly like C over `strlen`.
//! 6. Overflow member-function pointers become boxed closures
//!    `FnMut(&mut CUtlBuffer, i32) -> bool` (`None` = C default
//!    `PutOverflow`/`GetOverflow`). A hook that replaces itself via
//!    `set_overflow_funcs` during its own call gets its replacement kept.
//! 7. Out-of-allocation peeks return `None`/0 instead of dereferencing
//!    unchecked C pointers; `SeekPut` beyond allocation grows lazily on the
//!    next put (same as C, but without the UB window). Integer seek
//!    arithmetic wraps like release C.
//! 8. `DetachAndClear` returns `*mut u8` (leaked boxed slice for owned
//!    memory, the external pointer otherwise) — caller must reclaim with
//!    the pre-detach `size_allocated()` length, as in C.
//! 9. `GetStringFast` returns `Option<&str>` (C: raw pointer into the
//!    buffer, NULL on error/text mode).
//! 10. BEGIN/END_CHAR_CONVERSION macros -> `utl_char_conversion!` macro and
//!     `CUtlCharConversion::new / c_string_conversion / no_esc_conversion`.

#![allow(
    non_snake_case,
    non_camel_case_types,
    dead_code,
    clippy::wrong_self_convention,
    clippy::new_without_default
)]

use std::boxed::Box;
use std::fmt;
use std::mem;
use std::slice;
use std::sync::OnceLock;
use std::vec::Vec;

// ===========================================================================
// Integer typedefs (miniutl.h, same widths as the C code assumes)
// ===========================================================================

pub type int8 = i8;
pub type uint8 = u8;
pub type int16 = i16;
pub type uint16 = u16;
pub type int32 = i32;
pub type uint32 = u32;
pub type int64 = i64;
pub type uint64 = u64;

// ===========================================================================
// Endian helpers (minbase_endian.h): identity on matching host, swap else.
// ===========================================================================

#[inline]
pub fn little_word(v: u16) -> u16 {
    if cfg!(target_endian = "little") { v } else { v.swap_bytes() }
}
#[inline]
pub fn big_word(v: u16) -> u16 {
    if cfg!(target_endian = "big") { v } else { v.swap_bytes() }
}
#[inline]
pub fn little_dword(v: u32) -> u32 {
    if cfg!(target_endian = "little") { v } else { v.swap_bytes() }
}
#[inline]
pub fn big_dword(v: u32) -> u32 {
    if cfg!(target_endian = "big") { v } else { v.swap_bytes() }
}
#[inline]
pub fn little_qword(v: u64) -> u64 {
    if cfg!(target_endian = "little") { v } else { v.swap_bytes() }
}
#[inline]
pub fn big_qword(v: u64) -> u64 {
    if cfg!(target_endian = "big") { v } else { v.swap_bytes() }
}
pub fn LittleWord(v: u16) -> u16 { little_word(v) }
pub fn BigWord(v: u16) -> u16 { big_word(v) }
pub fn LittleDWord(v: u32) -> u32 { little_dword(v) }
pub fn BigDWord(v: u32) -> u32 { big_dword(v) }
pub fn LittleQWord(v: u64) -> u64 { little_qword(v) }
pub fn BigQWord(v: u64) -> u64 { big_qword(v) }

/// C `isspace` in the "C" locale: space, \t, \n, \v (0x0B — missing from
/// Rust `u8::is_ascii_whitespace`), \f, \r.
#[inline]
pub fn c_isspace(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | 0x0B | 0x0C | b'\r')
}

// ===========================================================================
// CUtlMemory<uint8> stand-in (see crate docs). Faithful grow/purge/external
// semantics of utlmemory.cpp; element size is fixed at 1 byte.
// ===========================================================================

/// `UtlMemory_CalcNewAllocationCount` (utlmemory.cpp:182-225), 1-byte items.
pub fn utl_memory_calc_new_allocation_count(
    mut allocation_count: i32,
    grow_size: i32,
    new_size: i32,
    bytes_item: i32,
) -> i32 {
    if grow_size != 0 {
        // ((1 + ((nNewSize - 1) / nGrowSize)) * nGrowSize), saturating here
        // instead of overflowing like release C.
        let v = (1i64 + ((new_size as i64 - 1) / grow_size as i64)) * grow_size as i64;
        return v.clamp(i32::MIN as i64, i32::MAX as i64) as i32;
    }
    if allocation_count == 0 {
        allocation_count = if bytes_item > 0 { (31 + bytes_item) / bytes_item } else { 256 };
    }
    let n_max_grow_step = (256 * 1024 * 1024 / if bytes_item > 0 { bytes_item } else { 1 }).max(1);
    while allocation_count < new_size {
        allocation_count = allocation_count.saturating_add(allocation_count.min(n_max_grow_step));
        if allocation_count <= 0 {
            return i32::MAX;
        }
    }
    allocation_count
}
pub fn UtlMemory_CalcNewAllocationCount(a: i32, g: i32, n: i32, b: i32) -> i32 {
    utl_memory_calc_new_allocation_count(a, g, n, b)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MemInner {
    Owned,
    External(*mut u8),
    ExternalConst(*const u8),
    Null,
}

/// Minimal `CUtlMemory<uint8>`: allocation count is tracked separately from
/// the logical put position of the owning `CUtlBuffer` (like C).
pub struct UtlMemoryU8 {
    inner: MemInner,
    owned: Vec<u8>, // valid when inner == Owned; len() == alloc
    alloc: i32,     // m_nAllocationCount
    grow_size: i32, // -1 external, -2 external const, >=0 owned step
}

impl UtlMemoryU8 {
    pub const EXTERNAL_BUFFER_MARKER: i32 = -1;
    pub const EXTERNAL_CONST_BUFFER_MARKER: i32 = -2;

    /// `CUtlMemory(growSize, initSize)`.
    pub fn new(grow_size: i32, init_size: i32) -> Self {
        let alloc = init_size.max(0);
        UtlMemoryU8 {
            inner: MemInner::Owned,
            owned: vec![0u8; alloc as usize],
            alloc,
            grow_size: grow_size.max(0),
        }
    }

    /// Owned copy presented as external (marker -1): used by
    /// `CUtlBuffer::from_buffer_copy` to mirror ctor(void*, size) semantics
    /// without aliasing caller memory.
    fn from_owned_as_external(data: &[u8]) -> Self {
        UtlMemoryU8 {
            inner: MemInner::Owned,
            owned: data.to_vec(),
            alloc: data.len() as i32,
            grow_size: Self::EXTERNAL_BUFFER_MARKER,
        }
    }

    pub fn from_owned_slice_copy(data: &[u8], grow_size: i32) -> Self {
        let mut m = Self::new(grow_size, 0);
        m.ensure_capacity(data.len() as i32);
        m.owned.copy_from_slice(data);
        m
    }

    /// # Safety: `ptr` must stay valid for `num` bytes for the buffer's life.
    ///
    /// # Safety
    /// `ptr` must reference `num.max(0)` valid, writable bytes for the
    /// buffer's whole lifetime, unaliased while the buffer is in use.
    pub unsafe fn from_external(ptr: *mut u8, num: i32) -> Self {
        UtlMemoryU8 {
            inner: MemInner::External(ptr),
            owned: Vec::new(),
            alloc: num.max(0),
            grow_size: Self::EXTERNAL_BUFFER_MARKER,
        }
    }

    /// # Safety: `ptr` must stay valid for `num` bytes for the buffer's life.
    ///
    /// # Safety
    /// `ptr` must reference `num.max(0)` valid, readable bytes for the
    /// buffer's whole lifetime.
    pub unsafe fn from_external_const(ptr: *const u8, num: i32) -> Self {
        UtlMemoryU8 {
            inner: MemInner::ExternalConst(ptr),
            owned: Vec::new(),
            alloc: num.max(0),
            grow_size: Self::EXTERNAL_CONST_BUFFER_MARKER,
        }
    }

    #[inline]
    pub fn is_externally_allocated(&self) -> bool {
        self.grow_size < 0
    }
    #[inline]
    pub fn is_read_only(&self) -> bool {
        self.grow_size == Self::EXTERNAL_CONST_BUFFER_MARKER
    }
    #[inline]
    pub fn num_allocated(&self) -> i32 {
        self.alloc
    }
    #[inline]
    pub fn count(&self) -> i32 {
        self.alloc
    }
    #[inline]
    pub fn is_idx_valid(&self, i: i32) -> bool {
        i >= 0 && i < self.alloc
    }

    pub fn as_slice(&self) -> &[u8] {
        match self.inner {
            MemInner::Owned => &self.owned,
            MemInner::Null => &[],
            MemInner::External(p) => {
                if p.is_null() || self.alloc <= 0 {
                    &[]
                } else {
                    // SAFETY: caller of external constructors guarantees validity.
                    unsafe { slice::from_raw_parts(p, self.alloc as usize) }
                }
            }
            MemInner::ExternalConst(p) => {
                if p.is_null() || self.alloc <= 0 {
                    &[]
                } else {
                    // SAFETY: same guarantee as above.
                    unsafe { slice::from_raw_parts(p, self.alloc as usize) }
                }
            }
        }
    }

    pub fn as_slice_mut(&mut self) -> &mut [u8] {
        match self.inner {
            MemInner::Owned => &mut self.owned,
            MemInner::Null => &mut [],
            MemInner::External(p) => {
                if p.is_null() || self.alloc <= 0 {
                    &mut []
                } else {
                    // SAFETY: external mutable buffer, caller-guaranteed validity
                    // and exclusive access while this &mut borrow lives.
                    unsafe { slice::from_raw_parts_mut(p, self.alloc as usize) }
                }
            }
            // Const external memory is never written through this API
            // (CUtlBuffer blocks puts on READ_ONLY buffers).
            MemInner::ExternalConst(_) => &mut [],
        }
    }

    /// Base pointer (may be null). For owned memory this is the Vec buffer.
    pub fn base_ptr(&mut self) -> *mut u8 {
        match self.inner {
            MemInner::Owned => {
                if self.owned.is_empty() {
                    std::ptr::null_mut()
                } else {
                    self.owned.as_mut_ptr()
                }
            }
            MemInner::External(p) => p,
            MemInner::ExternalConst(p) => p as *mut u8,
            MemInner::Null => std::ptr::null_mut(),
        }
    }

    fn resize_owned(&mut self, new_alloc: i32) {
        let n = new_alloc.max(0) as usize;
        if matches!(self.inner, MemInner::Null) {
            self.inner = MemInner::Owned;
            self.owned = Vec::new();
        }
        self.owned.resize(n, 0);
        self.alloc = new_alloc.max(0);
    }

    /// `Grow(num)`: at least `alloc + num` elements, geometric/fixed rules.
    /// No-op on external memory (C: Assert(0) + return).
    pub fn grow(&mut self, num: i32) {
        debug_assert!(num > 0);
        if self.is_externally_allocated() || num <= 0 {
            return;
        }
        let requested = self.alloc.saturating_add(num);
        let n = utl_memory_calc_new_allocation_count(self.alloc, self.grow_size, requested, 1);
        self.resize_owned(n);
    }

    /// `EnsureCapacity(num)`: exact size (no geometric step) in C.
    pub fn ensure_capacity(&mut self, num: i32) {
        if self.alloc >= num {
            return;
        }
        if self.is_externally_allocated() {
            return; // C: Assert(0) + return
        }
        self.resize_owned(num);
    }

    /// Copy external contents into owned allocation, marker becomes growable.
    pub fn convert_to_growable_memory(&mut self, grow_size: i32) {
        if !self.is_externally_allocated() {
            return;
        }
        let data: Vec<u8> = match self.inner {
            MemInner::Owned => self.owned.clone(),
            _ => self.as_slice().to_vec(),
        };
        self.inner = MemInner::Owned;
        self.owned = data;
        self.owned.resize(self.alloc.max(0) as usize, 0);
        self.grow_size = grow_size.max(0);
    }

    /// # Safety: `ptr` must remain valid for `num` bytes.
    /// # Safety
    /// `ptr` must reference `num.max(0)` valid, writable bytes for the
    /// buffer's whole lifetime, unaliased while the buffer is in use.
    pub unsafe fn set_external_buffer(&mut self, ptr: *mut u8, num: i32) {
        self.purge();
        self.inner = MemInner::External(ptr);
        self.owned = Vec::new();
        self.alloc = num.max(0);
        self.grow_size = Self::EXTERNAL_BUFFER_MARKER;
    }

    /// # Safety: `ptr` must remain valid for `num` bytes.
    /// # Safety
    /// `ptr` must reference `num.max(0)` valid, readable bytes for the
    /// buffer's whole lifetime.
    pub unsafe fn set_external_buffer_const(&mut self, ptr: *const u8, num: i32) {
        self.purge();
        self.inner = MemInner::ExternalConst(ptr);
        self.owned = Vec::new();
        self.alloc = num.max(0);
        self.grow_size = Self::EXTERNAL_CONST_BUFFER_MARKER;
    }

    /// Frees owned memory; C `Purge()` on external memory is a no-op
    /// (allocation count and pointer are retained).
    pub fn purge(&mut self) {
        if !self.is_externally_allocated() {
            self.inner = MemInner::Null;
            self.owned = Vec::new();
            self.alloc = 0;
        }
    }

    /// `Purge(numElements, bRealloc)`: shrink allocation to `num`.
    pub fn purge_n(&mut self, num: i32, _b_realloc: bool) {
        if num < 0 || num > self.alloc {
            return;
        }
        if num == 0 {
            self.purge();
            return;
        }
        if self.is_externally_allocated() || num == self.alloc || matches!(self.inner, MemInner::Null) {
            return;
        }
        // Both realloc and non-realloc variants end with Count()==num; with a
        // Vec the bytes past num are dropped either way.
        self.resize_owned(num);
    }

    pub fn set_grow_size(&mut self, size: i32) {
        debug_assert!(!self.is_externally_allocated() && size >= 0);
        if !self.is_externally_allocated() && size >= 0 {
            self.grow_size = size;
        }
    }

    pub fn swap(&mut self, other: &mut Self) {
        mem::swap(&mut self.inner, &mut other.inner);
        mem::swap(&mut self.owned, &mut other.owned);
        mem::swap(&mut self.alloc, &mut other.alloc);
        mem::swap(&mut self.grow_size, &mut other.grow_size);
    }

    /// `Detach()`: returns the raw pointer, count := 0 (grow marker kept).
    /// Owned memory is leaked as a boxed slice of length `alloc`.
    pub fn detach(&mut self) -> *mut u8 {
        let inner = mem::replace(&mut self.inner, MemInner::Null);
        self.alloc = 0;
        match inner {
            MemInner::Owned => {
                let v = mem::take(&mut self.owned);
                if v.is_empty() {
                    std::ptr::null_mut()
                } else {
                    Box::leak(v.into_boxed_slice()).as_mut_ptr()
                }
            }
            MemInner::External(p) => p,
            MemInner::ExternalConst(p) => p as *mut u8,
            MemInner::Null => std::ptr::null_mut(),
        }
    }

    // PascalCase aliases
    pub fn NumAllocated(&self) -> i32 { self.num_allocated() }
    pub fn Count(&self) -> i32 { self.count() }
    pub fn Grow(&mut self, num: i32) { self.grow(num) }
    pub fn EnsureCapacity(&mut self, num: i32) { self.ensure_capacity(num) }
    pub fn Purge(&mut self) { self.purge() }
    pub fn IsExternallyAllocated(&self) -> bool { self.is_externally_allocated() }
    pub fn IsReadOnly(&self) -> bool { self.is_read_only() }
    pub fn SetGrowSize(&mut self, size: i32) { self.set_grow_size(size) }
    pub fn ConvertToGrowableMemory(&mut self, n: i32) { self.convert_to_growable_memory(n) }
    pub fn Detach(&mut self) -> *mut u8 { self.detach() }
}

impl fmt::Debug for UtlMemoryU8 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UtlMemoryU8")
            .field("alloc", &self.alloc)
            .field("grow_size", &self.grow_size)
            .field("external", &self.is_externally_allocated())
            .finish()
    }
}

// ===========================================================================
// CUtlCharConversion (utlbuffer.h:30-65, utlbuffer.cpp:22-189)
// ===========================================================================

#[derive(Clone, Copy, Debug)]
pub struct ConversionEntry {
    pub actual_char: u8,
    pub replacement: &'static str,
}

impl ConversionEntry {
    pub const fn new(actual_char: u8, replacement: &'static str) -> Self {
        ConversionEntry { actual_char, replacement }
    }
}
pub type ConversionArray_t = ConversionEntry;

#[derive(Clone, Copy, PartialEq, Eq)]
enum FindKind {
    Generic,
    CString,
    NoEsc,
}

/// Character conversion table: escape char + delimiter + per-char
/// replacement strings, in original declaration order.
pub struct CUtlCharConversion {
    escape_char: u8,
    delimiter: String,
    delimiter_len: i32,
    kind: FindKind,
    list: Vec<u8>,                                  // m_pList, declaration order
    replacements: Vec<Option<&'static str>>,        // [256], None ~ NULL in C
    max_conversion_length: i32,
    cstring_reverse: [u8; 256], // CString variant only
}

impl CUtlCharConversion {
    /// Generic `CUtlCharConversion(escape, delimiter, count, array)`.
    pub fn new(escape: u8, delimiter: &str, entries: &[ConversionEntry]) -> Self {
        Self::build(escape, delimiter, entries, FindKind::Generic)
    }

    /// `CUtlCStringConversion`: reverse lookup by first replacement byte.
    pub fn c_string_conversion(escape: u8, delimiter: &str, entries: &[ConversionEntry]) -> Self {
        Self::build(escape, delimiter, entries, FindKind::CString)
    }

    /// `CUtlNoEscConversion`: `FindConversion` always yields (0, 0).
    pub fn no_esc_conversion(escape: u8, delimiter: &str, entries: &[ConversionEntry]) -> Self {
        Self::build(escape, delimiter, entries, FindKind::NoEsc)
    }

    fn build(escape: u8, delimiter: &str, entries: &[ConversionEntry], kind: FindKind) -> Self {
        let mut replacements: Vec<Option<&'static str>> = vec![None; 256];
        let mut list = Vec::with_capacity(entries.len());
        let mut max_len: i32 = 0;
        let mut reverse = [0u8; 256];
        for e in entries {
            list.push(e.actual_char);
            debug_assert!(replacements[e.actual_char as usize].is_none());
            replacements[e.actual_char as usize] = Some(e.replacement);
            max_len = max_len.max(e.replacement.len() as i32);
            if kind == FindKind::CString {
                if let Some(&b0) = e.replacement.as_bytes().first() {
                    reverse[b0 as usize] = e.actual_char;
                }
            }
        }
        CUtlCharConversion {
            escape_char: escape,
            delimiter: delimiter.to_owned(),
            delimiter_len: delimiter.len() as i32,
            kind,
            list,
            replacements,
            max_conversion_length: max_len,
            cstring_reverse: reverse,
        }
    }

    /// The built-in C-string conversion (get_cstring_char_conversion table).
    pub fn builtin_cstring() -> Self {
        Self::c_string_conversion(b'\\', "\"", CSTRING_ENTRIES)
    }
    /// The built-in no-escape conversion.
    pub fn builtin_no_esc() -> Self {
        Self::no_esc_conversion(0x7F, "\"", NOESC_ENTRIES)
    }

    #[inline]
    pub fn get_escape_char(&self) -> u8 {
        self.escape_char
    }
    #[inline]
    pub fn get_delimiter(&self) -> &str {
        &self.delimiter
    }
    #[inline]
    pub fn get_delimiter_length(&self) -> i32 {
        self.delimiter_len
    }
    /// Replacement string for `c`, or "" where C returns NULL.
    #[inline]
    pub fn get_conversion_string(&self, c: u8) -> &str {
        self.replacements[c as usize].unwrap_or("")
    }
    #[inline]
    pub fn get_conversion_length(&self, c: u8) -> i32 {
        self.replacements[c as usize].map(|s| s.len() as i32).unwrap_or(0)
    }
    #[inline]
    pub fn max_conversion_length(&self) -> i32 {
        self.max_conversion_length
    }

    /// Finds a conversion for the start of `p_string`; returns
    /// `(actual_char, consumed_len)`, char 0/len 0 when none.
    pub fn find_conversion(&self, p_string: &[u8]) -> (u8, usize) {
        match self.kind {
            FindKind::NoEsc => (0, 0),
            FindKind::CString => {
                if p_string.is_empty() {
                    return (0, 0);
                }
                let c = self.cstring_reverse[p_string[0] as usize];
                (c, if c != 0 { 1 } else { 0 })
            }
            FindKind::Generic => {
                for &actual in &self.list {
                    if let Some(repl) = self.replacements[actual as usize] {
                        if !repl.is_empty() && p_string.starts_with(repl.as_bytes()) {
                            return (actual, repl.len());
                        }
                    }
                }
                (0, 0)
            }
        }
    }

    /// C-signature form with out-param length.
    pub fn find_conversion_out(&self, p_string: &[u8], length: &mut i32) -> u8 {
        let (c, n) = self.find_conversion(p_string);
        *length = n as i32;
        c
    }

    // PascalCase aliases
    pub fn GetEscapeChar(&self) -> u8 { self.get_escape_char() }
    pub fn GetDelimiter(&self) -> &str { self.get_delimiter() }
    pub fn GetDelimiterLength(&self) -> i32 { self.get_delimiter_length() }
    pub fn GetConversionString(&self, c: u8) -> &str { self.get_conversion_string(c) }
    pub fn GetConversionLength(&self, c: u8) -> i32 { self.get_conversion_length(c) }
    pub fn MaxConversionLength(&self) -> i32 { self.max_conversion_length() }
    pub fn FindConversion(&self, p: &[u8]) -> (u8, usize) { self.find_conversion(p) }
}

pub const CSTRING_ENTRIES: &[ConversionEntry] = &[
    ConversionEntry::new(b'\n', "n"),
    ConversionEntry::new(b'\t', "t"),
    ConversionEntry::new(0x0B, "v"),
    ConversionEntry::new(0x08, "b"),
    ConversionEntry::new(b'\r', "r"),
    ConversionEntry::new(0x0C, "f"),
    ConversionEntry::new(0x07, "a"),
    ConversionEntry::new(b'\\', "\\"),
    ConversionEntry::new(b'?', "?"),
    ConversionEntry::new(b'\'', "'"),
    ConversionEntry::new(b'"', "\""),
];

pub const NOESC_ENTRIES: &[ConversionEntry] = &[ConversionEntry::new(0x7F, "")];

/// `GetCStringCharConversion()` — process-wide built-in.
pub fn get_cstring_char_conversion() -> &'static CUtlCharConversion {
    static V: OnceLock<CUtlCharConversion> = OnceLock::new();
    V.get_or_init(CUtlCharConversion::builtin_cstring)
}
pub fn GetCStringCharConversion() -> &'static CUtlCharConversion {
    get_cstring_char_conversion()
}

/// `GetNoEscCharConversion()` — process-wide built-in.
pub fn get_no_esc_char_conversion() -> &'static CUtlCharConversion {
    static V: OnceLock<CUtlCharConversion> = OnceLock::new();
    V.get_or_init(CUtlCharConversion::builtin_no_esc)
}
pub fn GetNoEscCharConversion() -> &'static CUtlCharConversion {
    get_no_esc_char_conversion()
}

/// Replacement for BEGIN_CHAR_CONVERSION/END_CHAR_CONVERSION macro pair:
/// `let conv = utl_char_conversion!(b'\\', "\"", [b'\n' => "n", ...]);`
#[macro_export]
macro_rules! utl_char_conversion {
    ($escape:expr, $delimiter:expr, [$($actual:expr => $repl:expr),* $(,)?]) => {
        $crate::CUtlCharConversion::new(
            $escape,
            $delimiter,
            &[$($crate::ConversionEntry::new($actual, $repl)),*],
        )
    };
}

// ===========================================================================
// CUtlBuffer
// ===========================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeekType {
    SEEK_HEAD = 0,
    SEEK_CURRENT = 1,
    SEEK_TAIL = 2,
}
pub type SeekType_t = SeekType;

pub const TEXT_BUFFER: u8 = 0x1;
pub const EXTERNAL_GROWABLE: u8 = 0x2;
pub const CONTAINS_CRLF: u8 = 0x4;
pub const READ_ONLY: u8 = 0x8;
pub const AUTO_TABS_DISABLED: u8 = 0x10;
pub const LITTLE_ENDIAN_BUFFER: u8 = 0x20;
pub const BIG_ENDIAN_BUFFER: u8 = 0x40;

const PUT_OVERFLOW_BIT: u8 = 0x1;
const GET_OVERFLOW_BIT: u8 = 0x2;

/// Overflow hook (`UtlBufferOverflowFunc_t` member pointer in C).
pub type UtlBufferOverflowFunc = Box<dyn FnMut(&mut CUtlBuffer, i32) -> bool>;

/// Typed targets for `va_scanf` (C: varargs pointers).
pub enum ScanTarget<'a> {
    Char(&'a mut u8),
    Int(&'a mut i32),
    Hex(&'a mut i32),
    UInt(&'a mut u32),
    Float(&'a mut f32),
    Double(&'a mut f64),
    Int64(&'a mut i64),
    UInt64(&'a mut u64),
    Str(&'a mut [u8]),
}

/// Serialization/unserialization buffer (utlbuffer.h:102-401).
pub struct CUtlBuffer {
    memory: UtlMemoryU8,
    m_get: i32,
    m_put: i32,
    m_n_max_put: i32,
    m_n_tab: u16,
    m_error: u8,
    m_flags: u8,
    get_overflow_hook: Option<UtlBufferOverflowFunc>,
    put_overflow_hook: Option<UtlBufferOverflowFunc>,
}

fn fmt_int_text(v: i128) -> String {
    v.to_string()
}

/// CNumStr float formatting: `%.18g` with 0.0 -> "0", 1.0 -> "1" fast paths.
/// Rust Display differs from %.18g (shortest round-trip) — see crate docs.
fn fmt_float_text(v: f64) -> String {
    if v == 0.0 && !v.is_sign_negative() {
        return "0".to_string();
    }
    if v == 1.0 {
        return "1".to_string();
    }
    format!("{}", v)
}

impl CUtlBuffer {
    pub const TEXT_BUFFER: u8 = TEXT_BUFFER;
    pub const EXTERNAL_GROWABLE: u8 = EXTERNAL_GROWABLE;
    pub const CONTAINS_CRLF: u8 = CONTAINS_CRLF;
    pub const READ_ONLY: u8 = READ_ONLY;
    pub const AUTO_TABS_DISABLED: u8 = AUTO_TABS_DISABLED;
    pub const LITTLE_ENDIAN_BUFFER: u8 = LITTLE_ENDIAN_BUFFER;
    pub const BIG_ENDIAN_BUFFER: u8 = BIG_ENDIAN_BUFFER;
    pub const PUT_OVERFLOW: u8 = PUT_OVERFLOW_BIT;
    pub const GET_OVERFLOW: u8 = GET_OVERFLOW_BIT;

    // ---------------- constructors ----------------

    /// `CUtlBuffer(growSize=0, initSize=0, nFlags=0)` (growable memory).
    pub fn new(grow_size: i32, init_size: i32, flags: u8) -> Self {
        let mut b = CUtlBuffer {
            memory: UtlMemoryU8::new(grow_size, init_size),
            m_get: 0,
            m_put: 0,
            m_n_max_put: 0,
            m_n_tab: 0,
            m_error: 0,
            m_flags: flags,
            get_overflow_hook: None,
            put_overflow_hook: None,
        };
        if init_size != 0 && !b.is_read_only() {
            b.m_n_max_put = -1;
            b.add_null_termination();
        }
        b
    }

    /// `CUtlBuffer(const void* pBuffer, size, nFlags)` over caller memory.
    /// # Safety: `ptr` must stay valid for `size` bytes for the buffer's life.
    /// # Safety
    /// `ptr` must reference `size.max(0)` valid, writable bytes for the
    /// buffer's whole lifetime, unaliased while the buffer is in use.
    pub unsafe fn from_external_buffer(ptr: *mut u8, size: i32, flags: u8) -> Self {
        let mut b = CUtlBuffer {
            memory: unsafe { UtlMemoryU8::from_external(ptr, size) },
            m_get: 0,
            m_put: 0,
            m_n_max_put: 0,
            m_n_tab: 0,
            m_error: 0,
            m_flags: flags,
            get_overflow_hook: None,
            put_overflow_hook: None,
        };
        if b.is_read_only() {
            b.m_n_max_put = size;
            b.m_put = size;
        } else {
            b.m_n_max_put = -1;
            b.add_null_termination();
        }
        b
    }

    /// Read-only external variant (const-memory marker in `CUtlMemory`).
    /// # Safety: `ptr` must stay valid for `size` bytes for the buffer's life.
    /// # Safety
    /// `ptr` must reference `size.max(0)` valid, readable bytes for the
    /// buffer's whole lifetime.
    pub unsafe fn from_read_only_buffer(ptr: *const u8, size: i32, flags: u8) -> Self {
        let mut b = CUtlBuffer {
            memory: unsafe { UtlMemoryU8::from_external_const(ptr, size) },
            m_get: 0,
            m_put: 0,
            m_n_max_put: 0,
            m_n_tab: 0,
            m_error: 0,
            m_flags: flags,
            get_overflow_hook: None,
            put_overflow_hook: None,
        };
        if b.is_read_only() {
            b.m_n_max_put = size;
            b.m_put = size;
        } else {
            b.m_n_max_put = -1;
            b.add_null_termination();
        }
        b
    }

    /// Safe-copy analogue of the `(void*, size)` constructor: takes its own
    /// copy of `data` presented with external (non-growable unless
    /// `EXTERNAL_GROWABLE` flag set) semantics. Mutations do not alias `data`.
    pub fn from_buffer_copy(data: &[u8], flags: u8) -> Self {
        let mut b = CUtlBuffer {
            memory: UtlMemoryU8::from_owned_as_external(data),
            m_get: 0,
            m_put: 0,
            m_n_max_put: 0,
            m_n_tab: 0,
            m_error: 0,
            m_flags: flags,
            get_overflow_hook: None,
            put_overflow_hook: None,
        };
        if b.is_read_only() {
            b.m_n_max_put = data.len() as i32;
            b.m_put = data.len() as i32;
        } else {
            b.m_n_max_put = -1;
            b.add_null_termination();
        }
        b
    }

    // ---------------- flags / type ----------------

    #[inline]
    pub fn get_flags(&self) -> u8 {
        self.m_flags
    }
    #[inline]
    pub fn is_text(&self) -> bool {
        self.m_flags & TEXT_BUFFER != 0
    }
    #[inline]
    pub fn is_growable(&self) -> bool {
        self.m_flags & EXTERNAL_GROWABLE != 0
    }
    #[inline]
    pub fn is_externally_allocated(&self) -> bool {
        self.memory.is_externally_allocated()
    }
    #[inline]
    pub fn is_valid(&self) -> bool {
        self.m_error == 0
    }
    #[inline]
    pub fn contains_crlf(&self) -> bool {
        self.is_text() && (self.m_flags & CONTAINS_CRLF != 0)
    }
    #[inline]
    pub fn is_read_only(&self) -> bool {
        self.m_flags & READ_ONLY != 0
    }
    #[inline]
    pub fn error_flags(&self) -> u8 {
        self.m_error
    }

    /// Set/clear TEXT + CONTAINS_CRLF bits (C debug asserts about legal
    /// transitions are dropped in release semantics).
    pub fn set_buffer_type(&mut self, is_text: bool, contains_crlf: bool) {
        if is_text {
            self.m_flags |= TEXT_BUFFER;
        } else {
            self.m_flags &= !TEXT_BUFFER;
        }
        if contains_crlf {
            self.m_flags |= CONTAINS_CRLF;
        } else {
            self.m_flags &= !CONTAINS_CRLF;
        }
    }

    // ---------------- memory attach / capacity ----------------

    /// `SetExternalBuffer(void*, size, initialPut, flags)`.
    /// # Safety: `ptr` must stay valid for `size` bytes for the buffer's life.
    /// # Safety
    /// `ptr` must reference `size.max(0)` valid, writable bytes for the
    /// buffer's whole lifetime, unaliased while the buffer is in use.
    pub unsafe fn set_external_buffer(&mut self, ptr: *mut u8, size: i32, initial_put: i32, flags: u8) {
        // SAFETY: forwarded from this function's caller contract.
        unsafe { self.memory.set_external_buffer(ptr, size) };
        self.m_get = 0;
        self.m_put = initial_put;
        self.m_n_tab = 0;
        self.m_error = 0;
        self.m_flags = flags;
        self.m_n_max_put = -1;
        self.add_null_termination();
    }

    /// Safe-slice form of `set_external_buffer`. The slice is pointed into,
    /// not copied: writes are visible in it, and it must outlive the use.
    pub fn set_external_buffer_slice(&mut self, buf: &mut [u8], initial_put: i32, flags: u8) {
        // SAFETY: buf is a live, exclusively borrowed slice for this call;
        // the stored pointer is only dereferenced while &mut self is used,
        // and the caller contract (documented) is that buf outlives it.
        // This is inherently no stricter than the C API.
        unsafe {
            self.set_external_buffer(buf.as_mut_ptr(), buf.len() as i32, initial_put, flags)
        };
    }

    /// `SetReadOnlyBuffer(void*, size)`: purges, attaches const memory.
    /// # Safety: `ptr` must stay valid for `size` bytes.
    /// # Safety
    /// `ptr` must reference `size.max(0)` valid, readable bytes for the
    /// buffer's whole lifetime.
    pub unsafe fn set_read_only_buffer(&mut self, ptr: *const u8, size: i32) {
        self.purge();
        // SAFETY: forwarded from this function's caller contract.
        unsafe { self.memory.set_external_buffer_const(ptr, size) };
        self.m_get = 0;
        self.m_put = size;
        self.m_n_tab = 0;
        self.m_flags |= READ_ONLY;
        self.m_n_max_put = size;
    }

    pub fn set_read_only_slice(&mut self, buf: &[u8]) {
        // SAFETY: the slice must outlive the buffer's use (documented
        // contract, same as the C API); only reads are performed.
        unsafe { self.set_read_only_buffer(buf.as_ptr(), buf.len() as i32) };
    }

    /// `EnsureCapacity(num)`: text buffers reserve one extra byte.
    pub fn ensure_capacity(&mut self, num: i32) {
        let mut num = num;
        if self.is_text() {
            num += 1;
        }
        if self.memory.is_externally_allocated() {
            if self.is_growable() && self.memory.num_allocated() < num {
                self.memory.convert_to_growable_memory(0);
            } else {
                num -= 1;
            }
        }
        self.memory.ensure_capacity(num);
    }

    /// `Clear()`: cursors/error reset, memory kept.
    pub fn clear(&mut self) {
        self.m_get = 0;
        self.m_put = 0;
        self.m_error = 0;
        self.m_n_max_put = -1;
        self.add_null_termination();
    }

    /// `Purge()`: cursors/error reset (max_put := 0), owned memory freed.
    /// External memory is retained like C (CUtlMemory::Purge no-op there).
    pub fn purge(&mut self) {
        self.m_get = 0;
        self.m_put = 0;
        self.m_n_max_put = 0;
        self.m_error = 0;
        self.memory.purge();
    }

    /// `Swap(buf)`: swaps get/put/maxput/error/memory only (C does not swap
    /// flags, tab count, or overflow funcs).
    pub fn swap(&mut self, other: &mut CUtlBuffer) {
        mem::swap(&mut self.m_get, &mut other.m_get);
        mem::swap(&mut self.m_put, &mut other.m_put);
        mem::swap(&mut self.m_n_max_put, &mut other.m_n_max_put);
        mem::swap(&mut self.m_error, &mut other.m_error);
        self.memory.swap(&mut other.memory);
    }

    /// `TakeOwnershipOfMemory(mem)`: get=0, put=max=mem.count().
    pub fn take_ownership_of_memory(&mut self, mem: &mut UtlMemoryU8) {
        self.m_get = 0;
        self.m_put = mem.count();
        self.m_n_max_put = mem.count();
        self.m_error = 0;
        self.memory.swap(mem);
        mem.purge();
    }

    /// `ReleaseToMemory(mem, &currentPut)`.
    pub fn release_to_memory(&mut self, mem: &mut UtlMemoryU8, current_put: &mut i32) {
        *current_put = self.m_put;
        self.memory.swap(mem);
        self.purge();
    }

    /// `DetachAndClear()`: see crate deviations (ownership of returned ptr).
    pub fn detach_and_clear(&mut self) -> *mut u8 {
        let p = self.memory.detach();
        self.m_get = 0;
        self.m_put = 0;
        self.m_error = 0;
        self.m_n_max_put = -1;
        self.add_null_termination();
        p
    }

    /// `CopyBuffer(buffer)`: copy `buffer`'s written bytes (TellPut count).
    pub fn copy_buffer(&mut self, buffer: &CUtlBuffer) {
        let n = buffer.tell_put().max(0) as usize;
        let data: Vec<u8> = buffer.memory.as_slice().iter().take(n).copied().collect();
        self.copy_buffer_from_slice(&data);
    }

    /// `CopyBuffer(data, size)`.
    pub fn copy_buffer_from_slice(&mut self, data: &[u8]) {
        self.clear();
        if !data.is_empty() {
            self.put(data);
        }
    }

    // ---------------- low-level cursor helpers ----------------

    #[inline]
    pub fn tell_get(&self) -> i32 {
        self.m_get
    }
    #[inline]
    pub fn tell_put(&self) -> i32 {
        self.m_put
    }
    #[inline]
    pub fn tell_max_put(&self) -> i32 {
        self.m_n_max_put
    }
    #[inline]
    pub fn get_bytes_remaining(&self) -> i32 {
        self.m_n_max_put - self.m_get
    }
    #[inline]
    pub fn size(&self) -> i32 {
        self.memory.num_allocated()
    }
    #[inline]
    pub fn size_allocated(&self) -> i32 {
        self.memory.num_allocated()
    }

    /// Whole allocation as a slice (C `Base()`).
    pub fn base(&self) -> &[u8] {
        self.memory.as_slice()
    }
    pub fn base_mut(&mut self) -> &mut [u8] {
        self.memory.as_slice_mut()
    }
    /// Allocation pointer (changes on growth, like C).
    pub fn base_ptr(&mut self) -> *mut u8 {
        self.memory.base_ptr()
    }

    /// Bytes of the buffer up to the first NUL (C `String()`, text mode).
    /// Bytes past the allocation are never read; "" when empty/unallocated.
    pub fn string(&self) -> &str {
        debug_assert!(self.is_text());
        let mem = self.base();
        let end = mem.iter().position(|&b| b == 0).unwrap_or(mem.len());
        // SAFETY: mirrors C reinterpret_cast<const char*>; callers use this
        // on text buffers whose contents are char strings by contract.
        unsafe { std::str::from_utf8_unchecked(&mem[..end]) }
    }

    /// Copy written bytes (up to TellMaxPut) into a String (lossy UTF-8;
    /// C `CUtlString::SetDirect` keeps raw bytes including embedded NULs).
    pub fn copy_to_string(&self, out: &mut String) {
        let n = self.m_n_max_put.max(0) as usize;
        let mem = self.base();
        let take = n.min(mem.len());
        *out = String::from_utf8_lossy(&mem[..take]).into_owned();
    }
    pub fn copy_to_bytes(&self, out: &mut Vec<u8>) {
        let n = self.m_n_max_put.max(0) as usize;
        let mem = self.base();
        out.clear();
        out.extend_from_slice(&mem[..n.min(mem.len())]);
    }

    fn byte_at(&self, idx: i32) -> u8 {
        if idx < 0 {
            return 0;
        }
        self.base().get(idx as usize).copied().unwrap_or(0)
    }

    fn slice_from(&self, idx: i32) -> &[u8] {
        if idx < 0 {
            return &[];
        }
        let m = self.base();
        let i = idx as usize;
        if i >= m.len() {
            &[]
        } else {
            &m[i..]
        }
    }

    /// Byte at `peek_put(-1)` etc. for tab logic.
    fn was_last_character_cr(&self) -> bool {
        if !self.is_text() || self.m_put == 0 {
            return false;
        }
        self.byte_at(self.m_put - 1) == b'\n'
    }

    // PeekPut / PeekGet / ReservePut

    /// Mutable byte at put+offset, if inside the allocation.
    pub fn peek_put(&mut self, offset: i32) -> Option<&mut u8> {
        let idx = self.m_put.wrapping_add(offset);
        if idx < 0 {
            return None;
        }
        let m = self.memory.as_slice_mut();
        m.get_mut(idx as usize)
    }
    pub fn peek_put_slice(&mut self, offset: i32) -> &mut [u8] {
        let idx = self.m_put.wrapping_add(offset);
        if idx < 0 {
            return &mut [];
        }
        let m = self.memory.as_slice_mut();
        if (idx as usize) >= m.len() {
            &mut []
        } else {
            &mut m[idx as usize..]
        }
    }
    #[inline]
    pub fn peek_get(&self) -> Option<&u8> {
        self.peek_get_offset(0)
    }
    #[inline]
    pub fn peek_get_offset(&self, offset: i32) -> Option<&u8> {
        let idx = self.m_get.wrapping_add(offset);
        if idx < 0 {
            return None;
        }
        self.base().get(idx as usize)
    }
    /// `PeekGet(nMaxSize, nOffset)`: NULL unless the peek checks out.
    pub fn peek_get_n_max(&mut self, n_max_size: i32, n_offset: i32) -> Option<&[u8]> {
        if !self.check_peek_get(n_offset, n_max_size) {
            return None;
        }
        let idx = self.m_get.wrapping_add(n_offset);
        if idx < 0 {
            return None;
        }
        let m = self.base();
        let i = idx as usize;
        if i > m.len() {
            return None;
        }
        let take = (n_max_size.max(0) as usize).min(m.len() - i);
        Some(&m[i..i + take])
    }
    /// `ReservePut(nBytes)`: ensures capacity, returns the put slice.
    pub fn reserve_put(&mut self, n_bytes: i32) -> Option<&mut [u8]> {
        if !self.check_put(n_bytes) {
            return None;
        }
        let start = self.m_put.max(0) as usize;
        let m = self.memory.as_slice_mut();
        if start > m.len() {
            return None;
        }
        let end = (start + n_bytes.max(0) as usize).min(m.len());
        Some(&mut m[start..end])
    }

    // ---------------- overflow plumbing ----------------

    pub fn set_overflow_funcs(
        &mut self,
        get_func: Option<UtlBufferOverflowFunc>,
        put_func: Option<UtlBufferOverflowFunc>,
    ) {
        self.get_overflow_hook = get_func;
        self.put_overflow_hook = put_func;
    }

    fn on_put_overflow(&mut self, size: i32) -> bool {
        if let Some(mut f) = self.put_overflow_hook.take() {
            let r = f(self, size);
            if self.put_overflow_hook.is_none() {
                self.put_overflow_hook = Some(f);
            }
            r
        } else {
            self.put_overflow(size)
        }
    }
    fn on_get_overflow(&mut self, size: i32) -> bool {
        if let Some(mut f) = self.get_overflow_hook.take() {
            let r = f(self, size);
            if self.get_overflow_hook.is_none() {
                self.get_overflow_hook = Some(f);
            }
            r
        } else {
            self.get_overflow(size)
        }
    }

    /// Default `PutOverflow`: convert external-growable, then Grow.
    pub fn put_overflow(&mut self, size: i32) -> bool {
        if self.memory.is_externally_allocated() {
            if !self.is_growable() {
                return false;
            }
            self.memory.convert_to_growable_memory(0);
        }
        let delta = self.m_put.wrapping_add(size).wrapping_sub(self.memory.num_allocated());
        if delta > 0 {
            self.memory.grow(delta);
        }
        true
    }
    /// Default `GetOverflow`: always false (no streaming files here).
    pub fn get_overflow(&mut self, _size: i32) -> bool {
        false
    }

    pub fn check_put(&mut self, size: i32) -> bool {
        debug_assert!(size >= 0);
        debug_assert!(self.m_put >= 0);
        if (self.m_error & PUT_OVERFLOW_BIT != 0) || self.is_read_only() || size < 0 {
            return false;
        }
        if size <= self.memory.num_allocated().wrapping_sub(self.m_put) {
            return true;
        }
        if self.on_put_overflow(size) {
            return true;
        }
        self.m_error |= PUT_OVERFLOW_BIT;
        false
    }

    pub fn check_get(&mut self, size: i32) -> bool {
        if size < 0 {
            return false;
        }
        if self.m_error & GET_OVERFLOW_BIT != 0 {
            return false;
        }
        if self.m_n_max_put < self.m_get.wrapping_add(size) {
            self.m_error |= GET_OVERFLOW_BIT;
            return false;
        }
        if self.m_get < 0 || self.memory.num_allocated() < self.m_get.wrapping_add(size) {
            if !self.on_get_overflow(size) {
                self.m_error |= GET_OVERFLOW_BIT;
                return false;
            }
        }
        true
    }

    /// Peek check: may call overflow hooks but never sticks the error bit.
    pub fn check_peek_get(&mut self, offset: i32, size: i32) -> bool {
        if self.m_error & GET_OVERFLOW_BIT != 0 {
            return false;
        }
        let ok = self.check_get(offset.wrapping_add(size));
        self.m_error &= !GET_OVERFLOW_BIT;
        ok
    }

    /// Clamp `*inc` to what is actually available to peek.
    pub fn check_arbitrary_peek_get(&mut self, offset: i32, inc: &mut i32) -> bool {
        if self.m_get.wrapping_add(offset) >= self.m_n_max_put {
            *inc = 0;
            return false;
        }
        if self.m_get.wrapping_add(offset).wrapping_add(*inc) > self.m_n_max_put {
            *inc = self.m_n_max_put - self.m_get - offset;
        }
        self.check_peek_get(offset, *inc);
        let n_max_get = self.m_n_max_put - self.m_get;
        if n_max_get < *inc {
            *inc = n_max_get;
        }
        *inc != 0
    }

    pub fn add_null_termination(&mut self) {
        debug_assert!(self.m_put >= 0);
        if self.m_put > self.m_n_max_put {
            if !self.is_read_only() && (self.m_error & PUT_OVERFLOW_BIT == 0) && self.is_text() {
                if self.check_put(1) {
                    let p = self.m_put;
                    let m = self.memory.as_slice_mut();
                    if p >= 0 && (p as usize) < m.len() {
                        m[p as usize] = 0;
                    }
                } else {
                    // Restore: it was valid before.
                    self.m_error &= !PUT_OVERFLOW_BIT;
                }
            }
            self.m_n_max_put = self.m_put;
        }
    }

    // ---------------- seeks ----------------

    pub fn seek_get(&mut self, ty: SeekType, offset: i32) -> bool {
        match ty {
            SeekType::SEEK_HEAD => self.m_get = offset,
            SeekType::SEEK_CURRENT => self.m_get = self.m_get.wrapping_add(offset),
            SeekType::SEEK_TAIL => self.m_get = self.m_n_max_put.wrapping_sub(offset),
        }
        if self.m_get > self.m_n_max_put {
            self.m_error |= GET_OVERFLOW_BIT;
            false
        } else {
            self.m_error &= !GET_OVERFLOW_BIT;
            true
        }
    }

    pub fn seek_put(&mut self, ty: SeekType, offset: i32) {
        match ty {
            SeekType::SEEK_HEAD => {
                debug_assert!(offset >= 0);
                self.m_put = offset;
            }
            SeekType::SEEK_CURRENT => {
                debug_assert!(offset >= -self.m_put);
                self.m_put = self.m_put.wrapping_add(offset);
            }
            SeekType::SEEK_TAIL => {
                self.m_put = self.m_n_max_put.wrapping_sub(offset);
            }
        }
        self.add_null_termination();
    }

    // ---------------- raw get/put ----------------

    /// `Get(pMem, size)`.
    pub fn get(&mut self, dest: &mut [u8]) -> bool {
        let size = dest.len() as i32;
        if self.check_get(size) {
            let start = self.m_get;
            self.copy_out(dest, start);
            self.m_get += size;
            true
        } else {
            false
        }
    }

    fn copy_out(&self, dest: &mut [u8], start: i32) {
        let mem = self.base();
        for (i, d) in dest.iter_mut().enumerate() {
            let idx = start.wrapping_add(i as i32);
            *d = if idx < 0 {
                0
            } else {
                mem.get(idx as usize).copied().unwrap_or(0)
            };
        }
    }

    /// `GetUpTo(pMem, nSize)`: at least 1 byte if any, up to nSize.
    pub fn get_up_to(&mut self, dest: &mut [u8]) -> i32 {
        let mut n = dest.len() as i32;
        if self.check_arbitrary_peek_get(0, &mut n) {
            let take = n.max(0) as usize;
            let start = self.m_get;
            let dl = dest.len();
            self.copy_out(&mut dest[..take.min(dl)], start);
            self.m_get += n;
            n
        } else {
            0
        }
    }

    /// `Put(pMem, size)`.
    pub fn put(&mut self, src: &[u8]) {
        let size = src.len() as i32;
        if size > 0 && self.check_put(size) {
            // C skips the copy when src aliases &m_Memory[m_Put]; in safe
            // Rust src cannot alias &mut self.memory at this point except
            // via raw external pointers, where the copy is a self-copy.
            let dst_start = self.m_put;
            let m = self.memory.as_slice_mut();
            if dst_start >= 0 && (dst_start as usize) + src.len() <= m.len() {
                let s = dst_start as usize;
                m[s..s + src.len()].copy_from_slice(src);
            }
            self.m_put += size;
            self.add_null_termination();
        }
    }

    fn put_raw_bytes(&mut self, bytes: &[u8]) {
        // PUT_BIN_DATA core: check, write at put, advance, null-terminate.
        let size = bytes.len() as i32;
        if self.check_put(size) {
            let start = self.m_put;
            let m = self.memory.as_slice_mut();
            if start >= 0 && (start as usize) + bytes.len() <= m.len() {
                let s = start as usize;
                m[s..s + bytes.len()].copy_from_slice(bytes);
            }
            self.m_put += size;
            self.add_null_termination();
        }
    }

    // ---------------- whitespace / comments ----------------

    fn peek_matches(&mut self, offset: i32, pat: &[u8]) -> bool {
        if !self.check_peek_get(offset, pat.len() as i32) {
            return false;
        }
        let idx = self.m_get.wrapping_add(offset);
        let seg = self.slice_from(idx);
        seg.len() >= pat.len() && &seg[..pat.len()] == pat
    }

    /// `PeekWhiteSpace(offset)`: offset of first non-space (from get).
    pub fn peek_white_space(&mut self, mut offset: i32) -> i32 {
        if !self.is_text() || !self.is_valid() {
            return 0;
        }
        while self.check_peek_get(offset, 1) {
            let b = self.byte_at(self.m_get.wrapping_add(offset));
            if !c_isspace(b) {
                break;
            }
            offset += 1;
        }
        offset
    }

    pub fn eat_white_space(&mut self) {
        if self.is_text() && self.is_valid() {
            while self.check_get(1) {
                let b = self.byte_at(self.m_get);
                if !c_isspace(b) {
                    break;
                }
                self.m_get += 1;
            }
        }
    }

    pub fn eat_white_space_no_overflow(&mut self) {
        if self.is_text() && self.is_valid() {
            while self.check_peek_get(0, 1) {
                let b = self.byte_at(self.m_get);
                if !c_isspace(b) {
                    break;
                }
                self.m_get += 1;
            }
        }
    }

    pub fn eat_cpp_comment(&mut self) -> bool {
        if self.is_text() && self.is_valid() {
            let ok = self.check_peek_get(0, 2)
                && self.byte_at(self.m_get) == b'/'
                && self.byte_at(self.m_get + 1) == b'/';
            if !ok {
                return false;
            }
            self.m_get += 2;
            loop {
                let c = self.get_char();
                if c == b'\n' || !self.is_valid() {
                    break;
                }
            }
            true
        } else {
            false
        }
    }

    // ---------------- string peeking / reading ----------------

    /// Length of next string incl. terminating 0 (0 when unavailable).
    pub fn peek_string_length(&mut self) -> i32 {
        if !self.is_valid() || !self.check_peek_get(0, 1) {
            return 0;
        }
        let mut offset: i32 = 0;
        if self.is_text() {
            offset = self.peek_white_space(offset);
        }
        let start = offset;
        let avail_end = self.m_n_max_put;
        let mut idx = self.m_get.wrapping_add(offset);
        while idx < avail_end {
            let b = self.byte_at(idx);
            if b == 0 || (self.is_text() && c_isspace(b)) {
                return idx - self.m_get - start + 1;
            }
            idx += 1;
        }
        // Ran out (C chunk loop returns nOffset-nStartingOffset+1).
        (avail_end - self.m_get - start).max(0) + 1
    }

    pub fn peek_delimited_string_length(&mut self, conv: Option<&CUtlCharConversion>, actual_size: bool) -> i32 {
        let conv = match conv {
            Some(c) if self.is_text() => c,
            _ => return self.peek_string_length(),
        };
        let mut offset: i32 = if self.is_text() { self.peek_white_space(0) } else { 0 };
        let delim = conv.get_delimiter();
        if !self.peek_matches(offset, delim.as_bytes()) {
            return 0;
        }
        let actual_start = offset;
        offset += conv.get_delimiter_length();
        let mut len: i32 = 1; // terminating NUL
        loop {
            if self.peek_matches(offset, delim.as_bytes()) {
                break;
            }
            if !self.check_peek_get(offset, 1) {
                break;
            }
            let c = self.byte_at(self.m_get.wrapping_add(offset));
            len += 1;
            offset += 1;
            if c == conv.get_escape_char() {
                let mut n_length = conv.max_conversion_length();
                if !self.check_arbitrary_peek_get(offset, &mut n_length) {
                    break;
                }
                let seg: Vec<u8> = self.slice_from(self.m_get.wrapping_add(offset)).to_vec();
                let (_, consumed) = conv.find_conversion(&seg);
                offset += consumed as i32;
            }
        }
        if actual_size {
            len
        } else {
            offset - actual_start + conv.get_delimiter_length() + 1
        }
    }

    /// `GetStringFast()`: binary mode only, borrows the string in-place.
    pub fn get_string_fast(&mut self) -> Option<&str> {
        if !self.is_valid() || self.is_text() {
            return None;
        }
        let n_len = self.peek_string_length();
        if n_len == 0 {
            self.m_error |= GET_OVERFLOW_BIT;
            return None;
        }
        let start = self.m_get;
        self.seek_get(SeekType::SEEK_CURRENT, n_len - 1);
        if self.get_char() != 0 {
            return None;
        }
        let mem = self.base();
        let s = start.max(0) as usize;
        let e = ((start + n_len - 1).max(0) as usize).min(mem.len());
        if s > e {
            return None;
        }
        // SAFETY: C returns the in-buffer char*; string content by contract.
        Some(unsafe { std::str::from_utf8_unchecked(&mem[s..e]) })
    }

    /// `GetString(pString, nMaxLen)`.
    pub fn get_string(&mut self, dest: &mut [u8]) -> bool {
        if !self.is_valid() {
            if !dest.is_empty() {
                dest[0] = 0;
            }
            return false;
        }
        if dest.is_empty() {
            return false;
        }
        if self.is_text() {
            self.eat_white_space();
        }
        let n_len = self.peek_string_length();
        if n_len == 0 {
            dest[0] = 0;
            self.m_error |= GET_OVERFLOW_BIT;
            return false;
        }
        let max = dest.len() as i32;
        if n_len <= max {
            let take = (n_len - 1).max(0) as usize;
            self.get(&mut dest[..take]);
            dest[take] = 0;
        } else {
            let take = (max - 1).max(0) as usize;
            self.get(&mut dest[..take]);
            dest[take] = 0;
            let skip = n_len - 1 - max;
            self.seek_get(SeekType::SEEK_CURRENT, skip);
            return false;
        }
        if !self.is_text() {
            let _ = self.get_char();
        }
        true
    }

    /// `GetLine(pString, nMaxLen)`: text mode, stops at LF/NUL, skips CRs.
    pub fn get_line(&mut self, dest: &mut [u8]) -> bool {
        if !dest.is_empty() {
            dest[0] = 0;
        }
        if !self.is_valid() || !self.is_text() || dest.is_empty() {
            return false;
        }
        self.eat_white_space();
        let mut n_max_peek = dest.len() as i32 - 1;
        if !self.check_arbitrary_peek_get(0, &mut n_max_peek) {
            return false;
        }
        let mut skip = 0i32;
        let mut written = 0usize;
        while skip < n_max_peek {
            let c = self.byte_at(self.m_get + skip);
            skip += 1;
            if c == b'\n' || c == 0 {
                break;
            }
            if c != b'\r' {
                dest[written] = c;
                written += 1;
            }
        }
        dest[written] = 0;
        self.seek_get(SeekType::SEEK_CURRENT, skip);
        true
    }

    // ---------------- delimited strings ----------------

    fn get_delimited_char_internal(&mut self, conv: &CUtlCharConversion) -> u8 {
        let mut c = self.get_char();
        if c == conv.get_escape_char() {
            let mut n_length = conv.max_conversion_length();
            if !self.check_arbitrary_peek_get(0, &mut n_length) {
                return 0;
            }
            let seg: Vec<u8> = self.slice_from(self.m_get).to_vec();
            let (found, consumed) = conv.find_conversion(&seg);
            c = found;
            self.seek_get(SeekType::SEEK_CURRENT, consumed as i32);
        }
        c
    }

    pub fn get_delimited_char(&mut self, conv: Option<&CUtlCharConversion>) -> u8 {
        match conv {
            Some(c) if self.is_text() => self.get_delimited_char_internal(c),
            _ => self.get_char(),
        }
    }

    pub fn get_delimited_string(&mut self, conv: Option<&CUtlCharConversion>, dest: &mut [u8]) {
        let conv = match conv {
            Some(c) if self.is_text() => c,
            _ => {
                self.get_string(dest);
                return;
            }
        };
        if !self.is_valid() {
            if !dest.is_empty() {
                dest[0] = 0;
            }
            return;
        }
        // C: nMaxChars==0 means INT_MAX; here an empty dest discards output
        // while still consuming the quoted string.
        let cap = dest.len();
        debug_assert!(conv.get_delimiter_length() > 0);
        self.eat_white_space();
        let delim: Vec<u8> = conv.get_delimiter().as_bytes().to_vec();
        if !self.peek_matches(0, &delim) {
            return;
        }
        self.seek_get(SeekType::SEEK_CURRENT, conv.get_delimiter_length());
        let mut read = 0usize;
        while self.is_valid() {
            if self.peek_matches(0, &delim) {
                self.seek_get(SeekType::SEEK_CURRENT, conv.get_delimiter_length());
                break;
            }
            let before = self.m_get;
            let c = self.get_delimited_char_internal(conv);
            if read < cap {
                dest[read] = c;
                read += 1;
            } else if cap == 0 {
                read += 1; // count discards (INT_MAX analogue)
            }
            if self.m_get == before && !self.is_valid() {
                break;
            }
        }
        if cap > 0 {
            let pos = if read >= cap { cap - 1 } else { read };
            dest[pos] = 0;
        }
    }

    // ---------------- typed get (binary + text) ----------------

    fn decode_u16(&self, idx: i32) -> u16 {
        let b = [
            self.byte_at(idx),
            self.byte_at(idx + 1),
        ];
        if self.m_flags & LITTLE_ENDIAN_BUFFER != 0 {
            u16::from_le_bytes(b)
        } else if self.m_flags & BIG_ENDIAN_BUFFER != 0 {
            u16::from_be_bytes(b)
        } else {
            u16::from_ne_bytes(b)
        }
    }
    fn decode_u32(&self, idx: i32) -> u32 {
        let b = [
            self.byte_at(idx),
            self.byte_at(idx + 1),
            self.byte_at(idx + 2),
            self.byte_at(idx + 3),
        ];
        if self.m_flags & LITTLE_ENDIAN_BUFFER != 0 {
            u32::from_le_bytes(b)
        } else if self.m_flags & BIG_ENDIAN_BUFFER != 0 {
            u32::from_be_bytes(b)
        } else {
            u32::from_ne_bytes(b)
        }
    }
    fn decode_u64(&self, idx: i32) -> u64 {
        let b: [u8; 8] = core::array::from_fn(|i| self.byte_at(idx + i as i32));
        if self.m_flags & LITTLE_ENDIAN_BUFFER != 0 {
            u64::from_le_bytes(b)
        } else if self.m_flags & BIG_ENDIAN_BUFFER != 0 {
            u64::from_be_bytes(b)
        } else {
            u64::from_ne_bytes(b)
        }
    }

    fn encode_u16(&self, v: u16) -> [u8; 2] {
        if self.m_flags & LITTLE_ENDIAN_BUFFER != 0 {
            v.to_le_bytes()
        } else if self.m_flags & BIG_ENDIAN_BUFFER != 0 {
            v.to_be_bytes()
        } else {
            v.to_ne_bytes()
        }
    }
    fn encode_u32(&self, v: u32) -> [u8; 4] {
        if self.m_flags & LITTLE_ENDIAN_BUFFER != 0 {
            v.to_le_bytes()
        } else if self.m_flags & BIG_ENDIAN_BUFFER != 0 {
            v.to_be_bytes()
        } else {
            v.to_ne_bytes()
        }
    }
    fn encode_u64(&self, v: u64) -> [u8; 8] {
        if self.m_flags & LITTLE_ENDIAN_BUFFER != 0 {
            v.to_le_bytes()
        } else if self.m_flags & BIG_ENDIAN_BUFFER != 0 {
            v.to_be_bytes()
        } else {
            v.to_ne_bytes()
        }
    }

    // --- scanf-style numeric scanners (strtol/strtod prefix semantics) ---

    /// Available peek bytes from get (bounded by max_put and allocation).
    fn peek_span(&self) -> Vec<u8> {
        let end = self.m_n_max_put.min(self.memory.num_allocated()).max(self.m_get);
        let start = self.m_get.max(0);
        let e = end.max(start) as usize;
        let s = start as usize;
        if e <= s {
            Vec::new()
        } else {
            self.base()[s..e.min(self.base().len())].to_vec()
        }
    }

    fn scan_int_span(&self, base: u32) -> Option<(i128, i32)> {
        let data = self.peek_span();
        let mut i = 0usize;
        while i < data.len() && c_isspace(data[i]) {
            i += 1;
        }
        let mut neg = false;
        if i < data.len() && (data[i] == b'+' || data[i] == b'-') {
            neg = data[i] == b'-';
            i += 1;
        }
        if base == 16
            && i + 2 < data.len()
            && data[i] == b'0'
            && (data[i + 1] == b'x' || data[i + 1] == b'X')
            && (data[i + 2] as char).is_ascii_hexdigit()
        {
            i += 2;
        }
        let digits_start = i;
        let mut mag: u128 = 0;
        while i < data.len() {
            let d = match (data[i] as char).to_digit(base) {
                Some(d) => d as u128,
                None => break,
            };
            mag = mag.saturating_mul(base as u128).saturating_add(d).min(u64::MAX as u128);
            i += 1;
        }
        if i == digits_start {
            return None;
        }
        let v = mag as i128;
        Some((if neg { -v } else { v }, i as i32))
    }

    fn scan_float_span(&self) -> Option<(f64, i32)> {
        let data = self.peek_span();
        let mut i = 0usize;
        while i < data.len() && c_isspace(data[i]) {
            i += 1;
        }
        let start = i;
        if i < data.len() && (data[i] == b'+' || data[i] == b'-') {
            i += 1;
        }
        // inf / infinity / nan (strtod words), case-insensitive
        let rest_lower: String = data[i..].iter().take(8).map(|b| b.to_ascii_lowercase() as char).collect();
        if rest_lower.starts_with("inf") {
            let mut end = i + 3;
            if rest_lower.starts_with("infinity") {
                end = i + 8;
            }
            let neg = data[start] == b'-';
            let v = if neg { f64::NEG_INFINITY } else { f64::INFINITY };
            return Some((v, end as i32));
        }
        if rest_lower.starts_with("nan") {
            return Some((f64::NAN, (i + 3) as i32));
        }
        let mut digits = 0usize;
        while i < data.len() && data[i].is_ascii_digit() {
            i += 1;
            digits += 1;
        }
        if i < data.len() && data[i] == b'.' {
            i += 1;
            while i < data.len() && data[i].is_ascii_digit() {
                i += 1;
                digits += 1;
            }
        }
        if digits == 0 {
            return None;
        }
        if i < data.len() && (data[i] == b'e' || data[i] == b'E') {
            let mut j = i + 1;
            if j < data.len() && (data[j] == b'+' || data[j] == b'-') {
                j += 1;
            }
            let exp_start = j;
            while j < data.len() && data[j].is_ascii_digit() {
                j += 1;
            }
            if j > exp_start {
                i = j;
            }
        }
        let text = std::str::from_utf8(&data[start..i]).ok()?;
        let v: f64 = text.parse().ok()?;
        Some((v, i as i32))
    }

    fn scan_i64(&mut self) -> Option<i64> {
        match self.scan_int_span(10) {
            Some((v, consumed)) => {
                self.m_get += consumed;
                Some(v.clamp(i64::MIN as i128, i64::MAX as i128) as i64)
            }
            None => None,
        }
    }
    fn scan_u64(&mut self) -> Option<u64> {
        match self.scan_int_span(10) {
            Some((v, consumed)) => {
                self.m_get += consumed;
                Some(v as u64)
            }
            None => None,
        }
    }
    fn scan_i32(&mut self) -> Option<i32> {
        self.scan_i64().map(|v| v.clamp(i32::MIN as i64, i32::MAX as i64) as i32)
    }
    fn scan_u32(&mut self) -> Option<u32> {
        self.scan_u64().map(|v| (v & 0xFFFF_FFFF) as u32)
    }
    fn scan_hex_i32(&mut self) -> Option<i32> {
        match self.scan_int_span(16) {
            Some((v, consumed)) => {
                self.m_get += consumed;
                Some(v as i32)
            }
            None => None,
        }
    }
    fn scan_f64(&mut self) -> Option<f64> {
        match self.scan_float_span() {
            Some((v, consumed)) => {
                self.m_get += consumed;
                Some(v)
            }
            None => None,
        }
    }

    pub fn get_char(&mut self) -> u8 {
        if self.check_get(1) {
            let c = self.byte_at(self.m_get);
            self.m_get += 1;
            c
        } else {
            0
        }
    }

    pub fn get_uint8(&mut self) -> u8 {
        if !self.is_text() {
            if self.check_get(1) {
                let v = self.byte_at(self.m_get);
                self.m_get += 1;
                v
            } else {
                0
            }
        } else {
            self.scan_u32().map(|v| v as u8).unwrap_or(0)
        }
    }
    pub fn get_short(&mut self) -> i16 {
        if !self.is_text() {
            if self.check_get(2) {
                let v = self.decode_u16(self.m_get) as i16;
                self.m_get += 2;
                v
            } else {
                0
            }
        } else {
            self.scan_i32().map(|v| v as i16).unwrap_or(0)
        }
    }
    pub fn get_unsigned_short(&mut self) -> u16 {
        if !self.is_text() {
            if self.check_get(2) {
                let v = self.decode_u16(self.m_get);
                self.m_get += 2;
                v
            } else {
                0
            }
        } else {
            self.scan_u32().map(|v| v as u16).unwrap_or(0)
        }
    }
    pub fn get_int(&mut self) -> i32 {
        if !self.is_text() {
            if self.check_get(4) {
                let v = self.decode_u32(self.m_get) as i32;
                self.m_get += 4;
                v
            } else {
                0
            }
        } else {
            self.scan_i32().unwrap_or(0)
        }
    }
    pub fn get_int_hex(&mut self) -> i32 {
        if !self.is_text() {
            self.get_int()
        } else {
            self.scan_hex_i32().unwrap_or(0)
        }
    }
    pub fn get_unsigned_int(&mut self) -> u32 {
        if !self.is_text() {
            if self.check_get(4) {
                let v = self.decode_u32(self.m_get);
                self.m_get += 4;
                v
            } else {
                0
            }
        } else {
            self.scan_u32().unwrap_or(0)
        }
    }
    pub fn get_int16(&mut self) -> i16 {
        self.get_short()
    }
    pub fn get_unsigned_int64(&mut self) -> u64 {
        if !self.is_text() {
            if self.check_get(8) {
                let v = self.decode_u64(self.m_get);
                self.m_get += 8;
                v
            } else {
                0
            }
        } else {
            self.scan_u64().unwrap_or(0)
        }
    }
    pub fn get_int64(&mut self) -> i64 {
        if !self.is_text() {
            if self.check_get(8) {
                let v = self.decode_u64(self.m_get) as i64;
                self.m_get += 8;
                v
            } else {
                0
            }
        } else {
            self.scan_i64().unwrap_or(0)
        }
    }
    pub fn get_float(&mut self) -> f32 {
        if !self.is_text() {
            if self.check_get(4) {
                let v = f32::from_bits(self.decode_u32(self.m_get));
                self.m_get += 4;
                v
            } else {
                0.0
            }
        } else {
            self.scan_f64().map(|v| v as f32).unwrap_or(0.0)
        }
    }
    pub fn get_double(&mut self) -> f64 {
        if !self.is_text() {
            if self.check_get(8) {
                let v = f64::from_bits(self.decode_u64(self.m_get));
                self.m_get += 8;
                v
            } else {
                0.0
            }
        } else {
            self.scan_f64().unwrap_or(0.0)
        }
    }

    // ---------------- typed put ----------------

    fn put_tabs(&mut self) {
        let n = if self.m_flags & AUTO_TABS_DISABLED != 0 { 0 } else { self.m_n_tab };
        for _ in 0..n {
            self.put_raw_bytes(&[b'\t']);
        }
    }

    pub fn push_tab(&mut self) {
        self.m_n_tab = self.m_n_tab.wrapping_add(1);
    }
    pub fn pop_tab(&mut self) {
        if self.m_n_tab > 0 {
            self.m_n_tab -= 1;
        }
    }
    pub fn enable_tabs(&mut self, enable: bool) {
        if enable {
            self.m_flags &= !AUTO_TABS_DISABLED;
        } else {
            self.m_flags |= AUTO_TABS_DISABLED;
        }
    }

    pub fn put_char(&mut self, c: u8) {
        if self.was_last_character_cr() {
            self.put_tabs();
        }
        self.put_raw_bytes(&[c]);
    }

    fn put_typed_int(&mut self, text: String, bin: &[u8]) {
        if !self.is_text() {
            self.put_raw_bytes(bin);
        } else {
            self.put_string(&text);
        }
    }

    pub fn put_uint8(&mut self, v: u8) {
        if !self.is_text() {
            self.put_raw_bytes(&[v]);
        } else {
            self.put_string(&fmt_int_text(v as i128));
        }
    }
    pub fn put_short(&mut self, v: i16) {
        let b = self.encode_u16(v as u16);
        self.put_typed_int(fmt_int_text(v as i128), &b);
    }
    pub fn put_unsigned_short(&mut self, v: u16) {
        let b = self.encode_u16(v);
        self.put_typed_int(fmt_int_text(v as i128), &b);
    }
    pub fn put_int(&mut self, v: i32) {
        let b = self.encode_u32(v as u32);
        self.put_typed_int(fmt_int_text(v as i128), &b);
    }
    pub fn put_unsigned_int(&mut self, v: u32) {
        let b = self.encode_u32(v);
        self.put_typed_int(fmt_int_text(v as i128), &b);
    }
    pub fn put_int16(&mut self, v: i16) {
        self.put_short(v)
    }
    pub fn put_unsigned_int64(&mut self, v: u64) {
        let b = self.encode_u64(v);
        // CNumStr uint64 via %llu == Display; i128 would overflow, use u64 text.
        if !self.is_text() {
            self.put_raw_bytes(&b);
        } else {
            self.put_string(&v.to_string());
        }
    }
    pub fn put_int64(&mut self, v: i64) {
        let b = self.encode_u64(v as u64);
        self.put_typed_int(fmt_int_text(v as i128), &b);
    }
    pub fn put_float(&mut self, v: f32) {
        if !self.is_text() {
            let b = self.encode_u32(v.to_bits());
            self.put_raw_bytes(&b);
        } else {
            self.put_string(&fmt_float_text(v as f64));
        }
    }
    pub fn put_double(&mut self, v: f64) {
        if !self.is_text() {
            let b = self.encode_u64(v.to_bits());
            self.put_raw_bytes(&b);
        } else {
            self.put_string(&fmt_float_text(v));
        }
    }

    /// `PutString(pString)` with C null semantics via `put_string_opt`.
    pub fn put_string(&mut self, s: &str) {
        self.put_string_opt(Some(s));
    }

    pub fn put_string_opt(&mut self, s: Option<&str>) {
        if !self.is_text() {
            match s {
                Some(s) => {
                    let mut bytes = Vec::with_capacity(s.len() + 1);
                    bytes.extend_from_slice(s.as_bytes());
                    bytes.push(0);
                    self.put(&bytes);
                }
                None => self.put_raw_bytes(&[0]),
            }
            return;
        }
        let Some(mut rest) = s else { return };
        let tab_count = if self.m_flags & AUTO_TABS_DISABLED != 0 { 0 } else { self.m_n_tab };
        if tab_count > 0 {
            if self.was_last_character_cr() {
                self.put_tabs();
            }
            while let Some(idx) = rest.find('\n') {
                let (seg, after) = rest.split_at(idx + 1);
                self.put(seg.as_bytes());
                rest = after;
                if rest.is_empty() {
                    break;
                }
                self.put_tabs();
            }
        }
        if !rest.is_empty() {
            self.put(rest.as_bytes());
        }
    }

    /// `PutStringWithoutNull(pString)`: never appends NUL (either mode).
    pub fn put_string_without_null(&mut self, s: &str) {
        self.put(s.as_bytes());
    }
    pub fn put_string_without_null_opt(&mut self, s: Option<&str>) {
        if let Some(s) = s {
            self.put(s.as_bytes());
        }
    }

    fn put_delimited_char_internal(&mut self, conv: &CUtlCharConversion, c: u8) {
        let l = conv.get_conversion_length(c);
        if l == 0 {
            self.put_char(c);
        } else {
            self.put_char(conv.get_escape_char());
            let repl = conv.get_conversion_string(c).as_bytes().to_vec();
            self.put(&repl);
        }
    }

    pub fn put_delimited_char(&mut self, conv: Option<&CUtlCharConversion>, c: u8) {
        match conv {
            Some(conv) if self.is_text() => self.put_delimited_char_internal(conv, c),
            _ => self.put_char(c),
        }
    }

    pub fn put_delimited_string(&mut self, conv: Option<&CUtlCharConversion>, s: Option<&str>) {
        let conv = match conv {
            Some(c) if self.is_text() => c,
            _ => {
                self.put_string_opt(s);
                return;
            }
        };
        if self.was_last_character_cr() {
            self.put_tabs();
        }
        let delim: Vec<u8> = conv.get_delimiter().as_bytes().to_vec();
        self.put(&delim);
        if let Some(s) = s {
            for &b in s.as_bytes() {
                self.put_delimited_char_internal(conv, b);
            }
        }
        if self.was_last_character_cr() {
            self.put_tabs();
        }
        self.put(&delim);
    }

    // ---------------- printf / scanf ----------------

    /// `Printf(fmt, ...)`: Rust format args; truncated to 2047 bytes (C
    /// `temp[2048]` behaviour). Writes via `put_string` (NUL in binary).
    pub fn printf(&mut self, args: fmt::Arguments) {
        let mut text = format!("{}", args);
        if text.len() > 2047 {
            let mut cut = 2047;
            while cut > 0 && !text.is_char_boundary(cut) {
                cut -= 1;
            }
            text.truncate(cut);
        }
        self.put_string(&text);
    }
    pub fn va_printf(&mut self, args: fmt::Arguments) {
        self.printf(args)
    }

    /// `Scanf(fmt, ...)` / `VaScanf`: text mode only. Returns conversions.
    pub fn va_scanf(&mut self, fmt: &str, targets: &mut [ScanTarget]) -> i32 {
        if self.m_error != 0 || !self.is_text() {
            return 0;
        }
        let f = fmt.as_bytes();
        let mut i = 0usize;
        let mut scanned: i32 = 0;
        let mut next_target = 0usize;
        while i < f.len() {
            if self.m_get >= self.m_n_max_put {
                self.m_error |= GET_OVERFLOW_BIT;
                break;
            }
            let c = f[i];
            i += 1;
            match c {
                b' ' => self.eat_white_space(),
                b'%' => {
                    if i >= f.len() {
                        return scanned;
                    }
                    // %lld / %llu extension (C returns via default arm).
                    let mut long_long = false;
                    if f[i] == b'l' && i + 1 < f.len() && f[i + 1] == b'l' {
                        long_long = true;
                        i += 2;
                        if i >= f.len() {
                            return scanned;
                        }
                    }
                    let ty = f[i];
                    i += 1;
                    if next_target >= targets.len() {
                        return scanned;
                    }
                    let target = &mut targets[next_target];
                    next_target += 1;
                    match (ty, long_long) {
                        (b'c', false) => {
                            let ScanTarget::Char(ch) = target else { return scanned };
                            if self.check_peek_get(0, 1) {
                                **ch = self.byte_at(self.m_get);
                                self.m_get += 1;
                            } else {
                                **ch = 0;
                                return scanned;
                            }
                        }
                        (b'i', false) | (b'd', false) => {
                            let ScanTarget::Int(v) = target else { return scanned };
                            match self.scan_i64() {
                                Some(x) => **v = x.clamp(i32::MIN as i64, i32::MAX as i64) as i32,
                                None => {
                                    **v = 0;
                                    return scanned;
                                }
                            }
                        }
                        (b'x', false) => match target {
                            ScanTarget::Hex(v) => match self.scan_hex_i32() {
                                Some(x) => **v = x,
                                None => {
                                    **v = 0;
                                    return scanned;
                                }
                            },
                            ScanTarget::UInt(v) => match self.scan_hex_i32() {
                                Some(x) => **v = x as u32,
                                None => {
                                    **v = 0;
                                    return scanned;
                                }
                            },
                            _ => return scanned,
                        },
                        (b'u', false) => {
                            let ScanTarget::UInt(v) = target else { return scanned };
                            match self.scan_u64() {
                                Some(x) => **v = (x & 0xFFFF_FFFF) as u32,
                                None => {
                                    **v = 0;
                                    return scanned;
                                }
                            }
                        }
                        (b'f', false) => {
                            let ScanTarget::Float(v) = target else { return scanned };
                            match self.scan_f64() {
                                Some(x) => **v = x as f32,
                                None => {
                                    **v = 0.0;
                                    return scanned;
                                }
                            }
                        }
                        (b'f', true) => {
                            let ScanTarget::Double(v) = target else { return scanned };
                            match self.scan_f64() {
                                Some(x) => **v = x,
                                None => {
                                    **v = 0.0;
                                    return scanned;
                                }
                            }
                        }
                        (b'd', true) | (b'i', true) => {
                            let ScanTarget::Int64(v) = target else { return scanned };
                            match self.scan_i64() {
                                Some(x) => **v = x,
                                None => {
                                    **v = 0;
                                    return scanned;
                                }
                            }
                        }
                        (b'u', true) => {
                            let ScanTarget::UInt64(v) = target else { return scanned };
                            match self.scan_u64() {
                                Some(x) => **v = x,
                                None => {
                                    **v = 0;
                                    return scanned;
                                }
                            }
                        }
                        (b's', false) => {
                            let ScanTarget::Str(s) = target else { return scanned };
                            // C: GetString(s, INT_MAX); conversion counts even
                            // when GetString reports truncation/failure.
                            let dest: &mut [u8] = s;
                            let _ = self.get_string(dest);
                        }
                        _ => {
                            debug_assert!(false, "unimplemented scanf type");
                            return scanned;
                        }
                    }
                    scanned += 1;
                }
                _ => {
                    if !self.check_peek_get(0, 1) {
                        return scanned;
                    }
                    if c != self.byte_at(self.m_get) {
                        return scanned;
                    }
                    self.m_get += 1;
                }
            }
        }
        scanned
    }

    pub fn scanf(&mut self, fmt: &str, targets: &mut [ScanTarget]) -> i32 {
        self.va_scanf(fmt, targets)
    }

    // ---------------- token search / parse ----------------

    /// `GetToken(pToken)`: case-insensitive search, cursor ends past token,
    /// or restored to the start on failure.
    pub fn get_token(&mut self, token: &str) -> bool {
        if token.is_empty() {
            return true;
        }
        let start = self.m_get;
        let needle: Vec<u8> = token.bytes().map(|b| b.to_ascii_lowercase()).collect();
        let end = self.m_n_max_put.min(self.memory.num_allocated());
        if end >= start && start >= 0 {
            let hay: Vec<u8> = self.base()[start as usize..end as usize]
                .iter()
                .map(|b| b.to_ascii_lowercase())
                .collect();
            if hay.len() >= needle.len() {
                if let Some(pos) = hay.windows(needle.len()).position(|w| w == needle.as_slice()) {
                    self.seek_get(SeekType::SEEK_CURRENT, (pos + needle.len()) as i32);
                    return true;
                }
            }
        }
        self.seek_get(SeekType::SEEK_HEAD, start);
        false
    }

    /// `ParseToken(startDelim, endDelim, pString, nMaxLen)` (text mode).
    /// On failure the get cursor is restored and dest[0] := 0.
    pub fn parse_token(&mut self, starting_delim: Option<&str>, ending_delim: &str, dest: &mut [u8]) -> bool {
        if dest.is_empty() || ending_delim.is_empty() {
            return false;
        }
        let start_get = self.m_get;
        let fail = |buf: &mut CUtlBuffer, dest: &mut [u8]| -> bool {
            buf.seek_get(SeekType::SEEK_HEAD, start_get);
            dest[0] = 0;
            false
        };
        self.eat_white_space();
        if let Some(start_delim) = starting_delim {
            for &sc in start_delim.as_bytes() {
                if !c_isspace(sc) {
                    if self.get_char().to_ascii_lowercase() != sc.to_ascii_lowercase() {
                        return fail(self, dest);
                    }
                } else {
                    self.eat_white_space();
                }
            }
        }
        self.eat_white_space();
        let token_start = self.m_get;
        if !self.get_token(ending_delim) {
            return fail(self, dest);
        }
        let current_get = self.m_get;
        let ending_len = ending_delim.len() as i32;
        let mut chars = (current_get - ending_len) - token_start;
        if chars >= dest.len() as i32 {
            chars = dest.len() as i32 - 1;
        }
        if chars > 0 {
            self.seek_get(SeekType::SEEK_HEAD, token_start);
            let take = chars as usize;
            self.get(&mut dest[..take]);
            if !self.is_valid() {
                return fail(self, dest);
            }
            let mut n = take;
            while n > 0 && c_isspace(dest[n - 1]) {
                n -= 1;
            }
            chars = n as i32;
        }
        if chars >= 0 {
            dest[chars as usize] = 0;
        }
        self.seek_get(SeekType::SEEK_HEAD, current_get);
        chars > 0
    }

    // ---------------- CRLF conversion ----------------

    /// `ConvertCRLF(outBuf)`: converts between CRLF and LF text buffers.
    /// Returns false (out untouched) when modes/types don't differ.
    pub fn convert_crlf(&mut self, out: &mut CUtlBuffer) -> bool {
        if !self.is_text() || !out.is_text() {
            return false;
        }
        if self.contains_crlf() == out.contains_crlf() {
            return false;
        }
        let n_in = self.m_n_max_put;
        out.purge();
        out.ensure_capacity(n_in);
        let from_crlf = self.contains_crlf();
        let get_pos = self.m_get;
        let put_pos = self.m_put;
        let mut get_delta: i32 = 0;
        let mut put_delta: i32 = 0;
        let data: Vec<u8> = self.base().iter().take(n_in.max(0) as usize).copied().collect();
        let mut curr: i32 = 0;
        while curr < n_in {
            if from_crlf {
                // find "\r\n" in data[curr..]
                let hay = &data[curr as usize..];
                match hay.windows(2).position(|w| w == b"\r\n") {
                    None => {
                        let rest: Vec<u8> = hay.to_vec();
                        out.put(&rest);
                        break;
                    }
                    Some(pos) => {
                        let n_bytes = pos as i32;
                        out.put(&hay[..pos]);
                        out.put_char(b'\n');
                        curr += n_bytes + 2;
                        if get_pos >= curr - 1 {
                            get_delta -= 1;
                        }
                        if put_pos >= curr - 1 {
                            put_delta -= 1;
                        }
                    }
                }
            } else {
                let hay = &data[curr as usize..];
                match hay.iter().position(|&b| b == b'\n') {
                    None => {
                        let rest: Vec<u8> = hay.to_vec();
                        out.put(&rest);
                        break;
                    }
                    Some(pos) => {
                        let n_bytes = pos as i32;
                        out.put(&hay[..pos]);
                        out.put_char(b'\r');
                        out.put_char(b'\n');
                        curr += n_bytes + 1;
                        if get_pos >= curr {
                            get_delta += 1;
                        }
                        if put_pos >= curr {
                            put_delta += 1;
                        }
                    }
                }
            }
        }
        out.seek_get(SeekType::SEEK_HEAD, get_pos + get_delta);
        out.seek_put(SeekType::SEEK_HEAD, put_pos + put_delta);
        true
    }

    /// Securely erase the whole allocation (C: `SecureZeroMemory`).
    pub fn secure_zero(&mut self) {
        if self.memory.is_read_only() {
            return;
        }
        for b in self.memory.as_slice_mut().iter_mut() {
            *b = 0;
        }
    }

    // ---------------- PascalCase aliases (C names) ----------------

    pub fn GetFlags(&self) -> u8 { self.get_flags() }
    pub fn SetBufferType(&mut self, t: bool, c: bool) { self.set_buffer_type(t, c) }
    pub fn EnsureCapacity(&mut self, n: i32) { self.ensure_capacity(n) }
    /// # Safety: same contract as `set_external_buffer`.
    /// # Safety
    /// `p` must reference `s.max(0)` valid, writable bytes for the buffer's
    /// whole lifetime. See [`CUtlBuffer::set_external_buffer`].
    pub unsafe fn SetExternalBuffer(&mut self, p: *mut u8, s: i32, ip: i32, f: u8) {
        // SAFETY: forwarded contract.
        unsafe { self.set_external_buffer(p, s, ip, f) }
    }
    /// # Safety: same contract as `set_read_only_buffer`.
    /// # Safety
    /// `p` must reference `s.max(0)` valid, readable bytes for the buffer's
    /// whole lifetime. See [`CUtlBuffer::set_read_only_buffer`].
    pub unsafe fn SetReadOnlyBuffer(&mut self, p: *const u8, s: i32) {
        // SAFETY: forwarded contract.
        unsafe { self.set_read_only_buffer(p, s) }
    }
    pub fn Clear(&mut self) { self.clear() }
    pub fn Purge(&mut self) { self.purge() }
    pub fn Swap(&mut self, b: &mut CUtlBuffer) { self.swap(b) }
    pub fn TakeOwnershipOfMemory(&mut self, m: &mut UtlMemoryU8) { self.take_ownership_of_memory(m) }
    pub fn ReleaseToMemory(&mut self, m: &mut UtlMemoryU8, p: &mut i32) { self.release_to_memory(m, p) }
    pub fn DetachAndClear(&mut self) -> *mut u8 { self.detach_and_clear() }
    pub fn CopyBuffer(&mut self, b: &CUtlBuffer) { self.copy_buffer(b) }
    pub fn GetChar(&mut self) -> u8 { self.get_char() }
    pub fn GetUint8(&mut self) -> u8 { self.get_uint8() }
    pub fn GetShort(&mut self) -> i16 { self.get_short() }
    pub fn GetUnsignedShort(&mut self) -> u16 { self.get_unsigned_short() }
    pub fn GetInt(&mut self) -> i32 { self.get_int() }
    pub fn GetIntHex(&mut self) -> i32 { self.get_int_hex() }
    pub fn GetUnsignedInt(&mut self) -> u32 { self.get_unsigned_int() }
    pub fn GetInt16(&mut self) -> i16 { self.get_int16() }
    pub fn GetUnsignedInt64(&mut self) -> u64 { self.get_unsigned_int64() }
    pub fn GetInt64(&mut self) -> i64 { self.get_int64() }
    pub fn GetFloat(&mut self) -> f32 { self.get_float() }
    pub fn GetDouble(&mut self) -> f64 { self.get_double() }
    pub fn GetString(&mut self, d: &mut [u8]) -> bool { self.get_string(d) }
    pub fn GetLine(&mut self, d: &mut [u8]) -> bool { self.get_line(d) }
    pub fn GetStringFast(&mut self) -> Option<&str> { self.get_string_fast() }
    pub fn Get(&mut self, d: &mut [u8]) -> bool { self.get(d) }
    pub fn GetUpTo(&mut self, d: &mut [u8]) -> i32 { self.get_up_to(d) }
    pub fn GetDelimitedString(&mut self, c: Option<&CUtlCharConversion>, d: &mut [u8]) {
        self.get_delimited_string(c, d)
    }
    pub fn GetDelimitedChar(&mut self, c: Option<&CUtlCharConversion>) -> u8 { self.get_delimited_char(c) }
    pub fn PeekStringLength(&mut self) -> i32 { self.peek_string_length() }
    pub fn PeekDelimitedStringLength(&mut self, c: Option<&CUtlCharConversion>, a: bool) -> i32 {
        self.peek_delimited_string_length(c, a)
    }
    pub fn Scanf(&mut self, f: &str, t: &mut [ScanTarget]) -> i32 { self.scanf(f, t) }
    pub fn VaScanf(&mut self, f: &str, t: &mut [ScanTarget]) -> i32 { self.va_scanf(f, t) }
    pub fn EatWhiteSpace(&mut self) { self.eat_white_space() }
    pub fn EatWhiteSpaceNoOverflow(&mut self) { self.eat_white_space_no_overflow() }
    pub fn EatCPPComment(&mut self) -> bool { self.eat_cpp_comment() }
    pub fn ParseToken(&mut self, s: Option<&str>, e: &str, d: &mut [u8]) -> bool { self.parse_token(s, e, d) }
    pub fn GetToken(&mut self, t: &str) -> bool { self.get_token(t) }
    pub fn PutChar(&mut self, c: u8) { self.put_char(c) }
    pub fn PutUint8(&mut self, v: u8) { self.put_uint8(v) }
    pub fn PutShort(&mut self, v: i16) { self.put_short(v) }
    pub fn PutUnsignedShort(&mut self, v: u16) { self.put_unsigned_short(v) }
    pub fn PutInt(&mut self, v: i32) { self.put_int(v) }
    pub fn PutUnsignedInt(&mut self, v: u32) { self.put_unsigned_int(v) }
    pub fn PutInt16(&mut self, v: i16) { self.put_int16(v) }
    pub fn PutUnsignedInt64(&mut self, v: u64) { self.put_unsigned_int64(v) }
    pub fn PutInt64(&mut self, v: i64) { self.put_int64(v) }
    pub fn PutFloat(&mut self, v: f32) { self.put_float(v) }
    pub fn PutDouble(&mut self, v: f64) { self.put_double(v) }
    pub fn PutString(&mut self, s: &str) { self.put_string(s) }
    pub fn PutStringWithoutNull(&mut self, s: &str) { self.put_string_without_null(s) }
    pub fn Put(&mut self, s: &[u8]) { self.put(s) }
    pub fn PutDelimitedString(&mut self, c: Option<&CUtlCharConversion>, s: Option<&str>) {
        self.put_delimited_string(c, s)
    }
    pub fn PutDelimitedChar(&mut self, c: Option<&CUtlCharConversion>, ch: u8) { self.put_delimited_char(c, ch) }
    pub fn Printf(&mut self, a: fmt::Arguments) { self.printf(a) }
    pub fn VaPrintf(&mut self, a: fmt::Arguments) { self.va_printf(a) }
    pub fn PeekPut(&mut self, offset: i32) -> Option<&mut u8> { self.peek_put(offset) }
    pub fn PeekGet(&self) -> Option<&u8> { self.peek_get() }
    pub fn PeekGetOffset(&self, o: i32) -> Option<&u8> { self.peek_get_offset(o) }
    pub fn ReservePut(&mut self, n: i32) -> Option<&mut [u8]> { self.reserve_put(n) }
    pub fn GetBytesRemaining(&self) -> i32 { self.get_bytes_remaining() }
    pub fn TellPut(&self) -> i32 { self.tell_put() }
    pub fn TellGet(&self) -> i32 { self.tell_get() }
    pub fn TellMaxPut(&self) -> i32 { self.tell_max_put() }
    pub fn SeekPut(&mut self, t: SeekType, o: i32) { self.seek_put(t, o) }
    pub fn SeekGet(&mut self, t: SeekType, o: i32) -> bool { self.seek_get(t, o) }
    pub fn Base(&self) -> &[u8] { self.base() }
    pub fn String(&self) -> &str { self.string() }
    pub fn CopyToString(&self, s: &mut String) { self.copy_to_string(s) }
    pub fn Size(&self) -> i32 { self.size() }
    pub fn SizeAllocated(&self) -> i32 { self.size_allocated() }
    pub fn IsText(&self) -> bool { self.is_text() }
    pub fn IsExternallyAllocated(&self) -> bool { self.is_externally_allocated() }
    pub fn IsGrowable(&self) -> bool { self.is_growable() }
    pub fn IsValid(&self) -> bool { self.is_valid() }
    pub fn ContainsCRLF(&self) -> bool { self.contains_crlf() }
    pub fn IsReadOnly(&self) -> bool { self.is_read_only() }
    pub fn ConvertCRLF(&mut self, o: &mut CUtlBuffer) -> bool { self.convert_crlf(o) }
    pub fn PushTab(&mut self) { self.push_tab() }
    pub fn PopTab(&mut self) { self.pop_tab() }
    pub fn EnableTabs(&mut self, e: bool) { self.enable_tabs(e) }
    pub fn SecureZero(&mut self) { self.secure_zero() }
    pub fn SetOverflowFuncs(&mut self, g: Option<UtlBufferOverflowFunc>, p: Option<UtlBufferOverflowFunc>) {
        self.set_overflow_funcs(g, p)
    }
}

impl Default for CUtlBuffer {
    fn default() -> Self {
        Self::new(0, 0, 0)
    }
}

impl fmt::Debug for CUtlBuffer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CUtlBuffer")
            .field("flags", &self.m_flags)
            .field("get", &self.m_get)
            .field("put", &self.m_put)
            .field("max_put", &self.m_n_max_put)
            .field("error", &self.m_error)
            .field("alloc", &self.memory.num_allocated())
            .field("valid", &self.is_valid())
            .finish()
    }
}

/// `Printf` as a macro: `utl_printf!(buf, "x={}", 1)`.
#[macro_export]
macro_rules! utl_printf {
    ($buf:expr, $($a:tt)*) => {
        $buf.printf(format_args!($($a)*))
    };
}

// ===========================================================================
// Tests
// ===========================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn binary_roundtrip_typed() {
        let mut b = CUtlBuffer::new(0, 0, 0);
        b.put_char(b'A');
        b.put_uint8(0xFF);
        b.put_short(-1234);
        b.put_unsigned_short(0xABCD);
        b.put_int(-123456);
        b.put_unsigned_int(0xDEADBEEF);
        b.put_int16(-7);
        b.put_unsigned_int64(0x1122_3344_5566_7788);
        b.put_int64(-42);
        b.put_float(2.5);
        b.put_double(-3.25);
        b.put_string("hello");
        b.put_string_without_null("raw");
        b.put(&[1, 2, 3]);

        assert_eq!(b.get_char(), b'A');
        assert_eq!(b.get_uint8(), 0xFF);
        assert_eq!(b.get_short(), -1234);
        assert_eq!(b.get_unsigned_short(), 0xABCD);
        assert_eq!(b.get_int(), -123456);
        assert_eq!(b.get_unsigned_int(), 0xDEADBEEF);
        assert_eq!(b.get_int16(), -7);
        assert_eq!(b.get_unsigned_int64(), 0x1122_3344_5566_7788);
        assert_eq!(b.get_int64(), -42);
        assert_eq!(b.get_float(), 2.5);
        assert_eq!(b.get_double(), -3.25);
        let mut s = [0u8; 16];
        assert!(b.get_string(&mut s));
        assert_eq!(&s[..5], b"hello");
        let mut r = [0u8; 3];
        assert!(b.get(&mut r));
        assert_eq!(r, *b"raw");
        let mut r2 = [0u8; 3];
        assert!(b.get(&mut r2));
        assert_eq!(r2, [1, 2, 3]);
        assert!(b.is_valid());
    }

    #[test]
    fn text_roundtrip_typed() {
        let mut b = CUtlBuffer::new(0, 0, TEXT_BUFFER);
        b.put_int(-55);
        b.put_char(b' ');
        b.put_unsigned_int(77);
        b.put_char(b' ');
        b.put_float(1.5);
        b.put_char(b' ');
        b.put_double(-2.25);
        b.put_char(b' ');
        b.put_int64(-9000000000);
        b.put_char(b' ');
        b.put_string("word");
        b.seek_get(SeekType::SEEK_HEAD, 0);
        assert_eq!(b.get_int(), -55);
        assert_eq!(b.get_unsigned_int(), 77);
        assert_eq!(b.get_float(), 1.5);
        assert_eq!(b.get_double(), -2.25);
        assert_eq!(b.get_int64(), -9000000000);
        let mut s = [0u8; 16];
        assert!(b.get_string(&mut s));
        assert_eq!(&s[..4], b"word");
    }

    #[test]
    fn endian_flags() {
        let mut le = CUtlBuffer::new(0, 0, LITTLE_ENDIAN_BUFFER);
        le.put_int(0x01020304);
        le.put_short(0x0506);
        assert_eq!(&le.base()[..6], &[4, 3, 2, 1, 6, 5]);

        let mut be = CUtlBuffer::new(0, 0, BIG_ENDIAN_BUFFER);
        be.put_int(0x01020304);
        be.put_short(0x0506);
        assert_eq!(&be.base()[..6], &[1, 2, 3, 4, 5, 6]);
        be.seek_get(SeekType::SEEK_HEAD, 0);
        assert_eq!(be.get_int(), 0x01020304);
        assert_eq!(be.get_short(), 0x0506);
    }

    #[test]
    fn grow_and_seek() {
        let mut b = CUtlBuffer::new(0, 0, 0);
        for i in 0..1000u32 {
            b.put_uint8(i as u8);
        }
        assert!(b.size_allocated() >= 1000);
        assert_eq!(b.tell_put(), 1000);
        assert_eq!(b.get_bytes_remaining(), 1000);
        b.seek_get(SeekType::SEEK_HEAD, 999);
        assert_eq!(b.get_uint8(), 231); // 999 mod 256
        assert!(b.seek_get(SeekType::SEEK_CURRENT, -1));
        assert_eq!(b.tell_get(), 999);
        // overwrite in place
        b.seek_put(SeekType::SEEK_HEAD, 0);
        b.put_uint8(42);
        b.seek_get(SeekType::SEEK_HEAD, 0);
        assert_eq!(b.get_uint8(), 42);
        // read past end -> invalid, sticks
        b.seek_get(SeekType::SEEK_HEAD, 1000); // == max_put: nothing left
        assert_eq!(b.get_uint8(), 0);
    }

    #[test]
    fn overflow_invalid_sticky() {
        let mut b = CUtlBuffer::new(0, 0, 0);
        b.put(&[1, 2, 3]);
        b.seek_get(SeekType::SEEK_HEAD, 0);
        let mut d = [0u8; 4];
        assert!(!b.get(&mut d));
        assert!(!b.is_valid());
        // seek back to a valid position clears GET_OVERFLOW only
        assert!(b.seek_get(SeekType::SEEK_HEAD, 0));
        assert!(b.is_valid());
        assert!(b.get(&mut d[..3]));
    }

    #[test]
    fn peek_and_get_line() {
        let mut b = CUtlBuffer::new(0, 0, TEXT_BUFFER);
        b.put_string("hello world\nsecond line\n");
        b.seek_get(SeekType::SEEK_HEAD, 0);
        assert_eq!(b.peek_string_length(), 6); // "hello" + space
        let mut line = [0u8; 32];
        assert!(b.get_line(&mut line));
        let end = line.iter().position(|&x| x == 0).unwrap();
        assert_eq!(&line[..end], b"hello world");
        let mut line2 = [0u8; 32];
        assert!(b.get_line(&mut line2));
        let end2 = line2.iter().position(|&x| x == 0).unwrap();
        assert_eq!(&line2[..end2], b"second line");
    }

    #[test]
    fn cpp_comment_and_tokens() {
        let mut b = CUtlBuffer::new(0, 0, TEXT_BUFFER);
        b.put_string("// comment\n{ key value } rest");
        b.seek_get(SeekType::SEEK_HEAD, 0);
        assert!(b.eat_cpp_comment());
        assert_eq!(b.get_char(), b'{');
        b.seek_get(SeekType::SEEK_HEAD, 11); // position of '{' after "// comment\n"
        let mut tok = [0u8; 16];
        assert!(b.parse_token(Some("{"), "}", &mut tok));
        let end = tok.iter().position(|&x| x == 0).unwrap();
        assert_eq!(&tok[..end], b"key value");
        // get_token case-insensitive, cursor restored on failure
        let before = b.tell_get();
        assert!(!b.get_token("zzz"));
        assert_eq!(b.tell_get(), before);
        assert!(b.get_token("REST"));
    }

    #[test]
    fn delimited_cstring_roundtrip() {
        let conv = get_cstring_char_conversion();
        let mut b = CUtlBuffer::new(0, 0, TEXT_BUFFER);
        b.put_delimited_string(Some(conv), Some("a\"b\nc\\d"));
        assert_eq!(b.string(), "\"a\\\"b\\nc\\\\d\"");
        b.seek_get(SeekType::SEEK_HEAD, 0);
        // C semantics: actual-size count = decoded chars + terminating NUL
        // ("a\"b\nc\\d" decodes to 7 chars) => 8; raw form counts escapes too.
        assert_eq!(b.peek_delimited_string_length(Some(conv), true), 8);
        assert_eq!(b.peek_delimited_string_length(Some(conv), false), 13);
        let mut out = [0u8; 32];
        b.get_delimited_string(Some(conv), &mut out);
        let end = out.iter().position(|&x| x == 0).unwrap();
        assert_eq!(&out[..end], b"a\"b\nc\\d");
    }

    #[test]
    fn noesc_conversion() {
        let conv = get_no_esc_char_conversion();
        let mut b = CUtlBuffer::new(0, 0, TEXT_BUFFER);
        b.put_delimited_string(Some(conv), Some("plain"));
        assert_eq!(b.string(), "\"plain\"");
        b.seek_get(SeekType::SEEK_HEAD, 0);
        let mut out = [0u8; 16];
        b.get_delimited_string(Some(conv), &mut out);
        let end = out.iter().position(|&x| x == 0).unwrap();
        assert_eq!(&out[..end], b"plain");
    }

    #[test]
    fn tabs_pretty_print() {
        let mut b = CUtlBuffer::new(0, 0, TEXT_BUFFER);
        b.push_tab();
        b.put_string("a\nb\nc");
        assert_eq!(b.string(), "a\n\tb\n\tc");
        b.pop_tab();
        b.put_string("\nd");
        assert_eq!(b.string(), "a\n\tb\n\tc\nd");
        // PutChar after newline also emits tabs
        let mut b2 = CUtlBuffer::new(0, 0, TEXT_BUFFER);
        b2.push_tab();
        b2.put_char(b'x');
        b2.put_char(b'\n');
        b2.put_char(b'y');
        assert_eq!(b2.string(), "x\n\ty");
        b2.enable_tabs(false);
        b2.put_char(b'\n');
        b2.put_char(b'z');
        assert_eq!(b2.string(), "x\n\ty\nz");
    }

    #[test]
    fn printf_and_scanf() {
        let mut b = CUtlBuffer::new(0, 0, TEXT_BUFFER);
        utl_printf!(b, "{} {} {}", -7, 2.5f64, "hi");
        b.put_char(b'\n');
        // scanf: "%d %f %s"
        b.seek_get(SeekType::SEEK_HEAD, 0);
        let (mut iv, mut fv, mut buf) = (0i32, 0f32, [0u8; 16]);
        let n = b.scanf(
            "%d %f %s",
            &mut [
                ScanTarget::Int(&mut iv),
                ScanTarget::Float(&mut fv),
                ScanTarget::Str(&mut buf),
            ],
        );
        assert_eq!(n, 3);
        assert_eq!(iv, -7);
        assert_eq!(fv, 2.5);
        assert_eq!(&buf[..2], b"hi");
        // literal mismatch stops scan
        b.seek_get(SeekType::SEEK_HEAD, 0);
        let mut iv2 = 0i32;
        let n2 = b.scanf("%d;", &mut [ScanTarget::Int(&mut iv2)]);
        assert_eq!(n2, 1);
        assert_eq!(iv2, -7);
    }

    #[test]
    fn convert_crlf_both_ways() {
        let mut src = CUtlBuffer::new(0, 0, TEXT_BUFFER | CONTAINS_CRLF);
        src.put_string_without_null("a\r\nb\r\nc");
        let mut dst = CUtlBuffer::new(0, 0, TEXT_BUFFER);
        assert!(src.convert_crlf(&mut dst));
        assert_eq!(dst.string(), "a\nb\nc");

        let mut back = CUtlBuffer::new(0, 0, TEXT_BUFFER | CONTAINS_CRLF);
        assert!(dst.convert_crlf(&mut back));
        assert_eq!(back.string(), "a\r\nb\r\nc");
        // same-type conversion is a no-op false
        let mut same = CUtlBuffer::new(0, 0, TEXT_BUFFER);
        assert!(!dst.convert_crlf(&mut same));
    }

    #[test]
    fn external_and_readonly() {
        let mut ext = [0u8; 8];
        let mut b = CUtlBuffer::new(0, 0, 0);
        b.set_external_buffer_slice(&mut ext, 0, 0);
        b.put(&[9, 8, 7]);
        assert_eq!(&ext[..3], &[9, 8, 7]);
        assert!(b.is_externally_allocated());
        // non-growable external overflows instead of reallocating
        b.seek_put(SeekType::SEEK_HEAD, 8);
        b.put_uint8(1);
        assert!(!b.is_valid());

        let data = b"ro-data";
        let mut ro = CUtlBuffer::from_buffer_copy(data, READ_ONLY);
        assert!(ro.is_read_only());
        assert_eq!(ro.tell_put(), 7);
        let mut out = [0u8; 7];
        assert!(ro.get(&mut out));
        assert_eq!(&out, b"ro-data");
        ro.put_uint8(1); // read-only: refused, no error bit from CheckPut early-out
        assert_eq!(ro.tell_put(), 7);
    }

    #[test]
    fn external_growable_converts() {
        let mut ext = [0u8; 4];
        let mut b = CUtlBuffer::new(0, 0, 0);
        b.set_external_buffer_slice(&mut ext, 0, EXTERNAL_GROWABLE);
        b.put(&[1, 2, 3, 4, 5, 6, 7, 8]);
        assert!(b.is_valid());
        assert!(!b.is_externally_allocated());
        assert_eq!(&b.base()[..8], &[1, 2, 3, 4, 5, 6, 7, 8]);
    }

    #[test]
    fn swap_clear_purge_detach() {
        let mut a = CUtlBuffer::new(0, 0, 0);
        a.put(&[1, 2]);
        let mut b = CUtlBuffer::new(0, 0, 0);
        b.Swap(&mut a);
        assert_eq!(a.tell_put(), 0);
        assert_eq!(b.tell_put(), 2);
        b.Clear();
        assert_eq!(b.tell_put(), 0);
        assert_eq!(b.tell_max_put(), 0);
        b.put(&[5, 6, 7]);
        let ptr = b.DetachAndClear();
        assert!(!ptr.is_null());
        // SAFETY: detach leaked a 32-byte-min allocation holding 5,6,7,...
        unsafe {
            assert_eq!(*ptr, 5);
            assert_eq!(*ptr.add(1), 6);
            assert_eq!(*ptr.add(2), 7);
        }
        b.purge();
        assert_eq!(b.size_allocated(), 0);
    }

    #[test]
    fn get_up_to_and_fast_string() {
        let mut b = CUtlBuffer::new(0, 0, 0);
        b.put_string("fast");
        b.put_string("second");
        b.seek_get(SeekType::SEEK_HEAD, 0);
        assert_eq!(b.get_string_fast(), Some("fast"));
        let mut out = [0u8; 4];
        assert_eq!(b.get_up_to(&mut out), 4);
        assert_eq!(&out, b"seco");
    }

    #[test]
    fn char_conversion_generic() {
        let conv = utl_char_conversion!(b'\\', "\"", [b'\n' => "n", b'x' => "ex"]);
        assert_eq!(conv.get_escape_char(), b'\\');
        assert_eq!(conv.get_delimiter(), "\"");
        assert_eq!(conv.max_conversion_length(), 2);
        assert_eq!(conv.find_conversion(b"exrest"), (b'x', 2));
        assert_eq!(conv.find_conversion(b"zz"), (0, 0));
        // CString reverse-table: 'n' -> '\n'
        let cs = get_cstring_char_conversion();
        assert_eq!(cs.find_conversion(b"n"), (b'\n', 1));
        assert_eq!(cs.get_conversion_string(b'\n'), "n");
        assert_eq!(cs.GetConversionLength(b'"'), 1);
    }

    #[test]
    fn ensure_capacity_exact_and_text_extra() {
        let mut b = CUtlBuffer::new(0, 0, TEXT_BUFFER);
        b.ensure_capacity(10);
        assert_eq!(b.size_allocated(), 11); // +1 for NUL in text mode
        b.purge();
        assert_eq!(b.size_allocated(), 0);
    }

    #[test]
    fn copy_buffer_and_string() {
        let mut a = CUtlBuffer::new(0, 0, TEXT_BUFFER);
        a.put_string("copyme");
        let mut b = CUtlBuffer::new(0, 0, TEXT_BUFFER);
        b.copy_buffer(&a);
        assert_eq!(b.string(), "copyme");
        let mut s = String::new();
        b.CopyToString(&mut s);
        assert_eq!(s, "copyme");
        b.copy_buffer_from_slice(b"zz");
        assert_eq!(b.string(), "zz");
    }

    #[test]
    fn take_release_memory() {
        let mut mem = UtlMemoryU8::from_owned_slice_copy(&[10, 20, 30], 0);
        let mut b = CUtlBuffer::new(0, 0, 0);
        b.take_ownership_of_memory(&mut mem);
        assert_eq!(mem.count(), 0);
        assert_eq!(b.tell_put(), 3);
        assert_eq!(b.get_uint8(), 10);
        let mut out_mem = UtlMemoryU8::new(0, 0);
        let mut cur = 0;
        b.release_to_memory(&mut out_mem, &mut cur);
        assert_eq!(cur, 3);
        assert_eq!(out_mem.count(), 3);
        assert_eq!(b.tell_put(), 0);
    }

    #[test]
    fn growth_calc_matches_cpp() {
        assert_eq!(utl_memory_calc_new_allocation_count(0, 0, 1, 1), 32);
        assert_eq!(utl_memory_calc_new_allocation_count(32, 0, 33, 1), 64);
        assert_eq!(utl_memory_calc_new_allocation_count(64, 0, 65, 1), 128);
        assert_eq!(utl_memory_calc_new_allocation_count(0, 10, 1, 1), 10);
        assert_eq!(utl_memory_calc_new_allocation_count(10, 10, 25, 1), 30);
    }

    #[test]
    fn custom_overflow_hook() {
        let mut b = CUtlBuffer::new(0, 0, 0);
        b.set_overflow_funcs(
            None,
            Some(Box::new(|buf: &mut CUtlBuffer, _n: i32| {
                // Grow by a huge exact amount instead of geometric growth.
                buf.ensure_capacity(4096);
                true
            })),
        );
        b.put(&[7u8; 100]);
        assert!(b.is_valid());
        assert_eq!(b.tell_put(), 100);
    }
}
