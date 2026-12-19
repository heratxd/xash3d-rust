//! Порт `xash3d/loader/wine/windef.h` (628 строк) — базовые типы Wine/MPlayer.
//!
//! Ветка сборки: LP64 (Linux x86_64, как собирается loader), без `STRICT`,
//! без `__i386__`. Отсюда:
//! - `long`/`unsigned long` — хостовые `c_long`/`c_ulong` (64 бита):
//!   `LONG`/`LPARAM`/`HRESULT`/`LRESULT`/`SCODE` = `c_long`,
//!   `DWORD`/`ULONG`/`LCID`/`LCTYPE`/`SEGPTR` = `c_ulong`;
//! - `HANDLE` — ветка без `STRICT`: `typedef UINT HANDLE`, т.е. `c_uint` (u32),
//!   а не указатель; `DECLARE_HANDLE(a)` — просто алиас `HANDLE`
//!   (+ `P<a>`/`LP<a>` указатели на него). STRICT-ветка
//!   (`struct a__ { int unused; } *a`) не портируется — см. NEEDS;
//! - `__stdcall`/`__cdecl`/`__alignp`/`RESTORE_ES` на не-i386 — пустые
//!   макросы, поэтому `CALLBACK`/`WINAPI`/etc. ничего не вносят: все
//!   callback-типы ниже — `unsafe extern "C" fn(...)`;
//! - `NONAMELESSSTRUCT`/`NONAMELESSUNION` в файле определяются пустыми,
//!   ветка с именами `s`/`u` (DUMMYSTRUCTNAME/DUMMYUNIONNAME) неактивна;
//!   анонимные union/struct в этом заголовке не используются.
//!
//! Пустые макросы оригинала без Rust-эквивалента как элементов (только
//! документация здесь): `WINELIB_NAME_AW`, `DECL_WINELIB_TYPE_AW` (пустой),
//! `__stdcall`, `__cdecl`, `__alignp`, `RESTORE_ES`, `CALLBACK`, `WINAPI`,
//! `APIPRIVATE`, `PASCAL`/`pascal`/`_pascal`, `_stdcall`, `_fastcall`,
//! `__fastcall`, `__export`, `CDECL`, `_CDECL`, `cdecl`, `_cdecl`, `WINAPIV`,
//! `APIENTRY`, `__declspec(x)`, `dllimport`, `dllexport`, `CONST` (constness
//! указателей уже зашита в типы `*const`-алиасов), `WINE_PACKED`,
//! `WINE_UNUSED`, `WINE_NORETURN` (все — `__attribute__` под GNUC / пустые),
//! `DUMMYSTRUCTNAME*`/`DUMMYUNIONNAME*` (пустые при пассивном `NONAMELESS*`).
//! `DECL_WINELIB_TYPE_AW(DATEFMT_ENUMPROC)` и т.п. в оригинале — пустые
//! макросы: суффиксных `_A`/`_W`-алиасов не создаётся, только сами типы.
//!
//! Этот файл — канонический источник типов `windef.h`/`windef16.h`: в других
//! батчах те же имена (DWORD, HANDLE, LPARAM, ...) повторены локально с
//! пометкой `integrator: dedup` и при слиянии подлежат замене определениями
//! отсюда. Зависимостей от других заголовков здесь нет (`config.h` и
//! рекурсивный `#include "windef.h"` в секции windef16 типов не вносят).

#![allow(non_snake_case, non_camel_case_types, non_upper_case_globals)]

use std::os::raw::{
    c_char, c_double, c_float, c_int, c_long, c_longlong, c_short, c_uchar, c_uint, c_ulong,
    c_ulonglong, c_ushort, c_void,
};

// =====================================================================
// Скалярные константы (FALSE/TRUE/NULL, пути, HFILE_ERROR)
// =====================================================================

/// C: `#define FALSE 0` (тип `int`).
pub const FALSE: c_int = 0;
/// C: `#define TRUE 1` (тип `int`).
pub const TRUE: c_int = 1;
/// C: `#define NULL 0`. В Rust — целое 0; для указателей на практике
/// используется `std::ptr::null()` / `NULL as *const _`.
pub const NULL: usize = 0;

/// C: `#define _MAX_PATH 260`.
pub const _MAX_PATH: c_int = 260;
/// C: `#define MAX_PATH 260`.
pub const MAX_PATH: c_int = 260;
/// C: `#define _MAX_DRIVE 3`.
pub const _MAX_DRIVE: c_int = 3;
/// C: `#define _MAX_DIR 256`.
pub const _MAX_DIR: c_int = 256;
/// C: `#define _MAX_FNAME 255`.
pub const _MAX_FNAME: c_int = 255;
/// C: `#define _MAX_EXT 256`.
pub const _MAX_EXT: c_int = 256;

// =====================================================================
// Стандартные типы данных (строки 131-164 оригинала)
// =====================================================================

/// C: `typedef void VOID;`
pub type VOID = c_void;
/// C: `typedef int INT;`
pub type INT = c_int;
/// C: `typedef unsigned int UINT;`
pub type UINT = c_uint;
/// C: `typedef unsigned short WORD;`
pub type WORD = c_ushort;
/// C: `typedef unsigned long DWORD;` — LP64: `c_ulong` (u64 на хосте).
pub type DWORD = c_ulong;
/// C: `typedef unsigned long ULONG;` — LP64: `c_ulong`.
pub type ULONG = c_ulong;
/// C: `typedef unsigned char BYTE;`
pub type BYTE = c_uchar;
/// C: `typedef long LONG;` — LP64: `c_long` (i64 на хосте).
pub type LONG = c_long;
/// C: `typedef short SHORT;`
pub type SHORT = c_short;
/// C: `typedef unsigned short USHORT;`
pub type USHORT = c_ushort;
/// C: `typedef char CHAR;`
pub type CHAR = c_char;
/// C: `typedef unsigned char UCHAR;`
pub type UCHAR = c_uchar;

/// C: `typedef LONG SCODE;`
pub type SCODE = LONG;

/// C: `typedef unsigned short WCHAR;` (16-битный символ, не `wchar_t` хоста).
pub type WCHAR = c_ushort;
/// C: `typedef int WIN_BOOL;`
pub type WIN_BOOL = c_int;
/// C: `typedef double DATE;`
pub type DATE = c_double;
/// C: `typedef double DOUBLE;`
pub type DOUBLE = c_double;
/// C: `typedef long long LONGLONG;`
pub type LONGLONG = c_longlong;
/// C: `typedef unsigned long long ULONGLONG;`
pub type ULONGLONG = c_ulonglong;

/// C (без `STRICT`): `typedef UINT HANDLE;` — u32, не указатель.
pub type HANDLE = UINT;
/// C: `typedef HANDLE *LPHANDLE;`
pub type LPHANDLE = *mut HANDLE;

// =====================================================================
// Целочисленные типы (строки 171-183)
// =====================================================================

/// C: `typedef UINT WPARAM;`
pub type WPARAM = UINT;
/// C: `typedef LONG LPARAM;` — LP64: `c_long`.
pub type LPARAM = LONG;
/// C: `typedef LONG HRESULT;` — LP64: `c_long`.
pub type HRESULT = LONG;
/// C: `typedef LONG LRESULT;` — LP64: `c_long`.
pub type LRESULT = LONG;
/// C: `typedef WORD ATOM;`
pub type ATOM = WORD;
/// C: `typedef WORD CATCHBUF[9];`
pub type CATCHBUF = [WORD; 9];
/// C: `typedef WORD *LPCATCHBUF;`
pub type LPCATCHBUF = *mut WORD;
/// C: `typedef HANDLE HHOOK;`
pub type HHOOK = HANDLE;
/// C: `typedef HANDLE HMONITOR;`
pub type HMONITOR = HANDLE;
/// C: `typedef DWORD LCID;`
pub type LCID = DWORD;
/// C: `typedef WORD LANGID;`
pub type LANGID = WORD;
/// C: `typedef DWORD LCTYPE;`
pub type LCTYPE = DWORD;
/// C: `typedef float FLOAT;`
pub type FLOAT = c_float;

// =====================================================================
// Указательные типы (строки 187-220)
// =====================================================================

