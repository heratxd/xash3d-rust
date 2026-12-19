//! Порт `xash3d/loader/wine/pe_image.h` (83 строки) — Wine PE-загрузчик:
//! макросы адресации PE-заголовка (`PE_HEADER`/`PE_SECTIONS`/`RVA_PTR`),
//! структуры `PE_MODREF`/`ELF_STDCALL_STUB`/`ELF_MODREF`, typedef
//! `DLLENTRYPROC` и объявления `PE_*`/`ELF_*`/`GetResDirEntry*` функций.
//!
//! Тел в заголовке нет (реализации — в `loader/wine/pe_image.c` и др.);
//! функции объявлены блоком `extern "C"` с точными C-сигнатурами и
//! именами. Макросы C стали `unsafe fn`: [`pe_header`], [`pe_sections`],
//! [`rva_ptr`] (см. их документацию — `RVA_PTR(module, field)` в C
//! подставлял произвольное поле заголовка, здесь RVA передаётся значением).
//!
//! Типы из включённых заголовков (`winnt.h`, `winbase.h`, `windef.h`
//! этого же дерева) повторены локально с пометкой `dedup` (при слиянии
//! свести в один канонический набор). Ширина скаляров — Win32 ABI
//! (`DWORD`/`LONG` = 32 бита), а не хостовый LP64 `c_ulong`/`c_long`:
//! раскладка PE-заголовков и 32-битного шаблона `ELF_STDCALL_STUB`
//! иначе уезжает (подробности — модуль-заголовок и NEEDS в SUMMARY.md;
//! прецедент того же выбора — W3-B106). Исключение — указатели и
//! `WIN_BOOL`/`int` (`tlsindex`), они хостовые в любом ABI.
//!
//! `CALLBACK` (`__stdcall`, `windef.h:100`) на x86_64 — пустой макрос,
//! поэтому колбэки и `DLLENTRYPROC` — `extern "C" fn`; на i386
//! интегратору понадобится `extern "stdcall"`.
//!
//! `STRICT` в дереве loader'а нигде не определён, поэтому ветка
//! `windef.h` без STRICT: `HANDLE` = `UINT`, а `DECLARE_HANDLE`-типы
//! (`HMODULE`/`HGLOBAL`/`HRSRC`) — его алиасы (скаляры, не указатели).

#![allow(non_snake_case, non_camel_case_types, non_upper_case_globals)]

use std::ffi::{c_char, c_int, c_void};
use std::fmt;

// =====================================================================
// dedup: скалярные типы из wine/windef.h (локальные копии)
// =====================================================================

/// integrator: dedup — C: `typedef unsigned long DWORD;` (`windef.h:135`).
/// Здесь 32 бита (Win32 ABI, как в W3-B106): PE-структуры и стаб ниже —
/// файловый/гостевой формат, на LP64 `c_ulong` ломает их раскладку.
/// На хосте loader'а ILP32 `unsigned long` и есть 32 бита.
pub type DWORD = u32;
/// integrator: dedup — C: `typedef long LONG;` (`windef.h:138`). 32 бита, см. `DWORD`.
pub type LONG = i32;
/// integrator: dedup — C: `typedef unsigned int UINT;` (`windef.h:133`).
pub type UINT = u32;
/// integrator: dedup — C: `typedef unsigned short WORD;` (`windef.h:134`).
pub type WORD = u16;
/// integrator: dedup — C: `typedef unsigned char BYTE;` (`windef.h:137`).
pub type BYTE = u8;
/// integrator: dedup — C: `typedef int WIN_BOOL;` (`windef.h:148`).
pub type WIN_BOOL = c_int;
/// integrator: dedup — C: `typedef char CHAR;` (`windef.h:141`).
pub type CHAR = c_char;
/// integrator: dedup — C: `typedef unsigned short WCHAR;` (`windef.h:147`).
pub type WCHAR = u16;
/// integrator: dedup — C: `typedef LONG LRESULT;` (`windef.h:174`).
pub type LRESULT = LONG;
/// integrator: dedup — C: `typedef CHAR *LPSTR;` (`windef.h:199`).
pub type LPSTR = *mut CHAR;
/// integrator: dedup — C: `typedef const CHAR *LPCSTR;` (`windef.h:201`).
pub type LPCSTR = *const CHAR;
/// integrator: dedup — C: `typedef WCHAR *LPWSTR;` (`windef.h:203`).
pub type LPWSTR = *mut WCHAR;
/// integrator: dedup — C: `typedef const WCHAR *LPCWSTR;` (`windef.h:205`).
pub type LPCWSTR = *const WCHAR;
/// integrator: dedup — C: `typedef BYTE *LPBYTE;` (`windef.h:207`).
pub type LPBYTE = *mut BYTE;
/// integrator: dedup — C: `typedef VOID *LPVOID;` (`windef.h:211`, `VOID` = `void`, `:131`).
pub type LPVOID = *mut c_void;

/// integrator: dedup — C без STRICT: `typedef UINT HANDLE;` (`windef.h:164`).
pub type HANDLE = UINT;
/// integrator: dedup — C: `DECLARE_HANDLE(HINSTANCE)` без STRICT ⇒ `HANDLE` (`windef.h:259`).
pub type HINSTANCE = HANDLE;
/// integrator: dedup — C: `typedef HINSTANCE HMODULE;` (`windef.h:288`).
pub type HMODULE = HINSTANCE;
/// integrator: dedup — C: `typedef HANDLE HGLOBAL;` (`windef.h:290`).
pub type HGLOBAL = HANDLE;
/// integrator: dedup — C: `DECLARE_HANDLE(HRSRC)` без STRICT ⇒ `HANDLE` (`windef.h:274`).
pub type HRSRC = HANDLE;

