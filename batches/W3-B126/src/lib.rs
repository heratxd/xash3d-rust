//! Порт `xash3d/loader/wine/winuser.h` (2922 строки, Wine/MPlayer USER)
//! в Rust: все структуры (`#[repr(C)]`), typedef-алиасы, callback-типы,
//! `#define`-константы и пять extern-объявлений из хвоста файла.
//!
//! Граница порта: это чистый заголовочный файл. Тел функций в оригинале
//! нет; реальные `GetSysColorPen`/`LoadMessageA`/`LoadMessageW` живут в
//! USER32, а `SYSTEM_KillSystemTimer`/`ScreenSwitchEnable16` — внутренние
//! Wine-символы 16-битных подсистем. Ниже — только `extern "C"`-сигнатуры,
//! линковка — на стороне интегратора (см. NEEDS в SUMMARY.md).
//!
//! Модель данных (как в W3-B102, ветка без `STRICT` в `windef.h` этого
//! дерева): `HANDLE` = `UINT`, `DECLARE_HANDLE`-типы (`HWND`, `HDC`, ...)
//! — алиасы `HANDLE`, `DWORD` = `unsigned long` (`c_ulong`), `LONG`/
//! `LPARAM`/`LRESULT` = `long` (`c_long`), `WPARAM` = `UINT`. На LP64-хосте
//! `long` 64-битный, поэтому размеры структур с `LONG`/`DWORD` здесь шире
//! Win32-ABI; вопрос единой модели крейтсетa — в NEEDS.
//! `CALLBACK`/`WINAPI` (`__stdcall`) на не-i386 в `windef.h` пустые,
//! поэтому callback-типы и extern-функции даны как `extern "system"`/`"C"`.
//!
//! Упаковка: `#include "pshpack1.h"` (стр. 9) в этом дереве — прагма
//! закомментирована (`//#pragma pack(1)`), т.е. глобальной упаковки 1 нет
//! и структуры портированы обычным `#[repr(C)]`. Исключение — поля с
//! `WINE_PACKED`: такие структуры (`WINDOWPLACEMENT`, `DRAWITEMSTRUCT`,
//! `DRAGINFO`) даны как `#[repr(C, packed)]`.
//!
//! `DECL_WINELIB_TYPE_AW(X)` и `#define Y WINELIB_NAME_AW(Y)`:
//! в `windef.h` этого дерева первый макрос — пустой, второй раскрывается
//! в заведомо ошибочный токен (требует суффикс `_A`/`_W`). Как в W3-B118,
//! здесь generic-имя сделано алиасом на A-вариант — расхождение с буквальной
//! сборкой loader'а, зафиксировано в SUMMARY.md/NEEDS для дедупликации.
//!
//! Константы идут в исходном порядке файла; дубль `#define SPI_SETDRAGFULLWINDOWS`/
//! `SPI_GETDRAGFULLWINDOWS` (в оригинале определён дважды) дан один раз.

#![allow(non_camel_case_types, non_snake_case, non_upper_case_globals)]

use std::os::raw::{c_char, c_int, c_long, c_uint, c_ulong, c_void};

// =====================================================================
// dedup: локальные типы из wine/windef.h (non-STRICT ветка, как W3-B102).
// integrator: заменить каноническими при слиянии крейтсетa.
// =====================================================================

/// dedup(windef.h): C `typedef void VOID`.
pub type VOID = c_void;
/// dedup(windef.h): C `typedef int INT`.
pub type INT = c_int;
/// dedup(windef.h): C `typedef unsigned int UINT`.
pub type UINT = c_uint;
/// dedup(windef.h): C `typedef unsigned short WORD`.
pub type WORD = u16;
/// dedup(windef.h): C `typedef unsigned long DWORD`.
pub type DWORD = c_ulong;
/// dedup(windef.h): C `typedef unsigned char BYTE`.
pub type BYTE = u8;
/// dedup(windef.h): C `typedef long LONG`.
pub type LONG = c_long;
/// dedup(windef.h): C `typedef short SHORT`.
pub type SHORT = i16;
/// dedup(windef.h): C `typedef char CHAR`.
pub type CHAR = c_char;
/// dedup(windef.h): C `typedef unsigned short WCHAR`.
pub type WCHAR = u16;
/// dedup(windef.h): C `typedef int WIN_BOOL`.
pub type WIN_BOOL = c_int;
/// dedup(windef.h): C `typedef UINT WPARAM`.
pub type WPARAM = UINT;
/// dedup(windef.h): C `typedef LONG LPARAM`.
pub type LPARAM = c_long;
/// dedup(windef.h): C `typedef LONG LRESULT`.
pub type LRESULT = c_long;
/// dedup(windef.h): C `typedef VOID *PVOID`.
pub type PVOID = *mut VOID;
/// dedup(windef.h): C `typedef VOID *LPVOID`.
pub type LPVOID = *mut VOID;
/// dedup(windef.h): C `typedef CHAR *LPSTR`.
pub type LPSTR = *mut CHAR;
/// dedup(windef.h): C `typedef const CHAR *LPCSTR`.
pub type LPCSTR = *const CHAR;
/// dedup(windef.h): C `typedef WCHAR *LPWSTR`.
pub type LPWSTR = *mut WCHAR;
/// dedup(windef.h): C `typedef const WCHAR *LPCWSTR`.
pub type LPCWSTR = *const WCHAR;
/// dedup(windef.h, ветка без `STRICT`): C `typedef UINT HANDLE`.
pub type HANDLE = UINT;
/// dedup(windef.h, `DECLARE_HANDLE(HWND)` без `STRICT`).
pub type HWND = HANDLE;
/// dedup(windef.h, `DECLARE_HANDLE(HDC)` без `STRICT`).
pub type HDC = HANDLE;
/// dedup(windef.h, `DECLARE_HANDLE(HMENU)` без `STRICT`).
pub type HMENU = HANDLE;
/// dedup(windef.h, `DECLARE_HANDLE(HINSTANCE)` без `STRICT`).
pub type HINSTANCE = HANDLE;
/// dedup(windef.h, `DECLARE_HANDLE(HICON)` без `STRICT`).
pub type HICON = HANDLE;
/// dedup(windef.h, `DECLARE_HANDLE(HCURSOR)` без `STRICT`).
pub type HCURSOR = HANDLE;
/// dedup(windef.h, `DECLARE_HANDLE(HBRUSH)` без `STRICT`).
pub type HBRUSH = HANDLE;
/// dedup(windef.h, `DECLARE_HANDLE(HBITMAP)` без `STRICT`).
pub type HBITMAP = HANDLE;
/// dedup(windef.h): C `typedef HANDLE HMONITOR`.
pub type HMONITOR = HANDLE;
/// dedup(windef.h, `DECLARE_HANDLE(HPEN)` без `STRICT`).
pub type HPEN = HANDLE;
/// dedup(windef.h): C `typedef HINSTANCE HMODULE`.
pub type HMODULE = HINSTANCE;
/// dedup(windef.h16): C `typedef unsigned short UINT16`.
pub type UINT16 = u16;
/// dedup(windef.h16): C `typedef short INT16`.
pub type INT16 = i16;
/// dedup(windef.h16): C `typedef UINT16 HANDLE16`.
pub type HANDLE16 = UINT16;
/// dedup(windef.h16): C `typedef UINT16 WPARAM16`.
pub type WPARAM16 = UINT16;
/// dedup(windef.h16, `DECLARE_HANDLE16(HWND)`).
pub type HWND16 = HANDLE16;
/// dedup(windef.h): C `#define TRUE 1`.
pub const TRUE: WIN_BOOL = 1;
/// dedup(windef.h): C `#define FALSE 0`.
pub const FALSE: WIN_BOOL = 0;
/// dedup(limits): C `UINT_MAX` (используется в `WHEEL_PAGESCROLL`).
pub const UINT_MAX: UINT = UINT::MAX;

/// dedup(windef.h): C `typedef struct tagPOINT { LONG x; LONG y; } POINT`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct POINT {
    pub x: LONG,
    pub y: LONG,
}
/// dedup(windef.h): C `*PPOINT`.
pub type PPOINT = *mut POINT;
/// dedup(windef.h): C `*LPPOINT`.
pub type LPPOINT = *mut POINT;
/// dedup(windef.h): C `typedef struct tagPOINTS { SHORT x; SHORT y; } POINTS`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct POINTS {
    pub x: SHORT,
    pub y: SHORT,
}
/// dedup(windef.h16): C `typedef struct { INT16 x; INT16 y; } POINT16`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct POINT16 {
    pub x: INT16,
    pub y: INT16,
}
/// dedup(windef.h16): C `*LPPOINT16`.
pub type LPPOINT16 = *mut POINT16;
/// dedup(windef.h): C `typedef struct tagRECT { short left; short top; short right; short bottom; } RECT`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RECT {
    pub left: SHORT,
    pub top: SHORT,
    pub right: SHORT,
    pub bottom: SHORT,
}
/// dedup(windef.h): C `*PRECT`.
pub type PRECT = *mut RECT;
/// dedup(windef.h): C `*LPRECT`.
pub type LPRECT = *mut RECT;
/// dedup(windef.h): C `typedef const RECT *LPCRECT`.
pub type LPCRECT = *const RECT;
/// dedup(windef.h): C `typedef LRESULT CALLBACK (*WNDPROC)(HWND,UINT,WPARAM,LPARAM)`.
pub type WNDPROC = Option<extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT>;


// =====================================================================
// HIGHCONTRAST (HCF_*) (строки оригинала ~12+)
// =====================================================================

/// C: `#define HCF_HIGHCONTRASTON 0x00000001` (строка 12).
pub const HCF_HIGHCONTRASTON: u32 = 0x00000001;
/// C: `#define HCF_AVAILABLE 0x00000002` (строка 13).
pub const HCF_AVAILABLE: u32 = 0x00000002;
/// C: `#define HCF_HOTKEYACTIVE 0x00000004` (строка 14).
pub const HCF_HOTKEYACTIVE: u32 = 0x00000004;
/// C: `#define HCF_CONFIRMHOTKEY 0x00000008` (строка 15).
pub const HCF_CONFIRMHOTKEY: u32 = 0x00000008;
/// C: `#define HCF_HOTKEYSOUND 0x00000010` (строка 16).
pub const HCF_HOTKEYSOUND: u32 = 0x00000010;
/// C: `#define HCF_INDICATOR 0x00000020` (строка 17).
pub const HCF_INDICATOR: u32 = 0x00000020;
/// C: `#define HCF_HOTKEYAVAILABLE 0x00000040` (строка 18).
pub const HCF_HOTKEYAVAILABLE: u32 = 0x00000040;
/// C: `typedef struct `struct tagHIGHCONTRASTA`, ... } HIGHCONTRASTA` (строки 20–25).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HIGHCONTRASTA {
    pub cbSize: UINT,
    pub dwFlags: DWORD,
    pub lpszDefaultScheme: LPSTR,
}
/// C: `*LPHIGHCONTRASTA`.
pub type LPHIGHCONTRASTA = *mut HIGHCONTRASTA;
/// C: `typedef struct `struct tagHIGHCONTRASTW`, ... } HIGHCONTRASTW` (строки 27–32).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HIGHCONTRASTW {
    pub cbSize: UINT,
    pub dwFlags: DWORD,
    pub lpszDefaultScheme: LPWSTR,
}
/// C: `*LPHIGHCONTRASTW`.
pub type LPHIGHCONTRASTW = *mut HIGHCONTRASTW;
/// C: `DECL_WINELIB_TYPE_AW(HIGHCONTRAST)` — generic-имя = A-вариант (см. шапку).
pub type HIGHCONTRAST = HIGHCONTRASTA;
/// C: `DECL_WINELIB_TYPE_AW(LPHIGHCONTRAST)` — generic-имя = A-вариант (см. шапку).
pub type LPHIGHCONTRAST = LPHIGHCONTRASTA;

// =====================================================================
// hook-структуры EVENTMSG/MOUSEHOOKSTRUCT/HARDWAREHOOKSTRUCT/DEBUGHOOKINFO (строки оригинала ~37+)
// =====================================================================

/// C: `typedef struct ... } EVENTMSG` (строки 37–44).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EVENTMSG {
    pub message: UINT,
    pub paramL: UINT,
    pub paramH: UINT,
    pub time: DWORD,
    pub hwnd: HWND,
}
/// C: `*LPEVENTMSG`.
pub type LPEVENTMSG = *mut EVENTMSG;
/// C: `typedef struct ... } MOUSEHOOKSTRUCT` (строки 49–55).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MOUSEHOOKSTRUCT {
    pub pt: POINT,
    pub hwnd: HWND,
    pub wHitTestCode: UINT,
    pub dwExtraInfo: DWORD,
}
/// C: `*PMOUSEHOOKSTRUCT`.
pub type PMOUSEHOOKSTRUCT = *mut MOUSEHOOKSTRUCT;
/// C: `*LPMOUSEHOOKSTRUCT`.
pub type LPMOUSEHOOKSTRUCT = *mut MOUSEHOOKSTRUCT;
/// C: `typedef struct ... } HARDWAREHOOKSTRUCT` (строки 60–66).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HARDWAREHOOKSTRUCT {
    pub hWnd: HWND,
    pub wMessage: UINT,
    pub wParam: WPARAM,
    pub lParam: LPARAM,
}
/// C: `*LPHARDWAREHOOKSTRUCT`.
pub type LPHARDWAREHOOKSTRUCT = *mut HARDWAREHOOKSTRUCT;
/// C: `typedef struct ... } DEBUGHOOKINFO` (строки 71–78).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DEBUGHOOKINFO {
    pub idThread: DWORD,
    pub idThreadInstaller: DWORD,
    pub lParam: LPARAM,
    pub wParam: WPARAM,
    pub code: INT,
}
/// C: `*LPDEBUGHOOKINFO`.
pub type LPDEBUGHOOKINFO = *mut DEBUGHOOKINFO;

// =====================================================================
// HKL_*/KLF_* и диалоговые FVIRTKEY/ANIMATIONINFO/NMHDR/DRAWTEXTPARAMS (строки оригинала ~80+)
// =====================================================================

/// C: `#define HKL_PREV 0` (строка 80).
pub const HKL_PREV: u32 = 0;
/// C: `#define HKL_NEXT 1` (строка 81).
pub const HKL_NEXT: u32 = 1;
/// C: `#define KLF_ACTIVATE 0x00000001` (строка 83).
pub const KLF_ACTIVATE: u32 = 0x00000001;
/// C: `#define KLF_SUBSTITUTE_OK 0x00000002` (строка 84).
pub const KLF_SUBSTITUTE_OK: u32 = 0x00000002;
/// C: `#define KLF_UNLOADPREVIOUS 0x00000004` (строка 85).
pub const KLF_UNLOADPREVIOUS: u32 = 0x00000004;
/// C: `#define KLF_REORDER 0x00000008` (строка 86).
pub const KLF_REORDER: u32 = 0x00000008;
/// C: `#define KLF_REPLACELANG 0x00000010` (строка 87).
pub const KLF_REPLACELANG: u32 = 0x00000010;
/// C: `#define KLF_NOTELLSHELL 0x00000080` (строка 88).
pub const KLF_NOTELLSHELL: u32 = 0x00000080;
/// C: `#define KL_NAMELENGTH 9` (строка 90).
pub const KL_NAMELENGTH: u32 = 9;
/// C: `#define FVIRTKEY TRUE` (строка 98).
pub const FVIRTKEY: WIN_BOOL = TRUE;
/// C: `#define FNOINVERT 0x02` (строка 99).
pub const FNOINVERT: u32 = 0x02;
/// C: `#define FSHIFT 0x04` (строка 100).
pub const FSHIFT: u32 = 0x04;
/// C: `#define FCONTROL 0x08` (строка 101).
pub const FCONTROL: u32 = 0x08;
/// C: `#define FALT 0x10` (строка 102).
pub const FALT: u32 = 0x10;
/// C: `typedef struct `struct tagANIMATIONINFO`, ... } ANIMATIONINFO` (строки 105–109).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ANIMATIONINFO {
    pub cbSize: UINT,
    pub iMinAnimate: INT,
}
/// C: `*LPANIMATIONINFO`.
pub type LPANIMATIONINFO = *mut ANIMATIONINFO;
/// C: `typedef struct `struct tagNMHDR`, ... } NMHDR` (строки 111–116).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NMHDR {
    pub hwndFrom: HWND,
    pub idFrom: UINT,
    pub code: UINT,
}
/// C: `*LPNMHDR`.
pub type LPNMHDR = *mut NMHDR;
/// C: `typedef struct ... } DRAWTEXTPARAMS` (строки 118–125).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DRAWTEXTPARAMS {
    pub cbSize: UINT,
    pub iTabLength: INT,
    pub iLeftMargin: INT,
    pub iRightMargin: INT,
    pub uiLengthDrawn: UINT,
}
/// C: `*LPDRAWTEXTPARAMS`.
pub type LPDRAWTEXTPARAMS = *mut DRAWTEXTPARAMS;

// =====================================================================
// WM_USER, DT_*, CWPSTRUCT*, WINDOWPLACEMENT (строки оригинала ~127+)
// =====================================================================

/// C: `#define WM_USER 0x0400` (строка 127).
pub const WM_USER: u32 = 0x0400;
/// C: `#define DT_EDITCONTROL 0x00002000` (строка 129).
pub const DT_EDITCONTROL: u32 = 0x00002000;
/// C: `#define DT_PATH_ELLIPSIS 0x00004000` (строка 130).
pub const DT_PATH_ELLIPSIS: u32 = 0x00004000;
/// C: `#define DT_END_ELLIPSIS 0x00008000` (строка 131).
pub const DT_END_ELLIPSIS: u32 = 0x00008000;
/// C: `#define DT_MODIFYSTRING 0x00010000` (строка 132).
pub const DT_MODIFYSTRING: u32 = 0x00010000;
/// C: `#define DT_RTLREADING 0x00020000` (строка 133).
pub const DT_RTLREADING: u32 = 0x00020000;
/// C: `#define DT_WORD_ELLIPSIS 0x00040000` (строка 134).
pub const DT_WORD_ELLIPSIS: u32 = 0x00040000;
/// C: `typedef struct ... } CWPSTRUCT16` (строки 136–142).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CWPSTRUCT16 {
    pub lParam: LPARAM,
    pub wParam: WPARAM16,
    pub message: UINT16,
    pub hwnd: HWND16,
}
/// C: `*LPCWPSTRUCT16`.
pub type LPCWPSTRUCT16 = *mut CWPSTRUCT16;
/// C: `typedef struct ... } CWPSTRUCT` (строки 144–150).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CWPSTRUCT {
    pub lParam: LPARAM,
    pub wParam: WPARAM,
    pub message: UINT,
    pub hwnd: HWND,
}
/// C: `*LPCWPSTRUCT`.
pub type LPCWPSTRUCT = *mut CWPSTRUCT;
/// C: `typedef struct ... } CWPRETSTRUCT16` (строки 154–161).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CWPRETSTRUCT16 {
    pub lResult: LRESULT,
    pub lParam: LPARAM,
    pub wParam: WPARAM16,
    pub message: DWORD,
    pub hwnd: HWND16,
}
/// C: `*LPCWPRETSTRUCT16`.
pub type LPCWPRETSTRUCT16 = *mut CWPRETSTRUCT16;
/// C: `typedef struct ... } CWPRETSTRUCT` (строки 163–170).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CWPRETSTRUCT {
    pub lResult: LRESULT,
    pub lParam: LPARAM,
    pub wParam: WPARAM,
    pub message: DWORD,
    pub hwnd: HWND,
}
/// C: `*LPCWPRETSTRUCT`.
pub type LPCWPRETSTRUCT = *mut CWPRETSTRUCT;
/// C: `typedef struct ... } WINDOWPLACEMENT` (строки 172–180).
#[repr(C, packed)]
pub struct WINDOWPLACEMENT {
    pub length: UINT,
    pub flags: UINT,
    pub showCmd: UINT,
    pub ptMinPosition: POINT,
    pub ptMaxPosition: POINT,
    pub rcNormalPosition: RECT,
}
/// C: `*LPWINDOWPLACEMENT`.
pub type LPWINDOWPLACEMENT = *mut WINDOWPLACEMENT;

// =====================================================================
// стили диалогов/кнопок, owner-draw, OEM-ординалы, курсоры/иконки, цвета (строки оригинала ~184+)
// =====================================================================

/// C: `#define WPF_SETMINPOSITION 0x0001` (строка 184).
pub const WPF_SETMINPOSITION: u32 = 0x0001;
/// C: `#define WPF_RESTORETOMAXIMIZED 0x0002` (строка 185).
pub const WPF_RESTORETOMAXIMIZED: u32 = 0x0002;
/// C: `#define DLGWINDOWEXTRA 30` (строка 190).
pub const DLGWINDOWEXTRA: u32 = 30;
/// C: `#define BS_PUSHBUTTON 0x00000000` (строка 193).
pub const BS_PUSHBUTTON: u32 = 0x00000000;
/// C: `#define BS_DEFPUSHBUTTON 0x00000001` (строка 194).
pub const BS_DEFPUSHBUTTON: u32 = 0x00000001;
/// C: `#define BS_CHECKBOX 0x00000002` (строка 195).
pub const BS_CHECKBOX: u32 = 0x00000002;
/// C: `#define BS_AUTOCHECKBOX 0x00000003` (строка 196).
pub const BS_AUTOCHECKBOX: u32 = 0x00000003;
/// C: `#define BS_RADIOBUTTON 0x00000004` (строка 197).
pub const BS_RADIOBUTTON: u32 = 0x00000004;
/// C: `#define BS_3STATE 0x00000005` (строка 198).
pub const BS_3STATE: u32 = 0x00000005;
/// C: `#define BS_AUTO3STATE 0x00000006` (строка 199).
pub const BS_AUTO3STATE: u32 = 0x00000006;
/// C: `#define BS_GROUPBOX 0x00000007` (строка 200).
pub const BS_GROUPBOX: u32 = 0x00000007;
/// C: `#define BS_USERBUTTON 0x00000008` (строка 201).
pub const BS_USERBUTTON: u32 = 0x00000008;
/// C: `#define BS_AUTORADIOBUTTON 0x00000009` (строка 202).
pub const BS_AUTORADIOBUTTON: u32 = 0x00000009;
/// C: `#define BS_OWNERDRAW 0x0000000B` (строка 203).
pub const BS_OWNERDRAW: u32 = 0x0000000B;
/// C: `#define BS_LEFTTEXT 0x00000020` (строка 204).
pub const BS_LEFTTEXT: u32 = 0x00000020;
/// C: `#define BS_TEXT 0x00000000` (строка 206).
pub const BS_TEXT: u32 = 0x00000000;
/// C: `#define BS_ICON 0x00000040` (строка 207).
pub const BS_ICON: u32 = 0x00000040;
/// C: `#define BS_BITMAP 0x00000080` (строка 208).
pub const BS_BITMAP: u32 = 0x00000080;
/// C: `#define BS_LEFT 0x00000100` (строка 209).
pub const BS_LEFT: u32 = 0x00000100;
/// C: `#define BS_RIGHT 0x00000200` (строка 210).
pub const BS_RIGHT: u32 = 0x00000200;
/// C: `#define BS_CENTER 0x00000300` (строка 211).
pub const BS_CENTER: u32 = 0x00000300;
/// C: `#define BS_TOP 0x00000400` (строка 212).
pub const BS_TOP: u32 = 0x00000400;
/// C: `#define BS_BOTTOM 0x00000800` (строка 213).
pub const BS_BOTTOM: u32 = 0x00000800;
/// C: `#define BS_VCENTER 0x00000C00` (строка 214).
pub const BS_VCENTER: u32 = 0x00000C00;
/// C: `#define BS_PUSHLIKE 0x00001000` (строка 215).
pub const BS_PUSHLIKE: u32 = 0x00001000;
/// C: `#define BS_MULTILINE 0x00002000` (строка 216).
pub const BS_MULTILINE: u32 = 0x00002000;
/// C: `#define BS_NOTIFY 0x00004000` (строка 217).
pub const BS_NOTIFY: u32 = 0x00004000;
/// C: `#define BS_FLAT 0x00008000` (строка 218).
pub const BS_FLAT: u32 = 0x00008000;
/// C: `#define DS_ABSALIGN 0x0001` (строка 221).
pub const DS_ABSALIGN: u32 = 0x0001;
/// C: `#define DS_SYSMODAL 0x0002` (строка 222).
pub const DS_SYSMODAL: u32 = 0x0002;
/// C: `#define DS_3DLOOK 0x0004` (строка 223).
pub const DS_3DLOOK: u32 = 0x0004;
/// C: `#define DS_FIXEDSYS 0x0008` (строка 224).
pub const DS_FIXEDSYS: u32 = 0x0008;
/// C: `#define DS_NOFAILCREATE 0x0010` (строка 225).
pub const DS_NOFAILCREATE: u32 = 0x0010;
/// C: `#define DS_LOCALEDIT 0x0020` (строка 226).
pub const DS_LOCALEDIT: u32 = 0x0020;
/// C: `#define DS_SETFONT 0x0040` (строка 227).
pub const DS_SETFONT: u32 = 0x0040;
/// C: `#define DS_MODALFRAME 0x0080` (строка 228).
pub const DS_MODALFRAME: u32 = 0x0080;
/// C: `#define DS_NOIDLEMSG 0x0100` (строка 229).
pub const DS_NOIDLEMSG: u32 = 0x0100;
/// C: `#define DS_SETFOREGROUND 0x0200` (строка 230).
pub const DS_SETFOREGROUND: u32 = 0x0200;
/// C: `#define DS_CONTROL 0x0400` (строка 231).
pub const DS_CONTROL: u32 = 0x0400;
/// C: `#define DS_CENTER 0x0800` (строка 232).
pub const DS_CENTER: u32 = 0x0800;
/// C: `#define DS_CENTERMOUSE 0x1000` (строка 233).
pub const DS_CENTERMOUSE: u32 = 0x1000;
/// C: `#define DS_CONTEXTHELP 0x2000` (строка 234).
pub const DS_CONTEXTHELP: u32 = 0x2000;
/// C: `#define DM_GETDEFID (WM_USER+0)` (строка 238).
pub const DM_GETDEFID: u32 = (WM_USER+0);
/// C: `#define DM_SETDEFID (WM_USER+1)` (строка 239).
pub const DM_SETDEFID: u32 = (WM_USER+1);
/// C: `#define DC_HASDEFID 0x534b` (строка 241).
pub const DC_HASDEFID: u32 = 0x534b;
/// C: `#define ODT_MENU 1` (строка 244).
pub const ODT_MENU: u32 = 1;
/// C: `#define ODT_LISTBOX 2` (строка 245).
pub const ODT_LISTBOX: u32 = 2;
/// C: `#define ODT_COMBOBOX 3` (строка 246).
pub const ODT_COMBOBOX: u32 = 3;
/// C: `#define ODT_BUTTON 4` (строка 247).
pub const ODT_BUTTON: u32 = 4;
/// C: `#define ODT_STATIC 5` (строка 248).
pub const ODT_STATIC: u32 = 5;
/// C: `#define ODA_DRAWENTIRE 0x0001` (строка 251).
pub const ODA_DRAWENTIRE: u32 = 0x0001;
/// C: `#define ODA_SELECT 0x0002` (строка 252).
pub const ODA_SELECT: u32 = 0x0002;
/// C: `#define ODA_FOCUS 0x0004` (строка 253).
pub const ODA_FOCUS: u32 = 0x0004;
/// C: `#define ODS_SELECTED 0x0001` (строка 256).
pub const ODS_SELECTED: u32 = 0x0001;
/// C: `#define ODS_GRAYED 0x0002` (строка 257).
pub const ODS_GRAYED: u32 = 0x0002;
/// C: `#define ODS_DISABLED 0x0004` (строка 258).
pub const ODS_DISABLED: u32 = 0x0004;
/// C: `#define ODS_CHECKED 0x0008` (строка 259).
pub const ODS_CHECKED: u32 = 0x0008;
/// C: `#define ODS_FOCUS 0x0010` (строка 260).
pub const ODS_FOCUS: u32 = 0x0010;
/// C: `#define ODS_COMBOBOXEDIT 0x1000` (строка 261).
pub const ODS_COMBOBOXEDIT: u32 = 0x1000;
/// C: `#define ODS_HOTLIGHT 0x0040` (строка 262).
pub const ODS_HOTLIGHT: u32 = 0x0040;
/// C: `#define ODS_INACTIVE 0x0080` (строка 263).
pub const ODS_INACTIVE: u32 = 0x0080;
/// C: `#define ES_LEFT 0x00000000` (строка 266).
pub const ES_LEFT: u32 = 0x00000000;
/// C: `#define ES_CENTER 0x00000001` (строка 267).
pub const ES_CENTER: u32 = 0x00000001;
/// C: `#define ES_RIGHT 0x00000002` (строка 268).
pub const ES_RIGHT: u32 = 0x00000002;
/// C: `#define ES_MULTILINE 0x00000004` (строка 269).
pub const ES_MULTILINE: u32 = 0x00000004;
/// C: `#define ES_UPPERCASE 0x00000008` (строка 270).
pub const ES_UPPERCASE: u32 = 0x00000008;
/// C: `#define ES_LOWERCASE 0x00000010` (строка 271).
pub const ES_LOWERCASE: u32 = 0x00000010;
/// C: `#define ES_PASSWORD 0x00000020` (строка 272).
pub const ES_PASSWORD: u32 = 0x00000020;
/// C: `#define ES_AUTOVSCROLL 0x00000040` (строка 273).
pub const ES_AUTOVSCROLL: u32 = 0x00000040;
/// C: `#define ES_AUTOHSCROLL 0x00000080` (строка 274).
pub const ES_AUTOHSCROLL: u32 = 0x00000080;
/// C: `#define ES_NOHIDESEL 0x00000100` (строка 275).
pub const ES_NOHIDESEL: u32 = 0x00000100;
/// C: `#define ES_OEMCONVERT 0x00000400` (строка 276).
pub const ES_OEMCONVERT: u32 = 0x00000400;
/// C: `#define ES_READONLY 0x00000800` (строка 277).
pub const ES_READONLY: u32 = 0x00000800;
/// C: `#define ES_WANTRETURN 0x00001000` (строка 278).
pub const ES_WANTRETURN: u32 = 0x00001000;
/// C: `#define ES_NUMBER 0x00002000` (строка 279).
pub const ES_NUMBER: u32 = 0x00002000;
/// C: `#define OBM_CLOSED 32731` (строка 282).
pub const OBM_CLOSED: u32 = 32731;
/// C: `#define OBM_RADIOCHECK 32732` (строка 283).
pub const OBM_RADIOCHECK: u32 = 32732;
/// C: `#define OBM_TRTYPE 32733` (строка 284).
pub const OBM_TRTYPE: u32 = 32733;
/// C: `#define OBM_LFARROWI 32734` (строка 285).
pub const OBM_LFARROWI: u32 = 32734;
/// C: `#define OBM_RGARROWI 32735` (строка 286).
pub const OBM_RGARROWI: u32 = 32735;
/// C: `#define OBM_DNARROWI 32736` (строка 287).
pub const OBM_DNARROWI: u32 = 32736;
/// C: `#define OBM_UPARROWI 32737` (строка 288).
pub const OBM_UPARROWI: u32 = 32737;
/// C: `#define OBM_COMBO 32738` (строка 289).
pub const OBM_COMBO: u32 = 32738;
/// C: `#define OBM_MNARROW 32739` (строка 290).
pub const OBM_MNARROW: u32 = 32739;
/// C: `#define OBM_LFARROWD 32740` (строка 291).
pub const OBM_LFARROWD: u32 = 32740;
/// C: `#define OBM_RGARROWD 32741` (строка 292).
pub const OBM_RGARROWD: u32 = 32741;
/// C: `#define OBM_DNARROWD 32742` (строка 293).
pub const OBM_DNARROWD: u32 = 32742;
/// C: `#define OBM_UPARROWD 32743` (строка 294).
pub const OBM_UPARROWD: u32 = 32743;
/// C: `#define OBM_RESTORED 32744` (строка 295).
pub const OBM_RESTORED: u32 = 32744;
/// C: `#define OBM_ZOOMD 32745` (строка 296).
pub const OBM_ZOOMD: u32 = 32745;
/// C: `#define OBM_REDUCED 32746` (строка 297).
pub const OBM_REDUCED: u32 = 32746;
/// C: `#define OBM_RESTORE 32747` (строка 298).
pub const OBM_RESTORE: u32 = 32747;
/// C: `#define OBM_ZOOM 32748` (строка 299).
pub const OBM_ZOOM: u32 = 32748;
/// C: `#define OBM_REDUCE 32749` (строка 300).
pub const OBM_REDUCE: u32 = 32749;
/// C: `#define OBM_LFARROW 32750` (строка 301).
pub const OBM_LFARROW: u32 = 32750;
/// C: `#define OBM_RGARROW 32751` (строка 302).
pub const OBM_RGARROW: u32 = 32751;
/// C: `#define OBM_DNARROW 32752` (строка 303).
pub const OBM_DNARROW: u32 = 32752;
/// C: `#define OBM_UPARROW 32753` (строка 304).
pub const OBM_UPARROW: u32 = 32753;
/// C: `#define OBM_CLOSE 32754` (строка 305).
pub const OBM_CLOSE: u32 = 32754;
/// C: `#define OBM_OLD_RESTORE 32755` (строка 306).
pub const OBM_OLD_RESTORE: u32 = 32755;
/// C: `#define OBM_OLD_ZOOM 32756` (строка 307).
pub const OBM_OLD_ZOOM: u32 = 32756;
/// C: `#define OBM_OLD_REDUCE 32757` (строка 308).
pub const OBM_OLD_REDUCE: u32 = 32757;
/// C: `#define OBM_BTNCORNERS 32758` (строка 309).
pub const OBM_BTNCORNERS: u32 = 32758;
/// C: `#define OBM_CHECKBOXES 32759` (строка 310).
pub const OBM_CHECKBOXES: u32 = 32759;
/// C: `#define OBM_CHECK 32760` (строка 311).
pub const OBM_CHECK: u32 = 32760;
/// C: `#define OBM_BTSIZE 32761` (строка 312).
pub const OBM_BTSIZE: u32 = 32761;
/// C: `#define OBM_OLD_LFARROW 32762` (строка 313).
pub const OBM_OLD_LFARROW: u32 = 32762;
/// C: `#define OBM_OLD_RGARROW 32763` (строка 314).
pub const OBM_OLD_RGARROW: u32 = 32763;
/// C: `#define OBM_OLD_DNARROW 32764` (строка 315).
pub const OBM_OLD_DNARROW: u32 = 32764;
/// C: `#define OBM_OLD_UPARROW 32765` (строка 316).
pub const OBM_OLD_UPARROW: u32 = 32765;
/// C: `#define OBM_SIZE 32766` (строка 317).
pub const OBM_SIZE: u32 = 32766;
/// C: `#define OBM_OLD_CLOSE 32767` (строка 318).
pub const OBM_OLD_CLOSE: u32 = 32767;
/// C: `#define OCR_BUMMER 100` (строка 320).
pub const OCR_BUMMER: u32 = 100;
/// C: `#define OCR_DRAGOBJECT 101` (строка 321).
pub const OCR_DRAGOBJECT: u32 = 101;
/// C: `#define OCR_NORMAL 32512` (строка 323).
pub const OCR_NORMAL: u32 = 32512;
/// C: `#define OCR_IBEAM 32513` (строка 324).
pub const OCR_IBEAM: u32 = 32513;
/// C: `#define OCR_WAIT 32514` (строка 325).
pub const OCR_WAIT: u32 = 32514;
/// C: `#define OCR_CROSS 32515` (строка 326).
pub const OCR_CROSS: u32 = 32515;
/// C: `#define OCR_UP 32516` (строка 327).
pub const OCR_UP: u32 = 32516;
/// C: `#define OCR_SIZE 32640` (строка 328).
pub const OCR_SIZE: u32 = 32640;
/// C: `#define OCR_ICON 32641` (строка 329).
pub const OCR_ICON: u32 = 32641;
/// C: `#define OCR_SIZENWSE 32642` (строка 330).
pub const OCR_SIZENWSE: u32 = 32642;
/// C: `#define OCR_SIZENESW 32643` (строка 331).
pub const OCR_SIZENESW: u32 = 32643;
/// C: `#define OCR_SIZEWE 32644` (строка 332).
pub const OCR_SIZEWE: u32 = 32644;
/// C: `#define OCR_SIZENS 32645` (строка 333).
pub const OCR_SIZENS: u32 = 32645;
/// C: `#define OCR_SIZEALL 32646` (строка 334).
pub const OCR_SIZEALL: u32 = 32646;
/// C: `#define OCR_ICOCUR 32647` (строка 335).
pub const OCR_ICOCUR: u32 = 32647;
/// C: `#define OCR_NO 32648` (строка 336).
pub const OCR_NO: u32 = 32648;
/// C: `#define OCR_APPSTARTING 32650` (строка 337).
pub const OCR_APPSTARTING: u32 = 32650;
/// C: `#define OCR_HELP 32651` (строка 338).
pub const OCR_HELP: u32 = 32651;
/// C: `#define OIC_SAMPLE 32512` (строка 340).
pub const OIC_SAMPLE: u32 = 32512;
/// C: `#define OIC_HAND 32513` (строка 341).
pub const OIC_HAND: u32 = 32513;
/// C: `#define OIC_QUES 32514` (строка 342).
pub const OIC_QUES: u32 = 32514;
/// C: `#define OIC_BANG 32515` (строка 343).
pub const OIC_BANG: u32 = 32515;
/// C: `#define OIC_NOTE 32516` (строка 344).
pub const OIC_NOTE: u32 = 32516;
/// C: `#define OIC_PORTRAIT 32517` (строка 345).
pub const OIC_PORTRAIT: u32 = 32517;
/// C: `#define OIC_LANDSCAPE 32518` (строка 346).
pub const OIC_LANDSCAPE: u32 = 32518;
/// C: `#define OIC_WINEICON 32519` (строка 347).
pub const OIC_WINEICON: u32 = 32519;
/// C: `#define OIC_FOLDER 32520` (строка 348).
pub const OIC_FOLDER: u32 = 32520;
/// C: `#define OIC_FOLDER2 32521` (строка 349).
pub const OIC_FOLDER2: u32 = 32521;
/// C: `#define OIC_FLOPPY 32522` (строка 350).
pub const OIC_FLOPPY: u32 = 32522;
/// C: `#define OIC_CDROM 32523` (строка 351).
pub const OIC_CDROM: u32 = 32523;
/// C: `#define OIC_HDISK 32524` (строка 352).
pub const OIC_HDISK: u32 = 32524;
/// C: `#define OIC_NETWORK 32525` (строка 353).
pub const OIC_NETWORK: u32 = 32525;
/// C: `#define COLOR_SCROLLBAR 0` (строка 355).
pub const COLOR_SCROLLBAR: u32 = 0;
/// C: `#define COLOR_BACKGROUND 1` (строка 356).
pub const COLOR_BACKGROUND: u32 = 1;
/// C: `#define COLOR_ACTIVECAPTION 2` (строка 357).
pub const COLOR_ACTIVECAPTION: u32 = 2;
/// C: `#define COLOR_INACTIVECAPTION 3` (строка 358).
pub const COLOR_INACTIVECAPTION: u32 = 3;
/// C: `#define COLOR_MENU 4` (строка 359).
pub const COLOR_MENU: u32 = 4;
/// C: `#define COLOR_WINDOW 5` (строка 360).
pub const COLOR_WINDOW: u32 = 5;
/// C: `#define COLOR_WINDOWFRAME 6` (строка 361).
pub const COLOR_WINDOWFRAME: u32 = 6;
/// C: `#define COLOR_MENUTEXT 7` (строка 362).
pub const COLOR_MENUTEXT: u32 = 7;
/// C: `#define COLOR_WINDOWTEXT 8` (строка 363).
pub const COLOR_WINDOWTEXT: u32 = 8;
/// C: `#define COLOR_CAPTIONTEXT 9` (строка 364).
pub const COLOR_CAPTIONTEXT: u32 = 9;
/// C: `#define COLOR_ACTIVEBORDER 10` (строка 365).
pub const COLOR_ACTIVEBORDER: u32 = 10;
/// C: `#define COLOR_INACTIVEBORDER 11` (строка 366).
pub const COLOR_INACTIVEBORDER: u32 = 11;
/// C: `#define COLOR_APPWORKSPACE 12` (строка 367).
pub const COLOR_APPWORKSPACE: u32 = 12;
/// C: `#define COLOR_HIGHLIGHT 13` (строка 368).
pub const COLOR_HIGHLIGHT: u32 = 13;
/// C: `#define COLOR_HIGHLIGHTTEXT 14` (строка 369).
pub const COLOR_HIGHLIGHTTEXT: u32 = 14;
/// C: `#define COLOR_BTNFACE 15` (строка 370).
pub const COLOR_BTNFACE: u32 = 15;
/// C: `#define COLOR_BTNSHADOW 16` (строка 371).
pub const COLOR_BTNSHADOW: u32 = 16;
/// C: `#define COLOR_GRAYTEXT 17` (строка 372).
pub const COLOR_GRAYTEXT: u32 = 17;
/// C: `#define COLOR_BTNTEXT 18` (строка 373).
pub const COLOR_BTNTEXT: u32 = 18;
/// C: `#define COLOR_INACTIVECAPTIONTEXT 19` (строка 374).
pub const COLOR_INACTIVECAPTIONTEXT: u32 = 19;
/// C: `#define COLOR_BTNHIGHLIGHT 20` (строка 375).
pub const COLOR_BTNHIGHLIGHT: u32 = 20;
/// C: `#define COLOR_3DDKSHADOW 21` (строка 377).
pub const COLOR_3DDKSHADOW: u32 = 21;
/// C: `#define COLOR_3DLIGHT 22` (строка 378).
pub const COLOR_3DLIGHT: u32 = 22;
/// C: `#define COLOR_INFOTEXT 23` (строка 379).
pub const COLOR_INFOTEXT: u32 = 23;
/// C: `#define COLOR_INFOBK 24` (строка 380).
pub const COLOR_INFOBK: u32 = 24;
/// C: `#define COLOR_DESKTOP COLOR_BACKGROUND` (строка 381).
pub const COLOR_DESKTOP: u32 = COLOR_BACKGROUND;
/// C: `#define COLOR_3DFACE COLOR_BTNFACE` (строка 382).
pub const COLOR_3DFACE: u32 = COLOR_BTNFACE;
/// C: `#define COLOR_3DSHADOW COLOR_BTNSHADOW` (строка 383).
pub const COLOR_3DSHADOW: u32 = COLOR_BTNSHADOW;
/// C: `#define COLOR_3DHIGHLIGHT COLOR_BTNHIGHLIGHT` (строка 384).
pub const COLOR_3DHIGHLIGHT: u32 = COLOR_BTNHIGHLIGHT;
/// C: `#define COLOR_3DHILIGHT COLOR_BTNHIGHLIGHT` (строка 385).
pub const COLOR_3DHILIGHT: u32 = COLOR_BTNHIGHLIGHT;
/// C: `#define COLOR_BTNHILIGHT COLOR_BTNHIGHLIGHT` (строка 386).
pub const COLOR_BTNHILIGHT: u32 = COLOR_BTNHIGHLIGHT;
/// C: `#define COLOR_ALTERNATEBTNFACE 25` (строка 388).
pub const COLOR_ALTERNATEBTNFACE: u32 = 25;
/// C: `#define COLOR_HOTLIGHT 26` (строка 389).
pub const COLOR_HOTLIGHT: u32 = 26;
/// C: `#define COLOR_GRADIENTACTIVECAPTION 27` (строка 390).
pub const COLOR_GRADIENTACTIVECAPTION: u32 = 27;
/// C: `#define COLOR_GRADIENTINACTIVECAPTION 28` (строка 391).
pub const COLOR_GRADIENTINACTIVECAPTION: u32 = 28;

