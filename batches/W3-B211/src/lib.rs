//! Port (PASS 1) of `xash3d/mainui/miniutl/miniutl.h` (208 lines, Flying With Gauss, 2019).
//!
//! The C header is a universal replacement for the removed tier0/vstdlib
//! umbrella. Ported faithfully ("REAL"): integer typedefs, assert machinery,
//! `Error`, `Min`/`Max`, placement-construct helpers, allocation aliases.
//! Platform/compiler annotation macros (SAL, `FORCEINLINE`, `FMTFUNCTION`,
//! `_vsnprintf`, `__cdecl`) have no Rust statement-level equivalent and are
//! documented below as dropped no-ops; the functions they annotated carry
//! the equivalent Rust attributes/checks instead.
//!
//! # C stdlib include mapping (miniutl.h lines 9-16, 167, 184-187)
//!
//! - `assert.h`        -> `assert!` / `cfg!(debug_assertions)` in the assert macros.
//! - `stdlib.h`        -> `std::process::abort` (`error`), extern C `malloc`/`realloc`/`free`.
//! - `stddef.h`        -> `usize` signatures.
//! - `stdarg.h`        -> `core::fmt::Arguments` (no `va_list`); see `assert_msg`/`msg`.
//! - `stdio.h`         -> `print!`/`println!` (`msg`/`error`).
//! - `string.h`        -> `core::ptr::write_bytes` (`secure_zero_memory`).
//! - `ctype.h`         -> used by `strtools.h` only; not by this header's own code.
//! - `stdint.h`        -> the `int8`..`uint64` aliases below.
//! - `<new>`/`new.h`   -> `core::ptr::write` / `core::ptr::drop_in_place` (construct helpers).
//!
//! # Compiler/platform macros (lines 17-80) — dropped, with Rust equivalents
//!
//! - `FORCEINLINE`           -> `#[inline(always)]` applied to `Min`/`Max`/`array_size`.
//! - `FMTFUNCTION(n,m)`      -> dropped; Rust `format_args!` call sites are type-checked
//!                              natively, no `__attribute__((format))` needed.
//! - `_vsnprintf`            -> `format_args!` formatting inside `assert_msg`.
//! - `__cdecl`               -> dropped (non-MSVC branch); Rust has no cdecl annotation.
//! - MSVC6 (`_MSC_VER==1200`) fixed typedefs branch -> same widths as the `<stdint.h>`
//!   branch, so a single alias set below covers both.
//! - SAL block (`PRINTF_FORMAT_STRING`, `SCANF_FORMAT_STRING`, `IN_Z`, `IN_CAP(x)`,
//!   `IN_BYTECAP(x)`, `OUT_Z_CAP(x)`, `OUT_CAP(x)`, `OUT_BYTECAP(x)`, `OUT_Z_BYTECAP(x)`,
//!   `INOUT_BYTECAP(x)`, `INOUT_Z_CAP(x)`, `INOUT_Z_BYTECAP(x)`, `IN_Z_ARRAY`,
//!   `OUT_Z_ARRAY`, `INOUT_Z_ARRAY`) -> dropped. These are empty unless
//!   `_MSC_VER >= 1600 && _PREFAST_`; Rust signatures carry the real types, and
//!   printf-style checking is intrinsic to `format_args!`. C `%d`-style format
//!   strings passed to the assert macros must be rewritten with Rust `{}`
//!   placeholders by callers (see NEEDS in SUMMARY.md).
//!
//! # `NDEBUG` mapping (lines 93-115)
//!
//! Rust `cfg!(debug_assertions)` plays the role of `#ifndef NDEBUG`:
//! debug profile -> `assert_msg` runs (formatted buffer built, then asserted);
//! release profile -> the assert macros evaluate only the predicate
//! expression once and discard it, exactly like the `( x )` macro bodies.
//! `assert_msg` itself always asserts, mirroring the real C function.
//!
//! # Miniutl module map (documented, NOT duplicated here)
//!
//! `miniutl.h` includes exactly one sibling header, at line 82:
//!
//! - `strtools.h` — `V_strlen`/`V_strcmp`/`V_memcpy`/... aliases, `V_strncmp`,
//!   `V_strnicmp`, `V_strnchr`, `V_stristr`, `V_strnistr`, `V_stricmp`,
//!   `V_strncpy`, `V_vsnprintf[_Ret]`, `V_snprintf`, `V_strncat`,
//!   `COPY_ALL_CHARACTERS`, `V_isspace`, split helpers. NOT ported here
//!   (separate batch). Note the C cycle: `strtools.h` line 21 includes
//!   `miniutl.h` back, resolved by `#pragma once`; the Rust `strtools` port
//!   should depend on this crate for `int8`..`uint64`/`uint` and ignore the
//!   SAL annotations (`OUT_Z_CAP(...)` etc.) in its own signatures.
//!   `strtools.h` also forward-declares `CUtlMemory`/`CUtlVector` (dep types
//!   owned by their own batches; none are referenced by this header, so this
//!   crate needs no local dedup types).
//!
//! Headers that include `miniutl.h` themselves (verified by grep; they depend
//! on THIS crate's types/macros, their content is not duplicated here):
//! `strtools.h:21`, `utlmemory.h:18`, `utlstring.h:13`, `generichash.h:27`,
//! `minbase_endian.h:11`.
//!
//! Sibling headers NOT included by `miniutl.h` (each its own batch):
//! `bitstring.h`, `fmtstr.h` (includes `strtools.h`), `ipv6text.h`,
//! `utlbuffer.h` (includes `utlmemory.h`, `utlstring.h`, `minbase_endian.h`),
//! `utlhashmap.h` (includes `bitstring.h`, `utlvector.h`),
//! `utllinkedlist.h` (includes `utlmemory.h`), `utlmap.h` (includes
//! `utlrbtree.h`), `utlpriorityqueue.h` (includes `utlvector.h`),
//! `utlrbtree.h` (includes `utlmemory.h`), `utlvector.h` (includes
//! `utlmemory.h`), plus the `.cpp`/`.c` units `strtools.cpp`, `utlmemory.cpp`,
//! `utlbuffer.cpp`, `utlstring.cpp` (includes `utlstring.h`+`utlvector.h`),
//! `bitstring.cpp`, `ipv6text.c`.

