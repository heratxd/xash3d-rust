//! Порт `xash3d/engine/common/imagelib/imagelib.h` (328 строк) —
//! engine image lib: форматы загрузки/сохранения картинок
//! (BMP/TGA/DDS и др.), состояние `imglib_t`, DDS-заголовок,
//! объявления `Image_*`.
//!
//! Перенесено точно: `#[repr(C)]`-структуры с исходными именами полей
//! (поле `type` пишется как `r#type` — ключевое слово Rust), порядок
//! полей, значения enum и `#define`-констант. Тел функций в заголовке
//! нет — все объявления реализованы в REALIZATION PASS (core_impl.rs /
//! quant_impl.rs / loaders_impl.rs, include! на корне крейта): тела из
//! img_main.c/img_utils.c/img_tga.c/img_bmp.c/img_dds.c/img_wad.c/img_quant.c.
//! (имена сохранены как в C, см. `non_snake_case` ниже).
//!
//! Зависимые типы из `common.h` (который включает
//! `xash3d/common/xash3d_types.h`, `common/const.h`) введены локально
//! и помечены `integrator: dedup`: `byte`, `word`, `uint`, `qboolean`,
//! `rgba_t`, `rgbdata_t` (последний — `common.h:637-650`).
//! `rgbaimage_t` в этом заголовке отсутствует (и в кодбейзе не
//! встречается) — не вводился; ближайший аналог — dep-тип `rgbdata_t`.
//!
//! Указатели nullable: в C могут быть `NULL` (`null()`/`null_mut()`
//! через `Default`). SAFETY для вызывающих: разыменование допустимо
//! только для валидных указателей на живые данные, владение —
//! как в C (освобождение — на вызывающем коде движка).

#![allow(non_camel_case_types, non_snake_case, non_upper_case_globals)]

use std::os::raw::{c_char, c_int, c_uint, c_void};

// =====================================================================
// Dep-типы из common.h / xash3d_types.h / const.h (integrator: dedup)
// =====================================================================

/// integrator: dedup — C: `typedef unsigned char byte;` (`xash3d_types.h`).
pub type byte = u8;

/// integrator: dedup — C: `typedef unsigned short word;` (`const.h`).
pub type word = u16;

/// integrator: dedup — C: `typedef unsigned int uint;` (`common.h`).
pub type uint = c_uint;

/// integrator: dedup — C: `typedef enum { false, true } qboolean;`
/// (`xash3d_types.h`; C++-сборка: `typedef int qboolean;` — тоже 4 байта).
///
/// Портирован как `#[repr(C)]`-enum размера 4 байта, а НЕ как `bool`
/// (1 байт): иначе layout полей отличался бы от C.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum qboolean {
    #[default]
    False = 0,
    True = 1,
}

/// Original C enum variant: `false` (value 0).
pub const FALSE: qboolean = qboolean::False;
/// Original C enum variant: `true` (value 1).
pub const TRUE: qboolean = qboolean::True;

impl From<bool> for qboolean {
    fn from(b: bool) -> Self {
        if b { qboolean::True } else { qboolean::False }
    }
}
impl From<qboolean> for bool {
    fn from(q: qboolean) -> Self {
        q == qboolean::True
    }
}

/// integrator: dedup — C: `typedef byte rgba_t[4];` (`xash3d_types.h`).
pub type rgba_t = [byte; 4];

/// integrator: dedup — C `rgbdata_t` (`common.h:637-650`):
/// `typedef struct rgbdata_s { word width, height, depth; uint type,
/// flags; word encode; byte numMips; byte *palette, *buffer;
/// rgba_t fogParams; size_t size; } rgbdata_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct rgbdata_s {
    /// image width
    pub width: word,
    /// image height
    pub height: word,
    /// image depth
    pub depth: word,
    /// compression type
    pub r#type: uint,
    /// misc image flags
    pub flags: uint,
    pub encode: word,
    /// mipmap count
    pub numMips: byte,
    /// palette if present (nullable)
    pub palette: *mut byte,
    /// image buffer (nullable)
    pub buffer: *mut byte,
    /// some water textures in hl1 has info about fog color and alpha
    pub fogParams: rgba_t,
    /// for bounds checking
    pub size: usize,
}

