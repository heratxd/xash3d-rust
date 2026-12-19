//! W3-B010 — порт `xash3d/engine/client/gl_image.c` (4623 строки) в Rust.
//!
//! PASS 1: только этот крейт, ноль зависимостей.
//!
//! Что на самом деле в исходнике (проверено чтением):
//! - `gl_image.c` НЕ содержит парсеров TGA/BMP/PCX/GIF/JPG. Все загрузки идут
//!   через `FS_LoadImage(name, buf, size)` из imagelib (`img_main.c`/`img_utils.c`,
//!   таблица `load_game`: dds/bmp/tga/mip/mdl/spr/lmp/fnt/pal). PCX/GIF/JPG
//!   в оригинале отсутствуют в принципе.
//! - Блок image-program (`R_AddImages`..`R_LoadImage`, строки 1839..3792)
//!   целиком внутри `#if 0 // Uncle Mike removed this` — мёртвый код в C.
//!   Здесь он портирован как живые чистые функции (с пометками о багах C).
//! - GL-вызовы (`pgl*`), `GL_Support`, cvar/glConfig/glw_state и сама
//!   загрузка с диска (`FS_LoadImage`) — внешние. Решения (какой
//!   формат/таргет/размер, когда мипы, какой wrap) — чистые и перенесены
//!   дословно; upload/cache-логика (`TextureCache`) — реальная в этом
//!   крейтe, а GL-вызовы уходят за трейт [`GlBackend`], у которого теперь
//!   две готовые реализации: [`RealGl`] (конкретный FFI-поднабор в libGL,
//!   стиль W3-B003) и [`NullGlBackend`] (no-op шов для логики без GPU;
//!   дефолтные методы трейта — пустые, не паника). [`RecordingGlBackend`]
//!   записывает запросы для тестов/интегратора без контекста.
//!   Внешние кодеки ([`Decoder`], [`JpegDecoder`]) без реализации
//!   возвращают `Err(UnsupportedFormat)`, а не паникуют; файловый путь
//!   studio-skin без буфера возвращает `None` (NEEDS: FS_Open .mdl).
//!
//! Парсеры TGA/BMP перенесены из `engine/common/imagelib/img_tga.c` /
//! `img_bmp.c` (те самые, что дёргает `FS_LoadImage`), PCX/GIF написаны
//! по стандартным форматам (в оригинале их нет — помечено в SUMMARY.md).
//!
//! Типы [`PixFormat`], [`RgbData`], [`GlTexture`], [`TexFlags`]-константы,
//! [`ImgFilter`] — DEDUP: локальные минимальные копии `pixformat_t`/`rgbdata_t`/
//! `gltexture_t`/`texFlags_t`/`imgfilter_t` из common.h/render_api.h/gl_local.h;
//! при центральной дедупликации заменить каноническими.

use std::fmt;

// ============================== DEDUP-типы ===============================

/// DEDUP: `pixformat_t` из engine/common/common.h (+ PFDesc из img_main.c).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub enum PixFormat {
    Unknown = 0,
    Indexed24 = 1, // PF_INDEXED_24, палитра 768 байт
    Indexed32 = 2, // PF_INDEXED_32, палитра 1024 байта
    Rgba32 = 3,
    Bgra32 = 4,
    Rgb24 = 5,
    Bgr24 = 6,
    Dxt1 = 7,
    Dxt3 = 8,
    Dxt5 = 9,
}

impl PixFormat {
    pub fn from_u32(v: u32) -> Self {
        match v {
            1 => Self::Indexed24,
            2 => Self::Indexed32,
            3 => Self::Rgba32,
            4 => Self::Bgra32,
            5 => Self::Rgb24,
            6 => Self::Bgr24,
            7 => Self::Dxt1,
            8 => Self::Dxt3,
            9 => Self::Dxt5,
            _ => Self::Unknown,
        }
    }
    /// PFDesc[].name
    pub fn name(self) -> &'static str {
        match self {
            Self::Unknown => "raw",
            Self::Indexed24 => "pal 24",
            Self::Indexed32 => "pal 32",
            Self::Rgba32 => "RGBA 32",
            Self::Bgra32 => "BGRA 32",
            Self::Rgb24 => "RGB 24",
            Self::Bgr24 => "BGR 24",
            Self::Dxt1 => "DXT 1",
            Self::Dxt3 => "DXT 3",
            Self::Dxt5 => "DXT 5",
        }
    }
    /// PFDesc[].glFormat
    pub fn gl_format(self) -> u32 {
        match self {
            Self::Unknown | Self::Indexed24 | Self::Indexed32 | Self::Rgba32 | Self::Rgb24 => 0x1908,
            Self::Bgra32 => 0x80E1,
            Self::Bgr24 => 0x80E0,
            Self::Dxt1 => 0x83F1,
            Self::Dxt3 => 0x83F2,
            Self::Dxt5 => 0x83F3,
        }
    }
    /// PFDesc[].bpp — каналов на пиксель источника.
    pub fn bpp(self) -> usize {
        match self {
            Self::Unknown => 0,
            Self::Indexed24 | Self::Indexed32 => 1,
            Self::Rgba32 | Self::Bgra32 | Self::Dxt1 | Self::Dxt3 | Self::Dxt5 => 4,
            Self::Rgb24 | Self::Bgr24 => 3,
        }
    }
    pub fn is_dxt(self) -> bool {
        matches!(self, Self::Dxt1 | Self::Dxt3 | Self::Dxt5)
    }
    pub fn is_indexed(self) -> bool {
        matches!(self, Self::Indexed24 | Self::Indexed32)
    }
}

/// DEDUP: `rgbdata_t` из common.h. `size` в C — отдельное поле; здесь
/// размер это `buffer.len()` (в C всегда синхронен, кроме DXT-пути,
/// где буфер может быть длиннее одного кадра — там буфер и хранит всё).
#[derive(Clone, Debug)]
pub struct RgbData {
    pub width: u16,
    pub height: u16,
    pub depth: u16,
    pub typ: PixFormat,
    pub flags: u32,
    pub encode: u16,
    pub num_mips: u8,
    pub palette: Option<Vec<u8>>,
    pub buffer: Vec<u8>,
    pub fog_params: [u8; 4],
}

impl Default for RgbData {
    fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            depth: 0,
            typ: PixFormat::Unknown,
            flags: 0,
            encode: 0,
            num_mips: 0,
            palette: None,
            buffer: Vec::new(),
            fog_params: [0; 4],
        }
    }
}

impl RgbData {
    pub fn new_rgba(width: u16, height: u16, buffer: Vec<u8>) -> Self {
        Self { width, height, typ: PixFormat::Rgba32, buffer, ..Self::default() }
    }
    pub fn pixels(&self) -> usize {
        self.width as usize * self.height as usize
    }
    /// Расширение любого поддерживаемого формата в RGBA32 (аналог
    /// Image_Process(IMAGE_FORCE_RGBA) / Image_DecompressInternal для
    /// не-DXT форматов). Индексированные — через палитру.
    pub fn force_rgba(&mut self) -> Result<(), ImageError> {
        match self.typ {
            PixFormat::Rgba32 => Ok(()),
            PixFormat::Rgb24 => {
                let mut out = Vec::with_capacity(self.pixels() * 4);
                for px in self.buffer.chunks_exact(3) {
                    out.extend_from_slice(px);
                    out.push(255);
                }
                self.buffer = out;
                self.typ = PixFormat::Rgba32;
                Ok(())
            }
            PixFormat::Bgr24 => {
                let mut out = Vec::with_capacity(self.pixels() * 4);
                for px in self.buffer.chunks_exact(3) {
                    out.extend_from_slice(&[px[2], px[1], px[0], 255]);
                }
                self.buffer = out;
                self.typ = PixFormat::Rgba32;
                Ok(())
            }
            PixFormat::Bgra32 => {
                let mut out = Vec::with_capacity(self.buffer.len());
                for px in self.buffer.chunks_exact(4) {
                    out.extend_from_slice(&[px[2], px[1], px[0], px[3]]);
                }
                self.buffer = out;
                self.typ = PixFormat::Rgba32;
                Ok(())
            }
            PixFormat::Indexed24 | PixFormat::Indexed32 => {
                let pal = self.palette.clone().unwrap_or_default();
                let indexed = self.typ == PixFormat::Indexed24;
                let get = |i: usize| -> [u8; 4] {
                    if indexed {
                        let o = i * 3;
                        [
                            pal.get(o).copied().unwrap_or(255),
                            pal.get(o + 1).copied().unwrap_or(255),
                            pal.get(o + 2).copied().unwrap_or(255),
                            255,
                        ]
                    } else {
                        let o = i * 4;
                        [
                            pal.get(o).copied().unwrap_or(255),
                            pal.get(o + 1).copied().unwrap_or(255),
                            pal.get(o + 2).copied().unwrap_or(255),
                            pal.get(o + 3).copied().unwrap_or(255),
                        ]
                    }
                };
                let mut out = Vec::with_capacity(self.pixels() * 4);
                for &idx in &self.buffer {
                    out.extend_from_slice(&get(idx as usize));
                }
                self.buffer = out;
                self.typ = PixFormat::Rgba32;
                Ok(())
            }
            _ => Err(ImageError::UnsupportedFormat("force_rgba: DXT/unknown cannot expand".to_string())),
        }
    }
    pub fn check_rgba(&mut self) -> Result<(), ImageError> {
        self.force_rgba()
    }
}

/// DEDUP: `imgfilter_t` из common.h.
#[derive(Clone, Debug, Default)]
pub struct ImgFilter {
    pub filter: i32,
    pub factor: f32,
    pub bias: f32,
    pub flags: u32,
    pub blend_func: u32,
}
pub const FILTER_GRAYSCALE: u32 = 1 << 0;

/// DEDUP: `texFlags_t` (render_api.h). Бит 24 в C пропущен.
pub type TexFlags = u32;
pub const TF_NEAREST: TexFlags = 1 << 0;
pub const TF_KEEP_RGBDATA: TexFlags = 1 << 1;
pub const TF_NOFLIP_TGA: TexFlags = 1 << 2;
pub const TF_KEEP_8BIT: TexFlags = 1 << 3;
pub const TF_NOPICMIP: TexFlags = 1 << 4;
pub const TF_UNCOMPRESSED: TexFlags = 1 << 5;
pub const TF_CUBEMAP: TexFlags = 1 << 6;
pub const TF_DEPTHMAP: TexFlags = 1 << 7;
pub const TF_INTENSITY: TexFlags = 1 << 8;
pub const TF_LUMINANCE: TexFlags = 1 << 9;
pub const TF_SKYSIDE: TexFlags = 1 << 10;
pub const TF_CLAMP: TexFlags = 1 << 11;
pub const TF_NOMIPMAP: TexFlags = 1 << 12;
pub const TF_HAS_LUMA: TexFlags = 1 << 13;
pub const TF_MAKELUMA: TexFlags = 1 << 14;
pub const TF_NORMALMAP: TexFlags = 1 << 15;
pub const TF_HAS_ALPHA: TexFlags = 1 << 16;
pub const TF_FORCE_COLOR: TexFlags = 1 << 17;
pub const TF_TEXTURE_1D: TexFlags = 1 << 18;
pub const TF_BORDER: TexFlags = 1 << 19;
pub const TF_TEXTURE_3D: TexFlags = 1 << 20;
pub const TF_STATIC: TexFlags = 1 << 21;
pub const TF_TEXTURE_RECTANGLE: TexFlags = 1 << 22;
pub const TF_ALPHA_BORDER: TexFlags = 1 << 23;
pub const TF_ALPHACONTRAST: TexFlags = 1 << 25;
pub const TF_FLOAT: TexFlags = 1 << 26;
pub const TF_NOCOMPARE: TexFlags = 1 << 27;
pub const TF_FLOATDATA: TexFlags = 1 << 28;

pub const TF_SKY: TexFlags = TF_SKYSIDE | TF_UNCOMPRESSED | TF_NOMIPMAP | TF_NOPICMIP;
pub const TF_FONT: TexFlags = TF_UNCOMPRESSED | TF_NOPICMIP | TF_NOMIPMAP | TF_CLAMP;
pub const TF_IMAGE: TexFlags = TF_FONT;
pub const TF_DECAL: TexFlags = TF_CLAMP | TF_UNCOMPRESSED;

/// DEDUP: rgbdata output flags `imgFlags_t` (common.h).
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
pub const IMAGE_ROUND: u32 = 1 << 19;
pub const IMAGE_RESAMPLE: u32 = 1 << 20;
pub const IMAGE_PALTO24: u32 = 1 << 21;
pub const IMAGE_ROUNDFILLER: u32 = 1 << 22;
pub const IMAGE_FORCE_RGBA: u32 = 1 << 23;
pub const IMAGE_MAKE_LUMA: u32 = 1 << 24;
pub const IMAGE_QUANTIZE: u32 = 1 << 25;
pub const IMAGE_LIGHTGAMMA: u32 = 1 << 26;
pub const IMAGE_REMAP: u32 = 1 << 27;

/// DEDUP: imagelib flags `ilFlags_t`.
pub const IL_USE_LERPING: u32 = 1 << 0;
pub const IL_KEEP_8BIT: u32 = 1 << 1;
pub const IL_ALLOW_OVERWRITE: u32 = 1 << 2;
pub const IL_DONTFLIP_TGA: u32 = 1 << 3;
pub const IL_DDS_HARDWARE: u32 = 1 << 4;

/// DEDUP: DXT encode ids.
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

/// DEDUP: `texType_t` (render_api.h).
pub const TEX_INVALID: u8 = 0;
pub const TEX_SYSTEM: u8 = 1;
pub const TEX_NOMIP: u8 = 2;
pub const TEX_BRUSH: u8 = 3;
pub const TEX_SPRITE: u8 = 4;
pub const TEX_STUDIO: u8 = 5;
pub const TEX_LIGHTMAP: u8 = 6;
pub const TEX_DECAL: u8 = 7;
pub const TEX_VGUI: u8 = 8;
pub const TEX_CUBEMAP: u8 = 9;
pub const TEX_DETAIL: u8 = 10;
pub const TEX_REMAP: u8 = 11;
pub const TEX_SCREENCOPY: u8 = 12;
pub const TEX_CUSTOM: u8 = 13;
pub const TEX_DEPTHMAP: u8 = 14;

pub const MAX_TEXTURES: usize = 4096;
pub const TEXTURES_HASH_SIZE: usize = 64;
pub const BLOCK_SIZE_DEFAULT: u16 = 128;
pub const BLOCK_SIZE_MAX: u16 = 1024;
pub const IMAGE_MAXWIDTH: u32 = 8196;
pub const IMAGE_MAXHEIGHT: u32 = 8196;
pub const MAX_NAME_LEN: usize = 256; // sizeof(gltexture_t.name), C требует strlen < 256

/// DEDUP: `gltexture_t` (gl_local.h). В C `texnum` одновременно индекс
/// в массиве r_textures и имя GL-текстуры (у sky — tr.skyboxbasenum++).
/// Сохранено как есть: поле `texnum`, индекс слота — отдельно в кэше.
#[derive(Clone, Debug, Default)]
pub struct GlTexture {
    pub name: String,
    pub src_width: u16,
    pub src_height: u16,
    pub width: u16,
    pub height: u16,
    pub cacheframe: u32,
    pub target: u32,
    pub texnum: u32,
    pub format: i32,
    pub encode: i32,
    pub flags: TexFlags,
    pub fog_params: [u8; 4],
    pub original: Option<RgbData>,
    pub tex_type: u8,
    pub size: usize,
    pub xscale: f32,
    pub yscale: f32,
}

#[derive(Clone, Debug)]
pub enum ImageError {
    TooShort(&'static str),
    Truncated(&'static str),
    InvalidSize,
    UnsupportedFormat(String),
    InvalidHeader(&'static str),
    DimensionMismatch,
    NameTooLong,
    MaxTextures,
    MissingPalette,
}

impl fmt::Display for ImageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooShort(w) => write!(f, "too short: {w}"),
            Self::Truncated(w) => write!(f, "truncated: {w}"),
            Self::InvalidSize => write!(f, "invalid image size"),
            Self::UnsupportedFormat(w) => write!(f, "unsupported format: {w}"),
            Self::InvalidHeader(w) => write!(f, "invalid header: {w}"),
            Self::DimensionMismatch => write!(f, "dimension mismatch"),
            Self::NameTooLong => write!(f, "texture name too long"),
            Self::MaxTextures => write!(f, "MAX_TEXTURES limit exceeds"),
            Self::MissingPalette => write!(f, "missing palette"),
        }
    }
}
impl std::error::Error for ImageError {}

/// Опции загрузчиков (аналог IL force-flags + host.overview_loading в C).
#[derive(Clone, Copy, Debug, Default)]
pub struct LoaderOpts {
    pub dontflip_tga: bool,     // IL_DONTFLIP_TGA
    pub keep_8bit: bool,        // IL_KEEP_8BIT
    pub overview_loading: bool, // host.overview_loading (BMP green->alpha)
}

// ============================== GL-константы =============================
// DEDUP: значения из gl_export.h (батч W3-B009), здесь только нужные.

pub type GlEnum = u32;
pub const GL_TEXTURE_1D: GlEnum = 0x0DE0;
pub const GL_TEXTURE_2D: GlEnum = 0x0DE1;
pub const GL_TEXTURE_3D: GlEnum = 0x806F;
pub const GL_TEXTURE_CUBE_MAP_ARB: GlEnum = 0x8513;
pub const GL_TEXTURE_RECTANGLE_EXT: GlEnum = 0x84F5;
pub const GL_TEXTURE_CUBE_MAP_POSITIVE_X_ARB: GlEnum = 0x8515;
pub const GL_RGB: GlEnum = 0x1907;
pub const GL_RGBA: GlEnum = 0x1908;
pub const GL_LUMINANCE: GlEnum = 0x1909;
pub const GL_LUMINANCE_ALPHA: GlEnum = 0x190A;
pub const GL_DEPTH_COMPONENT: GlEnum = 0x1902;
pub const GL_ALPHA8: GlEnum = 0x803C;
pub const GL_LUMINANCE4: GlEnum = 0x803F;
pub const GL_LUMINANCE8: GlEnum = 0x8040;
pub const GL_LUMINANCE4_ALPHA4: GlEnum = 0x8043;
pub const GL_LUMINANCE8_ALPHA8: GlEnum = 0x8045;
pub const GL_INTENSITY8: GlEnum = 0x804B;
pub const GL_RGB5: GlEnum = 0x8050;
pub const GL_RGB8: GlEnum = 0x8051;
pub const GL_RGBA4: GlEnum = 0x8056;
pub const GL_RGBA8: GlEnum = 0x8058;
pub const GL_DEPTH_COMPONENT24: GlEnum = 0x81A6;
pub const GL_DEPTH_COMPONENT32F: GlEnum = 0x8CAC;
pub const GL_COMPRESSED_ALPHA_ARB: GlEnum = 0x84E9;
pub const GL_COMPRESSED_LUMINANCE_ARB: GlEnum = 0x84EA;
pub const GL_COMPRESSED_LUMINANCE_ALPHA_ARB: GlEnum = 0x84EB;
pub const GL_COMPRESSED_INTENSITY_ARB: GlEnum = 0x84EC;
pub const GL_COMPRESSED_RGB_ARB: GlEnum = 0x84ED;
pub const GL_COMPRESSED_RGBA_ARB: GlEnum = 0x84EE;
pub const GL_COMPRESSED_RGB_S3TC_DXT1_EXT: GlEnum = 0x83F0;
pub const GL_COMPRESSED_RGBA_S3TC_DXT1_EXT: GlEnum = 0x83F1;
pub const GL_COMPRESSED_RGBA_S3TC_DXT3_EXT: GlEnum = 0x83F2;
pub const GL_COMPRESSED_RGBA_S3TC_DXT5_EXT: GlEnum = 0x83F3;
pub const GL_LUMINANCE32F_ARB: GlEnum = 0x8818;
pub const GL_LUMINANCE_ALPHA32F_ARB: GlEnum = 0x8819;
pub const GL_RGBA16F_ARB: GlEnum = 0x881A;
pub const GL_RGB16F_ARB: GlEnum = 0x881B;
pub const GL_LUMINANCE16F_ARB: GlEnum = 0x881E;
pub const GL_LUMINANCE_ALPHA16F_ARB: GlEnum = 0x881F;
pub const GL_RGBA32F_ARB: GlEnum = 0x8814;
pub const GL_RGB32F_ARB: GlEnum = 0x8815;
pub const GL_NEAREST: GlEnum = 0x2600;
pub const GL_LINEAR: GlEnum = 0x2601;
pub const GL_NEAREST_MIPMAP_NEAREST: GlEnum = 0x2700;
pub const GL_LINEAR_MIPMAP_NEAREST: GlEnum = 0x2701;
pub const GL_NEAREST_MIPMAP_LINEAR: GlEnum = 0x2702;
pub const GL_LINEAR_MIPMAP_LINEAR: GlEnum = 0x2703;
pub const GL_REPEAT: GlEnum = 0x2901;
pub const GL_CLAMP: GlEnum = 0x2900;
pub const GL_CLAMP_TO_EDGE: GlEnum = 0x812F;
pub const GL_CLAMP_TO_BORDER: GlEnum = 0x812D;
pub const GL_UNSIGNED_BYTE: GlEnum = 0x1401;
pub const GL_FLOAT: GlEnum = 0x1406;
pub const GL_LEQUAL: GlEnum = 0x0203;
pub const GL_TEXTURE_MAG_FILTER: GlEnum = 0x2800;
pub const GL_TEXTURE_MIN_FILTER: GlEnum = 0x2801;
pub const GL_TEXTURE_WRAP_S: GlEnum = 0x2802;
pub const GL_TEXTURE_WRAP_T: GlEnum = 0x2803;
pub const GL_TEXTURE_WRAP_R: GlEnum = 0x8072;
pub const GL_TEXTURE_BORDER_COLOR: GlEnum = 0x1004;
pub const GL_TEXTURE_MAX_ANISOTROPY_EXT: GlEnum = 0x84FE;
pub const GL_TEXTURE_LOD_BIAS_EXT: GlEnum = 0x8501;
pub const GL_DEPTH_TEXTURE_MODE_ARB: GlEnum = 0x884B;
pub const GL_TEXTURE_COMPARE_MODE_ARB: GlEnum = 0x884C;
pub const GL_TEXTURE_COMPARE_FUNC_ARB: GlEnum = 0x884D;
pub const GL_COMPARE_R_TO_TEXTURE_ARB: GlEnum = 0x884E;
pub const GL_NONE: GlEnum = 0;
/// DEDUP: gl_local.h `GL_KEEP_UNIT = -1`.
pub const GL_KEEP_UNIT: i32 = -1;
pub const GL_TEXTURE0_ARB: GlEnum = 0x84C0;
pub const GL_GENERATE_MIPMAP_SGIS: GlEnum = 0x8191;
pub const GL_GENERATE_MIPMAP_HINT_SGIS: GlEnum = 0x8192;
pub const GL_NICEST: GlEnum = 0x4608;
/// Blend-режимы `Image_ApplyFilter` (gl_export.h).
pub const GL_MODULATE: GlEnum = 0x2100;
pub const GL_DECAL: GlEnum = 0x2103;
pub const GL_BLEND: GlEnum = 0x0BE2;
pub const GL_REPLACE: GlEnum = 0x1E01;
pub const GL_ADD: GlEnum = 0x0104;
pub const GL_ADD_SIGNED: GlEnum = 0x8574;

// ========================= внешние возможности ==========================

/// Замена глобалок `GL_Support(...)` + нужных cvar/glConfig/glw_state.
/// Все решения GL_TextureFormat / Round / TexFilter / Upload берутся отсюда.
#[derive(Clone, Debug)]
pub struct GlCaps {
    pub compress_textures: bool,        // cvar gl_compress_textures
    pub texture_compression_ext: bool,  // GL_TEXTURE_COMPRESSION_EXT
    pub arb_texture_npot_ext: bool,     // GL_ARB_TEXTURE_NPOT_EXT
    pub arb_texture_float_ext: bool,    // GL_ARB_TEXTURE_FLOAT_EXT
    pub arb_depth_float_ext: bool,      // GL_ARB_DEPTH_FLOAT_EXT
    pub luminance_textures: bool,       // cvar gl_luminance_textures
    pub desktop_bits_pixel: u32,        // glw_state.desktopBitsPixel
    pub cubemap_ext: bool,              // GL_TEXTURECUBEMAP_EXT
    pub seamless_cubemap_ext: bool,     // GL_ARB_SEAMLESS_CUBEMAP
    pub sgis_mipmaps_ext: bool,         // GL_SGIS_MIPMAPS_EXT
    pub texture_3d_ext: bool,           // GL_TEXTURE_3D_EXT
    pub clamp_to_edge_ext: bool,        // GL_CLAMPTOEDGE_EXT
    pub clamp_texborder_ext: bool,      // GL_CLAMP_TEXBORDER_EXT
    pub anisotropy_ext: bool,           // GL_ANISOTROPY_EXT
    pub lod_bias_ext: bool,             // GL_TEXTURE_LODBIAS
    pub max_2d_texture_size: u32,
    pub max_2d_rectangle_size: u32,
    pub max_cubemap_size: u32,
    pub tex_rectangle_target: GlEnum,
    pub round_down: bool, // cvar gl_round_down
    pub skymip: i32,      // cvar gl_skymip
    pub picmip: i32,      // cvar gl_picmip
    pub anisotropy: f32,
    pub lod_bias: f32,
    pub max_anisotropy: f32,
    pub max_lod_bias: f32,
}

impl Default for GlCaps {
    fn default() -> Self {
        Self {
            compress_textures: false,
            texture_compression_ext: false,
            arb_texture_npot_ext: true,
            arb_texture_float_ext: false,
            arb_depth_float_ext: false,
            luminance_textures: false,
            desktop_bits_pixel: 32,
            cubemap_ext: true,
            seamless_cubemap_ext: false,
            sgis_mipmaps_ext: false,
            texture_3d_ext: true,
            clamp_to_edge_ext: true,
            clamp_texborder_ext: false,
            anisotropy_ext: false,
            lod_bias_ext: false,
            max_2d_texture_size: 4096,
            max_2d_rectangle_size: 4096,
            max_cubemap_size: 4096,
            tex_rectangle_target: GL_TEXTURE_RECTANGLE_EXT,
            round_down: false,
            skymip: 0,
            picmip: 0,
            anisotropy: 1.0,
            lod_bias: 0.0,
            max_anisotropy: 16.0,
            max_lod_bias: 10.0,
        }
    }
}

/// Запрос загрузки одного уровня/стороны в GL (замена pglTexImage*/Sub*).
#[derive(Debug)]
pub struct UploadRequest<'a> {
    pub target: GlEnum,
    pub format: i32,
    pub in_format: GlEnum,
    pub data_type: GlEnum,
    pub level: i32,
    pub side: i32,
    pub width: u32,
    pub height: u32,
    pub depth: u32,
    pub sub_image: bool,
    pub compressed: bool,
    pub data: &'a [u8],
}

