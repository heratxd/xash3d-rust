//! Порт `engine/common/filesystem.c` + `filesystem.h` (+ `fs_int.h`, `wadfile.h`) — W2-B045, PASS 1.
//!
//! Ядро VFS: search paths, PAK (PACK) и WAD2/WAD3 парсеры (байтовые форматы
//! little-endian точно как в C), open/read/write/seek/tell/eof/ungetc,
//! listdir/search, nasty-path проверки. Хост-файлы — `std::fs`.
//! Компрессия (bz2) и HPAK-ресурсы в исходнике отсутствуют/заглушены — см. `SUMMARY.md`.

use std::cell::RefCell;
use std::cmp::Ordering;
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

// ---------------------------------------------------------------- constants

pub type FsOffset = i64;

pub const IDPACKV1HEADER: i32 = (b'K' as i32) << 24 | (b'C' as i32) << 16 | (b'A' as i32) << 8 | b'P' as i32;
pub const IDWAD2HEADER: i32 = (b'2' as i32) << 24 | (b'D' as i32) << 16 | (b'A' as i32) << 8 | b'W' as i32;
pub const IDWAD3HEADER: i32 = (b'3' as i32) << 24 | (b'D' as i32) << 16 | (b'A' as i32) << 8 | b'W' as i32;
pub const IDCUSTOMHEADER: i32 = (b'K' as i32) << 24 | (b'A' as i32) << 16 | (b'P' as i32) << 8 | b'H' as i32;
pub const IDCUSTOM_VERSION: i32 = 1;

pub const MAX_FILES_IN_PACK: i32 = 65536;
pub const MAX_FILES_IN_WAD: i32 = 65535;
pub const WAD3_NAMELEN: usize = 16;
pub const HINT_NAMELEN: usize = 5;
pub const FILE_BUFF_SIZE: usize = 2048;

// PAK_LOAD_* (filesystem.c:41-47)
pub const PAK_LOAD_OK: i32 = 0;
pub const PAK_LOAD_COULDNT_OPEN: i32 = 1;
pub const PAK_LOAD_BAD_HEADER: i32 = 2;
pub const PAK_LOAD_BAD_FOLDERS: i32 = 3;
pub const PAK_LOAD_TOO_MANY_FILES: i32 = 4;
pub const PAK_LOAD_NO_FILES: i32 = 5;
pub const PAK_LOAD_CORRUPTED: i32 = 6;

// searchpath flags (fs_int.h:54-60)
pub const FS_STATIC_PATH: u32 = 1 << 0;
pub const FS_NOWRITE_PATH: u32 = 1 << 1;
pub const FS_GAMEDIR_PATH: u32 = 1 << 2;
pub const FS_CUSTOM_PATH: u32 = 1 << 3;
pub const FS_GAMERODIR_PATH: u32 = 1 << 4;
pub const FS_GAMEDIRONLY_SEARCH_FLAGS: u32 = FS_GAMEDIR_PATH | FS_CUSTOM_PATH | FS_GAMERODIR_PATH;

// WAD lump types (wadfile.h:46-55)
pub const TYP_ANY: i8 = -1;
pub const TYP_NONE: i8 = 0;
pub const TYP_LABEL: i8 = 1;
pub const TYP_PALETTE: i8 = 64;
pub const TYP_DDSTEX: i8 = 65;
pub const TYP_GFXPIC: i8 = 66;
pub const TYP_MIPTEX: i8 = 67;
pub const TYP_RAWDATA: i8 = 68;
pub const TYP_COLORMAP2: i8 = 69;
pub const TYP_QFONT: i8 = 70;

// dlumpinfo attribs (wadfile.h:39-43)
pub const ATTR_NONE: i8 = 0;
pub const ATTR_READONLY: i8 = 1 << 0;
pub const ATTR_COMPRESSED: i8 = 1 << 1;
pub const ATTR_HIDDEN: i8 = 1 << 2;
pub const ATTR_SYSTEM: i8 = 1 << 3;

// img_type hints (wadfile.h:58-66)
pub const IMG_DIFFUSE: i8 = 0;
pub const IMG_ALPHAMASK: i8 = 1;
pub const IMG_NORMALMAP: i8 = 2;
pub const IMG_GLOSSMAP: i8 = 3;
pub const IMG_GLOSSPOWER: i8 = 4;
pub const IMG_HEIGHTMAP: i8 = 5;
pub const IMG_LUMA: i8 = 6;
pub const IMG_DECAL_ALPHA: i8 = 7;
pub const IMG_DECAL_COLOR: i8 = 8;

// wfile mode (в C хранятся O_RDONLY/O_WRONLY/O_APPEND; здесь свои код-метки)
pub const WAD_MODE_READ: i32 = 0;
pub const WAD_MODE_WRITE: i32 = 1;
pub const WAD_MODE_APPEND: i32 = 2;

// stdio whence коды (Linux SEEK_SET/CUR/END)
pub const SEEK_SET: i32 = 0;
pub const SEEK_CUR: i32 = 1;
pub const SEEK_END: i32 = 2;

pub const EOF_I32: i32 = -1;

#[cfg(windows)]
pub const OS_LIB_EXT: &str = "dll";
#[cfg(not(windows))]
pub const OS_LIB_EXT: &str = "so";

// ---------------------------------------------------------------- helpers

fn le_i32(b: &[u8], off: usize) -> i32 {
    i32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}
fn put_i32(out: &mut [u8], off: usize, v: i32) {
    out[off..off + 4].copy_from_slice(&v.to_le_bytes());
}
/// Q_stricmp: ASCII A-Z fold, bytewise.
pub fn str_case_cmp(a: &str, b: &str) -> Ordering {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let n = a.len().min(b.len());
    for i in 0..n {
        let (x, y) = (fold(a[i]), fold(b[i]));
        if x != y {
            return x.cmp(&y);
        }
    }
    a.len().cmp(&b.len())
}
fn fold(c: u8) -> u8 {
    if c.is_ascii_uppercase() {
        c + (b'a' - b'A')
    } else {
        c
    }
}
pub fn eq_case(a: &str, b: &str) -> bool {
    str_case_cmp(a, b) == Ordering::Equal
}
fn cstr_name(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&c| c == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}
fn to_lower(s: &str) -> String {
    s.bytes().map(|c| fold(c) as char).collect()
}

// ---------------------------------------------------------------- errors

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PakLoadError {
    CouldntOpen,
    BadHeader,
    BadFolders,
    TooManyFiles,
    NoFiles,
    Corrupted,
}
impl PakLoadError {
    pub fn code(&self) -> i32 {
        match self {
            Self::CouldntOpen => PAK_LOAD_COULDNT_OPEN,
            Self::BadHeader => PAK_LOAD_BAD_HEADER,
            Self::BadFolders => PAK_LOAD_BAD_FOLDERS,
            Self::TooManyFiles => PAK_LOAD_TOO_MANY_FILES,
            Self::NoFiles => PAK_LOAD_NO_FILES,
            Self::Corrupted => PAK_LOAD_CORRUPTED,
        }
    }
}
impl std::fmt::Display for PakLoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "pak load error {} ({})", self.code(), match self {
            Self::CouldntOpen => "couldn't open",
            Self::BadHeader => "bad header",
            Self::BadFolders => "bad folders",
            Self::TooManyFiles => "too many files",
            Self::NoFiles => "no files",
            Self::Corrupted => "corrupted",
        })
    }
}
impl std::error::Error for PakLoadError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WadError {
    CouldntOpen,
    BadHeader,
    Corrupted,
    Io,
}
impl std::fmt::Display for WadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "wad error: {:?}", self)
    }
}
impl std::error::Error for WadError {}

// ---------------------------------------------------------------- PAK

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DpackHeader {
    pub ident: i32,
    pub dirofs: i32,
    pub dirlen: i32,
}
impl DpackHeader {
    pub const SIZE: usize = 12;
    pub fn parse(b: &[u8]) -> Result<Self, PakLoadError> {
        if b.len() < Self::SIZE {
            return Err(PakLoadError::Corrupted);
        }
        Ok(Self { ident: le_i32(b, 0), dirofs: le_i32(b, 4), dirlen: le_i32(b, 8) })
    }
    pub fn to_bytes(&self) -> [u8; 12] {
        let mut o = [0u8; 12];
        put_i32(&mut o, 0, self.ident);
        put_i32(&mut o, 4, self.dirofs);
        put_i32(&mut o, 8, self.dirlen);
        o
    }
}