/// integrator: dedup — C: `rgbdata_t`
pub type rgbdata_t = rgbdata_s;

// =====================================================================
// Cubemap hints / image hints (imagelib.h:25-44)
// =====================================================================

/// C: `typedef enum { CB_HINT_NO = 0, CB_HINT_POSX, ... } side_hint_t;`
/// (dds cubemap hints, Microsoft sides order).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum side_hint_t {
    #[default]
    CB_HINT_NO = 0,
    CB_HINT_POSX = 1,
    CB_HINT_NEGX = 2,
    CB_HINT_POSZ = 3,
    CB_HINT_NEGZ = 4,
    CB_HINT_POSY = 5,
    CB_HINT_NEGY = 6,
    CB_FACECOUNT = 7,
}

/// C: `typedef enum { IL_HINT_NO = 0, IL_HINT_Q1, IL_HINT_HL } image_hint_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum image_hint_t {
    #[default]
    IL_HINT_NO = 0,
    /// palette choosing
    IL_HINT_Q1 = 1,
    IL_HINT_HL = 2,
}

// =====================================================================
// Load/save format descriptors (imagelib.h:46-59)
// =====================================================================

/// C: `typedef struct loadformat_s { const char *formatstring; const char *ext;
/// qboolean (*loadfunc)( const char *name, const byte *buffer, size_t filesize );
/// image_hint_t hint; } loadpixformat_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct loadformat_s {
    pub formatstring: *const c_char,
    pub ext: *const c_char,
    pub loadfunc: Option<unsafe extern "C" fn(*const c_char, *const byte, usize) -> qboolean>,
    pub hint: image_hint_t,
}

/// C: `loadpixformat_t`
pub type loadpixformat_t = loadformat_s;

/// C: `typedef struct saveformat_s { const char *formatstring; const char *ext;
/// qboolean (*savefunc)( const char *name, rgbdata_t *pix ); } savepixformat_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct saveformat_s {
    pub formatstring: *const c_char,
    pub ext: *const c_char,
    pub savefunc: Option<unsafe extern "C" fn(*const c_char, *mut rgbdata_t) -> qboolean>,
}

/// C: `savepixformat_t`
pub type savepixformat_t = saveformat_s;

// =====================================================================
// imglib_t — текущее состояние imagelib (imagelib.h:61-98)
// =====================================================================

/// C: `typedef struct imglib_s { ... } imglib_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct imglib_s {
    pub loadformats: *const loadpixformat_t,
    pub saveformats: *const savepixformat_t,

    // current 2d image state
    pub width: word,
    pub height: word,
    pub depth: word,
    /// mipmap count
    pub num_mips: byte,
    /// custom encode type
    pub encode: word,
    /// main type switcher
    pub r#type: uint,
    /// additional image flags
    pub flags: uint,
    /// image rgba size (for bounds checking)
    pub size: usize,
    /// safe image pointer
    pub ptr: uint,
    /// PFDesc[type].bpp
    pub bpp: c_int,
    /// image pointer (see image_type for details; nullable)
    pub rgba: *mut byte,

    // current cubemap state
    /// locked cubemap dims (all wrong sides will be automatically resampled)
    pub source_width: c_int,
    pub source_height: c_int,
    /// shared image type for all mipmaps or cubemap sides
    pub source_type: uint,
    /// how much sides is loaded
    pub num_sides: c_int,
    /// cubemap pack (nullable)
    pub cubemap: *mut byte,

    // indexed images state
    /// installed version of internal palette (nullable)
    pub d_currentpal: *mut uint,
    /// palette rendermode
    pub d_rendermode: c_int,
    /// palette pointer (nullable)
    pub palette: *mut byte,

    // global parms
    /// some water textures has info about underwater fog
    pub fogParams: rgba_t,

    /// hint for some loaders
    pub hint: image_hint_t,
    /// for convert operations (nullable)
    pub tempbuffer: *mut byte,
    /// global imglib flags
    pub cmd_flags: c_int,
    /// override cmd_flags
    pub force_flags: c_int,
}

/// C: `imglib_t`
pub type imglib_t = imglib_s;

