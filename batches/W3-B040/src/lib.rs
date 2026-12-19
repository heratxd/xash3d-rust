//! Порт `engine/common/imagelib/img_bmp.c` (Xash3D FWGS, GPLv3):
//! загрузка и сохранение BMP.
//!
//! DEDUP: все типы imagelib/common здесь локальные и минимальные
//! (`pixformat_t`, `RgbData`, константы флагов, `PFDesc`-имена).
//! При слиянии с остальными батчами imagelib их надо свести к одному
//! общему определению и удалить дубли.
//!
//! Поведение повторяет C byte-exact для валидных файлов:
//! - заголовок: magic `"BM"` + `bmp_t` (52 байта, little-endian на хосте);
//! - принимается только `bitmapHeaderSize == 0x28` (40) и `compression == BI_RGB` (0);
//! - данные пикселей читаются сразу после заголовка и палитры (<=8 bpp),
//!   поле `bitmapDataOffset` в C игнорируется — это сохранено;
//! - поддерживаемые глубины: 1, 4, 8, 16, 24, 32 bpp (как в C switch);
//! - строки в файле снизу вверх, паддинг строк как в C;
//! - хак `#XASH_SYSTEMFONT_001` (qfont, только путь 4 bpp);
//! - `host.overview_loading` (зелёный фон -> alpha для 8 bpp) и
//!   `IL_KEEP_8BIT` вынесены в [`LoadOptions`] вместо глобалок;
//! - `Mem_Alloc` в оригинале зануляет память — здесь `vec![0; _]`,
//!   поэтому паддинг и остатки палитры детерминированно нулевые
//!   (в C палитра за пределами `cbPalBytes` не инициализирована).
//!
//! Отступления только ради безопасности Rust (на валидных файлах не видны):
//! обрезанные данные -> [`BmpError::Truncated`] вместо OOB-чтений C,
//! палитра > 256 записей -> ошибка вместо переполнения стека в C,
//! ширина/высота валидируются по полным значениям до усечения в `u16`.

// ===================== локальные типы imagelib (DEDUP) =====================

/// Оригинал: `pixformat_t` из common.h (значения 1-в-1).
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum pixformat_t {
    #[default]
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

impl pixformat_t {
    pub fn code(self) -> u32 {
        self as u32
    }

    /// Имя из `PFDesc[]` в img_main.c; `PF_TOTALCOUNT` в таблице нет.
    pub fn pf_desc_name(self) -> Option<&'static str> {
        Some(match self {
            pixformat_t::PF_UNKNOWN => "raw",
            pixformat_t::PF_INDEXED_24 => "pal 24",
            pixformat_t::PF_INDEXED_32 => "pal 32",
            pixformat_t::PF_RGBA_32 => "RGBA 32",
            pixformat_t::PF_BGRA_32 => "BGRA 32",
            pixformat_t::PF_RGB_24 => "RGB 24",
            pixformat_t::PF_BGR_24 => "BGR 24",
            pixformat_t::PF_DXT1 => "DXT 1",
            pixformat_t::PF_DXT3 => "DXT 3",
            pixformat_t::PF_DXT5 => "DXT 5",
            pixformat_t::PF_TOTALCOUNT => return None,
        })
    }
}

/// Оригинал: `IMAGE_HAS_ALPHA` (imgFlags_t, BIT(1)).
pub const IMAGE_HAS_ALPHA: u32 = 1 << 1;
/// Оригинал: `IMAGE_HAS_COLOR` (imgFlags_t, BIT(2)).
pub const IMAGE_HAS_COLOR: u32 = 1 << 2;

/// Оригинал: `IL_KEEP_8BIT` (ilFlags_t, BIT(1)).
pub const IL_KEEP_8BIT: u32 = 1 << 1;
/// Оригинал: `IL_ALLOW_OVERWRITE` (ilFlags_t, BIT(2)).
pub const IL_ALLOW_OVERWRITE: u32 = 1 << 2;

/// Оригинал: `IMAGE_MAXWIDTH` / `IMAGE_MAXHEIGHT` в imagelib.h (да, 8196).
pub const IMAGE_MAXWIDTH: u32 = 8196;
pub const IMAGE_MAXHEIGHT: u32 = 8196;

/// Оригинал: `#define BI_SIZE 40` в img_bmp.c.
pub const BI_SIZE: u32 = 40;
/// Оригинал: `#define BI_RGB 0`.
pub const BI_RGB: u32 = 0;
/// Оригинал: `#define BI_SIZE` — размер `bmp_t` без двух байт магии.
pub const BMP_T_SIZE: usize = 52;
/// Полный заголовок файла: 2 байта магии + `bmp_t`.
pub const BMP_FILE_HEADER_SIZE: usize = 2 + BMP_T_SIZE;

/// Минимальный локальный `rgbdata_t` (только поля, нужные img_bmp.c).
/// DEDUP: при слиянии добавить пропущенные движком поля
/// (`depth/encode/numMips/fogParams` и т.п. этим файлом не трогаются).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RgbData {
    pub width: u16,
    pub height: u16,
    pub pix_type: pixformat_t,
    pub flags: u32,
    pub palette: Option<Vec<u8>>,
    pub buffer: Vec<u8>,
    pub size: usize,
}

impl RgbData {
    pub fn new(
        width: u16,
        height: u16,
        pix_type: pixformat_t,
        palette: Option<Vec<u8>>,
        buffer: Vec<u8>,
    ) -> Self {
        let size = buffer.len();
        Self {
            width,
            height,
            pix_type,
            flags: 0,
            palette,
            buffer,
            size,
        }
    }
}

/// Оригинал: `RGBQUAD` в img_bmp.c (порядок байт в файле: B, G, R, Reserved).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RgbQuad {
    pub rgb_blue: u8,
    pub rgb_green: u8,
    pub rgb_red: u8,
    pub rgb_reserved: u8,
}

impl RgbQuad {
    pub const SIZE: usize = 4;

    pub fn to_bytes(self) -> [u8; 4] {
        [
            self.rgb_blue,
            self.rgb_green,
            self.rgb_red,
            self.rgb_reserved,
        ]
    }
}

/// Оригинал: `bmp_t` из imagelib.h. В файле идёт после магии `"BM"`,
/// сериализация — 52 байта little-endian (как на LE-хосте у оригинала).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct bmp_t {
    pub file_size: u32,
    pub reserved0: u32,
    pub bitmap_data_offset: u32,
    pub bitmap_header_size: u32,
    pub width: u32,
    pub height: i32,
    pub planes: u16,
    pub bits_per_pixel: u16,
    pub compression: u32,
    pub bitmap_data_size: u32,
    pub h_res: u32,
    pub v_res: u32,
    pub colors: u32,
    pub important_colors: u32,
}

