//! Порт `xash3d/loader/wine/module.h` (150 строк) — определения модулей
//! Wine/MPlayer loader: NE/PE-сегменты, self-loading заголовок, параметры
//! загрузки 16/32, внутреннее представление 32-битных модулей
//! (`WINE_MODREF`, `modref_list`), флаги, непрозрачные ресурсные типы,
//! макросы NE-таблиц и декларации `module.c`/`resource.c`.
//!
//! PASS 1 (header-only): структуры/константы/сигнатуры портированы точно
//! (`#[repr(C)]`, `pshpack1` -> `packed(1)`, порядок и типы полей как в C).
//! Тел функций здесь нет: определения живут в `module.c`/`resource.c`
//! (чужие батчи) — в Rust это `extern`-блоки внизу файла.
//!
//! Типы-зависимости из `windef.h`/`winbase.h`/`pe_image.h` объявлены
//! локально и помечены `dedup` (канон — будущий общий модуль/integrator).

#![allow(non_camel_case_types, non_snake_case, dead_code)]

use std::ffi::{c_char, c_int, c_void};
use std::fmt;

// --- dedup: базовые типы из wine/windef.h -----------------------------------
// integrator: dedup with windef.h — все алиасы ниже, кроме HANDLE16/HGLOBAL16
// из windef16-части (строки 341-407 windef.h).

/// C: `typedef unsigned char BYTE` (windef.h:137).
pub type BYTE = u8;
/// C: `typedef unsigned short WORD` (windef.h:134).
pub type WORD = u16;
/// C: `typedef unsigned long DWORD` (windef.h:135); win32-ширина — `u32`,
/// как в соседних батчах (B086 и др.), а не host `c_ulong`.
pub type DWORD = u32;
/// C: `typedef unsigned short UINT16` (windef.h:342, windef16).
pub type UINT16 = u16;
/// C: `typedef int INT` (windef.h:132).
pub type INT = i32;
/// C: `typedef int WIN_BOOL` (windef.h:148).
pub type WIN_BOOL = i32;
/// C: `typedef long LONG` (windef.h:138); win32-ширина — `i32` (см. DWORD).
pub type LONG = i32;
/// C: `typedef LONG LRESULT` (windef.h:174).
pub type LRESULT = LONG;
/// C: `typedef char CHAR` (windef.h:141).
pub type CHAR = c_char;
/// C: `typedef CHAR *LPSTR` (windef.h:199).
pub type LPSTR = *mut CHAR;
/// C: `typedef const CHAR *LPCSTR` (windef.h:201).
pub type LPCSTR = *const CHAR;
/// C: `typedef DWORD SEGPTR` (windef.h:224) — сегментный указатель: `seg<<16|off`.
pub type SEGPTR = DWORD;
/// C: `typedef UINT16 HANDLE16` (windef.h:345, windef16).
pub type HANDLE16 = UINT16;
/// C: `typedef HANDLE16 HGLOBAL16` (windef.h:407, windef16).
pub type HGLOBAL16 = HANDLE16;
/// integrator: dedup with windef.h — C `HMODULE`/`HINSTANCE`: непрозрачный
/// handle `*mut c_void`, как в W3-B089 (в не-STRICT windef.h это `UINT`,
/// выбор pointer-формы — за интегратором при dedup).
pub type HMODULE = *mut c_void;
/// integrator: dedup with windef.h — C `HRSRC` (DECLARE_HANDLE, windef.h:274).
pub type HRSRC = *mut c_void;
/// C: `typedef LRESULT CALLBACK (*FARPROC)(void)` (windef.h:307); CALLBACK —
/// `__stdcall` только на i386, иначе пуст (windef.h:84-100), поэтому
/// `extern "system"`; `Option` — C-указатель может быть NULL.
pub type FARPROC = Option<extern "system" fn() -> LRESULT>;
/// C: `typedef LRESULT CALLBACK (*FARPROC16)(void)` (windef.h:441, windef16).
pub type FARPROC16 = Option<extern "system" fn() -> LRESULT>;

// --- dedup: типы из wine/pe_image.h (полная версия — батч pe_image.h) --------