// =====================================================================
// WM_CTLCOLOR, сообщения/нотификации edit-контрола (строки оригинала ~394+)
// =====================================================================

/// C: `#define CTLCOLOR_MSGBOX 0` (строка 394).
pub const CTLCOLOR_MSGBOX: u32 = 0;
/// C: `#define CTLCOLOR_EDIT 1` (строка 395).
pub const CTLCOLOR_EDIT: u32 = 1;
/// C: `#define CTLCOLOR_LISTBOX 2` (строка 396).
pub const CTLCOLOR_LISTBOX: u32 = 2;
/// C: `#define CTLCOLOR_BTN 3` (строка 397).
pub const CTLCOLOR_BTN: u32 = 3;
/// C: `#define CTLCOLOR_DLG 4` (строка 398).
pub const CTLCOLOR_DLG: u32 = 4;
/// C: `#define CTLCOLOR_SCROLLBAR 5` (строка 399).
pub const CTLCOLOR_SCROLLBAR: u32 = 5;
/// C: `#define CTLCOLOR_STATIC 6` (строка 400).
pub const CTLCOLOR_STATIC: u32 = 6;
/// C: `#define EM_GETSEL 0x00b0` (строка 403).
pub const EM_GETSEL: u32 = 0x00b0;
/// C: `#define EM_SETSEL 0x00b1` (строка 404).
pub const EM_SETSEL: u32 = 0x00b1;
/// C: `#define EM_GETRECT 0x00b2` (строка 405).
pub const EM_GETRECT: u32 = 0x00b2;
/// C: `#define EM_SETRECT 0x00b3` (строка 406).
pub const EM_SETRECT: u32 = 0x00b3;
/// C: `#define EM_SETRECTNP 0x00b4` (строка 407).
pub const EM_SETRECTNP: u32 = 0x00b4;
/// C: `#define EM_SCROLL 0x00b5` (строка 408).
pub const EM_SCROLL: u32 = 0x00b5;
/// C: `#define EM_LINESCROLL 0x00b6` (строка 409).
pub const EM_LINESCROLL: u32 = 0x00b6;
/// C: `#define EM_SCROLLCARET 0x00b7` (строка 410).
pub const EM_SCROLLCARET: u32 = 0x00b7;
/// C: `#define EM_GETMODIFY 0x00b8` (строка 411).
pub const EM_GETMODIFY: u32 = 0x00b8;
/// C: `#define EM_SETMODIFY 0x00b9` (строка 412).
pub const EM_SETMODIFY: u32 = 0x00b9;
/// C: `#define EM_GETLINECOUNT 0x00ba` (строка 413).
pub const EM_GETLINECOUNT: u32 = 0x00ba;
/// C: `#define EM_LINEINDEX 0x00bb` (строка 414).
pub const EM_LINEINDEX: u32 = 0x00bb;
/// C: `#define EM_SETHANDLE 0x00bc` (строка 415).
pub const EM_SETHANDLE: u32 = 0x00bc;
/// C: `#define EM_GETHANDLE 0x00bd` (строка 416).
pub const EM_GETHANDLE: u32 = 0x00bd;
/// C: `#define EM_GETTHUMB 0x00be` (строка 417).
pub const EM_GETTHUMB: u32 = 0x00be;
/// C: `#define EM_LINELENGTH 0x00c1` (строка 419).
pub const EM_LINELENGTH: u32 = 0x00c1;
/// C: `#define EM_REPLACESEL 0x00c2` (строка 420).
pub const EM_REPLACESEL: u32 = 0x00c2;
/// C: `#define EM_GETLINE 0x00c4` (строка 422).
pub const EM_GETLINE: u32 = 0x00c4;
/// C: `#define EM_LIMITTEXT 0x00c5` (строка 423).
pub const EM_LIMITTEXT: u32 = 0x00c5;
/// C: `#define EM_CANUNDO 0x00c6` (строка 424).
pub const EM_CANUNDO: u32 = 0x00c6;
/// C: `#define EM_UNDO 0x00c7` (строка 425).
pub const EM_UNDO: u32 = 0x00c7;
/// C: `#define EM_FMTLINES 0x00c8` (строка 426).
pub const EM_FMTLINES: u32 = 0x00c8;
/// C: `#define EM_LINEFROMCHAR 0x00c9` (строка 427).
pub const EM_LINEFROMCHAR: u32 = 0x00c9;
/// C: `#define EM_SETTABSTOPS 0x00cb` (строка 429).
pub const EM_SETTABSTOPS: u32 = 0x00cb;
/// C: `#define EM_SETPASSWORDCHAR 0x00cc` (строка 430).
pub const EM_SETPASSWORDCHAR: u32 = 0x00cc;
/// C: `#define EM_EMPTYUNDOBUFFER 0x00cd` (строка 431).
pub const EM_EMPTYUNDOBUFFER: u32 = 0x00cd;
/// C: `#define EM_GETFIRSTVISIBLELINE 0x00ce` (строка 432).
pub const EM_GETFIRSTVISIBLELINE: u32 = 0x00ce;
/// C: `#define EM_SETREADONLY 0x00cf` (строка 433).
pub const EM_SETREADONLY: u32 = 0x00cf;
/// C: `#define EM_SETWORDBREAKPROC 0x00d0` (строка 434).
pub const EM_SETWORDBREAKPROC: u32 = 0x00d0;
/// C: `#define EM_GETWORDBREAKPROC 0x00d1` (строка 435).
pub const EM_GETWORDBREAKPROC: u32 = 0x00d1;
/// C: `#define EM_GETPASSWORDCHAR 0x00d2` (строка 436).
pub const EM_GETPASSWORDCHAR: u32 = 0x00d2;
/// C: `#define EM_SETMARGINS 0x00d3` (строка 437).
pub const EM_SETMARGINS: u32 = 0x00d3;
/// C: `#define EM_GETMARGINS 0x00d4` (строка 438).
pub const EM_GETMARGINS: u32 = 0x00d4;
/// C: `#define EM_GETLIMITTEXT 0x00d5` (строка 439).
pub const EM_GETLIMITTEXT: u32 = 0x00d5;
/// C: `#define EM_POSFROMCHAR 0x00d6` (строка 440).
pub const EM_POSFROMCHAR: u32 = 0x00d6;
/// C: `#define EM_CHARFROMPOS 0x00d7` (строка 441).
pub const EM_CHARFROMPOS: u32 = 0x00d7;
/// C: `#define EM_SETLIMITTEXT EM_LIMITTEXT` (строка 443).
pub const EM_SETLIMITTEXT: u32 = EM_LIMITTEXT;
/// C: `#define WB_LEFT 0` (строка 446).
pub const WB_LEFT: u32 = 0;
/// C: `#define WB_RIGHT 1` (строка 447).
pub const WB_RIGHT: u32 = 1;
/// C: `#define WB_ISDELIMITER 2` (строка 448).
pub const WB_ISDELIMITER: u32 = 2;
/// C: `#define EN_SETFOCUS 0x0100` (строка 451).
pub const EN_SETFOCUS: u32 = 0x0100;
/// C: `#define EN_KILLFOCUS 0x0200` (строка 452).
pub const EN_KILLFOCUS: u32 = 0x0200;
/// C: `#define EN_CHANGE 0x0300` (строка 453).
pub const EN_CHANGE: u32 = 0x0300;
/// C: `#define EN_UPDATE 0x0400` (строка 454).
pub const EN_UPDATE: u32 = 0x0400;
/// C: `#define EN_ERRSPACE 0x0500` (строка 455).
pub const EN_ERRSPACE: u32 = 0x0500;
/// C: `#define EN_MAXTEXT 0x0501` (строка 456).
pub const EN_MAXTEXT: u32 = 0x0501;
/// C: `#define EN_HSCROLL 0x0601` (строка 457).
pub const EN_HSCROLL: u32 = 0x0601;
/// C: `#define EN_VSCROLL 0x0602` (строка 458).
pub const EN_VSCROLL: u32 = 0x0602;
/// C: `#define EC_LEFTMARGIN 0x0001` (строка 461).
pub const EC_LEFTMARGIN: u32 = 0x0001;
/// C: `#define EC_RIGHTMARGIN 0x0002` (строка 462).
pub const EC_RIGHTMARGIN: u32 = 0x0002;
/// C: `#define EC_USEFONTINFO 0xffff` (строка 463).
pub const EC_USEFONTINFO: u32 = 0xffff;

// =====================================================================
// WM_* сообщения (ядро, не-клиентские, клавиатура, IME, таймер, скролл, меню) (строки оригинала ~471+)
// =====================================================================

/// C: `#define WM_NULL 0x0000` (строка 471).
pub const WM_NULL: u32 = 0x0000;
/// C: `#define WM_CREATE 0x0001` (строка 472).
pub const WM_CREATE: u32 = 0x0001;
/// C: `#define WM_DESTROY 0x0002` (строка 473).
pub const WM_DESTROY: u32 = 0x0002;
/// C: `#define WM_MOVE 0x0003` (строка 474).
pub const WM_MOVE: u32 = 0x0003;
/// C: `#define WM_SIZEWAIT 0x0004` (строка 475).
pub const WM_SIZEWAIT: u32 = 0x0004;
/// C: `#define WM_SIZE 0x0005` (строка 476).
pub const WM_SIZE: u32 = 0x0005;
/// C: `#define WM_ACTIVATE 0x0006` (строка 477).
pub const WM_ACTIVATE: u32 = 0x0006;
/// C: `#define WM_SETFOCUS 0x0007` (строка 478).
pub const WM_SETFOCUS: u32 = 0x0007;
/// C: `#define WM_KILLFOCUS 0x0008` (строка 479).
pub const WM_KILLFOCUS: u32 = 0x0008;
/// C: `#define WM_SETVISIBLE 0x0009` (строка 480).
pub const WM_SETVISIBLE: u32 = 0x0009;
/// C: `#define WM_ENABLE 0x000a` (строка 481).
pub const WM_ENABLE: u32 = 0x000a;
/// C: `#define WM_SETREDRAW 0x000b` (строка 482).
pub const WM_SETREDRAW: u32 = 0x000b;
/// C: `#define WM_SETTEXT 0x000c` (строка 483).
pub const WM_SETTEXT: u32 = 0x000c;
/// C: `#define WM_GETTEXT 0x000d` (строка 484).
pub const WM_GETTEXT: u32 = 0x000d;
/// C: `#define WM_GETTEXTLENGTH 0x000e` (строка 485).
pub const WM_GETTEXTLENGTH: u32 = 0x000e;
/// C: `#define WM_PAINT 0x000f` (строка 486).
pub const WM_PAINT: u32 = 0x000f;
/// C: `#define WM_CLOSE 0x0010` (строка 487).
pub const WM_CLOSE: u32 = 0x0010;
/// C: `#define WM_QUERYENDSESSION 0x0011` (строка 488).
pub const WM_QUERYENDSESSION: u32 = 0x0011;
/// C: `#define WM_QUIT 0x0012` (строка 489).
pub const WM_QUIT: u32 = 0x0012;
/// C: `#define WM_QUERYOPEN 0x0013` (строка 490).
pub const WM_QUERYOPEN: u32 = 0x0013;
/// C: `#define WM_ERASEBKGND 0x0014` (строка 491).
pub const WM_ERASEBKGND: u32 = 0x0014;
/// C: `#define WM_SYSCOLORCHANGE 0x0015` (строка 492).
pub const WM_SYSCOLORCHANGE: u32 = 0x0015;
/// C: `#define WM_ENDSESSION 0x0016` (строка 493).
pub const WM_ENDSESSION: u32 = 0x0016;
/// C: `#define WM_SYSTEMERROR 0x0017` (строка 494).
pub const WM_SYSTEMERROR: u32 = 0x0017;
/// C: `#define WM_SHOWWINDOW 0x0018` (строка 495).
pub const WM_SHOWWINDOW: u32 = 0x0018;
/// C: `#define WM_CTLCOLOR 0x0019` (строка 496).
pub const WM_CTLCOLOR: u32 = 0x0019;
/// C: `#define WM_WININICHANGE 0x001a` (строка 497).
pub const WM_WININICHANGE: u32 = 0x001a;
/// C: `#define WM_SETTINGCHANGE WM_WININICHANGE` (строка 498).
pub const WM_SETTINGCHANGE: u32 = WM_WININICHANGE;
/// C: `#define WM_DEVMODECHANGE 0x001b` (строка 499).
pub const WM_DEVMODECHANGE: u32 = 0x001b;
/// C: `#define WM_ACTIVATEAPP 0x001c` (строка 500).
pub const WM_ACTIVATEAPP: u32 = 0x001c;
/// C: `#define WM_FONTCHANGE 0x001d` (строка 501).
pub const WM_FONTCHANGE: u32 = 0x001d;
/// C: `#define WM_TIMECHANGE 0x001e` (строка 502).
pub const WM_TIMECHANGE: u32 = 0x001e;
/// C: `#define WM_CANCELMODE 0x001f` (строка 503).
pub const WM_CANCELMODE: u32 = 0x001f;
/// C: `#define WM_SETCURSOR 0x0020` (строка 504).
pub const WM_SETCURSOR: u32 = 0x0020;
/// C: `#define WM_MOUSEACTIVATE 0x0021` (строка 505).
pub const WM_MOUSEACTIVATE: u32 = 0x0021;
/// C: `#define WM_CHILDACTIVATE 0x0022` (строка 506).
pub const WM_CHILDACTIVATE: u32 = 0x0022;
/// C: `#define WM_QUEUESYNC 0x0023` (строка 507).
pub const WM_QUEUESYNC: u32 = 0x0023;
/// C: `#define WM_GETMINMAXINFO 0x0024` (строка 508).
pub const WM_GETMINMAXINFO: u32 = 0x0024;
/// C: `#define WM_PAINTICON 0x0026` (строка 510).
pub const WM_PAINTICON: u32 = 0x0026;
/// C: `#define WM_ICONERASEBKGND 0x0027` (строка 511).
pub const WM_ICONERASEBKGND: u32 = 0x0027;
/// C: `#define WM_NEXTDLGCTL 0x0028` (строка 512).
pub const WM_NEXTDLGCTL: u32 = 0x0028;
/// C: `#define WM_ALTTABACTIVE 0x0029` (строка 513).
pub const WM_ALTTABACTIVE: u32 = 0x0029;
/// C: `#define WM_SPOOLERSTATUS 0x002a` (строка 514).
pub const WM_SPOOLERSTATUS: u32 = 0x002a;
/// C: `#define WM_DRAWITEM 0x002b` (строка 515).
pub const WM_DRAWITEM: u32 = 0x002b;
/// C: `#define WM_MEASUREITEM 0x002c` (строка 516).
pub const WM_MEASUREITEM: u32 = 0x002c;
/// C: `#define WM_DELETEITEM 0x002d` (строка 517).
pub const WM_DELETEITEM: u32 = 0x002d;
/// C: `#define WM_VKEYTOITEM 0x002e` (строка 518).
pub const WM_VKEYTOITEM: u32 = 0x002e;
/// C: `#define WM_CHARTOITEM 0x002f` (строка 519).
pub const WM_CHARTOITEM: u32 = 0x002f;
/// C: `#define WM_SETFONT 0x0030` (строка 520).
pub const WM_SETFONT: u32 = 0x0030;
/// C: `#define WM_GETFONT 0x0031` (строка 521).
pub const WM_GETFONT: u32 = 0x0031;
/// C: `#define WM_SETHOTKEY 0x0032` (строка 522).
pub const WM_SETHOTKEY: u32 = 0x0032;
/// C: `#define WM_GETHOTKEY 0x0033` (строка 523).
pub const WM_GETHOTKEY: u32 = 0x0033;
/// C: `#define WM_FILESYSCHANGE 0x0034` (строка 524).
pub const WM_FILESYSCHANGE: u32 = 0x0034;
/// C: `#define WM_ISACTIVEICON 0x0035` (строка 525).
pub const WM_ISACTIVEICON: u32 = 0x0035;
/// C: `#define WM_QUERYPARKICON 0x0036` (строка 526).
pub const WM_QUERYPARKICON: u32 = 0x0036;
/// C: `#define WM_QUERYDRAGICON 0x0037` (строка 527).
pub const WM_QUERYDRAGICON: u32 = 0x0037;
/// C: `#define WM_QUERYSAVESTATE 0x0038` (строка 528).
pub const WM_QUERYSAVESTATE: u32 = 0x0038;
/// C: `#define WM_COMPAREITEM 0x0039` (строка 529).
pub const WM_COMPAREITEM: u32 = 0x0039;
/// C: `#define WM_TESTING 0x003a` (строка 530).
pub const WM_TESTING: u32 = 0x003a;
/// C: `#define WM_OTHERWINDOWCREATED 0x003c` (строка 532).
pub const WM_OTHERWINDOWCREATED: u32 = 0x003c;
/// C: `#define WM_OTHERWINDOWDESTROYED 0x003d` (строка 533).
pub const WM_OTHERWINDOWDESTROYED: u32 = 0x003d;
/// C: `#define WM_ACTIVATESHELLWINDOW 0x003e` (строка 534).
pub const WM_ACTIVATESHELLWINDOW: u32 = 0x003e;
/// C: `#define WM_COMPACTING 0x0041` (строка 536).
pub const WM_COMPACTING: u32 = 0x0041;
/// C: `#define WM_COMMNOTIFY 0x0044` (строка 538).
pub const WM_COMMNOTIFY: u32 = 0x0044;
/// C: `#define WM_WINDOWPOSCHANGING 0x0046` (строка 539).
pub const WM_WINDOWPOSCHANGING: u32 = 0x0046;
/// C: `#define WM_WINDOWPOSCHANGED 0x0047` (строка 540).
pub const WM_WINDOWPOSCHANGED: u32 = 0x0047;
/// C: `#define WM_POWER 0x0048` (строка 541).
pub const WM_POWER: u32 = 0x0048;
/// C: `#define WM_COPYDATA 0x004a` (строка 544).
pub const WM_COPYDATA: u32 = 0x004a;
/// C: `#define WM_CANCELJOURNAL 0x004b` (строка 545).
pub const WM_CANCELJOURNAL: u32 = 0x004b;
/// C: `#define WM_NOTIFY 0x004e` (строка 546).
pub const WM_NOTIFY: u32 = 0x004e;
/// C: `#define WM_HELP 0x0053` (строка 547).
pub const WM_HELP: u32 = 0x0053;
/// C: `#define WM_NOTIFYFORMAT 0x0055` (строка 548).
pub const WM_NOTIFYFORMAT: u32 = 0x0055;
/// C: `#define WM_CONTEXTMENU 0x007b` (строка 550).
pub const WM_CONTEXTMENU: u32 = 0x007b;
/// C: `#define WM_STYLECHANGING 0x007c` (строка 551).
pub const WM_STYLECHANGING: u32 = 0x007c;
/// C: `#define WM_STYLECHANGED 0x007d` (строка 552).
pub const WM_STYLECHANGED: u32 = 0x007d;
/// C: `#define WM_DISPLAYCHANGE 0x007e` (строка 553).
pub const WM_DISPLAYCHANGE: u32 = 0x007e;
/// C: `#define WM_GETICON 0x007f` (строка 554).
pub const WM_GETICON: u32 = 0x007f;
/// C: `#define WM_SETICON 0x0080` (строка 555).
pub const WM_SETICON: u32 = 0x0080;
/// C: `#define WM_NCCREATE 0x0081` (строка 558).
pub const WM_NCCREATE: u32 = 0x0081;
/// C: `#define WM_NCDESTROY 0x0082` (строка 559).
pub const WM_NCDESTROY: u32 = 0x0082;
/// C: `#define WM_NCCALCSIZE 0x0083` (строка 560).
pub const WM_NCCALCSIZE: u32 = 0x0083;
/// C: `#define WM_NCHITTEST 0x0084` (строка 561).
pub const WM_NCHITTEST: u32 = 0x0084;
/// C: `#define WM_NCPAINT 0x0085` (строка 562).
pub const WM_NCPAINT: u32 = 0x0085;
/// C: `#define WM_NCACTIVATE 0x0086` (строка 563).
pub const WM_NCACTIVATE: u32 = 0x0086;
/// C: `#define WM_GETDLGCODE 0x0087` (строка 565).
pub const WM_GETDLGCODE: u32 = 0x0087;
/// C: `#define WM_SYNCPAINT 0x0088` (строка 566).
pub const WM_SYNCPAINT: u32 = 0x0088;
/// C: `#define WM_SYNCTASK 0x0089` (строка 567).
pub const WM_SYNCTASK: u32 = 0x0089;
/// C: `#define WM_NCMOUSEMOVE 0x00a0` (строка 570).
pub const WM_NCMOUSEMOVE: u32 = 0x00a0;
/// C: `#define WM_NCLBUTTONDOWN 0x00a1` (строка 571).
pub const WM_NCLBUTTONDOWN: u32 = 0x00a1;
/// C: `#define WM_NCLBUTTONUP 0x00a2` (строка 572).
pub const WM_NCLBUTTONUP: u32 = 0x00a2;
/// C: `#define WM_NCLBUTTONDBLCLK 0x00a3` (строка 573).
pub const WM_NCLBUTTONDBLCLK: u32 = 0x00a3;
/// C: `#define WM_NCRBUTTONDOWN 0x00a4` (строка 574).
pub const WM_NCRBUTTONDOWN: u32 = 0x00a4;
/// C: `#define WM_NCRBUTTONUP 0x00a5` (строка 575).
pub const WM_NCRBUTTONUP: u32 = 0x00a5;
/// C: `#define WM_NCRBUTTONDBLCLK 0x00a6` (строка 576).
pub const WM_NCRBUTTONDBLCLK: u32 = 0x00a6;
/// C: `#define WM_NCMBUTTONDOWN 0x00a7` (строка 577).
pub const WM_NCMBUTTONDOWN: u32 = 0x00a7;
/// C: `#define WM_NCMBUTTONUP 0x00a8` (строка 578).
pub const WM_NCMBUTTONUP: u32 = 0x00a8;
/// C: `#define WM_NCMBUTTONDBLCLK 0x00a9` (строка 579).
pub const WM_NCMBUTTONDBLCLK: u32 = 0x00a9;
/// C: `#define WM_KEYDOWN 0x0100` (строка 582).
pub const WM_KEYDOWN: u32 = 0x0100;
/// C: `#define WM_KEYUP 0x0101` (строка 583).
pub const WM_KEYUP: u32 = 0x0101;
/// C: `#define WM_CHAR 0x0102` (строка 584).
pub const WM_CHAR: u32 = 0x0102;
/// C: `#define WM_DEADCHAR 0x0103` (строка 585).
pub const WM_DEADCHAR: u32 = 0x0103;
/// C: `#define WM_SYSKEYDOWN 0x0104` (строка 586).
pub const WM_SYSKEYDOWN: u32 = 0x0104;
/// C: `#define WM_SYSKEYUP 0x0105` (строка 587).
pub const WM_SYSKEYUP: u32 = 0x0105;
/// C: `#define WM_SYSCHAR 0x0106` (строка 588).
pub const WM_SYSCHAR: u32 = 0x0106;
/// C: `#define WM_SYSDEADCHAR 0x0107` (строка 589).
pub const WM_SYSDEADCHAR: u32 = 0x0107;
/// C: `#define WM_KEYFIRST WM_KEYDOWN` (строка 590).
pub const WM_KEYFIRST: u32 = WM_KEYDOWN;
/// C: `#define WM_KEYLAST 0x0108` (строка 591).
pub const WM_KEYLAST: u32 = 0x0108;
/// C: `#define WM_IME_STARTCOMPOSITION 0x010d` (строка 594).
pub const WM_IME_STARTCOMPOSITION: u32 = 0x010d;
/// C: `#define WM_IME_ENDCOMPOSITION 0x010e` (строка 595).
pub const WM_IME_ENDCOMPOSITION: u32 = 0x010e;
/// C: `#define WM_IME_COMPOSITION 0x010f` (строка 596).
pub const WM_IME_COMPOSITION: u32 = 0x010f;
/// C: `#define WM_IME_KEYLAST 0x010f` (строка 597).
pub const WM_IME_KEYLAST: u32 = 0x010f;
/// C: `#define WM_INITDIALOG 0x0110` (строка 599).
pub const WM_INITDIALOG: u32 = 0x0110;
/// C: `#define WM_COMMAND 0x0111` (строка 600).
pub const WM_COMMAND: u32 = 0x0111;
/// C: `#define WM_SYSCOMMAND 0x0112` (строка 601).
pub const WM_SYSCOMMAND: u32 = 0x0112;
/// C: `#define WM_TIMER 0x0113` (строка 602).
pub const WM_TIMER: u32 = 0x0113;
/// C: `#define WM_SYSTIMER 0x0118` (строка 603).
pub const WM_SYSTIMER: u32 = 0x0118;
/// C: `#define WM_HSCROLL 0x0114` (строка 606).
pub const WM_HSCROLL: u32 = 0x0114;
/// C: `#define WM_VSCROLL 0x0115` (строка 607).
pub const WM_VSCROLL: u32 = 0x0115;
/// C: `#define WM_INITMENU 0x0116` (строка 610).
pub const WM_INITMENU: u32 = 0x0116;
/// C: `#define WM_INITMENUPOPUP 0x0117` (строка 611).
pub const WM_INITMENUPOPUP: u32 = 0x0117;
/// C: `#define WM_MENUSELECT 0x011F` (строка 613).
pub const WM_MENUSELECT: u32 = 0x011F;
/// C: `#define WM_MENUCHAR 0x0120` (строка 614).
pub const WM_MENUCHAR: u32 = 0x0120;
/// C: `#define WM_ENTERIDLE 0x0121` (строка 615).
pub const WM_ENTERIDLE: u32 = 0x0121;
/// C: `#define WM_LBTRACKPOINT 0x0131` (строка 617).
pub const WM_LBTRACKPOINT: u32 = 0x0131;
/// C: `#define WM_CTLCOLORMSGBOX 0x0132` (строка 620).
pub const WM_CTLCOLORMSGBOX: u32 = 0x0132;
/// C: `#define WM_CTLCOLOREDIT 0x0133` (строка 621).
pub const WM_CTLCOLOREDIT: u32 = 0x0133;
/// C: `#define WM_CTLCOLORLISTBOX 0x0134` (строка 622).
pub const WM_CTLCOLORLISTBOX: u32 = 0x0134;
/// C: `#define WM_CTLCOLORBTN 0x0135` (строка 623).
pub const WM_CTLCOLORBTN: u32 = 0x0135;
/// C: `#define WM_CTLCOLORDLG 0x0136` (строка 624).
pub const WM_CTLCOLORDLG: u32 = 0x0136;
/// C: `#define WM_CTLCOLORSCROLLBAR 0x0137` (строка 625).
pub const WM_CTLCOLORSCROLLBAR: u32 = 0x0137;
/// C: `#define WM_CTLCOLORSTATIC 0x0138` (строка 626).
pub const WM_CTLCOLORSTATIC: u32 = 0x0138;

// =====================================================================
// WM_* мышь/MDI/D&D/IME-продолжение, буфер обмена, MFC-сообщения, DLGC_*, IDOK..IDHELP (строки оригинала ~629+)
// =====================================================================