/// GL-бэкенд: все `pgl*` из gl_image.c.
///
/// REALIZATION: дефолтные методы трейта — пустые no-op (шов без паники):
/// upload/cache-логика крейта работает и с no-op бэкендом, просто GL-
/// вызовы не уходят в железо. Реальный железный путь — [`RealGl`]
/// (конкретный FFI в libGL); для тестов без GPU — [`NullGlBackend`] /
/// [`RecordingGlBackend`]. Интегратор с собственным контекстом может
/// реализовать трейт сам; наследовать дефолты молча не рекомендуется —
/// они нужны только швам, которые сознательно ничего не рисуют.
pub trait GlBackend {
    fn select_texture(&mut self, _tmu: i32) {}
    fn enable(&mut self, _target: GlEnum) {}
    fn disable(&mut self, _target: GlEnum) {}
    fn bind_texture(&mut self, _target: GlEnum, _id: u32) {}
    fn delete_texture(&mut self, _id: u32) {}
    fn tex_parameteri(&mut self, _target: GlEnum, _pname: GlEnum, _param: i32) {}
    fn tex_parameterf(&mut self, _target: GlEnum, _pname: GlEnum, _param: f32) {}
    fn tex_parameterfv(&mut self, _target: GlEnum, _pname: GlEnum, _param: [f32; 4]) {}
    fn upload(&mut self, _req: &UploadRequest<'_>) {}
    fn generate_mipmaps(&mut self, _target: GlEnum) {}
}

/// No-op бэкенд: вся upload/cache-логика реальная, GL-вызовы отброшены
/// (юнит-тесты логики, headless-прогоны).
pub struct NullGlBackend;
impl GlBackend for NullGlBackend {}

/// Legacy-имя no-op бэкенда (API PASS 1), теперь алиас на [`NullGlBackend`].
#[deprecated(note = "use NullGlBackend; TodoGlBackend kept only as a compatibility alias and no longer panics")]
pub type TodoGlBackend = NullGlBackend;

/// Бэкенд, записывающий запросы вместо GL-вызовов (без контекста):
/// уровни мипов, бинды, параметры, удаления — для тестов и интегратора.
#[derive(Clone, Debug, Default)]
pub struct RecordingGlBackend {
    pub uploads: Vec<RecordedUpload>,
    pub binds: Vec<(GlEnum, u32)>,
    pub params_i: Vec<(GlEnum, GlEnum, i32)>,
    pub params_f: Vec<(GlEnum, GlEnum, f32)>,
    pub params_fv: Vec<(GlEnum, GlEnum, [f32; 4])>,
    pub enables: Vec<GlEnum>,
    pub disables: Vec<GlEnum>,
    pub selects: Vec<i32>,
    pub mipmap_generates: Vec<GlEnum>,
    pub deleted: Vec<u32>,
}

/// Один записанный [`UploadRequest`] (данные скопированы).
#[derive(Clone, Debug, PartialEq)]
pub struct RecordedUpload {
    pub target: GlEnum,
    pub format: i32,
    pub in_format: GlEnum,
    pub data_type: GlEnum,
    pub level: i32,
    pub side: i32,
    pub width: u32,
    pub height: u32,
    pub depth: u32,
    pub sub_image: bool,
    pub compressed: bool,
    pub data: Vec<u8>,
}

impl GlBackend for RecordingGlBackend {
    fn select_texture(&mut self, tmu: i32) {
        self.selects.push(tmu);
    }
    fn enable(&mut self, target: GlEnum) {
        self.enables.push(target);
    }
    fn disable(&mut self, target: GlEnum) {
        self.disables.push(target);
    }
    fn bind_texture(&mut self, target: GlEnum, id: u32) {
        self.binds.push((target, id));
    }
    fn delete_texture(&mut self, id: u32) {
        self.deleted.push(id);
    }
    fn tex_parameteri(&mut self, target: GlEnum, pname: GlEnum, param: i32) {
        self.params_i.push((target, pname, param));
    }
    fn tex_parameterf(&mut self, target: GlEnum, pname: GlEnum, param: f32) {
        self.params_f.push((target, pname, param));
    }
    fn tex_parameterfv(&mut self, target: GlEnum, pname: GlEnum, param: [f32; 4]) {
        self.params_fv.push((target, pname, param));
    }
    fn upload(&mut self, req: &UploadRequest<'_>) {
        self.uploads.push(RecordedUpload {
            target: req.target,
            format: req.format,
            in_format: req.in_format,
            data_type: req.data_type,
            level: req.level,
            side: req.side,
            width: req.width,
            height: req.height,
            depth: req.depth,
            sub_image: req.sub_image,
            compressed: req.compressed,
            data: req.data.to_vec(),
        });
    }
    fn generate_mipmaps(&mut self, target: GlEnum) {
        self.mipmap_generates.push(target);
    }
}

// ---- реальный OpenGL FFI (platform realization, стиль W3-B003 RealGl) ----
//
// Поднабор C API OpenGL 1.0–1.3 + compressed ARB-варианты объявлен здесь
// вручную; линкуется системная libGL (`#[link(name = "GL")]`), внешних
// крейтов нет. Контекст крейт не создаёт и не требует: все вызовы идут в
// текущий контекст, который создал интегратор (glX/EGL/SDL) — вызывать
// без текущего контекста нельзя. Маппинг на C (`GL_TextureImage` /
// `GL_TextureImageDXT` / `GL_GenerateMipmaps` / `GL_SelectTexture`):
// 1D -> *1D, 3D -> *3D, cube -> *2D по `GL_TEXTURE_CUBE_MAP_POSITIVE_X_ARB
// + side`, sub_image -> TexSubImage*, compressed -> CompressedTexImage*
// (размер = длина данных запроса, как `size` в C).
use std::ffi::c_void;

#[link(name = "GL")]
extern "C" {
    fn glActiveTexture(tex: GlEnum);
    fn glClientActiveTexture(tex: GlEnum);
    fn glEnable(cap: GlEnum);
    fn glDisable(cap: GlEnum);
    fn glBindTexture(target: GlEnum, tex: u32);
    fn glDeleteTextures(n: i32, textures: *const u32);
    fn glTexParameteri(target: GlEnum, pname: GlEnum, param: i32);
    fn glTexParameterf(target: GlEnum, pname: GlEnum, param: f32);
    fn glTexParameterfv(target: GlEnum, pname: GlEnum, params: *const f32);
    fn glHint(target: GlEnum, mode: GlEnum);
    fn glGetError() -> GlEnum;
    fn glTexImage1D(target: GlEnum, level: i32, internal_format: i32, width: i32, border: i32, format: GlEnum, ty: GlEnum, pixels: *const c_void);
    fn glTexImage2D(target: GlEnum, level: i32, internal_format: i32, width: i32, height: i32, border: i32, format: GlEnum, ty: GlEnum, pixels: *const c_void);
    fn glTexImage3D(target: GlEnum, level: i32, internal_format: i32, width: i32, height: i32, depth: i32, border: i32, format: GlEnum, ty: GlEnum, pixels: *const c_void);
    fn glTexSubImage1D(target: GlEnum, level: i32, xoffset: i32, width: i32, format: GlEnum, ty: GlEnum, pixels: *const c_void);
    fn glTexSubImage2D(target: GlEnum, level: i32, xoffset: i32, yoffset: i32, width: i32, height: i32, format: GlEnum, ty: GlEnum, pixels: *const c_void);
    fn glTexSubImage3D(target: GlEnum, level: i32, xoffset: i32, yoffset: i32, zoffset: i32, width: i32, height: i32, depth: i32, format: GlEnum, ty: GlEnum, pixels: *const c_void);
    fn glCompressedTexImage1D(target: GlEnum, level: i32, internal_format: i32, width: i32, border: i32, image_size: i32, data: *const c_void);
    fn glCompressedTexImage2D(target: GlEnum, level: i32, internal_format: i32, width: i32, height: i32, border: i32, image_size: i32, data: *const c_void);
    fn glCompressedTexImage3D(target: GlEnum, level: i32, internal_format: i32, width: i32, height: i32, depth: i32, border: i32, image_size: i32, data: *const c_void);
    fn glCompressedTexSubImage1D(target: GlEnum, level: i32, xoffset: i32, width: i32, format: i32, image_size: i32, data: *const c_void);
    fn glCompressedTexSubImage2D(target: GlEnum, level: i32, xoffset: i32, yoffset: i32, width: i32, height: i32, format: i32, image_size: i32, data: *const c_void);
    fn glCompressedTexSubImage3D(target: GlEnum, level: i32, xoffset: i32, yoffset: i32, zoffset: i32, width: i32, height: i32, depth: i32, format: i32, image_size: i32, data: *const c_void);
}

/// Реальный GL-бэкенд поверх [`GlBackend`]: каждый метод — прямой вызов
/// соответствующего `gl*` в текущий контекст (как `pgl*` в оригинале;
/// ARB-варианты Compressed* мапятся на core-сигнатуры libGL).
/// `generate_mipmaps` повторяет C SGIS-путь: `glHint(GL_GENERATE_MIPMAP_
/// HINT_SGIS, GL_NICEST)` + `glTexParameteri(target, GL_GENERATE_MIPMAP_
/// SGIS, GL_TRUE)` + сброс очереди ошибок `glGetError`.
#[derive(Debug, Default, Clone, Copy)]
pub struct RealGl;

impl RealGl {
    pub fn new() -> Self {
        Self
    }
    /// `glGetError()` текущего контекста (GL_NO_ERROR = 0 при успехе).
    pub fn get_error(&self) -> GlEnum {
        unsafe { glGetError() }
    }
}

impl GlBackend for RealGl {
    fn select_texture(&mut self, tmu: i32) {
        if tmu < 0 {
            return;
        }
        let unit = GL_TEXTURE0_ARB + tmu as GlEnum;
        unsafe {
            glActiveTexture(unit);
            glClientActiveTexture(unit);
        }
    }
    fn enable(&mut self, target: GlEnum) {
        unsafe { glEnable(target) }
    }
    fn disable(&mut self, target: GlEnum) {
        unsafe { glDisable(target) }
    }
    fn bind_texture(&mut self, target: GlEnum, id: u32) {
        unsafe { glBindTexture(target, id) }
    }
    fn delete_texture(&mut self, id: u32) {
        if id != 0 {
            unsafe { glDeleteTextures(1, &id) }
        }
    }
    fn tex_parameteri(&mut self, target: GlEnum, pname: GlEnum, param: i32) {
        unsafe { glTexParameteri(target, pname, param) }
    }
    fn tex_parameterf(&mut self, target: GlEnum, pname: GlEnum, param: f32) {
        unsafe { glTexParameterf(target, pname, param) }
    }
    fn tex_parameterfv(&mut self, target: GlEnum, pname: GlEnum, param: [f32; 4]) {
        unsafe { glTexParameterfv(target, pname, param.as_ptr()) }
    }
    fn upload(&mut self, req: &UploadRequest<'_>) {
        let target = if req.target == GL_TEXTURE_CUBE_MAP_ARB {
            GL_TEXTURE_CUBE_MAP_POSITIVE_X_ARB + req.side.max(0) as GlEnum
        } else {
            req.target
        };
        let ptr: *const c_void = if req.data.is_empty() {
            std::ptr::null()
        } else {
            req.data.as_ptr().cast()
        };
        let (w, h, d) = (req.width as i32, req.height as i32, req.depth.max(1) as i32);
        let size = req.data.len() as i32;
        unsafe {
            if req.compressed {
                if target == GL_TEXTURE_1D {
                    if req.sub_image {
                        glCompressedTexSubImage1D(target, req.level, 0, w, req.format, size, ptr);
                    } else {
                        glCompressedTexImage1D(target, req.level, req.format, w, 0, size, ptr);
                    }
                } else if req.target == GL_TEXTURE_3D {
                    if req.sub_image {
                        glCompressedTexSubImage3D(target, req.level, 0, 0, 0, w, h, d, req.format, size, ptr);
                    } else {
                        glCompressedTexImage3D(target, req.level, req.format, w, h, d, 0, size, ptr);
                    }
                } else if req.sub_image {
                    glCompressedTexSubImage2D(target, req.level, 0, 0, w, h, req.format, size, ptr);
                } else {
                    glCompressedTexImage2D(target, req.level, req.format, w, h, 0, size, ptr);
                }
            } else if target == GL_TEXTURE_1D {
                if req.sub_image {
                    glTexSubImage1D(target, req.level, 0, w, req.in_format, req.data_type, ptr);
                } else {
                    glTexImage1D(target, req.level, req.format, w, 0, req.in_format, req.data_type, ptr);
                }
            } else if req.target == GL_TEXTURE_3D {
                if req.sub_image {
                    glTexSubImage3D(target, req.level, 0, 0, 0, w, h, d, req.in_format, req.data_type, ptr);
                } else {
                    glTexImage3D(target, req.level, req.format, w, h, d, 0, req.in_format, req.data_type, ptr);
                }
            } else if req.sub_image {
                glTexSubImage2D(target, req.level, 0, 0, w, h, req.in_format, req.data_type, ptr);
            } else {
                glTexImage2D(target, req.level, req.format, w, h, 0, req.in_format, req.data_type, ptr);
            }
        }
    }
    fn generate_mipmaps(&mut self, target: GlEnum) {
        unsafe {
            glHint(GL_GENERATE_MIPMAP_HINT_SGIS, GL_NICEST);
            glTexParameteri(target, GL_GENERATE_MIPMAP_SGIS, 1); // GL_TRUE
            let _ = glGetError(); // C: clear error queue on mips generate
        }
    }
}

/// Внешний кодек (libjpeg и т.п.). JPG в оригинале нет — сюда подключается libjpeg.
pub trait Decoder {
    fn decode(&self, name: &str, data: &[u8]) -> Result<RgbData, ImageError>;
}

/// JPG-шов: требует libjpeg (в C такого пути нет вообще). Без внешнего
/// кодека возвращает `Err(UnsupportedFormat)` — вызывающие (`load_texture`)
/// трактуют это как «картинка не загрузилась» (0), а не паникуют.
/// Интегратор подключает сюда свой `Decoder` на libjpeg/zune-jpeg.
pub struct JpegDecoder;
impl Decoder for JpegDecoder {
    fn decode(&self, _name: &str, _data: &[u8]) -> Result<RgbData, ImageError> {
        Err(ImageError::UnsupportedFormat(
            "jpg: libjpeg не подключён (Decoder-трейт — точка подключения внешнего кодека)".to_string(),
        ))
    }
}

/// Универсальный шов-декодер для форматов без реализации: всегда
/// `Err(UnsupportedFormat)` с именем формата (имя структуры — legacy
/// из PASS 1, сохранено ради API).
pub struct TodoDecoder(pub &'static str);
impl Decoder for TodoDecoder {
    fn decode(&self, name: &str, _data: &[u8]) -> Result<RgbData, ImageError> {
        Err(ImageError::UnsupportedFormat(format!(
            "декодер '{}' для {} не реализован (внешний кодек)",
            self.0, name
        )))
    }
}

/// Источник картинок для script-программ (`R_LoadImage` else-ветка = FS_LoadImage).
pub trait ImageLoader {
    fn load(&mut self, name: &str, buf: Option<&[u8]>) -> Option<RgbData>;
}
impl<F: FnMut(&str, Option<&[u8]>) -> Option<RgbData>> ImageLoader for F {
    fn load(&mut self, name: &str, buf: Option<&[u8]>) -> Option<RgbData> {
        self(name, buf)
    }
}

// ============================== хелперы ==================================

/// DEDUP: `Com_HashKey` из crclib.c — дословно.
pub fn com_hash_key(s: &str, hash_size: u32) -> u32 {
    if hash_size == 0 {
        return 0;
    }
    let mut hash: u32 = 0;
    for (i, &b) in s.as_bytes().iter().enumerate() {
        hash = (hash.wrapping_add(i as u32)).wrapping_mul(37).wrapping_add(b.to_ascii_lowercase() as u32);
    }
    hash % hash_size
}

/// DEDUP: `NearestPOW` из mathlib.c — дословно.
pub fn nearest_pow(value: i32, round_down: bool) -> i32 {
    let mut n: i32 = 1;
    if value <= 0 {
        return 1;
    }
    while n < value {
        n <<= 1;
    }
    if round_down && n > value {
        n >>= 1;
    }
    n
}

pub fn bound<T: PartialOrd + Copy>(lo: T, v: T, hi: T) -> T {
    if v < lo {
        lo
    } else if v > hi {
        hi
    } else {
        v
    }
}

/// Таблица из R_InitImages: r_luminanceTable[i] = [i*0.299, i*0.587, i*0.114].
pub fn luminance_table() -> [[f32; 3]; 256] {
    let mut t = [[0.0f32; 3]; 256];
    for (i, e) in t.iter_mut().enumerate() {
        let f = i as f32;
        e[0] = f * 0.299;
        e[1] = f * 0.587;
        e[2] = f * 0.114;
    }
    t
}

pub fn luminance_of(r: u8, g: u8, b: u8, table: &[[f32; 3]; 256]) -> u8 {
    (table[r as usize][0] + table[g as usize][1] + table[b as usize][2]) as u8
}

/// DEDUP: BuildGammaTable из gamma.c. Возвращает (gammatable, texgammatable).
/// TextureToGamma использует первую, TextureToTexGamma — вторую.
pub fn build_gamma_tables(gamma: f32, tex_gamma: f32) -> ([u8; 256], [u8; 256]) {
    let g = bound(1.8f32, gamma, 7.0);
    let tg = bound(1.0f32, tex_gamma, 15.0);
    let g1 = tg * (1.0 / g);
    let mut tex_table = [0u8; 256];
    let mut gamma_table = [0u8; 256];
    for i in 0..256 {
        let inf = (255.0 * (i as f32 / 255.0).powf(g1)) as i32;
        tex_table[i] = bound(0, inf, 255) as u8;
    }
    for i in 0..256 {
        let f = 255.0 * (i as f64 / 255.0).powf(2.2 / tg as f64);
        let inf = (f + 0.5) as i32;
        gamma_table[i] = bound(0, inf, 255) as u8;
    }
    (gamma_table, tex_table)
}

/// Image_LightGamma из img_utils.c (используется GL_ProcessTexture).
pub fn light_gamma(pic: &mut RgbData, tex_gamma: f32) {
    if pic.typ != PixFormat::Rgba32 {
        return;
    }
    let tg = bound(1.8f32, tex_gamma, 7.0);
    let mut table = [0u8; 256];
    for (i, e) in table.iter_mut().enumerate() {
        let f = 255.0 * (i as f64 / 255.0).powf(2.2 / tg as f64);
        let inf = (f + 0.5) as i32;
        *e = bound(0, inf, 255) as u8;
    }
    for px in pic.buffer.chunks_exact_mut(4) {
        px[0] = table[px[0] as usize];
        px[1] = table[px[1] as usize];
        px[2] = table[px[2] as usize];
    }
}

/// DEDUP: диапазоны hue-замены из mod_local.h (remapping info).
pub const SUIT_HUE_START: usize = 192;
pub const SUIT_HUE_END: usize = 223;
pub const PLATE_HUE_START: usize = 160;
pub const PLATE_HUE_END: usize = 191;

/// `Image_PaletteHueReplace` из img_utils.c: палитра 24-битная (3 байта/
/// запись), записи `start..=end`, hue = newHue * 360/255. Дословно,
/// с гардом индекса вместо выхода за буфер.
pub fn palette_hue_replace(pal_src: &mut [u8], new_hue: i32, start: usize, end: usize) {
    let hue = new_hue as f32 * (360.0f32 / 255.0f32);
    let entries = pal_src.len() / 3;
    for i in start..=end.min(entries.saturating_sub(1)) {
        let (mut r, mut g, mut b) = (
            pal_src[i * 3] as f32,
            pal_src[i * 3 + 1] as f32,
            pal_src[i * 3 + 2] as f32,
        );
        let maxcol = r.max(g).max(b) / 255.0f32;
        let mincol0 = r.min(g).min(b) / 255.0f32;
        if maxcol == 0.0 {
            continue;
        }
        let val = maxcol;
        let sat = (maxcol - mincol0) / maxcol;
        let mincol = val * (1.0f32 - sat);
        if hue <= 120.0 {
            b = mincol;
            if hue < 60.0 {
                r = val;
                g = mincol + hue * (val - mincol) / (120.0f32 - hue);
            } else {
                g = val;
                r = mincol + (120.0f32 - hue) * (val - mincol) / hue;
            }
        } else if hue <= 240.0 {
            r = mincol;
            if hue < 180.0 {
                g = val;
                b = mincol + (hue - 120.0f32) * (val - mincol) / (240.0f32 - hue);
            } else {
                b = val;
                g = mincol + (240.0f32 - hue) * (val - mincol) / (hue - 120.0f32);
            }
        } else {
            g = mincol;
            if hue < 300.0 {
                b = val;
                r = mincol + (hue - 240.0f32) * (val - mincol) / (360.0f32 - hue);
            } else {
                r = val;
                b = mincol + (360.0f32 - hue) * (val - mincol) / (hue - 240.0f32);
            }
        }
        pal_src[i * 3] = (r * 255.0) as u8;
        pal_src[i * 3 + 1] = (g * 255.0) as u8;
        pal_src[i * 3 + 2] = (b * 255.0) as u8;
    }
}

/// `Image_RemapInternal` из img_utils.c: только indexed-форматы; палитра
/// 32-бит конвертируется в 24-бит (`Image_ConvertPalTo24bit`), затем
/// suit/plate диапазоны перекрашиваются. `false` (без мутации палитры
/// вызывающим — в C это MsgDev) для прочих форматов / без палитры;
/// декомпрессию в RGBA делает вызывающий (в C — следующий шаг
/// `Image_DecompressInternal` в `Image_Process`, здесь — upload-путь).
pub fn image_remap(pic: &mut RgbData, top_color: i32, bottom_color: i32) -> bool {
    match pic.typ {
        PixFormat::Indexed24 => {}
        PixFormat::Indexed32 => {
            let Some(pal32) = pic.palette.clone() else {
                return false;
            };
            let mut pal24 = vec![0u8; 768];
            for i in 0..256 {
                let s = i * 4;
                if s + 2 < pal32.len() {
                    pal24[i * 3] = pal32[s];
                    pal24[i * 3 + 1] = pal32[s + 1];
                    pal24[i * 3 + 2] = pal32[s + 2];
                }
            }
            pic.palette = Some(pal24);
            pic.typ = PixFormat::Indexed24;
        }
        _ => return false,
    }
    let Some(palette) = pic.palette.as_mut() else {
        return false;
    };
    if palette.len() < 768 {
        return false;
    }
    palette_hue_replace(palette, top_color, SUIT_HUE_START, SUIT_HUE_END);
    palette_hue_replace(palette, bottom_color, PLATE_HUE_START, PLATE_HUE_END);
    true
}

/// Ядра `FILTER` из img_utils.c (`NUM_FILTERS` = 4, размер 5x5):
/// regular blur, light blur, find edges, emboss.
pub const FILTER_KERNELS: [[[f32; 5]; 5]; 4] = [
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
        [-0.7, -0.7, 0.0, 0.7, 0.7],
        [-0.7, -0.7, 0.0, 0.7, 0.7],
        [-0.7, 0.0, 0.7, 0.7, 0.7],
        [0.0, 0.7, 0.7, 0.7, 0.7],
    ],
];

/// `Image_ApplyFilter` из img_utils.c: 5x5 матрица с wrap-индексацией,
/// factor/bias/clamp, опциональный grayscale (NTSC), затем симуляция
/// TexEnv-blend с оригиналом; альфа не трогается. Перенос дословный,
/// включая C-масштаб grayscale (vout делится на 255 до blend) и ADD/
/// ADD_SIGNED (см. C: tmp в разной шкале, потом *255 с клампом).
/// Отклонения только в гардах: пустая картинка / индекс фильтра вне
/// `FILTER_KERNELS` / DXT (нет декомпрессии, в C — DecompressInternal)
/// дают `false` без мутации вместо UB.
pub fn image_apply_filter(pic: &mut RgbData, filter: &ImgFilter) -> bool {
    if pic.width == 0 || pic.height == 0 {
        return false;
    }
    let Some(kernel) = FILTER_KERNELS.get(filter.filter as usize) else {
        return false;
    };
    if pic.typ != PixFormat::Rgba32 && pic.force_rgba().is_err() {
        return false;
    }
    let (w, h) = (pic.width as i32, pic.height as i32);
    let src = pic.buffer.clone();
    let mut out = src.clone();
    for y in 0..h {
        for x in 0..w {
            let mut vout = [0.0f32; 3];
            for pos_x in 0..5i32 {
                for pos_y in 0..5i32 {
                    let img_x = (x - 2 + pos_x + w).rem_euclid(w);
                    let img_y = (y - 2 + pos_y + h).rem_euclid(h);
                    let o = ((img_y * w + img_x) * 4) as usize;
                    let k = kernel[pos_x as usize][pos_y as usize];
                    for c in 0..3 {
                        vout[c] += src.get(o + c).copied().unwrap_or(0) as f32 * k;
                    }
                }
            }
            for c in 0..3 {
                vout[c] = bound(0.0f32, vout[c] * filter.factor + filter.bias, 255.0f32);
            }
            if filter.flags & FILTER_GRAYSCALE != 0 {
                let avg = (vout[0] * 30.0 + vout[1] * 59.0 + vout[2] * 11.0) / 100.0;
                vout = [avg / 255.0; 3];
            }
            let o = ((y * w + x) * 4) as usize;
            for c in 0..3 {
                let src_n = src.get(o + c).copied().unwrap_or(0) as f32 / 255.0;
                let mut tmp = match filter.blend_func {
                    x if x == GL_ADD => vout[c] + src_n,
                    x if x == GL_BLEND => vout[c] * src_n * 2.0,
                    x if x == GL_ADD_SIGNED => (vout[c] + src_n) - 0.5,
                    x if x == GL_DECAL || x == GL_REPLACE => vout[c],
                    _ => vout[c] * src_n, // GL_MODULATE и default в C
                };
                tmp = bound(0.0f32, tmp * 255.0, 255.0f32);
                if o + c < out.len() {
                    out[o + c] = tmp as u8;
                }
            }
        }
    }
    pic.buffer = out;
    true
}

fn normalize_or_zero(v: [f32; 3]) -> [f32; 3] {
    // VectorNormalizeLength: возвращает длину; 0 -> вызывающий ставит (0,0,1).
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if len == 0.0 {
        return v;
    }
    [v[0] / len, v[1] / len, v[2] / len]
}

fn normal_rgba(mut n: [f32; 3]) -> [u8; 4] {
    if n == [0.0, 0.0, 0.0] {
        n = [0.0, 0.0, 1.0];
    }
    [
        (128.0 + 127.0 * n[0]) as u8,
        (128.0 + 127.0 * n[1]) as u8,
        (128.0 + 127.0 * n[2]) as u8,
        255,
    ]
}

fn valid_size(w: u32, h: u32) -> bool {
    w > 0 && h > 0 && w <= IMAGE_MAXWIDTH && h <= IMAGE_MAXHEIGHT
}

struct Cursor<'a> {
    data: &'a [u8],
    pos: usize,
}
impl<'a> Cursor<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }
    fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.pos)
    }
    fn u8(&mut self) -> Result<u8, ImageError> {
        let v = *self.data.get(self.pos).ok_or(ImageError::Truncated("u8"))?;
        self.pos += 1;
        Ok(v)
    }
    fn bytes(&mut self, n: usize) -> Result<&'a [u8], ImageError> {
        let end = self.pos.checked_add(n).ok_or(ImageError::Truncated("bytes"))?;
        let s = self.data.get(self.pos..end).ok_or(ImageError::Truncated("bytes"))?;
        self.pos = end;
        Ok(s)
    }
    fn skip(&mut self, n: usize) -> Result<(), ImageError> {
        self.bytes(n)?;
        Ok(())
    }
    fn u16le(&mut self) -> Result<u16, ImageError> {
        let b = self.bytes(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }
    fn i16le(&mut self) -> Result<i16, ImageError> {
        Ok(self.u16le()? as i16)
    }
    fn u32le(&mut self) -> Result<u32, ImageError> {
        let b = self.bytes(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn i32le(&mut self) -> Result<i32, ImageError> {
        Ok(self.u32le()? as i32)
    }
}

// ===================== чистые решения из gl_image.c ======================

/// GL_Target (gl_image.c:60).
pub fn gl_target_name(target: GlEnum) -> &'static str {
    match target {
        GL_TEXTURE_1D => "1D",
        GL_TEXTURE_2D => "2D",
        GL_TEXTURE_3D => "3D",
        GL_TEXTURE_CUBE_MAP_ARB => "Cube",
        GL_TEXTURE_RECTANGLE_EXT => "Rect",
        _ => "??",
    }
}

/// GL_CalcTextureSamples (577).
pub fn calc_texture_samples(flags: u32) -> i32 {
    if flags & IMAGE_HAS_COLOR != 0 {
        if flags & IMAGE_HAS_ALPHA != 0 {
            4
        } else {
            3
        }
    } else if flags & IMAGE_HAS_ALPHA != 0 {
        2
    } else {
        1
    }
}

/// GL_ImageFlagsFromSamples (589).
pub fn image_flags_from_samples(samples: i32) -> u32 {
    match samples {
        2 => IMAGE_HAS_ALPHA,
        3 => IMAGE_HAS_COLOR,
        4 => IMAGE_HAS_COLOR | IMAGE_HAS_ALPHA,
        _ => 0,
    }
}

/// GL_CalcImageSamples (606) — дословно.
pub fn calc_image_samples(s1: i32, s2: i32) -> i32 {
    if s1 == 1 {
        s2
    } else if s1 == 2 {
        if s2 == 3 || s2 == 4 {
            4
        } else {
            2
        }
    } else if s1 == 3 {
        if s2 == 2 || s2 == 4 {
            4
        } else {
            3
        }
    } else {
        s1
    }
}

fn shift_dim(v: i32, by: i32) -> i32 {
    if by > 0 {
        v >> bound(0, by, 30)
    } else if by < 0 {
        v << bound(0, -by, 30)
    } else {
        v
    }
}

/// GL_RoundImageDimensions (633). Капс вместо glConfig/cvar.
pub fn round_image_dimensions(width: &mut u16, height: &mut u16, flags: TexFlags, caps: &GlCaps, force: bool) {
    let mut sw = *width as i32;
    let mut sh = *height as i32;
    if flags & (TF_TEXTURE_1D | TF_TEXTURE_3D) != 0 {
        return;
    }
    if force || !caps.arb_texture_npot_ext {
        sw = nearest_pow(sw, caps.round_down);
        sh = nearest_pow(sh, caps.round_down);
    }
    if flags & TF_SKYSIDE != 0 {
        sw = shift_dim(sw, caps.skymip);
        sh = shift_dim(sh, caps.skymip);
    } else if flags & TF_NOPICMIP == 0 {
        sw = shift_dim(sw, caps.picmip);
        sh = shift_dim(sh, caps.picmip);
    }
    if flags & TF_CUBEMAP != 0 {
        while sw > caps.max_cubemap_size as i32 || sh > caps.max_cubemap_size as i32 {
            sw >>= 1;
            sh >>= 1;
        }
    } else if flags & TF_TEXTURE_RECTANGLE != 0 {
        while sw > caps.max_2d_rectangle_size as i32 || sh > caps.max_2d_rectangle_size as i32 {
            sw >>= 1;
            sh >>= 1;
        }
    } else {
        while sw > caps.max_2d_texture_size as i32 || sh > caps.max_2d_texture_size as i32 {
            sw >>= 1;
            sh >>= 1;
        }
    }
    if sw < 1 {
        sw = 1;
    }
    if sh < 1 {
        sh = 1;
    }
    *width = sw as u16;
    *height = sh as u16;
}

/// GL_TextureFormat (702). Мутирует *samples и сбрасывает TF_INTENSITY
/// в тех же ветках, что и C (float-ветка в C флаг НЕ сбрасывает).
pub fn texture_format(tex_flags: &mut TexFlags, samples: &mut i32, caps: &GlCaps) -> GlEnum {
    let compress = caps.compress_textures
        && (*tex_flags & TF_UNCOMPRESSED) == 0
        && caps.texture_compression_ext;
    let bits = caps.desktop_bits_pixel;
    let format: GlEnum;
    if *tex_flags & TF_DEPTHMAP != 0 {
        format = if *tex_flags & TF_FLOAT != 0 && caps.arb_depth_float_ext {
            GL_DEPTH_COMPONENT32F
        } else {
            GL_DEPTH_COMPONENT24
        };
        *tex_flags &= !TF_INTENSITY;
    } else if *tex_flags & TF_FLOAT != 0 && caps.arb_texture_float_ext {
        format = match *samples {
            1 => if bits == 16 { GL_LUMINANCE16F_ARB } else { GL_LUMINANCE32F_ARB },
            2 => if bits == 16 { GL_LUMINANCE_ALPHA16F_ARB } else { GL_LUMINANCE_ALPHA32F_ARB },
            3 => if bits == 16 { GL_RGB16F_ARB } else { GL_RGB32F_ARB },
            _ => if bits == 16 { GL_RGBA16F_ARB } else { GL_RGBA32F_ARB },
        };
    } else if compress {
        format = match *samples {
            1 => GL_COMPRESSED_LUMINANCE_ARB,
            2 => GL_COMPRESSED_LUMINANCE_ALPHA_ARB,
            3 => GL_COMPRESSED_RGB_ARB,
            _ => GL_COMPRESSED_RGBA_ARB,
        };
        if *tex_flags & TF_INTENSITY != 0 {
            *tex_flags &= !TF_INTENSITY;
            return GL_COMPRESSED_INTENSITY_ARB;
        }
        *tex_flags &= !TF_INTENSITY;
    } else {
        let mut f: GlEnum;
        match *samples {
            1 => f = GL_LUMINANCE8,
            2 => f = GL_LUMINANCE8_ALPHA8,
            3 => {
                if caps.luminance_textures && (*tex_flags & TF_UNCOMPRESSED) == 0 {
                    f = match bits {
                        16 => GL_LUMINANCE4,
                        32 => GL_LUMINANCE8,
                        _ => GL_LUMINANCE,
                    };
                    *samples = 1;
                } else {
                    f = match bits {
                        16 => GL_RGB5,
                        32 => GL_RGB8,
                        _ => GL_RGB,
                    };
                }
            }
            _ => {
                if caps.luminance_textures && (*tex_flags & TF_UNCOMPRESSED) == 0 {
                    f = match bits {
                        16 => GL_LUMINANCE4_ALPHA4,
                        32 => GL_LUMINANCE8_ALPHA8,
                        _ => GL_LUMINANCE_ALPHA,
                    };
                    *samples = 2;
                } else {
                    f = match bits {
                        16 => GL_RGBA4,
                        32 => GL_RGBA8,
                        _ => GL_RGBA,
                    };
                }
            }
        }
        if *tex_flags & TF_INTENSITY != 0 {
            f = GL_INTENSITY8;
        }
        *tex_flags &= !TF_INTENSITY;
        format = f;
    }
    format
}

/// R_SetTextureParameters: таблица gl_texturemode -> (min,mag).
/// Невалидная строка в C сама сбрасывает cvar в GL_LINEAR_MIPMAP_LINEAR.
pub fn texture_filters_from_mode(mode: &str) -> (GlEnum, GlEnum, bool) {
    let m = mode.to_ascii_lowercase();
    match m.as_str() {
        "gl_nearest" => (GL_NEAREST, GL_NEAREST, true),
        "gl_linear" => (GL_LINEAR, GL_LINEAR, true),
        "gl_nearest_mipmap_nearest" => (GL_NEAREST_MIPMAP_NEAREST, GL_NEAREST, true),
        "gl_linear_mipmap_nearest" => (GL_LINEAR_MIPMAP_NEAREST, GL_LINEAR, true),
        "gl_nearest_mipmap_linear" => (GL_NEAREST_MIPMAP_LINEAR, GL_NEAREST, true),
        "gl_linear_mipmap_linear" => (GL_LINEAR_MIPMAP_LINEAR, GL_LINEAR, true),
        _ => (GL_LINEAR_MIPMAP_LINEAR, GL_LINEAR, false),
    }
}

/// Имена форматов из R_TextureList_f (для списка текстур).
pub fn texture_format_short_name(format: i32) -> &'static str {
    match format as GlEnum {
        GL_COMPRESSED_RGBA_ARB => "CRGBA ",
        GL_COMPRESSED_RGB_ARB => "CRGB  ",
        GL_COMPRESSED_LUMINANCE_ALPHA_ARB => "CLA   ",
        GL_COMPRESSED_LUMINANCE_ARB => "CL    ",
        GL_COMPRESSED_ALPHA_ARB => "CA    ",
        GL_COMPRESSED_INTENSITY_ARB => "CI    ",
        GL_COMPRESSED_RGB_S3TC_DXT1_EXT => "DXT1c ",
        GL_COMPRESSED_RGBA_S3TC_DXT1_EXT => "DXT1a ",
        GL_COMPRESSED_RGBA_S3TC_DXT3_EXT => "DXT3  ",
        GL_COMPRESSED_RGBA_S3TC_DXT5_EXT => "DXT5  ",
        GL_RGBA => "RGBA  ",
        GL_RGBA8 => "RGBA8 ",
        GL_RGBA4 => "RGBA4 ",
        GL_RGB => "RGB   ",
        GL_RGB8 => "RGB8  ",
        GL_RGB5 => "RGB5  ",
        GL_LUMINANCE4_ALPHA4 => "L4A4  ",
        GL_LUMINANCE_ALPHA | GL_LUMINANCE8_ALPHA8 => "L8A8  ",
        GL_LUMINANCE4 => "L4    ",
        GL_LUMINANCE | GL_LUMINANCE8 => "L8    ",
        GL_ALPHA8 => "A8    ",
        GL_INTENSITY8 => "I8    ",
        GL_DEPTH_COMPONENT | GL_DEPTH_COMPONENT24 => "DEPTH24",
        GL_DEPTH_COMPONENT32F => "DEPTH32",
        GL_LUMINANCE16F_ARB => "L16F  ",
        GL_LUMINANCE32F_ARB => "L32F  ",
        GL_LUMINANCE_ALPHA16F_ARB => "LA16F ",
        GL_LUMINANCE_ALPHA32F_ARB => "LA32F ",
        GL_RGB16F_ARB => "RGB16F",
        GL_RGB32F_ARB => "RGB32F",
        GL_RGBA16F_ARB => "RGBA16F",
        GL_RGBA32F_ARB => "RGBA32F",
        _ => "????? ",
    }
}

