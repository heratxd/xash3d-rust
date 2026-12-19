//! Порт `engine/common/avikit.c` (AVIkit, Xash3D) — standalone, zero deps.
//!
//! Оригинал — НЕ RIFF-парсер: на Windows (`USE_VFW`) разбор AVI и декодирование
//! кадров/аудио делегируются `avifil32.dll` / `msvfw32.dll` / `msacm32.dll`
//! (Video for Windows); на прочих платформах все функции возвращают
//! `false`/`NULL`/`0`. Чистый RIFF-разбор здесь реализован заново (формат —
//! стандартный AVI из `loader/wine/avifmt.h` этого же дерева), а производная
//! логика `movie_state_t` перенесена дословно: fps из `dwRate/dwScale`, размер
//! из `rcFrame`, длина аудио по формуле C, обнуление хвоста за концом в
//! `AVI_GetAudioChunk`, `AVI_SeekPosition` с отказом при откате < 500000 и
//! breaker=30, логика `AVI_ACMConvertAudio` (PCM 16 бит с фолбэком на 8,
//! MP3 `nBlockSize`, двойная конвертация первого блока «BLACK MAGIC»).
//!
//! Реальное декодирование видео (DrawDib) и сжатого аудио (ACM) — за трейтами
//! [`VideoFrameDecoder`] / [`AudioCodecConverter`]: у обоих методов есть
//! нейтральные дефолты `Err(AviError::CodecUnsupported)` (и `false` у
//! `open_dest`), поэтому кодек-адаптера нет — вызывающий просто получает
//! ошибку/`None`/пустой блок, а не панику. Разбор/запись AVI ([`parse_avi`] /
//! [`write_avi`]) — собственная реальная логика этого крейта.

/// Четырёхсимвольный код как байты в файловом порядке.
pub type FourCc = [u8; 4];
pub const FOURCC_RIFF: FourCc = *b"RIFF";
pub const FOURCC_LIST: FourCc = *b"LIST";
pub const FORMTYPE_AVI: FourCc = *b"AVI ";
pub const LISTTYPE_HDRL: FourCc = *b"hdrl";
pub const LISTTYPE_STRL: FourCc = *b"strl";
pub const LISTTYPE_MOVI: FourCc = *b"movi";
pub const LISTTYPE_REC: FourCc = *b"rec ";
pub const CKID_AVIMAINHDR: FourCc = *b"avih";
pub const CKID_STREAMHEADER: FourCc = *b"strh";
pub const CKID_STREAMFORMAT: FourCc = *b"strf";
pub const CKID_STREAMHANDLERDATA: FourCc = *b"strd";
pub const CKID_STREAMNAME: FourCc = *b"strn";
pub const CKID_AVINEWINDEX: FourCc = *b"idx1";
pub const CKID_AVIPADDING: FourCc = *b"JUNK";
pub const STREAMTYPE_VIDEO: FourCc = *b"vids";
pub const STREAMTYPE_AUDIO: FourCc = *b"auds";
pub const STREAMTYPE_MIDI: FourCc = *b"mids";
pub const STREAMTYPE_TEXT: FourCc = *b"txts";
pub const CKKIND_DIBBITS: [u8; 2] = *b"db";
pub const CKKIND_DIBCOMPRESSED: [u8; 2] = *b"dc";
pub const CKKIND_PALCHANGE: [u8; 2] = *b"pc";
pub const CKKIND_WAVEBYTES: [u8; 2] = *b"wb";

pub const AVIF_HASINDEX: u32 = 0x0000_0010;
pub const AVIF_MUSTUSEINDEX: u32 = 0x0000_0020;
pub const AVIF_ISINTERLEAVED: u32 = 0x0000_0100;
pub const AVIF_TRUSTCKTYPE: u32 = 0x0000_0800;
pub const AVIF_WASCAPTUREFILE: u32 = 0x0001_0000;
pub const AVIF_COPYRIGHTED: u32 = 0x0002_0000;
pub const AVI_HEADERSIZE: usize = 2048;
pub const AVISF_DISABLED: u32 = 0x0000_0001;
pub const AVISF_VIDEO_PALCHANGES: u32 = 0x0001_0000;
pub const AVIIF_LIST: u32 = 0x0000_0001;
pub const AVIIF_KEYFRAME: u32 = 0x0000_0010;
pub const AVIIF_NOTIME: u32 = 0x0000_0100;
pub const AVIIF_COMPUSE: u32 = 0x0FFF_0000;

pub const WAVE_FORMAT_PCM: u16 = 1;
pub const WAVE_FORMAT_WMA1: u16 = 0x0160;
pub const WAVE_FORMAT_WMA2: u16 = 0x0161;
pub const WAVE_FORMAT_MP3: u16 = 0x0055;
pub const BI_RGB: u32 = 0;
pub const ACM_STREAMSIZEF_SOURCE: u32 = 0;
pub const ACM_STREAMCONVERTF_BLOCKALIGN: u32 = 0x0000_0004;
pub const ACM_STREAMCONVERTF_START: u32 = 0x0000_0010;
pub const ACM_STREAMCONVERTF_END: u32 = 0x0000_0020;

/// Коды AVIFileOpen: MAKE_AVIERR(e) = 0x8004_0000 | (0x4000 + e).
pub const AVIERR_OK: u32 = 0;
pub const AVIERR_UNSUPPORTED: u32 = 0x8004_4065;
pub const AVIERR_BADFORMAT: u32 = 0x8004_4066;
pub const AVIERR_MEMORY: u32 = 0x8004_4067;
pub const AVIERR_INTERNAL: u32 = 0x8004_4068;
pub const AVIERR_BADFLAGS: u32 = 0x8004_4069;
pub const AVIERR_BADPARAM: u32 = 0x8004_406A;
pub const AVIERR_BADSIZE: u32 = 0x8004_406B;
pub const AVIERR_BADHANDLE: u32 = 0x8004_406C;
pub const AVIERR_FILEREAD: u32 = 0x8004_406D;
pub const AVIERR_FILEWRITE: u32 = 0x8004_406E;
pub const AVIERR_FILEOPEN: u32 = 0x8004_406F;
pub const AVIERR_COMPRESSOR: u32 = 0x8004_4070;
pub const AVIERR_NOCOMPRESSOR: u32 = 0x8004_4071;
pub const AVIERR_READONLY: u32 = 0x8004_4072;
pub const AVIERR_NODATA: u32 = 0x8004_4073;
pub const AVIERR_BUFFERTOOSMALL: u32 = 0x8004_4074;
pub const AVIERR_CANTCOMPRESS: u32 = 0x8004_4075;
pub const AVIERR_USERABORT: u32 = 0x8004_40C6;
pub const AVIERR_ERROR: u32 = 0x8004_40C7;

/// Текст сообщения из switch(hr) в AVI_OpenVideo (точные строки C).
pub fn avi_open_error_message(hr: u32) -> &'static str {
    match hr {
        AVIERR_BADFORMAT => "corrupt file or unknown format.\n",
        AVIERR_MEMORY => "insufficient memory to open file.\n",
        AVIERR_FILEREAD => "disk error reading file.\n",
        AVIERR_FILEOPEN => "disk error opening file.\n",
        _ => "no handler found (or file not found).\n",
    }
}

fn rd_u16(d: &[u8], off: usize) -> u16 { u16::from_le_bytes([d[off], d[off + 1]]) }
fn rd_i16(d: &[u8], off: usize) -> i16 { i16::from_le_bytes([d[off], d[off + 1]]) }
fn rd_u32(d: &[u8], off: usize) -> u32 { u32::from_le_bytes([d[off], d[off + 1], d[off + 2], d[off + 3]]) }
fn rd_i32(d: &[u8], off: usize) -> i32 { i32::from_le_bytes([d[off], d[off + 1], d[off + 2], d[off + 3]]) }
fn wr_u16(o: &mut [u8], off: usize, v: u16) { o[off..off + 2].copy_from_slice(&v.to_le_bytes()); }
fn wr_i16(o: &mut [u8], off: usize, v: i16) { o[off..off + 2].copy_from_slice(&v.to_le_bytes()); }
fn wr_u32(o: &mut [u8], off: usize, v: u32) { o[off..off + 4].copy_from_slice(&v.to_le_bytes()); }
fn wr_i32(o: &mut [u8], off: usize, v: i32) { o[off..off + 4].copy_from_slice(&v.to_le_bytes()); }

/// mmioFOURCC: (long)ch0 | ch1<<8 | ch2<<16 | ch3<<24 (LE-u32 из файловых байтов).
pub fn fourcc_to_u32(f: FourCc) -> u32 { u32::from_le_bytes(f) }
pub fn fourcc_from_u32(v: u32) -> FourCc { v.to_le_bytes() }
fn hex_val(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'A'..=b'F' => Some(c - b'A' + 10),
        b'a'..=b'f' => Some(c - b'a' + 10),
        _ => None,
    }
}
fn to_hex(n: u8) -> u8 { if n > 9 { n - 10 + b'A' } else { n + b'0' } }

/// StreamFromFOURCC (avifmt.h): номер потока из первых двух hex-символов ckid.
pub fn stream_from_fourcc(fcc: FourCc) -> Option<u8> {
    Some((hex_val(fcc[0])? << 4) | hex_val(fcc[1])?)
}
/// TWOCCFromFOURCC: последние два байта ckid.
pub fn twocc_from_fourcc(fcc: FourCc) -> [u8; 2] { [fcc[2], fcc[3]] }
/// MAKEAVICKID(tcc, stream): [hexhi, hexlo, tcc0, tcc1], hex — верхний регистр.
pub fn make_avickid(tcc: [u8; 2], stream: u8) -> FourCc {
    [to_hex((stream >> 4) & 0x0f), to_hex(stream & 0x0f), tcc[0], tcc[1]]
}
/// RECT из windef.h (long x4) — dedup с общими типами дерева.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect { pub left: i32, pub top: i32, pub right: i32, pub bottom: i32 }

/// MainAVIHeader (avifmt.h), 56 байт, все поля u32 LE по порядку C.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MainAviHeader {
    pub micro_sec_per_frame: u32,
    pub max_bytes_per_sec: u32,
    pub padding_granularity: u32,
    pub flags: u32,
    pub total_frames: u32,
    pub initial_frames: u32,
    pub streams: u32,
    pub suggested_buffer_size: u32,
    pub width: u32,
    pub height: u32,
    pub reserved: [u32; 4],
}
impl MainAviHeader {
    pub const SIZE: usize = 56;
    pub fn parse(d: &[u8]) -> Option<Self> {
        if d.len() < Self::SIZE { return None; }
        let mut reserved = [0u32; 4];
        for (i, r) in reserved.iter_mut().enumerate() { *r = rd_u32(d, 40 + i * 4); }
        Some(Self {
            micro_sec_per_frame: rd_u32(d, 0), max_bytes_per_sec: rd_u32(d, 4),
            padding_granularity: rd_u32(d, 8), flags: rd_u32(d, 12),
            total_frames: rd_u32(d, 16), initial_frames: rd_u32(d, 20),
            streams: rd_u32(d, 24), suggested_buffer_size: rd_u32(d, 28),
            width: rd_u32(d, 32), height: rd_u32(d, 36), reserved,
        })
    }
    pub fn to_bytes(&self) -> [u8; 56] {
        let mut o = [0u8; 56];
        let v = [self.micro_sec_per_frame, self.max_bytes_per_sec, self.padding_granularity,
                 self.flags, self.total_frames, self.initial_frames, self.streams,
                 self.suggested_buffer_size, self.width, self.height];
        for (i, x) in v.iter().enumerate() { wr_u32(&mut o, i * 4, *x); }
        for (i, x) in self.reserved.iter().enumerate() { wr_u32(&mut o, 40 + i * 4, *x); }
        o
    }
}

