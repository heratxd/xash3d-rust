//! Порт `xash3d/ports/msvc6/psapi.h` (155 строк, MSVC6/Mach — вендорный
//! заголовок PSAPI.DLL от Mumit Khan, библиотека Win32 API) в Rust.
//!
//! PASS 1: только объявления. Структуры/union — `repr(C)`, поля и порядок
//! как в исходнике; функции — только сигнатуры в `extern "system"` блоке
//! (`WINAPI`, без тел). Защиты `_PSAPI_H` / `RC_INVOKED` и `#pragma GCC
//! system_header` в Rust не аналога — опущены.
//!
//! Зависимые типы (`windef.h`/`basetsd.h`: скаляры, хэндлы, строковые
//! указатели) объявлены локально в секции `dedup` — при общей сборке
//! свести с каноническими батчами windef/winnt/basetsd (см. SUMMARY.md).
//!
//! Особенности исходника, отражённые ниже:
//! - `#if _MSC_VER == 1200 => #define ULONG_PTR DWORD`: в MSVC6 (1200)
//!   `ULONG_PTR` равен 32-битному `DWORD`. Здесь взят pointer-sized
//!   `usize` (на 32-битном таргете совпадает с `u32`/`DWORD`, на 64-битном —
//!   современное оконное значение); выбор зафиксировать при dedup.
//! - Анонимное битовое поле union `PSAPI_WORKING_SET_BLOCK` (5+3+1+3+20 бит)
//!   стабильно в Rust не выражается: оставлено поле `Flags`, битовые поля —
//!   геттерами/сеттерами с исходными именами, сдвигами и ширинами
//!   (порядок распределения битов MSVC снизу вверх).
//! - `PSAPI_WORKING_SET_INFORMATION.WorkingSetInfo[1]` — C-массив минимум
//!   из 1 элемента, реальный размер переменный; в Rust — `[block; 1]`.
//! - Generic-имена из `#define` по `UNICODE`/`_WIN32_WINNT >= 0x0501`
//!   (`GetModuleBaseName`, `GetModuleFileNameEx`, `GetMappedFileName`,
//!   `GetDeviceDriverBaseName`, `GetDeviceDriverFileName`,
//!   `GetProcessImageFileName`) отдельной сущностью не заведены: объявлены
//!   оба варианта `...A`/`...W`, выбор — за вызывающей стороной.
//! - `GetProcessImageFileNameA/W` в исходнике под
//!   `#if (_WIN32_WINNT >= 0x0501)`; здесь объявлены безусловно (как и
//!   остальные функции батча), порог — константа [`WIN32_WINNT_0501`].

#![allow(non_snake_case, non_camel_case_types, non_upper_case_globals, dead_code)]

use std::ffi::c_void;

// ======================= dedup: зависимые типы (windef/basetsd) =======================

/// dedup (windef.h): `typedef char CHAR;`
pub type CHAR = i8;
/// dedup (windef.h): `typedef unsigned short WCHAR;`
pub type WCHAR = u16;
/// dedup (windef.h): `typedef unsigned long DWORD;` — нормализован к u32 (LLP64).
pub type DWORD = u32;
/// dedup (windef.h): `typedef int BOOL;`
pub type BOOL = i32;
/// dedup (psapi.h:83-85, ветка MSVC6 `_MSC_VER == 1200`):
/// `#define ULONG_PTR DWORD` — в MSVC6 это u32; здесь pointer-sized `usize`
/// (совпадает с u32 на 32-битном таргете, современное значение на 64-битном).
/// dedup: свести с каноническим basetsd при общей сборке.
pub type ULONG_PTR = usize;
/// dedup (windef.h): `typedef VOID* HANDLE;`
pub type HANDLE = *mut c_void;
/// dedup (windef.h): `typedef HANDLE HMODULE;`
pub type HMODULE = HANDLE;
/// dedup (windef.h): `typedef VOID* PVOID;`
pub type PVOID = *mut c_void;
/// dedup (windef.h): `typedef VOID* LPVOID;`
pub type LPVOID = *mut c_void;
/// dedup (windef.h): `typedef CHAR* LPSTR;`
pub type LPSTR = *mut CHAR;
/// dedup (windef.h): `typedef WCHAR* LPWSTR;`
pub type LPWSTR = *mut WCHAR;
/// dedup (windef.h): `typedef DWORD* LPDWORD;`
pub type LPDWORD = *mut DWORD;

