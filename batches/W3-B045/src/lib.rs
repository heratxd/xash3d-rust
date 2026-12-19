//! Port of `xash3d/engine/common/imagelib/img_utils.c` (Xash3D image
//! utilities, Uncle Mike): palette tables, 8→32-bit conversion, resample
//! (lerp/nolerp, 8/24/32-bit), flood-fill, flip/rotate-90, luma creation,
//! decompress-to-RGBA, light gamma, palette hue remap, 5×5 texture filters
//! and the top-level `Image_Process` pipeline.
//!
//! All pixel math is real and operates on plain byte buffers.
//!
//! C globals are replaced by an explicit [`ImageState`] (the `image`
//! global of `imglib_t`) plus pure free functions taking explicit buffers.
//! Memory-pool (`Mem_Alloc`/`host.imagepool`), cvar (`gl_round_down`) and
//! loader/saver function pointers are stubbed — see `SUMMARY.md` (NEEDS).
//!
//! imagelib/common types are defined locally and marked `dedup:` — the
//! integrator must merge them with the central types module.

#![forbid(unsafe_code)]

// ===========================================================================
// Local types — dedup with imagelib.h / common.h when integrating.
// ===========================================================================

// dedup: `byte` from xash3d_types.h
pub type Byte = u8;
// dedup: `word` from xash3d_types.h
pub type Word = u16;
// dedup: `rgba_t`
pub type Rgba = [u8; 4];

pub const IMAGE_MAXWIDTH: i32 = 8196;
pub const IMAGE_MAXHEIGHT: i32 = 8196;
pub const LUMP_MAXWIDTH: i32 = 1024;
pub const LUMP_MAXHEIGHT: i32 = 1024;

pub const FILTER_SIZE: usize = 5;
pub const NUM_FILTERS: usize = 4;

pub const MIN_GAMMA: f32 = 1.8;
pub const MAX_GAMMA: f32 = 7.0;

pub const SUIT_HUE_START: i32 = 192;
pub const SUIT_HUE_END: i32 = 223;
pub const PLATE_HUE_START: i32 = 160;
pub const PLATE_HUE_END: i32 = 191;

// GL blend constants used by Image_ApplyFilter (gl_export.h)
pub const GL_ADD: u32 = 0x0104;
pub const GL_BLEND: u32 = 0x0BE2;
pub const GL_DECAL: u32 = 0x2101;
pub const GL_MODULATE: u32 = 0x2100;
pub const GL_REPLACE: u32 = 0x1E01;
pub const GL_ADD_SIGNED: u32 = 0x8574;

// imagelib global flags (common.h, ilFlags_t) — dedup
pub const IL_USE_LERPING: u32 = 1 << 0;
pub const IL_KEEP_8BIT: u32 = 1 << 1;
pub const IL_ALLOW_OVERWRITE: u32 = 1 << 2;
pub const IL_DONTFLIP_TGA: u32 = 1 << 3;
pub const IL_DDS_HARDWARE: u32 = 1 << 4;

// rgbdata flags + Image_Process manipulation flags (common.h, imgFlags_t) — dedup
pub const IMAGE_CUBEMAP: u32 = 1 << 0;
pub const IMAGE_HAS_ALPHA: u32 = 1 << 1;
pub const IMAGE_HAS_COLOR: u32 = 1 << 2;
pub const IMAGE_COLORINDEX: u32 = 1 << 3;
pub const IMAGE_HAS_LUMA: u32 = 1 << 4;
pub const IMAGE_SKYBOX: u32 = 1 << 5;
pub const IMAGE_QUAKESKY: u32 = 1 << 6;
pub const IMAGE_DDS_FORMAT: u32 = 1 << 7;
pub const IMAGE_FLIP_X: u32 = 1 << 16;
pub const IMAGE_FLIP_Y: u32 = 1 << 17;
pub const IMAGE_ROT_90: u32 = 1 << 18;
pub const IMAGE_ROT180: u32 = IMAGE_FLIP_X | IMAGE_FLIP_Y;
pub const IMAGE_ROT270: u32 = IMAGE_FLIP_X | IMAGE_FLIP_Y | IMAGE_ROT_90;
pub const IMAGE_ROUND: u32 = 1 << 19;
pub const IMAGE_RESAMPLE: u32 = 1 << 20;
pub const IMAGE_PALTO24: u32 = 1 << 21;
pub const IMAGE_ROUNDFILLER: u32 = 1 << 22;
pub const IMAGE_FORCE_RGBA: u32 = 1 << 23;
pub const IMAGE_MAKE_LUMA: u32 = 1 << 24;
pub const IMAGE_QUANTIZE: u32 = 1 << 25;
pub const IMAGE_LIGHTGAMMA: u32 = 1 << 26;
pub const IMAGE_REMAP: u32 = 1 << 27;

// palette rendermodes (imagelib.h) — dedup
pub const LUMP_NORMAL: i32 = 0;
pub const LUMP_TRANSPARENT: i32 = 1;
pub const LUMP_DECAL: i32 = 2;
pub const LUMP_QFONT: i32 = 3;
pub const LUMP_EXTENDED: i32 = 4;

// palette identity (imagelib.h) — dedup
pub const PAL_INVALID: i32 = -1;
pub const PAL_CUSTOM: i32 = 0;
pub const PAL_QUAKE1: i32 = 1;
pub const PAL_HALFLIFE: i32 = 2;

// 5x5 filter ids (common.h, pixfilter_t) — dedup
pub const BLUR_FILTER: i32 = 0;
pub const BLUR_FILTER2: i32 = 1;
pub const EDGE_FILTER: i32 = 2;
pub const EMBOSS_FILTER: i32 = 3;

// imgfilter flags (common.h, flFlags_t) — dedup
pub const FILTER_GRAYSCALE: u32 = 1 << 0;

// Quake1 palette (`palette_q1` in img_utils.c) — 256 entries x RGB.
pub const PALETTE_Q1: [u8; 768] = [
    0,0,0,15,15,15,31,31,31,47,47,47,63,63,63,75,75,75,91,91,91,107,107,107,
    123,123,123,139,139,139,155,155,155,171,171,171,187,187,187,203,203,203,219,219,219,235,235,235,
    15,11,7,23,15,11,31,23,11,39,27,15,47,35,19,55,43,23,63,47,23,75,55,27,
    83,59,27,91,67,31,99,75,31,107,83,31,115,87,31,123,95,35,131,103,35,143,111,35,
    11,11,15,19,19,27,27,27,39,39,39,51,47,47,63,55,55,75,63,63,87,71,71,103,
    79,79,115,91,91,127,99,99,139,107,107,151,115,115,163,123,123,175,131,131,187,139,139,203,
    0,0,0,7,7,0,11,11,0,19,19,0,27,27,0,35,35,0,43,43,7,47,47,7,
    55,55,7,63,63,7,71,71,7,75,75,11,83,83,11,91,91,11,99,99,11,107,107,15,
    7,0,0,15,0,0,23,0,0,31,0,0,39,0,0,47,0,0,55,0,0,63,0,0,
    71,0,0,79,0,0,87,0,0,95,0,0,103,0,0,111,0,0,119,0,0,127,0,0,
    19,19,0,27,27,0,35,35,0,47,43,0,55,47,0,67,55,0,75,59,7,87,67,7,
    95,71,7,107,75,11,119,83,15,131,87,19,139,91,19,151,95,27,163,99,31,175,103,35,
    35,19,7,47,23,11,59,31,15,75,35,19,87,43,23,99,47,31,115,55,35,127,59,43,
    143,67,51,159,79,51,175,99,47,191,119,47,207,143,43,223,171,39,239,203,31,255,243,27,
    11,7,0,27,19,0,43,35,15,55,43,19,71,51,27,83,55,35,99,63,43,111,71,51,
    127,83,63,139,95,71,155,107,83,167,123,95,183,135,107,195,147,123,211,163,139,227,179,151,
    171,139,163,159,127,151,147,115,135,139,103,123,127,91,111,119,83,99,107,75,87,95,63,75,
    87,55,67,75,47,55,67,39,47,55,31,35,43,23,27,35,19,19,23,11,11,15,7,7,
    187,115,159,175,107,143,163,95,131,151,87,119,139,79,107,127,75,95,115,67,83,107,59,75,
    95,51,63,83,43,55,71,35,43,59,31,35,47,23,27,35,19,19,23,11,11,15,7,7,
    219,195,187,203,179,167,191,163,155,175,151,139,163,135,123,151,123,111,135,111,95,123,99,83,
    107,87,71,95,75,59,83,63,51,67,51,39,55,43,31,39,31,23,27,19,15,15,11,7,
    111,131,123,103,123,111,95,115,103,87,107,95,79,99,87,71,91,79,63,83,71,55,75,63,
    47,67,55,43,59,47,35,51,39,31,43,31,23,35,23,15,27,19,11,19,11,7,11,7,
    255,243,27,239,223,23,219,203,19,203,183,15,187,167,15,171,151,11,155,131,7,139,115,7,
    123,99,7,107,83,0,91,71,0,75,55,0,59,43,0,43,31,0,27,15,0,11,7,0,
    0,0,255,11,11,239,19,19,223,27,27,207,35,35,191,43,43,175,47,47,159,47,47,143,
    47,47,127,47,47,111,47,47,95,43,43,79,35,35,63,27,27,47,19,19,31,11,11,15,
    43,0,0,59,0,0,75,7,0,95,7,0,111,15,0,127,23,7,147,31,7,163,39,11,
    183,51,15,195,75,27,207,99,43,219,127,59,227,151,79,231,171,95,239,191,119,247,211,139,
    167,123,59,183,155,55,199,195,55,231,227,87,127,191,255,171,231,255,215,255,255,103,0,0,
    139,0,0,179,0,0,215,0,0,255,0,0,255,243,147,255,247,199,255,255,255,159,91,83,
];

// HL palette (`palette_hl` in img_utils.c): identical to Q1 except entry
// 244, which is [0, 255, 0] instead of [127, 191, 255].
pub const PALETTE_HL: [u8; 768] = {
    let mut p = PALETTE_Q1;
    p[244 * 3] = 0;
    p[244 * 3 + 1] = 255;
    p[244 * 3 + 2] = 0;
    p
};

// ===========================================================================
// Pixel formats (common.h pixformat_t / img_main.c PFDesc) — dedup
// ===========================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum PixFormat {
    Unknown = 0,
    Indexed24 = 1,
    Indexed32 = 2,
    Rgba32 = 3,
    Bgra32 = 4,
    Rgb24 = 5,
    Bgr24 = 6,
    Dxt1 = 7,
    Dxt3 = 8,
    Dxt5 = 9,
}

impl PixFormat {
    pub fn from_i32(v: i32) -> Option<Self> {
        Some(match v {
            0 => Self::Unknown,
            1 => Self::Indexed24,
            2 => Self::Indexed32,
            3 => Self::Rgba32,
            4 => Self::Bgra32,
            5 => Self::Rgb24,
            6 => Self::Bgr24,
            7 => Self::Dxt1,
            8 => Self::Dxt3,
            9 => Self::Dxt5,
            _ => return None,
        })
    }
    pub fn as_i32(self) -> i32 {
        self as i32
    }
    /// Bytes (channels) per pixel; `None` for PF_UNKNOWN (bpp 0 in C).
    pub fn bpp(self) -> usize {
        pf_bpp(self)
    }
    pub fn is_supported(self) -> bool {
        matches!(
            self,
            Self::Indexed24
                | Self::Indexed32
                | Self::Rgba32
                | Self::Bgra32
                | Self::Rgb24
                | Self::Bgr24
        )
    }
}

// C-style aliases — dedup
pub const PF_UNKNOWN: PixFormat = PixFormat::Unknown;
pub const PF_INDEXED_24: PixFormat = PixFormat::Indexed24;
pub const PF_INDEXED_32: PixFormat = PixFormat::Indexed32;
pub const PF_RGBA_32: PixFormat = PixFormat::Rgba32;
pub const PF_BGRA_32: PixFormat = PixFormat::Bgra32;
pub const PF_RGB_24: PixFormat = PixFormat::Rgb24;
pub const PF_BGR_24: PixFormat = PixFormat::Bgr24;
pub const PF_DXT1: PixFormat = PixFormat::Dxt1;
pub const PF_DXT3: PixFormat = PixFormat::Dxt3;
pub const PF_DXT5: PixFormat = PixFormat::Dxt5;

