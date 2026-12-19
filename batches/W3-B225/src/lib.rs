//! PASS 1 port of the vendored MSVC6/Wine `dbghelp.h` (1536 lines,
//! `xash3d/ports/msvc6/dbghelp.h`, Wine LGPL header by Eric Pouech).
//!
//! Ported exactly: every struct (`#[repr(C)]`, field order/types kept),
//! every `#define` constant, every enum, every callback typedef and
//! every function declaration (as `extern "system"` signatures —
//! `WINAPI`/`CALLBACK` are stdcall on 32-bit Windows, plain C on
//! 64-bit; `extern "system"` is that calling convention in Rust).
//!
//! Both conditional worlds of the header are ported: the 32-bit
//! (`_tagADDRESS`, `IMAGEHLP_SYMBOL`, `STACKFRAME`, ...) and the
//! 64-bit (`ADDRESS64`, `IMAGEHLP_SYMBOL64`, `STACKFRAME64`, ...)
//! variants, whose macros the header renames over the 32-bit names
//! under `_IMAGEHLP64`. The macro-renaming layer itself (and the
//! empty SAL annotation macros `__in`/`__out`/... and
//! `IMAGEAPI`/`DBHLPAPI` = `WINAPI`) has no Rust item; see SUMMARY.md.
//!
//! MiniDump section: the C header wraps it in `pshpack4.h`/`poppack.h`,
//! so those structs are `#[repr(C, packed(4))]` (on-disk format).
//! Reading their fields directly is unaligned access — use
//! `core::ptr::addr_of!`.
//!
//! Flexible/trailing `[1]` arrays in C (`Name[1]`, `Modules[1]`, ...)
//! stay `[T; 1]` with a comment.
//!
//! Zero dependencies. Types this header merely *uses* from
//! `windef.h`/`winnt.h`/`winver.h`/`rpcdce.h` are local stubs marked
//! `DEDUP` — integrator: merge with the central types.

#![allow(non_camel_case_types, non_upper_case_globals, non_snake_case, dead_code)]

use core::ffi::c_void;

// ================= DEDUP: base types from windef.h / winnt.h =================

/// DEDUP: C `typedef unsigned long DWORD;`
pub type DWORD = u32;
/// DEDUP: C `typedef unsigned long ULONG;`
pub type ULONG = u32;
/// DEDUP: C `typedef unsigned short WORD;`
pub type WORD = u16;
/// DEDUP: C `typedef unsigned short USHORT;`
pub type USHORT = u16;
/// DEDUP: C `typedef unsigned char BYTE;`
pub type BYTE = u8;
/// DEDUP: C `typedef unsigned char UCHAR;`
pub type UCHAR = u8;
/// DEDUP: C `typedef UCHAR *PUCHAR;`
pub type PUCHAR = *mut UCHAR;
/// DEDUP: C `typedef signed char CHAR;` (MSVC `char` is signed)
pub type CHAR = i8;
/// DEDUP: C `typedef CHAR *PCHAR;`
pub type PCHAR = *mut CHAR;
/// DEDUP: C `typedef CHAR *PSTR;`
pub type PSTR = *mut CHAR;
/// DEDUP: C `typedef const CHAR *PCSTR;`
pub type PCSTR = *const CHAR;
/// DEDUP: C `typedef unsigned short WCHAR;`
pub type WCHAR = u16;
/// DEDUP: C `typedef WCHAR *PWSTR;`
pub type PWSTR = *mut WCHAR;
/// DEDUP: C `typedef const WCHAR *PCWSTR;`
pub type PCWSTR = *const WCHAR;
/// DEDUP: C `typedef WCHAR *PWCHAR;` (used in `MINIDUMP_MODULE_CALLBACK.FullPath`)
pub type PWCHAR = *mut WCHAR;
/// DEDUP: C `typedef unsigned char BOOLEAN;`
pub type BOOLEAN = u8;
/// DEDUP: C `typedef int BOOL;`
pub type BOOL = i32;
/// DEDUP: C `typedef signed long LONG;`
pub type LONG = i32;
/// DEDUP: C `typedef unsigned long long DWORD64;`
pub type DWORD64 = u64;
/// DEDUP: C `typedef unsigned long long ULONG64;`
pub type ULONG64 = u64;
/// DEDUP: C `typedef void *HANDLE;`
pub type HANDLE = *mut c_void;
/// DEDUP: C `typedef struct HINSTANCE__ *HMODULE;`
pub type HMODULE = *mut c_void;
/// DEDUP: C `typedef struct HWND__ *HWND;`
pub type HWND = *mut c_void;
/// DEDUP: C `typedef void *PVOID;`
pub type PVOID = *mut c_void;
/// DEDUP: C `typedef void VOID;`
pub type VOID = c_void;
/// DEDUP: C `typedef DWORD *PDWORD, *LPDWORD;`
pub type PDWORD = *mut DWORD;
/// DEDUP: C `typedef LONG *PLONG;`
pub type PLONG = *mut LONG;
/// DEDUP: C `typedef DWORD64 *PDWORD64;`
pub type PDWORD64 = *mut DWORD64;
/// DEDUP: C `typedef ULONG *PULONG;`
pub type PULONG = *mut ULONG;
/// DEDUP: C `typedef ULONG64 *PULONG64;`
pub type PULONG64 = *mut ULONG64;
/// DEDUP: C `typedef UINT_PTR` (pointer-sized unsigned).
pub type UINT_PTR = usize;
/// DEDUP: C `typedef ULONG_PTR` (pointer-sized unsigned).
pub type ULONG_PTR = usize;
/// DEDUP: C `typedef ULONG_PTR *PULONG_PTR;`
pub type PULONG_PTR = *mut ULONG_PTR;

/// DEDUP: C `struct _LIST_ENTRY` (winnt.h).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct LIST_ENTRY {
    pub Flink: *mut LIST_ENTRY,
    pub Blink: *mut LIST_ENTRY,
}
/// DEDUP: C `typedef LIST_ENTRY *PLIST_ENTRY;`
pub type PLIST_ENTRY = *mut LIST_ENTRY;

/// DEDUP: C `struct _GUID` (rpcdce.h): 4 + 2 + 2 + 8 = 16 bytes.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GUID {
    pub Data1: u32,
    pub Data2: u16,
    pub Data3: u16,
    pub Data4: [u8; 8],
}

/// DEDUP: C `#define MAX_PATH 260` (windef.h). `usize` for array lengths.
pub const MAX_PATH: usize = 260;

/// DEDUP: C `#define EXCEPTION_MAXIMUM_PARAMETERS 15` (winnt.h).
pub const EXCEPTION_MAXIMUM_PARAMETERS: usize = 15;

/// DEDUP (opaque stub): C `IMAGE_NT_HEADERS` (winnt.h) is used here only
/// as `PIMAGE_NT_HEADERS`. Real layout is arch-dependent (union of
/// 32/64 `OptionalHeader`) — integrator must swap in the central type.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct IMAGE_NT_HEADERS {
    _opaque: [u8; 0],
}
/// DEDUP: pointer to the above.
pub type PIMAGE_NT_HEADERS = *mut IMAGE_NT_HEADERS;

/// DEDUP (opaque stub): C `IMAGE_SECTION_HEADER` (winnt.h), pointer-only here.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct IMAGE_SECTION_HEADER {
    _opaque: [u8; 0],
}
/// DEDUP: pointer to the above.
pub type PIMAGE_SECTION_HEADER = *mut IMAGE_SECTION_HEADER;

/// DEDUP (opaque stub): C `IMAGE_FUNCTION_ENTRY` (winnt.h), pointer-only here.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct IMAGE_FUNCTION_ENTRY {
    _opaque: [u8; 0],
}
/// DEDUP: pointer to the above.
pub type PIMAGE_FUNCTION_ENTRY = *mut IMAGE_FUNCTION_ENTRY;

/// DEDUP (opaque stub): C `FPO_DATA` (winnt.h), pointer-only here.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct FPO_DATA {
    _opaque: [u8; 0],
}
/// DEDUP: pointer to the above.
pub type PFPO_DATA = *mut FPO_DATA;

/// DEDUP (opaque stub): C `IMAGE_COFF_SYMBOLS_HEADER` (winnt.h), pointer-only here.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct IMAGE_COFF_SYMBOLS_HEADER {
    _opaque: [u8; 0],
}
/// DEDUP: pointer to the above.
pub type PIMAGE_COFF_SYMBOLS_HEADER = *mut IMAGE_COFF_SYMBOLS_HEADER;

/// DEDUP (opaque stub): C `IMAGE_DEBUG_DIRECTORY` (winnt.h), pointer-only here.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct IMAGE_DEBUG_DIRECTORY {
    _opaque: [u8; 0],
}
/// DEDUP: pointer to the above.
pub type PIMAGE_DEBUG_DIRECTORY = *mut IMAGE_DEBUG_DIRECTORY;

/// DEDUP: C `VS_FIXEDFILEINFO` (winver.h), 13 DWORDs = 52 bytes.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VS_FIXEDFILEINFO {
    pub dwSignature: DWORD,
    pub dwStrucVersion: DWORD,
    pub dwFileVersionMS: DWORD,
    pub dwFileVersionLS: DWORD,
    pub dwProductVersionMS: DWORD,
    pub dwProductVersionLS: DWORD,
    pub dwFileFlagsMask: DWORD,
    pub dwFileFlags: DWORD,
    pub dwFileOS: DWORD,
    pub dwFileType: DWORD,
    pub dwFileSubtype: DWORD,
    pub dwFileDateMS: DWORD,
    pub dwFileDateLS: DWORD,
}

/// DEDUP (opaque stub): C `CONTEXT` (winnt.h) is arch-specific and large;
/// used by value in `MINIDUMP_THREAD_CALLBACK`. Integrator: replace with
/// the real central `CONTEXT` — sizes of structs embedding it change.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct CONTEXT {
    _opaque: [u8; 0],
}

/// DEDUP (opaque stub): C `EXCEPTION_RECORD` (winnt.h), pointer-only here.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct EXCEPTION_RECORD {
    _opaque: [u8; 0],
}

/// DEDUP: C `struct _EXCEPTION_POINTERS` (winnt.h).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct EXCEPTION_POINTERS {
    pub ExceptionRecord: *mut EXCEPTION_RECORD,
    pub ContextRecord: *mut CONTEXT,
}
/// DEDUP: C `typedef EXCEPTION_POINTERS *PEXCEPTION_POINTERS;`
pub type PEXCEPTION_POINTERS = *mut EXCEPTION_POINTERS;

// ================= LOADED_IMAGE =================

/// C: `typedef struct _LOADED_IMAGE { ... } LOADED_IMAGE, *PLOADED_IMAGE;`
#[repr(C)]
#[derive(Clone, Copy)]
pub struct LOADED_IMAGE {
    pub ModuleName: PSTR,
    pub hFile: HANDLE,
    pub MappedAddress: PUCHAR,
    pub FileHeader: PIMAGE_NT_HEADERS,
    pub LastRvaSection: PIMAGE_SECTION_HEADER,
    pub NumberOfSections: ULONG,
    pub Sections: PIMAGE_SECTION_HEADER,
    pub Characteristics: ULONG,
    pub fSystemImage: BOOLEAN,
    pub fDOSImage: BOOLEAN,
    pub fReadOnly: BOOLEAN,
    pub Version: UCHAR,
    pub Links: LIST_ENTRY,
    pub SizeOfImage: ULONG,
}
/// C: `*PLOADED_IMAGE`
pub type PLOADED_IMAGE = *mut LOADED_IMAGE;

// ================= ADDRESS / ADDRESS64 =================

/// C: `typedef enum { AddrMode1616, AddrMode1632, AddrModeReal, AddrModeFlat } ADDRESS_MODE;`
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ADDRESS_MODE {
    AddrMode1616 = 0,
    AddrMode1632 = 1,
    AddrModeReal = 2,
    AddrModeFlat = 3,
}

/// C: `typedef struct _tagADDRESS { DWORD Offset; WORD Segment; ADDRESS_MODE Mode; } ADDRESS, *LPADDRESS;`
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ADDRESS {
    pub Offset: DWORD,
    pub Segment: WORD,
    pub Mode: ADDRESS_MODE,
}
/// C: `*LPADDRESS`
pub type LPADDRESS = *mut ADDRESS;

/// C: `typedef struct _tagADDRESS64 { DWORD64 Offset; WORD Segment; ADDRESS_MODE Mode; } ADDRESS64, *LPADDRESS64;`
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ADDRESS64 {
    pub Offset: DWORD64,
    pub Segment: WORD,
    pub Mode: ADDRESS_MODE,
}
/// C: `*LPADDRESS64`
pub type LPADDRESS64 = *mut ADDRESS64;

// ================= SYMF_* flags =================

/// C: `SYMF_OMAP_GENERATED`
pub const SYMF_OMAP_GENERATED: DWORD = 0x00000001;
/// C: `SYMF_OMAP_MODIFIED`
pub const SYMF_OMAP_MODIFIED: DWORD = 0x00000002;
/// C: `SYMF_USER_GENERATED`
pub const SYMF_USER_GENERATED: DWORD = 0x00000004;
/// C: `SYMF_REGISTER`
pub const SYMF_REGISTER: DWORD = 0x00000008;
/// C: `SYMF_REGREL`
pub const SYMF_REGREL: DWORD = 0x00000010;
/// C: `SYMF_FRAMEREL`
pub const SYMF_FRAMEREL: DWORD = 0x00000020;
/// C: `SYMF_PARAMETER`
pub const SYMF_PARAMETER: DWORD = 0x00000040;
/// C: `SYMF_LOCAL`
pub const SYMF_LOCAL: DWORD = 0x00000080;
/// C: `SYMF_CONSTANT`
pub const SYMF_CONSTANT: DWORD = 0x00000100;
/// C: `SYMF_EXPORT`
pub const SYMF_EXPORT: DWORD = 0x00000200;
/// C: `SYMF_FORWARDER`
pub const SYMF_FORWARDER: DWORD = 0x00000400;
/// C: `SYMF_FUNCTION`
pub const SYMF_FUNCTION: DWORD = 0x00000800;
/// C: `SYMF_VIRTUAL`
pub const SYMF_VIRTUAL: DWORD = 0x00001000;
/// C: `SYMF_THUNK`
pub const SYMF_THUNK: DWORD = 0x00002000;
/// C: `SYMF_TLSREL`
pub const SYMF_TLSREL: DWORD = 0x00004000;

/// C: `typedef enum { SymNone=0, SymCoff, SymCv, SymPdb, SymExport, SymDeferred, SymSym, SymDia, SymVirtual, NumSymTypes } SYM_TYPE;`
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SYM_TYPE {
    SymNone = 0,
    SymCoff = 1,
    SymCv = 2,
    SymPdb = 3,
    SymExport = 4,
    SymDeferred = 5,
    SymSym = 6,
    SymDia = 7,
    SymVirtual = 8,
    NumSymTypes = 9,
}

// ================= IMAGEHLP_SYMBOL* =================

/// C: `typedef struct _IMAGEHLP_SYMBOL { ... CHAR Name[1]; }` — trailing
/// flexible array, kept as `[CHAR; 1]`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct IMAGEHLP_SYMBOL {
    pub SizeOfStruct: DWORD,
    pub Address: DWORD,
    pub Size: DWORD,
    pub Flags: DWORD,
    pub MaxNameLength: DWORD,
    pub Name: [CHAR; 1],
}
/// C: `*PIMAGEHLP_SYMBOL`
pub type PIMAGEHLP_SYMBOL = *mut IMAGEHLP_SYMBOL;

/// C: `typedef struct _IMAGEHLP_SYMBOLW { ... WCHAR Name[1]; }`
#[repr(C)]
#[derive(Clone, Copy)]
pub struct IMAGEHLP_SYMBOLW {
    pub SizeOfStruct: DWORD,
    pub Address: DWORD,
    pub Size: DWORD,
    pub Flags: DWORD,
    pub MaxNameLength: DWORD,
    pub Name: [WCHAR; 1],
}
/// C: `*PIMAGEHLP_SYMBOLW`
pub type PIMAGEHLP_SYMBOLW = *mut IMAGEHLP_SYMBOLW;

/// C: `typedef struct _IMAGEHLP_SYMBOL64 { ... DWORD64 Address; CHAR Name[1]; }`
#[repr(C)]
#[derive(Clone, Copy)]
pub struct IMAGEHLP_SYMBOL64 {
    pub SizeOfStruct: DWORD,
    pub Address: DWORD64,
    pub Size: DWORD,
    pub Flags: DWORD,
    pub MaxNameLength: DWORD,
    pub Name: [CHAR; 1],
}
/// C: `*PIMAGEHLP_SYMBOL64`
pub type PIMAGEHLP_SYMBOL64 = *mut IMAGEHLP_SYMBOL64;

/// C: `typedef struct _IMAGEHLP_SYMBOLW64 { ... }`
#[repr(C)]
#[derive(Clone, Copy)]
pub struct IMAGEHLP_SYMBOLW64 {
    pub SizeOfStruct: DWORD,
    pub Address: DWORD64,
    pub Size: DWORD,
    pub Flags: DWORD,
    pub MaxNameLength: DWORD,
    pub Name: [WCHAR; 1],
}
/// C: `*PIMAGEHLP_SYMBOLW64`
pub type PIMAGEHLP_SYMBOLW64 = *mut IMAGEHLP_SYMBOLW64;

// ================= IMAGEHLP_MODULE* =================

/// C: `typedef struct _IMAGEHLP_MODULE { ... } IMAGEHLP_MODULE, *PIMAGEHLP_MODULE;`
#[repr(C)]
#[derive(Clone, Copy)]
pub struct IMAGEHLP_MODULE {
    pub SizeOfStruct: DWORD,
    pub BaseOfImage: DWORD,
    pub ImageSize: DWORD,
    pub TimeDateStamp: DWORD,
    pub CheckSum: DWORD,
    pub NumSyms: DWORD,
    pub SymType: SYM_TYPE,
    pub ModuleName: [CHAR; 32],
    pub ImageName: [CHAR; 256],
    pub LoadedImageName: [CHAR; 256],
}
/// C: `*PIMAGEHLP_MODULE`
pub type PIMAGEHLP_MODULE = *mut IMAGEHLP_MODULE;

