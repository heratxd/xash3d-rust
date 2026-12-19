//! Port of Xash3D `engine/common/crtlib.c` (+ the crtlib section of
//! `crtlib.h` and the `Q_str*` helpers in `crtlib_inline.h`): the engine's
//! internal replacements for libc string/memory/number routines.
//!
//! Conventions (see SUMMARY.md for the full deviation list):
//! - Safe slice API is primary. A `&[u8]`/`&str` slice is treated exactly
//!   like a C string: its effective contents end at the first `0` byte or
//!   at the end of the slice, whichever comes first. `Q_atof` & friends
//!   therefore stop at an embedded NUL just like the C pointer walk.
//! - Where the C API is raw-pointer based there is also an `unsafe fn
//!   ..._ptr` twin implementing the C byte loop manually (no libc). Each
//!   carries a `SAFETY:` contract. Pointer twins deliberately keep the
//!   caller-guarantees-capacity behaviour of C; the safe twins clamp
//!   writes to the destination slice instead of overflowing it.
//! - Return values follow the (portable, non-`XASH_FASTSTR`) inline
//!   implementations: `Q_strcpy`/`Q_strncpy` return the source length,
//!   `Q_strcat`/`Q_strncat` return the would-be total length (`strl*`
//!   semantics, the buffer size counts the NUL), comparisons return
//!   exactly `-1`/`0`/`1`.
//! - `Q_stricmpext`, the `Q_vsnprintf` truncation wrapper and
//!   `Q_pretifymem` reproduce C quirks/bugs on purpose (documented at
//!   each fn). One exception: `Q_strchr`'s inline variant skips `s[0]`
//!   (off-by-one bug); the libc semantics the `XASH_SKIPCRTLIB` build
//!   uses are ported instead (documented at `q_strchr`).

#![allow(non_camel_case_types)]

use std::cmp::Ordering;

/// C: `typedef unsigned char byte;` (canonical — `xtypes::byte`).
pub use xtypes::{byte};
/// C: `typedef enum { false, true } qboolean;` (in `xash3d_types.h`).
pub type qboolean = bool;
/// C: `typedef char string[MAX_STRING];` (`common.h`, buffer used by
/// `Q_atov`/`Q_timestamp`).
pub type string = [u8; MAX_STRING];
/// C: `#define MAX_STRING 256`
pub const MAX_STRING: usize = 256;

// ---- crtlib.h: timestamp modes ----
pub const TIME_FULL: i32 = 0;
pub const TIME_DATE_ONLY: i32 = 1;
pub const TIME_TIME_ONLY: i32 = 2;
pub const TIME_NO_SECONDS: i32 = 3;
pub const TIME_YEAR_ONLY: i32 = 4;
pub const TIME_FILENAME: i32 = 5;

// ---- crtlib.h: command flags (BIT(n) == 1U << n, common.h) ----
pub const CMD_EXTDLL: u32 = 1 << 0;
pub const CMD_CLIENTDLL: u32 = 1 << 1;
pub const CMD_LOCALONLY: u32 = 1 << 2;

/// C: `cmd_source_t` (cmd.c state; only the enum is declared here).
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CmdSource {
    SrcClient = 0,
    SrcCommand = 1,
    SrcServer = 2,
}
pub type cmd_source_t = CmdSource;

/// C: `typedef void (*setpair_t)(const char*, const char*, void*, void*);`
pub type setpair_t = unsafe extern "C" fn(
    *const u8,
    *const u8,
    *mut std::ffi::c_void,
    *mut std::ffi::c_void,
);
/// C: `typedef void (*xcommand_t)(void);`
pub type xcommand_t = unsafe extern "C" fn();

// ---- crtlib.h: cvar flags (cvardef.h enum, values only) ----
pub const CVAR_ARCHIVE: u32 = 1 << 0;
pub const CVAR_USERINFO: u32 = 1 << 1;
pub const CVAR_SERVERNOTIFY: u32 = 1 << 2;
pub const CVAR_EXTDLL: u32 = 1 << 3;
pub const CVAR_CLIENTDLL: u32 = 1 << 4;
pub const CVAR_PROTECTED: u32 = 1 << 5;
pub const CVAR_SPONLY: u32 = 1 << 6;
pub const CVAR_PRINTABLEONLY: u32 = 1 << 7;
pub const CVAR_UNLOGGED: u32 = 1 << 8;
pub const CVAR_NOEXTRAWHITESPACE: u32 = 1 << 9;
pub const CVAR_SERVERINFO: u32 = 1 << 10;
pub const CVAR_PHYSICINFO: u32 = 1 << 11;
pub const CVAR_RENDERINFO: u32 = 1 << 12;
pub const CVAR_CHEAT: u32 = 1 << 13;
pub const CVAR_INIT: u32 = 1 << 14;
pub const CVAR_LATCH: u32 = 1 << 15;
pub const CVAR_READ_ONLY: u32 = 1 << 16;
pub const CVAR_LATCH_VIDEO: u32 = 1 << 17;
pub const CVAR_USER_CREATED: u32 = 1 << 18;
pub const CVAR_GLCONFIG: u32 = 1 << 19;
pub const CVAR_LOCALONLY: u32 = 1 << 20;

// ---------------------------------------------------------------- helpers

/// Length of the C string inside `s`: index of first NUL or `s.len()`.
fn cstr_len(s: &[u8]) -> usize {
    s.iter().position(|&b| b == 0).unwrap_or(s.len())
}

/// Byte at `i`, or `0` past the end — mirrors walking a C string pointer
/// onto its terminator without ever reading out of bounds.
fn getb(s: &[u8], i: usize) -> u8 {
    s.get(i).copied().unwrap_or(0)
}

/// Effective C-string contents of `s`.
fn cstr(s: &[u8]) -> &[u8] {
    &s[..cstr_len(s)]
}

// ------------------------------------------------------------------- case

/// C: `Q_toupper` — ASCII-only `'a'..='z'` → `'A'..='Z'`, else identity.
pub fn q_toupper(ch: u8) -> u8 {
    if (b'a'..=b'z').contains(&ch) {
        ch + b'A' - b'a'
    } else {
        ch
    }
}

/// C: `Q_tolower` — ASCII-only `'A'..='Z'` → `'a'..='z'`, else identity.
pub fn q_tolower(ch: u8) -> u8 {
    if (b'A'..=b'Z').contains(&ch) {
        ch + b'a' - b'A'
    } else {
        ch
    }
}

/// C: `Q_strnlwr(in, out, size_out)` — copy `in` lower-cased into the
/// fixed buffer `out`, at most `out.len()-1` chars plus a NUL at the
/// write position. Bytes past the NUL are left untouched (as in C).
/// `out.is_empty()` (C `size_out == 0`) writes nothing.
pub fn q_strnlwr(inp: &[u8], out: &mut [u8]) {
    if out.is_empty() {
        return;
    }
    let src = cstr(inp);
    let n = src.len().min(out.len() - 1);
    for i in 0..n {
        out[i] = q_tolower(src[i]);
    }
    out[n] = 0;
}

/// C: `Q_strnupr(in, out, size_out)` — `q_strnlwr` upper-cased.
pub fn q_strnupr(inp: &[u8], out: &mut [u8]) {
    if out.is_empty() {
        return;
    }
    let src = cstr(inp);
    let n = src.len().min(out.len() - 1);
    for i in 0..n {
        out[i] = q_toupper(src[i]);
    }
    out[n] = 0;
}

/// Convenience: owned upper-cased C-string bytes (no trailing NUL).
pub fn q_strupr(s: &[u8]) -> Vec<u8> {
    cstr(s).iter().map(|&b| q_toupper(b)).collect()
}

/// Convenience: owned lower-cased C-string bytes (no trailing NUL).
pub fn q_strlwr(s: &[u8]) -> Vec<u8> {
    cstr(s).iter().map(|&b| q_tolower(b)).collect()
}

/// Convenience `&str` version of `q_strupr` (lossy for non-UTF-8 result,
/// which cannot happen from a `&str` input under ASCII-only casing).
pub fn q_strupr_str(s: &str) -> String {
    String::from_utf8_lossy(&q_strupr(s.as_bytes())).into_owned()
}

/// Convenience `&str` version of `q_strlwr`.
pub fn q_strlwr_str(s: &str) -> String {
    String::from_utf8_lossy(&q_strlwr(s.as_bytes())).into_owned()
}

/// SAFETY: `inp` must be readable up to its NUL (or `size` bytes);
/// `out` must be writable for `size` bytes; both non-null if `size > 0`.
pub unsafe fn q_strnlwr_ptr(inp: *const u8, out: *mut u8, size: usize) {
    if size == 0 || inp.is_null() || out.is_null() {
        return;
    }
    let mut i = 0usize;
    while i + 1 < size {
        let c = unsafe { *inp.add(i) };
        if c == 0 {
            break;
        }
        unsafe { *out.add(i) = q_tolower(c) };
        i += 1;
    }
    unsafe { *out.add(i) = 0 };
}

/// SAFETY: same contract as `q_strnlwr_ptr`.
pub unsafe fn q_strnupr_ptr(inp: *const u8, out: *mut u8, size: usize) {
    if size == 0 || inp.is_null() || out.is_null() {
        return;
    }
    let mut i = 0usize;
    while i + 1 < size {
        let c = unsafe { *inp.add(i) };
        if c == 0 {
            break;
        }
        unsafe { *out.add(i) = q_toupper(c) };
        i += 1;
    }
    unsafe { *out.add(i) = 0 };
}

// --------------------------------------------------------------- Q_strlen

/// C: `Q_strlen` — length of the C string in `s` (bytes before NUL).
pub fn q_strlen(s: &[u8]) -> usize {
    cstr_len(s)
}

/// C: `Q_strlen(NULL) == 0`.
pub fn q_strlen_opt(s: Option<&[u8]>) -> usize {
    s.map_or(0, q_strlen)
}

/// SAFETY: `s` must be null or point to a readable NUL-terminated buffer.
pub unsafe fn q_strlen_ptr(s: *const u8) -> usize {
    if s.is_null() {
        return 0;
    }
    let mut n = 0usize;
    while unsafe { *s.add(n) } != 0 {
        n += 1;
    }
    n
}

// ------------------------------------------------- Q_strcpy / Q_strncpy

/// C: `Q_strcpy(dst, src)` (safe twin): copies src's C string plus NUL
/// into `dst`, returns src length (not incl. NUL). Deviation from C,
/// needed for memory safety: if `src` does not fit, only
/// `dst.len()-1` chars + NUL are written (still returns full src
/// length) instead of overflowing `dst`. Empty `dst` returns 0.
pub fn q_strcpy(dst: &mut [u8], src: &[u8]) -> usize {
    if dst.is_empty() {
        return 0;
    }
    let sl = cstr_len(src);
    let n = sl.min(dst.len() - 1);
    dst[..n].copy_from_slice(&src[..n]);
    dst[n] = 0;
    sl
}