/// dedup: `bpc_desc_t` row of the C `PFDesc[]` table (img_main.c).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PfDesc {
    pub format: PixFormat,
    pub name: &'static str,
    pub gl_format: u32,
    pub bpp: usize,
}

pub const PF_DESC: [PfDesc; 10] = [
    PfDesc { format: PixFormat::Unknown, name: "raw", gl_format: 0x1908, bpp: 0 },
    PfDesc { format: PixFormat::Indexed24, name: "pal 24", gl_format: 0x1908, bpp: 1 },
    PfDesc { format: PixFormat::Indexed32, name: "pal 32", gl_format: 0x1908, bpp: 1 },
    PfDesc { format: PixFormat::Rgba32, name: "RGBA 32", gl_format: 0x1908, bpp: 4 },
    PfDesc { format: PixFormat::Bgra32, name: "BGRA 32", gl_format: 0x80E1, bpp: 4 },
    PfDesc { format: PixFormat::Rgb24, name: "RGB 24", gl_format: 0x1908, bpp: 3 },
    PfDesc { format: PixFormat::Bgr24, name: "BGR 24", gl_format: 0x80E0, bpp: 3 },
    PfDesc { format: PixFormat::Dxt1, name: "DXT 1", gl_format: 0x83F1, bpp: 4 },
    PfDesc { format: PixFormat::Dxt3, name: "DXT 3", gl_format: 0x83F2, bpp: 4 },
    PfDesc { format: PixFormat::Dxt5, name: "DXT 5", gl_format: 0x83F3, bpp: 4 },
];

pub fn pf_desc(fmt: PixFormat) -> &'static PfDesc {
    &PF_DESC[fmt as usize]
}

pub fn pf_bpp(fmt: PixFormat) -> usize {
    PF_DESC[fmt as usize].bpp
}

// ===========================================================================
// RgbData (common.h rgbdata_t) — dedup. Owned Vec buffers instead of raw
// pointers; `size` mirrors the C field (buffer length).
// ===========================================================================

#[derive(Clone, Debug, PartialEq)]
pub struct RgbData {
    pub width: u16,
    pub height: u16,
    pub depth: u16,
    pub pix_type: PixFormat,
    pub flags: u32,
    pub encode: u16,
    pub num_mips: u8,
    pub palette: Option<Vec<u8>>,
    pub buffer: Vec<u8>,
    pub fog_params: Rgba,
    pub size: usize,
}

impl RgbData {
    pub fn new(width: u16, height: u16, pix_type: PixFormat, buffer: Vec<u8>) -> Self {
        let size = buffer.len();
        Self {
            width,
            height,
            depth: 0,
            pix_type,
            flags: 0,
            encode: 0,
            num_mips: 0,
            palette: None,
            buffer,
            fog_params: [0; 4],
            size,
        }
    }

    pub fn pixel_count(&self) -> usize {
        self.width as usize * self.height as usize
    }

    pub fn bpp(&self) -> usize {
        pf_bpp(self.pix_type)
    }

    /// Image_ConvertPalTo24bit: drop the alpha byte of a 32-bit palette.
    /// Returns false (no change) when there is no palette or it is already
    /// a 24-bit palette.
    pub fn convert_pal_to24bit(&mut self) -> bool {
        if self.palette.is_none() {
            return false;
        }
        if self.pix_type == PixFormat::Indexed24 {
            return false;
        }
        let pal32 = self.palette.as_ref().unwrap();
        let mut pal24 = Vec::with_capacity(768);
        for i in 0..256 {
            let s = i * 4;
            if s + 2 < pal32.len() {
                pal24.push(pal32[s]);
                pal24.push(pal32[s + 1]);
                pal24.push(pal32[s + 2]);
            } else {
                pal24.extend_from_slice(&[0, 0, 0]);
            }
        }
        self.palette = Some(pal24);
        self.pix_type = PixFormat::Indexed24;
        true
    }

    /// Image_LightGamma (in-place, RGBA only). Returns true if applied;
    /// for non-RGBA types the C code returns the picture unchanged.
    pub fn light_gamma(&mut self, tex_gamma: f32) -> bool {
        if self.pix_type != PixFormat::Rgba32 {
            return false;
        }
        let pixels = self.pixel_count();
        light_gamma_rgba(&mut self.buffer, pixels, tex_gamma)
    }

    /// Image_DecompressInternal: expand any supported format to RGBA32.
    /// No-op (true) when already RGBA32, mirroring the C quick reject.
    pub fn decompress_internal(&mut self) -> bool {
        if self.pix_type == PixFormat::Rgba32 {
            return true;
        }
        let pal = self.palette.clone();
        match decompress_to_rgba(
            &self.buffer,
            self.width as usize,
            self.height as usize,
            self.pix_type,
            self.flags,
            pal.as_deref(),
        ) {
            Some(out) => {
                self.buffer = out;
                self.size = self.buffer.len();
                self.pix_type = PixFormat::Rgba32;
                self.palette = None;
                true
            }
            None => false,
        }
    }
}

// ===========================================================================
// Load/save format tables (img_utils.c load_game/save_game) — dedup.
// Loader/saver callbacks live in other imagelib files (stub: data only).
// ===========================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum ImageHint {
    No = 0,
    Q1 = 1,
    Hl = 2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoadPixFormat {
    pub format_string: &'static str,
    pub ext: &'static str,
    pub hint: ImageHint,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SavePixFormat {
    pub format_string: &'static str,
    pub ext: &'static str,
}

const FMT: &str = "%s%s.%s";

pub const LOAD_GAME_FORMATS: &[LoadPixFormat] = &[
    LoadPixFormat { format_string: FMT, ext: "dds", hint: ImageHint::No },
    LoadPixFormat { format_string: FMT, ext: "bmp", hint: ImageHint::No },
    LoadPixFormat { format_string: FMT, ext: "tga", hint: ImageHint::No },
    LoadPixFormat { format_string: FMT, ext: "mip", hint: ImageHint::No },
    LoadPixFormat { format_string: FMT, ext: "mdl", hint: ImageHint::Hl },
    LoadPixFormat { format_string: FMT, ext: "spr", hint: ImageHint::Hl },
    LoadPixFormat { format_string: FMT, ext: "lmp", hint: ImageHint::Hl },
    LoadPixFormat { format_string: FMT, ext: "fnt", hint: ImageHint::Hl },
    LoadPixFormat { format_string: FMT, ext: "pal", hint: ImageHint::No },
];

pub const SAVE_GAME_FORMATS: &[SavePixFormat] = &[
    SavePixFormat { format_string: FMT, ext: "tga" },
    SavePixFormat { format_string: FMT, ext: "bmp" },
];

/// C `load_null`: a single sentinel entry (NULL format/ext/func).
pub const LOAD_NULL_FORMATS: &[LoadPixFormat] =
    &[LoadPixFormat { format_string: "", ext: "", hint: ImageHint::No }];
pub const SAVE_NULL_FORMATS: &[SavePixFormat] =
    &[SavePixFormat { format_string: "", ext: "" }];

// ===========================================================================
// Small math helpers (mathlib.c) — dedup
// ===========================================================================

/// NearestPOW from mathlib.c: smallest power of two >= value (and >= 1);
/// with `round_down`, step back one power when overshooting.
pub fn nearest_pow(value: i32, round_down: bool) -> i32 {
    if value <= 0 {
        return 1;
    }
    let mut n: i32 = 1;
    while n < value {
        n <<= 1;
    }
    if round_down && n > value {
        n >>= 1;
    }
    n
}

/// Image_RoundDimensions with an explicit `gl_round_down` cvar value.
pub fn round_dimensions(width: i32, height: i32, round_down: bool) -> (i32, i32) {
    (
        nearest_pow(width, round_down),
        nearest_pow(height, round_down),
    )
}

pub fn bound_i32(min: i32, v: i32, max: i32) -> i32 {
    if v < min {
        return min;
    }
    if v > max {
        return max;
    }
    v
}

pub fn bound_f32(min: f32, v: f32, max: f32) -> f32 {
    if v < min {
        return min;
    }
    if v > max {
        return max;
    }
    v
}

/// Image_ValidSize on explicit dims.
pub fn valid_size_dims(width: i32, height: i32) -> bool {
    !(width > IMAGE_MAXWIDTH
        || height > IMAGE_MAXHEIGHT
        || width <= 0
        || height <= 0)
}

/// Image_LumpValidSize on explicit dims.
pub fn lump_valid_size_dims(width: i32, height: i32) -> bool {
    !(width > LUMP_MAXWIDTH
        || height > LUMP_MAXHEIGHT
        || width <= 0
        || height <= 0)
}

// ===========================================================================
// Palettes
// ===========================================================================

fn pal_byte(pal: &[u8], idx: usize) -> u8 {
    pal.get(idx).copied().unwrap_or(0)
}

/// Image_SetPalette: build a 256-entry little-endian RGBA table from a
/// palette according to the rendermode. Short palettes read as zeroes
/// (C would read out of bounds; callers must pass 768/1024 bytes).
pub fn set_palette(pal: &[u8], rendermode: i32, d_table: &mut [u32; 256]) {
    for i in 0..256 {
        let rgba: [u8; 4] = match rendermode {
            x if x == LUMP_DECAL => {
                [pal_byte(pal, 765), pal_byte(pal, 766), pal_byte(pal, 767), i as u8]
            }
            x if x == LUMP_TRANSPARENT => {
                let p0 = pal_byte(pal, i * 3);
                let a = if pal_byte(pal, i) == 255 { pal_byte(pal, i) } else { 0xFF };
                [p0, pal_byte(pal, i * 3 + 1), pal_byte(pal, i * 3 + 2), a]
            }
            x if x == LUMP_EXTENDED => [
                pal_byte(pal, i * 4),
                pal_byte(pal, i * 4 + 1),
                pal_byte(pal, i * 4 + 2),
                pal_byte(pal, i * 4 + 3),
            ],
            // LUMP_QFONT / LUMP_NORMAL / unknown (C switch has no default;
            // entries would keep previous table values — zeroed here).
            _ => [
                pal_byte(pal, i * 3),
                pal_byte(pal, i * 3 + 1),
                pal_byte(pal, i * 3 + 2),
                0xFF,
            ],
        };
        d_table[i] = u32::from_le_bytes(rgba);
    }
}

/// Image_ComparePalette. `None` (NULL in C) yields PAL_INVALID.
pub fn compare_palette(pal: Option<&[u8]>) -> i32 {
    match pal {
        None => PAL_INVALID,
        Some(p) => {
            if p.len() >= 768 && p[..768] == PALETTE_Q1[..] {
                PAL_QUAKE1
            } else if p.len() >= 768 && p[..768] == PALETTE_HL[..] {
                PAL_HALFLIFE
            } else {
                PAL_CUSTOM
            }
        }
    }
}

/// The installed Q1 table (entry 255 forced transparent).
pub fn build_palette_q1_table() -> [u32; 256] {
    let mut t = [0u32; 256];
    set_palette(&PALETTE_Q1, LUMP_NORMAL, &mut t);
    t[255] = 0;
    t
}

/// The installed HL table (entry 255 forced transparent).
pub fn build_palette_hl_table() -> [u32; 256] {
    let mut t = [0u32; 256];
    set_palette(&PALETTE_HL, LUMP_NORMAL, &mut t);
    t[255] = 0;
    t
}

pub fn palette_has_color(table: &[u32; 256]) -> bool {
    table.iter().any(|&v| {
        let b = v.to_le_bytes();
        b[0] != b[1] || b[1] != b[2]
    })
}

/// Image_PaletteHueReplace: rotate hue of palette entries `[start..=end]`
/// (24-bit palette, 3 bytes per entry) to `new_hue` (0..=255 scale).
pub fn palette_hue_replace(pal_src: &mut [u8], new_hue: i32, start: i32, end: i32) {
    let hue = new_hue as f32 * (360.0f32 / 255.0f32);
    let mut i = start;
    while i <= end {
        if i < 0 {
            i += 1;
            continue;
        }
        let idx = i as usize * 3;
        if idx + 2 >= pal_src.len() {
            break;
        }
        let mut r = pal_src[idx] as f32;
        let mut g = pal_src[idx + 1] as f32;
        let mut b = pal_src[idx + 2] as f32;

        let maxcol = r.max(g).max(b) / 255.0;
        let mincol0 = r.min(g).min(b) / 255.0;
        if maxcol != 0.0 {
            let val = maxcol;
            let sat = (maxcol - mincol0) / maxcol;
            let mincol = val * (1.0 - sat);
            if hue <= 120.0 {
                b = mincol;
                if hue < 60.0 {
                    r = val;
                    g = mincol + hue * (val - mincol) / (120.0 - hue);
                } else {
                    g = val;
                    r = mincol + (120.0 - hue) * (val - mincol) / hue;
                }
            } else if hue <= 240.0 {
                r = mincol;
                if hue < 180.0 {
                    g = val;
                    b = mincol + (hue - 120.0) * (val - mincol) / (240.0 - hue);
                } else {
                    b = val;
                    g = mincol + (240.0 - hue) * (val - mincol) / (hue - 120.0);
                }
            } else {
                g = mincol;
                if hue < 300.0 {
                    b = val;
                    r = mincol + (hue - 240.0) * (val - mincol) / (360.0 - hue);
                } else {
                    r = val;
                    b = mincol + (360.0 - hue) * (val - mincol) / (hue - 240.0);
                }
            }
            pal_src[idx] = (r * 255.0) as u8;
            pal_src[idx + 1] = (g * 255.0) as u8;
            pal_src[idx + 2] = (b * 255.0) as u8;
        }
        i += 1;
    }
}

// ===========================================================================
// 8-bit -> RGBA expansion (Image_Copy8bitRGBA)
// ===========================================================================

/// Copy indexed pixels through a palette table into 32-bit RGBA output.
/// `input` is mutated when `has_luma` (values >= 224 cleared to 0), as in C.
/// Returns false on short buffers.
pub fn copy8bit_rgba(
    table: &[u32; 256],
    input: &mut [u8],
    out: &mut [u8],
    pixels: usize,
    has_luma: bool,
) -> bool {
    if input.len() < pixels || out.len() < pixels * 4 {
        return false;
    }
    if has_luma {
        for v in input[..pixels].iter_mut() {
            if *v >= 224 {
                *v = 0;
            }
        }
    }
    for (i, &px) in input[..pixels].iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&table[px as usize].to_le_bytes());
    }
    true
}

