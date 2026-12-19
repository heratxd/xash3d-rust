//! Порт `xash3d/engine/common/imagelib/img_tga.c` (312 строк): загрузка и
//! сохранение TGA (типы 1/9 colormap, 2/10 truecolor, 3/11 grayscale,
//! uncompressed + RLE), байт-в-байт по оригиналу.
//!
//! Локальные dedup-типы (при интеграции свести к скелету движка):
//! - [`PixFormat`] (`pixformat_t`, `common.h`), [`PF_DESC`] (`PFDesc[]`,
//!   `img_main.c`) — dedup-to-skeleton: общий enum форматов пикселей.
//! - [`RgbData`] (`rgbdata_t`, `common.h`) — dedup-to-skeleton: `byte*`
//!   заменены на `Vec<u8>`, поле `type` — на `pix_type`.
//! - [`ImageState`] — подмножество `imglib_t` (`imagelib.h`), нужное этому
//!   файлу (global `image` + `cmd_flags`/`force_flags` для
//!   `Image_CheckFlag`); dedup-to-skeleton.
//! - [`tga_t`]/[`TgaHeader`] (`imagelib.h`) — dedup-to-skeleton.
//! - Константы `IMAGE_HAS_*`, `IL_*`, `IMAGE_MAXWIDTH/HEIGHT` — dedup.
//!
//! Отличия от C (только там, где оригинал читал за границы буфера / UB):
//! обрезанный вход (палитра/пиксели/комментарий за пределами `filesize`)
//! -> `false`/`None` вместо OOB-чтения; `MsgDev`-предупреждения опущены
//! (нет логгера), возвращаемый `false`/`None` тот же. См. NEEDS в SUMMARY.md.

#![forbid(unsafe_code)]

// ---------------------------------------------------------------------------
// dedup: pixformat_t / PFDesc (common.h / img_main.c)
// ---------------------------------------------------------------------------

/// C: `pixformat_t` (`common.h`). Значения — порядковые номера enum.
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PixFormat {
    PF_UNKNOWN = 0,
    PF_INDEXED_24,
    PF_INDEXED_32,
    PF_RGBA_32,
    PF_BGRA_32,
    PF_RGB_24,
    PF_BGR_24,
    PF_DXT1,
    PF_DXT3,
    PF_DXT5,
    PF_TOTALCOUNT,
}

impl PixFormat {
    /// C: позиция в `PFDesc[]` (для `PF_TOTALCOUNT`/невалидных — `None`).
    pub fn pf_desc_index(self) -> Option<usize> {
        let v = self as u32;
        if v < 10 { Some(v as usize) } else { None }
    }

    /// C: `PFDesc[type].name` (имя для диагностического сообщения).
    pub fn desc_name(self) -> &'static str {
        match self.pf_desc_index() {
            Some(i) => PF_DESC[i].name,
            None => "<invalid>",
        }
    }

    /// C: `PFDesc[type].bpp` (каналов на пиксель; у `PF_UNKNOWN` — 0).
    pub fn desc_bpp(self) -> i32 {
        match self.pf_desc_index() {
            Some(i) => PF_DESC[i].bpp,
            None => 0,
        }
    }

    /// Значение enum как в C (`uint`).
    pub const fn as_u32(self) -> u32 {
        self as u32
    }

    /// Из `uint`-значения; неизвестное значение сворачивается в `PF_UNKNOWN`
    /// (в C это было бы UB при индексировании `PFDesc`).
    pub fn from_u32(v: u32) -> Self {
        match v {
            1 => Self::PF_INDEXED_24,
            2 => Self::PF_INDEXED_32,
            3 => Self::PF_RGBA_32,
            4 => Self::PF_BGRA_32,
            5 => Self::PF_RGB_24,
            6 => Self::PF_BGR_24,
            7 => Self::PF_DXT1,
            8 => Self::PF_DXT3,
            9 => Self::PF_DXT5,
            10 => Self::PF_TOTALCOUNT,
            _ => Self::PF_UNKNOWN,
        }
    }
}

impl Default for PixFormat {
    fn default() -> Self {
        Self::PF_UNKNOWN
    }
}

/// C: `bpc_desc_t` (запись `PFDesc[]`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BpcDesc {
    pub format: PixFormat,
    pub name: &'static str,
    pub gl_format: u32,
    pub bpp: i32,
}

/// C: `PFDesc[]` (`img_main.c`) — dedup-to-skeleton, только таблица имён
/// нужна `Image_SaveTGA` для сообщения об ошибке.
pub const PF_DESC: [BpcDesc; 10] = [
    BpcDesc { format: PixFormat::PF_UNKNOWN, name: "raw", gl_format: 0x1908, bpp: 0 },
    BpcDesc { format: PixFormat::PF_INDEXED_24, name: "pal 24", gl_format: 0x1908, bpp: 1 },
    BpcDesc { format: PixFormat::PF_INDEXED_32, name: "pal 32", gl_format: 0x1908, bpp: 1 },
    BpcDesc { format: PixFormat::PF_RGBA_32, name: "RGBA 32", gl_format: 0x1908, bpp: 4 },
    BpcDesc { format: PixFormat::PF_BGRA_32, name: "BGRA 32", gl_format: 0x80E1, bpp: 4 },
    BpcDesc { format: PixFormat::PF_RGB_24, name: "RGB 24", gl_format: 0x1908, bpp: 3 },
    BpcDesc { format: PixFormat::PF_BGR_24, name: "BGR 24", gl_format: 0x80E0, bpp: 3 },
    BpcDesc { format: PixFormat::PF_DXT1, name: "DXT 1", gl_format: 0x83F1, bpp: 4 },
    BpcDesc { format: PixFormat::PF_DXT3, name: "DXT 3", gl_format: 0x83F2, bpp: 4 },
    BpcDesc { format: PixFormat::PF_DXT5, name: "DXT 5", gl_format: 0x83F3, bpp: 4 },
];

