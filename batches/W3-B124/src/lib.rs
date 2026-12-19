//! Порт `xash3d/loader/wine/winnt.h` (2663 строки) — Win32 NT-определения Wine/MPlayer.
//!
//! Портированы все typedef / const (`#define`) / struct / union / enum из файла.
//! Имена сохранены 1:1 с C (отсюда allow ниже); C-макросы-функции —
//! `const fn` / `unsafe fn` с теми же именами там, где это возможно в Rust.
//!
//! Важные решения (см. также SUMMARY.md):
//! - **LP64-ветка** (как просил оркестратор): базовые типы из `windef.h`
//!   объявлены локально с меткой `DEDUP(windef.h)` и C-ширинами LP64:
//!   `DWORD`/`ULONG` = `c_ulong`, `LONG` = `c_long` (8 байт на x86_64 Linux),
//!   `HANDLE` = не-STRICT ветка = `UINT`. Это буквальный `windef.h` этого дерева;
//!   для PE-структур (`IMAGE_*`) канонический Win32-вариант был бы `u32`/`i32` —
//!   вопрос центральной склейки (NEEDS-1 в SUMMARY.md).
//! - **CONTEXT**: в C `CONTEXT` переопределяется для каждой архитектуры
//!   (x86 строка 223, Alpha 237, MIPS 334, PPC 429, SPARC 570, fallback `void`
//!   строка 624). Здесь основная ветка — x86 (`pub type CONTEXT = CONTEXT86`,
//!   как при `ARCH_X86_32`), остальные — `CONTEXT_ALPHA` / `CONTEXT_MIPS` /
//!   `CONTEXT_PPC` / `CONTEXT_SPARC`; константы `CONTEXT_CONTROL` и т.п. для
//!   не-x86 веток получили префиксы `CONTEXT_<ARCH>_*`, значения не потеряны.
//! - **TCHAR**: без `UNICODE` — основная; UNICODE-ветка — суффикс `_UNICODE`.
//! - **Pack**: `pshpack1.h`/`pshpack2.h` в этом дереве для GCC — закомментированные
//!   `//#pragma pack(...)`, т.е. естественное выравнивание; все структуры —
//!   `#[repr(C)]` без `packed` (union — `#[repr(C)] pub union`).
//! - **Битфилды** (32-битные `unsigned`): свёрнуты в одно поле `_bitfieldN: u32`
//!   с методами-аксессорами под именами полей (см. `FPO_DATA`,
//!   `IMAGE_RESOURCE_DIRECTORY_ENTRY_u1_s` / `_u2_s`).
//! - Анонимные вложенные struct/union получили сгенерированные имена по пути
//!   поля: `IMAGE_SYMBOL_N`, `IMAGE_SECTION_HEADER_Misc`, `LARGE_INTEGER_DUMMYSTRUCTNAME` и т.п.

#![allow(non_camel_case_types, non_snake_case, non_upper_case_globals, unused_parens)]


// === DEDUP(windef.h) ============================================================
// Базовые типы приходят из включённого `windef.h` (строка 10 оригинала).
// Локальные копии с меткой DEDUP — при центральной сборке заменить на типы
// windef-порта. LP64-ветка: `long`/`unsigned long` = `c_long`/`c_ulong`
// (8 байт на x86_64 Linux), как в C-сборке этого дерева.
// dedup: `typedef void VOID;` (windef.h:131)
/// DEDUP(windef.h) C `typedef void VOID;`
pub type VOID = core::ffi::c_void;
/// DEDUP(windef.h) C `typedef int INT;` (windef.h:132)
pub type INT = core::ffi::c_int;
/// DEDUP(windef.h) C `typedef unsigned int UINT;` (windef.h:133)
pub type UINT = core::ffi::c_uint;
/// DEDUP(windef.h) C `typedef unsigned short WORD;` (windef.h:134)
pub type WORD = core::ffi::c_ushort;
/// DEDUP(windef.h) C `typedef unsigned long DWORD;` — LP64: `c_ulong`, 8 байт (windef.h:135)
pub type DWORD = core::ffi::c_ulong;
/// DEDUP(windef.h) C `typedef unsigned long ULONG;` — LP64: `c_ulong` (windef.h:136)
pub type ULONG = core::ffi::c_ulong;
/// DEDUP(windef.h) C `typedef unsigned char BYTE;` (windef.h:137)
pub type BYTE = u8;
/// DEDUP(windef.h) C `typedef long LONG;` — LP64: `c_long`, 8 байт (windef.h:138)
pub type LONG = core::ffi::c_long;
/// DEDUP(windef.h) C `typedef short SHORT;` (windef.h:139)
pub type SHORT = core::ffi::c_short;
/// DEDUP(windef.h) C `typedef unsigned short USHORT;` (windef.h:140)
pub type USHORT = core::ffi::c_ushort;
/// DEDUP(windef.h) C `typedef char CHAR;` (windef.h:141)
pub type CHAR = core::ffi::c_char;
/// DEDUP(windef.h) C `typedef unsigned char UCHAR;` (windef.h:142)
pub type UCHAR = u8;
/// DEDUP(windef.h) C `typedef LONG SCODE;` (windef.h:144)
pub type SCODE = LONG;
/// DEDUP(windef.h) C `typedef unsigned short WCHAR;` (windef.h:147)
pub type WCHAR = core::ffi::c_ushort;
/// DEDUP(windef.h) C `typedef int WIN_BOOL;` (windef.h:148)
pub type WIN_BOOL = core::ffi::c_int;
/// DEDUP(windef.h) C `typedef double DATE;` (windef.h:149)
pub type DATE = f64;
/// DEDUP(windef.h) C `typedef double DOUBLE;` (windef.h:150)
pub type DOUBLE = f64;
/// DEDUP(windef.h) C `typedef long long LONGLONG;` (windef.h:151)
pub type LONGLONG = core::ffi::c_longlong;
/// DEDUP(windef.h) C `typedef unsigned long long ULONGLONG;` (windef.h:152)
pub type ULONGLONG = core::ffi::c_ulonglong;
/// DEDUP(windef.h) C `typedef float FLOAT;` (windef.h:183)
pub type FLOAT = f32;
/// DEDUP(windef.h) `HANDLE`: без `STRICT` — `typedef UINT HANDLE;` (windef.h:164);
/// при `STRICT` в C было бы `VOID*` — здесь взята не-STRICT ветка, как в loader-сборке.
pub type HANDLE = UINT;
/// DEDUP(windef.h) C `typedef HANDLE *LPHANDLE;` (windef.h:168)
pub type LPHANDLE = *mut HANDLE;
/// DEDUP(windef.h) C `typedef UINT WPARAM;` (windef.h:171)
pub type WPARAM = UINT;
/// DEDUP(windef.h) C `typedef LONG LPARAM;` (windef.h:172)
pub type LPARAM = LONG;
/// DEDUP(windef.h) C `typedef LONG HRESULT;` (windef.h:173)
pub type HRESULT = LONG;
/// DEDUP(windef.h) C `typedef LONG LRESULT;` (windef.h:174)
pub type LRESULT = LONG;
/// DEDUP(windef.h) C `typedef WORD ATOM;` (windef.h:175)
pub type ATOM = WORD;
/// DEDUP(windef.h) C `typedef DWORD SEGPTR;` (windef.h:224)
pub type SEGPTR = DWORD;
/// DEDUP(windef.h) C `typedef VOID *PVOID;` (windef.h:187)
pub type PVOID = *mut VOID;
/// DEDUP(windef.h) C `typedef const void *PCVOID;` (windef.h:188)
pub type PCVOID = *const VOID;
/// DEDUP(windef.h) C `typedef CHAR *PCHAR;` (windef.h:189)
pub type PCHAR = *mut CHAR;
/// DEDUP(windef.h) C `typedef UCHAR *PUCHAR;` (windef.h:190)
pub type PUCHAR = *mut UCHAR;
/// DEDUP(windef.h) C `typedef BYTE *PBYTE;` (windef.h:191)
pub type PBYTE = *mut BYTE;
/// DEDUP(windef.h) C `typedef WORD *PWORD;` (windef.h:192)
pub type PWORD = *mut WORD;
/// DEDUP(windef.h) C `typedef USHORT *PUSHORT;` (windef.h:193)
pub type PUSHORT = *mut USHORT;
/// DEDUP(windef.h) C `typedef SHORT *PSHORT;` (windef.h:194)
pub type PSHORT = *mut SHORT;
/// DEDUP(windef.h) C `typedef ULONG *PULONG;` (windef.h:195)
pub type PULONG = *mut ULONG;
/// DEDUP(windef.h) C `typedef LONG *PLONG;` (windef.h:196)
pub type PLONG = *mut LONG;
/// DEDUP(windef.h) C `typedef DWORD *PDWORD;` (windef.h:197)
pub type PDWORD = *mut DWORD;
/// DEDUP(windef.h) C `typedef CHAR *LPSTR;` (windef.h:199)
pub type LPSTR = *mut CHAR;
/// DEDUP(windef.h) C `typedef CHAR *PSTR;` (windef.h:200)
pub type PSTR = *mut CHAR;
/// DEDUP(windef.h) C `typedef const CHAR *LPCSTR;` (windef.h:201)
pub type LPCSTR = *const CHAR;
/// DEDUP(windef.h) C `typedef const CHAR *PCSTR;` (windef.h:202)
pub type PCSTR = *const CHAR;
/// DEDUP(windef.h) C `typedef WCHAR *LPWSTR;` (windef.h:203)
pub type LPWSTR = *mut WCHAR;
/// DEDUP(windef.h) C `typedef WCHAR *PWSTR;` (windef.h:204)
pub type PWSTR = *mut WCHAR;
/// DEDUP(windef.h) C `typedef const WCHAR *LPCWSTR;` (windef.h:205)
pub type LPCWSTR = *const WCHAR;
/// DEDUP(windef.h) C `typedef const WCHAR *PCWSTR;` (windef.h:206)
pub type PCWSTR = *const WCHAR;
/// DEDUP(windef.h) C `typedef BYTE *LPBYTE;` (windef.h:207)
pub type LPBYTE = *mut BYTE;
/// DEDUP(windef.h) C `typedef WORD *LPWORD;` (windef.h:208)
pub type LPWORD = *mut WORD;
/// DEDUP(windef.h) C `typedef DWORD *LPDWORD;` (windef.h:209)
pub type LPDWORD = *mut DWORD;
/// DEDUP(windef.h) C `typedef LONG *LPLONG;` (windef.h:210)
pub type LPLONG = *mut LONG;
/// DEDUP(windef.h) C `typedef VOID *LPVOID;` (windef.h:211)
pub type LPVOID = *mut VOID;
/// DEDUP(windef.h) C `typedef const VOID *LPCVOID;` (windef.h:212)
pub type LPCVOID = *const VOID;
/// DEDUP(windef.h) C `typedef INT *PINT;` (windef.h:213)
pub type PINT = *mut INT;
/// DEDUP(windef.h) C `typedef INT *LPINT;` (windef.h:214)
pub type LPINT = *mut INT;
/// DEDUP(windef.h) C `typedef UINT *PUINT;` (windef.h:215)
pub type PUINT = *mut UINT;
/// DEDUP(windef.h) C `typedef UINT *LPUINT;` (windef.h:216)
pub type LPUINT = *mut UINT;
/// DEDUP(windef.h) C `typedef FLOAT *PFLOAT;` (windef.h:217)
pub type PFLOAT = *mut FLOAT;
/// DEDUP(windef.h) C `typedef FLOAT *LPFLOAT;` (windef.h:218)
pub type LPFLOAT = *mut FLOAT;
/// DEDUP(windef.h) C `typedef WIN_BOOL *PWIN_BOOL;` (windef.h:219)
pub type PWIN_BOOL = *mut WIN_BOOL;
/// DEDUP(windef.h) C `typedef WIN_BOOL *LPWIN_BOOL;` (windef.h:220)
pub type LPWIN_BOOL = *mut WIN_BOOL;
/// DEDUP(windef.h) C `typedef LRESULT CALLBACK (*FARPROC)(void);` (windef.h:307);
/// CALLBACK = `__stdcall` в windef.h, на Linux-эмуляторе — `extern "C"`.
pub type FARPROC = extern "C" fn() -> LRESULT;

// === TCHAR (строки 84-94 оригинала, ветки UNICODE / !UNICODE) ===================
/// C (строки 90-92, ветка без `UNICODE` — основная здесь, как в loader-сборке):
/// `typedef char TCHAR, *PTCHAR; typedef LPSTR PTSTR, LPTSTR; typedef LPCSTR PCTSTR, LPCTSTR;`
pub type TCHAR = CHAR;
/// C без UNICODE (строка 90): `*PTCHAR`.
pub type PTCHAR = *mut TCHAR;
/// C без UNICODE (строка 91): `LPSTR PTSTR`.
pub type PTSTR = LPSTR;
/// C без UNICODE (строка 91): `LPTSTR`.
pub type LPTSTR = LPSTR;
/// C без UNICODE (строка 92): `LPCSTR PCTSTR`.
pub type PCTSTR = LPCSTR;
/// C без UNICODE (строка 92): `LPCTSTR`.
pub type LPCTSTR = LPCSTR;
/// C (строки 85-87, ветка `UNICODE`): `typedef WCHAR TCHAR, *PTCHAR;` — суффикс `_UNICODE` добавлен, чтобы обе ветки жили одновременно.
pub type TCHAR_UNICODE = WCHAR;
/// C UNICODE (строка 85): `*PTCHAR`.
pub type PTCHAR_UNICODE = *mut WCHAR;
/// C UNICODE (строка 86): `LPWSTR PTSTR`.
pub type PTSTR_UNICODE = LPWSTR;
/// C UNICODE (строка 86): `LPTSTR`.
pub type LPTSTR_UNICODE = LPWSTR;
/// C UNICODE (строка 87): `LPCWSTR PCTSTR`.
pub type PCTSTR_UNICODE = LPCWSTR;
/// C UNICODE (строка 87): `LPCTSTR`.
pub type LPCTSTR_UNICODE = LPCWSTR;

