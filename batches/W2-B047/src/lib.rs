//! Port of `engine/common/hpak.c` (Xash3D FWGS) — HPAK custom-resource packs.
//!
//! Format (all integers little-endian; structs are the raw C memory image
//! written by `FS_Write(..., sizeof(...))` in the original):
//!
//! ```text
//! hpak_header_t (12 bytes):  ident i32 | version i32 | seek i32
//! lump data blobs ...        (first blob at offset 12 for files we write)
//! seek points at:            count i32 | hpak_dir_t[count]
//! ```
//!
//! `hpak_dir_t` = `resource_t` + `seek i32` + `size i32`. `resource_t` ends
//! with two pointers (`pNext`/`pPrev`); those have no meaning on disk.
//! On a 64-bit build `sizeof(hpak_dir_t) == 152` (seek at 144); a 32-bit
//! build produced 144-byte entries (seek at 136). We *write* the 64-bit
//! layout with zeroed pointer slots (exactly what the current C build on
//! x86_64 emits) and *read* either, auto-detected from the directory size.
//!
//! > `[dedup]` `Resource`, `HpakHeader`, `HpakDir`, `HpakContainer` are
//! > minimal local mirrors of `engine/custom.h:resource_t` and
//! > `engine/common/filesystem.h:hpak_*_t`. Unify with the central types
//! > when integrating; only the byte layout here is load-bearing.
//!
//! FS/network access is behind the local [`PakFileSystem`] / [`ByteStream`]
//! traits. There is no compression in hpak.c. MD5 (needed for every lump
//! checksum) is implemented for real below.

use std::collections::HashMap;
use std::fmt;

// ------------------------------------------------------------------ consts

/// `IDCUSTOMHEADER` — 'HPAK' as a little-endian i32 ('H' is the low byte).
pub const IDCUSTOM_HEADER: u32 = (b'K' as u32) << 24 | (b'A' as u32) << 16 | (b'P' as u32) << 8 | b'H' as u32;
/// `IDCUSTOM_VERSION`.
pub const IDCUSTOM_VERSION: i32 = 1;
/// `MAX_FILES_IN_WAD`.
pub const MAX_FILES_IN_WAD: i32 = 65535;
/// `sizeof(hpak_header_t)`.
pub const HEADER_SIZE: usize = 12;
/// Size of the `resource_t` prefix before the pointer slots (64+4+4+4+1+16+1+32).
pub const RESOURCE_PREFIX_SIZE: usize = 126;
/// `sizeof(hpak_dir_t)` on 64-bit (pointer slots are 8 bytes each).
pub const DIR_ENTRY_SIZE_64: usize = 152;
/// `sizeof(hpak_dir_t)` on 32-bit (pointer slots are 4 bytes each).
pub const DIR_ENTRY_SIZE_32: usize = 144;
/// Offset of `seek` inside a serialized `hpak_dir_t` (64-bit layout).
pub const DIR_SEEK_OFFSET_64: usize = 144;
/// Offset of `seek` inside a serialized `hpak_dir_t` (32-bit layout).
pub const DIR_SEEK_OFFSET_32: usize = 136;
/// `MAX_SYSPATH` == `PATH_MAX` on Linux; chunk size of `HPAK_FileCopy`.
pub const MAX_SYSPATH: usize = 4096;
/// `HPAK_AddLump` accepts only `1024 <= size <= 131072`.
pub const ADD_LUMP_MIN_SIZE: i32 = 1024;
pub const ADD_LUMP_MAX_SIZE: i32 = 131072;
/// `HPAK_Validate` accepts only `1 <= size <= 131071` (the "odd max size").
pub const VALIDATE_MIN_SIZE: i32 = 1;
pub const VALIDATE_MAX_SIZE: i32 = 131071;

/// `resourcetype_t` values (`engine/custom.h`).
pub const T_SOUND: i32 = 0;
pub const T_SKIN: i32 = 1;
pub const T_MODEL: i32 = 2;
pub const T_DECAL: i32 = 3;
pub const T_GENERIC: i32 = 4;
pub const T_EVENTSCRIPT: i32 = 5;
pub const T_WORLD: i32 = 6;

// ------------------------------------------------------------------ errors

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HpakError {
    Truncated { need: usize, got: usize },
    InvalidIdent(u32),
    InvalidVersion(i32),
    /// Directory offset (`hpak_header_t.seek`) is negative / before the header.
    InvalidSeek(i32),
    InvalidCount(i32),
    InvalidLumpSize { index: usize, size: i32 },
    InvalidIndex { index: i32, count: i32 },
    InvalidDownloadSize(i32),
    BadChecksum { index: Option<usize> },
    LumpDataOutOfBounds { index: usize, seek: i32, size: i32, file_len: usize },
    EmptyName,
    /// Caller supplied fewer bytes than `nDownloadSize`.
    SizeMismatch { expected: usize, got: usize },
    Duplicate,
    NotFound,
    /// `HPAK_RemoveLump` refuses to shrink a 1-lump pack (C deletes the file).
    OnlyOneLump,
    UnexpectedEof,
    Io(String),
    Usage(String),
}

impl fmt::Display for HpakError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HpakError::Truncated { need, got } => write!(f, "truncated hpak: need {need} bytes, got {got}"),
            HpakError::InvalidIdent(v) => write!(f, "invalid HPAK ident 0x{v:08x}"),
            HpakError::InvalidVersion(v) => write!(f, "invalid HPAK version {v} (expected {IDCUSTOM_VERSION})"),
            HpakError::InvalidSeek(v) => write!(f, "invalid directory seek {v}"),
            HpakError::InvalidCount(v) => write!(f, "invalid lump count {v}"),
            HpakError::InvalidLumpSize { index, size } => write!(f, "lump {index} has invalid size {size}"),
            HpakError::InvalidIndex { index, count } => write!(f, "lump index {index} does not exist (count {count})"),
            HpakError::InvalidDownloadSize(v) => write!(f, "invalid lump size {v} (expected {ADD_LUMP_MIN_SIZE}..={ADD_LUMP_MAX_SIZE})"),
            HpakError::BadChecksum { index } => match index {
                Some(i) => write!(f, "lump {i} has invalid MD5 checksum"),
                None => write!(f, "bad MD5 checksum"),
            },
            HpakError::LumpDataOutOfBounds { index, seek, size, file_len } => {
                write!(f, "lump {index} data [{seek}..+{size}] outside file of {file_len} bytes")
            }
            HpakError::EmptyName => write!(f, "empty name"),
            HpakError::SizeMismatch { expected, got } => write!(f, "size mismatch: expected {expected}, got {got}"),
            HpakError::Duplicate => write!(f, "lump already present in pack"),
            HpakError::NotFound => write!(f, "lump not found"),
            HpakError::OnlyOneLump => write!(f, "pack has only one lump"),
            HpakError::UnexpectedEof => write!(f, "unexpected end of stream"),
            HpakError::Io(m) => write!(f, "io: {m}"),
            HpakError::Usage(m) => write!(f, "{m}"),
        }
    }
}
impl std::error::Error for HpakError {}

// ------------------------------------------------------------------ types
// [dedup] local mirrors of engine/custom.h + filesystem.h hpak structs.

/// `HPAK_TypeFromIndex`. NB: the C original maps `t_sound` to `"decal"`
/// (almost certainly an upstream bug — `t_decal` also maps to `"decal"`).
/// Preserved verbatim for byte-identical log output.
pub fn type_from_index(ty: i32) -> &'static str {
    match ty {
        T_SOUND => "decal",
        T_SKIN => "skin",
        T_MODEL => "model",
        T_DECAL => "decal",
        T_GENERIC => "generic",
        T_EVENTSCRIPT => "event",
        T_WORLD => "map",
        _ => "generic",
    }
}

/// `resource_t` without the `pNext`/`pPrev` chain pointers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resource {
    pub sz_file_name: [u8; 64],
    pub res_type: i32,
    pub n_index: i32,
    pub n_download_size: i32,
    pub uc_flags: u8,
    pub rguc_md5_hash: [u8; 16],
    pub playernum: u8,
    pub rguc_reserved: [u8; 32],
}

impl Default for Resource {
    fn default() -> Self {
        Resource {
            sz_file_name: [0; 64],
            res_type: 0,
            n_index: 0,
            n_download_size: 0,
            uc_flags: 0,
            rguc_md5_hash: [0; 16],
            playernum: 0,
            rguc_reserved: [0; 32],
        }
    }
}

