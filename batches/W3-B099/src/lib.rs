//! avifmt.h - AVI file format definitions (порт Wine/MPlayer, 240 строк).
//!
//! Только типы, константы и макросы из `xash3d/loader/wine/avifmt.h`:
//! описание RIFF-формы AVI (hdrl/strl/movi, avih/strh/strf, индекс idx1)
//! живёт в комментарии оригинала и здесь не воспроизводится как код.
//! Имена типов/полей/констант сохранены 1:1 с C (отсюда allow ниже);
//! C-макросы стали `const fn` (snake_case) и типизированными `const`.
//!
//! ⚠ RECT: в локальном `windef.h` этого дерева `tagRECT` = `short[4]`
//! (стр. 601-607), а канонический Win32 `RECT` = `LONG[4]`, и именно
//! с ним размер `AVIStreamHeader` на диске равен 64 байтам (56 - с
//! short). Здесь взят канонический вариант (`LONG = i32`); расхождение
//! с локальным windef.h зафиксировано в SUMMARY.md (NEEDS) - решение
//! за центральной склейкой. Аналогично `DWORD = u32` (Win32/AVI wire),
//! хотя в windef.h это `unsigned long` (на LP64 - 64 бита).

#![allow(non_upper_case_globals, non_snake_case)]

// === DEDUP(windef.h) =========================================================
// Базовые типы приходят из `windef.h` (авифайл их только включает).
// Локальные копии с меткой DEDUP: при центральной сборке заменить на
// канонические типы windef, не плодить второй источник правды.
/// DEDUP(windef): C `typedef unsigned char BYTE`.
pub type BYTE = u8;
/// DEDUP(windef): C `typedef unsigned short WORD`.
pub type WORD = u16;
/// DEDUP(windef): C `typedef unsigned long DWORD`; ширина Win32/AVI - 32 бита.
pub type DWORD = u32;
/// DEDUP(windef): C `typedef long LONG`; поля канонического RECT (см. шапку).
pub type LONG = i32;

/// DEDUP(windef): C `tagRECT` — здесь канонический Win32-вариант с `LONG`
/// (в локальном windef.h поля `short`, см. шапку модуля и SUMMARY.md).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RECT {
    pub left: LONG,
    pub top: LONG,
    pub right: LONG,
    pub bottom: LONG,
}

// === Типы из самого avifmt.h ================================================
// В C: `typedef DWORD FOURCC` (если не задан MPLAYER_MSACM_H).
/// C `typedef DWORD FOURCC`.
pub type FOURCC = DWORD;
/// C `typedef WORD TWOCC`.
pub type TWOCC = WORD;

// === Макросы mmioFOURCC / aviTWOCC (стр. 87-96 оригинала) =====================
/// C-макрос `mmioFOURCC(ch0,ch1,ch2,ch3)`: байты в порядке ch0|ch1<<8|ch2<<16|ch3<<24.
pub const fn mmio_fourcc(ch0: BYTE, ch1: BYTE, ch2: BYTE, ch3: BYTE) -> FOURCC {
    (ch0 as DWORD) | ((ch1 as DWORD) << 8) | ((ch2 as DWORD) << 16) | ((ch3 as DWORD) << 24)
}

/// C-макрос `aviTWOCC(ch0,ch1)`: ch0|ch1<<8.
pub const fn avi_two_cc(ch0: BYTE, ch1: BYTE) -> TWOCC {
    (ch0 as WORD) | ((ch1 as WORD) << 8)
}

