//! Port (PASS 1) of `xash3d/mainui/miniutl/strtools.{h,cpp}`
//! (86 + 444 lines, Valve SDR helper set stripped from Steam's vstdlib).
//!
//! Faithful ("REAL") port: every function of `strtools.cpp`, plus the
//! `strtools.h` inline helpers/macros that map to Rust statements.
//! C `char*` NUL-terminated strings become `&[u8]` byte slices whose
//! effective length ends at the first `0x00` (or at the slice end);
//! functions returning `const char*` return `Option<usize>` (byte offset
//! into the haystack). All size/length/count parameters keep the C
//! widths (`i32` counts, `usize` buffer sizes).
//!
//! # Mapping notes
//!
//! - `V_strlen`/`V_strcmp`/`V_memcmp`/`V_memmove`/`V_memset`/`V_memcpy`/
//!   `V_strstr`/`V_strchr` are plain `#define`s of the C library calls
//!   (header lines 32-39) -> thin Rust wrappers below.
//! - `str_size` (header lines 26-30: `unsigned int` on `_WIN64`, else
//!   `size_t`) -> type alias gated the same way.
//! - SAL annotations (`OUT_Z_CAP(x)`, `INOUT_Z_CAP(x)`, `PRINTF_FORMAT_STRING`,
//!   `FMTFUNCTION(3,4)`) are empty unless MSVC prefast is on -> dropped;
//!   real bounds live in the Rust signatures.
//! - C `Assert(...)` (miniutl.h) -> `debug_assert!` (`cfg(debug_assertions)`
//!   plays the role of `#ifndef NDEBUG`): negative counts etc. are caught
//!   in debug, and in release the loops simply do nothing, exactly like
//!   the C `while (n-- > 0)` guards.
//! - `char` signedness: comparisons in `V_strncmp`/`V_strnicmp` operate on
//!   (signed) `char` values, so bytes >= 0x80 compare as negative. This is
//!   reproduced with `byte as i8 as i32`. Case folding is ASCII-only
//!   `tolower`/`toupper` in the C locale (bytes >= 0x80 unchanged), which
//!   is also what glibc does for the negative values the C code passes
//!   to `tolower` in `V_strnistr` (without the `(unsigned char)` cast
//!   that `V_stristr`/`V_strnicmp` use).
//! - `va_list` has no Rust equivalent: `V_snprintf`/`V_vsnprintf`/
//!   `V_vsnprintfRet` take `core::fmt::Arguments` (call with
//!   `format_args!(...)`). Callers must rewrite C `%d`-style format
//!   strings to Rust `{}` placeholders. Truncation semantics of the C
//!   originals are preserved (see `v_vsnprintf_ret`).
//! - `CUtlVector<char*, CUtlMemory<char*>>` out-parameters with
//!   caller-owned `new char[]` tokens -> Rust `Vec<Vec<u8>>`
//!   (`Vec<String>` convenience wrappers for `&str` inputs). The C
//!   `Purge()` of the out-vector is implicit (a fresh Vec is returned)
//!   and dropping the Vec replaces `PurgeAndDeleteElements()`.
//! - POSIX compatibility macros (header lines 72-84): `_atoi64` (=
//!   `atoll`), `_stricmp` (= `strcasecmp`, boxed by `V_stricmp`),
//!   `_strtoi64`/`_strtoui64` (= `strtoll`/`strtoull`, base passed by
//!   caller), `_i64toa` (POSIX branch is plain `sprintf("%lld")` - the
//!   `base` argument is ignored there, and here too), `_vsnprintf`
//!   (= `V_vsnprintf` internals). `_wtoi` (wide-char) and `TEXT(str)`
//!   (identity) have no statement-level Rust equivalent -> dropped,
//!   documented in SUMMARY.md.
//! - `PATHSEPARATOR(c)` (strtools.cpp lines 12-16) is defined but never
//!   used in this file; ported as `path_separator` for completeness.
//! - Inline `V_stricmp` (header line 46) is `V_strnicmp(..., INT_MAX)`.
//! - `V_isspace` (header line 57): `isspace((unsigned char)c)` ->
//!   ASCII set `0x20` and `0x09..=0x0D` (`\t \n \v \f \r`).
//! - Null-pointer arguments cannot occur with slices; the C
//!   NULL-guards (`V_stristr(NULL,...)`, `V_StripTrailingWhitespaceASCII(NULL)`)
//!   therefore need no Rust counterpart. Where a C caller guarantees a
//!   NUL terminator exists inside the buffer, Rust treats the slice end
//!   as the terminator instead (no out-of-bounds reads, ever).

#![allow(non_snake_case, non_camel_case_types, dead_code)]

use core::fmt;

// ---------------------------------------------------------------------------
// Constants / typedefs
// ---------------------------------------------------------------------------

/// `COPY_ALL_CHARACTERS` (strtools.h line 53).
pub const COPY_ALL_CHARACTERS: i32 = -1;

/// `str_size` (strtools.h lines 26-30): `unsigned int` under `_WIN64`,
/// `size_t` elsewhere.
#[cfg(all(windows, target_pointer_width = "64"))]
pub type str_size = u32;
#[cfg(not(all(windows, target_pointer_width = "64")))]
pub type str_size = usize;

/// PascalCase alias for [`str_size`].
pub type StrSize = str_size;

// ---------------------------------------------------------------------------
// Internal helpers (AllocString, strlen-to-NUL, signed char, tolower)
// ---------------------------------------------------------------------------

/// `strlen` semantics on a slice: offset of the first NUL, or the slice
/// length when there is none.
#[inline]
fn c_len(s: &[u8]) -> usize {
    s.iter().position(|&b| b == 0).unwrap_or(s.len())
}

/// Byte at `i`, or `0` past the end (the C code would read the NUL
/// terminator / stop there; Rust slices stop us at the boundary).
#[inline]
fn byte_at(s: &[u8], i: usize) -> u8 {
    s.get(i).copied().unwrap_or(0)
}

/// C-locale `tolower` on a byte: only `A-Z` fold.
#[inline]
fn tolower_ascii(b: u8) -> u8 {
    if b.is_ascii_uppercase() {
        b + (b'a' - b'A')
    } else {
        b
    }
}

/// `static char* AllocString(const char *pStr, int nMaxChars)`
/// (strtools.cpp lines 20-31): owned copy of at most `nMaxChars`
/// characters (all of them when `nMaxChars == -1`), NUL excluded -
/// the Rust Vec needs no terminator.
fn alloc_string(p_str: &[u8], n_max_chars: i32) -> Vec<u8> {
    let len = c_len(p_str);
    let take = if n_max_chars == -1 {
        len
    } else {
        len.min(n_max_chars.max(0) as usize)
    };
    p_str[..take].to_vec()
}

// ---------------------------------------------------------------------------
// is* helper (strtools.h line 57)
// ---------------------------------------------------------------------------