// =====================================================================
// dedup: колбэк-типы из windef.h / winbase.h
// =====================================================================

/// integrator: dedup — C: `typedef LRESULT CALLBACK (*FARPROC)(void);`
/// (`windef.h:307`). `CALLBACK` на x86_64 пуст; на i386 — `stdcall`.
pub type FARPROC = extern "C" fn() -> LRESULT;

/// integrator: dedup — C: `WIN_BOOL CALLBACK (*ENUMRESTYPEPROCA)(HMODULE,LPSTR,LONG);`
/// (`winbase.h:808`).
pub type ENUMRESTYPEPROCA = extern "C" fn(HMODULE, LPSTR, LONG) -> WIN_BOOL;
/// integrator: dedup — C: `WIN_BOOL CALLBACK (*ENUMRESTYPEPROCW)(HMODULE,LPWSTR,LONG);`
/// (`winbase.h:809`).
pub type ENUMRESTYPEPROCW = extern "C" fn(HMODULE, LPWSTR, LONG) -> WIN_BOOL;
/// integrator: dedup — C: `WIN_BOOL CALLBACK (*ENUMRESNAMEPROCA)(HMODULE,LPCSTR,LPSTR,LONG);`
/// (`winbase.h:810`).
pub type ENUMRESNAMEPROCA = extern "C" fn(HMODULE, LPCSTR, LPSTR, LONG) -> WIN_BOOL;
/// integrator: dedup — C: `WIN_BOOL CALLBACK (*ENUMRESNAMEPROCW)(HMODULE,LPCWSTR,LPWSTR,LONG);`
/// (`winbase.h:811`).
pub type ENUMRESNAMEPROCW = extern "C" fn(HMODULE, LPCWSTR, LPWSTR, LONG) -> WIN_BOOL;
/// integrator: dedup — C: `WIN_BOOL CALLBACK (*ENUMRESLANGPROCA)(HMODULE,LPCSTR,LPCSTR,WORD,LONG);`
/// (`winbase.h:812`).
pub type ENUMRESLANGPROCA = extern "C" fn(HMODULE, LPCSTR, LPCSTR, WORD, LONG) -> WIN_BOOL;
/// integrator: dedup — C: `WIN_BOOL CALLBACK (*ENUMRESLANGPROCW)(HMODULE,LPCWSTR,LPCWSTR,WORD,LONG);`
/// (`winbase.h:813`).
pub type ENUMRESLANGPROCW = extern "C" fn(HMODULE, LPCWSTR, LPCWSTR, WORD, LONG) -> WIN_BOOL;

// =====================================================================
// dedup: типы из winnt.h, нужные этому заголовку только за указателем
// (полные определения — в winnt.h; здесь непрозрачные заглушки)
// =====================================================================

/// integrator: dedup — C: `struct IMAGE_IMPORT_DESCRIPTOR` (`winnt.h:1624`),
/// в `pe_image.h` — только поле-указатель `PE_MODREF.pe_import`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IMAGE_IMPORT_DESCRIPTOR {
    pub _private: [u8; 0],
}
/// integrator: dedup — C: `typedef IMAGE_IMPORT_DESCRIPTOR *PIMAGE_IMPORT_DESCRIPTOR;` (`winnt.h:1640`).
pub type PIMAGE_IMPORT_DESCRIPTOR = *mut IMAGE_IMPORT_DESCRIPTOR;

/// integrator: dedup — C: `struct IMAGE_EXPORT_DIRECTORY` (`winnt.h:1592`),
/// в `pe_image.h` — только поле-указатель `PE_MODREF.pe_export`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IMAGE_EXPORT_DIRECTORY {
    pub _private: [u8; 0],
}
/// integrator: dedup — C: `typedef IMAGE_EXPORT_DIRECTORY *PIMAGE_EXPORT_DIRECTORY;` (`winnt.h:1604`).
pub type PIMAGE_EXPORT_DIRECTORY = *mut IMAGE_EXPORT_DIRECTORY;

/// integrator: dedup — C: `struct IMAGE_RESOURCE_DIRECTORY` (`winnt.h:1858`),
/// в `pe_image.h` — поле `PE_MODREF.pe_resource` и сигнатуры `GetResDirEntryA/W`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IMAGE_RESOURCE_DIRECTORY {
    pub _private: [u8; 0],
}
/// integrator: dedup — C: `typedef IMAGE_RESOURCE_DIRECTORY *PIMAGE_RESOURCE_DIRECTORY;` (`winnt.h:1866`).
pub type PIMAGE_RESOURCE_DIRECTORY = *mut IMAGE_RESOURCE_DIRECTORY;

// =====================================================================
// dedup: PE-заголовки из winnt.h с точной файловой раскладкой
// (нужны макросам PE_HEADER/PE_SECTIONS/RVA_PTR; 32-битные поля)
// =====================================================================

/// integrator: dedup — C: `#define IMAGE_NUMBEROF_DIRECTORY_ENTRIES 16` (`winnt.h:1299`).
pub const IMAGE_NUMBEROF_DIRECTORY_ENTRIES: usize = 16;
/// integrator: dedup — C: `#define IMAGE_SIZEOF_SHORT_NAME 8` (`winnt.h:1347`).
pub const IMAGE_SIZEOF_SHORT_NAME: usize = 8;

