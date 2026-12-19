//! Порт `xash3d/loader/wine/winbase.h` (1777 строк, Wine/MPlayer) в Rust.
//!
//! PASS 1: только объявления. Структуры/union/typedef/константы — как в
//! исходнике (`repr(C)`; регион от `#include "pshpack1.h"` до
//! `#include "poppack.h"`, строки 7–1075, — `#[repr(C, packed(1))]`),
//! функции — только сигнатуры в `extern "system"` блоке (без тел).
//!
//! Зависимые типы из `basetsd.h`/`windef.h`/`winnt.h`/`winestring.h`
//! объявлены локально ниже в секции `dedup` (нужно свести с каноническими
//! батчами windef/winnt при общей сборке): базовые скаляры, хэндлы,
//! `EXCEPTION_RECORD`, `LARGE_INTEGER`/`ULARGE_INTEGER`, SID/ACL/
//! SECURITY_DESCRIPTOR, `GENERIC_MAPPING`, `PRIVILEGE_SET`/`LUID`,
//! enum-алиасы `TOKEN_INFORMATION_CLASS`/`SECURITY_IMPERSONATION_LEVEL`/
//! `SID_NAME_USE`, `CONTEXT`, `DATEFMT_ENUMPROC*`/`TIMEFMT_ENUMPROC*`,
//! `STATUS_*`, `THREAD_BASE_PRIORITY_*`.
//!
//! Особенности исходника, отражённые ниже:
//! - `WINELIB_NAME_AW(X)`: generic-имя `X` (#define на A/W вариант).
//!   Для типов generic-алиас = A-вариант (как при отсутствии UNICODE);
//!   для функций и `RT_*` — см. секции констант/функций.
//! - Битовые поля (`DCB`, `LDT_ENTRY.Bits`) в Rust стабильно не выражаются:
//!   они представлены одним `DWORD`-словом + методами-аксессорами с
//!   документированными сдвигами (little-endian порядок битов в C).
//! - `WIN32_FILE_ATTRIBUTES_DATA` — тег структуры (мн. число), typedef —
//!   `WIN32_FILE_ATTRIBUTE_DATA` (ед. число); в Rust оба имени есть.
//! - ULARGE_INTEGER в Wine: `QuadPart: LONGLONG`, `HighPart: LONG`
//!   (не unsigned) — сохранено как в исходнике.
//! - `DWORD` в windef.h — `unsigned long`; нормализован к оконному
//!   `u32` (LLP64), `LONG` — к `i32`.

#![allow(non_snake_case, non_camel_case_types, non_upper_case_globals, dead_code)]

use std::ffi::c_void;

// ======================= dedup: зависимые типы (basetsd/windef/winnt) =======================
/// dedup (windef.h): `typedef unsigned char BYTE;`
pub type BYTE = u8;
/// dedup (windef.h): `typedef unsigned short WORD;`
pub type WORD = u16;
/// dedup (windef.h): `typedef unsigned long DWORD;` — нормализован к u32 (LLP64).
pub type DWORD = u32;
/// dedup (windef.h): `typedef long LONG;` — нормализован к i32 (LLP64).
pub type LONG = i32;
/// dedup (windef.h): `typedef unsigned long ULONG;` — нормализован к u32.
pub type ULONG = u32;
/// dedup (windef.h): `typedef int INT;`
pub type INT = i32;
/// dedup (windef.h): `typedef unsigned int UINT;`
pub type UINT = u32;
/// dedup (windef.h): `typedef char CHAR;`
pub type CHAR = i8;
/// dedup (windef.h): `typedef unsigned char UCHAR;`
pub type UCHAR = u8;
/// dedup (basetsd.h): `typedef __int16 INT16;`
pub type INT16 = i16;
/// dedup (windef.h/basetsd): `typedef unsigned short UINT16;`
pub type UINT16 = u16;
/// dedup (windef.h): `typedef unsigned short WCHAR;`
pub type WCHAR = u16;
/// dedup (windef.h): `typedef int WIN_BOOL;`
pub type WIN_BOOL = i32;
/// dedup (windef.h): `typedef unsigned short WIN_BOOL16;`
pub type WIN_BOOL16 = u16;
/// dedup (windef.h): `typedef void VOID;`
pub type VOID = c_void;
/// dedup (windef.h): `typedef LONG LRESULT;` (нужен FARPROC)
pub type LRESULT = LONG;
/// dedup (basetsd.h): `typedef __int64 LONGLONG;`
pub type LONGLONG = i64;
/// dedup (basetsd.h, 32-bit ветка): `typedef __uint32 ULONG_PTR;` —
/// здесь взят 64-битный вариант (`usize`), как в оконном LP64; на dedup сверить.
pub type ULONG_PTR = usize;
/// dedup (basetsd.h): `typedef UINT_PTR SIZE_T;`
pub type SIZE_T = usize;
/// dedup (windef.h): `typedef VOID* HANDLE;`
pub type HANDLE = *mut c_void;
/// dedup (windef.h): `typedef VOID* PVOID;`
pub type PVOID = *mut c_void;
/// dedup (windef.h): `typedef VOID* LPVOID;`
pub type LPVOID = *mut c_void;
/// dedup (windef.h): `typedef const VOID* LPCVOID;`
pub type LPCVOID = *const c_void;
/// dedup (windef.h): `typedef HANDLE *LPHANDLE;` / PHANDLE в winnt.
pub type PHANDLE = *mut HANDLE;
/// dedup (windef.h): HANDLE-алиасы.
pub type HMODULE = HANDLE;
/// dedup (windef.h): `typedef HANDLE HINSTANCE;` (32-bit ветка)
pub type HINSTANCE = HANDLE;
/// dedup (windef.h): `typedef HANDLE HRSRC;`
pub type HRSRC = HANDLE;
/// dedup (windef.h): `typedef HANDLE HGLOBAL;`
pub type HGLOBAL = HANDLE;
/// dedup (windef.h): `typedef HANDLE HLOCAL;`
pub type HLOCAL = HANDLE;
/// dedup (windef.h): `typedef HANDLE HFILE;`
pub type HFILE = HANDLE;
/// dedup (windef.h): `typedef UINT16 HANDLE16;`
pub type HANDLE16 = u16;
/// dedup (windef.h): DECLARE_HANDLE16(HINSTANCE) » `HINSTANCE16`.
pub type HINSTANCE16 = HANDLE16;
/// dedup (windef.h): `typedef HINSTANCE16 HMODULE16;`
pub type HMODULE16 = HINSTANCE16;
/// dedup (windef.h): `typedef HANDLE16 HGLOBAL16;`
pub type HGLOBAL16 = HANDLE16;
/// dedup (windef.h): DECLARE_HANDLE16(HFILE) » `HFILE16`.
pub type HFILE16 = HANDLE16;
/// dedup (windef.h): `typedef WORD ATOM;`
pub type ATOM = WORD;
/// dedup (windef.h): `typedef DWORD LCID;`
pub type LCID = DWORD;
/// dedup (windef.h): `typedef WORD LANGID;`
pub type LANGID = WORD;
/// dedup (windef.h): `typedef DWORD LCTYPE;`
pub type LCTYPE = DWORD;
/// dedup (windef.h): `typedef DWORD SEGPTR;`
pub type SEGPTR = DWORD;
/// dedup (windef.h): `typedef LRESULT CALLBACK (*FARPROC)(void);`
pub type FARPROC = unsafe extern "system" fn() -> LRESULT;
/// dedup (windef.h): строковые указатели.
pub type LPSTR = *mut CHAR;
pub type LPCSTR = *const CHAR;
pub type LPWSTR = *mut WCHAR;
pub type LPCWSTR = *const WCHAR;
/// dedup (windef.h): числовые указатели.
pub type LPDWORD = *mut DWORD;
pub type PDWORD = *mut DWORD;
pub type LPWORD = *mut WORD;
pub type LPLONG = *mut LONG;
pub type PLONG = *mut LONG;
pub type LPWIN_BOOL = *mut WIN_BOOL;
pub type PUCHAR = *mut UCHAR;

/// dedup (winnt.h): `EXCEPTION_MAXIMUM_PARAMETERS = 15`.
pub const EXCEPTION_MAXIMUM_PARAMETERS: u32 = 15;
/// dedup (winnt.h) STATUS_*: значения взяты из winnt.h.
pub const STATUS_SUCCESS: u32 = 0x00000000;
pub const STATUS_WAIT_0: u32 = 0x00000000;
pub const STATUS_ABANDONED_WAIT_0: u32 = 0x00000080;
pub const STATUS_USER_APC: u32 = 0x000000C0;
pub const STATUS_TIMEOUT: u32 = 0x00000102;
pub const STATUS_PENDING: u32 = 0x00000103;
pub const STATUS_GUARD_PAGE_VIOLATION: u32 = 0x80000001;
pub const STATUS_DATATYPE_MISALIGNMENT: u32 = 0x80000002;
pub const STATUS_BREAKPOINT: u32 = 0x80000003;
pub const STATUS_SINGLE_STEP: u32 = 0x80000004;
pub const STATUS_ACCESS_VIOLATION: u32 = 0xC0000005;
pub const STATUS_IN_PAGE_ERROR: u32 = 0xC0000006;
pub const STATUS_INVALID_HANDLE: u32 = 0xC0000008;
pub const STATUS_ILLEGAL_INSTRUCTION: u32 = 0xC000001D;
pub const STATUS_NONCONTINUABLE_EXCEPTION: u32 = 0xC0000025;
pub const STATUS_INVALID_DISPOSITION: u32 = 0xC0000026;
pub const STATUS_ARRAY_BOUNDS_EXCEEDED: u32 = 0xC000008C;
pub const STATUS_FLOAT_DENORMAL_OPERAND: u32 = 0xC000008D;
pub const STATUS_FLOAT_DIVIDE_BY_ZERO: u32 = 0xC000008E;
pub const STATUS_FLOAT_INEXACT_RESULT: u32 = 0xC000008F;
pub const STATUS_FLOAT_INVALID_OPERATION: u32 = 0xC0000090;
pub const STATUS_FLOAT_OVERFLOW: u32 = 0xC0000091;
pub const STATUS_FLOAT_STACK_CHECK: u32 = 0xC0000092;
pub const STATUS_FLOAT_UNDERFLOW: u32 = 0xC0000093;
pub const STATUS_INTEGER_DIVIDE_BY_ZERO: u32 = 0xC0000094;
pub const STATUS_INTEGER_OVERFLOW: u32 = 0xC0000095;
pub const STATUS_PRIVILEGED_INSTRUCTION: u32 = 0xC0000096;
pub const STATUS_STACK_OVERFLOW: u32 = 0xC00000FD;
pub const STATUS_CONTROL_C_EXIT: u32 = 0xC000013A;
/// dedup (winnt.h): THREAD_BASE_PRIORITY_*.
pub const THREAD_BASE_PRIORITY_LOWRT: i32 = 15;
pub const THREAD_BASE_PRIORITY_MAX: i32 = 2;
pub const THREAD_BASE_PRIORITY_MIN: i32 = -2;
pub const THREAD_BASE_PRIORITY_IDLE: i32 = -15;

/// dedup (winnt.h): EXCEPTION_RECORD (точная структура оттуда).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct EXCEPTION_RECORD {
    pub ExceptionCode: DWORD,
    pub ExceptionFlags: DWORD,
    pub ExceptionRecord: *mut EXCEPTION_RECORD,
    pub ExceptionAddress: LPVOID,
    pub NumberParameters: DWORD,
    pub ExceptionInformation: [DWORD; 15],
}
pub type PEXCEPTION_RECORD = *mut EXCEPTION_RECORD;

/// dedup (winnt.h): LARGE_INTEGER union.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct LARGE_INTEGER_DUMMYSTRUCTNAME { pub LowPart: DWORD, pub HighPart: LONG }
#[repr(C)]
#[derive(Clone, Copy)]
pub union LARGE_INTEGER {
    pub DUMMYSTRUCTNAME: LARGE_INTEGER_DUMMYSTRUCTNAME,
    pub QuadPart: LONGLONG,
}
pub type LPLARGE_INTEGER = *mut LARGE_INTEGER;
pub type PLARGE_INTEGER = *mut LARGE_INTEGER;
/// dedup (winnt.h): ULARGE_INTEGER union (в Wine QuadPart — LONGLONG, как в оригинале).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ULARGE_INTEGER_DUMMYSTRUCTNAME { pub LowPart: DWORD, pub HighPart: LONG }
#[repr(C)]
#[derive(Clone, Copy)]
pub union ULARGE_INTEGER {
    pub DUMMYSTRUCTNAME: ULARGE_INTEGER_DUMMYSTRUCTNAME,
    pub QuadPart: LONGLONG,
}
pub type LPULARGE_INTEGER = *mut ULARGE_INTEGER;
pub type PULARGE_INTEGER = *mut ULARGE_INTEGER;
/// dedup (winnt.h): `typedef LARGE_INTEGER LUID,*PLUID;`
pub type LUID = LARGE_INTEGER;
pub type PLUID = *mut LUID;
/// dedup (winnt.h): LUID_AND_ATTRIBUTES.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct LUID_AND_ATTRIBUTES { pub Luid: LUID, pub Attributes: DWORD }
/// dedup (winnt.h): PRIVILEGE_SET (`Privilege[ANYSIZE_ARRAY]` — flexible array, здесь [1]).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct PRIVILEGE_SET {
    pub PrivilegeCount: DWORD,
    pub Control: DWORD,
    pub Privilege: [LUID_AND_ATTRIBUTES; 1],
}
pub type PPRIVILEGE_SET = *mut PRIVILEGE_SET;
/// dedup (winnt.h): GENERIC_MAPPING.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct GENERIC_MAPPING {
    pub GenericRead: DWORD,
    pub GenericWrite: DWORD,
    pub GenericExecute: DWORD,
    pub GenericAll: DWORD,
}
pub type PGENERIC_MAPPING = *mut GENERIC_MAPPING;
/// dedup (winnt.h): SID_IDENTIFIER_AUTHORITY.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SID_IDENTIFIER_AUTHORITY { pub Value: [BYTE; 6] }
pub type PSID_IDENTIFIER_AUTHORITY = *mut SID_IDENTIFIER_AUTHORITY;
pub type LPSID_IDENTIFIER_AUTHORITY = *mut SID_IDENTIFIER_AUTHORITY;
/// dedup (winnt.h): SID (`SubAuthority[1]` — flexible array, здесь [1]).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SID {
    pub Revision: BYTE,
    pub SubAuthorityCount: BYTE,
    pub IdentifierAuthority: SID_IDENTIFIER_AUTHORITY,
    pub SubAuthority: [DWORD; 1],
}
pub type PSID = *mut SID;
/// dedup (winnt.h): ACL.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ACL {
    pub AclRevision: BYTE,
    pub Sbz1: BYTE,
    pub AclSize: WORD,
    pub AceCount: WORD,
    pub Sbz2: WORD,
}
pub type PACL = *mut ACL;
/// dedup (winnt.h): SECURITY_DESCRIPTOR.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SECURITY_DESCRIPTOR {
    pub Revision: BYTE,
    pub Sbz1: BYTE,
    pub Control: SECURITY_DESCRIPTOR_CONTROL,
    pub Owner: PSID,
    pub Group: PSID,
    pub Sacl: PACL,
    pub Dacl: PACL,
}
pub type PSECURITY_DESCRIPTOR = *mut SECURITY_DESCRIPTOR;
/// dedup (winnt.h): `typedef DWORD SECURITY_INFORMATION,*PSECURITY_INFORMATION;`
pub type SECURITY_INFORMATION = DWORD;
pub type PSECURITY_INFORMATION = *mut SECURITY_INFORMATION;
/// dedup (winnt.h): `typedef WORD SECURITY_DESCRIPTOR_CONTROL,*PSECURITY_DESCRIPTOR_CONTROL;`
pub type SECURITY_DESCRIPTOR_CONTROL = WORD;
pub type PSECURITY_DESCRIPTOR_CONTROL = *mut SECURITY_DESCRIPTOR_CONTROL;
/// dedup (winnt.h): TOKEN_INFORMATION_CLASS (enum » алиас i32 + константы).
pub type TOKEN_INFORMATION_CLASS = i32;
pub const TokenUser: TOKEN_INFORMATION_CLASS = 1;
pub const TokenGroups: TOKEN_INFORMATION_CLASS = 2;
pub const TokenPrivileges: TOKEN_INFORMATION_CLASS = 3;
pub const TokenOwner: TOKEN_INFORMATION_CLASS = 4;
pub const TokenPrimaryGroup: TOKEN_INFORMATION_CLASS = 5;
pub const TokenDefaultDacl: TOKEN_INFORMATION_CLASS = 6;
pub const TokenSource: TOKEN_INFORMATION_CLASS = 7;
pub const TokenType: TOKEN_INFORMATION_CLASS = 8;
pub const TokenImpersonationLevel: TOKEN_INFORMATION_CLASS = 9;
pub const TokenStatistics: TOKEN_INFORMATION_CLASS = 10;
/// dedup (winnt.h): SECURITY_IMPERSONATION_LEVEL (enum » алиас i32 + константы).
pub type SECURITY_IMPERSONATION_LEVEL = i32;
pub const SecurityAnonymous: SECURITY_IMPERSONATION_LEVEL = 0;
pub const SecurityIdentification: SECURITY_IMPERSONATION_LEVEL = 1;
pub const SecurityImpersonation: SECURITY_IMPERSONATION_LEVEL = 2;
pub const SecurityDelegation: SECURITY_IMPERSONATION_LEVEL = 3;
pub type PSECURITY_IMPERSONATION_LEVEL = *mut SECURITY_IMPERSONATION_LEVEL;
/// dedup (winnt.h): SID_NAME_USE / tagSID_NAME_USE (enum » алиас i32 + константы).
pub type SID_NAME_USE = i32;
pub const SidTypeUser: SID_NAME_USE = 1;
pub const SidTypeGroup: SID_NAME_USE = 2;
pub const SidTypeDomain: SID_NAME_USE = 3;
pub const SidTypeAlias: SID_NAME_USE = 4;
pub const SidTypeWellKnownGroup: SID_NAME_USE = 5;
pub const SidTypeDeletedAccount: SID_NAME_USE = 6;
pub const SidTypeInvalid: SID_NAME_USE = 7;
pub const SidTypeUnknown: SID_NAME_USE = 8;
pub type PSID_NAME_USE = *mut SID_NAME_USE;
/// dedup (winnt.h): CONTEXT архитектуро-зависим (86/AMD64/др. ветки) — opaque.
#[repr(C)]
pub struct CONTEXT { pub _opaque: [u8; 0] }
pub type PCONTEXT = *mut CONTEXT;
/// dedup (windef.h): DATEFMT_ENUMPROC*.
pub type DATEFMT_ENUMPROCA = unsafe extern "system" fn(LPSTR) -> WIN_BOOL;
pub type DATEFMT_ENUMPROCW = unsafe extern "system" fn(LPWSTR) -> WIN_BOOL;
pub type DATEFMT_ENUMPROC = DATEFMT_ENUMPROCA;
/// dedup (windef.h): TIMEFMT_ENUMPROC*.
pub type TIMEFMT_ENUMPROCA = unsafe extern "system" fn(LPSTR) -> WIN_BOOL;
pub type TIMEFMT_ENUMPROCW = unsafe extern "system" fn(LPWSTR) -> WIN_BOOL;
pub type TIMEFMT_ENUMPROC = TIMEFMT_ENUMPROCA;