/// C: `typedef VOID *PVOID;`
pub type PVOID = *mut VOID;
/// C: `typedef const void *PCVOID;`
pub type PCVOID = *const VOID;
/// C: `typedef CHAR *PCHAR;`
pub type PCHAR = *mut CHAR;
/// C: `typedef UCHAR *PUCHAR;`
pub type PUCHAR = *mut UCHAR;
/// C: `typedef BYTE *PBYTE;`
pub type PBYTE = *mut BYTE;
/// C: `typedef WORD *PWORD;`
pub type PWORD = *mut WORD;
/// C: `typedef USHORT *PUSHORT;`
pub type PUSHORT = *mut USHORT;
/// C: `typedef SHORT *PSHORT;`
pub type PSHORT = *mut SHORT;
/// C: `typedef ULONG *PULONG;`
pub type PULONG = *mut ULONG;
/// C: `typedef LONG *PLONG;`
pub type PLONG = *mut LONG;
/// C: `typedef DWORD *PDWORD;`
pub type PDWORD = *mut DWORD;

/// C: `typedef CHAR *LPSTR;`
pub type LPSTR = *mut CHAR;
/// C: `typedef CHAR *PSTR;`
pub type PSTR = *mut CHAR;
/// C: `typedef const CHAR *LPCSTR;`
pub type LPCSTR = *const CHAR;
/// C: `typedef const CHAR *PCSTR;`
pub type PCSTR = *const CHAR;
/// C: `typedef WCHAR *LPWSTR;`
pub type LPWSTR = *mut WCHAR;
/// C: `typedef WCHAR *PWSTR;`
pub type PWSTR = *mut WCHAR;
/// C: `typedef const WCHAR *LPCWSTR;`
pub type LPCWSTR = *const WCHAR;
/// C: `typedef const WCHAR *PCWSTR;`
pub type PCWSTR = *const WCHAR;
/// C: `typedef BYTE *LPBYTE;`
pub type LPBYTE = *mut BYTE;
/// C: `typedef WORD *LPWORD;`
pub type LPWORD = *mut WORD;
/// C: `typedef DWORD *LPDWORD;`
pub type LPDWORD = *mut DWORD;
/// C: `typedef LONG *LPLONG;`
pub type LPLONG = *mut LONG;
/// C: `typedef VOID *LPVOID;`
pub type LPVOID = *mut VOID;
/// C: `typedef const VOID *LPCVOID;`
pub type LPCVOID = *const VOID;
/// C: `typedef INT *PINT;`
pub type PINT = *mut INT;
/// C: `typedef INT *LPINT;`
pub type LPINT = *mut INT;
/// C: `typedef UINT *PUINT;`
pub type PUINT = *mut UINT;
/// C: `typedef UINT *LPUINT;`
pub type LPUINT = *mut UINT;
/// C: `typedef FLOAT *PFLOAT;`
pub type PFLOAT = *mut FLOAT;
/// C: `typedef FLOAT *LPFLOAT;`
pub type LPFLOAT = *mut FLOAT;
/// C: `typedef WIN_BOOL *PWIN_BOOL;`
pub type PWIN_BOOL = *mut WIN_BOOL;
/// C: `typedef WIN_BOOL *LPWIN_BOOL;`
pub type LPWIN_BOOL = *mut WIN_BOOL;

/// C: `typedef DWORD SEGPTR;` — сегментный указатель; в пользовательском
/// коде на LP64 это просто `DWORD` (`c_ulong`).
pub type SEGPTR = DWORD;

// =====================================================================
// DECLARE_HANDLE(a) без STRICT: `a` = HANDLE, `P<a>`/`LP<a>` — указатели
// =====================================================================

pub type HACMDRIVERID = HANDLE;
pub type PHACMDRIVERID = *mut HACMDRIVERID;
pub type LPHACMDRIVERID = *mut HACMDRIVERID;
pub type HACMDRIVER = HANDLE;
pub type PHACMDRIVER = *mut HACMDRIVER;
pub type LPHACMDRIVER = *mut HACMDRIVER;
pub type HACMOBJ = HANDLE;
pub type PHACMOBJ = *mut HACMOBJ;
pub type LPHACMOBJ = *mut HACMOBJ;
pub type HACMSTREAM = HANDLE;
pub type PHACMSTREAM = *mut HACMSTREAM;
pub type LPHACMSTREAM = *mut HACMSTREAM;
pub type HMETAFILEPICT = HANDLE;
pub type PHMETAFILEPICT = *mut HMETAFILEPICT;
pub type LPHMETAFILEPICT = *mut HMETAFILEPICT;

pub type HACCEL = HANDLE;
pub type PHACCEL = *mut HACCEL;
pub type LPHACCEL = *mut HACCEL;
pub type HBITMAP = HANDLE;
pub type PHBITMAP = *mut HBITMAP;
pub type LPHBITMAP = *mut HBITMAP;
pub type HBRUSH = HANDLE;
pub type PHBRUSH = *mut HBRUSH;
pub type LPHBRUSH = *mut HBRUSH;
pub type HCOLORSPACE = HANDLE;
pub type PHCOLORSPACE = *mut HCOLORSPACE;
pub type LPHCOLORSPACE = *mut HCOLORSPACE;
pub type HCURSOR = HANDLE;
pub type PHCURSOR = *mut HCURSOR;
pub type LPHCURSOR = *mut HCURSOR;
pub type HDC = HANDLE;
pub type PHDC = *mut HDC;
pub type LPHDC = *mut HDC;
pub type HDROP = HANDLE;
pub type PHDROP = *mut HDROP;
pub type LPHDROP = *mut HDROP;
pub type HDRVR = HANDLE;
pub type PHDRVR = *mut HDRVR;
pub type LPHDRVR = *mut HDRVR;
pub type HDWP = HANDLE;
pub type PHDWP = *mut HDWP;
pub type LPHDWP = *mut HDWP;
pub type HENHMETAFILE = HANDLE;
pub type PHENHMETAFILE = *mut HENHMETAFILE;
pub type LPHENHMETAFILE = *mut HENHMETAFILE;
pub type HFILE = HANDLE;
pub type PHFILE = *mut HFILE;
pub type LPHFILE = *mut HFILE;
pub type HFONT = HANDLE;
pub type PHFONT = *mut HFONT;
pub type LPHFONT = *mut HFONT;
pub type HICON = HANDLE;
pub type PHICON = *mut HICON;
pub type LPHICON = *mut HICON;
pub type HINSTANCE = HANDLE;
pub type PHINSTANCE = *mut HINSTANCE;
pub type LPHINSTANCE = *mut HINSTANCE;
pub type HKEY = HANDLE;
pub type PHKEY = *mut HKEY;
pub type LPHKEY = *mut HKEY;
pub type HMENU = HANDLE;
pub type PHMENU = *mut HMENU;
pub type LPHMENU = *mut HMENU;
pub type HMETAFILE = HANDLE;
pub type PHMETAFILE = *mut HMETAFILE;
pub type LPHMETAFILE = *mut HMETAFILE;
pub type HMIDI = HANDLE;
pub type PHMIDI = *mut HMIDI;
pub type LPHMIDI = *mut HMIDI;
pub type HMIDIIN = HANDLE;
pub type PHMIDIIN = *mut HMIDIIN;
pub type LPHMIDIIN = *mut HMIDIIN;
pub type HMIDIOUT = HANDLE;
pub type PHMIDIOUT = *mut HMIDIOUT;
pub type LPHMIDIOUT = *mut HMIDIOUT;
pub type HMIDISTRM = HANDLE;
pub type PHMIDISTRM = *mut HMIDISTRM;
pub type LPHMIDISTRM = *mut HMIDISTRM;
pub type HMIXER = HANDLE;
pub type PHMIXER = *mut HMIXER;
pub type LPHMIXER = *mut HMIXER;
pub type HMIXEROBJ = HANDLE;
pub type PHMIXEROBJ = *mut HMIXEROBJ;
pub type LPHMIXEROBJ = *mut HMIXEROBJ;
pub type HMMIO = HANDLE;
pub type PHMMIO = *mut HMMIO;
pub type LPHMMIO = *mut HMMIO;
pub type HPALETTE = HANDLE;
pub type PHPALETTE = *mut HPALETTE;
pub type LPHPALETTE = *mut HPALETTE;
pub type HPEN = HANDLE;
pub type PHPEN = *mut HPEN;
pub type LPHPEN = *mut HPEN;
pub type HQUEUE = HANDLE;
pub type PHQUEUE = *mut HQUEUE;
pub type LPHQUEUE = *mut HQUEUE;
pub type HRGN = HANDLE;
pub type PHRGN = *mut HRGN;
pub type LPHRGN = *mut HRGN;
pub type HRSRC = HANDLE;
pub type PHRSRC = *mut HRSRC;
pub type LPHRSRC = *mut HRSRC;
pub type HTASK = HANDLE;
pub type PHTASK = *mut HTASK;
pub type LPHTASK = *mut HTASK;
pub type HWAVE = HANDLE;
pub type PHWAVE = *mut HWAVE;
pub type LPHWAVE = *mut HWAVE;
pub type HWAVEIN = HANDLE;
pub type PHWAVEIN = *mut HWAVEIN;
pub type LPHWAVEIN = *mut HWAVEIN;
pub type HWAVEOUT = HANDLE;
pub type PHWAVEOUT = *mut HWAVEOUT;
pub type LPHWAVEOUT = *mut HWAVEOUT;
pub type HWINSTA = HANDLE;
pub type PHWINSTA = *mut HWINSTA;
pub type LPHWINSTA = *mut HWINSTA;
pub type HDESK = HANDLE;
pub type PHDESK = *mut HDESK;
pub type LPHDESK = *mut HDESK;
pub type HWND = HANDLE;
pub type PHWND = *mut HWND;
pub type LPHWND = *mut HWND;
pub type HKL = HANDLE;
pub type PHKL = *mut HKL;
pub type LPHKL = *mut HKL;
pub type HIC = HANDLE;
pub type PHIC = *mut HIC;
pub type LPHIC = *mut HIC;
pub type HRASCONN = HANDLE;
pub type PHRASCONN = *mut HRASCONN;
pub type LPHRASCONN = *mut HRASCONN;