/// C: `typedef struct _IMAGEHLP_MODULEW { ... }`
#[repr(C)]
#[derive(Clone, Copy)]
pub struct IMAGEHLP_MODULEW {
    pub SizeOfStruct: DWORD,
    pub BaseOfImage: DWORD,
    pub ImageSize: DWORD,
    pub TimeDateStamp: DWORD,
    pub CheckSum: DWORD,
    pub NumSyms: DWORD,
    pub SymType: SYM_TYPE,
    pub ModuleName: [WCHAR; 32],
    pub ImageName: [WCHAR; 256],
    pub LoadedImageName: [WCHAR; 256],
}
/// C: `*PIMAGEHLP_MODULEW`
pub type PIMAGEHLP_MODULEW = *mut IMAGEHLP_MODULEW;

/// C: `typedef struct _IMAGEHLP_MODULE64 { ... }`
#[repr(C)]
#[derive(Clone, Copy)]
pub struct IMAGEHLP_MODULE64 {
    pub SizeOfStruct: DWORD,
    pub BaseOfImage: DWORD64,
    pub ImageSize: DWORD,
    pub TimeDateStamp: DWORD,
    pub CheckSum: DWORD,
    pub NumSyms: DWORD,
    pub SymType: SYM_TYPE,
    pub ModuleName: [CHAR; 32],
    pub ImageName: [CHAR; 256],
    pub LoadedImageName: [CHAR; 256],
    pub LoadedPdbName: [CHAR; 256],
    pub CVSig: DWORD,
    pub CVData: [CHAR; MAX_PATH * 3],
    pub PdbSig: DWORD,
    pub PdbSig70: GUID,
    pub PdbAge: DWORD,
    pub PdbUnmatched: BOOL,
    pub DbgUnmatched: BOOL,
    pub LineNumbers: BOOL,
    pub GlobalSymbols: BOOL,
    pub TypeInfo: BOOL,
    pub SourceIndexed: BOOL,
    pub Publics: BOOL,
}
/// C: `*PIMAGEHLP_MODULE64`
pub type PIMAGEHLP_MODULE64 = *mut IMAGEHLP_MODULE64;

/// C: `typedef struct _IMAGEHLP_MODULEW64 { ... }`
#[repr(C)]
#[derive(Clone, Copy)]
pub struct IMAGEHLP_MODULEW64 {
    pub SizeOfStruct: DWORD,
    pub BaseOfImage: DWORD64,
    pub ImageSize: DWORD,
    pub TimeDateStamp: DWORD,
    pub CheckSum: DWORD,
    pub NumSyms: DWORD,
    pub SymType: SYM_TYPE,
    pub ModuleName: [WCHAR; 32],
    pub ImageName: [WCHAR; 256],
    pub LoadedImageName: [WCHAR; 256],
    pub LoadedPdbName: [WCHAR; 256],
    pub CVSig: DWORD,
    pub CVData: [WCHAR; MAX_PATH * 3],
    pub PdbSig: DWORD,
    pub PdbSig70: GUID,
    pub PdbAge: DWORD,
    pub PdbUnmatched: BOOL,
    pub DbgUnmatched: BOOL,
    pub LineNumbers: BOOL,
    pub GlobalSymbols: BOOL,
    pub TypeInfo: BOOL,
    pub SourceIndexed: BOOL,
    pub Publics: BOOL,
}
/// C: `*PIMAGEHLP_MODULEW64`
pub type PIMAGEHLP_MODULEW64 = *mut IMAGEHLP_MODULEW64;

// ================= IMAGEHLP_LINE* / SOURCEFILE* =================

/// C: `typedef struct _IMAGEHLP_LINE { ... } IMAGEHLP_LINE, *PIMAGEHLP_LINE;`
#[repr(C)]
#[derive(Clone, Copy)]
pub struct IMAGEHLP_LINE {
    pub SizeOfStruct: DWORD,
    pub Key: PVOID,
    pub LineNumber: DWORD,
    pub FileName: PCHAR,
    pub Address: DWORD,
}
/// C: `*PIMAGEHLP_LINE`
pub type PIMAGEHLP_LINE = *mut IMAGEHLP_LINE;

/// C: `typedef struct _IMAGEHLP_LINEW { ... }`
#[repr(C)]
#[derive(Clone, Copy)]
pub struct IMAGEHLP_LINEW {
    pub SizeOfStruct: DWORD,
    pub Key: PVOID,
    pub LineNumber: DWORD,
    pub FileName: PWSTR,
    pub Address: DWORD,
}
/// C: `*PIMAGEHLP_LINEW`
pub type PIMAGEHLP_LINEW = *mut IMAGEHLP_LINEW;

/// C: `typedef struct _IMAGEHLP_LINE64 { ... DWORD64 Address; }`
#[repr(C)]
#[derive(Clone, Copy)]
pub struct IMAGEHLP_LINE64 {
    pub SizeOfStruct: DWORD,
    pub Key: PVOID,
    pub LineNumber: DWORD,
    pub FileName: PCHAR,
    pub Address: DWORD64,
}
/// C: `*PIMAGEHLP_LINE64`
pub type PIMAGEHLP_LINE64 = *mut IMAGEHLP_LINE64;

/// C: `typedef struct _IMAGEHLP_LINEW64 { ... }`
#[repr(C)]
#[derive(Clone, Copy)]
pub struct IMAGEHLP_LINEW64 {
    pub SizeOfStruct: DWORD,
    pub Key: PVOID,
    pub LineNumber: DWORD,
    pub FileName: PWSTR,
    pub Address: DWORD64,
}
/// C: `*PIMAGEHLP_LINEW64`
pub type PIMAGEHLP_LINEW64 = *mut IMAGEHLP_LINEW64;

/// C: `typedef struct _SOURCEFILE { DWORD64 ModBase; PCHAR FileName; } SOURCEFILE, *PSOURCEFILE;`
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SOURCEFILE {
    pub ModBase: DWORD64,
    pub FileName: PCHAR,
}
/// C: `*PSOURCEFILE`
pub type PSOURCEFILE = *mut SOURCEFILE;

/// C: `typedef struct _SOURCEFILEW { DWORD64 ModBase; PWSTR FileName; } SOURCEFILEW, *PSOURCEFILEW;`
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SOURCEFILEW {
    pub ModBase: DWORD64,
    pub FileName: PWSTR,
}
/// C: `*PSOURCEFILEW`
pub type PSOURCEFILEW = *mut SOURCEFILEW;

// ================= CBA_* callback enums / events =================

/// C: `CBA_DEFERRED_SYMBOL_LOAD_START`
pub const CBA_DEFERRED_SYMBOL_LOAD_START: DWORD = 0x00000001;
/// C: `CBA_DEFERRED_SYMBOL_LOAD_COMPLETE`
pub const CBA_DEFERRED_SYMBOL_LOAD_COMPLETE: DWORD = 0x00000002;
/// C: `CBA_DEFERRED_SYMBOL_LOAD_FAILURE`
pub const CBA_DEFERRED_SYMBOL_LOAD_FAILURE: DWORD = 0x00000003;
/// C: `CBA_SYMBOLS_UNLOADED`
pub const CBA_SYMBOLS_UNLOADED: DWORD = 0x00000004;
/// C: `CBA_DUPLICATE_SYMBOL`
pub const CBA_DUPLICATE_SYMBOL: DWORD = 0x00000005;
/// C: `CBA_READ_MEMORY`
pub const CBA_READ_MEMORY: DWORD = 0x00000006;
/// C: `CBA_DEFERRED_SYMBOL_LOAD_CANCEL`
pub const CBA_DEFERRED_SYMBOL_LOAD_CANCEL: DWORD = 0x00000007;
/// C: `CBA_SET_OPTIONS`
pub const CBA_SET_OPTIONS: DWORD = 0x00000008;
/// C: `CBA_EVENT`
pub const CBA_EVENT: DWORD = 0x00000010;
/// C: `CBA_DEFERRED_SYMBOL_LOAD_PARTIAL`
pub const CBA_DEFERRED_SYMBOL_LOAD_PARTIAL: DWORD = 0x00000020;
/// C: `CBA_DEBUG_INFO`
pub const CBA_DEBUG_INFO: DWORD = 0x10000000;

/// C: `typedef struct _IMAGEHLP_CBA_READ_MEMORY { DWORD64 addr; PVOID buf; DWORD bytes; DWORD *bytesread; }`
#[repr(C)]
#[derive(Clone, Copy)]
pub struct IMAGEHLP_CBA_READ_MEMORY {
    pub addr: DWORD64,
    pub buf: PVOID,
    pub bytes: DWORD,
    pub bytesread: *mut DWORD,
}
/// C: `*PIMAGEHLP_CBA_READ_MEMORY`
pub type PIMAGEHLP_CBA_READ_MEMORY = *mut IMAGEHLP_CBA_READ_MEMORY;

/// C: anonymous enum `{ sevInfo=0, sevProblem, sevAttn, sevFatal, sevMax }`
/// — plain consts, exact C enumerator names kept.
pub const sevInfo: DWORD = 0;
/// C: `sevProblem`
pub const sevProblem: DWORD = 1;
/// C: `sevAttn`
pub const sevAttn: DWORD = 2;
/// C: `sevFatal`
pub const sevFatal: DWORD = 3;
/// C: `sevMax`
pub const sevMax: DWORD = 4;

/// C: `EVENT_SRCSPEW_START`
pub const EVENT_SRCSPEW_START: DWORD = 100;
/// C: `EVENT_SRCSPEW` (= EVENT_SRCSPEW_START)
pub const EVENT_SRCSPEW: DWORD = 100;
/// C: `EVENT_SRCSPEW_END`
pub const EVENT_SRCSPEW_END: DWORD = 199;

/// C: `typedef struct _IMAGEHLP_CBA_EVENT { DWORD severity; DWORD code; PCHAR desc; PVOID object; }`
#[repr(C)]
#[derive(Clone, Copy)]
pub struct IMAGEHLP_CBA_EVENT {
    pub severity: DWORD,
    pub code: DWORD,
    pub desc: PCHAR,
    pub object: PVOID,
}
/// C: `*PIMAGEHLP_CBA_EVENT`
pub type PIMAGEHLP_CBA_EVENT = *mut IMAGEHLP_CBA_EVENT;

/// C: `typedef struct _IMAGEHLP_CBA_EVENTW { ... PCWSTR desc; ... }`
#[repr(C)]
#[derive(Clone, Copy)]
pub struct IMAGEHLP_CBA_EVENTW {
    pub severity: DWORD,
    pub code: DWORD,
    pub desc: PCWSTR,
    pub object: PVOID,
}
/// C: `*PIMAGEHLP_CBA_EVENTW`
pub type PIMAGEHLP_CBA_EVENTW = *mut IMAGEHLP_CBA_EVENTW;

// ================= IMAGEHLP_DEFERRED_SYMBOL_LOAD* =================

/// C: `typedef struct _IMAGEHLP_DEFERRED_SYMBOL_LOAD { ... }`
#[repr(C)]
#[derive(Clone, Copy)]
pub struct IMAGEHLP_DEFERRED_SYMBOL_LOAD {
    pub SizeOfStruct: DWORD,
    pub BaseOfImage: DWORD,
    pub CheckSum: DWORD,
    pub TimeDateStamp: DWORD,
    pub FileName: [CHAR; MAX_PATH],
    pub Reparse: BOOLEAN,
    pub hFile: HANDLE,
}
/// C: `*PIMAGEHLP_DEFERRED_SYMBOL_LOAD`
pub type PIMAGEHLP_DEFERRED_SYMBOL_LOAD = *mut IMAGEHLP_DEFERRED_SYMBOL_LOAD;

/// C: `typedef struct _IMAGEHLP_DEFERRED_SYMBOL_LOAD64 { ... DWORD Flags; }`
#[repr(C)]
#[derive(Clone, Copy)]
pub struct IMAGEHLP_DEFERRED_SYMBOL_LOAD64 {
    pub SizeOfStruct: DWORD,
    pub BaseOfImage: DWORD64,
    pub CheckSum: DWORD,
    pub TimeDateStamp: DWORD,
    pub FileName: [CHAR; MAX_PATH],
    pub Reparse: BOOLEAN,
    pub hFile: HANDLE,
    pub Flags: DWORD,
}
/// C: `*PIMAGEHLP_DEFERRED_SYMBOL_LOAD64`
pub type PIMAGEHLP_DEFERRED_SYMBOL_LOAD64 = *mut IMAGEHLP_DEFERRED_SYMBOL_LOAD64;

/// C: `typedef struct _IMAGEHLP_DEFERRED_SYMBOL_LOADW64 { ... WCHAR FileName[MAX_PATH+1]; ... }`
#[repr(C)]
#[derive(Clone, Copy)]
pub struct IMAGEHLP_DEFERRED_SYMBOL_LOADW64 {
    pub SizeOfStruct: DWORD,
    pub BaseOfImage: DWORD64,
    pub CheckSum: DWORD,
    pub TimeDateStamp: DWORD,
    pub FileName: [WCHAR; MAX_PATH + 1],
    pub Reparse: BOOLEAN,
    pub hFile: HANDLE,
    pub Flags: DWORD,
}
/// C: `*PIMAGEHLP_DEFERRED_SYMBOL_LOADW64`
pub type PIMAGEHLP_DEFERRED_SYMBOL_LOADW64 = *mut IMAGEHLP_DEFERRED_SYMBOL_LOADW64;

// ================= IMAGEHLP_DUPLICATE_SYMBOL* =================

/// C: `typedef struct _IMAGEHLP_DUPLICATE_SYMBOL { ... PIMAGEHLP_SYMBOL Symbol; ... }`
#[repr(C)]
#[derive(Clone, Copy)]
pub struct IMAGEHLP_DUPLICATE_SYMBOL {
    pub SizeOfStruct: DWORD,
    pub NumberOfDups: DWORD,
    pub Symbol: PIMAGEHLP_SYMBOL,
    pub SelectedSymbol: DWORD,
}
/// C: `*PIMAGEHLP_DUPLICATE_SYMBOL`
pub type PIMAGEHLP_DUPLICATE_SYMBOL = *mut IMAGEHLP_DUPLICATE_SYMBOL;

/// C: `typedef struct _IMAGEHLP_DUPLICATE_SYMBOL64 { ... PIMAGEHLP_SYMBOL64 Symbol; ... }`
#[repr(C)]
#[derive(Clone, Copy)]
pub struct IMAGEHLP_DUPLICATE_SYMBOL64 {
    pub SizeOfStruct: DWORD,
    pub NumberOfDups: DWORD,
    pub Symbol: PIMAGEHLP_SYMBOL64,
    pub SelectedSymbol: DWORD,
}
/// C: `*PIMAGEHLP_DUPLICATE_SYMBOL64`
pub type PIMAGEHLP_DUPLICATE_SYMBOL64 = *mut IMAGEHLP_DUPLICATE_SYMBOL64;

// ================= SYMOPT_* =================

/// C: `SYMOPT_CASE_INSENSITIVE`
pub const SYMOPT_CASE_INSENSITIVE: DWORD = 0x00000001;
/// C: `SYMOPT_UNDNAME`
pub const SYMOPT_UNDNAME: DWORD = 0x00000002;
/// C: `SYMOPT_DEFERRED_LOADS`
pub const SYMOPT_DEFERRED_LOADS: DWORD = 0x00000004;
/// C: `SYMOPT_NO_CPP`
pub const SYMOPT_NO_CPP: DWORD = 0x00000008;
/// C: `SYMOPT_LOAD_LINES`
pub const SYMOPT_LOAD_LINES: DWORD = 0x00000010;
/// C: `SYMOPT_OMAP_FIND_NEAREST`
pub const SYMOPT_OMAP_FIND_NEAREST: DWORD = 0x00000020;
/// C: `SYMOPT_LOAD_ANYTHING`
pub const SYMOPT_LOAD_ANYTHING: DWORD = 0x00000040;
/// C: `SYMOPT_IGNORE_CVREC`
pub const SYMOPT_IGNORE_CVREC: DWORD = 0x00000080;
/// C: `SYMOPT_NO_UNQUALIFIED_LOADS`
pub const SYMOPT_NO_UNQUALIFIED_LOADS: DWORD = 0x00000100;
/// C: `SYMOPT_FAIL_CRITICAL_ERRORS`
pub const SYMOPT_FAIL_CRITICAL_ERRORS: DWORD = 0x00000200;
/// C: `SYMOPT_EXACT_SYMBOLS`
pub const SYMOPT_EXACT_SYMBOLS: DWORD = 0x00000400;
/// C: `SYMOPT_WILD_UNDERSCORE`
pub const SYMOPT_WILD_UNDERSCORE: DWORD = 0x00000800;
/// C: `SYMOPT_USE_DEFAULTS`
pub const SYMOPT_USE_DEFAULTS: DWORD = 0x00001000;
/// C: `SYMOPT_INCLUDE_32BIT_MODULES`
pub const SYMOPT_INCLUDE_32BIT_MODULES: DWORD = 0x00002000;
/// C: `SYMOPT_PUBLICS_ONLY`
pub const SYMOPT_PUBLICS_ONLY: DWORD = 0x00004000;
/// C: `SYMOPT_NO_PUBLICS`
pub const SYMOPT_NO_PUBLICS: DWORD = 0x00008000;
/// C: `SYMOPT_AUTO_PUBLICS`
pub const SYMOPT_AUTO_PUBLICS: DWORD = 0x00010000;
/// C: `SYMOPT_NO_IMAGE_SEARCH`
pub const SYMOPT_NO_IMAGE_SEARCH: DWORD = 0x00020000;
/// C: `SYMOPT_SECURE`
pub const SYMOPT_SECURE: DWORD = 0x00040000;
/// C: `SYMOPT_NO_PROMPTS`
pub const SYMOPT_NO_PROMPTS: DWORD = 0x00080000;
/// C: `SYMOPT_OVERWRITE`
pub const SYMOPT_OVERWRITE: DWORD = 0x00100000;
/// C: `SYMOPT_IGNORE_IMAGEDIR`
pub const SYMOPT_IGNORE_IMAGEDIR: DWORD = 0x00200000;
/// C: `SYMOPT_DEBUG`
pub const SYMOPT_DEBUG: DWORD = 0x80000000;

// ================= IMAGEHLP_STACK_FRAME / CONTEXT / MODLOAD =================

