//! Порт `xash3d/loader/wine/vfw.h` (669 строк) — Wine/MPlayer
//! VideoForWindows (VFW): структуры `BITMAP*`, ICM-компрессоры (`ICOPEN`,
//! `ICCOMPRESS*`, `ICINFO`, `ICDECOMPRESS*`, `ICDRAW*`), AVI-инфо
//! (`AVISTREAMINFO*`, `AVIFILEINFO*`, `AVICOMPRESSOPTIONS`, `COMPVARS`),
//! коды ошибок `ICERR_*`/`AVIERR_*`, сообщения `ICM_*` и extern-прототипы
//! `IC*`/`VideoForWindowsVersion`.
//!
//! Граница порта: это чистый заголовочный файл — тел функций нет,
//! `IC*`-функции объявлены как `extern "C"`-символы (линковка — на
//! стороне интегратора/лоадера). Макрос-обёртки поверх `ICSendMessage`
//! портированы как `unsafe fn` с теми же именами.
//!
//! Модель данных: `long` в оригинале — 32-битный Windows `LONG`
//! (комментарии смещений `00/04/08...` и `__packed__`-структуры это
//! требуют), поэтому `long`/`LONG`/`LPARAM`/`LRESULT` здесь `i32`,
//! `short` — `i16`, `unsigned int` — `u32`. Указатели — нативные.
//! `VFWAPI`/`VFWAPIV` (в Win32 — пустые маркеры соглашения) не моделируются;
//! вариативность `VFWAPIV` игнорируется, прототипы даны по фактическому
//! списку аргументов. Закомментированные в C `ICOpenFunction`/`ICLocate`
//! не портированы.

// Чем длиннее имена — тем ближе к C: внешние символы и поля макросов
// обязаны совпадать с оригиналом байт-в-байт.
#![allow(non_camel_case_types, non_snake_case, dead_code)]

use std::ffi::c_void;

// --- dedup: типы из wine/windef.h / driver.h / winerror.h ---------------------
// integrator: dedup — заменить каноническими типами skeleton-крейта при слиянии.

/// dedup(windef.h): C `typedef char CHAR`.
pub type CHAR = i8;
/// dedup(windef.h): C `typedef unsigned short WCHAR`.
pub type WCHAR = u16;
/// dedup(windef.h): C `typedef int INT`.
pub type INT = i32;
/// dedup(windef.h): C `typedef unsigned int UINT`.
pub type UINT = u32;
/// dedup(windef.h): C `typedef long LONG` (32-битная Win-модель).
pub type LONG = i32;
/// dedup(windef.h): C `typedef LONG LPARAM`.
pub type LPARAM = i32;
/// dedup(windef.h): C `typedef LONG LRESULT`.
pub type LRESULT = i32;
/// dedup(windef.h): C `typedef int WIN_BOOL`.
pub type WIN_BOOL = i32;
/// dedup(windef.h): `HANDLE` при `STRICT` — `void*`, иначе `UINT`;
/// взята STRICT-форма (указатель), как в соседних батчах.
pub type HANDLE = *mut c_void;
/// dedup(windef.h, `DECLARE_HANDLE`): `HDRVR` — хэндл драйвера.
pub type HDRVR = *mut c_void;
/// dedup(windef.h, `DECLARE_HANDLE`): `HIC` — хэндл installable compressor.
pub type HIC = *mut c_void;
/// dedup(windef.h, `DECLARE_HANDLE`): `HPALETTE`.
pub type HPALETTE = *mut c_void;
/// dedup(windef.h, `DECLARE_HANDLE`): `HWND`.
pub type HWND = *mut c_void;
/// dedup(windef.h, `DECLARE_HANDLE`): `HDC`.
pub type HDC = *mut c_void;

/// dedup(windef.h): C `RECT` — поля `short` (windef-вариант, не `RECTL`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RECT {
    pub left: i16,
    pub top: i16,
    pub right: i16,
    pub bottom: i16,
}
/// dedup(windef.h): C `*PRECT`.
pub type PRECT = *mut RECT;
/// dedup(windef.h): C `*LPRECT`.
pub type LPRECT = *mut RECT;

/// dedup(driver.h): C `#define DRV_USER 0x4000`.
pub const DRV_USER: i32 = 0x4000;
/// dedup(winerror.h): C `#define FACILITY_ITF 4`.
pub const FACILITY_ITF: u32 = 4;
/// dedup(winerror.h): C `#define SEVERITY_ERROR 1`.
pub const SEVERITY_ERROR: u32 = 1;

/// dedup(winerror.h): C `MAKE_SCODE(sev,fac,code)` — `(SCODE)((sev<<31)|(fac<<16)|code)`.
pub const fn make_scode(sev: u32, fac: u32, code: u32) -> i32 {
    (((sev << 31) | (fac << 16) | code) as u32) as i32
}

// --- BITMAP-заголовки (vfw.h:11-40) -------------------------------------------

/// C: `BITMAPFILEHEADER` (`__packed__`, 14 байт при 4-байтном `long`).
#[repr(C, packed(1))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BITMAPFILEHEADER {
    pub bfType: i16,
    pub bfSize: i32,
    pub bfReserved1: i16,
    pub bfReserved2: i16,
    pub bfOffBits: i32,
}

/// C: `BITMAPINFOHEADER` (`__packed__`, 40 байт).
#[repr(C, packed(1))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BITMAPINFOHEADER {
    pub biSize: i32,
    pub biWidth: i32,
    pub biHeight: i32,
    pub biPlanes: i16,
    pub biBitCount: i16,
    pub biCompression: i32,
    pub biSizeImage: i32,
    pub biXPelsPerMeter: i32,
    pub biYPelsPerMeter: i32,
    pub biClrUsed: i32,
    pub biClrImportant: i32,
}
/// C: `*PBITMAPINFOHEADER`.
pub type PBITMAPINFOHEADER = *mut BITMAPINFOHEADER;
/// C: `*LPBITMAPINFOHEADER`.
pub type LPBITMAPINFOHEADER = *mut BITMAPINFOHEADER;

/// C: `BITMAPINFO`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BITMAPINFO {
    pub bmiHeader: BITMAPINFOHEADER,
    pub bmiColors: [i32; 1],
}
/// C: `*LPBITMAPINFO`.
pub type LPBITMAPINFO = *mut BITMAPINFO;

// --- DRIVERPROC / FOURCC (vfw.h:44-61) ----------------------------------------

/// C (fallback при отсутствии `MPLAYER_WINDEF_H`):
/// `typedef long (__stdcall__ *DRIVERPROC)(long,HDRVR,unsigned int,long,long);`
/// SAFETY: вызывающий обязан соблюдать Win32 `__stdcall`-ABI и валидность
/// всех указателей/хэндлов; `None` — допустимое пустое значение поля драйвера.
pub type DRIVERPROC = Option<unsafe extern "C" fn(i32, HDRVR, u32, i32, i32) -> i32>;

/// C: `#define mmioFOURCC(ch0,ch1,ch2,ch3)` — четырёхсимвольный код в `long`.
pub const fn mmio_fourcc(ch0: u8, ch1: u8, ch2: u8, ch3: u8) -> i32 {
    (ch0 as i32) | ((ch1 as i32) << 8) | ((ch2 as i32) << 16) | ((ch3 as i32) << 24)
}
/// C: `#define aviTWOCC(ch0,ch1)` — двухсимвольный код в `short`.
pub const fn avi_two_cc(ch0: u8, ch1: u8) -> i16 {
    (ch0 as i16) | ((ch1 as i16) << 8)
}

/// C: `ICTYPE_VIDEO = mmioFOURCC('v','i','d','c')`.
pub const ICTYPE_VIDEO: i32 = mmio_fourcc(b'v', b'i', b'd', b'c');
/// C: `ICTYPE_AUDIO = mmioFOURCC('a','u','d','c')`.
pub const ICTYPE_AUDIO: i32 = mmio_fourcc(b'a', b'u', b'd', b'c');