// ======================= структуры winbase.h (строки 10–1074: packed(1)) =======================

/// `typedef struct tagCOORD { INT16 x; INT16 y; } COORD,*LPCOORD;` (строка 10)
#[repr(C, packed(1))]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct COORD { pub x: INT16, pub y: INT16 }
pub type LPCOORD = *mut COORD;

/// `typedef DWORD CALLBACK (*LPTHREAD_START_ROUTINE)(LPVOID);` (строка 20)
pub type LPTHREAD_START_ROUTINE = unsafe extern "system" fn(LPVOID) -> DWORD;

/// EXCEPTION_DEBUG_INFO (строка 32)
#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub struct EXCEPTION_DEBUG_INFO {
    pub ExceptionRecord: EXCEPTION_RECORD,
    pub dwFirstChance: DWORD,
}
/// CREATE_THREAD_DEBUG_INFO (строка 37)
#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub struct CREATE_THREAD_DEBUG_INFO {
    pub hThread: HANDLE,
    pub lpThreadLocalBase: LPVOID,
    pub lpStartAddress: LPTHREAD_START_ROUTINE,
}
/// CREATE_PROCESS_DEBUG_INFO (строка 43)
#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub struct CREATE_PROCESS_DEBUG_INFO {
    pub hFile: HANDLE,
    pub hProcess: HANDLE,
    pub hThread: HANDLE,
    pub lpBaseOfImage: LPVOID,
    pub dwDebugInfoFileOffset: DWORD,
    pub nDebugInfoSize: DWORD,
    pub lpThreadLocalBase: LPVOID,
    pub lpStartAddress: LPTHREAD_START_ROUTINE,
    pub lpImageName: LPVOID,
    pub fUnicode: WORD,
}
/// EXIT_THREAD_DEBUG_INFO (строка 56)
#[repr(C, packed(1))]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EXIT_THREAD_DEBUG_INFO { pub dwExitCode: DWORD }
/// EXIT_PROCESS_DEBUG_INFO (строка 60)
#[repr(C, packed(1))]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EXIT_PROCESS_DEBUG_INFO { pub dwExitCode: DWORD }
/// LOAD_DLL_DEBUG_INFO (строка 64)
#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub struct LOAD_DLL_DEBUG_INFO {
    pub hFile: HANDLE,
    pub lpBaseOfDll: LPVOID,
    pub dwDebugInfoFileOffset: DWORD,
    pub nDebugInfoSize: DWORD,
    pub lpImageName: LPVOID,
    pub fUnicode: WORD,
}
/// UNLOAD_DLL_DEBUG_INFO (строка 73)
#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub struct UNLOAD_DLL_DEBUG_INFO { pub lpBaseOfDll: LPVOID }
/// OUTPUT_DEBUG_STRING_INFO (строка 77)
#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub struct OUTPUT_DEBUG_STRING_INFO {
    pub lpDebugStringData: LPSTR,
    pub fUnicode: WORD,
    pub nDebugStringLength: WORD,
}
/// RIP_INFO (строка 83)
#[repr(C, packed(1))]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RIP_INFO { pub dwError: DWORD, pub dwType: DWORD }
/// анонимный union `u` внутри DEBUG_EVENT (строка 92).
#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub union DEBUG_EVENT_U {
    pub Exception: EXCEPTION_DEBUG_INFO,
    pub CreateThread: CREATE_THREAD_DEBUG_INFO,
    pub CreateProcessInfo: CREATE_PROCESS_DEBUG_INFO,
    pub ExitThread: EXIT_THREAD_DEBUG_INFO,
    pub ExitProcess: EXIT_PROCESS_DEBUG_INFO,
    pub LoadDll: LOAD_DLL_DEBUG_INFO,
    pub UnloadDll: UNLOAD_DLL_DEBUG_INFO,
    pub DebugString: OUTPUT_DEBUG_STRING_INFO,
    pub RipInfo: RIP_INFO,
}
/// DEBUG_EVENT (строка 88): `typedef struct DEBUG_EVENT {...} DEBUG_EVENT,*LPDEBUG_EVENT;`
#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub struct DEBUG_EVENT {
    pub dwDebugEventCode: DWORD,
    pub dwProcessId: DWORD,
    pub dwThreadId: DWORD,
    pub u: DEBUG_EVENT_U,
}
pub type LPDEBUG_EVENT = *mut DEBUG_EVENT;

/// OFSTRUCT (строка 106), `OFS_MAXPATHNAME = 128`.
#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub struct OFSTRUCT {
    pub cBytes: BYTE,
    pub fFixedDisk: BYTE,
    pub nErrCode: WORD,
    pub reserved: [BYTE; 4],
    pub szPathName: [BYTE; 128],
}
pub type LPOFSTRUCT = *mut OFSTRUCT;

/// SECURITY_ATTRIBUTES (строка 157)
#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub struct SECURITY_ATTRIBUTES {
    pub nLength: DWORD,
    pub lpSecurityDescriptor: LPVOID,
    pub bInheritHandle: WIN_BOOL,
}
pub type PSECURITY_ATTRIBUTES = *mut SECURITY_ATTRIBUTES;
pub type LPSECURITY_ATTRIBUTES = *mut SECURITY_ATTRIBUTES;

/// FILETIME (строка 167, под `#ifndef _FILETIME_`)
#[repr(C, packed(1))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FILETIME { pub dwLowDateTime: DWORD, pub dwHighDateTime: DWORD }
pub type LPFILETIME = *mut FILETIME;

/// WIN32_FIND_DATAA (строка 175)
#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub struct WIN32_FIND_DATAA {
    pub dwFileAttributes: DWORD,
    pub ftCreationTime: FILETIME,
    pub ftLastAccessTime: FILETIME,
    pub ftLastWriteTime: FILETIME,
    pub nFileSizeHigh: DWORD,
    pub nFileSizeLow: DWORD,
    pub dwReserved0: DWORD,
    pub dwReserved1: DWORD,
    pub cFileName: [CHAR; 260],
    pub cAlternateFileName: [CHAR; 14],
}
pub type LPWIN32_FIND_DATAA = *mut WIN32_FIND_DATAA;
/// WIN32_FIND_DATAW (строка 189)
#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub struct WIN32_FIND_DATAW {
    pub dwFileAttributes: DWORD,
    pub ftCreationTime: FILETIME,
    pub ftLastAccessTime: FILETIME,
    pub ftLastWriteTime: FILETIME,
    pub nFileSizeHigh: DWORD,
    pub nFileSizeLow: DWORD,
    pub dwReserved0: DWORD,
    pub dwReserved1: DWORD,
    pub cFileName: [WCHAR; 260],
    pub cAlternateFileName: [WCHAR; 14],
}
pub type LPWIN32_FIND_DATAW = *mut WIN32_FIND_DATAW;
/// DECL_WINELIB_TYPE_AW(WIN32_FIND_DATA) / (LPWIN32_FIND_DATA) — generic = A.
pub type WIN32_FIND_DATA = WIN32_FIND_DATAA;
pub type LPWIN32_FIND_DATA = LPWIN32_FIND_DATAA;

/// PROCESS_HEAP_ENTRY.Block (строка 214, анонимная структура в union Foo)
#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub struct PROCESS_HEAP_ENTRY_Block {
    pub hMem: HANDLE,
    pub dwReserved: [DWORD; 3],
}
/// PROCESS_HEAP_ENTRY.Region (строка 218)
#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub struct PROCESS_HEAP_ENTRY_Region {
    pub dwCommittedSize: DWORD,
    pub dwUnCommittedSize: DWORD,
    pub lpFirstBlock: LPVOID,
    pub lpLastBlock: LPVOID,
}
/// PROCESS_HEAP_ENTRY.Foo union (строка 213)
#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub union PROCESS_HEAP_ENTRY_Foo {
    pub Block: PROCESS_HEAP_ENTRY_Block,
    pub Region: PROCESS_HEAP_ENTRY_Region,
}
/// PROCESS_HEAP_ENTRY (строка 206)
#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub struct PROCESS_HEAP_ENTRY {
    pub lpData: LPVOID,
    pub cbData: DWORD,
    pub cbOverhead: BYTE,
    pub iRegionIndex: BYTE,
    pub wFlags: WORD,
    pub Foo: PROCESS_HEAP_ENTRY_Foo,
}
pub type LPPROCESS_HEAP_ENTRY = *mut PROCESS_HEAP_ENTRY;

/// MEMORYSTATUS (строка 429)
#[repr(C, packed(1))]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MEMORYSTATUS {
    pub dwLength: DWORD,
    pub dwMemoryLoad: DWORD,
    pub dwTotalPhys: DWORD,
    pub dwAvailPhys: DWORD,
    pub dwTotalPageFile: DWORD,
    pub dwAvailPageFile: DWORD,
    pub dwTotalVirtual: DWORD,
    pub dwAvailVirtual: DWORD,
}
pub type LPMEMORYSTATUS = *mut MEMORYSTATUS;

/// WINDEBUGINFO (строка 535; поля dwOptions/dwFilter/dwAllocBreak/dwAllocCount — WINE_PACKED)
#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub struct WINDEBUGINFO {
    pub flags: UINT16,
    pub dwOptions: DWORD,
    pub dwFilter: DWORD,
    pub achAllocModule: [CHAR; 8],
    pub dwAllocBreak: DWORD,
    pub dwAllocCount: DWORD,
}
pub type LPWINDEBUGINFO = *mut WINDEBUGINFO;

/// SYSTEMTIME (строка 584)
#[repr(C, packed(1))]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SYSTEMTIME {
    pub wYear: WORD,
    pub wMonth: WORD,
    pub wDayOfWeek: WORD,
    pub wDay: WORD,
    pub wHour: WORD,
    pub wMinute: WORD,
    pub wSecond: WORD,
    pub wMilliseconds: WORD,
}
pub type LPSYSTEMTIME = *mut SYSTEMTIME;

/// OVERLAPPED (строка 597)
#[repr(C, packed(1))]
#[derive(Clone, Copy, Debug, Default)]
pub struct OVERLAPPED {
    pub Internal: DWORD,
    pub InternalHigh: DWORD,
    pub Offset: DWORD,
    pub OffsetHigh: DWORD,
    pub hEvent: HANDLE,
}
pub type LPOVERLAPPED = *mut OVERLAPPED;

/// STARTUPINFOA (строка 620)
#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub struct STARTUPINFOA {
    pub cb: DWORD,
    pub lpReserved: LPSTR,
    pub lpDesktop: LPSTR,
    pub lpTitle: LPSTR,
    pub dwX: DWORD,
    pub dwY: DWORD,
    pub dwXSize: DWORD,
    pub dwYSize: DWORD,
    pub dwXCountChars: DWORD,
    pub dwYCountChars: DWORD,
    pub dwFillAttribute: DWORD,
    pub dwFlags: DWORD,
    pub wShowWindow: WORD,
    pub cbReserved2: WORD,
    pub lpReserved2: *mut BYTE,
    pub hStdInput: HANDLE,
    pub hStdOutput: HANDLE,
    pub hStdError: HANDLE,
}
pub type LPSTARTUPINFOA = *mut STARTUPINFOA;
/// STARTUPINFOW (строка 641)
#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub struct STARTUPINFOW {
    pub cb: DWORD,
    pub lpReserved: LPWSTR,
    pub lpDesktop: LPWSTR,
    pub lpTitle: LPWSTR,
    pub dwX: DWORD,
    pub dwY: DWORD,
    pub dwXSize: DWORD,
    pub dwYSize: DWORD,
    pub dwXCountChars: DWORD,
    pub dwYCountChars: DWORD,
    pub dwFillAttribute: DWORD,
    pub dwFlags: DWORD,
    pub wShowWindow: WORD,
    pub cbReserved2: WORD,
    pub lpReserved2: *mut BYTE,
    pub hStdInput: HANDLE,
    pub hStdOutput: HANDLE,
    pub hStdError: HANDLE,
}
pub type LPSTARTUPINFOW = *mut STARTUPINFOW;
/// DECL_WINELIB_TYPE_AW(STARTUPINFO)/(LPSTARTUPINFO) — generic = A.
pub type STARTUPINFO = STARTUPINFOA;
pub type LPSTARTUPINFO = LPSTARTUPINFOA;

/// PROCESS_INFORMATION (строка 665)
#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub struct PROCESS_INFORMATION {
    pub hProcess: HANDLE,
    pub hThread: HANDLE,
    pub dwProcessId: DWORD,
    pub dwThreadId: DWORD,
}
pub type LPPROCESS_INFORMATION = *mut PROCESS_INFORMATION;

/// TIME_ZONE_INFORMATION (строка 672)
#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub struct TIME_ZONE_INFORMATION {
    pub Bias: LONG,
    pub StandardName: [WCHAR; 32],
    pub StandardDate: SYSTEMTIME,
    pub StandardBias: LONG,
    pub DaylightName: [WCHAR; 32],
    pub DaylightDate: SYSTEMTIME,
    pub DaylightBias: LONG,
}
pub type LPTIME_ZONE_INFORMATION = *mut TIME_ZONE_INFORMATION;

/// BY_HANDLE_FILE_INFORMATION (строка 738; все поля `int`)
#[repr(C, packed(1))]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BY_HANDLE_FILE_INFORMATION {
    pub dwFileAttributes: INT,
    pub ftCreationTime: FILETIME,
    pub ftLastAccessTime: FILETIME,
    pub ftLastWriteTime: FILETIME,
    pub dwVolumeSerialNumber: INT,
    pub nFileSizeHigh: INT,
    pub nFileSizeLow: INT,
    pub nNumberOfLinks: INT,
    pub nFileIndexHigh: INT,
    pub nFileIndexLow: INT,
}

/// SYSTEM_POWER_STATUS (строка 753)
#[repr(C, packed(1))]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SYSTEM_POWER_STATUS {
    pub ACLineStatus: WIN_BOOL16,
    pub BatteryFlag: BYTE,
    pub BatteryLifePercent: BYTE,
    pub reserved: BYTE,
    pub BatteryLifeTime: DWORD,
    pub BatteryFullLifeTime: DWORD,
}
pub type LPSYSTEM_POWER_STATUS = *mut SYSTEM_POWER_STATUS;

/// MEMORY_BASIC_INFORMATION (строка 763)
#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub struct MEMORY_BASIC_INFORMATION {
    pub BaseAddress: LPVOID,
    pub AllocationBase: LPVOID,
    pub AllocationProtect: DWORD,
    pub RegionSize: DWORD,
    pub State: DWORD,
    pub Protect: DWORD,
    pub Type: DWORD,
}
pub type LPMEMORY_BASIC_INFORMATION = *mut MEMORY_BASIC_INFORMATION;

/// CODEPAGE_ENUMPROCA/W (строки 775–776); generic — A.
pub type CODEPAGE_ENUMPROCA = unsafe extern "system" fn(LPSTR) -> WIN_BOOL;
pub type CODEPAGE_ENUMPROCW = unsafe extern "system" fn(LPWSTR) -> WIN_BOOL;
pub type CODEPAGE_ENUMPROC = CODEPAGE_ENUMPROCA;
/// LOCALE_ENUMPROCA/W (строки 778–779); generic — A.
pub type LOCALE_ENUMPROCA = unsafe extern "system" fn(LPSTR) -> WIN_BOOL;
pub type LOCALE_ENUMPROCW = unsafe extern "system" fn(LPWSTR) -> WIN_BOOL;
pub type LOCALE_ENUMPROC = LOCALE_ENUMPROCA;

/// SYSTEM_INFO.DUMMYSTRUCTNAME (строка 786)
#[repr(C, packed(1))]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SYSTEM_INFO_DUMMYSTRUCTNAME {
    pub wProcessorArchitecture: WORD,
    pub wReserved: WORD,
}
/// SYSTEM_INFO.DUMMYUNIONNAME (строка 784)
#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub union SYSTEM_INFO_DUMMYUNIONNAME {
    pub dwOemId: DWORD,
    pub DUMMYSTRUCTNAME: SYSTEM_INFO_DUMMYSTRUCTNAME,
}
/// SYSTEM_INFO (строка 782)
#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub struct SYSTEM_INFO {
    pub DUMMYUNIONNAME: SYSTEM_INFO_DUMMYUNIONNAME,
    pub dwPageSize: DWORD,
    pub lpMinimumApplicationAddress: LPVOID,
    pub lpMaximumApplicationAddress: LPVOID,
    pub dwActiveProcessorMask: DWORD,
    pub dwNumberOfProcessors: DWORD,
    pub dwProcessorType: DWORD,
    pub dwAllocationGranularity: DWORD,
    pub wProcessorLevel: WORD,
    pub wProcessorRevision: WORD,
}
pub type LPSYSTEM_INFO = *mut SYSTEM_INFO;

/// ENUMRESTYPEPROCA/W (строки 808–809); generic — A.
pub type ENUMRESTYPEPROCA = unsafe extern "system" fn(HMODULE, LPSTR, LONG) -> WIN_BOOL;
pub type ENUMRESTYPEPROCW = unsafe extern "system" fn(HMODULE, LPWSTR, LONG) -> WIN_BOOL;
pub type ENUMRESTYPEPROC = ENUMRESTYPEPROCA;
/// ENUMRESNAMEPROCA/W (строки 810–811); generic — A.
pub type ENUMRESNAMEPROCA = unsafe extern "system" fn(HMODULE, LPCSTR, LPSTR, LONG) -> WIN_BOOL;
pub type ENUMRESNAMEPROCW = unsafe extern "system" fn(HMODULE, LPCWSTR, LPWSTR, LONG) -> WIN_BOOL;
pub type ENUMRESNAMEPROC = ENUMRESNAMEPROCA;
/// ENUMRESLANGPROCA/W (строки 812–813); generic — A.
pub type ENUMRESLANGPROCA = unsafe extern "system" fn(HMODULE, LPCSTR, LPCSTR, WORD, LONG) -> WIN_BOOL;
pub type ENUMRESLANGPROCW = unsafe extern "system" fn(HMODULE, LPCWSTR, LPCWSTR, WORD, LONG) -> WIN_BOOL;
pub type ENUMRESLANGPROC = ENUMRESLANGPROCA;

