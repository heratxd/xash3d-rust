//! Port of `xash3d/mainui/Btns.cpp` (153 lines): `UI_LoadBmpButtons`.
//!
//! The original loads `gfx/shell/btns_main.bmp` (an 8-bit BMP atlas whose
//! height is a multiple of 78 = 26*3 states), cuts it into one BMP per
//! button picture, and uploads each cut through `EngFuncs::PIC_Load` under
//! synthetic names `#btns_0.bmp`, `#btns_1.bmp`, ... storing the handles in
//! `uiStatic.buttonsPics[]`.
//!
//! Pure BMP parsing / cutting logic is real. Engine-side UI services
//! (`COM_LoadFile`, `PIC_Load`, `Con_Printf`) are behind the local
//! [`BtnsEngine`] trait; `COM_FreeFile`/`MALLOC`/`FREE` collapse into the
//! owned `Vec<u8>` buffer. Malformed-input handling that was UB in C
//! (short buffer, truncated pixels, `pic_count > PC_BUTTONCOUNT`) is a
//! checked error / truncation here — see `SUMMARY.md`.

use std::fmt;

/// `ART_BUTTONS_MAIN` (Btns.cpp:28): "we support bmp only".
pub const ART_BUTTONS_MAIN: &str = "gfx/shell/btns_main.bmp";

/// Fixed per-button height: 26 * 3 states (Btns.cpp:108).
pub const BUTTONS_HEIGHT: i32 = 78;

/// Packed sizes (`#pragma pack(push,1)`, Btns.cpp:35-64).
pub const BITMAPFILEHEADER_SIZE: usize = 14;
pub const BITMAPINFOHEADER_SIZE: usize = 40;
pub const RGBQUAD_SIZE: usize = 4;

/// Number of button pictures. Dedup: `PC_BUTTONCOUNT` from
/// `BtnsBMPTable.h:92` (enum entries 0..=70, sentinel last).
pub const PC_BUTTONCOUNT: usize = 71;

/// `HIMAGE` handle. Dedup: `typedef int HIMAGE` (`engine/menu_int.h:23`),
/// textually the handle type used by `uiStatic.buttonsPics`
/// (`BaseMenu.h:111`). `0` is the invalid/blank handle (`memset` at
/// Btns.cpp:72).
pub type Himage = i32;

/// Errors for malformed BMP data. The C original performed unchecked
/// pointer arithmetic / `memcpy` in all of these cases (UB); this port
/// reports them instead.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BtnsError {
    /// Empty buffer: `!bmp_buffer || !bmp_filesize` (Btns.cpp:77).
    Empty,
    /// Buffer shorter than `BITMAPFILEHEADER + BITMAPINFOHEADER`.
    TooSmall { needed: usize, actual: usize },
    /// `biWidth <= 0`.
    InvalidWidth(i32),
    /// `biHeight < 0` (top-down BMPs are not cut by the original either:
    /// negative `pic_count` runs the loop zero times, but the pointer
    /// arithmetic at Btns.cpp:116 was still UB-adjacent; rejected here).
    InvalidHeight(i32),
    /// `biBitCount == 0`.
    InvalidBitCount(u16),
    /// Checked arithmetic overflowed `usize`/`u32`.
    Overflow,
    /// `54 + palette_sz` past end of buffer.
    TruncatedPalette { needed: usize, actual: usize },
    /// A pixel slice `[start, start+cutted_img_sz)` past end of buffer.
    TruncatedPixels { needed_end: usize, actual: usize },
}

impl fmt::Display for BtnsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BtnsError::Empty => write!(f, "empty bmp buffer"),
            BtnsError::TooSmall { needed, actual } => {
                write!(f, "bmp header truncated: need {needed} bytes, have {actual}")
            }
            BtnsError::InvalidWidth(w) => write!(f, "invalid biWidth {w}"),
            BtnsError::InvalidHeight(h) => write!(f, "invalid biHeight {h}"),
            BtnsError::InvalidBitCount(b) => write!(f, "invalid biBitCount {b}"),
            BtnsError::Overflow => write!(f, "bmp size arithmetic overflow"),
            BtnsError::TruncatedPalette { needed, actual } => write!(
                f,
                "bmp palette truncated: need {needed} bytes, have {actual}"
            ),
            BtnsError::TruncatedPixels { needed_end, actual } => write!(
                f,
                "bmp pixels truncated: need end {needed_end}, have {actual}"
            ),
        }
    }
}

impl std::error::Error for BtnsError {}

fn rd_u16(d: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([d[off], d[off + 1]])
}
fn rd_u32(d: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([d[off], d[off + 1], d[off + 2], d[off + 3]])
}
fn rd_i32(d: &[u8], off: usize) -> i32 {
    i32::from_le_bytes([d[off], d[off + 1], d[off + 2], d[off + 3]])
}
fn wr_u16(out: &mut [u8], off: usize, v: u16) {
    out[off..off + 2].copy_from_slice(&v.to_le_bytes());
}
fn wr_u32(out: &mut [u8], off: usize, v: u32) {
    out[off..off + 4].copy_from_slice(&v.to_le_bytes());
}
fn wr_i32(out: &mut [u8], off: usize, v: i32) {
    out[off..off + 4].copy_from_slice(&v.to_le_bytes());
}