/// C: `Q_strncpy(dst, src, size)` — despite the name this is a
/// `strlcpy`: copies at most `size-1` chars, always NUL-terminates
/// (if `size > 0`), and returns the full source length. `size` is
/// clamped to `dst.len()` (C would overflow a smaller real buffer).
pub fn q_strncpy(dst: &mut [u8], src: &[u8], size: usize) -> usize {
    if dst.is_empty() || size == 0 {
        return 0;
    }
    let window = size.min(dst.len());
    let sl = cstr_len(src);
    let n = sl.min(window - 1);
    dst[..n].copy_from_slice(&src[..n]);
    dst[n] = 0;
    sl
}

/// C: `Q_strcat(dst, src)` (safe twin): appends src's C string at dst's
/// NUL, returns `dst_len + src_len`. Deviation: a `dst` with no NUL
/// (C: unbounded scan/overflow, UB) writes nothing and returns
/// `dst.len() + src_len`; too-small `dst` is truncated to fit + NUL.
pub fn q_strcat(dst: &mut [u8], src: &[u8]) -> usize {
    if dst.is_empty() {
        return 0;
    }
    let sl = cstr_len(src);
    match dst.iter().position(|&b| b == 0) {
        Some(dl) => {
            let n = sl.min(dst.len() - 1 - dl);
            dst[dl..dl + n].copy_from_slice(&src[..n]);
            dst[dl + n] = 0;
            dl + sl
        }
        None => dst.len() + sl,
    }
}

/// C: `Q_strncat(dst, src, size)` — `strlcat` with `size` = total
/// buffer size including NUL: scans dst only within `size`, appends at
/// most `size-1-dlen` chars, NUL-terminates, returns would-be length
/// `dlen + strlen(src)`. If no NUL lies within `size`, nothing is
/// written and `size + strlen(src)` is returned (as in C).
pub fn q_strncat(dst: &mut [u8], src: &[u8], size: usize) -> usize {
    if dst.is_empty() || size == 0 {
        return 0;
    }
    let window = size.min(dst.len());
    let sl = cstr_len(src);
    let dl = dst[..window].iter().position(|&b| b == 0).unwrap_or(window);
    if dl == window {
        return dl + sl;
    }
    let n = sl.min(window - 1 - dl);
    dst[dl..dl + n].copy_from_slice(&src[..n]);
    dst[dl + n] = 0;
    dl + sl
}

/// SAFETY: `dst` writable for `strlen(src)+1` bytes, `src` a readable
/// NUL-terminated string, both non-null (null returns 0, as in C).
pub unsafe fn q_strcpy_ptr(dst: *mut u8, src: *const u8) -> usize {
    if dst.is_null() || src.is_null() {
        return 0;
    }
    let mut n = 0usize;
    loop {
        let c = unsafe { *src.add(n) };
        unsafe { *dst.add(n) = c };
        if c == 0 {
            return n;
        }
        n += 1;
    }
}

/// SAFETY: `dst` writable for `size` bytes, `src` readable
/// NUL-terminated. Returns `strlen(src)` (strlcpy semantics, above).
pub unsafe fn q_strncpy_ptr(dst: *mut u8, src: *const u8, size: usize) -> usize {
    if dst.is_null() || src.is_null() || size == 0 {
        return 0;
    }
    let sl = unsafe { q_strlen_ptr(src) };
    let n = sl.min(size - 1);
    for i in 0..n {
        unsafe { *dst.add(i) = *src.add(i) };
    }
    unsafe { *dst.add(n) = 0 };
    sl
}

/// SAFETY: `dst` a readable/writable NUL-terminated buffer with room
/// for `strlen(dst)+strlen(src)+1` bytes, `src` NUL-terminated.
pub unsafe fn q_strcat_ptr(dst: *mut u8, src: *const u8) -> usize {
    if dst.is_null() || src.is_null() {
        return 0;
    }
    let dl = unsafe { q_strlen_ptr(dst) };
    let mut d = unsafe { dst.add(dl) };
    let mut s = src;
    loop {
        unsafe {
            *d = *s;
            d = d.add(1);
            let c = *s;
            s = s.add(1);
            if c == 0 {
                break;
            }
        }
    }
    dl + unsafe { q_strlen_ptr(src) }
}

/// SAFETY: `dst` writable for `size` bytes and readable up to its NUL
/// within `size`; `src` a readable NUL-terminated string.
pub unsafe fn q_strncat_ptr(dst: *mut u8, src: *const u8, size: usize) -> usize {
    if dst.is_null() || src.is_null() || size == 0 {
        return 0;
    }
    unsafe {
        let mut dl = 0usize;
        while dl < size && *dst.add(dl) != 0 {
            dl += 1;
        }
        let sl = q_strlen_ptr(src);
        if dl == size {
            return dl + sl;
        }
        let avail = size - 1 - dl;
        let n = sl.min(avail);
        for i in 0..n {
            *dst.add(dl + i) = *src.add(i);
        }
        *dst.add(dl + n) = 0;
        dl + sl
    }
}

// ------------------------------------------------------- Q_strchr family

/// C (libc / `XASH_SKIPCRTLIB`): index of first `c` in the C string,
/// `Some(len)` for `c == 0` (the terminator position), else `None`.
/// NOTE deviation: the `XASH_FASTSTR`/inline variant in
/// `crtlib_inline.h` starts checking at `s[1]`, so it can never match
/// `s[0]` (and never matches `'\0'`); that off-by-one bug is not
/// reproduced.
pub fn q_strchr(s: &[u8], c: u8) -> Option<usize> {
    let body = cstr(s);
    if c == 0 {
        return Some(body.len());
    }
    body.iter().position(|&b| b == c)
}

/// C (libc): index of last `c`; `Some(len)` for `c == 0`.
pub fn q_strrchr(s: &[u8], c: u8) -> Option<usize> {
    let body = cstr(s);
    if c == 0 {
        return Some(body.len());
    }
    body.iter().rposition(|&b| b == c)
}

/// SAFETY: `s` null or readable NUL-terminated. Returns pointer to the
/// match (incl. the terminator for `c == 0`) or null.
pub unsafe fn q_strchr_ptr(s: *const u8, c: u8) -> *const u8 {
    if s.is_null() {
        return std::ptr::null();
    }
    unsafe {
        let mut i = 0usize;
        loop {
            let b = *s.add(i);
            if b == c {
                return s.add(i);
            }
            if b == 0 {
                return std::ptr::null();
            }
            i += 1;
        }
    }
}

/// SAFETY: `s` null or readable NUL-terminated.
pub unsafe fn q_strrchr_ptr(s: *const u8, c: u8) -> *const u8 {
    if s.is_null() {
        return std::ptr::null();
    }
    unsafe {
        let len = q_strlen_ptr(s);
        if c == 0 {
            return s.add(len);
        }
        let mut i = len;
        while i > 0 {
            i -= 1;
            if *s.add(i) == c {
                return s.add(i);
            }
        }
        std::ptr::null()
    }
}

// ---------------------------------------------------- comparison family

fn cmp_slice(a: &[u8], b: &[u8], limit: usize, icase: bool) -> i32 {
    let mut i = 0usize;
    loop {
        if i >= limit {
            return 0;
        }
        let c1 = getb(a, i);
        let c2 = getb(b, i);
        let (x, y) = if icase {
            (q_toupper(c1), q_toupper(c2))
        } else {
            (c1, c2)
        };
        if x != y {
            return if x < y { -1 } else { 1 };
        }
        if c1 == 0 {
            return 0;
        }
        i += 1;
    }
}

/// C: `Q_strcmp` — `-1`/`0`/`1` (inline variant; libc returns the byte
/// difference, the sign is identical).
pub fn q_strcmp(a: &[u8], b: &[u8]) -> i32 {
    cmp_slice(a, b, usize::MAX, false)
}

/// C: `Q_strcmp` NULL rules: both null → 0, `a` null → -1, `b` null → 1.
pub fn q_strcmp_opt(a: Option<&[u8]>, b: Option<&[u8]>) -> i32 {
    match (a, b) {
        (None, None) => 0,
        (None, Some(_)) => -1,
        (Some(_), None) => 1,
        (Some(x), Some(y)) => q_strcmp(x, y),
    }
}

/// C: `Q_stricmp` — case-insensitive (ASCII `a-z` folded up), `-1/0/1`.
pub fn q_stricmp(a: &[u8], b: &[u8]) -> i32 {
    cmp_slice(a, b, usize::MAX, true)
}

/// NULL rules as `q_strcmp_opt`.
pub fn q_stricmp_opt(a: Option<&[u8]>, b: Option<&[u8]>) -> i32 {
    match (a, b) {
        (None, None) => 0,
        (None, Some(_)) => -1,
        (Some(_), None) => 1,
        (Some(x), Some(y)) => q_stricmp(x, y),
    }
}

/// C: `Q_strncmp(a, b, n)`. Quirks kept: `n == 0` always returns 0;
/// `n < 0` never trips the C `!n--` test, so it compares until NUL or
/// a difference (i.e. like `q_strcmp`).
pub fn q_strncmp(a: &[u8], b: &[u8], n: i32) -> i32 {
    if n == 0 {
        return 0;
    }
    let limit = if n < 0 { usize::MAX } else { n as usize };
    cmp_slice(a, b, limit, false)
}

/// NULL rules as `q_strcmp_opt`.
pub fn q_strncmp_opt(a: Option<&[u8]>, b: Option<&[u8]>, n: i32) -> i32 {
    match (a, b) {
        (None, None) => 0,
        (None, Some(_)) => -1,
        (Some(_), None) => 1,
        (Some(x), Some(y)) => q_strncmp(x, y, n),
    }
}

/// C: `Q_strnicmp(a, b, n)` — `q_strncmp` case-insensitive.
pub fn q_strnicmp(a: &[u8], b: &[u8], n: i32) -> i32 {
    if n == 0 {
        return 0;
    }
    let limit = if n < 0 { usize::MAX } else { n as usize };
    cmp_slice(a, b, limit, true)
}

/// NULL rules as `q_strcmp_opt`.
pub fn q_strnicmp_opt(a: Option<&[u8]>, b: Option<&[u8]>, n: i32) -> i32 {
    match (a, b) {
        (None, None) => 0,
        (None, Some(_)) => -1,
        (Some(_), None) => 1,
        (Some(x), Some(y)) => q_strnicmp(x, y, n),
    }
}

unsafe fn ptr_get(p: *const u8, i: usize) -> u8 {
    unsafe { *p.add(i) }
}

