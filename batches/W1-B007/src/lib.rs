//! Port of `xash3d/common/cvardef.h` — console variable definition.
//!
//! Exact port: `#[repr(C)]`, C field names/order/types preserved.
//! No functions, inline helpers or macros (other than the `FCVAR_*`
//! constants) exist in the C header; the include guard (`CVARDEF_H`)
//! is not ported. No dependency types.
//!
//! String-pointer note: in C, `name`/`string` are `char *` (mutable,
//! NUL-terminated, caller-owned). Per the batch rules they are ported
//! as `*const c_char` — this keeps the `#[repr(C)]` layout (size,
//! alignment and field offsets) identical to `*mut c_char` (`const`
//! does not affect pointer layout). Mutating the pointee strings from
//! Rust therefore requires an explicit cast to `*mut c_char` at the
//! call site, which is where the C-side mutability/ownership contract
//! must be honoured. Lifetimes and NUL-termination are not represented
//! in the type; `name`/`string` may be null (see `Default`).
//! `next` keeps the C `struct cvar_s *` mutability as `*mut cvar_t`
//! because the linked-list links are walked and mutated in place.

#![allow(non_camel_case_types)]

use std::os::raw::{c_char, c_int};

/// C: `#define FCVAR_ARCHIVE (1<<0)` — set to cause it to be saved to vars.rc.
pub const FCVAR_ARCHIVE: c_int = 1 << 0;

/// C: `#define FCVAR_USERINFO (1<<1)` — changes the client's info string.
pub const FCVAR_USERINFO: c_int = 1 << 1;

/// C: `#define FCVAR_SERVER (1<<2)` — notifies players when changed.
pub const FCVAR_SERVER: c_int = 1 << 2;

/// C: `#define FCVAR_EXTDLL (1<<3)` — defined by external DLL.
pub const FCVAR_EXTDLL: c_int = 1 << 3;

/// C: `#define FCVAR_CLIENTDLL (1<<4)` — defined by the client dll.
pub const FCVAR_CLIENTDLL: c_int = 1 << 4;

/// C: `#define FCVAR_PROTECTED (1<<5)` — it's a server cvar, but we don't
/// send the data since it's a password, etc. Sends 1 if it's not
/// bland/zero, 0 otherwise as value.
pub const FCVAR_PROTECTED: c_int = 1 << 5;

/// C: `#define FCVAR_SPONLY (1<<6)` — this cvar cannot be changed by
/// clients connected to a multiplayer server.
pub const FCVAR_SPONLY: c_int = 1 << 6;

/// C: `#define FCVAR_PRINTABLEONLY (1<<7)` — this cvar's string cannot
/// contain unprintable characters (e.g. used for player name etc).
pub const FCVAR_PRINTABLEONLY: c_int = 1 << 7;

/// C: `#define FCVAR_UNLOGGED (1<<8)` — if this is a `FCVAR_SERVER`,
/// don't log changes to the log file / console if we are creating a log.
pub const FCVAR_UNLOGGED: c_int = 1 << 8;

/// C: `#define FCVAR_NOEXTRAWHITESPACE (1<<9)` — strip trailing/leading
/// white space from this cvar.
pub const FCVAR_NOEXTRAWHITESPACE: c_int = 1 << 9;

/// C: `typedef struct cvar_s { ... } cvar_t;`
///
/// Fields, in C order: `char *name; char *string; int flags; float value;
/// struct cvar_s *next;`
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct cvar_t {
    /// C: `char *name` — variable name (NUL-terminated; ported as
    /// `*const c_char`, see crate docs).
    pub name: *const c_char,
    /// C: `char *string` — current value as string (NUL-terminated;
    /// ported as `*const c_char`, see crate docs).
    pub string: *const c_char,
    /// C: `int flags` — bitmask of `FCVAR_*` constants.
    pub flags: c_int,
    /// C: `float value` — current value as float (parsed from `string`).
    pub value: f32,
    /// C: `struct cvar_s *next` — next cvar in the linked list, or null.
    pub next: *mut cvar_t,
}

/// Original C struct tag: `struct cvar_s` (same type as `cvar_t`).
pub type cvar_s = cvar_t;
