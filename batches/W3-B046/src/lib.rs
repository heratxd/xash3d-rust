//! Port of `engine/common/imagelib/img_wad.c` (498 lines): the WAD lump
//! loaders `Image_LoadPAL`, `Image_LoadFNT`, `Image_LoadMDL`
//! (+ `Image_SetMDLPointer`/`g_mdltexdata`), `Image_LoadSPR`,
//! `Image_LoadLMP` and `Image_LoadMIP` (HL1/Q1 miptex extraction).
//!
//! Faithfulness notes:
//! * All multi-byte fields in the lumps are little-endian (`LittleLong` /
//!   `LittleShort` in C; the structs are read with `memcpy` on LE hosts).
//!   The `#ifdef XASH_BIG_ENDIAN` byte-swap block in `Image_LoadFNT` has no
//!   LE-visible effect and is not reproduced as code (parsing is LE here).
//! * `image.width`/`image.height` are C `word` (u16): assignments from the
//!   u32/i32 lump fields truncate, exactly as in C. Validity checks compare
//!   the truncated values.
//! * Loaders take `buffer: &mut [u8]` plus an explicit `filesize`, mirroring
//!   the C signature. `&mut` is required: C mutates the caller's buffer in
//!   place (palette entry 255 zeroing in MDL/MIP, luma clearing in
//!   `Image_Copy8bitRGBA`), and those mutations stay observable here.
//! * `MsgDev(...)` diagnostics are dropped (no logging in this crate);
//!   the boolean results and all state changes are preserved. Where C would
//!   read out of bounds (shorter slice than `filesize` claims, corrupted
//!   `pal == NULL` dereferences), Rust returns `false`/skips instead of UB;
//!   each such deviation is noted inline and in SUMMARY.md.
//! * `host.decal_loading` and `Host_IsDedicated()` become fields of
//!   [`ImageState`] (`decal_loading`, `dedicated`).
//!
//! DEDUP: the imagelib/wad types and the palette helpers below
//! (`ImageHint`, `LumpRendermode`, `PalType`, `PixFormat`, image flags,
//! `LmpHeader`/`MipHeader`, `PALETTE_Q1`/`PALETTE_HL`,
//! `Image_GetPalette*`, `Image_ComparePalette`, `Image_ValidSize`/
//! `Image_LumpValidSize`, `Image_AddIndexedImageToPack`,
//! `Image_Copy8bitRGBA`, `Image_CopyPalette32bit`) are local copies of
//! definitions from `imagelib.h`, `common/common.h`, `common/wadfile.h`
//! and `img_utils.c`, marked `DEDUP` at their definitions. They exist so
//! this batch is self-contained; the orchestrator should fold them into
//! the single imagelib owner when batches are merged.

/// DEDUP: `IMAGE_MAXWIDTH`/`IMAGE_MAXHEIGHT` from `imagelib.h`.
pub const IMAGE_MAXWIDTH: u16 = 8196;
pub const IMAGE_MAXHEIGHT: u16 = 8196;
/// DEDUP: `LUMP_MAXWIDTH`/`LUMP_MAXHEIGHT` from `imagelib.h`.
pub const LUMP_MAXWIDTH: u16 = 1024;
pub const LUMP_MAXHEIGHT: u16 = 1024;
/// DEDUP: `QCHAR_WIDTH` from `common.h`.
pub const QCHAR_WIDTH: i32 = 16;
/// DEDUP: `NUM_GLYPHS` from `qfont.h`.
pub const NUM_GLYPHS: usize = 256;
/// DEDUP: `STUDIO_NF_TRANSPARENT` from `studio.h`.
pub const STUDIO_NF_TRANSPARENT: u32 = 0x0040;

/// DEDUP: `image_hint_t` from `imagelib.h` (`image.hint`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum ImageHint {
    #[default]
    No = 0,
    Q1 = 1,
    HL = 2,
}

/// DEDUP: lump rendermode enum from `imagelib.h` (`image.d_rendermode`).
pub mod lump_rendermode {
    pub const NORMAL: i32 = 0;
    pub const TRANSPARENT: i32 = 1;
    pub const DECAL: i32 = 2;
    pub const QFONT: i32 = 3;
    pub const EXTENDED: i32 = 4;
}

/// DEDUP: palette-type enum from `imagelib.h` (`Image_ComparePalette`).
pub mod pal_type {
    pub const INVALID: i32 = -1;
    pub const CUSTOM: i32 = 0;
    pub const QUAKE1: i32 = 1;
    pub const HALFLIFE: i32 = 2;
}

/// DEDUP: `pixformat_t` values used here, from `common.h`.
pub mod pix_format {
    pub const UNKNOWN: u32 = 0;
    pub const INDEXED_24: u32 = 1;
    pub const INDEXED_32: u32 = 2;
    pub const RGBA_32: u32 = 3;
}

/// DEDUP: `rgbdata_t->flags` bits used here, from `common.h`.
pub mod image_flags {
    pub const HAS_COLOR: u32 = 1 << 2;
    pub const HAS_ALPHA: u32 = 1 << 1;
    pub const COLORINDEX: u32 = 1 << 3;
    pub const HAS_LUMA: u32 = 1 << 4;
    pub const QUAKESKY: u32 = 1 << 6;
}

/// DEDUP: `IL_KEEP_8BIT` from `common.h` (`image.cmd_flags` bit).
pub const IL_KEEP_8BIT: i32 = 1 << 1;

/// Size in bytes of C `mip_t` (`common/wadfile.h`): name[16] + 2*u32 + 4*u32.
pub const MIP_HEADER_SIZE: usize = 40;
/// Size in bytes of C `lmp_t` (`common/wadfile.h`): 2*u32.
pub const LMP_HEADER_SIZE: usize = 8;
/// Size in bytes of C `qfont_t` (`common/qfont.h`):
/// 4*i32 + 256*(2*i16) + 4 trailer bytes.
pub const QFONT_SIZE: usize = 1044;
/// Size in bytes of C `mstudiotexture_t` (`studio.h`):
/// name[64] + u32 + 3*i32.
pub const MSTUDIO_TEXTURE_SIZE: usize = 84;
/// Size in bytes of C `dspriteframe_t` (`sprite.h`): 2*i32 origin + 2*i32.
pub const DSPRITE_FRAME_SIZE: usize = 16;

// ---------------------------------------------------------------------------
// Header types (DEDUP: wadfile.h / qfont.h / studio.h / sprite.h)
// ---------------------------------------------------------------------------

/// DEDUP: `lmp_t` from `wadfile.h`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LmpHeader {
    pub width: u32,
    pub height: u32,
}

impl LmpHeader {
    pub fn parse(buffer: &[u8]) -> Option<Self> {
        if buffer.len() < LMP_HEADER_SIZE {
            return None;
        }
        Some(Self {
            width: le_u32(buffer, 0),
            height: le_u32(buffer, 4),
        })
    }
}

/// DEDUP: `mip_t` from `wadfile.h` — the HL1/Q1 miptex header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MipHeader {
    pub name: [u8; 16],
    pub width: u32,
    pub height: u32,
    pub offsets: [u32; 4],
}

impl MipHeader {
    pub fn parse(buffer: &[u8]) -> Option<Self> {
        if buffer.len() < MIP_HEADER_SIZE {
            return None;
        }
        let mut name = [0u8; 16];
        name.copy_from_slice(&buffer[0..16]);
        Some(Self {
            name,
            width: le_u32(buffer, 16),
            height: le_u32(buffer, 20),
            offsets: [
                le_u32(buffer, 24),
                le_u32(buffer, 28),
                le_u32(buffer, 32),
                le_u32(buffer, 36),
            ],
        })
    }

    /// First byte of the texture name (`mip.name[0]` in C); `0` if empty.
    pub fn name_first(&self) -> u8 {
        self.name[0]
    }

    /// `strncmp(mip.name, "sky", 3) == 0` as in C (reads the raw 3 bytes,
    /// no NUL-termination assumption).
    pub fn is_sky_name(&self) -> bool {
        &self.name[0..3] == b"sky"
    }

    /// `!Q_strnicmp(mip.name, "water", 5)` as in C.
    pub fn is_water_name(&self) -> bool {
        name_prefix_eq_ignore_case(&self.name, b"water")
    }
}

/// DEDUP: `qfont_t` from `qfont.h` (only the header fields; the pixel data
/// after offset `sizeof(qfont_t) - 4` is handled by the loader itself).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QFontHeader {
    pub width: i32,
    pub height: i32,
    pub rowcount: i32,
    pub rowheight: i32,
    /// `fontinfo[i].startoffset`, i = 0..256.
    pub startoffset: [i16; NUM_GLYPHS],
    /// `fontinfo[i].charwidth`, i = 0..256.
    pub charwidth: [i16; NUM_GLYPHS],
}

