//! Порт `xash3d/loader/wine/driver.h` (110 строк, guards `MPLAYER_DRIVER_H`) —
//! заголовок Wine-драйверов (`DRV_*`-сообщения, `MMSYSERR_*`, конфиг-инфо
//! структур и 32/16-битные декларации `OpenDriver`/`CloseDriver`/…).
//!
//! Граница порта: в заголовке только константы, три структуры и объявления
//! функций. Тел нет (реализации `DefDriverProc`/`OpenDriverA` и пр. живут
//! в Wine `driver.c`, в этом дереве отсутствующем), поэтому функции ниже —
//! блоком `extern "C"` с точными сигнатурами; линковка символов — на
//! интеграторе (см. NEEDS в SUMMARY.md).
//!
//! Зависимые типы берутся из `#include "windef.h"` этого же дерева и здесь
//! повторены локально с пометкой `dedup` (при слиянии — один канонический
//! набор): `DWORD` = `unsigned long`, `LPARAM`/`LRESULT` = `long`,
//! `UINT` = `unsigned int`, `CHAR` = `char`, `WCHAR` = `unsigned short`,
//! `LPCSTR`/`LPCWSTR` — `const`-указатели на них. Ширина `c_long`/`c_ulong`
//! — хостовая (LP64 Linux, как собирается сам loader; на Win32/LLP64 и
//! i386 `long` 32-битный — см. NEEDS).
//!
//! Handles: ветка без `STRICT` в `windef.h` — `HANDLE` = `UINT`, а
//! `DECLARE_HANDLE(HDRVR)` просто алиас `HANDLE`; 16-битные аналоги —
//! `HANDLE16` = `UINT16` (u16). При `STRICT` те же имена были бы
//! указателями на непрозрачные структуры — здесь портируется фактическая
//! сборка loader'а (без `STRICT`).
//!
//! `WINAPI` (`__stdcall`) на x86_64 в `windef.h` пустой макрос, поэтому
//! все функции — `extern "C"` (на i386 понадобился бы `stdcall`).
//!
//! `#define OpenDriver WINELIB_NAME_AW(OpenDriver)` символа не создаёт:
//! в локальном `windef.h` этот макрос раскрывается в заведомо ошибочный
//! токен, т.е. заставляет писателя выбрать суффикс `_A`/`_W`. Поэтому
//! объявлены только `OpenDriverA`/`OpenDriverW`, символа `OpenDriver` нет.

#![allow(non_snake_case, non_camel_case_types, non_upper_case_globals)]

use std::os::raw::{c_char, c_long, c_uint, c_ulong};

// =====================================================================
// dedup: типы из wine/windef.h (локальные копии, заменить каноническими)
// =====================================================================

/// integrator: dedup with windef.h — C `unsigned long`.
pub type DWORD = c_ulong;
/// integrator: dedup with windef.h — C `unsigned int`.
pub type UINT = c_uint;
/// integrator: dedup with windef.h — C `char`.
pub type CHAR = c_char;
/// integrator: dedup with windef.h — C `unsigned short` (UTF-16 code unit).
pub type WCHAR = u16;
/// integrator: dedup with windef.h — C `const CHAR *`.
pub type LPCSTR = *const CHAR;
/// integrator: dedup with windef.h — C `const WCHAR *`.
pub type LPCWSTR = *const WCHAR;
/// integrator: dedup with windef.h — C `long`.
pub type LPARAM = c_long;
/// integrator: dedup with windef.h — C `long`.
pub type LRESULT = c_long;
/// integrator: dedup with windef.h — C `unsigned short` (windef16.h).
pub type UINT16 = u16;

/// integrator: dedup with windef.h — C `HANDLE` в ветке без `STRICT`
/// (`typedef UINT HANDLE`), т.е. `u32`, а не указатель.
pub type HANDLE = UINT;
/// integrator: dedup with windef.h — C `DECLARE_HANDLE(HDRVR)` без `STRICT`.
pub type HDRVR = HANDLE;
/// integrator: dedup with windef.h — C `DECLARE_HANDLE(HINSTANCE)` без `STRICT`.
pub type HINSTANCE = HANDLE;
/// integrator: dedup with windef.h — C `typedef HINSTANCE HMODULE`.
pub type HMODULE = HINSTANCE;