/// C: `typedef HINSTANCE HMODULE;`
pub type HMODULE = HINSTANCE;
/// C: `typedef HANDLE HGDIOBJ;`
pub type HGDIOBJ = HANDLE;
/// C: `typedef HANDLE HGLOBAL;`
pub type HGLOBAL = HANDLE;
/// C: `typedef HANDLE HLOCAL;`
pub type HLOCAL = HANDLE;
/// C: `typedef HANDLE GLOBALHANDLE;`
pub type GLOBALHANDLE = HANDLE;
/// C: `typedef HANDLE LOCALHANDLE;`
pub type LOCALHANDLE = HANDLE;

/// C: `#define HFILE_ERROR ((HFILE)-1)` — `HFILE` = `HANDLE` = `UINT` (u32).
pub const HFILE_ERROR: HFILE = !0;

// =====================================================================
// Callback-типы 32 бит (CALLBACK = пустой макрос на x86_64 ⇒ extern "C")
// =====================================================================

/// C: `WIN_BOOL CALLBACK (*DATEFMT_ENUMPROCA)(LPSTR);`
pub type DATEFMT_ENUMPROCA = unsafe extern "C" fn(LPSTR) -> WIN_BOOL;
/// C: `WIN_BOOL CALLBACK (*DATEFMT_ENUMPROCW)(LPWSTR);`
pub type DATEFMT_ENUMPROCW = unsafe extern "C" fn(LPWSTR) -> WIN_BOOL;
/// C: `WIN_BOOL CALLBACK (*DLGPROC)(HWND,UINT,WPARAM,LPARAM);`
pub type DLGPROC = unsafe extern "C" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT;
/// C: `LRESULT CALLBACK (*DRIVERPROC)(DWORD,HDRVR,UINT,LPARAM,LPARAM);`
pub type DRIVERPROC = unsafe extern "C" fn(DWORD, HDRVR, UINT, LPARAM, LPARAM) -> LRESULT;
/// C: `INT CALLBACK (*EDITWORDBREAKPROCA)(LPSTR,INT,INT,INT);`
pub type EDITWORDBREAKPROCA = unsafe extern "C" fn(LPSTR, INT, INT, INT) -> INT;
/// C: `INT CALLBACK (*EDITWORDBREAKPROCW)(LPWSTR,INT,INT,INT);`
pub type EDITWORDBREAKPROCW = unsafe extern "C" fn(LPWSTR, INT, INT, INT) -> INT;
/// C: `LRESULT CALLBACK (*FARPROC)(void);`
pub type FARPROC = unsafe extern "C" fn() -> LRESULT;
/// C: `INT CALLBACK (*PROC)(void);`
pub type PROC = unsafe extern "C" fn() -> INT;
/// C: `WIN_BOOL CALLBACK (*GRAYSTRINGPROC)(HDC,LPARAM,INT);`
pub type GRAYSTRINGPROC = unsafe extern "C" fn(HDC, LPARAM, INT) -> WIN_BOOL;
/// C: `LRESULT CALLBACK (*HOOKPROC)(INT,WPARAM,LPARAM);`
pub type HOOKPROC = unsafe extern "C" fn(INT, WPARAM, LPARAM) -> LRESULT;
/// C: `WIN_BOOL CALLBACK (*PROPENUMPROCA)(HWND,LPCSTR,HANDLE);`
pub type PROPENUMPROCA = unsafe extern "C" fn(HWND, LPCSTR, HANDLE) -> WIN_BOOL;
/// C: `WIN_BOOL CALLBACK (*PROPENUMPROCW)(HWND,LPCWSTR,HANDLE);`
pub type PROPENUMPROCW = unsafe extern "C" fn(HWND, LPCWSTR, HANDLE) -> WIN_BOOL;
/// C: `WIN_BOOL CALLBACK (*PROPENUMPROCEXA)(HWND,LPCSTR,HANDLE,LPARAM);`
pub type PROPENUMPROCEXA = unsafe extern "C" fn(HWND, LPCSTR, HANDLE, LPARAM) -> WIN_BOOL;
/// C: `WIN_BOOL CALLBACK (*PROPENUMPROCEXW)(HWND,LPCWSTR,HANDLE,LPARAM);`
pub type PROPENUMPROCEXW = unsafe extern "C" fn(HWND, LPCWSTR, HANDLE, LPARAM) -> WIN_BOOL;
/// C: `WIN_BOOL CALLBACK (*TIMEFMT_ENUMPROCA)(LPSTR);`
pub type TIMEFMT_ENUMPROCA = unsafe extern "C" fn(LPSTR) -> WIN_BOOL;
/// C: `WIN_BOOL CALLBACK (*TIMEFMT_ENUMPROCW)(LPWSTR);`
pub type TIMEFMT_ENUMPROCW = unsafe extern "C" fn(LPWSTR) -> WIN_BOOL;
/// C: `VOID CALLBACK (*TIMERPROC)(HWND,UINT,UINT,DWORD);`
pub type TIMERPROC = unsafe extern "C" fn(HWND, UINT, UINT, DWORD);
/// C: `WIN_BOOL CALLBACK (*WNDENUMPROC)(HWND,LPARAM);`
pub type WNDENUMPROC = unsafe extern "C" fn(HWND, LPARAM) -> WIN_BOOL;
/// C: `LRESULT CALLBACK (*WNDPROC)(HWND,UINT,WPARAM,LPARAM);`
pub type WNDPROC = unsafe extern "C" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT;

// =====================================================================
// Секция windef16 (строки 334-450 оригинала): 16-битные типы
// =====================================================================

/// C: `typedef short INT16;`
pub type INT16 = c_short;
/// C: `typedef unsigned short UINT16;`
pub type UINT16 = c_ushort;
/// C: `typedef unsigned short WIN_BOOL16;`
pub type WIN_BOOL16 = c_ushort;

/// C: `typedef UINT16 HANDLE16;`
pub type HANDLE16 = UINT16;
/// C: `typedef HANDLE16 *LPHANDLE16;`
pub type LPHANDLE16 = *mut HANDLE16;

/// C: `typedef UINT16 WPARAM16;`
pub type WPARAM16 = UINT16;
/// C: `typedef INT16 *LPINT16;`
pub type LPINT16 = *mut INT16;
/// C: `typedef UINT16 *LPUINT16;`
pub type LPUINT16 = *mut UINT16;

// DECLARE_HANDLE16(a): `a16` = HANDLE16, `P<a>16`/`NP<a>16`/`LP<a>16` — указатели.