// --- WINE_HIC (vfw.h:67-79) ----------------------------------------------------

/// C: `struct tagWINE_HIC` — внутренняя структура хэндла компрессора Wine.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct WINE_HIC {
    /// `magic` — `'Smag'`.
    pub magic: i32,
    pub curthread: HANDLE,
    /// C-поле `type` (ключевое слово Rust — суффикс `_`).
    pub type_: i32,
    pub handler: i32,
    pub hdrv: HDRVR,
    /// позиция 0x14: обрабатывается `SendDriverMessage`.
    pub driverid: i32,
    /// позиция 0x18: обрабатывается `SendDriverMessage`.
    pub driverproc: DRIVERPROC,
    /// позиция 0x1c: `name?`.
    pub x1: i32,
    pub x2: i16,
    pub x3: i32,
}

// --- ICERR_* (vfw.h:82-102) -----------------------------------------------------

/// C: `ICERR_OK`.
pub const ICERR_OK: i32 = 0;
/// C: `ICERR_DONTDRAW`.
pub const ICERR_DONTDRAW: i32 = 1;
/// C: `ICERR_NEWPALETTE`.
pub const ICERR_NEWPALETTE: i32 = 2;
/// C: `ICERR_GOTOKEYFRAME`.
pub const ICERR_GOTOKEYFRAME: i32 = 3;
/// C: `ICERR_STOPDRAWING`.
pub const ICERR_STOPDRAWING: i32 = 4;
/// C: `ICERR_UNSUPPORTED`.
pub const ICERR_UNSUPPORTED: i32 = -1;
/// C: `ICERR_BADFORMAT`.
pub const ICERR_BADFORMAT: i32 = -2;
/// C: `ICERR_MEMORY`.
pub const ICERR_MEMORY: i32 = -3;
/// C: `ICERR_INTERNAL`.
pub const ICERR_INTERNAL: i32 = -4;
/// C: `ICERR_BADFLAGS`.
pub const ICERR_BADFLAGS: i32 = -5;
/// C: `ICERR_BADPARAM`.
pub const ICERR_BADPARAM: i32 = -6;
/// C: `ICERR_BADSIZE`.
pub const ICERR_BADSIZE: i32 = -7;
/// C: `ICERR_BADHANDLE`.
pub const ICERR_BADHANDLE: i32 = -8;
/// C: `ICERR_CANTUPDATE`.
pub const ICERR_CANTUPDATE: i32 = -9;
/// C: `ICERR_ABORT`.
pub const ICERR_ABORT: i32 = -10;
/// C: `ICERR_ERROR`.
pub const ICERR_ERROR: i32 = -100;
/// C: `ICERR_BADBITDEPTH`.
pub const ICERR_BADBITDEPTH: i32 = -200;
/// C: `ICERR_BADIMAGESIZE`.
pub const ICERR_BADIMAGESIZE: i32 = -201;
/// C: `ICERR_CUSTOM`.
pub const ICERR_CUSTOM: i32 = -400;

// --- ICM-сообщения (vfw.h:105-176) ----------------------------------------------