/// `V_isspace`: `isspace((unsigned char)c) != 0` in the C locale -
/// space, `\t`, `\n`, `\v`, `\f`, `\r`.
#[inline]
pub fn v_isspace(c: u8) -> bool {
    matches!(c, b' ' | 0x09..=0x0D)
}

/// Exact C spelling of [`v_isspace`].
#[inline]
pub fn V_isspace(c: u8) -> bool {
    v_isspace(c)
}

/// `PATHSEPARATOR(c)` (strtools.cpp lines 12-16), unused in the file:
/// both slash kinds on Windows, only `/` elsewhere.
#[inline]
pub fn path_separator(c: u8) -> bool {
    #[cfg(windows)]
    {
        c == b'\\' || c == b'/'
    }
    #[cfg(not(windows))]
    {
        c == b'/'
    }
}

// ---------------------------------------------------------------------------
// C library aliases (strtools.h lines 32-39)
// ---------------------------------------------------------------------------

/// `V_strlen` = `(int)strlen`: length up to the first NUL.
#[inline]
pub fn v_strlen(s: &[u8]) -> usize {
    c_len(s)
}

/// Exact C spelling of [`v_strlen`], returning the C `int` cast.
#[inline]
pub fn V_strlen(s: &[u8]) -> i32 {
    v_strlen(s) as i32
}

/// `V_strcmp` = `strcmp`: `strcmp` compares as `unsigned char` and
/// returns the actual difference of the first differing bytes (C only
/// guarantees the sign; glibc computes `a - b`). This is NOT the same
/// as [`v_strncmp`]: that one compares signed `char` and returns only
/// -1/0/1, so bytes >= 0x80 order differently (e.g. `"\xff"` vs `"a"`
/// is +158 here, -1 there).
pub fn v_strcmp(s1: &[u8], s2: &[u8]) -> i32 {
    let mut i = 0usize;
    loop {
        let (a, b) = (byte_at(s1, i), byte_at(s2, i));
        if a != b {
            return a as i32 - b as i32;
        }
        if a == 0 {
            return 0;
        }
        i += 1;
    }
}

/// Exact C spelling of [`v_strcmp`].
#[inline]
pub fn V_strcmp(s1: &[u8], s2: &[u8]) -> i32 {
    v_strcmp(s1, s2)
}

/// `V_memcmp` = `memcmp`: unsigned-byte comparison over `count` bytes
/// (NULs are ordinary bytes here), returning the byte difference of the
/// first mismatch (libc `memcmp`). Precondition mirrors C: `count` must
/// not exceed either slice (bytes past the end read as `0`, debug-asserted).
pub fn v_memcmp(s1: &[u8], s2: &[u8], count: usize) -> i32 {
    debug_assert!(count <= s1.len() && count <= s2.len());
    for i in 0..count {
        let (a, b) = (byte_at(s1, i), byte_at(s2, i));
        if a != b {
            return a as i32 - b as i32;
        }
    }
    0
}

/// Exact C spelling of [`v_memcmp`].
#[inline]
pub fn V_memcmp(s1: &[u8], s2: &[u8], count: usize) -> i32 {
    v_memcmp(s1, s2, count)
}

/// `V_memcpy` = `memcpy`: copies `min(dest.len(), src.len())` bytes
/// (C callers guarantee the lengths fit). Returns bytes copied
/// (C returns the destination pointer).
pub fn v_memcpy(dest: &mut [u8], src: &[u8]) -> usize {
    let n = dest.len().min(src.len());
    dest[..n].copy_from_slice(&src[..n]);
    n
}

/// Exact C spelling of [`v_memcpy`].
#[inline]
pub fn V_memcpy(dest: &mut [u8], src: &[u8]) -> usize {
    v_memcpy(dest, src)
}

/// `V_memmove` = `memmove`: like [`v_memcpy`] (safe Rust slices cannot
/// alias, so overlap is impossible by construction).
#[inline]
pub fn v_memmove(dest: &mut [u8], src: &[u8]) -> usize {
    v_memcpy(dest, src)
}

/// Exact C spelling of [`v_memmove`].
#[inline]
pub fn V_memmove(dest: &mut [u8], src: &[u8]) -> usize {
    v_memmove(dest, src)
}

/// `V_memset` = `memset`: fills the first `count` bytes of `dest`
/// (clamped to the slice) with `val`.
pub fn v_memset(dest: &mut [u8], val: u8, count: usize) {
    let n = count.min(dest.len());
    dest[..n].fill(val);
}

/// Exact C spelling of [`v_memset`].
#[inline]
pub fn V_memset(dest: &mut [u8], val: u8, count: usize) {
    v_memset(dest, val, count)
}

/// `V_strstr` = `strstr`: case-sensitive search. Empty needle matches
/// at offset 0, exactly like C.
pub fn v_strstr(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    let hay = &haystack[..c_len(haystack)];
    let need = &needle[..c_len(needle)];
    if need.is_empty() {
        return Some(0);
    }
    if need.len() > hay.len() {
        return None;
    }
    hay.windows(need.len()).position(|w| w == need)
}

/// Exact C spelling of [`v_strstr`].
#[inline]
pub fn V_strstr(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    v_strstr(haystack, needle)
}

/// `V_strchr` = `strchr`: offset of `c`, or `None`. Like C, searching
/// for `0` finds the terminator (offset = `strlen`).
pub fn v_strchr(s: &[u8], c: u8) -> Option<usize> {
    let eff = c_len(s);
    if c == 0 {
        return Some(eff);
    }
    s[..eff].iter().position(|&b| b == c)
}

/// Exact C spelling of [`v_strchr`].
#[inline]
pub fn V_strchr(s: &[u8], c: u8) -> Option<usize> {
    v_strchr(s, c)
}

// ---------------------------------------------------------------------------
// Comparisons (strtools.cpp lines 33-50, 123-148; header line 46)
// ---------------------------------------------------------------------------

/// `V_strncmp` (lines 33-50). Signed-`char` comparison, stops at the
/// first difference or at a shared NUL (`*s1 == '\0'` after equality).
pub fn v_strncmp(s1: &[u8], s2: &[u8], count: i32) -> i32 {
    debug_assert!(count >= 0);
    let mut i = 0usize;
    let mut remaining = count;
    while remaining > 0 {
        remaining -= 1;
        let (a, b) = (byte_at(s1, i), byte_at(s2, i));
        if a != b {
            return if (a as i8) < (b as i8) { -1 } else { 1 };
        }
        if a == 0 {
            return 0;
        }
        i += 1;
    }
    0
}

/// Exact C spelling of [`v_strncmp`].
#[inline]
pub fn V_strncmp(s1: &[u8], s2: &[u8], count: i32) -> i32 {
    v_strncmp(s1, s2, count)
}