/// integrator: dedup with windef.h — C `HANDLE16` (`typedef UINT16 HANDLE16`).
pub type HANDLE16 = UINT16;
/// integrator: dedup with windef.h — C `DECLARE_HANDLE16(HDRVR)` ⇒ `HDRVR16`.
pub type HDRVR16 = HANDLE16;
/// integrator: dedup with windef.h — C `DECLARE_HANDLE16(HINSTANCE)` ⇒ `HINSTANCE16`.
pub type HINSTANCE16 = HANDLE16;
/// integrator: dedup with windef.h — C `typedef HINSTANCE16 HMODULE16`.
pub type HMODULE16 = HINSTANCE16;

// =====================================================================
// Константы MMSYSERR_*
// =====================================================================

/// C: `#define MMSYSERR_BASE 0`.
pub const MMSYSERR_BASE: u32 = 0;
/// C: `#define MMSYSERR_NOERROR 0` — no error.
pub const MMSYSERR_NOERROR: u32 = MMSYSERR_BASE + 0;
/// C: `#define MMSYSERR_ERROR (MMSYSERR_BASE + 1)` — unspecified error.
pub const MMSYSERR_ERROR: u32 = MMSYSERR_BASE + 1;
/// C: `#define MMSYSERR_BADDEVICEID (MMSYSERR_BASE + 2)` — device ID out of range.
pub const MMSYSERR_BADDEVICEID: u32 = MMSYSERR_BASE + 2;
/// C: `#define MMSYSERR_NOTENABLED (MMSYSERR_BASE + 3)` — driver failed enable.
pub const MMSYSERR_NOTENABLED: u32 = MMSYSERR_BASE + 3;
/// C: `#define MMSYSERR_ALLOCATED (MMSYSERR_BASE + 4)` — device already allocated.
pub const MMSYSERR_ALLOCATED: u32 = MMSYSERR_BASE + 4;
/// C: `#define MMSYSERR_INVALHANDLE (MMSYSERR_BASE + 5)` — device handle is invalid.
pub const MMSYSERR_INVALHANDLE: u32 = MMSYSERR_BASE + 5;
/// C: `#define MMSYSERR_NODRIVER (MMSYSERR_BASE + 6)` — no device driver present.
pub const MMSYSERR_NODRIVER: u32 = MMSYSERR_BASE + 6;
/// C: `#define MMSYSERR_NOMEM (MMSYSERR_BASE + 7)` — memory allocation error.
pub const MMSYSERR_NOMEM: u32 = MMSYSERR_BASE + 7;
/// C: `#define MMSYSERR_NOTSUPPORTED (MMSYSERR_BASE + 8)` — function isn't supported.
pub const MMSYSERR_NOTSUPPORTED: u32 = MMSYSERR_BASE + 8;
/// C: `#define MMSYSERR_BADERRNUM (MMSYSERR_BASE + 9)` — error value out of range.
pub const MMSYSERR_BADERRNUM: u32 = MMSYSERR_BASE + 9;
/// C: `#define MMSYSERR_INVALFLAG (MMSYSERR_BASE + 10)` — invalid flag passed.
pub const MMSYSERR_INVALFLAG: u32 = MMSYSERR_BASE + 10;
/// C: `#define MMSYSERR_INVALPARAM (MMSYSERR_BASE + 11)` — invalid parameter passed.
pub const MMSYSERR_INVALPARAM: u32 = MMSYSERR_BASE + 11;
/// C: `#define MMSYSERR_LASTERROR (MMSYSERR_BASE + 11)` — last error in range.
pub const MMSYSERR_LASTERROR: u32 = MMSYSERR_BASE + 11;

// =====================================================================
// Константы DRV_* (сообщения/код возврата драйвера)
// =====================================================================