/// integrator: dedup with pe_image.h/winnt.h — C `PIMAGE_IMPORT_DESCRIPTOR`
/// (указатель на winnt-структуру; здесь непрозрачный `*mut c_void`).
pub type PIMAGE_IMPORT_DESCRIPTOR = *mut c_void;
/// integrator: dedup with pe_image.h/winnt.h — C `PIMAGE_EXPORT_DIRECTORY`.
pub type PIMAGE_EXPORT_DIRECTORY = *mut c_void;
/// integrator: dedup with pe_image.h/winnt.h — C `PIMAGE_RESOURCE_DIRECTORY`.
pub type PIMAGE_RESOURCE_DIRECTORY = *mut c_void;

/// integrator: dedup with pe_image.h:20-25 — C `PE_MODREF` (поля 1-в-1,
/// `PIMAGE_*` пока непрозрачные указатели).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct PE_MODREF {
    pub pe_import: PIMAGE_IMPORT_DESCRIPTOR,
    pub pe_export: PIMAGE_EXPORT_DIRECTORY,
    pub pe_resource: PIMAGE_RESOURCE_DIRECTORY,
    pub tlsindex: c_int,
}

/// integrator: dedup with pe_image.h:59-72 — C `ELF_STDCALL_STUB`
/// (`WINE_PACKED`-структура, 26 байт в оригинале); здесь непрозрачный тип,
/// полное определение — батч pe_image.h.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct ELF_STDCALL_STUB {
    _opaque: [u8; 0],
}

/// integrator: dedup with pe_image.h:74-77 — C `ELF_MODREF` (поля 1-в-1).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct ELF_MODREF {
    pub dlhandle: *mut c_void,
    pub stubs: *mut ELF_STDCALL_STUB,
}

// --- dedup: OFSTRUCT из wine/winbase.h (нужен макросу NE_MODULE_NAME) --------

/// C: `#define OFS_MAXPATHNAME 128` (winbase.h:105).
pub const OFS_MAXPATHNAME: usize = 128;

/// integrator: dedup with winbase.h:106-113 — C `OFSTRUCT` (поля 1-в-1).
/// `Default` — ручной: derive не работает для `[u8; 128]` через const-параметр.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OFSTRUCT {
    pub cBytes: BYTE,
    pub fFixedDisk: BYTE,
    pub nErrCode: WORD,
    pub reserved: [BYTE; 4],
    pub szPathName: [BYTE; OFS_MAXPATHNAME],
}

impl Default for OFSTRUCT {
    fn default() -> Self {
        Self {
            cBytes: 0,
            fFixedDisk: 0,
            nErrCode: 0,
            reserved: [0; 4],
            szPathName: [0; OFS_MAXPATHNAME],
        }
    }
}

/// C: `OFSTRUCT *LPOFSTRUCT` (winbase.h:113).
pub type LPOFSTRUCT = *mut OFSTRUCT;

// --- module.h: ET_ENTRY / ET_BUNDLE -----------------------------------------

/// C: `ET_ENTRY` (module.h:14-19). Поле `offs` помечено `WINE_PACKED`
/// (`__attribute__((packed))`, windef.h:457) — отсюда `packed(1)` на всей
/// структуре: размер 5, `offs` по смещению 3 без выравнивания.
#[repr(C, packed(1))]
#[derive(Clone, Copy, Debug, Default)]
pub struct ET_ENTRY {
    pub r#type: BYTE,
    pub flags: BYTE,
    pub segnum: BYTE,
    pub offs: WORD,
}

/// C: `ET_BUNDLE` (module.h:21-25): ordinal-бандл entry-таблицы NE.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ET_BUNDLE {
    /// ordinal, первый.
    pub first: WORD,
    /// ordinal, последний.
    pub last: WORD,
    /// bundle, следующий.
    pub next: WORD,
}

// --- module.h: SEGTABLEENTRY -------------------------------------------------

/// C: `SEGTABLEENTRY` (module.h:29-37) — in-memory segment table NE-модуля
/// (цель макроса `NE_SEG_TABLE`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SEGTABLEENTRY {
    /// Position in file, in sectors.
    pub filepos: WORD,
    /// Segment size on disk.
    pub size: WORD,
    /// Segment flags.
    pub flags: WORD,
    /// Min. size of segment in memory.
    pub minsize: WORD,
    /// Selector or handle (selector - 1) of segment in memory.
    pub hSeg: HANDLE16,
}

// --- module.h: pshpack1 — SELFLOADHEADER / LOADPARAMS16 / LOADPARAMS --------