/// LDT_ENTRY.Bytes (строка 829)
#[repr(C, packed(1))]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LDT_ENTRY_Bytes {
    pub BaseMid: BYTE,
    pub Flags1: BYTE,
    pub Flags2: BYTE,
    pub BaseHi: BYTE,
}
/// LDT_ENTRY.Bits (строка 835): C-битовые поля одного DWORD (LE, снизу вверх).
/// Представлено обёрткой над `DWORD` + аксессорами с теми же именами и ширинами:
/// BaseMid:8, Type:5, Dpl:2, Pres:1, LimitHi:4, Sys:1, Reserved_0:1,
/// Default_Big:1, Granularity:1, BaseHi:8 (сумма 32 бита).
#[repr(C, packed(1))]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LDT_ENTRY_Bits { pub raw: DWORD }
impl LDT_ENTRY_Bits {
    fn field(&self, shift: u32, mask: DWORD) -> DWORD { (self.raw >> shift) & mask }
    /// BaseMid: биты 0..8
    pub fn BaseMid(&self) -> DWORD { self.field(0, 0xFF) }
    /// Type: биты 8..13
    pub fn Type(&self) -> DWORD { self.field(8, 0x1F) }
    /// Dpl: биты 13..15
    pub fn Dpl(&self) -> DWORD { self.field(13, 0x3) }
    /// Pres: бит 15
    pub fn Pres(&self) -> DWORD { self.field(15, 0x1) }
    /// LimitHi: биты 16..20
    pub fn LimitHi(&self) -> DWORD { self.field(16, 0xF) }
    /// Sys: бит 20
    pub fn Sys(&self) -> DWORD { self.field(20, 0x1) }
    /// Reserved_0: бит 21
    pub fn Reserved_0(&self) -> DWORD { self.field(21, 0x1) }
    /// Default_Big: бит 22
    pub fn Default_Big(&self) -> DWORD { self.field(22, 0x1) }
    /// Granularity: бит 23
    pub fn Granularity(&self) -> DWORD { self.field(23, 0x1) }
    /// BaseHi: биты 24..32
    pub fn BaseHi(&self) -> DWORD { self.field(24, 0xFF) }
}
/// LDT_ENTRY.HighWord union (строка 828)
#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub union LDT_ENTRY_HighWord {
    pub Bytes: LDT_ENTRY_Bytes,
    pub Bits: LDT_ENTRY_Bits,
}
/// LDT_ENTRY (строка 825; `#ifdef _x86_`)
#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub struct LDT_ENTRY {
    pub LimitLow: WORD,
    pub BaseLow: WORD,
    pub HighWord: LDT_ENTRY_HighWord,
}
pub type LPLDT_ENTRY = *mut LDT_ENTRY;

/// GET_FILEEX_INFO_LEVELS (строка 851): enum с одним значением.
pub type GET_FILEEX_INFO_LEVELS = INT;
pub const GetFileExInfoStandard: GET_FILEEX_INFO_LEVELS = 0;

/// WIN32_FILE_ATTRIBUTE_DATA (строка 855; тег — WIN32_FILE_ATTRIBUTES_DATA)
#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub struct WIN32_FILE_ATTRIBUTE_DATA {
    pub dwFileAttributes: DWORD,
    pub ftCreationTime: FILETIME,
    pub ftLastAccessTime: FILETIME,
    pub ftLastWriteTime: FILETIME,
    pub nFileSizeHigh: DWORD,
    pub nFileSizeLow: DWORD,
}
pub type LPWIN32_FILE_ATTRIBUTE_DATA = *mut WIN32_FILE_ATTRIBUTE_DATA;
/// тег структуры из исходника (множественное число).
pub type WIN32_FILE_ATTRIBUTES_DATA = WIN32_FILE_ATTRIBUTE_DATA;

/// DLLVERSIONINFO (строка 864; тег — DllVersionInfo)
#[repr(C, packed(1))]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DLLVERSIONINFO {
    pub cbSize: DWORD,
    pub dwMajorVersion: DWORD,
    pub dwMinorVersion: DWORD,
    pub dwBuildNumber: DWORD,
    pub dwPlatformID: DWORD,
}
/// тег структуры из исходника.
pub type DllVersionInfo = DLLVERSIONINFO;

/// LPPROGRESS_ROUTINE (строка 876; WINAPI вместо CALLBACK).
pub type LPPROGRESS_ROUTINE = unsafe extern "system" fn(
    LARGE_INTEGER, LARGE_INTEGER, LARGE_INTEGER, LARGE_INTEGER, DWORD, DWORD, HANDLE, HANDLE, LPVOID,
) -> DWORD;

/// CRITICAL_SECTION (строка 983)
#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub struct CRITICAL_SECTION {
    pub DebugInfo: LPVOID,
    pub LockCount: LONG,
    pub RecursionCount: LONG,
    pub OwningThread: HANDLE,
    pub LockSemaphore: HANDLE,
    pub Reserved: DWORD,
}
/// `#define CRITICAL_SECTION_INIT { 0, -1, 0, 0, 0, 0 }` (строка 992).
pub const CRITICAL_SECTION_INIT: CRITICAL_SECTION = CRITICAL_SECTION {
    DebugInfo: std::ptr::null_mut(),
    LockCount: -1,
    RecursionCount: 0,
    OwningThread: std::ptr::null_mut(),
    LockSemaphore: std::ptr::null_mut(),
    Reserved: 0,
};

/// OSVERSIONINFO16 (строка 994)
#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub struct OSVERSIONINFO16 {
    pub dwOSVersionInfoSize: DWORD,
    pub dwMajorVersion: DWORD,
    pub dwMinorVersion: DWORD,
    pub dwBuildNumber: DWORD,
    pub dwPlatformId: DWORD,
    pub szCSDVersion: [CHAR; 128],
}
/// OSVERSIONINFOA (строка 1003)
#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub struct OSVERSIONINFOA {
    pub dwOSVersionInfoSize: DWORD,
    pub dwMajorVersion: DWORD,
    pub dwMinorVersion: DWORD,
    pub dwBuildNumber: DWORD,
    pub dwPlatformId: DWORD,
    pub szCSDVersion: [CHAR; 128],
}
/// OSVERSIONINFOW (строка 1012)
#[repr(C, packed(1))]
#[derive(Clone, Copy)]
pub struct OSVERSIONINFOW {
    pub dwOSVersionInfoSize: DWORD,
    pub dwMajorVersion: DWORD,
    pub dwMinorVersion: DWORD,
    pub dwBuildNumber: DWORD,
    pub dwPlatformId: DWORD,
    pub szCSDVersion: [WCHAR; 128],
}
/// DECL_WINELIB_TYPE_AW(OSVERSIONINFO) — generic = A.
pub type OSVERSIONINFO = OSVERSIONINFOA;

/// COMSTAT (строка 1027)
#[repr(C, packed(1))]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct COMSTAT {
    pub status: DWORD,
    pub cbInQue: DWORD,
    pub cbOutQue: DWORD,
}
pub type LPCOMSTAT = *mut COMSTAT;

/// DCB (строка 1034). Битовые поля (17 × fDummy2 в хвосте) — одно DWORD
/// `_bitfields` после BaudRate + аксессоры (LE, снизу вверх):
/// fBinary:1, fParity:1, fOutxCtsFlow:1, fOutxDsrFlow:1, fDtrControl:2,
/// fDsrSensitivity:1, fTXContinueOnXoff:1, fOutX:1, fInX:1, fErrorChar:1,
/// fNull:1, fRtsControl:2, fAbortOnError:1, fDummy2:17 (сумма 32 бита).
#[repr(C, packed(1))]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DCB {
    pub DCBlength: DWORD,
    pub BaudRate: DWORD,
    pub _bitfields: DWORD,
    pub wReserved: WORD,
    pub XonLim: WORD,
    pub XoffLim: WORD,
    pub ByteSize: BYTE,
    pub Parity: BYTE,
    pub StopBits: BYTE,
    pub XonChar: CHAR,
    pub XoffChar: CHAR,
    pub ErrorChar: CHAR,
    pub EofChar: CHAR,
    pub EvtChar: CHAR,
}
impl DCB {
    fn field(&self, shift: u32, mask: DWORD) -> DWORD { (self._bitfields >> shift) & mask }
    pub fn fBinary(&self) -> DWORD { self.field(0, 0x1) }
    pub fn fParity(&self) -> DWORD { self.field(1, 0x1) }
    pub fn fOutxCtsFlow(&self) -> DWORD { self.field(2, 0x1) }
    pub fn fOutxDsrFlow(&self) -> DWORD { self.field(3, 0x1) }
    pub fn fDtrControl(&self) -> DWORD { self.field(4, 0x3) }
    pub fn fDsrSensitivity(&self) -> DWORD { self.field(6, 0x1) }
    pub fn fTXContinueOnXoff(&self) -> DWORD { self.field(7, 0x1) }
    pub fn fOutX(&self) -> DWORD { self.field(8, 0x1) }
    pub fn fInX(&self) -> DWORD { self.field(9, 0x1) }
    pub fn fErrorChar(&self) -> DWORD { self.field(10, 0x1) }
    pub fn fNull(&self) -> DWORD { self.field(11, 0x1) }
    pub fn fRtsControl(&self) -> DWORD { self.field(12, 0x3) }
    pub fn fAbortOnError(&self) -> DWORD { self.field(14, 0x1) }
    pub fn fDummy2(&self) -> DWORD { self.field(15, 0x1FFFF) }
}
pub type LPDCB = *mut DCB;

/// COMMTIMEOUTS (строка 1067)
#[repr(C, packed(1))]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct COMMTIMEOUTS {
    pub ReadIntervalTimeout: DWORD,
    pub ReadTotalTimeoutMultiplier: DWORD,
    pub ReadTotalTimeoutConstant: DWORD,
    pub WriteTotalTimeoutMultiplier: DWORD,
    pub WriteTotalTimeoutConstant: DWORD,
}
pub type LPCOMMTIMEOUTS = *mut COMMTIMEOUTS;

/// PAPCFUNC (строка 1077, уже после poppack.h — обычный repr)
pub type PAPCFUNC = unsafe extern "system" fn(ULONG_PTR);
/// PTIMERAPCROUTINE (строка 1078)
pub type PTIMERAPCROUTINE = unsafe extern "system" fn(LPVOID, DWORD, DWORD);