/// `V_strnicmp` (lines 123-148): case-insensitive compare; folds
/// `a-z` to `A-Z` on both sides before deciding, returns on the
/// *folded* signed values.
pub fn v_strnicmp(s1: &[u8], s2: &[u8], mut n: i32) -> i32 {
    debug_assert!(n >= 0);
    let mut i = 0usize;
    while n > 0 {
        n -= 1;
        let (a, b) = (byte_at(s1, i), byte_at(s2, i));
        i += 1;
        let mut c1 = a as i8 as i32;
        let mut c2 = b as i8 as i32;
        if c1 != c2 {
            if (b'a'..=b'z').contains(&a) {
                c1 -= (b'a' - b'A') as i32;
            }
            if (b'a'..=b'z').contains(&b) {
                c2 -= (b'a' - b'A') as i32;
            }
            if c1 != c2 {
                return if c1 < c2 { -1 } else { 1 };
            }
        }
        if c1 == 0 {
            return 0;
        }
    }
    0
}

/// Exact C spelling of [`v_strnicmp`].
#[inline]
pub fn V_strnicmp(s1: &[u8], s2: &[u8], n: i32) -> i32 {
    v_strnicmp(s1, s2, n)
}

/// `V_stricmp` (header line 46) = `V_strnicmp(s1, s2, INT_MAX)`.
#[inline]
pub fn v_stricmp(s1: &[u8], s2: &[u8]) -> i32 {
    v_strnicmp(s1, s2, i32::MAX)
}

/// Exact C spelling of [`v_stricmp`].
#[inline]
pub fn V_stricmp(s1: &[u8], s2: &[u8]) -> i32 {
    v_stricmp(s1, s2)
}

// ---------------------------------------------------------------------------
// Searches (strtools.cpp lines 55-121, 153-194)
// ---------------------------------------------------------------------------

/// `V_strnchr` (lines 108-121): first `c` within the first `n` bytes
/// before the NUL terminator. `c == 0` never matches (the loop
/// condition excludes the terminator itself).
pub fn v_strnchr(s: &[u8], c: u8, n: i32) -> Option<usize> {
    if n <= 0 {
        return None;
    }
    let limit = (n as usize).min(c_len(s));
    s[..limit].iter().position(|&b| b == c)
}

/// Exact C spelling of [`v_strnchr`].
#[inline]
pub fn V_strnchr(s: &[u8], c: u8, n: i32) -> Option<usize> {
    v_strnchr(s, c, n)
}

/// `V_stristr` (lines 153-194): case-insensitive substring search,
/// ported loop-for-loop (including the immediate `return None` when
/// the haystack ends mid-match). Quirk preserved: an empty needle
/// never matches (`tolower(*pLetter) == tolower(0)` is false for
/// every non-NUL letter), and an empty haystack returns `None`.
pub fn v_stristr(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    let mut p_letter = 0usize;
    while byte_at(haystack, p_letter) != 0 {
        if tolower_ascii(byte_at(haystack, p_letter))
            == tolower_ascii(byte_at(needle, 0))
        {
            let mut p_match = p_letter + 1;
            let mut p_test = 1usize;
            while byte_at(needle, p_test) != 0 {
                let m = byte_at(haystack, p_match);
                if m == 0 {
                    return None;
                }
                if tolower_ascii(m) != tolower_ascii(byte_at(needle, p_test)) {
                    break;
                }
                p_match += 1;
                p_test += 1;
            }
            if byte_at(needle, p_test) == 0 {
                return Some(p_letter);
            }
        }
        p_letter += 1;
    }
    None
}

/// Exact C spelling of [`v_stristr`].
#[inline]
pub fn V_stristr(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    v_stristr(haystack, needle)
}

/// `V_strnistr` (lines 55-106): like [`v_stristr`], but `n` is a
/// budget decremented once per outer haystack position *and* once
/// per inner matched character (`n1`); exhausting it anywhere
/// returns `None` immediately. Ported loop-for-loop, quirks and all
/// (e.g. `"ab"` in `"ab"` needs `n >= 2`, `"abc"` in `"xabc"` needs
/// `n >= 4` - offset + needle length, as the double decrement works out).
pub fn v_strnistr(haystack: &[u8], needle: &[u8], mut n: i32) -> Option<usize> {
    let mut p_letter = 0usize;
    while byte_at(haystack, p_letter) != 0 {
        if n <= 0 {
            return None;
        }
        if tolower_ascii(byte_at(haystack, p_letter))
            == tolower_ascii(byte_at(needle, 0))
        {
            let mut n1 = n - 1;
            let mut p_match = p_letter + 1;
            let mut p_test = 1usize;
            while byte_at(needle, p_test) != 0 {
                if n1 <= 0 {
                    return None;
                }
                let m = byte_at(haystack, p_match);
                if m == 0 {
                    return None;
                }
                if tolower_ascii(m) != tolower_ascii(byte_at(needle, p_test)) {
                    break;
                }
                p_match += 1;
                p_test += 1;
                n1 -= 1;
            }
            if byte_at(needle, p_test) == 0 {
                return Some(p_letter);
            }
        }
        p_letter += 1;
        n -= 1;
    }
    None
}

/// Exact C spelling of [`v_strnistr`].
#[inline]
pub fn V_strnistr(haystack: &[u8], needle: &[u8], n: i32) -> Option<usize> {
    v_strnistr(haystack, needle, n)
}

// ---------------------------------------------------------------------------
// Copy / append (strtools.cpp lines 209-223, 303-333)
// ---------------------------------------------------------------------------

/// `V_strncpy` (lines 209-223): copies from `src` (including its NUL)
/// into `dest`, at most `max_len` bytes total including the NUL
/// budget; the last written byte is forced to `0` when `max_len > 0`.
/// Bytes of `dest` past the source NUL are left untouched. `max_len`
/// is clamped to `dest.len()` (C callers guarantee it fits).
pub fn v_strncpy(dest: &mut [u8], src: &[u8], max_len: usize) {
    if dest.is_empty() || max_len == 0 {
        return;
    }
    let mut count = max_len.min(dest.len());
    let mut pos = 0usize;
    while count > 0 {
        let b = byte_at(src, pos);
        dest[pos] = b;
        pos += 1;
        if b == 0 {
            break;
        }
        count -= 1;
    }
    if pos > 0 {
        dest[pos - 1] = 0;
    }
}

/// Exact C spelling of [`v_strncpy`].
#[inline]
pub fn V_strncpy(dest: &mut [u8], src: &[u8], max_len: usize) {
    v_strncpy(dest, src, max_len)
}