impl Resource {
    pub fn new(file_name: &str, res_type: i32, n_index: i32, n_download_size: i32, md5_hash: [u8; 16]) -> Self {
        let mut r = Resource { res_type, n_index, n_download_size, rguc_md5_hash: md5_hash, ..Default::default() };
        r.set_file_name(file_name);
        r
    }
    /// `szFileName` up to the first NUL (lossy UTF-8 — C strings are bytes).
    pub fn file_name(&self) -> String {
        let end = self.sz_file_name.iter().position(|&b| b == 0).unwrap_or(64);
        String::from_utf8_lossy(&self.sz_file_name[..end]).into_owned()
    }
    pub fn set_file_name(&mut self, name: &str) {
        self.sz_file_name = [0; 64];
        let b = name.as_bytes();
        let n = b.len().min(64);
        self.sz_file_name[..n].copy_from_slice(&b[..n]);
    }
    fn write_prefix(&self, dst: &mut [u8]) {
        dst[0..64].copy_from_slice(&self.sz_file_name);
        dst[64..68].copy_from_slice(&self.res_type.to_le_bytes());
        dst[68..72].copy_from_slice(&self.n_index.to_le_bytes());
        dst[72..76].copy_from_slice(&self.n_download_size.to_le_bytes());
        dst[76] = self.uc_flags;
        dst[77..93].copy_from_slice(&self.rguc_md5_hash);
        dst[93] = self.playernum;
        dst[94..126].copy_from_slice(&self.rguc_reserved);
    }
    fn read_prefix(src: &[u8]) -> Result<Resource, HpakError> {
        if src.len() < RESOURCE_PREFIX_SIZE {
            return Err(HpakError::Truncated { need: RESOURCE_PREFIX_SIZE, got: src.len() });
        }
        let mut r = Resource::default();
        r.sz_file_name.copy_from_slice(&src[0..64]);
        r.res_type = i32::from_le_bytes(src[64..68].try_into().unwrap());
        r.n_index = i32::from_le_bytes(src[68..72].try_into().unwrap());
        r.n_download_size = i32::from_le_bytes(src[72..76].try_into().unwrap());
        r.uc_flags = src[76];
        r.rguc_md5_hash.copy_from_slice(&src[77..93]);
        r.playernum = src[93];
        r.rguc_reserved.copy_from_slice(&src[94..126]);
        Ok(r)
    }
}

/// `hpak_header_t`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HpakHeader {
    pub ident: u32,
    pub version: i32,
    pub seek: i32,
}
impl Default for HpakHeader {
    fn default() -> Self {
        HpakHeader { ident: IDCUSTOM_HEADER, version: IDCUSTOM_VERSION, seek: 0 }
    }
}
impl HpakHeader {
    pub fn to_bytes(&self) -> [u8; HEADER_SIZE] {
        let mut b = [0u8; HEADER_SIZE];
        b[0..4].copy_from_slice(&self.ident.to_le_bytes());
        b[4..8].copy_from_slice(&self.version.to_le_bytes());
        b[8..12].copy_from_slice(&self.seek.to_le_bytes());
        b
    }
    pub fn parse(bytes: &[u8]) -> Result<HpakHeader, HpakError> {
        if bytes.len() < HEADER_SIZE {
            return Err(HpakError::Truncated { need: HEADER_SIZE, got: bytes.len() });
        }
        Ok(HpakHeader {
            ident: u32::from_le_bytes(bytes[0..4].try_into().unwrap()),
            version: i32::from_le_bytes(bytes[4..8].try_into().unwrap()),
            seek: i32::from_le_bytes(bytes[8..12].try_into().unwrap()),
        })
    }
    fn check(&self) -> Result<(), HpakError> {
        if self.ident != IDCUSTOM_HEADER {
            return Err(HpakError::InvalidIdent(self.ident));
        }
        if self.version != IDCUSTOM_VERSION {
            return Err(HpakError::InvalidVersion(self.version));
        }
        Ok(())
    }
}

/// `hpak_dir_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HpakDir {
    pub resource: Resource,
    pub seek: i32,
    pub size: i32,
}
impl HpakDir {
    /// Serialize using the 64-bit layout (pointer slots zeroed).
    pub fn to_bytes(&self) -> Vec<u8> {
        self.to_bytes_sized(DIR_ENTRY_SIZE_64).expect("64-bit dir size is always valid")
    }
    pub fn to_bytes_sized(&self, entry_size: usize) -> Result<Vec<u8>, HpakError> {
        let seek_off = match entry_size {
            DIR_ENTRY_SIZE_64 => DIR_SEEK_OFFSET_64,
            DIR_ENTRY_SIZE_32 => DIR_SEEK_OFFSET_32,
            other => return Err(HpakError::Io(format!("unsupported dir entry size {other}"))),
        };
        let mut b = vec![0u8; entry_size];
        self.resource.write_prefix(&mut b[0..RESOURCE_PREFIX_SIZE]);
        b[seek_off..seek_off + 4].copy_from_slice(&self.seek.to_le_bytes());
        b[seek_off + 4..seek_off + 8].copy_from_slice(&self.size.to_le_bytes());
        Ok(b)
    }
    pub fn parse(bytes: &[u8], entry_size: usize) -> Result<HpakDir, HpakError> {
        let seek_off = match entry_size {
            DIR_ENTRY_SIZE_64 => DIR_SEEK_OFFSET_64,
            DIR_ENTRY_SIZE_32 => DIR_SEEK_OFFSET_32,
            other => return Err(HpakError::Io(format!("unsupported dir entry size {other}"))),
        };
        if bytes.len() < entry_size {
            return Err(HpakError::Truncated { need: entry_size, got: bytes.len() });
        }
        Ok(HpakDir {
            resource: Resource::read_prefix(&bytes[0..RESOURCE_PREFIX_SIZE])?,
            seek: i32::from_le_bytes(bytes[seek_off..seek_off + 4].try_into().unwrap()),
            size: i32::from_le_bytes(bytes[seek_off + 4..seek_off + 8].try_into().unwrap()),
        })
    }
}

/// `hpak_container_t` (count + variable dirs) as an owned Vec.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HpakContainer {
    pub dirs: Vec<HpakDir>,
}
impl HpakContainer {
    pub fn count(&self) -> i32 {
        self.dirs.len() as i32
    }
}

/// `hpak_t` — one entry of the host queue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueuedLump {
    pub name: String,
    pub resource: Resource,
    pub data: Vec<u8>,
}

// ------------------------------------------------------------------ MD5
// RFC 1321 MD5, implemented (zero deps). Used by every HPAK checksum path.

const MD5_K: [u32; 64] = [
    0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613, 0xfd469501,
    0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193, 0xa679438e, 0x49b40821,
    0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d, 0x02441453, 0xd8a1e681, 0xe7d3fbc8,
    0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed, 0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a,
    0xfffa3942, 0x8771f681, 0x6d9d6122, 0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70,
    0x289b7ec6, 0xeaa127fa, 0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665,
    0xf4292244, 0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
    0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb, 0xeb86d391,
];
const MD5_S: [u32; 64] = [
    7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22,
    5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20,
    4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23,
    6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
];