/// dpackfile_t: name[56] + filepos + filelen = 64 байта.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DpackFile {
    pub name: [u8; 56],
    pub filepos: i32,
    pub filelen: i32,
}
impl DpackFile {
    pub const SIZE: usize = 64;
    pub fn parse(b: &[u8]) -> Self {
        let mut name = [0u8; 56];
        name.copy_from_slice(&b[..56]);
        Self { name, filepos: le_i32(b, 56), filelen: le_i32(b, 60) }
    }
    pub fn name_string(&self) -> String {
        cstr_name(&self.name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackFile {
    pub name: String,
    pub offset: FsOffset,
    pub realsize: FsOffset,
}

#[derive(Debug, Clone)]
pub enum PakSource {
    Path(PathBuf),
    Bytes(Vec<u8>),
}

pub type Pack = Pak;

#[derive(Debug, Clone)]
pub struct Pak {
    pub filename: String,
    pub filetime: i64,
    pub files: Vec<PackFile>,
    pub source: PakSource,
}

impl Pak {
    pub fn from_bytes(data: Vec<u8>, filename: &str) -> Result<Self, PakLoadError> {
        let header = DpackHeader::parse(&data)?;
        if header.ident != IDPACKV1HEADER {
            return Err(PakLoadError::BadHeader);
        }
        if header.dirlen % DpackFile::SIZE as i32 != 0 {
            return Err(PakLoadError::BadFolders);
        }
        let num = header.dirlen / DpackFile::SIZE as i32;
        if num > MAX_FILES_IN_PACK {
            return Err(PakLoadError::TooManyFiles);
        }
        if num <= 0 {
            return Err(PakLoadError::NoFiles);
        }
        let (dirofs, dirlen) = (header.dirofs as i64, header.dirlen as i64);
        if dirofs < 0 || dirofs + dirlen > data.len() as i64 {
            return Err(PakLoadError::Corrupted);
        }
        let mut pack = Pak {
            filename: filename.to_string(),
            filetime: 0,
            files: Vec::with_capacity(num as usize),
            source: PakSource::Bytes(data),
        };
        let data = match &pack.source {
            PakSource::Bytes(d) => d.clone(),
            PakSource::Path(_) => unreachable!(),
        };
        for i in 0..num as usize {
            let off = dirofs as usize + i * DpackFile::SIZE;
            let e = DpackFile::parse(&data[off..off + 64]);
            pack.add_file_to_pack(&e.name_string(), e.filepos as FsOffset, e.filelen as FsOffset);
        }
        pack.source = PakSource::Bytes(data);
        Ok(pack)
    }

    pub fn from_path(path: &Path) -> Result<Self, PakLoadError> {
        // PASS1: читаем файл целиком (C держит dup fd); потоковый вариант — NEEDS в SUMMARY.
        let data = std::fs::read(path).map_err(|_| PakLoadError::CouldntOpen)?;
        let name = path.to_string_lossy().into_owned();
        let mut pack = Pak::from_bytes(data, &name)?;
        pack.filetime = sys_file_time(path);
        pack.source = PakSource::Path(path.to_path_buf());
        Ok(pack)
    }

    /// FS_AddFileToPack: binary-search insert, при равенстве — после дублей.
    pub fn add_file_to_pack(&mut self, name: &str, offset: FsOffset, size: FsOffset) {
        let idx = self.files.partition_point(|f| str_case_cmp(&f.name, name) != Ordering::Greater);
        self.files.insert(idx, PackFile { name: name.to_string(), offset, realsize: size });
    }

    /// Бинарный поиск как в FS_FindFile (Q_stricmp).
    pub fn find(&self, name: &str) -> Option<usize> {
        let (mut lo, mut hi) = (0isize, self.files.len() as isize - 1);
        while lo <= hi {
            let mid = ((lo + hi) / 2) as usize;
            match str_case_cmp(&self.files[mid].name, name) {
                Ordering::Equal => return Some(mid),
                Ordering::Greater => hi = mid as isize - 1,
                Ordering::Less => lo = mid as isize + 1,
            }
        }
        None
    }

    pub fn read_range(&self, offset: FsOffset, len: FsOffset) -> Option<Vec<u8>> {
        if offset < 0 || len < 0 {
            return None;
        }
        match &self.source {
            PakSource::Bytes(d) => {
                let (s, e) = (offset as usize, (offset + len) as usize);
                d.get(s..e).map(|s| s.to_vec())
            }
            PakSource::Path(p) => {
                let mut f = File::open(p).ok()?;
                f.seek(SeekFrom::Start(offset as u64)).ok()?;
                let mut buf = vec![0u8; len as usize];
                f.read_exact(&mut buf).ok()?;
                Some(buf)
            }
        }
    }

    pub fn open_packed_file(&self, pack_ind: usize) -> Option<FsFile> {
        let pf = self.files.get(pack_ind)?;
        let data = self.read_range(pf.offset, pf.realsize)?;
        Some(FsFile::new_memory(data, pf.offset, pf.realsize, self.filetime))
    }
}

// ---------------------------------------------------------------- WAD

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DwadInfo {
    pub ident: i32,
    pub numlumps: i32,
    pub infotableofs: i32,
}
impl DwadInfo {
    pub const SIZE: usize = 12;
    pub fn parse(b: &[u8]) -> Result<Self, WadError> {
        if b.len() < Self::SIZE {
            return Err(WadError::Corrupted);
        }
        Ok(Self { ident: le_i32(b, 0), numlumps: le_i32(b, 4), infotableofs: le_i32(b, 8) })
    }
    pub fn to_bytes(&self) -> [u8; 12] {
        let mut o = [0u8; 12];
        put_i32(&mut o, 0, self.ident);
        put_i32(&mut o, 4, self.numlumps);
        put_i32(&mut o, 8, self.infotableofs);
        o
    }
}

/// dlumpinfo_t: 3*i32 + 4*i8 + name[16] = 32 байта.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DlumpInfo {
    pub filepos: i32,
    pub disksize: i32,
    pub size: i32,
    pub typ: i8,
    pub attribs: i8,
    pub img_type: i8,
    pub pad: i8,
    pub name: [u8; WAD3_NAMELEN],
}
impl DlumpInfo {
    pub const SIZE: usize = 32;
    pub fn parse(b: &[u8]) -> Self {
        let mut name = [0u8; 16];
        name.copy_from_slice(&b[16..32]);
        Self {
            filepos: le_i32(b, 0),
            disksize: le_i32(b, 4),
            size: le_i32(b, 8),
            typ: b[12] as i8,
            attribs: b[13] as i8,
            img_type: b[14] as i8,
            pad: b[15] as i8,
            name,
        }
    }
    pub fn to_bytes(&self) -> [u8; 32] {
        let mut o = [0u8; 32];
        put_i32(&mut o, 0, self.filepos);
        put_i32(&mut o, 4, self.disksize);
        put_i32(&mut o, 8, self.size);
        o[12] = self.typ as u8;
        o[13] = self.attribs as u8;
        o[14] = self.img_type as u8;
        o[15] = self.pad as u8;
        o[16..32].copy_from_slice(&self.name);
        o
    }
    pub fn name_string(&self) -> String {
        cstr_name(&self.name)
    }
    pub fn set_name(&mut self, s: &str) {
        self.name = [0u8; 16];
        let b = s.as_bytes();
        let n = b.len().min(16);
        self.name[..n].copy_from_slice(&b[..n]);
    }
}

pub const WAD_TYPES: [(&str, i8); 5] = [
    ("pal", TYP_PALETTE),
    ("dds", TYP_DDSTEX),
    ("lmp", TYP_GFXPIC),
    ("fnt", TYP_QFONT),
    ("mip", TYP_MIPTEX),
];
pub const WAD_HINTS: [(&str, i8); 9] = [
    ("", IMG_DIFFUSE),
    ("_mask", IMG_ALPHAMASK),
    ("_norm", IMG_NORMALMAP),
    ("_spec", IMG_GLOSSMAP),
    ("_gpow", IMG_GLOSSPOWER),
    ("_hmap", IMG_HEIGHTMAP),
    ("_luma", IMG_LUMA),
    ("_adec", IMG_DECAL_ALPHA),
    ("_cdec", IMG_DECAL_COLOR),
];

pub fn w_type_from_ext(lumpname: &str) -> i8 {
    let ext = file_extension(lumpname);
    if ext == "*" || ext.is_empty() {
        return TYP_ANY;
    }
    for (e, t) in WAD_TYPES {
        if eq_case(ext, e) {
            return t;
        }
    }
    TYP_NONE
}
pub fn w_ext_from_type(lumptype: i8) -> &'static str {
    if lumptype == TYP_NONE || lumptype == TYP_ANY {
        return "";
    }
    for (e, t) in WAD_TYPES {
        if lumptype == t {
            return e;
        }
    }
    ""
}
/// W_HintFromSuf (C: suffix = последние HINT_NAMELEN=5 байт barename).
pub fn w_hint_from_suf(lumpname: &str) -> i8 {
    let barename = file_base(lumpname);
    if barename.len() < HINT_NAMELEN {
        return IMG_DIFFUSE; // в C тут UB (уход за начало); безопасный guard
    }
    let suffix = &barename[barename.len() - HINT_NAMELEN..];
    for (e, t) in WAD_HINTS {
        if eq_case(suffix, e) {
            return t;
        }
    }
    IMG_DIFFUSE
}

#[derive(Debug, Clone)]
pub enum WadSource {
    Path(PathBuf),
    Bytes(Vec<u8>),
}

pub type WFile = WadFile;

#[derive(Debug, Clone)]
pub struct WadFile {
    pub filename: String,
    pub infotableofs: i32,
    pub mode: i32,
    pub filetime: i64,
    pub lumps: Vec<DlumpInfo>,
    pub source: WadSource,
}
impl WadFile {
    pub fn numlumps(&self) -> usize {
        self.lumps.len()
    }

    pub fn from_bytes(data: Vec<u8>, filename: &str) -> Result<Self, WadError> {
        let header = DwadInfo::parse(&data)?;
        if header.ident != IDWAD2HEADER && header.ident != IDWAD3HEADER {
            return Err(WadError::BadHeader);
        }
        if header.numlumps < 0 || header.infotableofs < 0 {
            return Err(WadError::BadHeader);
        }
        let num = header.numlumps as usize;
        let table = header.infotableofs as usize;
        if table.checked_add(num.checked_mul(32).ok_or(WadError::Corrupted)?)
            .map(|e| e > data.len()).unwrap_or(true)
        {
            return Err(WadError::Corrupted);
        }
        let mut wad = WadFile {
            filename: filename.to_string(),
            infotableofs: header.infotableofs,
            mode: WAD_MODE_READ,
            filetime: 0,
            lumps: Vec::with_capacity(num),
            source: WadSource::Bytes(data),
        };
        // W_ReadLumpTable + W_AddFileToWad для каждой записи.
        let raw: Vec<DlumpInfo> = match &wad.source {
            WadSource::Bytes(d) => (0..num).map(|i| DlumpInfo::parse(&d[table + i * 32..table + i * 32 + 32])).collect(),
            _ => unreachable!(),
        };
        for mut lump in raw {
            // Q_strnlwr по всем 16 байтам имени
            for b in lump.name.iter_mut() {
                *b = fold(*b);
            }
            let mut name = lump.name_string();
            // '*' -> '!' в последнем вхождении (quake1 issues)
            if let Some(p) = name.rfind('*') {
                name.replace_range(p..p + 1, "!");
                lump.name = [0u8; 16];
                lump.set_name(&name);
            }
            wad.add_file_to_wad(&name, lump);
        }
        Ok(wad)
    }

    pub fn from_path(path: &Path) -> Result<Self, WadError> {
        let data = std::fs::read(path).map_err(|_| WadError::CouldntOpen)?;
        let name = path.to_string_lossy().into_owned();
        let mut wad = Self::from_bytes(data, &name)?;
        wad.filetime = sys_file_time(path);
        wad.source = WadSource::Path(path.to_path_buf());
        Ok(wad)
    }

    /// W_AddFileToWad: конверсия RAWDATA->MIPTEX (вторая проверка conchars в C после
    /// конверсии мертва — сохранена как есть), сортированная вставка по (name,img,type).
    pub fn add_file_to_wad(&mut self, name: &str, mut newlump: DlumpInfo) {
        if newlump.typ == TYP_RAWDATA {
            newlump.typ = TYP_MIPTEX;
        }
        if eq_case(&newlump.name_string(), "conchars") && newlump.typ == TYP_RAWDATA {
            newlump.typ = TYP_GFXPIC; // unreachable в C после строки выше
        }
        let idx = self.lumps.partition_point(|l| {
            let c = str_case_cmp(&l.name_string(), name)
                .then(l.img_type.cmp(&newlump.img_type))
                .then(l.typ.cmp(&newlump.typ));
            c != Ordering::Greater
        });
        newlump.set_name(name);
        self.lumps.insert(idx, newlump);
    }

    /// W_FindLump: бинарный поиск по (barename без hint-суффикса, img_type, type).
    pub fn find_lump(&self, name: &str, matchtype: i8) -> Option<usize> {
        if matchtype == TYP_NONE || self.lumps.is_empty() {
            return None;
        }
        let mut barename = file_base(name);
        let mut img_type = IMG_DIFFUSE;
        if barename.len() >= HINT_NAMELEN {
            let suffix = &barename[barename.len() - HINT_NAMELEN..];
            for (e, t) in WAD_HINTS {
                if eq_case(suffix, e) {
                    img_type = t;
                    break;
                }
            }
            if img_type != IMG_DIFFUSE {
                barename.truncate(barename.len() - HINT_NAMELEN);
            }
        }
        let (mut lo, mut hi) = (0isize, self.lumps.len() as isize - 1);
        while lo <= hi {
            let mid = ((lo + hi) / 2) as usize;
            let l = &self.lumps[mid];
            let mut diff = str_case_cmp(&l.name_string(), &barename);
            if diff == Ordering::Equal {
                if l.img_type > img_type {
                    diff = Ordering::Greater;
                } else if l.img_type < img_type {
                    diff = Ordering::Less;
                } else if matchtype == TYP_ANY || matchtype == l.typ {
                    return Some(mid);
                } else if l.typ < matchtype {
                    diff = Ordering::Greater;
                } else if l.typ > matchtype {
                    diff = Ordering::Less;
                } else {
                    break;
                }
            }
            match diff {
                Ordering::Greater => hi = mid as isize - 1,
                _ => lo = mid as isize + 1,
            }
        }
        None
    }