/// `V_strncat` (lines 303-333): appends `src` to the C-string in
/// `dest`. `max_chars_to_copy <= COPY_ALL_CHARACTERS` (-1, so any
/// value <= -1) copies all of `src`; when `len + to_copy >=
/// dest_buffer_size` the copy is cut to `dest_buffer_size - len - 1`.
/// Returns the resulting string length (C returns the `pDest`
/// pointer). `dest_buffer_size` is clamped to `dest.len()`.
pub fn v_strncat(
    dest: &mut [u8],
    src: &[u8],
    dest_buffer_size: usize,
    max_chars_to_copy: i32,
) -> usize {
    let buffer_size = dest_buffer_size.min(dest.len());
    let len = c_len(dest);
    if len >= buffer_size {
        // C would underflow `buffer_size - len - 1` (size_t) here and
        // overflow the buffer in strncat; Rust simply appends nothing.
        return len;
    }
    let srclen = c_len(src);
    let mut to_copy = if max_chars_to_copy <= COPY_ALL_CHARACTERS {
        srclen
    } else {
        (max_chars_to_copy as usize).min(srclen)
    };
    if len + to_copy >= buffer_size {
        to_copy = buffer_size - len - 1;
    }
    if to_copy == 0 {
        return len;
    }
    dest[len..len + to_copy].copy_from_slice(&src[..to_copy]);
    if len + to_copy < dest.len() {
        dest[len + to_copy] = 0;
    }
    len + to_copy
}

/// Exact C spelling of [`v_strncat`].
#[inline]
pub fn V_strncat(
    dest: &mut [u8],
    src: &[u8],
    dest_buffer_size: usize,
    max_chars_to_copy: i32,
) -> usize {
    v_strncat(dest, src, dest_buffer_size, max_chars_to_copy)
}

/// `V_strncat` with the C default `max_chars_to_copy =
/// COPY_ALL_CHARACTERS`.
#[inline]
pub fn v_strncat_all(dest: &mut [u8], src: &[u8], dest_buffer_size: usize) -> usize {
    v_strncat(dest, src, dest_buffer_size, COPY_ALL_CHARACTERS)
}

// ---------------------------------------------------------------------------
// Formatted output (strtools.cpp lines 225-292)
// ---------------------------------------------------------------------------

/// Writer over a fixed buffer: writes at most `limit` bytes (the
/// buffer minus its NUL budget) but keeps counting the full
/// would-be length, mirroring `_vsnprintf`'s return value.
struct FixedWriter<'a> {
    dest: &'a mut [u8],
    limit: usize,
    written: usize,
    attempted: usize,
}

impl fmt::Write for FixedWriter<'_> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let bytes = s.as_bytes();
        self.attempted += bytes.len();
        // saturating_sub: written может достичь limit между вызовами
        // (в одной строке аргументах fmt::write пишет частями), и
        // обычный вычитание паниковало бы на "limit - written".
        let take = self.limit.saturating_sub(self.written).min(bytes.len());
        self.dest[self.written..self.written + take].copy_from_slice(&bytes[..take]);
        self.written += take;
        Ok(())
    }
}

/// Shared core of the three C `*snprintf` functions: formats `args`
/// into `dest[..buffer_len]`, always NUL-terminating, returns
/// `(written_len, truncated)` where `written_len` is capped at
/// `buffer_len - 1` exactly like the C code (`len < 0 || len >=
/// bufferLen` -> `len = bufferLen - 1`). A zero `buffer_len` (C:
/// `Assert(bufferLen > 0)`, then UB on `pDest[-1]`) writes nothing
/// and returns `(0, false)`.
fn format_into(dest: &mut [u8], buffer_len: usize, args: fmt::Arguments<'_>) -> (i32, bool) {
    debug_assert!(buffer_len > 0);
    let buffer_len = buffer_len.min(dest.len());
    if buffer_len == 0 {
        return (0, false);
    }
    let usable = buffer_len - 1;
    let mut writer = FixedWriter {
        dest,
        limit: usable,
        written: 0,
        attempted: 0,
    };
    // FixedWriter never errors, so the Result is always Ok.
    let _ = fmt::write(&mut writer, args);
    let truncated = writer.attempted > usable;
    let len = writer.written;
    writer.dest[len] = 0;
    (len as i32, truncated)
}

/// `V_snprintf` (lines 225-246). Usage:
/// `v_snprintf(&mut buf, buf.len(), format_args!("{} {}", a, b))`.
/// Returns the number of bytes written excluding the NUL, capped at
/// `dest_len - 1` on overflow.
pub fn v_snprintf(dest: &mut [u8], dest_len: usize, args: fmt::Arguments<'_>) -> i32 {
    format_into(dest, dest_len, args).0
}

/// Exact C spelling of [`v_snprintf`].
#[inline]
pub fn V_snprintf(dest: &mut [u8], dest_len: usize, args: fmt::Arguments<'_>) -> i32 {
    v_snprintf(dest, dest_len, args)
}

/// `V_vsnprintf` (lines 248-264): same as [`v_snprintf`] with an
/// `i32` buffer length.
pub fn v_vsnprintf(dest: &mut [u8], buffer_len: i32, args: fmt::Arguments<'_>) -> i32 {
    if buffer_len <= 0 {
        debug_assert!(buffer_len > 0);
        return 0;
    }
    format_into(dest, buffer_len as usize, args).0
}

/// Exact C spelling of [`v_vsnprintf`].
#[inline]
pub fn V_vsnprintf(dest: &mut [u8], buffer_len: i32, args: fmt::Arguments<'_>) -> i32 {
    v_vsnprintf(dest, buffer_len, args)
}

/// `V_vsnprintfRet` (lines 266-292): like [`v_vsnprintf`] plus the
/// `*pbTruncated` out-flag, returned as the second tuple element
/// (`true` iff the formatted output did not fit).
pub fn v_vsnprintf_ret(
    dest: &mut [u8],
    buffer_len: i32,
    args: fmt::Arguments<'_>,
) -> (i32, bool) {
    if buffer_len <= 0 {
        debug_assert!(buffer_len > 0);
        return (0, false);
    }
    format_into(dest, buffer_len as usize, args)
}

/// Exact C spelling of [`v_vsnprintf_ret`].
#[inline]
pub fn V_vsnprintfRet(
    dest: &mut [u8],
    buffer_len: i32,
    args: fmt::Arguments<'_>,
) -> (i32, bool) {
    v_vsnprintf_ret(dest, buffer_len, args)
}

// ---------------------------------------------------------------------------
// Split (strtools.cpp lines 335-379)
// ---------------------------------------------------------------------------

/// `V_SplitString2` (lines 335-374): splits `p_string` on the
/// earliest-occurring separator (case-insensitive via `V_stristr`;
/// ties go to the first separator in the list). Tokens are owned
/// copies. Quirks preserved:
/// - empty separators never match (`V_stristr` semantics) and are
///   simply ignored - no infinite loop;
/// - with `include_empty_strings == false`, runs of separators
///   produce no empty tokens;
/// - a trailing separator produces NO trailing empty token even with
///   `include_empty_strings == true` (after consuming it the cursor
///   sits on the NUL, and the final `*pCurPos != 0` check fails);
/// - splitting `""` yields no tokens in either mode.
/// The C `nSeparators` count is the slice length here.
pub fn v_split_string2(
    p_string: &[u8],
    separators: &[&[u8]],
    include_empty_strings: bool,
) -> Vec<Vec<u8>> {
    let mut out: Vec<Vec<u8>> = Vec::new();
    let mut cur = 0usize;
    loop {
        let mut first_sep: Option<usize> = None;
        let mut first_idx = 0usize;
        for (i, sep) in separators.iter().enumerate() {
            if let Some(pos) = v_stristr(&p_string[cur..], sep) {
                let abs = cur + pos;
                if first_sep.is_none() || abs < first_sep.unwrap() {
                    first_sep = Some(abs);
                    first_idx = i;
                }
            }
        }
        match first_sep {
            Some(sep_pos) => {
                let sep_len = c_len(separators[first_idx]);
                if sep_pos > cur || (sep_pos == cur && include_empty_strings) {
                    out.push(alloc_string(
                        &p_string[cur..],
                        (sep_pos - cur) as i32,
                    ));
                }
                cur = sep_pos + sep_len;
            }
            None => {
                if byte_at(p_string, cur) != 0 {
                    out.push(alloc_string(&p_string[cur..], -1));
                }
                return out;
            }
        }
    }
}