// ======================= константы winbase.h (#define, сгенерировано парсером) =======================
//allow-но: типы подобраны по литералу/ссылке (u32 по умолчанию, i32 для отрицательных и THREAD_*).
pub const WEP_FREE_DLL: u32 = 0;
pub const WEP_SYSTEM_EXIT: u32 = 1;
pub const EXCEPTION_DEBUG_EVENT: u32 = 1;
pub const CREATE_THREAD_DEBUG_EVENT: u32 = 2;
pub const CREATE_PROCESS_DEBUG_EVENT: u32 = 3;
pub const EXIT_THREAD_DEBUG_EVENT: u32 = 4;
pub const EXIT_PROCESS_DEBUG_EVENT: u32 = 5;
pub const LOAD_DLL_DEBUG_EVENT: u32 = 6;
pub const UNLOAD_DLL_DEBUG_EVENT: u32 = 7;
pub const OUTPUT_DEBUG_STRING_EVENT: u32 = 8;
pub const RIP_EVENT: u32 = 9;
pub const OFS_MAXPATHNAME: u32 = 128;
pub const OF_READ: u32 = 0x0000;
pub const OF_WRITE: u32 = 0x0001;
pub const OF_READWRITE: u32 = 0x0002;
pub const OF_SHARE_COMPAT: u32 = 0x0000;
pub const OF_SHARE_EXCLUSIVE: u32 = 0x0010;
pub const OF_SHARE_DENY_WRITE: u32 = 0x0020;
pub const OF_SHARE_DENY_READ: u32 = 0x0030;
pub const OF_SHARE_DENY_NONE: u32 = 0x0040;
pub const OF_PARSE: u32 = 0x0100;
pub const OF_DELETE: u32 = 0x0200;
pub const OF_VERIFY: u32 = 0x0400;
pub const OF_SEARCH: u32 = 0x0400;
pub const OF_CANCEL: u32 = 0x0800;
pub const OF_CREATE: u32 = 0x1000;
pub const OF_PROMPT: u32 = 0x2000;
pub const OF_EXIST: u32 = 0x4000;
pub const OF_REOPEN: u32 = 0x8000;
pub const SEM_FAILCRITICALERRORS: u32 = 0x0001;
pub const SEM_NOGPFAULTERRORBOX: u32 = 0x0002;
pub const SEM_NOALIGNMENTFAULTEXCEPT: u32 = 0x0004;
pub const SEM_NOOPENFILEERRORBOX: u32 = 0x8000;
pub const COPY_FILE_FAIL_IF_EXISTS: u32 = 0x00000001;
pub const COPY_FILE_RESTARTABLE: u32 = 0x00000002;
pub const COPY_FILE_OPEN_SOURCE_FOR_WRITE: u32 = 0x00000004;
pub const TF_FORCEDRIVE: u32 = 0x80;
pub const DRIVE_CANNOTDETERMINE: u32 = 0;
pub const DRIVE_DOESNOTEXIST: u32 = 1;
pub const DRIVE_REMOVABLE: u32 = 2;
pub const DRIVE_FIXED: u32 = 3;
pub const DRIVE_REMOTE: u32 = 4;
pub const DRIVE_CDROM: u32 = 5;
pub const DRIVE_RAMDISK: u32 = 6;
pub const PROCESS_HEAP_REGION: u32 = 0x0001;
pub const PROCESS_HEAP_UNCOMMITTED_RANGE: u32 = 0x0002;
pub const PROCESS_HEAP_ENTRY_BUSY: u32 = 0x0004;
pub const PROCESS_HEAP_ENTRY_MOVEABLE: u32 = 0x0010;
pub const PROCESS_HEAP_ENTRY_DDESHARE: u32 = 0x0020;
pub const TLS_OUT_OF_INDEXES: u32 = 0xFFFFFFFF;
pub const CBR_110: u32 = 0xFF10;
pub const CBR_300: u32 = 0xFF11;
pub const CBR_600: u32 = 0xFF12;
pub const CBR_1200: u32 = 0xFF13;
pub const CBR_2400: u32 = 0xFF14;
pub const CBR_4800: u32 = 0xFF15;
pub const CBR_9600: u32 = 0xFF16;
pub const CBR_14400: u32 = 0xFF17;
pub const CBR_19200: u32 = 0xFF18;
pub const CBR_38400: u32 = 0xFF1B;
pub const CBR_56000: u32 = 0xFF1F;
pub const CBR_128000: u32 = 0xFF23;
pub const CBR_256000: u32 = 0xFF27;
pub const NOPARITY: u32 = 0;
pub const ODDPARITY: u32 = 1;
pub const EVENPARITY: u32 = 2;
pub const MARKPARITY: u32 = 3;
pub const SPACEPARITY: u32 = 4;
pub const ONESTOPBIT: u32 = 0;
pub const ONE5STOPBITS: u32 = 1;
pub const TWOSTOPBITS: u32 = 2;
pub const IGNORE: u32 = 0;
pub const INFINITE16: u32 = 0xFFFF;
pub const INFINITE: u32 = 0xFFFFFFFF;
pub const CE_RXOVER: u32 = 0x0001;
pub const CE_OVERRUN: u32 = 0x0002;
pub const CE_RXPARITY: u32 = 0x0004;
pub const CE_FRAME: u32 = 0x0008;
pub const CE_BREAK: u32 = 0x0010;
pub const CE_CTSTO: u32 = 0x0020;
pub const CE_DSRTO: u32 = 0x0040;
pub const CE_RLSDTO: u32 = 0x0080;
pub const CE_TXFULL: u32 = 0x0100;
pub const CE_PTO: u32 = 0x0200;
pub const CE_IOE: u32 = 0x0400;
pub const CE_DNS: u32 = 0x0800;
pub const CE_OOP: u32 = 0x1000;
pub const CE_MODE: u32 = 0x8000;
pub const IE_BADID: i32 = -1;
pub const IE_OPEN: i32 = -2;
pub const IE_NOPEN: i32 = -3;
pub const IE_MEMORY: i32 = -4;
pub const IE_DEFAULT: i32 = -5;
pub const IE_HARDWARE: i32 = -10;
pub const IE_BYTESIZE: i32 = -11;
pub const IE_BAUDRATE: i32 = -12;
pub const EV_RXCHAR: u32 = 0x0001;
pub const EV_RXFLAG: u32 = 0x0002;
pub const EV_TXEMPTY: u32 = 0x0004;
pub const EV_CTS: u32 = 0x0008;
pub const EV_DSR: u32 = 0x0010;
pub const EV_RLSD: u32 = 0x0020;
pub const EV_BREAK: u32 = 0x0040;
pub const EV_ERR: u32 = 0x0080;
pub const EV_RING: u32 = 0x0100;
pub const EV_PERR: u32 = 0x0200;
pub const EV_CTSS: u32 = 0x0400;
pub const EV_DSRS: u32 = 0x0800;
pub const EV_RLSDS: u32 = 0x1000;
pub const EV_RINGTE: u32 = 0x2000;
pub const EV_RingTe: u32 = EV_RINGTE;
pub const SETXOFF: u32 = 1;
pub const SETXON: u32 = 2;
pub const SETRTS: u32 = 3;
pub const CLRRTS: u32 = 4;
pub const SETDTR: u32 = 5;
pub const CLRDTR: u32 = 6;
pub const RESETDEV: u32 = 7;
pub const SETBREAK: u32 = 8;
pub const CLRBREAK: u32 = 9;
pub const GETBASEIRQ: u32 = 10;
pub const PURGE_TXCLEAR: u32 = 0x0004;
pub const PURGE_RXCLEAR: u32 = 0x0008;
pub const MS_CTS_ON: u32 = 0x0010;
pub const MS_DSR_ON: u32 = 0x0020;
pub const MS_RING_ON: u32 = 0x0040;
pub const MS_RLSD_ON: u32 = 0x0080;
pub const RTS_CONTROL_DISABLE: u32 = 0;
pub const RTS_CONTROL_ENABLE: u32 = 1;
pub const RTS_CONTROL_HANDSHAKE: u32 = 2;
pub const RTS_CONTROL_TOGGLE: u32 = 3;
pub const DTR_CONTROL_DISABLE: u32 = 0;
pub const DTR_CONTROL_ENABLE: u32 = 1;
pub const DTR_CONTROL_HANDSHAKE: u32 = 2;
pub const CSTF_CTSHOLD: u32 = 0x01;
pub const CSTF_DSRHOLD: u32 = 0x02;
pub const CSTF_RLSDHOLD: u32 = 0x04;
pub const CSTF_XOFFHOLD: u32 = 0x08;
pub const CSTF_XOFFSENT: u32 = 0x10;
pub const CSTF_EOF: u32 = 0x20;
pub const CSTF_TXIM: u32 = 0x40;
pub const RT_CURSORA: LPCSTR = MAKEINTRESOURCEA(1);
pub const RT_CURSORW: LPWSTR = MAKEINTRESOURCEW(1);
pub const RT_CURSOR: LPCSTR = RT_CURSORA;
pub const RT_BITMAPA: LPCSTR = MAKEINTRESOURCEA(2);
pub const RT_BITMAPW: LPWSTR = MAKEINTRESOURCEW(2);
pub const RT_BITMAP: LPCSTR = RT_BITMAPA;
pub const RT_ICONA: LPCSTR = MAKEINTRESOURCEA(3);
pub const RT_ICONW: LPWSTR = MAKEINTRESOURCEW(3);
pub const RT_ICON: LPCSTR = RT_ICONA;
pub const RT_MENUA: LPCSTR = MAKEINTRESOURCEA(4);
pub const RT_MENUW: LPWSTR = MAKEINTRESOURCEW(4);
pub const RT_MENU: LPCSTR = RT_MENUA;
pub const RT_DIALOGA: LPCSTR = MAKEINTRESOURCEA(5);
pub const RT_DIALOGW: LPWSTR = MAKEINTRESOURCEW(5);
pub const RT_DIALOG: LPCSTR = RT_DIALOGA;
pub const RT_STRINGA: LPCSTR = MAKEINTRESOURCEA(6);
pub const RT_STRINGW: LPWSTR = MAKEINTRESOURCEW(6);
pub const RT_STRING: LPCSTR = RT_STRINGA;
pub const RT_FONTDIRA: LPCSTR = MAKEINTRESOURCEA(7);
pub const RT_FONTDIRW: LPWSTR = MAKEINTRESOURCEW(7);
pub const RT_FONTDIR: LPCSTR = RT_FONTDIRA;
pub const RT_FONTA: LPCSTR = MAKEINTRESOURCEA(8);
pub const RT_FONTW: LPWSTR = MAKEINTRESOURCEW(8);
pub const RT_FONT: LPCSTR = RT_FONTA;
pub const RT_ACCELERATORA: LPCSTR = MAKEINTRESOURCEA(9);
pub const RT_ACCELERATORW: LPWSTR = MAKEINTRESOURCEW(9);
pub const RT_ACCELERATOR: LPCSTR = RT_ACCELERATORA;
pub const RT_RCDATAA: LPCSTR = MAKEINTRESOURCEA(10);
pub const RT_RCDATAW: LPWSTR = MAKEINTRESOURCEW(10);
pub const RT_RCDATA: LPCSTR = RT_RCDATAA;
pub const RT_MESSAGELISTA: LPCSTR = MAKEINTRESOURCEA(11);
pub const RT_MESSAGELISTW: LPWSTR = MAKEINTRESOURCEW(11);
pub const RT_MESSAGELIST: LPCSTR = RT_MESSAGELISTA;
pub const RT_GROUP_CURSORA: LPCSTR = MAKEINTRESOURCEA(12);
pub const RT_GROUP_CURSORW: LPWSTR = MAKEINTRESOURCEW(12);
pub const RT_GROUP_CURSOR: LPCSTR = RT_GROUP_CURSORA;
pub const RT_GROUP_ICONA: LPCSTR = MAKEINTRESOURCEA(14);
pub const RT_GROUP_ICONW: LPWSTR = MAKEINTRESOURCEW(14);
pub const RT_GROUP_ICON: LPCSTR = RT_GROUP_ICONA;
pub const LMEM_FIXED: u32 = 0;
pub const LMEM_MOVEABLE: u32 = 0x0002;
pub const LMEM_NOCOMPACT: u32 = 0x0010;
pub const LMEM_NODISCARD: u32 = 0x0020;
pub const LMEM_ZEROINIT: u32 = 0x0040;
pub const LMEM_MODIFY: u32 = 0x0080;
pub const LMEM_DISCARDABLE: u32 = 0x0F00;
pub const LMEM_DISCARDED: u32 = 0x4000;
pub const LMEM_LOCKCOUNT: u32 = 0x00FF;
pub const LPTR: u32 = LMEM_FIXED | LMEM_ZEROINIT;
pub const GMEM_FIXED: u32 = 0x0000;
pub const GMEM_MOVEABLE: u32 = 0x0002;
pub const GMEM_NOCOMPACT: u32 = 0x0010;
pub const GMEM_NODISCARD: u32 = 0x0020;
pub const GMEM_ZEROINIT: u32 = 0x0040;
pub const GMEM_MODIFY: u32 = 0x0080;
pub const GMEM_DISCARDABLE: u32 = 0x0100;
pub const GMEM_NOT_BANKED: u32 = 0x1000;
pub const GMEM_SHARE: u32 = 0x2000;
pub const GMEM_DDESHARE: u32 = 0x2000;
pub const GMEM_NOTIFY: u32 = 0x4000;
pub const GMEM_LOWER: u32 = GMEM_NOT_BANKED;
pub const GMEM_DISCARDED: u32 = 0x4000;
pub const GMEM_LOCKCOUNT: u32 = 0x00ff;
pub const GMEM_INVALID_HANDLE: u32 = 0x8000;
pub const GHND: u32 = GMEM_MOVEABLE | GMEM_ZEROINIT;
pub const GPTR: u32 = GMEM_FIXED | GMEM_ZEROINIT;
pub const ERR_WARNING: u32 = 0x8000;
pub const ERR_PARAM: u32 = 0x4000;
pub const ERR_SIZE_MASK: u32 = 0x3000;
pub const ERR_BYTE: u32 = 0x1000;
pub const ERR_WORD: u32 = 0x2000;
pub const ERR_DWORD: u32 = 0x3000;
pub const ERR_BAD_VALUE: u32 = 0x6001;
pub const ERR_BAD_FLAGS: u32 = 0x6002;
pub const ERR_BAD_INDEX: u32 = 0x6003;
pub const ERR_BAD_DVALUE: u32 = 0x7004;
pub const ERR_BAD_DFLAGS: u32 = 0x7005;
pub const ERR_BAD_DINDEX: u32 = 0x7006;
pub const ERR_BAD_PTR: u32 = 0x7007;
pub const ERR_BAD_FUNC_PTR: u32 = 0x7008;
pub const ERR_BAD_SELECTOR: u32 = 0x6009;
pub const ERR_BAD_STRING_PTR: u32 = 0x700a;
pub const ERR_BAD_HANDLE: u32 = 0x600b;
pub const ERR_BAD_HINSTANCE: u32 = 0x6020;
pub const ERR_BAD_HMODULE: u32 = 0x6021;
pub const ERR_BAD_GLOBAL_HANDLE: u32 = 0x6022;
pub const ERR_BAD_LOCAL_HANDLE: u32 = 0x6023;
pub const ERR_BAD_ATOM: u32 = 0x6024;
pub const ERR_BAD_HFILE: u32 = 0x6025;
pub const ERR_BAD_HWND: u32 = 0x6040;
pub const ERR_BAD_HMENU: u32 = 0x6041;
pub const ERR_BAD_HCURSOR: u32 = 0x6042;
pub const ERR_BAD_HICON: u32 = 0x6043;
pub const ERR_BAD_HDWP: u32 = 0x6044;
pub const ERR_BAD_CID: u32 = 0x6045;
pub const ERR_BAD_HDRVR: u32 = 0x6046;
pub const ERR_BAD_COORDS: u32 = 0x7060;
pub const ERR_BAD_GDI_OBJECT: u32 = 0x6061;
pub const ERR_BAD_HDC: u32 = 0x6062;
pub const ERR_BAD_HPEN: u32 = 0x6063;
pub const ERR_BAD_HFONT: u32 = 0x6064;
pub const ERR_BAD_HBRUSH: u32 = 0x6065;
pub const ERR_BAD_HBITMAP: u32 = 0x6066;
pub const ERR_BAD_HRGN: u32 = 0x6067;
pub const ERR_BAD_HPALETTE: u32 = 0x6068;
pub const ERR_BAD_HMETAFILE: u32 = 0x6069;
pub const ERR_GALLOC: u32 = 0x0001;
pub const ERR_GREALLOC: u32 = 0x0002;
pub const ERR_GLOCK: u32 = 0x0003;
pub const ERR_LALLOC: u32 = 0x0004;
pub const ERR_LREALLOC: u32 = 0x0005;
pub const ERR_LLOCK: u32 = 0x0006;
pub const ERR_ALLOCRES: u32 = 0x0007;
pub const ERR_LOCKRES: u32 = 0x0008;
pub const ERR_LOADMODULE: u32 = 0x0009;
pub const ERR_CREATEDLG: u32 = 0x0040;
pub const ERR_CREATEDLG2: u32 = 0x0041;
pub const ERR_REGISTERCLASS: u32 = 0x0042;
pub const ERR_DCBUSY: u32 = 0x0043;
pub const ERR_CREATEWND: u32 = 0x0044;
pub const ERR_STRUCEXTRA: u32 = 0x0045;
pub const ERR_LOADSTR: u32 = 0x0046;
pub const ERR_LOADMENU: u32 = 0x0047;
pub const ERR_NESTEDBEGINPAINT: u32 = 0x0048;
pub const ERR_BADINDEX: u32 = 0x0049;
pub const ERR_CREATEMENU: u32 = 0x004a;
pub const ERR_CREATEDC: u32 = 0x0080;
pub const ERR_CREATEMETA: u32 = 0x0081;
pub const ERR_DELOBJSELECTED: u32 = 0x0082;
pub const ERR_SELBITMAP: u32 = 0x0083;
pub const WDI_OPTIONS: u32 = 0x0001;
pub const WDI_FILTER: u32 = 0x0002;
pub const WDI_ALLOCBREAK: u32 = 0x0004;
pub const DBO_CHECKHEAP: u32 = 0x0001;
pub const DBO_BUFFERFILL: u32 = 0x0004;
pub const DBO_DISABLEGPTRAPPING: u32 = 0x0010;
pub const DBO_CHECKFREE: u32 = 0x0020;
pub const DBO_SILENT: u32 = 0x8000;
pub const DBO_TRACEBREAK: u32 = 0x2000;
pub const DBO_WARNINGBREAK: u32 = 0x1000;
pub const DBO_NOERRORBREAK: u32 = 0x0800;
pub const DBO_NOFATALBREAK: u32 = 0x0400;
pub const DBO_INT3BREAK: u32 = 0x0100;
pub const DBF_TRACE: u32 = 0x0000;
pub const DBF_WARNING: u32 = 0x4000;
pub const DBF_ERROR: u32 = 0x8000;
pub const DBF_FATAL: u32 = 0xc000;
pub const DBF_KERNEL: u32 = 0x1000;
pub const DBF_KRN_MEMMAN: u32 = 0x0001;
pub const DBF_KRN_LOADMODULE: u32 = 0x0002;
pub const DBF_KRN_SEGMENTLOAD: u32 = 0x0004;
pub const DBF_USER: u32 = 0x0800;
pub const DBF_GDI: u32 = 0x0400;
pub const DBF_MMSYSTEM: u32 = 0x0040;
pub const DBF_PENWIN: u32 = 0x0020;
pub const DBF_APPLICATION: u32 = 0x0008;
pub const DBF_DRIVER: u32 = 0x0010;
pub const STARTF_USESHOWWINDOW: u32 = 0x00000001;
pub const STARTF_USESIZE: u32 = 0x00000002;
pub const STARTF_USEPOSITION: u32 = 0x00000004;
pub const STARTF_USECOUNTCHARS: u32 = 0x00000008;
pub const STARTF_USEFILLATTRIBUTE: u32 = 0x00000010;
pub const STARTF_RUNFULLSCREEN: u32 = 0x00000020;
pub const STARTF_FORCEONFEEDBACK: u32 = 0x00000040;
pub const STARTF_FORCEOFFFEEDBACK: u32 = 0x00000080;
pub const STARTF_USESTDHANDLES: u32 = 0x00000100;
pub const STARTF_USEHOTKEY: u32 = 0x00000200;
pub const TIME_ZONE_ID_UNKNOWN: u32 = 0;
pub const TIME_ZONE_ID_STANDARD: u32 = 1;
pub const TIME_ZONE_ID_DAYLIGHT: u32 = 2;
pub const DEBUG_PROCESS: u32 = 0x00000001;
pub const DEBUG_ONLY_THIS_PROCESS: u32 = 0x00000002;
pub const CREATE_SUSPENDED: u32 = 0x00000004;
pub const DETACHED_PROCESS: u32 = 0x00000008;
pub const CREATE_NEW_CONSOLE: u32 = 0x00000010;
pub const NORMAL_PRIORITY_CLASS: u32 = 0x00000020;
pub const IDLE_PRIORITY_CLASS: u32 = 0x00000040;
pub const HIGH_PRIORITY_CLASS: u32 = 0x00000080;
pub const REALTIME_PRIORITY_CLASS: u32 = 0x00000100;
pub const CREATE_NEW_PROCESS_GROUP: u32 = 0x00000200;
pub const CREATE_UNICODE_ENVIRONMENT: u32 = 0x00000400;
pub const CREATE_SEPARATE_WOW_VDM: u32 = 0x00000800;
pub const CREATE_SHARED_WOW_VDM: u32 = 0x00001000;
pub const CREATE_DEFAULT_ERROR_MODE: u32 = 0x04000000;
pub const CREATE_NO_WINDOW: u32 = 0x08000000;
pub const PROFILE_USER: u32 = 0x10000000;
pub const PROFILE_KERNEL: u32 = 0x20000000;
pub const PROFILE_SERVER: u32 = 0x40000000;
pub const FILE_TYPE_UNKNOWN: u32 = 0;
pub const FILE_TYPE_DISK: u32 = 1;
pub const FILE_TYPE_CHAR: u32 = 2;
pub const FILE_TYPE_PIPE: u32 = 3;
pub const FILE_TYPE_REMOTE: u32 = 32768;
pub const FILE_FLAG_WRITE_THROUGH: u32 = 0x80000000;
pub const FILE_FLAG_OVERLAPPED: u32 = 0x40000000;
pub const FILE_FLAG_NO_BUFFERING: u32 = 0x20000000;
pub const FILE_FLAG_RANDOM_ACCESS: u32 = 0x10000000;
pub const FILE_FLAG_SEQUENTIAL_SCAN: u32 = 0x08000000;
pub const FILE_FLAG_DELETE_ON_CLOSE: u32 = 0x04000000;
pub const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x02000000;
pub const FILE_FLAG_POSIX_SEMANTICS: u32 = 0x01000000;
pub const CREATE_NEW: u32 = 1;
pub const CREATE_ALWAYS: u32 = 2;
pub const OPEN_EXISTING: u32 = 3;
pub const OPEN_ALWAYS: u32 = 4;
pub const TRUNCATE_EXISTING: u32 = 5;
pub const DONT_RESOLVE_DLL_REFERENCES: u32 = 0x00000001;
pub const LOAD_LIBRARY_AS_DATAFILE: u32 = 0x00000002;
pub const LOAD_WITH_ALTERED_SEARCH_PATH: u32 = 0x00000008;
pub const WAIT_FAILED: u32 = 0xffffffff;
pub const WAIT_OBJECT_0: u32 = 0;
pub const WAIT_ABANDONED: u32 = STATUS_ABANDONED_WAIT_0;
pub const WAIT_ABANDONED_0: u32 = STATUS_ABANDONED_WAIT_0;
pub const WAIT_IO_COMPLETION: u32 = STATUS_USER_APC;
pub const WAIT_TIMEOUT: u32 = STATUS_TIMEOUT;
pub const STILL_ACTIVE: u32 = STATUS_PENDING;
pub const PAGE_NOACCESS: u32 = 0x01;
pub const PAGE_READONLY: u32 = 0x02;
pub const PAGE_READWRITE: u32 = 0x04;
pub const PAGE_WRITECOPY: u32 = 0x08;
pub const PAGE_EXECUTE: u32 = 0x10;
pub const PAGE_EXECUTE_READ: u32 = 0x20;
pub const PAGE_EXECUTE_READWRITE: u32 = 0x40;
pub const PAGE_EXECUTE_WRITECOPY: u32 = 0x80;
pub const PAGE_GUARD: u32 = 0x100;
pub const PAGE_NOCACHE: u32 = 0x200;
pub const MEM_COMMIT: u32 = 0x00001000;
pub const MEM_RESERVE: u32 = 0x00002000;
pub const MEM_DECOMMIT: u32 = 0x00004000;
pub const MEM_RELEASE: u32 = 0x00008000;
pub const MEM_FREE: u32 = 0x00010000;
pub const MEM_PRIVATE: u32 = 0x00020000;
pub const MEM_MAPPED: u32 = 0x00040000;
pub const MEM_TOP_DOWN: u32 = 0x00100000;
pub const MEM_SYSTEM: u32 = 0x80000000;
pub const SEC_FILE: u32 = 0x00800000;
pub const SEC_IMAGE: u32 = 0x01000000;
pub const SEC_RESERVE: u32 = 0x04000000;
pub const SEC_COMMIT: u32 = 0x08000000;
pub const SEC_NOCACHE: u32 = 0x10000000;
pub const FILE_BEGIN: u32 = 0;
pub const FILE_CURRENT: u32 = 1;
pub const FILE_END: u32 = 2;
pub const FILE_CASE_SENSITIVE_SEARCH: u32 = 0x00000001;
pub const FILE_CASE_PRESERVED_NAMES: u32 = 0x00000002;
pub const FILE_UNICODE_ON_DISK: u32 = 0x00000004;
pub const FILE_PERSISTENT_ACLS: u32 = 0x00000008;
pub const FILE_MAP_COPY: u32 = 0x00000001;
pub const FILE_MAP_WRITE: u32 = 0x00000002;
pub const FILE_MAP_READ: u32 = 0x00000004;
pub const FILE_MAP_ALL_ACCESS: u32 = 0x000f001f;
pub const MOVEFILE_REPLACE_EXISTING: u32 = 0x00000001;
pub const MOVEFILE_COPY_ALLOWED: u32 = 0x00000002;
pub const MOVEFILE_DELAY_UNTIL_REBOOT: u32 = 0x00000004;
pub const FS_CASE_SENSITIVE: u32 = FILE_CASE_SENSITIVE_SEARCH;
pub const FS_CASE_IS_PRESERVED: u32 = FILE_CASE_PRESERVED_NAMES;
pub const FS_UNICODE_STORED_ON_DISK: u32 = FILE_UNICODE_ON_DISK;
pub const EXCEPTION_ACCESS_VIOLATION: u32 = STATUS_ACCESS_VIOLATION;
pub const EXCEPTION_DATATYPE_MISALIGNMENT: u32 = STATUS_DATATYPE_MISALIGNMENT;
pub const EXCEPTION_BREAKPOINT: u32 = STATUS_BREAKPOINT;
pub const EXCEPTION_SINGLE_STEP: u32 = STATUS_SINGLE_STEP;
pub const EXCEPTION_ARRAY_BOUNDS_EXCEEDED: u32 = STATUS_ARRAY_BOUNDS_EXCEEDED;
pub const EXCEPTION_FLT_DENORMAL_OPERAND: u32 = STATUS_FLOAT_DENORMAL_OPERAND;
pub const EXCEPTION_FLT_DIVIDE_BY_ZERO: u32 = STATUS_FLOAT_DIVIDE_BY_ZERO;
pub const EXCEPTION_FLT_INEXACT_RESULT: u32 = STATUS_FLOAT_INEXACT_RESULT;
pub const EXCEPTION_FLT_INVALID_OPERATION: u32 = STATUS_FLOAT_INVALID_OPERATION;
pub const EXCEPTION_FLT_OVERFLOW: u32 = STATUS_FLOAT_OVERFLOW;
pub const EXCEPTION_FLT_STACK_CHECK: u32 = STATUS_FLOAT_STACK_CHECK;
pub const EXCEPTION_FLT_UNDERFLOW: u32 = STATUS_FLOAT_UNDERFLOW;
pub const EXCEPTION_INT_DIVIDE_BY_ZERO: u32 = STATUS_INTEGER_DIVIDE_BY_ZERO;
pub const EXCEPTION_INT_OVERFLOW: u32 = STATUS_INTEGER_OVERFLOW;
pub const EXCEPTION_PRIV_INSTRUCTION: u32 = STATUS_PRIVILEGED_INSTRUCTION;
pub const EXCEPTION_IN_PAGE_ERROR: u32 = STATUS_IN_PAGE_ERROR;
pub const EXCEPTION_ILLEGAL_INSTRUCTION: u32 = STATUS_ILLEGAL_INSTRUCTION;
pub const EXCEPTION_NONCONTINUABLE_EXCEPTION: u32 = STATUS_NONCONTINUABLE_EXCEPTION;
pub const EXCEPTION_STACK_OVERFLOW: u32 = STATUS_STACK_OVERFLOW;
pub const EXCEPTION_INVALID_DISPOSITION: u32 = STATUS_INVALID_DISPOSITION;
pub const EXCEPTION_GUARD_PAGE: u32 = STATUS_GUARD_PAGE_VIOLATION;
pub const EXCEPTION_INVALID_HANDLE: u32 = STATUS_INVALID_HANDLE;
pub const CONTROL_C_EXIT: u32 = STATUS_CONTROL_C_EXIT;
pub const EXCEPTION_CRITICAL_SECTION_WAIT: u32 = 0xc0000194;
pub const DUPLICATE_CLOSE_SOURCE: u32 = 0x00000001;
pub const DUPLICATE_SAME_ACCESS: u32 = 0x00000002;
pub const HANDLE_FLAG_INHERIT: u32 = 0x00000001;
pub const HANDLE_FLAG_PROTECT_FROM_CLOSE: u32 = 0x00000002;
pub const HINSTANCE_ERROR: u32 = 32;
pub const THREAD_PRIORITY_LOWEST: i32 = THREAD_BASE_PRIORITY_MIN;
pub const THREAD_PRIORITY_BELOW_NORMAL: i32 = THREAD_PRIORITY_LOWEST+1;
pub const THREAD_PRIORITY_NORMAL: u32 = 0;
pub const THREAD_PRIORITY_HIGHEST: i32 = THREAD_BASE_PRIORITY_MAX;
pub const THREAD_PRIORITY_ABOVE_NORMAL: i32 = THREAD_PRIORITY_HIGHEST-1;
pub const THREAD_PRIORITY_ERROR_RETURN: u32 = 0x7fffffff;
pub const THREAD_PRIORITY_TIME_CRITICAL: i32 = THREAD_BASE_PRIORITY_LOWRT;
pub const THREAD_PRIORITY_IDLE: i32 = THREAD_BASE_PRIORITY_IDLE;
pub const VER_PLATFORM_WIN32s: u32 = 0;
pub const VER_PLATFORM_WIN32_WINDOWS: u32 = 1;
pub const VER_PLATFORM_WIN32_NT: u32 = 2;
pub const SCS_32BIT_BINARY: u32 = 0;
pub const SCS_DOS_BINARY: u32 = 1;
pub const SCS_WOW_BINARY: u32 = 2;
pub const SCS_PIF_BINARY: u32 = 3;
pub const SCS_POSIX_BINARY: u32 = 4;
pub const SCS_OS216_BINARY: u32 = 5;

