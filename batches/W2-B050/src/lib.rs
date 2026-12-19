//! Порт `engine/common/library.c` + `library.h` (Xash3D): враппер загрузки
//! динамических библиотек.
//!
//! Что здесь REAL, а что stub — см. SUMMARY.md. Кратко: вся логика имен
//! (lib-префикс / POSTFIX / ARCH_SUFFIX / расширение), нормализация пути из
//! `FS_FindLibrary`, парсинг PE-экспортов (`LibraryLoadSymbols` по байтам),
//! релокации/protection-таблица кастомного PE-лоадера, буфер ошибок
//! `lasterror[1024]` и кэш загруженных библиотек с refcount — настоящие и
//! работают против треита [`LibLoader`]. На Unix [`DlopenLoader`] —
//! настоящий `dlopen(path, RTLD_NOW)`/`dlsym`/`dlclose`/`dlerror`/`dladdr`
//! из libc (FFI в `native_dl`, ноль внешних крейтов); вне Unix —
//! null-handle/no-op. Win32 MemoryModule-лоадер и wine DLL_LOADER в этом
//! порте не реализованы: custom-ветки возвращают None/no-op, а
//! [`memory_load_library`] после валидации заголовков возвращает Err.

use std::cell::RefCell;
use std::collections::HashSet;

// ---------------------------------------------------------------------------
// Константы из library.h / port.h / filesystem.c
// ---------------------------------------------------------------------------

pub const DOS_SIGNATURE: u16 = 0x5A4D; // MZ
pub const NT_SIGNATURE: u32 = 0x0000_4550; // PE\0\0
pub const NUMBER_OF_DIRECTORY_ENTRIES: usize = 16;
pub const MAX_LIBRARY_EXPORTS: usize = 4096;
pub const LIBRARY_ERROR_SIZE: usize = 1024; // char lasterror[1024]
pub const DLL_NAME_LEN: usize = 32; // char dllName[32] в dll_user_t
pub const CRYPT_KEY: i32 = 0x1234_5678; // FS_CheckForCrypt: ключ по смещению 64
pub const CRYPT_KEY_OFFSET: usize = 64;

/// `RTLD_NOW` в glibc/Linux. Интегратор на других ОС подставит своё значение;
/// в C все dlopen в library.c идут с этим флагом.
pub const RTLD_NOW: u32 = 2;

// Размеры структур из library.h (актуальны для чтения файлов в LibraryLoadSymbols)
pub const DOS_HEADER_SIZE: usize = 64;
pub const PE_HEADER_SIZE: usize = 20;
pub const SECTION_HEADER_SIZE: usize = 40;
pub const DATA_DIRECTORY_SIZE: usize = 8;
pub const OPTIONAL_HEADER_SIZE: usize = 224; // PE32: 96 + 16*8
pub const EXPORT_DIRECTORY_SIZE: usize = 40;

// ---------------------------------------------------------------------------
// PE-структуры (library.h), repr(C), парсятся из байтов без unsafe.
// ---------------------------------------------------------------------------

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DosHeader {
    pub e_magic: u16,
    pub e_cblp: u16,
    pub e_cp: u16,
    pub e_crlc: u16,
    pub e_cparhdr: u16,
    pub e_minalloc: u16,
    pub e_maxalloc: u16,
    pub e_ss: u16,
    pub e_sp: u16,
    pub e_csum: u16,
    pub e_ip: u16,
    pub e_cs: u16,
    pub e_lfarlc: u16,
    pub e_ovno: u16,
    pub e_res: [u16; 4],
    pub e_oemid: u16,
    pub e_oeminfo: u16,
    pub e_res2: [u16; 10],
    pub e_lfanew: i32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PeHeader {
    pub machine: u16,
    pub number_of_sections: u16,
    pub time_date_stamp: u32,
    pub pointer_to_symbol_table: u32,
    pub number_of_symbols: u32,
    pub size_of_optional_header: u16,
    pub characteristics: u16,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DataDirectory {
    pub virtual_address: u32,
    pub size: u32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OptionalHeader {
    pub magic: u16,
    pub major_linker_version: u8,
    pub minor_linker_version: u8,
    pub size_of_code: u32,
    pub size_of_initialized_data: u32,
    pub size_of_uninitialized_data: u32,
    pub address_of_entry_point: u32,
    pub base_of_code: u32,
    pub base_of_data: u32,
    pub image_base: u32,
    pub section_alignment: u32,
    pub file_alignment: u32,
    pub major_operating_system_version: u16,
    pub minor_operating_system_version: u16,
    pub major_image_version: u16,
    pub minor_image_version: u16,
    pub major_subsystem_version: u16,
    pub minor_subsystem_version: u16,
    pub win32_version_value: u32,
    pub size_of_image: u32,
    pub size_of_headers: u32,
    pub check_sum: u32,
    pub subsystem: u16,
    pub dll_characteristics: u16,
    pub size_of_stack_reserve: u32,
    pub size_of_stack_commit: u32,
    pub size_of_heap_reserve: u32,
    pub size_of_heap_commit: u32,
    pub loader_flags: u32,
    pub number_of_rva_and_sizes: u32,
    pub data_directory: [DataDirectory; NUMBER_OF_DIRECTORY_ENTRIES],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SectionHeader {
    pub name: [u8; 8],
    /// union Misc { PhysicalAddress | VirtualSize } — в файле лежит VirtualSize.
    pub misc_virtual_size: u32,
    pub virtual_address: u32,
    pub size_of_raw_data: u32,
    pub pointer_to_raw_data: u32,
    pub pointer_to_relocations: u32,
    pub pointer_to_linenumbers: u32,
    pub number_of_relocations: u16,
    pub number_of_linenumbers: u16,
    pub characteristics: u32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ExportDirectory {
    pub characteristics: u32,
    pub time_date_stamp: u32,
    pub major_version: u16,
    pub minor_version: u16,
    pub name: u32,
    pub base: u32,
    pub number_of_functions: u32,
    pub number_of_names: u32,
    pub address_of_functions: u32,
    pub address_of_names: u32,
    pub address_of_name_ordinals: u32,
}

// --- helpers чтения little-endian (вызывающий код гарантирует границы) ---

fn rd_u16(d: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([d[o], d[o + 1]])
}
fn rd_u32(d: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([d[o], d[o + 1], d[o + 2], d[o + 3]])
}
fn rd_i32(d: &[u8], o: usize) -> i32 {
    i32::from_le_bytes([d[o], d[o + 1], d[o + 2], d[o + 3]])
}
fn rd_u8(d: &[u8], o: usize) -> u8 {
    d[o]
}

pub fn parse_dos_header(data: &[u8]) -> Option<DosHeader> {
    if data.len() < DOS_HEADER_SIZE {
        return None;
    }
    let w = |i: usize| rd_u16(data, i * 2);
    let mut e_res = [0u16; 4];
    for (i, v) in e_res.iter_mut().enumerate() {
        *v = w(14 + i);
    }
    let mut e_res2 = [0u16; 10];
    for (i, v) in e_res2.iter_mut().enumerate() {
        *v = w(20 + i);
    }
    Some(DosHeader {
        e_magic: w(0),
        e_cblp: w(1),
        e_cp: w(2),
        e_crlc: w(3),
        e_cparhdr: w(4),
        e_minalloc: w(5),
        e_maxalloc: w(6),
        e_ss: w(7),
        e_sp: w(8),
        e_csum: w(9),
        e_ip: w(10),
        e_cs: w(11),
        e_lfarlc: w(12),
        e_ovno: w(13),
        e_res,
        e_oemid: w(18),
        e_oeminfo: w(19),
        e_res2,
        e_lfanew: rd_i32(data, 60),
    })
}

pub fn parse_pe_header(data: &[u8], off: usize) -> Option<PeHeader> {
    if off.checked_add(PE_HEADER_SIZE)? > data.len() {
        return None;
    }
    Some(PeHeader {
        machine: rd_u16(data, off),
        number_of_sections: rd_u16(data, off + 2),
        time_date_stamp: rd_u32(data, off + 4),
        pointer_to_symbol_table: rd_u32(data, off + 8),
        number_of_symbols: rd_u32(data, off + 12),
        size_of_optional_header: rd_u16(data, off + 16),
        characteristics: rd_u16(data, off + 18),
    })
}

pub fn parse_optional_header(data: &[u8], off: usize) -> Option<OptionalHeader> {
    if off.checked_add(OPTIONAL_HEADER_SIZE)? > data.len() {
        return None;
    }
    let mut data_directory = [DataDirectory::default(); NUMBER_OF_DIRECTORY_ENTRIES];
    for i in 0..NUMBER_OF_DIRECTORY_ENTRIES {
        let o = off + 96 + i * DATA_DIRECTORY_SIZE;
        data_directory[i] = DataDirectory {
            virtual_address: rd_u32(data, o),
            size: rd_u32(data, o + 4),
        };
    }
    Some(OptionalHeader {
        magic: rd_u16(data, off),
        major_linker_version: rd_u8(data, off + 2),
        minor_linker_version: rd_u8(data, off + 3),
        size_of_code: rd_u32(data, off + 4),
        size_of_initialized_data: rd_u32(data, off + 8),
        size_of_uninitialized_data: rd_u32(data, off + 12),
        address_of_entry_point: rd_u32(data, off + 16),
        base_of_code: rd_u32(data, off + 20),
        base_of_data: rd_u32(data, off + 24),
        image_base: rd_u32(data, off + 28),
        section_alignment: rd_u32(data, off + 32),
        file_alignment: rd_u32(data, off + 36),
        major_operating_system_version: rd_u16(data, off + 40),
        minor_operating_system_version: rd_u16(data, off + 42),
        major_image_version: rd_u16(data, off + 44),
        minor_image_version: rd_u16(data, off + 46),
        major_subsystem_version: rd_u16(data, off + 48),
        minor_subsystem_version: rd_u16(data, off + 50),
        win32_version_value: rd_u32(data, off + 52),
        size_of_image: rd_u32(data, off + 56),
        size_of_headers: rd_u32(data, off + 60),
        check_sum: rd_u32(data, off + 64),
        subsystem: rd_u16(data, off + 68),
        dll_characteristics: rd_u16(data, off + 70),
        size_of_stack_reserve: rd_u32(data, off + 72),
        size_of_stack_commit: rd_u32(data, off + 76),
        size_of_heap_reserve: rd_u32(data, off + 80),
        size_of_heap_commit: rd_u32(data, off + 84),
        loader_flags: rd_u32(data, off + 88),
        number_of_rva_and_sizes: rd_u32(data, off + 92),
        data_directory,
    })
}

pub fn parse_section_header(data: &[u8], off: usize) -> Option<SectionHeader> {
    if off.checked_add(SECTION_HEADER_SIZE)? > data.len() {
        return None;
    }
    let mut name = [0u8; 8];
    name.copy_from_slice(&data[off..off + 8]);
    Some(SectionHeader {
        name,
        misc_virtual_size: rd_u32(data, off + 8),
        virtual_address: rd_u32(data, off + 12),
        size_of_raw_data: rd_u32(data, off + 16),
        pointer_to_raw_data: rd_u32(data, off + 20),
        pointer_to_relocations: rd_u32(data, off + 24),
        pointer_to_linenumbers: rd_u32(data, off + 28),
        number_of_relocations: rd_u16(data, off + 32),
        number_of_linenumbers: rd_u16(data, off + 34),
        characteristics: rd_u32(data, off + 36),
    })
}

pub fn parse_export_directory(data: &[u8], off: usize) -> Option<ExportDirectory> {
    if off.checked_add(EXPORT_DIRECTORY_SIZE)? > data.len() {
        return None;
    }
    Some(ExportDirectory {
        characteristics: rd_u32(data, off),
        time_date_stamp: rd_u32(data, off + 4),
        major_version: rd_u16(data, off + 8),
        minor_version: rd_u16(data, off + 10),
        name: rd_u32(data, off + 12),
        base: rd_u32(data, off + 16),
        number_of_functions: rd_u32(data, off + 20),
        number_of_names: rd_u32(data, off + 24),
        address_of_functions: rd_u32(data, off + 28),
        address_of_names: rd_u32(data, off + 32),
        address_of_name_ordinals: rd_u32(data, off + 36),
    })
}

/// Информация из заголовков PE, нужная MemoryLoadLibrary (валидация + план).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PeImageInfo {
    pub e_lfanew: i32,
    pub machine: u16,
    pub number_of_sections: u16,
    pub size_of_optional_header: u16,
    pub image_base: u32,
    pub size_of_image: u32,
    pub size_of_headers: u32,
    pub address_of_entry_point: u32,
    pub size_of_initialized_data: u32,
    pub size_of_uninitialized_data: u32,
    pub export_rva: u32,
    pub export_size: u32,
}

/// Валидация как в MemoryLoadLibrary: MZ, потом PE-сигнатура по e_lfanew.
/// Ошибки — дословно C-строки (с именем файла).
pub fn validate_pe_image(data: &[u8], name: &str) -> Result<PeImageInfo, String> {
    if data.is_empty() {
        return Err(format!("couldn't load {name}"));
    }
    let dos = parse_dos_header(data)
        .ok_or_else(|| format!("{name} it's not a valid executable file"))?;
    if dos.e_magic != DOS_SIGNATURE {
        return Err(format!("{name} it's not a valid executable file"));
    }
    let nt_off = dos.e_lfanew;
    if nt_off < 0 || (nt_off as usize).checked_add(4).map(|e| e > data.len()).unwrap_or(true) {
        return Err(format!("{name} missing PE header"));
    }
    let nt = nt_off as usize;
    if rd_u32(data, nt) != NT_SIGNATURE {
        return Err(format!("{name} missing PE header"));
    }
    let pe = parse_pe_header(data, nt + 4)
        .ok_or_else(|| format!("{name} missing PE header"))?;
    let opt = parse_optional_header(data, nt + 4 + PE_HEADER_SIZE)
        .unwrap_or_default();
    let exp = opt.data_directory[0];
    Ok(PeImageInfo {
        e_lfanew: dos.e_lfanew,
        machine: pe.machine,
        number_of_sections: pe.number_of_sections,
        size_of_optional_header: pe.size_of_optional_header,
        image_base: opt.image_base,
        size_of_image: opt.size_of_image,
        size_of_headers: opt.size_of_headers,
        address_of_entry_point: opt.address_of_entry_point,
        size_of_initialized_data: opt.size_of_initialized_data,
        size_of_uninitialized_data: opt.size_of_uninitialized_data,
        export_rva: exp.virtual_address,
        export_size: exp.size,
    })
}

// ---------------------------------------------------------------------------
// dll_user_t (library.h)
// ---------------------------------------------------------------------------

/// dllname обрезается под `char[32]`: Q_strncpy в FS_FindLibrary.
pub fn truncate_dll_name(name: &str) -> String {
    if name.len() <= DLL_NAME_LEN {
        return name.to_string();
    }
    let mut end = DLL_NAME_LEN;
    while end > 0 && !name.is_char_boundary(end) {
        end -= 1;
    }
    name[..end].to_string()
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DllUser {
    /// hInstance бэкенда: dlopen-handle либо MEMORYMODULE*. 0 = NULL.
    pub h_instance: usize,
    pub custom_loader: bool,
    pub encrypted: bool,
    pub dll_name: String,
    pub full_path: String,
    pub short_path: String,
    pub ordinals: Vec<u16>,
    pub funcs: Vec<u32>,
    /// `char *names[MAX_LIBRARY_EXPORTS]`; None = NULL-запись (name_offset==0).
    pub names: Vec<Option<String>>,
    pub num_ordinals: usize,
    pub func_base: u32,
}

/// C-имя типа из library.h.
pub type dll_user_t = DllUser;

impl DllUser {
    pub fn new(
        dllname: &str,
        full_path: String,
        short_path: String,
        custom_loader: bool,
        encrypted: bool,
    ) -> Self {
        DllUser {
            h_instance: 0,
            custom_loader,
            encrypted,
            dll_name: truncate_dll_name(dllname),
            full_path,
            short_path,
            ordinals: Vec::new(),
            funcs: Vec::new(),
            names: Vec::new(),
            num_ordinals: 0,
            func_base: 0,
        }
    }

    /// FreeNameFuncGlobals: освобождение таблиц ординалов/функций/имён.
    pub fn free_name_func_globals(&mut self) {
        self.ordinals.clear();
        self.funcs.clear();
        self.names.clear();
        self.num_ordinals = 0;
        self.func_base = 0;
    }

    pub fn apply_exports(&mut self, mut exports: PeExports) {
        self.ordinals = std::mem::take(&mut exports.ordinals);
        self.funcs = std::mem::take(&mut exports.funcs);
        self.names = std::mem::take(&mut exports.names);
        self.num_ordinals = exports.num_ordinals;
        self.func_base = exports.func_base;
    }
}

// ---------------------------------------------------------------------------
// Глобальный буфер ошибок: lasterror[1024], Com_*LibraryError
// ---------------------------------------------------------------------------

thread_local! {
    static LIBRARY_ERROR: RefCell<String> = RefCell::new(String::new());
}

/// Один Q_strncat в lasterror: дозапись с обрезкой до 1023 байт (char-boundary).
fn append_truncated(buf: &mut String, src: &str) {
    let room = LIBRARY_ERROR_SIZE.saturating_sub(1).saturating_sub(buf.len());
    if room == 0 {
        return;
    }
    let mut take = room.min(src.len());
    while take > 0 && !src.is_char_boundary(take) {
        take -= 1;
    }
    buf.push_str(&src[..take]);
}

/// Com_PushLibraryError: ошибка + "\n", каждая часть — отдельным Q_strncat.
pub fn com_push_library_error(error: &str) {
    LIBRARY_ERROR.with(|b| {
        let mut buf = b.borrow_mut();
        append_truncated(&mut buf, error);
        append_truncated(&mut buf, "\n");
    });
}

pub fn com_reset_library_error() {
    LIBRARY_ERROR.with(|b| b.borrow_mut().clear());
}

pub fn com_get_library_error() -> String {
    LIBRARY_ERROR.with(|b| b.borrow().clone())
}

/// Та же логика, но для явного буфера (удобно для интегратора/тестов).
#[derive(Debug, Clone, Default)]
pub struct LibraryError {
    pub buf: String,
}
impl LibraryError {
    pub fn new() -> Self {
        LibraryError { buf: String::new() }
    }
    pub fn push(&mut self, error: &str) {
        append_truncated(&mut self.buf, error);
        append_truncated(&mut self.buf, "\n");
    }
    pub fn reset(&mut self) {
        self.buf.clear();
    }
    pub fn as_str(&self) -> &str {
        &self.buf
    }
}

// ---------------------------------------------------------------------------
// Имена библиотек: port.h (MENUDLL/CLIENTDLL/...) + платформенные ветки C
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlatformKind {
    Windows,
    LinuxGeneric,
    MacOS,
    Android,
    Sailfish,
    Haiku,
    Emscripten,
    Ios,
}

impl PlatformKind {
    pub fn from_cfg() -> Self {
        #[cfg(target_os = "windows")]
        {
            PlatformKind::Windows
        }
        #[cfg(target_os = "macos")]
        {
            PlatformKind::MacOS
        }
        #[cfg(target_os = "android")]
        {
            PlatformKind::Android
        }
        #[cfg(target_arch = "wasm32")]
        {
            PlatformKind::Emscripten
        }
        #[cfg(not(any(
            target_os = "windows",
            target_os = "macos",
            target_os = "android",
            target_arch = "wasm32"
        )))]
        {
            PlatformKind::LinuxGeneric
        }
    }
}

/// port.h: `#define ARCH_SUFFIX "64"` при XASH_64BIT, иначе пусто.
pub fn arch_suffix(is_64bit: bool) -> &'static str {
    if is_64bit {
        "64"
    } else {
        ""
    }
}

