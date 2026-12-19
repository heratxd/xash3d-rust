//! Порт `xash3d/loader/wine/msacmdrv.h` (203 строки) — декларации
//! MSACM-драйвера (Wine/MPlayer): сообщения драйвера `ACMDM_*` от базы
//! [`ACMDM_BASE`], макрос версии [`make_acm_version`] и все структуры
//! дескрипторов/потоков. Реальной логики в заголовочнике нет — только
//! типы и константы, перенесены 1:1, структуры — `#[repr(C)]`.
//!
//! Источник включает `windef.h` и `msacm.h`; их типы здесь локальные
//! копии с меткой `DEDUP` (при центральной склейке заменить каноническими):
//! базовые [`DWORD`]/[`FOURCC`]/[`LPCSTR`]/[`LPCWSTR`]/[`LPBYTE`],
//! хэндлы [`HACMSTREAM`]/[`HACMSTREAM16`] (`DECLARE_HANDLE` в windef.h),
//! [`WAVEFORMATEX`]/[`WAVEFILTER`] (mmreg.h, `__packed__` там и здесь),
//! [`DRV_USER`] (driver.h) и [`ACMDM_RESERVED_LOW`]/[`ACMDM_BASE`] (msacm.h).
//!
//! ⚠ `DWORD`: в локальном `windef.h` это `unsigned long` (на LP64 —
//! 64 бита), здесь канонический Win32 `u32` (как в W3-B099) — см. NEEDS.
//!
//! ⚠ Стр. 22 оригинала: `#define ACMDMDRVOPENDESC_SECTIONNAME_CHARS`
//! с пустой заменой (опечатка с двойным `M` сохранена в комментарии).
//! Значения у макроса нет, потребителей в дереве нет — Rust-константы
//! для него не заводится (выдуманное число было бы неверным), см. NEEDS.
//!
//! ⚠ Квирки имён указательных алиасов оригинала сохранены как есть:
//! у `ACMDRVFORMATSUGGEST16` алиасы без суффикса 16
//! (`NPACMDRVFORMATSUGGEST`/`LPACMDRVFORMATSUGGEST`), а у
//! `ACMDRVSTREAMSIZE16`/`ACMDRVSTREAMSIZE` — один общий тег структуры
//! (здесь [`ACMDRVSTREAMSIZE16`] — type alias на [`ACMDRVSTREAMSIZE`]).

#![allow(non_camel_case_types, non_snake_case, non_upper_case_globals)]

use std::ffi::{c_char, c_void};

// ===========================================================================
// DEDUP: типы из wine/windef.h, wine/msacm.h, wine/mmreg.h, wine/driver.h
// ===========================================================================

/// DEDUP(windef.h:135): C `typedef unsigned long DWORD`; канонический Win32 — 32 бита.
pub type DWORD = u32;
/// DEDUP(windef.h): C `typedef long LONG` (Win32).
pub type LONG = i32;
/// DEDUP(windef.h): C `typedef unsigned char BYTE`.
pub type BYTE = u8;
/// DEDUP(windef.h): C `typedef unsigned short WORD`.
pub type WORD = u16;
/// DEDUP(windef.h:147): C `typedef unsigned short WCHAR`.
pub type WCHAR = u16;
/// DEDUP(windef.h): C `typedef char CHAR`.
pub type CHAR = c_char;
/// DEDUP(msacm.h:20): C `typedef DWORD FOURCC` (a four character code).
pub type FOURCC = DWORD;
/// DEDUP(windef.h:201): C `typedef const CHAR *LPCSTR`.
pub type LPCSTR = *const CHAR;
/// DEDUP(windef.h:205): C `typedef const WCHAR *LPCWSTR`.
pub type LPCWSTR = *const WCHAR;
/// DEDUP(windef.h:207): C `typedef BYTE *LPBYTE`.
pub type LPBYTE = *mut BYTE;
/// DEDUP(windef.h, `DECLARE_HANDLE(HACMSTREAM)`): opaque-хэндл, pointer-sized.
pub type HACMSTREAM = *mut c_void;
/// DEDUP(windef.h, `DECLARE_HANDLE16(HACMSTREAM)`): 16-битный вариант, здесь тот же указатель.
pub type HACMSTREAM16 = *mut c_void;