// === Form/list/chunk/stream FOURCC (стр. 100-130, 221-222) ===================
pub const formtypeAVI: FOURCC = mmio_fourcc(b'A', b'V', b'I', b' ');
pub const listtypeAVIHEADER: FOURCC = mmio_fourcc(b'h', b'd', b'r', b'l');
pub const ckidAVIMAINHDR: FOURCC = mmio_fourcc(b'a', b'v', b'i', b'h');
pub const listtypeSTREAMHEADER: FOURCC = mmio_fourcc(b's', b't', b'r', b'l');
pub const ckidSTREAMHEADER: FOURCC = mmio_fourcc(b's', b't', b'r', b'h');
pub const ckidSTREAMFORMAT: FOURCC = mmio_fourcc(b's', b't', b'r', b'f');
pub const ckidSTREAMHANDLERDATA: FOURCC = mmio_fourcc(b's', b't', b'r', b'd');
pub const ckidSTREAMNAME: FOURCC = mmio_fourcc(b's', b't', b'r', b'n');

pub const listtypeAVIMOVIE: FOURCC = mmio_fourcc(b'm', b'o', b'v', b'i');
pub const listtypeAVIRECORD: FOURCC = mmio_fourcc(b'r', b'e', b'c', b' ');

pub const ckidAVINEWINDEX: FOURCC = mmio_fourcc(b'i', b'd', b'x', b'1');

/// Stream types for `<fccType>` of the stream header.
pub const streamtypeVIDEO: FOURCC = mmio_fourcc(b'v', b'i', b'd', b's');
pub const streamtypeAUDIO: FOURCC = mmio_fourcc(b'a', b'u', b'd', b's');
pub const streamtypeMIDI: FOURCC = mmio_fourcc(b'm', b'i', b'd', b's');
pub const streamtypeTEXT: FOURCC = mmio_fourcc(b't', b'x', b't', b's');

/// Basic chunk types (`TWOCC`).
pub const cktypeDIBbits: TWOCC = avi_two_cc(b'd', b'b');
pub const cktypeDIBcompressed: TWOCC = avi_two_cc(b'd', b'c');
pub const cktypePALchange: TWOCC = avi_two_cc(b'p', b'c');
pub const cktypeWAVEbytes: TWOCC = avi_two_cc(b'w', b'b');

/// Chunk id to use for extra chunks for padding.
pub const ckidAVIPADDING: FOURCC = mmio_fourcc(b'J', b'U', b'N', b'K');

pub const FOURCC_RIFF: FOURCC = mmio_fourcc(b'R', b'I', b'F', b'F');
pub const FOURCC_LIST: FOURCC = mmio_fourcc(b'L', b'I', b'S', b'T');

// === Useful macros (стр. 139-153) ============================================
/// C `#define FromHex(n) (((n) >= 'A') ? ((n) + 10 - 'A') : ((n) - '0'))`.
/// Точна для валидных hex-цифр (`0-9`, `A-F`); прочие входы в C дают
/// int/отрицательные значения, здесь - wrapping u8.
pub const fn from_hex(n: BYTE) -> BYTE {
    if n >= b'A' {
        n.wrapping_add(10).wrapping_sub(b'A')
    } else {
        n.wrapping_sub(b'0')
    }
}

/// C `#define ToHex(n) ((BYTE)(((n) > 9) ? ((n) - 10 + 'A') : ((n) + '0')))`.
pub const fn to_hex(n: BYTE) -> BYTE {
    if n > 9 {
        n.wrapping_sub(10).wrapping_add(b'A')
    } else {
        n.wrapping_add(b'0')
    }
}

/// C `#define StreamFromFOURCC(fcc)` =
/// `(FromHex(LOBYTE(LOWORD(fcc))) << 4) + FromHex(HIBYTE(LOWORD(fcc)))`.
/// LOBYTE/HIBYTE/LOWORD из windef.h заинлайнены.
pub const fn stream_from_fourcc(fcc: FOURCC) -> WORD {
    let lo = (fcc & 0xFFFF) as WORD;
    let lobyte = (lo & 0xFF) as BYTE;
    let hibyte = ((lo >> 8) & 0xFF) as BYTE;
    ((from_hex(lobyte) as WORD) << 4) + (from_hex(hibyte) as WORD)
}

/// C `#define TWOCCFromFOURCC(fcc) HIWORD(fcc)`.
pub const fn twocc_from_fourcc(fcc: FOURCC) -> TWOCC {
    ((fcc >> 16) & 0xFFFF) as WORD
}

