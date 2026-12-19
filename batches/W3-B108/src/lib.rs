//! Порт `xash3d/loader/wine/msacm.h` (935 строк) — заголовок Wine/MS ACM
//! (Audio Compression Manager): константы, callback-typedef'ы,
//! `#[repr(C)]`-структуры деталей/выбора/потоков и объявления функций
//! Win16/Win32 (`acm*`).
//!
//! Граница порта: в заголовке только объявления (типы/константы/прототипы),
//! тел нет — все 71 функция объявлена блоком `extern "C"` с точными
//! сигнатурами; линковка символов и реализация — на интеграторе
//! (см. NEEDS в SUMMARY.md). Логики для чистой реализации в файле нет,
//! поэтому трейт-бэкенд не заводится: это чистый header-порт.
//!
//! Зависимые типы из `#include "windef.h"` / `"driver.h"` / `"mmreg.h"`
//! этого же дерева повторены локально с пометкой `dedup` (при слиянии —
//! один канонический набор, как в соседнем батче W3-B102 для driver.h):
//! `DWORD` = `unsigned long`, `UINT` = `unsigned int`,
//! `LPARAM`/`LRESULT` = `long`, `CHAR` = `char`, `WCHAR` = `unsigned short`.
//! Ширина `c_long`/`c_ulong` — хостовая (LP64 Linux, как собирается сам
//! loader; на Win32/LLP64 и i386 `long` 32-битный — см. NEEDS).
//!
//! Handles: ветка без `STRICT` в `windef.h` — `HANDLE` = `UINT`, а
//! `DECLARE_HANDLE(HACMDRIVER)` и т.п. — просто алиасы `HANDLE`;
//! 16-битные аналоги — `HANDLE16` = `UINT16` (u16). Портируется
//! фактическая сборка loader'а (без `STRICT`), как в W3-B102.
//!
//! `WINAPI`/`CALLBACK` (`__stdcall`) на x86_64 в `windef.h` пустые макросы,
//! поэтому все функции и callback'и — `extern "C"` (на i386 понадобился бы
//! `stdcall`).
//!
//! `MM_STREAM_OPEN`/`CLOSE`/`DONE` в включённых заголовках этого дерева
//! (`windef.h`/`driver.h`/`mmreg.h`) не определены — в оригинальном
//! `mmsystem.h` их нет; значения взяты из WinSDK (`mmsyscom.h`:
//! 0x3D4/0x3D5/0x3D6, блок «these are used by msacm.h») и помечены `dedup`.

#![allow(non_camel_case_types, non_snake_case, non_upper_case_globals, dead_code)]

use std::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void};

// =====================================================================
// dedup: типы из wine/windef.h (локальные копии, заменить каноническими)
// =====================================================================

/// integrator: dedup with windef.h — C `unsigned long`.
pub type DWORD = c_ulong;
/// integrator: dedup with windef.h — C `unsigned int`.
pub type UINT = c_uint;
/// integrator: dedup with windef.h — C `unsigned short`.
pub type WORD = u16;
/// integrator: dedup with windef.h — C `char`.
pub type CHAR = c_char;
/// integrator: dedup with windef.h — C `unsigned short` (UTF-16 code unit).
pub type WCHAR = u16;
/// integrator: dedup with windef.h — C `unsigned char`.
pub type BYTE = u8;
/// integrator: dedup with windef.h — C `long`.
pub type LONG = c_long;
/// integrator: dedup with windef.h — C `int`.
pub type INT = c_int;
/// integrator: dedup with windef.h — C `void`.
pub type VOID = c_void;
/// integrator: dedup with windef.h — C `int` (Win32 BOOL-результат).
pub type WIN_BOOL = c_int;
/// integrator: dedup with windef.h — C `UINT` (`WPARAM`).
pub type WPARAM = UINT;
/// integrator: dedup with windef.h — C `long` (`LPARAM`).
pub type LPARAM = c_long;
/// integrator: dedup with windef.h — C `long` (`LRESULT`).
pub type LRESULT = c_long;
/// integrator: dedup with windef.h — C `BYTE *`.
pub type LPBYTE = *mut BYTE;
/// integrator: dedup with windef.h — C `VOID *`.
pub type LPVOID = *mut VOID;
/// integrator: dedup with windef.h — C `CHAR *`.
pub type LPSTR = *mut CHAR;
/// integrator: dedup with windef.h — C `const CHAR *`.
pub type LPCSTR = *const CHAR;
/// integrator: dedup with windef.h — C `WCHAR *`.
pub type LPWSTR = *mut WCHAR;
/// integrator: dedup with windef.h — C `const WCHAR *`.
pub type LPCWSTR = *const WCHAR;
/// integrator: dedup with windef.h — C `DWORD *`.
pub type LPDWORD = *mut DWORD;

/// integrator: dedup with windef.h — C `HANDLE` в ветке без `STRICT`
/// (`typedef UINT HANDLE`), т.е. `u32`, а не указатель.
pub type HANDLE = UINT;
/// integrator: dedup with windef.h — C `DECLARE_HANDLE(HACMDRIVERID)` без `STRICT`.
pub type HACMDRIVERID = HANDLE;
/// integrator: dedup with windef.h — C `DECLARE_HANDLE(HACMDRIVER)` без `STRICT`.
pub type HACMDRIVER = HANDLE;
/// integrator: dedup with windef.h — C `DECLARE_HANDLE(HACMOBJ)` без `STRICT`.
pub type HACMOBJ = HANDLE;
/// integrator: dedup with windef.h — C `DECLARE_HANDLE(HACMSTREAM)` без `STRICT`.
pub type HACMSTREAM = HANDLE;
/// integrator: dedup with windef.h — C `DECLARE_HANDLE(HICON)` без `STRICT`.
pub type HICON = HANDLE;
/// integrator: dedup with windef.h — C `DECLARE_HANDLE(HINSTANCE)` без `STRICT`.
pub type HINSTANCE = HANDLE;
/// integrator: dedup with windef.h — C `DECLARE_HANDLE(HWND)` без `STRICT`.
pub type HWND = HANDLE;

/// integrator: dedup with windef.h — C `unsigned short` (windef16.h).
pub type UINT16 = u16;
/// integrator: dedup with windef.h — C `unsigned short` (результат 16-бит BOOL).
pub type WIN_BOOL16 = u16;
/// integrator: dedup with windef.h — C `UINT16` (`WPARAM16`).
pub type WPARAM16 = UINT16;
/// integrator: dedup with windef.h — C `HANDLE16` (`typedef UINT16 HANDLE16`).
pub type HANDLE16 = UINT16;
/// integrator: dedup with windef.h — C `DECLARE_HANDLE16(HACMDRIVERID)` ⇒ `HACMDRIVERID16`.
pub type HACMDRIVERID16 = HANDLE16;
/// integrator: dedup with windef.h — C `DECLARE_HANDLE16(HACMDRIVER)` ⇒ `HACMDRIVER16`.
pub type HACMDRIVER16 = HANDLE16;
/// integrator: dedup with windef.h — C `DECLARE_HANDLE16(HACMOBJ)` ⇒ `HACMOBJ16`.
pub type HACMOBJ16 = HANDLE16;
/// integrator: dedup with windef.h — C `DECLARE_HANDLE16(HACMSTREAM)` ⇒ `HACMSTREAM16`.
pub type HACMSTREAM16 = HANDLE16;
/// integrator: dedup with windef.h — C `DECLARE_HANDLE16(HICON)` ⇒ `HICON16`.
pub type HICON16 = HANDLE16;
/// integrator: dedup with windef.h — C `DECLARE_HANDLE16(HINSTANCE)` ⇒ `HINSTANCE16`.
pub type HINSTANCE16 = HANDLE16;
/// integrator: dedup with windef.h — C `DECLARE_HANDLE16(HWND)` ⇒ `HWND16`.
pub type HWND16 = HANDLE16;

// Указатели на handle'ы (`DECLARE_HANDLE`/`DECLARE_HANDLE16` в windef.h
// также порождают `P<x>`/`LP<x>` (и `NP<x>16`); здесь — только те,
// что встречаются в сигнатурах msacm.h).

/// integrator: dedup with windef.h — C `HACMDRIVERID *`.
pub type PHACMDRIVERID = *mut HACMDRIVERID;
/// integrator: dedup with windef.h — C `HACMDRIVERID *` (LP-алиас того же).
pub type LPHACMDRIVERID = *mut HACMDRIVERID;
/// integrator: dedup with windef.h — C `HACMDRIVER *`.
pub type PHACMDRIVER = *mut HACMDRIVER;
/// integrator: dedup with windef.h — C `HACMDRIVER *` (LP-алиас того же).
pub type LPHACMDRIVER = *mut HACMDRIVER;
/// integrator: dedup with windef.h — C `HACMOBJ *`.
pub type PHACMOBJ = *mut HACMOBJ;
/// integrator: dedup with windef.h — C `HACMOBJ *` (LP-алиас того же).
pub type LPHACMOBJ = *mut HACMOBJ;
/// integrator: dedup with windef.h — C `HACMSTREAM *`.
pub type PHACMSTREAM = *mut HACMSTREAM;
/// integrator: dedup with windef.h — C `HACMSTREAM *` (LP-алиас того же).
pub type LPHACMSTREAM = *mut HACMSTREAM;

/// integrator: dedup with windef.h — C `HACMDRIVERID16 *`.
pub type PHACMDRIVERID16 = *mut HACMDRIVERID16;
/// integrator: dedup with windef.h — C `HACMDRIVERID16 *` (NP-алиас).
pub type NPHACMDRIVERID16 = *mut HACMDRIVERID16;
/// integrator: dedup with windef.h — C `HACMDRIVERID16 *` (LP-алиас).
pub type LPHACMDRIVERID16 = *mut HACMDRIVERID16;
/// integrator: dedup with windef.h — C `HACMDRIVER16 *`.
pub type PHACMDRIVER16 = *mut HACMDRIVER16;
/// integrator: dedup with windef.h — C `HACMDRIVER16 *` (NP-алиас).
pub type NPHACMDRIVER16 = *mut HACMDRIVER16;
/// integrator: dedup with windef.h — C `HACMDRIVER16 *` (LP-алиас).
pub type LPHACMDRIVER16 = *mut HACMDRIVER16;
/// integrator: dedup with windef.h — C `HACMOBJ16 *`.
pub type PHACMOBJ16 = *mut HACMOBJ16;
/// integrator: dedup with windef.h — C `HACMOBJ16 *` (NP-алиас).
pub type NPHACMOBJ16 = *mut HACMOBJ16;
/// integrator: dedup with windef.h — C `HACMOBJ16 *` (LP-алиас).
pub type LPHACMOBJ16 = *mut HACMOBJ16;
/// integrator: dedup with windef.h — C `HACMSTREAM16 *`.
pub type PHACMSTREAM16 = *mut HACMSTREAM16;
/// integrator: dedup with windef.h — C `HACMSTREAM16 *` (NP-алиас).
pub type NPHACMSTREAM16 = *mut HACMSTREAM16;
/// integrator: dedup with windef.h — C `HACMSTREAM16 *` (LP-алиас).
pub type LPHACMSTREAM16 = *mut HACMSTREAM16;

// =====================================================================
// dedup: типы и константы из wine/driver.h и wine/mmreg.h
// =====================================================================

/// integrator: dedup with wine/driver.h — C: `#define DRV_USER 0x4000`.
/// (Канонический порт уже есть в W3-B102; здесь локальная копия —
/// слияние обязано оставить одну.)
pub const DRV_USER: DWORD = 0x4000;

/// integrator: dedup with WinSDK mmsyscom.h (в дереве отсутствует) —
/// C: `#define MM_STREAM_OPEN 0x3D4` («these are used by msacm.h»).
pub const MM_STREAM_OPEN: UINT = 0x3D4;
/// integrator: dedup with WinSDK mmsyscom.h — C: `#define MM_STREAM_CLOSE 0x3D5`.
pub const MM_STREAM_CLOSE: UINT = 0x3D5;
/// integrator: dedup with WinSDK mmsyscom.h — C: `#define MM_STREAM_DONE 0x3D6`.
pub const MM_STREAM_DONE: UINT = 0x3D6;

/// integrator: dedup with wine/mmreg.h — C: `#define WAVE_FORMAT_PCM 1`
/// (в msacm.h — под `#if !defined(WAVE_FORMAT_PCM)`; в mmreg.h этого
/// дерева макрос не определён, значение — из WinSDK mmreg.h).
pub const WAVE_FORMAT_PCM: WORD = 1;

/// integrator: dedup with wine/mmreg.h — C: `__attribute__((packed))`
/// `WAVEFILTER` (поля в исходном порядке).
#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WAVEFILTER {
    pub cbStruct: DWORD,
    pub dwFilterTag: DWORD,
    pub fdwFilter: DWORD,
    pub dwReserved: [DWORD; 5],
}
/// integrator: dedup with wine/mmreg.h — C: `WAVEFILTER *`.
pub type PWAVEFILTER = *mut WAVEFILTER;
/// integrator: dedup with wine/mmreg.h — C: `WAVEFILTER *` (NP-алиас).
pub type NPWAVEFILTER = *mut WAVEFILTER;
/// integrator: dedup with wine/mmreg.h — C: `WAVEFILTER *` (LP-алиас).
pub type LPWAVEFILTER = *mut WAVEFILTER;