/// `BITMAPFILEHEADER` (Btns.cpp:36-42), packed: 14 bytes, little-endian.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BitmapFileHeader {
    pub bf_type: u16,
    pub bf_size: u32,
    pub bf_reserved1: u16,
    pub bf_reserved2: u16,
    pub bf_off_bits: u32,
}

impl BitmapFileHeader {
    pub const SIZE: usize = BITMAPFILEHEADER_SIZE;

    pub fn parse(data: &[u8]) -> Result<Self, BtnsError> {
        if data.len() < Self::SIZE {
            return Err(BtnsError::TooSmall {
                needed: Self::SIZE,
                actual: data.len(),
            });
        }
        Ok(Self {
            bf_type: rd_u16(data, 0),
            bf_size: rd_u32(data, 2),
            bf_reserved1: rd_u16(data, 6),
            bf_reserved2: rd_u16(data, 8),
            bf_off_bits: rd_u32(data, 10),
        })
    }

    pub fn to_bytes(&self) -> [u8; BITMAPFILEHEADER_SIZE] {
        let mut out = [0u8; BITMAPFILEHEADER_SIZE];
        wr_u16(&mut out, 0, self.bf_type);
        wr_u32(&mut out, 2, self.bf_size);
        wr_u16(&mut out, 6, self.bf_reserved1);
        wr_u16(&mut out, 8, self.bf_reserved2);
        wr_u32(&mut out, 10, self.bf_off_bits);
        out
    }
}

/// `BITMAPINFOHEADER` (Btns.cpp:44-56), packed: 40 bytes, little-endian.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BitmapInfoHeader {
    pub bi_size: u32,
    pub bi_width: i32,
    pub bi_height: i32,
    pub bi_planes: u16,
    pub bi_bit_count: u16,
    pub bi_compression: u32,
    pub bi_size_image: u32,
    pub bi_x_pels_per_meter: i32,
    pub bi_y_pels_per_meter: i32,
    pub bi_clr_used: u32,
    pub bi_clr_important: u32,
}

impl BitmapInfoHeader {
    pub const SIZE: usize = BITMAPINFOHEADER_SIZE;

    pub fn parse(data: &[u8]) -> Result<Self, BtnsError> {
        if data.len() < Self::SIZE {
            return Err(BtnsError::TooSmall {
                needed: Self::SIZE,
                actual: data.len(),
            });
        }
        Ok(Self {
            bi_size: rd_u32(data, 0),
            bi_width: rd_i32(data, 4),
            bi_height: rd_i32(data, 8),
            bi_planes: rd_u16(data, 12),
            bi_bit_count: rd_u16(data, 14),
            bi_compression: rd_u32(data, 16),
            bi_size_image: rd_u32(data, 20),
            bi_x_pels_per_meter: rd_i32(data, 24),
            bi_y_pels_per_meter: rd_i32(data, 28),
            bi_clr_used: rd_u32(data, 32),
            bi_clr_important: rd_u32(data, 36),
        })
    }

    pub fn to_bytes(&self) -> [u8; BITMAPINFOHEADER_SIZE] {
        let mut out = [0u8; BITMAPINFOHEADER_SIZE];
        wr_u32(&mut out, 0, self.bi_size);
        wr_i32(&mut out, 4, self.bi_width);
        wr_i32(&mut out, 8, self.bi_height);
        wr_u16(&mut out, 12, self.bi_planes);
        wr_u16(&mut out, 14, self.bi_bit_count);
        wr_u32(&mut out, 16, self.bi_compression);
        wr_u32(&mut out, 20, self.bi_size_image);
        wr_i32(&mut out, 24, self.bi_x_pels_per_meter);
        wr_i32(&mut out, 28, self.bi_y_pels_per_meter);
        wr_u32(&mut out, 32, self.bi_clr_used);
        wr_u32(&mut out, 36, self.bi_clr_important);
        out
    }
}

/// `RGBQUAD` (Btns.cpp:58-63): 4 bytes, blue first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RgbQuad {
    pub rgb_blue: u8,
    pub rgb_green: u8,
    pub rgb_red: u8,
    pub rgb_reserved: u8,
}

impl RgbQuad {
    pub const SIZE: usize = RGBQUAD_SIZE;

    pub fn parse(data: &[u8]) -> Result<Self, BtnsError> {
        if data.len() < Self::SIZE {
            return Err(BtnsError::TooSmall {
                needed: Self::SIZE,
                actual: data.len(),
            });
        }
        Ok(Self {
            rgb_blue: data[0],
            rgb_green: data[1],
            rgb_red: data[2],
            rgb_reserved: data[3],
        })
    }