fn rd_u32(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

impl bmp_t {
    pub const SIZE: usize = BMP_T_SIZE;

    /// Разбор первых 52 байт `b` (без магии). Вызывающий обязан дать >= 52 байт.
    pub fn from_bytes(b: &[u8]) -> Self {
        Self {
            file_size: rd_u32(b, 0),
            reserved0: rd_u32(b, 4),
            bitmap_data_offset: rd_u32(b, 8),
            bitmap_header_size: rd_u32(b, 12),
            width: rd_u32(b, 16),
            height: rd_u32(b, 20) as i32,
            planes: u16::from_le_bytes([b[24], b[25]]),
            bits_per_pixel: u16::from_le_bytes([b[26], b[27]]),
            compression: rd_u32(b, 28),
            bitmap_data_size: rd_u32(b, 32),
            h_res: rd_u32(b, 36),
            v_res: rd_u32(b, 40),
            colors: rd_u32(b, 44),
            important_colors: rd_u32(b, 48),
        }
    }

    pub fn to_bytes_le(self) -> [u8; BMP_T_SIZE] {
        let mut out = [0u8; BMP_T_SIZE];
        out[0..4].copy_from_slice(&self.file_size.to_le_bytes());
        out[4..8].copy_from_slice(&self.reserved0.to_le_bytes());
        out[8..12].copy_from_slice(&self.bitmap_data_offset.to_le_bytes());
        out[12..16].copy_from_slice(&self.bitmap_header_size.to_le_bytes());
        out[16..20].copy_from_slice(&self.width.to_le_bytes());
        out[20..24].copy_from_slice(&self.height.to_le_bytes());
        out[24..26].copy_from_slice(&self.planes.to_le_bytes());
        out[26..28].copy_from_slice(&self.bits_per_pixel.to_le_bytes());
        out[28..32].copy_from_slice(&self.compression.to_le_bytes());
        out[32..36].copy_from_slice(&self.bitmap_data_size.to_le_bytes());
        out[36..40].copy_from_slice(&self.h_res.to_le_bytes());
        out[40..44].copy_from_slice(&self.v_res.to_le_bytes());
        out[44..48].copy_from_slice(&self.colors.to_le_bytes());
        out[48..52].copy_from_slice(&self.important_colors.to_le_bytes());
        out
    }
}

// ===================== опции / ошибки =====================

/// Замена глобалок движка в `Image_LoadBMP`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LoadOptions {
    /// Оригинал: `Image_CheckFlag(IL_KEEP_8BIT)`.
    pub keep_8bit: bool,
    /// Оригинал: `host.overview_loading`.
    pub overview_loading: bool,
}

/// Замена проверки `FS_FileExists && !IL_ALLOW_OVERWRITE` и
/// `host.write_to_clipboard` в `Image_SaveBMP`.
/// Крейт сам в ФС не ходит: байты результата отдаёт вызывающему.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SaveOptions {
    pub allow_overwrite: bool,
    pub write_to_clipboard: bool,
    /// Результат `FS_FileExists(name, false)` у вызывающего.
    pub file_exists: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BmpError {
    /// C: `filesize < sizeof(bhdr)` -> false.
    TooSmall { needed: usize, available: usize },
    /// Данных в буфере не хватило (в C это было бы OOB-чтение).
    Truncated { needed: usize, available: usize },
    ReservedNonZero(u32),
    BadPlanes(u16),
    BadMagic([u8; 2]),
    InvalidHeaderSize(u32),
    UnsupportedCompression(u32),
    /// C: `Image_ValidSize` — ширина/высота вне (0, 8196].
    InvalidSize { width: u32, height: i64 },
    /// `colors * 4 > 1024`: в C это переполнение `palette[256][4]`.
    InvalidPaletteSize { colors: u32, bytes: usize },
    /// Дефолтная ветка switch по bpp в C при декодировании.
    UnsupportedBitsPerPixel(u16),
    /// Save: файл уже есть и перезапись запрещена (C: return false).
    AlreadyExists,
    /// Save: `!pix->buffer` (пустой буфер).
    EmptyBuffer,
    /// Save: индексированный тип без палитры.
    MissingPalette,
    /// Save: буфер/палитра короче требуемого.
    BufferTooSmall { needed: usize, available: usize },
    /// Save: тип пикселей не поддерживается (в C — имя из PFDesc).
    UnsupportedImageType {
        pix_type: u32,
        name: Option<&'static str>,
    },
    SizeOverflow,
}

impl std::fmt::Display for BmpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BmpError::TooSmall { needed, available } => {
                write!(f, "bmp too small: need {needed}, have {available}")
            }
            BmpError::Truncated { needed, available } => {
                write!(f, "bmp truncated: need {needed}, have {available}")
            }
            BmpError::ReservedNonZero(v) => write!(f, "bmp reserved0 != 0 ({v})"),
            BmpError::BadPlanes(v) => write!(f, "bmp planes != 1 ({v})"),
            BmpError::BadMagic(m) => write!(f, "bmp bad magic {:?} (only Windows BMP)", m),
            BmpError::InvalidHeaderSize(v) => write!(f, "bmp invalid header size {v}"),
            BmpError::UnsupportedCompression(v) => {
                write!(f, "bmp only uncompressed files supported (compression {v})")
            }
            BmpError::InvalidSize { width, height } => {
                write!(f, "bmp has invalid sizes {width} x {height}")
            }
            BmpError::InvalidPaletteSize { colors, bytes } => {
                write!(f, "bmp palette too large: colors {colors}, bytes {bytes}")
            }
            BmpError::UnsupportedBitsPerPixel(v) => {
                write!(f, "bmp illegal pixel_size (bpp {v})")
            }
            BmpError::AlreadyExists => write!(f, "bmp file already exists"),
            BmpError::EmptyBuffer => write!(f, "bmp save: empty buffer"),
            BmpError::MissingPalette => write!(f, "bmp save: missing palette"),
            BmpError::BufferTooSmall { needed, available } => {
                write!(f, "bmp save buffer too small: need {needed}, have {available}")
            }
            BmpError::UnsupportedImageType { pix_type, name } => {
                write!(f, "bmp save unsupported image type {pix_type} ({name:?})")
            }
            BmpError::SizeOverflow => write!(f, "bmp size overflow"),
        }
    }
}

impl std::error::Error for BmpError {}

/// Результат загрузки. `file_size_mismatch` — то самое `D_WARN` про
/// splash.bmp (в C загрузка при этом продолжается).
/// `palette_bmp_installed` — факт вызова `Image_GetPaletteBMP` в C;
/// сама глобальная установка палитры движка здесь не воспроизводится (DEDUP).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadOutcome {
    pub image: RgbData,
    pub file_size_mismatch: bool,
    pub palette_bmp_installed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveOutput {
    /// Полный файл: `"BM"` + `bmp_t` + палитра + биты.
    File(Vec<u8>),
    /// Данные для буфера обмена: только BITMAPINFOHEADER (40 байт)
    /// + палитра + биты, без магии и файлового заголовка (как в C).
    Clipboard(Vec<u8>),
}

// ===================== чтение =====================