// ===========================================================================
// Resampling — fixed-point 16.16 math identical to the C originals.
// ===========================================================================

fn resample_line_lerp(in_row: &[u8], out: &mut [u8], in_w: usize, out_w: usize, bpp: usize) {
    let fstep = (in_w as f32 * 65536.0 / out_w as f32) as i64;
    let endx = in_w.saturating_sub(1) as i64;
    let mut f: i64 = 0;
    let mut oldx: i64 = 0;
    for j in 0..out_w {
        let xi = f >> 16;
        if xi != oldx {
            // C advances a pointer by (xi-oldx)*bpp bytes.
            debug_assert!(xi >= oldx);
        }
        let base = (xi as usize) * bpp;
        if xi < endx {
            let lerp = (f & 0xFFFF) as i32;
            for c in 0..bpp {
                let cur = in_row[base + c] as i32;
                let nxt = in_row[base + bpp + c] as i32;
                out[j * bpp + c] = (((nxt - cur) * lerp) >> 16).wrapping_add(cur) as u8;
            }
        } else {
            out[j * bpp..(j + 1) * bpp].copy_from_slice(&in_row[base..base + bpp]);
        }
        oldx = xi;
        f += fstep;
    }
}

/// Generic two-stage lerp resample shared by the 24- and 32-bit C routines.
/// Vertical stage keeps the C two-row cache (row1/row2 with the
/// `yi == oldy+1` memcpy shortcut) but materializes rows explicitly.
fn resample_lerp_bpp(
    indata: &[u8],
    in_w: usize,
    in_h: usize,
    outdata: &mut [u8],
    out_w: usize,
    out_h: usize,
    bpp: usize,
) -> bool {
    if in_w == 0 || in_h == 0 || out_w == 0 || out_h == 0 {
        return false;
    }
    if indata.len() < in_w * in_h * bpp || outdata.len() < out_w * out_h * bpp {
        return false;
    }
    let in_row = |y: usize| -> &[u8] {
        &indata[y * in_w * bpp..(y + 1) * in_w * bpp]
    };
    let row_bytes = out_w * bpp;
    let mut row1 = vec![0u8; row_bytes];
    let mut row2 = vec![0u8; row_bytes];
    resample_line_lerp(in_row(0), &mut row1, in_w, out_w, bpp);
    if in_h > 1 {
        // C unconditionally reads row 1 here; with a single input row the
        // second row is never used (yi < endy is never true), so reuse row1.
        resample_line_lerp(in_row(1), &mut row2, in_w, out_w, bpp);
    } else {
        row2.copy_from_slice(&row1);
    }

    let fstep = (in_h as f32 * 65536.0 / out_h as f32) as i64;
    let endy = in_h as i64 - 1;
    let mut oldy: i64 = 0;
    let mut f: i64 = 0;
    for i in 0..out_h {
        let yi = f >> 16;
        let out_off = i * row_bytes;
        if yi < endy {
            let lerp = (f & 0xFFFF) as i32;
            if yi != oldy {
                if yi == oldy + 1 {
                    row1.copy_from_slice(&row2);
                } else {
                    resample_line_lerp(in_row(yi as usize), &mut row1, in_w, out_w, bpp);
                }
                resample_line_lerp(
                    in_row((yi as usize) + 1),
                    &mut row2,
                    in_w,
                    out_w,
                    bpp,
                );
                oldy = yi;
            }
            for k in 0..row_bytes {
                let r1 = row1[k] as i32;
                let r2 = row2[k] as i32;
                outdata[out_off + k] = (((r2 - r1) * lerp) >> 16).wrapping_add(r1) as u8;
            }
        } else {
            if yi != oldy {
                if yi == oldy + 1 {
                    row1.copy_from_slice(&row2);
                } else {
                    resample_line_lerp(in_row(yi as usize), &mut row1, in_w, out_w, bpp);
                }
                oldy = yi;
            }
            outdata[out_off..out_off + row_bytes].copy_from_slice(&row1);
        }
        f += fstep;
    }
    true
}

/// Generic nearest-neighbour resample (C *Nolerp routines). The C 24-bit
/// tail has a stray `out += 2` / `out += 1` that punches holes for widths
/// not divisible by 4; that bug is not reproduced (see SUMMARY).
fn resample_nolerp_bpp(
    indata: &[u8],
    in_w: usize,
    in_h: usize,
    outdata: &mut [u8],
    out_w: usize,
    out_h: usize,
    bpp: usize,
) -> bool {
    if in_w == 0 || in_h == 0 || out_w == 0 || out_h == 0 {
        return false;
    }
    if indata.len() < in_w * in_h * bpp || outdata.len() < out_w * out_h * bpp {
        return false;
    }
    let fracstep = (in_w * 0x10000 / out_w) as u64;
    for i in 0..out_h {
        let src_y = i * in_h / out_h;
        let in_row_off = src_y * in_w * bpp;
        let mut frac: u64 = fracstep >> 1;
        for j in 0..out_w {
            let sx = ((frac >> 16) as usize).min(in_w - 1);
            let s = in_row_off + sx * bpp;
            let d = (i * out_w + j) * bpp;
            outdata[d..d + bpp].copy_from_slice(&indata[s..s + bpp]);
            frac += fracstep;
        }
    }
    true
}

fn dims_ok(in_w: i32, in_h: i32, out_w: i32, out_h: i32) -> Option<(usize, usize, usize, usize)> {
    if in_w <= 0 || in_h <= 0 || out_w <= 0 || out_h <= 0 {
        return None;
    }
    Some((in_w as usize, in_h as usize, out_w as usize, out_h as usize))
}

/// Image_Resample32Lerp
pub fn resample32_lerp(
    indata: &[u8], in_w: i32, in_h: i32, outdata: &mut [u8], out_w: i32, out_h: i32,
) -> bool {
    match dims_ok(in_w, in_h, out_w, out_h) {
        Some((a, b, c, d)) => resample_lerp_bpp(indata, a, b, outdata, c, d, 4),
        None => false,
    }
}

/// Image_Resample32Nolerp
pub fn resample32_nolerp(
    indata: &[u8], in_w: i32, in_h: i32, outdata: &mut [u8], out_w: i32, out_h: i32,
) -> bool {
    match dims_ok(in_w, in_h, out_w, out_h) {
        Some((a, b, c, d)) => resample_nolerp_bpp(indata, a, b, outdata, c, d, 4),
        None => false,
    }
}

/// Image_Resample24Lerp
pub fn resample24_lerp(
    indata: &[u8], in_w: i32, in_h: i32, outdata: &mut [u8], out_w: i32, out_h: i32,
) -> bool {
    match dims_ok(in_w, in_h, out_w, out_h) {
        Some((a, b, c, d)) => resample_lerp_bpp(indata, a, b, outdata, c, d, 3),
        None => false,
    }
}

/// Image_Resample24Nolerp
pub fn resample24_nolerp(
    indata: &[u8], in_w: i32, in_h: i32, outdata: &mut [u8], out_w: i32, out_h: i32,
) -> bool {
    match dims_ok(in_w, in_h, out_w, out_h) {
        Some((a, b, c, d)) => resample_nolerp_bpp(indata, a, b, outdata, c, d, 3),
        None => false,
    }
}

/// Image_Resample8Nolerp
pub fn resample8_nolerp(
    indata: &[u8], in_w: i32, in_h: i32, outdata: &mut [u8], out_w: i32, out_h: i32,
) -> bool {
    match dims_ok(in_w, in_h, out_w, out_h) {
        Some((a, b, c, d)) => resample_nolerp_bpp(indata, a, b, outdata, c, d, 1),
        None => false,
    }
}

/// Image_ResampleInternal as a pure function: returns `(buffer, resampled)`.
/// Identical dims or an unsupported format return a copy of the input with
/// `resampled == false` (C returns the original pointer in those cases).
/// Indexed formats always use the nolerp path, as in C.
pub fn resample_internal(
    indata: &[u8],
    in_w: i32,
    in_h: i32,
    out_w: i32,
    out_h: i32,
    pix_type: PixFormat,
    use_lerp: bool,
) -> (Vec<u8>, bool) {
    if in_w == out_w && in_h == out_h {
        return (indata.to_vec(), false);
    }
    if in_w <= 0 || in_h <= 0 || out_w <= 0 || out_h <= 0 {
        return (indata.to_vec(), false);
    }
    let (ow, oh) = (out_w as usize, out_h as usize);
    let ok = match pix_type {
        PixFormat::Indexed24 | PixFormat::Indexed32 => {
            let mut out = vec![0u8; ow * oh];
            let r = resample8_nolerp(indata, in_w, in_h, &mut out, out_w, out_h);
            if r { out } else { return (indata.to_vec(), false) }
        }
        PixFormat::Rgb24 | PixFormat::Bgr24 => {
            let mut out = vec![0u8; ow * oh * 3];
            let r = if use_lerp {
                resample24_lerp(indata, in_w, in_h, &mut out, out_w, out_h)
            } else {
                resample24_nolerp(indata, in_w, in_h, &mut out, out_w, out_h)
            };
            if r { out } else { return (indata.to_vec(), false) }
        }
        PixFormat::Rgba32 | PixFormat::Bgra32 => {
            let mut out = vec![0u8; ow * oh * 4];
            let r = if use_lerp {
                resample32_lerp(indata, in_w, in_h, &mut out, out_w, out_h)
            } else {
                resample32_nolerp(indata, in_w, in_h, &mut out, out_w, out_h)
            };
            if r { out } else { return (indata.to_vec(), false) }
        }
        _ => return (indata.to_vec(), false),
    };
    (ok, true)
}

// ===========================================================================
// Flood (Image_FloodInternal)
// ===========================================================================