// ======================= ручные константы (не сгенерированы из #define) =======================
/// `#define INVALID_HANDLE_VALUE16 ((HANDLE16) -1)`
pub const INVALID_HANDLE_VALUE16: HANDLE16 = 0xFFFF;
/// `#define INVALID_HANDLE_VALUE ((HANDLE) -1)` (строка 234)
pub const INVALID_HANDLE_VALUE: HANDLE = usize::MAX as HANDLE;
/// `#define STD_INPUT_HANDLE ((DWORD) -10)` (строка 734)
pub const STD_INPUT_HANDLE: DWORD = 0xFFFFFFF6;
/// `#define STD_OUTPUT_HANDLE ((DWORD) -11)`
pub const STD_OUTPUT_HANDLE: DWORD = 0xFFFFFFF5;
/// `#define STD_ERROR_HANDLE ((DWORD) -12)`
pub const STD_ERROR_HANDLE: DWORD = 0xFFFFFFF4;
/// PURGE_TXABORT (строка 320; многострочный комментарий в исходнике).
pub const PURGE_TXABORT: DWORD = 0x0001;
/// PURGE_RXABORT (строка 322).
pub const PURGE_RXABORT: DWORD = 0x0002;
/// `#define GetCurrentProcess() ((HANDLE)0xffffffff)` (строка 1774) —
/// в виде константы, т.к. имя занято extern-функцией (строка 1272).
pub const GET_CURRENT_PROCESS_HANDLE: HANDLE = 0xFFFF_FFFFu32 as HANDLE;
/// `#define GetCurrentThread() ((HANDLE)0xfffffffe)` (строка 1775) — аналогично.
pub const GET_CURRENT_THREAD_HANDLE: HANDLE = 0xFFFF_FFFEu32 as HANDLE;

/// `#define MAKEINTRESOURCEA(i) (LPSTR)((DWORD)((WORD)(i)))` (строка 351).
pub const fn MAKEINTRESOURCEA(i: WORD) -> LPSTR { (i as DWORD) as LPSTR }
/// `#define MAKEINTRESOURCEW(i) (LPWSTR)((DWORD)((WORD)(i)))` (строка 352).
pub const fn MAKEINTRESOURCEW(i: WORD) -> LPWSTR { (i as DWORD) as LPWSTR }
/// `#define MAKEINTRESOURCE WINELIB_NAME_AW(MAKEINTRESOURCE)` — generic = A-вариант.
pub const fn MAKEINTRESOURCE(i: WORD) -> LPCSTR { MAKEINTRESOURCEA(i) as LPCSTR }


