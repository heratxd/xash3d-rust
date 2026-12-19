//! Port of `xash3d/engine/common/crtlib_inline.h` (1057 lines, header-only
//! inline C-string helpers).
//!
//! The file has two compile-time variants: `XASH_FASTSTR` (word-at-a-time
//! alignment/`HAS_NULL` magic trick) and the `XASH_SKIPCRTLIB` byte-loop
//! fallback. The engine build defines `XASH_FASTSTR` (see
//! `engine/CMakeLists.txt`), so **FASTSTR semantics are primary** here; the
//! word trick is a pure performance device and is replaced by byte loops /
//! slice operations with identical observable results.
//!
//! Safe slice API conventions (mirroring the C contract as closely as a
//! bounded buffer allows):
//! * A `&[u8]` source is a C string: it ends at the first `0` byte, or at
//!   the end of the slice if there is none. Bytes after the first NUL are
//!   ignored, exactly as in C.
//! * `Option<&[u8]>` preserves the C `NULL` sentinel where the C function
//!   tests for it (`None` == `NULL`).
//! * Copy functions return the C return value: the length of the source
//!   string (excluding NUL), or the would-be/new total length for the
//!   `cat` family. Writes are clamped to the destination slice (plus the
//!   explicit `size` argument), where C would write out of bounds — those
//!   cases are documented per function.
//! * The `*_ptr` mirrors keep the exact raw-pointer C contract for the
//!   places that genuinely need it; they are `unsafe`.
//!
//! Known C quirks preserved faithfully (do not "fix"):
//! * `Q_strchr` skips index 0 (pre-increment bug in C): it searches
//!   `s[1..=len]`, so it never finds `s[0]`, but it *does* find the NUL
//!   terminator. `Q_strrchr` searches `s[len-1..=0]` (includes index 0,
//!   never the terminator). The asymmetry is in the C source.
//! * `Q_strncmp`/`Q_strnicmp` with `n == 0` return 0; with negative `n`
//!   the C `!n--` test never fires, so comparison runs until NUL/difference
//!   (unlimited) — this is the `*_unaligned` C behaviour (verified against
//!   the C header). The aligned FASTSTR head (`len++ >= n`) returns 0 for
//!   negative `n` when both pointers are unaligned-but-equal: an
//!   alignment-dependent C quirk, not reproduced.
//! * `Q_strncat` truncation in FASTSTR is alignment-dependent C behaviour
//!   (verified against the C header): the aligned word tail caps the
//!   result at `size` chars and returns `size`, the misaligned delegation
//!   to `Q_strncpy_unaligned` caps at `size - 1` chars and returns the
//!   would-be length, and `strlen(dst) > size` underflows `size_t`/`size-len`
//!   and appends anyway. This port canonicalises the well-defined
//!   byte-loop semantics (identical to the misaligned delegation for
//!   `strlen(dst) < size`, and to SKIPCRTLIB): the result is capped at
//!   `size - 1` chars, the return value is always the would-be length.
//! * Comparisons use *unsigned* bytes (FASTSTR casts to `byte`); the
//!   SKIPCRTLIB variant compares signed `char`. FASTSTR wins.

#![forbid(unsafe_op_in_unsafe_fn)]

// ---------------------------------------------------------------------------
// Macros: ALIGNOF / IS_UNALIGNED / HAS_NULL
// ---------------------------------------------------------------------------

/// Word magic for the zero-byte-in-word test (C: `himagic` local in the
/// FASTSTR functions).
pub const HIMAGIC: u32 = 0x8080_8080;
/// Word magic for the zero-byte-in-word test (C: `lomagic` local).
pub const LOMAGIC: u32 = 0x0101_0101;

/// Alignment offset of an address: `addr & (sizeof(int) - 1)`.
/// (C: `ALIGNOF(x)`)
#[inline]
pub const fn alignof_addr(addr: usize) -> usize {
    addr & (core::mem::size_of::<i32>() - 1)
}

/// Alignment offset of a raw pointer. (C: `ALIGNOF(x)`)
#[inline]
pub fn alignof_ptr<T>(p: *const T) -> usize {
    alignof_addr(p as usize)
}

/// True iff the address is not 4-byte aligned. (C: `IS_UNALIGNED(x)`)
#[inline]
pub const fn is_unaligned_addr(addr: usize) -> bool {
    alignof_addr(addr) != 0
}

/// True iff the pointer is not 4-byte aligned. (C: `IS_UNALIGNED(x)`)
#[inline]
pub fn is_unaligned_ptr<T>(p: *const T) -> bool {
    alignof_addr(p as usize) != 0
}

/// Classic SWAR test: does the 4-byte word contain a zero byte?
/// `((x - 0x01010101) & 0x80808080) != 0`. (C: `HAS_NULL(x)`)
#[inline]
pub const fn has_null(x: u32) -> bool {
    x.wrapping_sub(LOMAGIC) & HIMAGIC != 0
}

// ---------------------------------------------------------------------------
// Internal helpers
// ---------------------------------------------------------------------------

/// Length of a C string inside a slice: index of the first `0`, or the
/// slice length if there is none.
#[inline]
fn cstr_len(s: &[u8]) -> usize {
    s.iter().position(|&b| b == 0).unwrap_or(s.len())
}

/// Byte at `i`, treating past-the-end as the C NUL terminator.
#[inline]
fn byte_at(s: &[u8], i: usize) -> u8 {
    if i < s.len() {
        s[i]
    } else {
        0
    }
}

/// ASCII-only lower-casing used by the `*icmp*` family: `a..=z` -= 32.
/// (C: `if (c >= 'a' && c <= 'z') c -= ('a' - 'A')`.)
#[inline]
fn lower_ascii(c: u8) -> u8 {
    if (b'a'..=b'z').contains(&c) {
        c - (b'a' - b'A')
    } else {
        c
    }
}

/// Sign of `a` vs `b` as `-1/0/1` (C returns exactly -1/1, not a delta).
#[inline]
fn cmp_bytes(a: u8, b: u8) -> i32 {
    (a > b) as i32 - (a < b) as i32
}

/// NULL-sentinel logic shared by all `Q_str*cmp` variants:
/// both NULL -> 0, first NULL -> -1, second NULL -> 1.
/// (C: the `s1 == NULL` / `s2 == NULL` prologue.)
#[inline]
fn null_cmp(s1: Option<&[u8]>, s2: Option<&[u8]>) -> Option<i32> {
    match (s1, s2) {
        (None, None) => Some(0),
        (None, Some(_)) => Some(-1),
        (Some(_), None) => Some(1),
        (Some(_), Some(_)) => None,
    }
}

// ---------------------------------------------------------------------------
// Length
// ---------------------------------------------------------------------------