// === Константы из `#define` (источник winnt.h, по порядку) =========================
/// C (строка 8): `#define MPLAYER_WINNT_H` без значения (гард/маркер).
pub const MPLAYER_WINNT_H: bool = true;
/// C (строка 20): `#define DLL_PROCESS_DETACH 0`.
pub const DLL_PROCESS_DETACH: i64 = 0;
/// C (строка 21): `#define DLL_PROCESS_ATTACH 1`.
pub const DLL_PROCESS_ATTACH: i64 = 1;
/// C (строка 22): `#define DLL_THREAD_ATTACH 2`.
pub const DLL_THREAD_ATTACH: i64 = 2;
/// C (строка 23): `#define DLL_THREAD_DETACH 3`.
pub const DLL_THREAD_DETACH: i64 = 3;
/// C (строка 27): `#define PROCESSOR_ARCHITECTURE_INTEL 0`.
pub const PROCESSOR_ARCHITECTURE_INTEL: i64 = 0;
/// C (строка 28): `#define PROCESSOR_ARCHITECTURE_MIPS 1`.
pub const PROCESSOR_ARCHITECTURE_MIPS: i64 = 1;
/// C (строка 29): `#define PROCESSOR_ARCHITECTURE_ALPHA 2`.
pub const PROCESSOR_ARCHITECTURE_ALPHA: i64 = 2;
/// C (строка 30): `#define PROCESSOR_ARCHITECTURE_PPC 3`.
pub const PROCESSOR_ARCHITECTURE_PPC: i64 = 3;
/// C (строка 31): `#define PROCESSOR_ARCHITECTURE_SHX 4`.
pub const PROCESSOR_ARCHITECTURE_SHX: i64 = 4;
/// C (строка 32): `#define PROCESSOR_ARCHITECTURE_ARM 5`.
pub const PROCESSOR_ARCHITECTURE_ARM: i64 = 5;
/// C (строка 33): `#define PROCESSOR_ARCHITECTURE_UNKNOWN 0xFFFF`.
pub const PROCESSOR_ARCHITECTURE_UNKNOWN: i64 = 0xFFFF;
/// C (строка 36): `#define PROCESSOR_INTEL_386 386`.
pub const PROCESSOR_INTEL_386: i64 = 386;
/// C (строка 37): `#define PROCESSOR_INTEL_486 486`.
pub const PROCESSOR_INTEL_486: i64 = 486;
/// C (строка 38): `#define PROCESSOR_INTEL_PENTIUM 586`.
pub const PROCESSOR_INTEL_PENTIUM: i64 = 586;
/// C (строка 39): `#define PROCESSOR_INTEL_860 860`.
pub const PROCESSOR_INTEL_860: i64 = 860;
/// C (строка 40): `#define PROCESSOR_MIPS_R2000 2000`.
pub const PROCESSOR_MIPS_R2000: i64 = 2000;
/// C (строка 41): `#define PROCESSOR_MIPS_R3000 3000`.
pub const PROCESSOR_MIPS_R3000: i64 = 3000;
/// C (строка 42): `#define PROCESSOR_MIPS_R4000 4000`.
pub const PROCESSOR_MIPS_R4000: i64 = 4000;
/// C (строка 43): `#define PROCESSOR_ALPHA_21064 21064`.
pub const PROCESSOR_ALPHA_21064: i64 = 21064;
/// C (строка 44): `#define PROCESSOR_PPC_601 601`.
pub const PROCESSOR_PPC_601: i64 = 601;
/// C (строка 45): `#define PROCESSOR_PPC_603 603`.
pub const PROCESSOR_PPC_603: i64 = 603;
/// C (строка 46): `#define PROCESSOR_PPC_604 604`.
pub const PROCESSOR_PPC_604: i64 = 604;
/// C (строка 47): `#define PROCESSOR_PPC_620 620`.
pub const PROCESSOR_PPC_620: i64 = 620;
/// C (строка 48): `#define PROCESSOR_HITACHI_SH3 10003`.
pub const PROCESSOR_HITACHI_SH3: i64 = 10003;
/// C (строка 49): `#define PROCESSOR_HITACHI_SH3E 10004`.
pub const PROCESSOR_HITACHI_SH3E: i64 = 10004;
/// C (строка 50): `#define PROCESSOR_HITACHI_SH4 10005`.
pub const PROCESSOR_HITACHI_SH4: i64 = 10005;
/// C (строка 51): `#define PROCESSOR_MOTOROLA_821 821`.
pub const PROCESSOR_MOTOROLA_821: i64 = 821;
/// C (строка 52): `#define PROCESSOR_SHx_SH3 103`.
pub const PROCESSOR_SHx_SH3: i64 = 103;
/// C (строка 53): `#define PROCESSOR_SHx_SH4 104`.
pub const PROCESSOR_SHx_SH4: i64 = 104;
/// C (строка 54): `#define PROCESSOR_STRONGARM 2577`.
pub const PROCESSOR_STRONGARM: i64 = 2577;
/// C (строка 55): `#define PROCESSOR_ARM720 1824`.
pub const PROCESSOR_ARM720: i64 = 1824;
/// C (строка 56): `#define PROCESSOR_ARM820 2080`.
pub const PROCESSOR_ARM820: i64 = 2080;
/// C (строка 57): `#define PROCESSOR_ARM920 2336`.
pub const PROCESSOR_ARM920: i64 = 2336;
/// C (строка 58): `#define PROCESSOR_ARM_7TDMI 70001`.
pub const PROCESSOR_ARM_7TDMI: i64 = 70001;
/// C (строка 60): `#define ANYSIZE_ARRAY 1`.
pub const ANYSIZE_ARRAY: i64 = 1;
/// C (строка 62): `#define MINCHAR 0x80`.
pub const MINCHAR: i64 = 0x80;
/// C (строка 63): `#define MAXCHAR 0x7f`.
pub const MAXCHAR: i64 = 0x7f;
/// C (строка 64): `#define MINSHORT 0x8000`.
pub const MINSHORT: i64 = 0x8000;
/// C (строка 65): `#define MAXSHORT 0x7fff`.
pub const MAXSHORT: i64 = 0x7fff;
/// C (строка 66): `#define MINLONG 0x80000000`.
pub const MINLONG: i64 = 0x80000000;
/// C (строка 67): `#define MAXLONG 0x7fffffff`.
pub const MAXLONG: i64 = 0x7fffffff;
/// C (строка 68): `#define MAXBYTE 0xff`.
pub const MAXBYTE: i64 = 0xff;
/// C (строка 69): `#define MAXWORD 0xffff`.
pub const MAXWORD: i64 = 0xffff;
/// C (строка 70): `#define MAXDWORD 0xffffffff`.
pub const MAXDWORD: i64 = 0xffffffff;
/// C (строка 110): `#define HEAP_NO_SERIALIZE 0x00000001`.
pub const HEAP_NO_SERIALIZE: i64 = 0x00000001;
/// C (строка 111): `#define HEAP_GROWABLE 0x00000002`.
pub const HEAP_GROWABLE: i64 = 0x00000002;
/// C (строка 112): `#define HEAP_GENERATE_EXCEPTIONS 0x00000004`.
pub const HEAP_GENERATE_EXCEPTIONS: i64 = 0x00000004;
/// C (строка 113): `#define HEAP_ZERO_MEMORY 0x00000008`.
pub const HEAP_ZERO_MEMORY: i64 = 0x00000008;
/// C (строка 114): `#define HEAP_REALLOC_IN_PLACE_ONLY 0x00000010`.
pub const HEAP_REALLOC_IN_PLACE_ONLY: i64 = 0x00000010;
/// C (строка 115): `#define HEAP_TAIL_CHECKING_ENABLED 0x00000020`.
pub const HEAP_TAIL_CHECKING_ENABLED: i64 = 0x00000020;
/// C (строка 116): `#define HEAP_FREE_CHECKING_ENABLED 0x00000040`.
pub const HEAP_FREE_CHECKING_ENABLED: i64 = 0x00000040;
/// C (строка 117): `#define HEAP_DISABLE_COALESCE_ON_FREE 0x00000080`.
pub const HEAP_DISABLE_COALESCE_ON_FREE: i64 = 0x00000080;
/// C (строка 118): `#define HEAP_CREATE_ALIGN_16 0x00010000`.
pub const HEAP_CREATE_ALIGN_16: i64 = 0x00010000;
/// C (строка 119): `#define HEAP_CREATE_ENABLE_TRACING 0x00020000`.
pub const HEAP_CREATE_ENABLE_TRACING: i64 = 0x00020000;
/// C (строка 120): `#define HEAP_WINE_SEGPTR 0x01000000`.
pub const HEAP_WINE_SEGPTR: i64 = 0x01000000;
/// C (строка 121): `#define HEAP_WINE_CODESEG 0x02000000`.
pub const HEAP_WINE_CODESEG: i64 = 0x02000000;
/// C (строка 122): `#define HEAP_WINE_CODE16SEG 0x04000000`.
pub const HEAP_WINE_CODE16SEG: i64 = 0x04000000;
/// C (строка 123): `#define HEAP_WINE_SHARED 0x08000000`.
pub const HEAP_WINE_SHARED: i64 = 0x08000000;
/// C (строка 126): `#define PF_FLOATING_POINT_PRECISION_ERRATA 0`.
pub const PF_FLOATING_POINT_PRECISION_ERRATA: i64 = 0;
/// C (строка 127): `#define PF_FLOATING_POINT_EMULATED 1`.
pub const PF_FLOATING_POINT_EMULATED: i64 = 1;
/// C (строка 128): `#define PF_COMPARE_EXCHANGE_DOUBLE 2`.
pub const PF_COMPARE_EXCHANGE_DOUBLE: i64 = 2;
/// C (строка 129): `#define PF_MMX_INSTRUCTIONS_AVAILABLE 3`.
pub const PF_MMX_INSTRUCTIONS_AVAILABLE: i64 = 3;
/// C (строка 130): `#define PF_PPC_MOVEMEM_64BIT_OK 4`.
pub const PF_PPC_MOVEMEM_64BIT_OK: i64 = 4;
/// C (строка 131): `#define PF_ALPHA_BYTE_INSTRUCTIONS 5`.
pub const PF_ALPHA_BYTE_INSTRUCTIONS: i64 = 5;
/// C (строка 133): `#define PF_XMMI_INSTRUCTIONS_AVAILABLE 6`.
pub const PF_XMMI_INSTRUCTIONS_AVAILABLE: i64 = 6;
/// C (строка 134): `#define PF_AMD3D_INSTRUCTIONS_AVAILABLE 7`.
pub const PF_AMD3D_INSTRUCTIONS_AVAILABLE: i64 = 7;
/// C (строка 135): `#define PF_RDTSC_INSTRUCTION_AVAILABLE 8`.
pub const PF_RDTSC_INSTRUCTION_AVAILABLE: i64 = 8;
/// C (строка 136): `#define PF_XMMI64_INSTRUCTIONS_AVAILABLE 10`.
pub const PF_XMMI64_INSTRUCTIONS_AVAILABLE: i64 = 10;
/// C (строка 149): `#define SIZE_OF_80387_REGISTERS 80`.
pub const SIZE_OF_80387_REGISTERS: i64 = 80;
/// C (строка 202): `#define CONTEXT_X86 0x00010000`.
pub const CONTEXT_X86: i64 = 0x00010000;
/// C (строка 203): `#define CONTEXT_i386 CONTEXT_X86`.
pub const CONTEXT_i386: i64 = CONTEXT_X86;
/// C (строка 204): `#define CONTEXT_i486 CONTEXT_X86`.
pub const CONTEXT_i486: i64 = CONTEXT_X86;
/// C (строка 206): `#define CONTEXT86_CONTROL (CONTEXT_i386 | 0x0001)`.
pub const CONTEXT86_CONTROL: i64 = (CONTEXT_i386 | 0x0001);
/// C (строка 207): `#define CONTEXT86_INTEGER (CONTEXT_i386 | 0x0002)`.
pub const CONTEXT86_INTEGER: i64 = (CONTEXT_i386 | 0x0002);
/// C (строка 208): `#define CONTEXT86_SEGMENTS (CONTEXT_i386 | 0x0004)`.
pub const CONTEXT86_SEGMENTS: i64 = (CONTEXT_i386 | 0x0004);
/// C (строка 209): `#define CONTEXT86_FLOATING_POINT (CONTEXT_i386 | 0x0008L)`.
pub const CONTEXT86_FLOATING_POINT: i64 = (CONTEXT_i386 | 0x0008);
/// C (строка 210): `#define CONTEXT86_DEBUG_REGISTERS (CONTEXT_i386 | 0x0010L)`.
pub const CONTEXT86_DEBUG_REGISTERS: i64 = (CONTEXT_i386 | 0x0010);
/// C (строка 211): `#define CONTEXT86_FULL (CONTEXT86_CONTROL | CONTEXT86_INTEGER | CONTEXT86_SEGMENTS)`.
pub const CONTEXT86_FULL: i64 = (CONTEXT86_CONTROL | CONTEXT86_INTEGER | CONTEXT86_SEGMENTS);
/// C (строка 216): `#define CONTEXT_CONTROL CONTEXT86_CONTROL`.
pub const CONTEXT_CONTROL: i64 = CONTEXT86_CONTROL;
/// C (строка 217): `#define CONTEXT_INTEGER CONTEXT86_INTEGER`.
pub const CONTEXT_INTEGER: i64 = CONTEXT86_INTEGER;
/// C (строка 218): `#define CONTEXT_SEGMENTS CONTEXT86_SEGMENTS`.
pub const CONTEXT_SEGMENTS: i64 = CONTEXT86_SEGMENTS;
/// C (строка 219): `#define CONTEXT_FLOATING_POINT CONTEXT86_FLOATING_POINT`.
pub const CONTEXT_FLOATING_POINT: i64 = CONTEXT86_FLOATING_POINT;
/// C (строка 220): `#define CONTEXT_DEBUG_REGISTERS CONTEXT86_DEBUG_REGISTERS`.
pub const CONTEXT_DEBUG_REGISTERS: i64 = CONTEXT86_DEBUG_REGISTERS;
/// C (строка 221): `#define CONTEXT_FULL CONTEXT86_FULL`.
pub const CONTEXT_FULL: i64 = CONTEXT86_FULL;
/// C (строка 230): `#define CONTEXT_ALPHA 0x00020000`.
pub const CONTEXT_ALPHA: i64 = 0x00020000;
/// C (строка 232): `#define CONTEXT_CONTROL (CONTEXT_ALPHA | 0x00000001L)`.
pub const CONTEXT_ALPHA_CONTROL: i64 = (CONTEXT_ALPHA | 0x00000001);
/// C (строка 233): `#define CONTEXT_FLOATING_POINT (CONTEXT_ALPHA | 0x00000002L)`.
pub const CONTEXT_ALPHA_FLOATING_POINT: i64 = (CONTEXT_ALPHA | 0x00000002);
/// C (строка 234): `#define CONTEXT_INTEGER (CONTEXT_ALPHA | 0x00000004L)`.
pub const CONTEXT_ALPHA_INTEGER: i64 = (CONTEXT_ALPHA | 0x00000004);
/// C (строка 235): `#define CONTEXT_FULL (CONTEXT_CONTROL | CONTEXT_FLOATING_POINT | CONTEXT_INTEGER)`.
pub const CONTEXT_ALPHA_FULL: i64 = (CONTEXT_ALPHA_CONTROL | CONTEXT_ALPHA_FLOATING_POINT | CONTEXT_ALPHA_INTEGER);
/// C (строка 326): `#define CONTEXT_R4000 0x00010000`.
pub const CONTEXT_R4000: i64 = 0x00010000;
/// C (строка 328): `#define CONTEXT_CONTROL (CONTEXT_R4000 | 0x00000001)`.
pub const CONTEXT_MIPS_CONTROL: i64 = (CONTEXT_R4000 | 0x00000001);
/// C (строка 329): `#define CONTEXT_FLOATING_POINT (CONTEXT_R4000 | 0x00000002)`.
pub const CONTEXT_MIPS_FLOATING_POINT: i64 = (CONTEXT_R4000 | 0x00000002);
/// C (строка 330): `#define CONTEXT_INTEGER (CONTEXT_R4000 | 0x00000004)`.
pub const CONTEXT_MIPS_INTEGER: i64 = (CONTEXT_R4000 | 0x00000004);
/// C (строка 332): `#define CONTEXT_FULL (CONTEXT_CONTROL | CONTEXT_FLOATING_POINT | CONTEXT_INTEGER)`.
pub const CONTEXT_MIPS_FULL: i64 = (CONTEXT_MIPS_CONTROL | CONTEXT_MIPS_FLOATING_POINT | CONTEXT_MIPS_INTEGER);
/// C (строка 423): `#define CONTEXT_CONTROL 0x0001`.
pub const CONTEXT_PPC_CONTROL: i64 = 0x0001;
/// C (строка 424): `#define CONTEXT_FLOATING_POINT 0x0002`.
pub const CONTEXT_PPC_FLOATING_POINT: i64 = 0x0002;
/// C (строка 425): `#define CONTEXT_INTEGER 0x0004`.
pub const CONTEXT_PPC_INTEGER: i64 = 0x0004;
/// C (строка 426): `#define CONTEXT_DEBUG_REGISTERS 0x0008`.
pub const CONTEXT_PPC_DEBUG_REGISTERS: i64 = 0x0008;
/// C (строка 427): `#define CONTEXT_FULL (CONTEXT_CONTROL | CONTEXT_FLOATING_POINT | CONTEXT_INTEGER)`.
pub const CONTEXT_PPC_FULL: i64 = (CONTEXT_PPC_CONTROL | CONTEXT_PPC_FLOATING_POINT | CONTEXT_PPC_INTEGER);
/// C (строка 562): `#define CONTEXT_SPARC 0x10000000`.
pub const CONTEXT_SPARC: i64 = 0x10000000;
/// C (строка 564): `#define CONTEXT_CONTROL (CONTEXT_SPARC | 0x00000001)`.
pub const CONTEXT_SPARC_CONTROL: i64 = (CONTEXT_SPARC | 0x00000001);
/// C (строка 565): `#define CONTEXT_FLOATING_POINT (CONTEXT_SPARC | 0x00000002)`.
pub const CONTEXT_SPARC_FLOATING_POINT: i64 = (CONTEXT_SPARC | 0x00000002);
/// C (строка 566): `#define CONTEXT_INTEGER (CONTEXT_SPARC | 0x00000004)`.
pub const CONTEXT_SPARC_INTEGER: i64 = (CONTEXT_SPARC | 0x00000004);
/// C (строка 568): `#define CONTEXT_FULL (CONTEXT_CONTROL | CONTEXT_FLOATING_POINT | CONTEXT_INTEGER)`.
pub const CONTEXT_SPARC_FULL: i64 = (CONTEXT_SPARC_CONTROL | CONTEXT_SPARC_FLOATING_POINT | CONTEXT_SPARC_INTEGER);
/// C (строка 769): `#define STATUS_SUCCESS 0x00000000`.
pub const STATUS_SUCCESS: i64 = 0x00000000;
/// C (строка 770): `#define STATUS_WAIT_0 0x00000000`.
pub const STATUS_WAIT_0: i64 = 0x00000000;
/// C (строка 771): `#define STATUS_ABANDONED_WAIT_0 0x00000080`.
pub const STATUS_ABANDONED_WAIT_0: i64 = 0x00000080;
/// C (строка 772): `#define STATUS_USER_APC 0x000000C0`.
pub const STATUS_USER_APC: i64 = 0x000000C0;
/// C (строка 773): `#define STATUS_TIMEOUT 0x00000102`.
pub const STATUS_TIMEOUT: i64 = 0x00000102;
/// C (строка 774): `#define STATUS_PENDING 0x00000103`.
pub const STATUS_PENDING: i64 = 0x00000103;
/// C (строка 776): `#define STATUS_GUARD_PAGE_VIOLATION 0x80000001`.
pub const STATUS_GUARD_PAGE_VIOLATION: i64 = 0x80000001;
/// C (строка 777): `#define STATUS_DATATYPE_MISALIGNMENT 0x80000002`.
pub const STATUS_DATATYPE_MISALIGNMENT: i64 = 0x80000002;
/// C (строка 778): `#define STATUS_BREAKPOINT 0x80000003`.
pub const STATUS_BREAKPOINT: i64 = 0x80000003;
/// C (строка 779): `#define STATUS_SINGLE_STEP 0x80000004`.
pub const STATUS_SINGLE_STEP: i64 = 0x80000004;
/// C (строка 780): `#define STATUS_BUFFER_OVERFLOW 0x80000005`.
pub const STATUS_BUFFER_OVERFLOW: i64 = 0x80000005;
/// C (строка 781): `#define STATUS_NO_MORE_FILES 0x80000006`.
pub const STATUS_NO_MORE_FILES: i64 = 0x80000006;
/// C (строка 782): `#define STATUS_WAKE_SYSTEM_DEBUGGER 0x80000007`.
pub const STATUS_WAKE_SYSTEM_DEBUGGER: i64 = 0x80000007;
/// C (строка 784): `#define STATUS_HANDLES_CLOSED 0x8000000A`.
pub const STATUS_HANDLES_CLOSED: i64 = 0x8000000A;
/// C (строка 785): `#define STATUS_NO_INHERITANCE 0x8000000B`.
pub const STATUS_NO_INHERITANCE: i64 = 0x8000000B;
/// C (строка 786): `#define STATUS_GUID_SUBSTITUTION_MADE 0x8000000C`.
pub const STATUS_GUID_SUBSTITUTION_MADE: i64 = 0x8000000C;
/// C (строка 787): `#define STATUS_PARTIAL_COPY 0x8000000D`.
pub const STATUS_PARTIAL_COPY: i64 = 0x8000000D;
/// C (строка 788): `#define STATUS_DEVICE_PAPER_EMPTY 0x8000000E`.
pub const STATUS_DEVICE_PAPER_EMPTY: i64 = 0x8000000E;
/// C (строка 789): `#define STATUS_DEVICE_POWERED_OFF 0x8000000F`.
pub const STATUS_DEVICE_POWERED_OFF: i64 = 0x8000000F;
/// C (строка 790): `#define STATUS_DEVICE_OFF_LINE 0x80000010`.
pub const STATUS_DEVICE_OFF_LINE: i64 = 0x80000010;
/// C (строка 791): `#define STATUS_DEVICE_BUSY 0x80000011`.
pub const STATUS_DEVICE_BUSY: i64 = 0x80000011;
/// C (строка 792): `#define STATUS_NO_MORE_EAS 0x80000012`.
pub const STATUS_NO_MORE_EAS: i64 = 0x80000012;
/// C (строка 793): `#define STATUS_INVALID_EA_NAME 0x80000013`.
pub const STATUS_INVALID_EA_NAME: i64 = 0x80000013;
/// C (строка 794): `#define STATUS_EA_LIST_INCONSISTENT 0x80000014`.
pub const STATUS_EA_LIST_INCONSISTENT: i64 = 0x80000014;
/// C (строка 795): `#define STATUS_INVALID_EA_FLAG 0x80000015`.
pub const STATUS_INVALID_EA_FLAG: i64 = 0x80000015;
/// C (строка 796): `#define STATUS_VERIFY_REQUIRED 0x80000016`.
pub const STATUS_VERIFY_REQUIRED: i64 = 0x80000016;
/// C (строка 797): `#define STATUS_EXTRANEOUS_INFORMATION 0x80000017`.
pub const STATUS_EXTRANEOUS_INFORMATION: i64 = 0x80000017;
/// C (строка 798): `#define STATUS_RXACT_COMMIT_NECESSARY 0x80000018`.
pub const STATUS_RXACT_COMMIT_NECESSARY: i64 = 0x80000018;
/// C (строка 799): `#define STATUS_NO_MORE_ENTRIES 0x8000001A`.
pub const STATUS_NO_MORE_ENTRIES: i64 = 0x8000001A;
/// C (строка 800): `#define STATUS_FILEMARK_DETECTED 0x8000001B`.
pub const STATUS_FILEMARK_DETECTED: i64 = 0x8000001B;
/// C (строка 801): `#define STATUS_MEDIA_CHANGED 0x8000001C`.
pub const STATUS_MEDIA_CHANGED: i64 = 0x8000001C;
/// C (строка 802): `#define STATUS_BUS_RESET 0x8000001D`.
pub const STATUS_BUS_RESET: i64 = 0x8000001D;
/// C (строка 803): `#define STATUS_END_OF_MEDIA 0x8000001E`.
pub const STATUS_END_OF_MEDIA: i64 = 0x8000001E;
/// C (строка 804): `#define STATUS_BEGINNING_OF_MEDIA 0x8000001F`.
pub const STATUS_BEGINNING_OF_MEDIA: i64 = 0x8000001F;
/// C (строка 805): `#define STATUS_MEDIA_CHECK 0x80000020`.
pub const STATUS_MEDIA_CHECK: i64 = 0x80000020;
/// C (строка 806): `#define STATUS_SETMARK_DETECTED 0x80000021`.
pub const STATUS_SETMARK_DETECTED: i64 = 0x80000021;
/// C (строка 807): `#define STATUS_NO_DATA_DETECTED 0x80000022`.
pub const STATUS_NO_DATA_DETECTED: i64 = 0x80000022;
/// C (строка 808): `#define STATUS_REDIRECTOR_HAS_OPEN_HANDLES 0x80000023`.
pub const STATUS_REDIRECTOR_HAS_OPEN_HANDLES: i64 = 0x80000023;
/// C (строка 809): `#define STATUS_SERVER_HAS_OPEN_HANDLES 0x80000024`.
pub const STATUS_SERVER_HAS_OPEN_HANDLES: i64 = 0x80000024;
/// C (строка 810): `#define STATUS_ALREADY_DISCONNECTED 0x80000025`.
pub const STATUS_ALREADY_DISCONNECTED: i64 = 0x80000025;
/// C (строка 811): `#define STATUS_LONGJUMP 0x80000026`.
pub const STATUS_LONGJUMP: i64 = 0x80000026;
/// C (строка 813): `#define STATUS_UNSUCCESSFUL 0xC0000001`.
pub const STATUS_UNSUCCESSFUL: i64 = 0xC0000001;
/// C (строка 814): `#define STATUS_NOT_IMPLEMENTED 0xC0000002`.
pub const STATUS_NOT_IMPLEMENTED: i64 = 0xC0000002;
/// C (строка 815): `#define STATUS_INVALID_INFO_CLASS 0xC0000003`.
pub const STATUS_INVALID_INFO_CLASS: i64 = 0xC0000003;
/// C (строка 816): `#define STATUS_INFO_LENGTH_MISMATCH 0xC0000004`.
pub const STATUS_INFO_LENGTH_MISMATCH: i64 = 0xC0000004;
/// C (строка 817): `#define STATUS_ACCESS_VIOLATION 0xC0000005`.
pub const STATUS_ACCESS_VIOLATION: i64 = 0xC0000005;
/// C (строка 818): `#define STATUS_IN_PAGE_ERROR 0xC0000006`.
pub const STATUS_IN_PAGE_ERROR: i64 = 0xC0000006;
/// C (строка 819): `#define STATUS_PAGEFILE_QUOTA 0xC0000007`.
pub const STATUS_PAGEFILE_QUOTA: i64 = 0xC0000007;
/// C (строка 820): `#define STATUS_INVALID_HANDLE 0xC0000008`.
pub const STATUS_INVALID_HANDLE: i64 = 0xC0000008;
/// C (строка 821): `#define STATUS_BAD_INITIAL_STACK 0xC0000009`.
pub const STATUS_BAD_INITIAL_STACK: i64 = 0xC0000009;
/// C (строка 822): `#define STATUS_BAD_INITIAL_PC 0xC000000A`.
pub const STATUS_BAD_INITIAL_PC: i64 = 0xC000000A;
/// C (строка 823): `#define STATUS_INVALID_CID 0xC000000B`.
pub const STATUS_INVALID_CID: i64 = 0xC000000B;
/// C (строка 824): `#define STATUS_TIMER_NOT_CANCELED 0xC000000C`.
pub const STATUS_TIMER_NOT_CANCELED: i64 = 0xC000000C;
/// C (строка 825): `#define STATUS_INVALID_PARAMETER 0xC000000D`.
pub const STATUS_INVALID_PARAMETER: i64 = 0xC000000D;
/// C (строка 826): `#define STATUS_NO_SUCH_DEVICE 0xC000000E`.
pub const STATUS_NO_SUCH_DEVICE: i64 = 0xC000000E;
/// C (строка 827): `#define STATUS_NO_SUCH_FILE 0xC000000F`.
pub const STATUS_NO_SUCH_FILE: i64 = 0xC000000F;
/// C (строка 828): `#define STATUS_INVALID_DEVICE_REQUEST 0xC0000010`.
pub const STATUS_INVALID_DEVICE_REQUEST: i64 = 0xC0000010;
/// C (строка 829): `#define STATUS_END_OF_FILE 0xC0000011`.
pub const STATUS_END_OF_FILE: i64 = 0xC0000011;
/// C (строка 830): `#define STATUS_WRONG_VOLUME 0xC0000012`.
pub const STATUS_WRONG_VOLUME: i64 = 0xC0000012;
/// C (строка 831): `#define STATUS_NO_MEDIA_IN_DEVICE 0xC0000013`.
pub const STATUS_NO_MEDIA_IN_DEVICE: i64 = 0xC0000013;
/// C (строка 832): `#define STATUS_UNRECOGNIZED_MEDIA 0xC0000014`.
pub const STATUS_UNRECOGNIZED_MEDIA: i64 = 0xC0000014;
/// C (строка 833): `#define STATUS_NONEXISTENT_SECTOR 0xC0000015`.
pub const STATUS_NONEXISTENT_SECTOR: i64 = 0xC0000015;
/// C (строка 834): `#define STATUS_MORE_PROCESSING_REQUIRED 0xC0000016`.
pub const STATUS_MORE_PROCESSING_REQUIRED: i64 = 0xC0000016;
/// C (строка 835): `#define STATUS_NO_MEMORY 0xC0000017`.
pub const STATUS_NO_MEMORY: i64 = 0xC0000017;
/// C (строка 836): `#define STATUS_CONFLICTING_ADDRESSES 0xC0000018`.
pub const STATUS_CONFLICTING_ADDRESSES: i64 = 0xC0000018;
/// C (строка 837): `#define STATUS_NOT_MAPPED_VIEW 0xC0000019`.
pub const STATUS_NOT_MAPPED_VIEW: i64 = 0xC0000019;
/// C (строка 838): `#define STATUS_UNABLE_TO_FREE_VM 0xC000001A`.
pub const STATUS_UNABLE_TO_FREE_VM: i64 = 0xC000001A;
/// C (строка 839): `#define STATUS_UNABLE_TO_DELETE_SECTION 0xC000001B`.
pub const STATUS_UNABLE_TO_DELETE_SECTION: i64 = 0xC000001B;
/// C (строка 840): `#define STATUS_INVALID_SYSTEM_SERVICE 0xC000001C`.
pub const STATUS_INVALID_SYSTEM_SERVICE: i64 = 0xC000001C;
/// C (строка 841): `#define STATUS_ILLEGAL_INSTRUCTION 0xC000001D`.
pub const STATUS_ILLEGAL_INSTRUCTION: i64 = 0xC000001D;
/// C (строка 842): `#define STATUS_INVALID_LOCK_SEQUENCE 0xC000001E`.
pub const STATUS_INVALID_LOCK_SEQUENCE: i64 = 0xC000001E;
/// C (строка 843): `#define STATUS_INVALID_VIEW_SIZE 0xC000001F`.
pub const STATUS_INVALID_VIEW_SIZE: i64 = 0xC000001F;
/// C (строка 844): `#define STATUS_INVALID_FILE_FOR_SECTION 0xC0000020`.
pub const STATUS_INVALID_FILE_FOR_SECTION: i64 = 0xC0000020;
/// C (строка 845): `#define STATUS_ALREADY_COMMITTED 0xC0000021`.
pub const STATUS_ALREADY_COMMITTED: i64 = 0xC0000021;
/// C (строка 846): `#define STATUS_ACCESS_DENIED 0xC0000022`.
pub const STATUS_ACCESS_DENIED: i64 = 0xC0000022;
/// C (строка 847): `#define STATUS_BUFFER_TOO_SMALL 0xC0000023`.
pub const STATUS_BUFFER_TOO_SMALL: i64 = 0xC0000023;
/// C (строка 848): `#define STATUS_OBJECT_TYPE_MISMATCH 0xC0000024`.
pub const STATUS_OBJECT_TYPE_MISMATCH: i64 = 0xC0000024;
/// C (строка 849): `#define STATUS_NONCONTINUABLE_EXCEPTION 0xC0000025`.
pub const STATUS_NONCONTINUABLE_EXCEPTION: i64 = 0xC0000025;
/// C (строка 850): `#define STATUS_INVALID_DISPOSITION 0xC0000026`.
pub const STATUS_INVALID_DISPOSITION: i64 = 0xC0000026;
/// C (строка 851): `#define STATUS_UNWIND 0xC0000027`.
pub const STATUS_UNWIND: i64 = 0xC0000027;
/// C (строка 852): `#define STATUS_BAD_STACK 0xC0000028`.
pub const STATUS_BAD_STACK: i64 = 0xC0000028;
/// C (строка 853): `#define STATUS_INVALID_UNWIND_TARGET 0xC0000029`.
pub const STATUS_INVALID_UNWIND_TARGET: i64 = 0xC0000029;
/// C (строка 854): `#define STATUS_NOT_LOCKED 0xC000002A`.
pub const STATUS_NOT_LOCKED: i64 = 0xC000002A;
/// C (строка 855): `#define STATUS_PARITY_ERROR 0xC000002B`.
pub const STATUS_PARITY_ERROR: i64 = 0xC000002B;
/// C (строка 856): `#define STATUS_UNABLE_TO_DECOMMIT_VM 0xC000002C`.
pub const STATUS_UNABLE_TO_DECOMMIT_VM: i64 = 0xC000002C;
/// C (строка 857): `#define STATUS_NOT_COMMITTED 0xC000002D`.
pub const STATUS_NOT_COMMITTED: i64 = 0xC000002D;
/// C (строка 858): `#define STATUS_INVALID_PORT_ATTRIBUTES 0xC000002E`.
pub const STATUS_INVALID_PORT_ATTRIBUTES: i64 = 0xC000002E;
/// C (строка 859): `#define STATUS_PORT_MESSAGE_TOO_LONG 0xC000002F`.
pub const STATUS_PORT_MESSAGE_TOO_LONG: i64 = 0xC000002F;
/// C (строка 860): `#define STATUS_INVALID_PARAMETER_MIX 0xC0000030`.
pub const STATUS_INVALID_PARAMETER_MIX: i64 = 0xC0000030;
/// C (строка 861): `#define STATUS_INVALID_QUOTA_LOWER 0xC0000031`.
pub const STATUS_INVALID_QUOTA_LOWER: i64 = 0xC0000031;
/// C (строка 862): `#define STATUS_DISK_CORRUPT_ERROR 0xC0000032`.
pub const STATUS_DISK_CORRUPT_ERROR: i64 = 0xC0000032;
/// C (строка 863): `#define STATUS_OBJECT_NAME_INVALID 0xC0000033`.
pub const STATUS_OBJECT_NAME_INVALID: i64 = 0xC0000033;
/// C (строка 864): `#define STATUS_OBJECT_NAME_NOT_FOUND 0xC0000034`.
pub const STATUS_OBJECT_NAME_NOT_FOUND: i64 = 0xC0000034;
/// C (строка 865): `#define STATUS_OBJECT_NAME_COLLISION 0xC0000035`.
pub const STATUS_OBJECT_NAME_COLLISION: i64 = 0xC0000035;
/// C (строка 866): `#define STATUS_PORT_DISCONNECTED 0xC0000037`.
pub const STATUS_PORT_DISCONNECTED: i64 = 0xC0000037;
/// C (строка 867): `#define STATUS_DEVICE_ALREADY_ATTACHED 0xC0000038`.
pub const STATUS_DEVICE_ALREADY_ATTACHED: i64 = 0xC0000038;
/// C (строка 868): `#define STATUS_OBJECT_PATH_INVALID 0xC0000039`.
pub const STATUS_OBJECT_PATH_INVALID: i64 = 0xC0000039;
/// C (строка 869): `#define STATUS_OBJECT_PATH_NOT_FOUND 0xC000003A`.
pub const STATUS_OBJECT_PATH_NOT_FOUND: i64 = 0xC000003A;
/// C (строка 870): `#define STATUS_PATH_SYNTAX_BAD 0xC000003B`.
pub const STATUS_PATH_SYNTAX_BAD: i64 = 0xC000003B;
/// C (строка 871): `#define STATUS_DATA_OVERRUN 0xC000003C`.
pub const STATUS_DATA_OVERRUN: i64 = 0xC000003C;
/// C (строка 872): `#define STATUS_DATA_LATE_ERROR 0xC000003D`.
pub const STATUS_DATA_LATE_ERROR: i64 = 0xC000003D;
/// C (строка 873): `#define STATUS_DATA_ERROR 0xC000003E`.
pub const STATUS_DATA_ERROR: i64 = 0xC000003E;
/// C (строка 874): `#define STATUS_CRC_ERROR 0xC000003F`.
pub const STATUS_CRC_ERROR: i64 = 0xC000003F;
/// C (строка 875): `#define STATUS_SECTION_TOO_BIG 0xC0000040`.
pub const STATUS_SECTION_TOO_BIG: i64 = 0xC0000040;
/// C (строка 876): `#define STATUS_PORT_CONNECTION_REFUSED 0xC0000041`.
pub const STATUS_PORT_CONNECTION_REFUSED: i64 = 0xC0000041;
/// C (строка 877): `#define STATUS_INVALID_PORT_HANDLE 0xC0000042`.
pub const STATUS_INVALID_PORT_HANDLE: i64 = 0xC0000042;
/// C (строка 878): `#define STATUS_SHARING_VIOLATION 0xC0000043`.
pub const STATUS_SHARING_VIOLATION: i64 = 0xC0000043;
/// C (строка 879): `#define STATUS_QUOTA_EXCEEDED 0xC0000044`.
pub const STATUS_QUOTA_EXCEEDED: i64 = 0xC0000044;
/// C (строка 880): `#define STATUS_INVALID_PAGE_PROTECTION 0xC0000045`.
pub const STATUS_INVALID_PAGE_PROTECTION: i64 = 0xC0000045;
/// C (строка 881): `#define STATUS_MUTANT_NOT_OWNED 0xC0000046`.
pub const STATUS_MUTANT_NOT_OWNED: i64 = 0xC0000046;
/// C (строка 882): `#define STATUS_SEMAPHORE_LIMIT_EXCEEDED 0xC0000047`.
pub const STATUS_SEMAPHORE_LIMIT_EXCEEDED: i64 = 0xC0000047;
/// C (строка 883): `#define STATUS_PORT_ALREADY_SET 0xC0000048`.
pub const STATUS_PORT_ALREADY_SET: i64 = 0xC0000048;
/// C (строка 884): `#define STATUS_SUSPEND_COUNT_EXCEEDED 0xC000004A`.
pub const STATUS_SUSPEND_COUNT_EXCEEDED: i64 = 0xC000004A;
/// C (строка 885): `#define STATUS_LOCK_NOT_GRANTED 0xC0000054`.
pub const STATUS_LOCK_NOT_GRANTED: i64 = 0xC0000054;
/// C (строка 886): `#define STATUS_FILE_LOCK_CONFLICT 0xC0000055`.
pub const STATUS_FILE_LOCK_CONFLICT: i64 = 0xC0000055;
/// C (строка 887): `#define STATUS_UNKNOWN_REVISION 0xC0000058`.
pub const STATUS_UNKNOWN_REVISION: i64 = 0xC0000058;
/// C (строка 888): `#define STATUS_INVALID_SECURITY_DESCR 0xC0000079`.
pub const STATUS_INVALID_SECURITY_DESCR: i64 = 0xC0000079;
/// C (строка 889): `#define STATUS_DISK_FULL 0xC000007F`.
pub const STATUS_DISK_FULL: i64 = 0xC000007F;
/// C (строка 890): `#define STATUS_SECTION_NOT_EXTENDED 0xC0000087`.
pub const STATUS_SECTION_NOT_EXTENDED: i64 = 0xC0000087;
/// C (строка 891): `#define STATUS_ARRAY_BOUNDS_EXCEEDED 0xC000008C`.
pub const STATUS_ARRAY_BOUNDS_EXCEEDED: i64 = 0xC000008C;
/// C (строка 892): `#define STATUS_FLOAT_DENORMAL_OPERAND 0xC000008D`.
pub const STATUS_FLOAT_DENORMAL_OPERAND: i64 = 0xC000008D;
/// C (строка 893): `#define STATUS_FLOAT_DIVIDE_BY_ZERO 0xC000008E`.
pub const STATUS_FLOAT_DIVIDE_BY_ZERO: i64 = 0xC000008E;
/// C (строка 894): `#define STATUS_FLOAT_INEXACT_RESULT 0xC000008F`.
pub const STATUS_FLOAT_INEXACT_RESULT: i64 = 0xC000008F;
/// C (строка 895): `#define STATUS_FLOAT_INVALID_OPERATION 0xC0000090`.
pub const STATUS_FLOAT_INVALID_OPERATION: i64 = 0xC0000090;
/// C (строка 896): `#define STATUS_FLOAT_OVERFLOW 0xC0000091`.
pub const STATUS_FLOAT_OVERFLOW: i64 = 0xC0000091;
/// C (строка 897): `#define STATUS_FLOAT_STACK_CHECK 0xC0000092`.
pub const STATUS_FLOAT_STACK_CHECK: i64 = 0xC0000092;
/// C (строка 898): `#define STATUS_FLOAT_UNDERFLOW 0xC0000093`.
pub const STATUS_FLOAT_UNDERFLOW: i64 = 0xC0000093;
/// C (строка 899): `#define STATUS_INTEGER_DIVIDE_BY_ZERO 0xC0000094`.
pub const STATUS_INTEGER_DIVIDE_BY_ZERO: i64 = 0xC0000094;
/// C (строка 900): `#define STATUS_INTEGER_OVERFLOW 0xC0000095`.
pub const STATUS_INTEGER_OVERFLOW: i64 = 0xC0000095;
/// C (строка 901): `#define STATUS_PRIVILEGED_INSTRUCTION 0xC0000096`.
pub const STATUS_PRIVILEGED_INSTRUCTION: i64 = 0xC0000096;
/// C (строка 902): `#define STATUS_MEDIA_WRITE_PROTECTED 0XC00000A2`.
pub const STATUS_MEDIA_WRITE_PROTECTED: i64 = 0xC00000A2;
/// C (строка 903): `#define STATUS_INVALID_PARAMETER_2 0xC00000F0`.
pub const STATUS_INVALID_PARAMETER_2: i64 = 0xC00000F0;
/// C (строка 904): `#define STATUS_STACK_OVERFLOW 0xC00000FD`.
pub const STATUS_STACK_OVERFLOW: i64 = 0xC00000FD;
/// C (строка 905): `#define STATUS_DIRECTORY_NOT_EMPTY 0xC0000101`.
pub const STATUS_DIRECTORY_NOT_EMPTY: i64 = 0xC0000101;
/// C (строка 906): `#define STATUS_TOO_MANY_OPENED_FILES 0xC000011F`.
pub const STATUS_TOO_MANY_OPENED_FILES: i64 = 0xC000011F;
/// C (строка 907): `#define STATUS_CONTROL_C_EXIT 0xC000013A`.
pub const STATUS_CONTROL_C_EXIT: i64 = 0xC000013A;
/// C (строка 908): `#define STATUS_PIPE_BROKEN 0xC000014B`.
pub const STATUS_PIPE_BROKEN: i64 = 0xC000014B;
/// C (строка 909): `#define STATUS_NOT_REGISTRY_FILE 0xC000015C`.
pub const STATUS_NOT_REGISTRY_FILE: i64 = 0xC000015C;
/// C (строка 910): `#define STATUS_PARTITION_FAILURE 0xC0000172`.
pub const STATUS_PARTITION_FAILURE: i64 = 0xC0000172;
/// C (строка 911): `#define STATUS_INVALID_BLOCK_LENGTH 0xC0000173`.
pub const STATUS_INVALID_BLOCK_LENGTH: i64 = 0xC0000173;
/// C (строка 912): `#define STATUS_DEVICE_NOT_PARTITIONED 0xC0000174`.
pub const STATUS_DEVICE_NOT_PARTITIONED: i64 = 0xC0000174;
/// C (строка 913): `#define STATUS_UNABLE_TO_LOCK_MEDIA 0xC0000175`.
pub const STATUS_UNABLE_TO_LOCK_MEDIA: i64 = 0xC0000175;
/// C (строка 914): `#define STATUS_UNABLE_TO_UNLOAD_MEDIA 0xC0000176`.
pub const STATUS_UNABLE_TO_UNLOAD_MEDIA: i64 = 0xC0000176;
/// C (строка 915): `#define STATUS_EOM_OVERFLOW 0xC0000177`.
pub const STATUS_EOM_OVERFLOW: i64 = 0xC0000177;
/// C (строка 916): `#define STATUS_NO_MEDIA 0xC0000178`.
pub const STATUS_NO_MEDIA: i64 = 0xC0000178;
/// C (строка 917): `#define STATUS_NO_SUCH_MEMBER 0xC000017A`.
pub const STATUS_NO_SUCH_MEMBER: i64 = 0xC000017A;
/// C (строка 918): `#define STATUS_INVALID_MEMBER 0xC000017B`.
pub const STATUS_INVALID_MEMBER: i64 = 0xC000017B;
/// C (строка 919): `#define STATUS_KEY_DELETED 0xC000017C`.
pub const STATUS_KEY_DELETED: i64 = 0xC000017C;
/// C (строка 920): `#define STATUS_NO_LOG_SPACE 0xC000017D`.
pub const STATUS_NO_LOG_SPACE: i64 = 0xC000017D;
/// C (строка 921): `#define STATUS_TOO_MANY_SIDS 0xC000017E`.
pub const STATUS_TOO_MANY_SIDS: i64 = 0xC000017E;
/// C (строка 922): `#define STATUS_LM_CROSS_ENCRYPTION_REQUIRED 0xC000017F`.
pub const STATUS_LM_CROSS_ENCRYPTION_REQUIRED: i64 = 0xC000017F;
/// C (строка 923): `#define STATUS_KEY_HAS_CHILDREN 0xC0000180`.
pub const STATUS_KEY_HAS_CHILDREN: i64 = 0xC0000180;
/// C (строка 924): `#define STATUS_CHILD_MUST_BE_VOLATILE 0xC0000181`.
pub const STATUS_CHILD_MUST_BE_VOLATILE: i64 = 0xC0000181;
/// C (строка 925): в оригинале `#define STATUS_DEVICE_CONFIGURATION_ERROR0xC0000182` без пробела и без значения (баг). Здесь — предполагаемое значение, плюс имя как в оригинале.
pub const STATUS_DEVICE_CONFIGURATION_ERROR: i64 = 0xC0000182;
pub const STATUS_DEVICE_CONFIGURATION_ERROR0xC0000182: i64 = 0xC0000182;
/// C (строка 926): `#define STATUS_DRIVER_INTERNAL_ERROR 0xC0000183`.
pub const STATUS_DRIVER_INTERNAL_ERROR: i64 = 0xC0000183;
/// C (строка 927): `#define STATUS_INVALID_DEVICE_STATE 0xC0000184`.
pub const STATUS_INVALID_DEVICE_STATE: i64 = 0xC0000184;
/// C (строка 928): `#define STATUS_IO_DEVICE_ERROR 0xC0000185`.
pub const STATUS_IO_DEVICE_ERROR: i64 = 0xC0000185;
/// C (строка 929): `#define STATUS_DEVICE_PROTOCOL_ERROR 0xC0000186`.
pub const STATUS_DEVICE_PROTOCOL_ERROR: i64 = 0xC0000186;
/// C (строка 930): `#define STATUS_BACKUP_CONTROLLER 0xC0000187`.
pub const STATUS_BACKUP_CONTROLLER: i64 = 0xC0000187;
/// C (строка 931): `#define STATUS_LOG_FILE_FULL 0xC0000188`.
pub const STATUS_LOG_FILE_FULL: i64 = 0xC0000188;
/// C (строка 932): `#define STATUS_TOO_LATE 0xC0000189`.
pub const STATUS_TOO_LATE: i64 = 0xC0000189;
/// C (строка 933): `#define STATUS_NO_TRUST_LSA_SECRET 0xC000018A`.
pub const STATUS_NO_TRUST_LSA_SECRET: i64 = 0xC000018A;
/// C (строка 934): `#define STATUS_NO_TRUST_SAM_ACCOUNT 0xC000018B`.
pub const STATUS_NO_TRUST_SAM_ACCOUNT: i64 = 0xC000018B;
/// C (строка 935): `#define STATUS_TRUSTED_DOMAIN_FAILURE 0xC000018C`.
pub const STATUS_TRUSTED_DOMAIN_FAILURE: i64 = 0xC000018C;
/// C (строка 936): `#define STATUS_TRUSTED_RELATIONSHIP_FAILURE 0xC000018D`.
pub const STATUS_TRUSTED_RELATIONSHIP_FAILURE: i64 = 0xC000018D;
/// C (строка 937): `#define STATUS_EVENTLOG_FILE_CORRUPT 0xC000018E`.
pub const STATUS_EVENTLOG_FILE_CORRUPT: i64 = 0xC000018E;
/// C (строка 938): `#define STATUS_EVENTLOG_CANT_START 0xC000018F`.
pub const STATUS_EVENTLOG_CANT_START: i64 = 0xC000018F;
/// C (строка 939): `#define STATUS_TRUST_FAILURE 0xC0000190`.
pub const STATUS_TRUST_FAILURE: i64 = 0xC0000190;
/// C (строка 940): `#define STATUS_MUTANT_LIMIT_EXCEEDED 0xC0000191`.
pub const STATUS_MUTANT_LIMIT_EXCEEDED: i64 = 0xC0000191;
/// C (строка 941): `#define STATUS_NETLOGON_NOT_STARTED 0xC0000192`.
pub const STATUS_NETLOGON_NOT_STARTED: i64 = 0xC0000192;
/// C (строка 942): `#define STATUS_ACCOUNT_EXPIRED 0xC0000193`.
pub const STATUS_ACCOUNT_EXPIRED: i64 = 0xC0000193;
/// C (строка 943): `#define STATUS_POSSIBLE_DEADLOCK 0xC0000194`.
pub const STATUS_POSSIBLE_DEADLOCK: i64 = 0xC0000194;
/// C (строка 944): `#define STATUS_NETWORK_CREDENTIAL_CONFLICT 0xC0000195`.
pub const STATUS_NETWORK_CREDENTIAL_CONFLICT: i64 = 0xC0000195;
/// C (строка 945): `#define STATUS_REMOTE_SESSION_LIMIT 0xC0000196`.
pub const STATUS_REMOTE_SESSION_LIMIT: i64 = 0xC0000196;
/// C (строка 946): `#define STATUS_EVENTLOG_FILE_CHANGED 0xC0000197`.
pub const STATUS_EVENTLOG_FILE_CHANGED: i64 = 0xC0000197;
/// C (строка 947): `#define STATUS_NOLOGON_INTERDOMAIN_TRUST_ACCOUNT 0xC0000198`.
pub const STATUS_NOLOGON_INTERDOMAIN_TRUST_ACCOUNT: i64 = 0xC0000198;
/// C (строка 948): `#define STATUS_NOLOGON_WORKSTATION_TRUST_ACCOUNT 0xC0000199`.
pub const STATUS_NOLOGON_WORKSTATION_TRUST_ACCOUNT: i64 = 0xC0000199;
/// C (строка 949): `#define STATUS_NOLOGON_SERVER_TRUST_ACCOUNT 0xC000019A`.
pub const STATUS_NOLOGON_SERVER_TRUST_ACCOUNT: i64 = 0xC000019A;
/// C (строка 950): `#define STATUS_DOMAIN_TRUST_INCONSISTENT 0xC000019B`.
pub const STATUS_DOMAIN_TRUST_INCONSISTENT: i64 = 0xC000019B;
/// C (строка 951): `#define STATUS_FS_DRIVER_REQUIRED 0xC000019C`.
pub const STATUS_FS_DRIVER_REQUIRED: i64 = 0xC000019C;
/// C (строка 953): `#define STATUS_RESOURCE_LANG_NOT_FOUND 0xC0000204`.
pub const STATUS_RESOURCE_LANG_NOT_FOUND: i64 = 0xC0000204;
/// C (строка 955): `#define MAXIMUM_WAIT_OBJECTS 64`.
pub const MAXIMUM_WAIT_OBJECTS: i64 = 64;
/// C (строка 956): `#define MAXIMUM_SUSPEND_COUNT 127`.
pub const MAXIMUM_SUSPEND_COUNT: i64 = 127;
/// C (строка 963): `#define ExceptionContinueExecution 0`.
pub const ExceptionContinueExecution: i64 = 0;
/// C (строка 964): `#define ExceptionContinueSearch 1`.
pub const ExceptionContinueSearch: i64 = 1;
/// C (строка 965): `#define ExceptionNestedException 2`.
pub const ExceptionNestedException: i64 = 2;
/// C (строка 966): `#define ExceptionCollidedUnwind 3`.
pub const ExceptionCollidedUnwind: i64 = 3;
/// C (строка 972): `#define EXCEPTION_EXECUTE_HANDLER 1`.
pub const EXCEPTION_EXECUTE_HANDLER: i64 = 1;
/// C (строка 973): `#define EXCEPTION_CONTINUE_SEARCH 0`.
pub const EXCEPTION_CONTINUE_SEARCH: i64 = 0;
/// C (строка 974): `#define EXCEPTION_CONTINUE_EXECUTION -1`.
pub const EXCEPTION_CONTINUE_EXECUTION: i64 = -1;
/// C (строка 981): `#define EH_NONCONTINUABLE 0x01`.
pub const EH_NONCONTINUABLE: i64 = 0x01;
/// C (строка 982): `#define EH_UNWINDING 0x02`.
pub const EH_UNWINDING: i64 = 0x02;
/// C (строка 983): `#define EH_EXIT_UNWIND 0x04`.
pub const EH_EXIT_UNWIND: i64 = 0x04;
/// C (строка 984): `#define EH_STACK_INVALID 0x08`.
pub const EH_STACK_INVALID: i64 = 0x08;
/// C (строка 985): `#define EH_NESTED_CALL 0x10`.
pub const EH_NESTED_CALL: i64 = 0x10;
/// C (строка 987): `#define EXCEPTION_CONTINUABLE 0`.
pub const EXCEPTION_CONTINUABLE: i64 = 0;
/// C (строка 988): `#define EXCEPTION_NONCONTINUABLE EH_NONCONTINUABLE`.
pub const EXCEPTION_NONCONTINUABLE: i64 = EH_NONCONTINUABLE;
/// C (строка 995): `#define EXCEPTION_MAXIMUM_PARAMETERS 15`.
pub const EXCEPTION_MAXIMUM_PARAMETERS: i64 = 15;
/// C (строка 1051): `#define DBG_CONTINUE 0x00010002`.
pub const DBG_CONTINUE: i64 = 0x00010002;
/// C (строка 1052): `#define DBG_TERMINATE_THREAD 0x40010003`.
pub const DBG_TERMINATE_THREAD: i64 = 0x40010003;
/// C (строка 1053): `#define DBG_TERMINATE_PROCESS 0x40010004`.
pub const DBG_TERMINATE_PROCESS: i64 = 0x40010004;
/// C (строка 1054): `#define DBG_CONTROL_C 0x40010005`.
pub const DBG_CONTROL_C: i64 = 0x40010005;
/// C (строка 1055): `#define DBG_CONTROL_BREAK 0x40010008`.
pub const DBG_CONTROL_BREAK: i64 = 0x40010008;
/// C (строка 1056): `#define DBG_EXCEPTION_NOT_HANDLED 0x80010001`.
pub const DBG_EXCEPTION_NOT_HANDLED: i64 = 0x80010001;
/// C (строка 1113): `#define IMAGE_DOS_SIGNATURE 0x5A4D`.
pub const IMAGE_DOS_SIGNATURE: i64 = 0x5A4D;
/// C (строка 1114): `#define IMAGE_OS2_SIGNATURE 0x454E`.
pub const IMAGE_OS2_SIGNATURE: i64 = 0x454E;
/// C (строка 1115): `#define IMAGE_OS2_SIGNATURE_LE 0x454C`.
pub const IMAGE_OS2_SIGNATURE_LE: i64 = 0x454C;
/// C (строка 1116): `#define IMAGE_OS2_SIGNATURE_LX 0x584C`.
pub const IMAGE_OS2_SIGNATURE_LX: i64 = 0x584C;
/// C (строка 1117): `#define IMAGE_VXD_SIGNATURE 0x454C`.
pub const IMAGE_VXD_SIGNATURE: i64 = 0x454C;
/// C (строка 1118): `#define IMAGE_NT_SIGNATURE 0x00004550`.
pub const IMAGE_NT_SIGNATURE: i64 = 0x00004550;
/// C (строка 1216): `#define IMAGE_FILE_RELOCS_STRIPPED 0x0001`.
pub const IMAGE_FILE_RELOCS_STRIPPED: i64 = 0x0001;
/// C (строка 1217): `#define IMAGE_FILE_EXECUTABLE_IMAGE 0x0002`.
pub const IMAGE_FILE_EXECUTABLE_IMAGE: i64 = 0x0002;
/// C (строка 1218): `#define IMAGE_FILE_LINE_NUMS_STRIPPED 0x0004`.
pub const IMAGE_FILE_LINE_NUMS_STRIPPED: i64 = 0x0004;
/// C (строка 1219): `#define IMAGE_FILE_LOCAL_SYMS_STRIPPED 0x0008`.
pub const IMAGE_FILE_LOCAL_SYMS_STRIPPED: i64 = 0x0008;
/// C (строка 1220): `#define IMAGE_FILE_16BIT_MACHINE 0x0040`.
pub const IMAGE_FILE_16BIT_MACHINE: i64 = 0x0040;
/// C (строка 1221): `#define IMAGE_FILE_BYTES_REVERSED_LO 0x0080`.
pub const IMAGE_FILE_BYTES_REVERSED_LO: i64 = 0x0080;
/// C (строка 1222): `#define IMAGE_FILE_32BIT_MACHINE 0x0100`.
pub const IMAGE_FILE_32BIT_MACHINE: i64 = 0x0100;
/// C (строка 1223): `#define IMAGE_FILE_DEBUG_STRIPPED 0x0200`.
pub const IMAGE_FILE_DEBUG_STRIPPED: i64 = 0x0200;
/// C (строка 1224): `#define IMAGE_FILE_SYSTEM 0x1000`.
pub const IMAGE_FILE_SYSTEM: i64 = 0x1000;
/// C (строка 1225): `#define IMAGE_FILE_DLL 0x2000`.
pub const IMAGE_FILE_DLL: i64 = 0x2000;
/// C (строка 1226): `#define IMAGE_FILE_BYTES_REVERSED_HI 0x8000`.
pub const IMAGE_FILE_BYTES_REVERSED_HI: i64 = 0x8000;
/// C (строка 1229): `#define IMAGE_FILE_MACHINE_UNKNOWN 0`.
pub const IMAGE_FILE_MACHINE_UNKNOWN: i64 = 0;
/// C (строка 1230): `#define IMAGE_FILE_MACHINE_I860 0x14d`.
pub const IMAGE_FILE_MACHINE_I860: i64 = 0x14d;
/// C (строка 1231): `#define IMAGE_FILE_MACHINE_I386 0x14c`.
pub const IMAGE_FILE_MACHINE_I386: i64 = 0x14c;
/// C (строка 1232): `#define IMAGE_FILE_MACHINE_R3000 0x162`.
pub const IMAGE_FILE_MACHINE_R3000: i64 = 0x162;
/// C (строка 1233): `#define IMAGE_FILE_MACHINE_R4000 0x166`.
pub const IMAGE_FILE_MACHINE_R4000: i64 = 0x166;
/// C (строка 1234): `#define IMAGE_FILE_MACHINE_R10000 0x168`.
pub const IMAGE_FILE_MACHINE_R10000: i64 = 0x168;
/// C (строка 1235): `#define IMAGE_FILE_MACHINE_ALPHA 0x184`.
pub const IMAGE_FILE_MACHINE_ALPHA: i64 = 0x184;
/// C (строка 1236): `#define IMAGE_FILE_MACHINE_POWERPC 0x1F0`.
pub const IMAGE_FILE_MACHINE_POWERPC: i64 = 0x1F0;
/// C (строка 1238): `#define IMAGE_SIZEOF_FILE_HEADER 20`.
pub const IMAGE_SIZEOF_FILE_HEADER: i64 = 20;
/// C (строка 1241): `#define IMAGE_NT_OPTIONAL_HDR_MAGIC 0x10b`.
pub const IMAGE_NT_OPTIONAL_HDR_MAGIC: i64 = 0x10b;
/// C (строка 1242): `#define IMAGE_ROM_OPTIONAL_HDR_MAGIC 0x107`.
pub const IMAGE_ROM_OPTIONAL_HDR_MAGIC: i64 = 0x107;
/// C (строка 1245): `#define IMAGE_FILE_EXPORT_DIRECTORY 0`.
pub const IMAGE_FILE_EXPORT_DIRECTORY: i64 = 0;
/// C (строка 1246): `#define IMAGE_FILE_IMPORT_DIRECTORY 1`.
pub const IMAGE_FILE_IMPORT_DIRECTORY: i64 = 1;
/// C (строка 1247): `#define IMAGE_FILE_RESOURCE_DIRECTORY 2`.
pub const IMAGE_FILE_RESOURCE_DIRECTORY: i64 = 2;
/// C (строка 1248): `#define IMAGE_FILE_EXCEPTION_DIRECTORY 3`.
pub const IMAGE_FILE_EXCEPTION_DIRECTORY: i64 = 3;
/// C (строка 1249): `#define IMAGE_FILE_SECURITY_DIRECTORY 4`.
pub const IMAGE_FILE_SECURITY_DIRECTORY: i64 = 4;
/// C (строка 1250): `#define IMAGE_FILE_BASE_RELOCATION_TABLE 5`.
pub const IMAGE_FILE_BASE_RELOCATION_TABLE: i64 = 5;
/// C (строка 1251): `#define IMAGE_FILE_DEBUG_DIRECTORY 6`.
pub const IMAGE_FILE_DEBUG_DIRECTORY: i64 = 6;
/// C (строка 1252): `#define IMAGE_FILE_DESCRIPTION_STRING 7`.
pub const IMAGE_FILE_DESCRIPTION_STRING: i64 = 7;
/// C (строка 1253): `#define IMAGE_FILE_MACHINE_VALUE 8`.
pub const IMAGE_FILE_MACHINE_VALUE: i64 = 8;
/// C (строка 1254): `#define IMAGE_FILE_THREAD_LOCAL_STORAGE 9`.
pub const IMAGE_FILE_THREAD_LOCAL_STORAGE: i64 = 9;
/// C (строка 1255): `#define IMAGE_FILE_CALLBACK_DIRECTORY 10`.
pub const IMAGE_FILE_CALLBACK_DIRECTORY: i64 = 10;
/// C (строка 1259): `#define IMAGE_DIRECTORY_ENTRY_EXPORT 0`.
pub const IMAGE_DIRECTORY_ENTRY_EXPORT: i64 = 0;
/// C (строка 1260): `#define IMAGE_DIRECTORY_ENTRY_IMPORT 1`.
pub const IMAGE_DIRECTORY_ENTRY_IMPORT: i64 = 1;
/// C (строка 1261): `#define IMAGE_DIRECTORY_ENTRY_RESOURCE 2`.
pub const IMAGE_DIRECTORY_ENTRY_RESOURCE: i64 = 2;
/// C (строка 1262): `#define IMAGE_DIRECTORY_ENTRY_EXCEPTION 3`.
pub const IMAGE_DIRECTORY_ENTRY_EXCEPTION: i64 = 3;
/// C (строка 1263): `#define IMAGE_DIRECTORY_ENTRY_SECURITY 4`.
pub const IMAGE_DIRECTORY_ENTRY_SECURITY: i64 = 4;
/// C (строка 1264): `#define IMAGE_DIRECTORY_ENTRY_BASERELOC 5`.
pub const IMAGE_DIRECTORY_ENTRY_BASERELOC: i64 = 5;
/// C (строка 1265): `#define IMAGE_DIRECTORY_ENTRY_DEBUG 6`.
pub const IMAGE_DIRECTORY_ENTRY_DEBUG: i64 = 6;
/// C (строка 1266): `#define IMAGE_DIRECTORY_ENTRY_COPYRIGHT 7`.
pub const IMAGE_DIRECTORY_ENTRY_COPYRIGHT: i64 = 7;
/// C (строка 1267): `#define IMAGE_DIRECTORY_ENTRY_GLOBALPTR 8`.
pub const IMAGE_DIRECTORY_ENTRY_GLOBALPTR: i64 = 8;
/// C (строка 1268): `#define IMAGE_DIRECTORY_ENTRY_TLS 9`.
pub const IMAGE_DIRECTORY_ENTRY_TLS: i64 = 9;
/// C (строка 1269): `#define IMAGE_DIRECTORY_ENTRY_LOAD_CONFIG 10`.
pub const IMAGE_DIRECTORY_ENTRY_LOAD_CONFIG: i64 = 10;
/// C (строка 1270): `#define IMAGE_DIRECTORY_ENTRY_BOUND_IMPORT 11`.
pub const IMAGE_DIRECTORY_ENTRY_BOUND_IMPORT: i64 = 11;
/// C (строка 1271): `#define IMAGE_DIRECTORY_ENTRY_IAT 12`.
pub const IMAGE_DIRECTORY_ENTRY_IAT: i64 = 12;
/// C (строка 1272): `#define IMAGE_DIRECTORY_ENTRY_DELAY_IMPORT 13`.
pub const IMAGE_DIRECTORY_ENTRY_DELAY_IMPORT: i64 = 13;
/// C (строка 1273): `#define IMAGE_DIRECTORY_ENTRY_COM_DESCRIPTOR 14`.
pub const IMAGE_DIRECTORY_ENTRY_COM_DESCRIPTOR: i64 = 14;
/// C (строка 1277): `#define IMAGE_SUBSYSTEM_UNKNOWN 0`.
pub const IMAGE_SUBSYSTEM_UNKNOWN: i64 = 0;
/// C (строка 1278): `#define IMAGE_SUBSYSTEM_NATIVE 1`.
pub const IMAGE_SUBSYSTEM_NATIVE: i64 = 1;
/// C (строка 1279): `#define IMAGE_SUBSYSTEM_WINDOWS_GUI 2`.
pub const IMAGE_SUBSYSTEM_WINDOWS_GUI: i64 = 2;
/// C (строка 1280): `#define IMAGE_SUBSYSTEM_WINDOWS_CUI 3`.
pub const IMAGE_SUBSYSTEM_WINDOWS_CUI: i64 = 3;
/// C (строка 1281): `#define IMAGE_SUBSYSTEM_OS2_CUI 5`.
pub const IMAGE_SUBSYSTEM_OS2_CUI: i64 = 5;
/// C (строка 1282): `#define IMAGE_SUBSYSTEM_POSIX_CUI 7`.
pub const IMAGE_SUBSYSTEM_POSIX_CUI: i64 = 7;
/// C (строка 1299): `#define IMAGE_NUMBEROF_DIRECTORY_ENTRIES 16`.
pub const IMAGE_NUMBEROF_DIRECTORY_ENTRIES: i64 = 16;
/// C (строка 1347): `#define IMAGE_SIZEOF_SHORT_NAME 8`.
pub const IMAGE_SIZEOF_SHORT_NAME: i64 = 8;
/// C (строка 1365): `#define IMAGE_SIZEOF_SECTION_HEADER 40`.
pub const IMAGE_SIZEOF_SECTION_HEADER: i64 = 40;
/// C (строка 1379): `#define IMAGE_SCN_CNT_CODE 0x00000020`.
pub const IMAGE_SCN_CNT_CODE: i64 = 0x00000020;
/// C (строка 1380): `#define IMAGE_SCN_CNT_INITIALIZED_DATA 0x00000040`.
pub const IMAGE_SCN_CNT_INITIALIZED_DATA: i64 = 0x00000040;
/// C (строка 1381): `#define IMAGE_SCN_CNT_UNINITIALIZED_DATA 0x00000080`.
pub const IMAGE_SCN_CNT_UNINITIALIZED_DATA: i64 = 0x00000080;
/// C (строка 1383): `#define IMAGE_SCN_LNK_OTHER 0x00000100`.
pub const IMAGE_SCN_LNK_OTHER: i64 = 0x00000100;
/// C (строка 1384): `#define IMAGE_SCN_LNK_INFO 0x00000200`.
pub const IMAGE_SCN_LNK_INFO: i64 = 0x00000200;
/// C (строка 1386): `#define IMAGE_SCN_LNK_REMOVE 0x00000800`.
pub const IMAGE_SCN_LNK_REMOVE: i64 = 0x00000800;
/// C (строка 1387): `#define IMAGE_SCN_LNK_COMDAT 0x00001000`.
pub const IMAGE_SCN_LNK_COMDAT: i64 = 0x00001000;
/// C (строка 1391): `#define IMAGE_SCN_MEM_FARDATA 0x00008000`.
pub const IMAGE_SCN_MEM_FARDATA: i64 = 0x00008000;
/// C (строка 1394): `#define IMAGE_SCN_MEM_PURGEABLE 0x00020000`.
pub const IMAGE_SCN_MEM_PURGEABLE: i64 = 0x00020000;
/// C (строка 1395): `#define IMAGE_SCN_MEM_16BIT 0x00020000`.
pub const IMAGE_SCN_MEM_16BIT: i64 = 0x00020000;
/// C (строка 1396): `#define IMAGE_SCN_MEM_LOCKED 0x00040000`.
pub const IMAGE_SCN_MEM_LOCKED: i64 = 0x00040000;
/// C (строка 1397): `#define IMAGE_SCN_MEM_PRELOAD 0x00080000`.
pub const IMAGE_SCN_MEM_PRELOAD: i64 = 0x00080000;
/// C (строка 1399): `#define IMAGE_SCN_ALIGN_1BYTES 0x00100000`.
pub const IMAGE_SCN_ALIGN_1BYTES: i64 = 0x00100000;
/// C (строка 1400): `#define IMAGE_SCN_ALIGN_2BYTES 0x00200000`.
pub const IMAGE_SCN_ALIGN_2BYTES: i64 = 0x00200000;
/// C (строка 1401): `#define IMAGE_SCN_ALIGN_4BYTES 0x00300000`.
pub const IMAGE_SCN_ALIGN_4BYTES: i64 = 0x00300000;
/// C (строка 1402): `#define IMAGE_SCN_ALIGN_8BYTES 0x00400000`.
pub const IMAGE_SCN_ALIGN_8BYTES: i64 = 0x00400000;
/// C (строка 1403): `#define IMAGE_SCN_ALIGN_16BYTES 0x00500000`.
pub const IMAGE_SCN_ALIGN_16BYTES: i64 = 0x00500000;
/// C (строка 1404): `#define IMAGE_SCN_ALIGN_32BYTES 0x00600000`.
pub const IMAGE_SCN_ALIGN_32BYTES: i64 = 0x00600000;
/// C (строка 1405): `#define IMAGE_SCN_ALIGN_64BYTES 0x00700000`.
pub const IMAGE_SCN_ALIGN_64BYTES: i64 = 0x00700000;
/// C (строка 1408): `#define IMAGE_SCN_LNK_NRELOC_OVFL 0x01000000`.
pub const IMAGE_SCN_LNK_NRELOC_OVFL: i64 = 0x01000000;
/// C (строка 1411): `#define IMAGE_SCN_MEM_DISCARDABLE 0x02000000`.
pub const IMAGE_SCN_MEM_DISCARDABLE: i64 = 0x02000000;
/// C (строка 1412): `#define IMAGE_SCN_MEM_NOT_CACHED 0x04000000`.
pub const IMAGE_SCN_MEM_NOT_CACHED: i64 = 0x04000000;
/// C (строка 1413): `#define IMAGE_SCN_MEM_NOT_PAGED 0x08000000`.
pub const IMAGE_SCN_MEM_NOT_PAGED: i64 = 0x08000000;
/// C (строка 1414): `#define IMAGE_SCN_MEM_SHARED 0x10000000`.
pub const IMAGE_SCN_MEM_SHARED: i64 = 0x10000000;
/// C (строка 1415): `#define IMAGE_SCN_MEM_EXECUTE 0x20000000`.
pub const IMAGE_SCN_MEM_EXECUTE: i64 = 0x20000000;
/// C (строка 1416): `#define IMAGE_SCN_MEM_READ 0x40000000`.
pub const IMAGE_SCN_MEM_READ: i64 = 0x40000000;
/// C (строка 1417): `#define IMAGE_SCN_MEM_WRITE 0x80000000`.
pub const IMAGE_SCN_MEM_WRITE: i64 = 0x80000000;
/// C (строка 1438): `#define IMAGE_SIZEOF_SYMBOL 18`.
pub const IMAGE_SIZEOF_SYMBOL: i64 = 18;
/// C (строка 1449): `#define IMAGE_SIZEOF_LINENUMBER 6`.
pub const IMAGE_SIZEOF_LINENUMBER: i64 = 6;
/// C (строка 1486): `#define IMAGE_SIZEOF_AUX_SYMBOL 18`.
pub const IMAGE_SIZEOF_AUX_SYMBOL: i64 = 18;
/// C (строка 1490): `#define IMAGE_SYM_UNDEFINED (SHORT)0`.
pub const IMAGE_SYM_UNDEFINED: i16 = (0) as i16;
/// C (строка 1491): `#define IMAGE_SYM_ABSOLUTE (SHORT)-1`.
pub const IMAGE_SYM_ABSOLUTE: i16 = (-1i32) as i16;
/// C (строка 1492): `#define IMAGE_SYM_DEBUG (SHORT)-2`.
pub const IMAGE_SYM_DEBUG: i16 = (-2i32) as i16;
/// C (строка 1494): `#define IMAGE_SYM_TYPE_NULL 0x0000`.
pub const IMAGE_SYM_TYPE_NULL: i64 = 0x0000;
/// C (строка 1495): `#define IMAGE_SYM_TYPE_VOID 0x0001`.
pub const IMAGE_SYM_TYPE_VOID: i64 = 0x0001;
/// C (строка 1496): `#define IMAGE_SYM_TYPE_CHAR 0x0002`.
pub const IMAGE_SYM_TYPE_CHAR: i64 = 0x0002;
/// C (строка 1497): `#define IMAGE_SYM_TYPE_SHORT 0x0003`.
pub const IMAGE_SYM_TYPE_SHORT: i64 = 0x0003;
/// C (строка 1498): `#define IMAGE_SYM_TYPE_INT 0x0004`.
pub const IMAGE_SYM_TYPE_INT: i64 = 0x0004;
/// C (строка 1499): `#define IMAGE_SYM_TYPE_LONG 0x0005`.
pub const IMAGE_SYM_TYPE_LONG: i64 = 0x0005;
/// C (строка 1500): `#define IMAGE_SYM_TYPE_FLOAT 0x0006`.
pub const IMAGE_SYM_TYPE_FLOAT: i64 = 0x0006;
/// C (строка 1501): `#define IMAGE_SYM_TYPE_DOUBLE 0x0007`.
pub const IMAGE_SYM_TYPE_DOUBLE: i64 = 0x0007;
/// C (строка 1502): `#define IMAGE_SYM_TYPE_STRUCT 0x0008`.
pub const IMAGE_SYM_TYPE_STRUCT: i64 = 0x0008;
/// C (строка 1503): `#define IMAGE_SYM_TYPE_UNION 0x0009`.
pub const IMAGE_SYM_TYPE_UNION: i64 = 0x0009;
/// C (строка 1504): `#define IMAGE_SYM_TYPE_ENUM 0x000A`.
pub const IMAGE_SYM_TYPE_ENUM: i64 = 0x000A;
/// C (строка 1505): `#define IMAGE_SYM_TYPE_MOE 0x000B`.
pub const IMAGE_SYM_TYPE_MOE: i64 = 0x000B;
/// C (строка 1506): `#define IMAGE_SYM_TYPE_BYTE 0x000C`.
pub const IMAGE_SYM_TYPE_BYTE: i64 = 0x000C;
/// C (строка 1507): `#define IMAGE_SYM_TYPE_WORD 0x000D`.
pub const IMAGE_SYM_TYPE_WORD: i64 = 0x000D;
/// C (строка 1508): `#define IMAGE_SYM_TYPE_UINT 0x000E`.
pub const IMAGE_SYM_TYPE_UINT: i64 = 0x000E;
/// C (строка 1509): `#define IMAGE_SYM_TYPE_DWORD 0x000F`.
pub const IMAGE_SYM_TYPE_DWORD: i64 = 0x000F;
/// C (строка 1510): `#define IMAGE_SYM_TYPE_PCODE 0x8000`.
pub const IMAGE_SYM_TYPE_PCODE: i64 = 0x8000;
/// C (строка 1512): `#define IMAGE_SYM_DTYPE_NULL 0`.
pub const IMAGE_SYM_DTYPE_NULL: i64 = 0;
/// C (строка 1513): `#define IMAGE_SYM_DTYPE_POINTER 1`.
pub const IMAGE_SYM_DTYPE_POINTER: i64 = 1;
/// C (строка 1514): `#define IMAGE_SYM_DTYPE_FUNCTION 2`.
pub const IMAGE_SYM_DTYPE_FUNCTION: i64 = 2;
/// C (строка 1515): `#define IMAGE_SYM_DTYPE_ARRAY 3`.
pub const IMAGE_SYM_DTYPE_ARRAY: i64 = 3;
/// C (строка 1517): `#define IMAGE_SYM_CLASS_END_OF_FUNCTION (BYTE )-1`.
pub const IMAGE_SYM_CLASS_END_OF_FUNCTION: u8 = (-1i32) as u8;
/// C (строка 1518): `#define IMAGE_SYM_CLASS_NULL 0x0000`.
pub const IMAGE_SYM_CLASS_NULL: i64 = 0x0000;
/// C (строка 1519): `#define IMAGE_SYM_CLASS_AUTOMATIC 0x0001`.
pub const IMAGE_SYM_CLASS_AUTOMATIC: i64 = 0x0001;
/// C (строка 1520): `#define IMAGE_SYM_CLASS_EXTERNAL 0x0002`.
pub const IMAGE_SYM_CLASS_EXTERNAL: i64 = 0x0002;
/// C (строка 1521): `#define IMAGE_SYM_CLASS_STATIC 0x0003`.
pub const IMAGE_SYM_CLASS_STATIC: i64 = 0x0003;
/// C (строка 1522): `#define IMAGE_SYM_CLASS_REGISTER 0x0004`.
pub const IMAGE_SYM_CLASS_REGISTER: i64 = 0x0004;
/// C (строка 1523): `#define IMAGE_SYM_CLASS_EXTERNAL_DEF 0x0005`.
pub const IMAGE_SYM_CLASS_EXTERNAL_DEF: i64 = 0x0005;
/// C (строка 1524): `#define IMAGE_SYM_CLASS_LABEL 0x0006`.
pub const IMAGE_SYM_CLASS_LABEL: i64 = 0x0006;
/// C (строка 1525): `#define IMAGE_SYM_CLASS_UNDEFINED_LABEL 0x0007`.
pub const IMAGE_SYM_CLASS_UNDEFINED_LABEL: i64 = 0x0007;
/// C (строка 1526): `#define IMAGE_SYM_CLASS_MEMBER_OF_STRUCT 0x0008`.
pub const IMAGE_SYM_CLASS_MEMBER_OF_STRUCT: i64 = 0x0008;
/// C (строка 1527): `#define IMAGE_SYM_CLASS_ARGUMENT 0x0009`.
pub const IMAGE_SYM_CLASS_ARGUMENT: i64 = 0x0009;
/// C (строка 1528): `#define IMAGE_SYM_CLASS_STRUCT_TAG 0x000A`.
pub const IMAGE_SYM_CLASS_STRUCT_TAG: i64 = 0x000A;
/// C (строка 1529): `#define IMAGE_SYM_CLASS_MEMBER_OF_UNION 0x000B`.
pub const IMAGE_SYM_CLASS_MEMBER_OF_UNION: i64 = 0x000B;
/// C (строка 1530): `#define IMAGE_SYM_CLASS_UNION_TAG 0x000C`.
pub const IMAGE_SYM_CLASS_UNION_TAG: i64 = 0x000C;
/// C (строка 1531): `#define IMAGE_SYM_CLASS_TYPE_DEFINITION 0x000D`.
pub const IMAGE_SYM_CLASS_TYPE_DEFINITION: i64 = 0x000D;
/// C (строка 1532): `#define IMAGE_SYM_CLASS_UNDEFINED_STATIC 0x000E`.
pub const IMAGE_SYM_CLASS_UNDEFINED_STATIC: i64 = 0x000E;
/// C (строка 1533): `#define IMAGE_SYM_CLASS_ENUM_TAG 0x000F`.
pub const IMAGE_SYM_CLASS_ENUM_TAG: i64 = 0x000F;
/// C (строка 1534): `#define IMAGE_SYM_CLASS_MEMBER_OF_ENUM 0x0010`.
pub const IMAGE_SYM_CLASS_MEMBER_OF_ENUM: i64 = 0x0010;
/// C (строка 1535): `#define IMAGE_SYM_CLASS_REGISTER_PARAM 0x0011`.
pub const IMAGE_SYM_CLASS_REGISTER_PARAM: i64 = 0x0011;
/// C (строка 1536): `#define IMAGE_SYM_CLASS_BIT_FIELD 0x0012`.
pub const IMAGE_SYM_CLASS_BIT_FIELD: i64 = 0x0012;
/// C (строка 1538): `#define IMAGE_SYM_CLASS_FAR_EXTERNAL 0x0044`.
pub const IMAGE_SYM_CLASS_FAR_EXTERNAL: i64 = 0x0044;
/// C (строка 1539): `#define IMAGE_SYM_CLASS_BLOCK 0x0064`.
pub const IMAGE_SYM_CLASS_BLOCK: i64 = 0x0064;
/// C (строка 1540): `#define IMAGE_SYM_CLASS_FUNCTION 0x0065`.
pub const IMAGE_SYM_CLASS_FUNCTION: i64 = 0x0065;
/// C (строка 1541): `#define IMAGE_SYM_CLASS_END_OF_STRUCT 0x0066`.
pub const IMAGE_SYM_CLASS_END_OF_STRUCT: i64 = 0x0066;
/// C (строка 1542): `#define IMAGE_SYM_CLASS_FILE 0x0067`.
pub const IMAGE_SYM_CLASS_FILE: i64 = 0x0067;
/// C (строка 1543): `#define IMAGE_SYM_CLASS_SECTION 0x0068`.
pub const IMAGE_SYM_CLASS_SECTION: i64 = 0x0068;
/// C (строка 1544): `#define IMAGE_SYM_CLASS_WEAK_EXTERNAL 0x0069`.
pub const IMAGE_SYM_CLASS_WEAK_EXTERNAL: i64 = 0x0069;
/// C (строка 1546): `#define N_BTMASK 0x000F`.
pub const N_BTMASK: i64 = 0x000F;
/// C (строка 1547): `#define N_TMASK 0x0030`.
pub const N_TMASK: i64 = 0x0030;
/// C (строка 1548): `#define N_TMASK1 0x00C0`.
pub const N_TMASK1: i64 = 0x00C0;
/// C (строка 1549): `#define N_TMASK2 0x00F0`.
pub const N_TMASK2: i64 = 0x00F0;
/// C (строка 1550): `#define N_BTSHFT 4`.
pub const N_BTSHFT: i64 = 4;
/// C (строка 1551): `#define N_TSHIFT 2`.
pub const N_TSHIFT: i64 = 2;
/// C (строка 1578): `#define IMAGE_COMDAT_SELECT_NODUPLICATES 1`.
pub const IMAGE_COMDAT_SELECT_NODUPLICATES: i64 = 1;
/// C (строка 1579): `#define IMAGE_COMDAT_SELECT_ANY 2`.
pub const IMAGE_COMDAT_SELECT_ANY: i64 = 2;
/// C (строка 1580): `#define IMAGE_COMDAT_SELECT_SAME_SIZE 3`.
pub const IMAGE_COMDAT_SELECT_SAME_SIZE: i64 = 3;
/// C (строка 1581): `#define IMAGE_COMDAT_SELECT_EXACT_MATCH 4`.
pub const IMAGE_COMDAT_SELECT_EXACT_MATCH: i64 = 4;
/// C (строка 1582): `#define IMAGE_COMDAT_SELECT_ASSOCIATIVE 5`.
pub const IMAGE_COMDAT_SELECT_ASSOCIATIVE: i64 = 5;
/// C (строка 1583): `#define IMAGE_COMDAT_SELECT_LARGEST 6`.
pub const IMAGE_COMDAT_SELECT_LARGEST: i64 = 6;
/// C (строка 1584): `#define IMAGE_COMDAT_SELECT_NEWEST 7`.
pub const IMAGE_COMDAT_SELECT_NEWEST: i64 = 7;
/// C (строка 1586): `#define IMAGE_WEAK_EXTERN_SEARCH_NOLIBRARY 1`.
pub const IMAGE_WEAK_EXTERN_SEARCH_NOLIBRARY: i64 = 1;
/// C (строка 1587): `#define IMAGE_WEAK_EXTERN_SEARCH_LIBRARY 2`.
pub const IMAGE_WEAK_EXTERN_SEARCH_LIBRARY: i64 = 2;
/// C (строка 1588): `#define IMAGE_WEAK_EXTERN_SEARCH_ALIAS 3`.
pub const IMAGE_WEAK_EXTERN_SEARCH_ALIAS: i64 = 3;
/// C (строка 1642): `#define IMAGE_ORDINAL_FLAG 0x80000000`.
pub const IMAGE_ORDINAL_FLAG: i64 = 0x80000000;
/// C (строка 1679): `#define IMAGE_SIZEOF_RELOCATION 10`.
pub const IMAGE_SIZEOF_RELOCATION: i64 = 10;
/// C (строка 1682): `#define IMAGE_REL_BASED_ABSOLUTE 0`.
pub const IMAGE_REL_BASED_ABSOLUTE: i64 = 0;
/// C (строка 1683): `#define IMAGE_REL_BASED_HIGH 1`.
pub const IMAGE_REL_BASED_HIGH: i64 = 1;
/// C (строка 1684): `#define IMAGE_REL_BASED_LOW 2`.
pub const IMAGE_REL_BASED_LOW: i64 = 2;
/// C (строка 1685): `#define IMAGE_REL_BASED_HIGHLOW 3`.
pub const IMAGE_REL_BASED_HIGHLOW: i64 = 3;
/// C (строка 1686): `#define IMAGE_REL_BASED_HIGHADJ 4`.
pub const IMAGE_REL_BASED_HIGHADJ: i64 = 4;
/// C (строка 1687): `#define IMAGE_REL_BASED_MIPS_JMPADDR 5`.
pub const IMAGE_REL_BASED_MIPS_JMPADDR: i64 = 5;
/// C (строка 1688): `#define IMAGE_REL_BASED_SECTION 6`.
pub const IMAGE_REL_BASED_SECTION: i64 = 6;
/// C (строка 1689): `#define IMAGE_REL_BASED_REL 7`.
pub const IMAGE_REL_BASED_REL: i64 = 7;
/// C (строка 1690): `#define IMAGE_REL_BASED_MIPS_JMPADDR16 9`.
pub const IMAGE_REL_BASED_MIPS_JMPADDR16: i64 = 9;
/// C (строка 1691): `#define IMAGE_REL_BASED_IA64_IMM64 9`.
pub const IMAGE_REL_BASED_IA64_IMM64: i64 = 9;
/// C (строка 1692): `#define IMAGE_REL_BASED_DIR64 10`.
pub const IMAGE_REL_BASED_DIR64: i64 = 10;
/// C (строка 1693): `#define IMAGE_REL_BASED_HIGH3ADJ 11`.
pub const IMAGE_REL_BASED_HIGH3ADJ: i64 = 11;
/// C (строка 1696): `#define IMAGE_REL_I386_ABSOLUTE 0`.
pub const IMAGE_REL_I386_ABSOLUTE: i64 = 0;
/// C (строка 1697): `#define IMAGE_REL_I386_DIR16 1`.
pub const IMAGE_REL_I386_DIR16: i64 = 1;
/// C (строка 1698): `#define IMAGE_REL_I386_REL16 2`.
pub const IMAGE_REL_I386_REL16: i64 = 2;
/// C (строка 1699): `#define IMAGE_REL_I386_DIR32 6`.
pub const IMAGE_REL_I386_DIR32: i64 = 6;
/// C (строка 1700): `#define IMAGE_REL_I386_DIR32NB 7`.
pub const IMAGE_REL_I386_DIR32NB: i64 = 7;
/// C (строка 1701): `#define IMAGE_REL_I386_SEG12 9`.
pub const IMAGE_REL_I386_SEG12: i64 = 9;
/// C (строка 1702): `#define IMAGE_REL_I386_SECTION 10`.
pub const IMAGE_REL_I386_SECTION: i64 = 10;
/// C (строка 1703): `#define IMAGE_REL_I386_SECREL 11`.
pub const IMAGE_REL_I386_SECREL: i64 = 11;
/// C (строка 1704): `#define IMAGE_REL_I386_REL32 20`.
pub const IMAGE_REL_I386_REL32: i64 = 20;
/// C (строка 1707): `#define IMAGE_REL_MIPS_ABSOLUTE 0x0000`.
pub const IMAGE_REL_MIPS_ABSOLUTE: i64 = 0x0000;
/// C (строка 1708): `#define IMAGE_REL_MIPS_REFHALF 0x0001`.
pub const IMAGE_REL_MIPS_REFHALF: i64 = 0x0001;
/// C (строка 1709): `#define IMAGE_REL_MIPS_REFWORD 0x0002`.
pub const IMAGE_REL_MIPS_REFWORD: i64 = 0x0002;
/// C (строка 1710): `#define IMAGE_REL_MIPS_JMPADDR 0x0003`.
pub const IMAGE_REL_MIPS_JMPADDR: i64 = 0x0003;
/// C (строка 1711): `#define IMAGE_REL_MIPS_REFHI 0x0004`.
pub const IMAGE_REL_MIPS_REFHI: i64 = 0x0004;
/// C (строка 1712): `#define IMAGE_REL_MIPS_REFLO 0x0005`.
pub const IMAGE_REL_MIPS_REFLO: i64 = 0x0005;
/// C (строка 1713): `#define IMAGE_REL_MIPS_GPREL 0x0006`.
pub const IMAGE_REL_MIPS_GPREL: i64 = 0x0006;
/// C (строка 1714): `#define IMAGE_REL_MIPS_LITERAL 0x0007`.
pub const IMAGE_REL_MIPS_LITERAL: i64 = 0x0007;
/// C (строка 1715): `#define IMAGE_REL_MIPS_SECTION 0x000A`.
pub const IMAGE_REL_MIPS_SECTION: i64 = 0x000A;
/// C (строка 1716): `#define IMAGE_REL_MIPS_SECREL 0x000B`.
pub const IMAGE_REL_MIPS_SECREL: i64 = 0x000B;
/// C (строка 1717): `#define IMAGE_REL_MIPS_SECRELLO 0x000C`.
pub const IMAGE_REL_MIPS_SECRELLO: i64 = 0x000C;
/// C (строка 1718): `#define IMAGE_REL_MIPS_SECRELHI 0x000D`.
pub const IMAGE_REL_MIPS_SECRELHI: i64 = 0x000D;
/// C (строка 1719): `#define IMAGE_REL_MIPS_JMPADDR16 0x0010`.
pub const IMAGE_REL_MIPS_JMPADDR16: i64 = 0x0010;
/// C (строка 1720): `#define IMAGE_REL_MIPS_REFWORDNB 0x0022`.
pub const IMAGE_REL_MIPS_REFWORDNB: i64 = 0x0022;
/// C (строка 1721): `#define IMAGE_REL_MIPS_PAIR 0x0025`.
pub const IMAGE_REL_MIPS_PAIR: i64 = 0x0025;
/// C (строка 1724): `#define IMAGE_REL_ALPHA_ABSOLUTE 0x0000`.
pub const IMAGE_REL_ALPHA_ABSOLUTE: i64 = 0x0000;
/// C (строка 1725): `#define IMAGE_REL_ALPHA_REFLONG 0x0001`.
pub const IMAGE_REL_ALPHA_REFLONG: i64 = 0x0001;
/// C (строка 1726): `#define IMAGE_REL_ALPHA_REFQUAD 0x0002`.
pub const IMAGE_REL_ALPHA_REFQUAD: i64 = 0x0002;
/// C (строка 1727): `#define IMAGE_REL_ALPHA_GPREL 0x0003`.
pub const IMAGE_REL_ALPHA_GPREL: i64 = 0x0003;
/// C (строка 1728): `#define IMAGE_REL_ALPHA_LITERAL 0x0004`.
pub const IMAGE_REL_ALPHA_LITERAL: i64 = 0x0004;
/// C (строка 1729): `#define IMAGE_REL_ALPHA_LITUSE 0x0005`.
pub const IMAGE_REL_ALPHA_LITUSE: i64 = 0x0005;
/// C (строка 1730): `#define IMAGE_REL_ALPHA_GPDISP 0x0006`.
pub const IMAGE_REL_ALPHA_GPDISP: i64 = 0x0006;
/// C (строка 1731): `#define IMAGE_REL_ALPHA_BRADDR 0x0007`.
pub const IMAGE_REL_ALPHA_BRADDR: i64 = 0x0007;
/// C (строка 1732): `#define IMAGE_REL_ALPHA_HINT 0x0008`.
pub const IMAGE_REL_ALPHA_HINT: i64 = 0x0008;
/// C (строка 1733): `#define IMAGE_REL_ALPHA_INLINE_REFLONG 0x0009`.
pub const IMAGE_REL_ALPHA_INLINE_REFLONG: i64 = 0x0009;
/// C (строка 1734): `#define IMAGE_REL_ALPHA_REFHI 0x000A`.
pub const IMAGE_REL_ALPHA_REFHI: i64 = 0x000A;
/// C (строка 1735): `#define IMAGE_REL_ALPHA_REFLO 0x000B`.
pub const IMAGE_REL_ALPHA_REFLO: i64 = 0x000B;
/// C (строка 1736): `#define IMAGE_REL_ALPHA_PAIR 0x000C`.
pub const IMAGE_REL_ALPHA_PAIR: i64 = 0x000C;
/// C (строка 1737): `#define IMAGE_REL_ALPHA_MATCH 0x000D`.
pub const IMAGE_REL_ALPHA_MATCH: i64 = 0x000D;
/// C (строка 1738): `#define IMAGE_REL_ALPHA_SECTION 0x000E`.
pub const IMAGE_REL_ALPHA_SECTION: i64 = 0x000E;
/// C (строка 1739): `#define IMAGE_REL_ALPHA_SECREL 0x000F`.
pub const IMAGE_REL_ALPHA_SECREL: i64 = 0x000F;
/// C (строка 1740): `#define IMAGE_REL_ALPHA_REFLONGNB 0x0010`.
pub const IMAGE_REL_ALPHA_REFLONGNB: i64 = 0x0010;
/// C (строка 1741): `#define IMAGE_REL_ALPHA_SECRELLO 0x0011`.
pub const IMAGE_REL_ALPHA_SECRELLO: i64 = 0x0011;
/// C (строка 1742): `#define IMAGE_REL_ALPHA_SECRELHI 0x0012`.
pub const IMAGE_REL_ALPHA_SECRELHI: i64 = 0x0012;
/// C (строка 1743): `#define IMAGE_REL_ALPHA_REFQ3 0x0013`.
pub const IMAGE_REL_ALPHA_REFQ3: i64 = 0x0013;
/// C (строка 1744): `#define IMAGE_REL_ALPHA_REFQ2 0x0014`.
pub const IMAGE_REL_ALPHA_REFQ2: i64 = 0x0014;
/// C (строка 1745): `#define IMAGE_REL_ALPHA_REFQ1 0x0015`.
pub const IMAGE_REL_ALPHA_REFQ1: i64 = 0x0015;
/// C (строка 1746): `#define IMAGE_REL_ALPHA_GPRELLO 0x0016`.
pub const IMAGE_REL_ALPHA_GPRELLO: i64 = 0x0016;
/// C (строка 1747): `#define IMAGE_REL_ALPHA_GPRELHI 0x0017`.
pub const IMAGE_REL_ALPHA_GPRELHI: i64 = 0x0017;
/// C (строка 1750): `#define IMAGE_REL_PPC_ABSOLUTE 0x0000`.
pub const IMAGE_REL_PPC_ABSOLUTE: i64 = 0x0000;
/// C (строка 1751): `#define IMAGE_REL_PPC_ADDR64 0x0001`.
pub const IMAGE_REL_PPC_ADDR64: i64 = 0x0001;
/// C (строка 1752): `#define IMAGE_REL_PPC_ADDR 0x0002`.
pub const IMAGE_REL_PPC_ADDR: i64 = 0x0002;
/// C (строка 1753): `#define IMAGE_REL_PPC_ADDR24 0x0003`.
pub const IMAGE_REL_PPC_ADDR24: i64 = 0x0003;
/// C (строка 1754): `#define IMAGE_REL_PPC_ADDR16 0x0004`.
pub const IMAGE_REL_PPC_ADDR16: i64 = 0x0004;
/// C (строка 1755): `#define IMAGE_REL_PPC_ADDR14 0x0005`.
pub const IMAGE_REL_PPC_ADDR14: i64 = 0x0005;
/// C (строка 1756): `#define IMAGE_REL_PPC_REL24 0x0006`.
pub const IMAGE_REL_PPC_REL24: i64 = 0x0006;
/// C (строка 1757): `#define IMAGE_REL_PPC_REL14 0x0007`.
pub const IMAGE_REL_PPC_REL14: i64 = 0x0007;
/// C (строка 1758): `#define IMAGE_REL_PPC_TOCREL16 0x0008`.
pub const IMAGE_REL_PPC_TOCREL16: i64 = 0x0008;
/// C (строка 1759): `#define IMAGE_REL_PPC_TOCREL14 0x0009`.
pub const IMAGE_REL_PPC_TOCREL14: i64 = 0x0009;
/// C (строка 1760): `#define IMAGE_REL_PPC_ADDR32NB 0x000A`.
pub const IMAGE_REL_PPC_ADDR32NB: i64 = 0x000A;
/// C (строка 1761): `#define IMAGE_REL_PPC_SECREL 0x000B`.
pub const IMAGE_REL_PPC_SECREL: i64 = 0x000B;
/// C (строка 1762): `#define IMAGE_REL_PPC_SECTION 0x000C`.
pub const IMAGE_REL_PPC_SECTION: i64 = 0x000C;
/// C (строка 1763): `#define IMAGE_REL_PPC_IFGLUE 0x000D`.
pub const IMAGE_REL_PPC_IFGLUE: i64 = 0x000D;
/// C (строка 1764): `#define IMAGE_REL_PPC_IMGLUE 0x000E`.
pub const IMAGE_REL_PPC_IMGLUE: i64 = 0x000E;
/// C (строка 1765): `#define IMAGE_REL_PPC_SECREL16 0x000F`.
pub const IMAGE_REL_PPC_SECREL16: i64 = 0x000F;
/// C (строка 1766): `#define IMAGE_REL_PPC_REFHI 0x0010`.
pub const IMAGE_REL_PPC_REFHI: i64 = 0x0010;
/// C (строка 1767): `#define IMAGE_REL_PPC_REFLO 0x0011`.
pub const IMAGE_REL_PPC_REFLO: i64 = 0x0011;
/// C (строка 1768): `#define IMAGE_REL_PPC_PAIR 0x0012`.
pub const IMAGE_REL_PPC_PAIR: i64 = 0x0012;
/// C (строка 1769): `#define IMAGE_REL_PPC_SECRELLO 0x0013`.
pub const IMAGE_REL_PPC_SECRELLO: i64 = 0x0013;
/// C (строка 1770): `#define IMAGE_REL_PPC_SECRELHI 0x0014`.
pub const IMAGE_REL_PPC_SECRELHI: i64 = 0x0014;
/// C (строка 1771): `#define IMAGE_REL_PPC_GPREL 0x0015`.
pub const IMAGE_REL_PPC_GPREL: i64 = 0x0015;
/// C (строка 1772): `#define IMAGE_REL_PPC_TYPEMASK 0x00FF`.
pub const IMAGE_REL_PPC_TYPEMASK: i64 = 0x00FF;
/// C (строка 1774): `#define IMAGE_REL_PPC_NEG 0x0100`.
pub const IMAGE_REL_PPC_NEG: i64 = 0x0100;
/// C (строка 1775): `#define IMAGE_REL_PPC_BRTAKEN 0x0200`.
pub const IMAGE_REL_PPC_BRTAKEN: i64 = 0x0200;
/// C (строка 1776): `#define IMAGE_REL_PPC_BRNTAKEN 0x0400`.
pub const IMAGE_REL_PPC_BRNTAKEN: i64 = 0x0400;
/// C (строка 1777): `#define IMAGE_REL_PPC_TOCDEFN 0x0800`.
pub const IMAGE_REL_PPC_TOCDEFN: i64 = 0x0800;
/// C (строка 1780): `#define IMAGE_REL_SH3_ABSOLUTE 0x0000`.
pub const IMAGE_REL_SH3_ABSOLUTE: i64 = 0x0000;
/// C (строка 1781): `#define IMAGE_REL_SH3_DIRECT16 0x0001`.
pub const IMAGE_REL_SH3_DIRECT16: i64 = 0x0001;
/// C (строка 1782): `#define IMAGE_REL_SH3_DIRECT 0x0002`.
pub const IMAGE_REL_SH3_DIRECT: i64 = 0x0002;
/// C (строка 1783): `#define IMAGE_REL_SH3_DIRECT8 0x0003`.
pub const IMAGE_REL_SH3_DIRECT8: i64 = 0x0003;
/// C (строка 1784): `#define IMAGE_REL_SH3_DIRECT8_WORD 0x0004`.
pub const IMAGE_REL_SH3_DIRECT8_WORD: i64 = 0x0004;
/// C (строка 1785): `#define IMAGE_REL_SH3_DIRECT8_LONG 0x0005`.
pub const IMAGE_REL_SH3_DIRECT8_LONG: i64 = 0x0005;
/// C (строка 1786): `#define IMAGE_REL_SH3_DIRECT4 0x0006`.
pub const IMAGE_REL_SH3_DIRECT4: i64 = 0x0006;
/// C (строка 1787): `#define IMAGE_REL_SH3_DIRECT4_WORD 0x0007`.
pub const IMAGE_REL_SH3_DIRECT4_WORD: i64 = 0x0007;
/// C (строка 1788): `#define IMAGE_REL_SH3_DIRECT4_LONG 0x0008`.
pub const IMAGE_REL_SH3_DIRECT4_LONG: i64 = 0x0008;
/// C (строка 1789): `#define IMAGE_REL_SH3_PCREL8_WORD 0x0009`.
pub const IMAGE_REL_SH3_PCREL8_WORD: i64 = 0x0009;
/// C (строка 1790): `#define IMAGE_REL_SH3_PCREL8_LONG 0x000A`.
pub const IMAGE_REL_SH3_PCREL8_LONG: i64 = 0x000A;
/// C (строка 1791): `#define IMAGE_REL_SH3_PCREL12_WORD 0x000B`.
pub const IMAGE_REL_SH3_PCREL12_WORD: i64 = 0x000B;
/// C (строка 1792): `#define IMAGE_REL_SH3_STARTOF_SECTION 0x000C`.
pub const IMAGE_REL_SH3_STARTOF_SECTION: i64 = 0x000C;
/// C (строка 1793): `#define IMAGE_REL_SH3_SIZEOF_SECTION 0x000D`.
pub const IMAGE_REL_SH3_SIZEOF_SECTION: i64 = 0x000D;
/// C (строка 1794): `#define IMAGE_REL_SH3_SECTION 0x000E`.
pub const IMAGE_REL_SH3_SECTION: i64 = 0x000E;
/// C (строка 1795): `#define IMAGE_REL_SH3_SECREL 0x000F`.
pub const IMAGE_REL_SH3_SECREL: i64 = 0x000F;
/// C (строка 1796): `#define IMAGE_REL_SH3_DIRECT32_NB 0x0010`.
pub const IMAGE_REL_SH3_DIRECT32_NB: i64 = 0x0010;
/// C (строка 1799): `#define IMAGE_REL_ARM_ABSOLUTE 0x0000`.
pub const IMAGE_REL_ARM_ABSOLUTE: i64 = 0x0000;
/// C (строка 1800): `#define IMAGE_REL_ARM_ADDR 0x0001`.
pub const IMAGE_REL_ARM_ADDR: i64 = 0x0001;
/// C (строка 1801): `#define IMAGE_REL_ARM_ADDR32NB 0x0002`.
pub const IMAGE_REL_ARM_ADDR32NB: i64 = 0x0002;
/// C (строка 1802): `#define IMAGE_REL_ARM_BRANCH24 0x0003`.
pub const IMAGE_REL_ARM_BRANCH24: i64 = 0x0003;
/// C (строка 1803): `#define IMAGE_REL_ARM_BRANCH11 0x0004`.
pub const IMAGE_REL_ARM_BRANCH11: i64 = 0x0004;
/// C (строка 1804): `#define IMAGE_REL_ARM_SECTION 0x000E`.
pub const IMAGE_REL_ARM_SECTION: i64 = 0x000E;
/// C (строка 1805): `#define IMAGE_REL_ARM_SECREL 0x000F`.
pub const IMAGE_REL_ARM_SECREL: i64 = 0x000F;
/// C (строка 1808): `#define IMAGE_REL_IA64_ABSOLUTE 0x0000`.
pub const IMAGE_REL_IA64_ABSOLUTE: i64 = 0x0000;
/// C (строка 1809): `#define IMAGE_REL_IA64_IMM14 0x0001`.
pub const IMAGE_REL_IA64_IMM14: i64 = 0x0001;
/// C (строка 1810): `#define IMAGE_REL_IA64_IMM22 0x0002`.
pub const IMAGE_REL_IA64_IMM22: i64 = 0x0002;
/// C (строка 1811): `#define IMAGE_REL_IA64_IMM64 0x0003`.
pub const IMAGE_REL_IA64_IMM64: i64 = 0x0003;
/// C (строка 1812): `#define IMAGE_REL_IA64_DIR 0x0004`.
pub const IMAGE_REL_IA64_DIR: i64 = 0x0004;
/// C (строка 1813): `#define IMAGE_REL_IA64_DIR64 0x0005`.
pub const IMAGE_REL_IA64_DIR64: i64 = 0x0005;
/// C (строка 1814): `#define IMAGE_REL_IA64_PCREL21B 0x0006`.
pub const IMAGE_REL_IA64_PCREL21B: i64 = 0x0006;
/// C (строка 1815): `#define IMAGE_REL_IA64_PCREL21M 0x0007`.
pub const IMAGE_REL_IA64_PCREL21M: i64 = 0x0007;
/// C (строка 1816): `#define IMAGE_REL_IA64_PCREL21F 0x0008`.
pub const IMAGE_REL_IA64_PCREL21F: i64 = 0x0008;
/// C (строка 1817): `#define IMAGE_REL_IA64_GPREL22 0x0009`.
pub const IMAGE_REL_IA64_GPREL22: i64 = 0x0009;
/// C (строка 1818): `#define IMAGE_REL_IA64_LTOFF22 0x000A`.
pub const IMAGE_REL_IA64_LTOFF22: i64 = 0x000A;
/// C (строка 1819): `#define IMAGE_REL_IA64_SECTION 0x000B`.
pub const IMAGE_REL_IA64_SECTION: i64 = 0x000B;
/// C (строка 1820): `#define IMAGE_REL_IA64_SECREL22 0x000C`.
pub const IMAGE_REL_IA64_SECREL22: i64 = 0x000C;
/// C (строка 1821): `#define IMAGE_REL_IA64_SECREL64I 0x000D`.
pub const IMAGE_REL_IA64_SECREL64I: i64 = 0x000D;
/// C (строка 1822): `#define IMAGE_REL_IA64_SECREL 0x000E`.
pub const IMAGE_REL_IA64_SECREL: i64 = 0x000E;
/// C (строка 1823): `#define IMAGE_REL_IA64_LTOFF64 0x000F`.
pub const IMAGE_REL_IA64_LTOFF64: i64 = 0x000F;
/// C (строка 1824): `#define IMAGE_REL_IA64_DIR32NB 0x0010`.
pub const IMAGE_REL_IA64_DIR32NB: i64 = 0x0010;
/// C (строка 1825): `#define IMAGE_REL_IA64_RESERVED_11 0x0011`.
pub const IMAGE_REL_IA64_RESERVED_11: i64 = 0x0011;
/// C (строка 1826): `#define IMAGE_REL_IA64_RESERVED_12 0x0012`.
pub const IMAGE_REL_IA64_RESERVED_12: i64 = 0x0012;
/// C (строка 1827): `#define IMAGE_REL_IA64_RESERVED_13 0x0013`.
pub const IMAGE_REL_IA64_RESERVED_13: i64 = 0x0013;
/// C (строка 1828): `#define IMAGE_REL_IA64_RESERVED_14 0x0014`.
pub const IMAGE_REL_IA64_RESERVED_14: i64 = 0x0014;
/// C (строка 1829): `#define IMAGE_REL_IA64_RESERVED_15 0x0015`.
pub const IMAGE_REL_IA64_RESERVED_15: i64 = 0x0015;
/// C (строка 1830): `#define IMAGE_REL_IA64_RESERVED_16 0x0016`.
pub const IMAGE_REL_IA64_RESERVED_16: i64 = 0x0016;
/// C (строка 1831): `#define IMAGE_REL_IA64_ADDEND 0x001F`.
pub const IMAGE_REL_IA64_ADDEND: i64 = 0x001F;
/// C (строка 1835): `#define IMAGE_ARCHIVE_START_SIZE 8`.
pub const IMAGE_ARCHIVE_START_SIZE: i64 = 8;
/// C (строка 1836): `#define IMAGE_ARCHIVE_START "!<arch>\n"`.
pub const IMAGE_ARCHIVE_START: &str = "!<arch>\n";
/// C (строка 1837): `#define IMAGE_ARCHIVE_END "`\n"`.
pub const IMAGE_ARCHIVE_END: &str = "`\n";
/// C (строка 1838): `#define IMAGE_ARCHIVE_PAD "\n"`.
pub const IMAGE_ARCHIVE_PAD: &str = "\n";
/// C (строка 1839): `#define IMAGE_ARCHIVE_LINKER_MEMBER "/               "`.
pub const IMAGE_ARCHIVE_LINKER_MEMBER: &str = "/               ";
/// C (строка 1840): `#define IMAGE_ARCHIVE_LONGNAMES_MEMBER "//              "`.
pub const IMAGE_ARCHIVE_LONGNAMES_MEMBER: &str = "//              ";
/// C (строка 1853): `#define IMAGE_SIZEOF_ARCHIVE_MEMBER_HDR 60`.
pub const IMAGE_SIZEOF_ARCHIVE_MEMBER_HDR: i64 = 60;
/// C (строка 1868): `#define IMAGE_RESOURCE_NAME_IS_STRING 0x80000000`.
pub const IMAGE_RESOURCE_NAME_IS_STRING: i64 = 0x80000000;
/// C (строка 1869): `#define IMAGE_RESOURCE_DATA_IS_DIRECTORY 0x80000000`.
pub const IMAGE_RESOURCE_DATA_IS_DIRECTORY: i64 = 0x80000000;
/// C (строка 1932): `#define IMAGE_DEBUG_TYPE_UNKNOWN 0`.
pub const IMAGE_DEBUG_TYPE_UNKNOWN: i64 = 0;
/// C (строка 1933): `#define IMAGE_DEBUG_TYPE_COFF 1`.
pub const IMAGE_DEBUG_TYPE_COFF: i64 = 1;
/// C (строка 1934): `#define IMAGE_DEBUG_TYPE_CODEVIEW 2`.
pub const IMAGE_DEBUG_TYPE_CODEVIEW: i64 = 2;
/// C (строка 1935): `#define IMAGE_DEBUG_TYPE_FPO 3`.
pub const IMAGE_DEBUG_TYPE_FPO: i64 = 3;
/// C (строка 1936): `#define IMAGE_DEBUG_TYPE_MISC 4`.
pub const IMAGE_DEBUG_TYPE_MISC: i64 = 4;
/// C (строка 1937): `#define IMAGE_DEBUG_TYPE_EXCEPTION 5`.
pub const IMAGE_DEBUG_TYPE_EXCEPTION: i64 = 5;
/// C (строка 1938): `#define IMAGE_DEBUG_TYPE_FIXUP 6`.
pub const IMAGE_DEBUG_TYPE_FIXUP: i64 = 6;
/// C (строка 1939): `#define IMAGE_DEBUG_TYPE_OMAP_TO_SRC 7`.
pub const IMAGE_DEBUG_TYPE_OMAP_TO_SRC: i64 = 7;
/// C (строка 1940): `#define IMAGE_DEBUG_TYPE_OMAP_FROM_SRC 8`.
pub const IMAGE_DEBUG_TYPE_OMAP_FROM_SRC: i64 = 8;
/// C (строка 1941): `#define IMAGE_DEBUG_TYPE_BORLAND 9`.
pub const IMAGE_DEBUG_TYPE_BORLAND: i64 = 9;
/// C (строка 1942): `#define IMAGE_DEBUG_TYPE_RESERVED10 10`.
pub const IMAGE_DEBUG_TYPE_RESERVED10: i64 = 10;
/// C (строка 1955): `#define FRAME_FPO 0`.
pub const FRAME_FPO: i64 = 0;
/// C (строка 1956): `#define FRAME_TRAP 1`.
pub const FRAME_TRAP: i64 = 1;
/// C (строка 1957): `#define FRAME_TSS 2`.
pub const FRAME_TSS: i64 = 2;
/// C (строка 1958): `#define FRAME_NONFPO 3`.
pub const FRAME_NONFPO: i64 = 3;
/// C (строка 2018): `#define IMAGE_SEPARATE_DEBUG_SIGNATURE 0x4944`.
pub const IMAGE_SEPARATE_DEBUG_SIGNATURE: i64 = 0x4944;
/// C (строка 2026): `#define MESSAGE_RESOURCE_UNICODE 0x0001`.
pub const MESSAGE_RESOURCE_UNICODE: i64 = 0x0001;
/// C (строка 2070): `#define SECURITY_DEFINED` без значения (гард/маркер).
pub const SECURITY_DEFINED: bool = true;
/// C (строка 2084): `#define SID_IDENTIFIER_AUTHORITY_DEFINED` без значения (гард/маркер).
pub const SID_IDENTIFIER_AUTHORITY_DEFINED: bool = true;
/// C (строка 2091): `#define SID_DEFINED` без значения (гард/маркер).
pub const SID_DEFINED: bool = true;
/// C (строка 2100): `#define SID_REVISION (1)`.
pub const SID_REVISION: i64 = (1);
/// C (строка 2101): `#define SID_MAX_SUB_AUTHORITIES (15)`.
pub const SID_MAX_SUB_AUTHORITIES: i64 = (15);
/// C (строка 2102): `#define SID_RECOMMENDED_SUB_AUTHORITIES (1)`.
pub const SID_RECOMMENDED_SUB_AUTHORITIES: i64 = (1);
/// C (строка 2109): `#define ACL_REVISION1 1`.
pub const ACL_REVISION1: i64 = 1;
/// C (строка 2110): `#define ACL_REVISION2 2`.
pub const ACL_REVISION2: i64 = 2;
/// C (строка 2111): `#define ACL_REVISION3 3`.
pub const ACL_REVISION3: i64 = 3;
/// C (строка 2112): `#define ACL_REVISION4 4`.
pub const ACL_REVISION4: i64 = 4;
/// C (строка 2114): `#define MIN_ACL_REVISION ACL_REVISION2`.
pub const MIN_ACL_REVISION: i64 = ACL_REVISION2;
/// C (строка 2115): `#define MAX_ACL_REVISION ACL_REVISION4`.
pub const MAX_ACL_REVISION: i64 = ACL_REVISION4;
/// C (строка 2126): `#define SECURITY_DESCRIPTOR_REVISION 1`.
pub const SECURITY_DESCRIPTOR_REVISION: i64 = 1;
/// C (строка 2127): `#define SECURITY_DESCRIPTOR_REVISION1 1`.
pub const SECURITY_DESCRIPTOR_REVISION1: i64 = 1;
/// C (строка 2130): `#define SE_OWNER_DEFAULTED 0x0001`.
pub const SE_OWNER_DEFAULTED: i64 = 0x0001;
/// C (строка 2131): `#define SE_GROUP_DEFAULTED 0x0002`.
pub const SE_GROUP_DEFAULTED: i64 = 0x0002;
/// C (строка 2132): `#define SE_DACL_PRESENT 0x0004`.
pub const SE_DACL_PRESENT: i64 = 0x0004;
/// C (строка 2133): `#define SE_DACL_DEFAULTED 0x0008`.
pub const SE_DACL_DEFAULTED: i64 = 0x0008;
/// C (строка 2134): `#define SE_SACL_PRESENT 0x0010`.
pub const SE_SACL_PRESENT: i64 = 0x0010;
/// C (строка 2135): `#define SE_SACL_DEFAULTED 0x0020`.
pub const SE_SACL_DEFAULTED: i64 = 0x0020;
/// C (строка 2136): `#define SE_SELF_RELATIVE 0x8000`.
pub const SE_SELF_RELATIVE: i64 = 0x8000;
/// C (строка 2162): `#define SECURITY_DESCRIPTOR_MIN_LENGTH (sizeof(SECURITY_DESCRIPTOR))`.
pub const SECURITY_DESCRIPTOR_MIN_LENGTH: usize = core::mem::size_of::<SECURITY_DESCRIPTOR>();
/// C (строка 2180): `#define SECURITY_NULL_RID (0x00000000L)`.
pub const SECURITY_NULL_RID: i64 = (0x00000000);
/// C (строка 2181): `#define SECURITY_WORLD_RID (0x00000000L)`.
pub const SECURITY_WORLD_RID: i64 = (0x00000000);
/// C (строка 2182): `#define SECURITY_LOCAL_RID (0X00000000L)`.
pub const SECURITY_LOCAL_RID: i64 = (0x00000000);
/// C (строка 2184): `#define SECURITY_NULL_SID_AUTHORITY {0,0,0,0,0,0}` — инициализатор `SID_IDENTIFIER_AUTHORITY`.
pub const SECURITY_NULL_SID_AUTHORITY: SID_IDENTIFIER_AUTHORITY = SID_IDENTIFIER_AUTHORITY { Value: [0, 0, 0, 0, 0, 0] };
/// C (строка 2187): `#define SECURITY_WORLD_SID_AUTHORITY {0,0,0,0,0,1}` — инициализатор `SID_IDENTIFIER_AUTHORITY`.
pub const SECURITY_WORLD_SID_AUTHORITY: SID_IDENTIFIER_AUTHORITY = SID_IDENTIFIER_AUTHORITY { Value: [0, 0, 0, 0, 0, 1] };
/// C (строка 2190): `#define SECURITY_LOCAL_SID_AUTHORITY {0,0,0,0,0,2}` — инициализатор `SID_IDENTIFIER_AUTHORITY`.
pub const SECURITY_LOCAL_SID_AUTHORITY: SID_IDENTIFIER_AUTHORITY = SID_IDENTIFIER_AUTHORITY { Value: [0, 0, 0, 0, 0, 2] };
/// C (строка 2193): `#define SECURITY_CREATOR_SID_AUTHORITY {0,0,0,0,0,3}` — инициализатор `SID_IDENTIFIER_AUTHORITY`.
pub const SECURITY_CREATOR_SID_AUTHORITY: SID_IDENTIFIER_AUTHORITY = SID_IDENTIFIER_AUTHORITY { Value: [0, 0, 0, 0, 0, 3] };
/// C (строка 2194): `#define SECURITY_CREATOR_OWNER_RID (0x00000000L)`.
pub const SECURITY_CREATOR_OWNER_RID: i64 = (0x00000000);
/// C (строка 2195): `#define SECURITY_CREATOR_GROUP_RID (0x00000001L)`.
pub const SECURITY_CREATOR_GROUP_RID: i64 = (0x00000001);
/// C (строка 2196): `#define SECURITY_CREATOR_OWNER_SERVER_RID (0x00000002L)`.
pub const SECURITY_CREATOR_OWNER_SERVER_RID: i64 = (0x00000002);
/// C (строка 2197): `#define SECURITY_CREATOR_GROUP_SERVER_RID (0x00000003L)`.
pub const SECURITY_CREATOR_GROUP_SERVER_RID: i64 = (0x00000003);
/// C (строка 2200): `#define SECURITY_NON_UNIQUE_AUTHORITY {0,0,0,0,0,4}` — инициализатор `SID_IDENTIFIER_AUTHORITY`.
pub const SECURITY_NON_UNIQUE_AUTHORITY: SID_IDENTIFIER_AUTHORITY = SID_IDENTIFIER_AUTHORITY { Value: [0, 0, 0, 0, 0, 4] };
/// C (строка 2203): `#define SECURITY_NT_AUTHORITY {0,0,0,0,0,5}` — инициализатор `SID_IDENTIFIER_AUTHORITY`.
pub const SECURITY_NT_AUTHORITY: SID_IDENTIFIER_AUTHORITY = SID_IDENTIFIER_AUTHORITY { Value: [0, 0, 0, 0, 0, 5] };
/// C (строка 2204): `#define SECURITY_DIALUP_RID 0x00000001L`.
pub const SECURITY_DIALUP_RID: i64 = 0x00000001;
/// C (строка 2205): `#define SECURITY_NETWORK_RID 0x00000002L`.
pub const SECURITY_NETWORK_RID: i64 = 0x00000002;
/// C (строка 2206): `#define SECURITY_BATCH_RID 0x00000003L`.
pub const SECURITY_BATCH_RID: i64 = 0x00000003;
/// C (строка 2207): `#define SECURITY_INTERACTIVE_RID 0x00000004L`.
pub const SECURITY_INTERACTIVE_RID: i64 = 0x00000004;
/// C (строка 2208): `#define SECURITY_LOGON_IDS_RID 0x00000005L`.
pub const SECURITY_LOGON_IDS_RID: i64 = 0x00000005;
/// C (строка 2209): `#define SECURITY_SERVICE_RID 0x00000006L`.
pub const SECURITY_SERVICE_RID: i64 = 0x00000006;
/// C (строка 2210): `#define SECURITY_ANONYMOUS_LOGON_RID 0x00000007L`.
pub const SECURITY_ANONYMOUS_LOGON_RID: i64 = 0x00000007;
/// C (строка 2211): `#define SECURITY_PROXY_RID 0x00000008L`.
pub const SECURITY_PROXY_RID: i64 = 0x00000008;
/// C (строка 2212): `#define SECURITY_ENTERPRISE_CONTROLLERS_RID 0x00000009L`.
pub const SECURITY_ENTERPRISE_CONTROLLERS_RID: i64 = 0x00000009;
/// C (строка 2213): `#define SECURITY_PRINCIPAL_SELF_RID 0x0000000AL`.
pub const SECURITY_PRINCIPAL_SELF_RID: i64 = 0x0000000A;
/// C (строка 2214): `#define SECURITY_AUTHENTICATED_USER_RID 0x0000000BL`.
pub const SECURITY_AUTHENTICATED_USER_RID: i64 = 0x0000000B;
/// C (строка 2215): `#define SECURITY_RESTRICTED_CODE_RID 0x0000000CL`.
pub const SECURITY_RESTRICTED_CODE_RID: i64 = 0x0000000C;
/// C (строка 2216): `#define SECURITY_TERMINAL_SERVER_RID 0x0000000DL`.
pub const SECURITY_TERMINAL_SERVER_RID: i64 = 0x0000000D;
/// C (строка 2217): `#define SECURITY_LOCAL_SYSTEM_RID 0x00000012L`.
pub const SECURITY_LOCAL_SYSTEM_RID: i64 = 0x00000012;
/// C (строка 2218): `#define SECURITY_NT_NON_UNIQUE 0x00000015L`.
pub const SECURITY_NT_NON_UNIQUE: i64 = 0x00000015;
/// C (строка 2219): `#define SECURITY_BUILTIN_DOMAIN_RID 0x00000020L`.
pub const SECURITY_BUILTIN_DOMAIN_RID: i64 = 0x00000020;
/// C (строка 2221): `#define DOMAIN_GROUP_RID_ADMINS 0x00000200L`.
pub const DOMAIN_GROUP_RID_ADMINS: i64 = 0x00000200;
/// C (строка 2222): `#define DOMAIN_GROUP_RID_USERS 0x00000201L`.
pub const DOMAIN_GROUP_RID_USERS: i64 = 0x00000201;
/// C (строка 2223): `#define DOMAIN_GROUP_RID_GUESTS 0x00000202L`.
pub const DOMAIN_GROUP_RID_GUESTS: i64 = 0x00000202;
/// C (строка 2225): `#define DOMAIN_ALIAS_RID_ADMINS 0x00000220L`.
pub const DOMAIN_ALIAS_RID_ADMINS: i64 = 0x00000220;
/// C (строка 2226): `#define DOMAIN_ALIAS_RID_USERS 0x00000221L`.
pub const DOMAIN_ALIAS_RID_USERS: i64 = 0x00000221;
/// C (строка 2227): `#define DOMAIN_ALIAS_RID_GUESTS 0x00000222L`.
pub const DOMAIN_ALIAS_RID_GUESTS: i64 = 0x00000222;
/// C (строка 2229): `#define SECURITY_SERVER_LOGON_RID SECURITY_ENTERPRISE_CONTROLLERS_RID`.
pub const SECURITY_SERVER_LOGON_RID: i64 = SECURITY_ENTERPRISE_CONTROLLERS_RID;
/// C (строка 2231): `#define SECURITY_LOGON_IDS_RID_COUNT (3L)`.
pub const SECURITY_LOGON_IDS_RID_COUNT: i64 = (3);
/// C (строка 2389): `#define ACL_REVISION 2`.
pub const ACL_REVISION: i64 = 2;
/// C (строка 2402): `#define ACCESS_ALLOWED_ACE_TYPE 0`.
pub const ACCESS_ALLOWED_ACE_TYPE: i64 = 0;
/// C (строка 2403): `#define ACCESS_DENIED_ACE_TYPE 1`.
pub const ACCESS_DENIED_ACE_TYPE: i64 = 1;
/// C (строка 2404): `#define SYSTEM_AUDIT_ACE_TYPE 2`.
pub const SYSTEM_AUDIT_ACE_TYPE: i64 = 2;
/// C (строка 2405): `#define SYSTEM_ALARM_ACE_TYPE 3`.
pub const SYSTEM_ALARM_ACE_TYPE: i64 = 3;
/// C (строка 2408): `#define OBJECT_INHERIT_ACE 0x01`.
pub const OBJECT_INHERIT_ACE: i64 = 0x01;
/// C (строка 2409): `#define CONTAINER_INHERIT_ACE 0x02`.
pub const CONTAINER_INHERIT_ACE: i64 = 0x02;
/// C (строка 2410): `#define NO_PROPAGATE_INHERIT_ACE 0x04`.
pub const NO_PROPAGATE_INHERIT_ACE: i64 = 0x04;
/// C (строка 2411): `#define INHERIT_ONLY_ACE 0x08`.
pub const INHERIT_ONLY_ACE: i64 = 0x08;
/// C (строка 2412): `#define VALID_INHERIT_FLAGS 0x0F`.
pub const VALID_INHERIT_FLAGS: i64 = 0x0F;
/// C (строка 2415): `#define SUCCESSFUL_ACCESS_ACE_FLAG 0x40`.
pub const SUCCESSFUL_ACCESS_ACE_FLAG: i64 = 0x40;
/// C (строка 2416): `#define FAILED_ACCESS_ACE_FLAG 0x80`.
pub const FAILED_ACCESS_ACE_FLAG: i64 = 0x80;
/// C (строка 2462): `#define DELETE 0x00010000`.
pub const DELETE: i64 = 0x00010000;
/// C (строка 2463): `#define READ_CONTROL 0x00020000`.
pub const READ_CONTROL: i64 = 0x00020000;
/// C (строка 2464): `#define WRITE_DAC 0x00040000`.
pub const WRITE_DAC: i64 = 0x00040000;
/// C (строка 2465): `#define WRITE_OWNER 0x00080000`.
pub const WRITE_OWNER: i64 = 0x00080000;
/// C (строка 2466): `#define SYNCHRONIZE 0x00100000`.
pub const SYNCHRONIZE: i64 = 0x00100000;
/// C (строка 2467): `#define STANDARD_RIGHTS_REQUIRED 0x000f0000`.
pub const STANDARD_RIGHTS_REQUIRED: i64 = 0x000f0000;
/// C (строка 2469): `#define STANDARD_RIGHTS_READ READ_CONTROL`.
pub const STANDARD_RIGHTS_READ: i64 = READ_CONTROL;
/// C (строка 2470): `#define STANDARD_RIGHTS_WRITE READ_CONTROL`.
pub const STANDARD_RIGHTS_WRITE: i64 = READ_CONTROL;
/// C (строка 2471): `#define STANDARD_RIGHTS_EXECUTE READ_CONTROL`.
pub const STANDARD_RIGHTS_EXECUTE: i64 = READ_CONTROL;
/// C (строка 2473): `#define STANDARD_RIGHTS_ALL 0x001f0000`.
pub const STANDARD_RIGHTS_ALL: i64 = 0x001f0000;
/// C (строка 2475): `#define SPECIFIC_RIGHTS_ALL 0x0000ffff`.
pub const SPECIFIC_RIGHTS_ALL: i64 = 0x0000ffff;
/// C (строка 2477): `#define GENERIC_READ 0x80000000`.
pub const GENERIC_READ: i64 = 0x80000000;
/// C (строка 2478): `#define GENERIC_WRITE 0x40000000`.
pub const GENERIC_WRITE: i64 = 0x40000000;
/// C (строка 2479): `#define GENERIC_EXECUTE 0x20000000`.
pub const GENERIC_EXECUTE: i64 = 0x20000000;
/// C (строка 2480): `#define GENERIC_ALL 0x10000000`.
pub const GENERIC_ALL: i64 = 0x10000000;
/// C (строка 2482): `#define MAXIMUM_ALLOWED 0x02000000`.
pub const MAXIMUM_ALLOWED: i64 = 0x02000000;
/// C (строка 2483): `#define ACCESS_SYSTEM_SECURITY 0x01000000`.
pub const ACCESS_SYSTEM_SECURITY: i64 = 0x01000000;
/// C (строка 2485): `#define EVENT_MODIFY_STATE 0x0002`.
pub const EVENT_MODIFY_STATE: i64 = 0x0002;
/// C (строка 2486): `#define EVENT_ALL_ACCESS (STANDARD_RIGHTS_REQUIRED|SYNCHRONIZE|0x3)`.
pub const EVENT_ALL_ACCESS: i64 = (STANDARD_RIGHTS_REQUIRED|SYNCHRONIZE|0x3);
/// C (строка 2488): `#define SEMAPHORE_MODIFY_STATE 0x0002`.
pub const SEMAPHORE_MODIFY_STATE: i64 = 0x0002;
/// C (строка 2489): `#define SEMAPHORE_ALL_ACCESS (STANDARD_RIGHTS_REQUIRED|SYNCHRONIZE|0x3)`.
pub const SEMAPHORE_ALL_ACCESS: i64 = (STANDARD_RIGHTS_REQUIRED|SYNCHRONIZE|0x3);
/// C (строка 2491): `#define MUTEX_MODIFY_STATE 0x0001`.
pub const MUTEX_MODIFY_STATE: i64 = 0x0001;
/// C (строка 2492): `#define MUTEX_ALL_ACCESS (STANDARD_RIGHTS_REQUIRED|SYNCHRONIZE|0x1)`.
pub const MUTEX_ALL_ACCESS: i64 = (STANDARD_RIGHTS_REQUIRED|SYNCHRONIZE|0x1);
/// C (строка 2494): `#define PROCESS_TERMINATE 0x0001`.
pub const PROCESS_TERMINATE: i64 = 0x0001;
/// C (строка 2495): `#define PROCESS_CREATE_THREAD 0x0002`.
pub const PROCESS_CREATE_THREAD: i64 = 0x0002;
/// C (строка 2496): `#define PROCESS_VM_OPERATION 0x0008`.
pub const PROCESS_VM_OPERATION: i64 = 0x0008;
/// C (строка 2497): `#define PROCESS_VM_READ 0x0010`.
pub const PROCESS_VM_READ: i64 = 0x0010;
/// C (строка 2498): `#define PROCESS_VM_WRITE 0x0020`.
pub const PROCESS_VM_WRITE: i64 = 0x0020;
/// C (строка 2499): `#define PROCESS_DUP_HANDLE 0x0040`.
pub const PROCESS_DUP_HANDLE: i64 = 0x0040;
/// C (строка 2500): `#define PROCESS_CREATE_PROCESS 0x0080`.
pub const PROCESS_CREATE_PROCESS: i64 = 0x0080;
/// C (строка 2501): `#define PROCESS_SET_QUOTA 0x0100`.
pub const PROCESS_SET_QUOTA: i64 = 0x0100;
/// C (строка 2502): `#define PROCESS_SET_INFORMATION 0x0200`.
pub const PROCESS_SET_INFORMATION: i64 = 0x0200;
/// C (строка 2503): `#define PROCESS_QUERY_INFORMATION 0x0400`.
pub const PROCESS_QUERY_INFORMATION: i64 = 0x0400;
/// C (строка 2504): `#define PROCESS_ALL_ACCESS (STANDARD_RIGHTS_REQUIRED|SYNCHRONIZE|0xfff)`.
pub const PROCESS_ALL_ACCESS: i64 = (STANDARD_RIGHTS_REQUIRED|SYNCHRONIZE|0xfff);
/// C (строка 2506): `#define THREAD_TERMINATE 0x0001`.
pub const THREAD_TERMINATE: i64 = 0x0001;
/// C (строка 2507): `#define THREAD_SUSPEND_RESUME 0x0002`.
pub const THREAD_SUSPEND_RESUME: i64 = 0x0002;
/// C (строка 2508): `#define THREAD_GET_CONTEXT 0x0008`.
pub const THREAD_GET_CONTEXT: i64 = 0x0008;
/// C (строка 2509): `#define THREAD_SET_CONTEXT 0x0010`.
pub const THREAD_SET_CONTEXT: i64 = 0x0010;
/// C (строка 2510): `#define THREAD_SET_INFORMATION 0x0020`.
pub const THREAD_SET_INFORMATION: i64 = 0x0020;
/// C (строка 2511): `#define THREAD_QUERY_INFORMATION 0x0040`.
pub const THREAD_QUERY_INFORMATION: i64 = 0x0040;
/// C (строка 2512): `#define THREAD_SET_THREAD_TOKEN 0x0080`.
pub const THREAD_SET_THREAD_TOKEN: i64 = 0x0080;
/// C (строка 2513): `#define THREAD_IMPERSONATE 0x0100`.
pub const THREAD_IMPERSONATE: i64 = 0x0100;
/// C (строка 2514): `#define THREAD_DIRECT_IMPERSONATION 0x0200`.
pub const THREAD_DIRECT_IMPERSONATION: i64 = 0x0200;
/// C (строка 2515): `#define THREAD_ALL_ACCESS (STANDARD_RIGHTS_REQUIRED|SYNCHRONIZE|0x3ff)`.
pub const THREAD_ALL_ACCESS: i64 = (STANDARD_RIGHTS_REQUIRED|SYNCHRONIZE|0x3ff);
/// C (строка 2517): `#define THREAD_BASE_PRIORITY_LOWRT 15`.
pub const THREAD_BASE_PRIORITY_LOWRT: i64 = 15;
/// C (строка 2518): `#define THREAD_BASE_PRIORITY_MAX 2`.
pub const THREAD_BASE_PRIORITY_MAX: i64 = 2;
/// C (строка 2519): `#define THREAD_BASE_PRIORITY_MIN -2`.
pub const THREAD_BASE_PRIORITY_MIN: i64 = -2;
/// C (строка 2520): `#define THREAD_BASE_PRIORITY_IDLE -15`.
pub const THREAD_BASE_PRIORITY_IDLE: i64 = -15;
/// C (строка 2522): `#define FILE_READ_DATA 0x0001`.
pub const FILE_READ_DATA: i64 = 0x0001;
/// C (строка 2523): `#define FILE_LIST_DIRECTORY 0x0001`.
pub const FILE_LIST_DIRECTORY: i64 = 0x0001;
/// C (строка 2524): `#define FILE_WRITE_DATA 0x0002`.
pub const FILE_WRITE_DATA: i64 = 0x0002;
/// C (строка 2525): `#define FILE_ADD_FILE 0x0002`.
pub const FILE_ADD_FILE: i64 = 0x0002;
/// C (строка 2526): `#define FILE_APPEND_DATA 0x0004`.
pub const FILE_APPEND_DATA: i64 = 0x0004;
/// C (строка 2527): `#define FILE_ADD_SUBDIRECTORY 0x0004`.
pub const FILE_ADD_SUBDIRECTORY: i64 = 0x0004;
/// C (строка 2528): `#define FILE_CREATE_PIPE_INSTANCE 0x0004`.
pub const FILE_CREATE_PIPE_INSTANCE: i64 = 0x0004;
/// C (строка 2529): `#define FILE_READ_EA 0x0008`.
pub const FILE_READ_EA: i64 = 0x0008;
/// C (строка 2530): `#define FILE_READ_PROPERTIES FILE_READ_EA`.
pub const FILE_READ_PROPERTIES: i64 = FILE_READ_EA;
/// C (строка 2531): `#define FILE_WRITE_EA 0x0010`.
pub const FILE_WRITE_EA: i64 = 0x0010;
/// C (строка 2532): `#define FILE_WRITE_PROPERTIES FILE_WRITE_EA`.
pub const FILE_WRITE_PROPERTIES: i64 = FILE_WRITE_EA;
/// C (строка 2533): `#define FILE_EXECUTE 0x0020`.
pub const FILE_EXECUTE: i64 = 0x0020;
/// C (строка 2534): `#define FILE_TRAVERSE 0x0020`.
pub const FILE_TRAVERSE: i64 = 0x0020;
/// C (строка 2535): `#define FILE_DELETE_CHILD 0x0040`.
pub const FILE_DELETE_CHILD: i64 = 0x0040;
/// C (строка 2536): `#define FILE_READ_ATTRIBUTES 0x0080`.
pub const FILE_READ_ATTRIBUTES: i64 = 0x0080;
/// C (строка 2537): `#define FILE_WRITE_ATTRIBUTES 0x0100`.
pub const FILE_WRITE_ATTRIBUTES: i64 = 0x0100;
/// C (строка 2538): `#define FILE_ALL_ACCESS (STANDARD_RIGHTS_REQUIRED|SYNCHRONIZE|0x1ff)`.
pub const FILE_ALL_ACCESS: i64 = (STANDARD_RIGHTS_REQUIRED|SYNCHRONIZE|0x1ff);
/// C (строка 2540): `#define FILE_GENERIC_READ (STANDARD_RIGHTS_READ | FILE_READ_DATA |                                     FILE_READ_ATTRIBUTES | FILE_READ_EA |                                     SYNCHRONIZE)`.
pub const FILE_GENERIC_READ: i64 = (STANDARD_RIGHTS_READ | FILE_READ_DATA |                                     FILE_READ_ATTRIBUTES | FILE_READ_EA |                                     SYNCHRONIZE);
/// C (строка 2543): `#define FILE_GENERIC_WRITE (STANDARD_RIGHTS_WRITE | FILE_WRITE_DATA |                                     FILE_WRITE_ATTRIBUTES | FILE_WRITE_EA |                                     FILE_APPEND_DATA | SYNCHRONIZE)`.
pub const FILE_GENERIC_WRITE: i64 = (STANDARD_RIGHTS_WRITE | FILE_WRITE_DATA |                                     FILE_WRITE_ATTRIBUTES | FILE_WRITE_EA |                                     FILE_APPEND_DATA | SYNCHRONIZE);
/// C (строка 2546): `#define FILE_GENERIC_EXECUTE (STANDARD_RIGHTS_EXECUTE | FILE_EXECUTE |                                     FILE_READ_ATTRIBUTES | SYNCHRONIZE)`.
pub const FILE_GENERIC_EXECUTE: i64 = (STANDARD_RIGHTS_EXECUTE | FILE_EXECUTE |                                     FILE_READ_ATTRIBUTES | SYNCHRONIZE);
/// C (строка 2552): `#define FILE_SHARE_READ 0x00000001L`.
pub const FILE_SHARE_READ: i64 = 0x00000001;
/// C (строка 2553): `#define FILE_SHARE_WRITE 0x00000002L`.
pub const FILE_SHARE_WRITE: i64 = 0x00000002;
/// C (строка 2554): `#define FILE_SHARE_DELETE 0x00000004L`.
pub const FILE_SHARE_DELETE: i64 = 0x00000004;
/// C (строка 2555): `#define FILE_ATTRIBUTE_READONLY 0x00000001L`.
pub const FILE_ATTRIBUTE_READONLY: i64 = 0x00000001;
/// C (строка 2556): `#define FILE_ATTRIBUTE_HIDDEN 0x00000002L`.
pub const FILE_ATTRIBUTE_HIDDEN: i64 = 0x00000002;
/// C (строка 2557): `#define FILE_ATTRIBUTE_SYSTEM 0x00000004L`.
pub const FILE_ATTRIBUTE_SYSTEM: i64 = 0x00000004;
/// C (строка 2558): `#define FILE_ATTRIBUTE_LABEL 0x00000008L`.
pub const FILE_ATTRIBUTE_LABEL: i64 = 0x00000008;
/// C (строка 2559): `#define FILE_ATTRIBUTE_DIRECTORY 0x00000010L`.
pub const FILE_ATTRIBUTE_DIRECTORY: i64 = 0x00000010;
/// C (строка 2560): `#define FILE_ATTRIBUTE_ARCHIVE 0x00000020L`.
pub const FILE_ATTRIBUTE_ARCHIVE: i64 = 0x00000020;
/// C (строка 2561): `#define FILE_ATTRIBUTE_NORMAL 0x00000080L`.
pub const FILE_ATTRIBUTE_NORMAL: i64 = 0x00000080;
/// C (строка 2562): `#define FILE_ATTRIBUTE_TEMPORARY 0x00000100L`.
pub const FILE_ATTRIBUTE_TEMPORARY: i64 = 0x00000100;
/// C (строка 2563): `#define FILE_ATTRIBUTE_ATOMIC_WRITE 0x00000200L`.
pub const FILE_ATTRIBUTE_ATOMIC_WRITE: i64 = 0x00000200;
/// C (строка 2564): `#define FILE_ATTRIBUTE_XACTION_WRITE 0x00000400L`.
pub const FILE_ATTRIBUTE_XACTION_WRITE: i64 = 0x00000400;
/// C (строка 2565): `#define FILE_ATTRIBUTE_COMPRESSED 0x00000800L`.
pub const FILE_ATTRIBUTE_COMPRESSED: i64 = 0x00000800;
/// C (строка 2566): `#define FILE_ATTRIBUTE_OFFLINE 0x00001000L`.
pub const FILE_ATTRIBUTE_OFFLINE: i64 = 0x00001000;
/// C (строка 2569): `#define FILE_BYTE_ALIGNMENT 0x00000000`.
pub const FILE_BYTE_ALIGNMENT: i64 = 0x00000000;
/// C (строка 2570): `#define FILE_WORD_ALIGNMENT 0x00000001`.
pub const FILE_WORD_ALIGNMENT: i64 = 0x00000001;
/// C (строка 2571): `#define FILE_LONG_ALIGNMENT 0x00000003`.
pub const FILE_LONG_ALIGNMENT: i64 = 0x00000003;
/// C (строка 2572): `#define FILE_QUAD_ALIGNMENT 0x00000007`.
pub const FILE_QUAD_ALIGNMENT: i64 = 0x00000007;
/// C (строка 2573): `#define FILE_OCTA_ALIGNMENT 0x0000000f`.
pub const FILE_OCTA_ALIGNMENT: i64 = 0x0000000f;
/// C (строка 2574): `#define FILE_32_BYTE_ALIGNMENT 0x0000001f`.
pub const FILE_32_BYTE_ALIGNMENT: i64 = 0x0000001f;
/// C (строка 2575): `#define FILE_64_BYTE_ALIGNMENT 0x0000003f`.
pub const FILE_64_BYTE_ALIGNMENT: i64 = 0x0000003f;
/// C (строка 2576): `#define FILE_128_BYTE_ALIGNMENT 0x0000007f`.
pub const FILE_128_BYTE_ALIGNMENT: i64 = 0x0000007f;
/// C (строка 2577): `#define FILE_256_BYTE_ALIGNMENT 0x000000ff`.
pub const FILE_256_BYTE_ALIGNMENT: i64 = 0x000000ff;
/// C (строка 2578): `#define FILE_512_BYTE_ALIGNMENT 0x000001ff`.
pub const FILE_512_BYTE_ALIGNMENT: i64 = 0x000001ff;
/// C (строка 2580): `#define REG_NONE 0`.
pub const REG_NONE: i64 = 0;
/// C (строка 2581): `#define REG_SZ 1`.
pub const REG_SZ: i64 = 1;
/// C (строка 2582): `#define REG_EXPAND_SZ 2`.
pub const REG_EXPAND_SZ: i64 = 2;
/// C (строка 2583): `#define REG_BINARY 3`.
pub const REG_BINARY: i64 = 3;
/// C (строка 2585): `#define REG_DWORD 4`.
pub const REG_DWORD: i64 = 4;
/// C (строка 2586): `#define REG_DWORD_LITTLE_ENDIAN 4`.
pub const REG_DWORD_LITTLE_ENDIAN: i64 = 4;
/// C (строка 2587): `#define REG_DWORD_BIG_ENDIAN 5`.
pub const REG_DWORD_BIG_ENDIAN: i64 = 5;
/// C (строка 2588): `#define REG_LINK 6`.
pub const REG_LINK: i64 = 6;
/// C (строка 2589): `#define REG_MULTI_SZ 7`.
pub const REG_MULTI_SZ: i64 = 7;
/// C (строка 2590): `#define REG_RESOURCE_LIST 8`.
pub const REG_RESOURCE_LIST: i64 = 8;
/// C (строка 2591): `#define REG_FULL_RESOURCE_DESCRIPTOR 9`.
pub const REG_FULL_RESOURCE_DESCRIPTOR: i64 = 9;
/// C (строка 2592): `#define REG_RESOURCE_REQUIREMENTS_LIST 10`.
pub const REG_RESOURCE_REQUIREMENTS_LIST: i64 = 10;
/// C (строка 2597): `#define OWNER_SECURITY_INFORMATION 0x00000001`.
pub const OWNER_SECURITY_INFORMATION: i64 = 0x00000001;
/// C (строка 2598): `#define GROUP_SECURITY_INFORMATION 0x00000002`.
pub const GROUP_SECURITY_INFORMATION: i64 = 0x00000002;
/// C (строка 2599): `#define DACL_SECURITY_INFORMATION 0x00000004`.
pub const DACL_SECURITY_INFORMATION: i64 = 0x00000004;
/// C (строка 2600): `#define SACL_SECURITY_INFORMATION 0x00000008`.
pub const SACL_SECURITY_INFORMATION: i64 = 0x00000008;
/// C (строка 2602): `#define REG_OPTION_RESERVED 0x00000000`.
pub const REG_OPTION_RESERVED: i64 = 0x00000000;
/// C (строка 2603): `#define REG_OPTION_NON_VOLATILE 0x00000000`.
pub const REG_OPTION_NON_VOLATILE: i64 = 0x00000000;
/// C (строка 2604): `#define REG_OPTION_VOLATILE 0x00000001`.
pub const REG_OPTION_VOLATILE: i64 = 0x00000001;
/// C (строка 2605): `#define REG_OPTION_CREATE_LINK 0x00000002`.
pub const REG_OPTION_CREATE_LINK: i64 = 0x00000002;
/// C (строка 2606): `#define REG_OPTION_BACKUP_RESTORE 0x00000004`.
pub const REG_OPTION_BACKUP_RESTORE: i64 = 0x00000004;
/// C (строка 2607): `#define REG_OPTION_OPEN_LINK 0x00000008`.
pub const REG_OPTION_OPEN_LINK: i64 = 0x00000008;
/// C (строка 2608): `#define REG_LEGAL_OPTION (REG_OPTION_RESERVED|   					REG_OPTION_NON_VOLATILE|   					REG_OPTION_VOLATILE|   					REG_OPTION_CREATE_LINK|   					REG_OPTION_BACKUP_RESTORE|   					REG_OPTION_OPEN_LINK)`.
pub const REG_LEGAL_OPTION: i64 = (REG_OPTION_RESERVED|   					REG_OPTION_NON_VOLATILE|   					REG_OPTION_VOLATILE|   					REG_OPTION_CREATE_LINK|   					REG_OPTION_BACKUP_RESTORE|   					REG_OPTION_OPEN_LINK);
/// C (строка 2616): `#define REG_CREATED_NEW_KEY 0x00000001`.
pub const REG_CREATED_NEW_KEY: i64 = 0x00000001;
/// C (строка 2617): `#define REG_OPENED_EXISTING_KEY 0x00000002`.
pub const REG_OPENED_EXISTING_KEY: i64 = 0x00000002;
/// C (строка 2620): `#define REG_NOTIFY_CHANGE_NAME 0x1`.
pub const REG_NOTIFY_CHANGE_NAME: i64 = 0x1;
/// C (строка 2622): `#define KEY_QUERY_VALUE 0x00000001`.
pub const KEY_QUERY_VALUE: i64 = 0x00000001;
/// C (строка 2623): `#define KEY_SET_VALUE 0x00000002`.
pub const KEY_SET_VALUE: i64 = 0x00000002;
/// C (строка 2624): `#define KEY_CREATE_SUB_KEY 0x00000004`.
pub const KEY_CREATE_SUB_KEY: i64 = 0x00000004;
/// C (строка 2625): `#define KEY_ENUMERATE_SUB_KEYS 0x00000008`.
pub const KEY_ENUMERATE_SUB_KEYS: i64 = 0x00000008;
/// C (строка 2626): `#define KEY_NOTIFY 0x00000010`.
pub const KEY_NOTIFY: i64 = 0x00000010;
/// C (строка 2627): `#define KEY_CREATE_LINK 0x00000020`.
pub const KEY_CREATE_LINK: i64 = 0x00000020;
/// C (строка 2629): `#define KEY_READ ((STANDARD_RIGHTS_READ|   				KEY_QUERY_VALUE|   				KEY_ENUMERATE_SUB_KEYS|   				KEY_NOTIFY)   				& (~SYNCHRONIZE)   			      )`.
pub const KEY_READ: i64 = ((STANDARD_RIGHTS_READ|   				KEY_QUERY_VALUE|   				KEY_ENUMERATE_SUB_KEYS|   				KEY_NOTIFY)   				& (!SYNCHRONIZE)   			      );
/// C (строка 2635): `#define KEY_WRITE ((STANDARD_RIGHTS_WRITE|   				KEY_SET_VALUE|   				KEY_CREATE_SUB_KEY)   				& (~SYNCHRONIZE)   			      )`.
pub const KEY_WRITE: i64 = ((STANDARD_RIGHTS_WRITE|   				KEY_SET_VALUE|   				KEY_CREATE_SUB_KEY)   				& (!SYNCHRONIZE)   			      );
/// C (строка 2640): `#define KEY_EXECUTE ((KEY_READ)   				& (~SYNCHRONIZE))   			      )`.
pub const KEY_EXECUTE: i64 = ((KEY_READ)   				& (!SYNCHRONIZE))   			      ;
/// C (строка 2643): `#define KEY_ALL_ACCESS ((STANDARD_RIGHTS_ALL|   				KEY_QUERY_VALUE|   				KEY_SET_VALUE|   				KEY_CREATE_SUB_KEY|   				KEY_ENUMERATE_SUB_KEYS|   				KEY_NOTIFY|   				KEY_CREATE_LINK)   				& (~SYNCHRONIZE)   			      )`.
pub const KEY_ALL_ACCESS: i64 = ((STANDARD_RIGHTS_ALL|   				KEY_QUERY_VALUE|   				KEY_SET_VALUE|   				KEY_CREATE_SUB_KEY|   				KEY_ENUMERATE_SUB_KEYS|   				KEY_NOTIFY|   				KEY_CREATE_LINK)   				& (!SYNCHRONIZE)   			      );