fn read_u8(buf: &[u8], pos: &mut usize) -> Result<u8, BmpError> {
    let v = *buf.get(*pos).ok_or(BmpError::Truncated {
        needed: *pos + 1,
        available: buf.len(),
    })?;
    *pos += 1;
    Ok(v)
}

fn read_u16_le(buf: &[u8], pos: &mut usize) -> Result<u16, BmpError> {
    let s = buf.get(*pos..*pos + 2).ok_or(BmpError::Truncated {
        needed: *pos + 2,
        available: buf.len(),
    })?;
    *pos += 2;
    Ok(u16::from_le_bytes([s[0], s[1]]))
}

/// Пишет один 4bpp пиксель (с учётом qfont-истории, см. C).
/// Возвращает (red, green, blue) ровно так, как присваивает C в этой ветке.
fn write_4bpp_pixel(
    dst: &mut [u8],
    pix: &mut usize,
    palette: &[u8; 1024],
    pal_index: usize,
    load_qfont: bool,
) -> (u8, u8, u8) {
    let base = pal_index * 4;
    let (r, g, b, a) = if load_qfont {
        (255, 255, 255, palette[base + 2])
    } else {
        (
            palette[base + 2],
            palette[base + 1],
            palette[base],
            palette[base + 3],
        )
    };
    dst[*pix] = r;
    dst[*pix + 1] = g;
    dst[*pix + 2] = b;
    dst[*pix + 3] = a;
    *pix += 4;
    (r, g, b)
}

/// Порт `Image_LoadBMP`.
pub fn image_load_bmp(
    name: &str,
    buffer: &[u8],
    opts: LoadOptions,
) -> Result<LoadOutcome, BmpError> {
    // C: if (filesize < sizeof(bhdr)) return false;
    if buffer.len() < BMP_T_SIZE {
        return Err(BmpError::TooSmall {
            needed: BMP_T_SIZE,
            available: buffer.len(),
        });
    }
    // Дальше C читает магию и bmp_t (итого 54 байта) без повторной проверки.
    if buffer.len() < BMP_FILE_HEADER_SIZE {
        return Err(BmpError::Truncated {
            needed: BMP_FILE_HEADER_SIZE,
            available: buffer.len(),
        });
    }
    let magic = [buffer[0], buffer[1]];
    let bhdr = bmp_t::from_bytes(&buffer[2..BMP_FILE_HEADER_SIZE]);

    // bogus file header check (порядок как в C)
    if bhdr.reserved0 != 0 {
        return Err(BmpError::ReservedNonZero(bhdr.reserved0));
    }
    if bhdr.planes != 1 {
        return Err(BmpError::BadPlanes(bhdr.planes));
    }
    if magic != *b"BM" {
        return Err(BmpError::BadMagic(magic));
    }
    if bhdr.bitmap_header_size != BI_SIZE {
        return Err(BmpError::InvalidHeaderSize(bhdr.bitmap_header_size));
    }
    // bogus file size: только warn, загрузка продолжается
    let file_size_mismatch = bhdr.file_size as u64 != buffer.len() as u64;
    if bhdr.compression != BI_RGB {
        return Err(BmpError::UnsupportedCompression(bhdr.compression));
    }

    let bpp_bits = bhdr.bits_per_pixel;
    let width = bhdr.width;
    let height_abs = (bhdr.height as i64).abs();
    // Image_ValidSize(name): >8196 или <=0 -> false
    if width == 0
        || width > IMAGE_MAXWIDTH
        || height_abs == 0
        || height_abs > IMAGE_MAXHEIGHT as i64
    {
        return Err(BmpError::InvalidSize {
            width,
            height: bhdr.height as i64,
        });
    }
    let columns = width as usize;
    let rows = height_abs as usize;

    let mut flags: u32 = 0;
    // special hack for loading qfont: Q_strncmp("#XASH_SYSTEMFONT_001", name, 20)==0
    let name_bytes = name.as_bytes();
    let load_qfont = name_bytes.len() >= 20 && &name_bytes[..20] == b"#XASH_SYSTEMFONT_001";
    if load_qfont {
        flags |= IMAGE_HAS_ALPHA;
    }

    // Палитра: palette[256][4], занулена (Mem_Alloc / стек — см. шапку модуля).
    let mut palette = [0u8; 1024];
    let mut colors = bhdr.colors;
    let mut pos = BMP_FILE_HEADER_SIZE;
    if bpp_bits <= 8 {
        let cb_pal_bytes: usize = if colors == 0 {
            colors = 256;
            ((1usize << bpp_bits) * 4) as usize
        } else {
            (colors as usize)
                .checked_mul(4)
                .ok_or(BmpError::SizeOverflow)?
        };
        if cb_pal_bytes > palette.len() {
            return Err(BmpError::InvalidPaletteSize {
                colors,
                bytes: cb_pal_bytes,
            });
        }
        let end = pos.checked_add(cb_pal_bytes).ok_or(BmpError::SizeOverflow)?;
        let src = buffer.get(pos..end).ok_or(BmpError::Truncated {
            needed: end,
            available: buffer.len(),
        })?;
        palette[..cb_pal_bytes].copy_from_slice(src);
        pos = end;
    }

    if opts.overview_loading && bpp_bits == 8 {
        // convert green background into alpha-layer
        for i in 0..colors as usize {
            let base = i * 4;
            if palette[base] == 0 && palette[base + 1] == 255 && palette[base + 2] == 0 {
                palette[base] = 0;
                palette[base + 1] = 0;
                palette[base + 2] = 0;
                palette[base + 3] = 0;
                flags |= IMAGE_HAS_ALPHA;
            } else {
                palette[base + 3] = 255;
            }
        }
    }

    let (palette_out, pix_type, bpp): (Option<Vec<u8>>, pixformat_t, usize) =
        if opts.keep_8bit && bpp_bits == 8 {
            let mut pal = vec![0u8; 1024];
            for i in 0..colors as usize {
                // bmp have a reversed palette colors
                pal[i * 4] = palette[i * 4 + 2];
                pal[i * 4 + 1] = palette[i * 4 + 1];
                pal[i * 4 + 2] = palette[i * 4];
                pal[i * 4 + 3] = palette[i * 4 + 3];
            }
            flags |= IMAGE_HAS_COLOR;
            (Some(pal), pixformat_t::PF_INDEXED_32, 1)
        } else {
            (None, pixformat_t::PF_RGBA_32, 4)
        };

    let size = columns
        .checked_mul(rows)
        .and_then(|s| s.checked_mul(bpp))
        .ok_or(BmpError::SizeOverflow)?;
    let mut rgba = vec![0u8; size];

    // padSize: switch по bitsPerPixel точно как в C (для 32 и прочих — 0).
    let pad_size: usize = match bpp_bits {
        1 => ((32 - (width as usize % 32)) / 8) % 4,
        4 => ((8 - (width as usize % 8)) / 2) % 4,
        16 => (4 - ((columns * 2) % 4)) % 4,
        8 | 24 => {
            let bps = columns * (bpp_bits as usize >> 3);
            (4 - (bps % 4)) % 4
        }
        _ => 0,
    };

    let columns_i = columns as i64;
    // for (row = rows - 1; row >= 0; row--)
    for row in (0..rows).rev() {
        let mut pix = row * columns * bpp;
        let mut column: i64 = 0;
        while column < columns_i {
            let (mut red, mut green, mut blue): (u8, u8, u8) = (0, 0, 0);
            match bpp_bits {
                1 => {
                    let alpha = read_u8(buffer, &mut pos)?;
                    column -= 1; // ingnore main iterations (как в C)
                    let mut k: u8 = 128;
                    for _ in 0..8 {
                        let v = if alpha & k != 0 { 0xFF } else { 0x00 };
                        red = v;
                        green = v;
                        blue = v;
                        rgba[pix] = red;
                        rgba[pix + 1] = green;
                        rgba[pix + 2] = blue;
                        rgba[pix + 3] = 0x00;
                        pix += 4;
                        k >>= 1;
                        column += 1;
                        // C: `++column == columns` — off-by-one: после записи
                        // пикселя column равен его (0-based) индексу, поэтому
                        // равенство с columns наступает только после лишнего
                        // (columns+1)-го пикселя за строкой (на последней
                        // строке C — запись за буфер). Тормозим на последнем
                        // валидном пикселе; внешний `column += 1` ниже в C/Rust
                        // доводит счётчик до columns.
                        if column == columns_i - 1 {
                            break;
                        }
                    }
                }
                4 => {
                    let alpha = read_u8(buffer, &mut pos)?;
                    let (r, g, b) = write_4bpp_pixel(
                        &mut rgba,
                        &mut pix,
                        &palette,
                        (alpha >> 4) as usize,
                        load_qfont,
                    );
                    red = r;
                    green = g;
                    blue = b;
                    column += 1;
                    if column != columns_i {
                        let (r, g, b) = write_4bpp_pixel(
                            &mut rgba,
                            &mut pix,
                            &palette,
                            (alpha & 0x0F) as usize,
                            load_qfont,
                        );
                        red = r;
                        green = g;
                        blue = b;
                    }
                }
                8 => {
                    let pal_index = read_u8(buffer, &mut pos)? as usize;
                    red = palette[pal_index * 4 + 2];
                    green = palette[pal_index * 4 + 1];
                    blue = palette[pal_index * 4];
                    let alpha = palette[pal_index * 4 + 3];
                    if opts.keep_8bit {
                        rgba[pix] = pal_index as u8;
                        pix += 1;
                    } else {
                        rgba[pix] = red;
                        rgba[pix + 1] = green;
                        rgba[pix + 2] = blue;
                        rgba[pix + 3] = alpha;
                        pix += 4;
                    }
                }
                16 => {
                    let short_pixel = read_u16_le(buffer, &mut pos)?;
                    // Имена переменных и порядок записи — как в C byte-exact:
                    // сначала байт из старших 5 бит, потом средние, потом младшие.
                    blue = ((short_pixel & (31 << 10)) >> 7) as u8;
                    green = ((short_pixel & (31 << 5)) >> 2) as u8;
                    red = ((short_pixel & 31) << 3) as u8;
                    rgba[pix] = blue;
                    rgba[pix + 1] = green;
                    rgba[pix + 2] = red;
                    rgba[pix + 3] = 0xFF;
                    pix += 4;
                }
                24 => {
                    blue = read_u8(buffer, &mut pos)?;
                    green = read_u8(buffer, &mut pos)?;
                    red = read_u8(buffer, &mut pos)?;
                    rgba[pix] = red;
                    rgba[pix + 1] = green;
                    rgba[pix + 2] = blue;
                    rgba[pix + 3] = 0xFF;
                    pix += 4;
                }
                32 => {
                    blue = read_u8(buffer, &mut pos)?;
                    green = read_u8(buffer, &mut pos)?;
                    red = read_u8(buffer, &mut pos)?;
                    let alpha = read_u8(buffer, &mut pos)?;
                    rgba[pix] = red;
                    rgba[pix + 1] = green;
                    rgba[pix + 2] = blue;
                    rgba[pix + 3] = alpha;
                    pix += 4;
                    if alpha != 255 {
                        flags |= IMAGE_HAS_ALPHA;
                    }
                }
                _ => return Err(BmpError::UnsupportedBitsPerPixel(bpp_bits)),
            }
            if !opts.keep_8bit && (red != green || green != blue) {
                flags |= IMAGE_HAS_COLOR;
            }
            column += 1; // внешний for в C
        }
        pos += pad_size; // actual only for 4-bit bmps (комментарий из C)
    }

    // if (image.palette) Image_GetPaletteBMP(image.palette);
    let palette_bmp_installed = palette_out.is_some();

    Ok(LoadOutcome {
        image: RgbData {
            width: width as u16,
            height: rows as u16,
            pix_type,
            flags,
            palette: palette_out,
            buffer: rgba,
            size,
        },
        file_size_mismatch,
        palette_bmp_installed,
    })
}