    pub fn to_bytes(&self) -> [u8; RGBQUAD_SIZE] {
        [self.rgb_blue, self.rgb_green, self.rgb_red, self.rgb_reserved]
    }
}

/// `pic_count = biHeight / buttons_height` (Btns.cpp:111), C truncating
/// division. `buttons_height == 0` yields 0 instead of dividing by zero.
pub fn pic_count_for_height(bi_height: i32, buttons_height: i32) -> i32 {
    if buttons_height == 0 {
        0
    } else {
        bi_height / buttons_height
    }
}

/// `((stride + 3) & ~3)`: BMP rows padded to a 4-byte boundary
/// (Btns.cpp:114).
pub fn padded_stride(stride: usize) -> usize {
    (stride + 3) & !3usize
}

/// Everything [`UI_LoadBmpButtons`](ui_load_bmp_buttons) derives from the
/// source headers before cutting (Btns.cpp:89-121).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitPlan {
    /// Source `bfOffBits` (pixel data start in the atlas).
    pub off_bits: usize,
    /// Palette size in bytes: `biClrUsed * sizeof(RGBQUAD)` or
    /// `(1 << biBitCount) * sizeof(RGBQUAD)` for `biBitCount <= 8`,
    /// else 0 (Btns.cpp:96-105).
    pub palette_sz: usize,
    /// `pInfoHdr->biWidth` (Btns.cpp:107).
    pub buttons_width: i32,
    /// Always [`BUTTONS_HEIGHT`] = 78 (Btns.cpp:108).
    pub buttons_height: i32,
    /// Number of button pictures cut from the atlas (Btns.cpp:111).
    /// May be 0 for `biHeight < 78`; the original then uploads nothing.
    pub pic_count: usize,
    /// `biWidth * biBitCount / 8` (Btns.cpp:113), before padding.
    pub stride: usize,
    /// `((stride + 3) & ~3) * buttons_height` (Btns.cpp:114).
    pub cutted_img_sz: usize,
    /// `sizeof(FILEHDR) + sizeof(INFOHDR) + palette_sz + cutted_img_sz`
    /// — the size uploaded per picture (Btns.cpp:115). Equal to each
    /// cut BMP's length when `biSize == 40` (the normal case).
    pub cutted_bmp_size: usize,
    /// File header of every cut BMP: copied from source, then
    /// `bfSize = cutted_bmp_size`,
    /// `bfOffBits = 14 + 40 + palette_sz` (Btns.cpp:92,118-119).
    pub new_file_hdr: BitmapFileHeader,
    /// Info header of every cut BMP: copied from source (after the 8bpp
    /// `biClrUsed` fixup at Btns.cpp:89-90, before the `<8bpp` fixup at
    /// Btns.cpp:99-101 which only touches the source copy), then
    /// `biHeight = 78`, `biSizeImage = cutted_img_sz` (Btns.cpp:93,120-121).
    pub new_info_hdr: BitmapInfoHeader,
}

/// Parse the atlas headers and compute the cut plan (Btns.cpp:83-121).
/// Faithful quirks preserved:
/// * 8bpp + `biClrUsed == 0` sets `biClrUsed = 256` *before* the copy to
///   `NewInfoHdr`, so cut BMPs carry 256; for `<8bpp` + `biClrUsed == 0`
///   the same assignment happens *after* the copy, so cut BMPs keep 0
///   while `palette_sz = (1 << biBitCount) * 4` (Btns.cpp:89-105).
/// * `buttons_height` is the constant 78 regardless of `biHeight`.
pub fn plan_split(bmp: &[u8]) -> Result<SplitPlan, BtnsError> {
    if bmp.is_empty() {
        return Err(BtnsError::Empty);
    }
    let header_sz = BITMAPFILEHEADER_SIZE + BITMAPINFOHEADER_SIZE;
    if bmp.len() < header_sz {
        return Err(BtnsError::TooSmall {
            needed: header_sz,
            actual: bmp.len(),
        });
    }
    let file_hdr = BitmapFileHeader::parse(&bmp[..BITMAPFILEHEADER_SIZE])?;
    let mut info_hdr =
        BitmapInfoHeader::parse(&bmp[BITMAPFILEHEADER_SIZE..header_sz])?;

    if info_hdr.bi_width <= 0 {
        return Err(BtnsError::InvalidWidth(info_hdr.bi_width));
    }
    if info_hdr.bi_height < 0 {
        return Err(BtnsError::InvalidHeight(info_hdr.bi_height));
    }
    if info_hdr.bi_bit_count == 0 {
        return Err(BtnsError::InvalidBitCount(info_hdr.bi_bit_count));
    }

    // Btns.cpp:89-90, applied to the source header before the copy.
    if info_hdr.bi_bit_count == 8 && info_hdr.bi_clr_used == 0 {
        info_hdr.bi_clr_used = 256; // all colors used
    }

    let mut new_file_hdr = file_hdr;
    let mut new_info_hdr = info_hdr;

    // Btns.cpp:95-105. The `biClrUsed == 0` fixup here mutates only the
    // local source copy, exactly as in C — `new_info_hdr` is not updated.
    let mut palette_sz = 0usize;
    if info_hdr.bi_bit_count <= 8 {
        if info_hdr.bi_clr_used == 0 {
            info_hdr.bi_clr_used = 256;
            palette_sz = (1usize << info_hdr.bi_bit_count) * RGBQUAD_SIZE;
        } else {
            palette_sz = (info_hdr.bi_clr_used as usize)
                .checked_mul(RGBQUAD_SIZE)
                .ok_or(BtnsError::Overflow)?;
        }
    }

    let buttons_width = info_hdr.bi_width;
    let buttons_height = BUTTONS_HEIGHT;
    let pic_count =
        pic_count_for_height(info_hdr.bi_height, buttons_height).max(0) as usize;

    let stride = ((info_hdr.bi_width as i64 * info_hdr.bi_bit_count as i64) / 8)
        .max(0) as usize;
    let cutted_img_sz = padded_stride(stride)
        .checked_mul(buttons_height as usize)
        .ok_or(BtnsError::Overflow)?;
    let cutted_bmp_size = header_sz
        .checked_add(palette_sz)
        .and_then(|n| n.checked_add(cutted_img_sz))
        .ok_or(BtnsError::Overflow)?;

    // Btns.cpp:118-121.
    new_file_hdr.bf_size = u32::try_from(cutted_bmp_size).map_err(|_| BtnsError::Overflow)?;
    new_file_hdr.bf_off_bits =
        u32::try_from(header_sz + palette_sz).map_err(|_| BtnsError::Overflow)?;
    new_info_hdr.bi_height = buttons_height;
    new_info_hdr.bi_size_image =
        u32::try_from(cutted_img_sz).map_err(|_| BtnsError::Overflow)?;

    Ok(SplitPlan {
        off_bits: file_hdr.bf_off_bits as usize,
        palette_sz,
        buttons_width,
        buttons_height,
        pic_count,
        stride,
        cutted_img_sz,
        cutted_bmp_size,
        new_file_hdr,
        new_info_hdr,
    })
}