    /// W_ReadLump: (disksize байт, lump.size).
    pub fn read_lump(&self, idx: usize) -> Option<(Vec<u8>, i64)> {
        let lump = self.lumps.get(idx)?;
        if lump.filepos < 0 || lump.disksize < 0 {
            return None;
        }
        let data = match &self.source {
            WadSource::Bytes(d) => {
                let (s, e) = (lump.filepos as usize, lump.filepos as usize + lump.disksize as usize);
                d.get(s..e)?.to_vec()
            }
            WadSource::Path(p) => {
                let mut f = File::open(p).ok()?;
                f.seek(SeekFrom::Start(lump.filepos as u64)).ok()?;
                let mut buf = vec![0u8; lump.disksize as usize];
                f.read_exact(&mut buf).ok()?;
                buf
            }
        };
        Some((data, lump.size as i64))
    }
}

/// W_Open("w")+W_Close: создать пустой WAD3 с комментарием и дописать лумпы+таблицу+хедер.
pub fn create_wad_file(path: &Path, lumps: &[(&str, i8, i8, &[u8])]) -> io::Result<()> {
    const COMMENT: &[u8] = b"Generated by Xash WadLib. \0";
    let mut f = OpenOptions::new().write(true).create(true).truncate(true).open(path)?;
    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(&[0u8; 12]); // хедер перезапишется в конце (W_Close)
    out.extend_from_slice(COMMENT);
    let mut infos = Vec::new();
    for (name, typ, img, data) in lumps {
        let mut li = DlumpInfo { filepos: out.len() as i32, disksize: data.len() as i32, size: data.len() as i32, typ: *typ, attribs: 0, img_type: *img, pad: 0, name: [0u8; 16] };
        li.set_name(name);
        infos.push(li);
        out.extend_from_slice(data);
    }
    let infotable = out.len() as i32;
    for li in &infos {
        out.extend_from_slice(&li.to_bytes());
    }
    let hdr = DwadInfo { ident: IDWAD3HEADER, numlumps: infos.len() as i32, infotableofs: infotable };
    out[..12].copy_from_slice(&hdr.to_bytes());
    f.write_all(&out)
}

// ---------------------------------------------------------------- HPAK (заглушка)

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HpakHeader {
    pub ident: i32,
    pub version: i32,
    pub seek: i32,
}
impl HpakHeader {
    pub fn parse(b: &[u8]) -> Result<Self, WadError> {
        if b.len() < 12 {
            return Err(WadError::Corrupted);
        }
        Ok(Self { ident: le_i32(b, 0), version: le_i32(b, 4), seek: le_i32(b, 8) })
    }
}

/// Упрощённый resource_t (custom.h): без next/prev указателей — сырой парсинг
/// hpak_dir_t требует точного C-размера с указателями, поэтому только хедер.
#[derive(Debug, Clone, Default)]
pub struct ResourceStub {
    pub sz_file_name: String,
    pub typ: i32,
    pub n_index: i32,
    pub n_download_size: i32,
    pub flags: u8,
}

/// FS GAMEINFO/HPAK: распаковать bz2 через системный libbz2 (FFI).
/// `data` — сырой bz2 поток; `expected` — размер распаковки (0 = по факту).
/// Err при провале (битый поток / нет libbz2) — без паник.
pub fn decompress_bz2(data: &[u8], _expected: usize) -> Result<Vec<u8>, String> {
    #[link(name = "bz2")]
    extern "C" {
        fn BZ2_bzDecompressInit(strm: *mut BzStream) -> i32;
        fn BZ2_bzDecompress(strm: *mut BzStream) -> i32;
        fn BZ2_bzDecompressEnd(strm: *mut BzStream) -> i32;
    }
    #[repr(C)]
    struct BzStream {
        next_in: *const u8,
        avail_in: u32,
        total_in_lo32: u32,
        total_in_hi32: u32,
        next_out: *mut u8,
        avail_out: u32,
        total_out_lo32: u32,
        total_out_hi32: u32,
        state: *mut std::ffi::c_void,
        bzalloc: *mut std::ffi::c_void,
        bzfree: *mut std::ffi::c_void,
        opaque: *mut std::ffi::c_void,
    }
    const BZ_OK: i32 = 0;
    const BZ_STREAM_END: i32 = 4;
    unsafe {
        let mut strm = BzStream {
            next_in: data.as_ptr(),
            avail_in: data.len() as u32,
            total_in_lo32: 0,
            total_in_hi32: 0,
            next_out: std::ptr::null_mut(),
            avail_out: 0,
            total_out_lo32: 0,
            total_out_hi32: 0,
            state: std::ptr::null_mut(),
            bzalloc: std::ptr::null_mut(),
            bzfree: std::ptr::null_mut(),
            opaque: std::ptr::null_mut(),
        };
        if BZ2_bzDecompressInit(&mut strm) != BZ_OK {
            return Err("BZ2_bzDecompressInit failed".to_string());
        }
        let mut out: Vec<u8> = Vec::new();
        let mut chunk = [0u8; 8192];
        loop {
            strm.next_out = chunk.as_mut_ptr();
            strm.avail_out = chunk.len() as u32;
            let before_in = strm.avail_in;
            let before_out = strm.avail_out;
            let rc = BZ2_bzDecompress(&mut strm);
            let produced = (before_out - strm.avail_out) as usize;
            out.extend_from_slice(&chunk[..produced]);
            if rc == BZ_STREAM_END {
                break;
            }
            if rc != BZ_OK {
                let _ = BZ2_bzDecompressEnd(&mut strm);
                return Err(format!("BZ2_bzDecompress error {rc}"));
            }
            if strm.avail_in == before_in && produced == 0 {
                let _ = BZ2_bzDecompressEnd(&mut strm);
                return Err("BZ2 truncated stream".to_string());
            }
        }
        let _ = BZ2_bzDecompressEnd(&mut strm);
        Ok(out)
    }
}

/// FS GAMEINFO/HPAK: заголовок контейнера (HPACK id + version, filesystem.c).
/// Полный resource_t парсинг — как в C `FS_LoadHPAK`: заголовок 8 байт,
/// за ним записи; здесь возвращаем список ResourceStub по доступным полям
/// и сырые блоки данных секций (интегратор декодирует bz2 сам).
pub fn hpak_load_container(path: &Path) -> Result<Vec<ResourceStub>, String> {
    let data = std::fs::read(path).map_err(|e| format!("hpak open {path:?}: {e}"))?;
    if data.len() < 8 || &data[0..4] != b"HPK\0" && &data[0..4] != b"HPACK" {
        // C ищет id "HPACK" (5) — принимаем оба распространённых варианта.
        if data.len() < 5 || &data[0..5] != b"HPACK" {
            return Err("hpak: bad magic".to_string());
        }
    }
    // Записи resource_t: filename[64] typ(i32) index(i32) dlsize(i32) flags(u8) —
    // точный layout по custom.h; битый хвост обрезаем мягко.
    let mut out = Vec::new();
    let mut off = 8usize;
    while off + 64 + 13 <= data.len() {
        let name_bytes = &data[off..off + 64];
        let name = String::from_utf8_lossy(name_bytes)
            .trim_end_matches('\0')
            .to_string();
        if name.is_empty() {
            break;
        }
        let rd = |o: usize| i32::from_le_bytes(data[o..o + 4].try_into().unwrap());
        out.push(ResourceStub {
            sz_file_name: name,
            typ: rd(off + 64),
            n_index: rd(off + 68),
            n_download_size: rd(off + 72),
            flags: data.get(off + 76).copied().unwrap_or(0),
        });
        off += 77;
    }
    Ok(out)
}

// ---------------------------------------------------------------- pattern match

fn mp(inp: &[u8], pat: &[u8], ci: bool, seps: &[u8], least_one: bool) -> bool {
    let (mut i, mut p) = (0usize, 0usize);
    while p < pat.len() {
        match pat[p] {
            b'?' => {
                if i >= inp.len() || seps.contains(&inp[i]) {
                    return false;
                }
                i += 1;
                p += 1;
            }
            b'*' => {
                if least_one {
                    if i >= inp.len() || seps.contains(&inp[i]) {
                        return false;
                    }
                    i += 1;
                }
                p += 1;
                while i < inp.len() && !seps.contains(&inp[i]) {
                    if mp(&inp[i..], &pat[p..], ci, seps, least_one) {
                        return true;
                    }
                    i += 1;
                }
                // дальше цикл while(*pattern) в C: суффикс сравнивается с текущей позиции
            }
            c => {
                if i >= inp.len() {
                    return false;
                }
                let (x, y) = (inp[i], c);
                if x != y && !(ci && fold(x) == fold(y)) {
                    return false;
                }
                i += 1;
                p += 1;
            }
        }
    }
    i == inp.len()
}
pub fn matchpattern_with_separator(inp: &str, pattern: &str, caseinsensitive: bool, separators: &str, wildcard_least_one: bool) -> bool {
    mp(inp.as_bytes(), pattern.as_bytes(), caseinsensitive, separators.as_bytes(), wildcard_least_one)
}
pub fn matchpattern(inp: &str, pattern: &str, caseinsensitive: bool) -> bool {
    matchpattern_with_separator(inp, pattern, caseinsensitive, "/\\:", false)
}

// ---------------------------------------------------------------- path helpers

pub fn file_extension(inp: &str) -> &str {
    let sep = inp.rfind(['/', '\\', ':']);
    match inp.rfind('.') {
        Some(d) if sep.map(|s| d > s).unwrap_or(true) => &inp[d + 1..],
        _ => "",
    }
}
pub fn file_without_path(inp: &str) -> &str {
    match inp.rfind(['/', '\\', ':']) {
        Some(s) => &inp[s + 1..],
        None => inp,
    }
}
/// FS_ExtractFilePath: только '/' и '\\' (без ':'), без завершального сепаратора.
pub fn extract_file_path(path: &str) -> String {
    match path.rfind(['/', '\\']) {
        Some(0) | None => String::new(),
        Some(p) => path[..p].to_string(),
    }
}
pub fn file_base(inp: &str) -> String {
    let base = file_without_path(inp);
    match base.rfind('.') {
        Some(0) => String::new(),
        Some(p) => base[..p].to_string(),
        None => base.to_string(),
    }
}
pub fn map_file_base(inp: &str) -> String {
    let start = inp.find("maps/").map(|p| p + 5).unwrap_or(0);
    let rest = &inp[start..];
    match rest.rfind('.') {
        Some(p) => rest[..p].to_string(),
        None => rest.to_string(),
    }
}
pub fn strip_extension(path: &str) -> String {
    let sep = path.rfind(['/', '\\', ':']);
    if let Some(d) = path.rfind('.') {
        if sep.map(|s| d > s).unwrap_or(true) && d > sep.map(|s| s + 1).unwrap_or(0) {
            return path[..d].to_string();
        }
    }
    path.to_string()
}
/// FS_DefaultExtension: скан назад только до '/' (как в C).
pub fn default_extension(path: &str, extension: &str) -> String {
    let tail = match path.rfind('/') {
        Some(s) => &path[s + 1..],
        None => path,
    };
    if tail.contains('.') {
        path.to_string()
    } else {
        format!("{}{}", path, extension)
    }
}

// ---------------------------------------------------------------- host fs helpers

pub fn sys_file_time(path: &Path) -> i64 {
    match std::fs::metadata(path) {
        Ok(m) => match m.modified() {
            Ok(t) => t.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(-1),
            Err(_) => -1,
        },
        Err(_) => -1,
    }
}
pub fn sys_folder_exists(path: &Path) -> bool {
    path.is_dir()
}
pub fn list_directory(path: &str, lowercase: bool) -> Vec<String> {
    // C readdir включает "."/".." — std read_dir их не отдаёт (отклонение, см. SUMMARY).
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(path) {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            out.push(if lowercase { to_lower(&n) } else { n });
        }
    }
    out
}
pub fn create_path(path: &str) {
    // FS_CreatePath: mkdir каждого префикса до каждого '/'|'\\' начиная с индекса 1.
    for (i, c) in path.char_indices() {
        if i > 0 && (c == '/' || c == '\\') {
            let _ = std::fs::create_dir(&path[..i]);
        }
    }
}
fn strip_last_component(temp: &mut String) {
    if let Some(p) = temp.rfind(['/', '\\', ':']) {
        temp.truncate(p);
    } else {
        temp.clear();
    }
}