/// C: `#define WM_MOUSEMOVE 0x0200` (строка 629).
pub const WM_MOUSEMOVE: u32 = 0x0200;
/// C: `#define WM_LBUTTONDOWN 0x0201` (строка 630).
pub const WM_LBUTTONDOWN: u32 = 0x0201;
/// C: `#define WM_LBUTTONUP 0x0202` (строка 631).
pub const WM_LBUTTONUP: u32 = 0x0202;
/// C: `#define WM_LBUTTONDBLCLK 0x0203` (строка 632).
pub const WM_LBUTTONDBLCLK: u32 = 0x0203;
/// C: `#define WM_RBUTTONDOWN 0x0204` (строка 633).
pub const WM_RBUTTONDOWN: u32 = 0x0204;
/// C: `#define WM_RBUTTONUP 0x0205` (строка 634).
pub const WM_RBUTTONUP: u32 = 0x0205;
/// C: `#define WM_RBUTTONDBLCLK 0x0206` (строка 635).
pub const WM_RBUTTONDBLCLK: u32 = 0x0206;
/// C: `#define WM_MBUTTONDOWN 0x0207` (строка 636).
pub const WM_MBUTTONDOWN: u32 = 0x0207;
/// C: `#define WM_MBUTTONUP 0x0208` (строка 637).
pub const WM_MBUTTONUP: u32 = 0x0208;
/// C: `#define WM_MBUTTONDBLCLK 0x0209` (строка 638).
pub const WM_MBUTTONDBLCLK: u32 = 0x0209;
/// C: `#define WM_MOUSEWHEEL 0x020A` (строка 639).
pub const WM_MOUSEWHEEL: u32 = 0x020A;
/// C: `#define WM_MOUSEFIRST WM_MOUSEMOVE` (строка 640).
pub const WM_MOUSEFIRST: u32 = WM_MOUSEMOVE;
/// C: `#define WM_MOUSELAST WM_MOUSEWHEEL` (строка 643).
pub const WM_MOUSELAST: u32 = WM_MOUSEWHEEL;
/// C: `#define WHEEL_DELTA 120` (строка 645).
pub const WHEEL_DELTA: u32 = 120;
/// C: `#define WHEEL_PAGESCROLL (UINT_MAX)` (строка 646).
pub const WHEEL_PAGESCROLL: UINT = UINT_MAX;
/// C: `#define WM_PARENTNOTIFY 0x0210` (строка 647).
pub const WM_PARENTNOTIFY: u32 = 0x0210;
/// C: `#define WM_ENTERMENULOOP 0x0211` (строка 648).
pub const WM_ENTERMENULOOP: u32 = 0x0211;
/// C: `#define WM_EXITMENULOOP 0x0212` (строка 649).
pub const WM_EXITMENULOOP: u32 = 0x0212;
/// C: `#define WM_NEXTMENU 0x0213` (строка 650).
pub const WM_NEXTMENU: u32 = 0x0213;
/// C: `#define WM_SIZING 0x0214` (строка 653).
pub const WM_SIZING: u32 = 0x0214;
/// C: `#define WM_CAPTURECHANGED 0x0215` (строка 654).
pub const WM_CAPTURECHANGED: u32 = 0x0215;
/// C: `#define WM_MOVING 0x0216` (строка 655).
pub const WM_MOVING: u32 = 0x0216;
/// C: `#define WM_MDICREATE 0x0220` (строка 658).
pub const WM_MDICREATE: u32 = 0x0220;
/// C: `#define WM_MDIDESTROY 0x0221` (строка 659).
pub const WM_MDIDESTROY: u32 = 0x0221;
/// C: `#define WM_MDIACTIVATE 0x0222` (строка 660).
pub const WM_MDIACTIVATE: u32 = 0x0222;
/// C: `#define WM_MDIRESTORE 0x0223` (строка 661).
pub const WM_MDIRESTORE: u32 = 0x0223;
/// C: `#define WM_MDINEXT 0x0224` (строка 662).
pub const WM_MDINEXT: u32 = 0x0224;
/// C: `#define WM_MDIMAXIMIZE 0x0225` (строка 663).
pub const WM_MDIMAXIMIZE: u32 = 0x0225;
/// C: `#define WM_MDITILE 0x0226` (строка 664).
pub const WM_MDITILE: u32 = 0x0226;
/// C: `#define WM_MDICASCADE 0x0227` (строка 665).
pub const WM_MDICASCADE: u32 = 0x0227;
/// C: `#define WM_MDIICONARRANGE 0x0228` (строка 666).
pub const WM_MDIICONARRANGE: u32 = 0x0228;
/// C: `#define WM_MDIGETACTIVE 0x0229` (строка 667).
pub const WM_MDIGETACTIVE: u32 = 0x0229;
/// C: `#define WM_MDIREFRESHMENU 0x0234` (строка 668).
pub const WM_MDIREFRESHMENU: u32 = 0x0234;
/// C: `#define WM_DROPOBJECT 0x022A` (строка 671).
pub const WM_DROPOBJECT: u32 = 0x022A;
/// C: `#define WM_QUERYDROPOBJECT 0x022B` (строка 672).
pub const WM_QUERYDROPOBJECT: u32 = 0x022B;
/// C: `#define WM_BEGINDRAG 0x022C` (строка 673).
pub const WM_BEGINDRAG: u32 = 0x022C;
/// C: `#define WM_DRAGLOOP 0x022D` (строка 674).
pub const WM_DRAGLOOP: u32 = 0x022D;
/// C: `#define WM_DRAGSELECT 0x022E` (строка 675).
pub const WM_DRAGSELECT: u32 = 0x022E;
/// C: `#define WM_DRAGMOVE 0x022F` (строка 676).
pub const WM_DRAGMOVE: u32 = 0x022F;
/// C: `#define WM_MDISETMENU 0x0230` (строка 677).
pub const WM_MDISETMENU: u32 = 0x0230;
/// C: `#define WM_ENTERSIZEMOVE 0x0231` (строка 679).
pub const WM_ENTERSIZEMOVE: u32 = 0x0231;
/// C: `#define WM_EXITSIZEMOVE 0x0232` (строка 680).
pub const WM_EXITSIZEMOVE: u32 = 0x0232;
/// C: `#define WM_DROPFILES 0x0233` (строка 681).
pub const WM_DROPFILES: u32 = 0x0233;
/// C: `#define WM_IME_SETCONTEXT 0x0281` (строка 685).
pub const WM_IME_SETCONTEXT: u32 = 0x0281;
/// C: `#define WM_IME_NOTIFY 0x0282` (строка 686).
pub const WM_IME_NOTIFY: u32 = 0x0282;
/// C: `#define WM_IME_CONTROL 0x0283` (строка 687).
pub const WM_IME_CONTROL: u32 = 0x0283;
/// C: `#define WM_IME_COMPOSITIONFULL 0x0284` (строка 688).
pub const WM_IME_COMPOSITIONFULL: u32 = 0x0284;
/// C: `#define WM_IME_SELECT 0x0285` (строка 689).
pub const WM_IME_SELECT: u32 = 0x0285;
/// C: `#define WM_IME_CHAR 0x0286` (строка 690).
pub const WM_IME_CHAR: u32 = 0x0286;
/// C: `#define WM_IME_REQUEST 0x0288` (строка 692).
pub const WM_IME_REQUEST: u32 = 0x0288;
/// C: `#define WM_IME_KEYDOWN 0x0290` (строка 695).
pub const WM_IME_KEYDOWN: u32 = 0x0290;
/// C: `#define WM_IME_KEYUP 0x0291` (строка 696).
pub const WM_IME_KEYUP: u32 = 0x0291;
/// C: `#define WM_CUT 0x0300` (строка 699).
pub const WM_CUT: u32 = 0x0300;
/// C: `#define WM_COPY 0x0301` (строка 700).
pub const WM_COPY: u32 = 0x0301;
/// C: `#define WM_PASTE 0x0302` (строка 701).
pub const WM_PASTE: u32 = 0x0302;
/// C: `#define WM_CLEAR 0x0303` (строка 702).
pub const WM_CLEAR: u32 = 0x0303;
/// C: `#define WM_UNDO 0x0304` (строка 703).
pub const WM_UNDO: u32 = 0x0304;
/// C: `#define WM_RENDERFORMAT 0x0305` (строка 706).
pub const WM_RENDERFORMAT: u32 = 0x0305;
/// C: `#define WM_RENDERALLFORMATS 0x0306` (строка 707).
pub const WM_RENDERALLFORMATS: u32 = 0x0306;
/// C: `#define WM_DESTROYCLIPBOARD 0x0307` (строка 708).
pub const WM_DESTROYCLIPBOARD: u32 = 0x0307;
/// C: `#define WM_DRAWCLIPBOARD 0x0308` (строка 711).
pub const WM_DRAWCLIPBOARD: u32 = 0x0308;
/// C: `#define WM_PAINTCLIPBOARD 0x0309` (строка 712).
pub const WM_PAINTCLIPBOARD: u32 = 0x0309;
/// C: `#define WM_VSCROLLCLIPBOARD 0x030A` (строка 713).
pub const WM_VSCROLLCLIPBOARD: u32 = 0x030A;
/// C: `#define WM_SIZECLIPBOARD 0x030B` (строка 714).
pub const WM_SIZECLIPBOARD: u32 = 0x030B;
/// C: `#define WM_ASKCBFORMATNAME 0x030C` (строка 715).
pub const WM_ASKCBFORMATNAME: u32 = 0x030C;
/// C: `#define WM_CHANGECBCHAIN 0x030D` (строка 716).
pub const WM_CHANGECBCHAIN: u32 = 0x030D;
/// C: `#define WM_HSCROLLCLIPBOARD 0x030E` (строка 717).
pub const WM_HSCROLLCLIPBOARD: u32 = 0x030E;
/// C: `#define WM_QUERYNEWPALETTE 0x030F` (строка 719).
pub const WM_QUERYNEWPALETTE: u32 = 0x030F;
/// C: `#define WM_PALETTEISCHANGING 0x0310` (строка 720).
pub const WM_PALETTEISCHANGING: u32 = 0x0310;
/// C: `#define WM_PALETTECHANGED 0x0311` (строка 721).
pub const WM_PALETTECHANGED: u32 = 0x0311;
/// C: `#define WM_HOTKEY 0x0312` (строка 722).
pub const WM_HOTKEY: u32 = 0x0312;
/// C: `#define WM_PRINT 0x0317` (строка 724).
pub const WM_PRINT: u32 = 0x0317;
/// C: `#define WM_PRINTCLIENT 0x0318` (строка 725).
pub const WM_PRINTCLIENT: u32 = 0x0318;
/// C: `#define WM_QUERYAFXWNDPROC 0x0360` (строка 730).
pub const WM_QUERYAFXWNDPROC: u32 = 0x0360;
/// C: `#define WM_SIZEPARENT 0x0361` (строка 731).
pub const WM_SIZEPARENT: u32 = 0x0361;
/// C: `#define WM_SETMESSAGESTRING 0x0362` (строка 732).
pub const WM_SETMESSAGESTRING: u32 = 0x0362;
/// C: `#define WM_IDLEUPDATECMDUI 0x0363` (строка 733).
pub const WM_IDLEUPDATECMDUI: u32 = 0x0363;
/// C: `#define WM_INITIALUPDATE 0x0364` (строка 734).
pub const WM_INITIALUPDATE: u32 = 0x0364;
/// C: `#define WM_COMMANDHELP 0x0365` (строка 735).
pub const WM_COMMANDHELP: u32 = 0x0365;
/// C: `#define WM_HELPHITTEST 0x0366` (строка 736).
pub const WM_HELPHITTEST: u32 = 0x0366;
/// C: `#define WM_EXITHELPMODE 0x0367` (строка 737).
pub const WM_EXITHELPMODE: u32 = 0x0367;
/// C: `#define WM_RECALCPARENT 0x0368` (строка 738).
pub const WM_RECALCPARENT: u32 = 0x0368;
/// C: `#define WM_SIZECHILD 0x0369` (строка 739).
pub const WM_SIZECHILD: u32 = 0x0369;
/// C: `#define WM_KICKIDLE 0x036A` (строка 740).
pub const WM_KICKIDLE: u32 = 0x036A;
/// C: `#define WM_QUERYCENTERWND 0x036B` (строка 741).
pub const WM_QUERYCENTERWND: u32 = 0x036B;
/// C: `#define WM_DISABLEMODAL 0x036C` (строка 742).
pub const WM_DISABLEMODAL: u32 = 0x036C;
/// C: `#define WM_FLOATSTATUS 0x036D` (строка 743).
pub const WM_FLOATSTATUS: u32 = 0x036D;
/// C: `#define WM_ACTIVATETOPLEVEL 0x036E` (строка 744).
pub const WM_ACTIVATETOPLEVEL: u32 = 0x036E;
/// C: `#define WM_QUERY3DCONTROLS 0x036F` (строка 745).
pub const WM_QUERY3DCONTROLS: u32 = 0x036F;
/// C: `#define WM_SOCKET_NOTIFY 0x0373` (строка 746).
pub const WM_SOCKET_NOTIFY: u32 = 0x0373;
/// C: `#define WM_SOCKET_DEAD 0x0374` (строка 747).
pub const WM_SOCKET_DEAD: u32 = 0x0374;
/// C: `#define WM_POPMESSAGESTRING 0x0375` (строка 748).
pub const WM_POPMESSAGESTRING: u32 = 0x0375;
/// C: `#define WM_OCC_LOADFROMSTREAM 0x0376` (строка 749).
pub const WM_OCC_LOADFROMSTREAM: u32 = 0x0376;
/// C: `#define WM_OCC_LOADFROMSTORAGE 0x0377` (строка 750).
pub const WM_OCC_LOADFROMSTORAGE: u32 = 0x0377;
/// C: `#define WM_OCC_INITNEW 0x0378` (строка 751).
pub const WM_OCC_INITNEW: u32 = 0x0378;
/// C: `#define WM_OCC_LOADFROMSTREAM_EX 0x037A` (строка 752).
pub const WM_OCC_LOADFROMSTREAM_EX: u32 = 0x037A;
/// C: `#define WM_OCC_LOADFROMSTORAGE_EX 0x037B` (строка 753).
pub const WM_OCC_LOADFROMSTORAGE_EX: u32 = 0x037B;
/// C: `#define WM_QUEUE_SENTINEL 0x0379` (строка 754).
pub const WM_QUEUE_SENTINEL: u32 = 0x0379;
/// C: `#define WM_PENWINFIRST 0x0380` (строка 756).
pub const WM_PENWINFIRST: u32 = 0x0380;
/// C: `#define WM_PENWINLAST 0x038F` (строка 757).
pub const WM_PENWINLAST: u32 = 0x038F;
/// C: `#define WM_COALESCE_FIRST 0x0390` (строка 762).
pub const WM_COALESCE_FIRST: u32 = 0x0390;
/// C: `#define WM_COALESCE_LAST 0x039F` (строка 763).
pub const WM_COALESCE_LAST: u32 = 0x039F;
/// C: `#define WM_APP 0x8000` (строка 765).
pub const WM_APP: u32 = 0x8000;
/// C: `#define DLGC_WANTARROWS 0x0001` (строка 768).
pub const DLGC_WANTARROWS: u32 = 0x0001;
/// C: `#define DLGC_WANTTAB 0x0002` (строка 769).
pub const DLGC_WANTTAB: u32 = 0x0002;
/// C: `#define DLGC_WANTALLKEYS 0x0004` (строка 770).
pub const DLGC_WANTALLKEYS: u32 = 0x0004;
/// C: `#define DLGC_WANTMESSAGE 0x0004` (строка 771).
pub const DLGC_WANTMESSAGE: u32 = 0x0004;
/// C: `#define DLGC_HASSETSEL 0x0008` (строка 772).
pub const DLGC_HASSETSEL: u32 = 0x0008;
/// C: `#define DLGC_DEFPUSHBUTTON 0x0010` (строка 773).
pub const DLGC_DEFPUSHBUTTON: u32 = 0x0010;
/// C: `#define DLGC_UNDEFPUSHBUTTON 0x0020` (строка 774).
pub const DLGC_UNDEFPUSHBUTTON: u32 = 0x0020;
/// C: `#define DLGC_RADIOBUTTON 0x0040` (строка 775).
pub const DLGC_RADIOBUTTON: u32 = 0x0040;
/// C: `#define DLGC_WANTCHARS 0x0080` (строка 776).
pub const DLGC_WANTCHARS: u32 = 0x0080;
/// C: `#define DLGC_STATIC 0x0100` (строка 777).
pub const DLGC_STATIC: u32 = 0x0100;
/// C: `#define DLGC_BUTTON 0x2000` (строка 778).
pub const DLGC_BUTTON: u32 = 0x2000;
/// C: `#define IDOK 1` (строка 781).
pub const IDOK: u32 = 1;
/// C: `#define IDCANCEL 2` (строка 782).
pub const IDCANCEL: u32 = 2;
/// C: `#define IDABORT 3` (строка 783).
pub const IDABORT: u32 = 3;
/// C: `#define IDRETRY 4` (строка 784).
pub const IDRETRY: u32 = 4;
/// C: `#define IDIGNORE 5` (строка 785).
pub const IDIGNORE: u32 = 5;
/// C: `#define IDYES 6` (строка 786).
pub const IDYES: u32 = 6;
/// C: `#define IDNO 7` (строка 787).
pub const IDNO: u32 = 7;
/// C: `#define IDCLOSE 8` (строка 788).
pub const IDCLOSE: u32 = 8;
/// C: `#define IDHELP 9` (строка 789).
pub const IDHELP: u32 = 9;

// =====================================================================
// классы окон: CREATESTRUCT*, PAINTSTRUCT, MDICREATESTRUCT* (строки оригинала ~793+)
// =====================================================================

/// C: `typedef struct `struct tagCREATESTRUCTA`, ... } CREATESTRUCTA` (строки 793–807).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CREATESTRUCTA {
    pub lpCreateParams: LPVOID,
    pub hInstance: HINSTANCE,
    pub hMenu: HMENU,
    pub hwndParent: HWND,
    pub cy: INT,
    pub cx: INT,
    pub y: INT,
    pub x: INT,
    pub style: LONG,
    pub lpszName: LPCSTR,
    pub lpszClass: LPCSTR,
    pub dwExStyle: DWORD,
}
/// C: `*LPCREATESTRUCTA`.
pub type LPCREATESTRUCTA = *mut CREATESTRUCTA;
/// C: `typedef struct ... } CREATESTRUCTW` (строки 809–823).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CREATESTRUCTW {
    pub lpCreateParams: LPVOID,
    pub hInstance: HINSTANCE,
    pub hMenu: HMENU,
    pub hwndParent: HWND,
    pub cy: INT,
    pub cx: INT,
    pub y: INT,
    pub x: INT,
    pub style: LONG,
    pub lpszName: LPCWSTR,
    pub lpszClass: LPCWSTR,
    pub dwExStyle: DWORD,
}
/// C: `*LPCREATESTRUCTW`.
pub type LPCREATESTRUCTW = *mut CREATESTRUCTW;
/// C: `DECL_WINELIB_TYPE_AW(CREATESTRUCT)` — generic-имя = A-вариант (см. шапку).
pub type CREATESTRUCT = CREATESTRUCTA;
/// C: `DECL_WINELIB_TYPE_AW(LPCREATESTRUCT)` — generic-имя = A-вариант (см. шапку).
pub type LPCREATESTRUCT = LPCREATESTRUCTA;
/// C: `typedef struct ... } PAINTSTRUCT` (строки 828–836).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PAINTSTRUCT {
    pub hdc: HDC,
    pub fErase: WIN_BOOL,
    pub rcPaint: RECT,
    pub fRestore: WIN_BOOL,
    pub fIncUpdate: WIN_BOOL,
    pub rgbReserved: [BYTE; 32],
}
/// C: `*PPAINTSTRUCT`.
pub type PPAINTSTRUCT = *mut PAINTSTRUCT;
/// C: `*LPPAINTSTRUCT`.
pub type LPPAINTSTRUCT = *mut PAINTSTRUCT;
/// C: `typedef struct ... } CLIENTCREATESTRUCT` (строки 838–842).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CLIENTCREATESTRUCT {
    pub hWindowMenu: HMENU,
    pub idFirstChild: UINT,
}
/// C: `*LPCLIENTCREATESTRUCT`.
pub type LPCLIENTCREATESTRUCT = *mut CLIENTCREATESTRUCT;
/// C: `typedef struct ... } MDICREATESTRUCTA` (строки 845–856).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MDICREATESTRUCTA {
    pub szClass: LPCSTR,
    pub szTitle: LPCSTR,
    pub hOwner: HINSTANCE,
    pub x: INT,
    pub y: INT,
    pub cx: INT,
    pub cy: INT,
    pub style: DWORD,
    pub lParam: LPARAM,
}
/// C: `*LPMDICREATESTRUCTA`.
pub type LPMDICREATESTRUCTA = *mut MDICREATESTRUCTA;
/// C: `typedef struct ... } MDICREATESTRUCTW` (строки 858–869).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MDICREATESTRUCTW {
    pub szClass: LPCWSTR,
    pub szTitle: LPCWSTR,
    pub hOwner: HINSTANCE,
    pub x: INT,
    pub y: INT,
    pub cx: INT,
    pub cy: INT,
    pub style: DWORD,
    pub lParam: LPARAM,
}
/// C: `*LPMDICREATESTRUCTW`.
pub type LPMDICREATESTRUCTW = *mut MDICREATESTRUCTW;
/// C: `DECL_WINELIB_TYPE_AW(MDICREATESTRUCT)` — generic-имя = A-вариант (см. шапку).
pub type MDICREATESTRUCT = MDICREATESTRUCTA;
/// C: `DECL_WINELIB_TYPE_AW(LPMDICREATESTRUCT)` — generic-имя = A-вариант (см. шапку).
pub type LPMDICREATESTRUCT = LPMDICREATESTRUCTA;

// =====================================================================
// GWL_*/GW_*, MINMAXINFO, RDW_*, WINDOWPOS, NCCALCSIZE_PARAMS (строки оригинала ~874+)
// =====================================================================

/// C: `#define MDITILE_VERTICAL 0x0000` (строка 874).
pub const MDITILE_VERTICAL: u32 = 0x0000;
/// C: `#define MDITILE_HORIZONTAL 0x0001` (строка 875).
pub const MDITILE_HORIZONTAL: u32 = 0x0001;
/// C: `#define MDITILE_SKIPDISABLED 0x0002` (строка 876).
pub const MDITILE_SKIPDISABLED: u32 = 0x0002;
/// C: `#define MDIS_ALLCHILDSTYLES 0x0001` (строка 878).
pub const MDIS_ALLCHILDSTYLES: u32 = 0x0001;
/// C: `typedef struct ... } STYLESTRUCT` (строки 880–883).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct STYLESTRUCT {
    pub styleOld: DWORD,
    pub styleNew: DWORD,
}
/// C: `*LPSTYLESTRUCT`.
pub type LPSTYLESTRUCT = *mut STYLESTRUCT;
/// C: `#define GWL_USERDATA (-21)` (строка 886).
pub const GWL_USERDATA: i32 = -21;
/// C: `#define GWL_EXSTYLE (-20)` (строка 887).
pub const GWL_EXSTYLE: i32 = -20;
/// C: `#define GWL_STYLE (-16)` (строка 888).
pub const GWL_STYLE: i32 = -16;
/// C: `#define GWW_ID (-12)` (строка 889).
pub const GWW_ID: i32 = -12;
/// C: `#define GWL_ID GWW_ID` (строка 890).
pub const GWL_ID: i32 = GWW_ID;
/// C: `#define GWW_HWNDPARENT (-8)` (строка 891).
pub const GWW_HWNDPARENT: i32 = -8;
/// C: `#define GWL_HWNDPARENT GWW_HWNDPARENT` (строка 892).
pub const GWL_HWNDPARENT: i32 = GWW_HWNDPARENT;
/// C: `#define GWW_HINSTANCE (-6)` (строка 893).
pub const GWW_HINSTANCE: i32 = -6;
/// C: `#define GWL_HINSTANCE GWW_HINSTANCE` (строка 894).
pub const GWL_HINSTANCE: i32 = GWW_HINSTANCE;
/// C: `#define GWL_WNDPROC (-4)` (строка 895).
pub const GWL_WNDPROC: i32 = -4;
/// C: `#define DWL_MSGRESULT 0` (строка 896).
pub const DWL_MSGRESULT: i32 = 0;
/// C: `#define DWL_DLGPROC 4` (строка 897).
pub const DWL_DLGPROC: i32 = 4;
/// C: `#define DWL_USER 8` (строка 898).
pub const DWL_USER: i32 = 8;
/// C: `#define GW_HWNDFIRST 0` (строка 901).
pub const GW_HWNDFIRST: i32 = 0;
/// C: `#define GW_HWNDLAST 1` (строка 902).
pub const GW_HWNDLAST: i32 = 1;
/// C: `#define GW_HWNDNEXT 2` (строка 903).
pub const GW_HWNDNEXT: i32 = 2;
/// C: `#define GW_HWNDPREV 3` (строка 904).
pub const GW_HWNDPREV: i32 = 3;
/// C: `#define GW_OWNER 4` (строка 905).
pub const GW_OWNER: i32 = 4;
/// C: `#define GW_CHILD 5` (строка 906).
pub const GW_CHILD: i32 = 5;
/// C: `typedef struct ... } MINMAXINFO` (строки 909–916).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MINMAXINFO {
    pub ptReserved: POINT,
    pub ptMaxSize: POINT,
    pub ptMaxPosition: POINT,
    pub ptMinTrackSize: POINT,
    pub ptMaxTrackSize: POINT,
}
/// C: `*PMINMAXINFO`.
pub type PMINMAXINFO = *mut MINMAXINFO;
/// C: `*LPMINMAXINFO`.
pub type LPMINMAXINFO = *mut MINMAXINFO;
/// C: `#define RDW_INVALIDATE 0x0001` (строка 920).
pub const RDW_INVALIDATE: u32 = 0x0001;
/// C: `#define RDW_INTERNALPAINT 0x0002` (строка 921).
pub const RDW_INTERNALPAINT: u32 = 0x0002;
/// C: `#define RDW_ERASE 0x0004` (строка 922).
pub const RDW_ERASE: u32 = 0x0004;
/// C: `#define RDW_VALIDATE 0x0008` (строка 923).
pub const RDW_VALIDATE: u32 = 0x0008;
/// C: `#define RDW_NOINTERNALPAINT 0x0010` (строка 924).
pub const RDW_NOINTERNALPAINT: u32 = 0x0010;
/// C: `#define RDW_NOERASE 0x0020` (строка 925).
pub const RDW_NOERASE: u32 = 0x0020;
/// C: `#define RDW_NOCHILDREN 0x0040` (строка 926).
pub const RDW_NOCHILDREN: u32 = 0x0040;
/// C: `#define RDW_ALLCHILDREN 0x0080` (строка 927).
pub const RDW_ALLCHILDREN: u32 = 0x0080;
/// C: `#define RDW_UPDATENOW 0x0100` (строка 928).
pub const RDW_UPDATENOW: u32 = 0x0100;
/// C: `#define RDW_ERASENOW 0x0200` (строка 929).
pub const RDW_ERASENOW: u32 = 0x0200;
/// C: `#define RDW_FRAME 0x0400` (строка 930).
pub const RDW_FRAME: u32 = 0x0400;
/// C: `#define RDW_NOFRAME 0x0800` (строка 931).
pub const RDW_NOFRAME: u32 = 0x0800;
/// C: `#define DBGFILL_ALLOC 0xfd` (строка 934).
pub const DBGFILL_ALLOC: u32 = 0xfd;
/// C: `#define DBGFILL_FREE 0xfb` (строка 935).
pub const DBGFILL_FREE: u32 = 0xfb;
/// C: `#define DBGFILL_BUFFER 0xf9` (строка 936).
pub const DBGFILL_BUFFER: u32 = 0xf9;
/// C: `#define DBGFILL_STACK 0xf7` (строка 937).
pub const DBGFILL_STACK: u32 = 0xf7;
/// C: `typedef struct `struct tagWINDOWPOS`, ... } WINDOWPOS` (строки 940–949).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WINDOWPOS {
    pub hwnd: HWND,
    pub hwndInsertAfter: HWND,
    pub x: INT,
    pub y: INT,
    pub cx: INT,
    pub cy: INT,
    pub flags: UINT,
}
/// C: `*PWINDOWPOS`.
pub type PWINDOWPOS = *mut WINDOWPOS;
/// C: `*LPWINDOWPOS`.
pub type LPWINDOWPOS = *mut WINDOWPOS;
/// C: `#define MA_ACTIVATE 1` (строка 953).
pub const MA_ACTIVATE: u32 = 1;
/// C: `#define MA_ACTIVATEANDEAT 2` (строка 954).
pub const MA_ACTIVATEANDEAT: u32 = 2;
/// C: `#define MA_NOACTIVATE 3` (строка 955).
pub const MA_NOACTIVATE: u32 = 3;
/// C: `#define MA_NOACTIVATEANDEAT 4` (строка 956).
pub const MA_NOACTIVATEANDEAT: u32 = 4;
/// C: `#define WA_INACTIVE 0` (строка 959).
pub const WA_INACTIVE: u32 = 0;
/// C: `#define WA_ACTIVE 1` (строка 960).
pub const WA_ACTIVE: u32 = 1;
/// C: `#define WA_CLICKACTIVE 2` (строка 961).
pub const WA_CLICKACTIVE: u32 = 2;
/// C: `#define ICON_SMALL 0` (строка 964).
pub const ICON_SMALL: u32 = 0;
/// C: `#define ICON_BIG 1` (строка 965).
pub const ICON_BIG: u32 = 1;
/// C: `typedef struct ... } NCCALCSIZE_PARAMS` (строки 968–972).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NCCALCSIZE_PARAMS {
    pub rgrc: [RECT; 3],
    pub lppos: *mut WINDOWPOS,
}
/// C: `*LPNCCALCSIZE_PARAMS`.
pub type LPNCCALCSIZE_PARAMS = *mut NCCALCSIZE_PARAMS;
/// C: `#define WVR_ALIGNTOP 0x0010` (строка 976).
pub const WVR_ALIGNTOP: u32 = 0x0010;
/// C: `#define WVR_ALIGNLEFT 0x0020` (строка 977).
pub const WVR_ALIGNLEFT: u32 = 0x0020;
/// C: `#define WVR_ALIGNBOTTOM 0x0040` (строка 978).
pub const WVR_ALIGNBOTTOM: u32 = 0x0040;
/// C: `#define WVR_ALIGNRIGHT 0x0080` (строка 979).
pub const WVR_ALIGNRIGHT: u32 = 0x0080;
/// C: `#define WVR_HREDRAW 0x0100` (строка 980).
pub const WVR_HREDRAW: u32 = 0x0100;
/// C: `#define WVR_VREDRAW 0x0200` (строка 981).
pub const WVR_VREDRAW: u32 = 0x0200;
/// C: `#define WVR_REDRAW (WVR_HREDRAW | WVR_VREDRAW)` (строка 982).
pub const WVR_REDRAW: u32 = (WVR_HREDRAW | WVR_VREDRAW);
/// C: `#define WVR_VALIDRECTS 0x0400` (строка 983).
pub const WVR_VALIDRECTS: u32 = 0x0400;

// =====================================================================
// HT*, SC_*, CS_*, PRF_*, GCL_*/GCW_*, хуки WH_*, WNDCLASS*, COPYDATASTRUCT, WINHELP/HELP_* (строки оригинала ~986+)
// =====================================================================

/// C: `#define HTERROR (-2)` (строка 986).
pub const HTERROR: i32 = -2;
/// C: `#define HTTRANSPARENT (-1)` (строка 987).
pub const HTTRANSPARENT: i32 = -1;
/// C: `#define HTNOWHERE 0` (строка 988).
pub const HTNOWHERE: i32 = 0;
/// C: `#define HTCLIENT 1` (строка 989).
pub const HTCLIENT: i32 = 1;
/// C: `#define HTCAPTION 2` (строка 990).
pub const HTCAPTION: i32 = 2;
/// C: `#define HTSYSMENU 3` (строка 991).
pub const HTSYSMENU: i32 = 3;
/// C: `#define HTSIZE 4` (строка 992).
pub const HTSIZE: i32 = 4;
/// C: `#define HTMENU 5` (строка 993).
pub const HTMENU: i32 = 5;
/// C: `#define HTHSCROLL 6` (строка 994).
pub const HTHSCROLL: i32 = 6;
/// C: `#define HTVSCROLL 7` (строка 995).
pub const HTVSCROLL: i32 = 7;
/// C: `#define HTMINBUTTON 8` (строка 996).
pub const HTMINBUTTON: i32 = 8;
/// C: `#define HTMAXBUTTON 9` (строка 997).
pub const HTMAXBUTTON: i32 = 9;
/// C: `#define HTLEFT 10` (строка 998).
pub const HTLEFT: i32 = 10;
/// C: `#define HTRIGHT 11` (строка 999).
pub const HTRIGHT: i32 = 11;
/// C: `#define HTTOP 12` (строка 1000).
pub const HTTOP: i32 = 12;
/// C: `#define HTTOPLEFT 13` (строка 1001).
pub const HTTOPLEFT: i32 = 13;
/// C: `#define HTTOPRIGHT 14` (строка 1002).
pub const HTTOPRIGHT: i32 = 14;
/// C: `#define HTBOTTOM 15` (строка 1003).
pub const HTBOTTOM: i32 = 15;
/// C: `#define HTBOTTOMLEFT 16` (строка 1004).
pub const HTBOTTOMLEFT: i32 = 16;
/// C: `#define HTBOTTOMRIGHT 17` (строка 1005).
pub const HTBOTTOMRIGHT: i32 = 17;
/// C: `#define HTBORDER 18` (строка 1006).
pub const HTBORDER: i32 = 18;
/// C: `#define HTGROWBOX HTSIZE` (строка 1007).
pub const HTGROWBOX: i32 = HTSIZE;
/// C: `#define HTREDUCE HTMINBUTTON` (строка 1008).
pub const HTREDUCE: i32 = HTMINBUTTON;
/// C: `#define HTZOOM HTMAXBUTTON` (строка 1009).
pub const HTZOOM: i32 = HTMAXBUTTON;
/// C: `#define HTOBJECT 19` (строка 1010).
pub const HTOBJECT: i32 = 19;
/// C: `#define HTCLOSE 20` (строка 1011).
pub const HTCLOSE: i32 = 20;
/// C: `#define HTHELP 21` (строка 1012).
pub const HTHELP: i32 = 21;
/// C: `#define HTSIZEFIRST HTLEFT` (строка 1013).
pub const HTSIZEFIRST: i32 = HTLEFT;
/// C: `#define HTSIZELAST HTBOTTOMRIGHT` (строка 1014).
pub const HTSIZELAST: i32 = HTBOTTOMRIGHT;
/// C: `#define SC_SIZE 0xf000` (строка 1020).
pub const SC_SIZE: u32 = 0xf000;
/// C: `#define SC_MOVE 0xf010` (строка 1021).
pub const SC_MOVE: u32 = 0xf010;
/// C: `#define SC_MINIMIZE 0xf020` (строка 1022).
pub const SC_MINIMIZE: u32 = 0xf020;
/// C: `#define SC_MAXIMIZE 0xf030` (строка 1023).
pub const SC_MAXIMIZE: u32 = 0xf030;
/// C: `#define SC_NEXTWINDOW 0xf040` (строка 1024).
pub const SC_NEXTWINDOW: u32 = 0xf040;
/// C: `#define SC_PREVWINDOW 0xf050` (строка 1025).
pub const SC_PREVWINDOW: u32 = 0xf050;
/// C: `#define SC_CLOSE 0xf060` (строка 1026).
pub const SC_CLOSE: u32 = 0xf060;
/// C: `#define SC_VSCROLL 0xf070` (строка 1027).
pub const SC_VSCROLL: u32 = 0xf070;
/// C: `#define SC_HSCROLL 0xf080` (строка 1028).
pub const SC_HSCROLL: u32 = 0xf080;
/// C: `#define SC_MOUSEMENU 0xf090` (строка 1029).
pub const SC_MOUSEMENU: u32 = 0xf090;
/// C: `#define SC_KEYMENU 0xf100` (строка 1030).
pub const SC_KEYMENU: u32 = 0xf100;
/// C: `#define SC_ARRANGE 0xf110` (строка 1031).
pub const SC_ARRANGE: u32 = 0xf110;
/// C: `#define SC_RESTORE 0xf120` (строка 1032).
pub const SC_RESTORE: u32 = 0xf120;
/// C: `#define SC_TASKLIST 0xf130` (строка 1033).
pub const SC_TASKLIST: u32 = 0xf130;
/// C: `#define SC_SCREENSAVE 0xf140` (строка 1034).
pub const SC_SCREENSAVE: u32 = 0xf140;
/// C: `#define SC_HOTKEY 0xf150` (строка 1035).
pub const SC_HOTKEY: u32 = 0xf150;
/// C: `#define CS_VREDRAW 0x0001` (строка 1037).
pub const CS_VREDRAW: u32 = 0x0001;
/// C: `#define CS_HREDRAW 0x0002` (строка 1038).
pub const CS_HREDRAW: u32 = 0x0002;
/// C: `#define CS_KEYCVTWINDOW 0x0004` (строка 1039).
pub const CS_KEYCVTWINDOW: u32 = 0x0004;
/// C: `#define CS_DBLCLKS 0x0008` (строка 1040).
pub const CS_DBLCLKS: u32 = 0x0008;
/// C: `#define CS_OWNDC 0x0020` (строка 1041).
pub const CS_OWNDC: u32 = 0x0020;
/// C: `#define CS_CLASSDC 0x0040` (строка 1042).
pub const CS_CLASSDC: u32 = 0x0040;
/// C: `#define CS_PARENTDC 0x0080` (строка 1043).
pub const CS_PARENTDC: u32 = 0x0080;
/// C: `#define CS_NOKEYCVT 0x0100` (строка 1044).
pub const CS_NOKEYCVT: u32 = 0x0100;
/// C: `#define CS_NOCLOSE 0x0200` (строка 1045).
pub const CS_NOCLOSE: u32 = 0x0200;
/// C: `#define CS_SAVEBITS 0x0800` (строка 1046).
pub const CS_SAVEBITS: u32 = 0x0800;
/// C: `#define CS_BYTEALIGNCLIENT 0x1000` (строка 1047).
pub const CS_BYTEALIGNCLIENT: u32 = 0x1000;
/// C: `#define CS_BYTEALIGNWINDOW 0x2000` (строка 1048).
pub const CS_BYTEALIGNWINDOW: u32 = 0x2000;
/// C: `#define CS_GLOBALCLASS 0x4000` (строка 1049).
pub const CS_GLOBALCLASS: u32 = 0x4000;
/// C: `#define CS_IME 0x00010000` (строка 1050).
pub const CS_IME: u32 = 0x00010000;
/// C: `#define PRF_CHECKVISIBLE 0x00000001` (строка 1052).
pub const PRF_CHECKVISIBLE: u32 = 0x00000001;
/// C: `#define PRF_NONCLIENT 0x00000002` (строка 1053).
pub const PRF_NONCLIENT: u32 = 0x00000002;
/// C: `#define PRF_CLIENT 0x00000004` (строка 1054).
pub const PRF_CLIENT: u32 = 0x00000004;
/// C: `#define PRF_ERASEBKGND 0x00000008` (строка 1055).
pub const PRF_ERASEBKGND: u32 = 0x00000008;
/// C: `#define PRF_CHILDREN 0x00000010` (строка 1056).
pub const PRF_CHILDREN: u32 = 0x00000010;
/// C: `#define PRF_OWNED 0x00000020` (строка 1057).
pub const PRF_OWNED: u32 = 0x00000020;
/// C: `#define GCL_MENUNAME (-8)` (строка 1060).
pub const GCL_MENUNAME: i32 = -8;
/// C: `#define GCW_HBRBACKGROUND (-10)` (строка 1061).
pub const GCW_HBRBACKGROUND: i32 = -10;
/// C: `#define GCL_HBRBACKGROUND GCW_HBRBACKGROUND` (строка 1062).
pub const GCL_HBRBACKGROUND: i32 = GCW_HBRBACKGROUND;
/// C: `#define GCW_HCURSOR (-12)` (строка 1063).
pub const GCW_HCURSOR: i32 = -12;
/// C: `#define GCL_HCURSOR GCW_HCURSOR` (строка 1064).
pub const GCL_HCURSOR: i32 = GCW_HCURSOR;
/// C: `#define GCW_HICON (-14)` (строка 1065).
pub const GCW_HICON: i32 = -14;
/// C: `#define GCL_HICON GCW_HICON` (строка 1066).
pub const GCL_HICON: i32 = GCW_HICON;
/// C: `#define GCW_HMODULE (-16)` (строка 1067).
pub const GCW_HMODULE: i32 = -16;
/// C: `#define GCL_HMODULE GCW_HMODULE` (строка 1068).
pub const GCL_HMODULE: i32 = GCW_HMODULE;
/// C: `#define GCW_CBWNDEXTRA (-18)` (строка 1069).
pub const GCW_CBWNDEXTRA: i32 = -18;
/// C: `#define GCL_CBWNDEXTRA GCW_CBWNDEXTRA` (строка 1070).
pub const GCL_CBWNDEXTRA: i32 = GCW_CBWNDEXTRA;
/// C: `#define GCW_CBCLSEXTRA (-20)` (строка 1071).
pub const GCW_CBCLSEXTRA: i32 = -20;
/// C: `#define GCL_CBCLSEXTRA GCW_CBCLSEXTRA` (строка 1072).
pub const GCL_CBCLSEXTRA: i32 = GCW_CBCLSEXTRA;
/// C: `#define GCL_WNDPROC (-24)` (строка 1073).
pub const GCL_WNDPROC: i32 = -24;
/// C: `#define GCW_STYLE (-26)` (строка 1074).
pub const GCW_STYLE: i32 = -26;
/// C: `#define GCL_STYLE GCW_STYLE` (строка 1075).
pub const GCL_STYLE: i32 = GCW_STYLE;
/// C: `#define GCW_ATOM (-32)` (строка 1076).
pub const GCW_ATOM: i32 = -32;
/// C: `#define GCW_HICONSM (-34)` (строка 1077).
pub const GCW_HICONSM: i32 = -34;
/// C: `#define GCL_HICONSM GCW_HICONSM` (строка 1078).
pub const GCL_HICONSM: i32 = GCW_HICONSM;
/// C: `#define WH_MIN (-1)` (строка 1084).
pub const WH_MIN: i32 = -1;
/// C: `#define WH_MSGFILTER (-1)` (строка 1085).
pub const WH_MSGFILTER: i32 = -1;
/// C: `#define WH_JOURNALRECORD 0` (строка 1086).
pub const WH_JOURNALRECORD: i32 = 0;
/// C: `#define WH_JOURNALPLAYBACK 1` (строка 1087).
pub const WH_JOURNALPLAYBACK: i32 = 1;
/// C: `#define WH_KEYBOARD 2` (строка 1088).
pub const WH_KEYBOARD: i32 = 2;
/// C: `#define WH_GETMESSAGE 3` (строка 1089).
pub const WH_GETMESSAGE: i32 = 3;
/// C: `#define WH_CALLWNDPROC 4` (строка 1090).
pub const WH_CALLWNDPROC: i32 = 4;
/// C: `#define WH_CBT 5` (строка 1091).
pub const WH_CBT: i32 = 5;
/// C: `#define WH_SYSMSGFILTER 6` (строка 1092).
pub const WH_SYSMSGFILTER: i32 = 6;
/// C: `#define WH_MOUSE 7` (строка 1093).
pub const WH_MOUSE: i32 = 7;
/// C: `#define WH_HARDWARE 8` (строка 1094).
pub const WH_HARDWARE: i32 = 8;
/// C: `#define WH_DEBUG 9` (строка 1095).
pub const WH_DEBUG: i32 = 9;
/// C: `#define WH_SHELL 10` (строка 1096).
pub const WH_SHELL: i32 = 10;
/// C: `#define WH_FOREGROUNDIDLE 11` (строка 1097).
pub const WH_FOREGROUNDIDLE: i32 = 11;
/// C: `#define WH_CALLWNDPROCRET 12` (строка 1098).
pub const WH_CALLWNDPROCRET: i32 = 12;
/// C: `#define WH_MAX 12` (строка 1099).
pub const WH_MAX: i32 = 12;
/// C: `#define WH_MINHOOK WH_MIN` (строка 1101).
pub const WH_MINHOOK: i32 = WH_MIN;
/// C: `#define WH_MAXHOOK WH_MAX` (строка 1102).
pub const WH_MAXHOOK: i32 = WH_MAX;
/// C: `#define WH_NB_HOOKS (WH_MAXHOOK-WH_MINHOOK+1)` (строка 1103).
pub const WH_NB_HOOKS: i32 = (WH_MAXHOOK-WH_MINHOOK+1);
/// C: `#define HC_ACTION 0` (строка 1106).
pub const HC_ACTION: u32 = 0;
/// C: `#define HC_GETNEXT 1` (строка 1107).
pub const HC_GETNEXT: u32 = 1;
/// C: `#define HC_SKIP 2` (строка 1108).
pub const HC_SKIP: u32 = 2;
/// C: `#define HC_NOREMOVE 3` (строка 1109).
pub const HC_NOREMOVE: u32 = 3;
/// C: `#define HC_NOREM HC_NOREMOVE` (строка 1110).
pub const HC_NOREM: u32 = HC_NOREMOVE;
/// C: `#define HC_SYSMODALON 4` (строка 1111).
pub const HC_SYSMODALON: u32 = 4;
/// C: `#define HC_SYSMODALOFF 5` (строка 1112).
pub const HC_SYSMODALOFF: u32 = 5;
/// C: `#define MSGF_DIALOGBOX 0` (строка 1115).
pub const MSGF_DIALOGBOX: u32 = 0;
/// C: `#define MSGF_MESSAGEBOX 1` (строка 1116).
pub const MSGF_MESSAGEBOX: u32 = 1;
/// C: `#define MSGF_MENU 2` (строка 1117).
pub const MSGF_MENU: u32 = 2;
/// C: `#define MSGF_MOVE 3` (строка 1118).
pub const MSGF_MOVE: u32 = 3;
/// C: `#define MSGF_SIZE 4` (строка 1119).
pub const MSGF_SIZE: u32 = 4;
/// C: `#define MSGF_SCROLLBAR 5` (строка 1120).
pub const MSGF_SCROLLBAR: u32 = 5;
/// C: `#define MSGF_NEXTWINDOW 6` (строка 1121).
pub const MSGF_NEXTWINDOW: u32 = 6;
/// C: `#define MSGF_MAINLOOP 8` (строка 1122).
pub const MSGF_MAINLOOP: u32 = 8;
/// C: `#define MSGF_USER 4096` (строка 1123).
pub const MSGF_USER: u32 = 4096;
/// C: `typedef struct ... } WNDCLASSA` (строки 1125–1137).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WNDCLASSA {
    pub style: UINT,
    pub lpfnWndProc: WNDPROC,
    pub cbClsExtra: INT,
    pub cbWndExtra: INT,
    pub hInstance: HINSTANCE,
    pub hIcon: HICON,
    pub hCursor: HCURSOR,
    pub hbrBackground: HBRUSH,
    pub lpszMenuName: LPCSTR,
    pub lpszClassName: LPCSTR,
}
/// C: `*LPWNDCLASSA`.
pub type LPWNDCLASSA = *mut WNDCLASSA;
/// C: `typedef struct ... } WNDCLASSW` (строки 1139–1151).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WNDCLASSW {
    pub style: UINT,
    pub lpfnWndProc: WNDPROC,
    pub cbClsExtra: INT,
    pub cbWndExtra: INT,
    pub hInstance: HINSTANCE,
    pub hIcon: HICON,
    pub hCursor: HCURSOR,
    pub hbrBackground: HBRUSH,
    pub lpszMenuName: LPCWSTR,
    pub lpszClassName: LPCWSTR,
}
/// C: `*LPWNDCLASSW`.
pub type LPWNDCLASSW = *mut WNDCLASSW;
/// C: `DECL_WINELIB_TYPE_AW(WNDCLASS)` — generic-имя = A-вариант (см. шапку).
pub type WNDCLASS = WNDCLASSA;
/// C: `DECL_WINELIB_TYPE_AW(LPWNDCLASS)` — generic-имя = A-вариант (см. шапку).
pub type LPWNDCLASS = LPWNDCLASSA;
/// C: `typedef struct ... } COPYDATASTRUCT` (строки 1156–1160).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct COPYDATASTRUCT {
    pub dwData: DWORD,
    pub cbData: DWORD,
    pub lpData: LPVOID,
}
/// C: `*PCOPYDATASTRUCT`.
pub type PCOPYDATASTRUCT = *mut COPYDATASTRUCT;
/// C: `*LPCOPYDATASTRUCT`.
pub type LPCOPYDATASTRUCT = *mut COPYDATASTRUCT;
/// C: `typedef struct ... } MDINEXTMENU` (строки 1162–1166).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MDINEXTMENU {
    pub hmenuIn: HMENU,
    pub hmenuNext: HMENU,
    pub hwndNext: HWND,
}
/// C: `*PMDINEXTMENU`.
pub type PMDINEXTMENU = *mut MDINEXTMENU;
/// C: `*LPMDINEXTMENU`.
pub type LPMDINEXTMENU = *mut MDINEXTMENU;
/// C: `typedef struct ... } WINHELP` (строки 1169–1176).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WINHELP {
    pub size: WORD,
    pub command: WORD,
    pub data: LONG,
    pub reserved: LONG,
    pub ofsFilename: WORD,
    pub ofsData: WORD,
}
/// C: `*LPWINHELP`.
pub type LPWINHELP = *mut WINHELP;
/// C: `typedef struct ... } MULTIKEYHELP` (строки 1178–1183).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MULTIKEYHELP {
    pub mkSize: UINT16,
    pub mkKeyList: BYTE,
    pub szKeyphrase: [BYTE; 1],
}
/// C: `*LPMULTIKEYHELP`.
pub type LPMULTIKEYHELP = *mut MULTIKEYHELP;
/// C: `typedef struct ... } HELPWININFO` (строки 1185–1193).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HELPWININFO {
    pub wStructSize: WORD,
    pub x: WORD,
    pub y: WORD,
    pub dx: WORD,
    pub dy: WORD,
    pub wMax: WORD,
    pub rgchMember: [CHAR; 2],
}
/// C: `*LPHELPWININFO`.
pub type LPHELPWININFO = *mut HELPWININFO;
/// C: `#define HELP_CONTEXT 0x0001` (строка 1195).
pub const HELP_CONTEXT: u32 = 0x0001;
/// C: `#define HELP_QUIT 0x0002` (строка 1196).
pub const HELP_QUIT: u32 = 0x0002;
/// C: `#define HELP_INDEX 0x0003` (строка 1197).
pub const HELP_INDEX: u32 = 0x0003;
/// C: `#define HELP_CONTENTS 0x0003` (строка 1198).
pub const HELP_CONTENTS: u32 = 0x0003;
/// C: `#define HELP_HELPONHELP 0x0004` (строка 1199).
pub const HELP_HELPONHELP: u32 = 0x0004;
/// C: `#define HELP_SETINDEX 0x0005` (строка 1200).
pub const HELP_SETINDEX: u32 = 0x0005;
/// C: `#define HELP_SETCONTENTS 0x0005` (строка 1201).
pub const HELP_SETCONTENTS: u32 = 0x0005;
/// C: `#define HELP_CONTEXTPOPUP 0x0008` (строка 1202).
pub const HELP_CONTEXTPOPUP: u32 = 0x0008;
/// C: `#define HELP_FORCEFILE 0x0009` (строка 1203).
pub const HELP_FORCEFILE: u32 = 0x0009;
/// C: `#define HELP_KEY 0x0101` (строка 1204).
pub const HELP_KEY: u32 = 0x0101;
/// C: `#define HELP_COMMAND 0x0102` (строка 1205).
pub const HELP_COMMAND: u32 = 0x0102;
/// C: `#define HELP_PARTIALKEY 0x0105` (строка 1206).
pub const HELP_PARTIALKEY: u32 = 0x0105;
/// C: `#define HELP_MULTIKEY 0x0201` (строка 1207).
pub const HELP_MULTIKEY: u32 = 0x0201;
/// C: `#define HELP_SETWINPOS 0x0203` (строка 1208).
pub const HELP_SETWINPOS: u32 = 0x0203;
/// C: `#define HELP_CONTEXTMENU 0x000a` (строка 1209).
pub const HELP_CONTEXTMENU: u32 = 0x000a;
/// C: `#define HELP_FINDER 0x000b` (строка 1210).
pub const HELP_FINDER: u32 = 0x000b;
/// C: `#define HELP_WM_HELP 0x000c` (строка 1211).
pub const HELP_WM_HELP: u32 = 0x000c;
/// C: `#define HELP_SETPOPUP_POS 0x000d` (строка 1212).
pub const HELP_SETPOPUP_POS: u32 = 0x000d;
/// C: `#define HELP_TCARD 0x8000` (строка 1214).
pub const HELP_TCARD: u32 = 0x8000;
/// C: `#define HELP_TCARD_DATA 0x0010` (строка 1215).
pub const HELP_TCARD_DATA: u32 = 0x0010;
/// C: `#define HELP_TCARD_OTHER_CALLER 0x0011` (строка 1216).
pub const HELP_TCARD_OTHER_CALLER: u32 = 0x0011;