/// integrator: dedup with wine/mmreg.h — C: `__attribute__((packed))`
/// `WAVEFORMATEX` (поля в исходном порядке; размер 18 байт).
#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WAVEFORMATEX {
    pub wFormatTag: WORD,
    pub nChannels: WORD,
    pub nSamplesPerSec: DWORD,
    pub nAvgBytesPerSec: DWORD,
    pub nBlockAlign: WORD,
    pub wBitsPerSample: WORD,
    pub cbSize: WORD,
}
/// integrator: dedup with wine/mmreg.h — C: `WAVEFORMATEX *`.
pub type PWAVEFORMATEX = *mut WAVEFORMATEX;
/// integrator: dedup with wine/mmreg.h — C: `WAVEFORMATEX *` (NP-алиас).
pub type NPWAVEFORMATEX = *mut WAVEFORMATEX;
/// integrator: dedup with wine/mmreg.h — C: `WAVEFORMATEX *` (LP-алиас).
pub type LPWAVEFORMATEX = *mut WAVEFORMATEX;

/// integrator: dedup with wine/vfw.h — C-макрос:
/// `mmioFOURCC(ch0, ch1, ch2, ch3)` = младший байт `ch0`, далее
/// `ch1 << 8`, `ch2 << 16`, `ch3 << 24` (в C каст к `long`; здесь —
/// к `DWORD`/`FOURCC`, как используются результат в полях структур).
pub const fn mmio_fourcc(ch0: u8, ch1: u8, ch2: u8, ch3: u8) -> DWORD {
    (ch0 as DWORD) | ((ch1 as DWORD) << 8) | ((ch2 as DWORD) << 16) | ((ch3 as DWORD) << 24)
}

// =====================================================================
// msacm.h: базовые typedef'ы (строки 14-20)
// =====================================================================

/// C: `typedef UINT16 MMVERSION16;`
pub type MMVERSION16 = UINT16;
/// C: `typedef UINT MMVERSION;`
pub type MMVERSION = UINT;
/// C: `typedef UINT16 MCIDEVICEID16;`
pub type MCIDEVICEID16 = UINT16;
/// C: `typedef UINT MCIDEVICEID;`
pub type MCIDEVICEID = UINT;
/// C: `typedef UINT16 MMRESULT16;`
pub type MMRESULT16 = UINT16;
/// C: `typedef UINT MMRESULT;`
pub type MMRESULT = UINT;
/// C: `typedef DWORD FOURCC;` — four character code.
pub type FOURCC = DWORD;

// =====================================================================
// msacm.h: константы (строки 32-199)
// =====================================================================

/// C: `#define ACMERR_BASE 512`.
pub const ACMERR_BASE: UINT = 512;
/// C: `#define ACMERR_NOTPOSSIBLE (ACMERR_BASE + 0)`.
pub const ACMERR_NOTPOSSIBLE: UINT = ACMERR_BASE + 0;
/// C: `#define ACMERR_BUSY (ACMERR_BASE + 1)`.
pub const ACMERR_BUSY: UINT = ACMERR_BASE + 1;
/// C: `#define ACMERR_UNPREPARED (ACMERR_BASE + 2)`.
pub const ACMERR_UNPREPARED: UINT = ACMERR_BASE + 2;
/// C: `#define ACMERR_CANCELED (ACMERR_BASE + 3)`.
pub const ACMERR_CANCELED: UINT = ACMERR_BASE + 3;

/// C: `#define MM_ACM_OPEN MM_STREAM_OPEN`.
pub const MM_ACM_OPEN: UINT = MM_STREAM_OPEN;
/// C: `#define MM_ACM_CLOSE MM_STREAM_CLOSE`.
pub const MM_ACM_CLOSE: UINT = MM_STREAM_CLOSE;
/// C: `#define MM_ACM_DONE MM_STREAM_DONE`.
pub const MM_ACM_DONE: UINT = MM_STREAM_DONE;

/// C: `#define ACM_DRIVERADDF_FUNCTION 0x00000003L`.
pub const ACM_DRIVERADDF_FUNCTION: DWORD = 0x0000_0003;
/// C: `#define ACM_DRIVERADDF_NOTIFYHWND 0x00000004L`.
pub const ACM_DRIVERADDF_NOTIFYHWND: DWORD = 0x0000_0004;
/// C: `#define ACM_DRIVERADDF_TYPEMASK 0x00000007L`.
pub const ACM_DRIVERADDF_TYPEMASK: DWORD = 0x0000_0007;
/// C: `#define ACM_DRIVERADDF_LOCAL 0x00000000L`.
pub const ACM_DRIVERADDF_LOCAL: DWORD = 0x0000_0000;
/// C: `#define ACM_DRIVERADDF_GLOBAL 0x00000008L`.
pub const ACM_DRIVERADDF_GLOBAL: DWORD = 0x0000_0008;

/// C: `#define ACMDRIVERDETAILS_SHORTNAME_CHARS 32`.
pub const ACMDRIVERDETAILS_SHORTNAME_CHARS: usize = 32;
/// C: `#define ACMDRIVERDETAILS_LONGNAME_CHARS 128`.
pub const ACMDRIVERDETAILS_LONGNAME_CHARS: usize = 128;
/// C: `#define ACMDRIVERDETAILS_COPYRIGHT_CHARS 80`.
pub const ACMDRIVERDETAILS_COPYRIGHT_CHARS: usize = 80;
/// C: `#define ACMDRIVERDETAILS_LICENSING_CHARS 128`.
pub const ACMDRIVERDETAILS_LICENSING_CHARS: usize = 128;
/// C: `#define ACMDRIVERDETAILS_FEATURES_CHARS 512`.
pub const ACMDRIVERDETAILS_FEATURES_CHARS: usize = 512;

/// C: `#define ACMDRIVERDETAILS_FCCTYPE_AUDIOCODEC mmioFOURCC('a', 'u', 'd', 'c')`.
pub const ACMDRIVERDETAILS_FCCTYPE_AUDIOCODEC: FOURCC = mmio_fourcc(b'a', b'u', b'd', b'c');
/// C: `#define ACMDRIVERDETAILS_FCCCOMP_UNDEFINED mmioFOURCC('\0', '\0', '\0', '\0')`.
pub const ACMDRIVERDETAILS_FCCCOMP_UNDEFINED: FOURCC = mmio_fourcc(0, 0, 0, 0);

/// C: `#define ACMDRIVERDETAILS_SUPPORTF_CODEC 0x00000001L`.
pub const ACMDRIVERDETAILS_SUPPORTF_CODEC: DWORD = 0x0000_0001;
/// C: `#define ACMDRIVERDETAILS_SUPPORTF_CONVERTER 0x00000002L`.
pub const ACMDRIVERDETAILS_SUPPORTF_CONVERTER: DWORD = 0x0000_0002;
/// C: `#define ACMDRIVERDETAILS_SUPPORTF_FILTER 0x00000004L`.
pub const ACMDRIVERDETAILS_SUPPORTF_FILTER: DWORD = 0x0000_0004;
/// C: `#define ACMDRIVERDETAILS_SUPPORTF_HARDWARE 0x00000008L`.
pub const ACMDRIVERDETAILS_SUPPORTF_HARDWARE: DWORD = 0x0000_0008;
/// C: `#define ACMDRIVERDETAILS_SUPPORTF_ASYNC 0x00000010L`.
pub const ACMDRIVERDETAILS_SUPPORTF_ASYNC: DWORD = 0x0000_0010;
/// C: `#define ACMDRIVERDETAILS_SUPPORTF_LOCAL 0x40000000L`.
pub const ACMDRIVERDETAILS_SUPPORTF_LOCAL: DWORD = 0x4000_0000;
/// C: `#define ACMDRIVERDETAILS_SUPPORTF_DISABLED 0x80000000L`.
pub const ACMDRIVERDETAILS_SUPPORTF_DISABLED: DWORD = 0x8000_0000;

/// C: `#define ACM_DRIVERENUMF_NOLOCAL 0x40000000L`.
pub const ACM_DRIVERENUMF_NOLOCAL: DWORD = 0x4000_0000;
/// C: `#define ACM_DRIVERENUMF_DISABLED 0x80000000L`.
pub const ACM_DRIVERENUMF_DISABLED: DWORD = 0x8000_0000;

/// C: `#define ACM_DRIVERPRIORITYF_ENABLE 0x00000001L`.
pub const ACM_DRIVERPRIORITYF_ENABLE: DWORD = 0x0000_0001;
/// C: `#define ACM_DRIVERPRIORITYF_DISABLE 0x00000002L`.
pub const ACM_DRIVERPRIORITYF_DISABLE: DWORD = 0x0000_0002;
/// C: `#define ACM_DRIVERPRIORITYF_ABLEMASK 0x00000003L`.
pub const ACM_DRIVERPRIORITYF_ABLEMASK: DWORD = 0x0000_0003;
/// C: `#define ACM_DRIVERPRIORITYF_BEGIN 0x00010000L`.
pub const ACM_DRIVERPRIORITYF_BEGIN: DWORD = 0x0001_0000;
/// C: `#define ACM_DRIVERPRIORITYF_END 0x00020000L`.
pub const ACM_DRIVERPRIORITYF_END: DWORD = 0x0002_0000;
/// C: `#define ACM_DRIVERPRIORITYF_DEFERMASK 0x00030000L`.
pub const ACM_DRIVERPRIORITYF_DEFERMASK: DWORD = 0x0003_0000;

/// C: `#define MM_ACM_FILTERCHOOSE 0x8000`.
pub const MM_ACM_FILTERCHOOSE: UINT = 0x8000;

/// C: `#define FILTERCHOOSE_MESSAGE 0`.
pub const FILTERCHOOSE_MESSAGE: UINT = 0;
/// C: `#define FILTERCHOOSE_FILTERTAG_VERIFY (FILTERCHOOSE_MESSAGE+0)`.
pub const FILTERCHOOSE_FILTERTAG_VERIFY: UINT = FILTERCHOOSE_MESSAGE + 0;
/// C: `#define FILTERCHOOSE_FILTER_VERIFY (FILTERCHOOSE_MESSAGE+1)`.
pub const FILTERCHOOSE_FILTER_VERIFY: UINT = FILTERCHOOSE_MESSAGE + 1;
/// C: `#define FILTERCHOOSE_CUSTOM_VERIFY (FILTERCHOOSE_MESSAGE+2)`.
pub const FILTERCHOOSE_CUSTOM_VERIFY: UINT = FILTERCHOOSE_MESSAGE + 2;

/// C: `#define ACMFILTERCHOOSE_STYLEF_SHOWHELP 0x00000004L`.
pub const ACMFILTERCHOOSE_STYLEF_SHOWHELP: DWORD = 0x0000_0004;
/// C: `#define ACMFILTERCHOOSE_STYLEF_ENABLEHOOK 0x00000008L`.
pub const ACMFILTERCHOOSE_STYLEF_ENABLEHOOK: DWORD = 0x0000_0008;
/// C: `#define ACMFILTERCHOOSE_STYLEF_ENABLETEMPLATE 0x00000010L`.
pub const ACMFILTERCHOOSE_STYLEF_ENABLETEMPLATE: DWORD = 0x0000_0010;
/// C: `#define ACMFILTERCHOOSE_STYLEF_ENABLETEMPLATEHANDLE 0x00000020L`.
pub const ACMFILTERCHOOSE_STYLEF_ENABLETEMPLATEHANDLE: DWORD = 0x0000_0020;
/// C: `#define ACMFILTERCHOOSE_STYLEF_INITTOFILTERSTRUCT 0x00000040L`.
pub const ACMFILTERCHOOSE_STYLEF_INITTOFILTERSTRUCT: DWORD = 0x0000_0040;
/// C: `#define ACMFILTERCHOOSE_STYLEF_CONTEXTHELP 0x00000080L`.
pub const ACMFILTERCHOOSE_STYLEF_CONTEXTHELP: DWORD = 0x0000_0080;

/// C: `#define ACMFILTERDETAILS_FILTER_CHARS 128`.
pub const ACMFILTERDETAILS_FILTER_CHARS: usize = 128;

/// C: `#define ACM_FILTERDETAILSF_INDEX 0x00000000L`.
pub const ACM_FILTERDETAILSF_INDEX: DWORD = 0x0000_0000;
/// C: `#define ACM_FILTERDETAILSF_FILTER 0x00000001L`.
pub const ACM_FILTERDETAILSF_FILTER: DWORD = 0x0000_0001;
/// C: `#define ACM_FILTERDETAILSF_QUERYMASK 0x0000000FL`.
pub const ACM_FILTERDETAILSF_QUERYMASK: DWORD = 0x0000_000F;