/// C: `ICM_USER = (DRV_USER+0x0000)`.
pub const ICM_USER: i32 = DRV_USER + 0x0000;
/// C: `ICM_RESERVED_LOW = (DRV_USER+0x1000)`.
pub const ICM_RESERVED_LOW: i32 = DRV_USER + 0x1000;
/// C: `ICM_RESERVED_HIGH = (DRV_USER+0x2000)`.
pub const ICM_RESERVED_HIGH: i32 = DRV_USER + 0x2000;
/// C: `ICM_RESERVED = ICM_RESERVED_LOW`.
pub const ICM_RESERVED: i32 = ICM_RESERVED_LOW;
/// C: `ICM_GETSTATE = (ICM_RESERVED+0)`.
pub const ICM_GETSTATE: i32 = ICM_RESERVED + 0;
/// C: `ICM_SETSTATE = (ICM_RESERVED+1)`.
pub const ICM_SETSTATE: i32 = ICM_RESERVED + 1;
/// C: `ICM_GETINFO = (ICM_RESERVED+2)`.
pub const ICM_GETINFO: i32 = ICM_RESERVED + 2;
/// C: `ICM_CONFIGURE = (ICM_RESERVED+10)`.
pub const ICM_CONFIGURE: i32 = ICM_RESERVED + 10;
/// C: `ICM_ABOUT = (ICM_RESERVED+11)`.
pub const ICM_ABOUT: i32 = ICM_RESERVED + 11;
/// C: `ICM_GETDEFAULTQUALITY = (ICM_RESERVED+30)`.
pub const ICM_GETDEFAULTQUALITY: i32 = ICM_RESERVED + 30;
/// C: `ICM_GETQUALITY = (ICM_RESERVED+31)`.
pub const ICM_GETQUALITY: i32 = ICM_RESERVED + 31;
/// C: `ICM_SETQUALITY = (ICM_RESERVED+32)`.
pub const ICM_SETQUALITY: i32 = ICM_RESERVED + 32;
/// C: `ICM_SET = (ICM_RESERVED+40)`.
pub const ICM_SET: i32 = ICM_RESERVED + 40;
/// C: `ICM_GET = (ICM_RESERVED+41)`.
pub const ICM_GET: i32 = ICM_RESERVED + 41;
/// C: `ICM_FRAMERATE = mmioFOURCC('F','r','m','R')`.
pub const ICM_FRAMERATE: i32 = mmio_fourcc(b'F', b'r', b'm', b'R');
/// C: `ICM_KEYFRAMERATE = mmioFOURCC('K','e','y','R')`.
pub const ICM_KEYFRAMERATE: i32 = mmio_fourcc(b'K', b'e', b'y', b'R');
/// C: `ICM_COMPRESS_GET_FORMAT = (ICM_USER+4)`.
pub const ICM_COMPRESS_GET_FORMAT: i32 = ICM_USER + 4;
/// C: `ICM_COMPRESS_GET_SIZE = (ICM_USER+5)`.
pub const ICM_COMPRESS_GET_SIZE: i32 = ICM_USER + 5;
/// C: `ICM_COMPRESS_QUERY = (ICM_USER+6)`.
pub const ICM_COMPRESS_QUERY: i32 = ICM_USER + 6;
/// C: `ICM_COMPRESS_BEGIN = (ICM_USER+7)`.
pub const ICM_COMPRESS_BEGIN: i32 = ICM_USER + 7;
/// C: `ICM_COMPRESS = (ICM_USER+8)`.
pub const ICM_COMPRESS: i32 = ICM_USER + 8;
/// C: `ICM_COMPRESS_END = (ICM_USER+9)`.
pub const ICM_COMPRESS_END: i32 = ICM_USER + 9;
/// C: `ICM_DECOMPRESS_GET_FORMAT = (ICM_USER+10)`.
pub const ICM_DECOMPRESS_GET_FORMAT: i32 = ICM_USER + 10;
/// C: `ICM_DECOMPRESS_QUERY = (ICM_USER+11)`.
pub const ICM_DECOMPRESS_QUERY: i32 = ICM_USER + 11;
/// C: `ICM_DECOMPRESS_BEGIN = (ICM_USER+12)`.
pub const ICM_DECOMPRESS_BEGIN: i32 = ICM_USER + 12;
/// C: `ICM_DECOMPRESS = (ICM_USER+13)`.
pub const ICM_DECOMPRESS: i32 = ICM_USER + 13;
/// C: `ICM_DECOMPRESS_END = (ICM_USER+14)`.
pub const ICM_DECOMPRESS_END: i32 = ICM_USER + 14;
/// C: `ICM_DECOMPRESS_SET_PALETTE = (ICM_USER+29)`.
pub const ICM_DECOMPRESS_SET_PALETTE: i32 = ICM_USER + 29;
/// C: `ICM_DECOMPRESS_GET_PALETTE = (ICM_USER+30)`.
pub const ICM_DECOMPRESS_GET_PALETTE: i32 = ICM_USER + 30;
/// C: `ICM_DRAW_QUERY = (ICM_USER+31)`.
pub const ICM_DRAW_QUERY: i32 = ICM_USER + 31;
/// C: `ICM_DRAW_BEGIN = (ICM_USER+15)`.
pub const ICM_DRAW_BEGIN: i32 = ICM_USER + 15;
/// C: `ICM_DRAW_GET_PALETTE = (ICM_USER+16)`.
pub const ICM_DRAW_GET_PALETTE: i32 = ICM_USER + 16;
/// C: `ICM_DRAW_START = (ICM_USER+18)`.
pub const ICM_DRAW_START: i32 = ICM_USER + 18;
/// C: `ICM_DRAW_STOP = (ICM_USER+19)`.
pub const ICM_DRAW_STOP: i32 = ICM_USER + 19;
/// C: `ICM_DRAW_END = (ICM_USER+21)`.
pub const ICM_DRAW_END: i32 = ICM_USER + 21;
/// C: `ICM_DRAW_GETTIME = (ICM_USER+32)`.
pub const ICM_DRAW_GETTIME: i32 = ICM_USER + 32;
/// C: `ICM_DRAW = (ICM_USER+33)`.
pub const ICM_DRAW: i32 = ICM_USER + 33;
/// C: `ICM_DRAW_WINDOW = (ICM_USER+34)`.
pub const ICM_DRAW_WINDOW: i32 = ICM_USER + 34;
/// C: `ICM_DRAW_SETTIME = (ICM_USER+35)`.
pub const ICM_DRAW_SETTIME: i32 = ICM_USER + 35;
/// C: `ICM_DRAW_REALIZE = (ICM_USER+36)`.
pub const ICM_DRAW_REALIZE: i32 = ICM_USER + 36;
/// C: `ICM_DRAW_FLUSH = (ICM_USER+37)`.
pub const ICM_DRAW_FLUSH: i32 = ICM_USER + 37;
/// C: `ICM_DRAW_RENDERBUFFER = (ICM_USER+38)`.
pub const ICM_DRAW_RENDERBUFFER: i32 = ICM_USER + 38;
/// C: `ICM_DRAW_START_PLAY = (ICM_USER+39)`.
pub const ICM_DRAW_START_PLAY: i32 = ICM_USER + 39;
/// C: `ICM_DRAW_STOP_PLAY = (ICM_USER+40)`.
pub const ICM_DRAW_STOP_PLAY: i32 = ICM_USER + 40;
/// C: `ICM_DRAW_SUGGESTFORMAT = (ICM_USER+50)`.
pub const ICM_DRAW_SUGGESTFORMAT: i32 = ICM_USER + 50;
/// C: `ICM_DRAW_CHANGEPALETTE = (ICM_USER+51)`.
pub const ICM_DRAW_CHANGEPALETTE: i32 = ICM_USER + 51;
/// C: `ICM_GETBUFFERSWANTED = (ICM_USER+41)`.
pub const ICM_GETBUFFERSWANTED: i32 = ICM_USER + 41;
/// C: `ICM_GETDEFAULTKEYFRAMERATE = (ICM_USER+42)`.
pub const ICM_GETDEFAULTKEYFRAMERATE: i32 = ICM_USER + 42;
/// C: `ICM_DECOMPRESSEX_BEGIN = (ICM_USER+60)`.
pub const ICM_DECOMPRESSEX_BEGIN: i32 = ICM_USER + 60;
/// C: `ICM_DECOMPRESSEX_QUERY = (ICM_USER+61)`.
pub const ICM_DECOMPRESSEX_QUERY: i32 = ICM_USER + 61;
/// C: `ICM_DECOMPRESSEX = (ICM_USER+62)`.
pub const ICM_DECOMPRESSEX: i32 = ICM_USER + 62;
/// C: `ICM_DECOMPRESSEX_END = (ICM_USER+63)`.
pub const ICM_DECOMPRESSEX_END: i32 = ICM_USER + 63;
/// C: `ICM_COMPRESS_FRAMES_INFO = (ICM_USER+70)`.
pub const ICM_COMPRESS_FRAMES_INFO: i32 = ICM_USER + 70;
/// C: `ICM_SET_STATUS_PROC = (ICM_USER+72)`.
pub const ICM_SET_STATUS_PROC: i32 = ICM_USER + 72;

// --- ICOPEN / ICCOMPRESS (vfw.h:180-208) ----------------------------------------

/// C: `ICOPEN`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct ICOPEN {
    pub dwSize: i32,
    pub fccType: i32,
    pub fccHandler: i32,
    pub dwVersion: i32,
    pub dwFlags: i32,
    pub dwError: LRESULT,
    pub pV1Reserved: *mut c_void,
    pub pV2Reserved: *mut c_void,
    pub dnDevNode: i32,
}
/// C: `*LPICOPEN`.
pub type LPICOPEN = *mut ICOPEN;

/// C: `ICCOMPRESS_KEYFRAME 0x00000001L`.
pub const ICCOMPRESS_KEYFRAME: i32 = 0x0000_0001;

/// C: `ICCOMPRESS`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct ICCOMPRESS {
    pub dwFlags: i32,
    pub lpbiOutput: LPBITMAPINFOHEADER,
    pub lpOutput: *mut c_void,
    pub lpbiInput: LPBITMAPINFOHEADER,
    pub lpInput: *const c_void,
    pub lpckid: *mut i32,
    pub lpdwFlags: *mut i32,
    pub lFrameNum: i32,
    pub dwFrameSize: i32,
    pub dwQuality: i32,
    pub lpbiPrev: LPBITMAPINFOHEADER,
    pub lpPrev: *mut c_void,
}

// --- ICCOMPRESSFRAMES (vfw.h:264-282) -------------------------------------------

/// C: `ICCOMPRESSFRAMES_PADDING 0x00000001`.
pub const ICCOMPRESSFRAMES_PADDING: i32 = 0x0000_0001;

/// C: поле `GetData`: `long CALLBACK (*GetData)(LPARAM,long,void*,long)`.
/// SAFETY: колбэк обязан возвращать `long`, не выходить за `len` байт `lpBits`
/// и соблюдать Win32 `CALLBACK`-ABI; вызывающий обязан держать `lInput`
/// валидным на всё время компрессии. `None` — допустимое пустое поле.
pub type ICCOMPRESSFRAMES_GETDATA =
    Option<unsafe extern "C" fn(LPARAM, i32, *mut c_void, i32) -> i32>;
/// C: поле `PutData`: `long CALLBACK (*PutData)(LPARAM,long,void*,long)`.
/// SAFETY: см. [`ICCOMPRESSFRAMES_GETDATA`].
pub type ICCOMPRESSFRAMES_PUTDATA =
    Option<unsafe extern "C" fn(LPARAM, i32, *mut c_void, i32) -> i32>;

/// C: `ICCOMPRESSFRAMES`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct ICCOMPRESSFRAMES {
    pub dwFlags: i32,
    pub lpbiOutput: LPBITMAPINFOHEADER,
    pub lOutput: LPARAM,
    pub lpbiInput: LPBITMAPINFOHEADER,
    pub lInput: LPARAM,
    pub lStartFrame: i32,
    pub lFrameCount: i32,
    pub lQuality: i32,
    pub lDataRate: i32,
    pub lKeyRate: i32,
    pub dwRate: i32,
    pub dwScale: i32,
    pub dwOverheadPerFrame: i32,
    pub dwReserved2: i32,
    pub GetData: ICCOMPRESSFRAMES_GETDATA,
    pub PutData: ICCOMPRESSFRAMES_PUTDATA,
}

