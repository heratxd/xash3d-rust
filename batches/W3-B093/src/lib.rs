//! Порт `xash3d/loader/pe_image.c` (1089 строк) — PE image parser/loader.
//!
//! Парсинг заголовков/секций/экспортов/импортов/релоков — настоящий,
//! byte-exact (LE, PE32), поверх `&[u8]`: в «загруженном» образе RVA —
//! прямой индекс (C: `RVA(x) = load_addr + x`). Запись IAT и релоки
//! (`do_relocations`, `fixup_imports`) мутируют загруженный срез по-настоящему.
//!
//! Mapping/OS-вызовы (`CreateFileMappingA`, `VirtualAlloc/Free`,
//! `FILE_dommap`, `UnmapViewOfFile`, `open/lseek/close`, lookup внешних
//! символов, вызов `DllMain`) вынесены в локальный trait [`PeHost`],
//! методы по умолчанию — нейтральные тела (`None`/`false`/`0`, пустое тело).
//! [`RecordingPeHost`] — записывающая реализация для тестов оркестрации.
//!
//! Минимальные типы, помеченные `dedup` (интегратору смержить с главными):
//! [`DosHeader`]/`IMAGE_DOS_HEADER`, [`FileHeader`], [`OptionalHeader32`],
//! [`NtHeaders`], [`SectionHeader`], [`ExportDirectory`], [`ImportDescriptor`],
//! [`WineModRef`]/`WINE_MODREF`+`PE_MODREF`, [`PeError`].

#![allow(non_camel_case_types, non_snake_case, dead_code)]

use std::collections::HashMap;
use std::fmt;

// ---- константы оригинала (dedup) ----
pub const IMAGE_DOS_SIGNATURE: u16 = 0x5A4D; // MZ
pub const IMAGE_NT_SIGNATURE: u32 = 0x0000_4550; // PE00
pub const IMAGE_FILE_MACHINE_UNKNOWN: u16 = 0x0;
pub const IMAGE_FILE_MACHINE_I386: u16 = 0x14C;
pub const IMAGE_FILE_MACHINE_I860: u16 = 0x14D;
pub const IMAGE_FILE_MACHINE_R3000: u16 = 0x162;
pub const IMAGE_FILE_MACHINE_R4000: u16 = 0x166;
pub const IMAGE_FILE_MACHINE_R10000: u16 = 0x168;
pub const IMAGE_FILE_MACHINE_ALPHA: u16 = 0x184;
pub const IMAGE_FILE_MACHINE_POWERPC: u16 = 0x1F0;
pub const IMAGE_NT_OPTIONAL_HDR_MAGIC: u16 = 0x10B; // PE32
pub const IMAGE_FILE_RELOCS_STRIPPED: u16 = 0x0001;
pub const IMAGE_FILE_DLL: u16 = 0x2000;
pub const IMAGE_SCN_CNT_UNINITIALIZED_DATA: u32 = 0x80;
pub const IMAGE_SIZEOF_SECTION_HEADER: usize = 40;
pub const IMAGE_NUMBEROF_DIRECTORY_ENTRIES: usize = 16;

pub const IMAGE_DIRECTORY_ENTRY_EXPORT: usize = 0;
pub const IMAGE_DIRECTORY_ENTRY_IMPORT: usize = 1;
pub const IMAGE_DIRECTORY_ENTRY_RESOURCE: usize = 2;
pub const IMAGE_DIRECTORY_ENTRY_EXCEPTION: usize = 3;
pub const IMAGE_DIRECTORY_ENTRY_SECURITY: usize = 4;
pub const IMAGE_DIRECTORY_ENTRY_BASERELOC: usize = 5;
pub const IMAGE_DIRECTORY_ENTRY_DEBUG: usize = 6;
pub const IMAGE_DIRECTORY_ENTRY_COPYRIGHT: usize = 7;
pub const IMAGE_DIRECTORY_ENTRY_GLOBALPTR: usize = 8;
pub const IMAGE_DIRECTORY_ENTRY_TLS: usize = 9;
pub const IMAGE_DIRECTORY_ENTRY_LOAD_CONFIG: usize = 10;
pub const IMAGE_DIRECTORY_ENTRY_BOUND_IMPORT: usize = 11;
pub const IMAGE_DIRECTORY_ENTRY_IAT: usize = 12;
pub const IMAGE_DIRECTORY_ENTRY_DELAY_IMPORT: usize = 13;
pub const IMAGE_DIRECTORY_ENTRY_COM_DESCRIPTOR: usize = 14;

pub const IMAGE_ORDINAL_FLAG: u32 = 0x8000_0000;
pub const IMAGE_REL_BASED_ABSOLUTE: u16 = 0;
pub const IMAGE_REL_BASED_HIGH: u16 = 1;
pub const IMAGE_REL_BASED_LOW: u16 = 2;
pub const IMAGE_REL_BASED_HIGHLOW: u16 = 3;
pub const IMAGE_REL_BASED_HIGHADJ: u16 = 4;
pub const IMAGE_REL_BASED_MIPS_JMPADDR: u16 = 5;

pub const DLL_PROCESS_DETACH: u32 = 0;
pub const DLL_PROCESS_ATTACH: u32 = 1;
pub const DLL_THREAD_ATTACH: u32 = 2;
pub const DLL_THREAD_DETACH: u32 = 3;

/// dedup: C `DONT_RESOLVE_DLL_REFERENCES` (winbase.h).
pub const DONT_RESOLVE_DLL_REFERENCES: u32 = 0x0000_0001;
/// dedup: C `LOAD_LIBRARY_AS_DATAFILE` (winbase.h).
pub const LOAD_LIBRARY_AS_DATAFILE: u32 = 0x0000_0002;
/// dedup: C `ERROR_OUTOFMEMORY` — в этом дереве wine/winerror.h это 14.
pub const ERROR_OUTOFMEMORY: u32 = 14;
pub const MEM_RELEASE: u32 = 0x0000_8000;

pub const WINE_MODREF_INTERNAL: u32 = 0x0000_0001;
pub const WINE_MODREF_LOAD_AS_DATAFILE: u32 = 0x0000_0010;
pub const WINE_MODREF_DONT_RESOLVE_REFS: u32 = 0x0000_0020;

// ---- ошибка парсинга (dedup) ----
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PeError {
    Truncated { offset: usize, need: usize },
    BadDosSignature(u16),
    BadNtSignature(u32),
    UnsupportedMachine(u16),
    InvalidRelocBlockSize(u32),
    FileTooSmall { rawsize: u32, file_size: u32 },
    MappingFailed,
    DommapFailed { expected: u32, got: u32 },
    AllocFailed,
    RelocRequiredButAbsent,
    NoExportDirectory,
    ForwardStringMissing,
}
impl fmt::Display for PeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PeError::Truncated { offset, need } => write!(f, "truncated at {offset} need {need}"),
            PeError::BadDosSignature(s) => write!(f, "bad DOS signature {s:#06x}"),
            PeError::BadNtSignature(s) => write!(f, "bad PE signature {s:#010x}"),
            PeError::UnsupportedMachine(m) => write!(f, "unsupported machine {m:#06x} ({})", machine_name(*m)),
            PeError::InvalidRelocBlockSize(s) => write!(f, "bad reloc block size {s}"),
            PeError::FileTooSmall { rawsize, file_size } => write!(f, "file too small rawsize={rawsize} filesize={file_size}"),
            PeError::MappingFailed => write!(f, "CreateFileMapping failed"),
            PeError::DommapFailed { expected, got } => write!(f, "dommap expected {expected:#x} got {got:#x}"),
            PeError::AllocFailed => write!(f, "VirtualAlloc failed"),
            PeError::RelocRequiredButAbsent => write!(f, "relocation required but no reloc directory"),
            PeError::NoExportDirectory => write!(f, "no export directory"),
            PeError::ForwardStringMissing => write!(f, "forward string missing"),
        }
    }
}
impl std::error::Error for PeError {}

pub fn machine_name(machine: u16) -> String {
    // switch из PE_LoadImage дословно.
    match machine {
        IMAGE_FILE_MACHINE_UNKNOWN => "Unknown".into(),
        IMAGE_FILE_MACHINE_I860 => "I860".into(),
        IMAGE_FILE_MACHINE_R3000 => "R3000".into(),
        IMAGE_FILE_MACHINE_R4000 => "R4000".into(),
        IMAGE_FILE_MACHINE_R10000 => "R10000".into(),
        IMAGE_FILE_MACHINE_ALPHA => "Alpha".into(),
        IMAGE_FILE_MACHINE_POWERPC => "PowerPC".into(),
        other => format!("Unknown-{other:04x}"),
    }
}

// ---- низкоуровневое LE-чтение ----
fn rd_u16(b: &[u8], off: usize) -> Result<u16, PeError> {
    b.get(off..off + 2).map(|s| u16::from_le_bytes([s[0], s[1]]))
        .ok_or(PeError::Truncated { offset: off, need: 2 })
}
fn rd_u32(b: &[u8], off: usize) -> Result<u32, PeError> {
    b.get(off..off + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
        .ok_or(PeError::Truncated { offset: off, need: 4 })
}
fn wr_u16(b: &mut [u8], off: usize, v: u16) -> Result<(), PeError> {
    let s = b.get_mut(off..off + 2).ok_or(PeError::Truncated { offset: off, need: 2 })?;
    s.copy_from_slice(&v.to_le_bytes()); Ok(())
}
fn wr_u32(b: &mut [u8], off: usize, v: u32) -> Result<(), PeError> {
    let s = b.get_mut(off..off + 4).ok_or(PeError::Truncated { offset: off, need: 4 })?;
    s.copy_from_slice(&v.to_le_bytes()); Ok(())
}
/// C-строка в образе по RVA/смещению: байты до первого NUL.
pub fn read_cstr_at(image: &[u8], off: usize) -> Result<&[u8], PeError> {
    let s = image.get(off..).ok_or(PeError::Truncated { offset: off, need: 1 })?;
    let end = s.iter().position(|&c| c == 0).ok_or(PeError::ForwardStringMissing)?;
    Ok(&s[..end])
}
pub fn rva_slice<'a>(image: &'a [u8], rva: u32, len: usize) -> Result<&'a [u8], PeError> {
    let off = rva as usize;
    image.get(off..off.checked_add(len).ok_or(PeError::Truncated { offset: off, need: len })?)
        .ok_or(PeError::Truncated { offset: off, need: len })
}