// ---------------------------------------------------------------------------
// dedup: imgFlags_t / ilFlags_t / размерные лимиты (common.h / imagelib.h)
// ---------------------------------------------------------------------------

/// C: `IMAGE_HAS_ALPHA = BIT(1)`.
pub const IMAGE_HAS_ALPHA: u32 = 1 << 1;
/// C: `IMAGE_HAS_COLOR = BIT(2)`.
pub const IMAGE_HAS_COLOR: u32 = 1 << 2;
/// C: `IMAGE_HAS_LUMA = BIT(4)`.
pub const IMAGE_HAS_LUMA: u32 = 1 << 4;

/// C: `IL_ALLOW_OVERWRITE = BIT(2)` (imagelib global settings).
pub const IL_ALLOW_OVERWRITE: i32 = 1 << 2;
/// C: `IL_DONTFLIP_TGA = BIT(3)`.
pub const IL_DONTFLIP_TGA: i32 = 1 << 3;

/// C: `#define IMAGE_MAXWIDTH 8196` (`imagelib.h`).
pub const IMAGE_MAXWIDTH: u16 = 8196;
/// C: `#define IMAGE_MAXHEIGHT 8196`.
pub const IMAGE_MAXHEIGHT: u16 = 8196;

// ---------------------------------------------------------------------------
// dedup: rgbdata_t (common.h)
// ---------------------------------------------------------------------------

/// C: `rgbdata_t`. Локальная версия для скелета: `byte *palette/buffer`
/// заменены `Vec<u8>`, поле `type` — `pix_type`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RgbData {
    pub width: u16,
    pub height: u16,
    pub depth: u16,
    /// C: `type` (`pixformat_t`).
    pub pix_type: PixFormat,
    pub flags: u32,
    pub encode: u16,
    pub num_mips: u8,
    pub palette: Vec<u8>,
    pub buffer: Vec<u8>,
    pub fog_params: [u8; 4],
    pub size: usize,
}

impl RgbData {
    pub fn new(width: u16, height: u16, pix_type: PixFormat, flags: u32, buffer: Vec<u8>) -> Self {
        let size = buffer.len();
        Self {
            width,
            height,
            depth: 0,
            pix_type,
            flags,
            encode: 0,
            num_mips: 0,
            palette: Vec::new(),
            buffer,
            fog_params: [0; 4],
            size,
        }
    }
}

/// C: `rgbdata_t` (dedup-алиас).
#[allow(non_camel_case_types)]
pub type rgbdata_t = RgbData;

// ---------------------------------------------------------------------------
// dedup: tga_t (imagelib.h)
// ---------------------------------------------------------------------------

/// C: `sizeof(tga_t)` = 18 (4 байта + 6×`word` + 2 байта, выравнивание 2).
pub const TGA_HEADER_SIZE: usize = 18;

/// C: `tga_t` — поля в порядке объявления в `imagelib.h` (НЕ файловом
/// порядке; парсинг идёт по байтам файла, см. [`TgaHeader::parse`]).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TgaHeader {
    pub id_length: u8,
    pub colormap_type: u8,
    pub image_type: u8,
    pub colormap_size: u8,
    pub colormap_index: u16,
    pub colormap_length: u16,
    pub x_origin: u16,
    pub y_origin: u16,
    pub width: u16,
    pub height: u16,
    pub pixel_size: u8,
    pub attributes: u8,
}

/// C: `tga_t` (dedup-алиас).
#[allow(non_camel_case_types)]
pub type tga_t = TgaHeader;

impl TgaHeader {
    /// Разбор заголовка в файловом порядке, как в `Image_LoadTGA`:
    /// `id_length`, `colormap_type`, `image_type`,
    /// `colormap_index` (LE u16), `colormap_length` (LE u16),
    /// `colormap_size`, `x_origin`/`y_origin` — нативное `*(short*)`
    /// (на LE-хосте тот же LE; без `LittleShort`, как в оригинале),
    /// `width`/`height` — `LittleShort`, `pixel_size`, `attributes`.
    /// `None`, если буфер короче 18 байт.
    pub fn parse(buf: &[u8]) -> Option<Self> {
        if buf.len() < TGA_HEADER_SIZE {
            return None;
        }
        let le16 = |i: usize| -> u16 { u16::from_le_bytes([buf[i], buf[i + 1]]) };
        Some(Self {
            id_length: buf[0],
            colormap_type: buf[1],
            image_type: buf[2],
            colormap_index: le16(3),
            colormap_length: le16(5),
            colormap_size: buf[7],
            x_origin: le16(8),
            y_origin: le16(10),
            width: le16(12),
            height: le16(14),
            pixel_size: buf[16],
            attributes: buf[17],
        })
    }
}

// ---------------------------------------------------------------------------
// dedup: подмножество imglib_t (global `image`), нужное этому файлу
// ---------------------------------------------------------------------------

/// C: глобальный `image` (`imglib_t`, `imagelib.h`) — поля, которые трогает
/// `img_tga.c` (+ `cmd_flags`/`force_flags` для `Image_CheckFlag`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ImageState {
    pub width: u16,
    pub height: u16,
    pub depth: u16,
    pub num_mips: u8,
    pub encode: u16,
    pub pix_type: PixFormat,
    pub flags: u32,
    pub size: usize,
    pub rgba: Vec<u8>,
    pub cmd_flags: i32,
    pub force_flags: i32,
}