/// C: `extern imglib_t image;` (imagelib.h:271).
pub static mut image: imglib_t = imglib_t {
    loadformats: std::ptr::null(),
    saveformats: std::ptr::null(),
    width: 0,
    height: 0,
    depth: 0,
    num_mips: 0,
    encode: 0,
    r#type: 0,
    flags: 0,
    size: 0,
    ptr: 0,
    bpp: 0,
    rgba: std::ptr::null_mut(),
    source_width: 0,
    source_height: 0,
    source_type: 0,
    num_sides: 0,
    cubemap: std::ptr::null_mut(),
    d_currentpal: std::ptr::null_mut(),
    d_rendermode: 0,
    palette: std::ptr::null_mut(),
    fogParams: [0; 4],
    hint: image_hint_t::IL_HINT_NO,
    tempbuffer: std::ptr::null_mut(),
    cmd_flags: 0,
    force_flags: 0,
};

// =====================================================================
// .BMP image format (imagelib.h:107-124)
// =====================================================================

/// C: `typedef struct { uint fileSize; ... } bmp_t;`
/// (анонимная структура, тега нет — имя только `bmp_t`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct bmp_t {
    //char id[2]; // bmfh.bfType (в C закомментирован — не портируется)
    /// bmfh.bfSize
    pub fileSize: uint,
    /// bmfh.bfReserved1 + bmfh.bfReserved2
    pub reserved0: uint,
    /// bmfh.bfOffBits
    pub bitmapDataOffset: uint,
    /// bmih.biSize
    pub bitmapHeaderSize: uint,
    /// bmih.biWidth
    pub width: uint,
    /// bmih.biHeight
    pub height: c_int,
    /// bmih.biPlanes
    pub planes: word,
    /// bmih.biBitCount
    pub bitsPerPixel: word,
    /// bmih.biCompression
    pub compression: uint,
    /// bmih.biSizeImage
    pub bitmapDataSize: uint,
    /// bmih.biXPelsPerMeter
    pub hRes: uint,
    /// bmih.biYPelsPerMeter
    pub vRes: uint,
    /// bmih.biClrUsed
    pub colors: uint,
    /// bmih.biClrImportant
    pub importantColors: uint,
}

// =====================================================================
// .TGA image format (Truevision Targa) (imagelib.h:133-147)
// =====================================================================

/// C: `typedef struct tga_s { ... } tga_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct tga_s {
    pub id_length: byte,
    pub colormap_type: byte,
    pub image_type: byte,
    pub colormap_size: byte,
    pub colormap_index: word,
    pub colormap_length: word,
    pub x_origin: word,
    pub y_origin: word,
    pub width: word,
    pub height: word,
    pub pixel_size: byte,
    pub attributes: byte,
}

/// C: `tga_t`
pub type tga_t = tga_s;

// =====================================================================
// .DDS image format (imagelib.h:156-246)
// =====================================================================

/// C: `#define DDSHEADER ((' '<<24)+('S'<<16)+('D'<<8)+'D')` // little-endian "DDS "
pub const DDSHEADER: uint = ((b' ' as uint) << 24) + ((b'S' as uint) << 16) + ((b'D' as uint) << 8) + (b'D' as uint);