pub type HACMDRIVERID16 = HANDLE16;
pub type PHACMDRIVERID16 = *mut HACMDRIVERID16;
pub type NPHACMDRIVERID16 = *mut HACMDRIVERID16;
pub type LPHACMDRIVERID16 = *mut HACMDRIVERID16;
pub type HACMDRIVER16 = HANDLE16;
pub type PHACMDRIVER16 = *mut HACMDRIVER16;
pub type NPHACMDRIVER16 = *mut HACMDRIVER16;
pub type LPHACMDRIVER16 = *mut HACMDRIVER16;
pub type HACMOBJ16 = HANDLE16;
pub type PHACMOBJ16 = *mut HACMOBJ16;
pub type NPHACMOBJ16 = *mut HACMOBJ16;
pub type LPHACMOBJ16 = *mut HACMOBJ16;
pub type HACMSTREAM16 = HANDLE16;
pub type PHACMSTREAM16 = *mut HACMSTREAM16;
pub type NPHACMSTREAM16 = *mut HACMSTREAM16;
pub type LPHACMSTREAM16 = *mut HACMSTREAM16;
pub type HMETAFILEPICT16 = HANDLE16;
pub type PHMETAFILEPICT16 = *mut HMETAFILEPICT16;
pub type NPHMETAFILEPICT16 = *mut HMETAFILEPICT16;
pub type LPHMETAFILEPICT16 = *mut HMETAFILEPICT16;

pub type HACCEL16 = HANDLE16;
pub type PHACCEL16 = *mut HACCEL16;
pub type NPHACCEL16 = *mut HACCEL16;
pub type LPHACCEL16 = *mut HACCEL16;
pub type HBITMAP16 = HANDLE16;
pub type PHBITMAP16 = *mut HBITMAP16;
pub type NPHBITMAP16 = *mut HBITMAP16;
pub type LPHBITMAP16 = *mut HBITMAP16;
pub type HBRUSH16 = HANDLE16;
pub type PHBRUSH16 = *mut HBRUSH16;
pub type NPHBRUSH16 = *mut HBRUSH16;
pub type LPHBRUSH16 = *mut HBRUSH16;
pub type HCOLORSPACE16 = HANDLE16;
pub type PHCOLORSPACE16 = *mut HCOLORSPACE16;
pub type NPHCOLORSPACE16 = *mut HCOLORSPACE16;
pub type LPHCOLORSPACE16 = *mut HCOLORSPACE16;
pub type HCURSOR16 = HANDLE16;
pub type PHCURSOR16 = *mut HCURSOR16;
pub type NPHCURSOR16 = *mut HCURSOR16;
pub type LPHCURSOR16 = *mut HCURSOR16;
pub type HDC16 = HANDLE16;
pub type PHDC16 = *mut HDC16;
pub type NPHDC16 = *mut HDC16;
pub type LPHDC16 = *mut HDC16;
pub type HDROP16 = HANDLE16;
pub type PHDROP16 = *mut HDROP16;
pub type NPHDROP16 = *mut HDROP16;
pub type LPHDROP16 = *mut HDROP16;
pub type HDRVR16 = HANDLE16;
pub type PHDRVR16 = *mut HDRVR16;
pub type NPHDRVR16 = *mut HDRVR16;
pub type LPHDRVR16 = *mut HDRVR16;
pub type HDWP16 = HANDLE16;
pub type PHDWP16 = *mut HDWP16;
pub type NPHDWP16 = *mut HDWP16;
pub type LPHDWP16 = *mut HDWP16;
pub type HENHMETAFILE16 = HANDLE16;
pub type PHENHMETAFILE16 = *mut HENHMETAFILE16;
pub type NPHENHMETAFILE16 = *mut HENHMETAFILE16;
pub type LPHENHMETAFILE16 = *mut HENHMETAFILE16;
pub type HFILE16 = HANDLE16;
pub type PHFILE16 = *mut HFILE16;
pub type NPHFILE16 = *mut HFILE16;
pub type LPHFILE16 = *mut HFILE16;
pub type HFONT16 = HANDLE16;
pub type PHFONT16 = *mut HFONT16;
pub type NPHFONT16 = *mut HFONT16;
pub type LPHFONT16 = *mut HFONT16;
pub type HICON16 = HANDLE16;
pub type PHICON16 = *mut HICON16;
pub type NPHICON16 = *mut HICON16;
pub type LPHICON16 = *mut HICON16;
pub type HINSTANCE16 = HANDLE16;
pub type PHINSTANCE16 = *mut HINSTANCE16;
pub type NPHINSTANCE16 = *mut HINSTANCE16;
pub type LPHINSTANCE16 = *mut HINSTANCE16;
pub type HKEY16 = HANDLE16;
pub type PHKEY16 = *mut HKEY16;
pub type NPHKEY16 = *mut HKEY16;
pub type LPHKEY16 = *mut HKEY16;
pub type HMENU16 = HANDLE16;
pub type PHMENU16 = *mut HMENU16;
pub type NPHMENU16 = *mut HMENU16;
pub type LPHMENU16 = *mut HMENU16;
pub type HMETAFILE16 = HANDLE16;
pub type PHMETAFILE16 = *mut HMETAFILE16;
pub type NPHMETAFILE16 = *mut HMETAFILE16;
pub type LPHMETAFILE16 = *mut HMETAFILE16;
pub type HMIDI16 = HANDLE16;
pub type PHMIDI16 = *mut HMIDI16;
pub type NPHMIDI16 = *mut HMIDI16;
pub type LPHMIDI16 = *mut HMIDI16;
pub type HMIDIIN16 = HANDLE16;
pub type PHMIDIIN16 = *mut HMIDIIN16;
pub type NPHMIDIIN16 = *mut HMIDIIN16;
pub type LPHMIDIIN16 = *mut HMIDIIN16;
pub type HMIDIOUT16 = HANDLE16;
pub type PHMIDIOUT16 = *mut HMIDIOUT16;
pub type NPHMIDIOUT16 = *mut HMIDIOUT16;
pub type LPHMIDIOUT16 = *mut HMIDIOUT16;
pub type HMIDISTRM16 = HANDLE16;
pub type PHMIDISTRM16 = *mut HMIDISTRM16;
pub type NPHMIDISTRM16 = *mut HMIDISTRM16;
pub type LPHMIDISTRM16 = *mut HMIDISTRM16;
pub type HMIXER16 = HANDLE16;
pub type PHMIXER16 = *mut HMIXER16;
pub type NPHMIXER16 = *mut HMIXER16;
pub type LPHMIXER16 = *mut HMIXER16;
pub type HMIXEROBJ16 = HANDLE16;
pub type PHMIXEROBJ16 = *mut HMIXEROBJ16;
pub type NPHMIXEROBJ16 = *mut HMIXEROBJ16;
pub type LPHMIXEROBJ16 = *mut HMIXEROBJ16;
pub type HMMIO16 = HANDLE16;
pub type PHMMIO16 = *mut HMMIO16;
pub type NPHMMIO16 = *mut HMMIO16;
pub type LPHMMIO16 = *mut HMMIO16;
pub type HPALETTE16 = HANDLE16;
pub type PHPALETTE16 = *mut HPALETTE16;
pub type NPHPALETTE16 = *mut HPALETTE16;
pub type LPHPALETTE16 = *mut HPALETTE16;
pub type HPEN16 = HANDLE16;
pub type PHPEN16 = *mut HPEN16;
pub type NPHPEN16 = *mut HPEN16;
pub type LPHPEN16 = *mut HPEN16;
pub type HQUEUE16 = HANDLE16;
pub type PHQUEUE16 = *mut HQUEUE16;
pub type NPHQUEUE16 = *mut HQUEUE16;
pub type LPHQUEUE16 = *mut HQUEUE16;
pub type HRGN16 = HANDLE16;
pub type PHRGN16 = *mut HRGN16;
pub type NPHRGN16 = *mut HRGN16;
pub type LPHRGN16 = *mut HRGN16;
pub type HRSRC16 = HANDLE16;
pub type PHRSRC16 = *mut HRSRC16;
pub type NPHRSRC16 = *mut HRSRC16;
pub type LPHRSRC16 = *mut HRSRC16;
pub type HTASK16 = HANDLE16;
pub type PHTASK16 = *mut HTASK16;
pub type NPHTASK16 = *mut HTASK16;
pub type LPHTASK16 = *mut HTASK16;
pub type HWAVE16 = HANDLE16;
pub type PHWAVE16 = *mut HWAVE16;
pub type NPHWAVE16 = *mut HWAVE16;
pub type LPHWAVE16 = *mut HWAVE16;
pub type HWAVEIN16 = HANDLE16;
pub type PHWAVEIN16 = *mut HWAVEIN16;
pub type NPHWAVEIN16 = *mut HWAVEIN16;
pub type LPHWAVEIN16 = *mut HWAVEIN16;
pub type HWAVEOUT16 = HANDLE16;
pub type PHWAVEOUT16 = *mut HWAVEOUT16;
pub type NPHWAVEOUT16 = *mut HWAVEOUT16;
pub type LPHWAVEOUT16 = *mut HWAVEOUT16;
pub type HWINSTA16 = HANDLE16;
pub type PHWINSTA16 = *mut HWINSTA16;
pub type NPHWINSTA16 = *mut HWINSTA16;
pub type LPHWINSTA16 = *mut HWINSTA16;
pub type HDESK16 = HANDLE16;
pub type PHDESK16 = *mut HDESK16;
pub type NPHDESK16 = *mut HDESK16;
pub type LPHDESK16 = *mut HDESK16;
pub type HWND16 = HANDLE16;
pub type PHWND16 = *mut HWND16;
pub type NPHWND16 = *mut HWND16;
pub type LPHWND16 = *mut HWND16;
pub type HKL16 = HANDLE16;
pub type PHKL16 = *mut HKL16;
pub type NPHKL16 = *mut HKL16;
pub type LPHKL16 = *mut HKL16;
pub type HIC16 = HANDLE16;
pub type PHIC16 = *mut HIC16;
pub type NPHIC16 = *mut HIC16;
pub type LPHIC16 = *mut HIC16;
pub type HRASCONN16 = HANDLE16;
pub type PHRASCONN16 = *mut HRASCONN16;
pub type NPHRASCONN16 = *mut HRASCONN16;
pub type LPHRASCONN16 = *mut HRASCONN16;