impl QFontHeader {
    pub fn parse(buffer: &[u8]) -> Option<Self> {
        if buffer.len() < QFONT_SIZE {
            return None;
        }
        let mut startoffset = [0i16; NUM_GLYPHS];
        let mut charwidth = [0i16; NUM_GLYPHS];
        for i in 0..NUM_GLYPHS {
            startoffset[i] = le_i16(buffer, 16 + i * 4);
            charwidth[i] = le_i16(buffer, 16 + i * 4 + 2);
        }
        Some(Self {
            width: le_i32(buffer, 0),
            height: le_i32(buffer, 4),
            rowcount: le_i32(buffer, 8),
            rowheight: le_i32(buffer, 12),
            startoffset,
            charwidth,
        })
    }
}

/// DEDUP: `mstudiotexture_t` from `studio.h`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MStudioTexture {
    pub name: [u8; 64],
    pub flags: u32,
    pub width: i32,
    pub height: i32,
    pub index: i32,
}

impl MStudioTexture {
    pub fn parse(buffer: &[u8]) -> Option<Self> {
        if buffer.len() < MSTUDIO_TEXTURE_SIZE {
            return None;
        }
        let mut name = [0u8; 64];
        name.copy_from_slice(&buffer[0..64]);
        Some(Self {
            name,
            flags: le_u32(buffer, 64),
            width: le_i32(buffer, 68),
            height: le_i32(buffer, 72),
            index: le_i32(buffer, 76),
        })
    }
}

/// DEDUP: `dspriteframe_t` from `sprite.h`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DSpriteFrame {
    pub origin: [i32; 2],
    pub width: i32,
    pub height: i32,
}

impl DSpriteFrame {
    pub fn parse(buffer: &[u8]) -> Option<Self> {
        if buffer.len() < DSPRITE_FRAME_SIZE {
            return None;
        }
        Some(Self {
            origin: [le_i32(buffer, 0), le_i32(buffer, 4)],
            width: le_i32(buffer, 8),
            height: le_i32(buffer, 12),
        })
    }
}

/// Total bytes of all four mip levels as computed in C:
/// `((pixels * 85) >> 6)` (1 + 1/4 + 1/16 + 1/64 = 85/64 of level 0).
/// C computes this in i32 (overflow is UB there for very large lumps);
/// here it is i64, identical for every size C handles sanely.
pub fn mip_total_bytes(pixels: usize) -> usize {
    (pixels * 85) >> 6
}

/// Per-level pixel counts derived from level-0 size, for callers that want
/// the four mip offsets' payload sizes (level sizes halve each dimension;
/// odd dimensions are the caller's problem, as in C which trusts `offsets[]`).
pub fn mip_level_sizes(width: u32, height: u32) -> [usize; 4] {
    let mut sizes = [0usize; 4];
    let (mut w, mut h) = (width, height);
    for slot in &mut sizes {
        *slot = w as usize * h as usize;
        w /= 2;
        h /= 2;
    }
    sizes
}

// ---------------------------------------------------------------------------
// DEDUP: base palettes from img_utils.c (palette_q1 / palette_hl, 768 bytes)
// ---------------------------------------------------------------------------

/// DEDUP: `palette_q1[768]` from `img_utils.c`.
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
/// DEDUP: `palette_hl[768]` from `img_utils.c` (identical to Q1 except
/// entry 244, which is `[0, 255, 0]` instead of `[127, 191, 255]`).
pub const PALETTE_HL: [u8; 768] = {
    let mut p = PALETTE_Q1;
    p[244 * 3] = 0;
    p[244 * 3 + 1] = 255;
    p[244 * 3 + 2] = 0;
    p
};

// ---------------------------------------------------------------------------
// Image state (DEDUP: imglib_t fields touched by img_wad.c / img_utils.c)
// ---------------------------------------------------------------------------

/// Which installed 32-bit palette table `image.d_currentpal` points at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PalTable {
    Q1,
    HL,
    Pal24,
}