// --- Режимы ICOpen / качество / ICINFO (vfw.h:284-323) ---------------------------

/// C: `ICMODE_COMPRESS`.
pub const ICMODE_COMPRESS: i32 = 1;
/// C: `ICMODE_DECOMPRESS`.
pub const ICMODE_DECOMPRESS: i32 = 2;
/// C: `ICMODE_FASTDECOMPRESS`.
pub const ICMODE_FASTDECOMPRESS: i32 = 3;
/// C: `ICMODE_QUERY`.
pub const ICMODE_QUERY: i32 = 4;
/// C: `ICMODE_FASTCOMPRESS`.
pub const ICMODE_FASTCOMPRESS: i32 = 5;
/// C: `ICMODE_DRAW`.
pub const ICMODE_DRAW: i32 = 8;
/// C: `ICQUALITY_LOW`.
pub const ICQUALITY_LOW: i32 = 0;
/// C: `ICQUALITY_HIGH`.
pub const ICQUALITY_HIGH: i32 = 10000;
/// C: `ICQUALITY_DEFAULT`.
pub const ICQUALITY_DEFAULT: i32 = -1;

/// C: `ICINFO`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ICINFO {
    pub dwSize: i32,
    pub fccType: i32,
    pub fccHandler: i32,
    pub dwFlags: i32,
    pub dwVersion: i32,
    pub dwVersionICM: i32,
    pub szName: [WCHAR; 16],
    pub szDescription: [WCHAR; 128],
    pub szDriver: [WCHAR; 128],
}

/// C: `VIDCF_QUALITY 0x0001` — supports quality.
pub const VIDCF_QUALITY: i32 = 0x0001;
/// C: `VIDCF_CRUNCH 0x0002` — supports crunching to a frame size.
pub const VIDCF_CRUNCH: i32 = 0x0002;
/// C: `VIDCF_TEMPORAL 0x0004` — supports inter-frame compress.
pub const VIDCF_TEMPORAL: i32 = 0x0004;
/// C: `VIDCF_COMPRESSFRAMES 0x0008` — wants the compress all frames message.
pub const VIDCF_COMPRESSFRAMES: i32 = 0x0008;
/// C: `VIDCF_DRAW 0x0010` — supports drawing.
pub const VIDCF_DRAW: i32 = 0x0010;
/// C: `VIDCF_FASTTEMPORALC 0x0020` — does not need prev frame on compress.
pub const VIDCF_FASTTEMPORALC: i32 = 0x0020;
/// C: `VIDCF_FASTTEMPORALD 0x0080` — does not need prev frame on decompress.
pub const VIDCF_FASTTEMPORALD: i32 = 0x0080;
/// C: `VIDCF_QUALITYTIME 0x0040` — supports temporal quality.
pub const VIDCF_QUALITYTIME: i32 = 0x0040;
/// C: `VIDCF_FASTTEMPORAL = (VIDCF_FASTTEMPORALC|VIDCF_FASTTEMPORALD)`.
pub const VIDCF_FASTTEMPORAL: i32 = VIDCF_FASTTEMPORALC | VIDCF_FASTTEMPORALD;

// --- ICM_ABOUT / ICM_CONFIGURE шорткаты (vfw.h:328-341) ---------------------------

/// C: `ICMF_ABOUT_QUERY 0x00000001`.
pub const ICMF_ABOUT_QUERY: i32 = 0x0000_0001;
/// C: `ICMF_CONFIGURE_QUERY 0x00000001`.
pub const ICMF_CONFIGURE_QUERY: i32 = 0x0000_0001;

// --- Декод (vfw.h:344-376) -------------------------------------------------------

/// C: `ICDECOMPRESS_HURRYUP 0x80000000` — don't draw just buffer (hurry up!).
/// Битовая маска в `long`; как `i32` это отрицательное значение.
pub const ICDECOMPRESS_HURRYUP: i32 = 0x8000_0000u32 as i32;
/// C: `ICDECOMPRESS_UPDATE 0x40000000` — don't draw just update screen.
pub const ICDECOMPRESS_UPDATE: i32 = 0x4000_0000u32 as i32;
/// C: `ICDECOMPRESS_PREROL 0x20000000` — this frame is before real start.
pub const ICDECOMPRESS_PREROL: i32 = 0x2000_0000u32 as i32;
/// C: `ICDECOMPRESS_NULLFRAME 0x10000000` — repeat last frame.
pub const ICDECOMPRESS_NULLFRAME: i32 = 0x1000_0000u32 as i32;
/// C: `ICDECOMPRESS_NOTKEYFRAME 0x08000000` — this frame is not a key frame.
pub const ICDECOMPRESS_NOTKEYFRAME: i32 = 0x0800_0000u32 as i32;

/// C: `ICDECOMPRESS`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct ICDECOMPRESS {
    pub dwFlags: i32,
    pub lpbiInput: LPBITMAPINFOHEADER,
    pub lpInput: *const c_void,
    pub lpbiOutput: LPBITMAPINFOHEADER,
    pub lpOutput: *mut c_void,
    pub ckid: i32,
}

/// C: `ICDECOMPRESSEX`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct ICDECOMPRESSEX {
    pub dwFlags: i32,
    pub lpbiSrc: LPBITMAPINFOHEADER,
    pub lpSrc: *const c_void,
    pub lpbiDst: LPBITMAPINFOHEADER,
    pub lpDst: *mut c_void,
    pub xDst: INT,
    pub yDst: INT,
    pub dxDst: INT,
    pub dyDst: INT,
    pub xSrc: INT,
    pub ySrc: INT,
    pub dxSrc: INT,
    pub dySrc: INT,
}

// --- ICDRAW (vfw.h:432-498) --------------------------------------------------------

/// C: `ICDRAW_QUERY 0x00000001L` — test for support.
pub const ICDRAW_QUERY: i32 = 0x0000_0001;
/// C: `ICDRAW_FULLSCREEN 0x00000002L` — draw to full screen.
pub const ICDRAW_FULLSCREEN: i32 = 0x0000_0002;
/// C: `ICDRAW_HDC 0x00000004L` — draw to a HDC/HWND.
pub const ICDRAW_HDC: i32 = 0x0000_0004;
/// C: `ICDRAW_HURRYUP 0x80000000L` — don't draw just buffer (hurry up!).
pub const ICDRAW_HURRYUP: i32 = 0x8000_0000u32 as i32;
/// C: `ICDRAW_UPDATE 0x40000000L` — don't draw just update screen.
pub const ICDRAW_UPDATE: i32 = 0x4000_0000u32 as i32;
/// C: `ICDRAW_PREROLL 0x20000000L` — this frame is before real start.
pub const ICDRAW_PREROLL: i32 = 0x2000_0000u32 as i32;
/// C: `ICDRAW_NULLFRAME 0x10000000L` — repeat last frame.
pub const ICDRAW_NULLFRAME: i32 = 0x1000_0000u32 as i32;
/// C: `ICDRAW_NOTKEYFRAME 0x08000000L` — this frame is not a key frame.
pub const ICDRAW_NOTKEYFRAME: i32 = 0x0800_0000u32 as i32;

/// C: структура параметра `ICM_DRAW_BEGIN`
/// (как передаётся в сообщение; «correct only for Win32?» по C-комментарию).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct ICDRAWBEGIN {
    pub dwFlags: i32,
    pub hpal: HPALETTE,
    pub hwnd: HWND,
    pub hdc: HDC,
    pub xDst: INT,
    pub yDst: INT,
    pub dxDst: INT,
    pub dyDst: INT,
    pub lpbi: LPBITMAPINFOHEADER,
    pub xSrc: INT,
    pub ySrc: INT,
    pub dxSrc: INT,
    pub dySrc: INT,
    pub dwRate: i32,
    pub dwScale: i32,
}