#![allow(non_snake_case, non_camel_case_types, dead_code)]

use core::ffi::c_void;

// ---------------------------------------------------------------------------
// Integer typedefs (miniutl.h lines 153-181).
// The MSVC6 branch (plain C types) and the <stdint.h> branch agree on widths,
// so one alias set covers both. `uint` is C `unsigned int` (32-bit on all
// supported Xash3D targets: LLP64/LP64/ILP32).
// ---------------------------------------------------------------------------

pub type int8 = i8;
pub type uint8 = u8;
pub type int16 = i16;
pub type uint16 = u16;
pub type int32 = i32;
pub type uint32 = u32;
pub type int64 = i64;
pub type uint64 = u64;
pub type uint = u32;

// ---------------------------------------------------------------------------
// COMPILE_TIME_ASSERT (lines 84-88). The non-`MY_COMPILER_SUCKS` branch is
// C++ `static_assert`; the fallback branch is the array-length trick
// `typedef int UNIQUE_ID[(pred) ? 1 : -1]`. We port the array-length form
// (`[(); (pred) as usize] = [()]`): type-checks iff `pred` is true (1),
// a length mismatch when false (0). `pred` must be a bool (or integer
// castable to usize) constant expression.
// ---------------------------------------------------------------------------

#[macro_export]
macro_rules! compile_time_assert {
    ($pred:expr) => {
        const _: [(); ($pred) as usize] = [()];
    };
}

/// Exact C spelling of `compile_time_assert!`; delegates to it.
#[macro_export]
macro_rules! COMPILE_TIME_ASSERT {
    ($pred:expr) => {
        $crate::compile_time_assert!($pred);
    };
}