// =====================================================================
// DISP_CHANGE_*/CDS_*, FORMAT_MESSAGE_*, WNDCLASSEX*, MSG, ICONINFO, ACCEL, TPM_* (строки оригинала ~1221+)
// =====================================================================

/// C: `#define DISP_CHANGE_SUCCESSFUL 0` (строка 1221).
pub const DISP_CHANGE_SUCCESSFUL: i32 = 0;
/// C: `#define DISP_CHANGE_RESTART 1` (строка 1222).
pub const DISP_CHANGE_RESTART: i32 = 1;
/// C: `#define DISP_CHANGE_FAILED (-1)` (строка 1223).
pub const DISP_CHANGE_FAILED: i32 = -1;
/// C: `#define DISP_CHANGE_BADMODE (-2)` (строка 1224).
pub const DISP_CHANGE_BADMODE: i32 = -2;
/// C: `#define DISP_CHANGE_NOTUPDATED (-3)` (строка 1225).
pub const DISP_CHANGE_NOTUPDATED: i32 = -3;
/// C: `#define DISP_CHANGE_BADFLAGS (-4)` (строка 1226).
pub const DISP_CHANGE_BADFLAGS: i32 = -4;
/// C: `#define DISP_CHANGE_BADPARAM (-5)` (строка 1227).
pub const DISP_CHANGE_BADPARAM: i32 = -5;
/// C: `#define CDS_UPDATEREGISTRY 0x00000001` (строка 1230).
pub const CDS_UPDATEREGISTRY: u32 = 0x00000001;
/// C: `#define CDS_TEST 0x00000002` (строка 1231).
pub const CDS_TEST: u32 = 0x00000002;
/// C: `#define CDS_FULLSCREEN 0x00000004` (строка 1232).
pub const CDS_FULLSCREEN: u32 = 0x00000004;
/// C: `#define CDS_GLOBAL 0x00000008` (строка 1233).
pub const CDS_GLOBAL: u32 = 0x00000008;
/// C: `#define CDS_SET_PRIMARY 0x00000010` (строка 1234).
pub const CDS_SET_PRIMARY: u32 = 0x00000010;
/// C: `#define CDS_RESET 0x40000000` (строка 1235).
pub const CDS_RESET: u32 = 0x40000000;
/// C: `#define CDS_SETRECT 0x20000000` (строка 1236).
pub const CDS_SETRECT: u32 = 0x20000000;
/// C: `#define CDS_NORESET 0x10000000` (строка 1237).
pub const CDS_NORESET: u32 = 0x10000000;
/// C: `#define FORMAT_MESSAGE_ALLOCATE_BUFFER 0x00000100` (строка 1240).
pub const FORMAT_MESSAGE_ALLOCATE_BUFFER: u32 = 0x00000100;
/// C: `#define FORMAT_MESSAGE_IGNORE_INSERTS 0x00000200` (строка 1241).
pub const FORMAT_MESSAGE_IGNORE_INSERTS: u32 = 0x00000200;
/// C: `#define FORMAT_MESSAGE_FROM_STRING 0x00000400` (строка 1242).
pub const FORMAT_MESSAGE_FROM_STRING: u32 = 0x00000400;
/// C: `#define FORMAT_MESSAGE_FROM_HMODULE 0x00000800` (строка 1243).
pub const FORMAT_MESSAGE_FROM_HMODULE: u32 = 0x00000800;
/// C: `#define FORMAT_MESSAGE_FROM_SYSTEM 0x00001000` (строка 1244).
pub const FORMAT_MESSAGE_FROM_SYSTEM: u32 = 0x00001000;
/// C: `#define FORMAT_MESSAGE_ARGUMENT_ARRAY 0x00002000` (строка 1245).
pub const FORMAT_MESSAGE_ARGUMENT_ARRAY: u32 = 0x00002000;
/// C: `#define FORMAT_MESSAGE_MAX_WIDTH_MASK 0x000000FF` (строка 1246).
pub const FORMAT_MESSAGE_MAX_WIDTH_MASK: u32 = 0x000000FF;
/// C: `typedef struct ... } WNDCLASSEXA` (строки 1248–1262).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WNDCLASSEXA {
    pub cbSize: UINT,
    pub style: UINT,
    pub lpfnWndProc: WNDPROC,
    pub cbClsExtra: INT,
    pub cbWndExtra: INT,
    pub hInstance: HINSTANCE,
    pub hIcon: HICON,
    pub hCursor: HCURSOR,
    pub hbrBackground: HBRUSH,
    pub lpszMenuName: LPCSTR,
    pub lpszClassName: LPCSTR,
    pub hIconSm: HICON,
}
/// C: `*LPWNDCLASSEXA`.
pub type LPWNDCLASSEXA = *mut WNDCLASSEXA;
/// C: `typedef struct ... } WNDCLASSEXW` (строки 1264–1278).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WNDCLASSEXW {
    pub cbSize: UINT,
    pub style: UINT,
    pub lpfnWndProc: WNDPROC,
    pub cbClsExtra: INT,
    pub cbWndExtra: INT,
    pub hInstance: HINSTANCE,
    pub hIcon: HICON,
    pub hCursor: HCURSOR,
    pub hbrBackground: HBRUSH,
    pub lpszMenuName: LPCWSTR,
    pub lpszClassName: LPCWSTR,
    pub hIconSm: HICON,
}
/// C: `*LPWNDCLASSEXW`.
pub type LPWNDCLASSEXW = *mut WNDCLASSEXW;
/// C: `DECL_WINELIB_TYPE_AW(WNDCLASSEX)` — generic-имя = A-вариант (см. шапку).
pub type WNDCLASSEX = WNDCLASSEXA;
/// C: `DECL_WINELIB_TYPE_AW(LPWNDCLASSEX)` — generic-имя = A-вариант (см. шапку).
pub type LPWNDCLASSEX = LPWNDCLASSEXA;
/// C: `typedef struct `struct tagMSG`, ... } MSG` (строки 1283–1291).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MSG {
    pub hwnd: HWND,
    pub message: UINT,
    pub wParam: WPARAM,
    pub lParam: LPARAM,
    pub time: DWORD,
    pub pt: POINT,
}
/// C: `*LPMSG`.
pub type LPMSG = *mut MSG;

/// C helper (макрос, строки 1293–1297): `POINTSTOPOINT(pt, pts)` —
/// `pt.x = (LONG)(SHORT)LOWORD(*(LONG*)&pts)`, `pt.y = (LONG)(SHORT)HIWORD(*(LONG*)&pts)`.
/// Здесь — функция от упакованных 32 бит `pts` (low word = x, high word = y).
pub fn POINTSTOPOINT(pts: u32) -> POINT {
    POINT {
        x: (pts as u16) as i16 as LONG,
        y: ((pts >> 16) as u16) as i16 as LONG,
    }
}
/// C helper (макрос, строка 1297): `POINTTOPOINTS(pt)` = `MAKELONG((short)pt.x, (short)pt.y)`.
pub fn POINTTOPOINTS(pt: POINT) -> u32 {
    ((pt.x as u16) as u32) | (((pt.y as u16) as u32) << 16)
}

/// C: `typedef struct ... } ICONINFO` (строки 1302–1308).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ICONINFO {
    pub fIcon: WIN_BOOL,
    pub xHotspot: DWORD,
    pub yHotspot: DWORD,
    pub hbmMask: HBITMAP,
    pub hbmColor: HBITMAP,
}
/// C: `*LPICONINFO`.
pub type LPICONINFO = *mut ICONINFO;
/// C: `typedef struct ... } ACCEL` (строки 1312–1318).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ACCEL {
    pub fVirt: BYTE,
    pub pad0: BYTE,
    pub key: WORD,
    pub cmd: WORD,
}
/// C: `*LPACCEL`.
pub type LPACCEL = *mut ACCEL;
/// C: `typedef struct ... } PE_ACCEL` (строки 1321–1328).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PE_ACCEL {
    pub fVirt: BYTE,
    pub pad0: BYTE,
    pub key: WORD,
    pub cmd: WORD,
    pub pad1: WORD,
}
/// C: `*LPPE_ACCEL`.
pub type LPPE_ACCEL = *mut PE_ACCEL;
/// C: `#define TPM_LEFTBUTTON 0x0000` (строка 1332).
pub const TPM_LEFTBUTTON: u32 = 0x0000;
/// C: `#define TPM_RIGHTBUTTON 0x0002` (строка 1333).
pub const TPM_RIGHTBUTTON: u32 = 0x0002;
/// C: `#define TPM_LEFTALIGN 0x0000` (строка 1334).
pub const TPM_LEFTALIGN: u32 = 0x0000;
/// C: `#define TPM_CENTERALIGN 0x0004` (строка 1335).
pub const TPM_CENTERALIGN: u32 = 0x0004;
/// C: `#define TPM_RIGHTALIGN 0x0008` (строка 1336).
pub const TPM_RIGHTALIGN: u32 = 0x0008;
/// C: `#define TPM_TOPALIGN 0x0000` (строка 1337).
pub const TPM_TOPALIGN: u32 = 0x0000;
/// C: `#define TPM_VCENTERALIGN 0x0010` (строка 1338).
pub const TPM_VCENTERALIGN: u32 = 0x0010;
/// C: `#define TPM_BOTTOMALIGN 0x0020` (строка 1339).
pub const TPM_BOTTOMALIGN: u32 = 0x0020;
/// C: `#define TPM_HORIZONTAL 0x0000` (строка 1340).
pub const TPM_HORIZONTAL: u32 = 0x0000;
/// C: `#define TPM_VERTICAL 0x0040` (строка 1341).
pub const TPM_VERTICAL: u32 = 0x0040;
/// C: `#define TPM_NONOTIFY 0x0080` (строка 1342).
pub const TPM_NONOTIFY: u32 = 0x0080;
/// C: `#define TPM_RETURNCMD 0x0100` (строка 1343).
pub const TPM_RETURNCMD: u32 = 0x0100;
/// C: `typedef struct ... } TPMPARAMS` (строки 1345–1349).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TPMPARAMS {
    pub cbSize: UINT,
    pub rcExclude: RECT,
}
/// C: `*LPTPMPARAMS`.
pub type LPTPMPARAMS = *mut TPMPARAMS;

// =====================================================================
// MENUITEMINFO*, MENUINFO, меню-шаблоны, HBMMENU_*, DRAWSTATEPROC (строки оригинала ~1352+)
// =====================================================================

/// C: `typedef struct ... } MENUITEMINFOA` (строки 1352–1365).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MENUITEMINFOA {
    pub cbSize: UINT,
    pub fMask: UINT,
    pub fType: UINT,
    pub fState: UINT,
    pub wID: UINT,
    pub hSubMenu: HMENU,
    pub hbmpChecked: HBITMAP,
    pub hbmpUnchecked: HBITMAP,
    pub dwItemData: DWORD,
    pub dwTypeData: LPSTR,
    pub cch: UINT,
    pub hbmpItem: HBITMAP,
}
/// C: `*LPMENUITEMINFOA`.
pub type LPMENUITEMINFOA = *mut MENUITEMINFOA;
/// C: `typedef struct ... } MENUITEMINFOW` (строки 1367–1380).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MENUITEMINFOW {
    pub cbSize: UINT,
    pub fMask: UINT,
    pub fType: UINT,
    pub fState: UINT,
    pub wID: UINT,
    pub hSubMenu: HMENU,
    pub hbmpChecked: HBITMAP,
    pub hbmpUnchecked: HBITMAP,
    pub dwItemData: DWORD,
    pub dwTypeData: LPWSTR,
    pub cch: UINT,
    pub hbmpItem: HBITMAP,
}
/// C: `*LPMENUITEMINFOW`.
pub type LPMENUITEMINFOW = *mut MENUITEMINFOW;
/// C: `DECL_WINELIB_TYPE_AW(MENUITEMINFO)` — generic-имя = A-вариант (см. шапку).
pub type MENUITEMINFO = MENUITEMINFOA;
/// C: `DECL_WINELIB_TYPE_AW(LPMENUITEMINFO)` — generic-имя = A-вариант (см. шапку).
pub type LPMENUITEMINFO = LPMENUITEMINFOA;
/// C: `typedef struct ... } MENUINFO` (строки 1385–1393).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MENUINFO {
    pub cbSize: DWORD,
    pub fMask: DWORD,
    pub dwStyle: DWORD,
    pub cyMax: UINT,
    pub hbrBack: HBRUSH,
    pub dwContextHelpID: DWORD,
    pub dwMenuData: DWORD,
}
/// C: `*LPMENUINFO`.
pub type LPMENUINFO = *mut MENUINFO;
/// C: `typedef MENUINFO const * LPCMENUINFO;` (строка 1395).
pub type LPCMENUINFO = *const MENUINFO;
/// C: `#define MIM_MAXHEIGHT 0x00000001` (строка 1397).
pub const MIM_MAXHEIGHT: u32 = 0x00000001;
/// C: `#define MIM_BACKGROUND 0x00000002` (строка 1398).
pub const MIM_BACKGROUND: u32 = 0x00000002;
/// C: `#define MIM_HELPID 0x00000004` (строка 1399).
pub const MIM_HELPID: u32 = 0x00000004;
/// C: `#define MIM_MENUDATA 0x00000008` (строка 1400).
pub const MIM_MENUDATA: u32 = 0x00000008;
/// C: `#define MIM_STYLE 0x00000010` (строка 1401).
pub const MIM_STYLE: u32 = 0x00000010;
/// C: `#define MIM_APPLYTOSUBMENUS 0x80000000` (строка 1402).
pub const MIM_APPLYTOSUBMENUS: u32 = 0x80000000;
/// C: `typedef struct ... } MENUITEMTEMPLATEHEADER` (строки 1404–1407).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MENUITEMTEMPLATEHEADER {
    pub versionNumber: WORD,
    pub offset: WORD,
}
/// C: `*PMENUITEMTEMPLATEHEADER`.
pub type PMENUITEMTEMPLATEHEADER = *mut MENUITEMTEMPLATEHEADER;
/// C: `typedef struct ... } MENUITEMTEMPLATE` (строки 1410–1414).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MENUITEMTEMPLATE {
    pub mtOption: WORD,
    pub mtID: WORD,
    pub mtString: [WCHAR; 1],
}
/// C: `*PMENUITEMTEMPLATE`.
pub type PMENUITEMTEMPLATE = *mut MENUITEMTEMPLATE;
/// C: `typedef VOID   MENUTEMPLATE;` (строка 1417).
pub type MENUTEMPLATE = VOID;
/// C: `typedef PVOID *LPMENUTEMPLATE;` (строка 1418).
pub type LPMENUTEMPLATE = *mut PVOID;
/// C: `#define MIIM_STATE 0x00000001` (строка 1421).
pub const MIIM_STATE: u32 = 0x00000001;
/// C: `#define MIIM_ID 0x00000002` (строка 1422).
pub const MIIM_ID: u32 = 0x00000002;
/// C: `#define MIIM_SUBMENU 0x00000004` (строка 1423).
pub const MIIM_SUBMENU: u32 = 0x00000004;
/// C: `#define MIIM_CHECKMARKS 0x00000008` (строка 1424).
pub const MIIM_CHECKMARKS: u32 = 0x00000008;
/// C: `#define MIIM_TYPE 0x00000010` (строка 1425).
pub const MIIM_TYPE: u32 = 0x00000010;
/// C: `#define MIIM_DATA 0x00000020` (строка 1426).
pub const MIIM_DATA: u32 = 0x00000020;
/// C: `#define MIIM_STRING 0x00000040` (строка 1427).
pub const MIIM_STRING: u32 = 0x00000040;
/// C: `#define MIIM_BITMAP 0x00000080` (строка 1428).
pub const MIIM_BITMAP: u32 = 0x00000080;
/// C: `#define MIIM_FTYPE 0x00000100` (строка 1429).
pub const MIIM_FTYPE: u32 = 0x00000100;
/// C: `#define HBMMENU_CALLBACK ((HBITMAP) -1)` (строка 1431).
pub const HBMMENU_CALLBACK: HBITMAP = 0xFFFF_FFFF;
/// C: `#define HBMMENU_SYSTEM ((HBITMAP)  1)` (строка 1432).
pub const HBMMENU_SYSTEM: HBITMAP = 1;
/// C: `#define HBMMENU_MBAR_RESTORE ((HBITMAP)  2)` (строка 1433).
pub const HBMMENU_MBAR_RESTORE: HBITMAP = 2;
/// C: `#define HBMMENU_MBAR_MINIMIZE ((HBITMAP)  3)` (строка 1434).
pub const HBMMENU_MBAR_MINIMIZE: HBITMAP = 3;
/// C: `#define HBMMENU_MBAR_CLOSE ((HBITMAP)  5)` (строка 1435).
pub const HBMMENU_MBAR_CLOSE: HBITMAP = 5;
/// C: `#define HBMMENU_MBAR_CLOSE_D ((HBITMAP)  6)` (строка 1436).
pub const HBMMENU_MBAR_CLOSE_D: HBITMAP = 6;
/// C: `#define HBMMENU_MBAR_MINIMIZE_D ((HBITMAP)  7)` (строка 1437).
pub const HBMMENU_MBAR_MINIMIZE_D: HBITMAP = 7;
/// C: `#define HBMMENU_POPUP_CLOSE ((HBITMAP)  8)` (строка 1438).
pub const HBMMENU_POPUP_CLOSE: HBITMAP = 8;
/// C: `#define HBMMENU_POPUP_RESTORE ((HBITMAP)  9)` (строка 1439).
pub const HBMMENU_POPUP_RESTORE: HBITMAP = 9;
/// C: `#define HBMMENU_POPUP_MAXIMIZE ((HBITMAP) 10)` (строка 1440).
pub const HBMMENU_POPUP_MAXIMIZE: HBITMAP = 10;
/// C: `#define HBMMENU_POPUP_MINIMIZE ((HBITMAP) 11)` (строка 1441).
pub const HBMMENU_POPUP_MINIMIZE: HBITMAP = 11;
/// C: `typedef WIN_BOOL CALLBACK (*DRAWSTATEPROC)(HDC,LPARAM,WPARAM,INT,INT);` (строка 1444).
pub type DRAWSTATEPROC = Option<extern "system" fn(HDC, LPARAM, WPARAM, INT, INT) -> WIN_BOOL>;

// =====================================================================
// скролл/кнопки/статика, SCROLLINFO, listbox/combobox стили и сообщения (строки оригинала ~1447+)
// =====================================================================