/// integrator: dedup — C: `typedef struct IMAGE_DOS_HEADER { ... }` (`winnt.h:1091-1111`);
/// `e_lfanew` — ровно на `0x3c`, весь заголовок — 64 байта.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IMAGE_DOS_HEADER {
    pub e_magic: WORD,
    pub e_cblp: WORD,
    pub e_cp: WORD,
    pub e_crlc: WORD,
    pub e_cparhdr: WORD,
    pub e_minalloc: WORD,
    pub e_maxalloc: WORD,
    pub e_ss: WORD,
    pub e_sp: WORD,
    pub e_csum: WORD,
    pub e_ip: WORD,
    pub e_cs: WORD,
    pub e_lfarlc: WORD,
    pub e_ovno: WORD,
    pub e_res: [WORD; 4],
    pub e_oemid: WORD,
    pub e_oeminfo: WORD,
    pub e_res2: [WORD; 10],
    pub e_lfanew: DWORD,
}
/// integrator: dedup — C: `*PIMAGE_DOS_HEADER` (`winnt.h:1111`).
pub type PIMAGE_DOS_HEADER = *mut IMAGE_DOS_HEADER;

/// integrator: dedup — C: `typedef struct IMAGE_FILE_HEADER { ... }` (`winnt.h:1284-1292`);
/// 20 байт, `SizeOfOptionalHeader` — на смещении 16.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IMAGE_FILE_HEADER {
    pub Machine: WORD,
    pub NumberOfSections: WORD,
    pub TimeDateStamp: DWORD,
    pub PointerToSymbolTable: DWORD,
    pub NumberOfSymbols: DWORD,
    pub SizeOfOptionalHeader: WORD,
    pub Characteristics: WORD,
}
/// integrator: dedup — C: `*PIMAGE_FILE_HEADER` (`winnt.h:1292`).
pub type PIMAGE_FILE_HEADER = *mut IMAGE_FILE_HEADER;

/// integrator: dedup — C: `typedef struct IMAGE_DATA_DIRECTORY { ... }` (`winnt.h:1294-1297`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IMAGE_DATA_DIRECTORY {
    pub VirtualAddress: DWORD,
    pub Size: DWORD,
}
/// integrator: dedup — C: `*PIMAGE_DATA_DIRECTORY` (`winnt.h:1297`).
pub type PIMAGE_DATA_DIRECTORY = *mut IMAGE_DATA_DIRECTORY;

/// integrator: dedup — C: `typedef struct IMAGE_OPTIONAL_HEADER { ... }` (`winnt.h:1301-1339`, PE32);
/// 224 байта (96 стандартных/NT-полей + 16×`IMAGE_DATA_DIRECTORY`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IMAGE_OPTIONAL_HEADER {
    pub Magic: WORD,
    pub MajorLinkerVersion: BYTE,
    pub MinorLinkerVersion: BYTE,
    pub SizeOfCode: DWORD,
    pub SizeOfInitializedData: DWORD,
    pub SizeOfUninitializedData: DWORD,
    pub AddressOfEntryPoint: DWORD,
    pub BaseOfCode: DWORD,
    pub BaseOfData: DWORD,
    pub ImageBase: DWORD,
    pub SectionAlignment: DWORD,
    pub FileAlignment: DWORD,
    pub MajorOperatingSystemVersion: WORD,
    pub MinorOperatingSystemVersion: WORD,
    pub MajorImageVersion: WORD,
    pub MinorImageVersion: WORD,
    pub MajorSubsystemVersion: WORD,
    pub MinorSubsystemVersion: WORD,
    pub Win32VersionValue: DWORD,
    pub SizeOfImage: DWORD,
    pub SizeOfHeaders: DWORD,
    pub CheckSum: DWORD,
    pub Subsystem: WORD,
    pub DllCharacteristics: WORD,
    pub SizeOfStackReserve: DWORD,
    pub SizeOfStackCommit: DWORD,
    pub SizeOfHeapReserve: DWORD,
    pub SizeOfHeapCommit: DWORD,
    pub LoaderFlags: DWORD,
    pub NumberOfRvaAndSizes: DWORD,
    pub DataDirectory: [IMAGE_DATA_DIRECTORY; IMAGE_NUMBEROF_DIRECTORY_ENTRIES],
}
/// integrator: dedup — C: `*PIMAGE_OPTIONAL_HEADER` (`winnt.h:1339`).
pub type PIMAGE_OPTIONAL_HEADER = *mut IMAGE_OPTIONAL_HEADER;

/// integrator: dedup — C: `typedef struct IMAGE_NT_HEADERS { ... }` (`winnt.h:1341-1345`);
/// `Signature` на 0, `FileHeader` на 4, `OptionalHeader` на 24, всего 248 байт.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IMAGE_NT_HEADERS {
    pub Signature: DWORD,
    pub FileHeader: IMAGE_FILE_HEADER,
    pub OptionalHeader: IMAGE_OPTIONAL_HEADER,
}
/// integrator: dedup — C: `*PIMAGE_NT_HEADERS` (`winnt.h:1345`).
pub type PIMAGE_NT_HEADERS = *mut IMAGE_NT_HEADERS;

/// integrator: dedup — C: вложенный union `Misc` (`winnt.h:1351-1354`):
/// `PhysicalAddress` и `VirtualSize` — одно и то же `DWORD` по одному смещению.
#[repr(C)]
#[derive(Clone, Copy)]
pub union IMAGE_SECTION_HEADER_Misc {
    pub PhysicalAddress: DWORD,
    pub VirtualSize: DWORD,
}
// Все варианты union — один и тот же DWORD; Debug/PartialEq/Default вручную
// (derive для union не генерируется), как в W3-B106.
impl fmt::Debug for IMAGE_SECTION_HEADER_Misc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // SAFETY: чтение любого варианта того же DWORD безопасно.
        let v = unsafe { self.VirtualSize };
        f.debug_struct("IMAGE_SECTION_HEADER_Misc")
            .field("PhysicalAddress", &v)
            .field("VirtualSize", &v)
            .finish()
    }
}
impl PartialEq for IMAGE_SECTION_HEADER_Misc {
    fn eq(&self, other: &Self) -> bool {
        // SAFETY: все варианты — один DWORD в той же памяти.
        unsafe { self.VirtualSize == other.VirtualSize }
    }
}
impl Eq for IMAGE_SECTION_HEADER_Misc {}
impl Default for IMAGE_SECTION_HEADER_Misc {
    fn default() -> Self {
        Self { VirtualSize: 0 }
    }
}