/// AVIStreamHeader (avifmt.h), 64 байта. Порядок полей strh в файле.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AviStreamHeader {
    pub fcc_type: FourCc,
    pub fcc_handler: FourCc,
    pub flags: u32,
    pub priority: u16,
    pub language: u16,
    pub initial_frames: u32,
    pub scale: u32,
    pub rate: u32,
    pub start: u32,
    pub length: u32,
    pub suggested_buffer_size: u32,
    pub quality: u32,
    pub sample_size: u32,
    pub rc_frame: Rect,
}
impl AviStreamHeader {
    pub const SIZE: usize = 64;
    pub fn parse(d: &[u8]) -> Option<Self> {
        if d.len() < Self::SIZE { return None; }
        let mut t = [0u8; 4]; t.copy_from_slice(&d[0..4]);
        let mut h = [0u8; 4]; h.copy_from_slice(&d[4..8]);
        Some(Self {
            fcc_type: t, fcc_handler: h, flags: rd_u32(d, 8),
            priority: rd_u16(d, 12), language: rd_u16(d, 14),
            initial_frames: rd_u32(d, 16), scale: rd_u32(d, 20), rate: rd_u32(d, 24),
            start: rd_u32(d, 28), length: rd_u32(d, 32),
            suggested_buffer_size: rd_u32(d, 36), quality: rd_u32(d, 40),
            sample_size: rd_u32(d, 44),
            rc_frame: Rect { left: rd_i32(d, 48), top: rd_i32(d, 52), right: rd_i32(d, 56), bottom: rd_i32(d, 60) },
        })
    }
    pub fn to_bytes(&self) -> [u8; 64] {
        let mut o = [0u8; 64];
        o[0..4].copy_from_slice(&self.fcc_type);
        o[4..8].copy_from_slice(&self.fcc_handler);
        wr_u32(&mut o, 8, self.flags);
        wr_u16(&mut o, 12, self.priority); wr_u16(&mut o, 14, self.language);
        wr_u32(&mut o, 16, self.initial_frames); wr_u32(&mut o, 20, self.scale);
        wr_u32(&mut o, 24, self.rate); wr_u32(&mut o, 28, self.start);
        wr_u32(&mut o, 32, self.length); wr_u32(&mut o, 36, self.suggested_buffer_size);
        wr_u32(&mut o, 40, self.quality); wr_u32(&mut o, 44, self.sample_size);
        wr_i32(&mut o, 48, self.rc_frame.left); wr_i32(&mut o, 52, self.rc_frame.top);
        wr_i32(&mut o, 56, self.rc_frame.right); wr_i32(&mut o, 60, self.rc_frame.bottom);
        o
    }
}

/// BITMAPINFOHEADER (vfw.h, packed), 40 байт. dedup: общий тип дерева.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BitmapInfoHeader {
    pub size: i32,
    pub width: i32,
    pub height: i32,
    pub planes: i16,
    pub bit_count: i16,
    pub compression: FourCc,
    pub size_image: i32,
    pub x_pels_per_meter: i32,
    pub y_pels_per_meter: i32,
    pub clr_used: i32,
    pub clr_important: i32,
}
impl BitmapInfoHeader {
    pub const SIZE: usize = 40;
    pub fn parse(d: &[u8]) -> Option<Self> {
        if d.len() < Self::SIZE { return None; }
        let mut c = [0u8; 4]; c.copy_from_slice(&d[16..20]);
        Some(Self {
            size: rd_i32(d, 0), width: rd_i32(d, 4), height: rd_i32(d, 8),
            planes: rd_i16(d, 12), bit_count: rd_i16(d, 14), compression: c,
            size_image: rd_i32(d, 20), x_pels_per_meter: rd_i32(d, 24),
            y_pels_per_meter: rd_i32(d, 28), clr_used: rd_i32(d, 32),
            clr_important: rd_i32(d, 36),
        })
    }
    pub fn to_bytes(&self) -> [u8; 40] {
        let mut o = [0u8; 40];
        wr_i32(&mut o, 0, self.size); wr_i32(&mut o, 4, self.width); wr_i32(&mut o, 8, self.height);
        wr_i16(&mut o, 12, self.planes); wr_i16(&mut o, 14, self.bit_count);
        o[16..20].copy_from_slice(&self.compression);
        wr_i32(&mut o, 20, self.size_image); wr_i32(&mut o, 24, self.x_pels_per_meter);
        wr_i32(&mut o, 28, self.y_pels_per_meter); wr_i32(&mut o, 32, self.clr_used);
        wr_i32(&mut o, 36, self.clr_important);
        o
    }
    /// Смещение битов внутри кадра из AVIStreamGetFrame (AVI_GetVideoFrame):
    /// `frame_info + biSize + biClrUsed * sizeof(RGBQUAD)` (RGBQUAD = 4 байта).
    pub fn bits_offset(&self) -> Option<usize> {
        if self.size < 0 || self.clr_used < 0 { return None; }
        Some(self.size as usize + self.clr_used as usize * 4)
    }
}

/// WAVEFORMATEX (mmreg.h, packed), 18 байт; старый WAVEFORMAT — первые 16.
/// dedup: общий тип дерева.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WaveFormatEx {
    pub format_tag: u16,
    pub channels: u16,
    pub samples_per_sec: u32,
    pub avg_bytes_per_sec: u32,
    pub block_align: u16,
    pub bits_per_sample: u16,
    pub cb_size: u16,
}
impl WaveFormatEx {
    pub const SIZE_EX: usize = 18;
    pub const SIZE_OLD: usize = 16;
    /// Принимает >= 16 байт (cb_size отсутствует в старом WAVEFORMAT -> 0).
    pub fn parse(d: &[u8]) -> Option<Self> {
        if d.len() < Self::SIZE_OLD { return None; }
        Some(Self {
            format_tag: rd_u16(d, 0), channels: rd_u16(d, 2),
            samples_per_sec: rd_u32(d, 4), avg_bytes_per_sec: rd_u32(d, 8),
            block_align: rd_u16(d, 12), bits_per_sample: rd_u16(d, 14),
            cb_size: if d.len() >= Self::SIZE_EX { rd_u16(d, 16) } else { 0 },
        })
    }
    pub fn to_bytes(&self) -> [u8; 18] {
        let mut o = [0u8; 18];
        wr_u16(&mut o, 0, self.format_tag); wr_u16(&mut o, 2, self.channels);
        wr_u32(&mut o, 4, self.samples_per_sec); wr_u32(&mut o, 8, self.avg_bytes_per_sec);
        wr_u16(&mut o, 12, self.block_align); wr_u16(&mut o, 14, self.bits_per_sample);
        wr_u16(&mut o, 16, self.cb_size);
        o
    }
    /// MPEGLAYER3WAVEFORMAT.nBlockSize: WORD по смещению 24 (18 + wID(2) + fdwFlags(4)).
    pub fn mp3_block_size(raw: &[u8]) -> Option<u16> {
        if raw.len() < 26 { return None; }
        Some(rd_u16(raw, 24))
    }
}

/// Локальная копия нужных полей wavdata_t (common.h) — dedup с types.rs/sound.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WavDataLite {
    pub rate: u16,
    pub width: u8,
    pub channels: u8,
    /// HACKHACK из AVI_GetAudioInfo: loopStart используется как streampos.
    pub loop_start: i32,
    pub size: usize,
}

/// AVIINDEXENTRY (avifmt.h), 16 байт: ckid, dwFlags, dwChunkOffset, dwChunkLength.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AviIndexEntry {
    pub ckid: FourCc,
    pub flags: u32,
    pub chunk_offset: u32,
    pub chunk_length: u32,
}
impl AviIndexEntry {
    pub const SIZE: usize = 16;
    pub fn parse(d: &[u8]) -> Option<Self> {
        if d.len() < Self::SIZE { return None; }
        let mut id = [0u8; 4]; id.copy_from_slice(&d[0..4]);
        Some(Self { ckid: id, flags: rd_u32(d, 4), chunk_offset: rd_u32(d, 8), chunk_length: rd_u32(d, 12) })
    }
    pub fn to_bytes(&self) -> [u8; 16] {
        let mut o = [0u8; 16];
        o[0..4].copy_from_slice(&self.ckid);
        wr_u32(&mut o, 4, self.flags); wr_u32(&mut o, 8, self.chunk_offset); wr_u32(&mut o, 12, self.chunk_length);
        o
    }
}
/// Ошибки разбора/открытия. Тексты в `message()` — строки MsgDev из avikit.c.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AviError {
    BadMagic,
    BadFormType(FourCc),
    Truncated { offset: usize },
    BadChunkSize { offset: usize, size: u32 },
    BadFormat,
    NoVideoStream,
    VideoFrameOpenFailed,
    AudioHeaderTooSmall,
    UnsupportedAudioCodec(u16),
    FileOpen,
    FileRead,
    PackedFile,
    NotInitialized,
    /// Нейтральный дефолт кодек-хуков без зарегистрированного адаптера
    /// (видео-DrawDib / аудио-ACM): ошибка вместо паники.
    CodecUnsupported,
}
impl AviError {
    pub fn message(&self) -> &'static str {
        match *self {
            Self::BadMagic | Self::BadFormType(_) | Self::Truncated { .. } | Self::BadChunkSize { .. } | Self::BadFormat => {
                "corrupt file or unknown format.\n"
            }
            Self::NoVideoStream => "couldn't find a valid video stream.\n",
            Self::VideoFrameOpenFailed => "error attempting to read video frames.\n",
            Self::AudioHeaderTooSmall => "ACM failed to open conversion stream.\n",
            Self::UnsupportedAudioCodec(_) => "ACM does not support this audio codec.\n",
            Self::FileOpen => "disk error opening file.\n",
            Self::FileRead => "disk error reading file.\n",
            Self::PackedFile => "Couldn't load from packfile. Please extract it\n",
            Self::NotInitialized => "movie support is disabled\n",
            Self::CodecUnsupported => "codec not available (no VFW/ACM decoder registered).\n",
        }
    }
    /// hr из AVIFileOpen -> ошибка (switch в AVI_OpenVideo).
    pub fn from_hresult(hr: u32) -> Self {
        match hr {
            AVIERR_BADFORMAT => Self::BadFormat,
            AVIERR_MEMORY => Self::BadFormat,
            AVIERR_FILEREAD => Self::FileRead,
            AVIERR_FILEOPEN => Self::FileOpen,
            _ => Self::FileOpen,
        }
    }
}
impl std::fmt::Display for AviError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "{}", self.message()) }
}
impl std::error::Error for AviError {}

/// Один поток из LIST strl: strh + сырой strf (+ strn если был).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AviStream {
    pub header: AviStreamHeader,
    pub format_raw: Vec<u8>,
    pub name: Option<String>,
}

/// Чанк данных из LIST movi (включая развёрнутые LIST rec).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AviDataChunk<'a> {
    pub id: FourCc,
    pub stream_index: Option<u8>,
    pub two_cc: [u8; 2],
    pub data: &'a [u8],
    pub offset: usize, // смещение заголовка чанка в файле
}

/// Разобранный AVI (заимствует входной срез).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AviFile<'a> {
    pub riff_size: u32,
    pub main_header: Option<MainAviHeader>,
    pub streams: Vec<AviStream>,
    pub data_chunks: Vec<AviDataChunk<'a>>,
    pub index: Vec<AviIndexEntry>,
}

// Внутренний обход чанков одного уровня: (id, data, offset заголовка).
struct RawChunk<'a> { id: FourCc, data: &'a [u8], offset: usize }
fn walk_level<'a>(data: &'a [u8], base: usize, limit_end: usize) -> Result<Vec<RawChunk<'a>>, AviError> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    while pos + 8 <= data.len() {
        let mut id = [0u8; 4]; id.copy_from_slice(&data[pos..pos + 4]);
        let size = rd_u32(data, pos + 4) as usize;
        let start = pos + 8;
        let end = match start.checked_add(size) {
            Some(e) if e <= limit_end => e,
            _ => return Err(AviError::Truncated { offset: base + pos }),
        };
        out.push(RawChunk { id, data: &data[start..end], offset: base + pos });
        pos = end + (size & 1); // RIFF: паддинг до чётной границы, в size не входит
    }
    Ok(out)
}

fn collect_movi<'a>(data: &'a [u8], base: usize, out: &mut Vec<AviDataChunk<'a>>) -> Result<(), AviError> {
    for ch in walk_level(data, base, data.len())? {
        if ch.id == FOURCC_LIST {
            if ch.data.len() < 4 { return Err(AviError::BadFormat); }
            let lt: FourCc = [ch.data[0], ch.data[1], ch.data[2], ch.data[3]];
            if lt == LISTTYPE_REC {
                collect_movi(&ch.data[4..], ch.offset + 8 + 4, out)?;
                continue;
            }
        }
        let mut id = [0u8; 4]; id.copy_from_slice(&ch.id);
        out.push(AviDataChunk {
            id, stream_index: stream_from_fourcc(id), two_cc: twocc_from_fourcc(id),
            data: ch.data, offset: ch.offset,
        });
    }
    Ok(())
}