/// C: `typedef struct _IMAGEHLP_STACK_FRAME { ... } IMAGEHLP_STACK_FRAME, *PIMAGEHLP_STACK_FRAME;`
#[repr(C)]
#[derive(Clone, Copy)]
pub struct IMAGEHLP_STACK_FRAME {
    pub InstructionOffset: ULONG64,
    pub ReturnOffset: ULONG64,
    pub FrameOffset: ULONG64,
    pub StackOffset: ULONG64,
    pub BackingStoreOffset: ULONG64,
    pub FuncTableEntry: ULONG64,
    pub Params: [ULONG64; 4],
    pub Reserved: [ULONG64; 5],
    pub Virtual: BOOL,
    pub Reserved2: ULONG,
}
/// C: `*PIMAGEHLP_STACK_FRAME`
pub type PIMAGEHLP_STACK_FRAME = *mut IMAGEHLP_STACK_FRAME;

/// C: `typedef VOID IMAGEHLP_CONTEXT, *PIMAGEHLP_CONTEXT;` — `VOID` is
/// `void`, so the value type is `c_void` and the pointer is `*mut c_void`.
pub type IMAGEHLP_CONTEXT = VOID;
/// C: `*PIMAGEHLP_CONTEXT` (= `void*`)
pub type PIMAGEHLP_CONTEXT = *mut IMAGEHLP_CONTEXT;

/// C: `DBHHEADER_DEBUGDIRS 0x1`
pub const DBHHEADER_DEBUGDIRS: DWORD = 0x1;

/// C: `typedef struct _DBGHELP_MODLOAD_DATA { DWORD ssize; DWORD ssig; PVOID data; DWORD size; DWORD flags; } MODLOAD_DATA, *PMODLOAD_DATA;`
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MODLOAD_DATA {
    pub ssize: DWORD,
    pub ssig: DWORD,
    pub data: PVOID,
    pub size: DWORD,
    pub flags: DWORD,
}
/// C: `*PMODLOAD_DATA`
pub type PMODLOAD_DATA = *mut MODLOAD_DATA;

// ================= MiniDump (pshpack4: repr(C, packed(4))) =================

/// C: `MINIDUMP_SIGNATURE 0x504D444D /* 'MDMP' */`
pub const MINIDUMP_SIGNATURE: DWORD = 0x504D444D;
/// C: `MINIDUMP_VERSION (42899)`
pub const MINIDUMP_VERSION: DWORD = 42899;

/// C: `typedef DWORD RVA;`
pub type RVA = DWORD;
/// C: `typedef ULONG64 RVA64;`
pub type RVA64 = ULONG64;

/// C: `typedef enum _MINIDUMP_TYPE { ... } MINIDUMP_TYPE;` — bit flags,
/// combined by callers (`MiniDumpWithFullMemory | MiniDumpWithHandleData`),
/// so a `u32` alias + exact enumerator consts (winapi-rs style).
pub type MINIDUMP_TYPE = u32;
/// C: `MiniDumpNormal = 0x0000`
pub const MiniDumpNormal: MINIDUMP_TYPE = 0x0000;
/// C: `MiniDumpWithDataSegs = 0x0001`
pub const MiniDumpWithDataSegs: MINIDUMP_TYPE = 0x0001;
/// C: `MiniDumpWithFullMemory = 0x0002`
pub const MiniDumpWithFullMemory: MINIDUMP_TYPE = 0x0002;
/// C: `MiniDumpWithHandleData = 0x0004`
pub const MiniDumpWithHandleData: MINIDUMP_TYPE = 0x0004;
/// C: `MiniDumpFilterMemory = 0x0008`
pub const MiniDumpFilterMemory: MINIDUMP_TYPE = 0x0008;
/// C: `MiniDumpScanMemory = 0x0010`
pub const MiniDumpScanMemory: MINIDUMP_TYPE = 0x0010;
/// C: `MiniDumpWithUnloadedModules = 0x0020`
pub const MiniDumpWithUnloadedModules: MINIDUMP_TYPE = 0x0020;
/// C: `MiniDumpWithIndirectlyReferencedMemory = 0x0040`
pub const MiniDumpWithIndirectlyReferencedMemory: MINIDUMP_TYPE = 0x0040;
/// C: `MiniDumpFilterModulePaths = 0x0080`
pub const MiniDumpFilterModulePaths: MINIDUMP_TYPE = 0x0080;
/// C: `MiniDumpWithProcessThreadData = 0x0100`
pub const MiniDumpWithProcessThreadData: MINIDUMP_TYPE = 0x0100;
/// C: `MiniDumpWithPrivateReadWriteMemory = 0x0200`
pub const MiniDumpWithPrivateReadWriteMemory: MINIDUMP_TYPE = 0x0200;
/// C: `MiniDumpWithoutOptionalData = 0x0400`
pub const MiniDumpWithoutOptionalData: MINIDUMP_TYPE = 0x0400;
/// C: `MiniDumpWithFullMemoryInfo = 0x0800`
pub const MiniDumpWithFullMemoryInfo: MINIDUMP_TYPE = 0x0800;
/// C: `MiniDumpWithThreadInfo = 0x1000`
pub const MiniDumpWithThreadInfo: MINIDUMP_TYPE = 0x1000;
/// C: `MiniDumpWithCodeSegs = 0x2000`
pub const MiniDumpWithCodeSegs: MINIDUMP_TYPE = 0x2000;

/// C: `typedef enum _MINIDUMP_CALLBACK_TYPE { ModuleCallback, ThreadCallback, ThreadExCallback, IncludeThreadCallback, IncludeModuleCallback, MemoryCallback } MINIDUMP_CALLBACK_TYPE;`
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MINIDUMP_CALLBACK_TYPE {
    ModuleCallback = 0,
    ThreadCallback = 1,
    ThreadExCallback = 2,
    IncludeThreadCallback = 3,
    IncludeModuleCallback = 4,
    MemoryCallback = 5,
}

/// C: `typedef ULONG64 RVA64` section struct (packed4).
/// `typedef struct _MINIDUMP_THREAD_CALLBACK { ... }`
#[repr(C, packed(4))]
#[derive(Clone, Copy)]
pub struct MINIDUMP_THREAD_CALLBACK {
    pub ThreadId: ULONG,
    pub ThreadHandle: HANDLE,
    pub Context: CONTEXT,
    pub SizeOfContext: ULONG,
    pub StackBase: ULONG64,
    pub StackEnd: ULONG64,
}
/// C: `*PMINIDUMP_THREAD_CALLBACK`
pub type PMINIDUMP_THREAD_CALLBACK = *mut MINIDUMP_THREAD_CALLBACK;

/// C: `typedef struct _MINIDUMP_THREAD_EX_CALLBACK { ... }`
#[repr(C, packed(4))]
#[derive(Clone, Copy)]
pub struct MINIDUMP_THREAD_EX_CALLBACK {
    pub ThreadId: ULONG,
    pub ThreadHandle: HANDLE,
    pub Context: CONTEXT,
    pub SizeOfContext: ULONG,
    pub StackBase: ULONG64,
    pub StackEnd: ULONG64,
    pub BackingStoreBase: ULONG64,
    pub BackingStoreEnd: ULONG64,
}
/// C: `*PMINIDUMP_THREAD_EX_CALLBACK`
pub type PMINIDUMP_THREAD_EX_CALLBACK = *mut MINIDUMP_THREAD_EX_CALLBACK;

/// C: `typedef struct _MINIDUMP_INCLUDE_THREAD_CALLBACK { ULONG ThreadId; }`
#[repr(C, packed(4))]
#[derive(Clone, Copy)]
pub struct MINIDUMP_INCLUDE_THREAD_CALLBACK {
    pub ThreadId: ULONG,
}
/// C: `*PMINIDUMP_INCLUDE_THREAD_CALLBACK`
pub type PMINIDUMP_INCLUDE_THREAD_CALLBACK = *mut MINIDUMP_INCLUDE_THREAD_CALLBACK;

/// C: `typedef enum _THREAD_WRITE_FLAGS { ... } THREAD_WRITE_FLAGS;` — flags.
pub type THREAD_WRITE_FLAGS = u32;
/// C: `ThreadWriteThread = 0x0001`
pub const ThreadWriteThread: THREAD_WRITE_FLAGS = 0x0001;
/// C: `ThreadWriteStack = 0x0002`
pub const ThreadWriteStack: THREAD_WRITE_FLAGS = 0x0002;
/// C: `ThreadWriteContext = 0x0004`
pub const ThreadWriteContext: THREAD_WRITE_FLAGS = 0x0004;
/// C: `ThreadWriteBackingStore = 0x0008`
pub const ThreadWriteBackingStore: THREAD_WRITE_FLAGS = 0x0008;
/// C: `ThreadWriteInstructionWindow = 0x0010`
pub const ThreadWriteInstructionWindow: THREAD_WRITE_FLAGS = 0x0010;
/// C: `ThreadWriteThreadData = 0x0020`
pub const ThreadWriteThreadData: THREAD_WRITE_FLAGS = 0x0020;
/// C: `ThreadWriteThreadInfo = 0x0040`
pub const ThreadWriteThreadInfo: THREAD_WRITE_FLAGS = 0x0040;

/// C: `typedef struct _MINIDUMP_MODULE_CALLBACK { ... }`
#[repr(C, packed(4))]
#[derive(Clone, Copy)]
pub struct MINIDUMP_MODULE_CALLBACK {
    pub FullPath: PWCHAR,
    pub BaseOfImage: ULONG64,
    pub SizeOfImage: ULONG,
    pub CheckSum: ULONG,
    pub TimeDateStamp: ULONG,
    pub VersionInfo: VS_FIXEDFILEINFO,
    pub CvRecord: PVOID,
    pub SizeOfCvRecord: ULONG,
    pub MiscRecord: PVOID,
    pub SizeOfMiscRecord: ULONG,
}
/// C: `*PMINIDUMP_MODULE_CALLBACK`
pub type PMINIDUMP_MODULE_CALLBACK = *mut MINIDUMP_MODULE_CALLBACK;

/// C: `typedef struct _MINIDUMP_INCLUDE_MODULE_CALLBACK { ULONG64 BaseOfImage; }`
#[repr(C, packed(4))]
#[derive(Clone, Copy)]
pub struct MINIDUMP_INCLUDE_MODULE_CALLBACK {
    pub BaseOfImage: ULONG64,
}
/// C: `*PMINIDUMP_INCLUDE_MODULE_CALLBACK`
pub type PMINIDUMP_INCLUDE_MODULE_CALLBACK = *mut MINIDUMP_INCLUDE_MODULE_CALLBACK;

/// C: `typedef enum _MODULE_WRITE_FLAGS { ... } MODULE_WRITE_FLAGS;` — flags.
pub type MODULE_WRITE_FLAGS = u32;
/// C: `ModuleWriteModule = 0x0001`
pub const ModuleWriteModule: MODULE_WRITE_FLAGS = 0x0001;
/// C: `ModuleWriteDataSeg = 0x0002`
pub const ModuleWriteDataSeg: MODULE_WRITE_FLAGS = 0x0002;
/// C: `ModuleWriteMiscRecord = 0x0004`
pub const ModuleWriteMiscRecord: MODULE_WRITE_FLAGS = 0x0004;
/// C: `ModuleWriteCvRecord = 0x0008`
pub const ModuleWriteCvRecord: MODULE_WRITE_FLAGS = 0x0008;
/// C: `ModuleReferencedByMemory = 0x0010`
pub const ModuleReferencedByMemory: MODULE_WRITE_FLAGS = 0x0010;
/// C: `ModuleWriteTlsData = 0x0020`
pub const ModuleWriteTlsData: MODULE_WRITE_FLAGS = 0x0020;
/// C: `ModuleWriteCodeSegs = 0x0040`
pub const ModuleWriteCodeSegs: MODULE_WRITE_FLAGS = 0x0040;

/// Anonymous union inside `MINIDUMP_CALLBACK_INPUT` (C `DUMMYUNIONNAME`).
/// Invented Rust type name; field name kept as in C.
#[repr(C)]
#[derive(Clone, Copy)]
pub union MINIDUMP_CALLBACK_INPUT_UNION {
    pub Thread: MINIDUMP_THREAD_CALLBACK,
    pub ThreadEx: MINIDUMP_THREAD_EX_CALLBACK,
    pub Module: MINIDUMP_MODULE_CALLBACK,
    pub IncludeThread: MINIDUMP_INCLUDE_THREAD_CALLBACK,
    pub IncludeModule: MINIDUMP_INCLUDE_MODULE_CALLBACK,
}

/// C: `typedef struct _MINIDUMP_CALLBACK_INPUT { ULONG ProcessId; HANDLE ProcessHandle; ULONG CallbackType; union {...} DUMMYUNIONNAME; }`
/// (`CallbackType` is `ULONG` in C, not `MINIDUMP_CALLBACK_TYPE`.)
#[repr(C, packed(4))]
#[derive(Clone, Copy)]
pub struct MINIDUMP_CALLBACK_INPUT {
    pub ProcessId: ULONG,
    pub ProcessHandle: HANDLE,
    pub CallbackType: ULONG,
    pub DUMMYUNIONNAME: MINIDUMP_CALLBACK_INPUT_UNION,
}
/// C: `*PMINIDUMP_CALLBACK_INPUT`
pub type PMINIDUMP_CALLBACK_INPUT = *mut MINIDUMP_CALLBACK_INPUT;

/// Anonymous struct inside `MINIDUMP_CALLBACK_OUTPUT` union (C
/// `DUMMYSTRUCTNAME`). Invented Rust type name.
#[repr(C, packed(4))]
#[derive(Clone, Copy)]
pub struct MINIDUMP_CALLBACK_OUTPUT_DUMMYSTRUCTNAME {
    pub MemoryBase: ULONG64,
    pub MemorySize: ULONG,
}

/// Anonymous union inside `MINIDUMP_CALLBACK_OUTPUT` (C `DUMMYUNIONNAME`).
#[repr(C)]
#[derive(Clone, Copy)]
pub union MINIDUMP_CALLBACK_OUTPUT_UNION {
    pub ModuleWriteFlags: ULONG,
    pub ThreadWriteFlags: ULONG,
    pub DUMMYSTRUCTNAME: MINIDUMP_CALLBACK_OUTPUT_DUMMYSTRUCTNAME,
}

/// C: `typedef struct _MINIDUMP_CALLBACK_OUTPUT { union {...} DUMMYUNIONNAME; }`
#[repr(C, packed(4))]
#[derive(Clone, Copy)]
pub struct MINIDUMP_CALLBACK_OUTPUT {
    pub DUMMYUNIONNAME: MINIDUMP_CALLBACK_OUTPUT_UNION,
}
/// C: `*PMINIDUMP_CALLBACK_OUTPUT`
pub type PMINIDUMP_CALLBACK_OUTPUT = *mut MINIDUMP_CALLBACK_OUTPUT;

/// C: `typedef BOOL (WINAPI* MINIDUMP_CALLBACK_ROUTINE)(PVOID, const PMINIDUMP_CALLBACK_INPUT, PMINIDUMP_CALLBACK_OUTPUT);`
pub type MINIDUMP_CALLBACK_ROUTINE = Option<
    extern "system" fn(
        PVOID,
        *const MINIDUMP_CALLBACK_INPUT,
        *mut MINIDUMP_CALLBACK_OUTPUT,
    ) -> BOOL,
>;

/// C: `typedef struct _MINIDUMP_CALLBACK_INFORMATION { MINIDUMP_CALLBACK_ROUTINE CallbackRoutine; void* CallbackParam; }`
#[repr(C, packed(4))]
#[derive(Clone, Copy)]
pub struct MINIDUMP_CALLBACK_INFORMATION {
    pub CallbackRoutine: MINIDUMP_CALLBACK_ROUTINE,
    pub CallbackParam: *mut c_void,
}
/// C: `*PMINIDUMP_CALLBACK_INFORMATION`
pub type PMINIDUMP_CALLBACK_INFORMATION = *mut MINIDUMP_CALLBACK_INFORMATION;

/// C: `typedef struct _MINIDUMP_LOCATION_DESCRIPTOR { ULONG DataSize; RVA Rva; }`
#[repr(C, packed(4))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MINIDUMP_LOCATION_DESCRIPTOR {
    pub DataSize: ULONG,
    pub Rva: RVA,
}

/// C: `typedef struct _MINIDUMP_LOCATION_DESCRIPTOR64 { ULONG64 DataSize; RVA64 Rva; }`
#[repr(C, packed(4))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MINIDUMP_LOCATION_DESCRIPTOR64 {
    pub DataSize: ULONG64,
    pub Rva: RVA64,
}

/// C: `typedef struct _MINIDUMP_DIRECTORY { ULONG StreamType; MINIDUMP_LOCATION_DESCRIPTOR Location; }`
#[repr(C, packed(4))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MINIDUMP_DIRECTORY {
    pub StreamType: ULONG,
    pub Location: MINIDUMP_LOCATION_DESCRIPTOR,
}
/// C: `*PMINIDUMP_DIRECTORY`
pub type PMINIDUMP_DIRECTORY = *mut MINIDUMP_DIRECTORY;

/// C: `typedef struct _MINIDUMP_EXCEPTION { ... ULONG64 ExceptionInformation[EXCEPTION_MAXIMUM_PARAMETERS]; }`
#[repr(C, packed(4))]
#[derive(Clone, Copy)]
pub struct MINIDUMP_EXCEPTION {
    pub ExceptionCode: ULONG,
    pub ExceptionFlags: ULONG,
    pub ExceptionRecord: ULONG64,
    pub ExceptionAddress: ULONG64,
    pub NumberParameters: ULONG,
    pub __unusedAlignment: ULONG,
    pub ExceptionInformation: [ULONG64; EXCEPTION_MAXIMUM_PARAMETERS],
}
/// C: `*PMINIDUMP_EXCEPTION`
pub type PMINIDUMP_EXCEPTION = *mut MINIDUMP_EXCEPTION;

/// C: `typedef struct _MINIDUMP_EXCEPTION_INFORMATION { DWORD ThreadId; PEXCEPTION_POINTERS ExceptionPointers; BOOL ClientPointers; }`
#[repr(C, packed(4))]
#[derive(Clone, Copy)]
pub struct MINIDUMP_EXCEPTION_INFORMATION {
    pub ThreadId: DWORD,
    pub ExceptionPointers: PEXCEPTION_POINTERS,
    pub ClientPointers: BOOL,
}
/// C: `*PMINIDUMP_EXCEPTION_INFORMATION`
pub type PMINIDUMP_EXCEPTION_INFORMATION = *mut MINIDUMP_EXCEPTION_INFORMATION;