/// C: `Q_stristr` по ASCII — регистронезависимый поиск подстроки.
/// (В C `Q_tolower` — только ASCII-диапазон.)
fn stristr_ascii(haystack: &str, needle: &str) -> bool {
    let h = haystack.as_bytes();
    let n = needle.as_bytes();
    if n.is_empty() {
        return true;
    }
    if n.len() > h.len() {
        return false;
    }
    h.windows(n.len()).any(|w| w.eq_ignore_ascii_case(n))
}

struct Cursor<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn next_byte(&mut self) -> Option<u8> {
        let b = *self.buf.get(self.pos)?;
        self.pos += 1;
        Some(b)
    }
    fn skip(&mut self, n: usize) -> Option<()> {
        self.pos = self.pos.checked_add(n)?;
        if self.pos > self.buf.len() {
            None
        } else {
            Some(())
        }
    }
}

impl ImageState {
    /// C: `Image_Reset` (только поля подмножества) + очистка `rgba`.
    pub fn reset(&mut self) {
        self.width = 0;
        self.height = 0;
        self.depth = 0;
        self.num_mips = 0;
        self.encode = 0;
        self.pix_type = PixFormat::PF_UNKNOWN;
        self.flags = 0;
        self.size = 0;
        self.rgba = Vec::new();
    }

    /// C: `Image_CheckFlag(bit)` — `force_flags` или `cmd_flags`.
    pub fn check_flag(&self, bit: i32) -> bool {
        (self.force_flags & bit) != 0 || (self.cmd_flags & bit) != 0
    }

    /// C: `Image_ValidSize` — `width/height` в `(0, 8196]`.
    /// (`word` беззнаковый, поэтому `<= 0` в C — это `== 0`.)
    pub fn valid_size(&self) -> bool {
        !(self.width > IMAGE_MAXWIDTH
            || self.height > IMAGE_MAXHEIGHT
            || self.width == 0
            || self.height == 0)
    }

    /// C: `Image_LoadTGA(name, buffer, filesize)` — порт один в один,
    /// включая частичную мутацию глобального состояния при неудаче
    /// (ширина/высота пишутся до `Image_ValidSize`, `type` — после).
    /// Чтения за границей эффективного буфера (`filesize`, обрезанного
    /// реальной длиной среза) возвращают `false` вместо C-`OOB`.
    pub fn load_tga(&mut self, name: &str, buffer: &[u8], filesize: usize) -> bool {
        if filesize < TGA_HEADER_SIZE {
            return false;
        }
        let limit = filesize.min(buffer.len());
        let buf = &buffer[..limit];
        let header = match TgaHeader::parse(buf) {
            Some(h) => h,
            None => return false,
        };
        self.width = header.width;
        self.height = header.height;

        let mut cur = Cursor { buf, pos: TGA_HEADER_SIZE };
        if header.id_length != 0 && cur.skip(header.id_length as usize).is_none() {
            return false;
        }

        if !self.valid_size() {
            return false;
        }

        self.pix_type = PixFormat::PF_RGBA_32; // always extracted to 32-bit buffer

        // palette[256][4] в layout [R,G,B,A]; инициализирована только
        // первые colormap_length записей (остальные в C — стековый мусор,
        // но недостижимы из-за проверки `blue < colormap_length`).
        let mut palette = [[0u8; 4]; 256];
        if header.image_type == 1 || header.image_type == 9 {
            // uncompressed colormapped image
            if header.pixel_size != 8 {
                return false;
            }
            if header.colormap_length > 256 {
                return false;
            }
            if header.colormap_index != 0 {
                return false;
            }
            if header.colormap_size == 24 {
                for entry in palette[..header.colormap_length as usize].iter_mut() {
                    entry[2] = match cur.next_byte() { Some(b) => b, None => return false };
                    entry[1] = match cur.next_byte() { Some(b) => b, None => return false };
                    entry[0] = match cur.next_byte() { Some(b) => b, None => return false };
                    entry[3] = 255;
                }
            } else if header.colormap_size == 32 {
                for entry in palette[..header.colormap_length as usize].iter_mut() {
                    entry[2] = match cur.next_byte() { Some(b) => b, None => return false };
                    entry[1] = match cur.next_byte() { Some(b) => b, None => return false };
                    entry[0] = match cur.next_byte() { Some(b) => b, None => return false };
                    entry[3] = match cur.next_byte() { Some(b) => b, None => return false };
                }
            } else {
                return false;
            }
        } else if header.image_type == 2 || header.image_type == 10 {
            // uncompressed or RLE compressed RGB
            if header.pixel_size != 32 && header.pixel_size != 24 {
                return false;
            }
        } else if header.image_type == 3 || header.image_type == 11 {
            // uncompressed greyscale
            if header.pixel_size != 8 && header.pixel_size != 16 {
                return false;
            }
        }
        // Прочие image_type в C не отклоняются: пиксельный switch без
        // default — цвет остаётся от предыдущего пикселя (старт: 0).

        // HACKHACK: detect luma textures by name
        if stristr_ascii(name, "_luma") {
            self.flags |= IMAGE_HAS_LUMA;
        }

        let columns = header.width as i32;
        let rows = header.height as i32;

        self.size = header.width as usize * header.height as usize * 4;
        self.rgba = vec![0u8; self.size];

        // if bit 5 of attributes isn't set, the image has been stored
        // from bottom to top
        let (mut pixbuf_off, row_inc): (isize, isize) =
            if !self.check_flag(IL_DONTFLIP_TGA) && (header.attributes & 0x20) != 0 {
                (0, 0)
            } else {
                (
                    ((rows - 1) * columns * 4) as isize,
                    -(columns * 4 * 2) as isize,
                )
            };

        let compressed = header.image_type == 9 || header.image_type == 10 || header.image_type == 11;
        let (mut red, mut green, mut blue, mut alpha): (u8, u8, u8, u8) = (0, 0, 0, 0);
        let (mut row, mut col): (i32, i32) = (0, 0);
        while row < rows {
            let mut pixelcount: i32 = 0x10000;
            let mut readpixelcount: i32 = 0x10000;

            if compressed {
                let hdr = match cur.next_byte() {
                    Some(b) => b as i32,
                    None => return false,
                };
                pixelcount = hdr;
                if pixelcount & 0x80 != 0 {
                    // run-length packet
                    readpixelcount = 1;
                }
                pixelcount = 1 + (pixelcount & 0x7f);
            }

            // while( pixelcount-- && ( row < rows ) )
            loop {
                let cond = pixelcount != 0;
                pixelcount -= 1;
                if !cond || row >= rows {
                    break;
                }

                // if( readpixelcount-- > 0 )
                let do_read = readpixelcount > 0;
                readpixelcount -= 1;
                if do_read {
                    match header.image_type {
                        1 | 9 => {
                            // colormapped image
                            let idx = match cur.next_byte() {
                                Some(b) => b,
                                None => return false,
                            };
                            blue = idx;
                            if (blue as u16) < header.colormap_length {
                                red = palette[blue as usize][0];
                                green = palette[blue as usize][1];
                                alpha = palette[blue as usize][3];
                                blue = palette[blue as usize][2];
                                if alpha != 255 {
                                    self.flags |= IMAGE_HAS_ALPHA;
                                }
                            } else {
                                red = 255;
                                green = 255;
                                blue = 255;
                                alpha = 255;
                            }
                        }
                        2 | 10 => {
                            // 24 or 32 bit image
                            blue = match cur.next_byte() { Some(b) => b, None => return false };
                            green = match cur.next_byte() { Some(b) => b, None => return false };
                            red = match cur.next_byte() { Some(b) => b, None => return false };
                            alpha = 255;
                            if header.pixel_size == 32 {
                                alpha = match cur.next_byte() { Some(b) => b, None => return false };
                                if alpha != 255 {
                                    self.flags |= IMAGE_HAS_ALPHA;
                                }
                            }
                        }
                        3 | 11 => {
                            // greyscale image
                            blue = match cur.next_byte() { Some(b) => b, None => return false };
                            green = blue;
                            red = blue;
                            if header.pixel_size == 16 {
                                alpha = match cur.next_byte() { Some(b) => b, None => return false };
                                if alpha != 255 {
                                    self.flags |= IMAGE_HAS_ALPHA;
                                }
                            } else {
                                alpha = 255;
                            }
                        }
                        _ => {
                            // switch без default в C: байты не читаются,
                            // red/green/blue/alpha сохраняют значения
                            // предыдущего пикселя (начально все нули).
                        }
                    }
                }

                if red != green || green != blue {
                    self.flags |= IMAGE_HAS_COLOR;
                }

                let off = pixbuf_off as usize;
                if off + 4 > self.rgba.len() {
                    return false;
                }
                self.rgba[off] = red;
                self.rgba[off + 1] = green;
                self.rgba[off + 2] = blue;
                self.rgba[off + 3] = alpha;
                pixbuf_off += 4;
                col += 1;
                if col == columns {
                    // run spans across rows
                    row += 1;
                    col = 0;
                    pixbuf_off += row_inc;
                }
            }
        }
        true
    }