/// OS_LIB_EXT из port.h.
pub fn os_lib_ext(platform: PlatformKind) -> &'static str {
    match platform {
        PlatformKind::Windows => "dll",
        PlatformKind::MacOS | PlatformKind::Ios => "dylib",
        _ => "so",
    }
}

/// POSTFIX из port.h: Android LOAD_HARDFP -> "_hardfp", Haiku -> "-haiku".
pub fn platform_postfix(platform: PlatformKind, android_hardfp: bool) -> &'static str {
    match platform {
        PlatformKind::Android => {
            if android_hardfp {
                "_hardfp"
            } else {
                ""
            }
        }
        PlatformKind::Haiku => "-haiku",
        _ => "",
    }
}

/// MNUDLL из port.h дословно по платформам.
pub fn menu_dll_name(platform: PlatformKind, is_64bit: bool, android_hardfp: bool) -> String {
    let ext = os_lib_ext(platform);
    let arch = arch_suffix(is_64bit);
    match platform {
        PlatformKind::Windows => format!("menu{arch}.{ext}"),
        PlatformKind::Android | PlatformKind::Sailfish => {
            format!("libmenu{}.{ext}", platform_postfix(platform, android_hardfp))
        }
        PlatformKind::Haiku => format!("libmenu.{ext}"), // без POSTFIX и ARCH_SUFFIX
        _ => format!("libxashmenu{arch}.{ext}"),
    }
}

pub fn client_dll_name(platform: PlatformKind, is_64bit: bool, android_hardfp: bool) -> String {
    let ext = os_lib_ext(platform);
    let arch = arch_suffix(is_64bit);
    match platform {
        PlatformKind::Windows => format!("client{arch}.{ext}"),
        PlatformKind::Android | PlatformKind::Sailfish => {
            format!("libclient{}.{ext}", platform_postfix(platform, android_hardfp))
        }
        PlatformKind::Haiku => {
            format!("libclient{}{arch}.{ext}", platform_postfix(platform, android_hardfp))
        }
        _ => format!("client{arch}.{ext}"),
    }
}

/// SERVERDLL в port.h есть только у Android/Sailfish/Haiku.
pub fn server_dll_name(
    platform: PlatformKind,
    is_64bit: bool,
    android_hardfp: bool,
) -> Option<String> {
    let ext = os_lib_ext(platform);
    let arch = arch_suffix(is_64bit);
    match platform {
        PlatformKind::Android | PlatformKind::Sailfish => {
            Some(format!("libserver{}.{ext}", platform_postfix(platform, android_hardfp)))
        }
        PlatformKind::Haiku => {
            Some(format!("libserver{}{arch}.{ext}", platform_postfix(platform, android_hardfp)))
        }
        _ => None,
    }
}

/// VGUI_SUPPORT_DLL из port.h.
pub fn vgui_support_dll_name(platform: PlatformKind) -> String {
    match platform {
        PlatformKind::Windows => "../vgui_support.dll".to_string(),
        _ => format!("libvgui_support.{}", os_lib_ext(platform)),
    }
}

// --- Платформенные попытки dlopen из Com_LoadLibrary (формат строк дословно) ---

/// Android: `"%s/lib%s"POSTFIX"."OS_LIB_EXT` для XASH3D_GAMELIBDIR, XASH3D_ENGLIBDIR.
pub fn android_lib_paths(dllname: &str, dirs: &[&str], postfix: &str, ext: &str) -> Vec<String> {
    dirs.iter()
        .map(|d| format!("{d}/lib{dllname}{postfix}.{ext}"))
        .collect()
}

/// Sailfish: dir0 = LIBPATH"/gamelibs/%s", dir1 = LIBPATH, формат `"%s/lib%s."EXT`
/// (LIBPATH уже с хвостовым '/', поэтому в C выходит двойной слэш — сохраняем).
pub fn sailfish_lib_paths(dllname: &str, gamefolder: &str, libpath: &str, ext: &str) -> Vec<String> {
    let dir0 = format!("{libpath}/gamelibs/{gamefolder}");
    // C: va(LIBPATH"/gamelibs/%s") при LIBPATH="/usr/lib/xash3d/" даёт тот же вид.
    vec![
        format!("{dir0}/lib{dllname}.{ext}"),
        format!("{libpath}/lib{dllname}.{ext}"),
    ]
}

/// Haiku: `"%s%s/%s"`, mirrordir + ("/"+gamefolder если dllname без "menu") + "/" + dllname.
pub fn haiku_mirror_path(dllname: &str, mirrordir: &str, gamefolder: Option<&str>) -> String {
    let game = match gamefolder {
        Some(g) if !dllname.contains("menu") => format!("/{g}"),
        _ => String::new(),
    };
    format!("{mirrordir}{game}/{dllname}")
}

/// Emscripten (EMSCRIPTEN_LIB_FS): LIBRARY_PREFIX + dllname + LIBRARY_SUFFIX из env.
pub fn emscripten_path(prefix: &str, dllname: &str, suffix: &str) -> String {
    format!("{prefix}{dllname}{suffix}")
}

/// iOS: `"%s_%s"`, postfix = g_szLibrarySuffix, если нет — gamefolder.
pub fn ios_postfix_name(dllname: &str, library_suffix: Option<&str>, gamefolder: &str) -> String {
    let postfix = library_suffix.unwrap_or(gamefolder);
    format!("{dllname}_{postfix}")
}

/// iOS_LoadLibraryInternal: сначала (опция) `"%s.framework/lib"` (sideload),
/// потом `"%s%s.framework/lib"` (DLOPEN_FRAMEWORKS) либо `"%s%s"` base+name.
pub fn ios_internal_attempts(name: &str, base_path: &str, frameworks: bool, sideload: bool) -> Vec<String> {
    let mut v = Vec::new();
    if sideload {
        v.push(format!("{name}.framework/lib"));
    }
    if frameworks {
        v.push(format!("{base_path}{name}.framework/lib"));
    } else {
        v.push(format!("{base_path}{name}"));
    }
    v
}

// ---------------------------------------------------------------------------
// FS_FindLibrary: нормализация имени (filesystem.c) + FS_DefaultExtension
// ---------------------------------------------------------------------------

/// Дословно FS_DefaultExtension: скан назад от конца до '/' или начала;
/// точка в последнем сегменте => расширение уже есть, иначе дописать `extension`
/// (расширение передаётся с точкой, как "." OS_LIB_EXT).
pub fn fs_default_extension(path: &str, extension: &str) -> String {
    if path.is_empty() {
        // В C это чтение *(path-1) — UB; в Rust просто дописываем.
        return extension.to_string();
    }
    let bytes = path.as_bytes();
    let mut i = bytes.len() - 1;
    loop {
        if bytes[i] == b'.' {
            return path.to_string();
        }
        if bytes[i] == b'/' || i == 0 {
            break;
        }
        i -= 1;
    }
    format!("{path}{extension}")
}

/// Расширение после последней точки последнего сегмента ('/' и '\' — разделители).
/// Аналог FS_FileExtension для наших нужд (сравнение с "dll").
pub fn file_extension(path: &str) -> &str {
    let seg_start = path.rfind(|c| c == '/' || c == '\\').map(|i| i + 1).unwrap_or(0);
    let seg = &path[seg_start..];
    match seg.rfind('.') {
        Some(dot) => &seg[dot + 1..],
        None => "",
    }
}

/// Нормализация FS_FindLibrary: срез `..\valve\`/`../valve/` (9 симв., регистро-
/// нечувствительно), '\' -> '/', всё в lower case, затем FS_DefaultExtension
/// "." OS_LIB_EXT. Пустое имя => None (C возвращает NULL).
pub fn normalize_dll_path(dllname: &str, ext: &str) -> Option<String> {
    if dllname.is_empty() {
        return None;
    }
    let mut start = 0usize;
    let lower_head: String = dllname.chars().take(9).collect::<String>().to_ascii_lowercase();
    if lower_head == "..\\valve\\" || lower_head == "../valve/" {
        start = 9;
    }
    let mut out = String::with_capacity(dllname.len() - start);
    for ch in dllname[start..].chars() {
        if ch == '\\' {
            out.push('/');
        } else {
            out.push(ch.to_ascii_lowercase());
        }
    }
    Some(fs_default_extension(&out, &format!(".{ext}")))
}