/// C: `typedef struct MINIDUMP_EXCEPTION_STREAM { ULONG ThreadId; ULONG __alignment; MINIDUMP_EXCEPTION ExceptionRecord; MINIDUMP_LOCATION_DESCRIPTOR ThreadContext; }`
#[repr(C, packed(4))]
#[derive(Clone, Copy)]
pub struct MINIDUMP_EXCEPTION_STREAM {
    pub ThreadId: ULONG,
    pub __alignment: ULONG,
    pub ExceptionRecord: MINIDUMP_EXCEPTION,
    pub ThreadContext: MINIDUMP_LOCATION_DESCRIPTOR,
}
/// C: `*PMINIDUMP_EXCEPTION_STREAM`
pub type PMINIDUMP_EXCEPTION_STREAM = *mut MINIDUMP_EXCEPTION_STREAM;

/// Anonymous union inside `MINIDUMP_HEADER` (C `DUMMYUNIONNAME`):
/// `Reserved`/`TimeDateStamp`, both DWORD.
#[repr(C)]
#[derive(Clone, Copy)]
pub union MINIDUMP_HEADER_UNION {
    pub Reserved: DWORD,
    pub TimeDateStamp: DWORD,
}

/// C: `typedef struct _MINIDUMP_HEADER { ... union { DWORD Reserved; DWORD TimeDateStamp; } DUMMYUNIONNAME; ULONG64 Flags; }`
#[repr(C, packed(4))]
#[derive(Clone, Copy)]
pub struct MINIDUMP_HEADER {
    pub Signature: DWORD,
    pub Version: DWORD,
    pub NumberOfStreams: DWORD,
    pub StreamDirectoryRva: RVA,
    pub CheckSum: DWORD,
    pub DUMMYUNIONNAME: MINIDUMP_HEADER_UNION,
    pub Flags: ULONG64,
}
/// C: `*PMINIDUMP_HEADER`
pub type PMINIDUMP_HEADER = *mut MINIDUMP_HEADER;

/// C: `typedef struct _MINIDUMP_MEMORY_DESCRIPTOR { ULONG64 StartOfMemoryRange; MINIDUMP_LOCATION_DESCRIPTOR Memory; }`
#[repr(C, packed(4))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MINIDUMP_MEMORY_DESCRIPTOR {
    pub StartOfMemoryRange: ULONG64,
    pub Memory: MINIDUMP_LOCATION_DESCRIPTOR,
}
/// C: `*PMINIDUMP_MEMORY_DESCRIPTOR`
pub type PMINIDUMP_MEMORY_DESCRIPTOR = *mut MINIDUMP_MEMORY_DESCRIPTOR;

/// C: `typedef struct _MINIDUMP_MEMORY_LIST { ULONG NumberOfMemoryRanges; MINIDUMP_MEMORY_DESCRIPTOR MemoryRanges[1]; }`
/// — trailing variable array kept as `[T; 1]` (C FIXME).
#[repr(C, packed(4))]
#[derive(Clone, Copy)]
pub struct MINIDUMP_MEMORY_LIST {
    pub NumberOfMemoryRanges: ULONG,
    pub MemoryRanges: [MINIDUMP_MEMORY_DESCRIPTOR; 1],
}
/// C: `*PMINIDUMP_MEMORY_LIST`
pub type PMINIDUMP_MEMORY_LIST = *mut MINIDUMP_MEMORY_LIST;

/// C: `MINIDUMP_MISC1_PROCESS_ID 0x00000001`
pub const MINIDUMP_MISC1_PROCESS_ID: ULONG = 0x00000001;
/// C: `MINIDUMP_MISC1_PROCESS_TIMES 0x00000002`
pub const MINIDUMP_MISC1_PROCESS_TIMES: ULONG = 0x00000002;

/// C: `typedef struct _MINIDUMP_MISC_INFO { ULONG SizeOfInfo; ULONG Flags1; ULONG ProcessId; ULONG ProcessCreateTime; ULONG ProcessUserTime; ULONG ProcessKernelTime; }`
#[repr(C, packed(4))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MINIDUMP_MISC_INFO {
    pub SizeOfInfo: ULONG,
    pub Flags1: ULONG,
    pub ProcessId: ULONG,
    pub ProcessCreateTime: ULONG,
    pub ProcessUserTime: ULONG,
    pub ProcessKernelTime: ULONG,
}
/// C: `*PMINIDUMP_MISC_INFO`
pub type PMINIDUMP_MISC_INFO = *mut MINIDUMP_MISC_INFO;

/// C: `typedef struct _MINIDUMP_MODULE { ... }`
#[repr(C, packed(4))]
#[derive(Clone, Copy)]
pub struct MINIDUMP_MODULE {
    pub BaseOfImage: ULONG64,
    pub SizeOfImage: ULONG,
    pub CheckSum: ULONG,
    pub TimeDateStamp: ULONG,
    pub ModuleNameRva: RVA,
    pub VersionInfo: VS_FIXEDFILEINFO,
    pub CvRecord: MINIDUMP_LOCATION_DESCRIPTOR,
    pub MiscRecord: MINIDUMP_LOCATION_DESCRIPTOR,
    pub Reserved0: ULONG64,
    pub Reserved1: ULONG64,
}
/// C: `*PMINIDUMP_MODULE`
pub type PMINIDUMP_MODULE = *mut MINIDUMP_MODULE;

/// C: `typedef struct _MINIDUMP_MODULE_LIST { ULONG NumberOfModules; MINIDUMP_MODULE Modules[1]; }`
#[repr(C, packed(4))]
#[derive(Clone, Copy)]
pub struct MINIDUMP_MODULE_LIST {
    pub NumberOfModules: ULONG,
    pub Modules: [MINIDUMP_MODULE; 1],
}
/// C: `*PMINIDUMP_MODULE_LIST`
pub type PMINIDUMP_MODULE_LIST = *mut MINIDUMP_MODULE_LIST;

/// C: `typedef struct _MINIDUMP_STRING { ULONG Length; WCHAR Buffer[1]; }`
#[repr(C, packed(4))]
#[derive(Clone, Copy)]
pub struct MINIDUMP_STRING {
    pub Length: ULONG,
    pub Buffer: [WCHAR; 1],
}
/// C: `*PMINIDUMP_STRING`
pub type PMINIDUMP_STRING = *mut MINIDUMP_STRING;

/// Anonymous structs inside `MINIDUMP_SYSTEM_INFO` unions (C
/// `DUMMYSTRUCTNAME`). Invented Rust type names.
#[repr(C, packed(4))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MINIDUMP_SYSTEM_INFO_DUMMYSTRUCTNAME {
    pub NumberOfProcessors: UCHAR,
    pub ProductType: UCHAR,
}
/// C: anonymous union `{ USHORT Reserved0; struct {...} DUMMYSTRUCTNAME; }`
#[repr(C)]
#[derive(Clone, Copy)]
pub union MINIDUMP_SYSTEM_INFO_UNION {
    pub Reserved0: USHORT,
    pub DUMMYSTRUCTNAME: MINIDUMP_SYSTEM_INFO_DUMMYSTRUCTNAME,
}

/// Anonymous struct inside the second `MINIDUMP_SYSTEM_INFO` union.
#[repr(C, packed(4))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MINIDUMP_SYSTEM_INFO_DUMMYSTRUCTNAME1 {
    pub SuiteMask: USHORT,
    pub Reserved2: USHORT,
}
/// C: anonymous union `{ ULONG Reserved1; struct {...} DUMMYSTRUCTNAME; }` (`DUMMYUNIONNAME1`)
#[repr(C)]
#[derive(Clone, Copy)]
pub union MINIDUMP_SYSTEM_INFO_UNION1 {
    pub Reserved1: ULONG,
    pub DUMMYSTRUCTNAME: MINIDUMP_SYSTEM_INFO_DUMMYSTRUCTNAME1,
}

/// `X86CpuInfo` member struct of `union _CPU_INFORMATION` (invented name).
#[repr(C, packed(4))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MINIDUMP_CPU_X86_INFO {
    pub VendorId: [ULONG; 3],
    pub VersionInformation: ULONG,
    pub FeatureInformation: ULONG,
    pub AMDExtendedCpuFeatures: ULONG,
}
/// `OtherCpuInfo` member struct of `union _CPU_INFORMATION` (invented name).
#[repr(C, packed(4))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MINIDUMP_CPU_OTHER_INFO {
    pub ProcessorFeatures: [ULONG64; 2],
}
/// C: `union _CPU_INFORMATION { X86CpuInfo; OtherCpuInfo; }` (field `Cpu`)
#[repr(C)]
#[derive(Clone, Copy)]
pub union _CPU_INFORMATION {
    pub X86CpuInfo: MINIDUMP_CPU_X86_INFO,
    pub OtherCpuInfo: MINIDUMP_CPU_OTHER_INFO,
}

/// C: `typedef struct _MINIDUMP_SYSTEM_INFO { ... }`
#[repr(C, packed(4))]
#[derive(Clone, Copy)]
pub struct MINIDUMP_SYSTEM_INFO {
    pub ProcessorArchitecture: USHORT,
    pub ProcessorLevel: USHORT,
    pub ProcessorRevision: USHORT,
    pub DUMMYUNIONNAME: MINIDUMP_SYSTEM_INFO_UNION,
    pub MajorVersion: ULONG,
    pub MinorVersion: ULONG,
    pub BuildNumber: ULONG,
    pub PlatformId: ULONG,
    pub CSDVersionRva: RVA,
    pub DUMMYUNIONNAME1: MINIDUMP_SYSTEM_INFO_UNION1,
    pub Cpu: _CPU_INFORMATION,
}
/// C: `*PMINIDUMP_SYSTEM_INFO`
pub type PMINIDUMP_SYSTEM_INFO = *mut MINIDUMP_SYSTEM_INFO;

/// C: `typedef struct _MINIDUMP_THREAD { ... }`
#[repr(C, packed(4))]
#[derive(Clone, Copy)]
pub struct MINIDUMP_THREAD {
    pub ThreadId: ULONG,
    pub SuspendCount: ULONG,
    pub PriorityClass: ULONG,
    pub Priority: ULONG,
    pub Teb: ULONG64,
    pub Stack: MINIDUMP_MEMORY_DESCRIPTOR,
    pub ThreadContext: MINIDUMP_LOCATION_DESCRIPTOR,
}

/// C: `*PMINIDUMP_THREAD`
pub type PMINIDUMP_THREAD = *mut MINIDUMP_THREAD;

/// C: `typedef struct _MINIDUMP_THREAD_LIST { ULONG NumberOfThreads; MINIDUMP_THREAD Threads[1]; }`
#[repr(C, packed(4))]
#[derive(Clone, Copy)]
pub struct MINIDUMP_THREAD_LIST {
    pub NumberOfThreads: ULONG,
    pub Threads: [MINIDUMP_THREAD; 1],
}
/// C: `*PMINIDUMP_THREAD_LIST`
pub type PMINIDUMP_THREAD_LIST = *mut MINIDUMP_THREAD_LIST;

/// C: `typedef struct _MINIDUMP_USER_STREAM { ULONG Type; ULONG BufferSize; void* Buffer; }`
#[repr(C, packed(4))]
#[derive(Clone, Copy)]
pub struct MINIDUMP_USER_STREAM {
    pub Type: ULONG,
    pub BufferSize: ULONG,
    pub Buffer: *mut c_void,
}
/// C: `*PMINIDUMP_USER_STREAM`
pub type PMINIDUMP_USER_STREAM = *mut MINIDUMP_USER_STREAM;

/// C: `typedef struct _MINIDUMP_USER_STREAM_INFORMATION { ULONG UserStreamCount; PMINIDUMP_USER_STREAM UserStreamArray; }`
#[repr(C, packed(4))]
#[derive(Clone, Copy)]
pub struct MINIDUMP_USER_STREAM_INFORMATION {
    pub UserStreamCount: ULONG,
    pub UserStreamArray: PMINIDUMP_USER_STREAM,
}
/// C: `*PMINIDUMP_USER_STREAM_INFORMATION`
pub type PMINIDUMP_USER_STREAM_INFORMATION = *mut MINIDUMP_USER_STREAM_INFORMATION;

/// C: `typedef enum _MINIDUMP_STREAM_TYPE { ... } MINIDUMP_STREAM_TYPE;`
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MINIDUMP_STREAM_TYPE {
    UnusedStream = 0,
    ReservedStream0 = 1,
    ReservedStream1 = 2,
    ThreadListStream = 3,
    ModuleListStream = 4,
    MemoryListStream = 5,
    ExceptionStream = 6,
    SystemInfoStream = 7,
    ThreadExListStream = 8,
    Memory64ListStream = 9,
    CommentStreamA = 10,
    CommentStreamW = 11,
    HandleDataStream = 12,
    FunctionTableStream = 13,
    UnloadedModuleListStream = 14,
    MiscInfoStream = 15,
    MemoryInfoListStream = 16,
    ThreadInfoListStream = 17,
    LastReservedStream = 0xffff,
}

// ================= MODULE handling (flags + callbacks) =================

/// C: `SLMFLAG_VIRTUAL 0x1`
pub const SLMFLAG_VIRTUAL: DWORD = 0x1;
/// C: `SLMFLAG_NO_SYMBOLS 0x4`
pub const SLMFLAG_NO_SYMBOLS: DWORD = 0x4;

/// C: `typedef BOOL (CALLBACK *PENUMLOADED_MODULES_CALLBACK64)(PCSTR, DWORD64, ULONG, PVOID);`
pub type PENUMLOADED_MODULES_CALLBACK64 =
    Option<extern "system" fn(PCSTR, DWORD64, ULONG, PVOID) -> BOOL>;
/// C: `typedef BOOL (CALLBACK *PENUMLOADED_MODULES_CALLBACKW64)(PCWSTR, DWORD64, ULONG, PVOID);`
pub type PENUMLOADED_MODULES_CALLBACKW64 =
    Option<extern "system" fn(PCWSTR, DWORD64, ULONG, PVOID) -> BOOL>;
/// C: `typedef BOOL (CALLBACK *PSYM_ENUMMODULES_CALLBACK64)(PCSTR, DWORD64, PVOID);`
pub type PSYM_ENUMMODULES_CALLBACK64 =
    Option<extern "system" fn(PCSTR, DWORD64, PVOID) -> BOOL>;
/// C: `typedef BOOL (CALLBACK *PSYM_ENUMMODULES_CALLBACKW64)(PCWSTR, DWORD64, PVOID);`
pub type PSYM_ENUMMODULES_CALLBACKW64 =
    Option<extern "system" fn(PCWSTR, DWORD64, PVOID) -> BOOL>;

// ================= Symbol Handling =================

/// C: `IMAGEHLP_SYMBOL_INFO_VALUEPRESENT 1`
pub const IMAGEHLP_SYMBOL_INFO_VALUEPRESENT: DWORD = 1;
/// C: `IMAGEHLP_SYMBOL_INFO_REGISTER SYMF_REGISTER /* 0x08 */`
pub const IMAGEHLP_SYMBOL_INFO_REGISTER: DWORD = SYMF_REGISTER;
/// C: `IMAGEHLP_SYMBOL_INFO_REGRELATIVE SYMF_REGREL /* 0x10 */`
pub const IMAGEHLP_SYMBOL_INFO_REGRELATIVE: DWORD = SYMF_REGREL;
/// C: `IMAGEHLP_SYMBOL_INFO_FRAMERELATIVE SYMF_FRAMEREL /* 0x20 */`
pub const IMAGEHLP_SYMBOL_INFO_FRAMERELATIVE: DWORD = SYMF_FRAMEREL;
/// C: `IMAGEHLP_SYMBOL_INFO_PARAMETER SYMF_PARAMETER /* 0x40 */`
pub const IMAGEHLP_SYMBOL_INFO_PARAMETER: DWORD = SYMF_PARAMETER;
/// C: `IMAGEHLP_SYMBOL_INFO_LOCAL SYMF_LOCAL /* 0x80 */`
pub const IMAGEHLP_SYMBOL_INFO_LOCAL: DWORD = SYMF_LOCAL;
/// C: `IMAGEHLP_SYMBOL_INFO_CONSTANT SYMF_CONSTANT /* 0x100 */`
pub const IMAGEHLP_SYMBOL_INFO_CONSTANT: DWORD = SYMF_CONSTANT;
/// C: `IMAGEHLP_SYMBOL_FUNCTION SYMF_FUNCTION /* 0x800 */`
pub const IMAGEHLP_SYMBOL_FUNCTION: DWORD = SYMF_FUNCTION;

/// C: `SYMFLAG_VALUEPRESENT 0x00000001`
pub const SYMFLAG_VALUEPRESENT: DWORD = 0x00000001;
/// C: `SYMFLAG_REGISTER 0x00000008`
pub const SYMFLAG_REGISTER: DWORD = 0x00000008;
/// C: `SYMFLAG_REGREL 0x00000010`
pub const SYMFLAG_REGREL: DWORD = 0x00000010;
/// C: `SYMFLAG_FRAMEREL 0x00000020`
pub const SYMFLAG_FRAMEREL: DWORD = 0x00000020;
/// C: `SYMFLAG_PARAMETER 0x00000040`
pub const SYMFLAG_PARAMETER: DWORD = 0x00000040;
/// C: `SYMFLAG_LOCAL 0x00000080`
pub const SYMFLAG_LOCAL: DWORD = 0x00000080;
/// C: `SYMFLAG_CONSTANT 0x00000100`
pub const SYMFLAG_CONSTANT: DWORD = 0x00000100;
/// C: `SYMFLAG_EXPORT 0x00000200`
pub const SYMFLAG_EXPORT: DWORD = 0x00000200;
/// C: `SYMFLAG_FORWARDER 0x00000400`
pub const SYMFLAG_FORWARDER: DWORD = 0x00000400;
/// C: `SYMFLAG_FUNCTION 0x00000800`
pub const SYMFLAG_FUNCTION: DWORD = 0x00000800;
/// C: `SYMFLAG_VIRTUAL 0x00001000`
pub const SYMFLAG_VIRTUAL: DWORD = 0x00001000;
/// C: `SYMFLAG_THUNK 0x00002000`
pub const SYMFLAG_THUNK: DWORD = 0x00002000;
/// C: `SYMFLAG_TLSREL 0x00004000`
pub const SYMFLAG_TLSREL: DWORD = 0x00004000;
/// C: `SYMFLAG_SLOT 0x00008000`
pub const SYMFLAG_SLOT: DWORD = 0x00008000;