#[derive(Debug, Clone)]
pub struct Md5 {
    a: u32,
    b: u32,
    c: u32,
    d: u32,
    buf: [u8; 64],
    buf_len: usize,
    total: u64,
}
impl Default for Md5 {
    fn default() -> Self {
        Md5 { a: 0x67452301, b: 0xefcdab89, c: 0x98badcfe, d: 0x10325476, buf: [0; 64], buf_len: 0, total: 0 }
    }
}
impl Md5 {
    pub fn new() -> Self {
        Self::default()
    }
    fn compress(&mut self, block: &[u8; 64]) {
        let mut m = [0u32; 16];
        for i in 0..16 {
            m[i] = u32::from_le_bytes(block[i * 4..i * 4 + 4].try_into().unwrap());
        }
        let (mut a, mut b, mut c, mut d) = (self.a, self.b, self.c, self.d);
        for i in 0..64 {
            let (f, g) = match i / 16 {
                0 => ((b & c) | (!b & d), i),
                1 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                2 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let tmp = f.wrapping_add(a).wrapping_add(MD5_K[i]).wrapping_add(m[g]);
            a = d;
            d = c;
            c = b;
            b = b.wrapping_add(tmp.rotate_left(MD5_S[i]));
        }
        self.a = self.a.wrapping_add(a);
        self.b = self.b.wrapping_add(b);
        self.c = self.c.wrapping_add(c);
        self.d = self.d.wrapping_add(d);
    }
    pub fn update(&mut self, mut data: &[u8]) {
        self.total = self.total.wrapping_add(data.len() as u64);
        if self.buf_len > 0 {
            let take = (64 - self.buf_len).min(data.len());
            self.buf[self.buf_len..self.buf_len + take].copy_from_slice(&data[..take]);
            self.buf_len += take;
            data = &data[take..];
            if self.buf_len == 64 {
                let block = self.buf;
                self.compress(&block);
                self.buf_len = 0;
            }
        }
        while data.len() >= 64 {
            let mut block = [0u8; 64];
            block.copy_from_slice(&data[..64]);
            self.compress(&block);
            data = &data[64..];
        }
        if !data.is_empty() {
            self.buf[..data.len()].copy_from_slice(data);
            self.buf_len = data.len();
        }
    }
    pub fn finalize(mut self) -> [u8; 16] {
        let bit_len = self.total.wrapping_mul(8);
        let pad_len = if self.buf_len < 56 { 56 - self.buf_len } else { 120 - self.buf_len };
        let mut pad = vec![0u8; pad_len];
        pad[0] = 0x80;
        // update() would also bump total, but finalize only needs the padding.
        self.update(&pad);
        self.update(&bit_len.to_le_bytes());
        let mut out = [0u8; 16];
        out[0..4].copy_from_slice(&self.a.to_le_bytes());
        out[4..8].copy_from_slice(&self.b.to_le_bytes());
        out[8..12].copy_from_slice(&self.c.to_le_bytes());
        out[12..16].copy_from_slice(&self.d.to_le_bytes());
        out
    }
}
pub fn md5_bytes(data: &[u8]) -> [u8; 16] {
    let mut h = Md5::new();
    h.update(data);
    h.finalize()
}

// ---------------------------------------------------------- byte streams

/// Local byte-stream abstraction replacing `file_t*` + `FS_Read/Write/Seek`.
/// `[dedup]` unify with the central FS layer when integrating.
pub trait ByteStream {
    fn read(&mut self, buf: &mut [u8]) -> Result<usize, HpakError>;
    fn write(&mut self, data: &[u8]) -> Result<(), HpakError>;
    fn seek(&mut self, pos: u64) -> Result<(), HpakError>;
    fn tell(&self) -> u64;
    fn read_exact(&mut self, buf: &mut [u8]) -> Result<(), HpakError> {
        let mut filled = 0;
        while filled < buf.len() {
            let n = self.read(&mut buf[filled..])?;
            if n == 0 {
                return Err(HpakError::UnexpectedEof);
            }
            filled += n;
        }
        Ok(())
    }
}

/// Read-only cursor over a byte slice.
#[derive(Debug, Clone)]
pub struct SliceStream<'a> {
    pub data: &'a [u8],
    pub pos: u64,
}
impl<'a> SliceStream<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        SliceStream { data, pos: 0 }
    }
}
impl ByteStream for SliceStream<'_> {
    fn read(&mut self, buf: &mut [u8]) -> Result<usize, HpakError> {
        let start = self.pos as usize;
        if start >= self.data.len() {
            return Ok(0);
        }
        let n = buf.len().min(self.data.len() - start);
        buf[..n].copy_from_slice(&self.data[start..start + n]);
        self.pos += n as u64;
        Ok(n)
    }
    fn write(&mut self, _data: &[u8]) -> Result<(), HpakError> {
        Err(HpakError::Io("SliceStream is read-only".into()))
    }
    fn seek(&mut self, pos: u64) -> Result<(), HpakError> {
        self.pos = pos;
        Ok(())
    }
    fn tell(&self) -> u64 {
        self.pos
    }
}

/// In-memory seekable/readable byte buffer (stand-in for a `file_t*`).
#[derive(Debug, Clone, Default)]
pub struct VecStream {
    pub data: Vec<u8>,
    pub pos: u64,
}
impl VecStream {
    pub fn new(data: Vec<u8>) -> Self {
        VecStream { data, pos: 0 }
    }
}
impl ByteStream for VecStream {
    fn read(&mut self, buf: &mut [u8]) -> Result<usize, HpakError> {
        let start = self.pos as usize;
        if start >= self.data.len() {
            return Ok(0);
        }
        let n = buf.len().min(self.data.len() - start);
        buf[..n].copy_from_slice(&self.data[start..start + n]);
        self.pos += n as u64;
        Ok(n)
    }
    fn write(&mut self, data: &[u8]) -> Result<(), HpakError> {
        let start = self.pos as usize;
        if start > self.data.len() {
            self.data.resize(start, 0);
        }
        let end = start + data.len();
        if end > self.data.len() {
            self.data.resize(end, 0);
        }
        self.data[start..end].copy_from_slice(data);
        self.pos = end as u64;
        Ok(())
    }
    fn seek(&mut self, pos: u64) -> Result<(), HpakError> {
        self.pos = pos;
        Ok(())
    }
    fn tell(&self) -> u64 {
        self.pos
    }
}

/// `HPAK_FileCopy`: copy `file_size` bytes in `MAX_SYSPATH` chunks.
pub fn file_copy<S: ByteStream, D: ByteStream>(dst: &mut D, src: &mut S, mut file_size: i64) -> Result<(), HpakError> {
    let mut buf = vec![0u8; MAX_SYSPATH];
    while file_size > 0 {
        let size = (file_size as usize).min(MAX_SYSPATH);
        src.read_exact(&mut buf[..size])?;
        dst.write(&buf[..size])?;
        file_size -= size as i64;
    }
    Ok(())
}

// ------------------------------------------------------------- filesystem

/// Local FS abstraction replacing `FS_Open/Read/Write/Delete/Rename/FileSize`.
/// `[dedup]` unify with the central filesystem when integrating.
pub trait PakFileSystem {
    /// `None` == file does not exist (C `FS_Open` returning NULL).
    fn read_file(&mut self, path: &str) -> Option<Vec<u8>>;
    fn write_file(&mut self, path: &str, data: &[u8]) -> Result<(), HpakError>;
    fn delete_file(&mut self, path: &str) -> Result<(), HpakError>;
    fn rename_file(&mut self, from: &str, to: &str) -> Result<(), HpakError>;
    fn file_size(&mut self, path: &str) -> Option<u64> {
        self.read_file(path).map(|v| v.len() as u64)
    }
}

/// HashMap-backed [`PakFileSystem`] (tests / embedding without a real FS).
#[derive(Debug, Clone, Default)]
pub struct MemoryFs {
    pub files: HashMap<String, Vec<u8>>,
}
impl MemoryFs {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn insert(&mut self, path: &str, data: Vec<u8>) {
        self.files.insert(path.to_string(), data);
    }
}
impl PakFileSystem for MemoryFs {
    fn read_file(&mut self, path: &str) -> Option<Vec<u8>> {
        self.files.get(path).cloned()
    }
    fn write_file(&mut self, path: &str, data: &[u8]) -> Result<(), HpakError> {
        self.files.insert(path.to_string(), data.to_vec());
        Ok(())
    }
    fn delete_file(&mut self, path: &str) -> Result<(), HpakError> {
        self.files.remove(path);
        Ok(())
    }
    fn rename_file(&mut self, from: &str, to: &str) -> Result<(), HpakError> {
        match self.files.remove(from) {
            Some(data) => {
                self.files.insert(to.to_string(), data);
                Ok(())
            }
            None => Err(HpakError::NotFound),
        }
    }
    fn file_size(&mut self, path: &str) -> Option<u64> {
        self.files.get(path).map(|v| v.len() as u64)
    }
}

/// `FS_StripExtension` equivalent: drop the last `.ext` after the last
/// path separator (`/` or `\` or `:`). Edge-case quirks of the C loop
/// (e.g. a leading dot) are not reproduced.
pub fn strip_extension(path: &str) -> String {
    let sep = path.rfind(['/', '\\', ':']).map(|i| i + 1).unwrap_or(0);
    match path[sep..].rfind('.') {
        Some(rel) if rel > 0 => path[..sep + rel].to_string(),
        _ => path.to_string(),
    }
}

/// `FS_StripExtension` + `FS_DefaultExtension(ext)`: always ends in `ext`.
pub fn pak_name(filename: &str, ext: &str) -> String {
    format!("{}{}", strip_extension(filename), ext)
}

// --------------------------------------------------------------- parsing

/// A fully parsed pack. Owns a copy of the source bytes for lump access.
#[derive(Debug, Clone)]
pub struct ParsedHpak {
    pub header: HpakHeader,
    pub dirs: Vec<HpakDir>,
    /// Directory entry size detected in this file (152 or 144).
    pub entry_size: usize,
    raw: Vec<u8>,
}
impl ParsedHpak {
    pub fn count(&self) -> i32 {
        self.dirs.len() as i32
    }
    pub fn container(&self) -> HpakContainer {
        HpakContainer { dirs: self.dirs.clone() }
    }
    /// `HPAK_FindResource` by MD5.
    pub fn find_dir(&self, hash: &[u8; 16]) -> Option<&HpakDir> {
        self.dirs.iter().find(|d| &d.resource.rguc_md5_hash == hash)
    }
    pub fn resource_for_hash(&self, hash: &[u8; 16]) -> Option<&Resource> {
        self.find_dir(hash).map(|d| &d.resource)
    }
    /// `HPAK_ResourceForIndex` is 1-based in C.
    pub fn resource_for_index(&self, index: i32) -> Result<&Resource, HpakError> {
        if index < 1 || index > self.count() {
            return Err(HpakError::InvalidIndex { index, count: self.count() });
        }
        Ok(&self.dirs[(index - 1) as usize].resource)
    }
    /// Bounds-checked lump bytes (C `FS_Seek`+`FS_Read` had no checks).
    pub fn lump_data(&self, dir: &HpakDir) -> Result<&[u8], HpakError> {
        let index = self.dirs.iter().position(|d| std::ptr::eq(d, dir)).unwrap_or(usize::MAX);
        self.lump_data_at(index, dir)
    }
    pub fn lump_data_at(&self, index: usize, dir: &HpakDir) -> Result<&[u8], HpakError> {
        if dir.seek < 0 || dir.size < 0 {
            return Err(HpakError::LumpDataOutOfBounds { index, seek: dir.seek, size: dir.size, file_len: self.raw.len() });
        }
        let start = dir.seek as usize;
        let end = start.checked_add(dir.size as usize).unwrap_or(usize::MAX);
        if end > self.raw.len() {
            return Err(HpakError::LumpDataOutOfBounds { index, seek: dir.seek, size: dir.size, file_len: self.raw.len() });
        }
        Ok(&self.raw[start..end])
    }
    pub fn data_for_hash(&self, hash: &[u8; 16]) -> Option<Result<&[u8], HpakError>> {
        let idx = self.dirs.iter().position(|d| &d.resource.rguc_md5_hash == hash)?;
        let dir = &self.dirs[idx];
        Some(self.lump_data_at(idx, dir))
    }
}