/// FS_CheckForCrypt по байтам файла: только ".dll" (без учёта регистра),
/// ключ i32 по смещению 64 == 0x12345678.
pub fn check_for_crypt_bytes(data: &[u8], dllname: &str) -> bool {
    if !file_extension(dllname).eq_ignore_ascii_case("dll") {
        return false;
    }
    if data.len() < CRYPT_KEY_OFFSET + 4 {
        return false;
    }
    rd_i32(data, CRYPT_KEY_OFFSET) == CRYPT_KEY
}

// ---------------------------------------------------------------------------
// GetMSVCName, Q_atoi, savestore offsets (ofs:)
// ---------------------------------------------------------------------------

/// GetMSVCName дословно: имя, начинающееся с '?' и содержащее "@@", режется:
/// отбрасывается '?', строка обрывается на "@@".
pub fn get_msvc_name(in_name: &str) -> String {
    if let Some(rest) = in_name.strip_prefix('?') {
        if let Some(pos) = in_name.find("@@") {
            // len = pos - in_name; out = in[1..len]
            let _ = rest;
            return in_name[1..pos].to_string();
        }
    }
    in_name.to_string()
}

/// Q_atoi/atoi: пропуск пробелов, знак, цифры; нет цифр => 0.
pub fn q_atoi(s: &str) -> i32 {
    let bytes = s.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() && (bytes[i] as char).is_whitespace() {
        i += 1;
    }
    let mut neg = false;
    if i < bytes.len() && (bytes[i] == b'-' || bytes[i] == b'+') {
        neg = bytes[i] == b'-';
        i += 1;
    }
    let mut val: i64 = 0;
    let mut any = false;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        any = true;
        val = val.saturating_mul(10).saturating_add((bytes[i] - b'0') as i64);
        i += 1;
    }
    if !any {
        return 0;
    }
    let v = if neg { -val } else { val };
    v.clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

/// "ofs:<int>" => смещение от pfnGameInit (Com_FunctionFromName_SR).
pub fn parse_ofs_offset(p_name: &str) -> Option<i64> {
    p_name.strip_prefix("ofs:").map(|rest| q_atoi(rest) as i64)
}

/// Com_OffsetNameForFunction: "ofs:%d" от базы pfnGameInit.
pub fn com_offset_name_for_function(function: usize, game_init_base: usize) -> String {
    let diff = (function as isize).wrapping_sub(game_init_base as isize) as i32;
    format!("ofs:{diff}")
}

// ---------------------------------------------------------------------------
// LibraryLoadSymbols по байтам файла (PE-экспорты) + поиск по ординалам
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PeExports {
    pub ordinals: Vec<u16>,
    pub funcs: Vec<u32>,
    pub names: Vec<Option<String>>,
    pub num_ordinals: usize,
    pub number_of_functions: u32,
    pub func_base: u32,
}

fn c_str_at(data: &[u8], off: usize) -> String {
    if off >= data.len() {
        return String::new();
    }
    let end = data[off..]
        .iter()
        .position(|&b| b == 0)
        .map(|p| off + p)
        .unwrap_or(data.len());
    String::from_utf8_lossy(&data[off..end]).into_owned()
}

/// Байтовая версия LibraryLoadSymbols (Win32-ветка C). Ошибки — те же строки,
/// в том же порядке проверок, что и в C (включая повторный текст про
/// "valid optional header" у чтения export_directory и чтение funcs ровно
/// num_ordinals записей — как в оригинале).
pub fn library_load_symbols_bytes(data: &[u8], short_path: &str) -> Result<PeExports, String> {
    let err = |msg: String| msg;
    let dos = parse_dos_header(data).ok_or_else(|| {
        err(format!("{short_path} has corrupted EXE header"))
    })?;
    if dos.e_magic != DOS_SIGNATURE {
        return Err(format!("{short_path} does not have a valid dll signature"));
    }
    if dos.e_lfanew < 0 {
        return Err(format!("{short_path} error seeking for new exe header"));
    }
    let nt = dos.e_lfanew as usize;
    if nt + 4 > data.len() {
        return Err(format!("{short_path} has corrupted NT header"));
    }
    if rd_u32(data, nt) != NT_SIGNATURE {
        return Err(format!("{short_path} does not have a valid NT signature"));
    }
    let pe = parse_pe_header(data, nt + 4)
        .ok_or_else(|| format!("{short_path} does not have a valid PE header"))?;
    if pe.size_of_optional_header == 0 {
        return Err(format!("{short_path} does not have an optional header"));
    }
    let opt_off = nt + 4 + PE_HEADER_SIZE;
    let optional = parse_optional_header(data, opt_off)
        .ok_or_else(|| format!("{short_path} optional header probably corrupted"))?;

    // Поиск секции, содержащей DataDirectory[0] (rdata в C).
    let mut rdata_delta: i64 = 0;
    let mut sec_off = opt_off + OPTIONAL_HEADER_SIZE;
    let mut found_at: Option<SectionHeader> = None;
    for _ in 0..pe.number_of_sections {
        let sh = parse_section_header(data, sec_off)
            .ok_or_else(|| format!("{short_path} error during reading section header"))?;
        sec_off += SECTION_HEADER_SIZE;
        let va = optional.data_directory[0].virtual_address;
        if va >= sh.virtual_address
            && va < sh.virtual_address.wrapping_add(sh.misc_virtual_size)
        {
            found_at = Some(sh);
            break;
        }
    }
    if let Some(sh) = found_at {
        rdata_delta = sh.virtual_address as i64 - sh.pointer_to_raw_data as i64;
    }

    let seek = |off: i64| -> Result<usize, String> {
        if off < 0 || off as usize > data.len() {
            Err(String::new()) // маркер, текст подставит вызывающий
        } else {
            Ok(off as usize)
        }
    };

    let exports_file_off = optional.data_directory[0].virtual_address as i64 - rdata_delta;
    let exports_off = seek(exports_file_off)
        .map_err(|_| format!("{short_path} does not have a valid exports section"))?;
    let export_directory = parse_export_directory(data, exports_off)
        .ok_or_else(|| format!("{short_path} does not have a valid optional header"))?;

    let num = export_directory.number_of_names as usize;
    if num > MAX_LIBRARY_EXPORTS {
        return Err(format!("{short_path} too many exports {num}"));
    }

    // ordinals
    let ord_file_off = export_directory.address_of_name_ordinals as i64 - rdata_delta;
    let ord_off = seek(ord_file_off)
        .map_err(|_| format!("{short_path} does not have a valid ordinals section"))?;
    if ord_off + num * 2 > data.len() {
        return Err(format!("{short_path} error during reading ordinals table"));
    }
    let mut ordinals = Vec::with_capacity(num);
    for i in 0..num {
        ordinals.push(rd_u16(data, ord_off + i * 2));
    }

    // funcs (C читает num_ordinals записей, не NumberOfFunctions — сохраняем)
    let func_file_off = export_directory.address_of_functions as i64 - rdata_delta;
    let func_off = seek(func_file_off)
        .map_err(|_| format!("{short_path} does not have a valid export address section"))?;
    if func_off + num * 4 > data.len() {
        return Err(format!("{short_path} error during reading export address section"));
    }
    let mut funcs = Vec::with_capacity(num);
    for i in 0..num {
        funcs.push(rd_u32(data, func_off + i * 4));
    }

    // names table (RVA-указатели)
    let name_file_off = export_directory.address_of_names as i64 - rdata_delta;
    let names_off = seek(name_file_off)
        .map_err(|_| format!("{short_path} file does not have a valid names section"))?;
    if names_off + num * 4 > data.len() {
        return Err(format!("{short_path} error during reading names table"));
    }
    let mut p_names = Vec::with_capacity(num);
    for i in 0..num {
        p_names.push(rd_u32(data, names_off + i * 4));
    }

    // FsGetString по каждому имени; name_offset==0 => NULL как в C.
    let mut names: Vec<Option<String>> = vec![None; num];
    let mut i = 0usize;
    while i < num {
        let noff = p_names[i] as i64 - rdata_delta;
        if noff != 0 {
            match seek(noff) {
                Ok(off) => {
                    names[i] = Some(get_msvc_name(&c_str_at(data, off)));
                }
                Err(_) => break,
            }
        }
        i += 1;
    }
    if i != num {
        return Err(format!("{short_path} error during loading names section"));
    }

    Ok(PeExports {
        ordinals,
        funcs,
        names,
        num_ordinals: num,
        number_of_functions: export_directory.number_of_functions,
        func_base: 0,
    })
}

/// funcBase из LibraryLoadSymbols: адрес GiveFnptrsToDll минус funcs[ordinal].
pub fn compute_func_base(
    names: &[Option<String>],
    ordinals: &[u16],
    funcs: &[u32],
    give_fnptrs_addr: usize,
) -> u32 {
    for (i, n) in names.iter().enumerate() {
        if n.as_deref() == Some("GiveFnptrsToDll") {
            let idx = ordinals.get(i).copied().unwrap_or(0) as usize;
            if let Some(rva) = funcs.get(idx) {
                return (give_fnptrs_addr as u32).wrapping_sub(*rva);
            }
            return 0;
        }
    }
    0
}

/// MemoryGetProcAddress (lookup по загруженному образу): поиск имени
/// регистро-нечувствителен (Q_stricmp в C), затем funcs[ordinal].
/// C проверяет `idx > NumberOfFunctions`; здесь граница безопасная (>= len).
pub fn pe_export_rva(exports: &PeExports, name: &str) -> Option<u32> {
    for (i, n) in exports.names.iter().enumerate() {
        let n = n.as_deref()?;
        if n.eq_ignore_ascii_case(name) {
            let idx = *exports.ordinals.get(i)? as usize;
            if idx >= exports.funcs.len() {
                return None;
            }
            return Some(exports.funcs[idx]);
        }
    }
    None
}

/// Com_FunctionFromName (Win32-ординальная ветка): точный strcmp по именам,
/// адрес = funcs[ordinals[i]] + funcBase; нет => 0.
pub fn function_from_name_ordinals(user: &DllUser, p_name: &str) -> usize {
    if user.h_instance == 0 || user.num_ordinals == 0 {
        return 0;
    }
    for i in 0..user.num_ordinals {
        if user.names.get(i).and_then(|n| n.as_deref()) == Some(p_name) {
            let idx = user.ordinals.get(i).copied().unwrap_or(0) as usize;
            if let Some(rva) = user.funcs.get(idx) {
                return (*rva as usize).wrapping_add(user.func_base as usize);
            }
            return 0;
        }
    }
    0
}