// ---- DOS / File / Optional / NT (dedup) ----
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DosHeader {
    pub e_magic: u16, pub e_cblp: u16, pub e_cp: u16, pub e_crlc: u16,
    pub e_cparhdr: u16, pub e_minalloc: u16, pub e_maxalloc: u16,
    pub e_ss: u16, pub e_sp: u16, pub e_csum: u16, pub e_ip: u16,
    pub e_cs: u16, pub e_lfarlc: u16, pub e_ovno: u16,
    pub e_res: [u16; 4], pub e_oemid: u16, pub e_oeminfo: u16,
    pub e_res2: [u16; 10], pub e_lfanew: u32,
}
pub fn parse_dos_header(image: &[u8]) -> Result<DosHeader, PeError> {
    let w = |i: usize| rd_u16(image, i * 2);
    let mut e_res = [0u16; 4]; for i in 0..4 { e_res[i] = w(14 + i)?; }
    let mut e_res2 = [0u16; 10]; for i in 0..10 { e_res2[i] = w(20 + i)?; }
    Ok(DosHeader {
        e_magic: w(0)?, e_cblp: w(1)?, e_cp: w(2)?, e_crlc: w(3)?, e_cparhdr: w(4)?,
        e_minalloc: w(5)?, e_maxalloc: w(6)?, e_ss: w(7)?, e_sp: w(8)?, e_csum: w(9)?,
        e_ip: w(10)?, e_cs: w(11)?, e_lfarlc: w(12)?, e_ovno: w(13)?,
        e_res, e_oemid: w(18)?, e_oeminfo: w(19)?, e_res2,
        e_lfanew: rd_u32(image, 0x3C)?,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileHeader {
    pub machine: u16, pub number_of_sections: u16, pub time_date_stamp: u32,
    pub pointer_to_symbol_table: u32, pub number_of_symbols: u32,
    pub size_of_optional_header: u16, pub characteristics: u16,
}
pub fn parse_file_header(image: &[u8], off: usize) -> Result<FileHeader, PeError> {
    Ok(FileHeader {
        machine: rd_u16(image, off)?, number_of_sections: rd_u16(image, off + 2)?,
        time_date_stamp: rd_u32(image, off + 4)?, pointer_to_symbol_table: rd_u32(image, off + 8)?,
        number_of_symbols: rd_u32(image, off + 12)?, size_of_optional_header: rd_u16(image, off + 16)?,
        characteristics: rd_u16(image, off + 18)?,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DataDirectory { pub virtual_address: u32, pub size: u32 }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptionalHeader32 {
    pub magic: u16, pub major_linker_version: u8, pub minor_linker_version: u8,
    pub size_of_code: u32, pub size_of_initialized_data: u32, pub size_of_uninitialized_data: u32,
    pub address_of_entry_point: u32, pub base_of_code: u32, pub base_of_data: u32,
    pub image_base: u32, pub section_alignment: u32, pub file_alignment: u32,
    pub major_operating_system_version: u16, pub minor_operating_system_version: u16,
    pub major_image_version: u16, pub minor_image_version: u16,
    pub major_subsystem_version: u16, pub minor_subsystem_version: u16,
    pub win32_version_value: u32, pub size_of_image: u32, pub size_of_headers: u32,
    pub check_sum: u32, pub subsystem: u16, pub dll_characteristics: u16,
    pub size_of_stack_reserve: u32, pub size_of_stack_commit: u32,
    pub size_of_heap_reserve: u32, pub size_of_heap_commit: u32,
    pub loader_flags: u32, pub number_of_rva_and_sizes: u32,
    pub data_directory: [DataDirectory; IMAGE_NUMBEROF_DIRECTORY_ENTRIES],
}
pub fn parse_optional_header(image: &[u8], off: usize, size_of_optional: u16) -> Result<OptionalHeader32, PeError> {
    // Стандартные+NT поля PE32 занимают 96 байт; DataDirectory — от +96.
    let g16 = |o: usize| rd_u16(image, off + o);
    let g32 = |o: usize| rd_u32(image, off + o);
    let (magic, maj_link, min_link) = (g16(0)?, *image.get(off + 2).ok_or(PeError::Truncated { offset: off + 2, need: 1 })?,
        *image.get(off + 3).ok_or(PeError::Truncated { offset: off + 3, need: 1 })?);
    let mut dirs = [DataDirectory::default(); IMAGE_NUMBEROF_DIRECTORY_ENTRIES];
    let avail_dirs = if (size_of_optional as usize) > 96 { ((size_of_optional as usize - 96) / 8).min(16) } else { 0 };
    for i in 0..avail_dirs {
        dirs[i] = DataDirectory { virtual_address: g32(96 + i * 8)?, size: g32(96 + i * 8 + 4)? };
    }
    Ok(OptionalHeader32 {
        magic, major_linker_version: maj_link, minor_linker_version: min_link,
        size_of_code: g32(4)?, size_of_initialized_data: g32(8)?, size_of_uninitialized_data: g32(12)?,
        address_of_entry_point: g32(16)?, base_of_code: g32(20)?, base_of_data: g32(24)?,
        image_base: g32(28)?, section_alignment: g32(32)?, file_alignment: g32(36)?,
        major_operating_system_version: g16(40)?, minor_operating_system_version: g16(42)?,
        major_image_version: g16(44)?, minor_image_version: g16(46)?,
        major_subsystem_version: g16(48)?, minor_subsystem_version: g16(50)?,
        win32_version_value: g32(52)?, size_of_image: g32(56)?, size_of_headers: g32(60)?,
        check_sum: g32(64)?, subsystem: g16(68)?, dll_characteristics: g16(70)?,
        size_of_stack_reserve: g32(72)?, size_of_stack_commit: g32(76)?,
        size_of_heap_reserve: g32(80)?, size_of_heap_commit: g32(84)?,
        loader_flags: g32(88)?, number_of_rva_and_sizes: g32(92)?, data_directory: dirs,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NtHeaders {
    pub signature: u32, pub file_header: FileHeader, pub optional_header: OptionalHeader32,
    /// Смещение NT-заголовков в образе (= DOS e_lfanew, PE_HEADER).
    pub nt_offset: usize,
}
impl NtHeaders {
    pub fn data_directory(&self, idx: usize) -> DataDirectory {
        self.optional_header.data_directory.get(idx).copied().unwrap_or_default()
    }
    /// PE_SECTIONS: optional сразу после FileHeader.SizeOfOptionalHeader.
    pub fn sections_offset(&self) -> usize {
        self.nt_offset + 4 + 20 + self.file_header.size_of_optional_header as usize
    }
}
/// PE_HEADER(module): DOS.e_lfanew -> сигнатура -> FileHeader -> OptionalHeader.
pub fn parse_nt_headers(image: &[u8]) -> Result<NtHeaders, PeError> {
    let dos = parse_dos_header(image)?;
    let nt = dos.e_lfanew as usize;
    let signature = rd_u32(image, nt)?;
    if signature != IMAGE_NT_SIGNATURE { return Err(PeError::BadNtSignature(signature)); }
    let file_header = parse_file_header(image, nt + 4)?;
    let optional_header = parse_optional_header(image, nt + 24, file_header.size_of_optional_header)?;
    Ok(NtHeaders { signature, file_header, optional_header, nt_offset: nt })
}

// ---- секции ----
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionHeader {
    pub name: [u8; IMAGE_SIZEOF_SECTION_HEADER - 32], // 8 байт
    /// Misc.VirtualSize и Misc.PhysicalAddress — один union, смещение +8.
    pub misc_virtual_size: u32,
    pub virtual_address: u32, pub size_of_raw_data: u32, pub pointer_to_raw_data: u32,
    pub pointer_to_relocations: u32, pub pointer_to_linenumbers: u32,
    pub number_of_relocations: u16, pub number_of_linenumbers: u16, pub characteristics: u32,
}
impl SectionHeader {
    pub fn name_bytes(&self) -> &[u8] {
        let end = self.name.iter().position(|&c| c == 0).unwrap_or(8);
        &self.name[..end]
    }
    pub fn name_lossy(&self) -> String { String::from_utf8_lossy(self.name_bytes()).into_owned() }
}
pub fn parse_sections(image: &[u8], nt: &NtHeaders) -> Result<Vec<SectionHeader>, PeError> {
    let base = nt.sections_offset();
    let mut out = Vec::new();
    for i in 0..nt.file_header.number_of_sections as usize {
        let o = base + i * IMAGE_SIZEOF_SECTION_HEADER;
        let raw = rva_slice(image, o as u32, IMAGE_SIZEOF_SECTION_HEADER)?; // o как смещение в срезе
        let mut name = [0u8; 8]; name.copy_from_slice(&raw[..8]);
        out.push(SectionHeader {
            name, misc_virtual_size: rd_u32(image, o + 8)?,
            virtual_address: rd_u32(image, o + 12)?, size_of_raw_data: rd_u32(image, o + 16)?,
            pointer_to_raw_data: rd_u32(image, o + 20)?, pointer_to_relocations: rd_u32(image, o + 24)?,
            pointer_to_linenumbers: rd_u32(image, o + 28)?, number_of_relocations: rd_u16(image, o + 32)?,
            number_of_linenumbers: rd_u16(image, o + 34)?, characteristics: rd_u32(image, o + 36)?,
        });
    }
    Ok(out)
}

/// static calc_vma_size: max(VirtualAddress+SizeOfRawData, VirtualAddress+VirtualSize).
pub fn calc_vma_size_from_sections(sections: &[SectionHeader]) -> i32 {
    let mut vma_size: i32 = 0;
    for s in sections {
        let a = s.virtual_address.wrapping_add(s.size_of_raw_data) as i32;
        let b = s.virtual_address.wrapping_add(s.misc_virtual_size) as i32;
        if a > vma_size { vma_size = a; }
        if b > vma_size { vma_size = b; }
    }
    vma_size
}
pub fn calc_vma_size(image: &[u8]) -> Result<i32, PeError> {
    let nt = parse_nt_headers(image)?;
    Ok(calc_vma_size_from_sections(&parse_sections(image, &nt)?))
}

// ---- экспорт ----
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportDirectory {
    pub characteristics: u32, pub time_date_stamp: u32,
    pub major_version: u16, pub minor_version: u16,
    pub name_rva: u32, pub base: u32, pub number_of_functions: u32, pub number_of_names: u32,
    pub address_of_functions_rva: u32, pub address_of_names_rva: u32, pub address_of_name_ordinals_rva: u32,
}
pub fn parse_export_directory(image: &[u8], rva: u32) -> Result<ExportDirectory, PeError> {
    let o = rva as usize; rva_slice(image, rva, 40)?;
    Ok(ExportDirectory {
        characteristics: rd_u32(image, o)?, time_date_stamp: rd_u32(image, o + 4)?,
        major_version: rd_u16(image, o + 8)?, minor_version: rd_u16(image, o + 10)?,
        name_rva: rd_u32(image, o + 12)?, base: rd_u32(image, o + 16)?,
        number_of_functions: rd_u32(image, o + 20)?, number_of_names: rd_u32(image, o + 24)?,
        address_of_functions_rva: rd_u32(image, o + 28)?, address_of_names_rva: rd_u32(image, o + 32)?,
        address_of_name_ordinals_rva: rd_u32(image, o + 36)?,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedExports {
    pub directory: ExportDirectory, pub module_name: Vec<u8>,
    pub functions: Vec<u32>, pub names: Vec<Vec<u8>>, pub ordinals: Vec<u16>,
}
pub fn parse_exports(image: &[u8], export_rva: u32) -> Result<ParsedExports, PeError> {
    let directory = parse_export_directory(image, export_rva)?;
    let module_name = read_cstr_at(image, directory.name_rva as usize)?.to_vec();
    let mut functions = Vec::new();
    for i in 0..directory.number_of_functions {
        functions.push(rd_u32(image, directory.address_of_functions_rva as usize + 4 * i as usize)?);
    }
    let mut names = Vec::new();
    let mut ordinals = Vec::new();
    for j in 0..directory.number_of_names {
        let name_rva = rd_u32(image, directory.address_of_names_rva as usize + 4 * j as usize)?;
        names.push(read_cstr_at(image, name_rva as usize)?.to_vec());
        ordinals.push(rd_u16(image, directory.address_of_name_ordinals_rva as usize + 2 * j as usize)?);
    }
    Ok(ParsedExports { directory, module_name, functions, names, ordinals })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportDumpRow {
    pub ordinal_display: u32, // i + Base
    pub function_rva: u32,
    pub addr: u32, // load_addr + RVA (RVA() в C)
    pub name: Option<Vec<u8>>,
    pub forwarded: Option<Vec<u8>>,
}
/// static dump_exports: пропуск нулевых функций; forwarded — при
/// rva_start <= f <= rva_end (включительно! в FindExportedFunction — иначе).
pub fn dump_exports(image: &[u8], load_addr: u32) -> Result<Vec<ExportDumpRow>, PeError> {
    let nt = parse_nt_headers(image)?;
    let dir = nt.data_directory(IMAGE_DIRECTORY_ENTRY_EXPORT);
    if dir.size == 0 { return Ok(Vec::new()); }
    let ex = parse_exports(image, dir.virtual_address)?;
    let rva_start = dir.virtual_address;
    let rva_end = rva_start.wrapping_add(dir.size);
    let mut rows = Vec::new();
    for (i, &f) in ex.functions.iter().enumerate() {
        if f == 0 { continue; }
        let mut name = None;
        for (j, &ord) in ex.ordinals.iter().enumerate() {
            if ord as usize == i { name = Some(ex.names[j].clone()); break; }
        }
        let forwarded = if f >= rva_start && f <= rva_end {
            read_cstr_at(image, f as usize).ok().map(|s| s.to_vec())
        } else { None };
        rows.push(ExportDumpRow {
            ordinal_display: ex.directory.base.wrapping_add(i as u32),
            function_rva: f, addr: load_addr.wrapping_add(f), name, forwarded,
        });
    }
    Ok(rows)
}
pub fn format_export_dump_row(row: &ExportDumpRow) -> String {
    let mut s = format!("{:4} {:08x} {:08x}", row.ordinal_display, row.function_rva, row.addr);
    if let Some(n) = &row.name { s.push_str(&format!("  {}", String::from_utf8_lossy(n))); }
    if let Some(f) = &row.forwarded { s.push_str(&format!(" (forwarded -> {})", String::from_utf8_lossy(f))); }
    s
}

// ---- поиск экспорта ----
/// C перегружает FARPROC: HIWORD!=0 — строка, иначе ordinal LOWORD-Base.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExportQuery<'a> {
    Name(&'a [u8]),
    /// Сырое слово указателя функции: порядковый номер = (word & 0xffff) - Base.
    OrdinalRaw(u32),
}
pub fn raw_word_is_name(word: u32) -> bool { (word >> 16) != 0 } // HIWORD

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExportSearch { Binary, LinearFallback, Ordinal }
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExportLookup {
    NotFound(SearchNote),
    Address { ordinal_index: i32, rva: u32, ename: Option<Vec<u8>>, search: ExportSearch },
    Forwarded { ordinal_index: i32, rva: u32, ename: Option<Vec<u8>>, search: ExportSearch,
                forward: Vec<u8>, module: Vec<u8>, target: Vec<u8> },
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchNote { NoExports, NameNotFound, OrdinalOutOfRange, NegativeOrdinal, EmptyFunction }

/// Чистый PE_FindExportedFunction без резолва forwarded (forwarded возвращается
/// как данные; резолв — в [`pe_find_exported_function`] через PeHost).
/// `export_range = (rva_start, rva_end)`: адрес — forwarded при
/// rva_start <= addr < rva_end (в C: `addr >= rva_end` — обычный адрес).
pub fn find_exported_function_pure(
    image: &[u8], ex: &ParsedExports, export_range: (u32, u32), query: ExportQuery, snoop: bool,
) -> Result<ExportLookup, PeError> {
    let (rva_start, rva_end) = export_range;
    let mut ename: Option<Vec<u8>> = None;
    let mut search = ExportSearch::Ordinal;
    let ordinal: i32;
    match query {
        ExportQuery::Name(want) => {
            // Бинарный поиск как в C (min/max, pos=(min+max)/2), затем линейный fallback.
            let mut found: Option<i32> = None;
            let mut min: i32 = 0;
            let mut max: i32 = ex.names.len() as i32 - 1;
            search = ExportSearch::Binary;
            while min <= max {
                let pos = ((min + max) / 2) as usize;
                match ex.names[pos].as_slice().cmp(want) {
                    std::cmp::Ordering::Equal => { found = Some(ex.ordinals[pos] as i32); ename = Some(ex.names[pos].clone()); break; }
                    std::cmp::Ordering::Greater => max = pos as i32 - 1,
                    std::cmp::Ordering::Less => min = pos as i32 + 1,
                }
            }
            if found.is_none() {
                search = ExportSearch::LinearFallback;
                for i in 0..ex.names.len() {
                    if ex.names[i].as_slice() == want { found = Some(ex.ordinals[i] as i32); ename = Some(ex.names[i].clone()); break; }
                }
            }
            match found { Some(o) => ordinal = o, None => return Ok(ExportLookup::NotFound(SearchNote::NameNotFound)) }
        }
        ExportQuery::OrdinalRaw(word) => {
            ordinal = (word & 0xFFFF) as i32 - ex.directory.base as i32;
            if snoop {
                for i in 0..ex.names.len() {
                    if ex.ordinals[i] as i32 == ordinal { ename = Some(ex.names[i].clone()); break; }
                }
            }
        }
    }
    // C проверяет только `ordinal >= NumberOfFunctions`; отрицательный индекс
    // там читал бы память до таблицы (UB) — здесь безопасный NotFound.
    if ordinal < 0 { return Ok(ExportLookup::NotFound(SearchNote::NegativeOrdinal)); }
    if ordinal as u32 >= ex.directory.number_of_functions {
        return Ok(ExportLookup::NotFound(SearchNote::OrdinalOutOfRange));
    }
    let addr = ex.functions[ordinal as usize];
    if addr == 0 { return Ok(ExportLookup::NotFound(SearchNote::EmptyFunction)); }
    if addr < rva_start || addr >= rva_end {
        return Ok(ExportLookup::Address { ordinal_index: ordinal, rva: addr, ename, search });
    }
    // forwarded: "MODULE.Func", модуль < 256 байт (char module[256] в C).
    let forward = read_cstr_at(image, addr as usize)?.to_vec();
    let dot = forward.iter().position(|&c| c == b'.').ok_or(PeError::ForwardStringMissing)?;
    if dot >= 256 { return Ok(ExportLookup::NotFound(SearchNote::NameNotFound)); }
    Ok(ExportLookup::Forwarded {
        ordinal_index: ordinal, rva: addr, ename, search,
        module: forward[..dot].to_vec(), target: forward[dot + 1..].to_vec(), forward,
    })
}

// ---- модульная привязка (dedup): WINE_MODREF / PE_MODREF ----
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Module32Type { Pe = 1, Elf = 2, ElfDll = 3 }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WineModRef {
    pub module: u32, // HMODULE = load_addr
    pub module_type: Module32Type,
    pub pe_import_rva: Option<u32>, pub pe_export_rva: Option<u32>, pub pe_resource_rva: Option<u32>,
    pub tlsindex: i32,
    pub n_deps: usize,
    /// В C deps — `WINE_MODREF**` на nDeps слотов, в fixup_imports не заполняется.
    pub deps: Vec<u32>,
    pub flags: u32, pub ref_count: i32,
    pub filename: Vec<u8>, pub modname: Vec<u8>,
    pub short_filename: Option<Vec<u8>>, pub short_modname: Option<Vec<u8>>,
}
impl WineModRef {
    /// strrchr(filename,'\\')+1, иначе всё имя (только '\\', не '/').
    pub fn modname_of(filename: &[u8]) -> Vec<u8> {
        match filename.iter().rposition(|&c| c == b'\\') {
            Some(p) => filename[p + 1..].to_vec(),
            None => filename.to_vec(),
        }
    }
    pub fn export_range(&self, image: &[u8]) -> Result<(u32, u32), PeError> {
        let nt = parse_nt_headers(image)?;
        let d = nt.data_directory(IMAGE_DIRECTORY_ENTRY_EXPORT);
        Ok((d.virtual_address, d.virtual_address.wrapping_add(d.size)))
    }
}

/// FARPROC-вариант PE_FindExportedFunction: forwarded резолвится через PeHost
/// (MODULE_FindModule + MODULE_GetProcAddress в C); None при отсутствии модуля.
pub fn pe_find_exported_function(
    image: &[u8], wm: &WineModRef, query: ExportQuery, snoop: bool, host: &mut dyn PeHost,
) -> Option<u32> {
    let rva = wm.pe_export_rva?;
    let ex = parse_exports(image, rva).ok()?;
    let range = wm.export_range(image).ok()?;
    match find_exported_function_pure(image, &ex, range, query, snoop).ok()? {
        ExportLookup::Address { rva: a, .. } => Some(wm.module.wrapping_add(a)),
        ExportLookup::Forwarded { module, target, .. } => {
            let m = host.find_module(&module)?;
            host.get_proc_address(m, &target, snoop)
        }
        ExportLookup::NotFound(_) => None,
    }
}

/// PE_FindFunctionName: первое имя, чей function[index]+load_addr == func_addr.
/// (В C function[index] при плохом индексе — UB; здесь пропуск вне диапазона.)
pub fn pe_find_function_name<'a>(image: &'a [u8], wm: &WineModRef, func_addr: u32) -> Option<&'a [u8]> {
    let ex = parse_exports(image, wm.pe_export_rva?).ok()?;
    for j in 0..ex.names.len() {
        let index = ex.ordinals[j] as usize;
        if index >= ex.functions.len() { continue; }
        if wm.module.wrapping_add(ex.functions[index]) == func_addr {
            return read_cstr_at(image, rd_u32(image, ex.directory.address_of_names_rva as usize + 4 * j).ok()? as usize).ok();
        }
    }
    None
}

/// PE_FindNearFunctionName с исходной (багованной) логикой: возвращает
/// name[j-1] для первого j, где last_func >= rva && function[ordinal[j]] < rva.
pub fn pe_find_near_function_name<'a>(image: &'a [u8], wm: &WineModRef, func_addr: u32) -> Option<&'a [u8]> {
    let ex = parse_exports(image, wm.pe_export_rva?).ok()?;
    let target = func_addr.wrapping_sub(wm.module);
    let mut last_func: u32 = 0;
    for j in 0..ex.names.len() {
        let index = ex.ordinals[j] as usize;
        if index >= ex.functions.len() { continue; }
        if last_func >= target && ex.functions[index] < target {
            if j == 0 { return None; } // в C: name[-1] (UB)
            return read_cstr_at(image, rd_u32(image, ex.directory.address_of_names_rva as usize + 4 * (j - 1)).ok()? as usize).ok();
        }
        last_func = ex.functions[index];
    }
    None
}

// ---- импорт ----
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportDescriptor {
    /// Объединение u.OriginalFirstThunk / u.Characteristics (смещение 0).
    pub original_first_thunk_or_characteristics: u32,
    pub time_date_stamp: u32, pub forwarder_chain: u32,
    pub name_rva: u32, pub first_thunk_rva: u32,
}
pub fn parse_import_descriptor(image: &[u8], rva: u32) -> Result<ImportDescriptor, PeError> {
    let o = rva as usize; rva_slice(image, rva, 20)?;
    Ok(ImportDescriptor {
        original_first_thunk_or_characteristics: rd_u32(image, o)?,
        time_date_stamp: rd_u32(image, o + 4)?, forwarder_chain: rd_u32(image, o + 8)?,
        name_rva: rd_u32(image, o + 12)?, first_thunk_rva: rd_u32(image, o + 16)?,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportByName { pub hint: u16, pub name: Vec<u8> }
pub fn parse_import_by_name(image: &[u8], rva: u32) -> Result<ImportByName, PeError> {
    let o = rva as usize;
    Ok(ImportByName { hint: rd_u16(image, o)?, name: read_cstr_at(image, o + 2)?.to_vec() })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportThunkKind { Ordinal(u16), ByName(ImportByName) }
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedImportModule {
    pub descriptor: ImportDescriptor, pub name: Vec<u8>,
    /// true — Microsoft style (OriginalFirstThunk != 0), false — Borland.
    pub microsoft_style: bool,
    pub thunks: Vec<ImportThunkKind>,
}
pub fn parse_imports(image: &[u8], import_rva: u32) -> Result<Vec<ParsedImportModule>, PeError> {
    let mut out = Vec::new();
    let mut off = import_rva;
    loop {
        let d = parse_import_descriptor(image, off)?;
        if d.name_rva == 0 { break; }
        let name = read_cstr_at(image, d.name_rva as usize)?.to_vec();
        let microsoft_style = d.original_first_thunk_or_characteristics != 0;
        // MS: список читается из OriginalFirstThunk; Borland: из FirstThunk.
        let list_rva = if microsoft_style { d.original_first_thunk_or_characteristics } else { d.first_thunk_rva };
        let mut thunks = Vec::new();
        let mut i = 0u32;
        loop {
            let raw = rd_u32(image, list_rva as usize + 4 * i as usize)?;
            if raw == 0 { break; }
            if raw & IMAGE_ORDINAL_FLAG != 0 {
                thunks.push(ImportThunkKind::Ordinal((raw & 0xFFFF) as u16));
            } else {
                thunks.push(ImportThunkKind::ByName(parse_import_by_name(image, raw)?));
            }
            i += 1;
        }
        out.push(ParsedImportModule { descriptor: d, name, microsoft_style, thunks });
        off = off.wrapping_add(20);
    }
    Ok(out)
}

/// Подсчёт из fixup_imports: возвращает (n_deps, characteristics_detection).
/// Первый дескриптор с нулевой Characteristics отключает детект (Borland);
/// при включённом детекте первый же нулевой завершает список.
pub fn import_count_and_detection(descriptors: &[ImportDescriptor]) -> (usize, bool) {
    let mut i = 0usize;
    let mut detection = true;
    for d in descriptors {
        if d.name_rva == 0 { break; }
        if i == 0 && d.original_first_thunk_or_characteristics == 0 { detection = false; }
        if detection && d.original_first_thunk_or_characteristics == 0 { break; }
        i += 1;
    }
    (i, detection)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixupEntry {
    pub module: Vec<u8>, pub ordinal: Option<u16>, pub import_name: Option<Vec<u8>>,
    pub hint: Option<u16>, pub thunk_rva: u32, pub written_value: u32, pub borland_style: bool,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixupReport { pub n_deps: usize, pub characteristics_detection: bool, pub entries: Vec<FixupEntry> }

/// static fixup_imports: заполняет IAT в загруженном срезе через PeHost-lookup'ы.
/// Возвращает n_deps (в C wm->nDeps + HeapAlloc deps; слоты не заполняются).
pub fn fixup_imports(
    image: &mut [u8], wm: &WineModRef, host: &mut dyn PeHost,
) -> Result<FixupReport, PeError> {
    let Some(mut pe_imp_rva) = wm.pe_import_rva else {
        return Ok(FixupReport { n_deps: 0, characteristics_detection: true, entries: Vec::new() });
    };
    // Первый проход: детект характеристик + подсчёт (дословно по C).
    let mut i = 0usize;
    let mut detection = true;
    loop {
        let d = parse_import_descriptor(image, pe_imp_rva)?;
        if d.name_rva == 0 { break; }
        if i == 0 && d.original_first_thunk_or_characteristics == 0 { detection = false; }
        if detection && d.original_first_thunk_or_characteristics == 0 { break; }
        i += 1;
        pe_imp_rva = pe_imp_rva.wrapping_add(20);
    }
    let n_deps = i;
    let mut entries = Vec::new();
    let mut cur = wm.pe_import_rva.unwrap();
    loop {
        let d = parse_import_descriptor(image, cur)?;
        if d.name_rva == 0 { break; }
        if detection && d.original_first_thunk_or_characteristics == 0 { break; }
        let modname = read_cstr_at(image, d.name_rva as usize)?.to_vec();
        if d.original_first_thunk_or_characteristics != 0 {
            // Microsoft style: читаем OriginalFirstThunk, пишем FirstThunk.
            let mut idx = 0u32;
            loop {
                let raw = rd_u32(image, d.original_first_thunk_or_characteristics as usize + 4 * idx as usize)?;
                if raw == 0 { break; }
                let thunk_rva = d.first_thunk_rva.wrapping_add(4 * idx);
                let (ord, nm, hint, val) = if raw & IMAGE_ORDINAL_FLAG != 0 {
                    let o = (raw & 0xFFFF) as u16;
                    (Some(o), None, None, host.lookup_external(&modname, o))
                } else {
                    let by = parse_import_by_name(image, raw)?;
                    let v = host.lookup_external_by_name(&modname, &by.name);
                    (None, Some(by.name.clone()), Some(by.hint), v)
                };
                wr_u32(image, thunk_rva as usize, val)?;
                entries.push(FixupEntry { module: modname.clone(), ordinal: ord, import_name: nm, hint,
                    thunk_rva, written_value: val, borland_style: false });
                idx += 1;
            }
        } else {
            // Borland style: читаем и пишем один и тот же FirstThunk-список.
            let mut idx = 0u32;
            loop {
                let raw = rd_u32(image, d.first_thunk_rva as usize + 4 * idx as usize)?;
                if raw == 0 { break; }
                let thunk_rva = d.first_thunk_rva.wrapping_add(4 * idx);
                let (ord, nm, hint, val) = if raw & IMAGE_ORDINAL_FLAG != 0 {
                    let o = (raw & 0xFFFF) as u16;
                    (Some(o), None, None, host.lookup_external(&modname, o))
                } else {
                    let by = parse_import_by_name(image, raw)?;
                    let v = host.lookup_external_by_name(&modname, &by.name);
                    (None, Some(by.name.clone()), Some(by.hint), v)
                };
                wr_u32(image, thunk_rva as usize, val)?;
                entries.push(FixupEntry { module: modname.clone(), ordinal: ord, import_name: nm, hint,
                    thunk_rva, written_value: val, borland_style: true });
                idx += 1;
            }
        }
        cur = cur.wrapping_add(20);
    }
    Ok(FixupReport { n_deps, characteristics_detection: detection, entries })
}

// ---- релоки ----
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaseRelocationBlock {
    pub virtual_address: u32, pub size_of_block: u32, pub type_offsets: Vec<u16>,
}
pub fn parse_base_relocations(image: &[u8], reloc_rva: u32) -> Result<Vec<BaseRelocationBlock>, PeError> {
    let mut out = Vec::new();
    let mut cur = reloc_rva as usize;
    loop {
        let va = rd_u32(image, cur)?;
        let size = rd_u32(image, cur + 4)?;
        if va == 0 { break; }
        if size < 8 { return Err(PeError::InvalidRelocBlockSize(size)); }
        let count = ((size - 8) / 2) as usize;
        let mut type_offsets = Vec::new();
        for i in 0..count { type_offsets.push(rd_u16(image, cur + 8 + 2 * i)?); }
        out.push(BaseRelocationBlock { virtual_address: va, size_of_block: size, type_offsets });
        cur += size as usize;
    }
    Ok(out)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelocReport {
    pub delta: i32, pub blocks: usize, pub applied: usize,
    pub skipped_absolute: usize, pub ignored_types: Vec<u16>,
}
/// static do_relocations по загруженному срезу: delta = load_addr - ImageBase
/// (ImageBase читается из образа), HIGH/LOW/HIGHLOW патчат реально.
pub fn do_relocations(image: &mut [u8], reloc_rva: u32, load_addr: u32) -> Result<RelocReport, PeError> {
    let nt = parse_nt_headers(image)?;
    let delta = load_addr.wrapping_sub(nt.optional_header.image_base) as i32;
    let hdelta = ((delta >> 16) & 0xFFFF) as i16;
    let ldelta = (delta & 0xFFFF) as i16;
    let mut report = RelocReport { delta, blocks: 0, applied: 0, skipped_absolute: 0, ignored_types: Vec::new() };
    if delta == 0 { return Ok(report); }
    let mut cur = reloc_rva as usize;
    loop {
        let va = rd_u32(image, cur)?;
        let size = rd_u32(image, cur + 4)?;
        if va == 0 { break; }
        if size < 8 { return Err(PeError::InvalidRelocBlockSize(size)); }
        report.blocks += 1;
        let count = ((size - 8) / 2) as usize;
        for i in 0..count {
            let to = rd_u16(image, cur + 8 + 2 * i)?;
            let offset = (to & 0xFFF) as usize;
            let ty = to >> 12;
            let target = va as usize + offset;
            match ty {
                IMAGE_REL_BASED_ABSOLUTE => report.skipped_absolute += 1,
                IMAGE_REL_BASED_HIGH => {
                    let v = rd_u16(image, target)? as i16;
                    wr_u16(image, target, v.wrapping_add(hdelta) as u16)?; report.applied += 1;
                }
                IMAGE_REL_BASED_LOW => {
                    let v = rd_u16(image, target)? as i16;
                    wr_u16(image, target, v.wrapping_add(ldelta) as u16)?; report.applied += 1;
                }
                IMAGE_REL_BASED_HIGHLOW => {
                    let v = rd_u32(image, target)? as i32;
                    wr_u32(image, target, v.wrapping_add(delta) as u32)?; report.applied += 1;
                }
                // HIGHADJ / MIPS_JMPADDR / прочие: в C — FIXME без патча.
                other => report.ignored_types.push(other),
            }
        }
        cur += size as usize;
    }
    Ok(report)
}

// ---- Host-трейт: mapping/OS вызовы (нейтральные тела по умолчанию) ----
pub trait PeHost {
    fn create_file_mapping(&mut self, _handle: i32) -> Option<u32> { None }
    fn unmap_view_of_file(&mut self, _addr: u32) -> bool { false }
    fn virtual_alloc(&mut self, _preferred: Option<u32>, _size: u32) -> u32 { 0 }
    fn virtual_free(&mut self, _addr: u32, _size: u32, _free_type: u32) -> bool { false }
    /// FILE_dommap: реальная реализация должна вернуть ровно `addr`.
    fn file_dommap(&mut self, _handle: i32, _addr: u32, _offset: u32, _size: u32) -> u32 { 0 }
    /// Shared-section хак из PE_LoadImage: уже смапленный при ImageBase образ.
    fn shared_image_at(&mut self, _base: u32, _dos_header: &[u8], _nt_header: &[u8]) -> Option<u32> { None }
    fn getpagesize(&mut self) -> u32 { 0 }
    fn close_fd(&mut self, _handle: i32) {}
    fn set_last_error(&mut self, _code: u32) {}
    fn open_read(&mut self, _filename: &[u8]) -> Option<(i32, Vec<u8>)> { None }
    fn lookup_external(&mut self, _module: &[u8], _ordinal: u16) -> u32 { 0 }
    fn lookup_external_by_name(&mut self, _module: &[u8], _name: &[u8]) -> u32 { 0 }
    fn find_module(&mut self, _module: &[u8]) -> Option<u32> { None }
    fn get_proc_address(&mut self, _module: u32, _name: &[u8], _snoop: bool) -> Option<u32> { None }
    fn extend_stack_for_dll_alloca(&mut self) {}
    fn call_dll_entry(&mut self, _entry: u32, _module: u32, _ty: u32, _reserved: u32) -> bool { false }
    fn heap_free_modref(&mut self) {}
    fn free_string(&mut self, _bytes: &[u8]) {}
    fn heap_free_deps(&mut self, _count: usize) {}
}

/// Записывающий хост: настоящая оркестрация без OS (для тестов).
#[derive(Debug, Clone)]
pub struct RecordingPeHost {
    pub calls: Vec<String>,
    pub files: HashMap<Vec<u8>, Vec<u8>>,
    pub preferred_alloc_fails: bool,
    pub fallback_alloc_addr: u32,
    pub lookup_by_name_addr: u32,
    pub lookup_ordinal_base: u32,
    pub found_module: u32,
    pub proc_address: u32,
    pub entry_result: bool,
    pub last_error: u32,
    pub entry_calls: Vec<(u32, u32, u32, u32)>,
    pub page_size: u32,
}
impl Default for RecordingPeHost {
    fn default() -> Self {
        Self {
            calls: Vec::new(), files: HashMap::new(), preferred_alloc_fails: false,
            fallback_alloc_addr: 0x5000_0000, lookup_by_name_addr: 0x7000_1000,
            lookup_ordinal_base: 0x7000_2000, found_module: 0x7000_0000,
            proc_address: 0x7000_3000, entry_result: true, last_error: 0,
            entry_calls: Vec::new(), page_size: 4096,
        }
    }
}
impl PeHost for RecordingPeHost {
    fn create_file_mapping(&mut self, handle: i32) -> Option<u32> {
        self.calls.push(format!("CreateFileMappingA({handle})")); Some(0x6000_0000)
    }
    fn unmap_view_of_file(&mut self, addr: u32) -> bool {
        self.calls.push(format!("UnmapViewOfFile({addr:#x})")); true
    }
    fn virtual_alloc(&mut self, preferred: Option<u32>, size: u32) -> u32 {
        self.calls.push(format!("VirtualAlloc({preferred:?},{size:#x})"));
        match preferred {
            Some(p) => if self.preferred_alloc_fails { 0 } else { p },
            None => self.fallback_alloc_addr,
        }
    }
    fn virtual_free(&mut self, addr: u32, size: u32, ty: u32) -> bool {
        self.calls.push(format!("VirtualFree({addr:#x},{size},{ty:#x})")); true
    }
    fn file_dommap(&mut self, handle: i32, addr: u32, offset: u32, size: u32) -> u32 {
        self.calls.push(format!("dommap(h={handle},addr={addr:#x},off={offset:#x},sz={size:#x})")); addr
    }
    fn shared_image_at(&mut self, base: u32, _d: &[u8], _n: &[u8]) -> Option<u32> {
        self.calls.push(format!("shared_image_at({base:#x})")); None
    }
    fn getpagesize(&mut self) -> u32 { self.page_size }
    fn close_fd(&mut self, h: i32) { self.calls.push(format!("close({h})")); }
    fn set_last_error(&mut self, c: u32) { self.last_error = c; self.calls.push(format!("SetLastError({c})")); }
    fn open_read(&mut self, filename: &[u8]) -> Option<(i32, Vec<u8>)> {
        self.calls.push(format!("open({})", String::from_utf8_lossy(filename)));
        self.files.get(filename).cloned().map(|d| (3, d))
    }
    fn lookup_external(&mut self, module: &[u8], ordinal: u16) -> u32 {
        self.calls.push(format!("LookupExternal({},{} )", String::from_utf8_lossy(module), ordinal));
        self.lookup_ordinal_base + ordinal as u32
    }
    fn lookup_external_by_name(&mut self, module: &[u8], name: &[u8]) -> u32 {
        self.calls.push(format!("LookupExternalByName({},{} )", String::from_utf8_lossy(module), String::from_utf8_lossy(name)));
        self.lookup_by_name_addr + name.len() as u32
    }
    fn find_module(&mut self, module: &[u8]) -> Option<u32> {
        self.calls.push(format!("FindModule({})", String::from_utf8_lossy(module))); Some(self.found_module)
    }
    fn get_proc_address(&mut self, module: u32, name: &[u8], snoop: bool) -> Option<u32> {
        self.calls.push(format!("GetProcAddress({module:#x},{},{snoop})", String::from_utf8_lossy(name)));
        Some(self.proc_address)
    }
    fn extend_stack_for_dll_alloca(&mut self) { self.calls.push("extend_stack".into()); }
    fn call_dll_entry(&mut self, entry: u32, module: u32, ty: u32, reserved: u32) -> bool {
        self.entry_calls.push((entry, module, ty, reserved));
        self.calls.push(format!("DllMain(entry={entry:#x},type={ty})"));
        self.entry_result
    }
    fn heap_free_modref(&mut self) { self.calls.push("HeapFree(wm)".into()); }
    fn free_string(&mut self, b: &[u8]) { self.calls.push(format!("free({})", String::from_utf8_lossy(b))); }
    fn heap_free_deps(&mut self, n: usize) { self.calls.push(format!("HeapFree(deps,{n})")); }
}

// ---- PE_LoadImage: план + оркестрация ----
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadPlan {
    pub lowest_va: u32, pub rawsize: u32, pub vma_size: i32,
    pub aoep_below_lowest: bool,
    pub version_word: u16,
    pub reloc_required_reason: Option<&'static str>,
}
/// Чистые проверки PE_LoadImage в исходном порядке: DOS -> PE -> machine ->
/// rawsize/lowest -> file size -> entrypoint. Маппинга/аллокации здесь нет.
pub fn plan_load_image(image: &[u8], file_size: u32) -> Result<LoadPlan, PeError> {
    let dos = parse_dos_header(image)?;
    if dos.e_magic != IMAGE_DOS_SIGNATURE { return Err(PeError::BadDosSignature(dos.e_magic)); }
    let nt = parse_nt_headers(image)?; // внутри — PE-сигнатура
    if nt.file_header.machine != IMAGE_FILE_MACHINE_I386 {
        return Err(PeError::UnsupportedMachine(nt.file_header.machine));
    }
    let sections = parse_sections(image, &nt)?;
    let mut rawsize: u32 = 0;
    let mut lowest_va: u32 = 0x10000;
    for s in &sections {
        if lowest_va > s.virtual_address { lowest_va = s.virtual_address; }
        if s.characteristics & IMAGE_SCN_CNT_UNINITIALIZED_DATA != 0 { continue; }
        let end = s.pointer_to_raw_data.wrapping_add(s.size_of_raw_data);
        if end > rawsize { rawsize = end; }
    }
    if file_size != 0 && file_size < rawsize {
        return Err(PeError::FileTooSmall { rawsize, file_size });
    }
    let aoep = nt.optional_header.address_of_entry_point;
    let version_word = (((nt.optional_header.major_subsystem_version & 0xFF) << 8)
        | (nt.optional_header.minor_subsystem_version & 0xFF)) as u16;
    Ok(LoadPlan {
        lowest_va, rawsize, vma_size: calc_vma_size_from_sections(&sections),
        aoep_below_lowest: aoep != 0 && aoep < lowest_va, version_word,
        reloc_required_reason: if nt.file_header.characteristics & IMAGE_FILE_RELOCS_STRIPPED != 0 {
            Some("stripped during link") } else { Some("unknown reason") },
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadImageOutcome {
    pub load_addr: u32, pub version_word: u16, pub vma_size: i32,
    pub plan: Option<LoadPlan>, pub reloc_rva: u32, pub shared_shortcut: bool,
}

fn contains_subslice(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

/// Заполнить загруженный буфер как FILE_dommap: заголовки + сырые секции.
pub fn fill_loaded_image(loaded: &mut [u8], file_image: &[u8], nt: &NtHeaders, sections: &[SectionHeader]) {
    let hdr = (nt.optional_header.size_of_headers as usize).min(file_image.len()).min(loaded.len());
    loaded[..hdr].copy_from_slice(&file_image[..hdr]);
    for s in sections {
        if s.size_of_raw_data == 0 || s.pointer_to_raw_data == 0 { continue; }
        let va = s.virtual_address as usize;
        if va >= loaded.len() { continue; }
        let src = s.pointer_to_raw_data as usize;
        if src >= file_image.len() { continue; }
        let n = (s.size_of_raw_data as usize).min(file_image.len() - src).min(loaded.len() - va);
        loaded[va..va + n].copy_from_slice(&file_image[src..src + n]);
    }
}

/// Маппинг файлового образа в загруженный (SizeOfImage) — модель dommap-цикла.
pub fn map_file_image_to_loaded(file_image: &[u8]) -> Result<Vec<u8>, PeError> {
    let nt = parse_nt_headers(file_image)?;
    let sections = parse_sections(file_image, &nt)?;
    let mut size = nt.optional_header.size_of_image as usize;
    if size == 0 { let v = calc_vma_size_from_sections(&sections); size = if v > 0 { v as usize } else { 0 }; }
    let mut loaded = vec![0u8; size];
    fill_loaded_image(&mut loaded, file_image, &nt, &sections);
    Ok(loaded)
}

fn cleanup_on_error(host: &mut dyn PeHost, handle: i32, load_addr: u32, mapping: Option<u32>) {
    if handle != -1 { host.close_fd(handle); }
    if load_addr != 0 { host.virtual_free(load_addr, 0, MEM_RELEASE); }
    if let Some(m) = mapping { host.unmap_view_of_file(m); }
}

/// PE_LoadImage. `file_image` — вид замапленного файла (CreateFileMapping),
/// `loaded` — буфер по load_addr. OS-операции — через PeHost; копирование
/// dommap моделируется fill_loaded_image (реальная запись — в хосте).
pub fn pe_load_image(
    host: &mut dyn PeHost, handle: i32, filename: &[u8],
    file_image: &[u8], loaded: &mut [u8],
) -> Result<LoadImageOutcome, PeError> {
    let page_size = host.getpagesize();
    // В C file_size = lseek(SEEK_END); здесь — длина переданного файла.
    let file_size = file_image.len() as u32;
    let Some(mapping) = host.create_file_mapping(handle) else {
        return Err(PeError::MappingFailed); // C: return 0 без очистки
    };
    let hmodule = mapping;
    // Проверки заголовков — внутри plan_load_image (DOS/PE/machine/размер).
    let plan = match plan_load_image(file_image, file_size) {
        Ok(p) => p,
        Err(e) => { cleanup_on_error(host, handle, 0, Some(mapping)); return Err(e); }
    };
    let nt = parse_nt_headers(file_image).unwrap();
    let sections = parse_sections(file_image, &nt).unwrap();
    let image_base = nt.optional_header.image_base;

    // Shared-section хак: base > 2GB, кроме xanlib.dll (strstr по filename).
    if image_base & 0x8000_0000 != 0 && !contains_subslice(filename, b"xanlib.dll") {
        let nt_off = nt.nt_offset;
        let dos_end = 64.min(file_image.len());
        let nt_end = (nt_off + 24).min(file_image.len());
        if let Some(shared) = host.shared_image_at(image_base, &file_image[..dos_end], &file_image[nt_off..nt_end]) {
            host.unmap_view_of_file(hmodule);
            // C возвращает sharedMod до вычисления *version — version_word=0.
            return Ok(LoadImageOutcome { load_addr: shared, version_word: 0, vma_size: plan.vma_size,
                plan: Some(plan), reloc_rva: 0, shared_shortcut: true });
        }
    }

    let vma_size = plan.vma_size;
    let mut load_addr = host.virtual_alloc(Some(image_base), vma_size.max(0) as u32);
    let mut reloc_rva: u32 = 0;
    if load_addr == 0 {
        let dir = nt.data_directory(IMAGE_DIRECTORY_ENTRY_BASERELOC);
        if dir.size != 0 {
            reloc_rva = dir.virtual_address;
        } else {
            cleanup_on_error(host, handle, 0, Some(mapping));
            return Err(PeError::RelocRequiredButAbsent);
        }
        load_addr = host.virtual_alloc(None, vma_size.max(0) as u32);
        if load_addr == 0 {
            cleanup_on_error(host, handle, 0, Some(mapping));
            return Err(PeError::AllocFailed);
        }
    }

    // Заголовки.
    let got = host.file_dommap(handle, load_addr, 0, nt.optional_header.size_of_headers);
    if got != load_addr {
        cleanup_on_error(host, handle, load_addr, Some(mapping));
        return Err(PeError::DommapFailed { expected: load_addr, got });
    }
    fill_loaded_image(loaded, file_image, &nt, &sections);

    // Секции + зануление хвоста частично заполненной страницы (как в C).
    for s in &sections {
        if s.size_of_raw_data == 0 || s.pointer_to_raw_data == 0 { continue; }
        let expect = load_addr.wrapping_add(s.virtual_address);
        let got = host.file_dommap(handle, expect, s.pointer_to_raw_data, s.size_of_raw_data);
        if got != expect {
            cleanup_on_error(host, handle, load_addr, Some(mapping));
            return Err(PeError::DommapFailed { expected: expect, got });
        }
        if page_size != 0 && s.size_of_raw_data < s.misc_virtual_size && (s.size_of_raw_data & (page_size - 1)) != 0 {
            let mut end = (s.size_of_raw_data & !(page_size - 1)).wrapping_add(page_size);
            if end > s.misc_virtual_size { end = s.misc_virtual_size; }
            let from = s.virtual_address.wrapping_add(s.size_of_raw_data) as usize;
            let to = s.virtual_address.wrapping_add(end) as usize;
            if from <= to && to <= loaded.len() { loaded[from..to].fill(0); }
        }
    }

    if reloc_rva != 0 {
        do_relocations(loaded, reloc_rva, load_addr)
            .map_err(|e| { cleanup_on_error(host, handle, load_addr, Some(mapping)); e })?;
    }
    host.unmap_view_of_file(hmodule);
    Ok(LoadImageOutcome { load_addr, version_word: plan.version_word, vma_size,
        plan: Some(plan), reloc_rva, shared_shortcut: false })
}

// ---- PE_CreateModule ----
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IgnoredDirectory { pub index: usize, pub name: &'static str }
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateModuleOutcome {
    pub wm: WineModRef, pub export_dump: Vec<ExportDumpRow>, pub ignored_directories: Vec<IgnoredDirectory>,
    pub fixup: Option<FixupReport>,
}

/// PE_CreateModule по загруженному образу.
pub fn pe_create_module(
    image: &mut [u8], load_addr: u32, filename: &[u8], flags: u32, builtin: bool, host: &mut dyn PeHost,
) -> Result<CreateModuleOutcome, PeError> {
    let nt = parse_nt_headers(image)?;
    let pick = |idx: usize| -> Option<u32> {
        let d = nt.data_directory(idx);
        if d.size != 0 { Some(d.virtual_address) } else { None }
    };
    let pe_export_rva = pick(IMAGE_DIRECTORY_ENTRY_EXPORT);
    let pe_import_rva = pick(IMAGE_DIRECTORY_ENTRY_IMPORT);
    let pe_resource_rva = pick(IMAGE_DIRECTORY_ENTRY_RESOURCE);
    let mut ignored = Vec::new();
    for (idx, name) in [
        (3, "exception"), (4, "security"), (6, "debug"), (7, "copyright"), (8, "globalptr"),
        (10, "load config"), (11, "bound import"), (12, "IAT"), (13, "delay import"),
        (14, "COM descriptor"), (15, "unknown directory 15"),
    ] {
        if nt.data_directory(idx).size != 0 { ignored.push(IgnoredDirectory { index: idx, name }); }
    }
    let mut wm_flags = 0u32;
    if builtin { wm_flags |= WINE_MODREF_INTERNAL; }
    if flags & DONT_RESOLVE_DLL_REFERENCES != 0 { wm_flags |= WINE_MODREF_DONT_RESOLVE_REFS; }
    if flags & LOAD_LIBRARY_AS_DATAFILE != 0 { wm_flags |= WINE_MODREF_LOAD_AS_DATAFILE; }
    let mut wm = WineModRef {
        module: load_addr, module_type: Module32Type::Pe,
        pe_import_rva, pe_export_rva, pe_resource_rva, tlsindex: -1,
        n_deps: 0, deps: Vec::new(), flags: wm_flags, ref_count: 0,
        filename: filename.to_vec(), modname: WineModRef::modname_of(filename),
        short_filename: None, short_modname: None,
    };
    let export_dump = if pe_export_rva.is_some() { dump_exports(image, load_addr)? } else { Vec::new() };
    let mut fixup = None;
    if pe_import_rva.is_some()
        && wm.flags & WINE_MODREF_LOAD_AS_DATAFILE == 0
        && wm.flags & WINE_MODREF_DONT_RESOLVE_REFS == 0 {
        let rep = fixup_imports(image, &wm, host)?;
        wm.n_deps = rep.n_deps;
        // C: wm->deps = HeapAlloc(nDeps * sizeof(ptr)) — слоты не заполняются.
        fixup = Some(rep);
    }
    Ok(CreateModuleOutcome { wm, export_dump, ignored_directories: ignored, fixup })
}

/// PE_LoadLibraryExA: strncpy в 256-байтный буфер (здесь — безопасное усечение),
/// open -> PE_LoadImage -> PE_CreateModule -> close. Ошибки загрузки дают
/// SetLastError(ERROR_OUTOFMEMORY), как в C.
pub fn pe_load_library_ex_a(
    host: &mut dyn PeHost, name: &[u8], flags: u32,
) -> Option<CreateModuleOutcome> {
    let filename: Vec<u8> = name.iter().copied().take(256).collect();
    let (handle, data) = host.open_read(&filename)?;
    let mut loaded = map_file_image_to_loaded(&data).ok()?;
    let load = match pe_load_image(host, handle, &filename, &data, &mut loaded) {
        Ok(l) => l,
        Err(_) => { host.set_last_error(ERROR_OUTOFMEMORY); return None; }
    };
    // pe_load_image уже применила релоки к loaded при нужде; если preferred
    // адрес не совпал с ImageBase и pe_load_image релоки не делала (reloc_rva=0
    // при успешном preferred alloc невозможен) — здесь не повторяем.
    let outcome = pe_create_module(&mut loaded, load.load_addr, &filename, flags, false, host);
    match outcome {
        Ok(o) => { host.close_fd(handle); Some(o) }
        Err(_) => { host.set_last_error(ERROR_OUTOFMEMORY); None } // C close в этом пути не делает
    }
}
pub fn pe_load_library_ex_a_modref(host: &mut dyn PeHost, name: &[u8], flags: u32) -> Option<WineModRef> {
    pe_load_library_ex_a(host, name, flags).map(|o| o.wm)
}

/// PE_UnloadLibrary: free(filename), free(short_filename), HeapFree(deps),
/// VirtualFree(module), HeapFree(wm) — строки/deps дропает сам Rust.
pub fn pe_unload_library(host: &mut dyn PeHost, wm: WineModRef) {
    host.free_string(&wm.filename);
    if let Some(sf) = &wm.short_filename { host.free_string(sf); }
    host.heap_free_deps(wm.n_deps);
    host.virtual_free(wm.module, 0, MEM_RELEASE);
    host.heap_free_modref();
}

/// extend_stack_for_dll_alloca: в C — alloca(0x20000) + запись 0x1234.
/// Здесь — эквивалентный резерв через Vec (стек не трогаем).
pub fn extend_stack_for_dll_alloca() {
    let mut mem = vec![0u32; 0x20000 / 4];
    mem[0] = 0x1234;
    std::hint::black_box(&mem);
}

/// PE_InitDLL: для DLL с entrypoint — DllMain из экспорта, иначе
/// AddressOfEntryPoint; вызов entry через PeHost.
pub fn pe_init_dll(
    host: &mut dyn PeHost, image: &[u8], wm: &WineModRef, ty: u32, lp_reserved: u32,
) -> bool {
    if wm.module_type != Module32Type::Pe { return true; } // C: assert
    let Ok(nt) = parse_nt_headers(image) else { return true };
    let is_dll = nt.file_header.characteristics & IMAGE_FILE_DLL != 0;
    let entrypoint_rva = nt.optional_header.address_of_entry_point;
    if is_dll && entrypoint_rva != 0 {
        let entry = pe_find_exported_function(image, wm, ExportQuery::Name(b"DllMain"), false, host)
            .unwrap_or_else(|| wm.module.wrapping_add(entrypoint_rva));
        host.extend_stack_for_dll_alloca();
        return host.call_dll_entry(entry, wm.module, ty, lp_reserved);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w32(b: &mut [u8], o: usize, v: u32) { b[o..o + 4].copy_from_slice(&v.to_le_bytes()); }
    fn w16(b: &mut [u8], o: usize, v: u16) { b[o..o + 2].copy_from_slice(&v.to_le_bytes()); }

    /// Файловый образ: .text VA1000 raw@file200 (VA-X = file-(X-0xE00)),
    /// .data VA2000 raw@file600. Optional 224 байта, e_lfanew=0x80.
    /// Загруженные тесты берут map_file_image_to_loaded(make_image()).
    fn make_image() -> Vec<u8> {
        let mut b = vec![0u8; 0x4000];
        w16(&mut b, 0, IMAGE_DOS_SIGNATURE);
        w32(&mut b, 0x3C, 0x80);
        let nt = 0x80usize;
        w32(&mut b, nt, IMAGE_NT_SIGNATURE);
        let fh = nt + 4;
        w16(&mut b, fh, IMAGE_FILE_MACHINE_I386);
        w16(&mut b, fh + 2, 2); // nsections
        w16(&mut b, fh + 16, 224);
        w16(&mut b, fh + 18, IMAGE_FILE_DLL | 0x0002);
        let oh = fh + 20;
        w16(&mut b, oh, IMAGE_NT_OPTIONAL_HDR_MAGIC);
        w32(&mut b, oh + 16, 0x1000); // AddressOfEntryPoint
        w32(&mut b, oh + 28, 0x400000); // ImageBase
        w16(&mut b, oh + 48, 6); // MajorSubsystemVersion
        w16(&mut b, oh + 50, 0); // Minor
        w32(&mut b, oh + 56, 0x3000); // SizeOfImage
        w32(&mut b, oh + 60, 0x200); // SizeOfHeaders
        w32(&mut b, oh + 92, 16);
        let dir = oh + 96;
        let setdir = |b: &mut Vec<u8>, i: usize, va: u32, sz: u32| { w32(b, dir + i * 8, va); w32(b, dir + i * 8 + 4, sz); };
        setdir(&mut b, 0, 0x1100, 0xA0); // export
        setdir(&mut b, 1, 0x1200, 0x28); // import
        setdir(&mut b, 5, 0x1300, 12); // basereloc
        setdir(&mut b, 3, 0x1400, 8); // exception (ignored)
        // секции по PE_SECTIONS: oh+224
        let sec = oh + 224;
        b[sec..sec + 5].copy_from_slice(b".text");
        w32(&mut b, sec + 8, 0x380); // VirtualSize
        w32(&mut b, sec + 12, 0x1000);
        w32(&mut b, sec + 16, 0x400); // SizeOfRawData (VA1000..13FF = file200..5FF)
        w32(&mut b, sec + 20, 0x200); // PointerToRawData
        w32(&mut b, sec + 36, 0x6000_0020);
        let s2 = sec + 40;
        b[s2..s2 + 5].copy_from_slice(b".data");
        w32(&mut b, s2 + 8, 0x300);
        w32(&mut b, s2 + 12, 0x2000);
        w32(&mut b, s2 + 16, 0x100);
        w32(&mut b, s2 + 20, 0x600);
        // VA->file для .text: file = VA - 0xE00. Сырьё релок-целей:
        w32(&mut b, 0x210, 0x0040_1010); // VA1010
        w16(&mut b, 0x220, 0x4000); // VA1020
        // экспорт VA1100 = file300
        let ex = 0x300usize;
        w32(&mut b, ex + 12, 0x1180); // Name RVA
        w32(&mut b, ex + 16, 1); // Base
        w32(&mut b, ex + 20, 3); // NumberOfFunctions
        w32(&mut b, ex + 24, 2); // NumberOfNames
        w32(&mut b, ex + 28, 0x1140); // AddressOfFunctions RVA
        w32(&mut b, ex + 32, 0x1150); // AddressOfNames RVA
        w32(&mut b, ex + 36, 0x1160); // AddressOfNameOrdinals RVA
        w32(&mut b, 0x340, 0x1010); w32(&mut b, 0x344, 0); w32(&mut b, 0x348, 0x1190);
        w32(&mut b, 0x350, 0x1170); w32(&mut b, 0x354, 0x1178);
        w16(&mut b, 0x360, 0); w16(&mut b, 0x362, 2);
        b[0x370..0x370 + 6].copy_from_slice(b"Alpha\0");
        b[0x378..0x378 + 5].copy_from_slice(b"Beta\0");
        b[0x380..0x380 + 10].copy_from_slice(b"TEST.dll\0\0");
        b[0x390..0x390 + 12].copy_from_slice(b"OTHER.Func\0\0");
        // импорт VA1200 = file400: OFT=0x1240, Name=0x1280, FT=0x1260
        w32(&mut b, 0x400, 0x1240); w32(&mut b, 0x40C, 0x1280); w32(&mut b, 0x410, 0x1260);
        b[0x480..0x480 + 13].copy_from_slice(b"KERNEL32.dll\0");
        w32(&mut b, 0x440, 0x12A0); w32(&mut b, 0x444, 0x8000_002A); w32(&mut b, 0x448, 0);
        w32(&mut b, 0x460, 0x12A0); w32(&mut b, 0x464, 0x8000_002A); w32(&mut b, 0x468, 0);
        w16(&mut b, 0x4A0, 5);
        b[0x4A2..0x4A2 + 12].copy_from_slice(b"ExitProcess\0");
        // релоки VA1300 = file500: блок VA1000 size12: HIGHLOW+0x10, HIGH+0x20
        w32(&mut b, 0x500, 0x1000); w32(&mut b, 0x504, 12);
        w16(&mut b, 0x508, (3 << 12) | 0x10); w16(&mut b, 0x50A, (1 << 12) | 0x20);
        b
    }
    fn loaded_image() -> Vec<u8> { map_file_image_to_loaded(&make_image()).unwrap() }
    fn make_wm(image: &[u8]) -> WineModRef {
        let _ = parse_nt_headers(image).unwrap();
        WineModRef {
            module: 0x400000, module_type: Module32Type::Pe,
            pe_import_rva: Some(0x1200), pe_export_rva: Some(0x1100), pe_resource_rva: None,
            tlsindex: -1, n_deps: 0, deps: vec![], flags: 0, ref_count: 0,
            filename: b"C:\\TEST.dll".to_vec(), modname: b"TEST.dll".to_vec(),
            short_filename: None, short_modname: None,
        }
    }

    #[test]
    fn headers_sections_byte_exact() {
        let img = make_image();
        let nt = parse_nt_headers(&img).unwrap();
        assert_eq!(nt.nt_offset, 0x80);
        assert_eq!(nt.signature, IMAGE_NT_SIGNATURE);
        assert_eq!(nt.file_header.machine, IMAGE_FILE_MACHINE_I386);
        assert_eq!(nt.file_header.number_of_sections, 2);
        assert_eq!(nt.file_header.size_of_optional_header, 224);
        assert_eq!(nt.optional_header.image_base, 0x400000);
        assert_eq!(nt.optional_header.address_of_entry_point, 0x1000);
        assert_eq!(nt.data_directory(0), DataDirectory { virtual_address: 0x1100, size: 0xA0 });
        let secs = parse_sections(&img, &nt).unwrap();
        assert_eq!(secs[0].name_lossy(), ".text");
        assert_eq!(secs[0].virtual_address, 0x1000);
        assert_eq!(secs[0].misc_virtual_size, 0x380);
        assert_eq!(secs[1].virtual_address, 0x2000);
        // calc_vma_size: max(0x1200,0x1180, 0x2100,0x2300)=0x2300
        assert_eq!(calc_vma_size_from_sections(&secs), 0x2300);
        assert_eq!(calc_vma_size(&img).unwrap(), 0x2300);
    }

    #[test]
    fn plan_checks() {
        let img = make_image();
        let p = plan_load_image(&img, img.len() as u32).unwrap();
        assert_eq!(p.rawsize, 0x700); // max raw end: .text 0x600, .data 0x700
        assert_eq!(p.lowest_va, 0x1000);
        assert_eq!(p.version_word, 0x0600);
        assert!(!p.aoep_below_lowest);
        let mut bad = img.clone(); w16(&mut bad, 0, 0x1234);
        assert_eq!(plan_load_image(&bad, 1), Err(PeError::BadDosSignature(0x1234)));
        let mut bad2 = img.clone(); w16(&mut bad2, 0x84, IMAGE_FILE_MACHINE_POWERPC);
        assert_eq!(plan_load_image(&bad2, 1), Err(PeError::UnsupportedMachine(0x1F0)));
        assert_eq!(machine_name(0x1F0), "PowerPC");
        assert_eq!(machine_name(0x9999), "Unknown-9999");
        assert_eq!(plan_load_image(&img, 0x100), Err(PeError::FileTooSmall { rawsize: 0x700, file_size: 0x100 }));
    }

    #[test]
    fn exports_dump_and_find() {
        let img = loaded_image();
        let rows = dump_exports(&img, 0x400000).unwrap();
        assert_eq!(rows.len(), 2); // нулевая функция пропущена
        assert_eq!(rows[0].ordinal_display, 1);
        assert_eq!(rows[0].name.as_deref(), Some(&b"Alpha"[..]));
        assert_eq!(rows[1].forwarded.as_deref(), Some(&b"OTHER.Func"[..]));
        assert!(format_export_dump_row(&rows[1]).contains("(forwarded -> OTHER.Func)"));

        let ex = parse_exports(&img, 0x1100).unwrap();
        assert_eq!(ex.module_name, b"TEST.dll");
        let by_name = find_exported_function_pure(&img, &ex, (0x1100, 0x11A0), ExportQuery::Name(b"Alpha"), false).unwrap();
        assert_eq!(by_name, ExportLookup::Address { ordinal_index: 0, rva: 0x1010, ename: Some(b"Alpha".to_vec()), search: ExportSearch::Binary });
        let by_ord = find_exported_function_pure(&img, &ex, (0x1100, 0x11A0), ExportQuery::OrdinalRaw(2), true).unwrap();
        // raw=2: ordinal=2-Base(1)=1 -> функция[1]==0 -> EmptyFunction
        assert_eq!(by_ord, ExportLookup::NotFound(SearchNote::EmptyFunction));
        let fwd = find_exported_function_pure(&img, &ex, (0x1100, 0x11A0), ExportQuery::Name(b"Beta"), false).unwrap();
        match fwd {
            ExportLookup::Forwarded { module, target, .. } => { assert_eq!(module, b"OTHER"); assert_eq!(target, b"Func"); }
            other => panic!("expected forwarded, got {other:?}"),
        }
        let oor = find_exported_function_pure(&img, &ex, (0x1100, 0x11A0), ExportQuery::OrdinalRaw(1 + 99), false).unwrap();
        assert_eq!(oor, ExportLookup::NotFound(SearchNote::OrdinalOutOfRange));
        assert!(!raw_word_is_name(0x1234) && raw_word_is_name(0x0001_0000));
    }

    #[test]
    fn find_name_near_and_forward_resolve() {
        let img = loaded_image();
        let wm = make_wm(&img);
        assert_eq!(pe_find_function_name(&img, &wm, 0x400000 + 0x1010), Some(&b"Alpha"[..]));
        assert_eq!(pe_find_function_name(&img, &wm, 0x400000 + 0x9999), None);
        // near с нисходящими функциями: Alpha->0x1200, Beta->0x1010, target 0x1100
        // j=1: last(0x1200)>=0x1100 && func(0x1010)<0x1100 => name[0]=Alpha (баг C сохранён)
        let mut img_near = img.clone();
        w32(&mut img_near, 0x1140, 0x1200);
        w32(&mut img_near, 0x1148, 0x1010);
        assert_eq!(pe_find_near_function_name(&img_near, &wm, 0x400000 + 0x1100), Some(&b"Alpha"[..]));
        assert_eq!(pe_find_near_function_name(&img, &wm, 0x400000 + 0x1180), None);
        let mut host = RecordingPeHost::default();
        let addr = pe_find_exported_function(&img, &wm, ExportQuery::Name(b"Beta"), false, &mut host);
        assert_eq!(addr, Some(host.proc_address));
        assert!(host.calls.iter().any(|c| c.contains("FindModule(OTHER)")));
    }

    #[test]
    fn imports_parse_and_fixup() {
        let mut img = loaded_image();
        let mods = parse_imports(&img, 0x1200).unwrap();
        assert_eq!(mods.len(), 1);
        assert!(mods[0].microsoft_style);
        assert_eq!(mods[0].name, b"KERNEL32.dll");
        assert_eq!(mods[0].thunks[0], ImportThunkKind::ByName(ImportByName { hint: 5, name: b"ExitProcess".to_vec() }));
        assert_eq!(mods[0].thunks[1], ImportThunkKind::Ordinal(42));

        // Borland: OFT=0 -> читаем FirstThunk; детект отключён первым нулём.
        let mut bor = img.clone();
        w32(&mut bor, 0x1200, 0);
        let mods2 = parse_imports(&bor, 0x1200).unwrap();
        assert!(!mods2[0].microsoft_style);
        assert_eq!(mods2[0].thunks.len(), 2);
        let (n, det) = import_count_and_detection(&[mods2[0].descriptor.clone()]);
        assert_eq!((n, det), (1, false));

        let wm = make_wm(&img);
        let mut host = RecordingPeHost::default();
        let rep = fixup_imports(&mut img, &wm, &mut host).unwrap();
        assert_eq!(rep.n_deps, 1);
        assert_eq!(rep.entries.len(), 2);
        assert_eq!(rd_u32(&img, 0x1260).unwrap(), 0x7000_1000 + 11); // ExitProcess len
        assert_eq!(rd_u32(&img, 0x1264).unwrap(), 0x7000_2000 + 42);
        assert!(host.calls.iter().any(|c| c.contains("LookupExternalByName(KERNEL32.dll,ExitProcess")));
    }

    #[test]
    fn relocations_real_patch() {
        let mut img = loaded_image();
        let blocks = parse_base_relocations(&img, 0x1300).unwrap();
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].type_offsets, vec![(3 << 12) | 0x10, (1 << 12) | 0x20]);
        let rep = do_relocations(&mut img, 0x1300, 0x500000).unwrap();
        assert_eq!(rep.delta, 0x100000);
        assert_eq!(rep.applied, 2);
        assert_eq!(rd_u32(&img, 0x1010).unwrap(), 0x0040_1010 + 0x100000);
        assert_eq!(rd_u16(&img, 0x1020).unwrap(), 0x4000 + 0x10); // hdelta
        // delta==0 — no-op
        let mut img2 = loaded_image();
        let rep0 = do_relocations(&mut img2, 0x1300, 0x400000).unwrap();
        assert_eq!(rep0.applied, 0);
        assert_eq!(rd_u32(&img2, 0x1010).unwrap(), 0x0040_1010);
    }

    #[test]
    fn load_image_preferred_and_reloc_fallback() {
        let img = make_image();
        let mut loaded = vec![0u8; 0x3000];
        let mut host = RecordingPeHost::default();
        let out = pe_load_image(&mut host, 3, b"C:\\TEST.dll", &img, &mut loaded).unwrap();
        assert_eq!(out.load_addr, 0x400000);
        assert_eq!(out.version_word, 0x0600);
        assert_eq!(out.reloc_rva, 0);
        assert_eq!(&loaded[0x1000..0x1004], &img[0x200..0x204]);
        assert!(host.calls.iter().any(|c| c.contains("dommap(h=3,addr=0x400000")));

        let mut loaded2 = vec![0u8; 0x3000];
        let mut host2 = RecordingPeHost { preferred_alloc_fails: true, fallback_alloc_addr: 0x500000, ..Default::default() };
        let out2 = pe_load_image(&mut host2, 3, b"C:\\TEST.dll", &img, &mut loaded2).unwrap();
        assert_eq!(out2.load_addr, 0x500000);
        assert_eq!(out2.reloc_rva, 0x1300);
        assert_eq!(rd_u32(&loaded2, 0x1010).unwrap(), 0x0040_1010 + 0x100000);
    }

    #[test]
    fn create_module_and_load_library() {
        let mut img = loaded_image();
        let mut host = RecordingPeHost::default();
        let out = pe_create_module(&mut img, 0x400000, b"C:\\dir\\TEST.dll", 0, false, &mut host).unwrap();
        assert_eq!(out.wm.modname, b"TEST.dll");
        assert_eq!(out.wm.module_type, Module32Type::Pe);
        assert_eq!(out.wm.tlsindex, -1);
        assert_eq!(out.wm.n_deps, 1);
        assert_eq!(out.export_dump.len(), 2);
        assert!(out.ignored_directories.iter().any(|d| d.index == 3));
        // только '\\' — прямой слэш не разделитель
        assert_eq!(WineModRef::modname_of(b"/tmp/x.dll"), b"/tmp/x.dll");

        let mut host2 = RecordingPeHost::default();
        host2.files.insert(b"TEST.dll".to_vec(), make_image());
        let wm = pe_load_library_ex_a_modref(&mut host2, b"TEST.dll", 0).unwrap();
        assert_eq!(wm.n_deps, 1);
        assert_eq!(host2.last_error, 0);
        let none = pe_load_library_ex_a_modref(&mut host2, b"nope.dll", 0);
        assert!(none.is_none());
    }

    #[test]
    fn init_dll_and_unload() {
        let img = loaded_image();
        let wm = make_wm(&img);
        let mut host = RecordingPeHost::default();
        // DllMain не экспортирован -> entrypoint 0x1000
        assert!(pe_init_dll(&mut host, &img, &wm, DLL_PROCESS_ATTACH, 0));
        assert_eq!(host.entry_calls, vec![(0x400000 + 0x1000, 0x400000, DLL_PROCESS_ATTACH, 0)]);

        // Экспорт DllMain -> ord1 func 0x1010
        let mut img2 = loaded_image();
        img2[0x1178..0x1178 + 5].copy_from_slice(b"DllMa");
        img2[0x1178 + 5] = b'i';
        img2[0x1178 + 6] = b'n';
        img2[0x1178 + 7] = 0;
        w16(&mut img2, 0x1162, 1); // ordinal "DllMain" -> 1 ... func[1]=0 в билдере
        w32(&mut img2, 0x1144, 0x1020);
        let mut host2 = RecordingPeHost::default();
        assert!(pe_init_dll(&mut host2, &img2, &wm, DLL_THREAD_ATTACH, 7));
        assert_eq!(host2.entry_calls[0].0, 0x400000 + 0x1020);

        let mut host3 = RecordingPeHost::default();
        pe_unload_library(&mut host3, wm.clone());
        assert!(host3.calls.iter().any(|c| c.starts_with("VirtualFree(0x400000")));
        assert!(host3.calls.iter().any(|c| c == "HeapFree(wm)"));
    }

    #[test]
    fn map_file_to_loaded() {
        let img = make_image();
        let loaded = map_file_image_to_loaded(&img).unwrap();
        assert_eq!(loaded.len(), 0x3000);
        assert_eq!(&loaded[0x1000..0x1004], &img[0x200..0x204]);
        assert_eq!(&loaded[0x2000..0x2004], &img[0x600..0x604]);
    }
}