/// Порог из исходника: `GetProcessImageFileNameA/W` (и generic-алиас)
/// доступны при `_WIN32_WINNT >= 0x0501`.
pub const WIN32_WINNT_0501: u32 = 0x0501;

// ======================= структуры / union (этот файл) =======================

/// `typedef struct _MODULEINFO { ... } MODULEINFO, *LPMODULEINFO;` (psapi.h:29-33).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MODULEINFO {
    pub lpBaseOfDll: LPVOID,
    pub SizeOfImage: DWORD,
    pub EntryPoint: LPVOID,
}
/// Тег структуры `struct _MODULEINFO`.
pub type _MODULEINFO = MODULEINFO;
/// `*LPMODULEINFO`.
pub type LPMODULEINFO = *mut MODULEINFO;

/// `typedef struct _PSAPI_WS_WATCH_INFORMATION { ... }` (psapi.h:35-38).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PSAPI_WS_WATCH_INFORMATION {
    pub FaultingPc: LPVOID,
    pub FaultingVa: LPVOID,
}
/// Тег структуры `struct _PSAPI_WS_WATCH_INFORMATION`.
pub type _PSAPI_WS_WATCH_INFORMATION = PSAPI_WS_WATCH_INFORMATION;
/// `*PPSAPI_WS_WATCH_INFORMATION`.
pub type PPSAPI_WS_WATCH_INFORMATION = *mut PSAPI_WS_WATCH_INFORMATION;

/// `typedef struct _PROCESS_MEMORY_COUNTERS { ... }` (psapi.h:40-51), 10 × DWORD.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PROCESS_MEMORY_COUNTERS {
    pub cb: DWORD,
    pub PageFaultCount: DWORD,
    pub PeakWorkingSetSize: DWORD,
    pub WorkingSetSize: DWORD,
    pub QuotaPeakPagedPoolUsage: DWORD,
    pub QuotaPagedPoolUsage: DWORD,
    pub QuotaPeakNonPagedPoolUsage: DWORD,
    pub QuotaNonPagedPoolUsage: DWORD,
    pub PagefileUsage: DWORD,
    pub PeakPagefileUsage: DWORD,
}
/// Тег структуры `struct _PROCESS_MEMORY_COUNTERS`.
pub type _PROCESS_MEMORY_COUNTERS = PROCESS_MEMORY_COUNTERS;
/// `*PPROCESS_MEMORY_COUNTERS`.
pub type PPROCESS_MEMORY_COUNTERS = *mut PROCESS_MEMORY_COUNTERS;

/// `typedef struct _PROCESS_MEMORY_COUNTERS_EX { ... }` (psapi.h:53-65),
/// 11 × DWORD = `_COUNTERS` + `PrivateUsage`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PROCESS_MEMORY_COUNTERS_EX {
    pub cb: DWORD,
    pub PageFaultCount: DWORD,
    pub PeakWorkingSetSize: DWORD,
    pub WorkingSetSize: DWORD,
    pub QuotaPeakPagedPoolUsage: DWORD,
    pub QuotaPagedPoolUsage: DWORD,
    pub QuotaPeakNonPagedPoolUsage: DWORD,
    pub QuotaNonPagedPoolUsage: DWORD,
    pub PagefileUsage: DWORD,
    pub PeakPagefileUsage: DWORD,
    pub PrivateUsage: DWORD,
}
/// Тег структуры `struct _PROCESS_MEMORY_COUNTERS_EX`.
pub type _PROCESS_MEMORY_COUNTERS_EX = PROCESS_MEMORY_COUNTERS_EX;
/// `*PPROCESS_MEMORY_COUNTERS_EX`.
pub type PPROCESS_MEMORY_COUNTERS_EX = *mut PROCESS_MEMORY_COUNTERS_EX;