/// DEDUP(mmreg.h:53-61): C `WAVEFORMATEX` — `__attribute__((__packed__))`, 18 байт.
#[repr(C, packed)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WAVEFORMATEX {
    pub wFormatTag: WORD,
    pub nChannels: WORD,
    pub nSamplesPerSec: DWORD,
    pub nAvgBytesPerSec: DWORD,
    pub nBlockAlign: WORD,
    pub wBitsPerSample: WORD,
    pub cbSize: WORD,
}

/// DEDUP(mmreg.h): C `WAVEFORMATEX *PWAVEFORMATEX`.
pub type PWAVEFORMATEX = *mut WAVEFORMATEX;
/// DEDUP(mmreg.h): C `WAVEFORMATEX *NPWAVEFORMATEX`.
pub type NPWAVEFORMATEX = *mut WAVEFORMATEX;
/// DEDUP(mmreg.h): C `WAVEFORMATEX *LPWAVEFORMATEX`.
pub type LPWAVEFORMATEX = *mut WAVEFORMATEX;

/// DEDUP(mmreg.h:24-29): C `WAVEFILTER` — `__attribute__((__packed__))`, 32 байта.
#[repr(C, packed)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WAVEFILTER {
    pub cbStruct: DWORD,
    pub dwFilterTag: DWORD,
    pub fdwFilter: DWORD,
    pub dwReserved: [DWORD; 5],
}

/// DEDUP(mmreg.h): C `WAVEFILTER *PWAVEFILTER`.
pub type PWAVEFILTER = *mut WAVEFILTER;
/// DEDUP(mmreg.h): C `WAVEFILTER *NPWAVEFILTER`.
pub type NPWAVEFILTER = *mut WAVEFILTER;
/// DEDUP(mmreg.h): C `WAVEFILTER *LPWAVEFILTER`.
pub type LPWAVEFILTER = *mut WAVEFILTER;

/// DEDUP(driver.h:41): C `#define DRV_USER 0x4000`.
pub const DRV_USER: DWORD = 0x4000;
/// DEDUP(msacm.h:194): C `#define ACMDM_RESERVED_LOW (DRV_USER + 0x2000)` = `0x6000`.
pub const ACMDM_RESERVED_LOW: DWORD = DRV_USER + 0x2000;
/// DEDUP(msacm.h:195): C `#define ACMDM_RESERVED_HIGH (DRV_USER + 0x2FFF)`.
pub const ACMDM_RESERVED_HIGH: DWORD = DRV_USER + 0x2FFF;
/// DEDUP(msacm.h:197): C `#define ACMDM_BASE ACMDM_RESERVED_LOW`.
pub const ACMDM_BASE: DWORD = ACMDM_RESERVED_LOW;

// ===========================================================================
// Собственно msacmdrv.h: макрос версии и сообщения драйвера
// ===========================================================================

/// C: `#define MAKE_ACM_VERSION(mjr, mnr, bld) (((long)(mjr)<<24) | ((long)(mnr)<<16) | ((long)bld))`
/// (стр. 19-20). Биты не маскируются: поля перекрываются ровно как в C.
/// Здесь `long` — канонический Win32 [`LONG`] (`i32`); сдвиги — wrapping,
/// битовый результат тот же.
pub const fn make_acm_version(mjr: LONG, mnr: LONG, bld: LONG) -> LONG {
    mjr.wrapping_shl(24) | mnr.wrapping_shl(16) | bld
}

/// C-макрос `MAKE_ACM_VERSION(mjr, mnr, bld)` — обёртка над [`make_acm_version`].
#[macro_export]
#[allow(non_snake_case)]
macro_rules! MAKE_ACM_VERSION {
    ($mjr:expr, $mnr:expr, $bld:expr) => {
        $crate::make_acm_version($mjr, $mnr, $bld)
    };
}