/// Com_NameForFunction (Win32): (dword)function - funcBase == funcs[ordinal].
pub fn name_for_function_ordinals(user: &DllUser, function: usize) -> Option<String> {
    if user.h_instance == 0 {
        return None;
    }
    let want = (function as u32).wrapping_sub(user.func_base);
    for i in 0..user.num_ordinals {
        let idx = user.ordinals.get(i).copied().unwrap_or(0) as usize;
        if user.funcs.get(idx) == Some(&want) {
            return user.names.get(i).cloned().flatten();
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Кастомный PE-лоадер (Win32 non-64): чистая логика
// ---------------------------------------------------------------------------

pub const PAGE_NOACCESS: u32 = 0x01;
pub const PAGE_READONLY: u32 = 0x02;
pub const PAGE_READWRITE: u32 = 0x04;
pub const PAGE_WRITECOPY: u32 = 0x08;
pub const PAGE_EXECUTE: u32 = 0x10;
pub const PAGE_EXECUTE_WRITECOPY: u32 = 0x20;
pub const PAGE_EXECUTE_READ: u32 = 0x40;
pub const PAGE_EXECUTE_READWRITE: u32 = 0x80;
pub const PAGE_NOCACHE: u32 = 0x200;

pub const IMAGE_SCN_MEM_EXECUTE: u32 = 0x2000_0000;
pub const IMAGE_SCN_MEM_READ: u32 = 0x4000_0000;
pub const IMAGE_SCN_MEM_WRITE: u32 = 0x8000_0000;
pub const IMAGE_SCN_MEM_DISCARDABLE: u32 = 0x0200_0000;
pub const IMAGE_SCN_MEM_NOT_CACHED: u32 = 0x0400_0000;
pub const IMAGE_SCN_CNT_INITIALIZED_DATA: u32 = 0x40;
pub const IMAGE_SCN_CNT_UNINITIALIZED_DATA: u32 = 0x80;

pub const IMAGE_REL_BASED_ABSOLUTE: u16 = 0;
pub const IMAGE_REL_BASED_HIGHLOW: u16 = 3;

/// ProtectionFlags[executable][readable][writeable] из library.c дословно.
pub fn protection_flags(executable: bool, readable: bool, writeable: bool) -> u32 {
    const TABLE: [[[u32; 2]; 2]; 2] = [
        [
            [PAGE_NOACCESS, PAGE_WRITECOPY],
            [PAGE_READONLY, PAGE_READWRITE],
        ],
        [
            [PAGE_EXECUTE, PAGE_EXECUTE_WRITECOPY],
            [PAGE_EXECUTE_READ, PAGE_EXECUTE_READWRITE],
        ],
    ];
    TABLE[executable as usize][readable as usize][writeable as usize]
}

/// FinalizeSections: protection по Characteristics секции (+PAGE_NOCACHE).
pub fn section_protection(characteristics: u32) -> u32 {
    let mut p = protection_flags(
        characteristics & IMAGE_SCN_MEM_EXECUTE != 0,
        characteristics & IMAGE_SCN_MEM_READ != 0,
        characteristics & IMAGE_SCN_MEM_WRITE != 0,
    );
    if characteristics & IMAGE_SCN_MEM_NOT_CACHED != 0 {
        p |= PAGE_NOCACHE;
    }
    p
}

pub fn section_is_discardable(characteristics: u32) -> bool {
    characteristics & IMAGE_SCN_MEM_DISCARDABLE != 0
}

/// Размер блока релокаций в заголовке = sizeof(IMAGE_BASE_RELOCATION) = 8.
pub const IMAGE_SIZEOF_BASE_RELOCATION: usize = 8;

/// PerformBaseRelocation по байтам образа: блоки идут пока VirtualAddress>0;
/// HIGHLOW патчит u32 += delta, ABSOLUTE пропускается, прочие типы собираются
/// в возвращаемый список (в C это MsgDev D_ERROR без остановки).
/// Возвращает список неизвестных типов релокаций.
pub fn apply_base_relocations(image: &mut [u8], reloc_off: usize, delta: u32) -> Vec<u16> {
    let mut unknown = Vec::new();
    let mut off = reloc_off;
    loop {
        if off + IMAGE_SIZEOF_BASE_RELOCATION > image.len() {
            break;
        }
        let va = rd_u32(image, off);
        if va == 0 {
            break;
        }
        let block_size = rd_u32(image, off + 4) as usize;
        if block_size < IMAGE_SIZEOF_BASE_RELOCATION {
            break;
        }
        let count = (block_size - IMAGE_SIZEOF_BASE_RELOCATION) / 2;
        let dest = va as usize;
        for i in 0..count {
            let entry_off = off + IMAGE_SIZEOF_BASE_RELOCATION + i * 2;
            if entry_off + 2 > image.len() {
                break;
            }
            let rel = rd_u16(image, entry_off);
            let ty = rel >> 12;
            let offset = (rel & 0x0FFF) as usize;
            match ty {
                IMAGE_REL_BASED_ABSOLUTE => {}
                IMAGE_REL_BASED_HIGHLOW => {
                    let at = dest + offset;
                    if at + 4 <= image.len() {
                        let old = rd_u32(image, at);
                        let new = old.wrapping_add(delta);
                        image[at..at + 4].copy_from_slice(&new.to_le_bytes());
                    }
                }
                other => unknown.push(other),
            }
        }
        off += block_size;
    }
    unknown
}

/// MEMORYMODULE из Win32-ветки C (только состояние; VirtualAlloc-загрузчик
/// в этом порте не реализован, см. [`memory_load_library`]).
#[derive(Debug, Clone, Default)]
pub struct MemoryModule {
    pub headers: usize,
    pub code_base: usize,
    pub modules: Vec<usize>,
    pub initialized: bool,
}
impl MemoryModule {
    pub fn new(code_base: usize, headers: usize) -> Self {
        MemoryModule {
            headers,
            code_base,
            modules: Vec::new(),
            initialized: false,
        }
    }
    pub fn num_modules(&self) -> usize {
        self.modules.len()
    }
    pub fn add_module(&mut self, handle: usize) {
        self.modules.push(handle);
    }
}

/// MemoryLoadLibrary: валидация заголовков REAL (ошибки те же). Дальше по C
/// идут VirtualAlloc/VirtualCopy секций, BuildImportTable, вызов DllEntry —
/// это Win32-специфичный in-memory PE-лоадер; в этом порте он недоступен на
/// любой платформе (Linux грузит библиотеки через [`DlopenLoader`]), поэтому
/// возвращается Err с пояснением вместо паники.
pub fn memory_load_library(name: &str, data: &[u8]) -> Result<MemoryModule, String> {
    let _info = validate_pe_image(data, name)?;
    Err(format!(
        "MemoryLoadLibrary: in-memory PE loader not available in this build ({name}); use DlopenLoader on Linux/Unix"
    ))
}

// ---------------------------------------------------------------------------
// Трейты бэкенда и поиска библиотеки
// ---------------------------------------------------------------------------

/// Локальный аналог dlopen/dlsym/dlclose (+ wine/custom-ветки DLL_LOADER).
/// Все вызовы в C идут с RTLD_NOW, поэтому флаг в треит не вынесен.
/// Хэндл 0/None = NULL.
pub trait LibLoader {
    fn open(&mut self, path: &str) -> Option<usize>;
    fn sym(&mut self, handle: usize, name: &str) -> Option<usize>;
    fn close(&mut self, handle: usize);
    /// dlerror(); C местами пушит даже NULL — здесь пустая строка допустима.
    fn error(&mut self) -> String {
        String::new()
    }
    /// GetLastError-аналог для Win32-формата "LoadLibrary failed for %s:%d".
    fn last_error_code(&mut self) -> u32 {
        0
    }
    /// Android: dlsym_weak; по умолчанию обычный sym.
    fn sym_weak(&mut self, handle: usize, name: &str) -> Option<usize> {
        self.sym(handle, name)
    }
    /// dladdr: имя символа по адресу функции (Com_NameForFunction, Unix).
    fn addr_of(&mut self, _handle: usize, _addr: usize) -> Option<String> {
        None
    }
    /// Loader_GetDllHandle(handle) != NULL — хэндл принадлежит wine-лоадеру.
    fn is_custom_handle(&self, _handle: usize) -> bool {
        false
    }
    /// MemoryLoadLibrary / Loader_LoadLibrary. По умолчанию custom-лоадера
    /// нет (None) — вызывающие ветки C сами превращают это в ошибку/NULL.
    fn open_custom_memory(&mut self, _path: &str) -> Option<usize> {
        None
    }
    /// MemoryGetProcAddress / Loader_GetProcAddress. По умолчанию — None.
    fn custom_sym(&mut self, _handle: usize, _name: &str) -> Option<usize> {
        None
    }
    /// MemoryFreeLibrary / Loader_FreeLibrary. По умолчанию — no-op.
    fn custom_close(&mut self, _handle: usize) {}

    /// Loader_GetFuncName_int; None — откат к дальнейшим веткам C.
    fn custom_name_for_function(&mut self, _handle: usize, _addr: usize) -> Option<String> {
        None
    }
}

/// Реальный dlopen-бэкенд. REALIZATION: на Unix — настоящие libc
/// `dlopen(path, RTLD_NOW)`/`dlsym`/`dlclose`/`dlerror`/`dladdr` (см.
/// `native_dl` ниже; ноль внешних крейтов, объявления FFI свои). Вне Unix —
/// null-handle/no-op. Custom-веток (Win32 MemoryModule / wine DLL_LOADER) у
/// него нет: дефолтные `open_custom_memory`/`custom_sym`/`custom_close`
/// трейта (None/no-op) и не переопределяются.
#[derive(Debug, Default)]
pub struct DlopenLoader;

/// Реальные `dl*` из libc (glibc >= 2.34 держит их в самом libc;
/// `#[link(name = "dl")]` на Linux всё равно резолвится — линкер берёт
/// символы оттуда же). Паттерн — как `native_dl` в W3-B081.
#[cfg(unix)]
mod native_dl {
    use std::ffi::{c_char, c_int, c_void, CStr, CString};

    /// `Dl_info` из <dlfcn.h> для `dladdr`.
    #[repr(C)]
    #[allow(dead_code)]
    struct DlInfo {
        dli_fname: *const c_char,
        dli_fbase: *mut c_void,
        dli_sname: *const c_char,
        dli_saddr: *mut c_void,
    }

    // Вложенный модуль: иначе extern `dlopen` и обёртка `dlopen` ниже
    // делили бы одно пространство имён.
    mod ffi {
        use std::ffi::{c_char, c_int, c_void};

        #[cfg_attr(target_os = "linux", link(name = "dl"))]
        extern "C" {
            pub fn dlopen(filename: *const c_char, flag: c_int) -> *mut c_void;
            pub fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
            pub fn dlclose(handle: *mut c_void) -> c_int;
            pub fn dlerror() -> *mut c_char;
            pub fn dladdr(addr: *const c_void, info: *mut super::DlInfo) -> c_int;
        }
    }

    /// `dlopen(path, RTLD_NOW)`; хэндл как `usize` (0 = NULL). Путь с
    /// внутренним NUL в `CString` не влазит -> 0 (как NULL в C недостижимо).
    pub fn dlopen(path: &str) -> usize {
        let cpath = match CString::new(path) {
            Ok(p) => p,
            Err(_) => return 0,
        };
        let handle = unsafe { ffi::dlopen(cpath.as_ptr(), super::RTLD_NOW as c_int) };
        handle as usize
    }

    /// `dlsym(handle, symbol)`; адрес как `usize` (0 = NULL/нет символа).
    /// Перед вызовом сбрасываем pending-ошибку через `dlerror()`, чтобы
    /// последующий [`dlerror`] не принял стейл от прошлого необязательного
    /// лукапа за ошибку этого.
    pub fn dlsym(handle: usize, symbol: &str) -> usize {
        if handle == 0 {
            return 0;
        }
        let csym = match CString::new(symbol) {
            Ok(s) => s,
            Err(_) => return 0,
        };
        unsafe {
            let _ = ffi::dlerror(); // clear pending error
            ffi::dlsym(handle as *mut c_void, csym.as_ptr()) as usize
        }
    }

    /// `dlclose(handle)`; 0-хэндл игнорируется, код возврата не проверяем.
    pub fn dlclose(handle: usize) {
        if handle != 0 {
            unsafe {
                let _ = ffi::dlclose(handle as *mut c_void);
            }
        }
    }

    /// Текст последней ошибки загрузчика (`dlerror()`); копия до следующего
    /// `dl*`-вызова. Нет ошибки (NULL) -> пустая строка.
    pub fn dlerror() -> String {
        let ptr = unsafe { ffi::dlerror() };
        if ptr.is_null() {
            String::new()
        } else {
            unsafe { CStr::from_ptr(ptr) }.to_string_lossy().into_owned()
        }
    }

    /// Имя символа по адресу (`dladdr`, ветка Com_NameForFunction в C);
    /// адрес вне любой библиотеки или без имени -> None.
    pub fn dladdr_name(addr: usize) -> Option<String> {
        if addr == 0 {
            return None;
        }
        let mut info = DlInfo {
            dli_fname: std::ptr::null(),
            dli_fbase: std::ptr::null_mut(),
            dli_sname: std::ptr::null(),
            dli_saddr: std::ptr::null_mut(),
        };
        let rc = unsafe { ffi::dladdr(addr as *const c_void, &mut info) };
        if rc == 0 || info.dli_sname.is_null() {
            None
        } else {
            Some(
                unsafe { CStr::from_ptr(info.dli_sname) }
                    .to_string_lossy()
                    .into_owned(),
            )
        }
    }
}

#[cfg(unix)]
impl LibLoader for DlopenLoader {
    fn open(&mut self, path: &str) -> Option<usize> {
        match native_dl::dlopen(path) {
            0 => None,
            h => Some(h),
        }
    }
    fn sym(&mut self, handle: usize, name: &str) -> Option<usize> {
        match native_dl::dlsym(handle, name) {
            0 => None,
            a => Some(a),
        }
    }
    fn close(&mut self, handle: usize) {
        native_dl::dlclose(handle);
    }
    fn error(&mut self) -> String {
        native_dl::dlerror()
    }
    fn addr_of(&mut self, _handle: usize, addr: usize) -> Option<String> {
        native_dl::dladdr_name(addr)
    }
}

#[cfg(not(unix))]
impl LibLoader for DlopenLoader {
    fn open(&mut self, _path: &str) -> Option<usize> {
        None
    }
    fn sym(&mut self, _handle: usize, _name: &str) -> Option<usize> {
        None
    }
    fn close(&mut self, _handle: usize) {}
    fn error(&mut self) -> String {
        String::new()
    }
    fn addr_of(&mut self, _handle: usize, _addr: usize) -> Option<String> {
        None
    }
}

/// Бэкенд NO_LIBDL из library.c: всё возвращает NULL, dlerror — та же строка.
#[derive(Debug, Default)]
pub struct NoLibDlLoader;

impl LibLoader for NoLibDlLoader {
    fn open(&mut self, _path: &str) -> Option<usize> {
        None
    }
    fn sym(&mut self, _handle: usize, _name: &str) -> Option<usize> {
        None
    }
    fn sym_weak(&mut self, _handle: usize, _name: &str) -> Option<usize> {
        None
    }
    fn close(&mut self, _handle: usize) {}
    fn error(&mut self) -> String {
        "Loading ELF libraries not supported in this build!\n".to_string()
    }
    fn addr_of(&mut self, _handle: usize, _addr: usize) -> Option<String> {
        None
    }
}

/// FS_FindLibrary со стороны filesystem-крайта.
pub trait LibraryFinder {
    fn find_library(&mut self, dllname: &str, directpath: bool) -> Option<DllUser>;
    /// Байты файла для LibraryLoadSymbols (FS_Open+FS_Read в C).
    fn read_file(&mut self, _short_path: &str) -> Option<Vec<u8>> {
        None
    }
}

/// Результат поиска файла (как FS_FindFile): index<0 — диск, >=0 — пак/wad.
#[derive(Debug, Clone)]
pub struct FoundLibrary {
    pub search_root: String,
    pub dllpath: String,
    pub index: i32,
    pub encrypted: bool,
}

/// FS_FindLibrary дословно (часть после поиска): dllName[32], shortPath,
/// custom_loader = (index>=0 || encrypted), fullPath = root+dllpath либо dllpath.
pub fn make_dll_user(found: &FoundLibrary, dllname_original: &str) -> DllUser {
    let mut user = DllUser::new(
        dllname_original,
        String::new(),
        found.dllpath.clone(),
        false,
        found.encrypted,
    );
    if found.index < 0 && !found.encrypted {
        user.full_path = format!("{}{}", found.search_root, found.dllpath);
        user.custom_loader = false;
    } else {
        user.full_path = found.dllpath.clone();
        user.custom_loader = true;
    }
    user
}

/// Простой дисковый finder: корни + список файлов в паках.
/// Порядок поиска упрощён относительно FS_FindFile (сначала диск, потом пак);
/// интегратор с настоящим filesystem заменит этот finder.
#[derive(Debug, Clone)]
pub struct DiskLibraryFinder {
    pub roots: Vec<String>,
    pub pack_files: Vec<String>,
    pub os_lib_ext: String,
}

impl DiskLibraryFinder {
    pub fn new(roots: Vec<String>) -> Self {
        DiskLibraryFinder {
            roots,
            pack_files: Vec::new(),
            os_lib_ext: "so".to_string(),
        }
    }
    pub fn with_ext(roots: Vec<String>, ext: &str) -> Self {
        DiskLibraryFinder {
            roots,
            pack_files: Vec::new(),
            os_lib_ext: ext.to_string(),
        }
    }

    fn find_on_disk(&self, rel: &str) -> Option<FoundLibrary> {
        for root in &self.roots {
            let candidate = format!("{root}{rel}");
            if std::path::Path::new(&candidate).exists() {
                let encrypted = std::fs::read(&candidate)
                    .map(|b| check_for_crypt_bytes(&b, rel))
                    .unwrap_or(false);
                return Some(FoundLibrary {
                    search_root: root.clone(),
                    dllpath: rel.to_string(),
                    index: -1,
                    encrypted,
                });
            }
        }
        None
    }

    fn find_in_packs(&self, rel: &str) -> Option<FoundLibrary> {
        if self.pack_files.iter().any(|p| p == rel) {
            Some(FoundLibrary {
                search_root: String::new(),
                dllpath: rel.to_string(),
                index: 0,
                encrypted: false,
            })
        } else {
            None
        }
    }
}

impl LibraryFinder for DiskLibraryFinder {
    fn find_library(&mut self, dllname: &str, directpath: bool) -> Option<DllUser> {
        let normalized = normalize_dll_path(dllname, &self.os_lib_ext)?;
        let found = self
            .find_on_disk(&normalized)
            .or_else(|| self.find_in_packs(&normalized));
        let found = match found {
            Some(f) => Some(f),
            None => {
                if directpath {
                    return None; // direct paths fails here (C)
                }
                // Вторая попытка C: исходное имя как есть (без lower/ext).
                self.find_on_disk(dllname).or_else(|| self.find_in_packs(dllname))
            }
        }?;
        // shortPath при второй попытке в C остаётся dllpath-переменной,
        // т.е. оригинальным именем; make_dll_user использует found.dllpath.
        Some(make_dll_user(&found, dllname))
    }

    fn read_file(&mut self, short_path: &str) -> Option<Vec<u8>> {
        for root in &self.roots {
            if let Ok(bytes) = std::fs::read(format!("{root}{short_path}")) {
                return Some(bytes);
            }
        }
        None
    }
}

/// Finder из замыканий (для тестов и кастомных интеграций).
pub struct ClosureFinder {
    pub find: Box<dyn FnMut(&str, bool) -> Option<DllUser>>,
    pub file: Box<dyn FnMut(&str) -> Option<Vec<u8>>>,
}
impl ClosureFinder {
    pub fn new<F>(f: F) -> Self
    where
        F: FnMut(&str, bool) -> Option<DllUser> + 'static,
    {
        ClosureFinder {
            find: Box::new(f),
            file: Box::new(|_| None),
        }
    }
    pub fn with_file<F, G>(f: F, g: G) -> Self
    where
        F: FnMut(&str, bool) -> Option<DllUser> + 'static,
        G: FnMut(&str) -> Option<Vec<u8>> + 'static,
    {
        ClosureFinder {
            find: Box::new(f),
            file: Box::new(g),
        }
    }
}
impl LibraryFinder for ClosureFinder {
    fn find_library(&mut self, dllname: &str, directpath: bool) -> Option<DllUser> {
        (self.find)(dllname, directpath)
    }
    fn read_file(&mut self, short_path: &str) -> Option<Vec<u8>> {
        (self.file)(short_path)
    }
}

// ---------------------------------------------------------------------------
// Кэш загруженных библиотек (refcount — как dlopen/LoadLibrary в ОС)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoaderKind {
    /// Unix-ветка Com_LoadLibrary: возвращает сырой dlopen-хэндл.
    Unix,
    /// Win64-ветка: возвращает LoadLibraryA-хэндл.
    Win64,
    /// Win32 non-64: возвращает dll_user_t* (cache id), GetProcAddress идёт
    /// через dll_user_t->hInstance.
    Win32Custom,
}

#[derive(Debug, Clone)]
pub struct LoadConfig {
    pub kind: LoaderKind,
    pub platform: PlatformKind,
    pub is_64bit: bool,
    pub android_hardfp: bool,
    /// XASH3D_GAMELIBDIR / XASH3D_ENGLIBDIR (Android-ветка читает из env в C).
    pub gamelibdir: Option<String>,
    pub englibdir: Option<String>,
    /// Sailfish LIBPATH (C: "/usr/lib/xash3d/").
    pub sailfish_libpath: String,
    /// Haiku XASH3D_MIRRORDIR.
    pub mirrordir: Option<String>,
    pub gamefolder: String,
    /// Emscripten LIBRARY_PREFIX / LIBRARY_SUFFIX.
    pub emscripten_prefix: Option<String>,
    pub emscripten_suffix: Option<String>,
    pub emscripten_lib_fs: bool,
    /// iOS SDL_GetBasePath().
    pub ios_base_path: String,
    /// iOS g_szLibrarySuffix; None => gamefolder.
    pub ios_library_suffix: Option<String>,
    pub ios_frameworks: bool,
    pub ios_sideload: bool,
    /// host.enabledll (wine DLL_LOADER включён).
    pub dll_loader_enabled: bool,
    /// host.state == HOST_CRASHED (Win32 Com_FreeLibrary держит модули).
    pub host_crashed: bool,
    /// XASH_ALLOW_SAVERESTORE_OFFSETS.
    pub allow_savestore_offsets: bool,
    /// svgame.dllFuncs.pfnGameInit как адрес базы для ofs:.
    pub game_init_addr: usize,
}

impl Default for LoadConfig {
    fn default() -> Self {
        LoadConfig {
            kind: LoaderKind::Unix,
            platform: PlatformKind::from_cfg(),
            is_64bit: cfg!(target_pointer_width = "64"),
            android_hardfp: false,
            gamelibdir: None,
            englibdir: None,
            sailfish_libpath: "/usr/lib/xash3d/".to_string(),
            mirrordir: None,
            gamefolder: String::new(),
            emscripten_prefix: None,
            emscripten_suffix: None,
            emscripten_lib_fs: true,
            ios_base_path: String::new(),
            ios_library_suffix: None,
            ios_frameworks: false,
            ios_sideload: false,
            dll_loader_enabled: false,
            host_crashed: false,
            allow_savestore_offsets: false,
            game_init_addr: 0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct CacheEntry {
    pub id: usize,
    pub user: DllUser,
    pub backend_handle: usize,
    pub used_custom_loader: bool,
    pub refcount: usize,
}

pub struct LibraryCache<L: LibLoader, F: LibraryFinder> {
    pub loader: L,
    pub finder: F,
    pub config: LoadConfig,
    pub entries: Vec<CacheEntry>,
    /// Журнал MsgDev-строк C (FunctionFromName, Sys_FreeLibrary, ...).
    pub messages: Vec<String>,
    next_id: usize,
}

impl<L: LibLoader, F: LibraryFinder> LibraryCache<L, F> {
    pub fn new(loader: L, finder: F, config: LoadConfig) -> Self {
        LibraryCache {
            loader,
            finder,
            config,
            entries: Vec::new(),
            messages: Vec::new(),
            next_id: 1,
        }
    }

    pub fn loaded_count(&self) -> usize {
        self.entries.len()
    }

    pub fn last_error(&self) -> String {
        com_get_library_error()
    }

    fn push_error(&mut self, error: &str) {
        com_push_library_error(error);
    }

    fn value_of(&self, entry: &CacheEntry) -> usize {
        match self.config.kind {
            LoaderKind::Win32Custom => entry.id,
            _ => entry.backend_handle,
        }
    }

    fn find_by_full_path(&self, full_path: &str) -> Option<usize> {
        if full_path.is_empty() {
            return None;
        }
        self.entries.iter().position(|e| e.user.full_path == full_path)
    }

    fn resolve(&self, value: usize) -> Option<usize> {
        match self.config.kind {
            LoaderKind::Win32Custom => self.entries.iter().position(|e| e.id == value),
            _ => self
                .entries
                .iter()
                .position(|e| e.backend_handle == value),
        }
    }

    pub fn refcount_of(&self, value: usize) -> Option<usize> {
        self.resolve(value).map(|i| self.entries[i].refcount)
    }

    pub fn is_loaded(&self, value: usize) -> bool {
        self.resolve(value).is_some()
    }

    fn insert_entry(&mut self, user: DllUser, backend: usize, used_custom: bool) -> usize {
        let id = self.next_id;
        self.next_id += 1;
        let entry = CacheEntry {
            id,
            user,
            backend_handle: backend,
            used_custom_loader: used_custom,
            refcount: 1,
        };
        let value = self.value_of(&entry);
        self.entries.push(entry);
        value
    }

    /// Попытка открыть путь с кэш-хитом по full_path (для платформенных веток).
    fn try_open_path(&mut self, path: &str, dllname: &str, custom: bool) -> Option<usize> {
        if let Some(idx) = self.find_by_full_path(path) {
            self.entries[idx].refcount += 1;
            let e = &self.entries[idx];
            return Some(self.value_of(e));
        }
        let backend = if custom {
            self.loader.open_custom_memory(path)
        } else {
            self.loader.open(path)
        }
        .filter(|h| *h != 0)?;
        let mut user = DllUser::new(dllname, path.to_string(), path.to_string(), custom, false);
        user.h_instance = backend;
        Some(self.insert_entry(user, backend, custom))
    }

    fn close_backend(&mut self, backend: usize, used_custom: bool) {
        if used_custom {
            self.loader.custom_close(backend);
        } else if self.config.dll_loader_enabled && self.loader.is_custom_handle(backend) {
            self.loader.custom_close(backend);
        } else {
            self.loader.close(backend);
        }
    }

    // --- платформенные попытки (Unix-ветка) ---

    /// Пути попыток, после которых C падает в общий FS_FindLibrary-флоу.
    fn fallthrough_attempts(&self, dllname: &str) -> Vec<String> {
        let ext = os_lib_ext(self.config.platform);
        match self.config.platform {
            PlatformKind::Android => {
                let mut dirs: Vec<&str> = Vec::new();
                if let Some(d) = &self.config.gamelibdir {
                    dirs.push(d.as_str());
                }
                if let Some(d) = &self.config.englibdir {
                    dirs.push(d.as_str());
                }
                let postfix = platform_postfix(PlatformKind::Android, self.config.android_hardfp);
                let mut v = android_lib_paths(dllname, &dirs, postfix, ext);
                v.push(dllname.to_string()); // HACKHACK: dlopen(dllname) в конце ветки
                v
            }
            PlatformKind::Sailfish => sailfish_lib_paths(
                dllname,
                &self.config.gamefolder,
                &self.config.sailfish_libpath,
                ext,
            ),
            PlatformKind::Haiku => match &self.config.mirrordir {
                Some(mirror) => {
                    let gf = if self.config.gamefolder.is_empty() {
                        None
                    } else {
                        Some(self.config.gamefolder.as_str())
                    };
                    vec![haiku_mirror_path(dllname, mirror, gf)]
                }
                None => Vec::new(),
            },
            _ => Vec::new(),
        }
    }

    fn load_ios(&mut self, dllname: &str) -> Option<usize> {
        let suffixed = ios_postfix_name(
            dllname,
            self.config.ios_library_suffix.as_deref(),
            &self.config.gamefolder,
        );
        let mut attempts = ios_internal_attempts(
            &suffixed,
            &self.config.ios_base_path,
            self.config.ios_frameworks,
            self.config.ios_sideload,
        );
        attempts.extend(ios_internal_attempts(
            dllname,
            &self.config.ios_base_path,
            self.config.ios_frameworks,
            self.config.ios_sideload,
        ));
        for path in &attempts {
            if let Some(v) = self.try_open_cached(path, dllname) {
                return Some(v);
            }
            let e = self.loader.error();
            self.push_error(&e);
        }
        None
    }

    fn try_open_cached(&mut self, path: &str, dllname: &str) -> Option<usize> {
        self.try_open_path(path, dllname, false)
    }

    fn load_emscripten(&mut self, dllname: &str) -> Option<usize> {
        if self.config.emscripten_lib_fs {
            let path = emscripten_path(
                self.config.emscripten_prefix.as_deref().unwrap_or(""),
                dllname,
                self.config.emscripten_suffix.as_deref().unwrap_or(""),
            );
            match self.try_open_path(&path, dllname, false) {
                Some(v) => Some(v),
                None => {
                    self.push_error(&format!("Loading {path}:\n"));
                    let e = self.loader.error();
                    self.push_error(&e);
                    None
                }
            }
        } else {
            // Preloaded library вне FS (DLFCN.loadedLibNames в C).
            self.try_open_path(dllname, dllname, false)
        }
    }

    // --- главные entry points ---

    /// Com_LoadLibrary(dllname, build_ordinals_table)
    pub fn load_library(&mut self, dllname: &str, build_ordinals_table: bool) -> Option<usize> {
        self.load_library_ext(dllname, build_ordinals_table, false)
    }

    /// Com_LoadLibraryExt
    pub fn load_library_ext(
        &mut self,
        dllname: &str,
        build_ordinals_table: bool,
        directpath: bool,
    ) -> Option<usize> {
        match self.config.kind {
            LoaderKind::Win32Custom => {
                self.load_win32_ext(dllname, build_ordinals_table, directpath)
            }
            LoaderKind::Win64 => self.load_win64(dllname),
            LoaderKind::Unix => self.load_unix(dllname),
        }
    }

    fn load_unix(&mut self, dllname: &str) -> Option<usize> {
        // iOS / Emscripten: ветки возвращают сразу, без FS_FindLibrary.
        match self.config.platform {
            PlatformKind::Ios => return self.load_ios(dllname),
            PlatformKind::Emscripten => return self.load_emscripten(dllname),
            _ => {}
        }
        // Android/Sailfish/Haiku: попытки, при неудаче — fallthrough ниже.
        let attempts = self.fallthrough_attempts(dllname);
        for path in &attempts {
            if let Some(v) = self.try_open_path(path, dllname, false) {
                return Some(v);
            }
            let e = self.loader.error();
            self.push_error(&e);
        }

        let mut h = match self.finder.find_library(dllname, false) {
            Some(u) => u,
            None => {
                // HACKHACK: direct load через линкер (LD_LIBRARY_PATH и т.п.)
                if self.config.dll_loader_enabled {
                    if let Some(v) = self.try_open_path(dllname, dllname, true) {
                        return Some(v);
                    }
                }
                if let Some(v) = self.try_open_path(dllname, dllname, false) {
                    return Some(v);
                }
                self.push_error(&format!("Failed to find library {dllname}"));
                let e = self.loader.error();
                self.push_error(&e);
                return None;
            }
        };

        if h.custom_loader {
            self.push_error(&format!(
                "Custom library loader is not available. Extract library {} and fix gameinfo.txt!",
                h.full_path
            ));
            return None;
        }

        if let Some(idx) = self.find_by_full_path(&h.full_path.clone()) {
            self.entries[idx].refcount += 1;
            let e = &self.entries[idx];
            return Some(self.value_of(e));
        }

        let dll_ext = file_extension(&h.short_path).eq_ignore_ascii_case("dll");
        let backend_used_custom = self.config.dll_loader_enabled && dll_ext;
        let backend = if backend_used_custom {
            if h.encrypted {
                self.push_error(&format!(
                    "Library {} is encrypted. Cannot load",
                    h.short_path
                ));
                return None;
            }
            match self.loader.open_custom_memory(&h.full_path).filter(|x| *x != 0) {
                Some(b) => b,
                None => {
                    self.push_error(&format!(
                        "Failed to load DLL with DLL loader: {}",
                        h.short_path
                    ));
                    return None;
                }
            }
        } else {
            match self.loader.open(&h.full_path).filter(|x| *x != 0) {
                Some(b) => b,
                None => {
                    let e = self.loader.error();
                    self.push_error(&e);
                    return None;
                }
            }
        };
        h.h_instance = backend;
        // build_ordinals_table в Unix-ветке C игнорируется.
        Some(self.insert_entry(h, backend, backend_used_custom))
    }

    fn load_win64(&mut self, dllname: &str) -> Option<usize> {
        let mut h = self.finder.find_library(dllname, false)?;
        if let Some(idx) = self.find_by_full_path(&h.full_path.clone()) {
            self.entries[idx].refcount += 1;
            let e = &self.entries[idx];
            return Some(self.value_of(e));
        }
        // C Win64: strcpy(fullPath), Mem_Free(hInst), LoadLibraryA(fullPath);
        // ошибок в lasterror эта ветка не пишет.
        let backend = self.loader.open(&h.full_path).filter(|x| *x != 0)?;
        h.h_instance = backend;
        Some(self.insert_entry(h, backend, false))
    }

    fn load_win32_ext(
        &mut self,
        dllname: &str,
        build_ordinals_table: bool,
        directpath: bool,
    ) -> Option<usize> {
        let mut h = match self.finder.find_library(dllname, directpath) {
            Some(u) => u,
            None => {
                self.push_error(&format!("LoadLibraryExt: could not find {dllname}!"));
                return None;
            }
        };

        if let Some(idx) = self.find_by_full_path(&h.full_path.clone()) {
            self.entries[idx].refcount += 1;
            let e = &self.entries[idx];
            return Some(self.value_of(e));
        }

        let used_custom = h.custom_loader;
        let backend = if used_custom {
            if h.encrypted {
                self.push_error(&format!("couldn't load encrypted library {dllname}"));
                self.messages.push(format!(
                    "Sys_LoadLibrary: couldn't load encrypted library {dllname}\n"
                ));
                return None;
            }
            self.loader.open_custom_memory(&h.full_path)
        } else {
            // C: SetErrorMode(SEM_FAILCRITICALERRORS) вокруг LoadLibrary — у бэкенда.
            self.loader.open(&h.full_path)
        };

        let backend = match backend.filter(|x| *x != 0) {
            Some(b) => b,
            None => {
                let code = self.loader.last_error_code();
                self.push_error(&format!("LoadLibrary failed for {dllname}:{code}"));
                return None;
            }
        };
        h.h_instance = backend;

        if build_ordinals_table {
            if let Err(e) = self.load_symbols_for_user(&mut h) {
                self.push_error(&e);
                self.push_error(&format!("Failed to build ordinals table for {dllname}"));
                self.close_backend(backend, used_custom);
                return None;
            }
        }

        self.messages
            .push(format!("Sys_LoadLibrary: Loading {dllname} - ok\n"));
        Some(self.insert_entry(h, backend, used_custom))
    }

    fn load_symbols_for_user(&mut self, user: &mut DllUser) -> Result<(), String> {
        let bytes = self
            .finder
            .read_file(&user.short_path)
            .ok_or_else(|| format!("couldn't load {}", user.short_path))?;
        let mut exports = library_load_symbols_bytes(&bytes, &user.short_path)?;
        let give = if user.custom_loader {
            self.loader.custom_sym(user.h_instance, "GiveFnptrsToDll")
        } else {
            self.loader.sym(user.h_instance, "GiveFnptrsToDll")
        };
        exports.func_base = compute_func_base(
            &exports.names,
            &exports.ordinals,
            &exports.funcs,
            give.unwrap_or(0),
        );
        user.apply_exports(exports);
        Ok(())
    }

    // --- Com_GetProcAddress / Com_FunctionFromName / Com_NameForFunction ---

    /// Com_GetProcAddress. Для Win32Custom значение — cache id из load_*.
    pub fn get_proc_address(&mut self, value: usize, name: &str) -> usize {
        if value == 0 {
            return 0;
        }
        let idx = match self.resolve(value) {
            Some(i) => i,
            None => {
                if self.config.kind == LoaderKind::Win32Custom {
                    return 0;
                }
                // Сырой хэндл мимо кэша (Unix-совместимость).
                if self.config.dll_loader_enabled && self.loader.is_custom_handle(value) {
                    return self.loader.custom_sym(value, name).unwrap_or(0);
                }
                return self.loader.sym(value, name).unwrap_or(0);
            }
        };
        let entry = &self.entries[idx];
        let backend = entry.backend_handle;
        let custom_loader = entry.user.custom_loader;
        let used_custom = entry.used_custom_loader;
        if used_custom || (custom_loader && self.config.kind == LoaderKind::Win32Custom) {
            return self.loader.custom_sym(backend, name).unwrap_or(0);
        }
        if self.config.dll_loader_enabled && self.loader.is_custom_handle(backend) {
            return self.loader.custom_sym(backend, name).unwrap_or(0);
        }
        self.loader.sym(backend, name).unwrap_or(0)
    }

    /// Com_FunctionFromName.
    pub fn function_from_name(&mut self, value: usize, p_name: &str) -> usize {
        if value == 0 {
            return 0;
        }
        let idx = match self.resolve(value) {
            Some(i) => i,
            None => {
                if self.config.kind == LoaderKind::Win32Custom {
                    return 0;
                }
                return self.loader.sym(value, p_name).unwrap_or(0);
            }
        };
        if self.config.kind == LoaderKind::Win32Custom {
            // Только ординальная таблица; нет таблицы — 0 (как в C).
            let user = &self.entries[idx].user;
            return function_from_name_ordinals(user, p_name);
        }
        let entry = &self.entries[idx];
        let backend = entry.backend_handle;
        let used_custom = entry.used_custom_loader;
        let mut function = if used_custom
            || (self.config.dll_loader_enabled && self.loader.is_custom_handle(backend))
        {
            self.loader.custom_sym(backend, p_name)
        } else {
            self.loader.sym(backend, p_name)
        };
        if function.is_none() && self.config.platform == PlatformKind::Android {
            function = self.loader.sym_weak(backend, p_name);
        }
        match function {
            Some(f) => f,
            None => {
                let e = self.loader.error();
                self.messages.push(format!(
                    "FunctionFromName: Can't get symbol {p_name}: {e}\n"
                ));
                0
            }
        }
    }

    /// Com_FunctionFromName_SR: "ofs:N" от pfnGameInit при разрешённых офсетах.
    pub fn function_from_name_sr(&mut self, value: usize, p_name: &str) -> usize {
        if self.config.allow_savestore_offsets {
            if let Some(off) = parse_ofs_offset(p_name) {
                return self
                    .config
                    .game_init_addr
                    .wrapping_add(off as usize);
            }
        }
        self.function_from_name(value, p_name)
    }

    /// Com_NameForFunction.
    pub fn name_for_function(&mut self, value: usize, function: usize) -> Option<String> {
        if value == 0 || function == 0 {
            return None;
        }
        let idx = self.resolve(value);
        if self.config.kind == LoaderKind::Win32Custom {
            let idx = idx?;
            return name_for_function_ordinals(&self.entries[idx].user, function);
        }
        let backend = match idx {
            Some(i) => self.entries[i].backend_handle,
            None => value,
        };
        if self.config.dll_loader_enabled && self.loader.is_custom_handle(backend) {
            if let Some(n) = self.loader.custom_name_for_function(backend, function) {
                return Some(n);
            }
        }
        if let Some(n) = self.loader.addr_of(backend, function) {
            return Some(n);
        }
        if self.config.allow_savestore_offsets {
            return Some(com_offset_name_for_function(
                function,
                self.config.game_init_addr,
            ));
        }
        None
    }

    /// Com_FreeLibrary: refcount--, при нуле — close бэкенда и удаление.
    /// Win32Custom + HOST_CRASHED: модуль держат для отладки (C).
    pub fn free_library(&mut self, value: usize) {
        if value == 0 {
            return;
        }
        let idx = match self.resolve(value) {
            Some(i) => i,
            None => {
                if self.config.kind != LoaderKind::Win32Custom {
                    self.close_backend(value, false);
                }
                return;
            }
        };
        if self.config.kind == LoaderKind::Win32Custom {
            let dll_name = self.entries[idx].user.dll_name.clone();
            if self.config.host_crashed {
                self.messages
                    .push(format!("Sys_FreeLibrary: hold {dll_name} for debugging\n"));
                return;
            }
            self.messages
                .push(format!("Sys_FreeLibrary: Unloading {dll_name}\n"));
        }
        self.entries[idx].refcount = self.entries[idx].refcount.saturating_sub(1);
        if self.entries[idx].refcount > 0 {
            return;
        }
        let entry = self.entries.remove(idx);
        self.close_backend(entry.backend_handle, entry.used_custom_loader);
    }
}

// ---------------------------------------------------------------------------
// Вспомогательные моки для тестов/интеграции (не часть C, только надстройка)
// ---------------------------------------------------------------------------

#[cfg(test)]
pub mod test_mocks {
    use super::*;
    use std::collections::HashMap;

    #[derive(Default)]
    pub struct MockLoader {
        pub next: usize,
        pub opens: Vec<String>,
        pub closes: Vec<usize>,
        pub custom_opens: Vec<String>,
        pub custom_closes: Vec<usize>,
        pub fail_paths: HashSet<String>,
        pub custom_handles: HashSet<usize>,
        pub known: HashMap<String, usize>,
        pub custom_known: HashMap<String, usize>,
        pub err: String,
        pub last_code: u32,
    }

    impl MockLoader {
        pub fn new() -> Self {
            MockLoader {
                err: "mock dlerror".to_string(),
                ..Default::default()
            }
        }
        fn alloc(&mut self, step: usize) -> usize {
            self.next += step;
            self.next
        }
    }

    impl LibLoader for MockLoader {
        fn open(&mut self, path: &str) -> Option<usize> {
            self.opens.push(path.to_string());
            if self.fail_paths.contains(path) {
                return None;
            }
            Some(self.alloc(0x1000))
        }
        fn sym(&mut self, _handle: usize, name: &str) -> Option<usize> {
            Some(
                *self
                    .known
                    .get(name)
                    .unwrap_or(&0x9000usize.wrapping_add(name.len())),
            )
        }
        fn close(&mut self, handle: usize) {
            self.closes.push(handle);
        }
        fn error(&mut self) -> String {
            self.err.clone()
        }
        fn last_error_code(&mut self) -> u32 {
            self.last_code
        }
        fn addr_of(&mut self, _handle: usize, addr: usize) -> Option<String> {
            self.known
                .iter()
                .find(|(_, a)| **a == addr)
                .map(|(n, _)| n.clone())
        }
        fn is_custom_handle(&self, handle: usize) -> bool {
            self.custom_handles.contains(&handle)
        }
        fn open_custom_memory(&mut self, path: &str) -> Option<usize> {
            self.custom_opens.push(path.to_string());
            if self.fail_paths.contains(path) {
                return None;
            }
            let h = self.alloc(0x8000);
            self.custom_handles.insert(h);
            Some(h)
        }
        fn custom_sym(&mut self, _handle: usize, name: &str) -> Option<usize> {
            Some(
                *self
                    .custom_known
                    .get(name)
                    .unwrap_or(&0xA000usize.wrapping_add(name.len())),
            )
        }
        fn custom_close(&mut self, handle: usize) {
            self.custom_closes.push(handle);
        }
    }

    pub fn found_user(dllname: &str, root: &str, dllpath: &str, index: i32, encrypted: bool) -> DllUser {
        make_dll_user(
            &FoundLibrary {
                search_root: root.to_string(),
                dllpath: dllpath.to_string(),
                index,
                encrypted,
            },
            dllname,
        )
    }
}

// ---------------------------------------------------------------------------
// Тесты
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::test_mocks::*;
    use super::*;

    fn put_u16(d: &mut [u8], off: usize, v: u16) {
        d[off..off + 2].copy_from_slice(&v.to_le_bytes());
    }
    fn put_u32(d: &mut [u8], off: usize, v: u32) {
        d[off..off + 4].copy_from_slice(&v.to_le_bytes());
    }
    fn put_i32(d: &mut [u8], off: usize, v: i32) {
        d[off..off + 4].copy_from_slice(&v.to_le_bytes());
    }
    fn put_str(d: &mut [u8], off: usize, s: &str) {
        d[off..off + s.len()].copy_from_slice(s.as_bytes());
    }

    /// Синтетический PE32: 1 секция .edata, экспорты GiveFnptrsToDll + ?FooBar@@.
    /// RVA базы секции 0x2000, raw 0x400 => delta 0x1C00.
    fn build_pe() -> Vec<u8> {
        let mut d = vec![0u8; 0x800];
        put_u16(&mut d, 0, DOS_SIGNATURE);
        put_i32(&mut d, 60, 64);
        put_u32(&mut d, 64, NT_SIGNATURE);
        put_u16(&mut d, 68, 0x14c); // Machine
        put_u16(&mut d, 70, 1); // NumberOfSections
        put_u16(&mut d, 68 + 16, OPTIONAL_HEADER_SIZE as u16);
        let opt = 68 + PE_HEADER_SIZE; // 88
        put_u16(&mut d, opt, 0x10b);
        put_u32(&mut d, opt + 96, 0x2000); // DD[0] VA
        put_u32(&mut d, opt + 100, 40); // DD[0] Size
        let sec = opt + OPTIONAL_HEADER_SIZE; // 312
        put_str(&mut d, sec, ".edata");
        put_u32(&mut d, sec + 8, 0x1000); // VirtualSize
        put_u32(&mut d, sec + 12, 0x2000); // VirtualAddress
        put_u32(&mut d, sec + 16, 0x200); // SizeOfRawData
        put_u32(&mut d, sec + 20, 0x400); // PointerToRawData
        // export directory at raw 0x400
        let exp = 0x400usize;
        put_u32(&mut d, exp + 16, 1); // Base
        put_u32(&mut d, exp + 20, 2); // NumberOfFunctions
        put_u32(&mut d, exp + 24, 2); // NumberOfNames
        put_u32(&mut d, exp + 28, 0x2040); // AddressOfFunctions -> raw 0x440
        put_u32(&mut d, exp + 32, 0x2060); // AddressOfNames -> raw 0x460
        put_u32(&mut d, exp + 36, 0x2080); // AddressOfNameOrdinals -> raw 0x480
        put_u32(&mut d, 0x440, 0x3000);
        put_u32(&mut d, 0x444, 0x3100);
        put_u32(&mut d, 0x460, 0x2090);
        put_u32(&mut d, 0x464, 0x20A0);
        put_u16(&mut d, 0x480, 0);
        put_u16(&mut d, 0x482, 1);
        put_str(&mut d, 0x490, "GiveFnptrsToDll");
        put_str(&mut d, 0x4A0, "?FooBar@@YAXXZ");
        d
    }

    #[test]
    fn struct_sizes() {
        assert_eq!(std::mem::size_of::<DosHeader>(), DOS_HEADER_SIZE);
        assert_eq!(std::mem::size_of::<PeHeader>(), PE_HEADER_SIZE);
        assert_eq!(std::mem::size_of::<SectionHeader>(), SECTION_HEADER_SIZE);
        assert_eq!(std::mem::size_of::<DataDirectory>(), DATA_DIRECTORY_SIZE);
        assert_eq!(std::mem::size_of::<OptionalHeader>(), OPTIONAL_HEADER_SIZE);
        assert_eq!(std::mem::size_of::<ExportDirectory>(), EXPORT_DIRECTORY_SIZE);
    }

    #[test]
    fn name_rules() {
        use PlatformKind::*;
        assert_eq!(menu_dll_name(LinuxGeneric, true, false), "libxashmenu64.so");
        assert_eq!(menu_dll_name(LinuxGeneric, false, false), "libxashmenu.so");
        assert_eq!(client_dll_name(MacOS, true, false), "client64.dylib");
        assert_eq!(menu_dll_name(Windows, true, false), "menu64.dll");
        assert_eq!(client_dll_name(Windows, false, false), "client.dll");
        assert_eq!(client_dll_name(Android, true, true), "libclient_hardfp.so");
        assert_eq!(menu_dll_name(Android, true, false), "libmenu.so");
        assert_eq!(menu_dll_name(Sailfish, true, false), "libmenu.so");
        assert_eq!(menu_dll_name(Haiku, true, false), "libmenu.so");
        assert_eq!(client_dll_name(Haiku, true, false), "libclient-haiku64.so");
        assert_eq!(server_dll_name(Haiku, false, false).unwrap(), "libserver-haiku.so");
        assert_eq!(server_dll_name(Windows, true, false), None);
        assert_eq!(server_dll_name(LinuxGeneric, true, false), None);
        assert_eq!(vgui_support_dll_name(Windows), "../vgui_support.dll");
        assert_eq!(vgui_support_dll_name(LinuxGeneric), "libvgui_support.so");
        assert_eq!(arch_suffix(true), "64");
        assert_eq!(arch_suffix(false), "");
    }

    #[test]
    fn normalize_and_default_ext() {
        assert_eq!(
            normalize_dll_path("..\\valve\\Dlls\\Client.dll", "so").unwrap(),
            "dlls/client.dll"
        );
        assert_eq!(
            normalize_dll_path("../VALVE/Foo", "dll").unwrap(),
            "foo.dll"
        );
        assert_eq!(normalize_dll_path("MENU", "so").unwrap(), "menu.so");
        assert_eq!(normalize_dll_path("a.b/c", "so").unwrap(), "a.b/c.so");
        assert_eq!(normalize_dll_path("dir.name/file", "so").unwrap(), "dir.name/file.so");
        assert_eq!(normalize_dll_path("", "so"), None);
        assert_eq!(fs_default_extension("x.dll", ".so"), "x.dll");
        assert_eq!(fs_default_extension("x", ".so"), "x.so");
        assert_eq!(file_extension("a/b/c.DLL"), "DLL");
        assert_eq!(file_extension("a.b/c"), "");
    }

    #[test]
    fn crypt_check() {
        let mut d = vec![0u8; 128];
        put_i32(&mut d, 64, CRYPT_KEY);
        assert!(check_for_crypt_bytes(&d, "client.dll"));
        assert!(check_for_crypt_bytes(&d, "CLIENT.DLL"));
        assert!(!check_for_crypt_bytes(&d, "libclient.so"));
        put_i32(&mut d, 64, 0xdead);
        assert!(!check_for_crypt_bytes(&d, "client.dll"));
        assert!(!check_for_crypt_bytes(&d[..40], "client.dll"));
    }

    #[test]
    fn platform_paths() {
        assert_eq!(
            android_lib_paths("client", &["/game", "/eng"], "_hardfp", "so"),
            vec![
                "/game/libclient_hardfp.so".to_string(),
                "/eng/libclient_hardfp.so".to_string()
            ]
        );
        // Sailfish: LIBPATH с хвостовым '/' + "/lib" => двойной слэш, как в C.
        assert_eq!(
            sailfish_lib_paths("menu", "valve", "/usr/lib/xash3d/", "so"),
            vec![
                "/usr/lib/xash3d//gamelibs/valve/libmenu.so".to_string(),
                "/usr/lib/xash3d//libmenu.so".to_string()
            ]
        );
        assert_eq!(
            haiku_mirror_path("client_x", "/mirror", Some("valve")),
            "/mirror/valve/client_x"
        );
        assert_eq!(
            haiku_mirror_path("libmenu.so", "/mirror", Some("valve")),
            "/mirror/libmenu.so"
        );
        assert_eq!(emscripten_path("/pre/", "client", ".so"), "/pre/client.so");
        assert_eq!(ios_postfix_name("client", Some("64"), "valve"), "client_64");
        assert_eq!(ios_postfix_name("client", None, "valve"), "client_valve");
        assert_eq!(
            ios_internal_attempts("client_64", "/base/", false, true),
            vec![
                "client_64.framework/lib".to_string(),
                "/base/client_64".to_string()
            ]
        );
        assert_eq!(
            ios_internal_attempts("client", "/base/", true, false),
            vec!["/base/client.framework/lib".to_string()]
        );
    }

    #[test]
    fn msvc_and_atoi_and_ofs() {
        assert_eq!(get_msvc_name("?GiveFnptrsToDll@@YAXXZ"), "GiveFnptrsToDll");
        assert_eq!(get_msvc_name("?Foo@@"), "Foo");
        assert_eq!(get_msvc_name("?plain"), "?plain");
        assert_eq!(get_msvc_name("plain@@x"), "plain@@x");
        assert_eq!(q_atoi(" -42abc"), -42);
        assert_eq!(q_atoi("abc"), 0);
        assert_eq!(q_atoi("+17"), 17);
        assert_eq!(parse_ofs_offset("ofs:123"), Some(123));
        assert_eq!(parse_ofs_offset("of:1"), None);
        assert_eq!(com_offset_name_for_function(0x1010, 0x1000), "ofs:16");
        assert_eq!(com_offset_name_for_function(0x0FF0, 0x1000), "ofs:-16");
    }

    #[test]
    fn error_buffer() {
        com_reset_library_error();
        com_push_library_error("first");
        com_push_library_error("second");
        assert_eq!(com_get_library_error(), "first\nsecond\n");
        let mut le = LibraryError::new();
        le.push(&"x".repeat(2000));
        assert_eq!(le.as_str().len(), LIBRARY_ERROR_SIZE - 1);
        le.reset();
        assert_eq!(le.as_str(), "");
        com_reset_library_error();
    }

    #[test]
    fn pe_exports_parse() {
        let data = build_pe();
        let ex = library_load_symbols_bytes(&data, "client.dll").unwrap();
        assert_eq!(ex.num_ordinals, 2);
        assert_eq!(ex.number_of_functions, 2);
        assert_eq!(ex.names[0].as_deref(), Some("GiveFnptrsToDll"));
        assert_eq!(ex.names[1].as_deref(), Some("FooBar"));
        assert_eq!(ex.funcs, vec![0x3000, 0x3100]);
        assert_eq!(ex.ordinals, vec![0, 1]);
        // pe_export_rva регистро-нечувствителен
        assert_eq!(pe_export_rva(&ex, "foobar"), Some(0x3100));
        assert_eq!(pe_export_rva(&ex, "nope"), None);
        // funcBase
        let base = compute_func_base(&ex.names, &ex.ordinals, &ex.funcs, 0x13000);
        assert_eq!(base, 0x10000);
    }

    #[test]
    fn pe_exports_errors() {
        let mut d = build_pe();
        put_u16(&mut d, 0, 0x1234);
        assert!(library_load_symbols_bytes(&d, "x.dll")
            .unwrap_err()
            .contains("valid dll signature"));

        let mut d = build_pe();
        put_u32(&mut d, 0x400 + 24, 4097);
        assert!(library_load_symbols_bytes(&d, "x.dll")
            .unwrap_err()
            .contains("too many exports 4097"));

        let mut d = build_pe();
        put_u32(&mut d, 64, 0x9999);
        assert!(library_load_symbols_bytes(&d, "x.dll")
            .unwrap_err()
            .contains("valid NT signature"));

        assert!(library_load_symbols_bytes(&[0u8; 10], "x.dll").is_err());
    }

    #[test]
    fn validate_pe() {
        let d = build_pe();
        let info = validate_pe_image(&d, "c.dll").unwrap();
        assert_eq!(info.number_of_sections, 1);
        assert_eq!(info.export_rva, 0x2000);
        assert_eq!(info.image_base, 0);
        assert_eq!(
            validate_pe_image(&[], "c.dll").unwrap_err(),
            "couldn't load c.dll"
        );
        let mut bad = build_pe();
        put_u16(&mut bad, 0, 0);
        assert!(validate_pe_image(&bad, "c.dll")
            .unwrap_err()
            .contains("not a valid executable"));
    }

    #[test]
    fn ordinals_lookup() {
        let mut user = DllUser::new("client.dll", "/g/client.dll".into(), "client.dll".into(), true, false);
        user.h_instance = 0x5000;
        user.ordinals = vec![0, 1];
        user.funcs = vec![0x3000, 0x3100];
        user.names = vec![Some("GiveFnptrsToDll".into()), Some("FooBar".into())];
        user.num_ordinals = 2;
        user.func_base = 0x10000;
        assert_eq!(function_from_name_ordinals(&user, "FooBar"), 0x13100);
        assert_eq!(function_from_name_ordinals(&user, "foobar"), 0); // strcmp точный
        assert_eq!(
            name_for_function_ordinals(&user, 0x13100).as_deref(),
            Some("FooBar")
        );
        assert_eq!(name_for_function_ordinals(&user, 0x9999), None);
        user.free_name_func_globals();
        assert_eq!(user.num_ordinals, 0);
        assert!(user.names.is_empty());
    }

    #[test]
    fn relocations_and_protection() {
        let mut img = vec![0u8; 0x200];
        put_u32(&mut img, 0x14, 100); // u32 по VA 0x10 + offset 4
        let blk = 0x80usize;
        put_u32(&mut img, blk, 0x10);
        put_u32(&mut img, blk + 4, 8 + 6); // 3 записи
        put_u16(&mut img, blk + 8, (IMAGE_REL_BASED_HIGHLOW << 12) | 4);
        put_u16(&mut img, blk + 10, IMAGE_REL_BASED_ABSOLUTE << 12 | 8);
        put_u16(&mut img, blk + 12, 5 << 12);
        let unknown = apply_base_relocations(&mut img, blk, 0x1000);
        assert_eq!(unknown, vec![5]);
        // C PerformBaseRelocation: *patchAddrHL += delta, т.е. 100 + 0x1000 = 0x1064.
        assert_eq!(rd_u32(&img, 0x14), 0x1064);

        assert_eq!(protection_flags(true, true, false), PAGE_EXECUTE_READ);
        assert_eq!(protection_flags(true, true, true), PAGE_EXECUTE_READWRITE);
        assert_eq!(protection_flags(false, false, false), PAGE_NOACCESS);
        assert_eq!(protection_flags(false, true, true), PAGE_READWRITE);
        assert_eq!(
            section_protection(IMAGE_SCN_MEM_EXECUTE | IMAGE_SCN_MEM_READ | IMAGE_SCN_MEM_NOT_CACHED),
            PAGE_EXECUTE_READ | PAGE_NOCACHE
        );
        assert!(section_is_discardable(IMAGE_SCN_MEM_DISCARDABLE));
    }

    fn unix_cache(
        loader: MockLoader,
        finder: ClosureFinder,
    ) -> LibraryCache<MockLoader, ClosureFinder> {
        LibraryCache::new(
            loader,
            finder,
            LoadConfig {
                kind: LoaderKind::Unix,
                platform: PlatformKind::LinuxGeneric,
                ..Default::default()
            },
        )
    }

    #[test]
    fn cache_unix_refcount() {
        com_reset_library_error();
        let proto = found_user("client", "/game/", "client.so", -1, false);
        let finder = ClosureFinder::new(move |_, _| Some(proto.clone()));
        let mut loader = MockLoader::new();
        loader.known.insert("GiveFnptrsToDll".into(), 0x7777);
        let mut cache = unix_cache(loader, finder);

        let h1 = cache.load_library("client", false).unwrap();
        assert_eq!(cache.loader.opens.len(), 1);
        assert_eq!(cache.entries[0].user.full_path, "/game/client.so");
        let h2 = cache.load_library("client", false).unwrap();
        assert_eq!(h1, h2);
        assert_eq!(cache.loader.opens.len(), 1, "кэш: второй open не вызывается");
        assert_eq!(cache.refcount_of(h1), Some(2));

        assert_eq!(cache.get_proc_address(h1, "GiveFnptrsToDll"), 0x7777);
        assert_eq!(cache.function_from_name(h1, "GiveFnptrsToDll"), 0x7777);
        assert_eq!(
            cache.name_for_function(h1, 0x7777).as_deref(),
            Some("GiveFnptrsToDll")
        );

        cache.free_library(h1);
        assert!(cache.loader.closes.is_empty());
        assert!(cache.is_loaded(h1));
        cache.free_library(h1);
        assert_eq!(cache.loader.closes.len(), 1);
        assert!(!cache.is_loaded(h1));
    }

    #[test]
    fn cache_unix_finder_none_direct_fail_and_custom_loader_reject() {
        com_reset_library_error();
        let finder = ClosureFinder::new(|_, _| None);
        let mut loader = MockLoader::new();
        loader.fail_paths.insert("client".to_string());
        let mut cache = unix_cache(loader, finder);
        assert_eq!(cache.load_library("client", false), None);
        assert!(com_get_library_error().contains("Failed to find library client"));
        assert!(com_get_library_error().contains("mock dlerror"));

        com_reset_library_error();
        let proto = found_user("client", "", "client.so", 3, false); // из пака => custom
        assert!(proto.custom_loader);
        let finder = ClosureFinder::new(move |_, _| Some(proto.clone()));
        let mut cache = unix_cache(MockLoader::new(), finder);
        assert_eq!(cache.load_library("client", false), None);
        assert!(cache.loader.opens.is_empty());
        assert!(com_get_library_error()
            .contains("Custom library loader is not available. Extract library client.so"));
    }

    #[test]
    fn cache_unix_dll_loader_branch() {
        com_reset_library_error();
        let proto = found_user("client", "/game/", "client.dll", -1, true);
        let finder = ClosureFinder::new(move |_, _| Some(proto.clone()));
        let config = LoadConfig {
            kind: LoaderKind::Unix,
            platform: PlatformKind::LinuxGeneric,
            dll_loader_enabled: true,
            ..Default::default()
        };
        let mut cache = LibraryCache::new(MockLoader::new(), finder, config);
        // По C: FS_FindLibrary (filesystem.c:3076-3085) при encrypted ставит
        // custom_loader=true и fullPath=dllpath, а Unix Com_LoadLibrary
        // (library.c:279-284) проверяет custom_loader РАНЬШЕ DLL_LOADER-ветки
        // library.c:286-294. Поэтому через FS_FindLibrary encrypted .dll
        // отклоняется именно как custom, а не как encrypted.
        assert_eq!(cache.load_library("client", false), None);
        assert!(com_get_library_error().contains(
            "Custom library loader is not available. Extract library client.dll and fix gameinfo.txt!"
        ));
        // Ветка library.c:289-294 (encrypted под DLL_LOADER) через
        // FS_FindLibrary недостижима (encrypted => custom выше), но сама
        // проверка в load_unix есть — покрываем её прямым DllUser в обход
        // make_dll_user: custom_loader=false, encrypted=true, ext=dll.
        com_reset_library_error();
        let manual = DllUser::new("client", "/game/client.dll".into(), "client.dll".into(), false, true);
        let finder2 = ClosureFinder::new(move |_, _| Some(manual.clone()));
        let config2 = LoadConfig {
            kind: LoaderKind::Unix,
            platform: PlatformKind::LinuxGeneric,
            dll_loader_enabled: true,
            ..Default::default()
        };
        let mut cache2 = LibraryCache::new(MockLoader::new(), finder2, config2);
        assert_eq!(cache2.load_library("client", false), None);
        assert!(com_get_library_error().contains("Library client.dll is encrypted. Cannot load"));
    }

    #[test]
    fn cache_android_attempts() {
        com_reset_library_error();
        let finder = ClosureFinder::new(|_, _| panic!("finder не должен вызываться"));
        let mut loader = MockLoader::new();
        loader
            .fail_paths
            .insert("/game/libclient.so".to_string());
        let config = LoadConfig {
            kind: LoaderKind::Unix,
            platform: PlatformKind::Android,
            gamelibdir: Some("/game".into()),
            englibdir: Some("/eng".into()),
            ..Default::default()
        };
        let mut cache = LibraryCache::new(loader, finder, config);
        let h = cache.load_library("client", false).unwrap();
        assert_eq!(cache.entries[0].user.full_path, "/eng/libclient.so");
        assert!(cache.is_loaded(h));
        assert_eq!(cache.loader.opens.len(), 2);
    }

    #[test]
    fn cache_win32_custom_and_ordinals() {
        com_reset_library_error();
        let pe = build_pe();
        let proto = found_user("client", "", "client.dll", 2, false);
        assert!(proto.custom_loader);
        let finder = ClosureFinder::with_file(
            move |_, _| Some(proto.clone()),
            move |_| Some(pe.clone()),
        );
        let mut loader = MockLoader::new();
        loader
            .custom_known
            .insert("GiveFnptrsToDll".into(), 0x13000);
        loader.custom_known.insert("FooBar".into(), 0xABC);
        let config = LoadConfig {
            kind: LoaderKind::Win32Custom,
            platform: PlatformKind::Windows,
            ..Default::default()
        };
        let mut cache = LibraryCache::new(loader, finder, config);
        let id = cache.load_library("client", true).unwrap();
        assert_eq!(cache.loader.custom_opens.len(), 1);
        assert_eq!(cache.entries[0].user.num_ordinals, 2);
        assert_eq!(cache.entries[0].user.func_base, 0x10000);
        // GetProcAddress: custom-ветка
        assert_eq!(cache.get_proc_address(id, "FooBar"), 0xABC);
        // FunctionFromName: ординальная таблица
        assert_eq!(cache.function_from_name(id, "FooBar"), 0x13000 - 0x3000 + 0x3100 - 0x10000 + 0x10000);
        assert_eq!(cache.function_from_name(id, "FooBar"), 0x13100);
        assert_eq!(
            cache.name_for_function(id, 0x13100).as_deref(),
            Some("FooBar")
        );
        cache.free_library(id);
        assert_eq!(cache.loader.custom_closes.len(), 1);
    }

    #[test]
    fn cache_win32_encrypted_and_host_crashed() {
        com_reset_library_error();
        let proto = found_user("client", "", "client.dll", 2, true);
        let finder = ClosureFinder::new(move |_, _| Some(proto.clone()));
        let config = LoadConfig {
            kind: LoaderKind::Win32Custom,
            platform: PlatformKind::Windows,
            ..Default::default()
        };
        let mut cache = LibraryCache::new(MockLoader::new(), finder, config);
        assert_eq!(cache.load_library("client", false), None);
        assert!(cache.loader.custom_opens.is_empty());
        assert!(com_get_library_error().contains("couldn't load encrypted library client"));

        // HOST_CRASHED: free держит модуль
        com_reset_library_error();
        let proto = found_user("client", "", "client.dll", 2, false);
        let finder = ClosureFinder::new(move |_, _| Some(proto.clone()));
        let config = LoadConfig {
            kind: LoaderKind::Win32Custom,
            platform: PlatformKind::Windows,
            host_crashed: true,
            ..Default::default()
        };
        let mut cache = LibraryCache::new(MockLoader::new(), finder, config);
        let id = cache.load_library("client", false).unwrap();
        cache.free_library(id);
        assert!(cache.is_loaded(id));
        assert!(cache.loader.custom_closes.is_empty());
        // C Com_FreeLibrary (library.c:1329): hold %s по hInst->dllName, а
        // FS_FindLibrary пишет в dllName исходное dllname без расширения
        // (здесь load_library("client") => dll_name="client", не "client.dll").
        assert!(cache
            .messages
            .iter()
            .any(|m| m.contains("hold client for debugging")));
    }

    #[test]
    fn cache_sr_offsets() {
        let finder = ClosureFinder::new(|_, _| None);
        let config = LoadConfig {
            kind: LoaderKind::Unix,
            platform: PlatformKind::LinuxGeneric,
            allow_savestore_offsets: true,
            game_init_addr: 0x10000,
            ..Default::default()
        };
        let mut cache = LibraryCache::new(MockLoader::new(), finder, config);
        assert_eq!(cache.function_from_name_sr(0, "ofs:32"), 0x10020);
        // без ofs: и без записи в кэше — сырой sym мока
        assert_eq!(cache.function_from_name_sr(123, "Whatever"), 0x9000 + 8);
    }

    #[test]
    fn disk_finder_and_make_user() {
        let dir = std::env::temp_dir().join("w2b050_finder_test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut bytes = vec![0u8; 128];
        put_i32(&mut bytes, 64, CRYPT_KEY);
        std::fs::write(dir.join("client.dll"), &bytes).unwrap();
        std::fs::write(dir.join("menu.so"), b"x").unwrap();
        let root = format!("{}/", dir.display());

        let mut finder = DiskLibraryFinder::with_ext(vec![root.clone()], "dll");
        let u = finder.find_library("CLIENT", false).unwrap();
        // C FS_FindLibrary (filesystem.c:3076-3085): index<0 && !encrypted =>
        // fullPath=search->filename+dllpath, custom_loader=false; иначе
        // fullPath=dllpath и custom_loader=true. Зашифрованный .dll с диска
        // попадает во вторую ветку: без корня и с custom_loader.
        assert_eq!(u.full_path, "client.dll");
        assert!(u.custom_loader, "encrypted => custom_loader (filesystem.c:3084)");
        assert!(u.encrypted, ".dll с ключом по смещению 64");
        assert_eq!(finder.read_file("client.dll").unwrap().len(), 128);

        // directpath без ext-нормализации второй попытки не делает
        let mut finder2 = DiskLibraryFinder::with_ext(vec![root.clone()], "dll");
        assert!(finder2.find_library("menu", true).is_none());
        let mut finder3 = DiskLibraryFinder::with_ext(vec![root.clone()], "so");
        let u3 = finder3.find_library("menu", false).unwrap();
        // Незашифрованный файл с диска: первая ветка C (корень+dllpath, без custom).
        assert_eq!(u3.full_path, format!("{root}menu.so"));
        assert!(!u3.custom_loader);
        assert!(!u3.encrypted);

        let _ = std::fs::remove_dir_all(&dir);

        // pack: index>=0 => custom_loader
        let mut finder4 = DiskLibraryFinder::with_ext(vec![], "so");
        finder4.pack_files.push("packed.so".into());
        let u = finder4.find_library("packed", false).unwrap();
        assert!(u.custom_loader);
        assert_eq!(u.full_path, "packed.so");
    }

    #[test]
    fn no_libdl_loader() {
        let mut l = NoLibDlLoader;
        assert_eq!(l.open("x.so"), None);
        assert_eq!(l.sym(1, "f"), None);
        assert!(l.error().contains("Loading ELF libraries not supported"));
        l.close(1);
    }

    #[test]
    fn truncate_name() {
        let long = "a".repeat(50);
        assert_eq!(truncate_dll_name(&long).len(), 32);
        assert_eq!(truncate_dll_name("client.dll"), "client.dll");
    }

    #[test]
    fn custom_defaults_are_noop_not_panic() {
        // Дефолты custom-веток трейта — None/no-op, а не паника.
        let mut l = NoLibDlLoader;
        assert_eq!(l.open_custom_memory("x.dll"), None);
        assert_eq!(l.custom_sym(1, "f"), None);
        l.custom_close(1);
        let mut d = DlopenLoader;
        assert_eq!(d.open_custom_memory("x.dll"), None);
        assert_eq!(d.custom_sym(1, "f"), None);
        d.custom_close(1);
    }

    #[test]
    fn memory_load_library_validates_then_errs() {
        assert_eq!(
            memory_load_library("c.dll", &[]).unwrap_err(),
            "couldn't load c.dll"
        );
        let d = build_pe();
        let e = memory_load_library("c.dll", &d).unwrap_err();
        assert!(e.contains("not available"), "{e}");
    }

    #[cfg(all(unix, target_os = "linux"))]
    #[test]
    fn dlopen_loader_real_libm() {
        // Настоящие dlopen/dlsym/dlclose/dlerror/dladdr через libc.
        let mut l = DlopenLoader;
        let h = l.open("libm.so.6").expect("dlopen libm.so.6");
        assert_ne!(h, 0);
        let sin = l.sym(h, "sin").expect("dlsym sin");
        assert_ne!(sin, 0);
        assert_eq!(l.sym(h, "definitely_missing_symbol_xyz"), None);
        assert!(!l.error().is_empty(), "dlerror после провала dlsym");
        // dladdr: ближайший символ по адресу; на этом glibc это алиас "sinf64".
        let name = l.addr_of(h, sin).expect("dladdr");
        assert!(name.starts_with("sin"), "dladdr вернул {name}");
        l.close(h);
        assert_eq!(l.open("definitely_missing_lib_xyz.so"), None);
        assert!(!l.error().is_empty(), "dlerror после провала dlopen");
        // 0-хэндл/адрес — None/no-op без паники.
        assert_eq!(l.sym(0, "sin"), None);
        l.close(0);
        assert_eq!(l.addr_of(h, 0), None);
    }
}