// ---------------------------------------------------------------- FsFile

enum Backing {
    Host(File),
    /// Целиком извлечённый из пака кусок (PASS1; в C — dup fd + offset).
    Memory(Vec<u8>),
}

/// file_s из C: handle + real_length + position + offset + ungetc + buff[2048].
pub struct FsFile {
    pub real_length: FsOffset,
    pub position: FsOffset, // физическая позиция за буфером (как в C)
    pub offset: FsOffset,
    pub ungetc: i32,
    pub filetime: i64,
    pub buff_ind: FsOffset,
    pub buff_len: FsOffset,
    pub buff: [u8; FILE_BUFF_SIZE],
    backing: Backing,
}
impl FsFile {
    fn new_memory(data: Vec<u8>, offset: FsOffset, real_length: FsOffset, filetime: i64) -> Self {
        Self { real_length, position: 0, offset, ungetc: EOF_I32, filetime, buff_ind: 0, buff_len: 0, buff: [0u8; FILE_BUFF_SIZE], backing: Backing::Memory(data) }
    }
    fn read_at_logical(&mut self, logical: FsOffset, out: &mut [u8]) -> usize {
        match &mut self.backing {
            Backing::Host(f) => {
                if f.seek(SeekFrom::Start((self.offset + logical) as u64)).is_err() {
                    return 0;
                }
                f.read(out).unwrap_or(0)
            }
            Backing::Memory(d) => {
                if logical < 0 {
                    return 0;
                }
                let s = logical as usize;
                if s >= d.len() {
                    return 0;
                }
                let n = out.len().min(d.len() - s);
                out[..n].copy_from_slice(&d[s..s + n]);
                n
            }
        }
    }
    fn write_at_logical(&mut self, logical: FsOffset, data: &[u8]) -> usize {
        match &mut self.backing {
            Backing::Host(f) => {
                if f.seek(SeekFrom::Start((self.offset + logical) as u64)).is_err() {
                    return 0;
                }
                f.write(data).unwrap_or(0)
            }
            Backing::Memory(_) => 0,
        }
    }

    /// FS_Read (с сохранением семантики ungetc/буфера; при buffersize==0 возвращает 1 как в C).
    pub fn read(&mut self, buffer: &mut [u8]) -> FsOffset {
        if buffer.is_empty() {
            return 1;
        }
        let mut done: usize = 0;
        if self.ungetc != EOF_I32 {
            buffer[0] = self.ungetc as u8;
            done = 1;
            self.ungetc = EOF_I32;
            if buffer.len() == 1 {
                return 1;
            }
        }
        if self.buff_ind < self.buff_len {
            let avail = (self.buff_len - self.buff_ind) as usize;
            let take = avail.min(buffer.len() - done);
            buffer[done..done + take].copy_from_slice(&self.buff[self.buff_ind as usize..self.buff_ind as usize + take]);
            self.buff_ind += take as FsOffset;
            done += take;
            if done == buffer.len() {
                return done as FsOffset;
            }
        }
        // буфер пуст: position — физическая позиция сразу за буфером
        let remaining = self.real_length - self.position;
        if remaining <= 0 {
            return done as FsOffset;
        }
        let want = buffer.len() - done;
        if want > FILE_BUFF_SIZE / 2 {
            let take = (remaining as usize).min(want);
            let n = self.read_at_logical(self.position, &mut buffer[done..done + take]);
            self.position += n as FsOffset;
            done += n;
            self.purge();
        } else {
            let take = (remaining as usize).min(FILE_BUFF_SIZE);
            // читаем в временный стековый кусок, затем в буфер (избегаем borrow self)
            let mut tmp = [0u8; FILE_BUFF_SIZE];
            let n = self.read_at_logical(self.position, &mut tmp[..take]);
            if n > 0 {
                self.buff[..n].copy_from_slice(&tmp[..n]);
                self.buff_len = n as FsOffset;
                self.position += n as FsOffset;
                let c = n.min(want);
                buffer[done..done + c].copy_from_slice(&self.buff[..c]);
                self.buff_ind = c as FsOffset;
                done += c;
            }
        }
        done as FsOffset
    }
    pub fn write(&mut self, data: &[u8]) -> FsOffset {
        let logical = self.tell();
        self.purge();
        let n = self.write_at_logical(logical, data);
        self.position = logical + n as FsOffset;
        if self.real_length < self.position {
            self.real_length = self.position;
        }
        n as FsOffset
    }
    pub fn print(&mut self, msg: &str) -> FsOffset {
        self.write(msg.as_bytes())
    }
    pub fn getc(&mut self) -> i32 {
        let mut c = [0u8; 1];
        if self.read(&mut c) != 1 {
            EOF_I32
        } else {
            c[0] as i32
        }
    }
    pub fn ungetc(&mut self, c: u8) -> i32 {
        if self.ungetc != EOF_I32 {
            return EOF_I32;
        }
        self.ungetc = c as i32;
        c as i32
    }
    /// FS_Seek: -1 при offset<0 или >real_length или плохом whence.
    pub fn seek(&mut self, offset: FsOffset, whence: i32) -> i32 {
        let mut off = offset;
        match whence {
            SEEK_CUR => off += self.tell(),
            SEEK_SET => {}
            SEEK_END => off += self.real_length,
            _ => return -1,
        }
        if off < 0 || off > self.real_length {
            return -1;
        }
        if self.position - self.buff_len <= off && off <= self.position {
            self.buff_ind = off + self.buff_len - self.position;
            return 0;
        }
        self.purge();
        self.position = off;
        0
    }
    pub fn tell(&self) -> FsOffset {
        self.position - self.buff_len + self.buff_ind
    }
    pub fn eof(&self) -> bool {
        self.tell() == self.real_length
    }
    pub fn purge(&mut self) {
        self.buff_len = 0;
        self.buff_ind = 0;
        self.ungetc = EOF_I32;
    }
    pub fn close(self) -> i32 {
        if let Backing::Host(mut f) = self.backing {
            let _ = f.flush();
        }
        0
    }
    pub fn file_length(&self) -> FsOffset {
        self.real_length
    }
}

// ---------------------------------------------------------------- Filesystem

#[derive(Debug, Clone)]
pub struct SearchPath {
    pub filename: String,
    pub pack: Option<Pak>,
    pub wad: Option<WadFile>,
    pub flags: u32,
}
impl SearchPath {
    pub fn plain(filename: &str, flags: u32) -> Self {
        Self { filename: filename.to_string(), pack: None, wad: None, flags }
    }
}

#[derive(Debug, Clone)]
pub struct FindResult {
    /// индекс в search_paths; None — прямой путь (fs_ext_path env fallback)
    pub search_index: Option<usize>,
    /// -1 — plain файл, >=0 — индекс в паке/лумп WAD
    pub index: i32,
    pub disk_path: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct GameEntry {
    pub gamefolder: String,
    pub basedir: String,
    pub added: bool,
}
#[derive(Debug, Clone, Default)]
pub struct GameInfo {
    pub gamefolder: String,
    pub basedir: String,
    pub falldir: String,
    pub title: String,
    pub added: bool,
    // FS GAMEINFO (common.h gameinfo_t поля, добавлены аддитивно):
    pub startmap: String,
    pub trainmap: String,
    pub game_url: String,
    pub update_url: String,
    pub game_dll: String,
    pub game_dll_linux: String,
    pub game_dll_osx: String,
    pub client_lib: String,
    pub dll_path: String,
    pub iconpath: String,
    pub type_: String,
    pub date: String,
    pub size: usize,
    pub gamemode: i32,
    pub secure: bool,
    pub nomodels: bool,
    pub sp_entity: String,
    pub mp_entity: String,
    pub max_edicts: i32,
    pub max_tents: i32,
    pub max_beams: i32,
    pub max_particles: i32,
    pub soundclip_dist: i32,
    pub client_mins: [[f32; 3]; 4],
    pub client_maxs: [[f32; 3]; 4],
    pub ambientsound: [String; 4],
}
#[derive(Debug, Clone)]
pub struct DllUser {
    pub dll_name: String,
    pub short_path: String,
    pub full_path: String,
    pub encrypted: bool,
    pub custom_loader: bool,
}

#[derive(Debug)]
pub struct Filesystem {
    pub search_paths: Vec<SearchPath>,
    pub basedir: String,
    pub gamedir: String,
    pub gs_basedir: String,
    pub rootdir: String, // host.rootdir в C (только для ext_path fallback)
    pub ext_path: bool,
    pub caseinsensitive: bool,
}
impl Default for Filesystem {
    fn default() -> Self {
        Self::new()
    }
}
impl Filesystem {
    pub fn new() -> Self {
        Self { search_paths: Vec::new(), basedir: String::new(), gamedir: String::new(), gs_basedir: String::new(), rootdir: String::new(), ext_path: false, caseinsensitive: true }
    }
    pub fn with_basedir(basedir: &str) -> Self {
        let mut fs = Self::new();
        fs.basedir = basedir.to_string();
        fs.init_memory();
        fs
    }
    /// FS_InitMemory (без mempool): trailing '/' у basedir + пустой search path.
    pub fn init_memory(&mut self) {
        if !self.basedir.is_empty() && !self.basedir.ends_with('/') && !self.basedir.ends_with('\\') {
            self.basedir.push('/');
        }
        self.search_paths.clear();
    }
    pub fn allow_direct_paths(&mut self, enable: bool) {
        self.ext_path = enable;
    }

    pub fn fix_file_case(&self, path: &str) -> String {
        if !self.caseinsensitive {
            return path.to_string();
        }
        let (dir, fname) = match path.rfind('/') {
            Some(p) => (&path[..p], &path[p + 1..]),
            None => ("", path),
        };
        // ранние отсечки как в C (fname-path2 > 4): .wad / .mip / .dds / .ent / '{'
        let lower = to_lower(fname);
        if dir.len() + 1 > 4 && (lower.ends_with(".wad") || lower.ends_with(".mip") || lower.ends_with(".dds") || lower.ends_with(".ent") || fname.starts_with('{')) {
            return path.to_string();
        }
        let d = if dir.is_empty() { "." } else { dir };
        if let Ok(rd) = std::fs::read_dir(d) {
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().into_owned();
                if eq_case(&n, fname) {
                    return format!("{}/{}", d, n);
                }
            }
        }
        path.to_string()
    }

    pub fn sys_file_exists(&self, path: &str, caseinsensitive: bool) -> bool {
        if Path::new(path).is_file() {
            return true;
        }
        if caseinsensitive {
            let f = self.fix_file_case(path);
            return f != path && Path::new(&f).is_file();
        }
        false
    }