/// C: `typedef HINSTANCE16 HMODULE16;`
pub type HMODULE16 = HINSTANCE16;
/// C: `typedef HANDLE16 HGDIOBJ16;`
pub type HGDIOBJ16 = HANDLE16;
/// C: `typedef HANDLE16 HGLOBAL16;`
pub type HGLOBAL16 = HANDLE16;
/// C: `typedef HANDLE16 HLOCAL16;`
pub type HLOCAL16 = HANDLE16;

/// C: `#define HFILE_ERROR16 ((HFILE16)-1)`.
pub const HFILE_ERROR16: HFILE16 = !0;

// =====================================================================
// Структуры 16 бит
// =====================================================================

/// C: `typedef struct { INT16 cx; INT16 cy; } SIZE16, *PSIZE16, *LPSIZE16;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SIZE16 {
    pub cx: INT16,
    pub cy: INT16,
}
/// C: `*PSIZE16`.
pub type PSIZE16 = *mut SIZE16;
/// C: `*LPSIZE16`.
pub type LPSIZE16 = *mut SIZE16;

/// C: `typedef struct { INT16 x; INT16 y; } POINT16, *PPOINT16, *LPPOINT16;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct POINT16 {
    pub x: INT16,
    pub y: INT16,
}
/// C: `*PPOINT16`.
pub type PPOINT16 = *mut POINT16;
/// C: `*LPPOINT16`.
pub type LPPOINT16 = *mut POINT16;

/// C: `typedef struct { INT16 left; INT16 top; INT16 right; INT16 bottom; }
/// RECT16, *LPRECT16;` (указателя `PRECT16` в оригинале нет).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RECT16 {
    pub left: INT16,
    pub top: INT16,
    pub right: INT16,
    pub bottom: INT16,
}
/// C: `*LPRECT16`.
pub type LPRECT16 = *mut RECT16;

// =====================================================================
// Callback-типы 16 бит
// =====================================================================

/// C: `LRESULT CALLBACK (*DRIVERPROC16)(DWORD,HDRVR16,UINT16,LPARAM,LPARAM);`
pub type DRIVERPROC16 = unsafe extern "C" fn(DWORD, HDRVR16, UINT16, LPARAM, LPARAM) -> LRESULT;
/// C: `WIN_BOOL16 CALLBACK (*DLGPROC16)(HWND16,UINT16,WPARAM16,LPARAM);`
pub type DLGPROC16 = unsafe extern "C" fn(HWND16, UINT16, WPARAM16, LPARAM) -> WIN_BOOL16;
/// C: `INT16 CALLBACK (*EDITWORDBREAKPROC16)(LPSTR,INT16,INT16,INT16);`
/// (первый параметр — 32-битный `LPSTR`, как в оригинале).
pub type EDITWORDBREAKPROC16 = unsafe extern "C" fn(LPSTR, INT16, INT16, INT16) -> INT16;
/// C: `LRESULT CALLBACK (*FARPROC16)(void);`
pub type FARPROC16 = unsafe extern "C" fn() -> LRESULT;
/// C: `INT16 CALLBACK (*PROC16)(void);`
pub type PROC16 = unsafe extern "C" fn() -> INT16;
/// C: `WIN_BOOL16 CALLBACK (*GRAYSTRINGPROC16)(HDC16,LPARAM,INT16);`
pub type GRAYSTRINGPROC16 = unsafe extern "C" fn(HDC16, LPARAM, INT16) -> WIN_BOOL16;
/// C: `LRESULT CALLBACK (*HOOKPROC16)(INT16,WPARAM16,LPARAM);`
pub type HOOKPROC16 = unsafe extern "C" fn(INT16, WPARAM16, LPARAM) -> LRESULT;
/// C: `WIN_BOOL16 CALLBACK (*PROPENUMPROC16)(HWND16,SEGPTR,HANDLE16);`
pub type PROPENUMPROC16 = unsafe extern "C" fn(HWND16, SEGPTR, HANDLE16) -> WIN_BOOL16;
/// C: `VOID CALLBACK (*TIMERPROC16)(HWND16,UINT16,UINT16,DWORD);`
pub type TIMERPROC16 = unsafe extern "C" fn(HWND16, UINT16, UINT16, DWORD);
/// C: `LRESULT CALLBACK (*WNDENUMPROC16)(HWND16,LPARAM);`
pub type WNDENUMPROC16 = unsafe extern "C" fn(HWND16, LPARAM) -> LRESULT;
/// C: `LRESULT CALLBACK (*WNDPROC16)(HWND16,UINT16,WPARAM16,LPARAM);`
pub type WNDPROC16 = unsafe extern "C" fn(HWND16, UINT16, WPARAM16, LPARAM) -> LRESULT;

// =====================================================================
// Макросы-доступы к частям WORD/DWORD (LOBYTE/HIBYTE/LOWORD/...)
// =====================================================================