/// C: `#define DRV_LOAD 0x0001`.
pub const DRV_LOAD: u32 = 0x0001;
/// C: `#define DRV_ENABLE 0x0002`.
pub const DRV_ENABLE: u32 = 0x0002;
/// C: `#define DRV_OPEN 0x0003`.
pub const DRV_OPEN: u32 = 0x0003;
/// C: `#define DRV_CLOSE 0x0004`.
pub const DRV_CLOSE: u32 = 0x0004;
/// C: `#define DRV_DISABLE 0x0005`.
pub const DRV_DISABLE: u32 = 0x0005;
/// C: `#define DRV_FREE 0x0006`.
pub const DRV_FREE: u32 = 0x0006;
/// C: `#define DRV_CONFIGURE 0x0007`.
pub const DRV_CONFIGURE: u32 = 0x0007;
/// C: `#define DRV_QUERYCONFIGURE 0x0008`.
pub const DRV_QUERYCONFIGURE: u32 = 0x0008;
/// C: `#define DRV_INSTALL 0x0009`.
pub const DRV_INSTALL: u32 = 0x0009;
/// C: `#define DRV_REMOVE 0x000A`.
pub const DRV_REMOVE: u32 = 0x000A;
/// C: `#define DRV_EXITSESSION 0x000B`.
pub const DRV_EXITSESSION: u32 = 0x000B;
/// C: `#define DRV_EXITAPPLICATION 0x000C`.
pub const DRV_EXITAPPLICATION: u32 = 0x000C;
/// C: `#define DRV_POWER 0x000F` (значения 0xD/0xE в заголовке отсутствуют).
pub const DRV_POWER: u32 = 0x000F;

/// C: `#define DRV_RESERVED 0x0800`.
pub const DRV_RESERVED: u32 = 0x0800;
/// C: `#define DRV_USER 0x4000`.
pub const DRV_USER: u32 = 0x4000;

/// C: `#define DRVCNF_CANCEL 0x0000`.
pub const DRVCNF_CANCEL: u32 = 0x0000;
/// C: `#define DRVCNF_OK 0x0001`.
pub const DRVCNF_OK: u32 = 0x0001;
/// C: `#define DRVCNF_RESTART 0x0002`.
pub const DRVCNF_RESTART: u32 = 0x0002;

/// C: `#define DRVEA_NORMALEXIT 0x0001`.
pub const DRVEA_NORMALEXIT: u32 = 0x0001;
/// C: `#define DRVEA_ABNORMALEXIT 0x0002`.
pub const DRVEA_ABNORMALEXIT: u32 = 0x0002;

/// C: `#define DRV_SUCCESS 0x0001`.
pub const DRV_SUCCESS: u32 = 0x0001;
/// C: `#define DRV_FAILURE 0x0000`.
pub const DRV_FAILURE: u32 = 0x0000;

// =====================================================================
// Константы GND_*
// =====================================================================

/// C: `#define GND_FIRSTINSTANCEONLY 0x00000001`.
pub const GND_FIRSTINSTANCEONLY: u32 = 0x0000_0001;
/// C: `#define GND_FORWARD 0x00000000`.
pub const GND_FORWARD: u32 = 0x0000_0000;
/// C: `#define GND_REVERSE 0x00000002`.
pub const GND_REVERSE: u32 = 0x0000_0002;

// =====================================================================
// Структуры
// =====================================================================

/// C: `typedef struct { DWORD dwDCISize; LPCSTR lpszDCISectionName;
/// LPCSTR lpszDCIAliasName; } DRVCONFIGINFO16, *LPDRVCONFIGINFO16;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DRVCONFIGINFO16 {
    pub dwDCISize: DWORD,
    pub lpszDCISectionName: LPCSTR,
    pub lpszDCIAliasName: LPCSTR,
}

/// C: `*LPDRVCONFIGINFO16` — указатель на [`DRVCONFIGINFO16`].
pub type LPDRVCONFIGINFO16 = *mut DRVCONFIGINFO16;

/// C: `typedef struct { DWORD dwDCISize; LPCWSTR lpszDCISectionName;
/// LPCWSTR lpszDCIAliasName; } DRVCONFIGINFO, *LPDRVCONFIGINFO;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DRVCONFIGINFO {
    pub dwDCISize: DWORD,
    pub lpszDCISectionName: LPCWSTR,
    pub lpszDCIAliasName: LPCWSTR,
}

/// C: `*LPDRVCONFIGINFO` — указатель на [`DRVCONFIGINFO`].
pub type LPDRVCONFIGINFO = *mut DRVCONFIGINFO;