/// C: `#define ACMFILTERTAGDETAILS_FILTERTAG_CHARS 48`.
pub const ACMFILTERTAGDETAILS_FILTERTAG_CHARS: usize = 48;

/// C: `#define ACM_FILTERTAGDETAILSF_INDEX 0x00000000L`.
pub const ACM_FILTERTAGDETAILSF_INDEX: DWORD = 0x0000_0000;
/// C: `#define ACM_FILTERTAGDETAILSF_FILTERTAG 0x00000001L`.
pub const ACM_FILTERTAGDETAILSF_FILTERTAG: DWORD = 0x0000_0001;
/// C: `#define ACM_FILTERTAGDETAILSF_LARGESTSIZE 0x00000002L`.
pub const ACM_FILTERTAGDETAILSF_LARGESTSIZE: DWORD = 0x0000_0002;
/// C: `#define ACM_FILTERTAGDETAILSF_QUERYMASK 0x0000000FL`.
pub const ACM_FILTERTAGDETAILSF_QUERYMASK: DWORD = 0x0000_000F;

/// C: `#define ACM_FILTERENUMF_DWFILTERTAG 0x00010000L`.
pub const ACM_FILTERENUMF_DWFILTERTAG: DWORD = 0x0001_0000;

/// C: `#define ACMHELPMSGSTRINGA "acmchoose_help"`.
pub const ACMHELPMSGSTRINGA: &str = "acmchoose_help";
/// C: `#define ACMHELPMSGSTRINGW L"acmchoose_help"` — UTF-16 code units
/// без завершающего NUL (NUL в C-литерале порт не хранит).
pub const ACMHELPMSGSTRINGW: &[u16] = &[
    97, 99, 109, 99, 104, 111, 111, 115, 101, 95, 104, 101, 108, 112,
];
/// C: `#define ACMHELPMSGSTRING16 "acmchoose_help"`.
pub const ACMHELPMSGSTRING16: &str = "acmchoose_help";

/// C: `#define ACMHELPMSGCONTEXTMENUA "acmchoose_contextmenu"`.
pub const ACMHELPMSGCONTEXTMENUA: &str = "acmchoose_contextmenu";
/// C: `#define ACMHELPMSGCONTEXTMENUW L"acmchoose_contextmenu"` (UTF-16, без NUL).
pub const ACMHELPMSGCONTEXTMENUW: &[u16] = &[
    97, 99, 109, 99, 104, 111, 111, 115, 101, 95, 99, 111, 110, 116, 101, 120, 116, 109, 101, 110,
    117,
];
/// C: `#define ACMHELPMSGCONTEXTMENU16 "acmchoose_contextmenu"`.
pub const ACMHELPMSGCONTEXTMENU16: &str = "acmchoose_contextmenu";

/// C: `#define ACMHELPMSGCONTEXTHELPA "acmchoose_contexthelp"`.
pub const ACMHELPMSGCONTEXTHELPA: &str = "acmchoose_contexthelp";
/// C: `#define ACMHELPMSGCONTEXTHELPW L"acmchoose_contexthelp"` (UTF-16, без NUL).
pub const ACMHELPMSGCONTEXTHELPW: &[u16] = &[
    97, 99, 109, 99, 104, 111, 111, 115, 101, 95, 99, 111, 110, 116, 101, 120, 116, 104, 101, 108,
    112,
];
/// C: `#define ACMHELPMSGCONTEXTHELP16 "acmchoose_contexthelp"`.
pub const ACMHELPMSGCONTEXTHELP16: &str = "acmchoose_contexthelp";

/// C: `#define MM_ACM_FORMATCHOOSE 0x8000`.
pub const MM_ACM_FORMATCHOOSE: UINT = 0x8000;

/// C: `#define FORMATCHOOSE_MESSAGE 0`.
pub const FORMATCHOOSE_MESSAGE: UINT = 0;
/// C: `#define FORMATCHOOSE_FORMATTAG_VERIFY (FORMATCHOOSE_MESSAGE+0)`.
pub const FORMATCHOOSE_FORMATTAG_VERIFY: UINT = FORMATCHOOSE_MESSAGE + 0;
/// C: `#define FORMATCHOOSE_FORMAT_VERIFY (FORMATCHOOSE_MESSAGE+1)`.
pub const FORMATCHOOSE_FORMAT_VERIFY: UINT = FORMATCHOOSE_MESSAGE + 1;
/// C: `#define FORMATCHOOSE_CUSTOM_VERIFY (FORMATCHOOSE_MESSAGE+2)`.
pub const FORMATCHOOSE_CUSTOM_VERIFY: UINT = FORMATCHOOSE_MESSAGE + 2;

/// C: `#define ACMFORMATCHOOSE_STYLEF_SHOWHELP 0x00000004L`.
pub const ACMFORMATCHOOSE_STYLEF_SHOWHELP: DWORD = 0x0000_0004;
/// C: `#define ACMFORMATCHOOSE_STYLEF_ENABLEHOOK 0x00000008L`.
pub const ACMFORMATCHOOSE_STYLEF_ENABLEHOOK: DWORD = 0x0000_0008;
/// C: `#define ACMFORMATCHOOSE_STYLEF_ENABLETEMPLATE 0x00000010L`.
pub const ACMFORMATCHOOSE_STYLEF_ENABLETEMPLATE: DWORD = 0x0000_0010;
/// C: `#define ACMFORMATCHOOSE_STYLEF_ENABLETEMPLATEHANDLE 0x00000020L`.
pub const ACMFORMATCHOOSE_STYLEF_ENABLETEMPLATEHANDLE: DWORD = 0x0000_0020;
/// C: `#define ACMFORMATCHOOSE_STYLEF_INITTOWFXSTRUCT 0x00000040L`.
pub const ACMFORMATCHOOSE_STYLEF_INITTOWFXSTRUCT: DWORD = 0x0000_0040;
/// C: `#define ACMFORMATCHOOSE_STYLEF_CONTEXTHELP 0x00000080L`.
pub const ACMFORMATCHOOSE_STYLEF_CONTEXTHELP: DWORD = 0x0000_0080;

/// C: `#define ACMFORMATDETAILS_FORMAT_CHARS 128`.
pub const ACMFORMATDETAILS_FORMAT_CHARS: usize = 128;

/// C: `#define ACM_FORMATDETAILSF_INDEX 0x00000000L`.
pub const ACM_FORMATDETAILSF_INDEX: DWORD = 0x0000_0000;
/// C: `#define ACM_FORMATDETAILSF_FORMAT 0x00000001L`.
pub const ACM_FORMATDETAILSF_FORMAT: DWORD = 0x0000_0001;
/// C: `#define ACM_FORMATDETAILSF_QUERYMASK 0x0000000FL`.
pub const ACM_FORMATDETAILSF_QUERYMASK: DWORD = 0x0000_000F;

/// C: `#define ACM_FORMATENUMF_WFORMATTAG 0x00010000L`.
pub const ACM_FORMATENUMF_WFORMATTAG: DWORD = 0x0001_0000;
/// C: `#define ACM_FORMATENUMF_NCHANNELS 0x00020000L`.
pub const ACM_FORMATENUMF_NCHANNELS: DWORD = 0x0002_0000;
/// C: `#define ACM_FORMATENUMF_NSAMPLESPERSEC 0x00040000L`.
pub const ACM_FORMATENUMF_NSAMPLESPERSEC: DWORD = 0x0004_0000;
/// C: `#define ACM_FORMATENUMF_WBITSPERSAMPLE 0x00080000L`.
pub const ACM_FORMATENUMF_WBITSPERSAMPLE: DWORD = 0x0008_0000;
/// C: `#define ACM_FORMATENUMF_CONVERT 0x00100000L`.
pub const ACM_FORMATENUMF_CONVERT: DWORD = 0x0010_0000;
/// C: `#define ACM_FORMATENUMF_SUGGEST 0x00200000L`.
pub const ACM_FORMATENUMF_SUGGEST: DWORD = 0x0020_0000;
/// C: `#define ACM_FORMATENUMF_HARDWARE 0x00400000L`.
pub const ACM_FORMATENUMF_HARDWARE: DWORD = 0x0040_0000;
/// C: `#define ACM_FORMATENUMF_INPUT 0x00800000L`.
pub const ACM_FORMATENUMF_INPUT: DWORD = 0x0080_0000;
/// C: `#define ACM_FORMATENUMF_OUTPUT 0x01000000L`.
pub const ACM_FORMATENUMF_OUTPUT: DWORD = 0x0100_0000;

/// C: `#define ACM_FORMATSUGGESTF_WFORMATTAG 0x00010000L`.
pub const ACM_FORMATSUGGESTF_WFORMATTAG: DWORD = 0x0001_0000;
/// C: `#define ACM_FORMATSUGGESTF_NCHANNELS 0x00020000L`.
pub const ACM_FORMATSUGGESTF_NCHANNELS: DWORD = 0x0002_0000;
/// C: `#define ACM_FORMATSUGGESTF_NSAMPLESPERSEC 0x00040000L`.
pub const ACM_FORMATSUGGESTF_NSAMPLESPERSEC: DWORD = 0x0004_0000;
/// C: `#define ACM_FORMATSUGGESTF_WBITSPERSAMPLE 0x00080000L`.
pub const ACM_FORMATSUGGESTF_WBITSPERSAMPLE: DWORD = 0x0008_0000;
/// C: `#define ACM_FORMATSUGGESTF_TYPEMASK 0x00FF0000L`.
pub const ACM_FORMATSUGGESTF_TYPEMASK: DWORD = 0x00FF_0000;

/// C: `#define ACMFORMATTAGDETAILS_FORMATTAG_CHARS 48`.
pub const ACMFORMATTAGDETAILS_FORMATTAG_CHARS: usize = 48;

/// C: `#define ACM_FORMATTAGDETAILSF_INDEX 0x00000000L`.
pub const ACM_FORMATTAGDETAILSF_INDEX: DWORD = 0x0000_0000;
/// C: `#define ACM_FORMATTAGDETAILSF_FORMATTAG 0x00000001L`.
pub const ACM_FORMATTAGDETAILSF_FORMATTAG: DWORD = 0x0000_0001;
/// C: `#define ACM_FORMATTAGDETAILSF_LARGESTSIZE 0x00000002L`.
pub const ACM_FORMATTAGDETAILSF_LARGESTSIZE: DWORD = 0x0000_0002;
/// C: `#define ACM_FORMATTAGDETAILSF_QUERYMASK 0x0000000FL`.
pub const ACM_FORMATTAGDETAILSF_QUERYMASK: DWORD = 0x0000_000F;

/// C: `#define ACM_METRIC_COUNT_DRIVERS 1`.
pub const ACM_METRIC_COUNT_DRIVERS: UINT = 1;
/// C: `#define ACM_METRIC_COUNT_CODECS 2`.
pub const ACM_METRIC_COUNT_CODECS: UINT = 2;
/// C: `#define ACM_METRIC_COUNT_CONVERTERS 3`.
pub const ACM_METRIC_COUNT_CONVERTERS: UINT = 3;
/// C: `#define ACM_METRIC_COUNT_FILTERS 4`.
pub const ACM_METRIC_COUNT_FILTERS: UINT = 4;
/// C: `#define ACM_METRIC_COUNT_DISABLED 5`.
pub const ACM_METRIC_COUNT_DISABLED: UINT = 5;
/// C: `#define ACM_METRIC_COUNT_HARDWARE 6`.
pub const ACM_METRIC_COUNT_HARDWARE: UINT = 6;
/// C: `#define ACM_METRIC_COUNT_LOCAL_DRIVERS 20`.
pub const ACM_METRIC_COUNT_LOCAL_DRIVERS: UINT = 20;
/// C: `#define ACM_METRIC_COUNT_LOCAL_CODECS 21`.
pub const ACM_METRIC_COUNT_LOCAL_CODECS: UINT = 21;
/// C: `#define ACM_METRIC_COUNT_LOCAL_CONVERTERS 22`.
pub const ACM_METRIC_COUNT_LOCAL_CONVERTERS: UINT = 22;
/// C: `#define ACM_METRIC_COUNT_LOCAL_FILTERS 23`.
pub const ACM_METRIC_COUNT_LOCAL_FILTERS: UINT = 23;
/// C: `#define ACM_METRIC_COUNT_LOCAL_DISABLED 24`.
pub const ACM_METRIC_COUNT_LOCAL_DISABLED: UINT = 24;
/// C: `#define ACM_METRIC_HARDWARE_WAVE_INPUT 30`.
pub const ACM_METRIC_HARDWARE_WAVE_INPUT: UINT = 30;
/// C: `#define ACM_METRIC_HARDWARE_WAVE_OUTPUT 31`.
pub const ACM_METRIC_HARDWARE_WAVE_OUTPUT: UINT = 31;
/// C: `#define ACM_METRIC_MAX_SIZE_FORMAT 50`.
pub const ACM_METRIC_MAX_SIZE_FORMAT: UINT = 50;
/// C: `#define ACM_METRIC_MAX_SIZE_FILTER 51`.
pub const ACM_METRIC_MAX_SIZE_FILTER: UINT = 51;
/// C: `#define ACM_METRIC_DRIVER_SUPPORT 100`.
pub const ACM_METRIC_DRIVER_SUPPORT: UINT = 100;
/// C: `#define ACM_METRIC_DRIVER_PRIORITY 101`.
pub const ACM_METRIC_DRIVER_PRIORITY: UINT = 101;