/// Cut the atlas into one BMP byte-buffer per button picture, in upload
/// order (Btns.cpp:116,126-149).
///
/// BMP pixel data is bottom-up, so picture 0 is the *last* slice in the
/// file: `img_data` starts at `bfOffBits + cutted * (pic_count - 1)` and
/// walks backwards by `cutted_img_sz` per iteration. Each output buffer
/// is: file header (14) + info header (`biSize` bytes; see below) +
/// palette (iff `biBitCount <= 8`) + one `cutted_img_sz` pixel slice.
///
/// Quirk at Btns.cpp:134: the info header is copied with length
/// `NewInfoHdr.biSize`, not `sizeof(BITMAPINFOHEADER)`, while the
/// allocation/`bfSize` assume 40. For the normal `biSize == 40` both
/// agree. Here the serialized 40-byte header is truncated/zero-padded to
/// `biSize` bytes deterministically instead of reading past the struct.
pub fn split_bmp_buttons(bmp: &[u8]) -> Result<Vec<Vec<u8>>, BtnsError> {
    let plan = plan_split(bmp)?;
    if plan.pic_count == 0 {
        return Ok(Vec::new());
    }
    let header_sz = BITMAPFILEHEADER_SIZE + BITMAPINFOHEADER_SIZE;

    let palette: &[u8] = if plan.new_info_hdr.bi_bit_count <= 8 {
        let end = header_sz
            .checked_add(plan.palette_sz)
            .ok_or(BtnsError::Overflow)?;
        if bmp.len() < end {
            return Err(BtnsError::TruncatedPalette {
                needed: end,
                actual: bmp.len(),
            });
        }
        &bmp[header_sz..end]
    } else {
        &[]
    };

    // Info-header segment honoring `biSize` (Btns.cpp:134-135).
    let mut info_seg = plan.new_info_hdr.to_bytes().to_vec();
    let want = plan.new_info_hdr.bi_size as usize;
    if want > info_seg.len()
        && info_seg.try_reserve(want - info_seg.len()).is_err()
    {
        return Err(BtnsError::Overflow);
    }
    info_seg.resize(want, 0);

    let mut pics = Vec::with_capacity(plan.pic_count);
    for i in 0..plan.pic_count {
        // Btns.cpp:116 start, then `img_data -= cutted_img_sz` per round.
        let slice_idx = plan.pic_count - 1 - i;
        let start = plan
            .off_bits
            .checked_add(
                plan.cutted_img_sz
                    .checked_mul(slice_idx)
                    .ok_or(BtnsError::Overflow)?,
            )
            .ok_or(BtnsError::Overflow)?;
        let end = start
            .checked_add(plan.cutted_img_sz)
            .ok_or(BtnsError::Overflow)?;
        if bmp.len() < end {
            return Err(BtnsError::TruncatedPixels {
                needed_end: end,
                actual: bmp.len(),
            });
        }
        let mut raw = Vec::with_capacity(
            BITMAPFILEHEADER_SIZE + info_seg.len() + palette.len() + plan.cutted_img_sz,
        );
        raw.extend_from_slice(&plan.new_file_hdr.to_bytes());
        raw.extend_from_slice(&info_seg);
        if plan.new_info_hdr.bi_bit_count <= 8 {
            raw.extend_from_slice(palette);
        }
        raw.extend_from_slice(&bmp[start..end]);
        pics.push(raw);
    }
    Ok(pics)
}