/// C: `TYPE_DXT1` — little-endian "DXT1"
pub const TYPE_DXT1: uint = ((b'1' as uint) << 24) + ((b'T' as uint) << 16) + ((b'X' as uint) << 8) + (b'D' as uint);
/// C: `TYPE_DXT2` — little-endian "DXT2"
pub const TYPE_DXT2: uint = ((b'2' as uint) << 24) + ((b'T' as uint) << 16) + ((b'X' as uint) << 8) + (b'D' as uint);
/// C: `TYPE_DXT3` — little-endian "DXT3"
pub const TYPE_DXT3: uint = ((b'3' as uint) << 24) + ((b'T' as uint) << 16) + ((b'X' as uint) << 8) + (b'D' as uint);
/// C: `TYPE_DXT4` — little-endian "DXT4"
pub const TYPE_DXT4: uint = ((b'4' as uint) << 24) + ((b'T' as uint) << 16) + ((b'X' as uint) << 8) + (b'D' as uint);
/// C: `TYPE_DXT5` — little-endian "DXT5"
pub const TYPE_DXT5: uint = ((b'5' as uint) << 24) + ((b'T' as uint) << 16) + ((b'X' as uint) << 8) + (b'D' as uint);
/// C: `TYPE_ATI1` — little-endian "ATI1"
pub const TYPE_ATI1: uint = ((b'1' as uint) << 24) + ((b'I' as uint) << 16) + ((b'T' as uint) << 8) + (b'A' as uint);
/// C: `TYPE_ATI2` — little-endian "ATI2"
pub const TYPE_ATI2: uint = ((b'2' as uint) << 24) + ((b'I' as uint) << 16) + ((b'T' as uint) << 8) + (b'A' as uint);
/// C: `TYPE_RXGB` — little-endian "RXGB" (doom3 normalmaps)
pub const TYPE_RXGB: uint = ((b'B' as uint) << 24) + ((b'G' as uint) << 16) + ((b'X' as uint) << 8) + (b'R' as uint);
/// C: `TYPE_$` — little-endian "$" (имя `TYPE_$` недопустимо в Rust — `TYPE_DOLLAR`)
pub const TYPE_DOLLAR: uint = b'$' as uint;
/// C: `TYPE_o` — little-endian "o"
pub const TYPE_o: uint = b'o' as uint;
/// C: `TYPE_p` — little-endian "p"
pub const TYPE_p: uint = b'p' as uint;
/// C: `TYPE_q` — little-endian "q"
pub const TYPE_q: uint = b'q' as uint;
/// C: `TYPE_r` — little-endian "r"
pub const TYPE_r: uint = b'r' as uint;
/// C: `TYPE_s` — little-endian "s"
pub const TYPE_s: uint = b's' as uint;
/// C: `TYPE_t` — little-endian "t"
pub const TYPE_t: uint = b't' as uint;

// dwFlags1
/// C: `DDS_CAPS 0x00000001L`
pub const DDS_CAPS: uint = 0x00000001;
/// C: `DDS_HEIGHT 0x00000002L`
pub const DDS_HEIGHT: uint = 0x00000002;
/// C: `DDS_WIDTH 0x00000004L`
pub const DDS_WIDTH: uint = 0x00000004;
/// C: `DDS_PITCH 0x00000008L`
pub const DDS_PITCH: uint = 0x00000008;
/// C: `DDS_PIXELFORMAT 0x00001000L`
pub const DDS_PIXELFORMAT: uint = 0x00001000;
/// C: `DDS_MIPMAPCOUNT 0x00020000L`
pub const DDS_MIPMAPCOUNT: uint = 0x00020000;
/// C: `DDS_LINEARSIZE 0x00080000L`
pub const DDS_LINEARSIZE: uint = 0x00080000;
/// C: `DDS_DEPTH 0x00800000L`
pub const DDS_DEPTH: uint = 0x00800000;

// dwFlags2
/// C: `DDS_ALPHAPIXELS 0x00000001L`
pub const DDS_ALPHAPIXELS: uint = 0x00000001;
/// C: `DDS_ALPHA 0x00000002L`
pub const DDS_ALPHA: uint = 0x00000002;
/// C: `DDS_FOURCC 0x00000004L`
pub const DDS_FOURCC: uint = 0x00000004;
/// C: `DDS_RGB 0x00000040L`
pub const DDS_RGB: uint = 0x00000040;
/// C: `DDS_RGBA 0x00000041L` (DDS_RGB|DDS_ALPHAPIXELS)
pub const DDS_RGBA: uint = 0x00000041;
/// C: `DDS_LUMINANCE 0x00020000L`
pub const DDS_LUMINANCE: uint = 0x00020000;
/// C: `DDS_DUDV 0x00080000L`
pub const DDS_DUDV: uint = 0x00080000;

// dwCaps1
/// C: `DDS_COMPLEX 0x00000008L`
pub const DDS_COMPLEX: uint = 0x00000008;
/// C: `DDS_TEXTURE 0x00001000L`
pub const DDS_TEXTURE: uint = 0x00001000;
/// C: `DDS_MIPMAP 0x00400000L`
pub const DDS_MIPMAP: uint = 0x00400000;