/// Pure Image_FloodInternal: returns `(buffer, resampled)`. The output is
/// pre-filled like the C `Q_memset`: indexed → 0xFF, otherwise every byte
/// 0x80 (memset takes the low byte of 0x00808080). Input pixels are copied
/// over the top-left region, as in C.
pub fn flood_internal(
    indata: &[u8],
    in_w: i32,
    in_h: i32,
    out_w: i32,
    out_h: i32,
    pix_type: PixFormat,
) -> (Vec<u8>, bool) {
    if in_w == out_w && in_h == out_h {
        return (indata.to_vec(), false);
    }
    if !pix_type.is_supported() || out_w <= 0 || out_h <= 0 || in_w < 0 || in_h < 0 {
        return (indata.to_vec(), false);
    }
    let samples = pf_bpp(pix_type);
    let (iw, ih, ow, oh) = (
        in_w.max(0) as usize,
        in_h.max(0) as usize,
        out_w as usize,
        out_h as usize,
    );
    let fill = if samples == 1 { 0xFFu8 } else { 0x80u8 };
    let mut out = vec![fill; ow * oh * samples];
    for y in 0..oh.min(ih) {
        for x in 0..iw.min(ow) {
            let s = (y * iw + x) * samples;
            let d = (y * ow + x) * samples;
            if s + samples <= indata.len() {
                out[d..d + samples].copy_from_slice(&indata[s..s + samples]);
            }
        }
    }
    (out, true)
}

// ===========================================================================
// Flip / rotate (Image_FlipInternal)
// ===========================================================================

/// Pure Image_FlipInternal: returns `(buffer, changed)`. Updates
/// `width`/`height` in place (swapped when IMAGE_ROT_90 is set). With no
/// flip flags, or for an unsupported format, returns a copy of the input
/// with `changed == false` and dims untouched.
pub fn flip_internal(
    input: &[u8],
    width: &mut u16,
    height: &mut u16,
    pix_type: PixFormat,
    flags: u32,
) -> (Vec<u8>, bool) {
    if flags & (IMAGE_FLIP_X | IMAGE_FLIP_Y | IMAGE_ROT_90) == 0 {
        return (input.to_vec(), false);
    }
    if !pix_type.is_supported() {
        return (input.to_vec(), false);
    }
    let w = *width as usize;
    let h = *height as usize;
    let samples = pf_bpp(pix_type);
    if w == 0 || h == 0 || input.len() < w * h * samples {
        return (input.to_vec(), false);
    }
    let flip_x = flags & IMAGE_FLIP_X != 0;
    let flip_y = flags & IMAGE_FLIP_Y != 0;
    let flip_i = flags & IMAGE_ROT_90 != 0;
    let mut out = vec![0u8; w * h * samples];
    if flip_i {
        // C loops x outer / y inner reading column-wise; output dims swap.
        for x in 0..w {
            let sx = if flip_x { w - 1 - x } else { x };
            for y in 0..h {
                let sy = if flip_y { h - 1 - y } else { y };
                let s = (sy * w + sx) * samples;
                let d = (x * h + y) * samples;
                out[d..d + samples].copy_from_slice(&input[s..s + samples]);
            }
        }
        *width = h as u16;
        *height = w as u16;
    } else {
        for y in 0..h {
            let sy = if flip_y { h - 1 - y } else { y };
            for x in 0..w {
                let sx = if flip_x { w - 1 - x } else { x };
                let s = (sy * w + sx) * samples;
                let d = (y * w + x) * samples;
                out[d..d + samples].copy_from_slice(&input[s..s + samples]);
            }
        }
    }
    (out, true)
}

// ===========================================================================
// Luma (Image_CreateLumaInternal)
// ===========================================================================

/// Pure Image_CreateLumaInternal. Indexed: new buffer keeping only pixels
/// >= 224. RGB/RGBA: clears channels < 32 in `fin` in place (returns a copy
/// of the mutated input, mirroring the C same-pointer return). Without
/// IMAGE_HAS_LUMA, or for an unsupported format, input is unchanged.
pub fn create_luma_internal(
    fin: &mut [u8],
    width: i32,
    height: i32,
    pix_type: PixFormat,
    flags: u32,
) -> Vec<u8> {
    if flags & IMAGE_HAS_LUMA == 0 {
        return fin.to_vec();
    }
    let pixels = (width.max(0) as usize) * (height.max(0) as usize);
    match pix_type {
        PixFormat::Indexed24 | PixFormat::Indexed32 => {
            let mut out = vec![0u8; pixels];
            for i in 0..pixels.min(fin.len()) {
                out[i] = if fin[i] >= 224 { fin[i] } else { 0 };
            }
            out
        }
        PixFormat::Rgb24 | PixFormat::Bgr24 => {
            for i in 0..pixels {
                for c in 0..3 {
                    let idx = i * 3 + c;
                    if idx < fin.len() && fin[idx] < 32 {
                        fin[idx] = 0;
                    }
                }
            }
            fin.to_vec()
        }
        PixFormat::Rgba32 | PixFormat::Bgra32 => {
            for i in 0..pixels {
                for c in 0..3 {
                    let idx = i * 4 + c;
                    if idx < fin.len() && fin[idx] < 32 {
                        fin[idx] = 0;
                    }
                }
            }
            fin.to_vec()
        }
        _ => fin.to_vec(),
    }
}

// ===========================================================================
// Decompress to RGBA (Image_Decompress) — pure core
// ===========================================================================

/// Expand `data` (w×h) of `pix_type` to a fresh RGBA32 buffer.
/// Indexed24 needs a 768-byte palette (`None` → built-in HL palette, as
/// the C `Image_GetPaletteLMP` falls back to HL); Indexed32 needs a
/// 1024-byte palette interpreted as little-endian RGBA quads.
/// Returns `None` for unsupported formats / short buffers.
pub fn decompress_to_rgba(
    data: &[u8],
    width: usize,
    height: usize,
    pix_type: PixFormat,
    flags: u32,
    palette: Option<&[u8]>,
) -> Option<Vec<u8>> {
    let pixels = width.checked_mul(height)?;
    let mut out = vec![0u8; pixels * 4];
    match pix_type {
        PixFormat::Indexed24 => {
            let (pal, mode, from_default) = match palette {
                Some(p) => {
                    let mode = if flags & IMAGE_HAS_ALPHA != 0 {
                        if flags & IMAGE_COLORINDEX != 0 {
                            LUMP_DECAL
                        } else {
                            LUMP_TRANSPARENT
                        }
                    } else {
                        LUMP_NORMAL
                    };
                    (p, mode, false)
                }
                None => (&PALETTE_HL[..], LUMP_NORMAL, true),
            };
            let mut table = [0u32; 256];
            set_palette(pal, mode, &mut table);
            if !from_default && mode != LUMP_DECAL {
                table[255] &= 0x00FF_FFFF;
            }
            let mut tmp_in = data.to_vec();
            if copy8bit_rgba(&table, &mut tmp_in, &mut out, pixels, flags & IMAGE_HAS_LUMA != 0) {
                Some(out)
            } else {
                None
            }
        }
        PixFormat::Indexed32 => {
            let pal = palette?;
            if pal.len() < 1024 || data.len() < pixels {
                return None;
            }
            let mut table = [0u32; 256];
            for i in 0..256 {
                table[i] = u32::from_le_bytes([
                    pal[i * 4],
                    pal[i * 4 + 1],
                    pal[i * 4 + 2],
                    pal[i * 4 + 3],
                ]);
            }
            let mut tmp_in = data.to_vec();
            if copy8bit_rgba(&table, &mut tmp_in, &mut out, pixels, flags & IMAGE_HAS_LUMA != 0) {
                Some(out)
            } else {
                None
            }
        }
        PixFormat::Bgr24 => {
            if data.len() < pixels * 3 {
                return None;
            }
            for i in 0..pixels {
                out[i * 4] = data[i * 3 + 2];
                out[i * 4 + 1] = data[i * 3 + 1];
                out[i * 4 + 2] = data[i * 3];
                out[i * 4 + 3] = 255;
            }
            Some(out)
        }
        PixFormat::Rgb24 => {
            if data.len() < pixels * 3 {
                return None;
            }
            for i in 0..pixels {
                out[i * 4] = data[i * 3];
                out[i * 4 + 1] = data[i * 3 + 1];
                out[i * 4 + 2] = data[i * 3 + 2];
                out[i * 4 + 3] = 255;
            }
            Some(out)
        }
        PixFormat::Bgra32 => {
            if data.len() < pixels * 4 {
                return None;
            }
            for i in 0..pixels {
                out[i * 4] = data[i * 4 + 2];
                out[i * 4 + 1] = data[i * 4 + 1];
                out[i * 4 + 2] = data[i * 4];
                out[i * 4 + 3] = data[i * 4 + 3];
            }
            Some(out)
        }
        PixFormat::Rgba32 => {
            if data.len() < pixels * 4 {
                return None;
            }
            out.copy_from_slice(&data[..pixels * 4]);
            Some(out)
        }
        _ => None,
    }
}

// ===========================================================================
// Gamma (Image_LightGamma)
// ===========================================================================

/// Gamma lookup table exactly as built in C:
/// `255 * pow(i/255, 2.2/gamma)`, rounded (+0.5), gamma clamped to
/// [MIN_GAMMA, MAX_GAMMA].
pub fn gamma_table(tex_gamma: f32) -> [u8; 256] {
    let g = bound_f32(MIN_GAMMA, tex_gamma, MAX_GAMMA);
    let mut table = [0u8; 256];
    for (i, v) in table.iter_mut().enumerate() {
        let f = 255.0f64 * ((i as f32 / 255.0f32).powf(2.2f32 / g) as f64);
        let inf = (f + 0.5) as i32;
        *v = bound_i32(0, inf, 255) as u8;
    }
    table
}

/// Apply gamma to the RGB channels of an RGBA buffer in place.
/// Pure buffer helper — the caller checks the pixel type, mirroring the
/// C guard in Image_LightGamma.
pub fn light_gamma_rgba(buffer: &mut [u8], pixels: usize, tex_gamma: f32) -> bool {
    let table = gamma_table(tex_gamma);
    let n = pixels.min(buffer.len() / 4);
    for i in 0..n {
        for c in 0..3 {
            buffer[i * 4 + c] = table[buffer[i * 4 + c] as usize];
        }
    }
    true
}

// ===========================================================================
// Remap (Image_RemapInternal)
// ===========================================================================

/// Image_RemapInternal: Indexed32 palettes are first converted to 24-bit,
/// then suit/plate hue ranges are replaced by `top_color`/`bottom_color`.
pub fn remap_internal(pic: &mut RgbData, top_color: i32, bottom_color: i32) -> bool {
    match pic.pix_type {
        PixFormat::Indexed24 => {}
        PixFormat::Indexed32 => {
            if !pic.convert_pal_to24bit() {
                return false;
            }
        }
        _ => return false,
    }
    let pal = match pic.palette.as_mut() {
        Some(p) => p,
        None => return false,
    };
    palette_hue_replace(pal, top_color, SUIT_HUE_START, SUIT_HUE_END);
    palette_hue_replace(pal, bottom_color, PLATE_HUE_START, PLATE_HUE_END);
    true
}

// ===========================================================================
// 5x5 filters (FILTER table + Image_ApplyFilter)
// ===========================================================================