/// Parse + validate header/count, auto-detecting the dir entry size.
/// Lump sizes/offsets are *not* validated here (matching C); see
/// [`validate_detailed`]. Trailing bytes after the directory are tolerated.
pub fn parse_hpak(bytes: &[u8]) -> Result<ParsedHpak, HpakError> {
    let header = HpakHeader::parse(bytes)?;
    header.check()?;
    if header.seek < HEADER_SIZE as i32 {
        return Err(HpakError::InvalidSeek(header.seek));
    }
    let doff = header.seek as usize;
    if doff + 4 > bytes.len() {
        return Err(HpakError::Truncated { need: doff + 4, got: bytes.len() });
    }
    let count = i32::from_le_bytes(bytes[doff..doff + 4].try_into().unwrap());
    if count < 1 || count > MAX_FILES_IN_WAD {
        return Err(HpakError::InvalidCount(count));
    }
    let dir_start = doff + 4;
    let remaining = bytes.len() - dir_start;
    let n = count as usize;
    // Prefer an exact fit, then a fitting 64-bit directory, then 32-bit.
    let entry_size = if remaining == n * DIR_ENTRY_SIZE_64 {
        DIR_ENTRY_SIZE_64
    } else if remaining == n * DIR_ENTRY_SIZE_32 {
        DIR_ENTRY_SIZE_32
    } else if remaining >= n * DIR_ENTRY_SIZE_64 {
        DIR_ENTRY_SIZE_64
    } else if remaining >= n * DIR_ENTRY_SIZE_32 {
        DIR_ENTRY_SIZE_32
    } else {
        return Err(HpakError::Truncated { need: dir_start + n * DIR_ENTRY_SIZE_32, got: bytes.len() });
    };
    let mut dirs = Vec::with_capacity(n);
    for i in 0..n {
        let off = dir_start + i * entry_size;
        dirs.push(HpakDir::parse(&bytes[off..off + entry_size], entry_size)?);
    }
    Ok(ParsedHpak { header, dirs, entry_size, raw: bytes.to_vec() })
}

/// `HPAK_FindResource` over a container.
pub fn find_resource<'a>(container: &'a HpakContainer, hash: &[u8; 16]) -> Option<&'a Resource> {
    container.dirs.iter().find(|d| &d.resource.rguc_md5_hash == hash).map(|d| &d.resource)
}

// ------------------------------------------------------------ validation

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LumpReport {
    pub index: usize,
    pub resource: Resource,
    pub size: i32,
    pub checksum_ok: bool,
}

fn validate_internal(bytes: &[u8]) -> Result<Vec<LumpReport>, HpakError> {
    let parsed = parse_hpak(bytes)?;
    let mut out = Vec::with_capacity(parsed.dirs.len());
    for (i, dir) in parsed.dirs.iter().enumerate() {
        if dir.size < VALIDATE_MIN_SIZE || dir.size > VALIDATE_MAX_SIZE {
            return Err(HpakError::InvalidLumpSize { index: i, size: dir.size });
        }
        let data = parsed.lump_data_at(i, dir)?;
        let ok = md5_bytes(data) == dir.resource.rguc_md5_hash;
        out.push(LumpReport { index: i, resource: dir.resource.clone(), size: dir.size, checksum_ok: ok });
    }
    Ok(out)
}

/// Non-quiet `HPAK_Validate` semantics: collect a per-lump report
/// (a bad checksum does not abort; structural errors do).
pub fn validate_detailed(bytes: &[u8]) -> Result<Vec<LumpReport>, HpakError> {
    validate_internal(bytes)
}

/// `HPAK_Validate(filename, quiet)` over raw bytes.
/// `quiet == true`: the first bad checksum is an `Err` (C returns false).
/// `quiet == false`: bad checksums are only reported in the detailed
/// results and C still returns true — preserved here as `Ok(true)`.
pub fn validate_hpak(bytes: &[u8], quiet: bool) -> Result<bool, HpakError> {
    let report = validate_internal(bytes)?;
    if quiet {
        if let Some(bad) = report.iter().find(|r| !r.checksum_ok) {
            return Err(HpakError::BadChecksum { index: Some(bad.index) });
        }
    }
    Ok(true)
}

// ------------------------------------------------------------ building

/// Serialize a whole pack: header, lump blobs in order, count, directory.
/// `seek`/`size` of every dir are (re)computed from the blob lengths;
/// the 64-bit dir layout is written. Equivalent to `HPAK_CreatePak` for a
/// single lump and to the rebuilds in Add/RemoveLump for many.
pub fn build_hpak(entries: &[(Resource, Vec<u8>)]) -> Result<Vec<u8>, HpakError> {
    if entries.is_empty() || entries.len() > MAX_FILES_IN_WAD as usize {
        return Err(HpakError::InvalidCount(entries.len() as i32));
    }
    let mut dirs: Vec<HpakDir> = Vec::with_capacity(entries.len());
    let mut out: Vec<u8> = vec![0u8; HEADER_SIZE];
    for (resource, data) in entries {
        let seek = out.len();
        if data.len() > i32::MAX as usize || seek > i32::MAX as usize {
            return Err(HpakError::Io("pack too large".into()));
        }
        dirs.push(HpakDir { resource: resource.clone(), seek: seek as i32, size: data.len() as i32 });
        out.extend_from_slice(data);
    }
    let dir_offset = out.len() as i32;
    out.extend_from_slice(&(entries.len() as i32).to_le_bytes());
    for d in &dirs {
        out.extend_from_slice(&d.to_bytes());
    }
    let header = HpakHeader { ident: IDCUSTOM_HEADER, version: IDCUSTOM_VERSION, seek: dir_offset };
    out[0..HEADER_SIZE].copy_from_slice(&header.to_bytes());
    Ok(out)
}

/// Take exactly `n_download_size` bytes (C copies that many from the source).
fn take_download<'a>(resource: &Resource, data: &'a [u8]) -> Result<&'a [u8], HpakError> {
    if resource.n_download_size < 0 {
        return Err(HpakError::InvalidDownloadSize(resource.n_download_size));
    }
    let n = resource.n_download_size as usize;
    if data.len() < n {
        return Err(HpakError::SizeMismatch { expected: n, got: data.len() });
    }
    Ok(&data[..n])
}

/// `HPAK_CreatePak` over memory: MD5 must match `resource.rguc_md5_hash`.
/// (C has no size bounds here; those live in AddLump/Validate.)
pub fn create_pak_bytes(resource: &Resource, data: &[u8]) -> Result<Vec<u8>, HpakError> {
    let slice = take_download(resource, data)?;
    if md5_bytes(slice) != resource.rguc_md5_hash {
        return Err(HpakError::BadChecksum { index: None });
    }
    build_hpak(&[(resource.clone(), slice.to_vec())])
}

/// `HPAK_CreatePak` from a stream: hash the lump, restore the position
/// (C `FS_Tell`/`FS_Seek` dance), then serialize from the buffered bytes.
pub fn create_pak_from_stream<S: ByteStream>(resource: &Resource, src: &mut S) -> Result<Vec<u8>, HpakError> {
    if resource.n_download_size < 0 {
        return Err(HpakError::InvalidDownloadSize(resource.n_download_size));
    }
    let saved = src.tell();
    let mut data = vec![0u8; resource.n_download_size as usize];
    let r = src.read_exact(&mut data);
    let _ = src.seek(saved);
    r?;
    create_pak_bytes(resource, &data)
}