// dwCaps2
/// C: `DDS_CUBEMAP 0x00000200L`
pub const DDS_CUBEMAP: uint = 0x00000200;
/// C: `DDS_CUBEMAP_POSITIVEX 0x00000400L`
pub const DDS_CUBEMAP_POSITIVEX: uint = 0x00000400;
/// C: `DDS_CUBEMAP_NEGATIVEX 0x00000800L`
pub const DDS_CUBEMAP_NEGATIVEX: uint = 0x00000800;
/// C: `DDS_CUBEMAP_POSITIVEY 0x00001000L`
pub const DDS_CUBEMAP_POSITIVEY: uint = 0x00001000;
/// C: `DDS_CUBEMAP_NEGATIVEY 0x00002000L`
pub const DDS_CUBEMAP_NEGATIVEY: uint = 0x00002000;
/// C: `DDS_CUBEMAP_POSITIVEZ 0x00004000L`
pub const DDS_CUBEMAP_POSITIVEZ: uint = 0x00004000;
/// C: `DDS_CUBEMAP_NEGATIVEZ 0x00008000L`
pub const DDS_CUBEMAP_NEGATIVEZ: uint = 0x00008000;
/// C: `DDS_CUBEMAP_ALL_SIDES 0x0000FC00L`
pub const DDS_CUBEMAP_ALL_SIDES: uint = 0x0000FC00;
/// C: `DDS_VOLUME 0x00200000L`
pub const DDS_VOLUME: uint = 0x00200000;

/// C: `typedef struct dds_pf_s { uint dwSize, dwFlags, dwFourCC, dwRGBBitCount,
/// dwRBitMask, dwGBitMask, dwBBitMask, dwABitMask; } dds_pixf_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct dds_pf_s {
    pub dwSize: uint,
    pub dwFlags: uint,
    pub dwFourCC: uint,
    pub dwRGBBitCount: uint,
    pub dwRBitMask: uint,
    pub dwGBitMask: uint,
    pub dwBBitMask: uint,
    pub dwABitMask: uint,
}

/// C: `dds_pixf_t`
pub type dds_pixf_t = dds_pf_s;

/// C: `typedef struct dds_caps_s { uint dwCaps1, dwCaps2, dwCaps3, dwCaps4; } dds_caps_t;` (DDCAPS2)
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct dds_caps_s {
    pub dwCaps1: uint,
    pub dwCaps2: uint,
    /// currently unused
    pub dwCaps3: uint,
    /// currently unused
    pub dwCaps4: uint,
}

/// C: `dds_caps_t`
pub type dds_caps_t = dds_caps_s;

/// C: `typedef struct dds_s { uint dwIdent; ... } dds_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct dds_s {
    /// must match DDSHEADER
    pub dwIdent: uint,
    pub dwSize: uint,
    /// determines what fields are valid
    pub dwFlags: uint,
    pub dwHeight: uint,
    pub dwWidth: uint,
    /// Formless late-allocated optimized surface size
    pub dwLinearSize: uint,
    /// depth if a volume texture
    pub dwDepth: uint,
    /// number of mip-map levels requested
    pub dwMipMapCount: uint,
    /// depth of alpha buffer requested
    pub dwAlphaBitDepth: uint,
    /// reserved for future expansions
    pub dwReserved1: [uint; 10],
    pub dsPixelFormat: dds_pixf_t,
    pub dsCaps: dds_caps_t,
    pub dwTextureStage: uint,
}

/// C: `dds_t`
pub type dds_t = dds_s;

// =====================================================================
// Imagelib definitions (imagelib.h:248-269)
// =====================================================================

/// C: `#define IMAGE_MAXWIDTH 8196`
pub const IMAGE_MAXWIDTH: c_int = 8196;
/// C: `#define IMAGE_MAXHEIGHT 8196`
pub const IMAGE_MAXHEIGHT: c_int = 8196;
/// C: `#define LUMP_MAXWIDTH 1024` (WorldCraft limits)
pub const LUMP_MAXWIDTH: c_int = 1024;
/// C: `#define LUMP_MAXHEIGHT 1024`
pub const LUMP_MAXHEIGHT: c_int = 1024;

/// C: анонимный enum `LUMP_NORMAL = 0` (imagelib.h:256) — константа, типа нет.
pub const LUMP_NORMAL: c_int = 0;
/// C: `LUMP_TRANSPARENT`
pub const LUMP_TRANSPARENT: c_int = 1;
/// C: `LUMP_DECAL`
pub const LUMP_DECAL: c_int = 2;
/// C: `LUMP_QFONT`
pub const LUMP_QFONT: c_int = 3;
/// C: `LUMP_EXTENDED` (bmp images have extened palette with alpha-channel)
pub const LUMP_EXTENDED: c_int = 4;