// ---------------------------------------------------------------------------
// Assert / DbgAssert (line 90-91): `#define Assert(x) assert(x)`, same for
// DbgAssert (C comment wonders if it should raise under debugger only; the
// code does not distinguish). Non-NDEBUG `assert` aborts on failure;
// NDEBUG compiles the check out but still evaluates `x` as `( x )`.
// Rust: `cfg!(debug_assertions)` == `#ifndef NDEBUG`.
// ---------------------------------------------------------------------------

#[macro_export]
macro_rules! Assert {
    ($x:expr) => {{
        if cfg!(debug_assertions) {
            assert!($x);
        } else {
            let _ = &($x);
        }
    }};
}

#[macro_export]
macro_rules! DbgAssert {
    ($x:expr) => {{
        if cfg!(debug_assertions) {
            assert!($x);
        } else {
            let _ = &($x);
        }
    }};
}

// ---------------------------------------------------------------------------
// AssertMsg (lines 93-115).
//
// C (non-NDEBUG): formats the variadic message into `char buf[1024]` via
// `_vsnprintf`, then `assert(pred && fmt)`. Note the C code faithfully
// reproduced here: the formatted buffer is computed (arguments evaluated,
// truncated to 1023 chars + NUL) and then DISCARDED; the assert checks the
// predicate only (`fmt` non-NULL is vacuous for a Rust `Arguments`).
// Format arguments are therefore evaluated in debug builds even on success,
// exactly as the varargs are evaluated by `_vsnprintf` in C.
//
// C (NDEBUG): macros `( x )` — predicate evaluated once, message arguments
// never evaluated. The Rust macros below mirror both branches.
// ---------------------------------------------------------------------------

/// `int pred` promoted to `bool`; `fmt` is the already-formed C varargs,
/// passed by the assert macros as `format_args!(...)`.
pub fn assert_msg(pred: bool, fmt: core::fmt::Arguments<'_>) {
    // C: char buf[1024]; _vsnprintf(buf, sizeof(buf), fmt, va);  // <=1023 chars + NUL
    let mut buf = format!("{}", fmt);
    if buf.len() > 1023 {
        let mut idx = 1023;
        while !buf.is_char_boundary(idx) {
            idx -= 1;
        }
        buf.truncate(idx);
    }
    let _ = buf; // discarded in C too; kept only for the formatting side effects.
    assert!(pred);
}

/// Debug branch of the C `AssertMsg` function call site. Release branch
/// evaluates only the predicate (message arguments are not evaluated).
#[macro_export]
macro_rules! AssertMsg {
    ($pred:expr, $($arg:tt)*) => {{
        if cfg!(debug_assertions) {
            $crate::assert_msg($pred, format_args!($($arg)*));
        } else {
            let _ = &($pred);
        }
    }};
}

/// `AssertMsg1(x, msg, msg1)` / `DbgAssertMsg1(x, msg, msg1)` (lines 105-106).
#[macro_export]
macro_rules! AssertMsg1 {
    ($pred:expr, $msg:expr, $msg1:expr) => {{
        if cfg!(debug_assertions) {
            $crate::assert_msg($pred, format_args!($msg, $msg1));
        } else {
            let _ = &($pred);
        }
    }};
}

#[macro_export]
macro_rules! DbgAssertMsg1 {
    ($pred:expr, $msg:expr, $msg1:expr) => {{
        $crate::AssertMsg1!($pred, $msg, $msg1)
    }};
}

/// `AssertMsg2(x, msg, msg1, msg2)` (line 107).
#[macro_export]
macro_rules! AssertMsg2 {
    ($pred:expr, $msg:expr, $msg1:expr, $msg2:expr) => {{
        if cfg!(debug_assertions) {
            $crate::assert_msg($pred, format_args!($msg, $msg1, $msg2));
        } else {
            let _ = &($pred);
        }
    }};
}