// ======================= функции winbase.h (только сигнатуры) =======================
// Все объявления `WINAPI` из заголовка, включая *16/*A/*W варианты.
// Generic-winlib имена (`#define Foo WINELIB_NAME_AW(Foo)`, 119 шт.) отдельной
// функцией не заведены: в зависимости от UNICODE генерируется FooA или FooW,
// оба варианта объявлены ниже.
#[allow(non_snake_case)]
extern "system" {
    pub fn ClearCommError(arg0: INT, arg1: *mut DWORD, arg2: *mut COMSTAT) -> WIN_BOOL;
    pub fn BuildCommDCBA(arg0: LPCSTR, arg1: *mut DCB) -> WIN_BOOL;
    pub fn BuildCommDCBW(arg0: LPCWSTR, arg1: *mut DCB) -> WIN_BOOL;
    pub fn BuildCommDCBAndTimeoutsA(arg0: LPCSTR, arg1: *mut DCB, arg2: *mut COMMTIMEOUTS) -> WIN_BOOL;
    pub fn BuildCommDCBAndTimeoutsW(arg0: LPCWSTR, arg1: *mut DCB, arg2: *mut COMMTIMEOUTS) -> WIN_BOOL;
    pub fn GetCommTimeouts(arg0: HANDLE, arg1: *mut COMMTIMEOUTS) -> WIN_BOOL;
    pub fn SetCommTimeouts(arg0: HANDLE, arg1: *mut COMMTIMEOUTS) -> WIN_BOOL;
    pub fn GetCommState(arg0: INT, arg1: *mut DCB) -> WIN_BOOL;
    pub fn SetCommState(arg0: INT, arg1: *mut DCB) -> WIN_BOOL;
    pub fn TransmitCommChar(arg0: INT, arg1: CHAR) -> WIN_BOOL;
    pub fn SetupComm(arg0: HANDLE, arg1: DWORD, arg2: DWORD) -> WIN_BOOL;
    pub fn GetCommProperties(arg0: HANDLE, arg1: *mut *mut DCB) -> WIN_BOOL;
    pub fn GetVersionEx16(arg0: *mut OSVERSIONINFO16) -> WIN_BOOL16;
    pub fn GetVersionExA(arg0: *mut OSVERSIONINFOA) -> WIN_BOOL;
    pub fn GetVersionExW(arg0: *mut OSVERSIONINFOW) -> WIN_BOOL;
    pub fn DeleteCriticalSection(lpCrit: *mut CRITICAL_SECTION);
    pub fn EnterCriticalSection(lpCrit: *mut CRITICAL_SECTION);
    pub fn TryEnterCriticalSection(lpCrit: *mut CRITICAL_SECTION) -> WIN_BOOL;
    pub fn InitializeCriticalSection(lpCrit: *mut CRITICAL_SECTION);
    pub fn LeaveCriticalSection(lpCrit: *mut CRITICAL_SECTION);
    pub fn MakeCriticalSectionGlobal(lpCrit: *mut CRITICAL_SECTION);
    pub fn GetProcessWorkingSetSize(arg0: HANDLE, arg1: *mut DWORD, arg2: *mut DWORD) -> WIN_BOOL;
    pub fn QueueUserAPC(arg0: PAPCFUNC, arg1: HANDLE, arg2: ULONG_PTR) -> DWORD;
    pub fn RaiseException(arg0: DWORD, arg1: DWORD, arg2: DWORD, arg3: *mut DWORD);
    pub fn SetProcessWorkingSetSize(arg0: HANDLE, arg1: DWORD, arg2: DWORD) -> WIN_BOOL;
    pub fn TerminateProcess(arg0: HANDLE, arg1: DWORD) -> WIN_BOOL;
    pub fn TerminateThread(arg0: HANDLE, arg1: DWORD) -> WIN_BOOL;
    pub fn GetExitCodeThread(arg0: HANDLE, arg1: *mut DWORD) -> WIN_BOOL;
    pub fn GetBinaryTypeA(lpApplicationName: LPCSTR, lpBinaryType: *mut DWORD) -> WIN_BOOL;
    pub fn GetBinaryTypeW(lpApplicationName: LPCWSTR, lpBinaryType: *mut DWORD) -> WIN_BOOL;
    pub fn GetWinDebugInfo16(arg0: *mut WINDEBUGINFO, arg1: UINT16) -> WIN_BOOL16;
    pub fn SetWinDebugInfo16(arg0: *mut WINDEBUGINFO) -> WIN_BOOL16;
    pub fn AttachThreadInput(arg0: DWORD, arg1: DWORD, arg2: WIN_BOOL) -> WIN_BOOL;
    pub fn AccessCheck(arg0: *mut SECURITY_DESCRIPTOR, arg1: HANDLE, arg2: DWORD, arg3: *mut GENERIC_MAPPING, arg4: *mut PRIVILEGE_SET, arg5: *mut DWORD, arg6: *mut DWORD, arg7: *mut WIN_BOOL) -> WIN_BOOL;
    pub fn AdjustTokenPrivileges(arg0: HANDLE, arg1: WIN_BOOL, arg2: LPVOID, arg3: DWORD, arg4: LPVOID, arg5: *mut DWORD) -> WIN_BOOL;
    pub fn AllocateAndInitializeSid(arg0: *mut SID_IDENTIFIER_AUTHORITY, arg1: BYTE, arg2: DWORD, arg3: DWORD, arg4: DWORD, arg5: DWORD, arg6: DWORD, arg7: DWORD, arg8: DWORD, arg9: DWORD, arg10: *mut PSID) -> WIN_BOOL;
    pub fn AllocateLocallyUniqueId(arg0: *mut LUID) -> WIN_BOOL;
    pub fn AllocConsole() -> WIN_BOOL;
    pub fn AreFileApisANSI() -> WIN_BOOL;
    pub fn BackupEventLogA(arg0: HANDLE, arg1: LPCSTR) -> WIN_BOOL;
    pub fn BackupEventLogW(arg0: HANDLE, arg1: LPCWSTR) -> WIN_BOOL;
    pub fn Beep(arg0: DWORD, arg1: DWORD) -> WIN_BOOL;
    pub fn CancelWaitableTimer(arg0: HANDLE) -> WIN_BOOL;
    pub fn ClearEventLogA(arg0: HANDLE, arg1: LPCSTR) -> WIN_BOOL;
    pub fn ClearEventLogW(arg0: HANDLE, arg1: LPCWSTR) -> WIN_BOOL;
    pub fn CloseEventLog(arg0: HANDLE) -> WIN_BOOL;
    pub fn CloseHandle(arg0: HANDLE) -> WIN_BOOL;
    pub fn ContinueDebugEvent(arg0: DWORD, arg1: DWORD, arg2: DWORD) -> WIN_BOOL;
    pub fn ConvertToGlobalHandle(hSrc: HANDLE) -> HANDLE;
    pub fn CopyFileA(arg0: LPCSTR, arg1: LPCSTR, arg2: WIN_BOOL) -> WIN_BOOL;
    pub fn CopyFileW(arg0: LPCWSTR, arg1: LPCWSTR, arg2: WIN_BOOL) -> WIN_BOOL;
    pub fn CopyFileExA(arg0: LPCSTR, arg1: LPCSTR, arg2: LPPROGRESS_ROUTINE, arg3: LPVOID, arg4: *mut WIN_BOOL, arg5: DWORD) -> WIN_BOOL;
    pub fn CopyFileExW(arg0: LPCWSTR, arg1: LPCWSTR, arg2: LPPROGRESS_ROUTINE, arg3: LPVOID, arg4: *mut WIN_BOOL, arg5: DWORD) -> WIN_BOOL;
    pub fn CopySid(arg0: DWORD, arg1: PSID, arg2: PSID) -> WIN_BOOL;
    pub fn CompareFileTime(arg0: *mut FILETIME, arg1: *mut FILETIME) -> INT;
    pub fn CreateEventA(arg0: *mut SECURITY_ATTRIBUTES, arg1: WIN_BOOL, arg2: WIN_BOOL, arg3: LPCSTR) -> HANDLE;
    pub fn CreateEventW(arg0: *mut SECURITY_ATTRIBUTES, arg1: WIN_BOOL, arg2: WIN_BOOL, arg3: LPCWSTR) -> HANDLE;
    pub fn CreateFileA(arg0: LPCSTR, arg1: DWORD, arg2: DWORD, arg3: *mut SECURITY_ATTRIBUTES, arg4: DWORD, arg5: DWORD, arg6: HANDLE) -> HANDLE;
    pub fn CreateFileW(arg0: LPCWSTR, arg1: DWORD, arg2: DWORD, arg3: *mut SECURITY_ATTRIBUTES, arg4: DWORD, arg5: DWORD, arg6: HANDLE) -> HANDLE;
    pub fn CreateFileMappingA(arg0: HANDLE, arg1: *mut SECURITY_ATTRIBUTES, arg2: DWORD, arg3: DWORD, arg4: DWORD, arg5: LPCSTR) -> HANDLE;
    pub fn CreateFileMappingW(arg0: HANDLE, arg1: *mut SECURITY_ATTRIBUTES, arg2: DWORD, arg3: DWORD, arg4: DWORD, arg5: LPCWSTR) -> HANDLE;
    pub fn CreateMutexA(arg0: *mut SECURITY_ATTRIBUTES, arg1: WIN_BOOL, arg2: LPCSTR) -> HANDLE;
    pub fn CreateMutexW(arg0: *mut SECURITY_ATTRIBUTES, arg1: WIN_BOOL, arg2: LPCWSTR) -> HANDLE;
    pub fn CreatePipe(arg0: *mut HANDLE, arg1: *mut HANDLE, arg2: *mut SECURITY_ATTRIBUTES, arg3: DWORD) -> WIN_BOOL;
    pub fn CreateProcessA(arg0: LPCSTR, arg1: LPSTR, arg2: *mut SECURITY_ATTRIBUTES, arg3: *mut SECURITY_ATTRIBUTES, arg4: WIN_BOOL, arg5: DWORD, arg6: LPVOID, arg7: LPCSTR, arg8: *mut STARTUPINFOA, arg9: *mut PROCESS_INFORMATION) -> WIN_BOOL;
    pub fn CreateProcessW(arg0: LPCWSTR, arg1: LPWSTR, arg2: *mut SECURITY_ATTRIBUTES, arg3: *mut SECURITY_ATTRIBUTES, arg4: WIN_BOOL, arg5: DWORD, arg6: LPVOID, arg7: LPCWSTR, arg8: *mut STARTUPINFOW, arg9: *mut PROCESS_INFORMATION) -> WIN_BOOL;
    pub fn CreateSemaphoreA(arg0: *mut SECURITY_ATTRIBUTES, arg1: LONG, arg2: LONG, arg3: LPCSTR) -> HANDLE;
    pub fn CreateSemaphoreW(arg0: *mut SECURITY_ATTRIBUTES, arg1: LONG, arg2: LONG, arg3: LPCWSTR) -> HANDLE;
    pub fn CreateThread(arg0: *mut SECURITY_ATTRIBUTES, arg1: DWORD, arg2: LPTHREAD_START_ROUTINE, arg3: LPVOID, arg4: DWORD, arg5: *mut DWORD) -> HANDLE;
    pub fn CreateWaitableTimerA(arg0: *mut SECURITY_ATTRIBUTES, arg1: WIN_BOOL, arg2: LPCSTR) -> HANDLE;
    pub fn CreateWaitableTimerW(arg0: *mut SECURITY_ATTRIBUTES, arg1: WIN_BOOL, arg2: LPCWSTR) -> HANDLE;
    pub fn DebugActiveProcess(arg0: DWORD) -> WIN_BOOL;
    pub fn DebugBreak();
    pub fn DeregisterEventSource(arg0: HANDLE) -> WIN_BOOL;
    pub fn DisableThreadLibraryCalls(arg0: HMODULE) -> WIN_BOOL;
    pub fn DosDateTimeToFileTime(arg0: WORD, arg1: WORD, arg2: *mut FILETIME) -> WIN_BOOL;
    pub fn DuplicateHandle(arg0: HANDLE, arg1: HANDLE, arg2: HANDLE, arg3: *mut HANDLE, arg4: DWORD, arg5: WIN_BOOL, arg6: DWORD) -> WIN_BOOL;
    pub fn EnumDateFormatsA(lpDateFmtEnumProc: DATEFMT_ENUMPROCA, Locale: LCID, dwFlags: DWORD) -> WIN_BOOL;
    pub fn EnumDateFormatsW(lpDateFmtEnumProc: DATEFMT_ENUMPROCW, Locale: LCID, dwFlags: DWORD) -> WIN_BOOL;
    pub fn EnumResourceLanguagesA(arg0: HMODULE, arg1: LPCSTR, arg2: LPCSTR, arg3: ENUMRESLANGPROCA, arg4: LONG) -> WIN_BOOL;
    pub fn EnumResourceLanguagesW(arg0: HMODULE, arg1: LPCWSTR, arg2: LPCWSTR, arg3: ENUMRESLANGPROCW, arg4: LONG) -> WIN_BOOL;
    pub fn EnumResourceNamesA(arg0: HMODULE, arg1: LPCSTR, arg2: ENUMRESNAMEPROCA, arg3: LONG) -> WIN_BOOL;
    pub fn EnumResourceNamesW(arg0: HMODULE, arg1: LPCWSTR, arg2: ENUMRESNAMEPROCW, arg3: LONG) -> WIN_BOOL;
    pub fn EnumResourceTypesA(arg0: HMODULE, arg1: ENUMRESTYPEPROCA, arg2: LONG) -> WIN_BOOL;
    pub fn EnumResourceTypesW(arg0: HMODULE, arg1: ENUMRESTYPEPROCW, arg2: LONG) -> WIN_BOOL;
    pub fn EnumSystemCodePagesA(arg0: CODEPAGE_ENUMPROCA, arg1: DWORD) -> WIN_BOOL;
    pub fn EnumSystemCodePagesW(arg0: CODEPAGE_ENUMPROCW, arg1: DWORD) -> WIN_BOOL;
    pub fn EnumSystemLocalesA(arg0: LOCALE_ENUMPROCA, arg1: DWORD) -> WIN_BOOL;
    pub fn EnumSystemLocalesW(arg0: LOCALE_ENUMPROCW, arg1: DWORD) -> WIN_BOOL;
    pub fn EnumTimeFormatsA(lpTimeFmtEnumProc: TIMEFMT_ENUMPROCA, Locale: LCID, dwFlags: DWORD) -> WIN_BOOL;
    pub fn EnumTimeFormatsW(lpTimeFmtEnumProc: TIMEFMT_ENUMPROCW, Locale: LCID, dwFlags: DWORD) -> WIN_BOOL;
    pub fn EqualSid(arg0: PSID, arg1: PSID) -> WIN_BOOL;
    pub fn EqualPrefixSid(arg0: PSID, arg1: PSID) -> WIN_BOOL;
    pub fn ExitProcess(arg0: DWORD) -> !;
    pub fn ExitThread(arg0: DWORD) -> !;
    pub fn ExpandEnvironmentStringsA(arg0: LPCSTR, arg1: LPSTR, arg2: DWORD) -> DWORD;
    pub fn ExpandEnvironmentStringsW(arg0: LPCWSTR, arg1: LPWSTR, arg2: DWORD) -> DWORD;
    pub fn FileTimeToDosDateTime(arg0: *const FILETIME, arg1: *mut WORD, arg2: *mut WORD) -> WIN_BOOL;
    pub fn FileTimeToLocalFileTime(arg0: *const FILETIME, arg1: *mut FILETIME) -> WIN_BOOL;
    pub fn FileTimeToSystemTime(arg0: *const FILETIME, arg1: *mut SYSTEMTIME) -> WIN_BOOL;
    pub fn FindFirstChangeNotificationA(arg0: LPCSTR, arg1: WIN_BOOL, arg2: DWORD) -> HANDLE;
    pub fn FindFirstChangeNotificationW(arg0: LPCWSTR, arg1: WIN_BOOL, arg2: DWORD) -> HANDLE;
    pub fn FindNextChangeNotification(arg0: HANDLE) -> WIN_BOOL;
    pub fn FindCloseChangeNotification(arg0: HANDLE) -> WIN_BOOL;
    pub fn FindResourceExA(arg0: HMODULE, arg1: LPCSTR, arg2: LPCSTR, arg3: WORD) -> HRSRC;
    pub fn FindResourceExW(arg0: HMODULE, arg1: LPCWSTR, arg2: LPCWSTR, arg3: WORD) -> HRSRC;
    pub fn FlushConsoleInputBuffer(arg0: HANDLE) -> WIN_BOOL;
    pub fn FlushFileBuffers(arg0: HANDLE) -> WIN_BOOL;
    pub fn FlushViewOfFile(arg0: *const c_void, arg1: DWORD) -> WIN_BOOL;
    pub fn FormatMessageA(arg0: DWORD, arg1: *const c_void, arg2: DWORD, arg3: DWORD, arg4: LPSTR, arg5: DWORD, arg6: *mut DWORD) -> DWORD;
    pub fn FormatMessageW(arg0: DWORD, arg1: *const c_void, arg2: DWORD, arg3: DWORD, arg4: LPWSTR, arg5: DWORD, arg6: *mut DWORD) -> DWORD;
    pub fn FreeConsole() -> WIN_BOOL;
    pub fn FreeEnvironmentStringsA(arg0: LPSTR) -> WIN_BOOL;
    pub fn FreeEnvironmentStringsW(arg0: LPWSTR) -> WIN_BOOL;
    pub fn FreeSid(arg0: PSID) -> PVOID;
    pub fn GetACP() -> UINT;
    pub fn GetCommandLineA() -> LPCSTR;
    pub fn GetCommandLineW() -> LPCWSTR;
    pub fn GetComputerNameA(arg0: LPSTR, arg1: *mut DWORD) -> WIN_BOOL;
    pub fn GetComputerNameW(arg0: LPWSTR, arg1: *mut DWORD) -> WIN_BOOL;
    pub fn GetConsoleCP() -> UINT;
    pub fn GetConsoleMode(arg0: HANDLE, arg1: *mut DWORD) -> WIN_BOOL;
    pub fn GetConsoleOutputCP() -> UINT;
    pub fn GetConsoleTitleA(arg0: LPSTR, arg1: DWORD) -> DWORD;
    pub fn GetConsoleTitleW(arg0: LPWSTR, arg1: DWORD) -> DWORD;
    pub fn GetCommMask(arg0: HANDLE, arg1: *mut DWORD) -> WIN_BOOL;
    pub fn GetCommModemStatus(arg0: HANDLE, arg1: *mut DWORD) -> WIN_BOOL;
    pub fn GetCurrentProcess() -> HANDLE;
    pub fn GetCurrentThread() -> HANDLE;
    pub fn GetDateFormatA(arg0: LCID, arg1: DWORD, arg2: *mut SYSTEMTIME, arg3: LPCSTR, arg4: LPSTR, arg5: INT) -> INT;
    pub fn GetDateFormatW(arg0: LCID, arg1: DWORD, arg2: *mut SYSTEMTIME, arg3: LPCWSTR, arg4: LPWSTR, arg5: INT) -> INT;
    pub fn GetEnvironmentStringsA() -> LPSTR;
    pub fn GetEnvironmentStringsW() -> LPWSTR;
    pub fn GetEnvironmentVariableA(arg0: LPCSTR, arg1: LPSTR, arg2: DWORD) -> DWORD;
    pub fn GetEnvironmentVariableW(arg0: LPCWSTR, arg1: LPWSTR, arg2: DWORD) -> DWORD;
    pub fn GetFileAttributesExA(arg0: LPCSTR, arg1: GET_FILEEX_INFO_LEVELS, arg2: LPVOID) -> WIN_BOOL;
    pub fn GetFileAttributesExW(arg0: LPCWSTR, arg1: GET_FILEEX_INFO_LEVELS, arg2: LPVOID) -> WIN_BOOL;
    pub fn GetFileInformationByHandle(arg0: HANDLE, arg1: *mut BY_HANDLE_FILE_INFORMATION) -> DWORD;
    pub fn GetFileSecurityA(arg0: LPCSTR, arg1: SECURITY_INFORMATION, arg2: *mut SECURITY_DESCRIPTOR, arg3: DWORD, arg4: *mut DWORD) -> WIN_BOOL;
    pub fn GetFileSecurityW(arg0: LPCWSTR, arg1: SECURITY_INFORMATION, arg2: *mut SECURITY_DESCRIPTOR, arg3: DWORD, arg4: *mut DWORD) -> WIN_BOOL;
    pub fn GetFileSize(arg0: HANDLE, arg1: *mut DWORD) -> DWORD;
    pub fn GetFileTime(arg0: HANDLE, arg1: *mut FILETIME, arg2: *mut FILETIME, arg3: *mut FILETIME) -> WIN_BOOL;
    pub fn GetFileType(arg0: HANDLE) -> DWORD;
    pub fn GetFullPathNameA(arg0: LPCSTR, arg1: DWORD, arg2: LPSTR, arg3: *mut LPSTR) -> DWORD;
    pub fn GetFullPathNameW(arg0: LPCWSTR, arg1: DWORD, arg2: LPWSTR, arg3: *mut LPWSTR) -> DWORD;
    pub fn GetHandleInformation(arg0: HANDLE, arg1: *mut DWORD) -> WIN_BOOL;
    pub fn GetLargestConsoleWindowSize(arg0: HANDLE) -> COORD;
    pub fn GetLengthSid(arg0: PSID) -> DWORD;
    pub fn GetLocalTime(arg0: *mut SYSTEMTIME);
    pub fn GetLogicalDrives() -> DWORD;
    pub fn GetLongPathNameA(arg0: LPCSTR, arg1: LPSTR, arg2: DWORD) -> DWORD;
    pub fn GetLongPathNameW(arg0: LPCWSTR, arg1: LPWSTR, arg2: DWORD) -> DWORD;
    pub fn GetNumberOfConsoleInputEvents(arg0: HANDLE, arg1: *mut DWORD) -> WIN_BOOL;
    pub fn GetNumberOfConsoleMouseButtons(arg0: *mut DWORD) -> WIN_BOOL;
    pub fn GetNumberOfEventLogRecords(arg0: HANDLE, arg1: *mut DWORD) -> WIN_BOOL;
    pub fn GetOEMCP() -> UINT;
    pub fn GetOldestEventLogRecord(arg0: HANDLE, arg1: *mut DWORD) -> WIN_BOOL;
    pub fn GetPriorityClass(arg0: HANDLE) -> DWORD;
    pub fn GetProcessVersion(arg0: DWORD) -> DWORD;
    pub fn GetSecurityDescriptorControl(arg0: *mut SECURITY_DESCRIPTOR, arg1: *mut SECURITY_DESCRIPTOR_CONTROL, arg2: *mut DWORD) -> WIN_BOOL;
    pub fn GetSecurityDescriptorDacl(arg0: *mut SECURITY_DESCRIPTOR, arg1: *mut WIN_BOOL, arg2: *mut PACL, arg3: *mut WIN_BOOL) -> WIN_BOOL;
    pub fn GetSecurityDescriptorGroup(arg0: *mut SECURITY_DESCRIPTOR, arg1: *mut PSID, arg2: *mut WIN_BOOL) -> WIN_BOOL;
    pub fn GetSecurityDescriptorLength(arg0: *mut SECURITY_DESCRIPTOR) -> DWORD;
    pub fn GetSecurityDescriptorOwner(arg0: *mut SECURITY_DESCRIPTOR, arg1: *mut PSID, arg2: *mut WIN_BOOL) -> WIN_BOOL;
    pub fn GetSecurityDescriptorSacl(arg0: *mut SECURITY_DESCRIPTOR, arg1: *mut WIN_BOOL, arg2: *mut PACL, arg3: *mut WIN_BOOL) -> WIN_BOOL;
    pub fn GetSidIdentifierAuthority(arg0: PSID) -> *mut SID_IDENTIFIER_AUTHORITY;
    pub fn GetSidLengthRequired(arg0: BYTE) -> DWORD;
    pub fn GetSidSubAuthority(arg0: PSID, arg1: DWORD) -> *mut DWORD;
    pub fn GetSidSubAuthorityCount(arg0: PSID) -> *mut UCHAR;
    pub fn GetShortPathNameA(arg0: LPCSTR, arg1: LPSTR, arg2: DWORD) -> DWORD;
    pub fn GetShortPathNameW(arg0: LPCWSTR, arg1: LPWSTR, arg2: DWORD) -> DWORD;
    pub fn GetStdHandle(arg0: DWORD) -> HFILE;
    pub fn GetStringTypeExA(arg0: LCID, arg1: DWORD, arg2: LPCSTR, arg3: INT, arg4: *mut WORD) -> WIN_BOOL;
    pub fn GetStringTypeExW(arg0: LCID, arg1: DWORD, arg2: LPCWSTR, arg3: INT, arg4: *mut WORD) -> WIN_BOOL;
    pub fn GetSystemInfo(arg0: *mut SYSTEM_INFO);
    pub fn GetSystemPowerStatus(arg0: *mut SYSTEM_POWER_STATUS) -> WIN_BOOL;
    pub fn GetSystemTime(arg0: *mut SYSTEMTIME);
    pub fn GetSystemTimeAsFileTime(arg0: *mut FILETIME);
    pub fn GetTimeFormatA(arg0: LCID, arg1: DWORD, arg2: *mut SYSTEMTIME, arg3: LPCSTR, arg4: LPSTR, arg5: INT) -> INT;
    pub fn GetTimeFormatW(arg0: LCID, arg1: DWORD, arg2: *mut SYSTEMTIME, arg3: LPCWSTR, arg4: LPWSTR, arg5: INT) -> INT;
    pub fn GetThreadContext(arg0: HANDLE, arg1: *mut CONTEXT) -> WIN_BOOL;
    pub fn GetThreadLocale() -> LCID;
    pub fn GetThreadPriority(arg0: HANDLE) -> INT;
    pub fn GetThreadSelectorEntry(arg0: HANDLE, arg1: DWORD, arg2: *mut LDT_ENTRY) -> WIN_BOOL;
    pub fn GetThreadTimes(arg0: HANDLE, arg1: *mut FILETIME, arg2: *mut FILETIME, arg3: *mut FILETIME, arg4: *mut FILETIME) -> WIN_BOOL;
    pub fn GetTokenInformation(arg0: HANDLE, arg1: TOKEN_INFORMATION_CLASS, arg2: LPVOID, arg3: DWORD, arg4: *mut DWORD) -> WIN_BOOL;
    pub fn GetUserNameA(arg0: LPSTR, arg1: *mut DWORD) -> WIN_BOOL;
    pub fn GetUserNameW(arg0: LPWSTR, arg1: *mut DWORD) -> WIN_BOOL;
    pub fn GlobalMemoryStatus(arg0: *mut MEMORYSTATUS);
    pub fn HeapAlloc(arg0: HANDLE, arg1: DWORD, arg2: DWORD) -> LPVOID;
    pub fn HeapCompact(arg0: HANDLE, arg1: DWORD) -> DWORD;
    pub fn HeapCreate(arg0: DWORD, arg1: DWORD, arg2: DWORD) -> HANDLE;
    pub fn HeapDestroy(arg0: HANDLE) -> WIN_BOOL;
    pub fn HeapFree(arg0: HANDLE, arg1: DWORD, arg2: LPVOID) -> WIN_BOOL;
    pub fn HeapLock(arg0: HANDLE) -> WIN_BOOL;
    pub fn HeapReAlloc(arg0: HANDLE, arg1: DWORD, arg2: LPVOID, arg3: DWORD) -> LPVOID;
    pub fn HeapSize(arg0: HANDLE, arg1: DWORD, arg2: LPVOID) -> DWORD;
    pub fn HeapUnlock(arg0: HANDLE) -> WIN_BOOL;
    pub fn HeapValidate(arg0: HANDLE, arg1: DWORD, arg2: *const c_void) -> WIN_BOOL;
    pub fn HeapWalk(arg0: HANDLE, arg1: *mut PROCESS_HEAP_ENTRY) -> WIN_BOOL;
    pub fn InitializeSid(arg0: PSID, arg1: *mut SID_IDENTIFIER_AUTHORITY, arg2: BYTE) -> WIN_BOOL;
    pub fn IsValidSecurityDescriptor(arg0: *mut SECURITY_DESCRIPTOR) -> WIN_BOOL;
    pub fn IsValidSid(arg0: PSID) -> WIN_BOOL;
    pub fn ImpersonateSelf(arg0: SECURITY_IMPERSONATION_LEVEL) -> WIN_BOOL;
    pub fn IsDBCSLeadByteEx(arg0: UINT, arg1: BYTE) -> WIN_BOOL;
    pub fn IsProcessorFeaturePresent(arg0: DWORD) -> WIN_BOOL;
    pub fn IsValidLocale(arg0: DWORD, arg1: DWORD) -> WIN_BOOL;
    pub fn LookupAccountSidA(arg0: LPCSTR, arg1: PSID, arg2: LPSTR, arg3: *mut DWORD, arg4: LPSTR, arg5: *mut DWORD, arg6: *mut SID_NAME_USE) -> WIN_BOOL;
    pub fn LookupAccountSidW(arg0: LPCWSTR, arg1: PSID, arg2: LPWSTR, arg3: *mut DWORD, arg4: LPWSTR, arg5: *mut DWORD, arg6: *mut SID_NAME_USE) -> WIN_BOOL;
    pub fn LocalFileTimeToFileTime(arg0: *const FILETIME, arg1: *mut FILETIME) -> WIN_BOOL;
    pub fn LockFile(arg0: HANDLE, arg1: DWORD, arg2: DWORD, arg3: DWORD, arg4: DWORD) -> WIN_BOOL;
    pub fn LockFileEx(arg0: HANDLE, arg1: DWORD, arg2: DWORD, arg3: DWORD, arg4: DWORD, arg5: *mut OVERLAPPED) -> WIN_BOOL;
    pub fn LookupPrivilegeValueA(arg0: LPCSTR, arg1: LPCSTR, arg2: LPVOID) -> WIN_BOOL;
    pub fn LookupPrivilegeValueW(arg0: LPCWSTR, arg1: LPCWSTR, arg2: LPVOID) -> WIN_BOOL;
    pub fn MakeSelfRelativeSD(arg0: *mut SECURITY_DESCRIPTOR, arg1: *mut SECURITY_DESCRIPTOR, arg2: *mut DWORD) -> WIN_BOOL;
    pub fn MapHModuleSL(arg0: HMODULE16) -> HMODULE;
    pub fn MapHModuleLS(arg0: HMODULE) -> HMODULE16;
    pub fn MapLS(arg0: LPVOID) -> SEGPTR;
    pub fn MapSL(arg0: SEGPTR) -> LPVOID;
    pub fn MapViewOfFile(arg0: HANDLE, arg1: DWORD, arg2: DWORD, arg3: DWORD, arg4: DWORD) -> LPVOID;
    pub fn MapViewOfFileEx(arg0: HANDLE, arg1: DWORD, arg2: DWORD, arg3: DWORD, arg4: DWORD, arg5: LPVOID) -> LPVOID;
    pub fn MoveFileA(arg0: LPCSTR, arg1: LPCSTR) -> WIN_BOOL;
    pub fn MoveFileW(arg0: LPCWSTR, arg1: LPCWSTR) -> WIN_BOOL;
    pub fn MoveFileExA(arg0: LPCSTR, arg1: LPCSTR, arg2: DWORD) -> WIN_BOOL;
    pub fn MoveFileExW(arg0: LPCWSTR, arg1: LPCWSTR, arg2: DWORD) -> WIN_BOOL;
    pub fn MultiByteToWideChar(arg0: UINT, arg1: DWORD, arg2: LPCSTR, arg3: INT, arg4: LPWSTR, arg5: INT) -> INT;
    pub fn NotifyChangeEventLog(arg0: HANDLE, arg1: HANDLE) -> WIN_BOOL;
    pub fn WideCharToMultiByte(arg0: UINT, arg1: DWORD, arg2: LPCWSTR, arg3: INT, arg4: LPSTR, arg5: INT, arg6: LPCSTR, arg7: *mut WIN_BOOL) -> INT;
    pub fn OpenBackupEventLogA(arg0: LPCSTR, arg1: LPCSTR) -> HANDLE;
    pub fn OpenBackupEventLogW(arg0: LPCWSTR, arg1: LPCWSTR) -> HANDLE;
    pub fn OpenEventA(arg0: DWORD, arg1: WIN_BOOL, arg2: LPCSTR) -> HANDLE;
    pub fn OpenEventW(arg0: DWORD, arg1: WIN_BOOL, arg2: LPCWSTR) -> HANDLE;
    pub fn OpenEventLogA(arg0: LPCSTR, arg1: LPCSTR) -> HANDLE;
    pub fn OpenEventLogW(arg0: LPCWSTR, arg1: LPCWSTR) -> HANDLE;
    pub fn OpenFileMappingA(arg0: DWORD, arg1: WIN_BOOL, arg2: LPCSTR) -> HANDLE;
    pub fn OpenFileMappingW(arg0: DWORD, arg1: WIN_BOOL, arg2: LPCWSTR) -> HANDLE;
    pub fn OpenMutexA(arg0: DWORD, arg1: WIN_BOOL, arg2: LPCSTR) -> HANDLE;
    pub fn OpenMutexW(arg0: DWORD, arg1: WIN_BOOL, arg2: LPCWSTR) -> HANDLE;
    pub fn OpenProcess(arg0: DWORD, arg1: WIN_BOOL, arg2: DWORD) -> HANDLE;
    pub fn OpenProcessToken(arg0: HANDLE, arg1: DWORD, arg2: *mut HANDLE) -> WIN_BOOL;
    pub fn OpenSemaphoreA(arg0: DWORD, arg1: WIN_BOOL, arg2: LPCSTR) -> HANDLE;
    pub fn OpenSemaphoreW(arg0: DWORD, arg1: WIN_BOOL, arg2: LPCWSTR) -> HANDLE;
    pub fn OpenThreadToken(arg0: HANDLE, arg1: DWORD, arg2: WIN_BOOL, arg3: *mut HANDLE) -> WIN_BOOL;
    pub fn OpenWaitableTimerA(arg0: DWORD, arg1: WIN_BOOL, arg2: LPCSTR) -> HANDLE;
    pub fn OpenWaitableTimerW(arg0: DWORD, arg1: WIN_BOOL, arg2: LPCWSTR) -> HANDLE;
    pub fn PulseEvent(arg0: HANDLE) -> WIN_BOOL;
    pub fn PurgeComm(arg0: HANDLE, arg1: DWORD) -> WIN_BOOL;
    pub fn QueryDosDeviceA(arg0: LPCSTR, arg1: LPSTR, arg2: DWORD) -> DWORD;
    pub fn QueryDosDeviceW(arg0: LPCWSTR, arg1: LPWSTR, arg2: DWORD) -> DWORD;
    pub fn QueryPerformanceCounter(arg0: *mut LARGE_INTEGER) -> WIN_BOOL;
    pub fn ReadConsoleA(arg0: HANDLE, arg1: LPVOID, arg2: DWORD, arg3: *mut DWORD, arg4: LPVOID) -> WIN_BOOL;
    pub fn ReadConsoleW(arg0: HANDLE, arg1: LPVOID, arg2: DWORD, arg3: *mut DWORD, arg4: LPVOID) -> WIN_BOOL;
    pub fn ReadConsoleOutputCharacterA(arg0: HANDLE, arg1: LPSTR, arg2: DWORD, arg3: COORD, arg4: *mut DWORD) -> WIN_BOOL;
    pub fn ReadEventLogA(arg0: HANDLE, arg1: DWORD, arg2: DWORD, arg3: LPVOID, arg4: DWORD, arg5: *mut DWORD, arg6: *mut DWORD) -> WIN_BOOL;
    pub fn ReadEventLogW(arg0: HANDLE, arg1: DWORD, arg2: DWORD, arg3: LPVOID, arg4: DWORD, arg5: *mut DWORD, arg6: *mut DWORD) -> WIN_BOOL;
    pub fn ReadFile(arg0: HANDLE, arg1: LPVOID, arg2: DWORD, arg3: *mut DWORD, arg4: *mut OVERLAPPED) -> WIN_BOOL;
    pub fn RegisterEventSourceA(arg0: LPCSTR, arg1: LPCSTR) -> HANDLE;
    pub fn RegisterEventSourceW(arg0: LPCWSTR, arg1: LPCWSTR) -> HANDLE;
    pub fn ReleaseMutex(arg0: HANDLE) -> WIN_BOOL;
    pub fn ReleaseSemaphore(arg0: HANDLE, arg1: LONG, arg2: *mut LONG) -> WIN_BOOL;
    pub fn ReportEventA(arg0: HANDLE, arg1: WORD, arg2: WORD, arg3: DWORD, arg4: PSID, arg5: WORD, arg6: DWORD, arg7: *mut LPCSTR, arg8: LPVOID) -> WIN_BOOL;
    pub fn ReportEventW(arg0: HANDLE, arg1: WORD, arg2: WORD, arg3: DWORD, arg4: PSID, arg5: WORD, arg6: DWORD, arg7: *mut LPCWSTR, arg8: LPVOID) -> WIN_BOOL;
    pub fn ResetEvent(arg0: HANDLE) -> WIN_BOOL;
    pub fn ResumeThread(arg0: HANDLE) -> DWORD;
    pub fn RevertToSelf() -> WIN_BOOL;
    pub fn SearchPathA(arg0: LPCSTR, arg1: LPCSTR, arg2: LPCSTR, arg3: DWORD, arg4: LPSTR, arg5: *mut LPSTR) -> DWORD;
    pub fn SearchPathW(arg0: LPCWSTR, arg1: LPCWSTR, arg2: LPCWSTR, arg3: DWORD, arg4: LPWSTR, arg5: *mut LPWSTR) -> DWORD;
    pub fn SetCommMask(arg0: INT, arg1: DWORD) -> WIN_BOOL;
    pub fn SetComputerNameA(arg0: LPCSTR) -> WIN_BOOL;
    pub fn SetComputerNameW(arg0: LPCWSTR) -> WIN_BOOL;
    pub fn SetConsoleCursorPosition(arg0: HANDLE, arg1: COORD) -> WIN_BOOL;
    pub fn SetConsoleMode(arg0: HANDLE, arg1: DWORD) -> WIN_BOOL;
    pub fn SetConsoleTitleA(arg0: LPCSTR) -> WIN_BOOL;
    pub fn SetConsoleTitleW(arg0: LPCWSTR) -> WIN_BOOL;
    pub fn SetEndOfFile(arg0: HANDLE) -> WIN_BOOL;
    pub fn SetEnvironmentVariableA(arg0: LPCSTR, arg1: LPCSTR) -> WIN_BOOL;
    pub fn SetEnvironmentVariableW(arg0: LPCWSTR, arg1: LPCWSTR) -> WIN_BOOL;
    pub fn SetEvent(arg0: HANDLE) -> WIN_BOOL;
    pub fn SetFileApisToANSI();
    pub fn SetFileApisToOEM();
    pub fn SetFilePointer(arg0: HANDLE, arg1: LONG, arg2: *mut LONG, arg3: DWORD) -> DWORD;
    pub fn SetFileSecurityA(arg0: LPCSTR, arg1: SECURITY_INFORMATION, arg2: *mut SECURITY_DESCRIPTOR) -> WIN_BOOL;
    pub fn SetFileSecurityW(arg0: LPCWSTR, arg1: SECURITY_INFORMATION, arg2: *mut SECURITY_DESCRIPTOR) -> WIN_BOOL;
    pub fn SetFileTime(arg0: HANDLE, arg1: *const FILETIME, arg2: *const FILETIME, arg3: *const FILETIME) -> WIN_BOOL;
    pub fn SetHandleInformation(arg0: HANDLE, arg1: DWORD, arg2: DWORD) -> WIN_BOOL;
    pub fn SetPriorityClass(arg0: HANDLE, arg1: DWORD) -> WIN_BOOL;
    pub fn SetLocalTime(arg0: *const SYSTEMTIME) -> WIN_BOOL;
    pub fn SetSecurityDescriptorDacl(arg0: *mut SECURITY_DESCRIPTOR, arg1: WIN_BOOL, arg2: PACL, arg3: WIN_BOOL) -> WIN_BOOL;
    pub fn SetSecurityDescriptorGroup(arg0: *mut SECURITY_DESCRIPTOR, arg1: PSID, arg2: WIN_BOOL) -> WIN_BOOL;
    pub fn SetSecurityDescriptorOwner(arg0: *mut SECURITY_DESCRIPTOR, arg1: PSID, arg2: WIN_BOOL) -> WIN_BOOL;
    pub fn SetSecurityDescriptorSacl(arg0: *mut SECURITY_DESCRIPTOR, arg1: WIN_BOOL, arg2: PACL, arg3: WIN_BOOL) -> WIN_BOOL;
    pub fn SetStdHandle(arg0: DWORD, arg1: HANDLE) -> WIN_BOOL;
    pub fn SetSystemPowerState(arg0: WIN_BOOL, arg1: WIN_BOOL) -> WIN_BOOL;
    pub fn SetSystemTime(arg0: *const SYSTEMTIME) -> WIN_BOOL;
    pub fn SetThreadAffinityMask(arg0: HANDLE, arg1: DWORD) -> DWORD;
    pub fn SetThreadContext(arg0: HANDLE, arg1: *const CONTEXT) -> WIN_BOOL;
    pub fn SetThreadLocale(arg0: LCID) -> WIN_BOOL;
    pub fn SetThreadPriority(arg0: HANDLE, arg1: INT) -> WIN_BOOL;
    pub fn SetTimeZoneInformation(arg0: *mut TIME_ZONE_INFORMATION) -> WIN_BOOL;
    pub fn SetWaitableTimer(arg0: HANDLE, arg1: *const LARGE_INTEGER, arg2: LONG, arg3: PTIMERAPCROUTINE, arg4: LPVOID, arg5: WIN_BOOL) -> WIN_BOOL;
    pub fn Sleep(arg0: DWORD);
    pub fn SleepEx(arg0: DWORD, arg1: WIN_BOOL) -> DWORD;
    pub fn SuspendThread(arg0: HANDLE) -> DWORD;
    pub fn SystemTimeToFileTime(arg0: *const SYSTEMTIME, arg1: *mut FILETIME) -> WIN_BOOL;
    pub fn TlsAlloc() -> DWORD;
    pub fn TlsFree(arg0: DWORD) -> WIN_BOOL;
    pub fn TlsGetValue(arg0: DWORD) -> LPVOID;
    pub fn TlsSetValue(arg0: DWORD, arg1: LPVOID) -> WIN_BOOL;
    pub fn UnMapLS(arg0: SEGPTR);
    pub fn UnlockFile(arg0: HANDLE, arg1: DWORD, arg2: DWORD, arg3: DWORD, arg4: DWORD) -> WIN_BOOL;
    pub fn UnmapViewOfFile(arg0: LPVOID) -> WIN_BOOL;
    pub fn VirtualAlloc(arg0: LPVOID, arg1: DWORD, arg2: DWORD, arg3: DWORD) -> LPVOID;
    pub fn VirtualFree(arg0: LPVOID, arg1: SIZE_T, arg2: DWORD) -> WIN_BOOL;
    pub fn VirtualLock(arg0: LPVOID, arg1: DWORD) -> WIN_BOOL;
    pub fn VirtualProtect(arg0: LPVOID, arg1: DWORD, arg2: DWORD, arg3: *mut DWORD) -> WIN_BOOL;
    pub fn VirtualProtectEx(arg0: HANDLE, arg1: LPVOID, arg2: DWORD, arg3: DWORD, arg4: *mut DWORD) -> WIN_BOOL;
    pub fn VirtualQuery(arg0: *const c_void, arg1: *mut MEMORY_BASIC_INFORMATION, arg2: DWORD) -> DWORD;
    pub fn VirtualQueryEx(arg0: HANDLE, arg1: *const c_void, arg2: *mut MEMORY_BASIC_INFORMATION, arg3: DWORD) -> DWORD;
    pub fn VirtualUnlock(arg0: LPVOID, arg1: DWORD) -> WIN_BOOL;
    pub fn WaitCommEvent(arg0: HANDLE, arg1: *mut DWORD, arg2: *mut OVERLAPPED) -> WIN_BOOL;
    pub fn WaitForDebugEvent(arg0: *mut DEBUG_EVENT, arg1: DWORD) -> WIN_BOOL;
    pub fn WaitForMultipleObjects(arg0: DWORD, arg1: *const HANDLE, arg2: WIN_BOOL, arg3: DWORD) -> DWORD;
    pub fn WaitForMultipleObjectsEx(arg0: DWORD, arg1: *const HANDLE, arg2: WIN_BOOL, arg3: DWORD, arg4: WIN_BOOL) -> DWORD;
    pub fn WaitForSingleObject(arg0: HANDLE, arg1: DWORD) -> DWORD;
    pub fn WaitForSingleObjectEx(arg0: HANDLE, arg1: DWORD, arg2: WIN_BOOL) -> DWORD;
    pub fn WriteConsoleA(arg0: HANDLE, arg1: *const c_void, arg2: DWORD, arg3: *mut DWORD, arg4: LPVOID) -> WIN_BOOL;
    pub fn WriteConsoleW(arg0: HANDLE, arg1: *const c_void, arg2: DWORD, arg3: *mut DWORD, arg4: LPVOID) -> WIN_BOOL;
    pub fn WriteFile(arg0: HANDLE, arg1: *const c_void, arg2: DWORD, arg3: *mut DWORD, arg4: *mut OVERLAPPED) -> WIN_BOOL;
    pub fn GetSystemDefaultLangID() -> LANGID;
    pub fn GetSystemDefaultLCID() -> LCID;
    pub fn GetUserDefaultLangID() -> LANGID;
    pub fn GetUserDefaultLCID() -> LCID;
    pub fn AddAtomA(arg0: LPCSTR) -> ATOM;
    pub fn AddAtomW(arg0: LPCWSTR) -> ATOM;
    pub fn CompareStringA(arg0: DWORD, arg1: DWORD, arg2: LPCSTR, arg3: DWORD, arg4: LPCSTR, arg5: DWORD) -> UINT;
    pub fn CompareStringW(arg0: DWORD, arg1: DWORD, arg2: LPCWSTR, arg3: DWORD, arg4: LPCWSTR, arg5: DWORD) -> UINT;
    pub fn CreateDirectoryA(arg0: LPCSTR, arg1: *mut SECURITY_ATTRIBUTES) -> WIN_BOOL;
    pub fn CreateDirectoryW(arg0: LPCWSTR, arg1: *mut SECURITY_ATTRIBUTES) -> WIN_BOOL;
    pub fn CreateDirectoryExA(arg0: LPCSTR, arg1: LPCSTR, arg2: *mut SECURITY_ATTRIBUTES) -> WIN_BOOL;
    pub fn CreateDirectoryExW(arg0: LPCWSTR, arg1: LPCWSTR, arg2: *mut SECURITY_ATTRIBUTES) -> WIN_BOOL;
    pub fn DefineDosDeviceA(arg0: DWORD, arg1: LPCSTR, arg2: LPCSTR) -> WIN_BOOL;
    pub fn DeleteAtom(arg0: ATOM) -> ATOM;
    pub fn DeleteFileA(arg0: LPCSTR) -> WIN_BOOL;
    pub fn DeleteFileW(arg0: LPCWSTR) -> WIN_BOOL;
    pub fn FatalAppExitA(arg0: UINT, arg1: LPCSTR);
    pub fn FatalAppExitW(arg0: UINT, arg1: LPCWSTR);
    pub fn FindAtomA(arg0: LPCSTR) -> ATOM;
    pub fn FindAtomW(arg0: LPCWSTR) -> ATOM;
    pub fn FindClose(arg0: HANDLE) -> WIN_BOOL;
    pub fn FindFirstFile16(arg0: LPCSTR, arg1: *mut WIN32_FIND_DATAA) -> HANDLE16;
    pub fn FindFirstFileA(arg0: LPCSTR, arg1: *mut WIN32_FIND_DATAA) -> HANDLE;
    pub fn FindFirstFileW(arg0: LPCWSTR, arg1: *mut WIN32_FIND_DATAW) -> HANDLE;
    pub fn FindNextFile16(arg0: HANDLE16, arg1: *mut WIN32_FIND_DATAA) -> WIN_BOOL16;
    pub fn FindNextFileA(arg0: HANDLE, arg1: *mut WIN32_FIND_DATAA) -> WIN_BOOL;
    pub fn FindNextFileW(arg0: HANDLE, arg1: *mut WIN32_FIND_DATAW) -> WIN_BOOL;
    pub fn FindResourceA(arg0: HMODULE, arg1: LPCSTR, arg2: LPCSTR) -> HRSRC;
    pub fn FindResourceW(arg0: HMODULE, arg1: LPCWSTR, arg2: LPCWSTR) -> HRSRC;
    pub fn FreeLibrary16(arg0: HINSTANCE16);
    pub fn FreeLibrary(arg0: HMODULE) -> WIN_BOOL;
    pub fn FreeResource(arg0: HGLOBAL) -> WIN_BOOL;
    pub fn GetAtomNameA(arg0: ATOM, arg1: LPSTR, arg2: INT) -> UINT;
    pub fn GetAtomNameW(arg0: ATOM, arg1: LPWSTR, arg2: INT) -> UINT;
    pub fn GetCurrentDirectoryA(arg0: UINT, arg1: LPSTR) -> UINT;
    pub fn GetCurrentDirectoryW(arg0: UINT, arg1: LPWSTR) -> UINT;
    pub fn GetDiskFreeSpaceA(arg0: LPCSTR, arg1: *mut DWORD, arg2: *mut DWORD, arg3: *mut DWORD, arg4: *mut DWORD) -> WIN_BOOL;
    pub fn GetDiskFreeSpaceW(arg0: LPCWSTR, arg1: *mut DWORD, arg2: *mut DWORD, arg3: *mut DWORD, arg4: *mut DWORD) -> WIN_BOOL;
    pub fn GetDiskFreeSpaceExA(arg0: LPCSTR, arg1: *mut ULARGE_INTEGER, arg2: *mut ULARGE_INTEGER, arg3: *mut ULARGE_INTEGER) -> WIN_BOOL;
    pub fn GetDiskFreeSpaceExW(arg0: LPCWSTR, arg1: *mut ULARGE_INTEGER, arg2: *mut ULARGE_INTEGER, arg3: *mut ULARGE_INTEGER) -> WIN_BOOL;
    pub fn GetDriveTypeA(arg0: LPCSTR) -> UINT;
    pub fn GetDriveTypeW(arg0: LPCWSTR) -> UINT;
    pub fn GetFileAttributesA(arg0: LPCSTR) -> DWORD;
    pub fn GetFileAttributesW(arg0: LPCWSTR) -> DWORD;
    pub fn GetLogicalDriveStringsA(arg0: UINT, arg1: LPSTR) -> UINT;
    pub fn GetLogicalDriveStringsW(arg0: UINT, arg1: LPWSTR) -> UINT;
    pub fn GetLocaleInfoA(arg0: LCID, arg1: LCTYPE, arg2: LPSTR, arg3: INT) -> INT;
    pub fn GetLocaleInfoW(arg0: LCID, arg1: LCTYPE, arg2: LPWSTR, arg3: INT) -> INT;
    pub fn GetModuleFileNameA(arg0: HMODULE, arg1: LPSTR, arg2: DWORD) -> DWORD;
    pub fn GetModuleFileNameW(arg0: HMODULE, arg1: LPWSTR, arg2: DWORD) -> DWORD;
    pub fn GetModuleHandleA(arg0: LPCSTR) -> HMODULE;
    pub fn GetModuleHandleW(arg0: LPCWSTR) -> HMODULE;
    pub fn GetOverlappedResult(arg0: HANDLE, arg1: *mut OVERLAPPED, arg2: *mut DWORD, arg3: WIN_BOOL) -> WIN_BOOL;
    pub fn GetPrivateProfileIntA(arg0: LPCSTR, arg1: LPCSTR, arg2: INT, arg3: LPCSTR) -> UINT;
    pub fn GetPrivateProfileIntW(arg0: LPCWSTR, arg1: LPCWSTR, arg2: INT, arg3: LPCWSTR) -> UINT;
    pub fn GetPrivateProfileSectionA(arg0: LPCSTR, arg1: LPSTR, arg2: DWORD, arg3: LPCSTR) -> INT;
    pub fn GetPrivateProfileSectionW(arg0: LPCWSTR, arg1: LPWSTR, arg2: DWORD, arg3: LPCWSTR) -> INT;
    pub fn GetPrivateProfileSectionNamesA(arg0: LPSTR, arg1: DWORD, arg2: LPCSTR) -> DWORD;
    pub fn GetPrivateProfileSectionNamesW(arg0: LPWSTR, arg1: DWORD, arg2: LPCWSTR) -> DWORD;
    pub fn GetPrivateProfileStringA(arg0: LPCSTR, arg1: LPCSTR, arg2: LPCSTR, arg3: LPSTR, arg4: UINT, arg5: LPCSTR) -> INT;
    pub fn GetPrivateProfileStringW(arg0: LPCWSTR, arg1: LPCWSTR, arg2: LPCWSTR, arg3: LPWSTR, arg4: UINT, arg5: LPCWSTR) -> INT;
    pub fn GetPrivateProfileStructA(arg0: LPCSTR, arg1: LPCSTR, arg2: LPVOID, arg3: UINT, arg4: LPCSTR) -> WIN_BOOL;
    pub fn GetPrivateProfileStructW(arg0: LPCWSTR, arg1: LPCWSTR, arg2: LPVOID, arg3: UINT, arg4: LPCWSTR) -> WIN_BOOL;
    pub fn GetProcAddress(arg0: HMODULE, arg1: LPCSTR) -> FARPROC;
    pub fn GetProfileIntA(arg0: LPCSTR, arg1: LPCSTR, arg2: INT) -> UINT;
    pub fn GetProfileIntW(arg0: LPCWSTR, arg1: LPCWSTR, arg2: INT) -> UINT;
    pub fn GetProfileSectionA(arg0: LPCSTR, arg1: LPSTR, arg2: DWORD) -> INT;
    pub fn GetProfileSectionW(arg0: LPCWSTR, arg1: LPWSTR, arg2: DWORD) -> INT;
    pub fn GetProfileStringA(arg0: LPCSTR, arg1: LPCSTR, arg2: LPCSTR, arg3: LPSTR, arg4: UINT) -> INT;
    pub fn GetProfileStringW(arg0: LPCWSTR, arg1: LPCWSTR, arg2: LPCWSTR, arg3: LPWSTR, arg4: UINT) -> INT;
    pub fn GetStartupInfoA(arg0: *mut STARTUPINFOA);
    pub fn GetStartupInfoW(arg0: *mut STARTUPINFOW);
    pub fn GetStringTypeA(arg0: LCID, arg1: DWORD, arg2: LPCSTR, arg3: INT, arg4: *mut WORD) -> WIN_BOOL;
    pub fn GetStringTypeW(arg0: DWORD, arg1: LPCWSTR, arg2: INT, arg3: *mut WORD) -> WIN_BOOL;
    pub fn GetSystemDirectoryA(arg0: LPSTR, arg1: UINT) -> UINT;
    pub fn GetSystemDirectoryW(arg0: LPWSTR, arg1: UINT) -> UINT;
    pub fn GetTempFileNameA(arg0: LPCSTR, arg1: LPCSTR, arg2: UINT, arg3: LPSTR) -> UINT;
    pub fn GetTempFileNameW(arg0: LPCWSTR, arg1: LPCWSTR, arg2: UINT, arg3: LPWSTR) -> UINT;
    pub fn GetTempPathA(arg0: UINT, arg1: LPSTR) -> UINT;
    pub fn GetTempPathW(arg0: UINT, arg1: LPWSTR) -> UINT;
    pub fn GetVersion() -> LONG;
    pub fn GetExitCodeProcess(arg0: HANDLE, arg1: *mut DWORD) -> WIN_BOOL;
    pub fn GetVolumeInformationA(arg0: LPCSTR, arg1: LPSTR, arg2: DWORD, arg3: *mut DWORD, arg4: *mut DWORD, arg5: *mut DWORD, arg6: LPSTR, arg7: DWORD) -> WIN_BOOL;
    pub fn GetVolumeInformationW(arg0: LPCWSTR, arg1: LPWSTR, arg2: DWORD, arg3: *mut DWORD, arg4: *mut DWORD, arg5: *mut DWORD, arg6: LPWSTR, arg7: DWORD) -> WIN_BOOL;
    pub fn GetWindowsDirectoryA(arg0: LPSTR, arg1: UINT) -> UINT;
    pub fn GetWindowsDirectoryW(arg0: LPWSTR, arg1: UINT) -> UINT;
    pub fn GlobalAlloc16(arg0: UINT16, arg1: DWORD) -> HGLOBAL16;
    pub fn GlobalAlloc(arg0: UINT, arg1: DWORD) -> HGLOBAL;
    pub fn GlobalCompact(arg0: DWORD) -> DWORD;
    pub fn GlobalFlags(arg0: HGLOBAL) -> UINT;
    pub fn GlobalFree16(arg0: HGLOBAL16) -> HGLOBAL16;
    pub fn GlobalFree(arg0: HGLOBAL) -> HGLOBAL;
    pub fn GlobalHandle(arg0: *const c_void) -> HGLOBAL;
    pub fn GlobalFix16(arg0: HGLOBAL16) -> WORD;
    pub fn GlobalFix(arg0: HGLOBAL);
    pub fn GlobalLock16(arg0: HGLOBAL16) -> LPVOID;
    pub fn GlobalLock(arg0: HGLOBAL) -> LPVOID;
    pub fn GlobalReAlloc(arg0: HGLOBAL, arg1: DWORD, arg2: UINT) -> HGLOBAL;
    pub fn GlobalSize16(arg0: HGLOBAL16) -> DWORD;
    pub fn GlobalSize(arg0: HGLOBAL) -> DWORD;
    pub fn GlobalUnfix16(arg0: HGLOBAL16);
    pub fn GlobalUnfix(arg0: HGLOBAL);
    pub fn GlobalUnlock16(arg0: HGLOBAL16) -> WIN_BOOL16;
    pub fn GlobalUnlock(arg0: HGLOBAL) -> WIN_BOOL;
    pub fn GlobalUnWire16(arg0: HGLOBAL16) -> WIN_BOOL16;
    pub fn GlobalUnWire(arg0: HGLOBAL) -> WIN_BOOL;
    pub fn GlobalWire16(arg0: HGLOBAL16) -> SEGPTR;
    pub fn GlobalWire(arg0: HGLOBAL) -> LPVOID;
    pub fn InitAtomTable(arg0: DWORD) -> WIN_BOOL;
    pub fn IsBadCodePtr(arg0: FARPROC) -> WIN_BOOL;
    pub fn IsBadHugeReadPtr(arg0: *const c_void, arg1: UINT) -> WIN_BOOL;
    pub fn IsBadHugeWritePtr(arg0: LPVOID, arg1: UINT) -> WIN_BOOL;
    pub fn IsBadReadPtr(arg0: *const c_void, arg1: UINT) -> WIN_BOOL;
    pub fn IsBadStringPtrA(arg0: LPCSTR, arg1: UINT) -> WIN_BOOL;
    pub fn IsBadStringPtrW(arg0: LPCWSTR, arg1: UINT) -> WIN_BOOL;
    pub fn IsBadWritePtr(arg0: LPVOID, arg1: UINT) -> WIN_BOOL;
    pub fn IsDBCSLeadByte(arg0: BYTE) -> WIN_BOOL;
    pub fn IsDebuggerPresent() -> WIN_BOOL;
    pub fn LoadLibrary16(arg0: LPCSTR) -> HINSTANCE16;
    pub fn LoadLibraryA(arg0: LPCSTR) -> HMODULE;
    pub fn LoadLibraryW(arg0: LPCWSTR) -> HMODULE;
    pub fn LoadLibraryExA(arg0: LPCSTR, arg1: HANDLE, arg2: DWORD) -> HMODULE;
    pub fn LoadLibraryExW(arg0: LPCWSTR, arg1: HANDLE, arg2: DWORD) -> HMODULE;
    pub fn LoadModule16(arg0: LPCSTR, arg1: LPVOID) -> HINSTANCE16;
    pub fn LoadModule(arg0: LPCSTR, arg1: LPVOID) -> HINSTANCE;
    pub fn LoadResource(arg0: HMODULE, arg1: HRSRC) -> HGLOBAL;
    pub fn LocalAlloc(arg0: UINT, arg1: DWORD) -> HLOCAL;
    pub fn LocalCompact(arg0: UINT) -> UINT;
    pub fn LocalFlags(arg0: HLOCAL) -> UINT;
    pub fn LocalFree(arg0: HLOCAL) -> HLOCAL;
    pub fn LocalHandle(arg0: *const c_void) -> HLOCAL;
    pub fn LocalLock(arg0: HLOCAL) -> LPVOID;
    pub fn LocalReAlloc(arg0: HLOCAL, arg1: DWORD, arg2: UINT) -> HLOCAL;
    pub fn LocalShrink(arg0: HGLOBAL, arg1: UINT) -> UINT;
    pub fn LocalSize(arg0: HLOCAL) -> UINT;
    pub fn LocalUnlock(arg0: HLOCAL) -> WIN_BOOL;
    pub fn LockResource(arg0: HGLOBAL) -> LPVOID;
    pub fn OpenFile16(arg0: LPCSTR, arg1: *mut OFSTRUCT, arg2: UINT16) -> HFILE16;
    pub fn OpenFile(arg0: LPCSTR, arg1: *mut OFSTRUCT, arg2: UINT) -> HFILE;
    pub fn OutputDebugStringA(arg0: LPCSTR);
    pub fn OutputDebugStringW(arg0: LPCWSTR);
    pub fn ReadProcessMemory(arg0: HANDLE, arg1: *const c_void, arg2: LPVOID, arg3: DWORD, arg4: *mut DWORD) -> WIN_BOOL;
    pub fn RemoveDirectoryA(arg0: LPCSTR) -> WIN_BOOL;
    pub fn RemoveDirectoryW(arg0: LPCWSTR) -> WIN_BOOL;
    pub fn SetCurrentDirectoryA(arg0: LPCSTR) -> WIN_BOOL;
    pub fn SetCurrentDirectoryW(arg0: LPCWSTR) -> WIN_BOOL;
    pub fn SetErrorMode(arg0: UINT) -> UINT;
    pub fn SetFileAttributesA(arg0: LPCSTR, arg1: DWORD) -> WIN_BOOL;
    pub fn SetFileAttributesW(arg0: LPCWSTR, arg1: DWORD) -> WIN_BOOL;
    pub fn SetHandleCount(arg0: UINT) -> UINT;
    pub fn SetVolumeLabelA(arg0: LPCSTR, arg1: LPCSTR) -> WIN_BOOL;
    pub fn SetVolumeLabelW(arg0: LPCWSTR, arg1: LPCWSTR) -> WIN_BOOL;
    pub fn SizeofResource(arg0: HMODULE, arg1: HRSRC) -> DWORD;
    pub fn WritePrivateProfileSectionA(arg0: LPCSTR, arg1: LPCSTR, arg2: LPCSTR) -> WIN_BOOL;
    pub fn WritePrivateProfileSectionW(arg0: LPCWSTR, arg1: LPCWSTR, arg2: LPCWSTR) -> WIN_BOOL;
    pub fn WritePrivateProfileStringA(arg0: LPCSTR, arg1: LPCSTR, arg2: LPCSTR, arg3: LPCSTR) -> WIN_BOOL;
    pub fn WritePrivateProfileStringW(arg0: LPCWSTR, arg1: LPCWSTR, arg2: LPCWSTR, arg3: LPCWSTR) -> WIN_BOOL;
    pub fn WriteProfileSectionA(arg0: LPCSTR, arg1: LPCSTR) -> WIN_BOOL;
    pub fn WriteProfileSectionW(arg0: LPCWSTR, arg1: LPCWSTR) -> WIN_BOOL;
    pub fn WritePrivateProfileStructA(arg0: LPCSTR, arg1: LPCSTR, arg2: LPVOID, arg3: UINT, arg4: LPCSTR) -> WIN_BOOL;
    pub fn WritePrivateProfileStructW(arg0: LPCWSTR, arg1: LPCWSTR, arg2: LPVOID, arg3: UINT, arg4: LPCWSTR) -> WIN_BOOL;
    pub fn WriteProcessMemory(arg0: HANDLE, arg1: LPVOID, arg2: LPVOID, arg3: DWORD, arg4: *mut DWORD) -> WIN_BOOL;
    pub fn WriteProfileStringA(arg0: LPCSTR, arg1: LPCSTR, arg2: LPCSTR) -> WIN_BOOL;
    pub fn WriteProfileStringW(arg0: LPCWSTR, arg1: LPCWSTR, arg2: LPCWSTR) -> WIN_BOOL;
    pub fn lstrcatA(arg0: LPSTR, arg1: LPCSTR) -> LPSTR;
    pub fn lstrcatW(arg0: LPWSTR, arg1: LPCWSTR) -> LPWSTR;
    pub fn lstrcpyA(arg0: LPSTR, arg1: LPCSTR) -> LPSTR;
    pub fn lstrcpyW(arg0: LPWSTR, arg1: LPCWSTR) -> LPWSTR;
    pub fn lstrcpynA(arg0: LPSTR, arg1: LPCSTR, arg2: INT) -> LPSTR;
    pub fn lstrcpynW(arg0: LPWSTR, arg1: LPCWSTR, arg2: INT) -> LPWSTR;
    pub fn lstrlenA(arg0: LPCSTR) -> INT;
    pub fn lstrlenW(arg0: LPCWSTR) -> INT;
    pub fn WinExec(arg0: LPCSTR, arg1: UINT) -> HINSTANCE;
    pub fn _hread(arg0: HFILE, arg1: LPVOID, arg2: LONG) -> LONG;
    pub fn _hwrite(arg0: HFILE, arg1: LPCSTR, arg2: LONG) -> LONG;
    pub fn _lcreat(arg0: LPCSTR, arg1: INT) -> HFILE;
    pub fn _lclose(arg0: HFILE) -> HFILE;
    pub fn _llseek(arg0: HFILE, arg1: LONG, arg2: INT) -> LONG;
    pub fn _lopen(arg0: LPCSTR, arg1: INT) -> HFILE;
    pub fn _lread(arg0: HFILE, arg1: LPVOID, arg2: UINT) -> UINT;
    pub fn _lwrite(arg0: HFILE, arg1: LPCSTR, arg2: UINT) -> UINT;
    pub fn WIN16_GlobalLock16(arg0: HGLOBAL16) -> SEGPTR;
    pub fn lstrcmpA(arg0: LPCSTR, arg1: LPCSTR) -> INT;
    pub fn lstrcmpW(arg0: LPCWSTR, arg1: LPCWSTR) -> INT;
    pub fn lstrcmpiA(arg0: LPCSTR, arg1: LPCSTR) -> INT;
    pub fn lstrcmpiW(arg0: LPCWSTR, arg1: LPCWSTR) -> INT;
    pub fn GetCurrentProcessId() -> DWORD;
    pub fn GetCurrentThreadId() -> DWORD;
    pub fn GetLastError() -> DWORD;
    pub fn GetProcessHeap() -> HANDLE;
    pub fn InterlockedCompareExchange(arg0: *mut PVOID, arg1: PVOID, arg2: PVOID) -> PVOID;
    pub fn InterlockedDecrement(arg0: *mut LONG) -> LONG;
    pub fn InterlockedExchange(arg0: *mut LONG, arg1: LONG) -> LONG;
    pub fn InterlockedExchangeAdd(arg0: *mut LONG, arg1: LONG) -> LONG;
    pub fn InterlockedIncrement(arg0: *mut LONG) -> LONG;
    pub fn SetLastError(arg0: DWORD);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sizes_packed_core() {
        assert_eq!(std::mem::size_of::<COORD>(), 4);
        assert_eq!(std::mem::size_of::<FILETIME>(), 8);
        assert_eq!(std::mem::size_of::<SYSTEMTIME>(), 16);
        assert_eq!(std::mem::size_of::<OFSTRUCT>(), 136);
        assert_eq!(std::mem::size_of::<DCB>(), 26);
        assert_eq!(std::mem::size_of::<COMMTIMEOUTS>(), 20);
        assert_eq!(std::mem::size_of::<MEMORYSTATUS>(), 32);
        assert_eq!(std::mem::size_of::<LDT_ENTRY>(), 8);
    }
    #[test]
    fn constants_spotcheck() {
        assert_eq!(WEP_FREE_DLL, 0);
        assert_eq!(OF_READWRITE, 0x0002);
        assert_eq!(SEM_FAILCRITICALERRORS, 0x0001);
        assert_eq!(COPY_FILE_RESTARTABLE, 0x00000002);
        assert_eq!(DRIVE_FIXED, 3);
        assert_eq!(PROCESS_HEAP_REGION, 0x0001);
        assert_eq!(TLS_OUT_OF_INDEXES, 0xFFFFFFFFu32);
        assert_eq!(INFINITE, 0xFFFFFFFFu32);
        assert_eq!(WAIT_OBJECT_0, 0);
        assert_eq!(WAIT_ABANDONED, STATUS_ABANDONED_WAIT_0);
        assert_eq!(EXCEPTION_ACCESS_VIOLATION, 0xC0000005u32);
        assert_eq!(THREAD_PRIORITY_NORMAL, 0);
        assert_eq!(FILE_FLAG_BACKUP_SEMANTICS, 0x02000000u32);
        assert_eq!(GetFileExInfoStandard, 0);
    }
    #[test]
    fn crit_section_init() {
        let cs = CRITICAL_SECTION_INIT;
        let lock = unsafe { std::ptr::addr_of!(cs.LockCount).read_unaligned() };
        let rec = unsafe { std::ptr::addr_of!(cs.RecursionCount).read_unaligned() };
        assert_eq!(lock, -1);
        assert_eq!(rec, 0);
    }
    #[test]
    fn dcb_bitfields() {
        let mut d = DCB::default();
        d._bitfields = 0b1 | (2 << 12) | (0x1FFFF << 15);
        assert_eq!(d.fBinary(), 1);
        assert_eq!(d.fRtsControl(), 2);
        assert_eq!(d.fDummy2(), 0x1FFFF);
    }
    #[test]
    fn makeintresource() {
        assert_eq!(MAKEINTRESOURCEA(1) as usize, 1);
        assert_eq!(RT_CURSORA as usize, 1);
        assert_eq!(RT_GROUP_ICONW as usize, 14);
    }
}