/// C: `#define ACMDM_DRIVER_NOTIFY (ACMDM_BASE + 1)`.
pub const ACMDM_DRIVER_NOTIFY: DWORD = ACMDM_BASE + 1;
/// C: `#define ACMDM_DRIVER_DETAILS (ACMDM_BASE + 10)`.
pub const ACMDM_DRIVER_DETAILS: DWORD = ACMDM_BASE + 10;
/// C: `#define ACMDM_HARDWARE_WAVE_CAPS_INPUT (ACMDM_BASE + 20)`.
pub const ACMDM_HARDWARE_WAVE_CAPS_INPUT: DWORD = ACMDM_BASE + 20;
/// C: `#define ACMDM_HARDWARE_WAVE_CAPS_OUTPUT (ACMDM_BASE + 21)`.
pub const ACMDM_HARDWARE_WAVE_CAPS_OUTPUT: DWORD = ACMDM_BASE + 21;
/// C: `#define ACMDM_FORMATTAG_DETAILS (ACMDM_BASE + 25)`.
pub const ACMDM_FORMATTAG_DETAILS: DWORD = ACMDM_BASE + 25;
/// C: `#define ACMDM_FORMAT_DETAILS (ACMDM_BASE + 26)`.
pub const ACMDM_FORMAT_DETAILS: DWORD = ACMDM_BASE + 26;
/// C: `#define ACMDM_FORMAT_SUGGEST (ACMDM_BASE + 27)`.
pub const ACMDM_FORMAT_SUGGEST: DWORD = ACMDM_BASE + 27;
/// C: `#define ACMDM_FILTERTAG_DETAILS (ACMDM_BASE + 50)`.
pub const ACMDM_FILTERTAG_DETAILS: DWORD = ACMDM_BASE + 50;
/// C: `#define ACMDM_FILTER_DETAILS (ACMDM_BASE + 51)`.
pub const ACMDM_FILTER_DETAILS: DWORD = ACMDM_BASE + 51;
/// C: `#define ACMDM_STREAM_OPEN (ACMDM_BASE + 76)`.
pub const ACMDM_STREAM_OPEN: DWORD = ACMDM_BASE + 76;
/// C: `#define ACMDM_STREAM_CLOSE (ACMDM_BASE + 77)`.
pub const ACMDM_STREAM_CLOSE: DWORD = ACMDM_BASE + 77;
/// C: `#define ACMDM_STREAM_SIZE (ACMDM_BASE + 78)`.
pub const ACMDM_STREAM_SIZE: DWORD = ACMDM_BASE + 78;
/// C: `#define ACMDM_STREAM_CONVERT (ACMDM_BASE + 79)`.
pub const ACMDM_STREAM_CONVERT: DWORD = ACMDM_BASE + 79;
/// C: `#define ACMDM_STREAM_RESET (ACMDM_BASE + 80)`.
pub const ACMDM_STREAM_RESET: DWORD = ACMDM_BASE + 80;
/// C: `#define ACMDM_STREAM_PREPARE (ACMDM_BASE + 81)`.
pub const ACMDM_STREAM_PREPARE: DWORD = ACMDM_BASE + 81;
/// C: `#define ACMDM_STREAM_UNPREPARE (ACMDM_BASE + 82)`.
pub const ACMDM_STREAM_UNPREPARE: DWORD = ACMDM_BASE + 82;
/// C: `#define ACMDM_STREAM_UPDATE (ACMDM_BASE + 83)`.
pub const ACMDM_STREAM_UPDATE: DWORD = ACMDM_BASE + 83;

// ===========================================================================
// Структуры (стр. 50-201 оригинала), все #[repr(C)]
// ===========================================================================

/// C: `struct ACMDRVOPENDESCA` (стр. 50-61, поля — в порядке оригинала).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ACMDRVOPENDESCA {
    pub cbStruct: DWORD,
    pub fccType: FOURCC,
    pub fccComp: FOURCC,
    pub dwVersion: DWORD,
    pub dwFlags: DWORD,
    pub dwError: DWORD,
    pub pszSectionName: LPCSTR,
    pub pszAliasName: LPCSTR,
    pub dnDevNode: DWORD,
}
/// C: `ACMDRVOPENDESCA *PACMDRVOPENDESCA`.
pub type PACMDRVOPENDESCA = *mut ACMDRVOPENDESCA;