/// Exact C spelling of [`v_split_string2`].
#[inline]
pub fn V_SplitString2(
    p_string: &[u8],
    separators: &[&[u8]],
    include_empty_strings: bool,
) -> Vec<Vec<u8>> {
    v_split_string2(p_string, separators, include_empty_strings)
}

/// `V_SplitString` (lines 376-379): single-separator split.
#[inline]
pub fn v_split_string(
    p_string: &[u8],
    separator: &[u8],
    include_empty_strings: bool,
) -> Vec<Vec<u8>> {
    v_split_string2(p_string, &[separator], include_empty_strings)
}

/// Exact C spelling of [`v_split_string`].
#[inline]
pub fn V_SplitString(
    p_string: &[u8],
    separator: &[u8],
    include_empty_strings: bool,
) -> Vec<Vec<u8>> {
    v_split_string(p_string, separator, include_empty_strings)
}

/// `&str` convenience wrapper for [`v_split_string`]; tokens are
/// converted lossily (byte-identical for ASCII/UTF-8 inputs).
pub fn v_split_string_str(
    p_string: &str,
    separator: &str,
    include_empty_strings: bool,
) -> Vec<String> {
    v_split_string(p_string.as_bytes(), separator.as_bytes(), include_empty_strings)
        .iter()
        .map(|t| String::from_utf8_lossy(t).into_owned())
        .collect()
}

/// `&str` convenience wrapper for [`v_split_string2`].
pub fn v_split_string2_str(
    p_string: &str,
    separators: &[&str],
    include_empty_strings: bool,
) -> Vec<String> {
    let seps: Vec<&[u8]> = separators.iter().map(|s| s.as_bytes()).collect();
    v_split_string2(p_string.as_bytes(), &seps, include_empty_strings)
        .iter()
        .map(|t| String::from_utf8_lossy(t).into_owned())
        .collect()
}

// ---------------------------------------------------------------------------
// Whitespace trimming (strtools.cpp lines 382-444)
// ---------------------------------------------------------------------------

/// `V_StripTrailingWhitespaceASCII` (lines 382-403): NUL-terminates
/// the buffer right after the last non-space byte. Returns the new
/// C-string length (C returns void).
pub fn v_strip_trailing_whitespace_ascii(pch: &mut [u8]) -> usize {
    let mut t = 0usize;
    let mut i = 0usize;
    while byte_at(pch, i) != 0 {
        if !v_isspace(byte_at(pch, i)) {
            t = i + 1;
        }
        i += 1;
    }
    if t < pch.len() {
        pch[t] = 0;
    }
    t
}

/// Exact C spelling of [`v_strip_trailing_whitespace_ascii`].
#[inline]
pub fn V_StripTrailingWhitespaceASCII(pch: &mut [u8]) -> usize {
    v_strip_trailing_whitespace_ascii(pch)
}

/// `&str` convenience wrapper: the prefix up to the last
/// non-ASCII-whitespace character.
#[inline]
pub fn v_strip_trailing_whitespace_ascii_str(s: &str) -> &str {
    let bytes = s.as_bytes();
    let mut t = 0usize;
    for (i, &b) in bytes.iter().enumerate() {
        if !v_isspace(b) {
            t = i + 1;
        }
    }
    &s[..t]
}

/// `V_StrTrim` (lines 405-444): compacts the buffer in place,
/// dropping leading and trailing whitespace and preserving interior
/// whitespace. Returns the new length (C returns `int`).
pub fn v_str_trim(p_str: &mut [u8]) -> usize {
    let mut src = 0usize;
    let mut dst = 0usize;
    while byte_at(p_str, src) != 0 && v_isspace(byte_at(p_str, src)) {
        src += 1;
    }
    let mut last_white_block: Option<usize> = None;
    while byte_at(p_str, src) != 0 {
        let b = byte_at(p_str, src);
        src += 1;
        p_str[dst] = b;
        if v_isspace(b) {
            if last_white_block.is_none() {
                last_white_block = Some(dst);
            }
        } else {
            last_white_block = None;
        }
        dst += 1;
    }
    if dst < p_str.len() {
        p_str[dst] = 0;
    }
    if let Some(block) = last_white_block {
        dst = block;
        p_str[block] = 0;
    }
    dst
}

/// Exact C spelling of [`v_str_trim`].
#[inline]
pub fn V_StrTrim(p_str: &mut [u8]) -> usize {
    v_str_trim(p_str)
}

/// `&str` convenience wrapper for [`v_str_trim`].
#[inline]
pub fn v_str_trim_str(s: &str) -> &str {
    s.trim_matches(|c: char| matches!(c, ' ' | '\t' | '\n' | '\x0B' | '\x0C' | '\r'))
}

// ---------------------------------------------------------------------------
// Integer parsing / formatting (strtools.h lines 72-79 POSIX macros)
// ---------------------------------------------------------------------------