/// FILTER[filter][pos_x][pos_y] — verbatim from img_utils.c.
pub const FILTER_TABLE: [[[f32; FILTER_SIZE]; FILTER_SIZE]; NUM_FILTERS] = [
    [
        [0.0, 0.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 1.0, 1.0, 0.0],
        [0.0, 1.0, 1.0, 1.0, 0.0],
        [0.0, 1.0, 1.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 0.0, 0.0],
    ],
    [
        [0.0, 0.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 1.0, 1.0, 0.0],
        [0.0, 1.0, 4.0, 1.0, 0.0],
        [0.0, 1.0, 1.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 0.0, 0.0],
    ],
    [
        [0.0, 0.0, 0.0, 0.0, 0.0],
        [0.0, -1.0, -1.0, -1.0, 0.0],
        [0.0, -1.0, 8.0, -1.0, 0.0],
        [0.0, -1.0, -1.0, -1.0, 0.0],
        [0.0, 0.0, 0.0, 0.0, 0.0],
    ],
    [
        [-0.7, -0.7, -0.7, -0.7, 0.0],
        [-0.7, -0.7, -0.7, 0.0, 0.7],
        [-0.7, -0.7, 0.0, 0.7, 0.7],
        [-0.7, 0.0, 0.7, 0.7, 0.7],
        [0.0, 0.7, 0.7, 0.7, 0.7],
    ],
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlendFunc {
    Add,
    Blend,
    Decal,
    Replace,
    AddSigned,
    Modulate,
}

impl BlendFunc {
    pub fn from_gl(v: u32) -> Self {
        match v {
            GL_ADD => Self::Add,
            GL_BLEND => Self::Blend,
            GL_DECAL => Self::Decal,
            GL_REPLACE => Self::Replace,
            GL_ADD_SIGNED => Self::AddSigned,
            _ => Self::Modulate,
        }
    }
    pub fn to_gl(self) -> u32 {
        match self {
            Self::Add => GL_ADD,
            Self::Blend => GL_BLEND,
            Self::Decal => GL_DECAL,
            Self::Replace => GL_REPLACE,
            Self::AddSigned => GL_ADD_SIGNED,
            Self::Modulate => GL_MODULATE,
        }
    }
}

/// dedup: `imgfilter_t`
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImgFilter {
    pub filter: i32,
    pub factor: f32,
    pub bias: f32,
    pub flags: u32,
    pub blend_func: BlendFunc,
}

impl Default for ImgFilter {
    fn default() -> Self {
        Self {
            filter: BLUR_FILTER,
            factor: 1.0,
            bias: 0.0,
            flags: 0,
            blend_func: BlendFunc::Modulate,
        }
    }
}

/// Image_ApplyFilter: decompress to RGBA, convolve with the 5×5 kernel
/// (toroidal wrap), multiply by `factor`, add `bias`, clamp, optionally
/// grayscale (NTSC weights, normalized to 0..1 as in C), then blend with
/// the source using the TexEnv-style formula. Alpha is preserved.
pub fn apply_filter(
    pic: &mut RgbData,
    filter: i32,
    factor: f32,
    bias: f32,
    flags: u32,
    blend: BlendFunc,
) -> bool {
    if filter < 0 || filter as usize >= NUM_FILTERS {
        return false;
    }
    if !pic.decompress_internal() {
        return false;
    }
    let w = pic.width as usize;
    let h = pic.height as usize;
    if w == 0 || h == 0 || pic.buffer.len() < w * h * 4 {
        return false;
    }
    let kernel = &FILTER_TABLE[filter as usize];
    let src = pic.buffer.clone();
    let mut out = src.clone();
    let half = (FILTER_SIZE / 2) as i32;
    for y in 0..h {
        for x in 0..w {
            let mut vout = [0.0f32; 3];
            for pos_x in 0..FILTER_SIZE {
                for pos_y in 0..FILTER_SIZE {
                    let img_x =
                        (x as i32 - half + pos_x as i32).rem_euclid(w as i32) as usize;
                    let img_y =
                        (y as i32 - half + pos_y as i32).rem_euclid(h as i32) as usize;
                    let k = kernel[pos_x][pos_y];
                    let s = (img_y * w + img_x) * 4;
                    vout[0] += src[s] as f32 * k;
                    vout[1] += src[s + 1] as f32 * k;
                    vout[2] += src[s + 2] as f32 * k;
                }
            }
            for c in vout.iter_mut() {
                *c *= factor;
                *c += bias;
                *c = bound_f32(0.0, *c, 255.0);
            }
            if flags & FILTER_GRAYSCALE != 0 {
                let avg = (vout[0] * 30.0 + vout[1] * 59.0 + vout[2] * 11.0) / 100.0;
                vout = [avg / 255.0; 3];
            }
            let d = (y * w + x) * 4;
            for c in 0..3 {
                let s = src[d + c] as f32 / 255.0;
                let tmp = match blend {
                    BlendFunc::Add => vout[c] + s,
                    BlendFunc::Blend => vout[c] * s * 2.0,
                    BlendFunc::Decal | BlendFunc::Replace => vout[c],
                    BlendFunc::AddSigned => (vout[c] + s) - 0.5,
                    BlendFunc::Modulate => vout[c] * s,
                };
                out[d + c] = bound_f32(0.0, tmp * 255.0, 255.0) as u8;
            }
        }
    }
    pic.buffer = out;
    pic.size = pic.buffer.len();
    true
}

// ===========================================================================
// ImageState — the C `image` global (imglib_t), dedup.
// ===========================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CurrentPal {
    Q1,
    Hl,
    Pal24,
}

#[derive(Clone, Debug)]
pub struct ImageState {
    pub width: u16,
    pub height: u16,
    pub depth: u16,
    pub num_mips: u8,
    pub encode: u16,
    pub pix_type: PixFormat,
    pub flags: u32,
    pub size: usize,
    pub ptr: u32,
    pub bpp: i32,
    pub rgba: Vec<u8>,
    pub palette: Option<Vec<u8>>,
    pub d_rendermode: i32,
    pub current_pal: Option<CurrentPal>,
    pub d_8to_q1_table: [u32; 256],
    pub d_8to_hl_table: [u32; 256],
    pub d_8to24_table: [u32; 256],
    pub q1palette_init: bool,
    pub hlpalette_init: bool,
    pub fog_params: Rgba,
    pub temp_buffer: Vec<u8>,
    pub cmd_flags: u32,
    pub force_flags: u32,
    /// `gl_round_down` cvar value (0 = round up to nearest_pow).
    pub gl_round_down: i32,
    pub load_formats: &'static [LoadPixFormat],
    pub save_formats: &'static [SavePixFormat],
    pub initialized: bool,
    /// Host_IsDedicated() result (used by AddIndexedImageToPack).
    pub is_dedicated: bool,
}

impl Default for ImageState {
    fn default() -> Self {
        Self::new()
    }
}

impl ImageState {
    pub fn new() -> Self {
        Self {
            width: 0,
            height: 0,
            depth: 0,
            num_mips: 0,
            encode: 0,
            pix_type: PixFormat::Unknown,
            flags: 0,
            size: 0,
            ptr: 0,
            bpp: 0,
            rgba: Vec::new(),
            palette: None,
            d_rendermode: LUMP_NORMAL,
            current_pal: None,
            d_8to_q1_table: [0; 256],
            d_8to_hl_table: [0; 256],
            d_8to24_table: [0; 256],
            q1palette_init: false,
            hlpalette_init: false,
            fog_params: [0; 4],
            temp_buffer: Vec::new(),
            cmd_flags: 0,
            force_flags: 0,
            gl_round_down: 0,
            load_formats: LOAD_NULL_FORMATS,
            save_formats: SAVE_NULL_FORMATS,
            initialized: false,
            is_dedicated: false,
        }
    }

    /// Image_Init (host-type branch only; pool/cvar creation is stubbed).
    pub fn init(&mut self, host_normal: bool, is_dedicated: bool) {
        self.is_dedicated = is_dedicated;
        self.temp_buffer.clear();
        if host_normal {
            self.cmd_flags = IL_USE_LERPING | IL_ALLOW_OVERWRITE;
            self.load_formats = LOAD_GAME_FORMATS;
            self.save_formats = SAVE_GAME_FORMATS;
        } else {
            self.load_formats = LOAD_NULL_FORMATS;
            self.save_formats = SAVE_NULL_FORMATS;
        }
        self.initialized = true;
    }

    /// Image_Shutdown: pool free is stubbed; buffers are dropped.
    pub fn shutdown(&mut self) {
        self.temp_buffer.clear();
        self.rgba.clear();
        self.initialized = false;
    }

    /// Image_Reset (img_main.c).
    pub fn reset(&mut self) {
        self.width = 0;
        self.height = 0;
        self.depth = 0;
        self.flags = 0;
        self.pix_type = PixFormat::Unknown;
        self.fog_params = [0; 4];
        self.encode = 0;
        self.palette = None;
        self.rgba.clear();
        self.ptr = 0;
        self.size = 0;
        self.num_mips = 0;
        self.bpp = 0;
    }

    /// Image_CheckFlag
    pub fn check_flag(&self, bit: u32) -> bool {
        self.force_flags & bit != 0 || self.cmd_flags & bit != 0
    }

    /// Image_SetForceFlags
    pub fn set_force_flags(&mut self, flags: u32) {
        self.force_flags = flags;
    }

    /// Image_AddCmdFlags
    pub fn add_cmd_flags(&mut self, flags: u32) {
        self.cmd_flags |= flags;
    }

    /// Image_RoundDimensions using the `gl_round_down` cvar value.
    pub fn round_dimensions(&self, width: &mut i32, height: &mut i32) {
        let (w, h) = round_dimensions(*width, *height, self.gl_round_down != 0);
        *width = w;
        *height = h;
    }

    /// Image_ValidSize
    pub fn valid_size(&self) -> bool {
        valid_size_dims(self.width as i32, self.height as i32)
    }

    /// Image_LumpValidSize
    pub fn lump_valid_size(&self) -> bool {
        lump_valid_size_dims(self.width as i32, self.height as i32)
    }

    pub fn current_palette(&self) -> Option<&[u32; 256]> {
        match self.current_pal {
            Some(CurrentPal::Q1) => Some(&self.d_8to_q1_table),
            Some(CurrentPal::Hl) => Some(&self.d_8to_hl_table),
            Some(CurrentPal::Pal24) => Some(&self.d_8to24_table),
            None => None,
        }
    }

    pub fn current_palette_mut(&mut self) -> Option<&mut [u32; 256]> {
        match self.current_pal {
            Some(CurrentPal::Q1) => Some(&mut self.d_8to_q1_table),
            Some(CurrentPal::Hl) => Some(&mut self.d_8to_hl_table),
            Some(CurrentPal::Pal24) => Some(&mut self.d_8to24_table),
            None => None,
        }
    }

    /// Image_GetPaletteQ1
    pub fn get_palette_q1(&mut self) {
        self.d_rendermode = LUMP_NORMAL;
        if !self.q1palette_init {
            set_palette(&PALETTE_Q1, LUMP_NORMAL, &mut self.d_8to_q1_table);
            self.d_8to_q1_table[255] = 0;
            self.q1palette_init = true;
        }
        self.current_pal = Some(CurrentPal::Q1);
    }

    /// Image_GetPaletteHL
    pub fn get_palette_hl(&mut self) {
        self.d_rendermode = LUMP_NORMAL;
        if !self.hlpalette_init {
            set_palette(&PALETTE_HL, LUMP_NORMAL, &mut self.d_8to_hl_table);
            self.d_8to_hl_table[255] = 0;
            self.hlpalette_init = true;
        }
        self.current_pal = Some(CurrentPal::Hl);
    }

    /// Image_GetPaletteBMP
    pub fn get_palette_bmp(&mut self, pal: Option<&[u8]>) {
        self.d_rendermode = LUMP_EXTENDED;
        if let Some(p) = pal {
            set_palette(p, LUMP_EXTENDED, &mut self.d_8to24_table);
            self.current_pal = Some(CurrentPal::Pal24);
        }
    }

    /// Image_GetPaletteLMP
    pub fn get_palette_lmp(&mut self, pal: Option<&[u8]>, rendermode: i32) {
        self.d_rendermode = rendermode;
        if let Some(p) = pal {
            set_palette(p, rendermode, &mut self.d_8to24_table);
            if rendermode != LUMP_DECAL {
                self.d_8to24_table[255] &= 0x00FF_FFFF;
            }
            self.current_pal = Some(CurrentPal::Pal24);
        } else if rendermode == LUMP_QFONT {
            set_palette(&PALETTE_Q1, rendermode, &mut self.d_8to24_table);
            self.d_8to24_table[0] = 0;
            self.current_pal = Some(CurrentPal::Pal24);
        } else {
            self.get_palette_hl();
        }
    }

    /// Image_CopyPalette32bit: stash the current table as RGBA bytes.
    pub fn copy_palette32bit(&mut self) {
        if self.palette.is_some() {
            return;
        }
        let table = match self.current_palette() {
            Some(t) => *t,
            None => return,
        };
        let mut bytes = Vec::with_capacity(1024);
        for v in table.iter() {
            bytes.extend_from_slice(&v.to_le_bytes());
        }
        self.palette = Some(bytes);
    }