/// C: `#define ACM_STREAMCONVERTF_BLOCKALIGN 0x00000004`.
pub const ACM_STREAMCONVERTF_BLOCKALIGN: DWORD = 0x0000_0004;
/// C: `#define ACM_STREAMCONVERTF_START 0x00000010`.
pub const ACM_STREAMCONVERTF_START: DWORD = 0x0000_0010;
/// C: `#define ACM_STREAMCONVERTF_END 0x00000020`.
pub const ACM_STREAMCONVERTF_END: DWORD = 0x0000_0020;

/// C: `#define ACMSTREAMHEADER_STATUSF_DONE 0x00010000L`.
pub const ACMSTREAMHEADER_STATUSF_DONE: DWORD = 0x0001_0000;
/// C: `#define ACMSTREAMHEADER_STATUSF_PREPARED 0x00020000L`.
pub const ACMSTREAMHEADER_STATUSF_PREPARED: DWORD = 0x0002_0000;
/// C: `#define ACMSTREAMHEADER_STATUSF_INQUEUE 0x00100000L`.
pub const ACMSTREAMHEADER_STATUSF_INQUEUE: DWORD = 0x0010_0000;

/// C: `#define ACM_STREAMOPENF_QUERY 0x00000001`.
pub const ACM_STREAMOPENF_QUERY: DWORD = 0x0000_0001;
/// C: `#define ACM_STREAMOPENF_ASYNC 0x00000002`.
pub const ACM_STREAMOPENF_ASYNC: DWORD = 0x0000_0002;
/// C: `#define ACM_STREAMOPENF_NONREALTIME 0x00000004`.
pub const ACM_STREAMOPENF_NONREALTIME: DWORD = 0x0000_0004;

/// C: `#define ACM_STREAMSIZEF_SOURCE 0x00000000L`.
pub const ACM_STREAMSIZEF_SOURCE: DWORD = 0x0000_0000;
/// C: `#define ACM_STREAMSIZEF_DESTINATION 0x00000001L`.
pub const ACM_STREAMSIZEF_DESTINATION: DWORD = 0x0000_0001;
/// C: `#define ACM_STREAMSIZEF_QUERYMASK 0x0000000FL`.
pub const ACM_STREAMSIZEF_QUERYMASK: DWORD = 0x0000_000F;

/// C: `#define ACMDM_USER (DRV_USER + 0x0000)`.
pub const ACMDM_USER: DWORD = DRV_USER + 0x0000;
/// C: `#define ACMDM_RESERVED_LOW (DRV_USER + 0x2000)`.
pub const ACMDM_RESERVED_LOW: DWORD = DRV_USER + 0x2000;
/// C: `#define ACMDM_RESERVED_HIGH (DRV_USER + 0x2FFF)`.
pub const ACMDM_RESERVED_HIGH: DWORD = DRV_USER + 0x2FFF;
/// C: `#define ACMDM_BASE ACMDM_RESERVED_LOW`.
pub const ACMDM_BASE: DWORD = ACMDM_RESERVED_LOW;
/// C: `#define ACMDM_DRIVER_ABOUT (ACMDM_BASE + 11)`.
pub const ACMDM_DRIVER_ABOUT: DWORD = ACMDM_BASE + 11;

// =====================================================================
// msacm.h: callback typedef'ы (строки 205-235 и 628-686)
// =====================================================================
// Все callback'ы в C — `CALLBACK` (`__stdcall`); на x86_64 это
// `extern "C"`. Типы — `Option<unsafe extern "C" fn(...)>`: NULL-значение
// в C (например, `pfnHook == NULL`) моделируется `None`, а `Some(f)` —
// живой указатель на функцию.
//
// SAFETY (общее для всех typedef'ов этого раздела): значения `Some(f)`
// обязаны указывать на валидную C-функцию с указанной сигнатурой и
// stdcall-соглашением вызываемого; вызывающий код (Wine/ACM) разыменует
// указатель без проверки на NULL — `None` допустим только там, где C-API
// явно разрешает NULL (хуки выбора), для enum-callback'ов вызывающий
// обязан передавать валидную функцию.

/// C: `WIN_BOOL CALLBACK (*ACMDRIVERENUMCB)(HACMDRIVERID, DWORD, DWORD)`.
///
/// SAFETY: см. общее примечание раздела; `hadid` — валидный handle драйвера.
pub type ACMDRIVERENUMCB =
    Option<unsafe extern "C" fn(HACMDRIVERID, DWORD, DWORD) -> WIN_BOOL>;
/// C: `WIN_BOOL16 CALLBACK (*ACMDRIVERENUMCB16)(HACMDRIVERID16, DWORD, DWORD)`.
///
/// SAFETY: см. общее примечание раздела.
pub type ACMDRIVERENUMCB16 =
    Option<unsafe extern "C" fn(HACMDRIVERID16, DWORD, DWORD) -> WIN_BOOL16>;

/// C: `UINT CALLBACK (*ACMFILTERCHOOSEHOOKPROCA)(HWND, UINT, WPARAM, LPARAM)`.
///
/// SAFETY: см. общее примечание раздела; `None` (NULL `pfnHook` в C)
/// допустим — диалог выбора фильтра работает без хука.
pub type ACMFILTERCHOOSEHOOKPROCA =
    Option<unsafe extern "C" fn(HWND, UINT, WPARAM, LPARAM) -> UINT>;
/// C: `UINT CALLBACK (*ACMFILTERCHOOSEHOOKPROCW)(HWND, UINT, WPARAM, LPARAM)`.
///
/// SAFETY: см. общее примечание раздела; `None` допустим.
pub type ACMFILTERCHOOSEHOOKPROCW =
    Option<unsafe extern "C" fn(HWND, UINT, WPARAM, LPARAM) -> UINT>;
/// C: `UINT CALLBACK (*ACMFILTERCHOOSEHOOKPROC16)(HWND, UINT, WPARAM, LPARAM)`
/// (именно 32-битные `HWND`/`UINT`/`WPARAM` — так в исходнике).
///
/// SAFETY: см. общее примечание раздела; `None` допустим.
pub type ACMFILTERCHOOSEHOOKPROC16 =
    Option<unsafe extern "C" fn(HWND, UINT, WPARAM, LPARAM) -> UINT>;

/// C: `UINT CALLBACK (*ACMFORMATCHOOSEHOOKPROCA)(HWND, UINT, WPARAM, LPARAM)`.
///
/// SAFETY: см. общее примечание раздела; `None` допустим.
pub type ACMFORMATCHOOSEHOOKPROCA =
    Option<unsafe extern "C" fn(HWND, UINT, WPARAM, LPARAM) -> UINT>;
/// C: `UINT CALLBACK (*ACMFORMATCHOOSEHOOKPROCW)(HWND, UINT, WPARAM, LPARAM)`.
///
/// SAFETY: см. общее примечание раздела; `None` допустим.
pub type ACMFORMATCHOOSEHOOKPROCW =
    Option<unsafe extern "C" fn(HWND, UINT, WPARAM, LPARAM) -> UINT>;
/// C: `UINT16 CALLBACK (*ACMFORMATCHOOSEHOOKPROC16)(HWND16, UINT16, WPARAM16, LPARAM)`
/// (`lParam` — 32-битный `LPARAM`, так в исходнике).
///
/// SAFETY: см. общее примечание раздела; `None` допустим.
pub type ACMFORMATCHOOSEHOOKPROC16 =
    Option<unsafe extern "C" fn(HWND16, UINT16, WPARAM16, LPARAM) -> UINT16>;

/// C: `WIN_BOOL CALLBACK (*ACMFILTERENUMCBA)(HACMDRIVERID, PACMFILTERDETAILSA, DWORD, DWORD)`.
///
/// SAFETY: см. общее примечание раздела; `pafd` указывает на валидную
/// инициализированную вызывающим структуру на время вызова.
pub type ACMFILTERENUMCBA = Option<
    unsafe extern "C" fn(HACMDRIVERID, PACMFILTERDETAILSA, DWORD, DWORD) -> WIN_BOOL,
>;
/// C: `WIN_BOOL CALLBACK (*ACMFILTERENUMCBW)(HACMDRIVERID, PACMFILTERDETAILSW, DWORD, DWORD)`.
///
/// SAFETY: см. общее примечание раздела.
pub type ACMFILTERENUMCBW = Option<
    unsafe extern "C" fn(HACMDRIVERID, PACMFILTERDETAILSW, DWORD, DWORD) -> WIN_BOOL,
>;
/// C: `WIN_BOOL16 CALLBACK (*ACMFILTERENUMCB16)(HACMDRIVERID16, LPACMFILTERDETAILS16, DWORD, DWORD)`.
///
/// SAFETY: см. общее примечание раздела.
pub type ACMFILTERENUMCB16 = Option<
    unsafe extern "C" fn(HACMDRIVERID16, LPACMFILTERDETAILS16, DWORD, DWORD) -> WIN_BOOL16,
>;

/// C: `WIN_BOOL CALLBACK (*ACMFILTERTAGENUMCBA)(HACMDRIVERID, PACMFILTERTAGDETAILSA, DWORD, DWORD)`.
///
/// SAFETY: см. общее примечание раздела.
pub type ACMFILTERTAGENUMCBA = Option<
    unsafe extern "C" fn(HACMDRIVERID, PACMFILTERTAGDETAILSA, DWORD, DWORD) -> WIN_BOOL,
>;
/// C: `WIN_BOOL CALLBACK (*ACMFILTERTAGENUMCBW)(HACMDRIVERID, PACMFILTERTAGDETAILSW, DWORD, DWORD)`.
///
/// SAFETY: см. общее примечание раздела.
pub type ACMFILTERTAGENUMCBW = Option<
    unsafe extern "C" fn(HACMDRIVERID, PACMFILTERTAGDETAILSW, DWORD, DWORD) -> WIN_BOOL,
>;
/// C: `WIN_BOOL16 CALLBACK (*ACMFILTERTAGENUMCB16)(HACMDRIVERID16, LPACMFILTERTAGDETAILS16, DWORD, DWORD)`.
///
/// SAFETY: см. общее примечание раздела.
pub type ACMFILTERTAGENUMCB16 = Option<
    unsafe extern "C" fn(HACMDRIVERID16, LPACMFILTERTAGDETAILS16, DWORD, DWORD) -> WIN_BOOL16,
>;

/// C: `WIN_BOOL CALLBACK (*ACMFORMATENUMCBA)(HACMDRIVERID, PACMFORMATDETAILSA, DWORD, DWORD)`.
///
/// SAFETY: см. общее примечание раздела.
pub type ACMFORMATENUMCBA = Option<
    unsafe extern "C" fn(HACMDRIVERID, PACMFORMATDETAILSA, DWORD, DWORD) -> WIN_BOOL,
>;
/// C: `WIN_BOOL CALLBACK (*ACMFORMATENUMCBW)(HACMDRIVERID, PACMFORMATDETAILSW, DWORD, DWORD)`.
///
/// SAFETY: см. общее примечание раздела.
pub type ACMFORMATENUMCBW = Option<
    unsafe extern "C" fn(HACMDRIVERID, PACMFORMATDETAILSW, DWORD, DWORD) -> WIN_BOOL,
>;
/// C: `WIN_BOOL16 CALLBACK (*ACMFORMATENUMCB16)(HACMDRIVERID16, LPACMFORMATDETAILS16, DWORD, DWORD)`.
///
/// SAFETY: см. общее примечание раздела.
pub type ACMFORMATENUMCB16 = Option<
    unsafe extern "C" fn(HACMDRIVERID16, LPACMFORMATDETAILS16, DWORD, DWORD) -> WIN_BOOL16,
>;

/// C: `WIN_BOOL CALLBACK (*ACMFORMATTAGENUMCBA)(HACMDRIVERID, PACMFORMATTAGDETAILSA, DWORD, DWORD)`.
///
/// SAFETY: см. общее примечание раздела.
pub type ACMFORMATTAGENUMCBA = Option<
    unsafe extern "C" fn(HACMDRIVERID, PACMFORMATTAGDETAILSA, DWORD, DWORD) -> WIN_BOOL,
>;
/// C: `WIN_BOOL CALLBACK (*ACMFORMATTAGENUMCBW)(HACMDRIVERID, PACMFORMATTAGDETAILSW, DWORD, DWORD)`.
///
/// SAFETY: см. общее примечание раздела.
pub type ACMFORMATTAGENUMCBW = Option<
    unsafe extern "C" fn(HACMDRIVERID, PACMFORMATTAGDETAILSW, DWORD, DWORD) -> WIN_BOOL,