unsafe fn cmp_ptr(a: *const u8, b: *const u8, limit: usize, icase: bool) -> i32 {
    let mut i = 0usize;
    loop {
        if i >= limit {
            return 0;
        }
        let c1 = unsafe { ptr_get(a, i) };
        let c2 = unsafe { ptr_get(b, i) };
        let (x, y) = if icase {
            (q_toupper(c1), q_toupper(c2))
        } else {
            (c1, c2)
        };
        if x != y {
            return if x < y { -1 } else { 1 };
        }
        if c1 == 0 {
            return 0;
        }
        i += 1;
    }
}

/// SAFETY: `a`/`b` null or readable NUL-terminated strings. NULL rules
/// as `q_strcmp_opt`.
pub unsafe fn q_strcmp_ptr(a: *const u8, b: *const u8) -> i32 {
    match (a.is_null(), b.is_null()) {
        (true, true) => 0,
        (true, false) => -1,
        (false, true) => 1,
        (false, false) => unsafe { cmp_ptr(a, b, usize::MAX, false) },
    }
}

/// SAFETY: as `q_strcmp_ptr`.
pub unsafe fn q_stricmp_ptr(a: *const u8, b: *const u8) -> i32 {
    match (a.is_null(), b.is_null()) {
        (true, true) => 0,
        (true, false) => -1,
        (false, true) => 1,
        (false, false) => unsafe { cmp_ptr(a, b, usize::MAX, true) },
    }
}

/// SAFETY: as `q_strcmp_ptr` (strings readable for `n` bytes / to NUL).
pub unsafe fn q_strncmp_ptr(a: *const u8, b: *const u8, n: i32) -> i32 {
    match (a.is_null(), b.is_null()) {
        (true, true) => 0,
        (true, false) => -1,
        (false, true) => 1,
        (false, false) => {
            if n == 0 {
                0
            } else {
                let limit = if n < 0 { usize::MAX } else { n as usize };
                unsafe { cmp_ptr(a, b, limit, false) }
            }
        }
    }
}

/// SAFETY: as `q_strncmp_ptr`.
pub unsafe fn q_strnicmp_ptr(a: *const u8, b: *const u8, n: i32) -> i32 {
    match (a.is_null(), b.is_null()) {
        (true, true) => 0,
        (true, false) => -1,
        (false, true) => 1,
        (false, false) => {
            if n == 0 {
                0
            } else {
                let limit = if n < 0 { usize::MAX } else { n as usize };
                unsafe { cmp_ptr(a, b, limit, true) }
            }
        }
    }
}

// ------------------------------------------------------------- Q_isdigit

/// C: `Q_isdigit` — true iff non-empty C string of ASCII digits only
/// (`"123\0abc"` is true: the walk stops at the NUL).
pub fn q_isdigit(s: &[u8]) -> bool {
    let body = cstr(s);
    !body.is_empty() && body.iter().all(|b| b.is_ascii_digit())
}

/// C: `Q_isdigit(NULL) == false`.
pub fn q_isdigit_opt(s: Option<&[u8]>) -> bool {
    s.map_or(false, q_isdigit)
}

// ------------------------------------------------- Q_atoi / Q_atof / atov

/// C: `Q_atoi` — skips leading `' '` only (no tabs/`+`), optional `-`,
/// then `0x`/`0X` hex, or `'c` char literal, or decimal digits until
/// the first non-digit. Overflow wraps (C signed overflow is UB; the
/// wrapping here matches the compiled-machine behaviour).
pub fn q_atoi(s: &[u8]) -> i32 {
    let mut i = 0usize;
    while getb(s, i) == b' ' {
        i += 1;
    }
    let mut sign: i32 = 1;
    if getb(s, i) == b'-' {
        sign = -1;
        i += 1;
    }
    if getb(s, i) == b'0' && (getb(s, i + 1) == b'x' || getb(s, i + 1) == b'X') {
        i += 2;
        let mut val: i32 = 0;
        loop {
            let c = getb(s, i);
            i += 1;
            if (b'0'..=b'9').contains(&c) {
                val = val.wrapping_shl(4).wrapping_add(c as i32 - b'0' as i32);
            } else if (b'a'..=b'f').contains(&c) {
                val = val.wrapping_shl(4).wrapping_add(c as i32 - b'a' as i32 + 10);
            } else if (b'A'..=b'F').contains(&c) {
                val = val.wrapping_shl(4).wrapping_add(c as i32 - b'A' as i32 + 10);
            } else {
                return val.wrapping_mul(sign);
            }
        }
    }
    if getb(s, i) == b'\'' {
        // C: `sign * str[1]` — `char` is signed, so the byte is
        // sign-extended via `i8` (e.g. `'\xff` parses as -1).
        return sign.wrapping_mul(getb(s, i + 1) as i8 as i32);
    }
    let mut val: i32 = 0;
    loop {
        let c = getb(s, i);
        i += 1;
        if !(b'0'..=b'9').contains(&c) {
            return val.wrapping_mul(sign);
        }
        val = val.wrapping_mul(10).wrapping_add(c as i32 - b'0' as i32);
    }
}

/// C: `Q_atoi(NULL) == 0`.
pub fn q_atoi_opt(s: Option<&[u8]>) -> i32 {
    s.map_or(0, q_atoi)
}

/// `&str` convenience for `q_atoi`.
pub fn q_atoi_str(s: &str) -> i32 {
    q_atoi(s.as_bytes())
}

/// C: `Q_atof` — same front-end as `q_atoi` (spaces, `-`, hex, char
/// literal), then a manual decimal parse in `double`. Faithful quirks:
/// no exponent (`"1e5"` → 1.0), every further `.` *overwrites* the
/// recorded decimal position (`"1.2.3"` → 12.3). Result is the C
/// `float` return value of the `double` computation.
pub fn q_atof(s: &[u8]) -> f32 {
    let mut i = 0usize;
    while getb(s, i) == b' ' {
        i += 1;
    }
    let mut sign: f64 = 1.0;
    if getb(s, i) == b'-' {
        sign = -1.0;
        i += 1;
    }
    if getb(s, i) == b'0' && (getb(s, i + 1) == b'x' || getb(s, i + 1) == b'X') {
        i += 2;
        let mut val: f64 = 0.0;
        loop {
            let c = getb(s, i);
            i += 1;
            if (b'0'..=b'9').contains(&c) {
                val = val * 16.0 + (c - b'0') as f64;
            } else if (b'a'..=b'f').contains(&c) {
                val = val * 16.0 + (c - b'a' + 10) as f64;
            } else if (b'A'..=b'F').contains(&c) {
                val = val * 16.0 + (c - b'A' + 10) as f64;
            } else {
                return (val * sign) as f32;
            }
        }
    }
    if getb(s, i) == b'\'' {
        return (sign as i32 * getb(s, i + 1) as i8 as i32) as f32;
    }
    let mut val: f64 = 0.0;
    let mut decimal: i64 = -1;
    let mut total: i64 = 0;
    loop {
        let c = getb(s, i);
        i += 1;
        if c == b'.' {
            decimal = total;
            continue;
        }
        if !(b'0'..=b'9').contains(&c) {
            break;
        }
        val = val * 10.0 + (c - b'0') as f64;
        total += 1;
    }
    if decimal == -1 {
        return (val * sign) as f32;
    }
    while total > decimal {
        val /= 10.0;
        total -= 1;
    }
    (val * sign) as f32
}

/// C: `Q_atof(NULL) == 0.0`.
pub fn q_atof_opt(s: Option<&[u8]>) -> f32 {
    s.map_or(0.0, q_atof)
}

/// `&str` convenience for `q_atof`.
pub fn q_atof_str(s: &str) -> f32 {
    q_atof(s.as_bytes())
}

/// C: `Q_atov(vec, str, siz)` — zero `vec`, then parse up to `siz`
/// space-separated floats with `Q_atof`. Faithful details: the input
/// is first truncated to a 256-byte `string` buffer (255 chars), and
/// the C cursor walk is reproduced literally — so `"1  2"` with
/// `siz = 3` yields `[1, 2, 2]` (the second space makes the next
/// token run from the space again and re-read `2`).
pub fn q_atov(vec: &mut [f32], s: &[u8]) {
    for v in vec.iter_mut() {
        *v = 0.0;
    }
    let buflen = cstr_len(s).min(MAX_STRING - 1);
    let buf = &s[..buflen];
    let mut pstr = 0usize;
    let mut pfront = 0usize;
    for slot in vec.iter_mut() {
        let from = pfront.min(buf.len());
        *slot = q_atof(&buf[from..]);
        while getb(buf, pstr) != 0 && getb(buf, pstr) != b' ' {
            pstr += 1;
        }
        if getb(buf, pstr) == 0 {
            break;
        }
        pstr += 1;
        pfront = pstr;
    }
}

/// Allocating convenience for `q_atov`: `siz` zeroed slots.
pub fn q_atov_vec(s: &[u8], siz: usize) -> Vec<f32> {
    let mut v = vec![0.0f32; siz];
    q_atov(&mut v, s);
    v
}

// --------------------------------------------------------- _copystring

/// Safe twin of C `_copystring(mempool, s, ...)`: owned copy of the
/// C string (bytes before the first NUL, no trailing NUL in the Vec).
pub fn q_copystring(s: &[u8]) -> Vec<u8> {
    cstr(s).to_vec()
}

/// C: `_copystring(..., NULL, ...) == NULL`.
pub fn q_copystring_opt(s: Option<&[u8]>) -> Option<Vec<u8>> {
    s.map(q_copystring)
}

/// C macro `copystring(s)` (= `_copystring(host.mempool, s, ...)`);
/// the mempool allocation is replaced by an owned `String`.
pub fn copystring(s: Option<&str>) -> Option<String> {
    s.map(|t| String::from_utf8_lossy(&q_copystring(t.as_bytes())).into_owned())
}

/// C `_copystring`: `NULL` in → `NULL` out; otherwise a NUL-terminated
/// copy of `s` (C allocates `Q_strlen(s)+1` bytes via zone `_Mem_Alloc`
/// and `Q_strcpy`s into it).
///
/// Ownership contract (port adaptation, documented): this batch has no
/// zone/`_Mem_Alloc` seam, so the copy is a leaked `Box<[u8]>`
/// (`Box::leak`) — allocation-equivalent to the C mempool contract as
/// observed by callers: the returned pointer is valid for the process
/// lifetime, is writable for `strlen(s)+1` bytes, and must NOT be freed
/// by the caller (no `free`/`Mem_Free`/drop; in C the pool reclaims it,
/// here it is intentionally leaked, never reclaimed). `mempool`,
/// `filename` and `fileline` are accepted for signature compatibility
/// and otherwise ignored (no pool selection / zone accounting), so
/// `mempool` may be null (C: null pool fell back to `host.mempool`).
///
/// SAFETY: `s` must be null or point to a readable NUL-terminated
/// buffer. The returned pointer (when non-null) follows the ownership
/// contract above.
pub unsafe fn _copystring_ptr(
    mempool: *mut u8,
    s: *const u8,
    filename: &str,
    fileline: i32,
) -> *mut u8 {
    let _ = (mempool, filename, fileline);
    if s.is_null() {
        return std::ptr::null_mut();
    }
    let len = unsafe { q_strlen_ptr(s) };
    let mut buf = Vec::with_capacity(len + 1);
    buf.extend_from_slice(unsafe { std::slice::from_raw_parts(s, len) });
    buf.push(0);
    Box::leak(buf.into_boxed_slice()).as_mut_ptr()
}