/// Разбор RIFF/AVI: RIFF('AVI ', LIST hdrl(avih, LIST strl(strh, strf[, strn])...),
/// LIST movi(чанки | LIST rec(...)), [idx1]). Неизвестные чанки пропускаются.
pub fn parse_avi(data: &[u8]) -> Result<AviFile<'_>, AviError> {
    if data.len() < 12 { return Err(AviError::Truncated { offset: 0 }); }
    if data[0..4] != FOURCC_RIFF[..] { return Err(AviError::BadMagic); }
    let riff_size = rd_u32(data, 4);
    let mut form = [0u8; 4]; form.copy_from_slice(&data[8..12]);
    if form != FORMTYPE_AVI { return Err(AviError::BadFormType(form)); }
    // RIFF size включает formtype; завышенный размер не ошибка — ограничиваемся файлом.
    let total = (riff_size as usize).saturating_add(8).min(data.len());
    if total < 12 { return Err(AviError::BadFormat); }
    let mut file = AviFile { riff_size, main_header: None, streams: Vec::new(), data_chunks: Vec::new(), index: Vec::new() };
    let limit = total - 12; // длина тела после 'AVI '
    let top = walk_level(&data[12..12 + limit], 12, limit)?;
    for ch in &top {
        if ch.id == CKID_AVINEWINDEX {
            for ent in ch.data.chunks_exact(16) {
                if let Some(e) = AviIndexEntry::parse(ent) { file.index.push(e); }
            }
            continue;
        }
        if ch.id != FOURCC_LIST || ch.data.len() < 4 { continue; }
        let lt: FourCc = [ch.data[0], ch.data[1], ch.data[2], ch.data[3]];
        let body = &ch.data[4..];
        let body_base = ch.offset + 8 + 4;
        if lt == LISTTYPE_HDRL {
            for sub in walk_level(body, body_base, body.len())? {
                if sub.id == CKID_AVIMAINHDR {
                    file.main_header = Some(MainAviHeader::parse(sub.data).ok_or(AviError::BadFormat)?);
                } else if sub.id == FOURCC_LIST && sub.data.len() >= 4 && sub.data[0..4] == LISTTYPE_STRL[..] {
                    let mut header: Option<AviStreamHeader> = None;
                    let mut format_raw: Vec<u8> = Vec::new();
                    let mut name: Option<String> = None;
                    for s in walk_level(&sub.data[4..], sub.offset + 12, sub.data.len() - 4)? {
                        match s.id {
                            CKID_STREAMHEADER => {
                                header = Some(AviStreamHeader::parse(s.data).ok_or(AviError::BadFormat)?);
                            }
                            CKID_STREAMFORMAT => format_raw = s.data.to_vec(),
                            CKID_STREAMNAME => {
                                let end = s.data.iter().position(|&b| b == 0).unwrap_or(s.data.len());
                                name = Some(String::from_utf8_lossy(&s.data[..end]).into_owned());
                            }
                            _ => {}
                        }
                    }
                    if let Some(header) = header {
                        file.streams.push(AviStream { header, format_raw, name });
                    }
                }
            }
        } else if lt == LISTTYPE_MOVI {
            collect_movi(body, body_base, &mut file.data_chunks)?;
        }
    }
    Ok(file)
}
/// Запись одного чанка: id + u32 LE size + data + паддинг-байт при нечётном size.
pub fn write_chunk(out: &mut Vec<u8>, id: FourCc, data: &[u8]) {
    out.extend_from_slice(&id);
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(data);
    if data.len() & 1 == 1 { out.push(0); }
}

/// Запись LIST: `LIST`, size = 4 + body.len(), formtype, body (без паддинга LIST как такового).
pub fn write_list(out: &mut Vec<u8>, list_type: FourCc, body: &[u8]) {
    out.extend_from_slice(&FOURCC_LIST);
    out.extend_from_slice(&((body.len() + 4) as u32).to_le_bytes());
    out.extend_from_slice(&list_type);
    out.extend_from_slice(body);
    if (body.len() + 4) & 1 == 1 { out.push(0); }
}

/// Сериализация одного AviIndexEntry как чанка idx1 (порядок полей из avifmt.h).
pub fn avi_index_chunk(entries: &[AviIndexEntry]) -> Vec<u8> {
    let mut body = Vec::with_capacity(entries.len() * 16);
    for e in entries { body.extend_from_slice(&e.to_bytes()); }
    let mut out = Vec::new();
    write_chunk(&mut out, CKID_AVINEWINDEX, &body);
    out
}

/// Поток для записи: заголовок strh + сырой strf.
#[derive(Clone, Debug)]
pub struct AviStreamWrite {
    pub header: AviStreamHeader,
    pub format: Vec<u8>,
}

/// Сборка целого AVI-файла. Порядок: RIFF('AVI ', hdrl(avih, strl*), movi(чанки),
/// [idx1 из `index`, если задан]). riff_size пересчитывается по факту;
/// офсеты индекса — как передал вызывающий (конвенций две, см. NEEDS).
pub fn write_avi(main: &MainAviHeader, streams: &[AviStreamWrite],
                 data_chunks: &[(FourCc, &[u8])], index: Option<&[AviIndexEntry]>) -> Vec<u8> {
    let mut hdrl_body = Vec::new();
    write_chunk(&mut hdrl_body, CKID_AVIMAINHDR, &main.to_bytes());
    for s in streams {
        let mut strl_body = Vec::new();
        write_chunk(&mut strl_body, CKID_STREAMHEADER, &s.header.to_bytes());
        write_chunk(&mut strl_body, CKID_STREAMFORMAT, &s.format);
        write_list(&mut hdrl_body, LISTTYPE_STRL, &strl_body);
    }
    let mut movi_body = Vec::new();
    for (id, d) in data_chunks { write_chunk(&mut movi_body, *id, d); }
    let mut out = Vec::new();
    out.extend_from_slice(&FOURCC_RIFF);
    out.extend_from_slice(&0u32.to_le_bytes()); // riff_size — ниже
    out.extend_from_slice(&FORMTYPE_AVI);
    write_list(&mut out, LISTTYPE_HDRL, &hdrl_body);
    write_list(&mut out, LISTTYPE_MOVI, &movi_body);
    if let Some(idx) = index {
        if !idx.is_empty() { out.extend_from_slice(&avi_index_chunk(idx)); }
    }
    let riff_size = (out.len() - 8) as u32;
    out[4..8].copy_from_slice(&riff_size.to_le_bytes());
    out
}

/// Декодер видеокадров (в C — AVIStreamGetFrame + DrawDibDraw в 32-битный DIB).
/// `src_chunk` — сырой чанк кадра потока (для форматов из GetFrame начинается
/// с BITMAPINFO); реализация обязана заполнить `frame_data` (xres*yres*4 байт,
/// biHeight отрицательный — верхний ряд первым, как в AVI_OpenVideo).
/// dedup: реальная реализация — за кодеком (см. NEEDS).
pub trait VideoFrameDecoder {
    /// Нейтральный дефолт: без адаптера — `Err(CodecUnsupported)`, без паники.
    /// Вызывающий ([`MovieState::get_video_frame`]) превращает `Err` в `None`.
    fn decode_frame(&self, _src_chunk: &[u8], _wanted: &BitmapInfoHeader,
                    _frame_data: &mut [u8]) -> Result<(), AviError> {
        Err(AviError::CodecUnsupported)
    }
}

/// Нейтральная заглушка: настоящий DrawDib/ICDecompress здесь не реализован,
/// поэтому использует дефолт трейта (`Err(CodecUnsupported)`).
#[derive(Clone, Copy, Debug, Default)]
pub struct UnimplementedVideoDecoder;
impl VideoFrameDecoder for UnimplementedVideoDecoder {}

/// Конвертер сжатого аудио в PCM (в C — msacm: acmStreamOpen/Convert/Size).
/// dedup: реальная реализация — внешний кодек.
/// `open_dest(bits)` — аналог попытки acmStreamOpen с назначением 16, затем 8 бит.
pub trait AudioCodecConverter {
    /// Нейтральный дефолт: назначение недоступно (как сборка без USE_VFW).
    fn open_dest(&self, _bits: u16) -> bool { false }
    /// Нейтральный дефолт: `Err(CodecUnsupported)`; вызывающий трактует
    /// ошибку как пустой блок (см. `read_and_convert_block`).
    fn convert_block(&self, _src: &[u8]) -> Result<Vec<u8>, AviError> {
        Err(AviError::CodecUnsupported)
    }
}

/// Нейтральная заглушка ACM: `open_dest` = false, конвертация = Err
/// (дефолты трейта) — как сборка без USE_VFW, без паники при любом вызове.
#[derive(Clone, Copy, Debug, Default)]
pub struct AcmAudioConverter;
impl AudioCodecConverter for AcmAudioConverter {}

/// Тождественный конвертер: честен только для уже-PCM блоков (identity).
#[derive(Clone, Copy, Debug, Default)]
pub struct IdentityAudioConverter;
impl AudioCodecConverter for IdentityAudioConverter {
    fn open_dest(&self, _bits: u16) -> bool { true }
    fn convert_block(&self, src: &[u8]) -> Result<Vec<u8>, AviError> { Ok(src.to_vec()) }
}

/// Источник байтов AVI (в C — FS_* + «media/<name>» с расширением .avi).
/// dedup: FS-интерфейс общего дерева.
pub trait AviFileSource {
    fn read_file(&self, path: &str) -> Result<Vec<u8>, AviError>;
    /// Аналог проверки «фаил есть в паке, но на диске нет» (FS_GetDiskPath).
    fn packed_only(&self, _path: &str) -> bool { false }
}

/// FS_DefaultExtension (filesystem.c): если после последнего '/' нет '.',
/// дописать extension (расширение включает точку).
pub fn default_extension(path: &str, extension: &str) -> String {
    let tail = path.rsplit('/').next().unwrap_or(path);
    if tail.contains('.') { path.to_string() } else { format!("{path}{extension}") }
}

/// Путь из AVI_LoadVideo: `media/<filename>` + расширение `.avi` по умолчанию.
pub fn media_path(filename: &str) -> String {
    default_extension(&format!("media/{filename}"), ".avi")
}

/// Чистая часть AVI_ACMConvertAudio: заголовок назначения при заданных битах.
/// Формулы дословно из C (включая `(bits >> 3)`).
pub fn acm_dest_header(src: &WaveFormatEx, bits: u16) -> WaveFormatEx {
    let block = (bits >> 3) * src.channels;
    WaveFormatEx {
        format_tag: WAVE_FORMAT_PCM,
        channels: src.channels,
        samples_per_sec: src.samples_per_sec,
        avg_bytes_per_sec: (bits >> 3) as u32 * src.channels as u32 * src.samples_per_sec,
        block_align: block,
        bits_per_sample: bits,
        cb_size: 0,
    }
}

/// Размер блока сжатого аудио: для MP3 (0x55) — MPEGLAYER3 `nBlockSize` (смещение 24).
pub fn acm_block_align(src: &WaveFormatEx, raw_format: &[u8]) -> u32 {
    if src.format_tag == WAVE_FORMAT_MP3 {
        if let Some(n) = WaveFormatEx::mp3_block_size(raw_format) { return n as u32; }
    }
    src.block_align as u32
}

/// Информация о видео из AVI_GetVideoInfo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VideoInfo {
    pub xres: i64,
    pub yres: i64,
    pub duration: f32,
}

/// movie_state_t из avikit.c. Указатели на VFW-объекты заменены данными:
/// `video_chunks` — кадры (чанки db/dc первого видеопотока по порядку),
/// `audio_data` — сырые байты первого аудиопотока склеенные (PAVIStreamRead
/// по сэмплам превращается в чтение из этого буфера).
/// Поля cpa_* — состояние сжатого аудио из C (ACM); dedup при интеграции.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MovieState {
    pub active: bool,
    pub ignore_hwgamma: bool,
    pub quiet: bool,
    pub video_frames: i64,
    pub video_xres: i64,
    pub video_yres: i64,
    pub video_fps: f32,
    pub video_handler: FourCc,
    pub video_format: Option<BitmapInfoHeader>,
    pub audio_header: Option<WaveFormatEx>,
    pub audio_format_raw: Vec<u8>,
    pub audio_header_size: usize,
    pub audio_codec: u16,
    pub audio_length: i64,           // в конвертированных байтах (C: в сэмплах * bps)
    pub audio_bytes_per_sample: i64,
    pub audio_dest_header: Option<WaveFormatEx>,
    pub cpa_blockalign: u32,
    pub cpa_blocknum: u32,
    pub cpa_blockpos: u32,
    pub cpa_blockoffset: u32,
    pub cpa_dstbuffer: Vec<u8>,
    pub cpa_dst_used: usize,         // cbDstLengthUsed
    pub video_chunks: Vec<Vec<u8>>,
    pub audio_data: Vec<u8>,
}