/// Stand-in for the C global `image` (`imglib_t`) plus the palette tables
/// (`d_8toQ1table`/`d_8toHLtable`/`d_8to24table`) and `host` bits
/// (`decal_loading`, dedicated server) used by `img_wad.c`.
#[derive(Clone, Debug)]
pub struct ImageState {
    pub width: u16,
    pub height: u16,
    pub depth: u16,
    pub num_mips: u8,
    pub encode: u16,
    pub type_: u32,
    pub flags: u32,
    pub size: usize,
    pub ptr: u32,
    pub bpp: i32,
    /// `image.rgba`; empty vec models NULL.
    pub rgba: Vec<u8>,
    /// `image.d_currentpal` target tables (mutated in place, as in C).
    table_q1: [u32; 256],
    table_hl: [u32; 256],
    table_24: [u32; 256],
    q1_init: bool,
    hl_init: bool,
    current: Option<PalTable>,
    pub d_rendermode: i32,
    /// `image.palette` (1024-byte copy of the active table); `None` = NULL.
    /// Once created it is never refreshed (`Image_CopyPalette32bit` early-out).
    pub palette: Option<Vec<u8>>,
    /// `image.fogParams` (`rgba_t`).
    pub fog_params: [u8; 4],
    pub hint: ImageHint,
    pub cmd_flags: i32,
    pub force_flags: i32,
    /// `host.decal_loading`.
    pub decal_loading: bool,
    /// `Host_IsDedicated()`.
    pub dedicated: bool,
    /// `g_mdltexdata`: pixel data handed over by `Image_SetMDLPointer`.
    /// DEVIATION: copied into an owned Vec (C aliases the caller's buffer,
    /// so in-place palette edits in `Image_LoadMDL` would be visible to the
    /// caller; here they apply to the copy).
    pub mdltexdata: Option<Vec<u8>>,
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
            type_: pix_format::UNKNOWN,
            flags: 0,
            size: 0,
            ptr: 0,
            bpp: 0,
            rgba: Vec::new(),
            table_q1: [0; 256],
            table_hl: [0; 256],
            table_24: [0; 256],
            q1_init: false,
            hl_init: false,
            current: None,
            d_rendermode: lump_rendermode::NORMAL,
            palette: None,
            fog_params: [0; 4],
            hint: ImageHint::No,
            cmd_flags: 0,
            force_flags: 0,
            decal_loading: false,
            dedicated: false,
            mdltexdata: None,
        }
    }

    pub fn with_hint(hint: ImageHint) -> Self {
        Self {
            hint,
            ..Self::new()
        }
    }

    /// `image.d_currentpal[255]` view (entry 255 of the active table).
    pub fn current_pal_255(&self) -> Option<u32> {
        match self.current {
            Some(PalTable::Q1) => Some(self.table_q1[255]),
            Some(PalTable::HL) => Some(self.table_hl[255]),
            Some(PalTable::Pal24) => Some(self.table_24[255]),
            None => None,
        }
    }

    fn active_table(&self) -> Option<&[u32; 256]> {
        match self.current {
            Some(PalTable::Q1) => Some(&self.table_q1),
            Some(PalTable::HL) => Some(&self.table_hl),
            Some(PalTable::Pal24) => Some(&self.table_24),
            None => None,
        }
    }

    fn active_table_mut(&mut self) -> Option<&mut [u32; 256]> {
        match self.current {
            Some(PalTable::Q1) => Some(&mut self.table_q1),
            Some(PalTable::HL) => Some(&mut self.table_hl),
            Some(PalTable::Pal24) => Some(&mut self.table_24),
            None => None,
        }
    }

    /// `image.d_currentpal[255] &= 0xFFFFFF`.
    fn mask_current_pal_255(&mut self) {
        if let Some(t) = self.active_table_mut() {
            t[255] &= 0xFFFF_FFFFu32 & 0x00FF_FFFF;
        }
    }

    // -- DEDUP: img_utils.c helpers ----------------------------------------

    /// DEDUP: `Image_ValidSize` from `img_utils.c`.
    pub fn image_valid_size(&self) -> bool {
        !(self.width > IMAGE_MAXWIDTH
            || self.height > IMAGE_MAXHEIGHT
            || self.width == 0
            || self.height == 0)
    }

    /// DEDUP: `Image_LumpValidSize` from `img_utils.c`.
    pub fn image_lump_valid_size(&self) -> bool {
        !(self.width > LUMP_MAXWIDTH
            || self.height > LUMP_MAXHEIGHT
            || self.width == 0
            || self.height == 0)
    }

    /// DEDUP: `Image_SetPalette` from `img_utils.c` — expands a 768-byte
    /// (or 1024-byte for EXTENDED) palette into a 256-entry u32 table,
    /// using `image.d_rendermode`. Entries are stored host-endian u32 built
    /// from RGBA bytes (LE layout matches the C `*(uint*)rgba` read).
    fn set_palette(pal: &[u8], rendermode: i32, d_table: &mut [u32; 256]) {
        match rendermode {
            x if x == lump_rendermode::DECAL => {
                // needs pal[765..768]
                if pal.len() < 768 {
                    return;
                }
                for (i, entry) in d_table.iter_mut().enumerate() {
                    let rgba = [pal[765], pal[766], pal[767], i as u8];
                    *entry = u32::from_le_bytes(rgba);
                }
            }
            x if x == lump_rendermode::TRANSPARENT => {
                if pal.len() < 768 {
                    return;
                }
                for (i, entry) in d_table.iter_mut().enumerate() {
                    // C: rgba[3] = pal[i] == 255 ? pal[i] : 0xFF; — note it
                    // tests pal[i] (byte i, not pal[i*3]); both arms are 255.
                    let a = if pal[i] == 255 { pal[i] } else { 0xFF };
                    let rgba = [pal[i * 3], pal[i * 3 + 1], pal[i * 3 + 2], a];
                    *entry = u32::from_le_bytes(rgba);
                }
            }
            x if x == lump_rendermode::QFONT || x == lump_rendermode::NORMAL => {
                if pal.len() < 768 {
                    return;
                }
                for (i, entry) in d_table.iter_mut().enumerate() {
                    let rgba = [pal[i * 3], pal[i * 3 + 1], pal[i * 3 + 2], 0xFF];
                    *entry = u32::from_le_bytes(rgba);
                }
            }
            x if x == lump_rendermode::EXTENDED => {
                if pal.len() < 1024 {
                    return;
                }
                for (i, entry) in d_table.iter_mut().enumerate() {
                   memcpy4(entry, &pal[i * 4..i * 4 + 4]);
                }
            }
            _ => {}
        }
    }

    /// DEDUP: `Image_GetPaletteQ1` from `img_utils.c`.
    pub fn get_palette_q1(&mut self) {
        self.d_rendermode = lump_rendermode::NORMAL;
        if !self.q1_init {
            let pal = PALETTE_Q1;
            Self::set_palette(&pal, lump_rendermode::NORMAL, &mut self.table_q1);
            self.table_q1[255] = 0; // 255 is transparent
            self.q1_init = true;
        }
        self.current = Some(PalTable::Q1);
    }

    /// DEDUP: `Image_GetPaletteHL` from `img_utils.c`.
    pub fn get_palette_hl(&mut self) {
        self.d_rendermode = lump_rendermode::NORMAL;
        if !self.hl_init {
            let pal = PALETTE_HL;
            Self::set_palette(&pal, lump_rendermode::NORMAL, &mut self.table_hl);
            self.table_hl[255] = 0; // 255 is transparent
            self.hl_init = true;
        }
        self.current = Some(PalTable::HL);
    }

    /// DEDUP: `Image_GetPaletteLMP` from `img_utils.c`. `pal == None`
    /// models the C NULL palette pointer (force HL palette, or Q1 base
    /// palette for `LUMP_QFONT`).
    pub fn get_palette_lmp(&mut self, pal: Option<&[u8]>, rendermode: i32) {
        self.d_rendermode = rendermode;
        if let Some(p) = pal {
            Self::set_palette(p, rendermode, &mut self.table_24);
            if rendermode != lump_rendermode::DECAL {
                self.table_24[255] &= 0x00FF_FFFF;
            }
            self.current = Some(PalTable::Pal24);
        } else if rendermode == lump_rendermode::QFONT {
            // quake1 base palette and font palette have some differences
            let base = PALETTE_Q1;
            Self::set_palette(&base, lump_rendermode::QFONT, &mut self.table_24);
            self.table_24[0] = 0;
            self.current = Some(PalTable::Pal24);
        } else {
            self.get_palette_hl(); // default half-life palette
        }
    }

    /// DEDUP: `Image_CopyPalette32bit` from `img_utils.c`.
    pub fn copy_palette_32bit(&mut self) {
        if self.palette.is_some() {
            return; // already created
        }
        // C memcpy's 1024 bytes from d_currentpal unconditionally (NULL
        // would be UB); with no palette installed this is a no-op here.
        if let Some(t) = self.active_table() {
            let mut out = Vec::with_capacity(1024);
            for entry in t.iter() {
                out.extend_from_slice(&entry.to_le_bytes());
            }
            self.palette = Some(out);
        }
    }

    /// DEDUP: `Image_ComparePalette` from `img_utils.c`.
    pub fn compare_palette(pal: Option<&[u8]>) -> i32 {
        match pal {
            None => pal_type::INVALID,
            Some(p) if p.len() >= 768 && p[..768] == PALETTE_Q1[..] => pal_type::QUAKE1,
            Some(p) if p.len() >= 768 && p[..768] == PALETTE_HL[..] => pal_type::HALFLIFE,
            Some(_) => pal_type::CUSTOM,
        }
    }

    /// DEDUP: `Image_Copy8bitRGBA` from `img_utils.c`. Mutates `input`
    /// (luma clearing) and writes RGBA into `out` (`out.len()` must be
    /// `pixels * 4`). Sets `type_ = PF_RGBA_32` on success.
    pub fn copy_8bit_rgba(&mut self, input: &mut [u8], out: &mut [u8], pixels: usize) -> bool {
        if self.current.is_none() {
            return false;
        }
        if input.len() < pixels || out.len() < pixels * 4 {
            return false; // C would read/write out of bounds
        }
        // this is a base image with luma - clear luma pixels
        if self.flags & image_flags::HAS_LUMA != 0 {
            for byte in input[..pixels].iter_mut() {
                *byte = if *byte < 224 { *byte } else { 0 };
            }
        }
        // check for color (copy table: `self.flags` assignment below must
        // not clash with a borrow of `self` through `active_table`)
        let table = *self.active_table().unwrap();
        for entry in table.iter() {
            let col = entry.to_le_bytes();
            if col[0] != col[1] || col[1] != col[2] {
                self.flags |= image_flags::HAS_COLOR;
                break;
            }
        }
        for (i, px) in input[..pixels].iter().enumerate() {
            out[i * 4..i * 4 + 4].copy_from_slice(&table[*px as usize].to_le_bytes());
        }
        self.type_ = pix_format::RGBA_32; // update image type
        true
    }

    /// DEDUP: `Image_AddIndexedImageToPack` from `img_utils.c`.
    /// NOTE: must call a GetPalette* before use (when expanding to RGBA).
    pub fn add_indexed_image_to_pack(&mut self, input: &mut [u8], width: u16, height: u16) -> bool {
        let mipsize = width as usize * height as usize;
        let mut expand_to_rgba = true;

        if self.cmd_flags & IL_KEEP_8BIT != 0 {
            expand_to_rgba = false;
        } else if !self.dedicated
            && (self.flags & (image_flags::HAS_LUMA | image_flags::QUAKESKY)) != 0
        {
            expand_to_rgba = false;
        }

        self.size = mipsize;

        if expand_to_rgba {
            self.size *= 4;
        } else {
            self.copy_palette_32bit();
        }

        if input.len() < mipsize {
            return false; // C copies mipsize bytes unconditionally (OOB here)
        }

        // reallocate image buffer
        self.rgba = vec![0u8; self.size];
        if !expand_to_rgba {
            self.rgba.copy_from_slice(&input[..mipsize]);
        } else {
            // take the buffer out so &mut self and &mut input don't clash
            let mut out = std::mem::take(&mut self.rgba);
            let ok = self.copy_8bit_rgba(input, &mut out, mipsize);
            self.rgba = out;
            if !ok {
                return false; // probably pallette not installed
            }
        }
        true
    }

    // -- img_wad.c: the ported loaders -------------------------------------

    /// `Image_LoadPAL` from `img_wad.c`.
    pub fn image_load_pal(&mut self, name: &str, buffer: &mut [u8], filesize: usize) -> bool {
        let mut rendermode = lump_rendermode::NORMAL;

        if filesize != 768 {
            return false;
        }

        // `pal == None` models C's `buffer = NULL` ("force HL palette").
        let mut force_hl_palette = false;
        if name.as_bytes().first() == Some(&b'#') {
            // using palette name as rendermode
            if contains_ci(name, "normal") {
                rendermode = lump_rendermode::NORMAL;
            } else if contains_ci(name, "transparent") {
                rendermode = lump_rendermode::TRANSPARENT;
            } else if contains_ci(name, "decal") {
                rendermode = lump_rendermode::DECAL;
            } else if contains_ci(name, "qfont") {
                rendermode = lump_rendermode::QFONT;
            } else if contains_ci(name, "valve") {
                force_hl_palette = true; // force to get HL palette
            }
        }

        // NOTE: image.d_currentpal not cleared with Image_Reset()
        // and stay valid any time before new call of Image_SetPalette
        if force_hl_palette {
            self.get_palette_lmp(None, rendermode);
        } else {
            // C passes `buffer` unchecked; a short slice keeps the old
            // table contents instead of reading past the end.
            let pal: &[u8] = if buffer.len() >= 768 { &buffer[..768] } else { buffer };
            self.get_palette_lmp(Some(pal), rendermode);
        }
        self.copy_palette_32bit();

        self.rgba = Vec::new(); // only palette, not real image
        self.size = 1024; // expanded palette
        self.width = 0;
        self.height = 0;

        true
    }

    /// `Image_LoadFNT` from `img_wad.c`.
    pub fn image_load_fnt(&mut self, name: &str, buffer: &mut [u8], filesize: usize) -> bool {
        if self.hint == ImageHint::Q1 {
            return false; // Quake1 doesn't have qfonts
        }

        if filesize < QFONT_SIZE {
            return false;
        }
        let Some(font) = QFontHeader::parse(buffer) else {
            return false; // C memcpy's sizeof(qfont_t) unchecked
        };
        let _ = name;

        // last sixty four bytes - what the hell ????
        // C computes in i32; wrapping keeps the comparison identical even
        // for absurd header values.
        let size = (QFONT_SIZE as i32 - 4)
            .wrapping_add(
                font.height
                    .wrapping_mul(font.width)
                    .wrapping_mul(QCHAR_WIDTH),
            )
            .wrapping_add(2 + 768 + 64);

        if size as i64 != filesize as i64 {
            // oldstyle font: "conchars" or "creditsfont"
            self.width = 256; // hardcoded
            self.height = font.height as u16;
        } else {
            // Half-Life 1.1.0.0 font style (qfont_t)
            self.width = font.width.wrapping_mul(QCHAR_WIDTH) as u16;
            self.height = font.height as u16;
        }

        if !self.image_lump_valid_size() {
            return false;
        }

        let fin_off = QFONT_SIZE - 4;
        let pal_off = fin_off + self.width as usize * self.height as usize;
        // numcolors = LittleShort(*(short *)pal); pal += sizeof(short)
        if pal_off + 2 > buffer.len() {
            return false; // C reads unchecked
        }
        let numcolors = le_i16(buffer, pal_off);
        let pal_data_off = pal_off + 2;

        if numcolors == 768 || numcolors == 256 {
            // g-cont. make sure that is didn't hit anything
            if pal_data_off + 768 > buffer.len() {
                return false; // C passes the pointer to SetPalette unchecked
            }
            let pal_slice: &[u8] = &buffer[pal_data_off..pal_data_off + 768];
            // copy out: get_palette_lmp needs &mut self while pal borrows buffer
            let mut pal = [0u8; 768];
            pal.copy_from_slice(pal_slice);
            self.get_palette_lmp(Some(&pal), lump_rendermode::QFONT);
            self.flags |= image_flags::HAS_ALPHA; // fonts always have transparency
        } else {
            return false;
        }

        self.type_ = pix_format::INDEXED_32; // 32-bit palette

        if fin_off > buffer.len() {
            return false;
        }
        let (width, height) = (self.width, self.height);
        self.add_indexed_image_to_pack(&mut buffer[fin_off..], width, height)
    }

    /// `Image_SetMDLPointer` from `img_wad.c`: stashes the texture pixel
    /// data consumed by the next [`Self::image_load_mdl`] call.
    /// DEVIATION: copies `p` (C aliases it; see field docs).
    pub fn image_set_mdl_pointer(&mut self, p: &[u8]) {
        self.mdltexdata = Some(p.to_vec());
    }

    /// `Image_LoadMDL` from `img_wad.c`.
    pub fn image_load_mdl(&mut self, name: &str, buffer: &mut [u8], filesize: usize) -> bool {
        let _ = name;
        // C casts `buffer` to mstudiotexture_t* and reads flags/width/height
        // without a length check.
        let Some(pin) = MStudioTexture::parse(buffer) else {
            return false;
        };
        let flags = pin.flags;

        self.width = pin.width as u16;
        self.height = pin.height as u16;
        let pixels = self.width as usize * self.height as usize;

        let mut fin = self.mdltexdata.take(); // g_mdltexdata = NULL after take
        // ASSERT(fin) in C; a missing pointer is a clean false here.
        let Some(fin_buf) = fin.as_mut() else {
            return false;
        };

        if !self.image_valid_size() {
            return false;
        }

        if self.hint == ImageHint::HL {
            if filesize < MSTUDIO_TEXTURE_SIZE + pixels + 768 {
                return false;
            }
            if fin_buf.len() < pixels + 768 {
                return false; // C trusts the stashed pointer's allocation
            }

            if flags & STUDIO_NF_TRANSPARENT != 0 {
                // make transparent color is black, blue color looks ugly
                let pal = &mut fin_buf[pixels..pixels + 768];
                pal[255 * 3] = 0;
                pal[255 * 3 + 1] = 0;
                pal[255 * 3 + 2] = 0;

                let pal_copy: Vec<u8> = fin_buf[pixels..pixels + 768].to_vec();
                self.get_palette_lmp(Some(&pal_copy), lump_rendermode::TRANSPARENT);
                self.flags |= image_flags::HAS_ALPHA;
            } else {
                let pal_copy: Vec<u8> = fin_buf[pixels..pixels + 768].to_vec();
                self.get_palette_lmp(Some(&pal_copy), lump_rendermode::NORMAL);
            }
        } else {
            // unknown or unsupported mode rejected
            return false;
        }

        self.type_ = pix_format::INDEXED_32; // 32-bit palete

        let (width, height) = (self.width, self.height);
        self.add_indexed_image_to_pack(fin_buf, width, height)
    }

    /// `Image_LoadSPR` from `img_wad.c`.
    pub fn image_load_spr(&mut self, name: &str, buffer: &mut [u8], filesize: usize) -> bool {
        let _ = name;
        if self.hint == ImageHint::HL {
            if self.current.is_none() {
                return false; // palette not installed
            }
        } else if self.hint == ImageHint::Q1 {
            self.get_palette_q1();
        } else {
            return false; // unknown mode rejected
        }

        // C memcpy's sizeof(dspriteframe_t) without a filesize check.
        let Some(pin) = DSpriteFrame::parse(buffer) else {
            return false;
        };
        self.width = pin.width as u32 as u16; // LittleLong -> word truncation
        self.height = pin.height as u32 as u16;

        if filesize < self.width as usize * self.height as usize {
            return false;
        }

        // sorry, can't validate palette rendermode
        if !self.image_lump_valid_size() {
            return false;
        }
        self.type_ = pix_format::INDEXED_32; // 32-bit palete

        // detect alpha-channel by palette type
        match self.d_rendermode {
            x if x == lump_rendermode::DECAL || x == lump_rendermode::TRANSPARENT => {
                self.flags |= image_flags::HAS_ALPHA;
            }
            _ => {}
        }

        // make transparent color is black, blue color looks ugly
        if self.d_rendermode == lump_rendermode::TRANSPARENT {
            if let Some(t) = self.active_table_mut() {
                t[255] = 0;
            }
        }

        if DSPRITE_FRAME_SIZE > buffer.len() {
            return false;
        }
        let (width, height) = (self.width, self.height);
        self.add_indexed_image_to_pack(&mut buffer[DSPRITE_FRAME_SIZE..], width, height)
    }

    /// `Image_LoadLMP` from `img_wad.c`.
    pub fn image_load_lmp(&mut self, name: &str, buffer: &mut [u8], filesize: usize) -> bool {
        let mut filesize = filesize;
        if filesize < LMP_HEADER_SIZE {
            return false;
        }

        // greatest hack from valve software (particle palette)
        if contains_ci(name, "palette.lmp") {
            return self.image_load_pal(name, buffer, filesize);
        }

        let mut rendermode;
        // offset of the pixel data ("fin" in C)
        let fin_off;
        // greatest hack from id software
        if self.hint != ImageHint::HL && contains_ci(name, "conchars") {
            self.width = 128;
            self.height = 128;
            self.flags |= image_flags::HAS_ALPHA;
            rendermode = lump_rendermode::QFONT;
            filesize += LMP_HEADER_SIZE;
            fin_off = 0;
        } else {
            // C memcpy's lmp_t without checking buffer length beyond filesize
            let Some(lmp) = LmpHeader::parse(buffer) else {
                return false;
            };
            self.width = lmp.width as u16;
            self.height = lmp.height as u16;
            rendermode = lump_rendermode::NORMAL;
            fin_off = LMP_HEADER_SIZE;
        }
        let _ = &mut rendermode;

        let pixels = self.width as usize * self.height as usize;

        if filesize < LMP_HEADER_SIZE + pixels {
            return false;
        }

        if !self.image_valid_size() {
            return false;
        }

        // palette offset (after the colorsize short), None models C NULL
        let pal_off: Option<usize>;
        if self.hint != ImageHint::Q1 && filesize > LMP_HEADER_SIZE + pixels {
            let pal_at = fin_off + pixels;
            // numcolors = LittleShort(*(short *)pal)
            if pal_at + 2 > buffer.len() {
                return false; // C reads unchecked
            }
            let numcolors = le_i16(buffer, pal_at);
            if numcolors != 256 {
                pal_off = None; // corrupted lump ?
            } else {
                pal_off = Some(pal_at + 2); // skip colorsize
            }
        } else if self.hint != ImageHint::HL {
            pal_off = None;
        } else {
            return false; // unknown mode rejected
        }

        if fin_off >= buffer.len() {
            return false; // C reads fin[0] unchecked
        }
        if buffer[fin_off] == 255 {
            self.flags |= image_flags::HAS_ALPHA;
        }

        // Extract the palette bytes first: get_palette_lmp needs &mut self.
        let pal_bytes: Option<Vec<u8>> = pal_off.map(|off| {
            let end = (off + 768).min(buffer.len());
            buffer[off..end].to_vec()
        });
        self.get_palette_lmp(pal_bytes.as_deref(), rendermode);
        self.type_ = pix_format::INDEXED_32; // 32-bit palete

        let (width, height) = (self.width, self.height);
        self.add_indexed_image_to_pack(&mut buffer[fin_off..], width, height)
    }

    /// `Image_LoadMIP` from `img_wad.c` — HL1/Q1 miptex extraction.
    pub fn image_load_mip(&mut self, name: &str, buffer: &mut [u8], filesize: usize) -> bool {
        if filesize < MIP_HEADER_SIZE {
            return false;
        }

        // C memcpy's mip_t without a buffer-length check.
        let Some(mip) = MipHeader::parse(buffer) else {
            return false;
        };
        self.width = mip.width as u16;
        self.height = mip.height as u16;

        if !self.image_valid_size() {
            return false;
        }

        // Q_memcpy(ofs, mip.offsets, sizeof(ofs)) — LittleLong each
        let ofs: [i32; 4] = [
            mip.offsets[0] as i32,
            mip.offsets[1] as i32,
            mip.offsets[2] as i32,
            mip.offsets[3] as i32,
        ];

        let pixels = self.width as usize * self.height as usize;
        let mip_bytes = mip_total_bytes(pixels);

        let mut hl_texture = false;
        let mut fin_off: usize = 0;
        // Offset of palette bytes (after the colorsize short); None = C NULL.
        let mut pal_off: Option<usize> = None;
        let mut rendermode = lump_rendermode::NORMAL;

        if self.hint != ImageHint::Q1
            && filesize >= MIP_HEADER_SIZE + mip_bytes + 2 + 768
        {
            // half-life 1.0.0.1 mip version with palette
            if ofs[0] < 0 {
                return false; // C forming buffer + ofs[0] with negative ofs is UB
            }
            fin_off = ofs[0] as usize;
            let pal_at = fin_off + mip_bytes;
            if pal_at + 2 > buffer.len() {
                return false; // C reads the colorsize short unchecked
            }
            let numcolors = le_i16(buffer, pal_at);
            if numcolors != 256 {
                pal_off = None; // corrupted mip ?
            } else {
                pal_off = Some(pal_at + 2); // skip colorsize
            }

            hl_texture = true;

            // setup rendermode
            if name.as_bytes().contains(&b'{') {
                if !self.decal_loading {
                    rendermode = lump_rendermode::TRANSPARENT;

                    // make transparent color is black, blue color looks ugly
                    // C dereferences pal unconditionally (crash if NULL);
                    // skipped here when the palette is absent/short.
                    if let Some(po) = pal_off {
                        if po + 768 <= buffer.len() {
                            buffer[po + 255 * 3] = 0;
                            buffer[po + 255 * 3 + 1] = 0;
                            buffer[po + 255 * 3 + 2] = 0;
                        }
                    }
                } else {
                    // clear blue color for 'transparent' decals
                    if let Some(po) = pal_off {
                        if po + 768 <= buffer.len()
                            && buffer[po + 255 * 3] == 0
                            && buffer[po + 255 * 3 + 1] == 0
                            && buffer[po + 255 * 3 + 2] == 255
                        {
                            buffer[po + 255 * 3] = 0;
                            buffer[po + 255 * 3 + 1] = 0;
                            buffer[po + 255 * 3 + 2] = 0;
                        }
                    }

                    // apply decal palette immediately
                    self.flags |= image_flags::COLORINDEX;
                    rendermode = lump_rendermode::DECAL;
                }

                self.flags |= image_flags::HAS_ALPHA;
            } else {
                // NOTE: we can have luma-pixels if quake1 texture
                // converted into the hl texture but palette leave unchanged
                // this is a good reason for using fullbright pixels
                let pal_slice = pal_off.and_then(|po| {
                    if po + 768 <= buffer.len() {
                        Some(&buffer[po..po + 768])
                    } else {
                        None
                    }
                });
                let pal_type = Self::compare_palette(pal_slice);

                // check for luma pixels (but ignore liquid textures, this a Xash3D limitation)
                if mip.name_first() != b'!' && pal_type == pal_type::QUAKE1 {
                    if fin_off + pixels > buffer.len() {
                        return false; // C scans fin[0..pixels] unchecked
                    }
                    for i in 0..pixels {
                        if buffer[fin_off + i] > 224 {
                            self.flags |= image_flags::HAS_LUMA;
                            break;
                        }
                    }
                }

                rendermode = lump_rendermode::NORMAL;
            }

            let pal_bytes: Option<Vec<u8>> = pal_off.and_then(|po| {
                if po + 768 <= buffer.len() {
                    Some(buffer[po..po + 768].to_vec())
                } else {
                    None
                }
            });
            self.get_palette_lmp(pal_bytes.as_deref(), rendermode);
            self.mask_current_pal_255();
            // `image.d_currentpal[255] &= 0xFFFFFF` — note: when pal was
            // NULL and rendermode is not QFONT, GetPaletteLMP fell back to
            // the HL table; the mask still applies to it, as in C. For the
            // DECAL branch GetPaletteLMP does not mask, this line does.
            // (mask already applied above via mask_current_pal_255)
        } else if self.hint != ImageHint::HL
            && filesize >= MIP_HEADER_SIZE + mip_bytes
        {
            // quake1 1.01 mip version without palette
            if ofs[0] < 0 {
                return false;
            }
            fin_off = ofs[0] as usize;
            pal_off = None; // clear palette
            rendermode = lump_rendermode::NORMAL;

            hl_texture = false;

            // check for luma pixels
            if fin_off + pixels > buffer.len() {
                return false; // C scans fin[0..pixels] unchecked
            }
            for i in 0..pixels {
                if buffer[fin_off + i] > 224 {
                    // don't apply luma to water surfaces because
                    // we use glpoly->next for store luma chain each frame
                    // and can't modify glpoly_t because many-many HL mods
                    // expected unmodified glpoly_t and can crashes on changed struct
                    // water surfaces uses glpoly->next as pointer to subdivided surfaces (as q1)
                    if mip.name_first() != b'*' && mip.name_first() != b'!' {
                        self.flags |= image_flags::HAS_LUMA;
                    }
                    break;
                }
            }

            self.get_palette_q1();
        } else {
            // unknown or unsupported mode rejected
            return false;
        }
        let _ = rendermode;

        // check for quake-sky texture
        if mip.is_sky_name() && self.width as u32 == self.height as u32 * 2 {
            self.flags |= image_flags::QUAKESKY;
        }

        // check for half-life water texture
        if hl_texture
            && (mip.name_first() == b'!' || mip.is_water_name())
        {
            // grab the fog color / density — pal must be present; C would
            // dereference NULL for corrupted mips, we skip instead.
            if let Some(po) = pal_off {
                if po + 768 <= buffer.len() {
                    self.fog_params[0] = buffer[po + 3 * 3];
                    self.fog_params[1] = buffer[po + 3 * 3 + 1];
                    self.fog_params[2] = buffer[po + 3 * 3 + 2];
                    self.fog_params[3] = buffer[po + 4 * 3];
                }
            }
        } else if hl_texture && self.decal_loading {
            // grab the decal color
            if let Some(po) = pal_off {
                if po + 768 <= buffer.len() {
                    self.fog_params[0] = buffer[po + 255 * 3];
                    self.fog_params[1] = buffer[po + 255 * 3 + 1];
                    self.fog_params[2] = buffer[po + 255 * 3 + 2];
                    // calc the decal reflectivity: VectorAvg (integer /3)
                    self.fog_params[3] = ((self.fog_params[0] as u16
                        + self.fog_params[1] as u16
                        + self.fog_params[2] as u16)
                        / 3) as u8;
                }
            }
        }

        self.type_ = pix_format::INDEXED_32; // 32-bit palete

        if fin_off > buffer.len() {
            return false; // C passes buffer + ofs[0] unchecked
        }
        let (width, height) = (self.width, self.height);
        self.add_indexed_image_to_pack(&mut buffer[fin_off..], width, height)
    }
}