/// integrator: dedup — C: `typedef struct IMAGE_SECTION_HEADER { ... }` (`winnt.h:1349-1363`);
/// 40 байт: `Name` 0..8, `Misc` 8..12, `VirtualAddress` 12..16, далее DWORD×4, WORD×2, DWORD.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IMAGE_SECTION_HEADER {
    pub Name: [BYTE; IMAGE_SIZEOF_SHORT_NAME],
    pub Misc: IMAGE_SECTION_HEADER_Misc,
    pub VirtualAddress: DWORD,
    pub SizeOfRawData: DWORD,
    pub PointerToRawData: DWORD,
    pub PointerToRelocations: DWORD,
    pub PointerToLinenumbers: DWORD,
    pub NumberOfRelocations: WORD,
    pub NumberOfLinenumbers: WORD,
    pub Characteristics: DWORD,
}
/// integrator: dedup — C: `*PIMAGE_SECTION_HEADER` (`winnt.h:1363`).
pub type PIMAGE_SECTION_HEADER = *mut IMAGE_SECTION_HEADER;

// =====================================================================
// dedup: непрозрачные типы из winbase.h / module.h (только за указателем)
// =====================================================================

/// integrator: dedup — C: `struct _SECURITY_ATTRIBUTES` (`winbase.h:162`);
/// в `pe_image.h` нужен только как `LPSECURITY_ATTRIBUTES` в `PE_CreateProcess`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SECURITY_ATTRIBUTES {
    pub _private: [u8; 0],
}
/// integrator: dedup — C: `*LPSECURITY_ATTRIBUTES` (`winbase.h:162`).
pub type LPSECURITY_ATTRIBUTES = *mut SECURITY_ATTRIBUTES;

/// integrator: dedup — C: `struct STARTUPINFOA` (`winbase.h:639`);
/// в `pe_image.h` нужен только как `LPSTARTUPINFOA` в `PE_CreateProcess`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct STARTUPINFOA {
    pub _private: [u8; 0],
}
/// integrator: dedup — C: `*LPSTARTUPINFOA` (`winbase.h:639`).
pub type LPSTARTUPINFOA = *mut STARTUPINFOA;

/// integrator: dedup — C: `struct PROCESS_INFORMATION` (`winbase.h:670`);
/// в `pe_image.h` нужен только как `LPPROCESS_INFORMATION` в `PE_CreateProcess`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PROCESS_INFORMATION {
    pub _private: [u8; 0],
}
/// integrator: dedup — C: `*LPPROCESS_INFORMATION` (`winbase.h:670`).
pub type LPPROCESS_INFORMATION = *mut PROCESS_INFORMATION;

/// integrator: dedup — C: `struct wine_modref` (`wine/module.h`), в `pe_image.h`
/// объявлена без полей (`struct wine_modref;`, строка 27) и используется
/// только за указателем; полная структура здесь не воспроизводится —
/// при интеграции заменить канонической из `module.h`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct wine_modref {
    pub _private: [u8; 0],
}
/// integrator: dedup — алиас в стиле `module.h` (`typedef struct wine_modref WINE_MODREF`),
/// мост к W3-B103, где та же заглушка заведена под этим именем.
pub type WINE_MODREF = wine_modref;

// =====================================================================
// Собственные типы pe_image.h
// =====================================================================

/// C (`pe_image.h:20-25`): `modreference used for attached processes` —
/// посчитанные после загрузки указатели на import/export/resource
/// таблицы PE-модуля и индекс TLS.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PE_MODREF {
    pub pe_import: PIMAGE_IMPORT_DESCRIPTOR,
    pub pe_export: PIMAGE_EXPORT_DIRECTORY,
    pub pe_resource: PIMAGE_RESOURCE_DIRECTORY,
    pub tlsindex: c_int,
}

/// C (`pe_image.h:57`): `typedef DWORD CALLBACK (*DLLENTRYPROC)(HMODULE,DWORD,LPVOID);`
/// `CALLBACK` (`__stdcall`) на x86_64 сворачивается в `extern "C"`.
pub type DLLENTRYPROC = extern "C" fn(HMODULE, DWORD, LPVOID) -> DWORD;

/// C (`pe_image.h:59-72`): `typedef struct WINE_PACKED { ... } ELF_STDCALL_STUB;`
/// `WINE_PACKED` под GNUC — `__attribute__((packed))` (`windef.h:457`), поэтому
/// `#[repr(C, packed)]`: шаблон 32-битного машинного кода stdcall-перехода,
/// поля идут байт-в-байт без выравнивания — `popl` 0..2, `addr_popped` 2..6,
/// `pushl1` 6, `newret` 7..11, `pushl2` 11, `origfun` 12..16, `ret1` 16,
/// `addesp` 17..19, `nrofargs` 19, `pushl3` 20, `oldret` 21..25, `ret2` 25;
/// итого 26 байт, выравнивание 1. Комментарии справа — из C-оригинала.
#[repr(C, packed)]
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub struct ELF_STDCALL_STUB {
    pub popl: WORD,          /* 0x8f 0x05 */
    pub addr_popped: DWORD,  /* ...  */
    pub pushl1: BYTE,        /* 0x68 */
    pub newret: DWORD,       /* ...  */
    pub pushl2: BYTE,        /* 0x68 */
    pub origfun: DWORD,      /* original function */
    pub ret1: BYTE,          /* 0xc3 */
    pub addesp: WORD,        /* 0x83 0xc4 */
    pub nrofargs: BYTE,      /* nr of arguments to add esp, */
    pub pushl3: BYTE,        /* 0x68 */
    pub oldret: DWORD,       /* Filled out from popl above  */
    pub ret2: BYTE,          /* 0xc3 */
}