/// `typedef struct _PERFORMANCE_INFORMATION { ... }` (psapi.h:67-82), 14 × DWORD.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PERFORMANCE_INFORMATION {
    pub cb: DWORD,
    pub CommitTotal: DWORD,
    pub CommitLimit: DWORD,
    pub CommitPeak: DWORD,
    pub PhysicalTotal: DWORD,
    pub PhysicalAvailable: DWORD,
    pub SystemCache: DWORD,
    pub KernelTotal: DWORD,
    pub KernelPaged: DWORD,
    pub KernelNonpaged: DWORD,
    pub PageSize: DWORD,
    pub HandleCount: DWORD,
    pub ProcessCount: DWORD,
    pub ThreadCount: DWORD,
}
/// Тег структуры `struct _PERFORMANCE_INFORMATION`.
pub type _PERFORMANCE_INFORMATION = PERFORMANCE_INFORMATION;
/// `*PPERFORMANCE_INFORMATION`.
pub type PPERFORMANCE_INFORMATION = *mut PERFORMANCE_INFORMATION;

// Битовые поля анонимной struct внутри union PSAPI_WORKING_SET_BLOCK
// (psapi.h:88-94): Protection:5, ShareCount:3, Shared:1, Reserved:3,
// VirtualPage:20 (сумма 32 бита). Сдвиги — порядок распределения MSVC
// снизу вверх от бита 0.
pub const PSAPI_WORKING_SET_BLOCK_PROTECTION_SHIFT: usize = 0;
pub const PSAPI_WORKING_SET_BLOCK_PROTECTION_WIDTH: usize = 5;
pub const PSAPI_WORKING_SET_BLOCK_SHARE_COUNT_SHIFT: usize = 5;
pub const PSAPI_WORKING_SET_BLOCK_SHARE_COUNT_WIDTH: usize = 3;
pub const PSAPI_WORKING_SET_BLOCK_SHARED_SHIFT: usize = 8;
pub const PSAPI_WORKING_SET_BLOCK_SHARED_WIDTH: usize = 1;
pub const PSAPI_WORKING_SET_BLOCK_RESERVED_SHIFT: usize = 9;
pub const PSAPI_WORKING_SET_BLOCK_RESERVED_WIDTH: usize = 3;
pub const PSAPI_WORKING_SET_BLOCK_VIRTUAL_PAGE_SHIFT: usize = 12;
pub const PSAPI_WORKING_SET_BLOCK_VIRTUAL_PAGE_WIDTH: usize = 20;

const fn mask(width: usize) -> ULONG_PTR {
    if width >= (size_of::<ULONG_PTR>() * 8) {
        ULONG_PTR::MAX
    } else {
        (1usize << width) - 1
    }
}

/// `typedef union _PSAPI_WORKING_SET_BLOCK { ULONG_PTR Flags; struct {...}; }`
/// (psapi.h:86-95). В Rust — только поле `Flags`; анонимное битовое поле
/// доступно геттерами/сеттерами `protection`/`share_count`/`shared`/
/// `reserved`/`virtual_page` ниже.
#[repr(C)]
pub union PSAPI_WORKING_SET_BLOCK {
    pub Flags: ULONG_PTR,
}
/// Тег union `union _PSAPI_WORKING_SET_BLOCK`.
pub type _PSAPI_WORKING_SET_BLOCK = PSAPI_WORKING_SET_BLOCK;
/// `*PPSAPI_WORKING_SET_BLOCK`.
pub type PPSAPI_WORKING_SET_BLOCK = *mut PSAPI_WORKING_SET_BLOCK;

impl Clone for PSAPI_WORKING_SET_BLOCK {
    fn clone(&self) -> Self {
        Self { Flags: unsafe { self.Flags } }
    }
}
impl Copy for PSAPI_WORKING_SET_BLOCK {}

impl PSAPI_WORKING_SET_BLOCK {
    pub fn new(flags: ULONG_PTR) -> Self {
        Self { Flags: flags }
    }