/// C: `SELFLOADHEADER` (module.h:44-57, внутри `#include "pshpack1.h"` —
/// `#pragma pack(1)`, синтаксис `packed(1)`). Self-loading модули держат
/// эту структуру в первом сегменте; `version` должен быть `"A0"` (`0x3041`).
#[repr(C, packed(1))]
#[derive(Clone, Copy, Debug, Default)]
pub struct SELFLOADHEADER {
    /// Must be "A0" (0x3041) — см. `SELFLOADHEADER_VERSION`.
    pub version: WORD,
    pub reserved: WORD,
    /// startup procedure.
    pub BootApp: FARPROC16,
    /// procedure to load a segment.
    pub LoadAppSeg: FARPROC16,
    pub reserved2: FARPROC16,
    /// memory allocation procedure, wine must write this field.
    pub MyAlloc: FARPROC16,
    pub EntryAddrProc: FARPROC16,
    /// exit procedure.
    pub ExitProc: FARPROC16,
    pub reserved3: [WORD; 4],
    /// Set Owner procedure, exported by wine.
    pub SetOwner: FARPROC16,
}

/// Значение поля `SELFLOADHEADER.version` из комментария в C (`"A0"`).
pub const SELFLOADHEADER_VERSION: WORD = 0x3041;

/// C: `LOADPARAMS16` (module.h:60-66, тоже под `pshpack1`); поля `SEGPTR`
/// дополнительно помечены `WINE_PACKED`. Размер на 32-бит хосте был 14.
#[repr(C, packed(1))]
#[derive(Clone, Copy, Debug, Default)]
pub struct LOADPARAMS16 {
    /// Environment segment.
    pub hEnvironment: HGLOBAL16,
    /// Command-line.
    pub cmdLine: SEGPTR,
    /// Code for ShowWindow().
    pub showCmd: SEGPTR,
    pub reserved: SEGPTR,
}

/// C: `LOADPARAMS` (module.h:68-74, тоже под `pshpack1` до `poppack.h`).
#[repr(C, packed(1))]
#[derive(Clone, Copy, Debug, Default)]
pub struct LOADPARAMS {
    pub lpEnvAddress: LPSTR,
    pub lpCmdLine: LPSTR,
    pub lpCmdShow: *mut UINT16,
    pub dwReserved: DWORD,
}

// --- module.h: MODULE32_TYPE / WINE_MODREF ----------------------------------

/// C: `MODULE32_TYPE` (module.h:79-83) — `enum` без базового типа; в C это
/// `int`, поэтому в Rust `#[repr(i32)]` (размер ровно 4 байта, как в C).
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MODULE32_TYPE {
    MODULE32_PE = 1,
    MODULE32_ELF = 2,
    MODULE32_ELFDLL = 3,
}

/// C: анонимный `union { PE_MODREF pe; ELF_MODREF elf; } binfmt;`
/// (module.h:90-93) — отдельная именованная union в Rust; читать активное
/// поле только через `unsafe`, как в C.
#[repr(C)]
#[derive(Clone, Copy)]
pub union Binfmt {
    pub pe: PE_MODREF,
    pub elf: ELF_MODREF,
}

/// C: `struct wine_modref` / `WINE_MODREF` (module.h:85-107) — internal
/// representation of 32bit modules, per process. Поля и порядок — 1-в-1;
/// размер/выравнивание указателей — host-зависимые (как в C на этом хосте).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct WINE_MODREF {
    pub next: *mut wine_modref,
    pub prev: *mut wine_modref,
    pub r#type: MODULE32_TYPE,
    pub binfmt: Binfmt,
    pub module: HMODULE,
    pub nDeps: c_int,
    pub deps: *mut *mut wine_modref,
    pub flags: c_int,
    pub refCount: c_int,
    pub filename: LPSTR,
    pub modname: LPSTR,
    pub short_filename: LPSTR,
    pub short_modname: LPSTR,
}

/// C: имя тега структуры `struct wine_modref`.
pub type wine_modref = WINE_MODREF;

impl fmt::Debug for WINE_MODREF {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // binfmt не печатаем: какая ветка union активна — знает только
        // вызывающий C-код (по `type`); читаем union через unsafe только там.
        f.debug_struct("WINE_MODREF")
            .field("next", &self.next)
            .field("prev", &self.prev)
            .field("type", &self.r#type)
            .field("binfmt", &"<union: pe|elf>")
            .field("module", &self.module)
            .field("nDeps", &self.nDeps)
            .field("deps", &self.deps)
            .field("flags", &self.flags)
            .field("refCount", &self.refCount)
            .field("filename", &self.filename)
            .field("modname", &self.modname)
            .field("short_filename", &self.short_filename)
            .field("short_modname", &self.short_modname)
            .finish()
    }
}