// ---------------------------------------------- Q_stricmpext (wildcards)

fn stricmpext_inner(pat: &[u8], mut p: usize, txt: &[u8], mut t: usize) -> bool {
    loop {
        let c = getb(pat, p);
        p += 1;
        if c == 0 {
            return true;
        }
        match c {
            b'?' => {
                let tc = getb(txt, t);
                t += 1;
                if tc == 0 {
                    return false;
                }
            }
            b'\\' => {
                let pc = getb(pat, p);
                p += 1;
                let tc = getb(txt, t);
                t += 1;
                if q_tolower(pc) != q_tolower(tc) {
                    return false;
                }
            }
            b'*' => return starcmp_inner(pat, p, txt, t),
            _ => {
                let tc = getb(txt, t);
                t += 1;
                if q_tolower(c) != q_tolower(tc) {
                    return false;
                }
            }
        }
    }
}

fn starcmp_inner(pat: &[u8], mut p: usize, txt: &[u8], mut t: usize) -> bool {
    // C: while((c = *p++) == '?' || c == '*') { if(c=='?' && *t++=='\0') return false; }
    let mut c: u8;
    loop {
        c = getb(pat, p);
        p += 1;
        if c == b'?' || c == b'*' {
            if c == b'?' {
                let tc = getb(txt, t);
                t += 1;
                if tc == 0 {
                    return false;
                }
            }
            continue;
        }
        break;
    }
    if c == 0 {
        return true;
    }
    // C: for(c1 = (c == '\\' ? *p : c); ; ) — `*p` is read, not consumed.
    let c1 = if c == b'\\' { getb(pat, p) } else { c };
    loop {
        if q_tolower(getb(txt, t)) == c1 && stricmpext_inner(pat, p - 1, txt, t) {
            return true;
        }
        let tc = getb(txt, t);
        t += 1;
        if tc == 0 {
            return false;
        }
    }
}

/// C `static Q_starcmp(pattern, text)` — the `*` tail matcher, exposed
/// (it is file-static in C). Note its faithful quirk: the candidate
/// byte is compared as `Q_tolower(*t) == c1` with `c1` *not* lowered,
/// so an uppercase letter right after `*` (e.g. pattern `"*B"`) never
/// matches a lowercase text char.
pub fn q_starcmp(pattern: &[u8], text: &[u8]) -> bool {
    starcmp_inner(pattern, 0, text, 0)
}

/// C: `Q_stricmpext(pattern, text)` — case-insensitive wildcard match:
/// `?` = any single char, `*` = any run (via `q_starcmp`), `\x` =
/// literal `x`. Faithful quirk: returns `true` when the *pattern* is
/// exhausted even if text remains (`"abc"` matches `"abcd"`).
pub fn q_stricmpext(pattern: &[u8], text: &[u8]) -> bool {
    stricmpext_inner(pattern, 0, text, 0)
}

/// `&str` convenience for `q_stricmpext`.
pub fn q_stricmpext_str(pattern: &str, text: &str) -> bool {
    q_stricmpext(pattern.as_bytes(), text.as_bytes())
}

// ------------------------------------------------------- Q_strstr family

/// C: `Q_strstr` — index of first occurrence of `needle`'s C string in
/// `haystack`'s C string. Faithful quirk: an *empty* needle never
/// matches (the C loop reaches the haystack NUL first and returns
/// NULL), unlike libc `strstr`.
pub fn q_strstr(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    let hay = cstr(haystack);
    let nee = cstr(needle);
    if nee.is_empty() {
        return None;
    }
    let c = nee[0];
    let mut i = 0usize;
    loop {
        while i < hay.len() && hay[i] != c {
            i += 1;
        }
        if i >= hay.len() {
            return None;
        }
        if q_strncmp(&hay[i..], nee, nee.len() as i32) == 0 {
            return Some(i);
        }
        i += 1;
    }
}

/// C: `Q_stristr` — case-insensitive `q_strstr` (same empty-needle quirk).
pub fn q_stristr(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    let hay = cstr(haystack);
    let nee = cstr(needle);
    if nee.is_empty() {
        return None;
    }
    let c = q_tolower(nee[0]);
    let mut i = 0usize;
    loop {
        while i < hay.len() && q_tolower(hay[i]) != c {
            i += 1;
        }
        if i >= hay.len() {
            return None;
        }
        if q_strnicmp(&hay[i..], nee, nee.len() as i32) == 0 {
            return Some(i);
        }
        i += 1;
    }
}

/// SAFETY: null or readable NUL-terminated strings (null → null, as C).
/// Keeps the empty-needle quirk of `q_strstr`.
pub unsafe fn q_strstr_ptr(string: *const u8, string2: *const u8) -> *const u8 {
    if string.is_null() || string2.is_null() {
        return std::ptr::null();
    }
    unsafe {
        let c = *string2;
        let len = q_strlen_ptr(string2);
        let mut s = string;
        loop {
            while *s != 0 && *s != c {
                s = s.add(1);
            }
            if *s == 0 {
                return std::ptr::null();
            }
            if q_strncmp_ptr(s, string2, len as i32) == 0 {
                return s;
            }
            s = s.add(1);
        }
    }
}

/// SAFETY: as `q_strstr_ptr`.
pub unsafe fn q_stristr_ptr(string: *const u8, string2: *const u8) -> *const u8 {
    if string.is_null() || string2.is_null() {
        return std::ptr::null();
    }
    unsafe {
        let c = q_tolower(*string2);
        let len = q_strlen_ptr(string2);
        let mut s = string;
        loop {
            while *s != 0 && q_tolower(*s) != c {
                s = s.add(1);
            }
            if *s == 0 {
                return std::ptr::null();
            }
            if q_strnicmp_ptr(s, string2, len as i32) == 0 {
                return s;
            }
            s = s.add(1);
        }
    }
}

// ------------------------------------------------- Q_timestamp (pure part)

/// Broken-down local time for `q_timestamp_with` (C `struct tm` fields
/// actually used by the `strftime` formats; `month` is 1-12).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeParts {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// Pure core of C `Q_timestamp`: `strftime` formats
/// `"%b%d %Y [%H:%M.%S]"`, `"%b%d %Y"`, `"%H:%M.%S"`, `"%H:%M"`, `"%Y"`,
/// `"%b%Y-%d_%H.%M.%S"` over a caller-supplied broken-down time.
/// English month abbreviations (C `strftime` is locale-dependent).
/// Unknown `format` (or month outside 1-12 when needed) → `None`,
/// mirroring C returning NULL.
pub fn q_timestamp_with(format: i32, tm: &TimeParts) -> Option<String> {
    let mon = |tm: &TimeParts| -> Option<&'static str> {
        if (1..=12).contains(&tm.month) {
            Some(MONTHS[(tm.month - 1) as usize])
        } else {
            None
        }
    };
    match format {
        TIME_FULL => Some(format!(
            "{}{:02} {} [{:02}:{:02}.{:02}]",
            mon(tm)?, tm.day, tm.year, tm.hour, tm.minute, tm.second
        )),
        TIME_DATE_ONLY => Some(format!("{}{:02} {}", mon(tm)?, tm.day, tm.year)),
        TIME_TIME_ONLY => Some(format!("{:02}:{:02}.{:02}", tm.hour, tm.minute, tm.second)),
        TIME_NO_SECONDS => Some(format!("{:02}:{:02}", tm.hour, tm.minute)),
        TIME_YEAR_ONLY => Some(format!("{:04}", tm.year)),
        TIME_FILENAME => Some(format!(
            "{}{:04}-{:02}_{:02}.{:02}.{:02}",
            mon(tm)?, tm.year, tm.day, tm.hour, tm.minute, tm.second
        )),
        _ => None,
    }
}

/// C `struct tm` layout as written by libc `localtime` (glibc: the
/// nine `int` fields plus `tm_gmtoff`/`tm_zone`; the extra fields are
/// never read here — `strftime` consumes the pointer itself).
#[repr(C)]
struct CTm {
    tm_sec: std::ffi::c_int,
    tm_min: std::ffi::c_int,
    tm_hour: std::ffi::c_int,
    tm_mday: std::ffi::c_int,
    tm_mon: std::ffi::c_int,
    tm_year: std::ffi::c_int,
    tm_wday: std::ffi::c_int,
    tm_yday: std::ffi::c_int,
    tm_isdst: std::ffi::c_int,
    tm_gmtoff: std::ffi::c_long,
    tm_zone: *const std::ffi::c_char,
}

// libc FFI (no crates): exactly the calls C `Q_timestamp` makes.
// `time_t`/`size_t` on LP64 Linux are `c_long`/`usize`.
extern "C" {
    fn time(timer: *mut std::ffi::c_long) -> std::ffi::c_long;
    fn localtime(timep: *const std::ffi::c_long) -> *mut CTm;
    fn strftime(
        s: *mut std::ffi::c_char,
        max: usize,
        format: *const std::ffi::c_char,
        tm: *const CTm,
    ) -> usize;
}

/// C `Q_timestamp(format)`: current local time via libc
/// `time()`/`localtime()`/`strftime` with the same format strings as
/// crtlib.c (`"%b%d %Y [%H:%M.%S]"`, `"%b%d %Y"`, `"%H:%M.%S"`,
/// `"%H:%M"`, `"%Y"`, `"%b%Y-%d_%H.%M.%S"`), into a 256-byte buffer
/// (C `string timestring`). Month names are therefore libc/locale
/// formatted exactly as in C (unlike the English-fixed
/// `q_timestamp_with` core). Returns `None` for an unknown `format`
/// (C `default: return NULL`), or if `localtime` fails / `strftime`
/// writes nothing (C ignores the `strftime` return; the shortest real
/// output here is 4 bytes, so 0 cannot occur for a sane libc).
pub fn q_timestamp(format: i32) -> Option<String> {
    let fmt: &[u8] = match format {
        TIME_FULL => b"%b%d %Y [%H:%M.%S]\0",
        TIME_DATE_ONLY => b"%b%d %Y\0",
        TIME_TIME_ONLY => b"%H:%M.%S\0",
        TIME_NO_SECONDS => b"%H:%M\0",
        TIME_YEAR_ONLY => b"%Y\0",
        TIME_FILENAME => b"%b%Y-%d_%H.%M.%S\0",
        _ => return None,
    };
    let mut buf = [0u8; MAX_STRING]; // C `string` (256) incl. NUL
    unsafe {
        let now = time(std::ptr::null_mut());
        let tm = localtime(&now);
        if tm.is_null() {
            return None;
        }
        let n = strftime(
            buf.as_mut_ptr() as *mut std::ffi::c_char,
            buf.len(),
            fmt.as_ptr() as *const std::ffi::c_char,
            tm,
        );
        if n == 0 {
            return None;
        }
        Some(String::from_utf8_lossy(&buf[..n]).into_owned())
    }
}