pub fn encode_short_name(encode: i32) -> &'static str {
    match encode as u16 {
        DXT_ENCODE_COLOR_YCOCG => "YCoCg     ",
        DXT_ENCODE_NORMAL_AG_ORTHO => "ortho     ",
        DXT_ENCODE_NORMAL_AG_STEREO => "stereo    ",
        DXT_ENCODE_NORMAL_AG_PARABOLOID => "parabolic ",
        DXT_ENCODE_NORMAL_AG_QUARTIC => "quartic   ",
        DXT_ENCODE_NORMAL_AG_AZIMUTHAL => "azimuthal ",
        _ => "default   ",
    }
}

// ============================ ресемпл/мипы ===============================

/// GL_ResampleTexture (839). Вход — RGBA. В C результат пишется в
/// глобальный scaledImage; тут возвращается новый Vec.
/// Отклонение: чтения за границами дают 0 вместо UB/over-read.
pub fn resample_texture(
    source: &[u8],
    in_w: u32,
    in_h: u32,
    out_w: u32,
    out_h: u32,
    is_normal_map: bool,
) -> Vec<u8> {
    if out_w == 0 || out_h == 0 || in_w == 0 || in_h == 0 {
        return Vec::new();
    }
    let frac_step: u32 = in_w.wrapping_mul(0x10000) / out_w;
    let mut p1 = vec![0u32; out_w as usize];
    let mut p2 = vec![0u32; out_w as usize];
    let mut frac: u32 = frac_step >> 2;
    for e in p1.iter_mut() {
        *e = 4 * (frac >> 16);
        frac = frac.wrapping_add(frac_step);
    }
    frac = (frac_step >> 2).wrapping_mul(3);
    for e in p2.iter_mut() {
        *e = 4 * (frac >> 16);
        frac = frac.wrapping_add(frac_step);
    }
    let px = |row: i64, byte_off: u32, ch: usize| -> u8 {
        let idx = (row.max(0) as usize)
            .saturating_mul(in_w as usize)
            .saturating_add((byte_off / 4) as usize)
            .saturating_mul(4)
            .saturating_add(ch);
        source.get(idx).copied().unwrap_or(0)
    };
    let mut out = vec![0u8; (out_w * out_h * 4) as usize];
    for y in 0..out_h as i64 {
        let r1 = ((y as f32 + 0.25) * in_h as f32 / out_h as f32) as i64;
        let r2 = ((y as f32 + 0.75) * in_h as f32 / out_h as f32) as i64;
        for x in 0..out_w as usize {
            let o = (y as usize * out_w as usize + x) * 4;
            if is_normal_map {
                let mut n = [0.0f32; 3];
                for c in 0..3 {
                    n[c] = (px(r1, p1[x], c) as f32 / 127.0 - 1.0)
                        + (px(r1, p2[x], c) as f32 / 127.0 - 1.0)
                        + (px(r2, p1[x], c) as f32 / 127.0 - 1.0)
                        + (px(r2, p2[x], c) as f32 / 127.0 - 1.0);
                }
                if n == [0.0, 0.0, 0.0] {
                    n = [0.0, 0.0, 1.0];
                }
                let n = normalize_or_zero(n);
                out[o..o + 4].copy_from_slice(&normal_rgba(n));
            } else {
                for c in 0..4 {
                    let s = px(r1, p1[x], c) as u32
                        + px(r1, p2[x], c) as u32
                        + px(r2, p1[x], c) as u32
                        + px(r2, p2[x], c) as u32;
                    out[o + c] = (s >> 2) as u8;
                }
            }
        }
    }
    out
}

/// GL_ApplyGamma (928): in-place, только RGB, normalmap не трогает.
pub fn apply_gamma_inplace(buf: &mut [u8], is_normal_map: bool, gamma_table: &[u8; 256]) {
    if is_normal_map {
        return;
    }
    for px in buf.chunks_exact_mut(4) {
        px[0] = gamma_table[px[0] as usize];
        px[1] = gamma_table[px[1] as usize];
        px[2] = gamma_table[px[2] as usize];
    }
}

/// GL_BuildMipMap (953): in-place, уровень в 4 раза меньше. width/height —
/// в пикселях текущего уровня; результат пишется в начало того же буфера.
pub fn build_mipmap(buf: &mut [u8], width: u32, height: u32, is_normal_map: bool) {
    fn getv(buf: &[u8], i: usize, c: usize) -> u8 {
        buf.get(i + c).copied().unwrap_or(0)
    }
    let out_rows = height >> 1;
    let width_bytes = (width as usize) << 2;
    for y in 0..out_rows as usize {
        for x in 0..width as usize / 2 {
            let i00 = ((2 * y) * width as usize + 2 * x) * 4;
            let i10 = i00 + 4;
            let i01 = i00 + width_bytes;
            let i11 = i01 + 4;
            let o = (y * (width as usize / 2) + x) * 4;
            if is_normal_map {
                let mut n = [0.0f32; 3];
                for c in 0..3 {
                    n[c] = (getv(buf, i00, c) as f32 / 127.0 - 1.0)
                        + (getv(buf, i10, c) as f32 / 127.0 - 1.0)
                        + (getv(buf, i01, c) as f32 / 127.0 - 1.0)
                        + (getv(buf, i11, c) as f32 / 127.0 - 1.0);
                }
                if n == [0.0, 0.0, 0.0] {
                    n = [0.0, 0.0, 1.0];
                }
                let n = normalize_or_zero(n);
                buf[o..o + 4].copy_from_slice(&normal_rgba(n));
            } else {
                for c in 0..4 {
                    let s = getv(buf, i00, c) as u32 + getv(buf, i10, c) as u32 + getv(buf, i01, c) as u32 + getv(buf, i11, c) as u32;
                    if o + c < buf.len() {
                        buf[o + c] = (s >> 2) as u8;
                    }
                }
            }
        }
    }
}

/// GL_MakeLuminance (1053): RGB := luminance, альфа не трогается.
pub fn make_luminance_rgb(pic: &mut RgbData) {
    let table = luminance_table();
    for px in pic.buffer.chunks_exact_mut(4) {
        let l = luminance_of(px[0], px[1], px[2], &table);
        px[0] = l;
        px[1] = l;
        px[2] = l;
    }
}

/// Программные мип-уровни как в GL_GenerateMipmaps (софтверная ветка):
/// возвращает Vec<(w,h,level_buffer)> без базового уровня.
/// Alphacontrast-баг C сохранён: уровень заливается байтом `(pic_width >> level)`.
pub fn software_mipmap_levels(
    base: &[u8],
    width: u32,
    height: u32,
    pic_width: u32,
    flags: TexFlags,
) -> Vec<(u32, u32, Vec<u8>)> {
    if flags & TF_NOMIPMAP != 0 || base.is_empty() {
        return Vec::new();
    }
    let mut levels = Vec::new();
    let mut cur = base.to_vec();
    let (mut w, mut h) = (width, height);
    let mut level: u32 = 0;
    let is_normal = flags & TF_NORMALMAP != 0;
    while w > 1 || h > 1 {
        if flags & TF_ALPHACONTRAST != 0 {
            let v = ((pic_width >> level) & 0xFF) as u8;
            for b in cur.iter_mut() {
                *b = v;
            }
        } else {
            build_mipmap(&mut cur, w, h, is_normal);
        }
        w = (w + 1) >> 1;
        h = (h + 1) >> 1;
        level += 1;
        let n = (w * h * 4) as usize;
        let mut lvl = cur[..n.min(cur.len())].to_vec();
        lvl.resize(n, 0);
        levels.push((w, h, lvl));
        cur = levels.last().unwrap().2.clone();
    }
    levels
}

/// Image_DXTGetLinearSize (img_dds.c): дословно, включая depth-множитель.
pub fn dxt_linear_size(typ: PixFormat, width: u32, height: u32, depth: u32) -> usize {
    match typ {
        PixFormat::Dxt1 => (((width + 3) / 4) * ((height + 3) / 4) * depth * 8) as usize,
        PixFormat::Dxt3 | PixFormat::Dxt5 => (((width + 3) / 4) * ((height + 3) / 4) * depth * 16) as usize,
        PixFormat::Rgb24 | PixFormat::Bgr24 => (width * height * depth * 3) as usize,
        PixFormat::Rgba32 | PixFormat::Bgra32 => (width * height * depth * 4) as usize,
        _ => 0,
    }
}

// ============================ парсеры форматов ===========================

/// Image_LoadTGA (img_tga.c) — байт-в-байт логика, чтения с проверками
/// (в C чтения без проверок; на валидных файлах результат идентичен).
/// Отклонения: неизвестный image_type -> Err (в C пишет нули не читая вход).
pub fn load_tga(name: &str, data: &[u8], opts: &LoaderOpts) -> Result<RgbData, ImageError> {
    if data.len() < 18 {
        return Err(ImageError::TooShort("tga header"));
    }
    let mut cur = Cursor::new(data);
    let id_length = cur.u8()?;
    let _colormap_type = cur.u8()?;
    let image_type = cur.u8()?;
    let colormap_index = cur.u16le()?;
    let colormap_length = cur.u16le()?;
    let colormap_size = cur.u8()?;
    let _x_origin = cur.i16le()?;
    let _y_origin = cur.i16le()?;
    let width = cur.u16le()?;
    let height = cur.u16le()?;
    let pixel_size = cur.u8()?;
    let attributes = cur.u8()?;
    if id_length != 0 {
        cur.skip(id_length as usize)?;
    }
    if !valid_size(width as u32, height as u32) {
        return Err(ImageError::InvalidSize);
    }
    let mut palette = [[0u8; 4]; 256];
    match image_type {
        1 | 9 => {
            if pixel_size != 8 {
                return Err(ImageError::UnsupportedFormat("tga type 1/9: only 8-bit".into()));
            }
            if colormap_length > 256 {
                return Err(ImageError::UnsupportedFormat("tga: colormap > 256".into()));
            }
            if colormap_index != 0 {
                return Err(ImageError::UnsupportedFormat("tga: colormap_index unsupported".into()));
            }
            match colormap_size {
                24 => {
                    for e in palette.iter_mut().take(colormap_length as usize) {
                        let b = cur.u8()?;
                        let g = cur.u8()?;
                        let r = cur.u8()?;
                        *e = [r, g, b, 255];
                    }
                }
                32 => {
                    for e in palette.iter_mut().take(colormap_length as usize) {
                        let b = cur.u8()?;
                        let g = cur.u8()?;
                        let r = cur.u8()?;
                        let a = cur.u8()?;
                        *e = [r, g, b, a];
                    }
                }
                _ => return Err(ImageError::UnsupportedFormat("tga: colormap 24/32 only".into())),
            }
        }
        2 | 10 => {
            if pixel_size != 32 && pixel_size != 24 {
                return Err(ImageError::UnsupportedFormat("tga type 2/10: 24/32 only".into()));
            }
        }
        3 | 11 => {
            if pixel_size != 8 && pixel_size != 16 {
                return Err(ImageError::UnsupportedFormat("tga type 3/11: 8/16 only".into()));
            }
        }
        _ => return Err(ImageError::UnsupportedFormat(format!("tga image_type {image_type}"))),
    }

    let mut flags = 0u32;
    if name.to_ascii_lowercase().contains("_luma") {
        flags |= IMAGE_HAS_LUMA;
    }
    let (cols, rows) = (width as usize, height as usize);
    let mut out = vec![0u8; cols * rows * 4];
    let top_origin = !opts.dontflip_tga && (attributes & 0x20) != 0;
    // В C: top-origin -> pixbuf с начала; иначе с последней строки,
    // row_inc = -columns*4*2. Эквивалент: dest_row = row или rows-1-row.
    let compressed = matches!(image_type, 9 | 10 | 11);

    let read_pixel = |cur: &mut Cursor<'_>| -> Result<[u8; 4], ImageError> {
        Ok(match image_type {
            1 | 9 => {
                let idx = cur.u8()?;
                if (idx as u32) < colormap_length as u32 {
                    let p = palette[idx as usize];
                    if p[3] != 255 {
                        // флаг выставит вызывающий по альфе пикселя
                    }
                    p
                } else {
                    [255, 255, 255, 255]
                }
            }
            2 | 10 => {
                let b = cur.u8()?;
                let g = cur.u8()?;
                let r = cur.u8()?;
                let a = if pixel_size == 32 { cur.u8()? } else { 255 };
                [r, g, b, a]
            }
            _ => {
                // 3 | 11 grayscale
                let v = cur.u8()?;
                let a = if pixel_size == 16 { cur.u8()? } else { 255 };
                [v, v, v, a]
            }
        })
    };

    let total = cols * rows;
    let mut written = 0usize;
    let mut cur_px = [0u8; 4];
    while written < total {
        let (count, run): (usize, bool) = if compressed {
            let hdr = cur.u8()?;
            (1 + (hdr & 0x7f) as usize, hdr & 0x80 != 0)
        } else {
            (1, false)
        };
        if run {
            cur_px = read_pixel(&mut cur)?;
        }
        for _ in 0..count {
            if written >= total {
                break;
            }
            if !run {
                cur_px = read_pixel(&mut cur)?;
            }
            let row = written / cols;
            let col = written % cols;
            let dest_row = if top_origin { row } else { rows - 1 - row };
            let o = (dest_row * cols + col) * 4;
            out[o..o + 4].copy_from_slice(&cur_px);
            if cur_px[3] != 255 {
                flags |= IMAGE_HAS_ALPHA;
            }
            if cur_px[0] != cur_px[1] || cur_px[1] != cur_px[2] {
                flags |= IMAGE_HAS_COLOR;
            }
            written += 1;
        }
    }
    Ok(RgbData {
        width,
        height,
        depth: 0,
        typ: PixFormat::Rgba32,
        flags,
        encode: 0,
        num_mips: 0,
        palette: None,
        buffer: out,
        fog_params: [0; 4],
    })
}

/// Image_SaveTGA (img_tga.c) -> байты вместо записи в файл.
pub fn save_tga(pix: &RgbData) -> Result<Vec<u8>, ImageError> {
    let pixel_size: usize = match pix.typ {
        PixFormat::Rgb24 | PixFormat::Bgr24 => 3,
        PixFormat::Rgba32 | PixFormat::Bgra32 => 4,
        _ => return Err(ImageError::UnsupportedFormat(format!("save_tga type {}", pix.typ.name()))),
    };
    let has_alpha = pix.flags & IMAGE_HAS_ALPHA != 0;
    let comment = b"Generated by Xash ImageLib";
    let px_bytes = pix.pixels() * pixel_size;
    let mut buf = vec![0u8; 18 + comment.len() + px_bytes];
    buf[0] = comment.len() as u8;
    buf[2] = 2;
    buf[12] = (pix.width & 0xFF) as u8;
    buf[13] = (pix.width >> 8) as u8;
    buf[14] = (pix.height & 0xFF) as u8;
    buf[15] = (pix.height >> 8) as u8;
    buf[16] = if has_alpha { 32 } else { 24 };
    buf[17] = if has_alpha { 8 } else { 0 };
    buf[18..18 + comment.len()].copy_from_slice(comment);
    let mut out = &mut buf[18 + comment.len()..];
    let swap = matches!(pix.typ, PixFormat::Rgb24 | PixFormat::Rgba32);
    for y in (0..pix.height as usize).rev() {
        for x in 0..pix.width as usize {
            let i = (y * pix.width as usize + x) * pixel_size;
            let p = &pix.buffer[i..i + pixel_size];
            if swap {
                out[0] = p[2];
                out[1] = p[1];
                out[2] = p[0];
            } else {
                out[0] = p[0];
                out[1] = p[1];
                out[2] = p[2];
            }
            if has_alpha && pixel_size == 4 {
                out[3] = p[3];
                out = &mut out[4..];
            } else {
                out = &mut out[3..];
            }
        }
    }
    Ok(buf)
}