/// Engine UI services `Btns.cpp` depends on. Dedup trait: implementors
/// wrap `EngFuncs::COM_LoadFile` / `EngFuncs::PIC_Load` / `Con_Printf`.
/// `COM_FreeFile` has no counterpart: the loaded buffer is owned and
/// simply dropped, mirroring the free at Btns.cpp:152.
pub trait BtnsEngine {
    /// `EngFuncs::COM_LoadFile(path, &size)` (Btns.cpp:75). `None` or an
    /// empty vec both mean "not found" (`!bmp_buffer || !bmp_filesize`).
    fn com_load_file(&mut self, path: &str) -> Option<Vec<u8>>;
    /// `EngFuncs::PIC_Load(fname, data, size)` (Btns.cpp:146). Returns the
    /// `HIMAGE` handle to store in `buttonsPics[i]`.
    fn pic_load(&mut self, fname: &str, data: &[u8]) -> Himage;
    /// `Con_Printf` (Btns.cpp:79).
    fn con_printf(&mut self, msg: &str);
}

/// The slice of `uiStatic_t` this file touches
/// (`BaseMenu.h:111-114`). Dedup stand-in for the global `uiStatic`;
/// integrator wires it to the real static state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ButtonsStatic {
    pub buttons_pics: [Himage; PC_BUTTONCOUNT],
    pub buttons_width: i32,
    pub buttons_height: i32,
}

impl Default for ButtonsStatic {
    fn default() -> Self {
        Self {
            buttons_pics: [0; PC_BUTTONCOUNT],
            buttons_width: 0,
            buttons_height: 0,
        }
    }
}

/// `UI_LoadBmpButtons` (Btns.cpp:70-153), faithful order:
/// 1. `memset(buttonsPics, 0)` — only the handles, *not* width/height.
/// 2. Load [`ART_BUTTONS_MAIN`]; missing/empty prints
///    `"UI_LoadBmpButtons: btns_main.bmp not found\n"` and returns with
///    width/height untouched.
/// 3. `buttons_width = biWidth`, `buttons_height = 78`.
/// 4. Cut and upload each picture as `#btns_<i>.bmp`.
///
/// Safety deviations (C was UB): malformed/truncated BMP prints
/// `"UI_LoadBmpButtons: invalid btns_main.bmp\n"` and returns after
/// step 1 (step 3 applied iff the plan parsed); pictures beyond
/// [`PC_BUTTONCOUNT`] are not uploaded/stored instead of writing past
/// `buttonsPics[]`.
pub fn ui_load_bmp_buttons<E: BtnsEngine>(engine: &mut E, ui: &mut ButtonsStatic) {
    // Btns.cpp:72.
    ui.buttons_pics = [0; PC_BUTTONCOUNT];

    // Btns.cpp:75-81.
    let bmp = match engine.com_load_file(ART_BUTTONS_MAIN) {
        Some(data) if !data.is_empty() => data,
        _ => {
            engine.con_printf("UI_LoadBmpButtons: btns_main.bmp not found\n");
            return;
        }
    };

    let plan = match plan_split(&bmp) {
        Ok(plan) => plan,
        Err(_) => {
            engine.con_printf("UI_LoadBmpButtons: invalid btns_main.bmp\n");
            return;
        }
    };

    // Btns.cpp:107-108 (assigned before any pixel slicing in C).
    ui.buttons_width = plan.buttons_width;
    ui.buttons_height = plan.buttons_height;

    let pics = match split_bmp_buttons(&bmp) {
        Ok(pics) => pics,
        Err(_) => {
            engine.con_printf("UI_LoadBmpButtons: invalid btns_main.bmp\n");
            return;
        }
    };

    // Btns.cpp:126-149, capped at the array size (see doc comment).
    for (i, raw) in pics.iter().enumerate().take(PC_BUTTONCOUNT) {
        let fname = format!("#btns_{}.bmp", i);
        ui.buttons_pics[i] = engine.pic_load(&fname, raw);
    }
    // `bmp` dropped here = EngFuncs::COM_FreeFile (Btns.cpp:152).
}

#[cfg(test)]
mod tests {
    use super::*;

    // ---- synthetic BMP builder -------------------------------------------