/// C: `#define WINE_MODREF_INTERNAL 0x00000001` (module.h:109).
pub const WINE_MODREF_INTERNAL: u32 = 0x0000_0001;
/// C: `#define WINE_MODREF_NO_DLL_CALLS 0x00000002` (module.h:110).
pub const WINE_MODREF_NO_DLL_CALLS: u32 = 0x0000_0002;
/// C: `#define WINE_MODREF_PROCESS_ATTACHED 0x00000004` (module.h:111).
pub const WINE_MODREF_PROCESS_ATTACHED: u32 = 0x0000_0004;
/// C: `#define WINE_MODREF_LOAD_AS_DATAFILE 0x00000010` (module.h:112).
pub const WINE_MODREF_LOAD_AS_DATAFILE: u32 = 0x0000_0010;
/// C: `#define WINE_MODREF_DONT_RESOLVE_REFS 0x00000020` (module.h:113).
pub const WINE_MODREF_DONT_RESOLVE_REFS: u32 = 0x0000_0020;
/// C: `#define WINE_MODREF_MARKER 0x80000000` (module.h:114); в C литерал
/// знакового `int`-переполнения, битовая маска здесь — `u32`.
pub const WINE_MODREF_MARKER: u32 = 0x8000_0000;

// --- module.h: непрозрачные NE-ресурсные типы --------------------------------

/// C: `typedef struct resource_typeinfo_s NE_TYPEINFO;` (module.h:119) —
/// incomplete type (определение не в этом хидере и не в loader/*.h снимка);
/// здесь нулеразмерный непрозрачный маркер.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct resource_typeinfo_s {
    _opaque: [u8; 0],
}

/// C: `typedef struct resource_nameinfo_s NE_NAMEINFO;` (module.h:120) —
/// incomplete type, см. `resource_typeinfo_s`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct resource_nameinfo_s {
    _opaque: [u8; 0],
}

/// C: имя typedef'а `NE_TYPEINFO` (module.h:119).
pub type NE_TYPEINFO = resource_typeinfo_s;
/// C: имя typedef'а `NE_NAMEINFO` (module.h:120).
pub type NE_NAMEINFO = resource_nameinfo_s;

// --- module.h: макросы NE_* ---------------------------------------------------
// В C макросы обращаются к полям `NE_MODULE` (`seg_table`, `modref_table`,
// `fileinfo`); сам `NE_MODULE` в этом снимке loader/ не определён (остался
// в module.c/resource.c оригинального Wine). Поэтому смещение передаётся
// параметром: вызывающий подставляет значение соответствующего поля.

/// C: `#define NE_SEG_TABLE(pModule) ((SEGTABLEENTRY*)((char*)(pModule) + (pModule)->seg_table))`
/// (module.h:122-123).
///
/// # Safety
/// `base.add(seg_table)` должен быть валидным указателем на таблицу
/// `SEGTABLEENTRY` в NE-заголовке, как и в C.
#[inline]
pub unsafe fn NE_SEG_TABLE(base: *const u8, seg_table: usize) -> *mut SEGTABLEENTRY {
    unsafe { base.add(seg_table) as *mut SEGTABLEENTRY }
}

/// C: `#define NE_MODULE_TABLE(pModule) ((WORD*)((char*)(pModule) + (pModule)->modref_table))`
/// (module.h:125-126).
///
/// # Safety
/// `base.add(modref_table)` должен быть валидным указателем на таблицу WORD.
#[inline]
pub unsafe fn NE_MODULE_TABLE(base: *const u8, modref_table: usize) -> *mut WORD {
    unsafe { base.add(modref_table) as *mut WORD }
}

/// C: `#define NE_MODULE_NAME(pModule) (((OFSTRUCT*)((char*)(pModule) + (pModule)->fileinfo))->szPathName)`
/// (module.h:128-129); возвращает указатель на первый байт `szPathName`.
///
/// # Safety
/// `base.add(fileinfo)` должен указывать на валидный `OFSTRUCT`.
#[inline]
pub unsafe fn NE_MODULE_NAME(base: *const u8, fileinfo: usize) -> *mut BYTE {
    unsafe {
        let of = base.add(fileinfo) as *const OFSTRUCT;
        std::ptr::addr_of!((*of).szPathName) as *mut BYTE
    }
}