/// `AssertEquals(_exp, _expectedValue)` (line 108):
/// `AssertMsg2((_exp) == (_expectedValue), "Expected %d but got %d!", (_expectedValue), (_exp))`.
/// Debug: each operand is evaluated TWICE (comparison + message argument),
/// as in C; the failure message prints expected first, got second.
/// Release (NDEBUG `( x )` with `x` = first macro arg): only `_exp` is
/// evaluated, `_expectedValue` never is. Operands must implement `Display`
/// in debug builds (C used `%d` ints).
#[macro_export]
macro_rules! AssertEquals {
    ($exp:expr, $expected:expr) => {{
        if cfg!(debug_assertions) {
            $crate::assert_msg(
                ($exp) == ($expected),
                format_args!("Expected {} but got {}!", ($expected), ($exp)),
            );
        } else {
            let _ = &($exp);
        }
    }};
}

/// `VerifyEquals(x, y)` (line 117) is exactly `AssertEquals(x, y)`.
#[macro_export]
macro_rules! VerifyEquals {
    ($x:expr, $y:expr) => {
        $crate::AssertEquals!($x, $y)
    };
}

// ---------------------------------------------------------------------------
// Allocation aliases (lines 119-125): PvAlloc/PvRealloc/FreePv are plain
// macro aliases of malloc/realloc/free; SecureZeroMemory is memset(ptr,0,len)
// (defined unless modern Win32, where the WinAPI macro exists — the zeroing
// effect is identical, so this port defines it unconditionally); Msg is printf.
// Kept as real extern C calls: C `realloc`/`free` take no old-size argument,
// which `std::alloc::realloc` would require, so extern C is the faithful port.
// ---------------------------------------------------------------------------

extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn realloc(ptr: *mut c_void, size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
}

/// `PvAlloc` -> `malloc`. Returns null on failure, like C.
pub unsafe fn pv_alloc(size: usize) -> *mut u8 {
    unsafe { malloc(size) as *mut u8 }
}

#[allow(non_snake_case)]
pub unsafe fn PvAlloc(size: usize) -> *mut u8 {
    unsafe { pv_alloc(size) }
}

/// `PvRealloc` -> `realloc`. May move the block; null on failure.
pub unsafe fn pv_realloc(ptr: *mut u8, new_size: usize) -> *mut u8 {
    unsafe { realloc(ptr as *mut c_void, new_size) as *mut u8 }
}

#[allow(non_snake_case)]
pub unsafe fn PvRealloc(ptr: *mut u8, new_size: usize) -> *mut u8 {
    unsafe { pv_realloc(ptr, new_size) }
}

/// `FreePv` -> `free`. Null is a no-op, like C `free(NULL)`.
pub unsafe fn free_pv(ptr: *mut u8) {
    unsafe { free(ptr as *mut c_void) }
}

#[allow(non_snake_case)]
pub unsafe fn FreePv(ptr: *mut u8) {
    unsafe { free_pv(ptr) }
}

/// `SecureZeroMemory(ptr, len)` -> `memset(ptr, 0, len)`.
pub unsafe fn secure_zero_memory(ptr: *mut u8, len: usize) {
    unsafe { core::ptr::write_bytes(ptr, 0, len) }
}

#[allow(non_snake_case)]
pub unsafe fn SecureZeroMemory(ptr: *mut u8, len: usize) {
    unsafe { secure_zero_memory(ptr, len) }
}

/// `Msg` -> `printf` (the unit is the `Msg!` macro below).
pub fn msg(args: core::fmt::Arguments<'_>) {
    print!("{}", args);
}

#[macro_export]
macro_rules! Msg {
    ($($arg:tt)*) => {
        $crate::msg(format_args!($($arg)*))
    };
}

// ---------------------------------------------------------------------------
// Error (lines 127-131): `puts(msg); abort();`
// ---------------------------------------------------------------------------

/// Prints `msg` with a trailing newline (`puts`), then aborts (`abort()`).
pub fn error(msg: &str) -> ! {
    println!("{}", msg);
    std::process::abort();
}