/// C-имя той же функции (для удобного поиска при dedup).
#[allow(non_snake_case)]
pub fn Image_LoadBMP(
    name: &str,
    buffer: &[u8],
    opts: LoadOptions,
) -> Result<LoadOutcome, BmpError> {
    image_load_bmp(name, buffer, opts)
}

// ===================== запись =====================

fn encode_bmp(pix: &RgbData, clipboard: bool) -> Result<Vec<u8>, BmpError> {
    // bogus parameter check (после проверки существования файла — см. save_bmp)
    if pix.buffer.is_empty() {
        return Err(BmpError::EmptyBuffer);
    }

    let pixel_size: usize = match pix.pix_type {
        pixformat_t::PF_INDEXED_24 | pixformat_t::PF_INDEXED_32 => 1,
        pixformat_t::PF_RGB_24 => 3,
        pixformat_t::PF_RGBA_32 => 4,
        other => {
            return Err(BmpError::UnsupportedImageType {
                pix_type: other.code(),
                name: other.pf_desc_name(),
            })
        }
    };

    // biTrueWidth = ((pix->width + 3) & ~3)
    let bi_true_width = ((pix.width as u32 + 3) & !3u32);
    let cb_bmp_bits = (bi_true_width as usize)
        .checked_mul(pix.height as usize)
        .and_then(|v| v.checked_mul(pixel_size))
        .ok_or(BmpError::SizeOverflow)?;
    let cb_pal_bytes: usize = if pixel_size == 1 {
        256 * RgbQuad::SIZE
    } else {
        0
    };

    let file_size_total = BMP_FILE_HEADER_SIZE
        .checked_add(cb_pal_bytes)
        .and_then(|v| v.checked_add(cb_bmp_bits))
        .ok_or(BmpError::SizeOverflow)?;
    let file_size = u32::try_from(file_size_total).map_err(|_| BmpError::SizeOverflow)?;
    let bitmap_data_offset =
        u32::try_from(BMP_FILE_HEADER_SIZE + cb_pal_bytes).map_err(|_| BmpError::SizeOverflow)?;

    let bhdr = bmp_t {
        file_size,
        reserved0: 0,
        bitmap_data_offset,
        bitmap_header_size: BI_SIZE,
        width: bi_true_width,
        height: pix.height as i32,
        planes: 1,
        bits_per_pixel: (pixel_size * 8) as u16,
        compression: BI_RGB,
        bitmap_data_size: u32::try_from(cb_bmp_bits).map_err(|_| BmpError::SizeOverflow)?,
        h_res: 0,
        v_res: 0,
        colors: if pixel_size == 1 { 256 } else { 0 },
        important_colors: 0,
    };

    // Палитра: RGBQUAD из pix->palette (R,G,B[,A] -> B,G,R,Reserved).
    let mut palette_bytes: Vec<u8> = Vec::new();
    if pixel_size == 1 {
        let pal = pix.palette.as_ref().ok_or(BmpError::MissingPalette)?;
        let src_bpp = if pix.pix_type == pixformat_t::PF_INDEXED_32 {
            4
        } else {
            3
        };
        let needed = 256 * src_bpp;
        if pal.len() < needed {
            return Err(BmpError::BufferTooSmall {
                needed,
                available: pal.len(),
            });
        }
        palette_bytes.reserve(cb_pal_bytes);
        for i in 0..256 {
            let src = i * src_bpp;
            let entry = RgbQuad {
                rgb_blue: pal[src + 2],
                rgb_green: pal[src + 1],
                rgb_red: pal[src],
                rgb_reserved: if pix.pix_type == pixformat_t::PF_INDEXED_32 {
                    pal[src + 3]
                } else {
                    0
                },
            };
            palette_bytes.extend_from_slice(&entry.to_bytes());
        }
    }

    // Пиксельные данные: Mem_Alloc зануляет, паддинг справа — нули.
    let src_needed = (pix.width as usize)
        .checked_mul(pix.height as usize)
        .and_then(|v| v.checked_mul(pixel_size))
        .ok_or(BmpError::SizeOverflow)?;
    if pix.buffer.len() < src_needed {
        return Err(BmpError::BufferTooSmall {
            needed: src_needed,
            available: pix.buffer.len(),
        });
    }
    let mut bits = vec![0u8; cb_bmp_bits];
    let src_stride = pix.width as usize * pixel_size;
    for y in 0..pix.height as usize {
        // i = (height - 1 - y) * width(с паддингом) — строки снизу вверх
        let row_start = (pix.height as usize - 1 - y) * bi_true_width as usize;
        for x in 0..pix.width as usize {
            let src = y * src_stride + x * pixel_size;
            let i = row_start + x;
            if pixel_size == 1 {
                bits[i] = pix.buffer[src];
            } else {
                bits[i * pixel_size] = pix.buffer[src + 2];
                bits[i * pixel_size + 1] = pix.buffer[src + 1];
                bits[i * pixel_size + 2] = pix.buffer[src];
                if pixel_size == 4 {
                    bits[i * pixel_size + 3] = pix.buffer[src + 3];
                }
            }
        }
    }

    let mut out: Vec<u8> = Vec::new();
    if clipboard {
        // C: memcpy(clipbuf, (byte*)&bhdr + (sizeof(bmp_t)-BI_SIZE), BI_SIZE)
        // — только BITMAPINFOHEADER с байта bitmapHeaderSize.
        out.extend_from_slice(&bhdr.to_bytes_le()[(BMP_T_SIZE - BI_SIZE as usize)..]);
    } else {
        out.extend_from_slice(b"BM");
        out.extend_from_slice(&bhdr.to_bytes_le());
    }
    out.extend_from_slice(&palette_bytes);
    out.extend_from_slice(&bits);
    Ok(out)
}