// Ручной Debug: derive для packed читал бы поля по ссылке (невыровненные
// ссылки запрещены); здесь каждое поле копируется `read_unaligned`.
impl fmt::Debug for ELF_STDCALL_STUB {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // SAFETY: addr_of! не разыменовывает; read_unaligned копирует поле
        // из packed-структуры без создания невыровненной ссылки.
        unsafe {
            f.debug_struct("ELF_STDCALL_STUB")
                .field("popl", &std::ptr::read_unaligned(std::ptr::addr_of!(self.popl)))
                .field("addr_popped", &std::ptr::read_unaligned(std::ptr::addr_of!(self.addr_popped)))
                .field("pushl1", &std::ptr::read_unaligned(std::ptr::addr_of!(self.pushl1)))
                .field("newret", &std::ptr::read_unaligned(std::ptr::addr_of!(self.newret)))
                .field("pushl2", &std::ptr::read_unaligned(std::ptr::addr_of!(self.pushl2)))
                .field("origfun", &std::ptr::read_unaligned(std::ptr::addr_of!(self.origfun)))
                .field("ret1", &std::ptr::read_unaligned(std::ptr::addr_of!(self.ret1)))
                .field("addesp", &std::ptr::read_unaligned(std::ptr::addr_of!(self.addesp)))
                .field("nrofargs", &std::ptr::read_unaligned(std::ptr::addr_of!(self.nrofargs)))
                .field("pushl3", &std::ptr::read_unaligned(std::ptr::addr_of!(self.pushl3)))
                .field("oldret", &std::ptr::read_unaligned(std::ptr::addr_of!(self.oldret)))
                .field("ret2", &std::ptr::read_unaligned(std::ptr::addr_of!(self.ret2)))
                .finish()
        }
    }
}

/// C (`pe_image.h:74-77`): `typedef struct { void *dlhandle; ELF_STDCALL_STUB *stubs; } ELF_MODREF;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ELF_MODREF {
    pub dlhandle: *mut c_void,
    pub stubs: *mut ELF_STDCALL_STUB,
}

// =====================================================================
// Макросы PE_HEADER / PE_SECTIONS / RVA_PTR (pe_image.h:7-15)
// =====================================================================

/// Аналог C-макроса `PE_HEADER(module)` (`pe_image.h:7-9`):
/// `((IMAGE_NT_HEADERS *)((LPBYTE)module + ((IMAGE_DOS_HEADER *)module)->e_lfanew))`.
///
/// # Safety
/// `module` должен указывать на загруженный PE-образ (DOS-заголовок в
/// начале, валидный `e_lfanew`). Поле `e_lfanew` читается
/// `read_unaligned` — сам указатель может быть невыровнен под `DWORD`.
pub unsafe fn pe_header(module: LPBYTE) -> *mut IMAGE_NT_HEADERS {
    let dos = module as *const IMAGE_DOS_HEADER;
    let lfanew = std::ptr::read_unaligned(std::ptr::addr_of!((*dos).e_lfanew)) as usize;
    module.add(lfanew) as *mut IMAGE_NT_HEADERS
}

/// Аналог C-макроса `PE_SECTIONS(module)` (`pe_image.h:11-13`):
/// `((IMAGE_SECTION_HEADER *)((LPBYTE)&PE_HEADER(module)->OptionalHeader +
/// PE_HEADER(module)->FileHeader.SizeOfOptionalHeader))` — массив заголовков
/// секций сразу после optional-заголовка NT-заголовка.
///
/// # Safety
/// Требования как у [`pe_header`]; кроме того, образ должен содержать
/// валидный `SizeOfOptionalHeader`.
pub unsafe fn pe_sections(module: LPBYTE) -> *mut IMAGE_SECTION_HEADER {
    let header = pe_header(module);
    let size_of_optional =
        std::ptr::read_unaligned(std::ptr::addr_of!((*header).FileHeader.SizeOfOptionalHeader))
            as usize;
    let optional_offset = std::mem::offset_of!(IMAGE_NT_HEADERS, OptionalHeader);
    (header as *mut u8).add(optional_offset + size_of_optional) as *mut IMAGE_SECTION_HEADER
}

/// Аналог C-макроса `RVA_PTR(module, field)` (`pe_image.h:15`):
/// `((LPBYTE)(module) + PE_HEADER(module)->field)`.
///
/// В C макрос подставлял поле заголовка целиком (например
/// `OptionalHeader.DataDirectory[i].VirtualAddress`); в Rust это поле
/// читает вызывающий и передаёт сюда готовое RVA значением.
///
/// # Safety
/// `module` — начало загруженного образа; `rva` в пределах образа.
pub unsafe fn rva_ptr(module: LPBYTE, rva: DWORD) -> LPBYTE {
    module.add(rva as usize)
}

// =====================================================================
// Объявления функций (определения — в loader/wine/pe_image.c и др.)
// =====================================================================