// === Макросы-функции и прототипы ================================================

// === Макросы-функции ===========================================================
// === Макросы FIELD_OFFSET / CONTAINING_RECORD (строки 72-76) ===================
/// C-макрос `FIELD_OFFSET(type, field)` (строки 72-73).
#[macro_export]
macro_rules! FIELD_OFFSET {
    ($type:ty, $field:ident) => {
        ::core::mem::offset_of!($type, $field)
    };
}
/// C-макрос `CONTAINING_RECORD(address, type, field)` (строки 75-76).
#[macro_export]
macro_rules! CONTAINING_RECORD {
    ($address:expr, $type:ty, $field:ident) => {
        (($address as *const u8).wrapping_sub(::core::mem::offset_of!($type, $field))) as *const $type
    };
}

// === Доступ к регистрам CONTEXT86 (строки 632-674) =============================
// C-макросы вида `EAX_reg(context)` == `((context)->Eax)`; здесь — `unsafe fn`
// с тем же именем, контекст передаётся указателем (как в C).
/// C (строка 632): `EAX_reg`.
pub unsafe fn EAX_reg(context: *mut CONTEXT86) -> DWORD { unsafe { (*context).Eax } }
/// C (строка 633): `EBX_reg`.
pub unsafe fn EBX_reg(context: *mut CONTEXT86) -> DWORD { unsafe { (*context).Ebx } }
/// C (строка 634): `ECX_reg`.
pub unsafe fn ECX_reg(context: *mut CONTEXT86) -> DWORD { unsafe { (*context).Ecx } }
/// C (строка 635): `EDX_reg`.
pub unsafe fn EDX_reg(context: *mut CONTEXT86) -> DWORD { unsafe { (*context).Edx } }
/// C (строка 636): `ESI_reg`.
pub unsafe fn ESI_reg(context: *mut CONTEXT86) -> DWORD { unsafe { (*context).Esi } }
/// C (строка 637): `EDI_reg`.
pub unsafe fn EDI_reg(context: *mut CONTEXT86) -> DWORD { unsafe { (*context).Edi } }
/// C (строка 638): `EBP_reg`.
pub unsafe fn EBP_reg(context: *mut CONTEXT86) -> DWORD { unsafe { (*context).Ebp } }
/// C (строка 640): `CS_reg`.
pub unsafe fn CS_reg(context: *mut CONTEXT86) -> DWORD { unsafe { (*context).SegCs } }
/// C (строка 641): `DS_reg`.
pub unsafe fn DS_reg(context: *mut CONTEXT86) -> DWORD { unsafe { (*context).SegDs } }
/// C (строка 642): `ES_reg`.
pub unsafe fn ES_reg(context: *mut CONTEXT86) -> DWORD { unsafe { (*context).SegEs } }
/// C (строка 643): `FS_reg`.
pub unsafe fn FS_reg(context: *mut CONTEXT86) -> DWORD { unsafe { (*context).SegFs } }
/// C (строка 644): `GS_reg`.
pub unsafe fn GS_reg(context: *mut CONTEXT86) -> DWORD { unsafe { (*context).SegGs } }
/// C (строка 645): `SS_reg`.
pub unsafe fn SS_reg(context: *mut CONTEXT86) -> DWORD { unsafe { (*context).SegSs } }
/// C (строка 647): `EFL_reg`.
pub unsafe fn EFL_reg(context: *mut CONTEXT86) -> DWORD { unsafe { (*context).EFlags } }
/// C (строка 648): `EIP_reg`.
pub unsafe fn EIP_reg(context: *mut CONTEXT86) -> DWORD { unsafe { (*context).Eip } }
/// C (строка 649): `ESP_reg`.
pub unsafe fn ESP_reg(context: *mut CONTEXT86) -> DWORD { unsafe { (*context).Esp } }
/// C (строки 651-657): `AX_reg` и т.д. — младшее WORD соответствующего регистра
/// (в C — `*(WORD*)&reg`; здесь сдвиг, тот же результат на little-endian x86).
pub unsafe fn AX_reg(context: *mut CONTEXT86) -> WORD { unsafe { ((*context).Eax & 0xffff) as WORD } }
/// C (строка 652): `BX_reg`.
pub unsafe fn BX_reg(context: *mut CONTEXT86) -> WORD { unsafe { ((*context).Ebx & 0xffff) as WORD } }
/// C (строка 653): `CX_reg`.
pub unsafe fn CX_reg(context: *mut CONTEXT86) -> WORD { unsafe { ((*context).Ecx & 0xffff) as WORD } }
/// C (строка 654): `DX_reg`.
pub unsafe fn DX_reg(context: *mut CONTEXT86) -> WORD { unsafe { ((*context).Edx & 0xffff) as WORD } }
/// C (строка 655): `SI_reg`.
pub unsafe fn SI_reg(context: *mut CONTEXT86) -> WORD { unsafe { ((*context).Esi & 0xffff) as WORD } }
/// C (строка 656): `DI_reg`.
pub unsafe fn DI_reg(context: *mut CONTEXT86) -> WORD { unsafe { ((*context).Edi & 0xffff) as WORD } }
/// C (строка 657): `BP_reg`.
pub unsafe fn BP_reg(context: *mut CONTEXT86) -> WORD { unsafe { ((*context).Ebp & 0xffff) as WORD } }
/// C (строки 659-666): `AL_reg`/`AH_reg` и т.д. — байты AL/AH/BH/CH/DH/DL/BL/BH.
pub unsafe fn AL_reg(context: *mut CONTEXT86) -> BYTE { unsafe { ((*context).Eax & 0xff) as BYTE } }
/// C (строка 660): `AH_reg`.
pub unsafe fn AH_reg(context: *mut CONTEXT86) -> BYTE { unsafe { (((*context).Eax >> 8) & 0xff) as BYTE } }
/// C (строка 661): `BL_reg`.
pub unsafe fn BL_reg(context: *mut CONTEXT86) -> BYTE { unsafe { ((*context).Ebx & 0xff) as BYTE } }
/// C (строка 662): `BH_reg`.
pub unsafe fn BH_reg(context: *mut CONTEXT86) -> BYTE { unsafe { (((*context).Ebx >> 8) & 0xff) as BYTE } }
/// C (строка 663): `CL_reg`.
pub unsafe fn CL_reg(context: *mut CONTEXT86) -> BYTE { unsafe { ((*context).Ecx & 0xff) as BYTE } }
/// C (строка 664): `CH_reg`.
pub unsafe fn CH_reg(context: *mut CONTEXT86) -> BYTE { unsafe { (((*context).Ecx >> 8) & 0xff) as BYTE } }
/// C (строка 665): `DL_reg`.
pub unsafe fn DL_reg(context: *mut CONTEXT86) -> BYTE { unsafe { ((*context).Edx & 0xff) as BYTE } }
/// C (строка 666): `DH_reg`.
pub unsafe fn DH_reg(context: *mut CONTEXT86) -> BYTE { unsafe { (((*context).Edx >> 8) & 0xff) as BYTE } }
/// C (строка 668): `SET_CFLAG`.
pub unsafe fn SET_CFLAG(context: *mut CONTEXT86) -> DWORD { unsafe { (*context).EFlags |= 0x0001; (*context).EFlags } }
/// C (строка 669): `RESET_CFLAG`.
pub unsafe fn RESET_CFLAG(context: *mut CONTEXT86) -> DWORD { unsafe { (*context).EFlags &= !0x0001; (*context).EFlags } }
/// C (строка 670): `SET_ZFLAG`.
pub unsafe fn SET_ZFLAG(context: *mut CONTEXT86) -> DWORD { unsafe { (*context).EFlags |= 0x0040; (*context).EFlags } }
/// C (строка 671): `RESET_ZFLAG`.
pub unsafe fn RESET_ZFLAG(context: *mut CONTEXT86) -> DWORD { unsafe { (*context).EFlags &= !0x0040; (*context).EFlags } }
/// C (строка 673): `ISV86` — маска `0x00020000` из EFlags.
pub unsafe fn ISV86(context: *mut CONTEXT86) -> DWORD { unsafe { (*context).EFlags & 0x00020000 } }
/// C (строка 674): `V86BASE` == `((context)->Dr7)`.
pub unsafe fn V86BASE(context: *mut CONTEXT86) -> DWORD { unsafe { (*context).Dr7 } }
/// C (строка 755, ветка ARCH_X86_32): `GET_IP(context)` == `((LPVOID)(context)->Eip)`.
/// (SPARC-вариант строки 758 не дублирует имя — см. SUMMARY.md.)
pub unsafe fn GET_IP(context: *mut CONTEXT86) -> LPVOID { unsafe { (*context).Eip as LPVOID } }