/// C: `MAX_SYM_NAME 2000` (`usize` for array lengths).
pub const MAX_SYM_NAME: usize = 2000;

/// C: `typedef struct _SYMBOL_INFO { ... CHAR Name[1]; } SYMBOL_INFO, *PSYMBOL_INFO;`
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SYMBOL_INFO {
    pub SizeOfStruct: ULONG,
    pub TypeIndex: ULONG,
    pub Reserved: [ULONG64; 2],
    pub info: ULONG,
    pub Size: ULONG,
    pub ModBase: ULONG64,
    pub Flags: ULONG,
    pub Value: ULONG64,
    pub Address: ULONG64,
    pub Register: ULONG,
    pub Scope: ULONG,
    pub Tag: ULONG,
    pub NameLen: ULONG,
    pub MaxNameLen: ULONG,
    pub Name: [CHAR; 1],
}
/// C: `*PSYMBOL_INFO`
pub type PSYMBOL_INFO = *mut SYMBOL_INFO;

/// C: `typedef struct _SYMBOL_INFOW { ... ULONG Index; ... WCHAR Name[1]; }`
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SYMBOL_INFOW {
    pub SizeOfStruct: ULONG,
    pub TypeIndex: ULONG,
    pub Reserved: [ULONG64; 2],
    pub Index: ULONG,
    pub Size: ULONG,
    pub ModBase: ULONG64,
    pub Flags: ULONG,
    pub Value: ULONG64,
    pub Address: ULONG64,
    pub Register: ULONG,
    pub Scope: ULONG,
    pub Tag: ULONG,
    pub NameLen: ULONG,
    pub MaxNameLen: ULONG,
    pub Name: [WCHAR; 1],
}
/// C: `*PSYMBOL_INFOW`
pub type PSYMBOL_INFOW = *mut SYMBOL_INFOW;

/// C: `typedef struct _SYMBOL_INFO_PACKAGE { SYMBOL_INFO si; CHAR name[MAX_SYM_NAME+1]; }`
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SYMBOL_INFO_PACKAGE {
    pub si: SYMBOL_INFO,
    pub name: [CHAR; MAX_SYM_NAME + 1],
}
/// C: `*PSYMBOL_INFO_PACKAGE`
pub type PSYMBOL_INFO_PACKAGE = *mut SYMBOL_INFO_PACKAGE;

/// C: `typedef struct _SYMBOL_INFO_PACKAGEW { SYMBOL_INFOW si; WCHAR name[MAX_SYM_NAME+1]; }`
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SYMBOL_INFO_PACKAGEW {
    pub si: SYMBOL_INFOW,
    pub name: [WCHAR; MAX_SYM_NAME + 1],
}
/// C: `*PSYMBOL_INFO_PACKAGEW`
pub type PSYMBOL_INFO_PACKAGEW = *mut SYMBOL_INFO_PACKAGEW;

/// C: `typedef enum _IMAGEHLP_SYMBOL_TYPE_INFO { TI_GET_SYMTAG, ..., TI_GET_CALLING_CONVENTION } IMAGEHLP_SYMBOL_TYPE_INFO;`
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IMAGEHLP_SYMBOL_TYPE_INFO {
    TI_GET_SYMTAG = 0,
    TI_GET_SYMNAME = 1,
    TI_GET_LENGTH = 2,
    TI_GET_TYPE = 3,
    TI_GET_TYPEID = 4,
    TI_GET_BASETYPE = 5,
    TI_GET_ARRAYINDEXTYPEID = 6,
    TI_FINDCHILDREN = 7,
    TI_GET_DATAKIND = 8,
    TI_GET_ADDRESSOFFSET = 9,
    TI_GET_OFFSET = 10,
    TI_GET_VALUE = 11,
    TI_GET_COUNT = 12,
    TI_GET_CHILDRENCOUNT = 13,
    TI_GET_BITPOSITION = 14,
    TI_GET_VIRTUALBASECLASS = 15,
    TI_GET_VIRTUALTABLESHAPEID = 16,
    TI_GET_VIRTUALBASEPOINTEROFFSET = 17,
    TI_GET_CLASSPARENTID = 18,
    TI_GET_NESTED = 19,
    TI_GET_SYMINDEX = 20,
    TI_GET_LEXICALPARENT = 21,
    TI_GET_ADDRESS = 22,
    TI_GET_THISADJUST = 23,
    TI_GET_UDTKIND = 24,
    TI_IS_EQUIV_TO = 25,
    TI_GET_CALLING_CONVENTION = 26,
}

/// C: `IMAGEHLP_GET_TYPE_INFO_UNCACHED 0x00000001`
pub const IMAGEHLP_GET_TYPE_INFO_UNCACHED: DWORD = 0x00000001;
/// C: `IMAGEHLP_GET_TYPE_INFO_CHILDREN 0x00000002`
pub const IMAGEHLP_GET_TYPE_INFO_CHILDREN: DWORD = 0x00000002;

    // NOTE: C `#if 0` block `IMAGEHLP_GET_TYPE_INFO_PARAMS` is dead code
    // in the original and is NOT ported (would invent disabled API).

/// C: `typedef struct _TI_FINDCHILDREN_PARAMS { ULONG Count; ULONG Start; ULONG ChildId[1]; }`
#[repr(C)]
#[derive(Clone, Copy)]
pub struct TI_FINDCHILDREN_PARAMS {
    pub Count: ULONG,
    pub Start: ULONG,
    pub ChildId: [ULONG; 1],
}

// ---- UNDNAME_* flags ----

/// C: `UNDNAME_COMPLETE (0x0000)`
pub const UNDNAME_COMPLETE: DWORD = 0x0000;
/// C: `UNDNAME_NO_LEADING_UNDERSCORES (0x0001)`
pub const UNDNAME_NO_LEADING_UNDERSCORES: DWORD = 0x0001;
/// C: `UNDNAME_NO_MS_KEYWORDS (0x0002)`
pub const UNDNAME_NO_MS_KEYWORDS: DWORD = 0x0002;
/// C: `UNDNAME_NO_FUNCTION_RETURNS (0x0004)`
pub const UNDNAME_NO_FUNCTION_RETURNS: DWORD = 0x0004;
/// C: `UNDNAME_NO_ALLOCATION_MODEL (0x0008)`
pub const UNDNAME_NO_ALLOCATION_MODEL: DWORD = 0x0008;
/// C: `UNDNAME_NO_ALLOCATION_LANGUAGE (0x0010)`
pub const UNDNAME_NO_ALLOCATION_LANGUAGE: DWORD = 0x0010;
/// C: `UNDNAME_NO_MS_THISTYPE (0x0020)`
pub const UNDNAME_NO_MS_THISTYPE: DWORD = 0x0020;
/// C: `UNDNAME_NO_CV_THISTYPE (0x0040)`
pub const UNDNAME_NO_CV_THISTYPE: DWORD = 0x0040;
/// C: `UNDNAME_NO_THISTYPE (0x0060)`
pub const UNDNAME_NO_THISTYPE: DWORD = 0x0060;
/// C: `UNDNAME_NO_ACCESS_SPECIFIERS (0x0080)`
pub const UNDNAME_NO_ACCESS_SPECIFIERS: DWORD = 0x0080;
/// C: `UNDNAME_NO_THROW_SIGNATURES (0x0100)`
pub const UNDNAME_NO_THROW_SIGNATURES: DWORD = 0x0100;
/// C: `UNDNAME_NO_MEMBER_TYPE (0x0200)`
pub const UNDNAME_NO_MEMBER_TYPE: DWORD = 0x0200;
/// C: `UNDNAME_NO_RETURN_UDT_MODEL (0x0400)`
pub const UNDNAME_NO_RETURN_UDT_MODEL: DWORD = 0x0400;
/// C: `UNDNAME_32_BIT_DECODE (0x0800)`
pub const UNDNAME_32_BIT_DECODE: DWORD = 0x0800;
/// C: `UNDNAME_NAME_ONLY (0x1000)`
pub const UNDNAME_NAME_ONLY: DWORD = 0x1000;
/// C: `UNDNAME_NO_ARGUMENTS (0x2000)`
pub const UNDNAME_NO_ARGUMENTS: DWORD = 0x2000;
/// C: `UNDNAME_NO_SPECIAL_SYMS (0x4000)`
pub const UNDNAME_NO_SPECIAL_SYMS: DWORD = 0x4000;

/// C: `SYMSEARCH_MASKOBJS 0x01`
pub const SYMSEARCH_MASKOBJS: DWORD = 0x01;
/// C: `SYMSEARCH_RECURSE 0x02`
pub const SYMSEARCH_RECURSE: DWORD = 0x02;
/// C: `SYMSEARCH_GLOBALSONLY 0x04`
pub const SYMSEARCH_GLOBALSONLY: DWORD = 0x04;

/// C: `typedef BOOL (CALLBACK *PSYM_ENUMERATESYMBOLS_CALLBACK)(PSYMBOL_INFO, ULONG, PVOID);`
pub type PSYM_ENUMERATESYMBOLS_CALLBACK =
    Option<extern "system" fn(PSYMBOL_INFO, ULONG, PVOID) -> BOOL>;
/// C: `typedef BOOL (CALLBACK *PSYM_ENUMERATESYMBOLS_CALLBACKW)(PSYMBOL_INFOW, ULONG, PVOID);`
pub type PSYM_ENUMERATESYMBOLS_CALLBACKW =
    Option<extern "system" fn(PSYMBOL_INFOW, ULONG, PVOID) -> BOOL>;
/// C: `typedef BOOL (CALLBACK *PSYM_ENUMSYMBOLS_CALLBACK64)(PCSTR, DWORD64, ULONG, PVOID);`
pub type PSYM_ENUMSYMBOLS_CALLBACK64 =
    Option<extern "system" fn(PCSTR, DWORD64, ULONG, PVOID) -> BOOL>;
/// C: `typedef BOOL (CALLBACK *PSYM_ENUMSYMBOLS_CALLBACK64W)(PCWSTR, DWORD64, ULONG, PVOID);`
pub type PSYM_ENUMSYMBOLS_CALLBACK64W =
    Option<extern "system" fn(PCWSTR, DWORD64, ULONG, PVOID) -> BOOL>;
/// C: `typedef BOOL (CALLBACK *PSYMBOL_REGISTERED_CALLBACK64)(HANDLE, ULONG, ULONG64, ULONG64);`
pub type PSYMBOL_REGISTERED_CALLBACK64 =
    Option<extern "system" fn(HANDLE, ULONG, ULONG64, ULONG64) -> BOOL>;

// ================= Source Files =================

/// C: `typedef BOOL (CALLBACK *PSYM_ENUMSOURCEFILES_CALLBACK)(PSOURCEFILE, PVOID);`
pub type PSYM_ENUMSOURCEFILES_CALLBACK =
    Option<extern "system" fn(PSOURCEFILE, PVOID) -> BOOL>;
/// C: `typedef BOOL (CALLBACK *PSYM_ENUMSOURCEFILES_CALLBACKW)(PSOURCEFILEW, PVOID);`
pub type PSYM_ENUMSOURCEFILES_CALLBACKW =
    Option<extern "system" fn(PSOURCEFILEW, PVOID) -> BOOL>;

/// C: `typedef struct _SRCCODEINFO { ... } SRCCODEINFO, *PSRCCODEINFO;`
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SRCCODEINFO {
    pub SizeOfStruct: DWORD,
    pub Key: PVOID,
    pub ModBase: DWORD64,
    pub Obj: [CHAR; MAX_PATH + 1],
    pub FileName: [CHAR; MAX_PATH + 1],
    pub LineNumber: DWORD,
    pub Address: DWORD64,
}
/// C: `*PSRCCODEINFO`
pub type PSRCCODEINFO = *mut SRCCODEINFO;

/// C: `typedef struct _SRCCODEINFOW { ... }`
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SRCCODEINFOW {
    pub SizeOfStruct: DWORD,
    pub Key: PVOID,
    pub ModBase: DWORD64,
    pub Obj: [WCHAR; MAX_PATH + 1],
    pub FileName: [WCHAR; MAX_PATH + 1],
    pub LineNumber: DWORD,
    pub Address: DWORD64,
}
/// C: `*PSRCCODEINFOW`
pub type PSRCCODEINFOW = *mut SRCCODEINFOW;

/// C: `typedef BOOL (CALLBACK* PSYM_ENUMLINES_CALLBACK)(PSRCCODEINFO, PVOID);`
pub type PSYM_ENUMLINES_CALLBACK =
    Option<extern "system" fn(PSRCCODEINFO, PVOID) -> BOOL>;
/// C: `typedef BOOL (CALLBACK* PSYM_ENUMLINES_CALLBACKW)(PSRCCODEINFOW, PVOID);`
pub type PSYM_ENUMLINES_CALLBACKW =
    Option<extern "system" fn(PSRCCODEINFOW, PVOID) -> BOOL>;

// ================= File & image handling callbacks =================

/// C: `typedef BOOL (CALLBACK *PFIND_DEBUG_FILE_CALLBACK)(HANDLE, PCSTR, PVOID);`
pub type PFIND_DEBUG_FILE_CALLBACK =
    Option<extern "system" fn(HANDLE, PCSTR, PVOID) -> BOOL>;
/// C: `typedef BOOL (CALLBACK *PFIND_DEBUG_FILE_CALLBACKW)(HANDLE, PCWSTR, PVOID);`
pub type PFIND_DEBUG_FILE_CALLBACKW =
    Option<extern "system" fn(HANDLE, PCWSTR, PVOID) -> BOOL>;
/// C: `typedef BOOL (CALLBACK *PFINDFILEINPATHCALLBACK)(PCSTR, PVOID);`
pub type PFINDFILEINPATHCALLBACK = Option<extern "system" fn(PCSTR, PVOID) -> BOOL>;
/// C: `typedef BOOL (CALLBACK *PFINDFILEINPATHCALLBACKW)(PCWSTR, PVOID);`
pub type PFINDFILEINPATHCALLBACKW = Option<extern "system" fn(PCWSTR, PVOID) -> BOOL>;
/// C: `typedef BOOL (CALLBACK *PFIND_EXE_FILE_CALLBACK)(HANDLE, PCSTR, PVOID);`
pub type PFIND_EXE_FILE_CALLBACK =
    Option<extern "system" fn(HANDLE, PCSTR, PVOID) -> BOOL>;
/// C: `typedef BOOL (CALLBACK *PFIND_EXE_FILE_CALLBACKW)(HANDLE, PCWSTR, PVOID);`
pub type PFIND_EXE_FILE_CALLBACKW =
    Option<extern "system" fn(HANDLE, PCWSTR, PVOID) -> BOOL>;
/// C: `typedef BOOL (CALLBACK *PENUMDIRTREE_CALLBACK)(PCSTR, PVOID);`
pub type PENUMDIRTREE_CALLBACK = Option<extern "system" fn(PCSTR, PVOID) -> BOOL>;
/// C: `typedef BOOL (CALLBACK *PENUMDIRTREE_CALLBACKW)(PCWSTR, PVOID);`
pub type PENUMDIRTREE_CALLBACKW = Option<extern "system" fn(PCWSTR, PVOID) -> BOOL>;

/// C: `hdBase 0`
pub const hdBase: DWORD = 0;
/// C: `hdSym 1`
pub const hdSym: DWORD = 1;
/// C: `hdSrc 2`
pub const hdSrc: DWORD = 2;
/// C: `hdMax 3`
pub const hdMax: DWORD = 3;

// ================= Stack management =================

/// C: `typedef struct _KDHELP { DWORD Thread; ... } KDHELP, *PKDHELP;`
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KDHELP {
    pub Thread: DWORD,
    pub ThCallbackStack: DWORD,
    pub NextCallback: DWORD,
    pub FramePointer: DWORD,
    pub KiCallUserMode: DWORD,
    pub KeUserCallbackDispatcher: DWORD,
    pub SystemRangeStart: DWORD,
}
/// C: `*PKDHELP`
pub type PKDHELP = *mut KDHELP;

/// C: `typedef struct _KDHELP64 { DWORD64 Thread; ... DWORD64 Reserved[8]; } KDHELP64, *PKDHELP64;`
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KDHELP64 {
    pub Thread: DWORD64,
    pub ThCallbackStack: DWORD,
    pub ThCallbackBStore: DWORD,
    pub NextCallback: DWORD,
    pub FramePointer: DWORD,
    pub KiCallUserMode: DWORD64,
    pub KeUserCallbackDispatcher: DWORD64,
    pub SystemRangeStart: DWORD64,
    pub Reserved: [DWORD64; 8],
}
/// C: `*PKDHELP64`
pub type PKDHELP64 = *mut KDHELP64;

/// C: `typedef struct _STACKFRAME { ADDRESS AddrPC; ... KDHELP KdHelp; ADDRESS AddrBStore; } STACKFRAME, *LPSTACKFRAME;`
#[repr(C)]
#[derive(Clone, Copy)]
pub struct STACKFRAME {
    pub AddrPC: ADDRESS,
    pub AddrReturn: ADDRESS,
    pub AddrFrame: ADDRESS,
    pub AddrStack: ADDRESS,
    pub FuncTableEntry: PVOID,
    pub Params: [DWORD; 4],
    pub Far: BOOL,
    pub Virtual: BOOL,
    pub Reserved: [DWORD; 3],
    pub KdHelp: KDHELP,
    pub AddrBStore: ADDRESS,
}
/// C: `*LPSTACKFRAME`
pub type LPSTACKFRAME = *mut STACKFRAME;

/// C: `typedef struct _STACKFRAME64 { ADDRESS64 AddrPC; ... KDHELP64 KdHelp; } STACKFRAME64, *LPSTACKFRAME64;`
#[repr(C)]
#[derive(Clone, Copy)]
pub struct STACKFRAME64 {
    pub AddrPC: ADDRESS64,
    pub AddrReturn: ADDRESS64,
    pub AddrFrame: ADDRESS64,
    pub AddrStack: ADDRESS64,
    pub AddrBStore: ADDRESS64,
    pub FuncTableEntry: PVOID,
    pub Params: [DWORD64; 4],
    pub Far: BOOL,
    pub Virtual: BOOL,
    pub Reserved: [DWORD64; 3],
    pub KdHelp: KDHELP64,
}
/// C: `*LPSTACKFRAME64`
pub type LPSTACKFRAME64 = *mut STACKFRAME64;