/// Length of a C string, excluding the terminator; `None` (C `NULL`)
/// yields 0. (C: `Q_strlen`)
#[inline]
pub fn q_strlen(s: Option<&[u8]>) -> usize {
    match s {
        None => 0,
        Some(s) => cstr_len(s),
    }
}

// ---------------------------------------------------------------------------
// Copy (safe slice versions)
// ---------------------------------------------------------------------------

/// Copy a C string (with terminator) into `dst`, returning the source
/// string length. Writes are clamped to `dst.len() - 1` characters plus
/// the NUL, where C would overflow the destination.
/// (C: `Q_strcpy_unaligned`)
pub fn q_strcpy_unaligned(dst: &mut [u8], src: Option<&[u8]>) -> usize {
    let Some(src) = src else {
        return 0; // C: !src -> 0 (the *_unaligned C body has no check; slice API adds it)
    };
    if dst.is_empty() {
        return 0; // C: !dst -> 0
    }
    let src_len = cstr_len(src);
    let n = src_len.min(dst.len() - 1);
    dst[..n].copy_from_slice(&src[..n]);
    dst[n] = 0;
    src_len
}

/// Copy a C string (with terminator) into `dst`, returning the source
/// string length. (C: `Q_strcpy`). Alignment handling of the C word loop
/// is a performance detail and is not reproduced.
#[inline]
pub fn q_strcpy(dst: &mut [u8], src: Option<&[u8]>) -> usize {
    q_strcpy_unaligned(dst, src)
}

/// Copy `src` into `dst` with the C size contract: at most `size - 1`
/// characters are copied and a NUL is always written (when `size > 0`);
/// the return value is the full source length, `strlen(src)`, even when
/// truncated. `size == 0` or NULL arguments return 0 and write nothing.
/// The slice additionally clamps writes to `dst.len()`.
/// (C: `Q_strncpy_unaligned`)
pub fn q_strncpy_unaligned(dst: &mut [u8], src: Option<&[u8]>, size: usize) -> usize {
    let Some(src) = src else {
        return 0; // C: !src -> 0
    };
    if size == 0 || dst.is_empty() {
        return 0; // C: !size / !dst -> 0
    }
    let src_len = cstr_len(src);
    let eff = size.min(dst.len());
    let n = src_len.min(eff - 1);
    dst[..n].copy_from_slice(&src[..n]);
    dst[n] = 0;
    src_len
}

/// Bounded copy as above. (C: `Q_strncpy`)
#[inline]
pub fn q_strncpy(dst: &mut [u8], src: Option<&[u8]>, size: usize) -> usize {
    q_strncpy_unaligned(dst, src, size)
}

// ---------------------------------------------------------------------------
// Append (safe slice versions)
// ---------------------------------------------------------------------------

/// Append `src` to the C string in `dst`, returning the new total length
/// (`strlen(dst) + strlen(src)`). Writes are clamped to the space left in
/// `dst` (reserving one byte for the NUL); if `dst` contains no NUL it is
/// left untouched. (C: `Q_strcat`)
pub fn q_strcat(dst: &mut [u8], src: Option<&[u8]>) -> usize {
    let Some(src) = src else {
        return 0; // C: !src -> 0
    };
    if dst.is_empty() {
        return 0; // C: !dst -> 0
    }
    let src_len = cstr_len(src);
    let dst_len = cstr_len(dst);
    if dst_len == dst.len() {
        // Unterminated/full destination: C would write past the buffer.
        return dst_len + src_len;
    }
    let room = dst.len() - dst_len - 1;
    let n = src_len.min(room);
    dst[dst_len..dst_len + n].copy_from_slice(&src[..n]);
    dst[dst_len + n] = 0;
    dst_len + src_len
}

/// Append `src` to the C string in `dst` under the `size` contract of
/// the byte-loop (`*_unaligned`/SKIPCRTLIB) semantics: the resulting
/// string length is capped at `size - 1` chars plus a NUL inside `size`
/// bytes, and the return value is always the would-be length
/// `strlen(dst) + strlen(src)` — even when truncated, and even when
/// `strlen(dst) >= size` (then nothing is appended). See the crate-level
/// note on the alignment-dependent FASTSTR word-tail deviations.
/// The slice additionally clamps writes to `dst.len()`.
/// (C: `Q_strncat`)
pub fn q_strncat(dst: &mut [u8], src: Option<&[u8]>, size: usize) -> usize {
    let Some(src) = src else {
        return 0; // C: !src -> 0
    };
    if size == 0 || dst.is_empty() {
        return 0; // C: !size / !dst -> 0
    }
    let src_len = cstr_len(src);
    let dst_len = cstr_len(dst);
    if dst_len < dst.len() {
        // dst_len < dst.len() here implies a NUL exists in the slice (or
        // dst_len == dst.len() excluded), so slot dst_len+n is writable
        // whenever n <= room.
        let budget = (size - 1).saturating_sub(dst_len);
        let room = dst.len() - dst_len - 1;
        let n = src_len.min(budget).min(room);
        dst[dst_len..dst_len + n].copy_from_slice(&src[..n]);
        dst[dst_len + n] = 0;
    }
    // Unterminated (full) destination slice: nothing written (safe
    // deviation; C writes past the buffer).
    dst_len + src_len
}

// ---------------------------------------------------------------------------
// Search (safe slice versions; indices instead of pointers)
// ---------------------------------------------------------------------------

/// Find byte `c`, returning its index. **Faithful C quirk:** index 0 is
/// never examined (the C loop pre-increments `s` before comparing), but
/// the terminator at index `len` is: searching for `0` finds it unless
/// the string is empty. (C: `Q_strchr`)
pub fn q_strchr(s: Option<&[u8]>, c: u8) -> Option<usize> {
    let Some(s) = s else {
        return None; // C: Q_strlen(NULL) == 0, loop body never runs
    };
    let len = cstr_len(s);
    (1..=len).find(|&i| byte_at(s, i) == c)
}

/// Find the last occurrence of byte `c`, returning its index. Searches
/// indices `len-1` down to `0` (index 0 *is* examined, the terminator is
/// not, so `c == 0` never matches). (C: `Q_strrchr`)
pub fn q_strrchr(s: Option<&[u8]>, c: u8) -> Option<usize> {
    let Some(s) = s else {
        return None;
    };
    let len = cstr_len(s);
    (0..len).rev().find(|&i| s[i] == c)
}

// ---------------------------------------------------------------------------
// Compare (safe slice versions)
// ---------------------------------------------------------------------------