// === IMAGE_FIRST_SECTION (строки 1367-1369) =====================================
/// C-макрос `IMAGE_FIRST_SECTION(ntheader)` (строки 1367-1369): указатель на первую
/// секцию = `&OptionalHeader + FileHeader.SizeOfOptionalHeader`.
pub unsafe fn IMAGE_FIRST_SECTION(ntheader: *const IMAGE_NT_HEADERS) -> *mut IMAGE_SECTION_HEADER {
    unsafe {
        let opt = core::mem::offset_of!(IMAGE_NT_HEADERS, OptionalHeader);
        let base = (ntheader as *const u8).add(opt);
        base.add((*ntheader).FileHeader.SizeOfOptionalHeader as usize) as *mut IMAGE_SECTION_HEADER
    }
}

// === COFF symbol-type макросы (строки 1553-1576) ================================
/// C (строка 1553): `BTYPE(x) ((x) & N_BTMASK)`.
pub const fn BTYPE(x: i64) -> i64 { x & N_BTMASK }
/// C (строка 1556): `ISPTR(x)`.
pub const fn ISPTR(x: i64) -> bool { (x & N_TMASK) == (IMAGE_SYM_DTYPE_POINTER << N_BTSHFT) }
/// C (строка 1560): `ISFCN(x)`.
pub const fn ISFCN(x: i64) -> bool { (x & N_TMASK) == (IMAGE_SYM_DTYPE_FUNCTION << N_BTSHFT) }
/// C (строка 1564): `ISARY(x)`.
pub const fn ISARY(x: i64) -> bool { (x & N_TMASK) == (IMAGE_SYM_DTYPE_ARRAY << N_BTSHFT) }
/// C (строка 1568): `ISTAG(x)`.
pub const fn ISTAG(x: i64) -> bool {
    x == IMAGE_SYM_CLASS_STRUCT_TAG || x == IMAGE_SYM_CLASS_UNION_TAG || x == IMAGE_SYM_CLASS_ENUM_TAG
}
/// C (строка 1572): `INCREF(x)`.
pub const fn INCREF(x: i64) -> i64 {
    (((x & !N_BTMASK) << N_TSHIFT) | (IMAGE_SYM_DTYPE_POINTER << N_BTSHFT) | (x & N_BTMASK))
}
/// C (строка 1575): `DECREF(x)`.
pub const fn DECREF(x: i64) -> i64 { (((x >> N_TSHIFT) & !N_BTMASK) | (x & N_BTMASK)) }