/// C: `ICDRAW`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct ICDRAW {
    pub dwFlags: i32,
    pub lpFormat: *mut c_void,
    pub lpData: *mut c_void,
    pub cbData: i32,
    pub lTime: i32,
}

// --- AVI-инфо (vfw.h:503-598) --------------------------------------------------------

/// C: `AVIGETFRAMEF_BESTDISPLAYFMT 1`.
pub const AVIGETFRAMEF_BESTDISPLAYFMT: i32 = 1;

/// C: `AVISTREAMINFOA`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AVISTREAMINFOA {
    pub fccType: i32,
    pub fccHandler: i32,
    pub dwFlags: i32,
    pub dwCaps: i32,
    pub wPriority: i16,
    pub wLanguage: i16,
    pub dwScale: i32,
    pub dwRate: i32,
    pub dwStart: i32,
    pub dwLength: i32,
    pub dwInitialFrames: i32,
    pub dwSuggestedBufferSize: i32,
    pub dwQuality: i32,
    pub dwSampleSize: i32,
    pub rcFrame: RECT,
    pub dwEditCount: i32,
    pub dwFormatChangeCount: i32,
    pub szName: [CHAR; 64],
}
/// C: `*LPAVISTREAMINFOA`.
pub type LPAVISTREAMINFOA = *mut AVISTREAMINFOA;
/// C: `*PAVISTREAMINFOA`.
pub type PAVISTREAMINFOA = *mut AVISTREAMINFOA;

/// C: `AVISTREAMINFOW`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AVISTREAMINFOW {
    pub fccType: i32,
    pub fccHandler: i32,
    pub dwFlags: i32,
    pub dwCaps: i32,
    pub wPriority: i16,
    pub wLanguage: i16,
    pub dwScale: i32,
    pub dwRate: i32,
    pub dwStart: i32,
    pub dwLength: i32,
    pub dwInitialFrames: i32,
    pub dwSuggestedBufferSize: i32,
    pub dwQuality: i32,
    pub dwSampleSize: i32,
    pub rcFrame: RECT,
    pub dwEditCount: i32,
    pub dwFormatChangeCount: i32,
    pub szName: [WCHAR; 64],
}
/// C: `*LPAVISTREAMINFOW`.
pub type LPAVISTREAMINFOW = *mut AVISTREAMINFOW;
/// C: `*PAVISTREAMINFOW`.
pub type PAVISTREAMINFOW = *mut AVISTREAMINFOW;

/// C: `DECL_WINELIB_TYPE_AW(AVISTREAMINFO)` — без `UNICODE` выбирается `A`.
pub type AVISTREAMINFO = AVISTREAMINFOA;
/// C: `DECL_WINELIB_TYPE_AW(LPAVISTREAMINFO)`.
pub type LPAVISTREAMINFO = LPAVISTREAMINFOA;
/// C: `DECL_WINELIB_TYPE_AW(PAVISTREAMINFO)`.
pub type PAVISTREAMINFO = PAVISTREAMINFOA;

/// C: `AVISTREAMINFO_DISABLED 0x00000001`.
pub const AVISTREAMINFO_DISABLED: i32 = 0x0000_0001;
/// C: `AVISTREAMINFO_FORMATCHANGES 0x00010000`.
pub const AVISTREAMINFO_FORMATCHANGES: i32 = 0x0001_0000;

/// C: `AVIFILEINFO_HASINDEX 0x00000010`.
pub const AVIFILEINFO_HASINDEX: i32 = 0x0000_0010;
/// C: `AVIFILEINFO_MUSTUSEINDEX 0x00000020`.
pub const AVIFILEINFO_MUSTUSEINDEX: i32 = 0x0000_0020;
/// C: `AVIFILEINFO_ISINTERLEAVED 0x00000100`.
pub const AVIFILEINFO_ISINTERLEAVED: i32 = 0x0000_0100;
/// C: `AVIFILEINFO_WASCAPTUREFILE 0x00010000`.
pub const AVIFILEINFO_WASCAPTUREFILE: i32 = 0x0001_0000;
/// C: `AVIFILEINFO_COPYRIGHTED 0x00020000`.
pub const AVIFILEINFO_COPYRIGHTED: i32 = 0x0002_0000;
/// C: `AVIFILECAPS_CANREAD 0x00000001`.
pub const AVIFILECAPS_CANREAD: i32 = 0x0000_0001;
/// C: `AVIFILECAPS_CANWRITE 0x00000002`.
pub const AVIFILECAPS_CANWRITE: i32 = 0x0000_0002;
/// C: `AVIFILECAPS_ALLKEYFRAMES 0x00000010`.
pub const AVIFILECAPS_ALLKEYFRAMES: i32 = 0x0000_0010;
/// C: `AVIFILECAPS_NOCOMPRESSION 0x00000020`.
pub const AVIFILECAPS_NOCOMPRESSION: i32 = 0x0000_0020;

/// C: `AVIFILEINFOW`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AVIFILEINFOW {
    pub dwMaxBytesPerSec: i32,
    pub dwFlags: i32,
    pub dwCaps: i32,
    pub dwStreams: i32,
    pub dwSuggestedBufferSize: i32,
    pub dwWidth: i32,
    pub dwHeight: i32,
    pub dwScale: i32,
    pub dwRate: i32,
    pub dwLength: i32,
    pub dwEditCount: i32,
    pub szFileType: [WCHAR; 64],
}
/// C: `*LPAVIFILEINFOW`.
pub type LPAVIFILEINFOW = *mut AVIFILEINFOW;
/// C: `*PAVIFILEINFOW`.
pub type PAVIFILEINFOW = *mut AVIFILEINFOW;

/// C: `AVIFILEINFOA`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AVIFILEINFOA {
    pub dwMaxBytesPerSec: i32,
    pub dwFlags: i32,
    pub dwCaps: i32,
    pub dwStreams: i32,
    pub dwSuggestedBufferSize: i32,
    pub dwWidth: i32,
    pub dwHeight: i32,
    pub dwScale: i32,
    pub dwRate: i32,
    pub dwLength: i32,
    pub dwEditCount: i32,
    pub szFileType: [CHAR; 64],
}
/// C: `*LPAVIFILEINFOA`.
pub type LPAVIFILEINFOA = *mut AVIFILEINFOA;
/// C: `*PAVIFILEINFOA`.
pub type PAVIFILEINFOA = *mut AVIFILEINFOA;

/// C: `DECL_WINELIB_TYPE_AW(AVIFILEINFO)` — без `UNICODE` выбирается `A`.
pub type AVIFILEINFO = AVIFILEINFOA;
/// C: `DECL_WINELIB_TYPE_AW(PAVIFILEINFO)`.
pub type PAVIFILEINFO = PAVIFILEINFOA;
/// C: `DECL_WINELIB_TYPE_AW(LPAVIFILEINFO)`.
pub type LPAVIFILEINFO = LPAVIFILEINFOA;

// --- AVICOMPRESSOPTIONS / COMPVARS (vfw.h:601-641) ----------------------------------

/// C: `AVICOMPRESSF_INTERLEAVE 0x00000001`.
pub const AVICOMPRESSF_INTERLEAVE: i32 = 0x0000_0001;
/// C: `AVICOMPRESSF_DATARATE 0x00000002`.
pub const AVICOMPRESSF_DATARATE: i32 = 0x0000_0002;
/// C: `AVICOMPRESSF_KEYFRAMES 0x00000004`.
pub const AVICOMPRESSF_KEYFRAMES: i32 = 0x0000_0004;
/// C: `AVICOMPRESSF_VALID 0x00000008`.
pub const AVICOMPRESSF_VALID: i32 = 0x0000_0008;