    fn make_bmp(
        bit_count: u16,
        width: i32,
        height: i32,
        clr_used: u32,
        palette: &[u8],
        pixels: &[u8],
    ) -> Vec<u8> {
        let off_bits = (BITMAPFILEHEADER_SIZE + BITMAPINFOHEADER_SIZE + palette.len()) as u32;
        let file_hdr = BitmapFileHeader {
            bf_type: 0x4D42, // "BM"
            bf_size: off_bits + pixels.len() as u32,
            bf_reserved1: 0,
            bf_reserved2: 0,
            bf_off_bits: off_bits,
        };
        let info_hdr = BitmapInfoHeader {
            bi_size: BITMAPINFOHEADER_SIZE as u32,
            bi_width: width,
            bi_height: height,
            bi_planes: 1,
            bi_bit_count: bit_count,
            bi_compression: 0,
            bi_size_image: pixels.len() as u32,
            bi_x_pels_per_meter: 0,
            bi_y_pels_per_meter: 0,
            bi_clr_used: clr_used,
            bi_clr_important: 0,
        };
        let mut v = Vec::new();
        v.extend_from_slice(&file_hdr.to_bytes());
        v.extend_from_slice(&info_hdr.to_bytes());
        v.extend_from_slice(palette);
        v.extend_from_slice(pixels);
        v
    }

    /// 8bpp, width 2 (stride 2 -> padded 4 -> cutted 312), height 156
    /// (2 pictures), clr_used 0. Pixel chunk A (first in file) = 0xAA,
    /// chunk B = 0xBB.
    fn bmp_8bpp_2pics() -> Vec<u8> {
        let palette: Vec<u8> = (0..1024).map(|i| (i % 256) as u8).collect();
        let mut pixels = vec![0xAAu8; 312];
        pixels.extend_from_slice(&[0xBB; 312]);
        make_bmp(8, 2, 156, 0, &palette, &pixels)
    }

    // ---- mock engine ------------------------------------------------------

    #[derive(Default)]
    struct Mock {
        file: Option<Vec<u8>>,
        loaded_path: Option<String>,
        pics: Vec<(String, Vec<u8>)>,
        msgs: Vec<String>,
        next_handle: Himage,
    }

    impl Mock {
        fn new(file: Option<Vec<u8>>) -> Self {
            Self {
                file,
                next_handle: 100,
                ..Default::default()
            }
        }
    }

    impl BtnsEngine for Mock {
        fn com_load_file(&mut self, path: &str) -> Option<Vec<u8>> {
            self.loaded_path = Some(path.to_string());
            self.file.take()
        }
        fn pic_load(&mut self, fname: &str, data: &[u8]) -> Himage {
            self.pics.push((fname.to_string(), data.to_vec()));
            let h = self.next_handle;
            self.next_handle += 1;
            h
        }
        fn con_printf(&mut self, msg: &str) {
            self.msgs.push(msg.to_string());
        }
    }

    // ---- header structs ---------------------------------------------------

    #[test]
    fn header_sizes_and_roundtrip() {
        let fh = BitmapFileHeader {
            bf_type: 0x4D42,
            bf_size: 1234,
            bf_reserved1: 1,
            bf_reserved2: 2,
            bf_off_bits: 54,
        };
        let bytes = fh.to_bytes();
        assert_eq!(bytes.len(), 14);
        assert_eq!(BitmapFileHeader::parse(&bytes).unwrap(), fh);

        let ih = BitmapInfoHeader {
            bi_size: 40,
            bi_width: -3,
            bi_height: 78,
            bi_planes: 1,
            bi_bit_count: 8,
            bi_compression: 0,
            bi_size_image: 312,
            bi_x_pels_per_meter: 2835,
            bi_y_pels_per_meter: -1,
            bi_clr_used: 256,
            bi_clr_important: 7,
        };
        let bytes = ih.to_bytes();
        assert_eq!(bytes.len(), 40);
        assert_eq!(BitmapInfoHeader::parse(&bytes).unwrap(), ih);

        let q = RgbQuad {
            rgb_blue: 1,
            rgb_green: 2,
            rgb_red: 3,
            rgb_reserved: 4,
        };
        assert_eq!(q.to_bytes(), [1, 2, 3, 4]);
        assert_eq!(RgbQuad::parse(&q.to_bytes()).unwrap(), q);
        assert_eq!(RgbQuad::parse(&[1, 2]).unwrap_err(),
                   BtnsError::TooSmall { needed: 4, actual: 2 });
    }

    #[test]
    fn formula_helpers() {
        assert_eq!(pic_count_for_height(156, 78), 2);
        assert_eq!(pic_count_for_height(100, 78), 1);
        assert_eq!(pic_count_for_height(77, 78), 0);
        assert_eq!(pic_count_for_height(78, 0), 0);
        assert_eq!(padded_stride(0), 0);
        assert_eq!(padded_stride(2), 4);
        assert_eq!(padded_stride(4), 4);
        assert_eq!(padded_stride(9), 12);
    }

    // ---- plan / split -----------------------------------------------------