// === Ordinal макросы (строки 1643-1644) =========================================
/// C (строка 1643): `IMAGE_SNAP_BY_ORDINAL(Ordinal)`.
pub const fn IMAGE_SNAP_BY_ORDINAL(ordinal: i64) -> bool { (ordinal & IMAGE_ORDINAL_FLAG) != 0 }
/// C (строка 1644): `IMAGE_ORDINAL(Ordinal)`.
pub const fn IMAGE_ORDINAL(ordinal: i64) -> i64 { ordinal & 0xffff }

// === Rtl*Memory (строки 2655-2659) ==============================================
/// C (строка 2655): `RtlEqualMemory` == `!memcmp(...)`.
pub unsafe fn RtlEqualMemory(destination: *const core::ffi::c_void, source: *const core::ffi::c_void, length: usize) -> bool {
    unsafe {
        core::slice::from_raw_parts(destination as *const u8, length)
            == core::slice::from_raw_parts(source as *const u8, length)
    }
}
/// C (строка 2656): `RtlMoveMemory` == `memmove(...)`.
pub unsafe fn RtlMoveMemory(destination: *mut core::ffi::c_void, source: *const core::ffi::c_void, length: usize) {
    unsafe { core::ptr::copy(source as *const u8, destination as *mut u8, length) }
}
/// C (строка 2657): `RtlCopyMemory` == `memcpy(...)`.
pub unsafe fn RtlCopyMemory(destination: *mut core::ffi::c_void, source: *const core::ffi::c_void, length: usize) {
    unsafe { core::ptr::copy_nonoverlapping(source as *const u8, destination as *mut u8, length) }
}
/// C (строка 2658): `RtlFillMemory(Destination, Length, Fill)` == `memset(Destination, Fill, Length)`.
pub unsafe fn RtlFillMemory(destination: *mut core::ffi::c_void, length: usize, fill: u8) {
    unsafe { core::ptr::write_bytes(destination as *mut u8, fill, length) }
}
/// C (строка 2659): `RtlZeroMemory(Destination, Length)` == `memset(Destination, 0, Length)`.
pub unsafe fn RtlZeroMemory(destination: *mut core::ffi::c_void, length: usize) {
    unsafe { core::ptr::write_bytes(destination as *mut u8, 0, length) }
}