/// C: `AVICOMPRESSOPTIONS`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct AVICOMPRESSOPTIONS {
    pub fccType: i32,
    pub fccHandler: i32,
    pub dwKeyFrameEvery: i32,
    pub dwQuality: i32,
    pub dwBytesPerSecond: i32,
    pub dwFlags: i32,
    pub lpFormat: *mut c_void,
    pub cbFormat: i32,
    pub lpParms: *mut c_void,
    pub cbParms: i32,
    pub dwInterleaveEvery: i32,
}
/// C: `*LPAVICOMPRESSOPTIONS`.
pub type LPAVICOMPRESSOPTIONS = *mut AVICOMPRESSOPTIONS;
/// C: `*PAVICOMPRESSOPTIONS`.
pub type PAVICOMPRESSOPTIONS = *mut AVICOMPRESSOPTIONS;

/// C: `COMPVARS` (`cbSize` выставлять в `sizeof(COMPVARS)` перед `ICCompressorChoose`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct COMPVARS {
    pub cbSize: i32,
    pub dwFlags: i32,
    pub hic: HIC,
    pub fccType: i32,
    pub fccHandler: i32,
    pub lpbiIn: LPBITMAPINFO,
    pub lpbiOut: LPBITMAPINFO,
    pub lpBitsOut: *mut c_void,
    pub lpBitsPrev: *mut c_void,
    pub lFrame: i32,
    pub lKey: i32,
    pub lDataRate: i32,
    pub lQ: i32,
    pub lKeyCount: i32,
    pub lpState: *mut c_void,
    pub cbState: i32,
}
/// C: `*PCOMPVARS`.
pub type PCOMPVARS = *mut COMPVARS;

// --- AVIERR_* (vfw.h:646-667) ---------------------------------------------------------

/// C: `AVIERR_OK 0`.
pub const AVIERR_OK: i32 = 0;
/// C: `MAKE_AVIERR(error) = MAKE_SCODE(SEVERITY_ERROR,FACILITY_ITF,0x4000+error)`.
pub const fn make_avierr(error: u32) -> i32 {
    make_scode(SEVERITY_ERROR, FACILITY_ITF, 0x4000 + error)
}
/// C: `AVIERR_UNSUPPORTED = MAKE_AVIERR(101)`.
pub const AVIERR_UNSUPPORTED: i32 = make_avierr(101);
/// C: `AVIERR_BADFORMAT = MAKE_AVIERR(102)`.
pub const AVIERR_BADFORMAT: i32 = make_avierr(102);
/// C: `AVIERR_MEMORY = MAKE_AVIERR(103)`.
pub const AVIERR_MEMORY: i32 = make_avierr(103);
/// C: `AVIERR_INTERNAL = MAKE_AVIERR(104)`.
pub const AVIERR_INTERNAL: i32 = make_avierr(104);
/// C: `AVIERR_BADFLAGS = MAKE_AVIERR(105)`.
pub const AVIERR_BADFLAGS: i32 = make_avierr(105);
/// C: `AVIERR_BADPARAM = MAKE_AVIERR(106)`.
pub const AVIERR_BADPARAM: i32 = make_avierr(106);
/// C: `AVIERR_BADSIZE = MAKE_AVIERR(107)`.
pub const AVIERR_BADSIZE: i32 = make_avierr(107);
/// C: `AVIERR_BADHANDLE = MAKE_AVIERR(108)`.
pub const AVIERR_BADHANDLE: i32 = make_avierr(108);
/// C: `AVIERR_FILEREAD = MAKE_AVIERR(109)`.
pub const AVIERR_FILEREAD: i32 = make_avierr(109);
/// C: `AVIERR_FILEWRITE = MAKE_AVIERR(110)`.
pub const AVIERR_FILEWRITE: i32 = make_avierr(110);
/// C: `AVIERR_FILEOPEN = MAKE_AVIERR(111)`.
pub const AVIERR_FILEOPEN: i32 = make_avierr(111);
/// C: `AVIERR_COMPRESSOR = MAKE_AVIERR(112)`.
pub const AVIERR_COMPRESSOR: i32 = make_avierr(112);
/// C: `AVIERR_NOCOMPRESSOR = MAKE_AVIERR(113)`.
pub const AVIERR_NOCOMPRESSOR: i32 = make_avierr(113);
/// C: `AVIERR_READONLY = MAKE_AVIERR(114)`.
pub const AVIERR_READONLY: i32 = make_avierr(114);
/// C: `AVIERR_NODATA = MAKE_AVIERR(115)`.
pub const AVIERR_NODATA: i32 = make_avierr(115);
/// C: `AVIERR_BUFFERTOOSMALL = MAKE_AVIERR(116)`.
pub const AVIERR_BUFFERTOOSMALL: i32 = make_avierr(116);
/// C: `AVIERR_CANTCOMPRESS = MAKE_AVIERR(117)`.
pub const AVIERR_CANTCOMPRESS: i32 = make_avierr(117);
/// C: `AVIERR_USERABORT = MAKE_AVIERR(198)`.
pub const AVIERR_USERABORT: i32 = make_avierr(198);
/// C: `AVIERR_ERROR = MAKE_AVIERR(199)`.
pub const AVIERR_ERROR: i32 = make_avierr(199);

// --- extern-прототипы VFW (vfw.h:211-218, 379-381, 437-500) ----------------------------

unsafe extern "C" {
    /// C: `long VideoForWindowsVersion(void);`
    pub fn VideoForWindowsVersion() -> i32;
    /// C: `long ICCompress(HIC,long,LPBITMAPINFOHEADER,void*,LPBITMAPINFOHEADER,void*,long*,long*,long,long,long,LPBITMAPINFOHEADER,void*);`
    pub fn ICCompress(
        hic: HIC,
        dwFlags: i32,
        lpbiOutput: LPBITMAPINFOHEADER,
        lpData: *mut c_void,
        lpbiInput: LPBITMAPINFOHEADER,
        lpBits: *mut c_void,
        lpckid: *mut i32,
        lpdwFlags: *mut i32,
        lFrameNum: i32,
        dwFrameSize: i32,
        dwQuality: i32,
        lpbiPrev: LPBITMAPINFOHEADER,
        lpPrev: *mut c_void,
    ) -> i32;
    /// C: `long ICDecompress(HIC,long,LPBITMAPINFOHEADER,void*,LPBITMAPINFOHEADER,void*);`
    pub fn ICDecompress(
        hic: HIC,
        dwFlags: i32,
        lpbiFormat: LPBITMAPINFOHEADER,
        lpData: *mut c_void,
        lpbi: LPBITMAPINFOHEADER,
        lpBits: *mut c_void,
    ) -> i32;
    /// C: `long ICDecompressEx(HIC,long,LPBITMAPINFOHEADER,void*,LPBITMAPINFOHEADER,void*);`
    pub fn ICDecompressEx(
        hic: HIC,
        dwFlags: i32,
        lpbiFormat: LPBITMAPINFOHEADER,
        lpData: *mut c_void,
        lpbi: LPBITMAPINFOHEADER,
        lpBits: *mut c_void,
    ) -> i32;
    /// C: `long ICUniversalEx(HIC,int,LPBITMAPINFOHEADER,LPBITMAPINFOHEADER);`
    pub fn ICUniversalEx(
        hic: HIC,
        command: i32,
        lpbiFormat: LPBITMAPINFOHEADER,
        lpbi: LPBITMAPINFOHEADER,
    ) -> i32;
    /// C: `WIN_BOOL ICInfo(long,long,ICINFO*);`
    pub fn ICInfo(fccType: i32, fccHandler: i32, lpicinfo: *mut ICINFO) -> WIN_BOOL;
    /// C: `LRESULT ICGetInfo(HIC,ICINFO*,long);`
    pub fn ICGetInfo(hic: HIC, picinfo: *mut ICINFO, cb: i32) -> LRESULT;
    /// C: `HIC ICOpen(long,long,UINT);`
    pub fn ICOpen(fccType: i32, fccHandler: i32, wMode: UINT) -> HIC;
    /// C: `LRESULT ICClose(HIC);`
    pub fn ICClose(hic: HIC) -> LRESULT;
    /// C: `LRESULT ICSendMessage(HIC,unsigned int,long,long);`
    pub fn ICSendMessage(hic: HIC, msg: UINT, dw1: i32, dw2: i32) -> LRESULT;
    /// C: `int ICDoSomething(void);`
    pub fn ICDoSomething() -> i32;
    /// C: `long ICDrawBegin(HIC,long,HPALETTE,HWND,HDC,INT,INT,INT,INT,LPBITMAPINFOHEADER,INT,INT,INT,INT,long,long);`
    #[allow(clippy::too_many_arguments)]
    pub fn ICDrawBegin(
        hic: HIC,
        dwFlags: i32,
        hpal: HPALETTE,
        hwnd: HWND,
        hdc: HDC,
        xDst: INT,
        yDst: INT,
        dxDst: INT,
        dyDst: INT,
        lpbi: LPBITMAPINFOHEADER,
        xSrc: INT,
        ySrc: INT,
        dxSrc: INT,
        dySrc: INT,
        dwRate: i32,
        dwScale: i32,
    ) -> i32;
    /// C: `long ICDraw(HIC,long,void*,void*,long,long);`
    pub fn ICDraw(
        hic: HIC,
        dwFlags: i32,
        lpFormat: *mut c_void,
        lpData: *mut c_void,
        cbData: i32,
        lTime: i32,
    ) -> i32;
}