/// C: `#define SB_LINEUP 0` (строка 1447).
pub const SB_LINEUP: u32 = 0;
/// C: `#define SB_LINELEFT 0` (строка 1448).
pub const SB_LINELEFT: u32 = 0;
/// C: `#define SB_LINEDOWN 1` (строка 1449).
pub const SB_LINEDOWN: u32 = 1;
/// C: `#define SB_LINERIGHT 1` (строка 1450).
pub const SB_LINERIGHT: u32 = 1;
/// C: `#define SB_PAGEUP 2` (строка 1451).
pub const SB_PAGEUP: u32 = 2;
/// C: `#define SB_PAGELEFT 2` (строка 1452).
pub const SB_PAGELEFT: u32 = 2;
/// C: `#define SB_PAGEDOWN 3` (строка 1453).
pub const SB_PAGEDOWN: u32 = 3;
/// C: `#define SB_PAGERIGHT 3` (строка 1454).
pub const SB_PAGERIGHT: u32 = 3;
/// C: `#define SB_THUMBPOSITION 4` (строка 1455).
pub const SB_THUMBPOSITION: u32 = 4;
/// C: `#define SB_THUMBTRACK 5` (строка 1456).
pub const SB_THUMBTRACK: u32 = 5;
/// C: `#define SB_TOP 6` (строка 1457).
pub const SB_TOP: u32 = 6;
/// C: `#define SB_LEFT 6` (строка 1458).
pub const SB_LEFT: u32 = 6;
/// C: `#define SB_BOTTOM 7` (строка 1459).
pub const SB_BOTTOM: u32 = 7;
/// C: `#define SB_RIGHT 7` (строка 1460).
pub const SB_RIGHT: u32 = 7;
/// C: `#define SB_ENDSCROLL 8` (строка 1461).
pub const SB_ENDSCROLL: u32 = 8;
/// C: `#define SB_HORZ 0` (строка 1464).
pub const SB_HORZ: u32 = 0;
/// C: `#define SB_VERT 1` (строка 1465).
pub const SB_VERT: u32 = 1;
/// C: `#define SB_CTL 2` (строка 1466).
pub const SB_CTL: u32 = 2;
/// C: `#define SB_BOTH 3` (строка 1467).
pub const SB_BOTH: u32 = 3;
/// C: `#define SBS_HORZ 0x0000` (строка 1470).
pub const SBS_HORZ: u32 = 0x0000;
/// C: `#define SBS_VERT 0x0001` (строка 1471).
pub const SBS_VERT: u32 = 0x0001;
/// C: `#define SBS_TOPALIGN 0x0002` (строка 1472).
pub const SBS_TOPALIGN: u32 = 0x0002;
/// C: `#define SBS_LEFTALIGN 0x0002` (строка 1473).
pub const SBS_LEFTALIGN: u32 = 0x0002;
/// C: `#define SBS_BOTTOMALIGN 0x0004` (строка 1474).
pub const SBS_BOTTOMALIGN: u32 = 0x0004;
/// C: `#define SBS_RIGHTALIGN 0x0004` (строка 1475).
pub const SBS_RIGHTALIGN: u32 = 0x0004;
/// C: `#define SBS_SIZEBOXTOPLEFTALIGN 0x0002` (строка 1476).
pub const SBS_SIZEBOXTOPLEFTALIGN: u32 = 0x0002;
/// C: `#define SBS_SIZEBOXBOTTOMRIGHTALIGN 0x0004` (строка 1477).
pub const SBS_SIZEBOXBOTTOMRIGHTALIGN: u32 = 0x0004;
/// C: `#define SBS_SIZEBOX 0x0008` (строка 1478).
pub const SBS_SIZEBOX: u32 = 0x0008;
/// C: `#define SBS_SIZEGRIP 0x0010` (строка 1479).
pub const SBS_SIZEGRIP: u32 = 0x0010;
/// C: `#define ESB_ENABLE_BOTH 0x0000` (строка 1482).
pub const ESB_ENABLE_BOTH: u32 = 0x0000;
/// C: `#define ESB_DISABLE_BOTH 0x0003` (строка 1483).
pub const ESB_DISABLE_BOTH: u32 = 0x0003;
/// C: `#define ESB_DISABLE_LEFT 0x0001` (строка 1485).
pub const ESB_DISABLE_LEFT: u32 = 0x0001;
/// C: `#define ESB_DISABLE_RIGHT 0x0002` (строка 1486).
pub const ESB_DISABLE_RIGHT: u32 = 0x0002;
/// C: `#define ESB_DISABLE_UP 0x0001` (строка 1488).
pub const ESB_DISABLE_UP: u32 = 0x0001;
/// C: `#define ESB_DISABLE_DOWN 0x0002` (строка 1489).
pub const ESB_DISABLE_DOWN: u32 = 0x0002;
/// C: `#define ESB_DISABLE_LTUP ESB_DISABLE_LEFT` (строка 1491).
pub const ESB_DISABLE_LTUP: u32 = ESB_DISABLE_LEFT;
/// C: `#define ESB_DISABLE_RTDN ESB_DISABLE_RIGHT` (строка 1492).
pub const ESB_DISABLE_RTDN: u32 = ESB_DISABLE_RIGHT;
/// C: `#define BM_GETCHECK 0x00f0` (строка 1495).
pub const BM_GETCHECK: u32 = 0x00f0;
/// C: `#define BM_SETCHECK 0x00f1` (строка 1496).
pub const BM_SETCHECK: u32 = 0x00f1;
/// C: `#define BM_GETSTATE 0x00f2` (строка 1497).
pub const BM_GETSTATE: u32 = 0x00f2;
/// C: `#define BM_SETSTATE 0x00f3` (строка 1498).
pub const BM_SETSTATE: u32 = 0x00f3;
/// C: `#define BM_SETSTYLE 0x00f4` (строка 1499).
pub const BM_SETSTYLE: u32 = 0x00f4;
/// C: `#define BM_CLICK 0x00f5` (строка 1500).
pub const BM_CLICK: u32 = 0x00f5;
/// C: `#define BM_GETIMAGE 0x00f6` (строка 1501).
pub const BM_GETIMAGE: u32 = 0x00f6;
/// C: `#define BM_SETIMAGE 0x00f7` (строка 1502).
pub const BM_SETIMAGE: u32 = 0x00f7;
/// C: `#define BN_CLICKED 0` (строка 1506).
pub const BN_CLICKED: u32 = 0;
/// C: `#define BN_PAINT 1` (строка 1507).
pub const BN_PAINT: u32 = 1;
/// C: `#define BN_HILITE 2` (строка 1508).
pub const BN_HILITE: u32 = 2;
/// C: `#define BN_UNHILITE 3` (строка 1509).
pub const BN_UNHILITE: u32 = 3;
/// C: `#define BN_DISABLE 4` (строка 1510).
pub const BN_DISABLE: u32 = 4;
/// C: `#define BN_DOUBLECLICKED 5` (строка 1511).
pub const BN_DOUBLECLICKED: u32 = 5;
/// C: `#define BST_UNCHECKED 0x0000` (строка 1514).
pub const BST_UNCHECKED: u32 = 0x0000;
/// C: `#define BST_CHECKED 0x0001` (строка 1515).
pub const BST_CHECKED: u32 = 0x0001;
/// C: `#define BST_INDETERMINATE 0x0002` (строка 1516).
pub const BST_INDETERMINATE: u32 = 0x0002;
/// C: `#define BST_PUSHED 0x0004` (строка 1517).
pub const BST_PUSHED: u32 = 0x0004;
/// C: `#define BST_FOCUS 0x0008` (строка 1518).
pub const BST_FOCUS: u32 = 0x0008;
/// C: `#define SS_LEFT 0x00000000` (строка 1521).
pub const SS_LEFT: u32 = 0x00000000;
/// C: `#define SS_CENTER 0x00000001` (строка 1522).
pub const SS_CENTER: u32 = 0x00000001;
/// C: `#define SS_RIGHT 0x00000002` (строка 1523).
pub const SS_RIGHT: u32 = 0x00000002;
/// C: `#define SS_ICON 0x00000003` (строка 1524).
pub const SS_ICON: u32 = 0x00000003;
/// C: `#define SS_BLACKRECT 0x00000004` (строка 1525).
pub const SS_BLACKRECT: u32 = 0x00000004;
/// C: `#define SS_GRAYRECT 0x00000005` (строка 1526).
pub const SS_GRAYRECT: u32 = 0x00000005;
/// C: `#define SS_WHITERECT 0x00000006` (строка 1527).
pub const SS_WHITERECT: u32 = 0x00000006;
/// C: `#define SS_BLACKFRAME 0x00000007` (строка 1528).
pub const SS_BLACKFRAME: u32 = 0x00000007;
/// C: `#define SS_GRAYFRAME 0x00000008` (строка 1529).
pub const SS_GRAYFRAME: u32 = 0x00000008;
/// C: `#define SS_WHITEFRAME 0x00000009` (строка 1530).
pub const SS_WHITEFRAME: u32 = 0x00000009;
/// C: `#define SS_SIMPLE 0x0000000B` (строка 1532).
pub const SS_SIMPLE: u32 = 0x0000000B;
/// C: `#define SS_LEFTNOWORDWRAP 0x0000000C` (строка 1533).
pub const SS_LEFTNOWORDWRAP: u32 = 0x0000000C;
/// C: `#define SS_OWNERDRAW 0x0000000D` (строка 1535).
pub const SS_OWNERDRAW: u32 = 0x0000000D;
/// C: `#define SS_BITMAP 0x0000000E` (строка 1536).
pub const SS_BITMAP: u32 = 0x0000000E;
/// C: `#define SS_ENHMETAFILE 0x0000000F` (строка 1537).
pub const SS_ENHMETAFILE: u32 = 0x0000000F;
/// C: `#define SS_ETCHEDHORZ 0x00000010` (строка 1539).
pub const SS_ETCHEDHORZ: u32 = 0x00000010;
/// C: `#define SS_ETCHEDVERT 0x00000011` (строка 1540).
pub const SS_ETCHEDVERT: u32 = 0x00000011;
/// C: `#define SS_ETCHEDFRAME 0x00000012` (строка 1541).
pub const SS_ETCHEDFRAME: u32 = 0x00000012;
/// C: `#define SS_TYPEMASK 0x0000001F` (строка 1542).
pub const SS_TYPEMASK: u32 = 0x0000001F;
/// C: `#define SS_NOPREFIX 0x00000080` (строка 1544).
pub const SS_NOPREFIX: u32 = 0x00000080;
/// C: `#define SS_NOTIFY 0x00000100` (строка 1545).
pub const SS_NOTIFY: u32 = 0x00000100;
/// C: `#define SS_CENTERIMAGE 0x00000200` (строка 1546).
pub const SS_CENTERIMAGE: u32 = 0x00000200;
/// C: `#define SS_RIGHTJUST 0x00000400` (строка 1547).
pub const SS_RIGHTJUST: u32 = 0x00000400;
/// C: `#define SS_REALSIZEIMAGE 0x00000800` (строка 1548).
pub const SS_REALSIZEIMAGE: u32 = 0x00000800;
/// C: `#define SS_SUNKEN 0x00001000` (строка 1549).
pub const SS_SUNKEN: u32 = 0x00001000;
/// C: `#define STM_SETICON 0x0170` (строка 1552).
pub const STM_SETICON: u32 = 0x0170;
/// C: `#define STM_GETICON 0x0171` (строка 1553).
pub const STM_GETICON: u32 = 0x0171;
/// C: `#define STM_SETIMAGE 0x0172` (строка 1554).
pub const STM_SETIMAGE: u32 = 0x0172;
/// C: `#define STM_GETIMAGE 0x0173` (строка 1555).
pub const STM_GETIMAGE: u32 = 0x0173;
/// C: `#define SBM_SETPOS 0x00e0` (строка 1558).
pub const SBM_SETPOS: u32 = 0x00e0;
/// C: `#define SBM_GETPOS 0x00e1` (строка 1559).
pub const SBM_GETPOS: u32 = 0x00e1;
/// C: `#define SBM_SETRANGE 0x00e2` (строка 1560).
pub const SBM_SETRANGE: u32 = 0x00e2;
/// C: `#define SBM_GETRANGE 0x00e3` (строка 1561).
pub const SBM_GETRANGE: u32 = 0x00e3;
/// C: `#define SBM_ENABLE_ARROWS 0x00e4` (строка 1562).
pub const SBM_ENABLE_ARROWS: u32 = 0x00e4;
/// C: `#define SBM_SETRANGEREDRAW 0x00e6` (строка 1563).
pub const SBM_SETRANGEREDRAW: u32 = 0x00e6;
/// C: `#define SBM_SETSCROLLINFO 0x00e9` (строка 1564).
pub const SBM_SETSCROLLINFO: u32 = 0x00e9;
/// C: `#define SBM_GETSCROLLINFO 0x00ea` (строка 1565).
pub const SBM_GETSCROLLINFO: u32 = 0x00ea;
/// C: `typedef struct ... } SCROLLINFO` (строки 1568–1577).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SCROLLINFO {
    pub cbSize: UINT,
    pub fMask: UINT,
    pub nMin: INT,
    pub nMax: INT,
    pub nPage: UINT,
    pub nPos: INT,
    pub nTrackPos: INT,
}
/// C: `*LPSCROLLINFO`.
pub type LPSCROLLINFO = *mut SCROLLINFO;
/// C: `#define SIF_RANGE 0x0001` (строка 1580).
pub const SIF_RANGE: u32 = 0x0001;
/// C: `#define SIF_PAGE 0x0002` (строка 1581).
pub const SIF_PAGE: u32 = 0x0002;
/// C: `#define SIF_POS 0x0004` (строка 1582).
pub const SIF_POS: u32 = 0x0004;
/// C: `#define SIF_DISABLENOSCROLL 0x0008` (строка 1583).
pub const SIF_DISABLENOSCROLL: u32 = 0x0008;
/// C: `#define SIF_TRACKPOS 0x0010` (строка 1584).
pub const SIF_TRACKPOS: u32 = 0x0010;
/// C: `#define SIF_ALL (SIF_RANGE | SIF_PAGE | SIF_POS | SIF_TRACKPOS)` (строка 1585).
pub const SIF_ALL: u32 = (SIF_RANGE | SIF_PAGE | SIF_POS | SIF_TRACKPOS);
/// C: `#define LBS_NOTIFY 0x0001` (строка 1588).
pub const LBS_NOTIFY: u32 = 0x0001;
/// C: `#define LBS_SORT 0x0002` (строка 1589).
pub const LBS_SORT: u32 = 0x0002;
/// C: `#define LBS_NOREDRAW 0x0004` (строка 1590).
pub const LBS_NOREDRAW: u32 = 0x0004;
/// C: `#define LBS_MULTIPLESEL 0x0008` (строка 1591).
pub const LBS_MULTIPLESEL: u32 = 0x0008;
/// C: `#define LBS_OWNERDRAWFIXED 0x0010` (строка 1592).
pub const LBS_OWNERDRAWFIXED: u32 = 0x0010;
/// C: `#define LBS_OWNERDRAWVARIABLE 0x0020` (строка 1593).
pub const LBS_OWNERDRAWVARIABLE: u32 = 0x0020;
/// C: `#define LBS_HASSTRINGS 0x0040` (строка 1594).
pub const LBS_HASSTRINGS: u32 = 0x0040;
/// C: `#define LBS_USETABSTOPS 0x0080` (строка 1595).
pub const LBS_USETABSTOPS: u32 = 0x0080;
/// C: `#define LBS_NOINTEGRALHEIGHT 0x0100` (строка 1596).
pub const LBS_NOINTEGRALHEIGHT: u32 = 0x0100;
/// C: `#define LBS_MULTICOLUMN 0x0200` (строка 1597).
pub const LBS_MULTICOLUMN: u32 = 0x0200;
/// C: `#define LBS_WANTKEYBOARDINPUT 0x0400` (строка 1598).
pub const LBS_WANTKEYBOARDINPUT: u32 = 0x0400;
/// C: `#define LBS_EXTENDEDSEL 0x0800` (строка 1599).
pub const LBS_EXTENDEDSEL: u32 = 0x0800;
/// C: `#define LBS_DISABLENOSCROLL 0x1000` (строка 1600).
pub const LBS_DISABLENOSCROLL: u32 = 0x1000;
/// C: `#define LBS_NODATA 0x2000` (строка 1601).
pub const LBS_NODATA: u32 = 0x2000;
/// C: `#define LBS_NOSEL 0x4000` (строка 1602).
pub const LBS_NOSEL: u32 = 0x4000;
/// C: `#define LBS_STANDARD (LBS_NOTIFY | LBS_SORT | WS_VSCROLL | WS_BORDER)` (строка 1603).
pub const LBS_STANDARD: u32 = (LBS_NOTIFY | LBS_SORT | WS_VSCROLL | WS_BORDER);
/// C: `#define LB_ADDSTRING 0x0180` (строка 1606).
pub const LB_ADDSTRING: u32 = 0x0180;
/// C: `#define LB_INSERTSTRING 0x0181` (строка 1607).
pub const LB_INSERTSTRING: u32 = 0x0181;
/// C: `#define LB_DELETESTRING 0x0182` (строка 1608).
pub const LB_DELETESTRING: u32 = 0x0182;
/// C: `#define LB_SELITEMRANGEEX 0x0183` (строка 1609).
pub const LB_SELITEMRANGEEX: u32 = 0x0183;
/// C: `#define LB_RESETCONTENT 0x0184` (строка 1610).
pub const LB_RESETCONTENT: u32 = 0x0184;
/// C: `#define LB_SETSEL 0x0185` (строка 1611).
pub const LB_SETSEL: u32 = 0x0185;
/// C: `#define LB_SETCURSEL 0x0186` (строка 1612).
pub const LB_SETCURSEL: u32 = 0x0186;
/// C: `#define LB_GETSEL 0x0187` (строка 1613).
pub const LB_GETSEL: u32 = 0x0187;
/// C: `#define LB_GETCURSEL 0x0188` (строка 1614).
pub const LB_GETCURSEL: u32 = 0x0188;
/// C: `#define LB_GETTEXT 0x0189` (строка 1615).
pub const LB_GETTEXT: u32 = 0x0189;
/// C: `#define LB_GETTEXTLEN 0x018a` (строка 1616).
pub const LB_GETTEXTLEN: u32 = 0x018a;
/// C: `#define LB_GETCOUNT 0x018b` (строка 1617).
pub const LB_GETCOUNT: u32 = 0x018b;
/// C: `#define LB_SELECTSTRING 0x018c` (строка 1618).
pub const LB_SELECTSTRING: u32 = 0x018c;
/// C: `#define LB_DIR 0x018d` (строка 1619).
pub const LB_DIR: u32 = 0x018d;
/// C: `#define LB_GETTOPINDEX 0x018e` (строка 1620).
pub const LB_GETTOPINDEX: u32 = 0x018e;
/// C: `#define LB_FINDSTRING 0x018f` (строка 1621).
pub const LB_FINDSTRING: u32 = 0x018f;
/// C: `#define LB_GETSELCOUNT 0x0190` (строка 1622).
pub const LB_GETSELCOUNT: u32 = 0x0190;
/// C: `#define LB_GETSELITEMS 0x0191` (строка 1623).
pub const LB_GETSELITEMS: u32 = 0x0191;
/// C: `#define LB_SETTABSTOPS 0x0192` (строка 1624).
pub const LB_SETTABSTOPS: u32 = 0x0192;
/// C: `#define LB_GETHORIZONTALEXTENT 0x0193` (строка 1625).
pub const LB_GETHORIZONTALEXTENT: u32 = 0x0193;
/// C: `#define LB_SETHORIZONTALEXTENT 0x0194` (строка 1626).
pub const LB_SETHORIZONTALEXTENT: u32 = 0x0194;
/// C: `#define LB_SETCOLUMNWIDTH 0x0195` (строка 1627).
pub const LB_SETCOLUMNWIDTH: u32 = 0x0195;
/// C: `#define LB_ADDFILE 0x0196` (строка 1628).
pub const LB_ADDFILE: u32 = 0x0196;
/// C: `#define LB_SETTOPINDEX 0x0197` (строка 1629).
pub const LB_SETTOPINDEX: u32 = 0x0197;
/// C: `#define LB_GETITEMRECT 0x0198` (строка 1630).
pub const LB_GETITEMRECT: u32 = 0x0198;
/// C: `#define LB_GETITEMDATA 0x0199` (строка 1631).
pub const LB_GETITEMDATA: u32 = 0x0199;
/// C: `#define LB_SETITEMDATA 0x019a` (строка 1632).
pub const LB_SETITEMDATA: u32 = 0x019a;
/// C: `#define LB_SELITEMRANGE 0x019b` (строка 1633).
pub const LB_SELITEMRANGE: u32 = 0x019b;
/// C: `#define LB_SETANCHORINDEX 0x019c` (строка 1634).
pub const LB_SETANCHORINDEX: u32 = 0x019c;
/// C: `#define LB_GETANCHORINDEX 0x019d` (строка 1635).
pub const LB_GETANCHORINDEX: u32 = 0x019d;
/// C: `#define LB_SETCARETINDEX 0x019e` (строка 1636).
pub const LB_SETCARETINDEX: u32 = 0x019e;
/// C: `#define LB_GETCARETINDEX 0x019f` (строка 1637).
pub const LB_GETCARETINDEX: u32 = 0x019f;
/// C: `#define LB_SETITEMHEIGHT 0x01a0` (строка 1638).
pub const LB_SETITEMHEIGHT: u32 = 0x01a0;
/// C: `#define LB_GETITEMHEIGHT 0x01a1` (строка 1639).
pub const LB_GETITEMHEIGHT: u32 = 0x01a1;
/// C: `#define LB_FINDSTRINGEXACT 0x01a2` (строка 1640).
pub const LB_FINDSTRINGEXACT: u32 = 0x01a2;
/// C: `#define LB_CARETON 0x01a3` (строка 1641).
pub const LB_CARETON: u32 = 0x01a3;
/// C: `#define LB_CARETOFF 0x01a4` (строка 1642).
pub const LB_CARETOFF: u32 = 0x01a4;
/// C: `#define LB_SETLOCALE 0x01a5` (строка 1643).
pub const LB_SETLOCALE: u32 = 0x01a5;
/// C: `#define LB_GETLOCALE 0x01a6` (строка 1644).
pub const LB_GETLOCALE: u32 = 0x01a6;
/// C: `#define LB_SETCOUNT 0x01a7` (строка 1645).
pub const LB_SETCOUNT: u32 = 0x01a7;
/// C: `#define LB_INITSTORAGE 0x01a8` (строка 1646).
pub const LB_INITSTORAGE: u32 = 0x01a8;
/// C: `#define LB_ITEMFROMPOINT 0x01a9` (строка 1647).
pub const LB_ITEMFROMPOINT: u32 = 0x01a9;
/// C: `#define LBN_ERRSPACE (-2)` (строка 1650).
pub const LBN_ERRSPACE: i32 = -2;
/// C: `#define LBN_SELCHANGE 1` (строка 1651).
pub const LBN_SELCHANGE: u32 = 1;
/// C: `#define LBN_DBLCLK 2` (строка 1652).
pub const LBN_DBLCLK: u32 = 2;
/// C: `#define LBN_SELCANCEL 3` (строка 1653).
pub const LBN_SELCANCEL: u32 = 3;
/// C: `#define LBN_SETFOCUS 4` (строка 1654).
pub const LBN_SETFOCUS: u32 = 4;
/// C: `#define LBN_KILLFOCUS 5` (строка 1655).
pub const LBN_KILLFOCUS: u32 = 5;
/// C: `#define LB_OKAY 0` (строка 1658).
pub const LB_OKAY: u32 = 0;
/// C: `#define LB_ERR (-1)` (строка 1659).
pub const LB_ERR: i32 = -1;
/// C: `#define LB_ERRSPACE (-2)` (строка 1660).
pub const LB_ERRSPACE: i32 = -2;
/// C: `#define LB_CTLCODE 0` (строка 1662).
pub const LB_CTLCODE: u32 = 0;
/// C: `#define CBS_SIMPLE 0x0001` (строка 1665).
pub const CBS_SIMPLE: u32 = 0x0001;
/// C: `#define CBS_DROPDOWN 0x0002` (строка 1666).
pub const CBS_DROPDOWN: u32 = 0x0002;
/// C: `#define CBS_DROPDOWNLIST 0x0003` (строка 1667).
pub const CBS_DROPDOWNLIST: u32 = 0x0003;
/// C: `#define CBS_OWNERDRAWFIXED 0x0010` (строка 1668).
pub const CBS_OWNERDRAWFIXED: u32 = 0x0010;
/// C: `#define CBS_OWNERDRAWVARIABLE 0x0020` (строка 1669).
pub const CBS_OWNERDRAWVARIABLE: u32 = 0x0020;
/// C: `#define CBS_AUTOHSCROLL 0x0040` (строка 1670).
pub const CBS_AUTOHSCROLL: u32 = 0x0040;
/// C: `#define CBS_OEMCONVERT 0x0080` (строка 1671).
pub const CBS_OEMCONVERT: u32 = 0x0080;
/// C: `#define CBS_SORT 0x0100` (строка 1672).
pub const CBS_SORT: u32 = 0x0100;
/// C: `#define CBS_HASSTRINGS 0x0200` (строка 1673).
pub const CBS_HASSTRINGS: u32 = 0x0200;
/// C: `#define CBS_NOINTEGRALHEIGHT 0x0400` (строка 1674).
pub const CBS_NOINTEGRALHEIGHT: u32 = 0x0400;
/// C: `#define CBS_DISABLENOSCROLL 0x0800` (строка 1675).
pub const CBS_DISABLENOSCROLL: u32 = 0x0800;
/// C: `#define CBS_UPPERCASE 0x2000` (строка 1677).
pub const CBS_UPPERCASE: u32 = 0x2000;
/// C: `#define CBS_LOWERCASE 0x4000` (строка 1678).
pub const CBS_LOWERCASE: u32 = 0x4000;
/// C: `#define CB_GETEDITSEL 0x0140` (строка 1682).
pub const CB_GETEDITSEL: u32 = 0x0140;
/// C: `#define CB_LIMITTEXT 0x0141` (строка 1683).
pub const CB_LIMITTEXT: u32 = 0x0141;
/// C: `#define CB_SETEDITSEL 0x0142` (строка 1684).
pub const CB_SETEDITSEL: u32 = 0x0142;
/// C: `#define CB_ADDSTRING 0x0143` (строка 1685).
pub const CB_ADDSTRING: u32 = 0x0143;
/// C: `#define CB_DELETESTRING 0x0144` (строка 1686).
pub const CB_DELETESTRING: u32 = 0x0144;
/// C: `#define CB_DIR 0x0145` (строка 1687).
pub const CB_DIR: u32 = 0x0145;
/// C: `#define CB_GETCOUNT 0x0146` (строка 1688).
pub const CB_GETCOUNT: u32 = 0x0146;
/// C: `#define CB_GETCURSEL 0x0147` (строка 1689).
pub const CB_GETCURSEL: u32 = 0x0147;
/// C: `#define CB_GETLBTEXT 0x0148` (строка 1690).
pub const CB_GETLBTEXT: u32 = 0x0148;
/// C: `#define CB_GETLBTEXTLEN 0x0149` (строка 1691).
pub const CB_GETLBTEXTLEN: u32 = 0x0149;
/// C: `#define CB_INSERTSTRING 0x014a` (строка 1692).
pub const CB_INSERTSTRING: u32 = 0x014a;
/// C: `#define CB_RESETCONTENT 0x014b` (строка 1693).
pub const CB_RESETCONTENT: u32 = 0x014b;
/// C: `#define CB_FINDSTRING 0x014c` (строка 1694).
pub const CB_FINDSTRING: u32 = 0x014c;
/// C: `#define CB_SELECTSTRING 0x014d` (строка 1695).
pub const CB_SELECTSTRING: u32 = 0x014d;
/// C: `#define CB_SETCURSEL 0x014e` (строка 1696).
pub const CB_SETCURSEL: u32 = 0x014e;
/// C: `#define CB_SHOWDROPDOWN 0x014f` (строка 1697).
pub const CB_SHOWDROPDOWN: u32 = 0x014f;
/// C: `#define CB_GETITEMDATA 0x0150` (строка 1698).
pub const CB_GETITEMDATA: u32 = 0x0150;
/// C: `#define CB_SETITEMDATA 0x0151` (строка 1699).
pub const CB_SETITEMDATA: u32 = 0x0151;
/// C: `#define CB_GETDROPPEDCONTROLRECT 0x0152` (строка 1700).
pub const CB_GETDROPPEDCONTROLRECT: u32 = 0x0152;
/// C: `#define CB_SETITEMHEIGHT 0x0153` (строка 1701).
pub const CB_SETITEMHEIGHT: u32 = 0x0153;
/// C: `#define CB_GETITEMHEIGHT 0x0154` (строка 1702).
pub const CB_GETITEMHEIGHT: u32 = 0x0154;
/// C: `#define CB_SETEXTENDEDUI 0x0155` (строка 1703).
pub const CB_SETEXTENDEDUI: u32 = 0x0155;
/// C: `#define CB_GETEXTENDEDUI 0x0156` (строка 1704).
pub const CB_GETEXTENDEDUI: u32 = 0x0156;
/// C: `#define CB_GETDROPPEDSTATE 0x0157` (строка 1705).
pub const CB_GETDROPPEDSTATE: u32 = 0x0157;
/// C: `#define CB_FINDSTRINGEXACT 0x0158` (строка 1706).
pub const CB_FINDSTRINGEXACT: u32 = 0x0158;
/// C: `#define CB_SETLOCALE 0x0159` (строка 1707).
pub const CB_SETLOCALE: u32 = 0x0159;
/// C: `#define CB_GETLOCALE 0x015a` (строка 1708).
pub const CB_GETLOCALE: u32 = 0x015a;
/// C: `#define CB_GETTOPINDEX 0x015b` (строка 1709).
pub const CB_GETTOPINDEX: u32 = 0x015b;
/// C: `#define CB_SETTOPINDEX 0x015c` (строка 1710).
pub const CB_SETTOPINDEX: u32 = 0x015c;
/// C: `#define CB_GETHORIZONTALEXTENT 0x015d` (строка 1711).
pub const CB_GETHORIZONTALEXTENT: u32 = 0x015d;
/// C: `#define CB_SETHORIZONTALEXTENT 0x015e` (строка 1712).
pub const CB_SETHORIZONTALEXTENT: u32 = 0x015e;
/// C: `#define CB_GETDROPPEDWIDTH 0x015f` (строка 1713).
pub const CB_GETDROPPEDWIDTH: u32 = 0x015f;
/// C: `#define CB_SETDROPPEDWIDTH 0x0160` (строка 1714).
pub const CB_SETDROPPEDWIDTH: u32 = 0x0160;
/// C: `#define CB_INITSTORAGE 0x0161` (строка 1715).
pub const CB_INITSTORAGE: u32 = 0x0161;
/// C: `#define CBN_ERRSPACE (-1)` (строка 1718).
pub const CBN_ERRSPACE: i32 = -1;
/// C: `#define CBN_SELCHANGE 1` (строка 1719).
pub const CBN_SELCHANGE: u32 = 1;
/// C: `#define CBN_DBLCLK 2` (строка 1720).
pub const CBN_DBLCLK: u32 = 2;
/// C: `#define CBN_SETFOCUS 3` (строка 1721).
pub const CBN_SETFOCUS: u32 = 3;
/// C: `#define CBN_KILLFOCUS 4` (строка 1722).
pub const CBN_KILLFOCUS: u32 = 4;
/// C: `#define CBN_EDITCHANGE 5` (строка 1723).
pub const CBN_EDITCHANGE: u32 = 5;
/// C: `#define CBN_EDITUPDATE 6` (строка 1724).
pub const CBN_EDITUPDATE: u32 = 6;
/// C: `#define CBN_DROPDOWN 7` (строка 1725).
pub const CBN_DROPDOWN: u32 = 7;
/// C: `#define CBN_CLOSEUP 8` (строка 1726).
pub const CBN_CLOSEUP: u32 = 8;
/// C: `#define CBN_SELENDOK 9` (строка 1727).
pub const CBN_SELENDOK: u32 = 9;
/// C: `#define CBN_SELENDCANCEL 10` (строка 1728).
pub const CBN_SELENDCANCEL: u32 = 10;

// =====================================================================
// CB_* возвраты, MB_* (MessageBox), HELPINFO, MSGBOXCALLBACK/MSGBOXPARAMS* (строки оригинала ~1731+)
// =====================================================================

/// C: `#define CB_OKAY 0` (строка 1731).
pub const CB_OKAY: u32 = 0;
/// C: `#define CB_ERR (-1)` (строка 1732).
pub const CB_ERR: i32 = -1;
/// C: `#define CB_ERRSPACE (-2)` (строка 1733).
pub const CB_ERRSPACE: i32 = -2;
/// C: `#define MB_OK 0x00000000` (строка 1735).
pub const MB_OK: u32 = 0x00000000;
/// C: `#define MB_OKCANCEL 0x00000001` (строка 1736).
pub const MB_OKCANCEL: u32 = 0x00000001;
/// C: `#define MB_ABORTRETRYIGNORE 0x00000002` (строка 1737).
pub const MB_ABORTRETRYIGNORE: u32 = 0x00000002;
/// C: `#define MB_YESNOCANCEL 0x00000003` (строка 1738).
pub const MB_YESNOCANCEL: u32 = 0x00000003;
/// C: `#define MB_YESNO 0x00000004` (строка 1739).
pub const MB_YESNO: u32 = 0x00000004;
/// C: `#define MB_RETRYCANCEL 0x00000005` (строка 1740).
pub const MB_RETRYCANCEL: u32 = 0x00000005;
/// C: `#define MB_TYPEMASK 0x0000000F` (строка 1741).
pub const MB_TYPEMASK: u32 = 0x0000000F;
/// C: `#define MB_ICONHAND 0x00000010` (строка 1743).
pub const MB_ICONHAND: u32 = 0x00000010;
/// C: `#define MB_ICONQUESTION 0x00000020` (строка 1744).
pub const MB_ICONQUESTION: u32 = 0x00000020;
/// C: `#define MB_ICONEXCLAMATION 0x00000030` (строка 1745).
pub const MB_ICONEXCLAMATION: u32 = 0x00000030;
/// C: `#define MB_ICONASTERISK 0x00000040` (строка 1746).
pub const MB_ICONASTERISK: u32 = 0x00000040;
/// C: `#define MB_USERICON 0x00000080` (строка 1747).
pub const MB_USERICON: u32 = 0x00000080;
/// C: `#define MB_ICONMASK 0x000000F0` (строка 1748).
pub const MB_ICONMASK: u32 = 0x000000F0;
/// C: `#define MB_ICONINFORMATION MB_ICONASTERISK` (строка 1750).
pub const MB_ICONINFORMATION: u32 = MB_ICONASTERISK;
/// C: `#define MB_ICONSTOP MB_ICONHAND` (строка 1751).
pub const MB_ICONSTOP: u32 = MB_ICONHAND;
/// C: `#define MB_ICONWARNING MB_ICONEXCLAMATION` (строка 1752).
pub const MB_ICONWARNING: u32 = MB_ICONEXCLAMATION;
/// C: `#define MB_ICONERROR MB_ICONHAND` (строка 1753).
pub const MB_ICONERROR: u32 = MB_ICONHAND;
/// C: `#define MB_DEFBUTTON1 0x00000000` (строка 1755).
pub const MB_DEFBUTTON1: u32 = 0x00000000;
/// C: `#define MB_DEFBUTTON2 0x00000100` (строка 1756).
pub const MB_DEFBUTTON2: u32 = 0x00000100;
/// C: `#define MB_DEFBUTTON3 0x00000200` (строка 1757).
pub const MB_DEFBUTTON3: u32 = 0x00000200;
/// C: `#define MB_DEFBUTTON4 0x00000300` (строка 1758).
pub const MB_DEFBUTTON4: u32 = 0x00000300;
/// C: `#define MB_DEFMASK 0x00000F00` (строка 1759).
pub const MB_DEFMASK: u32 = 0x00000F00;
/// C: `#define MB_APPLMODAL 0x00000000` (строка 1761).
pub const MB_APPLMODAL: u32 = 0x00000000;
/// C: `#define MB_SYSTEMMODAL 0x00001000` (строка 1762).
pub const MB_SYSTEMMODAL: u32 = 0x00001000;
/// C: `#define MB_TASKMODAL 0x00002000` (строка 1763).
pub const MB_TASKMODAL: u32 = 0x00002000;
/// C: `#define MB_MODEMASK 0x00003000` (строка 1764).
pub const MB_MODEMASK: u32 = 0x00003000;
/// C: `#define MB_HELP 0x00004000` (строка 1766).
pub const MB_HELP: u32 = 0x00004000;
/// C: `#define MB_NOFOCUS 0x00008000` (строка 1767).
pub const MB_NOFOCUS: u32 = 0x00008000;
/// C: `#define MB_MISCMASK 0x0000C000` (строка 1768).
pub const MB_MISCMASK: u32 = 0x0000C000;
/// C: `#define MB_SETFOREGROUND 0x00010000` (строка 1770).
pub const MB_SETFOREGROUND: u32 = 0x00010000;
/// C: `#define MB_DEFAULT_DESKTOP_ONLY 0x00020000` (строка 1771).
pub const MB_DEFAULT_DESKTOP_ONLY: u32 = 0x00020000;
/// C: `#define MB_SERVICE_NOTIFICATION 0x00040000` (строка 1772).
pub const MB_SERVICE_NOTIFICATION: u32 = 0x00040000;
/// C: `#define MB_TOPMOST 0x00040000` (строка 1773).
pub const MB_TOPMOST: u32 = 0x00040000;
/// C: `#define MB_RIGHT 0x00080000` (строка 1774).
pub const MB_RIGHT: u32 = 0x00080000;
/// C: `#define MB_RTLREADING 0x00100000` (строка 1775).
pub const MB_RTLREADING: u32 = 0x00100000;
/// C: `#define HELPINFO_WINDOW 0x0001` (строка 1777).
pub const HELPINFO_WINDOW: u32 = 0x0001;
/// C: `#define HELPINFO_MENUITEM 0x0002` (строка 1778).
pub const HELPINFO_MENUITEM: u32 = 0x0002;
/// C: `typedef struct ... } HELPINFO` (строки 1781–1789).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HELPINFO {
    pub cbSize: UINT,
    pub iContextType: INT,
    pub iCtrlId: INT,
    pub hItemHandle: HANDLE,
    pub dwContextId: DWORD,
    pub MousePos: POINT,
}
/// C: `*LPHELPINFO`.
pub type LPHELPINFO = *mut HELPINFO;
/// C: `typedef void CALLBACK (*MSGBOXCALLBACK)(LPHELPINFO lpHelpInfo);` (строка 1791).
pub type MSGBOXCALLBACK = Option<extern "system" fn(LPHELPINFO) -> VOID>;
/// C: `typedef struct ... } MSGBOXPARAMSA` (строки 1793–1805).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MSGBOXPARAMSA {
    pub cbSize: UINT,
    pub hwndOwner: HWND,
    pub hInstance: HINSTANCE,
    pub lpszText: LPCSTR,
    pub lpszCaption: LPCSTR,
    pub dwStyle: DWORD,
    pub lpszIcon: LPCSTR,
    pub dwContextHelpId: DWORD,
    pub lpfnMsgBoxCallback: MSGBOXCALLBACK,
    pub dwLanguageId: DWORD,
}
/// C: `*LPMSGBOXPARAMSA`.
pub type LPMSGBOXPARAMSA = *mut MSGBOXPARAMSA;
/// C: `typedef struct ... } MSGBOXPARAMSW` (строки 1807–1819).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MSGBOXPARAMSW {
    pub cbSize: UINT,
    pub hwndOwner: HWND,
    pub hInstance: HINSTANCE,
    pub lpszText: LPCWSTR,
    pub lpszCaption: LPCWSTR,
    pub dwStyle: DWORD,
    pub lpszIcon: LPCWSTR,
    pub dwContextHelpId: DWORD,
    pub lpfnMsgBoxCallback: MSGBOXCALLBACK,
    pub dwLanguageId: DWORD,
}
/// C: `*LPMSGBOXPARAMSW`.
pub type LPMSGBOXPARAMSW = *mut MSGBOXPARAMSW;
/// C: `DECL_WINELIB_TYPE_AW(MSGBOXPARAMS)` — generic-имя = A-вариант (см. шапку).
pub type MSGBOXPARAMS = MSGBOXPARAMSA;
/// C: `DECL_WINELIB_TYPE_AW(LPMSGBOXPARAMS)` — generic-имя = A-вариант (см. шапку).
pub type LPMSGBOXPARAMS = LPMSGBOXPARAMSA;

// =====================================================================
// NUMBERFMT*/CURRENCYFMT*, MONITORINFO/MONITORENUMPROC, DLGTEMPLATE* (строки оригинала ~1824+)
// =====================================================================

/// C: `typedef struct `struct numberfmt32a`, ... } NUMBERFMTA` (строки 1824–1831).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NUMBERFMTA {
    pub NumDigits: UINT,
    pub LeadingZero: UINT,
    pub Grouping: UINT,
    pub lpDecimalSep: LPCSTR,
    pub lpThousandSep: LPCSTR,
    pub NegativeOrder: UINT,
}
/// C: `typedef struct `struct numberfmt32w`, ... } NUMBERFMTW` (строки 1833–1840).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NUMBERFMTW {
    pub NumDigits: UINT,
    pub LeadingZero: UINT,
    pub Grouping: UINT,
    pub lpDecimalSep: LPCWSTR,
    pub lpThousandSep: LPCWSTR,
    pub NegativeOrder: UINT,
}
/// C: `typedef struct `struct currencyfmt32a`, ... } CURRENCYFMTA` (строки 1842–1852).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CURRENCYFMTA {
    pub NumDigits: UINT,
    pub LeadingZero: UINT,
    pub Grouping: UINT,
    pub lpDecimalSep: LPCSTR,
    pub lpThousandSep: LPCSTR,
    pub NegativeOrder: UINT,
    pub PositiveOrder: UINT,
    pub lpCurrencySymbol: LPCSTR,
}
/// C: `typedef struct `struct currencyfmt32w`, ... } CURRENCYFMTW` (строки 1854–1864).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CURRENCYFMTW {
    pub NumDigits: UINT,
    pub LeadingZero: UINT,
    pub Grouping: UINT,
    pub lpDecimalSep: LPCWSTR,
    pub lpThousandSep: LPCWSTR,
    pub NegativeOrder: UINT,
    pub PositiveOrder: UINT,
    pub lpCurrencySymbol: LPCWSTR,
}
/// C: `#define MONITOR_DEFAULTTONULL 0x00000000` (строка 1866).
pub const MONITOR_DEFAULTTONULL: u32 = 0x00000000;
/// C: `#define MONITOR_DEFAULTTOPRIMARY 0x00000001` (строка 1867).
pub const MONITOR_DEFAULTTOPRIMARY: u32 = 0x00000001;
/// C: `#define MONITOR_DEFAULTTONEAREST 0x00000002` (строка 1868).
pub const MONITOR_DEFAULTTONEAREST: u32 = 0x00000002;
/// C: `#define MONITORINFOF_PRIMARY 0x00000001` (строка 1870).
pub const MONITORINFOF_PRIMARY: u32 = 0x00000001;
/// C: `typedef struct `struct tagMONITORINFO`, ... } MONITORINFO` (строки 1872–1878).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MONITORINFO {
    pub cbSize: DWORD,
    pub rcMonitor: RECT,
    pub rcWork: RECT,
    pub dwFlags: DWORD,
}
/// C: `*LPMONITORINFO`.
pub type LPMONITORINFO = *mut MONITORINFO;
/// C: `typedef WIN_BOOL  CALLBACK (*MONITORENUMPROC)(HMONITOR,HDC,LPRECT,LPARAM);` (строка 1881).
pub type MONITORENUMPROC = Option<extern "system" fn(HMONITOR, HDC, LPRECT, LPARAM) -> WIN_BOOL>;
/// C: `typedef struct `struct tagDLGTEMPLATE`, ... } DLGTEMPLATE` (строки 1885–1894).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DLGTEMPLATE {
    pub style: DWORD,
    pub dwExtendedStyle: DWORD,
    pub cdit: WORD,
    pub x: SHORT,
    pub y: SHORT,
    pub cx: SHORT,
    pub cy: SHORT,
}
/// C: `typedef DLGTEMPLATE *LPDLGTEMPLATEA;` (строка 1896).
pub type LPDLGTEMPLATEA = *mut DLGTEMPLATE;
/// C: `typedef DLGTEMPLATE *LPDLGTEMPLATEW;` (строка 1897).
pub type LPDLGTEMPLATEW = *mut DLGTEMPLATE;
/// C: `#define LPDLGTEMPLATE WINELIB_NAME_AW(LPDLGTEMPLATE)` — generic-имя = A-вариант (см. шапку).
pub type LPDLGTEMPLATE = LPDLGTEMPLATEA;
/// C: `typedef const DLGTEMPLATE *LPCDLGTEMPLATEA;` (строка 1899).
pub type LPCDLGTEMPLATEA = *const DLGTEMPLATE;
/// C: `typedef const DLGTEMPLATE *LPCDLGTEMPLATEW;` (строка 1900).
pub type LPCDLGTEMPLATEW = *const DLGTEMPLATE;
/// C: `#define LPCDLGTEMPLATE WINELIB_NAME_AW(LPCDLGTEMPLATE)` — generic-имя = A-вариант (см. шапку).
pub type LPCDLGTEMPLATE = LPCDLGTEMPLATEA;
/// C: `typedef struct `struct tagDLGITEMTEMPLATE`, ... } DLGITEMTEMPLATE` (строки 1903–1912).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DLGITEMTEMPLATE {
    pub style: DWORD,
    pub dwExtendedStyle: DWORD,
    pub x: SHORT,
    pub y: SHORT,
    pub cx: SHORT,
    pub cy: SHORT,
    pub id: WORD,
}
/// C: `typedef DLGITEMTEMPLATE *LPDLGITEMTEMPLATEA;` (строка 1914).
pub type LPDLGITEMTEMPLATEA = *mut DLGITEMTEMPLATE;
/// C: `typedef DLGITEMTEMPLATE *LPDLGITEMTEMPLATEW;` (строка 1915).
pub type LPDLGITEMTEMPLATEW = *mut DLGITEMTEMPLATE;
/// C: `#define LPDLGITEMTEMPLATE WINELIB_NAME_AW(LPDLGITEMTEMPLATE)` — generic-имя = A-вариант (см. шапку).
pub type LPDLGITEMTEMPLATE = LPDLGITEMTEMPLATEA;
/// C: `typedef const DLGITEMTEMPLATE *LPCDLGITEMTEMPLATEA;` (строка 1917).
pub type LPCDLGITEMTEMPLATEA = *const DLGITEMTEMPLATE;
/// C: `typedef const DLGITEMTEMPLATE *LPCDLGITEMTEMPLATEW;` (строка 1918).
pub type LPCDLGITEMTEMPLATEW = *const DLGITEMTEMPLATE;
/// C: `#define LPCDLGITEMTEMPLATE WINELIB_NAME_AW(LPCDLGITEMTEMPLATE)` — generic-имя = A-вариант (см. шапку).
pub type LPCDLGITEMTEMPLATE = LPCDLGITEMTEMPLATEA;

// =====================================================================
// CBT-хуки, MOD_*, IDHOT_*, KEYEVENTF_*, MOUSEEVENTF_*, EW*/EWX_*, SLE_*, IDI_*/IDC_* ресурсы (строки оригинала ~1923+)
// =====================================================================