    fn get_bits(&self, shift: usize, width: usize) -> ULONG_PTR {
        (unsafe { self.Flags } >> shift) & mask(width)
    }
    fn set_bits(&mut self, shift: usize, width: usize, value: ULONG_PTR) {
        let m = mask(width);
        let flags = unsafe { self.Flags };
        self.Flags = (flags & !(m << shift)) | ((value & m) << shift);
    }

    /// Битовое поле `Protection :5`.
    pub fn protection(&self) -> ULONG_PTR {
        self.get_bits(
            PSAPI_WORKING_SET_BLOCK_PROTECTION_SHIFT,
            PSAPI_WORKING_SET_BLOCK_PROTECTION_WIDTH,
        )
    }
    /// Битовое поле `ShareCount :3`.
    pub fn share_count(&self) -> ULONG_PTR {
        self.get_bits(
            PSAPI_WORKING_SET_BLOCK_SHARE_COUNT_SHIFT,
            PSAPI_WORKING_SET_BLOCK_SHARE_COUNT_WIDTH,
        )
    }
    /// Битовое поле `Shared :1`.
    pub fn shared(&self) -> ULONG_PTR {
        self.get_bits(
            PSAPI_WORKING_SET_BLOCK_SHARED_SHIFT,
            PSAPI_WORKING_SET_BLOCK_SHARED_WIDTH,
        )
    }
    /// Битовое поле `Reserved :3`.
    pub fn reserved(&self) -> ULONG_PTR {
        self.get_bits(
            PSAPI_WORKING_SET_BLOCK_RESERVED_SHIFT,
            PSAPI_WORKING_SET_BLOCK_RESERVED_WIDTH,
        )
    }
    /// Битовое поле `VirtualPage :20`.
    pub fn virtual_page(&self) -> ULONG_PTR {
        self.get_bits(
            PSAPI_WORKING_SET_BLOCK_VIRTUAL_PAGE_SHIFT,
            PSAPI_WORKING_SET_BLOCK_VIRTUAL_PAGE_WIDTH,
        )
    }

    /// Записать `Protection :5` (значение обрезается по ширине поля).
    pub fn set_protection(&mut self, value: ULONG_PTR) {
        self.set_bits(
            PSAPI_WORKING_SET_BLOCK_PROTECTION_SHIFT,
            PSAPI_WORKING_SET_BLOCK_PROTECTION_WIDTH,
            value,
        );
    }
    /// Записать `ShareCount :3` (значение обрезается по ширине поля).
    pub fn set_share_count(&mut self, value: ULONG_PTR) {
        self.set_bits(
            PSAPI_WORKING_SET_BLOCK_SHARE_COUNT_SHIFT,
            PSAPI_WORKING_SET_BLOCK_SHARE_COUNT_WIDTH,
            value,
        );
    }
    /// Записать `Shared :1` (значение обрезается по ширине поля).
    pub fn set_shared(&mut self, value: ULONG_PTR) {
        self.set_bits(
            PSAPI_WORKING_SET_BLOCK_SHARED_SHIFT,
            PSAPI_WORKING_SET_BLOCK_SHARED_WIDTH,
            value,
        );
    }
    /// Записать `Reserved :3` (значение обрезается по ширине поля).
    pub fn set_reserved(&mut self, value: ULONG_PTR) {
        self.set_bits(
            PSAPI_WORKING_SET_BLOCK_RESERVED_SHIFT,
            PSAPI_WORKING_SET_BLOCK_RESERVED_WIDTH,
            value,
        );
    }
    /// Записать `VirtualPage :20` (значение обрезается по ширине поля).
    pub fn set_virtual_page(&mut self, value: ULONG_PTR) {
        self.set_bits(
            PSAPI_WORKING_SET_BLOCK_VIRTUAL_PAGE_SHIFT,
            PSAPI_WORKING_SET_BLOCK_VIRTUAL_PAGE_WIDTH,
            value,
        );
    }
}