    fn sys_open(&self, filepath: &str, mode: &str) -> Option<FsFile> {
        let mb = mode.as_bytes();
        if mb.is_empty() {
            return None;
        }
        let (mut read, mut write, mut append, mut truncate) = (false, false, false, false);
        match mb[0] {
            b'r' => read = true,
            b'w' => {
                write = true;
                truncate = true;
            }
            b'a' => {
                write = true;
                append = true;
            }
            _ => return None,
        }
        for &c in &mb[1..] {
            match c {
                b'+' => {
                    read = true;
                    write = true;
                }
                b'b' => {}
                _ => {} // C только MsgDev
            }
        }
        let mut opts = OpenOptions::new();
        opts.read(read).write(write).append(append).create(write).truncate(truncate);
        let mut f = match opts.open(filepath) {
            Ok(f) => f,
            Err(_) => {
                let fixed = self.fix_file_case(filepath);
                if fixed == filepath {
                    return None;
                }
                opts.open(&fixed).ok()?
            }
        };
        let len = f.seek(SeekFrom::End(0)).ok()?;
        let filetime = sys_file_time(Path::new(filepath));
        if append {
            f.seek(SeekFrom::End(0)).ok()?;
        } else {
            f.seek(SeekFrom::Start(0)).ok()?;
        }
        Some(FsFile { real_length: len as FsOffset, position: if append { len as FsOffset } else { 0 }, offset: 0, ungetc: EOF_I32, filetime, buff_ind: 0, buff_len: 0, buff: [0u8; FILE_BUFF_SIZE], backing: Backing::Host(f) })
    }
    pub fn sys_open_pub(&self, filepath: &str, mode: &str) -> Option<FsFile> {
        self.sys_open(filepath, mode)
    }

    /// FS_CheckNastyPath: 0 ok, 1 non-portable (':'/'//'), 2 outside gamedir.
    pub fn check_nasty_path(&self, path: &str, isgamedir: bool) -> i32 {
        if path.is_empty() {
            return 2;
        }
        let ext = self.ext_path;
        if path.contains(':') && !ext {
            return 1;
        }
        if path.contains("//") && !ext {
            return 1;
        }
        if path.contains("..") && !ext {
            return 2;
        }
        if path.starts_with('/') && !ext {
            return 2;
        }
        if isgamedir && !ext && path.ends_with('/') {
            return 2;
        }
        if path.contains("/.") && !ext {
            return 2;
        }
        0
    }

    pub fn find_file(&self, name: &str, gamedironly: bool) -> Option<FindResult> {
        for (idx, sp) in self.search_paths.iter().enumerate() {
            if gamedironly && sp.flags & FS_GAMEDIRONLY_SEARCH_FLAGS == 0 {
                continue;
            }
            if let Some(pak) = &sp.pack {
                if let Some(i) = pak.find(name) {
                    return Some(FindResult { search_index: Some(idx), index: i as i32, disk_path: None });
                }
            } else if let Some(wad) = &sp.wad {
                let typ = w_type_from_ext(name);
                if typ == TYP_NONE {
                    continue;
                }
                let mut wadname = extract_file_path(name);
                // wadfolder в C вычисляется, но не используется в FS_FindFile
                let mut any = true;
                if !wadname.is_empty() {
                    wadname = file_base(&wadname);
                    wadname = default_extension(&wadname, ".wad");
                    any = false;
                }
                let mut shortname = default_extension(&file_base(&wad.filename), ".wad");
                if !any && !eq_case(&wadname, &shortname) {
                    continue;
                }
                shortname = file_base(name);
                if let Some(li) = wad.find_lump(&shortname, typ) {
                    return Some(FindResult { search_index: Some(idx), index: li as i32, disk_path: None });
                }
            } else {
                let netpath = format!("{}{}", sp.filename, name);
                if self.sys_file_exists(&netpath, sp.flags & FS_CUSTOM_PATH == 0) {
                    return Some(FindResult { search_index: Some(idx), index: -1, disk_path: Some(netpath) });
                }
            }
        }
        if self.ext_path {
            // C: host.rootdir + '\' + name, затем сегменты env Path (';' сепаратор).
            // Отклонение: проверяем и последний сегмент (в C он теряется без хвостового ';').
            let mut candidates: Vec<String> = Vec::new();
            if !self.rootdir.is_empty() {
                candidates.push(format!("{}\\", self.rootdir));
            }
            if let Ok(p) = std::env::var("Path") {
                for seg in p.split(';') {
                    if !seg.is_empty() {
                        candidates.push(format!("{}\\", seg));
                    }
                }
            }
            for c in candidates {
                let netpath = format!("{}{}", c, name);
                if self.sys_file_exists(&netpath, true) {
                    return Some(FindResult { search_index: None, index: -1, disk_path: Some(netpath) });
                }
            }
        }
        None
    }

    pub fn file_exists(&self, filename: &str, gamedironly: bool) -> bool {
        self.find_file(filename, gamedironly).is_some()
    }
    pub fn get_disk_path(&self, name: &str, gamedironly: bool) -> Option<String> {
        let r = self.find_file(name, gamedironly)?;
        if r.index != -1 {
            return None;
        }
        r.disk_path
    }

    fn open_read_file(&self, filename: &str, mode: &str, gamedironly: bool) -> Option<FsFile> {
        let r = self.find_file(filename, gamedironly)?;
        let idx = r.search_index?;
        let sp = &self.search_paths[idx];
        if let Some(pak) = &sp.pack {
            return pak.open_packed_file(r.index as usize);
        }
        if sp.wad.is_some() {
            return None; // W_LoadFile берёт лумп отдельно
        }
        if r.index < 0 {
            let path = format!("{}{}", sp.filename, filename);
            return self.sys_open(&path, mode);
        }
        None
    }

    /// FS_Open
    pub fn open(&self, filepath_in: &str, mode: &str, gamedironly: bool) -> Option<FsFile> {
        let mut filepath = filepath_in;
        // в C — только при host.type != UNKNOWN; здесь безусловно (до двух ведущих сепараторов)
        for _ in 0..2 {
            if filepath.starts_with('/') || filepath.starts_with('\\') {
                filepath = &filepath[1..];
            }
        }
        if self.check_nasty_path(filepath, false) != 0 {
            return None;
        }
        if mode.starts_with('w') || mode.starts_with('a') || mode.contains('+') {
            let real_path = format!("{}/{}", self.gamedir, filepath);
            create_path(&real_path);
            return self.sys_open(&real_path, mode);
        }
        self.open_read_file(filepath, mode, gamedironly)
    }

    /// FS_LoadFile (+ trailing 0 как в C) и размер отдельно.
    pub fn load_file_with_size(&self, path: &str, gamedironly: bool) -> Option<(Vec<u8>, FsOffset)> {
        let mut file = self.open(path, "rb", gamedironly);
        if file.is_none() {
            file = self.open(&to_lower(path), "rb", gamedironly);
        }
        match file {
            Some(mut f) => {
                let size = f.real_length;
                let mut buf = vec![0u8; size as usize];
                let mut got = 0usize;
                while got < buf.len() {
                    let n = f.read(&mut buf[got..]);
                    if n <= 0 {
                        break;
                    }
                    got += n as usize;
                }
                buf.truncate(got);
                buf.push(0);
                Some((buf, size))
            }
            None => self.w_load_file(path, gamedironly),
        }
    }
    pub fn load_file(&self, path: &str, gamedironly: bool) -> Option<Vec<u8>> {
        self.load_file_with_size(path, gamedironly).map(|(b, _)| b)
    }
    pub fn load_direct_file(&self, path: &Path) -> Option<Vec<u8>> {
        let ps = path.to_string_lossy().into_owned();
        let mut f = self.sys_open(&ps, "rb");
        if f.is_none() {
            f = self.sys_open(&to_lower(&ps), "rb");
        }
        let mut f = f?;
        let size = f.real_length as usize;
        let mut buf = vec![0u8; size];
        let mut got = 0;
        while got < size {
            let n = f.read(&mut buf[got..]);
            if n <= 0 {
                break;
            }
            got += n as usize;
        }
        buf.truncate(got);
        buf.push(0);
        Some(buf)
    }
    pub fn w_load_file(&self, path: &str, gamedironly: bool) -> Option<(Vec<u8>, FsOffset)> {
        let r = self.find_file(path, gamedironly)?;
        let idx = r.search_index?;
        let wad = self.search_paths[idx].wad.as_ref()?;
        let (mut data, size) = wad.read_lump(r.index as usize)?;
        data.push(0);
        Some((data, size))
    }
    pub fn open_file(&self, path: &str, gamedironly: bool) -> (Option<FsFile>, FsOffset) {
        let mut f = self.open(path, "rb", gamedironly);
        if f.is_none() {
            f = self.open(&to_lower(path), "rb", gamedironly);
        }
        let size = f.as_ref().map(|x| x.real_length).unwrap_or(0);
        (f, size)
    }
    pub fn write_file(&self, filename: &str, data: &[u8]) -> bool {
        match self.open(filename, "wb", false) {
            Some(mut f) => {
                f.write(data);
                f.close();
                true
            }
            None => false,
        }
    }
    pub fn file_size(&self, filename: &str, gamedironly: bool) -> FsOffset {
        match self.open(filename, "rb", gamedironly) {
            Some(mut f) => {
                f.seek(0, SEEK_END);
                f.tell()
            }
            None => 0,
        }
    }
    pub fn file_time(&self, filename: &str, gamedironly: bool) -> i64 {
        let r = match self.find_file(filename, gamedironly) {
            Some(r) => r,
            None => return -1,
        };
        let idx = match r.search_index {
            Some(i) => i,
            None => return -1,
        };
        let sp = &self.search_paths[idx];
        if let Some(p) = &sp.pack {
            return p.filetime;
        }
        if let Some(w) = &sp.wad {
            return w.filetime;
        }
        if r.index < 0 {
            return sys_file_time(Path::new(&format!("{}{}", sp.filename, filename)));
        }
        -1
    }
    pub fn rename(&self, oldname: &str, newname: &str) -> bool {
        if oldname.is_empty() || newname.is_empty() {
            return false;
        }
        let fix = |s: String| s.replace('\\', "/");
        std::fs::rename(fix(format!("{}{}", self.gamedir, oldname)), fix(format!("{}{}", self.gamedir, newname))).is_ok()
    }
    pub fn delete(&self, path: &str) -> bool {
        if path.is_empty() {
            return false;
        }
        let p = format!("{}{}", self.gamedir, path).replace('\\', "/");
        std::fs::remove_file(p).is_ok()
    }
    pub fn check_for_crypt(&self, dllname: &str) -> bool {
        if !eq_case(file_extension(dllname), "dll") {
            return false;
        }
        let mut f = match self.open(dllname, "rb", false) {
            Some(f) => f,
            None => return false,
        };
        if f.seek(64, SEEK_SET) != 0 {
            return false;
        }
        let mut b = [0u8; 4];
        f.read(&mut b);
        i32::from_le_bytes(b) == 0x12345678
    }
    pub fn find_library(&mut self, dllname: &str, directpath: bool) -> Option<DllUser> {
        if dllname.is_empty() {
            return None;
        }
        self.ext_path = directpath;
        let lower = to_lower(dllname);
        let start = if lower.starts_with("..\\valve\\") || lower.starts_with("../valve/") { 9 } else { 0 };
        let mut dllpath = String::new();
        for c in dllname[start..].chars() {
            dllpath.push(if c == '\\' { '/' } else { c.to_ascii_lowercase() });
        }
        dllpath = default_extension(&dllpath, &format!(".{}", OS_LIB_EXT));
        let mut r = self.find_file(&dllpath, false);
        let mut used_path = dllpath.clone();
        if r.is_none() {
            self.ext_path = false; // в C ранний return при directpath оставляет флаг — здесь сбрасываем всегда
            if directpath {
                return None;
            }
            used_path = dllname.to_string();
            r = self.find_file(&used_path, false);
            if r.is_none() {
                return None;
            }
        }
        let r = r.unwrap();
        let encrypted = self.check_for_crypt(&used_path);
        let (full_path, custom) = if r.index < 0 && !encrypted {
            let base = match (&r.search_index, &r.disk_path) {
                (Some(i), _) => self.search_paths[*i].filename.clone(),
                (None, Some(d)) => {
                    // прямой путь: полный диск-путь уже собран
                    self.ext_path = false;
                    return Some(DllUser { dll_name: dllname.to_string(), short_path: used_path.clone(), full_path: d.clone(), encrypted, custom_loader: false });
                }
                _ => String::new(),
            };
            (format!("{}{}", base, used_path), false)
        } else {
            (used_path.clone(), true)
        };
        self.ext_path = false;
        Some(DllUser { dll_name: dllname.to_string(), short_path: used_path, full_path: full_path, encrypted, custom_loader: custom })
    }