/// Shared scanner for `strtoll`/`strtoull`: skips ASCII whitespace,
/// optional sign, `0x` prefix (base 16 / base 0 with a hex digit
/// following), leading `0` (base 0), then digits in `base`
/// (0 = auto, else 2..=36). Returns `(magnitude, overflowed_u64,
/// negative, any_digits)`; the magnitude saturates at `u64::MAX`.
fn scan_unsigned(s: &[u8], base: u32) -> (u64, bool, bool, bool) {
    debug_assert!(base == 0 || (2..=36).contains(&base));
    if base != 0 && !(2..=36).contains(&base) {
        return (0, false, false, false);
    }
    let eff = &s[..c_len(s)];
    let mut i = 0usize;
    while i < eff.len() && v_isspace(eff[i]) {
        i += 1;
    }
    let mut negative = false;
    if i < eff.len() && (eff[i] == b'+' || eff[i] == b'-') {
        negative = eff[i] == b'-';
        i += 1;
    }
    let digit_val = |b: u8| -> Option<u32> {
        match b {
            b'0'..=b'9' => Some((b - b'0') as u32),
            b'a'..=b'z' => Some((b - b'a') as u32 + 10),
            b'A'..=b'Z' => Some((b - b'A') as u32 + 10),
            _ => None,
        }
    };
    let mut radix = base;
    let hex_follows = i + 2 < eff.len()
        && matches!(eff[i + 2], b'0'..=b'9' | b'a'..=b'f' | b'A'..=b'F');
    if (radix == 0 || radix == 16) && i + 1 < eff.len() && eff[i] == b'0'
        && (eff[i + 1] == b'x' || eff[i + 1] == b'X') && hex_follows
    {
        radix = 16;
        i += 2;
    } else if radix == 0 {
        radix = if i < eff.len() && eff[i] == b'0' { 8 } else { 10 };
    }
    let mut mag: u64 = 0;
    let mut overflow = false;
    let mut any = false;
    while i < eff.len() {
        let Some(d) = digit_val(eff[i]) else { break };
        if d >= radix {
            break;
        }
        any = true;
        let (next, of) = mag
            .checked_mul(radix as u64)
            .and_then(|m| m.checked_add(d as u64))
            .map_or((u64::MAX, true), |m| (m, false));
        if of {
            overflow = true;
        }
        mag = next;
        i += 1;
    }
    (mag, overflow, negative, any)
}

/// `_strtoi64` = `strtoll(s, NULL, base)` (strtools.h line 77):
/// parses a signed integer, clamping to `i64::MIN..=i64::MAX`
/// (`LLONG_MIN`/`LLONG_MAX`) on overflow, `0` when there are no
/// digits. `base` is 0 (auto) or 2..=36.
pub fn v_strtoll(s: &[u8], base: u32) -> i64 {
    let (mag, overflow, negative, any) = scan_unsigned(s, base);
    if !any {
        return 0;
    }
    let limit = if negative {
        (i64::MAX as u64) + 1
    } else {
        i64::MAX as u64
    };
    if overflow || mag > limit {
        return if negative { i64::MIN } else { i64::MAX };
    }
    if negative {
        if mag == (i64::MAX as u64) + 1 {
            i64::MIN
        } else {
            -(mag as i64)
        }
    } else {
        mag as i64
    }
}

/// Exact C spelling of [`v_strtoll`] (`_strtoi64`).
#[inline]
pub fn _strtoi64(s: &[u8], base: u32) -> i64 {
    v_strtoll(s, base)
}

/// `_strtoui64` = `strtoull(s, NULL, base)` (strtools.h line 78):
/// parses an unsigned integer; a leading `-` negates modulo 2^64,
/// overflow yields `u64::MAX`.
pub fn v_strtoull(s: &[u8], base: u32) -> u64 {
    let (mag, overflow, negative, any) = scan_unsigned(s, base);
    if !any {
        return 0;
    }
    if overflow {
        return u64::MAX;
    }
    if negative {
        0u64.wrapping_sub(mag)
    } else {
        mag
    }
}

/// Exact C spelling of [`v_strtoull`] (`_strtoui64`).
#[inline]
pub fn _strtoui64(s: &[u8], base: u32) -> u64 {
    v_strtoull(s, base)
}

/// `_atoi64` = `atoll` (strtools.h line 73): base-10 signed parse,
/// clamped like `strtoll` (glibc `atoll` is `strtoll(..., 10)`).
#[inline]
pub fn v_atoll(s: &[u8]) -> i64 {
    v_strtoll(s, 10)
}

/// Exact C spelling of [`v_atoll`] (`_atoi64`).
#[inline]
pub fn _atoi64(s: &[u8]) -> i64 {
    v_atoll(s)
}

/// `_i64toa(num, buf, base)` (strtools.h line 75): the non-Windows
/// macro is `sprintf(buf, "%lld", num)`, so `base` is ignored and
/// the output is always decimal. Copies into `buf` with a trailing
/// NUL, truncating (NUL always kept when the buffer is non-empty);
/// returns the bytes written excluding the NUL.
pub fn v_i64toa(num: i64, buf: &mut [u8], _base: u32) -> usize {
    if buf.is_empty() {
        return 0;
    }
    let text = num.to_string();
    let bytes = text.as_bytes();
    let n = bytes.len().min(buf.len() - 1);
    buf[..n].copy_from_slice(&bytes[..n]);
    buf[n] = 0;
    n
}