/// C: анонимный enum `PAL_INVALID = -1` (imagelib.h:265) — константа, типа нет.
pub const PAL_INVALID: c_int = -1;
/// C: `PAL_CUSTOM = 0`
pub const PAL_CUSTOM: c_int = 0;
/// C: `PAL_QUAKE1`
pub const PAL_QUAKE1: c_int = 1;
/// C: `PAL_HALFLIFE`
pub const PAL_HALFLIFE: c_int = 2;


include!("core_impl.rs");
include!("quant_impl.rs");
include!("loaders_impl.rs");

// =====================================================================
// Tests: размеры/оффсеты против C (x86_64, LP64)
// =====================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{offset_of, size_of};

    #[test]
    fn dds_layout() {
        assert_eq!(size_of::<dds_pixf_t>(), 32);
        assert_eq!(size_of::<dds_caps_t>(), 16);
        assert_eq!(size_of::<dds_t>(), 128);
        assert_eq!(offset_of!(dds_t, dwReserved1), 36);
        assert_eq!(offset_of!(dds_t, dsPixelFormat), 76);
        assert_eq!(offset_of!(dds_t, dsCaps), 108);
        assert_eq!(offset_of!(dds_t, dwTextureStage), 124);
        assert_eq!(DDSHEADER, 0x2053_4444);
        assert_eq!(TYPE_DXT1, 0x3154_5844);
        assert_eq!(TYPE_ATI1, 0x3149_5441);
        assert_eq!(TYPE_RXGB, 0x4247_5852);
        assert_eq!(TYPE_DOLLAR, b'$' as uint);
        assert_eq!(DDS_RGBA, DDS_RGB | DDS_ALPHAPIXELS);
        assert_eq!(DDS_CUBEMAP_ALL_SIDES, 0x0000_FC00);
    }

    #[test]
    fn bmp_tga_layout() {
        assert_eq!(size_of::<bmp_t>(), 52);
        assert_eq!(offset_of!(bmp_t, height), 20);
        assert_eq!(offset_of!(bmp_t, planes), 24);
        assert_eq!(offset_of!(bmp_t, compression), 28);
        assert_eq!(size_of::<tga_t>(), 18);
        assert_eq!(offset_of!(tga_t, colormap_index), 4);
        assert_eq!(offset_of!(tga_t, width), 12);
        assert_eq!(offset_of!(tga_t, pixel_size), 16);
    }

    #[test]
    fn formats_and_imglib_layout() {
        assert_eq!(size_of::<loadpixformat_t>(), 32);
        assert_eq!(size_of::<savepixformat_t>(), 24);
        // imglib_t: указатели/выравнивание LP64 (см. расчёт полей).
        assert_eq!(offset_of!(imglib_t, width), 16);
        assert_eq!(offset_of!(imglib_t, rgba), 56);
        assert_eq!(offset_of!(imglib_t, cubemap), 80);
        assert_eq!(offset_of!(imglib_t, palette), 104);
        assert_eq!(offset_of!(imglib_t, fogParams), 112);
        assert_eq!(offset_of!(imglib_t, tempbuffer), 120);
        assert_eq!(size_of::<imglib_t>(), 136);
    }

    #[test]
    fn rgbdata_layout_and_consts() {
        assert_eq!(size_of::<rgbdata_t>(), 56);
        assert_eq!(offset_of!(rgbdata_t, palette), 24);
        assert_eq!(offset_of!(rgbdata_t, buffer), 32);
        assert_eq!(offset_of!(rgbdata_t, fogParams), 40);
        assert_eq!(offset_of!(rgbdata_t, size), 48);
        assert_eq!(IMAGE_MAXWIDTH, 8196);
        assert_eq!(IMAGE_MAXHEIGHT, 8196);
        assert_eq!(LUMP_MAXWIDTH, 1024);
        assert_eq!(PAL_INVALID, -1);
        assert_eq!(size_of::<qboolean>(), 4);
        assert_eq!(size_of::<image_hint_t>(), 4);
        assert_eq!(side_hint_t::CB_FACECOUNT as c_int, 7);
    }
}