/// C: `typedef BOOL (CALLBACK *PREAD_PROCESS_MEMORY_ROUTINE64)(HANDLE, DWORD64, PVOID, DWORD, PDWORD);`
pub type PREAD_PROCESS_MEMORY_ROUTINE64 =
    Option<extern "system" fn(HANDLE, DWORD64, PVOID, DWORD, PDWORD) -> BOOL>;
/// C: `typedef PVOID (CALLBACK *PFUNCTION_TABLE_ACCESS_ROUTINE64)(HANDLE, DWORD64);`
pub type PFUNCTION_TABLE_ACCESS_ROUTINE64 =
    Option<extern "system" fn(HANDLE, DWORD64) -> PVOID>;
/// C: `typedef DWORD64 (CALLBACK *PGET_MODULE_BASE_ROUTINE64)(HANDLE, DWORD64);`
pub type PGET_MODULE_BASE_ROUTINE64 =
    Option<extern "system" fn(HANDLE, DWORD64) -> DWORD64>;
/// C: `typedef DWORD64 (CALLBACK *PTRANSLATE_ADDRESS_ROUTINE64)(HANDLE, HANDLE, LPADDRESS64);`
pub type PTRANSLATE_ADDRESS_ROUTINE64 =
    Option<extern "system" fn(HANDLE, HANDLE, LPADDRESS64) -> DWORD64>;
/// C: `typedef PVOID (CALLBACK *PSYMBOL_FUNCENTRY_CALLBACK64)(HANDLE, ULONG64, ULONG64);`
pub type PSYMBOL_FUNCENTRY_CALLBACK64 =
    Option<extern "system" fn(HANDLE, ULONG64, ULONG64) -> PVOID>;

// ================= Version, global stuff =================

/// C: `API_VERSION_NUMBER 9`
pub const API_VERSION_NUMBER: DWORD = 9;

/// C: `typedef struct API_VERSION { USHORT MajorVersion; USHORT MinorVersion; USHORT Revision; USHORT Reserved; } API_VERSION, *LPAPI_VERSION;`
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct API_VERSION {
    pub MajorVersion: USHORT,
    pub MinorVersion: USHORT,
    pub Revision: USHORT,
    pub Reserved: USHORT,
}
/// C: `*LPAPI_VERSION`
pub type LPAPI_VERSION = *mut API_VERSION;

/// C: `typedef struct _IMAGE_DEBUG_INFORMATION { ... } IMAGE_DEBUG_INFORMATION, *PIMAGE_DEBUG_INFORMATION;`
#[repr(C)]
#[derive(Clone, Copy)]
pub struct IMAGE_DEBUG_INFORMATION {
    pub List: LIST_ENTRY,
    pub ReservedSize: DWORD,
    pub ReservedMappedBase: PVOID,
    pub ReservedMachine: USHORT,
    pub ReservedCharacteristics: USHORT,
    pub ReservedCheckSum: DWORD,
    pub ImageBase: DWORD,
    pub SizeOfImage: DWORD,
    pub ReservedNumberOfSections: DWORD,
    pub ReservedSections: PIMAGE_SECTION_HEADER,
    pub ReservedExportedNamesSize: DWORD,
    pub ReservedExportedNames: PSTR,
    pub ReservedNumberOfFunctionTableEntries: DWORD,
    pub ReservedFunctionTableEntries: PIMAGE_FUNCTION_ENTRY,
    pub ReservedLowestFunctionStartingAddress: DWORD,
    pub ReservedHighestFunctionEndingAddress: DWORD,
    pub ReservedNumberOfFpoTableEntries: DWORD,
    pub ReservedFpoTableEntries: PFPO_DATA,
    pub SizeOfCoffSymbols: DWORD,
    pub CoffSymbols: PIMAGE_COFF_SYMBOLS_HEADER,
    pub ReservedSizeOfCodeViewSymbols: DWORD,
    pub ReservedCodeViewSymbols: PVOID,
    pub ImageFilePath: PSTR,
    pub ImageFileName: PSTR,
    pub ReservedDebugFilePath: PSTR,
    pub ReservedTimeDateStamp: DWORD,
    pub ReservedRomImage: BOOL,
    pub ReservedDebugDirectory: PIMAGE_DEBUG_DIRECTORY,
    pub ReservedNumberOfDebugDirectories: DWORD,
    pub ReservedOriginalFunctionTableBaseAddress: DWORD,
    pub Reserved: [DWORD; 2],
}
/// C: `*PIMAGE_DEBUG_INFORMATION`
pub type PIMAGE_DEBUG_INFORMATION = *mut IMAGE_DEBUG_INFORMATION;

// ================= Symbol server =================

/// C: `typedef BOOL (WINAPI* PSYMBOLSERVERPROC)(PCSTR, PCSTR, PVOID, DWORD, DWORD, PSTR);`
pub type PSYMBOLSERVERPROC =
    Option<extern "system" fn(PCSTR, PCSTR, PVOID, DWORD, DWORD, PSTR) -> BOOL>;
/// C: `typedef BOOL (WINAPI* PSYMBOLSERVERPROCA)(PCSTR, PCSTR, PVOID, DWORD, DWORD, PSTR);`
pub type PSYMBOLSERVERPROCA =
    Option<extern "system" fn(PCSTR, PCSTR, PVOID, DWORD, DWORD, PSTR) -> BOOL>;
/// C: `typedef BOOL (WINAPI* PSYMBOLSERVERPROCW)(PCWSTR, PCWSTR, PVOID, DWORD, DWORD, PWSTR);`
pub type PSYMBOLSERVERPROCW =
    Option<extern "system" fn(PCWSTR, PCWSTR, PVOID, DWORD, DWORD, PWSTR) -> BOOL>;
/// C: `typedef BOOL (WINAPI* PSYMBOLSERVEROPENPROC)(void);`
pub type PSYMBOLSERVEROPENPROC = Option<extern "system" fn() -> BOOL>;
/// C: `typedef BOOL (WINAPI* PSYMBOLSERVERCLOSEPROC)(void);`
pub type PSYMBOLSERVERCLOSEPROC = Option<extern "system" fn() -> BOOL>;
/// C: `typedef BOOL (WINAPI* PSYMBOLSERVERSETOPTIONSPROC)(UINT_PTR, ULONG64);`
pub type PSYMBOLSERVERSETOPTIONSPROC =
    Option<extern "system" fn(UINT_PTR, ULONG64) -> BOOL>;
/// C: `typedef BOOL (CALLBACK* PSYMBOLSERVERCALLBACKPROC)(UINT_PTR, ULONG64, ULONG64);`
pub type PSYMBOLSERVERCALLBACKPROC =
    Option<extern "system" fn(UINT_PTR, ULONG64, ULONG64) -> BOOL>;
/// C: `typedef UINT_PTR (WINAPI* PSYMBOLSERVERGETOPTIONSPROC)(void);`
pub type PSYMBOLSERVERGETOPTIONSPROC = Option<extern "system" fn() -> UINT_PTR>;
/// C: `typedef BOOL (WINAPI* PSYMBOLSERVERPINGPROC)(PCSTR);`
pub type PSYMBOLSERVERPINGPROC = Option<extern "system" fn(PCSTR) -> BOOL>;
/// C: `typedef BOOL (WINAPI* PSYMBOLSERVERPINGPROCA)(PCSTR);`
pub type PSYMBOLSERVERPINGPROCA = Option<extern "system" fn(PCSTR) -> BOOL>;
/// C: `typedef BOOL (WINAPI* PSYMBOLSERVERPINGPROCW)(PCWSTR);`
pub type PSYMBOLSERVERPINGPROCW = Option<extern "system" fn(PCWSTR) -> BOOL>;

/// C: `SSRVOPT_CALLBACK 0x0001`
pub const SSRVOPT_CALLBACK: DWORD = 0x0001;
/// C: `SSRVOPT_DWORD 0x0002`
pub const SSRVOPT_DWORD: DWORD = 0x0002;
/// C: `SSRVOPT_DWORDPTR 0x0004`
pub const SSRVOPT_DWORDPTR: DWORD = 0x0004;
/// C: `SSRVOPT_GUIDPTR 0x0008`
pub const SSRVOPT_GUIDPTR: DWORD = 0x0008;
/// C: `SSRVOPT_OLDGUIDPTR 0x0010`
pub const SSRVOPT_OLDGUIDPTR: DWORD = 0x0010;
/// C: `SSRVOPT_UNATTENDED 0x0020`
pub const SSRVOPT_UNATTENDED: DWORD = 0x0020;
/// C: `SSRVOPT_NOCOPY 0x0040`
pub const SSRVOPT_NOCOPY: DWORD = 0x0040;
/// C: `SSRVOPT_PARENTWIN 0x0080`
pub const SSRVOPT_PARENTWIN: DWORD = 0x0080;
/// C: `SSRVOPT_PARAMTYPE 0x0100`
pub const SSRVOPT_PARAMTYPE: DWORD = 0x0100;
/// C: `SSRVOPT_SECURE 0x0200`
pub const SSRVOPT_SECURE: DWORD = 0x0200;
/// C: `SSRVOPT_TRACE 0x0400`
pub const SSRVOPT_TRACE: DWORD = 0x0400;
/// C: `SSRVOPT_SETCONTEXT 0x0800`
pub const SSRVOPT_SETCONTEXT: DWORD = 0x0800;
/// C: `SSRVOPT_PROXY 0x1000`
pub const SSRVOPT_PROXY: DWORD = 0x1000;
/// C: `SSRVOPT_DOWNSTREAM_STORE 0x2000`
pub const SSRVOPT_DOWNSTREAM_STORE: DWORD = 0x2000;
/// C: `SSRVOPT_RESET ((ULONG_PTR)-1)`
pub const SSRVOPT_RESET: ULONG_PTR = usize::MAX;

/// C: `SSRVACTION_TRACE 1`
pub const SSRVACTION_TRACE: DWORD = 1;
/// C: `SSRVACTION_QUERYCANCEL 2`
pub const SSRVACTION_QUERYCANCEL: DWORD = 2;
/// C: `SSRVACTION_EVENT 3`
pub const SSRVACTION_EVENT: DWORD = 3;

// ================= 32-bit callback typedefs (the #else branch) =================

/// C (#else): `typedef BOOL (CALLBACK *PENUMLOADED_MODULES_CALLBACK)(PCSTR, ULONG, ULONG, PVOID);`
pub type PENUMLOADED_MODULES_CALLBACK =
    Option<extern "system" fn(PCSTR, ULONG, ULONG, PVOID) -> BOOL>;
/// C (#else): `typedef PVOID (CALLBACK *PFUNCTION_TABLE_ACCESS_ROUTINE)(HANDLE, DWORD);`
pub type PFUNCTION_TABLE_ACCESS_ROUTINE =
    Option<extern "system" fn(HANDLE, DWORD) -> PVOID>;
/// C (#else): `typedef DWORD (CALLBACK *PGET_MODULE_BASE_ROUTINE)(HANDLE, DWORD);`
pub type PGET_MODULE_BASE_ROUTINE =
    Option<extern "system" fn(HANDLE, DWORD) -> DWORD>;
/// C (#else): `typedef BOOL (CALLBACK *PREAD_PROCESS_MEMORY_ROUTINE)(HANDLE, DWORD, PVOID, DWORD, PDWORD);`
pub type PREAD_PROCESS_MEMORY_ROUTINE =
    Option<extern "system" fn(HANDLE, DWORD, PVOID, DWORD, PDWORD) -> BOOL>;
/// C (#else): `typedef BOOL (CALLBACK *PSYM_ENUMMODULES_CALLBACK)(PCSTR, ULONG, PVOID);`
pub type PSYM_ENUMMODULES_CALLBACK =
    Option<extern "system" fn(PCSTR, ULONG, PVOID) -> BOOL>;
/// C (#else): `typedef BOOL (CALLBACK *PSYM_ENUMSYMBOLS_CALLBACK)(PCSTR, ULONG, ULONG, PVOID);`
pub type PSYM_ENUMSYMBOLS_CALLBACK =
    Option<extern "system" fn(PCSTR, ULONG, ULONG, PVOID) -> BOOL>;
/// C (#else): `typedef BOOL (CALLBACK *PSYM_ENUMSYMBOLS_CALLBACKW)(PCWSTR, ULONG, ULONG, PVOID);`
pub type PSYM_ENUMSYMBOLS_CALLBACKW =
    Option<extern "system" fn(PCWSTR, ULONG, ULONG, PVOID) -> BOOL>;
/// C (#else): `typedef BOOL (CALLBACK *PSYMBOL_REGISTERED_CALLBACK)(HANDLE, ULONG, PVOID, PVOID);`
pub type PSYMBOL_REGISTERED_CALLBACK =
    Option<extern "system" fn(HANDLE, ULONG, PVOID, PVOID) -> BOOL>;
/// C (#else): `typedef PVOID (CALLBACK *PSYMBOL_FUNCENTRY_CALLBACK)(HANDLE, DWORD, PVOID);`
pub type PSYMBOL_FUNCENTRY_CALLBACK =
    Option<extern "system" fn(HANDLE, DWORD, PVOID) -> PVOID>;
/// C (#else): `typedef DWORD (CALLBACK *PTRANSLATE_ADDRESS_ROUTINE)(HANDLE, HANDLE, LPADDRESS);`
pub type PTRANSLATE_ADDRESS_ROUTINE =
    Option<extern "system" fn(HANDLE, HANDLE, LPADDRESS) -> DWORD>;

// ================= Function declarations (extern "system") =================
// C: `BOOL WINAPI MiniDumpWriteDump(...)` etc. `WINAPI`/`CALLBACK` →
// `extern "system"`. Unused declarations pull no link reference.