    #[test]
    fn plan_8bpp_two_pics() {
        let bmp = bmp_8bpp_2pics();
        let plan = plan_split(&bmp).unwrap();
        assert_eq!(plan.palette_sz, 1024); // 256 * RGBQUAD
        assert_eq!(plan.buttons_width, 2);
        assert_eq!(plan.buttons_height, 78);
        assert_eq!(plan.pic_count, 2);
        assert_eq!(plan.stride, 2);
        assert_eq!(plan.cutted_img_sz, 4 * 78);
        assert_eq!(plan.cutted_bmp_size, 14 + 40 + 1024 + 312);
        assert_eq!(plan.off_bits, 54 + 1024);
        assert_eq!(plan.new_file_hdr.bf_size, 1390);
        assert_eq!(plan.new_file_hdr.bf_off_bits, 1078);
        assert_eq!(plan.new_file_hdr.bf_type, 0x4D42);
        // 8bpp clr_used==0 fixup happens before the copy (Btns.cpp:89-93).
        assert_eq!(plan.new_info_hdr.bi_clr_used, 256);
        assert_eq!(plan.new_info_hdr.bi_height, 78);
        assert_eq!(plan.new_info_hdr.bi_size_image, 312);
        assert_eq!(plan.new_info_hdr.bi_width, 2);
    }

    #[test]
    fn split_order_is_bottom_up_reverse() {
        let bmp = bmp_8bpp_2pics();
        let pics = split_bmp_buttons(&bmp).unwrap();
        assert_eq!(pics.len(), 2);
        for pic in &pics {
            assert_eq!(pic.len(), 1390);
            let fh = BitmapFileHeader::parse(pic).unwrap();
            assert_eq!(fh.bf_size, 1390);
            assert_eq!(fh.bf_off_bits, 1078);
            let ih = BitmapInfoHeader::parse(&pic[14..]).unwrap();
            assert_eq!(ih.bi_height, 78);
            assert_eq!(ih.bi_size_image, 312);
            // Palette follows the headers, copied verbatim (Btns.cpp:137-141).
            assert_eq!(&pic[54..54 + 1024], &bmp[54..54 + 1024]);
        }
        // Picture 0 = LAST slice in file (0xBB), picture 1 = first (0xAA):
        // img_data starts at off + cutted*(pic_count-1) and walks back.
        assert!(pics[0][1078..].iter().all(|&b| b == 0xBB));
        assert!(pics[1][1078..].iter().all(|&b| b == 0xAA));
    }

    #[test]
    fn plan_24bpp_no_palette() {
        // width 3, 24bpp: stride 9 -> padded 12 -> cutted 12*78 = 936.
        let pixels: Vec<u8> = (0..936).map(|i| (i % 251) as u8).collect();
        let bmp = make_bmp(24, 3, 78, 0, &[], &pixels);
        let plan = plan_split(&bmp).unwrap();
        assert_eq!(plan.palette_sz, 0);
        assert_eq!(plan.stride, 9);
        assert_eq!(plan.cutted_img_sz, 936);
        assert_eq!(plan.cutted_bmp_size, 54 + 936);
        assert_eq!(plan.pic_count, 1);
        let pics = split_bmp_buttons(&bmp).unwrap();
        assert_eq!(pics.len(), 1);
        assert_eq!(&pics[0][54..], &pixels[..]);
    }

    #[test]
    fn plan_4bpp_clr_used_quirk() {
        // <8bpp + clr_used==0: palette_sz = (1<<4)*4 = 64, but the fixup
        // at Btns.cpp:100 runs AFTER the NewInfoHdr copy, so the cut
        // header keeps biClrUsed == 0 (unlike the 8bpp case above).
        let palette = vec![0x5Au8; 64];
        let pixels = vec![0x11u8; 312]; // width 8: stride 4, padded 4
        let bmp = make_bmp(4, 8, 78, 0, &palette, &pixels);
        let plan = plan_split(&bmp).unwrap();
        assert_eq!(plan.palette_sz, 64);
        assert_eq!(plan.new_info_hdr.bi_clr_used, 0);
        assert_eq!(plan.new_file_hdr.bf_off_bits, 54 + 64);
        let pics = split_bmp_buttons(&bmp).unwrap();
        assert_eq!(&pics[0][54..54 + 64], &palette[..]);
        assert!(pics[0][54 + 64..].iter().all(|&b| b == 0x11));
    }

    #[test]
    fn zero_pictures_when_height_below_78() {
        let bmp = make_bmp(24, 3, 77, 0, &[], &vec![0u8; 936]);
        let plan = plan_split(&bmp).unwrap();
        assert_eq!(plan.pic_count, 0);
        assert!(split_bmp_buttons(&bmp).unwrap().is_empty());
    }