    /// Упаковать текущее состояние в [`RgbData`] (аналог `ImagePack` для
    /// полей подмножества).
    pub fn to_rgbdata(&self) -> RgbData {
        RgbData {
            width: self.width,
            height: self.height,
            depth: self.depth,
            pix_type: self.pix_type,
            flags: self.flags,
            encode: self.encode,
            num_mips: self.num_mips,
            palette: Vec::new(),
            buffer: self.rgba.clone(),
            fog_params: [0; 4],
            size: self.size,
        }
    }
}

/// C: `Image_LoadTGA` в функциональной обёртке: свежее состояние,
/// `dont_flip_tga` — флаг `IL_DONTFLIP_TGA`. `None` при неудаче.
pub fn load_tga(name: &str, buffer: &[u8], dont_flip_tga: bool) -> Option<RgbData> {
    load_tga_with_size(name, buffer, buffer.len(), dont_flip_tga)
}

/// Как [`load_tga`], но с явным `filesize`, как в C-сигнатуре
/// (эффективный буфер ограничен меньшей из `filesize` и длины среза).
pub fn load_tga_with_size(
    name: &str,
    buffer: &[u8],
    filesize: usize,
    dont_flip_tga: bool,
) -> Option<RgbData> {
    let mut st = ImageState {
        cmd_flags: if dont_flip_tga { IL_DONTFLIP_TGA } else { 0 },
        ..ImageState::default()
    };
    if st.load_tga(name, buffer, filesize) {
        Some(st.to_rgbdata())
    } else {
        None
    }
}

// ---------------------------------------------------------------------------
// Image_SaveTGA
// ---------------------------------------------------------------------------

/// C: `const char *comment = "Generated by Xash ImageLib\0"` —
/// `Q_strlen` останавливается на встроенном `\0`, длина 26.
pub const TGA_SAVE_COMMENT: &[u8] = b"Generated by Xash ImageLib";

