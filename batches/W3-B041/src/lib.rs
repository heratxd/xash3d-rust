//! Порт `xash3d/engine/common/imagelib/img_dds.c` (DDS-загрузчик).
//!
//! DECODER: как и в C, данные только валидируются и копируются (BCn не
//! распаковывается в RGBA — это делает GL-путь движка при `IMAGE_DDS_FORMAT`);
//! REAL здесь: парсинг заголовка, классификация `FourCC`/некомпресс-форматов,
//! расчёт размеров (в т.ч. мипы/кубемапы/объём), проверка альфы DXT3/DXT5
//! (бит-в-бит логика C, включая её quirks) и копирование payload'а.
//!
//! Типы imagelib (`dds_t`, `pixformat_t`, флаги `IMAGE_*`/`IL_*`) объявлены
//! локально — **dedup** при интеграции заменить общими.

#![forbid(unsafe_code)]

// ---- Константы из imagelib.h / common.h (dedup) ----

pub const DDSHEADER: u32 = (' ' as u32) << 24 | ('S' as u32) << 16 | ('D' as u32) << 8 | 'D' as u32;
/// `sizeof(dds_t)`
pub const DDS_SIZE: usize = 128;
/// `sizeof(dds_t) - sizeof(uint)`
pub const DDS_HEADER_DW_SIZE: u32 = 124;
/// `sizeof(dds_pixf_t)`
pub const DDS_PIXF_SIZE: u32 = 32;

pub const TYPE_DXT1: u32 = ('1' as u32) << 24 | ('T' as u32) << 16 | ('X' as u32) << 8 | 'D' as u32;
pub const TYPE_DXT2: u32 = ('2' as u32) << 24 | ('T' as u32) << 16 | ('X' as u32) << 8 | 'D' as u32;
pub const TYPE_DXT3: u32 = ('3' as u32) << 24 | ('T' as u32) << 16 | ('X' as u32) << 8 | 'D' as u32;
pub const TYPE_DXT4: u32 = ('4' as u32) << 24 | ('T' as u32) << 16 | ('X' as u32) << 8 | 'D' as u32;
pub const TYPE_DXT5: u32 = ('5' as u32) << 24 | ('T' as u32) << 16 | ('X' as u32) << 8 | 'D' as u32;

// dwFlags1 (header)
pub const DDS_CAPS: u32 = 0x0000_0001;
pub const DDS_HEIGHT: u32 = 0x0000_0002;
pub const DDS_WIDTH: u32 = 0x0000_0004;
pub const DDS_PITCH: u32 = 0x0000_0008;
pub const DDS_PIXELFORMAT: u32 = 0x0000_1000;
pub const DDS_MIPMAPCOUNT: u32 = 0x0002_0000;
pub const DDS_LINEARSIZE: u32 = 0x0008_0000;
pub const DDS_DEPTH: u32 = 0x0080_0000;

// dwFlags2 (pixel format)
pub const DDS_ALPHAPIXELS: u32 = 0x0000_0001;
pub const DDS_ALPHA: u32 = 0x0000_0002;
pub const DDS_FOURCC: u32 = 0x0000_0004;
pub const DDS_RGB: u32 = 0x0000_0040;
pub const DDS_RGBA: u32 = 0x0000_0041;
pub const DDS_LUMINANCE: u32 = 0x0002_0000;
pub const DDS_DUDV: u32 = 0x0008_0000;

// dwCaps1
pub const DDS_COMPLEX: u32 = 0x0000_0008;
pub const DDS_TEXTURE: u32 = 0x0000_1000;
pub const DDS_MIPMAP: u32 = 0x0040_0000;

// dwCaps2
pub const DDS_CUBEMAP: u32 = 0x0000_0200;
pub const DDS_VOLUME: u32 = 0x0020_0000;

/// IMAGE_MAXWIDTH / IMAGE_MAXHEIGHT (imagelib.h)
pub const IMAGE_MAX_WIDTH: u32 = 8196;
pub const IMAGE_MAX_HEIGHT: u32 = 8196;

// ---- pixformat_t (common.h, dedup) ----

pub const PF_UNKNOWN: u32 = 0;
pub const PF_INDEXED_24: u32 = 1;
pub const PF_INDEXED_32: u32 = 2;
pub const PF_RGBA_32: u32 = 3;
pub const PF_BGRA_32: u32 = 4;
pub const PF_RGB_24: u32 = 5;
pub const PF_BGR_24: u32 = 6;
pub const PF_DXT1: u32 = 7;
pub const PF_DXT3: u32 = 8;
pub const PF_DXT5: u32 = 9;
pub const PF_TOTALCOUNT: u32 = 10;

/// IL_DDS_HARDWARE = BIT(4)
pub const IL_DDS_HARDWARE: u32 = 1 << 4;

// DXT_ENCODE_* (common.h, dedup)
pub const DXT_ENCODE_DEFAULT: u16 = 0;
pub const DXT_ENCODE_COLOR_YCOCG: u16 = 0x1A01;
pub const DXT_ENCODE_ALPHA_1BIT: u16 = 0x1A02;
pub const DXT_ENCODE_ALPHA_8BIT: u16 = 0x1A03;
pub const DXT_ENCODE_ALPHA_SDF: u16 = 0x1A04;
pub const DXT_ENCODE_NORMAL_AG_ORTHO: u16 = 0x1A05;
pub const DXT_ENCODE_NORMAL_AG_STEREO: u16 = 0x1A06;
pub const DXT_ENCODE_NORMAL_AG_PARABOLOID: u16 = 0x1A07;
pub const DXT_ENCODE_NORMAL_AG_QUARTIC: u16 = 0x1A08;
pub const DXT_ENCODE_NORMAL_AG_AZIMUTHAL: u16 = 0x1A09;