    #[test]
    fn split_errors_are_checked() {
        assert_eq!(split_bmp_buttons(&[]).unwrap_err(), BtnsError::Empty);
        assert_eq!(
            split_bmp_buttons(&[0u8; 10]).unwrap_err(),
            BtnsError::TooSmall { needed: 54, actual: 10 }
        );
        // Truncated pixels: header promises 2 pictures, data has 1 slice.
        let mut bmp = bmp_8bpp_2pics();
        bmp.truncate(54 + 1024 + 312);
        assert!(matches!(
            split_bmp_buttons(&bmp),
            Err(BtnsError::TruncatedPixels { .. })
        ));
        // Width 0 / height -78 / bitcount 0 are rejected, not UB.
        let bad_w = make_bmp(24, 0, 78, 0, &[], &[]);
        assert_eq!(plan_split(&bad_w).unwrap_err(), BtnsError::InvalidWidth(0));
        let bad_h = make_bmp(24, 3, -78, 0, &[], &[]);
        assert_eq!(plan_split(&bad_h).unwrap_err(), BtnsError::InvalidHeight(-78));
        let bad_b = make_bmp(0, 3, 78, 0, &[], &[]);
        assert_eq!(plan_split(&bad_b).unwrap_err(), BtnsError::InvalidBitCount(0));
    }

    // ---- loader -----------------------------------------------------------

    #[test]
    fn loader_success_uploads_each_picture() {
        let mut ui = ButtonsStatic {
            buttons_pics: [9; PC_BUTTONCOUNT],
            buttons_width: -1,
            buttons_height: -1,
        };
        let mut eng = Mock::new(Some(bmp_8bpp_2pics()));
        ui_load_bmp_buttons(&mut eng, &mut ui);

        assert_eq!(eng.loaded_path.as_deref(), Some(ART_BUTTONS_MAIN));
        assert!(eng.msgs.is_empty());
        assert_eq!(ui.buttons_width, 2);
        assert_eq!(ui.buttons_height, 78);
        assert_eq!(eng.pics.len(), 2);
        assert_eq!(eng.pics[0].0, "#btns_0.bmp");
        assert_eq!(eng.pics[1].0, "#btns_1.bmp");
        assert_eq!(eng.pics[0].1.len(), 1390);
        assert!(eng.pics[0].1[1078..].iter().all(|&b| b == 0xBB));
        assert_eq!(ui.buttons_pics[0], 100);
        assert_eq!(ui.buttons_pics[1], 101);
        assert!(ui.buttons_pics[2..].iter().all(|&h| h == 0));
    }

    #[test]
    fn loader_not_found_clears_pics_only() {
        // memset touches buttonsPics only; width/height survive (Btns.cpp:72,79-81).
        let mut ui = ButtonsStatic {
            buttons_pics: [9; PC_BUTTONCOUNT],
            buttons_width: 123,
            buttons_height: 45,
        };
        let mut eng = Mock::new(None);
        ui_load_bmp_buttons(&mut eng, &mut ui);
        assert_eq!(
            eng.msgs,
            vec!["UI_LoadBmpButtons: btns_main.bmp not found\n".to_string()]
        );
        assert!(eng.pics.is_empty());
        assert!(ui.buttons_pics.iter().all(|&h| h == 0));
        assert_eq!(ui.buttons_width, 123);
        assert_eq!(ui.buttons_height, 45);

        // Empty buffer counts as not found too (`!bmp_filesize`).
        let mut ui2 = ButtonsStatic::default();
        let mut eng2 = Mock::new(Some(Vec::new()));
        ui_load_bmp_buttons(&mut eng2, &mut ui2);
        assert_eq!(eng2.msgs.len(), 1);
        assert!(eng2.pics.is_empty());
    }

    #[test]
    fn loader_truncated_pixels_sets_dims_then_bails() {
        // Plan parses, so width/height are assigned (Btns.cpp:107-108)
        // before the pixel slices turn out to be missing.
        let mut bmp = bmp_8bpp_2pics();
        bmp.truncate(54 + 1024 + 312);
        let mut ui = ButtonsStatic::default();
        let mut eng = Mock::new(Some(bmp));
        ui_load_bmp_buttons(&mut eng, &mut ui);
        assert_eq!(ui.buttons_width, 2);
        assert_eq!(ui.buttons_height, 78);
        assert!(ui.buttons_pics.iter().all(|&h| h == 0));
        assert!(eng.pics.is_empty());
        assert_eq!(
            eng.msgs,
            vec!["UI_LoadBmpButtons: invalid btns_main.bmp\n".to_string()]
        );
    }

    #[test]
    fn loader_caps_pictures_at_buttoncount() {
        // 72 pictures in the atlas; C would write past buttonsPics[71].
        let pixels = vec![0x77u8; 312 * 72];
        let bmp = make_bmp(24, 1, 78 * 72, 0, &[], &pixels);
        assert_eq!(split_bmp_buttons(&bmp).unwrap().len(), 72);
        let mut ui = ButtonsStatic::default();
        let mut eng = Mock::new(Some(bmp));
        ui_load_bmp_buttons(&mut eng, &mut ui);
        assert_eq!(eng.pics.len(), PC_BUTTONCOUNT);
        assert_eq!(eng.pics[PC_BUTTONCOUNT - 1].0, "#btns_70.bmp");
        assert!(ui.buttons_pics.iter().all(|&h| h != 0));
    }
}