/// Unsigned-byte C string comparison returning -1/0/1.
/// (C: `Q_strcmp_unaligned`; the NULL sentinel of the aligned variant is
/// kept here, where C would dereference NULL — safe deviation.)
pub fn q_strcmp_unaligned(s1: Option<&[u8]>, s2: Option<&[u8]>) -> i32 {
    if let Some(r) = null_cmp(s1, s2) {
        return r;
    }
    let (s1, s2) = (s1.unwrap(), s2.unwrap());
    let mut i = 0;
    loop {
        let (c1, c2) = (byte_at(s1, i), byte_at(s2, i));
        if c1 != c2 {
            return cmp_bytes(c1, c2);
        }
        if c1 == 0 {
            return 0;
        }
        i += 1;
    }
}

/// Case-insensitive (ASCII `a-z` only) variant of `q_strcmp_unaligned`.
/// (C: `Q_stricmp_unaligned`)
pub fn q_stricmp_unaligned(s1: Option<&[u8]>, s2: Option<&[u8]>) -> i32 {
    if let Some(r) = null_cmp(s1, s2) {
        return r;
    }
    let (s1, s2) = (s1.unwrap(), s2.unwrap());
    let mut i = 0;
    loop {
        let (c1, c2) = (byte_at(s1, i), byte_at(s2, i));
        if c1 != c2 {
            let (l1, l2) = (lower_ascii(c1), lower_ascii(c2));
            if l1 != l2 {
                return cmp_bytes(l1, l2);
            }
        }
        if c1 == 0 {
            return 0;
        }
        i += 1;
    }
}

/// Compare at most `n` bytes (C loop body reproduced exactly, including
/// `n == 0` -> 0 and negative `n` behaving as unlimited).
/// (C: `Q_strncmp_unaligned`)
pub fn q_strncmp_unaligned(s1: Option<&[u8]>, s2: Option<&[u8]>, n: i32) -> i32 {
    if let Some(r) = null_cmp(s1, s2) {
        return r;
    }
    let (s1, s2) = (s1.unwrap(), s2.unwrap());
    let mut n = n;
    let mut i = 0;
    loop {
        let (c1, c2) = (byte_at(s1, i), byte_at(s2, i));
        i += 1;
        if n == 0 {
            return 0; // C: if( !n-- ) return 0;
        }
        n = n.wrapping_sub(1);
        if c1 != c2 {
            return cmp_bytes(c1, c2);
        }
        if c1 == 0 {
            return 0;
        }
    }
}

/// Case-insensitive bounded variant. (C: `Q_strnicmp_unaligned`)
pub fn q_strnicmp_unaligned(s1: Option<&[u8]>, s2: Option<&[u8]>, n: i32) -> i32 {
    if let Some(r) = null_cmp(s1, s2) {
        return r;
    }
    let (s1, s2) = (s1.unwrap(), s2.unwrap());
    let mut n = n;
    let mut i = 0;
    loop {
        let (c1, c2) = (byte_at(s1, i), byte_at(s2, i));
        i += 1;
        if n == 0 {
            return 0; // C: if( !n-- ) return 0;
        }
        n = n.wrapping_sub(1);
        if c1 != c2 {
            let (l1, l2) = (lower_ascii(c1), lower_ascii(c2));
            if l1 != l2 {
                return cmp_bytes(l1, l2);
            }
        }
        if c1 == 0 {
            return 0;
        }
    }
}

/// String comparison. The C FASTSTR body word-compares the aligned prefix
/// and delegates the tail to `Q_strcmp_unaligned`; the observable result
/// is identical, so this delegates directly. (C: `Q_strcmp`)
#[inline]
pub fn q_strcmp(s1: Option<&[u8]>, s2: Option<&[u8]>) -> i32 {
    q_strcmp_unaligned(s1, s2)
}

/// Case-insensitive string comparison. (C: `Q_stricmp`)
#[inline]
pub fn q_stricmp(s1: Option<&[u8]>, s2: Option<&[u8]>) -> i32 {
    q_stricmp_unaligned(s1, s2)
}

/// Bounded comparison. (C: `Q_strncmp`)
#[inline]
pub fn q_strncmp(s1: Option<&[u8]>, s2: Option<&[u8]>, n: i32) -> i32 {
    q_strncmp_unaligned(s1, s2, n)
}

/// Case-insensitive bounded comparison. (C: `Q_strnicmp`)
#[inline]
pub fn q_strnicmp(s1: Option<&[u8]>, s2: Option<&[u8]>, n: i32) -> i32 {
    q_strnicmp_unaligned(s1, s2, n)
}

// ---------------------------------------------------------------------------
// Raw-pointer mirrors (exact C contract)
// ---------------------------------------------------------------------------

/// NULL-sentinel logic for the pointer mirrors.
#[inline]
fn ptr_null_cmp(s1: *const u8, s2: *const u8) -> Option<i32> {
    match (s1.is_null(), s2.is_null()) {
        (true, true) => Some(0),
        (true, false) => Some(-1),
        (false, true) => Some(1),
        (false, false) => None,
    }
}

/// `strlen` for a raw C string; NULL -> 0. Returns C `int`.
/// (C: `Q_strlen`)
///
/// # Safety
/// If `s` is non-null it must point to a valid NUL-terminated byte string
/// readable up to and including the terminator.
pub unsafe fn q_strlen_ptr(s: *const u8) -> i32 {
    if s.is_null() {
        return 0;
    }
    let mut i = 0;
    loop {
        // SAFETY: caller guarantees a valid C string at `s`.
        if unsafe { *s.add(i) } == 0 {
            return i as i32;
        }
        i += 1;
    }
}

/// Copy a C string including its terminator; NULL args -> 0, mirroring
/// the C checks. (C: `Q_strcpy`)
///
/// # Safety
/// `src` must be a valid C string and `dst` must be writable for
/// `strlen(src) + 1` bytes (as in C, no bound is known here).
pub unsafe fn q_strcpy_ptr(dst: *mut u8, src: *const u8) -> usize {
    if dst.is_null() || src.is_null() {
        return 0;
    }
    let mut i = 0;
    loop {
        // SAFETY: caller guarantees both buffers (see doc).
        let b = unsafe { *src.add(i) };
        unsafe { *dst.add(i) = b };
        if b == 0 {
            return i;
        }
        i += 1;
    }
}

/// Unaligned copy; the C body performs no NULL checks, so non-null is
/// part of the safety contract instead. (C: `Q_strcpy_unaligned`)
///
/// # Safety
/// `src` must be a valid C string, `dst` writable for `strlen(src) + 1`
/// bytes; both must be non-null.
pub unsafe fn q_strcpy_unaligned_ptr(dst: *mut u8, src: *const u8) -> usize {
    // SAFETY: forwarded to q_strcpy_ptr under the caller's guarantees.
    unsafe { q_strcpy_ptr(dst, src) }
}