impl MovieState {
    /// AVI_IsActive: NULL-состояние здесь — `None` у свободной функции ниже.
    pub fn is_active(&self) -> bool { self.active }

    /// AVI_GetVideoInfo: None при !active; duration = frames / fps (как C, float).
    pub fn get_video_info(&self) -> Option<VideoInfo> {
        if !self.active { return None; }
        Some(VideoInfo {
            xres: self.video_xres, yres: self.video_yres,
            duration: self.video_frames as f32 / self.video_fps,
        })
    }

    /// AVI_GetVideoFrameNumber: `(long)(time * video_fps)`, 0 при !active.
    pub fn get_video_frame_number(&self, time: f32) -> i64 {
        if !self.active { return 0; }
        (time * self.video_fps) as i64
    }

    /// Клаmp кадра из AVI_GetVideoFrame: frame >= frames -> frames-1 (дословно;
    /// отрицательные не трогаются, при frames==0 даёт -1).
    pub fn clamp_frame(&self, frame: i64) -> i64 {
        if frame >= self.video_frames { self.video_frames - 1 } else { frame }
    }

    /// Заголовок-запрос из AVI_OpenVideo: biSize=40, planes=1, bitCount=32,
    /// compression=BI_RGB, width=xres, height=-yres (переворот изображения).
    pub fn wanted_bitmap_header(&self) -> BitmapInfoHeader {
        BitmapInfoHeader {
            size: BitmapInfoHeader::SIZE as i32, width: self.video_xres as i32,
            height: -(self.video_yres as i32), planes: 1, bit_count: 32,
            compression: [0, 0, 0, 0], size_image: 0, x_pels_per_meter: 0, // BI_RGB == 0
            y_pels_per_meter: 0, clr_used: 0, clr_important: 0,
        }
    }

    /// AVI_GetVideoFrame (чистая часть): клаmp + декодер через трейт в
    /// frame_data размером xres*yres*4. None при !active / вне чанков /
    /// когда декодер вернул Err (в т.ч. нейтральный дефолт без адаптера).
    pub fn get_video_frame(&self, frame: i64, decoder: &dyn VideoFrameDecoder) -> Option<Vec<u8>> {
        if !self.active { return None; }
        let f = self.clamp_frame(frame);
        if f < 0 { return None; }
        let chunk = self.video_chunks.get(f as usize)?;
        let wanted = self.wanted_bitmap_header();
        let n = (self.video_xres.max(0) as usize).checked_mul(self.video_yres.max(0) as usize)?.checked_mul(4)?;
        let mut out = vec![0u8; n];
        decoder.decode_frame(chunk, &wanted, &mut out).ok()?;
        Some(out)
    }

    /// Смещение битов во фрейме вида BITMAPINFO+bits (AVI_GetVideoFrame):
    /// biSize + biClrUsed * sizeof(RGBQUAD). None если кадр короче заголовка.
    pub fn dib_bits_offset(frame: &[u8]) -> Option<usize> {
        let h = BitmapInfoHeader::parse(frame)?;
        let off = h.bits_offset()?;
        if off <= frame.len() { Some(off) } else { None }
    }

    /// AVI_GetAudioInfo: None при !active или без аудио. width по формуле C,
    /// size = rate_trunc(u16) * width * channels, loopStart = 0 (streampos hack).
    pub fn get_audio_info(&self) -> Option<WavDataLite> {
        let h = self.audio_header?;
        if !self.active { return None; }
        let width: u8 = if self.audio_codec == WAVE_FORMAT_PCM {
            if self.audio_bytes_per_sample > h.channels as i64 { 2 } else { 1 }
        } else { 2 };
        let rate = h.samples_per_sec as u16; // C: word rate — усечение как есть
        let size = rate as usize * width as usize * h.channels as usize;
        Some(WavDataLite { rate, width, channels: h.channels as u8, loop_start: 0, size })
    }

    fn read_and_convert_block(&mut self, blocknum: u32, conv: &dyn AudioCodecConverter) {
        let align = self.cpa_blockalign as usize;
        let start = blocknum as usize * align;
        let src: &[u8] = if start < self.audio_data.len() {
            &self.audio_data[start..(start + align).min(self.audio_data.len())]
        } else { &[] };
        // Err кодек-хука (в т.ч. нейтральный дефолт) — пустой блок, не паника.
        let dst = conv.convert_block(src).unwrap_or_default();
        self.cpa_dst_used = dst.len();
        self.cpa_dstbuffer = dst;
        self.cpa_blockpos = 0;
    }

    /// Подготовка сжатого аудио (чистая часть AVI_ACMConvertAudio):
    /// WMA -> отказ; header < 18 байт -> отказ; dest 16 бит, фолбэк 8 бит;
    /// MP3-фикс blockalign; первый блок читается/конвертируется ДВАЖДЫ.
    pub fn prepare_compressed_audio(&mut self, conv: &dyn AudioCodecConverter) -> bool {
        let src = match self.audio_header { Some(h) => h, None => return false };
        if src.format_tag == WAVE_FORMAT_WMA1 || src.format_tag == WAVE_FORMAT_WMA2 { return false; }
        if self.audio_header_size < WaveFormatEx::SIZE_EX { return false; }
        let mut bits: u16 = 16;
        if !conv.open_dest(bits) {
            bits = 8;
            if !conv.open_dest(bits) { return false; }
        }
        self.audio_dest_header = Some(acm_dest_header(&src, bits));
        self.cpa_blockalign = acm_block_align(&src, &self.audio_format_raw);
        self.cpa_blocknum = 0;
        self.cpa_blockpos = 0;
        self.cpa_blockoffset = 0;
        self.read_and_convert_block(0, conv);
        self.read_and_convert_block(0, conv); // BLACK MAGIC: первый чанк часто падает с первого раза
        self.audio_bytes_per_sample = ((bits >> 3) as i64) * src.channels as i64;
        true
    }

    /// AVI_SeekPosition (дословно): откат меньше чем на 500000 байт — отказ
    /// («won't bother, cheap hack»); дальше — сброс и двойная конвертация
    /// первого блока; вперёд — цикл с breaker=30 против пустых блоков.
    /// conv нужен только при resync/продвижении.
    pub fn seek_position(&mut self, offset: u32, conv: Option<&dyn AudioCodecConverter>) -> bool {
        if offset < self.cpa_blockoffset {
            if self.cpa_blockoffset - offset < 500_000 { return false; }
            let conv = match conv { Some(c) => c, None => return false };
            self.cpa_blocknum = 0;
            self.cpa_blockpos = 0;
            self.cpa_blockoffset = 0;
            self.read_and_convert_block(0, conv); // START
            self.read_and_convert_block(0, conv); // BLACK MAGIC второй раз
        }
        let mut breaker: i32 = 30;
        while self.cpa_blockoffset as u64 + (self.cpa_dst_used as u64) < offset as u64 {
            let conv = match conv { Some(c) => c, None => return false };
            self.cpa_blocknum += 1;
            self.cpa_blockoffset = self.cpa_blockoffset.saturating_add(self.cpa_dst_used as u32);
            self.read_and_convert_block(self.cpa_blocknum, conv);
            if self.cpa_dst_used == 0 { breaker -= 1; } else { breaker = 30; }
            if breaker <= 0 { return false; }
            self.cpa_blockpos = 0;
        }
        self.cpa_blockpos = offset.saturating_sub(self.cpa_blockoffset);
        true
    }

    /// Эффективная длина в пределах audio_length + обнуление хвоста
    /// вне-фиайлового диапазона (первые ветки AVI_GetAudioChunk).
    /// Отличие от C: там после обнуления чтение продолжается безусловно и
    /// может затереть нули; здесь нули — финальное слово (см. SUMMARY).
    fn effective_len(&self, out: &mut [u8], offset: i64) -> usize {
        if offset < 0 || self.audio_length <= 0 || offset >= self.audio_length {
            out.fill(0);
            return 0;
        }
        let eff = (out.len() as i64).min(self.audio_length - offset) as usize;
        out[eff..].fill(0);
        eff
    }

    /// AVI_GetAudioChunk. PCM: прямое копирование из склеенных байтов потока
    /// (C: чтение по сэмплам offset/bps, длина/bps — эквивалентно байтовому
    /// копированию, усечённому до кратного bps). Сжатое: конечный автомат
    /// через seek_position + продвижение блоков конвертера.
    /// Возврат — число реально прочитанных байтов (без добитых нулей).
    pub fn get_audio_chunk(&mut self, out: &mut [u8], offset: i64,
                           conv: Option<&dyn AudioCodecConverter>) -> usize {
        if offset < 0 || out.is_empty() { return 0; }
        let eff = self.effective_len(out, offset);
        if eff == 0 { return 0; }
        if self.audio_codec == WAVE_FORMAT_PCM {
            let start = offset as usize;
            let avail = if start < self.audio_data.len() {
                let end = (start + eff).min(self.audio_data.len());
                out[..end - start].copy_from_slice(&self.audio_data[start..end]);
                end - start
            } else { 0 };
            if avail < eff { out[avail..eff].fill(0); }
            return avail;
        }
        let conv = match conv { Some(c) => c, None => return 0 };
        if offset > u32::MAX as i64 { return 0; }
        if !self.seek_position(offset as u32, Some(conv)) { return 0; }
        let mut result = 0usize;
        let mut remain = eff;
        while remain > 0 {
            let used = self.cpa_dst_used as i64 - self.cpa_blockpos as i64;
            if used <= 0 {
                self.cpa_blocknum += 1;
                self.cpa_blockoffset = self.cpa_blockoffset.saturating_add(self.cpa_dst_used as u32);
                self.read_and_convert_block(self.cpa_blocknum, conv);
                if self.cpa_dst_used == 0 { break; }
                continue;
            }
            let mut blockread = (used as usize).min(remain);
            let pos = self.cpa_blockpos as usize;
            if pos + blockread > self.cpa_dstbuffer.len() {
                blockread = self.cpa_dstbuffer.len().saturating_sub(pos);
                if blockread == 0 { break; }
            }
            out[result..result + blockread].copy_from_slice(&self.cpa_dstbuffer[pos..pos + blockread]);
            self.cpa_blockpos += blockread as u32;
            result += blockread;
            remain -= blockread;
        }
        if result < eff { out[result..eff].fill(0); }
        result
    }