>;
/// C: `WIN_BOOL16 CALLBACK (*ACMFORMATTAGENUMCB16)(HACMDRIVERID16, LPACMFORMATTAGDETAILS16, DWORD, DWORD)`.
///
/// SAFETY: см. общее примечание раздела.
pub type ACMFORMATTAGENUMCB16 = Option<
    unsafe extern "C" fn(HACMDRIVERID16, LPACMFORMATTAGDETAILS16, DWORD, DWORD) -> WIN_BOOL16,
>;

// =====================================================================
// msacm.h: структуры (строки 241-622), поля — в исходном порядке
// =====================================================================

/// C: `ACMDRIVERDETAILSA`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ACMDRIVERDETAILSA {
    pub cbStruct: DWORD,
    pub fccType: FOURCC,
    pub fccComp: FOURCC,
    pub wMid: WORD,
    pub wPid: WORD,
    pub vdwACM: DWORD,
    pub vdwDriver: DWORD,
    pub fdwSupport: DWORD,
    pub cFormatTags: DWORD,
    pub cFilterTags: DWORD,
    pub hicon: HICON,
    pub szShortName: [CHAR; ACMDRIVERDETAILS_SHORTNAME_CHARS],
    pub szLongName: [CHAR; ACMDRIVERDETAILS_LONGNAME_CHARS],
    pub szCopyright: [CHAR; ACMDRIVERDETAILS_COPYRIGHT_CHARS],
    pub szLicensing: [CHAR; ACMDRIVERDETAILS_LICENSING_CHARS],
    pub szFeatures: [CHAR; ACMDRIVERDETAILS_FEATURES_CHARS],
}
/// C: `ACMDRIVERDETAILSA *`.
pub type PACMDRIVERDETAILSA = *mut ACMDRIVERDETAILSA;

/// C: `ACMDRIVERDETAILSW`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ACMDRIVERDETAILSW {
    pub cbStruct: DWORD,
    pub fccType: FOURCC,
    pub fccComp: FOURCC,
    pub wMid: WORD,
    pub wPid: WORD,
    pub vdwACM: DWORD,
    pub vdwDriver: DWORD,
    pub fdwSupport: DWORD,
    pub cFormatTags: DWORD,
    pub cFilterTags: DWORD,
    pub hicon: HICON,
    pub szShortName: [WCHAR; ACMDRIVERDETAILS_SHORTNAME_CHARS],
    pub szLongName: [WCHAR; ACMDRIVERDETAILS_LONGNAME_CHARS],
    pub szCopyright: [WCHAR; ACMDRIVERDETAILS_COPYRIGHT_CHARS],
    pub szLicensing: [WCHAR; ACMDRIVERDETAILS_LICENSING_CHARS],
    pub szFeatures: [WCHAR; ACMDRIVERDETAILS_FEATURES_CHARS],
}
/// C: `ACMDRIVERDETAILSW *`.
pub type PACMDRIVERDETAILSW = *mut ACMDRIVERDETAILSW;

/// C: `ACMDRIVERDETAILS16`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ACMDRIVERDETAILS16 {
    pub cbStruct: DWORD,
    pub fccType: FOURCC,
    pub fccComp: FOURCC,
    pub wMid: WORD,
    pub wPid: WORD,
    pub vdwACM: DWORD,
    pub vdwDriver: DWORD,
    pub fdwSupport: DWORD,
    pub cFormatTags: DWORD,
    pub cFilterTags: DWORD,
    pub hicon: HICON16,
    pub szShortName: [CHAR; ACMDRIVERDETAILS_SHORTNAME_CHARS],
    pub szLongName: [CHAR; ACMDRIVERDETAILS_LONGNAME_CHARS],
    pub szCopyright: [CHAR; ACMDRIVERDETAILS_COPYRIGHT_CHARS],
    pub szLicensing: [CHAR; ACMDRIVERDETAILS_LICENSING_CHARS],
    pub szFeatures: [CHAR; ACMDRIVERDETAILS_FEATURES_CHARS],
}
/// C: `ACMDRIVERDETAILS16 *` (NP-алиас).
pub type NPACMDRIVERDETAILS16 = *mut ACMDRIVERDETAILS16;
/// C: `ACMDRIVERDETAILS16 *` (LP-алиас).
pub type LPACMDRIVERDETAILS16 = *mut ACMDRIVERDETAILS16;

/// C: `ACMFILTERCHOOSEA`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ACMFILTERCHOOSEA {
    pub cbStruct: DWORD,
    pub fdwStyle: DWORD,
    pub hwndOwner: HWND,
    pub pwfltr: PWAVEFILTER,
    pub cbwfltr: DWORD,
    pub pszTitle: LPCSTR,
    pub szFilterTag: [CHAR; ACMFILTERTAGDETAILS_FILTERTAG_CHARS],
    pub szFilter: [CHAR; ACMFILTERDETAILS_FILTER_CHARS],
    pub pszName: LPSTR,
    pub cchName: DWORD,
    pub fdwEnum: DWORD,
    pub pwfltrEnum: PWAVEFILTER,
    pub hInstance: HINSTANCE,
    pub pszTemplateName: LPCSTR,
    pub lCustData: LPARAM,
    pub pfnHook: ACMFILTERCHOOSEHOOKPROCA,
}
/// C: `ACMFILTERCHOOSEA *`.
pub type PACMFILTERCHOOSEA = *mut ACMFILTERCHOOSEA;

/// C: `ACMFILTERCHOOSEW`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ACMFILTERCHOOSEW {
    pub cbStruct: DWORD,
    pub fdwStyle: DWORD,
    pub hwndOwner: HWND,
    pub pwfltr: PWAVEFILTER,
    pub cbwfltr: DWORD,
    pub pszTitle: LPCWSTR,
    pub szFilterTag: [WCHAR; ACMFILTERTAGDETAILS_FILTERTAG_CHARS],
    pub szFilter: [WCHAR; ACMFILTERDETAILS_FILTER_CHARS],
    pub pszName: LPWSTR,
    pub cchName: DWORD,
    pub fdwEnum: DWORD,
    pub pwfltrEnum: PWAVEFILTER,
    pub hInstance: HINSTANCE,
    pub pszTemplateName: LPCWSTR,
    pub lCustData: LPARAM,
    pub pfnHook: ACMFILTERCHOOSEHOOKPROCW,
}
/// C: `ACMFILTERCHOOSEW *`.
pub type PACMFILTERCHOOSEW = *mut ACMFILTERCHOOSEW;

/// C: `ACMFILTERCHOOSE16`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ACMFILTERCHOOSE16 {
    pub cbStruct: DWORD,
    pub fdwStyle: DWORD,
    pub hwndOwner: HWND16,
    pub pwfltr: LPWAVEFILTER,
    pub cbwfltr: DWORD,
    pub pszTitle: LPCSTR,
    pub szFilterTag: [CHAR; ACMFILTERTAGDETAILS_FILTERTAG_CHARS],
    pub szFilter: [CHAR; ACMFILTERDETAILS_FILTER_CHARS],
    pub pszName: LPSTR,
    pub cchName: DWORD,
    pub fdwEnum: DWORD,
    pub pwfltrEnum: LPWAVEFILTER,
    pub hInstance: HINSTANCE16,
    pub pszTemplateName: LPCSTR,
    pub lCustData: LPARAM,
    pub pfnHook: ACMFILTERCHOOSEHOOKPROC16,
}
/// C: `ACMFILTERCHOOSE16 *` (NP-алиас).
pub type NPACMFILTERCHOOSE16 = *mut ACMFILTERCHOOSE16;
/// C: `ACMFILTERCHOOSE16 *` (LP-алиас).
pub type LPACMFILTERCHOOSE16 = *mut ACMFILTERCHOOSE16;

/// C: `ACMFILTERDETAILSA`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ACMFILTERDETAILSA {
    pub cbStruct: DWORD,
    pub dwFilterIndex: DWORD,
    pub dwFilterTag: DWORD,
    pub fdwSupport: DWORD,
    pub pwfltr: PWAVEFILTER,
    pub cbwfltr: DWORD,
    pub szFilter: [CHAR; ACMFILTERDETAILS_FILTER_CHARS],
}
/// C: `ACMFILTERDETAILSA *`.
pub type PACMFILTERDETAILSA = *mut ACMFILTERDETAILSA;

/// C: `ACMFILTERDETAILSW`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ACMFILTERDETAILSW {
    pub cbStruct: DWORD,
    pub dwFilterIndex: DWORD,
    pub dwFilterTag: DWORD,
    pub fdwSupport: DWORD,
    pub pwfltr: PWAVEFILTER,
    pub cbwfltr: DWORD,
    pub szFilter: [WCHAR; ACMFILTERDETAILS_FILTER_CHARS],
}
/// C: `ACMFILTERDETAILSW *`.
pub type PACMFILTERDETAILSW = *mut ACMFILTERDETAILSW;

/// C: `ACMFILTERDETAILS16`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ACMFILTERDETAILS16 {
    pub cbStruct: DWORD,
    pub dwFilterIndex: DWORD,
    pub dwFilterTag: DWORD,
    pub fdwSupport: DWORD,
    pub pwfltr: LPWAVEFILTER,
    pub cbwfltr: DWORD,
    pub szFilter: [CHAR; ACMFILTERDETAILS_FILTER_CHARS],
}
/// C: `ACMFILTERDETAILS16 *` (NP-алиас).
pub type NPACMFILTERDETAILS16 = *mut ACMFILTERDETAILS16;
/// C: `ACMFILTERDETAILS16 *` (LP-алиас).
pub type LPACMFILTERDETAILS16 = *mut ACMFILTERDETAILS16;

/// C: `ACMFILTERTAGDETAILSA`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ACMFILTERTAGDETAILSA {
    pub cbStruct: DWORD,
    pub dwFilterTagIndex: DWORD,
    pub dwFilterTag: DWORD,
    pub cbFilterSize: DWORD,
    pub fdwSupport: DWORD,
    pub cStandardFilters: DWORD,
    pub szFilterTag: [CHAR; ACMFILTERTAGDETAILS_FILTERTAG_CHARS],
}
/// C: `ACMFILTERTAGDETAILSA *`.
pub type PACMFILTERTAGDETAILSA = *mut ACMFILTERTAGDETAILSA;

/// C: `ACMFILTERTAGDETAILSW`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ACMFILTERTAGDETAILSW {
    pub cbStruct: DWORD,
    pub dwFilterTagIndex: DWORD,
    pub dwFilterTag: DWORD,
    pub cbFilterSize: DWORD,
    pub fdwSupport: DWORD,
    pub cStandardFilters: DWORD,
    pub szFilterTag: [WCHAR; ACMFILTERTAGDETAILS_FILTERTAG_CHARS],
}
/// C: `ACMFILTERTAGDETAILSW *`.
pub type PACMFILTERTAGDETAILSW = *mut ACMFILTERTAGDETAILSW;

/// C: `ACMFILTERTAGDETAILS16`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ACMFILTERTAGDETAILS16 {
    pub cbStruct: DWORD,
    pub dwFilterTagIndex: DWORD,
    pub dwFilterTag: DWORD,
    pub cbFilterSize: DWORD,
    pub fdwSupport: DWORD,
    pub cStandardFilters: DWORD,
    pub szFilterTag: [CHAR; ACMFILTERTAGDETAILS_FILTERTAG_CHARS],
}
/// C: `ACMFILTERTAGDETAILS16 *` (NP-алиас).
pub type NPACMFILTERTAGDETAILS16 = *mut ACMFILTERTAGDETAILS16;
/// C: `ACMFILTERTAGDETAILS16 *` (LP-алиас).
pub type LPACMFILTERTAGDETAILS16 = *mut ACMFILTERTAGDETAILS16;

/// C: `ACMFORMATCHOOSEA`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ACMFORMATCHOOSEA {
    pub cbStruct: DWORD,
    pub fdwStyle: DWORD,
    pub hwndOwner: HWND,
    pub pwfx: PWAVEFORMATEX,
    pub cbwfx: DWORD,
    pub pszTitle: LPCSTR,
    pub szFormatTag: [CHAR; ACMFORMATTAGDETAILS_FORMATTAG_CHARS],
    pub szFormat: [CHAR; ACMFORMATDETAILS_FORMAT_CHARS],
    pub pszName: LPSTR,
    pub cchName: DWORD,
    pub fdwEnum: DWORD,
    pub pwfxEnum: PWAVEFORMATEX,
    pub hInstance: HINSTANCE,
    pub pszTemplateName: LPCSTR,
    pub lCustData: LPARAM,
    pub pfnHook: ACMFORMATCHOOSEHOOKPROCA,
}
/// C: `ACMFORMATCHOOSEA *`.
pub type PACMFORMATCHOOSEA = *mut ACMFORMATCHOOSEA;