// ------------------------------------------- Q_snprintf / va (formatting)
//
// There is no C varargs/`va_list` in Rust: the `*_ptr` twins take an
// already formatted NUL-terminated string and reproduce only the
// *wrapper* logic of C `Q_vsnprintf`; the safe twins take
// `core::fmt::Arguments` (Rust formatting, NOT C `%`-specifiers).

/// C `Q_vsnprintf` wrapper logic over an already-formatted string:
/// if it fits (`len < dst.len()`), copies it + NUL and returns its
/// length; else copies `dst.len()-1` bytes, NUL-terminates at
/// `dst.len()-1` and returns -1. Empty `dst` returns -1 without
/// writing (C would write `buffer[-1]`, UB).
pub fn q_vsnprintf(dst: &mut [u8], formatted: &str) -> i32 {
    if dst.is_empty() {
        return -1;
    }
    let bytes = formatted.as_bytes();
    if bytes.len() >= dst.len() {
        let keep = dst.len() - 1;
        dst[..keep].copy_from_slice(&bytes[..keep]);
        dst[keep] = 0;
        -1
    } else {
        dst[..bytes.len()].copy_from_slice(bytes);
        dst[bytes.len()] = 0;
        bytes.len() as i32
    }
}

/// C `Q_snprintf` — `q_vsnprintf` bounded by `dst.len()`.
pub fn q_snprintf(dst: &mut [u8], args: std::fmt::Arguments<'_>) -> i32 {
    let formatted = format!("{}", args);
    q_vsnprintf(dst, &formatted)
}

/// C `Q_sprintf` — in C the bound is a hard-coded 99999 regardless of
/// the real buffer; the safe twin bounds by `dst.len()` instead
/// (no overflow). Macro `Q_vsprintf` is the same call.
pub fn q_sprintf(dst: &mut [u8], args: std::fmt::Arguments<'_>) -> i32 {
    q_snprintf(dst, args)
}

/// C macro `Q_vsprintf(buffer, format, args)` → `Q_vsnprintf(..., 99999, ...)`.
pub fn q_vsprintf(dst: &mut [u8], args: std::fmt::Arguments<'_>) -> i32 {
    q_sprintf(dst, args)
}

/// SAFETY: `buffer` writable for `buffersize` bytes, `formatted` a
/// readable NUL-terminated string; both non-null, `buffersize > 0`
/// (0/null deviate from C's UB `buffer[-1]` write by returning -1).
pub unsafe fn q_vsnprintf_ptr(buffer: *mut u8, buffersize: usize, formatted: *const u8) -> i32 {
    if buffer.is_null() || formatted.is_null() || buffersize == 0 {
        return -1;
    }
    unsafe {
        let mut result = 0usize;
        loop {
            let c = *formatted.add(result);
            if c == 0 {
                break;
            }
            if result < buffersize - 1 {
                *buffer.add(result) = c;
            }
            result += 1;
        }
        if result >= buffersize {
            *buffer.add(buffersize - 1) = 0;
            -1
        } else {
            *buffer.add(result) = 0;
            result as i32
        }
    }
}

/// SAFETY: as `q_vsnprintf_ptr` (`Q_snprintf` differs only in varargs).
pub unsafe fn q_snprintf_ptr(buffer: *mut u8, buffersize: usize, formatted: *const u8) -> i32 {
    unsafe { q_vsnprintf_ptr(buffer, buffersize, formatted) }
}

/// SAFETY: `buffer` must have room for the formatted string + NUL,
/// up to the C hard-coded 99999 bound (`Q_sprintf` semantics).
pub unsafe fn q_sprintf_ptr(buffer: *mut u8, formatted: *const u8) -> i32 {
    unsafe { q_vsnprintf_ptr(buffer, 99999, formatted) }
}

/// C: `va(format, ...)` — formats into a rotating ring of 256 static
/// 1024-byte buffers. Rust twin formats into an owned `String`
/// (no ring/reuse hazard) and keeps C's 1023-byte truncation.
pub fn va(args: std::fmt::Arguments<'_>) -> String {
    let mut s = format!("{}", args);
    if s.len() > 1023 {
        let mut end = 1023;
        while end > 0 && !s.is_char_boundary(end) {
            end -= 1;
        }
        s.truncate(end);
    }
    s
}

// -------------------------------------------------------- Q_pretifymem

/// C: `Q_pretifymem(value, digits)` — human-readable size with `,` as
/// thousands separator and a ` Kb`/` Mb`/` bytes` suffix. Faithful
/// algorithm, including: strict `>` thresholds (1024 → "1,024 bytes",
/// 1 MiB → "1,024 Kb"), digits clamped to ≥ 0, the integral shortcut
/// `|value - (int)value| < 0.00001` printing as integer, and the C
/// comma walk (the leading `-` of negatives counts as a digit
/// position, producing e.g. `-,123 bytes`). The rotating 8×32
/// static buffers of C are
/// replaced by the returned owned `String`. Rust `as i32` saturates
/// where C's `(int)` cast overflows (UB there); `{:.*}` rounding is
/// Rust's, C's is printf's — ties may differ by one last digit.
pub fn q_pretifymem(value_in: f32, digitsafterdecimal: i32) -> String {
    let onekb: f32 = 1024.0;
    let onemb: f32 = onekb * onekb;
    let mut value = value_in;
    let suffix: &str;
    if value > onemb {
        value /= onemb;
        suffix = " Mb";
    } else if value > onekb {
        value /= onekb;
        suffix = " Kb";
    } else {
        suffix = " bytes";
    }
    let digits = digitsafterdecimal.max(0);
    let val: String = if (value - (value as i32) as f32).abs() < 0.00001 {
        format!("{}{}", value as i32, suffix)
    } else {
        format!("{:.prec$}{}", value, suffix, prec = digits as usize)
    };
    // C: dot = strstr(val, ".") or strstr(val, " "); pos = dot-val-3.
    let bytes = val.as_bytes();
    let dot = bytes
        .iter()
        .position(|&b| b == b'.')
        .or_else(|| bytes.iter().position(|&b| b == b' '));
    // The suffix always contains a space, so `dot` exists in practice.
    let dot_pos = dot.unwrap_or(bytes.len()) as i32;
    let mut pos: i32 = dot_pos - 3;
    let mut out = String::new();
    for &b in bytes {
        if pos >= 0 && pos % 3 == 0 && !out.is_empty() {
            out.push(',');
        }
        pos -= 1;
        out.push(b as char);
    }
    out
}

/// C macro: `Q_memprint(val)` → `Q_pretifymem(val, 2)`.
pub fn q_memprint(value: f32) -> String {
    q_pretifymem(value, 2)
}

// ------------------------------------------------------------ mem family

/// C macro `Q_memcpy` = libc `memcpy` (safe twin): copies
/// `min(dst.len(), src.len())` bytes; C's `count` must fit both.
pub fn q_memcpy(dst: &mut [u8], src: &[u8]) {
    let n = dst.len().min(src.len());
    dst[..n].copy_from_slice(&src[..n]);
}

/// C macro `Q_memmove` = libc `memmove` (safe twin). Overlapping
/// copies need `q_memmove_within` (borrow rules forbid aliasing here;
/// the pointer twin handles overlap).
pub fn q_memmove(dst: &mut [u8], src: &[u8]) {
    q_memcpy(dst, src);
}

/// Overlapping in-buffer move, C `memmove(buf+dst, buf+src, count)`.
/// Out-of-bounds requests are a no-op (C: UB).
pub fn q_memmove_within(buf: &mut [u8], dst_off: usize, src_off: usize, count: usize) {
    let ok = src_off
        .checked_add(count)
        .map_or(false, |e| e <= buf.len())
        && dst_off
            .checked_add(count)
            .map_or(false, |e| e <= buf.len());
    if ok && count > 0 {
        buf.copy_within(src_off..src_off + count, dst_off);
    }
}

/// C macro `Q_memset` = libc `memset` (safe twin): fills all of `dst`.
pub fn q_memset(dst: &mut [u8], set: u8) {
    dst.fill(set);
}

/// C macro `Q_memcmp` = libc `memcmp` (safe twin): difference
/// `(a[i] as i32) - (b[i] as i32)` of the first differing byte within
/// `count`, else 0. `count` is clamped to both lengths (C reads raw
/// memory; a slice has no bytes past its end).
pub fn q_memcmp_n(a: &[u8], b: &[u8], count: usize) -> i32 {
    let n = count.min(a.len()).min(b.len());
    for i in 0..n {
        if a[i] != b[i] {
            return a[i] as i32 - b[i] as i32;
        }
    }
    0
}

/// `q_memcmp_n` with `count = min(len)` (whole-slice prefix compare).
pub fn q_memcmp(a: &[u8], b: &[u8]) -> i32 {
    q_memcmp_n(a, b, a.len().min(b.len()))
}

/// SAFETY: `dest` writable for `count` bytes, `src` readable for
/// `count` bytes, non-overlapping; both valid for the call.
/// C `_Q_memcpy`: `src == NULL || count == 0` returns silently;
/// `dest == NULL` calls `Sys_Error` — here a panic with the same
/// message text.
pub unsafe fn q_memcpy_ptr(
    dest: *mut u8,
    src: *const u8,
    count: usize,
    filename: &str,
    fileline: i32,
) {
    if src.is_null() || count == 0 {
        return;
    }
    if dest.is_null() {
        panic!("memcpy: dest == NULL (called at {}:{})\n", filename, fileline);
    }
    for i in 0..count {
        unsafe { *dest.add(i) = *src.add(i) };
    }
}

/// SAFETY: `dest` writable for `count` bytes. C `_Q_memset`:
/// `dest == NULL` is an error even for `count == 0` (panic here,
/// same message as C); `set` is truncated to a byte like `memset`.
pub unsafe fn q_memset_ptr(dest: *mut u8, set: i32, count: usize, filename: &str, fileline: i32) {
    if dest.is_null() {
        panic!("memset: dest == NULL (called at {}:{})\n", filename, fileline);
    }
    let v = set as u8;
    for i in 0..count {
        unsafe { *dest.add(i) = v };
    }
}

