//! Portability layer from `xash3d/common/port.h` (Linux/x86_64 branch only).
//!
//! Target platform for this batch: Linux, 64-bit. Windows-only, macOS,
//! Haiku, Android, SailfishOS and Emscripten branches of the original
//! header are documented as skipped in `SUMMARY.md` and are not ported.
//!
//! The C header is only typedefs, object-like macros and a few
//! function-like macros. In Rust they become type aliases, `pub const`s
//! and small `#[inline]` generic functions. Calls into libc
//! (`dlopen`/`dlsym`/`dlclose`/`chdir`/`lseek`/`mkdir`, used by the
//! `LoadLibrary`/`GetProcAddress`/`FreeLibrary`/`SetCurrentDirectory`/
//! `tell`/`_mkdir` macros) are NOT ported: zero-deps `std` has no
//! `dlopen`, see NEEDS in `SUMMARY.md`.

#![forbid(unsafe_code)]

/// C: `#define XASH_64BIT` when `__LP64__`/`__LLP64__`/`_WIN64`/
/// `__x86_64__` (non-ILP32)/`_M_X64`/`__aarch64__`/`__powerpc64__` etc.
/// On Linux/x86_64 this is always true; expressed via pointer width so
/// a 32-bit build would still compile with `false`.
pub const XASH_64BIT: bool = cfg!(target_pointer_width = "64");

/// C: `#define ARCH_SUFFIX "64"` if `XASH_64BIT`, else empty.
pub const ARCH_SUFFIX: &str = if cfg!(target_pointer_width = "64") {
    "64"
} else {
    ""
};

/// C: `#define XASH_MOBILE_PLATFORM` for `__ANDROID__`, iOS
/// (`TARGET_OS_IOS`) or `__SAILFISH__`. False on Linux desktop.
pub const XASH_MOBILE_PLATFORM: bool =
    cfg!(any(target_os = "android", target_os = "ios"));

/// C: `#define PATH_SPLITTER "/"` (non-Windows branch; Windows: `"\\"`).
pub const PATH_SPLITTER: &str = "/";

/// C (Linux/ELF `else` branch): `#define OS_LIB_EXT "so"`.
/// macOS would be `"dylib"`, Windows `"dll"` — skipped, see SUMMARY.
pub const OS_LIB_EXT: &str = "so";

/// C (Linux `else` branch): `#define OPEN_COMMAND "xdg-open"`.
/// macOS: `"open"`, Haiku: `"/bin/open"` — skipped.
pub const OPEN_COMMAND: &str = "xdg-open";

/// C (Linux `else` branch):
/// `#define MENUDLL "libxashmenu" ARCH_SUFFIX "." OS_LIB_EXT`.
/// On Linux/x86_64 exactly `"libxashmenu64.so"`.
pub const MENUDLL: &str = if cfg!(target_pointer_width = "64") {
    "libxashmenu64.so"
} else {
    "libxashmenu.so"
};

/// C (Linux `else` branch):
/// `#define CLIENTDLL "client" ARCH_SUFFIX "." OS_LIB_EXT`.
/// Built with `ARCH_SUFFIX`/`OS_LIB_EXT` semantics for the target:
/// on Linux/x86_64 exactly `"client64.so"`.
pub const CLIENTDLL: &str = if cfg!(target_pointer_width = "64") {
    "client64.so"
} else {
    "client.so"
};

/// C (non-Windows, all sub-branches):
/// `#define VGUI_SUPPORT_DLL "libvgui_support." OS_LIB_EXT`.
pub const VGUI_SUPPORT_DLL: &str = "libvgui_support.so";

/// C: `#define O_BINARY 0` and `#define O_TEXT 0` (Windows extensions,
/// both 0 on the non-Windows branch).
pub const O_BINARY: i32 = 0;
/// C: see [`O_BINARY`].
pub const O_TEXT: i32 = 0;

/// Mode argument of the C `_mkdir(x)` macro:
/// `mkdir(x, S_IRWXU | S_IRWXG | S_IROTH | S_IXOTH)` = `0o700|0o070|0o004|0o001`.
/// The `mkdir` call itself is not ported (needs libc, see module docs).
pub const MKDIR_MODE: u32 = 0o775;

/// C fallback (`#ifndef INT_MAX`): `2147483647`.
pub const INT_MAX: i32 = i32::MAX;

/// C fallback (`#ifndef USHRT_MAX`): `65535`.
pub const USHRT_MAX: u16 = u16::MAX;

// ---------------------------------------------------------------------------
// Typedefs, non-Windows branch (lines 117-134 of port.h).
// Note: the header defines no `size_t`/`ssize_t` typedef; those map to
// `usize`/`isize` in Rust core and need no alias here.
// ---------------------------------------------------------------------------

/// C: `typedef unsigned char BYTE;`
pub type BYTE = u8;
/// C: `typedef short int WORD;` — signed in the original (unlike Win32 `WORD`).
pub type WORD = i16;
/// C: `typedef unsigned int DWORD;` — 32-bit on Linux (LP64: `unsigned int` is 32-bit).
pub type DWORD = u32;
/// C: `typedef int LONG;`
pub type LONG = i32;
/// C: `typedef unsigned int ULONG;` — 32-bit on Linux, same as [`DWORD`].
pub type ULONG = u32;
/// C: `typedef int WPARAM;` — signed in the original.
pub type WPARAM = i32;
/// C: `typedef unsigned int LPARAM;`
pub type LPARAM = u32;

/// C: `typedef void* HANDLE;`
pub type HANDLE = *mut core::ffi::c_void;
/// C: `typedef void* HMODULE;`
pub type HMODULE = *mut core::ffi::c_void;
/// C: `typedef void* HINSTANCE;`
pub type HINSTANCE = *mut core::ffi::c_void;

/// C: `typedef char* LPSTR;`
pub type LPSTR = *mut core::ffi::c_char;

/// C: `typedef struct tagPOINT { int x, y; } POINT;`
///
/// `#[repr(C)]` keeps the C layout (`x` at offset 0, `y` at offset 4).
/// No alignment attributes exist in the original header (no
/// `alignas`/`__attribute__((aligned(...)))` anywhere in `port.h`), so
/// none are ported; natural alignment of `i32` applies.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Point {
    /// C: `int x`
    pub x: i32,
    /// C: `int y`
    pub y: i32,
}

/// C name of [`Point`] (`typedef ... POINT`).
pub type POINT = Point;
/// C struct tag name of [`Point`] (`struct tagPOINT`).
#[allow(non_camel_case_types)]
pub type tagPOINT = Point;

// ---------------------------------------------------------------------------
// Function-like macros -> #[inline] functions.
// `likely`/`unlikely` do NOT exist in port.h (no `__builtin_expect`
// anywhere in the file) — nothing to port there. Alignment attributes
// likewise absent. The `_inline`/`__cdecl` macros expand to nothing
// meaningful in Rust and are skipped (see SUMMARY.md).
// ---------------------------------------------------------------------------

/// C: `#define max(a,b) (((a) > (b)) ? (a) : (b))` (non-Windows branch).
///
/// Unlike the C macro this evaluates each argument exactly once and is
/// generically typed, so no double-evaluation side effects.
#[inline]
pub fn max<T: PartialOrd>(a: T, b: T) -> T {
    if a > b {
        a
    } else {
        b
    }
}

/// C: `#define min(a,b) (((a) < (b)) ? (a) : (b))` (non-Windows branch).
#[inline]
pub fn min<T: PartialOrd>(a: T, b: T) -> T {
    if a < b {
        a
    } else {
        b
    }
}