/// C: `struct ACMDRVOPENDESCW` (стр. 63-74; отличается только `LPCWSTR`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ACMDRVOPENDESCW {
    pub cbStruct: DWORD,
    pub fccType: FOURCC,
    pub fccComp: FOURCC,
    pub dwVersion: DWORD,
    pub dwFlags: DWORD,
    pub dwError: DWORD,
    pub pszSectionName: LPCWSTR,
    pub pszAliasName: LPCWSTR,
    pub dnDevNode: DWORD,
}
/// C: `ACMDRVOPENDESCW *PACMDRVOPENDESCW`.
pub type PACMDRVOPENDESCW = *mut ACMDRVOPENDESCW;

/// C: `struct ACMDRVOPENDESC16` (стр. 76-87; layout тот же, что у `A`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ACMDRVOPENDESC16 {
    pub cbStruct: DWORD,
    pub fccType: FOURCC,
    pub fccComp: FOURCC,
    pub dwVersion: DWORD,
    pub dwFlags: DWORD,
    pub dwError: DWORD,
    pub pszSectionName: LPCSTR,
    pub pszAliasName: LPCSTR,
    pub dnDevNode: DWORD,
}
/// C: `ACMDRVOPENDESC16 *NPACMDRVOPENDESC16`.
pub type NPACMDRVOPENDESC16 = *mut ACMDRVOPENDESC16;
/// C: `ACMDRVOPENDESC16 *LPACMDRVOPENDESC16`.
pub type LPACMDRVOPENDESC16 = *mut ACMDRVOPENDESC16;

/// C: `struct ACMDRVSTREAMINSTANCE16` (стр. 89-101).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ACMDRVSTREAMINSTANCE16 {
    pub cbStruct: DWORD,
    pub pwfxSrc: LPWAVEFORMATEX,
    pub pwfxDst: LPWAVEFORMATEX,
    pub pwfltr: LPWAVEFILTER,
    pub dwCallback: DWORD,
    pub dwInstance: DWORD,
    pub fdwOpen: DWORD,
    pub fdwDriver: DWORD,
    pub dwDriver: DWORD,
    pub has: HACMSTREAM16,
}
/// C: `ACMDRVSTREAMINSTANCE16 *NPACMDRVSTREAMINSTANCE16`.
pub type NPACMDRVSTREAMINSTANCE16 = *mut ACMDRVSTREAMINSTANCE16;
/// C: `ACMDRVSTREAMINSTANCE16 *LPACMDRVSTREAMINSTANCE16`.
pub type LPACMDRVSTREAMINSTANCE16 = *mut ACMDRVSTREAMINSTANCE16;

/// C: `struct ACMDRVSTREAMINSTANCE` (стр. 103-115; `P*`-указатели и `HACMSTREAM`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ACMDRVSTREAMINSTANCE {
    pub cbStruct: DWORD,
    pub pwfxSrc: PWAVEFORMATEX,
    pub pwfxDst: PWAVEFORMATEX,
    pub pwfltr: PWAVEFILTER,
    pub dwCallback: DWORD,
    pub dwInstance: DWORD,
    pub fdwOpen: DWORD,
    pub fdwDriver: DWORD,
    pub dwDriver: DWORD,
    pub has: HACMSTREAM,
}
/// C: `ACMDRVSTREAMINSTANCE *PACMDRVSTREAMINSTANCE`.
pub type PACMDRVSTREAMINSTANCE = *mut ACMDRVSTREAMINSTANCE;