extern "C" {
    /// C: `int PE_unloadImage(HMODULE hModule);` (`pe_image.h:28`)
    pub fn PE_unloadImage(hModule: HMODULE) -> c_int;

    /// C: `FARPROC PE_FindExportedFunction(struct wine_modref *wm, LPCSTR funcName, WIN_BOOL snoop);` (`pe_image.h:29`)
    pub fn PE_FindExportedFunction(wm: *mut wine_modref, funcName: LPCSTR, snoop: WIN_BOOL) -> FARPROC;

    /// C: `const char *PE_FindFunctionName(struct wine_modref *wm, FARPROC funcaddr);` (`pe_image.h:30`)
    pub fn PE_FindFunctionName(wm: *mut wine_modref, funcaddr: FARPROC) -> *const c_char;

    /// C: `const char *PE_FindNearFunctionName(struct wine_modref *wm, FARPROC funcAddr);` (`pe_image.h:31`)
    pub fn PE_FindNearFunctionName(wm: *mut wine_modref, funcAddr: FARPROC) -> *const c_char;

    /// C: `WIN_BOOL PE_EnumResourceTypesA(HMODULE, ENUMRESTYPEPROCA, LONG);` (`pe_image.h:32`)
    pub fn PE_EnumResourceTypesA(hModule: HMODULE, lpProc: ENUMRESTYPEPROCA, lParam: LONG) -> WIN_BOOL;

    /// C: `WIN_BOOL PE_EnumResourceTypesW(HMODULE, ENUMRESTYPEPROCW, LONG);` (`pe_image.h:33`)
    pub fn PE_EnumResourceTypesW(hModule: HMODULE, lpProc: ENUMRESTYPEPROCW, lParam: LONG) -> WIN_BOOL;

    /// C: `WIN_BOOL PE_EnumResourceNamesA(HMODULE, LPCSTR, ENUMRESNAMEPROCA, LONG);` (`pe_image.h:34`)
    pub fn PE_EnumResourceNamesA(hModule: HMODULE, name: LPCSTR, lpProc: ENUMRESNAMEPROCA, lParam: LONG) -> WIN_BOOL;

    /// C: `WIN_BOOL PE_EnumResourceNamesW(HMODULE, LPCWSTR, ENUMRESNAMEPROCW, LONG);` (`pe_image.h:35`)
    pub fn PE_EnumResourceNamesW(hModule: HMODULE, name: LPCWSTR, lpProc: ENUMRESNAMEPROCW, lParam: LONG) -> WIN_BOOL;

    /// C: `WIN_BOOL PE_EnumResourceLanguagesA(HMODULE, LPCSTR, LPCSTR, ENUMRESLANGPROCA, LONG);` (`pe_image.h:36`)
    pub fn PE_EnumResourceLanguagesA(hModule: HMODULE, lpType: LPCSTR, lpName: LPCSTR, lpProc: ENUMRESLANGPROCA, lParam: LONG) -> WIN_BOOL;

    /// C: `WIN_BOOL PE_EnumResourceLanguagesW(HMODULE, LPCWSTR, LPCWSTR, ENUMRESLANGPROCW, LONG);` (`pe_image.h:37`)
    pub fn PE_EnumResourceLanguagesW(hModule: HMODULE, lpType: LPCWSTR, lpName: LPCWSTR, lpProc: ENUMRESLANGPROCW, lParam: LONG) -> WIN_BOOL;

    /// C: `HRSRC PE_FindResourceExW(struct wine_modref*, LPCWSTR, LPCWSTR, WORD);` (`pe_image.h:38`)
    pub fn PE_FindResourceExW(wm: *mut wine_modref, lpType: LPCWSTR, lpName: LPCWSTR, wLanguage: WORD) -> HRSRC;

    /// C: `DWORD PE_SizeofResource(HMODULE, HRSRC);` (`pe_image.h:39`)
    pub fn PE_SizeofResource(hModule: HMODULE, hRsrc: HRSRC) -> DWORD;

    /// C: `struct wine_modref *PE_LoadLibraryExA(LPCSTR, DWORD);` (`pe_image.h:40`)
    pub fn PE_LoadLibraryExA(libname: LPCSTR, flags: DWORD) -> *mut wine_modref;

    /// C: `void PE_UnloadLibrary(struct wine_modref *);` (`pe_image.h:41`)
    pub fn PE_UnloadLibrary(wm: *mut wine_modref);

    /// C: `HGLOBAL PE_LoadResource(struct wine_modref *wm, HRSRC);` (`pe_image.h:42`)
    pub fn PE_LoadResource(wm: *mut wine_modref, hRsrc: HRSRC) -> HGLOBAL;

    /// C: `HMODULE PE_LoadImage(int hFile, LPCSTR filename, WORD *version);` (`pe_image.h:43`)
    pub fn PE_LoadImage(hFile: c_int, filename: LPCSTR, version: *mut WORD) -> HMODULE;

    /// C: `struct wine_modref *PE_CreateModule(HMODULE hModule, LPCSTR filename, DWORD flags, WIN_BOOL builtin);` (`pe_image.h:44-45`)
    pub fn PE_CreateModule(hModule: HMODULE, filename: LPCSTR, flags: DWORD, builtin: WIN_BOOL) -> *mut wine_modref;

    /// C: `WIN_BOOL PE_CreateProcess(HANDLE hFile, LPCSTR filename, LPCSTR cmd_line, LPCSTR env, LPSECURITY_ATTRIBUTES psa, LPSECURITY_ATTRIBUTES tsa, WIN_BOOL inherit, DWORD flags, LPSTARTUPINFOA startup, LPPROCESS_INFORMATION info);` (`pe_image.h:46-49`)
    pub fn PE_CreateProcess(
        hFile: HANDLE,
        filename: LPCSTR,
        cmd_line: LPCSTR,
        env: LPCSTR,
        psa: LPSECURITY_ATTRIBUTES,
        tsa: LPSECURITY_ATTRIBUTES,
        inherit: WIN_BOOL,
        flags: DWORD,
        startup: LPSTARTUPINFOA,
        info: LPPROCESS_INFORMATION,
    ) -> WIN_BOOL;

    /// C: `void PE_InitTls(void);` (`pe_image.h:51`)
    pub fn PE_InitTls();

    /// C: `WIN_BOOL PE_InitDLL(struct wine_modref *wm, DWORD type, LPVOID lpReserved);` (`pe_image.h:52`)
    pub fn PE_InitDLL(wm: *mut wine_modref, type_: DWORD, lpReserved: LPVOID) -> WIN_BOOL;

    /// C: `PIMAGE_RESOURCE_DIRECTORY GetResDirEntryA(PIMAGE_RESOURCE_DIRECTORY, LPCSTR, DWORD, WIN_BOOL);` (`pe_image.h:54`)
    pub fn GetResDirEntryA(dir: PIMAGE_RESOURCE_DIRECTORY, name: LPCSTR, id: DWORD, snoop: WIN_BOOL) -> PIMAGE_RESOURCE_DIRECTORY;

    /// C: `PIMAGE_RESOURCE_DIRECTORY GetResDirEntryW(PIMAGE_RESOURCE_DIRECTORY, LPCWSTR, DWORD, WIN_BOOL);` (`pe_image.h:55`)
    pub fn GetResDirEntryW(dir: PIMAGE_RESOURCE_DIRECTORY, name: LPCWSTR, id: DWORD, snoop: WIN_BOOL) -> PIMAGE_RESOURCE_DIRECTORY;

    /// C: `struct wine_modref *ELF_LoadLibraryExA(LPCSTR libname, DWORD flags);` (`pe_image.h:79`)
    pub fn ELF_LoadLibraryExA(libname: LPCSTR, flags: DWORD) -> *mut wine_modref;

    /// C: `void ELF_UnloadLibrary(struct wine_modref *);` (`pe_image.h:80`)
    pub fn ELF_UnloadLibrary(wm: *mut wine_modref);

    /// C: `FARPROC ELF_FindExportedFunction(struct wine_modref *wm, LPCSTR funcName);` (`pe_image.h:81`)
    pub fn ELF_FindExportedFunction(wm: *mut wine_modref, funcName: LPCSTR) -> FARPROC;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{align_of, offset_of, size_of};

    #[test]
    fn pe_modref_layout() {
        // Поля — три указателя подряд и int в хвосте (repr(C), pe_image.h:20-25).
        let ptr = size_of::<usize>();
        assert_eq!(offset_of!(PE_MODREF, pe_import), 0);
        assert_eq!(offset_of!(PE_MODREF, pe_export), ptr);
        assert_eq!(offset_of!(PE_MODREF, pe_resource), 2 * ptr);
        assert_eq!(offset_of!(PE_MODREF, tlsindex), 3 * ptr);
        // repr(C) (как C-struct, pe_image.h:20-25): хвостовой паддинг до
        // align_of (выравнивания указателя) — на 64 бита 3*8+4=28 -> 32.
        let align = align_of::<PE_MODREF>();
        let content = 3 * ptr + size_of::<c_int>();
        assert_eq!(size_of::<PE_MODREF>(), (content + align - 1) / align * align);
        let m = PE_MODREF::default();
        assert!(m.pe_import.is_null() && m.pe_export.is_null() && m.pe_resource.is_null());
        assert_eq!(m.tlsindex, 0);
    }

    #[test]
    fn elf_stdcall_stub_is_26_packed_bytes() {
        // Шаблон машинного кода: packed, без паддингов (pe_image.h:59-72).
        assert_eq!(size_of::<ELF_STDCALL_STUB>(), 26);
        assert_eq!(align_of::<ELF_STDCALL_STUB>(), 1);
        let stub = ELF_STDCALL_STUB::default();
        let base = std::ptr::addr_of!(stub) as usize;
        let off = |p: *const u8| p as usize - base;
        assert_eq!(off(std::ptr::addr_of!(stub.popl) as *const u8), 0);
        assert_eq!(off(std::ptr::addr_of!(stub.addr_popped) as *const u8), 2);
        assert_eq!(off(std::ptr::addr_of!(stub.pushl1) as *const u8), 6);
        assert_eq!(off(std::ptr::addr_of!(stub.newret) as *const u8), 7);
        assert_eq!(off(std::ptr::addr_of!(stub.pushl2) as *const u8), 11);
        assert_eq!(off(std::ptr::addr_of!(stub.origfun) as *const u8), 12);
        assert_eq!(off(std::ptr::addr_of!(stub.ret1) as *const u8), 16);
        assert_eq!(off(std::ptr::addr_of!(stub.addesp) as *const u8), 17);
        assert_eq!(off(std::ptr::addr_of!(stub.nrofargs) as *const u8), 19);
        assert_eq!(off(std::ptr::addr_of!(stub.pushl3) as *const u8), 20);
        assert_eq!(off(std::ptr::addr_of!(stub.oldret) as *const u8), 21);
        assert_eq!(off(std::ptr::addr_of!(stub.ret2) as *const u8), 25);
        // Debug не падает на packed-полях (ручной impl через read_unaligned).
        assert!(format!("{:?}", stub).contains("ELF_STDCALL_STUB"));
    }

    #[test]
    fn elf_modref_layout() {
        // void *dlhandle + ELF_STDCALL_STUB *stubs (pe_image.h:74-77).
        let ptr = size_of::<usize>();
        assert_eq!(offset_of!(ELF_MODREF, dlhandle), 0);
        assert_eq!(offset_of!(ELF_MODREF, stubs), ptr);
        assert_eq!(size_of::<ELF_MODREF>(), 2 * ptr);
        let m = ELF_MODREF::default();
        assert!(m.dlhandle.is_null() && m.stubs.is_null());
    }

    #[test]
    fn pe_header_struct_layouts() {
        // Файловый формат PE (winnt.h): сверка с комментариями-смещениями оригинала.
        assert_eq!(size_of::<IMAGE_DOS_HEADER>(), 64);
        assert_eq!(offset_of!(IMAGE_DOS_HEADER, e_lfanew), 0x3c);
        assert_eq!(size_of::<IMAGE_FILE_HEADER>(), 20);
        assert_eq!(offset_of!(IMAGE_FILE_HEADER, SizeOfOptionalHeader), 16);
        assert_eq!(size_of::<IMAGE_DATA_DIRECTORY>(), 8);
        assert_eq!(size_of::<IMAGE_OPTIONAL_HEADER>(), 224);
        assert_eq!(offset_of!(IMAGE_NT_HEADERS, Signature), 0);
        assert_eq!(offset_of!(IMAGE_NT_HEADERS, FileHeader), 4);
        assert_eq!(offset_of!(IMAGE_NT_HEADERS, OptionalHeader), 24);
        assert_eq!(size_of::<IMAGE_NT_HEADERS>(), 248);
        assert_eq!(size_of::<IMAGE_SECTION_HEADER>(), 40);
        assert_eq!(offset_of!(IMAGE_SECTION_HEADER, Misc), 8);
        assert_eq!(offset_of!(IMAGE_SECTION_HEADER, VirtualAddress), 12);
        assert_eq!(offset_of!(IMAGE_SECTION_HEADER, Characteristics), 36);
    }

    #[test]
    fn section_header_misc_union_aliases() {
        // Misc.PhysicalAddress и Misc.VirtualSize — один DWORD по смещению 8.
        let mut s = IMAGE_SECTION_HEADER::default();
        s.Misc = IMAGE_SECTION_HEADER_Misc { VirtualSize: 0x1234_5678 };
        // SAFETY: обе ветки union — тот же DWORD в той же памяти.
        assert_eq!(unsafe { s.Misc.PhysicalAddress }, 0x1234_5678);
        // PartialEq читает тот же DWORD: равенство — только с тем же значением,
        // Default (0) с ненулевым Misc не равен.
        assert_eq!(IMAGE_SECTION_HEADER_Misc { VirtualSize: 0x1234_5678 }, s.Misc);
        assert_ne!(IMAGE_SECTION_HEADER_Misc::default(), s.Misc);
        assert_eq!(
            IMAGE_SECTION_HEADER_Misc::default(),
            IMAGE_SECTION_HEADER_Misc { VirtualSize: 0 }
        );
    }

    #[test]
    fn pe_header_and_sections_on_synthetic_image() {
        // Минимальный образ в памяти: DOS-заголовок с e_lfanew=0x80, в NT —
        // SizeOfOptionalHeader = размер нашего IMAGE_OPTIONAL_HEADER (224).
        let mut buf = vec![0u8; 0x80 + 24 + 224 + 40];
        buf[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes()); // e_lfanew
        let size_opt_off = 0x80 + offset_of!(IMAGE_NT_HEADERS, FileHeader) + offset_of!(IMAGE_FILE_HEADER, SizeOfOptionalHeader);
        buf[size_opt_off..size_opt_off + 2]
            .copy_from_slice(&(size_of::<IMAGE_OPTIONAL_HEADER>() as u16).to_le_bytes());
        let module = buf.as_mut_ptr();
        let base = module as usize;
        // SAFETY: буфер выше — валидный минимальный PE-образ для макросов.
        unsafe {
            let header = pe_header(module);
            assert_eq!(header as usize, base + 0x80);
            assert_eq!((*header).FileHeader.SizeOfOptionalHeader as usize, 224);
            let sections = pe_sections(module);
            assert_eq!(sections as usize, base + 0x80 + 24 + 224);
            assert_eq!(rva_ptr(module, 0x10) as usize, base + 0x10);
            assert_eq!(rva_ptr(module, 0) as usize, base);
        }
    }

    #[test]
    fn dedup_scalar_and_callback_sizes() {
        // Скаляры — Win32 ABI (32 бита), WIN_BOOL — int; указатели/хэндлы через UINT.
        assert_eq!(size_of::<DWORD>(), 4);
        assert_eq!(size_of::<LONG>(), 4);
        assert_eq!(size_of::<WORD>(), 2);
        assert_eq!(size_of::<BYTE>(), 1);
        assert_eq!(size_of::<WIN_BOOL>(), size_of::<c_int>());
        assert_eq!(size_of::<HANDLE>(), size_of::<UINT>());
        assert_eq!(size_of::<HMODULE>(), size_of::<HANDLE>());
        assert_eq!(size_of::<HGLOBAL>(), size_of::<HRSRC>());
        assert_eq!(size_of::<LPVOID>(), size_of::<usize>());
        assert_eq!(size_of::<LPCSTR>(), size_of::<usize>());
        // DLLENTRYPROC/FARPROC/ENUMRES* — обычные fn-указатели (CALLBACK пуст на x86_64).
        assert_eq!(size_of::<DLLENTRYPROC>(), size_of::<usize>());
        assert_eq!(size_of::<FARPROC>(), size_of::<usize>());
        assert_eq!(size_of::<ENUMRESTYPEPROCA>(), size_of::<usize>());
        assert_eq!(size_of::<ENUMRESLANGPROCW>(), size_of::<usize>());
        // Непрозрачные dedup-структуры нулевого размера, указатели на них — размер машинного слова.
        assert_eq!(size_of::<wine_modref>(), 0);
        assert_eq!(size_of::<IMAGE_IMPORT_DESCRIPTOR>(), 0);
        assert_eq!(size_of::<IMAGE_RESOURCE_DIRECTORY>(), 0);
        assert_eq!(size_of::<PIMAGE_RESOURCE_DIRECTORY>(), size_of::<usize>());
    }
}