/// C: `#define HCBT_MOVESIZE 0` (строка 1923).
pub const HCBT_MOVESIZE: u32 = 0;
/// C: `#define HCBT_MINMAX 1` (строка 1924).
pub const HCBT_MINMAX: u32 = 1;
/// C: `#define HCBT_QS 2` (строка 1925).
pub const HCBT_QS: u32 = 2;
/// C: `#define HCBT_CREATEWND 3` (строка 1926).
pub const HCBT_CREATEWND: u32 = 3;
/// C: `#define HCBT_DESTROYWND 4` (строка 1927).
pub const HCBT_DESTROYWND: u32 = 4;
/// C: `#define HCBT_ACTIVATE 5` (строка 1928).
pub const HCBT_ACTIVATE: u32 = 5;
/// C: `#define HCBT_CLICKSKIPPED 6` (строка 1929).
pub const HCBT_CLICKSKIPPED: u32 = 6;
/// C: `#define HCBT_KEYSKIPPED 7` (строка 1930).
pub const HCBT_KEYSKIPPED: u32 = 7;
/// C: `#define HCBT_SYSCOMMAND 8` (строка 1931).
pub const HCBT_SYSCOMMAND: u32 = 8;
/// C: `#define HCBT_SETFOCUS 9` (строка 1932).
pub const HCBT_SETFOCUS: u32 = 9;
/// C: `typedef struct ... } CBT_CREATEWNDA` (строки 1936–1940).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CBT_CREATEWNDA {
    pub lpcs: *mut CREATESTRUCTA,
    pub hwndInsertAfter: HWND,
}
/// C: `*LPCBT_CREATEWNDA`.
pub type LPCBT_CREATEWNDA = *mut CBT_CREATEWNDA;
/// C: `typedef struct ... } CBT_CREATEWNDW` (строки 1942–1946).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CBT_CREATEWNDW {
    pub lpcs: *mut CREATESTRUCTW,
    pub hwndInsertAfter: HWND,
}
/// C: `*LPCBT_CREATEWNDW`.
pub type LPCBT_CREATEWNDW = *mut CBT_CREATEWNDW;
/// C: `DECL_WINELIB_TYPE_AW(CBT_CREATEWND)` — generic-имя = A-вариант (см. шапку).
pub type CBT_CREATEWND = CBT_CREATEWNDA;
/// C: `DECL_WINELIB_TYPE_AW(LPCBT_CREATEWND)` — generic-имя = A-вариант (см. шапку).
pub type LPCBT_CREATEWND = LPCBT_CREATEWNDA;
/// C: `typedef struct ... } CBTACTIVATESTRUCT` (строки 1951–1955).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CBTACTIVATESTRUCT {
    pub fMouse: WIN_BOOL,
    pub hWndActive: HWND,
}
/// C: `*LPCBTACTIVATESTRUCT`.
pub type LPCBTACTIVATESTRUCT = *mut CBTACTIVATESTRUCT;
/// C: `#define MOD_ALT 0x0001` (строка 1959).
pub const MOD_ALT: u32 = 0x0001;
/// C: `#define MOD_CONTROL 0x0002` (строка 1960).
pub const MOD_CONTROL: u32 = 0x0002;
/// C: `#define MOD_SHIFT 0x0004` (строка 1961).
pub const MOD_SHIFT: u32 = 0x0004;
/// C: `#define MOD_WIN 0x0008` (строка 1962).
pub const MOD_WIN: u32 = 0x0008;
/// C: `#define IDHOT_SNAPWINDOW (-1)` (строка 1965).
pub const IDHOT_SNAPWINDOW: i32 = -1;
/// C: `#define IDHOT_SNAPDESKTOP (-2)` (строка 1966).
pub const IDHOT_SNAPDESKTOP: i32 = -2;
/// C: `#define KEYEVENTF_EXTENDEDKEY 0x0001` (строка 1969).
pub const KEYEVENTF_EXTENDEDKEY: u32 = 0x0001;
/// C: `#define KEYEVENTF_KEYUP 0x0002` (строка 1970).
pub const KEYEVENTF_KEYUP: u32 = 0x0002;
/// C: `#define KEYEVENTF_WINE_FORCEEXTENDED 0x8000` (строка 1971).
pub const KEYEVENTF_WINE_FORCEEXTENDED: u32 = 0x8000;
/// C: `#define MOUSEEVENTF_MOVE 0x0001` (строка 1974).
pub const MOUSEEVENTF_MOVE: u32 = 0x0001;
/// C: `#define MOUSEEVENTF_LEFTDOWN 0x0002` (строка 1975).
pub const MOUSEEVENTF_LEFTDOWN: u32 = 0x0002;
/// C: `#define MOUSEEVENTF_LEFTUP 0x0004` (строка 1976).
pub const MOUSEEVENTF_LEFTUP: u32 = 0x0004;
/// C: `#define MOUSEEVENTF_RIGHTDOWN 0x0008` (строка 1977).
pub const MOUSEEVENTF_RIGHTDOWN: u32 = 0x0008;
/// C: `#define MOUSEEVENTF_RIGHTUP 0x0010` (строка 1978).
pub const MOUSEEVENTF_RIGHTUP: u32 = 0x0010;
/// C: `#define MOUSEEVENTF_MIDDLEDOWN 0x0020` (строка 1979).
pub const MOUSEEVENTF_MIDDLEDOWN: u32 = 0x0020;
/// C: `#define MOUSEEVENTF_MIDDLEUP 0x0040` (строка 1980).
pub const MOUSEEVENTF_MIDDLEUP: u32 = 0x0040;
/// C: `#define MOUSEEVENTF_WHEEL 0x0800` (строка 1981).
pub const MOUSEEVENTF_WHEEL: u32 = 0x0800;
/// C: `#define MOUSEEVENTF_ABSOLUTE 0x8000` (строка 1982).
pub const MOUSEEVENTF_ABSOLUTE: u32 = 0x8000;
/// C: `#define EW_RESTARTWINDOWS 0x0042` (строка 1985).
pub const EW_RESTARTWINDOWS: u32 = 0x0042;
/// C: `#define EW_REBOOTSYSTEM 0x0043` (строка 1986).
pub const EW_REBOOTSYSTEM: u32 = 0x0043;
/// C: `#define EW_EXITANDEXECAPP 0x0044` (строка 1987).
pub const EW_EXITANDEXECAPP: u32 = 0x0044;
/// C: `#define EWX_LOGOFF 0` (строка 1990).
pub const EWX_LOGOFF: u32 = 0;
/// C: `#define EWX_SHUTDOWN 1` (строка 1991).
pub const EWX_SHUTDOWN: u32 = 1;
/// C: `#define EWX_REBOOT 2` (строка 1992).
pub const EWX_REBOOT: u32 = 2;
/// C: `#define EWX_FORCE 4` (строка 1993).
pub const EWX_FORCE: u32 = 4;
/// C: `#define EWX_POWEROFF 8` (строка 1994).
pub const EWX_POWEROFF: u32 = 8;
/// C: `#define SLE_ERROR 0x00000001` (строка 1997).
pub const SLE_ERROR: u32 = 0x00000001;
/// C: `#define SLE_MINORERROR 0x00000002` (строка 1998).
pub const SLE_MINORERROR: u32 = 0x00000002;
/// C: `#define SLE_WARNING 0x00000003` (строка 1999).
pub const SLE_WARNING: u32 = 0x00000003;
/// C: `#define IDI_APPLICATIONA MAKEINTRESOURCEA(32512)` (строка 2002).
pub const IDI_APPLICATIONA: LPSTR = 32512 as LPSTR;
/// C: `#define IDI_APPLICATIONW MAKEINTRESOURCEW(32512)` (строка 2003).
pub const IDI_APPLICATIONW: LPWSTR = 32512 as LPWSTR;
/// C: `#define IDI_APPLICATION WINELIB_NAME_AW(IDI_APPLICATION)` (строка 2004).
pub const IDI_APPLICATION: LPSTR = IDI_APPLICATIONA;
/// C: `#define IDI_HANDA MAKEINTRESOURCEA(32513)` (строка 2005).
pub const IDI_HANDA: LPSTR = 32513 as LPSTR;
/// C: `#define IDI_HANDW MAKEINTRESOURCEW(32513)` (строка 2006).
pub const IDI_HANDW: LPWSTR = 32513 as LPWSTR;
/// C: `#define IDI_HAND WINELIB_NAME_AW(IDI_HAND)` (строка 2007).
pub const IDI_HAND: LPSTR = IDI_HANDA;
/// C: `#define IDI_QUESTIONA MAKEINTRESOURCEA(32514)` (строка 2008).
pub const IDI_QUESTIONA: LPSTR = 32514 as LPSTR;
/// C: `#define IDI_QUESTIONW MAKEINTRESOURCEW(32514)` (строка 2009).
pub const IDI_QUESTIONW: LPWSTR = 32514 as LPWSTR;
/// C: `#define IDI_QUESTION WINELIB_NAME_AW(IDI_QUESTION)` (строка 2010).
pub const IDI_QUESTION: LPSTR = IDI_QUESTIONA;
/// C: `#define IDI_EXCLAMATIONA MAKEINTRESOURCEA(32515)` (строка 2011).
pub const IDI_EXCLAMATIONA: LPSTR = 32515 as LPSTR;
/// C: `#define IDI_EXCLAMATIONW MAKEINTRESOURCEW(32515)` (строка 2012).
pub const IDI_EXCLAMATIONW: LPWSTR = 32515 as LPWSTR;
/// C: `#define IDI_EXCLAMATION WINELIB_NAME_AW(IDI_EXCLAMATION)` (строка 2013).
pub const IDI_EXCLAMATION: LPSTR = IDI_EXCLAMATIONA;
/// C: `#define IDI_ASTERISKA MAKEINTRESOURCEA(32516)` (строка 2014).
pub const IDI_ASTERISKA: LPSTR = 32516 as LPSTR;
/// C: `#define IDI_ASTERISKW MAKEINTRESOURCEW(32516)` (строка 2015).
pub const IDI_ASTERISKW: LPWSTR = 32516 as LPWSTR;
/// C: `#define IDI_ASTERISK WINELIB_NAME_AW(IDI_ASTERISK)` (строка 2016).
pub const IDI_ASTERISK: LPSTR = IDI_ASTERISKA;
/// C: `#define IDC_BUMMERA MAKEINTRESOURCEA(100)` (строка 2018).
pub const IDC_BUMMERA: LPSTR = 100 as LPSTR;
/// C: `#define IDC_BUMMERW MAKEINTRESOURCEW(100)` (строка 2019).
pub const IDC_BUMMERW: LPWSTR = 100 as LPWSTR;
/// C: `#define IDC_BUMMER WINELIB_NAME_AW(IDC_BUMMER)` (строка 2020).
pub const IDC_BUMMER: LPSTR = IDC_BUMMERA;
/// C: `#define IDC_ARROWA MAKEINTRESOURCEA(32512)` (строка 2021).
pub const IDC_ARROWA: LPSTR = 32512 as LPSTR;
/// C: `#define IDC_ARROWW MAKEINTRESOURCEW(32512)` (строка 2022).
pub const IDC_ARROWW: LPWSTR = 32512 as LPWSTR;
/// C: `#define IDC_ARROW WINELIB_NAME_AW(IDC_ARROW)` (строка 2023).
pub const IDC_ARROW: LPSTR = IDC_ARROWA;
/// C: `#define IDC_IBEAMA MAKEINTRESOURCEA(32513)` (строка 2024).
pub const IDC_IBEAMA: LPSTR = 32513 as LPSTR;
/// C: `#define IDC_IBEAMW MAKEINTRESOURCEW(32513)` (строка 2025).
pub const IDC_IBEAMW: LPWSTR = 32513 as LPWSTR;
/// C: `#define IDC_IBEAM WINELIB_NAME_AW(IDC_IBEAM)` (строка 2026).
pub const IDC_IBEAM: LPSTR = IDC_IBEAMA;
/// C: `#define IDC_WAITA MAKEINTRESOURCEA(32514)` (строка 2027).
pub const IDC_WAITA: LPSTR = 32514 as LPSTR;
/// C: `#define IDC_WAITW MAKEINTRESOURCEW(32514)` (строка 2028).
pub const IDC_WAITW: LPWSTR = 32514 as LPWSTR;
/// C: `#define IDC_WAIT WINELIB_NAME_AW(IDC_WAIT)` (строка 2029).
pub const IDC_WAIT: LPSTR = IDC_WAITA;
/// C: `#define IDC_CROSSA MAKEINTRESOURCEA(32515)` (строка 2030).
pub const IDC_CROSSA: LPSTR = 32515 as LPSTR;
/// C: `#define IDC_CROSSW MAKEINTRESOURCEW(32515)` (строка 2031).
pub const IDC_CROSSW: LPWSTR = 32515 as LPWSTR;
/// C: `#define IDC_CROSS WINELIB_NAME_AW(IDC_CROSS)` (строка 2032).
pub const IDC_CROSS: LPSTR = IDC_CROSSA;
/// C: `#define IDC_UPARROWA MAKEINTRESOURCEA(32516)` (строка 2033).
pub const IDC_UPARROWA: LPSTR = 32516 as LPSTR;
/// C: `#define IDC_UPARROWW MAKEINTRESOURCEW(32516)` (строка 2034).
pub const IDC_UPARROWW: LPWSTR = 32516 as LPWSTR;
/// C: `#define IDC_UPARROW WINELIB_NAME_AW(IDC_UPARROW)` (строка 2035).
pub const IDC_UPARROW: LPSTR = IDC_UPARROWA;
/// C: `#define IDC_SIZEA MAKEINTRESOURCEA(32640)` (строка 2036).
pub const IDC_SIZEA: LPSTR = 32640 as LPSTR;
/// C: `#define IDC_SIZEW MAKEINTRESOURCEW(32640)` (строка 2037).
pub const IDC_SIZEW: LPWSTR = 32640 as LPWSTR;
/// C: `#define IDC_SIZE WINELIB_NAME_AW(IDC_SIZE)` (строка 2038).
pub const IDC_SIZE: LPSTR = IDC_SIZEA;
/// C: `#define IDC_ICONA MAKEINTRESOURCEA(32641)` (строка 2039).
pub const IDC_ICONA: LPSTR = 32641 as LPSTR;
/// C: `#define IDC_ICONW MAKEINTRESOURCEW(32641)` (строка 2040).
pub const IDC_ICONW: LPWSTR = 32641 as LPWSTR;
/// C: `#define IDC_ICON WINELIB_NAME_AW(IDC_ICON)` (строка 2041).
pub const IDC_ICON: LPSTR = IDC_ICONA;
/// C: `#define IDC_SIZENWSEA MAKEINTRESOURCEA(32642)` (строка 2042).
pub const IDC_SIZENWSEA: LPSTR = 32642 as LPSTR;
/// C: `#define IDC_SIZENWSEW MAKEINTRESOURCEW(32642)` (строка 2043).
pub const IDC_SIZENWSEW: LPWSTR = 32642 as LPWSTR;
/// C: `#define IDC_SIZENWSE WINELIB_NAME_AW(IDC_SIZENWSE)` (строка 2044).
pub const IDC_SIZENWSE: LPSTR = IDC_SIZENWSEA;
/// C: `#define IDC_SIZENESWA MAKEINTRESOURCEA(32643)` (строка 2045).
pub const IDC_SIZENESWA: LPSTR = 32643 as LPSTR;
/// C: `#define IDC_SIZENESWW MAKEINTRESOURCEW(32643)` (строка 2046).
pub const IDC_SIZENESWW: LPWSTR = 32643 as LPWSTR;
/// C: `#define IDC_SIZENESW WINELIB_NAME_AW(IDC_SIZENESW)` (строка 2047).
pub const IDC_SIZENESW: LPSTR = IDC_SIZENESWA;
/// C: `#define IDC_SIZEWEA MAKEINTRESOURCEA(32644)` (строка 2048).
pub const IDC_SIZEWEA: LPSTR = 32644 as LPSTR;
/// C: `#define IDC_SIZEWEW MAKEINTRESOURCEW(32644)` (строка 2049).
pub const IDC_SIZEWEW: LPWSTR = 32644 as LPWSTR;
/// C: `#define IDC_SIZEWE WINELIB_NAME_AW(IDC_SIZEWE)` (строка 2050).
pub const IDC_SIZEWE: LPSTR = IDC_SIZEWEA;
/// C: `#define IDC_SIZENSA MAKEINTRESOURCEA(32645)` (строка 2051).
pub const IDC_SIZENSA: LPSTR = 32645 as LPSTR;
/// C: `#define IDC_SIZENSW MAKEINTRESOURCEW(32645)` (строка 2052).
pub const IDC_SIZENSW: LPWSTR = 32645 as LPWSTR;
/// C: `#define IDC_SIZENS WINELIB_NAME_AW(IDC_SIZENS)` (строка 2053).
pub const IDC_SIZENS: LPSTR = IDC_SIZENSA;
/// C: `#define IDC_SIZEALLA MAKEINTRESOURCEA(32646)` (строка 2054).
pub const IDC_SIZEALLA: LPSTR = 32646 as LPSTR;
/// C: `#define IDC_SIZEALLW MAKEINTRESOURCEW(32646)` (строка 2055).
pub const IDC_SIZEALLW: LPWSTR = 32646 as LPWSTR;
/// C: `#define IDC_SIZEALL WINELIB_NAME_AW(IDC_SIZEALL)` (строка 2056).
pub const IDC_SIZEALL: LPSTR = IDC_SIZEALLA;
/// C: `#define IDC_NOA MAKEINTRESOURCEA(32648)` (строка 2057).
pub const IDC_NOA: LPSTR = 32648 as LPSTR;
/// C: `#define IDC_NOW MAKEINTRESOURCEW(32648)` (строка 2058).
pub const IDC_NOW: LPWSTR = 32648 as LPWSTR;
/// C: `#define IDC_NO WINELIB_NAME_AW(IDC_NO)` (строка 2059).
pub const IDC_NO: LPSTR = IDC_NOA;
/// C: `#define IDC_APPSTARTINGA MAKEINTRESOURCEA(32650)` (строка 2060).
pub const IDC_APPSTARTINGA: LPSTR = 32650 as LPSTR;
/// C: `#define IDC_APPSTARTINGW MAKEINTRESOURCEW(32650)` (строка 2061).
pub const IDC_APPSTARTINGW: LPWSTR = 32650 as LPWSTR;
/// C: `#define IDC_APPSTARTING WINELIB_NAME_AW(IDC_APPSTARTING)` (строка 2062).
pub const IDC_APPSTARTING: LPSTR = IDC_APPSTARTINGA;
/// C: `#define IDC_HELPA MAKEINTRESOURCEA(32651)` (строка 2063).
pub const IDC_HELPA: LPSTR = 32651 as LPSTR;
/// C: `#define IDC_HELPW MAKEINTRESOURCEW(32651)` (строка 2064).
pub const IDC_HELPW: LPWSTR = 32651 as LPWSTR;
/// C: `#define IDC_HELP WINELIB_NAME_AW(IDC_HELP)` (строка 2065).
pub const IDC_HELP: LPSTR = IDC_HELPA;

// =====================================================================
// MNC_*, SPI_* (SystemParametersInfo), SPIF_* (строки оригинала ~2067+)
// =====================================================================

/// C: `#define MNC_IGNORE 0` (строка 2067).
pub const MNC_IGNORE: u32 = 0;
/// C: `#define MNC_CLOSE 1` (строка 2068).
pub const MNC_CLOSE: u32 = 1;
/// C: `#define MNC_EXECUTE 2` (строка 2069).
pub const MNC_EXECUTE: u32 = 2;
/// C: `#define MNC_SELECT 3` (строка 2070).
pub const MNC_SELECT: u32 = 3;
/// C: `#define SPI_GETBEEP 1` (строка 2074).
pub const SPI_GETBEEP: u32 = 1;
/// C: `#define SPI_SETBEEP 2` (строка 2075).
pub const SPI_SETBEEP: u32 = 2;
/// C: `#define SPI_GETMOUSE 3` (строка 2076).
pub const SPI_GETMOUSE: u32 = 3;
/// C: `#define SPI_SETMOUSE 4` (строка 2077).
pub const SPI_SETMOUSE: u32 = 4;
/// C: `#define SPI_GETBORDER 5` (строка 2078).
pub const SPI_GETBORDER: u32 = 5;
/// C: `#define SPI_SETBORDER 6` (строка 2079).
pub const SPI_SETBORDER: u32 = 6;
/// C: `#define SPI_GETKEYBOARDSPEED 10` (строка 2080).
pub const SPI_GETKEYBOARDSPEED: u32 = 10;
/// C: `#define SPI_SETKEYBOARDSPEED 11` (строка 2081).
pub const SPI_SETKEYBOARDSPEED: u32 = 11;
/// C: `#define SPI_LANGDRIVER 12` (строка 2082).
pub const SPI_LANGDRIVER: u32 = 12;
/// C: `#define SPI_ICONHORIZONTALSPACING 13` (строка 2083).
pub const SPI_ICONHORIZONTALSPACING: u32 = 13;
/// C: `#define SPI_GETSCREENSAVETIMEOUT 14` (строка 2084).
pub const SPI_GETSCREENSAVETIMEOUT: u32 = 14;
/// C: `#define SPI_SETSCREENSAVETIMEOUT 15` (строка 2085).
pub const SPI_SETSCREENSAVETIMEOUT: u32 = 15;
/// C: `#define SPI_GETSCREENSAVEACTIVE 16` (строка 2086).
pub const SPI_GETSCREENSAVEACTIVE: u32 = 16;
/// C: `#define SPI_SETSCREENSAVEACTIVE 17` (строка 2087).
pub const SPI_SETSCREENSAVEACTIVE: u32 = 17;
/// C: `#define SPI_GETGRIDGRANULARITY 18` (строка 2088).
pub const SPI_GETGRIDGRANULARITY: u32 = 18;
/// C: `#define SPI_SETGRIDGRANULARITY 19` (строка 2089).
pub const SPI_SETGRIDGRANULARITY: u32 = 19;
/// C: `#define SPI_SETDESKWALLPAPER 20` (строка 2090).
pub const SPI_SETDESKWALLPAPER: u32 = 20;
/// C: `#define SPI_SETDESKPATTERN 21` (строка 2091).
pub const SPI_SETDESKPATTERN: u32 = 21;
/// C: `#define SPI_GETKEYBOARDDELAY 22` (строка 2092).
pub const SPI_GETKEYBOARDDELAY: u32 = 22;
/// C: `#define SPI_SETKEYBOARDDELAY 23` (строка 2093).
pub const SPI_SETKEYBOARDDELAY: u32 = 23;
/// C: `#define SPI_ICONVERTICALSPACING 24` (строка 2094).
pub const SPI_ICONVERTICALSPACING: u32 = 24;
/// C: `#define SPI_GETICONTITLEWRAP 25` (строка 2095).
pub const SPI_GETICONTITLEWRAP: u32 = 25;
/// C: `#define SPI_SETICONTITLEWRAP 26` (строка 2096).
pub const SPI_SETICONTITLEWRAP: u32 = 26;
/// C: `#define SPI_GETMENUDROPALIGNMENT 27` (строка 2097).
pub const SPI_GETMENUDROPALIGNMENT: u32 = 27;
/// C: `#define SPI_SETMENUDROPALIGNMENT 28` (строка 2098).
pub const SPI_SETMENUDROPALIGNMENT: u32 = 28;
/// C: `#define SPI_SETDOUBLECLKWIDTH 29` (строка 2099).
pub const SPI_SETDOUBLECLKWIDTH: u32 = 29;
/// C: `#define SPI_SETDOUBLECLKHEIGHT 30` (строка 2100).
pub const SPI_SETDOUBLECLKHEIGHT: u32 = 30;
/// C: `#define SPI_GETICONTITLELOGFONT 31` (строка 2101).
pub const SPI_GETICONTITLELOGFONT: u32 = 31;
/// C: `#define SPI_SETDOUBLECLICKTIME 32` (строка 2102).
pub const SPI_SETDOUBLECLICKTIME: u32 = 32;
/// C: `#define SPI_SETMOUSEBUTTONSWAP 33` (строка 2103).
pub const SPI_SETMOUSEBUTTONSWAP: u32 = 33;
/// C: `#define SPI_SETICONTITLELOGFONT 34` (строка 2104).
pub const SPI_SETICONTITLELOGFONT: u32 = 34;
/// C: `#define SPI_GETFASTTASKSWITCH 35` (строка 2105).
pub const SPI_GETFASTTASKSWITCH: u32 = 35;
/// C: `#define SPI_SETFASTTASKSWITCH 36` (строка 2106).
pub const SPI_SETFASTTASKSWITCH: u32 = 36;
/// C: `#define SPI_SETDRAGFULLWINDOWS 37` (строка 2107).
pub const SPI_SETDRAGFULLWINDOWS: u32 = 37;
/// C: `#define SPI_GETDRAGFULLWINDOWS 38` (строка 2108).
pub const SPI_GETDRAGFULLWINDOWS: u32 = 38;
/// C: `#define SPI_GETFILTERKEYS 50` (строка 2110).
pub const SPI_GETFILTERKEYS: u32 = 50;
/// C: `#define SPI_SETFILTERKEYS 51` (строка 2111).
pub const SPI_SETFILTERKEYS: u32 = 51;
/// C: `#define SPI_GETTOGGLEKEYS 52` (строка 2112).
pub const SPI_GETTOGGLEKEYS: u32 = 52;
/// C: `#define SPI_SETTOGGLEKEYS 53` (строка 2113).
pub const SPI_SETTOGGLEKEYS: u32 = 53;
/// C: `#define SPI_GETMOUSEKEYS 54` (строка 2114).
pub const SPI_GETMOUSEKEYS: u32 = 54;
/// C: `#define SPI_SETMOUSEKEYS 55` (строка 2115).
pub const SPI_SETMOUSEKEYS: u32 = 55;
/// C: `#define SPI_GETSHOWSOUNDS 56` (строка 2116).
pub const SPI_GETSHOWSOUNDS: u32 = 56;
/// C: `#define SPI_SETSHOWSOUNDS 57` (строка 2117).
pub const SPI_SETSHOWSOUNDS: u32 = 57;
/// C: `#define SPI_GETSTICKYKEYS 58` (строка 2118).
pub const SPI_GETSTICKYKEYS: u32 = 58;
/// C: `#define SPI_SETSTICKYKEYS 59` (строка 2119).
pub const SPI_SETSTICKYKEYS: u32 = 59;
/// C: `#define SPI_GETACCESSTIMEOUT 60` (строка 2120).
pub const SPI_GETACCESSTIMEOUT: u32 = 60;
/// C: `#define SPI_SETACCESSTIMEOUT 61` (строка 2121).
pub const SPI_SETACCESSTIMEOUT: u32 = 61;
/// C: `#define SPI_GETSOUNDSENTRY 64` (строка 2123).
pub const SPI_GETSOUNDSENTRY: u32 = 64;
/// C: `#define SPI_SETSOUNDSENTRY 65` (строка 2124).
pub const SPI_SETSOUNDSENTRY: u32 = 65;
// дубль в оригинале: `#define SPI_SETDRAGFULLWINDOWS` повторно (строка 2127) — пропущен; первое определение выше.
// дубль в оригинале: `#define SPI_GETDRAGFULLWINDOWS` повторно (строка 2128) — пропущен; первое определение выше.
/// C: `#define SPI_GETNONCLIENTMETRICS 41` (строка 2129).
pub const SPI_GETNONCLIENTMETRICS: u32 = 41;
/// C: `#define SPI_SETNONCLIENTMETRICS 42` (строка 2130).
pub const SPI_SETNONCLIENTMETRICS: u32 = 42;
/// C: `#define SPI_GETMINIMIZEDMETRICS 43` (строка 2131).
pub const SPI_GETMINIMIZEDMETRICS: u32 = 43;
/// C: `#define SPI_SETMINIMIZEDMETRICS 44` (строка 2132).
pub const SPI_SETMINIMIZEDMETRICS: u32 = 44;
/// C: `#define SPI_GETICONMETRICS 45` (строка 2133).
pub const SPI_GETICONMETRICS: u32 = 45;
/// C: `#define SPI_SETICONMETRICS 46` (строка 2134).
pub const SPI_SETICONMETRICS: u32 = 46;
/// C: `#define SPI_SETWORKAREA 47` (строка 2135).
pub const SPI_SETWORKAREA: u32 = 47;
/// C: `#define SPI_GETWORKAREA 48` (строка 2136).
pub const SPI_GETWORKAREA: u32 = 48;
/// C: `#define SPI_SETPENWINDOWS 49` (строка 2137).
pub const SPI_SETPENWINDOWS: u32 = 49;
/// C: `#define SPI_GETSERIALKEYS 62` (строка 2139).
pub const SPI_GETSERIALKEYS: u32 = 62;
/// C: `#define SPI_SETSERIALKEYS 63` (строка 2140).
pub const SPI_SETSERIALKEYS: u32 = 63;
/// C: `#define SPI_GETHIGHCONTRAST 66` (строка 2141).
pub const SPI_GETHIGHCONTRAST: u32 = 66;
/// C: `#define SPI_SETHIGHCONTRAST 67` (строка 2142).
pub const SPI_SETHIGHCONTRAST: u32 = 67;
/// C: `#define SPI_GETKEYBOARDPREF 68` (строка 2143).
pub const SPI_GETKEYBOARDPREF: u32 = 68;
/// C: `#define SPI_SETKEYBOARDPREF 69` (строка 2144).
pub const SPI_SETKEYBOARDPREF: u32 = 69;
/// C: `#define SPI_GETSCREENREADER 70` (строка 2145).
pub const SPI_GETSCREENREADER: u32 = 70;
/// C: `#define SPI_SETSCREENREADER 71` (строка 2146).
pub const SPI_SETSCREENREADER: u32 = 71;
/// C: `#define SPI_GETANIMATION 72` (строка 2147).
pub const SPI_GETANIMATION: u32 = 72;
/// C: `#define SPI_SETANIMATION 73` (строка 2148).
pub const SPI_SETANIMATION: u32 = 73;
/// C: `#define SPI_GETFONTSMOOTHING 74` (строка 2149).
pub const SPI_GETFONTSMOOTHING: u32 = 74;
/// C: `#define SPI_SETFONTSMOOTHING 75` (строка 2150).
pub const SPI_SETFONTSMOOTHING: u32 = 75;
/// C: `#define SPI_SETDRAGWIDTH 76` (строка 2151).
pub const SPI_SETDRAGWIDTH: u32 = 76;
/// C: `#define SPI_SETDRAGHEIGHT 77` (строка 2152).
pub const SPI_SETDRAGHEIGHT: u32 = 77;
/// C: `#define SPI_SETHANDHELD 78` (строка 2153).
pub const SPI_SETHANDHELD: u32 = 78;
/// C: `#define SPI_GETLOWPOWERTIMEOUT 79` (строка 2154).
pub const SPI_GETLOWPOWERTIMEOUT: u32 = 79;
/// C: `#define SPI_GETPOWEROFFTIMEOUT 80` (строка 2155).
pub const SPI_GETPOWEROFFTIMEOUT: u32 = 80;
/// C: `#define SPI_SETLOWPOWERTIMEOUT 81` (строка 2156).
pub const SPI_SETLOWPOWERTIMEOUT: u32 = 81;
/// C: `#define SPI_SETPOWEROFFTIMEOUT 82` (строка 2157).
pub const SPI_SETPOWEROFFTIMEOUT: u32 = 82;
/// C: `#define SPI_GETLOWPOWERACTIVE 83` (строка 2158).
pub const SPI_GETLOWPOWERACTIVE: u32 = 83;
/// C: `#define SPI_GETPOWEROFFACTIVE 84` (строка 2159).
pub const SPI_GETPOWEROFFACTIVE: u32 = 84;
/// C: `#define SPI_SETLOWPOWERACTIVE 85` (строка 2160).
pub const SPI_SETLOWPOWERACTIVE: u32 = 85;
/// C: `#define SPI_SETPOWEROFFACTIVE 86` (строка 2161).
pub const SPI_SETPOWEROFFACTIVE: u32 = 86;
/// C: `#define SPI_SETCURSORS 87` (строка 2162).
pub const SPI_SETCURSORS: u32 = 87;
/// C: `#define SPI_SETICONS 88` (строка 2163).
pub const SPI_SETICONS: u32 = 88;
/// C: `#define SPI_GETDEFAULTINPUTLANG 89` (строка 2164).
pub const SPI_GETDEFAULTINPUTLANG: u32 = 89;
/// C: `#define SPI_SETDEFAULTINPUTLANG 90` (строка 2165).
pub const SPI_SETDEFAULTINPUTLANG: u32 = 90;
/// C: `#define SPI_SETLANGTOGGLE 91` (строка 2166).
pub const SPI_SETLANGTOGGLE: u32 = 91;
/// C: `#define SPI_GETWINDOWSEXTENSION 92` (строка 2167).
pub const SPI_GETWINDOWSEXTENSION: u32 = 92;
/// C: `#define SPI_SETMOUSETRAILS 93` (строка 2168).
pub const SPI_SETMOUSETRAILS: u32 = 93;
/// C: `#define SPI_GETMOUSETRAILS 94` (строка 2169).
pub const SPI_GETMOUSETRAILS: u32 = 94;
/// C: `#define SPI_SETSCREENSAVERRUNNING 97` (строка 2170).
pub const SPI_SETSCREENSAVERRUNNING: u32 = 97;
/// C: `#define SPI_SCREENSAVERRUNNING SPI_SETSCREENSAVERRUNNING` (строка 2171).
pub const SPI_SCREENSAVERRUNNING: u32 = SPI_SETSCREENSAVERRUNNING;
/// C: `#define SPI_GETMOUSEHOVERWIDTH 98` (строка 2175).
pub const SPI_GETMOUSEHOVERWIDTH: u32 = 98;
/// C: `#define SPI_SETMOUSEHOVERWIDTH 99` (строка 2176).
pub const SPI_SETMOUSEHOVERWIDTH: u32 = 99;
/// C: `#define SPI_GETMOUSEHOVERHEIGHT 100` (строка 2177).
pub const SPI_GETMOUSEHOVERHEIGHT: u32 = 100;
/// C: `#define SPI_SETMOUSEHOVERHEIGHT 101` (строка 2178).
pub const SPI_SETMOUSEHOVERHEIGHT: u32 = 101;
/// C: `#define SPI_GETMOUSEHOVERTIME 102` (строка 2179).
pub const SPI_GETMOUSEHOVERTIME: u32 = 102;
/// C: `#define SPI_SETMOUSEHOVERTIME 103` (строка 2180).
pub const SPI_SETMOUSEHOVERTIME: u32 = 103;
/// C: `#define SPI_GETWHEELSCROLLLINES 104` (строка 2181).
pub const SPI_GETWHEELSCROLLLINES: u32 = 104;
/// C: `#define SPI_SETWHEELSCROLLLINES 105` (строка 2182).
pub const SPI_SETWHEELSCROLLLINES: u32 = 105;
/// C: `#define SPI_GETSHOWIMEUI 110` (строка 2184).
pub const SPI_GETSHOWIMEUI: u32 = 110;
/// C: `#define SPI_SETSHOWIMEUI 111` (строка 2185).
pub const SPI_SETSHOWIMEUI: u32 = 111;
/// C: `#define SPI_GETMOUSESPEED 112` (строка 2188).
pub const SPI_GETMOUSESPEED: u32 = 112;
/// C: `#define SPI_SETMOUSESPEED 113` (строка 2189).
pub const SPI_SETMOUSESPEED: u32 = 113;
/// C: `#define SPI_GETSCREENSAVERRUNNING 114` (строка 2190).
pub const SPI_GETSCREENSAVERRUNNING: u32 = 114;
/// C: `#define SPI_GETACTIVEWINDOWTRACKING 0x1000` (строка 2192).
pub const SPI_GETACTIVEWINDOWTRACKING: u32 = 0x1000;
/// C: `#define SPI_SETACTIVEWINDOWTRACKING 0x1001` (строка 2193).
pub const SPI_SETACTIVEWINDOWTRACKING: u32 = 0x1001;
/// C: `#define SPI_GETMENUANIMATION 0x1002` (строка 2194).
pub const SPI_GETMENUANIMATION: u32 = 0x1002;
/// C: `#define SPI_SETMENUANIMATION 0x1003` (строка 2195).
pub const SPI_SETMENUANIMATION: u32 = 0x1003;
/// C: `#define SPI_GETCOMBOBOXANIMATION 0x1004` (строка 2196).
pub const SPI_GETCOMBOBOXANIMATION: u32 = 0x1004;
/// C: `#define SPI_SETCOMBOBOXANIMATION 0x1005` (строка 2197).
pub const SPI_SETCOMBOBOXANIMATION: u32 = 0x1005;
/// C: `#define SPI_GETLISTBOXSMOOTHSCROLLING 0x1006` (строка 2198).
pub const SPI_GETLISTBOXSMOOTHSCROLLING: u32 = 0x1006;
/// C: `#define SPI_SETLISTBOXSMOOTHSCROLLING 0x1007` (строка 2199).
pub const SPI_SETLISTBOXSMOOTHSCROLLING: u32 = 0x1007;
/// C: `#define SPI_GETGRADIENTCAPTIONS 0x1008` (строка 2200).
pub const SPI_GETGRADIENTCAPTIONS: u32 = 0x1008;
/// C: `#define SPI_SETGRADIENTCAPTIONS 0x1009` (строка 2201).
pub const SPI_SETGRADIENTCAPTIONS: u32 = 0x1009;
/// C: `#define SPI_GETMENUUNDERLINES 0x100A` (строка 2202).
pub const SPI_GETMENUUNDERLINES: u32 = 0x100A;
/// C: `#define SPI_SETMENUUNDERLINES 0x100B` (строка 2203).
pub const SPI_SETMENUUNDERLINES: u32 = 0x100B;
/// C: `#define SPI_GETACTIVEWNDTRKZORDER 0x100C` (строка 2204).
pub const SPI_GETACTIVEWNDTRKZORDER: u32 = 0x100C;
/// C: `#define SPI_SETACTIVEWNDTRKZORDER 0x100D` (строка 2205).
pub const SPI_SETACTIVEWNDTRKZORDER: u32 = 0x100D;
/// C: `#define SPI_GETHOTTRACKING 0x100E` (строка 2206).
pub const SPI_GETHOTTRACKING: u32 = 0x100E;
/// C: `#define SPI_SETHOTTRACKING 0x100F` (строка 2207).
pub const SPI_SETHOTTRACKING: u32 = 0x100F;
/// C: `#define SPI_GETFOREGROUNDLOCKTIMEOUT 0x2000` (строка 2208).
pub const SPI_GETFOREGROUNDLOCKTIMEOUT: u32 = 0x2000;
/// C: `#define SPI_SETFOREGROUNDLOCKTIMEOUT 0x2001` (строка 2209).
pub const SPI_SETFOREGROUNDLOCKTIMEOUT: u32 = 0x2001;
/// C: `#define SPI_GETACTIVEWNDTRKTIMEOUT 0x2002` (строка 2210).
pub const SPI_GETACTIVEWNDTRKTIMEOUT: u32 = 0x2002;
/// C: `#define SPI_SETACTIVEWNDTRKTIMEOUT 0x2003` (строка 2211).
pub const SPI_SETACTIVEWNDTRKTIMEOUT: u32 = 0x2003;
/// C: `#define SPI_GETFOREGROUNDFLASHCOUNT 0x2004` (строка 2212).
pub const SPI_GETFOREGROUNDFLASHCOUNT: u32 = 0x2004;
/// C: `#define SPI_SETFOREGROUNDFLASHCOUNT 0x2005` (строка 2213).
pub const SPI_SETFOREGROUNDFLASHCOUNT: u32 = 0x2005;
/// C: `#define SPIF_UPDATEINIFILE 1` (строка 2217).
pub const SPIF_UPDATEINIFILE: u32 = 1;
/// C: `#define SPIF_SENDWININICHANGE 2` (строка 2218).
pub const SPIF_SENDWININICHANGE: u32 = 2;
/// C: `#define SPIF_SENDCHANGE SPIF_SENDWININICHANGE` (строка 2219).
pub const SPIF_SENDCHANGE: u32 = SPIF_SENDWININICHANGE;