/// `typedef struct _PSAPI_WORKING_SET_INFORMATION { ULONG_PTR
/// NumberOfEntries; PSAPI_WORKING_SET_BLOCK WorkingSetInfo[1]; }`
/// (psapi.h:97-100). В C массив — минимум из 1 элемента (реальный размер
/// определяется `NumberOfEntries`); в Rust — `[block; 1]`.
#[repr(C)]
pub struct PSAPI_WORKING_SET_INFORMATION {
    pub NumberOfEntries: ULONG_PTR,
    pub WorkingSetInfo: [PSAPI_WORKING_SET_BLOCK; 1],
}
/// Тег структуры `struct _PSAPI_WORKING_SET_INFORMATION`.
pub type _PSAPI_WORKING_SET_INFORMATION = PSAPI_WORKING_SET_INFORMATION;
/// `*PPSAPI_WORKING_SET_INFORMATION`.
pub type PPSAPI_WORKING_SET_INFORMATION = *mut PSAPI_WORKING_SET_INFORMATION;

impl Clone for PSAPI_WORKING_SET_INFORMATION {
    fn clone(&self) -> Self {
        Self {
            NumberOfEntries: self.NumberOfEntries,
            WorkingSetInfo: self.WorkingSetInfo,
        }
    }
}
impl Copy for PSAPI_WORKING_SET_INFORMATION {}