/// C: `struct ACMDRVSTREAMHEADER16` (стр. 118-144).
/// `padshNext`: в C `LPACMDRVSTREAMHEADER16 *` — указатель на указатель.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ACMDRVSTREAMHEADER16 {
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
    pub fdwConvert: DWORD,
    pub padshNext: *mut LPACMDRVSTREAMHEADER16,
    pub fdwDriver: DWORD,
    pub dwDriver: DWORD,
    /* Internal fields for ACM */
    pub fdwPrepared: DWORD,
    pub dwPrepared: DWORD,
    pub pbPreparedSrc: LPBYTE,
    pub cbPreparedSrcLength: DWORD,
    pub pbPreparedDst: LPBYTE,
    pub cbPreparedDstLength: DWORD,
}
/// C: `struct ACMDRVSTREAMHEADER16 *LPACMDRVSTREAMHEADER16` (стр. 118, forward typedef).
pub type LPACMDRVSTREAMHEADER16 = *mut ACMDRVSTREAMHEADER16;
/// C: `ACMDRVSTREAMHEADER16 *NPACMDRVSTREAMHEADER16`.
pub type NPACMDRVSTREAMHEADER16 = *mut ACMDRVSTREAMHEADER16;

/// C: `struct ACMDRVSTREAMHEADER` (стр. 146-172; тот же layout, `P*`-алиас).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ACMDRVSTREAMHEADER {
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
    pub fdwConvert: DWORD,
    pub padshNext: *mut PACMDRVSTREAMHEADER,
    pub fdwDriver: DWORD,
    pub dwDriver: DWORD,
    /* Internal fields for ACM */
    pub fdwPrepared: DWORD,
    pub dwPrepared: DWORD,
    pub pbPreparedSrc: LPBYTE,
    pub cbPreparedSrcLength: DWORD,
    pub pbPreparedDst: LPBYTE,
    pub cbPreparedDstLength: DWORD,
}
/// C: `struct ACMDRVSTREAMHEADER *PACMDRVSTREAMHEADER` (стр. 146, forward typedef).
pub type PACMDRVSTREAMHEADER = *mut ACMDRVSTREAMHEADER;

/// C: `struct ACMDRVSTREAMSIZE` (стр. 174-181). В C оба имени — один тег:
/// `... ACMDRVSTREAMSIZE16, *NP..., *LP..., ACMDRVSTREAMSIZE, *PACMDRVSTREAMSIZE;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ACMDRVSTREAMSIZE {
    pub cbStruct: DWORD,
    pub fdwSize: DWORD,
    pub cbSrcLength: DWORD,
    pub cbDstLength: DWORD,
}
/// C: `ACMDRVSTREAMSIZE16` — то же имя тега, что и [`ACMDRVSTREAMSIZE`].
pub type ACMDRVSTREAMSIZE16 = ACMDRVSTREAMSIZE;
/// C: `struct ACMDRVSTREAMSIZE *NPACMDRVSTREAMSIZE16`.
pub type NPACMDRVSTREAMSIZE16 = *mut ACMDRVSTREAMSIZE;
/// C: `struct ACMDRVSTREAMSIZE *LPACMDRVSTREAMSIZE16`.
pub type LPACMDRVSTREAMSIZE16 = *mut ACMDRVSTREAMSIZE;
/// C: `ACMDRVSTREAMSIZE *PACMDRVSTREAMSIZE`.
pub type PACMDRVSTREAMSIZE = *mut ACMDRVSTREAMSIZE;

/// C: `struct ACMDRVFORMATSUGGEST16` (стр. 183-191).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ACMDRVFORMATSUGGEST16 {
    pub cbStruct: DWORD,
    pub fdwSuggest: DWORD,
    pub pwfxSrc: LPWAVEFORMATEX,
    pub cbwfxSrc: DWORD,
    pub pwfxDst: LPWAVEFORMATEX,
    pub cbwfxDst: DWORD,
}
/// C-квирк (стр. 191): алиасы без суффикса `16` — `*NPACMDRVFORMATSUGGEST`.
pub type NPACMDRVFORMATSUGGEST = *mut ACMDRVFORMATSUGGEST16;
/// C-квирк (стр. 191): `*LPACMDRVFORMATSUGGEST` (без `16`).
pub type LPACMDRVFORMATSUGGEST = *mut ACMDRVFORMATSUGGEST16;