    /// Image_CopyParms
    pub fn copy_parms(&mut self, src: &RgbData) {
        self.reset();
        self.width = src.width;
        self.height = src.height;
        self.pix_type = src.pix_type;
        self.flags = src.flags;
        self.size = src.size;
        self.palette = src.palette.clone();
        self.fog_params = src.fog_params;
    }

    /// Image_Copy (copy out of temp_buffer).
    pub fn image_copy(&self, size: usize) -> Vec<u8> {
        let n = size.min(self.temp_buffer.len());
        self.temp_buffer[..n].to_vec()
    }

    /// Image_Copy8bitRGBA against the installed palette. Sets
    /// IMAGE_HAS_COLOR when the palette is not pure gray, and switches
    /// `pix_type` to RGBA32 on success. `input` may be mutated (luma).
    pub fn copy8bit_rgba(&mut self, input: &mut [u8], out: &mut [u8], pixels: usize) -> bool {
        let table = match self.current_palette() {
            Some(t) => *t,
            None => return false,
        };
        let has_luma = self.flags & IMAGE_HAS_LUMA != 0;
        let ok = copy8bit_rgba(&table, input, out, pixels, has_luma);
        if ok {
            if palette_has_color(&table) {
                self.flags |= IMAGE_HAS_COLOR;
            }
            self.pix_type = PixFormat::Rgba32;
        }
        ok
    }

    /// Image_AddIndexedImageToPack into `self.rgba`.
    pub fn add_indexed_image_to_pack(
        &mut self,
        input: &mut [u8],
        width: u16,
        height: u16,
    ) -> bool {
        let mipsize = width as usize * height as usize;
        let mut expand_to_rgba = true;
        if self.check_flag(IL_KEEP_8BIT) {
            expand_to_rgba = false;
        } else if !self.is_dedicated
            && self.flags & (IMAGE_HAS_LUMA | IMAGE_QUAKESKY) != 0
        {
            expand_to_rgba = false;
        }
        self.size = mipsize;
        if expand_to_rgba {
            self.size *= 4;
        } else {
            self.copy_palette32bit();
        }
        if input.len() < mipsize {
            return false;
        }
        if !expand_to_rgba {
            self.rgba = input[..mipsize].to_vec();
            return true;
        }
        let table = match self.current_palette() {
            Some(t) => *t,
            None => return false,
        };
        let has_luma = self.flags & IMAGE_HAS_LUMA != 0;
        let mut rgba = vec![0u8; mipsize * 4];
        if !copy8bit_rgba(&table, input, &mut rgba, mipsize, has_luma) {
            return false;
        }
        if palette_has_color(&table) {
            self.flags |= IMAGE_HAS_COLOR;
        }
        self.pix_type = PixFormat::Rgba32;
        self.rgba = rgba;
        true
    }

    /// Image_Decompress into `temp_buffer` (uses current dims/type/flags).
    pub fn decompress(&mut self, data: &[u8]) -> bool {
        let w = self.width as usize;
        let h = self.height as usize;
        let pixels = w * h;
        if pixels > 0 && data.is_empty() {
            return false;
        }
        match self.pix_type {
            PixFormat::Indexed24 => {
                let mode = if self.flags & IMAGE_HAS_ALPHA != 0 {
                    if self.flags & IMAGE_COLORINDEX != 0 {
                        LUMP_DECAL
                    } else {
                        LUMP_TRANSPARENT
                    }
                } else {
                    LUMP_NORMAL
                };
                let pal = self.palette.clone();
                self.get_palette_lmp(pal.as_deref(), mode);
                let table = match self.current_palette() {
                    Some(t) => *t,
                    None => return false,
                };
                let mut tmp_in = data.to_vec();
                let mut out = vec![0u8; pixels * 4];
                let has_luma = self.flags & IMAGE_HAS_LUMA != 0;
                if !copy8bit_rgba(&table, &mut tmp_in, &mut out, pixels, has_luma) {
                    return false;
                }
                if palette_has_color(&table) {
                    self.flags |= IMAGE_HAS_COLOR;
                }
                self.pix_type = PixFormat::Rgba32;
                self.temp_buffer = out;
                self.size = self.temp_buffer.len();
                true
            }
            PixFormat::Indexed32 => {
                if self.current_pal.is_none() {
                    // C: d_currentpal = (uint*)palette
                    match self.palette.clone() {
                        Some(pal) if pal.len() >= 1024 => {
                            for i in 0..256 {
                                self.d_8to24_table[i] = u32::from_le_bytes([
                                    pal[i * 4],
                                    pal[i * 4 + 1],
                                    pal[i * 4 + 2],
                                    pal[i * 4 + 3],
                                ]);
                            }
                            self.current_pal = Some(CurrentPal::Pal24);
                        }
                        _ => return false,
                    }
                }
                let table = match self.current_palette() {
                    Some(t) => *t,
                    None => return false,
                };
                let mut tmp_in = data.to_vec();
                let mut out = vec![0u8; pixels * 4];
                let has_luma = self.flags & IMAGE_HAS_LUMA != 0;
                if !copy8bit_rgba(&table, &mut tmp_in, &mut out, pixels, has_luma) {
                    return false;
                }
                if palette_has_color(&table) {
                    self.flags |= IMAGE_HAS_COLOR;
                }
                self.pix_type = PixFormat::Rgba32;
                self.temp_buffer = out;
                self.size = self.temp_buffer.len();
                true
            }
            fmt => {
                let pal = self.palette.clone();
                match decompress_to_rgba(data, w, h, fmt, self.flags, pal.as_deref()) {
                    Some(out) => {
                        self.temp_buffer = out;
                        self.size = self.temp_buffer.len();
                        true
                    }
                    None => false,
                }
            }
        }
    }

    /// Image_ResampleInternal into `temp_buffer`; returns `resampled`.
    pub fn resample_internal(
        &mut self,
        indata: &[u8],
        in_w: i32,
        in_h: i32,
        out_w: i32,
        out_h: i32,
        pix_type: PixFormat,
    ) -> bool {
        let quality = self.check_flag(IL_USE_LERPING);
        let (buf, resampled) = resample_internal(indata, in_w, in_h, out_w, out_h, pix_type, quality);
        if resampled {
            self.temp_buffer = buf;
        }
        resampled
    }

    /// Image_FloodInternal into `temp_buffer`; returns `resampled`.
    pub fn flood_internal(
        &mut self,
        indata: &[u8],
        in_w: i32,
        in_h: i32,
        out_w: i32,
        out_h: i32,
        pix_type: PixFormat,
    ) -> bool {
        let (buf, resampled) = flood_internal(indata, in_w, in_h, out_w, out_h, pix_type);
        if resampled {
            self.temp_buffer = buf;
        }
        resampled
    }
}

// ===========================================================================
// Image_Process — the pipeline (quantize step is a stub, see SUMMARY)
// ===========================================================================