    /// AVI_CloseVideo: Q_memset(ави, 0) — полный сброс состояния.
    pub fn close_video(&mut self) { *self = MovieState::default(); }
}
/// AVI_OpenVideo поверх разобранного файла. Порядок и формулы — из C:
/// первый vids и первый auds (если load_audio) захватываются, остальные
/// игнорируются; fps = dwRate/dwScale, xres = rcFrame.right-left,
/// yres = rcFrame.bottom-top, frames = dwLength потока.
/// Длина аудио: `(long)((float)dwLength / nAvgBytesPerSec) * nSamplesPerSec
/// * audio_bytes_per_sample` (для PCM bps = nBlockAlign; для сжатого —
/// ставит prepare_compressed_audio). При avg==0 C делает UB-каст inf,
/// здесь — 0 (безопасное отклонение, см. SUMMARY).
/// Сжатое аудио без конвертера (как сборка без USE_VFW) — поток отбрасывается,
/// как при провале AVI_ACMConvertAudio в C (`continue` поиска потоков).
pub fn open_from_parsed(parsed: &AviFile<'_>, load_audio: bool, ignore_hwgamma: bool,
                        quiet: bool, conv: Option<&dyn AudioCodecConverter>) -> Result<MovieState, AviError> {
    let mut st = MovieState::default();
    st.quiet = quiet;
    st.ignore_hwgamma = ignore_hwgamma;
    let mut video_idx: Option<usize> = None;
    let mut audio_idx: Option<usize> = None;
    for (i, s) in parsed.streams.iter().enumerate() {
        if s.header.fcc_type == STREAMTYPE_VIDEO && video_idx.is_none() {
            video_idx = Some(i);
        } else if s.header.fcc_type == STREAMTYPE_AUDIO && audio_idx.is_none() && load_audio {
            audio_idx = Some(i);
        }
    }
    let vi = match video_idx { Some(i) => i, None => return Err(AviError::NoVideoStream) };
    let vh = &parsed.streams[vi].header;
    st.video_frames = vh.length as i64;
    st.video_xres = (vh.rc_frame.right - vh.rc_frame.left) as i64;
    st.video_yres = (vh.rc_frame.bottom - vh.rc_frame.top) as i64;
    st.video_fps = vh.rate as f32 / vh.scale as f32;
    st.video_handler = vh.fcc_handler;
    st.video_format = BitmapInfoHeader::parse(&parsed.streams[vi].format_raw);
    if st.video_format.is_none() { return Err(AviError::VideoFrameOpenFailed); }
    for ch in &parsed.data_chunks {
        if ch.stream_index == Some(vi as u8) && ch.two_cc != CKKIND_PALCHANGE {
            st.video_chunks.push(ch.data.to_vec());
        }
    }
    let mut audio_kept = false;
    if let Some(ai) = audio_idx {
        let astream = &parsed.streams[ai];
        for ch in &parsed.data_chunks {
            if ch.stream_index == Some(ai as u8) { st.audio_data.extend_from_slice(ch.data); }
        }
        if let Some(h) = WaveFormatEx::parse(&astream.format_raw) {
            st.audio_header = Some(h);
            st.audio_format_raw = astream.format_raw.clone();
            st.audio_header_size = astream.format_raw.len();
            st.audio_codec = h.format_tag;
            // (long)((float)dwLength / nAvgBytesPerSec) * nSamplesPerSec
            let mut len: i64 = if h.avg_bytes_per_sec == 0 { 0 } else {
                ((astream.header.length as f32 / h.avg_bytes_per_sec as f32) as i64)
                    * h.samples_per_sec as i64
            };
            if h.format_tag == WAVE_FORMAT_PCM {
                st.audio_bytes_per_sample = h.block_align as i64;
                audio_kept = true;
            } else if let Some(c) = conv {
                if st.prepare_compressed_audio(c) {
                    audio_kept = true;
                }
            }
            if audio_kept {
                len *= st.audio_bytes_per_sample;
                st.audio_length = len;
            } else {
                st.audio_header = None;
                st.audio_format_raw.clear();
                st.audio_header_size = 0;
                st.audio_codec = 0;
                st.audio_bytes_per_sample = 0;
                st.audio_dest_header = None;
                st.cpa_blockalign = 0;
            }
        } else {
            st.audio_data.clear();
        }
    }
    st.active = true;
    Ok(st)
}

/// AVI_OpenVideo с байтами файла вместо имени (FS — за трейтом источника).
pub fn open_video_bytes(bytes: &[u8], load_audio: bool, ignore_hwgamma: bool,
                        quiet: bool, conv: Option<&dyn AudioCodecConverter>) -> Result<MovieState, AviError> {
    let parsed = parse_avi(bytes)?;
    open_from_parsed(&parsed, load_audio, ignore_hwgamma, quiet, conv)
}

/// AVI_LoadVideo: `media/<filename>` (+`.avi` если без расширения), чтение
/// через источник; packed-only файл — отказ как в C (FS_GetDiskPath NULL).
pub fn load_video(source: &dyn AviFileSource, filename: &str, load_audio: bool,
                  ignore_hwgamma: bool, conv: Option<&dyn AudioCodecConverter>) -> Result<MovieState, AviError> {
    let path = media_path(filename);
    if source.packed_only(&path) { return Err(AviError::PackedFile); }
    let bytes = source.read_file(&path)?;
    open_video_bytes(&bytes, load_audio, ignore_hwgamma, false, conv)
}

/// AVI_LoadVideoNoSound.
pub fn load_video_no_sound(source: &dyn AviFileSource, filename: &str, ignore_hwgamma: bool) -> Result<MovieState, AviError> {
    load_video(source, filename, false, ignore_hwgamma, None)
}

/// AVI_IsActive с NULL-проверкой из C.
pub fn avi_is_active(state: Option<&MovieState>) -> bool {
    match state { Some(s) => s.active, None => false }
}

/// Владение двумя слотами `avi[2]` и флагом инициализации из C.
/// AVI_GetState(num) в C возвращает &avi[num] без проверки; здесь — None вне 0..2.
#[derive(Clone, Debug, Default)]
pub struct AviKit {
    pub states: [MovieState; 2],
    pub initialized: bool,
}
impl AviKit {
    /// AVI_Initailize (орфография C сохранена в SUMMARY): `-noavi` — отказ;
    /// загрузка DLL на не-Windows эквивалентна всегда-успеху, если не -noavi.
    pub fn initialize(&mut self, noavi: bool) -> bool {
        if noavi { return false; }
        self.initialized = true;
        true
    }
    /// AVI_Shutdown: сброс флага (освобождение DLL — за интегратором).
    pub fn shutdown(&mut self) { self.initialized = false; }
    pub fn is_initialized(&self) -> bool { self.initialized }
    pub fn get_state(&self, num: i32) -> Option<&MovieState> {
        if num < 0 || num > 1 { return None; }
        Some(&self.states[num as usize])
    }
    pub fn get_state_mut(&mut self, num: i32) -> Option<&mut MovieState> {
        if num < 0 || num > 1 { return None; }
        Some(&mut self.states[num as usize])
    }
    /// AVI_LoadVideo в слот num; отказ, если не инициализировано (C: NULL + MsgDev).
    pub fn load_into(&mut self, num: i32, source: &dyn AviFileSource, filename: &str,
                     load_audio: bool, ignore_hwgamma: bool,
                     conv: Option<&dyn AudioCodecConverter>) -> Result<(), AviError> {
        if !self.initialized { return Err(AviError::NotInitialized); }
        let st = load_video(source, filename, load_audio, ignore_hwgamma, conv)?;
        match self.get_state_mut(num) {
            Some(slot) => { *slot = st; Ok(()) }
            None => Err(AviError::BadFormat),
        }
    }
    /// AVI_FreeVideo/Avi_CloseVideo по слоту.
    pub fn close(&mut self, num: i32) {
        if let Some(s) = self.get_state_mut(num) { s.close_video(); }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashMap, HashSet};

    // --- Ручная сборка AVI байтов (независима от write_avi) ---
    fn p32(o: &mut Vec<u8>, v: u32) { o.extend_from_slice(&v.to_le_bytes()); }
    fn p16(o: &mut Vec<u8>, v: u16) { o.extend_from_slice(&v.to_le_bytes()); }
    fn t_chunk(id: &[u8; 4], data: &[u8]) -> Vec<u8> {
        let mut o = id.to_vec();
        p32(&mut o, data.len() as u32);
        o.extend_from_slice(data);
        if data.len() & 1 == 1 { o.push(0); }
        o
    }
    fn t_list(lt: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut inner = lt.to_vec();
        inner.extend_from_slice(body);
        t_chunk(b"LIST", &inner)
    }
    fn wave_bytes(tag: u16, ch: u16, rate: u32, avg: u32, align: u16, bits: u16) -> Vec<u8> {
        let mut o = Vec::new();
        p16(&mut o, tag); p16(&mut o, ch); p32(&mut o, rate); p32(&mut o, avg);
        p16(&mut o, align); p16(&mut o, bits); p16(&mut o, 0);
        o
    }
    fn bitmap_bytes(w: i32, h: i32, bits: i16, comp: &[u8; 4], clr: i32) -> Vec<u8> {
        let mut o = Vec::new();
        p32(&mut o, 40); p32(&mut o, w as u32); p32(&mut o, h as u32);
        p16(&mut o, 1); p16(&mut o, bits as u16);
        o.extend_from_slice(comp);
        p32(&mut o, 0); p32(&mut o, 0); p32(&mut o, 0); p32(&mut o, clr as u32); p32(&mut o, 0);
        o
    }
    fn stream_header_bytes(fcc: &[u8; 4], handler: &[u8; 4], scale: u32, rate: u32,
                           len: u32, rc: (i32, i32, i32, i32)) -> Vec<u8> {
        let mut o = Vec::new();
        o.extend_from_slice(fcc); o.extend_from_slice(handler);
        p32(&mut o, 0); p16(&mut o, 0); p16(&mut o, 0);
        p32(&mut o, 0); p32(&mut o, scale); p32(&mut o, rate); p32(&mut o, 0); p32(&mut o, len);
        p32(&mut o, 0); p32(&mut o, 0xffffffff); p32(&mut o, 0);
        p32(&mut o, rc.0 as u32); p32(&mut o, rc.1 as u32); p32(&mut o, rc.2 as u32); p32(&mut o, rc.3 as u32);
        o
    }
    #[derive(Clone)]
    struct HandCfg {
        include_video: bool,
        video_rate: u32, video_scale: u32, video_len: u32,
        rc: (i32, i32, i32, i32),
        video_format: Vec<u8>,
        audio_format: Vec<u8>,
        audio_dwlen: u32,
        movi: Vec<(FourCc, Vec<u8>)>,
        index_entries: Vec<(FourCc, u32, u32, u32)>,
    }
    fn hand_cfg() -> HandCfg {
        HandCfg {
            include_video: true,
            video_rate: 25, video_scale: 1, video_len: 50,
            rc: (10, 20, 650, 500),
            video_format: bitmap_bytes(640, 480, 24, b"MJPG", 0),
            audio_format: wave_bytes(1, 2, 44100, 176400, 4, 16),
            audio_dwlen: 352800,
            movi: vec![
                (*b"00db", vec![0xAA, 0xBB, 0xCC, 0xDD]),
                (*b"01wb", (0u8..16).collect()),
            ],
            index_entries: vec![],
        }
    }
    fn build_hand(cfg: &HandCfg) -> Vec<u8> {
        let mut main = Vec::new();
        for v in [40000u32, 0, 0, 0x10, 50, 0, 2, 0, 640, 480, 0, 0, 0, 0] { p32(&mut main, v); }
        let mut hdrl = t_chunk(b"avih", &main);
        let mut nstreams = 0;
        if cfg.include_video {
            nstreams += 1;
            let mut strl = t_chunk(b"strh", &stream_header_bytes(b"vids", b"MJPG", cfg.video_scale, cfg.video_rate, cfg.video_len, cfg.rc));
            strl.extend(t_chunk(b"strf", &cfg.video_format));
            strl.extend(t_chunk(b"strn", b"video\0junk-after-nul"));
            hdrl.extend(t_list(b"strl", &strl));
        }
        {
            nstreams += 1;
            let mut strl = t_chunk(b"strh", &stream_header_bytes(b"auds", b"\0\0\0\0", 1, 44100, cfg.audio_dwlen, (0, 0, 0, 0)));
            strl.extend(t_chunk(b"strf", &cfg.audio_format));
            hdrl.extend(t_list(b"strl", &strl));
        }
        let _ = nstreams;
        let mut movi_body = Vec::new();
        for (id, d) in &cfg.movi { movi_body.extend(t_chunk(id, d)); }
        let mut out = Vec::new();
        out.extend_from_slice(b"RIFF"); p32(&mut out, 0); out.extend_from_slice(b"AVI ");
        out.extend(t_list(b"hdrl", &hdrl));
        out.extend(t_list(b"movi", &movi_body));
        out.extend(t_chunk(b"JUNK", &[9, 9, 9])); // нечётный размер -> паддинг
        if !cfg.index_entries.is_empty() {
            let mut ib = Vec::new();
            for (id, f, off, ln) in &cfg.index_entries {
                ib.extend_from_slice(id); p32(&mut ib, *f); p32(&mut ib, *off); p32(&mut ib, *ln);
            }
            out.extend(t_chunk(b"idx1", &ib));
        }
        let riff = (out.len() - 8) as u32;
        out[4..8].copy_from_slice(&riff.to_le_bytes());
        out
    }