/// Exact C spelling of [`v_i64toa`] (`_i64toa`).
#[inline]
pub fn _i64toa(num: i64, buf: &mut [u8], base: u32) -> usize {
    v_i64toa(num, buf, base)
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn isspace_ascii_set() {
        for b in [b' ', b'\t', b'\n', 0x0B, 0x0C, b'\r'] {
            assert!(v_isspace(b), "{b:#x}");
        }
        for b in [0u8, b'a', 0x85, 0xA0] {
            assert!(!v_isspace(b), "{b:#x}");
        }
        assert!(V_isspace(b'\t'));
    }

    #[test]
    fn strncmp_and_strcmp() {
        assert_eq!(v_strncmp(b"abc", b"abc", 3), 0);
        assert_eq!(v_strncmp(b"abc", b"abd", 3), -1);
        assert_eq!(v_strncmp(b"abd", b"abc", 3), 1);
        assert_eq!(v_strncmp(b"abc", b"abd", 2), 0);
        assert_eq!(v_strncmp(b"abc", b"xyz", 0), 0);
        // stops at shared NUL even though bytes differ after it
        assert_eq!(v_strncmp(b"ab\0x", b"ab\0y", 4), 0);
        // signed char: 0xFF is -1, compares below 'a' (97)
        assert_eq!(v_strncmp(b"\xff", b"a", 1), -1);
        assert_eq!(v_strcmp(b"abc", b"abc"), 0);
        assert_eq!(v_strcmp(b"ab", b"abc"), -99); // NUL vs 'c': 0 - 99
        assert_eq!(V_strcmp(b"b", b"a"), 1);
        // strcmp is UNSIGNED and returns the byte difference: 0xFF < 'a'
        // signed, but 255 - 97 = 158 here (v_strncmp would give -1).
        assert_eq!(v_strcmp(b"\xff", b"a"), 158);
        assert_eq!(v_strcmp(b"a", b"\xff"), -158);
        assert_eq!(v_strlen(b"ab\0cd"), 2);
        assert_eq!(V_strlen(b"abc"), 3);
    }

    #[test]
    fn strnicmp_folds_and_sign() {
        assert_eq!(v_strnicmp(b"AbC", b"aBc", 3), 0);
        assert_eq!(v_strnicmp(b"abc", b"ABD", 3), -1);
        assert_eq!(v_strnicmp(b"ABC", b"abd", 2), 0);
        assert_eq!(v_stricmp(b"HELLO", b"hello"), 0);
        assert_eq!(V_stricmp(b"hello", b"HELLP"), -1);
        // NUL on the shorter side ends the comparison as equal-prefix
        assert_eq!(v_strnicmp(b"ab", b"abc", 10), -1);
        assert_eq!(v_strnicmp(b"", b"", 5), 0);
    }

    #[test]
    fn strnchr_within_n() {
        assert_eq!(v_strnchr(b"abcabc", b'c', 3), Some(2));
        assert_eq!(v_strnchr(b"abcabc", b'c', 2), None);
        assert_eq!(v_strnchr(b"abcabc", b'c', i32::MAX), Some(2));
        assert_eq!(v_strnchr(b"ab\0c", b'c', 10), None);
        assert_eq!(v_strnchr(b"abc", 0, 3), None);
        assert_eq!(v_strnchr(b"abc", b'a', 0), None);
        assert_eq!(V_strnchr(b"abc", b'b', 2), Some(1));
    }

    #[test]
    fn stristr_case_insensitive() {
        assert_eq!(v_stristr(b"xxAbCyy", b"abc"), Some(2));
        assert_eq!(v_stristr(b"xxab", b"ABC"), None);
        assert_eq!(v_stristr(b"", b"a"), None);
        // empty-needle quirk: never matches in C either
        assert_eq!(v_stristr(b"abc", b""), None);
        assert_eq!(v_stristr(b"abc", b""), None);
        assert_eq!(V_stristr(b"aBc", b"BC"), Some(1));
    }

    #[test]
    fn strnistr_budget_quirks() {
        assert_eq!(v_strnistr(b"ab", b"ab", 2), Some(0));
        assert_eq!(v_strnistr(b"ab", b"ab", 1), None);
        assert_eq!(v_strnistr(b"ab", b"a", 1), Some(0));
        assert_eq!(v_strnistr(b"xabc", b"ABC", 4), Some(1));
        assert_eq!(v_strnistr(b"xabc", b"ABC", 3), None);
        assert_eq!(v_strnistr(b"xxabc", b"abc", 5), Some(2));
        assert_eq!(v_strnistr(b"abc", b"abcd", 100), None);
        assert_eq!(v_strnistr(b"abc", b"", 100), None);
        assert_eq!(V_strnistr(b"Ab", b"aB", 2), Some(0));
    }

    #[test]
    fn strncpy_truncates_and_terminates() {
        let mut dest = *b"XXXXX";
        v_strncpy(&mut dest, b"hi", 5);
        assert_eq!(&dest, b"hi\0XX"); // past source NUL untouched

        let mut dest = *b"XXXXX";
        v_strncpy(&mut dest, b"hello", 3);
        assert_eq!(&dest, b"he\0XX");

        let mut dest = *b"XXXXX";
        v_strncpy(&mut dest, b"hello", 1);
        assert_eq!(&dest, b"\0XXXX");

        let mut dest = *b"XXXXX";
        v_strncpy(&mut dest, b"hello", 0);
        assert_eq!(&dest, b"XXXXX");
        V_strncpy(&mut dest, b"ab", 3);
        assert_eq!(&dest[..3], b"ab\0");
    }

    #[test]
    fn strncat_all_limited_and_truncated() {
        let mut dest = *b"ab\0XXXXXXX";
        assert_eq!(v_strncat(&mut dest, b"cd", 10, COPY_ALL_CHARACTERS), 4);
        assert_eq!(&dest[..5], b"abcd\0");

        let mut dest = *b"ab\0XXXXXXX";
        assert_eq!(v_strncat(&mut dest, b"cdef", 10, 2), 4);
        assert_eq!(&dest[..5], b"abcd\0");

        // any value <= -1 means "all"
        let mut dest = *b"ab\0XXXXXXX";
        assert_eq!(v_strncat(&mut dest, b"cd", 10, -5), 4);

        // buffer_size (not slice length) caps the copy, NUL at size-1
        let mut dest = *b"ab\0XXXXXXX";
        assert_eq!(v_strncat(&mut dest, b"cdefgh", 5, COPY_ALL_CHARACTERS), 4);
        assert_eq!(&dest[..5], b"abcd\0");
        assert_eq!(dest[5], b'X');

        // already full: nothing appended
        let mut dest = *b"abcd\0XXXXX";
        assert_eq!(v_strncat(&mut dest, b"zz", 5, COPY_ALL_CHARACTERS), 4);
        assert_eq!(&dest[..5], b"abcd\0");

        // empty source: unchanged
        let mut dest = *b"ab\0XXXXXXX";
        assert_eq!(v_strncat_all(&mut dest, b"", 10), 2);
        assert_eq!(V_strncat(&mut dest, b"!", 10, COPY_ALL_CHARACTERS), 3);
    }

    #[test]
    fn snprintf_formats_and_caps() {
        let mut dest = [b'X'; 16];
        let n = v_snprintf(&mut dest, 16, format_args!("hello {}", 42));
        assert_eq!(n, 8);
        assert_eq!(&dest[..9], b"hello 42\0");

        let mut dest = [b'X'; 16];
        let n = v_snprintf(&mut dest, 5, format_args!("hello world"));
        assert_eq!(n, 4);
        assert_eq!(&dest[..5], b"hell\0");
        assert_eq!(dest[5], b'X'); // beyond dest_len untouched

        // exact fit: 5 chars into a 6-byte buffer is NOT truncated
        let mut dest = [b'X'; 16];
        let (n, trunc) = v_vsnprintf_ret(&mut dest, 6, format_args!("hello"));
        assert_eq!((n, trunc), (5, false));
        assert_eq!(&dest[..6], b"hello\0");

        let mut dest = [b'X'; 16];
        let (n, trunc) = v_vsnprintf_ret(&mut dest, 6, format_args!("hello!"));
        assert_eq!((n, trunc), (5, true));
        assert_eq!(&dest[..6], b"hello\0");

        let mut dest = [b'X'; 4];
        assert_eq!(v_vsnprintf(&mut dest, 4, format_args!("")), 0);
        assert_eq!(dest[0], 0);
        assert_eq!(V_snprintf(&mut dest, 4, format_args!("{}", 7)), 1);
        assert_eq!(V_vsnprintfRet(&mut dest, 4, format_args!("abcdef")), (3, true));
    }

    #[test]
    fn split_basic_and_empty_modes() {
        fn toks(v: Vec<Vec<u8>>) -> Vec<Vec<u8>> { v }
        assert_eq!(toks(v_split_string(b"a,b,c", b",", false)), vec![b"a".to_vec(), b"b".to_vec(), b"c".to_vec()]);
        assert_eq!(toks(v_split_string(b"a,,b", b",", false)), vec![b"a".to_vec(), b"b".to_vec()]);
        assert_eq!(toks(v_split_string(b"a,,b", b",", true)), vec![b"a".to_vec(), b"".to_vec(), b"b".to_vec()]);
        assert_eq!(toks(v_split_string(b",a", b",", false)), vec![b"a".to_vec()]);
        assert_eq!(toks(v_split_string(b",a", b",", true)), vec![b"".to_vec(), b"a".to_vec()]);
        // trailing-separator quirk: no trailing empty token either way
        assert_eq!(toks(v_split_string(b"a,", b",", true)), vec![b"a".to_vec()]);
        assert_eq!(toks(v_split_string(b"a,", b",", false)), vec![b"a".to_vec()]);
        assert!(v_split_string(b"", b",", false).is_empty());
        assert!(v_split_string(b"", b",", true).is_empty());
    }

    #[test]
    fn split_multi_separator_case_and_ties() {
        let toks = |v: Vec<Vec<u8>>| v.iter().map(|t| String::from_utf8_lossy(t).into_owned()).collect::<Vec<_>>();
        // earliest separator wins; separators match case-insensitively
        assert_eq!(toks(v_split_string2(b"a::B;c", &[b"::", b";"], false)), vec!["a", "B", "c"]);
        assert_eq!(toks(v_split_string(b"aXb", b"x", false)), vec!["a", "b"]);
        // tie at same offset: first separator in the list wins
        assert_eq!(toks(v_split_string2(b"xaby", &[b"ab", b"a"], false)), vec!["x", "y"]);
        assert_eq!(toks(v_split_string2(b"xaby", &[b"a", b"ab"], false)), vec!["x", "by"]);
        // empty separator never matches (and cannot loop forever)
        assert_eq!(toks(v_split_string2(b"ab", &[b""], false)), vec!["ab"]);
        assert_eq!(v_split_string_str("a,b,,c", ",", true), vec!["a", "b", "", "c"]);
        assert_eq!(v_split_string2_str("a1b22c", &["22", "1"], false), vec!["a", "b", "c"]);
        assert_eq!(V_SplitString(b"a;b", b";", false).len(), 2);
    }

    #[test]
    fn strip_trailing_whitespace() {
        let mut buf = *b"ab \t\r\n\0zz";
        assert_eq!(v_strip_trailing_whitespace_ascii(&mut buf), 2);
        assert_eq!(buf[2], 0);

        let mut buf = *b"   \0zzzzz";
        assert_eq!(v_strip_trailing_whitespace_ascii(&mut buf), 0);
        assert_eq!(buf[0], 0);

        let mut buf = *b"ab\0   ";
        assert_eq!(v_strip_trailing_whitespace_ascii(&mut buf), 2);

        assert_eq!(v_strip_trailing_whitespace_ascii_str("ab \t "), "ab");
        assert_eq!(v_strip_trailing_whitespace_ascii_str(""), "");
        assert_eq!(V_StripTrailingWhitespaceASCII(&mut buf), 2);
    }

    #[test]
    fn str_trim_both_ends_interior_kept() {
        let mut buf = *b"  a b  \0zz";
        assert_eq!(v_str_trim(&mut buf), 3);
        assert_eq!(&buf[..4], b"a b\0");

        let mut buf = *b"\t x\ty \n\0z";
        assert_eq!(v_str_trim(&mut buf), 3);
        assert_eq!(&buf[..4], b"x\ty\0");

        let mut buf = *b"   \0zzzz";
        assert_eq!(v_str_trim(&mut buf), 0);
        assert_eq!(buf[0], 0);

        let mut buf = *b"a\0zzzzzz";
        assert_eq!(v_str_trim(&mut buf), 1);

        assert_eq!(v_str_trim_str("  hi there  "), "hi there");
        assert_eq!(V_StrTrim(&mut buf), 1);
    }

    #[test]
    fn mem_and_search_aliases() {
        let mut dest = [0u8; 4];
        assert_eq!(v_memcpy(&mut dest, b"ab"), 2);
        assert_eq!(&dest, b"ab\0\0");
        v_memset(&mut dest, b'z', 3);
        assert_eq!(&dest, b"zzz\0");
        assert_eq!(v_memcmp(b"abc", b"abd", 3), -1);
        assert_eq!(v_memcmp(b"abc", b"abc", 3), 0);
        assert_eq!(V_memmove(&mut dest, b"wxyz"), 4);

        assert_eq!(v_strstr(b"hello", b"ell"), Some(1));
        assert_eq!(v_strstr(b"hello", b""), Some(0));
        assert_eq!(v_strstr(b"ab\0cd", b"cd"), None);
        assert_eq!(v_strchr(b"hello", b'l'), Some(2));
        assert_eq!(v_strchr(b"hello", 0), Some(5));
        assert_eq!(v_strchr(b"ab\0c", 0), Some(2)); // terminator, not consumed bytes
        assert_eq!(v_strchr(b"ab", 0), Some(2)); // unterminated slice: len() (NEEDS)
        assert_eq!(V_strchr(b"hello", b'z'), None);
    }

    #[test]
    fn integers_parse_and_format() {
        assert_eq!(v_strtoll(b"  -0x1Fz", 0), -31);
        assert_eq!(v_strtoll(b"010", 0), 8);
        // C strtoll prefix rules: bare "0x" parses as 0, "0x" is not a
        // prefix inside base 8, and with base 16 a following non-hex
        // digit keeps the leading 0 as the value.
        assert_eq!(v_strtoll(b"0x", 0), 0);
        assert_eq!(v_strtoll(b"0x", 16), 0);
        assert_eq!(v_strtoll(b"0x8", 8), 0); // '0' is an octal digit, x stops it
        assert_eq!(v_strtoll(b"0xg", 16), 0);
        // truncation boundary: exactly buffer_len-1 chars is not truncation
        let mut exact = [b'X'; 5];
        assert_eq!(v_vsnprintf_ret(&mut exact, 5, format_args!("abcd")), (4, false));
        assert_eq!(&exact, b"abcd\0");
        assert_eq!(v_strtoll(b"  +42abc", 10), 42);
        assert_eq!(v_strtoll(b"z", 36), 35);
        assert_eq!(v_strtoll(b"abc", 10), 0);
        assert_eq!(v_strtoll(b"-", 10), 0);
        assert_eq!(v_strtoll(b"999999999999999999999", 10), i64::MAX);
        assert_eq!(v_strtoll(b"-999999999999999999999", 10), i64::MIN);
        assert_eq!(v_strtoll(b"-9223372036854775808", 10), i64::MIN);
        assert_eq!(_strtoi64(b"0x10", 16), 16);
        assert_eq!(v_atoll(b"  123xyz"), 123);
        assert_eq!(_atoi64(b"-7"), -7);

        assert_eq!(v_strtoull(b"-1", 10), u64::MAX);
        assert_eq!(v_strtoull(b"18446744073709551615", 10), u64::MAX);
        assert_eq!(v_strtoull(b"99999999999999999999999", 10), u64::MAX);
        assert_eq!(_strtoui64(b" ff", 16), 255);

        let mut buf = [b'X'; 16];
        assert_eq!(v_i64toa(-12345, &mut buf, 10), 6);
        assert_eq!(&buf[..7], b"-12345\0");
        let mut small = [b'X'; 3];
        assert_eq!(_i64toa(12345, &mut small, 16), 2); // POSIX macro: decimal, base ignored
        assert_eq!(&small, b"12\0");
    }
}