// ======================= функции (только сигнатуры) =======================
// Все `WINAPI`-объявления psapi.h:103-126 в исходном порядке. Безымянные
// параметры C здесь названы по смыслу API; типы и порядок — точно по
// исходнику. Последние две (`GetProcessImageFileNameA/W`) в исходнике —
// под `#if (_WIN32_WINNT >= 0x0501)` (см. WIN32_WINNT_0501).
#[allow(non_snake_case)]
extern "system" {
    pub fn EnumProcesses(process_ids: *mut DWORD, size: DWORD, bytes_returned: *mut DWORD) -> BOOL;
    pub fn EnumProcessModules(process: HANDLE, modules: *mut HMODULE, size: DWORD, bytes_needed: LPDWORD) -> BOOL;
    pub fn GetModuleBaseNameA(process: HANDLE, module: HMODULE, base_name: LPSTR, size: DWORD) -> DWORD;
    pub fn GetModuleBaseNameW(process: HANDLE, module: HMODULE, base_name: LPWSTR, size: DWORD) -> DWORD;
    pub fn GetModuleFileNameExA(process: HANDLE, module: HMODULE, filename: LPSTR, size: DWORD) -> DWORD;
    pub fn GetModuleFileNameExW(process: HANDLE, module: HMODULE, filename: LPWSTR, size: DWORD) -> DWORD;
    pub fn GetModuleInformation(process: HANDLE, module: HMODULE, info: LPMODULEINFO, size: DWORD) -> BOOL;
    pub fn EmptyWorkingSet(process: HANDLE) -> BOOL;
    pub fn QueryWorkingSet(process: HANDLE, buffer: PVOID, size: DWORD) -> BOOL;
    pub fn InitializeProcessForWsWatch(process: HANDLE) -> BOOL;
    pub fn GetWsChanges(process: HANDLE, watch_information: PPSAPI_WS_WATCH_INFORMATION, size: DWORD) -> BOOL;
    pub fn GetMappedFileNameW(process: HANDLE, address: LPVOID, filename: LPWSTR, size: DWORD) -> DWORD;
    pub fn GetMappedFileNameA(process: HANDLE, address: LPVOID, filename: LPSTR, size: DWORD) -> DWORD;
    pub fn EnumDeviceDrivers(drivers: *mut LPVOID, size: DWORD, bytes_returned: LPDWORD) -> BOOL;
    pub fn GetDeviceDriverBaseNameA(driver_address: LPVOID, base_name: LPSTR, size: DWORD) -> DWORD;
    pub fn GetDeviceDriverBaseNameW(driver_address: LPVOID, base_name: LPWSTR, size: DWORD) -> DWORD;
    pub fn GetDeviceDriverFileNameA(driver_address: LPVOID, filename: LPSTR, size: DWORD) -> DWORD;
    pub fn GetDeviceDriverFileNameW(driver_address: LPVOID, filename: LPWSTR, size: DWORD) -> DWORD;
    pub fn GetProcessMemoryInfo(process: HANDLE, memory_counters: PPROCESS_MEMORY_COUNTERS, size: DWORD) -> BOOL;
    pub fn GetPerformanceInfo(performance_information: PPERFORMANCE_INFORMATION, size: DWORD) -> BOOL;
    /// `#if (_WIN32_WINNT >= 0x0501)` в исходнике.
    pub fn GetProcessImageFileNameA(process: HANDLE, filename: LPSTR, size: DWORD) -> DWORD;
    /// `#if (_WIN32_WINNT >= 0x0501)` в исходнике.
    pub fn GetProcessImageFileNameW(process: HANDLE, filename: LPWSTR, size: DWORD) -> DWORD;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{offset_of, size_of};

    #[test]
    fn counters_sizes_and_offsets() {
        // Чисто DWORD-структуры: размер не зависит от указателей.
        assert_eq!(size_of::<PROCESS_MEMORY_COUNTERS>(), 10 * size_of::<DWORD>());
        assert_eq!(size_of::<PROCESS_MEMORY_COUNTERS_EX>(), 11 * size_of::<DWORD>());
        assert_eq!(size_of::<PERFORMANCE_INFORMATION>(), 14 * size_of::<DWORD>());
        assert_eq!(offset_of!(PROCESS_MEMORY_COUNTERS, cb), 0);
        assert_eq!(offset_of!(PROCESS_MEMORY_COUNTERS, PageFaultCount), 4);
        assert_eq!(offset_of!(PROCESS_MEMORY_COUNTERS, PeakPagefileUsage), 36);
        assert_eq!(offset_of!(PROCESS_MEMORY_COUNTERS_EX, PrivateUsage), 40);
        assert_eq!(offset_of!(PERFORMANCE_INFORMATION, ThreadCount), 13 * 4);
        assert_eq!(offset_of!(PERFORMANCE_INFORMATION, PageSize), 10 * 4);
    }

    #[test]
    fn counters_ex_extends_counters() {
        let ex = PROCESS_MEMORY_COUNTERS_EX {
            cb: 44,
            PageFaultCount: 1,
            PeakWorkingSetSize: 2,
            WorkingSetSize: 3,
            QuotaPeakPagedPoolUsage: 4,
            QuotaPagedPoolUsage: 5,
            QuotaPeakNonPagedPoolUsage: 6,
            QuotaNonPagedPoolUsage: 7,
            PagefileUsage: 8,
            PeakPagefileUsage: 9,
            PrivateUsage: 10,
        };
        assert_eq!(ex.cb, 44);
        assert_eq!(ex.PeakPagefileUsage, 9);
        assert_eq!(ex.PrivateUsage, 10);
        let base = PROCESS_MEMORY_COUNTERS::default();
        assert_eq!((base.cb, base.WorkingSetSize), (0, 0));
    }

    #[test]
    fn moduleinfo_and_ws_watch_layout() {
        assert_eq!(offset_of!(MODULEINFO, lpBaseOfDll), 0);
        assert_eq!(offset_of!(MODULEINFO, SizeOfImage), size_of::<LPVOID>());
        // EntryPoint — после паддинга DWORD до выравнивания указателя.
        let after_size = size_of::<LPVOID>() + size_of::<DWORD>();
        let align = std::mem::align_of::<LPVOID>();
        let entry_off = (after_size + align - 1) / align * align;
        assert_eq!(offset_of!(MODULEINFO, EntryPoint), entry_off);
        assert_eq!(offset_of!(PSAPI_WS_WATCH_INFORMATION, FaultingPc), 0);
        assert_eq!(offset_of!(PSAPI_WS_WATCH_INFORMATION, FaultingVa), size_of::<LPVOID>());
        assert_eq!(size_of::<PSAPI_WS_WATCH_INFORMATION>(), 2 * size_of::<LPVOID>());
        // Указательные typedef-алиасы — ровно указатель.
        assert_eq!(size_of::<LPMODULEINFO>(), size_of::<usize>());
        assert_eq!(size_of::<PPSAPI_WS_WATCH_INFORMATION>(), size_of::<usize>());
        assert_eq!(size_of::<PPROCESS_MEMORY_COUNTERS>(), size_of::<usize>());
        assert_eq!(size_of::<PPROCESS_MEMORY_COUNTERS_EX>(), size_of::<usize>());
        assert_eq!(size_of::<PPERFORMANCE_INFORMATION>(), size_of::<usize>());
        assert_eq!(size_of::<PPSAPI_WORKING_SET_BLOCK>(), size_of::<usize>());
        assert_eq!(size_of::<PPSAPI_WORKING_SET_INFORMATION>(), size_of::<usize>());
    }

    #[test]
    fn working_set_block_bitfields() {
        // Protection:5 | ShareCount:3<<5 | Shared:1<<8 | Reserved:3<<9 | VirtualPage:20<<12
        let flags: ULONG_PTR = 0x1F
            | (7 << 5)
            | (1 << 8)
            | (5 << 9)
            | (0xABCDE << 12);
        let block = PSAPI_WORKING_SET_BLOCK::new(flags);
        assert_eq!(unsafe { block.Flags }, flags);
        assert_eq!(block.protection(), 0x1F);
        assert_eq!(block.share_count(), 7);
        assert_eq!(block.shared(), 1);
        assert_eq!(block.reserved(), 5);
        assert_eq!(block.virtual_page(), 0xABCDE);

        // Запись обрезает по ширине и не трогает соседние поля.
        let mut block = PSAPI_WORKING_SET_BLOCK::new(0);
        block.set_protection(0xFF);
        block.set_share_count(0xFF);
        block.set_shared(3);
        block.set_reserved(0xFF);
        block.set_virtual_page(0xFFFFF_FF);
        assert_eq!(block.protection(), 0x1F);
        assert_eq!(block.share_count(), 7);
        assert_eq!(block.shared(), 1);
        assert_eq!(block.reserved(), 7);
        assert_eq!(block.virtual_page(), 0xFFFFF);
        assert_eq!(
            unsafe { block.Flags },
            0x1F | (7 << 5) | (1 << 8) | (7 << 9) | (0xFFFFF << 12)
        );
        // Суммарная ширина полей — 32 бита, как в исходнике (5+3+1+3+20).
        assert_eq!(
            PSAPI_WORKING_SET_BLOCK_PROTECTION_WIDTH
                + PSAPI_WORKING_SET_BLOCK_SHARE_COUNT_WIDTH
                + PSAPI_WORKING_SET_BLOCK_SHARED_WIDTH
                + PSAPI_WORKING_SET_BLOCK_RESERVED_WIDTH
                + PSAPI_WORKING_SET_BLOCK_VIRTUAL_PAGE_WIDTH,
            32
        );
        assert_eq!(size_of::<PSAPI_WORKING_SET_BLOCK>(), size_of::<ULONG_PTR>());
    }

    #[test]
    fn working_set_information_layout() {
        assert_eq!(offset_of!(PSAPI_WORKING_SET_INFORMATION, NumberOfEntries), 0);
        assert_eq!(
            offset_of!(PSAPI_WORKING_SET_INFORMATION, WorkingSetInfo),
            size_of::<ULONG_PTR>()
        );
        let info = PSAPI_WORKING_SET_INFORMATION {
            NumberOfEntries: 1,
            WorkingSetInfo: [PSAPI_WORKING_SET_BLOCK::new(0x2A)],
        };
        assert_eq!(info.NumberOfEntries, 1);
        assert_eq!(unsafe { info.WorkingSetInfo[0].Flags }, 0x2A);
        assert_eq!(info.WorkingSetInfo[0].protection(), 0x2A & 0x1F);
    }

    #[test]
    fn win32_winnt_threshold() {
        assert_eq!(WIN32_WINNT_0501, 0x0501);
    }
}
