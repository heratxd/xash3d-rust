//! Port of `xash3d/common/wadfile.h` (96 lines): WAD3 constants and the
//! `.LMP` / `.MIP` lump header structs.
//!
//! Only the contents of that header are ported: object-like `#define`s
//! become `pub const`s and the two `typedef struct`s become `#[repr(C)]`
//! structs. `dwadinfo_t` / `dlumpinfo_t` are mentioned only in comments
//! in the original header; their actual definitions live elsewhere
//! (see `SUMMARY.md`, NEEDS) and are deliberately not duplicated here.

#![forbid(unsafe_code)]

/// C: `#define IDWAD3HEADER (('3'<<24)+('D'<<16)+('A'<<8)+'W')`.
///
/// Little-endian `"WAD3"` magic; value `0x3344_4157`.
pub const IDWAD3HEADER: u32 =
    ((b'3' as u32) << 24) + ((b'D' as u32) << 16) + ((b'A' as u32) << 8) + (b'W' as u32);

// ---------------------------------------------------------------------------
// dlumpinfo_t->attribs
// `BIT(n)` is defined outside this header as `(1U << (n))`
// (engine/common/common.h:75, mainui/Primitive.h:19); expanded inline
// here (dedup: replace with a shared `BIT` when integrating).
// ---------------------------------------------------------------------------

/// C: `#define ATTR_NONE 0` — allow to read-write.
pub const ATTR_NONE: u32 = 0;
/// C: `#define ATTR_READONLY BIT(0)` — don't overwrite this lump in anyway.
pub const ATTR_READONLY: u32 = 1u32 << 0;
/// C: `#define ATTR_COMPRESSED BIT(1)` — not used for now, just reserved.
pub const ATTR_COMPRESSED: u32 = 1u32 << 1;
/// C: `#define ATTR_HIDDEN BIT(2)` — not used for now, just reserved.
pub const ATTR_HIDDEN: u32 = 1u32 << 2;
/// C: `#define ATTR_SYSTEM BIT(3)` — not used for now, just reserved.
pub const ATTR_SYSTEM: u32 = 1u32 << 3;

// ---------------------------------------------------------------------------
// dlumpinfo_t->type
// ---------------------------------------------------------------------------

/// C: `#define TYP_ANY -1` — any type can be accepted.
pub const TYP_ANY: i32 = -1;
/// C: `#define TYP_NONE 0` — unknown lump type.
pub const TYP_NONE: i32 = 0;
/// C: `#define TYP_LABEL 1` — legacy from Doom1. Empty lump - label (like P_START, P_END etc).
pub const TYP_LABEL: i32 = 1;
/// C: `#define TYP_PALETTE 64` — quake or half-life palette (768 bytes).
pub const TYP_PALETTE: i32 = 64;
/// C: `#define TYP_DDSTEX 65` — contain DDS texture.
pub const TYP_DDSTEX: i32 = 65;
/// C: `#define TYP_GFXPIC 66` — menu or hud image (not contain mip-levels).
pub const TYP_GFXPIC: i32 = 66;
/// C: `#define TYP_MIPTEX 67` — quake1 and half-life in-game textures with four miplevels.
pub const TYP_MIPTEX: i32 = 67;
/// C: `#define TYP_RAWDATA 68` — never was used but may contain any data.
pub const TYP_RAWDATA: i32 = 68;
/// C: `#define TYP_COLORMAP2 69` — old stuff. build palette from LBM file (not used).
pub const TYP_COLORMAP2: i32 = 69;
/// C: `#define TYP_QFONT 70` — half-life font (qfont_t).
pub const TYP_QFONT: i32 = 70;

// ---------------------------------------------------------------------------
// dlumpinfo_t->img_type
// ---------------------------------------------------------------------------

/// C: `#define IMG_DIFFUSE 0` — same as default pad1 always equal 0.
pub const IMG_DIFFUSE: i32 = 0;
/// C: `#define IMG_ALPHAMASK 1` — alpha-channel that stored separate as luminance texture.
pub const IMG_ALPHAMASK: i32 = 1;
/// C: `#define IMG_NORMALMAP 2` — indexed normalmap.
pub const IMG_NORMALMAP: i32 = 2;
/// C: `#define IMG_GLOSSMAP 3` — luminance or color specularity map.
pub const IMG_GLOSSMAP: i32 = 3;
/// C: `#define IMG_GLOSSPOWER 4` — gloss power map (each value is a specular pow).
pub const IMG_GLOSSPOWER: i32 = 4;
/// C: `#define IMG_HEIGHTMAP 5` — heightmap (for parallax occlusion mapping or source of normalmap).
pub const IMG_HEIGHTMAP: i32 = 5;
/// C: `#define IMG_LUMA 6` — luma or glow texture with self-illuminated parts.
pub const IMG_LUMA: i32 = 6;
/// C: `#define IMG_DECAL_ALPHA 7` — it's a decal texture (last color in palette is base color, and other colors his graduations).
pub const IMG_DECAL_ALPHA: i32 = 7;
/// C: `#define IMG_DECAL_COLOR 8` — decal without alpha-channel uses base, like 127 127 127 as transparent color.
pub const IMG_DECAL_COLOR: i32 = 8;

// ---------------------------------------------------------------------------
// Structs
// ---------------------------------------------------------------------------

/// C: `typedef struct lmp_s { unsigned int width; unsigned int height; } lmp_t;`
/// (`.LMP` image format, Half-Life gfx.wad lumps.)
///
/// `#[repr(C)]`: `width` at offset 0, `height` at offset 4, size 8,
/// alignment 4.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Lmp {
    /// C: `unsigned int width`
    pub width: u32,
    /// C: `unsigned int height`
    pub height: u32,
}

/// C name of [`Lmp`] (`typedef ... lmp_t`).
#[allow(non_camel_case_types)]
pub type lmp_t = Lmp;
/// C struct tag name of [`Lmp`] (`struct lmp_s`).
#[allow(non_camel_case_types)]
pub type lmp_s = Lmp;

/// C: `typedef struct mip_s { char name[16]; unsigned int width;
/// unsigned int height; unsigned int offsets[4]; } mip_t;`
/// (`.MIP` image format, half-Life textures.)
///
/// `#[repr(C)]`: `name` at offset 0, `width` at 16, `height` at 20,
/// `offsets` at 24, size 40, alignment 4. `char` maps to `c_char`
/// (signed on Linux/x86_64, same as C `char` there).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Mip {
    /// C: `char name[16]`
    pub name: [core::ffi::c_char; 16],
    /// C: `unsigned int width`
    pub width: u32,
    /// C: `unsigned int height`
    pub height: u32,
    /// C: `unsigned int offsets[4]` — four mip maps stored.
    pub offsets: [u32; 4],
}

/// C name of [`Mip`] (`typedef ... mip_t`).
#[allow(non_camel_case_types)]
pub type mip_t = Mip;
/// C struct tag name of [`Mip`] (`struct mip_s`).
#[allow(non_camel_case_types)]
pub type mip_s = Mip;