/// SAFETY: both pointers readable for `count` bytes. C `_Q_memcmp`
/// error messages are kept verbatim, including the swapped labels
/// (first arg null reports "src1", second reports "src2").
pub unsafe fn q_memcmp_ptr(
    src0: *const u8,
    src1: *const u8,
    count: usize,
    filename: &str,
    fileline: i32,
) -> i32 {
    if src0.is_null() {
        panic!("memcmp: src1 == NULL (called at {}:{})\n", filename, fileline);
    }
    if src1.is_null() {
        panic!("memcmp: src2 == NULL (called at {}:{})\n", filename, fileline);
    }
    for i in 0..count {
        let (x, y) = unsafe { (*src0.add(i), *src1.add(i)) };
        if x != y {
            return x as i32 - y as i32;
        }
    }
    0
}

/// SAFETY: `dest` writable and `src` readable for `count` bytes;
/// overlap allowed (direction picked by address order, like memmove).
/// C `_Q_memmove`: `src == NULL || count == 0` returns silently;
/// `dest == NULL` panics with the C `Sys_Error` message.
pub unsafe fn q_memmove_ptr(
    dest: *mut u8,
    src: *const u8,
    count: usize,
    filename: &str,
    fileline: i32,
) {
    if src.is_null() || count == 0 {
        return;
    }
    if dest.is_null() {
        panic!("memmove: dest == NULL (called at {}:{})\n", filename, fileline);
    }
    if (dest as usize) < (src as usize) {
        for i in 0..count {
            unsafe { *dest.add(i) = *src.add(i) };
        }
    } else {
        for i in (0..count).rev() {
            unsafe { *dest.add(i) = *src.add(i) };
        }
    }
}