#[allow(non_snake_case)]
pub fn Error(msg: &str) -> ! {
    error(msg)
}

// ---------------------------------------------------------------------------
// MEM_ALLOC_CREDIT_CLASS() (line 133): tier0 memory-credit annotation,
// empty macro. Ported as an empty macro.
// ---------------------------------------------------------------------------

#[macro_export]
macro_rules! MEM_ALLOC_CREDIT_CLASS {
    () => {};
}

// ---------------------------------------------------------------------------
// Min / Max (lines 135-149): preferred over the MIN/MAX macros (no double
// evaluation of operands). C returns a `const T&` to the winning operand:
// Min returns val2 on equality (`val1 < val2 ? val1 : val2`), Max returns
// val1 only when strictly greater (`val1 > val2 ? val1 : val2`), i.e. val2
// on equality too. Ported with the same reference signature.
// ---------------------------------------------------------------------------

#[inline(always)]
#[allow(non_snake_case)]
pub fn Min<'a, T: PartialOrd>(val1: &'a T, val2: &'a T) -> &'a T {
    if val1 < val2 {
        val1
    } else {
        val2
    }
}

#[inline(always)]
pub fn min<'a, T: PartialOrd>(val1: &'a T, val2: &'a T) -> &'a T {
    Min(val1, val2)
}

#[inline(always)]
#[allow(non_snake_case)]
pub fn Max<'a, T: PartialOrd>(val1: &'a T, val2: &'a T) -> &'a T {
    if val1 > val2 {
        val1
    } else {
        val2
    }
}

#[inline(always)]
pub fn max<'a, T: PartialOrd>(val1: &'a T, val2: &'a T) -> &'a T {
    Max(val1, val2)
}

// ---------------------------------------------------------------------------
// V_ARRAYSIZE (line 151): `sizeof(arr) / sizeof(arr[0])`.
// ---------------------------------------------------------------------------

#[inline(always)]
pub const fn array_size<T, const N: usize>(_arr: &[T; N]) -> usize {
    N
}

#[macro_export]
macro_rules! V_ARRAYSIZE {
    ($arr:expr) => {
        $crate::array_size(&$arr)
    };
}

#[macro_export]
macro_rules! v_array_size {
    ($arr:expr) => {
        $crate::V_ARRAYSIZE!($arr)
    };
}

// ---------------------------------------------------------------------------
// Placement construct helpers (lines 189-205), which need <new>:
//   Construct<T>(p)       -> `new(p) T`          (value-initialization)
//   CopyConstruct<T>(p,s) -> `new(p) T(src)`     (copy construction)
//   Destruct<T>(p)        -> `p->~T()`
// Rust equivalents write into raw storage and drop in place without reading
// uninitialized memory. Deviations forced by Rust's type system:
// value-initialization of PODs is zeroing; here `T: Default` is required,
// so `construct` writes `T::default()` (0 for numbers, empty for Vec etc.).
// Copy construction requires `Clone` (C copy-ctor). All three require a
// valid, aligned, writable `p` pointing at suitably uninitialized (or, for
// destruct, live) storage; null is UB exactly as with C placement new.
// ---------------------------------------------------------------------------

/// `Construct(pMemory)`: placement-construct a default `T` at `p_memory`.
pub unsafe fn construct<T: Default>(p_memory: *mut T) {
    unsafe { core::ptr::write(p_memory, T::default()) }
}

#[allow(non_snake_case)]
pub unsafe fn Construct<T: Default>(p_memory: *mut T) {
    unsafe { construct(p_memory) }
}

/// `CopyConstruct(pMemory, src)`: placement copy-construct at `p_memory`.
pub unsafe fn copy_construct<T: Clone>(p_memory: *mut T, src: &T) {
    unsafe { core::ptr::write(p_memory, src.clone()) }
}

#[allow(non_snake_case)]
pub unsafe fn CopyConstruct<T: Clone>(p_memory: *mut T, src: &T) {
    unsafe { copy_construct(p_memory, src) }
}