// IMAGE_* flags (common.h, dedup)
pub const IMAGE_CUBEMAP: u32 = 1 << 0;
pub const IMAGE_HAS_ALPHA: u32 = 1 << 1;
pub const IMAGE_HAS_COLOR: u32 = 1 << 2;
pub const IMAGE_DDS_FORMAT: u32 = 1 << 7;

// ---- Заголовок DDS (imagelib.h: dds_pixf_t / dds_caps_t / dds_t; dedup) ----

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DdsPixf {
    pub dw_size: u32,
    pub dw_flags: u32,
    pub dw_four_cc: u32,
    pub dw_rgb_bit_count: u32,
    pub dw_r_bit_mask: u32,
    pub dw_g_bit_mask: u32,
    pub dw_b_bit_mask: u32,
    pub dw_a_bit_mask: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DdsCaps {
    pub dw_caps1: u32,
    pub dw_caps2: u32,
    pub dw_caps3: u32,
    pub dw_caps4: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DdsHeader {
    pub dw_ident: u32,
    pub dw_size: u32,
    pub dw_flags: u32,
    pub dw_height: u32,
    pub dw_width: u32,
    pub dw_linear_size: u32,
    pub dw_depth: u32,
    pub dw_mip_map_count: u32,
    pub dw_alpha_bit_depth: u32,
    pub dw_reserved1: [u32; 10],
    pub ds_pixel_format: DdsPixf,
    pub ds_caps: DdsCaps,
    pub dw_texture_stage: u32,
}

fn rd_u32(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

impl DdsHeader {
    /// Распарсить первые 128 байт (LE, порядок полей `dds_t`). `None` если
    /// буфер короче 128 байт (в C — `filesize < sizeof(dds_t)` → отказ).
    pub fn parse(buffer: &[u8]) -> Option<Self> {
        if buffer.len() < DDS_SIZE {
            return None;
        }
        let mut reserved = [0u32; 10];
        for (i, r) in reserved.iter_mut().enumerate() {
            *r = rd_u32(buffer, 36 + i * 4);
        }
        Some(Self {
            dw_ident: rd_u32(buffer, 0),
            dw_size: rd_u32(buffer, 4),
            dw_flags: rd_u32(buffer, 8),
            dw_height: rd_u32(buffer, 12),
            dw_width: rd_u32(buffer, 16),
            dw_linear_size: rd_u32(buffer, 20),
            dw_depth: rd_u32(buffer, 24),
            dw_mip_map_count: rd_u32(buffer, 28),
            dw_alpha_bit_depth: rd_u32(buffer, 32),
            dw_reserved1: reserved,
            ds_pixel_format: DdsPixf {
                dw_size: rd_u32(buffer, 76),
                dw_flags: rd_u32(buffer, 80),
                dw_four_cc: rd_u32(buffer, 84),
                dw_rgb_bit_count: rd_u32(buffer, 88),
                dw_r_bit_mask: rd_u32(buffer, 92),
                dw_g_bit_mask: rd_u32(buffer, 96),
                dw_b_bit_mask: rd_u32(buffer, 100),
                dw_a_bit_mask: rd_u32(buffer, 104),
            },
            ds_caps: DdsCaps {
                dw_caps1: rd_u32(buffer, 108),
                dw_caps2: rd_u32(buffer, 112),
                dw_caps3: rd_u32(buffer, 116),
                dw_caps4: rd_u32(buffer, 120),
            },
            dw_texture_stage: rd_u32(buffer, 124),
        })
    }
}

/// Подмножество глобального `image` (imglib_t), нужное этому файлу — **dedup**.
///
/// В C говорящий код сидит на глобальной `image`, и `Image_LoadDDS` её НЕ
/// сбрасывает (ответственность вызывающего `Image_Load`/`Image_Reset`);
/// здесь — свежий `Default` на каждый вызов = предполагаемое состояние
/// после сброса.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ImageState {
    pub width: u16,
    pub height: u16,
    pub depth: u16,
    pub num_mips: u8,
    pub encode: u16,
    pub ty: u32,
    pub flags: u32,
    pub size: usize,
}

/// Результат успешной загрузки: (мутированный) заголовок + состояние + payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadedDds {
    pub header: DdsHeader,
    pub image: ImageState,
    pub data: Vec<u8>,
}

/// Объединение `force_flags | cmd_flags` для `Image_CheckFlag`.
pub fn image_check_flag(flags: u32, bit: u32) -> bool {
    flags & bit != 0
}

/// `Image_ValidSize` применительно к уже усечённым `u16` размерам:
/// `>8196 || <=0` (для unsigned `<=0` ≡ `==0`).
pub fn image_valid_size(image: &ImageState) -> bool {
    !(image.width as u32 > IMAGE_MAX_WIDTH
        || image.height as u32 > IMAGE_MAX_HEIGHT
        || image.width == 0
        || image.height == 0)
}

fn block_at(fin: &[u8], pos: usize) -> Option<&[u8]> {
    fin.get(pos..pos + 16)
}

/// `Image_CheckDXT3Alpha`: анализ квадов 4x4 (альфа-блок 8 байт + цвет 8 байт).
///
/// Quirk C сохранён дословно: проверяется `sAlpha == 0` (всё ещё не
/// сдвинутое слово) до сдвига, поэтому ненулевой ниббл считается найденным
/// только если все старшие нибблы ряда тоже нули (фактически ловится
/// нулевой старший ниббл ряда / полностью нулевой ряд). В C при обрезанном
/// буфере — OOB-чтение; здесь обрезанный блок просто даёт `false`.
pub fn image_check_dxt3_alpha(hdr: &DdsHeader, fin: &[u8]) -> bool {
    let mut pos: usize = 0;
    let mut y: u32 = 0;
    while y < hdr.dw_height {
        let mut x: u32 = 0;
        while x < hdr.dw_width {
            let Some(block) = block_at(fin, pos) else {
                return false;
            };
            // В C тут ещё читается ((uint*)fin)[1] после fin+=8 (переменная
            // bitmask нигде не используется) — на результат не влияет.
            let alpha = &block[..8];
            pos += 16;

            for j in 0..4u32 {
                let mut s_alpha: u16 =
                    alpha[(2 * j) as usize] as u16 + 256 * alpha[(2 * j + 1) as usize] as u16;
                for i in 0..4u32 {
                    if x + i < hdr.dw_width && y + j < hdr.dw_height && s_alpha == 0 {
                        return true;
                    }
                    s_alpha >>= 4;
                }
            }
            match x.checked_add(4) {
                Some(v) => x = v,
                None => break,
            }
        }
        match y.checked_add(4) {
            Some(v) => y = v,
            None => break,
        }
    }
    false
}

/// `Image_CheckDXT5Alpha`: анализ квадов 4x4.
///
/// Quirk C сохранён: проверяются только последние 24 бита альфа-индексов
/// (байты 5..8 блока) и только ряды `j = 2, 3` — индексы пикселей рядов 0,1
/// игнорируются. Условие — `bits & 7 != 0`.
/// В C при обрезанном буфере — OOB-чтение; здесь обрезанный блок = `false`.
pub fn image_check_dxt5_alpha(hdr: &DdsHeader, fin: &[u8]) -> bool {
    let mut pos: usize = 0;
    let mut y: u32 = 0;
    while y < hdr.dw_height {
        let mut x: u32 = 0;
        while x < hdr.dw_width {
            if y >= hdr.dw_height || x >= hdr.dw_width {
                break;
            }
            let Some(block) = block_at(fin, pos) else {
                return false;
            };
            // alphamask = fin+2; bits из alphamask[3..6] = байты 5,6,7 блока.
            let mut bits: u32 = block[5] as u32 | (block[6] as u32) << 8 | (block[7] as u32) << 16;
            pos += 16;

            for j in 2..4u32 {
                for i in 0..4u32 {
                    if x + i < hdr.dw_width && y + j < hdr.dw_height && bits & 0x07 != 0 {
                        return true;
                    }
                    bits >>= 3;
                }
            }
            match x.checked_add(4) {
                Some(v) => x = v,
                None => break,
            }
        }
        match y.checked_add(4) {
            Some(v) => y = v,
            None => break,
        }
    }
    false
}

/// `Image_DXTGetPixelFormat`: устанавливает `image.type`, часть флагов,
/// `image.num_mips`, и (мутация заголовка) `dwDepth = 1` без `DDS_VOLUME`.
pub fn image_dxt_get_pixel_format(hdr: &mut DdsHeader, image: &mut ImageState) {
    let bits = hdr.ds_pixel_format.dw_rgb_bit_count;

    if hdr.ds_caps.dw_caps2 & DDS_VOLUME == 0 {
        hdr.dw_depth = 1;
    }

    if hdr.ds_pixel_format.dw_flags & DDS_FOURCC != 0 {
        match hdr.ds_pixel_format.dw_four_cc {
            TYPE_DXT1 => image.ty = PF_DXT1,
            // fallthrough в C:
            TYPE_DXT2 => {
                image.flags &= !IMAGE_HAS_ALPHA; // alpha уже премульт. цветом
                image.ty = PF_DXT3;
            }
            TYPE_DXT3 => image.ty = PF_DXT3,
            TYPE_DXT4 => {
                image.flags &= !IMAGE_HAS_ALPHA;
                image.ty = PF_DXT5;
            }
            TYPE_DXT5 => image.ty = PF_DXT5,
            _ => image.ty = PF_UNKNOWN,
        }
    } else if hdr.ds_pixel_format.dw_flags & DDS_DUDV != 0 {
        image.ty = PF_UNKNOWN;
    } else if hdr.ds_pixel_format.dw_flags & DDS_LUMINANCE != 0 {
        image.ty = PF_UNKNOWN;
    } else if bits == 32 {
        image.ty = PF_BGRA_32;
    } else if bits == 24 {
        image.ty = PF_BGR_24;
    } else {
        image.ty = PF_UNKNOWN;
    }

    if hdr.ds_caps.dw_caps1 & DDS_COMPLEX != 0 && hdr.ds_caps.dw_caps2 & DDS_CUBEMAP != 0 {
        image.flags |= IMAGE_CUBEMAP;
    }

    if hdr.dw_flags & DDS_MIPMAPCOUNT != 0 {
        image.num_mips = hdr.dw_mip_map_count as u8; // truncation uint->byte, как в C
    }
}

/// `Image_DXTGetLinearSize`. Арифметика — `int` C (wrapping), результат
/// конвертируется в `size_t`.
pub fn image_dxt_get_linear_size(ty: u32, width: i32, height: i32, depth: i32) -> usize {
    let r: i32 = match ty {
        PF_DXT1 => width
            .wrapping_add(3)
            .wrapping_div(4)
            .wrapping_mul(height.wrapping_add(3).wrapping_div(4))
            .wrapping_mul(depth)
            .wrapping_mul(8),
        PF_DXT3 | PF_DXT5 => width
            .wrapping_add(3)
            .wrapping_div(4)
            .wrapping_mul(height.wrapping_add(3).wrapping_div(4))
            .wrapping_mul(depth)
            .wrapping_mul(16),
        PF_BGR_24 | PF_RGB_24 => width
            .wrapping_mul(height)
            .wrapping_mul(depth)
            .wrapping_mul(3),
        PF_BGRA_32 | PF_RGBA_32 => width
            .wrapping_mul(height)
            .wrapping_mul(depth)
            .wrapping_mul(4),
        _ => return 0,
    };
    r as usize
}

/// `Image_DXTCalcMipmapSize` (тип/глубина — из глобального `image` в C).
///
/// Сдвиг `dwWidth >> i`: при `i >= 32` в C — UB (x86 маскирует счётчик),
/// здесь `wrapping_shr` повторяет x86-поведение.
pub fn image_dxt_calc_mipmap_size(hdr: &DdsHeader, image: &ImageState) -> usize {
    let mut buffsize: usize = 0;
    let mut i: u32 = 0;
    while i < hdr.dw_mip_map_count {
        let width = (hdr.dw_width.wrapping_shr(i) as i32).max(1);
        let height = (hdr.dw_height.wrapping_shr(i) as i32).max(1);
        buffsize = buffsize.wrapping_add(image_dxt_get_linear_size(
            image.ty,
            width,
            height,
            image.depth as i32,
        ));
        i += 1;
    }
    buffsize
}

/// `Image_DXTCalcSize`: ожидаемый размер payload'а; `0` при несовпадении с
/// `filesize` (в C — `return false`). В C возврат объявлен `uint` (усечение
/// `size_t`), вызывающий складывает в `size_t image.size` — здесь честный
/// `usize`, на реальных размерах разницы нет. `name` нужен только логу.
pub fn image_dxt_calc_size(
    _name: &str,
    hdr: &DdsHeader,
    image: &ImageState,
    filesize: usize,
) -> usize {
    let buffsize: usize = if hdr.ds_caps.dw_caps2 & DDS_CUBEMAP != 0 {
        image_dxt_calc_mipmap_size(hdr, image).wrapping_mul(6)
    } else if hdr.dw_flags & DDS_MIPMAPCOUNT != 0 {
        image_dxt_calc_mipmap_size(hdr, image)
    } else if hdr.dw_flags & (DDS_LINEARSIZE | DDS_PITCH) != 0 {
        hdr.dw_linear_size as usize
    } else {
        // "pretty solution for microsoft bug"
        image_dxt_calc_mipmap_size(hdr, image)
    };

    if filesize != buffsize {
        return 0;
    }
    buffsize
}

/// `Image_DXTAdjustVolume`.
pub fn image_dxt_adjust_volume(hdr: &mut DdsHeader, image: &ImageState) {
    if hdr.dw_depth <= 1 {
        return;
    }
    hdr.dw_linear_size =
        image_dxt_get_linear_size(image.ty, hdr.dw_width as i32, hdr.dw_height as i32, hdr.dw_depth as i32)
            as u32;
    hdr.dw_flags |= DDS_LINEARSIZE;
}

/// `Image_LoadDDS`. `flags` — объединённые `IL_*` (`cmd|force`); в C тут
/// `Image_CheckFlag(IL_DDS_HARDWARE)`. Логи `MsgDev` не выводятся —
/// **dedup**, возвращаемое `Option`/состояние то же.
///
/// На выходе `data` — сырой payload (BCn как есть или некомпресс BGR/BGRA),
/// BC-распаковки в RGBA здесь нет (как в C: `IMAGE_DDS_FORMAT`-hint для
/// GL-загрузчика).
pub fn image_load_dds(name: &str, buffer: &[u8], flags: u32) -> Option<LoadedDds> {
    if buffer.len() < DDS_SIZE {
        return None;
    }
    let mut header = DdsHeader::parse(buffer)?;

    if header.dw_ident != DDSHEADER {
        return None; // не DDS — молча пропустить
    }
    if header.dw_size != DDS_HEADER_DW_SIZE {
        return None;
    }
    if header.ds_pixel_format.dw_size != DDS_PIXF_SIZE {
        return None;
    }

    let mut image = ImageState::default();
    image.width = header.dw_width as u16;
    image.height = header.dw_height as u16;
    image.depth = if header.dw_flags & DDS_DEPTH != 0 {
        header.dw_depth as u16
    } else {
        1
    };

    if !image_valid_size(&image) {
        return None;
    }

    image_dxt_get_pixel_format(&mut header, &mut image);
    image_dxt_adjust_volume(&mut header, &image);

    if !image_check_flag(flags, IL_DDS_HARDWARE)
        && (image.ty == PF_DXT1 || image.ty == PF_DXT3 || image.ty == PF_DXT5)
    {
        return None; // молча отклонено без HW-DXT
    }

    if image.ty == PF_UNKNOWN {
        return None;
    }

    image.size = image_dxt_calc_size(name, &header, &image, buffer.len() - DDS_SIZE);
    if image.size == 0 {
        return None;
    }
    let fin = &buffer[DDS_SIZE..];

    image.encode = header.dw_reserved1[0] as u16;

    match image.encode {
        DXT_ENCODE_COLOR_YCOCG => {
            image.flags |= IMAGE_HAS_COLOR;
        }
        DXT_ENCODE_NORMAL_AG_ORTHO
        | DXT_ENCODE_NORMAL_AG_STEREO
        | DXT_ENCODE_NORMAL_AG_PARABOLOID
        | DXT_ENCODE_NORMAL_AG_QUARTIC
        | DXT_ENCODE_NORMAL_AG_AZIMUTHAL => {
            image.flags |= IMAGE_HAS_COLOR;
        }
        _ => {
            if image.ty == PF_DXT3 && image_check_dxt3_alpha(&header, fin) {
                image.flags |= IMAGE_HAS_ALPHA;
            } else if image.ty == PF_DXT5 && image_check_dxt5_alpha(&header, fin) {
                image.flags |= IMAGE_HAS_ALPHA;
            }
            image.flags |= IMAGE_HAS_COLOR;
        }
    }

    let data = fin.get(..image.size)?.to_vec();
    image.flags |= IMAGE_DDS_FORMAT;

    Some(LoadedDds {
        header,
        image,
        data,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wr(b: &mut [u8], off: usize, v: u32) {
        b[off..off + 4].copy_from_slice(&v.to_le_bytes());
    }

    /// DDS: header + `payload_len` байт payload'а (заполнен 0xA5).
    #[allow(clippy::too_many_arguments)]
    fn make_dds(
        width: u32,
        height: u32,
        dw_flags: u32,
        depth: u32,
        mip_count: u32,
        linear_size: u32,
        pf_flags: u32,
        four_cc: u32,
        rgb_bits: u32,
        caps1: u32,
        caps2: u32,
        encode: u32,
        payload_len: usize,
    ) -> Vec<u8> {
        let mut b = vec![0u8; DDS_SIZE + payload_len];
        for x in &mut b[DDS_SIZE..] {
            *x = 0xA5;
        }
        wr(&mut b, 0, DDSHEADER);
        wr(&mut b, 4, DDS_HEADER_DW_SIZE);
        wr(&mut b, 8, dw_flags);
        wr(&mut b, 12, height);
        wr(&mut b, 16, width);
        wr(&mut b, 20, linear_size);
        wr(&mut b, 24, depth);
        wr(&mut b, 28, mip_count);
        wr(&mut b, 36, encode);
        wr(&mut b, 76, DDS_PIXF_SIZE);
        wr(&mut b, 80, pf_flags);
        wr(&mut b, 84, four_cc);
        wr(&mut b, 88, rgb_bits);
        wr(&mut b, 108, caps1);
        wr(&mut b, 112, caps2);
        b
    }

    fn base_hdr() -> DdsHeader {
        DdsHeader {
            dw_ident: DDSHEADER,
            dw_size: DDS_HEADER_DW_SIZE,
            dw_width: 4,
            dw_height: 4,
            ds_pixel_format: DdsPixf {
                dw_size: DDS_PIXF_SIZE,
                ..Default::default()
            },
            ..Default::default()
        }
    }

    #[test]
    fn parse_offsets_and_short_buffer() {
        let b = make_dds(7, 9, 0x1234, 3, 2, 55, DDS_FOURCC, TYPE_DXT1, 0, 0xAA, 0xBB, 0x1A01, 8);
        let h = DdsHeader::parse(&b).unwrap();
        assert_eq!(h.dw_width, 7);
        assert_eq!(h.dw_height, 9);
        assert_eq!(h.dw_flags, 0x1234);
        assert_eq!(h.dw_depth, 3);
        assert_eq!(h.dw_mip_map_count, 2);
        assert_eq!(h.dw_linear_size, 55);
        assert_eq!(h.dw_reserved1[0], 0x1A01);
        assert_eq!(h.ds_pixel_format.dw_four_cc, TYPE_DXT1);
        assert_eq!(h.ds_caps.dw_caps1, 0xAA);
        assert_eq!(h.ds_caps.dw_caps2, 0xBB);
        assert!(DdsHeader::parse(&b[..127]).is_none());
        assert!(DdsHeader::parse(&[]).is_none());
    }

    #[test]
    fn linear_size_all_formats() {
        assert_eq!(image_dxt_get_linear_size(PF_DXT1, 4, 4, 1), 8);
        assert_eq!(image_dxt_get_linear_size(PF_DXT1, 5, 5, 1), 32); // ceil-блоки 2x2
        assert_eq!(image_dxt_get_linear_size(PF_DXT3, 4, 4, 2), 32);
        assert_eq!(image_dxt_get_linear_size(PF_DXT5, 1, 1, 1), 16);
        assert_eq!(image_dxt_get_linear_size(PF_BGR_24, 2, 3, 1), 18);
        assert_eq!(image_dxt_get_linear_size(PF_RGB_24, 2, 3, 2), 36);
        assert_eq!(image_dxt_get_linear_size(PF_BGRA_32, 2, 3, 1), 24);
        assert_eq!(image_dxt_get_linear_size(PF_RGBA_32, 4, 4, 1), 64);
        assert_eq!(image_dxt_get_linear_size(PF_UNKNOWN, 4, 4, 1), 0);
        assert_eq!(image_dxt_get_linear_size(PF_INDEXED_24, 4, 4, 1), 0);
    }

    #[test]
    fn get_pixel_format_fourcc() {
        let mut img = ImageState {
            flags: IMAGE_HAS_ALPHA,
            ..Default::default()
        };
        let mut h = base_hdr();
        h.ds_pixel_format.dw_flags = DDS_FOURCC;
        h.ds_pixel_format.dw_four_cc = TYPE_DXT1;
        image_dxt_get_pixel_format(&mut h, &mut img);
        assert_eq!(img.ty, PF_DXT1);
        assert_eq!(h.dw_depth, 1); // без VOLUME сброшен в 1

        // DXT2 -> DXT3 + сброс HAS_ALPHA (fallthrough)
        let mut img2 = ImageState {
            flags: IMAGE_HAS_ALPHA,
            ..Default::default()
        };
        let mut h2 = base_hdr();
        h2.ds_pixel_format.dw_flags = DDS_FOURCC;
        h2.ds_pixel_format.dw_four_cc = TYPE_DXT2;
        image_dxt_get_pixel_format(&mut h2, &mut img2);
        assert_eq!(img2.ty, PF_DXT3);
        assert_eq!(img2.flags & IMAGE_HAS_ALPHA, 0);

        // DXT4 -> DXT5 + сброс HAS_ALPHA
        let mut img3 = ImageState {
            flags: IMAGE_HAS_ALPHA,
            ..Default::default()
        };
        let mut h3 = base_hdr();
        h3.ds_pixel_format.dw_flags = DDS_FOURCC;
        h3.ds_pixel_format.dw_four_cc = TYPE_DXT4;
        image_dxt_get_pixel_format(&mut h3, &mut img3);
        assert_eq!(img3.ty, PF_DXT5);
        assert_eq!(img3.flags & IMAGE_HAS_ALPHA, 0);

        // Неизвестный FourCC -> UNKNOWN
        let mut h4 = base_hdr();
        h4.ds_pixel_format.dw_flags = DDS_FOURCC;
        h4.ds_pixel_format.dw_four_cc = 0x3154_5441; // ATI1 не поддержан файлом
        image_dxt_get_pixel_format(&mut h4, &mut img);
        assert_eq!(img.ty, PF_UNKNOWN);
    }

    #[test]
    fn get_pixel_format_uncompressed_and_flags() {
        let mut h = base_hdr();
        h.ds_pixel_format.dw_rgb_bit_count = 32;
        let mut img = ImageState::default();
        image_dxt_get_pixel_format(&mut h, &mut img);
        assert_eq!(img.ty, PF_BGRA_32);

        let mut h = base_hdr();
        h.ds_pixel_format.dw_rgb_bit_count = 24;
        image_dxt_get_pixel_format(&mut h, &mut img);
        assert_eq!(img.ty, PF_BGR_24);

        let mut h = base_hdr();
        h.ds_pixel_format.dw_rgb_bit_count = 16;
        image_dxt_get_pixel_format(&mut h, &mut img);
        assert_eq!(img.ty, PF_UNKNOWN);

        let mut h = base_hdr();
        h.ds_pixel_format.dw_flags = DDS_DUDV;
        h.ds_pixel_format.dw_rgb_bit_count = 32;
        image_dxt_get_pixel_format(&mut h, &mut img);
        assert_eq!(img.ty, PF_UNKNOWN);

        let mut h = base_hdr();
        h.ds_pixel_format.dw_flags = DDS_LUMINANCE;
        h.ds_pixel_format.dw_rgb_bit_count = 32;
        image_dxt_get_pixel_format(&mut h, &mut img);
        assert_eq!(img.ty, PF_UNKNOWN);
    }

    #[test]
    fn get_pixel_format_volume_cubemap_mips() {
        // VOLUME: dwDepth не трогаем
        let mut h = base_hdr();
        h.dw_depth = 4;
        h.ds_caps.dw_caps2 = DDS_VOLUME;
        let mut img = ImageState::default();
        image_dxt_get_pixel_format(&mut h, &mut img);
        assert_eq!(h.dw_depth, 4);

        // CUBEMAP только при COMPLEX|CUBEMAP
        let mut h = base_hdr();
        h.ds_caps.dw_caps1 = DDS_COMPLEX;
        h.ds_caps.dw_caps2 = DDS_CUBEMAP;
        image_dxt_get_pixel_format(&mut h, &mut img);
        assert_ne!(img.flags & IMAGE_CUBEMAP, 0);

        let mut img2 = ImageState::default();
        let mut h = base_hdr();
        h.ds_caps.dw_caps2 = DDS_CUBEMAP; // без COMPLEX
        image_dxt_get_pixel_format(&mut h, &mut img2);
        assert_eq!(img2.flags & IMAGE_CUBEMAP, 0);

        // num_mips только при DDS_MIPMAPCOUNT, усечение до byte
        let mut h = base_hdr();
        h.dw_flags = DDS_MIPMAPCOUNT;
        h.dw_mip_map_count = 300;
        image_dxt_get_pixel_format(&mut h, &mut img2);
        assert_eq!(img2.num_mips, 44);
    }

    #[test]
    fn calc_mipmap_size_chain() {
        // 8x8 DXT1, мипы 3: 32 + 8 + 8 (уровень 2x2 -> 1 блок) = 48
        let mut h = base_hdr();
        h.dw_width = 8;
        h.dw_height = 8;
        h.dw_mip_map_count = 3;
        let img = ImageState {
            ty: PF_DXT1,
            depth: 1,
            ..Default::default()
        };
        assert_eq!(image_dxt_calc_mipmap_size(&h, &img), 48);

        let img3 = ImageState {
            ty: PF_DXT3,
            depth: 1,
            ..Default::default()
        };
        assert_eq!(image_dxt_calc_mipmap_size(&h, &img3), 96);

        // mipcount=0 -> 0
        h.dw_mip_map_count = 0;
        assert_eq!(image_dxt_calc_mipmap_size(&h, &img), 0);
    }

    #[test]
    fn calc_size_branches() {
        let img = ImageState {
            ty: PF_DXT1,
            depth: 1,
            ..Default::default()
        };
        let mut h = base_hdr();
        h.dw_mip_map_count = 1; // 4x4 DXT1 = 8

        // MIPMAPCOUNT-ветка
        h.dw_flags = DDS_MIPMAPCOUNT;
        assert_eq!(image_dxt_calc_size("n", &h, &img, 8), 8);
        assert_eq!(image_dxt_calc_size("n", &h, &img, 7), 0); // несовпадение

        // LINEARSIZE|PITCH-ветка (без MIPMAPCOUNT)
        h.dw_flags = DDS_LINEARSIZE;
        h.dw_linear_size = 123;
        assert_eq!(image_dxt_calc_size("n", &h, &img, 123), 123);

        // else-ветка (microsoft bug) = CalcMipmapSize
        h.dw_flags = 0;
        assert_eq!(image_dxt_calc_size("n", &h, &img, 8), 8);

        // CUBEMAP-ветка приоритетна: x6
        h.ds_caps.dw_caps2 = DDS_CUBEMAP;
        h.dw_flags = DDS_MIPMAPCOUNT;
        assert_eq!(image_dxt_calc_size("n", &h, &img, 48), 48);
        assert_eq!(image_dxt_calc_size("n", &h, &img, 8), 0);
    }

    #[test]
    fn adjust_volume() {
        let img = ImageState {
            ty: PF_DXT1,
            ..Default::default()
        };
        let mut h = base_hdr();
        h.dw_depth = 1;
        image_dxt_adjust_volume(&mut h, &img);
        assert_eq!(h.dw_flags & DDS_LINEARSIZE, 0);

        let mut h = base_hdr();
        h.dw_depth = 3;
        image_dxt_adjust_volume(&mut h, &img);
        assert_eq!(h.dw_linear_size, 8 * 3);
        assert_ne!(h.dw_flags & DDS_LINEARSIZE, 0);
    }

    #[test]
    fn check_dxt3_alpha_quirks() {
        let mut h = base_hdr(); // 4x4, один блок
        // Всё 0xFF -> старший ниббл ряда ненулевой -> false
        let block = [0xFFu8; 16];
        assert!(!image_check_dxt3_alpha(&h, &block));

        // Старший ниббл последнего байта = 0 -> ряд 3: 0x0FFF >> 12 == 0 -> true
        let mut b = [0xFFu8; 16];
        b[7] = 0x0F;
        assert!(image_check_dxt3_alpha(&h, &b));

        // Quirk: нулевой МЛАДШИЙ ниббл при ненулевых старших не детектится
        let mut b = [0xFFu8; 16];
        b[0] = 0xFE;
        assert!(!image_check_dxt3_alpha(&h, &b));

        // Полностью нулевая альфа -> true
        let b = [0u8; 16];
        assert!(image_check_dxt3_alpha(&h, &b));

        // Clipping: ширина 2, нулевой старший ниббл в ряду 0 вне width -> false
        h.dw_width = 2;
        let mut b = [0xFFu8; 16];
        b[1] = 0x0F; // ряд 0: i=2,3 вне ширины не проверяются
        assert!(!image_check_dxt3_alpha(&h, &b));

        // Обрезанный буфер -> false (в C было бы OOB)
        h.dw_width = 4;
        assert!(!image_check_dxt3_alpha(&h, &[0u8; 8]));
    }

    #[test]
    fn check_dxt5_alpha_quirks() {
        let h = base_hdr(); // 4x4
        // bits из байт 5,6,7 = 0 -> false
        let b = [0u8; 16];
        assert!(!image_check_dxt5_alpha(&h, &b));

        // Ненулевой код в ряду 2 (j=2, первые 4 кода = биты 0..12, байт 5)
        let mut b = [0u8; 16];
        b[5] = 0x01;
        assert!(image_check_dxt5_alpha(&h, &b));

        // Quirk: ненулевые байты 2..4 (ряды 0,1) игнорируются
        let mut b = [0u8; 16];
        b[2] = 0xFF;
        b[3] = 0xFF;
        b[4] = 0xFF;
        assert!(!image_check_dxt5_alpha(&h, &b));

        // Ряд 3 (j=3) начинается с бита 12 = байт 7, бит 4
        let mut b = [0u8; 16];
        b[7] = 0x10;
        assert!(image_check_dxt5_alpha(&h, &b));

        assert!(!image_check_dxt5_alpha(&h, &[0xFFu8; 8]));
    }

    #[test]
    fn load_rejects_bad_headers() {
        let good = make_dds(4, 4, DDS_MIPMAPCOUNT, 0, 1, 0, DDS_FOURCC, TYPE_DXT1, 0, 0, 0, 0, 8);
        assert!(image_load_dds("x", &good, IL_DDS_HARDWARE).is_some());
        assert!(image_load_dds("x", &good[..100], IL_DDS_HARDWARE).is_none());

        let mut b = good.clone();
        wr(&mut b, 0, 0xDEAD);
        assert!(image_load_dds("x", &b, IL_DDS_HARDWARE).is_none());

        let mut b = good.clone();
        wr(&mut b, 4, 999);
        assert!(image_load_dds("x", &b, IL_DDS_HARDWARE).is_none());

        let mut b = good.clone();
        wr(&mut b, 76, 999);
        assert!(image_load_dds("x", &b, IL_DDS_HARDWARE).is_none());
    }

    #[test]
    fn load_rejects_bad_sizes_and_formats() {
        // width 8197 > MAXWIDTH
        let b = make_dds(8197, 4, DDS_MIPMAPCOUNT, 0, 1, 0, DDS_FOURCC, TYPE_DXT1, 0, 0, 0, 0, 8);
        assert!(image_load_dds("x", &b, IL_DDS_HARDWARE).is_none());
        // width 65536 усекается в u16 0 -> невалидна
        let b = make_dds(65536, 4, DDS_MIPMAPCOUNT, 0, 1, 0, DDS_FOURCC, TYPE_DXT1, 0, 0, 0, 0, 8);
        assert!(image_load_dds("x", &b, IL_DDS_HARDWARE).is_none());
        // Неизвестный FourCC
        let b = make_dds(4, 4, DDS_MIPMAPCOUNT, 0, 1, 0, DDS_FOURCC, 0x1111_2222, 0, 0, 0, 0, 8);
        assert!(image_load_dds("x", &b, IL_DDS_HARDWARE).is_none());
        // Нескомпресс 16 бит -> UNKNOWN
        let b = make_dds(4, 4, DDS_MIPMAPCOUNT, 0, 1, 0, DDS_RGB, 0, 16, 0, 0, 0, 32);
        assert!(image_load_dds("x", &b, IL_DDS_HARDWARE).is_none());
        // Размер payload не совпал
        let b = make_dds(4, 4, DDS_MIPMAPCOUNT, 0, 1, 0, DDS_FOURCC, TYPE_DXT1, 0, 0, 0, 0, 9);
        assert!(image_load_dds("x", &b, IL_DDS_HARDWARE).is_none());
    }

    #[test]
    fn load_dxt_requires_hardware_flag() {
        let b = make_dds(4, 4, DDS_MIPMAPCOUNT, 0, 1, 0, DDS_FOURCC, TYPE_DXT1, 0, 0, 0, 0, 8);
        assert!(image_load_dds("x", &b, 0).is_none());
        let ok = image_load_dds("x", &b, IL_DDS_HARDWARE).unwrap();
        assert_eq!(ok.image.ty, PF_DXT1);
        assert_eq!(ok.image.size, 8);
        assert_eq!(ok.data.len(), 8);
        assert_ne!(ok.image.flags & IMAGE_DDS_FORMAT, 0);
        assert_ne!(ok.image.flags & IMAGE_HAS_COLOR, 0);
        assert_eq!(ok.image.flags & IMAGE_HAS_ALPHA, 0);
        assert_eq!(ok.image.num_mips, 1);
    }

    #[test]
    fn load_uncompressed_copies_payload() {
        // BGR24 2x2: mipcount-ветка требует dwMipMapCount=1 -> 2*2*3=12
        let b = make_dds(2, 2, DDS_MIPMAPCOUNT, 0, 1, 0, DDS_RGB, 0, 24, 0, 0, 0, 12);
        let ok = image_load_dds("x", &b, 0).unwrap();
        assert_eq!(ok.image.ty, PF_BGR_24);
        assert_eq!(ok.data, vec![0xA5u8; 12]);
        assert_eq!(ok.image.depth, 1);

        // BGRA32 2x2 = 16, без флага мипов: LINEARSIZE-ветка
        let b = make_dds(2, 2, DDS_LINEARSIZE, 0, 0, 16, DDS_RGBA, 0, 32, 0, 0, 0, 16);
        let ok = image_load_dds("x", &b, 0).unwrap();
        assert_eq!(ok.image.ty, PF_BGRA_32);
        assert_eq!(ok.image.size, 16);
    }

    #[test]
    fn load_dxt3_dxt5_alpha_flags_and_encode() {
        // DXT3, нулевая альфа -> HAS_ALPHA (encode=0, default-ветка)
        let mut b = make_dds(4, 4, DDS_MIPMAPCOUNT, 0, 1, 0, DDS_FOURCC, TYPE_DXT3, 0, 0, 0, 0, 16);
        for x in &mut b[DDS_SIZE..DDS_SIZE + 8] {
            *x = 0;
        }
        let ok = image_load_dds("x", &b, IL_DDS_HARDWARE).unwrap();
        assert_ne!(ok.image.flags & IMAGE_HAS_ALPHA, 0);
        assert_ne!(ok.image.flags & IMAGE_HAS_COLOR, 0);

        // Тот же payload, но encode=YCoCg -> альфа не проверяется
        let mut b = make_dds(4, 4, DDS_MIPMAPCOUNT, 0, 1, 0, DDS_FOURCC, TYPE_DXT3, 0, 0, 0, 0x1A01, 16);
        for x in &mut b[DDS_SIZE..DDS_SIZE + 8] {
            *x = 0;
        }
        let ok = image_load_dds("x", &b, IL_DDS_HARDWARE).unwrap();
        assert_eq!(ok.image.flags & IMAGE_HAS_ALPHA, 0);
        assert_eq!(ok.image.encode, DXT_ENCODE_COLOR_YCOCG);
        assert_ne!(ok.image.flags & IMAGE_HAS_COLOR, 0);

        // DXT5: байт 5 блока = 1 -> HAS_ALPHA
        let mut b = make_dds(4, 4, DDS_MIPMAPCOUNT, 0, 1, 0, DDS_FOURCC, TYPE_DXT5, 0, 0, 0, 0, 16);
        for x in &mut b[DDS_SIZE..] {
            *x = 0;
        }
        b[DDS_SIZE + 5] = 1;
        let ok = image_load_dds("x", &b, IL_DDS_HARDWARE).unwrap();
        assert_ne!(ok.image.flags & IMAGE_HAS_ALPHA, 0);
    }

    #[test]
    fn load_cubemap_volume_and_depth() {
        // CUBEMAP: размер x6, 4x4 DXT1 mip1 = 8*6=48
        let b = make_dds(
            4, 4, DDS_MIPMAPCOUNT, 0, 1, 0, DDS_FOURCC, TYPE_DXT1, 0,
            DDS_COMPLEX, DDS_CUBEMAP, 0, 48,
        );
        let ok = image_load_dds("x", &b, IL_DDS_HARDWARE).unwrap();
        assert_ne!(ok.image.flags & IMAGE_CUBEMAP, 0);
        assert_eq!(ok.image.size, 48);

        // Объём без VOLUME: header.dwDepth сброшен в 1 в GetPixelFormat,
        // но image.depth уже = dwDepth (2) -> размер мипа с глубиной 2.
        // 4x4 DXT1 depth2 = 16
        let b = make_dds(
            4, 4, DDS_DEPTH | DDS_MIPMAPCOUNT, 2, 1, 0, DDS_FOURCC, TYPE_DXT1, 0,
            0, 0, 0, 16,
        );
        let ok = image_load_dds("x", &b, IL_DDS_HARDWARE).unwrap();
        assert_eq!(ok.image.depth, 2);
        assert_eq!(ok.header.dw_depth, 1);
        assert_eq!(ok.header.dw_flags & DDS_LINEARSIZE, 0); // AdjustVolume: depth<=1

        // Объём с VOLUME: depth сохраняется, AdjustVolume ставит LINEARSIZE
        let b = make_dds(
            4, 4, DDS_DEPTH | DDS_MIPMAPCOUNT, 2, 1, 0, DDS_FOURCC, TYPE_DXT1, 0,
            0, DDS_VOLUME, 0, 16,
        );
        let ok = image_load_dds("x", &b, IL_DDS_HARDWARE).unwrap();
        assert_eq!(ok.header.dw_depth, 2);
        assert_ne!(ok.header.dw_flags & DDS_LINEARSIZE, 0);
        assert_eq!(ok.header.dw_linear_size, 16);
    }

    #[test]
    fn constants_bit_exact() {
        assert_eq!(DDSHEADER, 0x2053_4444);
        assert_eq!(TYPE_DXT1, 0x3154_5844);
        assert_eq!(TYPE_DXT5, 0x3554_5844);
        assert_eq!(DDS_FOURCC, 0x4);
        assert_eq!(DDS_MIPMAPCOUNT, 0x0002_0000);
        assert_eq!(DDS_LINEARSIZE, 0x0008_0000);
        assert_eq!(DDS_DEPTH, 0x0080_0000);
        assert_eq!(DDS_VOLUME, 0x0020_0000);
        assert_eq!(DDS_CUBEMAP, 0x200);
        assert_eq!(IL_DDS_HARDWARE, 1 << 4);
        assert_eq!(IMAGE_DDS_FORMAT, 1 << 7);
        assert_eq!(PF_TOTALCOUNT, 10);
    }
}