// === Форвард-объявления ========================================================
/// C: `struct EXCEPTION_REGISTRATION_RECORD *ExceptionList;` (NT_TIB, строка 1060) —
/// сам тип в `winnt.h` не определён (живёт в других заголовках Wine),
/// здесь непрозрачная заглушка только для указателя.
#[repr(C)]
pub struct EXCEPTION_REGISTRATION_RECORD {
    /// Непрозрачное тело: в этом заголовке полей нет.
    pub _opaque: [u8; 0],
}
/// C (строка 1072): `struct TEB;` — только форвард-объявление, полей в файле нет.
#[repr(C)]
pub struct TEB {
    /// Непрозрачное тело.
    pub _opaque: [u8; 0],
}

// === Typedef / struct / union / enum (источник winnt.h, по порядку) =========
/// C (строка 96): `typedef BYTE BOOLEAN`.
pub type BOOLEAN = BYTE;

/// C (строка 97): `typedef BOOLEAN PBOOLEAN`.
pub type PBOOLEAN = *mut BOOLEAN;

/// C (строка 99): `typedef struct ... LIST_ENTRY` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LIST_ENTRY {
    pub Flink: *mut LIST_ENTRY,
    pub Blink: *mut LIST_ENTRY,
}

pub type PLIST_ENTRY = *mut LIST_ENTRY;

/// C (строка 104): `typedef struct ... SINGLE_LIST_ENTRY` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SINGLE_LIST_ENTRY {
    pub Next: *mut SINGLE_LIST_ENTRY,
}

pub type PSINGLE_LIST_ENTRY = *mut SINGLE_LIST_ENTRY;

/// C (строка 151): `typedef struct ... FLOATING_SAVE_AREA` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FLOATING_SAVE_AREA {
    pub ControlWord: DWORD,
    pub StatusWord: DWORD,
    pub TagWord: DWORD,
    pub ErrorOffset: DWORD,
    pub ErrorSelector: DWORD,
    pub DataOffset: DWORD,
    pub DataSelector: DWORD,
    pub RegisterArea: [BYTE; SIZE_OF_80387_REGISTERS as usize],
    pub Cr0NpxState: DWORD,
}

pub type PFLOATING_SAVE_AREA = *mut FLOATING_SAVE_AREA;

/// C (строка 164): `typedef struct ... CONTEXT86` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CONTEXT86 {
    pub ContextFlags: DWORD,
    pub Dr0: DWORD,
    pub Dr1: DWORD,
    pub Dr2: DWORD,
    pub Dr3: DWORD,
    pub Dr6: DWORD,
    pub Dr7: DWORD,
    pub FloatSave: FLOATING_SAVE_AREA,
    pub SegGs: DWORD,
    pub SegFs: DWORD,
    pub SegEs: DWORD,
    pub SegDs: DWORD,
    pub Edi: DWORD,
    pub Esi: DWORD,
    pub Ebx: DWORD,
    pub Edx: DWORD,
    pub Ecx: DWORD,
    pub Eax: DWORD,
    pub Ebp: DWORD,
    pub Eip: DWORD,
    pub SegCs: DWORD,
    pub EFlags: DWORD,
    pub Esp: DWORD,
    pub SegSs: DWORD,
}

/// C (строка 223): `typedef CONTEXT86 CONTEXT`.
pub type CONTEXT = CONTEXT86;

/// C (строка 237): `typedef struct ... CONTEXT_ALPHA` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CONTEXT_ALPHA {
    pub FltF0: ULONGLONG,
    pub FltF1: ULONGLONG,
    pub FltF2: ULONGLONG,
    pub FltF3: ULONGLONG,
    pub FltF4: ULONGLONG,
    pub FltF5: ULONGLONG,
    pub FltF6: ULONGLONG,
    pub FltF7: ULONGLONG,
    pub FltF8: ULONGLONG,
    pub FltF9: ULONGLONG,
    pub FltF10: ULONGLONG,
    pub FltF11: ULONGLONG,
    pub FltF12: ULONGLONG,
    pub FltF13: ULONGLONG,
    pub FltF14: ULONGLONG,
    pub FltF15: ULONGLONG,
    pub FltF16: ULONGLONG,
    pub FltF17: ULONGLONG,
    pub FltF18: ULONGLONG,
    pub FltF19: ULONGLONG,
    pub FltF20: ULONGLONG,
    pub FltF21: ULONGLONG,
    pub FltF22: ULONGLONG,
    pub FltF23: ULONGLONG,
    pub FltF24: ULONGLONG,
    pub FltF25: ULONGLONG,
    pub FltF26: ULONGLONG,
    pub FltF27: ULONGLONG,
    pub FltF28: ULONGLONG,
    pub FltF29: ULONGLONG,
    pub FltF30: ULONGLONG,
    pub FltF31: ULONGLONG,
    pub IntV0: ULONGLONG,
    pub IntT0: ULONGLONG,
    pub IntT1: ULONGLONG,
    pub IntT2: ULONGLONG,
    pub IntT3: ULONGLONG,
    pub IntT4: ULONGLONG,
    pub IntT5: ULONGLONG,
    pub IntT6: ULONGLONG,
    pub IntT7: ULONGLONG,
    pub IntS0: ULONGLONG,
    pub IntS1: ULONGLONG,
    pub IntS2: ULONGLONG,
    pub IntS3: ULONGLONG,
    pub IntS4: ULONGLONG,
    pub IntS5: ULONGLONG,
    pub IntFp: ULONGLONG,
    pub IntA0: ULONGLONG,
    pub IntA1: ULONGLONG,
    pub IntA2: ULONGLONG,
    pub IntA3: ULONGLONG,
    pub IntA4: ULONGLONG,
    pub IntA5: ULONGLONG,
    pub IntT8: ULONGLONG,
    pub IntT9: ULONGLONG,
    pub IntT10: ULONGLONG,
    pub IntT11: ULONGLONG,
    pub IntRa: ULONGLONG,
    pub IntT12: ULONGLONG,
    pub IntAt: ULONGLONG,
    pub IntGp: ULONGLONG,
    pub IntSp: ULONGLONG,
    pub IntZero: ULONGLONG,
    pub Fpcr: ULONGLONG,
    pub SoftFpcr: ULONGLONG,
    pub Fir: ULONGLONG,
    pub Psr: DWORD,
    pub ContextFlags: DWORD,
    pub Fill: [DWORD; 4],
}