/// `Destruct(pMemory)`: run `T`'s destructor at `p_memory` (no deallocation).
pub unsafe fn destruct<T>(p_memory: *mut T) {
    unsafe { core::ptr::drop_in_place(p_memory) }
}

#[allow(non_snake_case)]
pub unsafe fn Destruct<T>(p_memory: *mut T) {
    unsafe { destruct(p_memory) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn integer_widths() {
        assert_eq!(core::mem::size_of::<int8>(), 1);
        assert_eq!(core::mem::size_of::<uint8>(), 1);
        assert_eq!(core::mem::size_of::<int16>(), 2);
        assert_eq!(core::mem::size_of::<uint16>(), 2);
        assert_eq!(core::mem::size_of::<int32>(), 4);
        assert_eq!(core::mem::size_of::<uint32>(), 4);
        assert_eq!(core::mem::size_of::<int64>(), 8);
        assert_eq!(core::mem::size_of::<uint64>(), 8);
        let _u: uint = 3;
    }

    #[test]
    fn min_max_return_winning_reference() {
        let a: i32 = 2;
        let b: i32 = 5;
        assert!(core::ptr::eq(Min(&a, &b), &a));
        assert!(core::ptr::eq(Max(&a, &b), &b));
        // Equality resolves to val2 in both C operators.
        let c: i32 = 2;
        assert!(core::ptr::eq(Min(&a, &c), &c));
        assert!(core::ptr::eq(Max(&a, &c), &c));
        assert_eq!(*min(&a, &b), 2);
        assert_eq!(*max(&a, &b), 5);
    }

    #[test]
    fn array_size_counts() {
        let arr = [0u8; 7];
        assert_eq!(array_size(&arr), 7);
        assert_eq!(crate::V_ARRAYSIZE!(arr), 7);
        assert_eq!(crate::v_array_size!([1, 2, 3]), 3);
    }

    #[test]
    fn alloc_zero_realloc_free() {
        unsafe {
            let p = pv_alloc(16);
            assert!(!p.is_null());
            secure_zero_memory(p, 16);
            for i in 0..16 {
                assert_eq!(*p.add(i), 0);
            }
            let p2 = PvRealloc(p, 32);
            assert!(!p2.is_null());
            FreePv(p2);
            free_pv(core::ptr::null_mut());
        }
    }

    #[test]
    fn construct_copy_destruct() {
        unsafe {
            let mut slot: core::mem::MaybeUninit<Vec<i32>> = core::mem::MaybeUninit::uninit();
            Construct(slot.as_mut_ptr());
            Destruct(slot.as_mut_ptr());

            let src = vec![1, 2, 3];
            let mut slot2: core::mem::MaybeUninit<Vec<i32>> = core::mem::MaybeUninit::uninit();
            copy_construct(slot2.as_mut_ptr(), &src);
            assert_eq!(slot2.assume_init_ref().len(), 3);
            destruct(slot2.as_mut_ptr());
        }
    }

    #[test]
    fn assert_macros_passing() {
        assert_msg(true, format_args!("fine {}", 1));
        crate::AssertMsg!(true, "fine {}", 1);
        crate::AssertMsg1!(true, "x={}", 1);
        crate::DbgAssertMsg1!(true, "x={}", 1);
        crate::AssertMsg2!(true, "{} {}", 1, 2);
        crate::AssertEquals!(2, 2);
        crate::VerifyEquals!(2, 2);
        crate::Assert!(1 < 2);
        crate::DbgAssert!(true);
        crate::Msg!("msg {}\n", 3);
        crate::MEM_ALLOC_CREDIT_CLASS!();
        crate::compile_time_assert!(core::mem::size_of::<u8>() == 1);
        crate::COMPILE_TIME_ASSERT!(core::mem::size_of::<u32>() == 4);
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic]
    fn assert_equals_panics_in_debug() {
        crate::AssertEquals!(1, 2);
    }
}