// --- Макросы-обёртки поверх ICSendMessage (vfw.h:221-261, 330-341, 384-430) --------------
// C кастит указатели к `long`; здесь — усечение через `usize as i32`
// (32-битная Win-модель, как в оригинале).
// SAFETY для всех: `hic` и указатели должны быть валидны по контракту
// соответствующего `IC*`-вызова в C; линковка символов — на интеграторе.

/// C-макрос: `ICCompressGetFormat(hic,lpbiInput,lpbiOutput)`.
/// SAFETY: см. заголовок секции.
pub unsafe fn ICCompressGetFormat(
    hic: HIC,
    lpbiInput: LPBITMAPINFOHEADER,
    lpbiOutput: LPBITMAPINFOHEADER,
) -> LRESULT {
    ICSendMessage(
        hic,
        ICM_COMPRESS_GET_FORMAT as UINT,
        lpbiInput as usize as i32,
        lpbiOutput as usize as i32,
    )
}
/// C-макрос: `ICCompressGetFormatSize(hic,lpbi) = ICCompressGetFormat(hic,lpbi,NULL)`.
/// SAFETY: см. заголовок секции.
pub unsafe fn ICCompressGetFormatSize(hic: HIC, lpbi: LPBITMAPINFOHEADER) -> LRESULT {
    ICCompressGetFormat(hic, lpbi, std::ptr::null_mut())
}
/// C-макрос: `ICGetDefaultKeyFrameRate(hic,lpint)`.
/// SAFETY: см. заголовок секции.
pub unsafe fn ICGetDefaultKeyFrameRate(hic: HIC, lpint: *mut i32) -> LRESULT {
    ICSendMessage(hic, ICM_GETDEFAULTKEYFRAMERATE as UINT, lpint as usize as i32, 0)
}
/// C-макрос: `ICGetDefaultQuality(hic,lpint)`.
/// SAFETY: см. заголовок секции.
pub unsafe fn ICGetDefaultQuality(hic: HIC, lpint: *mut i32) -> LRESULT {
    ICSendMessage(hic, ICM_GETDEFAULTQUALITY as UINT, lpint as usize as i32, 0)
}
/// C-макрос: `ICCompressBegin(hic,lpbiInput,lpbiOutput)`.
/// SAFETY: см. заголовок секции.
pub unsafe fn ICCompressBegin(
    hic: HIC,
    lpbiInput: LPBITMAPINFOHEADER,
    lpbiOutput: LPBITMAPINFOHEADER,
) -> LRESULT {
    ICSendMessage(
        hic,
        ICM_COMPRESS_BEGIN as UINT,
        lpbiInput as usize as i32,
        lpbiOutput as usize as i32,
    )
}
/// C-макрос: `ICCompressGetSize(hic,lpbiInput,lpbiOutput)`.
/// SAFETY: см. заголовок секции.
pub unsafe fn ICCompressGetSize(
    hic: HIC,
    lpbiInput: LPBITMAPINFOHEADER,
    lpbiOutput: LPBITMAPINFOHEADER,
) -> LRESULT {
    ICSendMessage(
        hic,
        ICM_COMPRESS_GET_SIZE as UINT,
        lpbiInput as usize as i32,
        lpbiOutput as usize as i32,
    )
}
/// C-макрос: `ICCompressQuery(hic,lpbiInput,lpbiOutput)`.
/// SAFETY: см. заголовок секции.
pub unsafe fn ICCompressQuery(
    hic: HIC,
    lpbiInput: LPBITMAPINFOHEADER,
    lpbiOutput: LPBITMAPINFOHEADER,
) -> LRESULT {
    ICSendMessage(
        hic,
        ICM_COMPRESS_QUERY as UINT,
        lpbiInput as usize as i32,
        lpbiOutput as usize as i32,
    )
}
/// C-макрос: `ICCompressEnd(hic)`.
/// SAFETY: см. заголовок секции.
pub unsafe fn ICCompressEnd(hic: HIC) -> LRESULT {
    ICSendMessage(hic, ICM_COMPRESS_END as UINT, 0, 0)
}
/// C-макрос: `ICQueryAbout(hic) = (ICSendMessage(hic,ICM_ABOUT,(long)-1,ICMF_ABOUT_QUERY)==ICERR_OK)`.
/// SAFETY: см. заголовок секции.
pub unsafe fn ICQueryAbout(hic: HIC) -> WIN_BOOL {
    (ICSendMessage(hic, ICM_ABOUT as UINT, -1, ICMF_ABOUT_QUERY) == ICERR_OK) as WIN_BOOL
}
/// C-макрос: `ICAbout(hic,hwnd)`.
/// SAFETY: см. заголовок секции.
pub unsafe fn ICAbout(hic: HIC, hwnd: HWND) -> LRESULT {
    ICSendMessage(hic, ICM_ABOUT as UINT, hwnd as usize as u32 as i32, 0)
}
/// C-макрос: `ICQueryConfigure(hic)`.
/// SAFETY: см. заголовок секции.
pub unsafe fn ICQueryConfigure(hic: HIC) -> WIN_BOOL {
    (ICSendMessage(hic, ICM_CONFIGURE as UINT, -1, ICMF_CONFIGURE_QUERY) == ICERR_OK) as WIN_BOOL
}
/// C-макрос: `ICConfigure(hic,hwnd)`.
/// SAFETY: см. заголовок секции.
pub unsafe fn ICConfigure(hic: HIC, hwnd: HWND) -> LRESULT {
    ICSendMessage(hic, ICM_CONFIGURE as UINT, hwnd as usize as u32 as i32, 0)
}
/// C-макрос: `ICDecompressBegin(hic,lpbiInput,lpbiOutput)`.
/// SAFETY: см. заголовок секции.
pub unsafe fn ICDecompressBegin(
    hic: HIC,
    lpbiInput: LPBITMAPINFOHEADER,
    lpbiOutput: LPBITMAPINFOHEADER,
) -> LRESULT {
    ICSendMessage(
        hic,
        ICM_DECOMPRESS_BEGIN as UINT,
        lpbiInput as usize as i32,
        lpbiOutput as usize as i32,
    )
}
/// C-макрос: `ICDecompressBeginEx(hic,lpbiInput,lpbiOutput) = ICUniversalEx(...)`.
/// SAFETY: см. заголовок секции.
pub unsafe fn ICDecompressBeginEx(
    hic: HIC,
    lpbiInput: LPBITMAPINFOHEADER,
    lpbiOutput: LPBITMAPINFOHEADER,
) -> i32 {
    ICUniversalEx(hic, ICM_DECOMPRESSEX_BEGIN, lpbiInput, lpbiOutput)
}
/// C-макрос: `ICDecompressQuery(hic,lpbiInput,lpbiOutput)`.
/// SAFETY: см. заголовок секции.
pub unsafe fn ICDecompressQuery(
    hic: HIC,
    lpbiInput: LPBITMAPINFOHEADER,
    lpbiOutput: LPBITMAPINFOHEADER,
) -> LRESULT {
    ICSendMessage(
        hic,
        ICM_DECOMPRESS_QUERY as UINT,
        lpbiInput as usize as i32,
        lpbiOutput as usize as i32,
    )
}
/// C-макрос: `ICDecompressQueryEx(hic,lpbiInput,lpbiOutput)`.
/// SAFETY: см. заголовок секции.
pub unsafe fn ICDecompressQueryEx(
    hic: HIC,
    lpbiInput: LPBITMAPINFOHEADER,
    lpbiOutput: LPBITMAPINFOHEADER,
) -> i32 {
    ICUniversalEx(hic, ICM_DECOMPRESSEX_QUERY, lpbiInput, lpbiOutput)
}
/// C-макрос: `ICDecompressGetFormat(hic,lpbiInput,lpbiOutput)`.
/// SAFETY: см. заголовок секции.
pub unsafe fn ICDecompressGetFormat(
    hic: HIC,
    lpbiInput: LPBITMAPINFOHEADER,
    lpbiOutput: LPBITMAPINFOHEADER,
) -> i32 {
    ICSendMessage(
        hic,
        ICM_DECOMPRESS_GET_FORMAT as UINT,
        lpbiInput as usize as i32,
        lpbiOutput as usize as i32,
    ) as i32
}
/// C-макрос: `ICDecompressGetFormatSize(hic,lpbi)`.
/// SAFETY: см. заголовок секции.
pub unsafe fn ICDecompressGetFormatSize(hic: HIC, lpbi: LPBITMAPINFOHEADER) -> i32 {
    ICDecompressGetFormat(hic, lpbi, std::ptr::null_mut())
}
/// C-макрос: `ICDecompressGetPalette(hic,lpbiInput,lpbiOutput)`.
/// SAFETY: см. заголовок секции.
pub unsafe fn ICDecompressGetPalette(
    hic: HIC,
    lpbiInput: LPBITMAPINFOHEADER,
    lpbiOutput: LPBITMAPINFOHEADER,
) -> LRESULT {
    ICSendMessage(
        hic,
        ICM_DECOMPRESS_GET_PALETTE as UINT,
        lpbiInput as usize as i32,
        lpbiOutput as usize as i32,
    )
}
/// C-макрос: `ICDecompressSetPalette(hic,lpbiPalette)`.
/// SAFETY: см. заголовок секции.
pub unsafe fn ICDecompressSetPalette(hic: HIC, lpbiPalette: LPBITMAPINFOHEADER) -> LRESULT {
    ICSendMessage(
        hic,
        ICM_DECOMPRESS_SET_PALETTE as UINT,
        lpbiPalette as usize as i32,
        0,
    )
}
/// C-макрос: `ICDecompressEnd(hic)`.
/// SAFETY: см. заголовок секции.
pub unsafe fn ICDecompressEnd(hic: HIC) -> LRESULT {
    ICSendMessage(hic, ICM_DECOMPRESS_END as UINT, 0, 0)
}
/// C-макрос: `ICDecompressEndEx(hic)`.
/// SAFETY: см. заголовок секции.
pub unsafe fn ICDecompressEndEx(hic: HIC) -> LRESULT {
    ICSendMessage(hic, ICM_DECOMPRESSEX_END as UINT, 0, 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{offset_of, size_of};

    #[test]
    fn packed_bitmap_headers_sizes() {
        // `__packed__`: 2+4+2+2+4 и 4*3+2+2+4*6.
        assert_eq!(size_of::<BITMAPFILEHEADER>(), 14);
        assert_eq!(size_of::<BITMAPINFOHEADER>(), 40);
        assert_eq!(offset_of!(BITMAPFILEHEADER, bfOffBits), 10);
        assert_eq!(offset_of!(BITMAPINFOHEADER, biCompression), 16);
        assert_eq!(size_of::<BITMAPINFO>(), 44);
    }

    #[test]
    fn fourcc_and_two_cc() {
        assert_eq!(ICTYPE_VIDEO, mmio_fourcc(b'v', b'i', b'd', b'c'));
        assert_eq!(ICTYPE_AUDIO, mmio_fourcc(b'a', b'u', b'd', b'c'));
        assert_eq!(avi_two_cc(b'a', b'b'), (b'a' as i16) | ((b'b' as i16) << 8));
        // Порядок байтов little-endian значения 'vidc'.
        assert_eq!(ICTYPE_VIDEO.to_le_bytes(), *b"vidc");
    }

    #[test]
    fn icm_message_ranges() {
        assert_eq!(ICM_USER, DRV_USER);
        assert_eq!(ICM_RESERVED, ICM_RESERVED_LOW);
        assert_eq!(ICM_GETSTATE, ICM_RESERVED_LOW);
        assert_eq!(ICM_DECOMPRESS, ICM_USER + 13);
        assert_eq!(ICM_SET_STATUS_PROC, ICM_USER + 72);
        assert_eq!(ICM_FRAMERATE.to_le_bytes(), *b"FrmR");
    }

    #[test]
    fn avierr_encoding() {
        assert_eq!(AVIERR_OK, 0);
        // MAKE_SCODE(1,4,0x4000+101) = 0x8004_4065.
        assert_eq!(AVIERR_UNSUPPORTED as u32, 0x8004_4065);
        assert_eq!(AVIERR_ERROR as u32, 0x8004_40C7);
        assert_eq!(make_scode(1, 4, 0x4000), 0x8004_4000u32 as i32);
    }

    #[test]
    fn flag_masks() {
        assert_eq!(VIDCF_FASTTEMPORAL, 0x0020 | 0x0080);
        assert_eq!(ICDECOMPRESS_HURRYUP as u32, 0x8000_0000);
        assert_eq!(ICDRAW_HURRYUP as u32, 0x8000_0000);
        assert_eq!(ICDRAW_NOTKEYFRAME as u32, 0x0800_0000);
        assert_eq!(ICQUALITY_DEFAULT, -1);
        assert_eq!(ICERR_CUSTOM, -400);
    }

    #[test]
    fn icopen_offsets_32bit_model() {
        // Смещения из C-комментариев (32-битная модель, указатели нативны):
        // dwError на 0x14 при 4-байтных указателях проверяем только на 32-бит хосте.
        #[cfg(target_pointer_width = "32")]
        {
            assert_eq!(offset_of!(ICOPEN, dwError), 0x14);
            assert_eq!(offset_of!(ICOPEN, dnDevNode), 0x20);
            assert_eq!(size_of::<ICOPEN>(), 0x24);
        }
        assert_eq!(offset_of!(ICINFO, szName), 24);
        assert_eq!(offset_of!(AVISTREAMINFOA, szName), 68);
        assert_eq!(size_of::<AVISTREAMINFOA>(), 132);
        assert_eq!(size_of::<AVISTREAMINFOW>(), 196);
    }
}