extern "system" {
    // ---- MiniDump ----
    pub fn MiniDumpWriteDump(
        hProcess: HANDLE,
        ProcessId: DWORD,
        hFile: HANDLE,
        DumpType: MINIDUMP_TYPE,
        ExceptionParam: *const MINIDUMP_EXCEPTION_INFORMATION,
        UserStreamParam: *const MINIDUMP_USER_STREAM_INFORMATION,
        CallbackParam: *const MINIDUMP_CALLBACK_INFORMATION,
    ) -> BOOL;
    pub fn MiniDumpReadDumpStream(
        BaseOfDump: PVOID,
        StreamType: ULONG,
        Directory: *mut PMINIDUMP_DIRECTORY,
        StreamPointer: *mut PVOID,
        StreamSize: *mut ULONG,
    ) -> BOOL;

    // ---- MODULE handling (64-bit) ----
    pub fn EnumerateLoadedModules64(
        hProcess: HANDLE,
        EnumLoadedModulesCallback: PENUMLOADED_MODULES_CALLBACK64,
        Parameter: PVOID,
    ) -> BOOL;
    pub fn EnumerateLoadedModulesW64(
        hProcess: HANDLE,
        EnumLoadedModulesCallback: PENUMLOADED_MODULES_CALLBACKW64,
        Parameter: PVOID,
    ) -> BOOL;
    pub fn SymEnumerateModules64(
        hProcess: HANDLE,
        CallbackRoutine: PSYM_ENUMMODULES_CALLBACK64,
        CallbackContext: PVOID,
    ) -> BOOL;
    pub fn SymEnumerateModulesW64(
        hProcess: HANDLE,
        CallbackRoutine: PSYM_ENUMMODULES_CALLBACKW64,
        CallbackContext: PVOID,
    ) -> BOOL;
    pub fn SymGetModuleInfo64(
        hProcess: HANDLE,
        dwAddr: DWORD64,
        ModuleInfo: PIMAGEHLP_MODULE64,
    ) -> BOOL;
    pub fn SymGetModuleInfoW64(
        hProcess: HANDLE,
        dwAddr: DWORD64,
        ModuleInfo: PIMAGEHLP_MODULEW64,
    ) -> BOOL;
    pub fn SymGetModuleBase64(hProcess: HANDLE, dwAddr: DWORD64) -> DWORD64;
    pub fn SymLoadModule64(
        hProcess: HANDLE,
        hFile: HANDLE,
        ImageName: PCSTR,
        ModuleName: PCSTR,
        BaseOfDll: DWORD64,
        DllSize: DWORD,
    ) -> DWORD64;
    pub fn SymLoadModuleEx(
        hProcess: HANDLE,
        hFile: HANDLE,
        ImageName: PCSTR,
        ModuleName: PCSTR,
        BaseOfDll: DWORD64,
        DllSize: DWORD,
        Data: PMODLOAD_DATA,
        Flags: DWORD,
    ) -> DWORD64;
    pub fn SymLoadModuleExW(
        hProcess: HANDLE,
        hFile: HANDLE,
        ImageName: PCWSTR,
        ModuleName: PCWSTR,
        BaseOfDll: DWORD64,
        DllSize: DWORD,
        Data: PMODLOAD_DATA,
        Flags: DWORD,
    ) -> DWORD64;
    pub fn SymUnloadModule64(hProcess: HANDLE, BaseOfDll: DWORD64) -> BOOL;

    // ---- Symbol Handling ----
    pub fn SymGetTypeInfo(
        hProcess: HANDLE,
        ModBase: DWORD64,
        TypeId: ULONG,
        GetType: IMAGEHLP_SYMBOL_TYPE_INFO,
        pInfo: PVOID,
    ) -> BOOL;
    pub fn SymGetTypeInfoEx(hProcess: HANDLE, ModBase: DWORD64, Params: *mut c_void) -> BOOL;
    pub fn SymEnumTypes(
        hProcess: HANDLE,
        ModBase: ULONG64,
        EnumSymbolsCallback: PSYM_ENUMERATESYMBOLS_CALLBACK,
        UserContext: PVOID,
    ) -> BOOL;
    pub fn SymEnumTypesW(
        hProcess: HANDLE,
        ModBase: ULONG64,
        EnumSymbolsCallback: PSYM_ENUMERATESYMBOLS_CALLBACKW,
        UserContext: PVOID,
    ) -> BOOL;
    pub fn SymFromAddr(
        hProcess: HANDLE,
        Address: DWORD64,
        Displacement: *mut DWORD64,
        Symbol: PSYMBOL_INFO,
    ) -> BOOL;
    pub fn SymFromAddrW(
        hProcess: HANDLE,
        Address: DWORD64,
        Displacement: *mut DWORD64,
        Symbol: PSYMBOL_INFOW,
    ) -> BOOL;
    pub fn SymFromToken(
        hProcess: HANDLE,
        Token: DWORD64,
        Index: DWORD,
        Symbol: PSYMBOL_INFO,
    ) -> BOOL;
    pub fn SymFromTokenW(
        hProcess: HANDLE,
        Token: DWORD64,
        Index: DWORD,
        Symbol: PSYMBOL_INFOW,
    ) -> BOOL;
    pub fn SymFromName(hProcess: HANDLE, Name: PCSTR, Symbol: PSYMBOL_INFO) -> BOOL;
    pub fn SymFromNameW(hProcess: HANDLE, Name: PCWSTR, Symbol: PSYMBOL_INFOW) -> BOOL;
    pub fn SymGetSymFromAddr64(
        hProcess: HANDLE,
        dwAddr: DWORD64,
        pdwDisplacement: PDWORD64,
        Symbol: PIMAGEHLP_SYMBOL64,
    ) -> BOOL;
    pub fn SymGetSymFromName64(
        hProcess: HANDLE,
        Name: PCSTR,
        Symbol: PIMAGEHLP_SYMBOL64,
    ) -> BOOL;
    pub fn SymGetTypeFromName(
        hProcess: HANDLE,
        ModBase: ULONG64,
        Name: PCSTR,
        Symbol: PSYMBOL_INFO,
    ) -> BOOL;
    pub fn SymGetTypeFromNameW(
        hProcess: HANDLE,
        ModBase: ULONG64,
        Name: PCWSTR,
        Symbol: PSYMBOL_INFOW,
    ) -> BOOL;
    pub fn SymGetSymNext64(hProcess: HANDLE, Symbol: PIMAGEHLP_SYMBOL64) -> BOOL;
    pub fn SymGetSymNextW64(hProcess: HANDLE, Symbol: PIMAGEHLP_SYMBOLW64) -> BOOL;
    pub fn SymGetSymPrev64(hProcess: HANDLE, Symbol: PIMAGEHLP_SYMBOL64) -> BOOL;
    pub fn SymGetSymPrevW64(hProcess: HANDLE, Symbol: PIMAGEHLP_SYMBOLW64) -> BOOL;
    pub fn SymEnumSym(
        hProcess: HANDLE,
        BaseAddress: ULONG64,
        EnumSymbolsCallback: PSYM_ENUMERATESYMBOLS_CALLBACK,
        UserContext: PVOID,
    ) -> BOOL;
    pub fn SymEnumSymbols(
        hProcess: HANDLE,
        BaseAddress: ULONG64,
        NameMask: PCSTR,
        EnumSymbolsCallback: PSYM_ENUMERATESYMBOLS_CALLBACK,
        UserContext: PVOID,
    ) -> BOOL;
    pub fn SymEnumSymbolsW(
        hProcess: HANDLE,
        BaseAddress: ULONG64,
        NameMask: PCWSTR,
        EnumSymbolsCallback: PSYM_ENUMERATESYMBOLS_CALLBACKW,
        UserContext: PVOID,
    ) -> BOOL;
    pub fn SymEnumerateSymbols64(
        hProcess: HANDLE,
        BaseAddress: ULONG64,
        CallbackRoutine: PSYM_ENUMSYMBOLS_CALLBACK64,
        CallbackContext: PVOID,
    ) -> BOOL;
    pub fn SymEnumerateSymbolsW64(
        hProcess: HANDLE,
        BaseAddress: ULONG64,
        CallbackRoutine: PSYM_ENUMSYMBOLS_CALLBACK64W,
        CallbackContext: PVOID,
    ) -> BOOL;
    pub fn SymEnumSymbolsForAddr(
        hProcess: HANDLE,
        Addr: DWORD64,
        EnumSymbolsCallback: PSYM_ENUMERATESYMBOLS_CALLBACK,
        UserContext: PVOID,
    ) -> BOOL;
    pub fn SymEnumSymbolsForAddrW(
        hProcess: HANDLE,
        Addr: DWORD64,
        EnumSymbolsCallback: PSYM_ENUMERATESYMBOLS_CALLBACKW,
        UserContext: PVOID,
    ) -> BOOL;
    pub fn SymRegisterCallback64(
        hProcess: HANDLE,
        CallbackFunction: PSYMBOL_REGISTERED_CALLBACK64,
        UserContext: ULONG64,
    ) -> BOOL;
    pub fn SymRegisterCallbackW64(
        hProcess: HANDLE,
        CallbackFunction: PSYMBOL_REGISTERED_CALLBACK64,
        UserContext: ULONG64,
    ) -> BOOL;
    pub fn SymUnDName64(Symbol: PIMAGEHLP_SYMBOL64, UnDNameBuffer: PSTR, UnDNameBufferSize: DWORD) -> BOOL;
    pub fn SymMatchString(Mask: PCSTR, Name: PCSTR, CaseSensitive: BOOL) -> BOOL;
    pub fn SymMatchStringA(Mask: PCSTR, Name: PCSTR, CaseSensitive: BOOL) -> BOOL;
    pub fn SymMatchStringW(Mask: PCWSTR, Name: PCWSTR, CaseSensitive: BOOL) -> BOOL;
    pub fn SymSearch(
        hProcess: HANDLE,
        SubStringStart: ULONG64,
        SymTag: DWORD,
        SearchOptions: DWORD,
        SearchText: PCSTR,
        Address: DWORD64,
        EnumSymbolsCallback: PSYM_ENUMERATESYMBOLS_CALLBACK,
        UserContext: PVOID,
        Reserved: DWORD,
    ) -> BOOL;
    pub fn SymSearchW(
        hProcess: HANDLE,
        SubStringStart: ULONG64,
        SymTag: DWORD,
        SearchOptions: DWORD,
        SearchText: PCWSTR,
        Address: DWORD64,
        EnumSymbolsCallback: PSYM_ENUMERATESYMBOLS_CALLBACKW,
        UserContext: PVOID,
        Reserved: DWORD,
    ) -> BOOL;
    pub fn UnDecorateSymbolName(
        DecoratedName: PCSTR,
        UnDecoratedName: PSTR,
        UndecoratedLength: DWORD,
        Flags: DWORD,
    ) -> DWORD;
    pub fn UnDecorateSymbolNameW(
        DecoratedName: PCWSTR,
        UnDecoratedName: PWSTR,
        UndecoratedLength: DWORD,
        Flags: DWORD,
    ) -> DWORD;
    pub fn SymGetScope(hProcess: HANDLE, Address: ULONG64, Index: DWORD, Symbol: PSYMBOL_INFO) -> BOOL;
    pub fn SymGetScopeW(hProcess: HANDLE, Address: ULONG64, Index: DWORD, Symbol: PSYMBOL_INFOW) -> BOOL;
    pub fn SymFromIndex(
        hProcess: HANDLE,
        Address: ULONG64,
        Index: DWORD,
        Symbol: PSYMBOL_INFO,
    ) -> BOOL;
    pub fn SymFromIndexW(
        hProcess: HANDLE,
        Address: ULONG64,
        Index: DWORD,
        Symbol: PSYMBOL_INFOW,
    ) -> BOOL;
    pub fn SymAddSymbol(
        hProcess: HANDLE,
        Address: ULONG64,
        Name: PCSTR,
        Value: DWORD64,
        Size: DWORD,
        Flags: DWORD,
    ) -> BOOL;
    pub fn SymAddSymbolW(
        hProcess: HANDLE,
        Address: ULONG64,
        Name: PCWSTR,
        Value: DWORD64,
        Size: DWORD,
        Flags: DWORD,
    ) -> BOOL;
    pub fn SymDeleteSymbol(
        hProcess: HANDLE,
        Address: ULONG64,
        Name: PCSTR,
        Value: DWORD64,
        Size: DWORD,
    ) -> BOOL;
    pub fn SymDeleteSymbolW(
        hProcess: HANDLE,
        Address: ULONG64,
        Name: PCWSTR,
        Value: DWORD64,
        Size: DWORD,
    ) -> BOOL;

    // ---- Source Files ----
    pub fn SymEnumSourceFiles(
        hProcess: HANDLE,
        ModBase: ULONG64,
        Mask: PCSTR,
        EnumSourceFilesCallback: PSYM_ENUMSOURCEFILES_CALLBACK,
        UserContext: PVOID,
    ) -> BOOL;
    pub fn SymEnumSourceFilesW(
        hProcess: HANDLE,
        ModBase: ULONG64,
        Mask: PCWSTR,
        EnumSourceFilesCallback: PSYM_ENUMSOURCEFILES_CALLBACKW,
        UserContext: PVOID,
    ) -> BOOL;
    pub fn SymGetLineFromAddr64(
        hProcess: HANDLE,
        dwAddr: DWORD64,
        pdwDisplacement: PDWORD,
        Line: PIMAGEHLP_LINE64,
    ) -> BOOL;
    pub fn SymGetLineFromAddrW64(
        hProcess: HANDLE,
        dwAddr: DWORD64,
        pdwDisplacement: PDWORD,
        Line: PIMAGEHLP_LINEW64,
    ) -> BOOL;
    pub fn SymGetLinePrev64(hProcess: HANDLE, Line: PIMAGEHLP_LINE64) -> BOOL;
    pub fn SymGetLinePrevW64(hProcess: HANDLE, Line: PIMAGEHLP_LINEW64) -> BOOL;
    pub fn SymGetLineNext64(hProcess: HANDLE, Line: PIMAGEHLP_LINE64) -> BOOL;
    pub fn SymGetLineNextW64(hProcess: HANDLE, Line: PIMAGEHLP_LINEW64) -> BOOL;
    pub fn SymGetLineFromName64(
        hProcess: HANDLE,
        ModuleName: PCSTR,
        FileName: PCSTR,
        dwLinenumber: DWORD,
        plinenumber: PLONG,
        Line: PIMAGEHLP_LINE64,
    ) -> BOOL;
    pub fn SymGetLineFromNameW64(
        hProcess: HANDLE,
        ModuleName: PCWSTR,
        FileName: PCWSTR,
        dwLinenumber: DWORD,
        plinenumber: PLONG,
        Line: PIMAGEHLP_LINEW64,
    ) -> BOOL;
    pub fn SymGetFileLineOffsets64(
        hProcess: HANDLE,
        ModuleName: PCSTR,
        FileName: PCSTR,
        Buffer: PDWORD64,
        BufferEntries: ULONG,
    ) -> ULONG;
    pub fn SymGetSourceFile(
        hProcess: HANDLE,
        Address: ULONG64,
        ModuleName: PCSTR,
        SourceFile: PCSTR,
        Buffer: PSTR,
        BufferSize: DWORD,
    ) -> BOOL;
    pub fn SymGetSourceFileW(
        hProcess: HANDLE,
        Address: ULONG64,
        ModuleName: PCWSTR,
        SourceFile: PCWSTR,
        Buffer: PWSTR,
        BufferSize: DWORD,
    ) -> BOOL;
    pub fn SymGetSourceFileToken(
        hProcess: HANDLE,
        ModBase: ULONG64,
        FileSpec: PCSTR,
        Token: *mut PVOID,
        Size: *mut DWORD,
    ) -> BOOL;
    pub fn SymGetSourceFileTokenW(
        hProcess: HANDLE,
        ModBase: ULONG64,
        FileSpec: PCWSTR,
        Token: *mut PVOID,
        Size: *mut DWORD,
    ) -> BOOL;
    pub fn SymGetSourceFileFromToken(
        hProcess: HANDLE,
        Token: PVOID,
        ModuleName: PCSTR,
        SourceFile: PSTR,
        BufferSize: DWORD,
    ) -> BOOL;
    pub fn SymGetSourceFileFromTokenW(
        hProcess: HANDLE,
        Token: PVOID,
        ModuleName: PCWSTR,
        SourceFile: PWSTR,
        BufferSize: DWORD,
    ) -> BOOL;
    // C header: (HANDLE, PVOID, PCSTR, PCSTR, PSTR, DWORD) — 6 params.
    pub fn SymGetSourceVarFromToken(
        hProcess: HANDLE,
        Token: PVOID,
        ModuleName: PCSTR,
        SourceFile: PCSTR,
        Buffer: PSTR,
        BufferSize: DWORD,
    ) -> BOOL;
    pub fn SymGetSourceVarFromTokenW(
        hProcess: HANDLE,
        Token: PVOID,
        ModuleName: PCWSTR,
        SourceFile: PCWSTR,
        Buffer: PWSTR,
        BufferSize: DWORD,
    ) -> BOOL;
    pub fn SymEnumLines(
        hProcess: HANDLE,
        ModBase: ULONG64,
        ModuleName: PCSTR,
        FileName: PCSTR,
        EnumLinesCallback: PSYM_ENUMLINES_CALLBACK,
        UserContext: PVOID,
    ) -> BOOL;
    pub fn SymEnumLinesW(
        hProcess: HANDLE,
        ModBase: ULONG64,
        ModuleName: PCWSTR,
        FileName: PCWSTR,
        EnumLinesCallback: PSYM_ENUMLINES_CALLBACKW,
        UserContext: PVOID,
    ) -> BOOL;
    pub fn SymEnumSourceLines(
        hProcess: HANDLE,
        ModBase: ULONG64,
        ModuleName: PCSTR,
        FileName: PCSTR,
        LineStart: DWORD,
        LineEnd: DWORD,
        EnumLinesCallback: PSYM_ENUMLINES_CALLBACK,
        UserContext: PVOID,
    ) -> BOOL;
    pub fn SymEnumSourceLinesW(
        hProcess: HANDLE,
        ModBase: ULONG64,
        ModuleName: PCWSTR,
        FileName: PCWSTR,
        LineStart: DWORD,
        LineEnd: DWORD,
        EnumLinesCallback: PSYM_ENUMLINES_CALLBACKW,
        UserContext: PVOID,
    ) -> BOOL;

    // ---- File & image handling ----
    pub fn SymInitialize(hProcess: HANDLE, UserSearchPath: PCSTR, fInvadeProcess: BOOL) -> BOOL;
    pub fn SymInitializeW(hProcess: HANDLE, UserSearchPath: PCWSTR, fInvadeProcess: BOOL) -> BOOL;
    pub fn SymCleanup(hProcess: HANDLE) -> BOOL;
    pub fn FindDebugInfoFile(FileName: PCSTR, SymbolPath: PCSTR, DebugInfoFilePath: PSTR) -> HANDLE;
    pub fn FindDebugInfoFileEx(
        FileName: PCSTR,
        SymbolPath: PCSTR,
        DebugInfoFilePath: PSTR,
        CallbackRoutine: PFIND_DEBUG_FILE_CALLBACK,
        CallbackContext: PVOID,
    ) -> HANDLE;
    pub fn FindDebugInfoFileExW(
        FileName: PCWSTR,
        SymbolPath: PCWSTR,
        DebugInfoFilePath: PWSTR,
        CallbackRoutine: PFIND_DEBUG_FILE_CALLBACKW,
        CallbackContext: PVOID,
    ) -> HANDLE;
    pub fn SymFindDebugInfoFile(
        hProcess: HANDLE,
        FileName: PCSTR,
        DebugInfoFilePath: PSTR,
        CallbackRoutine: PFIND_DEBUG_FILE_CALLBACK,
        CallbackContext: PVOID,
    ) -> HANDLE;
    pub fn SymFindDebugInfoFileW(
        hProcess: HANDLE,
        FileName: PCWSTR,
        DebugInfoFilePath: PWSTR,
        CallbackRoutine: PFIND_DEBUG_FILE_CALLBACKW,
        CallbackContext: PVOID,
    ) -> HANDLE;
    pub fn FindFileInPath(
        hProcess: HANDLE,
        Reserved: PCSTR,
        FoundFile: PCSTR,
        CallbackData: PVOID,
        flags: DWORD,
        Dirs: DWORD,
        lpdwSecondError: DWORD,
        FilePathBuffer: PSTR,
        Callback: PFINDFILEINPATHCALLBACK,
        CallbackContext: PVOID,
    ) -> BOOL;
    pub fn SymFindFileInPath(
        hProcess: HANDLE,
        Reserved: PCSTR,
        FoundFile: PCSTR,
        CallbackData: PVOID,
        flags: DWORD,
        Dirs: DWORD,
        lpdwSecondError: DWORD,
        FilePathBuffer: PSTR,
        Callback: PFINDFILEINPATHCALLBACK,
        CallbackContext: PVOID,
    ) -> BOOL;
    pub fn SymFindFileInPathW(
        hProcess: HANDLE,
        Reserved: PCWSTR,
        FoundFile: PCWSTR,
        CallbackData: PVOID,
        flags: DWORD,
        Dirs: DWORD,
        lpdwSecondError: DWORD,
        FilePathBuffer: PWSTR,
        Callback: PFINDFILEINPATHCALLBACKW,
        CallbackContext: PVOID,
    ) -> BOOL;
    pub fn FindExecutableImage(FileName: PCSTR, SymbolPath: PCSTR, ImageFilePath: PSTR) -> HANDLE;
    pub fn FindExecutableImageEx(
        FileName: PCSTR,
        SymbolPath: PCSTR,
        ImageFilePath: PSTR,
        CallbackRoutine: PFIND_EXE_FILE_CALLBACK,
        CallbackContext: PVOID,
    ) -> HANDLE;
    pub fn FindExecutableImageExW(
        FileName: PCWSTR,
        SymbolPath: PCWSTR,
        ImageFilePath: PWSTR,
        CallbackRoutine: PFIND_EXE_FILE_CALLBACKW,
        CallbackContext: PVOID,
    ) -> HANDLE;
    pub fn SymFindExecutableImage(
        hProcess: HANDLE,
        FileName: PCSTR,
        ImageFilePath: PSTR,
        CallbackRoutine: PFIND_EXE_FILE_CALLBACK,
        CallbackContext: PVOID,
    ) -> HANDLE;
    pub fn SymFindExecutableImageW(
        hProcess: HANDLE,
        FileName: PCWSTR,
        ImageFilePath: PWSTR,
        CallbackRoutine: PFIND_EXE_FILE_CALLBACKW,
        CallbackContext: PVOID,
    ) -> HANDLE;
    pub fn ImageNtHeader(Base: PVOID) -> PIMAGE_NT_HEADERS;
    pub fn ImageDirectoryEntryToDataEx(
        Base: PVOID,
        MappedAsImage: BOOLEAN,
        DirectoryEntry: USHORT,
        Size: PULONG,
        FoundSection: *mut PIMAGE_SECTION_HEADER,
    ) -> PVOID;
    pub fn ImageDirectoryEntryToData(
        Base: PVOID,
        MappedAsImage: BOOLEAN,
        DirectoryEntry: USHORT,
        Size: PULONG,
    ) -> PVOID;
    pub fn ImageRvaToSection(
        NtHeaders: PIMAGE_NT_HEADERS,
        Base: PVOID,
        Rva: ULONG,
    ) -> PIMAGE_SECTION_HEADER;
    pub fn ImageRvaToVa(
        NtHeaders: PIMAGE_NT_HEADERS,
        Base: PVOID,
        Rva: ULONG,
        LastRvaSection: *mut PIMAGE_SECTION_HEADER,
    ) -> PVOID;
    pub fn SymGetSearchPath(hProcess: HANDLE, SearchPathBuffer: PSTR, SearchPathLength: DWORD) -> BOOL;
    pub fn SymGetSearchPathW(hProcess: HANDLE, SearchPathBuffer: PWSTR, SearchPathLength: DWORD) -> BOOL;
    pub fn SymSetSearchPath(hProcess: HANDLE, SearchPath: PCSTR) -> BOOL;
    pub fn SymSetSearchPathW(hProcess: HANDLE, SearchPath: PCWSTR) -> BOOL;
    pub fn GetTimestampForLoadedLibrary(M: HMODULE) -> DWORD;
    pub fn MakeSureDirectoryPathExists(MissingDirectoryPath: PCSTR) -> BOOL;
    pub fn SearchTreeForFile(RootPath: PCSTR, SearchFileName: PCSTR, SearchFilePath: PSTR) -> BOOL;
    pub fn SearchTreeForFileW(RootPath: PCWSTR, SearchFileName: PCWSTR, SearchFilePath: PWSTR) -> BOOL;
    pub fn EnumDirTree(
        hProcess: HANDLE,
        RootPath: PCSTR,
        InputName: PCSTR,
        OutputName: PSTR,
        CallbackRoutine: PENUMDIRTREE_CALLBACK,
        CallbackContext: PVOID,
    ) -> BOOL;
    pub fn EnumDirTreeW(
        hProcess: HANDLE,
        RootPath: PCWSTR,
        InputName: PCWSTR,
        OutputName: PWSTR,
        CallbackRoutine: PENUMDIRTREE_CALLBACKW,
        CallbackContext: PVOID,
    ) -> BOOL;
    pub fn SymMatchFileName(
        Name: PCSTR,
        Mask: PCSTR,
        FileNameStart: *mut PSTR,
        FileNameEnd: *mut PSTR,
    ) -> BOOL;
    pub fn SymMatchFileNameW(
        Name: PCWSTR,
        Mask: PCWSTR,
        FileNameStart: *mut PWSTR,
        FileNameEnd: *mut PWSTR,
    ) -> BOOL;
    pub fn SymSetHomeDirectory(hProcess: HANDLE, Dir: PCSTR) -> PCHAR;
    pub fn SymSetHomeDirectoryW(hProcess: HANDLE, Dir: PCWSTR) -> PWSTR;
    pub fn SymGetHomeDirectory(hProcess: DWORD, buffer: PSTR, size: usize) -> PCHAR;
    pub fn SymGetHomeDirectoryW(hProcess: DWORD, buffer: PWSTR, size: usize) -> PWSTR;

    // ---- Context management ----
    pub fn SymSetContext(
        hProcess: HANDLE,
        StackFrame: PIMAGEHLP_STACK_FRAME,
        Context: PIMAGEHLP_CONTEXT,
    ) -> BOOL;

    // ---- Stack management (64-bit) ----
    pub fn StackWalk64(
        MachineType: DWORD,
        hProcess: HANDLE,
        hThread: HANDLE,
        StackFrame: LPSTACKFRAME64,
        ContextRecord: PVOID,
        ReadMemoryRoutine: PREAD_PROCESS_MEMORY_ROUTINE64,
        FunctionTableAccessRoutine: PFUNCTION_TABLE_ACCESS_ROUTINE64,
        GetModuleBaseRoutine: PGET_MODULE_BASE_ROUTINE64,
        TranslateAddress: PTRANSLATE_ADDRESS_ROUTINE64,
    ) -> BOOL;
    pub fn SymFunctionTableAccess64(hProcess: HANDLE, AddrBase: DWORD64) -> PVOID;
    pub fn SymRegisterFunctionEntryCallback64(
        hProcess: HANDLE,
        Callback: PSYMBOL_FUNCENTRY_CALLBACK64,
        UserContext: ULONG64,
    ) -> BOOL;

    // ---- Version, global stuff ----
    pub fn ImagehlpApiVersion() -> LPAPI_VERSION;
    pub fn ImagehlpApiVersionEx(vers: LPAPI_VERSION) -> LPAPI_VERSION;
    pub fn MapDebugInformation(
        hFile: HANDLE,
        FileName: PCSTR,
        AlternateFileName: PCSTR,
        BaseAddress: ULONG,
    ) -> PIMAGE_DEBUG_INFORMATION;
    pub fn UnmapDebugInformation(ImageDebugInformation: PIMAGE_DEBUG_INFORMATION) -> BOOL;
    pub fn SymGetOptions() -> DWORD;
    pub fn SymSetOptions(SymOptions: DWORD) -> DWORD;
    pub fn SymSetParentWindow(hwParent: HWND) -> BOOL;
}