/// Чистый энкодер `Image_SaveTGA`: байты файла, которые C писал бы через
/// `FS_WriteFile`. `None` — неподдерживаемый `pix_type` (C: сообщение с
/// `PFDesc[type].name` + `false`) либо входной буфер короче
/// `width*height*bpp` (в C — OOB-чтение; сюда же попадает квази-обход
/// `IMAGE_HAS_ALPHA` при 24-битном типе: последний пиксель читает
/// `in[3]` за концом буфера).
pub fn encode_tga(pix: &RgbData) -> Option<Vec<u8>> {
    let has_alpha = pix.flags & IMAGE_HAS_ALPHA != 0;

    let outsize = if has_alpha {
        (pix.width as usize)
            .checked_mul(pix.height as usize)?
            .checked_mul(4)?
            .checked_add(TGA_HEADER_SIZE + TGA_SAVE_COMMENT.len())?
    } else {
        (pix.width as usize)
            .checked_mul(pix.height as usize)?
            .checked_mul(3)?
            .checked_add(TGA_HEADER_SIZE + TGA_SAVE_COMMENT.len())?
    };

    // get image description
    let pixel_size: usize = match pix.pix_type {
        PixFormat::PF_RGB_24 | PixFormat::PF_BGR_24 => 3,
        PixFormat::PF_RGBA_32 | PixFormat::PF_BGRA_32 => 4,
        _ => return None,
    };
    let swap_rb = matches!(pix.pix_type, PixFormat::PF_RGB_24 | PixFormat::PF_RGBA_32);

    let npixels = (pix.width as usize).checked_mul(pix.height as usize)?;
    if pix.buffer.len() < npixels.checked_mul(pixel_size)? {
        return None;
    }

    let mut buffer = vec![0u8; outsize];

    // prepare header
    buffer[0] = TGA_SAVE_COMMENT.len() as u8; // tga comment length
    buffer[2] = 2; // uncompressed type
    buffer[12] = (pix.width >> 0) as u8;
    buffer[13] = (pix.width >> 8) as u8;
    buffer[14] = (pix.height >> 0) as u8;
    buffer[15] = (pix.height >> 8) as u8;
    buffer[16] = if has_alpha { 32 } else { 24 };
    buffer[17] = if has_alpha { 8 } else { 0 }; // 8 bits of alpha
    buffer[18..18 + TGA_SAVE_COMMENT.len()].copy_from_slice(TGA_SAVE_COMMENT);
    let mut out = 18 + TGA_SAVE_COMMENT.len();

    let w = pix.width as usize;
    // get image description: обе ветки C одинаковы кроме swap; строки —
    // снизу вверх (flip upside down).
    for y in (0..pix.height as usize).rev() {
        let row_start = y * w * pixel_size;
        for x in 0..w {
            let i = row_start + x * pixel_size;
            if swap_rb {
                buffer[out] = *pix.buffer.get(i + 2)?;
                buffer[out + 1] = *pix.buffer.get(i + 1)?;
                buffer[out + 2] = *pix.buffer.get(i)?;
            } else {
                buffer[out] = *pix.buffer.get(i)?;
                buffer[out + 1] = *pix.buffer.get(i + 1)?;
                buffer[out + 2] = *pix.buffer.get(i + 2)?;
            }
            out += 3;
            if has_alpha {
                buffer[out] = *pix.buffer.get(i + 3)?;
                out += 1;
            }
        }
    }
    debug_assert_eq!(out, outsize);
    Some(buffer)
}

/// C: `Image_SaveTGA(name, pix)` с файловой записью:
/// существующий файл + отсутствие `IL_ALLOW_OVERWRITE` -> `false`;
/// неподдерживаемый тип -> `false` (файл не пишется); иначе результат
/// `FS_WriteFile` в C игнорируется и функция возвращает `true` —
/// сохранено один в один (ошибка записи не видна в возврате).
/// `allow_overwrite` — `Image_CheckFlag(IL_ALLOW_OVERWRITE)`.
pub fn save_tga(name: &str, pix: &RgbData, allow_overwrite: bool) -> bool {
    if std::path::Path::new(name).exists() && !allow_overwrite {
        return false; // already existed
    }
    match encode_tga(pix) {
        Some(bytes) => {
            let _ = std::fs::write(name, &bytes);
            true
        }
        None => false,
    }
}

/// Как [`save_tga`], но `allow_overwrite` считается из
/// `cmd_flags`/`force_flags` (`Image_CheckFlag(IL_ALLOW_OVERWRITE)`).
pub fn image_save_tga(name: &str, pix: &RgbData, cmd_flags: i32, force_flags: i32) -> bool {
    let allow = (force_flags & IL_ALLOW_OVERWRITE) != 0
        || (cmd_flags & IL_ALLOW_OVERWRITE) != 0;
    save_tga(name, pix, allow)
}

#[allow(non_snake_case)]
pub fn Image_LoadTGA(name: &str, buffer: &[u8], filesize: usize) -> Option<RgbData> {
    let mut st = ImageState::default();
    if st.load_tga(name, buffer, filesize) {
        Some(st.to_rgbdata())
    } else {
        None
    }
}