/// Port of Image_Process. `width`/`height` are the target dims for
/// IMAGE_RESAMPLE, or the top/bottom remap colors for IMAGE_REMAP (C
/// reuses the same parameters). `state` replaces the C `image` global.
/// IMAGE_QUANTIZE is currently a no-op stub (img_quant.c is another file).
pub fn process(
    pic: &mut RgbData,
    width: i32,
    height: i32,
    gamma: f32,
    flags: u32,
    filter: Option<&ImgFilter>,
    state: &mut ImageState,
) -> bool {
    if pic.buffer.is_empty() {
        state.force_flags = 0;
        return false;
    }
    if flags == 0 && filter.is_none() {
        state.force_flags = 0;
        return false;
    }
    let mut result = true;

    if flags & IMAGE_MAKE_LUMA != 0 {
        let mut buf = pic.buffer.clone();
        let out = create_luma_internal(
            &mut buf,
            pic.width as i32,
            pic.height as i32,
            pic.pix_type,
            pic.flags,
        );
        pic.buffer = out;
        pic.size = pic.buffer.len();
        pic.flags &= !IMAGE_HAS_LUMA;
    }

    if flags & IMAGE_REMAP != 0 {
        if remap_internal(pic, width, height) {
            pic.decompress_internal();
        }
    }

    if flags & IMAGE_FORCE_RGBA != 0 {
        pic.decompress_internal();
    }
    if flags & IMAGE_LIGHTGAMMA != 0 {
        if pic.pix_type == PixFormat::Rgba32 {
            pic.light_gamma(gamma);
        }
    }
    if let Some(f) = filter {
        apply_filter(pic, f.filter, f.factor, f.bias, f.flags, f.blend_func);
    }

    // flip / rotate
    {
        let mut w = pic.width;
        let mut h = pic.height;
        let (buf, _changed) = flip_internal(&pic.buffer, &mut w, &mut h, pic.pix_type, flags);
        pic.buffer = buf;
        pic.width = w;
        pic.height = h;
        pic.size = pic.buffer.len();
    }

    let want_round = flags & (IMAGE_ROUND | IMAGE_ROUNDFILLER) != 0;
    if (flags & IMAGE_RESAMPLE != 0 && width > 0 && height > 0) || want_round {
        let (w, h) = if want_round {
            let mut w = pic.width as i32;
            let mut h = pic.height as i32;
            if flags & IMAGE_ROUNDFILLER != 0 {
                w = nearest_pow(w, false);
                h = nearest_pow(h, false);
            } else {
                state.round_dimensions(&mut w, &mut h);
            }
            (
                bound_i32(8, w, IMAGE_MAXWIDTH),
                bound_i32(8, h, IMAGE_MAXHEIGHT),
            )
        } else {
            (
                bound_i32(1, width, IMAGE_MAXWIDTH),
                bound_i32(1, height, IMAGE_MAXHEIGHT),
            )
        };

        let resampled = if flags & IMAGE_ROUNDFILLER != 0 {
            let (buf, r) = flood_internal(
                &pic.buffer,
                pic.width as i32,
                pic.height as i32,
                w,
                h,
                pic.pix_type,
            );
            if r {
                pic.buffer = buf;
            }
            r
        } else {
            state.resample_internal(
                &pic.buffer.clone(),
                pic.width as i32,
                pic.height as i32,
                w,
                h,
                pic.pix_type,
            )
        };

        if resampled {
            if flags & IMAGE_ROUNDFILLER == 0 {
                // resample result landed in state.temp_buffer
                pic.buffer = state.temp_buffer.clone();
            }
            pic.width = w as u16;
            pic.height = h as u16;
            pic.size = w as usize
                * h as usize
                * pf_bpp(pic.pix_type);
            pic.buffer.truncate(pic.size);
        } else {
            result = false;
        }
    }

    if flags & IMAGE_QUANTIZE != 0 {
        // STUB: Image_Quantize lives in img_quant.c — see SUMMARY NEEDS.
    }
    if flags & IMAGE_PALTO24 != 0 {
        pic.convert_pal_to24bit();
    }

    state.force_flags = 0;
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rgba_pixels(n: usize, px: [u8; 4]) -> Vec<u8> {
        let mut v = Vec::with_capacity(n * 4);
        for _ in 0..n {
            v.extend_from_slice(&px);
        }
        v
    }

    #[test]
    fn nearest_pow_cases() {
        assert_eq!(nearest_pow(0, false), 1);
        assert_eq!(nearest_pow(-5, false), 1);
        assert_eq!(nearest_pow(1, false), 1);
        assert_eq!(nearest_pow(3, false), 4);
        assert_eq!(nearest_pow(3, true), 2);
        assert_eq!(nearest_pow(16, false), 16);
        assert_eq!(nearest_pow(16, true), 16);
        assert_eq!(nearest_pow(17, true), 16);
        assert_eq!(round_dimensions(24, 9, false), (32, 16));
        assert_eq!(round_dimensions(24, 9, true), (16, 8));
    }

    #[test]
    fn valid_size_cases() {
        assert!(valid_size_dims(1, 1));
        assert!(valid_size_dims(IMAGE_MAXWIDTH, IMAGE_MAXHEIGHT));
        assert!(!valid_size_dims(IMAGE_MAXWIDTH + 1, 1));
        assert!(!valid_size_dims(0, 10));
        assert!(lump_valid_size_dims(1024, 1024));
        assert!(!lump_valid_size_dims(1025, 1));
    }

    #[test]
    fn palette_compare_and_tables() {
        assert_eq!(PALETTE_Q1.len(), 768);
        assert_eq!(PALETTE_HL.len(), 768);
        assert_eq!(compare_palette(None), PAL_INVALID);
        assert_eq!(compare_palette(Some(&PALETTE_Q1)), PAL_QUAKE1);
        assert_eq!(compare_palette(Some(&PALETTE_HL)), PAL_HALFLIFE);
        assert_eq!(compare_palette(Some(&[0u8; 768])), PAL_CUSTOM);

        let q1 = build_palette_q1_table();
        assert_eq!(q1[0], 0xFF000000);
        assert_eq!(q1[1], 0xFF0F0F0F); // 15,15,15,255 little-endian
        assert_eq!(q1[255], 0);
        let hl = build_palette_hl_table();
        assert_eq!(hl[255], 0);
        assert_eq!(hl[1], 0xFF0F0F0F);
    }

    #[test]
    fn set_palette_modes() {
        let mut pal = vec![0u8; 1024];
        pal[0] = 10;
        pal[1] = 20;
        pal[2] = 30;
        pal[765] = 1;
        pal[766] = 2;
        pal[767] = 3;
        let mut t = [0u32; 256];
        set_palette(&pal, LUMP_NORMAL, &mut t);
        assert_eq!(t[0], u32::from_le_bytes([10, 20, 30, 0xFF]));
        set_palette(&pal, LUMP_DECAL, &mut t);
        assert_eq!(t[7], u32::from_le_bytes([1, 2, 3, 7]));
        set_palette(&pal, LUMP_EXTENDED, &mut t);
        assert_eq!(t[0], u32::from_le_bytes([10, 20, 30, 0]));
        set_palette(&pal, LUMP_TRANSPARENT, &mut t);
        assert_eq!(t[0] & 0xFF000000, 0xFF000000);
    }

    #[test]
    fn state_palette_selection_and_lmp_fallback() {
        let mut st = ImageState::new();
        st.init(true, false);
        assert_eq!(st.load_formats.len(), 9);
        assert_eq!(st.save_formats.len(), 2);
        st.get_palette_q1();
        assert_eq!(st.current_pal, Some(CurrentPal::Q1));
        assert_eq!(st.current_palette().unwrap()[255], 0);
        // LMP with no palette and NORMAL falls back to HL
        st.get_palette_lmp(None, LUMP_NORMAL);
        assert_eq!(st.current_pal, Some(CurrentPal::Hl));
        // QFONT with no palette builds pal24 from Q1 with entry0 transparent
        st.get_palette_lmp(None, LUMP_QFONT);
        assert_eq!(st.current_pal, Some(CurrentPal::Pal24));
        assert_eq!(st.d_8to24_table[0], 0);
        // flag helpers
        assert!(st.check_flag(IL_USE_LERPING));
        st.set_force_flags(IL_KEEP_8BIT);
        assert!(st.check_flag(IL_KEEP_8BIT));
        st.force_flags = 0;
        assert!(!st.check_flag(IL_KEEP_8BIT));
        st.add_cmd_flags(IL_KEEP_8BIT);
        assert!(st.check_flag(IL_KEEP_8BIT));
    }

    #[test]
    fn hue_replace_gray_and_primaries() {
        // white is unchanged (sat = 0 -> all channels = val = 1.0)
        let mut pal = vec![255u8, 255, 255, 255, 0, 0];
        palette_hue_replace(&mut pal, 85, 0, 1);
        assert_eq!(&pal[0..3], &[255, 255, 255]);
        // hue 85 * 360/255 = 120 degrees: red -> green
        assert_eq!(&pal[3..6], &[0, 255, 0]);
    }

    #[test]
    fn convert_pal32_to_24() {
        let mut pal = Vec::new();
        for i in 0..=255u8 {
            pal.extend_from_slice(&[i, i.wrapping_add(1), i.wrapping_add(2), 99]);
        }
        let mut pic = RgbData::new(1, 1, PixFormat::Indexed32, vec![0]);
        pic.palette = Some(pal);
        assert!(pic.convert_pal_to24bit());
        assert_eq!(pic.pix_type, PixFormat::Indexed24);
        let p = pic.palette.as_ref().unwrap();
        assert_eq!(p.len(), 768);
        assert_eq!(&p[0..3], &[0, 1, 2]);
        // second call is a no-op failure (already 24-bit)
        assert!(!pic.convert_pal_to24bit());
        // no palette -> false
        let mut pic2 = RgbData::new(1, 1, PixFormat::Indexed32, vec![0]);
        assert!(!pic2.convert_pal_to24bit());
    }

    #[test]
    fn copy8bit_with_luma_and_color_flag() {
        let mut table = [0u32; 256];
        set_palette(&PALETTE_Q1, LUMP_NORMAL, &mut table);
        let mut input = vec![1u8, 255, 2];
        let mut out = vec![0u8; 12];
        assert!(copy8bit_rgba(&table, &mut input, &mut out, 3, true));
        assert_eq!(input[1], 0); // luma pixel >=224 cleared
        assert_eq!(&out[0..4], &table[1].to_le_bytes());

        // state version flags IMAGE_HAS_COLOR for the Q1 palette
        let mut st = ImageState::new();
        st.get_palette_q1();
        let mut inp = vec![1u8, 2, 3, 4];
        let mut out2 = vec![0u8; 16];
        assert!(st.copy8bit_rgba(&mut inp, &mut out2, 4));
        assert_ne!(st.flags & IMAGE_HAS_COLOR, 0);
        assert_eq!(st.pix_type, PixFormat::Rgba32);
    }

    #[test]
    fn resample8_and_nolerp() {
        let input = [10u8, 20];
        let mut out = [0u8; 4];
        assert!(resample8_nolerp(&input, 2, 1, &mut out, 4, 1));
        assert_eq!(out, [10, 10, 20, 20]);

        // 32-bit nolerp downscale 4x1 -> 2x1 picks center-ish samples
        let rgba: Vec<u8> = (0..4u8).flat_map(|i| [i * 10, 0, 0, 255]).collect();
        let mut out32 = vec![0u8; 8];
        assert!(resample32_nolerp(&rgba, 4, 1, &mut out32, 2, 1));
        // fracstep = 4*65536/2 = 131072; frac starts 65536 -> sx=1 -> value 10
        assert_eq!(out32[0], 10);
        assert_eq!(out32[4], 30);
    }

    #[test]
    fn resample_lerp_known_values() {
        // 2x1 grayscale-ish RGBA: black -> white, upscale to 4x1
        let input: Vec<u8> = vec![0, 0, 0, 255, 255, 255, 255, 255];
        let mut out = vec![0u8; 16];
        assert!(resample32_lerp(&input, 2, 1, &mut out, 4, 1));
        assert_eq!(out[0], 0);
        assert_eq!(out[4], 127); // (255*32768)>>16 = 127
        assert_eq!(out[8], 255); // last source pixel, no lerp partner
        assert_eq!(out[12], 255);

        // 24-bit lerp 2x2 -> 1x1: x=0,y=0 corner (f=0, lerp 0) = top-left
        let in24: Vec<u8> = vec![10, 20, 30, 40, 50, 60, 70, 80, 90, 100, 110, 120];
        let mut out24 = vec![0u8; 3];
        assert!(resample24_lerp(&in24, 2, 2, &mut out24, 1, 1));
        assert_eq!(out24, vec![10, 20, 30]);

        // same-size and unsupported handling via resample_internal
        let (buf, done) = resample_internal(&input, 2, 1, 2, 1, PixFormat::Rgba32, true);
        assert!(!done);
        assert_eq!(buf, input);
        let (buf, done) = resample_internal(&input, 2, 1, 4, 1, PixFormat::Rgba32, true);
        assert!(done);
        assert_eq!(buf.len(), 16);
        let (_buf, done) = resample_internal(&input, 2, 1, 4, 1, PixFormat::Dxt1, true);
        assert!(!done);

        // zero dims rejected
        let mut dummy = vec![0u8; 4];
        assert!(!resample32_lerp(&input, 0, 1, &mut dummy, 1, 1));
        assert!(!resample32_nolerp(&input, 2, 1, &mut dummy, 0, 1));
    }

    #[test]
    fn flood_fill_cases() {
        // RGBA 1x1 -> 3x2: first pixel copied, rest 0x80 (memset low byte)
        let input = [1u8, 2, 3, 4];
        let (out, done) = flood_internal(&input, 1, 1, 3, 2, PixFormat::Rgba32);
        assert!(done);
        assert_eq!(&out[0..4], &[1, 2, 3, 4]);
        assert!(out[4..].iter().all(|&b| b == 0x80));
        // Indexed fills with 0xFF
        let (out, done) = flood_internal(&[7u8], 1, 1, 2, 2, PixFormat::Indexed24);
        assert!(done);
        assert_eq!(out, vec![7, 0xFF, 0xFF, 0xFF]);
        // same dims -> not resampled
        let (_o, done) = flood_internal(&input, 1, 1, 1, 1, PixFormat::Rgba32);
        assert!(!done);
        // unsupported -> not resampled
        let (_o, done) = flood_internal(&input, 1, 1, 2, 2, PixFormat::Dxt5);
        assert!(!done);
    }

    #[test]
    fn flip_and_rotate() {
        // 3x1 grayscale values 1,2,3
        let input = vec![1u8, 2, 3];
        let (mut w, mut h) = (3u16, 1u16);
        let (out, changed) = flip_internal(&input, &mut w, &mut h, PixFormat::Indexed24, IMAGE_FLIP_X);
        assert!(changed);
        assert_eq!(out, vec![3, 2, 1]);
        assert_eq!((w, h), (3, 1));
        let (out, _) = flip_internal(&input, &mut w, &mut h, PixFormat::Indexed24, IMAGE_FLIP_X | IMAGE_FLIP_Y);
        assert_eq!(out, vec![3, 2, 1]);

        // 2x2: rows [1,2],[3,4]; flip Y -> [3,4],[1,2]
        let input2 = vec![1u8, 2, 3, 4];
        let (mut w, mut h) = (2u16, 2u16);
        let (out, _) = flip_internal(&input2, &mut w, &mut h, PixFormat::Indexed24, IMAGE_FLIP_Y);
        assert_eq!(out, vec![3, 4, 1, 2]);
        // ROT90 of [1,2;3,4] (x outer): columns -> [1,3,2,4], dims swap
        let (mut w, mut h) = (2u16, 2u16);
        let (out, _) = flip_internal(&input2, &mut w, &mut h, PixFormat::Indexed24, IMAGE_ROT_90);
        assert_eq!(out, vec![1, 3, 2, 4]);
        assert_eq!((w, h), (2, 2));
        // ROT270 = flipX|flipY|rot90 on [1,2;3,4]: sx/w-1-x, sy/h-1-y:
        // (x=0,y=0)->(1,1)=4; (0,1)->(1,0)=2; (1,0)->(0,1)=3; (1,1)->(0,0)=1
        let (mut w, mut h) = (2u16, 2u16);
        let (out, _) = flip_internal(&input2, &mut w, &mut h, PixFormat::Indexed24, IMAGE_ROT270);
        assert_eq!(out, vec![4, 2, 3, 1]);

        // no flags -> unchanged
        let (mut w, mut h) = (2u16, 2u16);
        let (out, changed) = flip_internal(&input2, &mut w, &mut h, PixFormat::Indexed24, 0);
        assert!(!changed);
        assert_eq!(out, input2);
    }

    #[test]
    fn luma_cases() {
        // indexed: keep >=224
        let mut fin = vec![0u8, 223, 224, 255];
        let out = create_luma_internal(&mut fin, 2, 2, PixFormat::Indexed24, IMAGE_HAS_LUMA);
        assert_eq!(out, vec![0, 0, 224, 255]);
        // RGB: channels <32 zeroed in place
        let mut fin = vec![10u8, 100, 31, 32, 0, 255];
        let out = create_luma_internal(&mut fin, 2, 1, PixFormat::Rgb24, IMAGE_HAS_LUMA);
        assert_eq!(out, vec![0, 100, 0, 32, 0, 255]);
        assert_eq!(fin, out);
        // without HAS_LUMA flag: unchanged
        let mut fin = vec![10u8, 100, 31];
        let out = create_luma_internal(&mut fin, 1, 1, PixFormat::Rgb24, 0);
        assert_eq!(out, vec![10, 100, 31]);
    }

    #[test]
    fn decompress_formats() {
        // RGB24 -> RGBA alpha 255
        let out = decompress_to_rgba(&[1, 2, 3, 4, 5, 6], 2, 1, PixFormat::Rgb24, 0, None).unwrap();
        assert_eq!(out, vec![1, 2, 3, 255, 4, 5, 6, 255]);
        // BGR24 swaps R/B
        let out = decompress_to_rgba(&[1, 2, 3], 1, 1, PixFormat::Bgr24, 0, None).unwrap();
        assert_eq!(out, vec![3, 2, 1, 255]);
        // BGRA swaps R/B, keeps alpha
        let out = decompress_to_rgba(&[1, 2, 3, 4], 1, 1, PixFormat::Bgra32, 0, None).unwrap();
        assert_eq!(out, vec![3, 2, 1, 4]);
        // RGBA passthrough
        let out = decompress_to_rgba(&[1, 2, 3, 4], 1, 1, PixFormat::Rgba32, 0, None).unwrap();
        assert_eq!(out, vec![1, 2, 3, 4]);
        // Indexed24 with Q1 palette: index 1 -> 15,15,15,255
        let out = decompress_to_rgba(&[1], 1, 1, PixFormat::Indexed24, 0, Some(&PALETTE_Q1)).unwrap();
        assert_eq!(out, vec![15, 15, 15, 255]);
        // DXT unsupported
        assert!(decompress_to_rgba(&[1, 2, 3, 4], 1, 1, PixFormat::Dxt1, 0, None).is_none());
        // short buffer
        assert!(decompress_to_rgba(&[1], 2, 2, PixFormat::Rgb24, 0, None).is_none());
    }

    #[test]
    fn gamma_table_and_apply() {
        let t = gamma_table(2.2);
        assert_eq!(t[0], 0);
        assert_eq!(t[255], 255);
        assert_eq!(t[128], 128); // exponent 2.2/2.2 = 1 -> identity
        let t18 = gamma_table(1.8);
        assert!(t18[128] < 128);
        // clamped: gamma below MIN behaves like MIN
        assert_eq!(gamma_table(0.5), t18);

        let mut pic = RgbData::new(2, 1, PixFormat::Rgba32, vec![0, 64, 128, 7, 255, 255, 255, 9]);
        assert!(pic.light_gamma(2.2));
        assert_eq!(pic.buffer, vec![0, 64, 128, 7, 255, 255, 255, 9]); // identity at 2.2, alpha untouched
        // non-RGBA picture: C returns it unchanged
        let mut rgb = RgbData::new(1, 1, PixFormat::Rgb24, vec![128, 128, 128]);
        assert!(!rgb.light_gamma(1.8));
        assert_eq!(rgb.buffer, vec![128, 128, 128]);
    }

    #[test]
    fn filter_blur_uniform_and_grayscale() {
        // uniform RGBA 4x4 value 90, blur factor 1/9: vout = 90 in byte scale
        // (only the grayscale branch normalizes to 0..1, as in C), src = 90/255;
        // GL_MODULATE: tmp = 90 * (90/255) * 255 = 8100, clamped to 255, alpha kept
        let mut pic = RgbData::new(4, 4, PixFormat::Rgba32, rgba_pixels(16, [90, 90, 90, 200]));
        assert!(apply_filter(&mut pic, BLUR_FILTER, 1.0 / 9.0, 0.0, 0, BlendFunc::Modulate));
        assert!(pic.buffer.chunks_exact(4).all(|p| p == [255, 255, 255, 200]));

        // grayscale + REPLACE: vout normalized avg/255, tmp=vout, *255 -> 90
        let mut pic = RgbData::new(4, 4, PixFormat::Rgba32, rgba_pixels(16, [90, 90, 90, 200]));
        assert!(apply_filter(
            &mut pic,
            BLUR_FILTER,
            1.0 / 9.0,
            0.0,
            FILTER_GRAYSCALE,
            BlendFunc::Replace
        ));
        assert!(pic.buffer.chunks_exact(4).all(|p| p == [90, 90, 90, 200]));

        // bad filter id
        let mut pic = RgbData::new(1, 1, PixFormat::Rgba32, vec![1, 2, 3, 4]);
        assert!(!apply_filter(&mut pic, 99, 1.0, 0.0, 0, BlendFunc::Modulate));
        assert_eq!(BlendFunc::from_gl(GL_ADD), BlendFunc::Add);
        assert_eq!(BlendFunc::from_gl(0xDEAD), BlendFunc::Modulate);
        assert_eq!(BlendFunc::Replace.to_gl(), GL_REPLACE);
    }

    #[test]
    fn remap_indexed() {
        let mut pal = vec![0u8; 768];
        // suit range 192..=223 red, plate range 160..=191 red
        for i in 160..=223usize {
            pal[i * 3] = 255;
        }
        let mut pic = RgbData::new(1, 1, PixFormat::Indexed24, vec![200]);
        pic.palette = Some(pal);
        assert!(remap_internal(&mut pic, 85, 85));
        let p = pic.palette.unwrap();
        assert_eq!(&p[200 * 3..200 * 3 + 3], &[0, 255, 0]);
        assert_eq!(&p[170 * 3..170 * 3 + 3], &[0, 255, 0]);
        // non-indexed rejected
        let mut pic2 = RgbData::new(1, 1, PixFormat::Rgb24, vec![0, 0, 0]);
        assert!(!remap_internal(&mut pic2, 0, 0));
    }

    #[test]
    fn add_indexed_to_pack_paths() {
        let mut st = ImageState::new();
        st.init(true, false);
        st.get_palette_q1();
        let mut input = vec![1u8, 2, 3, 4];
        assert!(st.add_indexed_image_to_pack(&mut input, 2, 2));
        assert_eq!(st.rgba.len(), 16);
        assert_eq!(st.size, 16);

        // IL_KEEP_8BIT: stays indexed, palette stashed as 32-bit
        let mut st = ImageState::new();
        st.init(true, false);
        st.get_palette_q1();
        st.add_cmd_flags(IL_KEEP_8BIT);
        let mut input = vec![5u8, 6, 7, 8];
        assert!(st.add_indexed_image_to_pack(&mut input, 2, 2));
        assert_eq!(st.rgba, vec![5, 6, 7, 8]);
        assert_eq!(st.palette.unwrap().len(), 1024);
    }

    #[test]
    fn process_flip_resample_round() {
        let mut st = ImageState::new();
        st.init(true, false);

        // no-op: no flags, no filter
        let mut pic = RgbData::new(2, 1, PixFormat::Indexed24, vec![1, 2]);
        assert!(!process(&mut pic, 0, 0, 2.2, 0, None, &mut st));

        // flip X via process
        let mut pic = RgbData::new(3, 1, PixFormat::Indexed24, vec![1, 2, 3]);
        assert!(process(&mut pic, 0, 0, 2.2, IMAGE_FLIP_X, None, &mut st));
        assert_eq!(pic.buffer, vec![3, 2, 1]);

        // resample indexed 2x1 -> 4x1 nolerp path
        let mut pic = RgbData::new(2, 1, PixFormat::Indexed24, vec![10, 20]);
        assert!(process(&mut pic, 4, 1, 2.2, IMAGE_RESAMPLE, None, &mut st));
        assert_eq!((pic.width, pic.height), (4, 1));
        assert_eq!(pic.buffer, vec![10, 10, 20, 20]);

        // round: 12x12 -> 16x16 (round up), buffer length follows
        let mut pic = RgbData::new(12, 12, PixFormat::Indexed24, vec![9u8; 144]);
        assert!(process(&mut pic, 0, 0, 2.2, IMAGE_ROUND, None, &mut st));
        assert_eq!((pic.width, pic.height), (16, 16));
        assert_eq!(pic.buffer.len(), 256);

        // roundfiller: flood to 16x16, corners keep original pixel
        let mut pic = RgbData::new(12, 12, PixFormat::Indexed24, vec![9u8; 144]);
        assert!(process(&mut pic, 0, 0, 2.2, IMAGE_ROUNDFILLER, None, &mut st));
        assert_eq!((pic.width, pic.height), (16, 16));
        assert_eq!(pic.buffer[0], 9);
        assert_eq!(pic.buffer[15], 0xFF);

        // force RGBA from RGB24
        let mut pic = RgbData::new(1, 1, PixFormat::Rgb24, vec![3, 2, 1]);
        assert!(process(&mut pic, 0, 0, 2.2, IMAGE_FORCE_RGBA, None, &mut st));
        assert_eq!(pic.buffer, vec![3, 2, 1, 255]);
        assert_eq!(pic.pix_type, PixFormat::Rgba32);
    }

    #[test]
    fn process_filter_and_gamma_flags() {
        let mut st = ImageState::new();
        st.init(true, false);
        let mut pic = RgbData::new(4, 4, PixFormat::Rgba32, rgba_pixels(16, [90, 90, 90, 200]));
        let f = ImgFilter { filter: BLUR_FILTER, factor: 1.0 / 9.0, bias: 0.0, flags: 0, blend_func: BlendFunc::Modulate };
        assert!(process(&mut pic, 0, 0, 2.2, 0, Some(&f), &mut st));
        // same C GL_MODULATE case as above: 90 * (90/255) * 255 = 8100, clamped to 255
        assert!(pic.buffer.chunks_exact(4).all(|p| p == [255, 255, 255, 200]));

        // light gamma at 2.2 is identity
        let mut pic = RgbData::new(1, 1, PixFormat::Rgba32, vec![10, 20, 30, 40]);
        assert!(process(&mut pic, 0, 0, 2.2, IMAGE_LIGHTGAMMA, None, &mut st));
        assert_eq!(pic.buffer, vec![10, 20, 30, 40]);

        // force_flags cleared by process
        st.set_force_flags(IL_KEEP_8BIT);
        let mut pic = RgbData::new(1, 1, PixFormat::Indexed24, vec![1]);
        let _ = process(&mut pic, 0, 0, 2.2, IMAGE_FLIP_X, None, &mut st);
        assert_eq!(st.force_flags, 0);
    }

    #[test]
    fn state_decompress_and_copy_parms() {
        let mut st = ImageState::new();
        st.init(true, false);
        st.width = 2;
        st.height = 1;
        st.pix_type = PixFormat::Rgb24;
        assert!(st.decompress(&[1, 2, 3, 4, 5, 6]));
        assert_eq!(st.temp_buffer, vec![1, 2, 3, 255, 4, 5, 6, 255]);
        assert_eq!(st.image_copy(4), vec![1, 2, 3, 255]);

        let mut pic = RgbData::new(2, 1, PixFormat::Rgb24, vec![1, 2, 3, 4, 5, 6]);
        pic.fog_params = [9, 8, 7, 6];
        st.copy_parms(&pic);
        assert_eq!((st.width, st.height), (2, 1));
        assert_eq!(st.fog_params, [9, 8, 7, 6]);
        st.reset();
        assert_eq!(st.width, 0);
        assert_eq!(st.pix_type, PixFormat::Unknown);

        // indexed decompress through state palette (Q1 fallback via LMP)
        let mut st = ImageState::new();
        st.width = 1;
        st.height = 1;
        st.pix_type = PixFormat::Indexed24;
        assert!(st.decompress(&[1]));
        assert_eq!(st.temp_buffer, vec![15, 15, 15, 255]);
    }

    #[test]
    fn format_tables() {
        assert_eq!(LOAD_GAME_FORMATS[0].ext, "dds");
        assert_eq!(LOAD_GAME_FORMATS[4].ext, "mdl");
        assert_eq!(LOAD_GAME_FORMATS[4].hint, ImageHint::Hl);
        assert_eq!(SAVE_GAME_FORMATS[1].ext, "bmp");
        assert!(LOAD_NULL_FORMATS[0].ext.is_empty());
        assert_eq!(pf_desc(PixFormat::Bgr24).name, "BGR 24");
        assert_eq!(pf_bpp(PixFormat::Rgba32), 4);
        assert_eq!(pf_bpp(PixFormat::Unknown), 0);
        assert_eq!(PixFormat::from_i32(6), Some(PixFormat::Bgr24));
        assert_eq!(PixFormat::from_i32(42), None);
    }
}