extern "system" {
    // ---- 32-bit functions (the header's `#else` branch) ----
    pub fn EnumerateLoadedModules(
        hProcess: HANDLE,
        EnumLoadedModulesCallback: PENUMLOADED_MODULES_CALLBACK,
        Parameter: PVOID,
    ) -> BOOL;
    pub fn StackWalk(
        MachineType: DWORD,
        hProcess: HANDLE,
        hThread: HANDLE,
        StackFrame: LPSTACKFRAME,
        ContextRecord: PVOID,
        ReadMemoryRoutine: PREAD_PROCESS_MEMORY_ROUTINE,
        FunctionTableAccessRoutine: PFUNCTION_TABLE_ACCESS_ROUTINE,
        GetModuleBaseRoutine: PGET_MODULE_BASE_ROUTINE,
        TranslateAddress: PTRANSLATE_ADDRESS_ROUTINE,
    ) -> BOOL;
    pub fn SymEnumerateModules(
        hProcess: HANDLE,
        CallbackRoutine: PSYM_ENUMMODULES_CALLBACK,
        CallbackContext: PVOID,
    ) -> BOOL;
    pub fn SymEnumerateSymbols(
        hProcess: HANDLE,
        BaseAddress: ULONG,
        CallbackRoutine: PSYM_ENUMSYMBOLS_CALLBACK,
        CallbackContext: PVOID,
    ) -> BOOL;
    pub fn SymEnumerateSymbolsW(
        hProcess: HANDLE,
        BaseAddress: ULONG,
        CallbackRoutine: PSYM_ENUMSYMBOLS_CALLBACKW,
        CallbackContext: PVOID,
    ) -> BOOL;
    pub fn SymFunctionTableAccess(hProcess: HANDLE, AddrBase: DWORD) -> PVOID;
    pub fn SymGetLineFromAddr(
        hProcess: HANDLE,
        dwAddr: DWORD,
        pdwDisplacement: PDWORD,
        Line: PIMAGEHLP_LINE,
    ) -> BOOL;
    pub fn SymGetLineFromAddrW(
        hProcess: HANDLE,
        dwAddr: DWORD,
        pdwDisplacement: PDWORD,
        Line: PIMAGEHLP_LINEW,
    ) -> BOOL;
    pub fn SymGetLineFromName(
        hProcess: HANDLE,
        ModuleName: PCSTR,
        FileName: PCSTR,
        dwLinenumber: DWORD,
        plinenumber: PLONG,
        Line: PIMAGEHLP_LINE,
    ) -> BOOL;
    pub fn SymGetLineNext(hProcess: HANDLE, Line: PIMAGEHLP_LINE) -> BOOL;
    pub fn SymGetLineNextW(hProcess: HANDLE, Line: PIMAGEHLP_LINEW) -> BOOL;
    pub fn SymGetLinePrev(hProcess: HANDLE, Line: PIMAGEHLP_LINE) -> BOOL;
    pub fn SymGetLinePrevW(hProcess: HANDLE, Line: PIMAGEHLP_LINEW) -> BOOL;
    pub fn SymGetModuleBase(hProcess: HANDLE, dwAddr: DWORD) -> DWORD;
    pub fn SymGetModuleInfo(hProcess: HANDLE, dwAddr: DWORD, ModuleInfo: PIMAGEHLP_MODULE) -> BOOL;
    pub fn SymGetModuleInfoW(hProcess: HANDLE, dwAddr: DWORD, ModuleInfo: PIMAGEHLP_MODULEW) -> BOOL;
    pub fn SymGetSymFromAddr(
        hProcess: HANDLE,
        dwAddr: DWORD,
        pdwDisplacement: PDWORD,
        Symbol: PIMAGEHLP_SYMBOL,
    ) -> BOOL;
    pub fn SymGetSymFromName(hProcess: HANDLE, Name: PCSTR, Symbol: PIMAGEHLP_SYMBOL) -> BOOL;
    pub fn SymGetSymNext(hProcess: HANDLE, Symbol: PIMAGEHLP_SYMBOL) -> BOOL;
    pub fn SymGetSymNextW(hProcess: HANDLE, Symbol: PIMAGEHLP_SYMBOLW) -> BOOL;
    pub fn SymGetSymPrev(hProcess: HANDLE, Symbol: PIMAGEHLP_SYMBOL) -> BOOL;
    pub fn SymGetSymPrevW(hProcess: HANDLE, Symbol: PIMAGEHLP_SYMBOLW) -> BOOL;
    pub fn SymLoadModule(
        hProcess: HANDLE,
        hFile: HANDLE,
        ImageName: PCSTR,
        ModuleName: PCSTR,
        BaseOfDll: DWORD,
        DllSize: DWORD,
    ) -> DWORD;
    pub fn SymRegisterCallback(
        hProcess: HANDLE,
        CallbackFunction: PSYMBOL_REGISTERED_CALLBACK,
        UserContext: PVOID,
    ) -> BOOL;
    pub fn SymRegisterFunctionEntryCallback(
        hProcess: HANDLE,
        Callback: PSYMBOL_FUNCENTRY_CALLBACK,
        UserContext: PVOID,
    ) -> BOOL;
    pub fn SymRefreshModuleList(hProcess: HANDLE) -> BOOL;
    pub fn SymUnDName(Symbol: PIMAGEHLP_SYMBOL, UnDNameBuffer: PSTR, UnDNameBufferSize: DWORD) -> BOOL;
    pub fn SymUnloadModule(hProcess: HANDLE, BaseOfDll: DWORD) -> BOOL;
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::mem::{offset_of, size_of};

    #[test]
    fn symf_and_symopt_spot() {
        assert_eq!(SYMF_OMAP_GENERATED, 0x00000001);
        assert_eq!(SYMF_FUNCTION, 0x00000800);
        assert_eq!(SYMF_TLSREL, 0x00004000);
        assert_eq!(SYMOPT_CASE_INSENSITIVE, 0x00000001);
        assert_eq!(SYMOPT_USE_DEFAULTS, 0x00001000);
        assert_eq!(SYMOPT_INCLUDE_32BIT_MODULES, 0x00002000);
        assert_eq!(SYMOPT_IGNORE_IMAGEDIR, 0x00200000);
        assert_eq!(SYMOPT_DEBUG, 0x80000000);
        // SYMFLAG_* mirrors SYMF_* values (with SLOT added)
        assert_eq!(SYMFLAG_REGISTER, SYMF_REGISTER);
        assert_eq!(SYMFLAG_SLOT, 0x00008000);
        assert_eq!(IMAGEHLP_SYMBOL_INFO_REGISTER, SYMF_REGISTER);
        assert_eq!(IMAGEHLP_SYMBOL_FUNCTION, SYMF_FUNCTION);
        assert_eq!(SLMFLAG_VIRTUAL, 0x1);
        assert_eq!(SLMFLAG_NO_SYMBOLS, 0x4);
    }

    #[test]
    fn enums_exact_values() {
        assert_eq!(ADDRESS_MODE::AddrMode1616 as u32, 0);
        assert_eq!(ADDRESS_MODE::AddrModeFlat as u32, 3);
        assert_eq!(SYM_TYPE::SymNone as u32, 0);
        assert_eq!(SYM_TYPE::SymPdb as u32, 3);
        assert_eq!(SYM_TYPE::NumSymTypes as u32, 9);
        assert_eq!(MINIDUMP_CALLBACK_TYPE::ModuleCallback as u32, 0);
        assert_eq!(MINIDUMP_CALLBACK_TYPE::MemoryCallback as u32, 5);
        assert_eq!(MINIDUMP_STREAM_TYPE::ThreadListStream as u32, 3);
        assert_eq!(MINIDUMP_STREAM_TYPE::ThreadInfoListStream as u32, 17);
        assert_eq!(MINIDUMP_STREAM_TYPE::LastReservedStream as u32, 0xffff);
        assert_eq!(IMAGEHLP_SYMBOL_TYPE_INFO::TI_GET_SYMTAG as u32, 0);
        assert_eq!(
            IMAGEHLP_SYMBOL_TYPE_INFO::TI_GET_CALLING_CONVENTION as u32,
            26
        );
        assert_eq!(sevInfo, 0);
        assert_eq!(sevMax, 4);
        assert_eq!(EVENT_SRCSPEW, EVENT_SRCSPEW_START);
        assert_eq!(EVENT_SRCSPEW_END, 199);
    }

    #[test]
    fn minidump_consts() {
        assert_eq!(MINIDUMP_SIGNATURE, 0x504D444D);
        assert_eq!(MINIDUMP_VERSION, 42899);
        assert_eq!(MiniDumpNormal, 0);
        assert_eq!(MiniDumpWithFullMemory | MiniDumpWithHandleData, 0x0006);
        assert_eq!(MiniDumpWithCodeSegs, 0x2000);
        assert_eq!(ThreadWriteThread | ThreadWriteContext, 0x0005);
        assert_eq!(ModuleWriteCodeSegs, 0x0040);
        assert_eq!(ModuleReferencedByMemory, 0x0010);
        assert_eq!(MINIDUMP_MISC1_PROCESS_ID, 0x00000001);
        assert_eq!(MINIDUMP_MISC1_PROCESS_TIMES, 0x00000002);
        // packed(4) on-disk sizes
        assert_eq!(size_of::<MINIDUMP_LOCATION_DESCRIPTOR>(), 8);
        assert_eq!(size_of::<MINIDUMP_LOCATION_DESCRIPTOR64>(), 16);
        assert_eq!(size_of::<MINIDUMP_DIRECTORY>(), 12);
        assert_eq!(size_of::<MINIDUMP_HEADER>(), 32);
        assert_eq!(size_of::<MINIDUMP_MEMORY_DESCRIPTOR>(), 16);
        assert_eq!(size_of::<MINIDUMP_MISC_INFO>(), 24);
        assert_eq!(size_of::<VS_FIXEDFILEINFO>(), 52);
        assert_eq!(size_of::<MINIDUMP_MODULE>(), 108);
        assert_eq!(size_of::<MINIDUMP_STRING>(), 8); // packed(4): align rounds 6 -> 8
        assert_eq!(size_of::<MINIDUMP_SYSTEM_INFO>(), 56);
        assert_eq!(offset_of!(MINIDUMP_HEADER, Flags), 24);
    }

    #[test]
    fn struct_layouts_addr_and_symbol() {
        assert_eq!(size_of::<ADDRESS>(), 12);
        assert_eq!(size_of::<ADDRESS64>(), 16);
        assert_eq!(offset_of!(ADDRESS64, Mode), 12);
        assert_eq!(offset_of!(IMAGEHLP_SYMBOL64, Address), 8);
        assert_eq!(offset_of!(IMAGEHLP_SYMBOL64, Name), 28);
        assert_eq!(size_of::<IMAGEHLP_SYMBOL64>(), 32);
        // SYMBOL_INFO: Name starts at 84 (offsets are arch-independent here)
        assert_eq!(offset_of!(SYMBOL_INFO, Reserved), 8);
        assert_eq!(offset_of!(SYMBOL_INFO, ModBase), 32);
        assert_eq!(offset_of!(SYMBOL_INFO, Name), 84);
        assert_eq!(size_of::<SYMBOL_INFO>(), 88);
        assert_eq!(size_of::<SYMBOL_INFO_PACKAGE>(), 2096); // 88 + 2001 rounded to align 8
        assert_eq!(size_of::<API_VERSION>(), 8);
        assert_eq!(size_of::<GUID>(), 16);
        assert_eq!(size_of::<KDHELP>(), 28);
        assert_eq!(offset_of!(KDHELP64, Reserved), 48);
        assert_eq!(size_of::<TI_FINDCHILDREN_PARAMS>(), 12);
    }

    #[test]
    fn module_and_line_sizes() {
        // IMAGEHLP_MODULE64: CVData is MAX_PATH*3 = 780 CHARs
        assert_eq!(MAX_PATH, 260);
        assert_eq!(MAX_SYM_NAME, 2000);
        assert_eq!(
            offset_of!(IMAGEHLP_MODULE64, CVData)
                + MAX_PATH * 3,
            offset_of!(IMAGEHLP_MODULE64, PdbSig)
                - 0 // CVData end may be padded to PdbSig alignment (4) — exact in practice
        );
        assert_eq!(size_of::<IMAGEHLP_LINE64>(), 40);
        assert_eq!(size_of::<SOURCEFILE>(), 16);
        assert_eq!(size_of::<MODLOAD_DATA>(), 24);
        assert_eq!(size_of::<IMAGEHLP_STACK_FRAME>(), 128);
        assert_eq!(hdBase, 0);
        assert_eq!(hdMax, 3);
    }

    #[test]
    fn misc_consts() {
        assert_eq!(API_VERSION_NUMBER, 9);
        assert_eq!(CBA_READ_MEMORY, 0x00000006);
        assert_eq!(CBA_DEBUG_INFO, 0x10000000);
        assert_eq!(DBHHEADER_DEBUGDIRS, 0x1);
        assert_eq!(UNDNAME_NO_THISTYPE, 0x0060);
        assert_eq!(UNDNAME_NO_SPECIAL_SYMS, 0x4000);
        assert_eq!(SYMSEARCH_RECURSE, 0x02);
        assert_eq!(IMAGEHLP_GET_TYPE_INFO_CHILDREN, 0x00000002);
        assert_eq!(SSRVOPT_RESET, usize::MAX);
        assert_eq!(SSRVOPT_DOWNSTREAM_STORE, 0x2000);
        assert_eq!(SSRVACTION_EVENT, 3);
    }
}