// =====================================================================
// WS_*/WS_EX_* стили окон, SW_*, CW_USEDEFAULT, CWP_*, PM_*, ShowWindow/SWP_*, HWND_*, MF_*/MFT_*/MFS_*, GMDI_* (строки оригинала ~2225+)
// =====================================================================

/// C: `#define WS_OVERLAPPED 0x00000000` (строка 2225).
pub const WS_OVERLAPPED: u32 = 0x00000000;
/// C: `#define WS_POPUP 0x80000000` (строка 2226).
pub const WS_POPUP: u32 = 0x80000000;
/// C: `#define WS_CHILD 0x40000000` (строка 2227).
pub const WS_CHILD: u32 = 0x40000000;
/// C: `#define WS_MINIMIZE 0x20000000` (строка 2228).
pub const WS_MINIMIZE: u32 = 0x20000000;
/// C: `#define WS_VISIBLE 0x10000000` (строка 2229).
pub const WS_VISIBLE: u32 = 0x10000000;
/// C: `#define WS_DISABLED 0x08000000` (строка 2230).
pub const WS_DISABLED: u32 = 0x08000000;
/// C: `#define WS_CLIPSIBLINGS 0x04000000` (строка 2231).
pub const WS_CLIPSIBLINGS: u32 = 0x04000000;
/// C: `#define WS_CLIPCHILDREN 0x02000000` (строка 2232).
pub const WS_CLIPCHILDREN: u32 = 0x02000000;
/// C: `#define WS_MAXIMIZE 0x01000000` (строка 2233).
pub const WS_MAXIMIZE: u32 = 0x01000000;
/// C: `#define WS_CAPTION 0x00C00000` (строка 2234).
pub const WS_CAPTION: u32 = 0x00C00000;
/// C: `#define WS_BORDER 0x00800000` (строка 2235).
pub const WS_BORDER: u32 = 0x00800000;
/// C: `#define WS_DLGFRAME 0x00400000` (строка 2236).
pub const WS_DLGFRAME: u32 = 0x00400000;
/// C: `#define WS_VSCROLL 0x00200000` (строка 2237).
pub const WS_VSCROLL: u32 = 0x00200000;
/// C: `#define WS_HSCROLL 0x00100000` (строка 2238).
pub const WS_HSCROLL: u32 = 0x00100000;
/// C: `#define WS_SYSMENU 0x00080000` (строка 2239).
pub const WS_SYSMENU: u32 = 0x00080000;
/// C: `#define WS_THICKFRAME 0x00040000` (строка 2240).
pub const WS_THICKFRAME: u32 = 0x00040000;
/// C: `#define WS_GROUP 0x00020000` (строка 2241).
pub const WS_GROUP: u32 = 0x00020000;
/// C: `#define WS_TABSTOP 0x00010000` (строка 2242).
pub const WS_TABSTOP: u32 = 0x00010000;
/// C: `#define WS_MINIMIZEBOX 0x00020000` (строка 2243).
pub const WS_MINIMIZEBOX: u32 = 0x00020000;
/// C: `#define WS_MAXIMIZEBOX 0x00010000` (строка 2244).
pub const WS_MAXIMIZEBOX: u32 = 0x00010000;
/// C: `#define WS_TILED WS_OVERLAPPED` (строка 2245).
pub const WS_TILED: u32 = WS_OVERLAPPED;
/// C: `#define WS_ICONIC WS_MINIMIZE` (строка 2246).
pub const WS_ICONIC: u32 = WS_MINIMIZE;
/// C: `#define WS_SIZEBOX WS_THICKFRAME` (строка 2247).
pub const WS_SIZEBOX: u32 = WS_THICKFRAME;
/// C: `#define WS_OVERLAPPEDWINDOW (WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_THICKFRAME| WS_MINIMIZEBOX | WS_MAXIMIZEBOX)` (строка 2248).
pub const WS_OVERLAPPEDWINDOW: u32 = (WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_THICKFRAME| WS_MINIMIZEBOX | WS_MAXIMIZEBOX);
/// C: `#define WS_POPUPWINDOW (WS_POPUP | WS_BORDER | WS_SYSMENU)` (строка 2249).
pub const WS_POPUPWINDOW: u32 = (WS_POPUP | WS_BORDER | WS_SYSMENU);
/// C: `#define WS_CHILDWINDOW (WS_CHILD)` (строка 2250).
pub const WS_CHILDWINDOW: u32 = (WS_CHILD);
/// C: `#define WS_TILEDWINDOW (WS_OVERLAPPEDWINDOW)` (строка 2251).
pub const WS_TILEDWINDOW: u32 = (WS_OVERLAPPEDWINDOW);
/// C: `#define WS_EX_DLGMODALFRAME 0x00000001` (строка 2254).
pub const WS_EX_DLGMODALFRAME: u32 = 0x00000001;
/// C: `#define WS_EX_DRAGDETECT 0x00000002` (строка 2255).
pub const WS_EX_DRAGDETECT: u32 = 0x00000002;
/// C: `#define WS_EX_NOPARENTNOTIFY 0x00000004` (строка 2256).
pub const WS_EX_NOPARENTNOTIFY: u32 = 0x00000004;
/// C: `#define WS_EX_TOPMOST 0x00000008` (строка 2257).
pub const WS_EX_TOPMOST: u32 = 0x00000008;
/// C: `#define WS_EX_ACCEPTFILES 0x00000010` (строка 2258).
pub const WS_EX_ACCEPTFILES: u32 = 0x00000010;
/// C: `#define WS_EX_TRANSPARENT 0x00000020` (строка 2259).
pub const WS_EX_TRANSPARENT: u32 = 0x00000020;
/// C: `#define WS_EX_MDICHILD 0x00000040` (строка 2262).
pub const WS_EX_MDICHILD: u32 = 0x00000040;
/// C: `#define WS_EX_TOOLWINDOW 0x00000080` (строка 2263).
pub const WS_EX_TOOLWINDOW: u32 = 0x00000080;
/// C: `#define WS_EX_WINDOWEDGE 0x00000100` (строка 2264).
pub const WS_EX_WINDOWEDGE: u32 = 0x00000100;
/// C: `#define WS_EX_CLIENTEDGE 0x00000200` (строка 2265).
pub const WS_EX_CLIENTEDGE: u32 = 0x00000200;
/// C: `#define WS_EX_CONTEXTHELP 0x00000400` (строка 2266).
pub const WS_EX_CONTEXTHELP: u32 = 0x00000400;
/// C: `#define WS_EX_RIGHT 0x00001000` (строка 2267).
pub const WS_EX_RIGHT: u32 = 0x00001000;
/// C: `#define WS_EX_LEFT 0x00000000` (строка 2268).
pub const WS_EX_LEFT: u32 = 0x00000000;
/// C: `#define WS_EX_RTLREADING 0x00002000` (строка 2269).
pub const WS_EX_RTLREADING: u32 = 0x00002000;
/// C: `#define WS_EX_LTRREADING 0x00000000` (строка 2270).
pub const WS_EX_LTRREADING: u32 = 0x00000000;
/// C: `#define WS_EX_LEFTSCROLLBAR 0x00004000` (строка 2271).
pub const WS_EX_LEFTSCROLLBAR: u32 = 0x00004000;
/// C: `#define WS_EX_RIGHTSCROLLBAR 0x00000000` (строка 2272).
pub const WS_EX_RIGHTSCROLLBAR: u32 = 0x00000000;
/// C: `#define WS_EX_CONTROLPARENT 0x00010000` (строка 2273).
pub const WS_EX_CONTROLPARENT: u32 = 0x00010000;
/// C: `#define WS_EX_STATICEDGE 0x00020000` (строка 2274).
pub const WS_EX_STATICEDGE: u32 = 0x00020000;
/// C: `#define WS_EX_APPWINDOW 0x00040000` (строка 2275).
pub const WS_EX_APPWINDOW: u32 = 0x00040000;
/// C: `#define WS_EX_OVERLAPPEDWINDOW (WS_EX_WINDOWEDGE|WS_EX_CLIENTEDGE)` (строка 2277).
pub const WS_EX_OVERLAPPEDWINDOW: u32 = (WS_EX_WINDOWEDGE|WS_EX_CLIENTEDGE);
/// C: `#define WS_EX_PALETTEWINDOW (WS_EX_WINDOWEDGE|WS_EX_TOOLWINDOW|WS_EX_TOPMOST)` (строка 2278).
pub const WS_EX_PALETTEWINDOW: u32 = (WS_EX_WINDOWEDGE|WS_EX_TOOLWINDOW|WS_EX_TOPMOST);
/// C: `#define WS_EX_TRAYWINDOW 0x80000000` (строка 2281).
pub const WS_EX_TRAYWINDOW: u32 = 0x80000000;
/// C: `#define SW_SCROLLCHILDREN 0x0001` (строка 2284).
pub const SW_SCROLLCHILDREN: u32 = 0x0001;
/// C: `#define SW_INVALIDATE 0x0002` (строка 2285).
pub const SW_INVALIDATE: u32 = 0x0002;
/// C: `#define SW_ERASE 0x0004` (строка 2286).
pub const SW_ERASE: u32 = 0x0004;
/// C: `#define CW_USEDEFAULT ((INT)0x80000000)` (строка 2289).
pub const CW_USEDEFAULT: INT = -2147483648;
/// C: `#define CWP_ALL 0x0000` (строка 2292).
pub const CWP_ALL: u32 = 0x0000;
/// C: `#define CWP_SKIPINVISIBLE 0x0001` (строка 2293).
pub const CWP_SKIPINVISIBLE: u32 = 0x0001;
/// C: `#define CWP_SKIPDISABLED 0x0002` (строка 2294).
pub const CWP_SKIPDISABLED: u32 = 0x0002;
/// C: `#define CWP_SKIPTRANSPARENT 0x0004` (строка 2295).
pub const CWP_SKIPTRANSPARENT: u32 = 0x0004;
/// C: `#define PM_NOREMOVE 0x0000` (строка 2298).
pub const PM_NOREMOVE: u32 = 0x0000;
/// C: `#define PM_REMOVE 0x0001` (строка 2299).
pub const PM_REMOVE: u32 = 0x0001;
/// C: `#define PM_NOYIELD 0x0002` (строка 2300).
pub const PM_NOYIELD: u32 = 0x0002;
/// C: `#define SW_PARENTCLOSING 1` (строка 2303).
pub const SW_PARENTCLOSING: u32 = 1;
/// C: `#define SW_OTHERMAXIMIZED 2` (строка 2304).
pub const SW_OTHERMAXIMIZED: u32 = 2;
/// C: `#define SW_PARENTOPENING 3` (строка 2305).
pub const SW_PARENTOPENING: u32 = 3;
/// C: `#define SW_OTHERRESTORED 4` (строка 2306).
pub const SW_OTHERRESTORED: u32 = 4;
/// C: `#define SW_HIDE 0` (строка 2309).
pub const SW_HIDE: u32 = 0;
/// C: `#define SW_SHOWNORMAL 1` (строка 2310).
pub const SW_SHOWNORMAL: u32 = 1;
/// C: `#define SW_NORMAL 1` (строка 2311).
pub const SW_NORMAL: u32 = 1;
/// C: `#define SW_SHOWMINIMIZED 2` (строка 2312).
pub const SW_SHOWMINIMIZED: u32 = 2;
/// C: `#define SW_SHOWMAXIMIZED 3` (строка 2313).
pub const SW_SHOWMAXIMIZED: u32 = 3;
/// C: `#define SW_MAXIMIZE 3` (строка 2314).
pub const SW_MAXIMIZE: u32 = 3;
/// C: `#define SW_SHOWNOACTIVATE 4` (строка 2315).
pub const SW_SHOWNOACTIVATE: u32 = 4;
/// C: `#define SW_SHOW 5` (строка 2316).
pub const SW_SHOW: u32 = 5;
/// C: `#define SW_MINIMIZE 6` (строка 2317).
pub const SW_MINIMIZE: u32 = 6;
/// C: `#define SW_SHOWMINNOACTIVE 7` (строка 2318).
pub const SW_SHOWMINNOACTIVE: u32 = 7;
/// C: `#define SW_SHOWNA 8` (строка 2319).
pub const SW_SHOWNA: u32 = 8;
/// C: `#define SW_RESTORE 9` (строка 2320).
pub const SW_RESTORE: u32 = 9;
/// C: `#define SW_SHOWDEFAULT 10` (строка 2321).
pub const SW_SHOWDEFAULT: u32 = 10;
/// C: `#define SW_MAX 10` (строка 2322).
pub const SW_MAX: u32 = 10;
/// C: `#define SW_NORMALNA 0xCC` (строка 2323).
pub const SW_NORMALNA: u32 = 0xCC;
/// C: `#define SIZE_RESTORED 0` (строка 2326).
pub const SIZE_RESTORED: u32 = 0;
/// C: `#define SIZE_MINIMIZED 1` (строка 2327).
pub const SIZE_MINIMIZED: u32 = 1;
/// C: `#define SIZE_MAXIMIZED 2` (строка 2328).
pub const SIZE_MAXIMIZED: u32 = 2;
/// C: `#define SIZE_MAXSHOW 3` (строка 2329).
pub const SIZE_MAXSHOW: u32 = 3;
/// C: `#define SIZE_MAXHIDE 4` (строка 2330).
pub const SIZE_MAXHIDE: u32 = 4;
/// C: `#define SIZENORMAL SIZE_RESTORED` (строка 2331).
pub const SIZENORMAL: u32 = SIZE_RESTORED;
/// C: `#define SIZEICONIC SIZE_MINIMIZED` (строка 2332).
pub const SIZEICONIC: u32 = SIZE_MINIMIZED;
/// C: `#define SIZEFULLSCREEN SIZE_MAXIMIZED` (строка 2333).
pub const SIZEFULLSCREEN: u32 = SIZE_MAXIMIZED;
/// C: `#define SIZEZOOMSHOW SIZE_MAXSHOW` (строка 2334).
pub const SIZEZOOMSHOW: u32 = SIZE_MAXSHOW;
/// C: `#define SIZEZOOMHIDE SIZE_MAXHIDE` (строка 2335).
pub const SIZEZOOMHIDE: u32 = SIZE_MAXHIDE;
/// C: `#define SWP_NOSIZE 0x0001` (строка 2338).
pub const SWP_NOSIZE: u32 = 0x0001;
/// C: `#define SWP_NOMOVE 0x0002` (строка 2339).
pub const SWP_NOMOVE: u32 = 0x0002;
/// C: `#define SWP_NOZORDER 0x0004` (строка 2340).
pub const SWP_NOZORDER: u32 = 0x0004;
/// C: `#define SWP_NOREDRAW 0x0008` (строка 2341).
pub const SWP_NOREDRAW: u32 = 0x0008;
/// C: `#define SWP_NOACTIVATE 0x0010` (строка 2342).
pub const SWP_NOACTIVATE: u32 = 0x0010;
/// C: `#define SWP_FRAMECHANGED 0x0020` (строка 2343).
pub const SWP_FRAMECHANGED: u32 = 0x0020;
/// C: `#define SWP_SHOWWINDOW 0x0040` (строка 2344).
pub const SWP_SHOWWINDOW: u32 = 0x0040;
/// C: `#define SWP_HIDEWINDOW 0x0080` (строка 2345).
pub const SWP_HIDEWINDOW: u32 = 0x0080;
/// C: `#define SWP_NOCOPYBITS 0x0100` (строка 2346).
pub const SWP_NOCOPYBITS: u32 = 0x0100;
/// C: `#define SWP_NOOWNERZORDER 0x0200` (строка 2347).
pub const SWP_NOOWNERZORDER: u32 = 0x0200;
/// C: `#define SWP_DRAWFRAME SWP_FRAMECHANGED` (строка 2349).
pub const SWP_DRAWFRAME: u32 = SWP_FRAMECHANGED;
/// C: `#define SWP_NOREPOSITION SWP_NOOWNERZORDER` (строка 2350).
pub const SWP_NOREPOSITION: u32 = SWP_NOOWNERZORDER;
/// C: `#define SWP_NOSENDCHANGING 0x0400` (строка 2352).
pub const SWP_NOSENDCHANGING: u32 = 0x0400;
/// C: `#define SWP_DEFERERASE 0x2000` (строка 2353).
pub const SWP_DEFERERASE: u32 = 0x2000;
/// C: `#define SWP_ASYNCWINDOWPOS 0x4000` (строка 2354).
pub const SWP_ASYNCWINDOWPOS: u32 = 0x4000;
/// C: `#define HWND_DESKTOP ((HWND)0)` (строка 2356).
pub const HWND_DESKTOP: HWND = 0;
/// C: `#define HWND_BROADCAST ((HWND)0xffff)` (строка 2357).
pub const HWND_BROADCAST: HWND = 0xffff;
/// C: `#define HWND_TOP ((HWND)0)` (строка 2360).
pub const HWND_TOP: HWND = 0;
/// C: `#define HWND_BOTTOM ((HWND)1)` (строка 2361).
pub const HWND_BOTTOM: HWND = 1;
/// C: `#define HWND_TOPMOST ((HWND)-1)` (строка 2362).
pub const HWND_TOPMOST: HWND = 0xFFFF_FFFF;
/// C: `#define HWND_NOTOPMOST ((HWND)-2)` (строка 2363).
pub const HWND_NOTOPMOST: HWND = 0xFFFF_FFFE;
/// C: `#define MF_INSERT 0x0000` (строка 2365).
pub const MF_INSERT: u32 = 0x0000;
/// C: `#define MF_CHANGE 0x0080` (строка 2366).
pub const MF_CHANGE: u32 = 0x0080;
/// C: `#define MF_APPEND 0x0100` (строка 2367).
pub const MF_APPEND: u32 = 0x0100;
/// C: `#define MF_DELETE 0x0200` (строка 2368).
pub const MF_DELETE: u32 = 0x0200;
/// C: `#define MF_REMOVE 0x1000` (строка 2369).
pub const MF_REMOVE: u32 = 0x1000;
/// C: `#define MF_END 0x0080` (строка 2370).
pub const MF_END: u32 = 0x0080;
/// C: `#define MF_ENABLED 0x0000` (строка 2372).
pub const MF_ENABLED: u32 = 0x0000;
/// C: `#define MF_GRAYED 0x0001` (строка 2373).
pub const MF_GRAYED: u32 = 0x0001;
/// C: `#define MF_DISABLED 0x0002` (строка 2374).
pub const MF_DISABLED: u32 = 0x0002;
/// C: `#define MF_STRING 0x0000` (строка 2375).
pub const MF_STRING: u32 = 0x0000;
/// C: `#define MF_BITMAP 0x0004` (строка 2376).
pub const MF_BITMAP: u32 = 0x0004;
/// C: `#define MF_UNCHECKED 0x0000` (строка 2377).
pub const MF_UNCHECKED: u32 = 0x0000;
/// C: `#define MF_CHECKED 0x0008` (строка 2378).
pub const MF_CHECKED: u32 = 0x0008;
/// C: `#define MF_POPUP 0x0010` (строка 2379).
pub const MF_POPUP: u32 = 0x0010;
/// C: `#define MF_MENUBARBREAK 0x0020` (строка 2380).
pub const MF_MENUBARBREAK: u32 = 0x0020;
/// C: `#define MF_MENUBREAK 0x0040` (строка 2381).
pub const MF_MENUBREAK: u32 = 0x0040;
/// C: `#define MF_UNHILITE 0x0000` (строка 2382).
pub const MF_UNHILITE: u32 = 0x0000;
/// C: `#define MF_HILITE 0x0080` (строка 2383).
pub const MF_HILITE: u32 = 0x0080;
/// C: `#define MF_OWNERDRAW 0x0100` (строка 2384).
pub const MF_OWNERDRAW: u32 = 0x0100;
/// C: `#define MF_USECHECKBITMAPS 0x0200` (строка 2385).
pub const MF_USECHECKBITMAPS: u32 = 0x0200;
/// C: `#define MF_BYCOMMAND 0x0000` (строка 2386).
pub const MF_BYCOMMAND: u32 = 0x0000;
/// C: `#define MF_BYPOSITION 0x0400` (строка 2387).
pub const MF_BYPOSITION: u32 = 0x0400;
/// C: `#define MF_SEPARATOR 0x0800` (строка 2388).
pub const MF_SEPARATOR: u32 = 0x0800;
/// C: `#define MF_DEFAULT 0x1000` (строка 2389).
pub const MF_DEFAULT: u32 = 0x1000;
/// C: `#define MF_SYSMENU 0x2000` (строка 2390).
pub const MF_SYSMENU: u32 = 0x2000;
/// C: `#define MF_HELP 0x4000` (строка 2391).
pub const MF_HELP: u32 = 0x4000;
/// C: `#define MF_RIGHTJUSTIFY 0x4000` (строка 2392).
pub const MF_RIGHTJUSTIFY: u32 = 0x4000;
/// C: `#define MF_MOUSESELECT 0x8000` (строка 2393).
pub const MF_MOUSESELECT: u32 = 0x8000;
/// C: `#define MFT_STRING MF_STRING` (строка 2396).
pub const MFT_STRING: u32 = MF_STRING;
/// C: `#define MFT_BITMAP MF_BITMAP` (строка 2397).
pub const MFT_BITMAP: u32 = MF_BITMAP;
/// C: `#define MFT_MENUBARBREAK MF_MENUBARBREAK` (строка 2398).
pub const MFT_MENUBARBREAK: u32 = MF_MENUBARBREAK;
/// C: `#define MFT_MENUBREAK MF_MENUBREAK` (строка 2399).
pub const MFT_MENUBREAK: u32 = MF_MENUBREAK;
/// C: `#define MFT_OWNERDRAW MF_OWNERDRAW` (строка 2400).
pub const MFT_OWNERDRAW: u32 = MF_OWNERDRAW;
/// C: `#define MFT_RADIOCHECK 0x00000200` (строка 2401).
pub const MFT_RADIOCHECK: u32 = 0x00000200;
/// C: `#define MFT_SEPARATOR MF_SEPARATOR` (строка 2402).
pub const MFT_SEPARATOR: u32 = MF_SEPARATOR;
/// C: `#define MFT_RIGHTORDER 0x00002000` (строка 2403).
pub const MFT_RIGHTORDER: u32 = 0x00002000;
/// C: `#define MFT_RIGHTJUSTIFY MF_RIGHTJUSTIFY` (строка 2404).
pub const MFT_RIGHTJUSTIFY: u32 = MF_RIGHTJUSTIFY;
/// C: `#define MFS_GRAYED 0x00000003` (строка 2407).
pub const MFS_GRAYED: u32 = 0x00000003;
/// C: `#define MFS_DISABLED MFS_GRAYED` (строка 2408).
pub const MFS_DISABLED: u32 = MFS_GRAYED;
/// C: `#define MFS_CHECKED MF_CHECKED` (строка 2409).
pub const MFS_CHECKED: u32 = MF_CHECKED;
/// C: `#define MFS_HILITE MF_HILITE` (строка 2410).
pub const MFS_HILITE: u32 = MF_HILITE;
/// C: `#define MFS_ENABLED MF_ENABLED` (строка 2411).
pub const MFS_ENABLED: u32 = MF_ENABLED;
/// C: `#define MFS_UNCHECKED MF_UNCHECKED` (строка 2412).
pub const MFS_UNCHECKED: u32 = MF_UNCHECKED;
/// C: `#define MFS_UNHILITE MF_UNHILITE` (строка 2413).
pub const MFS_UNHILITE: u32 = MF_UNHILITE;
/// C: `#define MFS_DEFAULT MF_DEFAULT` (строка 2414).
pub const MFS_DEFAULT: u32 = MF_DEFAULT;
/// C: `#define MFS_MASK 0x0000108B` (строка 2415).
pub const MFS_MASK: u32 = 0x0000108B;
/// C: `#define MFS_HOTTRACKDRAWN 0x10000000` (строка 2416).
pub const MFS_HOTTRACKDRAWN: u32 = 0x10000000;
/// C: `#define MFS_CACHEDBMP 0x20000000` (строка 2417).
pub const MFS_CACHEDBMP: u32 = 0x20000000;
/// C: `#define MFS_BOTTOMGAPDROP 0x40000000` (строка 2418).
pub const MFS_BOTTOMGAPDROP: u32 = 0x40000000;
/// C: `#define MFS_TOPGAPDROP 0x80000000` (строка 2419).
pub const MFS_TOPGAPDROP: u32 = 0x80000000;
/// C: `#define MFS_GAPDROP 0xC0000000` (строка 2420).
pub const MFS_GAPDROP: u32 = 0xC0000000;
/// C: `#define GMDI_USEDISABLED 0x0001` (строка 2423).
pub const GMDI_USEDISABLED: u32 = 0x0001;
/// C: `#define GMDI_GOINTOPOPUPS 0x0002` (строка 2424).
pub const GMDI_GOINTOPOPUPS: u32 = 0x0002;

// =====================================================================
// DT_*/DC_*/DrawEdge/BF_*/DFC_*/DFCS_*/DST_*/DSS_*, DRAWITEMSTRUCT и родня (строки оригинала ~2426+)
// =====================================================================

/// C: `#define DT_TOP 0` (строка 2426).
pub const DT_TOP: u32 = 0;
/// C: `#define DT_LEFT 0` (строка 2427).
pub const DT_LEFT: u32 = 0;
/// C: `#define DT_CENTER 1` (строка 2428).
pub const DT_CENTER: u32 = 1;
/// C: `#define DT_RIGHT 2` (строка 2429).
pub const DT_RIGHT: u32 = 2;
/// C: `#define DT_VCENTER 4` (строка 2430).
pub const DT_VCENTER: u32 = 4;
/// C: `#define DT_BOTTOM 8` (строка 2431).
pub const DT_BOTTOM: u32 = 8;
/// C: `#define DT_WORDBREAK 16` (строка 2432).
pub const DT_WORDBREAK: u32 = 16;
/// C: `#define DT_SINGLELINE 32` (строка 2433).
pub const DT_SINGLELINE: u32 = 32;
/// C: `#define DT_EXPANDTABS 64` (строка 2434).
pub const DT_EXPANDTABS: u32 = 64;
/// C: `#define DT_TABSTOP 128` (строка 2435).
pub const DT_TABSTOP: u32 = 128;
/// C: `#define DT_NOCLIP 256` (строка 2436).
pub const DT_NOCLIP: u32 = 256;
/// C: `#define DT_EXTERNALLEADING 512` (строка 2437).
pub const DT_EXTERNALLEADING: u32 = 512;
/// C: `#define DT_CALCRECT 1024` (строка 2438).
pub const DT_CALCRECT: u32 = 1024;
/// C: `#define DT_NOPREFIX 2048` (строка 2439).
pub const DT_NOPREFIX: u32 = 2048;
/// C: `#define DT_INTERNAL 4096` (строка 2440).
pub const DT_INTERNAL: u32 = 4096;
/// C: `#define DC_ACTIVE 0x0001` (строка 2443).
pub const DC_ACTIVE: u32 = 0x0001;
/// C: `#define DC_SMALLCAP 0x0002` (строка 2444).
pub const DC_SMALLCAP: u32 = 0x0002;
/// C: `#define DC_ICON 0x0004` (строка 2445).
pub const DC_ICON: u32 = 0x0004;
/// C: `#define DC_TEXT 0x0008` (строка 2446).
pub const DC_TEXT: u32 = 0x0008;
/// C: `#define DC_INBUTTON 0x0010` (строка 2447).
pub const DC_INBUTTON: u32 = 0x0010;
/// C: `#define BDR_RAISEDOUTER 0x0001` (строка 2450).
pub const BDR_RAISEDOUTER: u32 = 0x0001;
/// C: `#define BDR_SUNKENOUTER 0x0002` (строка 2451).
pub const BDR_SUNKENOUTER: u32 = 0x0002;
/// C: `#define BDR_RAISEDINNER 0x0004` (строка 2452).
pub const BDR_RAISEDINNER: u32 = 0x0004;
/// C: `#define BDR_SUNKENINNER 0x0008` (строка 2453).
pub const BDR_SUNKENINNER: u32 = 0x0008;
/// C: `#define BDR_OUTER 0x0003` (строка 2455).
pub const BDR_OUTER: u32 = 0x0003;
/// C: `#define BDR_INNER 0x000c` (строка 2456).
pub const BDR_INNER: u32 = 0x000c;
/// C: `#define BDR_RAISED 0x0005` (строка 2457).
pub const BDR_RAISED: u32 = 0x0005;
/// C: `#define BDR_SUNKEN 0x000a` (строка 2458).
pub const BDR_SUNKEN: u32 = 0x000a;
/// C: `#define EDGE_RAISED (BDR_RAISEDOUTER | BDR_RAISEDINNER)` (строка 2460).
pub const EDGE_RAISED: u32 = (BDR_RAISEDOUTER | BDR_RAISEDINNER);
/// C: `#define EDGE_SUNKEN (BDR_SUNKENOUTER | BDR_SUNKENINNER)` (строка 2461).
pub const EDGE_SUNKEN: u32 = (BDR_SUNKENOUTER | BDR_SUNKENINNER);
/// C: `#define EDGE_ETCHED (BDR_SUNKENOUTER | BDR_RAISEDINNER)` (строка 2462).
pub const EDGE_ETCHED: u32 = (BDR_SUNKENOUTER | BDR_RAISEDINNER);
/// C: `#define EDGE_BUMP (BDR_RAISEDOUTER | BDR_SUNKENINNER)` (строка 2463).
pub const EDGE_BUMP: u32 = (BDR_RAISEDOUTER | BDR_SUNKENINNER);
/// C: `#define BF_LEFT 0x0001` (строка 2466).
pub const BF_LEFT: u32 = 0x0001;
/// C: `#define BF_TOP 0x0002` (строка 2467).
pub const BF_TOP: u32 = 0x0002;
/// C: `#define BF_RIGHT 0x0004` (строка 2468).
pub const BF_RIGHT: u32 = 0x0004;
/// C: `#define BF_BOTTOM 0x0008` (строка 2469).
pub const BF_BOTTOM: u32 = 0x0008;
/// C: `#define BF_DIAGONAL 0x0010` (строка 2470).
pub const BF_DIAGONAL: u32 = 0x0010;
/// C: `#define BF_MIDDLE 0x0800` (строка 2471).
pub const BF_MIDDLE: u32 = 0x0800;
/// C: `#define BF_SOFT 0x1000` (строка 2472).
pub const BF_SOFT: u32 = 0x1000;
/// C: `#define BF_ADJUST 0x2000` (строка 2473).
pub const BF_ADJUST: u32 = 0x2000;
/// C: `#define BF_FLAT 0x4000` (строка 2474).
pub const BF_FLAT: u32 = 0x4000;
/// C: `#define BF_MONO 0x8000` (строка 2475).
pub const BF_MONO: u32 = 0x8000;
/// C: `#define BF_TOPLEFT (BF_TOP | BF_LEFT)` (строка 2476).
pub const BF_TOPLEFT: u32 = (BF_TOP | BF_LEFT);
/// C: `#define BF_TOPRIGHT (BF_TOP | BF_RIGHT)` (строка 2477).
pub const BF_TOPRIGHT: u32 = (BF_TOP | BF_RIGHT);
/// C: `#define BF_BOTTOMLEFT (BF_BOTTOM | BF_LEFT)` (строка 2478).
pub const BF_BOTTOMLEFT: u32 = (BF_BOTTOM | BF_LEFT);
/// C: `#define BF_BOTTOMRIGHT (BF_BOTTOM | BF_RIGHT)` (строка 2479).
pub const BF_BOTTOMRIGHT: u32 = (BF_BOTTOM | BF_RIGHT);
/// C: `#define BF_RECT (BF_LEFT | BF_TOP | BF_RIGHT | BF_BOTTOM)` (строка 2480).
pub const BF_RECT: u32 = (BF_LEFT | BF_TOP | BF_RIGHT | BF_BOTTOM);
/// C: `#define BF_DIAGONAL_ENDTOPRIGHT (BF_DIAGONAL | BF_TOP | BF_RIGHT)` (строка 2481).
pub const BF_DIAGONAL_ENDTOPRIGHT: u32 = (BF_DIAGONAL | BF_TOP | BF_RIGHT);
/// C: `#define BF_DIAGONAL_ENDTOPLEFT (BF_DIAGONAL | BF_TOP | BF_LEFT)` (строка 2482).
pub const BF_DIAGONAL_ENDTOPLEFT: u32 = (BF_DIAGONAL | BF_TOP | BF_LEFT);
/// C: `#define BF_DIAGONAL_ENDBOTTOMLEFT (BF_DIAGONAL | BF_BOTTOM | BF_LEFT)` (строка 2483).
pub const BF_DIAGONAL_ENDBOTTOMLEFT: u32 = (BF_DIAGONAL | BF_BOTTOM | BF_LEFT);
/// C: `#define BF_DIAGONAL_ENDBOTTOMRIGHT (BF_DIAGONAL | BF_BOTTOM | BF_RIGHT)` (строка 2484).
pub const BF_DIAGONAL_ENDBOTTOMRIGHT: u32 = (BF_DIAGONAL | BF_BOTTOM | BF_RIGHT);
/// C: `#define DFC_CAPTION 1` (строка 2488).
pub const DFC_CAPTION: u32 = 1;
/// C: `#define DFC_MENU 2` (строка 2489).
pub const DFC_MENU: u32 = 2;
/// C: `#define DFC_SCROLL 3` (строка 2490).
pub const DFC_SCROLL: u32 = 3;
/// C: `#define DFC_BUTTON 4` (строка 2491).
pub const DFC_BUTTON: u32 = 4;
/// C: `#define DFCS_CAPTIONCLOSE 0x0000` (строка 2495).
pub const DFCS_CAPTIONCLOSE: u32 = 0x0000;
/// C: `#define DFCS_CAPTIONMIN 0x0001` (строка 2496).
pub const DFCS_CAPTIONMIN: u32 = 0x0001;
/// C: `#define DFCS_CAPTIONMAX 0x0002` (строка 2497).
pub const DFCS_CAPTIONMAX: u32 = 0x0002;
/// C: `#define DFCS_CAPTIONRESTORE 0x0003` (строка 2498).
pub const DFCS_CAPTIONRESTORE: u32 = 0x0003;
/// C: `#define DFCS_CAPTIONHELP 0x0004` (строка 2499).
pub const DFCS_CAPTIONHELP: u32 = 0x0004;
/// C: `#define DFCS_MENUARROW 0x0000` (строка 2501).
pub const DFCS_MENUARROW: u32 = 0x0000;
/// C: `#define DFCS_MENUCHECK 0x0001` (строка 2502).
pub const DFCS_MENUCHECK: u32 = 0x0001;
/// C: `#define DFCS_MENUBULLET 0x0002` (строка 2503).
pub const DFCS_MENUBULLET: u32 = 0x0002;
/// C: `#define DFCS_MENUARROWRIGHT 0x0004` (строка 2504).
pub const DFCS_MENUARROWRIGHT: u32 = 0x0004;
/// C: `#define DFCS_SCROLLUP 0x0000` (строка 2506).
pub const DFCS_SCROLLUP: u32 = 0x0000;
/// C: `#define DFCS_SCROLLDOWN 0x0001` (строка 2507).
pub const DFCS_SCROLLDOWN: u32 = 0x0001;
/// C: `#define DFCS_SCROLLLEFT 0x0002` (строка 2508).
pub const DFCS_SCROLLLEFT: u32 = 0x0002;
/// C: `#define DFCS_SCROLLRIGHT 0x0003` (строка 2509).
pub const DFCS_SCROLLRIGHT: u32 = 0x0003;
/// C: `#define DFCS_SCROLLCOMBOBOX 0x0005` (строка 2510).
pub const DFCS_SCROLLCOMBOBOX: u32 = 0x0005;
/// C: `#define DFCS_SCROLLSIZEGRIP 0x0008` (строка 2511).
pub const DFCS_SCROLLSIZEGRIP: u32 = 0x0008;
/// C: `#define DFCS_SCROLLSIZEGRIPRIGHT 0x0010` (строка 2512).
pub const DFCS_SCROLLSIZEGRIPRIGHT: u32 = 0x0010;
/// C: `#define DFCS_BUTTONCHECK 0x0000` (строка 2514).
pub const DFCS_BUTTONCHECK: u32 = 0x0000;
/// C: `#define DFCS_BUTTONRADIOIMAGE 0x0001` (строка 2515).
pub const DFCS_BUTTONRADIOIMAGE: u32 = 0x0001;
/// C: `#define DFCS_BUTTONRADIOMASK 0x0002` (строка 2516).
pub const DFCS_BUTTONRADIOMASK: u32 = 0x0002;
/// C: `#define DFCS_BUTTONRADIO 0x0004` (строка 2517).
pub const DFCS_BUTTONRADIO: u32 = 0x0004;
/// C: `#define DFCS_BUTTON3STATE 0x0008` (строка 2518).
pub const DFCS_BUTTON3STATE: u32 = 0x0008;
/// C: `#define DFCS_BUTTONPUSH 0x0010` (строка 2519).
pub const DFCS_BUTTONPUSH: u32 = 0x0010;
/// C: `#define DFCS_INACTIVE 0x0100` (строка 2523).
pub const DFCS_INACTIVE: u32 = 0x0100;
/// C: `#define DFCS_PUSHED 0x0200` (строка 2524).
pub const DFCS_PUSHED: u32 = 0x0200;
/// C: `#define DFCS_CHECKED 0x0400` (строка 2525).
pub const DFCS_CHECKED: u32 = 0x0400;
/// C: `#define DFCS_ADJUSTRECT 0x2000` (строка 2526).
pub const DFCS_ADJUSTRECT: u32 = 0x2000;
/// C: `#define DFCS_FLAT 0x4000` (строка 2527).
pub const DFCS_FLAT: u32 = 0x4000;
/// C: `#define DFCS_MONO 0x8000` (строка 2528).
pub const DFCS_MONO: u32 = 0x8000;
/// C: `#define DST_COMPLEX 0x0000` (строка 2531).
pub const DST_COMPLEX: u32 = 0x0000;
/// C: `#define DST_TEXT 0x0001` (строка 2532).
pub const DST_TEXT: u32 = 0x0001;
/// C: `#define DST_PREFIXTEXT 0x0002` (строка 2533).
pub const DST_PREFIXTEXT: u32 = 0x0002;
/// C: `#define DST_ICON 0x0003` (строка 2534).
pub const DST_ICON: u32 = 0x0003;
/// C: `#define DST_BITMAP 0x0004` (строка 2535).
pub const DST_BITMAP: u32 = 0x0004;
/// C: `#define DSS_NORMAL 0x0000` (строка 2538).
pub const DSS_NORMAL: u32 = 0x0000;
/// C: `#define DSS_UNION 0x0010` (строка 2539).
pub const DSS_UNION: u32 = 0x0010;
/// C: `#define DSS_DISABLED 0x0020` (строка 2540).
pub const DSS_DISABLED: u32 = 0x0020;
/// C: `#define DSS_DEFAULT 0x0040` (строка 2541).
pub const DSS_DEFAULT: u32 = 0x0040;
/// C: `#define DSS_MONO 0x0080` (строка 2542).
pub const DSS_MONO: u32 = 0x0080;
/// C: `#define DSS_RIGHT 0x8000` (строка 2543).
pub const DSS_RIGHT: u32 = 0x8000;
/// C: `typedef struct ... } DRAWITEMSTRUCT` (строки 2545–2556).
#[repr(C, packed)]
pub struct DRAWITEMSTRUCT {
    pub CtlType: UINT,
    pub CtlID: UINT,
    pub itemID: UINT,
    pub itemAction: UINT,
    pub itemState: UINT,
    pub hwndItem: HWND,
    pub hDC: HDC,
    pub rcItem: RECT,
    pub itemData: DWORD,
}
/// C: `*PDRAWITEMSTRUCT`.
pub type PDRAWITEMSTRUCT = *mut DRAWITEMSTRUCT;
/// C: `*LPDRAWITEMSTRUCT`.
pub type LPDRAWITEMSTRUCT = *mut DRAWITEMSTRUCT;
/// C: `typedef struct ... } MEASUREITEMSTRUCT` (строки 2559–2567).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MEASUREITEMSTRUCT {
    pub CtlType: UINT,
    pub CtlID: UINT,
    pub itemID: UINT,
    pub itemWidth: UINT,
    pub itemHeight: UINT,
    pub itemData: DWORD,
}
/// C: `*PMEASUREITEMSTRUCT`.
pub type PMEASUREITEMSTRUCT = *mut MEASUREITEMSTRUCT;
/// C: `*LPMEASUREITEMSTRUCT`.
pub type LPMEASUREITEMSTRUCT = *mut MEASUREITEMSTRUCT;
/// C: `typedef struct ... } DELETEITEMSTRUCT` (строки 2570–2577).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DELETEITEMSTRUCT {
    pub CtlType: UINT,
    pub CtlID: UINT,
    pub itemID: UINT,
    pub hwndItem: HWND,
    pub itemData: DWORD,
}
/// C: `*LPDELETEITEMSTRUCT`.
pub type LPDELETEITEMSTRUCT = *mut DELETEITEMSTRUCT;
/// C: `typedef struct ... } COMPAREITEMSTRUCT` (строки 2580–2590).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct COMPAREITEMSTRUCT {
    pub CtlType: UINT,
    pub CtlID: UINT,
    pub hwndItem: HWND,
    pub itemID1: UINT,
    pub itemData1: DWORD,
    pub itemID2: UINT,
    pub itemData2: DWORD,
    pub dwLocaleId: DWORD,
}
/// C: `*PCOMPAREITEMSTRUCT`.
pub type PCOMPAREITEMSTRUCT = *mut COMPAREITEMSTRUCT;
/// C: `*LPCOMPAREITEMSTRUCT`.
pub type LPCOMPAREITEMSTRUCT = *mut COMPAREITEMSTRUCT;