/// Порт `Image_SaveBMP` в байты (без ФС и буфера обмена — это у вызывающего).
pub fn save_bmp(_name: &str, pix: &RgbData, opts: SaveOptions) -> Result<SaveOutput, BmpError> {
    // FS_FileExists(name,false) && !IL_ALLOW_OVERWRITE && !host.write_to_clipboard
    if opts.file_exists && !opts.allow_overwrite && !opts.write_to_clipboard {
        return Err(BmpError::AlreadyExists);
    }
    let bytes = encode_bmp(pix, opts.write_to_clipboard)?;
    Ok(if opts.write_to_clipboard {
        SaveOutput::Clipboard(bytes)
    } else {
        SaveOutput::File(bytes)
    })
}

/// C-имя той же функции (для удобного поиска при dedup).
#[allow(non_snake_case)]
pub fn Image_SaveBMP(
    name: &str,
    pix: &RgbData,
    opts: SaveOptions,
) -> Result<SaveOutput, BmpError> {
    save_bmp(name, pix, opts)
}

/// Удобная обёртка: сразу байты файла (без проверки существования).
pub fn save_bmp_to_bytes(pix: &RgbData) -> Result<Vec<u8>, BmpError> {
    encode_bmp(pix, false)
}

/// Удобная обёртка: байты для буфера обмена (как ветка clipboard в C).
pub fn save_bmp_clipboard_bytes(pix: &RgbData) -> Result<Vec<u8>, BmpError> {
    encode_bmp(pix, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put_u32(b: &mut [u8], off: usize, v: u32) {
        b[off..off + 4].copy_from_slice(&v.to_le_bytes());
    }
    fn put_u16(b: &mut [u8], off: usize, v: u16) {
        b[off..off + 2].copy_from_slice(&v.to_le_bytes());
    }
    fn put_i32(b: &mut [u8], off: usize, v: i32) {
        b[off..off + 4].copy_from_slice(&v.to_le_bytes());
    }

    /// Собирает валидный BMP: поле bitmapDataOffset честное, но загрузчик
    /// его игнорирует и читает сразу за палитрой (как C).
    fn build_bmp(
        width: u32,
        height: i32,
        bpp: u16,
        colors: u32,
        palette: &[u8],
        pixels: &[u8],
    ) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(b"BM");
        let bhdr = bmp_t {
            file_size: (54 + palette.len() + pixels.len()) as u32,
            reserved0: 0,
            bitmap_data_offset: (54 + palette.len()) as u32,
            bitmap_header_size: BI_SIZE,
            width,
            height,
            planes: 1,
            bits_per_pixel: bpp,
            compression: BI_RGB,
            bitmap_data_size: pixels.len() as u32,
            h_res: 0,
            v_res: 0,
            colors,
            important_colors: 0,
        };
        out.extend_from_slice(&bhdr.to_bytes_le());
        out.extend_from_slice(palette);
        out.extend_from_slice(pixels);
        out
    }

    fn palette_entry(b: u8, g: u8, r: u8, a: u8) -> [u8; 4] {
        [b, g, r, a]
    }

    // ---------- LOAD ----------

    #[test]
    fn load_24bpp_bottom_up_and_color() {
        // Верхний ряд изображения: (255,0,0) (0,255,0); нижний: (0,0,255) (10,20,30)
        // В файле строки снизу вверх, каждый пиксель B,G,R + pad 2 байта (w=2: 6 -> 8)
        let file_row_bottom = [255, 0, 0, 30, 20, 10, 0, 0];
        let file_row_top = [0, 0, 255, 0, 255, 0, 0, 0];
        let mut px = Vec::new();
        px.extend_from_slice(&file_row_bottom);
        px.extend_from_slice(&file_row_top);
        let data = build_bmp(2, 2, 24, 0, &[], &px);
        let out = image_load_bmp("x.bmp", &data, LoadOptions::default()).unwrap();
        assert!(!out.file_size_mismatch);
        assert_eq!((out.image.width, out.image.height), (2, 2));
        assert_eq!(out.image.pix_type, pixformat_t::PF_RGBA_32);
        assert_eq!(
            out.image.buffer,
            vec![
                255, 0, 0, 255, 0, 255, 0, 255, // верх
                0, 0, 255, 255, 10, 20, 30, 255, // низ
            ]
        );
        assert!(out.image.flags & IMAGE_HAS_COLOR != 0);
        assert!(out.image.flags & IMAGE_HAS_ALPHA == 0);
        assert!(!out.palette_bmp_installed);
    }

    #[test]
    fn load_24bpp_file_size_mismatch_only_warns() {
        let mut data = build_bmp(1, 1, 24, 0, &[], &[1, 2, 3, 0]);
        put_u32(&mut data, 2, 999); // fileSize врёт (splash.bmp в C)
        let out = image_load_bmp("splash.bmp", &data, LoadOptions::default()).unwrap();
        assert!(out.file_size_mismatch);
        assert_eq!(out.image.buffer, vec![3, 2, 1, 255]);
    }

    #[test]
    fn load_negative_height_abs_and_offset_ignored() {
        let mut data = build_bmp(1, -1, 24, 0, &[], &[7, 8, 9, 0]);
        put_u32(&mut data, 10, 12345); // bitmapDataOffset игнорируется в C
        let out = image_load_bmp("x.bmp", &data, LoadOptions::default()).unwrap();
        assert_eq!(out.image.height, 1);
        assert_eq!(out.image.buffer, vec![9, 8, 7, 255]);
    }

    #[test]
    fn load_32bpp_alpha_flag() {
        let mut px = Vec::new();
        px.extend_from_slice(&[10, 20, 30, 255]); // alpha==255 -> флага нет
        px.extend_from_slice(&[40, 50, 60, 128]); // alpha!=255 -> флаг
        let data = build_bmp(2, 1, 32, 0, &[], &px);
        let out = image_load_bmp("x.bmp", &data, LoadOptions::default()).unwrap();
        assert_eq!(out.image.buffer, vec![30, 20, 10, 255, 60, 50, 40, 128]);
        assert!(out.image.flags & IMAGE_HAS_ALPHA != 0);
    }

    #[test]
    fn load_16bpp_byte_exact() {
        // sp=0xFFFF: старшие5->248, средн5->248, младш5->248; sp=0x7C00 (только старшие)
        let mut px = Vec::new();
        px.extend_from_slice(&0xFFFFu16.to_le_bytes());
        px.extend_from_slice(&0x7C00u16.to_le_bytes());
        // w=2, строка 4 байта, pad 0
        let data = build_bmp(2, 1, 16, 0, &[], &px);
        let out = image_load_bmp("x.bmp", &data, LoadOptions::default()).unwrap();
        // Порядок записи как в C: blueVar(старшие), greenVar, redVar(младшие), 0xFF
        assert_eq!(out.image.buffer, vec![248, 248, 248, 255, 248, 0, 0, 255]);
    }

    #[test]
    fn load_16bpp_odd_width_pad() {
        // w=1: строка 2 байта + pad 2
        let mut px = Vec::new();
        px.extend_from_slice(&0x001Fu16.to_le_bytes()); // только младшие 5 бит
        px.extend_from_slice(&[0, 0]); // pad
        let data = build_bmp(1, 1, 16, 0, &[], &px);
        let out = image_load_bmp("x.bmp", &data, LoadOptions::default()).unwrap();
        assert_eq!(out.image.buffer, vec![0, 0, 248, 255]);
    }

    #[test]
    fn load_8bpp_palette_expanded() {
        let mut pal = vec![0u8; 1024];
        pal[5 * 4..5 * 4 + 4].copy_from_slice(&palette_entry(1, 2, 3, 4)); // B,G,R,A
        // w=3: индексы 5,5,0 + pad 1
        let data = build_bmp(3, 1, 8, 256, &pal, &[5, 5, 0, 0]);
        let out = image_load_bmp("x.bmp", &data, LoadOptions::default()).unwrap();
        assert_eq!(
            out.image.buffer,
            vec![3, 2, 1, 4, 3, 2, 1, 4, 0, 0, 0, 0]
        );
        assert!(out.image.flags & IMAGE_HAS_COLOR != 0);
        assert!(out.image.palette.is_none());
    }

    #[test]
    fn load_8bpp_keep_8bit() {
        let mut pal = vec![0u8; 1024];
        pal[5 * 4..5 * 4 + 4].copy_from_slice(&palette_entry(1, 2, 3, 4));
        let data = build_bmp(2, 1, 8, 256, &pal, &[5, 0]);
        let opts = LoadOptions {
            keep_8bit: true,
            overview_loading: false,
        };
        let out = image_load_bmp("x.bmp", &data, opts).unwrap();
        assert_eq!(out.image.pix_type, pixformat_t::PF_INDEXED_32);
        assert_eq!(out.image.buffer, vec![5, 0]);
        let p = out.image.palette.clone().unwrap();
        assert_eq!(p.len(), 1024);
        assert_eq!(&p[5 * 4..5 * 4 + 4], &[3, 2, 1, 4]); // R,G,B,A
        assert!(out.image.flags & IMAGE_HAS_COLOR != 0);
        assert!(out.palette_bmp_installed);
    }

    #[test]
    fn load_8bpp_colors_zero_means_256() {
        let mut pal = vec![0u8; 1024];
        pal[9 * 4..9 * 4 + 4].copy_from_slice(&palette_entry(90, 91, 92, 93));
        let data = build_bmp(1, 1, 8, 0, &pal, &[9, 0, 0, 0]);
        let out = image_load_bmp("x.bmp", &data, LoadOptions::default()).unwrap();
        assert_eq!(out.image.buffer, vec![92, 91, 90, 93]);
    }

    #[test]
    fn load_4bpp_two_pixels_per_byte_and_pad() {
        // Палитра из 16 записей (colors==0 -> (1<<4)*4=64 байта)
        let mut pal = Vec::new();
        for i in 0..16u8 {
            pal.extend_from_slice(&palette_entry(i, i + 1, i + 2, 200 + i));
        }
        // w=3 -> 2 байта в строке + pad 2. Байт 0x12 -> индексы 1,2; байт 0x30 -> 3
        let data = build_bmp(3, 1, 4, 0, &pal, &[0x12, 0x30, 0, 0]);
        let out = image_load_bmp("x.bmp", &data, LoadOptions::default()).unwrap();
        assert_eq!(
            out.image.buffer,
            vec![
                3, 2, 1, 201, // idx1: R=pal[2]=3...
                4, 3, 2, 202, // idx2
                5, 4, 3, 203, // idx3
            ]
        );
    }

    #[test]
    fn load_1bpp_bits() {
        // w=10: байт 0b10100000 -> пиксели FF,00,FF; второй байт 0b11000000 -> FF,FF,...
        // pad: ((32-10)/8)%4 = 2; строка = 2 байта данных + 2 pad
        let data = build_bmp(10, 1, 1, 0, &[0u8; 8], &[0xA0, 0xC0, 0, 0]);
        let out = image_load_bmp("x.bmp", &data, LoadOptions::default()).unwrap();
        let expect_bits = [1, 0, 1, 0, 0, 0, 0, 0, 1, 1];
        let mut expect = Vec::new();
        for b in expect_bits {
            let v = if b == 1 { 0xFF } else { 0x00 };
            expect.extend_from_slice(&[v, v, v, 0x00]); // alpha именно 0 в C
        }
        assert_eq!(out.image.buffer, expect);
        // серый: HAS_COLOR не ставится, HAS_ALPHA тоже не ставится (как в C)
        assert_eq!(out.image.flags & (IMAGE_HAS_COLOR | IMAGE_HAS_ALPHA), 0);
    }

    #[test]
    fn load_qfont_4bpp() {
        let mut pal = Vec::new();
        for i in 0..16u8 {
            pal.extend_from_slice(&palette_entry(i, i + 1, i + 2, 200 + i));
        }
        let data = build_bmp(2, 1, 4, 0, &pal, &[0x12]);
        let out =
            image_load_bmp("#XASH_SYSTEMFONT_001", &data, LoadOptions::default()).unwrap();
        // qfont: RGB=255 белый, alpha = palette[idx][2] (R-палитры)
        assert_eq!(out.image.buffer, vec![255, 255, 255, 3, 255, 255, 255, 4]);
        assert!(out.image.flags & IMAGE_HAS_ALPHA != 0);
        // тот же файл под обычным именем — обычная палитра
        let out2 = image_load_bmp("font.bmp", &data, LoadOptions::default()).unwrap();
        assert_eq!(
            out2.image.buffer,
            vec![3, 2, 1, 201, 4, 3, 2, 202]
        );
    }

    #[test]
    fn load_overview_green_to_alpha() {
        let mut pal = vec![0u8; 1024];
        pal[0..4].copy_from_slice(&palette_entry(0, 255, 0, 77)); // B=0,G=255,R=0
        pal[4..8].copy_from_slice(&palette_entry(1, 2, 3, 77));
        let data = build_bmp(2, 1, 8, 256, &pal, &[0, 1]);
        let opts = LoadOptions {
            keep_8bit: false,
            overview_loading: true,
        };
        let out = image_load_bmp("x.bmp", &data, opts).unwrap();
        assert_eq!(out.image.buffer, vec![0, 0, 0, 0, 3, 2, 1, 255]);
        assert!(out.image.flags & IMAGE_HAS_ALPHA != 0);
    }

    #[test]
    fn load_errors() {
        let good = build_bmp(1, 1, 24, 0, &[], &[1, 2, 3, 0]);

        assert_eq!(
            image_load_bmp("x", &good[..51], LoadOptions::default()),
            Err(BmpError::TooSmall {
                needed: 52,
                available: 51
            })
        );
        // 52..53 байта: заголовок C читает, дальше — OOB; у нас Truncated
        assert!(matches!(
            image_load_bmp("x", &good[..53], LoadOptions::default()),
            Err(BmpError::Truncated { .. })
        ));
        // обрезанные пиксели
        assert!(matches!(
            image_load_bmp("x", &good[..55], LoadOptions::default()),
            Err(BmpError::Truncated { .. })
        ));

        let mut d = good.clone();
        put_u32(&mut d, 6, 1); // reserved0
        assert_eq!(
            image_load_bmp("x", &d, LoadOptions::default()),
            Err(BmpError::ReservedNonZero(1))
        );
        let mut d = good.clone();
        put_u16(&mut d, 26, 2); // planes
        assert_eq!(
            image_load_bmp("x", &d, LoadOptions::default()),
            Err(BmpError::BadPlanes(2))
        );
        let mut d = good.clone();
        d[0] = b'Z';
        assert_eq!(
            image_load_bmp("x", &d, LoadOptions::default()),
            Err(BmpError::BadMagic([b'Z', b'M']))
        );
        let mut d = good.clone();
        put_u32(&mut d, 14, 108); // bitmapHeaderSize != 0x28
        assert_eq!(
            image_load_bmp("x", &d, LoadOptions::default()),
            Err(BmpError::InvalidHeaderSize(108))
        );
        let mut d = good.clone();
        put_u32(&mut d, 30, 1); // compression != BI_RGB
        assert_eq!(
            image_load_bmp("x", &d, LoadOptions::default()),
            Err(BmpError::UnsupportedCompression(1))
        );
        let mut d = good.clone();
        put_u32(&mut d, 18, 8197); // width > IMAGE_MAXWIDTH
        assert_eq!(
            image_load_bmp("x", &d, LoadOptions::default()),
            Err(BmpError::InvalidSize {
                width: 8197,
                height: 1
            })
        );
        let mut d = good.clone();
        put_i32(&mut d, 22, 0);
        assert!(matches!(
            image_load_bmp("x", &d, LoadOptions::default()),
            Err(BmpError::InvalidSize { .. })
        ));
        let d = build_bmp(1, 1, 2, 0, &[0u8; 16], &[0, 0, 0, 0]); // bpp=2 не поддержан
        assert_eq!(
            image_load_bmp("x", &d, LoadOptions::default()),
            Err(BmpError::UnsupportedBitsPerPixel(2))
        );
    }

    // ---------- SAVE ----------

    #[test]
    fn save_rgba32_file_bytes_and_roundtrip() {
        // 2x2 RGBA, биTrueWidth=4 -> pad-пиксели нули справа
        let pix = RgbData::new(
            2,
            2,
            pixformat_t::PF_RGBA_32,
            None,
            vec![
                255, 0, 0, 255, 0, 255, 0, 128, // top
                0, 0, 255, 255, 10, 20, 30, 40, // bottom
            ],
        );
        let bytes = save_bmp_to_bytes(&pix).unwrap();
        assert_eq!(&bytes[0..2], b"BM");
        let bhdr = bmp_t::from_bytes(&bytes[2..54]);
        assert_eq!(bhdr.file_size as usize, bytes.len());
        assert_eq!(bhdr.bitmap_data_offset, 54);
        assert_eq!(bhdr.bitmap_header_size, 40);
        assert_eq!(bhdr.width, 4); // biTrueWidth
        assert_eq!(bhdr.height, 2);
        assert_eq!(bhdr.planes, 1);
        assert_eq!(bhdr.bits_per_pixel, 32);
        assert_eq!(bhdr.bitmap_data_size, 4 * 2 * 4);
        assert_eq!(bhdr.colors, 0);
        // биты: нижний ряд первым, B,G,R,A, паддинг-пиксели 0
        assert_eq!(
            &bytes[54..],
            &[
                255, 0, 0, 255, 30, 20, 10, 40, 0, 0, 0, 0, 0, 0, 0, 0, // bottom + pad
                0, 0, 255, 255, 0, 255, 0, 128, 0, 0, 0, 0, 0, 0, 0, 0, // top + pad
            ]
        );
        // roundtrip через load даёт ширину 4 (с паддингом) — как в C
        let loaded = image_load_bmp("x.bmp", &bytes, LoadOptions::default()).unwrap();
        assert_eq!(loaded.image.width, 4);
        assert_eq!(&loaded.image.buffer[0..4], &[255, 0, 0, 255]); // top-left исходника
    }

    #[test]
    fn save_rgb24_swaps_rb() {
        let pix = RgbData::new(1, 1, pixformat_t::PF_RGB_24, None, vec![1, 2, 3]);
        let bytes = save_bmp_to_bytes(&pix).unwrap();
        let bhdr = bmp_t::from_bytes(&bytes[2..54]);
        assert_eq!(bhdr.bits_per_pixel, 24);
        assert_eq!(bhdr.width, 4); // biTrueWidth
        assert_eq!(bhdr.bitmap_data_size, 4 * 1 * 3);
        assert_eq!(&bytes[54..], &[3, 2, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    }

    #[test]
    fn save_indexed32_and_24_palette() {
        // INDEXED_32: палитра R,G,B,A -> файл B,G,R,A
        let mut pal32 = vec![0u8; 1024];
        pal32[7 * 4..7 * 4 + 4].copy_from_slice(&[11, 22, 33, 44]);
        let pix = RgbData::new(
            2,
            1,
            pixformat_t::PF_INDEXED_32,
            Some(pal32),
            vec![7, 0],
        );
        let bytes = save_bmp_to_bytes(&pix).unwrap();
        let bhdr = bmp_t::from_bytes(&bytes[2..54]);
        assert_eq!(bhdr.bits_per_pixel, 8);
        assert_eq!(bhdr.colors, 256);
        assert_eq!(bhdr.bitmap_data_offset, 54 + 1024);
        assert_eq!(&bytes[54 + 7 * 4..54 + 7 * 4 + 4], &[33, 22, 11, 44]);
        // биты: w=2 -> biTrueWidth=4, cb=4*1*1, значения [7,0,0,0]
        assert_eq!(&bytes[54 + 1024..], &[7, 0, 0, 0]);

        // INDEXED_24: reserved = 0
        let mut pal24 = vec![0u8; 768];
        pal24[3..6].copy_from_slice(&[1, 2, 3]);
        let pix = RgbData::new(1, 1, pixformat_t::PF_INDEXED_24, Some(pal24), vec![1]);
        let bytes = save_bmp_to_bytes(&pix).unwrap();
        assert_eq!(&bytes[54 + 4..54 + 8], &[3, 2, 1, 0]);
    }

    #[test]
    fn save_clipboard_has_no_file_header() {
        let pix = RgbData::new(1, 1, pixformat_t::PF_RGB_24, None, vec![9, 8, 7]);
        let clip = save_bmp_clipboard_bytes(&pix).unwrap();
        // начинается с bitmapHeaderSize=40, без "BM" и первых 12 байт bmp_t
        assert_eq!(&clip[0..4], &40u32.to_le_bytes());
        assert_eq!(clip.len(), 40 + 4 * 1 * 3);
        assert_eq!(&clip[40..], &[7, 8, 9, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    }

    #[test]
    fn save_guards() {
        let pix = RgbData::new(1, 1, pixformat_t::PF_RGBA_32, None, vec![0, 0, 0, 255]);
        // файл существует, перезапись запрещена -> false как в C
        assert_eq!(
            save_bmp(
                "x.bmp",
                &pix,
                SaveOptions {
                    allow_overwrite: false,
                    write_to_clipboard: false,
                    file_exists: true
                }
            ),
            Err(BmpError::AlreadyExists)
        );
        // но в clipboard-ветке тот же файл не мешает
        assert!(save_bmp(
            "x.bmp",
            &pix,
            SaveOptions {
                allow_overwrite: false,
                write_to_clipboard: true,
                file_exists: true
            }
        )
        .is_ok());
        // пустой буфер
        let empty = RgbData::new(1, 1, pixformat_t::PF_RGBA_32, None, vec![]);
        assert_eq!(save_bmp_to_bytes(&empty), Err(BmpError::EmptyBuffer));
        // неподдерживаемый тип (имя из PFDesc)
        let dxt = RgbData::new(1, 1, pixformat_t::PF_DXT1, None, vec![1, 2, 3, 4]);
        assert_eq!(
            save_bmp_to_bytes(&dxt),
            Err(BmpError::UnsupportedImageType {
                pix_type: pixformat_t::PF_DXT1.code(),
                name: Some("DXT 1")
            })
        );
        // индексированный без палитры / с короткой палитрой
        let nopal = RgbData::new(1, 1, pixformat_t::PF_INDEXED_32, None, vec![0]);
        assert_eq!(save_bmp_to_bytes(&nopal), Err(BmpError::MissingPalette));
        let shortpal = RgbData::new(
            1,
            1,
            pixformat_t::PF_INDEXED_24,
            Some(vec![0u8; 10]),
            vec![0],
        );
        assert_eq!(
            save_bmp_to_bytes(&shortpal),
            Err(BmpError::BufferTooSmall {
                needed: 768,
                available: 10
            })
        );
        // короткий буфер пикселей
        let shortbuf = RgbData::new(2, 2, pixformat_t::PF_RGBA_32, None, vec![0; 4]);
        assert_eq!(
            save_bmp_to_bytes(&shortbuf),
            Err(BmpError::BufferTooSmall {
                needed: 16,
                available: 4
            })
        );
    }

    #[test]
    fn bmp_t_layout_roundtrip() {
        let h = bmp_t {
            file_size: 54,
            reserved0: 0,
            bitmap_data_offset: 54,
            bitmap_header_size: 40,
            width: 3,
            height: -2,
            planes: 1,
            bits_per_pixel: 24,
            compression: 0,
            bitmap_data_size: 24,
            h_res: 1,
            v_res: 2,
            colors: 3,
            important_colors: 4,
        };
        assert_eq!(bmp_t::from_bytes(&h.to_bytes_le()), h);
        assert_eq!(h.to_bytes_le().len(), 52);
    }
}