/// `HPAK_AddLump` over memory (`add_to_queue == false` path).
///
/// Deviations from the C text, which is memory-corrupt there (see
/// SUMMARY.md): `Q_memcpy(..., hpak1.count)` copies *count bytes*, the new
/// entry is written into `hpak1` instead of `hpak2`, the written count is
/// not incremented, and a duplicate falls through into use-after-free.
/// Here: insert sorted by MD5 (`memcmp` order, after the last smaller hash —
/// the C intent), count+1, [`HpakError::Duplicate`] on an existing hash.
pub fn add_lump_bytes(existing: Option<&[u8]>, resource: &Resource, data: &[u8]) -> Result<Vec<u8>, HpakError> {
    if resource.n_download_size < ADD_LUMP_MIN_SIZE || resource.n_download_size > ADD_LUMP_MAX_SIZE {
        return Err(HpakError::InvalidDownloadSize(resource.n_download_size));
    }
    let slice = take_download(resource, data)?;
    if md5_bytes(slice) != resource.rguc_md5_hash {
        return Err(HpakError::BadChecksum { index: None });
    }
    let Some(bytes) = existing else {
        return build_hpak(&[(resource.clone(), slice.to_vec())]);
    };
    let parsed = parse_hpak(bytes)?;
    if parsed.find_dir(&resource.rguc_md5_hash).is_some() {
        return Err(HpakError::Duplicate);
    }
    if parsed.count() >= MAX_FILES_IN_WAD {
        return Err(HpakError::InvalidCount(parsed.count() + 1));
    }
    let mut entries: Vec<(Resource, Vec<u8>)> = Vec::with_capacity(parsed.dirs.len() + 1);
    for (i, d) in parsed.dirs.iter().enumerate() {
        entries.push((d.resource.clone(), parsed.lump_data_at(i, d)?.to_vec()));
    }
    // First existing hash strictly greater than the new one (upper bound).
    let pos = entries.iter().position(|(r, _)| r.rguc_md5_hash > resource.rguc_md5_hash).unwrap_or(entries.len());
    entries.insert(pos, (resource.clone(), slice.to_vec()));
    build_hpak(&entries)
}

/// `HPAK_RemoveLump` over memory. Fixes the C bug at `hpak.c:838`
/// (`dirs[j].seek` used instead of `dirs[i].seek` when copying the kept
/// lumps). A 1-lump pack yields [`HpakError::OnlyOneLump`]; the FS wrapper
/// turns that into deleting the file, as C does.
pub fn remove_lump_bytes(bytes: &[u8], hash: &[u8; 16]) -> Result<Vec<u8>, HpakError> {
    let parsed = parse_hpak(bytes)?;
    if parsed.dirs.len() == 1 {
        return Err(HpakError::OnlyOneLump);
    }
    if parsed.find_dir(hash).is_none() {
        return Err(HpakError::NotFound);
    }
    let mut entries = Vec::with_capacity(parsed.dirs.len() - 1);
    for (i, d) in parsed.dirs.iter().enumerate() {
        if &d.resource.rguc_md5_hash == hash {
            continue;
        }
        entries.push((d.resource.clone(), parsed.lump_data_at(i, d)?.to_vec()));
    }
    build_hpak(&entries)
}

/// `HPAK_ResourceForHash` over raw bytes (queue lookup lives in [`HpakHost`]).
pub fn resource_for_hash_bytes(bytes: &[u8], hash: &[u8; 16]) -> Result<Option<Resource>, HpakError> {
    Ok(parse_hpak(bytes)?.resource_for_hash(hash).cloned())
}

/// `HPAK_ResourceForIndex` (1-based) over raw bytes.
pub fn resource_for_index_bytes(bytes: &[u8], index: i32) -> Result<Resource, HpakError> {
    Ok(parse_hpak(bytes)?.resource_for_index(index)?.clone())
}

/// `HPAK_GetDataPointer` over raw bytes; `Ok(None)` == not in pack.
pub fn get_data_bytes(bytes: &[u8], hash: &[u8; 16]) -> Result<Option<Vec<u8>>, HpakError> {
    let parsed = parse_hpak(bytes)?;
    match parsed.data_for_hash(hash) {
        Some(r) => Ok(Some(r?.to_vec())),
        None => Ok(None),
    }
}

// ------------------------------------------------------------------- host

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoveOutcome {
    Removed,
    DeletedWholePak,
}

/// Owns the state the C file keeps in globals: `hpak_queue` (`Vec` here,
/// newest last; flushed newest-first like the C linked list) and the
/// `hpk_maxsize` cvar value (0 == unlimited).
#[derive(Debug, Clone, Default)]
pub struct HpakHost {
    pub queue: Vec<QueuedLump>,
    pub hpk_maxsize: i64,
}

impl HpakHost {
    pub fn new() -> Self {
        Self::default()
    }

    /// `HPAK_Init` command table (names + descriptions, verbatim).
    pub fn command_table() -> [(&'static str, &'static str); 4] {
        [
            ("hpklist", "list all files in specified HPK-file"),
            ("hpkremove", "remove specified file from HPK-file"),
            ("hpkval", "validate specified HPK-file"),
            ("hpkextract", "extract all lumps from specified HPK-file"),
        ]
    }

    // ---- queue (HPAK_AddToQueue / HPAK_FlushHostQueue)

    /// `HPAK_AddToQueue(name, res, data, NULL)`: copies `nDownloadSize` bytes.
    pub fn add_to_queue(&mut self, name: &str, resource: &Resource, data: &[u8]) -> Result<(), HpakError> {
        if name.is_empty() {
            return Err(HpakError::EmptyName);
        }
        let slice = take_download(resource, data)?;
        self.queue.push(QueuedLump { name: name.to_string(), resource: resource.clone(), data: slice.to_vec() });
        Ok(())
    }

    /// `HPAK_AddToQueue` with a `file_t*` source: reads sequentially from
    /// the current position (C does not restore it on this path).
    pub fn add_to_queue_from_stream<S: ByteStream>(
        &mut self,
        name: &str,
        resource: &Resource,
        src: &mut S,
    ) -> Result<(), HpakError> {
        if name.is_empty() {
            return Err(HpakError::EmptyName);
        }
        if resource.n_download_size < 0 {
            return Err(HpakError::InvalidDownloadSize(resource.n_download_size));
        }
        let mut data = vec![0u8; resource.n_download_size as usize];
        src.read_exact(&mut data)?;
        self.queue.push(QueuedLump { name: name.to_string(), resource: resource.clone(), data });
        Ok(())
    }

    /// `HPAK_FlushHostQueue`: drain newest-first through AddLump.
    /// C logs per-lump failures and continues; we process all entries and
    /// return the first error encountered (the queue is drained either way).
    pub fn flush_host_queue(&mut self, fs: &mut dyn PakFileSystem) -> Result<(), HpakError> {
        let pending: Vec<QueuedLump> = std::mem::take(&mut self.queue);
        let mut first_err: Option<HpakError> = None;
        for lump in pending.into_iter().rev() {
            if let Err(e) = self.add_lump_to_fs(fs, false, &lump.name, &lump.resource, &lump.data) {
                if first_err.is_none() {
                    first_err = Some(e);
                }
            }
        }
        match first_err {
            Some(e) => Err(e),
            None => Ok(()),
        }
    }

    // ---- add lump (HPAK_AddLump)

    /// `HPAK_AddLump(add_to_queue, name, DirEnt, data, f)` over memory/FS.
    #[allow(clippy::too_many_arguments)]
    pub fn add_lump_to_fs(
        &mut self,
        fs: &mut dyn PakFileSystem,
        add_to_queue: bool,
        name: &str,
        resource: &Resource,
        data: &[u8],
    ) -> Result<(), HpakError> {
        if name.is_empty() {
            return Err(HpakError::EmptyName);
        }
        // C order: size bounds, then MD5, then queue-or-file.
        if resource.n_download_size < ADD_LUMP_MIN_SIZE || resource.n_download_size > ADD_LUMP_MAX_SIZE {
            return Err(HpakError::InvalidDownloadSize(resource.n_download_size));
        }
        let slice = take_download(resource, data)?;
        if md5_bytes(slice) != resource.rguc_md5_hash {
            return Err(HpakError::BadChecksum { index: None });
        }
        if add_to_queue {
            return self.add_to_queue(name, resource, slice);
        }
        let pakname = pak_name(name, ".hpk");
        match fs.read_file(&pakname) {
            None => {
                let bytes = build_hpak(&[(resource.clone(), slice.to_vec())])?;
                fs.write_file(&pakname, &bytes)
            }
            Some(existing) => {
                let bytes = add_lump_bytes(Some(&existing), resource, slice)?;
                write_via_hp2(fs, &pakname, &bytes)
            }
        }
    }

    /// `HPAK_AddLump` with a stream source: hash from the current position,
    /// then seek back (the C `FS_Tell`/`FS_Seek` pattern), then proceed.
    pub fn add_lump_from_stream<S: ByteStream>(
        &mut self,
        fs: &mut dyn PakFileSystem,
        add_to_queue: bool,
        name: &str,
        resource: &Resource,
        src: &mut S,
    ) -> Result<(), HpakError> {
        if resource.n_download_size < 0 {
            return Err(HpakError::InvalidDownloadSize(resource.n_download_size));
        }
        let saved = src.tell();
        let mut data = vec![0u8; resource.n_download_size as usize];
        let r = src.read_exact(&mut data);
        let _ = src.seek(saved);
        r?;
        self.add_lump_to_fs(fs, add_to_queue, name, resource, &data)
    }