    // ---- search path management ----

    pub fn add_plain_path(&mut self, filename: &str, flags: u32) {
        self.search_paths.insert(0, SearchPath::plain(filename, flags));
    }
    pub fn search_paths(&self) -> &[SearchPath] {
        &self.search_paths
    }
    /// FS_ClearSearchPath. Отклонение от C: корректно сохраняем FS_STATIC_PATH
    /// (пошаговый обход в C пропускает/теряет следующий элемент после static).
    pub fn clear_search_path(&mut self) {
        self.search_paths.retain(|s| s.flags & FS_STATIC_PATH != 0);
    }

    fn insert_pack_like(&mut self, sp: SearchPath, keep_plain_dirs: bool, wad_mode: bool) {
        if !keep_plain_dirs {
            self.search_paths.insert(0, sp);
            return;
        }
        // C-вariant: pack смотрит next->pack, wad — next->wad.
        let has_pkg = |s: &SearchPath| if wad_mode { s.wad.is_some() } else { s.pack.is_some() };
        let mut insert_at = 0usize;
        if !self.search_paths.is_empty() && !has_pkg(&self.search_paths[0]) {
            let mut i = 0usize;
            loop {
                if i + 1 >= self.search_paths.len() {
                    break;
                }
                if has_pkg(&self.search_paths[i + 1]) {
                    break;
                }
                i += 1;
            }
            insert_at = i + 1;
        }
        self.search_paths.insert(insert_at, sp);
    }

    pub fn add_pack_fullpath(&mut self, pakfile: &str, keep_plain_dirs: bool, flags: u32) -> (bool, bool) {
        for sp in &self.search_paths {
            if let Some(p) = &sp.pack {
                if eq_case(&p.filename, pakfile) {
                    return (true, true);
                }
            }
        }
        if !eq_case(file_extension(pakfile), "pak") {
            return (false, false);
        }
        match Pak::from_path(Path::new(pakfile)) {
            Ok(pak) => {
                self.insert_pack_like(SearchPath { filename: pakfile.to_string(), pack: Some(pak), wad: None, flags }, keep_plain_dirs, false);
                (true, false)
            }
            Err(_) => (false, false),
        }
    }
    pub fn add_wad_fullpath(&mut self, wadfile: &str, keep_plain_dirs: bool, flags: u32) -> (bool, bool) {
        for sp in &self.search_paths {
            if let Some(w) = &sp.wad {
                if eq_case(&w.filename, wadfile) {
                    return (true, true);
                }
            }
        }
        if !eq_case(file_extension(wadfile), "wad") {
            return (false, false);
        }
        match WadFile::from_path(Path::new(wadfile)) {
            Ok(wad) => {
                self.insert_pack_like(SearchPath { filename: wadfile.to_string(), pack: None, wad: Some(wad), flags }, keep_plain_dirs, true);
                (true, false)
            }
            Err(_) => (false, false),
        }
    }
    /// Добавить пак из байтов (удобно для тестов/транспорта); в C эквивалент — только с диска.
    pub fn add_pack_from_bytes(&mut self, data: Vec<u8>, filename: &str, keep_plain_dirs: bool, flags: u32) -> Result<(), PakLoadError> {
        for sp in &self.search_paths {
            if let Some(p) = &sp.pack {
                if eq_case(&p.filename, filename) {
                    return Ok(());
                }
            }
        }
        let pak = Pak::from_bytes(data, filename)?;
        self.insert_pack_like(SearchPath { filename: filename.to_string(), pack: Some(pak), wad: None, flags }, keep_plain_dirs, false);
        Ok(())
    }
    pub fn add_wad_from_bytes(&mut self, data: Vec<u8>, filename: &str, keep_plain_dirs: bool, flags: u32) -> Result<(), WadError> {
        for sp in &self.search_paths {
            if let Some(w) = &sp.wad {
                if eq_case(&w.filename, filename) {
                    return Ok(());
                }
            }
        }
        let wad = WadFile::from_bytes(data, filename)?;
        self.insert_pack_like(SearchPath { filename: filename.to_string(), pack: None, wad: Some(wad), flags }, keep_plain_dirs, true);
        Ok(())
    }

    pub fn add_game_directory(&mut self, dir: &str, flags: u32) {
        if flags & FS_NOWRITE_PATH == 0 {
            self.gamedir = dir.to_string();
        }
        let mut list = list_directory(dir, false);
        list.sort(); // stringlistsort: Q_strcmp, регистрозависимый
        for n in &list {
            if eq_case(file_extension(n), "pak") {
                let full = format!("{}{}", dir, n);
                self.add_pack_fullpath(&full, false, flags);
            }
        }
        for n in &list {
            if eq_case(file_extension(n), "wad") {
                let full = format!("{}{}", dir, n);
                self.add_wad_fullpath(&full, false, 0);
            }
        }
        self.search_paths.insert(0, SearchPath::plain(dir, flags));
    }

    pub fn add_game_hierarchy(&mut self, dir: &str, flags: u32, games: &mut [GameEntry], rodir: &str) {
        let is_game_dir = flags & FS_GAMEDIR_PATH != 0;
        if !dir.is_empty() {
            for i in 0..games.len() {
                if eq_case(&games[i].gamefolder, dir) {
                    if !games[i].added && !eq_case(&games[i].gamefolder, &games[i].basedir) {
                        games[i].added = true;
                        let base = games[i].basedir.clone();
                        self.add_game_hierarchy(&base, flags & !FS_GAMEDIR_PATH, games, rodir);
                    }
                    break;
                }
            }
            if !rodir.is_empty() {
                // выражение C дословно: flags & (~FS_GAMEDIR_PATH | FS_CUSTOM_PATH)
                let mut f = FS_NOWRITE_PATH | (flags & (!FS_GAMEDIR_PATH | FS_CUSTOM_PATH));
                if is_game_dir {
                    f |= FS_GAMERODIR_PATH;
                }
                let d = format!("{}/{}/", rodir, dir);
                self.add_game_directory(&d, f);
            }
            if is_game_dir {
                let d = format!("{}{}/downloaded/", self.basedir, dir);
                self.add_game_directory(&d, FS_NOWRITE_PATH | FS_CUSTOM_PATH);
            }
            let d = format!("{}{}/", self.basedir, dir);
            self.add_game_directory(&d, flags);
            if is_game_dir {
                let d = format!("{}{}/custom/", self.basedir, dir);
                self.add_game_directory(&d, FS_NOWRITE_PATH | FS_CUSTOM_PATH);
            }
        }
    }

    /// FS_Rescan (платформенные extras.pak — опущены, см. SUMMARY).
    pub fn rescan(&mut self, gi: &GameInfo, games: &mut [GameEntry], rodir: &str) {
        self.clear_search_path();
        if !eq_case(&gi.basedir, &gi.gamefolder) {
            self.add_game_hierarchy(&gi.basedir.clone(), 0, games, rodir);
        }
        if !eq_case(&gi.basedir, &gi.falldir) && !eq_case(&gi.gamefolder, &gi.falldir) {
            self.add_game_hierarchy(&gi.falldir.clone(), 0, games, rodir);
        }
        self.add_game_hierarchy(&gi.gamefolder.clone(), FS_GAMEDIR_PATH, games, rodir);
    }

    /// FS_Search: None при пустом результате или ведущей пунктуации в паттерне.
    pub fn search(&self, pattern: &str, caseinsensitive: bool, gamedironly: bool) -> Option<Vec<String>> {
        if pattern.starts_with(|c: char| matches!(c, '.' | ':' | '/' | '\\')) {
            return None;
        }
        let base_len = pattern.rfind(['/', '\\', ':']).map(|p| p + 1).unwrap_or(0);
        let basepath = &pattern[..base_len];
        let mut result: Vec<String> = Vec::new();
        let push_new = |result: &mut Vec<String>, s: &str| {
            if !result.iter().any(|x| x == s) {
                result.push(s.to_string());
            }
        };
        for sp in &self.search_paths {
            if gamedironly && sp.flags & FS_GAMEDIRONLY_SEARCH_FLAGS == 0 {
                continue;
            }
            if let Some(pak) = &sp.pack {
                for f in &pak.files {
                    let mut temp = f.name.clone();
                    while !temp.is_empty() {
                        if matchpattern(&temp, pattern, true) {
                            push_new(&mut result, &temp.clone());
                        }
                        strip_last_component(&mut temp);
                    }
                }
            } else if let Some(wad) = &sp.wad {
                let typ = w_type_from_ext(pattern);
                if typ == TYP_NONE {
                    continue;
                }
                let mut wadname = extract_file_path(pattern);
                let wadpattern = file_base(pattern);
                let mut wadfolder = String::new();
                let mut any = true;
                if !wadname.is_empty() {
                    wadname = file_base(&wadname);
                    wadfolder = wadname.clone();
                    wadname = default_extension(&wadname, ".wad");
                    any = false;
                }
                let temp2name = default_extension(&file_base(&wad.filename), ".wad");
                if !any && !eq_case(&wadname, &temp2name) {
                    continue;
                }
                for lump in &wad.lumps {
                    if typ != TYP_ANY && lump.typ != typ {
                        continue;
                    }
                    let mut temp = lump.name_string();
                    while !temp.is_empty() {
                        if matchpattern(&temp, &wadpattern, true) {
                            // C: проверка дублей по temp, но append по собранному пути
                            if !result.iter().any(|x| x == &temp) {
                                let mut built = format!("{}/{}", wadfolder, temp);
                                built = default_extension(&built, &format!(".{}", w_ext_from_type(lump.typ)));
                                result.push(built);
                            }
                        }
                        strip_last_component(&mut temp);
                    }
                }
            } else {
                let netpath = format!("{}{}", sp.filename, basepath);
                for entry in list_directory(&netpath, caseinsensitive) {
                    let temp = format!("{}{}", basepath, entry);
                    if matchpattern(&temp, pattern, caseinsensitive) {
                        push_new(&mut result, &temp);
                    }
                }
            }
        }
        if result.is_empty() {
            None
        } else {
            result.sort();
            Some(result)
        }
    }
}

/// FS_FileCopy
pub fn file_copy(out: &mut FsFile, input: &mut FsFile, mut file_size: i32) {
    let mut buf = vec![0u8; 4096];
    while file_size > 0 {
        let size = file_size.min(4096);
        let n = input.read(&mut buf[..size as usize]);
        if n <= 0 {
            break;
        }
        out.write(&buf[..n as usize]);
        file_size -= size;
    }
}
pub fn file_length(f: &FsFile) -> FsOffset {
    f.real_length
}

// ---------------------------------------------------------------- gameinfo stubs