/// Image_LoadBMP (img_bmp.c) — дословно, включая pad-формулы, 1/4/8/16/24/32bpp,
/// qfont-хак и overview green->alpha. Отклонения только в проверках границ
/// (в C palette/memcpy без проверок) и в том, что `bitmapDataOffset`
/// игнорируется точно как в C (данные читаются сразу после палитры).
pub fn load_bmp(name: &str, data: &[u8], opts: &LoaderOpts) -> Result<RgbData, ImageError> {
    // C: filesize < sizeof(bmp_t)=52 -> false; фактически читает 2+52.
    if data.len() < 54 {
        return Err(ImageError::TooShort("bmp header"));
    }
    let mut cur = Cursor::new(data);
    let magic = cur.bytes(2)?;
    let file_size = cur.u32le()?;
    let reserved0 = cur.u32le()?;
    let _data_offset = cur.u32le()?;
    let header_size = cur.u32le()?;
    let width_i = cur.i32le()?;
    let height_i = cur.i32le()?;
    let planes = cur.u16le()?;
    let bits_per_pixel = cur.u16le()?;
    let compression = cur.u32le()?;
    let _data_size = cur.u32le()?;
    let _h_res = cur.u32le()?;
    let _v_res = cur.u32le()?;
    let mut colors = cur.u32le()?;
    let _important = cur.u32le()?;
    let _ = file_size; // C только ворнит при fileSize != filesize

    if reserved0 != 0 || planes != 1 {
        return Err(ImageError::InvalidHeader("bmp reserved/planes"));
    }
    if magic != b"BM" {
        return Err(ImageError::InvalidHeader("bmp: only Windows BMP"));
    }
    if header_size != 0x28 {
        return Err(ImageError::InvalidHeader("bmp: header size != 0x28"));
    }
    if compression != 0 {
        return Err(ImageError::InvalidHeader("bmp: only uncompressed (BI_RGB)"));
    }
    let columns_i = width_i;
    let rows_i = height_i.checked_abs().unwrap_or(i32::MAX);
    if !valid_size(columns_i.max(0) as u32, rows_i.max(0) as u32) {
        return Err(ImageError::InvalidSize);
    }
    let (columns, rows) = (columns_i as usize, rows_i as usize);

    let mut flags = 0u32;
    let load_qfont = name.len() >= 20 && &name[..20] == "#XASH_SYSTEMFONT_001";
    if load_qfont {
        flags |= IMAGE_HAS_ALPHA;
    }

    // палитра в файловом порядке BGRA
    let mut palette = [[0u8; 4]; 256];
    if bits_per_pixel <= 8 {
        let cb_pal: usize = if colors == 0 {
            colors = 256;
            ((1usize << bits_per_pixel) * 4)
        } else {
            (colors as usize) * 4
        };
        let raw = cur.bytes(cb_pal)?;
        for (i, e) in raw.chunks_exact(4).enumerate().take(256) {
            palette[i] = [e[0], e[1], e[2], e[3]];
        }
    }
    if opts.overview_loading && bits_per_pixel == 8 {
        for e in palette.iter_mut().take(colors as usize) {
            if e[0] == 0 && e[1] == 255 && e[2] == 0 {
                *e = [0, 0, 0, 0];
                flags |= IMAGE_HAS_ALPHA;
            } else {
                e[3] = 255;
            }
        }
    }

    let keep8 = opts.keep_8bit && bits_per_pixel == 8;
    let mut out_palette: Option<Vec<u8>> = None;
    let (typ, bpp_out): (PixFormat, usize) = if keep8 {
        let mut pal = vec![0u8; 1024];
        for i in 0..colors as usize {
            if i >= 256 {
                break;
            }
            pal[i * 4] = palette[i][2];
            pal[i * 4 + 1] = palette[i][1];
            pal[i * 4 + 2] = palette[i][0];
            pal[i * 4 + 3] = palette[i][3];
        }
        out_palette = Some(pal);
        flags |= IMAGE_HAS_COLOR;
        (PixFormat::Indexed32, 1)
    } else {
        (PixFormat::Rgba32, 4)
    };

    let pad: usize = match bits_per_pixel {
        1 => (((32 - (columns_i % 32)) / 8) % 4) as usize,
        4 => (((8 - (columns_i % 8)) / 2) % 4) as usize,
        16 => ((4 - ((columns_i * 2) % 4)) % 4) as usize,
        8 | 24 => {
            let bps = (columns_i * (bits_per_pixel as i32 >> 3)) as usize;
            (4 - (bps % 4)) % 4
        }
        _ => 0,
    };

    let mut out = vec![0u8; columns * rows * bpp_out];
    let pal_at = |palette: &[[u8; 4]; 256], idx: u8| -> [u8; 4] { palette[idx as usize] };

    for row in (0..rows).rev() {
        let mut pix = row * columns * bpp_out;
        let mut column_isize: isize = 0;
        while (column_isize as usize) < columns {
            let (mut r, mut g, mut b) = (0u8, 0u8, 0u8);
            match bits_per_pixel {
                1 => {
                    let byte = cur.u8()?;
                    column_isize -= 1; // хак C: column-- перед циклом на 8
                    for c in 0..8 {
                        let v = if byte & (128 >> c) != 0 { 0xFF } else { 0x00 };
                        r = v;
                        g = v;
                        b = v;
                        if bpp_out == 4 {
                            out[pix] = r;
                            out[pix + 1] = g;
                            out[pix + 2] = b;
                            out[pix + 3] = 0x00;
                            pix += 4;
                        }
                        column_isize += 1;
                        if column_isize as usize >= columns {
                            break;
                        }
                    }
                }
                4 => {
                    let byte = cur.u8()?;
                    for nib in [byte >> 4, byte & 0x0F] {
                        let p = pal_at(&palette, nib);
                        if load_qfont {
                            out[pix] = 255;
                            out[pix + 1] = 255;
                            out[pix + 2] = 255;
                            out[pix + 3] = p[2];
                            r = 255;
                            g = 255;
                            b = 255;
                        } else {
                            out[pix] = p[2];
                            out[pix + 1] = p[1];
                            out[pix + 2] = p[0];
                            out[pix + 3] = p[3];
                            r = p[2];
                            g = p[1];
                            b = p[0];
                        }
                        pix += 4;
                        column_isize += 1;
                        if column_isize as usize >= columns {
                            break;
                        }
                    }
                }
                8 => {
                    let idx = cur.u8()?;
                    let p = pal_at(&palette, idx);
                    r = p[2];
                    g = p[1];
                    b = p[0];
                    if opts.keep_8bit && bpp_out == 1 {
                        out[pix] = idx;
                        pix += 1;
                    } else if opts.keep_8bit {
                        // C пишет только индекс, но буфер аллоцирован bpp=1
                        // только при keep8&&8bpp; здесь bpp_out==4 не бывает
                        // при keep_8bit&&8bpp. Защитный путь:
                        out[pix] = idx;
                        pix += bpp_out;
                    } else {
                        out[pix] = r;
                        out[pix + 1] = g;
                        out[pix + 2] = b;
                        out[pix + 3] = p[3];
                        pix += 4;
                    }
                    column_isize += 1;
                }
                16 => {
                    let sp = cur.u16le()?;
                    // C: out0 = (sp&(31<<10))>>7 (синий в первом канале буфера!),
                    // out1 = (sp&(31<<5))>>2, out2 = (sp&31)<<3. Сохранено.
                    b = ((sp & (31 << 10)) >> 7) as u8;
                    g = ((sp & (31 << 5)) >> 2) as u8;
                    r = ((sp & 31) << 3) as u8;
                    out[pix] = b;
                    out[pix + 1] = g;
                    out[pix + 2] = r;
                    out[pix + 3] = 0xFF;
                    pix += 4;
                    column_isize += 1;
                }
                24 => {
                    b = cur.u8()?;
                    g = cur.u8()?;
                    r = cur.u8()?;
                    out[pix] = r;
                    out[pix + 1] = g;
                    out[pix + 2] = b;
                    out[pix + 3] = 0xFF;
                    pix += 4;
                    column_isize += 1;
                }
                32 => {
                    b = cur.u8()?;
                    g = cur.u8()?;
                    r = cur.u8()?;
                    let a = cur.u8()?;
                    out[pix] = r;
                    out[pix + 1] = g;
                    out[pix + 2] = b;
                    out[pix + 3] = a;
                    pix += 4;
                    if a != 255 {
                        flags |= IMAGE_HAS_ALPHA;
                    }
                    column_isize += 1;
                }
                _ => return Err(ImageError::UnsupportedFormat(format!("bmp bpp {bits_per_pixel}"))),
            }
            if !opts.keep_8bit && (r != g || g != b) {
                flags |= IMAGE_HAS_COLOR;
            }
            // циклы 1/4 уже сами продвинули column_isize на число пикселей
            if bits_per_pixel == 1 || bits_per_pixel == 4 {
                // column_isize уже актуальный
            }
        }
        if pad > 0 {
            cur.skip(pad)?;
        }
    }

    Ok(RgbData {
        width: columns as u16,
        height: rows as u16,
        depth: 0,
        typ,
        flags,
        encode: 0,
        num_mips: 0,
        palette: out_palette,
        buffer: out,
        fog_params: [0; 4],
    })
}

/// Image_SaveBMP (img_bmp.c) -> байты. Clipboard-ветка C пропущена.
pub fn save_bmp(pix: &RgbData) -> Result<Vec<u8>, ImageError> {
    let pixel_size: usize = match pix.typ {
        PixFormat::Indexed24 | PixFormat::Indexed32 => 1,
        PixFormat::Rgb24 => 3,
        PixFormat::Rgba32 => 4,
        _ => return Err(ImageError::UnsupportedFormat(format!("save_bmp type {}", pix.typ.name()))),
    };
    let bi_true_width = ((pix.width as usize + 3) & !3) as u32;
    let cb_bits = (bi_true_width as usize) * pix.height as usize * pixel_size;
    let cb_pal: usize = if pixel_size == 1 { 256 * 4 } else { 0 };
    let total = 2 + 52 + cb_pal + cb_bits;
    let mut buf = vec![0u8; total];
    buf[0] = b'B';
    buf[1] = b'M';
    let put32 = |buf: &mut [u8], off: usize, v: u32| buf[off..off + 4].copy_from_slice(&v.to_le_bytes());
    put32(&mut buf, 2, total as u32); // fileSize
    put32(&mut buf, 6, 0); // reserved0
    put32(&mut buf, 10, (2 + 52 + cb_pal) as u32); // bitmapDataOffset
    put32(&mut buf, 14, 40); // headerSize
    put32(&mut buf, 18, bi_true_width);
    put32(&mut buf, 22, pix.height as u32);
    buf[26..28].copy_from_slice(&1u16.to_le_bytes()); // planes
    buf[28..30].copy_from_slice(&(pixel_size as u16 * 8).to_le_bytes()); // bpp
    put32(&mut buf, 30, 0); // compression BI_RGB
    put32(&mut buf, 34, cb_bits as u32);
    put32(&mut buf, 46, if pixel_size == 1 { 256 } else { 0 }); // colors
    let mut off = 54;
    if pixel_size == 1 {
        let pal = pix.palette.as_ref().ok_or(ImageError::MissingPalette)?;
        for i in 0..256 {
            let src = i * (if pix.typ == PixFormat::Indexed32 { 4 } else { 3 });
            buf[off] = pal.get(src).copied().unwrap_or(0);
            buf[off + 1] = pal.get(src + 1).copied().unwrap_or(0);
            buf[off + 2] = pal.get(src + 2).copied().unwrap_or(0);
            buf[off + 3] = if pix.typ == PixFormat::Indexed32 { pal.get(src + 3).copied().unwrap_or(0) } else { 0 };
            off += 4;
        }
    }
    let bits = &mut buf[off..];
    for y in 0..pix.height as usize {
        let dst_row = pix.height as usize - 1 - y;
        for x in 0..pix.width as usize {
            let si = (y * pix.width as usize + x) * pixel_size;
            let di = (dst_row * bi_true_width as usize + x) * pixel_size;
            if pixel_size == 1 {
                bits[di] = pix.buffer[si];
            } else {
                bits[di] = pix.buffer[si + 2];
                bits[di + 1] = pix.buffer[si + 1];
                bits[di + 2] = pix.buffer[si];
                if pixel_size == 4 {
                    bits[di + 3] = pix.buffer[si + 3];
                }
            }
        }
    }
    Ok(buf)
}

/// PCX (ZSoft). В оригинале Xash этого загрузчика НЕТ (load_game его не
/// содержит) — реализован по стандартному формату: RLE (encoding=1),
/// 8bpp 1-plane indexed с палитрой-трейлером 0x0C или заголовком 16 цветов,
/// 8bpp 3-plane planar 24bit. Encoding 0 (raw) тоже поддерживается.
pub fn load_pcx(_name: &str, data: &[u8]) -> Result<RgbData, ImageError> {
    if data.len() < 128 {
        return Err(ImageError::TooShort("pcx header"));
    }
    if data[0] != 0x0A {
        return Err(ImageError::InvalidHeader("pcx: manufacturer != 0x0A"));
    }
    let encoding = data[2];
    if encoding > 1 {
        return Err(ImageError::UnsupportedFormat(format!("pcx encoding {encoding}")));
    }
    let bpp_plane = data[3];
    let rd16 = |o: usize| -> u32 { u16::from_le_bytes([data[o], data[o + 1]]) as u32 };
    let (xmin, ymin, xmax, ymax) = (rd16(4), rd16(6), rd16(8), rd16(10));
    let width = xmax.wrapping_sub(xmin).wrapping_add(1);
    let height = ymax.wrapping_sub(ymin).wrapping_add(1);
    if !valid_size(width, height) {
        return Err(ImageError::InvalidSize);
    }
    let (w, h) = (width as usize, height as usize);
    let nplanes = data[65] as usize;
    let bpl = rd16(66) as usize;
    if bpl < w {
        return Err(ImageError::InvalidHeader("pcx: bytes_per_line < width"));
    }
    // конец потока RLE: перед палитрой-трейлером, если он есть
    let pal_start = if data.len() >= 128 + 769 && data[data.len() - 769] == 0x0C {
        data.len() - 769
    } else {
        data.len()
    };
    let mut cur = Cursor::new(&data[128..pal_start]);

    let decode_row = |cur: &mut Cursor<'_>| -> Result<Vec<u8>, ImageError> {
        let mut row = Vec::with_capacity(bpl);
        if encoding == 0 {
            row.extend_from_slice(cur.bytes(bpl)?);
        } else {
            while row.len() < bpl {
                let b = cur.u8()?;
                if b & 0xC0 == 0xC0 {
                    let n = (b & 0x3F) as usize;
                    let v = cur.u8()?;
                    row.extend(std::iter::repeat(v).take(n));
                } else {
                    row.push(b);
                }
            }
            row.truncate(bpl);
        }
        Ok(row)
    };

    let mut flags = 0u32;
    let mut out = vec![0u8; w * h * 4];
    if bpp_plane == 8 && nplanes == 1 {
        let mut palette = [[0u8; 3]; 256];
        if pal_start < data.len() {
            let pal = &data[pal_start + 1..pal_start + 1 + 768];
            for i in 0..256 {
                palette[i] = [pal[i * 3], pal[i * 3 + 1], pal[i * 3 + 2]];
            }
        } else {
            for i in 0..16 {
                let o = 10 + i * 3;
                palette[i] = [data[o], data[o + 1], data[o + 2]];
            }
        }
        for y in 0..h {
            let row = decode_row(&mut cur)?;
            for x in 0..w {
                let p = palette[row[x] as usize];
                let o = (y * w + x) * 4;
                out[o] = p[0];
                out[o + 1] = p[1];
                out[o + 2] = p[2];
                out[o + 3] = 255;
                if p[0] != p[1] || p[1] != p[2] {
                    flags |= IMAGE_HAS_COLOR;
                }
            }
        }
    } else if bpp_plane == 8 && nplanes == 3 {
        for y in 0..h {
            let mut planes = [Vec::new(), Vec::new(), Vec::new()];
            for p in planes.iter_mut() {
                *p = decode_row(&mut cur)?;
            }
            for x in 0..w {
                let (r, g, b) = (planes[0][x], planes[1][x], planes[2][x]);
                let o = (y * w + x) * 4;
                out[o] = r;
                out[o + 1] = g;
                out[o + 2] = b;
                out[o + 3] = 255;
                if r != g || g != b {
                    flags |= IMAGE_HAS_COLOR;
                }
            }
        }
    } else {
        return Err(ImageError::UnsupportedFormat(format!(
            "pcx bpp {bpp_plane} planes {nplanes}"
        )));
    }
    Ok(RgbData {
        width: width as u16,
        height: height as u16,
        typ: PixFormat::Rgba32,
        flags,
        buffer: out,
        ..RgbData::default()
    })
}

pub struct PcxDecoder;
impl Decoder for PcxDecoder {
    fn decode(&self, name: &str, data: &[u8]) -> Result<RgbData, ImageError> {
        load_pcx(name, data)
    }
}

fn gif_lzw(min_code: u8, data: &[u8], expected: usize) -> Result<Vec<u8>, ImageError> {
    if !(2..=8).contains(&min_code) {
        return Err(ImageError::InvalidHeader("gif LZW min code size"));
    }
    let clear = 1usize << min_code;
    let eoi = clear + 1;
    let init_dict = |clear: usize| -> Vec<Vec<u8>> {
        let mut d: Vec<Vec<u8>> = (0..clear).map(|i| vec![i as u8]).collect();
        d.push(Vec::new()); // clear
        d.push(Vec::new()); // eoi
        d
    };
    let mut dict = init_dict(clear);
    let mut code_size = min_code as usize + 1;
    let mut bit_pos = 0usize;
    let read_code = |bit_pos: &mut usize, size: usize| -> Option<usize> {
        let byte_pos = *bit_pos / 8;
        if byte_pos >= data.len() {
            return None;
        }
        let mut v = 0usize;
        for i in 0..size {
            let bp = *bit_pos + i;
            let byte = *data.get(bp / 8)?;
            let bit = (byte >> (bp % 8)) & 1;
            v |= (bit as usize) << i;
        }
        *bit_pos += size;
        Some(v)
    };
    let mut out: Vec<u8> = Vec::with_capacity(expected);
    let mut prev: Option<Vec<u8>> = None;
    loop {
        let Some(code) = read_code(&mut bit_pos, code_size) else {
            break;
        };
        if code == clear {
            dict = init_dict(clear);
            code_size = min_code as usize + 1;
            prev = None;
            continue;
        }
        if code == eoi {
            break;
        }
        let entry: Vec<u8> = if code < dict.len() && !dict[code].is_empty() {
            dict[code].clone()
        } else if code == dict.len() {
            let p = prev.as_ref().ok_or(ImageError::InvalidHeader("gif LZW first code"))?;
            let mut e = p.clone();
            e.push(p[0]);
            e
        } else {
            return Err(ImageError::InvalidHeader("gif LZW code out of range"));
        };
        out.extend_from_slice(&entry);
        if let Some(p) = &prev {
            let mut ne = p.clone();
            ne.push(entry[0]);
            dict.push(ne);
            if dict.len() == (1usize << code_size) && code_size < 12 {
                code_size += 1;
            }
        }
        prev = Some(entry);
        if out.len() >= expected {
            break;
        }
    }
    if out.len() < expected {
        return Err(ImageError::Truncated("gif LZW output"));
    }
    out.truncate(expected);
    Ok(out)
}