    // ---- validate / integrity / size

    /// `HPAK_Validate` / `HPAK_ValidatePak`. Missing file or empty name is
    /// `Ok(true)` in C (not an error); `quiet` flushes the host queue first.
    pub fn validate_pak_fs(
        &mut self,
        fs: &mut dyn PakFileSystem,
        filename: &str,
        quiet: bool,
    ) -> Result<bool, HpakError> {
        if quiet {
            self.flush_host_queue(fs)?;
        }
        if filename.is_empty() {
            return Ok(true);
        }
        let pakname = pak_name(filename, ".hpk");
        match fs.read_file(&pakname) {
            None => Ok(true),
            Some(bytes) => validate_hpak(&bytes, quiet),
        }
    }

    /// `HPAK_CheckIntegrity` (always the quiet validating path).
    pub fn check_integrity(&mut self, fs: &mut dyn PakFileSystem, filename: &str) -> Result<bool, HpakError> {
        if filename.is_empty() {
            return Ok(true);
        }
        let pakname = pak_name(filename, ".hpk");
        self.validate_pak_fs(fs, &pakname, true)
    }

    /// `HPAK_CheckSize`: `Ok(true)` == over `hpk_maxsize` (in megas, x1e6).
    pub fn check_size(&mut self, fs: &mut dyn PakFileSystem, filename: &str) -> Result<bool, HpakError> {
        if self.hpk_maxsize <= 0 || filename.is_empty() {
            return Ok(false);
        }
        let pakname = pak_name(filename, ".hpk");
        let limit = (self.hpk_maxsize as u64).saturating_mul(1_000_000);
        Ok(fs.file_size(&pakname).map(|s| s > limit).unwrap_or(false))
    }

    // ---- lookups (queue first, then file — as in C)

    /// `HPAK_ResourceForHash`.
    pub fn resource_for_hash_fs(
        &self,
        fs: &mut dyn PakFileSystem,
        filename: &str,
        hash: &[u8; 16],
    ) -> Result<Option<Resource>, HpakError> {
        if filename.is_empty() {
            return Ok(None);
        }
        for q in self.queue.iter().rev() {
            if q.name.eq_ignore_ascii_case(filename) && &q.resource.rguc_md5_hash == hash {
                return Ok(Some(q.resource.clone()));
            }
        }
        let pakname = pak_name(filename, ".hpk");
        match fs.read_file(&pakname) {
            None => Ok(None),
            Some(bytes) => resource_for_hash_bytes(&bytes, hash),
        }
    }

    /// `HPAK_ResourceForIndex` (1-based). C dereferences a NULL file handle
    /// when the pack is missing; we return `Ok(None)`.
    pub fn resource_for_index_fs(
        &self,
        fs: &mut dyn PakFileSystem,
        filename: &str,
        index: i32,
    ) -> Result<Option<Resource>, HpakError> {
        if filename.is_empty() {
            return Ok(None);
        }
        let pakname = pak_name(filename, ".hpk");
        match fs.read_file(&pakname) {
            None => Ok(None),
            Some(bytes) => Ok(Some(resource_for_index_bytes(&bytes, index)?)),
        }
    }

    /// `HPAK_GetDataPointer`: queue copy wins over the file (C order).
    pub fn get_data_pointer_fs(
        &self,
        fs: &mut dyn PakFileSystem,
        filename: &str,
        resource: &Resource,
    ) -> Result<Option<Vec<u8>>, HpakError> {
        if filename.is_empty() {
            return Ok(None);
        }
        for q in self.queue.iter().rev() {
            if q.name.eq_ignore_ascii_case(filename) && q.resource.rguc_md5_hash == resource.rguc_md5_hash {
                return Ok(Some(q.data.clone()));
            }
        }
        let pakname = pak_name(filename, ".hpk");
        match fs.read_file(&pakname) {
            None => Ok(None),
            Some(bytes) => get_data_bytes(&bytes, &resource.rguc_md5_hash),
        }
    }

    // ---- remove (HPAK_RemoveLump)

    /// Flush queue, drop the lump, replace the pack via `.hp2`.
    /// 1-lump pack: the file is deleted (C deletes both temp and pack).
    pub fn remove_lump_fs(
        &mut self,
        fs: &mut dyn PakFileSystem,
        name: &str,
        hash: &[u8; 16],
    ) -> Result<RemoveOutcome, HpakError> {
        if name.is_empty() {
            return Err(HpakError::EmptyName);
        }
        self.flush_host_queue(fs)?;
        let read_path = pak_name(name, ".hpk");
        let bytes = fs.read_file(&read_path).ok_or(HpakError::NotFound)?;
        match remove_lump_bytes(&bytes, hash) {
            Ok(new_bytes) => {
                let save_path = pak_name(&read_path, ".hp2");
                fs.write_file(&save_path, &new_bytes)?;
                fs.delete_file(&read_path)?;
                fs.rename_file(&save_path, &read_path)?;
                Ok(RemoveOutcome::Removed)
            }
            Err(HpakError::OnlyOneLump) => {
                fs.delete_file(&read_path)?;
                Ok(RemoveOutcome::DeletedWholePak)
            }
            // Parse/checksum errors leave the original untouched; C only
            // had to delete the temp .hp2, which we never created.
            Err(e) => Err(e),
        }
    }

    // ---- console commands (HPAK_Init / *_f)

    /// `HPAK_List_f` — `// TODO: implement` in C; kept as a no-op stub.
    pub fn list_f(&self) {}
    /// `HPAK_Extract_f` — `// TODO: implement` in C; kept as a no-op stub.
    pub fn extract_f(&self) {}
    /// `HPAK_Remove_f` — `// TODO: implement` in C; kept as a no-op stub.
    pub fn remove_f(&self) {}

    /// `HPAK_Validate_f`: `hpkval <filename>` (non-quiet validation).
    /// `args` excludes the command name; `Err(Usage)` mirrors the C message.
    pub fn validate_f(&mut self, fs: &mut dyn PakFileSystem, args: &[&str]) -> Result<bool, HpakError> {
        if args.len() != 1 {
            return Err(HpakError::Usage("Usage: hpkval <filename>".to_string()));
        }
        self.validate_pak_fs(fs, args[0], false)
    }
}

/// Write `bytes` to `pakname` through its `.hp2` sibling, then replace
/// (the C AddLump finalization: delete old, rename temp over it).
fn write_via_hp2(fs: &mut dyn PakFileSystem, pakname: &str, bytes: &[u8]) -> Result<(), HpakError> {
    let save_path = pak_name(pakname, ".hp2");
    fs.write_file(&save_path, bytes)?;
    fs.delete_file(pakname)?;
    fs.rename_file(&save_path, pakname)
}