// Convenience re-exports of signum feel: keeps `Ordering` referenced in
// doc-adjacent helpers if downstream code wants it via this crate.
#[doc(hidden)]
pub fn cmp_ord(a: &[u8], b: &[u8]) -> Ordering {
    match q_strcmp(a, b) {
        -1 => Ordering::Less,
        1 => Ordering::Greater,
        _ => Ordering::Equal,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ----- case / strlen / isdigit -----
    #[test]
    fn case_and_strlen() {
        assert_eq!(q_toupper(b'a'), b'A');
        assert_eq!(q_toupper(b'z'), b'Z');
        assert_eq!(q_toupper(b'A'), b'A');
        assert_eq!(q_toupper(b'0'), b'0');
        assert_eq!(q_toupper(0xE0), 0xE0); // non-ASCII: identity
        assert_eq!(q_tolower(b'Z'), b'z');
        assert_eq!(q_tolower(b'a'), b'a');
        assert_eq!(q_strlen(b"abc"), 3);
        assert_eq!(q_strlen(b"ab\0cd"), 2);
        assert_eq!(q_strlen(b""), 0);
        assert_eq!(q_strlen_opt(None), 0);
        assert_eq!(q_strupr(b"HeLLo\0x"), b"HELLO");
        assert_eq!(q_strlwr_str("HeLLo"), "hello");
        assert_eq!(q_strupr_str("HeLLo"), "HELLO");
    }

    #[test]
    fn strnupr_lwr_buf() {
        let mut out = [b'9'; 8];
        q_strnupr(b"Hello", &mut out);
        assert_eq!(&out[..6], b"HELLO\0");
        assert_eq!(out[6], b'9'); // untouched past NUL
        let mut out = [b'9'; 4];
        q_strnlwr(b"Hello", &mut out); // truncates to size-1
        assert_eq!(&out, b"hel\0");
        let mut out = [b'9'; 4];
        q_strnlwr(b"", &mut out);
        assert_eq!(out[0], 0);
        let mut out = [b'9'; 1];
        q_strnlwr(b"ABC", &mut out); // only the NUL fits
        assert_eq!(out, [0]);
        let empty: &mut [u8] = &mut [];
        q_strnupr(b"ABC", empty); // size 0: no write, no panic
        let mut out = [b'9'; 6];
        q_strnlwr(b"ab\0CD", &mut out); // stops at embedded NUL
        assert_eq!(&out[..3], b"ab\0");
    }

    #[test]
    fn isdigit_cases() {
        assert!(q_isdigit(b"123"));
        assert!(!q_isdigit(b"")); // C: empty -> false
        assert!(!q_isdigit(b"12a"));
        assert!(!q_isdigit(b" 12"));
        assert!(q_isdigit(b"123\0abc")); // stops at NUL
        assert!(!q_isdigit_opt(None));
        assert!(q_isdigit_opt(Some(b"7")));
    }

    // ----- strcpy family (safe) -----
    #[test]
    fn strcpy_family() {
        let mut dst = [0u8; 8];
        assert_eq!(q_strcpy(&mut dst, b"hi"), 2);
        assert_eq!(&dst[..3], b"hi\0");
        // safe truncation (C would overflow): dst 4, src 5
        let mut dst = [0u8; 4];
        assert_eq!(q_strcpy(&mut dst, b"hello"), 5);
        assert_eq!(&dst, b"hel\0");
        // strncpy == strlcpy: returns full src len, NUL-terminates
        let mut dst = [b'9'; 8];
        assert_eq!(q_strncpy(&mut dst, b"hi", 8), 2);
        assert_eq!(&dst[..3], b"hi\0");
        assert_eq!(dst[3], b'9');
        let mut dst = [0u8; 4];
        assert_eq!(q_strncpy(&mut dst, b"hello", 4), 5);
        assert_eq!(&dst, b"hel\0");
        let mut dst = [b'9'; 4];
        assert_eq!(q_strncpy(&mut dst, b"hello", 1), 5);
        assert_eq!(dst[0], 0);
        assert_eq!(q_strncpy(&mut dst, b"hi", 0), 0); // size 0 -> 0
    }

    #[test]
    fn strcat_family() {
        let mut dst = *b"ab\0zzzz";
        assert_eq!(q_strcat(&mut dst, b"cde"), 5);
        assert_eq!(&dst, b"abcde\0z");
        let mut dst = *b"ab\0z";
        assert_eq!(q_strcat(&mut dst, b"cde"), 5); // truncated, would-be len
        assert_eq!(&dst, b"abc\0");
        let mut dst = *b"ab\0zzzzzz";
        assert_eq!(q_strncat(&mut dst, b"cde", 6), 5);
        assert_eq!(&dst, b"abcde\0zzz");
        let mut dst = *b"ab\0zzzzzz";
        assert_eq!(q_strncat(&mut dst, b"cde", 4), 5); // window 4: 1 char fits
        assert_eq!(&dst[..4], b"abc\0");
        // dst not NUL-terminated within size: no write, size+srclen
        let mut dst = *b"abcd";
        assert_eq!(q_strncat(&mut dst, b"xy", 4), 6);
        assert_eq!(&dst, b"abcd");
        assert_eq!(q_strncat(&mut dst, b"xy", 0), 0);
        // no NUL anywhere in dst for strcat: writes nothing (documented)
        let mut dst = *b"abcd";
        assert_eq!(q_strcat(&mut dst, b"xy"), 6);
        assert_eq!(&dst, b"abcd");
    }

    #[test]
    fn chr_rchr() {
        assert_eq!(q_strchr(b"hello", b'h'), Some(0)); // inline bug NOT reproduced
        assert_eq!(q_strchr(b"hello", b'l'), Some(2));
        assert_eq!(q_strchr(b"hello", b'z'), None);
        assert_eq!(q_strchr(b"hello", 0), Some(5));
        assert_eq!(q_strchr(b"he\0llo", b'l'), None); // stops at NUL
        assert_eq!(q_strrchr(b"hello", b'l'), Some(3));
        assert_eq!(q_strrchr(b"hello", b'h'), Some(0));
        assert_eq!(q_strrchr(b"hello", 0), Some(5));
        assert_eq!(q_strrchr(b"", b'a'), None);
        assert_eq!(q_strrchr(b"", 0), Some(0));
    }

    #[test]
    fn cmp_family() {
        assert_eq!(q_strcmp(b"abc", b"abc"), 0);
        assert_eq!(q_strcmp(b"abc", b"abd"), -1);
        assert_eq!(q_strcmp(b"abd", b"abc"), 1);
        assert_eq!(q_strcmp(b"ab", b"abc"), -1); // NUL < 'c'
        assert_eq!(q_strcmp(b"", b""), 0);
        assert_eq!(q_strcmp_opt(None, None), 0);
        assert_eq!(q_strcmp_opt(None, Some(b"a")), -1);
        assert_eq!(q_strcmp_opt(Some(b"a"), None), 1);
        assert_eq!(q_stricmp(b"AbC", b"aBc"), 0);
        assert_eq!(q_stricmp(b"abc", b"ABD"), -1);
        assert_eq!(q_stricmp_opt(None, Some(b"a")), -1);
        assert_eq!(q_strncmp(b"abc", b"abd", 2), 0);
        assert_eq!(q_strncmp(b"abc", b"abd", 3), -1);
        assert_eq!(q_strncmp(b"abc", b"xyz", 0), 0); // n==0 quirk
        assert_eq!(q_strncmp(b"abc", b"abd", -1), -1); // n<0: unlimited
        assert_eq!(q_strncmp(b"abc", b"abc", 100), 0);
        assert_eq!(q_strnicmp(b"ABCd", b"abce", 3), 0);
        assert_eq!(q_strnicmp(b"ABCd", b"abce", 4), -1);
        assert_eq!(q_strncmp_opt(None, None, 5), 0);
        assert_eq!(q_strnicmp_opt(Some(b"a"), None, 5), 1);
        // embedded NUL terminates both sides
        assert_eq!(q_strcmp(b"a\0x", b"a\0y"), 0);
    }

    #[test]
    fn atoi_cases() {
        assert_eq!(q_atoi(b"123"), 123);
        assert_eq!(q_atoi(b"  -42"), -42);
        assert_eq!(q_atoi(b"\t42"), 0); // only ' ' skipped
        assert_eq!(q_atoi(b"+42"), 0); // '+' not handled
        assert_eq!(q_atoi(b"0x1F"), 31);
        assert_eq!(q_atoi(b"-0X1f"), -31);
        assert_eq!(q_atoi(b"0x"), 0);
        assert_eq!(q_atoi(b"0xg"), 0);
        assert_eq!(q_atoi(b"'a"), 97);
        assert_eq!(q_atoi(b"-'a"), -97);
        assert_eq!(q_atoi(b"'"), 0);
        assert_eq!(q_atoi(b"123abc"), 123);
        assert_eq!(q_atoi(b"abc"), 0);
        assert_eq!(q_atoi(b""), 0);
        assert_eq!(q_atoi(b"-"), 0);
        assert_eq!(q_atoi(b"  "), 0);
        assert_eq!(q_atoi_opt(None), 0);
        assert_eq!(q_atoi_str("77x"), 77);
        // signed-char char-literal: '\'' followed by byte 0xFF -> -1
        assert_eq!(q_atoi(b"'\xff"), -1);
    }

    #[test]
    fn atof_cases() {
        assert_eq!(q_atof(b"1.5"), 1.5f32);
        assert_eq!(q_atof(b"  -12.5xyz"), -12.5f32);
        assert_eq!(q_atof(b"0x1A"), 26.0f32);
        assert_eq!(q_atof(b"-0x10"), -16.0f32);
        assert_eq!(q_atof(b"'a"), 97.0f32);
        assert_eq!(q_atof(b"-'a"), -97.0f32);
        assert_eq!(q_atof(b".5"), 0.5f32);
        assert_eq!(q_atof(b"12."), 12.0f32);
        assert_eq!(q_atof(b"1e5"), 1.0f32); // no exponent in C either
        assert_eq!(q_atof(b""), 0.0f32);
        assert_eq!(q_atof(b"+5"), 0.0f32);
        assert!((q_atof(b"1.2.3") - 12.3f32).abs() < 1e-6); // 2nd '.' overwrites
        assert!((q_atof(b"0.1") - 0.1f32).abs() < 1e-7);
        assert_eq!(q_atof_opt(None), 0.0f32);
        assert_eq!(q_atof_str("3.25"), 3.25f32);
    }

    #[test]
    fn atov_cases() {
        assert_eq!(q_atov_vec(b"1 2 3", 3), vec![1.0, 2.0, 3.0]);
        assert_eq!(q_atov_vec(b"-1.5 2 0x10", 3), vec![-1.5, 2.0, 16.0]);
        assert_eq!(q_atov_vec(b"", 3), vec![0.0, 0.0, 0.0]);
        assert_eq!(q_atov_vec(b"5", 3), vec![5.0, 0.0, 0.0]);
        // faithful C cursor walk: double space re-reads the next token
        assert_eq!(q_atov_vec(b"1  2", 3), vec![1.0, 2.0, 2.0]);
        let mut v = [9.0f32; 2];
        q_atov(&mut v, b"7 8 9"); // siz limits count
        assert_eq!(v, [7.0, 8.0]);
    }

    #[test]
    fn copystring_cases() {
        assert_eq!(q_copystring(b"hi"), b"hi");
        assert_eq!(q_copystring(b"hi\0ignored"), b"hi");
        assert_eq!(q_copystring_opt(None), None);
        assert_eq!(copystring(Some("abc")), Some("abc".to_string()));
        assert_eq!(copystring(None), None);
    }

    #[test]
    fn strstr_cases() {
        assert_eq!(q_strstr(b"hello world", b"wor"), Some(6));
        assert_eq!(q_strstr(b"hello", b"h"), Some(0));
        assert_eq!(q_strstr(b"hello", b"xyz"), None);
        assert_eq!(q_strstr(b"hello", b""), None); // faithful empty-needle quirk
        assert_eq!(q_strstr(b"", b"a"), None);
        assert_eq!(q_strstr(b"ab\0cd", b"cd"), None); // stops at NUL
        assert_eq!(q_stristr(b"Hello World", b"WORLD"), Some(6));
        assert_eq!(q_stristr(b"Hello", b"ELL"), Some(1));
        assert_eq!(q_stristr(b"Hello", b""), None);
    }

    #[test]
    fn stricmpext_cases() {
        assert!(q_stricmpext(b"abc", b"abc"));
        assert!(q_stricmpext(b"abc", b"abcd")); // quirk: trailing text ignored
        assert!(!q_stricmpext(b"abcd", b"abc"));
        assert!(q_stricmpext(b"ABC", b"abc")); // case-insensitive
        assert!(q_stricmpext(b"a?c", b"abc"));
        assert!(!q_stricmpext(b"a?c", b"ac"));
        assert!(q_stricmpext(b"*", b"anything"));
        assert!(q_stricmpext(b"", b"anything")); // empty pattern: immediate true
        assert!(q_stricmpext(b"a*", b"a"));
        assert!(q_stricmpext(b"a*b", b"axxb"));
        assert!(q_stricmpext(b"a*b*", b"axxbzz"));
        assert!(!q_stricmpext(b"a*b", b"axx"));
        assert!(!q_stricmpext(b"?*", b""));
        assert!(q_stricmpext(b"?*", b"x"));
        assert!(q_stricmpext(br"a\*b", b"a*b")); // backslash escape
        assert!(!q_stricmpext(br"a\*b", b"axb"));
        assert!(q_stricmpext(br"\A", b"a")); // escaped, still case-insens.
        // faithful starcmp quirk: uppercase right after '*' never matches
        // a lowercase text char (c1 is not lowered there)
        assert!(!q_stricmpext(b"*B", b"b"));
        assert!(q_stricmpext(b"*b", b"B"));
        assert!(q_starcmp(b"b", b"xxb"));
        assert!(!q_starcmp(b"b", b"xx"));
        assert!(q_stricmpext_str("*.txt", "file.txt"));
        assert!(!q_stricmpext_str("*.txt", "file.dat"));
    }

    #[test]
    fn timestamp_pure() {
        let tm = TimeParts {
            year: 2007,
            month: 4,
            day: 3,
            hour: 23,
            minute: 31,
            second: 55,
        };
        assert_eq!(
            q_timestamp_with(TIME_FULL, &tm).as_deref(),
            Some("Apr03 2007 [23:31.55]")
        );
        assert_eq!(
            q_timestamp_with(TIME_DATE_ONLY, &tm).as_deref(),
            Some("Apr03 2007")
        );
        assert_eq!(
            q_timestamp_with(TIME_TIME_ONLY, &tm).as_deref(),
            Some("23:31.55")
        );
        assert_eq!(
            q_timestamp_with(TIME_NO_SECONDS, &tm).as_deref(),
            Some("23:31")
        );
        assert_eq!(q_timestamp_with(TIME_YEAR_ONLY, &tm).as_deref(), Some("2007"));
        assert_eq!(
            q_timestamp_with(TIME_FILENAME, &tm).as_deref(),
            Some("Apr2007-03_23.31.55")
        );
        assert_eq!(q_timestamp_with(99, &tm), None);
        assert_eq!(q_timestamp(99), None); // invalid format short-circuits stub
    }

    #[test]
    fn snprintf_family() {
        let mut buf = [0u8; 16];
        assert_eq!(q_vsnprintf(&mut buf, "hello"), 5);
        assert_eq!(&buf[..6], b"hello\0");
        let mut buf = [0u8; 6];
        assert_eq!(q_vsnprintf(&mut buf, "hello"), 5); // exact fit incl NUL
        assert_eq!(&buf, b"hello\0");
        let mut buf = [0u8; 6];
        assert_eq!(q_vsnprintf(&mut buf, "hello world"), -1); // C wrapper: -1
        assert_eq!(&buf, b"hello\0");
        let mut buf = [0u8; 1];
        assert_eq!(q_vsnprintf(&mut buf, "x"), -1);
        assert_eq!(buf, [0]);
        let empty: &mut [u8] = &mut [];
        assert_eq!(q_vsnprintf(empty, "x"), -1);
        let mut buf = [0u8; 16];
        assert_eq!(q_snprintf(&mut buf, format_args!("{}={}", "x", 42)), 4);
        assert_eq!(&buf[..5], b"x=42\0");
        let mut buf = [0u8; 4];
        assert_eq!(q_sprintf(&mut buf, format_args!("hello")), -1);
        assert_eq!(&buf, b"hel\0");
        let mut buf = [0u8; 16];
        assert_eq!(q_vsprintf(&mut buf, format_args!("{}", 7)), 1);
    }

    #[test]
    fn va_cases() {
        assert_eq!(va(format_args!("hello {}", 42)), "hello 42");
        assert_eq!(va(format_args!("")), "");
        let big = va(format_args!("{}", "a".repeat(2000)));
        assert_eq!(big.len(), 1023); // C 1024-byte buffer truncation
    }

    #[test]
    fn pretifymem_cases() {
        assert_eq!(q_pretifymem(0.0, 2), "0 bytes");
        assert_eq!(q_pretifymem(500.0, 2), "500 bytes");
        assert_eq!(q_pretifymem(1024.0, 2), "1,024 bytes"); // not > 1024
        assert_eq!(q_pretifymem(1536.0, 2), "1.50 Kb");
        assert_eq!(q_pretifymem(2048.0, 2), "2 Kb");
        assert_eq!(q_pretifymem(1048576.0, 2), "1,024 Kb"); // not > 1MiB
        assert_eq!(q_pretifymem(2097152.0, 2), "2 Mb");
        assert_eq!(q_pretifymem(1234567.0, 2), "1.18 Mb");
        assert_eq!(q_pretifymem(1024.5, 2), "1.00 Kb");
        assert_eq!(q_memprint(1536.0), "1.50 Kb");
        assert_eq!(q_pretifymem(-5.0, 2), "-5 bytes");
        assert_eq!(q_pretifymem(-123.0, 2), "-,123 bytes"); // '-' counted as a digit slot
        assert_eq!(q_pretifymem(1536.0, -5), "2 Kb"); // digits clamped to 0
        assert_eq!(q_pretifymem(1024000.0, 2), "1,000 Kb"); // 1000.0 is integral
    }

    #[test]
    fn mem_safe_cases() {
        let mut dst = [0u8; 4];
        q_memcpy(&mut dst, b"hello");
        assert_eq!(&dst, b"hell"); // clamped to dst
        let mut dst = [0u8; 6];
        q_memcpy(&mut dst, b"hi");
        assert_eq!(&dst[..2], b"hi");
        let mut dst = [0u8; 4];
        q_memset(&mut dst, 0xAB);
        assert_eq!(dst, [0xAB; 4]);
        assert_eq!(q_memcmp(b"abc", b"abd"), -1);
        assert_eq!(q_memcmp(b"abd", b"abc"), 1);
        assert_eq!(q_memcmp(b"abc", b"abc"), 0);
        assert_eq!(q_memcmp_n(b"abc", b"abd", 2), 0);
        assert_eq!(q_memcmp_n(b"abc", b"abd", 99), -1); // clamped
        assert_eq!(q_memcmp(b"a", b"aX"), 0); // count = min len
        let mut buf = *b"abcdef";
        q_memmove_within(&mut buf, 2, 0, 4);
        assert_eq!(&buf, b"ababcd");
        let mut buf = *b"abcdef";
        q_memmove_within(&mut buf, 0, 2, 4);
        assert_eq!(&buf, b"cdefef");
        q_memmove_within(&mut buf, 99, 0, 4); // out of bounds: no-op
        assert_eq!(&buf, b"cdefef");
        let mut dst = [0u8; 3];
        q_memmove(&mut dst, b"xyzw");
        assert_eq!(&dst, b"xyz");
    }

    #[test]
    fn consts_sanity() {
        assert_eq!(TIME_FULL, 0);
        assert_eq!(TIME_FILENAME, 5);
        assert_eq!(CMD_EXTDLL, 1);
        assert_eq!(CMD_CLIENTDLL, 2);
        assert_eq!(CMD_LOCALONLY, 4);
        assert_eq!(CVAR_ARCHIVE, 1);
        assert_eq!(CVAR_CHEAT, 1 << 13);
        assert_eq!(CVAR_LOCALONLY, 1 << 20);
        assert_eq!(MAX_STRING, 256);
        assert_eq!(CmdSource::SrcClient as i32, 0);
        assert_eq!(CmdSource::SrcServer as i32, 2);
    }

    // ----- pointer twins -----
    #[test]
    fn ptr_string_funcs() {
        let src = b"Hello\0";
        let mut buf = [0u8; 16];
        let n = unsafe { q_strcpy_ptr(buf.as_mut_ptr(), src.as_ptr()) };
        assert_eq!(n, 5);
        assert_eq!(&buf[..6], b"Hello\0");
        let mut buf = [b'9'; 4];
        let n = unsafe { q_strncpy_ptr(buf.as_mut_ptr(), src.as_ptr(), 4) };
        assert_eq!(n, 5);
        assert_eq!(&buf, b"Hel\0");
        let mut cat = *b"ab\0zzzz";
        let n = unsafe { q_strcat_ptr(cat.as_mut_ptr(), b"cd\0".as_ptr()) };
        assert_eq!(n, 4);
        assert_eq!(&cat[..5], b"abcd\0");
        let mut cat = *b"ab\0zzzz";
        let n = unsafe { q_strncat_ptr(cat.as_mut_ptr(), b"cdef\0".as_ptr(), 5) };
        assert_eq!(n, 6); // 2 + 4 would-be
        assert_eq!(&cat[..5], b"abcd\0");
        assert_eq!(unsafe { q_strlen_ptr(src.as_ptr()) }, 5);
        assert_eq!(unsafe { q_strlen_ptr(std::ptr::null()) }, 0);
        let mut up = [0u8; 8];
        unsafe { q_strnupr_ptr(b"aBc\0".as_ptr(), up.as_mut_ptr(), 8) };
        assert_eq!(&up[..4], b"ABC\0");
        let mut lw = [0u8; 8];
        unsafe { q_strnlwr_ptr(b"AbC\0".as_ptr(), lw.as_mut_ptr(), 4) };
        assert_eq!(&lw[..4], b"abc\0");
        // chrz
        let h = b"hello\0";
        assert_eq!(unsafe { q_strchr_ptr(h.as_ptr(), b'h') }, h.as_ptr());
        assert_eq!(unsafe { q_strchr_ptr(h.as_ptr(), 0) }, unsafe { h.as_ptr().add(5) });
        assert!(unsafe { q_strchr_ptr(h.as_ptr(), b'z') }.is_null());
        assert!(unsafe { q_strchr_ptr(std::ptr::null(), b'a') }.is_null());
        assert_eq!(unsafe { q_strrchr_ptr(h.as_ptr(), b'l') }, unsafe { h.as_ptr().add(3) });
        assert_eq!(unsafe { q_strrchr_ptr(h.as_ptr(), 0) }, unsafe { h.as_ptr().add(5) });
        // strstr ptr
        let hay = b"hello world\0";
        let nee = b"wor\0";
        assert_eq!(unsafe { q_strstr_ptr(hay.as_ptr(), nee.as_ptr()) }, unsafe { hay.as_ptr().add(6) });
        assert!(unsafe { q_strstr_ptr(hay.as_ptr(), b"\0".as_ptr()) }.is_null()); // empty quirk
        assert!(unsafe { q_strstr_ptr(std::ptr::null(), nee.as_ptr()) }.is_null());
        assert_eq!(unsafe { q_stristr_ptr(hay.as_ptr(), b"WOR\0".as_ptr()) }, unsafe { hay.as_ptr().add(6) });
        // compare ptr
        assert_eq!(unsafe { q_strcmp_ptr(b"abc\0".as_ptr(), b"abd\0".as_ptr()) }, -1);
        assert_eq!(unsafe { q_strcmp_ptr(std::ptr::null(), std::ptr::null()) }, 0);
        assert_eq!(unsafe { q_stricmp_ptr(std::ptr::null(), b"a\0".as_ptr()) }, -1);
        assert_eq!(unsafe { q_strncmp_ptr(b"abc\0".as_ptr(), b"abd\0".as_ptr(), 2) }, 0);
        assert_eq!(unsafe { q_strnicmp_ptr(b"AB\0".as_ptr(), b"ab\0".as_ptr(), 9) }, 0);
    }

    #[test]
    fn ptr_mem_funcs() {
        let mut dst = [0u8; 6];
        unsafe { q_memcpy_ptr(dst.as_mut_ptr(), b"abc".as_ptr(), 3, "t.c", 1) };
        assert_eq!(&dst[..3], b"abc");
        unsafe { q_memcpy_ptr(std::ptr::null_mut(), b"abc".as_ptr(), 0, "t.c", 1) }; // count 0: ok
        unsafe { q_memcpy_ptr(dst.as_mut_ptr(), std::ptr::null(), 3, "t.c", 1) }; // src null: ok
        let mut dst = [0u8; 4];
        unsafe { q_memset_ptr(dst.as_mut_ptr(), 0x1FF, 4, "t.c", 1) };
        assert_eq!(dst, [0xFF; 4]); // truncated to byte
        assert_eq!(unsafe { q_memcmp_ptr(b"abc".as_ptr(), b"abd".as_ptr(), 3, "t.c", 1) }, -1);
        assert_eq!(unsafe { q_memcmp_ptr(b"abc".as_ptr(), b"abc".as_ptr(), 3, "t.c", 1) }, 0);
        // overlapping memmove: dst > src, backward copy
        let mut buf = *b"abcdef\0";
        unsafe { q_memmove_ptr(buf.as_mut_ptr().add(2), buf.as_ptr(), 4, "t.c", 1) };
        assert_eq!(&buf, b"ababcd\0");
        // snprintf ptr wrappers
        let mut obuf = [0u8; 6];
        assert_eq!(unsafe { q_vsnprintf_ptr(obuf.as_mut_ptr(), 6, b"hello\0".as_ptr()) }, 5);
        assert_eq!(&obuf, b"hello\0");
        assert_eq!(unsafe { q_vsnprintf_ptr(obuf.as_mut_ptr(), 6, b"hello world\0".as_ptr()) }, -1);
        assert_eq!(&obuf, b"hello\0");
        assert_eq!(unsafe { q_snprintf_ptr(obuf.as_mut_ptr(), 0, b"x\0".as_ptr()) }, -1);
        let mut big = vec![0u8; 32];
        assert_eq!(unsafe { q_sprintf_ptr(big.as_mut_ptr(), b"hi\0".as_ptr()) }, 2);
        assert_eq!(&big[..3], b"hi\0");
    }

    #[test]
    #[should_panic(expected = "memcpy: dest == NULL (called at t.c:7)")]
    fn ptr_memcpy_null_dest_panics() {
        unsafe { q_memcpy_ptr(std::ptr::null_mut(), b"abc".as_ptr(), 3, "t.c", 7) };
    }

    #[test]
    #[should_panic(expected = "memset: dest == NULL (called at t.c:9)")]
    fn ptr_memset_null_dest_panics() {
        unsafe { q_memset_ptr(std::ptr::null_mut(), 65, 3, "t.c", 9) };
    }

    #[test]
    #[should_panic(expected = "memcmp: src1 == NULL (called at t.c:3)")]
    fn ptr_memcmp_null_first_panics() {
        unsafe { q_memcmp_ptr(std::ptr::null(), b"a".as_ptr(), 1, "t.c", 3) };
    }

    #[test]
    fn copystring_ptr_and_timestamp_real() {
        // _copystring_ptr: NULL -> NULL (C), null mempool accepted.
        assert!(unsafe {
            _copystring_ptr(std::ptr::null_mut(), std::ptr::null(), "t.c", 1)
        }
        .is_null());
        // Leaked copy: content + NUL, writable, independent per call.
        let p = unsafe { _copystring_ptr(std::ptr::null_mut(), b"hi\0x".as_ptr(), "t.c", 1) };
        assert!(!p.is_null());
        let got = unsafe { std::slice::from_raw_parts(p, 3) };
        assert_eq!(got, b"hi\0");
        unsafe { *p = b'H' };
        assert_eq!(unsafe { *p }, b'H');
        let p2 = unsafe { _copystring_ptr(std::ptr::null_mut(), b"hi\0".as_ptr(), "t.c", 1) };
        assert_ne!(p, p2);
        assert_eq!(unsafe { std::slice::from_raw_parts(p2, 3) }, b"hi\0");
        // Empty string -> pointer to a single NUL.
        let pe = unsafe { _copystring_ptr(std::ptr::null_mut(), b"\0".as_ptr(), "t.c", 1) };
        assert_eq!(unsafe { *pe }, 0);

        // q_timestamp: real clock (shape only — value is time-dependent).
        let full = q_timestamp(TIME_FULL).expect("TIME_FULL");
        assert_eq!(full.len(), 21); // e.g. "Apr03 2007 [23:31.55]"
        assert!(full.ends_with(']') && full.contains('['));
        let date = q_timestamp(TIME_DATE_ONLY).expect("TIME_DATE_ONLY");
        assert_eq!(date.len(), 10); // e.g. "Apr03 2007"
        let time = q_timestamp(TIME_TIME_ONLY).expect("TIME_TIME_ONLY");
        assert_eq!(time.len(), 8); // "23:31.55"
        assert_eq!(time.as_bytes()[2], b':');
        assert_eq!(time.as_bytes()[5], b'.');
        let nosec = q_timestamp(TIME_NO_SECONDS).expect("TIME_NO_SECONDS");
        assert_eq!(nosec.len(), 5); // "13:46"
        assert_eq!(nosec.as_bytes()[2], b':');
        let year = q_timestamp(TIME_YEAR_ONLY).expect("TIME_YEAR_ONLY");
        assert_eq!(year.len(), 4);
        assert!(year.bytes().all(|b| b.is_ascii_digit()));
        let fname = q_timestamp(TIME_FILENAME).expect("TIME_FILENAME");
        assert_eq!(fname.len(), 19); // "Nov2006-26_19.14.28"
        assert!(fname.contains('-') && fname.contains('_'));
        assert_eq!(q_timestamp(99), None);
    }
}