// =====================================================================
// KF_*, VK_* (виртуальные клавиши), MK_*, QS_*, DDL_*, HSHELL_*, CF_* (буфер обмена) (строки оригинала ~2594+)
// =====================================================================

/// C: `#define KF_EXTENDED 0x0100` (строка 2594).
pub const KF_EXTENDED: u32 = 0x0100;
/// C: `#define KF_DLGMODE 0x0800` (строка 2595).
pub const KF_DLGMODE: u32 = 0x0800;
/// C: `#define KF_MENUMODE 0x1000` (строка 2596).
pub const KF_MENUMODE: u32 = 0x1000;
/// C: `#define KF_ALTDOWN 0x2000` (строка 2597).
pub const KF_ALTDOWN: u32 = 0x2000;
/// C: `#define KF_REPEAT 0x4000` (строка 2598).
pub const KF_REPEAT: u32 = 0x4000;
/// C: `#define KF_UP 0x8000` (строка 2599).
pub const KF_UP: u32 = 0x8000;
/// C: `#define VK_LBUTTON 0x01` (строка 2602).
pub const VK_LBUTTON: u32 = 0x01;
/// C: `#define VK_RBUTTON 0x02` (строка 2603).
pub const VK_RBUTTON: u32 = 0x02;
/// C: `#define VK_CANCEL 0x03` (строка 2604).
pub const VK_CANCEL: u32 = 0x03;
/// C: `#define VK_MBUTTON 0x04` (строка 2605).
pub const VK_MBUTTON: u32 = 0x04;
/// C: `#define VK_BACK 0x08` (строка 2607).
pub const VK_BACK: u32 = 0x08;
/// C: `#define VK_TAB 0x09` (строка 2608).
pub const VK_TAB: u32 = 0x09;
/// C: `#define VK_CLEAR 0x0C` (строка 2610).
pub const VK_CLEAR: u32 = 0x0C;
/// C: `#define VK_RETURN 0x0D` (строка 2611).
pub const VK_RETURN: u32 = 0x0D;
/// C: `#define VK_SHIFT 0x10` (строка 2613).
pub const VK_SHIFT: u32 = 0x10;
/// C: `#define VK_CONTROL 0x11` (строка 2614).
pub const VK_CONTROL: u32 = 0x11;
/// C: `#define VK_MENU 0x12` (строка 2615).
pub const VK_MENU: u32 = 0x12;
/// C: `#define VK_PAUSE 0x13` (строка 2616).
pub const VK_PAUSE: u32 = 0x13;
/// C: `#define VK_CAPITAL 0x14` (строка 2617).
pub const VK_CAPITAL: u32 = 0x14;
/// C: `#define VK_ESCAPE 0x1B` (строка 2620).
pub const VK_ESCAPE: u32 = 0x1B;
/// C: `#define VK_SPACE 0x20` (строка 2622).
pub const VK_SPACE: u32 = 0x20;
/// C: `#define VK_PRIOR 0x21` (строка 2623).
pub const VK_PRIOR: u32 = 0x21;
/// C: `#define VK_NEXT 0x22` (строка 2624).
pub const VK_NEXT: u32 = 0x22;
/// C: `#define VK_END 0x23` (строка 2625).
pub const VK_END: u32 = 0x23;
/// C: `#define VK_HOME 0x24` (строка 2626).
pub const VK_HOME: u32 = 0x24;
/// C: `#define VK_LEFT 0x25` (строка 2627).
pub const VK_LEFT: u32 = 0x25;
/// C: `#define VK_UP 0x26` (строка 2628).
pub const VK_UP: u32 = 0x26;
/// C: `#define VK_RIGHT 0x27` (строка 2629).
pub const VK_RIGHT: u32 = 0x27;
/// C: `#define VK_DOWN 0x28` (строка 2630).
pub const VK_DOWN: u32 = 0x28;
/// C: `#define VK_SELECT 0x29` (строка 2631).
pub const VK_SELECT: u32 = 0x29;
/// C: `#define VK_PRINT 0x2A` (строка 2632).
pub const VK_PRINT: u32 = 0x2A;
/// C: `#define VK_EXECUTE 0x2B` (строка 2633).
pub const VK_EXECUTE: u32 = 0x2B;
/// C: `#define VK_SNAPSHOT 0x2C` (строка 2634).
pub const VK_SNAPSHOT: u32 = 0x2C;
/// C: `#define VK_INSERT 0x2D` (строка 2635).
pub const VK_INSERT: u32 = 0x2D;
/// C: `#define VK_DELETE 0x2E` (строка 2636).
pub const VK_DELETE: u32 = 0x2E;
/// C: `#define VK_HELP 0x2F` (строка 2637).
pub const VK_HELP: u32 = 0x2F;
/// C: `#define VK_0 0x30` (строка 2638).
pub const VK_0: u32 = 0x30;
/// C: `#define VK_1 0x31` (строка 2639).
pub const VK_1: u32 = 0x31;
/// C: `#define VK_2 0x32` (строка 2640).
pub const VK_2: u32 = 0x32;
/// C: `#define VK_3 0x33` (строка 2641).
pub const VK_3: u32 = 0x33;
/// C: `#define VK_4 0x34` (строка 2642).
pub const VK_4: u32 = 0x34;
/// C: `#define VK_5 0x35` (строка 2643).
pub const VK_5: u32 = 0x35;
/// C: `#define VK_6 0x36` (строка 2644).
pub const VK_6: u32 = 0x36;
/// C: `#define VK_7 0x37` (строка 2645).
pub const VK_7: u32 = 0x37;
/// C: `#define VK_8 0x38` (строка 2646).
pub const VK_8: u32 = 0x38;
/// C: `#define VK_9 0x39` (строка 2647).
pub const VK_9: u32 = 0x39;
/// C: `#define VK_A 0x41` (строка 2649).
pub const VK_A: u32 = 0x41;
/// C: `#define VK_B 0x42` (строка 2650).
pub const VK_B: u32 = 0x42;
/// C: `#define VK_C 0x43` (строка 2651).
pub const VK_C: u32 = 0x43;
/// C: `#define VK_D 0x44` (строка 2652).
pub const VK_D: u32 = 0x44;
/// C: `#define VK_E 0x45` (строка 2653).
pub const VK_E: u32 = 0x45;
/// C: `#define VK_F 0x46` (строка 2654).
pub const VK_F: u32 = 0x46;
/// C: `#define VK_G 0x47` (строка 2655).
pub const VK_G: u32 = 0x47;
/// C: `#define VK_H 0x48` (строка 2656).
pub const VK_H: u32 = 0x48;
/// C: `#define VK_I 0x49` (строка 2657).
pub const VK_I: u32 = 0x49;
/// C: `#define VK_J 0x4A` (строка 2658).
pub const VK_J: u32 = 0x4A;
/// C: `#define VK_K 0x4B` (строка 2659).
pub const VK_K: u32 = 0x4B;
/// C: `#define VK_L 0x4C` (строка 2660).
pub const VK_L: u32 = 0x4C;
/// C: `#define VK_M 0x4D` (строка 2661).
pub const VK_M: u32 = 0x4D;
/// C: `#define VK_N 0x4E` (строка 2662).
pub const VK_N: u32 = 0x4E;
/// C: `#define VK_O 0x4F` (строка 2663).
pub const VK_O: u32 = 0x4F;
/// C: `#define VK_P 0x50` (строка 2664).
pub const VK_P: u32 = 0x50;
/// C: `#define VK_Q 0x51` (строка 2665).
pub const VK_Q: u32 = 0x51;
/// C: `#define VK_R 0x52` (строка 2666).
pub const VK_R: u32 = 0x52;
/// C: `#define VK_S 0x53` (строка 2667).
pub const VK_S: u32 = 0x53;
/// C: `#define VK_T 0x54` (строка 2668).
pub const VK_T: u32 = 0x54;
/// C: `#define VK_U 0x55` (строка 2669).
pub const VK_U: u32 = 0x55;
/// C: `#define VK_V 0x56` (строка 2670).
pub const VK_V: u32 = 0x56;
/// C: `#define VK_W 0x57` (строка 2671).
pub const VK_W: u32 = 0x57;
/// C: `#define VK_X 0x58` (строка 2672).
pub const VK_X: u32 = 0x58;
/// C: `#define VK_Y 0x59` (строка 2673).
pub const VK_Y: u32 = 0x59;
/// C: `#define VK_Z 0x5A` (строка 2674).
pub const VK_Z: u32 = 0x5A;
/// C: `#define VK_LWIN 0x5B` (строка 2676).
pub const VK_LWIN: u32 = 0x5B;
/// C: `#define VK_RWIN 0x5C` (строка 2677).
pub const VK_RWIN: u32 = 0x5C;
/// C: `#define VK_APPS 0x5D` (строка 2678).
pub const VK_APPS: u32 = 0x5D;
/// C: `#define VK_NUMPAD0 0x60` (строка 2680).
pub const VK_NUMPAD0: u32 = 0x60;
/// C: `#define VK_NUMPAD1 0x61` (строка 2681).
pub const VK_NUMPAD1: u32 = 0x61;
/// C: `#define VK_NUMPAD2 0x62` (строка 2682).
pub const VK_NUMPAD2: u32 = 0x62;
/// C: `#define VK_NUMPAD3 0x63` (строка 2683).
pub const VK_NUMPAD3: u32 = 0x63;
/// C: `#define VK_NUMPAD4 0x64` (строка 2684).
pub const VK_NUMPAD4: u32 = 0x64;
/// C: `#define VK_NUMPAD5 0x65` (строка 2685).
pub const VK_NUMPAD5: u32 = 0x65;
/// C: `#define VK_NUMPAD6 0x66` (строка 2686).
pub const VK_NUMPAD6: u32 = 0x66;
/// C: `#define VK_NUMPAD7 0x67` (строка 2687).
pub const VK_NUMPAD7: u32 = 0x67;
/// C: `#define VK_NUMPAD8 0x68` (строка 2688).
pub const VK_NUMPAD8: u32 = 0x68;
/// C: `#define VK_NUMPAD9 0x69` (строка 2689).
pub const VK_NUMPAD9: u32 = 0x69;
/// C: `#define VK_MULTIPLY 0x6A` (строка 2690).
pub const VK_MULTIPLY: u32 = 0x6A;
/// C: `#define VK_ADD 0x6B` (строка 2691).
pub const VK_ADD: u32 = 0x6B;
/// C: `#define VK_SEPARATOR 0x6C` (строка 2692).
pub const VK_SEPARATOR: u32 = 0x6C;
/// C: `#define VK_SUBTRACT 0x6D` (строка 2693).
pub const VK_SUBTRACT: u32 = 0x6D;
/// C: `#define VK_DECIMAL 0x6E` (строка 2694).
pub const VK_DECIMAL: u32 = 0x6E;
/// C: `#define VK_DIVIDE 0x6F` (строка 2695).
pub const VK_DIVIDE: u32 = 0x6F;
/// C: `#define VK_F1 0x70` (строка 2696).
pub const VK_F1: u32 = 0x70;
/// C: `#define VK_F2 0x71` (строка 2697).
pub const VK_F2: u32 = 0x71;
/// C: `#define VK_F3 0x72` (строка 2698).
pub const VK_F3: u32 = 0x72;
/// C: `#define VK_F4 0x73` (строка 2699).
pub const VK_F4: u32 = 0x73;
/// C: `#define VK_F5 0x74` (строка 2700).
pub const VK_F5: u32 = 0x74;
/// C: `#define VK_F6 0x75` (строка 2701).
pub const VK_F6: u32 = 0x75;
/// C: `#define VK_F7 0x76` (строка 2702).
pub const VK_F7: u32 = 0x76;
/// C: `#define VK_F8 0x77` (строка 2703).
pub const VK_F8: u32 = 0x77;
/// C: `#define VK_F9 0x78` (строка 2704).
pub const VK_F9: u32 = 0x78;
/// C: `#define VK_F10 0x79` (строка 2705).
pub const VK_F10: u32 = 0x79;
/// C: `#define VK_F11 0x7A` (строка 2706).
pub const VK_F11: u32 = 0x7A;
/// C: `#define VK_F12 0x7B` (строка 2707).
pub const VK_F12: u32 = 0x7B;
/// C: `#define VK_F13 0x7C` (строка 2708).
pub const VK_F13: u32 = 0x7C;
/// C: `#define VK_F14 0x7D` (строка 2709).
pub const VK_F14: u32 = 0x7D;
/// C: `#define VK_F15 0x7E` (строка 2710).
pub const VK_F15: u32 = 0x7E;
/// C: `#define VK_F16 0x7F` (строка 2711).
pub const VK_F16: u32 = 0x7F;
/// C: `#define VK_F17 0x80` (строка 2712).
pub const VK_F17: u32 = 0x80;
/// C: `#define VK_F18 0x81` (строка 2713).
pub const VK_F18: u32 = 0x81;
/// C: `#define VK_F19 0x82` (строка 2714).
pub const VK_F19: u32 = 0x82;
/// C: `#define VK_F20 0x83` (строка 2715).
pub const VK_F20: u32 = 0x83;
/// C: `#define VK_F21 0x84` (строка 2716).
pub const VK_F21: u32 = 0x84;
/// C: `#define VK_F22 0x85` (строка 2717).
pub const VK_F22: u32 = 0x85;
/// C: `#define VK_F23 0x86` (строка 2718).
pub const VK_F23: u32 = 0x86;
/// C: `#define VK_F24 0x87` (строка 2719).
pub const VK_F24: u32 = 0x87;
/// C: `#define VK_NUMLOCK 0x90` (строка 2721).
pub const VK_NUMLOCK: u32 = 0x90;
/// C: `#define VK_SCROLL 0x91` (строка 2722).
pub const VK_SCROLL: u32 = 0x91;
/// C: `#define VK_LSHIFT 0xA0` (строка 2728).
pub const VK_LSHIFT: u32 = 0xA0;
/// C: `#define VK_RSHIFT 0xA1` (строка 2729).
pub const VK_RSHIFT: u32 = 0xA1;
/// C: `#define VK_LCONTROL 0xA2` (строка 2730).
pub const VK_LCONTROL: u32 = 0xA2;
/// C: `#define VK_RCONTROL 0xA3` (строка 2731).
pub const VK_RCONTROL: u32 = 0xA3;
/// C: `#define VK_LMENU 0xA4` (строка 2732).
pub const VK_LMENU: u32 = 0xA4;
/// C: `#define VK_RMENU 0xA5` (строка 2733).
pub const VK_RMENU: u32 = 0xA5;
/// C: `#define VK_OEM_1 0xBA` (строка 2735).
pub const VK_OEM_1: u32 = 0xBA;
/// C: `#define VK_OEM_PLUS 0xBB` (строка 2736).
pub const VK_OEM_PLUS: u32 = 0xBB;
/// C: `#define VK_OEM_COMMA 0xBC` (строка 2737).
pub const VK_OEM_COMMA: u32 = 0xBC;
/// C: `#define VK_OEM_MINUS 0xBD` (строка 2738).
pub const VK_OEM_MINUS: u32 = 0xBD;
/// C: `#define VK_OEM_PERIOD 0xBE` (строка 2739).
pub const VK_OEM_PERIOD: u32 = 0xBE;
/// C: `#define VK_OEM_2 0xBF` (строка 2740).
pub const VK_OEM_2: u32 = 0xBF;
/// C: `#define VK_OEM_3 0xC0` (строка 2741).
pub const VK_OEM_3: u32 = 0xC0;
/// C: `#define VK_OEM_4 0xDB` (строка 2743).
pub const VK_OEM_4: u32 = 0xDB;
/// C: `#define VK_OEM_5 0xDC` (строка 2744).
pub const VK_OEM_5: u32 = 0xDC;
/// C: `#define VK_OEM_6 0xDD` (строка 2745).
pub const VK_OEM_6: u32 = 0xDD;
/// C: `#define VK_OEM_7 0xDE` (строка 2746).
pub const VK_OEM_7: u32 = 0xDE;
/// C: `#define VK_PROCESSKEY 0xE5` (строка 2749).
pub const VK_PROCESSKEY: u32 = 0xE5;
/// C: `#define VK_ATTN 0xF6` (строка 2755).
pub const VK_ATTN: u32 = 0xF6;
/// C: `#define VK_CRSEL 0xF7` (строка 2756).
pub const VK_CRSEL: u32 = 0xF7;
/// C: `#define VK_EXSEL 0xF8` (строка 2757).
pub const VK_EXSEL: u32 = 0xF8;
/// C: `#define VK_EREOF 0xF9` (строка 2758).
pub const VK_EREOF: u32 = 0xF9;
/// C: `#define VK_PLAY 0xFA` (строка 2759).
pub const VK_PLAY: u32 = 0xFA;
/// C: `#define VK_ZOOM 0xFB` (строка 2760).
pub const VK_ZOOM: u32 = 0xFB;
/// C: `#define VK_NONAME 0xFC` (строка 2761).
pub const VK_NONAME: u32 = 0xFC;
/// C: `#define VK_PA1 0xFD` (строка 2762).
pub const VK_PA1: u32 = 0xFD;
/// C: `#define VK_OEM_CLEAR 0xFE` (строка 2763).
pub const VK_OEM_CLEAR: u32 = 0xFE;
/// C: `#define MK_LBUTTON 0x0001` (строка 2766).
pub const MK_LBUTTON: u32 = 0x0001;
/// C: `#define MK_RBUTTON 0x0002` (строка 2767).
pub const MK_RBUTTON: u32 = 0x0002;
/// C: `#define MK_SHIFT 0x0004` (строка 2768).
pub const MK_SHIFT: u32 = 0x0004;
/// C: `#define MK_CONTROL 0x0008` (строка 2769).
pub const MK_CONTROL: u32 = 0x0008;
/// C: `#define MK_MBUTTON 0x0010` (строка 2770).
pub const MK_MBUTTON: u32 = 0x0010;
/// C: `#define QS_KEY 0x0001` (строка 2773).
pub const QS_KEY: u32 = 0x0001;
/// C: `#define QS_MOUSEMOVE 0x0002` (строка 2774).
pub const QS_MOUSEMOVE: u32 = 0x0002;
/// C: `#define QS_MOUSEBUTTON 0x0004` (строка 2775).
pub const QS_MOUSEBUTTON: u32 = 0x0004;
/// C: `#define QS_MOUSE (QS_MOUSEMOVE | QS_MOUSEBUTTON)` (строка 2776).
pub const QS_MOUSE: u32 = (QS_MOUSEMOVE | QS_MOUSEBUTTON);
/// C: `#define QS_POSTMESSAGE 0x0008` (строка 2777).
pub const QS_POSTMESSAGE: u32 = 0x0008;
/// C: `#define QS_TIMER 0x0010` (строка 2778).
pub const QS_TIMER: u32 = 0x0010;
/// C: `#define QS_PAINT 0x0020` (строка 2779).
pub const QS_PAINT: u32 = 0x0020;
/// C: `#define QS_SENDMESSAGE 0x0040` (строка 2780).
pub const QS_SENDMESSAGE: u32 = 0x0040;
/// C: `#define QS_HOTKEY 0x0080` (строка 2781).
pub const QS_HOTKEY: u32 = 0x0080;
/// C: `#define QS_INPUT (QS_MOUSE | QS_KEY)` (строка 2782).
pub const QS_INPUT: u32 = (QS_MOUSE | QS_KEY);
/// C: `#define QS_ALLEVENTS (QS_INPUT | QS_POSTMESSAGE | QS_TIMER | QS_PAINT | QS_HOTKEY)` (строка 2783).
pub const QS_ALLEVENTS: u32 = (QS_INPUT | QS_POSTMESSAGE | QS_TIMER | QS_PAINT | QS_HOTKEY);
/// C: `#define QS_ALLINPUT (QS_ALLEVENTS | QS_SENDMESSAGE)` (строка 2784).
pub const QS_ALLINPUT: u32 = (QS_ALLEVENTS | QS_SENDMESSAGE);
/// C: `#define DDL_READWRITE 0x0000` (строка 2786).
pub const DDL_READWRITE: u32 = 0x0000;
/// C: `#define DDL_READONLY 0x0001` (строка 2787).
pub const DDL_READONLY: u32 = 0x0001;
/// C: `#define DDL_HIDDEN 0x0002` (строка 2788).
pub const DDL_HIDDEN: u32 = 0x0002;
/// C: `#define DDL_SYSTEM 0x0004` (строка 2789).
pub const DDL_SYSTEM: u32 = 0x0004;
/// C: `#define DDL_DIRECTORY 0x0010` (строка 2790).
pub const DDL_DIRECTORY: u32 = 0x0010;
/// C: `#define DDL_ARCHIVE 0x0020` (строка 2791).
pub const DDL_ARCHIVE: u32 = 0x0020;
/// C: `#define DDL_POSTMSGS 0x2000` (строка 2793).
pub const DDL_POSTMSGS: u32 = 0x2000;
/// C: `#define DDL_DRIVES 0x4000` (строка 2794).
pub const DDL_DRIVES: u32 = 0x4000;
/// C: `#define DDL_EXCLUSIVE 0x8000` (строка 2795).
pub const DDL_EXCLUSIVE: u32 = 0x8000;
/// C: `#define HSHELL_WINDOWCREATED 1` (строка 2798).
pub const HSHELL_WINDOWCREATED: u32 = 1;
/// C: `#define HSHELL_WINDOWDESTROYED 2` (строка 2799).
pub const HSHELL_WINDOWDESTROYED: u32 = 2;
/// C: `#define HSHELL_ACTIVATESHELLWINDOW 3` (строка 2800).
pub const HSHELL_ACTIVATESHELLWINDOW: u32 = 3;
/// C: `#define CF_TEXT 1` (строка 2803).
pub const CF_TEXT: u32 = 1;
/// C: `#define CF_BITMAP 2` (строка 2804).
pub const CF_BITMAP: u32 = 2;
/// C: `#define CF_METAFILEPICT 3` (строка 2805).
pub const CF_METAFILEPICT: u32 = 3;
/// C: `#define CF_SYLK 4` (строка 2806).
pub const CF_SYLK: u32 = 4;
/// C: `#define CF_DIF 5` (строка 2807).
pub const CF_DIF: u32 = 5;
/// C: `#define CF_TIFF 6` (строка 2808).
pub const CF_TIFF: u32 = 6;
/// C: `#define CF_OEMTEXT 7` (строка 2809).
pub const CF_OEMTEXT: u32 = 7;
/// C: `#define CF_DIB 8` (строка 2810).
pub const CF_DIB: u32 = 8;
/// C: `#define CF_PALETTE 9` (строка 2811).
pub const CF_PALETTE: u32 = 9;
/// C: `#define CF_PENDATA 10` (строка 2812).
pub const CF_PENDATA: u32 = 10;
/// C: `#define CF_RIFF 11` (строка 2813).
pub const CF_RIFF: u32 = 11;
/// C: `#define CF_WAVE 12` (строка 2814).
pub const CF_WAVE: u32 = 12;
/// C: `#define CF_ENHMETAFILE 14` (строка 2815).
pub const CF_ENHMETAFILE: u32 = 14;
/// C: `#define CF_HDROP 15` (строка 2816).
pub const CF_HDROP: u32 = 15;
/// C: `#define CF_LOCALE 16` (строка 2817).
pub const CF_LOCALE: u32 = 16;
/// C: `#define CF_MAX 17` (строка 2818).
pub const CF_MAX: u32 = 17;
/// C: `#define CF_OWNERDISPLAY 0x0080` (строка 2820).
pub const CF_OWNERDISPLAY: u32 = 0x0080;
/// C: `#define CF_DSPTEXT 0x0081` (строка 2821).
pub const CF_DSPTEXT: u32 = 0x0081;
/// C: `#define CF_DSPBITMAP 0x0082` (строка 2822).
pub const CF_DSPBITMAP: u32 = 0x0082;
/// C: `#define CF_DSPMETAFILEPICT 0x0083` (строка 2823).
pub const CF_DSPMETAFILEPICT: u32 = 0x0083;
/// C: `#define CF_PRIVATEFIRST 0x0200` (строка 2826).
pub const CF_PRIVATEFIRST: u32 = 0x0200;
/// C: `#define CF_PRIVATELAST 0x02FF` (строка 2827).
pub const CF_PRIVATELAST: u32 = 0x02FF;
/// C: `#define CF_GDIOBJFIRST 0x0300` (строка 2830).
pub const CF_GDIOBJFIRST: u32 = 0x0300;
/// C: `#define CF_GDIOBJLAST 0x03FF` (строка 2831).
pub const CF_GDIOBJLAST: u32 = 0x03FF;

// =====================================================================
// DRAGINFO, IMAGE_*/LR_*, DI_*, WM_CPL_*, NFR_*/NF_* (строки оригинала ~2836+)
// =====================================================================

/// C: `typedef struct ... } DRAGINFO` (строки 2836–2845).
#[repr(C, packed)]
pub struct DRAGINFO {
    pub hWnd: HWND16,
    pub hScope: HANDLE16,
    pub wFlags: WORD,
    pub hList: HANDLE16,
    pub hOfStruct: HANDLE16,
    pub pt: POINT16,
    pub l: LONG,
}
/// C: `*LPDRAGINFO`.
pub type LPDRAGINFO = *mut DRAGINFO;
/// C: `#define DRAGOBJ_PROGRAM 0x0001` (строка 2847).
pub const DRAGOBJ_PROGRAM: u32 = 0x0001;
/// C: `#define DRAGOBJ_DATA 0x0002` (строка 2848).
pub const DRAGOBJ_DATA: u32 = 0x0002;
/// C: `#define DRAGOBJ_DIRECTORY 0x0004` (строка 2849).
pub const DRAGOBJ_DIRECTORY: u32 = 0x0004;
/// C: `#define DRAGOBJ_MULTIPLE 0x0008` (строка 2850).
pub const DRAGOBJ_MULTIPLE: u32 = 0x0008;
/// C: `#define DRAGOBJ_EXTERNAL 0x8000` (строка 2851).
pub const DRAGOBJ_EXTERNAL: u32 = 0x8000;
/// C: `#define DRAG_PRINT 0x544E5250` (строка 2853).
pub const DRAG_PRINT: u32 = 0x544E5250;
/// C: `#define DRAG_FILE 0x454C4946` (строка 2854).
pub const DRAG_FILE: u32 = 0x454C4946;
/// C: `#define IMAGE_BITMAP 0` (строка 2857).
pub const IMAGE_BITMAP: u32 = 0;
/// C: `#define IMAGE_ICON 1` (строка 2858).
pub const IMAGE_ICON: u32 = 1;
/// C: `#define IMAGE_CURSOR 2` (строка 2859).
pub const IMAGE_CURSOR: u32 = 2;
/// C: `#define IMAGE_ENHMETAFILE 3` (строка 2860).
pub const IMAGE_ENHMETAFILE: u32 = 3;
/// C: `#define LR_DEFAULTCOLOR 0x0000` (строка 2863).
pub const LR_DEFAULTCOLOR: u32 = 0x0000;
/// C: `#define LR_MONOCHROME 0x0001` (строка 2864).
pub const LR_MONOCHROME: u32 = 0x0001;
/// C: `#define LR_COLOR 0x0002` (строка 2865).
pub const LR_COLOR: u32 = 0x0002;
/// C: `#define LR_COPYRETURNORG 0x0004` (строка 2866).
pub const LR_COPYRETURNORG: u32 = 0x0004;
/// C: `#define LR_COPYDELETEORG 0x0008` (строка 2867).
pub const LR_COPYDELETEORG: u32 = 0x0008;
/// C: `#define LR_LOADFROMFILE 0x0010` (строка 2868).
pub const LR_LOADFROMFILE: u32 = 0x0010;
/// C: `#define LR_LOADTRANSPARENT 0x0020` (строка 2869).
pub const LR_LOADTRANSPARENT: u32 = 0x0020;
/// C: `#define LR_DEFAULTSIZE 0x0040` (строка 2870).
pub const LR_DEFAULTSIZE: u32 = 0x0040;
/// C: `#define LR_VGA_COLOR 0x0080` (строка 2871).
pub const LR_VGA_COLOR: u32 = 0x0080;
/// C: `#define LR_LOADMAP3DCOLORS 0x1000` (строка 2872).
pub const LR_LOADMAP3DCOLORS: u32 = 0x1000;
/// C: `#define LR_CREATEDIBSECTION 0x2000` (строка 2873).
pub const LR_CREATEDIBSECTION: u32 = 0x2000;
/// C: `#define LR_COPYFROMRESOURCE 0x4000` (строка 2874).
pub const LR_COPYFROMRESOURCE: u32 = 0x4000;
/// C: `#define LR_SHARED 0x8000` (строка 2875).
pub const LR_SHARED: u32 = 0x8000;
/// C: `#define DI_MASK 1` (строка 2878).
pub const DI_MASK: u32 = 1;
/// C: `#define DI_IMAGE 2` (строка 2879).
pub const DI_IMAGE: u32 = 2;
/// C: `#define DI_NORMAL (DI_MASK | DI_IMAGE)` (строка 2880).
pub const DI_NORMAL: u32 = (DI_MASK | DI_IMAGE);
/// C: `#define DI_COMPAT 4` (строка 2881).
pub const DI_COMPAT: u32 = 4;
/// C: `#define DI_DEFAULTSIZE 8` (строка 2882).
pub const DI_DEFAULTSIZE: u32 = 8;
/// C: `#define WM_CPL_LAUNCH (WM_USER + 1000)` (строка 2885).
pub const WM_CPL_LAUNCH: u32 = (WM_USER + 1000);
/// C: `#define WM_CPL_LAUNCHED (WM_USER + 1001)` (строка 2886).
pub const WM_CPL_LAUNCHED: u32 = (WM_USER + 1001);
/// C: `#define NFR_ANSI 1` (строка 2889).
pub const NFR_ANSI: u32 = 1;
/// C: `#define NFR_UNICODE 2` (строка 2890).
pub const NFR_UNICODE: u32 = 2;
/// C: `#define NF_QUERY 3` (строка 2891).
pub const NF_QUERY: u32 = 3;
/// C: `#define NF_REQUERY 4` (строка 2892).
pub const NF_REQUERY: u32 = 4;

// =====================================================================
// макрос-алиасы в конце файла, extern-объявления, WC_DIALOG (строки оригинала ~2920+)
// =====================================================================

/// C: `#define WC_DIALOG (LPSTR)((DWORD)((WORD)( 0x8002)))` (строка 2920).
pub const WC_DIALOG: LPSTR = 0x8002 as LPSTR;

// =====================================================================
// Макрос-алиасы конца файла (строки 2895–2908): символов не создают,
// целевые функции в этом заголовке не объявлены (см. NEEDS):
//   EnumTaskWindows(handle,proc,lparam) -> EnumThreadWindows(handle,proc,lparam)
//   OemToAnsiA -> OemToCharA;  OemToAnsiW -> OemToCharW;  OemToAnsi -> WINELIB_NAME_AW(OemToAnsi)
//   OemToAnsiBuffA -> OemToCharBuffA; OemToAnsiBuffW -> OemToCharBuffW
//   AnsiToOemA -> CharToOemA;  AnsiToOemW -> CharToOemW
//   AnsiToOemBuffA -> CharToOemBuffA; AnsiToOemBuffW -> CharToOemBuffW
// =====================================================================

// =====================================================================
// extern-объявления (строки 2910–2918 + WC_DIALOG — константа выше)
// =====================================================================

extern "C" {
    /// C: `WORD WINAPI SYSTEM_KillSystemTimer(WORD);` (стр. 2910; NOTE оригинала:
    /// «This is SYSTEM.3, not USER.182, which is also named KillSystemTimer»).
    pub fn SYSTEM_KillSystemTimer(arg: WORD) -> WORD;
    /// C: `HPEN WINAPI GetSysColorPen(INT);` (стр. 2914).
    pub fn GetSysColorPen(arg: INT) -> HPEN;
    /// C: `INT WINAPI LoadMessageA(HMODULE,UINT,WORD,LPSTR,INT);` (стр. 2915).
    pub fn LoadMessageA(arg1: HMODULE, arg2: UINT, arg3: WORD, arg4: LPSTR, arg5: INT) -> INT;
    /// C: `INT WINAPI LoadMessageW(HMODULE,UINT,WORD,LPWSTR,INT);` (стр. 2916).
    pub fn LoadMessageW(arg1: HMODULE, arg2: UINT, arg3: WORD, arg4: LPWSTR, arg5: INT) -> INT;
    /// C: `VOID WINAPI ScreenSwitchEnable16(WORD);` (стр. 2918; возврат `()` — C `void`).
    pub fn ScreenSwitchEnable16(arg: WORD);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::size_of;

    #[test]
    fn spot_checks() {
        assert_eq!(WM_CREATE, 0x0001);
        assert_eq!(WM_USER, 0x0400);
        assert_eq!(VK_A, 0x41);
        assert_eq!(HWND_BROADCAST, 0xFFFF);
        assert_eq!(HWND_TOPMOST, 0xFFFF_FFFF);
        assert_eq!(WH_NB_HOOKS, 14);
        assert_eq!(WC_DIALOG as usize, 0x8002);
        // ACCEL: BYTE,BYTE,WORD,WORD = 6 байта без паддинга хвоста сверх align 2.
        assert_eq!(size_of::<ACCEL>(), 6);
        assert_eq!(size_of::<PE_ACCEL>(), 8);
        assert_eq!(size_of::<MENUITEMTEMPLATEHEADER>(), 4);
        let p = POINTSTOPOINT(0x0020_0041);
        assert_eq!((p.x, p.y), (0x41, 0x20));
        assert_eq!(POINTTOPOINTS(p), 0x0020_0041);
    }
}