/// C: `ACMFORMATCHOOSEW`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ACMFORMATCHOOSEW {
    pub cbStruct: DWORD,
    pub fdwStyle: DWORD,
    pub hwndOwner: HWND,
    pub pwfx: PWAVEFORMATEX,
    pub cbwfx: DWORD,
    pub pszTitle: LPCWSTR,
    pub szFormatTag: [WCHAR; ACMFORMATTAGDETAILS_FORMATTAG_CHARS],
    pub szFormat: [WCHAR; ACMFORMATDETAILS_FORMAT_CHARS],
    pub pszName: LPWSTR,
    pub cchName: DWORD,
    pub fdwEnum: DWORD,
    pub pwfxEnum: PWAVEFORMATEX,
    pub hInstance: HINSTANCE,
    pub pszTemplateName: LPCWSTR,
    pub lCustData: LPARAM,
    pub pfnHook: ACMFORMATCHOOSEHOOKPROCW,
}
/// C: `ACMFORMATCHOOSEW *`.
pub type PACMFORMATCHOOSEW = *mut ACMFORMATCHOOSEW;

/// C: `ACMFORMATCHOOSE16`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ACMFORMATCHOOSE16 {
    pub cbStruct: DWORD,
    pub fdwStyle: DWORD,
    pub hwndOwner: HWND16,
    pub pwfx: LPWAVEFORMATEX,
    pub cbwfx: DWORD,
    pub pszTitle: LPCSTR,
    pub szFormatTag: [CHAR; ACMFORMATTAGDETAILS_FORMATTAG_CHARS],
    pub szFormat: [CHAR; ACMFORMATDETAILS_FORMAT_CHARS],
    pub pszName: LPSTR,
    pub cchName: DWORD,
    pub fdwEnum: DWORD,
    pub pwfxEnum: LPWAVEFORMATEX,
    pub hInstance: HINSTANCE16,
    pub pszTemplateName: LPCSTR,
    pub lCustData: LPARAM,
    pub pfnHook: ACMFORMATCHOOSEHOOKPROC16,
}
/// C: `ACMFORMATCHOOSE16 *` (NP-алиас).
pub type NPACMFORMATCHOOSE16 = *mut ACMFORMATCHOOSE16;
/// C: `ACMFORMATCHOOSE16 *` (LP-алиас).
pub type LPACMFORMATCHOOSE16 = *mut ACMFORMATCHOOSE16;

/// C: `ACMFORMATDETAILSA`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ACMFORMATDETAILSA {
    pub cbStruct: DWORD,
    pub dwFormatIndex: DWORD,
    pub dwFormatTag: DWORD,
    pub fdwSupport: DWORD,
    pub pwfx: PWAVEFORMATEX,
    pub cbwfx: DWORD,
    pub szFormat: [CHAR; ACMFORMATDETAILS_FORMAT_CHARS],
}
/// C: `ACMFORMATDETAILSA *`.
pub type PACMFORMATDETAILSA = *mut ACMFORMATDETAILSA;

/// C: `ACMFORMATDETAILSW`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ACMFORMATDETAILSW {
    pub cbStruct: DWORD,
    pub dwFormatIndex: DWORD,
    pub dwFormatTag: DWORD,
    pub fdwSupport: DWORD,
    pub pwfx: PWAVEFORMATEX,
    pub cbwfx: DWORD,
    pub szFormat: [WCHAR; ACMFORMATDETAILS_FORMAT_CHARS],
}
/// C: `ACMFORMATDETAILSW *`.
pub type PACMFORMATDETAILSW = *mut ACMFORMATDETAILSW;

/// C: `ACMFORMATDETAILS16`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ACMFORMATDETAILS16 {
    pub cbStruct: DWORD,
    pub dwFormatIndex: DWORD,
    pub dwFormatTag: DWORD,
    pub fdwSupport: DWORD,
    pub pwfx: LPWAVEFORMATEX,
    pub cbwfx: DWORD,
    pub szFormat: [CHAR; ACMFORMATDETAILS_FORMAT_CHARS],
}
/// C: `ACMFORMATDETAILS16 *` (NP-алиас).
pub type NPACMFORMATDETAILS16 = *mut ACMFORMATDETAILS16;
/// C: `ACMFORMATDETAILS16 *` (LP-алиас).
pub type LPACMFORMATDETAILS16 = *mut ACMFORMATDETAILS16;

/// C: `ACMFORMATTAGDETAILSA`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ACMFORMATTAGDETAILSA {
    pub cbStruct: DWORD,
    pub dwFormatTagIndex: DWORD,
    pub dwFormatTag: DWORD,
    pub cbFormatSize: DWORD,
    pub fdwSupport: DWORD,
    pub cStandardFormats: DWORD,
    pub szFormatTag: [CHAR; ACMFORMATTAGDETAILS_FORMATTAG_CHARS],
}
/// C: `ACMFORMATTAGDETAILSA *`.
pub type PACMFORMATTAGDETAILSA = *mut ACMFORMATTAGDETAILSA;

/// C: `ACMFORMATTAGDETAILSW`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ACMFORMATTAGDETAILSW {
    pub cbStruct: DWORD,
    pub dwFormatTagIndex: DWORD,
    pub dwFormatTag: DWORD,
    pub cbFormatSize: DWORD,
    pub fdwSupport: DWORD,
    pub cStandardFormats: DWORD,
    pub szFormatTag: [WCHAR; ACMFORMATTAGDETAILS_FORMATTAG_CHARS],
}
/// C: `ACMFORMATTAGDETAILSW *`.
pub type PACMFORMATTAGDETAILSW = *mut ACMFORMATTAGDETAILSW;

/// C: `ACMFORMATTAGDETAILS16`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ACMFORMATTAGDETAILS16 {
    pub cbStruct: DWORD,
    pub dwFormatTagIndex: DWORD,
    pub dwFormatTag: DWORD,
    pub cbFormatSize: DWORD,
    pub fdwSupport: DWORD,
    pub cStandardFormats: DWORD,
    pub szFormatTag: [CHAR; ACMFORMATTAGDETAILS_FORMATTAG_CHARS],
}
/// C: `ACMFORMATTAGDETAILS16 *` (NP-алиас).
pub type NPACMFORMATTAGDETAILS16 = *mut ACMFORMATTAGDETAILS16;
/// C: `ACMFORMATTAGDETAILS16 *` (LP-алиас).
pub type LPACMFORMATTAGDETAILS16 = *mut ACMFORMATTAGDETAILS16;

/// C: `ACMSTREAMHEADER` (в C та же структура объявлена также как
/// `ACMSTREAMHEADER16` — один `typedef struct`, два имени).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ACMSTREAMHEADER {
    pub cbStruct: DWORD,
    pub fdwStatus: DWORD,
    pub dwUser: DWORD,
    pub pbSrc: LPBYTE,
    pub cbSrcLength: DWORD,
    pub cbSrcLengthUsed: DWORD,
    pub dwSrcUser: DWORD,
    pub pbDst: LPBYTE,
    pub cbDstLength: DWORD,
    pub cbDstLengthUsed: DWORD,
    pub dwDstUser: DWORD,
    pub dwReservedDriver: [DWORD; 10],
}
/// C: `ACMSTREAMHEADER16` — алиас-имя той же структуры (строка 621).
pub type ACMSTREAMHEADER16 = ACMSTREAMHEADER;
/// C: `ACMSTREAMHEADER16 *` (NP-алиас).
pub type NPACMSTREAMHEADER16 = *mut ACMSTREAMHEADER16;
/// C: `ACMSTREAMHEADER16 *` (LP-алиас).
pub type LPACMSTREAMHEADER16 = *mut ACMSTREAMHEADER16;
/// C: `ACMSTREAMHEADER *`.
pub type PACMSTREAMHEADER = *mut ACMSTREAMHEADER;

// =====================================================================
// msacm.h: функции Win16 (строки 692-788) и Win32 (строки 794-933)
// =====================================================================
// `WINAPI` на x86_64 пуст (см. шапку модуля): все — `extern "C"`.
// SAFETY для вызывающих: указатели обязаны быть валидными на время
// вызова, handle'ы — живыми объектами ACM; callback'и — см. SAFETY
// в разделе typedef'ов выше. Символы предоставляет оригинальный
// Wine/loader-объект (см. NEEDS).