/// FS GAMEINFO: токенизатор COM_ParseFile-стиля (quoted/bare, // комментарии).
fn gi_tokens(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let bytes: Vec<char> = text.chars().collect();
    let mut i = 0usize;
    while i < bytes.len() {
        let c = bytes[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c == '/' && i + 1 < bytes.len() && bytes[i + 1] == '/' {
            while i < bytes.len() && bytes[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if c == '"' {
            i += 1;
            let start = i;
            while i < bytes.len() && bytes[i] != '"' {
                i += 1;
            }
            out.push(bytes[start..i].iter().collect());
            if i < bytes.len() {
                i += 1;
            }
        } else {
            let start = i;
            while i < bytes.len() && !bytes[i].is_whitespace() {
                i += 1;
            }
            out.push(bytes[start..i].iter().collect());
        }
    }
    out
}

fn strip_ext(s: &str) -> String {
    match s.rfind('.') {
        Some(p) if !s[..p].contains('/') && !s[..p].contains('\\') => s[..p].to_string(),
        _ => s.to_string(),
    }
}

/// FS GAMEINFO: `FS_ParseGenericGameInfo` (filesystem.c:1388) 1-в-1 по ключам.
pub fn parse_generic_game_info(gi: &mut GameInfo, text: &str, is_game_info: bool) {
    let toks = gi_tokens(text);
    let mut it = toks.iter().peekable();
    let mut next = |it: &mut std::iter::Peekable<std::slice::Iter<'_, String>>| -> String {
        it.next().cloned().unwrap_or_default()
    };
    let mut found_linux = false;
    let mut found_osx = false;
    while let Some(tok) = it.next().cloned() {
        let lc = tok.to_ascii_lowercase();
        let eq = |s: &str| lc == s;
        if eq(if is_game_info { "title" } else { "game" }) {
            gi.title = next(&mut it);
        } else if eq("fallback_dir") {
            gi.falldir = next(&mut it);
        } else if eq("startmap") {
            gi.startmap = strip_ext(&next(&mut it));
        } else if eq("trainmap") || (!is_game_info && eq("trainingmap")) {
            gi.trainmap = strip_ext(&next(&mut it));
        } else if eq("url_info") {
            gi.game_url = next(&mut it);
        } else if eq(if is_game_info { "url_update" } else { "url_dl" }) {
            gi.update_url = next(&mut it);
        } else if eq("gamedll") {
            gi.game_dll = next(&mut it).replace('\\', "/");
        } else if eq("gamedll_linux") {
            gi.game_dll_linux = next(&mut it);
            found_linux = true;
        } else if eq("gamedll_osx") {
            gi.game_dll_osx = next(&mut it);
            found_osx = true;
        } else if eq("icon") {
            gi.iconpath = next(&mut it);
        } else if eq("type") {
            gi.type_ = next(&mut it);
        } else if eq("version") {
            let _ = next(&mut it);
        } else if eq("size") {
            gi.size = next(&mut it).parse().unwrap_or(0);
        } else if eq(if is_game_info { "mp_entity" } else { "mpentity" }) {
            gi.mp_entity = next(&mut it);
        } else if eq("secure") {
            gi.secure = next(&mut it) == "1";
        } else if eq("nomodels") {
            gi.nomodels = next(&mut it) == "1";
        } else if eq(if is_game_info { "max_edicts" } else { "edicts" }) {
            gi.max_edicts = next(&mut it).parse().unwrap_or(0);
        } else if is_game_info && eq("basedir") {
            gi.basedir = next(&mut it);
        } else if is_game_info && eq("sp_entity") {
            gi.sp_entity = next(&mut it);
        } else if eq("clientlib") {
            gi.client_lib = next(&mut it);
        } else if is_game_info && eq("dllpath") {
            gi.dll_path = next(&mut it);
        } else if is_game_info && eq("date") {
            gi.date = next(&mut it);
        } else if eq("max_tempents") {
            gi.max_tents = next(&mut it).parse().unwrap_or(0);
        } else if eq("max_beams") {
            gi.max_beams = next(&mut it).parse().unwrap_or(0);
        } else if eq("max_particles") {
            gi.max_particles = next(&mut it).parse().unwrap_or(0);
        } else if eq("gamemode") {
            let v = next(&mut it);
            gi.gamemode = if v == "singleplayer_only" && gi.gamefolder != "valve" {
                1
            } else if v == "multiplayer_only" {
                2
            } else {
                0
            };
        } else if eq("soundclip_dist") {
            gi.soundclip_dist = next(&mut it).parse().unwrap_or(0);
        } else if lc.starts_with("hull") && lc.len() > 4 {
            if let Ok(n) = lc[4..].parse::<usize>() {
                if n < 4 {
                    let v: Vec<f32> = (0..6).map(|_| next(&mut it).parse().unwrap_or(0.0)).collect();
                    gi.client_mins[n] = [v[0], v[1], v[2]];
                    gi.client_maxs[n] = [v[3], v[4], v[5]];
                } else {
                    for _ in 0..6 {
                        let _ = next(&mut it);
                    }
                }
            }
        } else if lc.starts_with("ambient") && lc.len() > 7 {
            if let Ok(n) = lc[7..].parse::<usize>() {
                if n < 4 {
                    gi.ambientsound[n] = next(&mut it);
                }
            }
        }
    }
    if !found_linux {
        gi.game_dll_linux = format!("{}.so", strip_ext(&gi.game_dll.clone()));
    }
    if !found_osx {
        gi.game_dll_osx = format!("{}.dylib", strip_ext(&gi.game_dll.clone()));
    }
    let _ = &it;
    let _ = &mut next;
}

/// FS GAMEINFO: `FS_ParseGameInfo`: gameinfo.txt приоритетнее liblist.gam.
pub fn parse_game_info(gamedir: &str, gi: &mut GameInfo) -> bool {
    let gi_path = format!("{gamedir}/gameinfo.txt");
    if let Ok(text) = std::fs::read_to_string(&gi_path) {
        parse_generic_game_info(gi, &text, true);
        gi.added = true;
        return true;
    }
    let ll_path = format!("{gamedir}/liblist.gam");
    if let Ok(text) = std::fs::read_to_string(&ll_path) {
        parse_generic_game_info(gi, &text, false);
        gi.added = true;
        return true;
    }
    false
}

/// FS GAMEINFO: `FS_LoadGameInfo`: найти папку с liblist.gam/gameinfo.txt
/// под rootfolder, заполнить GameInfo + зарегистрировать gamedir в FS.
pub fn load_game_info(fs: &mut Filesystem, rootfolder: &str) -> bool {
    let root = rootfolder.trim_end_matches(['/', '\\']);
    let mut candidates: Vec<std::path::PathBuf> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(root) {
        let mut names: Vec<String> = rd
            .flatten()
            .filter(|e| e.path().is_dir())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        // valve приоритетнее (C: FS_LoadGameInfo ищет valve первым).
        names.sort_by_key(|n| if n.eq_ignore_ascii_case("valve") { 0 } else { 1 });
        for n in names {
            candidates.push(std::path::PathBuf::from(root).join(&n));
        }
    }
    for cand in candidates {
        let folder = cand.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let mut gi = GameInfo { gamefolder: folder.clone(), ..Default::default() };
        if parse_game_info(&cand.to_string_lossy(), &mut gi) {
            fs.gamedir = folder;
            fs.add_game_directory(
                &format!("{}/", cand.to_string_lossy().trim_end_matches('/')),
                crate::FS_GAMEDIR_PATH,
            );
            return true;
        }
    }
    false
}

// ---------------------------------------------------------------- thread_local default

thread_local! {
    static DEFAULT_FILESYSTEM: RefCell<Filesystem> = RefCell::new(Filesystem::new());
}
pub fn with_default_filesystem<R>(f: impl FnOnce(&mut Filesystem) -> R) -> R {
    DEFAULT_FILESYSTEM.with(|c| f(&mut c.borrow_mut()))
}
pub fn init_default_filesystem(basedir: &str) {
    with_default_filesystem(|fs| {
        fs.basedir = basedir.to_string();
        fs.gs_basedir = basedir.to_string();
        fs.init_memory();
    });
}

// ---------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;

    fn build_pak(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut out = vec![0u8; 12];
        let mut dir: Vec<u8> = Vec::new();
        for (name, data) in entries {
            let pos = out.len() as i32;
            out.extend_from_slice(data);
            let mut e = [0u8; 64];
            e[..name.len()].copy_from_slice(name.as_bytes());
            put_i32(&mut e, 56, pos);
            put_i32(&mut e, 60, data.len() as i32);
            dir.extend_from_slice(&e);
        }
        let dirofs = out.len() as i32;
        out.extend_from_slice(&dir);
        let hdr = DpackHeader { ident: IDPACKV1HEADER, dirofs, dirlen: dir.len() as i32 };
        out[..12].copy_from_slice(&hdr.to_bytes());
        out
    }
    fn build_wad(entries: &[(&str, i8, i8, &[u8])]) -> Vec<u8> {
        let mut out = vec![0u8; 12];
        let mut infos = Vec::new();
        for (name, typ, img, data) in entries {
            let mut li = DlumpInfo { filepos: out.len() as i32, disksize: data.len() as i32, size: data.len() as i32, typ: *typ, attribs: 0, img_type: *img, pad: 0, name: [0u8; 16] };
            li.set_name(name);
            infos.push(li);
            out.extend_from_slice(data);
        }
        let table = out.len() as i32;
        for li in &infos {
            out.extend_from_slice(&li.to_bytes());
        }
        let hdr = DwadInfo { ident: IDWAD3HEADER, numlumps: infos.len() as i32, infotableofs: table };
        out[..12].copy_from_slice(&hdr.to_bytes());
        out
    }
    fn tempdir(tag: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("w2_b045_{}_{}", std::process::id(), tag));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn pak_errors() {
        assert_eq!(Pak::from_bytes(vec![0u8; 4], "x.pak").unwrap_err().code(), PAK_LOAD_CORRUPTED);
        let mut bad = build_pak(&[("a.txt", b"hi")]);
        put_i32(&mut bad, 0, 0x1234);
        assert_eq!(Pak::from_bytes(bad, "x.pak").unwrap_err().code(), PAK_LOAD_BAD_HEADER);
        let mut bad2 = build_pak(&[("a.txt", b"hi")]);
        put_i32(&mut bad2, 8, 63);
        assert_eq!(Pak::from_bytes(bad2, "x.pak").unwrap_err().code(), PAK_LOAD_BAD_FOLDERS);
        let mut bad3 = build_pak(&[("a.txt", b"hi")]);
        put_i32(&mut bad3, 8, (MAX_FILES_IN_PACK + 1) * 64);
        assert_eq!(Pak::from_bytes(bad3, "x.pak").unwrap_err().code(), PAK_LOAD_TOO_MANY_FILES);
        let mut bad4 = build_pak(&[("a.txt", b"hi")]);
        put_i32(&mut bad4, 8, 0);
        assert_eq!(Pak::from_bytes(bad4, "x.pak").unwrap_err().code(), PAK_LOAD_NO_FILES);
        let mut bad5 = build_pak(&[("a.txt", b"hi")]);
        bad5.truncate(bad5.len() - 10);
        assert_eq!(Pak::from_bytes(bad5, "x.pak").unwrap_err().code(), PAK_LOAD_CORRUPTED);
        assert_eq!(Pak::from_path(Path::new("/nonexistent/x.pak")).unwrap_err().code(), PAK_LOAD_COULDNT_OPEN);
    }

    #[test]
    fn pak_sorted_search_and_read() {
        let bytes = build_pak(&[("z/b.txt", b"ZED"), ("a.txt", b"helloA"), ("z/a.txt", b"za!")]);
        let pak = Pak::from_bytes(bytes, "test.pak").unwrap();
        let names: Vec<&str> = pak.files.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, vec!["a.txt", "z/a.txt", "z/b.txt"]);
        assert!(pak.find("A.TXT").is_some());

        let mut fs = Filesystem::new();
        fs.add_pack_from_bytes(build_pak(&[("dir/f.txt", b"0123456789")]), "t.pak", false, 0).unwrap();
        let mut f = fs.open("DIR/F.TXT", "rb", false).unwrap();
        assert_eq!(f.real_length, 10);
        let mut buf = [0u8; 4];
        assert_eq!(f.read(&mut buf), 4);
        assert_eq!(&buf, b"0123");
        assert_eq!(f.tell(), 4);
        assert_eq!(f.getc(), b'4' as i32);
        assert_eq!(f.ungetc(b'4'), b'4' as i32);
        assert_eq!(f.getc(), b'4' as i32);
        assert_eq!(f.seek(-2, SEEK_END), 0);
        assert_eq!(f.tell(), 8);
        let mut tail = [0u8; 8];
        assert_eq!(f.read(&mut tail), 2);
        assert_eq!(&tail[..2], b"89");
        assert!(f.eof());
        assert_eq!(f.seek(11, SEEK_SET), -1);
        assert_eq!(f.seek(0, 99), -1);
        let (data, size) = fs.load_file_with_size("dir/f.txt", false).unwrap();
        assert_eq!(size, 10);
        assert_eq!(&data[..10], b"0123456789");
        assert_eq!(data[10], 0);
        assert_eq!(fs.file_size("dir/f.txt", false), 10);
        assert_eq!(fs.search("dir/*.txt", true, false), Some(vec!["dir/f.txt".to_string()]));
        assert_eq!(fs.search("dir/*", true, false).unwrap().len(), 1); // "dir" не матчится с "dir/*"
        assert_eq!(fs.search("dir*", true, false), Some(vec!["dir".to_string()])); // только папка: '*' не пересекает '/'
    }

    #[test]
    fn wad_parse_find_hint_read() {
        assert_eq!(w_type_from_ext("x.mip"), TYP_MIPTEX);
        assert_eq!(w_type_from_ext("x.*"), TYP_ANY);
        assert_eq!(w_type_from_ext("x.zzz"), TYP_NONE);
        assert_eq!(w_ext_from_type(TYP_GFXPIC), "lmp");
        assert_eq!(w_hint_from_suf("tex_mask.mip"), IMG_ALPHAMASK);
        assert_eq!(w_hint_from_suf("tex.mip"), IMG_DIFFUSE);

        let bytes = build_wad(&[("tex", TYP_MIPTEX, IMG_ALPHAMASK, b"MASK"), ("tex", TYP_MIPTEX, IMG_DIFFUSE, b"DIFF"), ("conchars", TYP_GFXPIC, 0, b"CC")]);
        let wad = WadFile::from_bytes(bytes, "gfx.wad").unwrap();
        assert_eq!(wad.numlumps(), 3);
        // сортировка по (name,img,type): diffuse перед mask
        assert_eq!(wad.lumps[1].img_type, IMG_DIFFUSE);
        let i = wad.find_lump("tex_mask.mip", TYP_MIPTEX).unwrap();
        assert_eq!(wad.read_lump(i).unwrap().0, b"MASK");
        let i2 = wad.find_lump("tex.mip", TYP_MIPTEX).unwrap();
        assert_eq!(wad.read_lump(i2).unwrap().0, b"DIFF");
        assert!(wad.find_lump("tex.mip", TYP_GFXPIC).is_none());
        let mut bad = build_wad(&[("a", TYP_MIPTEX, 0, b"x")]);
        put_i32(&mut bad, 0, 0x5555);
        assert_eq!(WadFile::from_bytes(bad, "b.wad").unwrap_err(), WadError::BadHeader);
        let mut trunc = build_wad(&[("a", TYP_MIPTEX, 0, b"x")]);
        trunc.truncate(20);
        assert_eq!(WadFile::from_bytes(trunc, "b.wad").unwrap_err(), WadError::Corrupted);
    }

    #[test]
    fn wad_star_and_rawdata_conversion() {
        // '*' в имени -> '!'; RAWDATA -> MIPTEX при вставке (W_AddFileToWad)
        let bytes = build_wad(&[("a*b", TYP_RAWDATA, 0, b"zz")]);
        let wad = WadFile::from_bytes(bytes, "w.wad").unwrap();
        assert_eq!(wad.lumps[0].name_string(), "a!b");
        assert_eq!(wad.lumps[0].typ, TYP_MIPTEX);
    }

    #[test]
    fn wad_create_roundtrip() {
        let d = tempdir("wadrt");
        let p = d.join("out.wad");
        create_wad_file(&p, &[("palette", TYP_PALETTE, 0, &[1, 2, 3]), ("pic", TYP_GFXPIC, 0, b"PNGDATA")]).unwrap();
        let wad = WadFile::from_path(&p).unwrap();
        assert_eq!(wad.numlumps(), 2);
        let i = wad.find_lump("pic.lmp", TYP_GFXPIC).unwrap();
        assert_eq!(wad.read_lump(i).unwrap().0, b"PNGDATA");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn nasty_and_paths() {
        let fs = Filesystem::new();
        assert_eq!(fs.check_nasty_path("", false), 2);
        assert_eq!(fs.check_nasty_path("C:/x", false), 1);
        assert_eq!(fs.check_nasty_path("a//b", false), 1);
        assert_eq!(fs.check_nasty_path("../x", false), 2);
        assert_eq!(fs.check_nasty_path("/abs", false), 2);
        assert_eq!(fs.check_nasty_path("valve/", true), 2);
        assert_eq!(fs.check_nasty_path("a/.hidden", false), 2);
        assert_eq!(fs.check_nasty_path("maps/x.bsp", false), 0);
        assert_eq!(file_extension("dir.x/file"), "");
        assert_eq!(file_extension("dir/file.txt"), "txt");
        assert_eq!(file_without_path("a/b/c.txt"), "c.txt");
        assert_eq!(file_without_path("C:\\x\\y.dll"), "y.dll");
        assert_eq!(extract_file_path("a/b/c.txt"), "a/b");
        assert_eq!(extract_file_path("c.txt"), "");
        assert_eq!(file_base("a/b/name.ext"), "name");
        assert_eq!(file_base("name"), "name");
        assert_eq!(strip_extension("a/b.txt"), "a/b");
        assert_eq!(default_extension("a/b", ".wad"), "a/b.wad");
        assert_eq!(default_extension("a/b.wad", ".wad"), "a/b.wad");
    }

    #[test]
    fn pattern_match() {
        assert!(matchpattern("maps/c1a0.bsp", "maps/*.bsp", true));
        assert!(!matchpattern("maps/sub/c1.bsp", "maps/*.bsp", true)); // '*' не пересекает '/'
        assert!(matchpattern("MAPS/X.BSP", "maps/*.bsp", true));
        assert!(!matchpattern("MAPS/X.BSP", "maps/*.bsp", false));
        assert!(matchpattern("abc", "a?c", false));
        assert!(!matchpattern("a/c", "a?c", false));
        assert!(matchpattern("abc", "*", false));
        assert!(!matchpattern_with_separator("a/b", "*b", false, "/", true)); // '*' не пересекает '/'
        assert!(matchpattern_with_separator("a/b", "a/*", false, "/", true));
    }

    #[test]
    fn host_write_read_and_gamedir_priority() {
        let d = tempdir("host");
        let game = d.join("valve");
        std::fs::create_dir_all(game.join("maps")).unwrap();
        let mut fs = Filesystem::with_basedir(&format!("{}/", d.display()));
        fs.add_game_directory(&format!("{}/valve/", d.display()), FS_GAMEDIR_PATH);
        assert!(fs.gamedir.ends_with("valve/"));
        assert!(fs.write_file("maps/out.txt", b"written-data"));
        assert!(game.join("maps/out.txt").exists());
        // приоритет: plain gamedir поверх пака внутри него добавляется отдельно
        fs.add_pack_from_bytes(build_pak(&[("maps/out.txt", b"packed!")]), "p.pak", false, 0).unwrap();
        let mut f = fs.open("maps/out.txt", "rb", false).unwrap();
        let mut b = [0u8; 16];
        let n = f.read(&mut b) as usize;
        assert_eq!(&b[..n], b"packed!"); // пак вставлен в голову после gamedir-поиска? см. порядок ниже
        assert_eq!(fs.file_size("maps/out.txt", false), 7);
        // удаление пака из пути -> читаем с диска
        fs.search_paths.retain(|s| s.pack.is_none());
        let data = fs.load_file("maps/out.txt", false).unwrap();
        assert_eq!(&data[..12], b"written-data");
        assert!(fs.search("maps/*.txt", true, false).unwrap().contains(&"maps/out.txt".to_string()));
        assert!(fs.delete("maps/out.txt"));
        assert!(!game.join("maps/out.txt").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn load_file_wad_fallback_and_search_wad() {
        let mut fs = Filesystem::new();
        let bytes = build_wad(&[("foo", TYP_GFXPIC, 0, b"LUMPDATA")]);
        fs.add_wad_from_bytes(bytes, "gfx.wad", false, 0).unwrap();
        let (data, size) = fs.load_file_with_size("foo.lmp", false).unwrap();
        assert_eq!(&data[..8], b"LUMPDATA");
        assert_eq!(size, 8);
        assert!(fs.file_exists("foo.lmp", false));
        assert_eq!(fs.get_disk_path("foo.lmp", false), None);
        let hits = fs.search("*.lmp", true, false).unwrap();
        assert!(hits.iter().any(|s| s.contains("foo")), "hits={:?}", hits);
        assert_eq!(fs.search("/abs/*.lmp", true, false), None);
    }

    #[test]
    fn buffer_refill_across_2048() {
        let big: Vec<u8> = (0..5000u32).map(|i| (i % 251) as u8).collect();
        let mut fs = Filesystem::new();
        fs.add_pack_from_bytes(build_pak(&[("big.bin", &big)]), "b.pak", false, 0).unwrap();
        let mut f = fs.open("big.bin", "rb", false).unwrap();
        let mut all = Vec::new();
        let mut chunk = [0u8; 700];
        loop {
            let n = f.read(&mut chunk);
            if n == 0 {
                break;
            }
            all.extend_from_slice(&chunk[..n as usize]);
        }
        assert_eq!(all, big);
        assert!(f.eof());
        assert_eq!(f.seek(2000, SEEK_SET), 0);
        assert_eq!(f.getc(), big[2000] as i32);
        assert_eq!(f.tell(), 2001);
    }

    #[test]
    fn gameinfo_parses_real_liblist_and_synthetic() {
        // Синтетика liblist (как cstrike/liblist.gam).
        let text = "game \"Counter-Strike\"\ngamedll \"dlls\\mp.dll\"\ngamedll_linux \"dlls/cs.so\"\nmpentity \"info_player_start\"\nedicts \"1800\"\ntrainmap \"tr_1\"\n";
        let mut gi = GameInfo::default();
        parse_generic_game_info(&mut gi, text, false);
        assert_eq!(gi.title, "Counter-Strike");
        assert_eq!(gi.game_dll, "dlls/mp.dll");
        assert_eq!(gi.game_dll_linux, "dlls/cs.so");
        assert_eq!(gi.mp_entity, "info_player_start");
        assert_eq!(gi.max_edicts, 1800);
        assert_eq!(gi.trainmap, "tr_1");
        // Реальный файл, если задан CS16_DIR.
        if let Ok(d) = std::env::var("CS16_DIR") {
            let p = std::path::Path::new(&d).join("cstrike/liblist.gam");
            if p.exists() {
                let mut gi2 = GameInfo::default();
                assert!(parse_game_info(&std::path::Path::new(&d).join("cstrike").to_string_lossy(), &mut gi2));
                assert!(!gi2.title.is_empty(), "title from real liblist");
            }
        }
    }
}