// --- module.h: modref_list -----------------------------------------------------

/// C: `struct modref_list_t` (module.h:131-138), typedef `modref_list`.
/// Поля `next`/`prev` — `struct modref_list_t*` (двусвязный список узлов).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct modref_list {
    pub wm: *mut WINE_MODREF,
    pub next: *mut modref_list,
    pub prev: *mut modref_list,
}

/// C: имя тега структуры.
pub type modref_list_t = modref_list;

// --- module.h: декларации module.c / resource.c ------------------------------
// Определения — в module.c/resource.c (другие батчи); здесь только сигнатуры
// 1-в-1. Вызовы из тестов центральной сборки линкуются интегратором.

extern "C" {
    /// C: `FARPROC MODULE_GetProcAddress(HMODULE, LPCSTR, WIN_BOOL)` (module.h:142).
    pub fn MODULE_GetProcAddress(hModule: HMODULE, function: LPCSTR, snoop: WIN_BOOL) -> FARPROC;
    /// C: `WINE_MODREF *MODULE32_LookupHMODULE(HMODULE)` (module.h:143).
    pub fn MODULE32_LookupHMODULE(hModule: HMODULE) -> *mut WINE_MODREF;
    /// C: `WINE_MODREF *MODULE_FindModule(LPCSTR)` (module.h:144).
    pub fn MODULE_FindModule(path: LPCSTR) -> *mut WINE_MODREF;
    /// C: `WINE_MODREF *MODULE_FindNearFunctionName(FARPROC)` (module.h:145).
    pub fn MODULE_FindNearFunctionName(f: FARPROC) -> *mut WINE_MODREF;
}