/// C: `#define LOBYTE(w) ((BYTE)(WORD)(w))`.
pub fn LOBYTE(w: WORD) -> BYTE {
    w as BYTE
}
/// C: `#define HIBYTE(w) ((BYTE)((WORD)(w) >> 8))`.
pub fn HIBYTE(w: WORD) -> BYTE {
    (w >> 8) as BYTE
}
/// C: `#define LOWORD(l) ((WORD)(DWORD)(l))` (`DWORD` — `c_ulong` на LP64).
pub fn LOWORD(l: DWORD) -> WORD {
    l as WORD
}
/// C: `#define HIWORD(l) ((WORD)((DWORD)(l) >> 16))`.
pub fn HIWORD(l: DWORD) -> WORD {
    (l >> 16) as WORD
}
/// C: `#define SLOWORD(l) ((INT16)(LONG)(l))`.
pub fn SLOWORD(l: LONG) -> INT16 {
    l as INT16
}
/// C: `#define SHIWORD(l) ((INT16)((LONG)(l) >> 16))` (арифметический сдвиг).
pub fn SHIWORD(l: LONG) -> INT16 {
    (l >> 16) as INT16
}
/// C: `#define MAKEWORD(low,high) ((WORD)(((BYTE)(low)) | ((WORD)((BYTE)(high))) << 8))`.
/// Аргументы обрезаются до `BYTE`, как каст в оригинале.
pub fn MAKEWORD(low: WORD, high: WORD) -> WORD {
    (low as BYTE as WORD) | ((high as BYTE as WORD) << 8)
}
/// C: `#define MAKELONG(low,high) ((LONG)(((WORD)(low)) | (((DWORD)((WORD)(high))) << 16)))`.
/// На LP64 `DWORD` — `c_ulong`, сдвиг и результат затем кастуются в `LONG`.
pub fn MAKELONG(low: WORD, high: WORD) -> LONG {
    ((low as DWORD) | ((high as DWORD) << 16)) as LONG
}
/// C: `#define MAKELPARAM(low,high) ((LPARAM)MAKELONG(low,high))`.
pub fn MAKELPARAM(low: WORD, high: WORD) -> LPARAM {
    MAKELONG(low, high) as LPARAM
}
/// C: `#define MAKEWPARAM(low,high) ((WPARAM)MAKELONG(low,high))`
/// (`WPARAM` = `UINT` = u32, результат обрезается до 32 бит).
pub fn MAKEWPARAM(low: WORD, high: WORD) -> WPARAM {
    MAKELONG(low, high) as WPARAM
}
/// C: `#define MAKELRESULT(low,high) ((LRESULT)MAKELONG(low,high))`.
pub fn MAKELRESULT(low: WORD, high: WORD) -> LRESULT {
    MAKELONG(low, high) as LRESULT
}
/// C: `#define MAKEINTATOM(atom) ((LPCSTR)MAKELONG((atom),0))`.
pub fn MAKEINTATOM(atom: ATOM) -> LPCSTR {
    MAKELONG(atom, 0) as usize as LPCSTR
}
/// C: `#define SELECTOROF(ptr) (HIWORD(ptr))`.
pub fn SELECTOROF(ptr: DWORD) -> WORD {
    HIWORD(ptr)
}
/// C: `#define OFFSETOF(ptr) (LOWORD(ptr))`.
pub fn OFFSETOF(ptr: DWORD) -> WORD {
    LOWORD(ptr)
}
/// C: `#define SET_LOWORD(dw,val) ((dw) = ((dw) & 0xffff0000) | LOWORD(val))`.
pub fn SET_LOWORD(dw: &mut DWORD, val: DWORD) {
    *dw = (*dw & 0xffff_0000) | LOWORD(val) as DWORD;
}
/// C: `#define SET_LOBYTE(dw,val) ((dw) = ((dw) & 0xffffff00) | LOBYTE(val))`.
/// `LOBYTE` применяется к `(WORD)(val)`, т.е. к младшим 16 битам `val`.
pub fn SET_LOBYTE(dw: &mut DWORD, val: DWORD) {
    *dw = (*dw & 0xffff_ff00) | LOBYTE(val as WORD) as DWORD;
}
/// C: `#define SET_HIBYTE(dw,val) ((dw) = ((dw) & 0xffff00ff) | (LOWORD(val) & 0xff00))`.
pub fn SET_HIBYTE(dw: &mut DWORD, val: DWORD) {
    *dw = (*dw & 0xffff_00ff) | (LOWORD(val) & 0xff00) as DWORD;
}
/// C: `#define ADD_LOWORD(dw,val) ((dw) = ((dw) & 0xffff0000) | LOWORD((DWORD)(dw)+(val)))`.
pub fn ADD_LOWORD(dw: &mut DWORD, val: DWORD) {
    *dw = (*dw & 0xffff_0000) | LOWORD((*dw).wrapping_add(val)) as DWORD;
}
/// C (активная ветка `#if 1`): `#define PUT_WORD(ptr,w) (*(WORD *)(ptr) = (w))`.
pub unsafe fn PUT_WORD(ptr: *mut WORD, w: WORD) {
    unsafe { *ptr = w }
}
/// C: `#define GET_WORD(ptr) (*(WORD *)(ptr))`.
pub unsafe fn GET_WORD(ptr: *const WORD) -> WORD {
    unsafe { *ptr }
}
/// C: `#define PUT_DWORD(ptr,dw) (*(DWORD *)(ptr) = (dw))`.
pub unsafe fn PUT_DWORD(ptr: *mut DWORD, dw: DWORD) {
    unsafe { *ptr = dw }
}
/// C: `#define GET_DWORD(ptr) (*(DWORD *)(ptr))`.
pub unsafe fn GET_DWORD(ptr: *const DWORD) -> DWORD {
    unsafe { *ptr }
}
/// C: `#define __max(a,b) (((a) > (b)) ? (a) : (b))` — аргументы в C
/// вычисляются по несколько раз; здесь — обычные значения (без побочных
/// эффектов от повторных вычислений).
pub fn __max<T: PartialOrd>(a: T, b: T) -> T {
    if a > b { a } else { b }
}
/// C: `#define __min(a,b) (((a) < (b)) ? (a) : (b))`.
pub fn __min<T: PartialOrd>(a: T, b: T) -> T {
    if a < b { a } else { b }
}
/// C: `#define max(a,b) (((a) > (b)) ? (a) : (b))` (если не определён).
pub fn max<T: PartialOrd>(a: T, b: T) -> T {
    if a > b { a } else { b }
}
/// C: `#define min(a,b) (((a) < (b)) ? (a) : (b))` (если не определён).
pub fn min<T: PartialOrd>(a: T, b: T) -> T {
    if a < b { a } else { b }
}

// =====================================================================
// Структуры 32 бит
// =====================================================================

/// C: `typedef struct tagSIZE { INT cx; INT cy; } SIZE, *PSIZE, *LPSIZE;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SIZE {
    pub cx: INT,
    pub cy: INT,
}
/// C: `*PSIZE`.
pub type PSIZE = *mut SIZE;
/// C: `*LPSIZE`.
pub type LPSIZE = *mut SIZE;

/// C: `typedef SIZE SIZEL, *PSIZEL, *LPSIZEL;`
pub type SIZEL = SIZE;
/// C: `*PSIZEL`.
pub type PSIZEL = *mut SIZEL;
/// C: `*LPSIZEL`.
pub type LPSIZEL = *mut SIZEL;

/// C: `typedef struct tagPOINT { LONG x; LONG y; } POINT, *PPOINT, *LPPOINT;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct POINT {
    pub x: LONG,
    pub y: LONG,
}
/// C: `*PPOINT`.
pub type PPOINT = *mut POINT;
/// C: `*LPPOINT`.
pub type LPPOINT = *mut POINT;

/// C: `typedef struct POINTL { LONG x; LONG y; } POINTL;`
/// (указательных алиасов в оригинале нет).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct POINTL {
    pub x: LONG,
    pub y: LONG,
}

/// C: `typedef struct tagPOINTS { SHORT x; SHORT y; } POINTS, *PPOINTS, *LPPOINTS;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct POINTS {
    pub x: SHORT,
    pub y: SHORT,
}
/// C: `*PPOINTS`.
pub type PPOINTS = *mut POINTS;
/// C: `*LPPOINTS`.
pub type LPPOINTS = *mut POINTS;

/// C: `typedef struct tagRECT { short left; short top; short right; short bottom; }
/// RECT, *PRECT, *LPRECT;` и `typedef const RECT *LPCRECT;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RECT {
    pub left: SHORT,
    pub top: SHORT,
    pub right: SHORT,
    pub bottom: SHORT,
}
/// C: `*PRECT`.
pub type PRECT = *mut RECT;
/// C: `*LPRECT`.
pub type LPRECT = *mut RECT;
/// C: `typedef const RECT *LPCRECT;`
pub type LPCRECT = *const RECT;

/// C: `typedef struct tagRECTL { LONG left; LONG top; LONG right; LONG bottom; }
/// RECTL, *PRECTL, *LPRECTL;` и `typedef const RECTL *LPCRECTL;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RECTL {
    pub left: LONG,
    pub top: LONG,
    pub right: LONG,
    pub bottom: LONG,
}
/// C: `*PRECTL`.
pub type PRECTL = *mut RECTL;
/// C: `*LPRECTL`.
pub type LPRECTL = *mut RECTL;
/// C: `typedef const RECTL *LPCRECTL;`
pub type LPCRECTL = *const RECTL;

// =====================================================================
// Конверсии 16 <-> 32 и MAKEPOINT*
// =====================================================================