// ---------------------------------------------------------------------------
// Small helpers (mirroring the C string/mem functions used by img_wad.c)
// ---------------------------------------------------------------------------

fn le_u32(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

fn le_i32(b: &[u8], off: usize) -> i32 {
    le_u32(b, off) as i32
}

fn le_i16(b: &[u8], off: usize) -> i16 {
    i16::from_le_bytes([b[off], b[off + 1]])
}

fn memcpy4(entry: &mut u32, src: &[u8]) {
    *entry = u32::from_le_bytes([src[0], src[1], src[2], src[3]]);
}

/// `Q_stristr`: case-insensitive substring search (ASCII case folding,
/// matching C's `tolower`-based compare for the ASCII bytes used here).
fn contains_ci(haystack: &str, needle: &str) -> bool {
    let h = haystack.as_bytes();
    let n = needle.as_bytes();
    if n.is_empty() {
        return true;
    }
    if n.len() > h.len() {
        return false;
    }
    h.windows(n.len())
        .any(|w| w.eq_ignore_ascii_case(n))
}

fn name_prefix_eq_ignore_case(name: &[u8; 16], prefix: &[u8]) -> bool {
    name.len() >= prefix.len() && name[..prefix.len()].eq_ignore_ascii_case(prefix)
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn put_u32(buf: &mut [u8], off: usize, v: u32) {
        buf[off..off + 4].copy_from_slice(&v.to_le_bytes());
    }

    fn put_i32(buf: &mut [u8], off: usize, v: i32) {
        put_u32(buf, off, v as u32);
    }

    fn put_i16(buf: &mut [u8], off: usize, v: i16) {
        buf[off..off + 2].copy_from_slice(&v.to_le_bytes());
    }

    fn put_mip_name(buf: &mut [u8], name: &[u8]) {
        buf[..name.len()].copy_from_slice(name);
    }

    /// Build a HL miptex blob: header(40) + pixels at 40, palette trailer
    /// (colorsize short + 768 bytes) right after the 85/64 total.
    fn make_hl_mip(mip_name: &[u8], w: u32, h: u32, pixels: &[u8], pal: &[u8; 768]) -> Vec<u8> {
        let mip_bytes = mip_total_bytes(w as usize * h as usize);
        let total = MIP_HEADER_SIZE + mip_bytes + 2 + 768;
        let mut buf = vec![0u8; total];
        put_mip_name(&mut buf, mip_name);
        put_u32(&mut buf, 16, w);
        put_u32(&mut buf, 20, h);
        put_u32(&mut buf, 24, MIP_HEADER_SIZE as u32); // offsets[0]
        buf[MIP_HEADER_SIZE..MIP_HEADER_SIZE + pixels.len()].copy_from_slice(pixels);
        crate::tests::put_i16(&mut buf, MIP_HEADER_SIZE + mip_bytes, 256);
        buf[MIP_HEADER_SIZE + mip_bytes + 2..].copy_from_slice(pal);
        buf
    }

    #[test]
    fn palettes_are_768_and_differ_only_at_transparent_blue() {
        assert_eq!(PALETTE_Q1.len(), 768);
        assert_eq!(PALETTE_HL.len(), 768);
        // first differing byte is in entry 244 (index 244*3)
        assert_eq!(&PALETTE_Q1[244 * 3..244 * 3 + 3], &[127, 191, 255]);
        assert_eq!(&PALETTE_HL[244 * 3..244 * 3 + 3], &[0, 255, 0]);
        assert_eq!(
            ImageState::compare_palette(Some(&PALETTE_Q1)),
            pal_type::QUAKE1
        );
        assert_eq!(
            ImageState::compare_palette(Some(&PALETTE_HL)),
            pal_type::HALFLIFE
        );
        assert_eq!(ImageState::compare_palette(None), pal_type::INVALID);
        let mut custom = PALETTE_Q1;
        custom[0] = 42;
        assert_eq!(
            ImageState::compare_palette(Some(&custom)),
            pal_type::CUSTOM
        );
    }

    #[test]
    fn header_parsers() {
        let mut m = [0u8; 40];
        put_mip_name(&mut m, b"sky1");
        put_u32(&mut m, 16, 128);
        put_u32(&mut m, 20, 64);
        put_u32(&mut m, 24, 40);
        let mip = MipHeader::parse(&m).unwrap();
        assert_eq!(mip.width, 128);
        assert_eq!(mip.height, 64);
        assert_eq!(mip.offsets[0], 40);
        assert!(mip.is_sky_name());
        assert!(!mip.is_water_name());
        assert!(MipHeader::parse(&m[..39]).is_none());

        let mut w = [0u8; 40];
        put_mip_name(&mut w, b"WATER2");
        assert!(MipHeader::parse(&w).unwrap().is_water_name());

        assert_eq!(mip_level_sizes(64, 64), [4096, 1024, 256, 64]);
        assert_eq!(mip_total_bytes(16), 21); // 16*85>>6
    }

    #[test]
    fn load_pal_normal_and_valve() {
        let mut st = ImageState::new();
        let mut buf = [0u8; 768];
        buf[0..3].copy_from_slice(&[1, 2, 3]); // entry 0
        buf[765..768].copy_from_slice(&[9, 8, 7]); // entry 255
        assert!(st.image_load_pal("#normal", &mut buf, 768));
        assert_eq!(st.width, 0);
        assert_eq!(st.height, 0);
        assert_eq!(st.size, 1024);
        assert!(st.rgba.is_empty());
        let pal = st.palette.as_ref().unwrap();
        assert_eq!(pal.len(), 1024);
        assert_eq!(&pal[0..4], &[1, 2, 3, 255]);
        // NORMAL: entry 255 alpha masked by &= 0xFFFFFF in GetPaletteLMP
        assert_eq!(&pal[255 * 4..255 * 4 + 3], &[9, 8, 7]);

        // invalid size
        let mut st2 = ImageState::new();
        assert!(!st2.image_load_pal("#normal", &mut buf, 767));

        // "#valve" forces the HL base palette (buffer ignored); a second
        // load still keeps the first copied palette (CopyPalette32bit
        // early-out), which is the C behaviour.
        let mut st3 = ImageState::new();
        assert!(st3.image_load_pal("#valvewhatever", &mut buf, 768));
        assert_eq!(st3.current_pal_255(), Some(0)); // HL table[255] = 0
    }

    #[test]
    fn load_mip_hl_normal_palette() {
        let mut pal = [0u8; 768];
        pal[3..6].copy_from_slice(&[10, 20, 30]); // entry 1 == first pixel index
        let mut buf = make_hl_mip(b"+tex", 4, 4, &[1, 2, 3, 4, 5, 6, 7, 8], &pal);
        let filesize = buf.len();
        let mut st = ImageState::with_hint(ImageHint::HL);
        assert!(st.image_load_mip("+tex", &mut buf, filesize));
        assert_eq!(st.width, 4);
        assert_eq!(st.height, 4);
        assert_eq!(st.d_rendermode, lump_rendermode::NORMAL);
        // expanded to RGBA by AddIndexedImageToPack
        assert_eq!(st.type_, pix_format::RGBA_32);
        assert_eq!(&st.rgba[0..4], &[10, 20, 30, 255]);
        assert_eq!(st.rgba.len(), 4 * 4 * 4);
    }

    #[test]
    fn load_mip_hl_transparent_brace_name_zeroes_blue() {
        let mut pal = [0u8; 768];
        pal[0..3].copy_from_slice(&[10, 20, 30]);
        pal[765..768].copy_from_slice(&[0, 0, 255]); // classic transparent blue
        let mut buf = make_hl_mip(b"{decal", 2, 2, &[255, 0, 0, 0], &pal);
        let pal_off = MIP_HEADER_SIZE + mip_total_bytes(4) + 2;
        let filesize = buf.len();
        let mut st = ImageState::with_hint(ImageHint::HL);
        assert!(st.image_load_mip("{decal", &mut buf, filesize));
        assert_ne!(st.flags & image_flags::HAS_ALPHA, 0);
        assert_eq!(st.d_rendermode, lump_rendermode::TRANSPARENT);
        // buffer palette entry 255 zeroed in place (byte-exact C mutation)
        assert_eq!(&buf[pal_off + 765..pal_off + 768], &[0, 0, 0]);
        // pixel 255 -> transparent entry: rgb 0, alpha masked to 0
        assert_eq!(&st.rgba[0..4], &[0, 0, 0, 0]);
    }

    #[test]
    fn load_mip_hl_decal_loading_and_water_fog() {
        // decal loading: '{' name + blue entry -> cleared, COLORINDEX flag,
        // fogParams = decal color + VectorAvg reflectivity
        let mut pal = [0u8; 768];
        pal[765..768].copy_from_slice(&[30, 60, 90]);
        let mut buf = make_hl_mip(b"{d", 2, 2, &[0, 0, 0, 0], &pal);
        let filesize = buf.len();
        let mut st = ImageState::with_hint(ImageHint::HL);
        st.decal_loading = true;
        assert!(st.image_load_mip("{d", &mut buf, filesize));
        assert_ne!(st.flags & image_flags::COLORINDEX, 0);
        assert_eq!(st.d_rendermode, lump_rendermode::DECAL);
        assert_eq!(st.fog_params, [30, 60, 90, 60]); // (30+60+90)/3

        // water fog: '!' prefix takes fog color from palette entries 3,4
        let mut pal2 = [0u8; 768];
        pal2[9..12].copy_from_slice(&[1, 2, 3]);
        pal2[12] = 77;
        let mut buf2 = make_hl_mip(b"!water", 2, 2, &[0, 0, 0, 0], &pal2);
        let fs2 = buf2.len();
        let mut st2 = ImageState::with_hint(ImageHint::HL);
        assert!(st2.image_load_mip("!water", &mut buf2, fs2));
        assert_eq!(st2.fog_params, [1, 2, 3, 77]);

        // "water" name prefix also triggers the fog grab
        let mut buf3 = make_hl_mip(b"water1", 2, 2, &[0, 0, 0, 0], &pal2);
        let fs3 = buf3.len();
        let mut st3 = ImageState::with_hint(ImageHint::HL);
        assert!(st3.image_load_mip("water1", &mut buf3, fs3));
        assert_eq!(st3.fog_params, [1, 2, 3, 77]);
    }

    #[test]
    fn load_mip_hl_luma_and_sky() {
        // QUAKE1 palette + pixel > 224 + non-'!' name -> HAS_LUMA
        let mut buf = make_hl_mip(b"tex", 4, 2, &[230, 0, 0, 0, 0, 0, 0, 0], &PALETTE_Q1);
        let fs = buf.len();
        let mut st = ImageState::with_hint(ImageHint::HL);
        assert!(st.image_load_mip("tex", &mut buf, fs));
        assert_ne!(st.flags & image_flags::HAS_LUMA, 0);
        // luma forces the no-expand path: raw indexed pixels + copied palette
        assert_eq!(st.type_, pix_format::INDEXED_32);
        assert!(st.palette.is_some());

        // sky: name "sky*" and width == 2*height -> QUAKESKY (also no-expand)
        let mut buf2 = make_hl_mip(b"sky1", 4, 2, &[0; 8], &{
            let mut p = [0u8; 768];
            p
        });
        let fs2 = buf2.len();
        let mut st2 = ImageState::with_hint(ImageHint::HL);
        assert!(st2.image_load_mip("sky1", &mut buf2, fs2));
        assert_ne!(st2.flags & image_flags::QUAKESKY, 0);
        assert_eq!(st2.type_, pix_format::INDEXED_32);
    }

    #[test]
    fn load_mip_q1_no_palette_and_luma_rules() {
        let make_q1 = |mip_name: &[u8], pixels: &[u8]| -> Vec<u8> {
            let w = 2u32;
            let h = 2u32;
            let total = MIP_HEADER_SIZE + mip_total_bytes(4);
            let mut buf = vec![0u8; total];
            put_mip_name(&mut buf, mip_name);
            put_u32(&mut buf, 16, w);
            put_u32(&mut buf, 20, h);
            put_u32(&mut buf, 24, MIP_HEADER_SIZE as u32);
            buf[MIP_HEADER_SIZE..MIP_HEADER_SIZE + pixels.len()].copy_from_slice(pixels);
            buf
        };

        // normal tex with luma pixel -> HAS_LUMA set, Q1 palette installed
        let mut buf = make_q1(b"tex", &[230, 1, 2, 3]);
        let fs = buf.len();
        let mut st = ImageState::with_hint(ImageHint::Q1);
        assert!(st.image_load_mip("tex", &mut buf, fs));
        assert_ne!(st.flags & image_flags::HAS_LUMA, 0);
        assert_eq!(st.current_pal_255(), Some(0)); // Q1 table[255] = 0
        assert_eq!(st.type_, pix_format::INDEXED_32); // luma -> no expand

        // '*' (water) and '!' (liquid) names suppress the luma flag
        for name in [&b"*tex"[..], &b"!tex"[..]] {
            let mut buf = make_q1(name, &[230, 1, 2, 3]);
            let fs = buf.len();
            let mut st = ImageState::with_hint(ImageHint::Q1);
            assert!(st.image_load_mip("x", &mut buf, fs));
            assert_eq!(st.flags & image_flags::HAS_LUMA, 0);
        }

        // HL hint without palette trailer: neither branch matches -> false
        let mut buf = make_q1(b"tex", &[0, 0, 0, 0]);
        let fs = buf.len();
        let mut st = ImageState::with_hint(ImageHint::HL);
        assert!(!st.image_load_mip("tex", &mut buf, fs));

        // truncated header -> false
        let mut st = ImageState::new();
        assert!(!st.image_load_mip("tex", &mut buf, 10));
    }

    #[test]
    fn load_mip_corrupt_palette_falls_back_to_hl() {
        // numcolors != 256 -> pal = NULL -> GetPaletteLMP(NULL, NORMAL) = HL
        let pal = [7u8; 768];
        let mut buf = make_hl_mip(b"tex", 2, 2, &[0, 0, 0, 0], &pal);
        let po = MIP_HEADER_SIZE + mip_total_bytes(4);
        put_i16(&mut buf, po, 123);
        let fs = buf.len();
        let mut st = ImageState::with_hint(ImageHint::HL);
        assert!(st.image_load_mip("tex", &mut buf, fs));
        assert_eq!(st.current_pal_255(), Some(0)); // HL table[255] = 0
    }

    #[test]
    fn load_lmp_variants() {
        // HL lmp with trailing palette (numcolors == 256)
        let mut buf = vec![0u8; 8 + 4 + 2 + 768];
        put_i32(&mut buf, 0, 2);
        put_i32(&mut buf, 4, 2);
        buf[8] = 255; // first pixel index 255 -> HAS_ALPHA (fin[0] == 255)
        put_i16(&mut buf, 12, 256);
        buf[14 + 765..14 + 768].copy_from_slice(&[11, 22, 33]); // palette entry 255
        let fs = buf.len();
        let mut st = ImageState::with_hint(ImageHint::HL);
        assert!(st.image_load_lmp("gfx", &mut buf, fs));
        assert_ne!(st.flags & image_flags::HAS_ALPHA, 0);
        // entry 255 alpha is masked to 0 by GetPaletteLMP (NORMAL), as in C
        assert_eq!(&st.rgba[0..4], &[11, 22, 33, 0]);

        // HL lmp with filesize exactly header+pixels -> rejected (C quirk:
        // first branch needs filesize > 8+pixels, second excludes HL)
        let mut buf2 = vec![0u8; 12];
        put_i32(&mut buf2, 0, 2);
        put_i32(&mut buf2, 4, 2);
        let mut st2 = ImageState::with_hint(ImageHint::HL);
        assert!(!st2.image_load_lmp("gfx", &mut buf2, 12));

        // Q1 lmp without palette -> Q1 base palette, NORMAL
        let mut buf3 = vec![0u8; 12];
        put_i32(&mut buf3, 0, 2);
        put_i32(&mut buf3, 4, 2);
        buf3[8] = 1;
        let mut st3 = ImageState::with_hint(ImageHint::Q1);
        assert!(st3.image_load_lmp("gfx", &mut buf3, 12));
        assert_eq!(st3.current_pal_255(), Some(0));

        // "palette.lmp" hack redirects to LoadPAL (filesize must be 768)
        let mut buf4 = vec![0u8; 768];
        let mut st4 = ImageState::new();
        assert!(st4.image_load_lmp("palette.lmp", &mut buf4, 768));
        assert_eq!(st4.size, 1024);

        // conchars hack for non-HL: 128x128, QFONT rendermode, fin = buffer
        let mut buf5 = vec![0u8; 128 * 128];
        buf5[0] = 255;
        let fs5 = buf5.len();
        let mut st5 = ImageState::with_hint(ImageHint::Q1);
        assert!(st5.image_load_lmp("conchars", &mut buf5, fs5));
        assert_eq!((st5.width, st5.height), (128, 128));
        assert_eq!(st5.d_rendermode, lump_rendermode::QFONT);
        assert_ne!(st5.flags & image_flags::HAS_ALPHA, 0);

        // truncated
        let mut st6 = ImageState::new();
        assert!(!st6.image_load_lmp("gfx", &mut buf3, 4));
    }

    #[test]
    fn load_spr_paths() {
        // Q1 sprite installs the Q1 palette itself
        let mut buf = vec![0u8; 16 + 4];
        put_i32(&mut buf, 8, 2);
        put_i32(&mut buf, 12, 2);
        buf[16..20].copy_from_slice(&[1, 2, 3, 4]);
        let fs = buf.len();
        let mut st = ImageState::with_hint(ImageHint::Q1);
        assert!(st.image_load_spr("spr", &mut buf, fs));
        assert_eq!((st.width, st.height), (2, 2));
        assert_eq!(st.rgba.len(), 16); // expanded RGBA

        // HL sprite without an installed palette -> false
        let mut st2 = ImageState::with_hint(ImageHint::HL);
        assert!(!st2.image_load_spr("spr", &mut buf, fs));

        // HL sprite after LoadPAL (rendermode NORMAL -> no alpha flag)
        let mut palbuf = [0u8; 768];
        assert!(st2.image_load_pal("#normal", &mut palbuf, 768));
        assert!(st2.image_load_spr("spr", &mut buf, fs));

        // IL_HINT_NO -> rejected
        let mut st3 = ImageState::new();
        assert!(!st3.image_load_spr("spr", &mut buf, fs));

        // filesize smaller than w*h -> false
        let mut st4 = ImageState::with_hint(ImageHint::Q1);
        assert!(!st4.image_load_spr("spr", &mut buf, 3));
    }

    #[test]
    fn load_mdl_paths() {
        // HL studio texture with STUDIO_NF_TRANSPARENT: entry 255 blacked
        let mut texdata = vec![0u8; 4 + 768];
        texdata[0] = 5; // first pixel index
        let mut pal = [0u8; 768];
        pal[5 * 3..5 * 3 + 3].copy_from_slice(&[44, 55, 66]);
        pal[765..768].copy_from_slice(&[0, 0, 255]);
        texdata[4..].copy_from_slice(&pal);

        let mut buf = vec![0u8; MSTUDIO_TEXTURE_SIZE];
        put_u32(&mut buf, 64, STUDIO_NF_TRANSPARENT);
        put_i32(&mut buf, 68, 2);
        put_i32(&mut buf, 72, 2);
        let fs = MSTUDIO_TEXTURE_SIZE + 4 + 768;

        let mut st = ImageState::with_hint(ImageHint::HL);
        st.image_set_mdl_pointer(&texdata);
        assert!(st.image_load_mdl("skin", &mut buf, fs));
        assert_ne!(st.flags & image_flags::HAS_ALPHA, 0);
        assert_eq!(st.d_rendermode, lump_rendermode::TRANSPARENT);
        // pointer consumed
        assert!(st.mdltexdata.is_none());
        let rgba0 = &st.rgba[0..4];
        assert_eq!(rgba0, &[44, 55, 66, 255]);

        // missing pointer -> false (C ASSERTs)
        let mut st2 = ImageState::with_hint(ImageHint::HL);
        assert!(!st2.image_load_mdl("skin", &mut buf, fs));

        // non-HL hint -> rejected (pointer still consumed, as in C)
        let mut st3 = ImageState::with_hint(ImageHint::Q1);
        st3.image_set_mdl_pointer(&texdata);
        assert!(!st3.image_load_mdl("skin", &mut buf, fs));
        assert!(st3.mdltexdata.is_none());
    }

    #[test]
    fn load_fnt_hl_style() {
        // HL 1.1.0.0 style: filesize == computed size exactly
        let (fw, fh) = (16i32, 2i32); // glyph cells -> image 256x2
        let size = QFONT_SIZE - 4 + (fh * fw * QCHAR_WIDTH) as usize + 2 + 768 + 64;
        let mut buf = vec![0u8; size];
        put_i32(&mut buf, 0, fw);
        put_i32(&mut buf, 4, fh);
        let pal_off = (QFONT_SIZE - 4) + 256 * 2;
        put_i16(&mut buf, pal_off, 768);
        buf[pal_off + 2..pal_off + 5].copy_from_slice(&[21, 22, 23]);

        let mut st = ImageState::with_hint(ImageHint::HL);
        assert!(st.image_load_fnt("font", &mut buf, size));
        assert_eq!((st.width, st.height), (256, 2));
        assert_ne!(st.flags & image_flags::HAS_ALPHA, 0);
        assert_eq!(st.d_rendermode, lump_rendermode::QFONT);

        // Q1 hint -> rejected outright
        let mut stq = ImageState::with_hint(ImageHint::Q1);
        assert!(!stq.image_load_fnt("font", &mut buf, size));

        // bad palette size word -> rejected
        let mut bad = buf.clone();
        put_i16(&mut bad, pal_off, 512);
        let mut stb = ImageState::with_hint(ImageHint::HL);
        assert!(!stb.image_load_fnt("font", &mut bad, size));

        // truncated header -> rejected
        let mut sts = ImageState::with_hint(ImageHint::HL);
        assert!(!sts.image_load_fnt("font", &mut buf, 100));
    }

    #[test]
    fn load_fnt_oldstyle_dims() {
        // size mismatch -> oldstyle: width hardcoded 256, height = font.height
        let fh = 4i32;
        let fin_off = QFONT_SIZE - 4;
        let pal_off = fin_off + 256 * fh as usize;
        let total = pal_off + 2 + 768;
        let mut buf = vec![0u8; total];
        put_i32(&mut buf, 0, 999); // would make the "exact" size different
        put_i32(&mut buf, 4, fh);
        put_i16(&mut buf, pal_off, 256);
        let mut st = ImageState::with_hint(ImageHint::HL);
        assert!(st.image_load_fnt("conchars", &mut buf, total));
        assert_eq!((st.width, st.height), (256, 4));
    }

    #[test]
    fn invalid_sizes_rejected() {
        // width > LUMP_MAXWIDTH for SPR (LumpValidSize), > IMAGE_MAXWIDTH else
        let mut buf = vec![0u8; 16 + 8];
        put_i32(&mut buf, 8, 2000);
        put_i32(&mut buf, 12, 1);
        let mut st = ImageState::with_hint(ImageHint::Q1);
        let fs = buf.len();
        assert!(!st.image_load_spr("spr", &mut buf, fs));
        assert_eq!(st.width, 2000); // dims were set before the check, as in C

        // zero dims
        let mut buf2 = vec![0u8; 16];
        let mut st2 = ImageState::with_hint(ImageHint::Q1);
        assert!(!st2.image_load_spr("spr", &mut buf2, 16));
    }

    #[test]
    fn word_truncation_like_c() {
        // lump width 65536+4 truncates to word 4 in image.width (C `word`)
        let mut buf = vec![0u8; 16 + 8];
        put_i32(&mut buf, 8, 65536 + 4);
        put_i32(&mut buf, 12, 2);
        buf[16..20].copy_from_slice(&[1, 2, 3, 4]);
        let mut st = ImageState::with_hint(ImageHint::Q1);
        // filesize check uses truncated dims (4*2=8 <= 24) -> passes
        let fs = buf.len();
        assert!(st.image_load_spr("spr", &mut buf, fs));
        assert_eq!(st.width, 4);
    }
}