/// Bounded copy with the exact C `size` contract: copies at most
/// `size - 1` chars, always NUL-terminates when `size > 0`, returns
/// `strlen(src)`. NULL/`size == 0` -> 0. (C: `Q_strncpy`)
///
/// # Safety
/// `src` must be a valid C string; if non-null and `size > 0`, `dst`
/// must be writable for `size` bytes.
pub unsafe fn q_strncpy_ptr(dst: *mut u8, src: *const u8, size: usize) -> usize {
    if dst.is_null() || src.is_null() || size == 0 {
        return 0;
    }
    let mut i = 0;
    loop {
        // SAFETY: caller guarantees both buffers (see doc).
        let b = unsafe { *src.add(i) };
        if i >= size - 1 {
            unsafe { *dst.add(i) = 0 };
            // SAFETY: src+i is within the caller's C string.
            let rest = unsafe { q_strlen_ptr(src.add(i)) };
            return i + rest as usize;
        }
        unsafe { *dst.add(i) = b };
        if b == 0 {
            return i;
        }
        i += 1;
    }
}

/// Bounded copy; the C unaligned body is byte-identical to the
/// SKIPCRTLIB `Q_strncpy` and to the observable FASTSTR result.
/// (C: `Q_strncpy_unaligned`)
///
/// # Safety
/// As `q_strncpy_ptr`, except both pointers must be non-null (the C
/// unaligned loop checks nothing).
pub unsafe fn q_strncpy_unaligned_ptr(dst: *mut u8, src: *const u8, size: usize) -> usize {
    // SAFETY: forwarded under the caller's guarantees.
    unsafe { q_strncpy_ptr(dst, src, size) }
}

/// Append `src` to the C string in `dst`; returns the new total length.
/// (C: `Q_strcat`)
///
/// # Safety
/// Both must be valid C strings; `dst` must be writable for
/// `strlen(dst) + strlen(src) + 1` bytes.
pub unsafe fn q_strcat_ptr(dst: *mut u8, src: *const u8) -> usize {
    if dst.is_null() || src.is_null() {
        return 0;
    }
    // SAFETY: dst is a valid C string per caller contract.
    let len = unsafe { q_strlen_ptr(dst) } as usize;
    let mut i = 0;
    loop {
        // SAFETY: caller guarantees both buffers (see doc).
        let b = unsafe { *src.add(i) };
        unsafe { *dst.add(len + i) = b };
        if b == 0 {
            return len + i;
        }
        i += 1;
    }
}

/// Append under the byte-loop `size` contract (result capped at
/// `size - 1` chars; return value is the would-be length — see the
/// crate-level note on FASTSTR alignment dependence). (C: `Q_strncat`)
///
/// # Safety
/// `src` must be a valid C string; `dst` must be a valid writable C
/// string in a buffer of at least `strlen(dst) + 1` bytes and at least
/// `size` bytes.
pub unsafe fn q_strncat_ptr(dst: *mut u8, src: *const u8, size: usize) -> usize {
    if dst.is_null() || src.is_null() || size == 0 {
        return 0;
    }
    // SAFETY: both are valid C strings per caller contract.
    let len = unsafe { q_strlen_ptr(dst) } as usize;
    // SAFETY: src is a valid C string per caller contract.
    let slen = unsafe { q_strlen_ptr(src) } as usize;
    let n = if len < size - 1 {
        slen.min(size - 1 - len)
    } else {
        0
    };
    for i in 0..n {
        // SAFETY: i < n <= slen keeps src+i inside the C string;
        // len+i < size keeps dst+len+i inside the caller's buffer.
        unsafe { *dst.add(len + i) = *src.add(i) };
    }
    // SAFETY: len+n is either <= size-1 (buffer index) or the existing
    // terminator slot when n == 0 because len >= size-1.
    unsafe { *dst.add(len + n) = 0 };
    len + slen
}

/// Find byte `c` (index 0 skipped, terminator searchable — C quirk
/// preserved). Returns NULL when not found. (C: `Q_strchr`)
///
/// # Safety
/// `s` must be null or point to a valid C string.
pub unsafe fn q_strchr_ptr(s: *const u8, c: u8) -> *const u8 {
    // SAFETY: forwarded length scan under the caller's contract
    // (q_strlen_ptr itself tolerates NULL).
    let len = unsafe { q_strlen_ptr(s) } as usize;
    let mut i = 1;
    while i <= len {
        // SAFETY: s+i is within the C string (i == len is the terminator).
        let p = unsafe { s.add(i) };
        // SAFETY: p points at a valid byte per caller contract.
        if unsafe { *p } == c {
            return p;
        }
        i += 1;
    }
    core::ptr::null()
}

/// Find the last occurrence of byte `c` (indices `len-1..=0`).
/// (C: `Q_strrchr`)
///
/// # Safety
/// `s` must be null or point to a valid C string.
pub unsafe fn q_strrchr_ptr(s: *const u8, c: u8) -> *const u8 {
    // SAFETY: see q_strchr_ptr.
    let len = unsafe { q_strlen_ptr(s) } as usize;
    let mut i = len;
    while i > 0 {
        i -= 1;
        // SAFETY: s+i is within the C string per caller contract.
        let p = unsafe { s.add(i) };
        // SAFETY: p points at a valid byte.
        if unsafe { *p } == c {
            return p;
        }
    }
    core::ptr::null()
}

/// Pointer-mirror comparison with the C NULL sentinel. (C: `Q_strcmp`)
///
/// # Safety
/// Non-null arguments must point to valid C strings.
pub unsafe fn q_strcmp_ptr(s1: *const u8, s2: *const u8) -> i32 {
    if let Some(r) = ptr_null_cmp(s1, s2) {
        return r;
    }
    let mut i = 0;
    loop {
        // SAFETY: both are valid C strings per caller contract.
        let (c1, c2) = (unsafe { *s1.add(i) }, unsafe { *s2.add(i) });
        if c1 != c2 {
            return cmp_bytes(c1, c2);
        }
        if c1 == 0 {
            return 0;
        }
        i += 1;
    }
}

/// Unaligned comparison mirror (C checks no NULLs; non-null is part of
/// the safety contract here). (C: `Q_strcmp_unaligned`)
///
/// # Safety
/// Both pointers must be non-null and point to valid C strings.
pub unsafe fn q_strcmp_unaligned_ptr(s1: *const u8, s2: *const u8) -> i32 {
    // SAFETY: forwarded under the caller's guarantees.
    unsafe { q_strcmp_ptr(s1, s2) }
}