    struct FakeConv { ok16: bool, ok8: bool }
    impl AudioCodecConverter for FakeConv {
        fn open_dest(&self, bits: u16) -> bool { if bits == 16 { self.ok16 } else { self.ok8 } }
        fn convert_block(&self, src: &[u8]) -> Result<Vec<u8>, AviError> { Ok(src.to_vec()) }
    }
    struct EmptyConv;
    impl AudioCodecConverter for EmptyConv {
        fn open_dest(&self, _b: u16) -> bool { true }
        fn convert_block(&self, _s: &[u8]) -> Result<Vec<u8>, AviError> { Ok(Vec::new()) }
    }
    /// Конвертер, открывающийся успешно, но всегда отвечающий ошибкой:
    /// путь Err в prepare/get_audio_chunk обязан не падать (пустые блоки).
    struct ErrConv;
    impl AudioCodecConverter for ErrConv {
        fn open_dest(&self, _b: u16) -> bool { true }
        fn convert_block(&self, _s: &[u8]) -> Result<Vec<u8>, AviError> { Err(AviError::CodecUnsupported) }
    }
    /// Голые имплы без переопределений — проверка нейтральных дефолтов трейтов.
    struct BareVideo;
    impl VideoFrameDecoder for BareVideo {}
    struct BareAudio;
    impl AudioCodecConverter for BareAudio {}
    struct StripHeaderDecoder;
    impl VideoFrameDecoder for StripHeaderDecoder {
        fn decode_frame(&self, src: &[u8], wanted: &BitmapInfoHeader, out: &mut [u8]) -> Result<(), AviError> {
            assert_eq!(wanted.size, 40);
            assert_eq!(wanted.bit_count, 32);
            assert!(wanted.height < 0, "height инвертируется в AVI_OpenVideo");
            let off = MovieState::dib_bits_offset(src).unwrap_or(0);
            let n = (src.len() - off).min(out.len());
            out[..n].copy_from_slice(&src[off..off + n]);
            Ok(())
        }
    }
    struct FakeSource { files: HashMap<String, Vec<u8>>, packed: HashSet<String> }
    impl AviFileSource for FakeSource {
        fn read_file(&self, path: &str) -> Result<Vec<u8>, AviError> {
            self.files.get(path).cloned().ok_or(AviError::FileOpen)
        }
        fn packed_only(&self, path: &str) -> bool { self.packed.contains(path) }
    }

    #[test]
    fn fourcc_and_ckid() {
        assert_eq!(make_avickid(*b"db", 0), *b"00db");
        assert_eq!(make_avickid(*b"db", 10), *b"0Adb");
        assert_eq!(make_avickid(*b"wb", 0x1a), *b"1Awb");
        assert_eq!(stream_from_fourcc(*b"1Awb"), Some(0x1a));
        assert_eq!(stream_from_fourcc(*b"0adb"), Some(10));
        assert_eq!(twocc_from_fourcc(*b"01wb"), *b"wb");
        assert_eq!(fourcc_to_u32(STREAMTYPE_VIDEO), 0x73646976);
        assert_eq!(fourcc_from_u32(0x73646976), STREAMTYPE_VIDEO);
    }

    #[test]
    fn parse_handbuilt_and_rec_and_pad() {
        let mut cfg = hand_cfg();
        // movi с LIST rec и нечётным чанком перед обычным чанком
        let mut rec_body = Vec::new();
        rec_body.extend(t_chunk(b"00db", &[1, 2, 3])); // нечётный, pad
        let rec = t_list(b"rec ", &rec_body);
        let mut movi_body = rec;
        movi_body.extend(t_chunk(b"01wb", &[9, 8, 7, 6, 5]));
        movi_body.extend(t_chunk(b"00db", &[0xDE, 0xAD]));
        cfg.movi = vec![]; // movi соберём вручную ниже через build_hand-совместимый путь
        // Подменяем: build_hand склеит cfg.movi; для rec кладём LIST как «чанк» нельзя,
        // поэтому собираем через cfg.movi с rec-заготовкой отдельным тестом ниже.
        cfg.movi = vec![(*b"00db", vec![1, 2, 3]), (*b"01wb", vec![9, 8, 7, 6, 5]), (*b"00db", vec![0xDE, 0xAD])];
        cfg.index_entries = vec![(*b"00db", AVIIF_KEYFRAME, 4, 3), (*b"01wb", 0, 16, 5)];
        let bytes = build_hand(&cfg);
        let f = parse_avi(&bytes).unwrap();
        let m = f.main_header.unwrap();
        assert_eq!(m.micro_sec_per_frame, 40000);
        assert_eq!(m.total_frames, 50);
        assert_eq!(m.streams, 2);
        assert_eq!(m.width, 640);
        assert_eq!(m.flags, AVIF_HASINDEX);
        assert_eq!(f.streams.len(), 2);
        assert_eq!(f.streams[0].header.fcc_type, STREAMTYPE_VIDEO);
        assert_eq!(f.streams[0].header.handler_fourcc(), *b"MJPG");
        assert_eq!(f.streams[0].header.scale, 1);
        assert_eq!(f.streams[0].header.rate, 25);
        assert_eq!(f.streams[0].header.length, 50);
        assert_eq!(f.streams[0].header.rc_frame, Rect { left: 10, top: 20, right: 650, bottom: 500 });
        assert_eq!(f.streams[0].name.as_deref(), Some("video"));
        let bmi = BitmapInfoHeader::parse(&f.streams[0].format_raw).unwrap();
        assert_eq!((bmi.width, bmi.height, bmi.bit_count), (640, 480, 24));
        assert_eq!(bmi.compression, *b"MJPG");
        assert_eq!(f.streams[1].header.fcc_type, STREAMTYPE_AUDIO);
        let wf = WaveFormatEx::parse(&f.streams[1].format_raw).unwrap();
        assert_eq!((wf.format_tag, wf.channels, wf.samples_per_sec, wf.block_align, wf.bits_per_sample), (1, 2, 44100, 4, 16));
        assert_eq!(f.data_chunks.len(), 3);
        assert_eq!(f.data_chunks[0].data, &[1, 2, 3]);
        assert_eq!(f.data_chunks[1].stream_index, Some(1));
        assert_eq!(f.data_chunks[1].two_cc, *b"wb");
        assert_eq!(f.data_chunks[1].data, &[9, 8, 7, 6, 5]);
        assert_eq!(f.data_chunks[2].data, &[0xDE, 0xAD]);
        assert_eq!(f.index.len(), 2);
        assert_eq!(f.index[0].ckid, *b"00db");
        assert_eq!(f.index[0].flags, AVIIF_KEYFRAME);
        assert_eq!(f.index[1].chunk_length, 5);
    }

    trait HandlerFourCc { fn handler_fourcc(&self) -> FourCc; }
    impl HandlerFourCc for AviStreamHeader { fn handler_fourcc(&self) -> FourCc { self.fcc_handler } }