/// C: `struct ACMDRVFORMATSUGGEST` (стр. 193-201; `P*`-указатели).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ACMDRVFORMATSUGGEST {
    pub cbStruct: DWORD,
    pub fdwSuggest: DWORD,
    pub pwfxSrc: PWAVEFORMATEX,
    pub cbwfxSrc: DWORD,
    pub pwfxDst: PWAVEFORMATEX,
    pub cbwfxDst: DWORD,
}
/// C: `ACMDRVFORMATSUGGEST *PACMDRVFORMATSUGGEST`.
pub type PACMDRVFORMATSUGGEST = *mut ACMDRVFORMATSUGGEST;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn acmdm_base_and_messages() {
        assert_eq!(DRV_USER, 0x4000);
        assert_eq!(ACMDM_RESERVED_LOW, 0x6000);
        assert_eq!(ACMDM_RESERVED_HIGH, 0x6FFF);
        assert_eq!(ACMDM_BASE, 0x6000);
        assert_eq!(ACMDM_DRIVER_NOTIFY, ACMDM_BASE + 1);
        assert_eq!(ACMDM_DRIVER_DETAILS, ACMDM_BASE + 10);
        assert_eq!(ACMDM_HARDWARE_WAVE_CAPS_INPUT, ACMDM_BASE + 20);
        assert_eq!(ACMDM_HARDWARE_WAVE_CAPS_OUTPUT, ACMDM_BASE + 21);
        assert_eq!(ACMDM_FORMATTAG_DETAILS, ACMDM_BASE + 25);
        assert_eq!(ACMDM_FORMAT_DETAILS, ACMDM_BASE + 26);
        assert_eq!(ACMDM_FORMAT_SUGGEST, ACMDM_BASE + 27);
        assert_eq!(ACMDM_FILTERTAG_DETAILS, ACMDM_BASE + 50);
        assert_eq!(ACMDM_FILTER_DETAILS, ACMDM_BASE + 51);
        assert_eq!(ACMDM_STREAM_OPEN, ACMDM_BASE + 76);
        assert_eq!(ACMDM_STREAM_CLOSE, ACMDM_BASE + 77);
        assert_eq!(ACMDM_STREAM_SIZE, ACMDM_BASE + 78);
        assert_eq!(ACMDM_STREAM_CONVERT, ACMDM_BASE + 79);
        assert_eq!(ACMDM_STREAM_RESET, ACMDM_BASE + 80);
        assert_eq!(ACMDM_STREAM_PREPARE, ACMDM_BASE + 81);
        assert_eq!(ACMDM_STREAM_UNPREPARE, ACMDM_BASE + 82);
        assert_eq!(ACMDM_STREAM_UPDATE, ACMDM_BASE + 83);
        assert_eq!(ACMDM_STREAM_UPDATE, 0x6053);
    }

    #[test]
    fn make_acm_version_matches_c_macro() {
        assert_eq!(make_acm_version(1, 0, 0), 0x0100_0000);
        assert_eq!(make_acm_version(0, 1, 0), 0x0001_0000);
        assert_eq!(make_acm_version(0, 0, 1), 1);
        assert_eq!(make_acm_version(2, 3, 4), 0x0203_0004);
        assert_eq!(crate::MAKE_ACM_VERSION!(1, 2, 3), make_acm_version(1, 2, 3));
        // без маскирования полей, как в C: bld перекрывается со старшими битами
        assert_eq!(make_acm_version(0, 0, 0x1_0000), 0x0001_0000);
    }

    #[test]
    fn dword_only_struct_sizes_and_offsets() {
        assert_eq!(core::mem::size_of::<ACMDRVSTREAMSIZE>(), 16);
        assert_eq!(core::mem::size_of::<ACMDRVSTREAMSIZE16>(), 16);
        assert_eq!(core::mem::offset_of!(ACMDRVSTREAMSIZE, cbStruct), 0);
        assert_eq!(core::mem::offset_of!(ACMDRVSTREAMSIZE, fdwSize), 4);
        assert_eq!(core::mem::offset_of!(ACMDRVSTREAMSIZE, cbSrcLength), 8);
        assert_eq!(core::mem::offset_of!(ACMDRVSTREAMSIZE, cbDstLength), 12);
    }

    #[test]
    fn packed_dep_struct_sizes() {
        assert_eq!(core::mem::size_of::<WAVEFORMATEX>(), 18);
        assert_eq!(core::mem::offset_of!(WAVEFORMATEX, nSamplesPerSec), 4);
        assert_eq!(core::mem::offset_of!(WAVEFORMATEX, cbSize), 16);
        assert_eq!(core::mem::size_of::<WAVEFILTER>(), 32);
        assert_eq!(core::mem::offset_of!(WAVEFILTER, dwReserved), 12);
    }

    #[cfg(target_pointer_width = "64")]
    #[test]
    fn struct_sizes_64bit() {
        assert_eq!(core::mem::size_of::<ACMDRVOPENDESCA>(), 48);
        assert_eq!(core::mem::size_of::<ACMDRVOPENDESCW>(), 48);
        assert_eq!(core::mem::size_of::<ACMDRVOPENDESC16>(), 48);
        assert_eq!(core::mem::offset_of!(ACMDRVOPENDESCA, pszSectionName), 24);
        assert_eq!(core::mem::offset_of!(ACMDRVOPENDESCA, dnDevNode), 40);
        assert_eq!(core::mem::size_of::<ACMDRVSTREAMINSTANCE>(), 64);
        assert_eq!(core::mem::size_of::<ACMDRVSTREAMINSTANCE16>(), 64);
        assert_eq!(core::mem::offset_of!(ACMDRVSTREAMINSTANCE, pwfxSrc), 8);
        assert_eq!(core::mem::offset_of!(ACMDRVSTREAMINSTANCE, has), 56);
        assert_eq!(core::mem::size_of::<ACMDRVSTREAMHEADER>(), 120);
        assert_eq!(core::mem::size_of::<ACMDRVSTREAMHEADER16>(), 120);
        assert_eq!(core::mem::offset_of!(ACMDRVSTREAMHEADER, pbSrc), 16);
        assert_eq!(core::mem::offset_of!(ACMDRVSTREAMHEADER, fdwConvert), 60);
        assert_eq!(core::mem::offset_of!(ACMDRVSTREAMHEADER, padshNext), 64);
        assert_eq!(core::mem::offset_of!(ACMDRVSTREAMHEADER, cbPreparedDstLength), 112);
        assert_eq!(core::mem::size_of::<ACMDRVFORMATSUGGEST>(), 40);
        assert_eq!(core::mem::size_of::<ACMDRVFORMATSUGGEST16>(), 40);
        assert_eq!(core::mem::offset_of!(ACMDRVFORMATSUGGEST, pwfxDst), 24);
    }

    #[test]
    fn defaults_are_zeroed() {
        let d = ACMDRVOPENDESCA::default();
        assert_eq!(d.cbStruct, 0);
        assert_eq!(d.fccType, 0);
        assert!(d.pszSectionName.is_null());
        assert!(d.pszAliasName.is_null());
        let w = ACMDRVOPENDESCW::default();
        assert!(w.pszSectionName.is_null());
        let h = ACMDRVSTREAMHEADER::default();
        assert_eq!(h.cbStruct, 0);
        assert!(h.pbSrc.is_null());
        assert!(h.padshNext.is_null());
        assert!(h.pbPreparedDst.is_null());
        let i = ACMDRVSTREAMINSTANCE::default();
        assert!(i.pwfxSrc.is_null());
        assert!(i.has.is_null());
        let s = ACMDRVSTREAMSIZE::default();
        assert_eq!(s.cbDstLength, 0);
        let f = ACMDRVFORMATSUGGEST::default();
        assert_eq!(f.cbwfxDst, 0);
        assert!(f.pwfxSrc.is_null());
    }
}