/// C: `typedef struct { UINT16 length; HDRVR16 hDriver; HINSTANCE16 hModule;
/// CHAR szAliasName[128]; } DRIVERINFOSTRUCT16, *LPDRIVERINFOSTRUCT16;`
/// (структура Win16 `GetDriverInfo16`; `GetDriverInfo` в Win32 deprecated).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DRIVERINFOSTRUCT16 {
    pub length: UINT16,
    pub hDriver: HDRVR16,
    pub hModule: HINSTANCE16,
    pub szAliasName: [CHAR; 128],
}

/// Вручную: `Default` у массивов в std реализован только до `[T; 32]`,
/// для `[CHAR; 128]` derive падает с E0277. Семантика — как у derive:
/// все поля/элементы нулевые.
impl Default for DRIVERINFOSTRUCT16 {
    fn default() -> Self {
        Self {
            length: 0,
            hDriver: 0,
            hModule: 0,
            szAliasName: [0; 128],
        }
    }
}

/// C: `*LPDRIVERINFOSTRUCT16` — указатель на [`DRIVERINFOSTRUCT16`].
pub type LPDRIVERINFOSTRUCT16 = *mut DRIVERINFOSTRUCT16;

// =====================================================================
// Функции (только объявления; определения — в Wine driver.c)
// =====================================================================

extern "C" {
    /// C: `LRESULT WINAPI DefDriverProc16(DWORD dwDevID, HDRVR16 hDriv,
    /// UINT16 wMsg, LPARAM dwParam1, LPARAM dwParam2);`
    pub fn DefDriverProc16(
        dwDevID: DWORD,
        hDriv: HDRVR16,
        wMsg: UINT16,
        dwParam1: LPARAM,
        dwParam2: LPARAM,
    ) -> LRESULT;

    /// C: `LRESULT WINAPI DefDriverProc(DWORD dwDriverIdentifier, HDRVR hdrvr,
    /// UINT Msg, LPARAM lParam1, LPARAM lParam2);`
    pub fn DefDriverProc(
        dwDriverIdentifier: DWORD,
        hdrvr: HDRVR,
        Msg: UINT,
        lParam1: LPARAM,
        lParam2: LPARAM,
    ) -> LRESULT;

    /// C: `HDRVR16 WINAPI OpenDriver16(LPCSTR szDriverName,
    /// LPCSTR szSectionName, LPARAM lParam2);`
    pub fn OpenDriver16(
        szDriverName: LPCSTR,
        szSectionName: LPCSTR,
        lParam2: LPARAM,
    ) -> HDRVR16;

    /// C: `HDRVR WINAPI OpenDriverA(LPCSTR szDriverName,
    /// LPCSTR szSectionName, LPARAM lParam2);`
    pub fn OpenDriverA(
        szDriverName: LPCSTR,
        szSectionName: LPCSTR,
        lParam2: LPARAM,
    ) -> HDRVR;

    /// C: `HDRVR WINAPI OpenDriverW(LPCWSTR szDriverName,
    /// LPCWSTR szSectionName, LPARAM lParam2);`
    pub fn OpenDriverW(
        szDriverName: LPCWSTR,
        szSectionName: LPCWSTR,
        lParam2: LPARAM,
    ) -> HDRVR;

    /// C: `LRESULT WINAPI CloseDriver16(HDRVR16 hDriver,
    /// LPARAM lParam1, LPARAM lParam2);`
    pub fn CloseDriver16(hDriver: HDRVR16, lParam1: LPARAM, lParam2: LPARAM) -> LRESULT;

    /// C: `LRESULT WINAPI CloseDriver(HDRVR hDriver,
    /// LPARAM lParam1, LPARAM lParam2);`
    pub fn CloseDriver(hDriver: HDRVR, lParam1: LPARAM, lParam2: LPARAM) -> LRESULT;

    /// C: `LRESULT WINAPI SendDriverMessage16(HDRVR16 hDriver, UINT16 message,
    /// LPARAM lParam1, LPARAM lParam2);`
    pub fn SendDriverMessage16(
        hDriver: HDRVR16,
        message: UINT16,
        lParam1: LPARAM,
        lParam2: LPARAM,
    ) -> LRESULT;

    /// C: `LRESULT WINAPI SendDriverMessage(HDRVR hDriver, UINT message,
    /// LPARAM lParam1, LPARAM lParam2);`
    pub fn SendDriverMessage(
        hDriver: HDRVR,
        message: UINT,
        lParam1: LPARAM,
        lParam2: LPARAM,
    ) -> LRESULT;

    /// C: `HMODULE16 WINAPI GetDriverModuleHandle16(HDRVR16 hDriver);`
    pub fn GetDriverModuleHandle16(hDriver: HDRVR16) -> HMODULE16;

    /// C: `HMODULE WINAPI GetDriverModuleHandle(HDRVR hDriver);`
    pub fn GetDriverModuleHandle(hDriver: HDRVR) -> HMODULE;

    /// C: `DWORD WINAPI GetDriverFlags(HDRVR hDriver);` (недокументированный
    /// вызов; флаги возврата — Wine-only, см. `WINE_GDF_*` ниже).
    pub fn GetDriverFlags(hDriver: HDRVR) -> DWORD;
}