/// C `#define MAKEAVICKID(tcc, stream)` =
/// `MAKELONG((ToHex(stream & 0x0f) << 8) | ToHex((stream & 0xf0) >> 4), tcc)`;
/// stream 0-255. В C результат через LONG, биты те же - здесь FOURCC.
pub const fn make_avi_ckid(tcc: TWOCC, stream: BYTE) -> FOURCC {
    let low = ((to_hex(stream & 0x0f) as DWORD) << 8) | (to_hex((stream & 0xf0) >> 4) as DWORD);
    low | ((tcc as DWORD) << 16)
}

// === Main AVI header (стр. 159-186) ==========================================
/// Flags for use in `<dwFlags>` in MainAVIHeader.
pub const AVIF_HASINDEX: DWORD = 0x0000_0010;
pub const AVIF_MUSTUSEINDEX: DWORD = 0x0000_0020;
pub const AVIF_ISINTERLEAVED: DWORD = 0x0000_0100;
pub const AVIF_TRUSTCKTYPE: DWORD = 0x0000_0800;
pub const AVIF_WASCAPTUREFILE: DWORD = 0x0001_0000;
pub const AVIF_COPYRIGHTED: DWORD = 0x0002_0000;

/// The AVI File Header LIST chunk should be padded to this size.
pub const AVI_HEADERSIZE: DWORD = 2048;

/// Main AVI File Header (`avih` chunk), 56 байт на диске.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MainAVIHeader {
    pub dwMicroSecPerFrame: DWORD,
    pub dwMaxBytesPerSec: DWORD,
    pub dwPaddingGranularity: DWORD,
    pub dwFlags: DWORD,
    pub dwTotalFrames: DWORD,
    pub dwInitialFrames: DWORD,
    pub dwStreams: DWORD,
    pub dwSuggestedBufferSize: DWORD,
    pub dwWidth: DWORD,
    pub dwHeight: DWORD,
    pub dwReserved: [DWORD; 4],
}

// === Stream header (стр. 188-212) ============================================
pub const AVISF_DISABLED: DWORD = 0x0000_0001;
pub const AVISF_VIDEO_PALCHANGES: DWORD = 0x0001_0000;

/// Stream header (`strh` chunk), 64 байта с каноническим RECT (см. шапку).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AVIStreamHeader {
    pub fccType: FOURCC,
    pub fccHandler: FOURCC,
    pub dwFlags: DWORD,
    pub wPriority: WORD,
    pub wLanguage: WORD,
    pub dwInitialFrames: DWORD,
    pub dwScale: DWORD,
    pub dwRate: DWORD,
    pub dwStart: DWORD,
    pub dwLength: DWORD,
    pub dwSuggestedBufferSize: DWORD,
    pub dwQuality: DWORD,
    pub dwSampleSize: DWORD,
    pub rcFrame: RECT,
}

// === Index (стр. 214-230) ====================================================
/// Flags for index entries.
pub const AVIIF_LIST: DWORD = 0x0000_0001;
pub const AVIIF_KEYFRAME: DWORD = 0x0000_0010;
pub const AVIIF_NOTIME: DWORD = 0x0000_0100;
pub const AVIIF_COMPUSE: DWORD = 0x0FFF_0000;

/// Index entry (`idx1` chunk), 16 байт.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AVIINDEXENTRY {
    pub ckid: DWORD,
    pub dwFlags: DWORD,
    pub dwChunkOffset: DWORD,
    pub dwChunkLength: DWORD,
}