/// C: `#define CONV_SIZE16TO32(s16,s32) ((s32)->cx = (INT)(s16)->cx, (s32)->cy = (INT)(s16)->cy)`.
pub unsafe fn CONV_SIZE16TO32(s16: *const SIZE16, s32: *mut SIZE) {
    unsafe {
        (*s32).cx = (*s16).cx as INT;
        (*s32).cy = (*s16).cy as INT;
    }
}
/// C: `#define CONV_SIZE32TO16(s32,s16) ((s16)->cx = (INT16)(s32)->cx, (s16)->cy = (INT16)(s32)->cy)`.
pub unsafe fn CONV_SIZE32TO16(s32: *const SIZE, s16: *mut SIZE16) {
    unsafe {
        (*s16).cx = (*s32).cx as INT16;
        (*s16).cy = (*s32).cy as INT16;
    }
}
/// C: `#define CONV_POINT16TO32(p16,p32) ((p32)->x = (INT)(p16)->x, (p32)->y = (INT)(p16)->y)`.
/// (в оригинале каст к `INT`, поле точки — `LONG`; значение не меняется).
pub unsafe fn CONV_POINT16TO32(p16: *const POINT16, p32: *mut POINT) {
    unsafe {
        (*p32).x = (*p16).x as INT as LONG;
        (*p32).y = (*p16).y as INT as LONG;
    }
}
/// C: `#define CONV_POINT32TO16(p32,p16) ((p16)->x = (INT16)(p32)->x, (p16)->y = (INT16)(p32)->y)`.
pub unsafe fn CONV_POINT32TO16(p32: *const POINT, p16: *mut POINT16) {
    unsafe {
        (*p16).x = (*p32).x as INT16;
        (*p16).y = (*p32).y as INT16;
    }
}
/// C: `#define CONV_RECT16TO32(r16,r32) ((r32)->left = (INT)(r16)->left, ...)`
/// — все четыре поля, каст к `INT` (поля `RECT` — `short`, см. примечание
/// у CONV_POINT16TO32).
pub unsafe fn CONV_RECT16TO32(r16: *const RECT16, r32: *mut RECT) {
    unsafe {
        (*r32).left = (*r16).left as INT as SHORT;
        (*r32).top = (*r16).top as INT as SHORT;
        (*r32).right = (*r16).right as INT as SHORT;
        (*r32).bottom = (*r16).bottom as INT as SHORT;
    }
}
/// C: `#define CONV_RECT32TO16(r32,r16) ((r16)->left = (INT16)(r32)->left, ...)`
/// — все четыре поля.
pub unsafe fn CONV_RECT32TO16(r32: *const RECT, r16: *mut RECT16) {
    unsafe {
        (*r16).left = (*r32).left as INT16;
        (*r16).top = (*r32).top as INT16;
        (*r16).right = (*r32).right as INT16;
        (*r16).bottom = (*r32).bottom as INT16;
    }
}
/// C: `#define MAKEPOINT16(l) (*((POINT16 *)&(l)))` — переинтерпретация
/// младших 4 байт `LPARAM` как `POINT16` (хост little-endian, как loader).
pub fn MAKEPOINT16(l: LPARAM) -> POINT16 {
    let l = l;
    unsafe { std::ptr::read(&l as *const LPARAM as *const POINT16) }
}
/// C: `#define MAKEPOINTS(l) (*((POINTS *)&(l)))`.
pub fn MAKEPOINTS(l: LPARAM) -> POINTS {
    let l = l;
    unsafe { std::ptr::read(&l as *const LPARAM as *const POINTS) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{align_of, offset_of, size_of};

    #[test]
    fn scalar_constants() {
        assert_eq!(FALSE, 0);
        assert_eq!(TRUE, 1);
        assert_eq!(NULL, 0);
        assert_eq!(_MAX_PATH, 260);
        assert_eq!(MAX_PATH, 260);
        assert_eq!(_MAX_DRIVE, 3);
        assert_eq!(_MAX_DIR, 256);
        assert_eq!(_MAX_FNAME, 255);
        assert_eq!(_MAX_EXT, 256);
        // HFILE = HANDLE = UINT (u32 без STRICT): -1 == 0xffff_ffff.
        assert_eq!(HFILE_ERROR, 0xffff_ffff);
        assert_eq!(HFILE_ERROR16, 0xffff);
    }

    #[test]
    fn base_type_widths() {
        // LP64: long/unsigned long хостовые.
        assert_eq!(size_of::<LONG>(), size_of::<c_long>());
        assert_eq!(size_of::<DWORD>(), size_of::<c_ulong>());
        assert_eq!(size_of::<ULONG>(), size_of::<c_ulong>());
        assert_eq!(size_of::<LPARAM>(), size_of::<c_long>());
        assert_eq!(size_of::<LRESULT>(), size_of::<c_long>());
        assert_eq!(size_of::<HRESULT>(), size_of::<c_long>());
        assert_eq!(size_of::<SCODE>(), size_of::<c_long>());
        assert_eq!(size_of::<SEGPTR>(), size_of::<c_ulong>());
        assert_eq!(size_of::<INT>(), size_of::<c_int>());
        assert_eq!(size_of::<UINT>(), size_of::<c_uint>());
        assert_eq!(size_of::<SHORT>(), 2);
        assert_eq!(size_of::<WORD>(), 2);
        assert_eq!(size_of::<CHAR>(), size_of::<c_char>());
        assert_eq!(size_of::<BYTE>(), 1);
        assert_eq!(size_of::<WCHAR>(), 2);
        assert_eq!(size_of::<WIN_BOOL>(), size_of::<c_int>());
        assert_eq!(size_of::<FLOAT>(), size_of::<c_float>());
        assert_eq!(size_of::<DOUBLE>(), size_of::<c_double>());
        assert_eq!(size_of::<DATE>(), size_of::<c_double>());
        assert_eq!(size_of::<LONGLONG>(), size_of::<c_longlong>());
        assert_eq!(size_of::<ULONGLONG>(), size_of::<c_ulonglong>());
        assert_eq!(size_of::<CATCHBUF>(), 9 * 2);
        assert_eq!(size_of::<HANDLE>(), size_of::<UINT>());
        assert_eq!(size_of::<HANDLE>(), 4);
        assert_eq!(size_of::<WPARAM>(), 4);
        assert_eq!(size_of::<INT16>(), 2);
        assert_eq!(size_of::<UINT16>(), 2);
        assert_eq!(size_of::<WIN_BOOL16>(), 2);
        assert_eq!(size_of::<HANDLE16>(), 2);
        assert_eq!(size_of::<WPARAM16>(), 2);
        // указатели хостовой ширины
        assert_eq!(size_of::<LPSTR>(), size_of::<usize>());
        assert_eq!(size_of::<LPCWSTR>(), size_of::<usize>());
        assert_eq!(size_of::<LPHANDLE>(), size_of::<usize>());
        assert_eq!(size_of::<LPINT16>(), size_of::<usize>());
    }

    #[test]
    fn handle_type_relationships() {
        assert_eq!(size_of::<HWND>(), size_of::<HANDLE>());
        assert_eq!(size_of::<HMODULE>(), size_of::<HINSTANCE>());
        assert_eq!(size_of::<HGDIOBJ>(), size_of::<HANDLE>());
        assert_eq!(size_of::<HGLOBAL>(), size_of::<HANDLE>());
        assert_eq!(size_of::<GLOBALHANDLE>(), size_of::<HANDLE>());
        assert_eq!(size_of::<LOCALHANDLE>(), size_of::<HANDLE>());
        assert_eq!(size_of::<HFILE>(), size_of::<HANDLE>());
        assert_eq!(size_of::<HWND16>(), size_of::<HANDLE16>());
        assert_eq!(size_of::<HMODULE16>(), size_of::<HINSTANCE16>());
        assert_eq!(size_of::<HGLOBAL16>(), size_of::<HANDLE16>());
        // указатели на хэндлы
        assert_eq!(size_of::<PHWND>(), size_of::<usize>());
        assert_eq!(size_of::<LPHWND>(), size_of::<usize>());
        assert_eq!(size_of::<PHWND16>(), size_of::<usize>());
        assert_eq!(size_of::<NPHWND16>(), size_of::<usize>());
        assert_eq!(size_of::<LPHWND16>(), size_of::<usize>());
    }

    #[test]
    fn struct_layouts_32() {
        assert_eq!(offset_of!(SIZE, cx), 0);
        assert_eq!(offset_of!(SIZE, cy), size_of::<INT>());
        assert_eq!(size_of::<SIZE>(), 2 * size_of::<INT>());
        assert_eq!(size_of::<SIZEL>(), size_of::<SIZE>());

        assert_eq!(offset_of!(POINT, x), 0);
        assert_eq!(offset_of!(POINT, y), size_of::<LONG>());
        assert_eq!(size_of::<POINT>(), 2 * size_of::<LONG>());
        assert_eq!(size_of::<POINTL>(), size_of::<POINT>());
        assert_eq!(offset_of!(POINTL, y), size_of::<LONG>());

        assert_eq!(size_of::<POINTS>(), 4);
        assert_eq!(offset_of!(POINTS, x), 0);
        assert_eq!(offset_of!(POINTS, y), 2);
        assert_eq!(align_of::<POINTS>(), 2);

        assert_eq!(size_of::<RECT>(), 8);
        assert_eq!(align_of::<RECT>(), 2);
        assert_eq!(offset_of!(RECT, left), 0);
        assert_eq!(offset_of!(RECT, top), 2);
        assert_eq!(offset_of!(RECT, right), 4);
        assert_eq!(offset_of!(RECT, bottom), 6);

        assert_eq!(offset_of!(RECTL, left), 0);
        assert_eq!(offset_of!(RECTL, top), size_of::<LONG>());
        assert_eq!(size_of::<RECTL>(), 4 * size_of::<LONG>());

        // указательные алиасы
        let p: PSIZE = std::ptr::null_mut();
        assert!(p.is_null());
        let q: LPSIZEL = std::ptr::null_mut();
        assert!(q.is_null());
        let r: LPCRECT = std::ptr::null();
        assert!(r.is_null());
        let s: LPCRECTL = std::ptr::null();
        assert!(s.is_null());
    }

    #[test]
    fn struct_layouts_16() {
        assert_eq!(size_of::<SIZE16>(), 4);
        assert_eq!(align_of::<SIZE16>(), 2);
        assert_eq!(offset_of!(SIZE16, cx), 0);
        assert_eq!(offset_of!(SIZE16, cy), 2);

        assert_eq!(size_of::<POINT16>(), 4);
        assert_eq!(offset_of!(POINT16, x), 0);
        assert_eq!(offset_of!(POINT16, y), 2);

        assert_eq!(size_of::<RECT16>(), 8);
        assert_eq!(align_of::<RECT16>(), 2);
        assert_eq!(offset_of!(RECT16, left), 0);
        assert_eq!(offset_of!(RECT16, top), 2);
        assert_eq!(offset_of!(RECT16, right), 4);
        assert_eq!(offset_of!(RECT16, bottom), 6);

        let s = SIZE16 { cx: -3, cy: 7 };
        assert_eq!(s.cx, -3);
        assert_eq!(s.cy, 7);
    }

    #[test]
    fn word_long_split_macros() {
        assert_eq!(LOBYTE(0x1234), 0x34);
        assert_eq!(HIBYTE(0x1234), 0x12);
        assert_eq!(LOBYTE(0x00ff), 0xff);
        assert_eq!(HIBYTE(0x0100), 1);

        assert_eq!(LOWORD(0x5678_1234 as DWORD), 0x1234);
        assert_eq!(HIWORD(0x5678_1234 as DWORD), 0x5678);
        assert_eq!(SLOWORD(0x5678_1234), 0x1234);
        assert_eq!(SHIWORD(0x5678_1234), 0x5678);
        // знаковый верхний короткий отголосок
        assert_eq!(SLOWORD(-1), -1);
        assert_eq!(SHIWORD(-1_i64), -1);
        assert_eq!(SHIWORD(-65536_i64), -1);
        assert_eq!(SLOWORD(-65536_i64), 0);

        assert_eq!(MAKEWORD(0x34, 0x12), 0x1234);
        // аргументы обрезаются до BYTE
        assert_eq!(MAKEWORD(0x1_34, 0x1_12), 0x1234);
        assert_eq!(MAKELONG(0x1234, 0x5678), 0x5678_1234);
        assert_eq!(MAKELPARAM(0x1234, 0x5678), 0x5678_1234 as LPARAM);
        assert_eq!(MAKEWPARAM(0x1234, 0x5678), 0x5678_1234 as WPARAM);
        assert_eq!(MAKELRESULT(0x1234, 0x5678), 0x5678_1234 as LRESULT);
        // обратные преобразования
        assert_eq!(LOWORD(MAKELONG(0xabcd, 0x1234) as DWORD), 0xabcd);
        assert_eq!(HIWORD(MAKELONG(0xabcd, 0x1234) as DWORD), 0x1234);

        assert_eq!(MAKEINTATOM(0x1234) as usize, 0x1234usize);
        assert_eq!(SELECTOROF(0x5678_1234 as DWORD), 0x5678);
        assert_eq!(OFFSETOF(0x5678_1234 as DWORD), 0x1234);
    }

    #[test]
    fn set_part_macros() {
        let mut dw: DWORD = 0x1234_5678;
        SET_LOWORD(&mut dw, 0xabcd);
        assert_eq!(dw, 0x1234_abcd);

        let mut dw: DWORD = 0x1234_5678;
        SET_LOBYTE(&mut dw, 0xabcd);
        // LOWORD(val) low byte = 0xcd
        assert_eq!(dw, 0x1234_56cd);

        let mut dw: DWORD = 0x1234_5678;
        SET_HIBYTE(&mut dw, 0xabcd);
        // LOWORD(val) & 0xff00 = 0xab00
        assert_eq!(dw, 0x1234_ab78);

        let mut dw: DWORD = 0x1234_5678;
        ADD_LOWORD(&mut dw, 0x10);
        assert_eq!(dw, 0x1234_5688);

        // переход через границу младшего слова при ADD_LOWORD
        let mut dw: DWORD = 0x1234_ffff;
        ADD_LOWORD(&mut dw, 1);
        assert_eq!(dw, 0x1234_0000);
    }

    #[test]
    fn put_get_macros() {
        let mut w: WORD = 0;
        unsafe {
            PUT_WORD(&mut w, 0xbeef);
            assert_eq!(GET_WORD(&w), 0xbeef);
            assert_eq!(w, 0xbeef);
        }
        let mut d: DWORD = 0;
        unsafe {
            PUT_DWORD(&mut d, 0xdead_beef);
            assert_eq!(GET_DWORD(&d), 0xdead_beef as DWORD);
        }
    }

    #[test]
    fn min_max_macros() {
        assert_eq!(max(1, 2), 2);
        assert_eq!(max(2, 1), 2);
        assert_eq!(min(1, 2), 1);
        assert_eq!(min(2, 1), 1);
        assert_eq!(__max(1, 2), 2);
        assert_eq!(__min(1, 2), 1);
        assert_eq!(max(-5, -9), -5);
        assert_eq!(min(-5_i64, -9_i64), -9);
        assert_eq!(max(1.5f64, 2.5f64), 2.5);
    }

    #[test]
    fn conv_and_makepoint_macros() {
        let s16 = SIZE16 { cx: -2, cy: 5 };
        let mut s32 = SIZE::default();
        unsafe { CONV_SIZE16TO32(&s16, &mut s32) };
        assert_eq!(s32.cx, -2);
        assert_eq!(s32.cy, 5);

        let back16 = SIZE16::default();
        let mut back16 = back16;
        unsafe { CONV_SIZE32TO16(&s32, &mut back16) };
        assert_eq!(back16, s16);

        let p16 = POINT16 { x: 3, y: -4 };
        let mut p32 = POINT::default();
        unsafe { CONV_POINT16TO32(&p16, &mut p32) };
        assert_eq!(p32.x, 3);
        assert_eq!(p32.y, -4);
        let mut p16b = POINT16::default();
        unsafe { CONV_POINT32TO16(&p32, &mut p16b) };
        assert_eq!(p16b, p16);

        let r16 = RECT16 {
            left: 1,
            top: -2,
            right: 3,
            bottom: -4,
        };
        let mut r32 = RECT::default();
        unsafe { CONV_RECT16TO32(&r16, &mut r32) };
        assert_eq!(r32.left, 1);
        assert_eq!(r32.top, -2);
        assert_eq!(r32.right, 3);
        assert_eq!(r32.bottom, -4);
        let mut r16b = RECT16::default();
        unsafe { CONV_RECT32TO16(&r32, &mut r16b) };
        assert_eq!(r16b, r16);

        let pt = MAKEPOINT16(MAKELONG(10, 20));
        assert_eq!(pt.x, 10);
        assert_eq!(pt.y, 20);
        let pts = MAKEPOINTS(MAKELONG(10, 20));
        assert_eq!(pts.x, 10);
        assert_eq!(pts.y, 20);
    }

    #[test]
    fn callback_types_are_fn_pointers() {
        // типы колбэков — обычные (unsafe, extern "C") указатели на функции:
        // проверяем, что именованная функция приводится к ним.
        extern "C" fn dlg(_: HWND, _: UINT, _: WPARAM, _: LPARAM) -> LRESULT {
            0
        }
        let f: DLGPROC = dlg;
        assert_eq!(unsafe { f(0, 0, 0, 0) }, 0);
        extern "C" fn timer(_: HWND, _: UINT, _: UINT, _: DWORD) {}
        let t: TIMERPROC = timer;
        unsafe { t(0, 0, 0, 0) };
        extern "C" fn wnd16(_: HWND16, _: UINT16, _: WPARAM16, _: LPARAM) -> LRESULT {
            7
        }
        let w: WNDPROC16 = wnd16;
        assert_eq!(unsafe { w(0, 0, 0, 0) }, 7);
    }
}