#[allow(non_snake_case)]
pub fn Image_SaveTGA(name: &str, pix: &RgbData, cmd_flags: i32, force_flags: i32) -> bool {
    image_save_tga(name, pix, cmd_flags, force_flags)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Собрать TGA в файловом порядке заголовка.
    fn make_tga(
        image_type: u8,
        w: u16,
        h: u16,
        pixel_size: u8,
        attributes: u8,
        id: &[u8],
        colormap_type: u8,
        cmap_index: u16,
        cmap_len: u16,
        cmap_size: u8,
        tail: &[u8],
    ) -> Vec<u8> {
        let mut v = Vec::new();
        v.push(id.len() as u8);
        v.push(colormap_type);
        v.push(image_type);
        v.extend_from_slice(&cmap_index.to_le_bytes());
        v.extend_from_slice(&cmap_len.to_le_bytes());
        v.push(cmap_size);
        v.extend_from_slice(&0u16.to_le_bytes()); // x_origin
        v.extend_from_slice(&0u16.to_le_bytes()); // y_origin
        v.extend_from_slice(&w.to_le_bytes());
        v.extend_from_slice(&h.to_le_bytes());
        v.push(pixel_size);
        v.push(attributes);
        v.extend_from_slice(id);
        v.extend_from_slice(tail);
        v
    }

    #[test]
    fn header_size_is_18() {
        assert_eq!(core::mem::size_of::<TgaHeader>(), 18);
        assert_eq!(TGA_HEADER_SIZE, 18);
        assert_eq!(TGA_SAVE_COMMENT.len(), 26);
    }

    #[test]
    fn header_parse_file_order() {
        let buf = make_tga(2, 0x1234, 0x00AB, 24, 0x20, b"", 1, 0x0102, 0x0304, 24, &[]);
        let h = TgaHeader::parse(&buf).unwrap();
        assert_eq!(h.image_type, 2);
        assert_eq!(h.colormap_index, 0x0102);
        assert_eq!(h.colormap_length, 0x0304);
        assert_eq!(h.colormap_size, 24);
        assert_eq!(h.width, 0x1234);
        assert_eq!(h.height, 0x00AB);
        assert_eq!(h.pixel_size, 24);
        assert_eq!(h.attributes, 0x20);
        assert!(TgaHeader::parse(&buf[..17]).is_none());
    }

    #[test]
    fn load_24bit_bottom_up_flips() {
        // Файловые строки (снизу вверх): [red, green], [blue, white] в BGR.
        let tail: [u8; 12] = [
            0, 0, 255, // red
            0, 255, 0, // green
            255, 0, 0, // blue
            255, 255, 255, // white
        ];
        let buf = make_tga(2, 2, 2, 24, 0, b"abc", 0, 0, 0, 0, &tail);
        let img = load_tga("tex.tga", &buf, false).unwrap();
        assert_eq!(img.pix_type, PixFormat::PF_RGBA_32);
        assert_eq!((img.width, img.height), (2, 2));
        assert_eq!(img.size, 16);
        assert_eq!(
            img.buffer,
            vec![
                0, 0, 255, 255, // blue
                255, 255, 255, 255, // white
                255, 0, 0, 255, // red
                0, 255, 0, 255, // green
            ]
        );
        assert_ne!(img.flags & IMAGE_HAS_COLOR, 0);
        assert_eq!(img.flags & IMAGE_HAS_ALPHA, 0);
    }

    #[test]
    fn load_24bit_top_origin_no_flip_and_dontflip() {
        let tail: [u8; 6] = [0, 0, 255, 0, 255, 0]; // red, green (BGR)
        let buf = make_tga(2, 2, 1, 24, 0x20, b"", 0, 0, 0, 0, &tail);
        let img = load_tga("t.tga", &buf, false).unwrap();
        assert_eq!(img.buffer, vec![255, 0, 0, 255, 0, 255, 0, 255]);

        // IL_DONTFLIP_TGA заставляет else-ветку даже при атрибуте 0x20:
        // 2 строки в файле напишутся наоборот.
        let tail2: [u8; 12] = [
            0, 0, 255, 0, 255, 0, // row0 file: red, green (BGR)
            0, 255, 0, 255, 0, 0, // row1 file: green, blue (BGR)
        ];
        let buf2 = make_tga(2, 2, 2, 24, 0x20, b"", 0, 0, 0, 0, &tail2);
        let img2 = load_tga("t.tga", &buf2, true).unwrap();
        assert_eq!(
            img2.buffer,
            vec![
                0, 255, 0, 255, 0, 0, 255, 255, // green, blue (вторая строка)
                255, 0, 0, 255, 0, 255, 0, 255, // red, green
            ]
        );
    }

    #[test]
    fn load_32bit_alpha_flag() {
        let tail: [u8; 8] = [30, 20, 10, 40, 30, 20, 10, 255]; // BGRA x2
        let buf = make_tga(2, 2, 1, 32, 0x20, b"", 0, 0, 0, 0, &tail);
        let img = load_tga("t.tga", &buf, false).unwrap();
        assert_eq!(img.buffer, vec![10, 20, 30, 40, 10, 20, 30, 255]);
        assert_ne!(img.flags & IMAGE_HAS_ALPHA, 0);
        assert_ne!(img.flags & IMAGE_HAS_COLOR, 0);
    }

    #[test]
    fn load_grayscale_8_and_16() {
        let buf = make_tga(3, 2, 1, 8, 0x20, b"", 0, 0, 0, 0, &[7, 9]);
        let img = load_tga("g.tga", &buf, false).unwrap();
        assert_eq!(img.buffer, vec![7, 7, 7, 255, 9, 9, 9, 255]);
        assert_eq!(img.flags & IMAGE_HAS_COLOR, 0);

        let buf16 = make_tga(3, 2, 1, 16, 0x20, b"", 0, 0, 0, 0, &[7, 128, 9, 255]);
        let img16 = load_tga("g.tga", &buf16, false).unwrap();
        assert_eq!(img16.buffer, vec![7, 7, 7, 128, 9, 9, 9, 255]);
        assert_ne!(img16.flags & IMAGE_HAS_ALPHA, 0);
    }

    #[test]
    fn load_colormap24_and_oob_index_white() {
        // cmap entries file BGR: (10,20,30), (0,0,255) -> RGB (30,20,10),(255,0,0)
        let mut tail = vec![10, 20, 30, 0, 0, 255];
        tail.extend_from_slice(&[0u8, 1, 5]); // индексы; 5 >= len(2) -> белый
        let buf = make_tga(1, 3, 1, 8, 0x20, b"", 1, 0, 2, 24, &tail);
        let img = load_tga("c.tga", &buf, false).unwrap();
        assert_eq!(
            img.buffer,
            vec![30, 20, 10, 255, 255, 0, 0, 255, 255, 255, 255, 255]
        );
        assert_eq!(img.flags & IMAGE_HAS_ALPHA, 0);
    }

    #[test]
    fn load_colormap32_alpha() {
        // entry: B=1,G=2,R=3,A=128
        let tail = [1u8, 2, 3, 128, 0, 0];
        let buf = make_tga(9, 1, 1, 8, 0x20, b"", 1, 0, 1, 32, &tail);
        // type 9 — RLE: первый байт данных после палитры — заголовок пакета!
        // tail выше: палитра 4 байта, затем пакет [0x00 (raw, 1 пиксель), индекс 0]
        let img = load_tga("c.tga", &buf, false).unwrap();
        assert_eq!(img.buffer, vec![3, 2, 1, 128]);
        assert_ne!(img.flags & IMAGE_HAS_ALPHA, 0);
    }

    #[test]
    fn load_rle_run_spans_rows_and_raw() {
        // 3x2, type 10, top-origin. Пакет1: run x4 (0x83) пиксель BGR(1,2,3);
        // пакет2: raw x1 (0x00) BGR(9,8,7); пакет3: raw x1 BGR(6,5,4).
        let tail: [u8; 12] = [0x83, 1, 2, 3, 0x00, 9, 8, 7, 0x00, 6, 5, 4];
        let buf = make_tga(10, 3, 2, 24, 0x20, b"", 0, 0, 0, 0, &tail);
        let img = load_tga("r.tga", &buf, false).unwrap();
        assert_eq!(
            img.buffer,
            vec![
                3, 2, 1, 255, 3, 2, 1, 255, 3, 2, 1, 255,
                3, 2, 1, 255, 7, 8, 9, 255, 4, 5, 6, 255,
            ]
        );
    }

    #[test]
    fn load_rle_grayscale_type11() {
        // raw packet x2: luminance 5, 6
        let tail: [u8; 3] = [0x01, 5, 6];
        let buf = make_tga(11, 2, 1, 8, 0x20, b"", 0, 0, 0, 0, &tail);
        let img = load_tga("g.tga", &buf, false).unwrap();
        assert_eq!(img.buffer, vec![5, 5, 5, 255, 6, 6, 6, 255]);
    }

    #[test]
    fn load_luma_name_case_insensitive() {
        let buf = make_tga(3, 1, 1, 8, 0x20, b"", 0, 0, 0, 0, &[42]);
        let img = load_tga("Texture_LuMa.TGA", &buf, false).unwrap();
        assert_ne!(img.flags & IMAGE_HAS_LUMA, 0);
        let img2 = load_tga("texture.tga", &buf, false).unwrap();
        assert_eq!(img2.flags & IMAGE_HAS_LUMA, 0);
    }

    #[test]
    fn load_unknown_type_zero_pixels() {
        // image_type=0: в C нет отклонения и нет чтения пиксельных байт;
        // стартовые red=green=blue=alpha=0 пишутся на каждый пиксель.
        let buf = make_tga(0, 2, 1, 24, 0x20, b"", 0, 0, 0, 0, &[]);
        let img = load_tga("z.tga", &buf, false).unwrap();
        assert_eq!(img.buffer, vec![0, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(img.flags, 0);
    }

    #[test]
    fn load_rejections() {
        // filesize < 18
        assert!(load_tga("a", &[0u8; 17], false).is_none());
        let st = ImageState::default();
        assert_eq!(st.width, 0);
        // нулевая ширина (ValidSize) — и width уже записан в состояние
        let buf = make_tga(2, 0, 1, 24, 0, b"", 0, 0, 0, 0, &[]);
        let mut s = ImageState::default();
        assert!(!s.load_tga("a", &buf, buf.len()));
        assert_eq!(s.width, 0);
        assert_eq!(s.pix_type, PixFormat::PF_UNKNOWN); // type ещё не выставлен
        // ширина > 8196
        let buf = make_tga(2, 8197, 1, 24, 0, b"", 0, 0, 0, 0, &[]);
        let mut s = ImageState::default();
        assert!(!s.load_tga("a", &buf, buf.len()));
        assert_eq!(s.width, 8197);
        // type 2 с pixel_size 8
        let buf = make_tga(2, 1, 1, 8, 0, b"", 0, 0, 0, 0, &[0]);
        assert!(load_tga("a", &buf, false).is_none());
        // type 1: colormap_index != 0
        let buf = make_tga(1, 1, 1, 8, 0, b"", 1, 3, 1, 24, &[0, 0, 0, 0]);
        assert!(load_tga("a", &buf, false).is_none());
        // type 1: неподдерживаемый colormap_size
        let buf = make_tga(1, 1, 1, 8, 0, b"", 1, 0, 1, 15, &[0, 0, 0, 0]);
        assert!(load_tga("a", &buf, false).is_none());
        // type 1: colormap_length > 256
        let buf = make_tga(1, 1, 1, 8, 0, b"", 1, 0, 257, 24, &[0; 771]);
        assert!(load_tga("a", &buf, false).is_none());
        // type 3 с pixel_size 24
        let buf = make_tga(3, 1, 1, 24, 0, b"", 0, 0, 0, 0, &[0, 0, 0]);
        assert!(load_tga("a", &buf, false).is_none());
        // обрезанные пиксельные данные: 2 пикселя, байт хватает на один
        let buf = make_tga(2, 2, 1, 24, 0x20, b"", 0, 0, 0, 0, &[1, 2, 3]);
        assert!(load_tga("a", &buf, false).is_none());
        // filesize меньше реальной длины среза ограничивает чтение
        let mut buf = make_tga(2, 1, 1, 24, 0x20, b"", 0, 0, 0, 0, &[1, 2, 3]);
        buf.extend_from_slice(&[9, 9, 9]);
        assert!(load_tga_with_size("a", &buf, 18 + 2, false).is_none());
        assert!(load_tga_with_size("a", &buf, buf.len(), false).is_some());
    }

    #[test]
    fn encode_rgba32_alpha_exact_and_roundtrip() {
        let pix = RgbData::new(
            2,
            2,
            PixFormat::PF_RGBA_32,
            IMAGE_HAS_ALPHA,
            vec![
                10, 20, 30, 40, 50, 60, 70, 80, // верхняя строка
                90, 100, 110, 120, 130, 140, 150, 160, // нижняя
            ],
        );
        let enc = encode_tga(&pix).unwrap();
        assert_eq!(enc.len(), 18 + 26 + 16);
        assert_eq!(enc[0], 26);
        assert_eq!(enc[1], 0);
        assert_eq!(enc[2], 2);
        assert_eq!(&enc[3..12], &[0u8; 9]);
        assert_eq!(&enc[12..18], &[2, 0, 2, 0, 32, 8]);
        assert_eq!(&enc[18..44], TGA_SAVE_COMMENT);
        // Строки перевёрнуты, RGB->BGR, альфа сохранена.
        assert_eq!(
            &enc[44..],
            &[
                110, 100, 90, 120, 150, 140, 130, 160,
                30, 20, 10, 40, 70, 60, 50, 80,
            ]
        );
        // Roundtrip: загрузчик (attributes=0) переворачивает обратно.
        let back = load_tga("round.tga", &enc, false).unwrap();
        assert_eq!(back.buffer, pix.buffer);
        assert_ne!(back.flags & IMAGE_HAS_ALPHA, 0);
        assert_ne!(back.flags & IMAGE_HAS_COLOR, 0);
    }

    #[test]
    fn encode_rgb24_and_bgr24() {
        let rgb = RgbData::new(1, 1, PixFormat::PF_RGB_24, 0, vec![1, 2, 3]);
        let enc = encode_tga(&rgb).unwrap();
        assert_eq!(enc.len(), 18 + 26 + 3);
        assert_eq!(&enc[16..18], &[24, 0]);
        assert_eq!(&enc[44..], &[3, 2, 1]); // swap в BGR

        let bgr = RgbData::new(1, 1, PixFormat::PF_BGR_24, 0, vec![1, 2, 3]);
        let enc = encode_tga(&bgr).unwrap();
        assert_eq!(&enc[44..], &[1, 2, 3]); // без swap

        // PF_RGBA_32 без флага альфы: пишется 3 байта/пиксель, шаг 4.
        let rgba_noalpha = RgbData::new(
            2,
            1,
            PixFormat::PF_RGBA_32,
            0,
            vec![1, 2, 3, 99, 4, 5, 6, 98],
        );
        let enc = encode_tga(&rgba_noalpha).unwrap();
        assert_eq!(enc.len(), 18 + 26 + 6);
        assert_eq!(&enc[16..18], &[24, 0]);
        assert_eq!(&enc[44..], &[3, 2, 1, 6, 5, 4]);
    }

    #[test]
    fn encode_unsupported_and_short() {
        let dxt = RgbData::new(1, 1, PixFormat::PF_DXT1, 0, vec![0; 4]);
        assert!(encode_tga(&dxt).is_none());
        assert_eq!(dxt.pix_type.desc_name(), "DXT 1");
        let short = RgbData::new(2, 2, PixFormat::PF_RGBA_32, IMAGE_HAS_ALPHA, vec![0; 3]);
        assert!(encode_tga(&short).is_none());
        // 24-битный тип + флаг альфы: C читает in[3] (у последнего
        // пикселя — за буфером) -> безопасный None.
        let weird = RgbData::new(1, 1, PixFormat::PF_RGB_24, IMAGE_HAS_ALPHA, vec![1, 2, 3]);
        assert!(encode_tga(&weird).is_none());
    }

    #[test]
    fn save_tga_file_behaviour() {
        let dir = std::env::temp_dir();
        let name = dir.join("w3_b044_test_save.tga");
        let path = name.to_str().unwrap().to_string();
        let _ = std::fs::remove_file(&name);

        let pix = RgbData::new(1, 1, PixFormat::PF_RGB_24, 0, vec![1, 2, 3]);
        assert!(save_tga(&path, &pix, false));
        let first = std::fs::read(&name).unwrap();
        assert_eq!(&first[44..], &[3, 2, 1]);

        // файл существует и нет overwrite -> false, содержимое не тронуто
        let pix2 = RgbData::new(1, 1, PixFormat::PF_RGB_24, 0, vec![9, 9, 9]);
        assert!(!save_tga(&path, &pix2, false));
        assert_eq!(std::fs::read(&name).unwrap(), first);

        // с overwrite перезаписывается; через IL-флаги — то же
        assert!(image_save_tga(&path, &pix2, IL_ALLOW_OVERWRITE, 0));
        assert_eq!(&std::fs::read(&name).unwrap()[44..], &[9, 9, 9]);
        assert!(!image_save_tga(&path, &pix, 0, 0));

        // неподдерживаемый тип: false и файл не создаётся
        let bad_path = dir.join("w3_b044_test_bad.tga");
        let _ = std::fs::remove_file(&bad_path);
        let bad = RgbData::new(1, 1, PixFormat::PF_DXT1, 0, vec![0; 4]);
        assert!(!save_tga(bad_path.to_str().unwrap(), &bad, true));
        assert!(!bad_path.exists());

        let _ = std::fs::remove_file(&name);
    }

    #[test]
    fn pixformat_desc_table() {
        assert_eq!(PF_DESC.len(), 10);
        assert_eq!(PixFormat::PF_RGBA_32.desc_name(), "RGBA 32");
        assert_eq!(PixFormat::PF_RGBA_32.desc_bpp(), 4);
        assert_eq!(PixFormat::PF_UNKNOWN.desc_bpp(), 0);
        assert_eq!(PixFormat::from_u32(3), PixFormat::PF_RGBA_32);
        assert_eq!(PixFormat::from_u32(999), PixFormat::PF_UNKNOWN);
    }
}