/// C `#define AVISTREAMREAD_CONVENIENT (-1L)`.
pub const AVISTREAMREAD_CONVENIENT: LONG = -1;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fourcc_byte_order() {
        assert_eq!(mmio_fourcc(b'A', b'V', b'I', b' '), 0x2049_5641);
        assert_eq!(formtypeAVI, 0x2049_5641);
        assert_eq!(FOURCC_RIFF, 0x4646_4952);
        assert_eq!(FOURCC_LIST, 0x5453_494C);
        assert_eq!(ckidAVIMAINHDR, mmio_fourcc(b'a', b'v', b'i', b'h'));
        assert_eq!(ckidAVIPADDING, mmio_fourcc(b'J', b'U', b'N', b'K'));
        assert_eq!(streamtypeVIDEO, mmio_fourcc(b'v', b'i', b'd', b's'));
        assert_eq!(listtypeAVIRECORD, mmio_fourcc(b'r', b'e', b'c', b' '));
    }

    #[test]
    fn two_cc_values() {
        assert_eq!(avi_two_cc(b'd', b'b'), 0x6264);
        assert_eq!(cktypeDIBbits, 0x6264);
        assert_eq!(cktypeWAVEbytes, avi_two_cc(b'w', b'b'));
        assert_eq!(cktypePALchange, avi_two_cc(b'p', b'c'));
    }

    #[test]
    fn hex_roundtrip_and_stream() {
        assert_eq!(from_hex(b'0'), 0);
        assert_eq!(from_hex(b'9'), 9);
        assert_eq!(from_hex(b'A'), 10);
        assert_eq!(from_hex(b'F'), 15);
        assert_eq!(to_hex(0), b'0');
        assert_eq!(to_hex(9), b'9');
        assert_eq!(to_hex(10), b'A');
        assert_eq!(to_hex(15), b'F');

        assert_eq!(make_avi_ckid(cktypeDIBbits, 0), mmio_fourcc(b'0', b'0', b'd', b'b'));
        assert_eq!(make_avi_ckid(cktypeWAVEbytes, 0x1A), mmio_fourcc(b'1', b'A', b'w', b'b'));
        assert_eq!(stream_from_fourcc(make_avi_ckid(cktypeWAVEbytes, 0x1A)), 0x1A);
        assert_eq!(stream_from_fourcc(make_avi_ckid(cktypeDIBbits, 0xFF)), 0xFF);
        assert_eq!(twocc_from_fourcc(make_avi_ckid(cktypeDIBcompressed, 3)), cktypeDIBcompressed);
    }

    #[test]
    fn struct_sizes() {
        assert_eq!(core::mem::size_of::<MainAVIHeader>(), 56);
        assert_eq!(core::mem::size_of::<AVIStreamHeader>(), 64);
        assert_eq!(core::mem::size_of::<AVIINDEXENTRY>(), 16);
        assert_eq!(core::mem::size_of::<RECT>(), 16);
    }

    #[test]
    fn flags_and_constants() {
        assert_eq!(AVIF_HASINDEX, 0x10);
        assert_eq!(AVIF_MUSTUSEINDEX, 0x20);
        assert_eq!(AVIF_ISINTERLEAVED, 0x100);
        assert_eq!(AVIF_TRUSTCKTYPE, 0x800);
        assert_eq!(AVIF_WASCAPTUREFILE, 0x1_0000);
        assert_eq!(AVIF_COPYRIGHTED, 0x2_0000);
        assert_eq!(AVI_HEADERSIZE, 2048);
        assert_eq!(AVISF_DISABLED, 0x1);
        assert_eq!(AVISF_VIDEO_PALCHANGES, 0x1_0000);
        assert_eq!(AVIIF_LIST, 0x1);
        assert_eq!(AVIIF_KEYFRAME, 0x10);
        assert_eq!(AVIIF_NOTIME, 0x100);
        assert_eq!(AVIIF_COMPUSE, 0x0FFF_0000);
        assert_eq!(AVISTREAMREAD_CONVENIENT, -1);
    }

    #[test]
    fn defaults_are_zeroed() {
        let h = MainAVIHeader::default();
        assert_eq!(h.dwStreams, 0);
        assert_eq!(h.dwReserved, [0; 4]);
        let s = AVIStreamHeader::default();
        assert_eq!(s.rcFrame, RECT::default());
        let e = AVIINDEXENTRY::default();
        assert_eq!(e.ckid, 0);
    }
}