/// Case-insensitive pointer comparison. (C: `Q_stricmp`)
///
/// # Safety
/// Non-null arguments must point to valid C strings.
pub unsafe fn q_stricmp_ptr(s1: *const u8, s2: *const u8) -> i32 {
    if let Some(r) = ptr_null_cmp(s1, s2) {
        return r;
    }
    let mut i = 0;
    loop {
        // SAFETY: both are valid C strings per caller contract.
        let (c1, c2) = (unsafe { *s1.add(i) }, unsafe { *s2.add(i) });
        if c1 != c2 {
            let (l1, l2) = (lower_ascii(c1), lower_ascii(c2));
            if l1 != l2 {
                return cmp_bytes(l1, l2);
            }
        }
        if c1 == 0 {
            return 0;
        }
        i += 1;
    }
}

/// Unaligned case-insensitive comparison mirror.
/// (C: `Q_stricmp_unaligned`)
///
/// # Safety
/// Both pointers must be non-null and point to valid C strings.
pub unsafe fn q_stricmp_unaligned_ptr(s1: *const u8, s2: *const u8) -> i32 {
    // SAFETY: forwarded under the caller's guarantees.
    unsafe { q_stricmp_ptr(s1, s2) }
}

/// Bounded pointer comparison (C loop reproduced, incl. `n <= 0` quirks).
/// (C: `Q_strncmp`)
///
/// # Safety
/// Non-null arguments must point to valid C strings; at most `n + 1`
/// bytes (and never past the first common NUL) are read from each.
pub unsafe fn q_strncmp_ptr(s1: *const u8, s2: *const u8, n: i32) -> i32 {
    if let Some(r) = ptr_null_cmp(s1, s2) {
        return r;
    }
    let mut n = n;
    let mut i = 0;
    loop {
        // SAFETY: both are valid C strings per caller contract.
        let (c1, c2) = (unsafe { *s1.add(i) }, unsafe { *s2.add(i) });
        i += 1;
        if n == 0 {
            return 0;
        }
        n = n.wrapping_sub(1);
        if c1 != c2 {
            return cmp_bytes(c1, c2);
        }
        if c1 == 0 {
            return 0;
        }
    }
}

/// Unaligned bounded comparison mirror. (C: `Q_strncmp_unaligned`)
///
/// # Safety
/// Both pointers must be non-null and point to valid C strings.
pub unsafe fn q_strncmp_unaligned_ptr(s1: *const u8, s2: *const u8, n: i32) -> i32 {
    // SAFETY: forwarded under the caller's guarantees.
    unsafe { q_strncmp_ptr(s1, s2, n) }
}

/// Case-insensitive bounded pointer comparison. (C: `Q_strnicmp`)
///
/// # Safety
/// As `q_strncmp_ptr`.
pub unsafe fn q_strnicmp_ptr(s1: *const u8, s2: *const u8, n: i32) -> i32 {
    if let Some(r) = ptr_null_cmp(s1, s2) {
        return r;
    }
    let mut n = n;
    let mut i = 0;
    loop {
        // SAFETY: both are valid C strings per caller contract.
        let (c1, c2) = (unsafe { *s1.add(i) }, unsafe { *s2.add(i) });
        i += 1;
        if n == 0 {
            return 0;
        }
        n = n.wrapping_sub(1);
        if c1 != c2 {
            let (l1, l2) = (lower_ascii(c1), lower_ascii(c2));
            if l1 != l2 {
                return cmp_bytes(l1, l2);
            }
        }
        if c1 == 0 {
            return 0;
        }
    }
}