extern "C" {
    // --- Win16 ---

    /// C: `DWORD WINAPI acmGetVersion16(void);`
    pub fn acmGetVersion16() -> DWORD;
    /// C: `MMRESULT16 WINAPI acmMetrics16(HACMOBJ16, UINT16, LPVOID);`
    pub fn acmMetrics16(hao: HACMOBJ16, uMetric: UINT16, pMetric: LPVOID) -> MMRESULT16;
    /// C: `MMRESULT16 WINAPI acmDriverEnum16(ACMDRIVERENUMCB16, DWORD, DWORD);`
    pub fn acmDriverEnum16(
        fnCallback: ACMDRIVERENUMCB16,
        dwInstance: DWORD,
        fdwEnum: DWORD,
    ) -> MMRESULT16;
    /// C: `MMRESULT16 WINAPI acmDriverDetails16(HACMDRIVERID16, LPACMDRIVERDETAILS16, DWORD);`
    pub fn acmDriverDetails16(
        hadid: HACMDRIVERID16,
        padd: LPACMDRIVERDETAILS16,
        fdwDetails: DWORD,
    ) -> MMRESULT16;
    /// C: `MMRESULT16 WINAPI acmDriverAdd16(LPHACMDRIVERID16, HINSTANCE16, LPARAM, DWORD, DWORD);`
    pub fn acmDriverAdd16(
        phadid: LPHACMDRIVERID16,
        hinstModule: HINSTANCE16,
        lParam: LPARAM,
        dwPriority: DWORD,
        fdwAdd: DWORD,
    ) -> MMRESULT16;
    /// C: `MMRESULT16 WINAPI acmDriverRemove16(HACMDRIVERID16, DWORD);`
    pub fn acmDriverRemove16(hadid: HACMDRIVERID16, fdwRemove: DWORD) -> MMRESULT16;
    /// C: `MMRESULT16 WINAPI acmDriverOpen16(LPHACMDRIVER16, HACMDRIVERID16, DWORD);`
    pub fn acmDriverOpen16(
        phad: LPHACMDRIVER16,
        hadid: HACMDRIVERID16,
        fdwOpen: DWORD,
    ) -> MMRESULT16;
    /// C: `MMRESULT16 WINAPI acmDriverClose16(HACMDRIVER16, DWORD);`
    pub fn acmDriverClose16(had: HACMDRIVER16, fdwClose: DWORD) -> MMRESULT16;
    /// C: `LRESULT WINAPI acmDriverMessage16(HACMDRIVER16, UINT16, LPARAM, LPARAM);`
    pub fn acmDriverMessage16(
        had: HACMDRIVER16,
        uMsg: UINT16,
        lParam1: LPARAM,
        lParam2: LPARAM,
    ) -> LRESULT;
    /// C: `MMRESULT16 WINAPI acmDriverID16(HACMOBJ16, LPHACMDRIVERID16, DWORD);`
    pub fn acmDriverID16(
        hao: HACMOBJ16,
        phadid: LPHACMDRIVERID16,
        fdwDriverID: DWORD,
    ) -> MMRESULT16;
    /// C: `MMRESULT16 WINAPI acmDriverPriority16(HACMDRIVERID16, DWORD, DWORD);`
    pub fn acmDriverPriority16(
        hadid: HACMDRIVERID16,
        dwPriority: DWORD,
        fdwPriority: DWORD,
    ) -> MMRESULT16;
    /// C: `MMRESULT16 WINAPI acmFormatTagDetails16(HACMDRIVER16, LPACMFORMATTAGDETAILS16, DWORD);`
    pub fn acmFormatTagDetails16(
        had: HACMDRIVER16,
        paftd: LPACMFORMATTAGDETAILS16,
        fdwDetails: DWORD,
    ) -> MMRESULT16;
    /// C: `MMRESULT16 WINAPI acmFormatTagEnum16(HACMDRIVER16, LPACMFORMATTAGDETAILS16, ACMFORMATTAGENUMCB16, DWORD, DWORD);`
    pub fn acmFormatTagEnum16(
        had: HACMDRIVER16,
        paftd: LPACMFORMATTAGDETAILS16,
        fnCallback: ACMFORMATTAGENUMCB16,
        dwInstance: DWORD,
        fdwEnum: DWORD,
    ) -> MMRESULT16;
    /// C: `MMRESULT16 WINAPI acmFormatChoose16(LPACMFORMATCHOOSE16);`
    pub fn acmFormatChoose16(pafmtc: LPACMFORMATCHOOSE16) -> MMRESULT16;
    /// C: `MMRESULT16 WINAPI acmFormatDetails16(HACMDRIVER16, LPACMFORMATDETAILS16, DWORD);`
    pub fn acmFormatDetails16(
        had: HACMDRIVER16,
        pafd: LPACMFORMATDETAILS16,
        fdwDetails: DWORD,
    ) -> MMRESULT16;
    /// C: `MMRESULT16 WINAPI acmFormatEnum16(HACMDRIVER16, LPACMFORMATDETAILS16, ACMFORMATENUMCB16, DWORD, DWORD);`
    pub fn acmFormatEnum16(
        had: HACMDRIVER16,
        pafd: LPACMFORMATDETAILS16,
        fnCallback: ACMFORMATENUMCB16,
        dwInstance: DWORD,
        fdwEnum: DWORD,
    ) -> MMRESULT16;
    /// C: `MMRESULT16 WINAPI acmFormatSuggest16(HACMDRIVER16, LPWAVEFORMATEX, LPWAVEFORMATEX, DWORD, DWORD);`
    pub fn acmFormatSuggest16(
        had: HACMDRIVER16,
        pwfxSrc: LPWAVEFORMATEX,
        pwfxDst: LPWAVEFORMATEX,
        cbwfxDst: DWORD,
        fdwSuggest: DWORD,
    ) -> MMRESULT16;
    /// C: `MMRESULT16 WINAPI acmFilterTagDetails16(HACMDRIVER16, LPACMFILTERTAGDETAILS16, DWORD);`
    pub fn acmFilterTagDetails16(
        had: HACMDRIVER16,
        paftd: LPACMFILTERTAGDETAILS16,
        fdwDetails: DWORD,
    ) -> MMRESULT16;
    /// C: `MMRESULT16 WINAPI acmFilterTagEnum16(HACMDRIVER16, LPACMFILTERTAGDETAILS16, ACMFILTERTAGENUMCB16, DWORD, DWORD);`
    pub fn acmFilterTagEnum16(
        had: HACMDRIVER16,
        paftd: LPACMFILTERTAGDETAILS16,
        fnCallback: ACMFILTERTAGENUMCB16,
        dwInstance: DWORD,
        fdwEnum: DWORD,
    ) -> MMRESULT16;
    /// C: `MMRESULT16 WINAPI acmFilterChoose16(LPACMFILTERCHOOSE16);`
    pub fn acmFilterChoose16(pafltrc: LPACMFILTERCHOOSE16) -> MMRESULT16;
    /// C: `MMRESULT16 WINAPI acmFilterDetails16(HACMDRIVER16, LPACMFILTERDETAILS16, DWORD);`
    pub fn acmFilterDetails16(
        had: HACMDRIVER16,
        pafd: LPACMFILTERDETAILS16,
        fdwDetails: DWORD,
    ) -> MMRESULT16;
    /// C: `MMRESULT16 WINAPI acmFilterEnum16(HACMDRIVER16, LPACMFILTERDETAILS16, ACMFILTERENUMCB16, DWORD, DWORD);`
    pub fn acmFilterEnum16(
        had: HACMDRIVER16,
        pafd: LPACMFILTERDETAILS16,
        fnCallback: ACMFILTERENUMCB16,
        dwInstance: DWORD,
        fdwEnum: DWORD,
    ) -> MMRESULT16;
    /// C: `MMRESULT16 WINAPI acmStreamOpen16(LPHACMSTREAM16, HACMDRIVER16, LPWAVEFORMATEX, LPWAVEFORMATEX, LPWAVEFILTER, DWORD, DWORD, DWORD);`
    pub fn acmStreamOpen16(
        phas: LPHACMSTREAM16,
        had: HACMDRIVER16,
        pwfxSrc: LPWAVEFORMATEX,
        pwfxDst: LPWAVEFORMATEX,
        pwfltr: LPWAVEFILTER,
        dwCallback: DWORD,
        dwInstance: DWORD,
        fdwOpen: DWORD,
    ) -> MMRESULT16;
    /// C: `MMRESULT16 WINAPI acmStreamClose16(HACMSTREAM16, DWORD);`
    pub fn acmStreamClose16(has: HACMSTREAM16, fdwClose: DWORD) -> MMRESULT16;
    /// C: `MMRESULT16 WINAPI acmStreamSize16(HACMSTREAM16, DWORD, LPDWORD, DWORD);`
    pub fn acmStreamSize16(
        has: HACMSTREAM16,
        cbInput: DWORD,
        pdwOutputBytes: LPDWORD,
        fdwSize: DWORD,
    ) -> MMRESULT16;
    /// C: `MMRESULT16 WINAPI acmStreamConvert16(HACMSTREAM16, LPACMSTREAMHEADER16, DWORD);`
    pub fn acmStreamConvert16(
        has: HACMSTREAM16,
        pash: LPACMSTREAMHEADER16,
        fdwConvert: DWORD,
    ) -> MMRESULT16;
    /// C: `MMRESULT16 WINAPI acmStreamReset16(HACMSTREAM16, DWORD);`
    pub fn acmStreamReset16(has: HACMSTREAM16, fdwReset: DWORD) -> MMRESULT16;
    /// C: `MMRESULT16 WINAPI acmStreamPrepareHeader16(HACMSTREAM16, LPACMSTREAMHEADER16, DWORD);`
    pub fn acmStreamPrepareHeader16(
        has: HACMSTREAM16,
        pash: LPACMSTREAMHEADER16,
        fdwPrepare: DWORD,
    ) -> MMRESULT16;
    /// C: `MMRESULT16 WINAPI acmStreamUnprepareHeader16(HACMSTREAM16, LPACMSTREAMHEADER16, DWORD);`
    pub fn acmStreamUnprepareHeader16(
        has: HACMSTREAM16,
        pash: LPACMSTREAMHEADER16,
        fdwUnprepare: DWORD,
    ) -> MMRESULT16;

    // --- Win32 ---

    /// C: `MMRESULT WINAPI acmDriverAddA(PHACMDRIVERID, HINSTANCE, LPARAM, DWORD, DWORD);`
    pub fn acmDriverAddA(
        phadid: PHACMDRIVERID,
        hinstModule: HINSTANCE,
        lParam: LPARAM,
        dwPriority: DWORD,
        fdwAdd: DWORD,
    ) -> MMRESULT;
    /// C: `MMRESULT WINAPI acmDriverAddW(PHACMDRIVERID, HINSTANCE, LPARAM, DWORD, DWORD);`
    pub fn acmDriverAddW(
        phadid: PHACMDRIVERID,
        hinstModule: HINSTANCE,
        lParam: LPARAM,
        dwPriority: DWORD,
        fdwAdd: DWORD,
    ) -> MMRESULT;
    /// C: `MMRESULT WINAPI acmDriverClose(HACMDRIVER, DWORD);`
    pub fn acmDriverClose(had: HACMDRIVER, fdwClose: DWORD) -> MMRESULT;
    /// C: `MMRESULT WINAPI acmDriverDetailsA(HACMDRIVERID, PACMDRIVERDETAILSA, DWORD);`
    pub fn acmDriverDetailsA(
        hadid: HACMDRIVERID,
        padd: PACMDRIVERDETAILSA,
        fdwDetails: DWORD,
    ) -> MMRESULT;
    /// C: `MMRESULT WINAPI acmDriverDetailsW(HACMDRIVERID, PACMDRIVERDETAILSW, DWORD);`
    pub fn acmDriverDetailsW(
        hadid: HACMDRIVERID,
        padd: PACMDRIVERDETAILSW,
        fdwDetails: DWORD,
    ) -> MMRESULT;
    /// C: `MMRESULT WINAPI acmDriverEnum(ACMDRIVERENUMCB, DWORD, DWORD);`
    pub fn acmDriverEnum(
        fnCallback: ACMDRIVERENUMCB,
        dwInstance: DWORD,
        fdwEnum: DWORD,
    ) -> MMRESULT;
    /// C: `MMRESULT WINAPI acmDriverID(HACMOBJ, PHACMDRIVERID, DWORD);`
    pub fn acmDriverID(
        hao: HACMOBJ,
        phadid: PHACMDRIVERID,
        fdwDriverID: DWORD,
    ) -> MMRESULT;
    /// C: `LRESULT WINAPI acmDriverMessage(HACMDRIVER, UINT, LPARAM, LPARAM);`
    pub fn acmDriverMessage(
        had: HACMDRIVER,
        uMsg: UINT,
        lParam1: LPARAM,
        lParam2: LPARAM,
    ) -> LRESULT;
    /// C: `MMRESULT WINAPI acmDriverOpen(PHACMDRIVER, HACMDRIVERID, DWORD);`
    pub fn acmDriverOpen(
        phad: PHACMDRIVER,
        hadid: HACMDRIVERID,
        fdwOpen: DWORD,
    ) -> MMRESULT;
    /// C: `MMRESULT WINAPI acmDriverPriority(HACMDRIVERID, DWORD, DWORD);`
    pub fn acmDriverPriority(
        hadid: HACMDRIVERID,
        dwPriority: DWORD,
        fdwPriority: DWORD,
    ) -> MMRESULT;
    /// C: `MMRESULT WINAPI acmDriverRemove(HACMDRIVERID, DWORD);`
    pub fn acmDriverRemove(hadid: HACMDRIVERID, fdwRemove: DWORD) -> MMRESULT;
    /// C: `MMRESULT WINAPI acmFilterChooseA(PACMFILTERCHOOSEA);`
    pub fn acmFilterChooseA(pafltrc: PACMFILTERCHOOSEA) -> MMRESULT;
    /// C: `MMRESULT WINAPI acmFilterChooseW(PACMFILTERCHOOSEW);`
    pub fn acmFilterChooseW(pafltrc: PACMFILTERCHOOSEW) -> MMRESULT;
    /// C: `MMRESULT WINAPI acmFilterDetailsA(HACMDRIVER, PACMFILTERDETAILSA, DWORD);`
    pub fn acmFilterDetailsA(
        had: HACMDRIVER,
        pafd: PACMFILTERDETAILSA,
        fdwDetails: DWORD,
    ) -> MMRESULT;
    /// C: `MMRESULT WINAPI acmFilterDetailsW(HACMDRIVER, PACMFILTERDETAILSW, DWORD);`
    pub fn acmFilterDetailsW(
        had: HACMDRIVER,
        pafd: PACMFILTERDETAILSW,
        fdwDetails: DWORD,
    ) -> MMRESULT;
    /// C: `MMRESULT WINAPI acmFilterEnumA(HACMDRIVER, PACMFILTERDETAILSA, ACMFILTERENUMCBA, DWORD, DWORD);`
    pub fn acmFilterEnumA(
        had: HACMDRIVER,
        pafd: PACMFILTERDETAILSA,
        fnCallback: ACMFILTERENUMCBA,
        dwInstance: DWORD,
        fdwEnum: DWORD,
    ) -> MMRESULT;
    /// C: `MMRESULT WINAPI acmFilterEnumW(HACMDRIVER, PACMFILTERDETAILSW, ACMFILTERENUMCBW, DWORD, DWORD);`
    pub fn acmFilterEnumW(
        had: HACMDRIVER,
        pafd: PACMFILTERDETAILSW,
        fnCallback: ACMFILTERENUMCBW,
        dwInstance: DWORD,
        fdwEnum: DWORD,
    ) -> MMRESULT;
    /// C: `MMRESULT WINAPI acmFilterTagDetailsA(HACMDRIVER, PACMFILTERTAGDETAILSA, DWORD);`
    pub fn acmFilterTagDetailsA(
        had: HACMDRIVER,
        paftd: PACMFILTERTAGDETAILSA,
        fdwDetails: DWORD,
    ) -> MMRESULT;
    /// C: `MMRESULT WINAPI acmFilterTagDetailsW(HACMDRIVER, PACMFILTERTAGDETAILSW, DWORD);`
    pub fn acmFilterTagDetailsW(
        had: HACMDRIVER,
        paftd: PACMFILTERTAGDETAILSW,
        fdwDetails: DWORD,
    ) -> MMRESULT;
    /// C: `MMRESULT WINAPI acmFilterTagEnumA(HACMDRIVER, PACMFILTERTAGDETAILSA, ACMFILTERTAGENUMCBA, DWORD, DWORD);`
    pub fn acmFilterTagEnumA(
        had: HACMDRIVER,
        paftd: PACMFILTERTAGDETAILSA,
        fnCallback: ACMFILTERTAGENUMCBA,
        dwInstance: DWORD,
        fdwEnum: DWORD,
    ) -> MMRESULT;
    /// C: `MMRESULT WINAPI acmFilterTagEnumW(HACMDRIVER, PACMFILTERTAGDETAILSW, ACMFILTERTAGENUMCBW, DWORD, DWORD);`
    pub fn acmFilterTagEnumW(
        had: HACMDRIVER,
        paftd: PACMFILTERTAGDETAILSW,
        fnCallback: ACMFILTERTAGENUMCBW,
        dwInstance: DWORD,
        fdwEnum: DWORD,
    ) -> MMRESULT;
    /// C: `MMRESULT WINAPI acmFormatChooseA(PACMFORMATCHOOSEA);`
    pub fn acmFormatChooseA(pafmtc: PACMFORMATCHOOSEA) -> MMRESULT;
    /// C: `MMRESULT WINAPI acmFormatChooseW(PACMFORMATCHOOSEW);`
    pub fn acmFormatChooseW(pafmtc: PACMFORMATCHOOSEW) -> MMRESULT;
    /// C: `MMRESULT WINAPI acmFormatDetailsA(HACMDRIVER, PACMFORMATDETAILSA, DWORD);`
    pub fn acmFormatDetailsA(
        had: HACMDRIVER,
        pafd: PACMFORMATDETAILSA,
        fdwDetails: DWORD,
    ) -> MMRESULT;
    /// C: `MMRESULT WINAPI acmFormatDetailsW(HACMDRIVER, PACMFORMATDETAILSW, DWORD);`
    pub fn acmFormatDetailsW(
        had: HACMDRIVER,
        pafd: PACMFORMATDETAILSW,
        fdwDetails: DWORD,
    ) -> MMRESULT;
    /// C: `MMRESULT WINAPI acmFormatEnumA(HACMDRIVER, PACMFORMATDETAILSA, ACMFORMATENUMCBA, DWORD, DWORD);`
    pub fn acmFormatEnumA(
        had: HACMDRIVER,
        pafd: PACMFORMATDETAILSA,
        fnCallback: ACMFORMATENUMCBA,
        dwInstance: DWORD,
        fdwEnum: DWORD,
    ) -> MMRESULT;
    /// C: `MMRESULT WINAPI acmFormatEnumW(HACMDRIVER, PACMFORMATDETAILSW, ACMFORMATENUMCBW, DWORD, DWORD);`
    pub fn acmFormatEnumW(
        had: HACMDRIVER,
        pafd: PACMFORMATDETAILSW,
        fnCallback: ACMFORMATENUMCBW,
        dwInstance: DWORD,
        fdwEnum: DWORD,
    ) -> MMRESULT;
    /// C: `MMRESULT WINAPI acmFormatSuggest(HACMDRIVER, PWAVEFORMATEX, PWAVEFORMATEX, DWORD, DWORD);`
    pub fn acmFormatSuggest(
        had: HACMDRIVER,
        pwfxSrc: PWAVEFORMATEX,
        pwfxDst: PWAVEFORMATEX,
        cbwfxDst: DWORD,
        fdwSuggest: DWORD,
    ) -> MMRESULT;
    /// C: `MMRESULT WINAPI acmFormatTagDetailsA(HACMDRIVER, PACMFORMATTAGDETAILSA, DWORD);`
    pub fn acmFormatTagDetailsA(
        had: HACMDRIVER,
        paftd: PACMFORMATTAGDETAILSA,
        fdwDetails: DWORD,
    ) -> MMRESULT;
    /// C: `MMRESULT WINAPI acmFormatTagDetailsW(HACMDRIVER, PACMFORMATTAGDETAILSW, DWORD);`
    pub fn acmFormatTagDetailsW(
        had: HACMDRIVER,
        paftd: PACMFORMATTAGDETAILSW,
        fdwDetails: DWORD,
    ) -> MMRESULT;
    /// C: `MMRESULT WINAPI acmFormatTagEnumA(HACMDRIVER, PACMFORMATTAGDETAILSA, ACMFORMATTAGENUMCBA, DWORD, DWORD);`
    pub fn acmFormatTagEnumA(
        had: HACMDRIVER,
        paftd: PACMFORMATTAGDETAILSA,
        fnCallback: ACMFORMATTAGENUMCBA,
        dwInstance: DWORD,
        fdwEnum: DWORD,
    ) -> MMRESULT;
    /// C: `MMRESULT WINAPI acmFormatTagEnumW(HACMDRIVER, PACMFORMATTAGDETAILSW, ACMFORMATTAGENUMCBW, DWORD, DWORD);`
    pub fn acmFormatTagEnumW(
        had: HACMDRIVER,
        paftd: PACMFORMATTAGDETAILSW,
        fnCallback: ACMFORMATTAGENUMCBW,
        dwInstance: DWORD,
        fdwEnum: DWORD,
    ) -> MMRESULT;
    /// C: `DWORD WINAPI acmGetVersion(void);`
    pub fn acmGetVersion() -> DWORD;
    /// C: `MMRESULT WINAPI acmMetrics(HACMOBJ, UINT, LPVOID);`
    pub fn acmMetrics(hao: HACMOBJ, uMetric: UINT, pMetric: LPVOID) -> MMRESULT;
    /// C: `MMRESULT WINAPI acmStreamClose(HACMSTREAM, DWORD);`
    pub fn acmStreamClose(has: HACMSTREAM, fdwClose: DWORD) -> MMRESULT;
    /// C: `MMRESULT WINAPI acmStreamConvert(HACMSTREAM, PACMSTREAMHEADER, DWORD);`
    pub fn acmStreamConvert(
        has: HACMSTREAM,
        pash: PACMSTREAMHEADER,
        fdwConvert: DWORD,
    ) -> MMRESULT;
    /// C: `MMRESULT WINAPI acmStreamMessage(HACMSTREAM, UINT, LPARAM, LPARAM);`
    /// (возврат — `MMRESULT`, не `LRESULT`: как в исходнике).
    pub fn acmStreamMessage(
        has: HACMSTREAM,
        uMsg: UINT,
        lParam1: LPARAM,
        lParam2: LPARAM,
    ) -> MMRESULT;
    /// C: `MMRESULT WINAPI acmStreamOpen(PHACMSTREAM, HACMDRIVER, PWAVEFORMATEX, PWAVEFORMATEX, PWAVEFILTER, DWORD, DWORD, DWORD);`
    pub fn acmStreamOpen(
        phas: PHACMSTREAM,
        had: HACMDRIVER,
        pwfxSrc: PWAVEFORMATEX,
        pwfxDst: PWAVEFORMATEX,
        pwfltr: PWAVEFILTER,
        dwCallback: DWORD,
        dwInstance: DWORD,
        fdwOpen: DWORD,
    ) -> MMRESULT;
    /// C: `MMRESULT WINAPI acmStreamPrepareHeader(HACMSTREAM, PACMSTREAMHEADER, DWORD);`
    pub fn acmStreamPrepareHeader(
        has: HACMSTREAM,
        pash: PACMSTREAMHEADER,
        fdwPrepare: DWORD,
    ) -> MMRESULT;
    /// C: `MMRESULT WINAPI acmStreamReset(HACMSTREAM, DWORD);`
    pub fn acmStreamReset(has: HACMSTREAM, fdwReset: DWORD) -> MMRESULT;
    /// C: `MMRESULT WINAPI acmStreamSize(HACMSTREAM, DWORD, LPDWORD, DWORD);`
    pub fn acmStreamSize(
        has: HACMSTREAM,
        cbInput: DWORD,
        pdwOutputBytes: LPDWORD,
        fdwSize: DWORD,
    ) -> MMRESULT;
    /// C: `MMRESULT WINAPI acmStreamUnprepareHeader(HACMSTREAM, PACMSTREAMHEADER, DWORD);`
    pub fn acmStreamUnprepareHeader(
        has: HACMSTREAM,
        pash: PACMSTREAMHEADER,
        fdwUnprepare: DWORD,
    ) -> MMRESULT;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{offset_of, size_of};

    #[test]
    fn acmerr_and_stream_messages() {
        assert_eq!(ACMERR_BASE, 512);
        assert_eq!(ACMERR_NOTPOSSIBLE, 512);
        assert_eq!(ACMERR_BUSY, 513);
        assert_eq!(ACMERR_UNPREPARED, 514);
        assert_eq!(ACMERR_CANCELED, 515);
        assert_eq!(MM_ACM_OPEN, 0x3D4);
        assert_eq!(MM_ACM_CLOSE, 0x3D5);
        assert_eq!(MM_ACM_DONE, 0x3D6);
        assert_eq!(MM_ACM_FILTERCHOOSE, 0x8000);
        assert_eq!(MM_ACM_FORMATCHOOSE, 0x8000);
    }

    #[test]
    fn acmdm_messages() {
        assert_eq!(DRV_USER, 0x4000 as DWORD);
        assert_eq!(ACMDM_USER, 0x4000 as DWORD);
        assert_eq!(ACMDM_RESERVED_LOW, 0x6000 as DWORD);
        assert_eq!(ACMDM_RESERVED_HIGH, 0x6FFF as DWORD);
        assert_eq!(ACMDM_BASE, ACMDM_RESERVED_LOW);
        assert_eq!(ACMDM_DRIVER_ABOUT, 0x600B as DWORD);
    }

    #[test]
    fn fourcc_values() {
        assert_eq!(mmio_fourcc(b'a', b'u', b'd', b'c'), 0x6364_7561 as DWORD);
        assert_eq!(ACMDRIVERDETAILS_FCCTYPE_AUDIOCODEC, 0x6364_7561 as DWORD);
        assert_eq!(ACMDRIVERDETAILS_FCCCOMP_UNDEFINED, 0);
        assert_eq!(WAVE_FORMAT_PCM, 1);
    }

    #[test]
    fn string_consts() {
        assert_eq!(ACMHELPMSGSTRINGA, "acmchoose_help");
        assert_eq!(ACMHELPMSGSTRING16, ACMHELPMSGSTRINGA);
        let w: String = ACMHELPMSGSTRINGW.iter().map(|&c| c as u8 as char).collect();
        assert_eq!(w, "acmchoose_help");
        let w2: String = ACMHELPMSGCONTEXTMENUW.iter().map(|&c| c as u8 as char).collect();
        assert_eq!(w2, "acmchoose_contextmenu");
        let w3: String = ACMHELPMSGCONTEXTHELPW.iter().map(|&c| c as u8 as char).collect();
        assert_eq!(w3, "acmchoose_contexthelp");
    }

    #[test]
    fn wave_struct_sizes() {
        // WAVEFORMATEX — packed: 4 (два WORD) + 2 DWORD + 6 (три WORD);
        // при 32-битном DWORD было бы 18, при LP64 (c_ulong) — 26.
        assert_eq!(size_of::<WAVEFORMATEX>(), 10 + 2 * size_of::<DWORD>());
        // WAVEFILTER — 3 + 5 DWORD'ов.
        assert_eq!(size_of::<WAVEFILTER>(), 8 * size_of::<DWORD>());
    }

    #[test]
    fn stream_header_layout() {
        let d = size_of::<DWORD>();
        let p = size_of::<LPBYTE>();
        assert_eq!(offset_of!(ACMSTREAMHEADER, cbStruct), 0);
        assert_eq!(offset_of!(ACMSTREAMHEADER, pbSrc), 3 * d);
        assert_eq!(offset_of!(ACMSTREAMHEADER, cbSrcLength), 3 * d + p);
        assert_eq!(offset_of!(ACMSTREAMHEADER, dwReservedDriver), 3 * d + 2 * p + 6 * d);
        assert_eq!(size_of::<ACMSTREAMHEADER>(), 3 * d + 2 * p + 6 * d + 10 * d);
        // ACMSTREAMHEADER16 — то же имя типа (один typedef struct в C).
        assert_eq!(size_of::<ACMSTREAMHEADER16>(), size_of::<ACMSTREAMHEADER>());
    }

    #[test]
    fn driver_details_layout() {
        let d = size_of::<DWORD>();
        assert_eq!(offset_of!(ACMDRIVERDETAILSA, cbStruct), 0);
        assert_eq!(offset_of!(ACMDRIVERDETAILSA, fccType), d);
        assert_eq!(offset_of!(ACMDRIVERDETAILSA, fccComp), 2 * d);
        assert_eq!(offset_of!(ACMDRIVERDETAILSA, wMid), 3 * d);
        // CHAR-массивы A-варианта и WCHAR-массивы W-варианта: длины const'ов.
        assert_eq!(size_of::<[CHAR; ACMDRIVERDETAILS_SHORTNAME_CHARS]>(), 32);
        assert_eq!(size_of::<[WCHAR; ACMDRIVERDETAILS_FEATURES_CHARS]>(), 2 * 512);
        assert_eq!(size_of::<[CHAR; ACMFILTERDETAILS_FILTER_CHARS]>(), 128);
        assert_eq!(size_of::<[WCHAR; ACMFORMATTAGDETAILS_FORMATTAG_CHARS]>(), 2 * 48);
    }

    #[test]
    fn metrics_and_flags() {
        assert_eq!(ACM_METRIC_COUNT_DRIVERS, 1);
        assert_eq!(ACM_METRIC_COUNT_LOCAL_DRIVERS, 20);
        assert_eq!(ACM_METRIC_HARDWARE_WAVE_OUTPUT, 31);
        assert_eq!(ACM_METRIC_MAX_SIZE_FILTER, 51);
        assert_eq!(ACM_METRIC_DRIVER_PRIORITY, 101);
        assert_eq!(ACM_DRIVERADDF_TYPEMASK, 0x7 as DWORD);
        assert_eq!(ACMDRIVERDETAILS_SUPPORTF_DISABLED, 0x8000_0000 as DWORD);
        assert_eq!(ACM_FORMATSUGGESTF_TYPEMASK, 0x00FF_0000 as DWORD);
        assert_eq!(ACM_STREAMCONVERTF_START, 0x10 as DWORD);
        assert_eq!(ACMSTREAMHEADER_STATUSF_INQUEUE, 0x0010_0000 as DWORD);
        assert_eq!(FILTERCHOOSE_CUSTOM_VERIFY, 2);
        assert_eq!(FORMATCHOOSE_FORMAT_VERIFY, 1);
    }
}