// =====================================================================
// Константы GetDriverFlags (Wine-only)
// =====================================================================

/// C: `#define WINE_GDF_EXIST 0x80000000`. Тип — [`DWORD`] (тип возврата
/// `GetDriverFlags`); в C литерал без суффикса — `unsigned int`.
pub const WINE_GDF_EXIST: DWORD = 0x8000_0000;
/// C: `#define WINE_GDF_16BIT 0x10000000`.
pub const WINE_GDF_16BIT: DWORD = 0x1000_0000;

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{align_of, offset_of, size_of};

    #[test]
    fn mmsyserr_constants() {
        assert_eq!(MMSYSERR_BASE, 0);
        assert_eq!(MMSYSERR_NOERROR, 0);
        assert_eq!(MMSYSERR_ERROR, 1);
        assert_eq!(MMSYSERR_BADDEVICEID, 2);
        assert_eq!(MMSYSERR_NOTENABLED, 3);
        assert_eq!(MMSYSERR_ALLOCATED, 4);
        assert_eq!(MMSYSERR_INVALHANDLE, 5);
        assert_eq!(MMSYSERR_NODRIVER, 6);
        assert_eq!(MMSYSERR_NOMEM, 7);
        assert_eq!(MMSYSERR_NOTSUPPORTED, 8);
        assert_eq!(MMSYSERR_BADERRNUM, 9);
        assert_eq!(MMSYSERR_INVALFLAG, 10);
        assert_eq!(MMSYSERR_INVALPARAM, 11);
        assert_eq!(MMSYSERR_LASTERROR, MMSYSERR_INVALPARAM);
    }

    #[test]
    fn drv_constants() {
        assert_eq!(DRV_LOAD, 0x0001);
        assert_eq!(DRV_ENABLE, 0x0002);
        assert_eq!(DRV_OPEN, 0x0003);
        assert_eq!(DRV_CLOSE, 0x0004);
        assert_eq!(DRV_DISABLE, 0x0005);
        assert_eq!(DRV_FREE, 0x0006);
        assert_eq!(DRV_CONFIGURE, 0x0007);
        assert_eq!(DRV_QUERYCONFIGURE, 0x0008);
        assert_eq!(DRV_INSTALL, 0x0009);
        assert_eq!(DRV_REMOVE, 0x000A);
        assert_eq!(DRV_EXITSESSION, 0x000B);
        assert_eq!(DRV_EXITAPPLICATION, 0x000C);
        assert_eq!(DRV_POWER, 0x000F);
        assert_eq!(DRV_RESERVED, 0x0800);
        assert_eq!(DRV_USER, 0x4000);
        assert_eq!(DRVCNF_CANCEL, 0x0000);
        assert_eq!(DRVCNF_OK, 0x0001);
        assert_eq!(DRVCNF_RESTART, 0x0002);
        assert_eq!(DRVEA_NORMALEXIT, 0x0001);
        assert_eq!(DRVEA_ABNORMALEXIT, 0x0002);
        assert_eq!(DRV_SUCCESS, 0x0001);
        assert_eq!(DRV_FAILURE, 0x0000);
    }

    #[test]
    fn gnd_and_wine_gdf_constants() {
        assert_eq!(GND_FIRSTINSTANCEONLY, 0x0000_0001);
        assert_eq!(GND_FORWARD, 0x0000_0000);
        assert_eq!(GND_REVERSE, 0x0000_0002);
        assert_eq!(WINE_GDF_EXIST, 0x8000_0000 as DWORD);
        assert_eq!(WINE_GDF_16BIT, 0x1000_0000 as DWORD);
        assert_eq!(WINE_GDF_EXIST & WINE_GDF_16BIT, 0);
    }

    #[test]
    fn drvconfiginfo16_layout() {
        // DWORD, затем два указателя: без padding сверх выравнивания DWORD
        // (c_ulong и указатель на unix одинаковой ширины).
        assert_eq!(offset_of!(DRVCONFIGINFO16, dwDCISize), 0);
        assert_eq!(
            offset_of!(DRVCONFIGINFO16, lpszDCISectionName),
            size_of::<DWORD>()
        );
        assert_eq!(
            offset_of!(DRVCONFIGINFO16, lpszDCIAliasName),
            size_of::<DWORD>() + size_of::<LPCSTR>()
        );
        assert_eq!(
            size_of::<DRVCONFIGINFO16>(),
            size_of::<DWORD>() + 2 * size_of::<LPCSTR>()
        );
        let info = DRVCONFIGINFO16 {
            dwDCISize: 24,
            lpszDCISectionName: std::ptr::null(),
            lpszDCIAliasName: std::ptr::null(),
        };
        assert_eq!(info.dwDCISize, 24);
        assert!(info.lpszDCISectionName.is_null());
        assert!(info.lpszDCIAliasName.is_null());
    }

    #[test]
    fn drvconfiginfo_layout() {
        assert_eq!(offset_of!(DRVCONFIGINFO, dwDCISize), 0);
        assert_eq!(
            offset_of!(DRVCONFIGINFO, lpszDCISectionName),
            size_of::<DWORD>()
        );
        assert_eq!(
            size_of::<DRVCONFIGINFO>(),
            size_of::<DWORD>() + 2 * size_of::<LPCWSTR>()
        );
        // 16- и 32-битный варианты различаются только типом указателей.
        assert_eq!(
            size_of::<DRVCONFIGINFO16>(),
            size_of::<DRVCONFIGINFO>()
        );
        let info: LPDRVCONFIGINFO = std::ptr::null_mut();
        assert!(info.is_null());
    }

    #[test]
    fn driverinfostruct16_layout() {
        // u16 + u16 + u16 + [i8; 128]: без padding, размер/выравнивание фикс.
        assert_eq!(offset_of!(DRIVERINFOSTRUCT16, length), 0);
        assert_eq!(offset_of!(DRIVERINFOSTRUCT16, hDriver), 2);
        assert_eq!(offset_of!(DRIVERINFOSTRUCT16, hModule), 4);
        assert_eq!(offset_of!(DRIVERINFOSTRUCT16, szAliasName), 6);
        assert_eq!(size_of::<DRIVERINFOSTRUCT16>(), 134);
        assert_eq!(align_of::<DRIVERINFOSTRUCT16>(), 2);
        let mut info = DRIVERINFOSTRUCT16::default();
        info.length = 6;
        info.hDriver = 0x1234;
        info.hModule = 0x5678;
        info.szAliasName[0] = b'S' as CHAR;
        assert_eq!(info.length, 6);
        assert_eq!(info.hDriver as u32, 0x1234);
        assert_eq!(info.hModule as u32, 0x5678);
        assert_eq!(info.szAliasName[0] as u8, b'S');
        assert_eq!(info.szAliasName.len(), 128);
    }

    #[test]
    fn handle_type_relationships() {
        // Без STRICT: HDRVR/HINSTANCE/HMODULE == UINT, 16-битные == u16.
        assert_eq!(size_of::<HDRVR>(), size_of::<UINT>());
        assert_eq!(size_of::<HMODULE>(), size_of::<HINSTANCE>());
        assert_eq!(size_of::<HDRVR16>(), size_of::<u16>());
        assert_eq!(size_of::<HMODULE16>(), size_of::<HINSTANCE16>());
        assert_eq!(size_of::<LPCSTR>(), size_of::<usize>());
        assert_eq!(size_of::<LPCWSTR>(), size_of::<usize>());
    }
}