/// Unaligned case-insensitive bounded comparison mirror.
/// (C: `Q_strnicmp_unaligned`)
///
/// # Safety
/// Both pointers must be non-null and point to valid C strings.
pub unsafe fn q_strnicmp_unaligned_ptr(s1: *const u8, s2: *const u8, n: i32) -> i32 {
    // SAFETY: forwarded under the caller's guarantees.
    unsafe { q_strnicmp_ptr(s1, s2, n) }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use core::ptr;

    // ------------------------------------------------------------ macros

    #[test]
    fn alignof_and_unaligned() {
        assert_eq!(alignof_addr(0x1000), 0);
        assert_eq!(alignof_addr(0x1001), 1);
        assert_eq!(alignof_addr(0x1002), 2);
        assert_eq!(alignof_addr(0x1003), 3);
        assert_eq!(alignof_addr(0x1004), 0);
        assert!(!is_unaligned_addr(0x1000));
        assert!(is_unaligned_addr(0x1001));

        let arr = [0u8; 8];
        // SAFETY: offsets 1 and 4 stay inside the 8-byte array.
        let p4 = unsafe { arr.as_ptr().add(4) };
        let p1 = unsafe { arr.as_ptr().add(1) };
        assert_eq!(alignof_ptr(p4), alignof_ptr(arr.as_ptr()));
        assert_eq!(
            is_unaligned_ptr(p1),
            alignof_addr(arr.as_ptr() as usize + 1) != 0
        );
    }

    #[test]
    fn has_null_word() {
        // zero word has zero bytes everywhere
        assert!(has_null(0x0000_0000));
        // 0x01010100: lowest byte is zero
        assert!(has_null(0x0101_0100));
        // 'abcd' as a little-endian word: no zero byte
        assert!(!has_null(0x6463_6261));
        // 0x80808080 minus 0x01010101 = 0x7f7f7f7f -> high bits clear
        assert!(!has_null(0x8080_8080));
        // exactly the lomagic: difference is zero
        assert!(!has_null(LOMAGIC));
        // 0xff bytes: 0xff-1 = 0xfe per byte, high bits set after borrow-check:
        // 0xffffffff - 0x01010101 = 0xfefefefe & 0x80808080 != 0 (false positive
        // of the classic trick when bytes are 0xff... actually 0xfe has the
        // high bit, so the trick reports null) -- pin the C formula result.
        assert!(has_null(0xFFFF_FFFF));
        // single zero byte in the top position
        assert!(has_null(0x00FF_FFFF));
    }

    // ------------------------------------------------------------ strlen

    #[test]
    fn strlen_cases() {
        assert_eq!(q_strlen(None), 0);
        assert_eq!(q_strlen(Some(b"")), 0);
        assert_eq!(q_strlen(Some(b"\0")), 0);
        assert_eq!(q_strlen(Some(b"hello")), 5);
        assert_eq!(q_strlen(Some(b"hello\0junk")), 5);
        assert_eq!(q_strlen(Some(b"a\0b\0c")), 1);
    }

    // ------------------------------------------------------------ strcpy

    #[test]
    fn strcpy_cases() {
        let mut dst = [0u8; 16];
        assert_eq!(q_strcpy(&mut dst, Some(b"hi")), 2);
        assert_eq!(&dst[..3], b"hi\0");

        assert_eq!(q_strcpy_unaligned(&mut dst, Some(b"")), 0);
        assert_eq!(dst[0], 0);

        // truncated by the slice: return is still the full source length
        let mut small = [0xAAu8; 4];
        assert_eq!(q_strcpy(&mut small, Some(b"abcdef")), 6);
        assert_eq!(&small, b"abc\0");

        // None source / empty destination
        let mut keep = *b"xy\0\0";
        assert_eq!(q_strcpy(&mut keep, None), 0);
        assert_eq!(&keep, b"xy\0\0");
        let mut empty: [u8; 0] = [];
        assert_eq!(q_strcpy(&mut empty, Some(b"hi")), 0);
    }

    // ------------------------------------------------------------ strncpy

    #[test]
    fn strncpy_cases() {
        let mut dst = [0xAAu8; 16];
        assert_eq!(q_strncpy(&mut dst, Some(b"hi"), 10), 2);
        assert_eq!(&dst[..3], b"hi\0");
        assert_eq!(dst[3], 0xAA); // untouched past the terminator

        // truncated: size-1 chars + NUL, return = strlen(src)
        let mut dst = [0xAAu8; 16];
        assert_eq!(q_strncpy(&mut dst, Some(b"abcdef"), 4), 6);
        assert_eq!(&dst[..4], b"abc\0");

        // exact fit: src_len == size - 1
        let mut dst = [0xAAu8; 8];
        assert_eq!(q_strncpy(&mut dst, Some(b"abcd"), 5), 4);
        assert_eq!(&dst[..5], b"abcd\0");

        // size == 1: only the NUL is written, return = strlen(src)
        let mut dst = [0xAAu8; 8];
        assert_eq!(q_strncpy(&mut dst, Some(b"abcdef"), 1), 6);
        assert_eq!(dst[0], 0);
        assert_eq!(dst[1], 0xAA);
    }

    #[test]
    fn strncpy_edge_cases() {
        let mut dst = [0xAAu8; 8];
        assert_eq!(q_strncpy(&mut dst, Some(b"hi"), 0), 0);
        assert_eq!(&dst, &[0xAA; 8]);
        assert_eq!(q_strncpy(&mut dst, None, 8), 0);
        assert_eq!(&dst, &[0xAA; 8]);

        assert_eq!(q_strncpy_unaligned(&mut dst, Some(b"abcdef"), 4), 6);
        assert_eq!(&dst[..4], b"abc\0");

        // size larger than the slice: clamped to the slice, return src len
        let mut tiny = [0xAAu8; 3];
        assert_eq!(q_strncpy(&mut tiny, Some(b"abcdef"), 100), 6);
        assert_eq!(&tiny, b"ab\0");
    }

    // ------------------------------------------------------------ strcat

    #[test]
    fn strcat_cases() {
        let mut dst = [0u8; 16];
        dst[..3].copy_from_slice(b"ab\0");
        assert_eq!(q_strcat(&mut dst, Some(b"cd")), 4);
        assert_eq!(&dst[..5], b"abcd\0");

        assert_eq!(q_strcat(&mut dst, Some(b"")), 4);
        assert_eq!(&dst[..5], b"abcd\0");

        // truncated by slice room: return is the would-be length
        let mut dst = [b'x'; 5];
        dst[..3].copy_from_slice(b"ab\0");
        assert_eq!(q_strcat(&mut dst, Some(b"cdef")), 6);
        assert_eq!(&dst, b"abcd\0");

        assert_eq!(q_strcat(&mut dst, None), 0);
    }

    // ------------------------------------------------------------ strncat

    #[test]
    fn strncat_cases() {
        // fits
        let mut dst = [0u8; 16];
        dst[..3].copy_from_slice(b"ab\0");
        assert_eq!(q_strncat(&mut dst, Some(b"cd"), 10), 4);
        assert_eq!(&dst[..5], b"abcd\0");

        // byte-loop truncation: result capped at size-1 chars + NUL,
        // return is the would-be length (2 + 4). Matches the C misaligned
        // delegation and SKIPCRTLIB; the C aligned word tail caps at size
        // chars and returns size (alignment-dependent, see crate docs).
        let mut dst = [b'x'; 8];
        dst[..3].copy_from_slice(b"ab\0");
        assert_eq!(q_strncat(&mut dst, Some(b"cdef"), 4), 6);
        assert_eq!(&dst[..4], b"abc\0");
        assert_eq!(dst[4], b'x'); // nothing written at/past index size

        // size 6: 5 chars fit ("abcde"), would-be length is also 6
        let mut dst = [0u8; 16];
        dst[..3].copy_from_slice(b"ab\0");
        assert_eq!(q_strncat(&mut dst, Some(b"cdef"), 6), 6);
        assert_eq!(&dst[..6], b"abcde\0");

        // dst already longer than size: nothing appended, would-be return
        // (C FASTSTR underflows size-len here and appends anyway: UB-ish,
        // not reproduced)
        let mut dst = [0u8; 16];
        dst[..7].copy_from_slice(b"abcdef\0");
        assert_eq!(q_strncat(&mut dst, Some(b"xy"), 3), 8);
        assert_eq!(&dst[..7], b"abcdef\0");

        // dst exactly at size-1 cap
        let mut dst = [0u8; 16];
        dst[..4].copy_from_slice(b"abc\0");
        assert_eq!(q_strncat(&mut dst, Some(b"xy"), 3), 5);
        assert_eq!(&dst[..4], b"abc\0");
    }

    #[test]
    fn strncat_edge_cases() {
        let mut dst = [0u8; 8];
        dst[..3].copy_from_slice(b"ab\0");
        assert_eq!(q_strncat(&mut dst, Some(b"cd"), 0), 0);
        assert_eq!(q_strncat(&mut dst, None, 8), 0);
        assert_eq!(&dst[..3], b"ab\0");

        // empty src appends nothing, returns dst len
        assert_eq!(q_strncat(&mut dst, Some(b""), 8), 2);

        // slice smaller than size cap: clamped write, would-be length back
        let mut dst = [b'x'; 5];
        dst[..3].copy_from_slice(b"ab\0");
        assert_eq!(q_strncat(&mut dst, Some(b"cdef"), 100), 6);
        assert_eq!(&dst, b"abcd\0");
    }

    // ------------------------------------------------------------ strchr/strrchr

    #[test]
    fn strchr_skips_index_zero() {
        let s = Some(b"abcabc".as_slice());
        // C quirk: first char is never examined
        assert_eq!(q_strchr(s, b'a'), Some(3));
        assert_eq!(q_strchr(s, b'b'), Some(1));
        assert_eq!(q_strchr(s, b'c'), Some(2));
        // terminator at index 6 is found
        assert_eq!(q_strchr(s, 0), Some(6));
        assert_eq!(q_strchr(s, b'z'), None);
        // single-char string: 'a' at index 0 is invisible
        assert_eq!(q_strchr(Some(b"a".as_slice()), b'a'), None);
        assert_eq!(q_strchr(Some(b"a".as_slice()), 0), Some(1));
        // empty string: terminator not reached (len == 0)
        assert_eq!(q_strchr(Some(b"".as_slice()), 0), None);
        assert_eq!(q_strchr(None, b'a'), None);
    }

    #[test]
    fn strrchr_includes_index_zero() {
        let s = Some(b"abcabc".as_slice());
        assert_eq!(q_strrchr(s, b'a'), Some(3));
        assert_eq!(q_strrchr(s, b'b'), Some(4));
        assert_eq!(q_strrchr(s, b'c'), Some(5));
        // terminator is never examined
        assert_eq!(q_strrchr(s, 0), None);
        assert_eq!(q_strrchr(s, b'z'), None);
        // index 0 IS examined here (asymmetry with Q_strchr)
        assert_eq!(q_strrchr(Some(b"a".as_slice()), b'a'), Some(0));
        assert_eq!(q_strrchr(Some(b"".as_slice()), b'a'), None);
        assert_eq!(q_strrchr(None, b'a'), None);
    }

    // ------------------------------------------------------------ compares

    #[test]
    fn strcmp_cases() {
        assert_eq!(q_strcmp(Some(b"abc"), Some(b"abc")), 0);
        assert_eq!(q_strcmp(Some(b"abc"), Some(b"abd")), -1);
        assert_eq!(q_strcmp(Some(b"abd"), Some(b"abc")), 1);
        assert_eq!(q_strcmp(Some(b"ab"), Some(b"abc")), -1);
        assert_eq!(q_strcmp(Some(b"abc"), Some(b"ab")), 1);
        assert_eq!(q_strcmp(Some(b""), Some(b"")), 0);
        assert_eq!(q_strcmp(Some(b""), Some(b"a")), -1);
        // embedded NUL ends both strings
        assert_eq!(q_strcmp(Some(b"a\0b"), Some(b"a\0c")), 0);
        // unsigned bytes (FASTSTR): 0xff > 'a'; signed char would say -1
        assert_eq!(q_strcmp(Some(b"\xff"), Some(b"a")), 1);
        assert_eq!(q_strcmp(Some(b"\x80"), Some(b"\x7f")), 1);
        // unaligned twin agrees
        assert_eq!(q_strcmp_unaligned(Some(b"abc"), Some(b"abd")), -1);
        assert_eq!(q_strcmp_unaligned(Some(b"abc"), Some(b"abc")), 0);
    }

    #[test]
    fn strcmp_null_sentinel() {
        assert_eq!(q_strcmp(None, None), 0);
        assert_eq!(q_strcmp(None, Some(b"a")), -1);
        assert_eq!(q_strcmp(Some(b"a"), None), 1);
        assert_eq!(q_stricmp(None, Some(b"a")), -1);
        assert_eq!(q_strncmp(None, None, 5), 0);
        assert_eq!(q_strnicmp(Some(b"a"), None, 5), 1);
    }

    #[test]
    fn stricmp_cases() {
        assert_eq!(q_stricmp(Some(b"AbC"), Some(b"aBc")), 0);
        assert_eq!(q_stricmp(Some(b"abc"), Some(b"ABC")), 0);
        assert_eq!(q_stricmp(Some(b"a"), Some(b"B")), -1); // 'A' < 'B'
        assert_eq!(q_stricmp(Some(b"B"), Some(b"a")), 1);
        assert_eq!(q_stricmp(Some(b"Z"), Some(b"a")), 1); // 'Z'(90) > 'A'(65)
        assert_eq!(q_stricmp(Some(b"ab"), Some(b"ABC")), -1); // prefix
        assert_eq!(q_stricmp_unaligned(Some(b"AbC"), Some(b"aBc")), 0);
        // non-letters are not folded
        assert_eq!(q_stricmp(Some(b"A1"), Some(b"a1")), 0);
        assert_eq!(q_stricmp(Some(b"A1"), Some(b"a2")), -1);
    }

    #[test]
    fn strncmp_cases() {
        assert_eq!(q_strncmp(Some(b"abcdef"), Some(b"abcxyz"), 3), 0);
        assert_eq!(q_strncmp(Some(b"abcdef"), Some(b"abcxyz"), 4), -1); // 'd' < 'x'
        assert_eq!(q_strncmp(Some(b"abcdef"), Some(b"abcxyz"), 6), -1);
        // n == 0: always equal, even for different first bytes
        assert_eq!(q_strncmp(Some(b"zzz"), Some(b"aaa"), 0), 0);
        assert_eq!(q_strncmp(Some(b""), Some(b"a"), 0), 0);
        // strings shorter than n: NUL decides
        assert_eq!(q_strncmp(Some(b"ab"), Some(b"abc"), 10), -1);
        assert_eq!(q_strncmp(Some(b"abc"), Some(b"abc"), 100), 0);
        // negative n: C !n-- never fires -> unlimited (quirk preserved)
        assert_eq!(q_strncmp(Some(b"abc"), Some(b"abd"), -1), -1);
        assert_eq!(q_strncmp(Some(b"abc"), Some(b"abc"), -5), 0);
        // unaligned twin, incl. the "reads one past n but does not compare" rule
        assert_eq!(q_strncmp_unaligned(Some(b"ab"), Some(b"ac"), 1), 0);
        assert_eq!(q_strncmp_unaligned(Some(b"ab"), Some(b"ac"), 2), -1);
    }

    #[test]
    fn strnicmp_cases() {
        assert_eq!(q_strnicmp(Some(b"ABCdef"), Some(b"abcXYZ"), 3), 0);
        assert_eq!(q_strnicmp(Some(b"ABCdef"), Some(b"abcXYZ"), 4), -1); // D < X
        assert_eq!(q_strnicmp(Some(b"ABCdef"), Some(b"abcXYZ"), 0), 0);
        assert_eq!(q_strnicmp(Some(b"aBc"), Some(b"AbC"), -1), 0);
        assert_eq!(q_strnicmp_unaligned(Some(b"Ab"), Some(b"aB"), 5), 0);
        assert_eq!(q_strnicmp_unaligned(Some(b"Ab"), Some(b"aC"), 2), -1);
        assert_eq!(q_strnicmp(Some(b"ab"), Some(b"ABC"), 10), -1); // prefix
    }

    // ------------------------------------------------------------ ptr mirrors

    #[test]
    fn ptr_strlen_and_copies() {
        assert_eq!(unsafe { q_strlen_ptr(b"hello\0".as_ptr()) }, 5);
        assert_eq!(unsafe { q_strlen_ptr(ptr::null()) }, 0);
        assert_eq!(unsafe { q_strlen_ptr(b"\0".as_ptr()) }, 0);

        let mut dst = [0u8; 16];
        let src = b"hi\0";
        assert_eq!(unsafe { q_strcpy_ptr(dst.as_mut_ptr(), src.as_ptr()) }, 2);
        assert_eq!(&dst[..3], b"hi\0");
        assert_eq!(
            unsafe { q_strcpy_unaligned_ptr(dst.as_mut_ptr(), src.as_ptr()) },
            2
        );
        assert_eq!(
            unsafe { q_strcpy_ptr(ptr::null_mut(), src.as_ptr()) },
            0
        );
        assert_eq!(unsafe { q_strcpy_ptr(dst.as_mut_ptr(), ptr::null()) }, 0);

        let mut dst = [0xAAu8; 16];
        assert_eq!(
            unsafe { q_strncpy_ptr(dst.as_mut_ptr(), b"abcdef\0".as_ptr(), 4) },
            6
        );
        assert_eq!(&dst[..4], b"abc\0");
        assert_eq!(
            unsafe { q_strncpy_ptr(dst.as_mut_ptr(), b"abcdef\0".as_ptr(), 1) },
            6
        );
        assert_eq!(dst[0], 0);
        assert_eq!(
            unsafe { q_strncpy_unaligned_ptr(dst.as_mut_ptr(), b"hi\0".as_ptr(), 10) },
            2
        );
        assert_eq!(&dst[..3], b"hi\0");
        assert_eq!(
            unsafe { q_strncpy_ptr(dst.as_mut_ptr(), b"hi\0".as_ptr(), 0) },
            0
        );
    }

    #[test]
    fn ptr_cat_family() {
        let mut dst = [0u8; 16];
        dst[..3].copy_from_slice(b"ab\0");
        assert_eq!(
            unsafe { q_strcat_ptr(dst.as_mut_ptr(), b"cd\0".as_ptr()) },
            4
        );
        assert_eq!(&dst[..5], b"abcd\0");

        // byte-loop strncat: result capped at size-1 chars, would-be return
        let mut dst = [b'x'; 8];
        dst[..3].copy_from_slice(b"ab\0");
        assert_eq!(
            unsafe { q_strncat_ptr(dst.as_mut_ptr(), b"cdef\0".as_ptr(), 4) },
            6
        );
        assert_eq!(&dst[..4], b"abc\0");
        assert_eq!(dst[4], b'x');

        // size 6: 5 chars fit
        let mut dst = [0u8; 16];
        dst[..3].copy_from_slice(b"ab\0");
        assert_eq!(
            unsafe { q_strncat_ptr(dst.as_mut_ptr(), b"cdef\0".as_ptr(), 6) },
            6
        );
        assert_eq!(&dst[..6], b"abcde\0");

        // dst already longer than size: nothing appended, would-be return
        let mut dst = [0u8; 16];
        dst[..7].copy_from_slice(b"abcdef\0");
        assert_eq!(
            unsafe { q_strncat_ptr(dst.as_mut_ptr(), b"xy\0".as_ptr(), 3) },
            8
        );
        assert_eq!(&dst[..7], b"abcdef\0");
        assert_eq!(
            unsafe { q_strncat_ptr(dst.as_mut_ptr(), b"xy\0".as_ptr(), 0) },
            0
        );
    }

    #[test]
    fn ptr_search_and_compare() {
        let s = b"abcabc\0";
        let base = s.as_ptr();
        // Q_strchr quirk: index 0 skipped
        let p = unsafe { q_strchr_ptr(base, b'a') };
        assert_eq!(unsafe { p.offset_from(base) }, 3);
        let p = unsafe { q_strchr_ptr(base, 0) };
        assert_eq!(unsafe { p.offset_from(base) }, 6);
        assert_eq!(unsafe { q_strchr_ptr(base, b'z') }, ptr::null());
        assert_eq!(unsafe { q_strchr_ptr(ptr::null(), b'a') }, ptr::null());

        let p = unsafe { q_strrchr_ptr(base, b'b') };
        assert_eq!(unsafe { p.offset_from(base) }, 4);
        let p = unsafe { q_strrchr_ptr(base, b'a') };
        assert_eq!(unsafe { p.offset_from(base) }, 3);
        assert_eq!(unsafe { q_strrchr_ptr(base, 0) }, ptr::null());

        assert_eq!(
            unsafe { q_strcmp_ptr(b"abc\0".as_ptr(), b"abd\0".as_ptr()) },
            -1
        );
        assert_eq!(
            unsafe { q_strcmp_unaligned_ptr(b"abc\0".as_ptr(), b"abc\0".as_ptr()) },
            0
        );
        assert_eq!(
            unsafe { q_stricmp_ptr(b"AbC\0".as_ptr(), b"aBc\0".as_ptr()) },
            0
        );
        assert_eq!(
            unsafe { q_stricmp_unaligned_ptr(b"a\0".as_ptr(), b"B\0".as_ptr()) },
            -1
        );
        assert_eq!(unsafe { q_strcmp_ptr(ptr::null(), ptr::null()) }, 0);
        assert_eq!(
            unsafe { q_strcmp_ptr(ptr::null(), b"a\0".as_ptr()) },
            -1
        );
        assert_eq!(
            unsafe { q_strcmp_ptr(b"a\0".as_ptr(), ptr::null()) },
            1
        );

        assert_eq!(
            unsafe { q_strncmp_ptr(b"abcdef\0".as_ptr(), b"abcxyz\0".as_ptr(), 3) },
            0
        );
        assert_eq!(
            unsafe { q_strncmp_ptr(b"abcdef\0".as_ptr(), b"abcxyz\0".as_ptr(), 4) },
            -1
        );
        assert_eq!(
            unsafe { q_strncmp_ptr(b"zzz\0".as_ptr(), b"aaa\0".as_ptr(), 0) },
            0
        );
        assert_eq!(
            unsafe { q_strncmp_unaligned_ptr(b"abc\0".as_ptr(), b"abd\0".as_ptr(), -1) },
            -1
        );
        assert_eq!(
            unsafe { q_strnicmp_ptr(b"ABCdef\0".as_ptr(), b"abcXYZ\0".as_ptr(), 3) },
            0
        );
        assert_eq!(
            unsafe { q_strnicmp_unaligned_ptr(b"ABCdef\0".as_ptr(), b"abcXYZ\0".as_ptr(), 4) },
            -1
        );
    }
}