// C: `INT WINAPI AccessResource(HMODULE, HRSRC)` (module.h:148, resource.c).
// WINAPI — `__stdcall` на i386 и пуст на остальных хостах (windef.h:84-106),
// поэтому блок `extern "system"`.
extern "system" {
    pub fn AccessResource(hModule: HMODULE, hRsrc: HRSRC) -> INT;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{offset_of, size_of};

    #[test]
    fn et_entry_packed_layout() {
        assert_eq!(size_of::<ET_ENTRY>(), 5);
        assert_eq!(offset_of!(ET_ENTRY, r#type), 0);
        assert_eq!(offset_of!(ET_ENTRY, flags), 1);
        assert_eq!(offset_of!(ET_ENTRY, segnum), 2);
        assert_eq!(offset_of!(ET_ENTRY, offs), 3);
        let e = ET_ENTRY { r#type: 1, flags: 2, segnum: 3, offs: 0x1234 };
        // SAFETY: packed-поле читаем unaligned, как C на x86.
        let offs = unsafe { std::ptr::read_unaligned(std::ptr::addr_of!(e.offs)) };
        assert_eq!(offs, 0x1234);
    }

    #[test]
    fn et_bundle_layout() {
        assert_eq!(size_of::<ET_BUNDLE>(), 6);
        assert_eq!(offset_of!(ET_BUNDLE, first), 0);
        assert_eq!(offset_of!(ET_BUNDLE, last), 2);
        assert_eq!(offset_of!(ET_BUNDLE, next), 4);
    }

    #[test]
    fn segtableentry_layout() {
        assert_eq!(size_of::<SEGTABLEENTRY>(), 10);
        assert_eq!(offset_of!(SEGTABLEENTRY, filepos), 0);
        assert_eq!(offset_of!(SEGTABLEENTRY, size), 2);
        assert_eq!(offset_of!(SEGTABLEENTRY, flags), 4);
        assert_eq!(offset_of!(SEGTABLEENTRY, minsize), 6);
        assert_eq!(offset_of!(SEGTABLEENTRY, hSeg), 8);
    }

    #[test]
    fn selfloadheader_packed_layout() {
        let p = size_of::<FARPROC16>();
        assert_eq!(SELFLOADHEADER_VERSION, 0x3041);
        assert_eq!(offset_of!(SELFLOADHEADER, version), 0);
        assert_eq!(offset_of!(SELFLOADHEADER, reserved), 2);
        assert_eq!(offset_of!(SELFLOADHEADER, BootApp), 4);
        assert_eq!(offset_of!(SELFLOADHEADER, LoadAppSeg), 4 + p);
        assert_eq!(offset_of!(SELFLOADHEADER, reserved2), 4 + 2 * p);
        assert_eq!(offset_of!(SELFLOADHEADER, MyAlloc), 4 + 3 * p);
        assert_eq!(offset_of!(SELFLOADHEADER, EntryAddrProc), 4 + 4 * p);
        assert_eq!(offset_of!(SELFLOADHEADER, ExitProc), 4 + 5 * p);
        assert_eq!(offset_of!(SELFLOADHEADER, reserved3), 4 + 6 * p);
        assert_eq!(offset_of!(SELFLOADHEADER, SetOwner), 4 + 6 * p + 8);
        assert_eq!(size_of::<SELFLOADHEADER>(), 4 + 6 * p + 8 + p);
    }

    #[test]
    fn loadparams16_layout_independent_of_ptr() {
        // HGLOBAL16 (u16) + 3 * SEGPTR (u32), упаковано: 14 байта всегда.
        assert_eq!(size_of::<LOADPARAMS16>(), 14);
        assert_eq!(offset_of!(LOADPARAMS16, hEnvironment), 0);
        assert_eq!(offset_of!(LOADPARAMS16, cmdLine), 2);
        assert_eq!(offset_of!(LOADPARAMS16, showCmd), 6);
        assert_eq!(offset_of!(LOADPARAMS16, reserved), 10);
    }

    #[test]
    fn loadparams_layout() {
        let p = size_of::<LPSTR>();
        assert_eq!(offset_of!(LOADPARAMS, lpEnvAddress), 0);
        assert_eq!(offset_of!(LOADPARAMS, lpCmdLine), p);
        assert_eq!(offset_of!(LOADPARAMS, lpCmdShow), 2 * p);
        assert_eq!(offset_of!(LOADPARAMS, dwReserved), 3 * p);
        assert_eq!(size_of::<LOADPARAMS>(), 3 * p + 4);
    }

    #[test]
    fn module32_type_values_and_size() {
        assert_eq!(MODULE32_TYPE::MODULE32_PE as i32, 1);
        assert_eq!(MODULE32_TYPE::MODULE32_ELF as i32, 2);
        assert_eq!(MODULE32_TYPE::MODULE32_ELFDLL as i32, 3);
        assert_eq!(size_of::<MODULE32_TYPE>(), 4);
        assert_eq!(size_of::<SEGPTR>(), 4);
        assert_eq!(size_of::<HGLOBAL16>(), 2);
    }

    #[test]
    fn wine_modref_field_order_and_offsets() {
        let p = size_of::<*mut c_void>();
        assert_eq!(offset_of!(WINE_MODREF, next), 0);
        assert_eq!(offset_of!(WINE_MODREF, prev), p);
        assert_eq!(offset_of!(WINE_MODREF, r#type), 2 * p);
        // binfmt: union PE_MODREF (>= ELF_MODREF) после 4-байтного enum.
        assert_eq!(offset_of!(WINE_MODREF, binfmt), 2 * p + p.max(4).min(p));
        assert!(offset_of!(WINE_MODREF, binfmt) >= offset_of!(WINE_MODREF, r#type) + 4);
        assert!(offset_of!(WINE_MODREF, module) > offset_of!(WINE_MODREF, binfmt));
        assert!(offset_of!(WINE_MODREF, nDeps) > offset_of!(WINE_MODREF, module));
        assert!(offset_of!(WINE_MODREF, deps) > offset_of!(WINE_MODREF, nDeps));
        assert!(offset_of!(WINE_MODREF, flags) > offset_of!(WINE_MODREF, deps));
        assert!(offset_of!(WINE_MODREF, refCount) > offset_of!(WINE_MODREF, flags));
        assert!(offset_of!(WINE_MODREF, filename) > offset_of!(WINE_MODREF, refCount));
        assert!(offset_of!(WINE_MODREF, modname) > offset_of!(WINE_MODREF, filename));
        assert!(offset_of!(WINE_MODREF, short_filename) > offset_of!(WINE_MODREF, modname));
        assert!(offset_of!(WINE_MODREF, short_modname) > offset_of!(WINE_MODREF, short_filename));
        // union = max(PE_MODREF, ELF_MODREF), без хвостового выравнивания сюрпризов.
        assert_eq!(
            size_of::<Binfmt>(),
            size_of::<PE_MODREF>().max(size_of::<ELF_MODREF>())
        );
        assert_eq!(offset_of!(PE_MODREF, tlsindex), 3 * p);
        assert_eq!(offset_of!(ELF_MODREF, stubs), p);
    }

    #[test]
    fn wine_modref_construct_and_flags() {
        let mut wm = WINE_MODREF {
            next: std::ptr::null_mut(),
            prev: std::ptr::null_mut(),
            r#type: MODULE32_TYPE::MODULE32_PE,
            binfmt: Binfmt {
                pe: PE_MODREF {
                    pe_import: std::ptr::null_mut(),
                    pe_export: std::ptr::null_mut(),
                    pe_resource: std::ptr::null_mut(),
                    tlsindex: 7,
                },
            },
            module: std::ptr::null_mut(),
            nDeps: 0,
            deps: std::ptr::null_mut(),
            flags: WINE_MODREF_PROCESS_ATTACHED as c_int,
            refCount: 1,
            filename: std::ptr::null_mut(),
            modname: std::ptr::null_mut(),
            short_filename: std::ptr::null_mut(),
            short_modname: std::ptr::null_mut(),
        };
        assert_eq!(wm.r#type, MODULE32_TYPE::MODULE32_PE);
        // SAFETY: только что записали ветку pe.
        assert_eq!(unsafe { wm.binfmt.pe.tlsindex }, 7);
        wm.flags |= WINE_MODREF_MARKER as c_int;
        assert_eq!(wm.flags as u32 & WINE_MODREF_MARKER, WINE_MODREF_MARKER);
        assert_eq!(WINE_MODREF_NO_DLL_CALLS, 2);
        assert_eq!(WINE_MODREF_DONT_RESOLVE_REFS, 0x20);
        assert_eq!(WINE_MODREF_INTERNAL, 1);
        assert_eq!(WINE_MODREF_LOAD_AS_DATAFILE, 0x10);
    }

    #[test]
    fn modref_list_layout() {
        let p = size_of::<*mut c_void>();
        assert_eq!(size_of::<modref_list>(), 3 * p);
        assert_eq!(offset_of!(modref_list, wm), 0);
        assert_eq!(offset_of!(modref_list, next), p);
        assert_eq!(offset_of!(modref_list, prev), 2 * p);
    }

    #[test]
    fn ofstruct_layout_and_ne_module_name() {
        assert_eq!(offset_of!(OFSTRUCT, szPathName), 8);
        assert_eq!(size_of::<OFSTRUCT>(), 8 + OFS_MAXPATHNAME);
        // NE_MODULE_NAME: base+fileinfo -> OFSTRUCT.szPathName.
        let mut buf = vec![0u8; 64];
        let fileinfo = 16usize;
        let name_off = fileinfo + offset_of!(OFSTRUCT, szPathName);
        buf[name_off..name_off + 5].copy_from_slice(b"KERNL");
        let p = unsafe { NE_MODULE_NAME(buf.as_ptr(), fileinfo) };
        let got = unsafe { std::slice::from_raw_parts(p, 5) };
        assert_eq!(got, b"KERNL");
    }

    #[test]
    fn ne_seg_and_module_table_pointers() {
        let mut buf = vec![0u8; 128];
        let entry = SEGTABLEENTRY { filepos: 1, size: 2, flags: 3, minsize: 4, hSeg: 5 };
        let seg_off = 32usize;
        buf[seg_off..seg_off + 10].copy_from_slice(unsafe {
            std::slice::from_raw_parts(&entry as *const _ as *const u8, 10)
        });
        let table = unsafe { NE_SEG_TABLE(buf.as_ptr(), seg_off) };
        assert_eq!(unsafe { (*table).hSeg }, 5);
        assert_eq!(unsafe { (*table).minsize }, 4);
        let mt = unsafe { NE_MODULE_TABLE(buf.as_ptr(), 64) };
        assert_eq!(mt as usize, buf.as_ptr().addr().wrapping_add(64) as usize);
    }

    #[test]
    fn opaque_ne_types_exist() {
        let _a: NE_TYPEINFO = NE_TYPEINFO::default();
        let _b: NE_NAMEINFO = resource_nameinfo_s::default();
        let _c: LPOFSTRUCT = std::ptr::null_mut();
    }
}