// ------------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;

    fn res(name: &str, ty: i32, data: &[u8]) -> Resource {
        Resource::new(name, ty, 0, data.len() as i32, md5_bytes(data))
    }

    /// Hand-built 1-lump pack, assembled byte by byte (NOT via build_hpak):
    /// header | lump data | count=1 | 152-byte dir entry.
    fn hand_built(entry_size: usize) -> (Vec<u8>, Vec<u8>, [u8; 16]) {
        let data: Vec<u8> = b"hello-hpak".to_vec();
        let hash = md5_bytes(&data);
        let seek_off = if entry_size == DIR_ENTRY_SIZE_64 { DIR_SEEK_OFFSET_64 } else { DIR_SEEK_OFFSET_32 };
        let dir_at = HEADER_SIZE + data.len();
        let mut b: Vec<u8> = Vec::new();
        b.extend_from_slice(b"HPAK"); // ident, LE
        b.extend_from_slice(&1i32.to_le_bytes()); // version
        b.extend_from_slice(&(dir_at as i32).to_le_bytes()); // seek -> directory
        b.extend_from_slice(&data);
        b.extend_from_slice(&1i32.to_le_bytes()); // count
        let mut e = vec![0u8; entry_size];
        let nm = b"test.wav";
        e[0..nm.len()].copy_from_slice(nm); // szFileName (rest stays NUL)
        e[64..68].copy_from_slice(&T_SOUND.to_le_bytes()); // type
        e[68..72].copy_from_slice(&7i32.to_le_bytes()); // nIndex
        e[72..76].copy_from_slice(&(data.len() as i32).to_le_bytes()); // nDownloadSize
        e[76] = 0x02; // ucFlags = RES_CUSTOM
        e[77..93].copy_from_slice(&hash);
        e[93] = 3; // playernum
        e[seek_off..seek_off + 4].copy_from_slice(&(HEADER_SIZE as i32).to_le_bytes());
        e[seek_off + 4..seek_off + 8].copy_from_slice(&(data.len() as i32).to_le_bytes());
        b.extend_from_slice(&e);
        (b, data, hash)
    }

    #[test]
    fn md5_rfc1321_vectors() {
        let hex = |d: &[u8]| d.iter().map(|x| format!("{x:02x}")).collect::<String>();
        assert_eq!(hex(&md5_bytes(b"")), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(hex(&md5_bytes(b"abc")), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(hex(&md5_bytes(b"message digest")), "f96b697d7cb7938d525a2f31aaf161d0");
        assert_eq!(
            hex(&md5_bytes(b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789")),
            "d174ab98d277d9f5a5611c2c9f419d9f"
        );
        assert_eq!(hex(&md5_bytes(b"12345678901234567890123456789012345678901234567890123456789012345678901234567890")), "57edf4a22be3c955ac49da2e2107b67a");
        // Incremental updates across block boundaries match one-shot.
        let mut h = Md5::new();
        for chunk in b"12345678901234567890123456789012345678901234567890123456789012345678901234567890".chunks(7) {
            h.update(chunk);
        }
        assert_eq!(h.finalize(), md5_bytes(b"12345678901234567890123456789012345678901234567890123456789012345678901234567890"));
    }

    #[test]
    fn header_bytes_are_exactly_hpak() {
        let h = HpakHeader::default();
        assert_eq!(&h.to_bytes()[0..4], b"HPAK");
        assert_eq!(IDCUSTOM_HEADER.to_le_bytes(), *b"HPAK");
        assert_eq!(HpakHeader::parse(&h.to_bytes()).unwrap(), h);
    }

    #[test]
    fn hand_built_parse_64_and_32() {
        for entry_size in [DIR_ENTRY_SIZE_64, DIR_ENTRY_SIZE_32] {
            let (bytes, data, hash) = hand_built(entry_size);
            let p = parse_hpak(&bytes).unwrap();
            assert_eq!(p.entry_size, entry_size);
            assert_eq!(p.header.version, 1);
            assert_eq!(p.count(), 1);
            let d = &p.dirs[0];
            assert_eq!(d.resource.file_name(), "test.wav");
            assert_eq!(d.resource.res_type, T_SOUND);
            assert_eq!(d.resource.n_index, 7);
            assert_eq!(d.resource.n_download_size, data.len() as i32);
            assert_eq!(d.resource.uc_flags, 0x02);
            assert_eq!(d.resource.playernum, 3);
            assert_eq!(d.resource.rguc_md5_hash, hash);
            assert_eq!(d.seek, HEADER_SIZE as i32);
            assert_eq!(d.size, data.len() as i32);
            assert_eq!(p.lump_data(d).unwrap(), &data[..]);
            assert_eq!(p.resource_for_index(1).unwrap().file_name(), "test.wav");
            assert!(resource_for_index_bytes(&bytes, 0).is_err());
            assert!(resource_for_index_bytes(&bytes, 2).is_err());
            assert_eq!(get_data_bytes(&bytes, &hash).unwrap(), Some(data.clone()));
            assert_eq!(get_data_bytes(&bytes, &[0u8; 16]).unwrap(), None);
            let report = validate_detailed(&bytes).unwrap();
            assert_eq!(report.len(), 1);
            assert!(report[0].checksum_ok);
            assert!(validate_hpak(&bytes, true).unwrap());
        }
    }

    #[test]
    fn hand_built_corruption_detected() {
        let (mut bytes, _data, _hash) = hand_built(DIR_ENTRY_SIZE_64);
        bytes[HEADER_SIZE] ^= 0xFF; // flip first lump byte
        let report = validate_detailed(&bytes).unwrap();
        assert!(!report[0].checksum_ok);
        // Non-quiet C validation still returns true; quiet fails.
        assert!(validate_hpak(&bytes, false).unwrap());
        assert_eq!(validate_hpak(&bytes, true), Err(HpakError::BadChecksum { index: Some(0) }));
        // Bad magic / version / count.
        let (mut b2, _, _) = hand_built(DIR_ENTRY_SIZE_64);
        b2[0] = b'X';
        assert!(matches!(parse_hpak(&b2), Err(HpakError::InvalidIdent(_))));
        let (mut b3, _, _) = hand_built(DIR_ENTRY_SIZE_64);
        b3[4..8].copy_from_slice(&2i32.to_le_bytes());
        assert!(matches!(parse_hpak(&b3), Err(HpakError::InvalidVersion(2))));
    }

    #[test]
    fn create_pak_roundtrip_and_bad_checksum() {
        let data = vec![b'x'; 2048];
        let r = res("logo.wad", T_DECAL, &data);
        let bytes = create_pak_bytes(&r, &data).unwrap();
        assert_eq!(&bytes[0..4], b"HPAK");
        let p = parse_hpak(&bytes).unwrap();
        assert_eq!(p.entry_size, DIR_ENTRY_SIZE_64);
        assert_eq!(p.header.seek, (HEADER_SIZE + data.len()) as i32);
        assert_eq!(p.dirs[0].seek, HEADER_SIZE as i32);
        assert_eq!(get_data_bytes(&bytes, &r.rguc_md5_hash).unwrap(), Some(data.clone()));

        let mut bad = r.clone();
        bad.rguc_md5_hash[0] ^= 1;
        assert_eq!(create_pak_bytes(&bad, &data), Err(HpakError::BadChecksum { index: None }));
        // Short source.
        assert!(matches!(create_pak_bytes(&r, &data[..10]), Err(HpakError::SizeMismatch { .. })));
    }

    #[test]
    fn create_pak_from_stream_restores_position() {
        let lump = vec![b'y'; 1500];
        let r = res("a.wav", T_SOUND, &lump);
        let mut src = VecStream::new({
            let mut v = b"PREFIX".to_vec();
            v.extend_from_slice(&lump);
            v.extend_from_slice(b"SUFFIX");
            v
        });
        src.seek(6).unwrap();
        let bytes = create_pak_from_stream(&r, &mut src).unwrap();
        assert_eq!(src.tell(), 6);
        assert_eq!(get_data_bytes(&bytes, &r.rguc_md5_hash).unwrap(), Some(lump));
    }

    #[test]
    fn add_lump_sort_insert_duplicate_and_bounds() {
        let a = vec![b'A'; 1024];
        let bdata = vec![b'B'; 3000];
        let ra = res("a.wav", T_SOUND, &a);
        let rb = res("b.wav", T_SOUND, &bdata);
        // None existing -> create.
        let mut bytes = add_lump_bytes(None, &ra, &a).unwrap();
        assert_eq!(parse_hpak(&bytes).unwrap().count(), 1);
        // Add second: count grows, both findable with intact data.
        bytes = add_lump_bytes(Some(&bytes), &rb, &bdata).unwrap();
        let p = parse_hpak(&bytes).unwrap();
        assert_eq!(p.count(), 2);
        let hashes: Vec<_> = p.dirs.iter().map(|d| d.resource.rguc_md5_hash).collect();
        assert!(hashes.windows(2).all(|w| w[0] < w[1]), "directory sorted by MD5: {hashes:02x?}");
        assert_eq!(get_data_bytes(&bytes, &ra.rguc_md5_hash).unwrap(), Some(a.clone()));
        assert_eq!(get_data_bytes(&bytes, &rb.rguc_md5_hash).unwrap(), Some(bdata.clone()));
        assert!(validate_hpak(&bytes, true).unwrap());
        // Duplicate hash.
        assert_eq!(add_lump_bytes(Some(&bytes), &ra, &a), Err(HpakError::Duplicate));
        // Size bounds (C: <1024 or >131072 rejected before hashing).
        let small = vec![b's'; 100];
        let rs = res("s.wav", T_SOUND, &small);
        assert_eq!(add_lump_bytes(None, &rs, &small), Err(HpakError::InvalidDownloadSize(100)));
        // Bad checksum.
        let mut rw = res("w.wav", T_GENERIC, &vec![b'w'; 1024]);
        rw.rguc_md5_hash[0] ^= 1;
        assert_eq!(add_lump_bytes(None, &rw, &vec![b'w'; 1024]), Err(HpakError::BadChecksum { index: None }));
    }

    #[test]
    fn remove_lump_bytes_cases() {
        let a = vec![b'A'; 1024];
        let bdata = vec![b'B'; 1025];
        let ra = res("a.wav", T_SOUND, &a);
        let rb = res("b.wav", T_SOUND, &bdata);
        let bytes = build_hpak(&[(ra.clone(), a.clone()), (rb.clone(), bdata.clone())]).unwrap();
        let out = remove_lump_bytes(&bytes, &ra.rguc_md5_hash).unwrap();
        let p = parse_hpak(&out).unwrap();
        assert_eq!(p.count(), 1);
        assert_eq!(p.lump_data(&p.dirs[0]).unwrap(), &bdata[..]);
        assert_eq!(remove_lump_bytes(&bytes, &[9u8; 16]), Err(HpakError::NotFound));
        let single = create_pak_bytes(&ra, &a).unwrap();
        assert_eq!(remove_lump_bytes(&single, &ra.rguc_md5_hash), Err(HpakError::OnlyOneLump));
        assert_eq!(remove_lump_bytes(&single, &[9u8; 16]), Err(HpakError::OnlyOneLump));
    }

    #[test]
    fn validate_rejects_bad_lump_size() {
        let data = vec![b'z'; 10];
        // dir.size = 200000 (> 131071) via build then hand-patch the field.
        let r = res("z.wav", T_SOUND, &data);
        let mut bytes = create_pak_bytes(&r, &data).unwrap();
        let seek_off = (HEADER_SIZE + data.len() + 4 + DIR_SEEK_OFFSET_64) as usize;
        bytes[seek_off + 4..seek_off + 8].copy_from_slice(&200_000i32.to_le_bytes());
        assert_eq!(validate_detailed(&bytes), Err(HpakError::InvalidLumpSize { index: 0, size: 200_000 }));
        assert!(matches!(validate_hpak(&bytes, false), Err(HpakError::InvalidLumpSize { .. })));
    }

    #[test]
    fn type_from_index_mapping() {
        assert_eq!(type_from_index(T_SOUND), "decal"); // upstream bug, preserved
        assert_eq!(type_from_index(T_SKIN), "skin");
        assert_eq!(type_from_index(T_MODEL), "model");
        assert_eq!(type_from_index(T_DECAL), "decal");
        assert_eq!(type_from_index(T_GENERIC), "generic");
        assert_eq!(type_from_index(T_EVENTSCRIPT), "event");
        assert_eq!(type_from_index(T_WORLD), "map");
        assert_eq!(type_from_index(99), "generic");
        assert_eq!(type_from_index(-1), "generic");
    }

    #[test]
    fn pak_name_and_strip_extension() {
        assert_eq!(pak_name("custom", ".hpk"), "custom.hpk");
        assert_eq!(pak_name("custom.hpk", ".hpk"), "custom.hpk");
        assert_eq!(pak_name("custom.wav", ".hpk"), "custom.hpk");
        assert_eq!(pak_name("a/b/c.model", ".hp2"), "a/b/c.hp2");
        assert_eq!(strip_extension("noext"), "noext");
        assert_eq!(strip_extension("dir.with.dots/file"), "dir.with.dots/file");
        assert_eq!(strip_extension("a\\b.txt"), "a\\b");
    }

    #[test]
    fn file_copy_chunks() {
        let data: Vec<u8> = (0..5000u32).map(|i| (i % 251) as u8).collect();
        let mut src = SliceStream::new(&data);
        let mut dst = VecStream::default();
        file_copy(&mut dst, &mut src, data.len() as i64).unwrap();
        assert_eq!(dst.data, data);
        assert_eq!(src.tell(), data.len() as u64);
        // Short source -> EOF error (C would copy garbage/partial; we fail).
        let mut src2 = SliceStream::new(&data[..10]);
        let mut dst2 = VecStream::default();
        assert_eq!(file_copy(&mut dst2, &mut src2, 100), Err(HpakError::UnexpectedEof));
    }

    #[test]
    fn host_queue_flush_and_lookups() {
        let data = vec![b'q'; 1024];
        let r = res("decal.wad", T_DECAL, &data);
        let mut host = HpakHost::new();
        let mut fs = MemoryFs::new();
        host.add_to_queue("custom", &r, &data).unwrap();
        // Queue hit before anything touches the FS (case-insensitive name).
        assert_eq!(host.resource_for_hash_fs(&mut fs, "CUSTOM", &r.rguc_md5_hash).unwrap(), Some(r.clone()));
        assert_eq!(host.get_data_pointer_fs(&mut fs, "custom", &r).unwrap(), Some(data.clone()));
        assert!(fs.files.is_empty());
        // Flush creates custom.hpk (new file path in C: HPAK_CreatePak).
        host.flush_host_queue(&mut fs).unwrap();
        assert!(host.queue.is_empty());
        let bytes = fs.files.get("custom.hpk").expect("custom.hpk written").clone();
        assert_eq!(get_data_bytes(&bytes, &r.rguc_md5_hash).unwrap(), Some(data.clone()));
        // Now served from disk.
        assert_eq!(host.get_data_pointer_fs(&mut fs, "custom.hpk", &r).unwrap(), Some(data.clone()));
        assert_eq!(host.resource_for_index_fs(&mut fs, "custom", 1).unwrap(), Some(r.clone()));
        assert_eq!(host.resource_for_index_fs(&mut fs, "custom", 2), Err(HpakError::InvalidIndex { index: 2, count: 1 }));
        assert_eq!(host.resource_for_index_fs(&mut fs, "missing", 1).unwrap(), None);
        // Validate (quiet flushes queue — already empty).
        assert!(host.validate_pak_fs(&mut fs, "custom", true).unwrap());
        assert!(host.check_integrity(&mut fs, "custom").unwrap());
        // hpkval argc check.
        assert!(matches!(host.validate_f(&mut fs, &[]), Err(HpakError::Usage(_))));
        assert!(host.validate_f(&mut fs, &["custom"]).unwrap());
    }

    #[test]
    fn host_add_and_remove_via_fs() {
        let a = vec![b'A'; 1024];
        let bdata = vec![b'B'; 2048];
        let ra = res("a.wav", T_SOUND, &a);
        let rb = res("b.wav", T_SOUND, &bdata);
        let mut host = HpakHost::new();
        let mut fs = MemoryFs::new();
        host.add_lump_to_fs(&mut fs, false, "pack.model", &ra, &a).unwrap();
        host.add_lump_to_fs(&mut fs, false, "pack.model", &rb, &bdata).unwrap();
        assert!(!fs.files.contains_key("pack.hp2"), "temp file renamed away");
        let bytes = fs.files.get("pack.hpk").unwrap().clone();
        assert_eq!(parse_hpak(&bytes).unwrap().count(), 2);
        // Queue-then-flush path adds a third lump through the .hp2 route.
        let cdata = vec![b'C'; 1024];
        let rc = res("c.wav", T_SOUND, &cdata);
        host.add_lump_to_fs(&mut fs, true, "pack.model", &rc, &cdata).unwrap();
        assert_eq!(host.queue.len(), 1);
        host.flush_host_queue(&mut fs).unwrap();
        let bytes = fs.files.get("pack.hpk").unwrap().clone();
        assert_eq!(parse_hpak(&bytes).unwrap().count(), 3);
        // Remove one, then the 1-lump deletion rule.
        assert_eq!(host.remove_lump_fs(&mut fs, "pack.model", &rc.rguc_md5_hash).unwrap(), RemoveOutcome::Removed);
        assert_eq!(parse_hpak(fs.files.get("pack.hpk").unwrap()).unwrap().count(), 2);
        assert_eq!(host.remove_lump_fs(&mut fs, "pack.model", &ra.rguc_md5_hash).unwrap(), RemoveOutcome::Removed);
        assert_eq!(host.remove_lump_fs(&mut fs, "pack.model", &rb.rguc_md5_hash).unwrap(), RemoveOutcome::DeletedWholePak);
        assert!(!fs.files.contains_key("pack.hpk"));
        // Removing from a missing pack.
        assert_eq!(host.remove_lump_fs(&mut fs, "pack.model", &rb.rguc_md5_hash), Err(HpakError::NotFound));
    }

    #[test]
    fn check_size_limit() {
        let mut host = HpakHost { queue: Vec::new(), hpk_maxsize: 1 };
        let mut fs = MemoryFs::new();
        fs.insert("big.hpk", vec![0u8; 1_000_001]);
        assert!(host.check_size(&mut fs, "big").unwrap());
        fs.insert("big.hpk", vec![0u8; 1_000_000]);
        assert!(!host.check_size(&mut fs, "big").unwrap());
        host.hpk_maxsize = 0; // unlimited
        fs.insert("big.hpk", vec![0u8; 2_000_000]);
        assert!(!host.check_size(&mut fs, "big").unwrap());
    }

    #[test]
    fn parse_rejects_truncated_and_bad_count() {
        assert!(matches!(parse_hpak(b"HPA"), Err(HpakError::Truncated { .. })));
        let (mut bytes, _, _) = hand_built(DIR_ENTRY_SIZE_64);
        let dir_at = HEADER_SIZE + 10;
        bytes[dir_at..dir_at + 4].copy_from_slice(&0i32.to_le_bytes());
        assert!(matches!(parse_hpak(&bytes), Err(HpakError::InvalidCount(0))));
        bytes[dir_at..dir_at + 4].copy_from_slice(&70000i32.to_le_bytes());
        assert!(matches!(parse_hpak(&bytes), Err(HpakError::InvalidCount(70000))));
        let (bytes2, _, _) = hand_built(DIR_ENTRY_SIZE_64);
        assert!(matches!(parse_hpak(&bytes2[..bytes2.len() - 10]), Err(HpakError::Truncated { .. })));
        assert!(matches!(parse_hpak(&[]), Err(HpakError::Truncated { .. })));
    }
}