/// GIF (87a/89a), первый кадр. В оригинале Xash загрузчика нет —
/// реализован по спецификации: GCT/LCT, GCE transparent index,
/// interlace (проходы 0/8,4/8,2/4,1/2), LZW.
pub fn load_gif(_name: &str, data: &[u8]) -> Result<RgbData, ImageError> {
    if data.len() < 13 {
        return Err(ImageError::TooShort("gif header"));
    }
    if &data[0..6] != b"GIF87a" && &data[0..6] != b"GIF89a" {
        return Err(ImageError::InvalidHeader("gif signature"));
    }
    let rd16 = |o: usize| -> usize { u16::from_le_bytes([data[o], data[o + 1]]) as usize };
    let (width, height) = (rd16(6), rd16(8));
    if !valid_size(width as u32, height as u32) {
        return Err(ImageError::InvalidSize);
    }
    let packed = data[10];
    let mut cur = Cursor::new(data);
    cur.skip(13)?;
    let read_palette = |cur: &mut Cursor<'_>, size_code: usize| -> Result<Vec<[u8; 3]>, ImageError> {
        let n = 2usize << size_code;
        let raw = cur.bytes(n * 3)?;
        Ok(raw.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect())
    };
    let mut gct: Vec<[u8; 3]> = Vec::new();
    if packed & 0x80 != 0 {
        gct = read_palette(&mut cur, (packed & 0x07) as usize)?;
    }
    let mut transparent: Option<u8> = None;
    let frame = loop {
        match cur.u8()? {
            0x3B => return Err(ImageError::Truncated("gif: no image frame")),
            0x21 => {
                let label = cur.u8()?;
                if label == 0xF9 {
                    let sz = cur.u8()? as usize;
                    let block = cur.bytes(sz)?;
                    if sz >= 3 && block[0] & 1 != 0 {
                        transparent = Some(block[2]);
                    }
                    let _term = cur.u8()?;
                } else {
                    loop {
                        let sz = cur.u8()? as usize;
                        if sz == 0 {
                            break;
                        }
                        cur.skip(sz)?;
                    }
                }
            }
            0x2C => {
                let _left = cur.u16le()? as usize;
                let _top = cur.u16le()? as usize;
                let fw = cur.u16le()? as usize;
                let fh = cur.u16le()? as usize;
                let ipacked = cur.u8()?;
                let palette = if ipacked & 0x80 != 0 {
                    read_palette(&mut cur, (ipacked & 0x07) as usize)?
                } else {
                    gct.clone()
                };
                if palette.is_empty() {
                    return Err(ImageError::InvalidHeader("gif: no palette"));
                }
                let interlaced = ipacked & 0x40 != 0;
                let min_code = cur.u8()?;
                let mut compressed = Vec::new();
                loop {
                    let sz = cur.u8()? as usize;
                    if sz == 0 {
                        break;
                    }
                    compressed.extend_from_slice(cur.bytes(sz)?);
                }
                break (fw, fh, palette, interlaced, min_code, compressed);
            }
            other => return Err(ImageError::InvalidHeader(Box::leak(format!("gif block {other:#04x}").into_boxed_str()) as &'static str)),
        }
    };
    let (fw, fh, palette, interlaced, min_code, compressed) = frame;
    let indices = gif_lzw(min_code, &compressed, fw * fh)?;
    // порядок строк во входе при interlace
    let mut row_of = |i: usize| -> usize {
        if !interlaced {
            return i;
        }
        // проходы: (start, step) = (0,8),(4,8),(2,4),(1,2)
        let mut left = i;
        for &(start, step) in &[(0usize, 8usize), (4, 8), (2, 4), (1, 2)] {
            let mut r = start;
            while r < fh {
                if left == 0 {
                    return r;
                }
                left -= 1;
                r += step;
            }
        }
        0
    };
    let mut flags = 0u32;
    let mut out = vec![0u8; width * height * 4];
    for (i, &idx) in indices.iter().enumerate() {
        let fx = i % fw;
        let fy = row_of(i / fw);
        if fx >= width || fy >= height {
            continue;
        }
        let p = palette.get(idx as usize).copied().unwrap_or([0, 0, 0]);
        let o = (fy * width + fx) * 4;
        let alpha = if transparent == Some(idx) { 0 } else { 255 };
        if alpha == 0 {
            flags |= IMAGE_HAS_ALPHA;
        }
        if p[0] != p[1] || p[1] != p[2] {
            flags |= IMAGE_HAS_COLOR;
        }
        out[o] = p[0];
        out[o + 1] = p[1];
        out[o + 2] = p[2];
        out[o + 3] = alpha;
    }
    Ok(RgbData {
        width: width as u16,
        height: height as u16,
        typ: PixFormat::Rgba32,
        flags,
        buffer: out,
        ..RgbData::default()
    })
}

pub struct GifDecoder;
impl Decoder for GifDecoder {
    fn decode(&self, name: &str, data: &[u8]) -> Result<RgbData, ImageError> {
        load_gif(name, data)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LoaderKind {
    Tga,
    Bmp,
    Pcx,
    Gif,
    Jpeg,
    ExternalImagelib, // dds/mip/mdl/spr/lmp/fnt/pal — живут в imagelib, не в этом батче
    Unknown,
}

pub fn loader_kind_for_extension(ext: &str) -> LoaderKind {
    match ext.to_ascii_lowercase().as_str() {
        "tga" => LoaderKind::Tga,
        "bmp" => LoaderKind::Bmp,
        "pcx" => LoaderKind::Pcx,
        "gif" => LoaderKind::Gif,
        "jpg" | "jpeg" => LoaderKind::Jpeg,
        "dds" | "mip" | "mdl" | "spr" | "lmp" | "fnt" | "pal" => LoaderKind::ExternalImagelib,
        _ => LoaderKind::Unknown,
    }
}

pub fn extension_of(name: &str) -> &str {
    match name.rfind('.') {
        Some(i) if i + 1 < name.len() && !name[..i].contains('/') || (i + 1 < name.len() && name.rfind('/').map_or(true, |s| i > s)) => {
            &name[i + 1..]
        }
        _ => "",
    }
}

/// Аналог dispatch в FS_LoadImage по расширению имени; при неизвестном
/// расширении — sniff по магии (BM / GIF8 / JPEG SOI / PCX 0x0A).
/// TGA магии не имеет — без расширения не определяется (как и в C:
/// там формат выбирается только по имени из таблицы load_game).
pub fn load_image_dispatch(
    name: &str,
    data: &[u8],
    opts: &LoaderOpts,
    jpeg: &dyn Decoder,
) -> Result<RgbData, ImageError> {
    if data.is_empty() {
        return Err(ImageError::TooShort("empty image"));
    }
    match loader_kind_for_extension(extension_of(name)) {
        LoaderKind::Tga => load_tga(name, data, opts),
        LoaderKind::Bmp => load_bmp(name, data, opts),
        LoaderKind::Pcx => load_pcx(name, data),
        LoaderKind::Gif => load_gif(name, data),
        LoaderKind::Jpeg => jpeg.decode(name, data),
        LoaderKind::ExternalImagelib => Err(ImageError::UnsupportedFormat(format!(
            "imagelib format '{}' (dds/mip/mdl/spr/lmp/fnt/pal) не портирован в этом батче",
            extension_of(name)
        ))),
        LoaderKind::Unknown => {
            if data.starts_with(b"BM") {
                load_bmp(name, data, opts)
            } else if data.starts_with(b"GIF8") {
                load_gif(name, data)
            } else if data.starts_with(&[0xFF, 0xD8]) {
                jpeg.decode(name, data)
            } else if data[0] == 0x0A {
                load_pcx(name, data)
            } else {
                Err(ImageError::UnsupportedFormat(format!("unknown image '{}'", name)))
            }
        }
    }
}

// ===================== image ops (блок #if 0 в C) ========================
// В C все функции ниже внутри `#if 0 // Uncle Mike removed this`
// (строки 1839-3792 gl_image.c), т.е. в бинарь не попадали. Портированы
// как чистые операции над RgbData; баги C помечены комментариями.

fn clamp255(v: i32) -> u8 {
    bound(0, v, 255) as u8
}

fn require_same(a: &RgbData, b: &RgbData) -> Result<(), ImageError> {
    if a.width != b.width || a.height != b.height {
        Err(ImageError::DimensionMismatch)
    } else {
        Ok(())
    }
}

/// R_AddImages (1869). in2 «освобождается» в C — здесь consumed by value;
/// результат кладётся в in1.
pub fn add_images(mut a: RgbData, mut b: RgbData) -> Result<RgbData, ImageError> {
    a.force_rgba()?;
    b.force_rgba()?;
    require_same(&a, &b)?;
    for i in 0..a.buffer.len() {
        a.buffer[i] = clamp255(a.buffer[i] as i32 + b.buffer[i] as i32);
    }
    Ok(a)
}

/// R_MultiplyImages (1909): r = in1 * (in2 * 1/255), int-срезание как в C.
pub fn multiply_images(mut a: RgbData, mut b: RgbData) -> Result<RgbData, ImageError> {
    a.force_rgba()?;
    b.force_rgba()?;
    require_same(&a, &b)?;
    for i in 0..a.buffer.len() {
        let v = (a.buffer[i] as f32) * (b.buffer[i] as f32 * (1.0 / 255.0));
        a.buffer[i] = clamp255(v as i32);
    }
    Ok(a)
}

/// R_BiasImage (1948).
pub fn bias_image(mut pic: RgbData, bias: [f32; 4]) -> Result<RgbData, ImageError> {
    pic.force_rgba()?;
    for px in pic.buffer.chunks_exact_mut(4) {
        for c in 0..4 {
            px[c] = clamp255((px[c] as f32 + 255.0 * bias[c]) as i32);
        }
    }
    Ok(pic)
}

/// R_ScaleImage (1985).
pub fn scale_image(mut pic: RgbData, scale: [f32; 4]) -> Result<RgbData, ImageError> {
    pic.force_rgba()?;
    for px in pic.buffer.chunks_exact_mut(4) {
        for c in 0..4 {
            px[c] = clamp255((px[c] as f32 * scale[c]) as i32);
        }
    }
    Ok(pic)
}

/// R_InvertColor (2022).
pub fn invert_color(mut pic: RgbData) -> Result<RgbData, ImageError> {
    pic.force_rgba()?;
    for px in pic.buffer.chunks_exact_mut(4) {
        px[0] = 255 - px[0];
        px[1] = 255 - px[1];
        px[2] = 255 - px[2];
    }
    Ok(pic)
}

/// R_InvertAlpha (2053).
pub fn invert_alpha(mut pic: RgbData) -> Result<RgbData, ImageError> {
    pic.force_rgba()?;
    for px in pic.buffer.chunks_exact_mut(4) {
        px[3] = 255 - px[3];
    }
    Ok(pic)
}

/// R_MakeIntensity (2080): все 4 канала = luminance.
pub fn make_intensity_image(mut pic: RgbData) -> Result<RgbData, ImageError> {
    pic.force_rgba()?;
    let table = luminance_table();
    for px in pic.buffer.chunks_exact_mut(4) {
        let l = luminance_of(px[0], px[1], px[2], &table);
        px.copy_from_slice(&[l, l, l, l]);
    }
    Ok(pic)
}

/// R_MakeLuminance (2120): RGB = luminance, alpha = 255.
/// (GL_MakeLuminance альфу не трогает — отдельная функция выше.)
pub fn make_luminance_image(mut pic: RgbData) -> Result<RgbData, ImageError> {
    pic.force_rgba()?;
    let table = luminance_table();
    for px in pic.buffer.chunks_exact_mut(4) {
        let l = luminance_of(px[0], px[1], px[2], &table);
        px[0] = l;
        px[1] = l;
        px[2] = l;
        px[3] = 255;
    }
    Ok(pic)
}

/// R_MakeLuma (2160) -> Image_Process(IMAGE_MAKE_LUMA|IMAGE_FORCE_RGBA),
/// т.е. Image_CreateLumaInternal из img_utils.c (1200): для indexed —
/// индекс >=224 остаётся, иначе 0, затем разворачивается палитрой;
/// для RGB(A) — каналы <32 зануляются. HAS_LUMA сбрасывается.
pub fn make_luma_image(mut pic: RgbData) -> Result<RgbData, ImageError> {
    if pic.flags & IMAGE_HAS_LUMA != 0 {
        match pic.typ {
            PixFormat::Indexed24 | PixFormat::Indexed32 => {
                for b in pic.buffer.iter_mut() {
                    if *b < 224 {
                        *b = 0;
                    }
                }
            }
            PixFormat::Rgb24 | PixFormat::Bgr24 => {
                for px in pic.buffer.chunks_exact_mut(3) {
                    for c in 0..3 {
                        if px[c] < 32 {
                            px[c] = 0;
                        }
                    }
                }
            }
            PixFormat::Rgba32 | PixFormat::Bgra32 => {
                for px in pic.buffer.chunks_exact_mut(4) {
                    for c in 0..3 {
                        if px[c] < 32 {
                            px[c] = 0;
                        }
                    }
                }
            }
            _ => {}
        }
    }
    pic.flags &= !IMAGE_HAS_LUMA;
    pic.force_rgba()?;
    Ok(pic)
}

/// R_MakeImageBlock (2174): block = [x, y, w, h]. В C без проверок границ
/// (UB при выходе) — здесь Err.
pub fn make_image_block(mut pic: RgbData, block: [i32; 4]) -> Result<RgbData, ImageError> {
    pic.force_rgba()?;
    let (xl, yl, w, h) = (block[0], block[1], block[2], block[3]);
    if xl < 0 || yl < 0 || w < 0 || h < 0 || xl + w > pic.width as i32 || yl + h > pic.height as i32 {
        return Err(ImageError::InvalidSize);
    }
    let (sw, wu, hu) = (pic.width as usize, w as usize, h as usize);
    let mut out = vec![0u8; wu * hu * 4];
    for y in 0..hu {
        let so = ((yl as usize + y) * sw + xl as usize) * 4;
        out[y * wu * 4..(y + 1) * wu * 4].copy_from_slice(&pic.buffer[so..so + wu * 4]);
    }
    pic.buffer = out;
    pic.width = w as u16;
    pic.height = h as u16;
    Ok(pic)
}

/// R_MakeAlpha (2223): RGB=255, alpha=luminance.
pub fn make_alpha_image(mut pic: RgbData) -> Result<RgbData, ImageError> {
    pic.force_rgba()?;
    let table = luminance_table();
    for px in pic.buffer.chunks_exact_mut(4) {
        let l = luminance_of(px[0], px[1], px[2], &table);
        px[0] = 255;
        px[1] = 255;
        px[2] = 255;
        px[3] = l;
    }
    Ok(pic)
}

/// R_HeightMap (2263). bumpScale==0 -> 1.0 как в C.
pub fn height_map(mut pic: RgbData, bump_scale_in: f32) -> Result<RgbData, ImageError> {
    pic.force_rgba()?;
    let bump_scale = if bump_scale_in == 0.0 { 1.0 } else { bump_scale_in };
    let (w, h) = (pic.width as usize, pic.height as usize);
    let table = luminance_table();
    let lum_at = |buf: &[u8], x: usize, y: usize| -> f32 {
        let o = (y * w + x) * 4;
        luminance_of(buf[o], buf[o + 1], buf[o + 2], &table) as f32 * (1.0 / 255.0)
    };
    let src = pic.buffer.clone();
    let mut out = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let c = lum_at(&src, x, y);
            let cx = lum_at(&src, (x + 1) % w, y);
            let cy = lum_at(&src, x, (y + 1) % h);
            let n = normalize_or_zero([(c - cx) * bump_scale, (c - cy) * bump_scale, 1.0]);
            let nn = if n == [0.0, 0.0, 0.0] { [0.0, 0.0, 1.0] } else { n };
            let o = (y * w + x) * 4;
            out[o..o + 4].copy_from_slice(&normal_rgba(nn));
        }
    }
    pic.buffer = out;
    Ok(pic)
}

/// R_AddNormals (2329).
pub fn add_normals(mut a: RgbData, mut b: RgbData) -> Result<RgbData, ImageError> {
    a.force_rgba()?;
    b.force_rgba()?;
    require_same(&a, &b)?;
    let src_b = b.buffer.clone();
    let mut out = vec![0u8; a.buffer.len()];
    for i in 0..a.pixels() {
        let o = i * 4;
        let mut n = [0.0f32; 3];
        for c in 0..3 {
            n[c] = (a.buffer[o + c] as f32 / 127.0 - 1.0) + (src_b[o + c] as f32 / 127.0 - 1.0);
        }
        if n == [0.0, 0.0, 0.0] {
            n = [0.0, 0.0, 1.0];
        }
        let n = normalize_or_zero(n);
        out[o..o + 4].copy_from_slice(&normal_rgba(n));
    }
    a.buffer = out;
    Ok(a)
}

/// R_SmoothNormals (2375). Баг C сохранён: (int)(y+0.25) == (int)(y+0.75) == y,
/// а p1[x] == p2[x] == 4x, т.е. все 4 семпла — один и тот же пиксель;
/// функция фактически перенормализует каждую нормаль.
pub fn smooth_normals(mut pic: RgbData) -> Result<RgbData, ImageError> {
    pic.force_rgba()?;
    let (w, h) = (pic.width as usize, pic.height as usize);
    let frac_step: u32 = 0x10000;
    let mut p1 = vec![0u32; w];
    let mut p2 = vec![0u32; w];
    let mut frac = frac_step >> 2;
    for e in p1.iter_mut() {
        *e = 4 * (frac >> 16);
        frac = frac.wrapping_add(frac_step);
    }
    frac = (frac_step >> 2).wrapping_mul(3);
    for e in p2.iter_mut() {
        *e = 4 * (frac >> 16);
        frac = frac.wrapping_add(frac_step);
    }
    let src = pic.buffer.clone();
    let get = |row: usize, byte_off: u32, c: usize| -> u8 {
        src.get((row * w) * 4 + byte_off as usize + c).copied().unwrap_or(0)
    };
    let mut out = vec![0u8; w * h * 4];
    for y in 0..h {
        let r1 = (y as f32 + 0.25) as usize;
        let r2 = (y as f32 + 0.75) as usize;
        for x in 0..w {
            let mut n = [0.0f32; 3];
            for c in 0..3 {
                n[c] = (get(r1, p1[x], c) as f32 / 127.0 - 1.0)
                    + (get(r1, p2[x], c) as f32 / 127.0 - 1.0)
                    + (get(r2, p1[x], c) as f32 / 127.0 - 1.0)
                    + (get(r2, p2[x], c) as f32 / 127.0 - 1.0);
            }
            if n == [0.0, 0.0, 0.0] {
                n = [0.0, 0.0, 1.0];
            }
            let n = normalize_or_zero(n);
            let o = (y * w + x) * 4;
            out[o..o + 4].copy_from_slice(&normal_rgba(n));
        }
    }
    pic.buffer = out;
    Ok(pic)
}

/// R_IncludeDepthmap (2446). Баг C сохранён: цикл `i = n-1; i > 0; i--`
/// при указателях с начала обрабатывает пиксели 0..n-2, последний
/// пиксель не трогается.
pub fn include_depthmap(mut a: RgbData, mut b: RgbData) -> Result<RgbData, ImageError> {
    a.force_rgba()?;
    b.force_rgba()?;
    let n = a.pixels();
    if n == 0 {
        return Ok(a);
    }
    for i in 0..n - 1 {
        let o = i * 4;
        a.buffer[o + 3] = if b.flags & IMAGE_HAS_COLOR != 0 {
            ((b.buffer[o] as u32 + b.buffer[o + 1] as u32 + b.buffer[o + 2] as u32) / 3) as u8
        } else if b.flags & IMAGE_HAS_ALPHA != 0 {
            b.buffer[o + 3]
        } else {
            b.buffer[o]
        };
    }
    a.flags |= IMAGE_HAS_COLOR | IMAGE_HAS_ALPHA;
    Ok(a)
}

/// R_ClearPixels (2480): clear_alpha ставит альфу 0xFF и только если
/// IMAGE_HAS_ALPHA (условие цикла в C), иначе RGB := 0xFF.
pub fn clear_pixels(mut pic: RgbData, clear_alpha: bool) -> Result<RgbData, ImageError> {
    pic.force_rgba()?;
    if clear_alpha {
        if pic.flags & IMAGE_HAS_ALPHA != 0 {
            for px in pic.buffer.chunks_exact_mut(4) {
                px[3] = 0xFF;
            }
        }
    } else {
        for px in pic.buffer.chunks_exact_mut(4) {
            px[0] = 0xFF;
            px[1] = 0xFF;
            px[2] = 0xFF;
        }
    }
    Ok(pic)
}

/// R_MovePixels (2511). Баг C сохранён: в ветке color->alpha альфа считается
/// из канала 0 трижды (0.32/0.59/0.09 все от pic[+0]).
pub fn move_pixels(mut pic: RgbData, alpha_to_color: bool) -> Result<RgbData, ImageError> {
    pic.force_rgba()?;
    if alpha_to_color {
        if pic.flags & IMAGE_HAS_ALPHA != 0 {
            for px in pic.buffer.chunks_exact_mut(4) {
                let a = px[3];
                px[0] = a;
                px[1] = a;
                px[2] = a;
                px[3] = 0xFF;
            }
        }
    } else {
        for px in pic.buffer.chunks_exact_mut(4) {
            let r = px[0] as f32;
            px[3] = (r * 0.32 + r * 0.59 + r * 0.09) as u8;
            px[0] = 0;
            px[1] = 0;
            px[2] = 0;
        }
    }
    Ok(pic)
}

// ===================== script-программы (R_Parse*) =======================

/// Токенизатор в духе COM_ParseFile: пробелы, // и /* */ комментарии,
/// кавычки; `() ,` — отдельные токены даже без пробелов.
pub fn tokenize_script(script: &str) -> Vec<String> {
    let b = script.as_bytes();
    let mut toks = Vec::new();
    let mut i = 0usize;
    while i < b.len() {
        let c = b[i] as char;
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c == '/' && i + 1 < b.len() && b[i + 1] == b'/' {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if c == '/' && i + 1 < b.len() && b[i + 1] == b'*' {
            i += 2;
            while i + 1 < b.len() && !(b[i] == b'*' && b[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(b.len());
            continue;
        }
        if c == '"' {
            i += 1;
            let start = i;
            while i < b.len() && b[i] != b'"' {
                i += 1;
            }
            toks.push(script[start..i].to_string());
            i = (i + 1).min(b.len());
            continue;
        }
        if matches!(c, '(' | ')' | ',') {
            toks.push(c.to_string());
            i += 1;
            continue;
        }
        let start = i;
        while i < b.len() {
            let ch = b[i] as char;
            if ch.is_whitespace() || matches!(ch, '(' | ')' | ',' | '"') {
                break;
            }
            i += 1;
        }
        toks.push(script[start..i].to_string());
    }
    toks
}

#[derive(Clone, Debug)]
pub struct Tokenizer {
    tokens: Vec<String>,
    pos: usize,
}
impl Tokenizer {
    pub fn new(script: &str) -> Self {
        Self { tokens: tokenize_script(script), pos: 0 }
    }
    pub fn from_tokens(tokens: Vec<String>) -> Self {
        Self { tokens, pos: 0 }
    }
    pub fn next_token(&mut self) -> Option<String> {
        let t = self.tokens.get(self.pos)?.clone();
        self.pos += 1;
        Some(t)
    }
    pub fn remaining(&self) -> usize {
        self.tokens.len().saturating_sub(self.pos)
    }
    pub fn seek(&mut self, pos: usize) {
        self.pos = pos.min(self.tokens.len());
    }
    pub fn position(&self) -> usize {
        self.pos
    }
}

fn expect_tok(tok: &mut Tokenizer, want: &str) -> bool {
    matches!(tok.next_token().as_deref(), Some(t) if t.eq_ignore_ascii_case(want))
}

/// Q_atof в C: strtod с префикса.
pub fn atoi_c(s: &str) -> i32 {
    let t = s.trim_start();
    let mut end = 0usize;
    let bytes = t.as_bytes();
    if end < bytes.len() && (bytes[end] == b'-' || bytes[end] == b'+') {
        end += 1;
    }
    while end < bytes.len() && bytes[end].is_ascii_digit() {
        end += 1;
    }
    if end == 0 {
        return 0;
    }
    t[..end].parse().unwrap_or(0)
}

pub fn atof_c(s: &str) -> f32 {
    let t = s.trim_start();
    let bytes = t.as_bytes();
    let mut end = 0usize;
    if end < bytes.len() && (bytes[end] == b'-' || bytes[end] == b'+') {
        end += 1;
    }
    while end < bytes.len() && (bytes[end].is_ascii_digit() || bytes[end] == b'.' || bytes[end] == b'e' || bytes[end] == b'E' || bytes[end] == b'-' || bytes[end] == b'+') {
        end += 1;
    }
    while end > 0 && !bytes[end - 1].is_ascii_digit() && bytes[end - 1] != b'.' {
        end -= 1;
    }
    t[..end].parse().unwrap_or(0.0)
}

/// FS_FileBase: имя после последнего '/' или '\\'.
pub fn file_base(path: &str) -> &str {
    match path.rfind(['/', '\\']) {
        Some(i) => &path[i + 1..],
        None => path,
    }
}

/// FS_ExtractFilePath: всё до последнего разделителя (вкл.).
pub fn extract_file_path(path: &str) -> &str {
    match path.rfind(['/', '\\']) {
        Some(i) => &path[..=i],
        None => "",
    }
}

/// FS_StripExtension: обрезать всё от последней точки в хвосте пути.
pub fn strip_extension(path: &str) -> String {
    let base_start = path.rfind(['/', '\\']).map_or(0, |i| i + 1);
    match path[base_start..].rfind('.') {
        Some(rel) => path[..base_start + rel].to_string(),
        None => path.to_string(),
    }
}

/// FS_DefaultExtension: добавить ext, если нет расширения.
pub fn default_extension(path: &str, ext: &str) -> String {
    let base = file_base(path);
    if base.contains('.') {
        path.to_string()
    } else {
        format!("{path}{ext}")
    }
}

type LoadCtx<'a> = (&'a mut dyn ImageLoader, Option<&'a [u8]>);

fn load_named(
    tok: &mut Tokenizer,
    loader: &mut dyn ImageLoader,
    name: &str,
    buf: Option<&[u8]>,
    samples: &mut i32,
    flags: &mut TexFlags,
) -> Option<RgbData> {
    load_image_program(tok, name, buf, loader, samples, flags)
}

fn parse_binary(
    tok: &mut Tokenizer,
    loader: &mut dyn ImageLoader,
    samples: &mut i32,
    flags: &mut TexFlags,
    combine: impl Fn(RgbData, RgbData) -> Result<RgbData, ImageError>,
    check_dims: bool,
) -> Option<RgbData> {
    if !expect_tok(tok, "(") {
        return None;
    }
    let n1 = tok.next_token()?;
    let mut s1 = 1;
    let pic1 = load_named(tok, loader, &n1, None, &mut s1, flags)?;
    if !expect_tok(tok, ",") {
        return None;
    }
    let n2 = tok.next_token()?;
    let mut s2 = 1;
    let pic2 = load_named(tok, loader, &n2, None, &mut s2, flags)?;
    if !expect_tok(tok, ")") {
        return None;
    }
    if check_dims && (pic1.width != pic2.width || pic1.height != pic2.height) {
        return None;
    }
    *samples = calc_image_samples(s1, s2);
    if *samples != 1 {
        *flags &= !(TF_INTENSITY | TF_LUMINANCE);
    }
    combine(pic1, pic2).ok()
}

fn parse_unary_after_open(
    tok: &mut Tokenizer,
    loader: &mut dyn ImageLoader,
    buf: Option<&[u8]>,
    samples: &mut i32,
    flags: &mut TexFlags,
) -> Option<RgbData> {
    if !expect_tok(tok, "(") {
        return None;
    }
    let name = tok.next_token()?;
    load_named(tok, loader, &name, buf, samples, flags)
}

fn parse_vec4_op(
    tok: &mut Tokenizer,
    loader: &mut dyn ImageLoader,
    samples: &mut i32,
    flags: &mut TexFlags,
    apply: impl Fn(RgbData, [f32; 4]) -> Result<RgbData, ImageError>,
) -> Option<RgbData> {
    let pic = parse_unary_after_open(tok, loader, None, samples, flags)?;
    let mut v = [0.0f32; 4];
    for slot in v.iter_mut() {
        if !expect_tok(tok, ",") {
            return None;
        }
        let t = tok.next_token()?;
        *slot = atof_c(&t);
    }
    if !expect_tok(tok, ")") {
        return None;
    }
    if *samples < 3 {
        *samples += 2;
    }
    *flags &= !(TF_INTENSITY | TF_LUMINANCE);
    apply(pic, v).ok()
}

/// R_ParseAdd (2554).
pub fn parse_add(tok: &mut Tokenizer, loader: &mut dyn ImageLoader, samples: &mut i32, flags: &mut TexFlags) -> Option<RgbData> {
    parse_binary(tok, loader, samples, flags, add_images, true)
}

/// R_ParseMultiply (2632).
pub fn parse_multiply(tok: &mut Tokenizer, loader: &mut dyn ImageLoader, samples: &mut i32, flags: &mut TexFlags) -> Option<RgbData> {
    parse_binary(tok, loader, samples, flags, multiply_images, true)
}

/// R_ParseBias (2712).
pub fn parse_bias(tok: &mut Tokenizer, loader: &mut dyn ImageLoader, samples: &mut i32, flags: &mut TexFlags) -> Option<RgbData> {
    parse_vec4_op(tok, loader, samples, flags, bias_image)
}

/// R_ParseScale (2775).
pub fn parse_scale(tok: &mut Tokenizer, loader: &mut dyn ImageLoader, samples: &mut i32, flags: &mut TexFlags) -> Option<RgbData> {
    parse_vec4_op(tok, loader, samples, flags, scale_image)
}

fn parse_simple_unary(
    tok: &mut Tokenizer,
    loader: &mut dyn ImageLoader,
    samples: &mut i32,
    flags: &mut TexFlags,
    adjust: impl Fn(&mut i32, &mut TexFlags),
    apply: impl Fn(RgbData) -> Result<RgbData, ImageError>,
) -> Option<RgbData> {
    let pic = parse_unary_after_open(tok, loader, None, samples, flags)?;
    if !expect_tok(tok, ")") {
        return None;
    }
    adjust(samples, flags);
    apply(pic).ok()
}

/// R_ParseInvertColor (2838).
pub fn parse_invert_color(tok: &mut Tokenizer, loader: &mut dyn ImageLoader, samples: &mut i32, flags: &mut TexFlags) -> Option<RgbData> {
    parse_simple_unary(tok, loader, samples, flags, |_, _| {}, invert_color)
}

/// R_ParseInvertAlpha (2875).
pub fn parse_invert_alpha(tok: &mut Tokenizer, loader: &mut dyn ImageLoader, samples: &mut i32, flags: &mut TexFlags) -> Option<RgbData> {
    parse_simple_unary(tok, loader, samples, flags, |_, _| {}, invert_alpha)
}

/// R_ParseMakeIntensity (2912).
pub fn parse_make_intensity(tok: &mut Tokenizer, loader: &mut dyn ImageLoader, samples: &mut i32, flags: &mut TexFlags) -> Option<RgbData> {
    parse_simple_unary(
        tok,
        loader,
        samples,
        flags,
        |s, f| {
            *s = 1;
            *f |= TF_INTENSITY;
            *f &= !(TF_LUMINANCE | TF_NORMALMAP);
        },
        make_intensity_image,
    )
}

/// R_ParseMakeLuminance (2954). Баг C сохранён: вызывает R_MakeIntensity,
/// а не R_MakeLuminance (строка 2988) — альфа становится luminance.
pub fn parse_make_luminance(tok: &mut Tokenizer, loader: &mut dyn ImageLoader, samples: &mut i32, flags: &mut TexFlags) -> Option<RgbData> {
    parse_simple_unary(
        tok,
        loader,
        samples,
        flags,
        |s, f| {
            *s = 1;
            *f |= TF_LUMINANCE;
            *f &= !(TF_INTENSITY | TF_NORMALMAP);
        },
        make_intensity_image, // <-- как в C (баг)
    )
}

/// R_ParseMakeAlpha (2996).
pub fn parse_make_alpha(tok: &mut Tokenizer, loader: &mut dyn ImageLoader, samples: &mut i32, flags: &mut TexFlags) -> Option<RgbData> {
    parse_simple_unary(
        tok,
        loader,
        samples,
        flags,
        |s, f| {
            *s = 1;
            *f &= !TF_INTENSITY;
            *f |= TF_HAS_ALPHA;
            *f &= !TF_NORMALMAP;
        },
        make_alpha_image,
    )
}

/// R_ParseMakeLuma (3038). Проверка HAS_LUMA в C — до чтения ')'.
pub fn parse_make_luma(tok: &mut Tokenizer, loader: &mut dyn ImageLoader, samples: &mut i32, flags: &mut TexFlags) -> Option<RgbData> {
    let pic = parse_unary_after_open(tok, loader, None, samples, flags)?;
    if pic.flags & IMAGE_HAS_LUMA == 0 {
        return None;
    }
    if !expect_tok(tok, ")") {
        return None;
    }
    *samples = 3;
    make_luma_image(pic).ok()
}

/// R_ParseStudioSkin (3084). Ветка с buf (как в C при buf&&size) работает;
/// файловый путь без buf (FS_Open .mdl/mstudiotexture_t) — NEEDS FS/
/// imagelib: возвращает `None` (как прочие parse-ошибки), а не паникует.
pub fn parse_studio_skin(
    tok: &mut Tokenizer,
    buf: Option<&[u8]>,
    loader: &mut dyn ImageLoader,
    samples: &mut i32,
    flags: &mut TexFlags,
) -> Option<RgbData> {
    if !expect_tok(tok, "(") {
        return None;
    }
    let token = tok.next_token()?;
    let skinname = file_base(&token).to_string();
    let pic = match buf {
        Some(b) => load_named(tok, loader, &format!("#{skinname}.mdl"), Some(b), samples, flags)?,
        None => {
            // C: FS_Open(model_path) + studiohdr_t/mstudiotexture_t из imagelib-batch.
            // Шов без FS: parse-провал (None), вызывающий script-загрузчик
            // трактует это как «картинка не загрузилась».
            return None;
        }
    };
    if !expect_tok(tok, ")") {
        return None;
    }
    Some(pic)
}

/// R_ParseSpriteFrame (3241).
pub fn parse_sprite_frame(
    tok: &mut Tokenizer,
    buf: Option<&[u8]>,
    loader: &mut dyn ImageLoader,
    samples: &mut i32,
    flags: &mut TexFlags,
) -> Option<RgbData> {
    if !expect_tok(tok, "(") {
        return None;
    }
    let token = tok.next_token()?;
    let pic = load_named(tok, loader, &format!("#{token}.spr"), buf, samples, flags)?;
    if !expect_tok(tok, ")") {
        return None;
    }
    Some(pic)
}

/// R_ParseScrapBlock (3278) с тихими bound-фиксами из C.
pub fn parse_scrap_block(tok: &mut Tokenizer, loader: &mut dyn ImageLoader, samples: &mut i32, flags: &mut TexFlags) -> Option<RgbData> {
    let pic = parse_unary_after_open(tok, loader, None, samples, flags)?;
    let mut block = [0i32; 4];
    for slot in block.iter_mut() {
        if !expect_tok(tok, ",") {
            return None;
        }
        let t = tok.next_token()?;
        *slot = atoi_c(&t);
    }
    if !expect_tok(tok, ")") {
        return None;
    }
    if block[0] < 0 || block[0] > pic.width as i32 {
        block[0] = 0;
    }
    if block[1] < 0 || block[1] > pic.height as i32 {
        block[1] = 0;
    }
    if block[2] < 0 || block[2] > pic.width as i32 {
        block[2] = pic.width as i32;
    }
    if block[3] < 0 || block[3] > pic.height as i32 {
        block[3] = pic.height as i32;
    }
    if block[0] + block[2] > pic.width as i32 || block[1] + block[3] > pic.height as i32 {
        return None;
    }
    make_image_block(pic, block).ok()
}

/// R_ParseHeightMap (3371).
pub fn parse_height_map(
    tok: &mut Tokenizer,
    buf: Option<&[u8]>,
    loader: &mut dyn ImageLoader,
    samples: &mut i32,
    flags: &mut TexFlags,
) -> Option<RgbData> {
    let pic = parse_unary_after_open(tok, loader, buf, samples, flags)?;
    if !expect_tok(tok, ",") {
        return None;
    }
    let t = tok.next_token()?;
    let scale = atof_c(&t);
    if !expect_tok(tok, ")") {
        return None;
    }
    *samples = 3;
    *flags &= !(TF_INTENSITY | TF_LUMINANCE);
    *flags |= TF_NORMALMAP;
    height_map(pic, scale).ok()
}

/// R_ParseAddNormals (3431).
pub fn parse_add_normals(tok: &mut Tokenizer, loader: &mut dyn ImageLoader, samples: &mut i32, flags: &mut TexFlags) -> Option<RgbData> {
    if !expect_tok(tok, "(") {
        return None;
    }
    let n1 = tok.next_token()?;
    let mut s1 = 1;
    let pic1 = load_named(tok, loader, &n1, None, &mut s1, flags)?;
    if !expect_tok(tok, ",") {
        return None;
    }
    let n2 = tok.next_token()?;
    let mut s2 = 1;
    let pic2 = load_named(tok, loader, &n2, None, &mut s2, flags)?;
    if !expect_tok(tok, ")") {
        return None;
    }
    if pic1.width != pic2.width || pic1.height != pic2.height {
        return None;
    }
    *samples = 3;
    *flags &= !(TF_INTENSITY | TF_LUMINANCE);
    *flags |= TF_NORMALMAP;
    add_normals(pic1, pic2).ok()
}

/// R_ParseSmoothNormals (3506).
pub fn parse_smooth_normals(tok: &mut Tokenizer, loader: &mut dyn ImageLoader, samples: &mut i32, flags: &mut TexFlags) -> Option<RgbData> {
    let pic = parse_unary_after_open(tok, loader, None, samples, flags)?;
    if !expect_tok(tok, ")") {
        return None;
    }
    *samples = 3;
    *flags &= !(TF_INTENSITY | TF_LUMINANCE);
    *flags |= TF_NORMALMAP;
    smooth_normals(pic).ok()
}

/// R_ParseDepthmap / mergeDepthmap (3548): при сбое второй картинки или
/// несовпадении размеров возвращает первую (как в C, normalmap не фрится).
pub fn parse_depthmap(
    tok: &mut Tokenizer,
    buf: Option<&[u8]>,
    loader: &mut dyn ImageLoader,
    samples: &mut i32,
    flags: &mut TexFlags,
) -> Option<RgbData> {
    if !expect_tok(tok, "(") {
        return None;
    }
    let n1 = tok.next_token()?;
    let mut s1 = 1;
    let pic1 = load_named(tok, loader, &n1, buf, &mut s1, flags)?;
    if !expect_tok(tok, ",") {
        return None;
    }
    let n2 = tok.next_token()?;
    *samples = 3; // C ставит до загрузки второй
    let mut s2 = 1;
    let Some(pic2) = load_named(tok, loader, &n2, buf, &mut s2, flags) else {
        return Some(pic1);
    };
    if !expect_tok(tok, ")") {
        return None;
    }
    if pic1.width != pic2.width || pic1.height != pic2.height {
        return Some(pic1);
    }
    *samples = 4;
    *flags &= !TF_INTENSITY;
    include_depthmap(pic1, pic2).ok()
}

/// R_ParseClearPixels (3619) с фирменной логикой токенов C.
pub fn parse_clear_pixels(tok: &mut Tokenizer, loader: &mut dyn ImageLoader, samples: &mut i32, flags: &mut TexFlags) -> Option<RgbData> {
    let pic = parse_unary_after_open(tok, loader, None, samples, flags)?;
    let mut clear_alpha = false;
    let mut cur = tok.next_token()?;
    if cur.eq_ignore_ascii_case("alpha") {
        cur = tok.next_token()?;
        clear_alpha = true;
    } else if cur.eq_ignore_ascii_case("color") {
        cur = tok.next_token()?;
        clear_alpha = false;
    } else if cur != ")" {
        cur = tok.next_token()?; // skip unknown token, как в C
    }
    if cur != ")" {
        return None;
    }
    *samples = if clear_alpha { 3 } else { 1 };
    if clear_alpha {
        *flags &= !TF_HAS_ALPHA;
    }
    *flags &= !TF_INTENSITY;
    clear_pixels(pic, clear_alpha).ok()
}

/// R_ParseMovePixels (3677) с фирменной логикой токенов C.
pub fn parse_move_pixels(tok: &mut Tokenizer, loader: &mut dyn ImageLoader, samples: &mut i32, flags: &mut TexFlags) -> Option<RgbData> {
    let pic = parse_unary_after_open(tok, loader, None, samples, flags)?;
    let mut alpha_to_color = false;
    let mut cur = tok.next_token()?;
    if cur.eq_ignore_ascii_case("AlphaToColor") {
        cur = tok.next_token()?;
        alpha_to_color = true;
    } else if cur.eq_ignore_ascii_case("ColorToAlpha") {
        cur = tok.next_token()?;
        alpha_to_color = false;
    } else if cur == ")" {
        alpha_to_color = true; // default как в C
    } else {
        cur = tok.next_token()?;
    }
    if cur != ")" {
        return None;
    }
    *samples = if alpha_to_color { 3 } else { 1 };
    if alpha_to_color {
        *flags &= !TF_HAS_ALPHA;
    }
    *flags &= !TF_INTENSITY;
    move_pixels(pic, alpha_to_color).ok()
}

/// R_LoadImage (3735): диспетчер по имени программы (case-insensitive);
/// иначе loader (= FS_LoadImage), DXT-картинки отклоняются как в C.
pub fn load_image_program(
    tok: &mut Tokenizer,
    name: &str,
    buf: Option<&[u8]>,
    loader: &mut dyn ImageLoader,
    samples: &mut i32,
    flags: &mut TexFlags,
) -> Option<RgbData> {
    let lower = name.to_ascii_lowercase();
    match lower.as_str() {
        "add" => parse_add(tok, loader, samples, flags),
        "multiply" => parse_multiply(tok, loader, samples, flags),
        "bias" => parse_bias(tok, loader, samples, flags),
        "scale" => parse_scale(tok, loader, samples, flags),
        "invertcolor" => parse_invert_color(tok, loader, samples, flags),
        "invertalpha" => parse_invert_alpha(tok, loader, samples, flags),
        "makeintensity" => parse_make_intensity(tok, loader, samples, flags),
        "makeluminance" => parse_make_luminance(tok, loader, samples, flags),
        "makealpha" => parse_make_alpha(tok, loader, samples, flags),
        "makeluma" => parse_make_luma(tok, loader, samples, flags),
        "heightmap" => parse_height_map(tok, buf, loader, samples, flags),
        "scrapblock" => parse_scrap_block(tok, loader, samples, flags),
        "addnormals" => parse_add_normals(tok, loader, samples, flags),
        "smoothnormals" => parse_smooth_normals(tok, loader, samples, flags),
        "mergedepthmap" => parse_depthmap(tok, buf, loader, samples, flags),
        "clearpixels" => parse_clear_pixels(tok, loader, samples, flags),
        "movepixels" => parse_move_pixels(tok, loader, samples, flags),
        "studio" => parse_studio_skin(tok, buf, loader, samples, flags),
        "sprite" => parse_sprite_frame(tok, buf, loader, samples, flags),
        _ => {
            let image = loader.load(name, buf)?;
            if image.typ.is_dxt() {
                return None;
            }
            *samples = calc_texture_samples(image.flags);
            Some(image)
        }
    }
}

/// Удобная точка входа: имя программы + остаток скрипта.
pub fn load_image_program_str(
    name: &str,
    script_rest: &str,
    buf: Option<&[u8]>,
    loader: &mut dyn ImageLoader,
    samples: &mut i32,
    flags: &mut TexFlags,
) -> Option<RgbData> {
    let mut tok = Tokenizer::new(script_rest);
    load_image_program(&mut tok, name, buf, loader, samples, flags)
}

// ============================ кэш текстур ================================

pub struct TextureCache {
    pub slots: Vec<GlTexture>,
    buckets: Vec<Vec<usize>>,
    pub num_textures: usize,
    pub load_sequence: u32,
    pub initialized: bool,
    pub active_tmu: i32,
    current_textures: Vec<u32>,
    current_targets: Vec<GlEnum>,
    pub default_texture: usize,
    pub skybox_base_num: u32,
    pub texture_min_filter: GlEnum,
    pub texture_mag_filter: GlEnum,
    pub anisotropy: f32,
    pub lod_bias: f32,
    pub gamma_table: [u8; 256],
}

impl Default for TextureCache {
    fn default() -> Self {
        Self::new()
    }
}

impl TextureCache {
    /// R_InitImages без builtin: слот 0 = "*unused*" в хэше, num=1.
    pub fn new() -> Self {
        let mut c = Self {
            slots: vec![GlTexture::default()],
            buckets: vec![Vec::new(); TEXTURES_HASH_SIZE],
            num_textures: 1,
            load_sequence: 0,
            initialized: true,
            active_tmu: 0,
            current_textures: vec![0; 32],
            current_targets: vec![0; 32],
            default_texture: 0,
            skybox_base_num: 0,
            texture_min_filter: GL_LINEAR_MIPMAP_LINEAR,
            texture_mag_filter: GL_LINEAR,
            anisotropy: 1.0,
            lod_bias: 0.0,
            gamma_table: {
                let mut t = [0u8; 256];
                for (i, e) in t.iter_mut().enumerate() {
                    *e = i as u8;
                }
                t
            },
        };
        c.slots[0].name = "*unused*".to_string();
        c.hash_insert(0);
        c
    }

    pub fn set_gamma_tables(&mut self, gamma: f32, tex_gamma: f32) {
        self.gamma_table = build_gamma_tables(gamma, tex_gamma).0;
    }

    fn name_ok(&self, name: &str) -> bool {
        self.initialized && !name.is_empty() && name.len() < MAX_NAME_LEN
    }

    fn find_idx(&self, name: &str) -> Option<usize> {
        let h = com_hash_key(name, TEXTURES_HASH_SIZE as u32) as usize;
        self.buckets[h]
            .iter()
            .copied()
            .find(|&i| i < self.slots.len() && self.slots[i].name.eq_ignore_ascii_case(name))
    }

    /// GL_FindTexture (1761): находит и продлевает cacheframe.
    pub fn find_texture(&mut self, name: &str) -> usize {
        if !self.name_ok(name) {
            return 0;
        }
        match self.find_idx(name) {
            Some(i) => {
                self.slots[i].cacheframe = self.load_sequence;
                i
            }
            None => 0,
        }
    }

    pub fn get(&self, idx: usize) -> Option<&GlTexture> {
        self.slots.get(idx)
    }
    pub fn get_mut(&mut self, idx: usize) -> Option<&mut GlTexture> {
        self.slots.get_mut(idx)
    }

    fn hash_insert(&mut self, idx: usize) {
        let h = com_hash_key(&self.slots[idx].name.clone(), TEXTURES_HASH_SIZE as u32) as usize;
        if !self.buckets[h].contains(&idx) {
            self.buckets[h].insert(0, idx);
        }
    }
    fn hash_remove(&mut self, idx: usize) {
        let name = self.slots[idx].name.clone();
        let h = com_hash_key(&name, TEXTURES_HASH_SIZE as u32) as usize;
        self.buckets[h].retain(|&i| i != idx);
    }

    fn alloc_slot(&mut self) -> Option<usize> {
        for i in 0..self.num_textures {
            if i < self.slots.len() && self.slots[i].name.is_empty() {
                return Some(i);
            }
        }
        if self.num_textures >= MAX_TEXTURES {
            return None;
        }
        if self.num_textures == self.slots.len() {
            self.slots.push(GlTexture::default());
        }
        let idx = self.num_textures;
        self.num_textures += 1;
        if idx >= self.slots.len() {
            self.slots.resize_with(idx + 1, GlTexture::default);
        }
        Some(idx)
    }

    /// R_GetTexture (122) без ассерта: None при выходе за пределы.
    pub fn get_texture(&self, idx: usize) -> Option<&GlTexture> {
        if idx >= MAX_TEXTURES {
            return None;
        }
        self.slots.get(idx)
    }

    /// GL_SetTextureType (135).
    pub fn set_texture_type(&mut self, idx: usize, tex_type: u8) {
        if idx < self.slots.len() {
            self.slots[idx].tex_type = tex_type;
        }
    }

    /// GL_Bind (83) с состоянием current в кэше.
    pub fn bind(&mut self, tmu: i32, tex_idx: usize, backend: &mut dyn GlBackend) {
        let idx = if tex_idx == 0 { self.default_texture } else { tex_idx };
        if idx >= self.slots.len() {
            return;
        }
        let tmu_idx: usize = if tmu != GL_KEEP_UNIT {
            backend.select_texture(tmu);
            self.active_tmu = tmu;
            tmu.max(0) as usize
        } else {
            self.active_tmu.max(0) as usize
        };
        if tmu_idx >= self.current_textures.len() {
            self.current_textures.resize(tmu_idx + 1, 0);
            self.current_targets.resize(tmu_idx + 1, 0);
        }
        let (target, texnum) = (self.slots[idx].target, self.slots[idx].texnum);
        if self.current_targets[tmu_idx] != target {
            if self.current_targets[tmu_idx] != GL_NONE {
                let old = self.current_targets[tmu_idx];
                backend.disable(old);
            }
            self.current_targets[tmu_idx] = target;
            backend.enable(target);
        }
        if self.current_textures[tmu_idx] == texnum {
            return;
        }
        backend.bind_texture(target, texnum);
        self.current_textures[tmu_idx] = texnum;
    }

    /// GL_TexFilter (146): все pglTexParameteri* уходят в бэкенд,
    /// border->clamp фолбэк мутирует flags как в C.
    pub fn tex_filter(&mut self, idx: usize, update: bool, caps: &GlCaps, backend: &mut dyn GlBackend) {
        if idx >= self.slots.len() {
            return;
        }
        let (target, tex_type, mut flags) = {
            let t = &self.slots[idx];
            (t.target, t.tex_type, t.flags)
        };
        let allow_nearest = !matches!(tex_type, TEX_NOMIP | TEX_CUBEMAP | TEX_LIGHTMAP);
        if flags & TF_DEPTHMAP != 0 {
            backend.tex_parameteri(target, GL_TEXTURE_MIN_FILTER, GL_LINEAR as i32);
            backend.tex_parameteri(target, GL_TEXTURE_MAG_FILTER, GL_LINEAR as i32);
            if flags & TF_NOCOMPARE == 0 {
                backend.tex_parameteri(target, GL_TEXTURE_COMPARE_FUNC_ARB, GL_LEQUAL as i32);
                backend.tex_parameteri(target, GL_TEXTURE_COMPARE_MODE_ARB, GL_COMPARE_R_TO_TEXTURE_ARB as i32);
            }
            let mode = if flags & TF_LUMINANCE != 0 { GL_LUMINANCE } else { 0x8049 }; // GL_INTENSITY
            backend.tex_parameteri(target, GL_DEPTH_TEXTURE_MODE_ARB, mode as i32);
            if caps.anisotropy_ext {
                backend.tex_parameterf(target, GL_TEXTURE_MAX_ANISOTROPY_EXT, 1.0);
            }
        } else if flags & TF_NOMIPMAP != 0 {
            if flags & TF_NEAREST != 0 {
                backend.tex_parameteri(target, GL_TEXTURE_MIN_FILTER, GL_NEAREST as i32);
                backend.tex_parameteri(target, GL_TEXTURE_MAG_FILTER, GL_NEAREST as i32);
            } else if self.texture_mag_filter == GL_NEAREST && allow_nearest {
                backend.tex_parameteri(target, GL_TEXTURE_MIN_FILTER, self.texture_mag_filter as i32);
                backend.tex_parameteri(target, GL_TEXTURE_MAG_FILTER, self.texture_mag_filter as i32);
            } else {
                backend.tex_parameteri(target, GL_TEXTURE_MIN_FILTER, GL_LINEAR as i32);
                backend.tex_parameteri(target, GL_TEXTURE_MAG_FILTER, GL_LINEAR as i32);
            }
        } else {
            if flags & TF_NEAREST != 0 {
                backend.tex_parameteri(target, GL_TEXTURE_MIN_FILTER, GL_NEAREST_MIPMAP_NEAREST as i32);
                backend.tex_parameteri(target, GL_TEXTURE_MAG_FILTER, GL_NEAREST as i32);
            } else {
                backend.tex_parameteri(target, GL_TEXTURE_MIN_FILTER, self.texture_min_filter as i32);
                backend.tex_parameteri(target, GL_TEXTURE_MAG_FILTER, self.texture_mag_filter as i32);
            }
            if caps.anisotropy_ext && flags & TF_ALPHACONTRAST == 0 {
                backend.tex_parameterf(target, GL_TEXTURE_MAX_ANISOTROBY_EXT_FIX(), self.anisotropy);
            }
            if caps.lod_bias_ext {
                backend.tex_parameterf(target, GL_TEXTURE_LOD_BIAS_EXT, self.lod_bias);
            }
        }
        if update {
            return;
        }
        if flags & (TF_BORDER | TF_ALPHA_BORDER) != 0 && !caps.clamp_texborder_ext {
            flags &= !(TF_BORDER | TF_ALPHA_BORDER);
            flags |= TF_CLAMP;
        }
        self.slots[idx].flags = flags;
        let wrap = |backend: &mut dyn GlBackend, pname: GlEnum, v: GlEnum| {
            backend.tex_parameteri(target, pname, v as i32);
        };
        if flags & TF_CLAMP != 0 {
            let v = if caps.clamp_to_edge_ext { GL_CLAMP_TO_EDGE } else { GL_CLAMP };
            wrap(backend, GL_TEXTURE_WRAP_S, v);
            if target != GL_TEXTURE_1D {
                wrap(backend, GL_TEXTURE_WRAP_T, v);
            }
            if target == GL_TEXTURE_3D || target == GL_TEXTURE_CUBE_MAP_ARB {
                wrap(backend, GL_TEXTURE_WRAP_R, v);
            }
        } else if flags & (TF_BORDER | TF_ALPHA_BORDER) != 0 {
            wrap(backend, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_BORDER);
            if target != GL_TEXTURE_1D {
                wrap(backend, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_BORDER);
            }
            if target == GL_TEXTURE_3D || target == GL_TEXTURE_CUBE_MAP_ARB {
                wrap(backend, GL_TEXTURE_WRAP_R, GL_CLAMP_TO_BORDER);
            }
            if flags & TF_BORDER != 0 {
                backend.tex_parameterfv(target, GL_TEXTURE_BORDER_COLOR, [0.0, 0.0, 0.0, 1.0]);
            } else {
                backend.tex_parameterfv(target, GL_TEXTURE_BORDER_COLOR, [0.0, 0.0, 0.0, 0.0]);
            }
        } else {
            wrap(backend, GL_TEXTURE_WRAP_S, GL_REPEAT);
            if target != GL_TEXTURE_1D {
                wrap(backend, GL_TEXTURE_WRAP_T, GL_REPEAT);
            }
            if target == GL_TEXTURE_3D || target == GL_TEXTURE_CUBE_MAP_ARB {
                wrap(backend, GL_TEXTURE_WRAP_R, GL_REPEAT);
            }
        }
    }

    /// R_SetTextureParameters (301): режим, клампы анизотропии/bias,
    /// обновление фильтров всех занятых слотов (update=true).
    /// Возвращает true, если строка режима была валидной.
    pub fn set_texture_parameters(&mut self, mode: &str, caps: &GlCaps, backend: &mut dyn GlBackend) -> bool {
        let (minf, magf, valid) = texture_filters_from_mode(mode);
        self.texture_min_filter = minf;
        self.texture_mag_filter = magf;
        self.anisotropy = bound(1.0, caps.anisotropy, caps.max_anisotropy);
        self.lod_bias = bound(-caps.max_lod_bias, caps.lod_bias, caps.max_lod_bias);
        let occupied: Vec<usize> = (0..self.num_textures)
            .filter(|&i| i < self.slots.len() && self.slots[i].texnum != 0)
            .collect();
        for i in occupied {
            self.bind(0, i, backend);
            self.tex_filter(i, true, caps, backend);
        }
        valid
    }

    /// GL_LoadTextureInternal (1576). Отклонения от C: Host_Error заменён
    /// возвратом 0 (MAX_TEXTURES / update-без-находки / пустой pic).
    pub fn load_texture_internal(
        &mut self,
        name: &str,
        pic: Option<RgbData>,
        flags: TexFlags,
        update: bool,
        caps: &GlCaps,
        backend: &mut dyn GlBackend,
    ) -> usize {
        if !self.name_ok(name) {
            return 0;
        }
        let existing = self.find_idx(name);
        if let Some(i) = existing {
            self.slots[i].cacheframe = self.load_sequence;
            if !update {
                return i;
            }
        }
        let Some(mut pic) = pic else {
            return 0;
        };
        if update && existing.is_none() {
            return 0;
        }
        if flags & TF_FORCE_COLOR != 0 {
            pic.flags |= IMAGE_HAS_COLOR;
        }
        let idx = match existing {
            Some(i) => {
                self.slots[i].flags |= flags;
                i
            }
            None => {
                let Some(i) = self.alloc_slot() else {
                    return 0;
                };
                self.slots[i] = GlTexture { name: name.to_string(), texnum: i as u32, flags, ..GlTexture::default() };
                i
            }
        };
        self.upload_texture(idx, &mut pic, update, None, caps, backend);
        self.tex_filter(idx, update, caps, backend);
        if !update {
            self.hash_insert(idx);
        }
        idx
    }

    /// GL_LoadTexture (1485). buf=None означает «читать с диска» —
    /// чистого FS тут нет, возвращается 0 (NEEDS: файловый источник).
    /// Хак #lab1_map*.mip -> TF_NEAREST сохранён.
    pub fn load_texture(
        &mut self,
        name: &str,
        buf: Option<&[u8]>,
        mut flags: TexFlags,
        filter: Option<&ImgFilter>,
        opts: &LoaderOpts,
        caps: &GlCaps,
        backend: &mut dyn GlBackend,
        jpeg: &dyn Decoder,
    ) -> usize {
        if !self.name_ok(name) {
            return 0;
        }
        if let Some(i) = self.find_idx(name) {
            self.slots[i].cacheframe = self.load_sequence;
            return i;
        }
        let mut local_opts = *opts;
        if flags & TF_NOFLIP_TGA != 0 {
            local_opts.dontflip_tga = true;
        }
        if flags & TF_KEEP_8BIT != 0 {
            local_opts.keep_8bit = true;
        }
        if name == "#lab1_map1.mip" || name == "#lab1_map2.mip" {
            flags |= TF_NEAREST;
        }
        let Some(data) = buf else {
            return 0;
        };
        let Ok(mut pic) = load_image_dispatch(name, data, &local_opts, jpeg) else {
            return 0;
        };
        if flags & TF_FORCE_COLOR != 0 {
            pic.flags |= IMAGE_HAS_COLOR;
        }
        let Some(idx) = self.alloc_slot() else {
            return 0;
        };
        let texnum = if flags & TF_SKYSIDE != 0 {
            let t = self.skybox_base_num;
            self.skybox_base_num += 1;
            t
        } else {
            idx as u32
        };
        self.slots[idx] = GlTexture { name: name.to_string(), texnum, flags, ..GlTexture::default() };
        self.upload_texture(idx, &mut pic, false, filter, caps, backend);
        self.tex_filter(idx, false, caps, backend);
        self.hash_insert(idx);
        idx
    }

    /// GL_CreateTexture (1662): пустой 32-битный слот из готового буфера.
    /// В C буфер алиасится по указателю; здесь копируется (безопасность).
    pub fn create_texture(
        &mut self,
        name: &str,
        width: i32,
        height: i32,
        buffer: &[u8],
        flags_in: TexFlags,
        caps: &GlCaps,
        backend: &mut dyn GlBackend,
    ) -> usize {
        let mut flags = flags_in;
        let mut pic = RgbData {
            width: width.max(0) as u16,
            height: height.max(0) as u16,
            typ: PixFormat::Rgba32,
            flags: IMAGE_HAS_COLOR | if flags & TF_HAS_ALPHA != 0 { IMAGE_HAS_ALPHA } else { 0 },
            buffer: buffer.to_vec(),
            ..RgbData::default()
        };
        if flags & TF_TEXTURE_1D != 0 {
            pic.height = 1;
        } else if flags & TF_TEXTURE_3D != 0 {
            if !caps.texture_3d_ext {
                return 0;
            }
            pic.depth = pic.width;
        } else if flags & TF_CUBEMAP != 0 {
            flags &= !TF_CUBEMAP;
            pic.flags |= IMAGE_CUBEMAP;
        }
        let tex = self.load_texture_internal(name, Some(pic), flags, false, caps, backend);
        if tex != 0 {
            self.set_texture_type(tex, if flags_in & TF_DEPTHMAP != 0 { TEX_DEPTHMAP } else { TEX_CUSTOM });
        }
        tex
    }

    /// GL_ProcessTexture (1709). Обе ветки реальные: gamma —
    /// `light_gamma` (Image_LightGamma), remap — [`image_remap`]
    /// (Image_RemapInternal: hue-замена палитры suit/plate, затем
    /// upload-путь декомпрессирует indexed в RGBA). Как в C
    /// (`Image_Process`): провал remap (не-indexed/без палитры) не
    /// отменяет загрузку — уходит неизменённая копия.
    pub fn process_texture(&mut self, tex_idx: usize, gamma: f32, top_color: i32, bottom_color: i32, caps: &GlCaps, backend: &mut dyn GlBackend) -> bool {
        if tex_idx == 0 || tex_idx >= self.slots.len() {
            return false;
        }
        let use_gamma = gamma != -1.0;
        let use_remap = !use_gamma && top_color != -1 && bottom_color != -1;
        if !use_gamma && !use_remap {
            return false;
        }
        let orig = match self.slots[tex_idx].original.clone() {
            Some(o) if self.slots[tex_idx].flags & (TF_KEEP_RGBDATA | TF_KEEP_8BIT) != 0 => o,
            _ => return false,
        };
        if orig.typ.is_dxt() {
            return false;
        }
        let mut pic = orig;
        if use_gamma {
            light_gamma(&mut pic, gamma);
        } else {
            let _ = image_remap(&mut pic, top_color, bottom_color);
        }
        self.upload_texture(tex_idx, &mut pic, true, None, caps, backend);
        self.tex_filter(tex_idx, true, caps, backend);
        true
    }

    /// R_FreeImage (3799) для слота: снять с хэша, отпустить original,
    /// delete в GL, слот очистить (имя пустое — слот переиспользуется).
    pub fn free_slot(&mut self, idx: usize, backend: &mut dyn GlBackend) -> bool {
        if idx >= self.slots.len() || self.slots[idx].name.is_empty() {
            return false;
        }
        self.hash_remove(idx);
        let texnum = self.slots[idx].texnum;
        self.slots[idx] = GlTexture::default();
        backend.delete_texture(texnum);
        true
    }

    /// GL_FreeImage (1798) по имени (без cacheframe-touch).
    pub fn free_image_by_name(&mut self, name: &str, backend: &mut dyn GlBackend) -> bool {
        if !self.name_ok(name) {
            return false;
        }
        match self.find_idx(name) {
            Some(i) => self.free_slot(i, backend),
            None => false,
        }
    }

    /// GL_FreeTexture (1830): texnum<=0 — no-op.
    pub fn free_texture(&mut self, idx: usize, backend: &mut dyn GlBackend) -> bool {
        if idx == 0 || !self.initialized {
            return false;
        }
        self.free_slot(idx, backend)
    }

    /// R_TextureList_f (380): строки таблицы + итого байт.
    pub fn texture_list(&self) -> (Vec<TextureListRow>, usize, usize) {
        let mut rows = Vec::new();
        let mut bytes = 0usize;
        for (i, t) in self.slots.iter().enumerate().take(self.num_textures) {
            if t.texnum == 0 {
                continue;
            }
            bytes += t.size;
            rows.push(TextureListRow {
                index: i,
                width: t.width,
                height: t.height,
                size_kb: t.size >> 10,
                format_name: texture_format_short_name(t.format).to_string(),
                target_name: gl_target_name(t.target).to_string(),
                is_normal: t.flags & TF_NORMALMAP != 0,
                encode_name: encode_short_name(t.encode).to_string(),
                wrap_name: if t.flags & TF_CLAMP != 0 {
                    "clamp  ".into()
                } else if t.flags & TF_BORDER != 0 {
                    "border ".into()
                } else if t.flags & TF_ALPHA_BORDER != 0 {
                    "aborder".into()
                } else {
                    "repeat ".into()
                },
                name: t.name.clone(),
            });
        }
        let count = rows.len();
        (rows, count, bytes)
    }

    /// R_ShutdownImages (4593) без unbind-цикла по юнитам
    /// (в C — GL_SelectTexture/pglBindTexture(0) по всем юнитам; NEEDS при GL-интеграции).
    pub fn shutdown_images(&mut self, backend: &mut dyn GlBackend) {
        if !self.initialized {
            return;
        }
        let occupied: Vec<usize> = (0..self.num_textures)
            .filter(|&i| i < self.slots.len() && self.slots[i].texnum != 0)
            .collect();
        for i in occupied {
            self.free_slot(i, backend);
        }
        self.slots.clear();
        for b in self.buckets.iter_mut() {
            b.clear();
        }
        self.num_textures = 0;
    }

    // ------------------------- upload -------------------------

    fn upload_texture(
        &mut self,
        idx: usize,
        pic: &mut RgbData,
        sub_image: bool,
        filter: Option<&ImgFilter>,
        caps: &GlCaps,
        backend: &mut dyn GlBackend,
    ) {
        if pic.flags & IMAGE_DDS_FORMAT != 0 {
            self.upload_texture_dxt(idx, pic, sub_image, caps, backend);
            return;
        }
        if let Some(f) = filter {
            // Image_Process(..., filter) в C GL_UploadTexture: фильтр до
            // FORCE_RGBA/размера в upload-пути; результат false (DXT и
            // пр. гарды) = картинка без фильтра, как пустой фильтр в C.
            let _ = image_apply_filter(pic, f);
        }
        let mut img_flags: u32 = 0;
        let (target, texnum, mut tflags, format, samples, in_format, tex_type, num_sides) = {
            let tex = &mut self.slots[idx];
            tex.src_width = pic.width;
            tex.src_height = pic.height;
            tex.width = pic.width;
            tex.height = pic.height;
            tex.fog_params = pic.fog_params;
            round_image_dimensions(&mut tex.width, &mut tex.height, tex.flags, caps, tex.flags & TF_NORMALMAP != 0);
            if pic.flags & IMAGE_HAS_LUMA != 0 {
                tex.flags |= TF_HAS_LUMA;
            }
            if tex.flags & TF_MAKELUMA != 0 {
                img_flags |= IMAGE_MAKE_LUMA;
                tex.flags &= !TF_MAKELUMA;
            }
            if !sub_image && tex.flags & TF_KEEP_8BIT != 0 {
                tex.original = Some(pic.clone()); // C: FS_CopyImage
            }
            if !sub_image && tex.flags & TF_KEEP_RGBDATA != 0 {
                tex.original = Some(pic.clone()); // C: алиас указателя, здесь клон
            }
            if pic.typ.is_indexed() {
                img_flags |= IMAGE_FORCE_RGBA;
            }
            (tex.target, tex.texnum, tex.flags, tex.format, 0, 0, tex.tex_type, 1)
        };
        let _ = (target, texnum, format, samples, in_format, tex_type, num_sides);
        // Image_Process(img_flags): FORCE_RGBA — наша force_rgba, MAKE_LUMA — make_luma_image
        if img_flags & IMAGE_MAKE_LUMA != 0 {
            if let Ok(m) = make_luma_image(pic.clone()) {
                *pic = m;
            }
        }
        if img_flags & IMAGE_FORCE_RGBA != 0 {
            let _ = pic.force_rgba();
        }
        let tex = &mut self.slots[idx];
        if tex.flags & TF_LUMINANCE != 0 {
            if tex.flags & TF_DEPTHMAP == 0 {
                make_luminance_rgb(pic);
                tex.flags &= !TF_LUMINANCE;
            }
            pic.flags &= !IMAGE_HAS_COLOR;
        }
        let mut samples = calc_texture_samples(pic.flags);
        if pic.flags & IMAGE_HAS_ALPHA != 0 {
            tex.flags |= TF_HAS_ALPHA;
        }
        let in_format = pic.typ.gl_format();
        let out_format = texture_format(&mut tex.flags, &mut samples, caps);
        tex.format = out_format as i32;
        let mut tflags2 = tex.flags;
        // определение target (как в C)
        let (mut target2, mut num_sides2) = (GL_TEXTURE_2D, 1u32);
        if pic.flags & IMAGE_CUBEMAP != 0 {
            if caps.cubemap_ext {
                num_sides2 = 6;
                target2 = GL_TEXTURE_CUBE_MAP_ARB;
                tex.flags |= TF_CUBEMAP;
                if !caps.seamless_cubemap_ext && tex.flags & (TF_BORDER | TF_ALPHA_BORDER) != 0 {
                    tex.flags &= !(TF_BORDER | TF_ALPHA_BORDER);
                    tex.flags |= TF_CLAMP;
                }
            } else {
                tex.flags &= !TF_CUBEMAP;
            }
        } else if tex.flags & TF_TEXTURE_1D != 0 {
            target2 = GL_TEXTURE_1D;
        } else if tex.flags & TF_TEXTURE_RECTANGLE != 0 {
            if caps.max_2d_rectangle_size > 0 {
                target2 = caps.tex_rectangle_target;
            }
        } else if tex.flags & TF_TEXTURE_3D != 0 {
            target2 = GL_TEXTURE_3D;
        }
        tex.target = target2;
        tflags2 = tex.flags;
        let data_type = if tex.flags & TF_FLOATDATA != 0 { GL_FLOAT } else { GL_UNSIGNED_BYTE };
        let in_fmt = if tex.flags & TF_DEPTHMAP != 0 { GL_DEPTH_COMPONENT } else { in_format };
        // texType (1413)
        if tex.flags & TF_NOPICMIP != 0 {
            tex.tex_type = TEX_NOMIP;
        } else if tex.flags & TF_CUBEMAP != 0 {
            tex.tex_type = TEX_CUBEMAP;
        } else if tex.flags & TF_DECAL == TF_DECAL {
            tex.tex_type = TEX_DECAL;
        }
        let (twidth, theight, srcw, srch, texnum2) =
            (tex.width as u32, tex.height as u32, tex.src_width as u32, tex.src_height as u32, tex.texnum);
        backend.bind_texture(target2, texnum2);
        let bpp = pic.typ.bpp();
        let side_offset = pic.width as usize * pic.height as usize * bpp;
        let texsize = twidth as usize * theight as usize * samples.max(0) as usize;
        let is_cube = target2 == GL_TEXTURE_CUBE_MAP_ARB;
        let sgis_pre = caps.sgis_mipmaps_ext
            && if is_cube {
                tex.flags & TF_NORMALMAP == 0
            } else {
                tex.flags & (TF_NORMALMAP | TF_ALPHACONTRAST) == 0
            };
        let tex_flags_loop = tex.flags;
        for side in 0..num_sides2 {
            let start = side as usize * side_offset;
            let end = (start + side_offset).min(pic.buffer.len());
            let src_slice: &[u8] = if end >= start { &pic.buffer[start..end] } else { &[] };
            let mut data_owned: Vec<u8> = if (twidth == srcw && theight == srch)
                || (tflags2 & (TF_TEXTURE_1D | TF_TEXTURE_3D)) != 0
            {
                src_slice.to_vec()
            } else {
                resample_texture(src_slice, srcw, srch, twidth, theight, tex_flags_loop & TF_NORMALMAP != 0)
            };
            if tex_flags_loop & (TF_NOMIPMAP | TF_SKYSIDE | TF_TEXTURE_3D) == 0 {
                let gt = self.gamma_table;
                apply_gamma_inplace(&mut data_owned, tex_flags_loop & TF_NORMALMAP != 0, &gt);
            }
            if target2 != GL_TEXTURE_1D && target2 != GL_TEXTURE_3D {
                if sgis_pre {
                    backend.generate_mipmaps(target2);
                }
            }
            backend.upload(&UploadRequest {
                target: target2,
                format: out_format as i32,
                in_format: in_fmt,
                data_type,
                level: 0,
                side: side as i32,
                width: twidth,
                height: theight,
                depth: pic.depth as u32,
                sub_image,
                compressed: false,
                data: &data_owned,
            });
            if target2 != GL_TEXTURE_1D
                && target2 != GL_TEXTURE_3D
                && !sgis_pre
                && tex_flags_loop & TF_NOMIPMAP == 0
            {
                for (mip_level, (lw, lh, lvl)) in software_mipmap_levels(&data_owned, twidth, theight, pic.width as u32, tex_flags_loop).into_iter().enumerate() {
                    backend.upload(&UploadRequest {
                        target: target2,
                        format: out_format as i32,
                        in_format: in_fmt,
                        data_type,
                        // Как в C GL_GenerateMipmaps: mipLevel растёт с 1;
                        // раньше тут был вечный 0 — в реальном GL программные
                        // мипы перезаписывали бы уровень 0.
                        level: (mip_level + 1) as i32,
                        side: side as i32,
                        width: lw,
                        height: lh,
                        depth: pic.depth as u32,
                        sub_image,
                        compressed: false,
                        data: &lvl,
                    });
                }
            }
            let _ = num_sides2;
            self.slots[idx].size += texsize;
        }
    }

    fn upload_texture_dxt(
        &mut self,
        idx: usize,
        pic: &mut RgbData,
        sub_image: bool,
        caps: &GlCaps,
        backend: &mut dyn GlBackend,
    ) {
        let tex = &mut self.slots[idx];
        tex.src_width = pic.width;
        tex.src_height = pic.height;
        tex.width = pic.width;
        tex.height = pic.height;
        tex.fog_params = pic.fog_params;
        round_image_dimensions(&mut tex.width, &mut tex.height, tex.flags, caps, tex.flags & TF_NORMALMAP != 0);
        tex.flags &= !(TF_KEEP_8BIT | TF_KEEP_RGBDATA);
        tex.flags |= TF_NOPICMIP;
        tex.encode = pic.encode as i32;
        let mut samples = calc_texture_samples(pic.flags);
        if pic.flags & IMAGE_HAS_ALPHA != 0 {
            tex.flags |= TF_HAS_ALPHA;
        }
        if pic.num_mips == 0 {
            tex.flags |= TF_NOMIPMAP;
        }
        let mut in_format = pic.typ.gl_format();
        if pic.typ.is_dxt() {
            tex.format = in_format as i32;
        } else {
            tex.format = texture_format(&mut tex.flags, &mut samples, caps) as i32;
        }
        if tex.flags & TF_HAS_ALPHA == 0 && in_format == GL_COMPRESSED_RGBA_S3TC_DXT1_EXT {
            tex.format = GL_COMPRESSED_RGB_S3TC_DXT1_EXT as i32;
            in_format = GL_COMPRESSED_RGB_S3TC_DXT1_EXT;
        }
        let (mut target, mut num_sides) = (GL_TEXTURE_2D, 1u32);
        if pic.flags & IMAGE_CUBEMAP != 0 {
            if caps.cubemap_ext {
                num_sides = 6;
                target = GL_TEXTURE_CUBE_MAP_ARB;
                tex.flags |= TF_CUBEMAP;
                if !caps.seamless_cubemap_ext && tex.flags & (TF_BORDER | TF_ALPHA_BORDER) != 0 {
                    tex.flags &= !(TF_BORDER | TF_ALPHA_BORDER);
                    tex.flags |= TF_CLAMP;
                }
            } else {
                tex.flags &= !TF_CUBEMAP;
            }
        } else if tex.flags & TF_TEXTURE_1D != 0 || pic.height <= 1 {
            target = GL_TEXTURE_1D;
        } else if tex.flags & TF_TEXTURE_RECTANGLE != 0 {
            if caps.max_2d_rectangle_size > 0 {
                target = caps.tex_rectangle_target;
            }
        } else if tex.flags & TF_TEXTURE_3D != 0 {
            target = GL_TEXTURE_3D;
        }
        tex.target = target;
        let out_format = tex.format;
        let texnum = tex.texnum;
        tex.size = pic.buffer.len();
        backend.bind_texture(target, texnum);
        let num_mips: u32 = if pic.num_mips > 0 { pic.num_mips as u32 } else { 1 };
        let mut offset = 0usize;
        for side in 0..num_sides {
            let _ = side;
            for j in 0..num_mips {
                let w = ((pic.width as u32) >> j).max(1);
                let h = ((pic.height as u32) >> j).max(1);
                let texsize = dxt_linear_size(pic.typ, w, h, pic.depth as u32);
                let end = (offset + texsize).min(pic.buffer.len());
                let data: &[u8] = if offset <= pic.buffer.len() { &pic.buffer[offset..end] } else { &[] };
                let compressed = pic.typ.is_dxt();
                backend.upload(&UploadRequest {
                    target,
                    format: if compressed { in_format as i32 } else { out_format },
                    in_format,
                    data_type: GL_UNSIGNED_BYTE,
                    level: j as i32,
                    side: side as i32,
                    width: w,
                    height: h,
                    depth: pic.depth as u32,
                    sub_image,
                    compressed,
                    data,
                });
                offset += texsize;
            }
        }
    }
}

fn GL_TEXTURE_MAX_ANISOTROBY_EXT_FIX() -> GlEnum {
    GL_TEXTURE_MAX_ANISOTROPY_EXT
}

/// Строка R_TextureList_f.
#[derive(Clone, Debug)]
pub struct TextureListRow {
    pub index: usize,
    pub width: u16,
    pub height: u16,
    pub size_kb: usize,
    pub format_name: String,
    pub target_name: String,
    pub is_normal: bool,
    pub encode_name: String,
    pub wrap_name: String,
    pub name: String,
}

// ========================= builtin-текстуры =============================
// Порт R_Init*Texture (3851-4487). В C все пишут в общие data2D/r_image
// (data2D перед каждой инициализацией залит 0xFF в R_InitBuiltinTextures) —
// здесь каждая функция возвращает свой RgbData; «предзаливка 0xFF»
// воспроизведена там, где C канал не пишет (particle RGB, sky alpha и т.п.).

fn rgba_pic(w: u16, h: u16, mut buf: Vec<u8>, flags: u32) -> RgbData {
    buf.resize((w as usize * h as usize * 4).max(buf.len()), 0xFF);
    RgbData {
        width: w,
        height: h,
        typ: PixFormat::Rgba32,
        flags,
        buffer: buf,
        ..RgbData::default()
    }
}

pub fn init_default_texture() -> (RgbData, TexFlags) {
    let mut buf = vec![0xFFu8; 16 * 16 * 4];
    for y in 0..16u32 {
        for x in 0..16u32 {
            let v: u32 = if ((y < 8) ^ (x < 8)) { 0xFFFF00FF } else { 0xFF000000 };
            let o = ((y * 16 + x) * 4) as usize;
            buf[o..o + 4].copy_from_slice(&v.to_le_bytes());
        }
    }
    (rgba_pic(16, 16, buf, IMAGE_HAS_COLOR), 0)
}

pub fn init_particle_texture() -> (RgbData, TexFlags) {
    // C пишет только альфу; RGB остаётся предзаливкой 0xFF.
    let mut buf = vec![0xFFu8; 16 * 16 * 4];
    for x in 0..16i32 {
        let dx2 = x - 8;
        let dx2 = dx2 * dx2;
        for y in 0..16i32 {
            let dy = y - 8;
            let d = 255.0 - 35.0 * ((dx2 + dy * dy) as f32).sqrt();
            let dv = bound(0.0, d, 255.0) as u8;
            buf[((y * 16 + x) * 4 + 3) as usize] = dv;
        }
    }
    (rgba_pic(16, 16, buf, IMAGE_HAS_COLOR | IMAGE_HAS_ALPHA), TF_NOPICMIP | TF_NOMIPMAP)
}

pub const PARTICLE_TEXTURE: [[u8; 8]; 8] = [
    [0, 0, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 1, 1, 0, 0, 0],
    [0, 0, 0, 1, 1, 0, 0, 0],
    [0, 1, 1, 1, 1, 1, 1, 0],
    [0, 1, 1, 1, 1, 1, 1, 0],
    [0, 0, 0, 1, 1, 0, 0, 0],
    [0, 0, 0, 1, 1, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 0, 0],
];
pub const OLD_PARTICLE_TEXTURE: [[u8; 8]; 8] = [
    [0, 0, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 0, 0],
    [0, 0, 1, 1, 1, 1, 0, 0],
    [0, 0, 1, 1, 1, 1, 0, 0],
    [0, 0, 1, 1, 1, 1, 0, 0],
    [0, 0, 1, 1, 1, 1, 0, 0],
    [0, 0, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 0, 0],
];

fn init_particle_table(table: [[u8; 8]; 8]) -> (RgbData, TexFlags) {
    // В C индекс [x][y] (транспонировано) — сохранено.
    let mut buf = vec![0xFFu8; 8 * 8 * 4];
    for x in 0..8usize {
        for y in 0..8usize {
            let o = (y * 8 + x) * 4;
            buf[o] = 255;
            buf[o + 1] = 255;
            buf[o + 2] = 255;
            buf[o + 3] = table[x][y] * 255;
        }
    }
    (rgba_pic(8, 8, buf, IMAGE_HAS_COLOR | IMAGE_HAS_ALPHA), TF_NOPICMIP | TF_NOMIPMAP)
}

pub fn init_old_particle_texture() -> (RgbData, TexFlags) {
    init_particle_table(OLD_PARTICLE_TEXTURE)
}

pub fn init_particle_texture2() -> (RgbData, TexFlags) {
    init_particle_table(PARTICLE_TEXTURE)
}

pub fn init_sky_texture() -> (RgbData, TexFlags) {
    let mut buf = vec![0u8; 16 * 16 * 4];
    for px in buf.chunks_exact_mut(4) {
        px.copy_from_slice(&0xFFFFDEB5u32.to_le_bytes());
    }
    (rgba_pic(16, 16, buf, IMAGE_HAS_COLOR), TF_NOPICMIP | TF_UNCOMPRESSED)
}

pub fn init_cinematic_texture() -> (RgbData, TexFlags) {
    // В C data2D предзалит 0xFF и функция ничего не пишет.
    (rgba_pic(256, 256, vec![0xFFu8; 256 * 256 * 4], IMAGE_HAS_COLOR), TF_NOMIPMAP | TF_NOPICMIP | TF_UNCOMPRESSED | TF_CLAMP)
}

pub fn init_solid_color_texture(color: u8) -> (RgbData, TexFlags) {
    (
        RgbData {
            width: 1,
            height: 1,
            typ: PixFormat::Rgb24,
            flags: IMAGE_HAS_COLOR,
            buffer: vec![color, color, color],
            ..RgbData::default()
        },
        TF_NOPICMIP | TF_UNCOMPRESSED,
    )
}
pub fn init_white_texture() -> (RgbData, TexFlags) {
    init_solid_color_texture(255)
}
pub fn init_gray_texture() -> (RgbData, TexFlags) {
    init_solid_color_texture(127)
}
pub fn init_black_texture() -> (RgbData, TexFlags) {
    init_solid_color_texture(0)
}

pub fn init_blank_bump_texture() -> (RgbData, TexFlags) {
    let mut buf = vec![0xFFu8; 16 * 16 * 4];
    for px in buf.chunks_exact_mut(4) {
        px[0] = 127;
        px[1] = 127;
        px[2] = 255;
    }
    (rgba_pic(16, 16, buf, IMAGE_HAS_COLOR), TF_NORMALMAP | TF_UNCOMPRESSED)
}

pub fn init_blank_deluxe_texture() -> (RgbData, TexFlags) {
    let mut buf = vec![0xFFu8; 16 * 16 * 4];
    for px in buf.chunks_exact_mut(4) {
        px[0] = 127;
        px[1] = 127;
        px[2] = 0;
    }
    (rgba_pic(16, 16, buf, IMAGE_HAS_COLOR), TF_NORMALMAP | TF_UNCOMPRESSED)
}

pub fn init_atten_texture_gamma(gamma: f32) -> (RgbData, TexFlags) {
    let mut buf = vec![0u8; 256 * 4];
    for i in 0..256usize {
        let mut atten = 255.0 - bound(0.0, 255.0 * (((i as f32 + 0.5) / 256.0).powf(gamma)) + 0.5, 255.0);
        if i == 255 || i == 0 {
            atten = 0.0;
        }
        let a = atten as u8;
        buf[i * 4..i * 4 + 4].copy_from_slice(&[a, a, a, a]);
    }
    (rgba_pic(256, 1, buf, IMAGE_HAS_COLOR), TF_UNCOMPRESSED | TF_NOMIPMAP | TF_CLAMP | TF_TEXTURE_1D)
}
pub fn init_attenuation_texture() -> (RgbData, TexFlags) {
    init_atten_texture_gamma(1.5)
}
pub fn init_attenuation_texture2() -> (RgbData, TexFlags) {
    init_atten_texture_gamma(0.5)
}
pub fn init_attenuation_texture3() -> (RgbData, TexFlags) {
    init_atten_texture_gamma(3.5)
}
pub fn init_attenuation_texture_no_atten() -> (RgbData, TexFlags) {
    (rgba_pic(256, 1, vec![0xFFu8; 256 * 4], IMAGE_HAS_COLOR), TF_UNCOMPRESSED | TF_NOMIPMAP | TF_CLAMP | TF_TEXTURE_1D)
}

pub fn init_atten_texture_3d(caps: &GlCaps) -> Option<(RgbData, TexFlags)> {
    if !caps.texture_3d_ext {
        return None;
    }
    let size = 32usize;
    let mut buf = vec![0xFFu8; size * size * size * 4];
    for x in 0..size {
        for y in 0..size {
            for z in 0..size {
                let v = [
                    (x as f32 + 0.5) * (2.0 / size as f32) - 1.0,
                    (y as f32 + 0.5) * (2.0 / size as f32) - 1.0,
                    (z as f32 + 0.5) * (2.0 / size as f32) - 1.0,
                ];
                let mut intensity = 1.0 - (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
                if intensity > 0.0 {
                    intensity = intensity * intensity * 215.5;
                }
                let d = bound(0.0, intensity, 255.0) as u8;
                let o = ((z * size + y) * size + x) * 4;
                buf[o] = d;
                buf[o + 1] = d;
                buf[o + 2] = d;
            }
        }
    }
    Some((
        RgbData {
            width: 32,
            height: 32,
            depth: 32,
            typ: PixFormat::Rgba32,
            flags: IMAGE_HAS_COLOR,
            buffer: buf,
            ..RgbData::default()
        },
        TF_UNCOMPRESSED | TF_NOMIPMAP | TF_CLAMP | TF_TEXTURE_3D,
    ))
}

pub fn init_dlight_texture() -> (RgbData, TexFlags) {
    (
        rgba_pic(BLOCK_SIZE_DEFAULT, BLOCK_SIZE_DEFAULT, vec![0u8; (BLOCK_SIZE_DEFAULT as usize) * (BLOCK_SIZE_DEFAULT as usize) * 4], IMAGE_HAS_COLOR),
        TF_NOPICMIP | TF_UNCOMPRESSED | TF_NOMIPMAP,
    )
}
pub fn init_dlight_texture2() -> (RgbData, TexFlags) {
    (
        rgba_pic(BLOCK_SIZE_MAX, BLOCK_SIZE_MAX, vec![0u8; (BLOCK_SIZE_MAX as usize) * (BLOCK_SIZE_MAX as usize) * 4], IMAGE_HAS_COLOR),
        TF_NOPICMIP | TF_UNCOMPRESSED | TF_NOMIPMAP,
    )
}

pub fn init_normalize_cubemap(caps: &GlCaps) -> Option<(RgbData, TexFlags)> {
    if !caps.cubemap_ext {
        return None;
    }
    let size = 32usize;
    let mut buf = vec![0u8; size * size * 4 * 6];
    for i in 0..6 {
        for y in 0..size {
            for x in 0..size {
                let s = ((x as f32 + 0.5) * (2.0 / size as f32)) - 1.0;
                let t = ((y as f32 + 0.5) * (2.0 / size as f32)) - 1.0;
                let v = match i {
                    0 => [1.0, -t, -s],
                    1 => [-1.0, -t, s],
                    2 => [s, 1.0, t],
                    3 => [s, -1.0, -t],
                    4 => [s, -t, 1.0],
                    _ => [-s, -t, -1.0],
                };
                let n = normalize_or_zero(v);
                let o = (i * size * size + y * size + x) * 4;
                buf[o..o + 4].copy_from_slice(&normal_rgba(n));
            }
        }
    }
    Some((
        RgbData {
            width: size as u16,
            height: size as u16,
            typ: PixFormat::Rgba32,
            flags: IMAGE_CUBEMAP | IMAGE_HAS_COLOR,
            buffer: buf,
            ..RgbData::default()
        },
        TF_NOPICMIP | TF_NOMIPMAP | TF_UNCOMPRESSED | TF_CUBEMAP | TF_CLAMP,
    ))
}

pub fn init_dlight_cubemap(caps: &GlCaps) -> Option<(RgbData, TexFlags)> {
    if !caps.cubemap_ext {
        return None;
    }
    let size = 4usize;
    let mut buf = vec![0xFFu8; size * size * 4 * 6]; // альфу в C пишет предзаливка
    for i in 0..6 {
        for x in 0..size as i32 {
            let dx2 = (x - size as i32 / 2).pow(2);
            for y in 0..size as i32 {
                let dy = y - size as i32 / 2;
                let d = 255.0 - 35.0 * ((dx2 + dy * dy) as f32).sqrt();
                let dv = bound(0.0, d, 255.0) as u8;
                let o = (i * size * size + y as usize * size + x as usize) * 4;
                buf[o] = dv;
                buf[o + 1] = dv;
                buf[o + 2] = dv;
            }
        }
    }
    Some((
        RgbData { width: 4, height: 4, typ: PixFormat::Rgba32, flags: IMAGE_CUBEMAP | IMAGE_HAS_COLOR, buffer: buf, ..RgbData::default() },
        TF_NOPICMIP | TF_NOMIPMAP | TF_UNCOMPRESSED | TF_CUBEMAP | TF_CLAMP,
    ))
}

pub fn init_gray_cubemap(caps: &GlCaps) -> Option<(RgbData, TexFlags)> {
    if !caps.cubemap_ext {
        return None;
    }
    Some((
        RgbData { width: 4, height: 4, typ: PixFormat::Rgba32, flags: IMAGE_CUBEMAP | IMAGE_HAS_COLOR, buffer: vec![0x7F; 4 * 4 * 6 * 4], ..RgbData::default() },
        TF_NOPICMIP | TF_NOMIPMAP | TF_UNCOMPRESSED | TF_CUBEMAP | TF_CLAMP,
    ))
}
pub fn init_white_cubemap(caps: &GlCaps) -> Option<(RgbData, TexFlags)> {
    if !caps.cubemap_ext {
        return None;
    }
    Some((
        RgbData { width: 4, height: 4, typ: PixFormat::Rgba32, flags: IMAGE_CUBEMAP | IMAGE_HAS_COLOR, buffer: vec![0xFF; 4 * 4 * 6 * 4], ..RgbData::default() },
        TF_NOPICMIP | TF_NOMIPMAP | TF_UNCOMPRESSED | TF_CUBEMAP | TF_CLAMP,
    ))
}

pub fn init_alpha_contrast() -> (RgbData, TexFlags) {
    // C: Q_memset(data, size=64, r_image.size) — все байты 64; pic.flags не выставляет (0).
    let mut pic = RgbData { width: 64, height: 64, typ: PixFormat::Rgba32, buffer: vec![64u8; 64 * 64 * 4], ..RgbData::default() };
    pic.flags = 0;
    (pic, TF_NOPICMIP | TF_UNCOMPRESSED | TF_ALPHACONTRAST | TF_INTENSITY)
}

pub fn init_vsdct_cubemap() -> (RgbData, TexFlags) {
    let data: [u8; 24] = [
        0xFF, 0x00, 0x33, 0x33, 0xFF, 0x00, 0x99, 0x33, 0x00, 0xFF, 0x33, 0x99, 0x00, 0xFF, 0x99, 0x99, 0x00, 0x00, 0x33, 0xFF,
        0x00, 0x00, 0x99, 0xFF,
    ];
    (
        RgbData {
            width: 1,
            height: 1,
            typ: PixFormat::Rgba32,
            flags: IMAGE_CUBEMAP | IMAGE_HAS_COLOR | IMAGE_HAS_ALPHA,
            buffer: data.to_vec(),
            ..RgbData::default()
        },
        TF_NOPICMIP | TF_UNCOMPRESSED | TF_NEAREST | TF_CUBEMAP | TF_CLAMP,
    )
}

/// Индексы builtin-текстур (аналог полей tr.* в C).
#[derive(Clone, Copy, Debug, Default)]
pub struct BuiltinTextures {
    pub default_texture: usize,
    pub white_texture: usize,
    pub gray_texture: usize,
    pub black_texture: usize,
    pub particle_texture: usize,
    pub old_particle_texture: usize,
    pub particle_texture2: usize,
    pub cinematic_texture: usize,
    pub dlight_texture: usize,
    pub dlight_texture2: usize,
    pub attenuation_texture: usize,
    pub attenuation_texture2: usize,
    pub attenuation_texture3: usize,
    pub attenuation_stub_texture: usize,
    pub normalize_texture: usize,
    pub blankbump_texture: usize,
    pub blankdeluxe_texture: usize,
    pub dlight_cube_texture: usize,
    pub gray_cube_texture: usize,
    pub white_cube_texture: usize,
    pub attenuation_texture3d: usize,
    pub sky_texture: usize,
    pub acontrast_texture: usize,
    pub vsdct_cube_texture: usize,
}

/// R_InitBuiltinTextures (4495): таблица в исходном порядке.
/// Пропущенные при неподдерживаемых caps получают 0 (как NULL в C).
pub fn init_builtin_textures(cache: &mut TextureCache, caps: &GlCaps, backend: &mut dyn GlBackend) -> BuiltinTextures {
    type InitFn = fn(&GlCaps) -> Option<(RgbData, TexFlags)>;
    fn wrap(f: fn() -> (RgbData, TexFlags)) -> InitFn {
        // fn-item в fn-pointer через статичную обёртку ниже не нужен:
        // используем прямые fn-указатели адаптеры-таблицу макросом нельзя,
        // поэтому таблица строится перечислением в коде под циклом.
        let _ = f;
        |_| None
    }
    let _ = wrap;
    let entries: Vec<(&'static str, u8, Option<(RgbData, TexFlags)>)> = vec![
        ("*default", TEX_SYSTEM, Some(init_default_texture())),
        ("*white", TEX_SYSTEM, Some(init_white_texture())),
        ("*gray", TEX_SYSTEM, Some(init_gray_texture())),
        ("*black", TEX_SYSTEM, Some(init_black_texture())),
        ("*particle", TEX_SYSTEM, Some(init_particle_texture())),
        ("*oldparticle", TEX_SYSTEM, Some(init_old_particle_texture())),
        ("*particle2", TEX_SYSTEM, Some(init_particle_texture2())),
        ("*cintexture", TEX_NOMIP, Some(init_cinematic_texture())),
        ("*dlight", TEX_LIGHTMAP, Some(init_dlight_texture())),
        ("*dlight2", TEX_LIGHTMAP, Some(init_dlight_texture2())),
        ("*atten", TEX_SYSTEM, Some(init_attenuation_texture())),
        ("*atten2", TEX_SYSTEM, Some(init_attenuation_texture2())),
        ("*atten3", TEX_SYSTEM, Some(init_attenuation_texture3())),
        ("*attnno", TEX_SYSTEM, Some(init_attenuation_texture_no_atten())),
        ("*normalize", TEX_CUBEMAP, init_normalize_cubemap(caps)),
        ("*blankbump", TEX_SYSTEM, Some(init_blank_bump_texture())),
        ("*blankdeluxe", TEX_SYSTEM, Some(init_blank_deluxe_texture())),
        ("*lightCube", TEX_CUBEMAP, init_dlight_cubemap(caps)),
        ("*grayCube", TEX_CUBEMAP, init_gray_cubemap(caps)),
        ("*whiteCube", TEX_CUBEMAP, init_white_cubemap(caps)),
        ("*atten3D", TEX_SYSTEM, init_atten_texture_3d(caps)),
        ("*sky", TEX_SYSTEM, Some(init_sky_texture())),
        ("*alphaContrast", TEX_SYSTEM, Some(init_alpha_contrast())),
        ("*vsdct", TEX_SYSTEM, Some(init_vsdct_cubemap())),
    ];
    let mut out = BuiltinTextures::default();
    let mut fields: Vec<usize> = Vec::new();
    for (name, tex_type, init) in entries {
        let idx = match init {
            Some((pic, flags)) => {
                let i = cache.load_texture_internal(name, Some(pic), flags, false, caps, backend);
                if i != 0 {
                    cache.set_texture_type(i, tex_type);
                }
                i
            }
            None => 0,
        };
        fields.push(idx);
    }
    out.default_texture = fields[0];
    out.white_texture = fields[1];
    out.gray_texture = fields[2];
    out.black_texture = fields[3];
    out.particle_texture = fields[4];
    out.old_particle_texture = fields[5];
    out.particle_texture2 = fields[6];
    out.cinematic_texture = fields[7];
    out.dlight_texture = fields[8];
    out.dlight_texture2 = fields[9];
    out.attenuation_texture = fields[10];
    out.attenuation_texture2 = fields[11];
    out.attenuation_texture3 = fields[12];
    out.attenuation_stub_texture = fields[13];
    out.normalize_texture = fields[14];
    out.blankbump_texture = fields[15];
    out.blankdeluxe_texture = fields[16];
    out.dlight_cube_texture = fields[17];
    out.gray_cube_texture = fields[18];
    out.white_cube_texture = fields[19];
    out.attenuation_texture3d = fields[20];
    out.sky_texture = fields[21];
    out.acontrast_texture = fields[22];
    out.vsdct_cube_texture = fields[23];
    cache.default_texture = out.default_texture;
    out
}

/// R_InitImages (4555) минус R_ParseTexFilters("scripts/texfilter.txt") —
/// тот живёт в gl_rmisc.c и читает FS; NEEDS при интеграции.
pub fn init_images(caps: &GlCaps, backend: &mut dyn GlBackend) -> (TextureCache, BuiltinTextures) {
    let mut cache = TextureCache::new();
    cache.set_texture_parameters("GL_LINEAR_MIPMAP_LINEAR", caps, backend);
    let builtins = init_builtin_textures(&mut cache, caps, backend);
    (cache, builtins)
}

// ================================ тесты ==================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[derive(Default)]
    struct MockGl {
        uploads: RefCell<Vec<(GlEnum, i32, u32, u32, bool, bool, Vec<u8>)>>,
        binds: RefCell<Vec<(GlEnum, u32)>>,
        params: RefCell<Vec<(GlEnum, GlEnum, i32)>>,
        deleted: RefCell<Vec<u32>>,
    }
    impl GlBackend for MockGl {
        fn select_texture(&mut self, _tmu: i32) {}
        fn enable(&mut self, _t: GlEnum) {}
        fn disable(&mut self, _t: GlEnum) {}
        fn bind_texture(&mut self, target: GlEnum, id: u32) {
            self.binds.borrow_mut().push((target, id));
        }
        fn delete_texture(&mut self, id: u32) {
            self.deleted.borrow_mut().push(id);
        }
        fn tex_parameteri(&mut self, target: GlEnum, pname: GlEnum, param: i32) {
            self.params.borrow_mut().push((target, pname, param));
        }
        fn tex_parameterf(&mut self, _t: GlEnum, _p: GlEnum, _v: f32) {}
        fn tex_parameterfv(&mut self, _t: GlEnum, _p: GlEnum, _v: [f32; 4]) {}
        fn upload(&mut self, req: &UploadRequest<'_>) {
            self.uploads.borrow_mut().push((
                req.target,
                req.format,
                req.width,
                req.height,
                req.compressed,
                req.sub_image,
                req.data.to_vec(),
            ));
        }
        fn generate_mipmaps(&mut self, _t: GlEnum) {}
    }

    fn tga_2x1_24() -> Vec<u8> {
        let mut v = vec![0u8; 18];
        v[2] = 2;
        v[12] = 2;
        v[14] = 1;
        v[16] = 24;
        // BGR pixels: blue (255,0,0), green (0,255,0)
        v.extend_from_slice(&[255, 0, 0, 0, 255, 0]);
        v
    }

    fn bmp_2x1_24() -> Vec<u8> {
        let mut v = Vec::new();
        v.extend_from_slice(b"BM");
        let put32 = |v: &mut Vec<u8>, x: u32| v.extend_from_slice(&x.to_le_bytes());
        put32(&mut v, 0); // fileSize (C ворнит, игнор)
        put32(&mut v, 0); // reserved0
        put32(&mut v, 54); // offset
        put32(&mut v, 40);
        put32(&mut v, 2); // width
        put32(&mut v, 1); // height
        v.extend_from_slice(&1u16.to_le_bytes());
        v.extend_from_slice(&24u16.to_le_bytes());
        put32(&mut v, 0); // compression
        put32(&mut v, 12); // data size
        put32(&mut v, 0);
        put32(&mut v, 0);
        put32(&mut v, 0);
        put32(&mut v, 0);
        // BGR: blue, green + pad 2 bytes (6 -> 8)
        v.extend_from_slice(&[255, 0, 0, 0, 255, 0, 0, 0]);
        v
    }

    #[test]
    fn hash_and_pow() {
        assert_eq!(com_hash_key("", 64), 0);
        assert_eq!(com_hash_key("a", 64), 33); // 97 % 64
        assert_eq!(nearest_pow(100, false), 128);
        assert_eq!(nearest_pow(100, true), 64);
        assert_eq!(nearest_pow(0, false), 1);
        assert_eq!(nearest_pow(-5, false), 1);
    }

    #[test]
    fn samples_tables() {
        assert_eq!(calc_texture_samples(0), 1);
        assert_eq!(calc_texture_samples(IMAGE_HAS_ALPHA), 2);
        assert_eq!(calc_texture_samples(IMAGE_HAS_COLOR), 3);
        assert_eq!(calc_texture_samples(IMAGE_HAS_COLOR | IMAGE_HAS_ALPHA), 4);
        assert_eq!(image_flags_from_samples(4), IMAGE_HAS_COLOR | IMAGE_HAS_ALPHA);
        assert_eq!(image_flags_from_samples(7), 0);
        assert_eq!(calc_image_samples(1, 4), 4);
        assert_eq!(calc_image_samples(2, 3), 4);
        assert_eq!(calc_image_samples(3, 1), 3);
        assert_eq!(calc_image_samples(4, 2), 4);
    }

    #[test]
    fn tga_24_bottom_up() {
        let pic = load_tga("x.tga", &tga_2x1_24(), &LoaderOpts::default()).unwrap();
        assert_eq!(&pic.buffer, &[0, 0, 255, 255, 0, 255, 0, 255]);
        assert!(pic.flags & IMAGE_HAS_COLOR != 0);
    }

    #[test]
    fn tga_rle_run() {
        let mut v = vec![0u8; 18];
        v[2] = 10; // RLE truecolor
        v[12] = 2;
        v[14] = 1;
        v[16] = 24;
        v.push(0x81); // run of 2
        v.extend_from_slice(&[10, 20, 30]); // BGR -> RGB 30,20,10
        let pic = load_tga("x.tga", &v, &LoaderOpts::default()).unwrap();
        assert_eq!(&pic.buffer, &[30, 20, 10, 255, 30, 20, 10, 255]);
    }

    #[test]
    fn tga_top_origin_and_dontflip() {
        let mut v = vec![0u8; 18];
        v[2] = 2;
        v[12] = 1;
        v[14] = 2;
        v[16] = 24;
        v[17] = 0x20; // top-origin
        // stored top pixel BGR(0,0,255)=red, then bottom BGR(255,0,0)=blue
        v.extend_from_slice(&[0, 0, 255, 255, 0, 0]);
        let pic = load_tga("x.tga", &v, &LoaderOpts::default()).unwrap();
        assert_eq!(&pic.buffer[0..4], &[255, 0, 0, 255]);
        assert_eq!(&pic.buffer[4..8], &[0, 0, 255, 255]);
        let pic2 = load_tga("x.tga", &v, &LoaderOpts { dontflip_tga: true, ..Default::default() }).unwrap();
        assert_eq!(&pic2.buffer[0..4], &[0, 0, 255, 255]);
    }

    #[test]
    fn bmp_24() {
        let pic = load_bmp("x.bmp", &bmp_2x1_24(), &LoaderOpts::default()).unwrap();
        assert_eq!(&pic.buffer, &[0, 0, 255, 255, 0, 255, 0, 255]);
        assert_eq!(pic.typ, PixFormat::Rgba32);
    }

    #[test]
    fn bmp_bad_magic() {
        let mut v = bmp_2x1_24();
        v[0] = b'Z';
        assert!(load_bmp("x.bmp", &v, &LoaderOpts::default()).is_err());
    }

    #[test]
    fn pcx_8bpp_palette() {
        let mut v = vec![0u8; 128];
        v[0] = 0x0A;
        v[2] = 1;
        v[3] = 8;
        v[8] = 1; // xmax=1 -> width2
        v[10] = 0; // ymax
        v[65] = 1;
        v[66] = 2; // bytes_per_line
        v.push(1);
        v.push(2);
        v.push(0x0C);
        let mut pal = vec![0u8; 768];
        pal[3] = 255; // entry1 = red
        pal[5] = 255; // entry1 blue? entry1 offset3: R=255,G=0,B=255
        pal[6] = 0;
        pal[7] = 255; // entry2 G=255
        v.extend_from_slice(&pal);
        let pic = load_pcx("x.pcx", &v).unwrap();
        assert_eq!(&pic.buffer, &[255, 0, 255, 255, 0, 255, 0, 255]);
    }

    #[test]
    fn gif_1x1_transparent() {
        // классический 1x1 transparent GIF89a
        let gif: [u8; 43] = [
            0x47, 0x49, 0x46, 0x38, 0x39, 0x61, 0x01, 0x00, 0x01, 0x00, 0x80, 0x00, 0x00, 0xFF, 0xFF, 0xFF, 0x00, 0x00, 0x00,
            0x21, 0xF9, 0x04, 0x01, 0x00, 0x00, 0x00, 0x00, 0x2C, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0x02,
            0x02, 0x44, 0x01, 0x00, 0x3B,
        ];
        let pic = load_gif("x.gif", &gif).unwrap();
        assert_eq!(&pic.buffer, &[255, 255, 255, 0]);
        assert!(pic.flags & IMAGE_HAS_ALPHA != 0);
    }

    #[test]
    fn resample_identity_and_mipmap() {
        let src: Vec<u8> = (0..16u8).collect();
        let out = resample_texture(&src, 2, 2, 2, 2, false);
        assert_eq!(out, src);
        let mut buf = vec![0u8, 0, 0, 255, 100, 0, 0, 255, 200, 0, 0, 255, 40, 0, 0, 255];
        build_mipmap(&mut buf, 2, 2, false);
        assert_eq!(buf[0], ((0u16 + 100 + 200 + 40) / 4) as u8);
    }

    #[test]
    fn ops_bias_invert_add() {
        let a = RgbData::new_rgba(1, 1, vec![10, 20, 30, 40]);
        let a = bias_image(a, [1.0, 0.0, -1.0, 0.0]).unwrap();
        assert_eq!(a.buffer, vec![255, 20, 0, 40]);
        let a = invert_color(a).unwrap();
        assert_eq!(a.buffer, vec![0, 235, 255, 40]);
        let b = RgbData::new_rgba(1, 1, vec![250, 10, 0, 0]);
        let c = add_images(a, b).unwrap();
        assert_eq!(c.buffer, vec![250, 245, 255, 40]);
    }

    #[test]
    fn heightmap_flat_is_up_normal() {
        let pic = RgbData::new_rgba(2, 2, vec![128; 16]);
        let pic = height_map(pic, 1.0).unwrap();
        assert_eq!(&pic.buffer[0..4], &[128, 128, 255, 255]);
    }

    #[test]
    fn round_dims() {
        let mut w = 100u16;
        let mut h = 50u16;
        let caps = GlCaps { arb_texture_npot_ext: false, ..Default::default() };
        round_image_dimensions(&mut w, &mut h, 0, &caps, false);
        assert_eq!((w, h), (128, 64));
        let mut caps2 = GlCaps { round_down: true, ..Default::default() };
        let mut w2 = 100u16;
        let mut h2 = 50u16;
        round_image_dimensions(&mut w2, &mut h2, 0, &caps2, true);
        assert_eq!((w2, h2), (64, 32));
    }

    #[test]
    fn texture_format_luminance_merge() {
        let caps = GlCaps { luminance_textures: true, ..Default::default() };
        let mut flags = 0u32;
        let mut samples = 4;
        let f = texture_format(&mut flags, &mut samples, &caps);
        assert_eq!(f, GL_LUMINANCE8_ALPHA8);
        assert_eq!(samples, 2);
    }

    #[test]
    fn cache_load_find_free_reuse() {
        let caps = GlCaps::default();
        let mut gl = MockGl::default();
        let mut cache = TextureCache::new();
        let idx = cache.load_texture(
            "a.tga",
            Some(&tga_2x1_24()),
            0,
            None,
            &LoaderOpts::default(),
            &caps,
            &mut gl,
            &JpegDecoder,
        );
        assert_eq!(idx, 1);
        assert_eq!(cache.find_texture("A.TGA"), 1); // case-insensitive + touch
        assert!(!gl.uploads.borrow().is_empty());
        assert!(cache.free_image_by_name("a.tga", &mut gl));
        assert_eq!(cache.find_texture("a.tga"), 0);
        let idx2 = cache.load_texture(
            "b.tga",
            Some(&tga_2x1_24()),
            0,
            None,
            &LoaderOpts::default(),
            &caps,
            &mut gl,
            &JpegDecoder,
        );
        assert_eq!(idx2, 1); // слот переиспользован
    }

    #[test]
    fn create_texture_and_builtin_default() {
        let caps = GlCaps::default();
        let mut gl = MockGl::default();
        let mut cache = TextureCache::new();
        let idx = cache.create_texture("dyn", 2, 2, &[255u8; 16], TF_HAS_ALPHA, &caps, &mut gl);
        assert_eq!(idx, 1);
        assert_eq!(cache.get(idx).unwrap().tex_type, TEX_CUSTOM);
        let (pic, flags) = init_default_texture();
        assert_eq!(flags, 0);
        assert_eq!(&pic.buffer[0..4], &[0, 0, 0, 255]); // (0,0): (y<8)^(x<8)=false -> 0xFF000000 как в C
        assert_eq!(&pic.buffer[32..36], &[255, 0, 255, 255]); // (8,0): true -> 0xFFFF00FF LE
        let (wpic, _) = init_white_texture();
        assert_eq!(wpic.buffer, vec![255, 255, 255]);
        assert_eq!(wpic.typ, PixFormat::Rgb24);
    }

    #[test]
    fn script_add_program() {
        let mut loader = |name: &str, _buf: Option<&[u8]>| -> Option<RgbData> {
            match name {
                "a" => Some(rgba_pic(1, 1, vec![10, 0, 0, 255], IMAGE_HAS_COLOR)),
                "b" => Some(rgba_pic(1, 1, vec![20, 0, 0, 255], IMAGE_HAS_COLOR)),
                _ => None,
            }
        };
        let mut samples = 0;
        let mut flags = 0u32;
        let pic = load_image_program_str("add", "(a,b)", None, &mut loader, &mut samples, &mut flags).unwrap();
        assert_eq!(pic.buffer, vec![30, 0, 0, 255]);
        assert_eq!(samples, 3);
    }

    #[test]
    fn tga_roundtrip_via_save() {
        let pic = load_tga("x.tga", &tga_2x1_24(), &LoaderOpts::default()).unwrap();
        let saved = save_tga(&pic).unwrap();
        // save пишет RGBA->BGRA перевёрнуто; load (bottom-up) возвращает порядок строк,
        // для 1 строки пиксели те же RGBA
        let pic2 = load_tga("y.tga", &saved, &LoaderOpts::default()).unwrap();
        assert_eq!(pic2.buffer, pic.buffer);
    }

    #[test]
    fn dispatch_jpeg_goes_to_decoder() {
        // REALIZATION: JpegDecoder без libjpeg — Err(UnsupportedFormat),
        // а не паника; путь выбора декодера тот же, контракт — Result.
        let r = load_image_dispatch("x.jpg", &[0xFF, 0xD8, 0xFF], &LoaderOpts::default(), &JpegDecoder);
        assert!(matches!(r, Err(ImageError::UnsupportedFormat(_))));
        let r2 = TodoDecoder("dds").decode("x.dds", &[0]);
        assert!(matches!(r2, Err(ImageError::UnsupportedFormat(_))));
    }

    #[test]
    fn null_and_recording_backends_upload_real_cache_logic() {
        let caps = GlCaps::default();
        // Null: upload/cache-логика работает полностью без GL.
        let mut cache = TextureCache::new();
        let mut null = NullGlBackend;
        let idx = cache.load_texture("a.tga", Some(&tga_2x1_24()), 0, None, &LoaderOpts::default(), &caps, &mut null, &JpegDecoder);
        assert_eq!(idx, 1);
        assert!(cache.free_image_by_name("a.tga", &mut null));
        // Recording: уровни базы и программных мипов идут 0,1,... (не вечный 0).
        let mut cache = TextureCache::new();
        let mut rec = RecordingGlBackend::default();
        let idx = cache.load_texture("a.tga", Some(&tga_2x1_24()), 0, None, &LoaderOpts::default(), &caps, &mut rec, &JpegDecoder);
        assert_eq!(idx, 1);
        let levels: Vec<i32> = rec.uploads.iter().map(|u| u.level).collect();
        assert_eq!(levels.first(), Some(&0));
        assert!(levels.windows(2).all(|w| w[1] == w[0] + 1), "levels: {levels:?}");
        assert!(rec.binds.iter().any(|&(_, id)| id == idx as u32));
        // RealGl компилируется/линкуется с libGL без вызова (нет контекста в тесте).
        let _ = RealGl::new();
    }

    #[test]
    fn remap_recolors_suit_and_plate_palette_ranges_only() {
        let mut pal = vec![0u8; 768];
        pal[0..3].copy_from_slice(&[255, 0, 0]); // вне диапазонов — не тронут
        pal[192 * 3..192 * 3 + 3].copy_from_slice(&[255, 0, 0]); // suit: hue 85*360/255=120 -> зелёный
        pal[160 * 3..160 * 3 + 3].copy_from_slice(&[255, 0, 0]); // plate: hue 0 -> красный как был
        let mut pic = RgbData { width: 1, height: 1, typ: PixFormat::Indexed24, palette: Some(pal), buffer: vec![192], ..Default::default() };
        assert!(image_remap(&mut pic, 85, 0));
        let p = pic.palette.unwrap();
        assert_eq!(&p[0..3], &[255, 0, 0]);
        assert_eq!(&p[192 * 3..192 * 3 + 3], &[0, 255, 0]);
        assert_eq!(&p[160 * 3..160 * 3 + 3], &[255, 0, 0]);
        // Не-indexed / без палитры — false, не паника.
        let mut rgba = RgbData::new_rgba(1, 1, vec![0; 4]);
        assert!(!image_remap(&mut rgba, 1, 2));
        let mut nopal = RgbData { typ: PixFormat::Indexed24, ..Default::default() };
        assert!(!image_remap(&mut nopal, 1, 2));
    }

    #[test]
    fn apply_filter_find_edges_and_grayscale() {
        // Равномерная картинка: find-edges ядро (сумма весов 0) + REPLACE -> нули, альфа цела.
        let mut pic = RgbData::new_rgba(2, 2, vec![100, 100, 100, 77].repeat(4));
        pic.flags = IMAGE_HAS_COLOR;
        let f = ImgFilter { filter: 2, factor: 1.0, bias: 0.0, flags: 0, blend_func: GL_REPLACE };
        assert!(image_apply_filter(&mut pic, &f));
        assert_eq!(pic.buffer, vec![0, 0, 0, 77].repeat(4));
        // Grayscale + REPLACE на равномерной: kernel0 сумма=9 -> vout клампится к 255... берём factor=1/9.
        let mut pic = RgbData::new_rgba(1, 1, vec![90, 180, 30, 9]);
        let f = ImgFilter { filter: 0, factor: 1.0 / 9.0, bias: 0.0, flags: FILTER_GRAYSCALE, blend_func: GL_REPLACE };
        assert!(image_apply_filter(&mut pic, &f));
        // avg = (90*30 + 180*59 + 30*11)/100 = 136.5; в C-шкале grayscale /255 *255 = avg -> 136 (trunc)
        assert_eq!(pic.buffer, vec![136, 136, 136, 9]);
        // Индекс фильтра вне таблицы — false без мутации.
        let mut pic = RgbData::new_rgba(1, 1, vec![1, 2, 3, 4]);
        assert!(!image_apply_filter(&mut pic, &ImgFilter { filter: 99, ..Default::default() }));
        assert_eq!(pic.buffer, vec![1, 2, 3, 4]);
    }

    #[test]
    fn gamma_tables_sanity() {
        let (g, t) = build_gamma_tables(2.2, 1.0);
        assert_eq!(g[0], 0);
        assert!(g[255] <= 255);
        assert_eq!(t[0], 0);
        let mut pic = RgbData::new_rgba(1, 1, vec![128, 128, 128, 200]);
        light_gamma(&mut pic, 2.2);
        assert_eq!(pic.buffer[3], 200); // альфа не тронута
    }
}