    #[test]
    fn parse_rec_list_flattens() {
        let mut cfg = hand_cfg();
        let mut rec_body = Vec::new();
        rec_body.extend(t_chunk(b"00db", &[5, 6, 7, 8]));
        rec_body.extend(t_chunk(b"01wb", &[1, 1]));
        // build_hand не поддерживает rec; собираем movi вручную заменой через сырые байты:
        // проще — прямой parse мини-файла.
        let _ = &mut rec_body;
        let _ = &mut cfg;
        let main = { let mut o = Vec::new(); for _ in 0..14 { p32(&mut o, 0); } o };
        let hdrl_body = t_chunk(b"avih", &main);
        let mut movi_body = t_list(b"rec ", &rec_body);
        movi_body.extend(t_chunk(b"00db", &[9]));
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"RIFF"); p32(&mut bytes, 0); bytes.extend_from_slice(b"AVI ");
        bytes.extend(t_list(b"hdrl", &hdrl_body));
        bytes.extend(t_list(b"movi", &movi_body));
        let riff = (bytes.len() - 8) as u32;
        bytes[4..8].copy_from_slice(&riff.to_le_bytes());
        let f = parse_avi(&bytes).unwrap();
        assert_eq!(f.data_chunks.len(), 3);
        assert_eq!(f.data_chunks[0].data, &[5, 6, 7, 8]);
        assert_eq!(f.data_chunks[1].stream_index, Some(1));
        assert_eq!(f.data_chunks[2].data, &[9]);
    }

    #[test]
    fn parse_errors() {
        assert_eq!(parse_avi(b"XX"), Err(AviError::Truncated { offset: 0 }));
        let mut bad = Vec::new();
        bad.extend_from_slice(b"RIFX"); p32(&mut bad, 4); bad.extend_from_slice(b"AVI ");
        assert_eq!(parse_avi(&bad), Err(AviError::BadMagic));
        let mut bad2 = Vec::new();
        bad2.extend_from_slice(b"RIFF"); p32(&mut bad2, 4); bad2.extend_from_slice(b"WAVE");
        assert_eq!(parse_avi(&bad2), Err(AviError::BadFormType(*b"WAVE")));
        // чанк с заявленным размером больше буфера
        let mut trunc = Vec::new();
        trunc.extend_from_slice(b"RIFF"); p32(&mut trunc, 100); trunc.extend_from_slice(b"AVI ");
        trunc.extend_from_slice(b"JUNK"); p32(&mut trunc, 50); trunc.extend_from_slice(&[1, 2]);
        assert!(matches!(parse_avi(&trunc), Err(AviError::Truncated { .. })));
    }

    #[test]
    fn open_pcm_video_and_audio_values() {
        let bytes = build_hand(&hand_cfg());
        let st = open_video_bytes(&bytes, true, false, true, None).unwrap();
        assert!(st.is_active());
        assert!(st.quiet && !st.ignore_hwgamma);
        assert_eq!(st.video_frames, 50);
        assert_eq!(st.video_xres, 640); // 650-10
        assert_eq!(st.video_yres, 480); // 500-20
        assert_eq!(st.video_fps, 25.0); // rate/scale
        let vi = st.get_video_info().unwrap();
        assert_eq!((vi.xres, vi.yres), (640, 480));
        assert_eq!(vi.duration, 2.0);
        assert_eq!(st.get_video_frame_number(0.5), 12); // 12.5 -> trunc
        assert_eq!(st.get_video_frame_number(-0.1), -2); // -2.5 -> trunc toward zero
        assert_eq!(st.audio_codec, WAVE_FORMAT_PCM);
        assert_eq!(st.audio_bytes_per_sample, 4);
        // (352800/176400)=2 * 44100 * 4
        assert_eq!(st.audio_length, 352800);
        let ai = st.get_audio_info().unwrap();
        assert_eq!((ai.rate, ai.width, ai.channels, ai.loop_start), (44100, 2, 2, 0));
        assert_eq!(ai.size, 44100 * 2 * 2);
    }

    #[test]
    fn open_no_audio_when_load_audio_false() {
        let bytes = build_hand(&hand_cfg());
        let st = open_video_bytes(&bytes, false, true, false, None).unwrap();
        assert!(st.active && st.ignore_hwgamma);
        assert!(st.get_audio_info().is_none());
        assert!(st.audio_data.is_empty());
    }

    #[test]
    fn audio_info_width_mono8() {
        let mut cfg = hand_cfg();
        cfg.audio_format = wave_bytes(1, 1, 22050, 22050, 1, 8);
        cfg.audio_dwlen = 22050;
        let bytes = build_hand(&cfg);
        let st = open_video_bytes(&bytes, true, false, false, None).unwrap();
        let ai = st.get_audio_info().unwrap();
        assert_eq!(ai.width, 1); // bps(1) > channels(1) — false
        assert_eq!(ai.size, 22050);
        assert_eq!(st.audio_length, 22050);
    }

    #[test]
    fn pcm_chunk_copy_and_zero_tail() {
        let mut cfg = hand_cfg();
        cfg.audio_format = wave_bytes(1, 1, 10, 10, 1, 8); // mono8, 10 samp/s
        cfg.audio_dwlen = 100; // (100/10)*10*1 = 100 байт audio_length
        cfg.movi = vec![(*b"00db", vec![0]), (*b"01wb", (0u8..10).collect())];
        let bytes = build_hand(&cfg);
        let mut st = open_video_bytes(&bytes, true, false, false, None).unwrap();
        assert_eq!(st.audio_length, 100);
        let mut out = [0xEEu8; 16];
        assert_eq!(st.get_audio_chunk(&mut out, 8, None), 2);
        assert_eq!(&out[..4], &[8, 9, 0, 0]);
        let mut out2 = [0xEEu8; 8];
        assert_eq!(st.get_audio_chunk(&mut out2, 90, None), 0);
        assert!(out2.iter().all(|&b| b == 0));
        let mut out3 = [0u8; 4];
        assert_eq!(st.get_audio_chunk(&mut out3, 0, None), 4);
        assert_eq!(out3, [0, 1, 2, 3]);
        let mut out4 = [0xEEu8; 4];
        assert_eq!(st.get_audio_chunk(&mut out4, 100, None), 0); // == audio_length: всё нули
        assert!(out4.iter().all(|&b| b == 0));
        assert_eq!(st.get_audio_chunk(&mut out4, -1, None), 0);
    }

    #[test]
    fn wanted_header_and_dib_offset() {
        let bytes = build_hand(&hand_cfg());
        let st = open_video_bytes(&bytes, true, false, false, None).unwrap();
        let w = st.wanted_bitmap_header();
        assert_eq!(w.size, 40);
        assert_eq!((w.width, w.height), (640, -480));
        assert_eq!(w.planes, 1);
        assert_eq!(w.bit_count, 32);
        assert_eq!(fourcc_to_u32(w.compression), BI_RGB as u32);
        // кадр с палитрой: biSize=40, clrUsed=2 -> RGBQUAD*2=8 -> offset 48
        let mut frame = bitmap_bytes(2, 1, 8, b"RGB\0", 2);
        frame.extend_from_slice(&[0xFE; 8]); // палитра
        frame.extend_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8]); // биты
        assert_eq!(MovieState::dib_bits_offset(&frame), Some(48));
        assert_eq!(&frame[48..], &[1, 2, 3, 4, 5, 6, 7, 8]);
        assert_eq!(MovieState::dib_bits_offset(&frame[..20]), None);
    }

    #[test]
    fn get_video_frame_clamp_and_fake_decode() {
        let mut st = MovieState::default();
        st.active = true;
        st.video_frames = 3;
        st.video_xres = 2; st.video_yres = 1; st.video_fps = 25.0;
        let mk = |base: u8| -> Vec<u8> {
            let mut f = bitmap_bytes(2, 1, 32, b"RGB\0", 0);
            f.extend_from_slice(&[base, base + 1, base + 2, base + 3, base + 4, base + 5, base + 6, base + 7]);
            f
        };
        st.video_chunks = vec![mk(10), mk(20), mk(30)];
        assert_eq!(st.clamp_frame(99), 2);
        let f0 = st.get_video_frame(0, &StripHeaderDecoder).unwrap();
        assert_eq!(f0, vec![10, 11, 12, 13, 14, 15, 16, 17]);
        let f99 = st.get_video_frame(99, &StripHeaderDecoder).unwrap();
        assert_eq!(f99, vec![30, 31, 32, 33, 34, 35, 36, 37]);
        assert!(st.get_video_frame(-1, &StripHeaderDecoder).is_none());
        st.active = false;
        assert!(st.get_video_frame(0, &StripHeaderDecoder).is_none());
        assert!(st.get_video_info().is_none());
        assert_eq!(st.get_video_frame_number(1.0), 0);
    }

    #[test]
    fn codec_seams_neutral_err_defaults_not_panic() {
        // Дефолты трейтов и нейтральные заглушки: Err(CodecUnsupported), не паника.
        let wanted = BitmapInfoHeader::default();
        let mut out = [0u8; 4];
        assert_eq!(UnimplementedVideoDecoder.decode_frame(&[1, 2], &wanted, &mut out),
                   Err(AviError::CodecUnsupported));
        assert_eq!(BareVideo.decode_frame(&[], &wanted, &mut out),
                   Err(AviError::CodecUnsupported));
        assert!(!AcmAudioConverter.open_dest(16));
        assert!(!AcmAudioConverter.open_dest(8));
        assert_eq!(AcmAudioConverter.convert_block(&[1, 2]), Err(AviError::CodecUnsupported));
        assert!(!BareAudio.open_dest(16));
        assert_eq!(BareAudio.convert_block(&[1]), Err(AviError::CodecUnsupported));
        assert_eq!(AviError::CodecUnsupported.message(),
                   "codec not available (no VFW/ACM decoder registered).\n");
        // Identity-конвертер по-прежнему работает как раньше.
        assert!(IdentityAudioConverter.open_dest(16));
        assert_eq!(IdentityAudioConverter.convert_block(&[3, 4]), Ok(vec![3, 4]));
        // Сквозь MovieState: Err декодера -> None (API Option сохранён), Ok -> кадр.
        let mut st = MovieState::default();
        st.active = true;
        st.video_frames = 1;
        st.video_xres = 1; st.video_yres = 1;
        st.video_chunks = vec![vec![9, 9, 9, 9]];
        assert!(st.get_video_frame(0, &UnimplementedVideoDecoder).is_none());
        assert!(st.get_video_frame(0, &BareVideo).is_none());
        // Сжатое аудио с нейтральным ACM: open_dest=false на 16 и 8 -> поток отброшен, видео живо.
        let fmt = wave_bytes(2, 1, 8000, 8000, 4, 4);
        let bytes = build_hand(&compressed_cfg(2, fmt));
        let st2 = open_video_bytes(&bytes, true, false, false, Some(&AcmAudioConverter)).unwrap();
        assert!(st2.active);
        assert!(st2.get_audio_info().is_none());
    }

    #[test]
    fn err_convert_block_is_empty_block_not_panic() {
        // Конвертер открывается, но convert всегда Err: prepare создаёт пустые
        // блоки (двойная конвертация первого блока не падает), чтение — нули/0.
        let fmt = wave_bytes(2, 1, 8000, 8000, 4, 4);
        let bytes = build_hand(&compressed_cfg(2, fmt));
        let mut st = open_video_bytes(&bytes, true, false, false, Some(&ErrConv)).unwrap();
        assert!(st.active);
        assert_eq!(st.cpa_dst_used, 0);
        assert!(st.cpa_dstbuffer.is_empty());
        let mut out = [0xEEu8; 4];
        assert_eq!(st.get_audio_chunk(&mut out, 0, Some(&ErrConv)), 0);
        assert!(out.iter().all(|&b| b == 0));
    }

    #[test]
    fn open_errors_no_video_and_bad_format() {
        let cfg = hand_cfg();
        let mut c2 = cfg.clone();
        c2.include_video = false;
        let bytes = build_hand(&c2);
        // build_hand при include_video=false всё равно пишет аудио-поток (первый)
        assert_eq!(open_video_bytes(&bytes, true, false, false, None), Err(AviError::NoVideoStream));
        let mut c3 = cfg.clone();
        c3.video_format = vec![1, 2, 3];
        let bytes3 = build_hand(&c3);
        assert_eq!(open_video_bytes(&bytes3, true, false, false, None), Err(AviError::VideoFrameOpenFailed));
        assert_eq!(AviError::NoVideoStream.message(), "couldn't find a valid video stream.\n");
    }

    fn compressed_cfg(tag: u16, fmt: Vec<u8>) -> HandCfg {
        let mut cfg = hand_cfg();
        cfg.audio_format = fmt;
        cfg.audio_dwlen = 16000;
        cfg.movi = vec![(*b"00db", vec![7]), (*b"01wb", (0u8..16).collect())];
        let _ = tag;
        cfg
    }

    #[test]
    fn compressed_open_identity_and_dest16() {
        let fmt = wave_bytes(2, 1, 8000, 8000, 4, 4);
        let bytes = build_hand(&compressed_cfg(2, fmt));
        let conv = FakeConv { ok16: true, ok8: false };
        let st = open_video_bytes(&bytes, true, false, false, Some(&conv)).unwrap();
        let dest = st.audio_dest_header.unwrap();
        assert_eq!(dest.format_tag, WAVE_FORMAT_PCM);
        assert_eq!(dest.bits_per_sample, 16);
        assert_eq!(dest.avg_bytes_per_sec, 2 * 1 * 8000);
        assert_eq!(dest.block_align, 2);
        assert_eq!(st.audio_bytes_per_sample, 2);
        assert_eq!(st.cpa_blockalign, 4);
        assert_eq!(&st.cpa_dstbuffer[..], &[0, 1, 2, 3]); // блок 0 после двойной конвертации
        let ai = st.get_audio_info().unwrap();
        assert_eq!(ai.width, 2); // сжатое — всегда 16 бит по C
        // без конвертера сжатое аудио отбрасывается (как без USE_VFW)
        let st2 = open_video_bytes(&bytes, true, false, false, None).unwrap();
        assert!(st2.get_audio_info().is_none());
        assert!(st2.active);
        // WMA от.reject даже с конвертером
        let fmt_wma = wave_bytes(WAVE_FORMAT_WMA2, 1, 8000, 8000, 4, 4);
        let bytes_w = build_hand(&compressed_cfg(WAVE_FORMAT_WMA2, fmt_wma));
        let st3 = open_video_bytes(&bytes_w, true, false, false, Some(&conv)).unwrap();
        assert!(st3.get_audio_info().is_none());
    }
    #[test]
    fn mp3_blockalign_and_small_header_drop() {
        let mut fmt = wave_bytes(WAVE_FORMAT_MP3, 2, 44100, 16000, 1, 0);
        fmt.resize(26, 0);
        fmt[24..26].copy_from_slice(&1234u16.to_le_bytes()); // MPEGLAYER3 nBlockSize @24
        let bytes = build_hand(&compressed_cfg(WAVE_FORMAT_MP3, fmt));
        let conv = FakeConv { ok16: true, ok8: true };
        let st = open_video_bytes(&bytes, true, false, false, Some(&conv)).unwrap();
        assert_eq!(st.cpa_blockalign, 1234);
        assert_eq!(acm_block_align(&st.audio_header.unwrap(), &st.audio_format_raw), 1234);
        // заголовок < WAVEFORMATEX (18) -> ACM отказ -> аудио отброшено
        let fmt16 = wave_bytes(2, 1, 8000, 8000, 4, 4)[..16].to_vec();
        let bytes2 = build_hand(&compressed_cfg(2, fmt16));
        let st2 = open_video_bytes(&bytes2, true, false, false, Some(&conv)).unwrap();
        assert!(st2.get_audio_info().is_none());
        assert!(st2.active);
    }

    #[test]
    fn acm_dest_header_formulas_and_fallback8() {
        let src = WaveFormatEx { format_tag: 2, channels: 2, samples_per_sec: 44100,
                                 avg_bytes_per_sec: 9999, block_align: 9, bits_per_sample: 4, cb_size: 12 };
        let d16 = acm_dest_header(&src, 16);
        assert_eq!((d16.format_tag, d16.bits_per_sample, d16.channels, d16.samples_per_sec), (1, 16, 2, 44100));
        assert_eq!(d16.avg_bytes_per_sec, 2 * 2 * 44100);
        assert_eq!(d16.block_align, 4);
        assert_eq!(d16.cb_size, 0);
        let d8 = acm_dest_header(&src, 8);
        assert_eq!((d8.avg_bytes_per_sec, d8.block_align, d8.bits_per_sample), (1 * 2 * 44100, 2, 8));
        // фолбэк: 16 бит недоступны, 8 — да
        let fmt = wave_bytes(2, 1, 8000, 8000, 4, 4);
        let bytes = build_hand(&compressed_cfg(2, fmt));
        let conv = FakeConv { ok16: false, ok8: true };
        let st = open_video_bytes(&bytes, true, false, false, Some(&conv)).unwrap();
        assert_eq!(st.audio_dest_header.unwrap().bits_per_sample, 8);
        assert_eq!(st.audio_bytes_per_sample, 1); // (8>>3)*1
    }

    fn compressed_state() -> (MovieState, FakeConv) {
        let fmt = wave_bytes(2, 1, 8000, 8000, 4, 4);
        let bytes = build_hand(&compressed_cfg(2, fmt));
        let conv = FakeConv { ok16: true, ok8: true };
        let st = open_video_bytes(&bytes, true, false, false, Some(&conv)).unwrap();
        (st, conv)
    }

    #[test]
    fn seek_forward_cheap_and_far_backward() {
        let (mut st, conv) = compressed_state();
        assert!(st.seek_position(6, Some(&conv)));
        assert_eq!((st.cpa_blocknum, st.cpa_blockoffset, st.cpa_blockpos), (1, 4, 2));
        // откат на 100 байт (< 500000) — отказ, состояние не тронуто
        st.cpa_blockoffset = 1000;
        assert!(!st.seek_position(900, Some(&conv)));
        assert_eq!(st.cpa_blockoffset, 1000);
        // далёкий откат — сброс к блоку 0 и движение вперёд
        st.cpa_blocknum = 99;
        st.cpa_blockoffset = 600_000;
        assert!(st.seek_position(10, Some(&conv)));
        assert_eq!((st.cpa_blocknum, st.cpa_blockoffset, st.cpa_blockpos), (2, 8, 2));
        assert_eq!(&st.cpa_dstbuffer[st.cpa_blockpos as usize..], &[10, 11]);
        // без конвертера движение вперёд невозможно
        let (mut st2, _c) = compressed_state();
        assert!(!st2.seek_position(100, None));
    }

    #[test]
    fn seek_empty_blocks_breaker() {
        let fmt = wave_bytes(2, 1, 8000, 8000, 4, 4);
        let bytes = build_hand(&compressed_cfg(2, fmt));
        let conv = EmptyConv;
        let mut st = open_video_bytes(&bytes, true, false, false, Some(&conv)).unwrap();
        assert_eq!(st.cpa_dst_used, 0);
        assert!(!st.seek_position(10, Some(&conv))); // breaker=30 истекает
    }

    #[test]
    fn compressed_chunk_crossing_blocks() {
        let (mut st, conv) = compressed_state();
        let mut out = [0xEEu8; 6];
        assert_eq!(st.get_audio_chunk(&mut out, 6, Some(&conv)), 6);
        assert_eq!(out, [6, 7, 8, 9, 10, 11]);
        let mut out2 = [0xEEu8; 8];
        assert_eq!(st.get_audio_chunk(&mut out2, 12, Some(&conv)), 4);
        assert_eq!(&out2[..4], &[12, 13, 14, 15]);
        assert!(out2[4..].iter().all(|&b| b == 0));
    }

    #[test]
    fn compressed_chunk_beyond_length_zeroed() {
        let (mut st, conv) = compressed_state();
        st.audio_length = 6;
        let mut out = [0xEEu8; 10];
        assert_eq!(st.get_audio_chunk(&mut out, 4, Some(&conv)), 2);
        assert_eq!(&out[..2], &[4, 5]);
        assert!(out[2..].iter().all(|&b| b == 0));
    }

    #[test]
    fn compressed_chunk_seek_catchup_returns_zero() {
        let (mut st, conv) = compressed_state();
        st.cpa_blockoffset = 1000;
        let mut out = [0xEEu8; 4];
        assert_eq!(st.get_audio_chunk(&mut out, 900, Some(&conv)), 0);
        assert!(out.iter().all(|&b| b == 0xEE)); // C возвращает 0, буфер не трогает
    }

    #[test]
    fn writer_exact_bytes() {
        let main = MainAviHeader { total_frames: 1, streams: 1, width: 2, height: 2, ..Default::default() };
        let bmi = BitmapInfoHeader { size: 40, width: 2, height: 2, planes: 1, bit_count: 32,
                                     ..Default::default() };
        let vhead = AviStreamHeader { fcc_type: *b"vids", fcc_handler: *b"MJPG", scale: 1, rate: 25,
                                      length: 1, quality: 0xffffffff,
                                      rc_frame: Rect { left: 0, top: 0, right: 2, bottom: 2 },
                                      ..Default::default() };
        let streams = vec![AviStreamWrite { header: vhead, format: bmi.to_bytes().to_vec() }];
        let chunks: Vec<(FourCc, &[u8])> = vec![(*b"00db", &[1u8, 2, 3][..])];
        let got = write_avi(&main, &streams, &chunks, None);
        // ожидаемое, собранное вручную (размеры посчитаны в комментарии к тесту в SUMMARY):
        // riff=236, файл=244 байта
        let mut main_b = Vec::new();
        for v in [0u32, 0, 0, 0, 1, 0, 1, 0, 2, 2, 0, 0, 0, 0] { p32(&mut main_b, v); }
        let mut strl = t_chunk(b"strh", &stream_header_bytes(b"vids", b"MJPG", 1, 25, 1, (0, 0, 2, 2)));
        strl.extend(t_chunk(b"strf", &bitmap_bytes(2, 2, 32, b"\0\0\0\0", 0)));
        let mut hdrl = t_chunk(b"avih", &main_b);
        hdrl.extend(t_list(b"strl", &strl));
        let mut expect = Vec::new();
        expect.extend_from_slice(b"RIFF"); p32(&mut expect, 236); expect.extend_from_slice(b"AVI ");
        expect.extend(t_list(b"hdrl", &hdrl));
        expect.extend(t_list(b"movi", &t_chunk(b"00db", &[1, 2, 3])));
        assert_eq!(expect.len(), 244);
        assert_eq!(got, expect);
        assert_eq!(&got[0..4], b"RIFF");
        assert_eq!(u32::from_le_bytes([got[4], got[5], got[6], got[7]]), 236);
        assert_eq!(got[got.len() - 1], 0); // паддинг нечётного 00db
    }

    #[test]
    fn writer_parser_roundtrip_open() {
        let main = MainAviHeader { total_frames: 3, streams: 2, width: 320, height: 240,
                                   flags: AVIF_HASINDEX, ..Default::default() };
        let bmi = BitmapInfoHeader { size: 40, width: 320, height: 240, planes: 1, bit_count: 24,
                                     compression: *b"MJPG", ..Default::default() };
        let vh = AviStreamHeader { fcc_type: *b"vids", fcc_handler: *b"MJPG", scale: 1, rate: 25,
                                   length: 3, quality: 0xffffffff,
                                   rc_frame: Rect { left: 0, top: 0, right: 320, bottom: 240 },
                                   ..Default::default() };
        let wf = WaveFormatEx { format_tag: 1, channels: 1, samples_per_sec: 10,
                                avg_bytes_per_sec: 10, block_align: 1, bits_per_sample: 8, cb_size: 0 };
        let ah = AviStreamHeader { fcc_type: *b"auds", scale: 1, rate: 10, length: 100,
                                   ..Default::default() };
        let streams = vec![
            AviStreamWrite { header: vh, format: bmi.to_bytes().to_vec() },
            AviStreamWrite { header: ah, format: wf.to_bytes().to_vec() },
        ];
        let frames: Vec<Vec<u8>> = vec![vec![1, 2], vec![3], vec![4, 5, 6, 7]];
        let audio: Vec<u8> = (0u8..10).collect();
        let chunks: Vec<(FourCc, &[u8])> = vec![
            (make_avickid(*b"db", 0), &frames[0][..]),
            (make_avickid(*b"wb", 1), &audio[..]),
            (make_avickid(*b"db", 0), &frames[1][..]),
            (make_avickid(*b"pc", 0), &[9u8][..]),
            (make_avickid(*b"db", 0), &frames[2][..]),
        ];
        let bytes = write_avi(&main, &streams, &chunks, None);
        let f = parse_avi(&bytes).unwrap();
        assert_eq!(f.riff_size as usize, bytes.len() - 8);
        assert_eq!(f.main_header.unwrap().total_frames, 3);
        assert_eq!(f.data_chunks.len(), 5);
        let st = open_video_bytes(&bytes, true, false, false, None).unwrap();
        assert_eq!(st.video_chunks.len(), 3); // pc-чанк отфильтрован
        assert_eq!(st.video_frames, 3);
        assert_eq!(st.get_video_info().unwrap().duration, 3.0 / 25.0);
        assert_eq!(st.audio_length, 100);
        let mut out = [0u8; 4];
        let mut st2 = st.clone();
        assert_eq!(st2.get_audio_chunk(&mut out, 0, None), 4);
        assert_eq!(out, [0, 1, 2, 3]);
    }

    #[test]
    fn index_chunk_serialization() {
        let e = AviIndexEntry { ckid: *b"00db", flags: AVIIF_KEYFRAME, chunk_offset: 4, chunk_length: 7 };
        let got = avi_index_chunk(&[e]);
        assert_eq!(got, t_chunk(b"idx1", &e.to_bytes()));
        assert_eq!(&got[0..4], b"idx1");
        assert_eq!(u32::from_le_bytes([got[4], got[5], got[6], got[7]]), 16);
    }

    #[test]
    fn load_video_via_source_paths_and_packed() {
        assert_eq!(media_path("intro"), "media/intro.avi");
        assert_eq!(media_path("intro.avi"), "media/intro.avi");
        assert_eq!(media_path("dir.x/intro"), "media/dir.x/intro.avi");
        assert_eq!(default_extension("a/b.c/d", ".avi"), "a/b.c/d.avi");
        let bytes = build_hand(&hand_cfg());
        let mut files = HashMap::new();
        files.insert("media/intro.avi".to_string(), bytes.clone());
        files.insert("media/packed.avi".to_string(), bytes.clone());
        let src = FakeSource { files, packed: HashSet::from(["media/packed.avi".to_string()]) };
        let st = load_video(&src, "intro", true, false, None).unwrap();
        assert!(st.active);
        let st2 = load_video_no_sound(&src, "intro.avi", false).unwrap();
        assert!(st2.get_audio_info().is_none());
        assert_eq!(load_video(&src, "packed", true, false, None), Err(AviError::PackedFile));
        assert_eq!(load_video(&src, "missing", true, false, None), Err(AviError::FileOpen));
    }

    #[test]
    fn close_resets_and_avikit_slots() {
        let bytes = build_hand(&hand_cfg());
        let mut src_files = HashMap::new();
        src_files.insert("media/intro.avi".to_string(), bytes);
        let src = FakeSource { files: src_files, packed: HashSet::new() };
        let mut kit = AviKit::default();
        assert!(!kit.initialize(true)); // -noavi
        assert!(!kit.is_initialized());
        assert_eq!(kit.load_into(0, &src, "intro", true, false, None), Err(AviError::NotInitialized));
        assert!(kit.initialize(false));
        assert!(kit.get_state(0).is_some());
        assert!(kit.get_state(2).is_none());
        assert!(kit.get_state(-1).is_none());
        kit.load_into(1, &src, "intro", true, false, None).unwrap();
        assert!(kit.get_state(1).unwrap().active);
        kit.close(1);
        let s = kit.get_state(1).unwrap();
        assert!(!s.active);
        assert_eq!(s.video_frames, 0);
        assert!(s.audio_header.is_none());
        assert!(!avi_is_active(None));
        assert!(!avi_is_active(Some(s)));
        kit.shutdown();
        assert!(!kit.is_initialized());
        // прямой близнец AVI_CloseVideo на MovieState
        let mut st = open_video_bytes(&build_hand(&hand_cfg()), true, false, false, None).unwrap();
        st.close_video();
        assert_eq!(st, MovieState::default());
    }

    #[test]
    fn error_messages_and_hresult() {
        assert_eq!(avi_open_error_message(AVIERR_BADFORMAT), "corrupt file or unknown format.\n");
        assert_eq!(avi_open_error_message(AVIERR_MEMORY), "insufficient memory to open file.\n");
        assert_eq!(avi_open_error_message(AVIERR_FILEREAD), "disk error reading file.\n");
        assert_eq!(avi_open_error_message(AVIERR_FILEOPEN), "disk error opening file.\n");
        assert_eq!(avi_open_error_message(0x1234), "no handler found (or file not found).\n");
        assert_eq!(AviError::from_hresult(AVIERR_FILEREAD), AviError::FileRead);
        assert_eq!(AviError::from_hresult(AVIERR_FILEOPEN), AviError::FileOpen);
        assert_eq!(AviError::from_hresult(AVIERR_BADFORMAT), AviError::BadFormat);
        assert_eq!(AviError::AudioHeaderTooSmall.message(), "ACM failed to open conversion stream.\n");
        assert_eq!(AviError::UnsupportedAudioCodec(0x161).message(), "ACM does not support this audio codec.\n");
    }

    #[test]
    fn pc_chunks_excluded_from_video_frames() {
        let mut cfg = hand_cfg();
        cfg.movi = vec![
            (*b"00pc", vec![1, 2]),
            (*b"00db", vec![3, 4]),
            (*b"01wb", vec![5]),
        ];
        let bytes = build_hand(&cfg);
        let st = open_video_bytes(&bytes, true, false, false, None).unwrap();
        assert_eq!(st.video_chunks.len(), 1);
        assert_eq!(&st.video_chunks[0][..], &[3, 4]);
    }
}