/// C (строка 334): `typedef struct ... CONTEXT_MIPS` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CONTEXT_MIPS {
    pub Argument: [DWORD; 4],
    pub FltF0: DWORD,
    pub FltF1: DWORD,
    pub FltF2: DWORD,
    pub FltF3: DWORD,
    pub FltF4: DWORD,
    pub FltF5: DWORD,
    pub FltF6: DWORD,
    pub FltF7: DWORD,
    pub FltF8: DWORD,
    pub FltF9: DWORD,
    pub FltF10: DWORD,
    pub FltF11: DWORD,
    pub FltF12: DWORD,
    pub FltF13: DWORD,
    pub FltF14: DWORD,
    pub FltF15: DWORD,
    pub FltF16: DWORD,
    pub FltF17: DWORD,
    pub FltF18: DWORD,
    pub FltF19: DWORD,
    pub FltF20: DWORD,
    pub FltF21: DWORD,
    pub FltF22: DWORD,
    pub FltF23: DWORD,
    pub FltF24: DWORD,
    pub FltF25: DWORD,
    pub FltF26: DWORD,
    pub FltF27: DWORD,
    pub FltF28: DWORD,
    pub FltF29: DWORD,
    pub FltF30: DWORD,
    pub FltF31: DWORD,
    pub IntZero: DWORD,
    pub IntAt: DWORD,
    pub IntV0: DWORD,
    pub IntV1: DWORD,
    pub IntA0: DWORD,
    pub IntA1: DWORD,
    pub IntA2: DWORD,
    pub IntA3: DWORD,
    pub IntT0: DWORD,
    pub IntT1: DWORD,
    pub IntT2: DWORD,
    pub IntT3: DWORD,
    pub IntT4: DWORD,
    pub IntT5: DWORD,
    pub IntT6: DWORD,
    pub IntT7: DWORD,
    pub IntS0: DWORD,
    pub IntS1: DWORD,
    pub IntS2: DWORD,
    pub IntS3: DWORD,
    pub IntS4: DWORD,
    pub IntS5: DWORD,
    pub IntS6: DWORD,
    pub IntS7: DWORD,
    pub IntT8: DWORD,
    pub IntT9: DWORD,
    pub IntK0: DWORD,
    pub IntK1: DWORD,
    pub IntGp: DWORD,
    pub IntSp: DWORD,
    pub IntS8: DWORD,
    pub IntRa: DWORD,
    pub IntLo: DWORD,
    pub IntHi: DWORD,
    pub Fsr: DWORD,
    pub Fir: DWORD,
    pub Psr: DWORD,
    pub ContextFlags: DWORD,
    pub Fill: [DWORD; 2],
}

/// C (строка 429): `typedef struct ... CONTEXT_PPC` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CONTEXT_PPC {
    pub Fpr0: f64,
    pub Fpr1: f64,
    pub Fpr2: f64,
    pub Fpr3: f64,
    pub Fpr4: f64,
    pub Fpr5: f64,
    pub Fpr6: f64,
    pub Fpr7: f64,
    pub Fpr8: f64,
    pub Fpr9: f64,
    pub Fpr10: f64,
    pub Fpr11: f64,
    pub Fpr12: f64,
    pub Fpr13: f64,
    pub Fpr14: f64,
    pub Fpr15: f64,
    pub Fpr16: f64,
    pub Fpr17: f64,
    pub Fpr18: f64,
    pub Fpr19: f64,
    pub Fpr20: f64,
    pub Fpr21: f64,
    pub Fpr22: f64,
    pub Fpr23: f64,
    pub Fpr24: f64,
    pub Fpr25: f64,
    pub Fpr26: f64,
    pub Fpr27: f64,
    pub Fpr28: f64,
    pub Fpr29: f64,
    pub Fpr30: f64,
    pub Fpr31: f64,
    pub Fpscr: f64,
    pub Gpr0: DWORD,
    pub Gpr1: DWORD,
    pub Gpr2: DWORD,
    pub Gpr3: DWORD,
    pub Gpr4: DWORD,
    pub Gpr5: DWORD,
    pub Gpr6: DWORD,
    pub Gpr7: DWORD,
    pub Gpr8: DWORD,
    pub Gpr9: DWORD,
    pub Gpr10: DWORD,
    pub Gpr11: DWORD,
    pub Gpr12: DWORD,
    pub Gpr13: DWORD,
    pub Gpr14: DWORD,
    pub Gpr15: DWORD,
    pub Gpr16: DWORD,
    pub Gpr17: DWORD,
    pub Gpr18: DWORD,
    pub Gpr19: DWORD,
    pub Gpr20: DWORD,
    pub Gpr21: DWORD,
    pub Gpr22: DWORD,
    pub Gpr23: DWORD,
    pub Gpr24: DWORD,
    pub Gpr25: DWORD,
    pub Gpr26: DWORD,
    pub Gpr27: DWORD,
    pub Gpr28: DWORD,
    pub Gpr29: DWORD,
    pub Gpr30: DWORD,
    pub Gpr31: DWORD,
    pub Cr: DWORD,
    pub Xer: DWORD,
    pub Msr: DWORD,
    pub Iar: DWORD,
    pub Lr: DWORD,
    pub Ctr: DWORD,
    pub ContextFlags: DWORD,
    pub Fill: [DWORD; 3],
    pub Dr0: DWORD,
    pub Dr1: DWORD,
    pub Dr2: DWORD,
    pub Dr3: DWORD,
    pub Dr4: DWORD,
    pub Dr5: DWORD,
    pub Dr6: DWORD,
    pub Dr7: DWORD,
}

/// C (строка 523): `typedef struct ... STACK_FRAME_HEADER` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct STACK_FRAME_HEADER {
    pub BackChain: DWORD,
    pub GlueSaved1: DWORD,
    pub GlueSaved2: DWORD,
    pub Reserved1: DWORD,
    pub Spare1: DWORD,
    pub Spare2: DWORD,
    pub Parameter0: DWORD,
    pub Parameter1: DWORD,
    pub Parameter2: DWORD,
    pub Parameter3: DWORD,
    pub Parameter4: DWORD,
    pub Parameter5: DWORD,
    pub Parameter6: DWORD,
    pub Parameter7: DWORD,
}

pub type PSTACK_FRAME_HEADER = *mut STACK_FRAME_HEADER;

/// C (строка 570): `typedef struct ... CONTEXT_SPARC` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CONTEXT_SPARC {
    pub ContextFlags: DWORD,
    pub g0: DWORD,
    pub g1: DWORD,
    pub g2: DWORD,
    pub g3: DWORD,
    pub g4: DWORD,
    pub g5: DWORD,
    pub g6: DWORD,
    pub g7: DWORD,
    pub o0: DWORD,
    pub o1: DWORD,
    pub o2: DWORD,
    pub o3: DWORD,
    pub o4: DWORD,
    pub o5: DWORD,
    pub o6: DWORD,
    pub o7: DWORD,
    pub l0: DWORD,
    pub l1: DWORD,
    pub l2: DWORD,
    pub l3: DWORD,
    pub l4: DWORD,
    pub l5: DWORD,
    pub l6: DWORD,
    pub l7: DWORD,
    pub i0: DWORD,
    pub i1: DWORD,
    pub i2: DWORD,
    pub i3: DWORD,
    pub i4: DWORD,
    pub i5: DWORD,
    pub i6: DWORD,
    pub i7: DWORD,
    pub psr: DWORD,
    pub pc: DWORD,
    pub npc: DWORD,
    pub y: DWORD,
    pub wim: DWORD,
    pub tbr: DWORD,
}

/// C (строка 627): `typedef CONTEXT PCONTEXT`.
pub type PCONTEXT = *mut CONTEXT;

/// C (строка 628): `typedef HANDLE PHANDLE`.
pub type PHANDLE = *mut HANDLE;

/// C (строка 997): `typedef struct ... EXCEPTION_RECORD` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EXCEPTION_RECORD {
    pub ExceptionCode: DWORD,
    pub ExceptionFlags: DWORD,
    pub ExceptionRecord: *mut EXCEPTION_RECORD,
    pub ExceptionAddress: LPVOID,
    pub NumberParameters: DWORD,
    pub ExceptionInformation: [DWORD; EXCEPTION_MAXIMUM_PARAMETERS as usize],
}

pub type PEXCEPTION_RECORD = *mut EXCEPTION_RECORD;

/// C (строка 1013): `typedef struct ... EXCEPTION_POINTERS` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EXCEPTION_POINTERS {
    pub ExceptionRecord: PEXCEPTION_RECORD,
    pub ContextRecord: PCONTEXT,
}

pub type PEXCEPTION_POINTERS = *mut EXCEPTION_POINTERS;

/// C (строка 1028): function-pointer typedef `PEXCEPTION_HANDLER` (CALLBACK/WINAPI на Linux = `extern "C"`).
pub type PEXCEPTION_HANDLER = extern "C" fn(PEXCEPTION_RECORD, *mut EXCEPTION_FRAME, PCONTEXT, *mut *mut EXCEPTION_FRAME) -> DWORD;

/// C (строка 1031): `typedef struct ... EXCEPTION_FRAME` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct EXCEPTION_FRAME {
    pub Prev: *mut EXCEPTION_FRAME,
    pub Handler: PEXCEPTION_HANDLER,
}

pub type PEXCEPTION_FRAME = *mut EXCEPTION_FRAME;

/// C (строка 1043): function-pointer typedef `PTOP_LEVEL_EXCEPTION_FILTER` (CALLBACK/WINAPI на Linux = `extern "C"`).
pub type PTOP_LEVEL_EXCEPTION_FILTER = extern "C" fn(PEXCEPTION_POINTERS) -> LONG;

/// C (строка 1044): `typedef PTOP_LEVEL_EXCEPTION_FILTER LPTOP_LEVEL_EXCEPTION_FILTER`.
pub type LPTOP_LEVEL_EXCEPTION_FILTER = PTOP_LEVEL_EXCEPTION_FILTER;

/// C (вложенный в NT_TIB): `typedef union ... NT_TIB_DUMMYUNIONNAME` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Clone, Copy)]
pub union NT_TIB_DUMMYUNIONNAME {
    pub FiberData: PVOID,
    pub Version: DWORD,
}

/// C (строка 1058): `typedef struct ... NT_TIB` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct NT_TIB {
    pub ExceptionList: *mut EXCEPTION_REGISTRATION_RECORD,
    pub StackBase: PVOID,
    pub StackLimit: PVOID,
    pub SubSystemTib: PVOID,
    pub DUMMYUNIONNAME: NT_TIB_DUMMYUNIONNAME,
    pub ArbitraryUserPointer: PVOID,
    /// C: поле `Self` (в Rust `Self` — ключевое слово типа, здесь `Self_`).
    pub Self_: *mut NT_TIB,
}

pub type PNT_TIB = *mut NT_TIB;

/// C (строка 1091): `typedef struct ... IMAGE_DOS_HEADER` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IMAGE_DOS_HEADER {
    pub e_magic: WORD,
    pub e_cblp: WORD,
    pub e_cp: WORD,
    pub e_crlc: WORD,
    pub e_cparhdr: WORD,
    pub e_minalloc: WORD,
    pub e_maxalloc: WORD,
    pub e_ss: WORD,
    pub e_sp: WORD,
    pub e_csum: WORD,
    pub e_ip: WORD,
    pub e_cs: WORD,
    pub e_lfarlc: WORD,
    pub e_ovno: WORD,
    pub e_res: [WORD; 4],
    pub e_oemid: WORD,
    pub e_oeminfo: WORD,
    pub e_res2: [WORD; 10],
    pub e_lfanew: DWORD,
}

pub type PIMAGE_DOS_HEADER = *mut IMAGE_DOS_HEADER;

/// C (строка 1124): `typedef struct ... IMAGE_OS2_HEADER` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IMAGE_OS2_HEADER {
    pub ne_magic: WORD,
    pub ne_ver: BYTE,
    pub ne_rev: BYTE,
    pub ne_enttab: WORD,
    pub ne_cbenttab: WORD,
    pub ne_crc: LONG,
    pub ne_flags: WORD,
    pub ne_autodata: WORD,
    pub ne_heap: WORD,
    pub ne_stack: WORD,
    pub ne_csip: DWORD,
    pub ne_sssp: DWORD,
    pub ne_cseg: WORD,
    pub ne_cmod: WORD,
    pub ne_cbnrestab: WORD,
    pub ne_segtab: WORD,
    pub ne_rsrctab: WORD,
    pub ne_restab: WORD,
    pub ne_modtab: WORD,
    pub ne_imptab: WORD,
    pub ne_nrestab: DWORD,
    pub ne_cmovent: WORD,
    pub ne_align: WORD,
    pub ne_cres: WORD,
    pub ne_exetyp: BYTE,
    pub ne_flagsothers: BYTE,
    pub fastload_offset: WORD,
    pub fastload_length: WORD,
    pub ne_swaparea: WORD,
    pub ne_expver: WORD,
}

pub type PIMAGE_OS2_HEADER = *mut IMAGE_OS2_HEADER;

/// C (строка 1158): `typedef struct ... IMAGE_VXD_HEADER` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IMAGE_VXD_HEADER {
    pub e32_magic: WORD,
    pub e32_border: BYTE,
    pub e32_worder: BYTE,
    pub e32_level: DWORD,
    pub e32_cpu: WORD,
    pub e32_os: WORD,
    pub e32_ver: DWORD,
    pub e32_mflags: DWORD,
    pub e32_mpages: DWORD,
    pub e32_startobj: DWORD,
    pub e32_eip: DWORD,
    pub e32_stackobj: DWORD,
    pub e32_esp: DWORD,
    pub e32_pagesize: DWORD,
    pub e32_lastpagesize: DWORD,
    pub e32_fixupsize: DWORD,
    pub e32_fixupsum: DWORD,
    pub e32_ldrsize: DWORD,
    pub e32_ldrsum: DWORD,
    pub e32_objtab: DWORD,
    pub e32_objcnt: DWORD,
    pub e32_objmap: DWORD,
    pub e32_itermap: DWORD,
    pub e32_rsrctab: DWORD,
    pub e32_rsrccnt: DWORD,
    pub e32_restab: DWORD,
    pub e32_enttab: DWORD,
    pub e32_dirtab: DWORD,
    pub e32_dircnt: DWORD,
    pub e32_fpagetab: DWORD,
    pub e32_frectab: DWORD,
    pub e32_impmod: DWORD,
    pub e32_impmodcnt: DWORD,
    pub e32_impproc: DWORD,
    pub e32_pagesum: DWORD,
    pub e32_datapage: DWORD,
    pub e32_preload: DWORD,
    pub e32_nrestab: DWORD,
    pub e32_cbnrestab: DWORD,
    pub e32_nressum: DWORD,
    pub e32_autodata: DWORD,
    pub e32_debuginfo: DWORD,
    pub e32_debuglen: DWORD,
    pub e32_instpreload: DWORD,
    pub e32_instdemand: DWORD,
    pub e32_heapsize: DWORD,
    pub e32_res3: [BYTE; 12],
    pub e32_winresoff: DWORD,
    pub e32_winreslen: DWORD,
    pub e32_devid: WORD,
    pub e32_ddkver: WORD,
}

pub type PIMAGE_VXD_HEADER = *mut IMAGE_VXD_HEADER;

/// C (строка 1284): `typedef struct ... IMAGE_FILE_HEADER` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IMAGE_FILE_HEADER {
    pub Machine: WORD,
    pub NumberOfSections: WORD,
    pub TimeDateStamp: DWORD,
    pub PointerToSymbolTable: DWORD,
    pub NumberOfSymbols: DWORD,
    pub SizeOfOptionalHeader: WORD,
    pub Characteristics: WORD,
}

pub type PIMAGE_FILE_HEADER = *mut IMAGE_FILE_HEADER;

/// C (строка 1294): `typedef struct ... IMAGE_DATA_DIRECTORY` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IMAGE_DATA_DIRECTORY {
    pub VirtualAddress: DWORD,
    pub Size: DWORD,
}

pub type PIMAGE_DATA_DIRECTORY = *mut IMAGE_DATA_DIRECTORY;

/// C (строка 1301): `typedef struct ... IMAGE_OPTIONAL_HEADER` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IMAGE_OPTIONAL_HEADER {
    pub Magic: WORD,
    pub MajorLinkerVersion: BYTE,
    pub MinorLinkerVersion: BYTE,
    pub SizeOfCode: DWORD,
    pub SizeOfInitializedData: DWORD,
    pub SizeOfUninitializedData: DWORD,
    pub AddressOfEntryPoint: DWORD,
    pub BaseOfCode: DWORD,
    pub BaseOfData: DWORD,
    pub ImageBase: DWORD,
    pub SectionAlignment: DWORD,
    pub FileAlignment: DWORD,
    pub MajorOperatingSystemVersion: WORD,
    pub MinorOperatingSystemVersion: WORD,
    pub MajorImageVersion: WORD,
    pub MinorImageVersion: WORD,
    pub MajorSubsystemVersion: WORD,
    pub MinorSubsystemVersion: WORD,
    pub Win32VersionValue: DWORD,
    pub SizeOfImage: DWORD,
    pub SizeOfHeaders: DWORD,
    pub CheckSum: DWORD,
    pub Subsystem: WORD,
    pub DllCharacteristics: WORD,
    pub SizeOfStackReserve: DWORD,
    pub SizeOfStackCommit: DWORD,
    pub SizeOfHeapReserve: DWORD,
    pub SizeOfHeapCommit: DWORD,
    pub LoaderFlags: DWORD,
    pub NumberOfRvaAndSizes: DWORD,
    pub DataDirectory: [IMAGE_DATA_DIRECTORY; IMAGE_NUMBEROF_DIRECTORY_ENTRIES as usize],
}

pub type PIMAGE_OPTIONAL_HEADER = *mut IMAGE_OPTIONAL_HEADER;

/// C (строка 1341): `typedef struct ... IMAGE_NT_HEADERS` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IMAGE_NT_HEADERS {
    pub Signature: DWORD,
    pub FileHeader: IMAGE_FILE_HEADER,
    pub OptionalHeader: IMAGE_OPTIONAL_HEADER,
}

pub type PIMAGE_NT_HEADERS = *mut IMAGE_NT_HEADERS;

/// C (вложенный в IMAGE_SECTION_HEADER): `typedef union ... IMAGE_SECTION_HEADER_Misc` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Clone, Copy)]
pub union IMAGE_SECTION_HEADER_Misc {
    pub PhysicalAddress: DWORD,
    pub VirtualSize: DWORD,
}

/// C (строка 1349): `typedef struct ... IMAGE_SECTION_HEADER` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct IMAGE_SECTION_HEADER {
    pub Name: [BYTE; IMAGE_SIZEOF_SHORT_NAME as usize],
    pub Misc: IMAGE_SECTION_HEADER_Misc,
    pub VirtualAddress: DWORD,
    pub SizeOfRawData: DWORD,
    pub PointerToRawData: DWORD,
    pub PointerToRelocations: DWORD,
    pub PointerToLinenumbers: DWORD,
    pub NumberOfRelocations: WORD,
    pub NumberOfLinenumbers: WORD,
    pub Characteristics: DWORD,
}

pub type PIMAGE_SECTION_HEADER = *mut IMAGE_SECTION_HEADER;

/// C (вложенный в IMAGE_SYMBOL): `typedef struct ... IMAGE_SYMBOL_N_Name` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IMAGE_SYMBOL_N_Name {
    pub Short: DWORD,
    pub Long: DWORD,
}

/// C (вложенный в IMAGE_SYMBOL): `typedef union ... IMAGE_SYMBOL_N` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Clone, Copy)]
pub union IMAGE_SYMBOL_N {
    pub ShortName: [BYTE; 8],
    pub Name: IMAGE_SYMBOL_N_Name,
    pub LongName: [DWORD; 2],
}

/// C (строка 1421): `typedef struct ... IMAGE_SYMBOL` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct IMAGE_SYMBOL {
    pub N: IMAGE_SYMBOL_N,
    pub Value: DWORD,
    pub SectionNumber: SHORT,
    pub Type: WORD,
    pub StorageClass: BYTE,
    pub NumberOfAuxSymbols: BYTE,
}

/// C (строка 1436): `typedef IMAGE_SYMBOL PIMAGE_SYMBOL`.
pub type PIMAGE_SYMBOL = *mut IMAGE_SYMBOL;

/// C (вложенный в IMAGE_LINENUMBER): `typedef union ... IMAGE_LINENUMBER_Type` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Clone, Copy)]
pub union IMAGE_LINENUMBER_Type {
    pub SymbolTableIndex: DWORD,
    pub VirtualAddress: DWORD,
}

/// C (строка 1440): `typedef struct ... IMAGE_LINENUMBER` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct IMAGE_LINENUMBER {
    pub Type: IMAGE_LINENUMBER_Type,
    pub Linenumber: WORD,
}

/// C (строка 1447): `typedef IMAGE_LINENUMBER PIMAGE_LINENUMBER`.
pub type PIMAGE_LINENUMBER = *mut IMAGE_LINENUMBER;

/// C (вложенный в IMAGE_AUX_SYMBOL): `typedef struct ... IMAGE_AUX_SYMBOL_Sym_Misc_LnSz` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IMAGE_AUX_SYMBOL_Sym_Misc_LnSz {
    pub Linenumber: WORD,
    pub Size: WORD,
}

/// C (вложенный в IMAGE_AUX_SYMBOL): `typedef union ... IMAGE_AUX_SYMBOL_Sym_Misc` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Clone, Copy)]
pub union IMAGE_AUX_SYMBOL_Sym_Misc {
    pub LnSz: IMAGE_AUX_SYMBOL_Sym_Misc_LnSz,
    pub TotalSize: DWORD,
}

/// C (вложенный в IMAGE_AUX_SYMBOL): `typedef struct ... IMAGE_AUX_SYMBOL_Sym_FcnAry_Function` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IMAGE_AUX_SYMBOL_Sym_FcnAry_Function {
    pub PointerToLinenumber: DWORD,
    pub PointerToNextFunction: DWORD,
}

/// C (вложенный в IMAGE_AUX_SYMBOL): `typedef struct ... IMAGE_AUX_SYMBOL_Sym_FcnAry_Array` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IMAGE_AUX_SYMBOL_Sym_FcnAry_Array {
    pub Dimension: [WORD; 4],
}

/// C (вложенный в IMAGE_AUX_SYMBOL): `typedef union ... IMAGE_AUX_SYMBOL_Sym_FcnAry` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Clone, Copy)]
pub union IMAGE_AUX_SYMBOL_Sym_FcnAry {
    pub Function: IMAGE_AUX_SYMBOL_Sym_FcnAry_Function,
    pub Array: IMAGE_AUX_SYMBOL_Sym_FcnAry_Array,
}

/// C (вложенный в IMAGE_AUX_SYMBOL): `typedef struct ... IMAGE_AUX_SYMBOL_Sym` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct IMAGE_AUX_SYMBOL_Sym {
    pub TagIndex: DWORD,
    pub Misc: IMAGE_AUX_SYMBOL_Sym_Misc,
    pub FcnAry: IMAGE_AUX_SYMBOL_Sym_FcnAry,
    pub TvIndex: WORD,
}

/// C (вложенный в IMAGE_AUX_SYMBOL): `typedef struct ... IMAGE_AUX_SYMBOL_File` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IMAGE_AUX_SYMBOL_File {
    pub Name: [BYTE; IMAGE_SIZEOF_SYMBOL as usize],
}

/// C (вложенный в IMAGE_AUX_SYMBOL): `typedef struct ... IMAGE_AUX_SYMBOL_Section` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IMAGE_AUX_SYMBOL_Section {
    pub Length: DWORD,
    pub NumberOfRelocations: WORD,
    pub NumberOfLinenumbers: WORD,
    pub CheckSum: DWORD,
    pub Number: SHORT,
    pub Selection: BYTE,
}

/// C (строка 1451): `typedef union ... IMAGE_AUX_SYMBOL` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Clone, Copy)]
pub union IMAGE_AUX_SYMBOL {
    pub Sym: IMAGE_AUX_SYMBOL_Sym,
    pub File: IMAGE_AUX_SYMBOL_File,
    pub Section: IMAGE_AUX_SYMBOL_Section,
}

/// C (строка 1484): `typedef IMAGE_AUX_SYMBOL PIMAGE_AUX_SYMBOL`.
pub type PIMAGE_AUX_SYMBOL = *mut IMAGE_AUX_SYMBOL;

/// C (строка 1592): `typedef struct ... IMAGE_EXPORT_DIRECTORY` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IMAGE_EXPORT_DIRECTORY {
    pub Characteristics: DWORD,
    pub TimeDateStamp: DWORD,
    pub MajorVersion: WORD,
    pub MinorVersion: WORD,
    pub Name: DWORD,
    pub Base: DWORD,
    pub NumberOfFunctions: DWORD,
    pub NumberOfNames: DWORD,
    pub AddressOfFunctions: *mut LPDWORD,
    pub AddressOfNames: *mut LPDWORD,
    pub AddressOfNameOrdinals: *mut LPWORD,
}

pub type PIMAGE_EXPORT_DIRECTORY = *mut IMAGE_EXPORT_DIRECTORY;

/// C (строка 1607): `typedef struct ... IMAGE_IMPORT_BY_NAME` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IMAGE_IMPORT_BY_NAME {
    pub Hint: WORD,
    pub Name: [BYTE; 1],
}

pub type PIMAGE_IMPORT_BY_NAME = *mut IMAGE_IMPORT_BY_NAME;

/// C (вложенный в IMAGE_THUNK_DATA): `typedef union ... IMAGE_THUNK_DATA_u1` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Clone, Copy)]
pub union IMAGE_THUNK_DATA_u1 {
    pub ForwarderString: LPBYTE,
    pub Function: FARPROC,
    pub Ordinal: DWORD,
    pub AddressOfData: PIMAGE_IMPORT_BY_NAME,
}

/// C (строка 1613): `typedef struct ... IMAGE_THUNK_DATA` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct IMAGE_THUNK_DATA {
    pub u1: IMAGE_THUNK_DATA_u1,
}

pub type PIMAGE_THUNK_DATA = *mut IMAGE_THUNK_DATA;

/// C (вложенный в IMAGE_IMPORT_DESCRIPTOR): `typedef union ... IMAGE_IMPORT_DESCRIPTOR_u` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Clone, Copy)]
pub union IMAGE_IMPORT_DESCRIPTOR_u {
    pub Characteristics: DWORD,
    pub OriginalFirstThunk: PIMAGE_THUNK_DATA,
}

/// C (строка 1624): `typedef struct ... IMAGE_IMPORT_DESCRIPTOR` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct IMAGE_IMPORT_DESCRIPTOR {
    pub u: IMAGE_IMPORT_DESCRIPTOR_u,
    pub TimeDateStamp: DWORD,
    pub ForwarderChain: DWORD,
    pub Name: DWORD,
    pub FirstThunk: PIMAGE_THUNK_DATA,
}

pub type PIMAGE_IMPORT_DESCRIPTOR = *mut IMAGE_IMPORT_DESCRIPTOR;

/// C (строка 1646): `typedef struct ... IMAGE_BOUND_IMPORT_DESCRIPTOR` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IMAGE_BOUND_IMPORT_DESCRIPTOR {
    pub TimeDateStamp: DWORD,
    pub OffsetModuleName: WORD,
    pub NumberOfModuleForwarderRefs: WORD,
}

pub type PIMAGE_BOUND_IMPORT_DESCRIPTOR = *mut IMAGE_BOUND_IMPORT_DESCRIPTOR;

/// C (строка 1654): `typedef struct ... IMAGE_BOUND_FORWARDER_REF` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IMAGE_BOUND_FORWARDER_REF {
    pub TimeDateStamp: DWORD,
    pub OffsetModuleName: WORD,
    pub Reserved: WORD,
}

pub type PIMAGE_BOUND_FORWARDER_REF = *mut IMAGE_BOUND_FORWARDER_REF;

/// C (строка 1661): `typedef struct ... IMAGE_BASE_RELOCATION` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IMAGE_BASE_RELOCATION {
    pub VirtualAddress: DWORD,
    pub SizeOfBlock: DWORD,
    pub TypeOffset: [WORD; 1],
}

pub type PIMAGE_BASE_RELOCATION = *mut IMAGE_BASE_RELOCATION;

/// C (вложенный в IMAGE_RELOCATION): `typedef union ... IMAGE_RELOCATION_u` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Clone, Copy)]
pub union IMAGE_RELOCATION_u {
    pub VirtualAddress: DWORD,
    pub RelocCount: DWORD,
}

/// C (строка 1668): `typedef struct ... IMAGE_RELOCATION` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct IMAGE_RELOCATION {
    pub u: IMAGE_RELOCATION_u,
    pub SymbolTableIndex: DWORD,
    pub Type: WORD,
}

/// C (строка 1677): `typedef IMAGE_RELOCATION PIMAGE_RELOCATION`.
pub type PIMAGE_RELOCATION = *mut IMAGE_RELOCATION;

/// C (строка 1842): `typedef struct ... IMAGE_ARCHIVE_MEMBER_HEADER` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IMAGE_ARCHIVE_MEMBER_HEADER {
    pub Name: [BYTE; 16],
    pub Date: [BYTE; 12],
    pub UserID: [BYTE; 6],
    pub GroupID: [BYTE; 6],
    pub Mode: [BYTE; 8],
    pub Size: [BYTE; 10],
    pub EndHeader: [BYTE; 2],
}

pub type PIMAGE_ARCHIVE_MEMBER_HEADER = *mut IMAGE_ARCHIVE_MEMBER_HEADER;

/// C (строка 1858): `typedef struct ... IMAGE_RESOURCE_DIRECTORY` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IMAGE_RESOURCE_DIRECTORY {
    pub Characteristics: DWORD,
    pub TimeDateStamp: DWORD,
    pub MajorVersion: WORD,
    pub MinorVersion: WORD,
    pub NumberOfNamedEntries: WORD,
    pub NumberOfIdEntries: WORD,
}

pub type PIMAGE_RESOURCE_DIRECTORY = *mut IMAGE_RESOURCE_DIRECTORY;

/// C (вложенный в IMAGE_RESOURCE_DIRECTORY_ENTRY): `typedef struct ... IMAGE_RESOURCE_DIRECTORY_ENTRY_u1_s` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IMAGE_RESOURCE_DIRECTORY_ENTRY_u1_s {
    pub _bitfield0: u32,
}
impl IMAGE_RESOURCE_DIRECTORY_ENTRY_u1_s {
    /// Поле `NameOffset`: биты [0..31) старше` _bitfield0`.
    pub const fn NameOffset(&self) -> u32 { (self._bitfield0 >> 0) & 0x7fffffffu32 }
    pub const fn set_NameOffset(&mut self, value: u32) { self._bitfield0 = (self._bitfield0 & !(0x7fffffffu32 << 0)) | ((value & 0x7fffffffu32) << 0); }
    /// Поле `NameIsString`: биты [31..32) старше` _bitfield0`.
    pub const fn NameIsString(&self) -> u32 { (self._bitfield0 >> 31) & 0x1u32 }
    pub const fn set_NameIsString(&mut self, value: u32) { self._bitfield0 = (self._bitfield0 & !(0x1u32 << 31)) | ((value & 0x1u32) << 31); }
}

/// C (вложенный в IMAGE_RESOURCE_DIRECTORY_ENTRY): `typedef union ... IMAGE_RESOURCE_DIRECTORY_ENTRY_u1` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Clone, Copy)]
pub union IMAGE_RESOURCE_DIRECTORY_ENTRY_u1 {
    pub s: IMAGE_RESOURCE_DIRECTORY_ENTRY_u1_s,
    pub Name: DWORD,
    pub Id: WORD,
}

/// C (вложенный в IMAGE_RESOURCE_DIRECTORY_ENTRY): `typedef struct ... IMAGE_RESOURCE_DIRECTORY_ENTRY_u2_s` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IMAGE_RESOURCE_DIRECTORY_ENTRY_u2_s {
    pub _bitfield0: u32,
}
impl IMAGE_RESOURCE_DIRECTORY_ENTRY_u2_s {
    /// Поле `OffsetToDirectory`: биты [0..31) старше` _bitfield0`.
    pub const fn OffsetToDirectory(&self) -> u32 { (self._bitfield0 >> 0) & 0x7fffffffu32 }
    pub const fn set_OffsetToDirectory(&mut self, value: u32) { self._bitfield0 = (self._bitfield0 & !(0x7fffffffu32 << 0)) | ((value & 0x7fffffffu32) << 0); }
    /// Поле `DataIsDirectory`: биты [31..32) старше` _bitfield0`.
    pub const fn DataIsDirectory(&self) -> u32 { (self._bitfield0 >> 31) & 0x1u32 }
    pub const fn set_DataIsDirectory(&mut self, value: u32) { self._bitfield0 = (self._bitfield0 & !(0x1u32 << 31)) | ((value & 0x1u32) << 31); }
}

/// C (вложенный в IMAGE_RESOURCE_DIRECTORY_ENTRY): `typedef union ... IMAGE_RESOURCE_DIRECTORY_ENTRY_u2` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Clone, Copy)]
pub union IMAGE_RESOURCE_DIRECTORY_ENTRY_u2 {
    pub OffsetToData: DWORD,
    pub s: IMAGE_RESOURCE_DIRECTORY_ENTRY_u2_s,
}

/// C (строка 1871): `typedef struct ... IMAGE_RESOURCE_DIRECTORY_ENTRY` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct IMAGE_RESOURCE_DIRECTORY_ENTRY {
    pub u1: IMAGE_RESOURCE_DIRECTORY_ENTRY_u1,
    pub u2: IMAGE_RESOURCE_DIRECTORY_ENTRY_u2,
}

pub type PIMAGE_RESOURCE_DIRECTORY_ENTRY = *mut IMAGE_RESOURCE_DIRECTORY_ENTRY;

/// C (строка 1890): `typedef struct ... IMAGE_RESOURCE_DIRECTORY_STRING` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IMAGE_RESOURCE_DIRECTORY_STRING {
    pub Length: WORD,
    pub NameString: [CHAR; 1],
}

pub type PIMAGE_RESOURCE_DIRECTORY_STRING = *mut IMAGE_RESOURCE_DIRECTORY_STRING;

/// C (строка 1895): `typedef struct ... IMAGE_RESOURCE_DIR_STRING_U` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IMAGE_RESOURCE_DIR_STRING_U {
    pub Length: WORD,
    pub NameString: [WCHAR; 1],
}

pub type PIMAGE_RESOURCE_DIR_STRING_U = *mut IMAGE_RESOURCE_DIR_STRING_U;

/// C (строка 1900): `typedef struct ... IMAGE_RESOURCE_DATA_ENTRY` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IMAGE_RESOURCE_DATA_ENTRY {
    pub OffsetToData: DWORD,
    pub Size: DWORD,
    pub CodePage: DWORD,
    pub ResourceHandle: DWORD,
}

pub type PIMAGE_RESOURCE_DATA_ENTRY = *mut IMAGE_RESOURCE_DATA_ENTRY;

/// C (строка 1908): function-pointer typedef `PIMAGE_TLS_CALLBACK` (CALLBACK/WINAPI на Linux = `extern "C"`).
pub type PIMAGE_TLS_CALLBACK = extern "C" fn(LPVOID, DWORD, LPVOID) -> VOID;

/// C (строка 1912): `typedef struct ... IMAGE_TLS_DIRECTORY` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IMAGE_TLS_DIRECTORY {
    pub StartAddressOfRawData: DWORD,
    pub EndAddressOfRawData: DWORD,
    pub AddressOfIndex: LPDWORD,
    pub AddressOfCallBacks: *mut PIMAGE_TLS_CALLBACK,
    pub SizeOfZeroFill: DWORD,
    pub Characteristics: DWORD,
}

pub type PIMAGE_TLS_DIRECTORY = *mut IMAGE_TLS_DIRECTORY;

/// C (строка 1921): `typedef struct ... IMAGE_DEBUG_DIRECTORY` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IMAGE_DEBUG_DIRECTORY {
    pub Characteristics: DWORD,
    pub TimeDateStamp: DWORD,
    pub MajorVersion: WORD,
    pub MinorVersion: WORD,
    pub Type: DWORD,
    pub SizeOfData: DWORD,
    pub AddressOfRawData: DWORD,
    pub PointerToRawData: DWORD,
}

pub type PIMAGE_DEBUG_DIRECTORY = *mut IMAGE_DEBUG_DIRECTORY;

/// C (строка 1944): `typedef struct ... IMAGE_COFF_SYMBOLS_HEADER` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IMAGE_COFF_SYMBOLS_HEADER {
    pub NumberOfSymbols: DWORD,
    pub LvaToFirstSymbol: DWORD,
    pub NumberOfLinenumbers: DWORD,
    pub LvaToFirstLinenumber: DWORD,
    pub RvaToFirstByteOfCode: DWORD,
    pub RvaToLastByteOfCode: DWORD,
    pub RvaToFirstByteOfData: DWORD,
    pub RvaToLastByteOfData: DWORD,
}

pub type PIMAGE_COFF_SYMBOLS_HEADER = *mut IMAGE_COFF_SYMBOLS_HEADER;

/// C (строка 1960): `typedef struct ... FPO_DATA` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FPO_DATA {
    pub ulOffStart: DWORD,
    pub cbProcSize: DWORD,
    pub cdwLocals: DWORD,
    pub cdwParams: WORD,
    pub _bitfield0: u32,
}
impl FPO_DATA {
    /// Поле `cbProlog`: биты [0..8) старше` _bitfield0`.
    pub const fn cbProlog(&self) -> u32 { (self._bitfield0 >> 0) & 0xffu32 }
    pub const fn set_cbProlog(&mut self, value: u32) { self._bitfield0 = (self._bitfield0 & !(0xffu32 << 0)) | ((value & 0xffu32) << 0); }
    /// Поле `cbRegs`: биты [8..11) старше` _bitfield0`.
    pub const fn cbRegs(&self) -> u32 { (self._bitfield0 >> 8) & 0x7u32 }
    pub const fn set_cbRegs(&mut self, value: u32) { self._bitfield0 = (self._bitfield0 & !(0x7u32 << 8)) | ((value & 0x7u32) << 8); }
    /// Поле `fHasSEH`: биты [11..12) старше` _bitfield0`.
    pub const fn fHasSEH(&self) -> u32 { (self._bitfield0 >> 11) & 0x1u32 }
    pub const fn set_fHasSEH(&mut self, value: u32) { self._bitfield0 = (self._bitfield0 & !(0x1u32 << 11)) | ((value & 0x1u32) << 11); }
    /// Поле `fUseBP`: биты [12..13) старше` _bitfield0`.
    pub const fn fUseBP(&self) -> u32 { (self._bitfield0 >> 12) & 0x1u32 }
    pub const fn set_fUseBP(&mut self, value: u32) { self._bitfield0 = (self._bitfield0 & !(0x1u32 << 12)) | ((value & 0x1u32) << 12); }
    /// Поле `reserved`: биты [13..14) старше` _bitfield0`.
    pub const fn reserved(&self) -> u32 { (self._bitfield0 >> 13) & 0x1u32 }
    pub const fn set_reserved(&mut self, value: u32) { self._bitfield0 = (self._bitfield0 & !(0x1u32 << 13)) | ((value & 0x1u32) << 13); }
    /// Поле `cbFrame`: биты [14..16) старше` _bitfield0`.
    pub const fn cbFrame(&self) -> u32 { (self._bitfield0 >> 14) & 0x3u32 }
    pub const fn set_cbFrame(&mut self, value: u32) { self._bitfield0 = (self._bitfield0 & !(0x3u32 << 14)) | ((value & 0x3u32) << 14); }
}

pub type PFPO_DATA = *mut FPO_DATA;

/// C (строка 1973): `typedef struct ... IMAGE_LOAD_CONFIG_DIRECTORY` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IMAGE_LOAD_CONFIG_DIRECTORY {
    pub Characteristics: DWORD,
    pub TimeDateStamp: DWORD,
    pub MajorVersion: WORD,
    pub MinorVersion: WORD,
    pub GlobalFlagsClear: DWORD,
    pub GlobalFlagsSet: DWORD,
    pub CriticalSectionDefaultTimeout: DWORD,
    pub DeCommitFreeBlockThreshold: DWORD,
    pub DeCommitTotalFreeThreshold: DWORD,
    pub LockPrefixTable: PVOID,
    pub MaximumAllocationSize: DWORD,
    pub VirtualMemoryThreshold: DWORD,
    pub ProcessHeapFlags: DWORD,
    pub ProcessAffinityMask: DWORD,
    pub CSDVersion: WORD,
    pub Reserved1: WORD,
    pub EditList: PVOID,
    pub Reserved: [DWORD; 1],
}

pub type PIMAGE_LOAD_CONFIG_DIRECTORY = *mut IMAGE_LOAD_CONFIG_DIRECTORY;

/// C (строка 1994): `typedef struct ... IMAGE_FUNCTION_ENTRY` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IMAGE_FUNCTION_ENTRY {
    pub StartingAddress: DWORD,
    pub EndingAddress: DWORD,
    pub EndOfPrologue: DWORD,
}

pub type PIMAGE_FUNCTION_ENTRY = *mut IMAGE_FUNCTION_ENTRY;

/// C (строка 2002): `typedef struct ... IMAGE_SEPARATE_DEBUG_HEADER` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IMAGE_SEPARATE_DEBUG_HEADER {
    pub Signature: WORD,
    pub Flags: WORD,
    pub Machine: WORD,
    pub Characteristics: WORD,
    pub TimeDateStamp: DWORD,
    pub CheckSum: DWORD,
    pub ImageBase: DWORD,
    pub SizeOfImage: DWORD,
    pub NumberOfSections: DWORD,
    pub ExportedNamesSize: DWORD,
    pub DebugDirectorySize: DWORD,
    pub SectionAlignment: DWORD,
    pub Reserved: [DWORD; 2],
}

pub type PIMAGE_SEPARATE_DEBUG_HEADER = *mut IMAGE_SEPARATE_DEBUG_HEADER;

/// C (строка 2021): `typedef struct ... MESSAGE_RESOURCE_ENTRY` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MESSAGE_RESOURCE_ENTRY {
    pub Length: WORD,
    pub Flags: WORD,
    pub Text: [BYTE; 1],
}

/// C тег структуры: `struct tagMESSAGE_RESOURCE_ENTRY` (`typedef struct tagMESSAGE_RESOURCE_ENTRY {...} MESSAGE_RESOURCE_ENTRY`).
pub type tagMESSAGE_RESOURCE_ENTRY = MESSAGE_RESOURCE_ENTRY;

pub type PMESSAGE_RESOURCE_ENTRY = *mut MESSAGE_RESOURCE_ENTRY;

/// C (строка 2028): `typedef struct ... MESSAGE_RESOURCE_BLOCK` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MESSAGE_RESOURCE_BLOCK {
    pub LowId: DWORD,
    pub HighId: DWORD,
    pub OffsetToEntries: DWORD,
}

/// C тег структуры: `struct tagMESSAGE_RESOURCE_BLOCK` (`typedef struct tagMESSAGE_RESOURCE_BLOCK {...} MESSAGE_RESOURCE_BLOCK`).
pub type tagMESSAGE_RESOURCE_BLOCK = MESSAGE_RESOURCE_BLOCK;

pub type PMESSAGE_RESOURCE_BLOCK = *mut MESSAGE_RESOURCE_BLOCK;

/// C (строка 2034): `typedef struct ... MESSAGE_RESOURCE_DATA` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MESSAGE_RESOURCE_DATA {
    pub NumberOfBlocks: DWORD,
    pub Blocks: [MESSAGE_RESOURCE_BLOCK; 1],
}

/// C тег структуры: `struct tagMESSAGE_RESOURCE_DATA` (`typedef struct tagMESSAGE_RESOURCE_DATA {...} MESSAGE_RESOURCE_DATA`).
pub type tagMESSAGE_RESOURCE_DATA = MESSAGE_RESOURCE_DATA;

pub type PMESSAGE_RESOURCE_DATA = *mut MESSAGE_RESOURCE_DATA;

/// C (строка 2050): `typedef PVOID PACCESS_TOKEN`.
pub type PACCESS_TOKEN = PVOID;

/// C (строка 2056): `typedef enum ... TOKEN_INFORMATION_CLASS`.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TOKEN_INFORMATION_CLASS {
    #[default]
    TokenUser = 1,
    TokenGroups = 2,
    TokenPrivileges = 3,
    TokenOwner = 4,
    TokenPrimaryGroup = 5,
    TokenDefaultDacl = 6,
    TokenSource = 7,
    TokenType = 8,
    TokenImpersonationLevel = 9,
    TokenStatistics = 10,
}

/// C (строка 2074): `typedef DWORD ACCESS_MASK`.
pub type ACCESS_MASK = DWORD;

pub type PACCESS_MASK = *mut DWORD;

/// C (строка 2076): `typedef struct ... GENERIC_MAPPING` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GENERIC_MAPPING {
    pub GenericRead: ACCESS_MASK,
    pub GenericWrite: ACCESS_MASK,
    pub GenericExecute: ACCESS_MASK,
    pub GenericAll: ACCESS_MASK,
}

pub type PGENERIC_MAPPING = *mut GENERIC_MAPPING;

/// C (строка 2085): `typedef struct ... SID_IDENTIFIER_AUTHORITY` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SID_IDENTIFIER_AUTHORITY {
    pub Value: [BYTE; 6],
}

pub type PSID_IDENTIFIER_AUTHORITY = *mut SID_IDENTIFIER_AUTHORITY;

pub type LPSID_IDENTIFIER_AUTHORITY = *mut SID_IDENTIFIER_AUTHORITY;

/// C (строка 2092): `typedef struct ... SID` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SID {
    pub Revision: BYTE,
    pub SubAuthorityCount: BYTE,
    pub IdentifierAuthority: SID_IDENTIFIER_AUTHORITY,
    pub SubAuthority: [DWORD; 1],
}

pub type PSID = *mut SID;

/// C (строка 2117): `typedef struct ... ACL` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ACL {
    pub AclRevision: BYTE,
    pub Sbz1: BYTE,
    pub AclSize: WORD,
    pub AceCount: WORD,
    pub Sbz2: WORD,
}

pub type PACL = *mut ACL;

/// C (строка 2138): `typedef DWORD SECURITY_INFORMATION`.
pub type SECURITY_INFORMATION = DWORD;

pub type PSECURITY_INFORMATION = *mut DWORD;

/// C (строка 2139): `typedef WORD SECURITY_DESCRIPTOR_CONTROL`.
pub type SECURITY_DESCRIPTOR_CONTROL = WORD;

pub type PSECURITY_DESCRIPTOR_CONTROL = *mut WORD;

/// C (строка 2142): `typedef struct ... SECURITY_DESCRIPTOR_RELATIVE` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SECURITY_DESCRIPTOR_RELATIVE {
    pub Revision: BYTE,
    pub Sbz1: BYTE,
    pub Control: SECURITY_DESCRIPTOR_CONTROL,
    pub Owner: DWORD,
    pub Group: DWORD,
    pub Sacl: DWORD,
    pub Dacl: DWORD,
}

pub type PISECURITY_DESCRIPTOR_RELATIVE = *mut SECURITY_DESCRIPTOR_RELATIVE;

/// C (строка 2152): `typedef struct ... SECURITY_DESCRIPTOR` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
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

/// C (строка 2174): `typedef struct ... SID_AND_ATTRIBUTES` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SID_AND_ATTRIBUTES {
    pub Sid: PSID,
    pub Attributes: DWORD,
}

/// C (строка 2237): `typedef struct ... TOKEN_USER` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TOKEN_USER {
    pub User: SID_AND_ATTRIBUTES,
}

/// C (строка 2245): `typedef struct ... TOKEN_GROUPS` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TOKEN_GROUPS {
    pub GroupCount: DWORD,
    pub Groups: [SID_AND_ATTRIBUTES; ANYSIZE_ARRAY as usize],
}

/// C (вложенный в LARGE_INTEGER): `typedef struct ... LARGE_INTEGER_DUMMYSTRUCTNAME` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LARGE_INTEGER_DUMMYSTRUCTNAME {
    pub LowPart: DWORD,
    pub HighPart: LONG,
}

/// C (строка 2254): `typedef union ... LARGE_INTEGER` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Clone, Copy)]
pub union LARGE_INTEGER {
    pub DUMMYSTRUCTNAME: LARGE_INTEGER_DUMMYSTRUCTNAME,
    pub QuadPart: LONGLONG,
}

pub type LPLARGE_INTEGER = *mut LARGE_INTEGER;

pub type PLARGE_INTEGER = *mut LARGE_INTEGER;

/// C (вложенный в ULARGE_INTEGER): `typedef struct ... ULARGE_INTEGER_DUMMYSTRUCTNAME` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ULARGE_INTEGER_DUMMYSTRUCTNAME {
    pub LowPart: DWORD,
    pub HighPart: LONG,
}

/// C (строка 2262): `typedef union ... ULARGE_INTEGER` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Clone, Copy)]
pub union ULARGE_INTEGER {
    pub DUMMYSTRUCTNAME: ULARGE_INTEGER_DUMMYSTRUCTNAME,
    pub QuadPart: LONGLONG,
}

pub type LPULARGE_INTEGER = *mut ULARGE_INTEGER;

pub type PULARGE_INTEGER = *mut ULARGE_INTEGER;

/// C (строка 2274): `typedef LARGE_INTEGER LUID`.
pub type LUID = LARGE_INTEGER;

pub type PLUID = *mut LARGE_INTEGER;

/// C (строка 2276): `typedef struct ... LUID_AND_ATTRIBUTES` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct LUID_AND_ATTRIBUTES {
    pub Luid: LUID,
    pub Attributes: DWORD,
}

/// C (строка 2285): `typedef struct ... PRIVILEGE_SET` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct PRIVILEGE_SET {
    pub PrivilegeCount: DWORD,
    pub Control: DWORD,
    pub Privilege: [LUID_AND_ATTRIBUTES; ANYSIZE_ARRAY as usize],
}

pub type PPRIVILEGE_SET = *mut PRIVILEGE_SET;

/// C (строка 2295): `typedef struct ... TOKEN_PRIVILEGES` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct TOKEN_PRIVILEGES {
    pub PrivilegeCount: DWORD,
    pub Privileges: [LUID_AND_ATTRIBUTES; ANYSIZE_ARRAY as usize],
}

pub type PTOKEN_PRIVILEGES = *mut TOKEN_PRIVILEGES;

/// C (строка 2304): `typedef struct ... TOKEN_OWNER` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TOKEN_OWNER {
    pub Owner: PSID,
}

/// C (строка 2312): `typedef struct ... TOKEN_PRIMARY_GROUP` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TOKEN_PRIMARY_GROUP {
    pub PrimaryGroup: PSID,
}

/// C (строка 2321): `typedef struct ... TOKEN_DEFAULT_DACL` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TOKEN_DEFAULT_DACL {
    pub DefaultDacl: PACL,
}

/// C (строка 2329): `typedef struct ... TOKEN_SOURCE` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct TOKEN_SOURCE {
    pub Sourcename: [CHAR; 8],
    pub SourceIdentifier: LUID,
}

/// C (строка 2338): `typedef enum ... TOKEN_TYPE`.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TOKEN_TYPE {
    #[default]
    TokenPrimary = 1,
    TokenImpersonation = 2,
}

/// C тег: `enum tagTOKEN_TYPE` (`typedef enum tagTOKEN_TYPE {...} TOKEN_TYPE`).
pub type tagTOKEN_TYPE = TOKEN_TYPE;

/// C (строка 2347): `typedef enum ... SECURITY_IMPERSONATION_LEVEL`.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SECURITY_IMPERSONATION_LEVEL {
    #[default]
    SecurityAnonymous = 0,
    SecurityIdentification = 1,
    SecurityImpersonation = 2,
    SecurityDelegation = 3,
}

pub type PSECURITY_IMPERSONATION_LEVEL = *mut SECURITY_IMPERSONATION_LEVEL;

/// C (строка 2355): `typedef BOOLEAN SECURITY_CONTEXT_TRACKING_MODE`.
pub type SECURITY_CONTEXT_TRACKING_MODE = BOOLEAN;

pub type PSECURITY_CONTEXT_TRACKING_MODE = *mut BOOLEAN;

/// C (строка 2361): `typedef struct ... SECURITY_QUALITY_OF_SERVICE` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SECURITY_QUALITY_OF_SERVICE {
    pub Length: DWORD,
    pub ImpersonationLevel: SECURITY_IMPERSONATION_LEVEL,
    pub ContextTrackingMode: SECURITY_CONTEXT_TRACKING_MODE,
    pub EffectiveOnly: WIN_BOOL,
}

pub type PSECURITY_QUALITY_OF_SERVICE = *mut SECURITY_QUALITY_OF_SERVICE;

/// C (строка 2372): `typedef struct ... TOKEN_STATISTICS` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct TOKEN_STATISTICS {
    pub TokenId: LUID,
    pub AuthenticationId: LUID,
    pub ExpirationTime: LARGE_INTEGER,
    pub TokenType: TOKEN_TYPE,
    pub ImpersonationLevel: SECURITY_IMPERSONATION_LEVEL,
    pub DynamicCharged: DWORD,
    pub DynamicAvailable: DWORD,
    pub GroupCount: DWORD,
    pub PrivilegeCount: DWORD,
    pub ModifiedId: LUID,
}

/// C (строка 2395): `typedef struct ... ACE_HEADER` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ACE_HEADER {
    pub AceType: BYTE,
    pub AceFlags: BYTE,
    pub AceSize: WORD,
}

pub type PACE_HEADER = *mut ACE_HEADER;

/// C (строка 2425): `typedef struct ... ACCESS_ALLOWED_ACE` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ACCESS_ALLOWED_ACE {
    pub Header: ACE_HEADER,
    pub Mask: DWORD,
    pub SidStart: DWORD,
}

pub type PACCESS_ALLOWED_ACE = *mut ACCESS_ALLOWED_ACE;

/// C (строка 2431): `typedef struct ... ACCESS_DENIED_ACE` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ACCESS_DENIED_ACE {
    pub Header: ACE_HEADER,
    pub Mask: DWORD,
    pub SidStart: DWORD,
}

pub type PACCESS_DENIED_ACE = *mut ACCESS_DENIED_ACE;

/// C (строка 2437): `typedef struct ... SYSTEM_AUDIT_ACE` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SYSTEM_AUDIT_ACE {
    pub Header: ACE_HEADER,
    pub Mask: DWORD,
    pub SidStart: DWORD,
}

pub type PSYSTEM_AUDIT_ACE = *mut SYSTEM_AUDIT_ACE;

/// C (строка 2443): `typedef struct ... SYSTEM_ALARM_ACE` — repr(C), поля 1:1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SYSTEM_ALARM_ACE {
    pub Header: ACE_HEADER,
    pub Mask: DWORD,
    pub SidStart: DWORD,
}

pub type PSYSTEM_ALARM_ACE = *mut SYSTEM_ALARM_ACE;

/// C (строка 2449): `typedef enum ... SID_NAME_USE`.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SID_NAME_USE {
    #[default]
    SidTypeUser = 1,
    SidTypeGroup = 2,
    SidTypeDomain = 3,
    SidTypeAlias = 4,
    SidTypeWellKnownGroup = 5,
    SidTypeDeletedAccount = 6,
    SidTypeInvalid = 7,
    SidTypeUnknown = 8,
}

/// C тег: `enum tagSID_NAME_USE` (`typedef enum tagSID_NAME_USE {...} SID_NAME_USE`).
pub type tagSID_NAME_USE = SID_NAME_USE;

pub type PSID_NAME_USE = *mut SID_NAME_USE;

// === Прототипы функций (строки 1046-1048, только объявления) ====================
extern "C" {
    /// C (строки 1046-1047): `DWORD WINAPI UnhandledExceptionFilter(PEXCEPTION_POINTERS)`.
    pub fn UnhandledExceptionFilter(epointers: *mut EXCEPTION_POINTERS) -> DWORD;
    /// C (строки 1047-1048): `LPTOP_LEVEL_EXCEPTION_FILTER WINAPI SetUnhandledExceptionFilter(...)`.
    pub fn SetUnhandledExceptionFilter(filter: PTOP_LEVEL_EXCEPTION_FILTER) -> LPTOP_LEVEL_EXCEPTION_FILTER;
}

#[cfg(test)]
mod tests {
    use super::*;
    fn assert_bit_eq<T>(name: &str, got: T) where T: PartialEq + core::fmt::Debug { let _ = (name, got); }

    #[test]
    fn dll_and_processor_consts() {
        assert_eq!(DLL_PROCESS_DETACH, 0);
        assert_eq!(DLL_PROCESS_ATTACH, 1);
        assert_eq!(DLL_THREAD_ATTACH, 2);
        assert_eq!(DLL_THREAD_DETACH, 3);
        assert_eq!(PROCESSOR_ARCHITECTURE_INTEL, 0);
        assert_eq!(PROCESSOR_ARCHITECTURE_UNKNOWN, 0xffff);
        assert_eq!(ANYSIZE_ARRAY, 1);
        assert_eq!(MAXDWORD, 0xffff_ffff);
    }

    #[test]
    fn status_and_context_consts() {
        assert_eq!(STATUS_ACCESS_VIOLATION, 0xC000_0005);
        assert_eq!(STATUS_DEVICE_CONFIGURATION_ERROR, 0xC000_0182);
        assert_eq!(STATUS_DEVICE_CONFIGURATION_ERROR0xC0000182, 0xC000_0182);
        assert_eq!(CONTEXT_X86, 0x0001_0000);
        assert_eq!(CONTEXT86_FULL, CONTEXT86_CONTROL | CONTEXT86_INTEGER | CONTEXT86_SEGMENTS);
        assert_eq!(CONTEXT_ALPHA_CONTROL & CONTEXT_ALPHA, CONTEXT_ALPHA);
        assert_eq!(CONTEXT_MIPS_CONTROL, CONTEXT_R4000 | 1);
        assert_eq!(CONTEXT_PPC_CONTROL, 0x0001);
        assert_eq!(CONTEXT_SPARC_CONTROL & CONTEXT_SPARC, CONTEXT_SPARC);
        assert_eq!(EXCEPTION_MAXIMUM_PARAMETERS, 15);
        assert_eq!(SIZE_OF_80387_REGISTERS, 80);
    }

    #[test]
    fn image_consts_and_sizes() {
        assert_eq!(IMAGE_DOS_SIGNATURE, 0x5A4D);
        assert_eq!(IMAGE_NT_SIGNATURE, 0x4550);
        assert_eq!(IMAGE_NUMBEROF_DIRECTORY_ENTRIES, 16);
        assert_eq!(IMAGE_SIZEOF_SHORT_NAME, 8);
        // LP64: LIST_ENTRY — два указателя, размер зависит только от указателей
        assert_eq!(core::mem::size_of::<LIST_ENTRY>(), 2 * core::mem::size_of::<*mut core::ffi::c_void>());
        assert_eq!(core::mem::size_of::<SINGLE_LIST_ENTRY>(), core::mem::size_of::<*mut core::ffi::c_void>());
        assert_eq!(SECURITY_DESCRIPTOR_MIN_LENGTH, core::mem::size_of::<SECURITY_DESCRIPTOR>());
        // ANYSIZE_ARRAY-массивы в LP64-порте имеют длину 1
        assert_eq!(core::mem::size_of::<TOKEN_GROUPS>(), core::mem::size_of::<DWORD>() + core::mem::size_of::<SID_AND_ATTRIBUTES>());
    }

    #[test]
    fn enums_and_security_consts() {
        assert_eq!(TOKEN_INFORMATION_CLASS::TokenUser as i32, 1);
        assert_eq!(TOKEN_INFORMATION_CLASS::TokenStatistics as i32, 10);
        assert_eq!(TOKEN_TYPE::TokenPrimary as i32, 1);
        assert_eq!(TOKEN_TYPE::TokenImpersonation as i32, 2);
        assert_eq!(SECURITY_IMPERSONATION_LEVEL::SecurityAnonymous as i32, 0);
        assert_eq!(SECURITY_IMPERSONATION_LEVEL::SecurityDelegation as i32, 3);
        assert_eq!(SID_NAME_USE::SidTypeUser as i32, 1);
        assert_eq!(SID_NAME_USE::SidTypeUnknown as i32, 8);
        assert_eq!(GENERIC_READ, 0x8000_0000);
        assert_eq!(DELETE, 0x0001_0000);
        assert_eq!(FILE_ATTRIBUTE_DIRECTORY, 0x10);
        assert_eq!(REG_DWORD, 4);
        assert_eq!(REG_DWORD_LITTLE_ENDIAN, 4);
        assert_eq!(KEY_QUERY_VALUE, 0x0001);
        assert_eq!(SECURITY_WORLD_SID_AUTHORITY.Value, [0, 0, 0, 0, 0, 1]);
        assert_eq!(IMAGE_ARCHIVE_START, "!<arch>\n");
    }

    #[test]
    fn macro_fns() {
        assert_eq!(BTYPE(0x1f), 0xf);
        assert!(ISPTR(IMAGE_SYM_DTYPE_POINTER << N_BTSHFT));
        assert!(ISFCN(IMAGE_SYM_DTYPE_FUNCTION << N_BTSHFT));
        assert!(ISARY(IMAGE_SYM_DTYPE_ARRAY << N_BTSHFT));
        assert!(ISTAG(IMAGE_SYM_CLASS_STRUCT_TAG));
        assert!(!ISTAG(IMAGE_SYM_CLASS_NULL));
        assert_eq!(DECREF(INCREF(0x1234)), 0x1234 & !N_BTMASK | (0x1234 & N_BTMASK));
        assert!(IMAGE_SNAP_BY_ORDINAL(IMAGE_ORDINAL_FLAG));
        assert_eq!(IMAGE_ORDINAL(0x1_8000_0005), 5);
        assert_eq!(FIELD_OFFSET!(CONTEXT86, SegGs), 7 * core::mem::size_of::<DWORD>() + core::mem::size_of::<FLOATING_SAVE_AREA>());
    }

    #[test]
    fn bitfields_fpo() {
        let mut f = FPO_DATA::default();
        f.set_cbProlog(0xAB);
        f.set_cbFrame(3);
        assert_eq!(f.cbProlog(), 0xAB);
        assert_eq!(f.cbFrame(), 3);
        assert_eq!(f.cbRegs(), 0);
        let mut e = IMAGE_RESOURCE_DIRECTORY_ENTRY_u1_s::default();
        e.set_NameOffset(0x1234);
        e.set_NameIsString(1);
        assert_eq!(e.NameOffset(), 0x1234);
        assert_eq!(e.NameIsString(), 1);
    }

    #[test]
    fn rtl_memory() {
        let mut dst = [0u8; 4];
        let src = [1u8, 2, 3, 4];
        unsafe {
            RtlCopyMemory(dst.as_mut_ptr() as *mut core::ffi::c_void, src.as_ptr() as *const core::ffi::c_void, 4);
            assert!(RtlEqualMemory(dst.as_ptr() as *const core::ffi::c_void, src.as_ptr() as *const core::ffi::c_void, 4));
            RtlZeroMemory(dst.as_mut_ptr() as *mut core::ffi::c_void, 4);
            assert_eq!(dst, [0, 0, 0, 0]);
            RtlFillMemory(dst.as_mut_ptr() as *mut core::ffi::c_void, 4, 0xFF);
            assert_eq!(dst, [0xFF; 4]);
            RtlMoveMemory(dst.as_mut_ptr() as *mut core::ffi::c_void, src.as_ptr() as *const core::ffi::c_void, 2);
            assert_eq!(dst[..2], [1, 2]);
        }
    }
}
